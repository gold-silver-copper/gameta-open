//! Scene 04 (erste_sterne): the dark ages end. The same particle-mesh
//! universe as scene 03 (s03's solver, the same initial field) is grown on
//! the GPU to z ~ 2 in comoving units scaled for the screen; the gas
//! follows the dark matter. The densest peaks of the density grid (local
//! maxima far above the mean) are where the first stars ignite, the
//! densest first: Population III, a hundred suns each, blue-white. Each
//! blows an ionised (Stromgren) bubble into the neutral hydrogen round it,
//! growing as R = R_s (1 - e^(-t/t_rec))^(1/3); the bubbles grow, touch and
//! merge until the gas between them is ionised: reionisation. Every gas
//! particle is coloured by whether a front has passed it.
//!
//! gstate: [0..16) camera, gain, time, len, star count (12); from 16 the
//! accumulation picture; from STARS the stars (x, y, z, ignition time).
//! metrics: loss the neutral fraction, accuracy the ionised fraction, step
//! stars lit, event a pulse at each ignition, extra [a, stars found,
//! largest bubble radius, ionised fraction].

use super::s00::{self, Pass, buffer, passes, run, ss};
use super::s03;
use crate::sets::ki::compute::Compute;

pub const STARS: u32 = s00::HEAD + s00::AW * s00::AH * 3;
pub const MAXS: u32 = 96;
/// PM steps: to a = 0.5 in this many.
pub const STEPS: u32 = 64;
pub const A_END: f32 = 0.5;
/// When stars may light (fraction of the shot), and the bubble size.
pub const LIGHT: (f32, f32) = (0.16, 0.62);
pub const RS: f32 = 24.0;

const FIRST: &str = r#"
const STARS: u32 = 1555216u;
const MAXS: u32 = 96u;
fn sst(i: u32, v: f32) { atomicStore(&st[i], bitcast<u32>(v)); }
// The star sites: cells denser than 50x the mean that are the densest of
// their 5^3 neighbourhood. Each lights at a time set by its density.
@compute @workgroup_size(256)
fn find(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= GG) { return; }
    let d = f32(atomicLoad(&rho[i])) / (FIXM * 0.125);
    if (d < 50.0) { return; }
    let x = i32(i % G);
    let y = i32((i / G) % G);
    let z = i32(i / (G * G));
    for (var dz = -2; dz <= 2; dz++) {
        for (var dy = -2; dy <= 2; dy++) {
            for (var dx = -2; dx <= 2; dx++) {
                let o = atomicLoad(&rho[gi(x + dx, y + dy, z + dz)]);
                let me = atomicLoad(&rho[i]);
                if (o > me || (o == me && gi(x + dx, y + dy, z + dz) < i)) { return; }
            }
        }
    }
    let k = atomicAdd(&rho[GG + 2u], 1u);
    if (k >= MAXS) { return; }
    // the densest light first: a log scale of the overdensity
    let lt = clamp(1.0 - log(d / 50.0) / log(40.0), 0.0, 1.0);
    let s0 = sf(10u) * 0.16;
    let s1 = sf(10u) * 0.62;
    let p = vec3<f32>(f32(x), f32(y), f32(z)) + 0.5;
    sst(STARS + k * 4u, p.x);
    sst(STARS + k * 4u + 1u, p.y);
    sst(STARS + k * 4u + 2u, p.z);
    sst(STARS + k * 4u + 3u, s0 + (s1 - s0) * lt * lt);
}
@compute @workgroup_size(1)
fn count() {
    sst(12u, f32(min(atomicLoad(&rho[GG + 2u]), MAXS)));
}
@compute @workgroup_size(1)
fn uncount() {
    atomicStore(&rho[GG + 2u], 0u);
    sst(12u, 0.0);
}
fn star(k: u32) -> vec4<f32> {
    return vec4<f32>(sf(STARS + k * 4u), sf(STARS + k * 4u + 1u), sf(STARS + k * 4u + 2u), sf(STARS + k * 4u + 3u));
}
// R(t) of a Stromgren sphere forming: R_s (1 - e^(-t/t_rec))^(1/3)
fn bubble(age: f32) -> f32 {
    if (age <= 0.0) { return 0.0; }
    return RS * pow(1.0 - exp(-age / 2.2), 0.3333);
}
@compute @workgroup_size(256)
fn draw(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= NP) { return; }
    let c = cam();
    let x = pos[i].xyz;
    var d = x - c.eye;
    d = d - 128.0 * round(d / 128.0);
    let r = length(d);
    let fade = smoothstep(63.0, 30.0, r) * smoothstep(0.3, 2.0, r);
    if (fade <= 0.0) { return; }
    let now = sf(9u);
    let n = u32(sf(12u));
    var ion = 0.0;
    var front = 0.0;
    var near = 1e9;
    for (var k = 0u; k < n; k++) {
        let s = star(k);
        let rb = bubble(now - s.w);
        if (rb <= 0.0) { continue; }
        var e = x - s.xyz;
        e = e - 128.0 * round(e / 128.0);
        let l = length(e);
        near = min(near, l);
        ion = max(ion, smoothstep(rb, rb * 0.9, l));
        front = max(front, exp(-pow((l - rb) / (0.06 * rb + 0.4), 2.0)));
    }
    let dn = dens(x);
    let ld = log2(1.0 + dn);
    // neutral hydrogen: a dim, cold green-grey; ionised: nearly clear,
    // a violet haze; the front where atoms recombine: H-alpha red and
    // a little oxygen teal
    let neutral = vec3<f32>(0.32, 0.42, 0.36) * (0.5 + 0.18 * ld);
    let clear = vec3<f32>(0.25, 0.22, 0.55) * 0.35 * (0.4 + 0.2 * ld);
    var col = mix(neutral, clear, ion);
    col += (vec3<f32>(1.0, 0.25, 0.32) * 2.2 + vec3<f32>(0.1, 0.5, 0.45) * 0.6) * front * (1.0 - 0.5 * ion);
    // the star's own halo, lit from inside
    col += vec3<f32>(0.6, 0.75, 1.0) * 3.0 * exp(-near * 0.6) * ion;
    splat(c.eye + d, col * fade * sf(8u), 0.12, c);
    if (ion > 0.5) { atomicAdd(&rho[GG + 3u], 1u); }
}
@compute @workgroup_size(1)
fn tally() {
    let f = f32(atomicLoad(&rho[GG + 3u])) / f32(NP);
    atomicStore(&rho[GG + 3u], 0u);
    mt[0] = 1.0 - f;
    mt[1] = f;
    mt[7] = f;
    mt[4] = sim[0];
    mt[5] = sf(12u);
}
"#;

