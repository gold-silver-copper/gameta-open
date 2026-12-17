use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::math::NumberLine;
use crate::math::algebra::solve;
use crate::math::number::{at_x, caption, formed, given, held_on, less_than, paper};
use crate::units::{Dimension, One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the line's slope and intercept, and the bound it stays below.
const SLOPE: Slider<Pure> = Slider::new(0, Range::new("slope", -3., 3., 2.).sym("a"));
const INTERCEPT: Slider<Pure> = Slider::new(1, Range::new("intercept", -5., 5., 3.).sym("b"));
const BOUND: Slider<Pure> = Slider::new(2, Range::new("bound", -10., 10., 9.).sym("c"));

pub(crate) const INEQ_PARAMS: &[Param] = &[SLOPE.param, INTERCEPT.param, BOUND.param];

/// The letters of the form.
const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const C: Letter<Pure> = Letter::new("c");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("a·x + b");
const HOLDS: Letter<Pure> = Letter::new("a·x + b ≤ c");
const CB: Letter<Pure> = Letter::new("c − b");
const EDGE: Letter<Pure> = Letter::new("edge");

/// An inequality as a form: at every x, whether a·x + b ≤ c holds, [a·x + b ≤ c], not c less
/// than it (order's own law); and where it starts or stops holding, a·x + b = c solved (the
/// linear equation's own law), x = (c − b)/a.
pub fn inequalities_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(SLOPE, A);
    let b = f.slider(INTERCEPT, B);
    let c = f.slider(BOUND, C);
    let x = f.named(f.axis::<Pure>(0), X);
    let y = f.named(a * x + b, Y);
    let holds = f.named(within(&f, y, c), HOLDS);
    f.named(c - b, CB);
    f.named(solve(&f, a, b, c), EDGE);
    f.root(holds);
    f.finish()
}

/// 1 while `x` is at most `bound`, else 0: not `bound` less than `x` (order's own law).
fn within<'b, T: Unit, D: Dimension>(f: &'b Build<T>, x: N<'b, D>, bound: N<'b, D>) -> N<'b, One> {
    f.number(1.) - less_than(f, bound, x)
}

/// The inequality's own law, as a part of another lens's form: 1 while `x` is at most
/// `bound` (any one unit), else 0, marked there as this lens (taken away, it is 0).
pub fn at_most<'b, T: Unit, D: Dimension>(
    f: &'b Build<T>,
    x: N<'b, D>,
    bound: N<'b, D>,
) -> N<'b, One> {
    f.part("inequalities", "while at most", 0., || within(f, x, bound))
}

/// [`at_most`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    at_most(&f, f.number(2.), f.number(3.));
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("inequalities");

/// The inequality's own law, as a law called: 1 while `x` is at most `bound`, else 0.
pub fn at_most_of(x: f64, bound: f64) -> f64 {
    LAW.gives(if x <= bound { 1. } else { 0. })
}

/// The form's edge, and on which side of it the inequality holds against the sign of a:
/// dividing by a negative a turns it round.
fn ineq_rows(run: &Run) -> Vec<Observable> {
    let a = run.slider(SLOPE);
    let edge = run.q(EDGE);
    let mut out = Vec::new();
    if a.value() != 0. {
        out.push(Row::new("edge", edge).row());
        // It holds below the edge when a > 0, above it when a < 0.
        let below = f64::from(u8::from(a.value() > 0.));
        let e = edge.value();
        out.push(
            Row::new(
                "holds just below the edge",
                given::<Pure>(at_x(run, HOLDS.name, e - 0.5)),
            )
            .against(given(below))
            .row(),
        );
        out.push(
            Row::new(
                "holds just above the edge",
                given::<Pure>(at_x(run, HOLDS.name, e + 0.5)),
            )
            .against(given(1. - below))
            .row(),
        );
    }
    out.push(Row::new("holds at 0", given::<Pure>(at_x(run, HOLDS.name, 0.))).row());
    out
}

const XS: (f64, f64) = (-10., 10.);
const YS: (f64, f64) = (-20., 20.);
/// The graph's box, and the number line under it.
const GRAPH: Frame = Frame::in_box([0.12, 0.14], [1.48, 0.6], XS, YS);
const LINE: NumberLine = NumberLine {
    x: (0.12, 1.48),
    y: 0.72,
    span: XS,
};

