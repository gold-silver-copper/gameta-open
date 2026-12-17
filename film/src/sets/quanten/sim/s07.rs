//! Scene 07 (unschaerfe): a particle in a harmonic trap (V = x^2/2, hbar =
//! m = omega = 1) on 512 points, x -12..12, evolved live by split-step FFT
//! (half a potential kick, the free drift in momentum space, half a kick).
//! Its Wigner function W(x, p), the quasi-probability over phase space, is
//! computed each frame on the GPU over 256 x 256 cells (s07_wigner.wgsl):
//! a landscape whose shadows on the walls are |psi(x)|^2 and |phi(p)|^2.
//! First a squeezed state, three times narrower in x than the trap's
//! ground state, swings in the trap: its Wigner ellipse turns, and as one
//! shadow narrows to a spike the other spreads flat. dx dp, measured from
//! the arrays, touches 1/2 twice a half turn and never goes below. Then a
//! cat state (two packets at x = -3 and 3) is prepared: between its two
//! peaks the Wigner function ripples below zero, the mark of quantum
//! interference; the negative volume is measured on the GPU.
//!
//! metrics: loss dx dp - 1/2, accuracy the shot's progress, step the
//! stage, event a pulse at each stage's start; extra [dx, dp, dx dp, the
//! negative volume (GPU; the CPU stand-in leaves 0)].

use super::s00::{fft, kbin, pulse, set, C};
use super::s04::{bind, orbit, smooth, unopened};
use crate::sets::ki::compute::{self, Compute};
use std::f32::consts::{PI, TAU};

const N: usize = 512;
const L: f32 = 24.0;
const DT: f32 = 0.004;
const SPLIT: f32 = 0.55;

fn dx() -> f32 {
    L / N as f32
}
fn xat(i: usize) -> f32 {
    -L / 2.0 + i as f32 * dx()
}

/// The stage and the simulated time in it at t of a shot len: the
/// squeezed state turns one and a half times in the first 55%, the cat
/// once in the rest.
pub fn clock(t: f32, len: f32) -> (usize, f32) {
    let len = len.max(4.0);
    let ts = SPLIT * len;
    if t < ts {
        (0, (t - 0.4).max(0.0) * 3.0 * PI / (ts - 0.8))
    } else {
        (1, (t - ts - 0.3).max(0.0) * TAU / (len - ts - 0.6))
    }
}

/// The state each stage starts from.
fn prepare(stage: usize) -> Vec<C> {
    let g = |x: f32, c: f32, s: f32| (-(x - c).powi(2) / (4.0 * s * s)).exp();
    let s0 = 1.0 / 2.0f32.sqrt();
    let mut psi: Vec<C> = (0..N)
        .map(|i| {
            let x = xat(i);
            if stage == 0 {
                C::new(g(x, 2.6, 0.24), 0.0)
            } else {
                C::new(g(x, -3.0, s0) + g(x, 3.0, s0), 0.0)
            }
        })
        .collect();
    let n = (psi.iter().map(|c| c.norm2()).sum::<f32>() * dx()).sqrt().max(1e-9);
    for c in psi.iter_mut() {
        *c = c.scale(1.0 / n);
    }
    psi
}

pub struct Unschaerfe {
    t: f32,
    len: f32,
    stage: usize,
    steps: usize,
    psi: Vec<C>,
    kick: Vec<C>,
    drift: Vec<C>,
    dx: f32,
    dp: f32,
    mx: f32,
    mp: f32,
    since: f32,
}

