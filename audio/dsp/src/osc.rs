//! Oscillators: band-limited classic waves (PolyBLEP), a cheap sine, and
//! mip-mapped wavetables.
//!
//! Phases are in turns (0..1); `dt` is the phase step per sample
//! (frequency / rate).

use crate::part::Part as _;
use std::f32::consts::TAU;

/// A phase step a sample, `dt` turns: no further than half a turn either
/// way, and none where it is no number.
fn step(dt: f32) -> f32 {
    if dt.is_finite() {
        dt.clamp(-0.5, 0.5)
    } else {
        0.0
    }
}

/// The correction that takes the step out of a saw at its wrap (PolyBLEP), so
/// a saw doesn't alias. `t` is the phase in 0..1, `dt` the phase step.
pub fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        2.0 * x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + 2.0 * x + 1.0
    } else {
        0.0
    }
}

/// The integral of [`blep`] (PolyBLAMP): rounds a corner where the slope
/// jumps, for triangles. Scaled for a slope change of 1 per sample.
pub fn blamp(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt - 1.0;
        -x * x * x / 3.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt + 1.0;
        x * x * x / 3.0
    } else {
        0.0
    }
}

/// A band-limited saw from a phase in 0..1 and its per-sample step.
pub fn saw(t: f32, dt: f32) -> f32 {
    2.0 * t - 1.0 - blep(t, dt)
}

/// A band-limited square (50% pulse).
pub fn square(t: f32, dt: f32) -> f32 {
    pulse(t, dt, 0.5)
}

/// A band-limited pulse, high for the first `width` (0..1) of each turn.
pub fn pulse(t: f32, dt: f32, width: f32) -> f32 {
    let dt = if dt.is_finite() {
        dt.abs().min(0.5)
    } else {
        0.0
    };
    let w = width.max(dt).min(1.0 - dt);
    let naive = if t < w { 1.0 } else { -1.0 };
    let fall = (t - w + 1.0).fract();
    naive + blep(t, dt) - blep(fall, dt)
}

/// A band-limited triangle: +1 at the turn's start, -1 halfway.
pub fn triangle(t: f32, dt: f32) -> f32 {
    let naive = 4.0 * (t - 0.5).abs() - 1.0;
    let half = (t + 0.5).fract();
    naive - 8.0 * dt * blamp(t, dt) + 8.0 * dt * blamp(half, dt)
}

/// A sine of `t` turns, cheaper than `f32::sin`: within 4e-6 of it.
pub fn sin_turns(t: f32) -> f32 {
    let mut x = t - t.round();
    // Fold into a quarter turn either side of zero.
    if x > 0.25 {
        x = 0.5 - x;
    } else if x < -0.25 {
        x = -0.5 - x;
    }
    let y = x * TAU;
    let y2 = y * y;
    y * (1.0 - y2 / 6.0 * (1.0 - y2 / 20.0 * (1.0 - y2 / 42.0 * (1.0 - y2 / 72.0))))
}

/// A bare phase that reads as any wave: advance it once per sample, then
/// ask for as many shapes as you like from that one phase (crossfade a saw
/// into a square without two oscillators drifting apart). `Default` is a
/// phase at 0.
#[derive(Clone, Copy, Debug, Default)]
pub struct Phase {
    t: f32,
    dt: f32,
}

impl Phase {
    /// One that starts `t` turns in.
    pub fn from(t: f32) -> Phase {
        Phase {
            t: t.rem_euclid(1.0),
            ..Phase::default()
        }
    }

    /// Steps for `freq` Hz at `rate`; negative runs backwards.
    pub fn advance(&mut self, rate: f32, freq: f32) {
        let dt = step(freq / rate);
        self.dt = dt.abs();
        self.t = if self.t.is_finite() {
            (self.t + dt).rem_euclid(1.0)
        } else {
            0.0
        };
    }

    /// Where it is, in turns.
    pub fn turns(&self) -> f32 {
        self.t
    }

    pub fn sine(&self) -> f32 {
        sin_turns(self.t)
    }

