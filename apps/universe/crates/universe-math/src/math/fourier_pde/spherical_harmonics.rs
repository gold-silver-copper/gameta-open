//! Spherical harmonics: on a sphere, Y = Pₗᵐ(cos θ)·cos(mφ), the associated Legendre function
//! of the latitude times a cosine of the longitude, made from Murphy's sum for Pₗ taken m times
//! down in x and multiplied by (1 − x²)^(m/2). Its sign cuts the sphere along l − m circles of
//! latitude and 2m half-meridians, and the sphere's Laplacian gives back −l(l + 1) times it.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::algebra::{chosen, factorial, summed};
use crate::math::fourier_pde::legendre_coefficients;
use crate::math::functions::polynomial_at;
use crate::math::number::{at_x, squared, to_the_real};
use crate::math::trigonometry::cosine;
use crate::math::vector_calculus::{in_spherical, joined_as_one, laplacian_at};
use crate::math::{counted, pure};
use crate::units::Pure;
use crate::units::count::Nodes;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};
use std::f64::consts::PI;

const DEGREE: Slider<Pure> = Slider::new(0, Range::new("degree", 0., 8., 4.).whole().sym("l"));
const TURNS_ABOUT_THE_AXIS: Slider<Pure> = Slider::new(
    1,
    Range::new("turns about the axis", 0., 8., 2.)
        .whole()
        .sym("m"),
);
const LATITUDE_READ: Slider<Pure> =
    Slider::new(2, Range::new("latitude read", 0.2, 2.9, 1.).sym("θ₁"));

pub const HARMONIC_PARAMS: &[Param] = &[
    DEGREE.param,
    TURNS_ABOUT_THE_AXIS.param,
    LATITUDE_READ.param,
];

const Y: Letter<Pure> = Letter::new("Y");
const THETA: Letter<Pure> = Letter::new("θ");
const COS_THETA: Letter<Pure> = Letter::new("cos θ");
const P_L_M_COS_THETA: Letter<Pure> = Letter::new("P(l, m; cos θ)");
const M_TH_SLOPE_OF_P: Letter<Pure> = Letter::new("m-th slope of P");
const LIFT: Letter<Pure> = Letter::new("(1 − x²)^(m/2)");
const TERM_K: Letter<Pure> = Letter::new("term k");
const K: Letter<Pure> = Letter::new("k");
const COS_M_PHI: Letter<Pure> = Letter::new("cos mφ");
const PHI: Letter<Pure> = Letter::new("φ");
const M: Letter<Pure> = Letter::new("m");
const L: Letter<Pure> = Letter::new("l");

/// Y as a field of θ (coordinate 0) and φ (coordinate 1): the m-th slope of Murphy's sum for
/// Pₗ (choosing's, the factorial's, the power's and the sum's own laws), lifted by
/// (1 − x²)^(m/2), x = cos θ (the cosine's own law), and turned about the axis by cos mφ.
pub fn harmonic_form() -> Form {
    let bb = Build::<Pure>::new();
    let l = bb.slider(DEGREE, L);
    let m_raw = bb.slider(TURNS_ABOUT_THE_AXIS, M);
    let _ = bb.slider(LATITUDE_READ, Letter::new("θ₁"));
    let theta = bb.named(bb.axis::<Pure>(0), THETA);
    let phi = bb.named(bb.axis::<Pure>(1), PHI);
    // m no more than l.
    let one = bb.number(1.);
    let low = bb.less(m_raw, l);
    let m = bb.named(low * m_raw + (one - low) * l, M);
    let x = bb.named(cosine(&bb, theta), COS_THETA);
    let (two, half) = (bb.number(2.), bb.number(0.5));
    let h = (x - one) / two;
    let k = bb.named(bb.index() - one, K);
    let ways = chosen(&bb, l, k);
    let more = chosen(&bb, l + k, k);
    // m times down in x: ((x − 1)/2)ᵏ becomes C(k, m)·m!·2⁻ᵐ·((x − 1)/2)ᵏ⁻ᵐ (0 for k < m).
    let down = chosen(&bb, k, m);
    joined_as_one(&bb, &[ways, more, down]);
    let mf = factorial(&bb, m);
    let scale = to_the_real(&bb, half, m);
    // The power k − m, no less than 0 (a term with k < m is 0 by its C(k, m) already).
    let up = (k - m) * bb.less(m, k + half);
    let hk = to_the_real(&bb, h, up);
    let term = bb.named(ways * more * down * mf * scale * hk, TERM_K);
    let dp = bb.named(summed(&bb, l + one, term), M_TH_SLOPE_OF_P);
    let xx = squared(&bb, x);
    let lift = bb.named(to_the_real(&bb, one - xx, half * m), LIFT);
    joined_as_one(&bb, &[scale, hk, lift, xx]);
    let plm = bb.named(lift * dp, P_L_M_COS_THETA);
    let around = bb.named(cosine(&bb, m * phi), COS_M_PHI);
    bb.join(around, x);
    bb.factor(around, "the turn about the axis");
    let y = bb.named(plm * around, Y);
    bb.root(y);
    bb.finish()
}

