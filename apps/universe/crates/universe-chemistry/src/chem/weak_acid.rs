//! Ideal dilute monoprotic acid. Water and electroneutrality give hydronium at
//! each protonation state (h − Kw/h = [A⁻] − [Na⁺], a quadratic in h, by the quadratic's own
//! law); the acid reaction itself is stepped in time, its constant ten to the −pKa (the
//! power's own law) and its pH −log₁₀ h (the logarithm's).

use crate::kit;
use crate::math::algebra::real_roots_of;
use crate::math::calculus::log_base;
use crate::math::number::real_power;
use crate::math::{Method, Stepper};
use crate::units::*;
use crate::{
    Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch, Tape,
    Trace, ink,
};

// Concentrations in mol/L at 25 °C; activities approximated by c / (1 mol/L).
use super::water_ionization::KW;
const DISSOCIATION: f64 = 2.;
/// The time, s, the slowest acid of the sliders' range takes to settle.
const SETTLED_BY: f64 = 1.5;
const TOTAL: Slider<Millimolar> = Slider::new(0, Range::new("total acid", 4., 48., 24.).log());
const PKA: Slider<Pure> = Slider::new(1, Range::new("pKa", 3.4, 5.1, 4.45));
const PARAMS: &[Param] = &[TOTAL.param, PKA.param];
const ONE: Q<Pure> = Q::new(1.);
const PURE: Q<Pure> = Q::new(1.);
const MOLAR: Q<MolePerLitre> = Q::new(1.);
/// The acid's units drawn in the beaker in three dimensions.
const DRAWN: usize = 180;

pub struct WeakAcid {
    extent: Stepper,
    total: Q<MolePerLitre>,
    sodium: Q<MolePerLitre>,
    pka: Q<Pure>,
    recombination: bool,
    history: Tape,
}

impl WeakAcid {
    pub(super) fn new() -> Self {
        let mut extent = Stepper::new(vec![0., 0.], crate::step!(0.001), Method::Euler);
        extent.what = ("ionized acid", crate::units::Measure::word("fraction"));
        let mut acid = Self {
            extent,
            total: MOLAR * 0.,
            sodium: MOLAR * 0.,
            pka: PURE * 0.,
            recombination: true,
            history: Tape::new(600),
        };
        acid.mix(
            TOTAL.start().to::<MolePerLitre>().value(),
            0.,
            PKA.start().value(),
        );
        acid
    }

    pub(super) fn mix(&mut self, total: f64, sodium: f64, pka: f64) {
        (self.total, self.sodium, self.pka) = (MOLAR * total, MOLAR * sodium, PURE * pka);
        // Bound the slope of the reverse flux, even for an entirely ionized acid.
        self.extent.h = crate::Step::new(0.6 / (DISSOCIATION * (1. + 2. * total / self.ka())))
            .unwrap_or(self.extent.h);
    }

    /// Ka = 10^(−pKa), by the power's own law.
    fn ka(&self) -> f64 {
        real_power(10., -self.pka.value())
    }

    /// h from h − Kw/h = [A⁻] − [Na⁺]: the positive root of h² − net·h − Kw, by the
    /// quadratic's own law. In base the root that does not cancel is the negative one, and
    /// the positive is −Kw over it (the roots' product).
    fn hydrogen(net: f64) -> f64 {
        match real_roots_of(1., -net, -KW) {
            Some([plus, _]) if net >= 0. => plus,
            Some([_, minus]) if minus < 0. => -KW / minus,
            _ => KW.sqrt(),
        }
    }

    pub(super) fn fraction(&self) -> f64 {
        self.extent.first()
    }

    /// The share ionized a second, net, at the share now: the forward flux less the reverse.
    fn net_rate(&self) -> f64 {
        let x = self.fraction();
        let h = Self::hydrogen(self.total.value() * x - self.sodium.value());
        let reverse = if self.recombination {
            h * x / self.ka()
        } else {
            0.
        };
        DISSOCIATION * ((1. - x) - reverse)
    }

