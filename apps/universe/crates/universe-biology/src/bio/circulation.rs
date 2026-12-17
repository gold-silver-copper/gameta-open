//! The circulation as a heart, elastic arteries and many small vessels: the vessels'
//! resistance is measured from the very pipe beneath (the liquid's shells, dragged by their
//! neighbours), and the arterial pressure is stepped in time from what flows in and out.

use crate::Switch;
use crate::math::{Method, Stepper};
use crate::phys::Pipe;
use crate::units::*;
use crate::{Anchor, Axis, Lens, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink};
use std::f64::consts::PI;

#[derive(Clone)]
pub struct Circulation {
    /// One of the small vessels, run as a pipe a metre long under 80 Pa.
    pub vessel: Pipe,
    /// Arterial pressure, mmHg, stepped.
    pub p: Stepper,
    pub rate: f64,
    pub stroke: f64,
    pub compliance: f64,
    /// The arteries' give as set, mL/mmHg (the compliance while they are elastic).
    pub give: f64,
    pub elastic: bool,
    /// The periphery's resistance, mmHg s/mL, last measured from the vessel.
    pub resistance: f64,
    /// The last whole beat's highest, lowest and mean pressure.
    pub last: Option<(f64, f64, f64)>,
    pub acc: (f64, f64, f64, f64),
    pub phase: f64,
    pub trace: Tape,
}

pub const HEART_PARAMS: &[Param] = &[
    Param::new("heart rate", 40., 160., 75.).of::<PerMinute>(),
    Param::new("stroke volume", 30., 110., 70.).of::<Millilitre>(),
    Param::new("small vessels' radius", 0.6, 1.4, 1.).word("mm (model)"),
    Param::new("arteries' give (compliance)", 0.5, 3., 1.5).of::<MillilitrePerMmHg>(),
];
/// The model vessel's pressure drop over its metre, Pa, and viscosity, mPa s.
pub const VESSEL_DP: f64 = 80.;
pub const VESSEL_ETA: f64 = 4.;
/// How many model vessels lie side by side in the periphery.
pub const VESSELS: f64 = 76.;
pub const MMHG: f64 = 133.322;
/// The arteries' give at the start, mL/mmHg; without their elasticity, a twentieth of it.
pub const COMPLIANCE: f64 = 1.5;
/// The share of a beat the heart is emptying.
pub const SYSTOLE: f64 = 0.35;