/// The m-th slope of Pₗ at cos θ₁ by Legendre's own law: its coefficients (Legendre's), each
/// power's m-th slope, the polynomial at x (the polynomial function's own law).
fn slope_by_legendre(run: &Run) -> f64 {
    let (l, m) = lm(run);
    let c = legendre_coefficients(l);
    let falling = |i: usize| (0..m).map(|j| (i - j) as f64).product::<f64>();
    let down: Vec<f64> = c
        .iter()
        .enumerate()
        .skip(m)
        .map(|(i, a)| a * falling(i))
        .collect();
    polynomial_at(&down, run.get_param(2).cos())
}

/// r^l·Y at (0.3, 0.2, 0.5), Y the form's at that point's θ and φ: its bend across (in x and y,
/// the Laplacian's own law) and, apart, along z, which a solution of Laplace's equation makes the
/// same but for its sign.
fn bends(run: &Run) -> (f64, f64) {
    let (l, _) = lm(run);
    let u = |p: [f64; 3]| {
        let r = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        r.powi(l as i32) * y_at(run, (p[2] / r).acos(), p[1].atan2(p[0]))
    };
    let (x, y, z, h) = (0.3, 0.2, 0.5, 1e-3);
    let across = laplacian_at(|q: [f64; 2]| u([q[0], q[1], z]), [x, y], h);
    let along = (u([x, y, z + h]) - 2. * u([x, y, z]) + u([x, y, z - h])) / (h * h);
    (across, -along)
}

/// ∫ Y² over the ball of radius 1 in spherical coordinates (changing coordinates' own law),
/// and, apart, its size: (1/3)·(2π/(2l + 1))·(l + m)!/(l − m)!·(2 when m is 0).
fn size_in_the_ball(run: &Run) -> (f64, f64) {
    let (l, m) = lm(run);
    // Y is P(l, m; cos θ)·cos mφ: the form read once a latitude, the turn apart.
    let seen = std::cell::RefCell::new(Vec::<(f64, f64)>::new());
    let at_latitude = |th: f64| {
        let known = seen
            .borrow()
            .iter()
            .find(|(t, _)| *t == th)
            .map(|(_, p)| *p);
        known.unwrap_or_else(|| {
            let p = y_at(run, th, 0.);
            seen.borrow_mut().push((th, p));
            p
        })
    };
    let got = in_spherical(
        |_, th, ph| (at_latitude(th) * (m as f64 * ph).cos()).powi(2),
        1.,
        16,
    );
    let ratio = ((l - m + 1)..=(l + m)).map(|i| i as f64).product::<f64>();
    let twice = if m == 0 { 2. } else { 1. };
    (got, twice * 2. * PI / (2 * l + 1) as f64 * ratio / 3.)
}

/// The law apart from the form: Pₗᵐ(x) by the standard recursion, from
/// Pₘᵐ = (2m − 1)!!(1 − x²)^(m/2) and Pₘ₊₁ᵐ = x(2m + 1)Pₘᵐ, then
/// (l − m + 1)Pₗ₊₁ᵐ = (2l + 1)x·Pₗᵐ − (l + m)Pₗ₋₁ᵐ.
pub fn assoc(l: usize, m: usize, x: f64) -> f64 {
    if m > l {
        return 0.;
    }
    let s = (1. - x * x).max(0.).sqrt();
    let mut pmm = 1.;
    for i in 0..m {
        pmm *= (2 * i + 1) as f64 * s;
    }
    if l == m {
        return pmm;
    }
    let mut before = pmm;
    let mut now = x * (2 * m + 1) as f64 * pmm;
    for n in (m + 1)..l {
        let next = ((2 * n + 1) as f64 * x * now - (n + m) as f64 * before) / (n - m + 1) as f64;
        before = now;
        now = next;
    }
    now
}

static LAW: crate::law::Law = crate::law::Law::new("spherical-harmonics");

