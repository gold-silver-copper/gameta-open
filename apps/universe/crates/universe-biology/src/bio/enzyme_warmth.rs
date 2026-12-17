use crate::Switch;
use crate::bio::folding::Folding;
use crate::phys::R;
use crate::units::*;
use crate::{Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

/// An enzyme in the warmth: each molecule works faster the warmer it is, until the warmth
/// undoes its fold.
#[derive(Clone)]
pub struct EnzymeWarmth {
    /// The enzyme molecules: folded or undone.
    pub proteins: Folding,
    pub kelvin: f64,
    pub barrier: f64,
    pub melt: f64,
    pub undoing: bool,
    pub tried: Vec<[f64; 2]>,
    pub made: f64,
}

pub const WARMTH_PARAMS: &[Param] = &[
    // It starts where the warmth has begun to undo the fold.
    Param::new("temperature", 290., 340., 320.)
        .of::<Kelvin>()
        .sym("T"),
    Param::new("barrier of its reaction", 30., 80., 50.).of::<KilojoulePerMole>(),
    Param::new("half undone at", 310., 340., 325.).of::<Kelvin>(),
];
/// The heat to undo the fold, kJ/mol.
pub const UNDO: f64 = 300.;
/// The rate that fills every place of the product's band in the scene.
pub const RATE_FULL: f64 = 4.;

impl EnzymeWarmth {
    pub fn new(seed: u64) -> Self {
        let mut proteins = Folding::new(seed);
        proteins.set(&[320., 325., UNDO]);
        Self {
            proteins,
            kelvin: 320.,
            barrier: 50.,
            melt: 325.,
            undoing: true,
            tried: Vec::new(),
            made: 0.,
        }
    }
    /// How many times faster a folded molecule works than at 310 K (Arrhenius).
    pub fn quicker(&self, kelvin: f64) -> f64 {
        (-self.barrier / R * (1. / kelvin - 1. / 310.)).exp()
    }
    /// The law: the rate, as a share of what all of them folded would do at 310 K.
    pub fn law_at(&self, kelvin: f64) -> f64 {
        self.quicker(kelvin) * self.proteins.law_at(kelvin)
    }
    /// The rate from the folded molecules counted.
    pub fn rate(&self) -> f64 {
        let folded = if self.undoing {
            self.proteins.folded()
        } else {
            1.
        };
        self.quicker(self.kelvin) * folded
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        self.proteins.advance(dt);
        self.made += self.rate() * dt.s();
        let p = [self.kelvin, self.rate()];
        crate::kit::keep(&mut self.tried, p, 1.);
    }
}

impl Model for EnzymeWarmth {
    fn set(&mut self, values: &[f64]) {
        let [kelvin, barrier, melt] = crate::kit::read(values, WARMTH_PARAMS);
        if (barrier, melt) != (self.barrier, self.melt) {
            self.tried.clear();
        }
        (self.kelvin, self.barrier, self.melt) = (kelvin, barrier, melt);
        self.proteins.set(&[kelvin, melt, UNDO]);
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.undoing {
            self.undoing = on;
            self.tried.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        // Where the law's rate is greatest, found by walking along it.
        let best = (2900..3400)
            .map(|k| f64::from(k) / 10.)
            .max_by(|a, b| self.law_at(*a).total_cmp(&self.law_at(*b)))
            .unwrap_or(310.);
        vec![
            Observable::new("rate, of all folded at 310 K", self.rate())
                .against(self.law_at(self.kelvin)),
            Observable::new("still folded", self.proteins.folded())
                .word("share")
                .against(self.proteins.law_at(self.kelvin)),
            Observable::new("works fastest at", best).of::<Kelvin>(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        self.proteins.draw(stage);
        // What it has made, running out at the foot as fast as the rate.
        for i in 0..12 {
            let f = ((self.made as f32 * 0.6 + i as f32) / 12.).rem_euclid(1.);
            stage.disc([0.2 + 1.2 * f, 0.94], 0.007, ink::GREEN, 0.9, 0.5);
        }
    }
    fn plot(&self) -> Plot {
        let top = (2900..3400)
            .map(|k| self.law_at(f64::from(k) / 10.))
            .fold(0., f64::max);
        let mut pts = self.tried.clone();
        pts.sort_by(|a, b| a[0].total_cmp(&b[0]));
        Plot {
            x: Axis::new("temperature", 290., 340.).of::<crate::units::Kelvin>(),
            y: Axis::new("rate, of all folded at 310 K", 0., top * 1.2),
            series: vec![
                Series::measured("measured", Trace::Dots, pts, ink::GREEN),
                Series::law("the law", 290., 340., 120, |t| self.law_at(t)),
            ],
        }
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.53])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("folding", &self.proteins)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        // The enzyme molecules folded or undone as the folding beneath counts them, and the
        // product they make streaming above, as dense as the rate, moved on by what is made.
        let mut s = self.proteins.solid_state(true);
        s.put(3, (self.rate() / RATE_FULL).min(1.) as f32);
        s.put(4, (self.made * 0.5) as f32);
        s.flat.tag(
            [0.06, 0.07 + 0.075 * 2.],
            format!("rate {} of all folded at 310 K", crate::short(self.rate())),
            ink::GREEN,
            crate::Anchor::Start,
        );
        s.spots = vec![Some([0., 0.1, 0.])];
        Some(s)
    }
    crate::inside!(proteins);
}

pub const ENZYME_WARMTH: Lens = Lens {
    scale: Some(-9),
    built_from: &["folding"],
    formula: Some("arrhenius"),
    params: WARMTH_PARAMS,
    switches: &[Switch::part(
        "warmth undoing the fold",
        "folding",
        &["rate, of all folded at 310 K"],
    )],
    ..Lens::new(
        "enzyme-warmth",
        "An enzyme in the warmth",
        Level::Biology,
        "1A",
        |seed| Box::new(EnzymeWarmth::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_scene_shows_the_folded_enzymes_and_the_rate_the_model_counts() {
        let mut e = EnzymeWarmth::new(5);
        for t in [300., 320., 335.] {
            e.set(&[t, 50., 325.]);
            e.step(crate::dt!(0.1));
            let Some(s) = e.solid() else {
                panic!("no solid")
            };
            let k = s
                .data
                .get(crate::bio::folding::CHAIN_SLOTS..)
                .unwrap_or(&[]);
            let folded = k.iter().filter(|v| **v == 1.).count() as u64;
            assert_eq!(folded, e.proteins.chains.e.count(1));
            assert_eq!(s.data.get(1).copied(), Some(1.));
            let shown = f64::from(s.data.get(3).copied().unwrap_or(-1.));
            assert!((shown - (e.rate() / RATE_FULL).min(1.)).abs() < 1e-6);
        }
        assert!(e.law_at(320.) < RATE_FULL);
    }
    #[test]
    fn an_enzyme_works_fastest_a_little_below_where_it_comes_undone() {
        let rate = |kelvin: f64| {
            let mut e = EnzymeWarmth::new(4);
            e.set(&[kelvin, 50., 325.]);
            e.advance(crate::dt!(30.));
            (e.rate(), e.law_at(kelvin))
        };
        let (body, law_body) = rate(310.);
        let (warm, law_warm) = rate(320.);
        let (hot, law_hot) = rate(335.);
        assert!((body / law_body - 1.).abs() < 0.03 && (warm / law_warm - 1.).abs() < 0.06);
        assert!(
            law_warm > law_body && law_hot < 0.3 * law_warm,
            "{law_body} {law_warm} {law_hot}"
        );
        assert!((hot - law_hot).abs() < 0.05, "{hot} {law_hot}");
    }
    #[test]
    fn where_it_starts_the_undone_share_slows_it_and_without_undoing_it_runs_on() {
        let mut e = EnzymeWarmth::new(4);
        e.advance(crate::dt!(30.));
        let law = e.law_at(e.kelvin);
        assert!((e.rate() / law - 1.).abs() < 0.04, "{} {law}", e.rate());
        // An eighth or more of the molecules are undone at the start.
        assert!(e.proteins.law_at(e.kelvin) < 0.88);
        e.switch(0, false);
        e.advance(crate::dt!(5.));
        assert!(e.rate() / law > 1.12, "{} {law}", e.rate());
    }
}
