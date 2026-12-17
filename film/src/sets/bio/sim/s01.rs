//! Scene 01 (zelle): transport in a cell. Microtubules radiate from the
//! centrosome beside the nucleus to the membrane. Vesicles are cargo:
//! secretory ones leave the Golgi by kinesin (outward, plus end), endosomes
//! leave the membrane by dynein (inward, minus end). A motor runs at its
//! speed, lets go at a detachment rate, and a free vesicle diffuses
//! (Brownian, D) until it comes near a microtubule and binds again. Cargo
//! that arrives is delivered (exocytosis at the membrane, fusion at the
//! Golgi) and a new vesicle starts. Mitochondria ride the same tracks,
//! slowly, reversing often. Lengths: 1 unit = 5 um; time runs 5x.

use super::s00::{pulse, put};
use seed::Rng;

const DT: f32 = 1.0 / 60.0;
const MTS: usize = 28;
const VES: usize = 180;
const MITO: usize = 10;
const CELL: f32 = 2.0;
const NUC: f32 = 0.75;
pub(crate) const CENTRO: [f32; 3] = [0.55, 0.62, 0.3];
/// Kinesin ~0.8 um/s, x5 time, /5 um a unit: 0.8 units/s.
const SPEED: f32 = 0.8;
const OFF_RATE: f32 = 0.25;
const DIFF: f32 = 0.02;

#[derive(Clone, Copy)]
struct Cargo {
    p: [f32; 3],
    /// +1 secretory (kinesin out), -1 endosome (dynein in).
    kind: f32,
    /// The microtubule it rides and how far along (0 centrosome, 1 tip).
    on: Option<(usize, f32)>,
}

pub struct Transport {
    tips: [[f32; 3]; MTS],
    ves: Vec<Cargo>,
    mito: Vec<(usize, f32, f32)>,
    rng: Rng,
    steps: u32,
    delivered: u32,
    last: f32,
}

fn lerp3(a: [f32; 3], b: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s, a[2] + (b[2] - a[2]) * s]
}
fn len3(a: [f32; 3]) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

impl Transport {
    fn fresh() -> Transport {
        let mut rng = Rng::new(101);
        let mut tips = [[0.0; 3]; MTS];
        for (i, t) in tips.iter_mut().enumerate() {
            // Fibonacci directions from the centrosome to the membrane.
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / MTS as f32;
            let r = (1.0 - y * y).sqrt();
            let a = i as f32 * 2.399_963 + rng.bipolar() * 0.2;
            let d = [r * a.cos(), y, r * a.sin()];
            // the far point on the sphere along d from the centrosome
            let b = d[0] * CENTRO[0] + d[1] * CENTRO[1] + d[2] * CENTRO[2];
            let c = len3(CENTRO).powi(2) - (CELL * 0.97).powi(2);
            let s = -b + (b * b - c).max(0.0).sqrt();
            *t = [CENTRO[0] + d[0] * s, CENTRO[1] + d[1] * s, CENTRO[2] + d[2] * s];
        }
        let mut s = Transport { tips, ves: Vec::new(), mito: Vec::new(), rng, steps: 0, delivered: 0, last: -10.0 };
        for i in 0..VES {
            let kind = if i % 3 == 0 { -1.0 } else { 1.0 };
            let k = s.rng.below(MTS);
            let at = s.rng.unit();
            let p = lerp3(CENTRO, s.tips.get(k).copied().unwrap_or(CENTRO), at);
            s.ves.push(Cargo { p, kind, on: if s.rng.chance(0.7) { Some((k, at)) } else { None } });
        }
        for _ in 0..MITO {
            let k = s.rng.below(MTS);
            let at = s.rng.range(0.35, 0.8);
            let dir = if s.rng.chance(0.5) { 1.0 } else { -1.0 };
            s.mito.push((k, at, dir));
        }
        s
    }

    fn tip(&self, k: usize) -> [f32; 3] {
        self.tips.get(k).copied().unwrap_or(CENTRO)
    }

