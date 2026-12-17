//! Flux: how much of a field passes out through a surface, ∬ F·(r_θ × r_φ) dθ dφ, the field
//! against each small patch's normal, the patch's area in its length, added up. Here the
//! surface is a cap of a sphere.

use super::plane::joined_as_one;
use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::math::calculus::area_under;
use crate::math::linear::cross;
use crate::math::number::square_root;
use crate::math::pure;
use crate::math::trigonometry::{cosine, sine};
use crate::math::vector_calculus::{double_integral, partial_of};
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};
use std::f64::consts::{PI, TAU};

const RADIUS: Slider<Pure> = Slider::new(0, Range::new("radius", 0.5, 1.5, 1.).sym("R"));
const HOW_FAR_DOWN_THE_CAP_REACHES: Slider<Pure> = Slider::new(
    1,
    Range::new("how far down the cap reaches", 0.3, PI, 1.6).sym("Θ"),
);
const OUTWARD_PART: Slider<Pure> = Slider::new(2, Range::new("outward part", 0., 1., 0.6).sym("k"));
const UPWARD_PART: Slider<Pure> = Slider::new(3, Range::new("upward part", -1., 1., 0.5).sym("w"));

pub const FLUX_PARAMS: &[Param] = &[
    RADIUS.param,
    HOW_FAR_DOWN_THE_CAP_REACHES.param,
    OUTWARD_PART.param,
    UPWARD_PART.param,
];

const FLUX_: Letter<Pure> = Letter::new("flux");
const ROUND_EACH_CIRCLE: Letter<Pure> = Letter::new("round each circle");
const F_ON_THE_NORMAL: Letter<Pure> = Letter::new("F·(r_θ × r_φ)");
const N_X: Letter<Pure> = Letter::new("n_x");
const N_Y: Letter<Pure> = Letter::new("n_y");
const N_Z: Letter<Pure> = Letter::new("n_z");
const F_Z: Letter<Pure> = Letter::new("F_z");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");
const Z: Letter<Pure> = Letter::new("z");
const THETA: Letter<Pure> = Letter::new("θ");
const PHI: Letter<Pure> = Letter::new("φ");

/// What crosses a flat piece of area vector `area` in the field `field`, F·A (the dot product's
/// own law): the flux's lens and its entry both compute through it.
fn crossing<'b, T: crate::units::Unit, D, A>(
    b: &'b Build<T>,
    field: Vector<'b, D, 3>,
    area: Vector<'b, A, 3>,
) -> N<'b, <D as crate::units::Times<A>>::Out>
where
    D: crate::units::Dimension + crate::units::Times<A>,
{
    crate::math::linear::dot(b, field, area)
}

