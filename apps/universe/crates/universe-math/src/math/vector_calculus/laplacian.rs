//! The Laplacian: the divergence of the gradient, ∂²f/∂x² + ∂²f/∂y², how far a field at a
//! place sits below the mean of the field round it: the mean on a small circle of radius r
//! less the value at its middle is r²/4 times it. A saddle x² − y² adds nothing to it.

use super::plane::{Plane, field, joined_as_one};
use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::math::calculus::area_under;
use crate::math::linear::toward;
use crate::math::number::squared;
use crate::math::pure;
use crate::math::trigonometry::sine;
use crate::math::vector_calculus::{divergence_in, gradient_at, partial_of};
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};
use std::f64::consts::TAU;

const WAVES_ACROSS_X: Slider<Pure> =
    Slider::new(0, Range::new("waves across x", 0.5, 2., 1.).sym("a"));
const WAVES_ACROSS_Y: Slider<Pure> =
    Slider::new(1, Range::new("waves across y", 0.5, 2., 0.8).sym("b"));
const SADDLE: Slider<Pure> = Slider::new(2, Range::new("saddle", -0.3, 0.3, 0.15).sym("k"));
const THE_POINT_S_X: Slider<Pure> =
    Slider::new(3, Range::new("the point's x", -2., 2., 0.7).sym("x₁"));
const THE_POINT_S_Y: Slider<Pure> =
    Slider::new(4, Range::new("the point's y", -2., 2., 0.9).sym("y₁"));

pub const LAP_PARAMS: &[Param] = &[
    WAVES_ACROSS_X.param,
    WAVES_ACROSS_Y.param,
    SADDLE.param,
    THE_POINT_S_X.param,
    THE_POINT_S_Y.param,
];

const F: Letter<Pure> = Letter::new("f");
const F_ON_THE_CIRCLE: Letter<Pure> = Letter::new("f on the circle");
const MEAN_ROUND: Letter<Pure> = Letter::new("mean round");
const F_AT_THE_MIDDLE: Letter<Pure> = Letter::new("f at the middle");
const FOUR_MEAN_MINUS_F_OVER_R2: Letter<Pure> = Letter::new("4(mean − f)/r²");
const THETA: Letter<Pure> = Letter::new("θ");
const R: Letter<Pure> = Letter::new("r");
const DELTA_F: Letter<Pure> = Letter::new("Δf");
const DF_OVER_DX: Letter<Pure> = Letter::new("∂f/∂x");
const DF_OVER_DY: Letter<Pure> = Letter::new("∂f/∂y");
const K_: Letter<Pure> = Letter::new("k");
/// The small circle's radius.
pub const RADIUS: f64 = 0.15;

/// f = sin(ax)·sin(by) + k·(x² − y²) at the place (`x`, `y`) (the sine's and the power's own
/// laws, gathered in `laws` for the caller to make one part each).
fn surface<'b>(
    b: &'b Build<Pure>,
    [a, bb, k]: [N<'b, One>; 3],
    x: N<'b, One>,
    y: N<'b, One>,
    laws: &mut [Vec<N<'b, One>>; 2],
) -> N<'b, One> {
    let (sx, sy) = (sine(b, a * x), sine(b, bb * y));
    let (xx, yy) = (squared(b, x), squared(b, y));
    let [sines, squares] = laws;
    sines.extend([sx, sy]);
    squares.extend([xx, yy]);
    sx * sy + k * (xx - yy)
}

/// Δf of the field `f` over the coordinates (`x`, `y`): the divergence (its own law) of f's
/// slopes along each (the partial derivative's own law, one part), its gradient. The slopes and
/// Δf: the Laplacian's lens and its entry both compute through it.
fn div_grad<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    f: N<'b, One>,
    [x, y]: [N<'b, One>; 2],
) -> ([N<'b, One>; 2], N<'b, One>) {
    let fx = partial_of(b, f, x);
    let fy = partial_of(b, f, y);
    b.join(fy, fx);
    ([fx, fy], divergence_in(b, [fx, fy], [x, y]))
}

/// The Laplacian's own law, as a part of another lens's form: Δf, the divergence of the
/// gradient of `f` over the coordinates (`x`, `y`), marked there as this lens.
pub fn laplacian_in<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    f: N<'b, One>,
    xs: [N<'b, One>; 2],
) -> N<'b, One> {
    b.part("laplacian", "the gradient's divergence", 0., || {
        div_grad(b, f, xs).1
    })
}

