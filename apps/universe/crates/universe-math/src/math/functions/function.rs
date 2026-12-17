use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::math::algebra::spread_out;
use crate::math::number::{caption, formed, given, values_with};
use crate::units::Pure;
use crate::units::count::Points;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the rule's three numbers, and the input.
const STRETCH: Slider<Pure> = Slider::new(0, Range::new("stretch", -2., 2., 0.5).sym("a"));
const SHIFT: Slider<Pure> = Slider::new(1, Range::new("shift", -3., 3., 1.).sym("b"));
const ADDED: Slider<Pure> = Slider::new(2, Range::new("added", -3., 3., -2.).sym("c"));
const INPUT: Slider<Pure> = Slider::new(3, Range::new("input", -3., 3., 2.).sym("x"));

pub(crate) const FN_PARAMS: &[Param] = &[STRETCH.param, SHIFT.param, ADDED.param, INPUT.param];

/// The letters of the form.
const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const C: Letter<Pure> = Letter::new("c");
const X: Letter<Pure> = Letter::new("x");
const XB: Letter<Pure> = Letter::new("x − b");
const AXB: Letter<Pure> = Letter::new("a·x − a·b");
const TERM: Letter<Pure> = Letter::new("a·(x − b)²");
const Y: Letter<Pure> = Letter::new("f(x)");

/// A function as a form: one rule that takes any input x to one output,
/// f(x) = a·(x − b)·(x − b) + c, a·(x − b) multiplied out (the expressions' own law).
pub fn function_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(STRETCH, A);
    let b = f.slider(SHIFT, B);
    let c = f.slider(ADDED, C);
    let x = f.slider(INPUT, X);
    let xb = f.named(x - b, XB);
    let axb = f.named(spread_out(&f, a, x, -b), AXB);
    let term = f.named(axb * xb, TERM);
    let y = f.named(term + c, Y);
    f.root(y);
    f.finish()
}

static THEOREM: crate::law::Law = crate::law::Law::theorem("function");

/// The function's own law, as a theorem's code another lens runs as a check: of the
/// samples (each input `xs` with its output `ys`), the one output at the input `at`; none
/// when no sample is at `at`, or when one input is given two outputs (no function).
pub fn one_output(xs: &[f64], ys: &[f64], at: f64) -> Option<f64> {
    let same = |u: f64, v: f64| (u - v).abs() <= 1e-12 * u.abs().max(v.abs()).max(1.);
    let pairs: Vec<(f64, f64)> = xs.iter().copied().zip(ys.iter().copied()).collect();
    let one = pairs
        .iter()
        .all(|(u, y)| pairs.iter().all(|(v, z)| !same(*u, *v) || same(*y, *z)));
    let found = pairs.iter().find(|(u, _)| same(*u, at)).map(|(_, y)| *y);
    THEOREM.gives(found.filter(|_| one))
}

/// The output for input `x`, from the form.
fn output(run: &Run, x: f64) -> f64 {
    values_with(run, 3, x)
        .get(run.form.root)
        .copied()
        .unwrap_or(f64::NAN)
}

/// The inputs drawn: the whole numbers from −3 to 3.
fn inputs() -> impl Iterator<Item = f64> {
    (-3..=3).map(f64::from)
}

/// The form's output against the rule worked by hand; x − b, a step of the rule; and how many
/// other whole inputs share the output (a function may send two to one).
fn fn_rows(run: &Run) -> Vec<Observable> {
    let (a, b, c, x) = (
        run.slider(STRETCH),
        run.slider(SHIFT),
        run.slider(ADDED),
        run.slider(INPUT),
    );
    let y = run.q(Y);
    let shared = inputs()
        .filter(|u| (u - x.value()).abs() > 1e-9 && (output(run, *u) - y.value()).abs() < 1e-9)
        .count();
    let by_hand = (a * (x - b) * (x - b)).to() + c;
    // The whole inputs and x, each sent through the form: the one output at x.
    let xs: Vec<f64> = inputs().chain([x.value()]).collect();
    let ys: Vec<f64> = xs.iter().map(|u| output(run, *u)).collect();
    let one = match one_output(&xs, &ys, x.value()) {
        Some(v) => Row::new("the one output at x", given::<Pure>(v))
            .against(by_hand)
            .row(),
        None => Row::new("no one output at x", given::<Pure>(0.)).row(),
    };
    vec![
        Row::new("f(x)", y).against(by_hand).row(),
        one,
        Row::new("x − b", run.q(XB)).row(),
        Row::new(
            "other whole inputs with this output",
            given::<Points>(shared as f64),
        )
        .row(),
    ]
}

