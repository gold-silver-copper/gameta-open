//! Scene 06 (sternentstehung): a molecular cloud collapses under its own
//! gravity into a protostar with a disc and bipolar outflows, 262,144 gas
//! particles on the GPU (s06_sim.wgsl says the physics). The CPU Sim is the
//! score's stand-in: the same cloud, followed as a free-fall collapse of
//! shells (the GPU's numbers win when it runs).
//!
//! This file also holds the kit KOSMOS 06..11 share for the GPU: one
//! layout of buffers, a camera the CPU flies and the splat that projects
//! particles into a picture the fragment shader reads (s06_kit.wgsl).

use crate::sets::ki::compute::{self, Compute};

/// The picture the GPU splats into: 960 x 540, four channels, from IMG.
pub const PW: u32 = 960;
pub const PH: u32 = 540;
pub const IMG: u32 = 64;
pub const KIT: &str = include_str!("s06_kit.wgsl");

/// The buffers and pipelines of one GPU scene. Bindings: 0 params (the
/// camera and the frame's numbers), 1 state (header, picture, extra), 2
/// metrics, 3 A and 4 V (vec4 arrays), 5 W (atomic scratch, cleared each
/// frame unless the scene says), 6 X (persistent floats).
pub struct Kit {
    pub params: wgpu::Buffer,
    pub state: wgpu::Buffer,
    pub metrics: wgpu::Buffer,
    pub a: wgpu::Buffer,
    pub v: wgpu::Buffer,
    pub w: wgpu::Buffer,
    pub x: wgpu::Buffer,
    pipes: Vec<(&'static str, wgpu::ComputePipeline, wgpu::BindGroup)>,
}

/// What a scene needs: its WGSL (after the kit), entry points and buffer
/// sizes in floats (A and V in vec4s), the state's floats after the picture.
pub struct Spec {
    pub label: &'static str,
    pub src: &'static str,
    pub entries: &'static [&'static str],
    pub a: usize,
    pub v: usize,
    pub w: usize,
    pub x: usize,
    pub extra: usize,
    /// Records one frame: (kit, gpu, encoder, t, len, fresh).
    pub frame: fn(&Kit, &gpu::Gpu, &mut wgpu::CommandEncoder, f32, f32, bool, &mut [f32; 8]),
}

impl Kit {
    fn new(gpu: &gpu::Gpu, s: &Spec) -> Kit {
        let params = compute::storage(gpu, s.label, 64);
        let state = compute::storage(gpu, s.label, (IMG + PW * PH * 4) as usize + s.extra);
        let metrics = compute::storage(gpu, s.label, 8);
        let a = compute::storage(gpu, s.label, s.a * 4);
        let v = compute::storage(gpu, s.label, s.v * 4);
        let w = compute::storage(gpu, s.label, s.w);
        let x = compute::storage(gpu, s.label, s.x);
        let src = format!("{KIT}\n{}", s.src);
        let mut pipes = Vec::new();
        for e in s.entries {
            let p = compute::pipeline(gpu, s.label, &src, e);
            let bufs = [&params, &state, &metrics, &a, &v, &w, &x];
            let entries: Vec<wgpu::BindGroupEntry> =
                bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
            let g = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(s.label), layout: &p.get_bind_group_layout(0), entries: &entries });
            pipes.push((*e, p, g));
        }
        Kit { params, state, metrics, a, v, w, x, pipes }
    }

    /// Dispatches entry `name` over `n` invocations (workgroups of 256, or
    /// one workgroup when n is 1).
    pub fn run(&self, enc: &mut wgpu::CommandEncoder, name: &str, n: u32) {
        let Some((_, p, g)) = self.pipes.iter().find(|(e, _, _)| *e == name) else { return };
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some(name), timestamp_writes: None });
        pass.set_pipeline(p);
        pass.set_bind_group(0, g, &[]);
        let groups = if n <= 1 { 1 } else { n.div_ceil(256) };
        // a dimension holds at most 65535 workgroups: fold the rest into y
        let (x, y) = if groups > 65535 { (65535, groups.div_ceil(65535)) } else { (groups, 1) };
        pass.dispatch_workgroups(x, y, 1);
    }

    /// The frame's numbers: params (the camera first) and the same copied
    /// into the state's header for the fragment shader.
    pub fn params(&self, gpu: &gpu::Gpu, p: &[f32]) {
        gpu.queue.write_buffer(&self.params, 0, bytemuck::cast_slice(p));
        let n = p.len().min(16);
        if let Some(head) = p.get(..n) {
            gpu.queue.write_buffer(&self.state, 0, bytemuck::cast_slice(head));
        }
    }

    pub fn clear_img(&self, enc: &mut wgpu::CommandEncoder) {
        enc.clear_buffer(&self.state, IMG as u64 * 4, Some((PW * PH * 16) as u64));
    }

    pub fn clear_w(&self, enc: &mut wgpu::CommandEncoder) {
        enc.clear_buffer(&self.w, 0, None);
    }

    pub fn clear_all(&self, enc: &mut wgpu::CommandEncoder) {
        for b in [&self.a, &self.v, &self.w, &self.x, &self.metrics] {
            enc.clear_buffer(b, 0, None);
        }
    }
}

