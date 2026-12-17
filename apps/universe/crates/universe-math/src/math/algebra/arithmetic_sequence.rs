use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::algebra::spread_out;
use crate::math::number::{caption, clock, formed, given, plus_in, whole};
use crate::units::count::{Steps, Terms};
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the difference, the first term, and how many steps.
const DIFF: Slider<Pure> = Slider::new(0, Range::new("difference", 0., 3., 1.).sym("d"));
const FIRST: Slider<Pure> = Slider::new(1, Range::new("first term", 1., 8., 1.).sym("a_1"));
const STEPS: Slider<Steps> = Slider::new(2, Range::new("steps", 2., 15., 9.).whole().sym("n"));

pub(crate) const ARITH_PARAMS: &[Param] = &[DIFF.param, FIRST.param, STEPS.param];

/// The letters of the form.
const D: Letter<Pure> = Letter::new("d");
const A1: Letter<Pure> = Letter::new("a₁");
const N: Letter<Steps> = Letter::new("n");
const XN: Letter<Pure> = Letter::new("x(n)");
const NEXT: Letter<Pure> = Letter::new("x(n+1)");
const XK: Letter<Pure> = Letter::new("x(k)");
const X: Letter<Pure> = Letter::new("x");

/// The most steps the picture has room for.
const MOST: usize = 15;

/// An arithmetic sequence as a form: x(n+1) = x(n) + d, taken n times from a₁, the same
/// difference added each step (addition's own law); and the k-th term as an expression in k, a₁ + (k − 1)·d with
/// d·(k − 1) multiplied out (the expressions' own law).
pub fn arithmetic_sequence_form() -> Form {
    let f = Build::<Pure>::new();
    let d = f.slider(DIFF, D);
    let a = f.slider(FIRST, A1);
    let n = f.constant_as(0., N);
    let xn = f.prev(XN);
    let next = f.named(plus_in(&f, xn, d), NEXT);
    f.named(kth(&f, a, d, f.index()), XK);
    let x = f.named(f.iterate(n, next, a), X);
    f.root(x);
    f.finish()
}

/// The k-th term, a₁ + (k − 1)·d, d·(k − 1) multiplied out (the expressions' own law).
fn kth<'b, T: Unit>(
    f: &'b Build<T>,
    first: N<'b, One>,
    d: N<'b, One>,
    k: N<'b, One>,
) -> N<'b, One> {
    first + spread_out(f, d, k, f.number(-1.))
}

/// The arithmetic sequence's own law, as a part of another lens's form: its `k`-th term,
/// `first` + (k − 1)·`d`, marked there as this lens.
pub fn kth_term<'b, T: Unit>(
    f: &'b Build<T>,
    first: N<'b, One>,
    d: N<'b, One>,
    k: N<'b, One>,
) -> N<'b, One> {
    f.part("arithmetic-sequence", "the k-th term", 0., || {
        kth(f, first, d, k)
    })
}

/// [`kth_term`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    kth_term(&f, f.number(1.), f.number(2.), f.number(3.));
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("arithmetic-sequence");

/// The arithmetic sequence's own law, as a law called: its `k`-th term, first + (k − 1)·d.
pub fn kth_term_of(first: f64, d: f64, k: u32) -> f64 {
    LAW.gives(first + d * f64::from(k.max(1) - 1))
}

/// Each term so far, from the first, as the form adds them.
fn terms(run: &Run) -> Vec<f64> {
    let at = run.at_here(&[], [0.; 3]);
    let Some(xk) = run.form.named("x(k)") else {
        return Vec::new();
    };
    let n = whole(run.get("n"), MOST);
    run.form.terms_of(xk, &at, 1..=n + 1)
}

/// The last term the steps reach against a₁ + n·d, and their sum against Gauss's pairing:
/// the first with the last, n + 1 times over, is twice the sum.
fn arith_rows(run: &Run) -> Vec<Observable> {
    let (d, a) = (run.slider(DIFF), run.slider(FIRST));
    let n = run.q(N);
    // n steps of d: a count of steps times a plain number is a plain number.
    let last = a + d * n.value();
    let terms = n.value() + 1.;
    let sum = (a + last) * (terms / 2.);
    vec![
        Row::new("the last term", run.q(X)).against(last).row(),
        Row::new(
            "their sum",
            given::<Pure>(self::terms(run).iter().sum::<f64>()),
        )
        .against(sum)
        .row(),
        Row::new("terms", given::<Terms>(terms)).row(),
        Row::new("last less the one before", run.q(NEXT) - run.q(XN)).row(),
    ]
}

