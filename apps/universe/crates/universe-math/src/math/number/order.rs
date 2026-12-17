use super::{caption, formed, negative_of};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::math::NumberLine;
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: two numbers on the line.
const FIRST: Slider<Pure> =
    Slider::new(0, Range::new("first number", -8., 8., -3.).whole().sym("a"));
const SECOND: Slider<Pure> =
    Slider::new(1, Range::new("second number", -8., 8., 5.).whole().sym("b"));

pub(crate) const ORDER_PARAMS: &[Param] = &[FIRST.param, SECOND.param];

/// The letters of the form.
const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const LESS: Letter<Pure> = Letter::new("a < b");
const SIZE_A: Letter<Pure> = Letter::new("|a|");
const SIZE_B: Letter<Pure> = Letter::new("|b|");
const STEP: Letter<Pure> = Letter::new("b − a");
const APART: Letter<Pure> = Letter::new("|b − a|");

/// Order as a form: which of a and b lies further left, [a < b]; each one's size, its distance
/// from zero, |a| and |b|; and the distance between them, the size of the step b − a.
pub fn order_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(FIRST, A);
    let b = f.slider(SECOND, B);
    f.named(f.less(a, b), LESS);
    f.named(f.abs(a), SIZE_A);
    f.named(f.abs(b), SIZE_B);
    let step = f.named(b + negative_of(&f, a), STEP);
    let apart = f.named(f.abs(step), APART);
    f.root(apart);
    f.finish()
}

/// The distance from a to b against the size of b − a worked apart; each one's size.
fn order_rows(run: &Run) -> Vec<Observable> {
    let (a, b) = (run.slider(FIRST), run.slider(SECOND));
    vec![
        Row::new("distance from a to b", run.q(APART))
            .against((b - a).abs())
            .row(),
        Row::new("|a|", run.q(SIZE_A)).row(),
        Row::new("|b|", run.q(SIZE_B)).row(),
        Row::new("a < b (1 yes, 0 no)", run.q(LESS)).row(),
    ]
}

/// The line runs from −10 to 10.
const LO: f64 = -10.;
const HI: f64 = 10.;
const LINE: NumberLine = NumberLine {
    x: (0.12, 1.48),
    y: 0.6,
    span: (LO, HI),
};

/// A bracket over the line from `u` to `v` at height `y`, its size written above it.
fn bracket(stage: &mut Stage, u: f64, v: f64, y: f32, color: [f32; 3], text: String) {
    let (x0, x1) = (LINE.at(u.min(v))[0], LINE.at(u.max(v))[0]);
    stage.line([x0, y], [x1, y], 0.003, color, 0.9, 0.3);
    for x in [x0, x1] {
        stage.line([x, y - 0.015], [x, y + 0.015], 0.003, color, 0.9, 0.);
    }
    stage.tag([(x0 + x1) / 2., y - 0.04], text, color, Anchor::Middle);
}

fn order_draw(run: &Run, stage: &mut Stage) {
    let (a, b) = (run.get_param(0), run.get_param(1));
    LINE.draw(stage, 1., 5);
    // Each one's distance from zero, below the line.
    let (sa, sb) = (run.get("|a|"), run.get("|b|"));
    bracket(
        stage,
        0.,
        a,
        0.76,
        ink::VIOLET,
        format!("|a| = {}", crate::short(sa)),
    );
    bracket(
        stage,
        0.,
        b,
        0.86,
        ink::GOLD,
        format!("|b| = {}", crate::short(sb)),
    );
    // The step from a to b, above, as long as the form's distance.
    let apart = run.get("|b − a|");
    let (xa, xb) = (LINE.at(a)[0], LINE.at(b)[0]);
    let step = run.get("b − a");
    if apart > 0. {
        let to = LINE.at(a + step)[0];
        stage.arrow([xa, 0.42], [to, 0.42], 0.003, ink::GREEN, 0.9, 0.3);
    }
    stage.tag(
        [(xa + xb) / 2., 0.36],
        format!("|b − a| = {}", crate::short(apart)),
        ink::GREEN,
        Anchor::Middle,
    );
    stage.disc([xa, LINE.y], 0.022, ink::VIOLET, 1., 0.8);
    stage.disc([xb, LINE.y], 0.022, ink::GOLD, 1., 0.8);
    // Which is less, from the form: [a < b], and the distance zero when they are one point.
    let sign = if run.get("a < b") > 0.5 {
        "<"
    } else if apart == 0. {
        "="
    } else {
        ">"
    };
    caption(
        stage,
        [LINE.at(LO)[0], 0.26],
        format!("{} {sign} {}", crate::short(a), crate::short(b)),
        ink::INK,
        Anchor::Start,
    );
}

fn order_plot(run: &Run) -> Plot {
    let (a, b) = (run.get_param(0), run.get_param(1));
    Plot {
        x: Axis::new("number", LO, HI),
        y: Axis::new("distance from zero", 0., HI * 1.1),
        series: vec![
            Series::theory("|x|", Trace::Line, vec![[LO, -LO], [0., 0.], [HI, HI]]),
            Series::measured(
                "|a| and |b|",
                Trace::Dots,
                vec![[a, run.get("|a|")], [b, run.get("|b|")]],
                ink::GOLD,
            ),
        ],
    }
}

fn order_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, b) = (run.get_param(0), run.get_param(1));
    let (xa, xb) = (LINE.at(a)[0], LINE.at(b)[0]);
    algebra::places(
        run,
        &[
            A.at([xa, LINE.y]),
            B.at([xb, LINE.y]),
            SIZE_A.at([(LINE.at(0.)[0] + xa) / 2., 0.76]),
            SIZE_B.at([(LINE.at(0.)[0] + xb) / 2., 0.86]),
            STEP.at([(xa + xb) / 2., 0.42]),
            APART.at([(xa + xb) / 2., 0.36]),
            LESS.at([LINE.at(LO)[0] + 0.04, 0.26]),
        ],
    )
}

pub static ORDER_SPEC: Spec =
    Spec::new(order_form, order_rows, order_draw, order_plot, order_places);

pub const ORDER: Lens = Lens {
    params: ORDER_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("order", |_| formed(&ORDER_SPEC, ORDER_PARAMS))
};

/// Order's own law, as a part of another lens's form: the size |`x`| of a quantity, in its
/// unit, marked there as this lens.
pub fn size_of<'b, T: crate::units::Unit, D: crate::units::Dimension>(
    b: &'b Build<T>,
    x: crate::algebra::N<'b, D>,
) -> crate::algebra::N<'b, D> {
    b.part("order", "its size", 0., || b.abs(x))
}

/// 1 when `a` is less than `c`, else 0: order's own law as a part of another lens's form.
pub fn less_than<'b, T: crate::units::Unit, D: crate::units::Dimension>(
    b: &'b Build<T>,
    a: crate::algebra::N<'b, D>,
    c: crate::algebra::N<'b, D>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("order", "which is less", 0., || b.less(a, c))
}

static LAW: crate::law::Law = crate::law::Law::new("order");

/// Order's own law, as a law called: the size |`x`|.
pub fn size(x: f64) -> f64 {
    LAW.gives(x.abs())
}

/// [`size_of`] and [`less_than`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    size_of(&b, b.number(-2.));
    less_than(&b, b.number(1.), b.number(2.));
    b.finish()
}
