//! A solute lowers the freezing point. Water freezes where its liquid's pull to stay liquid
//! falls to the ice's: below the melting point the share of the liquid's molecules with the
//! heat to stay liquid is the Boltzmann factor of the latent heat one molecule gives up in
//! freezing (phase change's Q = m·L of a molecule), past what it gives up at the melting point.
//! A solute lowers the liquid's pull by the share the vapour lens measures (the vapour over
//! it lowered as much), so the solution must be colder before the ice wins: found by halving.

use super::vapour::{MOLAR_MASS, Raoult, solute_share};
use crate::phys::constants::BOLTZMANN;
use crate::phys::thermal::{boltzmann, kelvin, latent_heat};
use crate::units::*;
use crate::{
    AVOGADRO, Anchor, Axis, GAS, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider,
    Stage, Switch, Trace, ink,
};

const MOLALITY: Slider<MolePerKilogram> =
    Slider::new(0, Range::new("molality", 0., 3., 2.8).sym("m"));
const BATH: Slider<Kelvin> = Slider::new(1, Range::new("bath temperature", 262., 276., 270.5));
const PARAMS: &[Param] = &[MOLALITY.param, BATH.param];
/// Water: it freezes at 0.00 °C (Chemistry 2e, Table 11.2); its latent heat of fusion,
/// 334 kJ/kg (University Physics 2, Table 1.4).
const MELTS_AT: Q<DegreeCelsius> = Q::new(0.);
const FUSION: Q<JoulePerKilogram> = Q::new(334e3);
/// Water's freezing point depression constant, measured (Chemistry 2e, Table 11.2): shown beside
/// the lowering the run measures over the molality.
pub const KF_WATER: Q<KelvinKilogramPerMole> = Q::new(1.86);
const MOLE: Q<Mole> = Q::new(1.);
const KELVIN: Q<Kelvin> = Q::new(1.);
const MOL_KG: Q<MolePerKilogram> = Q::new(1.);
const LOWERING: &str = "freezing point lowering";
const SOLUTION: &str = "solution freezing point";

struct Freezing {
    vapour: Raoult,
    molality: Q<MolePerKilogram>,
    bath: Q<Kelvin>,
    lowering: bool,
    /// The freezing point measured at each molality tried.
    tried: Vec<[f64; 2]>,
}

/// Where pure water melts and freezes, on the kelvin scale (temperature's own law).
fn melting_point() -> Q<Kelvin> {
    kelvin(MELTS_AT)
}

/// The heat one molecule gives up in freezing: phase change's Q = m·L of a molecule's mass and
/// water's latent heat of fusion a kilogram.
fn a_molecule() -> Q<Joule> {
    latent_heat((MOLAR_MASS * MOLE).to::<Kilogram>() / AVOGADRO, FUSION)
}

/// The melting point the law is worked apart with, never through temperature's law.
fn melts_apart() -> Q<Kelvin> {
    MELTS_AT.absolute()
}

/// The liquid's pull to stay liquid against the ice's at `temp`, for the pure liquid: the
/// Boltzmann factor of the heat a molecule gives up in freezing past what it gives up at the
/// melting point, at k·T. One at the melting point, less below it.
fn liquid_against_ice(temp: Q<Kelvin>) -> f64 {
    let past = a_molecule() * (1. - temp.value() / melting_point().value());
    let kt: Q<Joule> = (BOLTZMANN * temp).to();
    boltzmann(past.value(), kt.value())
}

/// Where a liquid whose pull is lowered to `ratio` of the pure liquid's freezes: where the
/// pure liquid's pull, falling with the cold, falls to `ratio`, found by halving.
fn freezes_at(ratio: f64) -> Q<Kelvin> {
    let top = melting_point().value();
    KELVIN
        * crate::kit::bisect(top - 40., top, 40, |t| {
            liquid_against_ice(KELVIN * t) <= ratio
        })
}

/// The law worked apart (an ideal solution, Raoult's lowering): 1/T = 1/T_f − (R/ΔH_fus) ln x
/// of the solvent's share x, with ΔH_fus = M·L_f a mole; its dilute limit is ΔT_f = K_f m.
fn law(solute: Q<Pure>) -> Q<Kelvin> {
    let tf = melts_apart().value();
    let molar = MOLAR_MASS.value() * FUSION.value();
    KELVIN * (1. / tf - GAS / molar * (1. - solute.value()).ln()).recip()
}

impl Freezing {
    fn new(seed: u64) -> Self {
        let mut vapour = Raoult::new(seed);
        vapour.hold_solute(MOLALITY.start());
        Self {
            vapour,
            molality: MOLALITY.start(),
            bath: BATH.start(),
            lowering: true,
            tried: Vec::new(),
        }
    }

    /// The spread chance gives the freezing point found from the measured lowering (the
    /// liquid's pull lowered as its vapour is).
    fn spread(&self, temp: Q<Kelvin>) -> Q<Kelvin> {
        self.vapour
            .spread_at(temp, MOLAR_MASS.value() * FUSION.value())
    }

