//! Scene 09 (qubit): a Hahn spin echo on 262,144 qubits, every one a point
//! on one Bloch sphere (GPU: s09_spins.wgsl). In the frame rotating with
//! the drive each qubit turns under H = (delta_i sigma_z + Omega(t)
//! sigma_x) / 2: delta_i is its own detuning (Gaussian, sigma 1.06 rad/s,
//! an inhomogeneous field), Omega the drive's pulses. All start in |0> (the
//! north pole); a pi/2 pulse tips them onto the equator, where they fan out
//! (each at its own speed) until their mean, the signal, is gone; a pi
//! pulse flips the fan, the fast now behind the slow, and they run back
//! together: the echo, at exactly twice the gap. Phase noise (T2 = 60 s)
//! is the decoherence no echo undoes. A last pi/2 pulse at the echo turns
//! them back to the pole, and a measurement (Born's rule) finds almost
//! every one in |0>: the qubits remembered.
//!
//! The CPU Sim is the same physics on 4096 qubits, the score's stand-in.
//!
//! metrics: loss 1 - |M| (M the mean Bloch vector), accuracy |M|, step the
//! pulses done, event a pulse at each pulse's end, the echo and the
//! measurement; extra [|M_xy| (the signal), M_z, stage (0 still, 1 fanning,
//! 2 refocusing, 3 measured), fraction found in |1>].

use super::s11::{pipes, run, unreachable_state};
use crate::sets::ki::compute::{self, Compute};
use seed::Rng;
use std::f32::consts::{FRAC_PI_2, PI};

pub const N: u32 = 262144;
const SIGMA: f32 = 1.06;
const T2: f32 = 60.0;

/// The pulse programme of a shot len long: (start, end, Omega) each, the
/// echo's time and the measurement's.
pub struct Plan {
    pub pulses: [(f32, f32, f32); 3],
    pub echo: f32,
    pub measure: f32,
}

pub fn plan(len: f32) -> Plan {
    let a = 0.08 * len;
    let w1 = 0.4;
    let c2 = 0.47 * len;
    let w2 = 0.8;
    let echo = 2.0 * c2 - (a + 0.5 * w1);
    let w3 = 0.4;
    Plan {
        pulses: [(a, a + w1, FRAC_PI_2 / w1), (c2 - 0.5 * w2, c2 + 0.5 * w2, PI / w2), (echo + 0.05, echo + 0.05 + w3, FRAC_PI_2 / w3)],
        echo,
        measure: echo + 1.3,
    }
}

/// The drive's segments from a to b: (dt, Omega) with edges at the pulses'.
pub fn segments(a: f32, b: f32, len: f32) -> Vec<(f32, f32)> {
    let p = plan(len);
    let mut cuts = vec![a, b];
    for (s, e, _) in p.pulses {
        for x in [s, e] {
            if x > a && x < b {
                cuts.push(x);
            }
        }
    }
    cuts.sort_by(f32::total_cmp);
    cuts.windows(2)
        .filter_map(|w| {
            let (s, e) = (*w.first()?, *w.get(1)?);
            let mid = 0.5 * (s + e);
            let om = p.pulses.iter().find(|(ps, pe, _)| mid >= *ps && mid < *pe).map_or(0.0, |x| x.2);
            (e > s).then_some((e - s, om))
        })
        .collect()
}

fn rot(v: [f32; 3], n: [f32; 3], a: f32) -> [f32; 3] {
    let (s, c) = a.sin_cos();
    let d = n[0] * v[0] + n[1] * v[1] + n[2] * v[2];
    let x = [n[1] * v[2] - n[2] * v[1], n[2] * v[0] - n[0] * v[2], n[0] * v[1] - n[1] * v[0]];
    [
        v[0] * c + x[0] * s + n[0] * d * (1.0 - c),
        v[1] * c + x[1] * s + n[1] * d * (1.0 - c),
        v[2] * c + x[2] * s + n[2] * d * (1.0 - c),
    ]
}

