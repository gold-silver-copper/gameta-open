//! Four-operator FM (phase modulation). Each operator is a sine with its own
//! frequency ratio, level and envelope; a routing says which operators
//! modulate which and which are heard. Operators only modulate lower ones,
//! so one pass from the top computes a sample.
//!
//! As on a DX7, the keyboard scales what a patch says: a higher note's
//! envelopes run faster (its rate scaling) and its modulators are softer
//! (its level scaling, so a high note is no brighter for being high), and
//! the operator that feeds back on itself is fed the mean of its last two
//! samples, which keeps a deep feedback from breaking into noise. The
//! numbers are the DX7's as the msfa engine of Dexed works them
//! (`source/msfa/dx7note.cc`, `ScaleRate` and `ScaleCurve`, and
//! `fm_core.cc`), re-derived here for a continuous note and in seconds,
//! under their licence:
//!
//! ```text
//! Copyright 2016-2025 Pascal Gauthier.
//! Copyright 2012 Google Inc.
//!
//! Licensed under the Apache License, Version 2.0 (the "License");
//! you may not use this file except in compliance with the License.
//! You may obtain a copy of the License at
//!
//!      http://www.apache.org/licenses/LICENSE-2.0
//!
//! Unless required by applicable law or agreed to in writing, software
//! distributed under the License is distributed on an "AS IS" BASIS,
//! WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//! See the License for the specific language governing permissions and
//! limitations under the License.
//! ```

use super::{Adsr, TAU, envelope};
use dsp::Vibrato;
use dsp::env::Stage;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Op {
    /// Frequency as a multiple of the note's.
    pub ratio: f32,
    /// Added in Hz (a fixed-pitch or slightly beating operator).
    pub hz: f32,
    /// A carrier's loudness, or a modulator's index in radians.
    pub level: f32,
    pub env: Adsr,
    /// How much velocity scales it, 0..1.
    pub vel: f32,
}

