//! A capacitor filled with an insulator, made of its formulas: the plates' field turns the
//! insulator's molecules into dipoles, whose ends make a bound charge σb = σ·(1 − 1/κ) on its
//! faces against the plates'; the field left is E = (σ − σb)/ε₀, the voltage V = E·d, and the
//! capacitor holds κ times as much for each volt as it would empty.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::ratio_of;
use crate::phys::constants::PERMITTIVITY;
use crate::phys::electricity::{across, field_through, moment_of, voltage_of};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const KAPPA: Slider<Pure> = Slider::new(0, Range::new("dielectric constant κ", 1., 10., 4.));
const GAP: Slider<Millimetre> = Slider::new(1, Range::new("gap", 0.5, 5., 1.));
const CHARGE: Slider<Nanocoulomb> = Slider::new(2, Range::new("charge on a plate", 1., 20., 5.));

pub const DIELECTRICS_PARAMS: &[Param] = &[KAPPA.param, GAP.param, CHARGE.param];

/// The plates' side.
const SIDE: Q<Centimetre> = Q::new(10.);

/// The letters of the form, each with the unit it is read in.
const K: Letter<Pure> = Letter::new("κ");
const DN: Letter<Millimetre> = Letter::new("d");
/// The charge on a plate, its slider's letter as the law prints it, in nC.
const QN: Letter<Nanocoulomb> = Letter::new("Q_0");
const AREA: Letter<SquareMetre> = Letter::new("A");
/// The gap read on in metres.
const D: Letter<Metre> = Letter::new("d");
const EPS: Letter<FaradPerMetre> = Letter::new("ε₀");
const SIGMA: Letter<CoulombPerSquareMetre> = Letter::new("σ");
const BOUND: Letter<CoulombPerSquareMetre> = Letter::new("σb");
const E: Letter<VoltPerMetre> = Letter::new("E");
const V: Letter<Volt> = Letter::new("V");
const C: Letter<Farad> = Letter::new("C");
const C0: Letter<Farad> = Letter::new("C_0");
const V0: Letter<Volt> = Letter::new("V_0");

/// σ = Q/A; the slab of insulator a dipole of moment p = Q·(1 − 1/κ)·d (its faces' bound
/// charge the gap apart), whose moment for each cubic metre is its faces' bound charge for
/// each square metre, σb = p/(A·d). The empty plates' voltage V₀ = Q/C₀ (C₀ = ε₀·A/d), less
/// what the bound charge's own field σb·A/(ε₀·A) (Gauss's law) drops across the gap, is the
/// voltage V; E = V/d, C = Q/V.
pub fn dielectrics_form() -> Form {
    let b = Build::<Second>::new();
    let kappa = b.slider(KAPPA, K);
    let milli = b.convert(1e-3);
    let d = b.scaled(b.slider(GAP, DN), &[milli]);
    let nano = b.convert(1e-9);
    let q = b.scaled(b.slider(CHARGE, QN), &[nano]);
    let side = SIDE.to::<Metre>().value();
    let area = b.constant_as(side * side, AREA);
    let eps = b.constant_as(PERMITTIVITY.value(), EPS);
    b.named(q / area, SIGMA);
    let one = b.number(1.);
    // What of the plates' charge the insulator's dipoles leave: one for each κ.
    let left = ratio_of(&b, one, kappa);
    let moment = moment_of(&b, b.mul(q, one - left), d);
    let bound = b.named(moment / b.mul(area, d), BOUND);
    // The same plates with nothing between: ε₀·A/d, and its voltage for the same charge.
    let c0 = b.named(b.mul(eps, area) / d, C0);
    let v0 = b.named(voltage_of(&b, q, c0), V0);
    let back = field_through(&b, b.mul(bound, area), eps, area);
    let v = b.named(v0 - across(&b, back, d), V);
    b.named(v / d, E);
    let c = b.named(q / v, C);
    b.root(c);
    b.finish()
}

/// The law: κ·ε₀·A/d, from the sliders.
fn law_capacitance(values: &[f64]) -> Q<Farad> {
    let s = SIDE.to::<Metre>();
    (PERMITTIVITY * s * s / GAP.read(values) * KAPPA.read(values).value()).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let law = law_capacitance(&run.params);
    let q = CHARGE.read(&run.params).to::<Coulomb>();
    let v = run.q(V);
    let mut out = vec![
        Row::new("voltage across", v).against((q / law).to()).row(),
        Row::new("bound charge on its faces", run.q(BOUND)).row(),
        Row::new("the same plates, empty", run.q(C0)).row(),
        Row::new("field inside", run.q(E)).row(),
    ];
    if v.value().abs() > 0. {
        out.insert(
            1,
            Row::new("charge for each volt", run.q(C).to::<Picofarad>())
                .against(law.to())
                .row(),
        );
    }
    out
}

/// The plates: left and right ends, the top plate's foot and the bottom plate's head.
fn plates(run: &Run) -> (f32, f32, f32, f32) {
    let gap = 0.12 + 0.07 * GAP.read(&run.params).value() as f32;
    (0.3, 1.2, 0.5 - gap / 2., 0.5 + gap / 2.)
}

