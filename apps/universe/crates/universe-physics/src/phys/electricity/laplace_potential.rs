//! The potential inside a square box of conducting walls, the top one held at V₀ and the
//! other three at 0, made of its formulas: the inside cut into pieces, each pulled toward its
//! four neighbours' mean, V = ∫ D·(δ²V + wall)/Δx² dt, until nothing changes and δ²V = 0
//! (Laplace's equation); what it settles to is the wall's sines carried down, each as sinh.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::fourier_pde::{box_series, relaxed};
use crate::phys::electricity::surface_at;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::PI;

/// The sliders, each in its unit.
const WALL: Slider<Volt> = Slider::new(0, Range::new("top wall", -10., 10., 10.));
const ACROSS: Slider<Centimetre> =
    Slider::new(1, Range::new("probe across", 0.5, 9.5, 3.).sym("x"));
const UP: Slider<Centimetre> = Slider::new(2, Range::new("probe up", 0.5, 9.5, 7.).sym("y"));

pub const LAPLACE_POTENTIAL_PARAMS: &[Param] = &[WALL.param, ACROSS.param, UP.param];

/// The box's side, and the pieces across and up between its walls.
const SIDE: Q<Centimetre> = Q::new(10.);
const PIECES: usize = 19;
/// The time the box takes to settle from empty, s (in about three).
const SETTLED_BY: f64 = 8.;
/// How fast a piece is pulled to its neighbours' mean.
const SPREAD: Q<SquareMetrePerSecond> = Q::new(1e-3);

/// The width of a piece, in metres.
fn piece() -> f64 {
    SIDE.to::<Metre>().value() / (PIECES as f64 + 1.)
}

/// The letters of the form, each with the unit it is read in.
const V0: Letter<Volt> = Letter::new("V₀");
const V: Letter<Volt> = Letter::new("V");
const AROUND: Letter<Volt> = Letter::new("δ²V");
const HELD: Letter<Volt> = Letter::new("wall above");
const DX: Letter<Metre> = Letter::new("Δx");
const D: Letter<SquareMetrePerSecond> = Letter::new("D");
const RATE: Letter<VoltPerSecond> = Letter::new("dV/dt");
/// The four neighbours of a piece, each a step across and up and the letter of its value.
const NEAR: [(i32, i32, Letter<Volt>); 4] = [
    (1, 0, Letter::new("V(i + 1, j)")),
    (-1, 0, Letter::new("V(i − 1, j)")),
    (0, 1, Letter::new("V(i, j + 1)")),
    (0, -1, Letter::new("V(i, j − 1)")),
];

/// One piece (i, j) of the box, run as a grid: V = ∫ D·(δ²V + wall)/Δx² dt with δ²V the sum
/// of V(i ± 1, j) and V(i, j ± 1) less 4V (0 past the grounded walls), and in the top row the
/// held wall's V₀ as the neighbour above.
pub fn laplace_potential_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.grid(PIECES, PIECES));
    let v0 = b.slider(WALL, V0);
    let dx = b.constant_as(piece(), DX);
    // The top wall is a conductor held at V₀: its own law gives the potential at each place
    // along it, above each piece of the top row.
    let along = b.place(0) * dx;
    let held = surface_at(&b, v0, along);
    let j = b.place(1);
    let top = b.number(PIECES as f64 - 0.5);
    let on_top = b.less(top, j);
    let wall = b.named(b.mul(on_top, held), HELD);
    let v = b.integral::<Volt>(None);
    b.named(v, V);
    let near: Vec<_> = NEAR
        .iter()
        .map(|&(a, c, l)| b.beside(v, a, c, l.name))
        .collect();
    for n in &near {
        b.hush(*n);
    }
    let lap = b.named(relaxed(&b, v, &near), AROUND);
    let d = b.constant_as(SPREAD.value(), D);
    let rate = b.named(b.mul(d, b.sum(&[lap, wall])) / (dx * dx), RATE);
    b.feed(v, rate);
    b.root(v);
    b.finish()
}

/// The settled potential at piece (i, j), each from 1: the wall's discrete sines, each
/// carried down as sinh(μj)/sinh(μ(N + 1)) with cosh μ = 2 − cos pπ/(N + 1).
pub fn law_at(v0: Q<Volt>, i: usize, j: usize) -> Q<Volt> {
    let n1 = PIECES as f64 + 1.;
    let share: f64 = (1..=PIECES)
        .map(|p| {
            let p = p as f64;
            let c = 2. / n1
                * (1..=PIECES)
                    .map(|k| (p * PI * k as f64 / n1).sin())
                    .sum::<f64>();
            let mu = (2. - (p * PI / n1).cos()).acosh();
            c * (p * PI * i as f64 / n1).sin() * (mu * j as f64).sinh() / (mu * n1).sinh()
        })
        .sum();
    v0 * share
}

/// One volt: the unit the grid's pieces hold their potential in.
const VOLT: Q<Volt> = Q::new(1.);

