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
//! It keeps no history: each sample, as it comes, is added to every output it
//! will be heard in, its part of each. An output is so the sum of the same
//! products in the same order as a dot product over the history gives, oldest
//! first, the same to the bit; but the outputs of a sample are added to side by
//! side, where a dot product waits for each sum before the next.

/// Frames (at the low rate) the resampler delays by, up and down together:
/// the filter's `48 N` high-rate samples of delay, half each way.
pub const DELAY: usize = 48;

/// The Kaiser window's shape.
const BETA: f64 = 8.0;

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

/// A tap under this is none: the least there is in earnest is over 1e-7.
const FAINT: f32 = 1e-12;

/// What a sum of no products is (as [`Iterator::sum`] has it).
const NONE: f32 = -0.0;

/// N times the rate (2, 4 or 8 are sensible): up, through one sample at a
/// time, and down.
#[derive(Clone, Debug)]
pub struct Resampler<const N: usize> {
    /// What an input is of each of the N outputs `ago` samples after it: times
    /// N, `up[ago]`.
    up: Vec<[f32; N]>,
    /// What each of N high-rate samples is of the output `ago` groups after
    /// theirs: `down[phase][ago]`, and of the one after those ([`DELAY`] on)
    /// the last sample alone is anything, `edge`.
    down: Vec<[f32; DELAY]>,
    edge: f32,
    /// The outputs to come, up and down, of what has come so far.
    rising: [[f32; N]; DELAY],
    falling: [f32; DELAY],
    /// The high-rate samples after a frame's first, until the next's.
    held: [f32; N],
    /// How many samples in a row were zero, up and down (at most as many as
    /// make a history of zeros).
    still_up: usize,
    still_down: usize,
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
                if tap.abs() < FAINT { 0.0 } else { tap }
            })
            .collect();
        let sum: f32 = h.iter().sum();
        for t in &mut h {
            *t /= sum;
        }
        let span = Self::SPAN;
        // (Output `p` hears the input `ago` back through tap `p + ago n`.)
        let mut up = vec![[0.0; N]; span];
        for (ago, row) in up.iter_mut().enumerate() {
            for (p, c) in row.iter_mut().enumerate() {
                *c = h.get(p + ago * n).copied().unwrap_or(0.0) * n as f32;
            }
        }
        // (The last of a group is the newest: `n - 1 - p` before it is sample
        // `p`. Symmetric, the filter reads the same from either end.)
        let mut down = vec![[0.0; DELAY]; n];
        for (p, row) in down.iter_mut().enumerate() {
            for (ago, c) in row.iter_mut().enumerate() {
                let back = ago * n + (n - 1 - p);
                *c = h.get(taps - 1 - back).copied().unwrap_or(0.0);
            }
        }
        Resampler {
            up,
            down,
            edge: h.first().copied().unwrap_or(0.0),
            rising: [[NONE; N]; DELAY],
            falling: [NONE; DELAY],
            held: [0.0; N],
            still_up: span,
            still_down: taps,
        }
    }

    /// Takes the next low-rate sample and gives its N high-rate ones.
    pub fn up(&mut self, x: f32) -> [f32; N] {
        self.still_up = if x == 0.0 {
            (self.still_up + 1).min(Self::SPAN)
        } else {
            0
        };
        let none = [NONE; N];
        let mut after = self.rising.iter().chain(std::iter::once(&none));
        let mut rows = self.up.iter();
        let part = |sum: &[f32; N], row: &[f32; N]| {
            let mut out = *sum;
            for (o, c) in out.iter_mut().zip(row) {
                *o += c * x;
            }
            out
        };
        let out = match (after.next(), rows.next()) {
            (Some(sum), Some(row)) => part(sum, row),
            _ => [0.0; N],
        };
        let mut next = [[NONE; N]; DELAY];
        for ((n, sum), row) in next.iter_mut().zip(after).zip(rows) {
            *n = part(sum, row);
        }
        self.rising = next;
        out
    }

    /// Takes the next N high-rate samples, `ys`, and gives the low-rate one
    /// they come down to as the last of them goes through.
    pub fn gather(&mut self, ys: [f32; N]) -> f32 {
        self.heard(ys);
        self.fall(ys)
    }

    /// Counts how long nothing has come on the way down.
    fn heard(&mut self, ys: [f32; N]) {
        for y in ys {
            self.still_down = if y == 0.0 {
                (self.still_down + 1).min(Self::TAPS)
            } else {
                0
            };
        }
    }

    fn fall(&mut self, ys: [f32; N]) -> f32 {
        // (Each output adds a group's samples in the order they came.)
        let mut all = self.falling;
        for (y, row) in ys.iter().zip(&self.down) {
            for (sum, c) in all.iter_mut().zip(row) {
                *sum += c * y;
            }
        }
        let [out, rest @ ..] = &all;
        let mut next = [NONE + self.edge * ys.last().copied().unwrap_or(0.0); DELAY];
        for (n, sum) in next.iter_mut().zip(rest) {
            *n = *sum;
        }
        self.falling = next;
        *out
    }

    /// Takes a frame's N high-rate samples and gives the low-rate one they come
    /// down to as the first of them goes through.
    pub fn down(&mut self, ys: [f32; N]) -> f32 {
        self.heard(ys);
        // (The group that ends with this first: the last frame's others.)
        let mut group = self.held;
        let [first, others @ ..] = ys.as_slice() else {
            return 0.0;
        };
        if let Some(last) = group.last_mut() {
            *last = *first;
        }
        for (to, y) in self.held.iter_mut().zip(others) {
            *to = *y;
        }
        self.fall(group)
    }

    /// Back to nothing heard.
    pub fn clear(&mut self) {
        self.rising = [[NONE; N]; DELAY];
        self.falling = [NONE; DELAY];
        self.held = [0.0; N];
        (self.still_up, self.still_down) = (Self::SPAN, Self::TAPS);
    }

    /// Whether nothing is left to come out, up or down.
    pub fn silent(&self) -> bool {
        self.input_silent() && self.still_down >= Self::TAPS
    }

    /// Whether nothing is left to come out on the way up.
    pub fn input_silent(&self) -> bool {
        self.still_up >= Self::SPAN
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::noise::White;

    /// A tap is nothing or worth having, so what is kept of a sound, times it,
    /// is never next to nothing.
    #[test]
    fn a_tap_is_nothing_or_no_small_thing() {
        fn taps<const N: usize>() {
            let r = Resampler::<N>::new();
            let down = r.down.iter().flatten().chain([&r.edge]);
            for t in r.up.iter().flatten().chain(down.clone()) {
                let least = *t * crate::rest::SOUND as f32;
                assert!(*t == 0.0 || least.is_normal(), "{N}: {t:e}");
                assert!(*t == 0.0 || t.abs() > 1e-7, "{N}: {t:e}");
            }
            // (Every N-th from the middle: the 48 frames beside it.)
            assert_eq!(down.filter(|t| **t == 0.0).count(), DELAY, "{N}");
        }
        taps::<2>();
        taps::<4>();
        taps::<8>();
    }

    /// Every output is, to the bit, the sum over the history of its products,
    /// oldest first, up and down, whichever sample of a group it comes with.
    #[test]
    fn an_output_is_the_sum_over_the_history_to_the_bit() {
        fn holds<const N: usize>() {
            let (mut r, mut late) = (Resampler::<N>::new(), Resampler::<N>::new());
            let taps = Resampler::<N>::TAPS;
            let tap = |back: usize| match back.checked_sub(DELAY * N) {
                Some(0) => r.edge,
                _ => r.down[N - 1 - back % N][back / N],
            };
            let fir: Vec<f32> = (0..taps).rev().map(tap).collect();
            let up = r.up.clone();
            let mut noise = White::new(5);
            let (mut xs, mut ys) = (vec![0.0f32; 60], vec![0.0f32; 60 * N]);
            for t in 0..400 {
                // (Loud, faint and silent stretches.)
                let size = [1.0, 1e-5, 0.0, 300.0][t / 100];
                let x = size * noise.sample();
                xs.push(x);
                let out = r.up(x);
                for (p, o) in out.iter().enumerate() {
                    let sum: f32 = (0..Resampler::<N>::SPAN).rev()
                        .map(|ago| up[ago][p] * xs[xs.len() - 1 - ago])
                        .sum();
                    assert_eq!(o.to_bits(), sum.to_bits(), "{N} up, {t}");
                }
                let group: [f32; N] = std::array::from_fn(|_| size * noise.sample());
                let over = |end: usize, ys: &[f32]| -> f32 {
                    ys[end - taps..end].iter().zip(&fir).map(|(y, c)| c * y).sum()
                };
                ys.extend(group);
                let (first, last) = (r.down(group), late.gather(group));
                assert_eq!(last.to_bits(), over(ys.len(), &ys).to_bits(), "{N} last, {t}");
                let first_of = over(ys.len() - N + 1, &ys);
                assert_eq!(first.to_bits(), first_of.to_bits(), "{N} first, {t}");
                let none = |x: &[f32]| x.iter().all(|x| *x == 0.0);
                assert_eq!(late.silent(), none(&ys[ys.len() - taps..]), "{N}, {t}");
                assert_eq!(r.input_silent(), none(&xs[xs.len() - Resampler::<N>::SPAN..]));
                assert_eq!(r.silent(), r.input_silent() && late.silent());
            }
            r.clear();
            assert!(r.silent() && r.up(0.0).iter().chain([&r.down([0.0; N])]).all(|v| *v == 0.0));
        }
        holds::<1>();
        holds::<2>();
        holds::<4>();
    }
}
