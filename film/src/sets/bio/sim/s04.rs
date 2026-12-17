//! Scene 04 (herz): the heart as an excitable medium. FitzHugh-Nagumo
//! (the Rogers-McCulloch form) on a 48x48 sheet cut to a heart's outline:
//!   du/dt = D lap u + c1 u (u - a)(1 - u) - c2 u v,   dv/dt = b (u - v).
//! The sinoatrial node, high on the right atrium, fires once a second;
//! the wave crosses the atria, is slowed at the junction between atria
//! and ventricles (weak coupling, except at the AV node), then runs down
//! the septum and the ventricle walls to the apex. The recovery variable v stands for the calcium that
//! makes the muscle contract: where it is high the wall pulls in. The ECG
//! is the medium's dipole along the heart's long axis.

use super::s00::{at, pulse, put};

pub(crate) const G: usize = 48;
const DT: f32 = 0.08;
/// Model time units a screen second (one beat a second).
const RATE: f32 = 650.0;
const A: f32 = 0.13;
const B: f32 = 0.018;
const C1: f32 = 0.26;
const C2: f32 = 0.1;
const TRACE: usize = 256;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Out,
    Atrium,
    Ring,
    Node,
    Bundle,
    Ventricle,
}

pub struct Heart {
    kind: Vec<Kind>,
    u: Vec<f32>,
    v: Vec<f32>,
    ecg: Vec<f32>,
    steps: u32,
    beats: u32,
    last: f32,
}

/// The sheet's point of cell (i, j), in -1..1 (y up).
fn xy(i: usize, j: usize) -> (f32, f32) {
    ((i as f32 + 0.5) / G as f32 * 2.0 - 1.0, 1.0 - (j as f32 + 0.5) / G as f32 * 2.0)
}

fn classify(x: f32, y: f32) -> Kind {
    // The heart curve (x^2 + y^2 - 1)^3 - x^2 y^3 < 0, scaled, point down.
    let (hx, hy) = (x * 1.25, y * 1.25 + 0.2);
    let f = (hx * hx + hy * hy - 1.0).powi(3) - hx * hx * hy.powi(3);
    if f > 0.0 {
        return Kind::Out;
    }
    let ring = (y - 0.32).abs() < 0.03;
    if ring {
        return if x.abs() < 0.3 { Kind::Node } else { Kind::Ring };
    }
    if y > 0.32 {
        return Kind::Atrium;
    }
    if x.abs() < 0.08 && y > -0.55 { Kind::Bundle } else { Kind::Ventricle }
}

impl Heart {
    fn fresh() -> Heart {
        let mut kind = Vec::with_capacity(G * G);
        for j in 0..G {
            for i in 0..G {
                let (x, y) = xy(i, j);
                kind.push(classify(x, y));
            }
        }
        Heart { kind, u: vec![0.0; G * G], v: vec![0.0; G * G], ecg: vec![0.0; TRACE], steps: 0, beats: 0, last: -10.0 }
    }

    fn coupling(k: Kind) -> f32 {
        match k {
            Kind::Out => 0.0,
            Kind::Ring => 0.3,
            Kind::Node => 0.8,
            Kind::Bundle => 1.0,
            Kind::Atrium | Kind::Ventricle => 1.0,
        }
    }

