//! A copper wire carrying a current, made of its formulas: its free electrons drift along it
//! at v, so through each cross-section of area A = π d²/4 pass n·v·A of them every second;
//! N = ∫ n·v·A dt have passed, each carrying the charge e: Q = N·e through the section, and
//! the current I = n·v·A·e.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::linear::along_axis;
use crate::math::number::squared;
use crate::math::vector_calculus::flux_through;
use crate::phys::constants::ELEMENTARY;
use crate::phys::electricity::charge_of;
use crate::phys::kinematics::measure::{kept, time};
use crate::units::count::Electrons;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const DIAMETER: Slider<Millimetre> = Slider::new(0, Range::new("wire's diameter", 0.5, 3., 2.));
const DRIFT: Slider<MillimetrePerSecond> =
    Slider::new(1, Range::new("drift speed", 0.01, 0.2, 0.05));
const DENSITY: Slider<PerCubicMetre> = Slider::new(
    2,
    Range::new("free electrons a cubic metre", 2e28, 1.2e29, 8.5e28),
);

pub const ELECTRIC_CURRENT_PARAMS: &[Param] = &[DIAMETER.param, DRIFT.param, DENSITY.param];

/// The letters of the form, each with the unit it is read in.
const DN: Letter<Millimetre> = Letter::new("d");
const VN: Letter<MillimetrePerSecond> = Letter::new("v");
const N: Letter<PerCubicMetre> = Letter::new("n");
const AREA: Letter<SquareMetre> = Letter::new("A");
const E: Letter<Coulomb> = Letter::new("e");
const RATE: Letter<PerSecond> = Letter::new("dN/dt");
const COUNT: Letter<Electrons> = Letter::new("N");
const I: Letter<Ampere> = Letter::new("I");
const Q_THROUGH: Letter<Coulomb> = Letter::new("Q");
const TIME: Letter<Second> = Letter::new("t");

type Rd = <PerSecond as Unit>::D;

/// The electrons through a section each second: the flux of their flow n·v (`n` a cubic
/// metre drifting at `v` along the wire) through the section's area `area`, square on.
fn flowing<'b, T: Unit>(
    b: &'b Build<T>,
    n: N<'b, <PerCubicMetre as Unit>::D>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
    area: N<'b, <SquareMetre as Unit>::D>,
) -> N<'b, Rd> {
    let flow = along_axis::<_, _, 3>(b, b.mul(n, v), 0);
    let section = along_axis::<_, _, 3>(b, area, 0);
    let ([fx, ..], [sx, ..]) = (flow.xs, section.xs);
    b.join(sx, fx);
    flux_through(b, flow, section)
}

/// The current's own law, as a part of another lens's form: I = n·v·A·e, the charge a second
/// through the area `area` of `n` electrons a cubic metre drifting at `v`, each carrying
/// `e`, marked there as this lens.
pub fn current_of<'b, T: Unit>(
    b: &'b Build<T>,
    n: N<'b, <PerCubicMetre as Unit>::D>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
    area: N<'b, <SquareMetre as Unit>::D>,
    e: N<'b, <Coulomb as Unit>::D>,
) -> N<'b, <Ampere as Unit>::D> {
    b.entry("electric-current", || {
        let i = b.mul(flowing(b, n, v, area), e);
        b.mark(i, "the charge a second", 0., Some("electric-current"));
        i
    })
}

/// [`current_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    current_of(
        &b,
        b.constant_as(8.5e28, N),
        b.constant::<MetrePerSecond>(5e-5, "v"),
        b.constant_as(3e-6, AREA),
        b.constant_as(ELEMENTARY.value(), E),
    );
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("electric-current");

/// The current's own law, as a law called: the current of `per_second` electrons through a
/// section each second, each carrying the elementary charge.
pub fn amperes(per_second: Q<PerSecond>) -> Q<Ampere> {
    LAW.gives((per_second * ELEMENTARY).to())
}

