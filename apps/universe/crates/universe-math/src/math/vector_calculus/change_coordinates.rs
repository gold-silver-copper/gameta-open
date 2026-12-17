//! Changing coordinates in a double integral: over a disk, by squares dx dy between the
//! circle's two heights, or by rings r dθ dr, the small polar cell's area being |J| dr dθ with
//! J the determinant of the map's partial derivatives, here r.

use super::plane::{Plane, field, joined_as_one};
use crate::algebra::{self, Algebra, Build, Form, Letter, Matrix, N, Run, Spec};
use crate::math::calculus::area_under;
use crate::math::functions::exp_of;
use crate::math::linear::det_of_form;
use crate::math::number::{square_root, squared};
use crate::math::pure;
use crate::math::trigonometry::from_polar_in;
use crate::math::vector_calculus::{double_integral, partial_of};
use crate::units::{One, Pure};
use crate::{
    Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink, kit,
};
use std::f64::consts::{PI, TAU};

const RADIUS_OF_THE_DISK: Slider<Pure> =
    Slider::new(0, Range::new("radius of the disk", 0.3, 2.5, 1.5).sym("R"));
const HOW_FAST_IT_FALLS_AWAY: Slider<Pure> = Slider::new(
    1,
    Range::new("how fast it falls away", 0.2, 2., 0.6).sym("k"),
);

pub const POLAR_PARAMS: &[Param] = &[RADIUS_OF_THE_DISK.param, HOW_FAST_IT_FALLS_AWAY.param];

const INT2_F_R_DR_D_THETA: Letter<Pure> = Letter::new("∬ f r dr dθ");
const INT2_F_DX_DY: Letter<Pure> = Letter::new("∬ f dx dy");
const J: Letter<Pure> = Letter::new("J");
const F_J: Letter<Pure> = Letter::new("f·J");
const X: Letter<Pure> = Letter::new("X");
const Y: Letter<Pure> = Letter::new("Y");
const F: Letter<Pure> = Letter::new("f");
const ROOT_R2_MINUS_X2: Letter<Pure> = Letter::new("√(R² − x²)");
const R: Letter<Pure> = Letter::new("R");
const K: Letter<Pure> = Letter::new("k");

/// f = e^(−k(x² + y²)) at (`x`, `y`) (the squares the power's own law, e the exponential's),
/// with its squares and its height.
fn fall<'b>(b: &'b Build<Pure>, k: N<'b, One>, x: N<'b, One>, y: N<'b, One>) -> [N<'b, One>; 3] {
    let (xx, yy) = (squared(b, x), squared(b, y));
    [xx, yy, exp_of(b, -(k * (xx + yy)))]
}

/// f = e^(−k(x² + y²)); over the disk by squares (y between ∓√(R² − x²), the root by the roots'
/// own law, then x), and by the polar map x = r cos θ, y = r sin θ (polar coordinates' own law;
/// r the coordinate 0, θ the coordinate 1), whose Jacobian is the determinant (its own law) of
/// its partial derivatives (theirs); each integral the integral's own law.
pub fn polar_form() -> Form {
    let b = Build::<Pure>::new();
    let big_r = b.slider(RADIUS_OF_THE_DISK, R);
    let k = b.slider(HOW_FAST_IT_FALLS_AWAY, K);
    let x = b.axis::<Pure>(0);
    let y = b.axis::<Pure>(1);
    let [xx, yy, height] = fall(&b, k, x, y);
    b.named(height, F);
    // By squares.
    let rr = squared(&b, big_r);
    let reach = b.named(square_root(&b, rr - xx), ROOT_R2_MINUS_X2);
    b.hush(reach);
    let column = b.name::<Pure>(area_under(&b, height, y, -reach, reach), "up a column");
    b.hush(column);
    let squares = b.named(area_under(&b, column, x, -big_r, big_r), INT2_F_DX_DY);
    // By rings: r and θ are the coordinates 0 and 1 again, read as a radius and an angle.
    let (r, th) = (b.name::<Pure>(x, "r"), b.name::<Pure>(y, "θ"));
    let [px, py] = from_polar_in(&b, r, th).xs;
    b.named(px, X);
    b.hush(b.named(py, Y));
    let slopes = [
        partial_of(&b, px, r),
        partial_of(&b, px, th),
        partial_of(&b, py, r),
        partial_of(&b, py, th),
    ];
    joined_as_one(&b, &slopes);
    let [xr, xt, yr, yt] = slopes;
    let jac = b.named(det_of_form(&b, Matrix::new(&b, [[xr, xt], [yr, yt]])), J);
    let [xx2, yy2, on] = fall(&b, k, px, py);
    joined_as_one(&b, &[xx, yy, rr, xx2, yy2]);
    b.join(on, height);
    let cell = b.named(on * jac, F_J);
    b.hush(cell);
    let zero = b.zero::<One>();
    let tau = b.constant::<Pure>(TAU, "2π");
    let ring = b.name::<Pure>(area_under(&b, cell, th, zero, tau), "round a ring");
    b.hush(ring);
    let rings = b.named(area_under(&b, ring, r, zero, big_r), INT2_F_R_DR_D_THETA);
    joined_as_one(&b, &[column, squares, ring, rings]);
    b.root(rings);
    b.finish()
}

