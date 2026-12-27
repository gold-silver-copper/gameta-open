//! Ready voices built from the blocks: a pad, a supersaw,
//! and the ensemble that thickens a pad. Each plays one note at a time
//! and says when it is done.

use crate::env::Adsr;
use crate::filter::Ladder;
use crate::hz;
use crate::noise::White;
use crate::osc::{Unison, Wave, sin_turns};
use crate::part::Part as _;

/// Samples between two moves of a pad's or a supersaw's filter.
const FILTER_STRIDE: u32 = 16;

/// What a ladder at resonance `res` is turned up by after it: some of
/// what its passband loses (`1 + 4.25 res` would be all of it; the rest
/// is left as the body a resonant ladder thins).
fn makeup(res: f32) -> f32 {
    1.0 + 4.25 * res.clamp(0.0, 1.0) * 0.6
}

/// How the seven oscillators of a [`Pad`] or a [`Supersaw`] are turned from
/// their own sound; as [`Wash::OWN`] they are as made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wash {
    /// What they play.
    pub wave: Wave,
    /// How far the filter opens, times its own.
    pub open: f32,
    /// How much of every other one is an octave up, and how much breath is
    /// blown through the filter with them (0..1).
    pub octave: f32,
    pub air: f32,
    /// What the filter rings more, and what it moves more (less, under 0).
    pub ring: f32,
    pub sway: f32,
}

impl Wash {
    pub const OWN: Wash = Wash {
        wave: Wave::Saw,
        open: 1.0,
        octave: 0.0,
        air: 0.0,
        ring: 0.0,
        sway: 0.0,
    };

    fn turn(&self, saws: &mut Unison) {
        (saws.wave, saws.above) = (self.wave, self.octave);
    }

    /// What goes into the filters: each wave about as loud as the saws, and
    /// the breath.
    fn blown(&self, (l, r): (f32, f32), breath: &mut White) -> (f32, f32) {
        let level = match self.wave {
            Wave::Saw | Wave::Sine => 1.0,
            Wave::Square => 0.55,
            Wave::Pulse(_) => 0.9,
            Wave::Triangle => 0.95,
        };
        if self.air <= 0.0 {
            return (l * level, r * level);
        }
        let air = crate::unit(self.air);
        let level = level * (1.0 - 0.5 * air);
        let (a, b) = (breath.sample(), breath.sample());
        (l * level + air * a, r * level + air * b)
    }

    /// How fast the filter moves against its own.
    fn hurry(&self) -> f32 {
        1.0 + 3.0 * self.sway.max(0.0)
    }
}

/// A dark pad: seven drifting saws (a stereo [`Unison`]) through a pair
/// of transistor ladders that breathe slowly, with a slow swell. `bright`
/// 0..1 opens the filters; `spread` is the detune in cents. Its stereo is
/// the unison's own; put it through an [`Ensemble`] for a string
/// machine's.
#[derive(Clone, Copy, Debug)]
pub struct Pad {
    rate: f32,
    saws: Unison,
    filters: [Ladder; 2],
    env: Adsr,
    freq: f32,
    lfo: f32,
    tick: u32,
    wash: Wash,
    breath: White,
    pub bright: f32,
    pub spread: f32,
    /// Its note's own expression: a pitch ratio and a level (1, 1: as
    /// struck).
    pub push: f32,
    pub gain: f32,
}

/// The pad's ladders' resonance.
const PAD_RES: f32 = 0.2;

impl Pad {
    /// A pad whose saws start at phases drawn from `seed`.
    pub fn new(rate: f32, seed: u32) -> Pad {
        let rate = crate::rate(rate);
        let mut saws = Unison::new(rate, Wave::Saw, 7, seed);
        saws.width = 0.6;
        saws.drift_cents = 4.0;
        Pad {
            rate,
            saws,
            filters: [Ladder::new(rate, 800.0, PAD_RES); 2],
            env: Adsr::new(rate, 1.2, 0.5, 0.8, 2.0).exponential(),
            freq: 110.0,
            lfo: 0.0,
            tick: 0,
            wash: Wash::OWN,
            breath: White::new(seed ^ 0xA17),
            bright: 0.3,
            spread: 18.0,
            push: 1.0,
            gain: 1.0,
        }
    }

