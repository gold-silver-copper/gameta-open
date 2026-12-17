//! A galvanic cell: the reaction of "which way a reaction runs" (A + B ⇌ C), its two
//! electrons a step sent round a wire against an opposing voltage. The voltage leans each
//! step's chance (forward against it, backward with it): a step forward against a step back,
//! by the Boltzmann factor of the work n·e·E a step does against the voltage (its own law,
//! called), split evenly between the two ways. A potentiometer turns the opposing voltage
//! until no current flows, and the voltage it stops at is the cell's: the Nernst equation,
//! ΔG = −nFE, read off the events.

use super::free_energy::cell_free_energy;
use crate::Switch;
use crate::chem::{first_order::PER_MICROMOLAR, free_energy::Direction};
use crate::kit;
use crate::math::number::square_root_of;
use crate::phys::thermal::boltzmann;
use crate::units::*;
use crate::{
    Anchor, Axis, BOLTZMANN, CHARGE, FARADAY, GAS, Lens, Model, Observable, Param, Plot, Range,
    Row, Series, Slider, Stage, Tape, Trace, ink,
};

/// The time balancing after which the potentiometer is read whether or not it has balanced (a
/// working cell comes to balance well before; one whose reaction cannot balance never does).
const SECOND: Q<Second> = Q::new(1.);
const BALANCED_BY: Q<Second> = Q::new(15.);

#[derive(Clone)]
pub struct Cell {
    pub reaction: Direction,
    /// The opposing voltage; the potentiometer turns it while it balances.
    pub opposing: Q<Volt>,
    pub balancing: bool,
    /// Whether the voltage's work enters each step's free energy (leans its chance).
    pub working: bool,
    /// Whether the reaction runs at all (its steps taken away: nothing in the cell reacts).
    pub reacting: bool,
    /// Its reading: the opposing voltage, a running mean while balanced.
    pub reading: Q<Volt>,
    /// Where the dial was last put.
    pub set_at: Q<Volt>,
    /// How long the potentiometer has balanced since the dial was last put or it was let
    /// balance.
    pub since: Q<Second>,
    pub trace: Tape,
}

const OPPOSING: Slider<Millivolt> = Slider::new(0, Range::new("opposing voltage", -40., 60., 0.));
pub const CELL_PARAMS: &[Param] = &[OPPOSING.param];
const VOLT: Q<Volt> = Q::new(1.);
const KJ_MOL: Q<KilojoulePerMole> = Q::new(1.);
const PER_UM: Q<PerMicromolar> = Q::new(1.);
const UM_S: Q<MicromolarPerSecond> = Q::new(1.);
/// Electrons a step of the reaction.
pub const N: f64 = 2.;
/// Molecules a glyph in each half-cell.
pub const GALVANIC_PER: u64 = 8;
/// How fast the potentiometer turns, V per (µM/s) a second.
pub const GAIN: f64 = 0.06;

impl Cell {
    pub fn new(seed: u64) -> Self {
        let mut reaction = Direction::new(seed);
        // Start with a little C: Q well short of K. Its steps leaned by the voltage, the
        // reaction is held off its own balance.
        reaction.eq.m.add(2, 40);
        reaction.eq.drained = true;
        Self {
            reaction,
            opposing: OPPOSING.start().to(),
            balancing: true,
            working: true,
            reacting: true,
            reading: OPPOSING.start().to(),
            set_at: OPPOSING.start().to(),
            since: Q::new(0.),
            trace: Tape::new(900),
        }
    }
    pub fn thermal(&self) -> f64 {
        GAS * self.reaction.eq.kelvin.value() / (N * FARADAY)
    }
    /// The law: E = (RT / nF) ln(K / Q), V.
    pub fn nernst(&self) -> f64 {
        let q = self.reaction.eq.quotient().max(1e-12);
        self.thermal() * (self.reaction.eq.constant() / q).ln()
    }
    /// Net forward steps, µM/s, as counted.
    pub fn net(&self) -> f64 {
        self.reaction.net.value()
    }
    /// Each step's lean: a step forward against a step back by the Boltzmann factor of the
    /// work n·e·E it does against the opposing voltage, in touch with the solution at k·T,
    /// split evenly between the two ways (its root).
    fn lean(&self) -> f64 {
        let work = if self.working {
            N * CHARGE * self.opposing.value()
        } else {
            0.
        };
        square_root_of(boltzmann(work, BOLTZMANN * self.reaction.eq.kelvin.value()))
    }
    /// Whether the potentiometer has come to balance and its reading followed: near balance a
    /// volt more slows the net current by nF/(2RT) of the steps' pace both ways, f + b (each
    /// leaned by half the work), so the dial, turned GAIN a volt for each µM/s, comes in at
    /// λ = GAIN·nF/(2RT)·(f + b); five of those times, and three of the reading's running mean
    /// (1.5 s) behind it.
    pub fn balanced(&self) -> bool {
        let eq = &self.reaction.eq;
        let c = |i: usize| eq.m.count(i) as f64 / PER_MICROMOLAR;
        let lean = self.lean();
        let back = if eq.back { eq.kr.value() } else { 0. };
        let pace = eq.kf() * c(0) * c(1) * lean + back * c(2) / lean;
        let rate = GAIN * N * FARADAY / (2. * GAS * eq.kelvin.value()) * pace;
        rate > 0. && self.since.value() >= 5. / rate + 3. * 1.5
    }
    /// The galvanometer's needle: the net current as counted, full scale at 0.2 µM/s.
    pub fn galvanometer(&self) -> f32 {
        (self.net() / 0.2).clamp(-1., 1.) as f32
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        // Each step moves n electrons through the opposing voltage: forward slowed by its lean,
        // backward sped by it.
        let lean = self.lean();
        let was = self.reaction.net_law();
        let eq = &mut self.reaction.eq;
        // The held reaction's own steps (none while it is taken away): its backward step only
        // while it has one.
        let on = if self.reacting { 1. } else { 0. };
        eq.m.e.set_rate(0, on * eq.kf() / PER_MICROMOLAR * lean);
        let back = if eq.back { eq.kr.value() / lean } else { 0. };
        eq.m.e.set_rate(1, on * back);
        let before = eq.m.e.time;
        eq.m.advance(dt * 1.5);
        eq.record();
        self.reaction.tally(before, was);
        if self.balancing {
            self.since = self.since + SECOND * dt.s();
            // Current forward pushes the opposing voltage up, backward pulls it down.
            self.opposing = self.opposing + VOLT * (GAIN * self.net() * dt.s());
            let k = (-dt.s() / 1.5).exp();
            self.reading = self.reading * k + self.opposing * (1. - k);
        }
        self.trace.push_timed([
            self.reaction.eq.m.e.time,
            self.opposing.to::<Millivolt>().value(),
        ]);
    }
}

