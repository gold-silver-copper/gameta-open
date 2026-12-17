//! Water's own ionization: in pure water a few molecules part into H₃O⁺ and OH⁻ by chance, and
//! an H₃O⁺ meeting an OH⁻ makes water again: an equilibrium, H⁺ + OH⁻ ⇌ H₂O, whose molecules
//! are counted in a femtolitre. Where the partings and meetings balance, the ions' product is
//! water's ion product, Kw = [H₃O⁺][OH⁻] = 1.0 × 10⁻¹⁴ at 25 °C, however much strong acid is
//! added: more H⁺ meets more OH⁻. The meter reads pH and pOH as minus the common logarithm of
//! each ion counted (the logarithm's own law, called), and they add to pKw = 14.

use super::equilibrium::Equilibrium;
use super::first_order::PER_MICROMOLAR;
use crate::math::MassAction;
use crate::math::Reaction;
use crate::math::calculus::log_base;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Inside, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider,
    Stage, Tape, Trace, ink, kit,
};

/// Water's ion product at 25 °C, (mol/L)², and its negative common logarithm.
pub const KW: f64 = 1.0e-14;
pub const PKW: f64 = 14.;
/// Water, mol/L (1000 g/L over 18.015 g/mol).
pub const WATER: f64 = 55.5;
/// An H⁺ meeting an OH⁻, 1/(µM s): slowed from nature's for the eye; Kw sets the parting.
pub const MEETING: f64 = 100.;

const ACID: Slider<Micromolar> = Slider::new(0, Range::new("strong acid added", 0., 0.5, 0.));
pub const WATER_PARAMS: &[Param] = &[ACID.param];
const ONE: Q<Pure> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
const MICROMOLAR: Q<Micromolar> = Q::new(1.);

/// A femtolitre of water, its ions counted.
#[derive(Clone)]
pub struct Water {
    pub eq: Equilibrium,
    pub acid: Q<Micromolar>,
    /// [H⁺] and [OH⁻] on their means over the model's time since the last change, and
    /// their product's mean over Kw: what the meter reads; and that time.
    pub means: (Q<Micromolar>, Q<Micromolar>, Q<Pure>),
    pub time: Q<Second>,
    pub trace: Tape,
}

impl Water {
    pub fn new(seed: u64) -> Self {
        // Pure water at balance: 0.1 µM of each ion.
        let ion = (1e-7 * 1e6 * PER_MICROMOLAR).round() as u64;
        let water = (WATER * 1e6 * PER_MICROMOLAR).round() as u64;
        let m = MassAction::new(
            seed,
            &[("H₃O⁺", ink::HOT), ("OH⁻", ink::COOL), ("H₂O", ink::MUTED)],
            &[ion, ion, water],
            vec![
                Reaction::new(&[0, 1], &[2], 0.),
                Reaction::new(&[2], &[0, 1], 0.),
            ],
        );
        // Kw in µM² over water in µM, times the meeting's rate: a molecule's chance to part.
        let parting = KW * 1e12 / (WATER * 1e6) * MEETING;
        Self {
            eq: Equilibrium::with(m, MEETING, parting),
            acid: ACID.start(),
            means: (MICROMOLAR * 0., MICROMOLAR * 0., ONE * 0.),
            time: SECOND * 0.,
            trace: Tape::new(600),
        }
    }
    /// [H⁺] and [OH⁻], µM, on their means since the last change (the counts before any time).
    pub fn ions(&self) -> [f64; 2] {
        if self.time.value() > 0. {
            [self.means.0.value(), self.means.1.value()]
        } else {
            [self.eq.c(0), self.eq.c(1)]
        }
    }
    /// [H⁺][OH⁻] on its mean, (mol/L)².
    pub fn product(&self) -> f64 {
        if self.time.value() > 0. {
            self.means.2.value() * KW
        } else {
            self.eq.c(0) * self.eq.c(1) * 1e-12
        }
    }
    /// pH and pOH: minus the common logarithm of each ion in mol/L, by the logarithm's own law.
    pub fn p(&self) -> [f64; 2] {
        self.ions().map(|c| -log_base(10., (c * 1e-6).max(1e-12)))
    }
    /// The law, worked apart: strong acid c added, [H⁺] = c/2 + √(c²/4 + Kw), [OH⁻] = Kw/[H⁺].
    pub fn law(&self) -> [f64; 2] {
        let c = self.acid.to::<MolePerLitre>().value();
        let h = c / 2. + (c * c / 4. + KW).sqrt();
        [-h.log10(), -(KW / h).log10()]
    }
    fn forget(&mut self) {
        self.means = (MICROMOLAR * 0., MICROMOLAR * 0., ONE * 0.);
        self.time = SECOND * 0.;
        self.trace.clear();
    }
    /// Strong acid in or out until `acid` is added: its H⁺ meet OH⁻ as they will.
    fn dose(&mut self, acid: Q<Micromolar>) {
        // The acid's protons to the nearest molecule, the target's less those put in already:
        // how it was reached does not count.
        let count = |a: Q<Micromolar>| (a.value() * PER_MICROMOLAR).round() as i64;
        let n = count(acid) - count(self.acid);
        let n = n.max(-(self.eq.m.count(0) as i64));
        self.eq.m.add(0, n);
        self.acid = acid;
        self.forget();
    }
}

