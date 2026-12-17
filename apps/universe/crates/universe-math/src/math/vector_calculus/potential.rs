//! Conservative fields and potentials: a field that is the gradient of a potential φ does work
//! φ(B) − φ(A) along any path from A to B, and has no curl. A turning part m·(−y, x) adds curl
//! 2m, and the work then depends on the path: by 2m times the area between two paths.

use super::plane::{Plane, field, joined_as_one};
use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::math::calculus::area_under;
use crate::math::pure;
use crate::math::trigonometry::{cosine, sine};
use crate::math::vector_calculus::{along_path, curl_in, gradient_at, partial_of};
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink, kit,
};
use std::f64::consts::PI;

const TURNING_PART: Slider<Pure> =
    Slider::new(0, Range::new("turning part", -0.5, 0.5, 0.3).sym("m"));
const BOW_OF_THE_SECOND_PATH: Slider<Pure> = Slider::new(
    1,
    Range::new("bow of the second path", -1., 1., 0.6).sym("b"),
);

pub const POT_PARAMS: &[Param] = &[TURNING_PART.param, BOW_OF_THE_SECOND_PATH.param];

const WORK_ALONG_THE_STRAIGHT_PATH: Letter<Pure> = Letter::new("work along the straight path");
const WORK_ALONG_THE_BOWED_PATH: Letter<Pure> = Letter::new("work along the bowed path");
const X_T: Letter<Pure> = Letter::new("X(t)");
const Y_T: Letter<Pure> = Letter::new("Y(t)");
const DIFFERENCE_OF_THE_WORKS: Letter<Pure> = Letter::new("difference of the works");
const D_PHI_OVER_DX_ON_THE_PATH: Letter<Pure> = Letter::new("∂φ/∂x on the path");
const CURL_F: Letter<Pure> = Letter::new("curl F");
const F_X: Letter<Pure> = Letter::new("F_x");
const F_Y: Letter<Pure> = Letter::new("F_y");
const PI_NODE: Letter<Pure> = Letter::new("π");
const PHI: Letter<Pure> = Letter::new("φ");
/// The paths' ends.
pub const FROM: [f64; 2] = [-1.5, -1.];
pub const TO: [f64; 2] = [1.2, 1.3];

/// φ = sin x·cos y + x·y/2, and its gradient by hand, at the place (`x`, `y`) (the sine's and
/// the cosine's own laws, gathered in `laws`); with the turning part m·(−y, x) beside it.
fn push<'b>(
    b: &'b Build<Pure>,
    m: N<'b, One>,
    x: N<'b, One>,
    y: N<'b, One>,
    laws: &mut [Vec<N<'b, One>>; 2],
) -> [N<'b, One>; 4] {
    let (sx, cx) = (sine(b, x), cosine(b, x));
    let (sy, cy) = (sine(b, y), cosine(b, y));
    let [sines, cosines] = laws;
    sines.extend([sx, sy]);
    cosines.extend([cx, cy]);
    let half = b.number(0.5);
    let gx = cx * cy + half * y;
    let gy = half * x - sx * sy;
    [gx, gy, gx - m * y, gy + m * x]
}