/// The rings added up again, the form's f·J over r and θ, by the double integral's own law.
fn by_double(run: &Run) -> f64 {
    let big_r = run.get_param(0);
    double_integral(|r, th| field(run, "f·J", r, th), [0., big_r], [0., TAU], 12)
}

/// The law by hand: ∫₀ᴿ e^(−kr²)·2πr dr = (π/k)(1 − e^(−kR²)).
pub fn polar_law(r: f64, k: f64) -> f64 {
    PI / k * (1. - (-k * r * r).exp())
}

fn polar_rows(run: &Run) -> Vec<Observable> {
    let (r, k) = (run.get_param(0), run.get_param(1));
    let law = polar_law(r, k);
    vec![
        Row::new("by rings, ∬ f r dr dθ", run.q(INT2_F_R_DR_D_THETA))
            .against(pure(law))
            .row(),
        Row::new("by squares, ∬ f dx dy", run.q(INT2_F_DX_DY))
            .against(pure(law))
            .row(),
        Row::new("by rings, the double integral's law", pure(by_double(run)))
            .against(pure(law))
            .row(),
        Row::new("J at r = 1", pure(field(run, "J", 1., 0.7)))
            .against(pure(1.))
            .row(),
    ]
}

const PLANE: Plane = Plane::middle(2.6);

fn polar_draw(run: &Run, stage: &mut Stage) {
    let (big_r, _) = (run.get_param(0), run.get_param(1));
    PLANE.heat(stage, 30, 1., |x, y| {
        if x.hypot(y) <= big_r {
            field(run, "f", x, y)
        } else {
            0.
        }
    });
    PLANE.frame(stage);
    // The rings and spokes the second way cuts the disk into.
    for i in 1..=6 {
        let r = big_r * f64::from(i) / 6.;
        stage.ring(
            PLANE.at(0., 0.),
            PLANE.len(r),
            kit::pen::HAIR,
            ink::INK,
            0.6,
            0.,
        );
    }
    for j in 0..16 {
        let th = TAU * f64::from(j) / 16.;
        stage.line(
            PLANE.at(0., 0.),
            PLANE.at(big_r * th.cos(), big_r * th.sin()),
            kit::pen::HAIR,
            ink::INK,
            0.6,
            0.,
        );
    }
    // One cell, its sides dr and r dθ.
    let (r0, r1) = (big_r * 4. / 6., big_r * 5. / 6.);
    let (t0, t1) = (TAU * 2. / 16., TAU * 3. / 16.);
    let corners: Vec<[f32; 2]> = [(r0, t0), (r1, t0), (r1, t1), (r0, t1), (r0, t0)]
        .iter()
        .map(|(r, t)| PLANE.at(r * t.cos(), r * t.sin()))
        .collect();
    stage.path(&corners, kit::pen::LINE, ink::GOLD, 0.95, 0.5);
    stage.ring(
        PLANE.at(0., 0.),
        PLANE.len(big_r),
        kit::pen::LINE,
        ink::VIOLET,
        0.95,
        0.3,
    );
}

fn polar_plot(run: &Run) -> Plot {
    let k = run.get_param(1);
    Plot {
        x: Axis::new("radius of the disk", 0., 2.6),
        y: Axis::new("∬ f dA", 0., PI / k * 1.1),
        series: vec![
            Series::measured(
                "by rings",
                Trace::Dots,
                vec![[run.get_param(0), run.get("∬ f r dr dθ")]],
                ink::GOLD,
            ),
            Series::law("(π/k)(1 − e^(−kR²))", 0., 2.6, 80, |r| {
                polar_law(r, k)
            }),
        ],
    }
}