/// The spherical harmonics' own law, as a law called: |Yₗᵐ(θ)|, normalised over the sphere
/// (its turn about the axis of size one): √((2l + 1)/(4π)·(l − m)!/(l + m)!)·|Pₗᵐ(cos θ)|,
/// Pₗᵐ as the lens's form has it, the m-th slope of Murphy's sum lifted by sinᵐ θ (choosing's,
/// the cosine's, the sine's and the root's own laws).
pub fn harmonic_of(l: usize, m: usize, theta: f64) -> f64 {
    use crate::math::algebra::ways;
    use crate::math::number::square_root_of;
    use crate::math::trigonometry::{cos, sin};
    if m > l {
        return LAW.gives(0.);
    }
    let h = (cos(theta) - 1.) / 2.;
    let m_fact = (1..=m).fold(1., |f, i| f * i as f64);
    let half_m = (0..m).fold(1., |p, _| p * 0.5);
    let slope: f64 = (m..=l)
        .map(|k| {
            let (lu, ku, mu) = (l as u64, k as u64, m as u64);
            let hk = (0..k - m).fold(1., |p, _| p * h);
            ways(lu, ku) * ways(lu + ku, ku) * ways(ku, mu) * m_fact * half_m * hk
        })
        .sum();
    let lift = (0..m).fold(1., |p, _| p * sin(theta).abs());
    let ratio = ((l - m + 1)..=(l + m)).fold(1., |r, i| r * i as f64);
    let norm = square_root_of((2 * l + 1) as f64 / (4. * PI) / ratio);
    LAW.gives(norm * (lift * slope).abs())
}

fn lm(run: &Run) -> (usize, usize) {
    let l = run.get_param(0).round().max(0.) as usize;
    let m = (run.get_param(1).round().max(0.) as usize).min(l);
    (l, m)
}

/// Y at (θ, φ), as the form gives it.
fn y_at(run: &Run, theta: f64, phi: f64) -> f64 {
    run.value_of(Y, [theta, phi, 0.])
}

/// The form's m-th slope of P at θ.
fn dp_at(run: &Run, theta: f64) -> f64 {
    at_x(run, "m-th slope of P", theta)
}

/// The sphere's Laplacian of Y at (θ, φ) over Y there, by differences of the form's values.
fn laplacian_ratio(run: &Run, theta: f64, phi: f64) -> f64 {
    let e = 1e-3;
    let y = |t: f64, p: f64| y_at(run, t, p);
    let s = theta.sin();
    let (sp, sm) = ((theta + e / 2.).sin(), (theta - e / 2.).sin());
    let along = (sp * (y(theta + e, phi) - y(theta, phi))
        - sm * (y(theta, phi) - y(theta - e, phi)))
        / (e * e * s);
    let around = (y(theta, phi + e) + y(theta, phi - e) - 2. * y(theta, phi)) / (e * e * s * s);
    let here = y(theta, phi);
    if here.abs() < 1e-12 {
        return 0.;
    }
    (along + around) / here
}

/// How many times Y changes sign along a meridian (φ = 0, θ from 0 to π) and round the
/// equator (just off it when the equator itself is a nodal line).
fn crossings(run: &Run) -> (usize, usize) {
    let count = |vals: Vec<f64>| {
        let off_zero: Vec<f64> = vals.into_iter().filter(|v| v.abs() >= 1e-12).collect();
        off_zero
            .windows(2)
            .filter(|w| matches!(w, [a, b] if a * b < 0.))
            .count()
    };
    let k = 360;
    let meridian = (1..k)
        .map(|i| y_at(run, PI * f64::from(i) / f64::from(k), 0.))
        .collect();
    let equator = (0..=k)
        .map(|i| y_at(run, PI / 2. - 0.137, 2. * PI * f64::from(i) / f64::from(k)))
        .collect();
    (count(meridian), count(equator))
}

fn harmonic_rows(run: &Run) -> Vec<Observable> {
    let (l, m) = lm(run);
    let t1 = run.get_param(2);
    let (along, around) = crossings(run);
    let (got, size) = size_in_the_ball(run);
    let (bend_across, bend_along) = bends(run);
    vec![
        Row::new(
            "m-th slope of P at θ₁, by Legendre's law",
            pure(slope_by_legendre(run)),
        )
        .against(pure(dp_at(run, t1)))
        .row(),
        Row::new("r^l·Y's bend across, against along", pure(bend_across))
            .against(pure(bend_along))
            .row(),
        Row::new("∫ Y² over the ball", pure(got))
            .against(pure(size))
            .row(),
        Row::new("Y at θ₁, φ = 0", pure(y_at(run, t1, 0.)))
            .against(pure(assoc(l, m, t1.cos())))
            .row(),
        Row::new(
            "sphere's Laplacian of Y over Y",
            pure(laplacian_ratio(run, t1, 0.3)),
        )
        .against(pure(-((l * (l + 1)) as f64)))
        .row(),
        Row::new(
            "sign changes along a meridian",
            counted::<Nodes>(along as f64),
        )
        .against(counted((l - m) as f64))
        .row(),
        Row::new(
            "sign changes round the equator",
            counted::<Nodes>(around as f64),
        )
        .against(counted((2 * m) as f64))
        .row(),
    ]
}

