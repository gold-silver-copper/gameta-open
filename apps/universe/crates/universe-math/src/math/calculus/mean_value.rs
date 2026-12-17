use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::{Frame, room, sample};
use crate::law::Law;
use crate::math::calculus::{f_and_slope, turning_point};
use crate::math::functions::halved;
use crate::math::number::{formed, to_the_real};
use crate::math::pure;
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const LEFT_END: Slider<Pure> = Slider::new(0, Range::new("left end", 0.1, 1., 0.3).sym("a"));
const RIGHT_END: Slider<Pure> = Slider::new(1, Range::new("right end", 1.2, 2.2, 1.8).sym("b"));
const SPREAD_TURNS: Slider<Pure> =
    Slider::new(2, Range::new("spread of the turns", 0.2, 1.5, 1.).sym("p"));

pub(crate) const MVT_PARAMS: &[Param] = &[LEFT_END.param, RIGHT_END.param, SPREAD_TURNS.param];

const F_X: Letter<Pure> = Letter::new("f(x)");
const F_A: Letter<Pure> = Letter::new("f(a)");
const F_B: Letter<Pure> = Letter::new("f(b)");
const CHORD_S_SLOPE: Letter<Pure> = Letter::new("chord's slope");
const X3: Letter<Pure> = Letter::new("x³");
const X: Letter<Pure> = Letter::new("x");
const C: Letter<Pure> = Letter::new("c");

/// How long the tangent takes to slide from a to b, s.
const SLIDE: f64 = 5.;
const GRID: usize = 400;

/// The mean value theorem as a form: f(x) = x³ − 3p·x between a and b; the chord's slope
/// (f(b) − f(a))/(b − a), and somewhere between, a point c where the curve's own slope is the
/// chord's.
pub fn mean_value_form() -> Form {
    let f = Build::<Pure>::new();
    let alpha = f.slider(LEFT_END, Letter::new("a"));
    let beta = f.slider(RIGHT_END, Letter::new("b"));
    let p = f.slider(SPREAD_TURNS, Letter::new("p"));
    let x = f.named(f.axis::<Pure>(0), X);
    let x3 = f.named(to_the_real(&f, x, f.number(3.)), X3);
    let y = f.named(x3 + f.mul3(f.number(-3.), p, x), F_X);
    // The chord, from the curve's values at the ends.
    let (a3, fa) = cubic(&f, alpha, p);
    f.name::<Pure>(a3, "a³");
    let fa = f.named(fa, F_A);
    let fb = f.named(cubic(&f, beta, p).1, F_B);
    let chord = f.named((fb - fa) / (beta - alpha), CHORD_S_SLOPE);
    f.term(chord, "the chord");
    // Rolle's way: f less the chord's line turns, its slope zero, somewhere between a and b:
    // the extrema lens's own law.
    f.named(turning_point(&f, y - chord * x, x, alpha, beta), C);
    f.root(y);
    f.finish()
}

/// x³ − 3p·x of `x`, its cube the power's.
fn cubic<'b>(f: &'b Build<Pure>, x: N<'b, One>, p: N<'b, One>) -> (N<'b, One>, N<'b, One>) {
    let x3 = to_the_real(f, x, f.number(3.));
    f.hush(x3);
    (x3, x3 + f.mul3(f.number(-3.), p, x))
}

static THEOREM: Law = Law::theorem("mean-value");

/// The mean value theorem's own code, as a check another lens runs on its own run: on a
/// curve `f` with slope `slope` between `a` and `b`, the first c where the slope is the
/// chord's, (f(b) − f(a))/(b − a), looked for at `scan` points and then by halving; none
/// when none is found.
pub fn promised_c(
    f: impl Fn(f64) -> f64,
    slope: impl Fn(f64) -> f64,
    a: f64,
    b: f64,
    scan: usize,
) -> Option<f64> {
    let chord = (f(b) - f(a)) / (b - a);
    THEOREM.gives(
        between(|x| slope(x) - chord, a, b, scan, 1)
            .first()
            .copied(),
    )
}

/// The points between a and b where the curve's slope meets the chord's, for this lens's
/// own curve: the theorem's own code, [`between`].
fn crossings(run: &Run) -> Vec<f64> {
    let (a, b) = (run.slider(LEFT_END).value(), run.slider(RIGHT_END).value());
    let m = run.get("chord's slope");
    between(|x: f64| f_and_slope(run, x).1 - m, a, b, GRID, usize::MAX)
}