/// The field on the plane (coordinates 0 and 1) with its curl (the curl's own law); the two
/// paths from A to B, the straight one and one bowed by b, as functions of t (coordinate 0);
/// the work along each, ∫ F·r′ dt from 0 to 1 (F·r′ the line integral's own law, r′ by the
/// partial derivative's, the integral the integral's).
pub fn pot_form() -> Form {
    let bb = Build::<Pure>::new();
    let m = bb.slider(TURNING_PART, Letter::new("m"));
    let b = bb.slider(BOW_OF_THE_SECOND_PATH, Letter::new("b"));
    let x = bb.name::<Pure>(bb.axis::<Pure>(0), "x");
    let y = bb.name::<Pure>(bb.axis::<Pure>(1), "y");
    let mut laws = [Vec::new(), Vec::new()];
    let [_, _, fx, fy] = push(&bb, m, x, y, &mut laws);
    bb.hush(bb.named(fx, F_X));
    bb.hush(bb.named(fy, F_Y));
    bb.named(curl_in(&bb, [fx, fy], [x, y]), CURL_F);
    let half = bb.number(0.5);
    let (sx, cy) = (sine(&bb, x), cosine(&bb, y));
    let [sines, cosines] = &mut laws;
    sines.push(sx);
    cosines.push(cy);
    bb.named(sx * cy + half * x * y, PHI);
    // The paths, t the coordinate 0.
    let t = bb.name::<Pure>(x, "t");
    let k = |v: f64| bb.number(v);
    let len = (TO[0] - FROM[0]).hypot(TO[1] - FROM[1]);
    let (nx, ny) = (k(-(TO[1] - FROM[1]) / len), k((TO[0] - FROM[0]) / len));
    let px = bb.name::<Pure>(k(FROM[0]) + t * k(TO[0] - FROM[0]), "x(t)");
    bb.hush(px);
    let py = bb.name::<Pure>(k(FROM[1]) + t * k(TO[1] - FROM[1]), "y(t)");
    bb.hush(py);
    let pi = bb.constant_as(PI, PI_NODE);
    bb.hush(pi);
    let bulge = sine(&bb, pi * t);
    sines.push(bulge);
    let qx = bb.named(px + b * bulge * nx, X_T);
    bb.hush(qx);
    let qy = bb.named(py + b * bulge * ny, Y_T);
    bb.hush(qy);
    let (zero, one) = (bb.zero::<One>(), k(1.));
    let mut steps = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for (px, py, along, name) in [
        (px, py, "F·r′ straight", "work along the straight path"),
        (qx, qy, "F·r′ bowed", "work along the bowed path"),
    ] {
        let [gx, _, fx, fy] = push(&bb, m, px, py, &mut laws);
        let (vx, vy) = (partial_of(&bb, px, t), partial_of(&bb, py, t));
        let dot = along_path(&bb, Vector::new(&bb, [fx, fy]), Vector::new(&bb, [vx, vy]));
        bb.hush(bb.name::<Pure>(dot, along));
        let w = bb.name::<Pure>(area_under(&bb, dot, t, zero, one), name);
        let [slopes, dots, works, gxs] = &mut steps;
        slopes.extend([vx, vy]);
        dots.push(dot);
        works.push(w);
        gxs.push(gx);
    }
    let [_, _, works, _] = &steps;
    let (Some(&straight), Some(&bowed)) = (works.first(), works.get(1)) else {
        return bb.finish();
    };
    let [slopes, dots, works, gxs] = &steps;
    if let Some(gx) = gxs.first() {
        bb.named(*gx, D_PHI_OVER_DX_ON_THE_PATH);
    }
    for parts in [slopes, dots, works] {
        joined_as_one(&bb, parts);
    }
    let [sines, cosines] = &laws;
    joined_as_one(&bb, sines);
    joined_as_one(&bb, cosines);
    bb.hush(bb.named(bowed - straight, DIFFERENCE_OF_THE_WORKS));
    bb.root(straight);
    bb.finish()
}

/// φ's climb along x at (0.3, 0.2), read off the form's φ by the gradient's own law.
fn climb(run: &Run) -> f64 {
    gradient_at(|p: [f64; 2]| field(run, "φ", p[0], p[1]), [0.3, 0.2])[0]
}

/// φ = sin x cos y + x y/2.
pub fn phi(x: f64, y: f64) -> f64 {
    x.sin() * y.cos() + x * y / 2.
}

/// The law by hand: the straight path's work is φ(B) − φ(A) + m(x_A y_B − y_A x_B); the bowed
/// path's less 2m times the area between them, 2b|B − A|/π (bowed to the left of A→B).
pub fn pot_law(m: f64, b: f64) -> (f64, f64) {
    let straight =
        phi(TO[0], TO[1]) - phi(FROM[0], FROM[1]) + m * (FROM[0] * TO[1] - FROM[1] * TO[0]);
    let len = (TO[0] - FROM[0]).hypot(TO[1] - FROM[1]);
    (straight, straight - 2. * m * 2. * b * len / PI)
}

