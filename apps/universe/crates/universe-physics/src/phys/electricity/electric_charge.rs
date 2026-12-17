//! A rod rubbed with a cloth, made of its formulas: electrons move one by one from the cloth
//! to the rod, n = ∫ rate dt while the rubbing lasts, N = ⌊n⌋ whole electrons; the rod's
//! charge is −N·e, the cloth's what it had before plus N·e, and together they are what the
//! cloth had before.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::{count_of, negative_of, plus_in, quotient_of};
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::kinematics::quantity_of;
use crate::units::count::Electrons;
use crate::units::*;
use crate::{Axis, Count, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const RATE: Slider<PerSecond> = Slider::new(0, Range::new("electrons moved a second", 1., 10., 3.));
const RUBBED: Slider<Electrons> =
    Slider::new(1, Range::new("electrons rubbed off", 4., 40., 20.).whole());
const BEFORE: Slider<ElementaryCharge> = Slider::new(
    2,
    Range::new("cloth's charge before", -10., 10., 5.).whole(),
);

pub const ELECTRIC_CHARGE_PARAMS: &[Param] = &[RATE.param, RUBBED.param, BEFORE.param];

/// The letters of the form, each with the unit it is read in.
const RATE_L: Letter<PerSecond> = Letter::new("rate");
const LIMIT: Letter<Electrons> = Letter::new("rubbed off");
const RUBBING: Letter<Pure> = Letter::new("rubbing");
const MOVED: Letter<PerSecond> = Letter::new("dn/dt");
const N_HOPS: Letter<Electrons> = Letter::new("n");
const N: Letter<Electrons> = Letter::new("N");
const E: Letter<ElementaryCharge> = Letter::new("e");
const BEFORE_L: Letter<ElementaryCharge> = Letter::new("q₀");
const TAKEN: Letter<Electrons> = Letter::new("−N");
const ROD: Letter<ElementaryCharge> = Letter::new("q rod");
const CLOTH: Letter<ElementaryCharge> = Letter::new("q cloth");
const TOTAL: Letter<ElementaryCharge> = Letter::new("q rod + q cloth");

type Cd = <Coulomb as Unit>::D;

/// Charge comes in whole electrons: `n` of them carry n·e, a number times the unit e (a
/// quantity's own law).
fn carried_by<'b, T: Unit>(b: &'b Build<T>, n: N<'b, One>, e: N<'b, Cd>) -> N<'b, Cd> {
    quantity_of(b, n, e)
}

/// Electric charge's own law, as a part of another lens's form: the charge `n` electrons
/// carry, n·e with `e` the charge of each, marked there as this lens.
pub fn charge_of<'b, T: Unit>(b: &'b Build<T>, n: N<'b, One>, e: N<'b, Cd>) -> N<'b, Cd> {
    b.entry("electric-charge", || {
        let q = carried_by(b, n, e);
        b.mark(q, "each electron's charge", 0., Some("electric-charge"));
        q
    })
}

/// [`charge_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    charge_of(&b, b.number(3.), b.constant_as(1., E));
    b.finish()
}

/// n = ∫ rate·[n < rubbed off] dt, N = ⌊n⌋ (the whole times one goes into n, by division's
/// own law) counted one by one, q rod = (−N)·e (the negative by its own law), q cloth = q₀ +
/// N·e, and their sum (each sum by addition's own law).
pub fn electric_charge_form() -> Form {
    let b = Build::<Second>::new();
    let rate = b.slider(RATE, RATE_L);
    let limit = b.slider(RUBBED, LIMIT);
    let n = b.integral_as(N_HOPS);
    let rubbing = b.named(b.less(n, limit), RUBBING);
    let moved = b.named(b.mul(rate, rubbing), MOVED);
    b.feed(n, moved);
    let moved = quotient_of(&b, n, b.number(1.));
    let whole = b.named(count_of(&b, moved), N);
    let e = b.constant_as(1., E);
    // The rod gains what the cloth loses: its count of electrons taken with a minus sign,
    // a negative number; without negatives there is none to write it with.
    let taken = b.named(negative_of(&b, whole), TAKEN);
    let rod = b.named(carried_by(&b, taken, e), ROD);
    let gained = carried_by(&b, whole, e);
    b.join(gained, rod);
    let before = b.slider(BEFORE, BEFORE_L);
    let cloth = b.named(plus_in(&b, before, gained), CLOTH);
    // The second sum is addition's law used again: taken away with the first.
    let total = b.named(plus_in(&b, rod, cloth), TOTAL);
    b.join(total, cloth);
    b.root(whole);
    b.finish()
}