/// Where `gap` (a slope less the chord's) is zero strictly between a and b, looked for at
/// `scan` points: a grid point inside where it is zero (a flat piece's first), or a change of
/// sign found by halving: the first `most` of them. The ends a and b are never witnesses, nor
/// is a point that rounds to one of them (on an interval a few numbers wide); a zero at an end
/// is looked past, from just inside it, so a change of sign beside it is still found.
fn between(gap: impl Fn(f64) -> f64, a: f64, b: f64, scan: usize, most: usize) -> Vec<f64> {
    let scan = scan.max(2);
    let inside = |x: f64| (x - a) * (x - b) < 0.;
    let xs: Vec<f64> = (0..=scan)
        .map(|i| a + (b - a) * i as f64 / scan as f64)
        .collect();
    let mut out = Vec::new();
    for (i, w) in xs.windows(2).enumerate() {
        if out.len() >= most {
            break;
        }
        let [lo, hi] = w else { continue };
        let (mut lo, mut hi) = (*lo, *hi);
        let nudge = (hi - lo) * 1e-6;
        if i == 0 && gap(lo) == 0. {
            // Zero at a: a flat piece from a is found at the next grid point; else its sign
            // just inside.
            if gap(lo + nudge) == 0. {
                continue;
            }
            lo += nudge;
        }
        if i + 1 == scan && gap(hi) == 0. {
            hi -= nudge;
        }
        let (ga, gb) = (gap(lo), gap(hi));
        // A zero on a grid point inside is found once, as the start of the piece after it.
        if ga == 0. {
            if inside(lo) {
                out.push(lo);
            }
            continue;
        }
        if gb == 0. || ga.signum() == gb.signum() {
            continue;
        }
        let (l, h) = halved(|m| gap(m).signum() == ga.signum(), lo, hi, 44);
        let c = (l + h) / 2.;
        if inside(c) {
            out.push(c);
        }
    }
    out
}

fn slide_x(run: &Run) -> f64 {
    let (a, b) = (run.slider(LEFT_END).value(), run.slider(RIGHT_END).value());
    a + (b - a) * (run.t() / SLIDE).clamp(0., 1.)
}

fn mvt_after(run: &mut Run) {
    run.here = [slide_x(run), 0., 0.];
}

/// Worked out apart: the chord's slope is a² + ab + b² − 3p, and 3c² − 3p equals it at
/// c = √((a² + ab + b²)/3).
pub(crate) fn mvt_law(a: f64, b: f64, p: f64) -> (f64, f64) {
    let s = a * a + a * b + b * b;
    (s - 3. * p, (s / 3.).sqrt())
}

fn mvt_rows(run: &Run) -> Vec<Observable> {
    let (a, b, p) = (
        run.slider(LEFT_END).value(),
        run.slider(RIGHT_END).value(),
        run.slider(SPREAD_TURNS).value(),
    );
    let (m, c) = mvt_law(a, b, p);
    let found = crossings(run).first().copied().unwrap_or(a);
    vec![
        Row::new("chord's slope", run.q(CHORD_S_SLOPE))
            .against(pure(m))
            .row(),
        Row::new("c, where the slope is the chord's", pure(found))
            .against(pure(c))
            .row(),
        Row::new("slope at c", pure(f_and_slope(run, found).1))
            .against(pure(m))
            .row(),
        Row::new("c, the turn of f less the chord", run.q(C))
            .against(pure(c))
            .row(),
        Row::new("a³, in f(a)", pure(run.get("a³")))
            .against(pure(a * a * a))
            .row(),
    ]
}

fn frame(run: &Run) -> Frame {
    let (a, b) = (run.slider(LEFT_END).value(), run.slider(RIGHT_END).value());
    let pad = 0.15 * (b - a);
    let xs = (a - pad, b + pad);
    let pts = sample(xs.0, xs.1, 60, |x| f_and_slope(run, x).0);
    Frame::new(xs, room(pts.iter().map(|q| q[1])))
}

/// A line through (x, y) of slope `s`, across the window.
fn line_through(fr: &Frame, x: f64, y: f64, s: f64) -> Vec<[f64; 2]> {
    vec![
        [fr.x.0, y + s * (fr.x.0 - x)],
        [fr.x.1, y + s * (fr.x.1 - x)],
    ]
}

fn mvt_draw(run: &Run, stage: &mut Stage) {
    let (a, b) = (run.slider(LEFT_END).value(), run.slider(RIGHT_END).value());
    let fr = frame(run);
    fr.axes(stage);
    let pts = sample(fr.x.0, fr.x.1, 160, |x| f_and_slope(run, x).0);
    fr.curve(stage, &pts, 0.0035, ink::VIOLET, 0.95);
    let (fa, fb) = (run.get("f(a)"), run.get("f(b)"));
    stage.line(fr.at([a, fa]), fr.at([b, fb]), 0.003, ink::INK, 0.9, 0.2);
    stage.disc(fr.at([a, fa]), 0.01, ink::INK, 1., 0.5);
    stage.disc(fr.at([b, fb]), 0.01, ink::INK, 1., 0.5);
    // The sliding tangent, green when its slope is the chord's, else gold.
    let m = run.get("chord's slope");
    let xs = slide_x(run);
    let (ys, ss) = f_and_slope(run, xs);
    fr.curve(stage, &line_through(&fr, xs, ys, ss), 0.002, ink::GOLD, 0.7);
    stage.disc(fr.at([xs, ys]), 0.011, ink::GOLD, 1., 0.7);
    for c in crossings(run).into_iter().filter(|c| *c <= xs) {
        let (yc, _) = f_and_slope(run, c);
        fr.curve(stage, &line_through(&fr, c, yc, m), 0.003, ink::GREEN, 0.9);
        let p = fr.at([c, yc]);
        stage.disc(p, 0.013, ink::GREEN, 1., 0.9);
        stage.tag(
            [p[0], p[1] + 0.05],
            format!("c = {}", crate::short(c)),
            ink::GREEN,
            Anchor::Middle,
        );
    }
}

