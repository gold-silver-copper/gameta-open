use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::solve;
use crate::math::functions::rise_over_run;
use crate::math::number::{caption, formed, given, held_on, value_of, values_at};
use crate::units::{Dimension, Pure, Times, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the slope and intercept, the first point's x, and the run to the second.
const SLOPE: Slider<Pure> = Slider::new(0, Range::new("slope", -3., 3., 0.5).sym("m"));
const INTERCEPT: Slider<Pure> = Slider::new(1, Range::new("intercept", -4., 4., 2.).sym("k"));
const FIRST: Slider<Pure> = Slider::new(2, Range::new("first x", -4., 2., -2.).sym("x_1"));
const RUN: Slider<Pure> = Slider::new(3, Range::new("run", 0.5, 4., 3.).sym("Δx"));

pub(crate) const LINE_PARAMS: &[Param] = &[SLOPE.param, INTERCEPT.param, FIRST.param, RUN.param];

/// The letters of the form.
const M: Letter<Pure> = Letter::new("m");
const K: Letter<Pure> = Letter::new("k");
const X1: Letter<Pure> = Letter::new("x₁");
const DX: Letter<Pure> = Letter::new("Δx");
const Y1: Letter<Pure> = Letter::new("y₁");
const X2: Letter<Pure> = Letter::new("x₂");
const Y2: Letter<Pure> = Letter::new("y₂");
const RISE: Letter<Pure> = Letter::new("rise");
const RATE: Letter<Pure> = Letter::new("rise/run");
const ZERO: Letter<Pure> = Letter::new("where it crosses zero");

/// From a point at height `y` with the slope `m`, the height a run `dx` along, y + m·Δx.
fn step<'b, D: Dimension, M, X>(y: N<'b, D>, m: N<'b, M>, dx: N<'b, X>) -> N<'b, D>
where
    M: Times<X, Out = D>,
{
    y + m * dx
}

/// The line's own law, as a part of another lens's form: from a point at height `y` with the
/// slope `m`, the height a run `dx` along, y + m·Δx (in y's unit, m's times Δx's), marked
/// there as this lens.
pub fn along<'b, T: Unit, D: Dimension, M, X>(
    f: &'b Build<T>,
    y: N<'b, D>,
    m: N<'b, M>,
    dx: N<'b, X>,
) -> N<'b, D>
where
    M: Times<X, Out = D>,
{
    f.part("line", "along the line", 0., || step(y, m, dx))
}

static LAW: crate::law::Law = crate::law::Law::new("line");

/// The line's own law, as a law called: from a point at height `y` with the slope `m`, the
/// height a run `dx` along, y + m·Δx.
pub fn along_line(y: f64, m: f64, dx: f64) -> f64 {
    LAW.gives(y + m * dx)
}

/// [`along`] for a form of pure numbers built without units.
pub fn along_in(f: &mut Form, y: usize, m: usize, dx: usize) -> usize {
    f.enter("line");
    let rise = f.product(&[m, dx]);
    let to = f.sum(&[y, rise]);
    f.mark(to, "along the line", 0., Some("line"));
    f.leave(&[to]);
    to
}

/// Both shapes of [`along`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let (y, m, dx) = (b.number(1.), b.number(2.), b.number(3.));
    along(&b, y, m, dx);
    let mut f = b.finish();
    let (y, m, dx) = (f.c(1.), f.c(2.), f.c(3.));
    along_in(&mut f, y, m, dx);
    f
}

/// A line as a form: y = m·x + k at x₁ and at x₁ + Δx, the rise between them over the run
/// (the same for every pair: the slope), and where it crosses zero, m·x + k = 0 solved.
pub fn line_form() -> Form {
    let f = Build::<Pure>::new();
    let m = f.slider(SLOPE, M);
    let k = f.slider(INTERCEPT, K);
    let x1 = f.slider(FIRST, X1);
    let dx = f.slider(RUN, DX);
    let y1 = f.named(step(k, m, x1), Y1);
    f.named(x1 + dx, X2);
    let y2 = f.named(step(y1, m, dx), Y2);
    let rise = f.named(y2 - y1, RISE);
    let slope = f.named(rise / dx, RATE);
    // m·x + k = 0, solved by the linear equation's own law.
    f.named(solve(&f, m, k, f.number(0.)), ZERO);
    f.root(slope);
    f.finish()
}

/// The form's values with its first x and run set.
fn values(run: &Run, x1: f64, dx: f64) -> Vec<f64> {
    values_at(run, &[run.get_param(0), run.get_param(1), x1, dx])
}

/// The line's height at `x`, from the form.
fn y_at(run: &Run, x: f64) -> f64 {
    value_of(run, &values(run, x, 1.), "y₁")
}

