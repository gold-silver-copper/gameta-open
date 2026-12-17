//! Light through a solution: each photon, at every depth, has the same chance
//! of being taken by a molecule in its way. Depth plays the part time plays
//! for decaying units, and the share that gets through falls exponentially:
//! the absorbance is in proportion to the concentration and the path.

use crate::Switch;
use crate::kit::{self, LawPlot};
use crate::math::Decays;
use crate::math::calculus::log_base;
use crate::math::functions::ln;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

#[derive(Clone)]
pub struct Cuvette {
    pub photons: Decays,
    pub conc: Q<Millimolar>,
    pub path: Q<Centimetre>,
    pub eps: Q<PerMillimolarCentimetre>,
    /// Absorbance measured at each concentration tried.
    tried: Vec<[f64; 2]>,
    /// The absorbance over every beam since the settings last changed.
    pub last: Option<Q<Pure>>,
    /// Photons sent and photons through, over every beam since the settings last changed.
    pub sent: u64,
    pub through: u64,
}

const CONC: Slider<Millimolar> =
    Slider::new(0, Range::new("concentration", 0.05, 2., 0.6).sym("c"));
const PATH: Slider<Centimetre> = Slider::new(1, Range::new("path", 0.2, 2., 1.).sym("l"));
const EPS: Slider<PerMillimolarCentimetre> =
    Slider::new(2, Range::new("absorptivity ε", 0.1, 1.5, 0.8).sym("ε"));
pub const CUV_PARAMS: &[Param] = &[CONC.param, PATH.param, EPS.param];
const PHOTONS: usize = 1200;
const ONE: Q<Pure> = Q::new(1.);
const CM: Q<Centimetre> = Q::new(1.);

impl Cuvette {
    pub fn new(seed: u64) -> Self {
        let mut c = Self {
            photons: Decays::new(seed, PHOTONS, crate::rate!(1.)),
            conc: CONC.start(),
            path: PATH.start(),
            eps: EPS.start(),
            tried: Vec::new(),
            last: None,
            sent: 0,
            through: 0,
        };
        c.tune();
        c
    }
    /// Each photon's chance a centimetre of being taken: ε c ln 10 (the logarithm's ln 10).
    pub fn tune(&mut self) {
        let per_cm: Q<PerCentimetre> = (self.eps * self.conc).to();
        self.photons.rate = crate::Rate::or_none(per_cm.value() * ln(10.));
        self.photons.fresh();
        (self.sent, self.through, self.last) = (0, 0, None);
    }
    /// Beer-Lambert: A = ε l c.
    pub fn law(&self) -> Q<Pure> {
        (self.eps * self.path * self.conc).to()
    }
    /// The share of the photons sent that got through.
    pub fn share_through(&self) -> Q<Pure> {
        ONE * (self.through as f64 / self.sent.max(1) as f64)
    }
    /// Run `cm` of depth; at the far wall, add the beam to what the detector has counted,
    /// measure the absorbance over every beam so far (the logarithm's log₁₀ of the light sent
    /// over the light through, at least one photon through), and send a fresh beam.
    pub fn advance(&mut self, cm: Q<Centimetre>) {
        let path = self.path.value();
        let left = (path - self.photons.time()).max(0.);
        self.photons
            .advance(crate::Dt::new(cm.value().min(left)).unwrap_or_default());
        if self.photons.time() >= path - 1e-9 {
            self.sent += self.photons.count() as u64;
            self.through += self.photons.left() as u64;
            let sent = self.sent.max(1) as f64;
            let a = ONE * log_base(10., sent / (self.through.max(1) as f64));
            self.last = Some(a);
            let c = self.conc.value();
            crate::kit::keep(&mut self.tried, [c, a.value()], 0.02);
            self.photons.fresh();
        }
    }
}