    /// Whether the acid still ionizes (or recombines) at more than a thousandth of its
    /// forward rate constant, before it has had the time the slowest acid of the range takes
    /// (`SETTLED_BY`): until then its pH and [A⁻] are not yet the equilibrium's. With an
    /// ingredient taken away it may never settle, and is judged from then on.
    pub(super) fn settling(&self) -> bool {
        self.extent.t <= 0.
            || (self.extent.t < SETTLED_BY && self.net_rate().abs() > 1e-3 * DISSOCIATION)
    }

    /// [H⁺], mol/L, at the share ionized now.
    fn h(&self) -> f64 {
        Self::hydrogen(self.total.value() * self.fraction() - self.sodium.value())
    }

    /// pH = −log₁₀[H⁺], by the logarithm's own law.
    pub(super) fn ph(&self) -> f64 {
        -log_base(10., self.h())
    }

    /// How many of each molecule the beaker in three dimensions holds, for `DRAWN` units of
    /// acid: whole acid, its ions (the share the model has ionized), hydronium (its [H⁺] over
    /// the acid's total) and sodium (any base added, over the total).
    pub(super) fn drawn(&self) -> [usize; 4] {
        let n = DRAWN as f64;
        let of = |c: f64| {
            ((c / self.total.value().max(1e-12)) * n)
                .round()
                .clamp(0., n) as usize
        };
        let ionized = (self.fraction() * n).round().clamp(0., n) as usize;
        [
            DRAWN - ionized,
            ionized,
            of(self.h()),
            of(self.sodium.value()),
        ]
    }

    /// Equilibrium by direct solution in log concentration, not by time stepping.
    pub(super) fn equilibrium_ph(total: f64, sodium: f64, pka: f64) -> f64 {
        let ka = 10f64.powf(-pka);
        let (mut low, mut high) = (0., 14.);
        for _ in 0..48 {
            let ph = (low + high) / 2.;
            let h = 10f64.powf(-ph);
            let anion = total * ka / (ka + h);
            if h + sodium > anion + KW / h {
                low = ph;
            } else {
                high = ph;
            }
        }
        (low + high) / 2.
    }
}

impl Model for WeakAcid {
    fn set(&mut self, values: &[f64]) {
        let c = TOTAL.read(values).to::<MolePerLitre>().value();
        let pka = PKA.read(values).value();
        if (c, pka) != (self.total.value(), self.pka.value()) {
            self.mix(c, 0., pka);
            self.poke();
        }
    }

    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && self.recombination != on {
            self.recombination = on;
            self.poke();
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        let (total, sodium, ka, recombination) = (
            self.total.value(),
            self.sodium.value(),
            self.ka(),
            self.recombination,
        );
        self.extent.advance(dt.at_most(0.1), &|_, y, d| {
            if let ([x, _], [rate, gross]) = (y, d) {
                let h = Self::hydrogen(total * x - sodium);
                let reverse = if recombination { h * x / ka } else { 0. };
                *gross = DISSOCIATION * (1. - x);
                *rate = *gross - DISSOCIATION * reverse;
            }
        });
        self.history
            .push_timed([self.extent.t, 100. * self.fraction()]);
    }

    fn observables(&self) -> Vec<Observable> {
        let x = self.fraction();
        let ph = Self::equilibrium_ph(self.total.value(), self.sodium.value(), self.pka.value());
        // Where the acid settles, worked apart: [A⁻] = C Ka / (Ka + h) at the pH found apart.
        let (ka, h) = (10f64.powf(-self.pka.value()), 10f64.powf(-ph));
        vec![
            Row::new("pH", ONE * self.ph())
                .against(ONE * ph)
                .row()
                .waiting_if(self.settling()),
            Row::new(
                "Dissociations, per acid unit",
                ONE * self.extent.y.get(1).copied().unwrap_or(0.),
            )
            .row(),
            Row::new(
                "[HA]",
                (MOLAR * (self.total.value() * (1. - x))).to::<Millimolar>(),
            )
            .row(),
            // Scored once the acid has settled (not stepped since it started, nothing yet).
            Row::new(
                "[A⁻]",
                (MOLAR * (self.total.value() * x)).to::<Millimolar>(),
            )
            .against((MOLAR * (self.total.value() * ka / (ka + h))).to())
            .row()
            .waiting_if(self.settling()),
        ]
    }