    pub fn saw(&self) -> f32 {
        saw(self.t, self.dt)
    }

    pub fn square(&self) -> f32 {
        square(self.t, self.dt)
    }

    pub fn pulse(&self, width: f32) -> f32 {
        pulse(self.t, self.dt, width)
    }

    /// A pulse with its average taken out, so changing the width doesn't
    /// move it off centre.
    pub fn pulse_centred(&self, width: f32) -> f32 {
        let w = width.max(self.dt).min(1.0 - self.dt);
        pulse(self.t, self.dt, width) - (2.0 * w - 1.0)
    }

    pub fn triangle(&self) -> f32 {
        triangle(self.t, self.dt)
    }
}

/// The classic waves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    Sine,
    Saw,
    Square,
    /// A pulse of this width (0..1): narrow is nasal.
    Pulse(f32),
    Triangle,
}

/// A running oscillator: a phase and a wave. The frequency is given every
/// sample, so glides, vibrato and FM need nothing extra.
#[derive(Clone, Copy, Debug)]
pub struct Osc {
    rate: f32,
    phase: f32,
    pub wave: Wave,
}

impl Osc {
    pub fn new(rate: f32, wave: Wave) -> Osc {
        Osc {
            rate,
            phase: 0.0,
            wave,
        }
    }

    /// Starts at `phase` turns instead of 0.
    pub fn at(mut self, phase: f32) -> Osc {
        self.phase = phase - phase.floor();
        self
    }

    pub fn phase(&self) -> f32 {
        self.phase
    }

    /// Steps the phase for `freq` Hz and returns the phase before the step
    /// and the step's size, for reading a custom shape.
    /// A negative frequency runs the phase backwards (through-zero FM); a
    /// frequency that isn't a number counts as 0.
    pub fn advance(&mut self, freq: f32) -> (f32, f32) {
        let dt = step(freq / self.rate);
        let t = if self.phase.is_finite() {
            self.phase
        } else {
            0.0
        };
        self.phase = (t + dt).rem_euclid(1.0);
        (t, dt.abs())
    }

    /// The next sample at `freq` Hz, in -1..1.
    pub fn next(&mut self, freq: f32) -> f32 {
        let (t, dt) = self.advance(freq);
        match self.wave {
            Wave::Sine => sin_turns(t),
            Wave::Saw => saw(t, dt),
            Wave::Square => square(t, dt),
            Wave::Pulse(w) => pulse(t, dt, w),
            Wave::Triangle => triangle(t, dt),
        }
    }
}

/// The most voices a [`Unison`] has.
pub const UNISON: usize = 7;
/// How a unison's voices crowd its centre: a voice's detune is its place
/// (-1..1, evenly spread) to this power, so most voices sit near the note
/// and the outer two spread wide (as hardware supersaws are tuned).
const SPREAD: f32 = 1.6;
/// Below this (Hz) a unison's sides are taken out (an eighth-order
/// high-pass on the side): what is low stays in the middle and sums to
/// mono whole.
const MONO_UNDER: f32 = 150.0;
/// The Qs of an eighth-order Butterworth high-pass as four biquads.
const BUTTER8: [f32; 4] = [0.509_795_6, 0.601_344_9, 0.899_976_2, 2.562_915_5];
/// Samples between two moves of the voices' drift and tuning.
const DRIFT_STEP: u32 = 32;
/// Seconds a voice's drift takes to glide to where it heads, and how
/// often, on average, it heads somewhere new.
const DRIFT_TIME: f32 = 0.8;
const DRIFT_EVERY: f32 = 2.0;

