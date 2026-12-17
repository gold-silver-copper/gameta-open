//! The Fourier transform: a signal's inner product with every turning e^(iωt),
//! F(ω) = ∫ f(t)·e^(−iωt) dt, a complex number for each rate ω. For a pulse of width a its
//! size is |2 sin(ωa/2)/ω|, first 0 at ω = 2π/a: the narrower the pulse, the wider its rates.

use crate::algebra::{self, Algebra, Build, Complex, Form, Letter, Run, Spec};
use crate::math::calculus::to_infinity;
use crate::math::fourier_pde::inner_product;
use crate::math::pure;
use crate::math::series::e_to_the_i;
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};
use std::f64::consts::TAU;

const WIDTH_OF_THE_PULSE: Slider<Pure> =
    Slider::new(0, Range::new("width of the pulse", 0.5, 4., 1.5).sym("a"));
const WHERE_IT_STARTS: Slider<Pure> =
    Slider::new(1, Range::new("where it starts", -2., 1., -0.3).sym("t₀"));
const RATE_READ: Slider<Pure> = Slider::new(2, Range::new("rate read", 0.2, 12., 2.).sym("ω₁"));

pub const TRANSFORM_PARAMS: &[Param] = &[
    WIDTH_OF_THE_PULSE.param,
    WHERE_IT_STARTS.param,
    RATE_READ.param,
];

const F_OMEGA: Letter<Pure> = Letter::new("|F(ω)|");
const OMEGA: Letter<Pure> = Letter::new("ω");
const RE_F_OMEGA: Letter<Pure> = Letter::new("Re F(ω)");
const IM_F_OMEGA: Letter<Pure> = Letter::new("Im F(ω)");
const COS_OMEGA_T: Letter<Pure> = Letter::new("cos ωt");
const MINUS_SIN_OMEGA_T: Letter<Pure> = Letter::new("−sin ωt");
const T: Letter<Pure> = Letter::new("t");
const T0_PLUS_A: Letter<Pure> = Letter::new("t₀ + a");
const A: Letter<Pure> = Letter::new("a");
const T0: Letter<Pure> = Letter::new("t₀");
const OMEGA_1: Letter<Pure> = Letter::new("ω₁");

/// F as a field of the rate ω (coordinate 1): the pulse is 1 from t₀ to t₀ + a, so F(ω) is
/// ∫ e^(−iωt) dt over it (the turning by Euler's formula), t the coordinate 0, its two parts each
/// the pulse's inner product with the turning (the orthogonal functions' own law).
pub fn transform_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.param_as(0, A);
    let t0 = b.param_as(1, T0);
    let _ = b.param_as(2, OMEGA_1);
    let t = b.named(b.axis::<Pure>(0), T);
    let w = b.named(b.axis::<Pure>(1), OMEGA);
    let end = b.named(t0 + a, T0_PLUS_A);
    let turn = e_to_the_i(&b, -(w * t)).name::<Pure, Pure>(&b, "cos ωt", "−sin ωt");
    // The pulse is 1 from t₀ to t₀ + a: its inner product with the turning there.
    let one = b.number(1.);
    let re = inner_product(&b, one, turn.re, t, [t0, end]);
    let im = inner_product(&b, one, turn.im, t, [t0, end]);
    b.join(im, re);
    let f = Complex::new(re, im).name::<Pure, Pure>(&b, "Re F(ω)", "Im F(ω)");
    let size = b.named(f.abs(&b), F_OMEGA);
    b.root(size);
    b.finish()
}

/// The law: F(ω) = e^(−iω(t₀ + a/2))·2 sin(ωa/2)/ω, as [re, im].
pub fn pulse_transform(a: f64, t0: f64, w: f64) -> [f64; 2] {
    let size = if w.abs() < 1e-12 {
        a
    } else {
        2. * (w * a / 2.).sin() / w
    };
    let phase = -w * (t0 + a / 2.);
    [size * phase.cos(), size * phase.sin()]
}

