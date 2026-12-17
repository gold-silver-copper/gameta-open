//! A nonvolatile solute lowers the vapour pressure. Pure water's vapour pressure climbs with
//! temperature as the share of its molecules with the heat to leave, the Boltzmann factor of
//! the latent heat one molecule takes (Clausius and Clapeyron); the solution's is that times
//! the lowering the vapour lens measures. Each boils where its pressure reaches the air's,
//! found by halving.

use super::vapour::{MOLAR_MASS, Raoult, solute_share};
use crate::phys::constants::BOLTZMANN;
use crate::phys::thermal::{boltzmann, kelvin, latent_heat};
use crate::units::*;
use crate::{
    AVOGADRO, Anchor, Axis, GAS, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider,
    Stage, Switch, Trace, curve, ink,
};

const MOLALITY: Slider<MolePerKilogram> =
    Slider::new(0, Range::new("molality", 0., 5., 4.).sym("m"));
const TEMPERATURE: Slider<Kelvin> =
    Slider::new(1, Range::new("bath temperature", 370., 378., 374.2));
const PARAMS: &[Param] = &[MOLALITY.param, TEMPERATURE.param];
/// Water: it boils at 100.0 °C at 1 atm (Chemistry 2e, Table 11.2); its latent heat of
/// vaporization, 2256 kJ/kg (University Physics 2, Table 1.4).
const BOILS_AT: Q<DegreeCelsius> = Q::new(100.);
const EXTERNAL: Q<Kilopascal> = Q::new(101.325);
const VAPORIZATION: Q<JoulePerKilogram> = Q::new(2256e3);
/// Water's boiling point elevation constant, measured (Chemistry 2e, Table 11.2): shown beside
/// the rise the run measures over the molality.
pub const KB_WATER: Q<KelvinKilogramPerMole> = Q::new(0.512);
const MOLE: Q<Mole> = Q::new(1.);
const KELVIN: Q<Kelvin> = Q::new(1.);
const RISE: &str = "boiling point rise";
const SOLUTION: &str = "solution boiling point";

struct Boiling {
    vapour: Raoult,
    molality: Q<MolePerKilogram>,
    temperature: Q<Kelvin>,
    lowering: bool,
}

/// The heat one molecule takes to leave the liquid: phase change's Q = m·L of a molecule's
/// mass and water's latent heat of vaporization a kilogram.
fn a_molecule() -> Q<Joule> {
    latent_heat(
        (MOLAR_MASS * MOLE).to::<Kilogram>() / AVOGADRO,
        VAPORIZATION,
    )
}

/// Where pure water boils at 1 atm, on the kelvin scale (temperature's own law).
fn boiling_point() -> Q<Kelvin> {
    kelvin(BOILS_AT)
}

/// The boiling point the law is worked apart with, never through temperature's law.
fn boils_apart() -> Q<Kelvin> {
    BOILS_AT.absolute()
}

/// The latent heat a mole, worked apart: M·L_v.
fn molar_apart() -> f64 {
    MOLAR_MASS.value() * VAPORIZATION.value()
}

impl Boiling {
    fn new(seed: u64) -> Self {
        let mut vapour = Raoult::new(seed);
        vapour.hold_solute(MOLALITY.start());
        Self {
            vapour,
            molality: MOLALITY.start(),
            temperature: TEMPERATURE.start(),
            lowering: true,
        }
    }

    /// The solution's vapour pressure as a share of the pure liquid's, measured by the vapour
    /// lens once read (none lowered without the solute at the surface).
    fn ratio(&self) -> Option<f64> {
        self.vapour.reading(self.lowering)
    }

    /// The spread chance gives the boiling point found from the measured lowering.
    fn spread(&self, temp: Q<Kelvin>) -> Q<Kelvin> {
        self.vapour.spread_at(temp, molar_apart())
    }

    /// The vapour pressure at `temp` of a liquid lowered to `ratio` of the pure one: the air's
    /// at the pure boiling point, times the Boltzmann factor of the heat a molecule needs past
    /// what it needs there, in touch with the liquid at k·T. One call: e^(−ℓ(1 − T/Tb)/kT) =
    /// e^(−ℓ/kT) / e^(−ℓ/kTb).
    fn pressure(temp: Q<Kelvin>, ratio: f64) -> Q<Kilopascal> {
        let past = a_molecule() * (1. - temp.value() / boiling_point().value());
        let kt: Q<Joule> = (BOLTZMANN * temp).to();
        EXTERNAL * (ratio * boltzmann(past.value(), kt.value()))
    }

