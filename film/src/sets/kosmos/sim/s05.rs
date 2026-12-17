//! Scene 05 (kollision): two disc galaxies collide, 98,304 stars and gas
//! clouds each, on the GPU. The method is Toomre & Toomre's (1972), which
//! first explained the Antennae: each galaxy's mass is a dark halo (a
//! Plummer sphere) and the two halos orbit each other under their mutual
//! gravity, with Chandrasekhar dynamical friction draining their orbit so
//! they merge; every star and cloud moves in the field of both halos
//! (leapfrog, thousands of steps). Tides throw out the long tails and the
//! bridge. A quarter of the particles are gas: they are deposited on a
//! 128^3 grid, and each cloud turns into a young star at the Kennicutt-
//! Schmidt rate (per mass ~ rho^0.5, above a threshold), so where the
//! collision compresses the gas a starburst lights up.
//!
//! gstate: [0..16) camera, sim time; from 16 the accumulation picture.
//! metrics: loss the halos' separation, accuracy the fraction of stars
//! still bound near a halo, step, event the star formation rate (scaled to
//! 0..1), extra [stars born, separation, sim time, peak SFR so far].

use super::s00::{self, Pass, buffer, passes, run, ss};
use crate::sets::ki::compute::Compute;
use seed::Rng;

pub const PER: u32 = 98_304;
pub const N: u32 = 2 * PER;
pub const DT: f32 = 0.01;
pub const T_END: f32 = 72.0;
/// Halo mass and Plummer scale.
pub const M: f32 = 1.0;
pub const B: f32 = 0.7;
const SF_EVERY: u32 = 10;

/// The halos' orbit: [x, y, z, vx, vy, vz] for each.
pub type Cores = [[f32; 6]; 2];

pub fn cores0() -> Cores {
    // a near-parabolic approach from 15 apart, pericentre about 1.6
    let r = 15.0f32;
    let v = (2.0 * 2.0 * M / r).sqrt() * 0.92;
    let b = 1.9;
    let vy = v * b / r;
    let vx = -(v * v - vy * vy).max(0.0).sqrt();
    [[r * 0.5, 0.0, 0.0, vx * 0.5, vy * 0.5, 0.0], [-r * 0.5, 0.0, 0.0, -vx * 0.5, -vy * 0.5, 0.0]]
}

fn plummer_rho(r2: f32) -> f32 {
    3.0 * M / (4.0 * std::f32::consts::PI * B * B * B) * (1.0 + r2 / (B * B)).powf(-2.5)
}

/// One step of the halos: their mutual (softened) pull and dynamical
/// friction, a_df = -4 pi ln(Lambda) M rho_other v / (v^3 + v0^3).
pub fn core_step(c: &mut Cores) {
    let d = [c[1][0] - c[0][0], c[1][1] - c[0][1], c[1][2] - c[0][2]];
    let r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let f = M / (r2 + 2.0 * B * B).powf(1.5);
    let dv = [c[1][3] - c[0][3], c[1][4] - c[0][4], c[1][5] - c[0][5]];
    let v = (dv[0] * dv[0] + dv[1] * dv[1] + dv[2] * dv[2]).sqrt();
    let df = 4.0 * std::f32::consts::PI * 3.0 * M * plummer_rho(r2) / (v * v * v + 0.008);
    let [c0, c1] = c;
    for ((v0, v1), (&dk, &dvk)) in c0[3..6].iter_mut().zip(&mut c1[3..6]).zip(d.iter().zip(&dv)) {
        let acc = (dk * f + dvk * df * 0.5) * DT;
        *v0 += acc;
        *v1 -= acc;
    }
    for g in c.iter_mut() {
        let (pos, vel) = g.split_at_mut(3);
        for (p, &v) in pos.iter_mut().zip(vel.iter()) {
            *p += v * DT;
        }
    }
}

