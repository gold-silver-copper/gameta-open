//! Functions as vectors: the inner product of two functions on 0..2π is the area under their
//! product, ⟨f, g⟩ = ∫ f·g dx (for the pulse f, 1 up to w, the area under g up to w). Sines of different whole rates are at right angles (the area
//! under their product is 0), and a function's part along sin kx is ⟨f, sin kx⟩/⟨sin kx, sin kx⟩
//! times it, as a vector's part along another.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::math::calculus::area_under;
use crate::math::fourier_pde::{against_where_seen, square_coefficient};
use crate::math::linear::projection_of;
use crate::math::number::at_x;
use crate::math::pure;
use crate::math::trigonometry::sine;
use crate::math::vector_calculus::joined_as_one;
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};
use std::f64::consts::{PI, TAU};

const RATE_OF_THE_SINE: Slider<Pure> = Slider::new(
    0,
    Range::new("rate of the sine", 1., 8., 1.).whole().sym("k"),
);
const RATE_OF_THE_OTHER_SINE: Slider<Pure> = Slider::new(
    1,
    Range::new("rate of the other sine", 1., 8., 3.)
        .whole()
        .sym("j"),
);
const WIDTH_OF_THE_PULSE: Slider<Pure> =
    Slider::new(2, Range::new("width of the pulse", 0.5, 5.5, 2.).sym("w"));

pub const ORTHO_PARAMS: &[Param] = &[
    RATE_OF_THE_SINE.param,
    RATE_OF_THE_OTHER_SINE.param,
    WIDTH_OF_THE_PULSE.param,
];

const F_X: Letter<Pure> = Letter::new("f(x)");
const W: Letter<Pure> = Letter::new("w");
const SIN_KX: Letter<Pure> = Letter::new("sin kx");
const B_K_SIN_KX: Letter<Pure> = Letter::new("b(k)·sin kx");
const B_K: Letter<Pure> = Letter::new("b(k)");
const F_SIN_KX: Letter<Pure> = Letter::new("f·sin kx");
const F_SIN_KX_: Letter<Pure> = Letter::new("⟨f, sin kx⟩");
const SIN_JX: Letter<Pure> = Letter::new("sin jx");
const SIN_JX_SIN_KX: Letter<Pure> = Letter::new("sin jx·sin kx");
const SIN_JX_SIN_KX_: Letter<Pure> = Letter::new("⟨sin jx, sin kx⟩");
const SIN_KX_SIN_KX: Letter<Pure> = Letter::new("⟨sin kx, sin kx⟩");
const F_F: Letter<Pure> = Letter::new("⟨f, f⟩");
const X: Letter<Pure> = Letter::new("x");

/// ⟨f, g⟩ = ∫ f·g dx over `lo`..`hi`, the coordinate `x` (the integral's own law): the
/// orthogonal functions' lens and its entry both compute through it.
fn inner<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    f: N<'b, One>,
    g: N<'b, One>,
    x: N<'b, One>,
    [lo, hi]: [N<'b, One>; 2],
) -> N<'b, One> {
    area_under(b, f * g, x, lo, hi)
}

/// The orthogonal functions' own law, as a part of another lens's form: the inner product
/// ⟨f, g⟩ = ∫ f·g dx of two fields of the coordinate `x` over `lo`..`hi`, marked there as this
/// lens.
pub fn inner_product<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    f: N<'b, One>,
    g: N<'b, One>,
    x: N<'b, One>,
    span: [N<'b, One>; 2],
) -> N<'b, One> {
    b.part(
        "orthogonal-functions",
        "the functions' inner product",
        0.,
        || inner(b, f, g, x, span),
    )
}

/// [`inner_product`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let x = b.axis::<Pure>(0);
    inner_product(&b, x, x * x, x, [b.number(0.), b.number(1.)]);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("orthogonal-functions");

/// The orthogonal functions' own law, as a law called: ⟨f, g⟩ = ∫ f·g from `a` to `b` (the
/// integral's own law, `steps` pieces).
pub fn inner_of(
    f: impl Fn(f64) -> f64,
    g: impl Fn(f64) -> f64,
    a: f64,
    b: f64,
    steps: usize,
) -> f64 {
    LAW.gives(crate::math::calculus::area_of(|x| f(x) * g(x), a, b, steps))
}

