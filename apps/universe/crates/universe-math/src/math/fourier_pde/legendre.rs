//! Legendre polynomials: Pₗ(x) = Σ k=0..l C(l, k)·C(l + k, k)·((x − 1)/2)ᵏ, drawn on −1..1
//! and as the shape r = |Pₗ(cos θ)| about an axis, the angular part a sphere's separated
//! solutions take when nothing turns about the axis.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::chosen;
use crate::math::fourier_pde::inner_of;
use crate::math::functions::polynomial;
use crate::math::number::at_x;
use crate::math::vector_calculus::{joined_as_one, laplacian_at};
use crate::math::{counted, pure};
use crate::units::Pure;
use crate::units::count::Points;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};

const DEGREE: Slider<Pure> = Slider::new(0, Range::new("degree", 0., 10., 10.).whole().sym("l"));
const WHERE_IT_IS_READ: Slider<Pure> =
    Slider::new(1, Range::new("where it is read", -1., 1., 0.5).sym("x₁"));

pub const LEGENDRE_PARAMS: &[Param] = &[DEGREE.param, WHERE_IT_IS_READ.param];

const L: Letter<Pure> = Letter::new("l");
const X: Letter<Pure> = Letter::new("x");
const H: Letter<Pure> = Letter::new("(x − 1)/2");
const P: Letter<Pure> = Letter::new("P(x)");

/// The most degree the slider gives.
const MOST: usize = 10;

/// Pₗ as a field of the place x, by Murphy's sum: a polynomial in h = (x − 1)/2 (the polynomial
/// function's own law) whose k-th coefficient is C(l, k)·C(l + k, k) (choosing's own law).
pub fn legendre_form() -> Form {
    let b = Build::<Pure>::new();
    let l = b.slider(DEGREE, L);
    let _ = b.slider(WHERE_IT_IS_READ, Letter::new("x₁"));
    let x = b.named(b.axis::<Pure>(0), X);
    let one = b.number(1.);
    let h = b.named((x - one) / b.number(2.), H);
    let mut ways = Vec::new();
    let coefficients: Vec<_> = (0..=MOST)
        .map(|k| {
            let k = b.number(k as f64);
            let (a, c) = (chosen(&b, l, k), chosen(&b, l + k, k));
            ways.extend([a, c]);
            a * c
        })
        .collect();
    joined_as_one(&b, &ways);
    let p = b.named(polynomial(&b, h, &coefficients), P);
    b.root(p);
    b.finish()
}

/// ⟨Pₗ, Pₗ⟩ = ∫₋₁¹ Pₗ² dx, the form's Pₗ, by the orthogonal functions' own law.
fn own_size(run: &Run) -> f64 {
    inner_of(|x| p_at(run, x), |x| p_at(run, x), -1., 1., 400)
}

/// r^l·Pₗ(cos θ) at (x, y, z) = (0.3, 0.2, 0.5) as a field of space, the form's Pₗ: its bend
/// across (in x and y, the Laplacian's own law) and, apart, its bend along z, which a solution
/// of Laplace's equation makes the same but for its sign.
fn bends(run: &Run) -> (f64, f64) {
    let l = run.get_param(0).round().max(0.) as i32;
    let u = |p: [f64; 3]| {
        let r = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        r.powi(l) * p_at(run, p[2] / r)
    };
    let (x, y, z, h) = (0.3, 0.2, 0.5, 1e-3);
    let across = laplacian_at(|q: [f64; 2]| u([q[0], q[1], z]), [x, y], h);
    let along = (u([x, y, z + h]) - 2. * u([x, y, z]) + u([x, y, z - h])) / (h * h);
    (across, -along)
}

static LAW: crate::law::Law = crate::law::Law::new("legendre");

/// Legendre's own law, as a law called: Pₗ's coefficients in x, lowest power first, by Bonnet's
/// recursion (n + 1)Pₙ₊₁ = (2n + 1)x·Pₙ − n·Pₙ₋₁ from P₀ = 1, P₁ = x.
pub fn legendre_coefficients(l: usize) -> Vec<f64> {
    let mut before = vec![1.];
    let mut now = vec![0., 1.];
    if l == 0 {
        return LAW.gives(before);
    }
    for n in 1..l {
        let n = n as f64;
        let next: Vec<f64> = (0..=now.len())
            .map(|i| {
                let up = i
                    .checked_sub(1)
                    .and_then(|j| now.get(j))
                    .copied()
                    .unwrap_or(0.);
                let back = before.get(i).copied().unwrap_or(0.);
                ((2. * n + 1.) * up - n * back) / (n + 1.)
            })
            .collect();
        before = now;
        now = next;
    }
    LAW.gives(now)
}

