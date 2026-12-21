//! A three-band compressor that presses both ways, after the one every
//! dubstep bass is put through: the sound is split at [`SPLITS`] into a
//! low, a middle and a top; in each, what is louder than [`OVER`] is
//! pressed down and what is quieter than [`UNDER`] is brought up, so the
//! quiet detail of every band stands beside its peaks. The bands sum flat
//! when it does nothing (`DEPTH` 0): then it is an all-pass.
//!
//! Both sides share each band's gain (the image stays put). What is under
//! [`FLOOR`] is not brought up: silence and hiss stay where they were.

use crate::filter::Biquad;
use crate::part::{Part, Table};
use crate::smooth::coef;
use std::f32::consts::FRAC_1_SQRT_2 as BUTTER;

/// Where the three bands meet (Hz).
pub const SPLITS: [f32; 2] = [88.0, 2_500.0];
/// Over this level (dB, a band's peak) a band is pressed down, [`DOWN`]:1.
pub const OVER: f32 = -18.0;
/// Under this level a band is brought up, [`UP`]:1.
pub const UNDER: f32 = -24.0;
pub const DOWN: f32 = 10.0;
pub const UP: f32 = 4.0;
/// The most a band is brought up (dB).
pub const MOST: f32 = 24.0;
/// Under this level (dB) nothing is brought up; the lift fades in over
/// the 12 dB above it.
pub const FLOOR: f32 = -84.0;
/// Each band's release (seconds, of its level in dB) and how long its
/// peak is held (seconds: a cycle of the lowest sound in it, so a steady
/// tone's level does not ripple and the gain does not bend its wave).
const TIMES: [(f32, f32); 3] = [(0.09, 0.035), (0.06, 0.012), (0.04, 0.000_5)];
/// How fast a peak no longer held falls (seconds).
const LET_GO: f32 = 0.004;
/// The level silence reads (dB).
const SILENT: f32 = -120.0;

/// One side's filters: the two crossovers, and the all-pass that keeps the
/// low band in step with the other two.
#[derive(Clone, Copy, Debug)]
struct Side {
    low: [Biquad; 2],
    rest: [Biquad; 2],
    step: Biquad,
    mid: [Biquad; 2],
    top: [Biquad; 2],
}

impl Side {
    fn new(rate: f32) -> Side {
        let [a, b] = SPLITS;
        Side {
            low: [Biquad::lowpass(rate, a, BUTTER); 2],
            rest: [Biquad::highpass(rate, a, BUTTER); 2],
            step: Biquad::allpass(rate, b, BUTTER),
            mid: [Biquad::lowpass(rate, b, BUTTER); 2],
            top: [Biquad::highpass(rate, b, BUTTER); 2],
        }
    }

    fn run(&mut self, x: f32) -> [f32; 3] {
        let x = if x.is_finite() { x } else { 0.0 };
        let through = |f: &mut [Biquad; 2], x: f32| f.iter_mut().fold(x, |y, f| f.run(y));
        let low = self.step.run(through(&mut self.low, x));
        let rest = through(&mut self.rest, x);
        [
            low,
            through(&mut self.mid, rest),
            through(&mut self.top, rest),
        ]
    }

    fn all(&mut self) -> impl Iterator<Item = &mut Biquad> {
        self.low
            .iter_mut()
            .chain(&mut self.rest)
            .chain(std::iter::once(&mut self.step))
            .chain(&mut self.mid)
            .chain(&mut self.top)
    }

    fn quiet(&self) -> bool {
        self.low
            .iter()
            .chain(&self.rest)
            .chain(std::iter::once(&self.step))
            .chain(&self.mid)
            .chain(&self.top)
            .all(Biquad::quiet)
    }
}

/// A band's follower: its peak, held a cycle and then let go, and that in
/// dB, which rises at once and falls at the band's release. A band is
/// judged at this level: a stroke is pressed from its first sample, and
/// the lift a silence earned is gone the moment a note starts.
#[derive(Clone, Copy, Debug)]
struct Follower {
    peak: f32,
    db: f32,
    /// Samples the peak is held yet, and for how many it is held.
    held: u32,
    hold: u32,
    let_go: f32,
    release: f32,
}

impl Follower {
    fn hears(&mut self, level: f32) -> f32 {
        if level >= self.peak {
            self.peak = level;
            self.held = self.hold;
        } else if self.held > 0 {
            self.held -= 1;
        } else {
            self.peak = level.max(self.peak - self.let_go * self.peak);
        }
        let now = if self.peak > 1e-6 {
            20.0 * self.peak.log10()
        } else {
            SILENT
        };
        if now > self.db {
            self.db = now;
        } else {
            self.db += self.release * (now - self.db);
        }
        self.db
    }
}

