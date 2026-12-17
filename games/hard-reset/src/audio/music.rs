//! The score: one generator, two moods, no loops. Runs on the real-time
//! thread, so everything here is fixed-size state; the two tables are
//! allocated once when the generator is built.
//!
//! Atmosphere (mode 1): a drifting Dorian drone, sparse FM bells that
//! thicken as the player moves, pipe organ that swells indoors.
//! Extreme (mode 2): a 166-182 bpm step sequencer. Every four bars it picks
//! a section from how hard the player is moving and acting: organ intro,
//! breakbeat, drop (reese bass and ring-modulated clangs), blast (tremolo
//! riff over a blast beat). Patterns are derived from a hash of the phrase,
//! so bars mutate and fills, stutters and harmony never repeat exactly.
use super::{noise, tail};
use play::SR;
use std::f32::consts::TAU;

const TABLE: usize = 2048;
const ECHO: usize = 16_384;
const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const PHRYGIAN: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];

/// What the score listens to. `mode` 0 silent, 1 atmosphere, 2 extreme;
/// the rest are 0..1: speed, recent player activity, enclosure.
#[derive(Clone, Copy)]
pub struct Cues {
    pub tuning: super::design::Tuning,
    pub mode: f32,
    pub drive: f32,
    pub heat: f32,
    pub room: f32,
}

/// One period of a small pipe rank: 8', 4', 2 2/3', 2', 1 1/3', 1'.
struct Rank(Vec<f32>);
impl Default for Rank {
    fn default() -> Self {
        let stops = [
            (1.0, 1.0),
            (2.0, 0.6),
            (3.0, 0.35),
            (4.0, 0.4),
            (6.0, 0.15),
            (8.0, 0.1),
        ];
        Self(
            (0..TABLE)
                .map(|i| {
                    let x = TAU * i as f32 / TABLE as f32;
                    stops
                        .iter()
                        .map(|(k, gain): &(f32, f32)| (x * k).sin() * gain)
                        .sum::<f32>()
                        / 2.6
                })
                .collect(),
        )
    }
}

struct Echo(Vec<f32>);
impl Default for Echo {
    fn default() -> Self {
        Self(vec![0.0; ECHO])
    }
}

fn hash(a: u32) -> u32 {
    let mut x = a.wrapping_mul(0x9E37_79B1);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA77);
    x ^ (x >> 13)
}

fn pick<T: Copy + Default>(of: &[T], i: u32) -> T {
    of.get(i as usize % of.len().max(1))
        .copied()
        .unwrap_or_default()
}

/// Called on note events only, never per sample.
fn note(scale: &[i32; 7], degree: u32, base: f32) -> f32 {
    let semis = pick(scale, degree % 7) + 12 * (degree / 7) as i32;
    base * 2f32.powf(semis as f32 / 12.0)
}

fn glide(value: &mut f32, target: f32, rate: f32) {
    let delta = target - *value;
    if delta.abs() < 0.0001 {
        *value = target;
    } else {
        *value += delta * rate;
    }
}

fn wave(table: &[f32], phase: f32) -> f32 {
    let x = phase * TABLE as f32;
    let i = x as usize;
    let a = table.get(i % TABLE).copied().unwrap_or(0.0);
    let b = table.get((i + 1) % TABLE).copied().unwrap_or(0.0);
    a + (b - a) * x.fract()
}

fn saw(phase: &mut f32, hz: f32) -> f32 {
    *phase += hz / SR;
    *phase -= phase.floor();
    *phase * 2.0 - 1.0
}

#[derive(Clone, Copy, Default)]
struct Bell {
    phase: f32,
    hz: f32,
    env: f32,
    pan: f32,
}

