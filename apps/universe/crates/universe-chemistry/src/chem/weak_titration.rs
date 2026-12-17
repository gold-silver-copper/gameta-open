//! A burette feeds strong base into an ideal dilute weak-acid flask.

use super::weak_acid::WeakAcid;
use crate::kit;
use crate::units::*;
use crate::{
    Axis, Inside, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Trace, curve, ink,
};

const ACID_ML: f64 = 24.;
const ACID: f64 = 0.024;
const BASE: f64 = 0.036;
const EQUAL_ML: f64 = ACID * ACID_ML / BASE;
const PH: &str = "flask pH";
const DOSE: Slider<Millilitre> = Slider::new(0, Range::new("NaOH delivered", 0., 32., 8.));
const PKA: Slider<Pure> = Slider::new(1, Range::new("acid pKa", 3.4, 5.1, 4.45));
const PARAMS: &[Param] = &[DOSE.param, PKA.param];
const ONE: Q<Pure> = Q::new(1.);
/// The time the slowest flask of the range takes to react (the most base, about 3 s).
const REACTED: Q<Second> = Q::new(3.);
const ML: Q<Millilitre> = Q::new(1.);
const MMOL: Q<Millimole> = Q::new(1.);

struct WeakTitration {
    acid: WeakAcid,
    /// The base delivered, mL, and the acid's pKa.
    dose: Q<Millilitre>,
    pka: Q<Pure>,
    acid_exchange: bool,
    tried: Vec<[f64; 2]>,
    /// How fast the acid's ionized share moved in the last step of some time (a share a
    /// second), and the time since the last change: the flask has reacted when its share no longer moves, or once it has had the
    /// time the slowest flask of the range takes (about 3 s, the most base).
    moved: Option<Q<Pure>>,
    since: Q<Second>,
}

impl WeakTitration {
    fn new() -> Self {
        let mut m = Self {
            acid: WeakAcid::new(),
            dose: DOSE.start(),
            pka: PKA.start(),
            acid_exchange: true,
            tried: Vec::new(),
            moved: None,
            since: Q::new(0.),
        };
        m.mix();
        m
    }

    fn mix(&mut self) {
        let (acid, sodium) = Self::concentrations(self.dose.value());
        self.acid.mix(acid, sodium, self.pka.value());
    }

    /// Whether the flask has reacted since the last change.
    fn reacted(&self) -> bool {
        self.moved.is_some_and(|m| m <= ONE * 6e-4) || self.since >= REACTED
    }

    fn concentrations(dose: f64) -> (f64, f64) {
        let ml = ACID_ML + dose;
        (ACID * ACID_ML / ml, BASE * dose / ml)
    }

    fn expected(dose: f64, pka: f64) -> f64 {
        let (c, sodium) = Self::concentrations(dose);
        WeakAcid::equilibrium_ph(c, sodium, pka)
    }
}

impl Model for WeakTitration {
    fn set(&mut self, values: &[f64]) {
        let (dose, pka) = (DOSE.read(values), PKA.read(values));
        if (dose, pka) != (self.dose, self.pka) {
            self.moved = None;
            self.since = Q::new(0.);
        }
        if pka != self.pka {
            self.pka = pka;
            self.tried.clear();
        }
        self.dose = dose;
        self.mix();
    }

    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.acid_exchange {
            self.acid_exchange = on;
            self.acid.poke();
            self.tried.clear();
            self.moved = None;
            self.since = Q::new(0.);
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        self.since = self.since + Q::<Second>::new(1.) * dt.at_most(0.1).s();
        if dt == crate::Dt::ZERO {
            // No time, no reaction: what moved is not known yet.
        } else if self.acid_exchange {
            let before = self.acid.fraction();
            self.acid.step(dt);
            self.moved = Some(ONE * ((self.acid.fraction() - before).abs() / dt.s()));
        } else {
            // No exchange: the flask holds as it is, nothing left to react.
            self.moved = Some(ONE * 0.);
        }
        let dose = self.dose.value();
        crate::kit::keep(&mut self.tried, [dose, self.acid.ph()], 0.18);
    }

    fn observables(&self) -> Vec<Observable> {
        vec![
            // Scored once the flask has reacted: its acid's share no longer moving.
            Row::new(PH, ONE * self.acid.ph())
                .against(ONE * Self::expected(self.dose.value(), self.pka.value()))
                .row()
                .waiting_if(!self.reacted()),
            Row::new("flask volume", ML * (ACID_ML + self.dose.value())).row(),
            Row::new("NaOH delivered", MMOL * (self.dose.value() * BASE)).row(),
            Row::new("equivalence", ML * EQUAL_ML).row(),
        ]
    }

