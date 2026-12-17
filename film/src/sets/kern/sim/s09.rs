//! Scene 09 (stern): the proton-proton chain in a star's core. Nuclei fly
//! through the hot core (a reflecting ball) and react on encounters:
//!   p + p → d + e⁺ + ν    (weak: by far the slowest step)
//!   d + p → ³He + γ        (fast)
//!   ³He + ³He → ⁴He + 2p   (in between)
//! with the real energy releases (1.44 MeV less the neutrino's 0.26, 5.49,
//! 12.86: 26.7 MeV a helium nucleus). The neutrinos leave the star at
//! once; the rest heats the core, diffuses out (τ 3 s here, 10⁵ years in
//! the Sun) and is carried by convection in the outer third, its speed
//! from mixing-length theory, v ∝ F^(1/3). The rates' order is the Sun's;
//! their sizes are scaled for the screen.

use super::s00::{len3, pulse, put, steps, sub3};
use seed::Rng;

const DT: f32 = 1.0 / 60.0;
pub const CORE: f32 = 0.9;
const SPEED: f32 = 0.9;
const R_HIT: f32 = 0.06;
const R_HE3: f32 = 0.25;
const P_PP: f32 = 0.03;
const P_DP: f32 = 0.5;
const P_33: f32 = 0.35;
const TAU_D: f32 = 3.0;

#[derive(Clone, Copy)]
struct Nuc {
    p: [f32; 3],
    v: [f32; 3],
    /// 0 p, 1 d, 2 ³He, 3 ⁴He.
    kind: u8,
}

#[derive(Clone, Copy)]
struct Reaction {
    p: [f32; 3],
    kind: u8,
    at: f32,
    nu: [f32; 3],
}

pub struct Stern {
    n: Vec<Nuc>,
    rx: Vec<Reaction>,
    rng: Rng,
    done: u32,
    heat: f32,
    lum: f32,
    phase: f32,
    vconv: f32,
    last: f32,
}

fn dir(rng: &mut Rng) -> [f32; 3] {
    let th = rng.unit() * std::f32::consts::TAU;
    let z = rng.bipolar();
    let s = (1.0 - z * z).sqrt();
    [s * th.cos(), z, s * th.sin()]
}

impl Stern {
    fn fresh() -> Stern {
        let mut rng = Rng::new(1938);
        let mut n = Vec::new();
        while n.len() < 140 {
            let p = [rng.bipolar() * CORE, rng.bipolar() * CORE, rng.bipolar() * CORE];
            if len3(p) < CORE * 0.95 {
                let d = dir(&mut rng);
                n.push(Nuc { p, v: d.map(|x| x * SPEED * (0.5 + rng.unit())), kind: 0 });
            }
        }
        Stern { n, rx: Vec::new(), rng, done: 0, heat: 0.0, lum: 0.0, phase: 0.0, vconv: 0.0, last: -10.0 }
    }

    fn time(&self) -> f32 {
        self.done as f32 * DT
    }

