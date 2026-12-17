//! A drug in the blood, taken again and again: each dose is so many more
//! molecules, and each molecule is cleared on its own, as in a first-order
//! reaction. The doses pile up until each is cleared as fast as it comes:
//! the steady state.

use crate::Row;
use crate::Switch;
use crate::chem::first_order::{Clock, FirstOrder};
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink};
use std::f64::consts::LN_2;

/// The volume the drug spreads in at the start, L, and the mg one counted molecule stands for.
pub const VOLUME: f64 = 40.;
pub const MG_A_UNIT: f64 = 1.;
/// Hours a second of the viewer's time.
pub(crate) const PACE: f64 = 6.;

#[derive(Clone)]
pub struct Clearance {
    /// Each dose its own first-order reaction, the newest last.
    pub drug: Vec<FirstOrder>,
    pub seed: u64,
    pub time: f64,
    pub dose: f64,
    pub every: f64,
    pub half: f64,
    /// The volume the drug spreads in, L, set by the student.
    pub volume: f64,
    pub clearing: bool,
    pub doses: Vec<f64>,
    pub trace: Tape,
    pub peaks: Vec<f64>,
    pub troughs: Vec<f64>,
    /// Ingredients taken away inside the doses: the part's path, the switch, on or off.
    pub inner: Vec<(Vec<usize>, usize, bool)>,
}

pub const PK_PARAMS: &[Param] = &[
    Param::new("dose", 100., 800., 400.).of::<Milligram>(),
    Param::new("taken every", 4., 24., 8.).of::<Hour>(),
    Param::new("half-life", 2., 24., 8.).of::<Hour>(),
    Param::new("volume of distribution", 10., 80., 40.).of::<Litre>(),
];

impl Clearance {
    pub fn new(seed: u64) -> Self {
        let mut c = Self {
            drug: Vec::new(),
            seed,
            time: 0.,
            dose: 400.,
            every: 8.,
            half: 8.,
            volume: VOLUME,
            clearing: true,
            doses: Vec::new(),
            trace: Tape::new(900),
            peaks: Vec::new(),
            troughs: Vec::new(),
            inner: Vec::new(),
        };
        c.again();
        c
    }
    pub fn k(&self) -> f64 {
        if self.clearing { LN_2 / self.half } else { 0. }
    }
    /// The rate the law clears at, from the half-life, whether or not the switch clears.
    pub fn law_k(&self) -> f64 {
        LN_2 / self.half
    }
    pub fn again(&mut self) {
        self.drug.clear();
        self.time = 0.;
        self.doses.clear();
        self.trace.clear();
        self.peaks.clear();
        self.troughs.clear();
        self.take();
    }
    pub fn take(&mut self) {
        if let Some(c) = self.trace.last() {
            self.troughs.push(c[1]);
        }
        let units = (self.dose / MG_A_UNIT).round() as usize;
        self.seed += 1;
        let mut dose = FirstOrder::of(
            self.seed,
            units,
            self.k().max(1e-12),
            self.volume / MG_A_UNIT,
            (crate::units::Given::of::<MilligramPerLitre>(), Clock::Hour),
        );
        dose.sample.nuclei.memoryless = true;
        for (path, i, on) in &self.inner {
            crate::change_inside(
                &mut dose,
                path,
                crate::Change::Switch { index: *i, on: *on },
            );
        }
        self.drug.push(dose);
        self.doses.push(self.time);
        self.drug.retain(|d| d.sample.nuclei.left() > 0);
        self.peaks.push(self.conc());
    }
    pub fn conc(&self) -> f64 {
        self.drug.iter().map(FirstOrder::conc).sum()
    }
    /// The law: each dose's own exponential (the sourced first-order law), added up.
    pub fn law(&self, t: f64) -> Q<MilligramPerLitre> {
        let k = Q::<PerHour>::new(self.law_k());
        let start = Q::<MilligramPerLitre>::new(self.dose / self.volume);
        self.doses
            .iter()
            .filter(|d| **d <= t + 1e-9)
            .map(|d| crate::phys::law::first_order(start, k, Q::<Hour>::new(t - d)))
            .fold(Q::new(0.), |a, b| a + b)
    }
    /// The steady state's peak and trough: D/V over 1 - e^(-kτ), and that times e^(-kτ).
    pub fn steady(&self) -> (f64, f64) {
        let f = (-self.law_k() * self.every).exp();
        let peak = self.dose / self.volume / (1. - f).max(1e-9);
        (peak, peak * f)
    }
    pub fn advance(&mut self, hours: crate::Dt) {
        let mut left = crate::bounded(hours, crate::step!(0.05));
        while left.s() > 0. {
            let next = self.doses.last().map_or(0., |d| d + self.every);
            let h = left.at_most((next - self.time).max(0.));
            for d in &mut self.drug {
                d.sample.advance(h);
            }
            self.time += h.s();
            left -= h;
            if self.time >= next - 1e-9 {
                self.take();
            }
        }
        self.trace.push_timed([self.time, self.conc()]);
    }
    pub fn end(&self) -> f64 {
        (self.every * 10.).max(6. * self.half).min(240.)
    }
}

