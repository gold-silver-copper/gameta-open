//! A nerve impulse travelling: the action potential's very patch of membrane fires at one
//! end of an axon, and the axon is a row of such patches (the same gates, the same reversal
//! potentials), each pulled by its neighbours' voltage through the axon's inside. The
//! impulse that runs along it is measured against the speed Hodgkin and Huxley's cable
//! calculation gives: θ = √(K a / (2 Rᵢ C)), growing as the square root of the radius.

use crate::Switch;
use crate::bio::action_potential::{E_L, G_K, G_L, G_NA, Spike, rates};
use crate::units::*;
use crate::{Anchor, Axis, Lens, Model, Observable, Param, Plot, Series, Stage, Trace, ink, value};

#[derive(Clone)]
pub struct Axon {
    /// The patch that fires, at the near end.
    pub patch: Spike,
    /// Each piece of the axon: voltage, mV, and its m, h and n gates.
    pub v: Vec<f64>,
    pub gates: Vec<[f64; 3]>,
    /// Radius, µm.
    pub radius: f64,
    pub sodium: bool,
    /// When the impulse reached each piece, ms (this impulse).
    pub arrived: Vec<Option<f64>>,
    pub time: f64,
    /// The last impulse's speed between a quarter and three quarters of the way, m/s; 0 when
    /// the patch fired and nothing reached three quarters of the way in thrice the law's time.
    pub speed: Option<f64>,
    /// When the patch last rose through 0 mV, ms.
    pub fired: Option<f64>,
}

const AXON_PARAMS: &[Param] = &[Param::new("radius", 60., 500., 238.).of::<Micrometre>()];
const PIECES: usize = 120;
/// Each piece's length, cm; the inside's resistivity, Ω cm; the membrane's capacitance, µF/cm².
const DX: f64 = 0.05;
const RI: f64 = 35.4;
const CM: f64 = 1.;
/// Hodgkin and Huxley's constant for the speed, 1/ms.
const K_HH: f64 = 10.47;
/// Milliseconds a second of the viewer's time; a step, ms.
const PACE: f64 = 4.;
const H: f64 = 0.002;
/// The gates' quickening at 18.5 °C, where Hodgkin and Huxley computed the speed (their Q10
/// of 3 from the 6.3 °C of the rates).
fn quicken() -> f64 {
    3f64.powf((18.5 - 6.3) / 10.)
}