/// A = π d²/4, dN/dt = n·v·A, N = ∫ dN/dt dt, Q = N·e, I = (dN/dt)·e.
pub fn electric_current_form() -> Form {
    let b = Build::<Second>::new();
    let milli = b.convert(1e-3);
    let d = b.scaled(b.slider(DIAMETER, DN), &[milli]);
    let milli = b.convert(1e-3);
    let v = b.scaled(b.slider(DRIFT, VN), &[milli]);
    let n = b.slider(DENSITY, N);
    let quarter_turn = b.number(std::f64::consts::FRAC_PI_4);
    let area = b.named(b.mul(quarter_turn, squared(&b, d)), AREA);
    let rate = b.named(flowing(&b, n, v, area), RATE);
    let count = b.integral_as(COUNT);
    b.feed(count, rate);
    // Charge comes in whole electrons (electric-charge's law, q = N·e): the charge through
    // the section and the current both carry it.
    let e = b.constant_as(ELEMENTARY.value(), E);
    let through = b.named(charge_of(&b, count, e), Q_THROUGH);
    let current = b.named(b.mul(rate, e), I);
    b.join(current, through);
    // The time the charge has passed in, the law's t.
    let t = b.named(b.t(), TIME);
    b.hush(t);
    b.root(through);
    b.finish()
}

/// The law's current, from the sliders alone: n·e·v·π d²/4.
fn law_current(values: &[f64]) -> Q<Ampere> {
    let d = DIAMETER.read(values).to::<Metre>();
    let area: Q<SquareMetre> = (d * d * std::f64::consts::FRAC_PI_4).to();
    (DENSITY.read(values) * ELEMENTARY * DRIFT.read(values).to::<MetrePerSecond>() * area).to()
}

/// From the start again every ten seconds.
const SPAN: f64 = 10.;

fn after(run: &mut Run) {
    if run.t() > SPAN {
        run.restart();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let law = law_current(&run.params);
    let t: Q<Second> = time(run);
    vec![
        Row::new("current", run.q(I)).against(law).row(),
        Row::new("charge through the section", run.q(Q_THROUGH))
            .against((law * t).to())
            .row(),
        Row::new("section's area", run.q(AREA)).row(),
    ]
}

/// The wire drawn side on: its ends, its middle height and half its thickness at the most.
const LEFT: f32 = 0.12;
const RIGHT: f32 = 1.38;
const MID: f32 = 0.47;
/// The stretch of wire drawn is one millimetre long.
const STRETCH: Q<Millimetre> = Q::new(1.);

fn draw(run: &Run, stage: &mut Stage) {
    let d = run.q(DN).value() as f32;
    let half = 0.05 + 0.06 * d;
    let (top, bottom) = (MID - half, MID + half);
    stage.rect(
        [LEFT, top],
        [RIGHT, bottom],
        half * 0.4,
        kit::shade(ink::GOLD, 0.35),
        0.9,
        0.,
    );
    kit::outline(
        stage,
        [LEFT, top],
        [RIGHT, bottom],
        kit::pen::HAIR,
        ink::GOLD,
        0.8,
    );
    // The free electrons, each where the drift has carried it since the start: as far along
    // the millimetre drawn as v·t, wrapped.
    let gone = (run.q(VN).value() * run.t() / STRETCH.value()) as f32;
    let w = RIGHT - LEFT;
    let rows = 5;
    let per = 26;
    for r in 0..rows {
        for k in 0..per {
            let jitter = ((r * 37 + k * 61) % 100) as f32 / 100.;
            let f = ((k as f32 + 0.5 * jitter) / per as f32 - gone).rem_euclid(1.);
            let y = top + (bottom - top) * (r as f32 + 0.5) / rows as f32;
            stage.disc([LEFT + f * w, y], 0.007, ink::COOL, 0.9, 0.5);
        }
    }
    // The section the charge is counted through.
    let x = (LEFT + RIGHT) / 2.;
    stage.line(
        [x, top - 0.03],
        [x, bottom + 0.03],
        kit::pen::LINE,
        ink::GREEN,
        0.9,
        0.3,
    );
    kit::readout(
        stage,
        [x, bottom + 0.08],
        format!("Q = {}", super::quantity_text(run.q(Q_THROUGH))),
        ink::GREEN,
    );
    kit::readout(
        stage,
        [x, top - 0.07],
        format!("I = {}", super::quantity_text(run.q(I))),
        ink::GOLD,
    );
    kit::note(
        stage,
        format!(
            "{} of wire, d = {}",
            super::quantity_text(STRETCH),
            super::quantity_text(run.q(DN))
        ),
    );
}

fn plot(run: &Run) -> Plot {
    let law = law_current(&run.params);
    let top = law * 1.1;
    let through = kept::<Second, Coulomb>(run, Q_THROUGH);
    Graph::<Second, Coulomb>::new(
        Axis::new("time", 0., SPAN),
        Axis::new(
            "charge through",
            0.,
            (top * Q::<Second>::new(SPAN)).to::<Coulomb>().value(),
        ),
    )
    .law(move |t| (law * t).to())
    .measured("through the section", Trace::Line, through, ink::GREEN)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = (LEFT + RIGHT) / 2.;
    algebra::places(
        run,
        &[
            DN.at([RIGHT - 0.05, MID]),
            VN.at([LEFT + 0.2, MID]),
            N.at([LEFT + 0.4, MID]),
            E.at([LEFT + 0.3, MID - 0.03]),
            AREA.at([x, MID]),
            I.at([x, MID - 0.15]),
            Q_THROUGH.at([x, MID + 0.15]),
        ],
    )
}

pub static ELECTRIC_CURRENT_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    // The small step where the charge is counted through the section.
    spots: |_| vec![Some([(LEFT + RIGHT) / 2., MID + 0.15])],
    ..Spec::new(electric_current_form, rows, draw, plot, places)
};

