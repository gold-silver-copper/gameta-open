use super::{clock, formed, once_made, steps, times, whole};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::units::count::{Factors, Pieces};
use crate::units::{One, Pure, Q, Times, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the base, and how many times it multiplies (its factors).
const BASE: Slider<Pure> = Slider::new(0, Range::new("base", 2., 4., 3.).whole().sym("b"));
const EXPONENT: Slider<Factors> =
    Slider::new(1, Range::new("exponent", 1., 5., 4.).whole().sym("n"));

pub(crate) const POW_PARAMS: &[Param] = &[BASE.param, EXPONENT.param];

/// The letters of the form: the base, the factors taken so far, and the dots before and
/// after a step.
const B: Letter<Pure> = Letter::new("b");
const N: Letter<Factors> = Letter::new("n");
const XN: Letter<Pieces> = Letter::new("x(n)");
const NEXT: Letter<Pieces> = Letter::new("x(n+1)");
const POWER_OF: Letter<Pieces> = Letter::new("b to the n");

/// The one dot a power starts from.
const ONE: Q<Pieces> = Q::new(1.);

/// Multiplying by `base` again, `n` times from 1: x(n+1) = `by`(x(n)), b·x(n), each step's
/// x read as `step`; the step and the power.
fn again<'b, T: Unit, U: Unit<D = One>>(
    b: &'b Build<T>,
    n: N<'b, One>,
    step: Letter<U>,
    by: impl FnOnce(N<'b, One>) -> N<'b, One>,
) -> (N<'b, One>, N<'b, One>) {
    let xn = b.prev(step);
    let next = by(xn);
    let one = b.number(ONE.value());
    (next, b.iterate(n, next, one))
}

/// The power's own law, as a part of another lens's form: `base` multiplied again `n` times
/// (a whole number) from 1, marked there as this lens (taken away, it is 1). `base` may be
/// any number, so each multiplying is the processor's, not adding a count again.
pub fn to_the<'b, T: Unit>(b: &'b Build<T>, base: N<'b, One>, n: N<'b, One>) -> N<'b, One> {
    let x = b.part("power", "multiplied again", 1., || {
        again(b, n, Letter::<Pure>::new("x(n)"), |x| base * x).1
    });
    b.write_as(x, algebra::Op::Pow, &[base.id, n.id]);
    x
}

/// The same law at n = 2 for a quantity of any unit: `x` multiplied by itself once, its unit
/// squared with it, marked there as this lens (taken away, it is 1 of that unit).
pub fn squared<'b, T: Unit, D: Times<D>>(
    b: &'b Build<T>,
    x: N<'b, D>,
) -> N<'b, <D as Times<D>>::Out> {
    b.part("power", "multiplied by itself", 1., || b.square(x))
}

/// [`to_the`] and [`squared`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let (base, n) = (b.number(3.), b.number(2.));
    to_the(&b, base, n);
    squared(&b, base);
    to_the_real(&b, base, b.number(0.5));
    b.finish()
}

/// A power as a form: x(n+1) = b·x(n), b added again x(n) times (multiplication's own law),
/// taken n times from 1, n going up to the exponent.
pub fn power_form() -> Form {
    let b = Build::<Pure>::new();
    let base = b.slider(BASE, B);
    let n = b.constant_as(0., N);
    let (next, x) = again(&b, n, XN, |x| times(&b, base, x));
    b.named(next, NEXT);
    let x = b.named(x, POWER_OF);
    b.root(x);
    b.finish()
}

/// bⁿ dots: one dot multiplied by the base n times.
fn law(b: Q<Pure>, n: Q<Factors>) -> Q<Pieces> {
    (0..whole(n.value(), 5)).fold(ONE, |x, _| (b * x).to())
}

/// The dots multiplying by b has made so far, against the law's bⁿ: the two meet at the
/// last factor.
fn pow_rows(run: &Run) -> Vec<Observable> {
    vec![
        once_made(
            Row::new("b to the n", run.q(POWER_OF))
                .against(law(run.slider(BASE), run.slider(EXPONENT)))
                .row(),
            run,
            N.name,
            run.slider(EXPONENT).value(),
        ),
        Row::new("times multiplied", run.q(N)).row(),
    ]
}

/// The block's corners on the stage.
const BLOCK: ([f32; 2], [f32; 2]) = ([0.25, 0.12], [1.35, 0.88]);