const SIM: &str = r#"
@group(0) @binding(0) var<storage, read_write> pos: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> vel: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> rho: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> core: array<f32>;
@group(0) @binding(4) var<storage, read_write> st: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> mt: array<f32>;
const N: u32 = 196608u;
const DT: f32 = 0.01;
const M: f32 = 1.0;
const B: f32 = 0.7;
const GR: u32 = 128u;
const BOX: f32 = 24.0;
// core: [0..6) halo 0, [6..12) halo 1, 12 sim time, 13 steps, 14 sf seed
fn cpos(g: u32) -> vec3<f32> { return vec3<f32>(core[g * 6u], core[g * 6u + 1u], core[g * 6u + 2u]); }
fn pull(x: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    let d = c - x;
    return d * M / pow(dot(d, d) + B * B, 1.5);
}
@compute @workgroup_size(256)
fn stars(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= N) { return; }
    let p = pos[i];
    var v = vel[i].xyz + (pull(p.xyz, cpos(0u)) + pull(p.xyz, cpos(1u))) * DT;
    vel[i] = vec4<f32>(v, vel[i].w);
    pos[i] = vec4<f32>(p.xyz + v * DT, p.w);
}
@compute @workgroup_size(1)
fn cores() {
    let d = cpos(1u) - cpos(0u);
    let r2 = dot(d, d);
    let f = M / pow(r2 + 2.0 * B * B, 1.5);
    let dv = vec3<f32>(core[9] - core[3], core[10] - core[4], core[11] - core[5]);
    let v = length(dv);
    let rh = 3.0 * M / (4.0 * PI * B * B * B) * pow(1.0 + r2 / (B * B), -2.5);
    let df = 4.0 * PI * 3.0 * M * rh / (v * v * v + 0.008);
    for (var k = 0u; k < 3u; k++) {
        core[3u + k] += (d[k] * f + dv[k] * df * 0.5) * DT;
        core[9u + k] += (-d[k] * f - dv[k] * df * 0.5) * DT;
    }
    for (var g = 0u; g < 2u; g++) {
        for (var k = 0u; k < 3u; k++) { core[g * 6u + k] += core[g * 6u + 3u + k] * DT; }
    }
    core[12] += DT;
    core[13] += 1.0;
}
fn cell(x: vec3<f32>) -> i32 {
    let c = vec3<i32>(floor((x + BOX * 0.5) / BOX * f32(GR)));
    if (any(c < vec3<i32>(0)) || any(c >= vec3<i32>(i32(GR)))) { return -1; }
    return c.x + i32(GR) * (c.y + i32(GR) * c.z);
}
@compute @workgroup_size(256)
fn clear_rho(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < GR * GR * GR + 8u) { atomicStore(&rho[id.x], 0u); }
}
// the gas clouds (w = -2) onto the grid
@compute @workgroup_size(256)
fn deposit(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= N || pos[i].w != -2.0) { return; }
    let c = cell(pos[i].xyz);
    if (c >= 0) { atomicAdd(&rho[u32(c)], 1u); }
}
// Kennicutt-Schmidt: a cloud in gas of density rho (clouds a cell) turns
// into a star with probability eps sqrt(rho) dt, above a threshold.
@compute @workgroup_size(256)
fn form(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= N || pos[i].w != -2.0) { return; }
    let c = cell(pos[i].xyz);
    if (c < 0) { return; }
    let n = f32(atomicLoad(&rho[u32(c)]));
    if (n < 14.0) { return; }
    let p = 0.004 * sqrt(n) * DT * 10.0;
    if (rnd(i, u32(core[13])) < p) {
        pos[i].w = core[12];
        atomicAdd(&rho[GR * GR * GR], 1u);
    }
}
@compute @workgroup_size(1)
fn tally() {
    let born = f32(atomicLoad(&rho[GR * GR * GR]));
    mt[4] = mt[4] + born;
    // the rate: births a unit time, smoothed
    mt[3] = mix(mt[3], born / (DT * 10.0), 0.2);
    mt[7] = max(mt[7], mt[3]);
    atomicStore(&rho[GR * GR * GR], 0u);
}
@compute @workgroup_size(1)
fn reset_mt() {
    for (var k = 0u; k < 8u; k++) { mt[k] = 0.0; }
}