#[derive(Default)]
pub struct Music {
    seed: u32,
    atmos: f32,
    extreme: f32,
    energy: f32,
    rank: Rank,
    echo: Echo,
    head: usize,
    filled: usize,
    pipes: [f32; 3],
    pipe_hz: [f32; 3],
    swell: f32,
    gain: f32,
    // Atmosphere.
    slot: f32,
    count: u32,
    root: u32,
    lfo: f32,
    drone: [f32; 2],
    drone_hz: f32,
    drone_to: f32,
    bells: [Bell; 3],
    voice: u32,
    // Extreme.
    beat: f32,
    pub step: u32,
    cycle: u32,
    pub section: u32,
    pub key: u32,
    variation: u32,
    sub: bool,
    stutter: bool,
    kick: f32,
    kick_phase: f32,
    snare: f32,
    tone: f32,
    band: f32,
    hat: f32,
    clang: f32,
    clang_phase: [f32; 2],
    bass: [f32; 2],
    bass_hz: f32,
    bass_env: f32,
    bass_low: f32,
    riff: [f32; 3],
    riff_hz: [f32; 3],
    riff_env: f32,
    riff_low: f32,
    riser: f32,
    hold: f32,
    crush: u32,
}

impl Music {
    /// One stereo sample, each channel within +-0.24. Exactly silent, and
    /// nearly free, while the mode is 0 and the last fade has finished.
    pub fn tick(&mut self, c: Cues) -> (f32, f32) {
        glide(
            &mut self.atmos,
            if (c.mode - 1.0).abs() < 0.5 { 1.0 } else { 0.0 },
            0.00004,
        );
        glide(
            &mut self.extreme,
            if c.mode > 1.5 { 1.0 } else { 0.0 },
            0.00004,
        );
        if self.atmos == 0.0 && self.extreme == 0.0 {
            // Forget the delay in constant time. Each tap stays silent until
            // its entire history has been replaced since the last fade-out.
            if self.filled != 0 {
                self.filled = 0;
                self.swell = 0.0;
                self.hold = 0.0;
                self.kick = 0.0;
                self.snare = 0.0;
                self.hat = 0.0;
                self.clang = 0.0;
                self.bass_env = 0.0;
                self.riff_env = 0.0;
                self.stutter = false;
                self.bells = [Bell::default(); 3];
            }
            return (0.0, 0.0);
        }
        glide(&mut self.gain, c.tuning.gain, 0.004);
        let n = noise(&mut self.seed);
        glide(
            &mut self.energy,
            c.drive.max(c.heat).clamp(0.0, 1.0),
            0.00003,
        );
        let (mut l, mut r, mut send) = (0.0, 0.0, 0.0);
        if self.atmos > 0.0 {
            let (x, y, s) = self.atmosphere(c);
            l += x * self.atmos;
            r += y * self.atmos;
            send += s * self.atmos;
        }
        if self.extreme > 0.0 {
            let (x, y, s) = self.extremity(c, n);
            l += x * self.extreme;
            r += y * self.extreme;
            send += s * self.extreme;
        }
        // Organ: three pipes shared by both moods, louder under a roof.
        let mut pipe = [0.0; 3];
        for ((phase, hz), out) in self.pipes.iter_mut().zip(self.pipe_hz).zip(&mut pipe) {
            *phase += hz * c.tuning.pitch / SR;
            *phase -= phase.floor();
            *out = wave(&self.rank.0, *phase);
        }
        let [low, mid, high] = pipe;
        let stage = pick(&[0.9, 0.2, 0.12, 0.6], self.section) * (1.0 + 0.5 * c.room);
        let level = self.atmos * (0.15 + 0.45 * c.room) * (0.7 + 0.3 * self.lfo.sin())
            + self.extreme * stage;
        glide(&mut self.swell, level * c.tuning.organ, 0.0001);
        l += (low + mid * 0.7) * self.swell * 0.3;
        r += (mid * 0.7 + high) * self.swell * 0.3;
        send += (low + high) * self.swell * 0.06;
        // One feedback echo, read at two taps for width; longer tails indoors.
        let tap = |age| {
            if self.filled < age {
                0.0
            } else {
                self.echo
                    .0
                    .get((self.head + ECHO - age) % ECHO)
                    .copied()
                    .unwrap_or(0.0)
            }
        };
        let near = tap(ECHO);
        let far = tap(ECHO / 2);
        if let Some(cell) = self.echo.0.get_mut(self.head) {
            *cell = tail(send + near * (0.35 + 0.3 * c.room.clamp(0.0, 1.0)));
        }
        self.filled = (self.filled + 1).min(ECHO);
        self.head = (self.head + 1) % ECHO;
        (
            ((l + near * 0.5 * c.tuning.echo) * 1.3).tanh() * 0.24 * self.gain,
            ((r + far * 0.5 * c.tuning.echo) * 1.3).tanh() * 0.24 * self.gain,
        )
    }

