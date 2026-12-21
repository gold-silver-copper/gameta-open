//! A growl bass, built in the order a producer builds one: a tone thick
//! with harmonics (a sine bent by another, a saw beside it), driven; then
//! a mouth, two resonances and a notch between them that move together
//! from one vowel to another; then driven again, so the vowel is pressed
//! into the tone and its level holds as the mouth moves. Under it, apart,
//! a sub: a sine on the note that nothing moves and nothing drives. The
//! growl is cut off under [`SPLIT`], so the bottom is the sub's alone.
//!
//! Everything in it turns with one phase, so a held note is one wave
//! repeated: its sound is all on the note's harmonics.

use crate::filter::{Biquad, Svf};
use crate::osc::saw;
use crate::part::Part as _;
use crate::shape::{AdaaSoftClip, AdaaTanh};
use crate::smooth::coef;
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

/// Under this (Hz) there is only the sub.
pub const SPLIT: f32 = 130.0;

/// What a growl is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    /// How many times the note the bending sine turns (whole, to stay on
    /// the note's harmonics), and how far it bends its own phase.
    pub ratio: f32,
    pub feedback: f32,
    /// How far the tone is bent (radians), mouth shut and open.
    pub index: (f32, f32),
    /// How much of the tone is a saw, 0..1.
    pub saw: f32,
    /// The gain into the first drive and into the second.
    pub drive: f32,
    pub press: f32,
    /// The mouth's two resonances (Hz), shut and open.
    pub shut: (f32, f32),
    pub open: (f32, f32),
    /// How sharp they are, and how much of the tone passes beside them.
    pub q: f32,
    pub beside: f32,
    /// How sharp the notch between them is (0 for none).
    pub notch: f32,
    /// The sub's level beside the growl's, and the growl's own.
    pub sub: f32,
    pub level: f32,
}

/// A vowel from "oo" to "ah": the plain talking bass.
pub const YOI: Patch = Patch {
    ratio: 2.0,
    feedback: 0.4,
    index: (1.2, 3.2),
    saw: 0.35,
    drive: 6.0,
    press: 1.6,
    shut: (360.0, 820.0),
    open: (950.0, 2_400.0),
    q: 7.0,
    beside: 0.08,
    notch: 3.0,
    sub: 0.5,
    level: 0.5,
};

/// A harsher one for a change of sound: the tone bent by a sine three
/// times the note (odd, hollow), more saw, the mouth higher and narrower,
/// from "eh" to "ee".
pub const RASP: Patch = Patch {
    ratio: 3.0,
    feedback: 0.7,
    index: (2.0, 4.5),
    saw: 0.55,
    drive: 7.0,
    press: 2.2,
    shut: (520.0, 1_500.0),
    open: (1_250.0, 3_300.0),
    q: 9.0,
    beside: 0.05,
    notch: 4.0,
    sub: 0.5,
    level: 0.5,
};

/// The voice: [`Growl::note`] starts it, [`Growl::mouth`] moves it,
/// [`Growl::off`] lets it go.
#[derive(Clone, Copy, Debug)]
pub struct Growl {
    rate: f32,
    patch: Patch,
    phase: f32,
    step: f32,
    bent: f32,
    /// The mouth now and where it is going, 0 (shut) .. 1 (open).
    mouth: f32,
    want: f32,
    glide: f32,
    /// The note's level now, where it goes, and how fast each way.
    amp: f32,
    gate: f32,
    gain: f32,
    rise: f32,
    fall: f32,
    first: AdaaTanh,
    second: AdaaSoftClip,
    last: AdaaSoftClip,
    formants: [Svf; 2],
    notch: Svf,
    chest: Svf,
    cut: [Biquad; 2],
    block: Biquad,
}

impl Growl {
    pub fn new(rate: f32, patch: Patch) -> Growl {
        let rate = crate::rate(rate);
        Growl {
            rate,
            patch,
            phase: 0.0,
            step: 0.0,
            bent: 0.0,
            mouth: 0.0,
            want: 0.0,
            glide: coef(rate, 0.004),
            amp: 0.0,
            gate: 0.0,
            gain: 1.0,
            rise: coef(rate, 0.002),
            fall: coef(rate, 0.02),
            first: AdaaTanh::default(),
            second: AdaaSoftClip::default(),
            last: AdaaSoftClip::default(),
            formants: [Svf::new(rate, 500.0, 5.0); 2],
            notch: Svf::new(rate, 1_000.0, 2.0),
            chest: Svf::new(rate, 200.0, FRAC_1_SQRT_2),
            cut: [Biquad::highpass(rate, SPLIT, FRAC_1_SQRT_2); 2],
            block: Biquad::highpass(rate, 20.0, FRAC_1_SQRT_2),
        }
    }