/// The curve's slope from a to b against 3x² − 3p, and the chord's slope.
fn mvt_plot(run: &Run) -> Plot {
    let (a, b, p) = (
        run.slider(LEFT_END).value(),
        run.slider(RIGHT_END).value(),
        run.slider(SPREAD_TURNS).value(),
    );
    let measured = sample(a, b, 60, |x| f_and_slope(run, x).1);
    let law = sample(a, b, 60, |x| 3. * x * x - 3. * p);
    let m = run.get("chord's slope");
    Plot {
        x: Axis::new("x", a, b),
        y: Axis::around("slope", law.iter().map(|q| q[1]).chain([m])),
        series: vec![
            Series::measured("slope f′(x)", Trace::Dots, measured, ink::GOLD),
            Series::theory("3x² − 3p", Trace::Line, law),
            Series::measured("chord's slope", Trace::Level, vec![[a, m]], ink::INK),
        ],
    }
}

fn mvt_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, b) = (run.slider(LEFT_END).value(), run.slider(RIGHT_END).value());
    let fr = frame(run);
    let xs = slide_x(run);
    let (fa, fb) = (run.get("f(a)"), run.get("f(b)"));
    algebra::places(
        run,
        &[
            F_X.at(fr.at([xs, f_and_slope(run, xs).0])),
            F_A.at(fr.at([a, fa])),
            F_B.at(fr.at([b, fb])),
            CHORD_S_SLOPE.at(fr.at([(a + b) / 2., (fa + fb) / 2.])),
            X3.at(fr.at([fr.x.1, f_and_slope(run, fr.x.1).0])),
            X.at(fr.at([xs, fr.y.0])),
            C.at(fr.at([run.get("c"), fr.y.0])),
        ],
    )
}

pub static MEAN_VALUE_SPEC: Spec = Spec {
    after: Some(mvt_after),
    ..Spec::new(mean_value_form, mvt_rows, mvt_draw, mvt_plot, mvt_places)
};

pub const MEAN_VALUE: Lens = Lens {
    formula: Some("mean-value-theorem"),
    params: MVT_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Slide again"),
    ..crate::math::spine::lens_of("mean-value", |_| formed(&MEAN_VALUE_SPEC, MVT_PARAMS))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A witness is a number strictly between the ends, never one rounded onto an end; a
    /// zero at an end does not hide one beside it.
    #[test]
    fn a_witness_is_a_number_strictly_inside_and_none_beside_an_end_is_missed() {
        // Between 1 and the next number up there is no number: no witness, never an end.
        let (a, b) = (1., 1. + f64::EPSILON);
        let c = promised_c(|x| x, |_| 1., a, b, 4);
        assert!(c.is_none_or(|c| c > a && c < b), "{c:?}");
        // The gap is zero at a, and again at 0.1 inside the first window.
        let c = between(|x| x * (x - 0.1), 0., 1., 4, 1);
        assert!(c.first().is_some_and(|c| (c - 0.1).abs() < 1e-9), "{c:?}");
        // ... and at 0.9 inside the last window, and at b.
        let c = between(|x| (x - 1.) * (x - 0.9), 0., 1., 4, 1);
        assert!(c.first().is_some_and(|c| (c - 0.9).abs() < 1e-9), "{c:?}");
    }

    /// A straight line's slope is its chord's everywhere: the first point inside is a
    /// witness; an end never is.
    #[test]
    fn the_witness_is_inside_and_a_straight_line_has_one() {
        let c = promised_c(|x| 2. * x, |_| 2., 0., 1., 4);
        assert!(c.is_some_and(|c| c > 0. && c < 1.), "{c:?}");
        // The gap is zero only at b: no witness inside.
        assert!(between(|x| x - 1., 0., 1., 4, 1).is_empty());
        // ... and only at a.
        assert!(between(|x| x, 0., 1., 4, 1).is_empty());
        let x3 = promised_c(|x| x * x * x, |x| 3. * x * x, 0., 1., 16);
        assert!(
            x3.is_some_and(|c| (c - (1f64 / 3.).sqrt()).abs() < 1e-9),
            "{x3:?}"
        );
    }
}