    /// Its swell and fade: attack, decay and release in seconds, the
    /// level it holds 0..1. From the next note on.
    pub fn set_envelope(&mut self, attack: f32, decay: f32, sustain: f32, release: f32) {
        self.env.set(attack, decay, sustain, release);
    }

    /// Turned from its own sound.
    pub fn wash(&mut self, to: Wash) {
        to.turn(&mut self.saws);
        self.wash = to;
    }

    pub fn note_on(&mut self, note: f32) {
        let f = hz(note);
        self.freq = if f.is_finite() {
            f.clamp(8.0, (0.4 * self.rate).max(8.0))
        } else {
            110.0
        };
        self.tick = 0;
        self.env.gate(true);
    }

    pub fn note_off(&mut self) {
        self.env.gate(false);
    }

    /// The gate opened again on the note it sounds, nothing else changed: a
    /// swell that goes on (from where its envelope is, with no click).
    pub fn regate(&mut self) {
        self.env.gate(true);
    }

    pub fn done(&self) -> bool {
        self.env.done()
    }

    /// One stereo sample: (left, right).
    pub fn run(&mut self) -> (f32, f32) {
        if self.env.done() {
            return (0.0, 0.0);
        }
        self.saws.detune = self.spread;
        let played = self.saws.next(self.freq * self.push);
        let (l, r) = self.wash.blown(played, &mut self.breath);
        let res = held(PAD_RES + self.wash.ring, 0.0, 0.9);
        if self.tick.is_multiple_of(FILTER_STRIDE) {
            let turn = 0.11 * self.wash.hurry();
            self.lfo = (self.lfo + turn * FILTER_STRIDE as f32 / self.rate).fract();
            let bright = crate::unit(self.bright);
            let sway = held(0.3 + self.wash.sway, 0.0, 0.85);
            let cutoff = self.freq
                * self.push
                * (1.5 + 10.0 * bright)
                * (1.0 + sway * sin_turns(self.lfo))
                * self.wash.open;
            for f in &mut self.filters {
                f.track(&[cutoff, res]);
            }
        }
        self.tick = self.tick.wrapping_add(1);
        let a = self.env.sample() * makeup(res) * self.gain;
        let [fl, fr] = &mut self.filters;
        (fl.run(l) * a, fr.run(r) * a)
    }
}

/// A wide stereo supersaw voice: seven detuned, drifting saws (a stereo
/// [`Unison`]) through a pair of transistor ladders, with optional
/// filter attack snap and gentle breathing.
#[derive(Clone, Copy, Debug)]
pub struct Supersaw {
    rate: f32,
    saws: Unison,
    filters: [Ladder; 2],
    env: Adsr,
    freq: f32,
    vel: f32,
    lfo: f32,
    /// The filter's envelope now, and what it falls by a stride.
    snap: f32,
    tick: u32,
    /// Detune width in cents across the outer saws.
    pub spread: f32,
    /// Stereo spread, 0 (mono) .. 1 (wide).
    pub width: f32,
    /// Base cutoff brightness, 0..1.
    pub bright: f32,
    /// Filter cutoff boost at attack, decaying over `filter_decay` seconds.
    pub filter_env: f32,
    pub filter_decay: f32,
    /// Subtle slow cutoff LFO depth (0 for none).
    pub lfo_depth: f32,
    /// The ladders' resonance, 0..1.
    pub res: f32,
    /// Its note's own pitch, as a ratio (1: as struck).
    pub push: f32,
    wash: Wash,
    breath: White,
}

/// A supersaw's side against its middle at full width.
const SUPERSAW_SIDE: f32 = 0.62;

/// `v` if it is a number, held in `lo..=hi`; `lo` if it is none.
fn held(v: f32, lo: f32, hi: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi.max(lo))
    } else {
        lo
    }
}

impl Supersaw {
    /// A supersaw voice with its own ADSR (seconds, sustain 0..1), its
    /// saws' phases drawn from `seed`.
    pub fn new(
        rate: f32,
        seed: u32,
        attack: f32,
        decay: f32,
        sustain: f32,
        release: f32,
    ) -> Supersaw {
        let rate = crate::rate(rate);
        Supersaw {
            rate,
            saws: Unison::new(rate, Wave::Saw, 7, seed),
            filters: [Ladder::new(rate, 4000.0, 0.1); 2],
            env: Adsr::new(rate, attack, decay, sustain, release),
            freq: 220.0,
            vel: 0.0,
            lfo: 0.0,
            snap: 0.0,
            tick: 0,
            spread: 24.0,
            width: 0.9,
            bright: 0.78,
            filter_env: 0.0,
            filter_decay: 0.16,
            lfo_depth: 0.0,
            res: 0.1,
            push: 1.0,
            wash: Wash::OWN,
            breath: White::new(seed ^ 0xA17),
        }
    }

