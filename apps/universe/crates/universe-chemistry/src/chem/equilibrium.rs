use super::{first_order::PER_MICROMOLAR, second_order::VESSEL};
use crate::Switch;
use crate::kit;
use crate::math::MassAction;
use crate::math::Reaction;
use crate::math::number::square_root_of;
use crate::phys::law;
use crate::phys::meetings::Meetings;
use crate::phys::thermal::boltzmann;
use crate::units::*;
use crate::{
    Axis, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Tape, Trace, ink,
};

/// A + B ⇌ C: meetings and partings until the quotient is the constant.
#[derive(Clone)]
pub struct Equilibrium {
    pub m: MassAction,
    pub forward: Forward,
    pub kr: Q<PerSecond>,
    pub kelvin: Q<Kelvin>,
    /// Whether C can come apart again.
    pub back: bool,
    /// What it makes is carried off by a step of its holder (an enzyme's turnover): it is
    /// held off balance, so K is where it would come to, not where it is.
    pub drained: bool,
    pub quotient: Tape,
    /// The forward and backward steps taken so far, as they stood at each of the last few
    /// frames.
    pub fired: super::bench::Recent,
    /// Molecules a micromolar in the volume it runs in (a femtolitre unless its holder says).
    pub per: Q<PerMicromolar>,
    /// The reaction's time when its rates were last changed: it comes to its new balance
    /// from then.
    set_at: Q<Second>,
}

const SECOND: Q<Second> = Q::new(1.);
const PER_SECOND: Q<PerSecond> = Q::new(1.);
const TEMPERATURE: Slider<Kelvin> = Slider::new(0, Range::new("temperature", 270., 340., 300.));
const BARRIER: Slider<KilojoulePerMole> =
    Slider::new(1, Range::new("forward barrier", 27., 33., 30.));
const BACKWARD: Slider<PerSecond> = Slider::new(2, Range::new("backward k", 0.1, 2., 0.4).log());
pub const EQ_PARAMS: &[Param] = &[TEMPERATURE.param, BARRIER.param, BACKWARD.param];
const KJ_PER_MOL: Q<KilojoulePerMole> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);
const MICROMOLAR: Q<Micromolar> = Q::new(1.);
const PER_MICROMOLAR_UNIT: Q<PerMicromolar> = Q::new(1.);
const PER_MICROMOLAR_SECOND: Q<PerMicromolarSecond> = Q::new(1.);
pub const EQ_START: u64 = 900;

/// Where the forward rate constant comes from.
#[derive(Clone)]
pub enum Forward {
    /// Handed in by a holder, 1/(µM s).
    Given(f64),
    /// The meetings of A and B counted in a gas, times the share over the barrier `ea`
    /// (kJ/mol): for A + B → C, d[C]/dt = k[A][B].
    Met { gas: Box<Meetings>, ea: f64 },
}

