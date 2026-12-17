//! Metal plated out of a bath by a current: the wire's electrons (Ohm's counted walk) are a
//! current by the current's own law, the current for as long as it ran a charge, and the metal
//! that charge plates is Faraday's law of electrolysis, called.

use super::electrolysis::{METALS, molar_mass, plated_by};
use crate::Switch;
use crate::phys::Wire;
use crate::phys::electricity::{wire_current, wire_time};
use crate::units::*;
use crate::{
    AVOGADRO, Anchor, Axis, CHARGE, FARADAY, Lens, Model, Observable, Param, Plot, Range, Row,
    Series, Slider, Stage, Trace, ink,
};

/// Metal plated out of a bath by a current: every ion that lands on the plate takes as
/// many electrons from the wire as it has charges.
#[derive(Clone)]
pub struct Plating {
    /// The wire that brings the electrons.
    pub wire: Wire,
    pub volts: Q<Volt>,
    pub charges: Q<count::Charges>,
    pub closed: bool,
}

const VOLTAGE: Slider<Volt> = Slider::new(0, Range::new("voltage", 1., 10., 4.));
const CHARGES: Slider<count::Charges> = Slider::new(
    1,
    Range::new("charges on each ion", 1., 3., 2.)
        .whole()
        .sym("z"),
);
pub const PLATING_PARAMS: &[Param] = &[VOLTAGE.param, CHARGES.param];
const ATOM: Q<count::Atoms> = Q::new(1.);
const ELECTRON: Q<count::Electrons> = Q::new(1.);
const ZG: Q<TenMinusTwentyOneGram> = Q::new(1.);
const MG: Q<Milligram> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);

impl Plating {
    pub fn new(seed: u64) -> Self {
        Self {
            wire: Wire::new(seed),
            volts: VOLTAGE.start(),
            charges: CHARGES.start(),
            closed: true,
        }
    }
    /// The metal whose ion has this many charges, and its molar mass, g/mol (none when the
    /// pinned isotopes give none).
    pub fn metal(&self) -> (&'static str, Option<f64>) {
        let z = self.z() as u32;
        METALS
            .iter()
            .find(|m| m.1 == z)
            .map_or(("", None), |m| (m.0, molar_mass(m.2)))
    }
    /// The charges on each ion.
    pub fn z(&self) -> f64 {
        self.charges.value()
    }
    /// Electrons that have come through the wire.
    pub fn electrons(&self) -> f64 {
        (self.wire.measured() * self.wire.ticks as f64).max(0.)
    }
    /// The charge through the wire: its current, by the current's own law, for as long as
    /// it ran.
    pub fn charge(&self) -> Q<Coulomb> {
        (wire_current(self.wire.measured()) * wire_time(self.wire.ticks as f64)).to()
    }
    /// Ions landed on the plate: the metal that charge plates, by Faraday's law of
    /// electrolysis (its own code), counted whole.
    pub fn plated(&self) -> f64 {
        (plated_by(self.charge(), self.z()).value() * AVOGADRO + 1e-9).floor()
    }
    /// The law (Ohm, then Faraday): the current V/R for this long, over the ion's charges.
    /// The coat's thickness on the stage: the ions plated over the 900 the bath holds
    /// before it starts again, out to 0.05.
    pub fn coat(&self) -> f32 {
        (self.plated() / 900.).clamp(0., 1.) as f32 * 0.05
    }
    pub fn law(&self) -> f64 {
        self.volts.value() / self.wire.resistance() * self.wire.ticks as f64 / self.z()
    }
    pub fn tune(&mut self) {
        let v = if self.closed { self.volts.value() } else { 0. };
        self.wire.set(&[v, 300., 200.]);
    }
}

