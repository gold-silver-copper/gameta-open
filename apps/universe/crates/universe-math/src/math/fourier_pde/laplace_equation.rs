//! Laplace's equation on a square plate: its top edge held at a sum of sines, its other edges at
//! 0, each piece warmed by how far it is from its four neighbours' mean until nothing changes.
//! What it settles to has Δu = 0: each piece the mean of its neighbours, and each of the edge's
//! sines carried down as a sine across times a sinh up.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::fourier_pde::edge_sine;
use crate::math::pure;
use crate::math::trigonometry::sine;
use crate::math::vector_calculus::laplacian_on;
use crate::units::Pure;
use crate::{
    Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink, kit,
};
use std::f64::consts::PI;

/// The plate's pieces across and up (between the held edges); its side is 1.
pub const LAPLACE_PIECES: usize = 19;
const DX: f64 = 1. / (LAPLACE_PIECES as f64 + 1.);
/// How fast heat spreads over the plate, sides²/s.
const SPREAD: f64 = 0.12;

const HEIGHT_OF_THE_TOP_EDGE: Slider<Pure> = Slider::new(
    0,
    Range::new("height of the top edge", -1., 1., 1.).sym("V"),
);
const SHARE_OF_THE_THIRD_SINE: Slider<Pure> = Slider::new(
    1,
    Range::new("share of the third sine", -1., 1., 0.5).sym("b"),
);
const READING_POINT_ACROSS: Slider<Pure> = Slider::new(
    2,
    Range::new("reading point across", 0.05, 0.95, 0.5).sym("x₁"),
);
const READING_POINT_UP: Slider<Pure> = Slider::new(
    3,
    Range::new("reading point up", 0.05, 0.95, 0.85).sym("y₁"),
);

pub const PLATE_PARAMS: &[Param] = &[
    HEIGHT_OF_THE_TOP_EDGE.param,
    SHARE_OF_THE_THIRD_SINE.param,
    READING_POINT_ACROSS.param,
    READING_POINT_UP.param,
];

/// The pull of `v` toward its `neighbours`' mean, Σ neighbours − k·v: Laplace's equation's lens
/// and its entry both compute through it.
fn toward_mean<'b, T: crate::units::Unit, D: crate::units::Dimension>(
    b: &'b Build<T>,
    v: crate::algebra::N<'b, D>,
    neighbours: &[crate::algebra::N<'b, D>],
) -> crate::algebra::N<'b, D> {
    let k = b.number(neighbours.len() as f64);
    b.sum(neighbours) - b.scaled(v, &[k])
}

/// One piece of the plate and its coupling, run as a grid: u = ∫ D·(Δu + edge/Δx²) dt with
/// Δu = (u(i ± 1, j) + u(i, j ± 1) − 4u)/Δx² (0 past the edges; the Laplacian's own law) and,
/// in the top row, the edge's own height g = V·(sin πx + b·sin 3πx) (the sine's own law) as the
/// missing neighbour above; δ²u, the pull toward the neighbours' mean, shown beside it.
pub fn plate_form() -> Form {
    let bb = Build::<Pure>::new();
    let v = bb.slider(HEIGHT_OF_THE_TOP_EDGE, Letter::new("V"));
    let b = bb.slider(SHARE_OF_THE_THIRD_SINE, Letter::new("b"));
    bb.grid(LAPLACE_PIECES, LAPLACE_PIECES);
    let i = bb.place(0);
    let j = bb.place(1);
    let dx = bb.constant::<Pure>(DX, "Δx");
    let x = bb.name::<Pure>(i * dx, "x");
    bb.hush(x);
    let pi = bb.constant::<Pure>(PI, "π");
    let first = sine(&bb, pi * x);
    let third = sine(&bb, bb.number(3.) * pi * x);
    bb.join(third, first);
    bb.hush(third);
    let g = bb.name::<Pure>(v * (first + b * third), "g");
    let top = bb.number(LAPLACE_PIECES as f64 - 0.5);
    let edge = bb.name::<Pure>(bb.less(top, j) * g, "edge above");
    bb.hush(edge);
    let u = bb.name::<Pure>(bb.integral::<Pure>(None), "u");
    let near = [
        (1, 0, "u(i + 1, j)"),
        (-1, 0, "u(i − 1, j)"),
        (0, 1, "u(i, j + 1)"),
        (0, -1, "u(i, j − 1)"),
    ]
    .map(|(a, c, name)| bb.beside(u, a, c, name));
    for n in near {
        bb.hush(n);
    }
    bb.name::<Pure>(toward_mean(&bb, u, &near), "δ²u");
    let d = bb.constant::<Pure>(SPREAD, "D");
    let lap = laplacian_on(&bb, u, &near, dx);
    let rate = bb.name::<Pure>(d * (lap + edge / (dx * dx)), "du/dt");
    bb.feed(u, rate);
    bb.root(u);
    bb.finish()
}

