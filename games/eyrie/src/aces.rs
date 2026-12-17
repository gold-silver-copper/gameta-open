//! Rival aces: an aim evolved on worker threads against a recording of how
//! the player actually flew (the "shadow"). The genome is a small network
//! that adjusts where a rival's normal attack points: how far it leads and
//! where it places the pass. It starts at zero, which is the plain rules, so
//! an ace can only be worse than the rules if selection fails.
//!
//! Candidates are flown through the very pass the game uses (`ai::attack`,
//! the same `Bird` physics at 240 Hz, in still air, against the recording
//! played back). The last third of the recording is never trained on: it is
//! the held-out score the game reports, and an ace flies in a sortie only if
//! it beats the rules there.

use crate::ai::{self, ACE_LAYOUT, Intent};
use crate::brain::Brain;
use crate::flight::{Bird, STEP};
use crate::species::PEREGRINE;
use crate::world::World;
use glam::{Vec3, vec3};
use seed::Rng;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread::{self, JoinHandle};

/// One instant of the player's flight, as the rivals saw it (ten a second).
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub pos: Vec3,
    pub vel: Vec3,
    pub bank: f32,
}

/// Samples in a clip: twelve seconds.
const CLIP: usize = 120;
const SAMPLE_DT: f32 = 0.1;
const POPULATION: usize = 24;
const ELITE: usize = 6;
/// Clips every candidate flies each generation: twelve, so a lucky clip or
/// two does not choose the elite. With four, the ace beat the plain rules on
/// flying it never saw for only four seeds of eight against a recording the
/// rules fly well (3.76); with twelve, for all eight (4.52 to 9.99).
const CLIPS_PER_GEN: usize = 12;
pub const WORKERS: usize = 2;
const MAX_SAMPLES: usize = 3000;
/// Generations per new recording.
const GENERATIONS: u32 = 120;
/// How close the feet must pass to count as a strike, metres: the game's reach.
const REACH: f32 = 1.6;

/// Everything recorded so far: one run per sortie.
#[derive(Clone, Debug, Default)]
pub struct Shadow {
    pub runs: Vec<Vec<Sample>>,
}

impl Shadow {
    pub fn samples(&self) -> usize {
        self.runs.iter().map(Vec::len).sum()
    }

    /// Keeps the newest flying, up to the cap. A run is one unbroken stretch
    /// of sight: neighbouring samples are always one `SAMPLE_DT` apart.
    pub fn add(&mut self, mut run: Vec<Sample>) {
        if run.len() > CLIP {
            run.drain(..run.len().saturating_sub(MAX_SAMPLES));
            self.runs.push(run);
        }
        while self.samples() > MAX_SAMPLES && self.runs.len() > 1 {
            self.runs.remove(0);
        }
    }

    /// Non-overlapping-enough twelve-second clips, oldest first.
    fn clips(&self) -> Vec<&[Sample]> {
        self.runs
            .iter()
            .flat_map(|r| r.windows(CLIP).step_by(20))
            .collect()
    }

    /// Clips for training, and later clips that share no sample with them.
    pub fn split(&self) -> (Vec<&[Sample]>, Vec<&[Sample]>) {
        let clips = self.clips();
        let cut = clips.len() * 2 / 3;
        let margin = CLIP / 20 + 1;
        let train = clips
            .get(..cut.saturating_sub(margin))
            .unwrap_or(&[])
            .to_vec();
        let held = clips.get(cut..).unwrap_or(&[]).to_vec();
        (train, held)
    }

    pub fn to_text(&self) -> String {
        let mut text = String::from("eyrie-shadow 1\n");
        for run in &self.runs {
            text.push_str("run\n");
            for s in run {
                text.push_str(&format!(
                    "{} {} {} {} {} {} {}\n",
                    s.pos.x, s.pos.y, s.pos.z, s.vel.x, s.vel.y, s.vel.z, s.bank
                ));
            }
        }
        text
    }

