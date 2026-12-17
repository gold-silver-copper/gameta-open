//! Bimolecular substitution with depletion of both reactants. Hard-sphere
//! encounters calibrate the collision supply in this idealized rate model;
//! the successful fraction is an input, not an aqueous solvent prediction.

use super::bench::Glyph;
use super::solution3d::Kind;
use crate::kit;
use crate::math::functions::exp;
use crate::math::number::square_root_of;
use crate::math::{MassAction, Reaction};
use crate::phys::meetings::Meetings;
use crate::units::*;
use crate::{
    Axis, Lens, Model, Observable, Param, Plot, Range, Rgb, Row, Series, Slider, Stage, Switch,
    Trace, ink,
};

const RX: Slider<Micromolar> = Slider::new(0, Range::new("[R–X] at start", 0.8, 4.5, 2.4));
const OH: Slider<Micromolar> = Slider::new(1, Range::new("[OH⁻] at start", 0.8, 6., 3.5));
const ACCESS: Slider<Pure> =
    Slider::new(2, Range::new("reactive encounter fraction", 0.15, 1., 0.7));
const PARAMS: &[Param] = &[RX.param, OH.param, ACCESS.param];
const MICROMOLAR: Q<Micromolar> = Q::new(1.);
const PER_MICROMOLAR_SECOND: Q<PerMicromolarSecond> = Q::new(1.);
const PER: f64 = 900.;
/// Molecules a glyph in the flask.
const SN2_PER: u64 = 30;
const K_REF: f64 = 0.31;
const PRODUCT: &str = "[R–OH]";
/// Each kind in the flask: its name, the ink it is keyed, plotted and drawn in, its glyph and
/// its molecule.
const KINDS: [(&str, Rgb, Glyph, Kind); 4] = [
    (
        "R–X",
        ink::COOL,
        Glyph::Tetra(ink::COOL),
        Kind::MethylChloride,
    ),
    ("OH⁻", ink::HOT, Glyph::Hydroxide, Kind::Hydroxide),
    (
        "R–OH",
        ink::GREEN,
        Glyph::TetraOh(ink::GREEN),
        Kind::Methanol,
    ),
    ("X⁻", ink::COOL, Glyph::Ball(ink::COOL), Kind::Chloride),
];

struct Sn2 {
    meetings: Meetings,
    mixture: MassAction,
    feeds: (Q<Micromolar>, Q<Micromolar>),
    access: Q<Pure>,
    collisions: bool,
}

impl Sn2 {
    fn new(seed: u64) -> Self {
        let mut meetings = Meetings::new(seed ^ 7);
        meetings.advance(crate::dt!(60.));
        let mut m = Self {
            meetings,
            mixture: MassAction::new(
                seed,
                &KINDS.map(|k| (k.0, k.1)),
                &[0; 4],
                vec![Reaction::new(&[0, 1], &[2, 3], 0.)],
            ),
            feeds: (RX.start(), OH.start()),
            access: ACCESS.start(),
            collisions: true,
        };
        m.poke();
        m
    }

    fn k(&self) -> f64 {
        if self.collisions {
            K_REF * self.access.value() * self.meetings.rate(1) / self.meetings.law(0, 1).max(1e-12)
        } else {
            0.
        }
    }

    /// The k the law gives: the reference times the reactive share (the meetings counted
    /// over collision theory's for spheres in a box, by the law, one).
    fn k_law(&self) -> f64 {
        K_REF * self.access.value()
    }

    fn conc(&self, kind: usize) -> f64 {
        self.mixture.count(kind) as f64 / PER
    }

    /// The glyphs (one per 30 molecules) of each kind.
    fn glyphs(&self) -> [usize; 4] {
        std::array::from_fn(|k| super::bench::glyphs(self.mixture.count(k), SN2_PER))
    }

    fn legend(&self) -> Vec<(String, Rgb)> {
        (KINDS.iter().enumerate())
            .map(|(i, (name, k, ..))| (format!("{name} {} µM", crate::short(self.conc(i))), *k))
            .chain([
                (format!("k {} 1/(µM s)", crate::short(self.k())), ink::INK),
                (format!("one drawn: {SN2_PER} molecules"), ink::MUTED),
            ])
            .collect()
    }

    fn progress_law(&self, t: f64) -> f64 {
        let (a, b) = (
            Self::count(self.feeds.0) as f64 / PER,
            Self::count(self.feeds.1) as f64 / PER,
        );
        let t = self.k_law() * t;
        let d = b - a;
        let left = if d.abs() < 1e-9 {
            a / (1. + a * t)
        } else {
            d / ((b / a) * exp(d * t) - 1.)
        };
        a - left
    }

