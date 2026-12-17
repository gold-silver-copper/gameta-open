//! Two square plates holding ±Q, made of their formulas: the charge spread over a plate,
//! σ = Q/A, makes the even field E = σ/ε₀ between them (Gauss's law), the field across the
//! gap is the voltage V = E·d, and what the plates hold for each volt is C = Q/V, the same
//! whatever the charge: ε₀·A/d.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::{ratio, squared};
use crate::math::vector_calculus::double_integral;
use crate::phys::constants::PERMITTIVITY;
use crate::phys::electricity::{across, field_through};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const SIDE: Slider<Centimetre> = Slider::new(0, Range::new("plate's side", 5., 30., 10.));
const GAP: Slider<Millimetre> = Slider::new(1, Range::new("gap", 0.5, 5., 1.));
const CHARGE: Slider<Nanocoulomb> = Slider::new(2, Range::new("charge on a plate", 1., 20., 5.));

pub const CAPACITANCE_PARAMS: &[Param] = &[SIDE.param, GAP.param, CHARGE.param];

/// The letters of the form, each with the unit it is read in.
const SN: Letter<Centimetre> = Letter::new("s");
const DN: Letter<Millimetre> = Letter::new("d");
/// The charge on a plate, its slider's letter as the law prints it, in nC.
const QN: Letter<Nanocoulomb> = Letter::new("Q");
const AREA: Letter<SquareMetre> = Letter::new("A");
/// The gap read on in metres.
const D: Letter<Metre> = Letter::new("d");
const EPS: Letter<FaradPerMetre> = Letter::new("ε₀");
const E: Letter<VoltPerMetre> = Letter::new("E");
const V: Letter<Volt> = Letter::new("V");
const C: Letter<Farad> = Letter::new("C");
const COULOMB: Q<Coulomb> = Q::new(1.);
const VOLT: Q<Volt> = Q::new(1.);

/// What the plates hold for each volt, C = Q/V (or, the other way, the voltage V = Q/C a
/// charge `q` makes on a capacitor `c`): a quotient of the charge.
fn per<'b, A: Per<B>, B>(q: N<'b, A>, by: N<'b, B>) -> N<'b, <A as Per<B>>::Out> {
    q / by
}

/// Capacitance's own law, as a part of another lens's form: the voltage V = Q/C across a
/// capacitor `c` holding the charge `q` (or its rate of change, for a current in), marked
/// there as this lens.
pub fn voltage_of<'b, T: Unit, A: Per<<Farad as Unit>::D>>(
    b: &'b Build<T>,
    q: N<'b, A>,
    c: N<'b, <Farad as Unit>::D>,
) -> N<'b, <A as Per<<Farad as Unit>::D>>::Out> {
    b.entry("capacitance", || {
        let v = per(q, c);
        b.mark(v, "the capacitor's voltage", 0., Some("capacitance"));
        v
    })
}

/// [`voltage_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    voltage_of(
        &b,
        b.constant::<Coulomb>(1e-9, "q"),
        b.constant::<Farad>(1e-10, "C"),
    );
    b.finish()
}

/// A = s², E = Q/(ε₀·A) (Gauss's law, the plate's face), V = E·d (the potential across the
/// gap), C = Q/V.
pub fn capacitance_form() -> Form {
    let b = Build::<Second>::new();
    let centi = b.convert(1e-2);
    let s = b.scaled(b.slider(SIDE, SN), &[centi]);
    let milli = b.convert(1e-3);
    let d = b.scaled(b.slider(GAP, DN), &[milli]);
    let nano = b.convert(1e-9);
    let q = b.scaled(b.slider(CHARGE, QN), &[nano]);
    let area = b.named(squared(&b, s), AREA);
    let eps = b.constant_as(PERMITTIVITY.value(), EPS);
    let e = b.named(field_through(&b, q, eps, area), E);
    let v = b.named(across(&b, e, d), V);
    let c = b.named(per(q, v), C);
    b.root(c);
    b.finish()
}

/// The law: ε₀·A/d, from the sliders.
fn law_capacitance(values: &[f64]) -> Q<Farad> {
    let s = SIDE.read(values).to::<Metre>();
    (PERMITTIVITY * s * s / GAP.read(values)).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let law = law_capacitance(&run.params);
    let q = CHARGE.read(&run.params).to::<Coulomb>();
    let v = run.q(V);
    // The plate's charge, its charge a square metre added over its face (σ = Q/A even over
    // it), by the double integral's own law.
    let side = run.q(SN).to::<Metre>().value();
    let sigma = (q / run.q(AREA)).to::<CoulombPerSquareMetre>().value();
    let held = COULOMB * double_integral(|_, _| sigma, [0., side], [0., side], 8);
    let mut out = vec![
        Row::new("voltage across", v).against((q / law).to()).row(),
        Row::new("field between", run.q(E)).row(),
        Row::new("charge, σ over the plate", held.to::<Nanocoulomb>())
            .against(q.to())
            .row(),
    ];
    if v.value().abs() > 0. {
        // The charge for each volt, the charge's ratio to the voltage.
        let held = Q::<Farad>::from_si(ratio(q.si(), v.si()));
        out.insert(
            1,
            Row::new("charge for each volt", held.to::<Picofarad>())
                .against(law.to())
                .row(),
        );
    }
    out
}

