//! A capacitor of two square plates charging through a resistor, made of its formulas: the
//! current in the wire I = (V₀ − q/C)/R fills it, q = ∫ I dt; between the plates no charge
//! moves, but the field E = q/(ε₀A) grows, and with it its flux Φ = E·A. Its change,
//! ε₀·dΦ/dt, the displacement current, is the wire's current carried on across the gap.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::linear::along_axis;
use crate::math::vector_calculus::flux_through;
use crate::phys::constants::{PERMEABILITY, PERMITTIVITY};
use crate::phys::electricity::{field_through, ohm_current, voltage_of};
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::magnetism::field_round;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const VOLTS: Slider<Volt> = Slider::new(0, Range::new("battery", 2., 20., 10.));
const RESISTANCE: Slider<Ohm> = Slider::new(1, Range::new("resistor", 500., 5000., 1000.));
const GAP: Slider<Millimetre> = Slider::new(2, Range::new("gap", 0.5, 3., 1.));

pub const DISPLACEMENT_CURRENT_PARAMS: &[Param] = &[VOLTS.param, RESISTANCE.param, GAP.param];

/// The plates' side.
const SIDE: Q<Centimetre> = Q::new(10.);
/// The circle round the gap the field is read on: through its edges.
const EDGE: Q<Centimetre> = Q::new(5.);

/// The letters of the form, each with the unit it is read in.
const V0: Letter<Volt> = Letter::new("V₀");
const RK: Letter<Ohm> = Letter::new("R");
const DN: Letter<Millimetre> = Letter::new("d");
const A: Letter<SquareMetre> = Letter::new("A");
const EPS: Letter<FaradPerMetre> = Letter::new("ε₀");
const C: Letter<Farad> = Letter::new("C");
const Q_: Letter<Coulomb> = Letter::new("q");
const VC: Letter<Volt> = Letter::new("q/C");
const I: Letter<Milliampere> = Letter::new("I");
const E: Letter<VoltPerMetre> = Letter::new("E");
const PHI: Letter<VoltMetre> = Letter::new("Φ");

/// C = ε₀A/d, I = (V₀ − q/C)/R, q = ∫ I dt, E = q/(ε₀A), Φ = E·A.
pub fn displacement_current_form() -> Form {
    let b = Build::<Second>::new();
    let v0 = b.slider(VOLTS, V0);
    let r = b.slider(RESISTANCE, RK);
    let milli = b.convert(1e-3);
    let d = b.scaled(b.slider(GAP, DN), &[milli]);
    let side = SIDE.to::<Metre>().value();
    let area = b.constant_as(side * side, A);
    let eps = b.constant_as(PERMITTIVITY.value(), EPS);
    let c = b.named(b.mul(eps, area) / d, C);
    let q = b.integral_as(Q_);
    let across = b.named(voltage_of(&b, q, c), VC);
    let current = ohm_current(&b, v0 - across, r);
    b.feed(q, current);
    let milli = b.convert(1e3);
    b.named(b.scaled(current, &[milli]), I);
    // Between the plates the field of the charge on them (Gauss's law, a plate's face), and
    // its flux through the gap, square on.
    let e = b.named(field_through(&b, q, eps, area), E);
    let field = along_axis::<_, _, 3>(&b, e, 2);
    let face = along_axis::<_, _, 3>(&b, area, 2);
    // The face is the field's arrow's part too, along the same axis (its zeros are no part).
    let [.., fz] = field.xs;
    let [.., az] = face.xs;
    b.join(az, fz);
    b.named(flux_through(&b, field, face), PHI);
    b.root(q);
    b.finish()
}

/// The circuit's time, RC, from the sliders alone.
fn law_time(values: &[f64]) -> Q<Second> {
    let side = SIDE.to::<Metre>();
    let c: Q<Farad> = (PERMITTIVITY * side * side / GAP.read(values).to::<Metre>()).to();
    (RESISTANCE.read(values).to::<Ohm>() * c).to()
}

/// The law's current at `t`: V₀/R·e^(−t/RC).
fn law_current(values: &[f64], t: Q<Second>) -> Q<Milliampere> {
    let fall = (-(t / law_time(values)).value()).exp();
    (VOLTS.read(values) / RESISTANCE.read(values).to::<Ohm>() * fall).to()
}

/// The displacement current measured: ε₀ times the flux's change over the last step.
static LAW: crate::law::Law = crate::law::Law::new("displacement-current");

/// Maxwell's displacement current, as a law called: the current a square metre a field
/// changing by `change` over `over` stands for, ε₀·ΔE/Δt.
pub fn displacement_density(change: Q<VoltPerMetre>, over: Q<Second>) -> Q<AmperePerSquareMetre> {
    LAW.gives((PERMITTIVITY * change / over).to())
}

