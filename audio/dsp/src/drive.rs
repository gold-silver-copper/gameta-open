//! Drive: a tanh with its aliasing reduced, run at twice the rate on what
//! lies over a crossover, so heavy drive keeps its sub clean; and its dry twin.

use crate::combine::{Dry, Oversampled};
use crate::filter::{Biquad, Mode};
use crate::part::{Part, Table};
use crate::resample::DELAY;
use crate::ring::Ring;
use crate::shape::AdaaTanh;
use std::f32::consts::FRAC_1_SQRT_2;

/// The most the drive turns the band up into the tanh (times).
const MOST: f32 = 64.0;

/// A drive. The input is split at `CROSSOVER` by a Linkwitz-Riley pair (two
/// fourth-order filters, a low-pass and a high-pass, in phase at every
/// frequency and summing to an all-pass). The high band is turned up by up
/// to 36 dB and through a tanh with antiderivative antialiasing (which reduces
/// its aliasing) at twice the rate (four times measured only 3 dB cleaner at full drive, for twice the
/// cost), tilted brighter or darker by `TONE` (-1..1, a shelf over 1.5 kHz
/// of up to 9 dB either way), and takes the high band's place by `DRIVE`:
/// the output is the low band plus the high band plus `DRIVE` times (the
/// driven band less the high band), all delayed by the oversampler's
/// latency. At `DRIVE` 0 it is the input through the pair's all-pass (every
/// tone at its level); at any drive the two bands meet in phase at the
/// crossover (no notch); under the crossover the low band is clean at any
/// drive, so a heavy drive keeps its sub, and what is left clean of the high
/// band at full drive falls away under the crossover at 24 dB an octave.
///
/// A path beside it that is to sum with it (a parallel drive bus, a wet/dry
/// mix) must turn as the pair does: its dry twin, [`DriveDry`], is the input
/// through the same split and delay, and a neutral drive is that twin bit for
/// bit, so the two sum coherently at the crossover too.
#[derive(Clone, Debug)]
pub struct Drive {
    rate: f32,
    split: Split,
    shaper: Oversampled<2, AdaaTanh>,
    tilt: Biquad,
    drive: f32,
    gain: f32,
}

/// The drive's split: the input into a Linkwitz-Riley pair, and each band
/// delayed by the drive's latency.
#[derive(Clone, Debug)]
struct Split {
    low: [Biquad; 2],
    high: [Biquad; 2],
    lows: Ring<f32>,
    highs: Ring<f32>,
}

impl Split {
    fn new(rate: f32) -> Split {
        Split {
            low: [Biquad::new(Mode::Lowpass, rate); 2],
            high: [Biquad::new(Mode::Highpass, rate); 2],
            lows: Ring::new(DELAY + 1),
            highs: Ring::new(DELAY + 1),
        }
    }

    fn tune(&mut self, crossover: f32) {
        for f in self.low.iter_mut().chain(&mut self.high) {
            f.set(&[crossover, FRAC_1_SQRT_2, 0.0]);
        }
    }

    /// The two bands of `x`, as they are now.
    #[inline]
    fn bands(&mut self, x: f32) -> (f32, f32) {
        let [a, b] = &mut self.low;
        let l = b.run(a.run(x));
        let [c, d] = &mut self.high;
        let h = d.run(c.run(x));
        (l, h)
    }

    /// The two bands as they were the drive's latency ago, `(l, h)` now in.
    #[inline]
    fn late(&mut self, (l, h): (f32, f32)) -> (f32, f32) {
        self.lows.push(l);
        self.highs.push(h);
        (self.lows.back(DELAY), self.highs.back(DELAY))
    }

    fn reset(&mut self) {
        self.low
            .iter_mut()
            .chain(&mut self.high)
            .for_each(Biquad::reset);
        self.lows.clear();
        self.highs.clear();
    }