// ---- drawing ----
@compute @workgroup_size(256)
fn draw(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= N) { return; }
    let c = cam();
    let p = pos[i];
    let now = core[12];
    let g = vel[i].w;
    var col: vec3<f32>;
    var size = 0.02;
    if (p.w == -2.0) {
        // a gas cloud: faint, dusty blue-grey
        col = vec3<f32>(0.18, 0.22, 0.32) * 0.3;
        size = 0.05;
    } else if (p.w >= 0.0) {
        // a young star: blue-white, fading over a few time units, wrapped
        // at first in its pink HII glow
        let age = now - p.w;
        let hot = exp(-age / 6.0);
        col = mix(vec3<f32>(1.0, 0.85, 0.7) * 0.35, vec3<f32>(0.45, 0.65, 1.0) * 6.0, hot);
        col += vec3<f32>(1.0, 0.25, 0.45) * 3.0 * exp(-age / 1.5);
        size = mix(0.02, 0.09, exp(-age / 1.5));
    } else {
        // an old star: warm, the bulge warmer
        let r = rnd(i, 3u);
        col = mix(vec3<f32>(1.0, 0.72, 0.42), vec3<f32>(0.9, 0.9, 1.0), r * r * r) * 0.5;
        if (p.w < -2.5) { col = vec3<f32>(1.0, 0.75, 0.5) * 0.6; }
    }
    col *= mix(vec3<f32>(1.0), vec3<f32>(0.95, 1.0, 1.08), g);
    splat(p.xyz, col * sf(8u) * 0.035, size, c);
}
"#;

/// The particles at the start: for each galaxy a bulge (w = -3), an
/// exponential disc of stars (w = -1) and of gas (w = -2) on circular
/// orbits in its own halo, the disc tilted. vel.w is the galaxy.
pub fn particles() -> (Vec<f32>, Vec<f32>) {
    let mut r = Rng::new(0x4b4f_4c4c);
    let cs = cores0();
    let mut pos = Vec::with_capacity(N as usize * 4);
    let mut vel = Vec::with_capacity(N as usize * 4);
    // (tilt about x, then about z): Antennae-like, one prograde, one steep
    let tilts = [(0.25f32, 0.3f32), (1.05f32, -0.6f32)];
    for (g, ((ax, az), c)) in tilts.into_iter().zip(cs).enumerate() {
        for i in 0..PER {
            let kind = if i % 10 == 0 { -3.0 } else if i % 4 == 1 { -2.0 } else { -1.0 };
            let (p, v) = if kind < -2.5 {
                // bulge: compact, hot, with a little rotation
                let rr = 0.25 * (r.unit().max(1e-4).powf(-0.6) - 1.0).sqrt().min(4.0) * 0.6;
                let th = (r.range(-1.0, 1.0)).acos();
                let ph = r.range(0.0, std::f32::consts::TAU);
                let p = [rr * th.sin() * ph.cos(), rr * th.cos() * 0.6, rr * th.sin() * ph.sin()];
                let vc = (M * rr * rr / (rr * rr + B * B).powf(1.5)).sqrt();
                let s = 0.5 * vc + 0.05;
                ([p[0], p[1], p[2]], [-p[2] / rr.max(1e-3) * vc * 0.4 + s * r.range(-1.0, 1.0), s * r.range(-1.0, 1.0), p[0] / rr.max(1e-3) * vc * 0.4 + s * r.range(-1.0, 1.0)])
            } else {
                // exponential disc, Rd 0.75, from 0.3 to 3.2
                let mut rr;
                loop {
                    rr = -0.75 * (r.unit().max(1e-6) * r.unit().max(1e-6)).ln();
                    if (0.3..3.2).contains(&rr) {
                        break;
                    }
                }
                let ph = r.range(0.0, std::f32::consts::TAU);
                // two faint spiral arms in the gas
                let ph = if kind == -2.0 && r.unit() < 0.6 { (ph * 0.5).floor() * 0.0 + (if r.unit() < 0.5 { 0.0 } else { std::f32::consts::PI }) + rr * 2.2 + r.range(-0.35, 0.35) } else { ph };
                let h = if kind == -2.0 { 0.015 } else { 0.05 };
                let y = h * (r.unit() + r.unit() + r.unit() - 1.5);
                let vc = (M * rr * rr / (rr * rr + B * B).powf(1.5)).sqrt();
                let disp = if kind == -2.0 { 0.01 } else { 0.04 };
                ([rr * ph.cos(), y, rr * ph.sin()], [-ph.sin() * vc + disp * r.range(-1.0, 1.0), disp * r.range(-1.0, 1.0), ph.cos() * vc + disp * r.range(-1.0, 1.0)])
            };
            let rot = |q: [f32; 3]| {
                let (s, co) = ax.sin_cos();
                let q = [q[0], q[1] * co - q[2] * s, q[1] * s + q[2] * co];
                let (s, co) = az.sin_cos();
                [q[0] * co - q[1] * s, q[0] * s + q[1] * co, q[2]]
            };
            let p = rot(p);
            let v = rot(v);
            pos.extend_from_slice(&[p[0] + c[0], p[1] + c[1], p[2] + c[2], kind]);
            vel.extend_from_slice(&[v[0] + c[3], v[1] + c[4], v[2] + c[5], g as f32]);
        }
    }
    (pos, vel)
}

