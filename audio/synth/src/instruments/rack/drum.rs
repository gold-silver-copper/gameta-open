//! Drums from a pitched body (a sine with a pitch sweep and its own FM
//! modulator, for membranes and metal, and a head's second mode) and a
//! filtered noise burst.

use super::TAU;
use dsp::{Svf, White};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// The body's pitch in Hz, or with `tuned` a multiple of the tonic's.
    pub hz: f32,
    pub tuned: bool,
    /// The body starts this many times higher and falls in `sweep_t` seconds.
    pub sweep: f32,
    pub sweep_t: f32,
    /// Semitones the body bends up over its decay (the bayan's press).
    pub bend: f32,
    pub decay: f32,
    pub body: f32,
    /// The body's modulator: ratio and index (harmonic ring, metal).
    pub fm_ratio: f32,
    pub fm_index: f32,
    pub noise: f32,
    pub noise_hz: f32,
    pub noise_q: f32,
    pub noise_decay: f32,
    /// The head's second mode (1.594 times the body's pitch, dying twice
    /// as fast), against the body at 1: what makes a tom a drum and not a
    /// sine.
    pub over: f32,
}

pub const fn hit(hz: f32, decay: f32, body: f32) -> Hit {
    Hit {
        hz,
        tuned: false,
        sweep: 1.0,
        sweep_t: 0.02,
        bend: 0.0,
        decay,
        body,
        fm_ratio: 1.0,
        fm_index: 0.0,
        noise: 0.0,
        noise_hz: 3000.0,
        noise_q: 1.0,
        noise_decay: 0.05,
        over: 0.0,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DrumVoice {
    rate: f32,
    /// Its stroke's own pitch, as a ratio (1: as struck), and its level.
    pub push: f32,
    level: f32,
    hit: Hit,
    hz: f32,
    t: f32,
    phase: f32,
    mphase: f32,
    ophase: f32,
    noise: White,
    filter: Svf,
    fade: f32,
    fade_step: f32,
}

impl DrumVoice {
    /// `ratio` pitches the whole hit (a chopped break played faster). How
    /// hard it is struck is its channel's to say, once (a drum that also
    /// took the velocity for itself was 29 dB down at velocity 32, where
    /// the rack's other voices are 17).
    pub fn new(rate: f32, mut hit: Hit, tonic_hz: f32, seed: u32, ratio: f32) -> DrumVoice {
        let rate = dsp::rate(rate);
        hit.noise_hz *= ratio;
        hit.decay /= ratio.sqrt();
        hit.noise_decay /= ratio.sqrt();
        DrumVoice {
            rate,
            push: 1.0,
            level: 1.0,
            hit,
            hz: if hit.tuned { hit.hz * tonic_hz } else { hit.hz } * ratio,
            t: 0.0,
            phase: 0.0,
            mphase: 0.0,
            ophase: 0.0,
            noise: White::new(seed),
            filter: Svf::new(
                rate,
                hit.noise_hz.clamp(20.0, rate * 0.2),
                1.0 / hit.noise_q.max(0.05),
            ),
            fade: 1.0,
            fade_step: 0.0,
        }
    }

    /// Smoothly damps a ringing drum (stop/seek/channel release) over 15 ms.
    /// Struck as hard as `vel` (0..1): its level.
    pub fn loud(mut self, vel: f32) -> DrumVoice {
        self.level = vel.clamp(0.0, 1.0).powf(1.4);
        self
    }

    pub fn choke(&mut self) {
        self.fade_step = self.fade_step.max(1.0 / (0.015 * self.rate));
    }

    pub fn done(&self) -> bool {
        self.fade <= 0.0 || self.t > (self.hit.decay * 7.0).max(self.hit.noise_decay * 7.0) + 0.01
    }

    pub fn tick(&mut self) -> f32 {
        let gain = self.fade;
        if self.fade_step > 0.0 {
            self.fade = (self.fade - self.fade_step).max(0.0);
        }
        let h = &self.hit;
        let t = self.t;
        self.t += 1.0 / self.rate;
        let inv_rate = 1.0 / self.rate;
        let sweep = if (h.sweep - 1.0) != 0.0 {
            1.0 + (h.sweep - 1.0) * (-t / h.sweep_t.max(1e-3)).exp()
        } else {
            1.0
        };
        let bend = if h.bend != 0.0 {
            (h.bend * (1.0 - (-t / (h.decay * 0.8).max(1e-3)).exp()) / 12.0).exp2()
        } else {
            1.0
        };
        let hz = self.hz * self.push * sweep * bend;
        let body_env = (-t / h.decay.max(1e-3)).exp();
        let half_env = || {
            if h.decay * 0.5 >= 1e-3 {
                body_env * body_env
            } else {
                (-t / (h.decay * 0.5).max(1e-3)).exp()
            }
        };
        let m = if h.fm_index != 0.0 {
            self.mphase = (self.mphase + hz * h.fm_ratio * inv_rate).fract();
            (TAU * self.mphase).sin() * h.fm_index * half_env()
        } else {
            0.0
        };
        self.phase = (self.phase + hz * inv_rate).fract();
        let attack = (t * (1.0 / 0.0015)).min(1.0);
        let body = (TAU * self.phase + m).sin() * body_env * h.body;
        let n = if h.noise > 0.0 {
            let out = self.filter.outputs(self.noise.sample());
            if !(out.low.is_finite() && out.band.is_finite()) {
                self.filter = Svf::new(
                    self.rate,
                    h.noise_hz.clamp(20.0, self.rate * 0.2),
                    1.0 / h.noise_q.max(0.05),
                );
            }
            out.band * h.noise * (-t / h.noise_decay.max(1e-3)).exp()
        } else {
            0.0
        };
        // (A drum with no second mode is exactly the drum it was.)
        let body = if h.over > 0.0 {
            self.ophase = (self.ophase + dsp::MEMBRANE[1] * hz * inv_rate).fract();
            body + (TAU * self.ophase).sin() * half_env() * h.body * h.over
        } else {
            body
        };
        (body + n) * attack * gain * self.level
    }
}
