use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::Frame;
use crate::math::functions::{exp, exp_of, inverse_by_halving};
use crate::math::number::{formed, given, held_on, value_of, values_with};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the base, and two numbers.
const BASE: Slider<Pure> = Slider::new(0, Range::new("base", 1.5, 4., 2.).sym("b"));
const FIRST: Slider<Pure> = Slider::new(1, Range::new("first number", 0.5, 6., 2.).sym("x₁"));
const SECOND: Slider<Pure> = Slider::new(2, Range::new("second number", 0.5, 6., 4.).sym("x₂"));

pub(crate) const LOG_PARAMS: &[Param] = &[BASE.param, FIRST.param, SECOND.param];

/// The letters of the form.
const B: Letter<Pure> = Letter::new("b");
const X1: Letter<Pure> = Letter::new("x₁");
const X2: Letter<Pure> = Letter::new("x₂");
const LNB: Letter<Pure> = Letter::new("ln b");
const LOG1: Letter<Pure> = Letter::new("log_b x₁");
const LOG2: Letter<Pure> = Letter::new("log_b x₂");
const BOTH: Letter<Pure> = Letter::new("log_b x₁ + log_b x₂");
const PROD: Letter<Pure> = Letter::new("x₁·x₂");
const LOGP: Letter<Pure> = Letter::new("log_b(x₁·x₂)");
const BACK: Letter<Pure> = Letter::new("b^(log_b x₁)");

/// The logarithm as a form: log_b x = ln x / ln b, the power b must be raised to for x, so
/// b^(log_b x) gives x back; and of a product, log_b(x₁·x₂), which is the two logarithms added.
pub fn log_function_form() -> Form {
    let f = Build::<Pure>::new();
    let b = f.slider(BASE, B);
    let x1 = f.slider(FIRST, X1);
    let x2 = f.slider(SECOND, X2);
    let lnb = f.named(f.ln(b), LNB);
    let log1 = f.named(f.ln(x1) / lnb, LOG1);
    let log2 = f.named(f.ln(x2) / lnb, LOG2);
    f.named(log1 + log2, BOTH);
    let prod = f.named(x1 * x2, PROD);
    f.named(f.ln(prod) / lnb, LOGP);
    // b to that power, as e to that power times ln b (the exponential's own law).
    f.named(exp_of(&f, log1 * lnb), BACK);
    f.root(log1);
    f.finish()
}

/// b to the logarithm against the number it undoes; the logarithm of a product against the two
/// logarithms added by hand, and the form's two added against the product's by hand.
fn log_rows(run: &Run) -> Vec<Observable> {
    let (b, x1, x2) = (
        run.slider(BASE).value(),
        run.slider(FIRST),
        run.slider(SECOND).value(),
    );
    let lb = |x: f64| x.ln() / b.ln();
    let x = x1.value();
    // The power b is raised to for x₁, found by undoing b's power by halving (the inverse
    // function's own law; b^u as e^(u·ln b), the exponential's), against ln x₁/ln b.
    let undone = inverse_by_halving(|u| exp(u * b.ln()), x, -SPAN, SPAN);
    vec![
        Row::new("log_b x₁", run.q(LOG1)).row(),
        Row::new("the power undone by halving", given::<Pure>(undone))
            .against(given(lb(x)))
            .row(),
        Row::new("b^(log_b x₁)", run.q(BACK)).against(x1).row(),
        Row::new("log_b(x₁·x₂)", run.q(LOGP))
            .against(given(lb(x) + lb(x2)))
            .row(),
        Row::new("log_b x₁ + log_b x₂", run.q(BOTH))
            .against(given(lb(x * x2)))
            .row(),
    ]
}

/// How far either side of 0 the power is looked for: b at least 1.5, x at most 6.
const SPAN: f64 = 10.;

/// The form's log_b x₁ with x₁ set to `x`.
fn log_at(run: &Run, x: f64) -> f64 {
    value_of(run, &values_with(run, 1, x), LOG1.name)
}

/// The graph on the left, square, from −2 to 8 both ways.
const BOX: Frame = Frame::in_box([0.1, 0.14], [0.82, 0.86], R, R);
const R: (f64, f64) = (-2., 8.);

fn g(p: [f64; 2]) -> [f32; 2] {
    held_on(&BOX, p)
}

/// The bars on the right: a unit of logarithm, the floor, the bars' columns.
const FLOOR: f32 = 0.8;
const COLS: [f32; 2] = [1.05, 1.3];

fn bar_unit(run: &Run) -> f32 {
    let most = run
        .get("log_b(x₁·x₂)")
        .abs()
        .max(run.get("log_b x₁").abs() + run.get("log_b x₂").abs());
    0.55 / most.max(1.) as f32
}

