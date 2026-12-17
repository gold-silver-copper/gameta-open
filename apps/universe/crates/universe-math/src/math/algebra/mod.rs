//! Algebra: letters for numbers, equations, polynomials, sequences and sums.
//!
//! One file per lens; the branch's lenses in [`LENSES`] (each after the ones it is built from)
//! and the rules first true at its lenses in [`RULES`] (see `super::spine`).

use super::*;
use crate::sym::Rule;

mod expressions;
pub use expressions::*;
mod linear;
pub use linear::*;
mod arithmetic_sequence;
pub use arithmetic_sequence::*;
mod inequalities;
pub use inequalities::*;
mod linear_system;
pub use linear_system::*;
mod polynomials;
pub use polynomials::*;
mod factoring;
pub use factoring::*;
mod rational_expressions;
pub use rational_expressions::*;
mod sums;
pub use sums::*;
mod exponent_laws;
pub use exponent_laws::*;
mod choosing;
pub use choosing::*;
mod binomial_theorem;
pub use binomial_theorem::*;
mod quadratic;
pub use quadratic::*;
mod geometric;
pub use geometric::*;

/// The branch's lenses.
pub static LENSES: &[Lens] = &[
    EXPRESSIONS,
    LINEAR,
    ARITHMETIC_SEQUENCE,
    INEQUALITIES,
    LINEAR_SYSTEM,
    POLYNOMIALS,
    FACTORING,
    RATIONAL_EXPRESSIONS,
    QUADRATIC,
    GEOMETRIC,
    SUMS,
    EXPONENT_LAWS,
    CHOOSING,
    BINOMIAL_THEOREM,
];

/// The rules first true at the branch's lenses (beyond those in `super::rules`).
pub(super) static RULES: &[Rule] = &[
    Rule::to(
        "(a + b)² = a² + 2ab + b²",
        "polynomials",
        "(^ (+ ?a ?b) 2)",
        "(+ (^ ?a 2) (+ (* 2 (* ?a ?b)) (^ ?b 2)))",
    ),
    Rule::to(
        "a² − b² = (a + b)(a − b)",
        "factoring",
        "(+ (^ ?a 2) (* -1 (^ ?b 2)))",
        "(* (+ ?a ?b) (+ ?a (* -1 ?b)))",
    ),
    Rule::to(
        "a⁻ⁿ = 1/aⁿ",
        "exponent-laws",
        "(^ ?a (* -1 ?n))",
        "(^ (^ ?a ?n) -1)",
    )
    .when(&[crate::sym::When::Whole("n")]),
];

#[cfg(test)]
mod tests;
