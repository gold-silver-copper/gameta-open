use crate::Switch;
use crate::kit;
use crate::math::Coin;
use crate::math::TwoState;
use crate::math::functions::exp;
use crate::phys::R;
use crate::phys::thermal::boltzmann;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Dice, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider,
    Stage, Trace, curve, ink,
};

/// A strand copied base by base: the base taken at each place is whichever is held there.
/// Every base comes to the place as readily; the right one is held better, letting go
/// e^(ΔΔG/RT) times less often: the wrong one's hold over the right one's is the Boltzmann
/// factor of how much better the right one holds (its own law, called).
#[derive(Clone)]
pub struct Copying {
    /// The right base at a place: held (on) or not.
    pub right: TwoState,
    /// One of the three wrong bases at a place.
    pub wrong: TwoState,
    /// The base taken: a coin thrown with the wrong bases' share of what is held.
    pub pick: Coin,
    /// How much better the right base holds.
    pub gap: Q<KilojoulePerMole>,
    pub better: bool,
    /// Whether a held base lets go again.
    pub letting_go: bool,
    pub template: Vec<u8>,
    pub copy: Vec<(u8, bool)>,
    pub copied: u64,
    pub errors: u64,
    pub clock: f64,
    pub dice: Dice,
    /// The wrong bases let go since the rates were set, and the time held bases have spent
    /// held since (base-seconds).
    pub let_go: (u64, Q<Second>),
}

const GAP: Slider<KilojoulePerMole> = Slider::new(
    0,
    Range::new("how much better the right base holds", 4., 16., 8.).sym("ΔΔG"),
);
pub const COPY_PARAMS: &[Param] = &[GAP.param];
const SHARE: Q<Pure> = Q::new(1.);
const KJ_MOL: Q<KilojoulePerMole> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
const PER_SECOND: Q<PerSecond> = Q::new(1.);
/// A held wrong base's letting go, counted.
const LETTING_GO: &str = "a held wrong base letting go, a second";
/// The row the gate judges: the wrong bases among those copied.
const WRONG_ONES: &str = "wrong ones";
/// Body heat, K; how well a base is held at all (its balance constant); bases a strand.
pub const BODY: f64 = 310.;
pub const HOLD: f64 = 0.05;
pub const STRAND: usize = 40;