impl Model for Cuvette {
    fn set(&mut self, values: &[f64]) {
        let (c, b, e) = (CONC.read(values), PATH.read(values), EPS.read(values));
        if (b, e) != (self.path, self.eps) {
            self.tried.clear();
        }
        if (c, b, e) != (self.conc, self.path, self.eps) {
            (self.conc, self.path, self.eps) = (c, b, e);
            self.tune();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.photons.memoryless {
            self.photons.memoryless = on;
            self.photons.fresh();
            self.tried.clear();
            (self.sent, self.through, self.last) = (0, 0, None);
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(CM * (dt.at_most(0.1).s() * 1.2));
    }
    fn observables(&self) -> Vec<Observable> {
        let still = self.photons.left() as u64;
        let n = self.photons.count() as u64;
        let mut out = vec![
            Count::new("photons still going", still, "photons")
                .of_trials(n, self.photons.law() / n.max(1) as f64)
                .row(),
        ];
        if let Some(a) = self.last {
            // Each photon sent got through or not by chance: the share through spreads as a
            // binomial's over every photon sent, the absorbance by that over (share ln 10).
            let p = 10f64.powf(-self.law().value());
            let sd = (p * (1. - p) / self.sent.max(1) as f64).sqrt();
            out.insert(
                0,
                Row::new("absorbance", a)
                    .against(self.law())
                    .spread(ONE * (sd / (p.max(1e-9) * std::f64::consts::LN_10)))
                    .row(),
            );
            out.insert(
                1,
                Row::new("share through", self.share_through())
                    .against(ONE * p)
                    .spread(ONE * sd)
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The cuvette from x0 to x1; the beam's front at its depth.
        let (x0, x1) = (0.3, 1.3);
        let depth = (self.photons.time() / self.path.value().max(1e-9)) as f32;
        let beam = |from, to, strength| kit::Beam {
            from,
            to,
            width: 0.022,
            strength,
            color: ink::GOLD,
        };
        // The lamp, its light through the cuvette to the detector.
        stage.rect(
            [0.02, 0.4],
            [0.13, 0.6],
            0.012,
            kit::shade(ink::MUTED, 0.55),
            1.,
            0.,
        );
        stage.disc([0.1, 0.5], 0.025, ink::GOLD, 1., 1.);
        stage.tag([0.075, 0.66], "lamp", ink::MUTED, Anchor::Middle);
        stage.rect(
            [1.44, 0.4],
            [1.58, 0.6],
            0.012,
            kit::shade(ink::MUTED, 0.55),
            1.,
            0.,
        );
        stage.tag([1.51, 0.66], "detector", ink::MUTED, Anchor::Middle);
        beam([0.13, 0.5], [x0, 0.5], 1.).draw(stage);
        let mut cuvette = kit::Vessel::new([x0, 0.12], [x1, 0.88]);
        cuvette.level = 0.96;
        cuvette.liquid = ink::mix(ink::COOL, ink::GREEN, 0.5);
        cuvette.strength = (self.conc.value() / 2.) as f32;
        cuvette.draw(stage);
        let front = x0 + (x1 - x0) * depth;
        self.photons.draw_units(
            stage,
            [front - 0.06, 0.18],
            [front + 0.02, 0.82],
            [ink::GOLD, [0., 0., 0.]],
        );
        if self.last.is_some() {
            let through = self.share_through().value() as f32;
            beam([x1, 0.5], [1.44, 0.5], through).draw(stage);
            kit::readout(
                stage,
                [1.51, 0.34],
                format!("{} %", crate::short(through * 100.)),
                ink::GOLD,
            );
        }
        stage.tag(
            [x0, 0.94],
            format!("path {} cm", crate::short(self.path.value())),
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let (e, b) = (self.eps.value(), self.path.value());
        LawPlot::new(
            Axis::new("concentration", 0., 2.).of::<crate::units::Millimolar>(),
            Axis::new("absorbance", 0., 2. * e * b * 1.1),
        )
        .measured("measured", Trace::Dots, self.tried.clone(), ink::GOLD)
        .law(|c| e * b * c)
        .done()
    }
    fn poke(&mut self) {
        self.tried.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("exponential", &self.photons)]
    }
    crate::inside!(photons);
}

pub const BEER_LAMBERT: crate::Lens = crate::Lens {
    scale: Some(-2),
    formula: Some("beer-lambert-law"),
    params: CUV_PARAMS,
    switches: &[Switch::part(
        "independent absorbers",
        "exponential",
        &["absorbance", "share through"],
    )],
    poke: Some("Clear the line"),
    ..super::spine::lens_of("beer-lambert", "4D", |seed| Box::new(Cuvette::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absorbance_is_in_proportion_to_concentration() {
        for c in [0.2, 0.6, 1.2] {
            let mut cu = Cuvette::new(6);
            cu.set(&[c, 1., 0.8]);
            let mut sum = 0.;
            for _ in 0..30 {
                cu.advance(Q::new(1.));
                sum += cu.last.map_or(0., Q::value);
            }
            let a = sum / 30.;
            let law = cu.law().value();
            assert!((a / law - 1.).abs() < 0.05, "{c}: {a} {law}");
        }
    }
}
