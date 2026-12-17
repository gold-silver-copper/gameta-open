//! A line integral: the work a field does along a path, ∫ F·dr = ∫ F(r(θ))·r′(θ) dθ, the field's
//! push along the path added up step by step. Here the path is an arc of a circle.

use super::plane::{Plane, field};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::math::calculus::area_under;
use crate::math::linear::toward;
use crate::math::pure;
use crate::math::vector_calculus::{gradient_at, partial_of};
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};
use std::f64::consts::TAU;

const RADIUS: Slider<Pure> = Slider::new(0, Range::new("radius", 0.5, 2., 1.5).sym("R"));
const HOW_FAR_ROUND: Slider<Pure> =
    Slider::new(1, Range::new("how far round", 0.5, TAU, 2.2).sym("Θ"));
const OUTWARD_PUSH: Slider<Pure> =
    Slider::new(2, Range::new("outward push", -1., 1., 0.6).sym("g"));

pub const LINE_PARAMS: &[Param] = &[RADIUS.param, HOW_FAR_ROUND.param, OUTWARD_PUSH.param];

const INT_F_DR: Letter<Pure> = Letter::new("∫ F·dr");
const F_DR_OVER_D_THETA: Letter<Pure> = Letter::new("F·dr/dθ");
const X_THETA: Letter<Pure> = Letter::new("x(θ)");
const Y_THETA: Letter<Pure> = Letter::new("y(θ)");
const DX_OVER_D_THETA: Letter<Pure> = Letter::new("dx/dθ");
const DY_OVER_D_THETA: Letter<Pure> = Letter::new("dy/dθ");
const P: Letter<Pure> = Letter::new("P");
const G_X: Letter<Pure> = Letter::new("g·x");
const THETA: Letter<Pure> = Letter::new("θ");
const WORK_TO_THETA_PRIME: Letter<Pure> = Letter::new("work to θ′");
const R: Letter<Pure> = Letter::new("R");

/// What a field `f` adds along a path with the tangent `tangent`, f·tangent (the dot product's
/// own law): the line integral's lens and its entry both compute through it.
fn pushed<'b, T: crate::units::Unit, D, E, const K: usize>(
    b: &'b Build<T>,
    f: crate::algebra::Vector<'b, D, K>,
    tangent: crate::algebra::Vector<'b, E, K>,
) -> crate::algebra::N<'b, <D as crate::units::Times<E>>::Out>
where
    D: crate::units::Dimension + crate::units::Times<E>,
{
    crate::math::linear::dot(b, f, tangent)
}

/// The field F = (−y + g·x, x) and the arc r(θ) = (R cos θ, R sin θ) (the vector's own law), θ
/// the coordinate 0; its slope r′ by partial derivatives (their own law); the work to Θ and to
/// any θ′ (coordinate 1), each a definite integral (the integral's own law) of F·r′.
pub fn line_form() -> Form {
    let b = Build::<Pure>::new();
    let r = b.slider(RADIUS, R);
    let end = b.slider(HOW_FAR_ROUND, Letter::new("Θ"));
    let g = b.slider(OUTWARD_PUSH, Letter::new("g"));
    let th = b.named(b.axis::<Pure>(0), THETA);
    let [px, py] = toward(&b, r, th).xs;
    b.hush(b.named(px, X_THETA));
    b.hush(b.named(py, Y_THETA));
    let dx = b.named(partial_of(&b, px, th), DX_OVER_D_THETA);
    let dy = b.named(partial_of(&b, py, th), DY_OVER_D_THETA);
    b.join(dy, dx);
    let push = b.named(g * px, G_X);
    b.mark(push, "the push out", 0., None);
    let p = b.named(-py + push, P);
    b.hush(p);
    let field = Vector::new(&b, [p, px]);
    let dot = b.named(
        pushed(&b, field, Vector::new(&b, [dx, dy])),
        F_DR_OVER_D_THETA,
    );
    let zero = b.zero::<One>();
    let work = b.named(area_under(&b, dot, th, zero, end), INT_F_DR);
    let upto = b.name::<Pure>(b.axis::<Pure>(1), "θ′");
    let so_far = b.named(area_under(&b, dot, th, zero, upto), WORK_TO_THETA_PRIME);
    b.join(so_far, work);
    b.hush(so_far);
    b.root(work);
    b.finish()
}