    /// Starts (or moves to) the note at `hz`, `vel` 0..1 loud.
    pub fn note(&mut self, hz: f32, vel: f32) {
        let hz = if hz.is_finite() {
            hz.clamp(15.0, 2_000.0)
        } else {
            50.0
        };
        self.step = hz / self.rate;
        self.gate = if vel.is_finite() {
            vel.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    /// Moves the sounding note to `hz` (a bend), its level as it was.
    pub fn tune(&mut self, hz: f32) {
        if hz.is_finite() {
            self.step = hz.clamp(15.0, 2_000.0) / self.rate;
        }
    }

    /// Its level beside what its notes ask (a factor; 1 as made).
    pub fn level(&mut self, gain: f32) {
        self.gain = if gain.is_finite() {
            gain.clamp(0.0, 4.0)
        } else {
            1.0
        };
    }

    /// As it was made: silent, its mouth shut.
    pub fn reset(&mut self) {
        *self = Growl::new(self.rate, self.patch);
    }

    /// Lets the note go.
    pub fn off(&mut self) {
        self.gate = 0.0;
    }

    /// Where the mouth goes: 0 shut, 1 open (it takes a few milliseconds).
    pub fn mouth(&mut self, to: f32) {
        self.want = if to.is_finite() {
            to.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    /// The mouth at once where it is going (before a first note).
    pub fn settle(&mut self) {
        self.mouth = self.want;
    }

    pub fn done(&self) -> bool {
        self.gate == 0.0 && self.amp < 1e-4
    }

    /// One sample: the sub, and the growl over it.
    pub fn run_parts(&mut self) -> (f32, f32) {
        let p = &self.patch;
        self.mouth += self.glide * (self.want - self.mouth);
        let c = if self.gate > self.amp {
            self.rise
        } else {
            self.fall
        };
        self.amp += c * (self.gate - self.amp);
        let m = self.mouth;
        self.phase += self.step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        let turn = TAU * self.phase;
        // The tone: a sine bent by another (which bends itself), and a saw.
        self.bent = (turn * p.ratio.round().max(1.0) + p.feedback * self.bent).sin();
        let index = p.index.0 + (p.index.1 - p.index.0) * m;
        let tone = (turn + index * self.bent).sin();
        let mix = p.saw.clamp(0.0, 1.0);
        let tone = (1.0 - mix) * tone + mix * saw(self.phase, self.step);
        let driven = self.first.run(tone * p.drive.max(0.1));
        // The mouth: each resonance from its shut place to its open one
        // (evenly in pitch), the notch between the two.
        let at = |a: f32, b: f32| a * (b / a.max(1.0)).max(1e-3).powf(m);
        let (f1, f2) = (at(p.shut.0, p.open.0), at(p.shut.1, p.open.1));
        let q = p.q.max(0.5);
        let [a, b] = &mut self.formants;
        // (The upper one speaks louder as the mouth opens.)
        let upper = 0.6 + 1.2 * m;
        let voiced = (a.tick(f1, q, driven).band + b.tick(f2, q, driven).band * upper) / q.sqrt();
        let mut said = p.beside * driven + voiced;
        if p.notch > 0.0 {
            said = self.notch.tick((f1 * f2).sqrt(), p.notch, said).notch;
        }
        let pressed = self.second.run(said * p.press.max(0.1));
        // (An open mouth has less chest: the bottom of the growl is cut
        // from under the lower resonance as it rises.)
        let chest = self.chest.tick(0.6 * f1, FRAC_1_SQRT_2, pressed).high;
        let high = self.cut.iter_mut().fold(chest, |y, f| f.run(y));
        // (And its tops are taken off: what the filters left peaked is
        // made as loud as the rest.)
        let level = self.last.run(self.block.run(high) * 1.7);
        let growl = level * p.level * self.amp * self.gain;
        let sub = turn.sin() * p.sub * self.amp * self.gain;
        (sub, growl)
    }

    pub fn run(&mut self) -> f32 {
        let (sub, growl) = self.run_parts();
        sub + growl
    }
}

crate::restore_copy!(Growl);
