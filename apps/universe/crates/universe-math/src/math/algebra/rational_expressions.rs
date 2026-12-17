use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Frame, clipped};
use crate::math::algebra::polynomial_in;
use crate::math::number::{
    caption, formed, given, held_on, one_part, paper, value_of, values_with,
};
use crate::units::{One, Pure, Q, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the zero top and bottom share, each one's other zero, and x.
const SHARED: Slider<Pure> = Slider::new(0, Range::new("shared zero", -4., 4., 1.).sym("r"));
const TOP_ZERO: Slider<Pure> =
    Slider::new(1, Range::new("top's other zero", -4., 4., -2.).sym("s"));
const BOTTOM_ZERO: Slider<Pure> =
    Slider::new(2, Range::new("bottom's other zero", -4., 4., 3.).sym("t"));
const XS_: Slider<Pure> = Slider::new(3, Range::new("x", -5., 5., -1.).sym("x"));

pub(crate) const RAT_PARAMS: &[Param] =
    &[SHARED.param, TOP_ZERO.param, BOTTOM_ZERO.param, XS_.param];

/// The letters of the form.
const R: Letter<Pure> = Letter::new("r");
const S: Letter<Pure> = Letter::new("s");
const T: Letter<Pure> = Letter::new("t");
const X: Letter<Pure> = Letter::new("x");
const XR: Letter<Pure> = Letter::new("x − r");
const XSL: Letter<Pure> = Letter::new("x − s");
const XT: Letter<Pure> = Letter::new("x − t");
const TOP: Letter<Pure> = Letter::new("top");
const BOTTOM: Letter<Pure> = Letter::new("bottom");
const WHOLE: Letter<Pure> = Letter::new("top/bottom");
const LEFT: Letter<Pure> = Letter::new("(x − s)/(x − t)");

/// A rational expression as a form: a polynomial over a polynomial,
/// (x − r)·(x − s) / ((x − r)·(x − t)), whose shared factor x − r divides out to leave
/// (x − s)/(x − t), everywhere but at x = r, where both are zero.
pub fn rational_expressions_form() -> Form {
    let f = Build::<Pure>::new();
    let r = f.slider(SHARED, R);
    let s = f.slider(TOP_ZERO, S);
    let t = f.slider(BOTTOM_ZERO, T);
    let x = f.slider(XS_, X);
    f.named(x - r, XR);
    let xs = f.named(x - s, XSL);
    let xt = f.named(x - t, XT);
    // Each a polynomial in x (the polynomials' own law), multiplied out: (x − r)·(x − s) is
    // r·s − (r + s)·x + x².
    let one = f.number(1.);
    let top = f.named(polynomial_in(&f, x, &[r * s, -(r + s), one]), TOP);
    let bottom = f.named(polynomial_in(&f, x, &[r * t, -(r + t), one]), BOTTOM);
    f.join(bottom, top);
    let whole = f.named(over(&f, top, bottom), WHOLE);
    f.named(xs / xt, LEFT);
    f.root(whole);
    f.finish()
}

/// `top` over `bottom`: top times one part of bottom (the fractions' own law).
fn over<'b, T: Unit>(f: &'b Build<T>, top: N<'b, One>, bottom: N<'b, One>) -> N<'b, One> {
    top * one_part(f, bottom)
}

/// The rational expressions' own law, as a part of another lens's form: `top` over `bottom`
/// (two polynomials' values), top times one part of bottom, marked there as this lens.
pub fn quotient<'b, T: Unit>(f: &'b Build<T>, top: N<'b, One>, bottom: N<'b, One>) -> N<'b, One> {
    f.part("rational-expressions", "top over bottom", 0., || {
        over(f, top, bottom)
    })
}

/// [`quotient`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    quotient(&f, f.number(3.), f.number(4.));
    f.finish()
}

fn value_at(run: &Run, x: f64, name: &str) -> f64 {
    value_of(run, &values_with(run, 3, x), name)
}

/// Zero, where a factor is.
const ZERO: Q<Pure> = Q::new(0.);

/// The whole expression and what is left once the shared factor divides out, each against
/// (x − s)/(x − t) by hand away from r and t; the top and the bottom at r against zero.
fn rat_rows(run: &Run) -> Vec<Observable> {
    let (r, s, t, x) = (
        run.slider(SHARED),
        run.slider(TOP_ZERO),
        run.slider(BOTTOM_ZERO),
        run.slider(XS_),
    );
    let mut out = Vec::new();
    if x != r && x != t {
        let law = ((x - s) / (x - t)).to();
        out.push(Row::new("top/bottom", run.q(WHOLE)).against(law).row());
        out.push(Row::new("(x − s)/(x − t)", run.q(LEFT)).against(law).row());
    }
    // Both share the zero at r: the whole expression has no value there.
    let r = r.value();
    out.push(
        Row::new("top at r", given(value_at(run, r, "top")))
            .against(ZERO)
            .row(),
    );
    out.push(
        Row::new("bottom at r", given(value_at(run, r, "bottom")))
            .against(ZERO)
            .row(),
    );
    out
}