/// The gain (dB) a band at `level` dB is given, pressing down by `down`
/// and bringing up by `up` (each 0..1 of the whole).
pub fn curve(level: f32, up: f32, down: f32) -> f32 {
    if level > OVER {
        down * (OVER - level) * (1.0 - 1.0 / DOWN)
    } else if level < UNDER {
        let lift = ((UNDER - level) * (1.0 - 1.0 / UP)).min(MOST);
        up * lift * ((level - FLOOR) / 12.0).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The three-band compressor. `DEPTH` 0..1 is how much of it there is,
/// `UP` and `DOWN` 0..1 how much of each way; `TIME` stretches every
/// release; `LOW`, `MID` and `HIGH` are the bands' levels after
/// (dB) and `OUT` the whole's.
#[derive(Clone, Debug)]
pub struct Ott {
    rate: f32,
    sides: [Side; 2],
    bands: [Follower; 3],
    /// Each band's gain now (dB), as last run.
    gains: [f32; 3],
    depth: f32,
    up: f32,
    down: f32,
    levels: [f32; 3],
    out: f32,
}

crate::params!(Ott {
    DEPTH: Gain = Block(0.0, 1.0, 1.0),
    TIME: Ratio = Block(0.1, 10.0, 1.0),
    UP: Gain = Block(0.0, 1.0, 1.0),
    DOWN: Gain = Block(0.0, 1.0, 1.0),
    LOW: Db = Block(-24.0, 24.0, 0.0),
    MID: Db = Block(-24.0, 24.0, 0.0),
    HIGH: Db = Block(-24.0, 24.0, 0.0),
    OUT: Db = Block(-24.0, 24.0, 0.0),
});

impl Ott {
    pub fn new(rate: f32) -> Ott {
        let rate = crate::rate(rate);
        let still = Follower {
            peak: 0.0,
            db: SILENT,
            held: 0,
            hold: 0,
            let_go: 0.0,
            release: 0.0,
        };
        let mut o = Ott {
            rate,
            sides: [Side::new(rate); 2],
            bands: [still; 3],
            gains: [0.0; 3],
            depth: 1.0,
            up: 1.0,
            down: 1.0,
            levels: [0.0; 3],
            out: 0.0,
        };
        o.set(&Ott::TABLE.defaults());
        o
    }

    /// Each band's gain (dB) at the last frame run: low, middle, top.
    pub fn gains(&self) -> [f32; 3] {
        self.gains
    }
}

impl Part for Ott {
    type Frame = [f32; 2];
    const PARAMS: Table = Ott::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [depth, time, up, down, low, mid, high, out, ..] = *p {
            self.depth = depth;
            self.up = up;
            self.down = down;
            self.levels = [low, mid, high];
            self.out = out;
            for (band, (release, hold)) in self.bands.iter_mut().zip(TIMES) {
                band.release = coef(self.rate, release * time);
                band.hold = (hold * self.rate) as u32;
                band.let_go = coef(self.rate, LET_GO);
            }
        }
    }

    fn run(&mut self, [l, r]: [f32; 2]) -> [f32; 2] {
        let [left, right] = &mut self.sides;
        let (ls, rs) = (left.run(l), right.run(r));
        let mut y = [0.0f32; 2];
        let bands = self.bands.iter_mut().zip(&mut self.gains);
        for (((band, gain), (a, b)), level) in bands.zip(ls.into_iter().zip(rs)).zip(self.levels) {
            let heard = band.hears(a.abs().max(b.abs()));
            *gain = self.depth * curve(heard, self.up, self.down);
            let g = 10f32.powf((*gain + level + self.out) / 20.0);
            let [yl, yr] = &mut y;
            *yl += a * g;
            *yr += b * g;
        }
        y
    }

    fn reset(&mut self) {
        for side in &mut self.sides {
            for f in side.all() {
                f.reset();
            }
        }
        for band in &mut self.bands {
            band.peak = 0.0;
            band.db = SILENT;
            band.held = 0;
        }
        self.gains = [0.0; 3];
    }

    fn quiet(&self) -> bool {
        self.sides.iter().all(Side::quiet) && self.bands.iter().all(|b| b.peak <= 1e-6)
    }
}

/// An [`Ott`]'s dry twin: what it does to what passes it when it does
/// nothing (its crossovers' turn of the phase), whatever it is set to.
#[derive(Clone, Debug)]
pub struct OttDry(Ott);

impl Part for OttDry {
    type Frame = [f32; 2];
    const PARAMS: Table = Ott::TABLE;

    fn set(&mut self, _: &[f32]) {}

    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        self.0.run(x)
    }

    fn reset(&mut self) {
        self.0.reset();
    }

    fn quiet(&self) -> bool {
        self.0.quiet()
    }
}

impl crate::combine::Dry for Ott {
    type Twin = OttDry;

    fn twin(&self) -> OttDry {
        let mut still = Ott::new(self.rate);
        still.set(&[0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        OttDry(still)
    }
}