/// The globe: its middle and radius on the stage, seen from a little above the equator,
/// turning slowly; and the strip of Pₗᵐ(cos θ) beside it.
const GLOBE: ([f32; 2], f32) = ([0.56, 0.5], 0.34);
const STRIP: ([f32; 2], [f32; 2]) = ([1.05, 0.18], [1.5, 0.82]);
const TILT: f64 = 0.35;

fn harmonic_draw(run: &Run, stage: &mut Stage) {
    let (c, r) = GLOBE;
    let yaw = 0.25 * run.t();
    let (l, m) = lm(run);
    // The largest |Y| for the colours: from the law, along the meridian.
    let most = (0..=60)
        .map(|i| assoc(l, m, (PI * f64::from(i) / 60.).cos()).abs())
        .fold(1e-9, f64::max);
    stage.disc(c, r, ink::WALL, 0.6, 0.);
    let (nt, np) = (30, 60);
    let dot = r * 0.05;
    for i in 0..nt {
        let theta = PI * (f64::from(i) + 0.5) / f64::from(nt);
        for j in 0..np {
            let phi = 2. * PI * f64::from(j) / f64::from(np);
            let (st, ct) = (theta.sin(), theta.cos());
            let (x, y, z) = (st * (phi + yaw).cos(), st * (phi + yaw).sin(), ct);
            // Tilted toward the viewer about the x axis; drawn when facing them.
            let depth = y * TILT.cos() - z * TILT.sin();
            let up = y * TILT.sin() + z * TILT.cos();
            if depth > 0. {
                continue;
            }
            let v = y_at(run, theta, phi) / most;
            let p = [c[0] + r * x as f32, c[1] - r * up as f32];
            let shade = 0.55 + 0.45 * (-depth) as f32;
            stage.disc(
                p,
                dot * (0.6 + 0.4 * shade),
                ink::heat(0.5 + 0.5 * v as f32),
                0.95 * shade,
                0.2 * v.abs() as f32,
            );
        }
    }
    stage.ring(c, r, kit::pen::FINE, ink::MUTED, 0.8, 0.);
    // The strip: Pₗᵐ(cos θ) from the north pole down to the south.
    let (min, max) = STRIP;
    let mid = (min[0] + max[0]) / 2.;
    stage.line(
        [mid, min[1]],
        [mid, max[1]],
        kit::pen::HAIR,
        ink::DIM,
        0.8,
        0.,
    );
    let pts: Vec<[f32; 2]> = (0..=120)
        .map(|i| {
            let theta = PI * f64::from(i) / 120.;
            let v = y_at(run, theta, 0.) / most;
            [
                mid + (max[0] - min[0]) / 2. * v as f32,
                min[1] + (max[1] - min[1]) * (theta / PI) as f32,
            ]
        })
        .collect();
    kit::glow_path(stage, &pts, 0.0025, ink::VIOLET, 1.);
    let t1 = run.get_param(2);
    let read = [
        mid + (max[0] - min[0]) / 2. * (y_at(run, t1, 0.) / most) as f32,
        min[1] + (max[1] - min[1]) * (t1 / PI) as f32,
    ];
    stage.disc(read, 0.009, ink::INK, 1., 0.5);
    stage.tag(
        [max[0], read[1] - 0.03],
        short(y_at(run, t1, 0.)),
        ink::INK,
        Anchor::End,
    );
    stage.tag([mid, min[1] - 0.03], "north", ink::MUTED, Anchor::Middle);
    stage.tag([mid, max[1] + 0.04], "south", ink::MUTED, Anchor::Middle);
}

