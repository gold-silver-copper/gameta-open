//! The renderer every science film shares (LERNEN, KERN, BIO, CHEMIE,
//! BIOCHEMIE, QUANTEN, SCHWARZES LOCH, KOSMOS). A film is a [`Film`]: its
//! scenes' WGSL (scene_NN.wgsl and dispatch.wgsl, joined to ki's core,
//! shade and gstate), its Sims and its GPU Computes. Each scene runs its
//! Sim (and Compute) on the film's clock and hands the state to the shader
//! (storage bindings 1 and 2) and the metrics to the uniform.
//!
//! The picture: the scene is raymarched at an adaptive scale of the frame
//! (0.5 ..= 1, by how long the GPU took last frames), one ray a pixel
//! jittered each frame; the resolve gathers the frames into a history at
//! the frame's size (neighbourhood clamped, started over at each cut); the
//! finish adds the scene's depth of field (`focus` in core.wgsl), bloom and,
//! if the film shows one, the readout of its metrics with a line of the
//! recent loss.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use gpu::Gpu;

use super::compute::{self, Compute};
use super::sim::{Metrics, Sim};

/// One film's scenes.
pub struct Film {
    /// The set's name ("ki"): labels, and the shots it publishes ("ki.backprop").
    pub name: &'static str,
    pub names: &'static [&'static str],
    pub bpm: f32,
    /// scene_00.wgsl ..= scene_11.wgsl and dispatch.wgsl.
    pub parts: &'static [&'static str],
    pub sim: fn(usize) -> Box<dyn Sim>,
    pub compute: fn(usize) -> Option<Box<dyn Compute>>,
    /// Whether its shots show the readout of their metrics (a film file's
    /// `readout on|off` overrides it).
    pub readout: bool,
}

/// Floats of algorithm state a scene may hand the shader each frame.
pub const DATA: usize = 16384;

/// The film file's `readout` line: 0 none, 1 off, 2 on.
static READOUT: AtomicU8 = AtomicU8::new(0);

/// Shows (or hides) the readout in every film's shots, whatever the film says.
pub fn set_readout(on: bool) {
    READOUT.store(if on { 2 } else { 1 }, Ordering::Relaxed);
}

const CORE_EXT: &str = r#"
struct U {
    res: vec2<f32>,
    t: f32,
    len: f32,
    scene: f32,
    bpm: f32,
    jit: vec2<f32>,
    m: vec4<f32>,
    m1: vec4<f32>,
};
@group(0) @binding(1) var<storage, read> data: array<f32>;
fn D(i: i32) -> f32 { return data[clamp(i, 0, i32(arrayLength(&data)) - 1)]; }
@group(0) @binding(0) var<uniform> u: U;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

var<private> DOF: vec2<f32>;
fn focus(l: Look, dist: f32, blur: f32) -> Look {
    DOF = vec2<f32>(select(dist, length(l.at - l.eye), dist <= 0.0), blur);
    return l;
}

fn M() -> vec4<f32> { return u.m; }
fn M1() -> vec4<f32> { return u.m1; }
"#;

const SHADE_EXT: &str = r#"
fn bp_grid(fc: vec2<f32>) -> vec2<f32> { return fc * 15.0 / u.res.y; }

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    T = u.t;
    LEN = u.len;
    B = u.t * u.bpm / 60.0;
    BAR = B / 4.0;
    var c = render(frag.xy + u.jit);
    c = aces(c * 1.1);
    c += (hash(vec3<f32>(frag.xy, u.t)) - 0.5) * 0.015;
    let coc = clamp(DOF.y * (HIT - DOF.x) / max(HIT, 1e-3), -1.0, 1.0);
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 0.5 + 0.5 * coc);
}
"#;

impl Film {
    /// The scene shader: shared core, the film's scenes, shared shade and gstate.
    fn shader(&self) -> String {
        let mut parts = vec![CORE_EXT, crate::sets::maschine::CORE_COMMON];
        parts.extend_from_slice(self.parts);
        parts.extend([crate::sets::maschine::SHADE_COMMON, SHADE_EXT, include_str!("gstate.wgsl")]);
        gpu::wgsl::join(&parts)
    }