/// The bars' floor, the stage height a unit of value takes, and a bar's width.
const FLOOR: f32 = 0.88;
const LEFT: f32 = 0.2;
const WIDTH: f32 = 1.2;

fn scale(run: &Run) -> f32 {
    let (d, a) = (run.get_param(0), run.get_param(1));
    let most = run.get_param(2);
    // The tallest the paired rectangle gets: the first and the last at the most steps.
    0.64 / (2. * a + most * d).max(1.) as f32
}

fn bar_w(run: &Run) -> f32 {
    WIDTH / (run.get_param(2) + 1.).max(2.) as f32
}

fn arith_draw(run: &Run, stage: &mut Stage) {
    let t = terms(run);
    let (u, w) = (scale(run), bar_w(run));
    let count = t.len();
    for (i, v) in t.iter().enumerate() {
        let x = LEFT + i as f32 * w;
        let newest = i + 1 == count;
        let h = u * *v as f32;
        stage.rect(
            [x + w * 0.08, FLOOR - h],
            [x + w * 0.92, FLOOR],
            0.004,
            ink::VIOLET,
            if newest { 1. } else { 0.75 },
            if newest { 0.9 } else { 0.2 },
        );
        // The same terms again, the last first, stood on top: each column first plus last.
        if let Some(back) = t.get(count - 1 - i) {
            let top = FLOOR - h - u * *back as f32;
            stage.rect(
                [x + w * 0.08, top],
                [x + w * 0.92, FLOOR - h],
                0.003,
                ink::GOLD,
                0.45,
                0.,
            );
        }
    }
    if let (Some(first), Some(last)) = (t.first(), t.last()) {
        let height = u * (first + last) as f32;
        let right = LEFT + count as f32 * w;
        crate::kit::outline(
            stage,
            [LEFT, FLOOR - height],
            [right, FLOOR],
            0.0025,
            ink::MUTED,
            0.8,
        );
        stage.tag(
            [right + 0.02, FLOOR - height],
            crate::short(first + last),
            ink::MUTED,
            Anchor::Start,
        );
    }
    stage.line(
        [LEFT, FLOOR],
        [LEFT + WIDTH, FLOOR],
        0.002,
        ink::WALL,
        1.,
        0.,
    );
    caption(
        stage,
        [LEFT, 0.14],
        format!(
            "{} terms, sum {}",
            count,
            crate::short(terms(run).iter().sum::<f64>())
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn arith_plot(run: &Run) -> Plot {
    let pts: Vec<[f64; 2]> = terms(run)
        .iter()
        .enumerate()
        .map(|(i, t)| [i as f64 + 1., *t])
        .collect();
    let (d, a, most) = (run.get_param(0), run.get_param(1), run.get_param(2));
    Plot {
        x: Axis::new("term", 0., most + 1.5),
        y: Axis::new("value", 0., (a + most * d) * 1.1 + 0.5),
        series: vec![
            Series::measured("terms", Trace::Dots, pts, ink::VIOLET),
            Series::theory(
                "the first, then d more each term",
                Trace::Line,
                vec![[1., a], [most + 1., a + most * d]],
            ),
        ],
    }
}

fn arith_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let t = terms(run);
    let (u, w) = (scale(run), bar_w(run));
    let top = |i: usize| {
        let v = t.get(i).copied().unwrap_or(0.);
        [LEFT + (i as f32 + 0.5) * w, FLOOR - u * v as f32]
    };
    let last = t.len().saturating_sub(1);
    algebra::places(
        run,
        &[
            NEXT.at(top(last)),
            XN.at(top(last.saturating_sub(1))),
            D.at({
                let p = top(last);
                [p[0], p[1] + 0.02]
            }),
            A1.at(top(0)),
            X.at([top(last)[0], FLOOR - 0.02]),
        ],
    )
}

pub static ARITHMETIC_SEQUENCE_SPEC: Spec = Spec {
    after: Some(|run| clock(run, run.slider(STEPS).value())),
    ..Spec::new(
        arithmetic_sequence_form,
        arith_rows,
        arith_draw,
        arith_plot,
        arith_places,
    )
};

pub const ARITHMETIC_SEQUENCE: Lens = Lens {
    formula: Some("arithmetic-sequence"),
    params: ARITH_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("From the first term"),
    ..crate::math::spine::lens_of("arithmetic-sequence", |_| {
        formed(&ARITHMETIC_SEQUENCE_SPEC, ARITH_PARAMS)
    })
};