fn gauss(r: &mut Rng) -> f32 {
    let u1 = r.unit().max(1e-7);
    let u2 = r.unit();
    (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos()
}

pub struct Echo {
    spins: Vec<([f32; 3], f32)>,
    rng: Rng,
    t: f32,
    len: f32,
    measured: bool,
}

const CPU_N: usize = 4096;

impl Echo {
    fn fresh(len: f32) -> Echo {
        let mut rng = Rng::new(0x4543_484f);
        let spins = (0..CPU_N).map(|_| ([0.0, 0.0, 1.0], SIGMA * gauss(&mut rng))).collect();
        Echo { spins, rng, t: 0.0, len, measured: false }
    }
    fn mean(&self) -> [f32; 3] {
        let mut m = [0.0f32; 3];
        for (v, _) in &self.spins {
            for (a, b) in m.iter_mut().zip(v) {
                *a += b / CPU_N as f32;
            }
        }
        m
    }
}

impl super::Sim for Echo {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t || (len - self.len).abs() > 1e-3 {
            *self = Echo::fresh(len);
        }
        // whole 1/60 s steps, so a frame's path is the same however it is cut
        let h = 1.0 / 60.0;
        let p = plan(len);
        while self.t + h <= t + 1e-6 {
            for (dt, om) in segments(self.t, self.t + h, len) {
                for (v, d) in self.spins.iter_mut() {
                    let w = [om, 0.0, *d];
                    let l = (w[0] * w[0] + w[2] * w[2]).sqrt();
                    if l > 1e-6 {
                        *v = rot(*v, [w[0] / l, 0.0, w[2] / l], l * dt);
                    }
                    let kick = gauss(&mut self.rng) * (2.0 * dt / T2).sqrt();
                    *v = rot(*v, [0.0, 0.0, 1.0], kick);
                }
            }
            self.t += h;
            if !self.measured && self.t >= p.measure {
                for (v, _) in self.spins.iter_mut() {
                    let p0 = 0.5 * (1.0 + v[2]);
                    *v = if self.rng.unit() < p0 { [0.0, 0.0, 1.0] } else { [0.0, 0.0, -1.0] };
                }
                self.measured = true;
            }
        }
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        metrics(self.t, self.len, self.mean(), self.spins.iter().filter(|(v, _)| v[2] < 0.0).count() as f32 / CPU_N as f32)
    }
}

fn metrics(t: f32, len: f32, m: [f32; 3], down: f32) -> super::Metrics {
    let p = plan(len);
    let lm = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
    let marks = [p.pulses[0].1, p.pulses[1].1, p.echo, p.pulses[2].1, p.measure];
    let done = marks.iter().filter(|x| t >= **x).count();
    let since = marks.iter().filter(|x| t >= **x).map(|x| t - x).fold(f32::MAX, f32::min);
    let stage = if t >= p.measure {
        3.0
    } else if t >= p.pulses[1].1 {
        2.0
    } else if t >= p.pulses[0].1 {
        1.0
    } else {
        0.0
    };
    super::Metrics {
        loss: 1.0 - lm,
        accuracy: lm,
        step: done as f32,
        event: if since < 10.0 { (-since * 4.0).exp() } else { 0.0 },
        extra: [(m[0] * m[0] + m[1] * m[1]).sqrt(), m[2], stage, down],
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Echo::fresh(20.0))
}

// ---------- the GPU: 262,144 qubits ----------

const SRC: &str = include_str!("s09_spins.wgsl");
const IMG: usize = 512;
const PW: u32 = 960;
const PH: u32 = 540;

/// The camera: eye, fov, at, 0.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let p = plan(len);
    let s = |a: f32, b: f32| {
        let x = ((t - a) / (b - a)).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    // close on the north pole, then out to the whole fan, round it, down to
    // the equator for the echo, up over the pole for the measurement
    let a = 0.5 + 0.06 * t + 0.6 * s(p.pulses[1].0, p.echo);
    let out = s(0.0, p.pulses[0].1 + 1.5);
    let r = 3.6 + 5.4 * out - 1.6 * s(p.echo - 3.0, p.echo) + 1.0 * s(p.echo + 0.3, p.measure + 1.0);
    let y = 2.7 + 2.4 * (1.0 - out) + 2.0 * out - 1.6 * s(p.pulses[1].1, p.echo) + 2.8 * s(p.echo + 0.3, p.measure + 1.0);
    let at_y = 2.7 + 1.6 * (1.0 - out);
    [r * a.sin(), y, r * a.cos(), 0.95, 0.0, at_y, 0.0, 0.0]
}