/// The pulse f = [x < w], the sines sin kx and sin jx (the sine's own law) as fields of x on
/// 0..2π, and their inner products as definite integrals (the integral's own law); f's part
/// along sin kx.
pub fn ortho_form() -> Form {
    let b = Build::<Pure>::new();
    let k = b.slider(RATE_OF_THE_SINE, Letter::new("k"));
    let j = b.slider(RATE_OF_THE_OTHER_SINE, Letter::new("j"));
    let w = b.slider(WIDTH_OF_THE_PULSE, W);
    let x = b.named(b.axis::<Pure>(0), X);
    b.hush(x);
    let pulse = b.named(b.less(x, w), F_X);
    let sk = b.named(sine(&b, k * x), SIN_KX);
    let sj = b.named(sine(&b, j * x), SIN_JX);
    b.join(sj, sk);
    b.hush(sj);
    let zero = b.zero::<One>();
    let tau = b.constant::<Pure>(TAU, "2π");
    b.hush(b.named(pulse * sk, F_SIN_KX));
    // f is 1 up to w and 0 past it: the area under f·sin kx is the area under sin kx to w.
    let one = b.number(1.);
    let dot = b.named(inner(&b, one, sk, x, [zero, w]), F_SIN_KX_);
    b.hush(b.named(sj * sk, SIN_JX_SIN_KX));
    let djk = b.named(inner(&b, sj, sk, x, [zero, tau]), SIN_JX_SIN_KX_);
    let dkk = b.named(inner(&b, sk, sk, x, [zero, tau]), SIN_KX_SIN_KX);
    let dff = b.named(inner(&b, one, one, x, [zero, w]), F_F);
    b.hush(dff);
    // The other sine's own size, read as a row: no card of its own.
    let djj = b.name::<Pure>(inner(&b, sj, sj, x, [zero, tau]), "⟨sin jx, sin jx⟩");
    b.hush(djj);
    joined_as_one(&b, &[dot, djk, dkk, dff, djj]);
    let coef = b.named(dot / dkk, B_K);
    b.hush(b.named(coef * sk, B_K_SIN_KX));
    b.root(coef);
    b.finish()
}

/// b(k) again, by projecting f's samples on sin kx's (the projection's own law): the shadow's
/// size over the sine's.
fn by_projection(run: &Run) -> f64 {
    const SAMPLES: usize = 400;
    let (k, w) = (run.get_param(0), run.get_param(2));
    let at = |i: usize| TAU * (i as f64 + 0.5) / SAMPLES as f64;
    let f: [f64; SAMPLES] = std::array::from_fn(|i| if at(i) < w { 1. } else { 0. });
    let s: [f64; SAMPLES] = std::array::from_fn(|i| (k * at(i)).sin());
    let shadow = projection_of(f, s);
    let across: f64 = shadow.iter().zip(&s).map(|(p, q)| p * q).sum();
    let size: f64 = s.iter().map(|q| q * q).sum();
    across / size
}

/// The square wave's part along sin(m·x), m = 2k − 1 (an odd rate), by Fourier's own law,
/// against the inner product (1/π)·⟨square, sin mx⟩ worked out apart.
fn fourier_part(run: &Run) -> (f64, f64) {
    let m = 2. * run.get_param(0).round().max(1.) - 1.;
    let apart = (1. - (m * PI).cos()) * 2. / (m * PI);
    (square_coefficient(m as u32), apart)
}

/// The law: b(k) = (1/π)∫₀ʷ sin kx dx = (1 − cos kw)/(kπ).
pub fn pulse_sine(k: f64, w: f64) -> f64 {
    (1. - (k * w).cos()) / (k * PI)
}

