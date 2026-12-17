//! A probe carried in toward a charge, made of its formulas: the charge's field is
//! E = k·Q/r², and the potential the probe climbs is that field added up along its way,
//! ΔV = −∫E·dl, step by step, against k·Q·(1/r − 1/r₀).

use crate::algebra::Vector;
use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::vector_calculus::{along_path, gradient_at, potential_at};
use crate::phys::electricity::{field_along, push_in};
use crate::phys::energy::stored_against;
use crate::phys::kinematics::measure::kept;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const CHARGE: Slider<Nanocoulomb> = Slider::new(0, Range::new("charge", -20., 20., 10.));
const FROM: Slider<Centimetre> = Slider::new(1, Range::new("probe starts at", 10., 50., 40.));

pub const ELECTRIC_POTENTIAL_PARAMS: &[Param] = &[CHARGE.param, FROM.param];

/// Where the probe stops, and how long it takes to come in.
const END: Q<Centimetre> = Q::new(2.);
const SWEEP: Q<Second> = Q::new(6.);

/// The letters of the form, each with the unit it is read in.
const QN: Letter<Nanocoulomb> = Letter::new("q");
const R0: Letter<Centimetre> = Letter::new("r₀");
const V: Letter<MetrePerSecond> = Letter::new("v");
const R: Letter<Metre> = Letter::new("r");
const E: Letter<VoltPerMetre> = Letter::new("E");
const EDL: Letter<VoltPerSecond> = Letter::new("−E·dl/dt");
/// A test charge carried in with the probe, and the energy it keeps.
const TEST: Q<Nanocoulomb> = Q::new(1.);
const QT: Letter<Coulomb> = Letter::new("q test");
const UT: Letter<Joule> = Letter::new("U test");
const VOLT: Q<Volt> = Q::new(1.);
const VOLT_A_METRE: Q<VoltPerMetre> = Q::new(1.);
const DV: Letter<Volt> = Letter::new("ΔV");
/// Coulomb's constant, as the field's law names it.
const K: Letter<NewtonMetreSquaredPerCoulombSquared> = Letter::new("k");

type Ed = <VoltPerMetre as Unit>::D;

/// The potential climbed going the way `dl` (a stretch, or each second's, a velocity) through
/// the field `e`: −E·dl, the field along the path (the line integral's own integrand) against
/// the way.
fn climbed<'b, T: Unit, D, const K: usize>(
    b: &'b Build<T>,
    e: Vector<'b, Ed, K>,
    dl: Vector<'b, D, K>,
) -> N<'b, <Ed as Times<D>>::Out>
where
    Ed: Times<D>,
{
    -along_path(b, e, dl)
}

/// The potential's own law, as a part of another lens's form: the potential climbed against
/// the even field `e` across the stretch `dl` (V = E·d), marked there as this lens.
pub fn across<'b, T: Unit>(
    b: &'b Build<T>,
    e: N<'b, Ed>,
    dl: N<'b, <Metre as Unit>::D>,
) -> N<'b, <Volt as Unit>::D> {
    b.entry("electric-potential", || {
        // The field along x, the way across it against the field.
        let v = climbed(
            b,
            Vector::new(b, [e, b.zero()]),
            Vector::new(b, [-dl, b.zero()]),
        );
        b.mark(
            v,
            "the field across the gap",
            0.,
            Some("electric-potential"),
        );
        v
    })
}

/// [`across`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    across(&b, b.constant_as(100., E), b.constant::<Metre>(0.01, "d"));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("electric-potential");

/// The potential's own law, as a law called: the potential climbed against the field `e`
/// over the stretch `dl` along it, E·dl.
pub fn climbed_by(e: Q<VoltPerMetre>, dl: Q<Metre>) -> Q<Volt> {
    LAW.gives((e * dl).to())
}

/// The potential's own law, as a law called: the even field a steady fall of potential
/// `drop` across the distance `over` makes, E = ΔV/d.
pub fn field_of_drop(drop: Q<Volt>, over: Q<Metre>) -> Q<VoltPerMetre> {
    LAW.gives((drop / over).to())
}

