use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::{term, to_the_rational};
use crate::math::functions::point_of;
use crate::math::number::{formed, given, held_on, paper, value_of, values_with};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the start, the base, the first x, and the step.
const START: Slider<Pure> = Slider::new(0, Range::new("start", 0.5, 3., 1.).sym("a"));
const BASE: Slider<Pure> = Slider::new(1, Range::new("base", 0.5, 3., 2.).sym("b"));
const FIRST: Slider<Pure> = Slider::new(2, Range::new("first x", -2., 1., -1.).sym("x"));
const STEP: Slider<Pure> = Slider::new(3, Range::new("step", 0.5, 1.5, 1.).sym("Δ"));

pub(crate) const EF_PARAMS: &[Param] = &[START.param, BASE.param, FIRST.param, STEP.param];

/// The letters of the form.
const C: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const X0: Letter<Pure> = Letter::new("x");
const D: Letter<Pure> = Letter::new("Δ");
const BX0: Letter<Pure> = Letter::new("b^x");
const Y0: Letter<Pure> = Letter::new("y(x)");
const Y1: Letter<Pure> = Letter::new("y(x + Δ)");
const RATIO: Letter<Pure> = Letter::new("y(x + Δ)/y(x)");
const STEPS: Letter<Pure> = Letter::new("a·b^4 by steps");
const EA: Letter<Pure> = Letter::new("e^x");
const EB: Letter<Pure> = Letter::new("e^Δ");
const EAB: Letter<Pure> = Letter::new("e^x·e^Δ");

/// An exponential function as a form: y = a·bˣ at x and a step Δ further, bˣ the square root
/// of b taken to the 2x (the exponent laws' own law), and their ratio (the same wherever the
/// step is taken); the whole-number points a·bⁿ by steps, each the last times b (the
/// geometric sequence's own law); and e's powers, whose product adds them.
pub fn exponential_function_form() -> Form {
    let f = Build::<Pure>::new();
    let c = f.slider(START, C);
    let b = f.slider(BASE, B);
    let x0 = f.slider(FIRST, X0);
    let d = f.slider(STEP, D);
    let two = f.number(2.);
    let bx0 = f.named(to_the_rational(&f, b, two * x0, two), BX0);
    let y0 = f.named(c * bx0, Y0);
    let bx1 = to_the_rational(&f, b, two * (x0 + d), two);
    f.join(bx1, bx0);
    let y1 = f.named(c * bx1, Y1);
    f.named(y1 / y0, RATIO);
    // a·bⁿ by steps, n = 4: each the last times b.
    f.named(term(&f, c, b, f.number(4.)), STEPS);
    let ea = f.named(f.exp(x0), EA);
    let eb = f.named(f.exp(d), EB);
    f.named(ea * eb, EAB);
    f.root(y0);
    f.finish()
}

/// y at `x`, from the form (its first x set to `x`).
fn y_at(run: &Run, x: f64) -> f64 {
    value_of(run, &values_with(run, 2, x), Y0.name)
}

/// The ratio over a step against b^Δ, wherever the step is taken; the point at x against
/// a·b^x; four steps of times b against a·b⁴; and e's powers multiplied against e^(x + Δ).
fn ef_rows(run: &Run) -> Vec<Observable> {
    let (c, b, x0, d) = (
        run.slider(START).value(),
        run.slider(BASE).value(),
        run.slider(FIRST).value(),
        run.slider(STEP).value(),
    );
    vec![
        Row::new("y(x + Δ) over y(x)", run.q(RATIO))
            .against(given(b.powf(d)))
            .row(),
        // The point at x, read off the graph (the graph's own law).
        Row::new("y(x)", given::<Pure>(point_of(|x| y_at(run, x), x0).1))
            .against(given(c * b.powf(x0)))
            .row(),
        Row::new("a·b^4 by steps", run.q(STEPS))
            .against(given(c * b.powi(4)))
            .row(),
        Row::new("e^x·e^Δ", run.q(EAB))
            .against(given((x0 + d).exp()))
            .row(),
    ]
}

const XS: (f64, f64) = (-3., 4.);

