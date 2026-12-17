//! A weak acid HA ⇌ H⁺ + A⁻, its counted molecules meeting and parting by chance, with strong
//! base added: a buffer. Its acid constant is ten to the −pKa (the power's own law, called),
//! and the pH the meter reads is minus the common logarithm of the H⁺ counted (the logarithm's
//! own law, called), against Henderson and Hasselbalch's law from the counts, worked apart.

use crate::kit;
use crate::math::MassAction;
use crate::math::Reaction;
use crate::math::calculus::log_base;
use crate::math::number::real_power;
use crate::units::*;
use crate::{
    AVOGADRO, Axis, Count, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage,
    Trace, ink,
};

/// Molecules a mole a litre in the acid's small volume (10 aL).
pub const ACID_N: f64 = AVOGADRO * 1e-17;

/// Molecules a glyph in the beaker.
pub const BUFFER_PER: u64 = 20;
/// Molecules a molecule drawn in the beaker in three dimensions.
pub const BUFFER_PER_3D: u64 = 30;

/// A weak acid HA ⇌ H⁺ + A⁻, with strong base added: a buffer.
#[derive(Clone)]
pub struct Buffer {
    pub m: MassAction,
    pub pka: Q<Pure>,
    /// Share of the acid the base added could take, and the base so far, molecules.
    pub added: Q<Pure>,
    pub base: Q<count::Molecules>,
    pub total: Q<count::Molecules>,
    /// The hydrogen ions counted, on their mean over the model's time since the last change,
    /// and that time: the mean is what the meter reads.
    pub h_mean: Q<count::Molecules>,
    pub h_time: Q<Second>,
    /// The time since the last change: the meter keeps its mean only once the mixture has
    /// come back to balance ([`Buffer::settled`]).
    pub since: Q<Second>,
    tried: Vec<[f64; 2]>,
}

const BASE_ADDED: Slider<Percent> =
    Slider::new(0, Range::new("base added, of the acid", 5., 95., 50.));
const PKA: Slider<Pure> = Slider::new(1, Range::new("pKa", 3.5, 5.5, 4.76));
pub const BUF_PARAMS: &[Param] = &[BASE_ADDED.param, PKA.param];
const ONE: Q<Pure> = Q::new(1.);
const MOLAR: Q<MolePerLitre> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
const MOLECULE: Q<count::Molecules> = Q::new(1.);

impl Buffer {
    pub fn new(seed: u64) -> Self {
        let total = (1e-3 * ACID_N).round();
        let mut b = Self {
            m: MassAction::new(
                seed,
                &[("HA", ink::COOL), ("H⁺", ink::HOT), ("A⁻", ink::GREEN)],
                &[total as u64, 0, 0],
                vec![
                    Reaction::new(&[0], &[1, 2], 1.),
                    Reaction::new(&[1, 2], &[0], 0.),
                ],
            ),
            pka: PKA.start(),
            added: ONE * 0.,
            base: MOLECULE * 0.,
            total: MOLECULE * total,
            h_mean: MOLECULE * 0.,
            h_time: SECOND * 0.,
            since: SECOND * 0.,
            tried: Vec::new(),
        };
        b.rates();
        b.dose(BASE_ADDED.start().to::<Pure>().value());
        b
    }
    pub fn rates(&mut self) {
        // Ka = kf / kr in mol/L, ten to the −pKa: kr a pair in counts is kf / (Ka N).
        let ka = real_power(10., -self.pka.value());
        self.m.e.set_rate(1, 1. / (ka * ACID_N));
        self.forget();
    }
    /// The meter starts again: the mean of the H⁺ counted from now.
    pub fn forget(&mut self) {
        self.h_mean = MOLECULE * 0.;
        self.h_time = SECOND * 0.;
        self.since = SECOND * 0.;
    }
    /// Whether the mixture has come back to balance since the last change: near it the H⁺
    /// counted returns at λ = k_f + k_r·(H⁺ + A⁻) (one more H⁺ parted is one more A⁻, each
    /// meeting the other), five of those times (the model's time runs at a fifth of the
    /// viewer's).
    pub fn settled(&self) -> bool {
        let (kf, kr) = (1., 1. / (real_power(10., -self.pka.value()) * ACID_N));
        let rate = kf + kr * (self.m.count(1) + self.m.count(2)) as f64;
        self.since.value() * 0.2 >= 5. / rate
    }
    /// The H⁺ counted, on the mean since the last change (the count now before any time).
    pub fn h(&self) -> f64 {
        if self.h_time.value() > 0. {
            self.h_mean.value()
        } else {
            self.m.count(1) as f64
        }
    }
    /// The acid constant from the counts: [H⁺][A⁻]/[HA], the H⁺ on its mean.
    pub fn ka_counted(&self) -> Q<MolePerLitre> {
        let (ha, a) = (self.m.count(0) as f64, self.m.count(2) as f64);
        MOLAR * (self.h() / ACID_N * a / ha.max(1.))
    }
    /// Add base (or take it back) until it is `share` of the acid: OH⁻ takes H⁺ first, then HA.
    pub fn dose(&mut self, share: f64) {
        let want = (share * self.total.value()).round();
        let mut d = want - self.base.value();
        self.base = MOLECULE * want;
        self.added = ONE * share;
        self.forget();
        if d > 0. {
            let h = (self.m.count(1) as f64).min(d);
            self.m.add(1, -(h as i64));
            d -= h;
            let from = (self.m.count(0) as f64).min(d);
            self.m.add(0, -(from as i64));
            self.m.add(2, from as i64);
        } else if d < 0. {
            let back = (self.m.count(2) as f64).min(-d);
            self.m.add(2, -(back as i64));
            self.m.add(0, back as i64);
        }
    }
    /// pH = −log₁₀[H⁺], by the logarithm's own law.
    pub fn ph(&self) -> f64 {
        -log_base(10., self.h().max(0.3) / ACID_N)
    }
    /// How many of each the beaker in three dimensions holds, one a `BUFFER_PER_3D`: the whole
    /// acid, its ions, the free H⁺ (as hydronium) and the sodium the base brought.
    pub fn drawn(&self) -> [usize; 4] {
        let n = |c: u64| super::bench::glyphs(c, BUFFER_PER_3D);
        [
            n(self.m.count(0)),
            n(self.m.count(2)),
            n(self.m.count(1)),
            n(self.base.value().max(0.) as u64),
        ]
    }
    /// Henderson-Hasselbalch from the counts: pKa + log([A⁻]/[HA]).
    pub fn law(&self) -> f64 {
        let (ha, a) = (self.m.count(0) as f64, self.m.count(2) as f64);
        self.pka.value() + (a.max(1.) / ha.max(1.)).log10()
    }
}