fn draw(run: &Run, stage: &mut Stage) {
    let (l, r, top, bottom) = plates(run);
    kit::block(stage, [l, top - 0.03], [r, top], ink::HOT, 0.);
    kit::block(stage, [l, bottom], [r, bottom + 0.03], ink::COOL, 0.);
    let kappa = run.q(K).value();
    // The insulator between, its molecules drawn as dipoles turned along the field as far as
    // the bound charge they make is of the plates' (none when κ is 1).
    let share = (run.q(BOUND) / run.q(SIGMA).max(Q::new(1e-30))).value() as f32;
    kit::wash(
        stage,
        [l, top + 0.004],
        [r, bottom - 0.004],
        ink::GREEN,
        0.12 + 0.03 * kappa as f32,
    );
    let (cols, rows) = (12, 3);
    for i in 0..cols {
        for j in 0..rows {
            let c = [
                l + (r - l) * (i as f32 + 0.5) / cols as f32,
                top + (bottom - top) * (j as f32 + 0.5) / rows as f32,
            ];
            let tilt = (1. - share) * if (i + j) % 2 == 0 { 1.1 } else { -0.9 };
            let (dx, dy) = (0.016 * tilt.sin(), 0.016 * tilt.cos());
            // The negative end toward the positive plate above.
            stage.disc([c[0] - dx, c[1] - dy], 0.006, ink::COOL, 0.8, 0.);
            stage.disc([c[0] + dx, c[1] + dy], 0.006, ink::HOT, 0.8, 0.);
        }
    }
    // The plates' free charge, and the bound charge on the insulator's faces against them.
    let q = CHARGE.read(&run.params).value();
    let n = (q.round() as usize).clamp(1, 20);
    let nb = ((n as f32) * share).round() as usize;
    for k in 0..n {
        let x = l + (r - l) * (k as f32 + 0.5) / n as f32;
        kit::sign(stage, [x, top - 0.045], 0.016, true, ink::HOT);
        kit::sign(stage, [x, bottom + 0.045], 0.016, false, ink::COOL);
    }
    for k in 0..nb {
        let x = l + (r - l) * (k as f32 + 0.5) / nb.max(1) as f32;
        kit::sign(stage, [x, top + 0.014], 0.012, false, ink::COOL);
        kit::sign(stage, [x, bottom - 0.014], 0.012, true, ink::HOT);
    }
    kit::readout(
        stage,
        [1.4, 0.4],
        format!("V = {}", super::quantity_text(run.q(V))),
        ink::GOLD,
    );
    kit::readout(
        stage,
        [1.4, 0.6],
        format!("C = {}", super::quantity_text(run.q(C))),
        ink::GOLD,
    );
    kit::note(
        stage,
        "a capacitor filled with an insulator; small signs: the bound charge on its faces",
    );
}

fn plot(run: &Run) -> Plot {
    // What it holds for each volt against κ: a straight line through the empty capacitor's.
    let values = run.params.clone();
    let empty = law_capacitance(&values) / KAPPA.read(&values).value();
    let top = (empty * 10.).value();
    Graph::<Pure, Farad>::new(
        Axis::new("dielectric constant κ", 1., 10.),
        Axis::new("charge for each volt", 0., top * 1.05),
    )
    .law(move |k| empty * k.value())
    .measured("now", Trace::Dots, [(run.q(K), run.q(C))], ink::GOLD)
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
            SIGMA.at([r - 0.1, top - 0.08]),
            BOUND.at([r - 0.1, top + 0.04]),
            K.at([l + 0.1, mid]),
            E.at([(l + r) / 2., mid]),
            D.at([l - 0.04, mid]),
            V.at([1.4, 0.4]),
            C.at([1.4, 0.6]),
        ],
    )
}

pub static DIELECTRICS_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(dielectrics_form, rows, draw, plot, places)
};

pub const DIELECTRICS: crate::Lens = crate::Lens {
    scale: Some(-2),
    formula: Some("dielectric-constant"),
    params: DIELECTRICS_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("dielectrics", "4C", |_| {
        Box::new(Algebra::new(&DIELECTRICS_SPEC, DIELECTRICS_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_filled_capacitor_holds_kappa_times_as_much() {
        let mut m = Algebra::new(&DIELECTRICS_SPEC, DIELECTRICS_PARAMS);
        for (k, d, q) in [(1., 1., 5.), (4., 1., 5.), (7.5, 2., 12.)] {
            m.set(&[k, d, q]);
            m.step(crate::dt!(1. / 60.));
            // Closed form: κ ε₀ A/d with A = (10 cm)², and V = Q/C.
            let c = k * 8.854_187_812_8e-12 * 0.01 / (d / 1000.);
            assert!((m.run.q(C).value() / c - 1.).abs() < 1e-9, "{k}");
            assert!((m.run.q(V).value() / (q * 1e-9 / c) - 1.).abs() < 1e-9);
        }
        // Without the dipoles (the part after the ratio) the field is the empty capacitor's: κ
        // times the voltage.
        let mut m = Algebra::new(&DIELECTRICS_SPEC, DIELECTRICS_PARAMS);
        m.switch(1, false);
        m.step(crate::dt!(1. / 60.));
        let law = (CHARGE.start().to::<Coulomb>() / law_capacitance(&m.run.params)).value();
        assert!((m.run.q(V).value() / law - 4.).abs() < 1e-9);
    }
}
