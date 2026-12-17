use super::first_order::PER_MICROMOLAR;
use crate::kit;
use crate::math::MassAction;
use crate::math::Reaction;
use crate::math::number::square_root_of;
use crate::phys::law;
use crate::phys::meetings::Meetings;
use crate::phys::thermal::boltzmann;
use crate::units::*;
use crate::{
    Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Tape, Trace,
    ink,
};

/// 2A → P: pairs must meet. How often they meet is counted in the gas beneath; the share of
/// meetings energetic enough is the Arrhenius factor.
#[derive(Clone)]
pub struct SecondOrder {
    pub meet: Meetings,
    pub m: MassAction,
    pub kelvin: Q<Kelvin>,
    pub ea: Q<KilojoulePerMole>,
    pub a0: Q<Micromolar>,
    /// The rate constant now, from the gas.
    pub k: Q<PerMicromolarSecond>,
    pub inverse: Tape,
    /// The pairs bonded so far, as they stood at each of the last few frames.
    pub fired: super::bench::Recent,
}

const TEMPERATURE: Slider<Kelvin> =
    Slider::new(0, Range::new("temperature", 250., 400., 300.).sym("T"));
const BARRIER: Slider<KilojoulePerMole> = Slider::new(
    1,
    Range::new("activation energy", 25., 35., 29.5).sym("E_a"),
);
const START: Slider<Micromolar> = Slider::new(2, Range::new("[A] at the start", 0.5, 2.5, 2.));
pub const SECOND_PARAMS: &[Param] = &[TEMPERATURE.param, BARRIER.param, START.param];
const ONE: Q<Pure> = Q::new(1.);
const MICROMOLAR: Q<Micromolar> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
const PER_MICROMOLAR_SECOND: Q<PerMicromolarSecond> = Q::new(1.);
/// Molecules a glyph in the flask.
pub const SECOND_PER: u64 = 5;

/// The vessel: a femtolitre, in nm³.
pub const VESSEL: f64 = 1e9;

impl SecondOrder {
    pub fn new(seed: u64) -> Self {
        let mut meet = Meetings::new(seed ^ 9);
        meet.advance(crate::dt!(30.));
        let mut s = Self {
            meet,
            m: MassAction::new(
                seed,
                &[("A", ink::GREEN), ("P", ink::GOLD)],
                &[1200, 0],
                vec![Reaction::new(&[0, 0], &[1], 0.)],
            ),
            kelvin: TEMPERATURE.start(),
            ea: BARRIER.start(),
            a0: START.start(),
            k: Q::new(0.),
            inverse: Tape::new(600),
            fired: super::bench::Recent::default(),
        };
        s.measure();
        s.fill();
        s
    }
    /// The Arrhenius factor: the share of meetings over the barrier, by the Boltzmann factor's
    /// own law of Ea over RT (both per mole).
    pub fn share(&self) -> f64 {
        boltzmann(self.ea.value(), crate::phys::R * self.kelvin.value())
    }
    /// k from a pair's meeting coefficient (nm³/ps) and the share of meetings over the
    /// barrier: a pair reacts at coefficient × share / vessel, and for 2A → P,
    /// d[A]/dt = −2k[A]² makes k half that, times molecules a micromolar.
    pub fn k_of(coefficient: f64, share: f64) -> f64 {
        coefficient * 1e12 / VESSEL * share * PER_MICROMOLAR / 2.
    }
    /// The rate constant from the meetings counted in the gas so far.
    pub fn measure(&mut self) {
        self.k = PER_MICROMOLAR_SECOND * Self::k_of(self.meet.coefficient(), self.share());
        self.m.e.set_rate(0, 2. * self.k.value() / PER_MICROMOLAR);
    }
    /// Collision theory's k, from σ ⟨v_rel⟩, for the gas in its box (physics' law), the share over the
    /// barrier worked apart, e^(−Ea/RT) by the pinned Arrhenius equation.
    pub fn k_law(&self) -> f64 {
        let share = law::arrhenius(ONE, self.ea, self.kelvin).value();
        Self::k_of(self.meet.coefficient_law(), share)
    }
    pub fn fill(&mut self) {
        let n = (self.a0.value() * PER_MICROMOLAR).round() as u64;
        self.m.refill(&[n, 0]);
        self.inverse.clear();
        // A fresh flask: its steps counted from nothing.
        self.fired = super::bench::Recent::default();
        self.fired.keep(&[0]);
    }
    pub fn conc(&self) -> f64 {
        self.m.count(0) as f64 / PER_MICROMOLAR
    }
    /// The law: 1/[A] = 1/[A]0 + 2kt.
    pub fn law(&self, t: f64) -> f64 {
        1. / (1. / self.a0.value() + 2. * self.k.value() * t)
    }
    pub fn end(&self) -> f64 {
        (8. / (2. * self.k.value().max(1e-9) * self.a0.value())).min(1e5)
    }
}

