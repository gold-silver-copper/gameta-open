use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::spread_out;
use crate::math::number::{caption, formed, given, held_on, paper, to_the_real, values_with};
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the coefficients, the constant first (a₀ … aₙ, as the law writes them, n = 3
/// here), and x.
const A0: Slider<Pure> = Slider::new(0, Range::new("constant", -3., 3., 1.).sym("a_0"));
const A1: Slider<Pure> = Slider::new(1, Range::new("times x", -3., 3., -2.).sym("a_1"));
const A2: Slider<Pure> = Slider::new(2, Range::new("times x squared", -2., 2., 0.5).sym("a_2"));
const A3: Slider<Pure> = Slider::new(3, Range::new("times x cubed", -1., 1., 0.5).sym("a_n"));
const XS_: Slider<Pure> = Slider::new(4, Range::new("x", -3., 3., 1.5).sym("x"));

pub(crate) const POLY_PARAMS: &[Param] = &[A0.param, A1.param, A2.param, A3.param, XS_.param];

/// The letters of the form.
const X: Letter<Pure> = Letter::new("x");
const COEFFICIENT: [Letter<Pure>; TERMS] = [
    Letter::new("a₀"),
    Letter::new("a₁"),
    Letter::new("a₂"),
    Letter::new("a₃"),
];
const TERM: [Letter<Pure>; TERMS] = [
    Letter::new("a₀ term"),
    Letter::new("a₁·x"),
    Letter::new("a₂·x²"),
    Letter::new("a₃·x³"),
];
const P: Letter<Pure> = Letter::new("p(x)");

/// The terms: x to the 0, 1, 2 and 3.
const TERMS: usize = 4;

/// A polynomial as a form: a₀ + a₁·x + a₂·x² + a₃·x³, each term a number times a power of x
/// (the power's own law), x taken out of every term after the constant (the expressions'
/// own law, read backwards): a₀ + x·(a₁ + a₂·x + a₃·x²).
pub fn polynomials_form() -> Form {
    let f = Build::<Pure>::new();
    let x = f.slider(XS_, X);
    let c = [A0, A1, A2, A3]
        .into_iter()
        .zip(COEFFICIENT)
        .map(|(s, l)| f.slider(s, l))
        .collect::<Vec<_>>();
    let (terms, p) = nested(&f, x, &c);
    for (t, l) in terms.into_iter().zip(TERM) {
        f.named(t, l);
    }
    let p = f.named(p, P);
    f.root(p);
    f.finish()
}

/// c₀ + c₁·x + c₂·x² + …: each term, cₖ·xᵏ, x to the k by the power's own law (one part
/// however many); and the polynomial, x taken out of every term after the first,
/// c₀ + x·(c₁ + c₂·x + …) (the expressions' own law).
fn nested<'b, T: Unit>(
    f: &'b Build<T>,
    x: N<'b, One>,
    c: &[N<'b, One>],
) -> (Vec<N<'b, One>>, N<'b, One>) {
    let mut first: Option<N<'b, One>> = None;
    let mut power = |k: usize| {
        let p = to_the_real(f, x, f.number(k as f64));
        match first {
            Some(q) => f.join(p, q),
            None => first = Some(p),
        }
        p
    };
    let terms: Vec<N<'b, One>> = c.iter().enumerate().map(|(k, ck)| *ck * power(k)).collect();
    // Inside the brackets: c₁ + c₂·x + c₃·x² + …, each power one lower.
    let inner: Vec<N<'b, One>> = c
        .iter()
        .enumerate()
        .skip(2)
        .map(|(k, ck)| *ck * power(k - 1))
        .collect();
    let (c0, c1) = (
        c.first().copied().unwrap_or_else(|| f.number(0.)),
        c.get(1).copied().unwrap_or_else(|| f.number(0.)),
    );
    let rest = inner.into_iter().fold(f.number(0.), |s, t| s + t);
    (terms, c0 + spread_out(f, x, c1, rest))
}

/// The polynomials' own law, as a part of another lens's form: c₀ + c₁·x + c₂·x² + … at `x`
/// (the coefficients lowest power first), marked there as this lens.
pub fn polynomial_in<'b, T: Unit>(f: &'b Build<T>, x: N<'b, One>, c: &[N<'b, One>]) -> N<'b, One> {
    f.part("polynomials", "the polynomial", 0., || nested(f, x, c).1)
}

/// [`polynomial_in`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    let c = [f.number(1.), f.number(-2.), f.number(0.5)];
    polynomial_in(&f, f.number(1.5), &c);
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("polynomials");

/// The polynomials' own law, as a law called: c₀ + c₁·x + c₂·x² + … at `x`, the
/// coefficients lowest power first.
pub fn polynomial_value(c: &[f64], x: f64) -> f64 {
    LAW.gives(c.iter().rev().fold(0., |acc, ck| acc * x + ck))
}

/// The coefficients, the constant first.
fn coefficients(run: &Run) -> [f64; TERMS] {
    [A0, A1, A2, A3].map(|c| run.slider(c).value())
}

/// p at `x` by Horner's nesting, apart from the form.
fn horner(c: &[f64; TERMS], x: f64) -> f64 {
    c.iter().rev().fold(0., |acc, ci| acc * x + ci)
}

/// The form's values with its x set to `x`.
fn values_at(run: &Run, x: f64) -> Vec<f64> {
    values_with(run, 4, x)
}

/// p at `x`, from the form.
fn p_at(run: &Run, x: f64) -> f64 {
    values_at(run, x)
        .get(run.form.root)
        .copied()
        .unwrap_or(f64::NAN)
}

/// Each term at the slider's x, from the form: aₖ·xᵏ for k = 0..3.
fn terms(run: &Run) -> Vec<f64> {
    TERM.iter().map(|l| run.get(l.name)).collect()
}

