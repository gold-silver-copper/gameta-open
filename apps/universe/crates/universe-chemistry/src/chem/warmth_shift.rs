//! More chemistry on what is beneath it: warmth moving an equilibrium, a dissolved
//! thing lowering a liquid's vapour, a bond vibrating, metal plated by a current, molecules
//! racing through a gel, and a strand copied base by base.

use crate::Switch;
use crate::chem::arrhenius::rate_at;
use crate::chem::equilibrium::Equilibrium;
use crate::chem::first_order::PER_MICROMOLAR;
use crate::math::MassAction;
use crate::math::Reaction;
use crate::math::functions::ln;
use crate::math::number::square_root_of;
use crate::phys::law;
use crate::units::*;
use crate::{
    Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, curve,
    ink,
};

/// A + B ⇌ C with a heat of reaction: both steps climb a barrier, the backward one a
/// barrier higher by the heat given out, so warming speeds it more and the balance moves.
#[derive(Clone)]
pub struct VantHoff {
    pub eq: Equilibrium,
    pub kelvin: Q<Kelvin>,
    /// The heat taken in going forward (given out: negative).
    pub heat: Q<KilojoulePerMole>,
    pub heated: bool,
    /// Each step counted since its rate was last set: the steps taken forward and back, and
    /// how long the flask held [A][B] (µM² s) and [C] (µM s) meanwhile.
    pub counted: Counted,
    /// Q averaged since the balance settled, and the reaction's time since it began.
    pub mean: Q<PerMicromolar>,
    pub since: Q<Second>,
    /// How long the balance takes to settle at these rates.
    pub settle: Q<Second>,
    tried: Vec<[f64; 2]>,
}

/// The steps a flask took each way since its rates were set, and how long it held what each
/// step needs: the rate constants counted.
#[derive(Clone, Copy)]
pub struct Counted {
    pub forward: u64,
    pub backward: u64,
    /// ∫[A][B] dt.
    pub pairs: Q<MicromolarSquaredSecond>,
    /// ∫[C] dt.
    pub joined: Q<MicromolarSecond>,
}

impl Default for Counted {
    fn default() -> Self {
        Self {
            forward: 0,
            backward: 0,
            pairs: Q::new(0.),
            joined: Q::new(0.),
        }
    }
}

impl Counted {
    /// The forward k counted: the forward steps over the molecules a micromolar times
    /// ∫[A][B] dt; the spread its count of steps gives it.
    pub fn forward_k(&self) -> Option<(Q<PerMicromolarSecond>, Q<PerMicromolarSecond>)> {
        let k =
            PER_MICROMOLAR_SECOND * (self.forward as f64 / (PER_MICROMOLAR * self.pairs.value()));
        (self.forward > 0 && self.pairs.value() > 0.)
            .then(|| (k, k / square_root_of(self.forward as f64)))
    }
    /// The backward k counted, the same way over ∫[C] dt.
    pub fn backward_k(&self) -> Option<(Q<PerSecond>, Q<PerSecond>)> {
        let k = PER_SECOND * (self.backward as f64 / (PER_MICROMOLAR * self.joined.value()));
        (self.backward > 0 && self.joined.value() > 0.)
            .then(|| (k, k / square_root_of(self.backward as f64)))
    }
}

const TEMPERATURE: Slider<Kelvin> =
    Slider::new(0, Range::new("temperature", 270., 340., 330.).sym("T"));
const HEAT: Slider<KilojoulePerMole> =
    Slider::new(1, Range::new("heat taken in, forward", -40., 40., -20.));
pub const VH_PARAMS: &[Param] = &[TEMPERATURE.param, HEAT.param];
/// At 300 K: the forward and backward rate constants, and the forward barrier.
pub const VH_FORWARD: Q<PerMicromolarSecond> = Q::new(0.6);
pub const VH_BACKWARD: Q<PerSecond> = Q::new(0.4);
pub const VH_BARRIER: Q<KilojoulePerMole> = Q::new(45.);
/// Where the rates are given.
const AT: Q<Kelvin> = Q::new(300.);
const PER_SECOND: Q<PerSecond> = Q::new(1.);
const PER_MICROMOLAR_SECOND: Q<PerMicromolarSecond> = Q::new(1.);
const PER_UM: Q<PerMicromolar> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);
const KELVIN: Q<Kelvin> = Q::new(1.);

