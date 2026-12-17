//! Vector calculus: gradient, divergence and curl.
//!
//! One file per lens; the branch's lenses in [`LENSES`] (each after the ones it is built from)
//! and the rules first true at its lenses in [`RULES`] (see `super::spine`).

use super::*;
use crate::sym::Rule;

mod plane;
#[cfg(test)]
pub(crate) use plane::every_part_moves_a_row;
pub(crate) use plane::{joined_as_one, marked_as_one};

mod partial_derivative;
pub use partial_derivative::*;
mod divergence;
pub use divergence::*;
mod gradient;
pub use gradient::*;
mod curl;
pub use curl::*;
mod multiple_integral;
pub use multiple_integral::*;
mod laplacian;
pub use laplacian::*;
mod line_integral;
pub use line_integral::*;
mod flux;
pub use flux::*;
mod divergence_theorem;
pub use divergence_theorem::*;
mod stokes;
pub use stokes::*;
mod potential;
pub use potential::*;
mod change_coordinates;
pub use change_coordinates::*;

/// The branch's lenses.
pub static LENSES: &[Lens] = &[
    PARTIAL_DERIVATIVE,
    DIVERGENCE,
    MULTIPLE_INTEGRAL,
    GRADIENT,
    CURL,
    LAPLACIAN,
    LINE_INTEGRAL,
    FLUX,
    DIVERGENCE_THEOREM,
    STOKES,
    POTENTIAL,
    CHANGE_COORDINATES,
];

/// The rules first true at the branch's lenses (beyond those in `super::rules`).
pub(super) static RULES: &[Rule] = &[];
