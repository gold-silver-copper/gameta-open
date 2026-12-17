//! More biology on what is beneath it: two pulses too close for a nerve, a muscle's
//! twitches adding up, one gene crossed, two genes on one chromosome, a protein folding,
//! a cell too big for its surface, a breath drawn, cells dividing with miscopies.

use crate::bio::{action_potential::Spike, synapses::Synapses};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
};

/// A short pulse into a patch of nerve, µA/cm², and how long it lasts, ms.
pub const PULSE: f64 = 20.;
pub const PULSE_FOR: f64 = 0.5;

/// Two pulses into one patch of nerve, the second soon after the first.
#[derive(Clone)]
pub struct Refractory {
    pub cell: Spike,
    pub gap: f64,
    pub strength: f64,
    /// ms into this pair of pulses.
    pub t: f64,
    pub spikes: u32,
    pub above: bool,
    pub first: f64,
    pub second: f64,
    pub ready: f64,
    /// The last pair: spikes fired, the first's peak, what the voltage reached after the
    /// second pulse, and the share of sodium gates ready when it came.
    pub last: Option<(u32, f64, f64, f64)>,
    pub trace: Vec<[f64; 3]>,
    pub tried: Vec<[f64; 2]>,
    /// The lens beneath's all-or-none spike top, mV, from a fresh patch
    /// ([`Synapses::all_or_none`]), so no switch is read.
    pub top: f64,
}

pub const REFR_PARAMS: &[Param] = &[
    Param::new("second pulse after", 1., 25., 12.).of::<Millisecond>(),
    Param::new("second pulse, times the first", 1., 6., 1.),
];
pub const PAIR_EVERY: f64 = 45.;
pub const FIRST_AT: f64 = 5.;

impl Refractory {
    pub fn new(seed: u64) -> Self {
        let mut cell = Spike::new(seed);
        cell.pulsing = false;
        cell.stimulus = 0.;
        Self {
            cell,
            gap: 12.,
            strength: 1.,
            t: 0.,
            spikes: 0,
            above: false,
            first: -100.,
            second: -100.,
            ready: 0.,
            last: None,
            trace: Vec::new(),
            tried: Vec::new(),
            top: Synapses::all_or_none().1,
        }
    }
    pub fn gate(&self) -> f64 {
        self.cell.s.y.get(2).copied().unwrap_or(0.)
    }
    /// Run `ms` of the patch's time.
    pub fn advance(&mut self, ms: crate::Dt) {
        let mut left = crate::bounded(ms, crate::step!(0.05));
        while left.s() > 1e-9 {
            let h = left.at_most(0.05);
            left -= h;
            let at = self.t;
            let second_at = FIRST_AT + self.gap;
            let mut current = 0.;
            if (FIRST_AT..FIRST_AT + PULSE_FOR).contains(&at) {
                current += PULSE;
            }
            if (second_at..second_at + PULSE_FOR).contains(&at) {
                current += PULSE * self.strength;
            }
            if at < second_at && at + h.s() >= second_at {
                self.ready = self.gate();
            }
            self.cell.external = current;
            self.cell.run(h);
            self.t += h.s();
            let v = self.cell.s.first();
            if v >= 0. && !self.above {
                self.spikes += 1;
            }
            self.above = v >= 0.;
            if self.t < second_at {
                self.first = self.first.max(v);
            } else if self.t > second_at + PULSE_FOR + 0.2 || self.spikes >= 2 {
                self.second = self.second.max(v);
            }
            if self.trace.last().is_none_or(|p| self.t - p[0] >= 0.15) {
                self.trace.push([self.t, v, self.gate()]);
            }
            if self.t >= PAIR_EVERY {
                self.last = Some((self.spikes, self.first, self.second, self.ready));
                let g = self.gap;
                crate::kit::keep(&mut self.tried, [g, self.second], 0.3);
                self.again();
            }
        }
    }
    pub fn again(&mut self) {
        (self.t, self.spikes, self.above) = (0., 0, false);
        (self.first, self.second) = (-100., -100.);
        self.trace.clear();
    }
}

