//! Electrons counted from one to another: a copper bead in silver nitrate. A copper atom
//! leaves as Cu²⁺ (its oxidation number 0 to +2), its two electrons left in the bead; a silver
//! ion takes one from the bead and is laid on it as silver (+1 to 0). The electrons left in
//! the bead charge it: the energy one more electron keeps coming in to it is Coulomb's push
//! (its own law) summed by potential energy's own law from far away, and each step leans by
//! the Boltzmann factor of the energy it moves (its own law, called once, split both ways by
//! the root). So the bead gives away as many electrons as it takes: two silvers for every
//! copper, Cu + 2 Ag⁺ ⟶ Cu²⁺ + 2 Ag, the bead held at the charge where the two steps balance.

use crate::math::number::square_root_of;
use crate::phys::electricity::push;
use crate::phys::energy::kept_along;
use crate::phys::thermal::boltzmann;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Dice, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage,
    Switch, Tape, Trace, ink,
};

const SILVER: Slider<Millimolar> =
    Slider::new(0, Range::new("Ag⁺ in the solution", 1., 100., 10.).log());
const PARAMS: &[Param] = &[SILVER.param];

/// The bead's radius, m (5 µm), and the water's temperature, K.
const RADIUS: Q<Metre> = Q::new(5e-6);
const WARM: f64 = 298.;
/// Copper atoms leaving a second, and silver ions taking an electron a second for each mM,
/// at no charge on the bead.
const OXIDISE: f64 = 2000.;
const REDUCE: f64 = 89.25;
/// Stretches each twice as far out as the last, from the bead's face, summed for the energy.
const DOUBLINGS: i32 = 36;

const E: Q<ElementaryCharge> = Q::new(1.);
const PURE: Q<Pure> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
const METRE: Q<Metre> = Q::new(1.);
/// The steps the bead's charge and the atoms counted are read over, the latest.
const KEPT: usize = 600;
const RATIO: &str = "silver laid over copper gone";
const CHARGE: &str = "the bead's charge";
const COPPER: crate::Rgb = [0.85, 0.5, 0.3];
const SILVER_INK: crate::Rgb = [0.78, 0.8, 0.84];

/// A copper bead in silver nitrate, its atoms and ions counted.
pub struct Redox {
    silver: Q<Millimolar>,
    dice: Dice,
    /// Copper atoms gone as Cu²⁺, silver atoms laid.
    gone: u64,
    laid: u64,
    /// Whether the bead's charge pulls back (taken away: no push between it and an electron).
    pulling: bool,
    time: Q<Second>,
    /// When the solution was last changed or the bead put in: the charge comes to its new
    /// balance from then.
    changed: Q<Second>,
    /// The bead's charge, in e, each step.
    charges: Tape,
    /// The copper gone and the silver laid, each step.
    counts: Tape,
}

impl Redox {
    pub fn new(seed: u64) -> Self {
        Self {
            silver: SILVER.start(),
            dice: Dice::new(seed),
            gone: 0,
            laid: 0,
            pulling: true,
            time: SECOND * 0.,
            changed: SECOND * 0.,
            charges: Tape::new(KEPT),
            counts: Tape::new(KEPT),
        }
    }

    /// Electrons the copper has left in the bead and the silver has not taken.
    pub fn excess(&self) -> i64 {
        2 * self.gone as i64 - self.laid as i64
    }

    /// The bead's charge.
    pub fn charge(&self) -> Q<Coulomb> {
        electron() * self.excess() as f64
    }

    /// The energy one more electron keeps coming in from far away to the bead's face: the
    /// bead's push on it (Coulomb's law) summed by potential energy's law, stretch by stretch,
    /// each twice as far out as the last. J.
    pub fn kept(&self) -> f64 {
        if !self.pulling {
            return 0.;
        }
        let q = self.charge();
        let force = |x: f64| push(q, electron(), METRE * x).value();
        let (mut near, mut kept) = (RADIUS.value(), 0.);
        for _ in 0..DOUBLINGS {
            kept += kept_along(force, 2. * near, near);
            near *= 2.;
        }
        kept
    }

