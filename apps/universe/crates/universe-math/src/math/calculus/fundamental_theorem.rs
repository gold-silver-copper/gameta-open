use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::{Frame, room, sample};
use crate::law::Law;
use crate::math::calculus::{area_under, limit_of, promised_c};
use crate::math::number::{formed, to_the};
use crate::math::pure;
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const UPPER_END: Slider<Pure> = Slider::new(0, Range::new("upper end", 0.5, 2.5, 2.).sym("b"));
const SHIFT: Slider<Pure> = Slider::new(1, Range::new("shift", -1., 1., 0.5).sym("c"));

pub(crate) const FTC_PARAMS: &[Param] = &[UPPER_END.param, SHIFT.param];

const A_X: Letter<Pure> = Letter::new("A(x)");
const F_X: Letter<Pure> = Letter::new("f(x)");
const F_T: Letter<Pure> = Letter::new("f(t)");
const T3: Letter<Pure> = Letter::new("t³");
const AREA_TO_B: Letter<Pure> = Letter::new("area to b");
const X: Letter<Pure> = Letter::new("x");

/// How long the moving end takes from 0 to b, s.
const SWEEP: f64 = 6.;

/// t³ − 3t + c of the node `t`, its cube by the power's own law.
fn integrand<'b>(b: &'b Build<Pure>, t: N<'b, One>, c: N<'b, One>) -> (N<'b, One>, N<'b, One>) {
    let t3 = to_the(b, t, b.number(3.));
    (t3, b.sum(&[t3, b.number(-3.) * t, c]))
}

/// The fundamental theorem of calculus as a form: the area under f(t) = t³ − 3t + c from 0 to
/// x, A(x) = ∫₀ˣ f(t) dt (below the axis counted less), as x moves; A's slope at x is f(x), and
/// the whole area to b is F(b) − F(0) for any F whose slope is f. Both areas are the integral's
/// own law, taken away together.
pub fn fundamental_theorem_form() -> Form {
    let f = Build::<Pure>::new();
    let b = f.slider(UPPER_END, Letter::new("b"));
    let c = f.slider(SHIFT, Letter::new("c"));
    let x = f.named(f.axis::<Pure>(0), X);
    let t = f.name::<Pure>(f.axis::<Pure>(1), "t");
    let (t3, ft) = integrand(&f, t, c);
    f.named(t3, T3);
    let ft = f.named(ft, F_T);
    let zero = f.number(0.);
    let area = f.named(area_under(&f, ft, t, zero, x), A_X);
    let total = f.named(area_under(&f, ft, t, zero, b), AREA_TO_B);
    f.join(total, area);
    let (_, fx) = integrand(&f, x, c);
    // f(x) runs the power again: one part with t³.
    f.with(|form| {
        let cube = form.nodes.get(fx.id).and_then(|n| n.args.first().copied());
        if let Some(cube) = cube {
            form.join(cube, t3.id);
        }
    });
    f.named(fx, F_X);
    f.root(area);
    f.finish()
}

fn sweep_x(run: &Run) -> f64 {
    run.slider(UPPER_END).value() * (run.t() / SWEEP).clamp(0., 1.)
}

fn ftc_after(run: &mut Run) {
    run.here = [sweep_x(run), 0., 0.];
}

static THEOREM: Law = Law::theorem("fundamental-theorem");

/// The fundamental theorem's own code, as a check another lens runs on its own run: the
/// integral of `f` from `a` to `b` by an antiderivative `big_f`, F(b) − F(a), when F's slope
/// is f along the way (at a few points, by the limit's own law); none when it is not.
pub fn by_antiderivative(
    f: impl Fn(f64) -> f64,
    big_f: impl Fn(f64) -> f64,
    a: f64,
    b: f64,
) -> Option<f64> {
    let slope_is_f = (0..=4).all(|k| {
        let x = a + (b - a) * f64::from(k) / 4.;
        let fx = f(x);
        let s = limit_of(|h| (big_f(x + h) - big_f(x)) / h, 0., 0.1, 30);
        (s - fx).abs() <= 1e-3 * fx.abs().max(1.)
    });
    THEOREM.gives(slope_is_f.then(|| ends(&big_f, a, b)))
}

/// F(b) − F(a): the theorem's statement, this lens's own law as its rows read it.
fn ends(big_f: &impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    big_f(b) - big_f(a)
}

