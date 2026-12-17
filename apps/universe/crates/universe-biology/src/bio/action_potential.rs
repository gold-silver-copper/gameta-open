use super::membrane_potential::{K_IN, KELVIN, Membrane, NA_IN, NA_OUT};
use crate::Switch;
use crate::chem::nernst::{K_CHANNEL, NA_CHANNEL};
use crate::math::{Method, Stepper};
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink};

/// The opening and closing rates of the m, h and n gates at `v` mV, 1/ms (Hodgkin and
/// Huxley, 1952, with rest at −65 mV).
pub fn rates(v: f64) -> [f64; 6] {
    let am = if (v + 40.).abs() < 1e-6 {
        1.
    } else {
        0.1 * (v + 40.) / (1. - (-(v + 40.) / 10.).exp())
    };
    let bm = 4. * (-(v + 65.) / 18.).exp();
    let ah = 0.07 * (-(v + 65.) / 20.).exp();
    let bh = 1. / (1. + (-(v + 35.) / 10.).exp());
    let an = if (v + 55.).abs() < 1e-6 {
        0.1
    } else {
        0.01 * (v + 55.) / (1. - (-(v + 55.) / 10.).exp())
    };
    let bn = 0.125 * (-(v + 65.) / 80.).exp();
    [am, bm, ah, bh, an, bn]
}

/// A patch of nerve membrane: its voltage and three gates stepped in time; the reversal
/// potentials from the ions of the resting membrane beneath it.
#[derive(Clone)]
pub struct Spike {
    pub s: Stepper,
    pub rest: Membrane,
    pub e_k: f64,
    pub e_na: f64,
    pub stimulus: f64,
    pub sodium: bool,
    pub potassium: bool,
    /// Current from outside (synapses), µA/cm², and whether the timed pulses come.
    pub external: f64,
    pub pulsing: bool,
    /// ms since the last pulse; when it ends.
    pub since: f64,
    pub pulse: f64,
    pub peak: f64,
    pub last_peak: Option<f64>,
    pub spikes: u32,
    /// The timed pulses delivered.
    pub pulses: u32,
    /// Whether the reversal potentials come from the resting membrane's gradients; without
    /// them each ion is as concentrated on both sides and its E is zero.
    pub gradients: bool,
    pub trace: Tape,
}

pub const SPIKE_PARAMS: &[Param] = &[
    Param::new("stimulus", 0., 40., 20.).of::<MicroamperePerSquareCentimetre>(),
    Param::new("K⁺ outside", 2., 20., 5.).of::<Millimolar>(),
];
pub const G_NA: f64 = 120.;
pub const G_K: f64 = 36.;
pub const G_L: f64 = 0.3;
pub const E_L: f64 = -54.387;
/// A pulse this often, ms, lasting so long.
pub const EVERY: f64 = 20.;
const PULSE: f64 = 0.5;