    /// The two steps' rates at the charge now: a copper leaving puts two electrons in (2u), a
    /// silver laid takes one out (−u), each leaning by half its energy over kT; one Boltzmann
    /// factor of u, its root both ways.
    fn rates(&self) -> (f64, f64) {
        let lean = boltzmann(self.kept(), crate::BOLTZMANN * WARM);
        let half = square_root_of(lean);
        (OXIDISE * lean, REDUCE * self.silver.value() / half)
    }

    /// One step of chance: the next copper gone or silver laid, if it comes within `dt`.
    fn advance(&mut self, dt: crate::Dt) {
        let mut left = dt.s();
        // At most a frame's 100,000 electrons, whatever the time.
        for _ in 0..100_000 {
            let (ox, red) = self.rates();
            let wait = self.dice.wait(crate::Rate::or_none(ox + red));
            if wait > left {
                break;
            }
            left -= wait;
            if self.dice.unit() * (ox + red) < ox {
                self.gone += 1;
            } else {
                self.laid += 1;
            }
        }
    }

    /// When the charge has come to its balance since the last change, s: near it one more
    /// electron on the bead slows the net electrons a second (2 a copper gone, −1 a silver
    /// laid) by (2·ox + red/2) of the energy it gives the next over kT, so it comes back at
    /// λ = (2·ox + red/2)·(e²/4πε₀R)/kT; five of those times. With no pull, nothing holds it:
    /// at once.
    fn balanced_from(&self) -> Q<Second> {
        if !self.pulling {
            return self.changed;
        }
        let (ox, red) = self.rates();
        let one = crate::phys::constants::COULOMB.value() * crate::CHARGE * crate::CHARGE
            / RADIUS.value();
        let rate = (2. * ox + red / 2.) * one / (crate::BOLTZMANN * WARM);
        self.changed + SECOND * (5. / rate.max(1e-12))
    }

    /// The charge the two steps balance at, worked apart: 2·k_ox·e^(−u/kT) = k_red·[Ag⁺]·
    /// e^(u/2kT), so u = −(2/3)·kT·ln(k_red [Ag⁺] / 2 k_ox), and the bead holds u over the
    /// energy one electron gives the next, e²/(4πε₀R), electrons.
    pub fn balance(&self) -> Q<ElementaryCharge> {
        let kt = crate::BOLTZMANN * WARM;
        let u = -2. / 3. * kt * (REDUCE * self.silver.value() / (2. * OXIDISE)).ln();
        let e2 = crate::CHARGE * crate::CHARGE;
        let one = crate::phys::constants::COULOMB.value() * e2 / RADIUS.value();
        E * -(u / one)
    }
}

impl Model for Redox {
    fn set(&mut self, values: &[f64]) {
        let silver = SILVER.read(values);
        if silver != self.silver {
            self.silver = silver;
            self.changed = self.time;
        }
    }

    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.pulling {
            self.pulling = on;
            self.poke();
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.advance(dt);
        self.time = self.time + SECOND * dt.s();
        // A frame of no time keeps nothing more.
        if dt > crate::Dt::ZERO {
            self.charges
                .push([self.time.value(), -(self.excess() as f64)]);
            self.counts.push([self.gone as f64, self.laid as f64]);
        }
    }

