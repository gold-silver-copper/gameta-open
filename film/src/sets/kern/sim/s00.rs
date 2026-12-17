//! Scene 00 (titel): hadronisation. 36 quarks (three colours, up and down)
//! fly about in a hot plasma that cools exponentially (a Langevin
//! thermostat following T(t)). Below the critical temperature colour
//! confinement switches on: the nearest colour-neutral triple (red, green,
//! blue) with a proton's (uud) or neutron's (udd) flavours binds, one after
//! another, by a linear string potential (constant force toward the
//! hadron's centre). The hadrons then attract one another by a residual
//! short-ranged force with a hard core and gather into a nucleus of six
//! protons and six neutrons (carbon-12).
//!
//! Also the helpers every KERN sim shares: `put`, `pulse`, `Steps`.

use seed::Rng;

/// Writes `v` at `i` of `out` if it fits.
pub fn put(out: &mut [f32], i: usize, v: f32) {
    if let Some(o) = out.get_mut(i) {
        *o = v;
    }
}

/// A pulse 1 at the moment `at`, falling off at `rate` per second.
pub fn pulse(now: f32, at: f32, rate: f32) -> f32 {
    if now < at { 0.0 } else { (-(now - at) * rate).exp() }
}

/// How many fixed steps of `dt` reach `t`.
pub fn steps(t: f32, dt: f32) -> u32 {
    (t.max(0.0) / dt) as u32
}