impl Copying {
    pub fn new(seed: u64) -> Self {
        let crowd = |seed: u64| {
            let mut t = TwoState::new(seed);
            t.n = 1500;
            t.held = true;
            t.e.refill(&[1500, 0]);
            t
        };
        let mut dice = Dice::new(seed ^ 77);
        let template = (0..STRAND).map(|_| dice.below(4) as u8).collect();
        let mut c = Self {
            right: crowd(seed),
            wrong: crowd(seed + 1),
            pick: Coin::new(seed + 2),
            gap: GAP.start(),
            better: true,
            letting_go: true,
            template,
            copy: Vec::new(),
            copied: 0,
            errors: 0,
            clock: 0.,
            dice,
            let_go: (0, Q::new(0.)),
        };
        c.tune();
        c
    }
    /// The wrong base's hold over the right one's: the Boltzmann factor of the gap, e^(−ΔΔG/RT)
    /// (both a mole, in kJ/mol); no better hold, 1.
    pub fn factor(&self) -> f64 {
        if self.better {
            boltzmann(self.gap.value(), R * BODY)
        } else {
            1.
        }
    }
    /// The wrong base's hold over the right one's at the gap set, worked apart for the law:
    /// e^(−ΔΔG/RT) by the exponential.
    pub fn gap_factor(&self) -> f64 {
        exp(-self.gap.value() / (R * BODY))
    }
    /// How often a held wrong base lets go, counted (its let-goes over the time bases were
    /// held), against the rate a right one lets go at over the Boltzmann factor worked apart:
    /// each let-go a chance event, so the count spreads by its square root.
    fn letting_go_row(&self) -> Observable {
        let gone = (self.wrong.e.fired.get(1).copied().unwrap_or(0)).saturating_sub(self.let_go.0);
        let held = self.let_go.1.value().max(1e-9);
        let law = if self.letting_go {
            1. / self.gap_factor()
        } else {
            0.
        };
        let rate = gone as f64 / held;
        Row::new(LETTING_GO, PER_SECOND * rate)
            .against(PER_SECOND * law)
            .spread(PER_SECOND * ((gone.max(1) as f64).sqrt() / held))
            .row()
            .waiting_if(gone == 0)
    }
    /// The rates each crowd is set to: a base comes as readily to either; the wrong one lets
    /// go as many times more often as it holds less well.
    fn rates(&self) -> [(f64, f64); 2] {
        let go = if self.letting_go { 1. } else { 0. };
        [(HOLD, go), (HOLD, go / self.factor())]
    }
    /// Each crowd's rates, but a kind of hop its own switch has taken away (held, by the gate
    /// or a viewer inside) at no rate.
    fn set_rates(&mut self) {
        let rates = self.rates();
        for (t, (on, off)) in [&mut self.right, &mut self.wrong].into_iter().zip(rates) {
            let [hop_on, hop_back] = t.hops;
            t.e.set_rate(0, if hop_on { on } else { 0. });
            t.e.set_rate(1, if hop_back { off } else { 0. });
        }
    }
    pub fn tune(&mut self) {
        self.clock = 0.;
        let rates = self.rates();
        for (t, (_, off)) in [&mut self.right, &mut self.wrong].into_iter().zip(rates) {
            t.e.set_rate(0, HOLD);
            t.e.set_rate(1, off);
            // Bases have come and gone at the place before the copying starts: as many held
            // as its balance holds.
            let k = HOLD / off.max(1e-12);
            let held = (1500. * k / (1. + k)).round().min(1500.) as u64;
            t.e.refill(&[1500 - held, held]);
        }
        self.copied = 0;
        self.errors = 0;
        self.copy.clear();
        self.let_go = (self.wrong.e.fired.get(1).copied().unwrap_or(0), Q::new(0.));
    }
    /// The law: the chance a base is copied wrong, the three wrong bases' share of what is
    /// held when each holding is at its balance.
    pub fn law(&self) -> f64 {
        let held = |k: f64| k / (1. + k);
        let (r, w) = (held(HOLD), held(HOLD * self.gap_factor()));
        3. * w / (r + 3. * w)
    }
    /// Copy one more base (when one is held at all).
    pub fn copy_one(&mut self) {
        let (r, w) = (self.right.share_on(), self.wrong.share_on());
        if r + 3. * w <= 0. {
            return;
        }
        self.pick.p = 3. * w / (r + 3. * w);
        let wrong = self.pick.flip();
        if self.copy.len() >= STRAND {
            self.copy.clear();
            self.template = (0..STRAND).map(|_| self.dice.below(4) as u8).collect();
        }
        let base = self.template.get(self.copy.len()).copied().unwrap_or(0);
        // The partner of a base is three less it; a wrong one is any of the other three.
        let pair = 3 - base;
        let put = if wrong {
            (pair + 1 + self.dice.below(3) as u8) % 4
        } else {
            pair
        };
        self.copy.push((put, wrong));
        self.copied += 1;
        self.errors += u64::from(wrong);
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        self.set_rates();
        self.right.e.advance(dt, 100_000);
        let before = self.wrong.e.count(1) as f64;
        self.wrong.e.advance(dt, 100_000);
        // The wrong bases held over the step, as the mean of its two ends.
        let held = (before + self.wrong.e.count(1) as f64) / 2.;
        self.let_go.1 = self.let_go.1 + SECOND * (held * dt.s());
        self.clock += dt.s() * 16.;
        while self.clock >= 1. {
            self.clock -= 1.;
            self.copy_one();
        }
    }
}

/// The helix in the scene: a pair's rise and the radius (B-DNA's 0.34 nm and 1 nm, at
/// 0.45 of the scene's lengths a nanometre).
const RISE: f32 = 0.34 * 0.45;
const HELIX_R: f32 = 0.45;