impl Equilibrium {
    /// An equilibrium over the first three kinds of `m`: 0 + 1 ⇌ 2 by its first two events.
    pub fn with(m: MassAction, kf: f64, kr: f64) -> Self {
        let mut e = Self {
            m,
            forward: Forward::Given(kf),
            kr: PER_SECOND * kr,
            kelvin: TEMPERATURE.start(),
            back: true,
            drained: false,
            quotient: Tape::new(600),
            fired: super::bench::Recent::default(),
            per: PER_MICROMOLAR_UNIT * PER_MICROMOLAR,
            set_at: SECOND * 0.,
        };
        e.rates();
        e
    }
    /// The same, its forward rate counted in `gas` over the barrier `ea`, kJ/mol.
    pub fn met(mut self, gas: Meetings, ea: f64) -> Self {
        self.forward = Forward::Met {
            gas: Box::new(gas),
            ea,
        };
        self.rates();
        self
    }
    /// The forward k, 1/(µM s): the meetings counted in the gas, each over the barrier by the
    /// Boltzmann factor's own law of Ea over RT (both per mole).
    pub fn kf(&self) -> f64 {
        self.forward_k(boltzmann)
    }
    /// The law's forward k: the same meetings, the share over the barrier worked apart,
    /// e^(−Ea/RT) by the pinned Arrhenius equation.
    fn kf_law(&self) -> f64 {
        let t = self.kelvin;
        self.forward_k(|ea, _| law::arrhenius(ONE, KJ_PER_MOL * ea, t).value())
    }
    /// The forward k with the share of meetings over the barrier `share(Ea, RT)`.
    fn forward_k(&self, share: impl Fn(f64, f64) -> f64) -> f64 {
        match &self.forward {
            Forward::Given(k) => *k,
            Forward::Met { gas, ea } => {
                let share = share(*ea, crate::phys::R * self.kelvin.value());
                // No meetings (collisions taken away in the gas), no forward step: a vanishing k.
                (gas.coefficient_between() * 1e12 / VESSEL * share * PER_MICROMOLAR).max(1e-12)
            }
        }
    }
    /// The gas run on for `dt` (six of its seconds a second) and the rates set from it.
    pub fn stir(&mut self, dt: crate::Dt) {
        if let Forward::Met { gas, .. } = &mut self.forward {
            gas.advance(dt * 6.);
        }
        self.rates();
    }
    pub fn record(&mut self) {
        self.quotient.push_timed([self.m.e.time, self.quotient()]);
        self.keep_fired();
    }
    /// Keep the steps taken so far as they stand this frame (a frame with no stepping keeps
    /// them unchanged, so the flashes fade).
    pub fn keep_fired(&mut self) {
        let fired = |i: usize| self.m.e.fired.get(i).copied().unwrap_or(0);
        self.fired.keep(&[fired(0), fired(1)]);
    }
    /// The steps taken, both ways, over the frames kept.
    pub fn lately(&self) -> u64 {
        self.fired.lately()
    }
    /// How many steps a flash stands for (see [`super::bench::Recent::per`]).
    pub fn flash_per(&self) -> u64 {
        self.fired.per(EQ_PER)
    }
    /// The steps taken in the last few frames, one flash for every
    /// [`Equilibrium::flash_per`] of them, each on a glyph of what it made (the mixture is
    /// well mixed and holds no places, so the glyph is picked by the step's ordinal): a
    /// forward step (A and B bonded) on a C, gold; a backward step (C come apart) on an A,
    /// violet.
    pub fn flashes(&self) -> Vec<super::bench::Flash> {
        self.fired
            .flashes(EQ_PER, &[(2, ink::GOLD), (0, ink::VIOLET)])
    }
    pub fn new(seed: u64) -> Self {
        let m = MassAction::new(
            seed,
            &[("A", ink::COOL), ("B", ink::WARM), ("C", ink::GREEN)],
            &[EQ_START, EQ_START, 0],
            vec![
                Reaction::new(&[0, 1], &[2], 0.),
                Reaction::new(&[2], &[0, 1], 0.),
            ],
        );
        let mut gas = Meetings::new(seed ^ 13);
        gas.advance(crate::dt!(30.));
        Self::with(m, 0.6, 0.4).met(gas, 30.)
    }
    pub fn rates(&mut self) {
        self.m.e.set_rate(0, self.kf() / self.per.value());
        self.m
            .e
            .set_rate(1, if self.back { self.kr.value() } else { 0. });
    }
    /// Both rate constants set by a holder (the forward in 1/(µM s), the backward in 1/s).
    pub fn set_rates(&mut self, kf: f64, kr: f64) {
        if !matches!(self.forward, Forward::Given(k) if k == kf) || kr != self.kr.value() {
            self.set_at = SECOND * self.m.e.time;
        }
        (self.forward, self.kr) = (Forward::Given(kf), PER_SECOND * kr);
        self.rates();
    }
    /// Whether the mixture has come to its balance: five of its own times since its rates
    /// were last set (within e⁻⁵ of the way there). Near balance [C] at x comes back at
    /// λ = k_f·(([A]₀ − x) + ([B]₀ − x)) + k_r, x where the forward step's pace
    /// k_f·([A]₀ − x)·([B]₀ − x) is the backward's k_r·x, the totals [A]₀ and [B]₀ those it
    /// holds (A and B free and bonded). With no way back nothing balances: it is read once the
    /// forward step alone has had five of its times on the totals, 1/(k_f·([A]₀ + [B]₀)).
    pub fn balanced(&self) -> bool {
        let kf = self.kf();
        let (ta, tb) = (self.c(0) + self.c(2), self.c(1) + self.c(2));
        let rate = if self.back {
            let kr = self.kr.value();
            let s = kf * (ta + tb) + kr;
            let x = if kf > 0. {
                (s - square_root_of((s * s - 4. * kf * kf * ta * tb).max(0.))) / (2. * kf)
            } else {
                0.
            };
            kf * (ta + tb - 2. * x) + kr
        } else {
            kf * (ta + tb)
        };
        // Filled again since (its time started again from 0): from the filling.
        let t = self.m.e.time;
        let set = self.set_at.value();
        let since = if t < set { t } else { t - set };
        rate > 0. && since >= 5. / rate
    }
    pub fn c(&self, i: usize) -> f64 {
        self.m.count(i) as f64 / self.per.value()
    }
    /// Q = [C] / ([A][B]), 1/µM.
    pub fn quotient(&self) -> f64 {
        self.c(2) / (self.c(0) * self.c(1)).max(1e-9)
    }
    /// K = forward k over backward k, the law's (the share over the barrier worked apart).
    pub fn constant(&self) -> f64 {
        self.kf_law() / self.kr.value()
    }
    /// How far Q wanders by chance at balance, 1/µM. With the totals of A and of B fixed,
    /// the count of C at balance x solves K (Tₐ − x)(Tᵦ − x) = P x (P molecules a
    /// micromolar); the counts are spread so that ln Q has the variance
    /// 1/nₐ + 1/nᵦ + 1/nᶜ (the closed system's balance, each count's own chance), so Q's
    /// spread is K times its root. Read from K and the totals only.
    pub fn quotient_spread(&self) -> Option<f64> {
        let k = self.constant();
        let p = self.per.value();
        let (a, b, c) = (
            self.m.count(0) as f64,
            self.m.count(1) as f64,
            self.m.count(2) as f64,
        );
        let (ta, tb) = (a + c, b + c);
        if !k.is_finite() || k <= 0. || ta < 1. || tb < 1. {
            return None;
        }
        let s = k * (ta + tb) + p;
        let x = (s - square_root_of((s * s - 4. * k * k * ta * tb).max(0.))) / (2. * k);
        let (na, nb) = (ta - x, tb - x);
        (x >= 1. && na >= 1. && nb >= 1.).then(|| k * square_root_of(1. / na + 1. / nb + 1. / x))
    }
    /// The Q row, judged against K with its spread at balance; waiting until the mixture has
    /// come to its balance ([`Equilibrium::balanced`]).
    pub fn quotient_row(&self) -> Observable {
        let q = Row::new("Q", PER_MICROMOLAR_UNIT * self.quotient())
            .against(PER_MICROMOLAR_UNIT * self.constant());
        match self.quotient_spread() {
            _ if !self.balanced() => q.row().waiting(),
            Some(sd) => q.spread(PER_MICROMOLAR_UNIT * sd).row(),
            None => q.row(),
        }
    }
    /// The share of A and B bonded into C.
    pub fn made(&self) -> f64 {
        let c = self.m.count(2) as f64;
        c / (c + self.m.count(0).min(self.m.count(1)) as f64).max(1.)
    }
    /// The flask the reaction runs in: stoppered, the solution as coloured as C's share.
    pub fn flask(&self) -> super::bench::Flask {
        let mut f = super::bench::Flask::new(super::bench::Shape::Conical, [0.47, 0.9], 0.66, 0.52);
        f.stopper = true;
        f.tint = ink::GREEN;
        f.strength = self.made() as f32;
        f
    }
    /// Each kind's name and concentration, in its ink, C written as A and B bonded.
    pub fn legend_at(&self, stage: &mut Stage, at: [f32; 2]) {
        let names = &self.m.e.names;
        let name = |i: usize| names.get(i).map_or("", |n| n.0);
        let ink_of = |i: usize| names.get(i).map_or(ink::INK, |n| n.1);
        let items = vec![
            (
                format!("{} {} µM", name(0), crate::short(self.c(0))),
                ink_of(0),
            ),
            (
                format!("{} {} µM", name(1), crate::short(self.c(1))),
                ink_of(1),
            ),
            (
                format!(
                    "{} = {}–{} {} µM",
                    name(2),
                    name(0),
                    name(1),
                    crate::short(self.c(2))
                ),
                ink_of(2),
            ),
            (format!("one drawn: {EQ_PER} molecules"), ink::MUTED),
            (format!("flash: {} bonded", self.flash_per()), ink::GOLD),
            (format!("flash: {} apart", self.flash_per()), ink::VIOLET),
        ];
        kit::legend(stage, at, &items);
    }
}

