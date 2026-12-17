//! Unimolecular departure, then cation capture from a nucleophile reservoir.

use super::bench::Glyph;
use super::first_order::{Clock, FirstOrder};
use super::solution3d::Kind;
use crate::kit;
use crate::math::functions::exp;
use crate::math::number::square_root_of;
use crate::math::{MassAction, Reaction};
use crate::units::*;
use crate::{
    Axis, Lens, Model, Observable, Param, Plot, Range, Rgb, Row, Series, Slider, Stage, Switch,
    Trace, ink,
};

const ION: Slider<PerSecond> = Slider::new(
    0,
    Range::new("ionization constant", 0.12, 0.55, 0.32)
        .log()
        .sym("k"),
);
const NU: Slider<Micromolar> = Slider::new(1, Range::new("[Nu⁻] reservoir", 0.6, 4.6, 2.6));
const PARAMS: &[Param] = &[ION.param, NU.param];
const MICROMOLAR: Q<Micromolar> = Q::new(1.);
const N: usize = 3800;
const PER: f64 = 1000.;
/// Molecules a glyph in the beaker.
const SN1_PER: u64 = 30;
const CAPTURE_K: f64 = 0.85;
/// Each kind in the beaker: its name, the ink it is keyed, plotted and drawn in, its glyph
/// and its molecule.
const KINDS: [(&str, Rgb, Glyph, Kind); 4] = [
    (
        "R–X",
        ink::COOL,
        Glyph::Tetra(ink::COOL),
        Kind::TertButylChloride,
    ),
    ("R⁺", ink::GOLD, Glyph::Planar, Kind::TertButylCation),
    (
        "R–Nu",
        ink::VIOLET,
        Glyph::Tetra(ink::VIOLET),
        Kind::TertButylNu,
    ),
    (
        "Nu⁻",
        ink::VIOLET,
        Glyph::Ball(ink::VIOLET),
        Kind::Nucleophile,
    ),
];
const SPECIES: &[(&str, Rgb)] = &[(KINDS[1].0, KINDS[1].1), (KINDS[2].0, KINDS[2].1)];
const SUBSTRATE: &str = "[R–X]";
const PRODUCT: &str = "[R–Nu]";

struct Sn1 {
    ionization: FirstOrder,
    capture: MassAction,
    seed: u64,
    rate: Q<PerSecond>,
    nu: Q<Micromolar>,
    leaves: bool,
    traps: bool,
}

impl Sn1 {
    fn new(seed: u64) -> Self {
        Self {
            ionization: FirstOrder::of(
                seed,
                N,
                ION.start().value(),
                PER,
                (Given::of::<Micromolar>(), Clock::Second),
            ),
            capture: MassAction::new(
                seed ^ 91,
                SPECIES,
                &[0, 0],
                vec![Reaction::new(&[0], &[1], 0.)],
            ),
            seed,
            rate: ION.start(),
            nu: NU.start(),
            leaves: true,
            traps: true,
        }
    }

    fn a0() -> f64 {
        N as f64 / PER
    }

    // Closed form for consecutive linear reactions. The numerical C⁺ arrivals
    // come from counted events in FirstOrder, not from this prediction.
    fn law(&self, t: f64) -> [f64; 3] {
        let a = self.rate.value();
        let b = CAPTURE_K * self.nu.value();
        let start = Self::a0();
        let reactant = start * exp(-a * t);
        let intermediate = if (b - a).abs() < 1e-7 {
            a * t * reactant
        } else {
            a / (b - a) * (reactant - start * exp(-b * t))
        };
        [reactant, intermediate, start - reactant - intermediate]
    }

    fn conc(&self) -> [f64; 3] {
        [
            self.ionization.conc(),
            self.capture.count(0) as f64 / PER,
            self.capture.count(1) as f64 / PER,
        ]
    }

    /// The glyphs (one per 30 molecules) of each kind, the nucleophile as plentiful as its
    /// reservoir.
    fn glyphs(&self) -> [usize; 4] {
        let [rx, ion, product] = self.conc();
        [rx, ion, product, self.nu.value()]
            .map(|c| super::bench::glyphs((c * PER).round() as u64, SN1_PER))
    }

    fn legend(&self) -> Vec<(String, Rgb)> {
        let [.., (nu, nu_ink, ..)] = KINDS;
        (KINDS.iter().zip(self.conc()))
            .map(|((name, k, ..), c)| (format!("{name} {c} µM", c = crate::short(c)), *k))
            .chain([
                (
                    format!("{nu} {} µM, held", crate::short(self.nu.value())),
                    nu_ink,
                ),
                (format!("one drawn: {SN1_PER} molecules"), ink::MUTED),
            ])
            .collect()
    }
}