/// The piece (column, row), each from 1, nearest the probe set.
fn probe(values: &[f64]) -> (usize, usize) {
    let k = |q: Q<Centimetre>| {
        let at = q.to::<Metre>().value() / piece();
        (at.round().max(1.) as usize).min(PIECES)
    };
    (k(ACROSS.read(values)), k(UP.read(values)))
}

/// Piece `k`'s place across (or up) the box, a share of its side.
fn share(k: usize) -> f64 {
    k as f64 / (PIECES as f64 + 1.)
}

fn site(i: usize, j: usize) -> usize {
    (j - 1) * PIECES + (i - 1)
}

/// The step short enough for the explicit sum (a fifth of its limit); the probe's piece watched.
fn after(run: &mut Run) {
    run.steps.h = crate::Step::new(0.2 * piece() * piece() / SPREAD.value()).unwrap_or(run.steps.h);
    let (i, j) = probe(&run.params);
    run.watch(site(i, j));
}

fn rows(run: &Run) -> Vec<Observable> {
    let v0 = WALL.read(&run.params);
    let (i, j) = probe(&run.params);
    let all = run.along(run.form.root);
    let middle = PIECES.div_ceil(2);
    let at = |i, j| VOLT * all.get(site(i, j)).copied().unwrap_or(0.);
    // The box has settled once what is left of its slowest shape is under a thousandth of the
    // wall's V₀, or once it has had the time the box takes to settle (`SETTLED_BY`; with a
    // part taken away it may never, and is judged from then on): until then it still fills
    // toward the law. A piece's gap from its neighbours' mean is the form's own rate,
    // dV/dt = 4D·(mean − V)/Δx²; in the slowest shape the gap is 2·sin²(π/2(N + 1)) of what
    // is left, so what is left is the largest gap over that.
    let gap = run.form.named(RATE.name).map_or(0., |k| {
        run.along(k).iter().fold(0., |m: f64, r| m.max(r.abs()))
    }) * piece()
        * piece()
        / (4. * SPREAD.value());
    let slowest = 2. * (PI / (2. * (PIECES as f64 + 1.))).sin().powi(2);
    let settling = run.t() < SETTLED_BY && gap / slowest > 1e-3 * v0.value().abs().max(1e-9);
    vec![
        Row::new("at the probe", run.q(V))
            .against(law_at(v0, i, j))
            .row()
            .waiting_if(settling),
        Row::new("in the middle", at(middle, middle))
            .against(v0 / 4.)
            .row()
            .waiting_if(settling),
        // The box's potential as the separated sines carried down, at the middle piece.
        Row::new(
            "in the middle, the separated sines",
            VOLT * box_series(v0.value(), share(middle), share(middle), 41),
        )
        .against(at(middle, middle))
        .row()
        .waiting_if(settling),
    ]
}

/// The box on the stage: its top-left corner and side.
const CORNER: [f32; 2] = [0.4, 0.1];
const DRAWN: f32 = 0.72;

/// A place across and up the box, as shares of its side, on the stage.
fn on_box(x: f64, y: f64) -> [f32; 2] {
    [
        CORNER[0] + DRAWN * x as f32,
        CORNER[1] + DRAWN * (1. - y as f32),
    ]
}

fn draw(run: &Run, stage: &mut Stage) {
    let v0 = WALL.read(&run.params).value();
    let top = v0.abs().max(1e-3);
    let all = run.along(run.form.root);
    let n1 = PIECES as f64 + 1.;
    let half = 0.5 / n1;
    let colour = |v: f64| {
        let s = (v / top).clamp(-1., 1.);
        ink::mix(
            ink::DIM,
            if s >= 0. { ink::HOT } else { ink::COOL },
            s.abs().sqrt() as f32,
        )
    };
    for j in 1..=PIECES {
        for i in 1..=PIECES {
            let v = all.get(site(i, j)).copied().unwrap_or(0.);
            let (x, y) = (i as f64 / n1, j as f64 / n1);
            stage.rect(
                on_box(x - half, y + half),
                on_box(x + half, y - half),
                0.,
                colour(v),
                0.9,
                0.,
            );
        }
    }
    // The walls: the top one held at V₀, glowing; the others grounded.
    let thick = 0.012;
    let (tl, br) = (on_box(0., 1.), on_box(1., 0.));
    stage.rect(
        [tl[0], tl[1] - thick],
        [br[0], tl[1]],
        0.,
        colour(v0),
        1.,
        0.3,
    );
    for (a, b) in [
        ([tl[0] - thick, tl[1]], [tl[0], br[1]]),
        ([br[0], tl[1]], [br[0] + thick, br[1]]),
        ([tl[0], br[1]], [br[0], br[1] + thick]),
    ] {
        stage.rect(a, b, 0., ink::WALL, 1., 0.);
    }
    // The probe.
    let (i, j) = probe(&run.params);
    let p = on_box(i as f64 / n1, j as f64 / n1);
    stage.ring(p, 0.02, kit::pen::LINE, ink::GOLD, 1., 0.3);
    kit::readout(
        stage,
        [tl[0] + DRAWN * 0.5, tl[1] - 0.04],
        format!("V₀ = {}", super::quantity_text(run.q(V0))),
        colour(v0),
    );
    kit::readout(
        stage,
        [p[0], p[1] + 0.045],
        super::quantity_text(run.q(V)),
        ink::GOLD,
    );
    kit::note(
        stage,
        format!(
            "a box of conducting walls, {} a side",
            super::quantity_text(SIDE)
        ),
    );
}

