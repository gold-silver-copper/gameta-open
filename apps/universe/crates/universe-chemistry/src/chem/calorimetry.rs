//! A heat pulse first changes a sealed sample chamber, then its bath.
//! A thermometer in the bath reads the calibrated system's temperature rise.
//! The heat crosses the bomb's steel wall by conduction's own law, and each side warms by
//! heat capacity's own law of the heat it holds.

use crate::math::{Method, Stepper};
use crate::phys::thermal::{heat_held, heat_through};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Tape, Trace, ink,
};

const HEAT: Slider<Joule> =
    Slider::new(0, Range::new("sample energy change", -1200., 2000., -1150.));
const BATH: Slider<JoulePerKelvin> =
    Slider::new(1, Range::new("bath heat capacity", 150., 420., 240.));
const PARAMS: &[Param] = &[HEAT.param, BATH.param];
const START: Q<DegreeCelsius> = Q::new(21.5);
const CELSIUS: Q<DegreeCelsius> = Q::new(1.);
const JOULE: Q<Joule> = Q::new(1.);
/// The bomb: 150 g of steel, 500 J/(kg·K) (75 J/K); its wall 5 mm of steel at 16 W/(m·K)
/// over 131 cm² (42 W/K between chamber and bath).
const BOMB_KG: f64 = 0.15;
const STEEL_C: f64 = 500.;
const STEEL_K: f64 = 16.;
const WALL_M: f64 = 0.005;
const FACE_M2: f64 = 0.013_125;
/// Water's specific heat, J/(kg·K): the bath is as much water as its heat capacity says.
const WATER_C: f64 = 4184.;
const READOUT: &str = "inferred energy";
const HALVED: &str = "time for the gap to halve";
const SECOND: Q<Second> = Q::new(1.);

/// The time the gap between chamber and bath halves, worked apart: the wall passes
/// G = kA/L watts a kelvin, the gap closes at G (1/C_bath + 1/C_bomb), so it halves in ln 2
/// over that rate.
fn half_time(bath: f64) -> Q<Second> {
    let g = STEEL_K * FACE_M2 / WALL_M;
    let rate = g * (1. / bath + 1. / (BOMB_KG * STEEL_C));
    SECOND * (std::f64::consts::LN_2 / rate)
}

pub(super) struct Calorimetry {
    temperatures: Stepper,
    change: Q<Joule>,
    capacity: Q<JoulePerKelvin>,
    contact: bool,
    bath: Tape,
    chamber: Tape,
    /// When the gap between chamber and bath fell to half the pulse's, once it has.
    halved: Option<Q<Second>>,
}

/// The bomb's own heat capacity, J/K: the heat its steel holds a kelvin warmer.
fn bomb() -> f64 {
    heat_held(BOMB_KG, STEEL_C, 1.)
}

impl Calorimetry {
    pub(super) fn new() -> Self {
        let mut temperatures = Stepper::new(
            vec![START.value(), START.value()],
            crate::step!(0.01),
            Method::Euler,
        );
        temperatures.what = (
            "bath",
            crate::units::measure::<crate::units::DegreeCelsius>(),
        );
        let mut c = Self {
            temperatures,
            change: HEAT.start(),
            capacity: BATH.start(),
            contact: true,
            bath: Tape::new(600),
            chamber: Tape::new(600),
            halved: None,
        };
        c.poke();
        c
    }

    pub(super) fn bath_c(&self) -> f64 {
        self.temperatures.first()
    }
    fn chamber_c(&self) -> f64 {
        self.temperatures.y.get(1).copied().unwrap_or(START.value())
    }
    /// The energy the sample gave, read from the bath's rise and the calorimeter's calibrated
    /// heat capacity (the bath's and the bomb's as labelled: 75 J/K).
    pub(super) fn inferred(&self) -> Q<Joule> {
        JOULE * (-(self.capacity.value() + CALIBRATED_BOMB) * (self.bath_c() - START.value()))
    }
    /// Where both settle, worked apart: the start less the pulse over the whole capacity.
    fn equilibrium(&self) -> Q<DegreeCelsius> {
        START - CELSIUS * (self.change.value() / (self.capacity.value() + CALIBRATED_BOMB))
    }

    /// Whether the bath and the bomb have come to one temperature: their gap under a
    /// hundredth of the pulse's first gap (with no contact through the wall nothing flows:
    /// at once). Until then the bath still rises.
    pub(super) fn settled(&self) -> bool {
        let first = self.change.value() / bomb();
        let gap = self.chamber_c() - self.bath_c();
        !self.contact || gap.abs() <= first.abs() / 100.
    }