/// A bank of two to seven band-limited oscillators on one note, detuned
/// apart and spread across the stereo field, as an analog unison or a
/// supersaw is. Each voice starts at its own phase, drawn from the seed
/// (so a chord's attack never cancels and the same seed always starts
/// alike), is detuned by a power curve of its place, and drifts slowly
/// by a few cents of its own, as an analog oscillator does. Its stereo
/// is native: each voice sits at its own place (the side against the
/// middle as `width` says, -5.5 dB by default) and everything under
/// 150 Hz is in the middle, so the low end is mono.
#[derive(Clone, Copy, Debug)]
pub struct Unison {
    rate: f32,
    count: usize,
    phases: [f32; UNISON],
    /// Each voice's place (-1..1, curved), its side against the middle,
    /// its drift now (cents) and the drift it heads for, its tuning (times
    /// the note).
    places: [f32; UNISON],
    sides: [f32; UNISON],
    drift: [f32; UNISON],
    heading: [f32; UNISON],
    tuned: [f32; UNISON],
    noise: crate::noise::White,
    tick: u32,
    /// How far a drift glides a step, and how rarely a step heads anew
    /// (the noise over this).
    wander: f32,
    jump: f32,
    low: [crate::filter::Biquad; 4],
    /// The wave every voice plays.
    pub wave: Wave,
    /// Cents the outermost voices are detuned by, either way.
    pub detune: f32,
    /// How wide (the side's amplitude against the middle's, 0..1).
    pub width: f32,
    /// Cents a voice drifts by, at most about.
    pub drift_cents: f32,
    /// How much of every other voice is an octave up (0..1).
    pub above: f32,
}

impl Unison {
    /// `voices` (2..7) of `wave` at `rate`, their phases and drifts drawn
    /// from `seed`.
    pub fn new(rate: f32, wave: Wave, voices: usize, seed: u32) -> Unison {
        let count = voices.clamp(2, UNISON);
        let mut noise = crate::noise::White::new(seed.wrapping_mul(0x9E37_79B9) ^ 0x51ED);
        let phases = std::array::from_fn(|_| 0.5 + 0.5 * noise.sample());
        // Places evenly from -1 to 1, curved toward the middle; sides
        // alternate in sign along the lower half of the places, so
        // neighbours in pitch sit apart, each voice of the upper half on
        // the other side from its mirror in the lower (and the middle one
        // of an odd count in the middle), so the two sides are as loud;
        // scaled so the side's power is `width` squared of the middle's.
        let places: [f32; UNISON] = std::array::from_fn(|k| {
            let t = 2.0 * k as f32 / (count - 1) as f32 - 1.0;
            t.signum() * t.abs().powf(SPREAD)
        });
        let raw: [f32; UNISON] = std::array::from_fn(|k| {
            let t = (2.0 * k as f32 / (count - 1) as f32 - 1.0).abs();
            let low = k.min(count.saturating_sub(1 + k));
            let side = if low % 2 == 0 { t } else { -t };
            if 2 * k + 1 > count { -side } else { side }
        });
        let power = raw.iter().take(count).map(|s| s * s).sum::<f32>() / count as f32;
        let norm = power.sqrt().max(1e-6).recip();
        let rate_ok = rate.is_finite() && rate > 0.0;
        let low = std::array::from_fn(|k| {
            let q = BUTTER8.get(k).copied().unwrap_or(0.7);
            crate::filter::Biquad::highpass(rate, MONO_UNDER, q)
        });
        let mut u = Unison {
            rate: if rate_ok { rate } else { 48_000.0 },
            count,
            phases,
            places,
            sides: raw.map(|s| s * norm),
            drift: [0.0; UNISON],
            heading: [0.0; UNISON],
            tuned: [1.0; UNISON],
            noise,
            tick: 0,
            wander: 0.0,
            jump: 1.0,
            low,
            wave,
            detune: 18.0,
            width: 0.53,
            drift_cents: 3.0,
            above: 0.0,
        };
        u.wander = 1.0 - (-(DRIFT_STEP as f32) / (DRIFT_TIME * u.rate)).exp();
        u.jump = 1.0 - 2.0 * DRIFT_STEP as f32 / (DRIFT_EVERY * u.rate);
        u.drift = std::array::from_fn(|_| u.drift_cents * u.noise.sample());
        u.heading = u.drift;
        u.retune();
        u
    }

    /// How many voices it has.
    pub fn voices(&self) -> usize {
        self.count
    }