    /// A burette of NaOH over a conical flask of the weak acid: the burette emptied by the
    /// base delivered, the flask as full as its acid and that base; its acid as HA (with
    /// its H) and A⁻ in the model's shares; a pH meter in it reading the model's pH.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Glyph, Shape, bench, burette, ph_meter, stand};
        bench(stage, 0.04, 1.2, 0.9);
        let mut f = Flask::new(Shape::Conical, [0.45, 0.9], 0.56, 0.4);
        let most = DOSE.max().value();
        f.level = (0.35 + 0.45 * (ACID_ML + self.dose.value()) / (ACID_ML + most)) as f32;
        f.tint = ink::COOL;
        f.strength = 0.12;
        stand(stage, 0.1, 0.9, 0.05, [0.45, 0.12]);
        burette(
            stage,
            0.45,
            0.05,
            0.3,
            (1. - self.dose.value() / most) as f32,
            ink::VIOLET,
            false,
        );
        f.draw_liquid(stage);
        let x = self.acid.fraction();
        for i in 0..90 {
            let at = f.place(crate::kit::spread(i), 0.016);
            let g = if (i as f64 + 0.5) / 90. < x {
                Glyph::Ball(ink::GREEN)
            } else {
                Glyph::WithH(ink::COOL)
            };
            g.draw(stage, at, 0.009, i as f32 * 2.4);
        }
        f.draw_glass(stage);
        ph_meter(stage, [0.92, 0.3], [0.56, 0.78], self.acid.ph());
        kit::legend(
            stage,
            [1.0, 0.5],
            &[
                (
                    format!(
                        "NaOH {} mL of {} to equal",
                        crate::short(self.dose.value()),
                        crate::short(EQUAL_ML)
                    ),
                    ink::VIOLET,
                ),
                (format!("HA {} %", crate::short(100. * (1. - x))), ink::COOL),
                (format!("A⁻ {} %", crate::short(100. * x)), ink::GREEN),
                (
                    format!("flask {} mL", crate::short(ACID_ML + self.dose.value())),
                    ink::MUTED,
                ),
            ],
        );
    }

    fn plot(&self) -> Plot {
        let most = DOSE.max().value();
        let mut law = curve(0., most, 160, |dose| Self::expected(dose, self.pka.value()));
        law.push([EQUAL_ML, Self::expected(EQUAL_ML, self.pka.value())]);
        law.sort_by(|a, b| a[0].total_cmp(&b[0]));
        Plot {
            x: Axis::new("NaOH delivered", 0., most).of::<crate::units::Millilitre>(),
            y: Axis::new("pH", 0., 14.),
            series: vec![
                Series::theory("equilibrium", Trace::Line, law),
                Series::theory("equivalence", Trace::Rule, vec![[EQUAL_ML, 0.]]),
                Series::measured("flask", Trace::Dots, self.tried.clone(), ink::GREEN),
            ],
        }
    }

    fn poke(&mut self) {
        self.tried.clear();
        self.acid.poke();
        self.moved = None;
        self.since = Q::new(0.);
    }

    fn grab(&self, [x, y]: [f32; 2]) -> Option<(usize, f64)> {
        ((0.70..=0.88).contains(&x) && (0.06..=0.45).contains(&y))
            .then(|| (0, DOSE.param.at(((y - 0.09) / 0.275) as f64)))
    }

    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("weak-acid", &self.acid)]
    }

    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.45, 0.78])]
    }

    crate::inside!(acid);
}

pub const LENS: Lens = Lens {
    scale: Some(-2),
    formula: Some("conjugate-hydrolysis"),
    params: PARAMS,
    switches: &[Switch::part("acid exchanging protons", "weak-acid", &[PH]).after(4.)],
    inside: &[Inside::new("weak-acid", 0, &[PH]).after(4.)],
    poke: Some("Reset the trace"),
    ..super::spine::lens_of("weak-titration", "5A", |_| Box::new(WeakTitration::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equivalence_is_basic_and_excess_base_sets_the_final_ph() {
        let mut flask = WeakTitration::new();
        let pka = 4.45;
        // At equivalence hydroxide comes almost entirely from A⁻ hydrolysis:
        // [OH⁻] ≈ √(Kb * total A), the weak-base approximation.
        flask.set(&[16., pka]);
        for _ in 0..400 {
            flask.step(crate::dt!(0.05));
        }
        let eq = 14. + (10f64.powf(pka - 14.) * 0.0144).sqrt().log10();
        assert!(
            (flask.acid.ph() - eq).abs() < 0.01,
            "{} vs {eq}",
            flask.acid.ph()
        );
        // Twice the equivalence dose leaves 0.576 mmol excess in 56 mL.
        flask.set(&[32., pka]);
        for _ in 0..400 {
            flask.step(crate::dt!(0.05));
        }
        let excess = 14. + (0.576f64 / 56.).log10();
        assert!((flask.acid.ph() - excess).abs() < 0.01);
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_meter_reads_the_flasks_ph_and_the_burette_the_dose() {
        let mut m = WeakTitration::new();
        m.set(&[12., PKA.start().value()]);
        for _ in 0..20 {
            m.step(crate::dt!(0.05));
        }
        let mut stage = Stage::default();
        m.draw(&mut stage);
        let has = |t: String| stage.tags.iter().any(|x| x.text == t);
        assert!(has(format!("pH {}", crate::short(m.acid.ph()))));
        assert!(has(format!(
            "NaOH {} mL of {} to equal",
            crate::short(m.dose.value()),
            crate::short(EQUAL_ML)
        )));
    }

    /// The equilibrium pH is not scored before the flask has reacted: at the start, and after
    /// the base is changed, the row waits until the acid's share stops moving.
    #[test]
    fn the_ph_is_scored_only_once_the_flask_has_reacted() {
        let mut m = WeakTitration::new();
        let scored = |m: &WeakTitration| m.observables().first().is_some_and(|o| !o.is_waiting());
        assert!(!scored(&m));
        // A step of no time moves nothing and reacts nothing.
        m.step(crate::dt!(0.));
        assert!(!scored(&m));
        for _ in 0..400 {
            m.step(crate::dt!(0.05));
        }
        assert!(scored(&m));
        m.set(&[12., m.pka.value()]);
        assert!(!scored(&m));
        m.step(crate::dt!(0.));
        assert!(!scored(&m));
    }
}
