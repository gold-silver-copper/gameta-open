use crate::Switch;
use crate::math::Counts;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink,
    value,
};

/// Two genes on one chromosome: crossovers fall between them by chance, and an odd number
/// of them gives a new mixture.
#[derive(Clone)]
pub struct Linkage {
    /// The crossovers between the two genes, counted meiosis by meiosis.
    pub crossovers: Counts,
    pub distance: f64,
    pub doubles: bool,
    /// Whether crossovers fall by chance, each on its own (Poisson's); without it they fall
    /// evenly spaced a morgan apart, at a place along the chromosome set by chance (full
    /// interference).
    pub chance: bool,
    pub dice: Dice,
    /// Meioses owed while the crossovers fall evenly.
    pub owed: crate::Carry,
    pub prev: Vec<usize>,
    pub recent: Vec<u8>,
    pub tried: Vec<[f64; 2]>,
}

/// Meioses the scene shows, newest in front.
pub const MEIOSES: usize = 8;

// It starts with the genes far enough apart that a second crossover is common.
pub const LINK_PARAMS: &[Param] = &[Param::new("the genes apart", 1., 150., 50.).word("cM")];

impl Linkage {
    pub fn new(seed: u64) -> Self {
        Self {
            crossovers: Counts::new(seed, crate::rate!(1.), crate::step!(0.5), true),
            distance: 50.,
            doubles: true,
            chance: true,
            dice: Dice::new(seed ^ 0x11c0),
            owed: crate::Carry::default(),
            prev: Vec::new(),
            recent: Vec::new(),
            tried: Vec::new(),
        }
    }
    /// The law (Haldane): crossovers fall as Poisson's, an odd number recombines:
    /// ½ (1 − e^(−2d)), d in morgans.
    pub fn law_at(cm: f64) -> f64 {
        0.5 * (1. - (-2. * cm / 100.).exp())
    }
    /// The share of gametes that are new mixtures.
    pub fn share(&self) -> f64 {
        let n = self.crossovers.windows().max(1) as f64;
        let new: usize = self
            .crossovers
            .tally()
            .iter()
            .enumerate()
            .filter(|(k, _)| if self.doubles { k % 2 == 1 } else { *k >= 1 })
            .map(|(_, c)| *c)
            .sum();
        new as f64 / n
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        if self.chance {
            self.crossovers.step(dt);
        } else {
            // Thirty meioses a second, as the counter makes its own; each a window holding
            // the crossovers that fall evenly spaced into it.
            for _ in 0..crate::kit::trials(&mut self.owed, dt, crate::rate!(30.)) {
                let k = (self.distance / 100. + self.dice.unit()).floor() as usize;
                self.crossovers.feed(k, crate::dt!(1e-9));
                let w = self.crossovers.window();
                self.crossovers.feed(0, w.dt());
            }
        }
        // The meioses just counted, by how many crossovers each had.
        let tally = self.crossovers.tally().to_vec();
        for (k, c) in tally.iter().enumerate() {
            let before = self.prev.get(k).copied().unwrap_or(0);
            for _ in before..*c {
                self.recent.push(k.min(9) as u8);
            }
        }
        self.prev = tally;
        let over = self.recent.len().saturating_sub(200);
        self.recent.drain(..over);
        if self.crossovers.windows() > 300 {
            let p = [self.distance, self.share()];
            crate::kit::keep(&mut self.tried, p, 2.);
        }
    }
    pub fn clear(&mut self) {
        self.owed = crate::Carry::default();
        self.crossovers
            .set_window(crate::Step::new(self.distance / 100.).unwrap_or(crate::Step::ONE));
        self.crossovers.clear();
        self.prev.clear();
        self.recent.clear();
    }
}