    /// Loads what `to_text` wrote; None if anything is damaged.
    pub fn from_text(text: &str) -> Option<Shadow> {
        let mut lines = text.lines();
        if lines.next()? != "eyrie-shadow 1" {
            return None;
        }
        let mut shadow = Shadow::default();
        for line in lines {
            if line == "run" {
                shadow.runs.push(Vec::new());
                continue;
            }
            let v: Vec<f32> = line
                .split(' ')
                .map(|f| {
                    f.parse::<f32>()
                        .ok()
                        .filter(|x| x.is_finite() && x.abs() < 1e6)
                })
                .collect::<Option<_>>()?;
            let [x, y, z, vx, vy, vz, bank] = v.as_slice() else {
                return None;
            };
            shadow.runs.last_mut()?.push(Sample {
                pos: vec3(*x, *y, *z),
                vel: vec3(*vx, *vy, *vz),
                bank: *bank,
            });
        }
        (shadow.samples() <= MAX_SAMPLES * 2).then_some(shadow)
    }
}

/// How one flown clip went.
#[derive(Clone, Copy, Debug, Default)]
pub struct Engagement {
    pub strikes: u32,
    /// Closest the feet got, metres.
    pub closest: f32,
    /// What selection maximises.
    pub fitness: f32,
}

/// Where the recording is `t` seconds into a clip, moved into open sky.
fn playback(clip: &[Sample], origin: Vec3, t: f32) -> (Vec3, Vec3, f32) {
    let k = (t / SAMPLE_DT).max(0.0);
    let i = (k as usize).min(clip.len().saturating_sub(2));
    match (clip.get(i), clip.get(i + 1)) {
        (Some(a), Some(b)) => {
            let f = (k - i as f32).clamp(0.0, 1.0);
            (
                a.pos + (b.pos - a.pos) * f + origin,
                a.vel + (b.vel - a.vel) * f,
                a.bank,
            )
        }
        _ => (origin, vec3(0.0, 0.0, 0.0), 0.0),
    }
}

/// Flies one pursuit of a recorded clip. `angle` sets where the ace starts.
pub fn engage(world: &World, ace: Option<&Brain>, clip: &[Sample], angle: f32) -> Engagement {
    let Some(first) = clip.first() else {
        return Engagement::default();
    };
    let origin = vec3(0.0, 1800.0, 0.0) - first.pos;
    let (t0, _, _) = playback(clip, origin, 0.0);
    let start = t0 + vec3(angle.cos() * 110.0, 30.0, angle.sin() * 110.0);
    let heading = (t0.x - start.x).atan2(-(t0.z - start.z));
    let mut bird = Bird::new(PEREGRINE, start, heading, PEREGRINE.v_best * 1.7);
    bird.no_ground = true;
    let ticks = ((clip.len() - 1) as f32 * SAMPLE_DT / STEP) as usize;
    let mut intent = Intent::default();
    let mut out = Engagement {
        closest: f32::MAX,
        ..Engagement::default()
    };
    let mut pass_best = f32::MAX;
    let mut last = bird.feet();
    let finish_pass = |best: f32, out: &mut Engagement| {
        if best < REACH {
            out.strikes += 1;
            out.fitness += 10.0;
        }
        out.fitness += (1.0 - best / 25.0).max(0.0);
    };
    for tick in 0..ticks {
        let t = tick as f32 * STEP;
        let (tp, tv, tb) = playback(clip, origin, t);
        if intent.urgent || tick % 24 == 0 {
            intent = ai::attack(&bird, tp, tv, vec3(0.0, 0.0, 0.0), tb, ace);
        }
        bird.ctrl = ai::controls(&bird, &intent, world);
        bird.step(world, STEP);
        let feet = bird.feet();
        let d = crate::sortie::swept(last - tp, feet - tp);
        last = feet;
        out.closest = out.closest.min(d);
        if d < pass_best {
            pass_best = d;
        } else if d > pass_best + 6.0 && pass_best < 40.0 {
            finish_pass(pass_best, &mut out);
            pass_best = f32::MAX;
        }
    }
    finish_pass(pass_best, &mut out);
    out
}

/// One candidate's average over a set of clips and starting angles.
fn average(world: &World, ace: Option<&Brain>, clips: &[(&[Sample], f32)]) -> Engagement {
    let mut sum = Engagement::default();
    for (clip, angle) in clips {
        let e = engage(world, ace, clip, *angle);
        sum.strikes += e.strikes;
        sum.closest += e.closest;
        sum.fitness += e.fitness;
    }
    let n = clips.len().max(1) as f32;
    sum.closest /= n;
    sum.fitness /= n;
    sum
}

