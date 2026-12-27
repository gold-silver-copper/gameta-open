//! Modulated delays and all-passes: a string machine's ensemble, a chorus
//! (a flanger with feedback and a short delay) and a phaser. Their sweeps are
//! functions of the absolute frame (engine time: they run on through a seek
//! or a loop, as a hardware unit's would; a sweep locked to the song is a
//! song-clock source on a port). A change of rate keeps the sweep's phase
//! where it was while the part sounds; once the part is quiet, or reset, the
//! sweep is as a fresh part's at that rate, so a part woken from sleep sweeps
//! as one made new.

use crate::filter::{OnePole, TINY};
use crate::osc::sin_turns;
use crate::part::{Part, Table};
use crate::ring::{QuietRing, Ring};

/// A sweep at `rate` Hz whose phase at frame `t` is `offset + t rate / sr`.
#[derive(Clone, Copy, Debug, Default)]
struct Sweep {
    per_frame: f64,
    offset: f64,
}

impl Sweep {
    fn at(&self, t: u64) -> f32 {
        (self.offset + t as f64 * self.per_frame).rem_euclid(1.0) as f32
    }

    /// A new rate from frame `t` on; the phase there is kept unless `restart`.
    fn retime(&mut self, t: u64, per_frame: f64, restart: bool) {
        self.offset = if restart {
            0.0
        } else {
            f64::from(self.at(t)) - t as f64 * per_frame
        };
        self.per_frame = per_frame;
    }
}

/// Seconds an [`Ensemble`]'s lines sit around, the slow and the fast
/// wobble's reach either way, and their rates (Hz): a string machine's
/// bucket-brigade chorus.
const ENSEMBLE_AT: f32 = 0.004;
const ENSEMBLE_SLOW: (f32, f64) = (0.0033, 0.75);
const ENSEMBLE_FAST: (f32, f64) = (0.00033, 6.57);

crate::restored! {
    /// A string machine's ensemble: three bucket-brigade delays a third of a turn
    /// apart, each wobbled by a slow and a fast sine; the left hears the first
    /// and the second, the right the third and the second (each side's own line
    /// for its own tap, the other's for the shared one), so that even a mono pad
    /// is wide and moving without a widener. `AMOUNT` is how much of it is heard against what goes in,
    /// `DEPTH` how far the delays wobble. (After the ensemble of Mutable
    /// Instruments' Plaits, `plaits/dsp/fx/ensemble.h`, rewritten here in seconds
    /// for any rate, under its licence:
    ///
    /// Copyright 2014 Emilie Gillet.
    ///
    /// Author: Emilie Gillet (emilie.o.gillet@gmail.com)
    ///
    /// Permission is hereby granted, free of charge, to any person obtaining a copy
    /// of this software and associated documentation files (the "Software"), to deal
    /// in the Software without restriction, including without limitation the rights
    /// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    /// copies of the Software, and to permit persons to whom the Software is
    /// furnished to do so, subject to the following conditions:
    ///
    /// The above copyright notice and this permission notice shall be included in
    /// all copies or substantial portions of the Software.
    ///
    /// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    /// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    /// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    /// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    /// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    /// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
    /// THE SOFTWARE.
    ///
    /// See http://creativecommons.org/licenses/MIT/ for more information.)
    #[derive(Clone, Debug)]
    pub struct Ensemble {
        rate: f32,
        lines: [QuietRing; 2],
        now: u64,
        amount: f32,
        depth: f32,
        /// The three taps' delays (samples) at the start and the end of the
        /// stride the clock is in, and which stride that is (none: not yet).
        taps: ([f32; 3], [f32; 3]),
        stride: Option<u64>,
    }
}

/// Frames between two exact reads of the ensemble's sweeps: between them
/// the taps' delays go in a line (its LFOs are slow: a line over 16
/// frames is off the sine by a ten-thousandth of a sample).
const TAPS_STRIDE: u64 = 16;

crate::params!(Ensemble {
    AMOUNT: Ratio = Audio(0.0, 1.0, 0.6),
    DEPTH: Ratio = Block(0.0, 1.0, 0.5),
});

impl Ensemble {
    pub fn new(rate: f32) -> Ensemble {
        let rate = crate::rate(rate);
        let len = ((ENSEMBLE_AT + ENSEMBLE_SLOW.0 + ENSEMBLE_FAST.0) * rate) as usize + 8;
        let mut e = Ensemble {
            rate,
            lines: [QuietRing::new(len), QuietRing::new(len)],
            now: 0,
            amount: 0.0,
            depth: 0.0,
            taps: ([0.0; 3], [0.0; 3]),
            stride: None,
        };
        let v = Ensemble::TABLE.defaults();
        e.set(&v);
        e
    }
}