/// F = k·(x, y, z) + (0, 0, w) and the cap r(θ, φ) = R(sin θ cos φ, sin θ sin φ, cos θ) (the
/// sine's and the cosine's own laws), θ the coordinate 0 and φ the coordinate 1; the patch's
/// sides r_θ, r_φ by partial derivatives (their own law), their cross product (its own law), F
/// through it, and that added up over φ and then θ (the integral's own law).
pub fn flux_form() -> Form {
    let b = Build::<Pure>::new();
    let r = b.slider(RADIUS, Letter::new("R"));
    let cap = b.slider(HOW_FAR_DOWN_THE_CAP_REACHES, Letter::new("Θ"));
    let k = b.slider(OUTWARD_PART, Letter::new("k"));
    let w = b.slider(UPWARD_PART, Letter::new("w"));
    let th = b.named(b.axis::<Pure>(0), THETA);
    let ph = b.named(b.axis::<Pure>(1), PHI);
    let (st, ct) = (sine(&b, th), cosine(&b, th));
    let (sp, cp) = (sine(&b, ph), cosine(&b, ph));
    joined_as_one(&b, &[st, sp]);
    joined_as_one(&b, &[ct, cp]);
    let x = b.named(r * st * cp, X);
    let y = b.named(r * st * sp, Y);
    let z = b.named(r * ct, Z);
    for c in [x, y, z] {
        b.hush(c);
    }
    // z = R·cos θ does not move with φ: its slope that way is 0, no slope to take.
    let slopes = [
        partial_of(&b, x, th),
        partial_of(&b, y, th),
        partial_of(&b, z, th),
        partial_of(&b, x, ph),
        partial_of(&b, y, ph),
    ];
    joined_as_one(&b, &slopes);
    let [xt, yt, zt, xp, yp] = slopes;
    let zp = b.zero::<One>();
    let n = cross(
        &b,
        Vector::new(&b, [xt, yt, zt]),
        Vector::new(&b, [xp, yp, zp]),
    );
    let [nx, ny, nz] = n.xs;
    b.hush(b.named(nx, N_X));
    b.hush(b.named(ny, N_Y));
    b.named(nz, N_Z);
    let fz = b.named(k * z + w, F_Z);
    b.hush(fz);
    let field = Vector::new(&b, [k * x, k * y, fz]);
    let dot = b.named(crossing(&b, field, n), F_ON_THE_NORMAL);
    let zero = b.zero::<One>();
    let tau = b.constant::<Pure>(TAU, "2π");
    let ring = b.named(area_under(&b, dot, ph, zero, tau), ROUND_EACH_CIRCLE);
    let flux = b.named(area_under(&b, ring, th, zero, cap), FLUX_);
    let nn = dot_on(&b, n);
    b.join(nn, dot);
    let size = b.name::<Pure>(square_root(&b, nn), "|r_θ × r_φ|");
    b.hush(size);
    let ring_area = area_under(&b, size, ph, zero, tau);
    let area = b.name::<Pure>(area_under(&b, ring_area, th, zero, cap), "the cap's area");
    joined_as_one(&b, &[ring, flux, ring_area, area]);
    b.root(flux);
    b.finish()
}

/// n·n, by the dot product's own law.
fn dot_on<'b>(b: &'b Build<Pure>, n: Vector<'b, One, 3>) -> N<'b, One> {
    crate::math::linear::dot(b, n, n)
}

/// The flux again, the form's F·(r_θ × r_φ) over θ and φ, by the double integral's own law.
fn by_double(run: &Run) -> f64 {
    let cap = run.get_param(1);
    double_integral(
        |th, ph| run.value_of(F_ON_THE_NORMAL, [th, ph, 0.]),
        [0., cap],
        [0., TAU],
        12,
    )
}

/// The law by hand: F·n dS = (kR + w cos θ)R² sin θ, so the flux is
/// 2π(kR³(1 − cos Θ) + wR² sin²Θ/2).
pub fn flux_law(r: f64, cap: f64, k: f64, w: f64) -> f64 {
    TAU * (k * r.powi(3) * (1. - cap.cos()) + w * r * r * cap.sin().powi(2) / 2.)
}

fn flux_rows(run: &Run) -> Vec<Observable> {
    let (r, cap, k, w) = (
        run.get_param(0),
        run.get_param(1),
        run.get_param(2),
        run.get_param(3),
    );
    vec![
        Row::new("flux out through the cap", run.q(FLUX_))
            .against(pure(flux_law(r, cap, k, w)))
            .row(),
        Row::new(
            "the cap's area, ∬ |r_θ × r_φ|",
            run.q(Letter::<Pure>::new("the cap's area")),
        )
        .against(pure(TAU * r * r * (1. - cap.cos())))
        .row(),
        Row::new("flux, by the double integral's law", pure(by_double(run)))
            .against(pure(flux_law(r, cap, k, w)))
            .row(),
    ]
}

/// The oblique view: the sphere's middle, how much a unit spans, and the turn and tilt.
const CENTRE: [f32; 2] = [0.62, 0.56];
const SCALE: f32 = 0.24;
const TURN: f64 = 0.6;
const TILT: f64 = 0.45;