/// Sim steps done by t of len.
pub fn steps_at(t: f32, len: f32) -> u32 {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    ((T_END / DT) * (s * 0.94 + 0.06 * ss(0.0, 1.0, s))).round() as u32
}

/// The camera: high over the pair, wheeling round, coming in for the burst.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let a = 0.6 + 1.1 * s;
    let r = 12.0 - 4.5 * ss(0.3, 0.75, s) + 2.5 * ss(0.85, 1.0, s);
    let y = 8.0 - 3.0 * ss(0.3, 0.75, s);
    [r * a.sin(), y, r * a.cos(), 0.95, 0.0, -0.5, 0.0, 0.0]
}

struct Res {
    pos: wgpu::Buffer,
    vel: wgpu::Buffer,
    core: wgpu::Buffer,
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    passes: Vec<Pass>,
}

#[derive(Default)]
pub struct Kollision {
    r: Option<Res>,
    done: u32,
    last: f32,
    fresh: bool,
    init: (Vec<f32>, Vec<f32>),
}

fn core_init() -> Vec<f32> {
    let c = cores0();
    let mut v: Vec<f32> = c.iter().flatten().copied().collect();
    v.extend_from_slice(&[0.0, 0.0, 0.0, 0.0]);
    v
}

impl Compute for Kollision {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        self.init = particles();
        let pos = buffer(gpu, "kosmos kollision pos", N as usize * 4, &self.init.0);
        let vel = buffer(gpu, "kosmos kollision vel", N as usize * 4, &self.init.1);
        let rho = buffer(gpu, "kosmos kollision gas", 128 * 128 * 128 + 8, &[]);
        let core = buffer(gpu, "kosmos kollision halos", 16, &core_init());
        let state = buffer(gpu, "kosmos kollision state", (s00::HEAD + s00::AW * s00::AH * 3) as usize, &[]);
        let metrics = buffer(gpu, "kosmos kollision metrics", 8, &[]);
        let src = format!("{}{}{SIM}", s00::COMMON, s00::SPLAT);
        let passes = passes(
            gpu,
            "kosmos kollision",
            &src,
            &["stars", "cores", "clear_rho", "deposit", "form", "tally", "reset_mt", "clear", "draw"],
            &[&pos, &vel, &rho, &core, &state, &metrics],
        );
        self.r = Some(Res { pos, vel, core, state, metrics, passes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.r else { return };
        let p = &r.passes;
        if self.fresh || t < self.last {
            if !self.fresh {
                gpu.queue.write_buffer(&r.pos, 0, bytemuck::cast_slice(&self.init.0));
                gpu.queue.write_buffer(&r.vel, 0, bytemuck::cast_slice(&self.init.1));
                gpu.queue.write_buffer(&r.core, 0, bytemuck::cast_slice(&core_init()));
            }
            run(enc, p.get(6), 1, 1);
            self.done = 0;
            self.fresh = false;
        }
        self.last = t;
        let want = steps_at(t, len);
        let mut budget = 32;
        while self.done < want && budget > 0 {
            run(enc, p.get(0), N / 256, 1);
            run(enc, p.get(1), 1, 1);
            self.done += 1;
            budget -= 1;
            if self.done % SF_EVERY == 0 {
                run(enc, p.get(2), 128 * 128 * 128 / 256 + 1, 1);
                run(enc, p.get(3), N / 256, 1);
                run(enc, p.get(4), N / 256, 1);
                run(enc, p.get(5), 1, 1);
            }
        }
        let cam = camera(t, len);
        let s = (t / len.max(1.0)).clamp(0.0, 1.0);
        let head = [cam[0], cam[1], cam[2], cam[3], cam[4], cam[5], cam[6], cam[7], ss(0.0, 0.08, s)];
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&head));
        run(enc, p.get(7), s00::CLEAR_GROUPS, 1);
        run(enc, p.get(8), N / 256, 1);
        let mut cs = cores0();
        // the separation, from the CPU's copy of the halo orbit (the same
        // equations); cheap enough to redo for the score each frame
        for _ in 0..self.done {
            core_step(&mut cs);
        }
        let d = ((cs[0][0] - cs[1][0]).powi(2) + (cs[0][1] - cs[1][1]).powi(2) + (cs[0][2] - cs[1][2]).powi(2)).sqrt();
        gpu.queue.write_buffer(&r.metrics, 0, bytemuck::cast_slice(&[d, 1.0, self.done as f32]));
        gpu.queue.write_buffer(&r.metrics, 20, bytemuck::cast_slice(&[d, self.done as f32 * DT]));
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

/// The score's stand-in: the halos' orbit (the same equations as the GPU's).
pub struct Orbit {
    c: Cores,
    done: u32,
}

impl super::Sim for Orbit {
    fn step_to(&mut self, t: f32, len: f32) {
        let want = steps_at(t, len);
        if want < self.done {
            *self = Orbit { c: cores0(), done: 0 };
        }
        while self.done < want {
            core_step(&mut self.c);
            self.done += 1;
        }
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let c = &self.c;
        let d = ((c[0][0] - c[1][0]).powi(2) + (c[0][1] - c[1][1]).powi(2) + (c[0][2] - c[1][2]).powi(2)).sqrt();
        let close = (-d / 2.0).exp();
        super::Metrics { loss: d, accuracy: 1.0 - close * 0.3, step: self.done as f32, event: close, extra: [0.0, d, self.done as f32 * DT, close] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Orbit { c: cores0(), done: 0 })
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Kollision::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_halos_meet_and_it_is_deterministic() {
        let mut s = super::new();
        s.step_to(0.0, 20.0);
        let start = s.metrics().loss;
        let mut closest = start;
        for k in 1..=40 {
            s.step_to(k as f32 * 0.5, 20.0);
            let m = s.metrics();
            assert!(m.loss.is_finite());
            closest = closest.min(m.loss);
        }
        assert!(closest < 3.0, "closest {closest} from {start}");
        let mut b = super::new();
        b.step_to(20.0, 20.0);
        assert_eq!(b.metrics(), s.metrics());
        let (p, v) = super::particles();
        assert_eq!(p.len(), super::N as usize * 4);
        assert!(p.iter().chain(&v).all(|x| x.is_finite()));
    }
}