    /// Bright wide seven-saw lead with fast attack and filter snap.
    pub fn lead(rate: f32, seed: u32) -> Supersaw {
        Supersaw {
            spread: 22.0,
            width: 0.85,
            bright: 0.82,
            filter_env: 0.75,
            filter_decay: 0.14,
            res: 0.12,
            ..Supersaw::new(rate, seed, 0.008, 0.22, 0.80, 0.18)
        }
    }

    /// Wide lush seven-saw chord pad with slow attack and gentle breathing.
    pub fn pad(rate: f32, seed: u32) -> Supersaw {
        Supersaw {
            spread: 28.0,
            width: 0.95,
            bright: 0.65,
            filter_env: 0.20,
            filter_decay: 0.50,
            lfo_depth: 0.18,
            res: 0.08,
            ..Supersaw::new(rate, seed, 0.26, 0.50, 0.84, 1.10)
        }
    }

    /// Turned from its own sound.
    pub fn wash(&mut self, to: Wash) {
        to.turn(&mut self.saws);
        self.wash = to;
    }

    /// The note just struck, as it is `age` samples in (a note entered
    /// late): its envelope there, its filter's snap fallen as far.
    pub fn enter(&mut self, age: u64) {
        self.env.advance(age);
        let decay = held(self.filter_decay, 0.01, 30.0);
        self.snap *= (-(age as f32) / (decay * self.rate)).exp();
    }

    /// Starts MIDI `note` at `vel` 0..1.
    pub fn note_on(&mut self, note: f32, vel: f32) {
        let f = hz(note);
        self.freq = held(f, 16.0, (self.rate * 0.4).max(16.0));
        self.vel = crate::unit(vel);
        self.snap = held(self.filter_env, 0.0, 8.0);
        self.tick = 0;
        self.env.gate(true);
    }

    pub fn note_off(&mut self) {
        self.env.gate(false);
    }

    pub fn done(&self) -> bool {
        self.env.done()
    }

    /// One stereo sample. Returns `(0.0, 0.0)` once finished without
    /// stepping filters, so quiet voices cannot drift into denormals.
    pub fn run_stereo(&mut self) -> (f32, f32) {
        if self.env.done() {
            return (0.0, 0.0);
        }
        let freq = self.freq * self.push;
        let a = self.env.sample();
        if self.env.done() {
            return (0.0, 0.0);
        }
        self.saws.detune = held(self.spread, 0.0, 80.0);
        self.saws.width = SUPERSAW_SIDE * crate::unit(self.width);
        let res = held(self.res + self.wash.ring, 0.0, 0.9);
        if self.tick.is_multiple_of(FILTER_STRIDE) {
            let stride = FILTER_STRIDE as f32 / self.rate;
            let depth = held(self.lfo_depth, 0.0, 0.5);
            let depth = held(depth + self.wash.sway, 0.0, 0.85);
            self.lfo = (self.lfo + 0.14 * self.wash.hurry() * stride).fract();
            let decay = held(self.filter_decay, 0.01, 30.0);
            let bright = crate::unit(self.bright);
            let base = (900.0 + 7500.0 * bright * bright) * (0.55 + 0.45 * self.vel)
                + freq * (2.5 + 8.0 * bright);
            let cutoff = base * (1.0 + self.snap) * (1.0 + depth * sin_turns(self.lfo));
            let cutoff = cutoff * self.wash.open;
            self.snap *= (-stride / decay).exp();
            let cutoff = held(cutoff, 80.0, 0.45 * self.rate);
            for f in &mut self.filters {
                f.track(&[cutoff, res]);
            }
        }
        self.tick = self.tick.wrapping_add(1);
        let played = self.saws.next(freq);
        let (l, r) = self.wash.blown(played, &mut self.breath);
        let [fl, fr] = &mut self.filters;
        let scale = a * self.vel * 0.42 * makeup(res);
        (fl.run(l) * scale, fr.run(r) * scale)
    }
}
crate::restore_copy!(Supersaw);
