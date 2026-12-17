//! Scene 11 (finale): life. LENIA, Bert Chan's continuous cellular
//! automaton, with Orbium's published rule: a field A of 0..1 on a torus,
//! each step convolved with a smooth ring kernel K (the bump
//! exp(4 − 1/(r(1−r))) out to R = 13 cells, normalised) and grown by
//! G(u) = 2·exp(−(u − μ)²/2σ²) − 1: A += G(K∗A)/T, clipped to 0..1, with
//! μ = 0.15, σ = 0.015, T = 10. Seeded with the published Orbium itself.
//!
//! The film runs it on the GPU on a 512×512 torus, fifty steps a second:
//! a shoal of 72 Orbia migrating, four strays against it, meeting, eating
//! one another or dying. Towards the end dt eases to nothing, so all of it
//! comes to rest on the last downbeat. The CPU Sim is the same rule on a
//! 64×64 torus with two Orbia, for the score (and the tests): what it
//! measures (how much the field still changes) is what the GPU measures.

use seed::Rng;

use crate::sets::ki::compute::{self, Compute};

// ---------- shared GPU helpers (scenes 08-11) ----------

/// A bind group of `bufs` (binding, buffer) for group 0 of `p`'s auto layout.
pub fn bind(gpu: &gpu::Gpu, p: &wgpu::ComputePipeline, bufs: &[(u32, &wgpu::Buffer)]) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> = bufs.iter().map(|(b, buf)| wgpu::BindGroupEntry { binding: *b, resource: buf.as_entire_binding() }).collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &p.get_bind_group_layout(0), entries: &entries })
}

/// One compute pass: `p` with `bg`, `n` workgroups.
pub fn pass(enc: &mut wgpu::CommandEncoder, p: &wgpu::ComputePipeline, bg: &wgpu::BindGroup, n: [u32; 3]) {
    let mut c = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: None });
    c.set_pipeline(p);
    c.set_bind_group(0, bg, &[]);
    c.dispatch_workgroups(n[0], n[1], n[2]);
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---------- Lenia: Orbium's rule ----------

/// Orbium unicaudatus, as Bert Chan published it (the Lenia tutorial's
/// "orbium": R = 13, T = 10, m = 0.15, s = 0.015, b = [1]): 20x20 cells,
/// row by row, gliding towards -y... as it lies here.
#[rustfmt::skip]
const ORBIUM: [[f32; 20]; 20] = [
    [0.0,0.0,0.0,0.0,0.0,0.0,0.1,0.14,0.1,0.0,0.0,0.03,0.03,0.0,0.0,0.3,0.0,0.0,0.0,0.0],
    [0.0,0.0,0.0,0.0,0.0,0.08,0.24,0.3,0.3,0.18,0.14,0.15,0.16,0.15,0.09,0.2,0.0,0.0,0.0,0.0],
    [0.0,0.0,0.0,0.0,0.0,0.15,0.34,0.44,0.46,0.38,0.18,0.14,0.11,0.13,0.19,0.18,0.45,0.0,0.0,0.0],
    [0.0,0.0,0.0,0.0,0.06,0.13,0.39,0.5,0.5,0.37,0.06,0.0,0.0,0.0,0.02,0.16,0.68,0.0,0.0,0.0],
    [0.0,0.0,0.0,0.11,0.17,0.17,0.33,0.4,0.38,0.28,0.14,0.0,0.0,0.0,0.0,0.0,0.18,0.42,0.0,0.0],
    [0.0,0.0,0.09,0.18,0.13,0.06,0.08,0.26,0.32,0.32,0.27,0.0,0.0,0.0,0.0,0.0,0.0,0.82,0.0,0.0],
    [0.27,0.0,0.16,0.12,0.0,0.0,0.0,0.25,0.38,0.44,0.45,0.34,0.0,0.0,0.0,0.0,0.0,0.22,0.17,0.0],
    [0.0,0.07,0.2,0.02,0.0,0.0,0.0,0.31,0.48,0.57,0.6,0.57,0.0,0.0,0.0,0.0,0.0,0.0,0.49,0.0],
    [0.0,0.59,0.19,0.0,0.0,0.0,0.0,0.2,0.57,0.69,0.76,0.76,0.49,0.0,0.0,0.0,0.0,0.0,0.36,0.0],
    [0.0,0.58,0.19,0.0,0.0,0.0,0.0,0.0,0.67,0.83,0.9,0.92,0.87,0.12,0.0,0.0,0.0,0.0,0.22,0.07],
    [0.0,0.0,0.46,0.0,0.0,0.0,0.0,0.0,0.7,0.93,1.0,1.0,1.0,0.61,0.0,0.0,0.0,0.0,0.18,0.11],
    [0.0,0.0,0.82,0.0,0.0,0.0,0.0,0.0,0.47,1.0,1.0,0.98,1.0,0.96,0.27,0.0,0.0,0.0,0.19,0.1],
    [0.0,0.0,0.46,0.0,0.0,0.0,0.0,0.0,0.25,1.0,1.0,0.84,0.92,0.97,0.54,0.14,0.04,0.1,0.21,0.05],
    [0.0,0.0,0.0,0.4,0.0,0.0,0.0,0.0,0.09,0.8,1.0,0.82,0.8,0.85,0.63,0.31,0.18,0.19,0.2,0.01],
    [0.0,0.0,0.0,0.36,0.1,0.0,0.0,0.0,0.05,0.54,0.86,0.79,0.74,0.72,0.6,0.39,0.28,0.24,0.13,0.0],
    [0.0,0.0,0.0,0.01,0.3,0.07,0.0,0.0,0.08,0.36,0.64,0.7,0.64,0.6,0.51,0.39,0.29,0.19,0.04,0.0],
    [0.0,0.0,0.0,0.0,0.1,0.24,0.14,0.1,0.15,0.29,0.45,0.53,0.52,0.46,0.4,0.31,0.21,0.08,0.0,0.0],
    [0.0,0.0,0.0,0.0,0.0,0.08,0.21,0.21,0.22,0.29,0.36,0.39,0.37,0.33,0.26,0.18,0.09,0.0,0.0,0.0],
    [0.0,0.0,0.0,0.0,0.0,0.0,0.03,0.13,0.19,0.22,0.24,0.24,0.23,0.18,0.13,0.05,0.0,0.0,0.0,0.0],
    [0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.02,0.06,0.08,0.09,0.07,0.05,0.01,0.0,0.0,0.0,0.0,0.0],
];