impl Model for Buffer {
    fn set(&mut self, values: &[f64]) {
        let f = BASE_ADDED.read(values).to::<Pure>();
        let pka = PKA.read(values);
        if pka != self.pka {
            self.pka = pka;
            self.rates();
            self.tried.clear();
        }
        if f != self.added {
            self.dose(f.value());
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.m.advance(dt * 0.2);
        // Once the mixture is back at balance, the mean moves toward the count now by the
        // step's share of the time since.
        self.since = self.since + SECOND * dt.s();
        if self.settled() {
            self.h_time = self.h_time + SECOND * dt.s();
            let share: Q<Pure> = ((SECOND * dt.s()) / self.h_time.max(SECOND * 1e-12)).to();
            let now = MOLECULE * self.m.count(1) as f64;
            self.h_mean = self.h_mean + (now - self.h_mean) * share.value();
        }
        let f = self.added.value();
        let ph = self.ph();
        crate::kit::keep(&mut self.tried, [f, ph], 0.01);
    }
    fn observables(&self) -> Vec<Observable> {
        let unmeasured = self.h_time.value() <= 0.;
        vec![
            Row::new("pH", ONE * self.ph())
                .against(ONE * self.law())
                .row()
                .waiting_if(unmeasured),
            Row::new("Ka, from the counts", self.ka_counted().to::<Micromolar>())
                .against((MOLAR * 10f64.powf(-self.pka.value())).to())
                .row()
                .waiting_if(unmeasured),
            Row::new(
                "[A⁻] / [HA]",
                ONE * (self.m.count(2) as f64 / (self.m.count(0) as f64).max(1.)),
            )
            .row(),
            Count::new("H⁺ in the volume", self.m.count(1), "particles").row(),
        ]
    }
    /// A beaker of the acid under a burette of base, emptied by the share added; HA, A⁻
    /// and the few free H⁺ as counted; a pH meter's probe in it reading the model's pH.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Glyph, Shape, bench, burette, glyphs, ph_meter, stand};
        bench(stage, 0.04, 1.0, 0.9);
        let mut f = Flask::new(Shape::Beaker, [0.42, 0.9], 0.5, 0.42);
        f.level = 0.78;
        f.tint = ink::COOL;
        f.strength = 0.2;
        stand(stage, 0.1, 0.9, 0.06, [0.42, 0.14]);
        burette(
            stage,
            0.42,
            0.06,
            0.3,
            1. - self.added.value() as f32,
            ink::VIOLET,
            false,
        );
        f.draw_liquid(stage);
        let per = BUFFER_PER;
        f.draw_molecules(
            stage,
            &[
                (glyphs(self.m.count(0), per), Glyph::WithH(ink::COOL)),
                (glyphs(self.m.count(2), per), Glyph::Ball(ink::GREEN)),
                (glyphs(self.m.count(1), per), Glyph::Ion(ink::HOT)),
            ],
            0.0085,
        );
        f.draw_glass(stage);
        ph_meter(stage, [0.82, 0.3], [0.58, 0.8], self.ph());
        kit::legend(
            stage,
            [1.02, 0.5],
            &[
                (format!("HA {}", self.m.count(0)), ink::COOL),
                (format!("A⁻ {}", self.m.count(2)), ink::GREEN),
                (format!("H⁺ {}", self.m.count(1)), ink::HOT),
                (format!("one drawn: {per} molecules"), ink::MUTED),
                (
                    format!(
                        "base added: {} % of the acid",
                        crate::short(self.added.value() * 100.)
                    ),
                    ink::VIOLET,
                ),
            ],
        );
    }
    /// The beaker in three dimensions under its burette: the acid as acetic acid molecules, its
    /// ions as acetate, the free H⁺ as hydronium and the base's sodium, as `drawn` counts them;
    /// the burette as full as the base not yet added.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use super::solution3d::{self, ACID_KINDS};
        let n = self.drawn();
        let mols: Vec<_> = n.into_iter().zip(ACID_KINDS.map(|k| k.0)).collect();
        let mut s = solution3d::solid(&mols, solution3d::view_with_burette());
        solution3d::burette(&mut s, 1. - self.added.value());
        let lines = vec![
            (format!("pH {}", crate::short(self.ph())), ink::GREEN),
            (format!("HA {}", self.m.count(0)), ink::COOL),
            (format!("A⁻ {}", self.m.count(2)), ink::GREEN),
            (format!("H₃O⁺ {}", self.m.count(1)), ink::HOT),
            (
                format!(
                    "base added: {} % of the acid",
                    crate::short(self.added.value() * 100.)
                ),
                ink::VIOLET,
            ),
            (format!("one drawn: {BUFFER_PER_3D} molecules"), ink::MUTED),
        ];
        solution3d::dress(&mut s, &n, &ACID_KINDS.map(|k| k.1), lines, &[0]);
        Some(s)
    }
    fn plot(&self) -> Plot {
        let pka = self.pka.value();
        let mut tried: Vec<[f64; 2]> = self.tried.iter().map(|p| [p[0] * 100., p[1]]).collect();
        tried.sort_by(|a, b| a[0].total_cmp(&b[0]));
        Plot {
            x: Axis::new("base added, of the acid", 0., 100.).of::<Percent>(),
            y: Axis::new("pH", pka - 2., pka + 2.),
            series: vec![
                Series::measured("pH", Trace::Dots, tried, ink::GREEN),
                Series::law("the law", 3., 97., 80, |p| pka + (p / (100. - p)).log10()),
                Series::theory("pKa", Trace::Level, vec![[0., pka]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.tried.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.42, 0.7])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("mass-action", &self.m)]
    }
}

