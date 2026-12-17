//! Functions: input to output, graphs, lines, the exponential and the logarithm.
//!
//! One file per lens; the branch's lenses in [`LENSES`] (each after the ones it is built from)
//! and the rules first true at its lenses in [`RULES`] (see `super::spine`).

use super::*;
use crate::sym::Rule;

mod function;
pub use function::*;
mod graph;
pub use graph::*;
mod inverse_function;
pub use inverse_function::*;
mod line;
pub use line::*;
mod polynomial_function;
pub use polynomial_function::*;
mod transformations;
pub use transformations::*;
mod exponential_function;
pub use exponential_function::*;
mod rational_function;
pub use rational_function::*;
mod log_function;
pub use log_function::*;
mod log_scale;
pub use log_scale::*;
#[cfg(test)]
mod tests;

/// The branch's lenses.
pub static LENSES: &[Lens] = &[
    FUNCTION,
    GRAPH,
    INVERSE_FUNCTION,
    LINE,
    POLYNOMIAL_FUNCTION,
    TRANSFORMATIONS,
    EXPONENTIAL_FUNCTION,
    RATIONAL_FUNCTION,
    LOG_FUNCTION,
    LOG_SCALE,
];

/// The rules first true at the branch's lenses (beyond those in `super::rules`).
pub static RULES: &[Rule] = &[];

/// The graph paper `fr`'s two axes, the x axis ticked at every whole number from −`n` to `n`.
pub(crate) fn ticked_axes(stage: &mut crate::Stage, fr: &crate::kit::Frame, n: i32) {
    use crate::ink::MUTED;
    crate::math::number::crossed(stage, fr, 0.0025, MUTED, 0.9);
    for v in -n..=n {
        let p = fr.at([f64::from(v), 0.]);
        let (lo, hi) = ([p[0], p[1] - 0.01], [p[0], p[1] + 0.01]);
        stage.line(lo, hi, 0.002, MUTED, 0.9, 0.);
    }
}