impl Unschaerfe {
    fn fresh() -> Unschaerfe {
        let kick = (0..N).map(|i| C::expi(-0.5 * xat(i).powi(2) * 0.5 * DT)).collect();
        let drift = (0..N).map(|m| C::expi(-0.5 * kbin(m, N, dx()).powi(2) * DT)).collect();
        let mut me = Unschaerfe { t: -1.0, len: 20.0, stage: 0, steps: 0, psi: prepare(0), kick, drift, dx: 0.0, dp: 0.0, mx: 0.0, mp: 0.0, since: -1.0 };
        me.measure();
        me
    }
    fn step(&mut self) {
        for (p, k) in self.psi.iter_mut().zip(&self.kick) {
            *p = *p * *k;
        }
        fft(&mut self.psi, false);
        for (p, d) in self.psi.iter_mut().zip(&self.drift) {
            *p = *p * *d;
        }
        fft(&mut self.psi, true);
        for (p, k) in self.psi.iter_mut().zip(&self.kick) {
            *p = *p * *k;
        }
        self.steps += 1;
    }
    /// The spreads: dx over |psi|^2, dp over the FFT's |phi|^2.
    fn measure(&mut self) {
        let (mut m0, mut m1, mut m2) = (0.0f32, 0.0f32, 0.0f32);
        for (i, c) in self.psi.iter().enumerate() {
            let w = c.norm2();
            let x = xat(i);
            m0 += w;
            m1 += w * x;
            m2 += w * x * x;
        }
        self.mx = m1 / m0.max(1e-12);
        self.dx = (m2 / m0.max(1e-12) - self.mx * self.mx).max(0.0).sqrt();
        let mut a = self.psi.clone();
        fft(&mut a, false);
        let (mut q0, mut q1, mut q2) = (0.0f32, 0.0f32, 0.0f32);
        for (m, c) in a.iter().enumerate() {
            let w = c.norm2();
            let p = kbin(m, N, dx());
            q0 += w;
            q1 += w * p;
            q2 += w * p * p;
        }
        self.mp = q1 / q0.max(1e-12);
        self.dp = (q2 / q0.max(1e-12) - self.mp * self.mp).max(0.0).sqrt();
    }
    /// |phi(p)|^2 at p, by the direct transform.
    fn phi2(&self, p: f32) -> f32 {
        let mut s = C::default();
        for (i, c) in self.psi.iter().enumerate().step_by(2) {
            s = s + *c * C::expi(-p * xat(i));
        }
        s.scale(2.0 * dx() / TAU.sqrt()).norm2()
    }
}

impl super::Sim for Unschaerfe {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Unschaerfe::fresh();
        }
        self.t = t;
        self.len = len;
        let (stage, s) = clock(t, len);
        if stage != self.stage {
            self.stage = stage;
            self.psi = prepare(stage);
            self.steps = 0;
        }
        let want = (s / DT) as usize;
        while self.steps < want {
            self.step();
        }
        self.since = if stage == 0 { 0.4 } else { SPLIT * len.max(4.0) };
        self.measure();
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let pr = self.dx * self.dp;
        super::Metrics {
            loss: pr - 0.5,
            accuracy: (self.t / self.len.max(1.0)).clamp(0.0, 1.0),
            step: self.stage as f32,
            event: pulse(self.t, self.since),
            extra: [self.dx, self.dp, pr, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Unschaerfe::fresh())
}

// ---------- the GPU: the Wigner function ----------

const NW: usize = 256;
const M: usize = NW / 8;
const PB: usize = 64 + 2 * NW * NW + M * M;
/// The marginals for the walls: |psi(x)|^2 and |phi(p)|^2, 256 each over -6..6.
const QB: usize = PB + 2 * N;

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

pub struct Wigner {
    sim: Unschaerfe,
    res: Option<Res>,
}

fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    // a slow turn round the landscape; down low to see the negative
    // ripples at the end
    let low = smooth(0.62, 0.8, s);
    let a = 0.55 + 0.35 * (s * 3.0).sin() * (1.0 - low) + 0.5 * low;
    orbit(a, 6.6 - 1.2 * low, 4.6 - 2.4 * low, [0.0, 0.1, 0.1], 0.95)
}