/// The kernel's radius in cells (Orbium's R).
pub const R: i32 = 13;
const MU: f32 = 0.15;
const SIGMA: f32 = 0.015;
/// One step's time: 1/T, T = 10.
const DT: f32 = 0.1;

/// dt now: full, easing to nothing over the last part (stillness at the end).
pub fn dt_at(t: f32, len: f32) -> f32 {
    DT * (1.0 - smooth(0.78 * len, 0.95 * len, t))
}

/// The kernel's non-zero taps (dx, dy, weight): the bump
/// exp(4 − 1/(r(1−r))) of r = |d|/R on the open unit disc, summing to 1.
pub fn taps() -> Vec<[f32; 3]> {
    let mut k = Vec::new();
    for y in -R..=R {
        for x in -R..=R {
            let d = ((x * x + y * y) as f32).sqrt() / R as f32;
            if d > 0.0 && d < 1.0 {
                let v = (4.0 - 1.0 / (d * (1.0 - d))).exp();
                if v > 1e-7 {
                    k.push([x as f32, y as f32, v]);
                }
            }
        }
    }
    let sum: f32 = k.iter().map(|t| t[2]).sum();
    for t in &mut k {
        t[2] /= sum;
    }
    k
}

fn growth(u: f32) -> f32 {
    2.0 * (-(u - MU) * (u - MU) / (2.0 * SIGMA * SIGMA)).exp() - 1.0
}

/// The published Orbium's cell at (x, y) of its 20x20 (0 outside), bilinear.
fn orbium_at(x: f32, y: f32) -> f32 {
    let cell = |i: i32, j: i32| -> f32 {
        if i < 0 || j < 0 {
            return 0.0;
        }
        ORBIUM.get(j as usize).and_then(|r| r.get(i as usize)).copied().unwrap_or(0.0)
    };
    let (fx, fy) = (x.floor(), y.floor());
    let (i, j) = (fx as i32, fy as i32);
    let (a, b) = (x - fx, y - fy);
    let top = cell(i, j) * (1.0 - a) + cell(i + 1, j) * a;
    let bot = cell(i, j + 1) * (1.0 - a) + cell(i + 1, j + 1) * a;
    top * (1.0 - b) + bot * b
}

