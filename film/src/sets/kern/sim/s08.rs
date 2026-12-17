//! Scene 08 (fusion): a deuterium-tritium plasma at 15 keV in a magnetic
//! bottle (a reflecting sphere). Ions repel by Coulomb, U = Z₁Z₂C/r, and
//! are integrated pairwise (velocity Verlet). At each D-T closest approach
//! the pair fuses with the Gamow tunnelling probability exp(-√(E_G/E)),
//! E_G = 1175 keV the D-T Gamow energy and E their centre-of-mass energy,
//! times a density factor for the screen: rare, and nearly all from the
//! fast tail. A fusion gives helium-4 (3.5 MeV) and a neutron (14.1 MeV),
//! momentum shared 4:1, the neutron escaping; the helium is slowed by the
//! plasma's electrons (drag, τ 1 s) and its energy heats the ions.
//! Energies in keV; masses 8 keV s²/unit² per nucleon.

use super::s00::{len3, pulse, put, steps, sub3};
use seed::Rng;

const DT: f32 = 1.0 / 600.0;
const MASS: f32 = 8.0;
const C: f32 = 1.5;
const EG: f32 = 1175.0;
const BOOST: f32 = 3.0;
/// The ions shown are a sample of a plasma this many times larger, which
/// shares each helium's heat.
const SAMPLE: f32 = 60.0;
const R: f32 = 1.8;
const T0: f32 = 15.0;
const EPS: f32 = 0.02;

#[derive(Clone, Copy)]
struct Ion {
    p: [f32; 3],
    v: [f32; 3],
    /// 0 deuterium, 1 tritium, 2 helium-4.
    kind: u8,
}

impl Ion {
    fn mass(&self) -> f32 {
        MASS * [2.0, 3.0, 4.0].get(self.kind as usize).copied().unwrap_or(1.0)
    }
    fn z(&self) -> f32 {
        if self.kind == 2 { 2.0 } else { 1.0 }
    }
}

#[derive(Clone, Copy)]
struct Fusion {
    p: [f32; 3],
    n: [f32; 3],
    at: f32,
}

pub struct Plasma {
    ions: Vec<Ion>,
    f: Vec<[f32; 3]>,
    fusions: Vec<Fusion>,
    rng: Rng,
    done: u32,
    encounters: u32,
    last: f32,
}

impl Plasma {
    fn fresh() -> Plasma {
        let mut rng = Rng::new(1952);
        let mut ions = Vec::new();
        for i in 0..100 {
            let kind = (i % 2) as u8;
            let p = loop {
                let p = [rng.bipolar() * R, rng.bipolar() * R, rng.bipolar() * R];
                if len3(p) < R * 0.9 && ions.iter().all(|o: &Ion| len3(sub3(o.p, p)) > 0.15) {
                    break p;
                }
            };
            let m = MASS * (2.0 + kind as f32);
            // Maxwellian: each component normal with variance T/m.
            let s = (T0 / m).sqrt();
            let mut g = || (rng.unit().max(1e-6).ln() * -2.0).sqrt() * (rng.unit() * std::f32::consts::TAU).cos();
            let v = [g() * s, g() * s, g() * s];
            ions.push(Ion { p, v, kind });
        }
        let mut s = Plasma { f: vec![[0.0; 3]; ions.len()], ions, fusions: Vec::new(), rng, done: 0, encounters: 0, last: -10.0 };
        s.forces();
        s
    }

    fn time(&self) -> f32 {
        self.done as f32 * DT
    }