    fn crossing(ratio: f64) -> Q<Kelvin> {
        let tb = boiling_point().value();
        let (mut lo, mut hi) = (tb - 60., tb + 60.);
        for _ in 0..36 {
            let t = (lo + hi) * 0.5;
            if Self::pressure(KELVIN * t, ratio) < EXTERNAL {
                lo = t;
            } else {
                hi = t;
            }
        }
        KELVIN * ((hi + lo) * 0.5)
    }

    /// The law worked apart (an ideal solution, Raoult's lowering): 1/T = 1/T_b + (R/ΔH_vap)
    /// ln x of the solvent's share x, with ΔH_vap = M·L_v a mole; the rise over T_b. Its dilute
    /// limit is ΔT_b = K_b m.
    fn predicted_rise(&self) -> Q<Kelvin> {
        let x = 1. - solute_share(self.molality).value();
        let tb = boils_apart().value();
        KELVIN * ((1. / tb + GAS / molar_apart() * x.ln()).recip() - tb)
    }

    /// A beaker standing in the bath at `x`: its solvent (blue) with the solute (grey) in
    /// its share of a fixed set of places, bubbles of vapour (as many as its pressure is past
    /// the ambient's, still where they are) once its vapour pressure `p` reaches the
    /// ambient's; over it a gauge whose needle stands upright at the ambient pressure and
    /// leans right past it, and the temperature it boils at.
    fn beaker(stage: &mut Stage, x: f32, solute: f64, p: Option<f64>, boils: Option<f64>) {
        use super::bench::{Flask, Glyph, Shape, dial};
        use crate::kit::spread;
        let ambient = EXTERNAL.value();
        let mut f = Flask::new(Shape::Beaker, [x, 0.86], 0.4, 0.44);
        f.level = 0.72;
        f.tint = ink::COOL;
        f.strength = 0.22;
        f.draw_liquid(stage);
        for i in 0..150 {
            let at = f.place(spread(i), 0.016);
            let grey = f64::from(spread(i * 7 + 3)[0]) < solute;
            Glyph::Ball(if grey { ink::MUTED } else { ink::COOL }).draw(stage, at, 0.0075, 0.);
        }
        if let Some(n) = p.map(Self::bubbles) {
            for i in 0..n {
                let at = f.place(spread(i * 5 + 101), 0.03);
                stage.ring(at, 0.012, 0.0015, ink::INK, 0.75, 0.3);
            }
        }
        f.draw_glass(stage);
        match p {
            Some(p) => dial(
                stage,
                [x, 0.15],
                0.075,
                (p / ambient - 1.) as f32 * 2.,
                "vapour pressure",
                format!("{p} kPa", p = crate::short(p)),
            ),
            None => stage.tag([x, 0.25], "sampling the vapour", ink::MUTED, Anchor::Middle),
        }
        if let Some(t) = boils {
            stage.tag(
                [x, 0.345],
                format!("boils at {t} K", t = crate::short(t)),
                ink::INK,
                Anchor::Middle,
            );
        }
    }
    /// Bubbles drawn in a beaker whose vapour pressure is `p` kPa: none below the ambient's,
    /// then four, and one more for each 1 % past it, at most 30.
    fn bubbles(p: f64) -> usize {
        let ambient = EXTERNAL.value();
        if p < ambient {
            0
        } else {
            (4. + 100. * (p / ambient - 1.)).min(30.) as usize
        }
    }
}