    /// Each voice's tuning, from the detune, its place and its drift.
    fn retune(&mut self) {
        let detune = if self.detune.is_finite() {
            self.detune.clamp(0.0, 100.0)
        } else {
            0.0
        };
        for ((t, place), drift) in self.tuned.iter_mut().zip(self.places).zip(self.drift) {
            *t = ((detune * place + drift) / 1200.0).exp2();
        }
    }

    /// The next stereo sample at `freq` Hz, each side in about -1..1.
    pub fn next(&mut self, freq: f32) -> (f32, f32) {
        if self.tick.is_multiple_of(DRIFT_STEP) {
            let cents = if self.drift_cents.is_finite() {
                self.drift_cents.clamp(0.0, 50.0)
            } else {
                0.0
            };
            for (d, h) in self.drift.iter_mut().zip(self.heading.iter_mut()) {
                // (It heads for a new place now and then, and glides.)
                if self.noise.sample() > self.jump {
                    *h = cents * self.noise.sample();
                }
                *d += self.wander * (*h - *d);
            }
            self.retune();
        }
        self.tick = self.tick.wrapping_add(1);
        let width = crate::unit(self.width);
        let above = crate::unit(self.above);
        let wave = self.wave;
        let play = |t: f32, dt: f32| match wave {
            Wave::Sine => sin_turns(t),
            Wave::Saw => saw(t, dt.abs()),
            Wave::Square => square(t, dt.abs()),
            // (Round its middle: a narrow one is not off to one side.)
            Wave::Pulse(w) => pulse(t, dt.abs(), w) - (2.0 * w - 1.0),
            Wave::Triangle => triangle(t, dt.abs()),
        };
        let (mut mid, mut side) = (0.0f32, 0.0f32);
        let voices = self
            .phases
            .iter_mut()
            .zip(self.tuned)
            .zip(self.sides)
            .take(self.count);
        for (k, ((phase, tune), place)) in voices.enumerate() {
            let dt = step(freq * tune / self.rate);
            let t = if phase.is_finite() { *phase } else { 0.0 };
            let mut x = play(t, dt);
            if above > 0.0 && k % 2 == 1 {
                let up = play((2.0 * t).rem_euclid(1.0), step(2.0 * dt));
                x += above * (up - x);
            }
            *phase = (t + dt).rem_euclid(1.0);
            mid += x;
            side += x * place;
        }
        for f in &mut self.low {
            side = f.run(side);
        }
        let scale = (self.count as f32).sqrt().recip();
        let (m, s) = (mid * scale, side * width * scale);
        (m + s, m - s)
    }
}
/// Two-operator FM synthesis: a modulator at `ratio` times the carrier's
/// frequency bends the carrier's phase by `index` (turns).
#[derive(Clone, Copy, Debug)]
pub struct FmPair {
    rate: f32,
    carrier: f32,
    modulator: f32,
    last: f32,
    pub ratio: f32,
    pub feedback: f32,
}

impl FmPair {
    pub fn new(rate: f32, ratio: f32) -> FmPair {
        FmPair {
            rate: crate::rate(rate),
            carrier: 0.0,
            modulator: 0.0,
            last: 0.0,
            ratio,
            feedback: 0.0,
        }
    }

    /// The next sample at carrier frequency `freq` Hz and modulation `index`
    /// (turns).
    pub fn next(&mut self, freq: f32, index: f32) -> f32 {
        let m = sin_turns(self.modulator + self.feedback * self.last);
        self.last = 0.5 * (self.last + m);
        let y = sin_turns(self.carrier + index * m);
        let dt = freq / self.rate;
        let dt = if dt.is_finite() { dt } else { 0.0 };
        let wrap = |p: f32| {
            if p.is_finite() {
                p.rem_euclid(1.0)
            } else {
                0.0
            }
        };
        self.carrier = wrap(self.carrier + dt);
        self.modulator = wrap(self.modulator + dt * self.ratio);
        if !self.last.is_finite() {
            self.last = 0.0;
        }
        y
    }
}
crate::restore_copy!(Osc, FmPair, Unison, Wave, Phase);