fn harmonic_plot(run: &Run) -> Plot {
    let (l, m) = lm(run);
    Plot {
        x: Axis::new("θ", 0., PI).word("rad"),
        y: Axis::around(
            "Y at φ = 0",
            (0..=40).map(|i| assoc(l, m, (PI * f64::from(i) / 40.).cos())),
        ),
        series: vec![
            Series::measured(
                "the form",
                Trace::Line,
                crate::curve(0., PI, 160, |t| y_at(run, t, 0.)),
                ink::VIOLET,
            ),
            Series::law("the recursion", 0., PI, 160, |t| assoc(l, m, t.cos())),
        ],
    }
}

fn harmonic_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (c, r) = GLOBE;
    let (min, max) = STRIP;
    let mid = (min[0] + max[0]) / 2.;
    let t1 = run.get_param(2);
    let y1 = min[1] + (max[1] - min[1]) * (t1 / PI) as f32;
    algebra::places(
        run,
        &[
            Y.at(c),
            THETA.at([mid, y1]),
            COS_THETA.at([mid, y1 + 0.05]),
            P_L_M_COS_THETA.at([mid, (min[1] + max[1]) / 2.]),
            M_TH_SLOPE_OF_P.at([mid, min[1] + 0.1]),
            LIFT.at([mid, max[1] - 0.1]),
            TERM_K.at([mid, min[1] + 0.2]),
            K.at([mid, min[1] + 0.25]),
            COS_M_PHI.at([c[0] + r * 0.7, c[1]]),
            PHI.at([c[0] + r * 0.4, c[1] + r * 0.2]),
            M.at([c[0], c[1] - r * 0.8]),
            L.at([c[0], c[1] + r * 0.8]),
        ],
    )
}

/// The cards read Y at the latitude read, on the meridian φ = 0.
fn harmonic_after(run: &mut Run) {
    run.here = [run.get_param(2), 0., 0.];
}

pub static HARMONIC_SPEC: Spec = Spec {
    after: Some(harmonic_after),
    ..Spec::new(
        harmonic_form,
        harmonic_rows,
        harmonic_draw,
        harmonic_plot,
        harmonic_places,
    )
};

pub const SPHERICAL_HARMONICS: Lens = Lens {
    params: HARMONIC_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("spherical-harmonics", |_| {
        Box::new(Algebra::new(&HARMONIC_SPEC, HARMONIC_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_harmonics_law_is_the_recursion_s_and_one_over_the_sphere() {
        for l in 0..=6 {
            for m in 0..=l {
                let ratio = ((l - m + 1)..=(l + m)).map(|i| i as f64).product::<f64>();
                let norm = ((2 * l + 1) as f64 / (4. * PI) / ratio).sqrt();
                for th in [0.3_f64, 1.1, 2.5] {
                    let law = norm * assoc(l, m, th.cos()).abs();
                    assert!((harmonic_of(l, m, th) - law).abs() < 1e-9, "{l} {m} {th}");
                }
                // 2π∫|Y|² sin θ dθ = 1, by a midpoint sum.
                let steps = 2000;
                let d = PI / steps as f64;
                let whole: f64 = (0..steps)
                    .map(|j| {
                        let th = (j as f64 + 0.5) * d;
                        harmonic_of(l, m, th).powi(2) * th.sin() * d
                    })
                    .sum::<f64>()
                    * 2.
                    * PI;
                assert!((whole - 1.).abs() < 1e-4, "{l} {m}: {whole}");
            }
        }
    }

    #[test]
    fn y_is_the_recursion_s_and_the_sphere_s_laplacian_gives_minus_l_l_plus_1() {
        for l in 0..=6 {
            for m in 0..=l {
                let mut model = Algebra::new(&HARMONIC_SPEC, HARMONIC_PARAMS);
                model.set(&[l as f64, m as f64, 1.]);
                model.step(crate::dt!(0.05));
                let run = &model.run;
                for i in 1..30 {
                    let t = PI * f64::from(i) / 30.;
                    let (got, law) = (y_at(run, t, 0.), assoc(l, m, t.cos()));
                    assert!(
                        (got - law).abs() < 1e-9 * law.abs().max(1.),
                        "P{l},{m}({t}): {got} vs {law}"
                    );
                }
                let ratio = laplacian_ratio(run, 1.1, 0.3);
                let want = -((l * (l + 1)) as f64);
                assert!(
                    (ratio - want).abs() < 1e-3 * want.abs().max(1.),
                    "{l} {m}: {ratio}"
                );
                assert_eq!(crossings(run), (l - m, 2 * m), "{l} {m}");
            }
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_harmonic() {
        crate::math::vector_calculus::every_part_moves_a_row(
            &SPHERICAL_HARMONICS,
            &HARMONIC_SPEC,
            HARMONIC_PARAMS,
        );
    }
}
