use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::{polynomial_in, polynomial_value};
use crate::math::functions::point_of;
use crate::math::number::{at_x, formed, given, held_on};
use crate::units::count::Points;
use crate::units::{One, Pure, Q, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the leading number aₙ (n = 3 here), and the three zeros.
const LEAD: Slider<Pure> = Slider::new(0, Range::new("leading number", -2., 2., 0.5).sym("a_n"));
const R1: Slider<Pure> = Slider::new(1, Range::new("first zero", -3., 3., -2.).sym("r₁"));
const R2: Slider<Pure> = Slider::new(2, Range::new("second zero", -3., 3., 0.5).sym("r₂"));
const R3: Slider<Pure> = Slider::new(3, Range::new("third zero", -3., 3., 2.5).sym("r₃"));

pub(crate) const PF_PARAMS: &[Param] = &[LEAD.param, R1.param, R2.param, R3.param];

/// The letters of the form.
const A: Letter<Pure> = Letter::new("a");
const LR1: Letter<Pure> = Letter::new("r₁");
const LR2: Letter<Pure> = Letter::new("r₂");
const LR3: Letter<Pure> = Letter::new("r₃");
const X: Letter<Pure> = Letter::new("x");
const LEADING: Letter<Pure> = Letter::new("a·x³");
const T0: Letter<Pure> = Letter::new("−a·r₁r₂r₃");
const P: Letter<Pure> = Letter::new("p(x)");
const FACTORED: Letter<Pure> = Letter::new("a(x − r₁)(x − r₂)(x − r₃)");

/// A polynomial function as a form: the cubic multiplied out,
/// p(x) = a·x³ − a(r₁ + r₂ + r₃)·x² + a(r₁r₂ + r₁r₃ + r₂r₃)·x − a·r₁r₂r₃, at every x; its
/// leading term a·x³ alone, which it comes to follow far out; and the same as its factors.
pub fn polynomial_function_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(LEAD, A);
    let r1 = f.slider(R1, LR1);
    let r2 = f.slider(R2, LR2);
    let r3 = f.slider(R3, LR3);
    let x = f.named(f.axis::<Pure>(0), X);
    let zero = f.number(0.);
    // The leading term alone is a polynomial too: one part with p.
    let lead = f.named(polynomial_in(&f, x, &[zero, zero, zero, a]), LEADING);
    let s1 = f.sum(&[r1, r2, r3]);
    let minus = f.number(-1.);
    let s2 = f.sum(&[r1 * r2, r1 * r3, r2 * r3]);
    let t0 = f.named(f.mul3(minus, a, f.mul3(r1, r2, r3)), T0);
    let p = f.named(
        polynomial_in(&f, x, &[t0, a * s2, f.mul3(minus, a, s1), a]),
        P,
    );
    f.join(p, lead);
    f.named(f.mul4(a, x - r1, x - r2, x - r3), FACTORED);
    f.root(p);
    f.finish()
}

/// The polynomial function's own law, as a part of another lens's form: c₀ + c₁·x + c₂·x² +
/// … at `x` (the coefficients lowest power first; the polynomials' own law), marked there as
/// this lens.
pub fn polynomial<'b, T: Unit>(f: &'b Build<T>, x: N<'b, One>, c: &[N<'b, One>]) -> N<'b, One> {
    f.part("polynomial-function", "the polynomial", 0., || {
        polynomial_in(f, x, c)
    })
}

/// [`polynomial`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    let c = [f.number(1.), f.number(-2.), f.number(0.5)];
    polynomial(&f, f.number(1.5), &c);
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("polynomial-function");

/// The polynomial function's own law, as a law called: c₀ + c₁·x + c₂·x² + … at `x`, the
/// coefficients lowest power first (the polynomials' own law).
pub fn polynomial_at(c: &[f64], x: f64) -> f64 {
    LAW.gives(polynomial_value(c, x))
}

const XS: (f64, f64) = (-4., 4.);

/// The x's at which p changes sign, from the form, sampled finely across the box.
fn sign_changes(run: &Run) -> Vec<f64> {
    let n = 800;
    let xs: Vec<f64> = (0..=n)
        .map(|i| XS.0 + (XS.1 - XS.0) * f64::from(i) / f64::from(n))
        .collect();
    let mut out = Vec::new();
    let mut last: Option<(f64, f64)> = None;
    for x in xs {
        let y = at_x(run, P.name, x);
        if let Some((px, py)) = last
            && py * y < 0.
        {
            out.push(px - py * (x - px) / (y - py));
        }
        if y != 0. {
            last = Some((x, y));
        } else {
            out.push(x);
            last = None;
        }
    }
    out
}

/// The zeros, each counted once.
fn distinct(run: &Run) -> usize {
    let mut r: Vec<f64> = [R1, R2, R3].map(|s| run.slider(s).value()).to_vec();
    r.sort_by(f64::total_cmp);
    r.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    r.len()
}

/// Zero, where a factor is.
const ZERO: Q<Pure> = Q::new(0.);