/// The plate's settled height at piece (i, j): each sine of the edge, sin pπx, carried down as
/// sinh(μj)/sinh(μ(N + 1)) with cosh μ = 2 − cos pπΔx (the lattice's own separated solution).
pub fn plate_law(v: f64, b: f64, i: usize, j: usize) -> f64 {
    let x = i as f64 * DX;
    let up = |p: f64| {
        let mu = (2. - (p * PI * DX).cos()).acosh();
        (mu * j as f64).sinh() / (mu * (LAPLACE_PIECES as f64 + 1.)).sinh()
    };
    v * ((PI * x).sin() * up(1.) + b * (3. * PI * x).sin() * up(3.))
}

/// The smooth plate's: V·(sin πx·sinh πy/sinh π + b·sin 3πx·sinh 3πy/sinh 3π).
pub fn smooth_law(v: f64, b: f64, x: f64, y: f64) -> f64 {
    let s = |p: f64| (p * PI * x).sin() * (p * PI * y).sinh() / (p * PI).sinh();
    v * (s(1.) + b * s(3.))
}

/// The piece (column, row), each from 1, nearest the place (x, y).
fn piece_at(x: f64, y: f64) -> (usize, usize) {
    let k = |t: f64| ((t / DX).round() as usize).clamp(1, LAPLACE_PIECES);
    (k(x), k(y))
}

fn site(i: usize, j: usize) -> usize {
    (j - 1) * LAPLACE_PIECES + (i - 1)
}

/// Every piece's height, by site.
fn heights(run: &Run) -> Vec<f64> {
    run.along(run.form.root)
}

/// The largest gap between a piece and its four neighbours' mean (the edges counted).
fn largest_gap(run: &Run, u: &[f64]) -> f64 {
    let (v, b) = (run.get_param(0), run.get_param(1));
    let at = |i: usize, j: usize| -> f64 {
        if i == 0 || i > LAPLACE_PIECES || j == 0 {
            0.
        } else if j > LAPLACE_PIECES {
            let x = i as f64 * DX;
            v * ((PI * x).sin() + b * (3. * PI * x).sin())
        } else {
            u.get(site(i, j)).copied().unwrap_or(0.)
        }
    };
    let mut gap: f64 = 0.;
    for i in 1..=LAPLACE_PIECES {
        for j in 1..=LAPLACE_PIECES {
            let mean = (at(i + 1, j) + at(i - 1, j) + at(i, j + 1) + at(i, j - 1)) / 4.;
            gap = gap.max((at(i, j) - mean).abs());
        }
    }
    gap
}

/// The step short enough for the explicit sum (a fifth of its limit); the reading piece watched.
fn plate_after(run: &mut Run) {
    run.steps.h = crate::Step::new(0.2 * DX * DX / SPREAD).unwrap_or(run.steps.h);
    run.steps.what = ("temperature", crate::units::Measure::PURE);
    let (i, j) = piece_at(run.get_param(2), run.get_param(3));
    run.watch(site(i, j));
}

/// The smooth plate at (x, y), each sine of the edge carried down by separation's own law.
fn by_separation(v: f64, b: f64, x: f64, y: f64) -> f64 {
    v * (edge_sine(1., x, y) + b * edge_sine(3., x, y))
}

