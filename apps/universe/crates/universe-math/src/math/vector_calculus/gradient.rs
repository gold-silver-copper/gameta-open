//! The gradient: the vector of a field's partial derivatives, pointing up its steepest climb,
//! as long as that climb is steep. The slope in any direction u is its dot product with u.

use super::marked_as_one;
use super::plane::{Plane, field};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::math::functions::exp_of;
use crate::math::linear::{dot, toward};
use crate::math::number::squared;
use crate::math::pure;
use crate::math::trigonometry::hypotenuse;
use crate::math::vector_calculus::partial_of;
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};
use std::f64::consts::TAU;

const SECOND_HILL_S_HEIGHT: Slider<Pure> = Slider::new(
    0,
    Range::new("second hill's height", -1., 1., -0.6).sym("d"),
);
const DIRECTION: Slider<Pure> = Slider::new(1, Range::new("direction", 0., 3., 0.8).sym("θ"));
const THE_POINT_S_X: Slider<Pure> =
    Slider::new(2, Range::new("the point's x", -2., 2., -0.5).sym("x₁"));
const THE_POINT_S_Y: Slider<Pure> =
    Slider::new(3, Range::new("the point's y", -2., 2., -0.9).sym("y₁"));

pub const GRAD_PARAMS: &[Param] = &[
    SECOND_HILL_S_HEIGHT.param,
    DIRECTION.param,
    THE_POINT_S_X.param,
    THE_POINT_S_Y.param,
];

const F: Letter<Pure> = Letter::new("f");
const DF_OVER_DX: Letter<Pure> = Letter::new("∂f/∂x");
const DF_OVER_DY: Letter<Pure> = Letter::new("∂f/∂y");
const DELF: Letter<Pure> = Letter::new("|∇f|");
const U_DELF: Letter<Pure> = Letter::new("u·∇f");
const THETA: Letter<Pure> = Letter::new("θ");
const D: Letter<Pure> = Letter::new("d");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");

/// The gradient of `f` over the coordinates `xs` (made by [`Build::axis`]): its partial
/// derivatives along each (the partial derivative's own law, one part): the gradient's lens and
/// its entry both compute through it.
fn grad<'b, T: crate::units::Unit, D, X, const K: usize>(
    b: &'b Build<T>,
    f: crate::algebra::N<'b, D>,
    xs: [crate::algebra::N<'b, X>; K],
) -> Vector<'b, <D as crate::units::Per<X>>::Out, K>
where
    D: crate::units::Per<X>,
{
    let parts = xs.map(|x| partial_of(b, f, x));
    if let Some((first, rest)) = parts.split_first() {
        for p in rest {
            b.join(*p, *first);
        }
    }
    Vector::new(b, parts)
}

/// The gradient's own law, as a part of another lens's form: ∇`f`, the vector of its partial
/// derivatives along the coordinates `xs`, marked there as this lens (its components taken
/// away together).
pub fn gradient_in<'b, T: crate::units::Unit, D, X, const K: usize>(
    b: &'b Build<T>,
    f: crate::algebra::N<'b, D>,
    xs: [crate::algebra::N<'b, X>; K],
) -> Vector<'b, <D as crate::units::Per<X>>::Out, K>
where
    D: crate::units::Per<X>,
{
    let parts = b.entry("gradient", || {
        let g = grad(b, f, xs);
        marked_as_one(b, &g.xs, "the climb, axis by axis", "gradient");
        g.xs
    });
    Vector::new(b, parts)
}

/// [`gradient_in`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let (x, y) = (b.axis::<Pure>(0), b.axis::<Pure>(1));
    gradient_in(&b, x * y, [x, y]);
    b.finish()
}

/// A hill e^(−(dx² + dy²)): its two squares (the power's own law) and its height (the
/// exponential's).
fn hill<'b>(
    b: &'b Build<Pure>,
    dx: crate::algebra::N<'b, One>,
    dy: crate::algebra::N<'b, One>,
) -> [crate::algebra::N<'b, One>; 3] {
    let (sx, sy) = (squared(b, dx), squared(b, dy));
    [sx, sy, exp_of(b, -(sx + sy))]
}

