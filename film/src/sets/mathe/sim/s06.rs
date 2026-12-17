//! Scene 06 (topologie): three surfaces that break the rules of inside and
//! outside, drawn as dense parametric point clouds on the GPU (the splatter
//! in s06_splat.wgsl, which scene 07 shares): Möbius's strip with a bug
//! walking its middle line (one lap brings it back upside down), Klein's
//! bottle immersed in space (a plane sweeps through it to show the neck
//! passing through the wall), and a sphere turned inside out through
//! itself, its belt corrugated so that nothing creases (a corrugated
//! eversion in the spirit of Thurston's, written as one parametric
//! formula). Gold is the outside, blue the inside.
//!
//! The Sim is the score's stand-in and the CPU check of the mathematics:
//! the strip's normal field, carried once round, comes back negated.
//! metrics: loss what is still unresolved of the current surface's story,
//! accuracy how far the whole construction has come, step the surfaces
//! built plus the bug's laps, event a pulse on each lap and each new
//! surface, extra [stage 0..3, stage progress, bug laps, eversion 0..1].

use crate::sets::ki::compute::{self, Compute};
use std::f32::consts::{PI, TAU};

/// The stages' boundaries, as fractions of the shot.
const MOB_END: f32 = 0.36;
const KLEIN_END: f32 = 0.63;

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// The strip: centre radius 1, half width 0.42, u the angle round.
pub fn mobius(u: f32, v: f32) -> [f32; 3] {
    let r = 1.0 + v * (u * 0.5).cos();
    [r * u.cos(), v * (u * 0.5).sin(), r * u.sin()]
}

/// The strip's normal at (u, v), from its partial derivatives.
pub fn mobius_normal(u: f32, v: f32) -> [f32; 3] {
    let e = 1e-3;
    let a = mobius(u + e, v);
    let b = mobius(u - e, v);
    let c = mobius(u, v + e);
    let d = mobius(u, v - e);
    let pu = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let pv = [c[0] - d[0], c[1] - d[1], c[2] - d[2]];
    let n = [pu[1] * pv[2] - pu[2] * pv[1], pu[2] * pv[0] - pu[0] * pv[2], pu[0] * pv[1] - pu[1] * pv[0]];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
    [n[0] / l, n[1] / l, n[2] / l]
}

/// Where the story is at `t` of `len`: stage, progress in it, bug laps (as
/// a real number) and the eversion 0..1.
pub fn story(t: f32, len: f32) -> (usize, f32, f32, f32) {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let laps = ss(0.04, MOB_END - 0.02, s) * 2.0;
    let ev = ss(KLEIN_END + 0.07, 0.96, s);
    if s < MOB_END {
        (0, s / MOB_END, laps, 0.0)
    } else if s < KLEIN_END {
        (1, (s - MOB_END) / (KLEIN_END - MOB_END), laps, 0.0)
    } else {
        (2, (s - KLEIN_END) / (1.0 - KLEIN_END), laps, ev)
    }
}

pub struct Topo {
    t: f32,
    len: f32,
}

impl super::Sim for Topo {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        self.len = len;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let (stage, p, laps, ev) = story(self.t, self.len);
        let s = (self.t / self.len.max(1.0)).clamp(0.0, 1.0);
        // a pulse each half lap of the bug and at each new surface
        let half = laps * 2.0;
        let lap_pulse = if laps > 0.0 && laps < 2.0 { (1.0 - half.fract() * 3.0).max(0.0) } else { 0.0 };
        let stage_t = [0.0, MOB_END, KLEIN_END];
        let since = (s - stage_t.get(stage).copied().unwrap_or(0.0)) * self.len.max(1.0);
        let stage_pulse = (1.0 - since * 1.5).max(0.0);
        super::Metrics {
            loss: 1.0 - p,
            accuracy: s,
            step: stage as f32 + 1.0 + half.floor(),
            event: lap_pulse.max(stage_pulse),
            extra: [stage as f32, p, laps, ev],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Topo { t: 0.0, len: 20.0 })
}

/// The camera of the scene's three stages, eye, fov, at.
fn camera(t: f32, len: f32) -> [f32; 8] {
    let (stage, p, laps, _) = story(t, len);
    let (eye, at, fov) = match stage {
        0 => {
            // round the strip, following the bug a little behind
            let a = laps * PI * 0.5 + 0.9;
            let r = 2.9 - 0.4 * p;
            ([r * a.cos(), 1.6 - 0.4 * p, r * a.sin()], [0.0, -0.05, 0.0], 0.95)
        }
        1 => {
            let a = 0.6 + p * 1.6;
            ([4.6 * a.cos(), 1.3 + 0.6 * p, 4.6 * a.sin()], [0.0, -0.05, 0.0], 0.9)
        }
        _ => {
            let a = -0.4 + p * 1.4;
            let r = 3.6 - 0.4 * ss(0.0, 0.5, p);
            ([r * a.cos(), 1.0 + 0.4 * (p * PI).sin(), r * a.sin()], [0.0, 0.0, 0.0], 0.95)
        }
    };
    [eye[0], eye[1], eye[2], fov, at[0], at[1], at[2], 0.0]
}

