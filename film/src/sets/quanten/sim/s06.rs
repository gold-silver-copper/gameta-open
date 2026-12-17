//! Scene 06 (spin): Stern-Gerlach, three magnets in a row. Silver atoms
//! leave the oven with random spins (pure states uniform on the Bloch
//! sphere, an unpolarised beam). Magnet A measures S_z: up with probability
//! (1 + n_z) / 2 (Born's rule), and the spin collapses to the result; the
//! down beam is stopped. Magnet B measures S_x of the up beam (half and
//! half); the -x beam is stopped. Magnet C measures S_z again: the +x beam,
//! all of it "up" before, splits half and half once more. Incompatible
//! axes: knowing x erased z. Each atom flies at 3 per second along its
//! path, deflected by the magnets (constant force inside, a parabola).
//!
//! data: atoms in flight per path (0 z-down, 1 x-minus, 2 final up, 3
//! final down), 256 bins over x -6.5..6 each at 0; the final screen's hits
//! 64 x 64 (height 0..2.4, z -1.2..1.2) at 1024; the counts [stop A, stop
//! B, up, down] at 5200.
//! metrics: loss |up - down| / (up + down), accuracy atoms detected over
//! all, step the detections on the screen, event a pulse on each (the
//! first 40, then every 8th); extra the counts over 100 [up, down, stop A,
//! stop B].

use super::s00::{bump, pulse};
use seed::Rng;

pub const XS: f32 = -6.5;
pub const XE: f32 = 6.0;
const V: f32 = 3.0;
pub const SLOPE: f32 = 0.09;
pub const BEAM: f32 = 1.2;
/// The magnets' spans along x.
pub const MAG: [(f32, f32); 3] = [(-4.6, -3.4), (-1.0, 0.4), (2.4, 3.6)];
/// Where the stopped beams end.
pub const STOP: [f32; 2] = [-2.2, 1.4];

pub fn g(x: f32, m: usize) -> f32 {
    let (a, b) = MAG.get(m).copied().unwrap_or((0.0, 0.0));
    if x < a {
        0.0
    } else if x < b {
        SLOPE * (x - a) * (x - a) / (2.0 * (b - a))
    } else {
        SLOPE * ((b - a) * 0.5 + (x - b))
    }
}

/// Path p's offset from the beam line (y, z) at x.
pub fn offset(p: usize, x: f32) -> (f32, f32) {
    match p {
        0 => (-g(x, 0), 0.0),
        1 => (g(x, 0), -g(x, 1)),
        2 => (g(x, 0) + g(x, 2), g(x, 1)),
        _ => (g(x, 0) - g(x, 2), g(x, 1)),
    }
}
fn end(p: usize) -> f32 {
    match p {
        0 => STOP[0],
        1 => STOP[1],
        _ => XE,
    }
}

/// A Born-rule measurement of the spin (Bloch vector n) along axis a:
/// true for +, and the state collapses onto +a or -a.
fn measure(n: &mut [f32; 3], a: [f32; 3], rng: &mut Rng) -> bool {
    let c = n[0] * a[0] + n[1] * a[1] + n[2] * a[2];
    let up = rng.unit() < (1.0 + c) * 0.5;
    let s = if up { 1.0 } else { -1.0 };
    *n = [a[0] * s, a[1] * s, a[2] * s];
    up
}

struct Atom {
    born: f32,
    path: usize,
    jy: f32,
    jz: f32,
}

pub struct Spin {
    atoms: Vec<Atom>,
    t: f32,
    flight: Vec<f32>,
    screen: Vec<f32>,
    counts: [f32; 4],
    hits: usize,
    last: f32,
}