/// Where evolution has got to.
#[derive(Clone)]
pub struct Report {
    pub generation: u32,
    pub best: Brain,
    /// Held-out score of the best ace and of the plain rules.
    pub held_ace: Engagement,
    pub held_rules: Engagement,
}

/// Runs evolution, calling `report` every few generations; `stop` ends it
/// within one generation. Scoring is spread across `workers` threads, and the result
/// does not depend on how many there are.
pub fn evolve(
    seed: u64,
    shadow: &Shadow,
    generations: u32,
    workers: usize,
    stop: &AtomicBool,
    mut report: impl FnMut(&Report),
) -> Option<Report> {
    let (train, held) = shadow.split();
    if train.is_empty() || held.is_empty() {
        return None;
    }
    let world = World::still(seed);
    let mut rng = Rng::new(seed ^ 0xACE5);
    let mut population: Vec<Brain> = (0..POPULATION)
        .map(|i| {
            let scale = if i == 0 { 0.0 } else { 0.06 };
            Brain::scaled(&ACE_LAYOUT, seed ^ (i as u64 * 7907), scale)
        })
        .collect();
    let held_set: Vec<(&[Sample], f32)> = (0..12)
        .filter_map(|k| {
            held.get(k * held.len() / 12)
                .map(|c| (*c, k as f32 * 2.399))
        })
        .collect();
    let held_rules = average(&world, None, &held_set);
    let mut last = None;
    for generation in 1..=generations {
        // Every candidate faces the same clips this generation; the clips
        // change between generations so no one memorises a clip.
        let set: Vec<(&[Sample], f32)> = (0..CLIPS_PER_GEN)
            .filter_map(|_| {
                let clip = train.get(rng.below(train.len()))?;
                Some((*clip, rng.range(0.0, std::f32::consts::TAU)))
            })
            .collect();
        let chunk = population.len().div_ceil(workers.max(1));
        let score = |brains: &[Brain]| -> Vec<f32> {
            brains
                .iter()
                .map(|b| average(&world, Some(b), &set).fitness)
                .collect()
        };
        // A worker the system refuses is scored here instead: same numbers.
        let scores: Vec<f32> = thread::scope(|scope| {
            let score = &score;
            let workers: Vec<_> = population
                .chunks(chunk)
                .map(|brains| {
                    let worker = thread::Builder::new().spawn_scoped(scope, move || score(brains));
                    (brains, worker)
                })
                .collect();
            workers
                .into_iter()
                .flat_map(|(brains, worker)| match worker {
                    Ok(w) => w.join().unwrap_or_else(|_| vec![0.0; brains.len()]),
                    Err(_) => score(brains),
                })
                .collect()
        });
        let mut order: Vec<usize> = (0..population.len()).collect();
        order.sort_by(|a, b| {
            let (x, y) = (
                scores.get(*a).copied().unwrap_or(0.0),
                scores.get(*b).copied().unwrap_or(0.0),
            );
            y.total_cmp(&x)
        });
        let elite: Vec<Brain> = order
            .iter()
            .take(ELITE)
            .filter_map(|&i| population.get(i).cloned())
            .collect();
        let best = elite.first().cloned()?;
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if generation % 5 == 0 || generation == generations {
            let r = Report {
                generation,
                held_ace: average(&world, Some(&best), &held_set),
                held_rules,
                best: best.clone(),
            };
            report(&r);
            last = Some(r);
        }
        let mut next = elite.clone();
        while next.len() < POPULATION {
            let (Some(a), Some(b)) = (
                elite.get(rng.below(elite.len())),
                elite.get(rng.below(elite.len())),
            ) else {
                break;
            };
            let mut child = a.crossover(b, &mut rng);
            child.mutate(&mut rng, 0.05);
            next.push(child);
        }
        population = next;
    }
    last
}

/// Evolution running in the background while the game plays.
struct Forge {
    stop: Arc<AtomicBool>,
    results: Receiver<Report>,
    handle: Option<JoinHandle<()>>,
}