pub const fn op(ratio: f32, level: f32, env: Adsr) -> Op {
    Op {
        ratio,
        hz: 0.0,
        level,
        env,
        vel: 0.5,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fm {
    pub ops: [Op; 4],
    /// `mods[i]`: bit j set when op j modulates op i (j > i).
    pub mods: [u8; 4],
    /// Bit i set when op i is heard.
    pub carriers: u8,
    /// Op 3 modulates itself this much.
    pub feedback: f32,
    pub vibrato: Vibrato,
    /// Seconds to slide between notes on a mono voice.
    pub glide: f32,
    /// Semitones the note falls into place from (a bend at the start).
    pub scoop: f32,
    pub gain: f32,
}

impl Fm {
    /// 3 -> 2 -> 1 -> 0, op 0 heard.
    pub const STACK: ([u8; 4], u8) = ([0b0010, 0b0100, 0b1000, 0], 0b0001);
    /// (1 -> 0) + (3 -> 2), ops 0 and 2 heard.
    pub const PAIRS: ([u8; 4], u8) = ([0b0010, 0, 0b1000, 0], 0b0101);
    /// 3 -> 2 -> 0 and 1 -> 0.
    pub const TREE: ([u8; 4], u8) = ([0b0110, 0, 0b1000, 0], 0b0001);
}

/// The rate scaling every operator has: a DX7's sensitivity 0..7. A
/// rate goes up a quarter of an octave (one of the DX7's `qrate` steps)
/// for every eighth of this for each three semitones up the keyboard.
const RATE_SCALING: f32 = 3.0;
/// The note a patch's times and levels are written at: there they are
/// as written.
const WRITTEN_AT: f32 = 60.0;
/// What a modulator loses for each octave a note is over [`WRITTEN_AT`]
/// (dB): the DX7's linear right curve at a depth of 25 or so, each of
/// its steps 0.75 dB.
const LEVEL_SCALING: f32 = 1.5;

/// How much faster a note's envelopes run at MIDI `note` than at
/// [`WRITTEN_AT`]: the DX7's `ScaleRate`, `x = note / 3 - 7` held to
/// 0..31, its rate `sensitivity * x / 8` quarter octaves up.
fn rate_scale(note: f32) -> f32 {
    let steps = |n: f32| RATE_SCALING * (n / 3.0 - 7.0).clamp(0.0, 31.0) / 8.0;
    ((steps(note) - steps(WRITTEN_AT)) / 4.0).exp2()
}

/// What a modulator's level is times at MIDI `note`.
fn level_scale(note: f32) -> f32 {
    let over = ((note - WRITTEN_AT) / 12.0).max(0.0);
    10f32.powf(-LEVEL_SCALING * over / 20.0)
}

/// `env` with its times run `k` times faster.
fn faster(env: Adsr, k: f32) -> Adsr {
    Adsr {
        a: env.a / k,
        d: env.d / k,
        r: env.r / k,
        ..env
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FmVoice {
    pub patch: Fm,
    rate: f32,
    /// Its note's own pitch, as a ratio (a bend of its own).
    pub push: f32,
    /// How much faster its envelopes run and how soft its modulators are,
    /// for the note it was struck on.
    speed: f32,
    level: f32,
    phase: [f32; 4],
    env: [dsp::Adsr; 4],
    out: [f32; 4],
    fb: [f32; 2],
    pub hz: f32,
    target: f32,
    vel: f32,
    t: f32,
    vib: f32,
}

impl FmVoice {
    /// The note just struck, as it is `age` samples in (a note entered
    /// late): its envelopes there, never run sample by sample.
    pub fn enter(&mut self, age: u64) {
        for e in &mut self.env {
            e.advance(age);
        }
    }

    pub fn new(rate: f32, patch: Fm, hz: f32, vel: f32) -> FmVoice {
        let rate = dsp::rate(rate);
        let hz = finite(hz, 440.0);
        let scoop = 2f32.powf(-finite(patch.scoop, 0.0) / 12.0);
        let mut v = FmVoice {
            patch,
            rate,
            push: 1.0,
            speed: 1.0,
            level: 1.0,
            phase: [0.0; 4],
            env: [envelope(rate); 4],
            out: [0.0; 4],
            fb: [0.0; 2],
            hz: hz * scoop,
            target: hz,
            vel: finite(vel, 0.0),
            t: 0.0,
            vib: 0.0,
        };
        v.start();
        v
    }

    /// Every envelope from where it is, scaled for its note (the one it
    /// is heading for).
    fn start(&mut self) {
        let note = 69.0 + 12.0 * (self.target.max(1.0) / 440.0).log2();
        let note = finite(note, WRITTEN_AT);
        self.speed = rate_scale(note);
        self.level = level_scale(note);
        for (e, o) in self.env.iter_mut().zip(self.patch.ops.iter()) {
            faster(o.env, self.speed).start(e);
        }
    }

    /// A new pitch on a held voice: glide to it without starting over.
    pub fn slide(&mut self, hz: f32, vel: f32) {
        if !hz.is_finite() {
            return;
        }
        self.target = hz;
        self.vel = self.vel.max(finite(vel, 0.0) * 0.8);
        if self.patch.glide <= 0.0 {
            self.hz = hz;
        }
    }

    pub fn retrigger(&mut self, hz: f32, vel: f32) {
        if !hz.is_finite() {
            return;
        }
        self.slide(hz, vel);
        self.start();
    }

    pub fn release(&mut self) {
        for e in &mut self.env {
            e.gate(false);
        }
    }

    pub fn done(&self) -> bool {
        self.patch
            .ops
            .iter()
            .zip(self.env.iter())
            .enumerate()
            .all(|(i, (_, e))| self.patch.carriers & (1 << i) == 0 || e.done())
    }

    pub fn releasing(&self) -> bool {
        self.env
            .first()
            .is_some_and(|e| e.stage() == Stage::Release)
    }

    /// One sample; `bright` scales every modulator's index.
    pub fn next(&mut self, bright: f32) -> f32 {
        let bright = finite(bright, 0.0).max(0.0);
        // A scoop falls into place in its own time, also on a voice that
        // does not glide between notes.
        let scoop = 1.0 - (-1.0 / (0.04 * self.rate)).exp();
        let k = match (self.patch.glide > 0.0, self.patch.scoop != 0.0) {
            (true, scoops) => {
                let glide = 1.0 - (-1.0 / (self.patch.glide * self.rate)).exp();
                if scoops { glide.max(scoop) } else { glide }
            }
            (false, true) => scoop,
            (false, false) => 1.0,
        };
        self.hz += (self.target - self.hz) * k;
        self.t += 1.0 / self.rate;
        self.vib = (self.vib + self.patch.vibrato.rate / self.rate).fract();
        let hz = self.hz * self.push * self.patch.vibrato.ratio(self.t, self.vib);
        let mut sum = 0.0;
        for i in (0..4).rev() {
            let Some(o) = self.patch.ops.get(i) else {
                continue;
            };
            let mut pm = 0.0;
            let mask = self.patch.mods.get(i).copied().unwrap_or(0);
            for j in (i + 1)..4 {
                if mask & (1 << j) != 0 {
                    pm += self.out.get(j).copied().unwrap_or(0.0);
                }
            }
            if i == 3 {
                pm += self.patch.feedback * (self.fb[0] + self.fb[1]) * 0.5;
            }
            let env = self.env.get_mut(i).map_or(0.0, dsp::Adsr::sample);
            let carrier = self.patch.carriers & (1 << i) != 0;
            let velk = 1.0 - o.vel + o.vel * self.vel;
            let level = if carrier {
                o.level
            } else {
                o.level * bright * self.level
            } * env
                * velk;
            let ph = self.phase.get(i).copied().unwrap_or(0.0);
            let s = (TAU * ph + pm).sin() * level;
            if let Some(p) = self.phase.get_mut(i) {
                *p = (ph + (hz * o.ratio + o.hz) / self.rate).fract();
            }
            if let Some(out) = self.out.get_mut(i) {
                *out = s;
            }
            if i == 3 {
                self.fb = [s, self.fb[0]];
            }
            if carrier {
                sum += s;
            }
        }
        let y = sum * finite(self.patch.gain, 0.0);
        if y.is_finite() {
            y
        } else {
            // (Whatever a patch's numbers are, a voice does not carry a
            // non-finite sample on: it starts again from rest.)
            (self.phase, self.out, self.fb) = ([0.0; 4], [0.0; 4], [0.0; 2]);
            0.0
        }
    }
}

/// `x` if it is a number, else `or`.
fn finite(x: f32, or: f32) -> f32 {
    if x.is_finite() { x } else { or }
}