/// r = ∫ −v dt from r₀, E = k·Q/r², ΔV = ∫ E·v dt (the field against the way, so the climb).
pub fn electric_potential_form() -> Form {
    let b = Build::<Second>::new();
    let nano = b.convert(1e-9);
    let q = b.scaled(b.slider(CHARGE, QN), &[nano]);
    let centi = b.convert(1e-2);
    let r0 = b.scaled(b.slider(FROM, R0), &[centi]);
    let end = b.constant::<Metre>(END.to::<Metre>().value(), "r end");
    b.hush(end);
    let sweep = b.constant::<Second>(SWEEP.value(), "sweep");
    b.hush(sweep);
    let v = b.named((r0 - end) / sweep, V);
    let r = b.integral::<Metre>(Some(r0));
    b.named(r, R);
    b.feed(r, -v);
    // The charge's field at the probe, along the line out from it (the probe's one way).
    let e = b.named(field_along(&b, q, r), E);
    let field = Vector::new(&b, [e]);
    // The probe goes in against the field's outward pull: each second it climbs −E·v.
    let inward = Vector::new(&b, [-v]);
    let climb = b.named(climbed(&b, field, inward), EDL);
    let dv = b.integral_as(DV);
    b.feed(dv, climb);
    // A test charge carried in with it: the field's push on it, and the energy it keeps
    // against that push.
    let test = b.constant_as(TEST.to::<Coulomb>().value(), QT);
    let push = Vector::new(&b, [push_in(&b, test, e)]);
    b.named(stored_against(&b, push, inward), UT);
    b.root(dv);
    b.finish()
}

/// The law's rise from the start to `r`: k·Q·(1/r − 1/r₀), from the sliders.
fn law_rise(values: &[f64], r: Q<Metre>) -> Q<Volt> {
    let q = CHARGE.read(values).to::<Coulomb>();
    let r0 = FROM.read(values).to::<Metre>();
    let one: Q<Pure> = Q::new(1.);
    (crate::phys::constants::COULOMB * q * (one / r - one / r0)).to()
}

/// From the start again once the probe is in.
fn after(run: &mut Run) {
    if run.t() > SWEEP.value() {
        run.restart();
    }
}

/// The charge's potential k·Q/r at `p` (m), the law apart.
fn coulomb_potential(values: &[f64], p: [f64; 2]) -> f64 {
    let q = CHARGE.read(values).to::<Coulomb>().value();
    crate::phys::constants::COULOMB.value() * q / (p[0] * p[0] + p[1] * p[1]).sqrt().max(1e-9)
}

fn rows(run: &Run) -> Vec<Observable> {
    let r = run.q(R);
    let rise = law_rise(&run.params, r);
    let k = crate::phys::constants::COULOMB.value();
    let q = CHARGE.read(&run.params).to::<Coulomb>().value();
    let r0 = FROM.read(&run.params).to::<Metre>().value();
    // The field's potential at the probe taken 0 where it started, by the potential's own law.
    let field = |p: [f64; 2]| {
        let d2 = (p[0] * p[0] + p[1] * p[1]).max(1e-18);
        let e = k * q / (d2 * d2.sqrt());
        [e * p[0], e * p[1]]
    };
    let by_potential = potential_at(field, [r0, 0.], [r.value(), 0.], 64);
    // The field as the potential's slope, down it: −∇V, by the gradient's own law.
    let [slope, _] = gradient_at(|p| coulomb_potential(&run.params, p), [r.value(), 0.]);
    vec![
        Row::new("potential climbed", run.q(DV)).against(rise).row(),
        Row::new("the field's potential, from the start", VOLT * by_potential)
            .against(run.q(DV))
            .row(),
        Row::new("down the potential's slope", VOLT_A_METRE * -slope)
            .against(run.q(E))
            .row(),
        Row::new("energy a 1 nC probe keeps", run.q(UT))
            .against((rise * TEST.to::<Coulomb>()).to())
            .row(),
        Row::new("probe from the charge", r.to::<Centimetre>()).row(),
        Row::new("field at the probe", run.q(E)).row(),
    ]
}

/// The charge on the stage, and stage units a metre.
const CHARGE_AT: [f32; 2] = [0.2, 0.5];
const SCALE: f32 = 2.4;