/// The first rate past 0 where |F| comes to 0, by the form's values (0 when it never does).
fn first_zero(run: &Run) -> f64 {
    let size = |w: f64| run.value_of(F_OMEGA, [0., w, 0.]);
    let (n, top) = (150u32, 14.);
    let step = top / f64::from(n);
    let start = size(1e-6);
    let vals: Vec<f64> = (0..=n + 1)
        .map(|i| size(step * f64::from(i).max(1e-6)))
        .collect();
    // The first dip toward 0: a smallest value between two larger, well below the start.
    let val = |k: u32| vals.get(k as usize).copied().unwrap_or(f64::INFINITY);
    let Some(i) = (1..=n).find(|&i| {
        let (a, v, c) = (val(i - 1), val(i), val(i + 1));
        v < a && v <= c && v < 0.1 * start
    }) else {
        return 0.;
    };
    // Then the bottom of that dip, by thirds.
    let (mut lo, mut hi) = (step * f64::from(i - 1), step * f64::from(i + 1));
    for _ in 0..30 {
        let (m1, m2) = (lo + (hi - lo) / 3., hi - (hi - lo) / 3.);
        if size(m1) < size(m2) {
            hi = m2;
        } else {
            lo = m1;
        }
    }
    (lo + hi) / 2.
}

fn transform_after(run: &mut Run) {
    run.here = [0., run.get_param(2), 0.];
}

/// Re F(ω₁) as the integral from t₀ out to infinity of the pulse times cos ω₁t, by the
/// improper integral's own law.
fn to_the_end(run: &Run) -> f64 {
    let (a, t0, w1) = (run.get_param(0), run.get_param(1), run.get_param(2));
    to_infinity(|t| if t < t0 + a { (w1 * t).cos() } else { 0. }, t0)
}

fn transform_rows(run: &Run) -> Vec<Observable> {
    let (a, t0, w1) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let [re, im] = pulse_transform(a, t0, w1);
    vec![
        Row::new("Re F(ω₁), out to infinity", pure(to_the_end(run)))
            .against(pure(re))
            .row(),
        Row::new("Re F(ω₁)", pure(run.value_of(RE_F_OMEGA, [0., w1, 0.])))
            .against(pure(re))
            .row(),
        Row::new("Im F(ω₁)", pure(run.value_of(IM_F_OMEGA, [0., w1, 0.])))
            .against(pure(im))
            .row(),
        Row::new(
            "F(0), the pulse's area",
            pure(run.value_of(RE_F_OMEGA, [0., 1e-9, 0.])),
        )
        .against(pure(a))
        .row(),
        Row::new("width × first rate of no size", pure(a * first_zero(run)))
            .against(pure(TAU))
            .row(),
    ]
}

/// The pulse on a time line at the top; |F| over the rates below; F(ω₁) as a point in the
/// complex plane at the right.
const TIME: (f32, f32, f32) = (0.1, 1.0, 0.3);
const SPECTRUM: (f32, f32, f32, f32) = (0.1, 1.0, 0.86, 0.36);
const PLANE: ([f32; 2], f32) = ([1.3, 0.55], 0.2);
const T_SPAN: (f64, f64) = (-2.5, 5.5);
const W_TOP: f64 = 12.;

fn on_time(t: f64, y: f64) -> [f32; 2] {
    let (x0, x1, base) = TIME;
    let f = ((t - T_SPAN.0) / (T_SPAN.1 - T_SPAN.0)) as f32;
    [x0 + (x1 - x0) * f, base - 0.14 * y as f32]
}

fn on_spectrum(run: &Run, w: f64, v: f64) -> [f32; 2] {
    let (x0, x1, base, tall) = SPECTRUM;
    let a = run.get_param(0).max(0.1);
    [
        x0 + (x1 - x0) * (w / W_TOP) as f32,
        base - tall * (v / a) as f32,
    ]
}