fn displacement(run: &Run) -> Q<Milliampere> {
    let history = kept::<Second, VoltMetre>(run, PHI);
    let n = history.len();
    match (
        n.checked_sub(2).and_then(|k| history.get(k)),
        history.last(),
    ) {
        (Some(&a), Some(&b)) if b.0 > a.0 => (PERMITTIVITY * ((b.1 - a.1) / (b.0 - a.0))).to(),
        _ => Q::new(0.),
    }
}

/// From the start again after five times RC.
fn after(run: &mut Run) {
    if run.t() > 5. * law_time(&run.params).value() {
        run.restart();
    }
}

/// The time in the middle of the last step, where the measured change belongs.
fn mid_step(run: &Run) -> Q<Second> {
    let history = kept::<Second, VoltMetre>(run, PHI);
    let n = history.len();
    match (
        n.checked_sub(2).and_then(|k| history.get(k)),
        history.last(),
    ) {
        (Some(&a), Some(&b)) => (a.0 + b.0) / 2.,
        _ => time(run),
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let t: Q<Second> = time(run);
    let mut out = vec![
        Row::new("current in the wire", run.q(I))
            .against(law_current(&run.params, t))
            .row(),
        Row::new("time", t.to::<Microsecond>()).row(),
    ];
    // Scored once the run has kept two values of the flux to take its change from.
    let mid = mid_step(run);
    if mid < t {
        out.insert(
            1,
            Row::new("ε₀ dΦ/dt across the gap", displacement(run))
                .against(law_current(&run.params, mid))
                .row(),
        );
        // Round the gap's edge the field is as if the current crossed it: Ampère's law with
        // the displacement current, against the wire's current's field there.
        let round = EDGE.to::<Metre>() * std::f64::consts::TAU;
        let law: Q<Tesla> = (PERMEABILITY * law_current(&run.params, mid) / round).to();
        out.push(
            Row::new(
                "field round the gap's edge",
                field_round(displacement(run).to(), round).to::<Millitesla>(),
            )
            .against(law.to())
            .row(),
        );
    }
    out
}

/// The plates on the stage, seen edge on: their middle and half their height drawn.
const PLATES: [f32; 2] = [0.95, 0.5];
const HALF: f32 = 0.22;

fn draw(run: &Run, stage: &mut Stage) {
    let gap = 0.03 + 0.03 * run.q(DN).value() as f32;
    let (left, right) = (PLATES[0] - gap / 2., PLATES[0] + gap / 2.);
    let most = (VOLTS.max() / RESISTANCE.min().to::<Ohm>())
        .to::<Milliampere>()
        .value();
    let i = run.q(I).value();
    let flow = (i / most).clamp(0., 1.) as f32;
    // The wire from the battery round to each plate, glowing with the current.
    let wires = [
        vec![[0.25, 0.8], [0.25, PLATES[1]], [left, PLATES[1]]],
        vec![[0.6, 0.8], [1.3, 0.8], [1.3, PLATES[1]], [right, PLATES[1]]],
    ];
    for w in &wires {
        stage.path(w, kit::pen::LINE, kit::shade(ink::GOLD, 0.25), 1., 0.);
        if flow > 0.01 {
            kit::glow_path(stage, w, kit::pen::FINE, ink::GOLD, 0.2 + 0.6 * flow);
        }
    }
    kit::Battery {
        from: [0.25, 0.8],
        to: [0.6, 0.8],
        volts: run.q(V0).value(),
    }
    .draw(stage);
    // The plates, and the field between them as bright as it is strong.
    for x in [left, right] {
        kit::block(
            stage,
            [x - 0.008, PLATES[1] - HALF],
            [x + 0.008, PLATES[1] + HALF],
            ink::WALL,
            0.,
        );
    }
    let e = run.q(E).value();
    let top = (VOLTS.max() / GAP.min().to::<Metre>()).value();
    let bright = (e / top).clamp(0., 1.).sqrt() as f32;
    for k in 0..7 {
        let y = PLATES[1] - HALF + 2. * HALF * (k as f32 + 0.5) / 7.;
        stage.arrow(
            [left + 0.01, y],
            [right - 0.01, y],
            kit::pen::HAIR,
            ink::VIOLET,
            0.2 + 0.7 * bright,
            0.,
        );
    }
    let d = displacement(run);
    kit::readout(
        stage,
        [PLATES[0], PLATES[1] - HALF - 0.05],
        format!("ε₀ dΦ/dt = {}", crate::phys::electricity::quantity_text(d)),
        ink::VIOLET,
    );
    kit::readout(
        stage,
        [0.4, PLATES[1] - 0.05],
        format!("I = {}", crate::phys::electricity::quantity_text(run.q(I))),
        ink::GOLD,
    );
    kit::note(
        stage,
        "a capacitor charging, seen edge on: no charge crosses the gap",
    );
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let end = law_time(&values).to::<Microsecond>() * 5.;
    let most = (VOLTS.max() / RESISTANCE.min().to::<Ohm>()).to::<Milliampere>();
    let currents = kept::<Second, Milliampere>(run, I);
    Graph::<Microsecond, Milliampere>::new(
        Axis::new("time", 0., end.value()),
        Axis::new("current", 0., most.value()),
    )
    .law(move |t| law_current(&values, t.to()))
    .measured(
        "in the wire",
        Trace::Line,
        currents.into_iter().map(|(t, i)| (t.to(), i)),
        ink::GOLD,
    )
    .measured(
        "across the gap",
        Trace::Dots,
        [(mid_step(run).to(), displacement(run))],
        ink::VIOLET,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            V0.at([0.42, 0.8]),
            RK.at([0.25, 0.65]),
            I.at([0.6, PLATES[1]]),
            Q_.at([PLATES[0] - 0.05, PLATES[1] + HALF * 0.5]),
            C.at([PLATES[0], PLATES[1] + HALF + 0.04]),
            VC.at([PLATES[0] + 0.05, PLATES[1] + HALF * 0.5]),
            DN.at([PLATES[0], PLATES[1] + HALF + 0.08]),
            A.at([PLATES[0] - 0.05, PLATES[1] - HALF * 0.5]),
            EPS.at([PLATES[0] + 0.1, PLATES[1] - HALF * 0.5]),
            E.at([PLATES[0], PLATES[1]]),
            PHI.at([PLATES[0], PLATES[1] - 0.08]),
        ],
    )
}

