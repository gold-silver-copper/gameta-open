//! Two constant-pressure paths through the same abstract chemical states.
//! Three separate calorimeters receive the heat from their path segments; the two steps'
//! heats are joined by addition's own law.

use super::calorimetry::Calorimetry;
use crate::math::number::plus;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Tape, Trace, ink,
};

const INTERMEDIATE: Slider<KilojoulePerMole> =
    Slider::new(0, Range::new("B formation enthalpy", -110., 45., -33.5));
const FINAL: Slider<KilojoulePerMole> =
    Slider::new(1, Range::new("C formation enthalpy", -144., -25., -103.));
const PARAMS: &[Param] = &[INTERMEDIATE.param, FINAL.param];
const INITIAL: Q<KilojoulePerMole> = Q::new(-5.);
const KJ_MOL: Q<KilojoulePerMole> = Q::new(1.);
const JOULE: Q<Joule> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
/// The joules a kJ/mol of the 6 mmol that react (6 mmol at 1000 J/kJ).
const J_PER_KJ_MOL: f64 = 6.;
/// Each bath's heat capacity, J/K.
const BATHS: [Q<JoulePerKelvin>; 3] = [Q::new(286.), Q::new(187.), Q::new(347.)];
const SECOND_DELAY: f64 = 1.8;
const VIA: &str = "two-step route";

struct Cycle {
    direct: Calorimetry,
    first: Calorimetry,
    second: Calorimetry,
    mid: Q<KilojoulePerMole>,
    end: Q<KilojoulePerMole>,
    second_on: bool,
    elapsed: Q<Second>,
    read_direct: Tape,
    read_via: Tape,
}

impl Cycle {
    fn new() -> Self {
        let mut c = Self {
            direct: Calorimetry::new(),
            first: Calorimetry::new(),
            second: Calorimetry::new(),
            mid: INTERMEDIATE.start(),
            end: FINAL.start(),
            second_on: true,
            elapsed: SECOND * 0.,
            read_direct: Tape::new(600),
            read_via: Tape::new(600),
        };
        c.poke();
        c
    }

    /// The change from A to C, worked apart from the formation enthalpies.
    fn net(&self) -> Q<KilojoulePerMole> {
        self.end - INITIAL
    }

    /// What the direct route's calorimeter reads, and the two steps' heats joined by
    /// addition's law, kJ/mol.
    fn reads(&self) -> (Q<KilojoulePerMole>, Q<KilojoulePerMole>) {
        let molar = |heat: Q<Joule>| KJ_MOL * (heat.value() / J_PER_KJ_MOL);
        (
            molar(self.direct.inferred()),
            molar(plus(self.first.inferred(), self.second.inferred())),
        )
    }
}

/// Where a level of 50 kJ/mol stands in the picture, and the height of 200 kJ/mol: the scale
/// the picture draws and the pointer reads.
const TOP: f64 = 0.17;
const SPAN: f64 = 0.4;

/// The height in the picture of the level `h` kJ/mol.
fn y_of(h: f64) -> f32 {
    (TOP + (50. - h) / 200. * SPAN) as f32
}

impl Model for Cycle {
    fn set(&mut self, values: &[f64]) {
        let settings = (INTERMEDIATE.read(values), FINAL.read(values));
        if settings != (self.mid, self.end) {
            (self.mid, self.end) = settings;
            self.poke();
        }
    }

    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && self.second_on != on {
            self.second_on = on;
            self.poke();
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        let dt = (dt * 1.5).at_most(0.1);
        self.elapsed = self.elapsed + SECOND * dt.s();
        self.direct.step(dt);
        self.first.step(dt);
        if self.second_on && self.elapsed.value() > SECOND_DELAY {
            self.second.step(dt);
        }
        let (direct, via) = self.reads();
        self.read_direct
            .push_timed([self.elapsed.value(), direct.value()]);
        self.read_via
            .push_timed([self.elapsed.value(), via.value()]);
    }