    fn tick(&mut self) {
        let t = self.steps as f32 * DT;
        let ph = t % RATE;
        let pace = ph < 8.0;
        if ph < DT {
            self.beats += 1;
            self.last = t / RATE;
        }
        let u0 = self.u.clone();
        let mut dip = 0.0;
        for j in 0..G {
            for i in 0..G {
                let c = j * G + i;
                let k = self.kind.get(c).copied().unwrap_or(Kind::Out);
                if k == Kind::Out {
                    continue;
                }
                let u = at(&u0, c);
                // Harmonic-mean coupling with each neighbour (none to
                // the outside or through the fibrous ring).
                let mut lap = 0.0;
                let me = Heart::coupling(k);
                let nb = [(i > 0, c.wrapping_sub(1)), (i + 1 < G, c + 1), (j > 0, c.wrapping_sub(G)), (j + 1 < G, c + G)];
                for (ok, n) in nb {
                    if !ok {
                        continue;
                    }
                    let them = Heart::coupling(self.kind.get(n).copied().unwrap_or(Kind::Out));
                    let d = if me + them > 0.0 { 2.0 * me * them / (me + them) } else { 0.0 };
                    lap += 2.5 * d * (at(&u0, n) - u);
                }
                let (x, y) = xy(i, j);
                let sa = pace && (x - 0.42).powi(2) + (y - 0.62).powi(2) < 0.012;
                let v = at(&self.v, c);
                let du = lap + C1 * u * (u - A) * (1.0 - u) - C2 * u * v + if sa { 0.5 } else { 0.0 };
                put(&mut self.u, c, u + DT * du);
                put(&mut self.v, c, v + DT * B * (u - v));
                dip -= du * y;
            }
        }
        if self.steps % 10 == 0 {
            self.ecg.rotate_left(1);
            put(&mut self.ecg, TRACE - 1, dip * 0.02);
        }
        self.steps += 1;
    }

    fn mean(&self, which: &[f32], k: Kind) -> f32 {
        let (s, n) = self.kind.iter().zip(which).filter(|(c, _)| **c == k).fold((0.0, 0), |(s, n), (_, v)| (s + v, n + 1));
        s / n.max(1) as f32
    }
}

impl super::Sim for Heart {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = (t.max(0.0) * RATE / DT) as u32;
        if want < self.steps {
            *self = Heart::fresh();
        }
        while self.steps < want {
            self.tick();
        }
    }
    /// 0..2304 u (excitation) on the 48x48 sheet, row 0 at the top; 2304..
    /// v (recovery, the contraction); 4608.. the cell kinds (0 outside, 1
    /// atrium, 2 ring, 3 AV node, 4 bundle, 5 ventricle); 6912..7168 the
    /// ECG, oldest first.
    fn data(&self, out: &mut [f32]) {
        for (i, v) in self.u.iter().enumerate() {
            put(out, i, *v);
        }
        for (i, v) in self.v.iter().enumerate() {
            put(out, G * G + i, *v);
        }
        for (i, k) in self.kind.iter().enumerate() {
            put(out, 2 * G * G + i, *k as u8 as f32);
        }
        for (i, v) in self.ecg.iter().enumerate() {
            put(out, 3 * G * G + i, *v);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let atria = self.mean(&self.v, Kind::Atrium);
        let vent = self.mean(&self.v, Kind::Ventricle);
        let exc = self.mean(&self.u, Kind::Ventricle) + self.mean(&self.u, Kind::Atrium);
        super::Metrics {
            loss: exc.min(1.0),
            accuracy: (vent * 4.0).min(1.0),
            step: self.beats as f32,
            event: pulse(self.steps as f32 * DT / RATE - self.last),
            extra: [atria, vent, self.ecg.last().copied().unwrap_or(0.0), 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Heart::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_wave_reaches_the_ventricles_deterministically() {
        let mut a = super::Heart::fresh();
        let mut peak_a: f32 = 0.0;
        let mut peak_v: f32 = 0.0;
        let mut deepest = 0;
        for k in 1..=30 {
            a.step_to(k as f32 * 0.02, 10.0);
            let low = (0..super::G * super::G).filter(|c| a.u[*c] > 0.5).map(|c| c / super::G).max().unwrap_or(0);
            deepest = deepest.max(low);
            peak_a = peak_a.max(a.mean(&a.u, super::Kind::Atrium));
            peak_v = peak_v.max(a.mean(&a.u, super::Kind::Ventricle));
        }
        eprintln!("heart: deepest row {deepest} peaks {peak_a} {peak_v}");
        assert!(deepest > 40, "the wave reaches the apex");
        assert!(a.u.iter().all(|x| x.is_finite()));
        let mut b = super::Heart::fresh();
        b.step_to(0.3, 10.0);
        b.step_to(30.0 * 0.02, 10.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