/// f as a field of the plane, its slopes along x and y (the partial derivative's own law), their
/// divergence (the Laplacian; the divergence's own law; the gradient's own law reads its climb), and the mean of f round the circle of radius r about (x₁, y₁) (its points by
/// the vector's own law), a definite integral over the angle (coordinate 2; the integral's own
/// law) over 2π.
pub fn lap_form() -> Form {
    let bb = Build::<Pure>::new();
    let a = bb.slider(WAVES_ACROSS_X, Letter::new("a"));
    let b = bb.slider(WAVES_ACROSS_Y, Letter::new("b"));
    let k = bb.slider(SADDLE, K_);
    let x1 = bb.slider(THE_POINT_S_X, Letter::new("x₁"));
    let y1 = bb.slider(THE_POINT_S_Y, Letter::new("y₁"));
    let x = bb.name::<Pure>(bb.axis::<Pure>(0), "x");
    let y = bb.name::<Pure>(bb.axis::<Pure>(1), "y");
    let mut laws = [Vec::new(), Vec::new()];
    let field = bb.named(surface(&bb, [a, b, k], x, y, &mut laws), F);
    let ([fx, fy], lap) = div_grad(&bb, field, [x, y]);
    bb.named(fx, DF_OVER_DX);
    bb.named(fy, DF_OVER_DY);
    let lap = bb.named(lap, DELTA_F);
    // The circle round the point.
    let th = bb.named(bb.axis::<Pure>(2), THETA);
    let r = bb.constant_as(RADIUS, R);
    let [rc, rs] = toward(&bb, r, th).xs;
    let on = bb.named(
        surface(&bb, [a, b, k], x1 + rc, y1 + rs, &mut laws),
        F_ON_THE_CIRCLE,
    );
    let zero = bb.zero::<One>();
    let tau = bb.constant::<Pure>(TAU, "2π");
    let mean = bb.named(area_under(&bb, on, th, zero, tau) / tau, MEAN_ROUND);
    let middle = bb.named(surface(&bb, [a, b, k], x1, y1, &mut laws), F_AT_THE_MIDDLE);
    let [sines, squares] = &laws;
    joined_as_one(&bb, sines);
    joined_as_one(&bb, squares);
    bb.named(
        bb.number(4.) * (mean - middle) / (r * r),
        FOUR_MEAN_MINUS_F_OVER_R2,
    );
    bb.root(lap);
    bb.finish()
}

/// The law by hand: Δ(sin ax sin by) = −(a² + b²) sin ax sin by; the saddle's is 0.
pub fn lap_law(a: f64, b: f64, x: f64, y: f64) -> f64 {
    -(a * a + b * b) * (a * x).sin() * (b * y).sin()
}

fn lap_after(run: &mut Run) {
    run.here = [run.get_param(3), run.get_param(4), 0.];
}

/// f by hand.
fn f_law(run: &Run, x: f64, y: f64) -> f64 {
    let (a, b, k) = (run.get_param(0), run.get_param(1), run.get_param(2));
    (a * x).sin() * (b * y).sin() + k * (x * x - y * y)
}

/// ∂f/∂x by hand: a·cos(ax)·sin(by) + 2k·x.
fn slope_x(run: &Run, x: f64, y: f64) -> f64 {
    let (a, b, k) = (run.get_param(0), run.get_param(1), run.get_param(2));
    a * (a * x).cos() * (b * y).sin() + 2. * k * x
}

/// ∂f/∂y by hand: b·sin(ax)·cos(by) − 2k·y.
fn slope_y(run: &Run, x: f64, y: f64) -> f64 {
    let (a, b, k) = (run.get_param(0), run.get_param(1), run.get_param(2));
    b * (a * x).sin() * (b * y).cos() - 2. * k * y
}

/// The form's f's climb along x at the point, the first part of its gradient (the gradient's
/// own law).
fn climb(run: &Run) -> f64 {
    let at = [run.get_param(3), run.get_param(4)];
    gradient_at(|p: [f64; 2]| field(run, "f", p[0], p[1]), at)[0]
}

