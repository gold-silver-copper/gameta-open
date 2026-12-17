use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::math::number::{at_x, formed, given, held_on, negative_of, one_part, paper};
use crate::units::{Dimension, One, Per, Pure, Times, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the line's slope and intercept, and the right-hand side.
const SLOPE: Slider<Pure> = Slider::new(0, Range::new("slope", 0.5, 5., 2.).sym("a"));
const INTERCEPT: Slider<Pure> = Slider::new(1, Range::new("intercept", -5., 5., 3.).sym("b"));
const RIGHT: Slider<Pure> = Slider::new(2, Range::new("right-hand side", -10., 10., 9.).sym("c"));

pub(crate) const LIN_PARAMS: &[Param] = &[SLOPE.param, INTERCEPT.param, RIGHT.param];

/// The letters of the form.
const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const C: Letter<Pure> = Letter::new("c");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");
const CB: Letter<Pure> = Letter::new("c − b");
const INV: Letter<Pure> = Letter::new("1/a");
const ANSWER: Letter<Pure> = Letter::new("answer");

/// A linear equation as a form: the line y = a·x + b, and its answer to y = c undone a step
/// at a time: take b from both sides (adding −b), then divide both sides by a (times 1/a).
pub fn linear_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(SLOPE, A);
    let b = f.slider(INTERCEPT, B);
    let c = f.slider(RIGHT, C);
    let x = f.named(f.axis::<Pure>(0), X);
    f.named(a * x + b, Y);
    let (cb, inv, answer) = undone(&f, a, b, c);
    f.named(cb, CB);
    f.named(inv, INV);
    let answer = f.named(answer, ANSWER);
    f.root(answer);
    f.finish()
}

/// The unit of the x that a·x + b = c undoes to: c's over a's.
pub type Undone<C, A> = <C as Times<<One as Per<A>>::Out>>::Out;

/// a·x + b = c undone a step at a time: take b from both sides (adding its negative, the
/// negatives' own law), c − b; divide both sides by a (times one part of a, the fractions'
/// own law), 1/a; and the answer (c − b)·(1/a).
#[allow(clippy::type_complexity)]
fn undone<'b, T: Unit, A, C>(
    f: &'b Build<T>,
    a: N<'b, A>,
    b: N<'b, C>,
    c: N<'b, C>,
) -> (N<'b, C>, N<'b, <One as Per<A>>::Out>, N<'b, Undone<C, A>>)
where
    A: Dimension,
    C: Dimension + Times<<One as Per<A>>::Out>,
    One: Per<A>,
{
    let cb = c + negative_of(f, b);
    let inv = one_part(f, a);
    (cb, inv, cb * inv)
}

/// The linear equation's own law, as a part of another lens's form: the x with a·x + b = c
/// (in c's unit over a's), undone a step at a time, marked there as this lens.
pub fn solve<'b, T: Unit, A, C>(
    f: &'b Build<T>,
    a: N<'b, A>,
    b: N<'b, C>,
    c: N<'b, C>,
) -> N<'b, Undone<C, A>>
where
    A: Dimension,
    C: Dimension + Times<<One as Per<A>>::Out>,
    One: Per<A>,
{
    f.part("linear-equation", "a·x + b = c, undone", 0., || {
        undone(f, a, b, c).2
    })
}

static LAW: crate::law::Law = crate::law::Law::new("linear-equation");

/// The linear equation's own law, as a law called: the x with a·x + b = c (a not 0), b taken
/// away from both sides, then both divided by a.
pub fn solved(a: f64, b: f64, c: f64) -> f64 {
    LAW.gives((c - b) / a)
}

/// [`solve`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    let (a, b, c) = (f.number(2.), f.number(3.), f.number(9.));
    solve(&f, a, b, c);
    f.finish()
}

/// The step shown: 0 the equation, 1 after taking b away, 2 after dividing by a (a step a
/// second and a half, then it holds).
fn phase(run: &Run) -> usize {
    (run.t() / 1.5).floor().clamp(0., 2.) as usize
}

