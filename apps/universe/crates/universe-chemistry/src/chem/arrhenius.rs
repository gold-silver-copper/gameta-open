//! Chemistry in the gas of hard spheres: collisions judged against a barrier
//! (the Arrhenius factor), two gases leaking through a pinhole (Graham's
//! law), and a membrane that one kind cannot pass (osmotic pressure).

use crate::Switch;
use crate::law::Law;
use crate::math::functions::ln;
use crate::math::number::square_root_of;
use crate::phys::constants::GAS;
use crate::phys::law;
use crate::phys::thermal::{boltzmann, kelvin, top_speed};
use crate::phys::{GasSpeeds, R};
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    curve, ink,
};

const ONE: Q<Pure> = Q::new(1.);
const KELVIN: Q<Kelvin> = Q::new(1.);
const PICOSECOND: Q<Picosecond> = Q::new(1.);

static LAW: Law = Law::new("arrhenius");

/// Arrhenius's own law, as a law called: a rate constant `k0` at `t0` carried to `t` over its
/// barrier `ea`, k = k₀ e^(−Ea/R (1/T − 1/T₀)): the share of meetings over the barrier at T
/// over the share at T₀, one Boltzmann factor of Ea (1 − T/T₀) over RT.
pub fn rate_at<K: Unit>(k0: Q<K>, ea: Q<KilojoulePerMole>, t: Q<Kelvin>, t0: Q<Kelvin>) -> Q<K> {
    let rt: Q<KilojoulePerMole> = (GAS * t).to();
    let lean = boltzmann(ea.value() * (1. - t.value() / t0.value()), rt.value());
    LAW.gives(k0 * lean)
}

/// Collisions over a barrier.
#[derive(Clone)]
pub struct Barrier {
    pub gas: GasSpeeds,
    /// The temperature it is set to.
    pub celsius: Q<DegreeCelsius>,
    pub ea: Q<KilojoulePerMole>,
    pub on: bool,
    /// Per 10 K of temperature: (collisions, over the barrier).
    pub sweep: Vec<(Q<count::Collisions>, Q<count::Collisions>)>,
    /// The time run since the count began again.
    pub since: Q<Picosecond>,
}

/// No collisions yet, and one, counted.
const NONE: Q<count::Collisions> = Q::new(0.);
const COLLISION: Q<count::Collisions> = Q::new(1.);
/// From −70 °C to 520 °C, starting at 127 °C.
const TEMPERATURE: Slider<DegreeCelsius> =
    Slider::new(0, Range::new("Celsius temperature", -70., 520., 127.));
const BARRIER: Slider<KilojoulePerMole> =
    Slider::new(1, Range::new("activation energy", 1., 25., 8.).sym("E_a"));
pub const BARRIER_PARAMS: &[Param] = &[TEMPERATURE.param, BARRIER.param];

impl Barrier {
    pub fn new(seed: u64) -> Self {
        let mut gas = GasSpeeds::new(seed);
        // Already at its speeds: collisions alone have spread them out (One speed for all
        // starts them over).
        gas.advance(crate::dt!(100.));
        gas.mm().barrier = Some(BARRIER.start().value());
        gas.set_t(kelvin(TEMPERATURE.start()));
        let mut b = Self {
            gas,
            celsius: TEMPERATURE.start(),
            ea: BARRIER.start(),
            on: true,
            sweep: vec![(NONE, NONE); 80],
            since: Q::new(0.),
        };
        // Counted from the temperature set.
        b.reset();
        b
    }
    pub fn reset(&mut self) {
        let m = self.gas.mm();
        m.hits = 0.;
        m.over = 0.;
        self.since = Q::new(0.);
    }
    /// Whether the share is not measured yet: none over the barrier, within chance of the
    /// collisions counted, or no collision yet in the first second of the run (6 ps; past it,
    /// none happen).
    pub fn unmeasured(&self) -> bool {
        let (hits, law) = (self.gas.m().hits, self.share().1);
        crate::none_yet(self.gas.m().over, law.value(), hits)
            && (hits > 0. || self.since < PICOSECOND * 6.)
    }
    /// The share of collisions over the barrier, and the law's (at the temperature set, on
    /// the kelvin scale worked apart).
    pub fn share(&self) -> (Q<Pure>, Q<Pure>) {
        let m = self.gas.m();
        let law = law::arrhenius(ONE, self.ea, self.celsius.absolute::<Kelvin>());
        (ONE * (m.over / m.hits.max(1.)), law)
    }
    pub fn advance(&mut self, ps: crate::Dt) {
        let (h0, o0) = (self.gas.m().hits, self.gas.m().over);
        self.gas.advance(ps);
        self.since = self.since + PICOSECOND * ps.s();
        let (h1, o1) = (self.gas.m().hits, self.gas.m().over);
        if let Some(b) = self
            .sweep
            .get_mut((self.gas.temperature().value() / 10.) as usize)
        {
            b.0 = b.0 + COLLISION * (h1 - h0);
            b.1 = b.1 + COLLISION * (o1 - o0);
        }
    }
}

