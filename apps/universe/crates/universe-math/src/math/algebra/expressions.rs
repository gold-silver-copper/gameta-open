use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::number::{
    caption, formed, fraction_in, negative_of, times_in, value_of, values_with,
};
use crate::units::{Pure, Times, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: what multiplies, the letter's value, and what is added to it.
const TIMES: Slider<Pure> = Slider::new(0, Range::new("times", 0.5, 4., 2.).sym("a"));
const VALUE: Slider<Pure> = Slider::new(1, Range::new("the letter's value", 0., 6., 3.).sym("b"));
const ADDED: Slider<Pure> = Slider::new(2, Range::new("added", -3., 4., 2.).sym("c"));

pub(crate) const EXPR_PARAMS: &[Param] = &[TIMES.param, VALUE.param, ADDED.param];

/// The letters of the form.
const A: Letter<Pure> = Letter::new("a");
const X: Letter<Pure> = Letter::new("b");
const B: Letter<Pure> = Letter::new("c");
const INNER: Letter<Pure> = Letter::new("b + c");
const WHOLE: Letter<Pure> = Letter::new("a·(b + c)");
const AX: Letter<Pure> = Letter::new("a·b");
const AB: Letter<Pure> = Letter::new("a·c");
const SPREAD: Letter<Pure> = Letter::new("a·b + a·c");
const LEFT: Letter<Pure> = Letter::new("a·(b + c) − a·b");
const UNDONE: Letter<Pure> = Letter::new("a·(b + c) / a");

/// An expression as a form: a·(b + c), the letter b standing for any number; and the same
/// worked piece by piece, a·b + a·c, the product spread over the sum. The whole's product is
/// multiplication's own law. Read back, a·b taken from the whole by adding its opposite (the
/// negatives' own law) leaves a·c, and the whole over a (the fractions' own law) is b + c.
pub fn expressions_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(TIMES, A);
    let x = f.slider(VALUE, X);
    let b = f.slider(ADDED, B);
    let inner = f.named(x + b, INNER);
    f.term(inner, "b and c added (a negative c takes away)");
    let whole = f.named(times_in(&f, a, inner), WHOLE);
    let (ax, ab, spread) = over_sum(a, x, b);
    let ax = f.named(ax, AX);
    f.named(whole + negative_of(&f, ax), LEFT);
    f.named(fraction_in(&f, whole, a), UNDONE);
    let ab = f.named(ab, AB);
    f.term(ab, "the second piece, a·c");
    f.named(spread, SPREAD);
    f.root(whole);
    f.finish()
}

/// `a` spread over the sum x + y: a·x, a·y, and a·x + a·y.
#[allow(clippy::type_complexity)]
fn over_sum<'b, A, X>(
    a: N<'b, A>,
    x: N<'b, X>,
    y: N<'b, X>,
) -> (
    N<'b, <A as Times<X>>::Out>,
    N<'b, <A as Times<X>>::Out>,
    N<'b, <A as Times<X>>::Out>,
)
where
    A: Times<X>,
{
    let (ax, ay) = (a * x, a * y);
    (ax, ay, ax + ay)
}

/// The expressions' own law, as a part of another lens's form: `a` times the sum x + y,
/// multiplied out, a·x + a·y (in a's unit times x's), marked there as this lens (taken away,
/// it is 0).
pub fn spread_out<'b, T: Unit, A, X>(
    f: &'b Build<T>,
    a: N<'b, A>,
    x: N<'b, X>,
    y: N<'b, X>,
) -> N<'b, <A as Times<X>>::Out>
where
    A: Times<X>,
{
    f.part("expressions", "multiplied out", 0., || over_sum(a, x, y).2)
}

/// [`spread_out`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    spread_out(&f, f.number(2.), f.number(3.), f.number(4.));
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("expressions");

/// The expressions' own law, as a law called: `a` times the sum x + y, multiplied out,
/// a·x + a·y.
pub fn multiplied_out(a: f64, x: f64, y: f64) -> f64 {
    LAW.gives(a * x + a * y)
}

/// The form's a·(b + c) against a·b + a·c by hand, and the form's a·b + a·c against a·(b + c):
/// the product spread over the sum, at any value of the letter.
fn expr_rows(run: &Run) -> Vec<Observable> {
    let (a, x, b) = (run.slider(TIMES), run.slider(VALUE), run.slider(ADDED));
    vec![
        Row::new("a·(b + c)", run.q(WHOLE))
            .against((a * x + a * b).to())
            .row(),
        Row::new("a·b + a·c", run.q(SPREAD))
            .against((a * (x + b)).to())
            .row(),
        Row::new("a·(b + c) − a·b", run.q(LEFT))
            .against((a * b).to())
            .row(),
        Row::new("a·(b + c) / a", run.q(UNDONE))
            .against(x + b)
            .row(),
        Row::new("a·b", run.q(AX)).row(),
        Row::new("a·c", run.q(AB)).row(),
    ]
}

/// The rectangle a high and b + c wide, one unit a fixed length.
const ORIGIN: [f32; 2] = [0.3, 0.78];
const UNIT: f32 = 0.11;