impl Part for Ensemble {
    type Frame = [f32; 2];
    const PARAMS: Table = Ensemble::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [amount, depth, ..] = *p {
            if depth.to_bits() != self.depth.to_bits() {
                self.stride = None;
            }
            (self.amount, self.depth) = (amount, depth);
        }
    }

    fn track(&mut self, p: &[f32]) {
        if let [amount, ..] = *p {
            self.amount = amount;
        }
    }

    fn clock(&mut self, frame: u64) {
        self.now = frame;
    }

    fn run(&mut self, [left, right]: [f32; 2]) -> [f32; 2] {
        let t = self.now;
        self.now = t.wrapping_add(1);
        // (The taps read exactly every `TAPS_STRIDE` frames of the clock,
        // and in a line between: the same at any frame however the song is
        // sliced.)
        let k = t / TAPS_STRIDE;
        if self.stride != Some(k) {
            let from = k * TAPS_STRIDE;
            self.taps = (self.taps_at(from), self.taps_at(from + TAPS_STRIDE));
            self.stride = Some(k);
        }
        let [ll, lr] = &mut self.lines;
        ll.push(left);
        lr.push(right);
        let x = (t % TAPS_STRIDE) as f32 / TAPS_STRIDE as f32;
        let (start, end) = self.taps;
        let [m1, m2, m3] = std::array::from_fn(|i| {
            let (s, e) = (
                start.get(i).copied().unwrap_or(0.0),
                end.get(i).copied().unwrap_or(0.0),
            );
            s + (e - s) * x
        });
        let (l, r) = (&ll.ring, &lr.ring);
        let wet_l = (l.read(m1) + r.read(m2)) * 0.5;
        let wet_r = (r.read(m3) + l.read(m2)) * 0.5;
        let dry = 1.0 - 0.5 * self.amount;
        [
            wet_l * self.amount + left * dry,
            wet_r * self.amount + right * dry,
        ]
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(QuietRing::clear);
    }

    fn quiet(&self) -> bool {
        self.lines.iter().all(QuietRing::silent)
    }
}

impl Ensemble {
    /// The three taps' delays (samples) at clock frame `t`: a third of a
    /// turn apart on both sweeps.
    fn taps_at(&self, t: u64) -> [f32; 3] {
        let sr = f64::from(self.rate);
        let slow = (t as f64 * ENSEMBLE_SLOW.1 / sr).rem_euclid(1.0) as f32;
        let fast = (t as f64 * ENSEMBLE_FAST.1 / sr).rem_euclid(1.0) as f32;
        let (a, b) = (
            self.depth * ENSEMBLE_SLOW.0 * self.rate,
            self.depth * ENSEMBLE_FAST.0 * self.rate,
        );
        let at = ENSEMBLE_AT * self.rate;
        [0.0, 1.0 / 3.0, 2.0 / 3.0].map(|third| {
            at + a * sin_turns((slow + third).fract()) + b * sin_turns((fast + third).fract())
        })
    }
}

/// The longest delay a [`Chorus`] reads (s): its longest `DELAY` swept its
/// deepest (0.04 s times 1.9), and some.
const CHORUS_LONGEST: f32 = 0.08;

/// A stereo chorus, and with a short `DELAY` and some `FEEDBACK` a flanger:
/// each side read from its own line at `DELAY` seconds, swept by a sine at
/// `RATE` Hz across `DEPTH` of that delay either way (the right a quarter turn
/// behind the left), its read fed back into its line by `FEEDBACK` (negative:
/// turned over, the notches move to the other places), and mixed with the
/// input by `MIX`.
#[derive(Clone, Debug)]
pub struct Chorus {
    rate: f32,
    lines: [QuietRing; 2],
    sweep: Sweep,
    now: u64,
    delay: f32,
    depth: f32,
    feedback: f32,
    mix: f32,
    last: [f32; 2],
}

crate::params!(Chorus {
    RATE: Hz = Block(0.01, 10.0, 0.8),
    DEPTH: Ratio = Audio(0.0, 1.0, 0.5),
    DELAY: Seconds = Block(0.000_5, 0.04, 0.012),
    FEEDBACK: Ratio = Audio(-0.9, 0.9, 0.0),
    MIX: Ratio = Audio(0.0, 1.0, 0.5),
});