struct Res {
    state: wgpu::Buffer,
    par: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

#[derive(Default)]
pub struct Spins {
    res: Option<Res>,
    t: f32,
    step: u32,
    measured: bool,
    fresh: bool,
}

impl Compute for Spins {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let sp = compute::storage(gpu, "echo spins", N as usize * 4);
        let par = compute::storage(gpu, "echo par", 48);
        let part = compute::storage(gpu, "echo sums", 4 * 256);
        let metrics = compute::storage(gpu, "echo metrics", 8);
        let state = compute::storage(gpu, "echo state", IMG + (PW * PH * 3) as usize);
        let pipes = pipes(gpu, SRC, &["init", "evolve", "sum", "total", "clear", "splat"], &[&sp, &par, &part, &metrics, &state]);
        self.res = Some(Res { state, par, metrics, pipes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        if self.fresh || t < self.t {
            run(enc, &r.pipes, 0, N / 256);
            self.t = 0.0;
            self.step = 0;
            self.measured = false;
            self.fresh = false;
        }
        let p = plan(len);
        // this frame's drive, at most 16 segments (more is a skip: cut short)
        let from = self.t;
        let segs: Vec<(f32, f32)> = segments(from, t.max(from), len).into_iter().take(16).collect();
        let measure = !self.measured && t >= p.measure;
        let mut par = [0.0f32; 48];
        par[0] = segs.len() as f32;
        par[1] = self.step as f32;
        par[2] = if measure { 1.0 } else { 0.0 };
        par[3] = (t / len * 256.0).floor();
        let cam = camera(t, len);
        par[4..12].copy_from_slice(&cam);
        for (k, (dt, om)) in segs.iter().enumerate() {
            if let Some(slot) = par.get_mut(12 + 2 * k) {
                *slot = *dt;
            }
            if let Some(slot) = par.get_mut(13 + 2 * k) {
                *slot = *om;
            }
        }
        gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&par));
        run(enc, &r.pipes, 1, N / 256);
        run(enc, &r.pipes, 2, N / 1024);
        run(enc, &r.pipes, 3, 1);
        run(enc, &r.pipes, 4, PW * PH * 3 / 256 + 1);
        run(enc, &r.pipes, 5, N / 256);
        self.t = t.max(from);
        self.step += 1;
        self.measured |= measure;
        let m = metrics(t, len, [0.0; 3], 0.0);
        gpu.queue.write_buffer(&r.metrics, 8, bytemuck::cast_slice(&[m.step, m.event]));
        gpu.queue.write_buffer(&r.metrics, 24, bytemuck::cast_slice(&[m.extra[2]]));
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

/// The qubits turn on the GPU.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Spins::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    use super::*;

    #[test]
    fn the_fan_returns_as_an_echo() {
        let len = 20.0;
        let p = plan(len);
        let mut a = Echo::fresh(len);
        a.step_to(p.pulses[0].1 + 0.02, len);
        let tipped = a.metrics();
        a.step_to(p.pulses[1].0 - 0.1, len);
        let fanned = a.metrics();
        a.step_to(p.echo, len);
        let echo = a.metrics();
        a.step_to(len, len);
        let end = a.metrics();
        assert!(tipped.extra[0] > 0.9, "{tipped:?}");
        assert!(fanned.extra[0] < 0.1, "{fanned:?}");
        assert!(echo.extra[0] > 0.6, "{echo:?}");
        assert!(end.extra[2] == 3.0 && end.extra[3] < 0.2 && end.loss.is_finite(), "{end:?}");
        let mut b = Echo::fresh(len);
        b.step_to(7.0, len);
        b.step_to(len, len);
        assert_eq!(b.metrics(), end);
    }

    #[test]
    fn the_compute_shader_compiles() {
        if let Err(e) = gpu::wgsl::check(SRC) {
            panic!("{e}");
        }
    }
}