/// `count` (a power of `b`) drawn as b groups of b groups …, splitting across then down.
fn blocks(stage: &mut Stage, min: [f32; 2], max: [f32; 2], b: usize, depth: usize, across: bool) {
    let (w, h) = (max[0] - min[0], max[1] - min[1]);
    if depth == 0 {
        let r = (w.min(h) * 0.38).max(0.002);
        stage.disc(
            [min[0] + w / 2., min[1] + h / 2.],
            r,
            ink::VIOLET,
            0.95,
            0.35,
        );
        return;
    }
    let gap = 0.08;
    for i in 0..b {
        let f0 = i as f32 / b as f32;
        let f1 = (i + 1) as f32 / b as f32;
        let (a, z) = if across {
            (
                [min[0] + w * (f0 + gap * 0.5 / b as f32), min[1]],
                [min[0] + w * (f1 - gap * 0.5 / b as f32), max[1]],
            )
        } else {
            (
                [min[0], min[1] + h * (f0 + gap * 0.5 / b as f32)],
                [max[0], min[1] + h * (f1 - gap * 0.5 / b as f32)],
            )
        };
        if depth >= 2 {
            stage.rect(a, z, 0.006, ink::DIM, 0.25, 0.);
        }
        blocks(stage, a, z, b, depth - 1, !across);
    }
}

fn pow_draw(run: &Run, stage: &mut Stage) {
    let b = whole(run.get_param(0), 4).max(1);
    let value = run.get("b to the n");
    // The value the form made, drawn as groups when it is a whole power of b.
    let depth = (0..=5)
        .find(|d| (b.pow(*d as u32) as f64 - value).abs() < 0.5)
        .unwrap_or(0);
    blocks(stage, BLOCK.0, BLOCK.1, b, depth, true);
    stage.tag(
        [BLOCK.0[0], 0.06],
        match value.round() {
            1. => format!("1 dot, in groups of {b}"),
            v => format!("{v} dots, in groups of {b}"),
        },
        ink::INK,
        Anchor::Start,
    );
}

fn pow_plot(run: &Run) -> Plot {
    let (b, e) = (run.get_param(0), run.get_param(1));
    let law = crate::curve(0., e, 60, |n| b.powf(n));
    Plot {
        x: Axis::new("times multiplied", 0., e + 0.5),
        y: Axis::fit("b to the n", law.iter().map(|p| p[1])),
        series: vec![
            Series::measured("b to the n", Trace::Dots, steps(run), ink::VIOLET),
            Series::theory("b to the n", Trace::Line, law),
        ],
    }
}

fn pow_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (min, max) = BLOCK;
    algebra::places(
        run,
        &[
            B.at([min[0] + 0.05, max[1] - 0.05]),
            NEXT.at([(min[0] + max[0]) / 2., (min[1] + max[1]) / 2.]),
            POWER_OF.at([max[0] - 0.05, min[1] + 0.05]),
        ],
    )
}

pub static POWER_SPEC: Spec = Spec {
    // A power grows fast: a step every second and a half.
    pace: |_| 1. / 3.,
    after: Some(|run| clock(run, run.slider(EXPONENT).value())),
    ..Spec::new(power_form, pow_rows, pow_draw, pow_plot, pow_places)
};

pub const POWER: Lens = Lens {
    params: POW_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Multiply again"),
    ..crate::math::spine::lens_of("power", |_| formed(&POWER_SPEC, POW_PARAMS))
};

/// The power's own law for a real exponent, as a part of another lens's form: `base` (above
/// 0) to the `p`, marked there as this lens (taken away, it is 1).
pub fn to_the_real<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    base: N<'b, One>,
    p: N<'b, One>,
) -> N<'b, One> {
    b.part("power", "to a real power", 1., || b.pow(base, p))
}

static LAW: crate::law::Law = crate::law::Law::new("power");

/// The power's own law, as a law called: `x` multiplied again `n` times from 1.
pub fn power_of(x: f64, n: u32) -> f64 {
    LAW.gives((0..n).fold(1., |p, _| p * x))
}

/// The power's own law for a real exponent, as a law called: `x` (above 0) to the `p`.
pub fn real_power(x: f64, p: f64) -> f64 {
    LAW.gives(x.powf(p))
}