impl Model for Cell {
    fn set(&mut self, values: &[f64]) {
        let u = OPPOSING.read(values).to::<Volt>();
        // A hand on the dial: the potentiometer, if on, balances again from there.
        if (u - self.set_at).value().abs() > 1e-9 {
            self.set_at = u;
            self.opposing = u;
            self.since = Q::new(0.);
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.balancing {
            self.balancing = on;
            if !on {
                // The wire left to itself: nothing opposes the cell.
                self.opposing = VOLT * 0.;
            } else {
                self.reading = self.opposing;
                self.since = Q::new(0.);
            }
        }
        if index == 1 {
            self.working = on;
        }
        if index == 2 {
            self.reacting = on;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![
            Row::new("opposing voltage", self.opposing.to::<Millivolt>()).row(),
            Row::new("net forward", UM_S * self.net()).row(),
        ];
        // Left to itself (not balancing), the potentiometer reads where its dial stands. Not
        // yet run, it has read nothing; balancing, it reads once it has come to balance, or
        // after BALANCED_BY whether or not it has (a cell whose reaction cannot balance never
        // comes to it).
        let read = |o: Observable| {
            o.waiting_if(
                self.reaction.eq.m.e.time <= 0.
                    || (self.balancing && !self.balanced() && self.since < BALANCED_BY),
            )
        };
        out.push(read(
            Row::new("the potentiometer reads", self.reading.to::<Millivolt>())
                .against((VOLT * self.nernst()).to())
                .row(),
        ));
        out.push(read(
            Row::new("−nF × its reading", cell_free_energy(N, self.reading))
                .against(KJ_MOL * self.reaction.delta_g())
                .row(),
        ));
        out.push(Row::new("Q", PER_UM * self.reaction.eq.quotient()).row());
        out.push(Row::new("K", PER_UM * self.reaction.eq.constant()).row());
        out
    }
    /// Two half-cells joined by a salt bridge, each with its electrode: A and the C made
    /// on the left, B and the C made on the right, as counted. The wire runs through a
    /// galvanometer (its needle the current the model counts, still at balance) to the
    /// potentiometer's dial at the opposing voltage; the electrons' way as counted.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Shape, bench, dial, plate, reacting, tube, wire};
        let m = &self.reaction.eq.m;
        let ink_of = |i: usize| m.e.names.get(i).map_or(ink::INK, |n| n.1);
        bench(stage, 0.04, 1.56, 0.92);
        let kinds = reacting(m, GALVANIC_PER);
        let metal = [0.75, 0.75, 0.78];
        for (x, one) in [(0.3f32, 0usize), (1.3f32, 1usize)] {
            let mut f = Flask::new(Shape::Beaker, [x, 0.92], 0.42, 0.4);
            f.level = 0.8;
            f.tint = ink_of(one);
            f.strength = 0.15;
            f.draw_liquid(stage);
            let here: Vec<_> = [one, 2]
                .iter()
                .filter_map(|i| kinds.get(*i).copied())
                .collect();
            f.draw_molecules(stage, &here, 0.008);
            // The electrode, standing in its half-cell; the wire from its top.
            let ex = if one == 0 { x - 0.08 } else { x + 0.08 };
            plate(stage, [ex - 0.014, 0.4], [ex + 0.014, 0.86], metal);
            f.draw_glass(stage);
        }
        // The salt bridge: a U of glass full of gel, its legs in both solutions.
        tube(
            stage,
            &[[0.44, 0.7], [0.44, 0.47], [1.16, 0.47], [1.16, 0.7]],
            0.016,
            ink::mix(ink::MUTED, ink::COOL, 0.3),
            0.5,
        );
        stage.tag([0.8, 0.44], "salt bridge", ink::MUTED, Anchor::Middle);
        // The wire, the galvanometer and the potentiometer.
        let (gx, px, top) = (0.62f32, 0.98f32, 0.16f32);
        wire(stage, &[[0.22, 0.4], [0.22, top], [gx - 0.075, top]]);
        wire(stage, &[[gx + 0.075, top], [px - 0.075, top]]);
        wire(stage, &[[px + 0.075, top], [1.38, top], [1.38, 0.4]]);
        dial(
            stage,
            [gx, top],
            0.075,
            self.galvanometer(),
            "current",
            format!("{} µM/s", crate::signed(self.net())),
        );
        dial(
            stage,
            [px, top],
            0.075,
            (self.opposing.value() / 0.06) as f32,
            "potentiometer",
            format!(
                "{} mV",
                crate::short(self.opposing.to::<Millivolt>().value())
            ),
        );
        // The electrons' way along the wire, as counted.
        let len = (self.net() / 0.2).clamp(-1., 1.) as f32 * 0.1;
        if len.abs() > 0.008 {
            stage.arrow([0.32, 0.1], [0.32 + len, 0.1], 0.004, ink::COOL, 0.9, 0.5);
            stage.tag([0.32, 0.06], "e⁻", ink::COOL, Anchor::Middle);
        }
        let c = |i: usize| m.count(i) as f64 / PER_MICROMOLAR;
        kit::legend(
            stage,
            [1.18, 0.05],
            &[
                (format!("A {} µM", crate::short(c(0))), ink_of(0)),
                (format!("B {} µM", crate::short(c(1))), ink_of(1)),
                (format!("C = A–B {} µM", crate::short(c(2))), ink_of(2)),
            ],
        );
        stage.tag([0.33, 0.49], "A, and C made", ink::MUTED, Anchor::Middle);
        stage.tag([1.27, 0.49], "B, and C made", ink::MUTED, Anchor::Middle);
    }
    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.reaction.eq.m.e.time.max(t0 + 1.);
        let e = self.nernst() * 1000.;
        Plot {
            x: Axis::new("time", t0, t1).of::<crate::units::Second>(),
            y: Axis::around("voltage", pts.iter().map(|p| p[1]).chain([e, 0.]))
                .of::<crate::units::Millivolt>(),
            series: vec![
                Series::measured("opposing voltage", Trace::Line, pts, ink::GOLD),
                Series::theory("the law", Trace::Level, vec![[t0, e]]),
            ],
        }
    }
    fn poke(&mut self) {
        let m = &mut self.reaction.eq.m;
        m.add(0, 300);
        m.add(1, 300);
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.3, 0.63])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("free-energy", &self.reaction)]
    }
    crate::inside!(reaction);
}