impl Model for Refractory {
    fn set(&mut self, values: &[f64]) {
        let [gap, strength] = crate::kit::read(values, REFR_PARAMS);
        if strength != self.strength {
            self.tried.clear();
        }
        (self.gap, self.strength) = (gap, strength);
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.cell.sodium {
            self.cell.sodium = on;
            self.last = None;
            self.tried.clear();
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // Twelve milliseconds a second.
        self.advance(dt.at_most(0.1) * 12.);
    }
    fn observables(&self) -> Vec<Observable> {
        match self.last {
            Some((spikes, first, second, ready)) => vec![
                Observable::new("impulses from the two pulses", f64::from(spikes)),
                if spikes >= 2 {
                    Observable::new("second impulse's peak", second)
                        .of::<Millivolt>()
                        .against(first)
                } else {
                    Observable::new("reached after the second pulse", second).of::<Millivolt>()
                },
                // All or none: a pulse past the threshold fires the patch's whole spike.
                Observable::new("first impulse's peak", first)
                    .of::<Millivolt>()
                    .against(self.top),
                Observable::new("sodium gates ready at the second pulse", ready).word("share"),
            ],
            None => vec![
                Observable::new("voltage", self.cell.s.first()).of::<Millivolt>(),
                Observable::new("sodium gates ready", self.gate()).word("share"),
            ],
        }
    }
    fn draw(&self, stage: &mut Stage) {
        // 0 mV at 0.62, 4.2 thousandths of the stage a millivolt.
        let f =
            crate::kit::Frame::in_box([0.12, 0.41], [1.48, 1.04], (0., PAIR_EVERY), (-100., 50.));
        let at = |t: f64, v: f64| f.at([t, v]);
        stage.line(at(0., 0.), at(PAIR_EVERY, 0.), 0.001, ink::WALL, 1., 0.);
        stage.tag([0.1, 0.62], "0 mV", ink::DIM, Anchor::End);
        let v: Vec<[f32; 2]> = self.trace.iter().map(|p| at(p[0], p[1])).collect();
        let ready: Vec<[f32; 2]> = self
            .trace
            .iter()
            .map(|p| [at(p[0], 0.)[0], 0.3 - 0.18 * p[2] as f32])
            .collect();
        stage.path(&ready, 0.002, ink::GOLD, 0.7, 0.2);
        stage.path(&v, 0.003, ink::WARM, 1., 0.6);
        // The two pulses, as tall as they are strong.
        for (t, k) in [(FIRST_AT, 1.), (FIRST_AT + self.gap, self.strength)] {
            let x = at(t, 0.)[0];
            stage.rect(
                [x, 0.94 - 0.02 * k as f32],
                [x + 0.012, 0.94],
                0.002,
                ink::COOL,
                1.,
                0.5,
            );
        }
        stage.tag(
            [0.12, 0.08],
            "gold: the share of sodium gates ready",
            ink::GOLD,
            Anchor::Start,
        );
        stage.tag([0.12, 0.98], "the two pulses", ink::COOL, Anchor::Start);
    }
    fn plot(&self) -> Plot {
        let mut pts = self.tried.clone();
        pts.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let first = self.last.map_or(40., |l| l.1);
        Plot {
            x: Axis::new("second pulse after", 0., 26.).of::<crate::units::Millisecond>(),
            y: Axis::new("reached after the second pulse", -80., 60.)
                .of::<crate::units::Millivolt>(),
            series: vec![
                Series::measured("pairs tried", Trace::Dots, pts, ink::WARM),
                Series::theory("the first impulse's peak", Trace::Level, vec![[0., first]]),
            ],
        }
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.12 + 1.36 * (self.t / PAIR_EVERY) as f32, 0.62])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("action-potential", &self.cell)]
    }
    /// The patch's Na⁺ channel close, seen from inside the cell: its pore open as m³h and
    /// its inactivation gate swung up into it as the share of h gates shut (`D(11)`, 1 − h,
    /// shown where `D(12)` is 1); the K⁺ channel and the membrane as the action potential
    /// draws them, the ions inside under the Na⁺ channel cut away.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = self.cell.solid()?;
        let h = self.cell.s.y.get(2).copied().unwrap_or(0.);
        s.put(11, (1. - h) as f32);
        s.put(12, 1.);
        let [x, z] = crate::chem::nernst::NA_CHANNEL;
        s.view = crate::solid::View {
            at: [x, -0.4, z],
            distance: 2.8,
            yaw: 0.55,
            pitch: -0.85,
        };
        s.spots = vec![Some([x, -0.3, z])];
        s.label(
            [x + 0.35, -0.95, z + 0.1],
            format!("Na⁺ gates ready {h}", h = crate::short(h)),
            ink::GOLD,
        );
        Some(s)
    }
    crate::inside!(cell);
}