fn pot_rows(run: &Run) -> Vec<Observable> {
    let (m, b) = (run.get_param(0), run.get_param(1));
    let (s, w) = pot_law(m, b);
    vec![
        Row::new(
            "work along the straight path",
            run.q(WORK_ALONG_THE_STRAIGHT_PATH),
        )
        .against(pure(s))
        .row(),
        Row::new(
            "work along the bowed path",
            run.q(WORK_ALONG_THE_BOWED_PATH),
        )
        .against(pure(w))
        .row(),
        Row::new("curl F", pure(field(run, "curl F", 0.3, 0.2)))
            .against(pure(2. * m))
            .row(),
        // F there: φ's slopes by hand and the turning part m·(−y, x).
        Row::new(
            "F across at (0.3, 0.2)",
            pure(field(run, F_X.name, 0.3, 0.2)),
        )
        .against(pure(0.3f64.cos() * 0.2f64.cos() + 0.2 / 2. - m * 0.2))
        .row(),
        Row::new("F up at (0.3, 0.2)", pure(field(run, F_Y.name, 0.3, 0.2)))
            .against(pure(0.3 / 2. - 0.3f64.sin() * 0.2f64.sin() + m * 0.3))
            .row(),
        Row::new("φ's climb along x, by the gradient's law", pure(climb(run)))
            .against(pure(0.3f64.cos() * 0.2f64.cos() + 0.2 / 2.))
            .row(),
    ]
}

const PLANE: Plane = Plane::middle(2.2);

fn pot_draw(run: &Run, stage: &mut Stage) {
    // The potential as a map (its turning part has none), the field's arrows over it.
    PLANE.heat(stage, 28, 2.5, |x, y| field(run, "φ", x, y));
    PLANE.frame(stage);
    PLANE.arrows(stage, 11, 1.2, ink::MUTED, |x, y| {
        (field(run, "F_x", x, y), field(run, "F_y", x, y))
    });
    let straight: Vec<[f32; 2]> = (0..=40)
        .map(|i| {
            let t = f64::from(i) / 40.;
            PLANE.at(
                FROM[0] + t * (TO[0] - FROM[0]),
                FROM[1] + t * (TO[1] - FROM[1]),
            )
        })
        .collect();
    stage.path(&straight, kit::pen::BOLD, ink::GOLD, 0.95, 0.4);
    let bowed: Vec<[f32; 2]> = (0..=60)
        .map(|i| {
            let t = f64::from(i) / 60.;
            PLANE.at(field(run, "X(t)", t, 0.), field(run, "Y(t)", t, 0.))
        })
        .collect();
    stage.path(&bowed, kit::pen::BOLD, ink::GREEN, 0.95, 0.4);
    kit::ball(stage, PLANE.at(FROM[0], FROM[1]), 0.012, ink::INK, 0.4);
    kit::ball(stage, PLANE.at(TO[0], TO[1]), 0.012, ink::INK, 0.4);
    stage.tag(
        PLANE.at(FROM[0] - 0.15, FROM[1] - 0.2),
        "A",
        ink::INK,
        Anchor::End,
    );
    stage.tag(
        PLANE.at(TO[0] + 0.15, TO[1] + 0.1),
        "B",
        ink::INK,
        Anchor::Start,
    );
}

fn pot_plot(run: &Run) -> Plot {
    let m = run.get_param(0);
    Plot {
        x: Axis::new("bow of the second path", -1., 1.),
        y: Axis::around(
            "work along the bowed path",
            [pot_law(m, -1.).1, pot_law(m, 1.).1, pot_law(0., 0.).0].into_iter(),
        ),
        series: vec![
            Series::measured(
                "the integral",
                Trace::Dots,
                vec![[run.get_param(1), run.get("work along the bowed path")]],
                ink::GREEN,
            ),
            Series::law("φ(B) − φ(A) + the turning's share", -1., 1., 40, |b| {
                pot_law(m, b).1
            }),
        ],
    }
}

fn pot_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let mid = |t: f64| {
        PLANE.at(
            FROM[0] + t * (TO[0] - FROM[0]),
            FROM[1] + t * (TO[1] - FROM[1]),
        )
    };
    algebra::places(
        run,
        &[
            WORK_ALONG_THE_STRAIGHT_PATH.at(mid(0.5)),
            WORK_ALONG_THE_BOWED_PATH
                .at(PLANE.at(field(run, "X(t)", 0.5, 0.), field(run, "Y(t)", 0.5, 0.))),
            X_T.at(PLANE.at(field(run, "X(t)", 0.25, 0.), field(run, "Y(t)", 0.25, 0.))),
            Y_T.at(PLANE.at(field(run, "X(t)", 0.75, 0.), field(run, "Y(t)", 0.75, 0.))),
            DIFFERENCE_OF_THE_WORKS.at(mid(0.8)),
            D_PHI_OVER_DX_ON_THE_PATH.at(mid(0.35)),
            CURL_F.at(PLANE.at(0.3, 0.2)),
            F_X.at(PLANE.at(-1.8, 1.6)),
            F_Y.at(PLANE.at(1.6, -1.8)),
            PI_NODE.at(mid(0.2)),
            PHI.at(PLANE.at(-1.5, 1.5)),
        ],
    )
}