fn view(p: [f64; 3]) -> [f32; 2] {
    let (c, s) = (TURN.cos(), TURN.sin());
    let (x, y) = (p[0] * c - p[1] * s, p[0] * s + p[1] * c);
    let up = p[2] * TILT.cos() - y * TILT.sin();
    [CENTRE[0] + SCALE * x as f32, CENTRE[1] - SCALE * up as f32]
}

fn flux_draw(run: &Run, stage: &mut Stage) {
    let (r, cap) = (run.get_param(0), run.get_param(1));
    let point = |th: f64, ph: f64| {
        [
            r * th.sin() * ph.cos(),
            r * th.sin() * ph.sin(),
            r * th.cos(),
        ]
    };
    // The whole sphere faint, the cap's circles and meridians bright.
    for i in 0..=8 {
        let th = PI * f64::from(i) / 8.;
        let ring: Vec<[f32; 2]> = (0..=60)
            .map(|j| view(point(th, TAU * f64::from(j) / 60.)))
            .collect();
        stage.path(&ring, kit::pen::HAIR, ink::DIM, 0.6, 0.);
    }
    for i in 0..=6 {
        let th = cap * f64::from(i) / 6.;
        let ring: Vec<[f32; 2]> = (0..=60)
            .map(|j| view(point(th, TAU * f64::from(j) / 60.)))
            .collect();
        stage.path(&ring, kit::pen::FINE, ink::VIOLET, 0.9, 0.2);
    }
    for j in 0..12 {
        let ph = TAU * f64::from(j) / 12.;
        let line: Vec<[f32; 2]> = (0..=30)
            .map(|i| view(point(cap * f64::from(i) / 30., ph)))
            .collect();
        stage.path(&line, kit::pen::FINE, ink::VIOLET, 0.9, 0.2);
    }
    // At patches over the cap, the field's push through each, as an arrow along the normal.
    for i in 1..=4 {
        let th = cap * (f64::from(i) - 0.5) / 4.;
        for j in 0..10 {
            let ph = TAU * (f64::from(j) + 0.5) / 10.;
            let p = point(th, ph);
            let push = run.value_of(F_ON_THE_NORMAL, [th, ph, 0.]) / (r * r * th.sin()).max(1e-6);
            let len = 0.25 * push;
            let tip = [
                p[0] * (1. + len / r),
                p[1] * (1. + len / r),
                p[2] * (1. + len / r),
            ];
            stage.arrow(
                view(p),
                view(tip),
                kit::pen::FINE,
                if push >= 0. { ink::HOT } else { ink::COOL },
                0.9,
                0.3,
            );
        }
    }
    stage.tag(
        [1.18, 0.4],
        format!("flux {}", short(run.get("flux"))),
        ink::GOLD,
        Anchor::Start,
    );
}

fn flux_plot(run: &Run) -> Plot {
    let (r, k, w) = (run.get_param(0), run.get_param(2), run.get_param(3));
    Plot {
        x: Axis::new("how far down the cap reaches", 0., PI).word("rad"),
        y: Axis::around(
            "flux",
            (0..=20).map(|i| flux_law(r, PI * f64::from(i) / 20., k, w)),
        ),
        series: vec![
            Series::measured(
                "the integrals",
                Trace::Dots,
                vec![[run.get_param(1), run.get("flux")]],
                ink::GOLD,
            ),
            Series::law(
                "2π(kR³(1 − cos Θ) + wR² sin²Θ/2)",
                0.,
                PI,
                80,
                |c| flux_law(r, c, k, w),
            ),
        ],
    }
}

