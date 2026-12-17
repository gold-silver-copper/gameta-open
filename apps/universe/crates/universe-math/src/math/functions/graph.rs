use crate::algebra::{self, At, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::math::functions::one_output;
use crate::math::number::{formed, given, held_on, negative_of, ratio_of};
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the rule's three numbers, and the run.
const STRETCH: Slider<Pure> = Slider::new(0, Range::new("stretch", -2., 2., 0.5).sym("a"));
const SHIFT: Slider<Pure> = Slider::new(1, Range::new("shift", -3., 3., 1.).sym("b"));
const ADDED: Slider<Pure> = Slider::new(2, Range::new("added", -3., 3., -2.).sym("c"));
const RUN: Slider<Pure> = Slider::new(3, Range::new("run", 0.5, 3., 1.5).sym("Δx"));

pub(crate) const GRAPH_PARAMS: &[Param] = &[STRETCH.param, SHIFT.param, ADDED.param, RUN.param];

/// The letters of the form.
const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const C: Letter<Pure> = Letter::new("c");
const DX: Letter<Pure> = Letter::new("Δx");
const X: Letter<Pure> = Letter::new("x");
const FX: Letter<Pure> = Letter::new("f(x)");
const X2: Letter<Pure> = Letter::new("x + Δx");
const FX2: Letter<Pure> = Letter::new("f(x + Δx)");
const RISE: Letter<Pure> = Letter::new("rise");
const SLOPE: Letter<Pure> = Letter::new("rise/run");

/// Where the input starts and stops, and how fast it moves, per second.
const FROM: f64 = -4.;
const TO: f64 = 4.;
const SPEED: f64 = 1.6;

/// A graph as a form: the input x moving along its axis, each output f(x) standing above it as
/// a point (x, f(x)); and a run Δx further on, the rise f(x + Δx) − f(x), and rise over run.
pub fn graph_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(STRETCH, A);
    let b = f.slider(SHIFT, B);
    let c = f.slider(ADDED, C);
    let dx = f.slider(RUN, DX);
    let x = f.constant_as(FROM, X);
    let fx = f.named(value_of(a, b, c, x), FX);
    let x2 = f.named(x + dx, X2);
    let fx2 = f.named(value_of(a, b, c, x2), FX2);
    // The rise: the second output less the first (adding its negative).
    let rise = f.named(fx2 + negative_of(&f, fx), RISE);
    f.named(ratio_of(&f, rise, dx), SLOPE);
    f.root(fx);
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("graph");

/// The graph's own law, as a law called: the point (x, f(x)) of `f`'s graph above `x`.
pub fn point_of(f: impl Fn(f64) -> f64, x: f64) -> (f64, f64) {
    LAW.gives((x, f(x)))
}

/// The graph's own law, as a law called: the rise of `f`'s graph over a run `dx` from `x`,
/// divided by the run, (f(x + Δx) − f(x))/Δx.
pub fn rise_over_run(f: impl Fn(f64) -> f64, x: f64, dx: f64) -> f64 {
    LAW.gives((f(x + dx) - f(x)) / dx)
}

/// a·(x − b)·(x − b) + c, made of the form's nodes.
fn value_of<'b>(a: N<'b, One>, b: N<'b, One>, c: N<'b, One>, x: N<'b, One>) -> N<'b, One> {
    let xb = x - b;
    a * (xb * xb) + c
}

/// The input moves along, then holds at the end.
fn graph_after(run: &mut Run) {
    // To a millionth, so the run that stops at the end stops exactly there.
    let x = ((FROM + run.t() * SPEED) * 1e6).round() / 1e6;
    let x = x.min(TO);
    if (run.get("x") - x).abs() > 1e-12 {
        run.set_const("x", x);
    }
}

fn law(run: &Run, x: f64) -> f64 {
    let (a, b, c) = (run.get_param(0), run.get_param(1), run.get_param(2));
    a * (x - b) * (x - b) + c
}

/// The outputs the input passes, and the rise; rise over run against a(2(x − b) + Δx), the
/// difference of the rule multiplied out and divided by hand.
fn graph_rows(run: &Run) -> Vec<Observable> {
    let (a, b, dx) = (run.slider(STRETCH), run.slider(SHIFT), run.slider(RUN));
    let x = run.q(X);
    // The inputs passed so far, a whole step apart, and x: each with its output from the
    // form, the function's one output at x (its theorem's code) against the rule by hand.
    let xs: Vec<f64> = (0..)
        .map(|k| FROM + f64::from(k))
        .take_while(|u| *u < x.value())
        .chain([x.value()])
        .collect();
    let ys: Vec<f64> = xs.iter().map(|u| f_at(run, *u)).collect();
    let one = match one_output(&xs, &ys, x.value()) {
        Some(v) => Row::new("the one output at x", given::<Pure>(v))
            .against(given::<Pure>(law(run, x.value())))
            .checks("function")
            .row(),
        None => Row::new("no one output at x", given::<Pure>(0.)).row(),
    };
    // The point above x, read off the graph by its own law.
    let (_, y) = point_of(|u| f_at(run, u), x.value());
    vec![
        Row::new("f(x)", given::<Pure>(y)).row(),
        one,
        Row::new("rise", run.q(RISE)).row(),
        // a((x + Δx − b)² − (x − b)²)/Δx, multiplied out.
        Row::new("rise/run", run.q(SLOPE))
            .against((a * ((x - b) * 2. + dx)).to())
            .row(),
        Row::new("x", x).row(),
    ]
}

/// The output at `x`, from the form (its moving input set to `x`).
fn f_at(run: &Run, x: f64) -> f64 {
    let mut f = run.form.clone();
    if let Some(node) = f.named("x").and_then(|i| f.nodes.get_mut(i)) {
        node.op = crate::algebra::Op::Const(x);
    }
    let at: At = run.at_here(&[], [0.; 3]);
    f.named("f(x)")
        .and_then(|i| f.eval(&at).get(i).copied())
        .unwrap_or(f64::NAN)
}

const XS: (f64, f64) = (-5., 5.);
const YS: (f64, f64) = (-8., 8.);
const BOX: Frame = Frame::in_box([0.12, 0.14], [1.48, 0.86], XS, YS);

fn g(p: [f64; 2]) -> [f32; 2] {
    held_on(&BOX, p)
}

fn graph_draw(run: &Run, stage: &mut Stage) {
    // The axes, every whole number ticked; the four quarters by their signs.
    super::ticked_axes(stage, &BOX, 4);
    for v in (-4..=4).filter(|v| *v != 0) {
        let p = g([f64::from(v), 0.]);
        let label = format!("{v}");
        stage.tag([p[0], p[1] + 0.04], label, ink::DIM, Anchor::Middle);
    }
    for v in (-8..=8).step_by(2) {
        let p = g([0., f64::from(v)]);
        stage.line(
            [p[0] - 0.01, p[1]],
            [p[0] + 0.01, p[1]],
            0.002,
            ink::MUTED,
            0.9,
            0.,
        );
        if v != 0 {
            stage.tag(
                [p[0] - 0.02, p[1] + 0.01],
                format!("{v}"),
                ink::DIM,
                Anchor::End,
            );
        }
    }
    for (q, (sx, sy)) in [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)]
        .into_iter()
        .enumerate()
    {
        let p = g([sx * 4.2, sy * 7.]);
        let text = ["(+, +)", "(−, +)", "(−, −)", "(+, −)"]
            .get(q)
            .copied()
            .unwrap_or("");
        stage.tag(p, text, ink::DIM, Anchor::Middle);
    }
    // Every output so far as a point above its input: the graph drawn as x moves.
    let x = run.get("x");
    let trail: Vec<[f64; 2]> = (0..=200)
        .map(|i| FROM + (TO - FROM) * f64::from(i) / 200.)
        .filter(|u| *u <= x + 1e-9)
        .map(|u| [u, f_at(run, u)])
        .collect();
    BOX.curve(stage, &trail, 0.003, ink::VIOLET, 0.9);
    let y = run.get("f(x)");
    let (dx, rise) = (run.get_param(3), run.get("rise"));
    let p = g([x, y]);
    stage.line(g([x, 0.]), p, 0.0015, ink::DIM, 0.9, 0.);
    // Rise over run: across Δx, then up (or down) by the rise.
    let corner = g([x + dx, y]);
    let tip = g([x + dx, y + rise]);
    stage.line(p, corner, 0.003, ink::GOLD, 0.95, 0.2);
    stage.line(corner, tip, 0.003, ink::GREEN, 0.95, 0.2);
    stage.line(p, tip, 0.0015, ink::INK, 0.6, 0.);
    stage.tag(
        [(p[0] + corner[0]) / 2., p[1] + 0.035],
        format!("run {}", crate::short(dx)),
        ink::GOLD,
        Anchor::Middle,
    );
    stage.tag(
        [corner[0] + 0.015, (corner[1] + tip[1]) / 2.],
        format!("rise {}", crate::short(rise)),
        ink::GREEN,
        Anchor::Start,
    );
    stage.disc(p, 0.014, ink::GOLD, 1., 0.9);
    stage.tag(
        [p[0] - 0.02, p[1] - 0.03],
        format!("({}, {})", crate::short(x), crate::short(y)),
        ink::INK,
        Anchor::End,
    );
}