impl Model for Linkage {
    fn set(&mut self, values: &[f64]) {
        let d = value(values, LINK_PARAMS, 0);
        if d != self.distance {
            self.distance = d;
            self.clear();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.doubles {
            self.doubles = on;
            self.tried.clear();
        }
        if index == 1 && on != self.chance {
            self.chance = on;
            self.tried.clear();
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let meioses = self.crossovers.windows();
        let n = meioses.max(1) as f64;
        let law = Self::law_at(self.distance);
        // None of a kind (a new mixture; a crossover) yet, within chance: none measured.
        let m = meioses as f64;
        let k = self.share() * m;
        vec![
            Observable::share("new mixtures among the gametes", "share", k, m, law),
            Observable::new("crossovers between them, a meiosis", self.crossovers.mean())
                .against(self.distance / 100.)
                .spread((self.distance / 100. / n).sqrt())
                .waiting_if(crate::none_yet(
                    self.crossovers.mean() * m,
                    1. - (-self.distance / 100.).exp(),
                    m,
                )),
            Observable::new("meioses", meioses as f64),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The pair of chromosomes with the two genes marked; under them the latest
        // gametes, a new mixture in gold.
        let (x0, x1) = (0.15f32, 1.45f32);
        let a = x0 + 0.1;
        let b = a + (x1 - x0 - 0.2) * (self.distance / 150.) as f32;
        for (y, c) in [(0.22f32, ink::COOL), (0.3, ink::WARM)] {
            stage.rect([x0, y - 0.022], [x1, y + 0.022], 0.02, c, 0.7, 0.2);
        }
        for x in [a, b] {
            stage.line([x, 0.17], [x, 0.35], 0.003, ink::INK, 0.9, 0.3);
        }
        stage.tag([a, 0.13], "A", ink::INK, Anchor::Middle);
        stage.tag([b, 0.13], "B", ink::INK, Anchor::Middle);
        // The last meiosis's crossovers, as crosses between the genes.
        let k = self.recent.last().copied().unwrap_or(0);
        for i in 0..k {
            let x = a + (b - a) * (f32::from(i) + 0.5) / f32::from(k.max(1));
            stage.line(
                [x - 0.012, 0.225],
                [x + 0.012, 0.295],
                0.003,
                ink::GOLD,
                1.,
                0.8,
            );
            stage.line(
                [x - 0.012, 0.295],
                [x + 0.012, 0.225],
                0.003,
                ink::GOLD,
                1.,
                0.8,
            );
        }
        let n = self.recent.len();
        stage.grid([x0, 0.46], [x1, 0.9], 200, |i| {
            let k = *self.recent.get(i)?;
            let new = if self.doubles { k % 2 == 1 } else { k >= 1 };
            let newest = i + 1 == n;
            Some(if new {
                (ink::GOLD, 1., if newest { 1.2 } else { 0.5 })
            } else {
                (ink::DIM, 0.9, if newest { 0.5 } else { 0. })
            })
        });
        stage.tag(
            [x0, 0.42],
            "gametes: gold where A and B have changed partners",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let mut pts = self.tried.clone();
        if self.crossovers.windows() > 30 {
            pts.push([self.distance, self.share()]);
        }
        Plot {
            x: Axis::new("the genes apart", 0., 150.).word("cM"),
            y: Axis::new("new mixtures", 0., 0.8).word("share"),
            series: vec![
                Series::measured("counted", Trace::Dots, pts, ink::GOLD),
                Series::law("the law", 0., 150., 80, Self::law_at),
                Series::theory(
                    "the distance itself",
                    Trace::Line,
                    vec![[0., 0.], [80., 0.8]],
                )
                .tinted(ink::DIM),
            ],
        }
    }
    fn poke(&mut self) {
        self.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.4, 0.26])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("poisson", &self.crossovers)]
    }
    /// The latest meioses in three dimensions, a pair of chromatids each (one from each
    /// parent), gene B as far from gene A as the genes are apart, the chromatids meeting and
    /// swapping at each crossover the model counted, evenly spaced between the genes.
    /// `D(1)` gene B's place, `D(16 + r)` row r's crossovers (−1 none yet).
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "chromosomes",
            View {
                at: [0.2, 0., 0.3],
                distance: 4.2,
                yaw: 0.15,
                pitch: 0.75,
            },
        );
        let b = -1.6 + (2.2 - -1.6 - 0.2) * (self.distance / 150.) as f32;
        s.put(1, b);
        let latest: Vec<u8> = self.recent.iter().rev().take(MEIOSES).copied().collect();
        for r in 0..MEIOSES {
            // Row MEIOSES - 1 is nearest the eye: the newest.
            let k = latest.get(MEIOSES - 1 - r).map_or(-1., |k| f32::from(*k));
            s.put(16 + r, k);
        }
        let new = latest.iter().filter(|k| *k % 2 == 1).count();
        s.label([-1.6, 0.25, -1.6], "A", ink::INK);
        s.label([b, 0.25, -1.6], "B", ink::INK);
        s.key(&[
            (
                format!("{new} of the latest {} new mixtures", latest.len()),
                ink::GOLD,
            ),
            (
                format!("genes {} cM apart", crate::short(self.distance)),
                ink::MUTED,
            ),
        ]);
        s.spots = vec![Some([(b - 1.6) / 2., 0., 1.4])];
        Some(s)
    }
}

