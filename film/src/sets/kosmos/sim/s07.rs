//! Scene 07 (planeten): a protoplanetary disc on the GPU, 131,072 dust
//! grains and 48 embryos (s07_sim.wgsl says the physics: gas drag,
//! settling, drift, coagulation, pebble accretion, mergers, gaps). The CPU
//! Sim is the score's stand-in: 48 embryos growing by pebble accretion at
//! the same rates, ignoring each other.

use super::s06::{orbit, ss, Kit, Run, Spec};
use crate::sets::ki::compute::Compute;

const N: u32 = 131_072;
/// Simulation time (orbits at r = 1 are 2 pi) a second of film.
const RATE: f32 = 5.0;

/// The camera: low across the disc, the sun on the horizon of dust, then
/// rising over it so the gaps the planets carve show as dark lanes.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let el = 0.1 + 0.95 * ss(0.3, 0.95, s);
    let d = 2.8 + 1.2 * ss(0.2, 1.0, s);
    let mut c = orbit([0.0, 0.0, 0.0], 2.2 + 0.7 * s, el, d, 1.0);
    // early on the eye looks past the sun into the disc
    let look = 1.0 - ss(0.25, 0.7, s);
    c[4] = -0.9 * look * c[0] / d;
    c[6] = -0.9 * look * c[2] / d;
    c
}

fn frame(k: &Kit, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32, fresh: bool, keep: &mut [f32; 8]) {
    let span = if fresh { 0.0 } else { (RATE * t - keep[0]).clamp(0.0, 0.12) };
    let ns = (span / 0.012).ceil().clamp(1.0, 8.0);
    let mut p = [0.0f32; 16];
    p[..8].copy_from_slice(&camera(t, len));
    p[8] = t;
    p[9] = span / ns;
    p[10] = ns;
    k.params(gpu, &p);
    if fresh {
        k.clear_all(enc);
        k.run(enc, "init", N);
    }
    keep[0] += span;
    k.clear_w(enc);
    k.run(enc, "dust", N);
    k.run(enc, "bodies", 1);
    k.clear_img(enc);
    k.run(enc, "draw", N);
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Run::boxed(Spec {
        label: "kosmos planeten",
        src: include_str!("s07_sim.wgsl"),
        entries: &["init", "dust", "bodies", "draw"],
        a: N as usize,
        v: N as usize,
        w: 256,
        x: 640,
        extra: 48 * 8,
        frame,
    }))
}

/// The stand-in: each embryo grows as dm/dt = 2 R_H^2 Omega Sigma (pebble
/// accretion in a settled layer) from the same starting masses.
pub struct Growth {
    em: Vec<(f32, f32)>,
    t: f32,
    first: f32,
}

fn fresh() -> Growth {
    let em = (0..48)
        .map(|e| {
            let r = 0.45 * (3.0f32 / 0.45).powf((e as f32 + 0.3) / 48.0);
            (r, 1.0e-5 * (0.5 + 3.0 * ((e * 37 % 48) as f32 / 48.0).powi(3)))
        })
        .collect();
    Growth { em, t: 0.0, first: -1.0 }
}

impl super::Sim for Growth {
    fn step_to(&mut self, t: f32, _len: f32) {
        if t < self.t {
            *self = fresh();
        }
        let steps = ((t - self.t) * 30.0).ceil().max(0.0) as usize;
        let dt = if steps > 0 { (t - self.t) * RATE / steps as f32 } else { 0.0 };
        for _ in 0..steps {
            for (r, m) in &mut self.em {
                let rh = *r * (*m / 3.0).cbrt();
                let sigma = 0.09 / (std::f32::consts::TAU * *r * 3.1) * 30.0;
                *m += 2.0 * rh * rh * r.powf(-1.5) * sigma * dt;
            }
        }
        self.t = t;
        if self.first < 0.0 && self.biggest() > 3.0e-4 {
            self.first = t;
        }
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let big = self.biggest();
        let since = if self.first < 0.0 { 99.0 } else { self.t - self.first };
        super::Metrics { loss: 1.0 - big / 1.0e-3, accuracy: (big / 1.0e-3).min(1.0), step: self.t * RATE, event: (-since * 1.5).exp(), extra: [big / 3.0e-6, 48.0, 0.0, since] }
    }
}

impl Growth {
    fn biggest(&self) -> f32 {
        self.em.iter().map(|e| e.1).fold(0.0, f32::max)
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(fresh())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_embryos_grow() {
        super::super::s06::tests::sane(super::new, 20.0);
    }

    #[test]
    fn the_gpu_disc_validates() {
        super::super::s06::tests::valid(include_str!("s07_sim.wgsl"));
    }
}