/// An antiderivative worked out apart: F(t) = t⁴/4 − 3t²/2 + c·t.
pub(crate) fn ftc_big_f(t: f64, c: f64) -> f64 {
    t.powi(4) / 4. - 1.5 * t * t + c * t
}

/// The slope of A at `x`: the limit of its rise over a step, read from the form.
fn slope_of_area(run: &Run, x: f64) -> f64 {
    let a0 = run.value_of(A_X, [x, 0., 0.]);
    limit_of(
        |h| (run.value_of(A_X, [x + h, 0., 0.]) - a0) / h,
        0.,
        0.1,
        30,
    )
}

/// The mean value theorem run on A over [0, b], by its own code: the c it promises, where A's
/// slope, f(c), is A's mean rise A(b)/b.
fn promised(run: &Run, b: f64) -> Option<f64> {
    promised_c(
        |x| run.value_of(A_X, [x, 0., 0.]),
        |x| run.value_of(F_X, [x, 0., 0.]),
        0.,
        b,
        16,
    )
}

/// The mean value theorem's rows: the c it found and A's slope there against what it
/// promises, worked apart, f(c) = (F(b) − F(0))/b; only that it found none when it found none
/// (no slope at a c that is not there).
fn theorem_rows(run: &Run, found: Option<f64>) -> Vec<Observable> {
    let (b, c) = (run.slider(UPPER_END).value(), run.slider(SHIFT).value());
    let slope = |v: f64| {
        Row::new("f(c), A's slope at c", pure(v))
            .against(pure((ftc_big_f(b, c) - ftc_big_f(0., c)) / b))
            .checks("mean-value")
            .row()
    };
    match found {
        Some(at) => vec![
            Row::new("c, the mean value theorem's", pure(at)).row(),
            slope(run.value_of(F_X, [at, 0., 0.])),
        ],
        None => vec![
            Row::new("c, the mean value theorem's", pure(0.))
                .row()
                .found_none(),
            slope(0.).found_none(),
        ],
    }
}

fn ftc_rows(run: &Run) -> Vec<Observable> {
    let (b, c) = (run.slider(UPPER_END).value(), run.slider(SHIFT).value());
    let x = sweep_x(run);
    let fx = x.powi(3) - 3. * x + c;
    let theorem = theorem_rows(run, promised(run, b));
    let mut rows = vec![
        Row::new("area from 0 to b", run.q(AREA_TO_B))
            .against(pure(ends(&|t| ftc_big_f(t, c), 0., b)))
            .row(),
        Row::new("slope of A at x", pure(slope_of_area(run, x)))
            .against(pure(fx))
            .row(),
        Row::new(
            "f(x), the height at x",
            pure(run.value_of(F_X, [x, 0., 0.])),
        )
        .against(pure(fx))
        .row(),
        Row::new("A(x)", pure(run.value_of(A_X, [x, 0., 0.]))).row(),
        Row::new("x", pure(x)).row(),
    ];
    rows.extend(theorem);
    rows
}

/// The two windows: f(t) above, A(x) below, over the same span.
fn frames(run: &Run) -> (Frame, Frame) {
    let b = run.slider(UPPER_END).value();
    let xs = (-0.1, b + 0.1);
    let fs = sample(xs.0, xs.1, 50, |t| run.value_of(F_T, [0., t, 0.]));
    let as_ = sample(0., b, 30, |x| run.value_of(A_X, [x, 0., 0.]));
    let up = |pts: &[[f64; 2]]| room(pts.iter().map(|p| p[1]).chain([0.]));
    let top = Frame::in_box([0.3, 0.06], [1.3, 0.46], xs, up(&fs));
    let low = Frame::in_box([0.3, 0.56], [1.3, 0.94], xs, up(&as_));
    (top, low)
}

