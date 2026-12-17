//! Scene 00 (titel): thirteen argon-like atoms (Lennard-Jones, reduced
//! units) in a soft spherical container, cooled by a Langevin thermostat
//! until they condense into the LJ13 cluster (an icosahedron, 42 bonds,
//! E = -44.33 at the global minimum). Also the helpers every CHEMIE sim
//! shares: writing data, Gaussian draws, the display grid, cell lists.

use seed::Rng;

/// Writes `v` at `i` if `out` has room.
pub fn put(out: &mut [f32], i: usize, v: f32) {
    if let Some(s) = out.get_mut(i) {
        *s = v;
    }
}

/// A standard normal draw (Box-Muller).
pub fn gauss(r: &mut Rng) -> f32 {
    let a = r.unit().max(1e-7);
    let b = r.unit();
    (-2.0 * a.ln()).sqrt() * (std::f32::consts::TAU * b).cos()
}

/// The 0..1 pulse `age` seconds after an event.
pub fn pulse(age: f32) -> f32 {
    if age < 0.0 { 0.0 } else { (-age * 5.0).exp() }
}

/// The display grid: GxG cells over -1..1 in both axes, K slots a cell,
/// each slot `stride` floats (x, y, kind, ...), kind 0 = empty.
pub const G: usize = 24;
pub const K: usize = 4;

/// Bins points (x and y in -1..1, kind > 0) into the display grid at `base`.
pub fn bin(out: &mut [f32], base: usize, stride: usize, pts: impl Iterator<Item = [f32; 5]>) {
    let mut count = [0usize; G * G];
    for p in pts {
        let cx = ((p[0] + 1.0) * 0.5 * G as f32).floor();
        let cy = ((p[1] + 1.0) * 0.5 * G as f32).floor();
        if !(cx >= 0.0 && cy >= 0.0 && cx < G as f32 && cy < G as f32) {
            continue;
        }
        let c = cy as usize * G + cx as usize;
        let Some(n) = count.get_mut(c) else { continue };
        if *n >= K {
            continue;
        }
        let at = base + (c * K + *n) * stride;
        for (k, v) in p.iter().take(stride).enumerate() {
            put(out, at + k, *v);
        }
        *n += 1;
    }
}

/// The nearest image of a difference in a periodic box of side `l`.
pub fn mi(d: f32, l: f32, periodic: bool) -> f32 {
    if periodic { d - l * (d / l).round() } else { d }
}

/// Every pair closer than `rc` among `pos` in a box of side `l` (by cell
/// list), as (i, j, dx, dy) with d = pos[j] - pos[i].
pub fn pairs(pos: &[[f32; 2]], l: f32, rc: f32, periodic: bool, out: &mut Vec<(usize, usize, f32, f32)>) {
    out.clear();
    let nc = ((l / rc).floor() as usize).clamp(1, 64);
    let cs = l / nc as f32;
    let cell = |p: &[f32; 2]| -> (usize, usize) {
        let w = |v: f32| -> usize {
            let v = if periodic { v.rem_euclid(l) } else { v.clamp(0.0, l - 1e-4) };
            ((v / cs) as usize).min(nc - 1)
        };
        (w(p[0]), w(p[1]))
    };
    let mut cells: Vec<Vec<usize>> = vec![Vec::new(); nc * nc];
    for (i, p) in pos.iter().enumerate() {
        let (cx, cy) = cell(p);
        if let Some(c) = cells.get_mut(cy * nc + cx) {
            c.push(i);
        }
    }
    let small = nc < 3;
    for (i, p) in pos.iter().enumerate() {
        let (cx, cy) = cell(p);
        let mut seen: [usize; 9] = [usize::MAX; 9];
        let mut ns = 0;
        for oy in -1i32..=1 {
            for ox in -1i32..=1 {
                let (mut x, mut y) = (cx as i32 + ox, cy as i32 + oy);
                if periodic {
                    x = x.rem_euclid(nc as i32);
                    y = y.rem_euclid(nc as i32);
                } else if x < 0 || y < 0 || x >= nc as i32 || y >= nc as i32 {
                    continue;
                }
                let c = y as usize * nc + x as usize;
                if small && seen.iter().take(ns).any(|&s| s == c) {
                    continue;
                }
                if let Some(s) = seen.get_mut(ns) {
                    *s = c;
                    ns += 1;
                }
                let Some(list) = cells.get(c) else { continue };
                for &j in list {
                    if j <= i {
                        continue;
                    }
                    let Some(q) = pos.get(j) else { continue };
                    let dx = mi(q[0] - p[0], l, periodic);
                    let dy = mi(q[1] - p[1], l, periodic);
                    if dx * dx + dy * dy < rc * rc {
                        out.push((i, j, dx, dy));
                    }
                }
            }
        }
    }
}