impl Model for SecondOrder {
    fn set(&mut self, values: &[f64]) {
        let (t, ea, a0) = (
            TEMPERATURE.read(values),
            BARRIER.read(values),
            START.read(values),
        );
        if (t, ea, a0) == (self.kelvin, self.ea, self.a0) {
            return;
        }
        if t != self.kelvin {
            self.kelvin = t;
            self.meet.set(&[t.value(), 28.]);
            self.meet.advance(crate::dt!(30.));
        }
        self.ea = ea;
        self.a0 = a0;
        self.measure();
        self.fill();
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.meet.advance(dt * 6.);
        self.measure();
        self.m.advance(dt * self.end() / 6.);
        self.fired
            .keep(&[self.m.e.fired.first().copied().unwrap_or(0)]);
        if self.m.count(0) > 0 {
            self.inverse.push_timed([self.m.e.time, 1. / self.conc()]);
        }
        if self.m.e.time > self.end() {
            self.fill();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let t = self.m.e.time;
        // k is the meetings of A with A counted in the gas so far, scaled: it spreads as the
        // count does, by its square root.
        let met = self.meet.m().pairs[0];
        let k = Row::new("k, from meetings in the gas", self.k)
            .against(PER_MICROMOLAR_SECOND * self.k_law());
        vec![
            Row::new("[A]", MICROMOLAR * self.conc())
                .against(MICROMOLAR * self.law(t))
                .row(),
            if met >= 1. {
                k.spread(self.k / square_root_of(met))
            } else {
                k
            }
            .row(),
            Row::new("share over the barrier", ONE * self.share()).row(),
            Row::new("time", SECOND * t).row(),
        ]
    }
    /// A round flask in its heating mantle at the model's temperature, the A molecules and
    /// the P each pair made (two A bonded); beside it the share of meetings energetic
    /// enough, on a scale of powers of ten, with the barrier marked.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Glyph, Shape, bench, glyphs, panel, stand, thermometer};
        use crate::kit::{glow_path, pen, shade};
        bench(stage, 0.04, 0.9, 0.9);
        let kelvin = self.kelvin.value();
        let warm = ((kelvin - 250.) / 150.) as f32;
        // The mantle, glowing as warm as the model's temperature.
        let mantle = ink::mix(ink::WALL, ink::heat(0.5 + 0.5 * warm), 0.35 * warm);
        for i in 0..14 {
            let f = i as f32 / 14.;
            let half = 0.24 * square_root_of(f64::from(1. - (1. - f) * (1. - f))) as f32 + 0.04;
            stage.rect(
                [0.42 - half, 0.9 - 0.2 * (1. - f) - 0.016],
                [0.42 + half, 0.9 - 0.2 * (1. - f)],
                0.,
                shade(mantle, 0.2 + 0.2 * f),
                0.9,
                0.4 * warm,
            );
        }
        let mut f = Flask::new(Shape::Round, [0.42, 0.86], 0.44, 0.46);
        f.level = 0.6;
        f.tint = ink::GREEN;
        f.strength = 0.15;
        stand(stage, 0.1, 0.9, 0.12, [0.42 - f.neck() - 0.02, 0.33]);
        f.draw_liquid(stage);
        let per = SECOND_PER;
        let kinds = [
            (glyphs(self.m.count(0), per), Glyph::Ball(ink::GREEN)),
            (
                glyphs(self.m.count(1), per),
                Glyph::Pair(ink::GREEN, ink::GREEN),
            ),
        ];
        f.draw_molecules(stage, &kinds, 0.0085);
        // Each pair bonded flashes gold on a P, one flash for so many.
        let flash = self.fired.per(per);
        let flashes = self.fired.flashes(per, &[(1, ink::GOLD)]);
        f.draw_flashes(
            stage,
            &kinds,
            &flashes,
            flash,
            0.0085,
            super::bench::FLASH_FRAMES,
        );
        f.draw_glass(stage);
        thermometer(stage, [0.42, 0.72], 0.6, 250., 400., kelvin);
        kit::legend(
            stage,
            [0.98, 0.1],
            &[
                (format!("A {} µM", crate::short(self.conc())), ink::GREEN),
                (
                    format!(
                        "P = A–A {} µM",
                        crate::short(self.m.count(1) as f64 / PER_MICROMOLAR)
                    ),
                    ink::GOLD,
                ),
                (format!("one drawn: {per} molecules"), ink::MUTED),
                (format!("flash: {flash} pairs bonded"), ink::GOLD),
            ],
        );
        // The share of meetings with at least an energy E: e^(−E/RT), on powers of ten.
        let (min, max) = ([0.96, 0.4], [1.56, 0.9]);
        panel(stage, min, max, "share of meetings above E");
        // Powers of ten of the share up the panel, eight of them down to its foot.
        let fr = kit::Frame::in_box(
            [min[0] + 0.05, min[1] + 0.07],
            [max[0] - 0.03, max[1] - 0.06],
            (0., 40.),
            (-8., 0.),
        );
        let rt = crate::phys::R * kelvin;
        let at = |e: f64, share: f64| fr.at([e, share.max(1e-30).log10().max(-8.)]);
        let line: Vec<[f32; 2]> = (0..=60)
            .map(|i| f64::from(i) * 40. / 60.)
            .map(|e| at(e, boltzmann(e, rt)))
            .collect();
        glow_path(stage, &line, pen::FINE, ink::GOLD, 0.9);
        let ([x0, y0], [x1, y1]) = (fr.min, fr.max);
        for d in [0., 2., 4., 6., 8.] {
            let y = fr.at([0., -d])[1];
            stage.line([x0 - 0.01, y], [x0, y], pen::HAIR, ink::MUTED, 0.8, 0.);
            stage.tag(
                [x0 - 0.012, y + 0.008],
                if d == 0. {
                    "1".to_string()
                } else {
                    format!("1e-{d}", d = crate::short(d))
                },
                ink::MUTED,
                Anchor::End,
            );
        }
        let p = at(self.ea.value(), self.share());
        stage.line([p[0], y0], [p[0], y1], pen::FINE, ink::HOT, 0.8, 0.3);
        crate::kit::ball(stage, p, 0.012, ink::HOT, 0.6);
        stage.tag(
            [max[0] - 0.015, min[1] + 0.075],
            format!(
                "Ea {} kJ/mol: {}",
                crate::short(self.ea.value()),
                crate::short(self.share())
            ),
            ink::HOT,
            Anchor::End,
        );
        stage.tag([x1, y1 + 0.04], "E, kJ/mol", ink::MUTED, Anchor::End);
    }
    fn plot(&self) -> Plot {
        let end = self.end();
        Plot {
            x: Axis::new("time", 0., end).of::<crate::units::Second>(),
            y: Axis::new("1 / [A]", 0., 1. / self.law(end) * 1.15)
                .of::<crate::units::PerMicromolar>(),
            series: vec![
                Series::measured("measured", Trace::Line, self.inverse.to_vec(), ink::GREEN),
                Series::law("the law", 0., end, 2, |t| 1. / self.law(t)),
            ],
        }
    }
    fn poke(&mut self) {
        self.fill();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![None, Some([0.42, 0.72])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("meetings", &self.meet), ("mass-action", &self.m)]
    }
    crate::inside!(meet, m);
}

