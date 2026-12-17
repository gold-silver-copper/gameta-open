//! A concentration cell as the textbook draws it: two zinc plates, each in its own solution of
//! Zn²⁺, the same half-reaction on both sides, so the standard potential E°cell is nothing and
//! ΔG° = −nFE°cell is nothing too; only the strengths differ. Each plate is its own half-cell:
//! zinc leaves the plate as Zn²⁺ and comes back by chance, each ion leaving two electrons on the
//! plate, so the plate charges until the ions' hops balance (Nernst's ion, held once for each
//! plate: the plate's zinc a pool at the standard 1 M, its solution the other side). A salt
//! bridge carries other ions between the solutions, so the two stand at one potential and no
//! Zn²⁺ crosses; the voltmeter joins the plates and reads the right plate's potential minus the
//! left's: E = E° − (RT/nF) ln Q, Q the left solution's strength over the right's, and the free
//! energy the cell gives a mole of the change, ΔG = −nFE.

use super::free_energy::cell_free_energy;
use super::nernst::{Ion, Nernst, PACE};
use crate::math::number::square_root_of;
use crate::units::*;
use crate::{
    Anchor, Axis, FARADAY, GAS, Inside, Lens, Model, Observable, Param, Plot, Range, Row, Series,
    Slider, Stage, Tape, Trace, ink,
};

const LEFT: Slider<Millimolar> = Slider::new(0, Range::new("Zn²⁺, left", 10., 1000., 100.));
const RIGHT: Slider<Millimolar> = Slider::new(1, Range::new("Zn²⁺, right", 10., 1000., 500.));
pub const CONCENTRATION_PARAMS: &[Param] = &[LEFT.param, RIGHT.param];
/// Electrons a zinc ion takes or gives, n.
pub const N: f64 = 2.;
/// The standard potential of a cell with the same half-cell on both sides.
pub const STANDARD: Q<Volt> = Q::new(0.);
/// The standard strength, mM: a plate's potential is held against a zinc plate in 1 M Zn²⁺
/// (zinc's own standard potential is the same on both plates and leaves the difference).
pub const STANDARD_MM: f64 = 1000.;
/// 25 °C.
pub const KELVIN: Q<Kelvin> = Q::new(298.15);
/// The cell's time to charge, s of the viewer's: the voltmeter reads the mean from then on.
pub const SETTLE: Q<Second> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
/// The plate's hops a second for each ion at no voltage: a plate's 100,000 ions at the standard
/// strength come to their balance in about 6 ms of its time (five of [`Ion::pull`]'s times),
/// well inside the second the meter waits.
pub const HOPS: f64 = 0.1;
const VOLT: Q<Volt> = Q::new(1.);
const KJ_MOL: Q<KilojoulePerMole> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);

/// Two zinc half-cells joined by a salt bridge and a voltmeter.
#[derive(Clone)]
pub struct ConcentrationCell {
    /// Each plate as Nernst's inside (its zinc at the standard strength), its solution as the
    /// outside: its voltage is the plate's potential over its solution's.
    pub left: Nernst,
    pub right: Nernst,
    pub left_mm: Q<Millimolar>,
    pub right_mm: Q<Millimolar>,
    /// The voltmeter's reading: the right plate's voltage minus the left's, its mean since the
    /// cell charged.
    pub reading: Q<Volt>,
    /// How far the meter's voltage swings about that mean, its root mean square since then.
    pub swing: Q<Volt>,
    /// The viewer's seconds since it was filled.
    pub time: Q<Second>,
    /// The meter's voltage, mV, against the plates' time.
    pub trace: Tape,
}