/// Far out, p at x = 50 against its factors multiplied by hand, and over its leading term
/// against the same; p at each zero against zero; how often it changes sign, and how many
/// zeros it has (a zero met twice only touches).
fn pf_rows(run: &Run) -> Vec<Observable> {
    let a = run.slider(LEAD).value();
    let r = [R1, R2, R3].map(|s| run.slider(s).value());
    let far = 50.;
    let law_far = r.iter().fold(a, |acc, ri| acc * (far - ri));
    // p far out, read off its graph (the graph's own law).
    let (_, p_far) = point_of(|u| at_x(run, P.name, u), far);
    let mut out = vec![
        Row::new("p at x = 50", given::<Pure>(p_far))
            .against(given(law_far))
            .row(),
    ];
    let lead_far = at_x(run, LEADING.name, far);
    if a != 0. && lead_far != 0. {
        out.push(
            Row::new(
                "p at x = 50 over a·x³ there",
                given::<Pure>(p_far / lead_far),
            )
            .against(given(law_far / (a * far.powi(3))))
            .row(),
        );
    }
    for (name, ri) in ["p at r₁", "p at r₂", "p at r₃"].into_iter().zip(&r) {
        out.push(
            Row::new(name, given(at_x(run, P.name, *ri)))
                .against(ZERO)
                .row(),
        );
    }
    out.push(
        Row::new(
            "changes of sign",
            given::<Points>(sign_changes(run).len() as f64),
        )
        .row(),
    );
    out.push(Row::new("distinct zeros", given::<Points>(distinct(run) as f64)).row());
    out
}

fn ys(run: &Run) -> (f64, f64) {
    let pts = crate::curve(XS.0, XS.1, 80, |x| at_x(run, P.name, x));
    let (lo, hi) = pts
        .iter()
        .fold((-1f64, 1f64), |(l, h), p| (l.min(p[1]), h.max(p[1])));
    let (lo, hi) = (lo.max(-30.), hi.min(30.));
    let pad = (hi - lo) * 0.08;
    (lo - pad, hi + pad)
}

/// The graph paper: the heights shown [`ys`].
fn frame(run: &Run) -> Frame {
    Frame::in_box([0.12, 0.14], [1.48, 0.86], XS, ys(run))
}

fn pf_draw(run: &Run, stage: &mut Stage) {
    let fr = frame(run);
    let g = |p| held_on(&fr, p);
    stage.rect(fr.min, fr.max, 0.003, ink::WALL, 0.25, 0.);
    stage.line(g([0., fr.y.0]), g([0., fr.y.1]), 0.0015, ink::DIM, 1., 0.);
    // The sign of p along the axis, from the form: above zero warm, below cool.
    let n = 160;
    for i in 0..n {
        let (u, v) = (
            XS.0 + (XS.1 - XS.0) * f64::from(i) / f64::from(n),
            XS.0 + (XS.1 - XS.0) * f64::from(i + 1) / f64::from(n),
        );
        let y = at_x(run, P.name, (u + v) / 2.);
        let color = if y > 0. { ink::WARM } else { ink::COOL };
        stage.line(g([u, 0.]), g([v, 0.]), 0.005, color, 0.8, 0.2);
    }
    // The leading term alone, faint; p itself bright.
    for (name, color, half, alpha) in [
        ("a·x³", ink::DIM, 0.002, 0.8),
        ("p(x)", ink::VIOLET, 0.0035, 0.95),
    ] {
        let pts = crate::curve(XS.0, XS.1, 160, |x| at_x(run, name, x));
        fr.curve(stage, &pts, half, color, alpha);
    }
    let changes = sign_changes(run);
    for &z in &changes {
        stage.disc(g([z, 0.]), 0.012, ink::INK, 1., 0.7);
    }
    for i in 1..=3 {
        let r = run.get_param(i);
        stage.ring(g([r, 0.]), 0.018, 0.0025, ink::GOLD, 0.9, 0.);
    }
    stage.tag(
        [fr.min[0] + 0.02, fr.min[1] + 0.04],
        format!("{} changes of sign, {} zeros", changes.len(), distinct(run)),
        ink::INK,
        Anchor::Start,
    );
}

fn pf_plot(run: &Run) -> Plot {
    // p over its leading term, out to x = 40: it comes to 1.
    let ratio: Vec<[f64; 2]> = (1..=40)
        .map(|i| {
            let x = f64::from(i);
            [x, at_x(run, P.name, x) / at_x(run, LEADING.name, x)]
        })
        .collect();
    Plot {
        x: Axis::new("x", 0., 40.),
        y: Axis::around("p over a·x³", ratio.iter().map(|p| p[1]).chain([0., 2.])),
        series: vec![
            Series::measured("p over a·x³", Trace::Dots, ratio, ink::VIOLET),
            Series::theory("1", Trace::Level, vec![[0., 1.]]),
        ],
    }
}

fn pf_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = XS.1 - 0.4;
    let left = XS.0 + 0.4;
    let fr = frame(run);
    let g = |p| held_on(&fr, p);
    algebra::places(
        run,
        &[
            P.at(g([x, at_x(run, P.name, x)])),
            LEADING.at(g([left, at_x(run, LEADING.name, left)])),
            LR1.at(g([run.get_param(1), 0.])),
            LR2.at(g([run.get_param(2), 0.])),
            LR3.at(g([run.get_param(3), 0.])),
            T0.at(g([0., at_x(run, P.name, 0.)])),
        ],
    )
}

pub static POLYNOMIAL_FUNCTION_SPEC: Spec = Spec::new(
    polynomial_function_form,
    pf_rows,
    pf_draw,
    pf_plot,
    pf_places,
);

pub const POLYNOMIAL_FUNCTION: Lens = Lens {
    formula: Some("polynomial-function"),
    params: PF_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("polynomial-function", |_| {
        formed(&POLYNOMIAL_FUNCTION_SPEC, PF_PARAMS)
    })
};