    fn atmosphere(&mut self, c: Cues) -> (f32, f32, f32) {
        self.slot += c.tuning.rate * (2.2 + 1.4 * self.energy) / SR;
        if self.slot >= 1.0 {
            self.slot -= 1.0;
            self.count = self.count.wrapping_add(1);
            let h = hash(self.count ^ self.seed);
            if self.count % 40 == 1 {
                // The harmony wanders a step or a fourth every twenty seconds or so.
                self.root = (self.root + pick(&[3, 4, 2, 5, 6], h >> 20)) % 7;
                self.drone_to = note(&DORIAN, self.root, 73.42);
                for (hz, third) in self.pipe_hz.iter_mut().zip([0, 2, 4]) {
                    *hz = note(&DORIAN, self.root + third, 146.83);
                }
            }
            // Bells are rare at rest and gather with movement and activity.
            let chance = 0.1 + 0.45 * self.energy + 0.3 * c.heat;
            if ((h & 0xff) as f32) < chance * 255.0 {
                self.voice = (self.voice + 1) % 3;
                let degree = self.root + pick(&[0, 2, 4, 7, 9, 11, 4, 8], h >> 8) + 14;
                let bell = Bell {
                    phase: 0.0,
                    hz: note(&DORIAN, degree, 73.42),
                    env: 1.0,
                    pan: ((h >> 12) & 0xff) as f32 / 160.0 - 0.8,
                };
                if let Some(b) = self.bells.get_mut(self.voice as usize) {
                    *b = bell;
                }
            }
        }
        if self.drone_hz == 0.0 {
            self.drone_hz = self.drone_to;
        }
        glide(&mut self.drone_hz, self.drone_to, 0.00005);
        self.lfo = (self.lfo + TAU * 0.07 / SR) % TAU;
        let [root, fifth] = &mut self.drone;
        *root = (*root + TAU * c.tuning.pitch * self.drone_hz / SR) % TAU;
        *fifth = (*fifth + TAU * c.tuning.pitch * self.drone_hz * 1.502 / SR) % TAU;
        let drone =
            (root.sin() + 0.5 * fifth.sin() + 0.2 * (*root * 2.0 + 2.0 * self.lfo.sin()).sin())
                * (0.55 + 0.25 * self.lfo.sin());
        let (mut l, mut r, mut send) = (drone * 0.22, drone * 0.22, 0.0);
        for b in &mut self.bells {
            if b.env < 0.0004 {
                continue;
            }
            b.phase = (b.phase + TAU * b.hz * c.tuning.pitch / SR) % TAU;
            let s = (b.phase + 1.4 * b.env * (b.phase * 3.0).sin()).sin() * b.env * b.env;
            b.env *= 0.99995;
            l += s * (0.25 - 0.25 * b.pan);
            r += s * (0.25 + 0.25 * b.pan);
            send += s * 0.25;
        }
        (l, r, send)
    }

    fn thump(&mut self, level: f32) {
        self.kick = level;
        self.kick_phase = 0.0;
    }

