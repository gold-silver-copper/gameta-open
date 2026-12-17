//! Scene 03 (netz): the cosmic web, grown by gravity on the GPU. 262,144
//! dark-matter particles (64^3) in a periodic box, a particle-mesh solver
//! on a 128^3 grid: each step deposits the mass (cloud-in-cell), FFTs it,
//! solves Poisson's equation in Fourier space, FFTs back and moves every
//! particle (leapfrog in the expansion factor a, Einstein-de Sitter,
//! comoving coordinates). The start is the Zel'dovich approximation of a
//! Gaussian random field with a CDM-like power spectrum (P ~ k^-2 with a
//! small-scale cutoff, also made by FFT), from a = 0.04 (z = 24) to a = 1:
//! near uniform, then sheets, filaments and halos. The camera flies through
//! the (periodic, so endless) box.
//!
//! gstate: [0..16) camera; from 16 the accumulation picture (960x540 rgb).
//! metrics: loss 1 - collapsed fraction, accuracy the collapsed fraction
//! (particles in cells 20x denser than the mean), step PM steps, event a
//! pulse each step, extra [a, linear sigma, redshift, densest cell / mean].

use super::s00::{self, Pass, buffer, passes, run, ss};
use crate::sets::ki::compute::Compute;

pub const G: u32 = 128;
pub const NP: u32 = 64 * 64 * 64;
pub const A0: f32 = 0.04;
pub const STEPS: u32 = 200;
/// The linear density contrast's rms at a = 1 (on the cutoff scale).
pub const SIGMA: f32 = 3.0;

/// WGSL of the PM solver; `extra` is appended (the splat).
pub const PM: &str = r#"
@group(0) @binding(0) var<storage, read_write> pos: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> vel: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> rho: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> cx: array<vec2<f32>>;
@group(0) @binding(4) var<storage, read_write> st: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> sim: array<f32>;
@group(0) @binding(6) var<storage, read_write> mt: array<f32>;
const G: u32 = 128u;
const GG: u32 = 2097152u;
const NP: u32 = 262144u;
const FIXM: f32 = 1024.0;
// sim: 0 a, 1 dln a, 2 steps, 3 amplitude, 4 a0, 5 densest
fn gi(x: i32, y: i32, z: i32) -> u32 {
    return u32(x & 127) + G * (u32(y & 127) + G * u32(z & 127));
}
fn kv(i: u32) -> vec3<f32> {
    let c = vec3<u32>(i % G, (i / G) % G, i / (G * G));
    let s = vec3<f32>(c) - select(vec3<f32>(0.0), vec3<f32>(128.0), c >= vec3<u32>(64u));
    return s * (6.2831853 / 128.0);
}
fn k2eff(k: vec3<f32>) -> f32 {
    let s = 2.0 * sin(k * 0.5);
    return dot(s, s);
}