impl Axon {
    pub fn new(seed: u64) -> Self {
        let patch = Spike::new(seed);
        let rest = patch.s.first();
        // Each gate where it settles at rest.
        let r = rates(rest);
        let still = |a: f64, b: f64| a / (a + b).max(1e-12);
        let gates = [still(r[0], r[1]), still(r[2], r[3]), still(r[4], r[5])];
        Self {
            patch,
            v: vec![rest; PIECES],
            gates: vec![gates; PIECES],
            radius: 238.,
            sodium: true,
            arrived: vec![None; PIECES],
            time: 0.,
            speed: None,
            fired: None,
        }
    }
    /// The pull between neighbours, 1/ms: a / (2 Rᵢ dx² C).
    fn coupling(&self) -> f64 {
        self.radius * 1e-4 / (2. * RI * DX * DX * CM) * 1e3
    }
    /// The law's speed, m/s (cm/ms × 10).
    pub fn law(&self) -> f64 {
        (K_HH * self.radius * 1e-4 / (2. * RI * CM) * 1e3).sqrt() * 10.
    }
    pub fn run(&mut self, ms: crate::Dt) {
        let k = self.coupling();
        let (ena, ek) = (self.patch.e_na, self.patch.e_k);
        let gna = if self.sodium { G_NA } else { 0. };
        let q = quicken();
        // Steps short enough for the pull between pieces to stay steady.
        let Some(step) = crate::Step::new(H.min(0.4 / k.max(1e-9))) else {
            return;
        };
        for h in crate::ticks(ms, step) {
            let before = self.patch.s.first();
            self.patch.run(h);
            let p = self.patch.s.first();
            if before < 0. && p >= 0. {
                self.fired = Some(self.time);
            }
            let old = self.v.clone();
            for i in 0..PIECES {
                let v = old.get(i).copied().unwrap_or(-65.);
                let left_v = if i == 0 {
                    p
                } else {
                    old.get(i - 1).copied().unwrap_or(v)
                };
                let right_v = old.get(i + 1).copied().unwrap_or(v);
                let Some(g) = self.gates.get_mut(i) else {
                    continue;
                };
                let [m, hh, n] = *g;
                let r = rates(v).map(|x| x * q);
                let ion =
                    gna * m.powi(3) * hh * (v - ena) + G_K * n.powi(4) * (v - ek) + G_L * (v - E_L);
                let dv = k * (left_v - 2. * v + right_v) - ion / CM;
                g[0] = m + h.s() * (r[0] * (1. - m) - r[1] * m);
                g[1] = hh + h.s() * (r[2] * (1. - hh) - r[3] * hh);
                g[2] = n + h.s() * (r[4] * (1. - n) - r[5] * n);
                if let Some(slot) = self.v.get_mut(i) {
                    *slot = v + h.s() * dv;
                }
                // Each piece's latest rise through 0 mV.
                if v < 0.
                    && v + h.s() * dv >= 0.
                    && let Some(a) = self.arrived.get_mut(i)
                {
                    *a = Some(self.time);
                }
            }
            self.time += h.s();
            let (q1, q3) = (PIECES / 4, 3 * PIECES / 4);
            if let (Some(Some(t1)), Some(Some(t3))) = (self.arrived.get(q1), self.arrived.get(q3))
                && t3 > t1
                && t3 - t1 < 10.
            {
                self.speed = Some((q3 - q1) as f64 * DX / (t3 - t1) * 10.);
            }
            // An impulse that never got there: the patch fired, and three times the law's
            // time to three quarters of the way has passed with no arrival since.
            let wait = 3. * q3 as f64 * DX / (self.law() / 10.);
            if let Some(tf) = self.fired
                && self.time - tf > wait
                && self
                    .arrived
                    .get(q3)
                    .copied()
                    .flatten()
                    .is_none_or(|t3| t3 < tf)
            {
                self.speed = Some(0.);
            }
        }
    }
}