/// Hourly samples the rack holds.
pub const SAMPLES: usize = 24;

impl Clearance {
    /// The blood drawn on each of the last [`SAMPLES`] whole hours, mg/L, oldest first: the
    /// measured level at the last moment recorded by then (None before the first).
    pub fn samples(&self) -> Vec<Option<f64>> {
        let pts = self.trace.to_vec();
        let now = self.time.floor();
        (0..SAMPLES)
            .map(|i| {
                let t = now - (SAMPLES - 1 - i) as f64;
                pts.iter().rev().find(|q| q[0] <= t + 1e-9).map(|q| q[1])
            })
            .collect()
    }
    /// The concentration that reads full red: the highest of the doses' steady peak (when
    /// clearing), one dose alone and the samples shown, with a tenth to spare.
    pub fn scale(&self, samples: &[Option<f64>]) -> f64 {
        let one = self.dose / self.volume;
        let steady = if self.clearing { self.steady().0 } else { 0. };
        samples
            .iter()
            .flatten()
            .fold(one.max(steady), |a, b| a.max(*b))
            * 1.1
    }
}

impl Model for Clearance {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, PK_PARAMS);
        if v != [self.dose, self.every, self.half, self.volume] {
            [self.dose, self.every, self.half, self.volume] = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.clearing {
            self.clearing = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * PACE);
        if self.time > self.end() {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let t = self.time;
        let (peak, trough) = self.steady();
        let mut out = vec![
            Row::new("in the blood", Q::<MilligramPerLitre>::new(self.conc()))
                .against(self.law(t))
                .row(),
        ];
        // The n-th peak and trough: each dose's leftover added, D/V (1 - fⁿ) / (1 - f).
        let f = (-self.law_k() * self.every).exp();
        let nth = |n: usize| {
            let n = n as f64;
            if (1. - f).abs() < 1e-12 {
                n * self.dose / self.volume
            } else {
                self.dose / self.volume * (1. - f.powf(n)) / (1. - f)
            }
        };
        if let Some(p) = self.peaks.last() {
            out.push(
                Observable::new("last peak", *p)
                    .of::<MilligramPerLitre>()
                    .against(nth(self.peaks.len())),
            );
        }
        if let Some(p) = self.troughs.last() {
            out.push(
                Observable::new("last trough", *p)
                    .of::<MilligramPerLitre>()
                    .against(f * nth(self.troughs.len())),
            );
        }
        if self.clearing {
            out.push(Observable::new("steady peak", peak).of::<MilligramPerLitre>());
            out.push(Observable::new("steady trough", trough).of::<MilligramPerLitre>());
        }
        out.push(Observable::new("doses taken", self.doses.len() as f64));
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A vessel, its molecules flowing; the newest dose bright.
        stage.rect([0.1, 0.3], [1.5, 0.7], 0.15, ink::HOT, 0.08, 0.);
        let n = self.drug.len().max(1) as f32;
        for (i, d) in self.drug.iter().enumerate() {
            let x0 = 0.14 + 1.32 * i as f32 / n;
            let x1 = 0.14 + 1.32 * (i + 1) as f32 / n;
            let c = if i + 1 == self.drug.len() {
                ink::GOLD
            } else {
                ink::WARM
            };
            d.sample
                .nuclei
                .draw_units(stage, [x0, 0.33], [x1 - 0.01, 0.67], [c, [0., 0., 0.]]);
        }
        stage.tag(
            [0.1, 0.22],
            format!(
                "{} mg/L after {} h",
                crate::short(self.conc()),
                crate::short(self.time)
            ),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [0.1, 0.8],
            "each dot a milligram; each cleared on its own",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let end = self.end();
        let (peak, trough) = self.steady();
        let trace = self.trace.to_vec();
        let top = trace.iter().map(|p| p[1]).fold(peak, f64::max);
        let mut series = vec![
            Series::measured("in the blood", Trace::Line, trace, ink::WARM),
            Series::law("doses added", 0., self.time, 300, |t| self.law(t).value()),
        ];
        if self.clearing {
            series.push(Series::theory(
                "steady peak",
                Trace::Level,
                vec![[0., peak]],
            ));
            series.push(Series::theory(
                "steady trough",
                Trace::Level,
                vec![[0., trough]],
            ));
        }
        Plot {
            x: Axis::new("time", 0., end).of::<crate::units::Hour>(),
            y: Axis::new("in the blood", 0., top.min(200.) * 1.15)
                .of::<crate::units::MilligramPerLitre>(),
            series,
        }
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([1.27, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        self.drug
            .last()
            .map(|d| ("first-order", d as &dyn Model))
            .into_iter()
            .collect()
    }
    /// A rack of blood drawn every hour, each tube as red as its drug, a tablet before each
    /// hour a dose was taken. `D(16 + i)` sample i over the scale (−1 none), `D(48 + i)` 1
    /// where a dose was taken in that hour.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "samples",
            View {
                at: [0., 0.15, 0.],
                distance: 4.3,
                yaw: 0.,
                pitch: 0.32,
            },
        );
        let samples = self.samples();
        let scale = self.scale(&samples);
        let now = self.time.floor();
        for (i, c) in samples.iter().enumerate() {
            s.put(16 + i, c.map_or(-1., |c| (c / scale) as f32));
            let t = now - (SAMPLES - 1 - i) as f64;
            let taken = self
                .doses
                .iter()
                .any(|d| *d > t - 1. + 1e-9 && *d <= t + 1e-9);
            s.put(48 + i, if taken { 1. } else { 0. });
        }
        s.label(
            [2.3, 0.85, 0.],
            format!("{now} h", now = crate::short(now)),
            ink::INK,
        );
        s.label(
            [-2.3, 0.85, 0.],
            format!("{} h", crate::short(now - (SAMPLES - 1) as f64)),
            ink::MUTED,
        );
        s.key(&[
            (
                format!("now {} mg/L in the blood", crate::short(self.conc())),
                ink::HOT,
            ),
            (
                format!(
                    "deep red: {scale} mg/L; a tablet: {} mg taken",
                    crate::short(self.dose),
                    scale = crate::short(scale)
                ),
                ink::MUTED,
            ),
        ]);
        s.spots = if self.drug.is_empty() {
            Vec::new()
        } else {
            vec![Some([2.3, 0.2, 0.])]
        };
        Some(s)
    }

    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        if at == 0 {
            self.drug.last_mut().map(|d| d as &mut dyn Model)
        } else {
            None
        }
    }
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at == 0).then_some(crate::Hand::Switch)
    }
    // Inside every dose, the ones already taken and the ones to come.
    fn changed_inside(&mut self, _: usize, rest: &[usize], change: crate::Change<'_>) {
        if let crate::Change::Switch { index, on } = change {
            self.inner.retain(|(p, i, _)| !(p == rest && *i == index));
            self.inner.push((rest.to_vec(), index, on));
        }
        for d in &mut self.drug {
            crate::change_inside(d, rest, change);
        }
    }
}

