//! The rivals' mind: a small network that learns how you fly (adapted from
//! murmur's flock mind).
//!
//! Ten times a second it looks at you as a rival could: your velocity, how
//! you are turning, your bank and load, your wing shape, your height over
//! the ground, and where the nearest rival is from you. It guesses where you
//! will be `HORIZON` seconds later. Straight-line extrapolation p + v t is the
//! baseline; the network predicts only what that misses: the breaks, zooms
//! and jinks that are your habits. When the moment comes the truth is known,
//! the guess is scored (before it is ever trained on, so the score is
//! held-out), and the example is trained on by gradient descent. Rivals aim
//! their passes at the point the mind expects you, and prey flees it.

use crate::brain::{Brain, Scratch};
use glam::{Vec3, vec3};
use seed::Rng;
use std::collections::VecDeque;

pub const LAYOUT: [usize; 3] = [17, 20, 3];
/// How far ahead the mind guesses, in seconds.
pub const HORIZON: f32 = 0.8;
const SAMPLE_EVERY: f32 = 0.1;
/// Metres of surprise that map to an output of 1.0.
const SCALE: f32 = 12.0;
const RATE: f32 = 0.04;
const REPLAY: usize = 1200;
/// How quickly the running scores forget (per sample).
const FORGET: f32 = 0.004;

/// What a rival can see of you.
#[derive(Clone, Copy)]
pub struct Sight {
    pub p: Vec3,
    pub v: Vec3,
    /// Change in velocity over the last sample, per second.
    pub accel: Vec3,
    /// Change in that acceleration since the sample before, per second.
    pub jerk: Vec3,
    pub bank: f32,
    pub load: f32,
    pub tuck: f32,
    pub flap: f32,
    /// Height above the ground or sea.
    pub agl: f32,
    /// The nearest rival, if one is within sight.
    pub rival: Option<Vec3>,
}

/// An orthonormal frame along a velocity: forward, right, up.
#[derive(Clone, Copy)]
pub struct Basis {
    pub f: Vec3,
    pub r: Vec3,
    pub u: Vec3,
}

impl Basis {
    pub fn along(v: Vec3) -> Basis {
        let f = if v.length() > 1e-3 {
            v.normalize_or_zero()
        } else {
            vec3(0.0, 0.0, -1.0)
        };
        let r = f.cross(Vec3::Y);
        let r = if r.length() > 1e-3 {
            r.normalize_or_zero()
        } else {
            vec3(1.0, 0.0, 0.0)
        };
        Basis {
            f,
            r,
            u: r.cross(f),
        }
    }
    pub fn local(&self, d: Vec3) -> [f32; 3] {
        [d.dot(self.f), d.dot(self.r), d.dot(self.u)]
    }
    pub fn world(&self, l: [f32; 3]) -> Vec3 {
        self.f * l[0] + self.r * l[1] + self.u * l[2]
    }
}

pub fn features(s: &Sight) -> ([f32; 17], Basis) {
    let b = Basis::along(s.v);
    let acc = b.local(s.accel);
    let jerk = b.local(s.jerk);
    let speed = s.v.length();
    let squash = |x: f32| x.clamp(-1.5, 1.5);
    let rival = s.rival.map(|r| b.local(r - s.p));
    let [rx, ry, rz] = rival.unwrap_or([0.0; 3]);
    (
        [
            squash(speed / 30.0),
            squash(s.v.y / 25.0),
            s.bank.sin(),
            s.bank.cos(),
            squash(s.load / 4.0),
            s.tuck,
            s.flap,
            squash(acc[0] / 15.0),
            squash(acc[1] / 15.0),
            squash(acc[2] / 15.0),
            squash(jerk[1] / 60.0),
            squash(jerk[2] / 60.0),
            squash(s.agl / 150.0 - 0.6),
            squash(rx / 80.0),
            squash(ry / 80.0),
            squash(rz / 80.0),
            if rival.is_some() { 1.0 } else { -1.0 },
        ],
        b,
    )
}

struct Pending {
    at: f64,
    input: [f32; 17],
    basis: Basis,
    p: Vec3,
    v: Vec3,
    guess: [f32; 3],
}