/// The inputs' line on the left, the outputs' on the right, and the outputs' range.
const IN_X: f32 = 0.35;
const OUT_X: f32 = 1.25;
const TOP: f32 = 0.2;
const BOTTOM: f32 = 0.84;

fn out_range(run: &Run) -> (f64, f64) {
    let ys: Vec<f64> = inputs()
        .chain([run.get_param(3)])
        .map(|u| output(run, u))
        .collect();
    let lo = ys.iter().copied().fold(f64::INFINITY, f64::min).min(-1.);
    let hi = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max).max(1.);
    (lo, hi)
}

fn in_y(x: f64) -> f32 {
    BOTTOM - (BOTTOM - TOP) * ((x + 3.) / 6.) as f32
}
fn out_y(run: &Run, y: f64) -> f32 {
    let (lo, hi) = out_range(run);
    BOTTOM - (BOTTOM - TOP) * ((y - lo) / (hi - lo)) as f32
}

fn fn_draw(run: &Run, stage: &mut Stage) {
    let (lo, hi) = out_range(run);
    for (x, label) in [(IN_X, "inputs"), (OUT_X, "outputs")] {
        stage.line([x, TOP], [x, BOTTOM], 0.003, ink::MUTED, 0.9, 0.);
        caption(
            stage,
            [x, TOP - 0.04],
            label.to_owned(),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    for u in inputs() {
        let y = in_y(u);
        stage.line(
            [IN_X - 0.015, y],
            [IN_X + 0.015, y],
            0.002,
            ink::MUTED,
            0.9,
            0.,
        );
        stage.tag(
            [IN_X - 0.03, y + 0.01],
            format!("{u}"),
            ink::MUTED,
            Anchor::End,
        );
    }
    for (v, end) in [(lo, BOTTOM), (hi, TOP)] {
        stage.tag(
            [OUT_X + 0.03, end + 0.01],
            crate::short(v),
            ink::MUTED,
            Anchor::Start,
        );
    }
    // Each whole input to its one output, from the form.
    for u in inputs() {
        let v = output(run, u);
        let (p, q) = ([IN_X + 0.02, in_y(u)], [OUT_X - 0.02, out_y(run, v)]);
        stage.arrow(p, q, 0.0018, ink::VIOLET, 0.5, 0.);
        stage.disc([OUT_X, out_y(run, v)], 0.008, ink::VIOLET, 0.9, 0.2);
    }
    // The slider's input, bright.
    let (x, y) = (run.get_param(3), run.get("f(x)"));
    let (p, q) = ([IN_X, in_y(x)], [OUT_X, out_y(run, y)]);
    stage.arrow(
        [p[0] + 0.02, p[1]],
        [q[0] - 0.02, q[1]],
        0.0035,
        ink::GOLD,
        1.,
        0.5,
    );
    stage.disc(p, 0.014, ink::GOLD, 1., 0.8);
    stage.disc(q, 0.014, ink::GOLD, 1., 0.8);
    stage.tag(
        [q[0] + 0.03, q[1] + 0.01],
        crate::short(y),
        ink::INK,
        Anchor::Start,
    );
    stage.tag(
        [p[0] - 0.12, p[1] + 0.01],
        crate::short(x),
        ink::INK,
        Anchor::End,
    );
}

fn fn_plot(run: &Run) -> Plot {
    let (a, b, c) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let pts: Vec<[f64; 2]> = inputs().map(|u| [u, output(run, u)]).collect();
    let law: Vec<[f64; 2]> = inputs().map(|u| [u, a * (u - b) * (u - b) + c]).collect();
    let (lo, hi) = out_range(run);
    Plot {
        x: Axis::new("input", -3.5, 3.5),
        y: Axis::new("output", lo - 0.5, hi + 0.5),
        series: vec![
            Series::measured("each input's output", Trace::Dots, pts, ink::VIOLET),
            Series::theory("by hand", Trace::Dots, law),
        ],
    }
}

fn fn_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x, y) = (run.get_param(3), run.get("f(x)"));
    let (p, q) = ([IN_X, in_y(x)], [OUT_X, out_y(run, y)]);
    algebra::places(
        run,
        &[
            X.at(p),
            Y.at(q),
            TERM.at([(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.]),
            XB.at([p[0] + 0.15, p[1] + (q[1] - p[1]) * 0.17]),
        ],
    )
}

pub static FUNCTION_SPEC: Spec = Spec::new(function_form, fn_rows, fn_draw, fn_plot, fn_places);

pub const FUNCTION: Lens = Lens {
    formula: Some("function-notation"),
    params: FN_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("function", |_| formed(&FUNCTION_SPEC, FN_PARAMS))
};