/// Adds `f` to entry `i` of a force list.
pub fn addf(f: &mut [[f32; 2]], i: usize, x: f32, y: f32) {
    if let Some(v) = f.get_mut(i) {
        v[0] += x;
        v[1] += y;
    }
}

const N: usize = 13;
const DT: f32 = 0.004;
/// Reduced time a screen second.
const RATE: f32 = 1.2;

pub struct Cluster {
    t: f32,
    pos: [[f32; 3]; N],
    vel: [[f32; 3]; N],
    frc: [[f32; 3]; N],
    rng: Rng,
    epot: f32,
    bonds: usize,
    formed: f32,
    last: f32,
}

impl Cluster {
    fn fresh() -> Cluster {
        let mut rng = Rng::new(1301);
        let mut pos = [[0.0f32; 3]; N];
        let mut k = 0;
        while k < N {
            let p = [rng.range(-3.2, 3.2), rng.range(-3.2, 3.2), rng.range(-3.2, 3.2)];
            let ok = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]) < 10.0
                && pos.iter().take(k).all(|q| p.iter().zip(q).map(|(a, b)| (a - b).powi(2)).sum::<f32>() > 2.0);
            if ok {
                if let Some(s) = pos.get_mut(k) {
                    *s = p;
                }
                k += 1;
            }
        }
        let mut vel = [[0.0f32; 3]; N];
        for v in vel.iter_mut() {
            for c in v.iter_mut() {
                *c = gauss(&mut rng) * 0.6;
            }
        }
        let mut s = Cluster { t: 0.0, pos, vel, frc: [[0.0; 3]; N], rng, epot: 0.0, bonds: 0, formed: 0.0, last: -10.0 };
        s.forces();
        s
    }
    fn forces(&mut self) {
        let mut e = 0.0;
        let mut f = [[0.0f32; 3]; N];
        for i in 0..N {
            for j in i + 1..N {
                let (Some(a), Some(b)) = (self.pos.get(i), self.pos.get(j)) else { continue };
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let r2 = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(0.64);
                let s6 = 1.0 / (r2 * r2 * r2);
                e += 4.0 * (s6 * s6 - s6);
                let g = 24.0 * (2.0 * s6 * s6 - s6) / r2;
                if let Some(fi) = f.get_mut(i) {
                    for (slot, &dc) in fi.iter_mut().zip(&d) {
                        *slot -= g * dc;
                    }
                }
                if let Some(fj) = f.get_mut(j) {
                    for (slot, &dc) in fj.iter_mut().zip(&d) {
                        *slot += g * dc;
                    }
                }
            }
        }
        // the container: a soft wall past radius 3.5
        for (p, fi) in self.pos.iter().zip(f.iter_mut()) {
            let r = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            if r > 3.5 {
                for (slot, &pc) in fi.iter_mut().zip(p) {
                    *slot -= 20.0 * (r - 3.5) * pc / r;
                }
            }
        }
        self.frc = f;
        self.epot = e;
    }
    fn temp(&self, len: f32) -> f32 {
        let x = self.t / (0.7 * len.max(1.0));
        (0.45 * (1.0 - x)).max(0.002)
    }
    fn tick(&mut self, len: f32) {
        let kt = self.temp(len);
        let gamma = 0.8;
        let kick = (2.0 * gamma * kt * DT).sqrt();
        for (v, f) in self.vel.iter_mut().zip(self.frc.iter()) {
            for (vc, &fc) in v.iter_mut().zip(f) {
                *vc += 0.5 * DT * fc;
            }
        }
        for (p, v) in self.pos.iter_mut().zip(self.vel.iter()) {
            for (pc, &vc) in p.iter_mut().zip(v) {
                *pc += DT * vc;
            }
        }
        self.forces();
        for (v, f) in self.vel.iter_mut().zip(self.frc.iter()) {
            for (vc, &fc) in v.iter_mut().zip(f) {
                *vc += 0.5 * DT * fc;
                *vc += -gamma * *vc * DT + kick * gauss(&mut self.rng);
            }
        }
        self.t += DT / RATE;
    }
    fn bond_list(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for i in 0..N {
            for j in i + 1..N {
                let (Some(a), Some(b)) = (self.pos.get(i), self.pos.get(j)) else { continue };
                let r2: f32 = a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum();
                if r2 < 1.35 * 1.35 {
                    out.push((i, j));
                }
            }
        }
        out
    }
    fn centre(&self) -> [f32; 3] {
        let mut c = [0.0f32; 3];
        for p in &self.pos {
            for (ca, &pa) in c.iter_mut().zip(p) {
                *ca += pa / N as f32;
            }
        }
        c
    }
}