impl VantHoff {
    pub fn new(seed: u64) -> Self {
        let m = MassAction::new(
            seed,
            &[("A", ink::COOL), ("B", ink::WARM), ("C", ink::GREEN)],
            &[700, 700, 0],
            vec![
                Reaction::new(&[0, 1], &[2], 0.),
                Reaction::new(&[2], &[0, 1], 0.),
            ],
        );
        let mut v = Self {
            eq: Equilibrium::with(m, VH_FORWARD.value(), VH_BACKWARD.value()),
            kelvin: AT,
            heat: HEAT.start(),
            heated: true,
            counted: Counted::default(),
            mean: Q::new(0.),
            since: Q::new(0.),
            settle: Q::new(4.),
            tried: Vec::new(),
        };
        v.tune();
        v
    }
    pub fn heat(&self) -> Q<KilojoulePerMole> {
        if self.heated { self.heat } else { Q::new(0.) }
    }
    /// The backward step's barrier: the forward one less the heat taken in going forward.
    fn back_barrier(&self) -> Q<KilojoulePerMole> {
        VH_BARRIER - self.heat()
    }
    /// Each step's rate constant at this temperature from its rate at 300 K over its barrier,
    /// by Arrhenius's own law.
    pub fn tune(&mut self) {
        let kf = rate_at(VH_FORWARD, VH_BARRIER, self.kelvin, AT).value();
        let kr = rate_at(VH_BACKWARD, self.back_barrier(), self.kelvin, AT).value();
        self.eq.set_rates(kf, kr);
        // Six of its settling times, with A and B near a micromolar each.
        self.settle = SECOND * (6. / (kf * 1.2 + kr)).clamp(4., 60.);
        (self.mean, self.since) = (Q::new(0.), Q::new(0.));
        self.counted = Counted::default();
    }
    /// Arrhenius's law worked apart (the pinned equation): a rate constant at 300 K carried
    /// to `t` over its barrier.
    fn arrhenius<K: Unit>(k: Q<K>, barrier: Q<KilojoulePerMole>, t: Q<Kelvin>) -> Q<K> {
        k * (law::arrhenius(ONE, barrier, t).value() / law::arrhenius(ONE, barrier, AT).value())
    }
    /// The law (van 't Hoff): K at this temperature from K at 300 K and the heat, as the
    /// forward k over the backward, each by Arrhenius worked apart.
    pub fn law_at(&self, kelvin: f64) -> f64 {
        let t = KELVIN * kelvin;
        let kf = Self::arrhenius(VH_FORWARD, VH_BARRIER, t);
        let kr = Self::arrhenius(VH_BACKWARD, VH_BARRIER - self.heat, t);
        let k: Q<PerMicromolar> = (kf / kr).to();
        k.value()
    }
    pub fn law(&self) -> f64 {
        self.law_at(self.kelvin.value())
    }
    /// The flask, smaller, to stand in its bath.
    pub fn flask(&self) -> super::bench::Flask {
        let mut f = self.eq.flask();
        (f.foot, f.wide, f.tall) = ([0.4, 0.88], 0.52, 0.44);
        f
    }
    /// The energy along the way: the forward barrier, and C below or above A + B by the
    /// heat the reaction takes in (none when its heat is taken away).
    pub fn profile(&self) -> super::bench::Profile {
        super::bench::Profile {
            barrier: VH_BARRIER.value(),
            end: self.heat().value(),
            other: None,
        }
    }
    /// Run `dt` seconds of the reaction's time.
    pub fn advance(&mut self, dt: crate::Dt) {
        let mut left = crate::bounded(dt, crate::step!(0.02));
        let fired = |eq: &Equilibrium, i: usize| eq.m.e.fired.get(i).copied().unwrap_or(0);
        while left.s() > 1e-12 {
            let h = left.at_most(0.02);
            left -= h;
            let (f0, b0) = (fired(&self.eq, 0), fired(&self.eq, 1));
            let (ab0, c0) = (self.eq.c(0) * self.eq.c(1), self.eq.c(2));
            self.eq.m.advance(h);
            // What the flask held over the step, by the trapezoid, and the steps it took.
            let c = &mut self.counted;
            c.forward += fired(&self.eq, 0).saturating_sub(f0);
            c.backward += fired(&self.eq, 1).saturating_sub(b0);
            c.pairs = c.pairs
                + Q::<MicromolarSquaredSecond>::new(1.)
                    * ((ab0 + self.eq.c(0) * self.eq.c(1)) * h.s() / 2.);
            c.joined =
                c.joined + Q::<MicromolarSecond>::new(1.) * ((c0 + self.eq.c(2)) * h.s() / 2.);
            self.since = self.since + SECOND * h.s();
            if self.since > self.settle {
                let k = h.s() / (self.since - self.settle).value().max(h.s());
                self.mean = self.mean + (PER_UM * self.eq.quotient() - self.mean) * k;
            }
        }
        self.eq.record();
        if self.since > self.settle + SECOND * 6. {
            let t = self.kelvin.value();
            self.tried.retain(|p| (p[0] - 1000. / t).abs() > 0.004);
            self.tried
                .push([1000. / t, ln(self.mean.value().max(1e-9))]);
        }
    }
}