@compute @workgroup_size(256)
fn ic_noise(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < GG) { cx[id.x] = vec2<f32>(gau(id.x, 11u), 0.0); }
}
// The potential of the initial field: Phi_k = -delta_k / k^2, delta_k the
// noise shaped by sqrt(P(k)), P ~ k^-2 exp(-2 k^2).
@compute @workgroup_size(256)
fn ic_filter(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= GG) { return; }
    let k = kv(i);
    let kk = dot(k, k);
    if (kk <= 0.0) { cx[i] = vec2<f32>(0.0); return; }
    let km = sqrt(kk);
    let p = sim[3] * pow(km, -1.0) * exp(-kk / 1.0);
    cx[i] = cx[i] * (-p / k2eff(k));
}
fn phi(x: i32, y: i32, z: i32) -> f32 { return cx[gi(x, y, z)].x; }
// Zel'dovich: x = q + D psi, p = a^2 dx/dt = a^1.5 psi (EdS, H0 = 1).
@compute @workgroup_size(256)
fn ic_place(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= NP) { return; }
    let q = vec3<i32>(i32(i % 64u), i32((i / 64u) % 64u), i32(i / 4096u)) * 2;
    let psi = -0.5 * vec3<f32>(
        phi(q.x + 1, q.y, q.z) - phi(q.x - 1, q.y, q.z),
        phi(q.x, q.y + 1, q.z) - phi(q.x, q.y - 1, q.z),
        phi(q.x, q.y, q.z + 1) - phi(q.x, q.y, q.z - 1));
    let a = sim[4];
    let x = vec3<f32>(q) + 0.5 + a * psi;
    pos[i] = vec4<f32>(x - 128.0 * floor(x / 128.0), 0.0);
    vel[i] = vec4<f32>(pow(a, 1.5) * psi, 0.0);
    if (i == 0u) { sim[0] = a; sim[2] = 0.0; sim[5] = 1.0; }
}
@compute @workgroup_size(256)
fn clear_rho(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < GG + 16u) { atomicStore(&rho[id.x], 0u); }
}
// Cloud in cell: each particle's unit mass shared by the 8 nearest nodes.
@compute @workgroup_size(256)
fn deposit(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= NP) { return; }
    let x = pos[i].xyz - 0.5;
    let b = floor(x);
    let f = x - b;
    let c = vec3<i32>(b);
    for (var n = 0; n < 8; n++) {
        let o = vec3<i32>(n & 1, (n >> 1) & 1, (n >> 2) & 1);
        let w = mix(1.0 - f, f, vec3<f32>(o));
        atomicAdd(&rho[gi(c.x + o.x, c.y + o.y, c.z + o.z)], u32(w.x * w.y * w.z * FIXM + 0.5));
    }
}
// delta = rho / mean - 1 (the mean is 1/8 a cell).
@compute @workgroup_size(256)
fn to_delta(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < GG) { cx[id.x] = vec2<f32>(f32(atomicLoad(&rho[id.x])) / (FIXM * 0.125) - 1.0, 0.0); }
}
// Poisson: laplacian phi = 1.5 delta / a (Omega_m = 1).
@compute @workgroup_size(256)
fn green(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= GG) { return; }
    let k = kv(i);
    let kk = k2eff(k);
    if (kk <= 0.0) { cx[i] = vec2<f32>(0.0); return; }
    cx[i] = cx[i] * (-1.5 / (sim[0] * kk));
}
fn grad(x: i32, y: i32, z: i32) -> vec3<f32> {
    return 0.5 * vec3<f32>(
        phi(x + 1, y, z) - phi(x - 1, y, z),
        phi(x, y + 1, z) - phi(x, y - 1, z),
        phi(x, y, z + 1) - phi(x, y, z - 1));
}
// Kick and drift: dp/da = -grad phi sqrt(a), dx/da = p / a^1.5.
@compute @workgroup_size(256)
fn move_it(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= NP) { return; }
    let a = sim[0];
    let da = a * sim[1];
    let x = pos[i].xyz - 0.5;
    let b = floor(x);
    let f = x - b;
    let c = vec3<i32>(b);
    var g = vec3<f32>(0.0);
    for (var n = 0; n < 8; n++) {
        let o = vec3<i32>(n & 1, (n >> 1) & 1, (n >> 2) & 1);
        let w = mix(1.0 - f, f, vec3<f32>(o));
        g += grad(c.x + o.x, c.y + o.y, c.z + o.z) * (w.x * w.y * w.z);
    }
    var p = vel[i].xyz - g * da * sqrt(a);
    var y = pos[i].xyz + p * da / pow(a + 0.5 * da, 1.5);
    y = y - 128.0 * floor(y / 128.0);
    vel[i] = vec4<f32>(p, 0.0);
    pos[i] = vec4<f32>(y, pos[i].w);
}
@compute @workgroup_size(1)
fn clock() {
    let a = sim[0];
    sim[0] = min(a * exp(sim[1]), 1.0);
    sim[2] = sim[2] + 1.0;
}
@compute @workgroup_size(1)
fn measure() {
    let n = f32(atomicLoad(&rho[GG]));
    mt[0] = 1.0 - n / f32(NP);
    mt[1] = n / f32(NP);
    mt[4] = sim[0];
    mt[7] = f32(atomicLoad(&rho[GG + 1u])) / (FIXM * 0.125);
    atomicStore(&rho[GG], 0u);
    atomicStore(&rho[GG + 1u], 0u);
}
fn dens(p: vec3<f32>) -> f32 {
    let c = vec3<i32>(floor(p));
    return f32(atomicLoad(&rho[gi(c.x, c.y, c.z)])) / (FIXM * 0.125);
}
"#;

