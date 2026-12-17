//! Limits, the derivative and the integral.
//!
//! One file per lens; the branch's lenses in [`LENSES`] (each after the ones it is built from)
//! and the rules first true at its lenses in [`RULES`] (see `super::spine`).

use super::*;
use crate::sym::{Rule, When};

#[cfg(test)]
mod tests;

pub(crate) mod limit;
pub use limit::*;
mod continuity;
pub use continuity::*;
mod derivative_rules;
pub use derivative_rules::*;
mod linearization;
pub use linearization::*;
mod number_e;
pub use number_e::*;
mod chain_rule;
pub use chain_rule::*;
mod extrema;
pub use extrema::*;
mod implicit;
pub use implicit::*;
mod mean_value;
pub use mean_value::*;
mod lhopital;
pub use lhopital::*;
mod trig_derivatives;
pub use trig_derivatives::*;
mod fundamental_theorem;
pub use fundamental_theorem::*;
mod improper;
pub use improper::*;
mod area_volume;
pub use area_volume::*;
mod antiderivatives;
pub use antiderivatives::*;
mod substitution;
pub use substitution::*;
mod by_parts;
pub use by_parts::*;
mod partial_fractions;
pub use partial_fractions::*;
mod newton_method;
pub use newton_method::*;
mod numerical_integration;
pub use numerical_integration::*;
mod small_step;
pub use small_step::*;
mod growth;
pub use growth::*;
mod logarithm;
pub use logarithm::*;
mod accumulation;
pub use accumulation::*;

/// The branch's lenses.
pub static LENSES: &[Lens] = &[
    LIMIT,
    CONTINUITY,
    SMALL_STEP,
    DERIVATIVE_RULES,
    LINEARIZATION,
    NUMBER_E,
    CHAIN_RULE,
    EXTREMA,
    IMPLICIT,
    MEAN_VALUE,
    LHOPITAL,
    TRIG_DERIVATIVES,
    NEWTON_METHOD,
    GROWTH,
    LOGARITHM,
    ACCUMULATION,
    NUMERICAL_INTEGRATION,
    FUNDAMENTAL_THEOREM,
    IMPROPER,
    AREA_VOLUME,
    ANTIDERIVATIVES,
    SUBSTITUTION,
    BY_PARTS,
    PARTIAL_FRACTIONS,
];

/// The rules first true at the branch's lenses (beyond those in `super::rules`).
pub(super) static RULES: &[Rule] = &[Rule::to(
    "d(u/v) = (du·v − u·dv)/v²",
    "derivative-rules",
    "(d ?x (* ?u (^ ?v -1)))",
    "(* (+ (* (d ?x ?u) ?v) (* -1 (* ?u (d ?x ?v)))) (^ ?v -2))",
)
.when(&[When::Symbol("x")])];