    /// One sixteenth: choose the section on phrase boundaries, then trigger.
    fn advance(&mut self, heat: f32) {
        let (cell, bar) = (self.step % 16, self.step / 16);
        self.step = self.step.wrapping_add(1);
        self.sub = false;
        if cell == 0 && bar.is_multiple_of(4) {
            self.cycle = self.cycle.wrapping_add(1);
            let h = hash(self.cycle.wrapping_mul(7919) ^ self.seed);
            let tier = (self.energy * 3.99) as u32;
            self.section = match (tier, h % 3) {
                (0, _) | (1, 0) => 0,
                (1, _) | (2, 0) => 1,
                (2, _) | (_, 0) => 2,
                _ => 3,
            };
            self.key = (self.key + pick(&[0, 1, 3, 5, 6], h >> 8)) % 7;
            self.variation = h;
            for (hz, third) in self.pipe_hz.iter_mut().zip([0, 2, 4]) {
                *hz = note(&PHRYGIAN, self.key + third, 164.81);
            }
        }
        let v = hash(self.variation ^ (bar % 4).wrapping_mul(0x51));
        let bit = |k: u32| (v >> ((cell + k * 5) % 32)) & 1 == 1;
        let fill = bar % 4 == 3 && cell >= 8;
        self.stutter = false;
        match self.section {
            0 => {
                if cell == 0 {
                    self.thump(0.8);
                }
                if cell % 4 == 2 {
                    self.hat = 0.5;
                }
            }
            1 | 2 => {
                // A two-bar break of our own; hash bits add ghosts and shuffles.
                let kick = matches!((bar % 2, cell), (0, 0 | 10) | (1, 2 | 3 | 10))
                    || (bit(0) && matches!(cell, 6 | 7 | 13));
                if kick && !fill {
                    self.thump(1.0);
                }
                if matches!(cell, 4 | 12) {
                    self.snare = 1.0;
                } else if (bit(1) && matches!(cell, 9 | 15))
                    || (fill && (cell.is_multiple_of(2) || bit(2)))
                {
                    self.snare = 0.55;
                }
                self.hat = if cell.is_multiple_of(2) {
                    0.7
                } else if bit(3) {
                    0.6
                } else {
                    0.3
                };
                // Breakcore retrigger: the next half-step fires the snare again.
                self.stutter = (fill && heat > 0.3) || (bit(4) && cell == 15);
                if self.section == 2 {
                    if matches!(cell, 0 | 3 | 6 | 10) || (bit(5) && cell % 4 == 2) {
                        self.bass_hz = note(
                            &PHRYGIAN,
                            self.key + pick(&[0, 0, 1, 4, 6, 3], v >> (cell / 2)),
                            41.2,
                        );
                        self.bass_env = 1.0;
                    }
                    if cell % 8 == 6 || (bit(6) && cell == 11) {
                        self.clang = 1.0;
                    }
                }
            }
            _ => {
                // Blast beat under a tremolo-picked minor chord.
                self.thump(0.85);
                if cell % 2 == 1 {
                    self.snare = 0.6;
                }
                self.hat = 0.5;
                if cell.is_multiple_of(8) {
                    let f = note(
                        &PHRYGIAN,
                        self.key + pick(&[0, 5, 3, 1], bar + (v & 1)),
                        82.41,
                    );
                    self.riff_hz = [f, f * 1.1892, f * 1.4983];
                    self.bass_hz = f * 0.5;
                }
                self.riff_env = 1.0;
                self.bass_env = 1.0;
            }
        }
    }