impl Model for Axon {
    fn set(&mut self, values: &[f64]) {
        let r = value(values, AXON_PARAMS, 0);
        if r != self.radius {
            self.radius = r;
            self.speed = None;
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.sodium {
            self.sodium = on;
            self.speed = None;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // Slow motion while an impulse is on its way; quickly through the quiet between.
        let busy = self.patch.s.first() > -50. || self.v.iter().any(|v| *v > -50.);
        self.run(dt.at_most(0.1) * if busy { PACE / 5. } else { PACE * 2. });
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        if let Some(s) = self.speed {
            out.push(
                Observable::new("speed of the impulse", s)
                    .of::<MetrePerSecond>()
                    .against(self.law()),
            );
        }
        out.push(
            Observable::new("at the far end", self.v.last().copied().unwrap_or(0.))
                .of::<Millivolt>(),
        );
        out.push(Observable::new("the patch", self.patch.s.first()).of::<Millivolt>());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The axon as a tube, each piece coloured by its voltage; the patch at the left.
        let (x0, x1, y) = (0.2f32, 1.5f32, 0.62f32);
        let w = (x1 - x0) / PIECES as f32;
        let thick = (0.02 + 0.06 * (self.radius / 500.)) as f32;
        let heat = |v: f64| ink::heat(((v + 80.) / 130.) as f32);
        let p = self.patch.s.first();
        stage.disc([0.12, y], 0.05, heat(p), 0.95, 0.5);
        for (i, v) in self.v.iter().enumerate() {
            let a = x0 + i as f32 * w;
            stage.rect(
                [a, y - thick],
                [a + w * 0.92, y + thick],
                0.003,
                heat(*v),
                0.9,
                0.3,
            );
        }
        // The voltage along it, as a line above.
        let py = |v: f64| 0.4 - ((v + 80.) / 130.) as f32 * 0.3;
        let pts: Vec<[f32; 2]> = self
            .v
            .iter()
            .enumerate()
            .map(|(i, v)| [x0 + (i as f32 + 0.5) * w, py(*v)])
            .collect();
        stage.path(&pts, 0.003, ink::WARM, 1., 0.5);
        stage.line([x0, py(0.)], [x1, py(0.)], 0.001, ink::DIM, 0.8, 0.);
        stage.tag([x1, py(0.) - 0.04], "0 mV", ink::MUTED, Anchor::End);
        stage.tag([0.12, y + 0.09], "the patch", ink::MUTED, Anchor::Middle);
        stage.tag(
            [x1, y + thick + 0.06],
            format!("{} cm", crate::short(PIECES as f64 * DX)),
            ink::MUTED,
            Anchor::End,
        );
        stage.tag(
            [0.06, 0.07],
            format!("{} ms", crate::short(self.time)),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let v = self.law() / 10.;
        let end = PIECES as f64 * DX;
        // One impulse only: the last to reach the far end (its arrivals within a crossing's
        // time before), or before any has, the newest.
        let newest = self.arrived.last().copied().flatten().unwrap_or_else(|| {
            self.arrived
                .iter()
                .flatten()
                .fold(f64::NEG_INFINITY, |a, b| a.max(*b))
        });
        let pts: Vec<[f64; 2]> = self
            .arrived
            .iter()
            .enumerate()
            .filter_map(|(i, a)| a.map(|t| [i as f64 * DX, t]))
            .filter(|p| p[1] <= newest && p[1] >= newest - 1.5 * end / v)
            .collect();
        // The law fixes the slope (1/θ); the line is put through the arrivals' own mean, so the
        // plot compares slopes, as the table compares speeds; the impulse's first piece, still
        // forming at the patch, does not set it.
        let t0 = if pts.is_empty() {
            0.
        } else {
            pts.iter().map(|p| p[1] - p[0] / v).sum::<f64>() / pts.len() as f64
        };
        Plot {
            x: Axis::new("along the axon", 0., end).of::<crate::units::Centimetre>(),
            y: Axis::around(
                "arrived at",
                pts.iter().map(|p| p[1]).chain([t0, t0 + end / v]),
            )
            .of::<crate::units::Millisecond>(),
            series: vec![
                Series::measured("the impulse", Trace::Dots, pts, ink::WARM),
                Series::law("the law's slope", 0., end, 2, move |x| t0 + x / v),
            ],
        }
    }
    fn poke(&mut self) {
        self.speed = None;
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.15, 0.62])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("action-potential", &self.patch)]
    }
    /// The axon in three dimensions: each piece's membrane lit by its voltage, its ring of
    /// channels open as its gates say (Na⁺ m³h on even pieces, K⁺ n⁴ on odd), the voltage
    /// along it as a line above, the patch that fires as the cell body at the left. `D(0)`
    /// the patch's voltage, `D(1)` the drawn radius (0.1 + 0.2 of the radius over 500 µm),
    /// `D(AX_V + i)`, `D(AX_NA + i)`, `D(AX_K + i)` piece i's voltage, m³h and n⁴.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "axon",
            View {
                at: [-0.15, 0.45, 0.],
                distance: 5.9,
                yaw: 0.0,
                pitch: 0.17,
            },
        );
        let r = 0.1 + 0.2 * (self.radius / 500.) as f32;
        s.put(0, self.patch.s.first() as f32);
        s.put(1, r);
        for (i, (v, g)) in self.v.iter().zip(&self.gates).enumerate() {
            let [m, h, n] = *g;
            let na = if self.sodium { m.powi(3) * h } else { 0. };
            s.put(AX_V + i, *v as f32);
            s.put(AX_NA + i, na as f32);
            s.put(AX_K + i, n.powi(4) as f32);
        }
        let x1 = -3. + PIECES as f32 * DX as f32;
        let y0 = r + 0.55 + 80. / 130. * 0.9;
        s.label([2.75, y0 + 0.1, 0.], "0 mV", ink::MUTED);
        s.label(
            [x1, -r - 0.32, 0.],
            format!("{} cm", crate::short(PIECES as f64 * DX)),
            ink::MUTED,
        );
        s.label([-3., -r - 0.32, 0.], "0", ink::MUTED);
        s.label([-3.3, r + 0.3, 0.], "the patch", ink::MUTED);
        s.key(&[
            (format!("{} ms", crate::short(self.time)), ink::INK),
            ("Na⁺ channels".into(), ink::WARM),
            ("K⁺ channels".into(), ink::GREEN),
        ]);
        s.spots = vec![Some([-3.3, 0., 0.])];
        Some(s)
    }
    crate::inside!(patch);
}

