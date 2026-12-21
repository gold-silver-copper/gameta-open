//! The drums of a dubstep drop, each built in layers as a producer builds
//! one: no circuit's and no skin's model, but the parts a hard electronic
//! kick and snare are made of, each a number.
//!
//! [`DubKick`]: a sine swept down onto its note in two stages (a knock that
//! is gone in a few milliseconds, then the fall onto the fundamental) and a
//! punch in the low mids beside it,
//! driven into an uneven clip for its harmonics, under a click of
//! high-passed noise. It is short: the bass owns the sustain.
//!
//! [`DubSnare`]: a body of five sines from 200 Hz, a skin's modes, that drop into their
//! pitch, a band of noise in two decays (the hit and its tail), and a
//! crack of full-band noise on the stroke; the three driven together.
//!
//! Each is hit, then run until done, as the drums of [`crate::machine`]
//! are; the knobs are read at each hit.

use crate::filter::Biquad;
use crate::noise::White;
use crate::part::Part as _;
use crate::shape::soft;
use std::f32::consts::TAU;

/// Under this a voice has rung out.
const QUIET: f32 = 1e-4;

fn within(x: f32, lo: f32, hi: f32) -> f32 {
    if x.is_finite() { x.clamp(lo, hi) } else { lo }
}

/// What a level is multiplied by each sample to fall to 1/e in `seconds`.
fn fall(rate: f32, seconds: f32) -> f32 {
    (-1.0 / (within(seconds, 1e-4, 10.0) * rate)).exp()
}

/// A dubstep kick.
///
/// Knobs: `tune` Hz (where it settles), `knock` Hz (how far over that its
/// first few milliseconds start), `sweep` Hz and `sweep_time` seconds (the
/// slower fall onto the note), `decay` seconds (its body's time constant
/// after a short hold), `drive` 0..1, `click` 0..1.
#[derive(Clone, Copy, Debug)]
pub struct DubKick {
    rate: f32,
    phase: f32,
    /// The punch: a second sine falling from the low mids, soon gone.
    punch_phase: f32,
    punch_now: f32,
    /// The two sweeps and the body, each falling.
    knock_now: f32,
    sweep_now: f32,
    body: f32,
    click_now: f32,
    hold: u32,
    age: u32,
    gain: f32,
    on: bool,
    noise: White,
    edge: Biquad,
    rumble: Biquad,
    pub tune: f32,
    pub knock: f32,
    pub sweep: f32,
    pub sweep_time: f32,
    pub decay: f32,
    pub drive: f32,
    pub click: f32,
}

impl DubKick {
    pub fn new(rate: f32, seed: u32) -> DubKick {
        let rate = crate::rate(rate);
        DubKick {
            rate,
            phase: 0.0,
            punch_phase: 0.0,
            punch_now: 0.0,
            knock_now: 0.0,
            sweep_now: 0.0,
            body: 0.0,
            click_now: 0.0,
            hold: 0,
            age: 0,
            gain: 0.0,
            on: false,
            noise: White::new(seed),
            edge: Biquad::highpass(rate, 2_500.0, 0.707),
            rumble: Biquad::highpass(rate, 28.0, 0.707),
            tune: 54.0,
            knock: 520.0,
            sweep: 130.0,
            sweep_time: 0.012,
            decay: 0.04,
            drive: 0.85,
            click: 0.6,
        }
    }

    /// Strikes at `vel` 0..1.
    pub fn hit(&mut self, vel: f32) {
        self.gain = 0.35 + 0.65 * within(vel, 0.0, 1.0);
        // (From the top of the sine's rise: the stroke starts at zero.)
        self.phase = 0.0;
        self.punch_phase = 0.0;
        self.punch_now = 1.0;
        self.knock_now = 1.0;
        self.sweep_now = 1.0;
        self.body = 1.0;
        self.click_now = 1.0;
        self.hold = (0.02 * self.rate) as u32;
        self.age = 0;
        self.on = true;
    }

    pub fn done(&self) -> bool {
        !self.on
    }

    pub fn run(&mut self) -> f32 {
        if !self.on {
            return 0.0;
        }
        let tune = within(self.tune, 20.0, 200.0);
        let hz = tune
            + within(self.knock, 0.0, 4_000.0) * self.knock_now
            + within(self.sweep, 0.0, 1_000.0) * self.sweep_now;
        self.phase += hz / self.rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        self.knock_now *= fall(self.rate, 0.005);
        self.sweep_now *= fall(self.rate, self.sweep_time);
        // (Half a millisecond to speak, so the stroke is no step.)
        let rise = (self.age as f32 / (0.0005 * self.rate)).min(1.0);
        self.age = self.age.saturating_add(1);
        if self.hold > 0 {
            self.hold -= 1;
        } else {
            self.body *= fall(self.rate, self.decay);
        }
        let drive = 1.0 + 8.0 * within(self.drive, 0.0, 1.0);
        // (The punch: from 280 Hz down to 110, a chest's knock.)
        self.punch_phase += (110.0 + 170.0 * self.punch_now) / self.rate;
        if self.punch_phase >= 1.0 {
            self.punch_phase -= 1.0;
        }
        let punch = (TAU * self.punch_phase).sin() * self.punch_now * 0.8;
        self.punch_now *= fall(self.rate, 0.022);
        let sine = ((TAU * self.phase).sin() * self.body + punch) * rise;
        // (Uneven: a bias into the clip gives the even harmonics too.)
        let bias = 0.5 * within(self.drive, 0.0, 1.0) * self.body;
        let driven = (soft(sine * drive + bias) - soft(bias)) / soft(drive);
        let click = self.edge.run(self.noise.sample()) * self.click_now;
        self.click_now *= fall(self.rate, 0.003);
        let y = self.rumble.run(driven) + 1.2 * within(self.click, 0.0, 1.0) * click * rise;
        if self.body < QUIET {
            self.on = false;
        }
        soft(y * 1.1) * self.gain
    }
}

