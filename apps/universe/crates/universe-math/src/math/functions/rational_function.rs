use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Frame};
use crate::math::algebra::quotient;
use crate::math::functions::{polynomial, polynomial_at};
use crate::math::number::{at_x, formed, given, held_on};
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the top's slope and constant, and the bottom's zero.
const SLOPE: Slider<Pure> = Slider::new(0, Range::new("top's slope", -2., 2., 1.).sym("a₁"));
const CONSTANT: Slider<Pure> = Slider::new(1, Range::new("top's constant", -3., 3., 2.).sym("a₀"));
const ZERO: Slider<Pure> = Slider::new(2, Range::new("bottom's zero", -3., 3., 1.).sym("t"));

pub(crate) const RF_PARAMS: &[Param] = &[SLOPE.param, CONSTANT.param, ZERO.param];

/// The letters of the form.
const A: Letter<Pure> = Letter::new("a₁");
const B: Letter<Pure> = Letter::new("a₀");
const T: Letter<Pure> = Letter::new("t");
const X: Letter<Pure> = Letter::new("x");
const TOP: Letter<Pure> = Letter::new("a₁·x + a₀");
const BOTTOM: Letter<Pure> = Letter::new("x − t");
const Y: Letter<Pure> = Letter::new("y");
const REST: Letter<Pure> = Letter::new("a₀ + a₁·t");
const TAIL: Letter<Pure> = Letter::new("(a₀ + a₁·t)/(x − t)");
const SPLIT: Letter<Pure> = Letter::new("a₁ + (a₀ + a₁·t)/(x − t)");

/// A rational function as a form: y = (a₁·x + a₀)/(x − t) at every x, and the same divided out,
/// a₁ + (a₀ + a₁·t)/(x − t): far out the remainder shrinks and y comes to a₁; near t it grows past
/// any bound.
pub fn rational_function_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(SLOPE, A);
    let b = f.slider(CONSTANT, B);
    let t = f.slider(ZERO, T);
    let x = f.named(f.axis::<Pure>(0), X);
    let (top, bottom, y) = rational_parts(&f, x, &[b, a], &[-t, f.number(1.)]);
    f.named(top, TOP);
    let bottom = f.named(bottom, BOTTOM);
    let y = f.named(y, Y);
    let rest = f.named(b + a * t, REST);
    // What is left over, over the bottom: one part with y's.
    let tail = f.named(quotient(&f, rest, bottom), TAIL);
    f.join(tail, y);
    f.named(a + tail, SPLIT);
    f.root(y);
    f.finish()
}