/// The law apart from the sum: Bonnet's recursion (n + 1)Pₙ₊₁ = (2n + 1)x·Pₙ − n·Pₙ₋₁ from
/// P₀ = 1, P₁ = x.
pub fn bonnet(l: usize, x: f64) -> f64 {
    let (mut before, mut now) = (1., x);
    if l == 0 {
        return 1.;
    }
    for n in 1..l {
        let n = n as f64;
        let next = ((2. * n + 1.) * x * now - n * before) / (n + 1.);
        before = now;
        now = next;
    }
    now
}

/// Pₗ as the form gives it, at x.
fn p_at(run: &Run, x: f64) -> f64 {
    at_x(run, P.name, x)
}

/// Where Pₗ changes sign between −1 and 1.
fn zeros(run: &Run) -> Vec<f64> {
    super::sign_changes(|x| p_at(run, x), -1., 1., 600)
}

fn legendre_rows(run: &Run) -> Vec<Observable> {
    let l = run.get_param(0).round().max(0.) as usize;
    let x1 = run.get_param(1);
    vec![
        Row::new("P(x₁)", pure(p_at(run, x1)))
            .against(pure(bonnet(l, x1)))
            .row(),
        Row::new("⟨P, P⟩", pure(own_size(run)))
            .against(pure(2. / (2. * l as f64 + 1.)))
            .row(),
        Row::new(
            "r^l·P(cos θ)'s bend across, against along",
            pure(bends(run).0),
        )
        .against(pure(bends(run).1))
        .row(),
        Row::new("P(1)", pure(p_at(run, 1.)))
            .against(pure(1.))
            .row(),
        Row::new(
            "zeros between −1 and 1",
            counted::<Points>(zeros(run).len() as f64),
        )
        .against(counted(l as f64))
        .row(),
    ]
}

/// The graph's frame on the left, the shape about the axis on the right.
const GRAPH: Frame = Frame::in_box([0.1, 0.16], [0.86, 0.84], (-1., 1.), (-1., 1.));
const POLAR: ([f32; 2], f32) = ([1.18, 0.5], 0.3);

