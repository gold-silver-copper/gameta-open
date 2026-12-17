use crate::Switch;
use crate::bio::action_potential::Spike;
use crate::kit;
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink};

/// A neuron and its synapses: currents from each firing synapse, added into the cell.
#[derive(Clone)]
pub struct Synapses {
    pub cell: Spike,
    pub excite: f64,
    pub inhibit: f64,
    pub gap: f64,
    /// Since the burst began, ms; the synaptic current now.
    pub clock: f64,
    pub e_now: f64,
    pub i_now: f64,
    /// One synapse's depolarisation, sampled every 0.1 ms, and an inhibitory one's.
    pub one_e: Vec<f64>,
    pub one_i: Vec<f64>,
    pub rest: f64,
    pub peak: f64,
    pub last_peak: Option<f64>,
    pub spikes_at: u32,
    pub last_spikes: u32,
    pub trace: Tape,
    /// The lens beneath's threshold and spike top, mV ([`Synapses::all_or_none`]).
    pub threshold: f64,
    pub spike_top: f64,
}

pub const SYN_PARAMS: &[Param] = &[
    Param::new("excitatory synapses", 0., 8., 4.).whole(),
    Param::new("inhibitory synapses", 0., 6., 0.).whole(),
    Param::new("between volleys", 2., 30., 6.).of::<Millisecond>(),
];
/// Each synapse's conductance at its height, mS/cm², the voltage its current drives toward,
/// mV, and how fast it fades, ms.
pub const G_E: f64 = 0.06;
pub const G_I: f64 = 0.12;
pub const E_E: f64 = 0.;
pub const E_I: f64 = -75.;
pub const TAU_E: f64 = 2.;
pub const TAU_I: f64 = 4.;
/// A burst of three volleys every so many ms.
pub const BURST: f64 = 80.;
pub const VOLLEYS: u32 = 3;
pub const RES: f64 = 0.1;