impl Chorus {
    pub fn new(rate: f32) -> Chorus {
        let rate = crate::rate(rate);
        let len = (CHORUS_LONGEST * rate) as usize + 8;
        let mut c = Chorus {
            rate,
            lines: [QuietRing::new(len), QuietRing::new(len)],
            sweep: Sweep::default(),
            now: 0,
            delay: 0.0,
            depth: 0.0,
            feedback: 0.0,
            mix: 0.0,
            last: [0.0; 2],
        };
        let v = Chorus::TABLE.defaults();
        c.set(&v);
        c
    }
}

impl Part for Chorus {
    type Frame = [f32; 2];
    const PARAMS: Table = Chorus::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [rate, depth, delay, feedback, mix, ..] = *p {
            let per_frame = f64::from(rate) / f64::from(self.rate);
            let quiet = self.quiet();
            // (The same rate is the same sweep: re-timing it would round its
            // phase anew.)
            if per_frame != self.sweep.per_frame || quiet {
                self.sweep.retime(self.now, per_frame, quiet);
            }
            self.delay = delay * self.rate;
            (self.depth, self.feedback, self.mix) = (depth, feedback, mix);
        }
    }

    fn track(&mut self, p: &[f32]) {
        if let [_, depth, _, feedback, mix, ..] = *p {
            (self.depth, self.feedback, self.mix) = (depth, feedback, mix);
        }
    }

    fn clock(&mut self, frame: u64) {
        self.now = frame;
    }

    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let t = self.now;
        self.now = t.wrapping_add(1);
        let phase = self.sweep.at(t);
        let mut out = [0.0f32; 2];
        for (side, ((line, last), o)) in self
            .lines
            .iter_mut()
            .zip(self.last.iter_mut())
            .zip(out.iter_mut())
            .enumerate()
        {
            let input = x.get(side).copied().unwrap_or(0.0);
            line.push(input + self.feedback * *last);
            let turn = (phase + 0.25 * side as f32).fract();
            let d = self.delay * (1.0 + 0.9 * self.depth * sin_turns(turn));
            let y = line.ring.read(d);
            *last = if y.abs() < TINY { 0.0 } else { y };
            *o = input + self.mix * (y - input);
        }
        if self.quiet() {
            self.sweep.offset = 0.0;
        }
        out
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(QuietRing::clear);
        self.last = [0.0; 2];
        self.sweep.offset = 0.0;
    }

    fn quiet(&self) -> bool {
        self.lines.iter().all(QuietRing::silent) && self.last == [0.0; 2]
    }
}

/// How many first-order all-passes a [`Phaser`] side runs through.
const STAGES: usize = 6;

/// A stereo phaser: each side through six first-order all-passes whose corner
/// sweeps about `CENTER` Hz by `DEPTH` times three octaves either way, at
/// `RATE` Hz (the right a quarter turn behind the left), the last fed back
/// into the first by `FEEDBACK`, mixed with the input by `MIX` (a half: the
/// deepest notches). Its all-passes are in normalised lattice form, so it is
/// bounded however fast its depth and feedback move.
#[derive(Clone, Debug)]
pub struct Phaser {
    rate: f32,
    states: [[f32; STAGES]; 2],
    last: [f32; 2],
    sweep: Sweep,
    now: u64,
    center: f32,
    depth: f32,
    feedback: f32,
    mix: f32,
}

crate::params!(Phaser {
    RATE: Hz = Block(0.01, 10.0, 0.4),
    DEPTH: Ratio = Audio(0.0, 1.0, 0.6),
    CENTER: Hz = Block(100.0, 4_000.0, 800.0),
    FEEDBACK: Ratio = Audio(-0.9, 0.9, 0.5),
    MIX: Ratio = Audio(0.0, 1.0, 0.5),
});

impl Phaser {
    pub fn new(rate: f32) -> Phaser {
        let mut p = Phaser {
            rate: crate::rate(rate),
            states: [[0.0; STAGES]; 2],
            last: [0.0; 2],
            sweep: Sweep::default(),
            now: 0,
            center: 0.0,
            depth: 0.0,
            feedback: 0.0,
            mix: 0.0,
        };
        let v = Phaser::TABLE.defaults();
        p.set(&v);
        p
    }
}