/// f(x, y) = e^(−((x − 1)² + y²)) + d·e^(−((x + 1)² + (y − ½)²)) (the squares the power's own
/// law, e the exponential's), its gradient, the gradient's size (Pythagoras), and the slope
/// along u = (cos θ, sin θ) (the vector's own law), u·∇f (the dot product's).
pub fn grad_form() -> Form {
    let b = Build::<Pure>::new();
    let d = b.slider(SECOND_HILL_S_HEIGHT, D);
    let th = b.slider(DIRECTION, THETA);
    let _ = (
        b.slider(THE_POINT_S_X, Letter::new("x₁")),
        b.slider(THE_POINT_S_Y, Letter::new("y₁")),
    );
    let x = b.named(b.axis::<Pure>(0), X);
    let y = b.named(b.axis::<Pure>(1), Y);
    let one = b.number(1.);
    let half = b.number(0.5);
    let [sx1, sy1, first] = hill(&b, x - one, y);
    let [sx2, sy2, second] = hill(&b, x + one, y - half);
    for sq in [sy1, sx2, sy2] {
        b.join(sq, sx1);
    }
    b.join(second, first);
    let surface = b.named(first + d * second, F);
    let g = grad(&b, surface, [x, y]);
    let [fx, fy] = g.xs;
    b.named(fx, DF_OVER_DX);
    b.named(fy, DF_OVER_DY);
    b.named(hypotenuse(&b, fx, fy), DELF);
    let u = toward(&b, one, th);
    let slope = b.named(dot(&b, u, g), U_DELF);
    b.root(slope);
    b.finish()
}

/// The gradient by hand: each hill e^(−r²) climbs by −2(x − cx, y − cy)e^(−r²).
pub fn grad_law(d: f64, x: f64, y: f64) -> (f64, f64) {
    let hill = |cx: f64, cy: f64| {
        let e = (-((x - cx).powi(2) + (y - cy).powi(2))).exp();
        (-2. * (x - cx) * e, -2. * (y - cy) * e)
    };
    let (a, b) = (hill(1., 0.), hill(-1., 0.5));
    (a.0 + d * b.0, a.1 + d * b.1)
}

fn grad_after(run: &mut Run) {
    run.here = [run.get_param(2), run.get_param(3), 0.];
}

fn grad_rows(run: &Run) -> Vec<Observable> {
    let (d, th, x, y) = (
        run.get_param(0),
        run.get_param(1),
        run.get_param(2),
        run.get_param(3),
    );
    let (gx, gy) = grad_law(d, x, y);
    let h = 1e-4;
    let (ux, uy) = (th.cos(), th.sin());
    let step = (field(run, "f", x + h * ux, y + h * uy) - field(run, "f", x - h * ux, y - h * uy))
        / (2. * h);
    vec![
        Row::new("slope along u, u·∇f", pure(field(run, "u·∇f", x, y)))
            .against(pure(ux * gx + uy * gy))
            .row(),
        Row::new("slope along u, a small step", pure(step))
            .against(pure(ux * gx + uy * gy))
            .row(),
        Row::new("|∇f|, the steepest slope", pure(field(run, "|∇f|", x, y)))
            .against(pure(gx.hypot(gy)))
            .row(),
    ]
}

const PLANE: Plane = Plane::middle(2.5);

fn grad_draw(run: &Run, stage: &mut Stage) {
    let (th, x1, y1) = (run.get_param(1), run.get_param(2), run.get_param(3));
    PLANE.heat(stage, 30, 1., |x, y| field(run, "f", x, y));
    PLANE.frame(stage);
    PLANE.arrows(stage, 12, 1., ink::MUTED, |x, y| {
        (field(run, "∂f/∂x", x, y), field(run, "∂f/∂y", x, y))
    });
    let p = PLANE.at(x1, y1);
    let (gx, gy) = (field(run, "∂f/∂x", x1, y1), field(run, "∂f/∂y", x1, y1));
    let k = 0.35;
    stage.arrow(
        p,
        PLANE.at(x1 + k * gx, y1 + k * gy),
        kit::pen::BOLD,
        ink::GOLD,
        1.,
        0.5,
    );
    let r = 0.6;
    stage.arrow(
        p,
        PLANE.at(x1 + r * th.cos(), y1 + r * th.sin()),
        kit::pen::LINE,
        ink::GREEN,
        1.,
        0.4,
    );
    kit::ball(stage, p, 0.01, ink::INK, 0.4);
    let tag = [PLANE.corner[0] + PLANE.side + 0.03, 0.4];
    stage.tag(
        tag,
        format!("∇f ({}, {})", short(gx), short(gy)),
        ink::GOLD,
        Anchor::Start,
    );
    stage.tag(
        [tag[0], tag[1] + 0.06],
        format!("u·∇f {}", short(field(run, "u·∇f", x1, y1))),
        ink::GREEN,
        Anchor::Start,
    );
}