fn lap_rows(run: &Run) -> Vec<Observable> {
    let (a, b, x, y) = (
        run.get_param(0),
        run.get_param(1),
        run.get_param(3),
        run.get_param(4),
    );
    let law = lap_law(a, b, x, y);
    vec![
        Row::new("Δf at the point", pure(field(run, "Δf", x, y)))
            .against(pure(law))
            .row(),
        Row::new("f at the point", pure(field(run, "f", x, y)))
            .against(pure(f_law(run, x, y)))
            .row(),
        Row::new("its climb along x, by the gradient's law", pure(climb(run)))
            .against(pure(slope_x(run, x, y)))
            .row(),
        Row::new("∂f/∂x at the point", pure(field(run, "∂f/∂x", x, y)))
            .against(pure(slope_x(run, x, y)))
            .row(),
        Row::new("∂f/∂y at the point", pure(field(run, "∂f/∂y", x, y)))
            .against(pure(slope_y(run, x, y)))
            .row(),
        Row::new("4(mean round − f)/r²", run.q(FOUR_MEAN_MINUS_F_OVER_R2))
            .against(pure(law))
            .row(),
    ]
}

const PLANE: Plane = Plane {
    corner: [0.12, 0.14],
    side: 0.72,
    span: 2.5,
};
const SMALL: Plane = Plane {
    corner: [0.98, 0.3],
    side: 0.44,
    span: 2.5,
};

fn lap_draw(run: &Run, stage: &mut Stage) {
    let (a, b, k) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let (x1, y1) = (run.get_param(3), run.get_param(4));
    let top = 1. + 2.5 * 2.5 * k.abs();
    PLANE.heat(stage, 30, top, |x, y| field(run, "f", x, y));
    PLANE.frame(stage);
    let ring = PLANE.len(RADIUS * 3.);
    stage.ring(PLANE.at(x1, y1), ring, kit::pen::LINE, ink::GOLD, 0.95, 0.4);
    kit::ball(stage, PLANE.at(x1, y1), 0.008, ink::INK, 0.4);
    SMALL.heat(stage, 22, a * a + b * b, |x, y| field(run, "Δf", x, y));
    SMALL.frame(stage);
    stage.disc(SMALL.at(x1, y1), 0.007, ink::INK, 1., 0.4);
    stage.tag(
        [SMALL.corner[0], SMALL.corner[1] - 0.03],
        format!("Δf {}", short(field(run, "Δf", x1, y1))),
        ink::INK,
        Anchor::Start,
    );
    stage.tag(
        [SMALL.corner[0], SMALL.corner[1] + SMALL.side + 0.05],
        format!("4(mean − f)/r² {}", short(run.get("4(mean − f)/r²"))),
        ink::GOLD,
        Anchor::Start,
    );
}

fn lap_plot(run: &Run) -> Plot {
    let (a, b, y1) = (run.get_param(0), run.get_param(1), run.get_param(4));
    Plot {
        x: Axis::new("x, y held at y₁", -2.5, 2.5),
        y: Axis::new("Δf", -8.2, 8.2),
        series: vec![
            Series::measured(
                "partials of partials",
                Trace::Line,
                crate::curve(-2.5, 2.5, 100, |x| field(run, "Δf", x, y1)),
                ink::GOLD,
            ),
            Series::law("−(a² + b²) sin ax sin by", -2.5, 2.5, 100, |x| {
                lap_law(a, b, x, y1)
            }),
        ],
    }
}

fn lap_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x1, y1) = (run.get_param(3), run.get_param(4));
    let r = RADIUS * 3.;
    algebra::places(
        run,
        &[
            F.at(PLANE.at(x1, y1)),
            F_ON_THE_CIRCLE.at(PLANE.at(x1 + r, y1)),
            MEAN_ROUND.at(PLANE.at(x1, y1 + r)),
            F_AT_THE_MIDDLE.at(PLANE.at(x1 - r, y1)),
            FOUR_MEAN_MINUS_F_OVER_R2.at(PLANE.at(x1, y1 - r)),
            THETA.at(PLANE.at(x1 + r * 0.7, y1 + r * 0.7)),
            R.at(PLANE.at(x1 - r * 0.7, y1 - r * 0.7)),
            DELTA_F.at(SMALL.at(x1, y1)),
            DF_OVER_DX.at(PLANE.at(x1 + 0.8, y1)),
            DF_OVER_DY.at(PLANE.at(x1, y1 + 0.8)),
            K_.at(PLANE.at(2., -2.)),
        ],
    )
}