pub static DISPLACEMENT_CURRENT_SPEC: Spec = Spec {
    h: crate::step!(1e-9),
    // A tenth of a microsecond of the circuit's time a second of the viewer's.
    pace: |_| 1e-7,
    after: Some(after),
    // The small step that fills the plates.
    spots: |_| vec![Some([PLATES[0], PLATES[1] + HALF * 0.5])],
    ..Spec::new(displacement_current_form, rows, draw, plot, places)
};

pub const DISPLACEMENT_CURRENT: crate::Lens = crate::Lens {
    scale: Some(-1),
    params: DISPLACEMENT_CURRENT_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("displacement-current", "4C", |_| {
        Box::new(Algebra::new(
            &DISPLACEMENT_CURRENT_SPEC,
            DISPLACEMENT_CURRENT_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// Before the run has kept two values of the flux across the gap there is no change to
    /// measure: ε₀ dΦ/dt was shown as 0 mA against the law's V₀/R = 10 V/1 kΩ = 10 mA at
    /// t = 0, all of it off. No row is scored until it is measured.
    #[test]
    fn the_change_is_not_scored_before_it_is_measured() {
        let m = Algebra::new(&DISPLACEMENT_CURRENT_SPEC, DISPLACEMENT_CURRENT_PARAMS);
        for r in m.observables() {
            assert!(r.off().unwrap_or(0.) <= 0.05, "{}: {:?}", r.name(), r.off());
        }
    }

    #[test]
    fn the_flux_changes_as_fast_as_the_wire_carries_charge() {
        let mut m = Algebra::new(&DISPLACEMENT_CURRENT_SPEC, DISPLACEMENT_CURRENT_PARAMS);
        m.set(&[10., 1000., 1.]);
        // Closed form: C = ε₀·0.01 m²/1 mm = 88.54 pF, RC = 88.54 ns, I = 10 mA·e^(−t/RC).
        let rc = 8.854_187_812_8e-12 * 0.01 / 1e-3 * 1e3;
        for _ in 0..60 {
            m.step(crate::dt!(1. / 60.));
            let t = m.run.t();
            let i = m.run.q(I).value();
            let want = 10. * (-t / rc).exp();
            assert!((i / want - 1.).abs() < 1e-3, "{t}: {i} {want}");
            let d = displacement(&m.run).value();
            let mid = mid_step(&m.run).value();
            let want = 10. * (-mid / rc).exp();
            assert!((d / want - 1.).abs() < 0.01, "{t}: {d} {want}");
        }
        // Without the flux nothing crosses the gap; without the capacitor's voltage the
        // current does not fall (the parts: the voltage, Ohm, Gauss, the arrows, the flux).
        let mut m = Algebra::new(&DISPLACEMENT_CURRENT_SPEC, DISPLACEMENT_CURRENT_PARAMS);
        m.switch(4, false);
        for _ in 0..30 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!(displacement(&m.run).value().abs() < 1e-9);
        let mut m = Algebra::new(&DISPLACEMENT_CURRENT_SPEC, DISPLACEMENT_CURRENT_PARAMS);
        m.switch(0, false);
        for _ in 0..30 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!((m.run.q(I).value() - 10.).abs() < 1e-9);
    }
}
