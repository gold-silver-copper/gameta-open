//! Two long parallel wires, one held and one free to move across, made of their formulas: the
//! held wire's current makes B = μ₀·I₁/(2π·d) at the other (Biot–Savart, for an endless
//! wire), the other's current feels F/L = I₂·B across it (the force on a current), toward the
//! held wire when the currents run the same way and away when they do not; the free wire,
//! λ kilograms a metre, moves as d'' = −(F/L)/λ.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{along_axis, cross_of};
use crate::phys::constants::PERMEABILITY;
use crate::phys::magnetism::{force_across, wire_field};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// The sliders, each in its unit.
const HELD: Slider<Ampere> = Slider::new(0, Range::new("held wire's current", -20., 20., 10.));
const FREE: Slider<Ampere> = Slider::new(1, Range::new("free wire's current", -20., 20., 10.));
const START: Slider<Centimetre> = Slider::new(2, Range::new("let go apart", 1., 8., 4.));

pub const PARALLEL_CURRENTS_PARAMS: &[Param] = &[HELD.param, FREE.param, START.param];

/// The free wire's mass a metre; how near and how far it goes before it starts again.
const LINEAR: Q<GramPerMetre> = Q::new(200.);
const NEAREST: Q<Centimetre> = Q::new(0.3);
const FARTHEST: Q<Centimetre> = Q::new(12.);

/// The letters of the form, each with the unit it is read in.
const I1: Letter<Ampere> = Letter::new("I₁");
const I2: Letter<Ampere> = Letter::new("I₂");
const D0: Letter<Centimetre> = Letter::new("d₀");
const MU: Letter<HenryPerMetre> = Letter::new("μ₀");
const D: Letter<Metre> = Letter::new("d");
const V: Letter<MetrePerSecond> = Letter::new("v");
const B: Letter<Millitesla> = Letter::new("B");
const F: Letter<NewtonPerMetre> = Letter::new("F/L");
const NEWTON_A_METRE: Q<NewtonPerMetre> = Q::new(1.);
const LAMBDA: Letter<GramPerMetre> = Letter::new("λ");
const A: Letter<MetrePerSecondSquared> = Letter::new("a");

/// d = ∫v dt from d₀, B = μ₀I₁/(2πd), F/L = I₂·B (toward the held wire), a = −(F/L)/λ.
pub fn parallel_currents_form() -> Form {
    let b = Build::<Second>::new();
    let i1 = b.slider(HELD, I1);
    let i2 = b.slider(FREE, I2);
    let centi = b.convert(1e-2);
    let d0 = b.scaled(b.slider(START, D0), &[centi]);
    let mu = b.constant_as(PERMEABILITY.value(), MU);
    let d = b.integral::<Metre>(Some(d0));
    b.named(d, D);
    let v = b.integral_as(V);
    let field = wire_field(&b, mu, i1, d);
    let milli = b.convert(1e3);
    b.named(b.scaled(field, &[milli]), B);
    // The held wire along z at the middle, the free one d off along x: there the field
    // circles along y; a metre of the free wire carrying I₂ along z is pushed by it.
    // In the plane of the two (y, z): the push square to it, along x.
    let around = along_axis::<_, _, 2>(&b, field, 0);
    let metre = b.constant::<Metre>(1., "1 m");
    let wire = Vector::new(&b, [b.zero(), metre]);
    let fx = force_across(&b, i2, wire, around);
    let pull = b.named(-fx / metre, F);
    let kilo = b.convert(1e-3);
    let lambda = b.scaled(b.constant_as(LINEAR.value(), LAMBDA), &[kilo]);
    let a = b.named(-(pull / lambda), A);
    b.feed(v, a);
    b.feed(d, v);
    b.root(d);
    b.finish()
}

/// The law's pull a metre at `d`, toward the held wire: μ₀·I₁·I₂/(2π·d).
fn law_pull(values: &[f64], d: Q<Metre>) -> Q<NewtonPerMetre> {
    (PERMEABILITY * HELD.read(values) * FREE.read(values) / (d * TAU)).to()
}