fn grad_plot(run: &Run) -> Plot {
    let (x1, y1) = (run.get_param(2), run.get_param(3));
    let (gx, gy) = grad_law(run.get_param(0), x1, y1);
    // The slope along every direction: largest along the gradient, 0 across it.
    Plot {
        x: Axis::new("direction θ", 0., TAU).word("rad"),
        y: Axis::around("u·∇f", [-gx.hypot(gy), gx.hypot(gy)].into_iter()),
        series: vec![
            Series::measured(
                "the form",
                Trace::Line,
                crate::curve(0., TAU, 90, |t| {
                    t.cos() * field(run, "∂f/∂x", x1, y1) + t.sin() * field(run, "∂f/∂y", x1, y1)
                }),
                ink::GREEN,
            ),
            Series::law("|∇f| cos(θ − angle of ∇f)", 0., TAU, 90, |t| {
                gx.hypot(gy) * (t - gy.atan2(gx)).cos()
            }),
            Series::measured("θ set", Trace::Rule, vec![[run.get_param(1), 0.]], ink::INK),
        ],
    }
}

fn grad_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (th, x1, y1) = (run.get_param(1), run.get_param(2), run.get_param(3));
    let (gx, gy) = (field(run, "∂f/∂x", x1, y1), field(run, "∂f/∂y", x1, y1));
    algebra::places(
        run,
        &[
            F.at(PLANE.at(1., 0.)),
            DF_OVER_DX.at(PLANE.at(x1 + 0.35 * gx, y1)),
            DF_OVER_DY.at(PLANE.at(x1, y1 + 0.35 * gy)),
            DELF.at(PLANE.at(x1 + 0.35 * gx, y1 + 0.35 * gy)),
            U_DELF.at(PLANE.at(x1 + 0.6 * th.cos(), y1 + 0.6 * th.sin())),
            THETA.at(PLANE.at(x1 + 0.3 * th.cos(), y1 + 0.3 * th.sin())),
            D.at(PLANE.at(-1., 0.5)),
            X.at(PLANE.at(x1, -2.5)),
            Y.at(PLANE.at(-2.5, y1)),
        ],
    )
}

pub static GRAD_SPEC: Spec = Spec {
    after: Some(grad_after),
    ..Spec::new(grad_form, grad_rows, grad_draw, grad_plot, grad_places)
};

pub const GRADIENT: Lens = Lens {
    params: GRAD_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("gradient", |_| {
        Box::new(Algebra::new(&GRAD_SPEC, GRAD_PARAMS))
    })
};

static LAW: crate::law::Law = crate::law::Law::new("gradient");

/// The gradient's own law, as a law called: the slopes of `f` at `at` along each of its `K`
/// axes (at most three), each by the partial derivative's own law.
pub fn gradient_at<const K: usize>(f: impl Fn([f64; K]) -> f64, at: [f64; K]) -> [f64; K] {
    let lift =
        |p: [f64; 3]| -> [f64; K] { std::array::from_fn(|i| p.get(i).copied().unwrap_or(0.)) };
    let mut here = [0.; 3];
    for (h, a) in here.iter_mut().zip(at) {
        *h = a;
    }
    LAW.gives(std::array::from_fn(|i| {
        crate::math::vector_calculus::slope_along(|p| f(lift(p)), here, i)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_gradient_is_the_steepest_slope_and_its_dot_with_u_the_slope_along_u() {
        let mut m = Algebra::new(&GRAD_SPEC, GRAD_PARAMS);
        for &d in &[-0.6, 1., 0.] {
            m.set(&[d, 0.8, 0.4, 0.6]);
            m.step(crate::dt!(0.05));
            for i in 0..10 {
                let (x, y) = (-2. + 0.41 * f64::from(i), 1.8 - 0.37 * f64::from(i));
                let (gx, gy) = grad_law(d, x, y);
                assert!((field(&m.run, "∂f/∂x", x, y) - gx).abs() < 1e-9);
                assert!((field(&m.run, "|∇f|", x, y) - gx.hypot(gy)).abs() < 1e-9);
                // No direction climbs faster than the gradient's size; along it, exactly that.
                let best = (0..360)
                    .map(|k| {
                        let t = TAU * f64::from(k) / 360.;
                        t.cos() * gx + t.sin() * gy
                    })
                    .fold(f64::NEG_INFINITY, f64::max);
                assert!(best <= gx.hypot(gy) + 1e-12 && best > gx.hypot(gy) * 0.999);
            }
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_slope() {
        super::super::plane::every_part_moves_a_row(&GRADIENT, &GRAD_SPEC, GRAD_PARAMS);
    }
}