/// The time the slowest plate of the sliders' range takes to settle, s.
const SETTLED_BY: f64 = 8.;

fn plate_rows(run: &Run) -> Vec<Observable> {
    let (v, b) = (run.get_param(0), run.get_param(1));
    let (i, j) = piece_at(run.get_param(2), run.get_param(3));
    let u = heights(run);
    let here = u.get(site(i, j)).copied().unwrap_or(0.);
    // The plate has settled once what is left of its slowest shape is under a thousandth of
    // the edge's height, or once it has had the time the slowest plate of the range takes
    // (`SETTLED_BY`; with a part taken away it may never settle, and is judged from then on):
    // until then it still warms toward the law. In the slowest shape a piece's gap from its
    // neighbours' mean is 2·sin²(π/2(N + 1)) of what is left, so what is left is the largest
    // gap over that.
    let edge = v.abs() * (1. + b.abs());
    let slowest = 2. * (PI / (2. * (LAPLACE_PIECES as f64 + 1.))).sin().powi(2);
    let settling = run.t() < SETTLED_BY && largest_gap(run, &u) / slowest > 1e-3 * edge.max(1e-9);
    vec![
        Row::new("u at the reading point", pure(here))
            .against(pure(plate_law(v, b, i, j)))
            .row()
            .waiting_if(settling),
        Row::new(
            "smooth plate there, by separated sines",
            pure(by_separation(v, b, i as f64 * DX, j as f64 * DX)),
        )
        .against(pure(plate_law(v, b, i, j)))
        .row(),
        // The top edge's height above the reading point, its two sines by hand.
        Row::new(
            "the top edge above the reading point",
            pure(
                run.form
                    .named("g")
                    .and_then(|g| run.along(g).get(site(i, j)).copied())
                    .unwrap_or(0.),
            ),
        )
        .against(pure({
            let x = i as f64 * DX;
            v * ((PI * x).sin() + b * (3. * PI * x).sin())
        }))
        .row(),
        Row::new(
            "largest gap from the neighbours' mean",
            pure(largest_gap(run, &u)),
        )
        .row(),
        Row::new("time", pure(run.t())).row(),
    ]
}

/// The plate on the stage: its top-left corner and side.
const CORNER: [f32; 2] = [0.36, 0.08];
const SIDE: f32 = 0.74;

fn on_plate(x: f64, y: f64) -> [f32; 2] {
    [
        CORNER[0] + SIDE * x as f32,
        CORNER[1] + SIDE * (1. - y as f32),
    ]
}

fn plate_draw(run: &Run, stage: &mut Stage) {
    let (v, b) = (run.get_param(0), run.get_param(1));
    let top = (v.abs() * (1. + b.abs())).max(0.05);
    let u = heights(run);
    let half = DX / 2.;
    // From dim at 0 to hot at the edge's height (cool below 0), by the square root of the
    // share, so the plate's middle shows its warmth.
    let colour = |h: f64| {
        let v = (h / top).clamp(-1., 1.);
        let k = v.abs().sqrt() as f32;
        ink::mix(ink::DIM, if v >= 0. { ink::HOT } else { ink::COOL }, k)
    };
    for j in 1..=LAPLACE_PIECES {
        for i in 1..=LAPLACE_PIECES {
            let h = u.get(site(i, j)).copied().unwrap_or(0.);
            let (x, y) = (i as f64 * DX, j as f64 * DX);
            stage.rect(
                on_plate(x - half, y + half),
                on_plate(x + half, y - half),
                0.,
                colour(h),
                0.9,
                0.,
            );
        }
    }
    // The held edges: the top at g, the others at 0.
    for i in 0..=LAPLACE_PIECES + 1 {
        let x = i as f64 * DX;
        let g = v * ((PI * x).sin() + b * (3. * PI * x).sin());
        stage.rect(
            on_plate(x - half, 1. + half),
            on_plate(x + half, 1. - half),
            0.,
            colour(g),
            0.95,
            0.2,
        );
        for (a, c) in [(x, 0.), (0., x), (1., x)] {
            stage.rect(
                on_plate(a - half, c + half),
                on_plate(a + half, c - half),
                0.,
                colour(0.),
                0.95,
                0.,
            );
        }
    }
    kit::outline(
        stage,
        on_plate(-half, 1. + half),
        on_plate(1. + half, -half),
        kit::pen::FINE,
        ink::WALL,
        0.9,
    );
    // The edge's height as a curve above the plate.
    let curve: Vec<[f32; 2]> = (0..=80)
        .map(|k| {
            let x = f64::from(k) / 80.;
            let g = v * ((PI * x).sin() + b * (3. * PI * x).sin());
            let p = on_plate(x, 1. + half);
            [p[0], p[1] - 0.05 * (g / top) as f32 - 0.055]
        })
        .collect();
    stage.path(&curve, kit::pen::LINE, ink::GOLD, 0.9, 0.3);
    // The reading piece and its four neighbours.
    let (i, j) = piece_at(run.get_param(2), run.get_param(3));
    let (x, y) = (i as f64 * DX, j as f64 * DX);
    for (a, c) in [(DX, 0.), (-DX, 0.), (0., DX), (0., -DX)] {
        kit::outline(
            stage,
            on_plate(x + a - half, y + c + half),
            on_plate(x + a + half, y + c - half),
            kit::pen::FINE,
            ink::INK,
            0.8,
        );
    }
    kit::outline(
        stage,
        on_plate(x - half, y + half),
        on_plate(x + half, y - half),
        kit::pen::LINE,
        ink::GOLD,
        1.,
    );
}