fn ortho_rows(run: &Run) -> Vec<Observable> {
    let (k, w) = (run.get_param(0), run.get_param(2));
    let (square, apart) = fourier_part(run);
    vec![
        Row::new("b(k), by projecting the samples", pure(by_projection(run)))
            .against(pure(pulse_sine(k, w)))
            .row(),
        Row::new("the square wave's part along sin((2k − 1)x)", pure(square))
            .against(pure(apart))
            .row(),
        Row::new("b(k), f's part along sin kx", run.q(B_K))
            .against(pure(pulse_sine(k, w)))
            .row(),
        Row::new("⟨sin kx, sin kx⟩", run.q(SIN_KX_SIN_KX))
            .against(pure(PI))
            .row(),
        Row::new("⟨f, f⟩", run.q(F_F)).against(pure(w)).row(),
        Row::new(
            "⟨sin jx, sin jx⟩",
            run.q(Letter::<Pure>::new("⟨sin jx, sin jx⟩")),
        )
        .against(pure(PI))
        .row(),
        // Two sines of different whole rates are square to each other over a turn; one with
        // itself has the size π.
        against_where_seen(
            "⟨sin jx, sin kx⟩",
            run.q(SIN_JX_SIN_KX_).value(),
            if (run.get_param(1) - k).abs() < 0.5 {
                PI
            } else {
                0.
            },
        ),
    ]
}

/// Three graphs of x on 0..2π, one above another: f with sin kx and its part along it; the
/// product f·sin kx; the product sin jx·sin kx. Each its middle line's height.
const LEFT: f32 = 0.3;
const RIGHT: f32 = 1.2;
const ROWS: [f32; 3] = [0.2, 0.5, 0.8];
const HALF: f32 = 0.12;
const POINTS: usize = 72;

fn on(row: usize, x: f64, y: f64) -> [f32; 2] {
    let mid = ROWS.get(row).copied().unwrap_or(0.5);
    [
        LEFT + (RIGHT - LEFT) * (x / TAU) as f32,
        mid - HALF * y.clamp(-1.3, 1.3) as f32,
    ]
}

/// A product drawn as strips from the middle line, gold above and cool below: its area.
fn strips(run: &Run, stage: &mut Stage, row: usize, name: &str) {
    let dx = TAU / POINTS as f64;
    for i in 0..POINTS {
        let x = (i as f64 + 0.5) * dx;
        let v = at_x(run, name, x);
        let c = if v >= 0. { ink::GOLD } else { ink::COOL };
        stage.rect(
            on(row, x - dx / 2., v.max(0.)),
            on(row, x + dx / 2., v.min(0.)),
            0.,
            c,
            0.55,
            0.15,
        );
    }
}

fn curve_of(run: &Run, row: usize, name: &str) -> Vec<[f32; 2]> {
    (0..=POINTS)
        .map(|i| {
            let x = TAU * i as f64 / POINTS as f64;
            on(row, x, at_x(run, name, x))
        })
        .collect()
}

fn ortho_draw(run: &Run, stage: &mut Stage) {
    for row in 0..3 {
        stage.line(
            on(row, 0., 0.),
            on(row, TAU, 0.),
            kit::pen::HAIR,
            ink::MUTED,
            0.8,
            0.,
        );
    }
    stage.path(&curve_of(run, 0, "sin kx"), 0.0015, ink::GOLD, 0.6, 0.);
    kit::glow_path(stage, &curve_of(run, 0, "f(x)"), 0.0025, ink::VIOLET, 1.);
    kit::glow_path(
        stage,
        &curve_of(run, 0, "b(k)·sin kx"),
        0.0025,
        ink::GOLD,
        0.9,
    );
    strips(run, stage, 1, "f·sin kx");
    strips(run, stage, 2, "sin jx·sin kx");
    stage.path(&curve_of(run, 2, "sin jx"), 0.0015, ink::GREEN, 0.7, 0.1);
    kit::glow_path(
        stage,
        &curve_of(run, 2, "sin jx·sin kx"),
        0.002,
        ink::GOLD,
        0.8,
    );
    let x = RIGHT + 0.02;
    for (row, text) in [
        (0, format!("b(k) {}", short(run.get("b(k)")))),
        (1, format!("area {}", short(run.get("⟨f, sin kx⟩")))),
        (2, format!("area {}", short(run.get("⟨sin jx, sin kx⟩")))),
    ] {
        let y = ROWS.get(row).copied().unwrap_or(0.5);
        stage.tag([x, y], text, ink::INK, Anchor::Start);
    }
    for (v, t) in [(0., "0"), (PI, "π"), (TAU, "2π")] {
        let p = on(2, v, 0.);
        stage.tag([p[0], p[1] + HALF + 0.04], t, ink::MUTED, Anchor::Middle);
    }
}