impl Model for Copying {
    fn set(&mut self, values: &[f64]) {
        let g = GAP.read(values);
        if g != self.gap {
            self.gap = g;
            self.tune();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.better {
            self.better = on;
            self.tune();
        }
        if index == 1 && on != self.letting_go {
            self.letting_go = on;
            self.tune();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let n = self.copied.max(1) as f64;
        let law = self.law();
        // Each base copied a trial, wrong with the law's chance.
        let wrong = Count::new(WRONG_ONES, self.errors, "bases")
            .of_trials(self.copied, law)
            .row();
        vec![
            // None wrong yet, within chance: none measured.
            wrong.waiting_if(crate::none_yet(self.errors as f64, law, self.copied as f64)),
            Row::new(
                "wrong, of the bases copied",
                SHARE * (self.errors as f64 / n),
            )
            .row(),
            Count::new("bases copied", self.copied, "bases").row(),
            self.letting_go_row(),
            Row::new(
                "a wrong base's hold, over the right one's",
                SHARE * self.factor(),
            )
            .row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The strand above, its copy growing under it: partners share a pair of inks, a
        // wrong base is ringed.
        let inks = [ink::COOL, ink::GREEN, ink::GOLD, ink::WARM];
        let w = 1.3 / STRAND as f32;
        for (i, b) in self.template.iter().enumerate() {
            let x = 0.15 + i as f32 * w;
            let c = inks.get(*b as usize).copied().unwrap_or(ink::INK);
            stage.rect([x + 0.003, 0.3], [x + w - 0.003, 0.42], 0.004, c, 0.9, 0.2);
            if let Some((put, wrong)) = self.copy.get(i) {
                let c = inks.get(*put as usize).copied().unwrap_or(ink::INK);
                stage.rect([x + 0.003, 0.46], [x + w - 0.003, 0.58], 0.004, c, 0.9, 0.2);
                if *wrong {
                    stage.ring([x + w / 2., 0.52], w * 0.75, 0.004, ink::HOT, 1., 1.);
                } else {
                    stage.line(
                        [x + w / 2., 0.42],
                        [x + w / 2., 0.46],
                        0.0015,
                        ink::MUTED,
                        0.8,
                        0.,
                    );
                }
            }
        }
        let at = 0.15 + self.copy.len() as f32 * w;
        stage.ring([at + w / 2., 0.52], w * 0.9, 0.003, ink::INK, 0.9, 0.5);
        stage.tag([0.15, 0.24], "the strand", ink::MUTED, Anchor::Start);
        stage.tag(
            [0.15, 0.66],
            "its copy; a wrong base is ringed in red",
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [0.15, 0.82],
            format!("{} wrong in {} copied", self.errors, self.copied),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let law = curve(4., 16., 60, |g| {
            let mut c = self.clone();
            c.gap = KJ_MOL * g;
            c.better = true;
            c.law()
        });
        let n = self.copied.max(1) as f64;
        Plot {
            x: Axis::new("how much better the right base holds", 4., 16.)
                .of::<crate::units::KilojoulePerMole>(),
            y: Axis::new("wrong, of the bases copied", 0., 0.4).word("share"),
            series: vec![
                Series::measured(
                    "counted",
                    Trace::Dots,
                    vec![[self.gap.value(), self.errors as f64 / n]],
                    ink::HOT,
                ),
                Series::theory("the law", Trace::Line, law),
            ],
        }
    }
    fn poke(&mut self) {
        self.tune();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        let x = 0.15 + (self.copy.len() as f32 + 0.5) * 1.3 / STRAND as f32;
        vec![Some([x, 0.52]), None, None]
    }
    /// The template as a double helix with the copy grown along it base by base as the model
    /// lays them, each wrong base glowing and bent away from its partner; the polymerase
    /// where the copy grows.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "helix",
            View {
                at: [0., 0., 0.],
                distance: 6.6,
                yaw: 0.18,
                pitch: 0.3,
            },
        );
        s.put(0, self.template.len() as f32);
        s.put(1, self.copy.len() as f32);
        s.put(2, RISE);
        s.put(3, HELIX_R);
        for (i, b) in self.template.iter().enumerate() {
            s.put(8 + i, f32::from(*b));
        }
        for (i, (b, wrong)) in self.copy.iter().enumerate() {
            s.put(60 + i, f32::from(*b));
            s.put(110 + i, if *wrong { 1. } else { 0. });
        }
        let x = |i: f32| (i - (self.template.len() as f32 - 1.) * 0.5) * RISE;
        let grow = self.copy.len() as f32;
        if self.copy.len() < self.template.len() && !self.copy.is_empty() {
            s.label([x(grow), HELIX_R * 1.9, 0.], "polymerase", ink::PINK);
        }
        kit::note(&mut s.flat, "the strand and its copy");
        s.flat.tag(
            [1.54, 0.07],
            format!("{} wrong in {} copied", self.errors, self.copied),
            ink::INK,
            Anchor::End,
        );
        s.flat.tag(
            [0.06, 0.93],
            "wrong base: glowing red",
            ink::HOT,
            Anchor::Start,
        );
        s.spots = vec![Some([x(grow), 0., 0.]), None, None];
        Some(s)
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![
            ("two-state", &self.right),
            ("two-state", &self.wrong),
            ("coin", &self.pick),
        ]
    }
    // The gate's and a viewer's hand on the crowds and the coin: their switches only, as the
    // copying sets their rates and the coin's chance itself.
    crate::inside!(switch: right, wrong, pick);
}

pub const COPYING: Lens = Lens {
    scale: Some(-9),
    params: COPY_PARAMS,
    switches: &[
        Switch::part(
            "the right base's better hold",
            "boltzmann-factor",
            &[WRONG_ONES],
        ),
        Switch::part("a held base letting go", "two-state", &[WRONG_ONES]),
    ],
    poke: Some("Count afresh"),
    ..super::spine::lens_of("copying", "1B", |seed| Box::new(Copying::new(seed)))
};

#[cfg(test)]
mod solid_tests {
    use super::*;

    #[test]
    fn the_helix_holds_the_template_and_the_copy_as_laid_with_its_wrong_bases() {
        let mut c = Copying::new(4);
        for _ in 0..25 {
            c.copy_one();
        }
        let s = c.solid().unwrap();
        let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
        assert_eq!(d(0) as usize, c.template.len());
        assert_eq!(d(1) as usize, c.copy.len());
        for (i, b) in c.template.iter().enumerate() {
            assert_eq!(d(8 + i), f32::from(*b));
        }
        for (i, (b, wrong)) in c.copy.iter().enumerate() {
            assert_eq!(d(60 + i), f32::from(*b));
            assert_eq!(d(110 + i) == 1., *wrong);
            // A right base is the partner: three less its template base.
            if !wrong {
                assert_eq!(*b, 3 - c.template[i]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run the student starts again owes nothing of the last one's trial: a step of less
    /// than a trial leaves a part of one owed, and the push clears it.
    #[test]
    fn a_push_owes_no_part_of_a_trial() {
        let mut m = Copying::new(1);
        m.step(crate::dt!(1e-4));
        assert!(m.clock > 0.);
        m.poke();
        assert_eq!(m.clock, 0.);
    }
    #[test]
    fn copying_errs_as_the_wrong_bases_share_of_the_holding() {
        let run = |gap: f64, better: bool| {
            let mut c = Copying::new(4);
            c.switch(0, better);
            c.set(&[gap]);
            c.advance(crate::dt!(5.));
            c.copied = 0;
            c.errors = 0;
            for _ in 0..2000 {
                c.advance(crate::dt!(0.05));
            }
            (c.errors as f64 / c.copied.max(1) as f64, c.law(), c.copied)
        };
        let (loose, law_loose, n) = run(5., true);
        assert!(n > 1000);
        assert!((loose - law_loose).abs() < 0.06, "{loose} {law_loose}");
        let (tight, law_tight, _) = run(12., true);
        assert!(law_tight < 0.03 && tight < 0.06, "{tight} {law_tight}");
        // Held no better, a wrong base is taken three times in four; the law still holds the
        // gap set.
        let (none, law_none, _) = run(8., false);
        assert!(law_none < 0.2 && (none - 0.75).abs() < 0.08, "{none}");
    }
}