impl ConcentrationCell {
    pub fn new(seed: u64) -> Self {
        let (left_mm, right_mm) = (LEFT.start(), RIGHT.start());
        Self {
            left: Self::plate(seed, left_mm),
            right: Self::plate(seed.wrapping_add(1), right_mm),
            left_mm,
            right_mm,
            reading: VOLT * 0.,
            swing: VOLT * 0.,
            time: Q::new(0.),
            trace: Tape::new(600),
        }
    }
    /// A zinc plate in Zn²⁺ of `mm`.
    fn plate(seed: u64, mm: Q<Millimolar>) -> Nernst {
        let mut cell = Nernst::new(seed);
        let mut ion = Ion::new(seed, "Zn²⁺", ink::GREEN, STANDARD_MM, mm.value(), HOPS);
        ion.z = N;
        cell.ion = ion;
        cell.want = (Q::new(STANDARD_MM), mm);
        cell.kelvin = KELVIN;
        cell
    }
    fn fill(&mut self) {
        for (plate, mm) in [
            (&mut self.left, self.left_mm),
            (&mut self.right, self.right_mm),
        ] {
            plate.want = (Q::new(STANDARD_MM), mm);
            plate.ion.refill(STANDARD_MM, mm.value());
            plate.trace.clear();
        }
        self.trace.clear();
        self.reading = VOLT * 0.;
        self.swing = VOLT * 0.;
        self.time = Q::new(0.);
    }
    /// The chance spread of the meter's mean: its swing over the root of the swings it has
    /// averaged, one every two of the slower plate's settling times (its pull's) since it
    /// charged, worked apart.
    pub fn spread(&self) -> Q<Volt> {
        let slowest = [&self.left, &self.right]
            .iter()
            .map(|p| 1. / p.ion.pull(p.v.value(), KELVIN.value()).max(1e-12))
            .fold(0., f64::max)
            / PACE;
        let after = (self.time - SETTLE).value().max(slowest);
        self.swing * (2. * slowest / after).sqrt()
    }
    /// Q: the left solution's strength over the right's, as counted now.
    pub fn quotient(&self) -> f64 {
        self.left.ion.outside() / self.right.ion.outside().max(1e-9)
    }
    /// The law, worked apart: E = E° − (RT/nF) ln Q, the right plate over the left.
    pub fn law(&self) -> Q<Volt> {
        STANDARD - VOLT * (GAS * KELVIN.value() / (N * FARADAY) * self.quotient().ln())
    }
    /// Each beaker's role, left then right, from the strengths set: zinc goes into the
    /// weaker solution (oxidation, the anode) and comes out of the stronger (reduction, the
    /// cathode); at equal strengths neither is.
    pub fn roles(&self) -> [&'static str; 2] {
        let (left, right) = (self.left_mm.value(), self.right_mm.value());
        if (left - right).abs() <= 1e-9 * left.max(right) {
            ["neither", "neither"]
        } else if left < right {
            ["anode", "cathode"]
        } else {
            ["cathode", "anode"]
        }
    }
    /// ΔG = RT ln Q (ΔG° nothing), worked apart, kJ/mol.
    pub fn law_free_energy(&self) -> Q<KilojoulePerMole> {
        KJ_MOL * (GAS * KELVIN.value() * self.quotient().ln() / 1000.)
    }
}