/// The push out alone, g·x, is the gradient (its own law) of g·x²/2: its work along the arc to Θ,
/// by the line integral's own law.
fn push_work(run: &Run) -> f64 {
    let (r, end, g) = (run.get_param(0), run.get_param(1), run.get_param(2));
    line_integral_of(
        |p: [f64; 2]| gradient_at(|q: [f64; 2]| g * q[0] * q[0] / 2., p),
        |u| [r * u.cos(), r * u.sin()],
        0.,
        end,
        200,
    )
}

/// The law by hand: F·r′ = R² − g·R² sin θ cos θ, so the work to Θ is R²Θ − g·R² sin²Θ/2.
pub fn line_law(r: f64, end: f64, g: f64) -> f64 {
    r * r * end - g * r * r * end.sin().powi(2) / 2.
}

fn line_rows(run: &Run) -> Vec<Observable> {
    let (r, end, g) = (run.get_param(0), run.get_param(1), run.get_param(2));
    vec![
        Row::new("work along the arc, ∫ F·dr", run.q(INT_F_DR))
            .against(pure(line_law(r, end, g)))
            .row(),
        Row::new("the push out's work, a gradient's", pure(push_work(run)))
            .against(pure(g * r * r * (end.cos().powi(2) - 1.) / 2.))
            .row(),
        Row::new(
            "work half way round",
            pure(field(run, "work to θ′", 0., end / 2.)),
        )
        .against(pure(line_law(r, end / 2., g)))
        .row(),
    ]
}

const PLANE: Plane = Plane::middle(2.4);

fn line_draw(run: &Run, stage: &mut Stage) {
    let (r, end, g) = (run.get_param(0), run.get_param(1), run.get_param(2));
    PLANE.frame(stage);
    PLANE.arrows(stage, 12, 2., ink::DIM, |x, y| (-y + g * x, x));
    // The arc, each piece coloured by how much the field pushes along it, F·T.
    let n = 80;
    let pts: Vec<(f64, [f32; 2])> = (0..=n)
        .map(|i| {
            let th = end * f64::from(i) / f64::from(n);
            let along = field(run, "F·dr/dθ", th, 0.) / r.max(1e-9);
            (
                along,
                PLANE.at(field(run, "x(θ)", th, 0.), field(run, "y(θ)", th, 0.)),
            )
        })
        .collect();
    let most = pts.iter().map(|p| p.0.abs()).fold(1e-9, f64::max);
    for w in pts.windows(2) {
        if let [(a, p), (_, q)] = w {
            stage.line(
                *p,
                *q,
                kit::pen::BOLD,
                ink::heat(0.5 + 0.5 * (*a / most) as f32),
                0.95,
                0.4,
            );
        }
    }
    if let (Some((_, s)), Some((_, e))) = (pts.first(), pts.last()) {
        kit::ball(stage, *s, 0.01, ink::INK, 0.4);
        kit::ball(stage, *e, 0.012, ink::GOLD, 0.5);
    }
    let tag = [PLANE.corner[0] + PLANE.side + 0.03, 0.42];
    stage.tag(
        tag,
        format!("∫ F·dr {}", short(run.get("∫ F·dr"))),
        ink::GOLD,
        Anchor::Start,
    );
}

fn line_plot(run: &Run) -> Plot {
    let (r, end, g) = (run.get_param(0), run.get_param(1), run.get_param(2));
    Plot {
        x: Axis::new("how far round θ′", 0., end).word("rad"),
        y: Axis::around("work to θ′", [0., line_law(r, end, g)].into_iter()),
        series: vec![
            Series::measured(
                "the integral",
                Trace::Line,
                crate::curve(0., end, 50, |t| field(run, "work to θ′", 0., t)),
                ink::GOLD,
            ),
            Series::law("R²θ − g·R² sin²θ/2", 0., end, 100, |t| {
                line_law(r, t, g)
            }),
        ],
    }
}

fn line_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (r, end) = (run.get_param(0), run.get_param(1));
    let on = |t: f64| PLANE.at(r * t.cos(), r * t.sin());
    algebra::places(
        run,
        &[
            INT_F_DR.at(on(end)),
            F_DR_OVER_D_THETA.at(on(end * 0.5)),
            X_THETA.at(on(end * 0.2)),
            Y_THETA.at(on(end * 0.35)),
            DX_OVER_D_THETA.at(on(end * 0.65)),
            DY_OVER_D_THETA.at(on(end * 0.8)),
            P.at(PLANE.at(-2., 2.)),
            G_X.at(PLANE.at(2., 0.)),
            THETA.at(PLANE.at(0., 0.)),
            WORK_TO_THETA_PRIME.at(on(end * 0.9)),
            R.at(on(0.)),
        ],
    )
}