pub const SECOND_ORDER: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("arrhenius"),
    params: SECOND_PARAMS,
    inside: &[crate::Inside::new(
        "meetings",
        0,
        &["k, from meetings in the gas"],
    )],
    poke: Some("Fill again"),
    ..super::spine::lens_of("second-order", "5E", |seed| {
        Box::new(SecondOrder::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pairs_meeting_make_one_over_a_rise_straight() {
        // One flask's A count wanders by about its square root around the law (some 7 % here):
        // over twelve flasks, each within four of its spreads, and the mean within 4 %.
        let n = 12;
        let mut mean = 0.;
        for seed in 0..n {
            let mut s = SecondOrder::new(2 + seed);
            for _ in 0..40 {
                s.m.advance(crate::dt!(0.1));
            }
            let t = s.m.e.time;
            let (got, law) = (s.conc(), s.law(t));
            let spread = law / (law * PER_MICROMOLAR).sqrt();
            assert!((got - law).abs() < 4. * spread, "{seed}: {got} {law}");
            mean += got / law / n as f64;
        }
        assert!((mean - 1.).abs() < 0.04, "{mean}");
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn each_flash_is_a_pair_the_model_bonded() {
        let mut s = SecondOrder::new(4);
        let mut total = 0;
        for _ in 0..300 {
            let before = s.m.e.fired.first().copied().unwrap_or(0);
            s.step(crate::dt!(1. / 60.));
            let now = s.m.e.fired.first().copied().unwrap_or(0);
            let per = s.fired.per(SECOND_PER);
            let new = s
                .fired
                .flashes(SECOND_PER, &[(1, ink::GOLD)])
                .iter()
                .filter(|f| f.age == 0)
                .count() as u64;
            if now >= before {
                assert_eq!(
                    new,
                    (now / per - before / per).min(crate::chem::bench::FLASHES)
                );
            }
            total += new;
        }
        assert!(total > 20, "{total}");
    }

    #[test]
    fn the_panel_marks_the_models_share_over_the_barrier_and_its_molecules() {
        let mut s = SecondOrder::new(3);
        s.step(crate::dt!(0.1));
        let mut stage = Stage::default();
        s.draw(&mut stage);
        let tag = format!(
            "Ea {} kJ/mol: {}",
            crate::short(s.ea.value()),
            crate::short(s.share())
        );
        assert!(stage.tags.iter().any(|t| t.text == tag), "{tag}");
        assert!(
            stage
                .tags
                .iter()
                .any(|t| t.text == format!("A {} µM", crate::short(s.conc())))
        );
    }
}