pub fn steps_at(t: f32, len: f32) -> u32 {
    // most of the growth in the first second (under the fade in), the rest
    // slowly through the shot
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let quick = (t / 0.9).clamp(0.0, 1.0) * 44.0;
    (quick + 20.0 * ss(0.06, 1.0, s)).round() as u32
}

/// The camera: inside the box, drifting and turning slowly, pulling back
/// at the end to see the bubbles merge.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let a = 0.3 + 0.9 * s;
    let r = 26.0 + 30.0 * ss(0.55, 1.0, s);
    let c = [64.0, 64.0, 64.0];
    let eye = [c[0] + r * a.sin(), c[1] + 8.0 + 10.0 * ss(0.55, 1.0, s), c[2] + r * a.cos()];
    [eye[0], eye[1], eye[2], 1.2, c[0], c[1] - 2.0, c[2], 0.0]
}

/// The bubble radius at age `age` (the same law as the GPU's).
pub fn bubble(age: f32) -> f32 {
    if age <= 0.0 { 0.0 } else { RS * (1.0 - (-age / 2.2).exp()).powf(1.0 / 3.0) }
}

struct Res {
    state: wgpu::Buffer,
    sim: wgpu::Buffer,
    metrics: wgpu::Buffer,
    passes: Vec<Pass>,
}

#[derive(Default)]
pub struct Erste {
    r: Option<Res>,
    done: u32,
    found: bool,
    last: f32,
    fresh: bool,
    amp: f32,
}

fn dlna() -> f32 {
    (A_END / s03::A0).ln() / STEPS as f32
}