    /// A beaker of the acid on the bench, its acid as HA (with its H) and A⁻ in the
    /// model's shares, a pH meter in it reading the model's pH.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Glyph, Shape, bench, ph_meter};
        let x = self.fraction();
        bench(stage, 0.04, 1.2, 0.9);
        let mut f = Flask::new(Shape::Beaker, [0.45, 0.9], 0.62, 0.56);
        f.level = 0.8;
        f.tint = ink::COOL;
        f.strength = 0.12;
        f.draw_liquid(stage);
        for i in 0..120 {
            let at = f.place(crate::kit::spread(i), 0.016);
            let g = if (i as f64 + 0.5) / 120. < x {
                Glyph::Ball(ink::GREEN)
            } else {
                Glyph::WithH(ink::COOL)
            };
            g.draw(stage, at, 0.01, i as f32 * 2.4);
        }
        f.draw_glass(stage);
        ph_meter(stage, [0.92, 0.3], [0.6, 0.78], self.ph());
        kit::legend(
            stage,
            [1.0, 0.5],
            &[
                (format!("HA {} %", crate::short(100. * (1. - x))), ink::COOL),
                (format!("A⁻ {} %", crate::short(100. * x)), ink::GREEN),
            ],
        );
    }

    /// The beaker in three dimensions: its acid as acetic acid molecules, the share ionized as
    /// acetate ions, with the hydronium and any sodium ions as `drawn` counts them.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use super::solution3d::{self, ACID_KINDS};
        let n = self.drawn();
        let mols: Vec<_> = n.into_iter().zip(ACID_KINDS.map(|k| k.0)).collect();
        let mut s = solution3d::solid(&mols, solution3d::view());
        let x = self.fraction();
        let mut lines = vec![
            (format!("pH {}", crate::short(self.ph())), ink::GREEN),
            (format!("HA {} %", crate::short(100. * (1. - x))), ink::COOL),
            (format!("A⁻ {} %", crate::short(100. * x)), ink::GREEN),
            (
                format!("H₃O⁺ {} mmol/L", crate::short(1e3 * self.h())),
                ink::HOT,
            ),
        ];
        if self.sodium.value() > 0. {
            lines.push((
                format!("Na⁺ {} mmol/L", crate::short(1e3 * self.sodium.value())),
                ink::VIOLET,
            ));
        }
        lines.push((format!("{DRAWN} units of acid drawn"), ink::MUTED));
        solution3d::dress(&mut s, &n, &ACID_KINDS.map(|k| k.1), lines, &[1]);
        Some(s)
    }

    fn plot(&self) -> Plot {
        let points = self.history.to_vec();
        let left = points.first().map_or(0., |p| p[0]);
        let h = 10f64.powf(-Self::equilibrium_ph(
            self.total.value(),
            self.sodium.value(),
            self.pka.value(),
        ));
        let target = 100. * self.ka() / (self.ka() + h);
        let top = points.iter().map(|p| p[1]).fold(target, f64::max);
        Plot {
            x: Axis::new("model time", left, self.extent.t.max(left + 1.))
                .of::<crate::units::Second>(),
            y: Axis::new("acid ionized", 0., (1.2 * top).min(100.)).of::<crate::units::Percent>(),
            series: vec![
                Series::measured("ionized", Trace::Line, points, ink::GREEN),
                Series::theory("equilibrium", Trace::Level, vec![[0., target]]),
            ],
        }
    }

    fn grab(&self, [x, y]: [f32; 2]) -> Option<(usize, f64)> {
        ((0.29..=1.31).contains(&x) && (0.18..=0.84).contains(&y))
            .then(|| (0, TOTAL.param.at(((0.82 - y) / 0.56) as f64)))
    }

    fn poke(&mut self) {
        self.extent.restart(vec![0., 0.]);
        self.history.clear();
        self.history.push([0., 0.]);
    }

    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.extent)]
    }

    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.45, 0.65])]
    }
}

