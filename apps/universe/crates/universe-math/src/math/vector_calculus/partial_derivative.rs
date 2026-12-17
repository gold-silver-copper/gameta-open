//! Partial derivatives: a surface f(x, y) cut along x and along y through a point; each cut's
//! slope there is a partial derivative, the other coordinate held still.

use super::plane::{Plane, field};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::calculus::slope_of_composite;
use crate::math::linear::components;
use crate::math::pure;
use crate::math::trigonometry::{cosine, sin, sine};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
    kit, short,
};
use std::f64::consts::PI;

const WAVES_ACROSS_X: Slider<Pure> =
    Slider::new(0, Range::new("waves across x", 0.5, 2., 1.).sym("a"));
const WAVES_ACROSS_Y: Slider<Pure> =
    Slider::new(1, Range::new("waves across y", 0.5, 2., 0.7).sym("b"));
const THE_POINT_S_X: Slider<Pure> =
    Slider::new(2, Range::new("the point's x", -2.5, 2.5, 0.8).sym("x₁"));
const THE_POINT_S_Y: Slider<Pure> =
    Slider::new(3, Range::new("the point's y", -2.5, 2.5, 0.6).sym("y₁"));

pub const PARTIAL_PARAMS: &[Param] = &[
    WAVES_ACROSS_X.param,
    WAVES_ACROSS_Y.param,
    THE_POINT_S_X.param,
    THE_POINT_S_Y.param,
];

const F: Letter<Pure> = Letter::new("f");
const DF_OVER_DX: Letter<Pure> = Letter::new("∂f/∂x");
const DF_OVER_DY: Letter<Pure> = Letter::new("∂f/∂y");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");
const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");

/// The slope of `f` along the coordinate `x` (made by [`Build::axis`]), the others held still,
/// by the derivative's rules: the partial derivative's lens and its entry both compute through
/// it.
fn slope_of<'b, T: crate::units::Unit, D, X>(
    b: &'b Build<T>,
    f: crate::algebra::N<'b, D>,
    x: crate::algebra::N<'b, X>,
) -> crate::algebra::N<'b, <D as crate::units::Per<X>>::Out>
where
    D: crate::units::Per<X>,
{
    b.partial(f, x)
}

/// f(x, y) = sin(a·x)·cos(b·y) as a field of the plane (the sine's and the cosine's own laws),
/// and its partial derivatives in x and in y, built by the derivative's rules.
pub fn partial_form() -> Form {
    let bb = Build::<Pure>::new();
    let a = bb.slider(WAVES_ACROSS_X, A);
    let b = bb.slider(WAVES_ACROSS_Y, B);
    let _ = (
        bb.slider(THE_POINT_S_X, Letter::new("x₁")),
        bb.slider(THE_POINT_S_Y, Letter::new("y₁")),
    );
    let x = bb.named(bb.axis::<Pure>(0), X);
    let y = bb.named(bb.axis::<Pure>(1), Y);
    let s = sine(&bb, a * x);
    let c = cosine(&bb, b * y);
    let surface = bb.named(s * c, F);
    let fx = bb.named(slope_of(&bb, surface, x), DF_OVER_DX);
    bb.mark(fx, "the slope along x", 0., None);
    let fy = bb.named(slope_of(&bb, surface, y), DF_OVER_DY);
    bb.term(fy, "the slope along y");
    bb.root(surface);
    bb.finish()
}

/// The law, by hand: ∂f/∂x = a cos(ax) cos(by), ∂f/∂y = −b sin(ax) sin(by).
pub fn slopes(a: f64, b: f64, x: f64, y: f64) -> (f64, f64) {
    (
        a * (a * x).cos() * (b * y).cos(),
        -b * (a * x).sin() * (b * y).sin(),
    )
}

fn partial_after(run: &mut Run) {
    run.here = [run.get_param(2), run.get_param(3), 0.];
}