/// From the start again when they meet or are far apart.
fn after(run: &mut Run) {
    let d = run.q(D);
    if d < NEAREST.to() || d > FARTHEST.to() {
        run.restart();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let d = run.q(D);
    // The free current's way crossed with the field there, I₂ẑ × B: the cross product's push
    // a metre, toward the held wire.
    let field = run.q(B).to::<Tesla>().value();
    let [across, ..] = cross_of([0., 0., FREE.read(&run.params).value()], [0., field, 0.]);
    vec![
        Row::new("pull a metre, toward", run.q(F))
            .against(law_pull(&run.params, d))
            .row(),
        Row::new("I₂ẑ × B, toward", NEWTON_A_METRE * -across)
            .against(run.q(F))
            .row(),
        Row::new("apart", d.to::<Centimetre>()).row(),
        Row::new("field at the free wire", run.q(B)).row(),
    ]
}

/// The held wire's place on the stage, and stage units a centimetre.
const HELD_AT: [f32; 2] = [0.35, 0.5];
const SCALE: f32 = 0.08;

fn draw(run: &Run, stage: &mut Stage) {
    let d = run.q(D).to::<Centimetre>().value() as f32;
    let free = [HELD_AT[0] + d * SCALE, HELD_AT[1]];
    // Seen end on: each wire, its current out of the page (⊙) or into it (⊗).
    for (at, i) in [(HELD_AT, run.q(I1).value()), (free, run.q(I2).value())] {
        kit::ball(stage, at, 0.022, ink::GOLD, 0.3);
        if i > 0. {
            stage.disc(at, 0.007, ink::INK, 1., 0.);
        } else if i < 0. {
            let c = 0.011;
            stage.line(
                [at[0] - c, at[1] - c],
                [at[0] + c, at[1] + c],
                kit::pen::FINE,
                ink::INK,
                1.,
                0.,
            );
            stage.line(
                [at[0] - c, at[1] + c],
                [at[0] + c, at[1] - c],
                kit::pen::FINE,
                ink::INK,
                1.,
                0.,
            );
        }
    }
    // The held wire's field lines round it.
    for k in 1..=7 {
        stage.ring(
            HELD_AT,
            0.05 * k as f32,
            kit::pen::HAIR,
            ink::VIOLET,
            0.3,
            0.,
        );
    }
    // The pull on the free wire, toward the held one when positive.
    let f = run.q(F).value();
    let most = law_pull(
        &[HELD.max().value(), FREE.max().value(), 0.],
        NEAREST.to::<Metre>() * 3.,
    )
    .value();
    let len = 0.03 + 0.15 * (f.abs() / most).sqrt().min(1.) as f32;
    if f != 0. {
        kit::push(stage, free, [-len.copysign(f as f32), 0.], ink::HOT);
    }
    kit::readout(
        stage,
        [free[0], free[1] + 0.07],
        format!(
            "{} a metre, {}",
            crate::phys::electricity::quantity_text(run.q(F).abs()),
            if f >= 0. { "toward" } else { "away" }
        ),
        ink::HOT,
    );
    kit::note(
        stage,
        "two long wires seen end on: the left held, the right free",
    );
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let most = law_pull(
        &[HELD.max().value(), FREE.max().value(), 0.],
        NEAREST.to::<Metre>() * 3.,
    )
    .value();
    Graph::<Centimetre, NewtonPerMetre>::new(
        Axis::new("apart", 0., FARTHEST.value()),
        Axis::new("pull a metre, toward", -most, most),
    )
    .law(move |d| law_pull(&values, d.max(NEAREST).to()))
    .measured(
        "now",
        Trace::Dots,
        [(run.q(D).to::<Centimetre>(), run.q(F))],
        ink::HOT,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let d = run.q(D).to::<Centimetre>().value() as f32;
    let free = [HELD_AT[0] + d * SCALE, HELD_AT[1]];
    algebra::places(
        run,
        &[
            I1.at([HELD_AT[0], HELD_AT[1] - 0.04]),
            I2.at([free[0], free[1] - 0.04]),
            D.at([(HELD_AT[0] + free[0]) / 2., HELD_AT[1] + 0.02]),
            D0.at([HELD_AT[0] + 0.05, HELD_AT[1] + 0.15]),
            MU.at([HELD_AT[0], HELD_AT[1] + 0.2]),
            B.at([free[0], free[1] - 0.1]),
            F.at([free[0] - 0.05, free[1]]),
            LAMBDA.at([free[0], free[1] + 0.04]),
            A.at([free[0] + 0.05, free[1]]),
            V.at([free[0] + 0.08, free[1] + 0.03]),
        ],
    )
}

/// The small step that moves the free wire.
fn spots(run: &Run) -> Vec<Option<[f32; 2]>> {
    let d = run.q(D).to::<Centimetre>().value() as f32;
    vec![Some([HELD_AT[0] + d * SCALE, HELD_AT[1]])]
}

pub static PARALLEL_CURRENTS_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    spots,
    ..Spec::new(parallel_currents_form, rows, draw, plot, places)
};

pub const PARALLEL_CURRENTS: crate::Lens = crate::Lens {
    scale: Some(-1),
    params: PARALLEL_CURRENTS_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("parallel-currents", "4C", |_| {
        Box::new(Algebra::new(
            &PARALLEL_CURRENTS_SPEC,
            PARALLEL_CURRENTS_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_pull_is_mu_i1_i2_over_2_pi_d_and_like_currents_close_in() {
        let mut m = Algebra::new(&PARALLEL_CURRENTS_SPEC, PARALLEL_CURRENTS_PARAMS);
        m.set(&[10., 10., 4.]);
        m.step(crate::dt!(1. / 60.));
        // Closed form: μ₀·10 A·10 A/(2π·0.04 m) = 5e-4 N/m at the start.
        let want = 1.256_637_062_12e-6 * 100. / (TAU * 0.04);
        assert!((m.run.q(F).value() / want - 1.).abs() < 1e-3);
        let mut before = m.run.q(D).value();
        for _ in 0..30 {
            m.step(crate::dt!(1. / 60.));
            let d = m.run.q(D).value();
            let law = 1.256_637_062_12e-6 * 100. / (TAU * d);
            assert!((m.run.q(F).value() / law - 1.).abs() < 1e-9);
            assert!(d < before);
            before = d;
        }
        // Currents the other way push it off.
        let mut m = Algebra::new(&PARALLEL_CURRENTS_SPEC, PARALLEL_CURRENTS_PARAMS);
        m.set(&[10., -10., 4.]);
        for _ in 0..30 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!(m.run.q(D).value() > 0.04);
        // Without the field or without the force on the current it stays where let go (the
        // parts: the field, its arrow, the force on the current).
        for part in [0, 2] {
            let mut m = Algebra::new(&PARALLEL_CURRENTS_SPEC, PARALLEL_CURRENTS_PARAMS);
            m.switch(part, false);
            for _ in 0..60 {
                m.step(crate::dt!(1. / 60.));
            }
            assert!((m.run.q(D).value() - 0.04).abs() < 1e-12, "{part}");
        }
    }
}