impl Model for Water {
    fn set(&mut self, values: &[f64]) {
        let a = ACID.read(values);
        if a != self.acid {
            self.dose(a);
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.eq.step(dt);
        let (h, oh) = (MICROMOLAR * self.eq.c(0), MICROMOLAR * self.eq.c(1));
        let product = ONE * (h.value() * oh.value() * 1e-12 / KW);
        // Each mean moves toward the value now by the step's share of the time since.
        self.time = self.time + SECOND * dt.s();
        let share: Q<Pure> = ((SECOND * dt.s()) / self.time.max(SECOND * 1e-12)).to();
        let w = share.value();
        let (mh, moh, mp) = self.means;
        self.means = (
            mh + (h - mh) * w,
            moh + (oh - moh) * w,
            mp + (product - mp) * w,
        );
        self.trace
            .push_timed([self.eq.m.e.time, self.product() / KW]);
    }
    fn observables(&self) -> Vec<Observable> {
        let [ph, poh] = self.p();
        let [ph_law, poh_law] = self.law();
        let unmeasured = self.time.value() <= 0.;
        vec![
            Row::new("[H₃O⁺][OH⁻], ×10⁻¹⁴ M²", ONE * (self.product() / KW))
                .against(ONE)
                .row()
                .waiting_if(unmeasured),
            Row::new("pH", ONE * ph)
                .against(ONE * ph_law)
                .row()
                .waiting_if(unmeasured),
            Row::new("pOH", ONE * poh)
                .against(ONE * poh_law)
                .row()
                .waiting_if(unmeasured),
            Row::new("pH + pOH", ONE * (ph + poh))
                .against(ONE * PKW)
                .row()
                .waiting_if(unmeasured),
            Count::new("H₃O⁺ in the femtolitre", self.eq.m.count(0), "particles").row(),
            Count::new("OH⁻ in the femtolitre", self.eq.m.count(1), "particles").row(),
        ]
    }
    /// A beaker of water, its H₃O⁺ and OH⁻ as counted (every one drawn), a pH meter in it
    /// reading the model's pH; beside it the pH and the pOH as two bars that fill 14 between
    /// them.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Glyph, Shape, bench, ph_meter};
        bench(stage, 0.04, 1.56, 0.9);
        let mut f = Flask::new(Shape::Beaker, [0.42, 0.9], 0.56, 0.5);
        f.level = 0.8;
        f.tint = ink::COOL;
        f.strength = 0.08;
        f.draw_liquid(stage);
        let n = |i: usize| self.eq.m.count(i).min(400) as usize;
        f.draw_molecules(
            stage,
            &[
                (n(0), Glyph::Ion(ink::HOT)),
                (n(1), Glyph::WithH(ink::COOL)),
            ],
            0.008,
        );
        f.draw_glass(stage);
        let [ph, poh] = self.p();
        ph_meter(stage, [0.86, 0.3], [0.56, 0.78], ph);
        // pH and pOH stacked on one scale of 14.
        let (x0, x1, y) = (1.0f32, 1.5f32, 0.62f32);
        let at = |v: f64| x0 + (x1 - x0) * (v / PKW).clamp(0., 1.) as f32;
        stage.rect([x0, y], [at(ph), y + 0.05], 0.004, ink::HOT, 0.8, 0.2);
        stage.rect(
            [at(ph), y],
            [at(ph + poh), y + 0.05],
            0.004,
            ink::COOL,
            0.8,
            0.2,
        );
        stage.line(
            [at(PKW), y - 0.02],
            [at(PKW), y + 0.07],
            0.003,
            ink::INK,
            0.9,
            0.,
        );
        stage.tag(
            [x0, y - 0.03],
            format!("pH {ph}", ph = crate::short(ph)),
            ink::HOT,
            Anchor::Start,
        );
        stage.tag(
            [x1, y - 0.03],
            format!("pOH {poh}", poh = crate::short(poh)),
            ink::COOL,
            Anchor::End,
        );
        stage.tag([at(PKW), y + 0.1], "14", ink::INK, Anchor::Middle);
        kit::legend(
            stage,
            [1.0, 0.16],
            &[
                (format!("H₃O⁺ {}", self.eq.m.count(0)), ink::HOT),
                (format!("OH⁻ {}", self.eq.m.count(1)), ink::COOL),
                (
                    format!("[H₃O⁺][OH⁻] {} × 10⁻¹⁴", crate::short(self.product() / KW)),
                    ink::INK,
                ),
                (
                    format!("acid added {} µM", crate::short(self.acid.value())),
                    ink::VIOLET,
                ),
            ],
        );
    }
    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.eq.m.e.time.max(t0 + 1.);
        Plot {
            x: Axis::new("time", t0, t1).of::<Second>(),
            y: Axis::new("[H₃O⁺][OH⁻], ×10⁻¹⁴ M²", 0., 2.),
            series: vec![
                Series::measured("product, its mean", Trace::Line, pts, ink::GOLD),
                Series::theory("Kw", Trace::Level, vec![[t0, 1.]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.forget();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.42, 0.65])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("equilibrium", &self.eq)]
    }
    // Its rate constants are water's, so the equilibrium's own sliders are not handed on.
    crate::inside!(switch: eq);
}