/// Molecules a glyph in the flask.
pub const EQ_PER: u64 = 6;

impl Model for Equilibrium {
    fn set(&mut self, values: &[f64]) {
        let (t, barrier, r) = (
            TEMPERATURE.read(values),
            BARRIER.read(values).value(),
            BACKWARD.read(values),
        );
        if let Forward::Met { gas, ea } = &mut self.forward {
            if t != self.kelvin {
                gas.set(&[t.value(), 28.]);
                gas.advance(crate::dt!(30.));
            }
            if *ea != barrier {
                self.set_at = SECOND * self.m.e.time;
            }
            *ea = barrier;
        }
        if (t, r) != (self.kelvin, self.kr) {
            self.set_at = SECOND * self.m.e.time;
        }
        (self.kelvin, self.kr) = (t, r);
        self.rates();
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            if on != self.back {
                self.set_at = SECOND * self.m.e.time;
            }
            self.back = on;
            self.rates();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.stir(dt);
        self.m.advance(dt * 1.5);
        self.record();
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![if self.drained {
            Row::new("Q", PER_MICROMOLAR_UNIT * self.quotient()).row()
        } else {
            self.quotient_row()
        }];
        if let Forward::Met { .. } = self.forward {
            out.push(Row::new("forward k, from the gas", PER_MICROMOLAR_SECOND * self.kf()).row());
        }
        for (i, (name, _)) in self.m.e.names.iter().enumerate().take(3) {
            out.push(Row::new(name, MICROMOLAR * self.c(i)).row());
        }
        out
    }
    /// A stoppered flask on a stand, its A, B and C (A and B bonded) as counted, the
    /// solution as coloured as the share made into C; beside it Q's needle against K.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{bench, quotient_scale, reacting, stand};
        bench(stage, 0.04, 1.0, 0.9);
        let f = self.flask();
        stand(stage, 0.1, 0.9, 0.14, [f.foot[0] - f.neck() - 0.02, 0.33]);
        f.draw_liquid(stage);
        let kinds = reacting(&self.m, EQ_PER);
        f.draw_molecules(stage, &kinds, 0.0085);
        let per = self.flash_per();
        f.draw_flashes(
            stage,
            &kinds,
            &self.flashes(),
            per,
            0.0085,
            super::bench::FLASH_FRAMES,
        );
        f.draw_glass(stage);
        self.legend_at(stage, [1.04, 0.14]);
        quotient_scale(
            stage,
            [1.0, 0.5],
            [1.56, 0.88],
            self.quotient(),
            self.constant(),
            "1/µM",
        );
    }
    fn plot(&self) -> Plot {
        let pts = self.quotient.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.m.e.time.max(t0 + 1.);
        Plot {
            x: Axis::new("time", t0, t1).of::<crate::units::Second>(),
            y: Axis::new("Q", 0., self.constant() * 2.5).of::<crate::units::PerMicromolar>(),
            series: vec![
                Series::measured("Q", Trace::Line, pts, ink::GREEN),
                Series::theory("K", Trace::Level, vec![[t0, self.constant()]]),
            ],
        }
    }
    /// Le Chatelier's push: more A.
    fn poke(&mut self) {
        self.m.add(0, 600);
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        let mut out: Vec<(&'static str, &dyn Model)> = Vec::new();
        if let Forward::Met { gas, .. } = &self.forward {
            out.push(("meetings", &**gas));
        }
        out.push(("mass-action", &self.m));
        out
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        match (at, &mut self.forward) {
            (0, Forward::Met { gas, .. }) => Some(&mut **gas as &mut dyn Model),
            (1, Forward::Met { .. }) | (0, Forward::Given(_)) => Some(&mut self.m),
            _ => None,
        }
    }
    // The gas its forward rate is counted in (what is taken away there changes the meetings,
    // and so the forward rate and K) and its mass action, each taken away as it runs.
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        let met = matches!(self.forward, Forward::Met { .. });
        (at <= usize::from(met)).then_some(crate::Hand::Switch)
    }
}