/// The line's height at the form's answer against the right-hand side: the answer makes the
/// equation hold.
fn lin_rows(run: &Run) -> Vec<Observable> {
    let answer = run.q(ANSWER);
    vec![
        Row::new(
            "a·x + b at the answer",
            given(at_x(run, Y.name, answer.value())),
        )
        .against(run.slider(RIGHT))
        .row(),
        Row::new("answer x", answer).row(),
    ]
}

/// The graph's box and its range.
const GRAPH: Frame = Frame::in_box([0.86, 0.12], [1.5, 0.88], XS, (-20., 20.));
const XS: (f64, f64) = (-10., 10.);

fn to_graph(p: [f64; 2]) -> [f32; 2] {
    held_on(&GRAPH, p)
}

fn n(v: f64) -> String {
    crate::short(v)
}

fn lin_draw(run: &Run, stage: &mut Stage) {
    let (a, b, c) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let p = phase(run);
    // The steps, each from the form's numbers; the one reached so far bright.
    let lines = [
        format!("{}·x + {} = {}", n(a), n(b), n(c)),
        format!("{}·x = {}", n(a), n(run.get("c − b"))),
        format!("x = {}", n(run.get("answer"))),
    ];
    for (i, text) in lines.iter().enumerate() {
        let y = 0.25 + i as f32 * 0.22;
        let lit = i <= p;
        stage.tag(
            [0.12, y],
            text.clone(),
            if i == p {
                ink::INK
            } else if lit {
                ink::MUTED
            } else {
                ink::WALL
            },
            Anchor::Start,
        );
        if i > 0 && lit {
            stage.arrow(
                [0.16, y - 0.17],
                [0.16, y - 0.05],
                0.0025,
                ink::GOLD,
                0.8,
                0.2,
            );
        }
    }
    // The line and the level c, from the form, and where they meet.
    paper(stage, &GRAPH);
    let pts = crate::curve(XS.0, XS.1, 40, |x| at_x(run, Y.name, x));
    GRAPH.curve(stage, &pts, 0.003, ink::VIOLET, 0.95);
    stage.line(
        to_graph([XS.0, c]),
        to_graph([XS.1, c]),
        0.002,
        ink::GOLD,
        0.8,
        0.,
    );
    let answer = run.get("answer");
    if p == 2 && (XS.0..=XS.1).contains(&answer) {
        let at = to_graph([answer, at_x(run, Y.name, answer)]);
        stage.line(at, to_graph([answer, 0.]), 0.002, ink::GOLD, 0.8, 0.);
        stage.disc(at, 0.014, ink::GOLD, 1., 0.9);
    }
    stage.tag(
        [GRAPH.max[0], GRAPH.max[1] + 0.05],
        "x from −10 to 10",
        ink::MUTED,
        Anchor::End,
    );
}

fn lin_plot(run: &Run) -> Plot {
    let line = crate::curve(XS.0, XS.1, 40, |x| at_x(run, Y.name, x));
    let answer = run.get("answer");
    Plot {
        x: Axis::new("x", XS.0, XS.1),
        y: Axis::around("y", line.iter().map(|p| p[1]).chain([run.get_param(2)])),
        series: vec![
            Series::measured("a·x + b", Trace::Line, line, ink::VIOLET),
            Series::theory("c", Trace::Level, vec![[0., run.get_param(2)]]),
            Series::measured("answer", Trace::Rule, vec![[answer, 0.]], ink::GOLD),
        ],
    }
}

fn lin_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let answer = run.get("answer");
    algebra::places(
        run,
        &[
            Y.at(to_graph([XS.0 + 2., at_x(run, Y.name, XS.0 + 2.)])),
            CB.at([0.3, 0.47]),
            INV.at([0.2, 0.62]),
            ANSWER.at(to_graph([answer, at_x(run, Y.name, answer)])),
        ],
    )
}

pub static LINEAR_SPEC: Spec = Spec::new(linear_form, lin_rows, lin_draw, lin_plot, lin_places);

pub const LINEAR: Lens = Lens {
    params: LIN_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Undo again"),
    ..crate::math::spine::lens_of("linear-equation", |_| formed(&LINEAR_SPEC, LIN_PARAMS))
};