pub const CLEARANCE: crate::Lens = crate::Lens {
    scale: Some(0),
    built_from: &["first-order"],
    formula: Some("half-life"),
    params: PK_PARAMS,
    switches: &[Switch::part(
        "clearance",
        "first-order",
        &["in the blood", "last peak", "last trough"],
    )],
    poke: Some("Start again"),
    ..crate::Lens::new(
        "drug-clearance",
        "A drug taken again and again",
        crate::Level::Biology,
        "5E",
        |seed| Box::new(Clearance::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tube_is_as_red_as_the_blood_drawn_that_hour_and_tablets_mark_the_doses() {
        let mut c = Clearance::new(2);
        for _ in 0..400 {
            c.step(crate::dt!(0.05));
            let s = c.solid().unwrap();
            let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
            let samples = c.samples();
            let scale = c.scale(&samples);
            for (i, x) in samples.iter().enumerate() {
                assert_eq!(d(16 + i), x.map_or(-1., |x| (x / scale) as f32));
                assert!(d(16 + i) <= 1.);
            }
            let tablets = (0..SAMPLES).filter(|i| d(48 + i) == 1.).count();
            let now = c.time.floor();
            let in_window = c
                .doses
                .iter()
                .filter(|t| **t > now - SAMPLES as f64 + 1e-9 && **t <= now + 1e-9)
                .count();
            assert_eq!(tablets, in_window);
        }
    }

    #[test]
    fn doses_pile_up_to_the_steady_state_and_without_clearance_never_stop() {
        let mut c = Clearance::new(1);
        c.set(&[400., 8., 8.]);
        c.advance(crate::dt!(96.));
        let (peak, trough) = c.steady();
        // Peak D/V / (1 - 1/2) = 20 mg/L, trough 10 mg/L.
        assert!((peak - 20.).abs() < 1e-9 && (trough - 10.).abs() < 1e-9);
        let p = c.peaks.last().copied().unwrap_or(0.);
        assert!((p / peak - 1.).abs() < 0.1, "{p}");
        assert!((c.conc() - c.law(c.time).value()).abs() < 2.);
        let mut none = Clearance::new(1);
        none.switch(0, false);
        none.advance(crate::dt!(96.));
        assert!(none.conc() > 2. * peak);
    }

    #[test]
    fn taking_memory_away_inside_the_doses_bends_the_drugs_law() {
        // The decay three rungs down, inside every dose: units that wear out instead of
        // ending by steady chance. The drug's law, built on the exponential, then fails.
        let mut c = Clearance::new(2);
        assert!(
            crate::reaches(&c, &[0, 0], crate::Hand::Switch)
                && crate::reaches(&c, &[0, 0, 0], crate::Hand::Switch)
        );
        assert!(crate::change_inside(
            &mut c,
            &[0, 0],
            crate::Change::Switch {
                index: 0,
                on: false
            }
        ));
        c.advance(crate::dt!(7.5));
        let (got, law) = (c.conc(), c.law(c.time).value());
        assert!(got > 1.2 * law, "{got} {law}");
        let mut kept = Clearance::new(2);
        kept.advance(crate::dt!(7.5));
        assert!((kept.conc() / kept.law(kept.time).value() - 1.).abs() < 0.1);
    }
}
