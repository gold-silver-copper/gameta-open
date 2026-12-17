//! A hydraulic press, made of its formulas: the push on the small piston makes the pressure
//! p₁ = F₁/A₁ under it, felt everywhere in the liquid at that level and less by ρ·g·h where
//! the large piston stands h higher, p₂ = p₁ − ρgh; the large piston is pushed up with
//! F₂ = p₂·A₂. Pushed down s₁, the small piston moves the volume A₁·s₁ across and the large
//! one rises s₂ = s₁·A₁/A₂: the work put in comes out, less the work of lifting the liquid.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::{ratio_of, squared};
use crate::phys::fluids::{column_of, pressure_of};
use crate::phys::letters::{F1, G, RHO, U};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The sliders, each in its unit.
const PUSH: Slider<Newton> = Slider::new(0, Range::new("push on the small piston", 20., 200., 20.));
const SMALL: Slider<Centimetre> = Slider::new(1, Range::new("small piston's diameter", 1., 4., 4.));
const LARGE: Slider<Centimetre> =
    Slider::new(2, Range::new("large piston's diameter", 5., 30., 15.));
const RISE: Slider<Centimetre> = Slider::new(3, Range::new("large piston higher by", 0., 40., 40.));

pub const HYDRAULIC_PARAMS: &[Param] = &[PUSH.param, SMALL.param, LARGE.param, RISE.param];

/// The letters of the form, each with the unit it is read in.
const D1_CM: Letter<Centimetre> = Letter::new("d₁");
const D2_CM: Letter<Centimetre> = Letter::new("d₂");
const H_CM: Letter<Centimetre> = Letter::new("h");
const QUARTER_PI: Letter<Pure> = Letter::new("π/4");
const A1: Letter<SquareMetre> = Letter::new("A_1");
const A2: Letter<SquareMetre> = Letter::new("A_2");
const P1: Letter<Pascal> = Letter::new("p₁");
const RGH: Letter<Pascal> = Letter::new("ρgh");
const P2: Letter<Pascal> = Letter::new("p₂");
const F2: Letter<Newton> = Letter::new("F_2");
const S1: Letter<Metre> = Letter::new("s₁");
const S2: Letter<Metre> = Letter::new("s₂");

/// The liquid (an oil), kg/m³; how fast the small piston is pushed down, m/s; how long.
const OIL: f64 = 870.;
const SPEED: f64 = 0.05;
const RUN: f64 = 4.;

/// A = (π/4)·d² (power's own square); p₁ = F₁/A₁ (pressure's own); p₂ = p₁ − ρ·g·h (the
/// column's, pressure with depth's own); F₂ = p₂·A₂; s₁ = ∫u dt, s₂ = s₁·A₁/A₂ (the ratio's
/// own). The root is F₂.
pub fn hydraulic_form() -> Form {
    let b = Build::<Second>::new();
    let f1 = b.slider(PUSH, F1);
    let d1cm = b.slider(SMALL, D1_CM);
    let d2cm = b.slider(LARGE, D2_CM);
    let hcm = b.slider(RISE, H_CM);
    let centi = b.convert(1e-2);
    // The lengths in metres, for the formulas.
    let d1 = b.scaled(d1cm, &[centi]);
    let d2 = b.scaled(d2cm, &[centi]);
    let h = b.scaled(hcm, &[centi]);
    let quarter = b.constant_as(std::f64::consts::FRAC_PI_4, QUARTER_PI);
    b.hush(quarter);
    let d1sq = squared(&b, d1);
    let a1 = b.named(b.mul(quarter, d1sq), A1);
    let d2sq = squared(&b, d2);
    b.join(d2sq, d1sq);
    let a2 = b.named(b.mul(quarter, d2sq), A2);
    let p1 = b.named(pressure_of(&b, f1, a1), P1);
    let rho = b.constant_as(OIL, RHO);
    let g = b.constant_as(crate::phys::constants::STANDARD_GRAVITY.value(), G);
    let rgh = b.named(column_of(&b, rho, g, h), RGH);
    let p2 = b.named(p1 - rgh, P2);
    let f2 = b.named(b.mul(p2, a2), F2);
    let u = b.constant_as(SPEED, U);
    let s1 = b.integral_as(S1);
    b.feed(s1, u);
    b.named(b.scaled(s1, &[ratio_of(&b, a1, a2)]), S2);
    b.root(f2);
    b.finish()
}