    /// Whether the film's shader and the post shader are valid WGSL.
    #[cfg(test)]
    pub fn check(&self) -> Result<(), String> {
        gpu::wgsl::check(&self.shader())?;
        gpu::wgsl::check(&gpu::wgsl::join(&[POST]))
    }

    fn readout(&self) -> bool {
        match READOUT.load(Ordering::Relaxed) {
            1 => false,
            2 => true,
            _ => self.readout,
        }
    }
}

const POST: &str = include_str!("post.wgsl");

/// What the march costs a frame, in milliseconds of GPU, at most: the
/// scale falls below 1 to keep a heavy scene inside it.
const BUDGET: f32 = 8.0;
/// The widest blur a scene's focus makes, as a fraction of the picture's height.
const DOF: f32 = 0.014;
/// Loss samples in the sparkline, one each SPARK seconds.
const SPARKS: usize = 64;
const SPARK: f32 = 0.1;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    res: [f32; 2],
    t: f32,
    len: f32,
    scene: f32,
    bpm: f32,
    jit: [f32; 2],
    /// The metrics: loss, accuracy, step, event; and a free four.
    m: [f32; 4],
    m1: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Post {
    out: [f32; 2],
    src: [f32; 2],
    jit: [f32; 2],
    fresh: f32,
    dof: f32,
    readout: f32,
    spark_n: f32,
    pad: [f32; 2],
    glyph: [u32; 36],
    spark: [f32; SPARKS],
}

/// The textures at the picture's size: the march (drawn to its scaled
/// part), two histories, and the bind groups reading them.
struct Sized {
    size: [u32; 2],
    march: wgpu::TextureView,
    /// Each history, the resolve into it (reading the other) and the
    /// finish from it.
    hist: [(wgpu::TextureView, wgpu::BindGroup, wgpu::BindGroup); 2],
}

struct Gfx {
    /// The state binding's stand-in when the scene has no Compute.
    _empty: wgpu::Buffer,
    /// The Compute's metrics, read back: 0 idle, 1 waiting, 2 ready.
    readback: wgpu::Buffer,
    mapped: Arc<AtomicU8>,
    data: wgpu::Buffer,
    staging: Vec<f32>,
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
    format: wgpu::TextureFormat,
    post: wgpu::Buffer,
    post_layout: wgpu::BindGroupLayout,
    resolve: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    sized: Option<Sized>,
}

/// When the GPU finished the work before the march, and the march.
type Times = Arc<Mutex<[Option<Instant>; 2]>>;

pub struct Shader {
    film: &'static Film,
    which: u32,
    shot: Option<String>,
    gfx: Option<Gfx>,
    sim: Box<dyn Sim>,
    compute: Option<Box<dyn Compute>>,
    /// The Compute's last metrics read back.
    gpu_metrics: Metrics,
    /// The march's scale of the picture, and its last frame's timing.
    scale: f32,
    times: Times,
    timing: Option<Instant>,
    frame: u32,
    /// The last frame's time and which history it left (None: start over).
    last: Option<(f32, bool)>,
    spark: VecDeque<f32>,
    spark_t: f32,
}

/// Scene `which` of `film`.
pub fn scene(film: &'static Film, which: u32) -> Box<dyn crate::stage::Scene> {
    let shot = film.names.get(which as usize).map(|name| format!("{}.{name}", film.name));
    Box::new(Shader {
        film,
        which,
        shot,
        gfx: None,
        sim: (film.sim)(which as usize),
        compute: (film.compute)(which as usize),
        gpu_metrics: Metrics::default(),
        scale: 0.75,
        times: Arc::default(),
        timing: None,
        frame: 0,
        last: None,
        spark: VecDeque::new(),
        spark_t: 0.0,
    })
}

/// The Halton sequence's `i`th point in base `b`, 0..1.
fn halton(mut i: u32, b: u32) -> f32 {
    let (mut f, mut r) = (1.0, 0.0);
    while i > 0 {
        f /= b as f32;
        r += f * (i % b) as f32;
        i /= b;
    }
    r
}

