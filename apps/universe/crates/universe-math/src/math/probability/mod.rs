//! Probability and statistics (the ensemble core's lenses).
//!
//! One file per lens; the branch's lenses in [`LENSES`] (each after the ones it is built from)
//! and the rules first true at its lenses in [`RULES`] (see `super::spine`).

use super::*;
use crate::sym::Rule;

mod coin;
pub(crate) mod ensemble;
pub use coin::*;
mod conditional;
pub use conditional::*;
mod expectation;
pub use expectation::*;
mod covariance;
pub use covariance::*;
mod entropy;
pub use entropy::*;
mod random_walk;
pub use random_walk::*;
mod large_numbers;
pub use large_numbers::*;
mod two_state;
pub use two_state::*;
mod chance_area;
pub use chance_area::*;
mod density;
pub use density::*;
mod binomial;
pub use binomial::*;
mod exponential;
pub use exponential::*;
mod poisson;
pub use poisson::*;
mod gaussian;
pub use gaussian::*;
mod sample_means;
pub use sample_means::*;
mod confidence;
pub use confidence::*;
mod regression;
pub use regression::*;
mod hypothesis_test;
pub use hypothesis_test::*;
mod mass_action;
pub use mass_action::*;

/// The branch's lenses.
pub static LENSES: &[Lens] = &[
    COIN,
    CONDITIONAL,
    EXPECTATION,
    COVARIANCE,
    ENTROPY,
    RANDOM_WALK,
    LARGE_NUMBERS,
    TWO_STATE,
    CHANCE_AREA,
    BINOMIAL,
    DENSITY,
    EXPONENTIAL,
    POISSON,
    GAUSSIAN,
    SAMPLE_MEANS,
    CONFIDENCE,
    REGRESSION,
    HYPOTHESIS_TEST,
    MASS_ACTION,
];

/// The rules first true at the branch's lenses (beyond those in `super::rules`).
pub(super) static RULES: &[Rule] = &[];

#[cfg(test)]
pub(crate) mod checked {
    /// The largest of a checked kind its constructor makes, of the largest number and the
    /// powers of ten below it.
    pub(crate) fn largest<T>(new: fn(f64) -> Option<T>) -> T {
        std::iter::once(f64::MAX)
            .chain(
                (0..=308)
                    .rev()
                    .filter_map(|e| format!("1e{e}").parse().ok()),
            )
            .find_map(new)
            .unwrap()
    }
}