/// The top and the bottom at `x`, each a polynomial (the polynomial function's own law; the
/// coefficients lowest power first), and the top over the bottom (the rational expressions'
/// own law).
fn rational_parts<'b, T: Unit>(
    f: &'b Build<T>,
    x: N<'b, One>,
    top: &[N<'b, One>],
    bottom: &[N<'b, One>],
) -> (N<'b, One>, N<'b, One>, N<'b, One>) {
    let (p, q) = (polynomial(f, x, top), polynomial(f, x, bottom));
    f.join(q, p);
    (p, q, quotient(f, p, q))
}

/// The rational function's own law, as a part of another lens's form: at `x`, a polynomial
/// over a polynomial (each by its coefficients, lowest power first), marked there as this
/// lens.
pub fn rational<'b, T: Unit>(
    f: &'b Build<T>,
    x: N<'b, One>,
    top: &[N<'b, One>],
    bottom: &[N<'b, One>],
) -> N<'b, One> {
    f.part("rational-function", "top over bottom", 0., || {
        rational_parts(f, x, top, bottom).2
    })
}

/// [`rational`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    let n = |v| f.number(v);
    rational(&f, n(2.), &[n(2.), n(1.)], &[n(-1.), n(1.)]);
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("rational-function");

/// The rational function's own law, as a law called: at `x`, the polynomial `top` over the
/// polynomial `bottom` (each by its coefficients, lowest power first; the polynomial
/// function's own law).
pub fn rational_at(top: &[f64], bottom: &[f64], x: f64) -> f64 {
    LAW.gives(polynomial_at(top, x) / polynomial_at(bottom, x))
}

/// y far out on both sides and the divided-out form, each against (a₁·x + a₀)/(x − t) by hand;
/// y just either side of t.
fn rf_rows(run: &Run) -> Vec<Observable> {
    let (a, b, t) = (
        run.slider(SLOPE).value(),
        run.slider(CONSTANT).value(),
        run.slider(ZERO).value(),
    );
    let law = |x: f64| given::<Pure>((a * x + b) / (x - t));
    let at = |name: &str, x: f64| given::<Pure>(at_x(run, name, x));
    vec![
        Row::new("y at x = 1000", at("y", 1000.))
            .against(law(1000.))
            .row(),
        Row::new(
            "divided out, at x = 1000",
            at("a₁ + (a₀ + a₁·t)/(x − t)", 1000.),
        )
        .against(law(1000.))
        .row(),
        Row::new("y at x = −1000", at("y", -1000.))
            .against(law(-1000.))
            .row(),
        Row::new(
            "divided out, at x = t + 2",
            at("a₁ + (a₀ + a₁·t)/(x − t)", t + 2.),
        )
        .against(law(t + 2.))
        .row(),
        Row::new("y just right of t", at("y", t + 1e-3)).row(),
        Row::new("y just left of t", at("y", t - 1e-3)).row(),
    ]
}

const XS: (f64, f64) = (-8., 8.);
const YS: (f64, f64) = (-8., 8.);
const BOX: Frame = Frame::in_box([0.12, 0.14], [1.48, 0.86], XS, YS);

fn g(p: [f64; 2]) -> [f32; 2] {
    held_on(&BOX, p)
}

fn rf_draw(run: &Run, stage: &mut Stage) {
    let (a, t) = (run.get_param(0), run.get_param(2));
    crate::math::number::crossed(stage, &BOX, 0.002, ink::MUTED, 0.9);
    // A pole when something is left over at t; when nothing is (a₀ + a₁·t = 0) the factor
    // x − t divides out of top and bottom: y is a₁ on both sides and has a hole at t only.
    if run.get("a₀ + a₁·t") != 0. {
        kit::dashed(stage, g([t, YS.0]), g([t, YS.1]), 15, 0.0015, ink::HOT, 0.7);
    } else {
        stage.ring(g([t, a]), 0.012, 0.003, ink::VIOLET, 0.95, 0.);
    }
    kit::dashed(
        stage,
        g([XS.0, a]),
        g([XS.1, a]),
        15,
        0.0015,
        ink::GOLD,
        0.7,
    );
    let pts: Vec<[f64; 2]> = (0..=600)
        .map(|i| {
            let x = XS.0 + (XS.1 - XS.0) * f64::from(i) / 600.;
            [
                x,
                if (x - t).abs() < 1e-6 {
                    f64::NAN
                } else {
                    at_x(run, Y.name, x)
                },
            ]
        })
        .collect();
    // Broken where it runs off past the box near t (the two sides never join).
    let mut left: Vec<[f64; 2]> = pts.iter().copied().filter(|p| p[0] < t).collect();
    let right: Vec<[f64; 2]> = pts.iter().copied().filter(|p| p[0] > t).collect();
    left.push([t, f64::NAN]);
    for side in [left, right] {
        BOX.curve(stage, &side, 0.0035, ink::VIOLET, 0.95);
    }
    let far = at_x(run, Y.name, 1000.);
    stage.tag(
        [BOX.min[0] + 0.02, BOX.min[1] + 0.04],
        format!("y at x = 1000: {}", crate::short(far)),
        ink::INK,
        Anchor::Start,
    );
}

fn rf_plot(run: &Run) -> Plot {
    let (a, b, t) = (run.get_param(0), run.get_param(1), run.get_param(2));
    // y far out: x = 10, 20, … 400.
    let far: Vec<[f64; 2]> = (1..=40)
        .map(|i| {
            let x = 10. * f64::from(i);
            [x, at_x(run, Y.name, x)]
        })
        .collect();
    Plot {
        x: Axis::new("x", 0., 400.),
        y: Axis::around("y", far.iter().map(|p| p[1]).chain([a - 0.5, a + 0.5])),
        series: vec![
            Series::measured("y far out", Trace::Dots, far, ink::VIOLET),
            Series::theory("a₁", Trace::Level, vec![[0., a]]),
            Series::law("by hand", 10., 400., 40, |x| (a * x + b) / (x - t)),
        ],
    }
}

fn rf_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, t) = (run.get_param(0), run.get_param(2));
    let x = (t + 3.).min(XS.1 - 0.5);
    algebra::places(
        run,
        &[
            Y.at(g([x, at_x(run, Y.name, x)])),
            BOTTOM.at(g([t, YS.0 + 1.])),
            A.at(g([XS.0 + 1., a])),
            TOP.at(g([
                if a == 0. {
                    0.
                } else {
                    (-run.get_param(1) / a).clamp(XS.0, XS.1)
                },
                0.,
            ])),
            TAIL.at(g([XS.1 - 1., at_x(run, Y.name, XS.1 - 1.)])),
        ],
    )
}

pub static RATIONAL_FUNCTION_SPEC: Spec =
    Spec::new(rational_function_form, rf_rows, rf_draw, rf_plot, rf_places);

pub const RATIONAL_FUNCTION: Lens = Lens {
    formula: Some("rational-function"),
    params: RF_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("rational-function", |_| {
        formed(&RATIONAL_FUNCTION_SPEC, RF_PARAMS)
    })
};
