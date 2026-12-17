//! Scene 10 (quantencomputer): Grover's search over 2^20 = 1,048,576
//! entries. The GPU (s10_grover.wgsl) holds the exact state vector of 20
//! qubits, a million complex amplitudes laid out as a 1024 x 1024 sea. The
//! register starts in |0...0>, one point of light; twenty Hadamard gates,
//! one qubit at a time (each played along its true unitary path H^f),
//! split it in two, four, eight, ... until it is the even superposition of
//! every entry. Then oracle and diffusion, 804 times (the optimum,
//! floor(pi / 4 theta), sin theta = 2^-10): the marked entry's probability
//! climbs as sin^2((2k + 1) theta) to 0.999999 while the sea drains. Then
//! the register is measured (Born's rule, seeded) and collapses to one entry.
//!
//! The CPU Sim is the same algorithm exactly, reduced to what Grover keeps
//! equal: the marked amplitude, and (after the gates) one amplitude all
//! the others share. It is the score's stand-in.
//!
//! metrics: loss 1 - P(marked), accuracy P(marked), step the gates and
//! iterations done, event a pulse at each gate and the measurement; extra
//! [P(marked), phase (0 gates, 1 search, 2 measured), iterations / 804, the
//! outcome's index / 2^20 (-1 before)].

use super::s11::{bind, pipes, run, smooth, unreachable_state};
use crate::sets::ki::compute::{self, Compute};
use seed::Rng;
use std::f32::consts::PI;

pub const QUBITS: u32 = 20;
pub const N: u32 = 1 << QUBITS;
/// The entry searched for.
pub const MARKED: u32 = 0xB6E59;

fn theta() -> f64 {
    (1.0f64 / (N as f64).sqrt()).asin()
}
/// The optimal number of Grover iterations: 804.
pub fn optimum() -> u32 {
    (std::f64::consts::PI / (4.0 * theta())).floor() as u32
}

/// The program at time t of a shot len long.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Gates done (qubits 19, 18, ...), the next's progress.
    Gates(u32, f32),
    /// Grover iterations done.
    Search(u32),
    /// Measured, seconds since.
    Measured(f32),
}

pub struct Plan {
    g0: f32,
    gate: f32,
    s0: f32,
    s1: f32,
    meas: f32,
}

pub fn plan(len: f32) -> Plan {
    let g0 = 0.06 * len;
    let s0 = 0.32 * len;
    Plan { g0, gate: (s0 - g0) / QUBITS as f32, s0, s1: 0.8 * len, meas: 0.86 * len }
}

pub fn stage(t: f32, len: f32) -> Stage {
    let p = plan(len);
    if t >= p.meas {
        return Stage::Measured(t - p.meas);
    }
    if t >= p.s0 {
        let k = ((t - p.s0) / (p.s1 - p.s0)).clamp(0.0, 1.0);
        return Stage::Search((k * optimum() as f32).floor() as u32);
    }
    let x = ((t - p.g0) / p.gate).max(0.0);
    let done = (x.floor() as u32).min(QUBITS);
    // a gate turns over 80% of its slot, then rests
    let f = smooth(x - done as f32, 0.0, 0.8);
    Stage::Gates(done, if done >= QUBITS { 0.0 } else { f })
}

/// The marked entry's probability: exact, from the gates' factors or
/// Grover's sin^2((2k + 1) theta).
pub fn p_marked(s: Stage) -> f32 {
    match s {
        Stage::Gates(done, f) => {
            let e = (PI * f).sin_cos();
            // H^f |0> = (c0 + c1/sqrt2) |0> + c1/sqrt2 |1>
            let (c0, c1) = (((1.0 + e.1) * 0.5, e.0 * 0.5), ((1.0 - e.1) * 0.5, -e.0 * 0.5));
            let r = std::f32::consts::FRAC_1_SQRT_2;
            let mut p = 1.0f32;
            for g in 0..done.min(QUBITS) {
                let _ = g;
                p *= 0.5;
            }
            if done < QUBITS {
                let q = QUBITS - 1 - done;
                let bit = (MARKED >> q) & 1;
                let a = if bit == 0 { (c0.0 + c1.0 * r, c0.1 + c1.1 * r) } else { (c1.0 * r, c1.1 * r) };
                p *= a.0 * a.0 + a.1 * a.1;
            }
            p
        }
        Stage::Search(k) => (((2 * k + 1) as f64 * theta()).sin().powi(2)) as f32,
        Stage::Measured(_) => {
            if outcome() == MARKED {
                1.0
            } else {
                0.0
            }
        }
    }
}