impl Model for Sn1 {
    fn set(&mut self, values: &[f64]) {
        let (rate, nu) = (ION.read(values), NU.read(values));
        if (rate, nu) != (self.rate, self.nu) {
            if rate != self.rate {
                self.ionization = FirstOrder::of(
                    self.seed,
                    N,
                    rate.value(),
                    PER,
                    (Given::of::<Micromolar>(), Clock::Second),
                );
            }
            (self.rate, self.nu) = (rate, nu);
            self.poke();
        }
    }

    fn switch(&mut self, index: usize, on: bool) {
        let which = match index {
            0 => &mut self.leaves,
            1 => &mut self.traps,
            _ => return,
        };
        if *which != on {
            *which = on;
            self.poke();
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if self.leaves {
            let before = self.ionization.sample.nuclei.left();
            self.ionization.sample.advance(dt);
            let after = self.ionization.sample.nuclei.left();
            self.capture.add(0, before.saturating_sub(after) as i64);
        }
        self.capture.e.set_rate(
            0,
            if self.traps {
                CAPTURE_K * self.nu.value()
            } else {
                0.
            },
        );
        self.capture.advance(dt);
    }

    fn observables(&self) -> Vec<Observable> {
        let [rx, ion, product] = self.conc();
        let [rx_law, ion_law, product_law] = self.law(self.capture.e.time);
        let row = |name, x, law: f64| {
            let variance = law * (1. - law / Self::a0()).max(0.) / PER;
            Row::new(name, MICROMOLAR * x)
                .against(MICROMOLAR * law)
                .spread(MICROMOLAR * square_root_of(variance))
                .row()
        };
        vec![
            row(SUBSTRATE, rx, rx_law),
            row("[R⁺]", ion, ion_law),
            row(PRODUCT, product, product_law),
        ]
    }

    /// A beaker of the substrate, the cations it falls apart into and the product they
    /// become, each drawn as the molecule it is (R–X a carbon with three hydrogens and its
    /// halide, R⁺ flat and bare, R–Nu), as many as the model counts (one drawn per 30), and
    /// the nucleophile as plentiful as its reservoir.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Shape, bench};
        bench(stage, 0.04, 1.0, 0.9);
        let mut f = Flask::new(Shape::Beaker, [0.45, 0.9], 0.62, 0.6);
        f.level = 0.85;
        f.tint = ink::GOLD;
        f.strength = 0.1;
        f.draw_liquid(stage);
        let mols = self.glyphs().into_iter().zip(KINDS.map(|k| k.2));
        f.draw_molecules(stage, &mols.collect::<Vec<_>>(), 0.011);
        f.draw_glass(stage);
        kit::legend(stage, [1.02, 0.14], &self.legend());
    }
    /// The same beaker in three dimensions: each molecule counted (one per 30) as the
    /// molecule it is, tert-butyl chloride, the flat tert-butyl cation with its empty p orbital,
    /// the product and the nucleophile, turned its own way.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use super::solution3d;
        let counts = self.glyphs();
        let mols = counts.into_iter().zip(KINDS.map(|k| k.3));
        let mut s = solution3d::solid(&mols.collect::<Vec<_>>(), solution3d::view());
        let names = KINDS.map(|k| k.0);
        solution3d::dress(&mut s, &counts, &names, self.legend(), &[0, 1]);
        Some(s)
    }
    fn plot(&self) -> Plot {
        let [
            (rx, rx_ink, ..),
            (ion, ion_ink, ..),
            (product, product_ink, ..),
            _,
        ] = KINDS;
        let end = self.capture.e.time.max(8.);
        let substrate = self
            .ionization
            .sample
            .nuclei
            .trace()
            .into_iter()
            .map(|[t, n]| [t, n / PER])
            .collect();
        let data = |i| {
            self.capture
                .e
                .trace(i)
                .into_iter()
                .map(|[t, n]| [t, n / PER])
                .collect()
        };
        Plot {
            x: Axis::new("time", 0., end).of::<crate::units::Second>(),
            y: Axis::new("concentration", 0., Self::a0() * 1.05).of::<crate::units::Micromolar>(),
            series: vec![
                Series::law("substrate law", 0., end, 100, |t| {
                    let [a, _, _] = self.law(t);
                    a
                }),
                Series::measured(rx, Trace::Line, substrate, rx_ink),
                Series::measured(ion, Trace::Line, data(0), ion_ink),
                Series::measured(product, Trace::Line, data(1), product_ink),
            ],
        }
    }

    fn grab(&self, [x, y]: [f32; 2]) -> Option<(usize, f64)> {
        ((1.09..=1.51).contains(&x) && (0.23..=0.87).contains(&y))
            .then(|| (1, NU.param.at(((0.87 - y) / 0.64) as f64)))
    }

    fn poke(&mut self) {
        self.ionization.poke();
        self.capture.refill(&[0, 0]);
    }

    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![
            ("first-order", &self.ionization),
            ("mass-action", &self.capture),
        ]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.35, 0.62]), Some([0.55, 0.72])]
    }
    crate::inside!(ionization, capture);
}