fn transform_draw(run: &Run, stage: &mut Stage) {
    let (a, t0, w1) = (run.get_param(0), run.get_param(1), run.get_param(2));
    // The pulse, with the turning's real part under it, cos ω₁t.
    stage.line(
        on_time(T_SPAN.0, 0.),
        on_time(T_SPAN.1, 0.),
        kit::pen::HAIR,
        ink::MUTED,
        0.9,
        0.,
    );
    let wave: Vec<[f32; 2]> = crate::curve(t0, t0 + a, 120, |t| (w1 * t).cos())
        .iter()
        .map(|p| on_time(p[0], p[1]))
        .collect();
    stage.rect(
        on_time(t0, 1.),
        on_time(t0 + a, 0.),
        0.003,
        ink::VIOLET,
        0.45,
        0.2,
    );
    stage.path(&wave, 0.0015, ink::GOLD, 0.9, 0.2);
    stage.tag(
        [on_time(t0, 0.)[0], TIME.2 + 0.04],
        "t₀",
        ink::MUTED,
        Anchor::Middle,
    );
    // |F| over the rates, the rate read marked.
    let (x0, x1, base, _) = SPECTRUM;
    stage.line([x0, base], [x1, base], kit::pen::HAIR, ink::MUTED, 0.9, 0.);
    let curve: Vec<[f32; 2]> = (0..=80)
        .map(|i| {
            let w = W_TOP * f64::from(i) / 80.;
            on_spectrum(run, w, run.value_of(F_OMEGA, [0., w.max(1e-6), 0.]))
        })
        .collect();
    kit::glow_path(stage, &curve, 0.003, ink::VIOLET, 1.);
    let here = on_spectrum(run, w1, run.value_of(F_OMEGA, [0., w1, 0.]));
    stage.line(
        on_spectrum(run, w1, 0.),
        here,
        kit::pen::FINE,
        ink::GOLD,
        0.9,
        0.2,
    );
    stage.disc(here, 0.009, ink::GOLD, 1., 0.5);
    let zero = first_zero(run);
    if zero > 0. && zero <= W_TOP {
        let p = on_spectrum(run, zero, 0.);
        stage.disc(p, 0.007, ink::INK, 1., 0.3);
        stage.tag([p[0], base + 0.04], "2π/a", ink::MUTED, Anchor::Middle);
    }
    // F(ω₁) in the complex plane: its real part across, its imaginary part up.
    let (c, r) = PLANE;
    stage.ring(c, r, kit::pen::HAIR, ink::DIM, 0.8, 0.);
    stage.line(
        [c[0] - r, c[1]],
        [c[0] + r, c[1]],
        kit::pen::HAIR,
        ink::DIM,
        0.8,
        0.,
    );
    stage.line(
        [c[0], c[1] - r],
        [c[0], c[1] + r],
        kit::pen::HAIR,
        ink::DIM,
        0.8,
        0.,
    );
    let (re, im) = (
        run.value_of(RE_F_OMEGA, [0., w1, 0.]),
        run.value_of(IM_F_OMEGA, [0., w1, 0.]),
    );
    let tip = [
        c[0] + r * (re / a.max(0.1)) as f32,
        c[1] - r * (im / a.max(0.1)) as f32,
    ];
    stage.arrow(c, tip, kit::pen::LINE, ink::GOLD, 0.95, 0.4);
    stage.tag(
        [c[0], c[1] + r + 0.05],
        format!("F(ω₁) {} {} i", short(re), short(im)),
        ink::INK,
        Anchor::Middle,
    );
}

fn transform_plot(run: &Run) -> Plot {
    let a = run.get_param(0);
    Plot {
        x: Axis::new("rate ω", 0., W_TOP),
        y: Axis::new("|F(ω)|", 0., 4.2),
        series: vec![
            Series::measured(
                "the integrals",
                Trace::Line,
                crate::curve(0.01, W_TOP, 80, |w| run.value_of(F_OMEGA, [0., w, 0.])),
                ink::VIOLET,
            ),
            Series::law("|2 sin(ωa/2)/ω|", 0.01, W_TOP, 240, |w| {
                (2. * (w * a / 2.).sin() / w).abs()
            }),
        ],
    }
}