impl Spike {
    pub fn new(seed: u64) -> Self {
        let mut s = Self {
            s: Stepper::new(
                vec![-65., 0.05, 0.6, 0.32],
                crate::step!(0.01),
                Method::Euler,
            ),
            rest: Membrane::new(seed),
            e_k: -77.,
            e_na: 50.,
            stimulus: 20.,
            sodium: true,
            potassium: true,
            external: 0.,
            pulsing: true,
            since: 0.,
            pulse: 0.,
            peak: -100.,
            last_peak: None,
            spikes: 0,
            pulses: 0,
            gradients: true,
            trace: Tape::new(600),
        };
        s.s.what = (
            "voltage",
            crate::units::measure::<crate::units::Millivolt>(),
        );
        s.reversal();
        s.settle();
        s
    }
    /// E for each ion from the resting membrane's counts, mV.
    pub fn reversal(&mut self) {
        (self.e_k, self.e_na) = if self.gradients {
            (
                self.rest.k.ion.nernst(KELVIN) * 1000.,
                self.rest.na.ion.nernst(KELVIN) * 1000.,
            )
        } else {
            (0., 0.)
        };
    }
    /// The pulses each should have fired a spike by now: all but one still rising.
    pub fn answered(&self) -> u32 {
        if self.since > 5. {
            self.pulses
        } else {
            self.pulses.saturating_sub(1)
        }
    }
    pub fn conductances(&self, y: &[f64]) -> (f64, f64) {
        let (m, h, n) = (
            y.get(1).copied().unwrap_or(0.),
            y.get(2).copied().unwrap_or(0.),
            y.get(3).copied().unwrap_or(0.),
        );
        let gna = if self.sodium {
            G_NA * m.powi(3) * h
        } else {
            0.
        };
        let gk = if self.potassium { G_K * n.powi(4) } else { 0. };
        (gna, gk)
    }
    /// Let the patch sit with no stimulus until it rests.
    pub fn settle(&mut self) {
        let keep = self.stimulus;
        self.stimulus = 0.;
        self.since = 0.;
        // The pulses while it settles carry no current: they are not counted.
        let pulses = self.pulses;
        self.run(crate::dt!(60.));
        self.pulses = pulses;
        self.stimulus = keep;
        self.since = EVERY - 5.;
        self.trace.clear();
        self.s.restart(self.s.y.clone());
    }
    /// The chord law: at rest, the voltage where the three currents cancel.
    pub fn chord(&self) -> f64 {
        self.chord_at(self.e_na, self.e_k)
    }
    fn chord_at(&self, e_na: f64, e_k: f64) -> f64 {
        let (gna, gk) = self.conductances(&self.s.y);
        (gna * e_na + gk * e_k + G_L * E_L) / (gna + gk + G_L)
    }
    /// The chord law with each E from the concentrations the resting membrane is filled
    /// with (Nernst), whatever the patch's own E are.
    pub fn chord_filled(&self) -> f64 {
        let e = |inside: f64, outside: f64| {
            crate::phys::law::nernst(
                1.,
                Q::<Kelvin>::new(KELVIN),
                Q::<Millimolar>::new(outside),
                Q::new(inside),
            )
            .to::<Millivolt>()
            .value()
        };
        self.chord_at(e(NA_IN, NA_OUT), e(K_IN, self.rest.k_out))
    }
    pub fn run(&mut self, ms: crate::Dt) {
        let (gna_max, gk_max) = (
            if self.sodium { G_NA } else { 0. },
            if self.potassium { G_K } else { 0. },
        );
        let (ena, ek) = (self.e_na, self.e_k);
        let mut left = crate::bounded(ms, self.s.h);
        while left.s() > 1e-9 {
            let h = left.at_most(self.s.h.s());
            left -= h;
            self.since += h.s();
            if self.pulsing && self.since >= EVERY {
                self.since = 0.;
                self.pulse = PULSE;
                self.pulses += 1;
                if let Some(p) = (self.peak > -100.).then_some(self.peak) {
                    self.last_peak = Some(p);
                }
                self.peak = -100.;
            }
            let i = self.external + if self.pulse > 0. { self.stimulus } else { 0. };
            self.pulse -= h.s();
            let before = self.s.first();
            self.s.once(&|_, y, d| {
                if let ([v, m, hh, n], [dv, dm, dh, dn]) = (y, d) {
                    let r = rates(*v);
                    let ina = gna_max * m.powi(3) * hh * (v - ena);
                    let ik = gk_max * n.powi(4) * (v - ek);
                    *dv = i - ina - ik - G_L * (v - E_L);
                    *dm = r[0] * (1. - m) - r[1] * m;
                    *dh = r[2] * (1. - hh) - r[3] * hh;
                    *dn = r[4] * (1. - n) - r[5] * n;
                }
            });
            let v = self.s.first();
            self.peak = self.peak.max(v);
            if before < 0. && v >= 0. {
                self.spikes += 1;
            }
            if self.trace.last().is_none_or(|p| self.s.t - p[0] >= 0.1) {
                self.trace.push([self.s.t, v]);
            }
        }
    }
}

