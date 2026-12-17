use super::{clock, formed, once_made, steps, whole};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::units::count::{Pieces, Steps};
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The slider: how far to count, in pieces.
const UPTO: Slider<Pieces> = Slider::new(0, Range::new("count to", 1., 20., 10.).whole().sym("N"));

pub(crate) const COUNT_PARAMS: &[Param] = &[UPTO.param];

/// The letters of the form: the steps taken, the count before and after a step, the count.
const N: Letter<Steps> = Letter::new("n");
const XN: Letter<Pieces> = Letter::new("x(n)");
const NEXT: Letter<Pieces> = Letter::new("x(n+1)");
const COUNT: Letter<Pieces> = Letter::new("count");

/// One more than `x`: the count's one step.
fn more<'b, T: Unit>(b: &'b Build<T>, x: N<'b, One>) -> N<'b, One> {
    x + b.number(1.)
}

/// Counting's own law, as a part of another lens's form: one more than `x`, marked there as
/// this lens (taken away, it is 0).
pub fn one_more<'b, T: Unit>(b: &'b Build<T>, x: N<'b, One>) -> N<'b, One> {
    b.part("counting", "one more", 0., || more(b, x))
}

/// One more, `k` times from 0, each step's x read as `step`: the step and the count.
fn up<'b, T: Unit, U: Unit<D = One>>(
    b: &'b Build<T>,
    k: N<'b, One>,
    step: Letter<U>,
) -> (N<'b, One>, N<'b, One>) {
    let xn = b.prev(step);
    let next = more(b, xn);
    (next, b.iterate(k, next, b.number(0.)))
}

/// Counting's own law, as a part of another lens's form: `k` (a whole number; another is
/// rounded) counted from 0, one more at a time, marked there as this lens (taken away, it
/// is 0).
pub fn count_of<'b, T: Unit>(b: &'b Build<T>, k: N<'b, One>) -> N<'b, One> {
    b.part("counting", "counted", 0., || {
        up(b, k, Letter::<Pure>::new("x(n)")).1
    })
}

/// [`one_more`] and [`count_of`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    one_more(&b, b.number(3.));
    count_of(&b, b.number(4.));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("counting");

/// Counting's own law, as a law called: one more, `n` times from 0.
pub fn count_up(n: u32) -> f64 {
    LAW.gives((0..n).fold(0., |x, _| x + 1.))
}

/// Counting as a form: x(n+1) = x(n) + 1, taken n times from 0.
pub fn counting_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.constant_as(0., N);
    let (next, x) = up(&b, n, XN);
    let next = b.named(next, NEXT);
    b.term(next, "one more");
    let x = b.named(x, COUNT);
    b.root(x);
    b.finish()
}

/// The count as one more each step has made it so far, against N: the two meet at the last
/// step.
fn count_rows(run: &Run) -> Vec<Observable> {
    vec![
        once_made(
            Row::new("count", run.q(COUNT))
                .against(run.slider(UPTO))
                .row(),
            run,
            N.name,
            run.slider(UPTO).value(),
        ),
        Row::new("steps taken", run.q(N)).row(),
    ]
}

/// Slot `i`'s place: rows of ten.
fn slot(i: usize) -> [f32; 2] {
    [0.3 + (i % 10) as f32 * 0.11, 0.38 + (i / 10) as f32 * 0.24]
}

fn count_draw(run: &Run, stage: &mut Stage) {
    let most = whole(run.get_param(0), 20);
    let count = whole(run.get("count"), 20);
    for i in 0..most {
        let p = slot(i);
        if i < count {
            let newest = i + 1 == count;
            stage.disc(p, 0.035, ink::VIOLET, 0.95, if newest { 0.9 } else { 0.3 });
            stage.tag(
                [p[0], p[1] + 0.075],
                format!("{}", i + 1),
                if newest { ink::INK } else { ink::MUTED },
                Anchor::Middle,
            );
        } else {
            stage.ring(p, 0.035, 0.004, ink::DIM, 0.8, 0.);
        }
    }
}

fn count_plot(run: &Run) -> Plot {
    let most = run.get_param(0);
    let pts = steps(run);
    Plot {
        x: Axis::new("step", 0., most + 0.5),
        y: Axis::new("count", 0., most + 0.5),
        series: vec![
            Series::measured("count", Trace::Dots, pts, ink::VIOLET),
            Series::theory(
                "one more each step",
                Trace::Line,
                vec![[0., 0.], [most, most]],
            ),
        ],
    }
}

fn count_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let count = whole(run.get("count"), 20);
    let last = slot(count.saturating_sub(1));
    let before = slot(count.saturating_sub(2));
    algebra::places(
        run,
        &[
            NEXT.at(last),
            XN.at(before),
            COUNT.at([last[0] + 0.05, last[1] - 0.05]),
        ],
    )
}

pub static COUNTING_SPEC: Spec = Spec {
    after: Some(|run| clock(run, run.slider(UPTO).value())),
    ..Spec::new(
        counting_form,
        count_rows,
        count_draw,
        count_plot,
        count_places,
    )
};

pub const COUNTING: Lens = Lens {
    params: COUNT_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Count again"),
    ..crate::math::spine::lens_of("counting", |_| formed(&COUNTING_SPEC, COUNT_PARAMS))
};
