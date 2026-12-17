//! Electrolysis, Faraday's laws: a battery drives electrons round a wire through three baths
//! in a row, silver, copper and gold, so the same charge passes through each. At each bath's
//! coated plate every ion that lands takes as many electrons as it has charges, so the metal
//! plated is the charge over the ion's charge: n = Q / (zF). The same charge plates one silver
//! atom for each electron, one copper for two and one gold for three.
//!
//! The electrons are the wire's own (Ohm's counted walk); the voltage across it is what the
//! battery's terminals give at the current it drives (the EMF's own law, called); the
//! current is the electrons a second times the charge each carries (the current's own law).

use crate::Switch;
use crate::law::Law;
use crate::phys::Wire;
use crate::phys::electricity::{terminal_of, wire_amperes, wire_current, wire_ohms};
use crate::units::*;
use crate::{
    AVOGADRO, Anchor, Axis, FARADAY, Lens, Model, Observable, Param, Plot, Range, Row, Series,
    Slider, Stage, Trace, ink,
};

static LAW: Law = Law::new("electrolysis");

/// Faraday's constant, the charge a mole of electrons carries.
const FARADAY_Q: Q<CoulombPerMole> = Q::new(FARADAY);

/// Faraday's law of electrolysis, as a law called: the amount of metal a charge `q` plates
/// out of ions that carry `z` charges each, Q / (zF).
pub fn plated_by(q: Q<Coulomb>, z: f64) -> Q<Mole> {
    LAW.gives((q / (FARADAY_Q * z)).to())
}

/// The three metals plated: the ion's name, its charges and the element's atomic number.
pub const METALS: [(&str, u32, u32); 3] = [
    ("silver, Ag⁺", 1, 47),
    ("copper, Cu²⁺", 2, 29),
    ("gold, Au³⁺", 3, 79),
];

/// An element's molar mass, g/mol: its average atomic mass by the mole's own law, from the
/// isotopes the pinned atomic-masses appendix prints; none when it prints none.
pub fn molar_mass(element: u32) -> Option<f64> {
    super::moles::average_mass(element).map(|m| m.value())
}

const EMF: Slider<Volt> = Slider::new(0, Range::new("battery's EMF", 1., 6., 4.).sym("ε"));
pub const ELECTROLYSIS_PARAMS: &[Param] = &[EMF.param];
/// The battery's own resistance, as a share of the wire's.
pub const INNER: f64 = 0.25;
/// Silver atoms plated before the baths are cleaned and it starts again.
pub const FULL: f64 = 1800.;
const ATOM: Q<count::Atoms> = Q::new(1.);
const ELECTRON: Q<count::Electrons> = Q::new(1.);
const ZG: Q<TenMinusTwentyOneGram> = Q::new(1.);

/// Each bath's row, the law's line on the plot and its colour there, in the order of [`METALS`].
const BATHS: [(&str, &str, crate::Rgb); 3] = [
    ("silver plated", "one an electron", ink::COOL),
    ("copper plated", "one for two", ink::WARM),
    ("gold plated", "one for three", ink::GOLD),
];

/// Three baths in a row on one battery.
#[derive(Clone)]
pub struct Electrolysis {
    /// The wire that brings the electrons, through every bath.
    pub wire: Wire,
    pub emf: Q<Volt>,
    pub closed: bool,
}

impl Electrolysis {
    pub fn new(seed: u64) -> Self {
        let mut e = Self {
            wire: Wire::new(seed),
            emf: EMF.start(),
            closed: true,
        };
        e.wire.set(&[e.emf.value(), 300., 200.]);
        e.wire.spread();
        e
    }
    /// Electrons that have come through the wire.
    pub fn electrons(&self) -> f64 {
        (self.wire.measured() * self.wire.ticks as f64).max(0.)
    }
    /// The current the wire carries, measured, by the current's own law.
    pub fn current(&self) -> Q<Milliampere> {
        wire_current(self.wire.measured())
    }
    /// The charge through the wire: the current measured for as long as it ran.
    pub fn charge(&self) -> Q<Coulomb> {
        let t = crate::phys::electricity::wire_time(self.wire.ticks as f64);
        (self.current() * t).to()
    }
    /// The battery's own resistance, from the wire's.
    pub fn inner(&self) -> Q<Ohm> {
        wire_ohms(INNER * self.wire.resistance()).to()
    }
    /// Atoms plated in a bath of ions of `charges` charges: Faraday's law of the charge
    /// through, by its own code, counted whole.
    pub fn plated(&self, charges: u32) -> f64 {
        (plated_by(self.charge(), f64::from(charges)).value() * AVOGADRO + 1e-9).floor()
    }
    /// The law, worked apart: the battery's EMF over the wire's and its own resistance
    /// (electrons a step), for as long as it ran, over the ion's charges.
    pub fn law(&self, z: f64) -> f64 {
        let r = self.wire.resistance() * (1. + INNER);
        self.emf.value() / r * self.wire.ticks as f64 / z
    }
    /// The current by the law, worked apart: EMF / (R + r) electrons a step, each an
    /// elementary charge, a step 25 fs.
    pub fn law_current(&self) -> Q<Milliampere> {
        wire_amperes(self.law(1.) / (self.wire.ticks.max(1) as f64))
    }
    /// The voltage across the wire: what the battery's terminals give at the current
    /// measured, by the EMF's own law.
    fn drive(&mut self) {
        let v = if self.closed {
            terminal_of(self.emf, self.current().to(), self.inner())
        } else {
            self.emf * 0.
        };
        self.wire.lean(v);
    }
    /// The coat of the plate in the bath of the ion of `charges`, out to 0.05 at the full count.
    pub fn coat(&self, charges: u32) -> f32 {
        (self.plated(charges) / FULL).clamp(0., 1.) as f32 * 0.05
    }
}

