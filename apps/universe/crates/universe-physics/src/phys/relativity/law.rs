//! The laws of special relativity as typed functions of quantities, each computed apart from
//! the forms that are measured against them.

use crate::phys::constants::LIGHT;
use crate::units::*;

/// A speed as a share of light's, β = v/c.
pub fn beta(v: Q<MetrePerSecond>) -> f64 {
    v.value() / LIGHT.value()
}

/// The Lorentz factor γ = 1/√(1 − v²/c²).
pub fn gamma(v: Q<MetrePerSecond>) -> Q<Pure> {
    let b = beta(v);
    Q::new(1. / (1. - b * b).max(1e-12).sqrt())
}

/// A moving clock's time while `t` passes at rest: Δτ = Δt/γ.
pub fn dilated<T: Unit<D = Time>>(t: Q<T>, v: Q<MetrePerSecond>) -> Q<T> {
    t / gamma(v).value()
}

/// A rod of rest length `l` measured moving at `v`: L = L₀/γ.
pub fn contracted<L: Unit<D = Length>>(l: Q<L>, v: Q<MetrePerSecond>) -> Q<L> {
    l / gamma(v).value()
}

/// Speeds added: u = (v + u′)/(1 + v u′/c²).
pub fn added(v: Q<MetrePerSecond>, u: Q<MetrePerSecond>) -> Q<MetrePerSecond> {
    Q::new((v.value() + u.value()) / (1. + beta(v) * beta(u)))
}

/// A speed as a quantity, the share of light's it is.
pub fn share_of_light(v: Q<MetrePerSecond>) -> Q<Pure> {
    (v / LIGHT).to()
}
