use crate::Switch;
use crate::chem::{equilibrium::Equilibrium, first_order::PER_MICROMOLAR};
use crate::math::MassAction;
use crate::math::Reaction;
use crate::math::algebra::real_roots_of;
use crate::math::number::square_root_of;
use crate::phys::R;
use crate::phys::law;
use crate::phys::thermal::boltzmann;
use crate::units::*;
use crate::{
    Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// A catalyst lowers the barrier both ways: the balance is reached sooner, and is the same balance.
#[derive(Clone)]
pub struct Catalyst {
    pub eq: Equilibrium,
    pub lowered: Q<KilojoulePerMole>,
    pub present: bool,
    /// Q averaged since the balance settled.
    pub mean: Q<PerMicromolar>,
    /// The reaction's time since the flask was filled.
    pub since: Q<Second>,
    /// When C first reached half of where it settles, with this barrier.
    pub half: Option<Q<Second>>,
    /// The rate equations' time to get halfway without the catalyst, and how far chance
    /// spreads it.
    pub slow: Q<Second>,
    pub slow_spread: Q<Second>,
    /// The viewer's time the finished run has stood.
    pub rest: Q<Second>,
}

const LOWERED: Slider<KilojoulePerMole> =
    Slider::new(0, Range::new("barrier lowered by", 1., 12., 6.));
pub const CAT_PARAMS: &[Param] = &[LOWERED.param];
const ONE: Q<Pure> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
const MICROMOLAR: Q<Micromolar> = Q::new(1.);
const PER_MICROMOLAR_UNIT: Q<PerMicromolar> = Q::new(1.);
/// The temperature the flask is kept at.
const KEPT: Q<Kelvin> = Q::new(300.);
/// Without the catalyst: the rate constants, and the barriers forward and back, kJ/mol.
pub const SLOW_FORWARD: f64 = 0.06;
pub const SLOW_BACKWARD: f64 = 0.04;
pub const HILL: (f64, f64) = (60., 75.);
pub const START: u64 = 700;

impl Catalyst {
    pub fn new(seed: u64) -> Self {
        let m = MassAction::new(
            seed,
            &[("A", ink::COOL), ("B", ink::WARM), ("C", ink::GREEN)],
            &[START, START, 0],
            vec![
                Reaction::new(&[0, 1], &[2], 0.),
                Reaction::new(&[2], &[0, 1], 0.),
            ],
        );
        let mut c = Self {
            eq: Equilibrium::with(m, SLOW_FORWARD, SLOW_BACKWARD),
            lowered: LOWERED.start(),
            present: true,
            mean: Q::new(0.),
            since: Q::new(0.),
            half: None,
            slow: Q::new(0.),
            slow_spread: Q::new(0.),
            rest: Q::new(0.),
        };
        (c.slow, c.slow_spread) = c.slow_half();
        c.tune();
        c
    }
    /// How many times faster each step goes with the barrier lowered by ΔE: the Boltzmann
    /// factor's own law of −ΔE over RT at 300 K, e^(ΔE/RT).
    pub fn faster(&self) -> f64 {
        if self.present {
            boltzmann(-self.lowered.value(), R * KEPT.value())
        } else {
            1.
        }
    }
    /// The law's same, worked apart: the pinned Arrhenius equation over a barrier lower by ΔE.
    fn faster_law(&self) -> f64 {
        if self.present {
            law::arrhenius(ONE, -self.lowered, KEPT).value()
        } else {
            1.
        }
    }
    pub fn tune(&mut self) {
        let f = self.faster();
        self.eq.set_rates(SLOW_FORWARD * f, SLOW_BACKWARD * f);
        self.again();
    }
    pub fn again(&mut self) {
        self.eq.m.refill(&[START, START, 0]);
        // A fresh flask: its steps counted from nothing.
        self.eq.fired = super::bench::Recent::default();
        self.eq.fired.keep(&[0, 0]);
        (self.mean, self.since, self.half, self.rest) = (Q::new(0.), Q::new(0.), None, Q::new(0.));
    }
    /// Where C settles, µM: from K = [C]/([A][B]) with A and B starting equal, K (a − c)² = c,
    /// that is c² − (2a + 1/K) c + a² = 0: the smaller of the quadratic's own roots (the
    /// larger is more C than A).
    pub fn settles(&self) -> f64 {
        let (k, a) = (SLOW_FORWARD / SLOW_BACKWARD, START as f64 / PER_MICROMOLAR);
        real_roots_of(1., -(2. * a + 1. / k), a * a).map_or(0., |[_, c]| c)
    }
    /// The law's same, worked apart.
    fn settles_law() -> f64 {
        let (k, a) = (SLOW_FORWARD / SLOW_BACKWARD, START as f64 / PER_MICROMOLAR);
        let b = 2. * a + 1. / k;
        (b - square_root_of(b * b - 4. * a * a)) / 2.
    }
    /// The rate equations stepped once without the catalyst: the time to get halfway, s,
    /// and its spread by chance. The count of C wanders about the rate equations' with a
    /// variance V that grows as dV/dt = 2 J V + f + b (f and b the forward and backward
    /// steps a second, J how the net rate changes with one more C: the linear noise
    /// approximation); the time it first gets halfway spreads by √V over the net rate there.
    pub fn slow_half(&self) -> (Q<Second>, Q<Second>) {
        let (a, end) = (START as f64 / PER_MICROMOLAR, Self::settles_law());
        let p = PER_MICROMOLAR;
        let (mut c, mut t, mut v) = (0f64, 0f64, 0f64);
        let h = 0.002;
        let rates = |c: f64| (p * SLOW_FORWARD * (a - c) * (a - c), p * SLOW_BACKWARD * c);
        while c < end / 2. && t < 1e4 {
            let (f, b) = rates(c);
            let j = -2. * SLOW_FORWARD * (a - c) - SLOW_BACKWARD;
            v += (2. * j * v + f + b) * h;
            c += (f - b) / p * h;
            t += h;
        }
        let (f, b) = rates(c);
        (
            SECOND * t,
            SECOND * (square_root_of(v.max(0.)) / (f - b).max(1e-9)),
        )
    }
    /// The law: the time to get halfway: the uncatalysed time over how many times faster.
    /// The flask, a little smaller.
    pub fn flask(&self) -> super::bench::Flask {
        let mut f = self.eq.flask();
        (f.foot, f.wide, f.tall) = ([0.45, 0.9], 0.6, 0.48);
        f
    }
    /// The energy along the way: the uncatalysed barrier, and the lowered one while the
    /// catalyst is there.
    pub fn profile(&self) -> super::bench::Profile {
        super::bench::Profile {
            barrier: HILL.0,
            end: HILL.0 - HILL.1,
            other: self.present.then_some(HILL.0 - self.lowered.value()),
        }
    }
    pub fn law_half(&self) -> Q<Second> {
        self.slow / self.faster_law()
    }
    pub fn settle_time(&self) -> Q<Second> {
        self.law_half() * 8.
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        let mut left = crate::bounded(dt, crate::step!(0.02));
        while left.s() > 1e-12 {
            let h = left.at_most(0.02);
            left -= h;
            self.eq.m.advance(h);
            self.since = self.since + SECOND * h.s();
            let c = self.eq.m.count(2) as f64 / PER_MICROMOLAR;
            if self.half.is_none() && c >= self.settles() / 2. {
                self.half = Some(self.since);
            }
            if self.since > self.settle_time() {
                let k = h.s() / (self.since - self.settle_time()).value().max(h.s());
                self.mean = self.mean + (PER_MICROMOLAR_UNIT * self.eq.quotient() - self.mean) * k;
            }
        }
        self.eq.record();
    }
}

impl Model for Catalyst {
    fn set(&mut self, values: &[f64]) {
        let v = LOWERED.read(values);
        if v != self.lowered {
            self.lowered = v;
            self.tune();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.present {
            self.present = on;
            self.tune();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        let whole = self.settle_time() * 2.;
        if self.since < whole {
            // The whole run in about twelve seconds, whatever its speed.
            self.advance(dt * whole.value() / 12.);
        } else {
            self.rest = self.rest + SECOND * dt.s();
            self.eq.keep_fired();
            if self.rest > SECOND * 2. {
                self.again();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![Row::new("C", MICROMOLAR * self.eq.c(2)).row()];
        if let Some(t) = self.half {
            // The law's time is for the catalyst the slider sets.
            let mut with = self.clone();
            with.present = true;
            out.insert(
                0,
                Row::new("halfway after", t)
                    .against(with.law_half())
                    .spread(self.slow_spread / with.faster_law())
                    .row(),
            );
        }
        if self.since > self.settle_time() * 1.2 {
            out.insert(
                1,
                Row::new("Q where it settles", self.mean)
                    .against(PER_MICROMOLAR_UNIT * (SLOW_FORWARD / SLOW_BACKWARD))
                    .row(),
            );
        }
        out
    }
    /// How many times faster each step goes: what the model reads off the barrier lowered.
    fn conditions(&self) -> Vec<Observable> {
        vec![Row::new("each step faster by", ONE * self.faster()).row()]
    }
    /// The reacting flask with the catalyst's grains on its floor while it is there; beside
    /// it the energy along the way: the barrier without the catalyst (dim) and with it.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{bench, reacting, stand};
        bench(stage, 0.04, 0.92, 0.9);
        let f = self.flask();
        stand(stage, 0.08, 0.9, 0.16, [f.foot[0] - f.neck() - 0.02, 0.36]);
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
        if self.present {
            // The catalyst: a bed of metal pellets on the floor of the flask, each lit on top.
            for i in 0..60 {
                let [u, v] = crate::kit::spread(i + 500);
                let at = f.place([u, 0.94 + 0.05 * v], 0.018);
                crate::kit::ball(stage, at, 0.016, [0.62, 0.64, 0.68], 0.);
                crate::kit::ball(
                    stage,
                    [at[0] - 0.005, at[1] - 0.006],
                    0.005,
                    [0.95, 0.96, 0.98],
                    0.3,
                );
            }
            stage.tag(
                [f.foot[0], f.foot[1] + 0.035],
                "catalyst",
                ink::MUTED,
                crate::Anchor::Middle,
            );
        }
        f.draw_glass(stage);
        self.eq.legend_at(stage, [0.98, 0.1]);
        self.profile()
            .draw(stage, [0.96, 0.44], [1.56, 0.9], ["A + B", "C"]);
    }
    fn plot(&self) -> Plot {
        let pts = self.eq.m.e.trace(2);
        let line: Vec<[f64; 2]> = pts.iter().map(|p| [p[0], p[1] / PER_MICROMOLAR]).collect();
        let t0 = line.first().map_or(0., |p| p[0]);
        let t1 = line.last().map_or(1., |p| p[0]).max(t0 + 1e-3);
        Plot {
            x: Axis::new("time", t0, t1).of::<crate::units::Second>(),
            y: Axis::new("C", 0., Self::settles_law() * 1.3).of::<crate::units::Micromolar>(),
            series: vec![
                Series::measured("C", Trace::Line, line, ink::GREEN),
                Series::theory(
                    "where it settles",
                    Trace::Level,
                    vec![[0., Self::settles_law()]],
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.45, 0.72])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("equilibrium", &self.eq)]
    }
    crate::inside!(eq);
}

pub const CATALYST: Lens = Lens {
    scale: Some(-9),
    formula: Some("arrhenius"),
    params: CAT_PARAMS,
    switches: &[Switch::term("the catalyst", &["halfway after"])],
    inside: &[crate::Inside::new("equilibrium", 0, &["halfway after"])],
    poke: Some("Start from A and B"),
    ..super::spine::lens_of("catalyst", "5E", |seed| Box::new(Catalyst::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_catalyst_gets_there_sooner_and_no_further() {
        let run = |present: bool| {
            let mut c = Catalyst::new(6);
            c.switch(0, present);
            c.advance(crate::Dt::new(c.settle_time().value() * 2.5).unwrap());
            (
                c.half.map_or(f64::NAN, Q::value),
                c.law_half().value(),
                c.mean.value(),
                c.faster(),
            )
        };
        let (with, law_with, q_with, faster) = run(true);
        let (without, law_without, q_without, _) = run(false);
        assert!((with / law_with - 1.).abs() < 0.2, "{with} {law_with}");
        assert!(
            (without / law_without - 1.).abs() < 0.2,
            "{without} {law_without}"
        );
        assert!((law_without / law_with - faster).abs() < 1e-6 && faster > 10.);
        let k = SLOW_FORWARD / SLOW_BACKWARD;
        assert!(
            (q_with / k - 1.).abs() < 0.12 && (q_without / k - 1.).abs() < 0.12,
            "{q_with} {q_without}"
        );
    }

    #[test]
    fn the_halfway_times_spread_is_how_far_it_wanders_by_chance() {
        // Over many flasks, the halfway time's miss in its own spreads has a root mean
        // square near one.
        let (mut sum, n) = (0., 40);
        for seed in 0..n {
            let mut c = Catalyst::new(300 + seed);
            while c.half.is_none() && c.since < SECOND * 60. {
                c.advance(crate::dt!(0.02));
            }
            let o = c.observables();
            let z = o
                .iter()
                .find(|r| r.name() == "halfway after")
                .and_then(|r| Some((r.value() - r.predicted()?) / r.sd()?))
                .unwrap_or(f64::INFINITY);
            sum += z * z;
        }
        let rms = (sum / n as f64).sqrt();
        assert!((0.65..1.5).contains(&rms), "{rms}");
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_lowered_barrier_shows_only_while_the_catalyst_is_there() {
        let mut c = Catalyst::new(2);
        c.set(&[9.]);
        let p = c.profile();
        assert_eq!(
            (p.barrier, p.other, p.end),
            (HILL.0, Some(HILL.0 - 9.), HILL.0 - HILL.1)
        );
        c.switch(0, false);
        assert_eq!(c.profile().other, None);
    }
}