impl Model for Boiling {
    fn set(&mut self, values: &[f64]) {
        (self.molality, self.temperature) = (MOLALITY.read(values), TEMPERATURE.read(values));
        self.vapour.hold_solute(self.molality);
    }

    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.lowering = on;
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        self.vapour.run_held(dt.s(), self.lowering);
    }

    fn observables(&self) -> Vec<Observable> {
        let pure = Self::crossing(1.);
        let mut out = vec![Row::new("pure water's boiling point", pure).row()];
        if let Some(ratio) = self.ratio() {
            let sample = Self::crossing(ratio);
            let (rise, at) = (
                Row::new(RISE, sample - pure).against(self.predicted_rise()),
                Row::new(SOLUTION, sample).against(boils_apart() + self.predicted_rise()),
            );
            if self.lowering {
                let sd = self.spread(sample);
                out.push(rise.spread(sd).row());
                out.push(at.spread(sd).row());
            } else {
                out.push(rise.row());
                out.push(at.row());
            }
            if self.molality.value() > 0. {
                let k: Q<KelvinKilogramPerMole> = ((sample - pure) / self.molality).to();
                out.push(Row::new("rise over the molality", k).row());
            }
        }
        out
    }

    fn conditions(&self) -> Vec<Observable> {
        vec![Row::new("water's K_b, measured", KB_WATER).row()]
    }

    /// Two beakers in one heated bath, pure water and the solution, a thermometer in the
    /// bath between them; each with its gauge of vapour pressure against the ambient's and
    /// the temperature it boils at; bubbles where the vapour pressure reaches the ambient's.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{bath, bench, thermometer};
        bench(stage, 0.04, 1.56, 0.92);
        let (lo, hi) = (TEMPERATURE.min().value(), TEMPERATURE.max().value());
        let t = self.temperature.value();
        let warm = ((t - lo) / (hi - lo)) as f32;
        bath(stage, [0.12, 0.5], [1.48, 0.9], warm);
        stage.tag(
            [0.8, 0.885],
            format!("bath {t} K", t = crate::short(t)),
            ink::INK,
            Anchor::Middle,
        );
        thermometer(stage, [0.8, 0.82], 0.5, lo, hi, t);
        let pure = Self::crossing(1.).value();
        Self::beaker(
            stage,
            0.42,
            0.,
            Some(Self::pressure(self.temperature, 1.).value()),
            Some(pure),
        );
        let ratio = self.ratio();
        Self::beaker(
            stage,
            1.18,
            solute_share(self.molality).value(),
            ratio.map(|r| Self::pressure(self.temperature, r).value()),
            ratio.map(|r| Self::crossing(r).value()),
        );
        stage.tag([0.42, 0.04], "pure water", ink::COOL, Anchor::Middle);
        stage.tag([1.18, 0.04], "solution", ink::GREEN, Anchor::Middle);
        stage.tag(
            [0.8, 0.08],
            format!("ambient {} kPa", crate::short(EXTERNAL.value())),
            ink::MUTED,
            Anchor::Middle,
        );
        if let Some(r) = ratio
            && self.lowering
        {
            let sample = Self::crossing(r);
            stage.tag(
                [0.8, 0.13],
                format!(
                    "ΔT {} ± {} K",
                    crate::short(sample.value() - pure),
                    crate::short(self.spread(sample).value())
                ),
                ink::GREEN,
                Anchor::Middle,
            );
        }
    }

    fn plot(&self) -> Plot {
        let (lo, hi) = (TEMPERATURE.min().value(), TEMPERATURE.max().value());
        let at = |t: f64, r: f64| Self::pressure(KELVIN * t, r).value();
        let mut series = vec![
            Series::theory("ambient", Trace::Level, vec![[0., EXTERNAL.value()]]),
            Series::law("pure water", lo, hi, 90, |t| at(t, 1.)),
            Series::theory("bath", Trace::Rule, vec![[self.temperature.value(), 0.]]),
        ];
        if let Some(ratio) = self.ratio() {
            series.push(Series::measured(
                "solution",
                Trace::Line,
                curve(lo, hi, 90, |t| at(t, ratio)),
                ink::GREEN,
            ));
        }
        Plot {
            x: Axis::new("temperature", lo, hi).of::<crate::units::Kelvin>(),
            y: Axis::new("vapour pressure", 0., 1.05 * at(hi, 1.)).of::<crate::units::Kilopascal>(),
            series,
        }
    }

    fn grab(&self, [x, y]: [f32; 2]) -> Option<(usize, f64)> {
        ((0.12..=1.48).contains(&x) && (0.86..=0.92).contains(&y)).then(|| {
            (
                TEMPERATURE.index,
                TEMPERATURE.param.at(((x - 0.12) / 1.36) as f64),
            )
        })
    }

    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("vapour", &self.vapour)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([1.18, 0.62])]
    }
    crate::inside!(vapour);
}