impl Model for Plating {
    fn set(&mut self, values: &[f64]) {
        let (v, z) = (VOLTAGE.read(values), CHARGES.read(values));
        if (v, z) != (self.volts, self.charges) {
            (self.volts, self.charges) = (v, z);
            self.tune();
            self.wire.spread();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.closed {
            self.closed = on;
            self.tune();
            self.wire.spread();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.wire.step(dt);
        if self.plated() > 900. {
            self.wire.spread();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (_, molar) = self.metal();
        let n = self.plated();
        // The electrons come by chance: their count wanders by about the root of the steps.
        let spread = (self.wire.ticks as f64 * 300.).sqrt() / 200. / self.z();
        vec![
            Row::new("atoms plated", ATOM * n)
                .against(ATOM * self.law())
                .spread(ATOM * spread.max(1.))
                .row()
                .waiting_if(self.wire.ticks == 0),
            Row::new("electrons through the wire", ELECTRON * self.electrons()).row(),
        ]
        .into_iter()
        .chain(molar.into_iter().flat_map(|molar| {
            [
                Row::new("metal plated", ZG * (n * molar / AVOGADRO * 1e21)).row(),
                Row::new(
                    "a coulomb would plate",
                    MG * (molar / (self.z() * FARADAY) * 1000.),
                )
                .row(),
            ]
        }))
        .chain([Row::new("electrons in a coulomb, ×10¹⁸", ONE * (1. / CHARGE / 1e18)).row()])
        .collect()
    }
    /// A plating bath: the metal's salt in water (blue for copper), the metal's own plate
    /// on the left and the plate to be coated on the right, its coat as thick as the ions
    /// plated; the wire over the top with the model's electrons where they are, through
    /// the cell at the model's voltage.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Shape, bench, plate, wire};
        use crate::kit::{ball, light, shade};
        bench(stage, 0.04, 1.56, 0.92);
        let (name, _) = self.metal();
        let (coat, tint, strength) = match self.z() as u32 {
            1 => ([0.85, 0.86, 0.9], ink::COOL, 0.05),
            2 => ([0.86, 0.5, 0.3], [0.25, 0.55, 1.0], 0.55),
            _ => ([0.95, 0.78, 0.3], [0.95, 0.85, 0.4], 0.3),
        };
        let mut f = Flask::new(Shape::Beaker, [0.8, 0.92], 0.9, 0.5);
        f.level = 0.78;
        f.tint = tint;
        f.strength = strength;
        f.draw_liquid(stage);
        // The metal's ions in the bath: a fixed sprinkling (the model counts no places).
        for i in 0..70 {
            let at = f.place(crate::kit::spread(i + 40), 0.02);
            if (at[0] - 0.8).abs() < 0.28 {
                ball(stage, at, 0.006, light(coat, 0.2), 0.3);
            }
        }
        plate(stage, [0.46, 0.34], [0.5, 0.86], coat);
        plate(stage, [1.1, 0.34], [1.14, 0.86], [0.55, 0.57, 0.62]);
        // The coat on the face of the right plate: as thick as the ions plated.
        let thick = self.coat();
        if thick > 0. {
            stage.rect([1.1 - thick, 0.5], [1.1, 0.86], 0.002, coat, 1., 0.2);
            stage.line(
                [1.1 - thick, 0.5],
                [1.1 - thick, 0.86],
                0.0015,
                light(coat, 0.5),
                0.8,
                0.,
            );
        }
        f.draw_glass(stage);
        wire(stage, &[[0.48, 0.34], [0.48, 0.16], [0.76, 0.16]]);
        wire(stage, &[[0.84, 0.16], [1.12, 0.16], [1.12, 0.34]]);
        // The cell: long plate positive (to the metal's own plate), short negative.
        stage.line([0.77, 0.1], [0.77, 0.22], 0.004, ink::GOLD, 1., 0.3);
        stage.line(
            [0.83, 0.13],
            [0.83, 0.19],
            0.008,
            shade(ink::GOLD, 0.2),
            1.,
            0.3,
        );
        stage.tag([0.77, 0.07], "+", ink::GOLD, Anchor::Middle);
        stage.tag([0.83, 0.07], "−", ink::GOLD, Anchor::Middle);
        stage.tag(
            [0.8, 0.27],
            format!(
                "{} V",
                crate::short(if self.closed { self.volts.value() } else { 0. })
            ),
            ink::INK,
            Anchor::Middle,
        );
        // The electrons in the wire, where the model has them, along its length.
        let l = self.wire.length.value().max(1.);
        let path = [[0.48f32, 0.34f32], [0.48, 0.16], [1.12, 0.16], [1.12, 0.34]];
        let legs = [0.18f32, 0.64, 0.18];
        let total: f32 = legs.iter().sum();
        for p in self.wire.walk.walkers.pos.iter().step_by(4) {
            let mut d = (p[0].rem_euclid(l) / l) as f32 * total;
            let mut at = [0.48, 0.34];
            for (pair, leg) in path.windows(2).zip(legs) {
                if let [a, b] = pair
                    && d <= leg
                {
                    let t = d / leg;
                    at = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    break;
                }
                d -= leg;
            }
            if (at[0] - 0.8).abs() > 0.05 {
                stage.disc(at, 0.004, ink::COOL, 0.9, 0.5);
            }
        }
        stage.tag([0.53, 0.49], "metal plate", ink::MUTED, Anchor::Start);
        stage.tag([1.04, 0.49], "coated plate", ink::MUTED, Anchor::End);
        stage.tag([0.06, 0.07], name, ink::INK, Anchor::Start);
        stage.tag(
            [1.3, 0.5],
            format!("{} plated", self.plated()),
            coat,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let t = (self.wire.ticks as f64).max(200.);
        let rate = self.volts.value() / self.wire.resistance() / self.z();
        Plot {
            x: Axis::new("steps", 0., t),
            y: Axis::new("ions plated", 0., (rate * t * 1.3).max(10.)),
            series: vec![
                Series::measured(
                    "landed",
                    Trace::Dots,
                    vec![[self.wire.ticks as f64, self.plated()]],
                    ink::WARM,
                ),
                Series::theory("the law", Trace::Line, vec![[0., 0.], [t, rate * t]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.wire.spread();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.62, 0.16])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("ohm", &self.wire)]
    }
    crate::inside!(wire);
}

pub const PLATING: Lens = Lens {
    scale: Some(-2),
    params: PLATING_PARAMS,
    switches: &[Switch::part("the circuit closed", "ohm", &["atoms plated"])],
    poke: Some("A clean plate"),
    ..super::spine::lens_of("plating", "4C", |seed| Box::new(Plating::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_ion_plated_takes_its_charges_in_electrons() {
        let run = |charges: f64| {
            let mut p = Plating::new(2);
            p.set(&[6., charges]);
            for _ in 0..1200 {
                p.wire.tick();
            }
            (p.plated(), p.law(), p.electrons())
        };
        let (one, law_one, e) = run(1.);
        let (three, law_three, _) = run(3.);
        assert!((one / law_one - 1.).abs() < 0.1, "{one} {law_one}");
        assert!((law_one / law_three - 3.).abs() < 1e-9);
        assert!((one - e.floor()).abs() < 1e-9 && (three - (e / 3.).floor()).abs() <= 1.);
        // A coulomb plates 0.329 mg of copper.
        let p = Plating::new(2);
        let copper = p.metal().1.unwrap_or(f64::NAN);
        assert!((copper / (2. * FARADAY) * 1000. - 0.3293).abs() < 1e-3);
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_coat_grows_with_the_ions_plated() {
        let mut p = Plating::new(3);
        let before = p.coat();
        for _ in 0..60 {
            p.step(crate::dt!(0.05));
        }
        assert!(p.coat() > before || p.plated() == 0.);
        assert!((f64::from(p.coat()) - (p.plated() / 900.).min(1.) * 0.05).abs() < 1e-6);
        let mut stage = Stage::default();
        p.draw(&mut stage);
        assert!(
            stage
                .tags
                .iter()
                .any(|t| t.text == format!("{} plated", p.plated()))
        );
    }
}
