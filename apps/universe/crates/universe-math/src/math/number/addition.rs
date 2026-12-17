use super::{clock, formed, once_made, steps, whole};
use super::{count_up, one_more};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::units::count::Pieces;
use crate::units::{Dimension, One, Q, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the two piles, counted in pieces.
const FIRST: Slider<Pieces> =
    Slider::new(0, Range::new("first pile", 0., 10., 3.).whole().sym("a"));
const SECOND: Slider<Pieces> =
    Slider::new(1, Range::new("second pile", 1., 10., 4.).whole().sym("b"));

pub(crate) const ADD_PARAMS: &[Param] = &[FIRST.param, SECOND.param];

/// The letters of the form: the first pile, the pieces moved across so far, the pile before
/// and after a step, and the joined pile.
const A: Letter<Pieces> = Letter::new("a");
const N: Letter<Pieces> = Letter::new("n");
const XN: Letter<Pieces> = Letter::new("x(n)");
const NEXT: Letter<Pieces> = Letter::new("x(n+1)");
const SUM: Letter<Pieces> = Letter::new("sum");

/// Addition as a form: a + b is counting on from a, one more b times:
/// x(n+1) = x(n) + 1, taken n times from a, n going up to b.
pub fn addition_form() -> Form {
    let b = Build::<crate::units::Pure>::new();
    let a = b.slider(FIRST, A);
    let n = b.constant_as(0., N);
    let (next, x) = on(&b, a, n, XN);
    b.named(next, NEXT);
    let x = b.named(x, SUM);
    b.root(x);
    b.finish()
}

/// Counting on from `a`, one more (counting's own law) `k` times, each step's x read as
/// `step`: the step and where it ends.
fn on<'b, T: Unit, U: Unit<D = One>>(
    b: &'b Build<T>,
    a: N<'b, One>,
    k: N<'b, One>,
    step: Letter<U>,
) -> (N<'b, One>, N<'b, One>) {
    let xn = b.prev(step);
    let next = one_more(b, xn);
    (next, b.iterate(k, next, a))
}

/// Addition's own law, as a part of another lens's form: `a` counted on by `k` (a whole
/// number), one more at a time, marked there as this lens (taken away, it is 0).
pub fn count_on<'b, T: Unit>(b: &'b Build<T>, a: N<'b, One>, k: N<'b, One>) -> N<'b, One> {
    let x = b.part("addition", "counted on", 0., || {
        on(b, a, k, Letter::<crate::units::Pure>::new("x(n)")).1
    });
    b.write_as(x, algebra::Op::Sum, &[a.id, k.id]);
    x
}

/// Addition's own law on real quantities of one kind, as a part of another lens's form: `x`
/// and `y` joined, x + y, marked there as this lens (taken away, it is 0). For two whole
/// numbers it is [`count_on`]'s answer; it joins any two lengths, energies or charges.
pub fn plus_in<'b, T: Unit, D: Dimension>(b: &'b Build<T>, x: N<'b, D>, y: N<'b, D>) -> N<'b, D> {
    b.part("addition", "the sum", 0., || x + y)
}

/// [`count_on`] and [`plus_in`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<crate::units::Pure>::new();
    count_on(&b, b.number(3.), b.number(4.));
    plus_in(&b, b.number(3.), b.number(4.));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("addition");

/// Addition's own law, as a law called: `a` counted on by `k`, one more (counting's own law,
/// counted from 0 to `k`) at a time.
pub fn counted_on(a: f64, k: u32) -> f64 {
    LAW.gives(a + count_up(k))
}

/// Addition's own law on real quantities of one kind, as a law called: `a` and `b` joined,
/// a + b. For whole numbers it is counting on ([`counted_on`]); a length and a time do not
/// join (it does not compile).
pub fn plus<U: Unit>(a: Q<U>, b: Q<U>) -> Q<U> {
    LAW.gives(a + b)
}

/// The joined pile as counting on has made it so far, against the law's a + b: the two meet
/// when every piece of the second pile has moved across.
fn add_rows(run: &Run) -> Vec<Observable> {
    let (a, b, n) = (run.slider(FIRST), run.slider(SECOND), run.q(N));
    vec![
        once_made(
            Row::new("joined pile", run.q(SUM)).against(a + b).row(),
            run,
            N.name,
            b.value(),
        ),
        Row::new("moved across", n).row(),
        Row::new("left to move", b - n).row(),
    ]
}

/// The joined row's place `i`, and the second pile's place `i`.
fn top(i: usize) -> [f32; 2] {
    [0.2 + i as f32 * 0.062, 0.36]
}
fn bottom(i: usize) -> [f32; 2] {
    [0.2 + i as f32 * 0.062, 0.7]
}

fn add_draw(run: &Run, stage: &mut Stage) {
    let a = whole(run.get_param(0), 10);
    let b = whole(run.get_param(1), 10);
    let n = whole(run.get("n"), b);
    let sum = whole(run.get("sum"), 20);
    for i in 0..sum {
        let c = if i < a { ink::VIOLET } else { ink::GOLD };
        stage.disc(top(i), 0.024, c, 0.95, if i + 1 == sum { 0.9 } else { 0.3 });
        stage.tag(
            [top(i)[0], top(i)[1] - 0.055],
            format!("{}", i + 1),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    for i in n..b {
        stage.disc(bottom(i), 0.024, ink::GOLD, 0.9, 0.3);
    }
    if n > 0 && n <= b {
        let from = bottom(n - 1);
        let to = top(sum.saturating_sub(1));
        stage.arrow(
            [from[0], from[1] - 0.04],
            [to[0], to[1] + 0.04],
            0.003,
            ink::GOLD,
            0.7,
            0.3,
        );
    }
    stage.line([0.17, 0.52], [1.45, 0.52], 0.0015, ink::WALL, 1., 0.);
    stage.tag([0.17, 0.2], "a + b", ink::MUTED, Anchor::Start);
    stage.tag([0.17, 0.83], "b", ink::MUTED, Anchor::Start);
}

fn add_plot(run: &Run) -> Plot {
    let (a, b) = (run.get_param(0), run.get_param(1));
    Plot {
        x: Axis::new("moved across", 0., b + 0.5),
        y: Axis::new("joined pile", 0., a + b + 1.),
        series: vec![
            Series::measured("joined pile", Trace::Dots, steps(run), ink::GOLD),
            Series::theory(
                "a, then one more each step",
                Trace::Line,
                vec![[0., a], [b, a + b]],
            ),
        ],
    }
}

fn add_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let sum = whole(run.get("sum"), 20);
    let b = whole(run.get_param(1), 10);
    let n = whole(run.get("n"), b);
    algebra::places(
        run,
        &[
            A.at(top(0)),
            NEXT.at(top(sum.saturating_sub(1))),
            XN.at(top(sum.saturating_sub(2))),
            N.at(bottom(n.saturating_sub(1))),
            SUM.at([top(sum.saturating_sub(1))[0] + 0.05, 0.3]),
        ],
    )
}

pub static ADDITION_SPEC: Spec = Spec {
    after: Some(|run| clock(run, run.slider(SECOND).value())),
    ..Spec::new(addition_form, add_rows, add_draw, add_plot, add_places)
};

pub const ADDITION: Lens = Lens {
    params: ADD_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Join again"),
    ..crate::math::spine::lens_of("addition", |_| formed(&ADDITION_SPEC, ADD_PARAMS))
};