/// Stamps an Orbium centred at (cx, cy) of an n×n torus, turned by `angle`
/// (the kernel is round, so a turned Orbium is an Orbium).
fn stamp(a: &mut [f32], n: usize, cx: f32, cy: f32, angle: f32) {
    let (s, c) = angle.sin_cos();
    for dy in -15..=15 {
        for dx in -15..=15 {
            let (px, py) = (dx as f32, dy as f32);
            // back into the pattern's own frame (its centre at 9.5, 9.5)
            let ox = c * px + s * py + 9.5;
            let oy = -s * px + c * py + 9.5;
            let v = orbium_at(ox, oy);
            if v > 0.0 {
                let x = ((cx.round() as i64 + dx as i64).rem_euclid(n as i64)) as usize;
                let y = ((cy.round() as i64 + dy as i64).rem_euclid(n as i64)) as usize;
                if let Some(o) = a.get_mut(y * n + x) {
                    *o = o.max(v);
                }
            }
        }
    }
}

/// The heading (radians, in x-y cells) an unturned Orbium glides in.
const HEADING: f32 = 1.19;

/// A school of Orbia: centre (cells), columns, rows, the heading they all
/// glide in (radians: 0 is +x, π/2 is +y).
type School = (f32, f32, usize, usize, f32, f32);

/// Stamps each school's Orbia on an n×n torus, a little jittered.
fn schools(n: usize, s: &[School], seed: u64) -> Vec<f32> {
    let mut a = vec![0.0f32; n * n];
    let mut rng = Rng::new(seed);
    for &(cx, cy, cols, rows, h, sp) in s {
        let (sn, cs) = h.sin_cos();
        for r in 0..rows {
            for c in 0..cols {
                // across (along the heading's normal) and along, staggered
                let u = (c as f32 - (cols as f32 - 1.0) * 0.5 + 0.5 * (r % 2) as f32) * sp;
                let v = (r as f32 - (rows as f32 - 1.0) * 0.5) * sp;
                let x = cx + cs * v - sn * u + rng.range(-3.0, 3.0);
                let y = cy + sn * v + cs * u + rng.range(-3.0, 3.0);
                stamp(&mut a, n, x, y, h + std::f32::consts::PI - HEADING + rng.range(-0.06, 0.06));
            }
        }
    }
    a
}

/// The GPU world (512 cells): a great shoal of 72 Orbia migrating east by a
/// little south, and four strays swimming against it. Run on the CPU with
/// this very rule it holds for 1200 steps: strays and the shoal's edges
/// meet, one eats the other or both die (76 creatures fall to about 48),
/// and no crash runs away into the worm-maze that denser crowds of Orbia
/// grow (a 108-strong grid of crossing streams did, from step 125).
fn migration() -> Vec<School> {
    vec![
        (256.0, 256.0, 9, 8, 0.2, 46.0),
        (60.0, 60.0, 1, 1, 2.0, 1.0),
        (300.0, 80.0, 1, 1, 1.9, 1.0),
        (430.0, 200.0, 1, 1, 2.2, 1.0),
        (180.0, 470.0, 1, 1, -1.3, 1.0),
    ]
}

/// The CPU stand-in's torus (the score's and the tests'): the same rule.
const CN: usize = 64;
/// CPU steps a second of film.
const RATE: f32 = 10.0;

pub struct Lenia {
    a: Vec<f32>,
    k: Vec<(i32, i32, f32)>,
    steps: usize,
    t: f32,
    change: f32,
    mass: f32,
    event: f32,
    dt: f32,
}