    fn count(micromolar: Q<Micromolar>) -> u64 {
        (micromolar.value() * PER).round() as u64
    }
}

impl Model for Sn2 {
    fn set(&mut self, values: &[f64]) {
        let (feeds, access) = ((RX.read(values), OH.read(values)), ACCESS.read(values));
        if (feeds, access) != (self.feeds, self.access) {
            (self.feeds, self.access) = (feeds, access);
            self.poke();
        }
    }

    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && self.collisions != on {
            self.collisions = on;
            self.poke();
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if self.collisions {
            self.meetings.advance(dt * 3.);
        }
        let k = self.k();
        self.mixture.e.set_rate(0, k / PER);
        self.mixture.advance(dt);
    }

    fn observables(&self) -> Vec<Observable> {
        let k = self.k();
        // k is the meetings of R–X with OH⁻ counted in the gas so far, scaled: it spreads as
        // the count does, by its square root.
        let met = self.meetings.m().pairs[1];
        let k_row =
            Row::new("k", PER_MICROMOLAR_SECOND * k).against(PER_MICROMOLAR_SECOND * self.k_law());
        let made = Row::new(PRODUCT, MICROMOLAR * self.conc(2))
            .against(MICROMOLAR * self.progress_law(self.mixture.e.time))
            .row();
        vec![
            // No molecule made yet while the reaction can run: no progress measured.
            made.waiting_if(self.mixture.count(2) == 0 && self.k() > 0.),
            Row::new("[R–X]", MICROMOLAR * self.conc(0)).row(),
            Row::new("[OH⁻]", MICROMOLAR * self.conc(1)).row(),
            if self.collisions && met >= 1. {
                k_row.spread(PER_MICROMOLAR_SECOND * (k / square_root_of(met)))
            } else {
                k_row
            }
            .row(),
        ]
    }

    /// A flask of the two reactants and what they make, each drawn as the molecule it is
    /// (R–X a carbon with three hydrogens and its halide, OH⁻, R–OH, X⁻), as many as the
    /// model counts (one drawn per 30).
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Shape, bench, stand};
        bench(stage, 0.04, 1.0, 0.9);
        let mut f = Flask::new(Shape::Conical, [0.47, 0.9], 0.66, 0.52);
        f.level = 0.8;
        f.tint = ink::COOL;
        f.strength = 0.12;
        stand(stage, 0.1, 0.9, 0.14, [0.47 - f.neck() - 0.02, 0.33]);
        f.draw_liquid(stage);
        let mols = self.glyphs().into_iter().zip(KINDS.map(|k| k.2));
        f.draw_molecules(stage, &mols.collect::<Vec<_>>(), 0.011);
        f.draw_glass(stage);
        kit::legend(stage, [1.02, 0.14], &self.legend());
    }
    /// The same flask in three dimensions: each molecule counted (one per 30) as the molecule
    /// it is, chloromethane, hydroxide, methanol and chloride, turned its own way.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use super::solution3d;
        let counts = self.glyphs();
        let mols = counts.into_iter().zip(KINDS.map(|k| k.3));
        let mut s = solution3d::solid(&mols.collect::<Vec<_>>(), solution3d::view());
        let names = KINDS.map(|k| k.0);
        solution3d::dress(&mut s, &counts, &names, self.legend(), &[0, 2]);
        Some(s)
    }
    fn plot(&self) -> Plot {
        let [(rx, rx_ink, ..), (oh, oh_ink, ..), (roh, roh_ink, ..), _] = KINDS;
        let end = self.mixture.e.time.max(10.);
        let top = self.feeds.0.max(self.feeds.1).value() * 1.1;
        let data = |i| {
            self.mixture
                .e
                .trace(i)
                .into_iter()
                .map(|[t, n]| [t, n / PER])
                .collect()
        };
        Plot {
            x: Axis::new("time", 0., end).of::<crate::units::Second>(),
            y: Axis::new("concentration", 0., top).of::<crate::units::Micromolar>(),
            series: vec![
                Series::law("product law", 0., end, 90, |t| self.progress_law(t)),
                Series::measured(rx, Trace::Line, data(0), rx_ink),
                Series::measured(oh, Trace::Line, data(1), oh_ink),
                Series::measured(roh, Trace::Line, data(2), roh_ink),
            ],
        }
    }

    fn poke(&mut self) {
        self.mixture
            .refill(&[Self::count(self.feeds.0), Self::count(self.feeds.1), 0, 0]);
    }

    fn grab(&self, [x, y]: [f32; 2]) -> Option<(usize, f64)> {
        if !(0.23..=0.89).contains(&y) {
            return None;
        }
        let p = ((0.89 - y) / 0.66) as f64;
        if (0.08..=0.43).contains(&x) {
            Some((0, RX.param.at(p)))
        } else if (0.445..=0.795).contains(&x) {
            Some((1, OH.param.at(p)))
        } else {
            None
        }
    }

    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("meetings", &self.meetings), ("mass-action", &self.mixture)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.4, 0.62]), Some([0.55, 0.75])]
    }
    crate::inside!(meetings, mixture);
}

