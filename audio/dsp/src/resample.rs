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
//! which is what makes the delay whole.
//!
//! Every `N`th tap from the middle is nothing (the sinc crosses zero there), so
//! no sum has it: phase 0 on the way up is the input itself, at the middle tap,
//! and on the way down the high-rate samples are kept by phase, a [`Ring`] each,
//! of which one gives the middle tap alone. So all that is left are products of
//! [`DELAY`] taps with one contiguous slice ([`dot`]).

use crate::ring::{Ring, dot};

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
    /// Per phase after the first, the taps that make it from the input history
    /// (oldest first), times N.
    up: Vec<f32>,
    /// Per phase after the first, the taps it comes down by.
    down: Vec<f32>,
    /// The middle tap, which is all there is of the first phase.
    middle: f32,
    input: Ring<f32>,
    /// What is on its way down, by turns: sample `k` pushed is in ring `k % N`.
    output: Vec<Ring<f32>>,
    /// Whose turn is next.
    turn: usize,
}

impl<const N: usize> Default for Resampler<N> {
    fn default() -> Resampler<N> {
        Resampler::new()
    }
}

impl<const N: usize> Resampler<N> {
    /// Taps of the filter.
    pub const TAPS: usize = DELAY * N + 1;

    /// The filter itself.
    fn taps() -> Vec<f32> {
        let taps = Self::TAPS;
        let mid = (taps - 1) as f64 / 2.0;
        let fc = 0.5 / N.max(1) as f64;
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
        h
    }

    pub fn new() -> Resampler<N> {
        let h = Self::taps();
        let tap = |i: usize| h.get(i).copied().unwrap_or(0.0);
        // (Up, the oldest input meets the last tap of its phase; down, the oldest
        // sample the first.)
        let phases = || (1..N).flat_map(|p| (0..DELAY).map(move |j| (p, j)));
        Resampler {
            up: phases()
                .map(|(p, j)| tap(p + (DELAY - 1 - j) * N) * N as f32)
                .collect(),
            down: phases().map(|(p, j)| tap(p + j * N)).collect(),
            middle: tap(MIDDLE * N),
            input: Ring::new(DELAY),
            output: vec![Ring::new(DELAY); N],
            turn: 0,
        }
    }

    /// Takes the next low-rate sample and gives its N high-rate ones.
    pub fn up(&mut self, x: f32) -> [f32; N] {
        self.input.push(x);
        let window = self.input.window(DELAY);
        let mut out = [self.middle * N as f32 * self.input.back(MIDDLE); N];
        let (rows, _) = self.up.as_chunks::<DELAY>();
        for (o, row) in out.iter_mut().skip(1).zip(rows) {
            *o = dot(row, window);
        }
        out
    }

    /// Takes the next high-rate sample on the way down.
    pub fn push(&mut self, y: f32) {
        if let Some(ring) = self.output.get_mut(self.turn) {
            ring.push(y);
        }
        self.turn = (self.turn + 1) % N;
    }

    /// The low-rate sample the high-rate ones pushed so far come down to: the
    /// latest of them is of the first phase, the one after it (so the longest
    /// ago) of the next.
    pub fn down(&self) -> f32 {
        let ring = |p: usize| self.output.get((self.turn + N - 1 + p) % N);
        let mut sum = ring(0).map_or(0.0, |r| self.middle * r.back(MIDDLE));
        for (p, taps) in (1..N).zip(self.down.as_chunks::<DELAY>().0) {
            sum += ring(p).map_or(0.0, |r| dot(taps, r.window(DELAY)));
        }
        sum
    }

    /// Both histories back to zero.
    pub fn clear(&mut self) {
        self.input.clear();
        self.output.iter_mut().for_each(Ring::clear);
        self.turn = 0;
    }

    /// Whether both histories are zero.
    pub fn silent(&self) -> bool {
        self.input.silent() && self.output.iter().all(Ring::silent)
    }

    /// Whether the input history is zero.
    pub fn input_silent(&self) -> bool {
        self.input.silent()
    }
}

/// What went through it, copied back in place. (Its filter is every one's.)
impl<const N: usize> crate::Restore for Resampler<N> {
    fn restore(&mut self, made: &Self) {
        let Resampler {
            up: _,
            down: _,
            middle: _,
            input,
            output,
            turn,
        } = made;
        self.input.restore(input);
        self.output.restore(output);
        self.turn = *turn;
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
            let (r, whole) = (Resampler::<N>::new(), Resampler::<N>::taps());
            for t in r.up.iter().chain(&r.down).chain(&whole) {
                let least = *t * crate::rest::SOUND as f32;
                assert!(*t == 0.0 || least.is_normal(), "{N}: {t:e}");
                assert!(*t == 0.0 || t.abs() > 1e-7, "{N}: {t:e}");
            }
            assert!(whole.contains(&0.0) && !r.down.contains(&0.0) && !r.up.contains(&0.0));
        }
        taps::<2>();
        taps::<4>();
        taps::<8>();
    }

    /// What it makes of noise, a sound dying away, silence and what comes after it.
    fn sounds(k: usize, noise: &mut u32) -> f32 {
        *noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let x = (*noise >> 8) as f32 / (1 << 23) as f32 - 1.0;
        match k / 1_000 {
            0 | 5 => x,
            1 => x * 0.98f32.powi(k as i32 % 1_000),
            2 => 0.0,
            3 => 40.0 * x,
            _ => -0.0,
        }
    }

    /// Up and down are the whole filter over all it has heard, one product after
    /// another in double precision, to the rounding of single: whichever phase the
    /// latest sample is of. (The fault: a filter with something at every tap.)
    #[test]
    fn it_is_the_whole_filter() {
        fn far<const N: usize>(taps: &[f32]) -> f64 {
            let mut r = Resampler::<N>::new();
            let (mut came, mut made) = (
                vec![0.0f32; Resampler::<N>::TAPS],
                vec![0.0f32; Resampler::<N>::TAPS],
            );
            let (mut noise, mut worst) = (7, 0.0f64);
            let mut against = |got: f32, taps: &mut dyn Iterator<Item = f32>, heard: &[f32]| {
                let all: Vec<f64> = (taps.zip(heard.iter().rev()))
                    .map(|(t, x)| f64::from(t) * f64::from(*x))
                    .collect();
                let size: f64 = all.iter().map(|x| x.abs()).sum();
                worst =
                    worst.max((f64::from(got) - all.iter().sum::<f64>()).abs() / size.max(1e-9));
            };
            for k in 0..6_000 {
                let x = sounds(k, &mut noise);
                came.push(x);
                let up = r.up(x);
                for (p, y) in up.into_iter().enumerate() {
                    let phase = taps.iter().skip(p).step_by(N);
                    against(y, &mut phase.map(|t| t * N as f32), &came);
                    r.push(y);
                    made.push(y);
                    against(r.down(), &mut taps.iter().copied(), &made);
                }
            }
            worst
        }
        fn both<const N: usize>() {
            let mut taps = Resampler::<N>::taps();
            let near = far::<N>(&taps);
            assert!(near < 1e-6, "{N}: {near:e}");
            taps.iter_mut().for_each(|t| *t += 1e-3);
            assert!(far::<N>(&taps) > 1e-3, "{N}: not seen");
        }
        both::<2>();
        both::<4>();
        both::<8>();
    }
}