    fn observables(&self) -> Vec<Observable> {
        let (direct, via) = self.reads();
        // The baths not yet stepped since the pulses, or a bath still rising (the second
        // step's once it has been let go): no route's heat measured yet.
        let second =
            !self.second_on || (self.elapsed.value() > SECOND_DELAY && self.second.settled());
        let settled = self.direct.settled() && self.first.settled() && second;
        let read = |o: Observable| o.waiting_if(self.elapsed.value() <= 0. || !settled);
        vec![
            read(Row::new(VIA, via).against(self.net()).row()),
            read(Row::new("direct route", direct).against(self.net()).row()),
            Row::new("difference", via - direct).row(),
        ]
    }

    fn draw(&self, stage: &mut Stage) {
        let y = |h: Q<KilojoulePerMole>| y_of(h.value());
        let a = [0.28, y(INITIAL)];
        let b = [0.80, y(self.mid)];
        let c = [1.32, y(self.end)];
        let tint = if self.second_on && self.elapsed.value() > SECOND_DELAY {
            ink::COOL
        } else {
            ink::DIM
        };
        stage.tag([1.5, 0.08], "Formation enthalpy", ink::MUTED, Anchor::End);
        stage.line([0.10, 0.16], [0.10, 0.6], 0.002, ink::MUTED, 0.75, 0.);
        stage.tag([0.12, 0.18], "H°f", ink::MUTED, Anchor::Start);
        stage.arrow(
            [a[0] + 0.1, a[1] - 0.02],
            [b[0] - 0.1, b[1] - 0.02],
            0.002,
            ink::COOL,
            0.9,
            0.1,
        );
        stage.arrow(
            [b[0] + 0.1, b[1] - 0.02],
            [c[0] - 0.1, c[1] - 0.02],
            0.002,
            tint,
            0.9,
            0.1,
        );
        stage.line(
            [a[0], a[1] + 0.02],
            [a[0], c[1] + 0.035],
            0.002,
            ink::GOLD,
            0.68,
            0.,
        );
        stage.arrow(
            [a[0], c[1] + 0.035],
            [c[0], c[1] + 0.035],
            0.002,
            ink::GOLD,
            0.78,
            0.,
        );
        for ((label, h), [x, y]) in [("A", INITIAL), ("B", self.mid), ("C", self.end)]
            .into_iter()
            .zip([a, b, c])
        {
            stage.line([x - 0.095, y], [x + 0.095, y], 0.005, ink::INK, 0.95, 0.16);
            stage.tag([x, y - 0.09], label, ink::INK, Anchor::Middle);
            stage.tag(
                [x, y - 0.045],
                format!("{} kJ/mol", crate::signed(h.value())),
                ink::INK,
                Anchor::Middle,
            );
        }
        // The three calorimeters each path's heat goes into, each reading its own bath.
        let (direct, via) = self.reads();
        for (cal, x, name, c) in [
            (&self.direct, 0.08f32, "A to C", ink::GOLD),
            (&self.first, 0.6, "A to B", ink::COOL),
            (&self.second, 1.12, "B to C", ink::COOL),
        ] {
            let mut inner = Stage::default();
            cal.draw(&mut inner);
            super::bench::placed(stage, inner, [x - 0.07, 0.55], 0.36, |t| {
                t.ends_with("°C") && !t.starts_with("bomb")
            });
            stage.tag([x + 0.2, 0.6], name, c, Anchor::Middle);
        }
        stage.tag(
            [0.28, 0.95],
            format!("Direct {} kJ/mol", crate::signed(direct.value())),
            ink::GOLD,
            Anchor::Middle,
        );
        stage.tag(
            [1.06, 0.95],
            format!("Via B {} kJ/mol", crate::signed(via.value())),
            ink::COOL,
            Anchor::Middle,
        );
    }

    fn plot(&self) -> Plot {
        let direct = self.read_direct.to_vec();
        let via = self.read_via.to_vec();
        let left = direct.first().map_or(0., |p| p[0]);
        Plot {
            x: Axis::new("time", left, self.elapsed.value().max(left + 4.))
                .of::<crate::units::Second>(),
            y: Axis::around(
                "enthalpy change",
                direct
                    .iter()
                    .chain(&via)
                    .map(|p| p[1])
                    .chain([self.net().value()]),
            )
            .of::<crate::units::KilojoulePerMole>(),
            series: vec![
                Series::theory("endpoints", Trace::Level, vec![[0., self.net().value()]]),
                Series::measured("direct", Trace::Line, direct, ink::GOLD),
                Series::measured("via B", Trace::Line, via, ink::COOL),
            ],
        }
    }