/// One elementary charge: the unit a count of electrons is read in as charge.
const ONE_E: Q<ElementaryCharge> = Q::new(1.);

/// Whole electrons moved by time `t` at the rate and limit set, ⌊rate·t⌋ but no more than
/// were rubbed off, as their charge: the law the rows are held to.
fn moved_by(run: &Run, t: Q<Second>) -> Q<ElementaryCharge> {
    let n: Q<Pure> = (RATE.read(&run.params) * t).to();
    ONE_E * n.value().min(RUBBED.read(&run.params).value()).floor()
}

fn rows(run: &Run) -> Vec<Observable> {
    let q = moved_by(run, time(run));
    let before = BEFORE.read(&run.params);
    vec![
        Row::new("charge on the rod", run.q(ROD)).against(-q).row(),
        Row::new("charge on the cloth", run.q(CLOTH))
            .against(before + q)
            .row(),
        Row::new("both together", run.q(TOTAL))
            .against(before)
            .row(),
        Count::new(
            "electrons moved",
            run.q(N).value().max(0.) as u64,
            "electrons",
        )
        .row(),
    ]
}

/// The rod (across the top), the cloth below it, and where the electron in flight is.
const ROD_AT: ([f32; 2], [f32; 2]) = ([0.3, 0.26], [1.3, 0.34]);
const CLOTH_AT: ([f32; 2], [f32; 2]) = ([0.4, 0.6], [1.2, 0.8]);

/// The k-th of `n` signs along a body from `min` to `max`, in rows.
fn slot(k: usize, n: usize, min: [f32; 2], max: [f32; 2]) -> [f32; 2] {
    let per = n.div_ceil(2).max(1);
    let (row, col) = (k / per, k % per);
    let w = max[0] - min[0];
    let rows = if n > per { 2. } else { 1. };
    [
        min[0] + (col as f32 + 0.5) * w / per as f32,
        min[1] + (row as f32 + 0.5) * (max[1] - min[1]) / rows,
    ]
}

fn draw(run: &Run, stage: &mut Stage) {
    let whole = run.q(N).value().max(0.) as usize;
    let gone = run.q(N_HOPS).value() - whole as f64;
    let rod = run.q(ROD).value();
    let cloth = run.q(CLOTH).value();
    kit::block(stage, ROD_AT.0, ROD_AT.1, ink::COOL, 0.);
    kit::wash(stage, CLOTH_AT.0, CLOTH_AT.1, ink::WARM, 0.35);
    kit::outline(
        stage,
        CLOTH_AT.0,
        CLOTH_AT.1,
        kit::pen::HAIR,
        ink::WARM,
        0.8,
    );
    // One sign for each whole electron's worth of charge on each, its sign the charge's as
    // the form has it.
    for (q, at) in [(rod, ROD_AT), (cloth, CLOTH_AT)] {
        let n = q.abs().round() as usize;
        for k in 0..n.min(60) {
            kit::sign(stage, slot(k, n, at.0, at.1), 0.02, q > 0., ink::INK);
        }
    }
    // The electron on its way, as far across as the count has gone past the last whole one.
    let rubbing = run.q(RUBBING).value() > 0.5;
    if rubbing {
        let from = slot(whole, whole + 1, CLOTH_AT.0, CLOTH_AT.1);
        let to = slot(whole, whole + 1, ROD_AT.0, ROD_AT.1);
        let f = gone as f32;
        let at = [
            from[0] + (to[0] - from[0]) * f,
            from[1] + (to[1] - from[1]) * f,
        ];
        kit::ball(stage, at, 0.012, ink::GOLD, 0.6);
    }
    kit::readout(
        stage,
        [1.4, 0.3],
        super::quantity_text(run.q(ROD)),
        ink::COOL,
    );
    kit::readout(
        stage,
        [1.3, 0.7],
        format!("+{}", super::quantity_text(run.q(CLOTH))),
        ink::WARM,
    );
    kit::note(
        stage,
        format!("{whole} electrons moved from the cloth to the rod"),
    );
}