/// The large piston's push apart: (F₁/A₁ − ρgh)·A₂, A = πd²/4.
fn lift(f1: Q<Newton>, d1: Q<Centimetre>, d2: Q<Centimetre>, h: Q<Centimetre>) -> Q<Newton> {
    let area = |d: Q<Centimetre>| -> Q<SquareMetre> {
        let d = d.to::<Metre>();
        (d * d).to::<SquareMetre>() * std::f64::consts::FRAC_PI_4
    };
    let rgh: Q<Pascal> = (Q::<KilogramPerCubicMetre>::new(OIL)
        * crate::phys::constants::STANDARD_GRAVITY
        * h.to::<Metre>())
    .to();
    let p2 = (f1 / area(d1)).to::<Pascal>() - rgh;
    (p2 * area(d2)).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    // The kernel's number, in seconds (SI by construction).
    let t = Q::<Second>::from_si(run.t());
    let (f1, d1, d2, h) = (run.q(F1), run.q(D1_CM), run.q(D2_CM), run.q(H_CM));
    let share = (d1 / d2).to::<Pure>().value();
    let s1 = run.q(S1);
    let lifted: Q<Joule> = (Q::<KilogramPerCubicMetre>::new(OIL)
        * crate::phys::constants::STANDARD_GRAVITY
        * h.to::<Metre>()
        * run.q(A1)
        * s1)
        .to();
    let work_out: Q<Joule> = (run.q(F2) * run.q(S2)).to();
    vec![
        Row::new("push on the large piston", run.q(F2))
            .against(lift(f1, d1, d2, h))
            .row(),
        Row::new("large piston's rise", run.q(S2).to::<Centimetre>())
            .against((s1 * (share * share)).to())
            .row(),
        Row::new("work out and lifting the liquid", work_out + lifted)
            .against((f1 * s1).to())
            .row(),
        Row::new(
            "pressure under the small piston",
            run.q(P1).to::<Kilopascal>(),
        )
        .row(),
        Row::new("time", t).row(),
    ]
}

fn after(run: &mut Run) {
    if run.t() > RUN {
        run.restart();
    }
}

/// The press on the stage: the two cylinders' middles, the pipe joining them below, the small
/// piston's start, stage units a metre up and down and a centimetre across.
const SMALL_X: f32 = 0.25;
const LARGE_X: f32 = 0.65;
const BOTTOM: f32 = 0.86;
const START: f32 = 0.5;
const UP: f32 = 0.8;
const ACROSS: f32 = 0.012;

