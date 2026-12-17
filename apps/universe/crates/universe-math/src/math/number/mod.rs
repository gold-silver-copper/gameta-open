//! The first rung of the mathematics spine: number and arithmetic. Each lens is a form built
//! only from the lens beneath it, which it holds and runs beside itself: counting is one
//! more, again and again; addition is counting on; multiplication is adding the same number
//! again; a power is multiplying by the same number again; going below zero is a step back;
//! a fraction is equal parts taken. The linear equation and the quadratic, which stand on
//! them, are in `algebra` and share this rung's helpers.

mod addition;
mod common_divisor;
mod counting;
mod decimals;
mod division;
mod fractions;
mod multiplication;
mod negatives;
mod order;
mod power;
mod primes;
mod ratio;
mod real_numbers;
mod roots;
#[cfg(test)]
mod tests;

pub use addition::*;
pub use common_divisor::*;
pub use counting::*;
pub use decimals::*;
pub use division::*;
pub use fractions::*;
pub use multiplication::*;
pub use negatives::*;
pub use order::*;
pub use power::*;
pub use primes::*;
pub use ratio::*;
pub use real_numbers::*;
pub use roots::*;

use crate::algebra::{Algebra, Run};
use crate::{Lens, Model, Observable};

/// The rung's lenses, each after the ones it is built from.
pub static LENSES: &[Lens] = &[
    COUNTING,
    ADDITION,
    MULTIPLICATION,
    POWER,
    NEGATIVES,
    FRACTIONS,
    DIVISION,
    PRIMES,
    COMMON_DIVISOR,
    ORDER,
    DECIMALS,
    RATIO,
    REAL_NUMBERS,
    ROOTS,
];

/// The rules first true at the branch's lenses (beyond those in `super::rules`).
pub(super) static RULES: &[crate::sym::Rule] = &[
    // Taking away is adding the negative: the core reads a − b as a + (−1)·b.
    crate::sym::Rule::to(
        "a − b = a + (−b)",
        "negatives",
        "(- ?a ?b)",
        "(+ ?a (* -1 ?b))",
    ),
    crate::sym::Rule::to("−(−a) = a", "negatives", "(- (- ?a))", "?a"),
    // Equal parts of equal parts, and two kinds of parts brought to one.
    crate::sym::Rule::to(
        "a/b·c/d = ac/bd",
        "fractions",
        "(* (/ ?a ?b) (/ ?c ?d))",
        "(/ (* ?a ?c) (* ?b ?d))",
    ),
    crate::sym::Rule::to(
        "a/b + c/d = (ad + bc)/bd",
        "fractions",
        "(+ (/ ?a ?b) (/ ?c ?d))",
        "(/ (+ (* ?a ?d) (* ?b ?c)) (* ?b ?d))",
    )
    .when(&[
        crate::sym::When::NotZero("b"),
        crate::sym::When::NotZero("d"),
    ]),
    crate::sym::Rule::to(
        "|a·b| = |a|·|b|",
        "order",
        "(abs (* ?a ?b))",
        "(* (abs ?a) (abs ?b))",
    ),
];

/// Steps a second.
pub(crate) const PACE: f64 = 2.;

/// The steps taken so far, from the time, up to `most`; then it holds still (the lens's
/// push starts it again).
pub(crate) fn clock(run: &mut Run, most: f64) {
    clock_by(run, "n", most);
}

/// `o`, a row of what the steps named `name` make, waiting until all `most` of them are taken:
/// a count, sum or power still being made is not yet measured (its law shown, not judged).
pub(crate) fn once_made(o: Observable, run: &Run, name: &str, most: f64) -> Observable {
    if run.get(name) < most.max(0.).round() {
        o.waiting()
    } else {
        o
    }
}

/// [`clock`] of the steps named `name`.
pub(crate) fn clock_by(run: &mut Run, name: &str, most: f64) {
    let n = (run.t() * PACE).floor().clamp(0., most.max(0.));
    if (run.get(name) - n).abs() > 0.5 {
        run.set_const(name, n);
    }
}

/// A rung lens's model.
pub(crate) fn formed(
    spec: &'static crate::algebra::Spec,
    params: &[crate::Param],
) -> Box<dyn Model> {
    Box::new(Algebra::new(spec, params))
}

/// The form's values with the parameters `params` in place of the run's, the rest as it runs.
pub(crate) fn values_at(run: &Run, params: &[f64]) -> Vec<f64> {
    run.form.eval(&crate::algebra::At {
        params,
        ..run.at_here(&[], [0.; 3])
    })
}

