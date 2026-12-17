//! Trigonometry, geometry and complex numbers.
//!
//! One file per lens; the branch's lenses in [`LENSES`] (each after the ones it is built from)
//! and the rules first true at its lenses in [`RULES`] (see `super::spine`).

use super::*;
use crate::algebra::{Form, Letter};
use crate::sym::Rule;
use crate::units::{One, Pure, Q, Unit};

mod pythagoras;
pub use pythagoras::*;
mod circle;
pub use circle::*;
mod radians;
pub use radians::*;
mod conics;
pub use conics::*;
mod spread;
pub use spread::*;
mod sine;
pub use sine::*;
mod cosine_tangent;
pub use cosine_tangent::*;
mod identities;
pub use identities::*;
mod inverse_trig;
pub use inverse_trig::*;
mod triangles;
pub use triangles::*;
mod polar;
pub use polar::*;
mod complex;
pub use complex::*;
mod complex_product;
pub use complex_product::*;
mod complex_polar;
pub use complex_polar::*;
mod roots_of_unity;
pub use roots_of_unity::*;
mod superposition;
pub use superposition::*;
#[cfg(test)]
mod tests;

/// The branch's lenses.
pub static LENSES: &[Lens] = &[
    PYTHAGORAS,
    CIRCLE,
    CONICS,
    RADIANS,
    SPREAD,
    SINE,
    COSINE_TANGENT,
    IDENTITIES,
    INVERSE_TRIG,
    TRIANGLES,
    POLAR,
    SUPERPOSITION,
    COMPLEX,
    COMPLEX_PRODUCT,
    COMPLEX_POLAR,
    ROOTS_OF_UNITY,
];

/// The rules first true at the branch's lenses (beyond those in `super::rules`).
pub(super) static RULES: &[Rule] = &[
    // Two equal turns, from the sum of two turns.
    Rule::eq(
        "sin 2a = 2·sin a·cos a",
        "identities",
        "(sin (* 2 ?a))",
        "(* 2 (* (sin ?a) (cos ?a)))",
    ),
    Rule::eq(
        "cos 2a = cos²a − sin²a",
        "identities",
        "(cos (* 2 ?a))",
        "(+ (^ (cos ?a) 2) (* -1 (^ (sin ?a) 2)))",
    ),
];

/// Node `i` of `f` read in the unit `U` (a number of degrees a turn), its name unchanged.
pub(crate) fn unit_in<U: Unit<D = One>>(f: &mut Form, i: usize) -> usize {
    if let Some(n) = f.nodes.get_mut(i) {
        n.unit = U::MEASURE;
    }
    i
}

/// The points (x, y) the nodes `x` and `y` have passed through so far, from the run's
/// history, each once in a row, the last where they are now.
pub(crate) fn path_of(
    run: &crate::algebra::Run,
    x: Letter<Pure>,
    y: Letter<Pure>,
) -> Vec<[f64; 2]> {
    let mut pts: Vec<[f64; 2]> = (run.paired_history(x, y).into_iter())
        .chain([[run.q(x).value(), run.q(y).value()]])
        .collect();
    pts.dedup();
    pts
}

/// A picture's own coordinates (y up) put into a box of the stage at one scale, centred.
#[derive(Clone, Copy)]
pub(crate) struct Frame {
    /// The picture's point at the box's centre.
    mid: [f64; 2],
    /// Stage units a unit of the picture.
    k: f64,
    /// The box's centre on the stage.
    at: [f32; 2],
}

impl Frame {
    /// The frame that fits every point of `pts` into `bx` (its corners on the stage).
    pub(crate) fn fit(pts: &[[f64; 2]], bx: ([f32; 2], [f32; 2])) -> Self {
        let fin = pts.iter().filter(|p| p[0].is_finite() && p[1].is_finite());
        let (lo, hi) = fin.fold(
            ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
            |(lo, hi), p| {
                (
                    [lo[0].min(p[0]), lo[1].min(p[1])],
                    [hi[0].max(p[0]), hi[1].max(p[1])],
                )
            },
        );
        let (min, max) = bx;
        let (w, h) = (f64::from(max[0] - min[0]), f64::from(max[1] - min[1]));
        let (sw, sh) = (hi[0] - lo[0], hi[1] - lo[1]);
        let k = (w / sw).min(h / sh);
        let k = if k.is_finite() && k > 0. { k } else { 1. };
        let mid = if lo[0].is_finite() && hi[0].is_finite() {
            [(lo[0] + hi[0]) / 2., (lo[1] + hi[1]) / 2.]
        } else {
            [0., 0.]
        };
        Self {
            mid,
            k,
            at: [(min[0] + max[0]) / 2., (min[1] + max[1]) / 2.],
        }
    }
    /// Point `p` of the picture on the stage.
    pub(crate) fn at(&self, p: [f64; 2]) -> [f32; 2] {
        [
            self.at[0] + ((p[0] - self.mid[0]) * self.k) as f32,
            self.at[1] - ((p[1] - self.mid[1]) * self.k) as f32,
        ]
    }
    /// The plane's two axes, `reach` either way of the origin along each, `half` thick.
    pub(crate) fn axes(
        &self,
        stage: &mut crate::Stage,
        [rx, ry]: [f64; 2],
        half: f32,
        color: crate::Rgb,
        alpha: f32,
    ) {
        for (a, b) in [([-rx, 0.], [rx, 0.]), ([0., -ry], [0., ry])] {
            stage.line(self.at(a), self.at(b), half, color, alpha, 0.);
        }
    }
    /// The arc of radius `r` about the origin from angle `from` through `by`, on the stage.
    pub(crate) fn arc(&self, r: f64, from: f64, by: f64) -> Vec<[f32; 2]> {
        (0..=40)
            .map(|i| {
                let a = from + by * f64::from(i) / 40.;
                self.at([r * a.cos(), r * a.sin()])
            })
            .collect()
    }
    /// A length of the picture on the stage.
    pub(crate) fn len(&self, l: f64) -> f32 {
        (l * self.k) as f32
    }
}
