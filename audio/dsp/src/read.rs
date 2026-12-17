//! The one reader of recorded sound: a channel of frames read at any
//! position between them, by the one cubic ([`crate::ring::lagrange`]) or
//! by a windowed sinc whose cut-off falls with the speed it is read at.
//!
//! Both are exact on the frames themselves: read at a whole position (at
//! speed 1 for the sinc) they give that frame. Past either end of the frames
//! the channel is silence, so a read near an edge fades into it rather than
//! wrapping.

use crate::ring::lagrange;

/// Zero crossings of the sinc on each side of its centre: 32 taps at speed 1.
pub const WINGS: usize = 16;
/// Points of the sinc's table per zero crossing (read between them in a line).
const STEPS: usize = 512;
/// The Kaiser window's shape: some 90 dB down past the transition.
const BETA: f64 = 8.6;
/// The fastest speed whose cut-off the sinc follows: faster, it stays at
/// `1 / MOST_SPEED` of the rate (its taps would pass 256 a side's frame).
pub const MOST_SPEED: f64 = 8.0;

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

/// Frame `i` of `x`, silence outside it.
#[inline]
fn frame(x: &[f32], i: i64) -> f32 {
    usize::try_from(i)
        .ok()
        .and_then(|i| x.get(i))
        .copied()
        .unwrap_or(0.0)
}

/// Whether `pos` is so far outside `x` that every tap a reader takes there
/// is silence: decided before any frame index is formed, so no position,
/// however far, can overflow one.
fn beyond(x: &[f32], pos: f64) -> bool {
    let reach = WINGS as f64 * MOST_SPEED + 4.0;
    !(pos > -reach && pos < x.len() as f64 + reach)
}

/// `x` read at `pos` frames by the one cubic.
pub fn cubic(x: &[f32], pos: f64) -> f32 {
    if beyond(x, pos) {
        return 0.0;
    }
    let whole = pos.floor();
    let frac = (pos - whole) as f32;
    let i = whole as i64;
    let taps = match usize::try_from(i - 1).ok().and_then(|a| x.get(a..a + 4)) {
        Some(&[a, b, c, d]) => [a, b, c, d],
        _ => [-1, 0, 1, 2].map(|k| frame(x, i + k)),
    };
    if frac == 0.0 {
        return taps[1];
    }
    lagrange(taps, frac)
}

/// The windowed sinc, tabled once (made off the audio thread; reading it
/// allocates nothing).
#[derive(Clone, Debug)]
pub struct Sinc {
    /// The kernel at `k / STEPS` zero crossings from its centre, `k` from 0
    /// to `WINGS * STEPS` (then one zero past the end, for the line).
    table: Vec<f32>,
}

impl Default for Sinc {
    fn default() -> Sinc {
        Sinc::new()
    }
}

impl Sinc {
    pub fn new() -> Sinc {
        let n = WINGS * STEPS;
        let table = (0..=n + 1)
            .map(|k| {
                if k == 0 {
                    return 1.0;
                }
                // (Exact zeros on the crossings: a whole position reads its frame.)
                if k % STEPS == 0 || k > n {
                    return 0.0;
                }
                let x = k as f64 / STEPS as f64;
                let sinc = (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x);
                let edge = x / WINGS as f64;
                let w = bessel(BETA * (1.0 - edge * edge).max(0.0).sqrt()) / bessel(BETA);
                (sinc * w) as f32
            })
            .collect();
        Sinc { table }
    }

    /// The kernel `x` zero crossings from its centre.
    #[inline]
    fn kernel(&self, x: f64) -> f32 {
        let at = x.abs() * STEPS as f64;
        let k = at as usize;
        let t = (at - k as f64) as f32;
        match self.table.get(k..k + 2) {
            Some(&[a, b]) => a + (b - a) * t,
            _ => 0.0,
        }
    }

    /// `x` read at `pos` frames, its cut-off at half the rate over `speed`
    /// (frames read a frame heard; under 1 it is 1, over [`MOST_SPEED`]
    /// that): what reading faster would fold back is filtered out first.
    pub fn read(&self, x: &[f32], pos: f64, speed: f64) -> f32 {
        let [y] = self.read_all([x], pos, speed);
        y
    }

    /// Each of `xs` read at `pos` as [`Sinc::read`] reads one: the same
    /// taps, each tap's kernel worked out once for all of them (the
    /// channels of one recording, read where one head is).
    pub fn read_all<const N: usize>(&self, xs: [&[f32]; N], pos: f64, speed: f64) -> [f32; N] {
        let out = xs.map(|x| !beyond(x, pos));
        if !out.contains(&true) {
            return [0.0; N];
        }
        let s = if speed.is_finite() {
            speed.abs().clamp(1.0, MOST_SPEED)
        } else {
            1.0
        };
        let whole = pos.floor();
        let frac = pos - whole;
        let i = whole as i64;
        if frac == 0.0 && s == 1.0 {
            let mut y = [0.0; N];
            for ((y, x), out) in y.iter_mut().zip(xs).zip(out) {
                if out {
                    *y = frame(x, i);
                }
            }
            return y;
        }
        let wing = (WINGS as f64 * s).ceil() as i64;
        let first = i - wing + 1;
        let scale = 1.0 / s;
        let len = (2 * wing) as usize;
        // (Each channel's taps as one run where they are all there; else
        // frame by frame, silence off its ends.)
        let runs = xs.map(|x| usize::try_from(first).ok().and_then(|a| x.get(a..a + len)));
        let mut sums = [0.0f32; N];
        for j in 0..len {
            let k = first + j as i64;
            let w = self.kernel(((k - i) as f64 - frac) * scale);
            for (((sum, x), run), out) in sums.iter_mut().zip(xs).zip(&runs).zip(out) {
                if !out {
                    continue;
                }
                let v = match run {
                    Some(run) => run.get(j).copied().unwrap_or(0.0),
                    None => frame(x, k),
                };
                *sum += v * w;
            }
        }
        let mut y = [0.0; N];
        for ((y, sum), out) in y.iter_mut().zip(sums).zip(out) {
            if out {
                *y = sum * scale as f32;
            }
        }
        y
    }
}