/// Where the axon scene reads each piece's voltage, Na⁺ and K⁺ opening.
pub const AX_V: usize = 16;
pub const AX_NA: usize = AX_V + PIECES;
pub const AX_K: usize = AX_NA + PIECES;

pub const AXON: Lens = Lens {
    scale: Some(-2),
    built_from: &["action-potential"],
    formula: Some("hodgkin-huxley"),
    params: AXON_PARAMS,
    switches: &[Switch::part(
        "sodium channels along the axon",
        "action-potential",
        &["speed of the impulse"],
    )],
    poke: Some("Time it again"),
    ..Lens::new(
        "axon",
        "A nerve impulse travels",
        crate::Level::Biology,
        "3A",
        |seed| Box::new(Axon::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A7: a run of any time takes at most the 100,000 steps a frame's ticks take, the rest let
    /// go.
    #[test]
    fn a_run_takes_at_most_its_bounded_steps() {
        let mut a = Axon::new(2);
        let h = H.min(0.4 / a.coupling().max(1e-9));
        a.run(crate::Dt::new(150_000. * h).unwrap_or_default());
        assert!(a.time <= 100_000. * h * (1. + 1e-9), "{}", a.time);
    }

    /// B7: a run of any time takes at most 100,000 steps, counted, at a radius whose step
    /// leaves a remainder when taken away again and again.
    #[test]
    fn a_run_counts_at_most_its_bounded_steps() {
        let mut a = Axon::new(2);
        a.radius = 472.;
        let before = crate::ticks_taken();
        a.run(crate::Dt::MOST);
        let steps = crate::ticks_taken() - before;
        assert!((1..=100_000).contains(&steps), "{steps}");
    }

    #[test]
    fn the_scene_reads_every_piece_s_voltage_and_gates() {
        let mut a = Axon::new(2);
        for _ in 0..8 {
            a.run(crate::dt!(1.5));
            let s = a.solid().unwrap();
            let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
            assert!((d(0) - a.patch.s.first()).abs() < 1e-3);
            for i in 0..PIECES {
                let [m, h, n] = a.gates.get(i).copied().unwrap_or_default();
                let v = a.v.get(i).copied().unwrap_or_default();
                assert!((d(AX_V + i) - v).abs() < 1e-3);
                assert!((d(AX_NA + i) - m.powi(3) * h).abs() < 1e-6);
                assert!((d(AX_K + i) - n.powi(4)).abs() < 1e-6);
            }
        }
        // An impulse on its way lights the sodium channels where it is.
        for _ in 0..600 {
            if a.v.iter().skip(20).any(|v| *v > 0.) {
                break;
            }
            a.run(crate::dt!(0.1));
        }
        let hot = (0..PIECES)
            .max_by(|i, j| a.v[*i].total_cmp(&a.v[*j]))
            .unwrap_or(0);
        let s = a.solid().unwrap();
        assert!(s.data.get(AX_NA + hot).copied().unwrap_or(0.) > 0.05);
    }

    #[test]
    fn the_impulse_runs_at_hodgkin_and_huxleys_speed_and_four_times_the_radius_doubles_it() {
        let mut a = Axon::new(1);
        a.run(crate::dt!(30.));
        let s = a.speed.unwrap_or(0.);
        assert!((s / 18.8 - 1.).abs() < 0.12, "{s}");
        assert!((a.law() - 18.8).abs() < 0.1, "{}", a.law());
        let mut wide = Axon::new(1);
        wide.set(&[4. * 119.]);
        let mut narrow = Axon::new(1);
        narrow.set(&[119.]);
        wide.run(crate::dt!(2.));
        wide.run(crate::dt!(28.));
        narrow.run(crate::dt!(30.));
        let ratio = wide.speed.unwrap_or(0.) / narrow.speed.unwrap_or(1.);
        assert!((ratio - 2.).abs() < 0.2, "{ratio}");
        // Without sodium channels along it, the impulse dies within the first pieces.
        let mut dead = Axon::new(1);
        dead.switch(0, false);
        dead.run(crate::dt!(30.));
        assert_eq!(dead.speed, Some(0.));
        assert!(dead.v.iter().skip(10).all(|v| *v < -40.));
    }
}
