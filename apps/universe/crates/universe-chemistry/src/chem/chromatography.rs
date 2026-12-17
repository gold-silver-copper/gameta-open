use crate::math::TwoState;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Trace, ink,
};

/// Two kinds of molecule carried up a plate by a solvent: each moves only while it is in
/// the solvent, so each climbs its own share of the way.
#[derive(Clone)]
pub struct Chromatography {
    /// Each kind's molecules: in the solvent (on) or held by the plate.
    pub first: TwoState,
    pub second: TwoState,
    pub leaves: (Q<PerSecond>, Q<PerSecond>),
    /// How far the solvent and each kind's spot have climbed.
    pub front: Q<Centimetre>,
    pub spots: [Q<Centimetre>; 2],
    pub rest: Q<Second>,
}

const FIRST: Slider<PerSecond> = Slider::new(
    0,
    Range::new("first kind leaves the plate", 0.2, 5., 3.).log(),
);
const SECOND_KIND: Slider<PerSecond> = Slider::new(
    1,
    Range::new("second kind leaves the plate", 0.2, 5., 0.5).log(),
);
pub const CHROM_PARAMS: &[Param] = &[FIRST.param, SECOND_KIND.param];
/// The chance a second a molecule in the solvent is held again; the solvent's climb; the
/// plate's height.
pub const HELD: Q<PerSecond> = Q::new(1.);
pub const CLIMB: Q<CentimetrePerSecond> = Q::new(0.5);
pub const PLATE: Q<Centimetre> = Q::new(8.);
pub const CROWD: u64 = 800;
const SECOND: Q<Second> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);
const CM: Q<Centimetre> = Q::new(1.);
const PER_SECOND: Q<PerSecond> = Q::new(1.);
/// The least spread a spot's share is judged within (the plate's grain).
const GRAIN: f64 = 0.004;

impl Chromatography {
    pub fn new(seed: u64) -> Self {
        let crowd = |seed| {
            let mut t = TwoState::new(seed);
            t.n = CROWD;
            t.held = true;
            t
        };
        let mut c = Self {
            first: crowd(seed),
            second: crowd(seed + 1),
            leaves: (FIRST.start(), SECOND_KIND.start()),
            front: PLATE * 0.,
            spots: [PLATE * 0.; 2],
            rest: SECOND * 0.,
        };
        c.again();
        c
    }
    /// Whether the plate holds the molecules again: the crowds' own hop back.
    pub fn holding(&self) -> bool {
        self.first.hops[1] && self.second.hops[1]
    }
    /// The law: the share of the solvent's climb a kind makes, its share of time in the
    /// solvent, a / (a + b).
    pub fn law(leaves: Q<PerSecond>) -> Q<Pure> {
        (leaves / (leaves + HELD)).to()
    }
    pub fn again(&mut self) {
        for (t, a) in [
            (&mut self.first, self.leaves.0),
            (&mut self.second, self.leaves.1),
        ] {
            let back = if t.hops[1] { HELD.value() } else { 0. };
            // Spotted on the plate already at balance between solvent and plate.
            let a = a.value();
            let on = (CROWD as f64 * a / (a + back)).round() as u64;
            t.e.refill(&[CROWD - on, on]);
        }
        (self.front, self.spots, self.rest) = (PLATE * 0., [PLATE * 0.; 2], SECOND * 0.);
    }
    pub fn advance(&mut self, dt: Q<Second>) {
        let left = crate::Dt::new(dt.value()).unwrap_or_default();
        let mut left = crate::bounded(left, crate::step!(0.02));
        while left.s() > 1e-12 && self.front < PLATE {
            let h = left.at_most(0.02);
            left -= h;
            // Each crowd hops by its own hops: one taken away happens at no rate.
            for (t, a) in [
                (&mut self.first, self.leaves.0),
                (&mut self.second, self.leaves.1),
            ] {
                let [on, back] = t.hops;
                t.e.set_rate(0, if on { a.value() } else { 0. });
                t.e.set_rate(1, if back { HELD.value() } else { 0. });
                t.e.advance(h, 100_000);
            }
            let climbed = CLIMB * SECOND * h.s();
            self.front = self.front + climbed.to();
            let shares = [self.first.share_on(), self.second.share_on()];
            for (s, share) in self.spots.iter_mut().zip(shares) {
                *s = *s + climbed.to::<Centimetre>() * share;
            }
        }
    }
    /// Each spot's climb over the solvent's.
    pub fn ratios(&self) -> [Q<Pure>; 2] {
        let front = self.front.value().max(1e-9);
        self.spots.map(|s| ONE * (s.value() / front))
    }
}

