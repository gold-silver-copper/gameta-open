//! The branch of statistics and research methods: one file per lens, the branch's lenses in
//! [`LENSES`] (each after the ones it is built from) and the rules first true at its lenses in
//! [`RULES`] (see `super::spine`).

use crate::Lens;
use crate::sym::Rule;

mod descriptive_statistics;
pub use descriptive_statistics::*;
mod diagnostic_tests;
pub use diagnostic_tests::*;
mod standard_error;
pub use standard_error::*;
mod odds_risk;
pub use odds_risk::*;
mod selection_bias;
pub use selection_bias::*;
mod p_value;
pub use p_value::*;
mod t_test;
pub use t_test::*;
mod chi_square;
pub use chi_square::*;
mod errors_power;
pub use errors_power::*;
mod markov_chain;
pub use markov_chain::*;
mod stationary;
pub use stationary::*;
mod regression_line;
pub use regression_line::*;
mod confounding;
pub use confounding::*;

/// The branch's lenses.
pub static LENSES: &[Lens] = &[
    DIAGNOSTIC_TESTS,
    DESCRIPTIVE_STATISTICS,
    ODDS_RISK,
    STANDARD_ERROR,
    SELECTION_BIAS,
    P_VALUE,
    T_TEST,
    CHI_SQUARE,
    ERRORS_POWER,
    MARKOV_CHAIN,
    STATIONARY,
    REGRESSION_LINE,
    CONFOUNDING,
];

/// The rules first true at the branch's lenses (beyond those in `super::rules`).
pub(super) static RULES: &[Rule] = &[];