/// [`values_at`] the run's parameters with parameter `i` alone set to `x`.
pub(crate) fn values_with(run: &Run, i: usize, x: f64) -> Vec<f64> {
    let mut params = run.params.clone();
    if let Some(v) = params.get_mut(i) {
        *v = x;
    }
    values_at(run, &params)
}

/// Node `name`'s value among `v`, the form's values (not a number when it names none).
pub(crate) fn value_of(run: &Run, v: &[f64], name: &str) -> f64 {
    run.form
        .named(name)
        .and_then(|i| v.get(i).copied())
        .unwrap_or(f64::NAN)
}

/// Node `name`'s value where the form's x is `x` (not a number when it names none).
pub(crate) fn at_x(run: &Run, name: &str, x: f64) -> f64 {
    run.form
        .named(name)
        .map_or(f64::NAN, |i| run.value_at(i, [x, 0., 0.]))
}

/// Point `p` on the graph paper `fr`, a point outside its window held just over the box's
/// edge (a marker never leaves the picture).
pub(crate) fn held_on(fr: &crate::kit::Frame, p: [f64; 2]) -> [f32; 2] {
    let hold = |v: f64, (a, b): (f64, f64)| a + (b - a) * ((v - a) / (b - a)).clamp(-0.02, 1.02);
    fr.at([hold(p[0], fr.x), hold(p[1], fr.y)])
}

/// The graph paper `fr`'s box, faint, and its two axes through the origin.
pub(crate) fn paper(stage: &mut crate::Stage, fr: &crate::kit::Frame) {
    stage.rect(fr.min, fr.max, 0.003, crate::ink::WALL, 0.25, 0.);
    crossed(stage, fr, 0.0015, crate::ink::DIM, 1.);
}

/// The graph paper `fr`'s two axes through the origin, strokes `half` thick.
pub(crate) fn crossed(
    stage: &mut crate::Stage,
    fr: &crate::kit::Frame,
    half: f32,
    color: crate::Rgb,
    alpha: f32,
) {
    for (a, b) in [([fr.x.0, 0.], [fr.x.1, 0.]), ([0., fr.y.0], [0., fr.y.1])] {
        stage.line(fr.at(a), fr.at(b), half, color, alpha, 0.);
    }
}

/// The root's value after each step taken so far, from the run's history: (step, value).
pub(crate) fn steps(run: &Run) -> Vec<[f64; 2]> {
    steps_by(run, "n")
}

/// [`steps`] of the steps named `name`.
pub(crate) fn steps_by(run: &Run, name: &str) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    for [t, v] in run.history(run.form.root) {
        let k = (t * PACE).floor().min(run.get(name));
        match out.last_mut() {
            Some(last) if last[0] == k => last[1] = v,
            _ => out.push([k, v]),
        }
    }
    out
}

/// A number worked out apart from the form (by hand, to check it), given its unit here, once,
/// where it enters a row.
pub(crate) fn given<U: crate::units::Unit>(v: f64) -> crate::units::Q<U> {
    crate::units::Q::new(v)
}

/// A whole count from a value of the form, never negative, at most `most`.
pub(crate) fn whole(v: f64, most: usize) -> usize {
    if v.is_finite() {
        (v.round().max(0.) as usize).min(most)
    } else {
        0
    }
}

/// [`clipped`], each piece's points put on the stage by `at`.
pub(crate) fn clipped_on(
    pts: &[[f64; 2]],
    lo: f64,
    hi: f64,
    at: impl Fn([f64; 2]) -> [f32; 2],
) -> Vec<Vec<[f32; 2]>> {
    crate::kit::clipped(pts, lo, hi)
        .iter()
        .map(|piece| piece.iter().map(|&p| at(p)).collect())
        .collect()
}

/// A line of text with a faint rule under it: the rule is part of the picture, so the board
/// keeps the text inside the object it frames.
pub(crate) fn caption(
    stage: &mut crate::Stage,
    at: [f32; 2],
    text: String,
    color: crate::Rgb,
    anchor: crate::Anchor,
) {
    let w = 0.0105 * text.chars().count() as f32;
    let (x0, x1) = match anchor {
        crate::Anchor::Start => (at[0], at[0] + w),
        crate::Anchor::Middle => (at[0] - w / 2., at[0] + w / 2.),
        crate::Anchor::End => (at[0] - w, at[0]),
    };
    stage.line(
        [x0, at[1] + 0.014],
        [x1, at[1] + 0.014],
        0.0012,
        crate::ink::WALL,
        0.6,
        0.,
    );
    stage.tag(at, text, color, anchor);
}