pub const REFRACTORY: Lens = Lens {
    scale: Some(-6),
    built_from: &["action-potential"],
    formula: Some("hodgkin-huxley"),
    params: REFR_PARAMS,
    switches: &[Switch::part(
        "sodium channels",
        "action-potential",
        &["first impulse's peak"],
    )],
    ..Lens::new(
        "refractory",
        "Two pulses too close",
        Level::Biology,
        "3A",
        |seed| Box::new(Refractory::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_shuts_the_sodium_channel_as_its_h_gates_close() {
        let mut r = Refractory::new(3);
        let mut seen = (1f32, 0f32);
        for _ in 0..200 {
            r.step(crate::dt!(0.02));
            let s = r.solid().unwrap();
            let h = r.cell.s.y.get(2).copied().unwrap_or(0.);
            let shut = s.data.get(11).copied().unwrap_or(-1.);
            assert!((f64::from(shut) - (1. - h)).abs() < 1e-6);
            assert_eq!(s.data.get(12).copied(), Some(1.));
            seen = (seen.0.min(shut), seen.1.max(shut));
        }
        // A spike shuts most of them, and rest opens them again.
        assert!(seen.1 > 0.6 && seen.0 < 0.5, "{seen:?}");
    }

    #[test]
    fn a_second_pulse_too_soon_fires_nothing_and_later_fires_a_full_impulse() {
        let pair = |gap: f64, strength: f64| {
            let mut r = Refractory::new(3);
            r.set(&[gap, strength]);
            r.advance(crate::dt!(PAIR_EVERY + 1.));
            r.last.unwrap_or((0, 0., 0., 0.))
        };
        // Too soon: nothing, however strong.
        assert_eq!(pair(2., 1.).0, 1);
        assert_eq!(pair(2., 6.).0, 1);
        // Late: a second impulse nearly as tall as the first.
        let (spikes, first, second, ready) = pair(24., 1.);
        assert_eq!(spikes, 2);
        assert!((second - first).abs() < 8., "{first} {second}");
        assert!(ready > 0.4);
        // Between: a gap where only a stronger pulse fires.
        let needs_more =
            (3..20).any(|g| pair(f64::from(g), 1.).0 == 1 && pair(f64::from(g), 6.).0 == 2);
        assert!(needs_more);
        // The first impulse is the patch's whole spike, all or none.
        let (_, first, _, _) = pair(12., 1.);
        assert!(
            (first / Synapses::all_or_none().1 - 1.).abs() < 0.05,
            "{first}"
        );
        // Without sodium channels, no impulse at all.
        let mut dead = Refractory::new(3);
        dead.switch(0, false);
        dead.advance(crate::dt!(PAIR_EVERY + 1.));
        assert_eq!(dead.last.map(|l| l.0), Some(0));
        assert!(dead.last.is_some_and(|l| l.1 < 0.));
    }
}