impl Model for ConcentrationCell {
    fn set(&mut self, values: &[f64]) {
        let (l, r) = (LEFT.read(values), RIGHT.read(values));
        if (l, r) != (self.left_mm, self.right_mm) {
            (self.left_mm, self.right_mm) = (l, r);
            self.fill();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.left.step(dt);
        self.right.step(dt);
        self.time = self.time + SECOND * dt.s();
        let after = self.time - SETTLE;
        // The bridge holds both solutions at one potential: plate to plate is the right
        // plate's voltage over its solution less the left's.
        let now = self.right.v - self.left.v;
        self.trace
            .push_timed([self.right.ion.m.e.time, now.to::<Millivolt>().value()]);
        if after > SECOND * 0. {
            // The mean since the cell charged, kept as a mean: each step's voltage weighs its
            // share of the time since.
            let share: Q<Pure> = ((SECOND * dt.s()).min(after) / after).to();
            let off = (now - self.reading).value();
            let square = self.swing.value() * self.swing.value();
            self.swing = VOLT * square_root_of(square + (off * off - square) * share.value());
            self.reading = self.reading + (now - self.reading) * share.value();
        } else {
            self.reading = now;
        }
    }
    fn observables(&self) -> Vec<Observable> {
        // Not run yet, or not charged: the voltmeter has not settled on anything.
        let unsettled = self.time < SETTLE * 2.;
        vec![
            Row::new("the voltmeter reads", self.reading.to::<Millivolt>())
                .against(self.law().to())
                .spread(self.spread().to())
                .row()
                .waiting_if(unsettled),
            Row::new("ΔG = −nF × its reading", cell_free_energy(N, self.reading))
                .against(self.law_free_energy())
                .spread(cell_free_energy(N, -self.spread()))
                .row()
                .waiting_if(unsettled),
            Row::new("Q, left over right", ONE * self.quotient()).row(),
            Row::new("ΔG° = −nFE°", cell_free_energy(N, STANDARD)).row(),
        ]
    }
    fn conditions(&self) -> Vec<Observable> {
        vec![
            Row::new("electrons a zinc ion, n", ONE * N).row(),
            Row::new("E°cell", STANDARD).row(),
        ]
    }
    /// Two beakers of zinc sulfate, each with its zinc plate, joined by a salt bridge, each as
    /// blue as its strength counted; the wire from plate to plate through a voltmeter reading
    /// the model's reading.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Shape, bench, dial, plate, tube, wire};
        bench(stage, 0.04, 1.56, 0.92);
        let zinc = [0.7, 0.72, 0.76];
        let [left, right] = self.roles();
        let sides = [
            (0.3f32, self.left.ion.outside(), left),
            (1.3f32, self.right.ion.outside(), right),
        ];
        for (x, mm, name) in sides {
            let mut f = Flask::new(Shape::Beaker, [x, 0.92], 0.42, 0.4);
            f.level = 0.8;
            f.tint = ink::COOL;
            f.strength = (0.08 + 0.6 * mm / 1000.) as f32;
            f.draw_liquid(stage);
            let ex = if x < 0.8 { x - 0.08 } else { x + 0.08 };
            plate(stage, [ex - 0.014, 0.4], [ex + 0.014, 0.86], zinc);
            f.draw_glass(stage);
            stage.tag(
                [x, 0.97],
                format!("Zn²⁺ {mm} mM, {name}", mm = crate::short(mm)),
                ink::INK,
                Anchor::Middle,
            );
        }
        tube(
            stage,
            &[[0.44, 0.7], [0.44, 0.47], [1.16, 0.47], [1.16, 0.7]],
            0.016,
            ink::mix(ink::MUTED, ink::COOL, 0.3),
            0.5,
        );
        stage.tag([0.8, 0.53], "salt bridge", ink::MUTED, Anchor::Middle);
        let top = 0.16f32;
        wire(stage, &[[0.22, 0.4], [0.22, top], [0.72, top]]);
        wire(stage, &[[0.88, top], [1.38, top], [1.38, 0.4]]);
        let mv = self.reading.to::<Millivolt>().value();
        dial(
            stage,
            [0.8, top],
            0.075,
            (mv / 40.) as f32,
            "voltmeter",
            format!("{mv} mV", mv = crate::short(mv)).replace('-', "−"),
        );
    }
    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.right.ion.m.e.time.max(t0 + 0.01);
        let e = self.law().to::<Millivolt>().value();
        Plot {
            x: Axis::new("time", t0, t1).of::<Second>(),
            y: Axis::around("voltage", pts.iter().map(|p| p[1]).chain([e, 0.])).of::<Millivolt>(),
            series: vec![
                Series::measured("voltage", Trace::Line, pts, ink::GREEN),
                Series::theory("E = E° − (RT/nF) ln Q", Trace::Level, vec![[t0, e]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.fill();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.22, 0.6]), Some([1.38, 0.6])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("nernst", &self.left), ("nernst", &self.right)]
    }
    // Each plate's strengths are the cell's own, so Nernst's sliders are not handed on.
    crate::inside!(switch: left, right);
}