    pub(super) fn pulse(&mut self, joules: Q<Joule>, bath_capacity: Q<JoulePerKelvin>) {
        (self.change, self.capacity) = (joules, bath_capacity);
        self.poke();
    }
}

/// The bomb's heat capacity on the calorimeter's label, J/K (its calibration, apart from the
/// steel's own law).
const CALIBRATED_BOMB: f64 = 75.;

impl Model for Calorimetry {
    fn set(&mut self, values: &[f64]) {
        let pair = (HEAT.read(values), BATH.read(values));
        if pair != (self.change, self.capacity) {
            (self.change, self.capacity) = pair;
            self.poke();
        }
    }

    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && self.contact != on {
            self.contact = on;
            self.poke();
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        // Each side's heat a kelvin warmer, by heat capacity's law: the bath's water, the
        // bomb's steel.
        let cap = heat_held(self.capacity.value() / WATER_C, WATER_C, 1.);
        let bomb = bomb();
        let contact = self.contact;
        self.temperatures.advance(dt.at_most(0.1), &|_, y, rates| {
            if let ([bath, chamber], [d_bath, d_chamber]) = (y, rates) {
                // The heat through the bomb's wall, by conduction's law.
                let flux = if contact {
                    heat_through(STEEL_K, FACE_M2, chamber - bath, WALL_M)
                } else {
                    0.
                };
                *d_bath = flux / cap;
                *d_chamber = -flux / bomb;
            }
        });
        let t = self.temperatures.t;
        // The gap halved within this step: when, between its ends, by a straight line.
        let (gap, first) = (
            self.chamber_c() - self.bath_c(),
            -self.change.value() / bomb,
        );
        if self.halved.is_none() && gap.abs() <= first.abs() / 2. && first != 0. {
            let before = self.chamber.last().map_or(first, |c| c[1])
                - self.bath.last().map_or(START.value(), |b| b[1]);
            let at = self.bath.last().map_or(0., |b| b[0]);
            let part = (before.abs() - first.abs() / 2.) / (before.abs() - gap.abs()).max(1e-12);
            self.halved = Some(SECOND * (at + (t - at) * part.clamp(0., 1.)));
        }
        self.bath.push_timed([t, self.bath_c()]);
        self.chamber.push_timed([t, self.chamber_c()]);
    }

    fn observables(&self) -> Vec<Observable> {
        let halved = Row::new(HALVED, self.halved.unwrap_or(SECOND * 0.))
            .against(half_time(self.capacity.value()))
            .row()
            .waiting_if(self.halved.is_none());
        let read = Row::new(READOUT, self.inferred())
            .against(self.change)
            .row();
        let rise = self.bath_c() - START.value();
        let sharing = !self.settled();
        vec![
            // The bath not yet stepped since the pulse: nothing inferred.
            read.waiting_if(self.temperatures.t <= 0. || sharing),
            Row::new("bath", CELSIUS * self.bath_c())
                .against(self.equilibrium())
                .row()
                .waiting_if(sharing),
            Row::new("chamber", CELSIUS * self.chamber_c()).row(),
            halved,
            Row::new("bath heat gain", JOULE * (self.capacity.value() * rise)).row(),
        ]
    }