pub struct Mind {
    pub brain: Brain,
    pending: VecDeque<Pending>,
    replay: Vec<([f32; 17], [f32; 3])>,
    cursor: usize,
    /// Running mean error of the mind's guesses, metres.
    pub err_mind: f32,
    /// Running mean error of straight-line extrapolation, metres.
    pub err_line: f32,
    pub samples: u64,
    /// Sorties flown against this mind.
    pub hunts: u32,
    clock: f64,
    next_sample: f64,
    last_sample: f64,
    last_p: Option<Vec3>,
    last_v: Option<Vec3>,
    accel: Vec3,
    jerk: Vec3,
    scratch: Scratch,
    rng: Rng,
    /// The last thing the mind thought, for the HUD's diagram.
    pub last_input: [f32; 17],
    /// Off only in tests that score a mind without letting it learn.
    pub learning: bool,
}

impl Mind {
    pub fn new(seed: u64) -> Mind {
        Mind::with_brain(Brain::scaled(&LAYOUT, seed ^ 0x5EED, 0.15), seed)
    }

    fn with_brain(brain: Brain, seed: u64) -> Mind {
        Mind {
            brain,
            pending: VecDeque::new(),
            replay: Vec::new(),
            cursor: 0,
            err_mind: 0.0,
            err_line: 0.0,
            samples: 0,
            hunts: 0,
            clock: 0.0,
            next_sample: 0.0,
            last_sample: 0.0,
            last_p: None,
            last_v: None,
            accel: vec3(0.0, 0.0, 0.0),
            jerk: vec3(0.0, 0.0, 0.0),
            scratch: Scratch::default(),
            rng: Rng::new(seed ^ 0x3141),
            last_input: [0.0; 17],
            learning: true,
        }
    }

    /// Forgets the sortie in progress (not what was learned).
    pub fn begin(&mut self) {
        self.pending.clear();
        self.clock = 0.0;
        self.next_sample = 0.0;
        self.last_sample = 0.0;
        self.last_p = None;
        self.last_v = None;
        self.accel = vec3(0.0, 0.0, 0.0);
        self.jerk = vec3(0.0, 0.0, 0.0);
    }

    fn guess(&mut self, input: &[f32; 17]) -> [f32; 3] {
        let out = self.brain.think_into(input, &mut self.scratch);
        let at = |i: usize| out.get(i).copied().filter(|x| x.is_finite()).unwrap_or(0.0);
        [at(0), at(1), at(2)]
    }

    /// Where the mind expects you in `HORIZON` seconds.
    pub fn ghost(&mut self, s: &Sight) -> Vec3 {
        let (input, basis) = features(&Sight {
            accel: self.accel,
            jerk: self.jerk,
            ..*s
        });
        self.last_input = input;
        let g = self.guess(&input);
        s.p + s.v * HORIZON + basis.world([g[0] * SCALE, g[1] * SCALE, g[2] * SCALE])
    }

    /// Watches you for `dt` seconds: called every physics tick, so a guess
    /// is scored at its own deadline, with your position interpolated to that
    /// instant, whenever features happen to be sampled. Samples keep a fixed
    /// schedule; the mind works out your acceleration and jerk itself from the
    /// time that really passed (those fields of `s` are ignored here and in `ghost`).
    pub fn watch(&mut self, dt: f32, s: &Sight) {
        let before = self.clock;
        self.clock += f64::from(dt);
        self.resolve(before, s);
        self.last_p = Some(s.p);
        if self.clock + 1e-6 < self.next_sample {
            return;
        }
        self.next_sample += f64::from(SAMPLE_EVERY);
        if self.next_sample <= self.clock {
            self.next_sample = self.clock + f64::from(SAMPLE_EVERY);
        }
        let dt_s = (self.clock - self.last_sample) as f32;
        let accel = match self.last_v {
            Some(v) if dt_s > 1e-4 => (s.v - v) * (1.0 / dt_s),
            _ => vec3(0.0, 0.0, 0.0),
        };
        if dt_s > 1e-4 {
            self.jerk = (accel - self.accel) * (1.0 / dt_s);
        }
        self.last_sample = self.clock;
        self.last_v = Some(s.v);
        self.accel = accel;
        let seen = Sight {
            accel,
            jerk: self.jerk,
            ..*s
        };
        let (input, basis) = features(&seen);
        let guess = self.guess(&input);
        self.pending.push_back(Pending {
            at: self.clock,
            input,
            basis,
            p: s.p,
            v: s.v,
            guess,
        });
    }