fn plate_plot(run: &Run) -> Plot {
    let (v, b) = (run.get_param(0), run.get_param(1));
    let (_, j) = piece_at(run.get_param(2), run.get_param(3));
    let u = heights(run);
    let top = (v.abs() * (1. + b.abs())).max(0.05);
    let cut: Vec<[f64; 2]> = std::iter::once([0., 0.])
        .chain(
            (1..=LAPLACE_PIECES).map(|i| [i as f64 * DX, u.get(site(i, j)).copied().unwrap_or(0.)]),
        )
        .chain(std::iter::once([1., 0.]))
        .collect();
    let y = j as f64 * DX;
    Plot {
        x: Axis::new("across the plate, at the reading row", 0., 1.).word("sides"),
        y: Axis::new("u", -top, top),
        series: vec![
            Series::measured("the plate", Trace::Line, cut, ink::WARM),
            Series::law(
                "V(sin πx sinh πy/sinh π + b sin 3πx sinh 3πy/sinh 3π)",
                0.,
                1.,
                120,
                |x| smooth_law(v, b, x, y),
            ),
        ],
    }
}

fn plate_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (i, j) = piece_at(run.get_param(2), run.get_param(3));
    let (x, y) = (i as f64 * DX, j as f64 * DX);
    let n = |name: &str, p: [f32; 2]| run.form.named(name).map(|k| (k, p));
    [
        n("u", on_plate(x, y)),
        n("du/dt", on_plate(x + DX * 0.5, y - DX * 0.5)),
        n("δ²u", on_plate(x - DX * 0.5, y - DX * 0.5)),
        n("u(i + 1, j)", on_plate(x + DX, y)),
        n("u(i − 1, j)", on_plate(x - DX, y)),
        n("u(i, j + 1)", on_plate(x, y + DX)),
        n("u(i, j − 1)", on_plate(x, y - DX)),
        n("g", on_plate(0.5, 1.)),
        n("V", on_plate(0.25, 1.)),
        n("b", on_plate(0.75, 1.)),
        n("x", on_plate(x, 0.)),
        n("i", on_plate(x, 0.)),
        n("j", on_plate(0., y)),
        n("Δx", on_plate(1., y)),
        n("D", on_plate(1., 0.)),
        n("π", on_plate(0., 1.)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn plate_spots(run: &Run) -> Vec<Option<[f32; 2]>> {
    let (i, j) = piece_at(run.get_param(2), run.get_param(3));
    vec![Some(on_plate(i as f64 * DX, j as f64 * DX))]
}

pub static PLATE_SPEC: Spec = Spec {
    h: crate::step!(0.0005),
    after: Some(plate_after),
    spots: plate_spots,
    ..Spec::new(plate_form, plate_rows, plate_draw, plate_plot, plate_places)
};

pub const LAPLACE_EQUATION: Lens = Lens {
    params: PLATE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("laplace-equation", |_| {
        Box::new(Algebra::new(&PLATE_SPEC, PLATE_PARAMS))
    })
};

/// Laplace's equation's own law, as a part of another lens's form: the pull of `v` toward the
/// mean of its `neighbours`, Σ neighbours − k·v (zero where Laplace's equation holds), marked
/// there as this lens.
pub fn relaxed<'b, T: crate::units::Unit, D: crate::units::Dimension>(
    b: &'b Build<T>,
    v: crate::algebra::N<'b, D>,
    neighbours: &[crate::algebra::N<'b, D>],
) -> crate::algebra::N<'b, D> {
    b.part(
        "laplace-equation",
        "the pull to the neighbours' mean",
        0.,
        || toward_mean(b, v, neighbours),
    )
}

/// [`relaxed`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let k = |x: f64| b.number(x);
    relaxed(&b, k(1.), &[k(0.5), k(2.), k(1.), k(1.2)]);
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn settled(values: &[f64]) -> Algebra {
        let mut m = Algebra::new(&PLATE_SPEC, PLATE_PARAMS);
        m.set(values);
        for _ in 0..300 {
            m.step(crate::dt!(0.05));
        }
        m
    }

    #[test]
    fn the_settled_plate_is_each_piece_its_neighbours_mean_and_the_sines_carried_down() {
        for &(v, b) in &[(1., 0.5), (-0.6, -1.), (0.8, 0.)] {
            let m = settled(&[v, b, 0.3, 0.6]);
            let u = heights(&m.run);
            assert!(largest_gap(&m.run, &u) < 1e-6, "{v} {b}");
            for i in 1..=LAPLACE_PIECES {
                for j in 1..=LAPLACE_PIECES {
                    let got = u[site(i, j)];
                    let law = plate_law(v, b, i, j);
                    assert!((got - law).abs() < 1e-6, "{i} {j}: {got} vs {law}");
                    // The smooth plate, within the lattice's own error.
                    let smooth = smooth_law(v, b, i as f64 * DX, j as f64 * DX);
                    assert!((got - smooth).abs() < 0.03, "{i} {j}: {got} vs {smooth}");
                }
            }
        }
        // The lattice's law, by its own definition: each piece the mean of its neighbours.
        let (v, b) = (0.7, 0.4);
        let at = |i: usize, j: usize| match (i, j) {
            (0, _) | (_, 0) => 0.,
            (i, _) if i > LAPLACE_PIECES => 0.,
            (i, j) if j > LAPLACE_PIECES => {
                let x = i as f64 * DX;
                v * ((PI * x).sin() + b * (3. * PI * x).sin())
            }
            (i, j) => plate_law(v, b, i, j),
        };
        for (i, j) in [(1, 1), (5, 12), (19, 19), (10, 10)] {
            let mean = (at(i + 1, j) + at(i - 1, j) + at(i, j + 1) + at(i, j - 1)) / 4.;
            assert!((at(i, j) - mean).abs() < 1e-12);
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_plate() {
        // Without the edge's sines the plate stays cold.
        let mut m = Algebra::new(&PLATE_SPEC, PLATE_PARAMS);
        m.switch(0, false);
        for _ in 0..40 {
            m.step(crate::dt!(0.05));
        }
        assert!(heights(&m.run).iter().all(|&u| u == 0.));
        // Without the neighbours' pull the top row only fills and nothing reaches the middle.
        let mut m = Algebra::new(&PLATE_SPEC, PLATE_PARAMS);
        m.switch(1, false);
        for _ in 0..40 {
            m.step(crate::dt!(0.05));
        }
        let u = heights(&m.run);
        assert_eq!(u[site(10, 10)], 0.);
        assert!(u[site(10, LAPLACE_PIECES)] > 2.);
    }
}
