//! One note of an acid line ([`AcidVoice`]): a TB-303's saw through its
//! diode ladder.

use super::{envelope, patch};
use dsp::{DiodeLadder, Osc, Part as _, Wave};

/// How hard a note of an acid line is played for its accent, and the
/// seconds its accent knob's opening of the filter takes to fall to a
/// third (the 303's accent opens its amplifier further as well as its
/// filter: [`patch::Acid`]).
const ACCENT: f32 = 0.8;
const ACCENT_FALL: f32 = 0.12;

/// Samples between two moves of an acid line's ladder.
const ACID_STRIDE: u32 = 4;

/// One note of an acid line, a TB-303's: a saw through its diode ladder,
/// the cutoff and the loudness as its accent and slide circuits say
/// ([`dsp::Acid`]). A note played at `ACCENT` or harder is accented;
/// one slid to on a mono channel ([`AcidVoice::slide`]) glides and does
/// not start the envelope again.
#[derive(Clone, Copy, Debug)]
pub struct AcidVoice {
    rate: f32,
    /// Its note's own pitch, as a ratio.
    pub push: f32,
    patch: patch::Acid,
    saw: Osc,
    ladder: DiodeLadder,
    circuit: dsp::Acid,
    env: dsp::Adsr,
    step: dsp::AcidStep,
    accent: bool,
    /// The accent knob's opening now, and what it falls by a sample.
    bloom: f32,
    bloom_fall: f32,
    tick: u32,
}

impl AcidVoice {
    /// The note just struck, as it is `age` samples in (a note entered
    /// late): its envelopes there, never run sample by sample.
    pub fn enter(&mut self, age: u64) {
        self.env.advance(age);
    }

    pub fn new(rate: f32, patch: patch::Acid, hz: f32, vel: f32) -> AcidVoice {
        let rate = dsp::rate(rate);
        let mut ladder = DiodeLadder::new(rate, patch.cutoff, patch.res);
        ladder.set(&[patch.cutoff, patch.res, patch.drive.clamp(0.1, 20.0)]);
        let mut v = AcidVoice {
            rate,
            push: 1.0,
            patch,
            saw: Osc::new(rate, Wave::Saw),
            ladder,
            circuit: dsp::Acid::new(rate),
            env: envelope(rate),
            step: dsp::AcidStep {
                hz,
                cutoff: patch.cutoff,
                gain: 1.0,
            },
            accent: false,
            bloom: 0.0,
            bloom_fall: (-1.0 / (ACCENT_FALL * rate)).exp(),
            tick: 0,
        };
        v.retrigger(hz, vel);
        v
    }

    /// Slid to `hz`: the note before still sounding, its pitch gliding.
    pub fn slide(&mut self, hz: f32, vel: f32) {
        self.env.resume();
        self.accent = vel >= ACCENT;
        self.circuit.note(hz, self.accent, true);
    }

    pub fn retrigger(&mut self, hz: f32, vel: f32) {
        self.accent = vel >= ACCENT;
        self.circuit.note(hz, self.accent, false);
        self.bloom = if self.accent { 1.0 } else { 0.0 };
        self.patch.amp.start(&mut self.env);
    }

    /// Its cutoff (Hz) and resonance (0..1), from the next move of its
    /// ladder.
    pub fn tone(&mut self, cutoff: f32, res: f32) {
        (self.patch.cutoff, self.patch.res) = (cutoff, res);
    }

    pub fn release(&mut self) {
        self.env.gate(false);
    }

    pub fn done(&self) -> bool {
        self.env.done()
    }

    pub fn next(&mut self, bright: f32) -> f32 {
        let loud = if self.accent { self.patch.louder } else { 1.0 };
        self.step = self.circuit.next(self.patch.cutoff, self.patch.sweep);
        self.bloom *= self.bloom_fall;
        if self.tick.is_multiple_of(ACID_STRIDE) {
            let knob = (self.patch.accent * self.bloom).exp2();
            let open = (0.6 + 0.8 * finite(bright).clamp(0.0, 1.0)) * knob;
            let cutoff = (self.step.cutoff * open).min(0.4 * self.rate);
            self.ladder.track(&[cutoff, self.patch.res]);
        }
        self.tick = self.tick.wrapping_add(1);
        let x = self.saw.next(self.step.hz * self.push);
        let y = self.ladder.run(x);
        let burn = self.patch.burn;
        let y = if burn > 1.0 {
            // (As loud as before where it was half as loud as it goes.)
            0.5 * (y * burn).tanh() / (0.5 * burn).tanh()
        } else {
            y
        };
        y * self.env.sample() * self.step.gain * finite(self.patch.gain) * loud
    }
}

/// `x` if it is a number, else 0.
fn finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}