    /// A bomb calorimeter in section: the insulated jacket, the bucket of water tinted by
    /// its temperature, the steel bomb holding the sample glowing as hot or cold as the
    /// model's chamber, a stirrer, and the thermometer in the water reading the bath.
    fn draw(&self, stage: &mut Stage) {
        use crate::kit::{block, glass, light, liquid, pen, shade, support};
        let heat = |c: f64| ((c - 5.) / 35.).clamp(0., 1.) as f32;
        // The jacket: hatched insulation round the bucket.
        support(stage, [0.3, 0.24], [0.3, 0.9], -1.);
        support(stage, [1.26, 0.24], [1.26, 0.9], 1.);
        support(stage, [0.3, 0.9], [1.26, 0.9], 1.);
        stage.rect(
            [0.26, 0.18],
            [1.3, 0.24],
            0.01,
            shade(ink::MUTED, 0.5),
            1.,
            0.,
        );
        // The bucket of water.
        let bath = self.bath_c();
        liquid(
            stage,
            [0.36, 0.34],
            [1.2, 0.86],
            ink::mix(ink::COOL, ink::heat(heat(bath)), 0.6),
            0.5,
        );
        glass(stage, [0.35, 0.3], [1.21, 0.87]);
        // The bomb: a steel vessel, its sample glowing as warm as the chamber.
        let t = self.chamber_c();
        block(stage, [0.6, 0.44], [0.92, 0.82], [0.62, 0.64, 0.68], 0.);
        stage.rect(
            [0.635, 0.5],
            [0.885, 0.79],
            0.02,
            ink::heat(heat(t)),
            0.85,
            0.8 * (heat(t) - 0.5).abs() * 2.,
        );
        stage.rect(
            [0.66, 0.4],
            [0.86, 0.45],
            0.01,
            shade(ink::MUTED, 0.3),
            1.,
            0.,
        );
        stage.tag(
            [0.76, 0.85],
            format!("bomb {t} °C", t = crate::short(t)),
            ink::INK,
            Anchor::Middle,
        );
        // The stirrer.
        stage.line([0.45, 0.1], [0.45, 0.78], pen::LINE, ink::MUTED, 1., 0.);
        stage.line(
            [0.41, 0.78],
            [0.49, 0.78],
            pen::BOLD,
            light(ink::MUTED, 0.2),
            1.,
            0.,
        );
        // The thermometer in the water, reading the bath.
        let f = ((bath - 15.) / 15.).clamp(0., 1.) as f32;
        stage.rect([1.04, 0.08], [1.08, 0.74], 0.02, ink::COOL, 0.12, 0.);
        stage.rect(
            [1.052, 0.72 - 0.6 * f],
            [1.068, 0.74],
            0.008,
            ink::heat(f),
            1.,
            0.5,
        );
        stage.disc([1.06, 0.74], 0.022, ink::heat(f), 1., 0.5);
        stage.tag(
            [1.1, 0.1],
            format!("{bath} °C", bath = crate::short(bath)),
            ink::INK,
            Anchor::Start,
        );
        stage.tag([0.38, 0.95], "insulation", ink::MUTED, Anchor::Start);
    }

    fn plot(&self) -> Plot {
        let bath = self.bath.to_vec();
        let chamber = self.chamber.to_vec();
        let low = bath.first().map_or(0., |p| p[0]);
        Plot {
            x: Axis::new("time", low, self.temperatures.t.max(low + 4.))
                .of::<crate::units::Second>(),
            y: Axis::around(
                "temperature",
                bath.iter()
                    .chain(&chamber)
                    .map(|p| p[1])
                    .chain([self.equilibrium().value()]),
            )
            .of::<crate::units::DegreeCelsius>(),
            series: vec![
                Series::theory(
                    "equilibrium",
                    Trace::Level,
                    vec![[0., self.equilibrium().value()]],
                ),
                Series::measured("bath", Trace::Line, bath, ink::COOL),
                Series::measured("chamber", Trace::Line, chamber, ink::WARM),
            ],
        }
    }

    fn grab(&self, [x, y]: [f32; 2]) -> Option<(usize, f64)> {
        ((0.61..=0.91).contains(&x) && (0.34..=0.75).contains(&y))
            .then(|| (0, HEAT.param.at(((y - 0.34) / 0.41) as f64)))
    }

    fn poke(&mut self) {
        // The pulse warms the bomb first: its steel holds the sample's heat.
        let start = START.value();
        let t = start - self.change.value() / bomb();
        self.temperatures.restart(vec![start, t]);
        self.bath.clear();
        self.chamber.clear();
        self.halved = None;
        self.bath.push([0., start]);
        self.chamber.push([0., t]);
    }

    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.temperatures)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.56, 0.55])]
    }
}

pub const LENS: Lens = Lens {
    scale: Some(-1),
    formula: Some("calorimeter-energy"),
    params: PARAMS,
    switches: &[Switch::part("chamber–bath contact", "conduction", &[READOUT]).after(9.)],
    poke: Some("Repeat heat pulse"),
    ..super::spine::lens_of("calorimetry", "5E", |_| Box::new(Calorimetry::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heat_pulse_is_recovered_with_either_sign() {
        let mut model = Calorimetry::new();
        for pulse in [-660., 950.] {
            model.set(&[pulse, 190.]);
            for _ in 0..160 {
                model.step(crate::dt!(0.1));
            }
            assert!((model.bath_c() - (21.5 - pulse / 265.)).abs() < 0.002);
            assert!((model.inferred().value() - pulse).abs() < 1.);
            assert!((model.bath_c() - model.chamber_c()).abs() < 0.002);
        }
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_thermometer_reads_the_bath_and_the_bomb_the_chamber() {
        let mut c = Calorimetry::new();
        for _ in 0..30 {
            c.step(crate::dt!(0.1));
        }
        let mut stage = Stage::default();
        c.draw(&mut stage);
        let has = |t: String| stage.tags.iter().any(|x| x.text == t);
        assert!(has(format!("{} °C", crate::short(c.bath_c()))));
        assert!(has(format!("bomb {} °C", crate::short(c.chamber_c()))));
    }
}