fn top(run: &Run) -> f64 {
    let (c, b) = (run.get_param(0), run.get_param(1));
    (c * b.powf(XS.1)).max(c * b.powf(XS.0)).clamp(2., 250.)
}

/// The graph paper: 0 to [`top`] up.
fn frame(run: &Run) -> Frame {
    Frame::in_box([0.12, 0.14], [1.48, 0.86], XS, (0., top(run)))
}

fn g(run: &Run, p: [f64; 2]) -> [f32; 2] {
    held_on(&frame(run), p)
}

fn ef_draw(run: &Run, stage: &mut Stage) {
    let fr = frame(run);
    paper(stage, &fr);
    let pts = crate::curve(XS.0, XS.1, 140, |x| y_at(run, x));
    fr.curve(stage, &pts, 0.0035, ink::VIOLET, 0.95);
    // The whole-number points, each the last times b.
    for n in (XS.0 as i32)..=(XS.1 as i32) {
        let x = f64::from(n);
        stage.disc(g(run, [x, y_at(run, x)]), 0.007, ink::DIM, 0.9, 0.);
        stage.tag(
            [g(run, [x, 0.])[0], fr.max[1] - 0.02],
            format!("{n}"),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    // Steps of Δ from x, each from the form: every one multiplies y by the same factor.
    let (x0, d) = (run.get_param(2), run.get_param(3));
    let mut last: Option<(f64, f64)> = None;
    for j in 0..4 {
        let x = x0 + d * f64::from(j);
        let y = y_at(run, x);
        let p = g(run, [x, y]);
        stage.line(g(run, [x, 0.]), p, 0.003, ink::GOLD, 0.8, 0.2);
        stage.disc(p, 0.011, ink::GOLD, 1., 0.6);
        if let Some((_, py)) = last
            && py != 0.
        {
            stage.tag(
                [p[0] + 0.01, p[1] - 0.025],
                format!("×{}", crate::short(y / py)),
                ink::INK,
                Anchor::Start,
            );
        }
        last = Some((x, y));
    }
}

fn ef_plot(run: &Run) -> Plot {
    let (c, b) = (run.get_param(0), run.get_param(1));
    let measured: Vec<[f64; 2]> = (0..=14)
        .map(|i| {
            let x = XS.0 + 0.5 * f64::from(i);
            [x, y_at(run, x)]
        })
        .collect();
    Plot {
        x: Axis::new("x", XS.0, XS.1),
        y: Axis::new("y", 0., top(run)),
        series: vec![
            Series::measured("a·b^x", Trace::Dots, measured, ink::VIOLET),
            Series::law("by hand", XS.0, XS.1, 80, |x| c * b.powf(x)),
        ],
    }
}

fn ef_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x0, d) = (run.get_param(2), run.get_param(3));
    let (y0, y1) = (run.get("y(x)"), run.get("y(x + Δ)"));
    algebra::places(
        run,
        &[
            Y0.at(g(run, [x0, y0])),
            Y1.at(g(run, [x0 + d, y1])),
            BX0.at(g(run, [x0, y0 / 2.])),
            RATIO.at(g(run, [x0 + d / 2., (y0 + y1) / 2.])),
            STEPS.at(g(run, [4., y_at(run, 4.)])),
            C.at(g(run, [0., run.get_param(0)])),
        ],
    )
}

pub static EXPONENTIAL_FUNCTION_SPEC: Spec = Spec::new(
    exponential_function_form,
    ef_rows,
    ef_draw,
    ef_plot,
    ef_places,
);

pub const EXPONENTIAL_FUNCTION: Lens = Lens {
    formula: Some("exponential-function"),
    params: EF_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("exponential-function", |_| {
        formed(&EXPONENTIAL_FUNCTION_SPEC, EF_PARAMS)
    })
};

/// The exponential function's own law: eˣ, as a part of another lens's form, marked there as this lens.
pub fn exp_of<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    x: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("exponential-function", "e to the x", 1., || b.exp(x))
}

static LAW: crate::law::Law = crate::law::Law::new("exponential-function");

/// The exponential function's own law: eˣ, as a law called.
pub fn exp(x: f64) -> f64 {
    LAW.gives(x.exp())
}

/// [`exp_of`], called once ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    exp_of(&b, b.number(0.5));
    b.finish()
}