impl Model for VantHoff {
    fn set(&mut self, values: &[f64]) {
        let (t, heat) = (TEMPERATURE.read(values), HEAT.read(values));
        if (t, heat) != (self.kelvin, self.heat) {
            if heat != self.heat {
                self.tried.clear();
            }
            (self.kelvin, self.heat) = (t, heat);
            self.tune();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.heated {
            self.heated = on;
            self.tried.clear();
            self.tune();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 2.);
    }
    fn observables(&self) -> Vec<Observable> {
        // Q averaged from when the flask has had its six settling times, once a second of it
        // is in: until then it still comes to its balance.
        let q = Row::new("Q, averaged", self.mean)
            .against(PER_UM * self.law())
            .row()
            .waiting_if(self.since <= self.settle + SECOND);
        // Each step's k counted from the steps the flask took, against Arrhenius's law worked
        // apart; waiting while none is counted.
        let forward = match self.counted.forward_k() {
            Some((k, sd)) => Row::new("forward k, counted", k)
                .against(Self::arrhenius(VH_FORWARD, VH_BARRIER, self.kelvin))
                .spread(sd)
                .row(),
            None => Row::new("forward k, counted", Q::new(0.))
                .against(Self::arrhenius(VH_FORWARD, VH_BARRIER, self.kelvin))
                .row()
                .waiting(),
        };
        let backward = match self.counted.backward_k() {
            Some((k, sd)) => Row::new("backward k, counted", k)
                .against(Self::arrhenius(
                    VH_BACKWARD,
                    self.back_barrier(),
                    self.kelvin,
                ))
                .spread(sd)
                .row(),
            None => Row::new("backward k, counted", Q::new(0.))
                .against(Self::arrhenius(
                    VH_BACKWARD,
                    self.back_barrier(),
                    self.kelvin,
                ))
                .row()
                .waiting(),
        };
        let micromolar: Q<Micromolar> = Q::new(1.);
        vec![
            // No C made yet: no quotient measured.
            q.waiting_if(self.eq.m.count(2) == 0),
            forward,
            backward,
            Row::new("C", micromolar * self.eq.c(2)).row(),
        ]
    }
    /// The reacting flask in a water bath at the model's temperature, a thermometer reading
    /// it; beside it the reaction's energy: its barrier and the heat it gives or takes.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{bath, bench, reacting, thermometer};
        bench(stage, 0.04, 0.9, 0.9);
        let kelvin = self.kelvin.value();
        let warm = ((kelvin - 270.) / 70.) as f32;
        let f = self.flask();
        bath(stage, [0.08, 0.56], [0.78, 0.9], warm);
        f.draw_liquid(stage);
        let kinds = reacting(&self.eq.m, super::equilibrium::EQ_PER);
        f.draw_molecules(stage, &kinds, 0.0085);
        let flashes = self.eq.flashes();
        f.draw_flashes(
            stage,
            &kinds,
            &flashes,
            self.eq.flash_per(),
            0.0085,
            super::bench::FLASH_FRAMES,
        );
        f.draw_glass(stage);
        thermometer(stage, [0.72, 0.84], 0.62, 270., 340., kelvin);
        self.eq.legend_at(stage, [0.98, 0.1]);
        self.profile()
            .draw(stage, [0.96, 0.44], [1.56, 0.9], ["A + B", "C"]);
    }
    fn plot(&self) -> Plot {
        let law = curve(
            1000. / 340.,
            1000. / 270.,
            2,
            |x| ln(self.law_at(1000. / x)),
        );
        let mut pts = self.tried.clone();
        if self.since > self.settle + SECOND {
            pts.push([1000. / self.kelvin.value(), ln(self.mean.value().max(1e-9))]);
        }
        Plot {
            x: Axis::new("1000 over the temperature", 2.9, 3.75).of::<crate::units::PerKelvin>(),
            y: Axis::around(
                "natural logarithm of Q",
                law.iter().chain(&pts).map(|p| p[1]).chain([0.]),
            ),
            series: vec![
                Series::measured("Q where it settled", Trace::Dots, pts, ink::GREEN),
                Series::theory("the law", Trace::Line, law),
            ],
        }
    }
    fn poke(&mut self) {
        self.eq.m.refill(&[700, 700, 0]);
        (self.mean, self.since) = (Q::new(0.), Q::new(0.));
        self.counted = Counted::default();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.4, 0.74])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("equilibrium", &self.eq)]
    }
    crate::inside!(eq);
}