    fn observables(&self) -> Vec<Observable> {
        // The charge over the latest steps since it came to its balance.
        let from = self.balanced_from().value();
        let recent: Vec<Q<ElementaryCharge>> = self
            .charges
            .to_vec()
            .iter()
            .filter(|p| p[0] >= from)
            .map(|p| E * p[1])
            .collect();
        // The electrons copper gives over those silver takes: 2 over 1, from the oxidation
        // numbers (0 to +2, +1 to 0).
        let electrons = PURE * ((2. - 0.) / (1. - 0.));
        // Over the latest steps: the silver laid over the copper gone in them.
        let counts = self.counts.to_vec();
        let (first, last) = (
            counts.first().copied().unwrap_or_default(),
            counts.last().copied().unwrap_or_default(),
        );
        let gone = last[0] - first[0];
        vec![
            Row::new(RATIO, PURE * ((last[1] - first[1]) / gone.max(1.)))
                .against(electrons)
                .row()
                .waiting_if(gone < 1.),
            Row::new(CHARGE, E * mean(&recent))
                .against(self.balance())
                .sized(E * 40.)
                .row()
                .waiting_if(recent.is_empty()),
            Count::new("copper gone as Cu²⁺", self.gone, "atoms").row(),
            Count::new("silver laid", self.laid, "atoms").row(),
        ]
    }

    /// A beaker of silver nitrate with the copper bead in it, magnified: silver laid on the
    /// bead as many as the model counts (a crystal a hundred atoms), Cu²⁺ gone into the
    /// water, the electrons on the bead; each half-reaction with its oxidation numbers.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Shape};
        use crate::kit::ball;
        let mut f = Flask::new(Shape::Beaker, [0.55, 0.92], 0.8, 0.7);
        f.tint = ink::mix(SILVER_INK, ink::COOL, 0.2);
        f.strength = 0.15;
        f.draw_liquid(stage);
        let at = [0.55f32, 0.56f32];
        ball(stage, at, 0.14, COPPER, 0.2);
        // Silver crystals round the bead, a hundred atoms each: places in a ring round it.
        let crystals = (self.laid / 100).min(160) as usize;
        let ring = (0..4000)
            .map(|i| crate::kit::spread(i + 2000))
            .map(|[u, v]| [0.36 * u - 0.18, 0.36 * v - 0.18])
            .filter(|[x, y]| (0.021f32..0.0306).contains(&(x * x + y * y)));
        for [x, y] in ring.take(crystals) {
            ball(stage, [at[0] + x, at[1] + y], 0.008, SILVER_INK, 0.1);
        }
        // Cu²⁺ in the water, a hundred atoms each, away from the bead.
        let ions = (self.gone / 100).min(120) as usize;
        let water = (0..4000)
            .map(|i| crate::kit::spread(i + 5000))
            .map(|[u, v]| [0.2 + 0.7 * u, 0.32 + 0.55 * v])
            .filter(|p| (p[0] - at[0]) * (p[0] - at[0]) + (p[1] - at[1]) * (p[1] - at[1]) > 0.04);
        for p in water.take(ions) {
            ball(stage, p, 0.006, ink::COOL, 0.3);
        }
        f.draw_glass(stage);
        stage.tag([at[0], at[1]], "Cu", ink::INK, Anchor::Middle);
        stage.tag(
            [at[0], at[1] + 0.05],
            format!("{} e", crate::signed(-(self.excess() as f64))),
            ink::INK,
            Anchor::Middle,
        );
        let x = 1.08;
        stage.tag([x, 0.2], "Cu → Cu²⁺ + 2e⁻", COPPER, Anchor::Start);
        stage.tag([x, 0.25], "0 → +2, oxidized", ink::MUTED, Anchor::Start);
        stage.tag([x, 0.36], "Ag⁺ + e⁻ → Ag", SILVER_INK, Anchor::Start);
        stage.tag([x, 0.41], "+1 → 0, reduced", ink::MUTED, Anchor::Start);
        stage.tag(
            [x, 0.54],
            format!("{} Cu gone", self.gone),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [x, 0.6],
            format!("{} Ag laid", self.laid),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [x, 0.66],
            format!("{} e⁻ given, {} taken", 2 * self.gone, self.laid),
            ink::INK,
            Anchor::Start,
        );
    }

    fn plot(&self) -> Plot {
        let pts = self.charges.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let law = self.balance().value();
        let lo = pts.iter().map(|p| p[1]).fold(law.min(0.), f64::min);
        let hi = pts.iter().map(|p| p[1]).fold(law.max(0.), f64::max);
        crate::kit::LawPlot::new(
            Axis::new("time", t0, self.time.value().max(t0 + 2.)).of::<Second>(),
            Axis::new(CHARGE, lo - 10., hi + 10.).of::<ElementaryCharge>(),
        )
        .level("where the steps balance", law)
        .measured("charge", Trace::Line, pts, ink::GOLD)
        .done()
    }

    fn poke(&mut self) {
        self.gone = 0;
        self.laid = 0;
        self.time = SECOND * 0.;
        self.changed = SECOND * 0.;
        self.charges.clear();
        self.counts.clear();
    }
}