/// The panel's energies: bars of the molecules' kinetic energy out to this many times the
/// barrier (at least 30 kJ/mol), so many bars.
const PANEL_REACH: f64 = 3.;
const PANEL_BARS: usize = 36;

impl Barrier {
    /// Each molecule's kinetic energy, kJ/mol: ½ M v² (M in g/mol, v in nm/ps).
    pub fn energies(&self) -> Vec<f64> {
        let m = self.gas.m();
        m.balls
            .iter()
            .map(|b| {
                let mass = m.mass.get(b.kind).copied().unwrap_or(28.);
                0.5 * mass * crate::phys::dot(b.v, b.v)
            })
            .collect()
    }
    /// The panel: how many molecules have each energy (bars over the largest), and where the
    /// barrier falls across it.
    pub fn panel(&self) -> (Vec<f32>, f32, f64) {
        let ea = self.ea.value();
        let top = (ea * PANEL_REACH).max(30.);
        let bars = crate::algebra::ensemble::count(&self.energies(), 0., top, PANEL_BARS);
        let most = bars.iter().fold(1., |a: f64, b| a.max(*b));
        (
            bars.iter().map(|b| (b / most) as f32).collect(),
            (ea / top) as f32,
            top,
        )
    }
}

impl Model for Barrier {
    fn set(&mut self, values: &[f64]) {
        let (t, ea) = (TEMPERATURE.read(values), BARRIER.read(values));
        if t != self.celsius {
            // The gas held at the temperature set, on the kelvin scale by temperature's own law.
            self.celsius = t;
            self.gas.set_t(kelvin(t));
            self.reset();
        }
        if ea != self.ea {
            self.ea = ea;
            if self.on {
                self.gas.mm().barrier = Some(ea.value());
            }
            self.reset();
            self.sweep.iter_mut().for_each(|b| *b = (NONE, NONE));
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.on {
            self.on = on;
            self.gas.mm().barrier = Some(if on { self.ea.value() } else { 0. });
            self.reset();
            self.sweep.iter_mut().for_each(|b| *b = (NONE, NONE));
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 6.);
    }
    fn observables(&self) -> Vec<Observable> {
        let (share, law) = self.share();
        // Each collision is over the barrier or not by chance: the share counted spreads as a
        // binomial's over the collisions counted.
        let hits = self.gas.m().hits;
        let share_row = Row::new("share of collisions over the barrier", share).against(law);
        let p = law.value();
        vec![
            // None over the barrier yet, within chance: none measured.
            if hits >= 1. {
                share_row.spread(ONE * square_root_of(p * (1. - p) / hits))
            } else {
                share_row
            }
            .row()
            .waiting_if(self.unmeasured()),
            Count::new("collisions counted", hits as u64, "collisions").row(),
            Row::new(
                "temperature of the motion",
                KELVIN * self.gas.m().temperature(None),
            )
            .row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let top = top_speed(self.gas.temperature(), self.gas.molecule_mass());
        self.gas
            .m()
            .draw_box(stage, 0.105, |_, s| ink::heat((s / top) as f32));
        let m = self.gas.m();
        stage.tag(
            [0.06, 0.07],
            format!(
                "{} of {} collisions over the barrier",
                crate::short(m.over),
                crate::short(m.hits)
            ),
            ink::GOLD,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let (lo, hi) = (
            TEMPERATURE.min().absolute::<Kelvin>().value(),
            TEMPERATURE.max().absolute::<Kelvin>().value(),
        );
        let ea = self.ea.value();
        let line = curve(1000. / hi, 1000. / lo, 40, |x| -ea / R * x / 1000.);
        let dots: Vec<[f64; 2]> = self
            .sweep
            .iter()
            .enumerate()
            .filter(|(_, (h, o))| h.value() >= 200. && o.value() >= 3.)
            .map(|(i, (h, o))| [1000. / (i as f64 * 10. + 5.), ln(o.value() / h.value())])
            .collect();
        Plot {
            x: Axis::new("1000 / T", 1000. / hi, 1000. / lo).of::<crate::units::PerKelvin>(),
            y: Axis::new("ln share", (-ea / R / lo).max(-12.), 0.3),
            series: vec![
                Series::theory("the law", Trace::Line, line),
                Series::measured(
                    "T now",
                    Trace::Rule,
                    vec![[1000. / self.gas.temperature().value(), 0.]],
                    ink::DIM,
                ),
                Series::measured("counted", Trace::Dots, dots, ink::GOLD),
            ],
        }
    }
    fn poke(&mut self) {
        self.gas.poke();
        self.reset();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.55])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("gas-speeds", &self.gas)]
    }
    /// The gas in its box in three dimensions, each molecule where it is and as hot as it is
    /// fast, the pairs that just met with energy over the barrier flashing; behind, the
    /// molecules' energies with the barrier marked.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let m = self.gas.m();
        let top = top_speed(self.gas.temperature(), self.gas.molecule_mass());
        let (bars, mark, reach) = self.panel();
        let mut s = super::box3d::solid(
            m,
            |b| {
                (
                    (super::box3d::speed(b) / top) as f32,
                    (b.lit / 2.5).min(1.) as f32,
                )
            },
            &bars,
            mark,
            super::box3d::view(true),
        );
        let w = s.data.get(1).copied().unwrap_or(1.);
        let panel = [-w - 2., 0.05, -0.2];
        s.label(
            [panel[0] - 1.6, panel[1] + 1.05, panel[2]],
            format!(
                "molecules by energy, 0 to {reach} kJ/mol",
                reach = crate::short(reach)
            ),
            ink::MUTED,
        );
        s.label(
            [panel[0] - 1.53 + 3.06 * mark, panel[1] - 0.8, panel[2]],
            format!("Ea {}", crate::short(self.ea.value())),
            ink::HOT,
        );
        let (share, law) = self.share();
        s.flat.tag(
            [0.06, 0.07],
            format!(
                "{} of {} collisions over the barrier",
                crate::short(m.over),
                crate::short(m.hits)
            ),
            ink::GOLD,
            Anchor::Start,
        );
        s.flat.tag(
            [1.54, 0.07],
            format!("{} K", crate::short(self.gas.temperature().value())),
            ink::INK,
            Anchor::End,
        );
        s.flat.tag(
            [0.06, 0.93],
            format!(
                "share {} (law {})",
                crate::short(share.value()),
                crate::short(law.value())
            ),
            ink::MUTED,
            Anchor::Start,
        );
        s.flat
            .tag([1.54, 0.93], "slow — fast", ink::MUTED, Anchor::End);
        s.spots = vec![Some([0., 0., 0.])];
        Some(s)
    }
    crate::inside!(gas);
}