    fn update(&mut self) {
        let t = self.time();
        for a in self.n.iter_mut() {
            for (p, v) in a.p.iter_mut().zip(a.v) {
                *p += v * DT;
            }
            let r = len3(a.p);
            if r > CORE {
                let nn = a.p.map(|x| x / r);
                let vn = a.v[0] * nn[0] + a.v[1] * nn[1] + a.v[2] * nn[2];
                if vn > 0.0 {
                    for (v, k) in a.v.iter_mut().zip(nn) {
                        *v -= 2.0 * vn * k;
                    }
                }
            }
            // Collisions with the plasma's electrons turn it now and then.
            if self.rng.chance(0.6 * DT) {
                let s = len3(a.v);
                a.v = dir(&mut self.rng).map(|x| x * s);
            }
        }
        // Encounters: the first reacting pair this step.
        let mut hit: Option<(usize, usize, u8)> = None;
        'outer: for (i, a) in self.n.iter().enumerate() {
            for (j, b) in self.n.iter().enumerate().skip(i + 1) {
                let r = len3(sub3(a.p, b.p));
                let (lo, hi) = (a.kind.min(b.kind), a.kind.max(b.kind));
                let (reach, p, k) = match (lo, hi) {
                    (0, 0) => (R_HIT, P_PP, 0),
                    (0, 1) => (R_HIT, P_DP, 1),
                    (2, 2) => (R_HE3, P_33, 2),
                    _ => continue,
                };
                if r < reach && self.rng.unit() < p * DT * 30.0 {
                    hit = Some((i, j, k));
                    break 'outer;
                }
            }
        }
        if let Some((i, j, k)) = hit {
            let (Some(a), Some(b)) = (self.n.get(i).copied(), self.n.get(j).copied()) else { return };
            let at = [(a.p[0] + b.p[0]) * 0.5, (a.p[1] + b.p[1]) * 0.5, (a.p[2] + b.p[2]) * 0.5];
            let v = dir(&mut self.rng).map(|x| x * SPEED);
            self.n.remove(j);
            self.n.remove(i);
            let (energy, nu) = match k {
                0 => {
                    self.n.push(Nuc { p: at, v, kind: 1 });
                    (1.44 - 0.26, dir(&mut self.rng))
                }
                1 => {
                    self.n.push(Nuc { p: at, v, kind: 2 });
                    (5.49, [0.0; 3])
                }
                _ => {
                    self.n.push(Nuc { p: at, v: v.map(|x| x * 0.6), kind: 3 });
                    for _ in 0..2 {
                        let d = dir(&mut self.rng);
                        self.n.push(Nuc { p: at, v: d.map(|x| x * SPEED), kind: 0 });
                    }
                    (12.86, [0.0; 3])
                }
            };
            self.heat += energy;
            self.rx.push(Reaction { p: at, kind: k, at: t, nu });
            self.last = t;
        }
        // Radiative diffusion out of the core, convection above it.
        let out = self.heat / TAU_D * DT;
        self.heat -= out;
        self.lum += (self.heat / TAU_D - self.lum) * DT / 1.5;
        self.vconv = 0.15 + 0.5 * self.lum.max(0.0).cbrt();
        self.phase += self.vconv * DT;
        self.done += 1;
    }

    fn count(&self, k: u8) -> usize {
        self.n.iter().filter(|n| n.kind == k).count()
    }
}

impl super::Sim for Stern {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = steps(t, DT);
        if want < self.done {
            *self = Stern::fresh();
        }
        while self.done < want {
            self.update();
        }
    }
    /// 0..640 nuclei, 4 each: x y z kind (0 p, 1 d, 2 ³He, 3 ⁴He); 640
    /// count; 641 convection phase; 642 its speed; 643 luminosity; 644
    /// reactions shown; 1024.. reactions, newest first, 8 each: x y z,
    /// kind, age, the neutrino's direction.
    fn data(&self, out: &mut [f32]) {
        let t = self.time();
        for (i, n) in self.n.iter().take(160).enumerate() {
            put(out, i * 4, n.p[0]);
            put(out, i * 4 + 1, n.p[1]);
            put(out, i * 4 + 2, n.p[2]);
            put(out, i * 4 + 3, n.kind as f32);
        }
        put(out, 640, self.n.len().min(160) as f32);
        put(out, 641, self.phase);
        put(out, 642, self.vconv);
        put(out, 643, self.lum);
        put(out, 644, self.rx.len().min(24) as f32);
        for (i, r) in self.rx.iter().rev().take(24).enumerate() {
            let b = 1024 + i * 8;
            put(out, b, r.p[0]);
            put(out, b + 1, r.p[1]);
            put(out, b + 2, r.p[2]);
            put(out, b + 3, r.kind as f32);
            put(out, b + 4, t - r.at);
            put(out, b + 5, r.nu[0]);
            put(out, b + 6, r.nu[1]);
            put(out, b + 7, r.nu[2]);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let he = self.count(3) as f32;
        let p = self.count(0) as f32;
        super::Metrics {
            loss: p / 140.0,
            accuracy: (he * 4.0 / 140.0).min(1.0),
            step: self.rx.len() as f32,
            event: pulse(self.time(), self.last, 5.0),
            extra: [self.lum, self.count(1) as f32, self.count(2) as f32, he],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Stern::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn hydrogen_burns_to_helium() {
        let mut a = super::Stern::fresh();
        let mut b = super::Stern::fresh();
        for t in [5.0, 10.0, 15.0, 20.0] {
            a.step_to(t, 20.0);
            eprintln!("stern t {t}: {:?}", a.metrics());
        }
        assert!(a.count(3) >= 2);
        // Baryons are kept: 140 protons' worth.
        let nucleons: usize = a.n.iter().map(|n| [1, 2, 3, 4][n.kind as usize]).sum();
        assert_eq!(nucleons, 140);
        b.step_to(8.0, 20.0);
        b.step_to(20.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
