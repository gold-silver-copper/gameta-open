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
//!
//! Every `N`th tap from the middle is nothing (the sinc crosses zero there), so
//! no sum has it: phase 0 on the way up is the input itself, at the middle tap,
//! and the way down is a product shorter by one in `N`. What is left is added
//! up in the order it always was, and comes to the same to the last bit.

use crate::ring::Ring;

/// Frames (at the low rate) the resampler delays by, up and down together:
/// the filter's `48 N` high-rate samples of delay, half each way.
pub const DELAY: usize = 48;

/// Where the filter's middle is, in frames at the low rate.
const MIDDLE: usize = DELAY / 2;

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
        let mut rows = out.iter_mut().zip(self.up.chunks_exact(span));
        // (Of the first row only the middle tap is anything.)
        if let Some((o, row)) = rows.next()
            && let (Some(t), Some(x)) = (row.get(MIDDLE), window.get(MIDDLE))
        {
            *o = t * x;
        }
        for (o, row) in rows {
            // (And of the others the first is past the filter's end.)
            let of = row.iter().zip(window).skip(1);
            *o = of.map(|(t, x)| t * x).sum();
        }
        out
    }

    /// Takes the next high-rate sample on the way down.
    pub fn push(&mut self, y: f32) {
        self.output.push(y);
    }

    /// The low-rate sample the high-rate ones pushed so far come down to.
    pub fn down(&self) -> f32 {
        let (taps, _) = self.down.as_chunks::<N>();
        let (window, _) = self.output.window(Self::TAPS).as_chunks::<N>();
        // (Each chunk's first tap is nothing, but for the middle one.)
        let add = |sum: f32, (taps, xs): (&[f32; N], &[f32; N])| {
            let of = taps.iter().zip(xs).skip(1);
            of.fold(sum, |sum, (t, x)| sum + t * x)
        };
        let mut chunks = taps.iter().zip(window);
        let mut sum = chunks.by_ref().take(MIDDLE).fold(0.0, add);
        if let Some((taps, xs)) = chunks.next() {
            if let (Some(t), Some(x)) = (taps.first(), xs.first()) {
                sum += t * x;
            }
            sum = add(sum, (taps, xs));
        }
        chunks.fold(sum, add)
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

    /// The sums leave out the taps that are nothing, and those only: they are the
    /// whole products to the bit, of noise, a sound dying away, silence and what
    /// comes after it. (The fault: a filter with something at every tap.)
    #[test]
    fn the_sums_without_the_nothings_are_the_whole_ones() {
        fn dot(a: &[f32], b: &[f32]) -> f32 {
            a.iter().zip(b).map(|(x, y)| x * y).sum()
        }
        fn whole<const N: usize>(r: &mut Resampler<N>, noise: &mut u32) -> usize {
            let mut wrong = 0;
            for i in 0..6_000 {
                *noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let x = (*noise >> 8) as f32 / (1 << 23) as f32 - 1.0;
                let x = match i / 1_000 {
                    0 | 5 => x,
                    1 => x * 0.98f32.powi(i % 1_000),
                    2 => 0.0,
                    3 => 40.0 * x,
                    _ => -0.0,
                };
                let up = r.up(x);
                let window = r.input.window(Resampler::<N>::SPAN);
                let rows = r.up.chunks_exact(Resampler::<N>::SPAN);
                let all = rows.zip(up).filter(|(row, y)| dot(row, window) != *y);
                wrong += all.count();
                for y in up {
                    r.push(y);
                    let all = dot(&r.down, r.output.window(Resampler::<N>::TAPS));
                    wrong += usize::from(all != r.down());
                }
            }
            wrong
        }
        fn both<const N: usize>() {
            let mut noise = 7;
            assert_eq!(whole(&mut Resampler::<N>::new(), &mut noise), 0, "{N}");
            let mut full = Resampler::<N>::new();
            for t in full.up.iter_mut().chain(&mut full.down) {
                *t += 1e-3;
            }
            assert!(whole(&mut full, &mut noise) > 1_000, "{N}: not seen");
        }
        both::<2>();
        both::<4>();
        both::<8>();
    }
}