fn polar_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let big_r = run.get_param(0);
    let r = big_r * 0.75;
    let t = TAU * 2.5 / 16.;
    algebra::places(
        run,
        &[
            INT2_F_R_DR_D_THETA.at(PLANE.at(big_r * 0.7, -big_r * 0.7)),
            INT2_F_DX_DY.at(PLANE.at(-big_r * 0.7, -big_r * 0.7)),
            J.at(PLANE.at(r * t.cos(), r * t.sin())),
            F_J.at(PLANE.at(r * (t + 0.6).cos(), r * (t + 0.6).sin())),
            X.at(PLANE.at(big_r, 0.)),
            Y.at(PLANE.at(0., big_r)),
            F.at(PLANE.at(0., 0.)),
            ROOT_R2_MINUS_X2.at(PLANE.at(-big_r * 0.5, big_r * 0.85)),
            R.at(PLANE.at(-big_r, 0.)),
            K.at(PLANE.at(0., -big_r)),
        ],
    )
}

pub static POLAR_SPEC: Spec =
    Spec::new(polar_form, polar_rows, polar_draw, polar_plot, polar_places);

pub const CHANGE_COORDINATES: Lens = Lens {
    formula: Some("change-of-variables"),
    params: POLAR_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("change-coordinates", |_| {
        Box::new(Algebra::new(&POLAR_SPEC, POLAR_PARAMS))
    })
};

static LAW: crate::law::Law = crate::law::Law::new("change-coordinates");

/// Changing coordinates' own law in space, as a law called: ∭ f over the ball of radius
/// `radius` in spherical coordinates (r, θ from the top, φ round), each little box
/// r²·sin θ·dr·dθ·dφ, the integral's own law with `steps` pieces along each.
pub fn in_spherical(f: impl Fn(f64, f64, f64) -> f64, radius: f64, steps: usize) -> f64 {
    use crate::math::calculus::area_of;
    use std::f64::consts::PI;
    let total = area_of(
        |r| {
            area_of(
                |th| {
                    let st = crate::math::trigonometry::sin(th);
                    area_of(|ph| f(r, th, ph), 0., TAU, steps) * r * r * st
                },
                0.,
                PI,
                steps,
            )
        },
        0.,
        radius,
        steps,
    );
    LAW.gives(total)
}

/// Changing coordinates' own law, as a law called: ∬ f over the disc of radius `radius` in
/// polar coordinates, each little box r·dr·dθ by the determinant of the change (the
/// determinant's own law), the integral by the double integral's own law.
pub fn over_disc(f: impl Fn(f64, f64) -> f64, radius: f64, steps: usize) -> f64 {
    let stretch = |r: f64, th: f64| {
        let (c, s) = (
            crate::math::trigonometry::cos(th),
            crate::math::trigonometry::sin(th),
        );
        crate::math::linear::det_of([[c, -r * s], [s, r * c]]).abs()
    };
    LAW.gives(crate::math::vector_calculus::double_integral(
        |r, th| f(r, th) * stretch(r, th),
        [0., radius],
        [0., std::f64::consts::TAU],
        steps,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn rings_and_squares_give_the_disk_the_same() {
        let mut m = Algebra::new(&POLAR_SPEC, POLAR_PARAMS);
        for &(r, k) in &[(1.5, 0.6), (0.3, 2.), (2.5, 0.2)] {
            m.set(&[r, k]);
            m.step(crate::dt!(0.05));
            // Small squares whose middles lie in the disk, apart from both integrals.
            let n = 1200;
            let h = 2. * r / f64::from(n);
            let mut sum = 0.;
            for i in 0..n {
                for j in 0..n {
                    let (x, y) = (-r + (f64::from(i) + 0.5) * h, -r + (f64::from(j) + 0.5) * h);
                    if x.hypot(y) <= r {
                        sum += (-k * (x * x + y * y)).exp() * h * h;
                    }
                }
            }
            let law = polar_law(r, k);
            assert!((sum - law).abs() < 3e-3 * law, "{sum} vs {law}");
            assert!((m.run.get("∬ f r dr dθ") - law).abs() < 1e-9 * law.max(1.));
            // The squares' way meets a square root at the circle's edge: a little slower to settle.
            assert!((m.run.get("∬ f dx dy") - law).abs() < 3e-3 * law, "{r} {k}");
            assert!((field(&m.run, "J", 1.3, 0.4) - 1.3).abs() < 1e-12);
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_rings() {
        // Without the Jacobian each ring counts as if it were as long as 2π.
        let mut m = Algebra::new(&POLAR_SPEC, POLAR_PARAMS);
        m.switch(1, false);
        m.step(crate::dt!(0.05));
        let law = polar_law(1.5, 0.6);
        assert!((m.run.get("∬ f r dr dθ") - law).abs() > 0.1 * law);
    }
}