/// A GPU scene run by its Spec: it starts over when time goes back.
pub struct Run {
    spec: Spec,
    kit: Option<Kit>,
    last: f32,
    fresh: bool,
    /// What the scene keeps between frames on the CPU (its clock).
    keep: [f32; 8],
}

impl Run {
    pub fn boxed(spec: Spec) -> Box<dyn Compute> {
        Box::new(Run { spec, kit: None, last: 0.0, fresh: true, keep: [0.0; 8] })
    }
}

impl Compute for Run {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        self.kit = Some(Kit::new(gpu, &self.spec));
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(k) = &self.kit else { return };
        let fresh = self.fresh || t < self.last;
        if fresh {
            self.keep = [0.0; 8];
        }
        (self.spec.frame)(k, gpu, encoder, t, len, fresh, &mut self.keep);
        self.fresh = false;
        self.last = t;
    }

    fn state(&self) -> &wgpu::Buffer {
        match &self.kit {
            Some(k) => &k.state,
            None => std::process::abort(),
        }
    }

    fn metrics(&self) -> &wgpu::Buffer {
        match &self.kit {
            Some(k) => &k.metrics,
            None => std::process::abort(),
        }
    }
}

pub fn ss(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// A camera on a sphere round `at`: azimuth, elevation, distance, fov.
pub fn orbit(at: [f32; 3], az: f32, el: f32, d: f32, fov: f32) -> [f32; 8] {
    let (ce, se) = (el.cos(), el.sin());
    [at[0] + d * ce * az.sin(), at[1] + d * se, at[2] + d * ce * az.cos(), fov, at[0], at[1], at[2], 0.0]
}

// ---------- scene 06 ----------

const N: u32 = 262_144;
/// Simulation time units a second of film.
const RATE: f32 = 0.42;

/// The camera: far and high over the cloud, sinking towards the disc's
/// plane and closing in as the star lights, so the jets stand up the frame.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    // the disc that is left is small (r ~ 0.3): close in so it fills the frame
    let d = 8.0 - 4.9 * ss(0.05, 0.6, s) - 2.35 * ss(0.55, 1.0, s);
    let el = 0.75 - 0.42 * ss(0.25, 0.8, s);
    orbit([0.0, 0.0, 0.0], 0.4 + 0.9 * s, el, d, 0.95)
}

fn frame(k: &Kit, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32, fresh: bool, keep: &mut [f32; 8]) {
    let cam = camera(t, len);
    let span = if fresh { 0.0 } else { (RATE * t - keep[0]).clamp(0.0, 0.03) };
    let ns = (span / 0.004).ceil().clamp(1.0, 8.0);
    let mut p = [0.0f32; 16];
    p[..8].copy_from_slice(&cam);
    p[8] = t;
    p[9] = span / ns;
    p[10] = ns;
    p[12] = len;
    k.params(gpu, &p);
    if fresh {
        k.clear_all(enc);
        k.run(enc, "init", N);
    }
    keep[0] += span;
    k.clear_w(enc);
    k.run(enc, "deposit", N);
    k.run(enc, "scan", 1);
    k.run(enc, "move_gas", N);
    k.clear_img(enc);
    k.run(enc, "draw", N);
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Run::boxed(Spec {
        label: "kosmos sternentstehung",
        src: include_str!("s06_sim.wgsl"),
        entries: &["init", "deposit", "scan", "move_gas", "draw"],
        a: N as usize,
        v: N as usize,
        w: 272 + 64 * 64 * 64 * 4,
        x: 512,
        extra: 0,
        frame,
    }))
}