pub const CONCENTRATION_CELL: Lens = Lens {
    scale: Some(-2),
    formula: Some("nernst-cell"),
    params: CONCENTRATION_PARAMS,
    // The plates' charge taken away (one part, held twice): neither plate comes to its
    // balance, and the meter leaves the law.
    inside: &[Inside::new(
        "nernst",
        0,
        &["the voltmeter reads", "ΔG = −nF × its reading"],
    )],
    poke: Some("Fill again"),
    ..super::spine::lens_of("concentration-cell", "4C", |seed| {
        Box::new(ConcentrationCell::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cell_settles_at_the_nernst_voltage_and_gives_minus_nfe() {
        // Chemistry 2e's concentration cell: Zn²⁺ 0.10 M against 0.50 M gives +0.021 V.
        let mut c = ConcentrationCell::new(4);
        assert!((c.law().value() - 0.0207).abs() < 2e-4, "{:?}", c.law());
        for _ in 0..600 {
            c.step(crate::dt!(0.05));
        }
        let (got, law) = (c.reading.value(), c.law().value());
        assert!((got - law).abs() < 0.05 * law, "{got} {law}");
        // ΔG = −nFE, and nothing at E° (the same half-cell both sides).
        let dg = -N * FARADAY * law / 1000.;
        assert!((dg - c.law_free_energy().value()).abs() < 1e-9);
        // Equal strengths: no voltage.
        c.set(&[200., 200.]);
        for _ in 0..600 {
            c.step(crate::dt!(0.05));
        }
        assert!(c.reading.value().abs() < 0.002, "{:?}", c.reading);
    }

    /// The anode is the weaker solution's plate, whichever side it is; equal, neither.
    #[test]
    fn the_roles_follow_the_strengths() {
        let mut c = ConcentrationCell::new(1);
        assert_eq!(c.roles(), ["anode", "cathode"]);
        c.set(&[200., 100.]);
        assert_eq!(c.roles(), ["cathode", "anode"]);
        c.set(&[150., 150.]);
        assert_eq!(c.roles(), ["neither", "neither"]);
        // Held as the ions hop: the roles are the set strengths', not the counts' of the moment.
        for _ in 0..40 {
            c.step(crate::dt!(0.05));
            assert_eq!(c.roles(), ["neither", "neither"]);
        }
        c.set(&[100., 500.]);
        for _ in 0..40 {
            c.step(crate::dt!(0.05));
            assert_eq!(c.roles(), ["anode", "cathode"]);
        }
    }

    /// The cell the textbook draws: each zinc plate at its own solution's Nernst potential
    /// (against zinc in 1 M Zn²⁺), the bridge holding the two solutions at one potential, so
    /// the meter reads the right plate's potential minus the left's: (RT/2F) ln(right/left).
    #[test]
    /// The meter's mean wanders by chance as the plates' ions hop: its rows carry that chance
    /// spread, so from the moment they are judged they agree with their law within four of
    /// it at every frame, at every seed (they flickered red for the opening seconds without).
    fn the_meter_is_judged_by_the_chance_its_mean_still_has() {
        for seed in 1..=4 {
            let mut c = ConcentrationCell::new(seed);
            c.set(&[200., 100.]);
            for frame in 0..1200 {
                c.step(crate::dt!(1. / 60.));
                for o in c.observables().iter().take(2) {
                    if let Some(off) = o.off() {
                        assert!(off <= 0.2, "seed {seed}, frame {frame}: {} {off}", o.name());
                    }
                }
            }
            let spread = c.spread().to::<Millivolt>().value();
            assert!(spread > 0. && spread < 0.5, "seed {seed}: {spread} mV");
        }
    }

    #[test]
    fn the_meter_reads_the_right_plate_minus_the_left() {
        let mut c = ConcentrationCell::new(3);
        assert_eq!(
            c.parts().len(),
            2,
            "two zinc electrodes, each its own half-cell"
        );
        for (set, want_mv) in [([100., 500.], 20.7), ([200., 100.], -8.9)] {
            c.set(&set);
            for _ in 0..600 {
                c.step(crate::dt!(0.05));
            }
            // A plate's voltage at one moment wanders by its chance spread, √(kT/(z²e·0.5 mV))
            // ions of 1 mV each, about 3.6 mV: within four of those.
            let plate = |n: &Nernst, mm: f64| {
                let law = GAS * KELVIN.value() / (N * FARADAY) * (mm / STANDARD_MM).ln();
                assert!(
                    (n.v.value() - law).abs() < 0.015,
                    "plate {} V against {law} V at {mm} mM",
                    n.v.value()
                );
            };
            plate(&c.left, set[0]);
            plate(&c.right, set[1]);
            let mv = c.reading.to::<Millivolt>().value();
            assert!(
                (mv - want_mv).abs() < 1.,
                "{set:?}: the meter reads {mv} mV, not {want_mv}"
            );
        }
    }
}