    fn grab(&self, [x, y]: [f32; 2]) -> Option<(usize, f64)> {
        let h = 50. - (f64::from(y) - TOP) * 200. / SPAN;
        if (0.66..=0.94).contains(&x) && (0.17..=0.83).contains(&y) {
            Some((0, INTERMEDIATE.param.clamp(h)))
        } else if (1.18..=1.46).contains(&x) && (0.27..=0.83).contains(&y) {
            Some((1, FINAL.param.clamp(h)))
        } else {
            None
        }
    }

    fn poke(&mut self) {
        self.elapsed = SECOND * 0.;
        let heat = |h: Q<KilojoulePerMole>| JOULE * (h.value() * J_PER_KJ_MOL);
        let [d, f, s] = BATHS;
        self.direct.pulse(heat(self.end - INITIAL), d);
        self.first.pulse(heat(self.mid - INITIAL), f);
        self.second.pulse(heat(self.end - self.mid), s);
        self.read_direct.clear();
        self.read_via.clear();
    }

    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![
            ("calorimetry", &self.direct),
            ("calorimetry", &self.first),
            ("calorimetry", &self.second),
        ]
    }

    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        // Each calorimeter, at its bomb.
        vec![Some([0.28, 0.77]), Some([0.8, 0.77]), Some([1.32, 0.77])]
    }

    crate::inside!(switch: direct, first, second);
}

pub const LENS: Lens = Lens {
    scale: Some(-1),
    formula: Some("hess-formation"),
    params: PARAMS,
    switches: &[Switch::part("B-to-C heat measurement", "calorimetry", &[VIA]).after(10.)],
    poke: Some("Repeat both paths"),
    ..super::spine::lens_of("hess-cycle", "5E", |_| Box::new(Cycle::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A9: the longest frame a model takes runs the cycle its tenth of a second, as a short one
    /// does.
    #[test]
    fn the_longest_frame_runs_a_tenth_of_a_second() {
        let mut c = Cycle::new();
        c.step(crate::Dt::MOST);
        assert!((c.elapsed.value() - 0.1).abs() < 1e-12, "{:?}", c.elapsed);
    }

    /// A level grabbed where it is drawn is the level it is: the picture and the pointer read
    /// one scale.
    #[test]
    fn a_level_grabbed_where_it_is_drawn_is_itself() {
        let c = Cycle::new();
        let mut stage = Stage::default();
        c.draw(&mut stage);
        for (x, h) in [(0.8, c.mid.value()), (1.32, c.end.value())] {
            let y = (0.17 + (50. - h) / 200. * 0.4) as f32;
            let got = c.grab([x, y]).map(|(_, v)| v);
            assert!(got.is_some_and(|v| (v - h).abs() < 0.5), "{h}: {got:?}");
        }
    }

    #[test]
    fn paths_match_even_with_endothermic_intermediate_formation() {
        let mut c = Cycle::new();
        for b in [38., -109.] {
            c.set(&[b, -88.]);
            for _ in 0..180 {
                c.step(crate::dt!(0.1));
            }
            let (direct, via) = c.reads();
            assert!((direct.value() + 83.).abs() < 0.02);
            assert!((via.value() + 83.).abs() < 0.02);
        }
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn each_calorimeter_reads_its_own_bath() {
        let mut c = Cycle::new();
        for _ in 0..40 {
            c.step(crate::dt!(0.1));
        }
        let mut stage = Stage::default();
        c.draw(&mut stage);
        for cal in [&c.direct, &c.first, &c.second] {
            let t = format!("{} °C", crate::short(cal.bath_c()));
            assert!(stage.tags.iter().any(|x| x.text == t), "{t}");
        }
    }
}