    /// Scores every guess whose deadline fell in this tick (`before`..clock).
    fn resolve(&mut self, before: f64, s: &Sight) {
        let horizon = f64::from(HORIZON);
        while let Some(first) = self.pending.front() {
            let due_at = first.at + horizon;
            if due_at > self.clock + 1e-9 {
                break;
            }
            let Some(due) = self.pending.pop_front() else {
                break;
            };
            let span = self.clock - before;
            let k = if span > 1e-9 {
                ((due_at - before) / span).clamp(0.0, 1.0) as f32
            } else {
                1.0
            };
            let then = self.last_p.map_or(s.p, |p| p + (s.p - p) * k);
            // The true miss in metres; only the training target is clipped.
            let surprise = due.basis.local(then - (due.p + due.v * HORIZON));
            let length = |a: f32, b: f32, c: f32| (a * a + b * b + c * c).sqrt();
            let [sf, sr, su] = surprise;
            let [gf, gr, gu] = due.guess;
            let line = length(sf, sr, su);
            let miss = length(sf - gf * SCALE, sr - gr * SCALE, su - gu * SCALE);
            let target = surprise.map(|x| (x / SCALE).clamp(-0.95, 0.95));
            let k = if self.samples < 50 {
                1.0 / (self.samples + 1) as f32
            } else {
                FORGET
            };
            self.err_mind += (miss - self.err_mind) * k;
            self.err_line += (line - self.err_line) * k;
            self.samples += 1;
            if self.replay.len() < REPLAY {
                self.replay.push((due.input, target));
            } else if let Some(slot) = self.replay.get_mut(self.cursor % REPLAY) {
                *slot = (due.input, target);
            }
            self.cursor = self.cursor.wrapping_add(1);
        }
    }

    /// A few steps of gradient descent on remembered examples.
    pub fn train(&mut self, steps: usize) {
        if !self.learning {
            return;
        }
        for _ in 0..steps {
            let i = self.rng.below(self.replay.len());
            if let Some((input, target)) = self.replay.get(i).copied() {
                self.brain.learn(&input, &target, RATE);
            }
        }
    }

    /// Starts the running scores afresh (what was learned stays), so a test
    /// can score a mind on a held-out flight alone.
    #[cfg(test)]
    pub fn restart_scores(&mut self) {
        self.samples = 0;
        self.err_mind = 0.0;
        self.err_line = 0.0;
    }

    /// How much of your flying the mind predicts that a straight line does
    /// not: 0 is no better than the line, 1 is perfect.
    pub fn reading(&self) -> f32 {
        if self.samples < 30 || self.err_line < 1e-3 {
            return 0.0;
        }
        (1.0 - self.err_mind / self.err_line).clamp(0.0, 1.0)
    }

    pub fn to_text(&self) -> String {
        format!(
            "eyrie-mind 1\nhunts {}\nsamples {}\nerror {} {}\n{}",
            self.hunts,
            self.samples,
            self.err_mind,
            self.err_line,
            self.brain.to_text()
        )
    }

    /// Loads what `to_text` wrote; None if anything is damaged.
    pub fn from_text(text: &str, seed: u64) -> Option<Mind> {
        let mut lines = text.splitn(5, '\n');
        if lines.next()? != "eyrie-mind 1" {
            return None;
        }
        let field = |line: Option<&str>, name: &str| -> Option<String> {
            line?
                .strip_prefix(name)?
                .strip_prefix(' ')
                .map(str::to_string)
        };
        let hunts: u32 = field(lines.next(), "hunts")?.parse().ok()?;
        let samples: u64 = field(lines.next(), "samples")?.parse().ok()?;
        let errors = field(lines.next(), "error")?;
        let mut e = errors.split(' ').map(|x| {
            x.parse::<f32>()
                .ok()
                .filter(|x| x.is_finite() && *x >= 0.0 && *x < 1e6)
        });
        let (err_mind, err_line) = (e.next()??, e.next()??);
        let brain = Brain::from_text(lines.next()?)?;
        if brain.layout() != LAYOUT {
            return None;
        }
        let mut mind = Mind::with_brain(brain, seed);
        mind.hunts = hunts.min(1_000_000);
        mind.samples = samples.min(1 << 40);
        mind.err_mind = err_mind;
        mind.err_line = err_line;
        Some(mind)
    }
}