pub const WATER_IONIZATION: Lens = Lens {
    scale: Some(-9),
    formula: Some("water-ion-product"),
    params: WATER_PARAMS,
    inside: &[Inside::new("equilibrium", 0, &["[H₃O⁺][OH⁻], ×10⁻¹⁴ M²", "pH + pOH"]).after(20.)],
    poke: Some("Measure again"),
    ..super::spine::lens_of("water-ionization", "5A", |seed| Box::new(Water::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ions_product_is_kw_and_ph_and_poh_add_to_fourteen_with_acid_or_without() {
        for acid in [0., 0.3] {
            let mut w = Water::new(5);
            w.set(&[acid]);
            for _ in 0..1200 {
                w.step(crate::dt!(0.05));
            }
            let k = w.product() / KW;
            assert!((k - 1.).abs() < 0.1, "{acid}: {k}");
            let [ph, poh] = w.p();
            let [ph_law, _] = w.law();
            assert!((ph + poh - PKW).abs() < 0.05, "{ph} {poh}");
            assert!((ph - ph_law).abs() < 0.05, "{ph} {ph_law}");
        }
        // Pure water is neutral; acid added lowers the pH below 7.
        let pure = Water::new(1).law();
        assert!((pure[0] - 7.).abs() < 1e-9 && (pure[1] - 7.).abs() < 1e-9);
        let mut w = Water::new(1);
        w.set(&[0.5]);
        assert!(w.law()[0] < 6.5);
    }

    /// The acid's protons are the target's, however the slider reached it: set at once, or
    /// in fifty steps of 0.01 µM.
    #[test]
    fn the_dose_is_the_targets_not_the_sliders_history() {
        let excess = |w: &Water| w.eq.m.count(0) as i64 - w.eq.m.count(1) as i64;
        let mut once = Water::new(5);
        once.set(&[0.5]);
        let mut steps = Water::new(5);
        for k in 1..=50 {
            steps.set(&[f64::from(k) * 0.01]);
        }
        assert_eq!(excess(&once), excess(&steps));
    }
}