fn px(v: f64) -> f32 {
    ORIGIN[0] + UNIT * v as f32
}
fn py(v: f64) -> f32 {
    ORIGIN[1] - UNIT * v as f32
}

fn expr_draw(run: &Run, stage: &mut Stage) {
    let (a, x, b) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let (ax, ab) = (run.get("a·b"), run.get("a·c"));
    // The unit grid the areas are counted on.
    for i in 0..=10 {
        let v = f64::from(i);
        stage.line([px(v), py(0.)], [px(v), py(4.2)], 0.001, ink::WALL, 0.7, 0.);
    }
    for j in 0..=4 {
        let v = f64::from(j);
        stage.line([px(0.), py(v)], [px(10.), py(v)], 0.001, ink::WALL, 0.7, 0.);
    }
    // a·b: a high, b wide; its area from the form.
    stage.rect(
        [px(0.), py(a)],
        [px(x), py(0.)],
        0.004,
        ink::VIOLET,
        0.35,
        0.,
    );
    crate::kit::outline(
        stage,
        [px(0.), py(a)],
        [px(x), py(0.)],
        0.003,
        ink::VIOLET,
        0.95,
    );
    stage.tag(
        [px(x / 2.), py(a / 2.)],
        format!("a·b = {}", crate::short(ax)),
        ink::INK,
        Anchor::Middle,
    );
    // a·b beside it when b adds, cut back out of it when b takes away.
    if b != 0. {
        let (from, to) = (x.min(x + b), x.max(x + b));
        let color = if b > 0. { ink::GOLD } else { ink::COOL };
        stage.rect([px(from), py(a)], [px(to), py(0.)], 0.004, color, 0.3, 0.);
        crate::kit::outline(
            stage,
            [px(from), py(a)],
            [px(to), py(0.)],
            0.003,
            color,
            0.95,
        );
        stage.tag(
            [px((from + to) / 2.), py(a) - 0.04],
            format!("a·c = {}", crate::short(ab)),
            color,
            Anchor::Middle,
        );
    }
    // The sides.
    stage.tag(
        [px(0.) - 0.03, py(a / 2.)],
        format!("a = {}", crate::short(a)),
        ink::MUTED,
        Anchor::End,
    );
    stage.tag(
        [px((x + b).max(0.) / 2.), py(0.) + 0.06],
        format!("b + c = {}", crate::short(run.get("b + c"))),
        ink::MUTED,
        Anchor::Middle,
    );
    caption(
        stage,
        [px(0.), 0.22],
        format!(
            "a·(b + c) = {}     a·b + a·c = {}",
            crate::short(run.get("a·(b + c)")),
            crate::short(run.get("a·b + a·c"))
        ),
        ink::INK,
        Anchor::Start,
    );
}

/// The form's two sides at another value of the letter.
fn sides_at(run: &Run, x: f64) -> (f64, f64) {
    let v = values_with(run, 1, x);
    (
        value_of(run, &v, WHOLE.name),
        value_of(run, &v, SPREAD.name),
    )
}

fn expr_plot(run: &Run) -> Plot {
    let xs: Vec<f64> = (0..=12).map(|i| f64::from(i) * 0.5).collect();
    let whole: Vec<[f64; 2]> = xs.iter().map(|&x| [x, sides_at(run, x).0]).collect();
    let spread: Vec<[f64; 2]> = xs.iter().map(|&x| [x, sides_at(run, x).1]).collect();
    let here = [[run.get_param(1), run.get("a·(b + c)")]];
    Plot {
        x: Axis::new("b", 0., 6.),
        y: Axis::around(
            "value",
            whole.iter().chain(&spread).map(|p| p[1]).chain([0.]),
        ),
        series: vec![
            Series::measured("a·(b + c)", Trace::Line, whole, ink::VIOLET),
            Series::theory(
                "a times b + c, by hand",
                Trace::Line,
                [0., 6.]
                    .map(|x| [x, run.get_param(0) * (x + run.get_param(2))])
                    .to_vec(),
            ),
            Series::measured("a·b + a·c", Trace::Dots, spread, ink::GOLD),
            Series::measured("this b", Trace::Dots, here.to_vec(), ink::INK),
        ],
    }
}

fn expr_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, x, b) = (run.get_param(0), run.get_param(1), run.get_param(2));
    algebra::places(
        run,
        &[
            AX.at([px(x / 2.), py(a / 2.)]),
            AB.at([px(x + b / 2.), py(a / 2.)]),
            A.at([px(0.), py(a / 2.)]),
            INNER.at([px((x + b).max(0.) / 2.), py(0.)]),
            WHOLE.at([px(0.) + 0.1, 0.22]),
            SPREAD.at([px(0.) + 0.6, 0.22]),
        ],
    )
}

pub static EXPRESSIONS_SPEC: Spec = Spec::new(
    expressions_form,
    expr_rows,
    expr_draw,
    expr_plot,
    expr_places,
);

pub const EXPRESSIONS: Lens = Lens {
    formula: Some("distributive-property"),
    params: EXPR_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("expressions", |_| formed(&EXPRESSIONS_SPEC, EXPR_PARAMS))
};