/// A dubstep snare.
///
/// Knobs: `tune` Hz (its body), `body` seconds (the body's time constant),
/// `snap` seconds and `tail` seconds (the noise's two time constants),
/// `bright` Hz (where the noise's band begins), `drive` 0..1, `crack` 0..1.
#[derive(Clone, Copy, Debug)]
pub struct DubSnare {
    rate: f32,
    phases: [f32; 5],
    drop: f32,
    body_now: f32,
    snap_now: f32,
    tail_now: f32,
    crack_now: f32,
    age: u32,
    gain: f32,
    on: bool,
    noise: White,
    low_cut: Biquad,
    high_cut: Biquad,
    presence: Biquad,
    pub tune: f32,
    pub body: f32,
    pub snap: f32,
    pub tail: f32,
    pub bright: f32,
    pub drive: f32,
    pub crack: f32,
}

impl DubSnare {
    pub fn new(rate: f32, seed: u32) -> DubSnare {
        let rate = crate::rate(rate);
        DubSnare {
            rate,
            phases: [0.0; 5],
            drop: 0.0,
            body_now: 0.0,
            snap_now: 0.0,
            tail_now: 0.0,
            crack_now: 0.0,
            age: 0,
            gain: 0.0,
            on: false,
            noise: White::new(seed),
            low_cut: Biquad::highpass(rate, 500.0, 0.707),
            high_cut: Biquad::lowpass(rate, 11_000.0, 0.707),
            presence: Biquad::peak(rate, 4_200.0, 0.9, 3.0),
            tune: 205.0,
            body: 0.05,
            snap: 0.035,
            tail: 0.085,
            bright: 500.0,
            drive: 0.3,
            crack: 0.6,
        }
    }

    /// Strikes at `vel` 0..1.
    pub fn hit(&mut self, vel: f32) {
        self.gain = 0.35 + 0.65 * within(vel, 0.0, 1.0);
        self.phases = [0.0; 5];
        self.drop = 1.0;
        self.body_now = 1.0;
        self.snap_now = 1.0;
        self.tail_now = 1.0;
        self.crack_now = 1.0;
        self.age = 0;
        self.low_cut = Biquad::highpass(self.rate, within(self.bright, 200.0, 8_000.0), 0.707);
        self.on = true;
    }

    pub fn done(&self) -> bool {
        !self.on
    }

    pub fn run(&mut self) -> f32 {
        if !self.on {
            return 0.0;
        }
        let tune = within(self.tune, 80.0, 600.0);
        // (The skin's pitch drops into its note in a few milliseconds.)
        let bend = 1.0 + 0.6 * self.drop;
        self.drop *= fall(self.rate, 0.006);
        let rise = (self.age as f32 / (0.0004 * self.rate)).min(1.0);
        self.age = self.age.saturating_add(1);
        let mut body = 0.0;
        // (A skin's modes are not harmonics.)
        let partials = [
            (1.0, 1.0),
            (1.59, 0.5),
            (2.14, 0.5),
            (2.65, 0.45),
            (3.5, 0.3),
        ];
        for (phase, (ratio, level)) in self.phases.iter_mut().zip(partials) {
            *phase += tune * ratio * bend / self.rate;
            if *phase >= 1.0 {
                *phase -= 1.0;
            }
            body += (TAU * *phase).sin() * level;
        }
        body *= self.body_now;
        self.body_now *= fall(self.rate, self.body);
        let white = self.noise.sample();
        let band = self
            .presence
            .run(self.high_cut.run(self.low_cut.run(white)));
        let noise = band * (0.65 * self.snap_now + 0.35 * self.tail_now);
        self.snap_now *= fall(self.rate, self.snap);
        self.tail_now *= fall(self.rate, self.tail);
        let crack = white * self.crack_now * within(self.crack, 0.0, 1.0);
        self.crack_now *= fall(self.rate, 0.0012);
        let drive = 1.0 + 4.0 * within(self.drive, 0.0, 1.0);
        let mix = (0.4 * body + 0.7 * noise + 1.0 * crack) * rise;
        if self.tail_now < QUIET && self.body_now < QUIET {
            self.on = false;
        }
        soft(mix * drive) / soft(drive) * self.gain
    }
}

crate::restore_copy!(DubKick);
crate::restore_copy!(DubSnare);