fn ftc_draw(run: &Run, stage: &mut Stage) {
    let b = run.slider(UPPER_END).value();
    let x = sweep_x(run);
    let (top, low) = frames(run);
    // The area so far: green above the axis, red below (it counts less).
    let n = 60;
    for i in 0..n {
        let t = x * (f64::from(i) + 0.5) / f64::from(n);
        let ft = run.value_of(F_T, [0., t, 0.]);
        let c = if ft >= 0. { ink::GREEN } else { ink::HOT };
        stage.line(top.at([t, 0.]), top.at([t, ft]), 0.003, c, 0.35, 0.);
    }
    top.axes(stage);
    let fs = sample(top.x.0, top.x.1, 160, |t| run.value_of(F_T, [0., t, 0.]));
    top.curve(stage, &fs, 0.003, ink::VIOLET, 0.95);
    let fx = run.value_of(F_X, [x, 0., 0.]);
    stage.line(
        top.at([x, 0.]),
        top.at([x, fx]),
        0.004,
        ink::GOLD,
        0.95,
        0.5,
    );
    // A(x) so far, and its tangent at x, whose slope is f(x).
    low.axes(stage);
    let shown = sample(0., x.max(1e-6), 120, |s| run.value_of(A_X, [s, 0., 0.]));
    low.curve(stage, &shown, 0.0035, ink::GREEN, 0.95);
    let rest = sample(x, b, 60, |s| run.value_of(A_X, [s, 0., 0.]));
    low.curve(stage, &rest, 0.0015, ink::DIM, 0.6);
    let ax = run.value_of(A_X, [x, 0., 0.]);
    let d = 0.25;
    low.curve(
        stage,
        &[[x - d, ax - fx * d], [x + d, ax + fx * d]],
        0.0025,
        ink::GOLD,
        0.9,
    );
    stage.disc(low.at([x, ax]), 0.011, ink::GOLD, 1., 0.7);
    let p = low.at([x, ax]);
    stage.tag(
        [p[0] + 0.02, p[1] - 0.03],
        format!("slope = f(x) = {}", crate::short(fx)),
        ink::GOLD,
        Anchor::Start,
    );
    let q = top.at([top.x.0, top.y.1]);
    stage.tag([q[0], q[1] + 0.02], "f(t)", ink::VIOLET, Anchor::Start);
    let q = low.at([low.x.0, low.y.1]);
    stage.tag([q[0], q[1] + 0.02], "A(x)", ink::GREEN, Anchor::Start);
}

/// A as the form measures it against F(x) − F(0).
fn ftc_plot(run: &Run) -> Plot {
    let (b, c) = (run.slider(UPPER_END).value(), run.slider(SHIFT).value());
    let measured = sample(0., b, 24, |x| run.value_of(A_X, [x, 0., 0.]));
    let law = sample(0., b, 80, |x| ftc_big_f(x, c) - ftc_big_f(0., c));
    Plot {
        x: Axis::new("x", 0., b),
        y: Axis::around("A(x)", law.iter().map(|p| p[1])),
        series: vec![
            Series::measured("A(x)", Trace::Dots, measured, ink::GREEN),
            Series::theory("F(x) − F(0)", Trace::Line, law),
        ],
    }
}

fn ftc_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let b = run.slider(UPPER_END).value();
    let x = sweep_x(run);
    let (top, low) = frames(run);
    algebra::places(
        run,
        &[
            A_X.at(low.at([x, run.value_of(A_X, [x, 0., 0.])])),
            F_X.at(top.at([x, run.value_of(F_X, [x, 0., 0.])])),
            F_T.at(top.at([x / 2., run.value_of(F_T, [0., x / 2., 0.]) / 2.])),
            T3.at(top.at([b, run.value_of(F_T, [0., b, 0.])])),
            AREA_TO_B.at(low.at([b, run.value_of(A_X, [b, 0., 0.])])),
            X.at(top.at([x, 0.])),
        ],
    )
}

pub static FUNDAMENTAL_THEOREM_SPEC: Spec = Spec {
    after: Some(ftc_after),
    ..Spec::new(
        fundamental_theorem_form,
        ftc_rows,
        ftc_draw,
        ftc_plot,
        ftc_places,
    )
};

pub const FUNDAMENTAL_THEOREM: Lens = Lens {
    formula: Some("fundamental-theorem"),
    params: FTC_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Sweep again"),
    ..crate::math::spine::lens_of("fundamental-theorem", |_| {
        formed(&FUNDAMENTAL_THEOREM_SPEC, FTC_PARAMS)
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    /// With no c found, no slope at c is read: both rows say none found, and the slope's,
    /// its promise kept, is judged as far from it as can be.
    #[test]
    fn with_no_c_no_slope_at_c_is_read() {
        let m = formed(&FUNDAMENTAL_THEOREM_SPEC, FTC_PARAMS);
        let Some(run) = m.algebra().map(|a| &a.run) else {
            panic!("formed")
        };
        let rows = theorem_rows(run, None);
        assert!(
            rows.iter().all(|o| o.seen() == crate::Seen::None),
            "{rows:?}"
        );
        assert!(rows.iter().any(|o| o.off() == Some(1.)), "{rows:?}");
        assert_eq!(theorem_rows(run, Some(1.)).len(), 2);
    }
}