/// The two pistons' heights on the stage and their half-widths.
fn pistons(run: &Run) -> ([f32; 2], [f32; 2]) {
    let s1 = run.q(S1).value() as f32;
    let s2 = run.q(S2).value() as f32;
    let h = run.q(H_CM).to::<Metre>().value() as f32;
    (
        [START + UP * s1, START - UP * h - UP * s2],
        [
            ACROSS * run.q(D1_CM).value() as f32 / 2.,
            ACROSS * run.q(D2_CM).value() as f32 / 2.,
        ],
    )
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ([y1, y2], [w1, w2]) = pistons(run);
    algebra::places(
        run,
        &[
            F1.at([SMALL_X, y1 - 0.1]),
            D1_CM.at([SMALL_X - w1 - 0.04, y1 + 0.05]),
            A1.at([SMALL_X, y1 + 0.03]),
            P1.at([SMALL_X, BOTTOM - 0.02]),
            S1.at([SMALL_X + w1 + 0.04, y1 - 0.02]),
            U.at([SMALL_X + w1 + 0.04, y1 - 0.06]),
            D2_CM.at([LARGE_X + w2 + 0.04, y2 + 0.05]),
            A2.at([LARGE_X, y2 + 0.03]),
            F2.at([LARGE_X, y2 - 0.1]),
            P2.at([LARGE_X, y2 + 0.08]),
            S2.at([LARGE_X - w2 - 0.04, y2 - 0.02]),
            H_CM.at([0.45, (START + y2) / 2.]),
            RGH.at([0.45, (START + y2) / 2. + 0.08]),
            RHO.at([0.45, BOTTOM - 0.02]),
            G.at([0.5, BOTTOM - 0.02]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The two cylinders and the pipe joining them, filled with oil up to the pistons at the
    // model's heights; a dashed line at the small piston's level across to the large one; the
    // pushes, each arrow's length growing with the force (a logarithmic scale, as F₂ can be a
    // thousand times F₁), down on the small piston and up on the large.
    let ([y1, y2], [w1, w2]) = pistons(run);
    let pipe = 0.025;
    kit::block(
        stage,
        [SMALL_X - w1, BOTTOM - pipe],
        [LARGE_X + w2, BOTTOM],
        ink::GOLD,
        0.,
    );
    kit::block(
        stage,
        [SMALL_X - w1, y1],
        [SMALL_X + w1, BOTTOM],
        ink::GOLD,
        0.,
    );
    kit::block(
        stage,
        [LARGE_X - w2, y2],
        [LARGE_X + w2, BOTTOM],
        ink::GOLD,
        0.,
    );
    let top = START - UP * 0.5 - 0.06;
    for (x, w) in [(SMALL_X, w1), (LARGE_X, w2)] {
        for side in [-1., 1.] {
            let xx = x + side * (w + 0.004);
            stage.line([xx, top], [xx, BOTTOM], kit::pen::LINE, ink::WALL, 1., 0.);
        }
    }
    stage.line(
        [SMALL_X - w1, BOTTOM + 0.004],
        [LARGE_X + w2, BOTTOM + 0.004],
        kit::pen::LINE,
        ink::WALL,
        1.,
        0.,
    );
    for (x, w, y) in [(SMALL_X, w1, y1), (LARGE_X, w2, y2)] {
        kit::block(stage, [x - w, y - 0.02], [x + w, y], ink::MUTED, 0.);
    }
    let (from, to) = ([SMALL_X + w1, y1], [LARGE_X - w2, y1]);
    kit::dashed(stage, from, to, 12, kit::pen::HAIR, ink::DIM, 0.8);
    let len = |f: f64| 0.03 + 0.04 * (1. + f.abs() / 10.).log10() as f32;
    let f1 = run.q(F1).value();
    stage.arrow(
        [SMALL_X, y1 - 0.02 - len(f1)],
        [SMALL_X, y1 - 0.02],
        kit::pen::BOLD,
        ink::HOT,
        1.,
        0.5,
    );
    let f2 = run.q(F2).value();
    let dir = if f2 >= 0. { -1. } else { 1. };
    stage.arrow(
        [LARGE_X, y2 - 0.02],
        [LARGE_X, y2 - 0.02 + dir * len(f2)],
        kit::pen::BOLD,
        ink::COOL,
        1.,
        0.5,
    );
    stage.tag(
        [0.45, top - 0.04],
        format!(
            "F₁ = {} N in, F₂ = {} N out",
            crate::short(f1),
            crate::short(f2)
        ),
        ink::INK,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (f1, d1, h) = (run.q(F1), run.q(D1_CM), run.q(H_CM));
    let most = lift(PUSH.max(), SMALL.min(), LARGE.max(), RISE.min());
    let top = (run.q(F2).value() * 2.).clamp(1., most.value());
    Graph::<Centimetre, Newton>::new(
        Axis::new("large piston's diameter", 0., 30.),
        Axis::new("push on the large piston", 0., top),
    )
    .law(move |d| lift(f1, d1, d, h))
    .now((run.q(D2_CM), run.q(F2)), ink::COOL)
    .done()
}

pub static HYDRAULIC_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(hydraulic_form, rows, draw, plot, places)
};

pub const HYDRAULIC_PRESS: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("pascal-principle"),
    params: HYDRAULIC_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Push again"),
    ..crate::phys::spine::lens_of("hydraulic-press", "4B", |_| {
        Box::new(Algebra::new(&HYDRAULIC_SPEC, HYDRAULIC_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn pressed(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&HYDRAULIC_SPEC, HYDRAULIC_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    fn row(m: &Algebra, name: &str) -> Option<Observable> {
        m.observables().into_iter().find(|o| o.name() == name)
    }

    #[test]
    fn the_large_piston_is_pushed_by_the_pressure_over_its_area_and_the_work_is_kept() {
        for (f1, d1, d2, h) in [(50., 2., 15., 10.), (200., 1., 30., 0.), (20., 4., 5., 40.)] {
            let m = pressed(&[f1, d1, d2, h], None, 120);
            let t = m.run.t();
            // Apart, in SI: A = πd²/4, F₂ = (F₁/A₁ − ρgh)·A₂, s₁ = ut, s₂ = s₁(d₁/d₂)².
            let area = |d: f64| std::f64::consts::PI * (d / 100.) * (d / 100.) / 4.;
            let f2 = (f1 / area(d1) - 870. * 9.806_65 * h / 100.) * area(d2);
            assert!((m.run.q(F2).value() / f2 - 1.).abs() < 1e-12, "{f2}");
            let s1 = 0.05 * t;
            assert!((m.run.q(S1).value() - s1).abs() < 1e-9);
            assert!((m.run.q(S2).value() - s1 * (d1 / d2) * (d1 / d2)).abs() < 1e-9);
            for o in m.observables() {
                assert!(
                    o.off().is_none_or(|x| x < 1e-6),
                    "{}: {:?}",
                    o.name(),
                    o.off()
                );
            }
        }
        // Level pistons: the force grows as the square of the diameters' ratio.
        let m = pressed(&[50., 2., 20., 0.], None, 1);
        assert!((m.run.q(F2).value() / 50. - 100.).abs() < 1e-9);
    }

    #[test]
    fn as_it_opens_the_column_s_weight_is_read_by_a_row() {
        // The gate asks each part wrong alone (times 1.3): asked so, the column's ρgh must move
        // the push on the large piston past agreement (5 %) at the sliders' starts.
        let start: Vec<f64> = HYDRAULIC_PARAMS.iter().map(|p| p.start()).collect();
        let m = pressed(&start, None, 1);
        let (rgh, p2) = (m.run.q(RGH).value(), m.run.q(P2).value());
        assert!(0.3 * rgh / p2 > 0.06, "{rgh} {p2}");
    }

    #[test]
    fn taking_away_the_pressure_or_the_height_breaks_the_large_push() {
        // The parts in the order marked: the squares, the pressure, the height's ρgh.
        for i in 0..3 {
            let m = pressed(&[20., 4., 15., 40.], Some(i), 30);
            assert!(
                row(&m, "push on the large piston")
                    .and_then(|o| o.off())
                    .is_some_and(|x| x > 0.2),
                "{i}"
            );
        }
    }
}
