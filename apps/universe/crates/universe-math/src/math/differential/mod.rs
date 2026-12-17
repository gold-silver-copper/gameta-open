//! Differential equations.
//!
//! One file per lens; the branch's lenses in [`LENSES`] (each after the ones it is built from)
//! and the rules first true at its lenses in [`RULES`] (see `super::spine`).

use super::*;
use crate::sym::Rule;

mod forced;
#[cfg(test)]
pub(crate) mod tests;

mod slope_field;
pub use slope_field::*;
mod euler_method;
pub use euler_method::*;
mod separable;
pub use separable::*;
mod first_order_linear;
pub use first_order_linear::*;
mod runge_kutta;
pub use runge_kutta::*;
mod characteristic;
pub use characteristic::*;
mod damped_driven;
pub use damped_driven::*;
mod linear_systems;
pub use linear_systems::*;
mod phase_plane;
pub use phase_plane::*;
mod logistic;
pub use logistic::*;
mod oscillator;
pub use oscillator::*;

/// The branch's lenses.
pub static LENSES: &[Lens] = &[
    SLOPE_FIELD,
    EULER_METHOD,
    SEPARABLE,
    FIRST_ORDER_LINEAR,
    RUNGE_KUTTA,
    LOGISTIC,
    OSCILLATOR,
    CHARACTERISTIC,
    DAMPED_DRIVEN,
    LINEAR_SYSTEMS,
    PHASE_PLANE,
];

/// The rules first true at the branch's lenses (beyond those in `super::rules`).
pub(super) static RULES: &[Rule] = &[];
