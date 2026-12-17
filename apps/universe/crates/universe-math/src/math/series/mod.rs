//! Series: limits of sequences, power and Taylor series.
//!
//! One file per lens; the branch's lenses in [`LENSES`] (each after the ones it is built from)
//! and the rules first true at its lenses in [`RULES`] (see `super::spine`).

use super::*;
use crate::algebra::Run;
use crate::sym::Rule;

mod sequence_limit;
pub use sequence_limit::*;
mod geometric_series;
pub use geometric_series::*;
mod convergence;
pub use convergence::*;
mod power_series;
pub use power_series::*;
mod taylor;
pub use taylor::*;
mod remainder;
pub use remainder::*;
mod binomial_series;
pub use binomial_series::*;
mod euler_formula;
pub use euler_formula::*;
#[cfg(test)]
mod tests;

/// The branch's lenses.
pub static LENSES: &[Lens] = &[
    SEQUENCE_LIMIT,
    GEOMETRIC_SERIES,
    CONVERGENCE,
    POWER_SERIES,
    TAYLOR,
    REMAINDER,
    BINOMIAL_SERIES,
    EULER_FORMULA,
];

/// The rules first true at the branch's lenses (beyond those in `super::rules`).
pub(super) static RULES: &[Rule] = &[];

/// The most steps (terms) a lens of the branch takes.
pub(crate) const STEPS: usize = 40;
/// Steps a second.
const PACE: f64 = 4.;

/// The step count `n` from the time, up to `most`; then it holds still (the lens's push
/// starts it again).
pub(crate) fn march(run: &mut Run, most: usize) {
    let n = (run.t() * PACE).floor().clamp(0., most as f64);
    if (run.get("n") - n).abs() > 0.5 {
        run.set_const("n", n);
    }
}

/// Node `name`'s value after each step so far, from the run's history: (n, value).
pub(crate) fn by_n(run: &Run, name: &str) -> Vec<[f64; 2]> {
    let (Some(vi), Some(ni)) = (run.form.named(name), run.form.named("n")) else {
        return Vec::new();
    };
    let mut out: Vec<[f64; 2]> = Vec::new();
    for (n, v) in run.history(ni).iter().zip(run.history(vi)) {
        match out.last_mut() {
            Some(last) if last[0] == n[1] => last[1] = v[1],
            _ => out.push([n[1], v[1]]),
        }
    }
    out
}

/// A power series about 0 that settles for |x| < 1, on the graph paper `fr`: the band where
/// it settles, the axes, `law` faint where it is defined, the form's sums S(n)(x) over it, and
/// the sum at `x0`.
pub(crate) fn settling_draw(
    run: &Run,
    stage: &mut crate::Stage,
    fr: &crate::kit::Frame,
    x0: f64,
    law: impl Fn(f64) -> f64,
) {
    use crate::{Anchor, ink};
    fr.width_band(stage, -1., 1., ink::GREEN, 0.07);
    for x in [-1., 1.] {
        let edge = (fr.at([x, fr.y.0]), fr.at([x, fr.y.1]));
        stage.line(edge.0, edge.1, 0.0015, ink::GREEN, 0.6, 0.);
        let p = fr.at([x, 0.]);
        stage.tag(
            [p[0], p[1] + 0.04],
            crate::short(x),
            ink::GREEN,
            Anchor::Middle,
        );
    }
    crate::math::number::crossed(stage, fr, 0.0015, ink::MUTED, 0.9);
    fr.curve(
        stage,
        &crate::curve(-1., fr.x.1, 240, law),
        0.002,
        ink::INK,
        0.4,
    );
    let sum = |x| crate::math::number::at_x(run, "S(n)(x)", x);
    fr.curve(
        stage,
        &crate::curve(fr.x.0, fr.x.1, 300, sum),
        0.0035,
        ink::GOLD,
        0.95,
    );
    let s = sum(x0);
    if s.is_finite() {
        let p = fr.at([x0, s.clamp(fr.y.0, fr.y.1)]);
        stage.line(fr.at([x0, 0.]), p, 0.0015, ink::INK, 0.5, 0.);
        stage.disc(p, 0.011, ink::INK, 1., 0.7);
    }
}