/// The seven-segment mask of `c` (bits a..g), for the readout.
fn segments(c: char) -> u32 {
    match c {
        '0' | 'O' => 63,
        '1' => 6,
        '2' => 91,
        '3' => 79,
        '4' => 102,
        '5' | 'S' => 109,
        '6' => 125,
        '7' => 7,
        '8' => 127,
        '9' => 111,
        '-' => 64,
        'L' => 56,
        'A' => 119,
        'C' => 57,
        'T' => 120,
        'E' => 121,
        'P' => 115,
        _ => 0,
    }
}

/// The readout's three rows: a dim label, then the value to the right.
fn glyphs(m: &Metrics) -> [u32; 36] {
    let loss = match m.loss.abs() {
        x if x < 10.0 => format!("{:.4}", m.loss),
        x if x < 1000.0 => format!("{:.2}", m.loss),
        _ => format!("{:.0}", m.loss),
    };
    let rows = [("LOSS", loss), ("ACC", format!("{:.3}", m.accuracy)), ("STEP", format!("{:.0}", m.step.max(0.0)))];
    let mut out = [0u32; 36];
    for (row, (label, value)) in out.chunks_mut(12).zip(rows) {
        for (slot, c) in row.iter_mut().zip(label.chars()) {
            *slot = segments(c) | 256;
        }
        // The value's glyphs (a point rides on the digit before it), right-aligned.
        let mut cells = [0u32; 12];
        let mut n = 0usize;
        for c in value.chars() {
            if c == '.' && n > 0 {
                if let Some(prev) = cells.get_mut(n - 1) {
                    *prev |= 128;
                }
            } else if let Some(dst) = cells.get_mut(n) {
                *dst = segments(c);
                n += 1;
            }
        }
        let start = 12usize.saturating_sub(n).max(label.len() + 1);
        for (slot, &g) in row.iter_mut().skip(start).zip(cells.iter().take(n)) {
            *slot = g;
        }
    }
    out
}

impl Shader {
    fn label(&self, what: &str) -> String {
        format!("{} {what}", self.film.name)
    }

    /// Runs the Compute to `t` and reads back its metrics (a frame late).
    fn train(&mut self, gpu: &Gpu, t: f32, length: f32) -> Option<Metrics> {
        let (Some(c), Some(g)) = (self.compute.as_mut(), self.gfx.as_ref()) else { return None };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        c.step(gpu, &mut encoder, t, length);
        let idle = g.mapped.load(Ordering::Acquire) == 0;
        let mb = if idle { c.metrics() } else { None };
        if let Some(mb) = mb {
            encoder.copy_buffer_to_buffer(mb, 0, &g.readback, 0, 32);
        }
        gpu.queue.submit([encoder.finish()]);
        if mb.is_some() {
            g.mapped.store(1, Ordering::Release);
            let flag = g.mapped.clone();
            g.readback.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                flag.store(if r.is_ok() { 2 } else { 0 }, Ordering::Release);
            });
        }
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        if g.mapped.load(Ordering::Acquire) == 2 {
            if let Ok(view) = g.readback.slice(..).get_mapped_range() {
                let f: &[f32] = bytemuck::cast_slice(&view);
                if let [loss, accuracy, step, event, e0, e1, e2, e3, ..] = f {
                    self.gpu_metrics = Metrics { loss: *loss, accuracy: *accuracy, step: *step, event: *event, extra: [*e0, *e1, *e2, *e3] };
                }
            }
            g.readback.unmap();
            g.mapped.store(0, Ordering::Release);
        }
        if let Some(shot) = &self.shot {
            compute::publish(shot, self.gpu_metrics);
        }
        Some(self.gpu_metrics)
    }

    /// Moves the scale toward what keeps the march inside the budget, from
    /// the GPU time the last timed frame took.
    fn adapt(&mut self) {
        let Ok(mut times) = self.times.lock() else { return };
        let (Some(submit), [Some(before), Some(after)]) = (self.timing, *times) else { return };
        let ms = after.saturating_duration_since(before.max(submit)).as_secs_f32() * 1000.0;
        let want = (self.scale * (BUDGET / ms.max(0.1)).sqrt()).clamp(0.5, 1.0);
        self.scale += (want - self.scale) * 0.2;
        *times = [None, None];
        self.timing = None;
    }

    /// Times the march about to be submitted, if no timing is under way.
    fn time(&mut self, gpu: &Gpu, encoder: wgpu::CommandEncoder) {
        let timed = self.timing.is_none();
        if timed {
            let times = self.times.clone();
            gpu.queue.on_submitted_work_done(move || {
                if let Ok(mut t) = times.lock()
                    && let Some(slot) = t.get_mut(0)
                {
                    *slot = Some(Instant::now());
                }
            });
            self.timing = Some(Instant::now());
        }
        gpu.queue.submit([encoder.finish()]);
        if timed {
            let times = self.times.clone();
            gpu.queue.on_submitted_work_done(move || {
                if let Ok(mut t) = times.lock()
                    && let Some(slot) = t.get_mut(1)
                {
                    *slot = Some(Instant::now());
                }
            });
        }
        let _ = gpu.device.poll(wgpu::PollType::Poll);
    }
}

