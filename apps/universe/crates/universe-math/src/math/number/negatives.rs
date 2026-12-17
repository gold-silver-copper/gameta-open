use super::{clock, count_on, formed, once_made, steps};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::NumberLine;
use crate::units::count::Steps;
use crate::units::{Dimension, Pure, Q, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: where it starts on the line, and how many steps back it takes.
const START: Slider<Pure> = Slider::new(0, Range::new("start", 0., 10., 3.).whole().sym("a"));
const TAKEN: Slider<Steps> = Slider::new(1, Range::new("taken away", 1., 15., 8.).whole().sym("b"));

pub(crate) const NEG_PARAMS: &[Param] = &[START.param, TAKEN.param];

/// The letters of the form: the start, the steps back so far, where it stood and stands.
const A: Letter<Pure> = Letter::new("a");
const N: Letter<Steps> = Letter::new("n");
const XN: Letter<Pure> = Letter::new("x(n)");
const NEXT: Letter<Pure> = Letter::new("x(n+1)");
const WHERE: Letter<Pure> = Letter::new("where");
const WALKED: Letter<Pure> = Letter::new("−n");

/// Each step back adds −1.
const BACK: Q<Pure> = Q::new(-1.);

/// Taking away as a form: a − b is a + (−b), the steps back counted on by a. Each step back
/// adds −1, the opposite of one more: x(n+1) = x(n) + (−1), taken n times from 0, n going up
/// to b; where it stands is −n counted on by a (addition's own law).
pub fn negatives_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(START, A);
    let n = b.constant_as(0., N);
    let xn = b.prev(XN);
    let back = opposite_of(b.number(-BACK.value()));
    let next = b.named(xn + back, NEXT);
    b.term(next, "a step back (adding −1)");
    let walked = b.named(b.iterate(n, next, b.number(0.)), WALKED);
    let x = b.named(count_on(&b, walked, a), WHERE);
    b.root(x);
    b.finish()
}

/// The opposite of `x`: as far from zero, on the other side.
fn opposite_of<D: Dimension>(x: N<'_, D>) -> N<'_, D> {
    -x
}

/// The negatives' own law, as a part of another lens's form: the opposite of `x`, −x, in
/// its unit, marked there as this lens (taken away, it is 0).
pub fn negative_of<'b, T: Unit, D: Dimension>(b: &'b Build<T>, x: N<'b, D>) -> N<'b, D> {
    b.part("negatives", "the opposite", 0., || opposite_of(x))
}

/// [`negative_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    negative_of(&b, b.number(3.));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("negatives");

/// The negatives' own law, as a law called: the opposite of `x`, a number or a quantity of
/// any unit, as far from zero on the other side.
pub fn negative<T: crate::law::Answer + std::ops::Neg<Output = T>>(x: T) -> T {
    LAW.gives(-x)
}

/// Where the steps back have brought it so far, against the law's a − b, b steps of −1: the
/// two meet at the last step.
fn neg_rows(run: &Run) -> Vec<Observable> {
    let (a, b) = (run.slider(START), run.slider(TAKEN));
    vec![
        once_made(
            Row::new("where it stands", run.q(WHERE))
                .against(a + BACK * b.value())
                .row(),
            run,
            N.name,
            b.value(),
        ),
        Row::new("steps back", run.q(N)).row(),
    ]
}

/// The line runs from −15 to 10.
const LO: f64 = -15.;
const HI: f64 = 10.;

const LINE: NumberLine = NumberLine {
    x: (0.12, 1.48),
    y: 0.62,
    span: (LO, HI),
};

fn neg_draw(run: &Run, stage: &mut Stage) {
    LINE.draw(stage, 1., 5);
    // Below zero cool, above warm.
    stage.line(LINE.at(LO), LINE.at(0.), 0.004, ink::COOL, 0.8, 0.2);
    stage.line(LINE.at(0.), LINE.at(HI), 0.004, ink::WARM, 0.8, 0.2);
    // Each step taken so far as a hop, from the run's history of where it stood.
    let hist = steps(run);
    for pair in hist.windows(2) {
        if let [p, q] = pair {
            let (x0, x1) = (LINE.at(p[1])[0], LINE.at(q[1])[0]);
            let arc: Vec<[f32; 2]> = (0..=8)
                .map(|i| {
                    let s = i as f32 / 8.;
                    let x = x0 + (x1 - x0) * s;
                    let lift = 0.09 * (1. - (2. * s - 1.).powi(2));
                    [x, LINE.y - 0.02 - lift]
                })
                .collect();
            stage.path(&arc, 0.0025, ink::GOLD, 0.7, 0.2);
        }
    }
    stage.ring(LINE.at(run.get_param(0)), 0.02, 0.003, ink::MUTED, 0.9, 0.);
    let w = run.get("where");
    let x = LINE.at(w)[0];
    stage.disc(
        [x, LINE.y],
        0.025,
        if w < 0. { ink::COOL } else { ink::WARM },
        1.,
        0.9,
    );
    stage.tag([x, LINE.y - 0.17], format!("{w}"), ink::INK, Anchor::Middle);
    stage.tag(
        [LINE.at(LO)[0], 0.86],
        "below zero",
        ink::COOL,
        Anchor::Start,
    );
    stage.tag([LINE.at(HI)[0], 0.86], "above zero", ink::WARM, Anchor::End);
}

fn neg_plot(run: &Run) -> Plot {
    let (a, b) = (run.get_param(0), run.get_param(1));
    Plot {
        x: Axis::new("steps back", 0., b + 0.5),
        y: Axis::new("where it stands", (a - b - 1.).min(-1.), a + 1.),
        series: vec![
            Series::measured("where it stands", Trace::Dots, steps(run), ink::GOLD),
            Series::theory(
                "a, less one each step",
                Trace::Line,
                vec![[0., a], [b, a - b]],
            ),
        ],
    }
}

fn neg_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let w = LINE.at(run.get("where"))[0];
    algebra::places(
        run,
        &[
            A.at(LINE.at(run.get_param(0))),
            WHERE.at([w, LINE.y - 0.17]),
            WALKED.at([LINE.at(run.get("−n"))[0], LINE.y + 0.08]),
        ],
    )
}

pub static NEGATIVES_SPEC: Spec = Spec {
    after: Some(|run| clock(run, run.slider(TAKEN).value())),
    ..Spec::new(negatives_form, neg_rows, neg_draw, neg_plot, neg_places)
};

pub const NEGATIVES: Lens = Lens {
    params: NEG_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Step back again"),
    ..crate::math::spine::lens_of("negatives", |_| formed(&NEGATIVES_SPEC, NEG_PARAMS))
};