impl Synapses {
    pub fn new(seed: u64) -> Self {
        let mut cell = Spike::new(seed);
        cell.pulsing = false;
        cell.stimulus = 0.;
        let rest = cell.s.first();
        let mut s = Self {
            cell,
            excite: 4.,
            inhibit: 0.,
            gap: 6.,
            clock: 0.,
            e_now: 0.,
            i_now: 0.,
            one_e: Vec::new(),
            one_i: Vec::new(),
            rest,
            peak: rest,
            last_peak: None,
            spikes_at: 0,
            last_spikes: 0,
            trace: Tape::new(700),
            threshold: 0.,
            spike_top: 0.,
        };
        (s.threshold, s.spike_top) = Self::all_or_none();
        s.one_e = s.single(G_E, E_E, TAU_E);
        s.one_i = s.single(G_I, E_I, TAU_I);
        s
    }
    /// One synapse alone, from rest: the voltage's change, every 0.1 ms for a burst.
    pub fn single(&self, g: f64, e: f64, tau: f64) -> Vec<f64> {
        let mut c = self.cell.clone();
        let mut out = Vec::new();
        let mut t = 0.;
        while t < BURST {
            c.external = g * (-t / tau).exp() * (e - c.s.first());
            c.run(crate::dt!(RES));
            out.push(c.s.first() - self.rest);
            t += RES;
        }
        out
    }
    /// The lens beneath's all-or-none: from a fresh patch with its sodium channels (not the
    /// one this lens runs, so no switch is read), the voltage it must be lifted to from
    /// rest to fire, and the top of the spike it then fires, mV.
    pub fn all_or_none() -> (f64, f64) {
        let fresh = || {
            let mut c = Spike::new(1);
            c.pulsing = false;
            c.stimulus = 0.;
            c
        };
        let rest = fresh().s.first();
        let fires = |dv: f64| {
            let mut c = fresh();
            if let Some(v) = c.s.y.first_mut() {
                *v = rest + dv;
            }
            let mut top = f64::MIN;
            for _ in 0..300 {
                c.run(crate::dt!(0.05));
                top = top.max(c.s.first());
            }
            (top > 0.).then_some(top)
        };
        let (mut lo, mut hi) = (0., 60.);
        for _ in 0..30 {
            let mid = 0.5 * (lo + hi);
            if fires(mid).is_some() {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        (rest + hi, fires(hi + 10.).unwrap_or(0.))
    }
    /// The law: the potentials add (superposition) up to the threshold; past it the cell
    /// fires its spike, all or none.
    pub fn law_peak(&self) -> f64 {
        let added = self.added();
        if added >= self.threshold {
            self.spike_top
        } else {
            added
        }
    }
    /// Superposition: the burst's highest voltage if the synapses' effects only added.
    pub fn added(&self) -> f64 {
        let n = self.one_e.len();
        let mut top: f64 = 0.;
        for k in 0..n {
            let mut v = 0.;
            for j in 0..VOLLEYS {
                let lag = (f64::from(j) * self.gap / RES).round() as usize;
                if k >= lag {
                    let e = self.one_e.get(k - lag).copied().unwrap_or(0.);
                    let i = self.one_i.get(k - lag).copied().unwrap_or(0.);
                    v += self.excite * e + self.inhibit * i;
                }
            }
            top = top.max(v);
        }
        self.rest + top
    }
    pub fn advance(&mut self, ms: crate::Dt) {
        let mut left = crate::bounded(ms, crate::step!(RES));
        while left.s() > 1e-9 {
            let h = left.at_most(RES);
            left -= h;
            // Volleys at 0, gap, 2 gap into each burst.
            for j in 0..VOLLEYS {
                let at = f64::from(j) * self.gap;
                if self.clock <= at && self.clock + h.s() > at && at < BURST - 1. {
                    self.e_now += self.excite * G_E;
                    self.i_now += self.inhibit * G_I;
                }
            }
            let v = self.cell.s.first();
            self.cell.external = self.e_now * (E_E - v) + self.i_now * (E_I - v);
            self.cell.run(h);
            self.e_now *= (-h.s() / TAU_E).exp();
            self.i_now *= (-h.s() / TAU_I).exp();
            self.peak = self.peak.max(self.cell.s.first());
            self.clock += h.s();
            if self
                .trace
                .last()
                .is_none_or(|p| self.cell.s.t - p[0] >= 0.1)
            {
                self.trace.push([self.cell.s.t, self.cell.s.first()]);
            }
            if self.clock >= BURST {
                self.clock = 0.;
                self.last_peak = Some(self.peak);
                self.peak = self.cell.s.first();
                self.last_spikes = self.cell_spikes() - self.spikes_at;
                self.spikes_at = self.cell_spikes();
            }
        }
    }
    pub fn cell_spikes(&self) -> u32 {
        self.cell
            .observables()
            .iter()
            .find(|o| o.name() == "spikes")
            .map_or(0, |o| o.value() as u32)
    }
}

impl Model for Synapses {
    fn set(&mut self, values: &[f64]) {
        [self.excite, self.inhibit, self.gap] = crate::kit::read(values, SYN_PARAMS);
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.cell.switch(0, on);
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 30.);
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        if let Some(p) = self.last_peak {
            out.push(
                Observable::new("highest voltage, last burst", p)
                    .of::<Millivolt>()
                    .against(self.law_peak()),
            );
        }
        out.push(Observable::new(
            "spikes, last burst",
            f64::from(self.last_spikes),
        ));
        out.push(Observable::new("voltage", self.cell.s.first()).of::<Millivolt>());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The cell body, its synapses round it lit while their current flows.
        let v = self.cell.s.first();
        let shade = ((v + 90.) / 150.).clamp(0., 1.) as f32;
        stage.disc([0.8, 0.5], 0.12, ink::heat(shade), 0.5, 0.5 + 2. * shade);
        stage.ring([0.8, 0.5], 0.12, 0.004, ink::WARM, 0.9, 0.3);
        let e = (self.e_now / (G_E * 8.)).clamp(0., 1.) as f32;
        let i = (self.i_now / (G_I * 6.)).clamp(0., 1.) as f32;
        for k in 0..self.excite as usize {
            let a = -1.2 + 0.3 * k as f32;
            let tip = [0.8 + 0.13 * a.cos(), 0.5 + 0.13 * a.sin()];
            let far = [0.8 + 0.42 * a.cos(), 0.5 + 0.42 * a.sin()];
            stage.line(far, tip, 0.003, ink::GREEN, 0.7, 0.);
            stage.disc(tip, 0.014, ink::GREEN, 0.4 + 0.6 * e, 2. * e);
        }
        for k in 0..self.inhibit as usize {
            let a = 2.0 + 0.3 * k as f32;
            let tip = [0.8 + 0.13 * a.cos(), 0.5 + 0.13 * a.sin()];
            let far = [0.8 + 0.42 * a.cos(), 0.5 + 0.42 * a.sin()];
            stage.line(far, tip, 0.003, ink::VIOLET, 0.7, 0.);
            stage.disc(tip, 0.014, ink::VIOLET, 0.4 + 0.6 * i, 2. * i);
        }
        // The axon leaving to the right, lit by a spike.
        let fire = ((v + 20.) / 60.).clamp(0., 1.) as f32;
        stage.line(
            [0.92, 0.5],
            [1.5, 0.5],
            0.006,
            ink::WARM,
            0.6 + 0.4 * fire,
            3. * fire,
        );
        stage.tag(
            [0.8, 0.5],
            format!("{v} mV", v = crate::short(v)),
            ink::INK,
            Anchor::Middle,
        );
        kit::note(stage, "green: excitatory synapses; violet: inhibitory");
    }
    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        Plot {
            x: Axis::new("time", t0, self.cell.s.t.max(t0 + 1.)).of::<crate::units::Millisecond>(),
            y: Axis::new("voltage", -100., 60.).of::<crate::units::Millivolt>(),
            series: vec![
                Series::measured("voltage", Trace::Line, pts, ink::WARM),
                Series::theory("if they only added", Trace::Level, vec![[t0, self.added()]]),
                Series::theory("threshold", Trace::Level, vec![[t0, self.threshold]]),
            ],
        }
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("action-potential", &self.cell)]
    }
    /// The neuron in three dimensions: its body lit by its voltage, as many excitatory
    /// endings on its dendrites and inhibitory ones on its body as the model has, each kind
    /// glowing as strongly as its summed current now (over all of that kind at their
    /// height), the axon lit as it fires. `D(0)` mV, `D(1)`, `D(2)` the synapses, `D(3)`,
    /// `D(4)` the currents' shares.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "neuron",
            View {
                at: [0.1, 1.0, 0.],
                distance: 4.0,
                yaw: 0.2,
                pitch: 0.18,
            },
        );
        let v = self.cell.s.first();
        s.put(0, v as f32);
        s.put(1, self.excite as f32);
        s.put(2, self.inhibit as f32);
        s.put(3, (self.e_now / (G_E * 8.)).clamp(0., 1.) as f32);
        s.put(4, (self.i_now / (G_I * 6.)).clamp(0., 1.) as f32);
        s.label(
            [-0.4, 0.75, 0.4],
            format!("{v} mV", v = crate::short(v)),
            ink::INK,
        );
        s.key(&[
            (
                format!("{} excitatory", crate::short(self.excite)),
                ink::GREEN,
            ),
            (
                format!("{} inhibitory", crate::short(self.inhibit)),
                ink::VIOLET,
            ),
        ]);
        s.spots = vec![Some([-0.4, 0.75, 0.])];
        Some(s)
    }
    crate::inside!(cell);
}