impl Forge {
    /// None if the system will not give us a thread: no aces this time.
    fn start(seed: u64, shadow: Shadow, generations: u32) -> Option<Forge> {
        let stop = Arc::new(AtomicBool::new(false));
        let (send, results) = channel();
        let halt = stop.clone();
        let handle = thread::Builder::new()
            .spawn(move || {
                evolve(seed, &shadow, generations, WORKERS, &halt, |r| {
                    let _ = send.send(r.clone());
                });
            })
            .ok()?;
        Some(Forge {
            stop,
            results,
            handle: Some(handle),
        })
    }
}

impl Drop for Forge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// The game's view of all this: the recording, the best ace so far.
#[derive(Default)]
pub struct Aces {
    pub shadow: Shadow,
    pub report: Option<Report>,
    forge: Option<Forge>,
    /// Generations run across every recording.
    pub generations: u32,
    /// Thread results that have been folded into `generations`.
    since: u32,
}

impl Aces {
    /// A new sortie's flight joins the recording, one run per unbroken
    /// stretch of sight, and evolution starts over it.
    pub fn add_flight(&mut self, seed: u64, runs: Vec<Vec<Sample>>) {
        for run in runs {
            self.shadow.add(run);
        }
        self.forge = None;
        self.since = 0;
        if self.shadow.clips().len() >= 12 {
            self.forge = Forge::start(
                seed ^ self.generations as u64,
                self.shadow.clone(),
                GENERATIONS,
            );
        }
    }

    /// Takes in whatever the workers have finished.
    pub fn poll(&mut self) {
        let Some(forge) = &self.forge else { return };
        while let Ok(r) = forge.results.try_recv() {
            self.generations = self
                .generations
                .saturating_add(r.generation.saturating_sub(self.since));
            self.since = r.generation;
            self.report = Some(r);
        }
    }

    /// The ace a rival may fly with, if one has beaten the rules on flying
    /// it was never trained on.
    pub fn champion(&self) -> Option<Arc<Brain>> {
        let r = self.report.as_ref()?;
        (r.held_ace.fitness > r.held_rules.fitness).then(|| Arc::new(r.best.clone()))
    }

    pub fn to_text(&self) -> String {
        match &self.report {
            Some(r) => format!(
                "eyrie-aces 1\n{} {} {} {} {} {} {} {}\n{}",
                self.generations,
                r.generation,
                r.held_ace.strikes,
                r.held_ace.closest,
                r.held_ace.fitness,
                r.held_rules.strikes,
                r.held_rules.closest,
                r.held_rules.fitness,
                r.best.to_text()
            ),
            None => "eyrie-aces 1\n0\n".to_string(),
        }
    }

    /// Loads what `to_text` wrote; None if anything is damaged.
    pub fn from_text(text: &str) -> Option<Aces> {
        let mut parts = text.splitn(3, '\n');
        if parts.next()? != "eyrie-aces 1" {
            return None;
        }
        let head = parts.next()?;
        if head == "0" {
            return Some(Aces::default());
        }
        let fields: Vec<&str> = head.split(' ').collect();
        let [gens, generation, a_s, a_c, a_f, r_s, r_c, r_f] = fields.as_slice() else {
            return None;
        };
        let count = |x: &str| x.parse::<u32>().ok();
        let real = |x: &str| x.parse::<f32>().ok().filter(|v| v.is_finite());
        let (gens, generation) = (count(gens)?, count(generation)?);
        if generation > GENERATIONS || generation > gens {
            return None;
        }
        let best = Brain::from_text(parts.next()?)?;
        if best.layout() != ACE_LAYOUT {
            return None;
        }
        let eng = |strikes: &str, closest: &str, fitness: &str| {
            Some(Engagement {
                strikes: count(strikes)?,
                closest: real(closest)?,
                fitness: real(fitness)?,
            })
        };
        Some(Aces {
            generations: gens,
            report: Some(Report {
                generation,
                best,
                held_ace: eng(a_s, a_c, a_f)?,
                held_rules: eng(r_s, r_c, r_f)?,
            }),
            ..Aces::default()
        })
    }
}