pub static POT_SPEC: Spec = Spec::new(pot_form, pot_rows, pot_draw, pot_plot, pot_places);

pub const POTENTIAL: Lens = Lens {
    formula: Some("line-integral-fundamental"),
    params: POT_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("potential", |_| {
        Box::new(Algebra::new(&POT_SPEC, POT_PARAMS))
    })
};

static LAW: crate::law::Law = crate::law::Law::new("potential");

/// The potential's own law, as a law called: the potential of the field `field` at `at`,
/// taking it 0 at `reference`: −∫ F·dr along the straight path from the reference (the line
/// integral's own law).
pub fn potential_at<const K: usize>(
    field: impl Fn([f64; K]) -> [f64; K],
    reference: [f64; K],
    at: [f64; K],
    steps: usize,
) -> f64 {
    let path = |u: f64| -> [f64; K] {
        std::array::from_fn(|i| {
            let (r, a) = (
                reference.get(i).copied().unwrap_or(0.),
                at.get(i).copied().unwrap_or(0.),
            );
            r + u * (a - r)
        })
    };
    LAW.gives(-crate::math::vector_calculus::line_integral_of(
        field, path, 0., 1., steps,
    ))
}

/// The potential's own law the other way, as a law called: the force of the potential `u` at
/// `at`, −∇U (the gradient's own law).
pub fn force_from<const K: usize>(u: impl Fn([f64; K]) -> f64, at: [f64; K]) -> [f64; K] {
    LAW.gives(crate::math::vector_calculus::gradient_at(u, at).map(|g| -g))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn a_gradient_s_work_is_the_potential_s_rise_and_a_turning_part_makes_paths_differ() {
        let mut m = Algebra::new(&POT_SPEC, POT_PARAMS);
        for &(turn, bow) in &[(0.3, 0.6), (0., 1.), (-0.5, -1.)] {
            m.set(&[turn, bow]);
            m.step(crate::dt!(0.05));
            // Each path by many straight steps, F at each step's middle, apart from the integrals.
            let f = |x: f64, y: f64| {
                (
                    x.cos() * y.cos() + y / 2. - turn * y,
                    -x.sin() * y.sin() + x / 2. + turn * x,
                )
            };
            let len = (TO[0] - FROM[0]).hypot(TO[1] - FROM[1]);
            let n = [-(TO[1] - FROM[1]) / len, (TO[0] - FROM[0]) / len];
            let path = |t: f64, bend: f64| {
                let o = bend * (PI * t).sin();
                (
                    FROM[0] + t * (TO[0] - FROM[0]) + o * n[0],
                    FROM[1] + t * (TO[1] - FROM[1]) + o * n[1],
                )
            };
            let walk = |bend: f64| {
                let k = 20_000;
                (0..k)
                    .map(|i| {
                        let (a, b) = (
                            path(f64::from(i) / f64::from(k), bend),
                            path(f64::from(i + 1) / f64::from(k), bend),
                        );
                        let (fx, fy) = f((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
                        fx * (b.0 - a.0) + fy * (b.1 - a.1)
                    })
                    .sum::<f64>()
            };
            let (s, w) = pot_law(turn, bow);
            assert!((walk(0.) - s).abs() < 1e-6, "straight {turn}");
            assert!((walk(bow) - w).abs() < 1e-5, "bowed {turn} {bow}");
            assert!((m.run.get("work along the straight path") - s).abs() < 1e-9);
            assert!((m.run.get("work along the bowed path") - w).abs() < 1e-9);
            assert!((field(&m.run, "curl F", 0.3, 0.2) - 2. * turn).abs() < 1e-9);
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_works() {
        super::super::plane::every_part_moves_a_row(&POTENTIAL, &POT_SPEC, POT_PARAMS);
    }
}
