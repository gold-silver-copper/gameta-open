//! Scene 08 (bz): the Belousov-Zhabotinsky reaction as the two-variable
//! Oregonator (Tyson and Fife), u the activator HBrO2, v the catalyst's
//! oxidised form (ferroin's blue):
//!   du/dt = (u - u^2 - f v (u - q) / (u + q)) / eps + D lap u
//!   dv/dt = u - v
//! eps 0.02, q 0.002, f 2.45 (excitable, not oscillating), on a dish 38.4 wide (dx 0.2, 192x192 cells, no-flux edges),
//! forward Euler. Five pacemakers (specks where f is 1.2, the oscillating
//! regime, as dust or a bubble does in a real dish) fire on their own and
//! send out target rings that meet and annihilate; a broken front set at
//! the start runs across between them.
//!
//! Data: 0..9216 u (row-major, 96x96); 9216..11520 v at half resolution
//! (48x48); 11520 the probe's u.

use super::s00::{pulse, put};

const NX: usize = 192;
/// The picture's grid: the field averaged 2x2.
const NO: usize = 96;
const EPS: f32 = 0.02;
const Q: f32 = 0.002;
const F: f32 = 2.45;
const DX: f32 = 0.2;
const DT: f32 = 0.004;
/// Model time a screen second.
const RATE: f32 = 3.0;

pub struct Bz {
    t: f32,
    u: Vec<f32>,
    v: Vec<f32>,
    lap: Vec<f32>,
    f: Vec<f32>,
    waves: f32,
    probe_hi: bool,
    last: f32,
}

fn at(f: &[f32], x: usize, y: usize) -> f32 {
    f.get(y.min(NX - 1) * NX + x.min(NX - 1)).copied().unwrap_or(0.0)
}

impl Bz {
    fn fresh() -> Bz {
        // the resting state: u = v where u(1 - u) = f u (u - q) / (u + q)
        let b = F - 1.0 + Q;
        let rest = 0.5 * (-b + (b * b + 4.0 * Q * (1.0 + F)).sqrt());
        let mut u = vec![rest; NX * NX];
        let mut v = vec![rest; NX * NX];
        // two broken fronts: excited strips with refractory zones behind
        for y in 0..NX {
            for x in 0..NX {
                let i = y * NX + x;
                let (fx, fy) = (x as f32, y as f32);
                if (fx - 60.0).abs() < 2.0 && fy > 96.0 {
                    if let Some(s) = u.get_mut(i) { *s = 0.8; }
                }
                if fx > 50.0 && fx < 60.0 && fy > 96.0 {
                    if let Some(s) = v.get_mut(i) { *s = 0.4; }
                }
                if (fx - 136.0).abs() < 2.0 && fy < 100.0 {
                    if let Some(s) = u.get_mut(i) { *s = 0.8; }
                }
                if fx > 136.0 && fx < 146.0 && fy < 100.0 {
                    if let Some(s) = v.get_mut(i) { *s = 0.4; }
                }
            }
        }
        let pace = [(40.0f32, 50.0f32, 0.0f32), (140.0, 40.0, 0.5), (100.0, 150.0, 0.2), (30.0, 160.0, 0.8), (165.0, 120.0, 0.35)];
        let f = (0..NX * NX)
            .map(|i| {
                let (x, y) = ((i % NX) as f32, (i / NX) as f32);
                if pace.iter().any(|p| (x - p.0).hypot(y - p.1) < 4.0) { 1.2 } else { F }
            })
            .collect::<Vec<f32>>();
        // each pacemaker starts at its own phase
        for (k, p) in pace.iter().enumerate() {
            for y in 0..NX {
                for x in 0..NX {
                    if (x as f32 - p.0).hypot(y as f32 - p.1) < 4.0 {
                        if let Some(s) = v.get_mut(y * NX + x) {
                            *s = 0.02 + 0.2 * p.2 + 0.01 * k as f32;
                        }
                    }
                }
            }
        }
        Bz { t: 0.0, u, v, lap: vec![0.0; NX * NX], f, waves: 0.0, probe_hi: false, last: -10.0 }
    }
    fn tick(&mut self) {
        for y in 0..NX {
            for x in 0..NX {
                let c = at(&self.u, x, y);
                let l = at(&self.u, x.saturating_sub(1), y) + at(&self.u, x + 1, y) + at(&self.u, x, y.saturating_sub(1)) + at(&self.u, x, y + 1) - 4.0 * c;
                if let Some(s) = self.lap.get_mut(y * NX + x) {
                    *s = l / (DX * DX);
                }
            }
        }
        for (((u, v), l), f) in self.u.iter_mut().zip(self.v.iter_mut()).zip(self.lap.iter()).zip(self.f.iter()) {
            let du = (*u - *u * *u - f * *v * (*u - Q) / (*u + Q)) / EPS + l;
            let dv = *u - *v;
            *u = (*u + DT * du).clamp(0.0, 1.0);
            *v = (*v + DT * dv).max(0.0);
        }
        self.t += DT / RATE;
        let p = at(&self.u, 96, 96);
        let hi = p > 0.3;
        if hi && !self.probe_hi {
            self.waves += 1.0;
            self.last = self.t;
        }
        self.probe_hi = hi;
    }
    fn excited(&self) -> f32 {
        self.u.iter().filter(|&&x| x > 0.3).count() as f32 / (NX * NX) as f32
    }
}

impl super::Sim for Bz {
    fn step_to(&mut self, t: f32, _len: f32) {
        if t < self.t {
            *self = Bz::fresh();
        }
        while self.t + DT / RATE <= t {
            self.tick();
        }
    }
    fn data(&self, out: &mut [f32]) {
        for y in 0..NO {
            for x in 0..NO {
                let u = (at(&self.u, 2 * x, 2 * y) + at(&self.u, 2 * x + 1, 2 * y) + at(&self.u, 2 * x, 2 * y + 1) + at(&self.u, 2 * x + 1, 2 * y + 1)) * 0.25;
                put(out, y * NO + x, u);
            }
        }
        for y in 0..NO / 2 {
            for x in 0..NO / 2 {
                put(out, NO * NO + y * (NO / 2) + x, at(&self.v, x * 4 + 1, y * 4 + 1));
            }
        }
        put(out, 11520, at(&self.u, 96, 96));
    }
    fn metrics(&self) -> super::Metrics {
        let vm = self.v.iter().sum::<f32>() / (NX * NX) as f32;
        let e = self.excited();
        super::Metrics { loss: e, accuracy: (self.t / 12.0).min(1.0), step: self.waves, event: pulse(self.t - self.last), extra: [e, vm, at(&self.u, 96, 96), 0.0] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Bz::fresh())
}


/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