    fn quiet(&self) -> bool {
        self.low.iter().chain(&self.high).all(Biquad::quiet)
            && self.lows.silent()
            && self.highs.silent()
    }
}

crate::params!(Drive {
    DRIVE: Ratio = Audio(0.0, 1.0, 0.5),
    CROSSOVER: Hz = Block(20.0, 1_000.0, 150.0),
    TONE: Ratio = Block(-1.0, 1.0, 0.0),
});

impl Drive {
    pub fn new(rate: f32) -> Drive {
        let rate = crate::rate(rate);
        let mut d = Drive {
            rate,
            split: Split::new(rate),
            shaper: Oversampled::new(AdaaTanh::default()),
            tilt: Biquad::new(Mode::HighShelf, rate),
            drive: 0.0,
            gain: 1.0,
        };
        let v = Drive::TABLE.defaults();
        d.set(&v);
        d
    }

    fn amount(&mut self, drive: f32) {
        self.drive = drive;
        self.gain = 1.0 + (MOST - 1.0) * drive * drive;
    }
}

impl Part for Drive {
    type Frame = f32;
    const PARAMS: Table = Drive::TABLE;
    const LATENCY: usize = DELAY;

    fn set(&mut self, p: &[f32]) {
        if let [drive, crossover, tone, ..] = *p {
            self.amount(drive);
            self.split.tune(crossover);
            self.tilt.set(&[1_500.0, FRAC_1_SQRT_2, 9.0 * tone]);
        }
    }

    fn track(&mut self, p: &[f32]) {
        if let [drive, ..] = *p {
            self.amount(drive);
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let (l, h) = self.split.bands(x);
        let g = self.gain;
        let driven = self.tilt.run(self.shaper.run(h * g) / g.sqrt());
        let (l, h) = self.split.late((l, h));
        l + h + self.drive * (driven - h)
    }

    fn reset(&mut self) {
        self.split.reset();
        self.shaper.reset();
        self.tilt.reset();
    }

    fn quiet(&self) -> bool {
        self.split.quiet() && self.shaper.quiet() && self.tilt.quiet()
    }
}

impl Dry for Drive {
    type Twin = DriveDry;

    fn twin(&self) -> DriveDry {
        DriveDry::new(self.rate)
    }
}

/// A drive's dry twin: the input through the drive's split and delay with
/// nothing driven (an all-pass at the crossover, late by the drive's
/// latency), set by the drive's own table (it hears `CROSSOVER` and nothing
/// else). Beside a drive it sums with it coherently: a neutral drive is this,
/// bit for bit. A song's parallel dry path beside a drive is this node
/// (`fx::DriveDry`), given the drive's crossover.
#[derive(Clone, Debug)]
pub struct DriveDry {
    rate: f32,
    split: Split,
}

impl DriveDry {
    pub fn new(rate: f32) -> DriveDry {
        let rate = crate::rate(rate);
        let mut d = DriveDry {
            rate,
            split: Split::new(rate),
        };
        let v = Drive::TABLE.defaults();
        d.set(&v);
        d
    }
}

impl Part for DriveDry {
    type Frame = f32;
    const PARAMS: Table = Drive::TABLE;
    const LATENCY: usize = DELAY;

    fn set(&mut self, p: &[f32]) {
        if let [_, crossover, ..] = *p {
            self.split.tune(crossover);
        }
    }

    /// (Only the drive's amount is audio-rate, and it hears nothing of it.)
    fn track(&mut self, _: &[f32]) {}

    fn run(&mut self, x: f32) -> f32 {
        let bands = self.split.bands(x);
        let (l, h) = self.split.late(bands);
        l + h
    }

    fn reset(&mut self) {
        self.split.reset();
    }

    fn quiet(&self) -> bool {
        self.split.quiet()
    }
}

impl Dry for DriveDry {
    type Twin = DriveDry;

    fn twin(&self) -> DriveDry {
        DriveDry::new(self.rate)
    }
}