pub const LENS: Lens = Lens {
    scale: Some(-8),
    formula: Some("sn2-rate"),
    params: PARAMS,
    switches: &[Switch::part("encounters between partners", "meetings", &[PRODUCT]).after(11.)],
    inside: &[crate::Inside::new("meetings", 0, &[PRODUCT]).after(11.)],
    poke: Some("Reload both reactants"),
    ..super::spine::lens_of("sn2", "5E", |seed| Box::new(Sn2::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_feeds_follow_the_reciprocal_law_and_either_feed_can_limit() {
        let mut m = Sn2::new(31);
        m.set(&[2., 2., 0.8]);
        for _ in 0..120 {
            m.step(crate::dt!(1. / 60.));
        }
        let expect = 0.5 + 0.31 * 0.8 * 2.;
        assert!((m.conc(0).recip() - expect).abs() < 0.12);
        for (a, b) in [(1., 3.), (3., 1.)] {
            m.set(&[a, b, 0.8]);
            for _ in 0..250 {
                m.step(crate::dt!(0.1));
            }
            assert!((m.conc(2) - 1.).abs() < 0.03);
            assert_eq!(m.mixture.count(2), m.mixture.count(3));
        }
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn each_kind_is_keyed_in_the_colour_it_is_drawn_and_plotted_in() {
        let mut m = Sn2::new(3);
        for _ in 0..30 {
            m.step(crate::dt!(0.1));
        }
        let names = ["R–X", "OH⁻", "R–OH", "X⁻"];
        assert_eq!(
            crate::chem::bench::broken_keys(&m, &names),
            Vec::<String>::new()
        );
    }
    use crate::chem::bench::glyphs;

    #[test]
    fn the_flask_holds_the_counted_molecules_and_writes_their_concentrations() {
        let mut m = Sn2::new(3);
        for _ in 0..30 {
            m.step(crate::dt!(0.1));
        }
        let mut stage = Stage::default();
        m.draw(&mut stage);
        let has = |s: String| stage.tags.iter().any(|t| t.text == s);
        assert!(has(format!("R–OH {} µM", crate::short(m.conc(2)))));
        assert!(has(format!("OH⁻ {} µM", crate::short(m.conc(1)))));
        assert_eq!(
            glyphs(m.mixture.count(2), SN2_PER),
            (m.mixture.count(2) as f64 / 30.).round() as usize
        );
    }

    #[test]
    fn the_beaker_in_three_dimensions_holds_the_counted_molecules() {
        let mut m = Sn2::new(3);
        for _ in 0..30 {
            m.step(crate::dt!(0.1));
        }
        let Some(s) = m.solid() else {
            panic!("no solid")
        };
        use crate::chem::solution3d::{NX, NY, NZ, held};
        let mut found = [0; 4];
        for k in 0..NX * NY * NZ {
            if let Some((j, _)) = held(&s, k) {
                found[j] += 1;
            }
        }
        let n = |k: usize| glyphs(m.mixture.count(k), SN2_PER);
        assert!(n(0) > 0 && n(2) > 0);
        assert_eq!(found, [n(0), n(1), n(2), n(3)]);
        // Chloromethane, hydroxide, methanol, chloride: five, two, six and one atoms, an ion with
        // its charge besides.
        let d = |i: usize| s.data.get(i).copied().unwrap_or(0.);
        assert_eq!([d(1), d(2), d(3), d(4)], [5., 3., 6., 2.]);
        assert!(
            s.flat
                .tags
                .iter()
                .any(|t| t.text == format!("R–OH {} µM", crate::short(m.conc(2))))
        );
    }
}