/// The header the splatter and the fragment shader read.
fn head(t: f32, len: f32) -> [f32; 64] {
    let mut h = [0.0f32; 64];
    h[..8].copy_from_slice(&camera(t, len));
    let (stage, p, laps, ev) = story(t, len);
    // the fades between surfaces (a dissolve of points), the bug, the cut
    let fade_in = ss(0.0, 0.12, p);
    let fade_out = 1.0 - ss(0.88, 1.0, p);
    let vis = if stage == 2 { fade_in } else { fade_in * fade_out };
    let cut = if stage == 1 { 1.0 - 1.0 * ss(0.4, 0.85, p) } else { 9.0 };
    h[8] = vis;
    h[9] = laps * TAU;
    h[10] = cut;
    h[11] = ev;
    h[12] = stage as f32;
    h[13] = t;
    let surfs: [[f32; 4]; 4] = match stage {
        0 => [[0.0, 1536.0, 160.0, 0.0], [1.0, 96.0, 64.0, 1.0], [2.0, 48.0, 32.0, 1.0], [0.0; 4]],
        1 => [[3.0, 1024.0, 640.0, 0.0], [0.0; 4], [0.0; 4], [0.0; 4]],
        _ => [[4.0, 1024.0, 768.0, 0.0], [0.0; 4], [0.0; 4], [0.0; 4]],
    };
    for (j, s) in surfs.iter().enumerate() {
        if let Some(dst) = h.get_mut(48 + j * 4..52 + j * 4) {
            dst.copy_from_slice(s);
        }
        if let Some(dst) = h.get_mut(40 + j) {
            *dst = vis;
        }
    }
    h
}

// ---------- the splatter, shared with scene 07 ----------

/// A surface's header: camera, parameters and up to four surfaces.
pub type Head = fn(f32, f32) -> [f32; 64];

pub const PW: u32 = 1280;
pub const PH: u32 = 720;
const STATE: usize = 64 + 3 * (PW * PH) as usize;

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

/// Parametric surfaces splatted each frame from a header; metrics from a Sim.
pub struct Splat {
    surf: &'static str,
    head: Head,
    sim: Box<dyn super::Sim>,
    res: Option<Res>,
}

impl Splat {
    pub fn new(surf: &'static str, head: Head, sim: Box<dyn super::Sim>) -> Splat {
        Splat { surf, head, sim, res: None }
    }
}

/// The splatter's WGSL with a scene's surfaces.
pub fn splat_src(surf: &str) -> String {
    format!("{}\n{}", include_str!("s06_splat.wgsl"), surf)
}

/// The bind group of `bufs` at bindings 0.. for pipeline `p`.
pub fn bind(gpu: &gpu::Gpu, p: &wgpu::ComputePipeline, bufs: &[&wgpu::Buffer]) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> =
        bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("mathe"), layout: &p.get_bind_group_layout(0), entries: &entries })
}

/// Records one compute pass of `p` over `n` invocations of 256.
pub fn run(enc: &mut wgpu::CommandEncoder, p: &(wgpu::ComputePipeline, wgpu::BindGroup), n: u32) {
    let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("mathe"), timestamp_writes: None });
    pass.set_pipeline(&p.0);
    pass.set_bind_group(0, &p.1, &[]);
    pass.dispatch_workgroups(n.div_ceil(256).max(1), 1, 1);
}

/// Writes a Sim's metrics into a Compute's metrics buffer.
pub fn put_metrics(gpu: &gpu::Gpu, buf: &wgpu::Buffer, m: super::Metrics) {
    let f = [m.loss, m.accuracy, m.step, m.event, m.extra[0], m.extra[1], m.extra[2], m.extra[3]];
    gpu.queue.write_buffer(buf, 0, bytemuck::cast_slice(&f));
}

impl Compute for Splat {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let state = compute::storage(gpu, "mathe splat", STATE);
        let metrics = compute::storage(gpu, "mathe splat metrics", 8);
        let src = splat_src(self.surf);
        let mut pipes = Vec::new();
        for e in ["clear", "depth", "paint"] {
            let p = compute::pipeline(gpu, "mathe splat", &src, e);
            let g = bind(gpu, &p, &[&state]);
            pipes.push((p, g));
        }
        self.res = Some(Res { state, metrics, pipes });
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        self.sim.step_to(t, len);
        put_metrics(gpu, &r.metrics, self.sim.metrics());
        let h = (self.head)(t, len);
        let n: u32 = (0..4)
            .map(|j| h.get(49 + j * 4).copied().unwrap_or(0.0) as u32 * h.get(50 + j * 4).copied().unwrap_or(0.0) as u32)
            .sum();
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&h));
        if let [c, d, p] = r.pipes.as_slice() {
            run(encoder, c, PW * PH);
            run(encoder, d, n);
            run(encoder, p, n);
        }
    }

    fn state(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.state,
            None => std::process::abort(),
        }
    }

    fn metrics(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.metrics,
            None => std::process::abort(),
        }
    }
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Splat::new(include_str!("s06_surf.wgsl"), head, new())))
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_strip_is_one_sided_and_the_story_runs() {
        // carried once round, the normal comes back pointing the other way
        let a = super::mobius_normal(0.0, 0.0);
        let b = super::mobius_normal(std::f32::consts::TAU, 0.0);
        let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        assert!(dot < -0.999, "{dot}");
        // twice round, it is back as it was
        let c = super::mobius_normal(2.0 * std::f32::consts::TAU, 0.0);
        assert!(a[0] * c[0] + a[1] * c[1] + a[2] * c[2] > 0.999);
        let mut s = super::new();
        s.step_to(2.0, 20.0);
        let early = s.metrics();
        s.step_to(19.0, 20.0);
        let late = s.metrics();
        assert!(late.accuracy > early.accuracy && late.extra[0] == 2.0, "{early:?} {late:?}");
        let mut t = super::new();
        t.step_to(19.0, 20.0);
        assert_eq!(t.metrics(), late);
    }

    #[test]
    fn the_surfaces_compile() {
        if let Err(e) = gpu::wgsl::check(&super::splat_src(include_str!("s06_surf.wgsl"))) {
            panic!("{e}");
        }
    }
}
