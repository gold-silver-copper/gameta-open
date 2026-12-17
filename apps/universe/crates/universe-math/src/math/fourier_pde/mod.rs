//! Fourier series and transforms, partial differential equations.
//!
//! One file per lens; the branch's lenses in [`LENSES`] (each after the ones it is built from)
//! and the rules first true at its lenses in [`RULES`] (see `super::spine`).

use super::*;
use crate::sym::Rule;

mod fourier;
pub use fourier::*;
mod wave_equation;
pub use wave_equation::*;
mod heat_equation;
pub use heat_equation::*;
mod diffusion;
pub use diffusion::*;
mod separation;
pub use separation::*;
mod legendre;
pub use legendre::*;
mod laguerre;
pub use laguerre::*;
mod spherical_harmonics;
pub use spherical_harmonics::*;
mod orthogonal_functions;
pub use orthogonal_functions::*;
mod fourier_transform;
pub use fourier_transform::*;
mod laplace_equation;
pub use laplace_equation::*;
mod discrete_fourier;
pub use discrete_fourier::*;

/// A row of `value` against `law`, scored only where one of them is of a size the judge can
/// see (1e-9 or more): a law of 0 met by float noise, a wave at its crossing, is shown as a
/// reading (judged as a share of the larger, two zeros always agree).
pub(crate) fn against_where_seen(name: &'static str, value: f64, law: f64) -> crate::Observable {
    let row = crate::Row::new(name, pure(value));
    if law.abs().max(value.abs()) < 1e-9 {
        row.row()
    } else {
        row.against(pure(law)).row()
    }
}

/// Where `f` changes sign on `a`..`b`, sampled at `n` + 1 evenly spaced points: each change
/// from the last value that was not 0 (a sample exactly on a zero counts once), placed on the
/// straight line between the two samples.
pub(crate) fn sign_changes(f: impl Fn(f64) -> f64, a: f64, b: f64, n: u32) -> Vec<f64> {
    let mut last: Option<(f64, f64)> = None;
    (0..=n)
        .filter_map(|i| {
            let x = a + (b - a) * f64::from(i) / f64::from(n);
            let v = f(x);
            if v == 0. {
                return None;
            }
            let crossed = last.filter(|&(_, u)| u * v < 0.);
            last = Some((x, v));
            crossed.map(|(xa, u)| xa - u * (x - xa) / (v - u))
        })
        .collect()
}

/// The branch's lenses.
pub static LENSES: &[Lens] = &[
    FOURIER,
    ORTHOGONAL_FUNCTIONS,
    WAVE_EQUATION,
    HEAT_EQUATION,
    DIFFUSION_EQUATION,
    SEPARATION,
    LEGENDRE,
    LAGUERRE,
    SPHERICAL_HARMONICS,
    FOURIER_TRANSFORM,
    LAPLACE_EQUATION,
    DISCRETE_FOURIER,
];

/// The rules first true at the branch's lenses (beyond those in `super::rules`).
pub(super) static RULES: &[Rule] = &[];