impl Circulation {
    pub fn new() -> Self {
        let mut vessel = Pipe::new();
        vessel.set(&[1., VESSEL_DP, VESSEL_ETA]);
        vessel.advance(crate::Dt::new(vessel.settle() * 6.).unwrap_or_default());
        let mut p = Stepper::new(vec![80.], crate::step!(0.002), Method::Euler);
        p.what = (
            "arterial pressure",
            crate::units::measure::<crate::units::MillimetreMercury>(),
        );
        let mut c = Self {
            vessel,
            p,
            rate: 75.,
            stroke: 70.,
            compliance: COMPLIANCE,
            give: COMPLIANCE,
            elastic: true,
            resistance: 1.,
            last: None,
            acc: (f64::NEG_INFINITY, f64::INFINITY, 0., 0.),
            phase: 0.,
            trace: Tape::new(1200),
        };
        c.measure();
        c
    }
    /// The periphery's resistance from the vessel's own flow: ΔP / Q for one, over how many.
    pub fn measure(&mut self) {
        // Until the vessel's flow has set after a change, the last measure stands.
        if let Some(q) = self.vessel.steady_flow() {
            let one = VESSEL_DP / q * 1e-6 / MMHG;
            self.resistance = one / VESSELS;
        }
    }
    /// What the heart pushes out now, mL/s: a half sine over the emptying share of each beat.
    pub fn inflow(&self, phase: f64) -> f64 {
        if phase < SYSTOLE {
            let period = 60. / self.rate;
            let peak = self.stroke * PI / (2. * SYSTOLE * period);
            peak * (PI * phase / SYSTOLE).sin()
        } else {
            0.
        }
    }
    /// The heart's output, mL/s.
    pub fn output(&self) -> f64 {
        self.stroke * self.rate / 60.
    }
    /// The law: the mean arterial pressure is the output times the resistance.
    pub fn law_mean(&self) -> f64 {
        self.output() * self.resistance
    }
    /// The Windkessel's beat: with arteries of the give as set (C) emptying through R, the
    /// pressure obeys C dP/dt = Q(t) − P/R; its periodic solution is
    /// P(t) = e^(−t/RC) (P₀ + ∫₀ᵗ e^(s/RC) Q(s) ds / C), with P₀ = E J / (C (1 − E)),
    /// E = e^(−T/RC), J the integral over the whole beat. Returns its highest less its lowest
    /// (P₀, as the heart starts to empty), mmHg, from the integral (Simpson's rule).
    pub fn law_pulse(&self) -> f64 {
        let c = self.give;
        let (period, tau) = (60. / self.rate, self.resistance * c);
        let ts = SYSTOLE * period;
        const N: usize = 2000;
        let h = ts / N as f64;
        let f = |t: f64| (t / tau).exp() * self.inflow(t / period);
        // The running integral at each grid point (trapezoids), the whole one by Simpson.
        let mut run = vec![0.; N + 1];
        for k in 1..=N {
            let (a, b) = ((k - 1) as f64 * h, k as f64 * h);
            if let Some(v) = run.get(k - 1).copied()
                && let Some(x) = run.get_mut(k)
            {
                *x = v + 0.5 * h * (f(a) + f(b));
            }
        }
        let j: f64 = (0..=N)
            .map(|k| {
                let w = if k == 0 || k == N {
                    1.
                } else if k % 2 == 1 {
                    4.
                } else {
                    2.
                };
                w * f(k as f64 * h)
            })
            .sum::<f64>()
            * h
            / 3.;
        let e = (-period / tau).exp();
        let p0 = e * j / (c * (1. - e));
        let top = run
            .iter()
            .enumerate()
            .map(|(k, i)| (-(k as f64 * h) / tau).exp() * (p0 + i / c))
            .fold(p0, f64::max);
        top - p0
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        // The vessel at its own pace: its flow sets in about a quarter of a second of ours.
        self.vessel.step(dt * 4.);
        self.measure();
        let period = 60. / self.rate;
        let (r, c) = (self.resistance, self.compliance);
        let mut left = crate::bounded(dt, crate::step!(0.002));
        while left.s() > 1e-12 {
            let h = left.at_most(0.002);
            left -= h;
            let q = self.inflow(self.phase);
            self.p.h = crate::Step::new(h.s()).unwrap_or(self.p.h);
            // The arteries fill with what comes in and empty through the vessels.
            self.p.once(&|_, y, d| {
                if let (Some(p), Some(d)) = (y.first(), d.first_mut()) {
                    *d = (q - p / r) / c;
                }
            });
            let p = self.p.first();
            let a = &mut self.acc;
            a.0 = a.0.max(p);
            a.1 = a.1.min(p);
            a.2 += p * h.s();
            a.3 += h.s();
            self.phase += h.s() / period;
            if self.phase >= 1. {
                self.phase -= 1.;
                self.last = Some((a.0, a.1, a.2 / a.3.max(1e-12)));
                self.acc = (f64::NEG_INFINITY, f64::INFINITY, 0., 0.);
            }
        }
        self.trace.push_timed([self.p.t, self.p.first()]);
    }
}

impl Default for Circulation {
    fn default() -> Self {
        Self::new()
    }
}