fn log_draw(run: &Run, stage: &mut Stage) {
    let b = run.get_param(0);
    stage.rect(BOX.min, BOX.max, 0.003, ink::WALL, 0.25, 0.);
    crate::math::number::crossed(stage, &BOX, 0.002, ink::MUTED, 0.9);
    stage.line(g([R.0, R.0]), g([R.1, R.1]), 0.0015, ink::DIM, 0.9, 0.);
    // b to the x, faint, and its mirror the logarithm, from the form.
    let pow = crate::curve(R.0, R.1, 120, |x| b.powf(x));
    BOX.curve(stage, &pow, 0.002, ink::GOLD, 0.7);
    let log = crate::curve(0.02, R.1, 200, |x| log_at(run, x));
    BOX.curve(stage, &log, 0.0035, ink::VIOLET, 0.95);
    let x1 = run.get_param(1);
    let l1 = run.get("log_b x₁");
    stage.disc(g([x1, l1]), 0.012, ink::VIOLET, 1., 0.7);
    stage.disc(g([l1, run.get("b^(log_b x₁)")]), 0.012, ink::GOLD, 1., 0.7);
    stage.line(g([x1, l1]), g([l1, x1]), 0.0015, ink::INK, 0.5, 0.);
    // The two logarithms stacked beside the logarithm of the product: the same height.
    let u = bar_unit(run);
    let (l2, lp) = (run.get("log_b x₂"), run.get("log_b(x₁·x₂)"));
    let [c1, c2] = COLS;
    let w = 0.05;
    let y = |v: f64| FLOOR - u * v as f32;
    stage.rect(
        [c1 - w, y(l1).min(FLOOR)],
        [c1 + w, y(l1).max(FLOOR)],
        0.004,
        ink::VIOLET,
        0.9,
        0.2,
    );
    stage.rect(
        [c1 - w, y(l1 + l2).min(y(l1))],
        [c1 + w, y(l1 + l2).max(y(l1))],
        0.004,
        ink::COOL,
        0.9,
        0.2,
    );
    stage.rect(
        [c2 - w, y(lp).min(FLOOR)],
        [c2 + w, y(lp).max(FLOOR)],
        0.004,
        ink::GREEN,
        0.9,
        0.2,
    );
    stage.line(
        [c1 - 0.1, FLOOR],
        [c2 + 0.1, FLOOR],
        0.002,
        ink::MUTED,
        0.9,
        0.,
    );
    stage.tag(
        [c1, FLOOR + 0.05],
        "x₁, then x₂",
        ink::MUTED,
        Anchor::Middle,
    );
    stage.tag([c2, FLOOR + 0.05], "x₁·x₂", ink::MUTED, Anchor::Middle);
    stage.tag(
        [c2 + w + 0.01, y(lp)],
        crate::short(lp),
        ink::INK,
        Anchor::Start,
    );
}

fn log_plot(run: &Run) -> Plot {
    let b = run.get_param(0);
    let measured: Vec<[f64; 2]> = (1..=24)
        .map(|i| {
            let x = 0.25 * f64::from(i);
            [x, log_at(run, x)]
        })
        .collect();
    Plot {
        x: Axis::new("x", 0., 6.),
        y: Axis::around("log_b x", measured.iter().map(|p| p[1])),
        series: vec![
            Series::measured("log_b x", Trace::Dots, measured, ink::VIOLET),
            Series::law("ln x over ln b, by hand", 0.25, 6., 60, |x| x.ln() / b.ln()),
        ],
    }
}

fn log_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x1 = run.get_param(1);
    let l1 = run.get("log_b x₁");
    let u = bar_unit(run);
    let (l2, lp) = (run.get("log_b x₂"), run.get("log_b(x₁·x₂)"));
    let [c1, c2] = COLS;
    algebra::places(
        run,
        &[
            LOG1.at(g([x1, l1])),
            BACK.at(g([l1, x1])),
            LOG2.at([c1, FLOOR - u * (l1 + l2 / 2.) as f32]),
            LOGP.at([c2, FLOOR - u * (lp / 2.) as f32]),
            LNB.at(g([1., 0.])),
        ],
    )
}

pub static LOG_FUNCTION_SPEC: Spec =
    Spec::new(log_function_form, log_rows, log_draw, log_plot, log_places);

pub const LOG_FUNCTION: Lens = Lens {
    formula: Some("logarithm-definition"),
    params: LOG_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("log-function", |_| formed(&LOG_FUNCTION_SPEC, LOG_PARAMS))
};

/// The logarithm's own law: ln x (x above 0), as a part of another lens's form, marked there as this lens.
pub fn ln_of<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    x: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("log-function", "the natural logarithm", 0., || b.ln(x))
}

static LAW: crate::law::Law = crate::law::Law::new("log-function");

/// The logarithm's own law: ln x (x above 0), as a law called.
pub fn ln(x: f64) -> f64 {
    LAW.gives(x.ln())
}

/// [`ln_of`], called once ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    ln_of(&b, b.number(2.));
    b.finish()
}
