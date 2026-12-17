//! A strong acid met by a strong base, drop by drop: each OH⁻ that meets an H⁺ makes water.
//! The meter reads minus the common logarithm of the ions counted (the logarithm's own law,
//! called): the pH from the H⁺ left over, the pOH from the OH⁻, and the other from water's
//! ion product, pH + pOH = pKw.

use crate::kit;
use crate::math::MassAction;
use crate::math::Reaction;
use crate::math::calculus::log_base;
use crate::units::*;
use crate::{
    Axis, Count, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

/// A strong acid met by a strong base, drop by drop: each OH⁻ that meets an H⁺ makes water.
#[derive(Clone)]
pub struct Titration {
    /// H⁺ and OH⁻ in the flask, meeting.
    pub ions: MassAction,
    pub acid: Q<Millimolar>,
    /// Drops of base so far.
    pub drops: u32,
    curve: Vec<[f64; 2]>,
    pub clock: crate::Carry,
}

const ACID: Slider<Millimolar> = Slider::new(0, Range::new("acid at the start", 10., 200., 100.));
pub const TITR_PARAMS: &[Param] = &[ACID.param];
use super::water_ionization::PKW;
const ONE: Q<Pure> = Q::new(1.);
const ML: Q<Millilitre> = Q::new(1.);
/// The flask's acid, mL; the base's strength, mM; a drop, mL; H⁺ counted at the start.
pub const FLASK: f64 = 25.;
pub const BASE: f64 = 100.;
pub const DROPLET: f64 = 0.5;
pub const IONS: u64 = 3000;
/// Ions a glyph in the flask.
pub const TITR_PER: u64 = 10;

impl Titration {
    pub fn new(seed: u64) -> Self {
        let ions = MassAction::new(
            seed,
            &[("H⁺", ink::HOT), ("OH⁻", ink::COOL)],
            &[IONS, 0],
            vec![Reaction::new(&[0, 1], &[], 20.)],
        );
        Self {
            ions,
            acid: ACID.start(),
            drops: 0,
            curve: vec![[0., 1.]],
            clock: crate::Carry::default(),
        }
    }
    /// Moles one counted ion stands for.
    pub fn each(&self) -> f64 {
        self.acid.value() * 1e-3 * FLASK * 1e-3 / IONS as f64
    }
    pub fn volume(&self) -> f64 {
        (FLASK + f64::from(self.drops) * DROPLET) * 1e-3
    }
    /// pH and pOH from the ions counted, each −log₁₀ of its ion by the logarithm's own law,
    /// the other by water's ion product (water's own, pKw/2 each, when neither is left over).
    pub fn p(&self) -> [f64; 2] {
        let (h, oh) = (self.ions.count(0) as f64, self.ions.count(1) as f64);
        let per = self.each() / self.volume();
        if h > 0. {
            let ph = -log_base(10., h * per);
            [ph, PKW - ph]
        } else if oh > 0. {
            let poh = -log_base(10., oh * per);
            [PKW - poh, poh]
        } else {
            [PKW / 2.; 2]
        }
    }
    pub fn ph(&self) -> f64 {
        self.p()[0]
    }
    /// The law: from the moles of acid and of base put in.
    pub fn law_at(&self, drops: f64) -> f64 {
        let acid = self.acid.value() * 1e-3 * FLASK * 1e-3;
        let base = BASE * 1e-3 * drops * DROPLET * 1e-3;
        let v = (FLASK + drops * DROPLET) * 1e-3;
        // To the nearest counted ion, as the flask is.
        let over = ((acid - base) / self.each()).round() * self.each();
        if over > 0. {
            -(over / v).log10()
        } else if over < 0. {
            PKW + (-over / v).log10()
        } else {
            PKW / 2.
        }
    }
    /// What the burette holds: twice the base that meets the acid (it starts again there).
    pub fn burette_ml(&self) -> f64 {
        2. * self.law_equal()
    }
    /// The flask: as full as its acid and the base dropped in, pink once base is left over.
    pub fn flask(&self) -> super::bench::Flask {
        let mut f = super::bench::Flask::new(super::bench::Shape::Conical, [0.45, 0.84], 0.5, 0.36);
        let ml = FLASK + f64::from(self.drops) * DROPLET;
        f.level = (0.35 + 0.4 * (ml / (FLASK + self.burette_ml())) as f32).min(0.8);
        let over = self.ions.count(1) > 0;
        f.tint = if over { ink::PINK } else { ink::INK };
        f.strength = if over { 0.7 } else { 0.05 };
        f
    }
    /// The base, mL, at which acid and base are equal.
    pub fn law_equal(&self) -> f64 {
        self.acid.value() * FLASK / BASE
    }
    /// One more drop of base, and the ions left to meet.
    pub fn drop_in(&mut self) {
        // The ions the base put in so far, to the nearest counted ion, less those before: each
        // drop's rounding is not added up.
        let ions = |drops: f64| (BASE * 1e-3 * drops * DROPLET * 1e-3 / self.each()).round() as i64;
        let n = ions(f64::from(self.drops) + 1.) - ions(f64::from(self.drops));
        self.ions.add(1, n);
        self.drops += 1;
        self.ions.advance(crate::dt!(2.));
        self.curve
            .push([f64::from(self.drops) * DROPLET, self.ph()]);
    }
    /// A run started again by the student: owing nothing of the last run's trial.
    fn restart(&mut self) {
        self.clock = crate::Carry::default();
        self.again();
    }
    pub fn again(&mut self) {
        self.ions.refill(&[IONS, 0]);
        self.drops = 0;
        self.curve = vec![[0., self.ph()]];
    }
}

impl Model for Titration {
    fn set(&mut self, values: &[f64]) {
        let a = ACID.read(values);
        if a != self.acid {
            self.acid = a;
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(8.)) {
            if f64::from(self.drops) * DROPLET >= 2. * self.law_equal() {
                self.again();
            } else {
                self.drop_in();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let [ph, poh] = self.p();
        let law = self.law_at(f64::from(self.drops));
        vec![
            Row::new("pH", ONE * ph).against(ONE * law).row(),
            Row::new("pOH", ONE * poh).against(ONE * (PKW - law)).row(),
            Row::new("base added", ML * (f64::from(self.drops) * DROPLET)).row(),
            Row::new("acid and base equal at", ML * self.law_equal()).row(),
            Count::new("H⁺ left, counted", self.ions.count(0), "particles").row(),
        ]
    }
    /// A burette of base over a conical flask of acid on a stirrer: the burette emptied by
    /// the base added, the next drop falling as the model's clock runs to it, the flask
    /// filling by the drops; its H⁺ and OH⁻ as counted (one drawn per 10 ions), pink once
    /// base is left over; a pH meter's probe in it reading the model's pH.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Glyph, bench, burette, glyphs, ph_meter, stand};
        bench(stage, 0.04, 1.2, 0.9);
        // The stirrer under the flask.
        stage.rect([0.24, 0.84], [0.66, 0.9], 0.01, ink::WALL, 1., 0.);
        stage.disc([0.6, 0.87], 0.01, ink::GREEN, 0.9, 0.6);
        let f = self.flask();
        stand(stage, 0.1, 0.84, 0.05, [0.45, 0.12]);
        let full = self.burette_ml();
        let left = (1. - f64::from(self.drops) * DROPLET / full).clamp(0., 1.) as f32;
        burette(stage, 0.45, 0.05, 0.3, left, ink::COOL, false);
        // The next drop, falling as the clock runs to it.
        let tip = 0.42;
        let y = tip + (f.surface() - tip) * self.clock.part() as f32;
        stage.disc([0.45, y], 0.006, ink::COOL, 0.9, 0.5);
        f.draw_liquid(stage);
        f.draw_molecules(
            stage,
            &[
                (glyphs(self.ions.count(0), TITR_PER), Glyph::Ion(ink::HOT)),
                (
                    glyphs(self.ions.count(1), TITR_PER),
                    Glyph::WithH(ink::COOL),
                ),
            ],
            0.008,
        );
        f.draw_glass(stage);
        ph_meter(stage, [0.92, 0.3], [0.56, 0.74], self.ph());
        kit::legend(
            stage,
            [1.0, 0.5],
            &[
                (
                    format!(
                        "base added {} mL",
                        crate::short(f64::from(self.drops) * DROPLET)
                    ),
                    ink::COOL,
                ),
                (format!("H⁺ {}", self.ions.count(0)), ink::HOT),
                (format!("OH⁻ {}", self.ions.count(1)), ink::COOL),
                (format!("one drawn: {TITR_PER} ions"), ink::MUTED),
                (
                    format!("burette holds {full} mL", full = crate::short(full)),
                    ink::MUTED,
                ),
            ],
        );
    }
    fn plot(&self) -> Plot {
        let end = 2. * self.law_equal();
        let law: Vec<[f64; 2]> = (0..=(end / DROPLET) as usize)
            .map(|d| [d as f64 * DROPLET, self.law_at(d as f64)])
            .collect();
        Plot {
            x: Axis::new("base added", 0., end).of::<crate::units::Millilitre>(),
            y: Axis::new("pH", 0., 14.),
            series: vec![
                Series::measured("counted", Trace::Dots, self.curve.clone(), ink::PINK),
                Series::theory("the law", Trace::Line, law),
                Series::theory("equal", Trace::Rule, vec![[self.law_equal(), 0.]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.restart();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.45, 0.74])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("mass-action", &self.ions)]
    }
    crate::inside!(ions);
}

pub const TITRATION: Lens = Lens {
    scale: Some(-2),
    formula: Some("ph"),
    params: TITR_PARAMS,
    poke: Some("A fresh flask"),
    ..super::spine::lens_of("titration", "5A", |seed| Box::new(Titration::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_ph_jumps_where_acid_and_base_are_equal() {
        let mut t = Titration::new(3);
        assert!((t.ph() - 1.).abs() < 1e-9 && (t.law_equal() - 25.).abs() < 1e-9);
        for _ in 0..49 {
            t.drop_in();
        }
        assert!(
            t.ph() < 3.5 && (t.ph() - t.law_at(49.)).abs() < 0.05,
            "{}",
            t.ph()
        );
        t.drop_in();
        assert!((t.ph() - 7.).abs() < 1e-9, "{}", t.ph());
        t.drop_in();
        assert!(
            t.ph() > 10.5 && (t.ph() - t.law_at(51.)).abs() < 0.05,
            "{}",
            t.ph()
        );
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_flask_turns_pink_only_with_base_left_over_and_the_meter_reads_ph() {
        let mut t = Titration::new(1);
        assert!(t.flask().tint != ink::PINK);
        while t.ions.count(1) == 0 && f64::from(t.drops) * DROPLET < t.burette_ml() {
            t.drop_in();
        }
        assert!(t.flask().tint == ink::PINK && t.ph() > 7.);
        let mut stage = Stage::default();
        t.draw(&mut stage);
        assert!(
            stage
                .tags
                .iter()
                .any(|s| s.text == format!("pH {}", crate::short(t.ph())))
        );
    }

    /// At any acid, each drop's ions are the base put in so far less those before (rounded
    /// once): at 140 mM the flask is neutral where acid and base are equal, and every drop's
    /// pH is the law's.
    #[test]
    fn the_drops_ions_add_up_to_the_base_put_in() {
        let mut t = Titration::new(2);
        t.set(&[140.]);
        while f64::from(t.drops) * DROPLET < t.burette_ml() {
            t.drop_in();
            let law = t.law_at(f64::from(t.drops));
            assert!(
                (t.ph() - law).abs() < 0.05,
                "{} mL: {} {law}",
                f64::from(t.drops) * DROPLET,
                t.ph()
            );
        }
    }
}