impl super::Sim for Cluster {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Cluster::fresh();
        }
        while self.t + DT / RATE <= t {
            self.tick(len);
            let b = self.bond_list().len();
            if b > self.bonds {
                self.formed += (b - self.bonds) as f32;
                self.last = self.t;
            }
            self.bonds = b;
        }
    }
    fn data(&self, out: &mut [f32]) {
        let c = self.centre();
        for (i, p) in self.pos.iter().enumerate() {
            for (a, (&pa, &ca)) in p.iter().zip(&c).enumerate() {
                put(out, i * 3 + a, pa - ca);
            }
        }
        let bl = self.bond_list();
        put(out, 40, bl.len().min(48) as f32);
        for (k, (i, j)) in bl.iter().take(48).enumerate() {
            let pi = self.pos.get(*i).copied().unwrap_or([0.0; 3]);
            let pj = self.pos.get(*j).copied().unwrap_or([0.0; 3]);
            for (a, (&ca, (&pia, &pja))) in c.iter().zip(pi.iter().zip(&pj)).enumerate() {
                put(out, 48 + k * 6 + a, if self.pos.get(*i).is_some() { pia - ca } else { 0.0 });
                put(out, 48 + k * 6 + 3 + a, if self.pos.get(*j).is_some() { pja - ca } else { 0.0 });
            }
        }
    }
    fn metrics(&self) -> super::Metrics {
        let ek: f32 = self.vel.iter().map(|v| 0.5 * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2])).sum();
        super::Metrics {
            loss: ((self.epot + 44.33) / 44.33).clamp(0.0, 1.0),
            accuracy: (self.bonds as f32 / 42.0).clamp(0.0, 1.0),
            step: self.formed,
            event: pulse(self.t - self.last),
            extra: [self.epot, ek / N as f32 * 2.0 / 3.0, self.bonds as f32, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Cluster::fresh())
}

#[cfg(test)]
mod tests {

    /// Every CHEMIE sim: deterministic, finite, and its process advances.
    #[test]
    fn every_sim_runs_and_advances() {
        for i in 0..12 {
            let mut a = super::super::make(i);
            let mut b = super::super::make(i);
            a.step_to(2.0, 20.0);
            let early = a.metrics();
            let mut t = 2.0;
            while t < 19.0 {
                t += 1.0 / 30.0;
                a.step_to(t, 20.0);
            }
            b.step_to(19.0, 20.0);
            let late = a.metrics();
            let mut da = vec![0.0; 16384];
            let mut db = vec![0.0; 16384];
            a.data(&mut da);
            b.data(&mut db);
            assert!(da.iter().all(|v| v.is_finite()), "scene {i}: data not finite");
            let lb = b.metrics();
            assert!((late.loss - lb.loss).abs() < 1e-3 * (1.0 + late.loss.abs()), "scene {i}: not deterministic {late:?} {lb:?}");
            eprintln!("scene {i}: early {early:?}\n          late  {late:?}");
            assert!(late.loss.is_finite() && late.accuracy.is_finite());
            assert!(late.accuracy > early.accuracy || late.loss < early.loss, "scene {i}: no progress");
            // stepping back restarts
            a.step_to(2.0, 20.0);
            assert_eq!(a.metrics().step, early.step, "scene {i}: restart");
        }
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