fn partial_rows(run: &Run) -> Vec<Observable> {
    let (a, b, x, y) = (
        run.get_param(0),
        run.get_param(1),
        run.get_param(2),
        run.get_param(3),
    );
    let (lx, ly) = slopes(a, b, x, y);
    // A small step either way along the arrow of length h across (the vector's own law).
    let h = 1e-4;
    let [sx, sy] = components(h, 0.);
    let step = (field(run, "f", x + sx, y + sy) - field(run, "f", x - sx, y - sy)) / (2. * h);
    // ∂f/∂x as cos(b·y) times the slope of sin(a·x), a sine of a line: the chain rule's own law.
    let chained = (b * y).cos() * slope_of_composite(sin, |u| a * u, x);
    vec![
        Row::new("∂f/∂x at the point", pure(field(run, "∂f/∂x", x, y)))
            .against(pure(lx))
            .row(),
        Row::new("∂f/∂y at the point", pure(field(run, "∂f/∂y", x, y)))
            .against(pure(ly))
            .row(),
        Row::new("a small step's slope along x", pure(step))
            .against(pure(lx))
            .row(),
        Row::new("∂f/∂x by the chain rule", pure(chained))
            .against(pure(lx))
            .row(),
    ]
}

const PLANE: Plane = Plane {
    corner: [0.12, 0.14],
    side: 0.74,
    span: PI,
};
/// The two cuts' graphs at the right: their left edge, width, and middle heights.
const CUTS: (f32, f32, [f32; 2], f32) = (0.98, 0.5, [0.32, 0.7], 0.13);

fn on_cut(k: usize, t: f64, v: f64) -> [f32; 2] {
    let (x0, w, mids, tall) = CUTS;
    let mid = mids.get(k).copied().unwrap_or(0.5);
    [
        x0 + w * ((t + PI) / (2. * PI)) as f32,
        mid - tall * v.clamp(-1.4, 1.4) as f32,
    ]
}

fn partial_draw(run: &Run, stage: &mut Stage) {
    let (x1, y1) = (run.get_param(2), run.get_param(3));
    PLANE.heat(stage, 28, 1., |x, y| field(run, "f", x, y));
    PLANE.frame(stage);
    stage.line(
        PLANE.at(-PI, y1),
        PLANE.at(PI, y1),
        kit::pen::FINE,
        ink::GOLD,
        0.9,
        0.2,
    );
    stage.line(
        PLANE.at(x1, -PI),
        PLANE.at(x1, PI),
        kit::pen::FINE,
        ink::GREEN,
        0.9,
        0.2,
    );
    kit::ball(stage, PLANE.at(x1, y1), 0.011, ink::INK, 0.5);
    // The cut along x (y held at y₁) and along y (x held at x₁), each with its tangent.
    let (fx, fy) = (field(run, "∂f/∂x", x1, y1), field(run, "∂f/∂y", x1, y1));
    let f0 = field(run, "f", x1, y1);
    for (k, c, held, slope, t0) in [(0, ink::GOLD, y1, fx, x1), (1, ink::GREEN, x1, fy, y1)] {
        let (x0, w, mids, _) = CUTS;
        let mid = mids.get(k).copied().unwrap_or(0.5);
        stage.line([x0, mid], [x0 + w, mid], kit::pen::HAIR, ink::DIM, 0.8, 0.);
        let pts: Vec<[f32; 2]> = (0..=100)
            .map(|i| {
                let t = -PI + 2. * PI * f64::from(i) / 100.;
                let v = if k == 0 {
                    field(run, "f", t, held)
                } else {
                    field(run, "f", held, t)
                };
                on_cut(k, t, v)
            })
            .collect();
        kit::glow_path(stage, &pts, 0.0025, c, 1.);
        let d = 0.8;
        stage.line(
            on_cut(k, t0 - d, f0 - slope * d),
            on_cut(k, t0 + d, f0 + slope * d),
            kit::pen::LINE,
            ink::INK,
            0.9,
            0.3,
        );
        stage.disc(on_cut(k, t0, f0), 0.008, ink::INK, 1., 0.4);
        stage.tag(
            [x0 + w, mid - 0.16],
            format!(
                "{} {}",
                if k == 0 { "∂f/∂x" } else { "∂f/∂y" },
                short(slope)
            ),
            c,
            Anchor::End,
        );
    }
}