fn storage_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn buffer(gpu: &Gpu, label: &str, size: usize, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage, mapped_at_creation: false })
}

fn pass<'a>(encoder: &'a mut wgpu::CommandEncoder, label: &str, view: &wgpu::TextureView) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// The history's format: float, so many frames add up without banding.
const HIST: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

impl crate::stage::Scene for Shader {
    fn open(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, _size: [u32; 2]) -> Result<(), String> {
        let name = self.film.name;
        let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(name),
            source: wgpu::ShaderSource::Wgsl(self.film.shader().into()),
        });
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(name),
            entries: &[gpu::post::uniform(0), storage_entry(1), storage_entry(2)],
        });
        // The GPU Compute, if this scene runs on the GPU; else a stand-in
        // for its state binding.
        if let Some(c) = self.compute.as_mut() {
            c.open(gpu)?;
        }
        use wgpu::BufferUsages as B;
        let empty = compute::storage(gpu, &self.label("empty state"), 4);
        let readback = buffer(gpu, &self.label("metrics readback"), 32, B::MAP_READ | B::COPY_DST);
        let data = buffer(gpu, &self.label("data"), DATA * 4, B::STORAGE | B::COPY_DST);
        let pipeline = gpu::post::pipeline(&gpu.device, name, &layout, &module, "fs", format.into());
        let uniform = buffer(gpu, name, std::mem::size_of::<Uniform>(), B::UNIFORM | B::COPY_DST);
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: data.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: self.compute.as_ref().and_then(|c| c.state()).unwrap_or(&empty).as_entire_binding() },
            ],
        });
        let pmod = gpu::wgsl::module(&gpu.device, &self.label("post"), &[POST]);
        let post_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(&self.label("post")),
            entries: &[gpu::post::uniform(0), gpu::post::picture(1, true), gpu::post::sampler(2), gpu::post::picture(3, true)],
        });
        let post = buffer(gpu, &self.label("post"), std::mem::size_of::<Post>(), B::UNIFORM | B::COPY_DST);
        let resolve = gpu::post::pipeline(&gpu.device, &self.label("resolve"), &post_layout, &pmod, "resolve", HIST.into());
        let finish = gpu::post::pipeline(&gpu.device, &self.label("finish"), &post_layout, &pmod, "finish", format.into());
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        self.gfx = Some(Gfx {
            _empty: empty,
            readback,
            mapped: Arc::new(AtomicU8::new(0)),
            data,
            staging: vec![0.0; DATA],
            pipeline,
            buffer: uniform,
            bind,
            format,
            post,
            post_layout,
            resolve,
            finish,
            sampler,
            sized: None,
        });
        Ok(())
    }

    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: [u32; 2], t: f32, length: f32) -> Result<(), String> {
        if self.gfx.is_none() {
            return Ok(());
        }
        // The algorithm runs to this moment; its state goes to the GPU.
        self.sim.step_to(t, length);
        let mx = self.train(gpu, t, length).unwrap_or_else(|| self.sim.metrics());
        self.adapt();
        // A cut, a skip or a new size starts the history and the line over.
        let fresh = !matches!(self.last, Some((t0, _)) if t >= t0 && t - t0 < 0.5);
        if fresh {
            self.spark.clear();
            self.spark_t = t;
        }
        while t >= self.spark_t {
            self.spark.push_back(mx.loss);
            if self.spark.len() > SPARKS {
                self.spark.pop_front();
            }
            self.spark_t += SPARK;
        }
        let readout = self.film.readout();
        let Some(g) = &mut self.gfx else { return Ok(()) };
        g.staging.fill(0.0);
        self.sim.data(&mut g.staging);
        gpu.queue.write_buffer(&g.data, 0, bytemuck::cast_slice(&g.staging));
        let resized = g.sized.as_ref().is_none_or(|s| s.size != size);
        if resized {
            let tex = |label: &str, format| {
                gpu::texture(&gpu.device, label, size, 1, format, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING)
            };
            let march = tex("film march", g.format);
            let (h0, h1) = (tex("film history", HIST), tex("film history", HIST));
            let group = |hist: &wgpu::TextureView| {
                gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("film post"),
                    layout: &g.post_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: g.post.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&march) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&g.sampler) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(hist) },
                    ],
                })
            };
            let hist = [(group(&h1), group(&h0)), (group(&h0), group(&h1))];
            let [(r0, f0), (r1, f1)] = hist;
            g.sized = Some(Sized { size, march, hist: [(h0, r0, f0), (h1, r1, f1)] });
        }
        let Some(s) = &g.sized else { return Ok(()) };
        let fresh = fresh || resized;
        let into = match self.last {
            Some((_, i)) if !fresh => !i,
            _ => false,
        };
        self.last = Some((t, into));
        let src = size.map(|v| ((v as f32 * self.scale).round() as u32).clamp(1, v.max(1)));
        self.frame = self.frame.wrapping_add(1);
        let k = self.frame % 16 + 1;
        let jit = [halton(k, 2) - 0.5, halton(k, 3) - 0.5];
        let u = Uniform {
            res: src.map(|v| v as f32),
            t,
            len: length,
            scene: self.which as f32,
            bpm: self.film.bpm,
            jit,
            m: [mx.loss, mx.accuracy, mx.step, mx.event],
            m1: mx.extra,
        };
        gpu.queue.write_buffer(&g.buffer, 0, bytemuck::bytes_of(&u));
        let (lo, hi) = self.spark.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        let mut spark = [0.0; SPARKS];
        for (o, v) in spark.iter_mut().zip(&self.spark) {
            *o = if hi > lo { (v - lo) / (hi - lo) } else { 0.5 };
        }
        // The readout shows once the scene has measured something.
        let show_readout = readout && (mx.step != 0.0 || mx.loss != 0.0 || mx.accuracy != 0.0);
        let p = Post {
            out: size.map(|v| v as f32),
            src: src.map(|v| v as f32),
            jit,
            fresh: if fresh { 1.0 } else { 0.2 },
            dof: DOF * size[1] as f32,
            readout: if show_readout { 1.0 } else { 0.0 },
            spark_n: self.spark.len() as f32,
            pad: [0.0; 2],
            glyph: if show_readout { glyphs(&mx) } else { [0; 36] },
            spark,
        };
        gpu.queue.write_buffer(&g.post, 0, bytemuck::bytes_of(&p));
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = pass(&mut encoder, "film march", &s.march);
            pass.set_viewport(0.0, 0.0, src[0] as f32, src[1] as f32, 0.0, 1.0);
            pass.set_pipeline(&g.pipeline);
            pass.set_bind_group(0, &g.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        let [first, second] = &s.hist;
        let (hist, resolve, finish) = if into { second } else { first };
        {
            let mut pass = pass(&mut encoder, "film resolve", hist);
            pass.set_pipeline(&g.resolve);
            pass.set_bind_group(0, resolve, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = pass(&mut encoder, "film finish", target);
            pass.set_pipeline(&g.finish);
            pass.set_bind_group(0, finish, &[]);
            pass.draw(0..3, 0..1);
        }
        self.time(gpu, encoder);
        Ok(())
    }
}