fn legendre_draw(run: &Run, stage: &mut Stage) {
    stage.rect(GRAPH.min, GRAPH.max, 0.001, ink::WALL, 0.6, 0.);
    stage.line(
        GRAPH.at([-1., 0.]),
        GRAPH.at([1., 0.]),
        kit::pen::HAIR,
        ink::MUTED,
        0.9,
        0.,
    );
    for (x, t) in [(-1., "−1"), (0., "0"), (1., "1")] {
        let p = GRAPH.at([x, 0.]);
        stage.tag([p[0], GRAPH.max[1] + 0.04], t, ink::MUTED, Anchor::Middle);
    }
    let curve: Vec<[f32; 2]> = crate::curve(-1., 1., 200, |x| p_at(run, x))
        .iter()
        .map(|p| GRAPH.at(*p))
        .collect();
    kit::glow_path(stage, &curve, 0.003, ink::VIOLET, 1.);
    for z in zeros(run) {
        stage.disc(GRAPH.at([z, 0.]), 0.008, ink::GOLD, 1., 0.5);
    }
    let x1 = run.get_param(1);
    let read = GRAPH.at([x1, p_at(run, x1)]);
    stage.line(GRAPH.at([x1, 0.]), read, kit::pen::FINE, ink::INK, 0.7, 0.);
    stage.disc(read, 0.01, ink::INK, 1., 0.6);
    stage.tag(
        [read[0] + 0.015, read[1] - 0.02],
        short(p_at(run, x1)),
        ink::INK,
        Anchor::Start,
    );
    // The shape about the axis: r = |Pₗ(cos θ)|, gold where Pₗ is above 0, cool below.
    let (c, r) = POLAR;
    stage.line(
        [c[0], c[1] - r * 1.1],
        [c[0], c[1] + r * 1.1],
        kit::pen::HAIR,
        ink::DIM,
        0.8,
        0.,
    );
    let n = 240;
    let mut piece: Vec<[f32; 2]> = Vec::new();
    let mut sign = 0.;
    for i in 0..=n {
        let th = std::f64::consts::TAU * f64::from(i) / f64::from(n);
        let v = p_at(run, th.cos());
        let s = v.signum();
        let q = [
            c[0] + r * (v.abs() * th.sin()) as f32,
            c[1] - r * (v.abs() * th.cos()) as f32,
        ];
        if s != sign && !piece.is_empty() {
            piece.push([c[0], c[1]]);
            let ink = if sign > 0. { ink::GOLD } else { ink::COOL };
            stage.path(&piece, 0.0025, ink, 0.95, 0.4);
            piece = vec![[c[0], c[1]]];
        }
        sign = s;
        piece.push(q);
    }
    let ink = if sign > 0. { ink::GOLD } else { ink::COOL };
    stage.path(&piece, 0.0025, ink, 0.95, 0.4);
    stage.tag(
        [c[0], c[1] - r * 1.1 - 0.03],
        "axis",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn legendre_plot(run: &Run) -> Plot {
    let l = run.get_param(0).round().max(0.) as usize;
    Plot {
        x: Axis::new("x", -1., 1.),
        y: Axis::new("P(x)", -1.1, 1.1),
        series: vec![
            Series::measured(
                "Murphy's sum",
                Trace::Line,
                crate::curve(-1., 1., 160, |x| p_at(run, x)),
                ink::VIOLET,
            ),
            Series::law("Bonnet's recursion", -1., 1., 160, |x| bonnet(l, x)),
        ],
    }
}

fn legendre_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x1 = run.get_param(1);
    algebra::places(
        run,
        &[
            P.at(GRAPH.at([x1, p_at(run, x1)])),
            X.at(GRAPH.at([x1, 0.])),
            L.at(GRAPH.at([0.9, 0.])),
            H.at(GRAPH.at([-0.8, p_at(run, -0.8)])),
        ],
    )
}

/// The cards read P where it is read, at x₁.
fn legendre_after(run: &mut Run) {
    run.here = [run.get_param(1), 0., 0.];
}

pub static LEGENDRE_SPEC: Spec = Spec {
    after: Some(legendre_after),
    ..Spec::new(
        legendre_form,
        legendre_rows,
        legendre_draw,
        legendre_plot,
        legendre_places,
    )
};

pub const LEGENDRE: Lens = Lens {
    params: LEGENDRE_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("legendre", |_| {
        Box::new(Algebra::new(&LEGENDRE_SPEC, LEGENDRE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn murphy_s_sum_is_bonnet_s_recursion_and_has_l_zeros() {
        for l in 0..=10 {
            let mut m = Algebra::new(&LEGENDRE_SPEC, LEGENDRE_PARAMS);
            m.set(&[l as f64, 0.5]);
            m.step(crate::dt!(0.05));
            for i in 0..=40 {
                let x = -1. + f64::from(i) / 20.;
                let (got, law) = (p_at(&m.run, x), bonnet(l, x));
                assert!((got - law).abs() < 1e-9, "P{l}({x}): {got} vs {law}");
            }
            assert_eq!(zeros(&m.run).len(), l);
        }
        // Orthogonal on −1..1, with ∫Pₗ² = 2/(2l + 1), by a fine midpoint sum apart.
        let n = 20_000;
        let dot = |a: usize, b: usize| {
            (0..n)
                .map(|i| {
                    let x = -1. + 2. * (f64::from(i) + 0.5) / f64::from(n);
                    bonnet(a, x) * bonnet(b, x)
                })
                .sum::<f64>()
                * 2.
                / f64::from(n)
        };
        assert!(dot(3, 5).abs() < 1e-6);
        assert!((dot(4, 4) - 2. / 9.).abs() < 1e-6);
    }

    #[test]
    fn taking_a_part_away_breaks_the_polynomial() {
        crate::math::vector_calculus::every_part_moves_a_row(
            &LEGENDRE,
            &LEGENDRE_SPEC,
            LEGENDRE_PARAMS,
        );
    }
}