pub static LINE_SPEC: Spec = Spec::new(line_form, line_rows, line_draw, line_plot, line_places);

pub const LINE_INTEGRAL: Lens = Lens {
    formula: Some("vector-line-integral"),
    params: LINE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("line-integral", |_| {
        Box::new(Algebra::new(&LINE_SPEC, LINE_PARAMS))
    })
};

/// The line integral's own law, as a part of another lens's form: what a field `f` adds along
/// a path, f·dr/du, the dot product of the field and the path's tangent (by the dot product's
/// own law), for the holder to feed an integral; marked there as this lens.
pub fn along_path<'b, T: crate::units::Unit, D, E, const K: usize>(
    b: &'b Build<T>,
    f: crate::algebra::Vector<'b, D, K>,
    tangent: crate::algebra::Vector<'b, E, K>,
) -> crate::algebra::N<'b, <D as crate::units::Times<E>>::Out>
where
    D: crate::units::Dimension + crate::units::Times<E>,
{
    b.part("line-integral", "the field along the path", 0., || {
        pushed(b, f, tangent)
    })
}

/// [`along_path`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let v = |x: f64, y: f64| crate::algebra::Vector::new(&b, [b.number(x), b.number(y)]);
    along_path(&b, v(1., 2.), v(0.5, 0.5));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("line-integral");

/// The line integral's own law, as a law called: ∫ F·dr along the path `path(u)`, u from `a`
/// to `b`: the integral's own law over F(r(u))·r′(u) (the dot product's own law; r′ by a small
/// step).
pub fn line_integral_of<const K: usize>(
    f: impl Fn([f64; K]) -> [f64; K],
    path: impl Fn(f64) -> [f64; K],
    a: f64,
    b: f64,
    steps: usize,
) -> f64 {
    let h = 1e-5 * (b - a).abs().max(1e-9);
    let tangent = |u: f64| -> [f64; K] {
        let (p, q) = (path(u + h), path(u - h));
        std::array::from_fn(|i| {
            (p.get(i).copied().unwrap_or(0.) - q.get(i).copied().unwrap_or(0.)) / (2. * h)
        })
    };
    LAW.gives(crate::math::calculus::area_of(
        |u| crate::math::linear::dot_of(f(path(u)), tangent(u)),
        a,
        b,
        steps,
    ))
}

/// The line integral's own law along a path given by its points, as a law called: Σ F·Δr,
/// F at each piece's middle (the dot product's own law).
pub fn work_along<const K: usize>(f: impl Fn([f64; K]) -> [f64; K], path: &[[f64; K]]) -> f64 {
    LAW.gives(
        path.windows(2)
            .filter_map(|w| match w {
                [p, q] => {
                    let mid: [f64; K] = std::array::from_fn(|i| {
                        (p.get(i).copied().unwrap_or(0.) + q.get(i).copied().unwrap_or(0.)) / 2.
                    });
                    let step: [f64; K] = std::array::from_fn(|i| {
                        q.get(i).copied().unwrap_or(0.) - p.get(i).copied().unwrap_or(0.)
                    });
                    Some(crate::math::linear::dot_of(f(mid), step))
                }
                _ => None,
            })
            .sum(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_work_is_the_push_along_the_path_added_up() {
        let mut m = Algebra::new(&LINE_SPEC, LINE_PARAMS);
        for &(r, end, g) in &[(1.5, 2.2, 0.6), (0.5, TAU, -1.), (2., 0.5, 0.)] {
            m.set(&[r, end, g]);
            m.step(crate::dt!(0.05));
            // Many straight steps along the arc, each F at its middle dotted with the step.
            let n = 20_000;
            let mut sum = 0.;
            for i in 0..n {
                let (t0, t1) = (
                    end * f64::from(i) / f64::from(n),
                    end * f64::from(i + 1) / f64::from(n),
                );
                let (x0, y0, x1, y1) = (r * t0.cos(), r * t0.sin(), r * t1.cos(), r * t1.sin());
                let (xm, ym) = ((x0 + x1) / 2., (y0 + y1) / 2.);
                sum += (-ym + g * xm) * (x1 - x0) + xm * (y1 - y0);
            }
            assert!((sum - line_law(r, end, g)).abs() < 1e-6);
            assert!(
                (m.run.get("∫ F·dr") - line_law(r, end, g)).abs() < 1e-9,
                "{r} {end} {g}"
            );
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_work() {
        super::super::plane::every_part_moves_a_row(&LINE_INTEGRAL, &LINE_SPEC, LINE_PARAMS);
    }
}
