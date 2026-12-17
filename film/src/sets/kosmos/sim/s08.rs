//! Scene 08 (ringe): Saturn's rings on the GPU, 262,144 particles carved
//! by five moons (s08_sim.wgsl says the physics: J2, resonances, a
//! collisional grid). The CPU Sim is the score's stand-in: the Cassini
//! division opening as its resonance's torque clears it, at the GPU's pace.

use super::s06::{orbit, ss, Kit, Run, Spec};
use crate::sets::ki::compute::Compute;

const N: u32 = 262_144;
/// Simulation time (an orbit at the Cassini division is ~17) a second.
const RATE: f32 = 24.0;
/// The sun, 27 degrees above the ring plane: the planet's shadow lies
/// across the rings behind it and the rings' shadow bands the planet.
pub const SUN: [f32; 3] = [0.88, 0.45, -0.22];

/// The camera: skimming just above the A ring, Saturn huge ahead, then
/// climbing out and away to the whole system, three-quarters lit.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let up = ss(0.15, 0.85, s);
    let d = 3.0 + 3.2 * up;
    let el = 0.07 + 0.43 * up;
    let mut c = orbit([0.0, 0.0, 0.0], 0.2 + 0.55 * s, el, d, 0.95 - 0.1 * up);
    // early, the eye looks along the rings rather than at the planet
    let side = 1.0 - ss(0.1, 0.6, s);
    c[4] = -1.4 * side * c[2] / d;
    c[6] = 1.4 * side * c[0] / d;
    c
}

fn frame(k: &Kit, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32, fresh: bool, keep: &mut [f32; 8]) {
    let span = if fresh { 0.0 } else { (RATE * t - keep[0]).clamp(0.0, 0.7) };
    let ns = (span / 0.09).ceil().clamp(1.0, 8.0);
    let mut p = [0.0f32; 16];
    p[..8].copy_from_slice(&camera(t, len));
    p[8] = t;
    p[9] = span / ns;
    p[10] = ns;
    p[12..15].copy_from_slice(&SUN);
    k.params(gpu, &p);
    if fresh {
        k.clear_all(enc);
        k.run(enc, "init", N);
    }
    keep[0] += span;
    k.clear_w(enc);
    k.run(enc, "grid", N);
    k.run(enc, "orbit", N);
    k.run(enc, "prof", 1);
    k.clear_img(enc);
    k.run(enc, "draw", N);
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Run::boxed(Spec {
        label: "kosmos ringe",
        src: include_str!("s08_sim.wgsl"),
        entries: &["init", "grid", "orbit", "prof", "draw"],
        a: N as usize,
        v: N as usize,
        w: 393_216 + 256,
        x: 16,
        extra: 256,
        frame,
    }))
}

/// The stand-in: the division's emptiness grows as the resonance clears
/// its width, 1 - exp(-orbits / 12), and Pan's gap a little faster.
pub struct Rings {
    t: f32,
}

impl super::Sim for Rings {
    fn step_to(&mut self, t: f32, _len: f32) {
        self.t = t;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let orbits = self.t * RATE / 17.8;
        let open = 1.0 - (-orbits / 12.0).exp();
        let enc = 1.0 - (-orbits / 8.0).exp();
        let first = (-12.0 * (0.4f32).ln()) * 17.8 / RATE;
        let since = if self.t > first { self.t - first } else { 99.0 };
        super::Metrics { loss: 1.0 - open, accuracy: open, step: self.t * RATE, event: (-since * 1.5).exp(), extra: [open, enc, orbits, since] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Rings { t: 0.0 })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_division_opens() {
        super::super::s06::tests::sane(super::new, 20.0);
    }

    #[test]
    fn the_gpu_rings_validate() {
        super::super::s06::tests::valid(include_str!("s08_sim.wgsl"));
    }
}