/// An electron's charge.
fn electron() -> Q<Coulomb> {
    -E.to::<Coulomb>()
}

/// The mean of the charges kept, in e.
fn mean(q: &[Q<ElementaryCharge>]) -> f64 {
    q.iter().map(|x| x.value()).sum::<f64>() / q.len().max(1) as f64
}

pub const LENS: Lens = Lens {
    scale: Some(-6),
    // Chemistry 2e's module prints this redox as a reaction (Cu(s) + 2 AgNO₃(aq) ⟶ …), not a law
    // with letters: no formula.
    params: PARAMS,
    switches: &[Switch::part(
        "the charge pulling back",
        "charges",
        &[RATIO, CHARGE],
    )],
    poke: Some("A fresh bead"),
    ..super::spine::lens_of("redox", "4C", |seed| Box::new(Redox::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame at a time that is not a number is no step of time, so it runs no electron
    /// (every wait compared with it would be false), and the bead runs on after it.
    #[test]
    fn a_frame_at_no_time_runs_nothing() {
        let mut m = Redox::new(1);
        m.step(crate::dt!(0.05));
        let before = (m.gone, m.laid);
        if let Some(dt) = crate::Dt::new(f64::NAN) {
            m.step(dt);
        }
        assert_eq!((m.gone, m.laid), before);
        m.step(crate::dt!(0.05));
        assert_ne!((m.gone, m.laid), before);
    }

    #[test]
    fn the_bead_gives_two_silvers_for_each_copper_and_holds_the_balance_charge() {
        for silver in [3., 10., 60.] {
            let mut r = Redox::new(2);
            r.set(&[silver]);
            // Long enough that the latest steps read come after the bead has charged.
            for _ in 0..1000 {
                r.step(crate::dt!(0.05));
            }
            let ratio = r.observables().first().map_or(0., |o| o.value());
            assert!((ratio - 2.).abs() < 0.05, "{silver} {ratio}");
            let q: Vec<_> = r.charges.to_vec().iter().map(|p| E * p[1]).collect();
            let (m, law) = (mean(&q), r.balance().value());
            assert!((m - law).abs() < 8., "{silver} {m} {law}");
        }
    }

    #[test]
    fn the_energy_kept_is_coulombs_for_the_bead_and_one_electron() {
        let mut r = Redox::new(1);
        r.gone = 50;
        // 100 electrons on the bead: k·q·e/R.
        let law = crate::phys::constants::COULOMB.value() * 100. * crate::CHARGE * crate::CHARGE
            / RADIUS.value();
        assert!((r.kept() / law - 1.).abs() < 0.01, "{} {law}", r.kept());
    }

    #[test]
    fn without_the_pull_the_electrons_pile_up() {
        let mut r = Redox::new(3);
        r.switch(0, false);
        for _ in 0..200 {
            r.step(crate::dt!(0.05));
        }
        assert!(r.excess() > 1000, "{}", r.excess());
        assert!(r.laid < r.gone, "{} {}", r.laid, r.gone);
    }
}