pub const LINKAGE: Lens = Lens {
    scale: Some(-6),
    built_from: &["poisson"],
    params: LINK_PARAMS,
    switches: &[
        Switch::term(
            "a second crossover undoing the first",
            &["new mixtures among the gametes"],
        ),
        Switch::part(
            "crossovers falling by chance",
            "poisson",
            &["new mixtures among the gametes"],
        ),
    ],
    poke: Some("Count afresh"),
    ..Lens::new(
        "linkage",
        "Two genes on one chromosome",
        Level::Biology,
        "1C",
        |seed| Box::new(Linkage::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// With crossovers falling evenly (their own clock of thirty meioses a second), a run
    /// started again owes nothing of the last meiosis: 1.6 meioses, a new distance, then half
    /// a meiosis: none.
    #[test]
    fn evenly_falling_crossovers_started_again_owe_no_part_of_a_meiosis() {
        let mut m = Linkage::new(1);
        m.switch(1, false);
        m.advance(crate::dt!(1.6 / 30.));
        assert_eq!(m.crossovers.windows(), 1);
        m.set(&[80.]);
        m.advance(crate::dt!(0.5 / 30.));
        assert_eq!(m.crossovers.windows(), 0);
    }

    #[test]
    fn each_row_crosses_over_as_often_as_its_meiosis_did() {
        let mut l = Linkage::new(5);
        for _ in 0..60 {
            l.step(crate::dt!(0.1));
            let s = l.solid().unwrap();
            let latest: Vec<u8> = l.recent.iter().rev().take(MEIOSES).copied().collect();
            for (j, k) in latest.iter().enumerate() {
                let row = MEIOSES - 1 - j;
                assert_eq!(s.data.get(16 + row).copied(), Some(f32::from(*k)));
            }
        }
    }
    #[test]
    fn new_mixtures_follow_the_map_function_and_never_pass_a_half() {
        let run = |cm: f64, doubles: bool| {
            let mut l = Linkage::new(6);
            l.set(&[cm]);
            l.switch(0, doubles);
            for _ in 0..6000 {
                l.advance(crate::dt!(1. / 60.));
            }
            (l.share(), Linkage::law_at(cm), l.crossovers.windows())
        };
        let (near, law_near, n) = run(10., true);
        assert!(n > 2500);
        assert!(
            (near - law_near).abs() < 0.02 && (law_near - 0.0906).abs() < 1e-3,
            "{near}"
        );
        let (far, law_far, _) = run(150., true);
        assert!((far - law_far).abs() < 0.035 && law_far < 0.5, "{far}");
        // Counting every crossover as a new mixture passes a half.
        let (all, _, _) = run(150., false);
        assert!(all > 0.7, "{all}");
    }
    #[test]
    fn crossovers_spaced_evenly_follow_the_distance_itself_not_haldane() {
        let mut l = Linkage::new(7);
        l.switch(1, false);
        for _ in 0..3000 {
            l.advance(crate::dt!(1. / 60.));
        }
        // Full interference: half a morgan apart, exactly one crossover half the time.
        let (got, n) = (l.share(), l.crossovers.windows() as f64);
        assert!(n > 1400., "{n}");
        assert!((got - 0.5).abs() < 0.04, "{got}");
        assert!((l.crossovers.mean() - 0.5).abs() < 0.04);
        assert!(got - Linkage::law_at(50.) > 0.12);
    }
}