impl Spin {
    fn fresh() -> Spin {
        let mut rng = Rng::new(0x5350_494e);
        let mut atoms = vec![];
        let mut k = 0;
        loop {
            // emissions by time e: 1.5 e + 2.2 e^2, until 15.5 s
            let mut e = 0.0f32;
            while 1.5 * e + 2.2 * e * e < k as f32 {
                e += 0.002;
            }
            if e > 15.5 {
                break;
            }
            let z = rng.bipolar();
            let ph = rng.unit() * std::f32::consts::TAU;
            let r = (1.0 - z * z).max(0.0).sqrt();
            let mut n = [r * ph.cos(), r * ph.sin(), z];
            let path = if !measure(&mut n, [0.0, 0.0, 1.0], &mut rng) {
                0
            } else if !measure(&mut n, [1.0, 0.0, 0.0], &mut rng) {
                1
            } else if measure(&mut n, [0.0, 0.0, 1.0], &mut rng) {
                2
            } else {
                3
            };
            let jy = 0.03 * (rng.bipolar() + rng.bipolar());
            let jz = 0.03 * (rng.bipolar() + rng.bipolar());
            atoms.push(Atom { born: e + 0.3, path, jy, jz });
            k += 1;
        }
        Spin { atoms, t: -1.0, flight: vec![0.0; 1024], screen: vec![0.0; 4096], counts: [0.0; 4], hits: 0, last: -1.0 }
    }
}

