//! The numbers of mathematics' kernels that atoms' lenses read (a sample's decays and a
//! counter's clicks, each held by mathematics as a bare number in the sample's own unit of
//! time) given their units once, here.

use crate::math::{Counts, Decays};
use crate::units::*;

/// How long the sample has run, in its unit of time `T`.
pub fn run_time<T: Unit<D = Time>>(d: &Decays) -> Q<T> {
    Q::new(d.time())
}

/// When half the sample had gone, in its unit of time `T`.
pub fn half_gone<T: Unit<D = Time>>(d: &Decays) -> Option<Q<T>> {
    d.halved().map(Q::new)
}

/// The decay constant λ, the share that decays a unit of the sample's time, in `R` (one over
/// that unit).
pub fn decay_constant<R: Unit<D = Frequency>>(d: &Decays) -> Q<R> {
    Q::new(d.rate.per())
}

/// The half-life ln 2 / λ, in the sample's unit of time `T`.
pub fn half_life<T: Unit<D = Time>>(d: &Decays) -> Q<T> {
    Q::new(std::f64::consts::LN_2 / d.rate.per().max(1e-12))
}

/// The clicks a unit of time the counter heard over its last window, in `R`.
pub fn heard<R: Unit<D = Frequency>>(c: &Counts) -> Q<R> {
    Q::new(c.recent_rate().per())
}

/// The count left against time, as the sample kept it, its time in `T`.
pub fn trace<T: Unit<D = Time>>(d: &Decays) -> Vec<(Q<T>, Q<Pure>)> {
    d.trace()
        .iter()
        .map(|p| (Q::new(p[0]), Q::new(p[1])))
        .collect()
}

/// The counter's window, in the sample's unit of time `T`.
pub fn window<T: Unit<D = Time>>(c: &Counts) -> Q<T> {
    Q::new(c.window().s())
}

/// A uniform number in [0, 1) from a counter (splitmix64).
pub fn uniform(k: u64) -> f64 {
    let mut z = k.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}