fn transform_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, t0, w1) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let (c, r) = PLANE;
    let here = on_spectrum(run, w1, run.value_of(F_OMEGA, [0., w1, 0.]));
    algebra::places(
        run,
        &[
            F_OMEGA.at(here),
            OMEGA.at(on_spectrum(run, w1, 0.)),
            RE_F_OMEGA.at([c[0] + r * 0.6, c[1]]),
            IM_F_OMEGA.at([c[0], c[1] - r * 0.6]),
            COS_OMEGA_T.at(on_time(t0 + a * 0.3, (w1 * (t0 + a * 0.3)).cos())),
            MINUS_SIN_OMEGA_T.at(on_time(t0 + a * 0.7, 0.5)),
            T.at(on_time(t0 + a / 2., 0.)),
            T0_PLUS_A.at(on_time(t0 + a, 0.5)),
            A.at(on_time(t0 + a / 2., 1.)),
            T0.at(on_time(t0, 0.5)),
            OMEGA_1.at(on_spectrum(run, w1, -0.2)),
        ],
    )
}

pub static TRANSFORM_SPEC: Spec = Spec {
    after: Some(transform_after),
    ..Spec::new(
        transform_form,
        transform_rows,
        transform_draw,
        transform_plot,
        transform_places,
    )
};

pub const FOURIER_TRANSFORM: Lens = Lens {
    params: TRANSFORM_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("fourier-transform", |_| {
        Box::new(Algebra::new(&TRANSFORM_SPEC, TRANSFORM_PARAMS))
    })
};

static LAW: crate::law::Law = crate::law::Law::new("fourier-transform");

/// The Fourier transform's own law, as a law called: ∫ f(x)·e^(−ikx) dx from `a` to `b` as
/// (re, im), each part by the integral's own law (the turn by the cosine's and the sine's).
pub fn transform_of(f: impl Fn(f64) -> f64, a: f64, b: f64, k: f64, steps: usize) -> [f64; 2] {
    use crate::math::calculus::area_of as area;
    let re = area(
        |x| f(x) * crate::math::trigonometry::cos(k * x),
        a,
        b,
        steps,
    );
    let im = -area(
        |x| f(x) * crate::math::trigonometry::sin(k * x),
        a,
        b,
        steps,
    );
    LAW.gives([re, im])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn at(a: f64, t0: f64, w1: f64) -> Algebra {
        let mut m = Algebra::new(&TRANSFORM_SPEC, TRANSFORM_PARAMS);
        m.set(&[a, t0, w1]);
        m.step(crate::dt!(0.05));
        m
    }

    #[test]
    fn the_integrals_are_the_pulse_s_transform_and_its_width_times_its_first_zero_is_2pi() {
        for &(a, t0) in &[(1.5, -0.75), (0.5, 1.), (4., -2.)] {
            let m = at(a, t0, 2.);
            for i in 1..=24 {
                let w = f64::from(i) * 0.5;
                // ∫ from t₀ to t₀ + a of cos ωt and −sin ωt, by their antiderivatives.
                let re = ((w * (t0 + a)).sin() - (w * t0).sin()) / w;
                let im = ((w * (t0 + a)).cos() - (w * t0).cos()) / w;
                let (gr, gi) = (
                    &m.run.value_of(RE_F_OMEGA, [0., w, 0.]),
                    &m.run.value_of(IM_F_OMEGA, [0., w, 0.]),
                );
                assert!((gr - re).abs() < 1e-5 && (gi - im).abs() < 1e-5, "{a} {w}");
                let [lr, li] = pulse_transform(a, t0, w);
                assert!((lr - re).abs() < 1e-12 && (li - im).abs() < 1e-12);
            }
            let z = first_zero(&m.run);
            assert!((a * z - TAU).abs() < 1e-3, "{a}: {z}");
            // Its row at ω₁ is the value at the rate read.
            let w1 = m.run.get("Re F(ω)");
            assert!((w1 - pulse_transform(a, t0, 2.)[0]).abs() < 1e-5);
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_transform() {
        crate::math::vector_calculus::every_part_moves_a_row(
            &FOURIER_TRANSFORM,
            &TRANSFORM_SPEC,
            TRANSFORM_PARAMS,
        );
    }
}