pub const SYNAPSES: crate::Lens = crate::Lens {
    scale: Some(-5),
    built_from: &["action-potential"],
    params: SYN_PARAMS,
    switches: &[Switch::part(
        "sodium channels",
        "action-potential",
        &["highest voltage, last burst"],
    )],
    ..crate::Lens::new(
        "synapses",
        "A neuron adds up its synapses",
        crate::Level::Biology,
        "3A",
        |seed| Box::new(Synapses::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn past_the_threshold_the_cell_fires_its_whole_spike_and_without_sodium_it_cannot() {
        let (threshold, top) = Synapses::all_or_none();
        let rest = Spike::new(1).s.first();
        assert!(
            threshold > rest + 2. && threshold < rest + 20.,
            "{threshold}"
        );
        assert!(top > 20. && top < 60., "{top}");
        let mut s = Synapses::new(2);
        s.advance(crate::dt!(BURST * 3.));
        let p = s.last_peak.unwrap_or(f64::NAN);
        assert!(
            s.added() > threshold && (p / s.law_peak() - 1.).abs() < 0.05,
            "{p}"
        );
        s.switch(0, false);
        s.advance(crate::dt!(BURST * 3.));
        let p = s.last_peak.unwrap_or(f64::NAN);
        assert!(p < 0. && s.law_peak() > 20., "{p}");
    }
    #[test]
    fn the_neuron_shows_its_synapses_and_their_currents() {
        let mut n = Synapses::new(2);
        n.set(&[5., 2., 6.]);
        let mut lit = 0f32;
        for _ in 0..200 {
            n.step(crate::dt!(0.01));
            let s = n.solid().unwrap();
            let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
            assert_eq!(d(0), n.cell.s.first() as f32);
            assert_eq!((d(1), d(2)), (5., 2.));
            assert_eq!(d(3), (n.e_now / (G_E * 8.)).clamp(0., 1.) as f32);
            lit = lit.max(d(3));
        }
        assert!(lit > 0.1, "{lit}");
    }
    #[test]
    fn small_potentials_add_and_together_they_fire() {
        let mut s = Synapses::new(2);
        s.set(&[1., 0., 30.]);
        s.advance(crate::dt!(BURST * 2.));
        let p = s.last_peak.unwrap_or(0.);
        assert!((p - s.added()).abs() < 0.5, "{p} {}", s.added());
        assert_eq!(s.last_spikes, 0);
        let mut many = Synapses::new(2);
        many.set(&[4., 0., 3.]);
        many.advance(crate::dt!(BURST * 2.));
        assert!(many.last_spikes >= 1);
        // Inhibition takes it back under threshold.
        let mut held = Synapses::new(2);
        held.set(&[4., 6., 3.]);
        held.advance(crate::dt!(BURST * 2.));
        assert_eq!(held.last_spikes, 0);
    }
}