fn draw(run: &Run, stage: &mut Stage) {
    let q = run.q(QN).value();
    let c = if q >= 0. { ink::HOT } else { ink::COOL };
    // Circles of equal potential, a tenth of the potential at 2 cm apart: their radii from
    // the law V = k·Q/r.
    let top =
        (crate::phys::constants::COULOMB.value() * q * 1e-9 / END.to::<Metre>().value()).abs();
    for n in 1..=10 {
        let v = top * f64::from(n) / 10.;
        let radius = (crate::phys::constants::COULOMB.value() * (q * 1e-9).abs() / v.max(1e-12))
            as f32
            * SCALE;
        if radius < 1.5 {
            stage.ring(CHARGE_AT, radius, kit::pen::HAIR, ink::VIOLET, 0.35, 0.);
        }
    }
    kit::ball(stage, CHARGE_AT, 0.035, c, 0.4);
    if q != 0. {
        kit::sign(stage, CHARGE_AT, 0.024, q > 0., ink::INK);
    }
    kit::readout(
        stage,
        [CHARGE_AT[0], CHARGE_AT[1] + 0.08],
        super::quantity_text(run.q(QN)),
        c,
    );
    // The probe's way in, and the probe where the form has it.
    let r0 = FROM.read(&run.params).to::<Metre>().value() as f32;
    let r = run.q(R).value() as f32;
    let start = [CHARGE_AT[0] + r0 * SCALE, CHARGE_AT[1]];
    let at = [CHARGE_AT[0] + r * SCALE, CHARGE_AT[1]];
    stage.line(
        start,
        [CHARGE_AT[0] + 0.05, CHARGE_AT[1]],
        kit::pen::HAIR,
        ink::DIM,
        0.8,
        0.,
    );
    stage.disc(start, 0.006, ink::DIM, 1., 0.);
    kit::ball(stage, at, 0.015, ink::GOLD, 0.5);
    let full = crate::phys::nice(law_rise(&run.params, END.to()).value().abs().max(1e-9));
    kit::Dial {
        at: [1.2, 0.3],
        radius: 0.12,
        min: -full,
        max: full,
        value: run.q(DV).value(),
        law: Some(law_rise(&run.params, run.q(R)).value()),
        unit: measure::<Volt>(),
        color: ink::GOLD,
        name: "ΔV",
        below: true,
    }
    .draw(stage);
    kit::note(
        stage,
        "a probe carried in toward a charge; violet: equal potential",
    );
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let r0 = FROM.read(&values);
    let top = law_rise(&values, END.to()).value().abs().max(1e-9);
    let rs = kept::<Second, Metre>(run, R);
    let vs = kept::<Second, Volt>(run, DV);
    Graph::<Centimetre, Volt>::new(
        Axis::new("probe from the charge", 0., r0.value()),
        Axis::new("potential climbed", -top * 1.1, top * 1.1),
    )
    .law(move |r| law_rise(&values, r.max(END).to()))
    .measured(
        "climbed",
        Trace::Line,
        rs.iter().zip(&vs).map(|(r, v)| (r.1.to(), v.1)),
        ink::GOLD,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let r = run.q(R).value() as f32;
    let at = [CHARGE_AT[0] + r * SCALE, CHARGE_AT[1]];
    algebra::places(
        run,
        &[
            QN.at([CHARGE_AT[0], CHARGE_AT[1] - 0.07]),
            K.at([CHARGE_AT[0], CHARGE_AT[1] + 0.15]),
            R.at([(CHARGE_AT[0] + at[0]) / 2., at[1] + 0.04]),
            E.at([at[0], at[1] - 0.05]),
            V.at([at[0] + 0.05, at[1] + 0.04]),
            EDL.at([at[0] + 0.05, at[1] - 0.05]),
            DV.at([1.2, 0.3]),
        ],
    )
}

/// The small step where the probe moves.
fn spots(run: &Run) -> Vec<Option<[f32; 2]>> {
    let r = run.q(R).value() as f32;
    vec![Some([CHARGE_AT[0] + r * SCALE, CHARGE_AT[1]])]
}

pub static ELECTRIC_POTENTIAL_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    spots,
    ..Spec::new(electric_potential_form, rows, draw, plot, places)
};

pub const ELECTRIC_POTENTIAL: crate::Lens = crate::Lens {
    scale: Some(-1),
    params: ELECTRIC_POTENTIAL_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Carry it in again"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("electric-potential", "4C", |_| {
        Box::new(Algebra::new(
            &ELECTRIC_POTENTIAL_SPEC,
            ELECTRIC_POTENTIAL_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_field_added_up_along_the_way_is_k_q_over_r_climbed() {
        for (q, r0) in [(10., 40.), (-15., 25.)] {
            let mut m = Algebra::new(&ELECTRIC_POTENTIAL_SPEC, ELECTRIC_POTENTIAL_PARAMS);
            m.set(&[q, r0]);
            for _ in 0..330 {
                m.step(crate::dt!(1. / 60.));
                let r = m.run.q(R).value();
                // Closed form: k Q (1/r − 1/r₀).
                let want = 8.987_551_786_2e9 * q * 1e-9 * (1. / r - 100. / r0);
                let dv = m.run.q(DV).value();
                assert!(
                    (dv - want).abs() < 1e-3 * want.abs().max(1.),
                    "{r} {dv} {want}"
                );
            }
        }
        // Without the field, or without adding it along the way, nothing is climbed.
        for part in [0, 1] {
            let mut m = Algebra::new(&ELECTRIC_POTENTIAL_SPEC, ELECTRIC_POTENTIAL_PARAMS);
            m.switch(part, false);
            for _ in 0..120 {
                m.step(crate::dt!(1. / 60.));
            }
            assert!(m.run.q(DV).value().abs() < 1e-12);
            assert!(law_rise(&m.run.params, m.run.q(R)).value() > 10.);
        }
    }
}