impl Part for Phaser {
    type Frame = [f32; 2];
    const PARAMS: Table = Phaser::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [rate, depth, center, feedback, mix, ..] = *p {
            let per_frame = f64::from(rate) / f64::from(self.rate);
            let quiet = self.quiet();
            // (The same rate is the same sweep: re-timing it would round its
            // phase anew.)
            if per_frame != self.sweep.per_frame || quiet {
                self.sweep.retime(self.now, per_frame, quiet);
            }
            self.center = center;
            (self.depth, self.feedback, self.mix) = (depth, feedback, mix);
        }
    }

    fn track(&mut self, p: &[f32]) {
        if let [_, depth, _, feedback, mix, ..] = *p {
            (self.depth, self.feedback, self.mix) = (depth, feedback, mix);
        }
    }

    fn clock(&mut self, frame: u64) {
        self.now = frame;
    }

    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let t = self.now;
        self.now = t.wrapping_add(1);
        let phase = self.sweep.at(t);
        let mut out = [0.0f32; 2];
        let hi = 0.45 * self.rate;
        for (side, ((states, last), o)) in self
            .states
            .iter_mut()
            .zip(self.last.iter_mut())
            .zip(out.iter_mut())
            .enumerate()
        {
            let input = x.get(side).copied().unwrap_or(0.0);
            let turn = (phase + 0.25 * side as f32).fract();
            let fc = (self.center * (3.0 * self.depth * sin_turns(turn)).exp2()).min(hi);
            let k = (std::f32::consts::PI * fc / self.rate).tan();
            let a = (k - 1.0) / (k + 1.0);
            // (Each stage a rotation of its input and its state, so it never
            // gains energy however fast its corner moves: six of them pass at
            // most what they are given, and the loop, fed back by under 1,
            // stays bounded under any modulation.)
            let c = (1.0 - a * a).max(0.0).sqrt();
            let mut v = input + self.feedback * *last;
            for s in states.iter_mut() {
                // y = a v + c s; s' = c v - a s (a first-order all-pass,
                // normalised).
                let y = a * v + c * *s;
                *s = c * v - a * *s;
                v = y;
            }
            if states.iter().all(|s| s.abs() < TINY) {
                *states = [0.0; STAGES];
            }
            *last = if v.abs() < TINY { 0.0 } else { v };
            *o = input + self.mix * (v - input);
        }
        if self.quiet() {
            self.sweep.offset = 0.0;
        }
        out
    }

    fn reset(&mut self) {
        self.states = [[0.0; STAGES]; 2];
        self.last = [0.0; 2];
        self.sweep.offset = 0.0;
    }

    fn quiet(&self) -> bool {
        self.states == [[0.0; STAGES]; 2] && self.last == [0.0; 2]
    }
}
/// Rotary speaker (Leslie): split horn and drum spinning past stereo mics.
#[derive(Clone, Debug)]
pub struct Rotary {
    rate: f32,
    split: OnePole,
    horn: Ring<f32>,
    drum: Ring<f32>,
    angles: [f32; 2],
    speeds: [f32; 2],
    pub fast: bool,
}

impl Rotary {
    pub fn new(rate: f32) -> Rotary {
        let rate = crate::rate(rate);
        Rotary {
            rate,
            split: OnePole::new(rate, 800.0),
            horn: Ring::new((rate * 0.004) as usize + 4),
            drum: Ring::new((rate * 0.006) as usize + 4),
            angles: [0.0, 0.3],
            speeds: [0.8, 0.7],
            fast: false,
        }
    }

    /// One mono sample in, stereo mics out.
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let low = self.split.run(x);
        let high = x - low;
        self.horn.push(high);
        self.drum.push(low);
        let targets = if self.fast { [6.8, 5.9] } else { [0.8, 0.7] };
        let glide = [1.0 / self.rate, 0.25 / self.rate];
        let (mut l, mut r) = (0.0, 0.0);
        for k in 0..2 {
            let (Some(a), Some(s), Some(t), Some(g)) = (
                self.angles.get_mut(k),
                self.speeds.get_mut(k),
                targets.get(k),
                glide.get(k),
            ) else {
                continue;
            };
            *s += (t - *s) * g * 3.0;
            *a = (*a + *s / self.rate).fract();
            let (line, depth, swing) = if k == 0 {
                (&self.horn, self.rate * 0.0012, 0.4)
            } else {
                (&self.drum, self.rate * 0.0018, 0.2)
            };
            for (side, offset) in [(0, 0.0f32), (1, 0.25)] {
                let turn = sin_turns(*a + offset);
                let y = line.read(depth * (1.2 + turn)) * (1.0 - swing * 0.5 * (1.0 + turn));
                if side == 0 {
                    l += y;
                } else {
                    r += y;
                }
            }
        }
        (l, r)
    }
}