macro_rules! define_science_film {
    ($name:literal, $bpm:expr, $readout:expr, $names:expr) => {
        /// The scenes, by number and name.
        pub const NAMES: [&str; 12] = $names;
        /// The beat everything turns to.
        pub const BPM: f32 = $bpm;

        pub mod sim;

        static FILM: crate::sets::ki::film::Film = crate::sets::ki::film::Film {
            name: $name,
            names: &NAMES,
            bpm: BPM,
            parts: &[
                include_str!("scene_00.wgsl"),
                include_str!("scene_01.wgsl"),
                include_str!("scene_02.wgsl"),
                include_str!("scene_03.wgsl"),
                include_str!("scene_04.wgsl"),
                include_str!("scene_05.wgsl"),
                include_str!("scene_06.wgsl"),
                include_str!("scene_07.wgsl"),
                include_str!("scene_08.wgsl"),
                include_str!("scene_09.wgsl"),
                include_str!("scene_10.wgsl"),
                include_str!("scene_11.wgsl"),
                crate::sets::maschine::DISPATCH_BASE,
                crate::sets::maschine::DISPATCH_VOL,
            ],
            sim: sim::make,
            compute: sim::compute,
            readout: $readout,
        };

        pub fn scene(which: u32) -> Box<dyn crate::stage::Scene> {
            crate::sets::ki::film::scene(&FILM, which)
        }

        #[cfg(test)]
        mod tests {
            #[test]
            fn the_shader_compiles() {
                if let Err(e) = super::FILM.check() {
                    panic!("{e}");
                }
            }
        }
    };
}
pub(crate) use define_science_film;