pub static LAP_SPEC: Spec = Spec {
    after: Some(lap_after),
    ..Spec::new(lap_form, lap_rows, lap_draw, lap_plot, lap_places)
};

pub const LAPLACIAN: Lens = Lens {
    params: LAP_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("laplacian", |_| {
        Box::new(Algebra::new(&LAP_SPEC, LAP_PARAMS))
    })
};

/// The Laplacian's own law on a grid, as a part of another lens's form: how far `v` is below
/// the mean of its `neighbours` (two along each axis), (Σ neighbours − k·v)/step², marked
/// there as this lens.
pub fn laplacian_on<'b, T: crate::units::Unit, D, L>(
    b: &'b Build<T>,
    v: crate::algebra::N<'b, D>,
    neighbours: &[crate::algebra::N<'b, D>],
    step: crate::algebra::N<'b, L>,
) -> crate::algebra::N<'b, Bend<D, L>>
where
    D: crate::units::Dimension + crate::units::Per<<L as crate::units::Times<L>>::Out>,
    L: crate::units::Times<L>,
    crate::units::One: crate::units::Times<D, Out = D>,
{
    b.part("laplacian", "below its neighbours' mean", 0., || {
        let k = b.number(neighbours.len() as f64);
        (b.sum(neighbours) - k * v) / (step * step)
    })
}

/// A quantity per length squared: the unit of a bend.
pub type Bend<D, L> = <D as crate::units::Per<<L as crate::units::Times<L>>::Out>>::Out;

/// [`laplacian_on`] and [`laplacian_in`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let k = |x: f64| b.number(x);
    laplacian_on(&b, k(1.), &[k(0.5), k(2.), k(1.), k(1.2)], k(0.5));
    let (x, y) = (b.axis::<Pure>(0), b.axis::<Pure>(1));
    laplacian_in(&b, x * x * y, [x, y]);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("laplacian");

/// The Laplacian's own law, as a law called: Σ ∂²f/∂xᵢ² of `f` at `at`, each the second
/// difference over a step `h` along an axis.
pub fn laplacian_at<const K: usize>(f: impl Fn([f64; K]) -> f64, at: [f64; K], h: f64) -> f64 {
    let f0 = f(at);
    let moved = |i: usize, d: f64| {
        let mut p = at;
        if let Some(c) = p.get_mut(i) {
            *c += d;
        }
        f(p)
    };
    LAW.gives(
        (0..K)
            .map(|i| (moved(i, h) - 2. * f0 + moved(i, -h)) / (h * h))
            .sum(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_laplacian_is_the_mean_round_less_the_middle_and_a_saddle_adds_none() {
        let mut m = Algebra::new(&LAP_SPEC, LAP_PARAMS);
        for &(a, b, k, x, y) in &[
            (1., 0.8, 0.15, 0.7, 0.9),
            (2., 0.5, -0.3, -1.2, 1.4),
            (0.5, 2., 0., 1.9, -0.6),
        ] {
            m.set(&[a, b, k, x, y]);
            m.step(crate::dt!(0.05));
            m.step(crate::dt!(0.05));
            let law = lap_law(a, b, x, y);
            assert!((field(&m.run, "Δf", x, y) - law).abs() < 1e-9, "{a} {b}");
            // Second differences by hand, apart from the derivative's rules.
            let h = 1e-3;
            let f = |x: f64, y: f64| (a * x).sin() * (b * y).sin() + k * (x * x - y * y);
            let by_hand =
                (f(x + h, y) + f(x - h, y) + f(x, y + h) + f(x, y - h) - 4. * f(x, y)) / (h * h);
            assert!((by_hand - law).abs() < 1e-4 * law.abs().max(1.));
            let mean = m.run.get("4(mean − f)/r²");
            assert!(
                (mean - law).abs() < 0.02 * law.abs().max(0.2),
                "{mean} vs {law}"
            );
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_laplacian() {
        super::super::plane::every_part_moves_a_row(&LAPLACIAN, &LAP_SPEC, LAP_PARAMS);
    }
}