pub const ELECTRIC_CURRENT: crate::Lens = crate::Lens {
    scale: Some(-3),
    formula: Some("current"),
    params: ELECTRIC_CURRENT_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("electric-current", "4C", |_| {
        Box::new(Algebra::new(
            &ELECTRIC_CURRENT_SPEC,
            ELECTRIC_CURRENT_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_charge_through_grows_as_n_e_v_a_times_the_time() {
        let mut m = Algebra::new(&ELECTRIC_CURRENT_SPEC, ELECTRIC_CURRENT_PARAMS);
        m.set(&[2., 0.05, 8.5e28]);
        // Closed form: 8.5e28 × 1.602 176 634e-19 C × 5e-5 m/s × π (1e-3 m)² = 2.139 A.
        let want = 8.5e28 * 1.602_176_634e-19 * 5e-5 * std::f64::consts::PI * 1e-6;
        for _ in 0..240 {
            m.step(crate::dt!(1. / 60.));
        }
        let i = m.run.q(I).value();
        assert!((i / want - 1.).abs() < 1e-9, "{i} {want}");
        let q = m.run.q(Q_THROUGH).value();
        let t = m.run.t();
        assert!((q / (want * t) - 1.).abs() < 1e-2, "{q} {t}");
        // Twice the diameter, four times the current.
        m.set(&[1., 0.05, 8.5e28]);
        m.step(crate::dt!(1. / 60.));
        assert!((m.run.q(I).value() / want - 0.25).abs() < 1e-9);
        // Without the flow's flux through the section, or without the electrons' charge, no
        // current (the parts: the section's square, the arrows, the flux, the charge).
        for part in [2, 3] {
            let mut m = Algebra::new(&ELECTRIC_CURRENT_SPEC, ELECTRIC_CURRENT_PARAMS);
            m.set(&[2., 0.05, 8.5e28]);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            assert!(m.run.q(I).value().abs() <= 1e-12, "{part}");
        }
    }
}
