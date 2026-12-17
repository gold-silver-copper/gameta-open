use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::polynomial_in;
use crate::math::number::{formed, given, held_on, paper, times_in, value_of, values_with};
use crate::units::{Pure, Q};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the two zeros, and x.
const R1: Slider<Pure> = Slider::new(0, Range::new("first zero", -4., 4., -1.).sym("r₁"));
const R2: Slider<Pure> = Slider::new(1, Range::new("second zero", -4., 4., 3.).sym("r₂"));
const XS_: Slider<Pure> = Slider::new(2, Range::new("x", -5., 5., 2.).sym("x"));

pub(crate) const FACTOR_PARAMS: &[Param] = &[R1.param, R2.param, XS_.param];

/// The letters of the form.
const LR1: Letter<Pure> = Letter::new("r₁");
const LR2: Letter<Pure> = Letter::new("r₂");
const X: Letter<Pure> = Letter::new("x");
const U: Letter<Pure> = Letter::new("x − r₁");
const V: Letter<Pure> = Letter::new("x − r₂");
const PROD: Letter<Pure> = Letter::new("(x − r₁)·(x − r₂)");
const S: Letter<Pure> = Letter::new("r₁ + r₂");
const MINUS: Letter<Pure> = Letter::new("−(r₁ + r₂)");
const QQ: Letter<Pure> = Letter::new("r₁·r₂");
const EXP: Letter<Pure> = Letter::new("x² − (r₁ + r₂)·x + r₁·r₂");

/// Factoring as a form: the product of two lines, (x − r₁)·(x − r₂), and the same multiplied
/// out, the polynomial x² − (r₁ + r₂)·x + r₁·r₂ (the polynomials' own law); the product is
/// zero just where a factor is. The product is multiplication's own law.
pub fn factoring_form() -> Form {
    let f = Build::<Pure>::new();
    let r1 = f.slider(R1, LR1);
    let r2 = f.slider(R2, LR2);
    let x = f.slider(XS_, X);
    let u = f.named(x - r1, U);
    let v = f.named(x - r2, V);
    let product = f.named(times_in(&f, u, v), PROD);
    let s = f.named(r1 + r2, S);
    let minus = f.named(-s, MINUS);
    let q = f.named(r1 * r2, QQ);
    f.term(q, "the constant, r₁·r₂");
    f.named(polynomial_in(&f, x, &[q, minus, f.number(1.)]), EXP);
    f.root(product);
    f.finish()
}

/// The form's values with its x set to `x`.
fn at_x(run: &Run, x: f64, name: &str) -> f64 {
    value_of(run, &values_with(run, 2, x), name)
}

/// Zero, where a factor is.
const ZERO: Q<Pure> = Q::new(0.);

/// The product and the multiplied-out form against x·x − x·r₂ − r₁·x + r₁·r₂ by hand, and the
/// multiplied-out form at each zero against zero.
fn factor_rows(run: &Run) -> Vec<Observable> {
    let (r1, r2, x) = (run.slider(R1), run.slider(R2), run.slider(XS_));
    // Multiplied out by hand: x·x − x·r₂ − r₁·x + r₁·r₂.
    let law = (x * x - x * r2 - r1 * x + r1 * r2).to();
    vec![
        Row::new("(x − r₁)·(x − r₂)", run.q(PROD))
            .against(law)
            .row(),
        Row::new("multiplied out", run.q(EXP)).against(law).row(),
        Row::new("at the first zero", given(at_x(run, r1.value(), EXP.name)))
            .against(ZERO)
            .row(),
        Row::new("at the second zero", given(at_x(run, r2.value(), EXP.name)))
            .against(ZERO)
            .row(),
    ]
}

const GRAPH: Frame = Frame::in_box([0.12, 0.14], [1.48, 0.86], XS, YS);
const XS: (f64, f64) = (-5., 5.);
const YS: (f64, f64) = (-12., 20.);

fn g(p: [f64; 2]) -> [f32; 2] {
    held_on(&GRAPH, p)
}

fn factor_draw(run: &Run, stage: &mut Stage) {
    let (r1, r2, x) = (run.get_param(0), run.get_param(1), run.get_param(2));
    paper(stage, &GRAPH);
    // The two factors, each a line through its zero, and their product, from the form.
    for (name, color, half) in [
        ("x − r₁", ink::COOL, 0.002),
        ("x − r₂", ink::GOLD, 0.002),
        (PROD.name, ink::VIOLET, 0.0035),
    ] {
        let pts = crate::curve(XS.0, XS.1, 100, |v| at_x(run, v, name));
        GRAPH.curve(stage, &pts, half, color, 0.9);
    }
    for r in [r1, r2] {
        stage.disc(g([r, 0.]), 0.013, ink::INK, 1., 0.7);
    }
    // At the slider's x: each factor's height, and the product's.
    let (u, v, p) = (run.get("x − r₁"), run.get("x − r₂"), run.get(PROD.name));
    stage.line(g([x, YS.0]), g([x, YS.1]), 0.0012, ink::DIM, 0.8, 0.);
    for (h, color) in [(u, ink::COOL), (v, ink::GOLD), (p, ink::VIOLET)] {
        stage.disc(g([x, h]), 0.011, color, 1., 0.6);
    }
    stage.tag(
        [GRAPH.min[0] + 0.02, GRAPH.min[1] + 0.05],
        format!(
            "{} × {} = {}",
            crate::short(u),
            crate::short(v),
            crate::short(p)
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn factor_plot(run: &Run) -> Plot {
    let product = crate::curve(XS.0, XS.1, 80, |v| at_x(run, v, PROD.name));
    let expanded: Vec<[f64; 2]> = (0..=20)
        .map(|i| {
            let v = XS.0 + (XS.1 - XS.0) * f64::from(i) / 20.;
            [v, at_x(run, v, EXP.name)]
        })
        .collect();
    Plot {
        x: Axis::new("x", XS.0, XS.1),
        y: Axis::new("value", YS.0, YS.1),
        series: vec![
            Series::measured("product of the factors", Trace::Line, product, ink::VIOLET),
            Series::measured("multiplied out", Trace::Dots, expanded, ink::GOLD),
            Series::theory("zero", Trace::Level, vec![[0., 0.]]),
        ],
    }
}

fn factor_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (r1, r2, x) = (run.get_param(0), run.get_param(1), run.get_param(2));
    algebra::places(
        run,
        &[
            U.at(g([XS.1 - 0.5, at_x(run, XS.1 - 0.5, "x − r₁")])),
            V.at(g([XS.0 + 0.5, at_x(run, XS.0 + 0.5, "x − r₂")])),
            PROD.at(g([x, run.get(PROD.name)])),
            LR1.at(g([r1, 0.])),
            LR2.at(g([r2, 0.])),
            QQ.at(g([0., run.get(QQ.name)])),
            EXP.at(g([(r1 + r2) / 2., at_x(run, (r1 + r2) / 2., EXP.name)])),
        ],
    )
}

pub static FACTORING_SPEC: Spec = Spec::new(
    factoring_form,
    factor_rows,
    factor_draw,
    factor_plot,
    factor_places,
);

pub const FACTORING: Lens = Lens {
    formula: Some("difference-of-squares"),
    params: FACTOR_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("factoring", |_| formed(&FACTORING_SPEC, FACTOR_PARAMS))
};