/// The measurement's outcome, drawn by Born's rule from the state after
/// the search (the generator seeded).
pub fn outcome() -> u32 {
    let p = p_marked(Stage::Search(optimum()));
    let mut r = Rng::new(0x4752_4f56);
    if r.unit() < p {
        MARKED
    } else {
        r.below(N as usize) as u32
    }
}

fn steps(s: Stage) -> f32 {
    match s {
        Stage::Gates(d, _) => d as f32,
        Stage::Search(k) => (QUBITS + k) as f32,
        Stage::Measured(_) => (QUBITS + optimum() + 1) as f32,
    }
}

fn metrics_at(t: f32, len: f32) -> super::Metrics {
    let s = stage(t, len);
    let p = p_marked(s);
    let pl = plan(len);
    let event = match s {
        Stage::Gates(d, _) if d > 0 && d <= QUBITS => {
            let since = t - (pl.g0 + d as f32 * pl.gate);
            if since >= 0.0 { (-since * 6.0).exp() } else { 0.0 }
        }
        Stage::Measured(since) => (-since * 3.0).exp(),
        _ => 0.0,
    };
    let (phase, iters, out) = match s {
        Stage::Gates(..) => (0.0, 0.0, -1.0),
        Stage::Search(k) => (1.0, k as f32 / optimum() as f32, -1.0),
        Stage::Measured(_) => (2.0, 1.0, outcome() as f32 / N as f32),
    };
    super::Metrics { loss: 1.0 - p, accuracy: p, step: steps(s), event, extra: [p, phase, iters, out] }
}

pub struct Grover {
    t: f32,
    len: f32,
}

impl super::Sim for Grover {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        self.len = len;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        metrics_at(self.t, self.len)
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Grover { t: 0.0, len: 20.0 })
}

// ---------- the GPU: the million amplitudes ----------

const SRC: &str = include_str!("s10_grover.wgsl");
const STATE: usize = 2 * N as usize + 262144 + 65536 + 16384 + 4096 + 1024 + 256;