fn partial_plot(run: &Run) -> Plot {
    let (a, b, y1) = (run.get_param(0), run.get_param(1), run.get_param(3));
    Plot {
        x: Axis::new("x, y held at y₁", -PI, PI),
        y: Axis::new("∂f/∂x", -2.1, 2.1),
        series: vec![
            Series::measured(
                "the form's derivative",
                Trace::Line,
                crate::curve(-PI, PI, 120, |x| field(run, "∂f/∂x", x, y1)),
                ink::GOLD,
            ),
            Series::law("a cos(ax) cos(by)", -PI, PI, 120, |x| slopes(a, b, x, y1).0),
        ],
    }
}

fn partial_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x1, y1) = (run.get_param(2), run.get_param(3));
    let f0 = field(run, "f", x1, y1);
    algebra::places(
        run,
        &[
            F.at(PLANE.at(x1, y1)),
            DF_OVER_DX.at(on_cut(0, x1, f0)),
            DF_OVER_DY.at(on_cut(1, y1, f0)),
            X.at(PLANE.at(x1, -PI)),
            Y.at(PLANE.at(-PI, y1)),
            A.at(PLANE.at(PI * 0.8, y1)),
            B.at(PLANE.at(x1, PI * 0.8)),
        ],
    )
}

pub static PARTIAL_SPEC: Spec = Spec {
    after: Some(partial_after),
    ..Spec::new(
        partial_form,
        partial_rows,
        partial_draw,
        partial_plot,
        partial_places,
    )
};

pub const PARTIAL_DERIVATIVE: Lens = Lens {
    params: PARTIAL_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("partial-derivative", |_| {
        Box::new(Algebra::new(&PARTIAL_SPEC, PARTIAL_PARAMS))
    })
};

/// The partial derivative's own law, as a part of another lens's form: ∂`f`/∂`x`, `x` a
/// coordinate made by [`Build::axis`], by the derivative's rules, marked there as this lens.
pub fn partial_of<'b, T: crate::units::Unit, D, X>(
    b: &'b Build<T>,
    f: crate::algebra::N<'b, D>,
    x: crate::algebra::N<'b, X>,
) -> crate::algebra::N<'b, <D as crate::units::Per<X>>::Out>
where
    D: crate::units::Per<X>,
{
    b.part("partial-derivative", "the slope along one axis", 0., || {
        slope_of(b, f, x)
    })
}

static LAW: crate::law::Law = crate::law::Law::new("partial-derivative");

/// The partial derivative's own law, as a law called: the slope of `f` at `at` along the
/// axis `axis` (0, 1 or 2), the limit of its rise over a step along it (the limit's own law).
pub fn slope_along(f: impl Fn([f64; 3]) -> f64, at: [f64; 3], axis: usize) -> f64 {
    let moved = |h: f64| {
        let mut p = at;
        if let Some(c) = p.get_mut(axis) {
            *c += h;
        }
        p
    };
    let f0 = f(at);
    LAW.gives(crate::math::calculus::limit_of(
        |h| (f(moved(h)) - f0) / h,
        0.,
        0.1,
        30,
    ))
}

/// [`partial_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let x = b.axis::<Pure>(0);
    partial_of(&b, b.square(x), x);
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_partials_are_the_slopes_of_the_cuts() {
        let mut m = Algebra::new(&PARTIAL_SPEC, PARTIAL_PARAMS);
        for &(a, b) in &[(1., 0.7), (2., 0.5), (0.5, 2.)] {
            m.set(&[a, b, 0.8, 0.6]);
            m.step(crate::dt!(0.05));
            for i in 0..12 {
                let (x, y) = (-2.5 + 0.43 * f64::from(i), 2.4 - 0.37 * f64::from(i));
                // The cut's slope by a small step either side, apart from the derivative's rules.
                let h = 1e-5;
                let f = |x: f64, y: f64| (a * x).sin() * (b * y).cos();
                let sx = (f(x + h, y) - f(x - h, y)) / (2. * h);
                let sy = (f(x, y + h) - f(x, y - h)) / (2. * h);
                assert!((field(&m.run, "∂f/∂x", x, y) - sx).abs() < 1e-6);
                assert!((field(&m.run, "∂f/∂y", x, y) - sy).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_slopes() {
        super::super::plane::every_part_moves_a_row(
            &PARTIAL_DERIVATIVE,
            &PARTIAL_SPEC,
            PARTIAL_PARAMS,
        );
    }
}