    fn forces(&mut self) {
        self.f = self
            .ions
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let mut f = [0.0; 3];
                for (j, b) in self.ions.iter().enumerate() {
                    if i == j {
                        continue;
                    }
                    let d = sub3(a.p, b.p);
                    let r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2] + EPS * EPS;
                    let k = a.z() * b.z() * C / (r2 * r2.sqrt());
                    for (o, dd) in f.iter_mut().zip(d) {
                        *o += k * dd;
                    }
                }
                f
            })
            .collect();
    }

    fn update(&mut self) {
        let t = self.time();
        for (ion, f) in self.ions.iter_mut().zip(&self.f) {
            let m = ion.mass();
            for ((v, p), fa) in ion.v.iter_mut().zip(ion.p.iter_mut()).zip(f) {
                *v += 0.5 * fa / m * DT;
                *p += *v * DT;
            }
            // The bottle: reflect at the wall.
            let r = len3(ion.p);
            if r > R {
                let n = ion.p.map(|x| x / r);
                let vn = ion.v[0] * n[0] + ion.v[1] * n[1] + ion.v[2] * n[2];
                if vn > 0.0 {
                    for (v, nn) in ion.v.iter_mut().zip(n) {
                        *v -= 2.0 * vn * nn;
                    }
                }
            }
        }
        self.forces();
        for (ion, f) in self.ions.iter_mut().zip(&self.f) {
            let m = ion.mass();
            for (v, fa) in ion.v.iter_mut().zip(f) {
                *v += 0.5 * fa / m * DT;
            }
        }
        // Helium is slowed by the electrons; its energy heats the ions.
        let mut heat = 0.0;
        for ion in self.ions.iter_mut().filter(|i| i.kind == 2) {
            let e0 = 0.5 * ion.mass() * len3(ion.v).powi(2);
            if e0 > 1.5 * T0 {
                let k = (-DT / 1.0f32).exp();
                ion.v = ion.v.map(|v| v * k);
                heat += e0 * (1.0 - k * k);
            }
        }
        if heat > 0.0 {
            let fuel: f32 = self.ions.iter().filter(|i| i.kind < 2).map(|i| 0.5 * i.mass() * len3(i.v).powi(2)).sum();
            let s = (1.0 + heat / SAMPLE / fuel.max(1.0)).sqrt();
            for ion in self.ions.iter_mut().filter(|i| i.kind < 2) {
                ion.v = ion.v.map(|v| v * s);
            }
        }
        // Closest approaches of D-T pairs within this step.
        let mut fuse: Option<(usize, usize)> = None;
        'outer: for (i, a) in self.ions.iter().enumerate().filter(|(_, a)| a.kind == 0) {
            for (j, b) in self.ions.iter().enumerate().filter(|(_, b)| b.kind == 1) {
                let d = sub3(b.p, a.p);
                let r = len3(d);
                if r > 0.3 {
                    continue;
                }
                let dv = sub3(b.v, a.v);
                let now = d[0] * dv[0] + d[1] * dv[1] + d[2] * dv[2];
                let after = (d[0] + dv[0] * DT) * dv[0] + (d[1] + dv[1] * DT) * dv[1] + (d[2] + dv[2] * DT) * dv[2];
                if now < 0.0 && after >= 0.0 {
                    self.encounters += 1;
                    let mu = a.mass() * b.mass() / (a.mass() + b.mass());
                    let e = 0.5 * mu * len3(dv).powi(2) + C / r.max(EPS);
                    let p = (BOOST * (-(EG / e).sqrt()).exp()).min(1.0);
                    if self.rng.unit() < p {
                        fuse = Some((i, j));
                        break 'outer;
                    }
                }
            }
        }
        if let Some((i, j)) = fuse {
            let (Some(a), Some(b)) = (self.ions.get(i).copied(), self.ions.get(j).copied()) else { return };
            let cm = [
                (a.p[0] * 2.0 + b.p[0] * 3.0) / 5.0,
                (a.p[1] * 2.0 + b.p[1] * 3.0) / 5.0,
                (a.p[2] * 2.0 + b.p[2] * 3.0) / 5.0,
            ];
            let th = self.rng.unit() * std::f32::consts::TAU;
            let z = self.rng.bipolar();
            let s = (1.0 - z * z).sqrt();
            let dir = [s * th.cos(), z, s * th.sin()];
            // Helium-4 carries 3.5 MeV, the neutron 14.1 MeV the other way.
            let vhe = (2.0 * 3500.0 / (4.0 * MASS)).sqrt();
            let he = Ion { p: cm, v: dir.map(|d| d * vhe), kind: 2 };
            self.fusions.push(Fusion { p: cm, n: dir.map(|d| -d), at: t });
            let (hi, lo) = if i > j { (i, j) } else { (j, i) };
            self.ions.remove(hi);
            self.ions.remove(lo);
            self.ions.push(he);
            self.last = t;
            self.forces();
        }
        self.done += 1;
    }

    fn temperature(&self) -> f32 {
        let fuel: Vec<&Ion> = self.ions.iter().filter(|i| i.kind < 2).collect();
        let e: f32 = fuel.iter().map(|i| 0.5 * i.mass() * len3(i.v).powi(2)).sum();
        e / fuel.len().max(1) as f32 * 2.0 / 3.0
    }
}

impl super::Sim for Plasma {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = steps(t, DT);
        if want < self.done {
            *self = Plasma::fresh();
        }
        while self.done < want {
            self.update();
        }
    }
    /// 0..400 the ions, 4 each: x y z kind (0 D, 1 T, 2 He); 400 count;
    /// 512.. fusions, 8 each: x y z, the neutron's direction, seconds ago.
    fn data(&self, out: &mut [f32]) {
        let t = self.time();
        for (i, ion) in self.ions.iter().take(100).enumerate() {
            put(out, i * 4, ion.p[0]);
            put(out, i * 4 + 1, ion.p[1]);
            put(out, i * 4 + 2, ion.p[2]);
            put(out, i * 4 + 3, ion.kind as f32);
        }
        put(out, 400, self.ions.len().min(100) as f32);
        put(out, 401, self.fusions.len().min(16) as f32);
        for (i, f) in self.fusions.iter().rev().take(16).enumerate() {
            let b = 512 + i * 8;
            for k in 0..3 {
                put(out, b + k, f.p.get(k).copied().unwrap_or(0.0));
                put(out, b + 3 + k, f.n.get(k).copied().unwrap_or(0.0));
            }
            put(out, b + 6, t - f.at);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let fuel = self.ions.iter().filter(|i| i.kind < 2).count() as f32 / 100.0;
        super::Metrics {
            loss: fuel,
            accuracy: 1.0 - fuel,
            step: self.fusions.len() as f32,
            event: pulse(self.time(), self.last, 3.0),
            extra: [self.temperature(), self.encounters as f32, self.fusions.len() as f32, fuel],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Plasma::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn rare_fusions_heat_the_plasma() {
        let mut a = super::Plasma::fresh();
        let mut b = super::Plasma::fresh();
        let t0 = a.temperature();
        for t in [5.0, 10.0, 15.0, 20.0] {
            a.step_to(t, 20.0);
            eprintln!("fusion t {t}: {:?}", a.metrics());
        }
        let m = a.metrics();
        assert!(m.extra[2] >= 3.0 && m.extra[2] <= 30.0);
        assert!(m.extra[1] > m.extra[2] * 20.0);
        assert!(a.temperature() > t0 * 0.8);
        assert!(a.ions.iter().all(|i| i.p.iter().all(|v| v.is_finite())));
        b.step_to(8.0, 20.0);
        b.step_to(20.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