pub const LENS: Lens = Lens {
    scale: Some(-2),
    formula: Some("boiling-point-elevation"),
    params: PARAMS,
    switches: &[Switch::part("solute lowering vapour pressure", "vapour", &[RISE]).after(40.)],
    ..super::spine::lens_of("boiling-elevation", "5A", |seed| {
        Box::new(Boiling::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pure_liquid_boils_where_its_pressure_is_the_airs_and_climbs_as_clausius_clapeyron() {
        // Worked apart: ln(P/P_b) = −(M L_v/R)(1/T − 1/T_b).
        assert!((Boiling::crossing(1.).value() - 373.15).abs() < 1e-6);
        let p = Boiling::pressure(Q::new(370.), 1.).value();
        let apart = 101.325 * (-0.018_02 * 2256e3 / GAS * (1. / 370. - 1. / 373.15)).exp();
        assert!((p / apart - 1.).abs() < 1e-9, "{p} {apart}");
        // The law's dilute limit is ΔT_b = K_b m, K_b = R T_b² / L_v: water's 0.512 °C/m.
        let kb = GAS * 373.15f64.powi(2) / 2256e3;
        assert!((kb - KB_WATER.value()).abs() < 0.002, "{kb}");
    }

    #[test]
    fn waters_boiling_point_and_kb_are_chemistry_2es_table() {
        // Table 11.2 of Colligative Properties: water's row, its boiling point (°C) and K_b.
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/openstax/chemistry-2e/m68783.cnxml"
        );
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let at = text
            .find("id=\"fs-idm37127680\"")
            .unwrap_or_else(|| panic!("no table"));
        let row = text[at..]
            .split("<row")
            .filter_map(|r| r.split("</row>").next())
            .find(|r| r.contains(">water<"))
            .unwrap_or_else(|| panic!("no water row"));
        let cells: Vec<f64> = row
            .split("<entry align=\"left\">")
            .skip(2)
            .filter_map(|c| c.split('<').next()?.trim().parse().ok())
            .collect();
        assert_eq!(cells.len(), 4, "{row}");
        assert_eq!(cells.first().copied(), Some(BOILS_AT.value()));
        assert_eq!(cells.get(1).copied(), Some(KB_WATER.value()));
    }

    #[test]
    fn sampled_boiling_rise_agrees_with_the_closed_form() {
        let mut model = Boiling::new(15);
        for molality in [1.5, 4.] {
            model.set(&[molality, 374.2]);
            for _ in 0..400 {
                model.step(crate::dt!(0.1));
            }
            let x = solute_share(Q::new(molality)).value();
            let molar = 0.018_02 * 2256e3;
            let expected = (1. / 373.15 + GAS / molar * (1. - x).ln()).recip() - 373.15;
            let sample = Boiling::crossing(model.ratio().unwrap_or(0.));
            let actual = (sample - Boiling::crossing(1.)).value();
            let sd = model.spread(sample).value();
            assert!(
                (actual - expected).abs() < 4. * sd,
                "{actual} vs {expected} ± {sd}"
            );
            assert!(sd < 0.2, "{sd}");
        }
    }

    #[test]
    fn the_beakers_show_the_models_pressures_and_boiling_points() {
        let mut model = Boiling::new(3);
        for _ in 0..200 {
            model.step(crate::dt!(0.1));
        }
        let mut stage = Stage::default();
        model.draw(&mut stage);
        let has = |t: String| stage.tags.iter().any(|x| x.text == t);
        let ratio = model.ratio().unwrap_or(0.);
        let t = model.temperature;
        let p = |r| Boiling::pressure(t, r).value();
        let at = |r| Boiling::crossing(r).value();
        assert!(has(format!("{} kPa", crate::short(p(1.)))));
        assert!(has(format!("{} kPa", crate::short(p(ratio)))));
        assert!(has(format!("boils at {} K", crate::short(at(1.)))));
        assert!(has(format!("boils at {} K", crate::short(at(ratio)))));
        // Bubbles only where the vapour pressure reaches the ambient's: at 374.2 K pure water
        // (boiling at 373.15 K) boils, the solution (near 375 K) does not.
        assert!(at(1.) < t.value() && at(ratio) > t.value());
        assert!(Boiling::bubbles(p(1.)) >= 4);
        assert_eq!(Boiling::bubbles(p(ratio)), 0);
    }
}