impl super::Sim for Spin {
    fn step_to(&mut self, t: f32, _len: f32) {
        if t < self.t {
            *self = Spin::fresh();
        }
        let before = self.hits;
        self.t = t;
        self.flight.fill(0.0);
        self.screen.fill(0.0);
        self.counts = [0.0; 4];
        self.hits = 0;
        for a in &self.atoms {
            if t < a.born {
                continue;
            }
            let x = XS + (t - a.born) * V;
            if x < end(a.path) {
                let b = ((x - XS) / (XE - XS) * 256.0) as usize;
                bump(&mut self.flight, a.path * 256 + b.min(255), 1.0);
            } else if a.path < 2 {
                if let Some(c) = self.counts.get_mut(a.path) {
                    *c += 1.0;
                }
            } else {
                let (y, z) = offset(a.path, XE);
                let gy = ((BEAM + y + a.jy - 0.6) / 2.4 * 64.0).clamp(0.0, 63.0) as usize;
                let gz = ((z + a.jz + 1.2) / 2.4 * 64.0).clamp(0.0, 63.0) as usize;
                bump(&mut self.screen, gy * 64 + gz, 1.0);
                if let Some(c) = self.counts.get_mut(a.path) {
                    *c += 1.0;
                }
                self.hits += 1;
            }
        }
        if self.hits > before && (self.hits < 40 || self.hits / 8 > before / 8) {
            self.last = t;
        }
    }
    fn data(&self, out: &mut [f32]) {
        super::s00::put(out, 0, &self.flight);
        super::s00::put(out, 1024, &self.screen);
        super::s00::put(out, 5200, &self.counts);
    }
    fn metrics(&self) -> super::Metrics {
        let [sa, sb, up, dn] = self.counts;
        let n = self.atoms.len().max(1) as f32;
        super::Metrics {
            loss: if up + dn > 0.0 { (up - dn).abs() / (up + dn) } else { 1.0 },
            accuracy: ((sa + sb + up + dn) / n).clamp(0.0, 1.0),
            step: self.hits as f32,
            event: pulse(self.t, self.last),
            extra: [up / 100.0, dn / 100.0, sa / 100.0, sb / 100.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Spin::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn each_magnet_halves_the_beam() {
        let mut a = super::Spin::fresh();
        a.step_to(20.0, 20.0);
        let m = a.metrics();
        let [sa, sb, up, dn] = a.counts;
        let n = a.atoms.len() as f32;
        assert!(n > 500.0 && (sa + sb + up + dn - n).abs() < 0.5, "{n} {:?}", a.counts);
        assert!((sa / n - 0.5).abs() < 0.06 && (sb / n - 0.25).abs() < 0.05, "{:?}", a.counts);
        assert!(m.loss < 0.25 && m.accuracy > 0.99, "{m:?}");
        let mut b = super::Spin::fresh();
        b.step_to(20.0, 20.0);
        assert_eq!(b.metrics(), m);
    }
}

// ---------- the GPU: a million atoms ----------

use super::s04::{bind, smooth, unopened};
use crate::sets::ki::compute::{self, Compute};

const NA: u32 = 1 << 20;
const PW: usize = 1280;
const PH: usize = 720;
const HN: usize = 256;

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

#[derive(Default)]
pub struct Beam {
    res: Option<Res>,
    last: Option<f32>,
}

/// The camera: along the beam beside the oven, rising over the three
/// magnets, then round to face the screen as its two spots fill.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let a = smooth(0.08, 0.45, s);
    let b = smooth(0.6, 0.9, s);
    let lerp = |p: [f32; 3], q: [f32; 3], k: f32| [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k, p[2] + (q[2] - p[2]) * k];
    let e0 = [-7.6 + 2.0 * s, 1.9, 2.1];
    let e1 = [-1.0, 5.4, 7.2];
    let e2 = [2.9, 2.4, 2.4];
    let c0 = [-4.2, 1.2, 0.0];
    let c1 = [0.2, 1.0, 0.0];
    let c2 = [6.0, 1.9, 0.0];
    let eye = lerp(lerp(e0, e1, a), e2, b);
    let at = lerp(lerp(c0, c1, a), c2, b);
    [eye[0], eye[1], eye[2], 1.0, at[0], at[1], at[2], 0.0]
}

impl Compute for Beam {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let state = compute::storage(gpu, "quanten atoms", 64 + PW * PH * 4 + 2 * HN * HN);
        let metrics = compute::storage(gpu, "quanten atoms metrics", 8);
        let src = include_str!("s06_atoms.wgsl");
        let mut pipes = Vec::new();
        for e in ["clear", "fly", "finish"] {
            let p = compute::pipeline(gpu, "quanten atoms", src, e);
            let g = bind(gpu, &p, &[&state, &metrics]);
            pipes.push((p, g));
        }
        self.res = Some(Res { state, metrics, pipes });
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&camera(t, len)));
        // the last atom leaves in time for the slowest to reach the screen
        // the screen and the counts only gain what arrived since the last
        // frame; they start again when the clock goes back
        let restart = self.last.is_none_or(|l| t < l);
        let prev = if restart { -1.0 } else { self.last.unwrap_or(-1.0) };
        self.last = Some(t);
        gpu.queue.write_buffer(&r.state, 64, bytemuck::cast_slice(&[t, (len - 5.4).max(1.0), prev, if restart { 1.0 } else { 0.0 }]));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("quanten atoms"), timestamp_writes: None });
        for (i, n) in [(0usize, (PW * PH * 3) as u32 / 256 + 1), (1, NA / 256), (2, 1)] {
            if let Some((p, g)) = r.pipes.get(i) {
                pass.set_pipeline(p);
                pass.set_bind_group(0, g, &[]);
                pass.dispatch_workgroups(n, 1, 1);
            }
        }
    }

    fn state(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.state,
            None => unopened(),
        }
    }

    fn metrics(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.metrics,
            None => unopened(),
        }
    }
}

/// A million atoms fly on the GPU; the CPU Sim above (a few hundred, the
/// same rules) is the score's stand-in.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Beam::default()))
}

#[cfg(test)]
mod gpu_tests {
    #[test]
    fn the_atom_shader_compiles() {
        if let Err(e) = gpu::wgsl::check(include_str!("s06_atoms.wgsl")) {
            panic!("{e}");
        }
    }

    #[test]
    fn the_camera_is_finite_and_moves() {
        let a = super::camera(0.0, 20.0);
        let b = super::camera(10.0, 20.0);
        assert!(a.iter().chain(&b).all(|v| v.is_finite()) && a != b);
    }
}