pub const LENS: Lens = Lens {
    scale: Some(-8),
    formula: Some("sn1-rate"),
    params: PARAMS,
    switches: &[
        Switch::part("leaving group departure", "first-order", &[SUBSTRATE]).after(5.),
        Switch::part("cation capture", "mass-action", &[PRODUCT]).after(5.),
    ],
    poke: Some("Fresh substrate"),
    ..super::spine::lens_of("sn1", "5E", |seed| Box::new(Sn1::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_changes_product_but_not_substrate_loss() {
        let run = |nu: f64| {
            let mut m = Sn1::new(83);
            m.set(&[0.32, nu]);
            for _ in 0..120 {
                m.step(crate::dt!(1. / 60.));
            }
            m.conc()
        };
        let [a, ion, p] = run(0.7);
        let [b, _, q] = run(4.2);
        let start = 3.8;
        let expected_a = start * (-0.64f64).exp();
        let expected_ion = 0.32 / (0.595 - 0.32) * (expected_a - start * (-1.19f64).exp());
        assert!((a - expected_a).abs() < 0.10);
        assert!((ion - expected_ion).abs() < 0.07);
        assert!((a - b).abs() < 0.10 && q > p + 0.5);
        assert!((a + ion + p - start).abs() < 1e-9);
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn each_kind_is_keyed_in_the_colour_it_is_drawn_and_plotted_in() {
        let mut m = Sn1::new(3);
        for _ in 0..30 {
            m.step(crate::dt!(0.1));
        }
        let names = ["R–X", "R⁺", "R–Nu", "Nu⁻"];
        assert_eq!(
            crate::chem::bench::broken_keys(&m, &names),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_beaker_writes_the_counted_cations_and_product() {
        let mut m = Sn1::new(3);
        for _ in 0..30 {
            m.step(crate::dt!(0.1));
        }
        let [rx, ion, product] = m.conc();
        let mut stage = Stage::default();
        m.draw(&mut stage);
        let has = |s: String| stage.tags.iter().any(|t| t.text == s);
        assert!(has(format!("R–X {rx} µM", rx = crate::short(rx))));
        assert!(has(format!("R⁺ {ion} µM", ion = crate::short(ion))));
        assert!(has(format!(
            "R–Nu {product} µM",
            product = crate::short(product)
        )));
    }

    #[test]
    fn the_beaker_in_three_dimensions_holds_the_counted_molecules() {
        use crate::chem::bench::glyphs;
        use crate::chem::solution3d::{Kind, NX, NY, NZ, held};
        let mut m = Sn1::new(3);
        for _ in 0..30 {
            m.step(crate::dt!(0.1));
        }
        let Some(s) = m.solid() else {
            panic!("no solid")
        };
        let [rx, ion, product] = m.conc();
        let n = |c: f64| glyphs((c * PER).round() as u64, SN1_PER);
        let want = [n(rx), n(ion), n(product), n(m.nu.value())];
        assert!(want.iter().all(|k| *k > 0));
        let mut found = [0; 4];
        for k in 0..NX * NY * NZ {
            if let Some((j, _)) = held(&s, k) {
                found[j] += 1;
            }
        }
        assert_eq!(found, want);
        // The cation, and only it, carries the empty orbital's two lobes (15 atoms).
        let d = |i: usize| s.data.get(i).copied().unwrap_or(0.);
        assert_eq!([d(1), d(2), d(3), d(4)], [14., 15., 14., 2.]);
        assert_eq!(Kind::TertButylCation.atoms().len(), 15);
    }
}