macro_rules! define_science_sim {
    () => {
        crate::sets::ki::film::define_science_sim!(@body |_| None);
    };
    (all) => {
        crate::sets::ki::film::define_science_sim!(0 => s00, 1 => s01, 2 => s02, 3 => s03, 4 => s04, 5 => s05, 6 => s06, 7 => s07, 8 => s08, 9 => s09, 10 => s10, 11 => s11);
    };
    ($($idx:literal => $m:ident),+ $(,)?) => {
        crate::sets::ki::film::define_science_sim!(@body |i| match i {
            $($idx => $m::compute(),)+
            _ => None,
        });
    };
    (@dispatch $($idx:literal => $m:ident),+ $(,)?) => {
        crate::sets::ki::film::define_science_sim!(@dispatch_body |i| match i {
            $($idx => $m::compute(),)+
            _ => None,
        });
    };
    (@body $compute_fn:expr) => {
        pub use crate::sets::ki::sim::{Metrics, Sim};
        crate::sets::ki::film::define_science_sim!(@dispatch_body $compute_fn);
    };
    (@dispatch_body $compute_fn:expr) => {
        pub mod s00;
        pub mod s01;
        pub mod s02;
        pub mod s03;
        pub mod s04;
        pub mod s05;
        pub mod s06;
        pub mod s07;
        pub mod s08;
        pub mod s09;
        pub mod s10;
        pub mod s11;

        pub fn compute(i: usize) -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
            let f: fn(usize) -> Option<Box<dyn crate::sets::ki::compute::Compute>> = $compute_fn;
            f(i)
        }

        pub fn make(i: usize) -> Box<dyn Sim> {
            match i {
                1 => s01::new(),
                2 => s02::new(),
                3 => s03::new(),
                4 => s04::new(),
                5 => s05::new(),
                6 => s06::new(),
                7 => s07::new(),
                8 => s08::new(),
                9 => s09::new(),
                10 => s10::new(),
                11 => s11::new(),
                _ => s00::new(),
            }
        }
    };
}
pub(crate) use define_science_sim;