pub const EQUILIBRIUM: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("reaction-quotient"),
    params: EQ_PARAMS,
    switches: &[Switch::term("the backward step", &["Q"]).after(40.)],
    inside: &[crate::Inside::new("meetings", 0, &["Q"]).after(40.)],
    poke: Some("Add A"),
    ..super::spine::lens_of("equilibrium", "5E", |seed| Box::new(Equilibrium::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Its mass action is reached inside it, as its gas is.
    #[test]
    fn every_part_is_reached_inside_it() {
        let e = Equilibrium::new(3);
        for at in 0..e.parts().len() {
            assert!(crate::reaches(&e, &[at], crate::Hand::Switch), "{at}");
        }
    }

    #[test]
    fn the_quotient_comes_to_the_constant_and_comes_back_after_a_push() {
        let mut e = Equilibrium::new(3);
        e.m.advance(crate::dt!(20.));
        let avg = |e: &mut Equilibrium| {
            let mut q = 0.;
            for _ in 0..50 {
                e.m.advance(crate::dt!(0.1));
                q += e.quotient();
            }
            q / 50.
        };
        let q = avg(&mut e);
        assert!((q / e.constant() - 1.).abs() < 0.08, "{q} {}", e.constant());
        e.poke();
        assert!(e.quotient() < e.constant() * 0.8);
        e.m.advance(crate::dt!(20.));
        let q = avg(&mut e);
        assert!((q / e.constant() - 1.).abs() < 0.08, "{q}");
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;
    use crate::chem::bench::{FLASH_FRAMES, FLASHES, glyphs, quotient_place, reacting};

    #[test]
    fn the_flask_holds_a_glyph_for_every_few_molecules_and_the_needle_is_at_q() {
        let mut e = Equilibrium::new(5);
        for _ in 0..30 {
            e.step(crate::dt!(0.1));
        }
        let kinds = reacting(&e.m, EQ_PER);
        for (i, (n, _)) in kinds.iter().enumerate() {
            assert_eq!(*n, glyphs(e.m.count(i), EQ_PER));
        }
        let mut stage = Stage::default();
        e.draw(&mut stage);
        let q = format!("Q {}", crate::short(e.quotient()));
        assert!(stage.tags.iter().any(|t| t.text == q), "{q}");
        assert!((quotient_place(e.constant(), e.constant()) - 0.5).abs() < 1e-6);
        assert!(quotient_place(e.constant() * 10., e.constant()) > 0.999);
        // The solution is as coloured as the share made into C.
        assert!((f64::from(e.flask().strength) - e.made()).abs() < 1e-6);
    }

    #[test]
    fn the_flashes_are_the_steps_the_model_took_and_both_ways_go_on_at_balance() {
        let mut e = Equilibrium::new(6);
        for _ in 0..600 {
            e.step(crate::dt!(1. / 60.));
        }
        // At balance, over a stretch, as many forward steps as backward ones.
        let (mut fwd, mut back) = (0usize, 0usize);
        for _ in 0..600 {
            let before = e.m.e.fired.clone();
            e.step(crate::dt!(1. / 60.));
            let flashes = e.flashes();
            // A flash for every step whose ordinal is a whole multiple of the share a flash
            // stands for, here as many as a glyph is molecules.
            let per = e.flash_per();
            assert_eq!(per, EQ_PER);
            let new = |way: usize, slot: usize| {
                flashes
                    .iter()
                    .filter(|f| f.age == 0 && f.slot == slot)
                    .count() as u64
                    == e.m.e.fired[way] / per - before[way] / per
            };
            assert!(new(0, 2) && new(1, 0));
            fwd += flashes.iter().filter(|f| f.age == 0 && f.slot == 2).count();
            back += flashes.iter().filter(|f| f.age == 0 && f.slot == 0).count();
            // Nothing older than the flash lasts.
            assert!(flashes.iter().all(|f| f.age < FLASH_FRAMES));
        }
        assert!(fwd > 200 && back > 200, "{fwd} {back}");
        assert!((fwd as f64 / back as f64 - 1.).abs() < 0.15, "{fwd} {back}");
        // When steps come fast a flash stands for more of them, so no more than so many light.
        let mut fast = Equilibrium::with(Equilibrium::new(6).m, 40., 30.);
        for _ in 0..120 {
            fast.step(crate::dt!(1. / 60.));
        }
        let per = fast.flash_per();
        assert!(per > EQ_PER && fast.lately() / per <= FLASHES, "{per}");
        assert!(fast.flashes().len() as u64 <= 2 * FLASHES + 2 * FLASH_FRAMES as u64);
    }
}