impl Lenia {
    fn fresh() -> Lenia {
        let k = taps().iter().map(|t| (t[0] as i32, t[1] as i32, t[2])).collect();
        Lenia { a: schools(CN, &[(18.0, 30.0, 1, 1, 0.0, 1.0), (46.0, 18.0, 1, 1, 2.3, 1.0)], 1111), k, steps: 0, t: 0.0, change: 0.0, mass: 0.0, event: 0.0, dt: DT }
    }
    fn step(&mut self, dt: f32) {
        let n = CN as i32;
        let mut next = vec![0.0f32; CN * CN];
        let mut change = 0.0;
        for y in 0..n {
            for x in 0..n {
                let mut u = 0.0;
                for &(dx, dy, w) in &self.k {
                    let q = (((y + dy).rem_euclid(n)) * n + (x + dx).rem_euclid(n)) as usize;
                    u += w * self.a.get(q).copied().unwrap_or(0.0);
                }
                let i = (y * n + x) as usize;
                let c = self.a.get(i).copied().unwrap_or(0.0);
                let v = (c + dt * growth(u)).clamp(0.0, 1.0);
                change += (v - c).abs();
                if let Some(o) = next.get_mut(i) {
                    *o = v;
                }
            }
        }
        self.a = next;
        self.change = change / (CN * CN) as f32;
        self.mass = self.a.iter().sum::<f32>() / (CN * CN) as f32;
        self.steps += 1;
    }
    /// The field's centre of mass on the torus (circular means), cells.
    #[cfg(test)]
    fn centre(&self) -> (f32, f32) {
        let n = CN as f32;
        let (mut sx, mut cx, mut sy, mut cy) = (0.0, 0.0, 0.0, 0.0);
        for (i, v) in self.a.iter().enumerate() {
            let ax = (i % CN) as f32 / n * std::f32::consts::TAU;
            let ay = (i / CN) as f32 / n * std::f32::consts::TAU;
            sx += v * ax.sin();
            cx += v * ax.cos();
            sy += v * ay.sin();
            cy += v * ay.cos();
        }
        let w = |s: f32, c: f32| (s.atan2(c).rem_euclid(std::f32::consts::TAU)) / std::f32::consts::TAU * n;
        (w(sx, cx), w(sy, cy))
    }
}

impl super::Sim for Lenia {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Lenia::fresh();
        }
        let want = (t * RATE) as usize;
        while self.steps < want {
            let dt = dt_at(self.steps as f32 / RATE, len);
            self.step(dt);
        }
        self.t = t;
        self.dt = dt_at(t, len);
        // a pulse on every beat while it lives
        self.event = (1.0 - (t * 2.0).fract()) * (self.dt / DT);
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        super::Metrics {
            loss: self.change * 100.0,
            accuracy: (self.mass * 4.0).min(1.0),
            step: self.steps as f32,
            event: self.event,
            extra: [self.mass, self.dt, 0.0, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Lenia::fresh())
}

// ---------- the GPU Lenia ----------

pub const GN: u32 = 512;
/// GPU steps a second of film, one or two a frame. The state holds the
/// field twice (at 0 and N), stepped back and forth; the step writes where
/// the newest is at 3N, so the scene always draws the newest.
const GPU_RATE: f32 = 50.0;

struct Gpu11 {
    st: wgpu::Buffer,
    prm: [wgpu::Buffer; 2],
    met: wgpu::Buffer,
    p_step: wgpu::ComputePipeline,
    p_sum: wgpu::ComputePipeline,
    p_fin: wgpu::ComputePipeline,
    ab: wgpu::BindGroup,
    ba: wgpu::BindGroup,
    sum: wgpu::BindGroup,
    fin: wgpu::BindGroup,
    ntaps: f32,
}

pub struct LeniaGpu {
    g: Option<Gpu11>,
    t: f32,
    steps: u32,
    fresh: bool,
}