/// The plates on the stage: their left and right ends, and the top plate's height; the gap
/// drawn as wide as it is set, to the drawing's scale.
fn plates(run: &Run) -> (f32, f32, f32, f32) {
    let side = (SIDE.read(&run.params).value() / SIDE.max().value()) as f32;
    let half = 0.15 + 0.4 * side;
    let gap = 0.05 + 0.06 * GAP.read(&run.params).value() as f32;
    (0.75 - half, 0.75 + half, 0.5 - gap / 2., 0.5 + gap / 2.)
}

fn draw(run: &Run, stage: &mut Stage) {
    let (l, r, top, bottom) = plates(run);
    kit::block(stage, [l, top - 0.03], [r, top], ink::HOT, 0.);
    kit::block(stage, [l, bottom], [r, bottom + 0.03], ink::COOL, 0.);
    // As many signs as the charge, spread along each plate.
    let q = CHARGE.read(&run.params).value();
    let n = (q.round() as usize).clamp(1, 20);
    for k in 0..n {
        let x = l + (r - l) * (k as f32 + 0.5) / n as f32;
        kit::sign(stage, [x, top - 0.045], 0.016, true, ink::HOT);
        kit::sign(stage, [x, bottom + 0.045], 0.016, false, ink::COOL);
    }
    // The even field between, from + to −, as bright as it is strong.
    let e = run.q(E).value();
    let most = (CHARGE.max().to::<Coulomb>()
        / (PERMITTIVITY * SIDE.min().to::<Metre>() * SIDE.min().to::<Metre>()))
    .value();
    if e > 0. {
        let alpha = 0.3 + 0.6 * (e / most).sqrt() as f32;
        for k in 0..9 {
            let x = l + (r - l) * (k as f32 + 0.5) / 9.;
            stage.arrow(
                [x, top + 0.005],
                [x, bottom - 0.005],
                kit::pen::HAIR,
                ink::VIOLET,
                alpha,
                0.,
            );
        }
    }
    let full = crate::phys::nice(run.q(V).value().max(1e-9) * 1.2);
    let law =
        (CHARGE.read(&run.params).to::<Coulomb>() / law_capacitance(&run.params)).to::<Volt>();
    let meter = kit::Dial::of(
        ([1.4, 0.5], 0.1),
        VOLT * full,
        run.q(V),
        Some(law),
        ink::GOLD,
    )
    .named("V");
    for y in [top - 0.015, bottom + 0.015] {
        stage.line(
            [r, y],
            [meter.at[0] - 0.1, meter.at[1]],
            kit::pen::HAIR,
            ink::DIM,
            0.8,
            0.,
        );
    }
    meter.draw(stage);
    kit::readout(
        stage,
        [0.75, 0.86],
        format!("C = Q/V = {}", super::quantity_text(run.q(C))),
        ink::GOLD,
    );
    kit::note(
        stage,
        "two plates holding equal and opposite charges, side on",
    );
}

fn plot(run: &Run) -> Plot {
    // The voltage against the charge: a straight line whose slope is 1/C.
    let law = law_capacitance(&run.params);
    let top = (CHARGE.max().to::<Coulomb>() / law).to::<Volt>().value();
    Graph::<Nanocoulomb, Volt>::new(
        Axis::new("charge on a plate", 0., 20.),
        Axis::new("voltage across", 0., top * 1.05),
    )
    .law(move |q| (q.to::<Coulomb>() / law).to())
    .measured("now", Trace::Dots, [(run.q(QN), run.q(V))], ink::GOLD)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (l, r, top, bottom) = plates(run);
    let mid = (top + bottom) / 2.;
    algebra::places(
        run,
        &[
            QN.at([l + 0.05, top - 0.08]),
            AREA.at([(l + r) / 2., top - 0.08]),
            E.at([(l + r) / 2., mid]),
            D.at([l - 0.04, mid]),
            V.at([1.4, 0.5]),
            C.at([0.75, 0.86]),
            EPS.at([r + 0.05, mid]),
        ],
    )
}

pub static CAPACITANCE_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(capacitance_form, rows, draw, plot, places)
};

pub const CAPACITANCE: crate::Lens = crate::Lens {
    scale: Some(-2),
    formula: Some("capacitance"),
    params: CAPACITANCE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("capacitance", "4C", |_| {
        Box::new(Algebra::new(&CAPACITANCE_SPEC, CAPACITANCE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn what_the_plates_hold_a_volt_is_epsilon_a_over_d_whatever_the_charge() {
        let mut m = Algebra::new(&CAPACITANCE_SPEC, CAPACITANCE_PARAMS);
        for (s, d, q) in [(10., 1., 5.), (10., 1., 15.), (20., 3., 5.)] {
            m.set(&[s, d, q]);
            m.step(crate::dt!(1. / 60.));
            // Closed form: ε₀ s²/d, and V = Q/C.
            let c = 8.854_187_812_8e-12 * (s / 100.) * (s / 100.) / (d / 1000.);
            assert!((m.run.q(C).value() / c - 1.).abs() < 1e-9);
            assert!((m.run.q(V).value() / (q * 1e-9 / c) - 1.).abs() < 1e-9);
        }
        // 10 cm plates 1 mm apart: 88.5 pF.
        m.set(&[10., 1., 5.]);
        m.step(crate::dt!(1. / 60.));
        assert!((m.run.q(C).value() * 1e12 - 88.54).abs() < 0.01);
        // Without Gauss's field, or without the field across the gap, no voltage.
        for part in [1, 2] {
            let mut m = Algebra::new(&CAPACITANCE_SPEC, CAPACITANCE_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            assert_eq!(m.run.q(V).value(), 0.);
        }
    }
}
