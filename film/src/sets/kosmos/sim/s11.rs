//! Scene 11 (finale): the pull-back across every scale (s11_sim.wgsl says
//! the physics of each layer): the pulsar, its galaxy (131,072 stars in a
//! halo with a spiral density wave), the cosmic web (262,144 particles by
//! the Zel'dovich approximation), the last scattering surface carrying the
//! same field. Then everything stops on the last bar's downbeat. The CPU
//! Sim is the score's stand-in: the zoom and the web's growth.

use super::s06::{orbit, ss, Kit, Run, Spec};
use crate::sets::ki::compute::Compute;

const NG: u32 = 131_072;
const NW3: u32 = 262_144;

/// The film time everything stops at: the last bar's downbeat.
pub fn still(len: f32) -> f32 {
    (len - 2.0).max(1.0)
}

/// How far out we are: log10 of the view's size over the pulsar's.
pub fn zoom(t: f32, len: f32) -> f32 {
    let t = t.min(still(len));
    let u = t / len.max(1.0) * 28.0;
    0.35 * ss(0.0, 3.0, u) + 16.2 * ss(2.5, 8.5, u) + 0.4 * ss(8.5, 11.0, u) + 3.6 * ss(11.0, 15.5, u) + 2.5 * ss(17.0, 23.0, u) + 0.25 * ss(23.0, 26.0, u)
}

/// The web's growth factor D(t): it grows as the eye arrives.
pub fn growth(t: f32, len: f32) -> f32 {
    let u = t.min(still(len)) / len.max(1.0) * 28.0;
    0.15 + 0.95 * ss(9.0, 18.0, u)
}

pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let t = t.min(still(len));
    let s = t / len.max(1.0);
    orbit([0.0, 0.0, 0.0], 0.3 + 1.1 * s, 0.35 + 0.35 * ss(0.3, 0.6, s) - 0.25 * ss(0.65, 0.9, s), 3.0, 0.9)
}

fn frame(k: &Kit, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32, fresh: bool, keep: &mut [f32; 8]) {
    let te = t.min(still(len));
    let mut p = [0.0f32; 16];
    p[..8].copy_from_slice(&camera(t, len));
    p[8] = t;
    // the galaxy turns 1.2 units a second until the stop
    let dt = if fresh { 0.0 } else { ((te - keep[0]) * 1.2).clamp(0.0, 0.06) };
    keep[0] = te;
    keep[1] += dt;
    p[9] = dt;
    p[10] = still(len);
    p[11] = zoom(t, len);
    p[12] = growth(t, len);
    p[13] = keep[1];
    p[14] = 1.0;
    p[15] = 1.0;
    k.params(gpu, &p);
    if fresh {
        k.clear_all(enc);
        k.run(enc, "init", NG);
        k.run(enc, "lattice", NW3);
    }
    k.clear_img(enc);
    k.run(enc, "galaxy", NG);
    k.run(enc, "web", NW3);
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Run::boxed(Spec {
        label: "kosmos finale",
        src: include_str!("s11_sim.wgsl"),
        entries: &["init", "lattice", "galaxy", "web"],
        a: (NG + NW3) as usize,
        v: (NG + NW3) as usize,
        w: 4,
        x: 512 + NW3 as usize * 6,
        extra: 96 * 4 + 96,
        frame,
    }))
}

pub struct Finale {
    t: f32,
    len: f32,
}

impl super::Sim for Finale {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        self.len = len;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let z = zoom(self.t, self.len);
        let d = growth(self.t, self.len);
        let stop = still(self.len);
        let event = if self.t >= stop { (-(self.t - stop) * 2.0).exp() } else { 0.0 };
        super::Metrics { loss: 1.0 - z / 23.3, accuracy: z / 23.3, step: z, event, extra: [z, d, if self.t >= stop { 1.0 } else { 0.0 }, 0.0] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Finale { t: 0.0, len: 28.0 })
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_view_pulls_back() {
        super::super::s06::tests::sane(super::new, 28.0);
    }

    #[test]
    fn everything_stops_on_the_last_downbeat() {
        let mut s = super::new();
        s.step_to(26.5, 28.0);
        let a = s.metrics();
        s.step_to(27.9, 28.0);
        assert_eq!(a.step, s.metrics().step);
        assert!(super::camera(26.1, 28.0) == super::camera(27.5, 28.0));
    }

    #[test]
    fn the_gpu_layers_validate() {
        super::super::s06::tests::valid(include_str!("s11_sim.wgsl"));
    }
}