fn g(p: [f64; 2]) -> [f32; 2] {
    held_on(&GRAPH, p)
}

fn ineq_draw(run: &Run, stage: &mut Stage) {
    let (a, b, c) = (run.get_param(0), run.get_param(1), run.get_param(2));
    paper(stage, &GRAPH);
    // Where it holds, from the form, sampled along x: lit under the graph and on the line.
    let n = 200;
    let xs: Vec<f64> = (0..=n)
        .map(|i| XS.0 + (XS.1 - XS.0) * f64::from(i) / f64::from(n))
        .collect();
    for pair in xs.windows(2) {
        let (Some(&p), Some(&q)) = (pair.first(), pair.last()) else {
            continue;
        };
        if at_x(run, HOLDS.name, (p + q) / 2.) > 0.5 {
            stage.line(LINE.at(p), LINE.at(q), 0.008, ink::GREEN, 0.95, 0.4);
            stage.line(
                [LINE.at(p)[0], GRAPH.max[1]],
                [LINE.at(q)[0], GRAPH.max[1]],
                0.006,
                ink::GREEN,
                0.6,
                0.2,
            );
        }
    }
    let pts: Vec<[f64; 2]> = xs.iter().map(|&x| [x, at_x(run, Y.name, x)]).collect();
    GRAPH.curve(stage, &pts, 0.003, ink::VIOLET, 0.95);
    stage.line(g([XS.0, c]), g([XS.1, c]), 0.002, ink::GOLD, 0.85, 0.);
    // The number line, and the edge as an open circle: the edge itself does not hold.
    LINE.draw(stage, 5., 1);
    let edge = run.get("edge");
    if a != 0. && (XS.0..=XS.1).contains(&edge) {
        stage.ring(LINE.at(edge), 0.016, 0.004, ink::INK, 1., 0.5);
        stage.line(g([edge, c]), LINE.at(edge), 0.0015, ink::DIM, 0.8, 0.);
    }
    // What holds, read from the form either side of the edge.
    let text = if a == 0. {
        if at_x(run, HOLDS.name, 0.) > 0.5 {
            "every x".to_owned()
        } else {
            "no x".to_owned()
        }
    } else if at_x(run, HOLDS.name, edge - 0.5) > 0.5 {
        format!("x < {}", crate::short(edge))
    } else {
        format!("x > {}", crate::short(edge))
    };
    caption(
        stage,
        [LINE.at(XS.0)[0], 0.855],
        format!(
            "{}·x + {} < {}   holds for {text}",
            crate::short(a),
            crate::short(b),
            crate::short(c)
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn ineq_plot(run: &Run) -> Plot {
    let held = crate::curve(XS.0, XS.1, 200, |x| at_x(run, HOLDS.name, x));
    let edge = run.get("edge");
    let (a, b, c) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let law = crate::curve(XS.0, XS.1, 40, |x| f64::from(u8::from(a * x + b < c)));
    Plot {
        x: Axis::new("x", XS.0, XS.1),
        y: Axis::new("holds (1 yes, 0 no)", -0.1, 1.2),
        series: vec![
            Series::measured("a·x + b ≤ c", Trace::Line, held, ink::GREEN),
            Series::theory("by hand", Trace::Dots, law),
            Series::measured("edge", Trace::Rule, vec![[edge, 0.]], ink::GOLD),
        ],
    }
}

fn ineq_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let edge = run.get("edge");
    let c = run.get_param(2);
    let x = XS.0 + 2.;
    algebra::places(
        run,
        &[
            Y.at(g([x, at_x(run, Y.name, x)])),
            C.at(g([XS.1 - 1., c])),
            EDGE.at(LINE.at(edge)),
            HOLDS.at(LINE.at(edge - 4.)),
            CB.at(g([edge, c])),
        ],
    )
}

pub static INEQUALITIES_SPEC: Spec = Spec::new(
    inequalities_form,
    ineq_rows,
    ineq_draw,
    ineq_plot,
    ineq_places,
);

pub const INEQUALITIES: Lens = Lens {
    params: INEQ_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("inequalities", |_| formed(&INEQUALITIES_SPEC, INEQ_PARAMS))
};