const SPLAT03: &str = r#"
// Every particle into the picture, the box wrapped round the camera (it
// is periodic: the web goes on for ever), coloured by the density round it.
fn web_col(d: f32) -> vec3<f32> {
    let l = log2(1.0 + d);
    let cold = vec3<f32>(0.2, 0.32, 0.9);
    let mid = vec3<f32>(0.45, 0.6, 1.0);
    let hot = vec3<f32>(1.0, 0.75, 0.45);
    let white = vec3<f32>(1.0, 0.95, 0.9);
    var c = mix(cold, mid, smoothstep(0.5, 3.0, l));
    c = mix(c, hot, smoothstep(3.0, 5.5, l));
    c = mix(c, white, smoothstep(5.5, 8.0, l));
    return c * (0.9 + 0.1 * l);
}
@compute @workgroup_size(256)
fn draw(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= NP) { return; }
    let c = cam();
    var d = pos[i].xyz - c.eye;
    d = d - 128.0 * round(d / 128.0);
    let r = length(d);
    let fade = smoothstep(63.0, 34.0, r) * smoothstep(0.3, 2.0, r);
    let dn = dens(pos[i].xyz);
    if (dn > 20.0) { atomicAdd(&rho[GG], 1u); }
    atomicMax(&rho[GG + 1u], u32(dn * FIXM * 0.125));
    if (fade <= 0.0) { return; }
    splat(c.eye + d, web_col(dn) * fade * 1.4 * st_gain(), 0.12, c);
}
fn st_gain() -> f32 { return sf(8u); }
"#;

/// The camera's flight through the box at t of len: eye, fov, at.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    // a long glide along a gently curving line; it slows while the web
    // forms, then speeds up through it
    let u = t * 3.2 + 14.0 * ss(0.6, 1.0, s);
    let eye = [64.0 + u, 60.0 + 9.0 * (u * 0.05).sin(), 40.0 + u * 0.55 + 7.0 * (u * 0.037).cos()];
    let dir = [1.0, 0.45 * (u * 0.05).cos() - 0.15, 0.55 - 0.26 * (u * 0.037).sin()];
    let at = [eye[0] + dir[0] * 10.0, eye[1] + dir[1] * 10.0, eye[2] + dir[2] * 10.0];
    [eye[0], eye[1], eye[2], 1.15, at[0], at[1], at[2], 0.0]
}

/// The amplitude that gives the linear field rms SIGMA at a = 1 (Parseval
/// over the same discrete k grid as the GPU's filter).
pub fn amplitude() -> f32 {
    let mut sum = 0.0f64;
    let k0 = std::f64::consts::TAU / G as f64;
    for x in 0..G {
        for y in 0..G {
            for z in 0..G {
                let w = |c: u32| if c >= G / 2 { c as f64 - G as f64 } else { c as f64 } * k0;
                let kk = w(x).powi(2) + w(y).powi(2) + w(z).powi(2);
                if kk > 0.0 {
                    sum += kk.powf(-1.0) * (-2.0 * kk).exp();
                }
            }
        }
    }
    // var(delta) = mean over k of A^2 k^-2 exp(-2 k^2) (unit white noise)
    let var1 = sum / (G as f64).powi(3);
    (SIGMA as f64 / var1.sqrt()) as f32
}

