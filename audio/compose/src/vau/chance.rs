//! Numbers that wander: the mathematics a song varies by. All of it is
//! drawn from a seed, so the same song wanders the same way.

use crate::pattern::time::Q;

/// 0..1 from a seed and a place.
pub fn dice(seed: u64, at: u64) -> f64 {
    (seed::mix(seed, at) >> 11) as f64 / (1u64 << 53) as f64
}

/// The fractional part of `k` steps of the golden ratio: each new one falls
/// in the widest gap the ones before it left.
pub fn golden(k: f64) -> f64 {
    (k * 0.618_033_988_749_894_9).rem_euclid(1.0)
}

/// A slow noise, -1..1, smooth in `x`.
pub fn drift(seed: u64, x: f64) -> f64 {
    let (whole, part) = (x.floor(), x - x.floor());
    let at = |k: f64| 2.0 * dice(seed, seed::mix(0xD21F, k as i64 as u64)) - 1.0;
    let ease = part * part * (3.0 - 2.0 * part);
    at(whole) + (at(whole + 1.0) - at(whole)) * ease
}

/// The `k`th place of a logistic orbit: near `r` = 3.5 it goes round a few
/// places, near 4 it never comes back.
pub fn orbit(seed: u64, r: f64, k: u32) -> f64 {
    let mut x = 0.1 + 0.8 * dice(seed, 0x0B17);
    for _ in 0..k.min(4096) + 16 {
        x = (r.clamp(0.0, 4.0) * x * (1.0 - x)).clamp(1e-6, 1.0 - 1e-6);
    }
    x
}

/// `k` strokes spread over `n` steps as evenly as they go, turned by `turn`.
pub fn euclid(k: i64, n: i64, turn: i64) -> String {
    let n = n.clamp(1, 64);
    let k = k.clamp(0, n);
    (0..n)
        .map(|i| if (k * (i + turn)).rem_euclid(n) < k { 'x' } else { '-' })
        .collect()
}

/// To a hundredth, so that a page can be read.
pub fn fine(x: f64) -> Q {
    let n = Q::bars((x * 100.0).round() as i64);
    n.over(Q::bars(100)).unwrap_or(Q::ZERO)
}

/// How a number is spelt: whole, a short decimal, or a fraction.
pub fn spelt(q: Q) -> String {
    if q.den() == 1 {
        return q.num().to_string();
    }
    if 100 % q.den() == 0 && q.den() > 4 {
        let s = format!("{:.2}", q.to_f64());
        return s.trim_end_matches('0').to_owned();
    }
    format!("{}/{}", q.num(), q.den())
}