impl Compute for Erste {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        self.amp = s03::amplitude();
        let [pos, vel, rho, cx] = s03::pm_buffers(gpu);
        let state = buffer(gpu, "kosmos sterne state", (STARS + MAXS * 4) as usize, &[]);
        let sim = buffer(gpu, "kosmos sterne sim", 16, &[s03::A0, dlna(), 0.0, self.amp, s03::A0, 1.0]);
        let metrics = buffer(gpu, "kosmos sterne metrics", 8, &[]);
        let mut entries = s03::ENTRIES.to_vec();
        entries.extend(["clear", "find", "count", "uncount", "draw", "tally"]);
        let src = s03::pm_src(&FIRST.replace("RS *", &format!("{RS:.3} *")));
        let passes = passes(gpu, "kosmos sterne", &src, &entries, &[&pos, &vel, &rho, &cx, &state, &sim, &metrics]);
        self.r = Some(Res { state, sim, metrics, passes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.r else { return };
        let p = &r.passes;
        if self.fresh || t < self.last {
            gpu.queue.write_buffer(&r.sim, 0, bytemuck::cast_slice(&[s03::A0, dlna(), 0.0, self.amp, s03::A0, 1.0]));
            s03::pm_start(enc, p);
            run(enc, p.get(19), 1, 1);
            self.done = 0;
            self.found = false;
            self.fresh = false;
        }
        self.last = t;
        let want = steps_at(t, len);
        let mut budget = 4;
        while self.done < want && budget > 0 {
            s03::pm_step(enc, p);
            self.done += 1;
            budget -= 1;
        }
        let cam = camera(t, len);
        let s = (t / len.max(1.0)).clamp(0.0, 1.0);
        let head = [cam[0], cam[1], cam[2], cam[3], cam[4], cam[5], cam[6], 0.0, 0.9 * ss(0.0, 0.07, s), t, len, 0.0];
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&head));
        // the stars are found once, when the halos have formed
        if !self.found && self.done >= 44 {
            run(enc, p.get(17), s03::G * s03::G * s03::G / 256, 1);
            run(enc, p.get(18), 1, 1);
            self.found = true;
        }
        run(enc, p.get(16), s00::CLEAR_GROUPS, 1);
        run(enc, p.get(20), s03::NP / 256, 1);
        run(enc, p.get(21), 1, 1);
        let lit = ((s - LIGHT.0) / (LIGHT.1 - LIGHT.0)).clamp(0.0, 1.0);
        let ev = if lit > 0.0 && lit < 1.0 { 1.0 - (t * 2.0).fract() } else { 0.0 };
        gpu.queue.write_buffer(&r.metrics, 8, bytemuck::cast_slice(&[lit * MAXS as f32, ev]));
        gpu.queue.write_buffer(&r.metrics, 24, bytemuck::cast_slice(&[bubble((s - LIGHT.0) * len)]));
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

/// The score's stand-in: stars lighting on the same schedule in uniform
/// gas, each blowing its bubble; the ionised fraction is the volume the
/// bubbles fill (overlap counted by 1 - e^-filling, as for random spheres).
pub struct Bubbles {
    t: f32,
    len: f32,
}

impl Bubbles {
    fn filled(&self) -> f32 {
        let n = 40;
        let mut vol = 0.0;
        for k in 0..n {
            let ti = (LIGHT.0 + (LIGHT.1 - LIGHT.0) * (k as f32 / n as f32).powi(2)) * self.len;
            let r = bubble(self.t - ti);
            vol += 4.18879 * r * r * r;
        }
        1.0 - (-vol / (128.0f32).powi(3) * 3.0).exp()
    }
}

impl super::Sim for Bubbles {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        self.len = len;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let f = self.filled();
        let s = (self.t / self.len.max(1.0)).clamp(0.0, 1.0);
        let lit = ((s - LIGHT.0) / (LIGHT.1 - LIGHT.0)).clamp(0.0, 1.0);
        super::Metrics { loss: 1.0 - f, accuracy: f, step: (lit * 40.0).floor(), event: 0.0, extra: [A_END, 40.0, bubble(self.t - LIGHT.0 * self.len), f] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Bubbles { t: 0.0, len: 24.0 })
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Erste::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_gas_ionises_and_it_is_deterministic() {
        let mut s = super::new();
        s.step_to(2.0, 24.0);
        let early = s.metrics();
        s.step_to(23.0, 24.0);
        let late = s.metrics();
        assert!(early.accuracy < 0.01 && late.accuracy > early.accuracy, "{early:?} {late:?}");
        assert!(late.loss.is_finite());
        let mut b = super::new();
        b.step_to(23.0, 24.0);
        assert_eq!(b.metrics(), late);
        assert!(super::bubble(100.0) <= super::RS && super::bubble(-1.0) == 0.0);
    }
}