    /// The solution's freezing point measured, once the vapour has been read: where the
    /// liquid's pull is lowered as much as the vapour lens measures.
    fn measured(&self) -> Option<Q<Kelvin>> {
        self.vapour.reading(self.lowering).map(freezes_at)
    }

    /// A test tube standing in the bath at `x`: water (blue) with the solute (grey) in its
    /// share of a fixed set of places, frozen into a lattice when the bath is below the
    /// freezing point `fp`; over it the temperature it freezes at.
    fn tube(stage: &mut Stage, x: f32, solute: f64, frozen: bool, fp: Option<Q<Kelvin>>) {
        use super::bench::{Flask, Glyph, Shape};
        use crate::kit::spread;
        let mut f = Flask::new(Shape::Beaker, [x, 0.84], 0.16, 0.5);
        f.level = 0.8;
        f.tint = if frozen { ink::INK } else { ink::COOL };
        f.strength = if frozen { 0.35 } else { 0.22 };
        f.draw_liquid(stage);
        for i in 0..90 {
            let grey = f64::from(spread(i * 7 + 3)[0]) < solute;
            let at = if frozen && !grey {
                // Ice: each water molecule in its place of a hexagonal lattice.
                let (row, col) = (i / 9, i % 9);
                let shift = if row % 2 == 0 { 0. } else { 0.5 };
                f.place(
                    [(col as f32 + shift + 0.25) / 9.5, (row as f32 + 0.5) / 10.],
                    0.014,
                )
            } else {
                f.place(spread(i), 0.014)
            };
            let k = match (grey, frozen) {
                (true, _) => ink::MUTED,
                (false, true) => [0.85, 0.92, 1.],
                (false, false) => ink::COOL,
            };
            Glyph::Ball(k).draw(stage, at, 0.0075, 0.);
        }
        f.draw_glass(stage);
        match fp {
            Some(t) => stage.tag(
                [x, 0.27],
                format!("freezes at {} K", crate::short(t.value())),
                ink::INK,
                Anchor::Middle,
            ),
            None => stage.tag([x, 0.27], "sampling the liquid", ink::MUTED, Anchor::Middle),
        }
        stage.tag(
            [x, 0.32],
            if frozen { "frozen" } else { "liquid" },
            ink::MUTED,
            Anchor::Middle,
        );
    }
}

impl Model for Freezing {
    fn set(&mut self, values: &[f64]) {
        (self.molality, self.bath) = (MOLALITY.read(values), BATH.read(values));
        self.vapour.hold_solute(self.molality);
    }

    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.lowering {
            self.lowering = on;
            self.tried.clear();
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        self.vapour.run_held(dt.s(), self.lowering);
        if let Some(t) = self.measured() {
            let x = self.molality.value();
            crate::kit::keep(&mut self.tried, [x, t.value()], 0.05);
        }
    }

    fn observables(&self) -> Vec<Observable> {
        let pure = freezes_at(1.);
        let mut out = vec![Row::new("pure water's freezing point", pure).row()];
        if let Some(sample) = self.measured() {
            let at = law(solute_share(self.molality));
            let (lowered, there) = (
                Row::new(LOWERING, pure - sample).against(melts_apart() - at),
                Row::new(SOLUTION, sample).against(at),
            );
            if self.lowering {
                let sd = self.spread(sample);
                out.push(lowered.spread(sd).row());
                out.push(there.spread(sd).row());
            } else {
                out.push(lowered.row());
                out.push(there.row());
            }
            if self.molality.value() > 0. {
                let k: Q<KelvinKilogramPerMole> = ((pure - sample) / self.molality).to();
                out.push(Row::new("lowering over the molality", k).row());
            }
        }
        out
    }

    fn conditions(&self) -> Vec<Observable> {
        vec![Row::new("water's K_f, measured", KF_WATER).row()]
    }

