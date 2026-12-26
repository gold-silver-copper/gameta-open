//! The rack's sounds: four-operator FM and morphing wavetable voices, the
//! acid line, the drum machine's FM/noise hits, and the presets of all of
//! them ([`patch`]), played as nodes ([`crate::instruments::node::synth`],
//! [`crate::instruments::node::machine`]).

pub mod acid;
pub mod drum;
pub mod fm;
pub mod patch;
pub mod wavetable;

use std::sync::{Arc, OnceLock};

/// The wavetables, built once for every player.
pub fn sets() -> Arc<Vec<wavetable::WaveSet>> {
    static SETS: OnceLock<Arc<Vec<wavetable::WaveSet>>> = OnceLock::new();
    Arc::clone(SETS.get_or_init(|| Arc::new(wavetable::library())))
}

use dsp::Part as _;
use dsp::SR;
pub const TAU: f32 = std::f32::consts::TAU;

/// Attack, decay, sustain level, release; times in seconds: a patch's
/// envelope, played on dsp's ([`Adsr::start`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adsr {
    pub a: f32,
    pub d: f32,
    pub s: f32,
    pub r: f32,
}

pub const fn adsr(a: f32, d: f32, s: f32, r: f32) -> Adsr {
    Adsr { a, d, s, r }
}

/// The patches' decays and releases were written for an envelope that fell
/// 35 dB (e^-4) in their time; dsp's falls 60 dB in its. Their times are
/// scaled by this so each falls as fast as it was written to.
const TAIL: f32 = 60.0 / 34.74;

impl Adsr {
    /// `env` starts this envelope: from where it is, so a note started
    /// again never clicks.
    pub fn start(&self, env: &mut dsp::Adsr) {
        env.set(self.a, self.d * TAIL, self.s, self.r * TAIL);
        env.gate(true);
    }
}

/// An envelope let go where the next note is joined to it opens again, from
/// where it is; any other goes on as it was.
pub fn reopen(env: &mut dsp::Adsr) {
    if env.stage() == dsp::env::Stage::Release {
        env.gate(true);
    }
}

/// An envelope at rest, for a voice to [`Adsr::start`].
pub fn envelope(rate: f32) -> dsp::Adsr {
    dsp::Adsr::new(rate, 0.0, 0.0, 0.0, 0.0).exponential()
}

/// The rack's filters were written with a damping (0.05..2): dsp's filter
/// takes its inverse, the resonance. Cut-offs past what they were written
/// for (a fifth of the rate) are held there. A filter fed what is not a number starts again from rest rather than
/// sounding nothing for good.
pub fn filter(f: &mut dsp::Svf, rate: f32, x: f32, hz: f32, damping: f32) -> dsp::SvfOut {
    f.set(&[hz.clamp(20.0, rate * 0.2), 1.0 / damping.max(0.05)]);
    let out = f.outputs(x);
    if !(out.low.is_finite() && out.band.is_finite()) {
        *f = dsp::Svf::new(rate, 1_000.0, 0.707);
    }
    out
}