fn plot(run: &Run) -> Plot {
    let limit = RUBBED.read(&run.params).value();
    let end = (limit / RATE.read(&run.params).value() * 1.3).max(1.);
    let rod = kept::<Second, ElementaryCharge>(run, ROD);
    Graph::<Second, ElementaryCharge>::new(
        Axis::new("time", 0., end),
        Axis::new("charge on the rod", -limit * 1.1, 0.),
    )
    .law(|t| -moved_by(run, t))
    .measured("the rod", Trace::Line, rod, ink::COOL)
    .done()
}

/// Each formula where it is at work: the count and the rate between the cloth and the rod,
/// each body's charge on it, the sum to the right.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            RATE_L.at([0.2, 0.47]),
            MOVED.at([0.3, 0.47]),
            N_HOPS.at([0.8, 0.47]),
            N.at([0.9, 0.47]),
            TAKEN.at([0.25, 0.3]),
            ROD.at([1.4, 0.3]),
            CLOTH.at([1.3, 0.7]),
            TOTAL.at([1.45, 0.5]),
            E.at([1.4, 0.4]),
            BEFORE_L.at([1.3, 0.8]),
        ],
    )
}

pub static ELECTRIC_CHARGE_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    // The small step where the electrons move across.
    spots: |_| vec![Some([0.8, 0.47])],
    ..Spec::new(electric_charge_form, rows, draw, plot, places)
};

pub const ELECTRIC_CHARGE: crate::Lens = crate::Lens {
    scale: Some(-1),
    params: ELECTRIC_CHARGE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Rub again"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("electric-charge", "4C", |_| {
        Box::new(Algebra::new(&ELECTRIC_CHARGE_SPEC, ELECTRIC_CHARGE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn whole_electrons_move_and_the_two_charges_add_to_none() {
        let mut m = Algebra::new(&ELECTRIC_CHARGE_SPEC, ELECTRIC_CHARGE_PARAMS);
        m.set(&[4., 30., 0.]);
        for k in 1..=600 {
            m.step(crate::dt!(1. / 60.));
            let t = m.run.t();
            // Closed form: ⌊4 t⌋ electrons, at most 30, each one elementary charge.
            let want = (4. * t).min(30.).floor();
            let rod = m.run.q(ROD).value();
            let edge = (4. * t).fract() < 1e-6 || (4. * t).fract() > 1. - 1e-6;
            assert!((rod + want).abs() < 1e-9 || edge, "{k} {t} {rod} {want}");
            assert!(m.run.q(TOTAL).value().abs() < 1e-9);
            assert!((rod - rod.round()).abs() < 1e-9);
            // In coulombs, N times 1.602 176 634 × 10⁻¹⁹ C.
            let c = m.run.q(CLOTH).to::<Coulomb>().value();
            assert!((c - m.run.q(CLOTH).value() * 1.602_176_634e-19).abs() < 1e-30);
        }
        assert!((m.run.q(ROD).value() + 30.).abs() < 1e-9);
        // Without negative numbers (the parts after the whole times and the counting) the
        // rod's gain cannot be written: it reads none, and the two no longer add to none.
        m.switch(2, false);
        for _ in 0..600 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!(m.run.q(ROD).value().abs() < 1e-9);
        assert!((m.run.q(TOTAL).value() - 30.).abs() < 1e-9);
        // A cloth charged before keeps what it had besides what it lost, and the two
        // together keep it: the sums are addition's own law, and wrong with it.
        let mut m = Algebra::new(&ELECTRIC_CHARGE_SPEC, ELECTRIC_CHARGE_PARAMS);
        m.set(&[4., 30., -6.]);
        for _ in 0..600 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!((m.run.q(CLOTH).value() - 24.).abs() < 1e-9);
        assert!((m.run.q(TOTAL).value() + 6.).abs() < 1e-9);
        let rows = m.observables();
        assert!(rows.iter().all(|o| o.off().is_none_or(|f| f <= 0.05)));
    }
}