    fn extremity(&mut self, c: Cues, n: f32) -> (f32, f32, f32) {
        self.beat += c.tuning.rate * (166.0 + 16.0 * self.energy) / (15.0 * SR);
        if self.beat >= 1.0 {
            self.beat -= 1.0;
            self.advance(c.heat);
        } else if self.stutter && !self.sub && self.beat >= 0.5 {
            self.sub = true;
            self.snare = 0.7;
        }
        // Drums: swept sine, noise with a shell tone, differenced noise.
        self.kick_phase = (self.kick_phase + TAU / SR * (46.0 + 190.0 * self.kick.powi(6))) % TAU;
        self.tone = (self.tone + TAU / SR * 188.0) % TAU;
        self.band += (n - self.band) * 0.32;
        let kick = self.kick_phase.sin() * self.kick * c.tuning.drums;
        let snare = (self.band * 0.9 + self.tone.sin() * 0.35) * self.snare * c.tuning.drums;
        let hat = (n - self.band) * self.hat * 0.22 * c.tuning.drums;
        self.kick = tail(self.kick * 0.9994);
        self.snare = tail(self.snare * 0.9991);
        self.hat = tail(self.hat * 0.9968);
        // Reese bass: two detuned saws, filter opening with energy, overdriven.
        let [a, b] = &mut self.bass;
        let bass_hz = self.bass_hz * c.tuning.pitch;
        let reese = saw(a, bass_hz) + saw(b, bass_hz * 1.011);
        self.bass_low += (reese - self.bass_low) * (0.02 + 0.1 * self.energy);
        let bass = (self.bass_low * 2.6).tanh() * self.bass_env;
        self.bass_env = tail(self.bass_env * 0.99985);
        let mut chord = 0.0;
        for (phase, hz) in self.riff.iter_mut().zip(self.riff_hz) {
            chord += saw(phase, hz * c.tuning.pitch);
        }
        self.riff_low += (chord - self.riff_low) * 0.22;
        let riff = (self.riff_low * 3.0).tanh()
            * self.riff_env
            * (0.6 + 0.4 * (self.beat * TAU * 2.0).cos());
        self.riff_env = tail(self.riff_env * 0.99996);
        // Industrial clang: two square waves at an inharmonic ratio, ring modulated.
        let [a, b] = &mut self.clang_phase;
        let clang = saw(a, 311.0).signum() * saw(b, 858.4).signum() * self.clang;
        self.clang = tail(self.clang * 0.9993);
        // Sample-and-hold crush of the low end, mixed in by activity.
        self.crush += 1;
        if self.crush >= 7 {
            self.crush = 0;
            self.hold = bass + clang + riff * 0.5;
        }
        // Noise riser through the last bar of every phrase.
        if (self.step.wrapping_sub(1) / 16) % 4 == 3 {
            glide(&mut self.riser, 1.0, 0.00002);
        } else {
            self.riser = 0.0;
        }
        let sweep = (n - self.band) * self.riser * self.riser * 0.12;
        let core = kick * 0.9 + snare * 0.75 + bass * 0.55 + clang * 0.3 + self.hold * c.heat * 0.4;
        let bus = (core * (1.0 + 1.5 * c.heat)).tanh() * 0.62;
        (
            bus + riff * 0.3 + hat + sweep,
            bus + riff * 0.3 - hat * 0.4 + sweep,
            snare * 0.3 + clang * 0.4,
        )
    }
}

#[cfg(test)]
#[test]
fn restart_requires_fresh_history_for_both_taps() {
    let mut score = Music::default();
    let mut c = Cues {
        mode: 2.0,
        drive: 0.0,
        heat: 0.0,
        room: 0.0,
        tuning: super::design::Controls::default().read(),
    };
    for _ in 0..ECHO + 17 {
        score.tick(c);
    }
    c.mode = 0.0;
    for _ in 0..(SR * 7.0) as usize {
        score.tick(c);
    }
    assert_eq!(score.filled, 0);
    score.echo.0.fill(f32::NAN);
    c.mode = 2.0;
    assert_no_alloc::assert_no_alloc(|| {
        for _ in 0..2 * ECHO {
            let (l, r) = score.tick(c);
            assert!(l.is_finite() && r.is_finite());
        }
    });
}