fn flux_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (r, cap) = (run.get_param(0), run.get_param(1));
    let point = |th: f64, ph: f64| {
        view([
            r * th.sin() * ph.cos(),
            r * th.sin() * ph.sin(),
            r * th.cos(),
        ])
    };
    algebra::places(
        run,
        &[
            FLUX_.at([1.22, 0.4]),
            ROUND_EACH_CIRCLE.at(point(cap / 2., 0.)),
            F_ON_THE_NORMAL.at(point(cap / 3., 1.)),
            N_X.at(point(cap / 3., 2.)),
            N_Y.at(point(cap / 3., 3.)),
            N_Z.at(point(0.1, 0.)),
            F_Z.at(point(0.2, 4.)),
            X.at(point(cap * 0.7, 0.3)),
            Y.at(point(cap * 0.7, 1.8)),
            Z.at(point(cap * 0.7, 3.3)),
            THETA.at(point(cap, 0.)),
            PHI.at(point(cap, 5.)),
        ],
    )
}

pub static FLUX_SPEC: Spec = Spec::new(flux_form, flux_rows, flux_draw, flux_plot, flux_places);

pub const FLUX: Lens = Lens {
    params: FLUX_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("flux", |_| Box::new(Algebra::new(&FLUX_SPEC, FLUX_PARAMS)))
};

/// The flux's own law through a flat piece, as a part of another lens's form: an even field
/// through a flat surface of area vector `area`, F·A (the dot product's own law), marked there
/// as this lens.
pub fn flux_through<'b, T: crate::units::Unit, D, A>(
    b: &'b Build<T>,
    field: crate::algebra::Vector<'b, D, 3>,
    area: crate::algebra::Vector<'b, A, 3>,
) -> crate::algebra::N<'b, <D as crate::units::Times<A>>::Out>
where
    D: crate::units::Dimension + crate::units::Times<A>,
{
    b.part("flux", "the field through the surface", 0., || {
        crossing(b, field, area)
    })
}

/// The flux's own law for an even flow straight through a flat area, as a part of another lens's
/// form: the flow `v` times the area `a`, v·A, marked there as this lens.
pub fn through<'b, T: crate::units::Unit, V, A>(
    b: &'b Build<T>,
    v: N<'b, V>,
    a: N<'b, A>,
) -> N<'b, <V as crate::units::Times<A>>::Out>
where
    V: crate::units::Times<A>,
{
    b.part("flux", "the flow through the area", 0., || v * a)
}

/// [`flux_through`] and [`through`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let v = |x: f64, y: f64, z: f64| {
        crate::algebra::Vector::new(&b, [b.number(x), b.number(y), b.number(z)])
    };
    flux_through(&b, v(1., 0., 2.), v(0., 0., 1.));
    through(&b, b.number(2.), b.number(3.));
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_flux_is_the_field_through_each_patch_added_up() {
        let mut m = Algebra::new(&FLUX_SPEC, FLUX_PARAMS);
        for &(r, cap, k, w) in &[(1., 1.6, 0.6, 0.5), (1.5, PI, 1., -1.), (0.5, 0.3, 0., 1.)] {
            m.set(&[r, cap, k, w]);
            m.step(crate::dt!(0.05));
            // Patches by hand: each a small piece of the sphere, its outward normal times its area.
            let (nt, np) = (400, 400);
            let mut sum = 0.;
            for i in 0..nt {
                let th = cap * (f64::from(i) + 0.5) / f64::from(nt);
                for j in 0..np {
                    let ph = TAU * (f64::from(j) + 0.5) / f64::from(np);
                    let n = [th.sin() * ph.cos(), th.sin() * ph.sin(), th.cos()];
                    let p = [r * n[0], r * n[1], r * n[2]];
                    let field = [k * p[0], k * p[1], k * p[2] + w];
                    let area = r * r * th.sin() * (cap / f64::from(nt)) * (TAU / f64::from(np));
                    sum += (field[0] * n[0] + field[1] * n[1] + field[2] * n[2]) * area;
                }
            }
            let law = flux_law(r, cap, k, w);
            assert!((sum - law).abs() < 1e-4 * law.abs().max(1.));
            assert!((m.run.get("flux") - law).abs() < 1e-9, "{r} {cap}");
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_flux() {
        super::super::plane::every_part_moves_a_row(&FLUX, &FLUX_SPEC, FLUX_PARAMS);
    }
}