pub const ARRHENIUS: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("arrhenius"),
    params: BARRIER_PARAMS,
    switches: &[Switch::term("the barrier", &["share of collisions over the barrier"]).after(40.)],
    inside: &[
        crate::Inside::new("gas-speeds", 0, &["share of collisions over the barrier"]).after(40.),
    ],
    poke: Some("One speed for all"),
    ..super::spine::lens_of("arrhenius", "5E", |seed| Box::new(Barrier::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_share_over_the_barrier_is_the_arrhenius_factor_and_without_it_all_react() {
        for (t, ea) in [(127., 4.), (327., 8.)] {
            let mut b = Barrier::new(3);
            b.set(&[t, ea]);
            b.advance(crate::dt!(600.));
            let (share, law) = (b.share().0.value(), b.share().1.value());
            assert!(
                (share / law - 1.).abs() < 0.12,
                "T {t} Ea {ea}: {share} against {law}"
            );
        }
        let mut b = Barrier::new(3);
        b.switch(0, false);
        b.advance(crate::dt!(50.));
        assert!((b.share().0.value() - 1.).abs() < 1e-9);
    }
}

#[cfg(test)]
mod solid_tests {
    use super::*;
    use crate::chem::box3d::{BALLS, BARS};

    #[test]
    fn the_molecules_flash_as_they_get_over_and_the_panel_counts_their_energies() {
        let mut b = Barrier::new(2);
        b.advance(crate::dt!(3.));
        let s = b.solid().unwrap();
        let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
        let m = b.gas.m();
        for (slot, i) in crate::chem::box3d::order(m).into_iter().enumerate() {
            let ball = &m.balls[i];
            assert_eq!(d(BALLS + 5 * slot + 4), (ball.lit / 2.5).min(1.) as f32);
        }
        // The bars count every molecule below the panel's reach, the largest at one.
        let (bars, mark, reach) = b.panel();
        assert!((f64::from(mark) - b.ea.value() / reach).abs() < 1e-6);
        assert_eq!(d(BARS), bars[0]);
        assert!(bars.contains(&1.));
        let under = b.energies().iter().filter(|e| **e < reach).count();
        assert!(under > m.balls.len() * 9 / 10);
    }
}

#[cfg(test)]
mod spread_tests {
    use super::*;

    #[test]
    fn the_shares_spread_is_how_far_it_wanders_by_chance() {
        // Over many gases, the share's miss in its own spreads has a root mean square near one.
        let (mut sum, n) = (0., 30);
        for seed in 0..n {
            let mut b = Barrier::new(500 + seed);
            b.advance(crate::dt!(240.));
            let o = b.observables();
            let z = o
                .first()
                .and_then(|r| Some((r.value() - r.predicted()?) / r.sd()?))
                .unwrap_or(f64::INFINITY);
            sum += z * z;
        }
        let rms = (sum / n as f64).sqrt();
        assert!((0.65..1.5).contains(&rms), "{rms}");
    }
}