impl Model for Electrolysis {
    fn set(&mut self, values: &[f64]) {
        let e = EMF.read(values);
        if e != self.emf {
            self.emf = e;
            self.wire.spread();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.closed {
            self.closed = on;
            self.wire.spread();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.drive();
        self.wire.step(dt);
        if self.plated(METALS[0].1) > FULL {
            self.wire.spread();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        // The electrons come by chance: their count wanders by about the root of the steps.
        let spread = (self.wire.ticks as f64 * 300.).sqrt() / 200.;
        let unmeasured = self.wire.ticks == 0;
        let mut rows = vec![
            Row::new("current", self.current())
                .against(self.law_current())
                .row()
                .waiting_if(unmeasured),
        ];
        for ((_, z, _), (name, _, _)) in METALS.iter().zip(BATHS) {
            let z = f64::from(*z);
            let row = Row::new(name, ATOM * self.plated(z as u32))
                .against(ATOM * self.law(z))
                .spread(ATOM * (spread / z).max(1.));
            rows.push(row.row().waiting_if(unmeasured));
        }
        rows.push(Row::new("electrons through the wire", ELECTRON * self.electrons()).row());
        let (_, gold, element) = METALS[2];
        if let Some(molar) = molar_mass(element) {
            rows.push(
                Row::new(
                    "gold plated, by mass",
                    ZG * (self.plated(gold) * molar / AVOGADRO * 1e21),
                )
                .row(),
            );
        }
        rows
    }
    fn conditions(&self) -> Vec<Observable> {
        vec![Row::new("battery's own resistance", self.inner().to::<Kiloohm>()).row()]
    }
    /// Three baths in a row on a bench, each its metal's salt with the metal's own plate on
    /// the left and the plate it coats on the right, the coat as thick as the atoms plated;
    /// the wire from the battery runs through all three, an ammeter on it reading the
    /// current measured.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Shape, bench, dial, plate, wire};
        use crate::kit::light;
        bench(stage, 0.04, 1.56, 0.92);
        let colours = [[0.85, 0.86, 0.9], [0.86, 0.5, 0.3], [0.95, 0.78, 0.3]];
        let tints = [ink::COOL, [0.25, 0.55, 1.0], [0.95, 0.85, 0.4]];
        let xs = [0.32f32, 0.8, 1.28];
        let top = 0.16f32;
        let baths = METALS.iter().zip(colours).zip(tints).zip(xs).enumerate();
        for (k, ((((name, charges, _), coat), tint), x)) in baths {
            let x = &x;
            let mut f = Flask::new(Shape::Beaker, [*x, 0.92], 0.36, 0.44);
            f.level = 0.78;
            f.tint = tint;
            f.strength = 0.3;
            f.draw_liquid(stage);
            let (a, b) = (x - 0.1, x + 0.1);
            plate(stage, [a - 0.015, 0.4], [a + 0.015, 0.86], coat);
            plate(
                stage,
                [b - 0.015, 0.4],
                [b + 0.015, 0.86],
                [0.55, 0.57, 0.62],
            );
            let thick = self.coat(*charges);
            if thick > 0. {
                stage.rect(
                    [b - 0.015 - thick, 0.52],
                    [b - 0.015, 0.86],
                    0.002,
                    coat,
                    1.,
                    0.2,
                );
            }
            f.draw_glass(stage);
            stage.tag(
                [*x, 0.97],
                format!("{name}: {} atoms", self.plated(*charges)),
                light(coat, 0.1),
                Anchor::Middle,
            );
            // The wire from this bath's coated plate on to the next bath's metal plate.
            let next = xs.get(k + 1).map_or(1.5, |n| n - 0.1);
            wire(stage, &[[b, 0.4], [b, 0.3], [next, 0.3], [next, 0.4]]);
        }
        // The battery and the ammeter, over the baths, from the last bath back to the first.
        wire(stage, &[[1.5, 0.4], [1.5, top], [0.9, top]]);
        wire(stage, &[[0.7, top], [0.5, top]]);
        wire(stage, &[[0.42, top], [0.22, top], [0.22, 0.4]]);
        stage.line(
            [0.47, top - 0.06],
            [0.47, top + 0.06],
            0.004,
            ink::GOLD,
            1.,
            0.3,
        );
        stage.line(
            [0.45, top - 0.03],
            [0.45, top + 0.03],
            0.008,
            ink::GOLD,
            1.,
            0.3,
        );
        let emf = if self.closed { self.emf.value() } else { 0. };
        stage.tag(
            [0.46, top - 0.08],
            format!("{emf} V", emf = crate::short(emf)),
            ink::INK,
            Anchor::Middle,
        );
        let i = self.current().value();
        let full = self.law_current().value().max(1e-9) * 1.5;
        dial(
            stage,
            [0.8, top],
            0.07,
            (i / full) as f32,
            "ammeter",
            format!("{i} mA", i = crate::short(i)),
        );
    }
    fn plot(&self) -> Plot {
        let e = self.electrons().max(30.);
        let mut series = Vec::new();
        for ((name, z, _), (_, line, colour)) in METALS.iter().zip(BATHS) {
            let z = f64::from(*z);
            series.push(Series::measured(
                name,
                Trace::Dots,
                vec![[self.electrons(), self.plated(z as u32)]],
                colour,
            ));
            series.push(Series::theory(
                line,
                Trace::Line,
                vec![[0., 0.], [e * 1.2, e * 1.2 / z]],
            ));
        }
        Plot {
            x: Axis::new("electrons through", 0., e * 1.2).word("electrons"),
            y: Axis::new("atoms plated", 0., e * 1.2).word("atoms"),
            series,
        }
    }
    fn poke(&mut self) {
        self.wire.spread();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.6, 0.3])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("ohm", &self.wire)]
    }
    crate::inside!(wire);
}