fn ortho_plot(run: &Run) -> Plot {
    let w = run.get_param(2);
    // f's parts along sin kx for every rate up to 8, from the law, and the one the form
    // measures at the rate set.
    let law: Vec<[f64; 2]> = (1..=8)
        .map(|k| [f64::from(k), pulse_sine(f64::from(k), w)])
        .collect();
    let k = run.get_param(0);
    Plot {
        x: Axis::new("rate k", 0.5, 8.5),
        y: Axis::new("b(k)", -0.1, 0.7),
        series: vec![
            Series::theory("(1 − cos kw)/(kπ)", Trace::Bars, law),
            Series::measured(
                "the form",
                Trace::Dots,
                vec![[k, run.get("b(k)")]],
                ink::GOLD,
            ),
        ],
    }
}

fn ortho_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let w = run.get_param(2);
    let peak = PI / (2. * run.get_param(0).max(1.));
    algebra::places(
        run,
        &[
            F_X.at(on(0, w / 2., 1.)),
            W.at(on(0, w, 0.5)),
            SIN_KX.at(on(0, peak, at_x(run, "sin kx", peak))),
            B_K_SIN_KX.at(on(0, TAU * 0.8, at_x(run, "b(k)·sin kx", TAU * 0.8))),
            B_K.at([RIGHT + 0.05, ROWS[0]]),
            F_SIN_KX.at(on(1, peak, at_x(run, "f·sin kx", peak))),
            F_SIN_KX_.at([RIGHT + 0.05, ROWS[1]]),
            SIN_JX.at(on(2, TAU * 0.3, 0.)),
            SIN_JX_SIN_KX.at(on(2, TAU * 0.6, at_x(run, "sin jx·sin kx", TAU * 0.6))),
            SIN_JX_SIN_KX_.at([RIGHT + 0.05, ROWS[2]]),
            SIN_KX_SIN_KX.at(on(0, TAU * 0.95, 0.)),
            F_F.at(on(0, w * 0.2, 0.5)),
            X.at(on(2, TAU * 0.9, 0.)),
        ],
    )
}

/// The cards read the functions at x = 1.
fn ortho_after(run: &mut Run) {
    run.here = [1., 0., 0.];
}

pub static ORTHO_SPEC: Spec = Spec {
    after: Some(ortho_after),
    ..Spec::new(ortho_form, ortho_rows, ortho_draw, ortho_plot, ortho_places)
};

pub const ORTHOGONAL_FUNCTIONS: Lens = Lens {
    params: ORTHO_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("orthogonal-functions", |_| {
        Box::new(Algebra::new(&ORTHO_SPEC, ORTHO_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn at(k: f64, j: f64, w: f64) -> Algebra {
        let mut m = Algebra::new(&ORTHO_SPEC, ORTHO_PARAMS);
        m.set(&[k, j, w]);
        m.step(crate::dt!(0.05));
        m
    }

    #[test]
    fn sines_are_at_right_angles_and_a_part_along_one_is_the_projection() {
        for k in 1..=8 {
            for j in 1..=8 {
                let m = at(f64::from(k), f64::from(j), 2.);
                let want = if j == k { PI } else { 0. };
                let got = m.run.get("⟨sin jx, sin kx⟩");
                assert!((got - want).abs() < 1e-6, "{j} {k}: {got}");
            }
        }
        // The pulse's sine parts against the sine integral done by hand, a midpoint sum apart.
        for &(k, w) in &[(1., 2.), (3., 0.7), (5., 4.4)] {
            let m = at(k, 1., w);
            let n = 200_000;
            let by_hand = (0..n)
                .map(|i| (f64::from(i) + 0.5) * w / f64::from(n))
                .map(|x| (k * x).sin())
                .sum::<f64>()
                * w
                / f64::from(n)
                / PI;
            assert!((m.run.get("b(k)") - by_hand).abs() < 1e-6, "{k} {w}");
            assert!((m.run.get("⟨f, f⟩") - w).abs() < 1e-9);
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_projection() {
        crate::math::vector_calculus::every_part_moves_a_row(
            &ORTHOGONAL_FUNCTIONS,
            &ORTHO_SPEC,
            ORTHO_PARAMS,
        );
    }
}
