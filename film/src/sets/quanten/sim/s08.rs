//! Scene 08 (verschraenkung): a Bell test with 262,144 entangled pairs on
//! the GPU (s08_bell.wgsl). A crystal emits singlet pairs back to back in
//! random directions, at a rate that swells (pair i at t0 + (i / A)^(1/4));
//! after a second's flight each particle meets the detector sphere, whose
//! analyser there takes its own random angle (a for Alice, b for Bob). The
//! results follow quantum mechanics: Alice's +-1 half and half, Bob's equal
//! to hers with probability sin^2((a - b) / 2), so E = <AB> = -cos(a - b).
//! Every detection's product joins the bin of a - b, and the correlation
//! curve draws itself from single events. The CHSH combination of the
//! bins at +-45 and +-135 degrees climbs to S = 2 sqrt2 while its error
//! shrinks, until it stands five standard deviations past 2, the bound of
//! every local hidden-variable theory.
//!
//! The CPU Sim is the same experiment on the first 8192 pairs (the same
//! schedule and the same quantum rule, its own generator), the score's
//! stand-in.
//!
//! metrics: loss |2 sqrt2 - S|, accuracy S / 2 sqrt2, step the pairs
//! detected, event a pulse on detections (the first 40, then each 512th),
//! extra [S, pairs / 1000, (S - 2) / sigma, the time it passed 5 sigma (-1
//! not yet)].

use super::s11::{pipes, run, unreachable_state};
use crate::sets::ki::compute::{self, Compute};
use seed::Rng;
use std::f32::consts::{SQRT_2, TAU};

pub const N: u32 = 262144;
const FLIGHT: f32 = 1.0;
const T0: f32 = 0.6;

/// The emission's scale: all pairs born by 0.78 of the shot.
pub fn rate(len: f32) -> f32 {
    N as f32 / (0.78 * len - T0).max(1.0).powi(4)
}
pub fn born(i: u32, len: f32) -> f32 {
    T0 + (i as f32 / rate(len)).powf(0.25)
}
/// Pairs detected by t.
pub fn detected(t: f32, len: f32) -> u32 {
    let x = (t - FLIGHT - T0).max(0.0);
    ((x.powi(4) * rate(len)).ceil() as u32).min(N)
}

const CPU_N: usize = 8192;

pub struct Bell {
    // (a - b bin, AB) of each pair, drawn in order
    pairs: Vec<(usize, f32)>,
    t: f32,
    len: f32,
    n: [f32; 128],
    s: [f32; 128],
    done: usize,
}

impl Bell {
    fn fresh(len: f32) -> Bell {
        let mut r = Rng::new(0x4245_4c4c);
        let pairs = (0..CPU_N)
            .map(|_| {
                let a = r.unit() * TAU;
                let b = r.unit() * TAU;
                let ra = if r.chance(0.5) { 1.0 } else { -1.0 };
                let same = (0.5 * (a - b)).sin().powi(2);
                let rb = if r.unit() < same { ra } else { -ra };
                let dl = ((a - b) / TAU).rem_euclid(1.0);
                (((dl * 128.0).round() as usize) % 128, ra * rb)
            })
            .collect();
        Bell { pairs, t: 0.0, len, n: [0.0; 128], s: [0.0; 128], done: 0 }
    }
    fn e(&self, k: usize) -> (f32, f32) {
        let (mut s, mut n) = (0.0, 0.0);
        for j in 0..5 {
            let i = (k + 126 + j) % 128;
            s += self.s.get(i).copied().unwrap_or(0.0);
            n += self.n.get(i).copied().unwrap_or(0.0);
        }
        (s / n.max(1.0), n)
    }
    /// S and (S - 2) / sigma.
    pub fn chsh(&self) -> (f32, f32) {
        let (e1, n1) = self.e(112);
        let (e2, n2) = self.e(80);
        let (e3, n3) = self.e(16);
        if n1 < 4.0 || n2 < 4.0 || n3 < 4.0 {
            return (0.0, 0.0);
        }
        let s = (2.0 * e1 - e2 + e3).abs();
        let var = 4.0 * (1.0 - e1 * e1) / n1 + (1.0 - e2 * e2) / n2 + (1.0 - e3 * e3) / n3;
        (s, (s - 2.0) / var.sqrt().max(1e-4))
    }
}