    fn tick(&mut self) {
        let now = self.steps as f32 * DT;
        let tips = self.tips;
        let tip = |k: usize| tips.get(k).copied().unwrap_or(CENTRO);
        for v in self.ves.iter_mut() {
            match v.on {
                Some((k, s)) => {
                    let l = len3([tip(k)[0] - CENTRO[0], tip(k)[1] - CENTRO[1], tip(k)[2] - CENTRO[2]]).max(0.1);
                    let s2 = s + v.kind * SPEED * DT / l;
                    v.p = lerp3(CENTRO, tip(k), s2.clamp(0.0, 1.0));
                    if s2 >= 1.0 || s2 <= 0.12 {
                        // Delivered: fuses, and a new one starts at the other end.
                        self.delivered += 1;
                        self.last = now;
                        v.kind = if self.rng.chance(0.66) { 1.0 } else { -1.0 };
                        let k = self.rng.below(MTS);
                        let s0 = if v.kind > 0.0 { 0.14 } else { 0.99 };
                        v.on = Some((k, s0));
                        v.p = lerp3(CENTRO, tip(k), s0);
                    } else if self.rng.chance(OFF_RATE * DT) {
                        v.on = None;
                    } else {
                        v.on = Some((k, s2));
                    }
                }
                None => {
                    let sd = (2.0 * DIFF * DT).sqrt() * 1.732;
                    for x in v.p.iter_mut() {
                        *x += self.rng.bipolar() * sd;
                    }
                    let l = len3(v.p).max(1e-4);
                    if l > CELL * 0.95 {
                        v.p = v.p.map(|x| x * CELL * 0.95 / l);
                    }
                    if l < NUC + 0.1 {
                        v.p = v.p.map(|x| x * (NUC + 0.1) / l);
                    }
                    // Near a track, a motor binds.
                    for (k, t) in tips.iter().enumerate() {
                        let ba = [t[0] - CENTRO[0], t[1] - CENTRO[1], t[2] - CENTRO[2]];
                        let pa = [v.p[0] - CENTRO[0], v.p[1] - CENTRO[1], v.p[2] - CENTRO[2]];
                        let bb = ba[0] * ba[0] + ba[1] * ba[1] + ba[2] * ba[2];
                        let s = ((pa[0] * ba[0] + pa[1] * ba[1] + pa[2] * ba[2]) / bb).clamp(0.0, 1.0);
                        let q = lerp3(CENTRO, *t, s);
                        if len3([q[0] - v.p[0], q[1] - v.p[1], q[2] - v.p[2]]) < 0.06 && s > 0.12 && s < 0.99 {
                            v.on = Some((k, s));
                            break;
                        }
                    }
                }
            }
        }
        for m in self.mito.iter_mut() {
            m.1 = (m.1 + m.2 * 0.08 * DT).clamp(0.3, 0.85);
            if self.rng.chance(0.4 * DT) {
                m.2 = -m.2;
            }
        }
        self.steps += 1;
    }
}

impl super::Sim for Transport {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = (t.max(0.0) / DT) as u32;
        if want < self.steps {
            *self = Transport::fresh();
        }
        while self.steps < want {
            self.tick();
        }
    }
    /// 0..3 the centrosome; 4 + 3k microtubule k's tip; 100 + 4i vesicle i
    /// (x, y, z, kind: +-1, x2 while on a motor); 900 + 8j mitochondrion j
    /// (end a, end b).
    fn data(&self, out: &mut [f32]) {
        for (k, v) in CENTRO.iter().enumerate() {
            put(out, k, *v);
        }
        for (k, t) in self.tips.iter().enumerate() {
            for (j, v) in t.iter().enumerate() {
                put(out, 4 + k * 3 + j, *v);
            }
        }
        for (i, v) in self.ves.iter().enumerate() {
            let kind = if v.on.is_some() { v.kind * 2.0 } else { v.kind };
            for (j, x) in [v.p[0], v.p[1], v.p[2], kind].into_iter().enumerate() {
                put(out, 100 + i * 4 + j, x);
            }
        }
        for (i, m) in self.mito.iter().enumerate() {
            let t = self.tip(m.0);
            let a = lerp3(CENTRO, t, m.1 - 0.09);
            let b = lerp3(CENTRO, t, m.1 + 0.09);
            for (j, x) in a.into_iter().chain(b).enumerate() {
                put(out, 900 + i * 8 + j, x);
            }
        }
    }
    fn metrics(&self) -> super::Metrics {
        let now = self.steps as f32 * DT;
        let riding = self.ves.iter().filter(|v| v.on.is_some()).count() as f32 / VES as f32;
        // What is left to carry: each cargo's distance to its goal.
        let left = self.ves.iter().map(|v| {
            let r = len3(v.p) / CELL;
            if v.kind > 0.0 { 1.0 - r } else { r }
        }).sum::<f32>() / VES as f32;
        super::Metrics {
            loss: left,
            accuracy: riding,
            step: self.delivered as f32,
            event: pulse(now - self.last),
            extra: [riding, self.delivered as f32, 0.0, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Transport::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn cargo_is_delivered_deterministically() {
        let mut a = super::Transport::fresh();
        a.step_to(10.0, 20.0);
        assert!(a.delivered > 20);
        assert!(a.ves.iter().all(|v| v.p.iter().all(|x| x.is_finite())));
        let mut b = super::Transport::fresh();
        b.step_to(3.0, 20.0);
        b.step_to(10.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