    /// Two test tubes in one cold bath, pure water and the solution, a thermometer in the
    /// bath between them; each frozen when the bath is below its freezing point, with the
    /// temperature it freezes at.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{bath, bench, thermometer};
        bench(stage, 0.04, 1.56, 0.92);
        let (lo, hi) = (BATH.min().value(), BATH.max().value());
        let t = self.bath.value();
        bath(
            stage,
            [0.2, 0.5],
            [1.4, 0.9],
            ((t - lo) / (hi - lo)) as f32 * 0.3,
        );
        stage.tag(
            [0.8, 0.885],
            format!("bath {t} K", t = crate::short(t)),
            ink::INK,
            Anchor::Middle,
        );
        thermometer(stage, [0.8, 0.82], 0.5, lo, hi, t);
        let pure = freezes_at(1.);
        Self::tube(stage, 0.45, 0., self.bath < pure, Some(pure));
        let fp = self.measured();
        Self::tube(
            stage,
            1.15,
            solute_share(self.molality).value(),
            fp.is_some_and(|fp| self.bath < fp),
            fp,
        );
        stage.tag([0.45, 0.04], "pure water", ink::COOL, Anchor::Middle);
        stage.tag([1.15, 0.04], "solution", ink::GREEN, Anchor::Middle);
        if let Some(fp) = fp
            && self.lowering
        {
            stage.tag(
                [0.8, 0.13],
                format!(
                    "ΔT {} ± {} K",
                    crate::short((pure - fp).value()),
                    crate::short(self.spread(fp).value())
                ),
                ink::GREEN,
                Anchor::Middle,
            );
        }
    }

    fn plot(&self) -> Plot {
        let (m0, m1) = (MOLALITY.min().value(), MOLALITY.max().value());
        let low = law(solute_share(MOLALITY.max())).value() - 1.;
        Plot {
            x: Axis::new("molality", m0, m1).of::<crate::units::MolePerKilogram>(),
            y: Axis::new("freezing point", low, 274.).of::<crate::units::Kelvin>(),
            series: vec![
                Series::law("the law", m0, m1, 60, |m| {
                    law(solute_share(MOL_KG * m)).value()
                }),
                Series::theory("bath", Trace::Level, vec![[0., self.bath.value()]]),
                Series::measured("measured", Trace::Dots, self.tried.clone(), ink::GREEN),
            ],
        }
    }

    fn grab(&self, [x, y]: [f32; 2]) -> Option<(usize, f64)> {
        ((0.2..=1.4).contains(&x) && (0.86..=0.92).contains(&y))
            .then(|| (BATH.index, BATH.param.at(((x - 0.2) / 1.2) as f64)))
    }

    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("vapour", &self.vapour)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([1.15, 0.6])]
    }
    crate::inside!(vapour);
}

pub const LENS: Lens = Lens {
    scale: Some(-2),
    formula: Some("freezing-point-depression"),
    params: PARAMS,
    switches: &[Switch::part("solute lowering the liquid", "vapour", &[LOWERING]).after(40.)],
    ..super::spine::lens_of("freezing-depression", "5A", |seed| {
        Box::new(Freezing::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pure_water_freezes_at_its_melting_point_and_its_pull_falls_as_the_law_says() {
        assert!((freezes_at(1.).value() - 273.15).abs() < 1e-6);
        // Worked apart: ln(pull) = −(M L_f / R)(1/T − 1/T_f).
        let t = 268.;
        let apart = (-0.018_02 * 334e3 / GAS * (1. / t - 1. / 273.15)).exp();
        let pull = liquid_against_ice(Q::new(t));
        assert!((pull / apart - 1.).abs() < 1e-9, "{pull} {apart}");
        // The law's dilute limit is ΔT_f = K_f m, K_f = R T_f² / L_f: water's 1.86 °C/m
        // (Chemistry 2e, Table 11.2).
        let kf = GAS * 273.15f64.powi(2) / 334e3;
        assert!((kf - 1.86).abs() < 0.01, "{kf}");
        let m = 0.01;
        let dt = 273.15 - law(solute_share(Q::new(m))).value();
        assert!((dt / (kf * m) - 1.).abs() < 1e-3, "{dt} {}", kf * m);
        // The share at a molality, apart: 1 mol in a kilogram of water's 55.49 mol.
        let x = solute_share(Q::new(1.)).value();
        assert!((x - 1. / (1. + 1. / 0.018_02)).abs() < 1e-12, "{x}");
    }

    #[test]
    fn waters_freezing_point_and_kf_are_chemistry_2es_table() {
        // Table 11.2 of Colligative Properties: water's row, its freezing point (°C) and K_f.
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
        assert_eq!(cells.get(2).copied(), Some(MELTS_AT.value()));
        assert_eq!(cells.get(3).copied(), Some(KF_WATER.value()));
    }

    #[test]
    fn the_measured_freezing_point_agrees_with_the_law() {
        let mut model = Freezing::new(11);
        for molality in [1., 2.8] {
            model.set(&[molality, 268.]);
            for _ in 0..300 {
                model.step(crate::dt!(0.1));
            }
            let Some(t) = model.measured() else {
                panic!("not read at {molality}");
            };
            let want = law(solute_share(Q::new(molality))).value();
            let sd = model.spread(t).value();
            assert!((t.value() - want).abs() < 4. * sd, "{t:?} {want} ± {sd}");
            assert!(sd < 0.5, "{sd}");
        }
    }

    #[test]
    fn a_tube_is_frozen_only_below_its_measured_freezing_point() {
        let mut model = Freezing::new(3);
        model.set(&[2.8, 270.]);
        for _ in 0..200 {
            model.step(crate::dt!(0.1));
        }
        let mut stage = Stage::default();
        model.draw(&mut stage);
        let has = |t: &str| stage.tags.iter().any(|x| x.text == t);
        let Some(fp) = model.measured() else {
            panic!("not read");
        };
        assert!(has(&format!("freezes at {} K", crate::short(fp.value()))));
        assert!(has("freezes at 273 K"));
        // At 270 K pure water (273.15 K) is frozen and the solution (near 268 K) is not.
        assert!(fp.value() < 270.);
        assert!(has("frozen") && has("liquid"));
    }
}
