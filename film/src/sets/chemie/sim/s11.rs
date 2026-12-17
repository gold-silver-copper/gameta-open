//! Scene 11 (finale): the Mueller-Brown potential, chemistry's standard
//! test landscape (three minima, two saddles), explored by 400 walkers
//! under Langevin dynamics while the temperature is annealed from 60 to 1.
//! Hot, they roam over the passes; cooling, they settle into the basins,
//! most into the deepest minimum (-146.7 at -0.558, 1.442).
//!
//! Data: grid at 0 (stride 3: x, y in -1..1 of the shown domain, kind 1 +
//! the basin (0 deepest, 1 middle, 2 shallow) / 4); 2400 kT; 2401 mean
//! energy; 2402 fraction in the deepest basin.

use super::s00::{bin, gauss, pulse, put};
use seed::Rng;

const N: usize = 400;
const AA: [f32; 4] = [-200.0, -100.0, -170.0, 15.0];
const A: [f32; 4] = [-1.0, -1.0, -6.5, 0.7];
const B: [f32; 4] = [0.0, 0.0, 11.0, 0.6];
const C: [f32; 4] = [-10.0, -10.0, -6.5, 0.7];
const X0: [f32; 4] = [1.0, 0.0, -0.5, -1.0];
const Y0: [f32; 4] = [0.0, 0.5, 1.5, 1.0];
/// The shown domain: x -1.5..1.1, y -0.4..2.0 (centre and half size).
pub const CX: f32 = -0.2;
pub const CY: f32 = 0.8;
pub const HALF: f32 = 1.3;
const DT: f32 = 0.0001;
const RATE: f32 = 0.012;
const MINIMA: [[f32; 2]; 3] = [[-0.558, 1.442], [-0.050, 0.467], [0.623, 0.028]];

/// The potential and its gradient.
pub fn mb(x: f32, y: f32) -> (f32, f32, f32) {
    let (mut v, mut gx, mut gy) = (0.0, 0.0, 0.0);
    for (((((&aa, &a), &b), &c), &x0), &y0) in AA.iter().zip(&A).zip(&B).zip(&C).zip(&X0).zip(&Y0) {
        let (dx, dy) = (x - x0, y - y0);
        let e = aa * (a * dx * dx + b * dx * dy + c * dy * dy).exp();
        v += e;
        gx += e * (2.0 * a * dx + b * dy);
        gy += e * (b * dx + 2.0 * c * dy);
    }
    (v, gx, gy)
}

pub struct Land {
    t: f32,
    n: u64,
    pos: Vec<[f32; 2]>,
    rng: Rng,
    kt: f32,
    settled: f32,
    last: f32,
}

impl Land {
    fn fresh() -> Land {
        let mut rng = Rng::new(1111);
        let pos = (0..N).map(|_| [rng.range(CX - HALF, CX + HALF), rng.range(CY - HALF, CY + HALF)]).collect();
        Land { t: 0.0, n: 0, pos, rng, kt: 60.0, settled: 0.0, last: -10.0 }
    }
    fn basin(p: &[f32; 2]) -> usize {
        let mut best = 0;
        let mut bd = f32::MAX;
        for (k, m) in MINIMA.iter().enumerate() {
            let d = (p[0] - m[0]).powi(2) + (p[1] - m[1]).powi(2);
            if d < bd {
                bd = d;
                best = k;
            }
        }
        best
    }
    fn deep(&self) -> f32 {
        self.pos.iter().filter(|p| Self::basin(p) == 0 && mb(p[0], p[1]).0 < -100.0).count() as f32 / N as f32
    }
    fn tick(&mut self, len: f32) {
        let x = (self.t / (0.8 * len.max(1.0))).clamp(0.0, 1.0);
        self.kt = 60.0 * (1.0 / 60.0f32).powf(x);
        let s = (2.0 * self.kt * DT).sqrt();
        for p in self.pos.iter_mut() {
            let (_, gx, gy) = mb(p[0], p[1]);
            p[0] += (-gx * DT).clamp(-0.05, 0.05) + s * gauss(&mut self.rng);
            p[1] += (-gy * DT).clamp(-0.05, 0.05) + s * gauss(&mut self.rng);
            p[0] = p[0].clamp(CX - HALF, CX + HALF);
            p[1] = p[1].clamp(CY - HALF, CY + HALF);
        }
        self.t += DT / RATE;
    }
}

impl super::Sim for Land {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Land::fresh();
        }
        while self.t + DT / RATE <= t {
            self.tick(len);
            self.n += 1;
            let k = self.n;
            if k % 20 == 0 {
                let d = (self.deep() * 40.0).floor();
                if d > self.settled {
                    self.settled = d;
                    self.last = self.t;
                }
            }
        }
    }
    fn data(&self, out: &mut [f32]) {
        bin(out, 0, 3, self.pos.iter().map(|p| [(p[0] - CX) / HALF, (p[1] - CY) / HALF, 1.0 + Self::basin(p) as f32 / 4.0, 0.0, 0.0]));
        put(out, 2400, self.kt);
        put(out, 2401, self.pos.iter().map(|p| mb(p[0], p[1]).0).sum::<f32>() / N as f32);
        put(out, 2402, self.deep());
    }
    fn metrics(&self) -> super::Metrics {
        let e = self.pos.iter().map(|p| mb(p[0], p[1]).0).sum::<f32>() / N as f32;
        super::Metrics {
            loss: ((e + 146.7) / 200.0).clamp(0.0, 1.0),
            accuracy: self.deep(),
            step: self.settled,
            event: pulse(self.t - self.last),
            extra: [self.kt, e, self.deep(), 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Land::fresh())
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
