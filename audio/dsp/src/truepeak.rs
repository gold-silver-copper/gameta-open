//! True peak: how high a sound goes between its samples, read through the
//! one resampler.

use crate::resample::Resampler;
use crate::rest::squarable;

/// Points read a sample: four times the rate, as ITU-R BS.1770 reads a true peak.
const POINTS: usize = 4;

/// Frames a reading lags the sample it is about: half the resampler's
/// delay (its up-sampling half alone).
pub const REACH: usize = crate::resample::DELAY / 2;

/// The least share of its height a crest between samples reads at, for
/// sound up to 0.45 of the rate: a crest lying where it reads worst, between
/// two of the four points, found by the parabola through the three nearest
/// (the tests measure it against a sixteen-point reading).
pub const LOW: f32 = 0.996;

/// The share of its height a point between samples is taken to read at by
/// whoever holds a sound under a ceiling (the limiter, a guard on a file): a
/// tone in the band may read [`LOW`], a clipped band's crests (made of what
/// lies at the top of the band and over it) read up to half a percent lower,
/// and a gain still moving across the samples a crest is made of can lift it
/// by a hair more. 0.26 dB together.
pub const SHORT: f32 = 0.97;

/// Reads a sound's true peak a sample at a time: four points a sample from
/// the one [`Resampler`], and a crest between points by the parabola through
/// its three nearest, so one lying between two points is not read low.
#[derive(Clone, Debug, Default)]
pub struct TruePeak {
    up: Resampler<POINTS>,
    /// The last two points, for the crest between them and the next.
    last: [f32; 2],
}

impl TruePeak {
    /// Takes the next sample and gives the largest magnitude the sound
    /// reaches [`REACH`] frames before it, between that frame and the next
    /// (its four points, and the crests among them).
    pub fn read(&mut self, x: f32) -> f32 {
        let mut most = 0.0f32;
        for p in self.up.up(x) {
            most = most.max(p.abs()).max(self.crest(p));
        }
        most
    }

    /// Takes the next point and gives the height of the crest at the point
    /// before it, if that one stands over both its neighbours on their side
    /// of zero: the top of the parabola through the three. 0 where there is
    /// no crest.
    fn crest(&mut self, next: f32) -> f32 {
        let [a, b] = self.last;
        self.last = [b, next];
        let (a, b, c) = if b < 0.0 {
            (-a, -b, -next)
        } else {
            (a, b, next)
        };
        let bend = a - 2.0 * b + c;
        if a < 0.0 || c < 0.0 || b < a || b < c || bend >= 0.0 {
            return 0.0;
        }
        // (The top lies half a point either way at most: b is the highest.)
        let lean = squarable(a - c);
        b - 0.125 * lean * lean / bend
    }

    pub fn clear(&mut self) {
        self.up.clear();
        self.last = [0.0; 2];
    }

    pub fn silent(&self) -> bool {
        self.up.input_silent() && self.last == [0.0; 2]
    }
}