/// The form's p(x) against Horner's nesting by hand; each term the form adds, and the degree.
fn poly_rows(run: &Run) -> Vec<Observable> {
    let c = coefficients(run);
    let x = run.slider(XS_).value();
    let degree = c.iter().rposition(|v| *v != 0.).unwrap_or(0);
    let mut out = vec![
        Row::new("p(x)", run.q(P))
            .against(given(horner(&c, x)))
            .row(),
    ];
    // Each term against aₖ·xᵏ worked apart.
    for (k, (t, l)) in terms(run).iter().zip(TERM).enumerate() {
        let apart = c.get(k).copied().unwrap_or(0.) * x.powi(k as i32);
        out.push(
            Row::new(l.name, given::<Pure>(*t))
                .against(given(apart))
                .row(),
        );
    }
    out.push(Row::new("degree", given::<Pure>(degree as f64)).row());
    out
}

const XS: (f64, f64) = (-3., 3.);
const INKS: [[f32; 3]; TERMS] = [ink::MUTED, ink::COOL, ink::GREEN, ink::PINK];

/// The heights the picture shows: around the curve, at most 40 either way.
fn ys(run: &Run) -> (f64, f64) {
    let curve = crate::curve(XS.0, XS.1, 60, |x| p_at(run, x));
    let (lo, hi) = curve
        .iter()
        .fold((-1f64, 1f64), |(a, b), p| (a.min(p[1]), b.max(p[1])));
    let (lo, hi) = (lo.max(-40.), hi.min(40.));
    let pad = (hi - lo) * 0.08;
    (lo - pad, hi + pad)
}

/// The graph paper: the heights shown [`ys`].
fn frame(run: &Run) -> Frame {
    Frame::in_box([0.1, 0.14], [1.08, 0.86], XS, ys(run))
}

fn poly_draw(run: &Run, stage: &mut Stage) {
    let fr = frame(run);
    let (y0, y1) = fr.y;
    paper(stage, &fr);
    let c = coefficients(run);
    // Each term alone, faint, then their sum from the form.
    for (k, (ci, color)) in c.iter().zip(INKS).enumerate() {
        let pts = crate::curve(XS.0, XS.1, 60, |x| ci * x.powi(k as i32));
        fr.curve(stage, &pts, 0.0018, color, 0.45);
    }
    let pts = crate::curve(XS.0, XS.1, 120, |x| p_at(run, x));
    fr.curve(stage, &pts, 0.0035, ink::VIOLET, 0.95);
    let x = run.get_param(4);
    let p = run.get("p(x)");
    stage.line(
        held_on(&fr, [x, y0]),
        held_on(&fr, [x, y1]),
        0.0012,
        ink::DIM,
        0.8,
        0.,
    );
    stage.disc(held_on(&fr, [x, p]), 0.013, ink::INK, 1., 0.8);
    // The terms at x stacked one on the next, each up or down as its value from the form.
    let col = 1.28;
    let scale = |v: f64| held_on(&fr, [0., v])[1];
    let mut base = 0.;
    for (k, (t, color)) in terms(run).iter().zip(INKS).enumerate() {
        let top = base + t;
        let xk = col - 0.06 + k as f32 * 0.04;
        if t.abs() > 1e-9 {
            stage.arrow([xk, scale(base)], [xk, scale(top)], 0.004, color, 0.95, 0.3);
        }
        base = top;
    }
    stage.line(
        [col - 0.1, scale(0.)],
        [col + 0.12, scale(0.)],
        0.002,
        ink::DIM,
        1.,
        0.,
    );
    stage.line(
        [col - 0.1, scale(p)],
        [col + 0.12, scale(p)],
        0.002,
        ink::INK,
        0.9,
        0.,
    );
    stage.tag(
        [col + 0.13, scale(p)],
        crate::short(p),
        ink::INK,
        Anchor::Start,
    );
    caption(
        stage,
        [fr.min[0], 0.86],
        format!("x = {}", crate::short(x)),
        ink::MUTED,
        Anchor::Start,
    );
}

fn poly_plot(run: &Run) -> Plot {
    let curve = crate::curve(XS.0, XS.1, 80, |x| p_at(run, x));
    let (y0, y1) = ys(run);
    Plot {
        x: Axis::new("x", XS.0, XS.1),
        y: Axis::new("p(x)", y0, y1),
        series: vec![
            Series::measured("p(x)", Trace::Line, curve, ink::VIOLET),
            Series::theory(
                "by Horner's nesting",
                Trace::Dots,
                crate::curve(XS.0, XS.1, 12, |x| horner(&coefficients(run), x)),
            ),
            Series::measured(
                "at this x",
                Trace::Dots,
                vec![[run.get_param(4), run.get("p(x)")]],
                ink::INK,
            ),
        ],
    }
}

fn poly_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = run.get_param(4);
    let p = run.get("p(x)");
    let first = terms(run).first().copied().unwrap_or(0.);
    let fr = frame(run);
    let scale = |v: f64| held_on(&fr, [0., v])[1];
    algebra::places(
        run,
        &[
            P.at(held_on(&fr, [x, p])),
            X.at(held_on(&fr, [x, fr.y.0])),
            TERM[0].at([1.22, (scale(0.) + scale(first)) / 2.]),
        ],
    )
}

pub static POLYNOMIALS_SPEC: Spec = Spec::new(
    polynomials_form,
    poly_rows,
    poly_draw,
    poly_plot,
    poly_places,
);

pub const POLYNOMIALS: Lens = Lens {
    formula: Some("polynomial"),
    params: POLY_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("polynomials", |_| formed(&POLYNOMIALS_SPEC, POLY_PARAMS))
};