impl Model for Circulation {
    fn set(&mut self, values: &[f64]) {
        let r;
        [self.rate, self.stroke, r, self.give] = crate::kit::read(values, HEART_PARAMS);
        self.vessel.set(&[r, VESSEL_DP, VESSEL_ETA]);
        self.compliance = if self.elastic {
            self.give
        } else {
            self.give / 20.
        };
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.elastic = on;
            self.compliance = if on { self.give } else { self.give / 20. };
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        if let Some((hi, lo, mean)) = self.last {
            out.push(
                Observable::new("mean pressure, last beat", mean)
                    .of::<MillimetreMercury>()
                    .against(self.law_mean()),
            );
            out.push(Observable::new("highest (systolic)", hi).of::<MillimetreMercury>());
            out.push(Observable::new("lowest (diastolic)", lo).of::<MillimetreMercury>());
            out.push(
                Observable::new("pulse pressure, last beat", hi - lo)
                    .of::<MillimetreMercury>()
                    .against(self.law_pulse()),
            );
        }
        out.push(Observable::new("heart's output", self.output() * 0.06).of::<LitrePerMinute>());
        out.push(
            Observable::new("resistance, from the vessel", self.resistance)
                .of::<MmHgSecondPerMillilitre>(),
        );
        out.push(
            Observable::new("arteries empty in RC", self.resistance * self.compliance)
                .of::<Second>(),
        );
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The heart: a chamber squeezing while it empties.
        let squeeze = (self.inflow(self.phase) / (self.output() * 4.).max(1e-9)).min(1.) as f32;
        let heart = [0.22f32, 0.5f32];
        stage.disc(heart, 0.1 - 0.025 * squeeze, ink::HOT, 0.85, 0.4 + squeeze);
        stage.ring(heart, 0.11, 0.004, ink::WARM, 0.7, 0.);
        // The aorta, as wide as its pressure stretches it (much less when stiff).
        let p = self.p.first();
        let stretch = if self.elastic { 0.0004 } else { 0.00002 };
        let half = (0.03 + stretch * p).min(0.09) as f32;
        let (a0, a1) = (0.32f32, 0.8f32);
        stage.rect(
            [a0, 0.5 - half],
            [a1, 0.5 + half],
            half,
            ink::HOT,
            0.55,
            0.25,
        );
        // The small vessels side by side, fanning out, with blood moving in them.
        let n = 15;
        let flow = (p / self.resistance.max(1e-9)) as f32;
        let t = self.p.t as f32;
        for k in 0..n {
            let y = 0.18 + 0.64 * k as f32 / (n - 1) as f32;
            let w = (self.vessel.radius.value() * 0.0025) as f32;
            stage.line([a1, 0.5], [1.0, y], w, ink::WARM, 0.5, 0.);
            stage.line([1.0, y], [1.48, y], w, ink::WARM, 0.6, 0.1);
            for j in 0..3 {
                let f =
                    ((j as f32 / 3. + t * flow * 0.004 + k as f32 * 0.13).fract()).clamp(0., 1.);
                stage.disc([1.0 + 0.48 * f, y], 0.006, ink::HOT, 0.9, 0.5);
            }
        }
        stage.tag([0.22, 0.66], "heart", ink::MUTED, Anchor::Middle);
        stage.tag(
            [0.56, 0.4 - half],
            format!("{p} mmHg", p = crate::short(p)),
            ink::INK,
            Anchor::Middle,
        );
        stage.tag([1.24, 0.12], "small vessels", ink::MUTED, Anchor::Middle);
    }
    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let t1 = self.p.t.max(4.);
        let t0 = t1 - 4.;
        let shown: Vec<[f64; 2]> = pts.into_iter().filter(|q| q[0] >= t0).collect();
        let top = shown
            .iter()
            .map(|q| q[1])
            .fold(self.law_mean() * 1.6, f64::max);
        Plot {
            x: Axis::new("time", t0, t1).of::<crate::units::Second>(),
            y: Axis::new("arterial pressure", 0., top).of::<crate::units::MillimetreMercury>(),
            series: vec![
                Series::measured("pressure", Trace::Line, shown, ink::HOT),
                Series::theory(
                    "output × resistance",
                    Trace::Level,
                    vec![[t0, self.law_mean()]],
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.p.restart(vec![0.]);
        self.last = None;
        self.acc = (f64::NEG_INFINITY, f64::INFINITY, 0., 0.);
        self.phase = 0.;
        self.trace.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([1.23, 0.5]), Some([0.57, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("pipe-flow", &self.vessel), ("small-step", &self.p)]
    }
    /// The heart and its arteries in three dimensions: the ventricles drawn in by the share
    /// of the stroke pushed out, the aorta swollen by what its give holds at this pressure,
    /// the small vessels as wide as the model's, the gauge's needle at the arterial pressure
    /// with a gold mark at the law's mean. `D(0)` squeezed, `D(1)` the aorta's radius over
    /// its empty one, `D(2)` and `D(3)` the pressure and the law's mean over
    /// [`GAUGE_FULL`], `D(4)` the vessels' radius, mm, `D(5)` the outflow now over its peak.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "heart",
            View {
                at: [0.3, 0.3, 0.],
                distance: 5.6,
                yaw: 0.12,
                pitch: 0.12,
            },
        );
        let p = self.p.first();
        let peak = self.inflow(SYSTOLE / 2.).max(1e-9);
        s.put(0, self.squeezed(self.phase) as f32);
        s.put(
            1,
            (1. + self.compliance * p.max(0.) / AORTA_DOUBLE).sqrt() as f32,
        );
        s.put(2, (p / GAUGE_FULL) as f32);
        s.put(3, (self.law_mean() / GAUGE_FULL) as f32);
        s.put(4, self.vessel.radius.value() as f32);
        s.put(5, (self.inflow(self.phase) / peak) as f32);
        let g = [1.75f32, 1.15, 0.3];
        let at = |a: f32| {
            let a = (-0.375 + a * 0.75) * std::f32::consts::TAU;
            [g[0] + 0.55 * a.sin(), g[1] + 0.55 * a.cos(), g[2]]
        };
        s.label(at(0.), "0", ink::MUTED);
        s.label(at(0.5), "80", ink::MUTED);
        s.label(at(1.), "160 mmHg", ink::MUTED);
        s.label([-1.35, -1.25, 0.3], "heart", ink::MUTED);
        s.label([-0.6, 2.0, -0.1], "aorta", ink::MUTED);
        s.label([2.35, -1.05, 0.], "small vessels", ink::MUTED);
        s.key(&[
            (format!("pressure {p} mmHg", p = crate::short(p)), ink::HOT),
            (
                format!("law's mean {} mmHg", crate::short(self.law_mean())),
                ink::GOLD,
            ),
        ]);
        s.spots = vec![Some([1.9, -0.4, 0.]), Some([-0.6, 1.75, -0.1])];
        Some(s)
    }
    crate::inside!(vessel, p);
}

/// The pressure at the gauge's full turn, mmHg; the arteries' volume, mL, that doubles the
/// aorta's drawn cross-section.
pub const GAUGE_FULL: f64 = 160.;
pub const AORTA_DOUBLE: f64 = 300.;

impl Circulation {
    /// The share of this beat's stroke pushed out by `phase`: the half sine's integral over
    /// the emptying share; after it, refilled evenly over the rest of the beat.
    pub fn squeezed(&self, phase: f64) -> f64 {
        if phase < SYSTOLE {
            (1. - (PI * phase / SYSTOLE).cos()) / 2.
        } else {
            1. - (phase - SYSTOLE) / (1. - SYSTOLE)
        }
    }
}

pub const CIRCULATION: Lens = Lens {
    scale: Some(-1),
    built_from: &["pipe-flow", "small-step"],
    params: HEART_PARAMS,
    switches: &[Switch::term(
        "elastic arteries",
        &["pulse pressure, last beat"],
    )],
    inside: &[crate::Inside::new("pipe-flow", 0, &["mean pressure, last beat"]).after(40.)],
    poke: Some("Start from empty"),
    ..Lens::new(
        "circulation",
        "A heart pumps into elastic arteries",
        crate::Level::Biology,
        "3B",
        |_| Box::new(Circulation::new()),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pulse_is_the_windkessel_s_and_stiff_arteries_widen_it() {
        let mut c = Circulation::new();
        for _ in 0..1000 {
            c.step(crate::dt!(0.02));
        }
        let (hi, lo, _) = c.last.unwrap_or((0., 0., 0.));
        assert!(
            ((hi - lo) / c.law_pulse() - 1.).abs() < 0.05,
            "{} {}",
            hi - lo,
            c.law_pulse()
        );
        c.switch(0, false);
        for _ in 0..500 {
            c.step(crate::dt!(0.02));
        }
        let (hi, lo, _) = c.last.unwrap_or((0., 0., 0.));
        assert!(
            hi - lo > 2. * c.law_pulse(),
            "{} {}",
            hi - lo,
            c.law_pulse()
        );
    }

    #[test]
    fn the_heart_squeezes_out_its_stroke_and_the_gauge_reads_the_pressure() {
        let mut c = Circulation::new();
        let mut lo = 1f32;
        let mut hi = 0f32;
        for _ in 0..80 {
            c.step(crate::dt!(0.02));
            let s = c.solid().unwrap();
            let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
            assert_eq!(d(2), (c.p.first() / GAUGE_FULL) as f32);
            assert_eq!(d(3), (c.law_mean() / GAUGE_FULL) as f32);
            assert_eq!(d(0), c.squeezed(c.phase) as f32);
            (lo, hi) = (lo.min(d(0)), hi.max(d(0)));
        }
        assert!(lo < 0.05 && hi > 0.95, "{lo} {hi}");
        // The squeeze is the stroke's share pushed out: its integral of the inflow.
        let period = 60. / c.rate;
        let mut pushed = 0.;
        let n = 2000;
        for i in 0..n {
            let ph = (i as f64 + 0.5) / n as f64 * SYSTOLE * 0.6;
            pushed += c.inflow(ph) * period * SYSTOLE * 0.6 / n as f64;
        }
        assert!((pushed / c.stroke - c.squeezed(SYSTOLE * 0.6)).abs() < 1e-3);
    }

    #[test]
    fn the_mean_pressure_is_output_times_resistance_and_narrow_vessels_raise_it_sixteenfold() {
        let mut c = Circulation::new();
        for _ in 0..1500 {
            c.advance(crate::dt!(0.01));
        }
        let (hi, lo, mean) = c.last.unwrap_or((0., 0., 0.));
        assert!(
            (mean / c.law_mean() - 1.).abs() < 0.03,
            "{mean} {}",
            c.law_mean()
        );
        assert!(hi > mean && mean > lo && hi - lo > 20., "{hi} {lo}");
        // The resistance is Poiseuille's: halve the radius, sixteen times as much.
        let r1 = c.resistance;
        c.set(&[70., 70., 0.7]);
        for _ in 0..600 {
            c.advance(crate::dt!(0.01));
        }
        let ratio = c.resistance / r1;
        assert!((ratio / (1f64 / 0.7).powi(4) - 1.).abs() < 0.05, "{ratio}");
        // Stiff arteries: the same mean, a far wider swing.
        let mut s = Circulation::new();
        s.switch(0, false);
        for _ in 0..1500 {
            s.advance(crate::dt!(0.01));
        }
        let (shi, slo, smean) = s.last.unwrap_or((0., 0., 0.));
        assert!((smean / s.law_mean() - 1.).abs() < 0.05);
        assert!(shi - slo > 2. * (hi - lo), "{shi} {slo}");
    }
}