const XS: (f64, f64) = (-5., 5.);
const YS: (f64, f64) = (-6., 6.);
const GRAPH: Frame = Frame::in_box([0.12, 0.14], [1.48, 0.8], XS, YS);

fn g(p: [f64; 2]) -> [f32; 2] {
    held_on(&GRAPH, p)
}

/// The curve of `name` sampled, broken where the bottom is zero or it leaves the box.
fn curve(run: &Run, name: &str) -> Vec<Vec<[f64; 2]>> {
    let (r, t) = (run.get_param(0), run.get_param(2));
    let pts: Vec<[f64; 2]> = (0..=400)
        .map(|i| {
            let x = XS.0 + (XS.1 - XS.0) * f64::from(i) / 400.;
            let near = (x - t).abs() < 0.02 || (x - r).abs() < 0.001;
            [
                x,
                if near {
                    f64::NAN
                } else {
                    value_at(run, x, name)
                },
            ]
        })
        .collect();
    clipped(&pts, YS.0, YS.1)
}

fn rat_draw(run: &Run, stage: &mut Stage) {
    let (r, s, t, x) = (
        run.get_param(0),
        run.get_param(1),
        run.get_param(2),
        run.get_param(3),
    );
    paper(stage, &GRAPH);
    // Where the bottom's other factor is zero the expression runs off: a dashed upright.
    kit::dashed(stage, g([t, YS.0]), g([t, YS.1]), 12, 0.0015, ink::HOT, 0.6);
    for piece in curve(run, "top/bottom") {
        GRAPH.curve(stage, &piece, 0.0035, ink::VIOLET, 0.95);
    }
    // The hole at r: the divided-out value there, which the whole expression never takes.
    if r != t {
        let hole = (r - s) / (r - t);
        if (YS.0..=YS.1).contains(&hole) {
            stage.ring(g([r, hole]), 0.014, 0.0035, ink::INK, 1., 0.5);
        }
    }
    let v = run.get("top/bottom");
    if x != r && x != t && (YS.0..=YS.1).contains(&v) {
        stage.disc(g([x, v]), 0.012, ink::GOLD, 1., 0.8);
    }
    caption(
        stage,
        [GRAPH.min[0], 0.86],
        format!(
            "top {}   bottom {}   top/bottom {}",
            crate::short(run.get("top")),
            crate::short(run.get("bottom")),
            if x == r || x == t {
                "none".to_owned()
            } else {
                crate::short(v)
            }
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn rat_plot(run: &Run) -> Plot {
    let whole: Vec<[f64; 2]> = curve(run, "top/bottom").into_iter().flatten().collect();
    let left: Vec<[f64; 2]> = curve(run, "(x − s)/(x − t)")
        .into_iter()
        .flatten()
        .step_by(10)
        .collect();
    Plot {
        x: Axis::new("x", XS.0, XS.1),
        y: Axis::new("value", YS.0, YS.1),
        series: vec![
            Series::measured("top/bottom", Trace::Line, whole, ink::VIOLET),
            Series::measured("(x − s)/(x − t)", Trace::Dots, left, ink::GOLD),
            Series::theory("by hand", Trace::Dots, {
                let (r, s, t) = (run.get_param(0), run.get_param(1), run.get_param(2));
                (0..=20)
                    .map(|i| XS.0 + (XS.1 - XS.0) * f64::from(i) / 20. + 0.013)
                    .filter(|x| (x - t).abs() > 0.3 && (x - r).abs() > 1e-6)
                    .map(|x| [x, (x - s) / (x - t)])
                    .filter(|p| (YS.0..=YS.1).contains(&p[1]))
                    .collect()
            }),
            Series::measured(
                "shared zero",
                Trace::Rule,
                vec![[run.get_param(0), 0.]],
                ink::INK,
            ),
        ],
    }
}

fn rat_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (r, s, t, x) = (
        run.get_param(0),
        run.get_param(1),
        run.get_param(2),
        run.get_param(3),
    );
    let hole = if r == t { 0. } else { (r - s) / (r - t) };
    algebra::places(
        run,
        &[
            WHOLE.at(g([x, run.get("top/bottom")])),
            XR.at(g([r, hole])),
            XT.at(g([t, YS.1 - 1.])),
            XSL.at(g([s, 0.])),
            TOP.at([GRAPH.min[0] + 0.05, 0.86]),
            BOTTOM.at([GRAPH.min[0] + 0.3, 0.86]),
        ],
    )
}

pub static RATIONAL_EXPRESSIONS_SPEC: Spec = Spec::new(
    rational_expressions_form,
    rat_rows,
    rat_draw,
    rat_plot,
    rat_places,
);

pub const RATIONAL_EXPRESSIONS: Lens = Lens {
    formula: Some("rational-function"),
    params: RAT_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("rational-expressions", |_| {
        formed(&RATIONAL_EXPRESSIONS_SPEC, RAT_PARAMS)
    })
};