pub const ELECTROLYSIS: Lens = Lens {
    scale: Some(-2),
    formula: Some("electrolysis-charge"),
    params: ELECTROLYSIS_PARAMS,
    switches: &[Switch::part(
        "the circuit closed",
        "ohm",
        &["silver plated", "copper plated", "gold plated"],
    )],
    poke: Some("Clean plates"),
    ..super::spine::lens_of("electrolysis", "4C", |seed| {
        Box::new(Electrolysis::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_faraday_plates_a_mole_of_silver_and_a_third_of_a_mole_of_gold() {
        let faraday = Q::<Coulomb>::new(FARADAY);
        assert!((plated_by(faraday, 1.).value() - 1.).abs() < 1e-12);
        assert!((plated_by(faraday, 3.).value() - 1. / 3.).abs() < 1e-12);
        // 2.00 A for an hour is 7200 C: 0.0373 mol of copper from Cu²⁺, 2.37 g.
        let grams = plated_by(Q::new(2. * 3600.), 2.).value() * 63.546;
        assert!((grams - 2.37).abs() < 0.01, "{grams}");
    }

    #[test]
    fn the_same_charge_plates_one_atom_for_each_z_electrons_in_every_bath() {
        let mut e = Electrolysis::new(3);
        for _ in 0..200 {
            e.step(crate::dt!(0.05));
        }
        let n = e.electrons();
        assert!(n > 100., "{n}");
        for (_, charges, element) in METALS {
            let z = f64::from(charges);
            assert!(
                (e.plated(charges) - (n / z).floor()).abs() <= 1.,
                "{} {n}",
                e.plated(charges)
            );
            assert!(
                (e.plated(charges) / e.law(z) - 1.).abs() < 0.15,
                "{}",
                e.law(z)
            );
            // Every metal plated has its molar mass from the pinned isotopes.
            assert!(molar_mass(element).is_some_and(f64::is_finite), "{element}");
        }
        // The battery's own resistance holds the current below EMF over the wire's alone.
        let alone = e.emf.value() / e.wire.resistance();
        assert!(e.wire.measured() < alone * 0.9, "{}", e.wire.measured());
        // An open circuit plates nothing but what the electrons' wandering carries.
        let closed = e.plated(1);
        e.switch(0, false);
        for _ in 0..200 {
            e.step(crate::dt!(0.05));
        }
        assert!(e.plated(1) < 0.2 * closed, "{} {closed}", e.plated(1));
    }
}