struct Res {
    base: wgpu::Buffer,
    state: wgpu::Buffer,
    par: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

#[derive(Default)]
pub struct Search {
    res: Option<Res>,
    gates: u32,
    iters: u32,
    measured: bool,
    last: f32,
    fresh: bool,
}

const INIT: usize = 0;
const GATE: usize = 1;
const SHOW: usize = 2;
const ORACLE: usize = 3;
const MEAN: usize = 4;
const INVERT: usize = 5;
const MIP1: usize = 6;
const MIP2: usize = 7;
const MIP3: usize = 8;
const STAT: usize = 9;
const MIP4: usize = 10;

impl Compute for Search {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let base = compute::storage(gpu, "grover base", 2 * N as usize);
        let state = compute::storage(gpu, "grover state", STATE);
        let par = compute::storage(gpu, "grover par", 8);
        let part = compute::storage(gpu, "grover sums", 2 * 260);
        let metrics = compute::storage(gpu, "grover metrics", 8);
        let pipes = pipes(
            gpu,
            SRC,
            &["init", "gate", "show", "oracle_sum", "mean", "invert", "mip1", "mip2", "mip3", "stat", "mip4", "mip5", "mip6"],
            &[&base, &state, &par, &part, &metrics],
        );
        let _ = bind;
        self.res = Some(Res { base, state, par, metrics, pipes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        let s = stage(t, len);
        // every pass this frame reads one parameter block, so a frame does
        // one kind of work: catch the gates up, or search, or show
        let par = |q: f32, f: f32, c: f32| [q, f, MARKED as f32, c, -1.0, 0.0, 0.0, 0.0];
        let mut p = par(-1.0, 0.0, -1.0);
        if self.fresh || t < self.last {
            gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&par(-1.0, 0.0, -1.0)));
            run(enc, &r.pipes, INIT, N / 256);
            self.gates = 0;
            self.iters = 0;
            self.measured = false;
            self.fresh = false;
            self.last = t;
            // the next frame goes on from the fresh register
            gpu.queue.write_buffer(&r.metrics, 8, bytemuck::cast_slice(&[0.0f32, 0.0]));
            run(enc, &r.pipes, SHOW, N / 256);
            return;
        }
        self.last = t;
        let (want_gates, f, want_iters) = match s {
            Stage::Gates(d, f) => (d, f, 0),
            Stage::Search(k) => (QUBITS, 0.0, k),
            Stage::Measured(_) => (QUBITS, 0.0, optimum()),
        };
        if self.gates < want_gates {
            // one gate a frame, done in place on qubit 19 - gates
            let q = QUBITS - 1 - self.gates;
            let mut g = par(-1.0, 0.0, -1.0);
            g[4] = q as f32;
            gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&g));
            run(enc, &r.pipes, GATE, N / 512);
            self.gates += 1;
            // shown as it now is (a frame late on the next gate's start)
        } else if self.iters < want_iters {
            gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&p));
            let mut budget = 24;
            while self.iters < want_iters && budget > 0 {
                run(enc, &r.pipes, ORACLE, N / 4096);
                run(enc, &r.pipes, MEAN, 1);
                run(enc, &r.pipes, INVERT, N / 256);
                self.iters += 1;
                budget -= 1;
            }
        } else if matches!(s, Stage::Measured(_)) && !self.measured {
            p = par(-1.0, 0.0, outcome() as f32);
            gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&p));
            run(enc, &r.pipes, INIT, N / 256);
            self.measured = true;
        } else if let Stage::Gates(d, _) = s {
            if d < QUBITS && f > 0.0 {
                p = par((QUBITS - 1 - d) as f32, f, -1.0);
            }
            gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&p));
        } else {
            gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&p));
        }
        run(enc, &r.pipes, SHOW, if p[0] >= 0.0 { N / 512 } else { N / 256 });
        run(enc, &r.pipes, MIP1, 262144 / 256);
        run(enc, &r.pipes, MIP2, 65536 / 256);
        run(enc, &r.pipes, MIP3, 16384 / 256);
        for k in 0..3u32 {
            run(enc, &r.pipes, MIP4 + k as usize, 16 >> (2 * k).min(4));
        }
        run(enc, &r.pipes, STAT, 1);
        let m = metrics_at(t, len);
        let done = (self.gates + self.iters + u32::from(self.measured)) as f32;
        gpu.queue.write_buffer(&r.metrics, 8, bytemuck::cast_slice(&[done, m.event]));
        gpu.queue.write_buffer(&r.metrics, 20, bytemuck::cast_slice(&[m.extra[1], self.iters as f32 / optimum() as f32, m.extra[3]]));
        let _ = &r.base;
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

/// The search runs on the GPU.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Search::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    use super::*;

    #[test]
    fn grover_finds_one_in_a_million() {
        assert_eq!(optimum(), 804);
        assert!(p_marked(Stage::Search(optimum())) > 0.9999);
        assert!((p_marked(Stage::Gates(QUBITS, 0.0)) - 1.0 / N as f32).abs() < 1e-9);
        let mut a = new();
        let mut last = -1.0;
        let mut t = 0.0;
        while t < 20.0 {
            a.step_to(t, 20.0);
            let m = a.metrics();
            assert!(m.loss.is_finite() && m.step >= last, "{t} {m:?}");
            last = m.step;
            t += 0.1;
        }
        let end = a.metrics();
        assert_eq!(end.extra[1], 2.0);
        assert_eq!(outcome(), MARKED);
        let mut b = new();
        b.step_to(t - 0.1, 20.0);
        assert_eq!(b.metrics(), end);
    }

    #[test]
    fn the_compute_shader_compiles() {
        if let Err(e) = gpu::wgsl::check(super::SRC) {
            panic!("{e}");
        }
    }
}