impl Compute for LeniaGpu {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let n = (GN * GN) as usize;
        let st = compute::storage(gpu, "lenia st", n * 3 + 4);
        let k = taps();
        let packed: Vec<f32> = k.iter().flat_map(|t| [t[0], t[1], t[2], 0.0]).collect();
        let kern = compute::storage(gpu, "lenia taps", packed.len());
        gpu.queue.write_buffer(&kern, 0, bytemuck::cast_slice(&packed));
        let prm = [compute::storage(gpu, "lenia prm a", 8), compute::storage(gpu, "lenia prm b", 8)];
        let part = compute::storage(gpu, "lenia part", 512);
        let met = compute::storage(gpu, "lenia met", 8);
        let src = include_str!("s11_lenia.wgsl");
        let p_step = compute::pipeline(gpu, "lenia step", src, "step");
        let p_sum = compute::pipeline(gpu, "lenia sum", src, "sum");
        let p_fin = compute::pipeline(gpu, "lenia fin", src, "fin");
        let ab = bind(gpu, &p_step, &[(0, &st), (1, &kern), (2, &prm[0])]);
        let ba = bind(gpu, &p_step, &[(0, &st), (1, &kern), (2, &prm[1])]);
        let sum = bind(gpu, &p_sum, &[(3, &st), (4, &part)]);
        let fin = bind(gpu, &p_fin, &[(5, &part), (2, &prm[1]), (6, &met)]);
        self.g = Some(Gpu11 { st, prm, met, p_step, p_sum, p_fin, ab, ba, sum, fin, ntaps: k.len() as f32 });
        Ok(())
    }
    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(g) = &self.g else { return };
        if t < self.t || self.fresh {
            self.fresh = false;
            self.steps = 0;
            let mut w = schools(GN as usize, &migration(), 51);
            w.resize(3 * (GN * GN) as usize + 4, 0.0);
            gpu.queue.write_buffer(&g.st, 0, bytemuck::cast_slice(&w));
        }
        self.t = t;
        // single steps on the clock, catching up three a frame at most
        let want = (t * GPU_RATE) as u32;
        let dt = dt_at(self.steps as f32 / GPU_RATE, len);
        // at rest (dt 0) a step changes nothing: none is run
        let run = if dt > 0.0 { want.saturating_sub(self.steps).min(3) } else { 0 };
        let event = (1.0 - (t * 2.0).fract()) * (dt / DT);
        let nn = (GN * GN) as f32;
        let total = (self.steps + run) as f32;
        // [dt, taps, src, dst, step, event]: A -> B, or B -> A
        gpu.queue.write_buffer(&g.prm[0], 0, bytemuck::cast_slice(&[dt, g.ntaps, 0.0, nn, total, event, 0.0, 0.0]));
        gpu.queue.write_buffer(&g.prm[1], 0, bytemuck::cast_slice(&[dt, g.ntaps, nn, 0.0, total, event, 0.0, 0.0]));
        let wg = GN / 16;
        for _ in 0..run {
            let bg = if self.steps % 2 == 0 { &g.ab } else { &g.ba };
            pass(enc, &g.p_step, bg, [wg, wg, 1]);
            self.steps += 1;
        }
        pass(enc, &g.p_sum, &g.sum, [256, 1, 1]);
        pass(enc, &g.p_fin, &g.fin, [1, 1, 1]);
    }
    fn state(&self) -> &wgpu::Buffer {
        // open() always runs before state() is asked for
        match &self.g {
            Some(g) => &g.st,
            None => unreachable_state(),
        }
    }
    fn metrics(&self) -> &wgpu::Buffer {
        match &self.g {
            Some(g) => &g.met,
            None => unreachable_state(),
        }
    }
}

/// state() or metrics() asked before open(): the scene opens its Compute
/// before it binds anything, so this cannot happen; if it did, there is no
/// buffer to lend, and the process stops.
fn unreachable_state() -> ! {
    std::process::abort()
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(LeniaGpu { g: None, t: 0.0, steps: 0, fresh: true }))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    use super::*;

    /// One published Orbium on the CPU torus: it keeps its mass and glides.
    #[test]
    fn an_orbium_glides() {
        let mut l = Lenia::fresh();
        l.a = vec![0.0; CN * CN];
        stamp(&mut l.a, CN, 32.0, 32.0, 0.0);
        let m0: f32 = l.a.iter().sum();
        let c0 = l.centre();
        for i in 0..60 {
            l.step(DT);
            if i % 10 == 9 {
                eprintln!("step {} centre {:?} mass {}", i + 1, l.centre(), l.a.iter().sum::<f32>());
            }
        }
        let m1: f32 = l.a.iter().sum();
        let c1 = l.centre();
        eprintln!("mass {m0} -> {m1}, centre {c0:?} -> {c1:?}");
        assert!((m1 / m0 - 1.0).abs() < 0.3, "{m0} {m1}");
        let d = ((c1.0 - c0.0).powi(2) + (c1.1 - c0.1).powi(2)).sqrt();
        assert!(d > 2.0, "{c0:?} {c1:?}");
    }

    #[test]
    fn lenia_lives_then_comes_to_rest_deterministically() {
        let mut a = super::new();
        a.step_to(3.0, 12.0);
        let l0 = a.metrics().loss;
        assert!(l0 > 0.0 && a.metrics().extra[0] > 0.0, "{:?}", a.metrics());
        a.step_to(12.0, 12.0);
        let m = a.metrics();
        assert!(m.loss < l0 * 0.1 && m.extra[0] > 0.0, "{l0} {m:?}");
        let mut b = super::new();
        b.step_to(12.0, 12.0);
        assert_eq!(m, b.metrics());
    }
}

