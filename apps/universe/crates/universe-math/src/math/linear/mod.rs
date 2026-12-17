//! Vectors and matrices, linear maps and eigenvalues.
//!
//! One file per lens; the branch's lenses in [`LENSES`] (each after the ones it is built from)
//! and the rules first true at its lenses in [`RULES`] (see `super::spine`).

use super::*;
use crate::sym::Rule;

pub(crate) mod plane;
#[cfg(test)]
mod tests;

mod vector;
pub use vector::*;
mod vector_sum;
pub use vector_sum::*;
mod dot_product;
pub use dot_product::*;
mod matrix;
pub use matrix::*;
mod cross_product;
pub use cross_product::*;
mod elimination;
pub use elimination::*;
mod lines_planes;
pub use lines_planes::*;
mod matrix_product;
pub use matrix_product::*;
mod linear_map;
pub use linear_map::*;
mod determinant;
pub use determinant::*;
mod basis;
pub use basis::*;
mod eigen;
pub use eigen::*;
mod inverse_matrix;
pub use inverse_matrix::*;
mod projection;
pub use projection::*;
mod complex_eigen;
pub use complex_eigen::*;
mod diagonalize;
pub use diagonalize::*;
mod least_squares;
pub use least_squares::*;
mod spectral;
pub use spectral::*;

/// The branch's lenses.
pub static LENSES: &[Lens] = &[
    VECTOR,
    VECTOR_SUM,
    DOT_PRODUCT,
    MATRIX,
    CROSS_PRODUCT,
    ELIMINATION,
    LINES_PLANES,
    MATRIX_PRODUCT,
    LINEAR_MAP,
    DETERMINANT,
    BASIS,
    EIGEN,
    INVERSE_MATRIX,
    PROJECTION,
    COMPLEX_EIGEN,
    DIAGONALIZE,
    LEAST_SQUARES,
    SPECTRAL,
];

/// The rules first true at the branch's lenses (beyond those in `super::rules`).
pub(super) static RULES: &[Rule] = &[];