fn plot(run: &Run) -> Plot {
    // Up the box through the probe's column: the pieces now, and the settled law.
    let v0 = WALL.read(&run.params);
    let (i, _) = probe(&run.params);
    let all = run.along(run.form.root);
    let n1 = PIECES as f64 + 1.;
    let side = SIDE.value();
    let top = v0.value().abs().max(1e-3);
    Graph::<Centimetre, Volt>::new(
        Axis::new("up the box", 0., side),
        Axis::new("potential", -top, top),
    )
    .law(move |y| {
        let j = (y.value() / side * n1).round().clamp(0., n1) as usize;
        if j == 0 {
            v0 * 0.
        } else if j > PIECES {
            v0
        } else {
            law_at(v0, i, j)
        }
    })
    .measured(
        "through the probe",
        Trace::Dots,
        (1..=PIECES).map(|j| {
            (
                SIDE * (j as f64 / n1),
                VOLT * all.get(site(i, j)).copied().unwrap_or(0.),
            )
        }),
        ink::GOLD,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (i, j) = probe(&run.params);
    let n1 = PIECES as f64 + 1.;
    let (x, y) = (i as f64 / n1, j as f64 / n1);
    let d = 1. / n1;
    let near = NEAR.map(|(a, c, l)| l.at(on_box(x + f64::from(a) * d, y + f64::from(c) * d)));
    let spots = [
        V.at(on_box(x, y)),
        RATE.at(on_box(x + d * 0.5, y - d * 0.5)),
        AROUND.at(on_box(x - d * 0.5, y - d * 0.5)),
        V0.at(on_box(0.5, 1.)),
        HELD.at(on_box(0.3, 1.)),
        DX.at(on_box(1., y)),
        D.at(on_box(1., 0.)),
    ];
    algebra::places(run, &[&spots[..], &near].concat())
}

/// The small step at the probe's piece.
fn spots(run: &Run) -> Vec<Option<[f32; 2]>> {
    let (i, j) = probe(&run.params);
    let n1 = PIECES as f64 + 1.;
    vec![Some(on_box(i as f64 / n1, j as f64 / n1))]
}

pub static LAPLACE_POTENTIAL_SPEC: Spec = Spec {
    h: crate::step!(0.005),
    after: Some(after),
    spots,
    ..Spec::new(laplace_potential_form, rows, draw, plot, places)
};

pub const LAPLACE_POTENTIAL: crate::Lens = crate::Lens {
    scale: Some(-1),
    params: LAPLACE_POTENTIAL_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("laplace-potential", "4C", |_| {
        Box::new(Algebra::new(
            &LAPLACE_POTENTIAL_SPEC,
            LAPLACE_POTENTIAL_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_box_settles_to_the_walls_sines_and_a_quarter_of_v0_in_the_middle() {
        // The law's own check: in the middle, a quarter of the wall (the four walls in turn
        // at V₀ add to V₀ everywhere), and every piece the mean of its neighbours.
        assert!((law_at(Q::new(8.), 10, 10).value() - 2.).abs() < 1e-9);
        let at = |i: usize, j: usize| match (i, j) {
            (0, _) | (_, 0) => 0.,
            (i, _) if i > PIECES => 0.,
            (_, j) if j > PIECES => 8.,
            (i, j) => law_at(Q::new(8.), i, j).value(),
        };
        for (i, j) in [(1, 1), (3, 17), (19, 19), (10, 4)] {
            let mean = (at(i + 1, j) + at(i - 1, j) + at(i, j + 1) + at(i, j - 1)) / 4.;
            assert!((at(i, j) - mean).abs() < 1e-9, "{i} {j}");
        }
        let mut m = Algebra::new(&LAPLACE_POTENTIAL_SPEC, LAPLACE_POTENTIAL_PARAMS);
        m.set(&[8., 3., 7.]);
        for _ in 0..600 {
            m.step(crate::dt!(1. / 60.));
        }
        let all = m.run.along(m.run.form.root);
        for (i, j) in [(10, 10), (6, 14), (2, 19), (17, 3)] {
            let got = all[site(i, j)];
            assert!(
                (got - law_at(Q::new(8.), i, j).value()).abs() < 1e-4,
                "{i} {j} {got}"
            );
        }
        // Without the wall held at one potential by the conductor's law, or without the
        // neighbours' pull, nothing reaches the middle.
        for part in [0, 1] {
            let mut m = Algebra::new(&LAPLACE_POTENTIAL_SPEC, LAPLACE_POTENTIAL_PARAMS);
            m.set(&[8., 3., 7.]);
            m.switch(part, false);
            for _ in 0..120 {
                m.step(crate::dt!(1. / 60.));
            }
            let all = m.run.along(m.run.form.root);
            let middle = all.get(site(10, 10)).copied().unwrap_or(1.);
            assert!(middle.abs() < 1e-9, "{part}");
        }
    }
}
