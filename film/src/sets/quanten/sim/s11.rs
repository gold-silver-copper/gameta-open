//! Scene 11 (finale): a Bose-Einstein condensate in a rotating trap. The
//! damped Gross-Pitaevskii equation runs on the GPU (s11_gpe.wgsl) on a
//! 256 x 256 grid by split-step FFT, in the trap's rotating frame: a still
//! Thomas-Fermi cloud, then the slightly elliptic trap starts turning at
//! 0.8 of the trap frequency. Its surface ripples go unstable, quantised
//! vortices (each a 2 pi phase winding round an empty core) are pulled in
//! from the rim, and the damping (the thermal cloud's friction) lets them
//! settle into a triangular Abrikosov lattice. The film slows the
//! simulation's clock to a stop on the final downbeat: everything still.
//!
//! The CPU Sim is the score's stand-in: the expected vortex number
//! (Feynman's rule, Omega / pi per unit area over the cloud) entering on
//! the GPU run's schedule, one vortex at a time.
//!
//! metrics (GPU): loss |target - vortices| / target, accuracy vortices /
//! target, step the GPE steps, event a pulse when a vortex enters; extra
//! [vortices, antivortices, atoms, L_z per atom].

use crate::sets::ki::compute::{self, Compute};

pub const N: u32 = 256;
pub const L: f32 = 10.0;
pub const MU: f32 = 10.0;
pub const OMEGA: f32 = 0.8;
pub const EPS: f32 = 0.03;
pub const GAMMA: f32 = 0.05;
pub const DT: f32 = 0.02;
/// When the trap starts turning (s), and simulated trap periods per second.
const SPIN: f32 = 1.2;
const RATE: f32 = 11.0;

/// The condensate's simulated time at film time t of a shot len long: it
/// runs at RATE, slowing to a stop on the last downbeat.
pub fn sim_time(t: f32, len: f32) -> f32 {
    let n = 400;
    let h = t.clamp(0.0, len) / n as f32;
    let stop = (len - 5.0).max(len * 0.5);
    (0..n)
        .map(|i| {
            let s = (i as f32 + 0.5) * h;
            let k = ((s - stop) / (len - stop).max(0.1)).clamp(0.0, 1.0);
            RATE * (1.0 - k * k * (3.0 - 2.0 * k)) * h
        })
        .sum()
}

/// The vortices the lattice should hold: Feynman's Omega / pi per unit
/// area over the Thomas-Fermi ellipse, less the rim's thin edge.
pub fn target() -> f32 {
    let rx2 = 2.0 * MU / (1.0 + EPS - OMEGA * OMEGA);
    let ry2 = 2.0 * MU / (1.0 - EPS - OMEGA * OMEGA);
    OMEGA * (rx2 * ry2).sqrt() * 0.62
}

pub fn smooth(t: f32, a: f32, b: f32) -> f32 {
    let x = ((t - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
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
        let tau = sim_time(self.t, self.len) - sim_time(SPIN, self.len);
        let want = target();
        // vortices enter after some 40 trap times, most by 120
        let k = smooth(tau, 40.0, 130.0);
        let nv = (want * k).floor();
        let since = (want * k).fract();
        super::Metrics {
            loss: (want - nv).abs() / want,
            accuracy: nv / want,
            step: (sim_time(self.t, self.len) / DT).floor(),
            event: if nv > 0.0 && k < 1.0 { (1.0 - since * 3.0).max(0.0) } else { 0.0 },
            extra: [nv, 0.0, 860.0, nv * 0.9],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Finale { t: 0.0, len: 24.0 })
}

const SRC: &str = include_str!("s11_gpe.wgsl");

struct Res {
    state: wgpu::Buffer,
    par: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<compute::Pass>,
}

#[derive(Default)]
pub struct Gpe {
    res: Option<Res>,
    steps: u32,
    last: f32,
    fresh: bool,
}

impl Compute for Gpe {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let cells = (N * N) as usize;
        let state = compute::storage(gpu, "gpe psi", cells * 3);
        let par = compute::storage(gpu, "gpe par", 16);
        let red = compute::storage(gpu, "gpe sums", 16);
        let metrics = compute::storage(gpu, "gpe metrics", 8);
        let pipes = compute::passes_auto(gpu, "quanten gpe", SRC, &["init", "kinx", "kiny", "pot", "count", "finish"], &[&state, &par, &red, &metrics]);
        self.res = Some(Res { state, par, metrics, pipes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        let tau = sim_time(t, len);
        let spin = sim_time(SPIN, len);
        let om = OMEGA * smooth(tau, spin, spin + 6.0);
        let par = [DT, om, GAMMA, MU, EPS, 1.0, L, self.steps as f32, target(), 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&par));
        let run = |enc: &mut wgpu::CommandEncoder, i: usize, n: u32| compute::run_opt(enc, r.pipes.get(i), n, 1);
        if self.fresh || t < self.last {
            run(encoder, 0, N * N / 256);
            self.steps = 0;
            self.fresh = false;
        }
        self.last = t;
        let want = (tau / DT) as u32;
        let mut budget = 48;
        while self.steps < want && budget > 0 {
            run(encoder, 1, N);
            run(encoder, 2, N);
            run(encoder, 3, N * N / 256);
            self.steps += 1;
            budget -= 1;
        }
        run(encoder, 4, N * N / 256);
        run(encoder, 5, 1);
        gpu.queue.write_buffer(&r.metrics, 8, bytemuck::cast_slice(&[self.steps as f32]));
    }

    fn state(&self) -> Option<&wgpu::Buffer> {
        self.res.as_ref().map(|r| &r.state)
    }

    fn metrics(&self) -> Option<&wgpu::Buffer> {
        self.res.as_ref().map(|r| &r.metrics)
    }
}

/// The condensate runs on the GPU.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Gpe::default()))
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_lattice_fills_and_the_clock_stops() {
        let mut a = super::new();
        a.step_to(1.0, 24.0);
        let early = a.metrics();
        a.step_to(20.0, 24.0);
        let late = a.metrics();
        assert!(early.extra[0] == 0.0 && late.extra[0] > 20.0, "{early:?} {late:?}");
        assert!(late.loss.is_finite() && late.step > early.step);
        let mut b = super::new();
        b.step_to(20.0, 24.0);
        assert_eq!(b.metrics(), late);
        // the clock stops on the last downbeat
        let end = super::sim_time(24.0, 24.0);
        assert!((end - super::sim_time(23.95, 24.0)) < 0.01 && end > 100.0, "{end}");
    }

    #[test]
    fn the_compute_shader_compiles() {
        if let Err(e) = gpu::wgsl::check(super::SRC) {
            panic!("{e}");
        }
    }
}