pub const VANT_HOFF: Lens = Lens {
    scale: Some(-9),
    formula: Some("arrhenius"),
    params: VH_PARAMS,
    switches: &[Switch::term("the reaction's heat", &["Q, averaged"])],
    inside: &[crate::Inside::new("equilibrium", 0, &["Q, averaged"])],
    poke: Some("Start from A and B"),
    ..super::spine::lens_of("warmth-shift", "5E", |seed| Box::new(VantHoff::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warming_moves_the_balance_as_vant_hoff_says_and_not_without_a_heat() {
        let settle = |kelvin: f64, heated: bool| {
            let mut v = VantHoff::new(8);
            v.switch(0, heated);
            v.set(&[kelvin, -20.]);
            v.advance(crate::dt!(90.));
            (v.mean.value(), v.law())
        };
        let (cold, law_cold) = settle(280., true);
        let (hot, law_hot) = settle(330., true);
        assert!((cold / law_cold - 1.).abs() < 0.1, "{cold} {law_cold}");
        assert!((hot / law_hot - 1.).abs() < 0.1, "{hot} {law_hot}");
        // Heat given out: warming moves it back toward A and B.
        assert!(law_hot < 0.5 * law_cold && hot < 0.6 * cold);
        let (flat_cold, _) = settle(280., false);
        let (flat_hot, _) = settle(330., false);
        assert!(
            (flat_hot / flat_cold - 1.).abs() < 0.15,
            "{flat_hot} {flat_cold}"
        );
    }
}

#[cfg(test)]
mod rate_tests {
    use super::*;

    #[test]
    fn each_steps_k_counted_is_arrhenius_at_the_temperature() {
        for kelvin in [280., 335.] {
            let mut v = VantHoff::new(4);
            v.set(&[kelvin, 30.]);
            v.advance(crate::dt!(30.));
            for row in v
                .observables()
                .iter()
                .filter(|r| r.name().ends_with("counted"))
            {
                let (law, sd) = (row.predicted().unwrap_or(0.), row.sd().unwrap_or(0.));
                assert!(sd > 0. && sd < 0.05 * law, "{} {sd}", row.name());
                assert!(
                    (row.value() - law).abs() < 4. * sd,
                    "{} {}",
                    row.name(),
                    law
                );
            }
        }
        // Warmed, each step speeds by its own barrier: the backward one (45 − 30 kJ/mol) less.
        let at = |kelvin: f64| {
            let mut v = VantHoff::new(1);
            v.set(&[kelvin, 30.]);
            (v.eq.kf(), v.eq.kr.value())
        };
        let ((f1, b1), (f2, b2)) = (at(280.), at(335.));
        assert!(f2 / f1 > b2 / b1 && b2 / b1 > 1.);
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_profile_shows_the_models_heat_and_the_thermometer_its_temperature() {
        let mut v = VantHoff::new(2);
        v.set(&[320., 25.]);
        assert_eq!(v.profile().end, 25.);
        assert_eq!(v.profile().barrier, VH_BARRIER.value());
        v.switch(0, false);
        assert_eq!(v.profile().end, 0.);
        let mut stage = Stage::default();
        v.draw(&mut stage);
        assert!(stage.tags.iter().any(|t| t.text == "320 K"));
    }
}