/// How many PM steps should be done at t of len.
pub fn steps_at(t: f32, len: f32) -> u32 {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    (STEPS as f32 * ss(0.05, 0.78, s).powf(0.8)).round() as u32
}

struct Res {
    state: wgpu::Buffer,
    sim: wgpu::Buffer,
    metrics: wgpu::Buffer,
    passes: Vec<Pass>,
}

#[derive(Default)]
pub struct Netz {
    r: Option<Res>,
    done: u32,
    last: f32,
    fresh: bool,
    amp: f32,
}

pub const ENTRIES: [&str; 16] =
    ["ic_noise", "ic_filter", "ic_place", "clear_rho", "deposit", "to_delta", "green", "move_it", "clock", "measure", "fx", "fy", "fz", "ix", "iy", "iz"];

/// The PM solver's WGSL with its six FFT passes.
pub fn pm_src(extra: &str) -> String {
    let mut s = format!("{}{PM}{}{extra}", s00::COMMON, s00::SPLAT);
    for (name, addr) in [("x", "j + N * a + N * N * b"), ("y", "a + N * j + N * N * b"), ("z", "a + N * b + N * N * j")] {
        s += &s00::fft(&format!("f{name}"), "cx", G, addr, false);
        s += &s00::fft(&format!("i{name}"), "cx", G, addr, true);
    }
    s
}

/// The solver's buffers: pos, vel, rho, cx, then the caller's state, sim, metrics.
pub fn pm_buffers(gpu: &gpu::Gpu) -> [wgpu::Buffer; 4] {
    [
        buffer(gpu, "kosmos pm pos", NP as usize * 4, &[]),
        buffer(gpu, "kosmos pm vel", NP as usize * 4, &[]),
        buffer(gpu, "kosmos pm rho", (G * G * G + 16) as usize, &[]),
        buffer(gpu, "kosmos pm grid", (G * G * G * 2) as usize, &[]),
    ]
}

/// Records the start: the Gaussian field, its potential, the particles placed.
pub fn pm_start(enc: &mut wgpu::CommandEncoder, p: &[Pass]) {
    let gg = G * G * G / 256;
    run(enc, p.get(0), gg, 1);
    for f in 10..13 {
        run(enc, p.get(f), G, G);
    }
    run(enc, p.get(1), gg, 1);
    for f in 13..16 {
        run(enc, p.get(f), G, G);
    }
    run(enc, p.get(2), NP / 256, 1);
    run(enc, p.get(3), gg + 1, 1);
    run(enc, p.get(4), NP / 256, 1);
}

/// Records one PM step (the deposit at its end colours the particles).
pub fn pm_step(enc: &mut wgpu::CommandEncoder, p: &[Pass]) {
    let gg = G * G * G / 256;
    run(enc, p.get(5), gg, 1);
    for f in 10..13 {
        run(enc, p.get(f), G, G);
    }
    run(enc, p.get(6), gg, 1);
    for f in 13..16 {
        run(enc, p.get(f), G, G);
    }
    run(enc, p.get(7), NP / 256, 1);
    run(enc, p.get(8), 1, 1);
    run(enc, p.get(3), gg + 1, 1);
    run(enc, p.get(4), NP / 256, 1);
}