/// Rise over run between the two points against the slope m: the same for every pair; where
/// the line crosses zero against −k/m.
fn line_rows(run: &Run) -> Vec<Observable> {
    let (m, k) = (run.slider(SLOPE), run.slider(INTERCEPT));
    // Rise over run read off the line's graph (the graph's own law), from x₁ a run Δx on.
    let read = rise_over_run(
        |x| y_at(run, x),
        run.slider(FIRST).value(),
        run.slider(RUN).value(),
    );
    let mut out = vec![
        Row::new("rise/run off the graph", given::<Pure>(read))
            .against(m)
            .row(),
        Row::new("rise/run", run.q(RATE)).row(),
        Row::new("y₁", run.q(Y1)).row(),
        Row::new("rise", run.q(RISE)).row(),
    ];
    if m.value() != 0. {
        out.push(
            Row::new("where it crosses zero", run.q(ZERO))
                .against((-k / m).to())
                .row(),
        );
    }
    out
}

const XS: (f64, f64) = (-6., 6.);
const YS: (f64, f64) = (-8., 8.);
const BOX: Frame = Frame::in_box([0.12, 0.14], [1.48, 0.86], XS, YS);

fn g(p: [f64; 2]) -> [f32; 2] {
    held_on(&BOX, p)
}

/// A slope triangle from (x, y) across `dx` and up by `rise`, its legs labelled.
fn triangle(stage: &mut Stage, x: f64, y: f64, dx: f64, rise: f64, bright: bool) {
    let alpha = if bright { 0.95 } else { 0.6 };
    let (p, corner, tip) = (g([x, y]), g([x + dx, y]), g([x + dx, y + rise]));
    stage.line(p, corner, 0.003, ink::GOLD, alpha, 0.2);
    stage.line(corner, tip, 0.003, ink::GREEN, alpha, 0.2);
    stage.tag(
        [
            (p[0] + corner[0]) / 2.,
            p[1] + if rise >= 0. { 0.035 } else { -0.02 },
        ],
        crate::short(dx),
        ink::GOLD,
        Anchor::Middle,
    );
    stage.tag(
        [corner[0] + 0.015, (corner[1] + tip[1]) / 2.],
        crate::short(rise),
        ink::GREEN,
        Anchor::Start,
    );
}

fn line_draw(run: &Run, stage: &mut Stage) {
    let (m, k, x1, dx) = (
        run.get_param(0),
        run.get_param(1),
        run.get_param(2),
        run.get_param(3),
    );
    super::ticked_axes(stage, &BOX, 6);
    let pts = crate::curve(XS.0, XS.1, 24, |x| y_at(run, x));
    BOX.curve(stage, &pts, 0.0035, ink::VIOLET, 0.95);
    // The slider's triangle, and one half as wide beyond it: their ratios, from the form.
    let (y1, rise) = (run.get("y₁"), run.get("rise"));
    triangle(stage, x1, y1, dx, rise, true);
    let x2 = run.get("x₂");
    let half = values(run, x2, dx / 2.);
    let (y2, rise2) = (value_of(run, &half, "y₁"), value_of(run, &half, "rise"));
    triangle(stage, x2, y2, dx / 2., rise2, false);
    stage.disc(g([0., k]), 0.012, ink::COOL, 1., 0.6);
    let zero = run.get("where it crosses zero");
    if m != 0. && (XS.0..=XS.1).contains(&zero) {
        stage.disc(g([zero, 0.]), 0.012, ink::HOT, 1., 0.6);
    }
    caption(
        stage,
        [BOX.min[0], 0.84],
        format!(
            "rise/run {} and {}",
            crate::short(run.get("rise/run")),
            crate::short(value_of(run, &half, "rise/run"))
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn line_plot(run: &Run) -> Plot {
    let (m, k) = (run.get_param(0), run.get_param(1));
    let pts = crate::curve(XS.0, XS.1, 24, |x| y_at(run, x));
    // The points a run of 0.5, 1, … from the first x, from the form.
    let x1 = run.get_param(2);
    let further: Vec<[f64; 2]> = (1..=8)
        .map(|i| {
            let dx = 0.5 * f64::from(i);
            [x1 + dx, value_of(run, &values(run, x1, dx), "y₂")]
        })
        .collect();
    Plot {
        x: Axis::new("x", XS.0, XS.1),
        y: Axis::new("y", YS.0, YS.1),
        series: vec![
            Series::measured("m·x + k", Trace::Line, pts, ink::VIOLET),
            Series::measured("further points", Trace::Dots, further, ink::GOLD),
            Series::theory(
                "by hand",
                Trace::Line,
                vec![[XS.0, m * XS.0 + k], [XS.1, m * XS.1 + k]],
            ),
        ],
    }
}

fn line_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (k, x1, dx) = (run.get_param(1), run.get_param(2), run.get_param(3));
    let (y1, rise) = (run.get("y₁"), run.get("rise"));
    algebra::places(
        run,
        &[
            Y1.at(g([x1, y1])),
            Y2.at(g([x1 + dx, y1 + rise])),
            RISE.at(g([x1 + dx, y1 + rise / 2.])),
            RATE.at(g([x1 + dx / 2., y1 + rise / 2.])),
            K.at(g([0., k])),
            ZERO.at(g([run.get("where it crosses zero"), 0.])),
        ],
    )
}

pub static LINE_SPEC: Spec = Spec::new(line_form, line_rows, line_draw, line_plot, line_places);

pub const LINE: Lens = Lens {
    formula: Some("slope"),
    params: LINE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("line", |_| formed(&LINE_SPEC, LINE_PARAMS))
};