pub const CELL: Lens = Lens {
    scale: Some(-2),
    formula: Some("nernst-cell"),
    params: CELL_PARAMS,
    switches: &[
        Switch::term(
            "the potentiometer",
            &["the potentiometer reads", "−nF × its reading"],
        )
        .after(40.),
        Switch::term(
            "the voltage's work in each step's free energy",
            &["the potentiometer reads", "−nF × its reading"],
        )
        .after(40.),
        Switch::part(
            "the reaction",
            "free-energy",
            &["the potentiometer reads", "−nF × its reading"],
        )
        .after(40.),
    ],
    poke: Some("Add A and B"),
    ..super::spine::lens_of("galvanic-cell", "4C", |seed| Box::new(Cell::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_balancing_voltage_is_the_nernst_voltage_and_a_free_cell_runs_down() {
        let mut c = Cell::new(7);
        for _ in 0..3000 {
            c.advance(crate::dt!(0.02));
        }
        let (got, law) = (c.reading.value(), c.nernst());
        assert!(law > 0.003, "{law}");
        assert!((got - law).abs() < 0.25 * law, "{got} {law}");
        // ΔG = −nFE.
        let dg = c.reaction.delta_g();
        assert!((dg + N * FARADAY * law / 1000.).abs() < 1e-9);
        // Nothing opposing: the reaction runs on until its voltage is gone.
        c.switch(0, false);
        for _ in 0..4000 {
            c.advance(crate::dt!(0.02));
        }
        assert!(c.nernst().abs() < 0.3 * law, "{}", c.nernst());
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_meters_read_the_models_current_and_opposing_voltage() {
        let mut c = Cell::new(2);
        for _ in 0..40 {
            c.step(crate::dt!(0.05));
        }
        assert_eq!(c.galvanometer(), (c.net() / 0.2).clamp(-1., 1.) as f32);
        let mut stage = Stage::default();
        c.draw(&mut stage);
        let has = |s: String| stage.tags.iter().any(|t| t.text == s);
        assert!(has(format!(
            "{} mV",
            crate::short(c.opposing.value() * 1000.)
        )));
        assert!(has(format!("{} µM/s", crate::signed(c.net()))));
    }
}