pub const BUFFER: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("henderson-hasselbalch"),
    params: BUF_PARAMS,
    poke: Some("Clear the curve"),
    ..super::spine::lens_of("buffer", "5A", |seed| Box::new(Buffer::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_neutralised_the_ph_is_the_pka() {
        let mut b = Buffer::new(4);
        b.set(&[50., 4.76]);
        for _ in 0..600 {
            b.step(crate::dt!(0.05));
        }
        assert!((b.ph() - 4.76).abs() < 0.1, "{}", b.ph());
        assert!((b.ph() - b.law()).abs() < 0.1);
        b.set(&[90., 4.76]);
        for _ in 0..600 {
            b.step(crate::dt!(0.05));
        }
        let law = 4.76 + 9f64.log10();
        assert!((b.ph() - law).abs() < 0.15, "{} {law}", b.ph());
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_meter_reads_the_models_ph_and_the_counts_are_the_models() {
        let mut b = Buffer::new(1);
        for _ in 0..20 {
            b.step(crate::dt!(0.05));
        }
        let mut stage = Stage::default();
        b.draw(&mut stage);
        let has = |s: String| stage.tags.iter().any(|t| t.text == s);
        assert!(has(format!("pH {}", crate::short(b.ph()))));
        assert!(has(format!("A⁻ {}", b.m.count(2))));
        assert!(has(format!("H⁺ {}", b.m.count(1))));
    }

    #[test]
    fn the_beaker_in_three_dimensions_holds_the_models_counts_under_its_burette() {
        use crate::chem::solution3d::{BURETTE, NX, NY, NZ, held};
        let mut b = Buffer::new(2);
        b.set(&[30., 4.76]);
        for _ in 0..40 {
            b.step(crate::dt!(0.05));
        }
        let Some(s) = b.solid() else {
            panic!("no solid")
        };
        let mut found = [0; 4];
        for k in 0..NX * NY * NZ {
            if let Some((j, _)) = held(&s, k) {
                found[j] += 1;
            }
        }
        let n = b.drawn();
        assert_eq!(found, n);
        let per = |c: u64| super::super::bench::glyphs(c, BUFFER_PER_3D);
        assert_eq!(n[0], per(b.m.count(0)));
        assert_eq!(n[1], per(b.m.count(2)));
        assert_eq!(n[2], per(b.m.count(1)));
        // As much sodium as base added: 30 % of the acid.
        assert_eq!(n[3], per((0.3 * b.total.value()).round() as u64));
        // The burette holds the base not yet added.
        let d = |i: usize| s.data.get(i).copied().unwrap_or(0.);
        assert_eq!(d(BURETTE), 1.);
        assert!((d(BURETTE + 1) - 0.7).abs() < 1e-6);
        assert!(
            s.flat
                .tags
                .iter()
                .any(|t| t.text == format!("pH {}", crate::short(b.ph())))
        );
    }
}