impl Model for Spike {
    fn set(&mut self, values: &[f64]) {
        let [i, ko] = crate::kit::read(values, SPIKE_PARAMS);
        self.stimulus = i;
        if ko != self.rest.k_out {
            self.rest.set(&[ko, self.rest.ratio]);
            self.reversal();
            self.settle();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 => self.sodium = on,
            1 => self.potassium = on,
            2 if on != self.gradients => {
                self.gradients = on;
                self.reversal();
            }
            _ => {}
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.run(dt.at_most(0.1) * 6.);
        self.rest.step(dt);
        // Hold the reversal potentials steady: the resting membrane's counts barely move.
    }
    fn observables(&self) -> Vec<Observable> {
        let resting = self.since > 12.;
        let mut out = vec![Observable::new("voltage", self.s.first()).of::<Millivolt>()];
        if resting && let Some(o) = out.first_mut() {
            *o = o.against(self.chord_filled());
        }
        if let Some(p) = self.last_peak {
            out.push(Observable::new("last peak", p).of::<Millivolt>());
        }
        out.push(Observable::new("E for Na⁺", self.e_na).of::<Millivolt>());
        out.push(Observable::new("E for K⁺", self.e_k).of::<Millivolt>());
        out.push(Observable::new("spikes", f64::from(self.spikes)));
        // All or none: each pulse over the threshold fires one spike.
        if self.pulsing && self.stimulus > 0. && self.answered() > 0 {
            out.push(
                Observable::new("spikes, one a pulse", f64::from(self.spikes))
                    .against(f64::from(self.answered())),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The membrane as a strip of channels: sodium lit by m³h, potassium by n⁴.
        let (gna, gk) = self.conductances(&self.s.y);
        let (fna, fk) = ((gna / G_NA) as f32, (gk / G_K) as f32);
        let v = self.s.first();
        let shade = ((v + 90.) / 150.).clamp(0., 1.) as f32;
        stage.rect(
            [0.1, 0.42],
            [1.5, 0.58],
            0.03,
            ink::heat(shade),
            0.35,
            0.4 + shade,
        );
        for k in 0..24 {
            let x = 0.14 + 1.32 * k as f32 / 23.;
            let sodium = k % 2 == 0;
            let open = if sodium { fna } else { fk };
            let c = if sodium { ink::WARM } else { ink::GREEN };
            let w = 0.004 + 0.012 * open.min(1.);
            stage.line([x - w, 0.36], [x - w, 0.64], 0.004, c, 0.9, 0.2);
            stage.line([x + w, 0.36], [x + w, 0.64], 0.004, c, 0.9, 0.2);
            if open > 0.05 {
                stage.disc(
                    [x, if sodium { 0.38 } else { 0.62 }],
                    0.006,
                    c,
                    open.min(1.),
                    1.5 * open,
                );
            }
        }
        stage.tag(
            [0.1, 0.3],
            format!("{v} mV", v = crate::short(v)),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [0.1, 0.75],
            "orange: sodium channels, open as m³h; green: potassium, as n⁴",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.s.t.max(t0 + 1.);
        Plot {
            x: Axis::new("time", t0, t1).of::<crate::units::Millisecond>(),
            y: Axis::new("voltage", -100., 70.).of::<crate::units::Millivolt>(),
            series: vec![
                Series::measured("voltage", Trace::Line, pts, ink::WARM),
                Series::theory("E Na⁺", Trace::Level, vec![[t0, self.e_na]]),
                Series::theory("E K⁺", Trace::Level, vec![[t0, self.e_k]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.since = EVERY;
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.5]), None]
    }
    /// The membrane beneath in three dimensions with its channels opening as the gates say:
    /// the Na⁺ channel open m³h, the K⁺ channel n⁴ (`D(7)`, `D(8)`), the charge on the faces
    /// from this voltage; no pump (it is not part of these gates).
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = self.rest.solid()?;
        let (gna, gk) = self.conductances(&self.s.y);
        let (na, k) = (gna / G_NA, gk / G_K);
        let v = self.s.first();
        s.put(4, v as f32);
        s.put(5, crate::chem::nernst::marks(v / 1000.));
        s.put(6, 0.);
        s.put(7, na as f32);
        s.put(8, k as f32);
        s.labels.clear();
        let at = |xz: [f32; 2]| [xz[0], 0.45, xz[1]];
        s.label(
            at(K_CHANNEL),
            format!("K⁺ channel, open {k}", k = crate::short(k)),
            ink::GREEN,
        );
        s.label(
            at(NA_CHANNEL),
            format!("Na⁺ channel, open {na}", na = crate::short(na)),
            ink::WARM,
        );
        s.flat.tags.retain(|t| !t.text.starts_with("voltage"));
        s.flat.tag(
            [1.54, 0.84],
            format!("voltage inside {v} mV", v = crate::short(v)),
            ink::INK,
            Anchor::End,
        );
        s.spots = vec![Some([0., -0.9, 0.]), None];
        Some(s)
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("membrane-potential", &self.rest), ("small-step", &self.s)]
    }
}

pub const SPIKE: crate::Lens = crate::Lens {
    scale: Some(-6),
    built_from: &["membrane-potential", "small-step"],
    formula: Some("hodgkin-huxley"),
    params: SPIKE_PARAMS,
    // Judged over 360 ms, eighteen pulses.
    switches: &[
        Switch::term("sodium channels", &["spikes, one a pulse"]).after(60.),
        Switch::term("potassium channels", &["spikes, one a pulse"]).after(60.),
        Switch::part("the ions' gradients", "membrane-potential", &["voltage"]).after(60.),
    ],
    poke: Some("Stimulate now"),
    ..crate::Lens::new(
        "action-potential",
        "An action potential",
        crate::Level::Biology,
        "3A",
        |seed| Box::new(Spike::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A7: a run of any time takes at most the 100,000 steps a frame's ticks take, the rest let
    /// go.
    #[test]
    fn a_run_takes_at_most_its_bounded_steps() {
        let mut s = Spike::new(2);
        let h = s.s.h.s();
        s.run(crate::Dt::new(200_000. * h).unwrap_or_default());
        assert!(s.s.t <= 100_000. * h * (1. + 1e-9), "{}", s.s.t);
    }
    #[test]
    fn a_pulse_fires_a_spike_toward_e_na_and_none_without_sodium_channels() {
        let mut s = Spike::new(2);
        s.run(crate::dt!(60.));
        assert!(s.spikes >= 2, "{}", s.spikes);
        let peak = s.last_peak.unwrap_or(-100.);
        assert!(peak > 20. && peak < s.e_na, "{peak}");
        let mut none = Spike::new(2);
        none.switch(0, false);
        none.run(crate::dt!(60.));
        assert_eq!(none.spikes, 0);
        // Too weak a pulse: no spike (all or none).
        let mut weak = Spike::new(2);
        weak.stimulus = 2.;
        weak.run(crate::dt!(60.));
        assert_eq!(weak.spikes, 0);
    }

    #[test]
    fn the_scene_opens_the_channels_as_the_gates_say() {
        let mut sp = Spike::new(3);
        let mut widest = [0f32; 2];
        for _ in 0..400 {
            sp.step(crate::dt!(0.02));
            let s = sp.solid().unwrap();
            let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
            let y = &sp.s.y;
            let (m, h, n) = (y[1], y[2], y[3]);
            assert!((f64::from(d(7)) - m.powi(3) * h).abs() < 1e-5);
            assert!((f64::from(d(8)) - n.powi(4)).abs() < 1e-5);
            assert!((f64::from(d(4)) - sp.s.first()).abs() < 1e-3);
            widest = [widest[0].max(d(7)), widest[1].max(d(8))];
        }
        // A spike opens the sodium channel far wider than rest does.
        assert!(
            sp.spikes >= 1 && widest[0] > 0.3,
            "{} {widest:?}",
            sp.spikes
        );
        sp.switch(0, false);
        assert_eq!(sp.solid().unwrap().data.get(7).copied(), Some(0.));
    }
}