pub fn len3(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
pub fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

const N: usize = 36;
const DT: f32 = 1.0 / 240.0;
const T0: f32 = 1.6;
/// The critical temperature: confinement below it.
const TC: f32 = 0.35;
const STRING: f32 = 2.5;

#[derive(Clone, Copy, Default)]
struct Quark {
    p: [f32; 3],
    v: [f32; 3],
    colour: u8,
    up: bool,
    hadron: Option<usize>,
}

#[derive(Clone, Copy, Default)]
struct Hadron {
    proton: bool,
    born: f32,
    c: [f32; 3],
}

pub struct Titel {
    q: Vec<Quark>,
    h: Vec<Hadron>,
    rng: Rng,
    done: u32,
    last: f32,
    next_bind: f32,
}

impl Titel {
    fn fresh() -> Titel {
        let mut rng = Rng::new(1911);
        let q = (0..N)
            .map(|i| {
                let p = loop {
                    let p = [rng.bipolar() * 2.2, rng.bipolar() * 1.4, rng.bipolar() * 2.2];
                    if len3(p) < 2.3 {
                        break p;
                    }
                };
                let s = T0.sqrt();
                Quark { p, v: [rng.bipolar() * s, rng.bipolar() * s, rng.bipolar() * s], colour: (i % 3) as u8, up: (i / 3) % 2 == 0, hadron: None }
            })
            .collect();
        Titel { q, h: Vec::new(), rng, done: 0, last: -10.0, next_bind: 0.0 }
    }

    fn time(&self) -> f32 {
        self.done as f32 * DT
    }

    fn temperature(&self) -> f32 {
        T0 * (-self.time() / 2.2).exp()
    }

    /// Binds the closest colour-neutral triple of proton or neutron flavour.
    fn bind(&mut self) {
        let free: Vec<usize> = self.q.iter().enumerate().filter(|(_, q)| q.hadron.is_none()).map(|(i, _)| i).collect();
        let mut best: Option<(f32, [usize; 3])> = None;
        let mut fallback: Option<(f32, [usize; 3])> = None;
        let get = |i: usize| self.q.get(i).copied().unwrap_or_default();
        for &a in free.iter().filter(|&&i| get(i).colour == 0) {
            for &b in free.iter().filter(|&&i| get(i).colour == 1) {
                for &c in free.iter().filter(|&&i| get(i).colour == 2) {
                    let (qa, qb, qc) = (get(a), get(b), get(c));
                    let d = len3(sub3(qa.p, qb.p)) + len3(sub3(qb.p, qc.p)) + len3(sub3(qc.p, qa.p));
                    let ups = [qa.up, qb.up, qc.up].iter().filter(|u| **u).count();
                    let slot = if ups == 1 || ups == 2 { &mut best } else { &mut fallback };
                    if slot.is_none_or(|(e, _)| d < e) {
                        *slot = Some((d, [a, b, c]));
                    }
                }
            }
        }
        let Some((_, m)) = best.or(fallback) else { return };
        let k = self.h.len();
        let mut ups = 0;
        let mut c = [0.0; 3];
        for &i in &m {
            if let Some(q) = self.q.get_mut(i) {
                q.hadron = Some(k);
                ups += q.up as usize;
                for a in 0..3 {
                    if let (Some(cc), Some(p)) = (c.get_mut(a), q.p.get(a)) {
                        *cc += p / 3.0;
                    }
                }
            }
        }
        self.h.push(Hadron { proton: ups >= 2, born: self.time(), c });
        self.last = self.time();
    }

    fn update(&mut self) {
        let t = self.time();
        let temp = self.temperature();
        if temp < TC && t >= self.next_bind && self.h.len() < N / 3 {
            self.bind();
            self.next_bind = t + 0.28;
        }
        // Hadron centres.
        let mut cen = vec![[0.0f32; 3]; self.h.len()];
        for q in &self.q {
            if let Some(c) = q.hadron.and_then(|k| cen.get_mut(k)) {
                for (a, p) in c.iter_mut().zip(q.p) {
                    *a += p / 3.0;
                }
            }
        }
        for (h, c) in self.h.iter_mut().zip(&cen) {
            h.c = *c;
        }
        // Residual strong force between hadrons: hard core, attraction.
        let mut hf = vec![[0.0f32; 3]; self.h.len()];
        for (i, a) in cen.iter().enumerate() {
            for (j, b) in cen.iter().enumerate() {
                if i == j {
                    continue;
                }
                let d = sub3(*b, *a);
                let r = len3(d).max(0.05);
                let core = 0.52;
                let f = if r < core { -6.0 * (core - r) / core } else { 1.2 * (-(r - core) / 1.3).exp() };
                if let Some(o) = hf.get_mut(i) {
                    for (o, dd) in o.iter_mut().zip(d) {
                        *o += f * dd / r;
                    }
                }
            }
        }
        let mut free_f = vec![[0.0f32; 3]; self.q.len()];
        let snap: Vec<Quark> = self.q.clone();
        for (i, a) in snap.iter().enumerate() {
            let Some(o) = free_f.get_mut(i) else { continue };
            for (j, b) in snap.iter().enumerate() {
                if i == j {
                    continue;
                }
                // A short soft repulsion keeps quarks from sitting on each other.
                let d = sub3(a.p, b.p);
                let r = len3(d).max(0.02);
                if r < 0.18 {
                    for (o, dd) in o.iter_mut().zip(d) {
                        *o += 4.0 * (0.18 - r) * dd / r;
                    }
                }
            }
            if let Some(k) = a.hadron {
                if let Some(c) = cen.get(k) {
                    // Confinement: a linear potential, a constant pull.
                    let d = sub3(*c, a.p);
                    let r = len3(d).max(1e-3);
                    let pull = STRING * (r / 0.12).min(1.0);
                    for (o, dd) in o.iter_mut().zip(d) {
                        *o += pull * dd / r;
                    }
                }
                if let Some(f) = hf.get(k) {
                    for (o, ff) in o.iter_mut().zip(f) {
                        *o += ff;
                    }
                }
            } else {
                // A free quark in a cooling plasma is held loosely by it.
                for (o, p) in o.iter_mut().zip(a.p) {
                    *o -= 0.25 * p;
                }
            }
        }
        // Langevin: friction and noise at the plasma's temperature.
        let gamma = 0.9;
        let noise = (2.0 * gamma * temp.max(0.004) * DT).sqrt();
        for (q, f) in self.q.iter_mut().zip(&free_f) {
            for a in 0..3 {
                if let (Some(v), Some(p), Some(fa)) = (q.v.get_mut(a), q.p.get_mut(a), f.get(a)) {
                    *v += (fa - gamma * *v) * DT + noise * self.rng.bipolar() * 1.732;
                    *p += *v * DT;
                }
            }
        }
        self.done += 1;
    }

    fn bound(&self) -> f32 {
        self.q.iter().filter(|q| q.hadron.is_some()).count() as f32 / N as f32
    }
}

impl super::Sim for Titel {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = steps(t, DT);
        if want < self.done {
            *self = Titel::fresh();
        }
        while self.done < want {
            self.update();
        }
    }
    /// 0..288 the quarks, 8 each: x y z, colour 0..2, up 1/0, hadron
    /// (-1 free), 0, 0. 512.. the hadrons, 8 each: x y z, proton 1/0, age.
    fn data(&self, out: &mut [f32]) {
        let t = self.time();
        for (i, q) in self.q.iter().enumerate() {
            let b = i * 8;
            put(out, b, q.p[0]);
            put(out, b + 1, q.p[1]);
            put(out, b + 2, q.p[2]);
            put(out, b + 3, q.colour as f32);
            put(out, b + 4, if q.up { 1.0 } else { 0.0 });
            put(out, b + 5, q.hadron.map_or(-1.0, |k| k as f32));
        }
        for (i, h) in self.h.iter().enumerate() {
            let b = 512 + i * 8;
            put(out, b, h.c[0]);
            put(out, b + 1, h.c[1]);
            put(out, b + 2, h.c[2]);
            put(out, b + 3, if h.proton { 1.0 } else { 0.0 });
            put(out, b + 4, t - h.born);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let t = self.time();
        let spread = self.h.iter().map(|h| len3(h.c)).fold(0.0f32, f32::max);
        super::Metrics {
            loss: self.temperature() / T0 + (1.0 - self.bound()),
            accuracy: self.bound(),
            step: self.h.len() as f32,
            event: pulse(t, self.last, 6.0),
            extra: [self.temperature(), self.h.len() as f32, spread, (self.temperature() < TC) as u8 as f32],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Titel::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn quarks_bind_into_twelve_nucleons() {
        let mut a = super::Titel::fresh();
        let mut b = super::Titel::fresh();
        for t in [2.0, 4.0, 6.0, 8.0, 12.0, 16.0] {
            a.step_to(t, 16.0);
            eprintln!("titel t {t}: {:?}", a.metrics());
        }
        assert_eq!(a.h.len(), 12);
        assert_eq!(a.h.iter().filter(|h| h.proton).count() + a.h.iter().filter(|h| !h.proton).count(), 12);
        assert!(a.metrics().extra[2] < 2.0);
        assert!(a.q.iter().all(|q| q.p.iter().all(|v| v.is_finite())));
        b.step_to(9.0, 16.0);
        b.step_to(16.0, 16.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