impl Compute for Netz {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        self.amp = amplitude();
        let [pos, vel, rho, cx] = pm_buffers(gpu);
        let state = buffer(gpu, "kosmos netz state", (s00::HEAD + s00::AW * s00::AH * 3) as usize, &[]);
        let dlna = (1.0 / A0).ln() / STEPS as f32;
        let sim = buffer(gpu, "kosmos netz sim", 16, &[A0, dlna, 0.0, self.amp, A0, 1.0]);
        let metrics = buffer(gpu, "kosmos netz metrics", 8, &[]);
        let mut entries = ENTRIES.to_vec();
        entries.extend(["clear", "draw"]);
        let passes = passes(gpu, "kosmos netz", &pm_src(SPLAT03), &entries, &[&pos, &vel, &rho, &cx, &state, &sim, &metrics]);
        self.r = Some(Res { state, sim, metrics, passes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.r else { return };
        if self.fresh || t < self.last {
            let dlna = (1.0 / A0).ln() / STEPS as f32;
            gpu.queue.write_buffer(&r.sim, 0, bytemuck::cast_slice(&[A0, dlna, 0.0, self.amp, A0, 1.0]));
            pm_start(enc, &r.passes);
            self.done = 0;
            self.fresh = false;
        }
        self.last = t;
        let want = steps_at(t, len);
        let mut budget = 3;
        while self.done < want && budget > 0 {
            pm_step(enc, &r.passes);
            self.done += 1;
            budget -= 1;
        }
        let mut cam = camera(t, len);
        // the exposure: the gain falls as the mass gathers into bright knots
        let a = A0 * ((1.0 / A0).ln() * self.done as f32 / STEPS as f32).exp();
        cam[7] = 0.0;
        let head = [cam[0], cam[1], cam[2], cam[3], cam[4], cam[5], cam[6], cam[7], 1.0 / (1.0 + 2.0 * a), 0.0];
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&head));
        run(enc, r.passes.get(16), s00::CLEAR_GROUPS, 1);
        run(enc, r.passes.get(17), NP / 256, 1);
        run(enc, r.passes.get(9), 1, 1);
        let ev = if want > self.done || self.done == 0 { 0.0 } else { 1.0 - (t * 4.0).fract() };
        gpu.queue.write_buffer(&r.metrics, 8, bytemuck::cast_slice(&[self.done as f32, ev]));
        gpu.queue.write_buffer(&r.metrics, 20, bytemuck::cast_slice(&[SIGMA * a, 1.0 / a - 1.0]));
    }

    fn state(&self) -> &wgpu::Buffer {
        match &self.r {
            Some(r) => &r.state,
            None => s00::unopened(),
        }
    }

    fn metrics(&self) -> &wgpu::Buffer {
        match &self.r {
            Some(r) => &r.metrics,
            None => s00::unopened(),
        }
    }
}

/// The score's stand-in: linear theory on the same clock. The growth
/// factor (D = a in EdS), the linear rms, and the Press-Schechter collapsed
/// fraction erfc(1.686 / (sqrt 2 sigma)).
pub struct Linear {
    a: f32,
    steps: u32,
}

pub fn erfc(x: f32) -> f32 {
    // Abramowitz-Stegun 7.1.26
    let t = 1.0 / (1.0 + 0.327_591_1 * x.abs());
    let y = t * (0.254_829_6 + t * (-0.284_496_7 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4)))) * (-x * x).exp();
    if x >= 0.0 { y } else { 2.0 - y }
}

impl super::Sim for Linear {
    fn step_to(&mut self, t: f32, len: f32) {
        self.steps = steps_at(t, len);
        self.a = A0 * ((1.0 / A0).ln() * self.steps as f32 / STEPS as f32).exp();
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let sigma = SIGMA * self.a;
        let f = erfc(1.686 / (std::f32::consts::SQRT_2 * sigma));
        super::Metrics { loss: 1.0 - f, accuracy: f, step: self.steps as f32, event: 0.0, extra: [self.a, sigma, 1.0 / self.a - 1.0, 1.0 + sigma] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Linear { a: A0, steps: 0 })
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Netz::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn structure_grows_and_is_deterministic() {
        let mut s = super::new();
        s.step_to(1.0, 20.0);
        let early = s.metrics();
        s.step_to(19.0, 20.0);
        let late = s.metrics();
        assert!(late.accuracy > early.accuracy && late.extra[0] > 0.99 && early.extra[0] < 0.1, "{early:?} {late:?}");
        assert!(late.loss.is_finite() && late.accuracy.is_finite());
        let mut b = super::new();
        b.step_to(19.0, 20.0);
        assert_eq!(b.metrics(), late);
        let amp = super::amplitude();
        assert!(amp.is_finite() && amp > 0.0);
    }
}