impl Compute for Wigner {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let state = compute::storage(gpu, "quanten wigner", QB + 2 * NW);
        let acc = compute::storage(gpu, "quanten wigner acc", 8);
        let metrics = compute::storage(gpu, "quanten wigner metrics", 8);
        let src = include_str!("s07_wigner.wgsl");
        let mut pipes = Vec::new();
        for e in ["wigner", "mip", "finish"] {
            let p = compute::pipeline(gpu, "quanten wigner", src, e);
            let g = bind(gpu, &p, &[&state, &acc, &metrics]);
            pipes.push((p, g));
        }
        self.res = Some(Res { state, metrics, pipes });
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        use super::Sim;
        self.sim.step_to(t, len);
        let Some(r) = &self.res else { return };
        let s = &self.sim;
        // the header: camera, world size and cells; <x>, <p>, dx, dp at 16
        let mut head = [0.0f32; 24];
        head[..8].copy_from_slice(&camera(t, len));
        head[10] = 6.0;
        head[11] = NW as f32;
        head[16] = s.mx;
        head[17] = s.mp;
        head[18] = s.dx;
        head[19] = s.dp;
        head[20] = s.dx * s.dp;
        head[21] = s.stage as f32;
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&head[..8]));
        gpu.queue.write_buffer(&r.state, 40, bytemuck::cast_slice(&head[10..12]));
        gpu.queue.write_buffer(&r.state, 64, bytemuck::cast_slice(&head[16..24]));
        let mut psi = vec![0.0f32; 2 * N];
        for (i, c) in s.psi.iter().enumerate() {
            set(&mut psi, 2 * i, c.re);
            set(&mut psi, 2 * i + 1, c.im);
        }
        gpu.queue.write_buffer(&r.state, (PB * 4) as u64, bytemuck::cast_slice(&psi));
        let mut marg = vec![0.0f32; 2 * NW];
        for i in 0..NW {
            let g = i + 128;
            set(&mut marg, i, s.psi.get(g).map_or(0.0, |c| c.norm2()));
            let p = -6.0 + (i as f32 + 0.5) * 12.0 / NW as f32;
            set(&mut marg, NW + i, s.phi2(p));
        }
        gpu.queue.write_buffer(&r.state, (QB * 4) as u64, bytemuck::cast_slice(&marg));
        let m = s.metrics();
        gpu.queue.write_buffer(&r.metrics, 0, bytemuck::cast_slice(&[m.loss, m.accuracy, m.step, m.event, m.extra[0], m.extra[1], m.extra[2]]));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("quanten wigner"), timestamp_writes: None });
        for (i, n) in [(0usize, (NW as u32, 1)), (1, (M.div_ceil(8) as u32, M.div_ceil(8) as u32)), (2, (1, 1))] {
            if let Some((p, g)) = r.pipes.get(i) {
                pass.set_pipeline(p);
                pass.set_bind_group(0, g, &[]);
                pass.dispatch_workgroups(n.0, n.1, 1);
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

/// The state evolves on the CPU (512 points); its Wigner function is
/// computed on the GPU each frame.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Wigner { sim: Unschaerfe::fresh(), res: None }))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_product_never_beats_the_bound() {
        let mut a = super::Unschaerfe::fresh();
        let mut t = 0.0;
        let (mut lo, mut hi) = (f32::MAX, 0.0f32);
        while t <= 20.0 {
            a.step_to(t, 20.0);
            let m = a.metrics();
            assert!(m.extra.iter().all(|v| v.is_finite()), "{t} {m:?}");
            assert!(m.loss > -2e-3, "below the bound: {t} {m:?}");
            if t < 10.0 {
                lo = lo.min(m.extra[0]);
                hi = hi.max(m.extra[0]);
            }
            t += 0.1;
        }
        // the squeezed state turns: dx swings from narrow to wide
        assert!(lo < 0.3 && hi > 1.5, "{lo} {hi}");
        // the cat is far above the bound
        assert!(a.metrics().extra[2] > 1.5, "{:?}", a.metrics());
        let mut b = super::Unschaerfe::fresh();
        b.step_to(a.t, 20.0);
        assert_eq!(b.metrics(), a.metrics());
    }

    #[test]
    fn the_norm_holds_and_the_marginal_matches() {
        let mut a = super::Unschaerfe::fresh();
        a.step_to(5.0, 20.0);
        let norm: f32 = a.psi.iter().map(|c| c.norm2()).sum::<f32>() * super::dx();
        // unitary: only f32 rounding in a thousand FFTs moves it
        assert!((norm - 1.0).abs() < 1e-2, "{norm}");
        // |phi(p)|^2 integrates to one too
        let mut s = 0.0;
        for i in 0..400 {
            s += a.phi2(-10.0 + i as f32 * 0.05) * 0.05;
        }
        assert!((s - 1.0).abs() < 0.02, "{s}");
    }

    #[test]
    fn the_wigner_shader_compiles() {
        if let Err(e) = gpu::wgsl::check(include_str!("s07_wigner.wgsl")) {
            panic!("{e}");
        }
    }
}
