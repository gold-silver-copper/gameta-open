//! The one resampler: N times the rate up and back down, through one
//! windowed-sinc filter each way.
//!
//! The filter has `48 N + 1` taps: a sinc cut at half the low rate (an
//! interpolator: what lies under half the rate passes, its images over it
//! go), under a Kaiser window (beta 8, some 80 dB down past the transition),
//! so it is flat to about 0.45 of the low rate and stops from about 0.55 of
//! it. Up and down each delay by half its length, `24 N` high-rate samples:
//! together 48 whole frames at the low rate, whatever N. The decimation phase is 0: a frame
//! comes back down right after its own first high-rate sample went through,
//! which is what makes the delay whole. The histories are [`Ring`]s, so every
//! dot product reads one contiguous slice.

use crate::ring::{Ring, dot};

/// Frames (at the low rate) the resampler delays by, up and down together:
/// the filter's `48 N` high-rate samples of delay, half each way.
pub const DELAY: usize = 48;

/// The Kaiser window's shape.
const BETA: f64 = 8.0;

/// A tap under this is none: the least there is in earnest is over 1e-6.
const NONE: f32 = 1e-12;

/// The modified Bessel function of the first kind, order 0 (its series).
fn bessel(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0f64, 1.0f64);
    for k in 1..40 {
        let half = x / (2.0 * k as f64);
        term *= half * half;
        sum += term;
    }
    sum
}

/// N times the rate (2, 4 or 8 are sensible): up, through one sample at a
/// time, and down.
#[derive(Clone, Debug)]
pub struct Resampler<const N: usize> {
    /// Per phase, the taps that make it from the input history (oldest
    /// first), times N.
    up: Vec<f32>,
    /// The filter for the way down (symmetric: it reads the history as it is).
    down: Vec<f32>,
    input: Ring<f32>,
    output: Ring<f32>,
}

impl<const N: usize> Default for Resampler<N> {
    fn default() -> Resampler<N> {
        Resampler::new()
    }
}

impl<const N: usize> Resampler<N> {
    /// Taps of the filter.
    pub const TAPS: usize = DELAY * N + 1;
    /// Input samples one phase reads.
    const SPAN: usize = Self::TAPS.div_ceil(N);

    pub fn new() -> Resampler<N> {
        let n = N.max(1);
        let taps = Self::TAPS;
        let mid = (taps - 1) as f64 / 2.0;
        let fc = 0.5 / n as f64;
        let mut h: Vec<f32> = (0..taps)
            .map(|i| {
                use std::f64::consts::{PI, TAU};
                let x = i as f64 - mid;
                let sinc = if x == 0.0 {
                    2.0 * fc
                } else {
                    (TAU * fc * x).sin() / (PI * x)
                };
                let edge = x / mid;
                let w = bessel(BETA * (1.0 - edge * edge).max(0.0).sqrt()) / bessel(BETA);
                // (Where the sinc is nothing its sine gives some 1e-17: times a
                // sound nearly gone that is next to nothing: `crate::rest`.)
                let tap = (sinc * w) as f32;
                if tap.abs() < NONE { 0.0 } else { tap }
            })
            .collect();
        let sum: f32 = h.iter().sum();
        for t in &mut h {
            *t /= sum;
        }
        let span = Self::SPAN;
        let mut up = vec![0.0; n * span];
        for (p, row) in up.chunks_exact_mut(span).enumerate() {
            for (j, c) in row.iter_mut().enumerate() {
                // Window index j holds the input (span - 1 - j) samples back.
                let tap = p + (span - 1 - j) * n;
                *c = h.get(tap).copied().unwrap_or(0.0) * n as f32;
            }
        }
        Resampler {
            up,
            down: h,
            input: Ring::new(span),
            output: Ring::new(taps),
        }
    }

    /// Takes the next low-rate sample and gives its N high-rate ones.
    pub fn up(&mut self, x: f32) -> [f32; N] {
        self.input.push(x);
        let span = Self::SPAN;
        let window = self.input.window(span);
        let mut out = [0.0; N];
        for (o, row) in out.iter_mut().zip(self.up.chunks_exact(span)) {
            *o = dot(row, window);
        }
        out
    }

    /// Takes the next high-rate sample on the way down.
    pub fn push(&mut self, y: f32) {
        self.output.push(y);
    }

    /// The low-rate sample the high-rate ones pushed so far come down to.
    pub fn down(&self) -> f32 {
        dot(&self.down, self.output.window(Self::TAPS))
    }

    /// Both histories back to zero.
    pub fn clear(&mut self) {
        self.input.clear();
        self.output.clear();
    }

    /// Whether both histories are zero.
    pub fn silent(&self) -> bool {
        self.input.silent() && self.output.silent()
    }

    /// Whether the input history is zero.
    pub fn input_silent(&self) -> bool {
        self.input.silent()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tap is nothing or worth having, so what is kept of a sound, times it,
    /// is never next to nothing.
    #[test]
    fn a_tap_is_nothing_or_no_small_thing() {
        fn taps<const N: usize>() {
            let r = Resampler::<N>::new();
            for t in r.up.iter().chain(&r.down) {
                let least = *t * crate::rest::SOUND as f32;
                assert!(*t == 0.0 || least.is_normal(), "{N}: {t:e}");
                assert!(*t == 0.0 || t.abs() > 1e-7, "{N}: {t:e}");
            }
            assert!(r.down.contains(&0.0));
        }
        taps::<2>();
        taps::<4>();
        taps::<8>();
    }
}