pub const LENS: Lens = Lens {
    scale: Some(-2),
    formula: Some("acid-ionization"),
    params: PARAMS,
    switches: &[Switch::term("recombination", &["pH"]).after(2.)],
    poke: Some("Start with HA"),
    ..super::spine::lens_of("weak-acid", "5A", |_| Box::new(WeakAcid::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ph_waits_until_the_acid_has_settled() {
        // Before it has dissociated the acid reads pH 7.00 against about 3: not yet measured.
        let mut m = WeakAcid::new();
        let ph = |m: &WeakAcid| m.observables().into_iter().find(|o| o.name() == "pH");
        assert!(ph(&m).is_some_and(|o| o.is_waiting()));
        m.step(crate::dt!(1. / 60.));
        assert!(ph(&m).is_some_and(|o| o.is_waiting() || o.off().is_some_and(|f| f <= 0.05)));
        for _ in 0..600 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!(ph(&m).is_some_and(|o| !o.is_waiting() && o.off().is_some_and(|f| f <= 0.05)));
    }

    #[test]
    fn dilute_acid_without_added_base_matches_the_quadratic() {
        let mut acid = WeakAcid::new();
        for (mm, pka) in [(4., 3.4), (24., 4.45), (48., 5.1)] {
            acid.set(&[mm, pka]);
            for _ in 0..40 {
                acid.step(crate::dt!(0.05));
            }
            // Water is negligible here: h = [A-] and h² + Ka h - Ka C = 0.
            let ka = 10f64.powf(-pka);
            let expected = ((ka * ka + 4e-3 * ka * mm).sqrt() - ka) / 2.;
            assert!((10f64.powf(-acid.ph()) / expected - 1.).abs() < 1e-4);
        }
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_meter_reads_the_models_ph_and_the_shares_are_its_own() {
        let mut m = WeakAcid::new();
        for _ in 0..20 {
            m.step(crate::dt!(0.05));
        }
        let mut stage = Stage::default();
        m.draw(&mut stage);
        let has = |t: String| stage.tags.iter().any(|x| x.text == t);
        assert!(has(format!("pH {}", crate::short(m.ph()))));
        assert!(has(format!("A⁻ {} %", crate::short(100. * m.fraction()))));
    }

    #[test]
    fn the_beaker_in_three_dimensions_holds_the_models_shares() {
        use crate::chem::solution3d::{NX, NY, NZ, held};
        let mut m = WeakAcid::new();
        for _ in 0..40 {
            m.step(crate::dt!(0.05));
        }
        let Some(s) = m.solid() else {
            panic!("no solid")
        };
        let mut found = [0; 4];
        for k in 0..NX * NY * NZ {
            if let Some((j, _)) = held(&s, k) {
                found[j] += 1;
            }
        }
        let n = m.drawn();
        assert_eq!(found, n);
        // A weak acid: a few of its units ionized, each giving one hydronium (no base added).
        let x = m.fraction();
        assert!(x > 0.01 && x < 0.1);
        assert_eq!(n[0] + n[1], DRAWN);
        assert_eq!(n[1], (x * DRAWN as f64).round() as usize);
        assert!(n[2].abs_diff(n[1]) <= 1 && n[3] == 0);
        // Acetic acid, acetate, hydronium, sodium: eight, seven, four and one atoms, an ion with
        // its charge besides.
        let d = |i: usize| s.data.get(i).copied().unwrap_or(0.);
        assert_eq!([d(1), d(2), d(3), d(4)], [8., 8., 5., 2.]);
    }
}