fn graph_plot(run: &Run) -> Plot {
    let x = run.get("x");
    let trail = crate::curve(FROM, x.max(FROM + 1e-6), 80, |u| f_at(run, u));
    Plot {
        x: Axis::new("x", XS.0, XS.1),
        y: Axis::new("f(x)", YS.0, YS.1),
        series: vec![
            Series::measured("points so far", Trace::Line, trail, ink::VIOLET),
            Series::law("by hand", FROM, TO, 80, |u| law(run, u)),
        ],
    }
}

fn graph_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = run.get("x");
    let y = run.get("f(x)");
    let (dx, rise) = (run.get_param(3), run.get("rise"));
    algebra::places(
        run,
        &[
            FX.at(g([x, y])),
            X.at(g([x, 0.])),
            RISE.at(g([x + dx, y + rise / 2.])),
            SLOPE.at(g([x + dx / 2., y + rise / 2.])),
            FX2.at(g([x + dx, y + rise])),
            X2.at(g([x + dx, 0.])),
        ],
    )
}

pub static GRAPH_SPEC: Spec = Spec {
    after: Some(graph_after),
    ..Spec::new(graph_form, graph_rows, graph_draw, graph_plot, graph_places)
};

pub const GRAPH: Lens = Lens {
    formula: Some("average-rate-of-change"),
    params: GRAPH_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Draw again"),
    ..crate::math::spine::lens_of("graph", |_| formed(&GRAPH_SPEC, GRAPH_PARAMS))
};
