//! Scene 03 (neuron): an unmyelinated axon, the Hodgkin-Huxley equations
//! (1952, squid, rest -65 mV) on a cable of 256 compartments of 0.5 mm,
//! radius 50 um, axial resistivity 35.4 Ohm cm. Every two seconds of
//! screen time a 0.5 ms current pulse at the left end fires a spike that
//! travels the cable at its own speed (about 10 m/s). Gates update by the
//! exact exponential step (Rush-Larsen), voltage by explicit Euler,
//! dt 0.01 ms; one screen second is 4 ms of axon time.

use super::s00::{at, pulse, put};

const N: usize = 256;
const DT: f32 = 0.01;
/// Axon milliseconds a screen second.
const SLOW: f32 = 6.0;
const DX: f32 = 0.05;
/// a / (2 Ri C) in cm^2/ms: 0.005 cm / (2 * 35.4 Ohm cm * 1 uF/cm^2).
const DIFF: f32 = 0.005 / (2.0 * 35.4 * 1e-6) * 1e-3;
const PERIOD: f32 = 8.0;
const TRACE: usize = 256;

pub struct Axon {
    v: Vec<f32>,
    m: Vec<f32>,
    h: Vec<f32>,
    n: Vec<f32>,
    trace: Vec<f32>,
    steps: u32,
    spikes: u32,
    arrived: u32,
    last: f32,
    was_up: bool,
}

fn rates(v: f32) -> [f32; 6] {
    let am = if (v + 40.0).abs() < 1e-3 { 1.0 } else { 0.1 * (v + 40.0) / (1.0 - (-(v + 40.0) / 10.0).exp()) };
    let bm = 4.0 * (-(v + 65.0) / 18.0).exp();
    let ah = 0.07 * (-(v + 65.0) / 20.0).exp();
    let bh = 1.0 / (1.0 + (-(v + 35.0) / 10.0).exp());
    let an = if (v + 55.0).abs() < 1e-3 { 0.1 } else { 0.01 * (v + 55.0) / (1.0 - (-(v + 55.0) / 10.0).exp()) };
    let bn = 0.125 * (-(v + 65.0) / 80.0).exp();
    [am, bm, ah, bh, an, bn]
}

fn gate(x: f32, a: f32, b: f32) -> f32 {
    let inf = a / (a + b);
    inf + (x - inf) * (-(a + b) * DT).exp()
}

impl Axon {
    fn fresh() -> Axon {
        let r = rates(-65.0);
        let m0 = r[0] / (r[0] + r[1]);
        let h0 = r[2] / (r[2] + r[3]);
        let n0 = r[4] / (r[4] + r[5]);
        Axon { v: vec![-65.0; N], m: vec![m0; N], h: vec![h0; N], n: vec![n0; N], trace: vec![-65.0; TRACE], steps: 0, spikes: 0, arrived: 0, last: -10.0, was_up: false }
    }

    fn now_ms(&self) -> f32 {
        self.steps as f32 * DT
    }

    fn tick(&mut self) {
        let t = self.now_ms();
        let ph = (t + PERIOD - 1.0) % PERIOD;
        let stim = if ph < 0.5 { 300.0 } else { 0.0 };
        if ph < DT {
            self.spikes += 1;
            self.last = t / SLOW;
        }
        let old = self.v.clone();
        for i in 0..N {
            let v = at(&old, i);
            let left = if i == 0 { v } else { at(&old, i - 1) };
            let right = if i + 1 == N { v } else { at(&old, i + 1) };
            let (m, h, n) = (at(&self.m, i), at(&self.h, i), at(&self.n, i));
            let ina = 120.0 * m * m * m * h * (v - 50.0);
            let ik = 36.0 * n * n * n * n * (v + 77.0);
            let il = 0.3 * (v + 54.387);
            let iext = if i < 5 { stim } else { 0.0 };
            let dv = DIFF * (left - 2.0 * v + right) / (DX * DX) + iext - ina - ik - il;
            put(&mut self.v, i, v + DT * dv);
            let r = rates(v);
            put(&mut self.m, i, gate(m, r[0], r[1]));
            put(&mut self.h, i, gate(h, r[2], r[3]));
            put(&mut self.n, i, gate(n, r[4], r[5]));
        }
        let up = at(&self.v, N - 8) > 0.0;
        if up && !self.was_up {
            self.arrived += 1;
            self.last = t / SLOW;
        }
        self.was_up = up;
        // The oscilloscope at the middle: a sample each 0.1 ms.
        if self.steps % 10 == 0 {
            self.trace.rotate_left(1);
            put(&mut self.trace, TRACE - 1, at(&self.v, N / 2));
        }
        self.steps += 1;
    }
}

impl super::Sim for Axon {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = (t.max(0.0) * SLOW / DT) as u32;
        if want < self.steps {
            *self = Axon::fresh();
        }
        while self.steps < want {
            self.tick();
        }
    }
    /// 0..256 V (mV) along the axon; 256.. m; 512.. h; 768.. n; 1024..1280
    /// V at the middle, the last 25.6 ms, oldest first.
    fn data(&self, out: &mut [f32]) {
        for (k, vs) in [&self.v, &self.m, &self.h, &self.n, &self.trace].into_iter().enumerate() {
            for (i, v) in vs.iter().enumerate() {
                put(out, k * 256 + i, *v);
            }
        }
    }
    fn metrics(&self) -> super::Metrics {
        let peak = self.v.iter().copied().fold(-100.0, f32::max);
        let front = self.v.iter().rposition(|v| *v > -20.0).map_or(0.0, |i| i as f32 / N as f32);
        let open = self.m.iter().zip(&self.h).map(|(m, h)| m * m * m * h).sum::<f32>() / N as f32;
        super::Metrics {
            loss: ((peak + 65.0) / 115.0).clamp(0.0, 1.0),
            accuracy: front,
            step: (self.spikes + self.arrived) as f32,
            event: pulse(self.now_ms() / SLOW - self.last),
            extra: [peak, front, open, self.arrived as f32],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Axon::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn spikes_travel_deterministically() {
        let mut a = super::Axon::fresh();
        for k in 1..=18 { a.step_to(k as f32 * 0.5, 20.0); eprintln!("hh t {} front {} peak {}", k as f32 * 0.5, a.metrics().extra[1], a.metrics().extra[0]); }
        eprintln!("hh: spikes {} arrived {} peak {}", a.spikes, a.arrived, a.metrics().extra[0]);
        assert!(a.arrived >= 3, "spikes arrive");
        assert!(a.v.iter().all(|v| v.is_finite() && *v > -90.0 && *v < 60.0));
        let mut b = super::Axon::fresh();
        b.step_to(4.0, 20.0);
        b.step_to(9.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