/// The score's stand-in: 64 shells of the same cloud falling freely (each
/// reaches the middle at its free-fall time; it is the same for all of a
/// uniform sphere, so the earlier ones are made denser, like the clumps),
/// feeding a star that lights at 6% of the mass.
pub struct Collapse {
    shells: Vec<(f32, f32)>,
    star: f32,
    lit: f32,
    t: f32,
    sim: f32,
}

fn fresh() -> Collapse {
    let shells = (0..64)
        .map(|i| {
            let r0 = 2.0 * ((i as f32 + 0.5) / 64.0).powf(1.0 / 3.0);
            // free fall time of a shell enclosing mass m: pi/2 sqrt(r^3 / 2Gm)
            let m = (i as f32 + 1.0) / 64.0;
            (r0, std::f32::consts::FRAC_PI_2 * (r0.powi(3) / (2.0 * m)).sqrt() * (0.6 + 0.4 * r0 / 2.0))
        })
        .collect();
    Collapse { shells, star: 0.0, lit: -1.0, t: 0.0, sim: 0.0 }
}

impl super::Sim for Collapse {
    fn step_to(&mut self, t: f32, _len: f32) {
        if t < self.t {
            *self = fresh();
        }
        self.t = t;
        self.sim = RATE * t;
        let fell = self.shells.iter().filter(|(_, tf)| *tf <= self.sim).count();
        self.star = fell as f32 / 64.0 * 0.6;
        if self.lit < 0.0 && self.star > 0.06 {
            self.lit = t;
        }
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let mean = self
            .shells
            .iter()
            .map(|(r0, tf)| {
                let x = (self.sim / tf).clamp(0.0, 1.0);
                r0 * (1.0 - x * x).max(0.0).sqrt()
            })
            .sum::<f32>()
            / 64.0;
        let since = if self.lit < 0.0 { 99.0 } else { self.t - self.lit };
        super::Metrics { loss: mean, accuracy: self.star, step: self.sim, event: (-since * 1.5).exp(), extra: [self.star, 0.0, 0.0, since] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(fresh())
}

#[cfg(test)]
pub mod tests {
    use super::super::Sim;

    /// A Sim stepped through a shot is deterministic, finite and moves on.
    pub fn sane(make: fn() -> Box<dyn Sim>, len: f32) {
        let run = |n: usize| {
            let mut s = make();
            let mut ms = Vec::new();
            for i in 0..=n {
                s.step_to(i as f32 * len / n as f32, len);
                ms.push(s.metrics());
            }
            ms
        };
        let a = run(40);
        let b = run(40);
        assert_eq!(a, b, "not deterministic");
        for m in &a {
            let all = [m.loss, m.accuracy, m.step, m.event, m.extra[0], m.extra[1], m.extra[2], m.extra[3]];
            assert!(all.iter().all(|v| v.is_finite()), "not finite: {m:?}");
        }
        let (first, last) = (a.first().copied().unwrap_or_default(), a.last().copied().unwrap_or_default());
        assert_ne!(first, last, "nothing happened");
    }

    /// The GPU's WGSL (the kit and the scene) validates.
    pub fn valid(src: &str) {
        if let Err(e) = gpu::wgsl::check(&format!("{}\n{src}", super::KIT)) {
            panic!("{e}");
        }
    }

    #[test]
    fn the_cloud_collapses_and_lights_a_star() {
        sane(super::new, 20.0);
        let mut s = super::new();
        s.step_to(20.0, 20.0);
        assert!(s.metrics().accuracy > 0.06, "no star: {:?}", s.metrics());
    }

    #[test]
    fn the_gpu_cloud_validates() {
        valid(include_str!("s06_sim.wgsl"));
    }
}