impl Model for Chromatography {
    fn set(&mut self, values: &[f64]) {
        let v = (FIRST.read(values), SECOND_KIND.read(values));
        if v != self.leaves {
            self.leaves = v;
            self.again();
        }
    }
    /// The plate holding them: both crowds' own hop back.
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.holding() {
            self.first.switch(1, on);
            self.second.switch(1, on);
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if self.front < PLATE {
            self.advance(SECOND * (dt.s() * 1.6));
        } else {
            self.rest = self.rest + SECOND * dt.s();
            if self.rest > SECOND * 2. {
                self.again();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let r = self.ratios();
        // The crowd's share in the solvent wanders; over the climb so far it averages down.
        // A molecule's in-or-held forgets itself at the rate it leaves plus the rate it is
        // held again, so over a time T its share in the solvent averages over T (a + b)/2
        // independent looks.
        let spread = |p: Q<Pure>, leaves: Q<PerSecond>| {
            let p = p.value();
            let climbing: Q<Second> = (self.front / CLIMB).to();
            let looks = (climbing.value() * (leaves + HELD).value() / 2.).max(1.);
            ONE * (p * (1. - p) / CROWD as f64 / looks).sqrt().max(GRAIN)
        };
        let (a, b) = (Self::law(self.leaves.0), Self::law(self.leaves.1));
        // The solvent not yet climbed: no spot's share of its climb measured.
        let unclimbed = self.front.value() <= 0.;
        vec![
            Row::new("first spot, of the solvent's climb", r[0])
                .against(a)
                .spread(spread(a, self.leaves.0))
                .row()
                .waiting_if(unclimbed),
            Row::new("second spot, of the solvent's climb", r[1])
                .against(b)
                .spread(spread(b, self.leaves.1))
                .row()
                .waiting_if(unclimbed),
            Row::new("solvent has climbed", self.front).row(),
        ]
    }
    /// A developing jar with its lid: the solvent pool at the bottom, the plate standing in
    /// it, wet as high as the model's solvent front, the pencil line at the start, and the
    /// two spots where the model has them, each with its Rf (its climb over the front's).
    fn draw(&self, stage: &mut Stage) {
        use crate::kit::{glass, light, liquid, pen};
        let (x0, x1, base) = (0.62f32, 0.98f32, 0.82f32);
        let y = |cm: Q<Centimetre>| base - 0.075 * cm.value() as f32;
        // The jar and its lid.
        let (j0, j1) = ([0.44f32, 0.12f32], [1.16f32, 0.94f32]);
        liquid(
            stage,
            [j0[0] + 0.01, 0.86],
            [j1[0] - 0.01, j1[1] - 0.008],
            ink::COOL,
            0.35,
        );
        // The plate: silica, wet below the front.
        stage.rect(
            [x0, y(PLATE) - 0.02],
            [x1, 0.9],
            0.004,
            [0.9, 0.9, 0.86],
            0.9,
            0.,
        );
        stage.rect(
            [x0, y(self.front)],
            [x1, 0.9],
            0.004,
            crate::kit::shade(ink::COOL, 0.3),
            0.5,
            0.,
        );
        stage.line(
            [x0, y(self.front)],
            [x1, y(self.front)],
            pen::FINE,
            light(ink::COOL, 0.3),
            0.9,
            0.4,
        );
        stage.line(
            [x0 + 0.02, base],
            [x1 - 0.02, base],
            pen::HAIR,
            [0.3, 0.3, 0.3],
            0.9,
            0.,
        );
        for (((sp, rf), c), x) in self
            .spots
            .iter()
            .zip(self.ratios())
            .zip([ink::GOLD, ink::PINK])
            .zip([0.74f32, 0.86])
        {
            for (r, a) in [(0.03f32, 0.25f32), (0.02, 0.5), (0.012, 0.9)] {
                stage.disc([x, y(*sp)], r, c, a, 0.2);
            }
            let rf = rf.value();
            stage.tag(
                [x1 + 0.04, y(*sp) + 0.01],
                format!("Rf {rf}", rf = crate::short(rf)),
                c,
                Anchor::Start,
            );
        }
        glass(stage, j0, j1);
        stage.rect(
            [j0[0] - 0.02, j0[1] - 0.03],
            [j1[0] + 0.02, j0[1]],
            0.008,
            light(ink::WALL, 0.2),
            1.,
            0.,
        );
        for cm in (0..=8).step_by(2) {
            let at = y(CM * f64::from(cm));
            stage.line([x0 - 0.02, at], [x0, at], pen::FINE, ink::MUTED, 0.8, 0.);
            stage.tag(
                [x0 - 0.03, at + 0.012],
                format!("{cm} cm"),
                ink::DIM,
                Anchor::End,
            );
        }
        stage.tag(
            [0.06, 0.07],
            format!("solvent front {} cm", crate::short(self.front.value())),
            ink::COOL,
            Anchor::Start,
        );
        stage.tag([0.06, 0.13], "first kind", ink::GOLD, Anchor::Start);
        stage.tag([0.06, 0.19], "second kind", ink::PINK, Anchor::Start);
    }
    fn plot(&self) -> Plot {
        let r = self.ratios().map(Q::value);
        Plot {
            x: Axis::new("leaves the plate", 0., 5.2).of::<crate::units::PerSecond>(),
            y: Axis::new("share of the solvent's climb", 0., 1.05),
            series: vec![
                Series::measured(
                    "the spots",
                    Trace::Dots,
                    vec![[self.leaves.0.value(), r[0]], [self.leaves.1.value(), r[1]]],
                    ink::GOLD,
                ),
                Series::law("the law", 0., 5.2, 80, |a| {
                    Self::law(PER_SECOND * a).value()
                }),
            ],
        }
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        let y = |cm: Q<Centimetre>| 0.82 - 0.075 * cm.value() as f32;
        vec![
            Some([0.74, y(self.spots[0])]),
            Some([0.86, y(self.spots[1])]),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("two-state", &self.first), ("two-state", &self.second)]
    }
    // The gate's and a viewer's hand on each crowd: its hops taken away, not its sliders
    // (the plate sets its rates and its count).
    crate::inside!(switch: first, second);
}

pub const CHROMATOGRAPHY: Lens = Lens {
    scale: Some(-2),
    params: CHROM_PARAMS,
    switches: &[Switch::part(
        "the plate holding them",
        "two-state",
        &["first spot, of the solvent's climb"],
    )],
    poke: Some("Spot it again"),
    ..super::spine::lens_of("chromatography", "5C", |seed| {
        Box::new(Chromatography::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_spot_climbs_its_share_of_time_in_the_solvent() {
        let law = |a: f64| Chromatography::law(Q::new(a)).value();
        let mut c = Chromatography::new(7);
        c.advance(SECOND * 100.);
        let r = c.ratios().map(Q::value);
        assert!(
            (r[0] - law(3.)).abs() < 0.02 && (law(3.) - 0.75).abs() < 1e-9,
            "{r:?}"
        );
        assert!((r[1] - law(0.5)).abs() < 0.02, "{r:?}");
        let mut free = Chromatography::new(7);
        free.switch(0, false);
        free.advance(SECOND * 100.);
        assert!(free.ratios().iter().all(|r| (r.value() - 1.).abs() < 1e-6));
    }

    #[test]
    fn each_spots_spread_is_how_far_it_wanders_by_chance() {
        // Over many plates, each spot's miss in its own spreads has a root mean square near
        // one: the slow kind (which forgets its state slowly) wanders the more.
        for (row, name) in [(0, "first spot"), (1, "second spot")] {
            let mut sum = 0.;
            let n = 40;
            for seed in 0..n {
                let mut c = Chromatography::new(100 + seed);
                c.advance(SECOND * 6.);
                let o = c.observables();
                let Some(r) = o.get(row) else {
                    panic!("{name}: no row");
                };
                let (Some(p), Some(sd)) = (r.predicted(), r.sd()) else {
                    panic!("{name}: no law or spread");
                };
                sum += ((r.value() - p) / sd).powi(2);
            }
            let rms = (sum / n as f64).sqrt();
            assert!((0.65..1.5).contains(&rms), "{name}: {rms}");
        }
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn each_spot_writes_its_climb_over_the_fronts() {
        let mut c = Chromatography::new(2);
        for _ in 0..40 {
            c.step(crate::dt!(0.1));
        }
        let mut stage = Stage::default();
        c.draw(&mut stage);
        for s in c.spots {
            let rf = format!("Rf {}", crate::short(s.value() / c.front.value()));
            assert!(stage.tags.iter().any(|t| t.text == rf), "{rf}");
        }
    }
}