impl super::Sim for Bell {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t || (len - self.len).abs() > 1e-3 {
            *self = Bell::fresh(len);
        }
        self.t = t;
        let want = (detected(t, len) as usize).min(CPU_N);
        while self.done < want {
            if let Some((k, ab)) = self.pairs.get(self.done).copied() {
                if let (Some(n), Some(s)) = (self.n.get_mut(k), self.s.get_mut(k)) {
                    *n += 1.0;
                    *s += ab;
                }
            }
            self.done += 1;
        }
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        metrics_at(self.t, self.len, self.chsh(), -1.0)
    }
}

fn metrics_at(t: f32, len: f32, (s, z): (f32, f32), passed: f32) -> super::Metrics {
    let d = detected(t, len);
    let prev = detected(t - 1.0 / 30.0, len);
    let event = if d > prev && (d <= 40 || d / 512 > prev / 512) { 1.0 } else { 0.0 };
    super::Metrics {
        loss: (2.0 * SQRT_2 - s).abs(),
        accuracy: (s / (2.0 * SQRT_2)).clamp(0.0, 1.0),
        step: d as f32,
        event,
        extra: [s, d as f32 / 1000.0, z, passed],
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Bell::fresh(20.0))
}

// ---------- the GPU: 262,144 pairs ----------

const SRC: &str = include_str!("s08_bell.wgsl");
const IMG: usize = 512;
const PW: u32 = 960;
const PH: u32 = 540;

/// The camera: eye, fov, at, 0. Close on the crystal as the first pairs
/// leave, out over the sphere and the curve below as the flood comes.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = |a: f32, b: f32| {
        let x = ((t - a) / (b - a)).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let out = s(1.0, 0.45 * len);
    let a = 0.3 + 0.05 * t + 0.5 * out;
    let r = 2.4 + 9.6 * out - 1.2 * s(0.8 * len, len);
    let y = 3.3 + 3.2 * out;
    let at_y = 3.0 + 0.4 * out;
    [r * a.sin(), y, r * a.cos(), 0.95 + 0.15 * out, 0.0, at_y, 0.0, 0.0]
}

struct Res {
    state: wgpu::Buffer,
    par: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

#[derive(Default)]
pub struct Pairs {
    res: Option<Res>,
    t: f32,
    fresh: bool,
}

impl Compute for Pairs {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let par = compute::storage(gpu, "bell par", 16);
        let state = compute::storage(gpu, "bell state", IMG + (PW * PH * 3) as usize);
        let metrics = compute::storage(gpu, "bell metrics", 8);
        let pipes = pipes(gpu, SRC, &["init", "detect", "chsh", "clear", "splat"], &[&par, &state, &metrics]);
        self.res = Some(Res { state, par, metrics, pipes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        if self.fresh || t < self.t {
            run(enc, &r.pipes, 0, 1);
            self.t = -1.0;
            self.fresh = false;
        }
        let mut par = [0.0f32; 16];
        par[0] = self.t;
        par[1] = t;
        par[2] = rate(len);
        par[3] = T0;
        par[4..12].copy_from_slice(&camera(t, len));
        gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&par));
        run(enc, &r.pipes, 1, N / 256);
        run(enc, &r.pipes, 2, 1);
        run(enc, &r.pipes, 3, PW * PH * 3 / 256 + 1);
        run(enc, &r.pipes, 4, N / 256);
        self.t = t;
        let m = metrics_at(t, len, (0.0, 0.0), -1.0);
        gpu.queue.write_buffer(&r.metrics, 8, bytemuck::cast_slice(&[m.step, m.event]));
    }

    fn state(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.state,
            None => unreachable_state(),
        }
    }

    fn metrics(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.metrics,
            None => unreachable_state(),
        }
    }
}

/// The pairs fly on the GPU.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Pairs::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    use super::*;

    #[test]
    fn the_correlations_break_the_classical_bound() {
        assert!(born(0, 20.0) >= T0 && born(N - 1, 20.0) <= 0.78 * 20.0 + 0.01);
        let mut a = Bell::fresh(20.0);
        let mut t = 0.0;
        while t < 20.0 {
            a.step_to(t, 20.0);
            t += 0.05;
        }
        let m = a.metrics();
        assert!(m.extra[0] > 2.5 && m.extra[0] < 3.1 && m.extra[2] > 5.0, "{m:?}");
        let mut b = Bell::fresh(20.0);
        b.step_to(a.t, 20.0);
        assert_eq!(b.metrics(), m);
    }

    #[test]
    fn the_compute_shader_compiles() {
        if let Err(e) = gpu::wgsl::check(SRC) {
            panic!("{e}");
        }
    }
}
