//! The lab view: the music in TERMINAL COLLECTIVE's lab, every machine's
//! screen a visualizer (lab.wgsl), the camera cutting with the song
//! (cut.rs), the text screens typed from the music (screens.rs).
//!
//! Passes: the film's march (its core, machines, light and haze, with
//! lab.wgsl as the scene) at `DUB_SCALE` of the picture (0.42 unset; no soft shadows unless `DUB_SHADOWS=1`), its
//! glow and its final pass (lens, transitions, film curve) into a picture
//! of its own; then comp.wgsl: bloom, the frame before as trails, the
//! drop's flash, to the screen and to the texture the next frame reads.

mod cut;
mod screens;

use super::compose::{Cues, Kind};
use super::hear::Hear;
use super::player::{BANDS, WAVE};
use crate::sets::terminal::{self as film, tty};
use gpu::Gpu;

const LAB: &str = include_str!("lab.wgsl");
const COMP: &str = include_str!("comp.wgsl");
/// The names the film's light and post call, bound to the dub stage's.
const GLUE: &str = "fn map(p: vec3<f32>) -> vec2<f32> { return map_dub(p); }\n\
     fn look() -> Look { return look_dub(); }\n\
     fn screen(k: i32) -> Screen { return screen_dub(k); }\n\
     fn decal(p: vec3<f32>, m: f32) -> vec4<f32> { return decal_dub(p, m); }\n";

/// The stage's shader: the film's core, machines and shared scene, the
/// lab, then `tail` (the film's march or post).
fn parts(tail: &'static str) -> Vec<&'static str> {
    vec![film::CORE, film::MODELS, film::SCENES.first().copied().unwrap_or(""), LAB, GLUE, tail]
}

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The film's uniform (core.wgsl `U`).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    res: [f32; 2],
    out: [f32; 2],
    t: f32,
    len: f32,
    scene: f32,
    bpm: f32,
    fx_in: f32,
    fx_out: f32,
    pad: [f32; 2],
}

/// comp.wgsl's uniform.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Comp {
    res: [f32; 2],
    trail: f32,
    zoom: f32,
    bloom: f32,
    flash: f32,
    t: f32,
    pad: f32,
}

/// Frames of waveform the Tek keeps; rows of the waterfall.
const HISTORY: usize = 8;
const ROWS: usize = 32;
/// lab.wgsl's `Au`, in floats: five vec4s, the bands, the waves, the rows.
const AU_HEAD: usize = 20;
const AU_FLOATS: usize = AU_HEAD + BANDS + HISTORY * WAVE + ROWS * BANDS;

fn scale() -> f32 {
    std::env::var("DUB_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(0.42f32).clamp(0.2, 1.0)
}

/// What the stage is given each frame.
pub struct Heard<'a> {
    pub hear: Hear,
    pub bands: &'a [f32; BANDS],
    pub wave: &'a [f32; WAVE],
    pub cues: &'a Cues,
    pub name: &'a str,
    /// Seconds since the last frame, and since the stage began.
    pub dt: f32,
    pub time: f32,
}

/// The textures sized to the picture.
struct Sized {
    out: [u32; 2],
    hdr: wgpu::TextureView,
    glow: wgpu::TextureView,
    ldr: wgpu::TextureView,
    hdr_size: [u32; 2],
    glow_size: [u32; 2],
    glow_bind: wgpu::BindGroup,
    final_bind: wgpu::BindGroup,
    /// The two trail textures and the comp bind groups reading each.
    keep: [wgpu::TextureView; 2],
    comp_bind: [wgpu::BindGroup; 2],
}

pub struct Stage {
    march: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    comp: wgpu::RenderPipeline,
    march_bind: wgpu::BindGroup,
    post_layout: wgpu::BindGroupLayout,
    comp_layout: wgpu::BindGroupLayout,
    uniform: [wgpu::Buffer; 3],
    text: wgpu::Buffer,
    au: wgpu::Buffer,
    comp_buf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    dummy: wgpu::TextureView,
    sized: Option<Sized>,
    /// Which trail texture this frame writes.
    flip: usize,
    base: Vec<u32>,
    screens: screens::Screens,
    waves: [[f32; WAVE]; HISTORY],
    rows: [[f32; BANDS]; ROWS],
    /// The sixteenth the newest row is of, and the bands' peaks over it.
    sixteenth: i64,
    loudest: [f32; BANDS],
    /// The bands' recent means, and the bands as shown.
    mean: [f32; BANDS],
    shown: [f32; BANDS],
    /// The waveform's gain, following its peaks.
    gain: f32,
    /// The parts, smoothed (bass, lead, pads).
    smooth: [f32; 3],
    /// Where the shot playing started (a cut resets the trails).
    shot_start: f32,
}

fn uniform_buffer(gpu: &Gpu, label: &str, size: usize) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn storage(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

fn hdr_target() -> wgpu::ColorTargetState {
    wgpu::ColorTargetState { format: HDR, blend: None, write_mask: wgpu::ColorWrites::ALL }
}

fn pass(encoder: &mut wgpu::CommandEncoder, label: &str, views: &[&wgpu::TextureView], pipeline: &wgpu::RenderPipeline, bind: &wgpu::BindGroup) {
    let attachments: Vec<Option<wgpu::RenderPassColorAttachment>> = views
        .iter()
        .map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })
        })
        .collect();
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &attachments,
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind, &[]);
    pass.draw(0..3, 0..1);
}

/// A pass's pipeline over the whole picture: `module`'s `vs` and `fs`
/// into `targets`, its override constants set.
fn pipeline(gpu: &Gpu, label: &str, layout: &wgpu::BindGroupLayout, module: &wgpu::ShaderModule, targets: &[Option<wgpu::ColorTargetState>], constants: &[(&str, f64)]) -> wgpu::RenderPipeline {
    let pipeline_layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    let options = wgpu::PipelineCompilationOptions { constants, ..Default::default() };
    gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState { module, entry_point: Some("vs"), buffers: &[], compilation_options: options.clone() },
        fragment: Some(wgpu::FragmentState { module, entry_point: Some("fs"), targets, compilation_options: options }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// Whether the march shades with the film's soft shadows (`DUB_SHADOWS=1`):
/// they cost about as much as the rest of the march together.
fn shadows() -> bool {
    std::env::var("DUB_SHADOWS").is_ok_and(|v| v == "1")
}

impl Stage {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Stage {
        let march_mod = gpu::wgsl::module(&gpu.device, "dub march", &parts(film::SHADE));
        let post_mod = gpu::wgsl::module(&gpu.device, "dub post", &parts(film::POST));
        let march_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dub march"),
            entries: &[gpu::post::uniform(0), storage(1), gpu::post::uniform(5)],
        });
        let post_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dub post"),
            entries: &[
                gpu::post::uniform(0),
                storage(1),
                gpu::post::picture(2, true),
                gpu::post::sampler(3),
                gpu::post::picture(4, true),
                gpu::post::uniform(5),
            ],
        });
        let comp_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dub comp"),
            entries: &[
                gpu::post::uniform(0),
                gpu::post::sampler(1),
                gpu::post::picture(2, true),
                gpu::post::picture(3, true),
                gpu::post::picture(4, true),
            ],
        });
        let march = pipeline(gpu, "dub march", &march_layout, &march_mod, &[Some(hdr_target())], &[("SHADOWS", if shadows() { 1.0 } else { 0.0 })]);
        let glow = gpu::post::pipeline(&gpu.device, "dub glow", &post_layout, &post_mod, "fs_glow", hdr_target());
        let finish = gpu::post::pipeline(&gpu.device, "dub final", &post_layout, &post_mod, "fs_final", hdr_target());
        let comp_mod = gpu::wgsl::module(&gpu.device, "dub comp", &[COMP]);
        let comp = pipeline(gpu, "dub comp", &comp_layout, &comp_mod, &[Some(format.into()), Some(hdr_target())], &[]);
        let size = std::mem::size_of::<Uniform>();
        let uniform = [uniform_buffer(gpu, "dub", size), uniform_buffer(gpu, "dub", size), uniform_buffer(gpu, "dub", size)];
        let au = uniform_buffer(gpu, "dub audio", AU_FLOATS * 4);
        let comp_buf = uniform_buffer(gpu, "dub comp", std::mem::size_of::<Comp>());
        let text = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dub text"),
            size: (tty::WORDS * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let [u0, _, _] = &uniform;
        let march_bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dub march"),
            layout: &march_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: u0.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: text.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 5, resource: au.as_entire_binding() },
            ],
        });
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let dummy = gpu::texture(&gpu.device, "dub dummy", [1, 1], 1, HDR, wgpu::TextureUsages::TEXTURE_BINDING);
        Stage {
            march,
            glow,
            finish,
            comp,
            march_bind,
            post_layout,
            comp_layout,
            uniform,
            text,
            au,
            comp_buf,
            sampler,
            dummy,
            sized: None,
            flip: 0,
            base: film::base(),
            screens: screens::Screens::new(),
            waves: [[0.0; WAVE]; HISTORY],
            rows: [[0.0; BANDS]; ROWS],
            sixteenth: i64::MIN,
            loudest: [0.0; BANDS],
            mean: [0.5; BANDS],
            shown: [0.0; BANDS],
            gain: 1.0,
            smooth: [0.0; 3],
            shot_start: -1.0,
        }
    }

    fn post_bind(&self, gpu: &Gpu, uniform: &wgpu::Buffer, hdr: &wgpu::TextureView, glow: &wgpu::TextureView) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dub post"),
            layout: &self.post_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: self.text.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(hdr) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(glow) },
                wgpu::BindGroupEntry { binding: 5, resource: self.au.as_entire_binding() },
            ],
        })
    }

    fn comp_bind(&self, gpu: &Gpu, ldr: &wgpu::TextureView, before: &wgpu::TextureView, glow: &wgpu::TextureView) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dub comp"),
            layout: &self.comp_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.comp_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(ldr) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(before) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(glow) },
            ],
        })
    }

    fn resize(&mut self, gpu: &Gpu, out: [u32; 2]) {
        if self.sized.as_ref().is_some_and(|s| s.out == out) {
            return;
        }
        let k = scale();
        let hdr_size = out.map(|v| ((v as f32 * k) as u32).max(1));
        let glow_size = hdr_size.map(|v| (v / 4).max(1));
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let hdr = gpu::texture(&gpu.device, "dub hdr", hdr_size, 1, HDR, usage);
        let glow = gpu::texture(&gpu.device, "dub glow", glow_size, 1, HDR, usage);
        let ldr = gpu::texture(&gpu.device, "dub frame", out, 1, HDR, usage);
        let keep = [gpu::texture(&gpu.device, "dub trail", out, 1, HDR, usage), gpu::texture(&gpu.device, "dub trail", out, 1, HDR, usage)];
        let [_, u1, u2] = &self.uniform;
        let glow_bind = self.post_bind(gpu, u1, &hdr, &self.dummy);
        let final_bind = self.post_bind(gpu, u2, &hdr, &glow);
        let [k0, k1] = &keep;
        // frame n writes keep[flip] reading the other
        let comp_bind = [self.comp_bind(gpu, &ldr, k1, &glow), self.comp_bind(gpu, &ldr, k0, &glow)];
        self.sized = Some(Sized { out, hdr, glow, ldr, hdr_size, glow_size, glow_bind, final_bind, keep, comp_bind });
    }

    /// Keeps the waveform's and the bands' history.
    fn listen(&mut self, f: &Heard) {
        // the trace as a scope shows it: smoothed a little, from a rising
        // zero crossing in its first quarter, three quarters of it across
        let at = |i: usize| f.wave.get(i).copied().unwrap_or(0.0);
        let smooth: [f32; WAVE] = std::array::from_fn(|i| (0..5).map(|k| at((i + k).saturating_sub(2))).sum::<f32>() / 5.0);
        let sm = |i: usize| smooth.get(i).copied().unwrap_or(0.0);
        let trigger = (1..WAVE / 4).find(|&i| sm(i - 1) < 0.0 && sm(i) >= 0.0).unwrap_or(0);
        let peak = smooth.iter().fold(0.0f32, |m, w| m.max(w.abs()));
        let want = 0.9 / peak.max(0.02);
        self.gain = if want < self.gain { want } else { self.gain + (want - self.gain) * (f.dt * 1.5).min(1.0) };
        self.waves.rotate_right(1);
        if let Some(first) = self.waves.first_mut() {
            for (j, o) in first.iter_mut().enumerate() {
                let x = trigger as f32 + j as f32 * (WAVE * 3 / 4 - 1) as f32 / (WAVE - 1) as f32;
                let i = x as usize;
                let w = sm(i) + (sm(i + 1) - sm(i)) * x.fract();
                *o = (w * self.gain).clamp(-1.2, 1.2);
            }
        }
        // the bands as the screens show them: their level with the floor
        // they all share taken off, and what stands out of their recent
        // mean, so a hit shows over a loud bed
        let k = (f.dt * 0.6).min(1.0);
        for ((a, s), b) in self.mean.iter_mut().zip(self.shown.iter_mut()).zip(f.bands) {
            *a += (b - *a) * k;
            *s = ((b - 0.3) / 0.65 * 0.75 + (b - *a) * 2.0).clamp(0.0, 1.0);
        }
        for (l, b) in self.loudest.iter_mut().zip(&self.shown) {
            *l = l.max(*b);
        }
        let now = (f.hear.beat * 4.0).floor() as i64;
        if now != self.sixteenth {
            self.sixteenth = now;
            self.rows.rotate_right(1);
            if let Some(first) = self.rows.first_mut() {
                *first = self.loudest;
            }
            self.loudest = self.shown;
        }
        let h = &f.hear;
        let k = (f.dt * 12.0).min(1.0);
        for (s, v) in self.smooth.iter_mut().zip([h.bass, h.lead, h.pad]) {
            // quick up, slower down
            *s += (v - *s) * if v > *s { (k * 2.0).min(1.0) } else { k * 0.5 };
        }
    }

    /// Draws the lab for this frame of the music into `target` (`size`).
    pub fn draw(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, size: [u32; 2], f: &Heard) {
        self.resize(gpu, size);
        self.listen(f);
        let h = &f.hear;
        let shot = cut::shot(f.cues, h.seed, h.beat);
        let cut_now = shot.start != self.shot_start;
        self.shot_start = shot.start;
        let spb = 60.0 / h.bpm.max(1.0);
        let drop = if h.kind == Kind::Drop { 1.0 } else { 0.0 };
        let flash = drop * 0.6 * (-h.since() * 1.5).exp();
        let [bass, lead, pad] = self.smooth;
        let mut au = [0.0f32; AU_FLOATS];
        let head = [
            [h.beat, h.bpm, f.time, h.hue()],
            [h.kick, h.snare, bass, lead],
            [pad, h.build, flash, h.energy()],
            [shot.cam as u32 as f32, shot.vary, h.kind as u32 as f32, h.since()],
            [h.wub, h.kick * (drop * 0.012 + h.build * 0.004), (-h.since() * 2.0).exp(), drop],
        ];
        let rows = self.rows.iter().flatten();
        let from = head.iter().flatten().chain(self.shown.iter()).chain(self.waves.iter().flatten()).chain(rows);
        for (o, v) in au.iter_mut().zip(from) {
            *o = *v;
        }
        gpu.queue.write_buffer(&self.au, 0, bytemuck::cast_slice(&au));
        let grids = self.screens.grids(h, &self.shown, f.cues, f.name, f.dt);
        let words = tty::buffer(&self.base, &grids);
        gpu.queue.write_buffer(&self.text, 0, bytemuck::cast_slice(&words));
        let comp = Comp {
            res: size.map(|v| v as f32),
            trail: if cut_now { 0.0 } else { 0.5 + 0.3 * drop + 0.15 * h.build },
            zoom: 0.0008 + 0.0012 * drop,
            bloom: 0.25 + 0.25 * drop + 0.2 * h.build + 0.2 * h.kick,
            flash,
            t: f.time,
            pad: 0.0,
        };
        gpu.queue.write_buffer(&self.comp_buf, 0, bytemuck::bytes_of(&comp));
        let Some(s) = &self.sized else { return };
        let base = Uniform {
            res: [0.0; 2],
            out: size.map(|v| v as f32),
            t: (h.beat - shot.start) * spb,
            len: (shot.end - shot.start) * spb,
            scene: 20.0,
            bpm: h.bpm,
            fx_in: shot.fx_in,
            fx_out: shot.fx_out,
            pad: [0.0; 2],
        };
        for (buf, res) in self.uniform.iter().zip([s.hdr_size, s.glow_size, size]) {
            let u = Uniform { res: res.map(|v| v as f32), ..base };
            gpu.queue.write_buffer(buf, 0, bytemuck::bytes_of(&u));
        }
        pass(encoder, "dub march", &[&s.hdr], &self.march, &self.march_bind);
        pass(encoder, "dub glow", &[&s.glow], &self.glow, &s.glow_bind);
        pass(encoder, "dub final", &[&s.ldr], &self.finish, &s.final_bind);
        let (Some(keep), Some(bind)) = (s.keep.get(self.flip), s.comp_bind.get(self.flip)) else { return };
        pass(encoder, "dub comp", &[target, keep], &self.comp, bind);
        self.flip = 1 - self.flip;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_stage_shaders_compile() {
        for (name, tail) in [("march", super::film::SHADE), ("post", super::film::POST)] {
            if let Err(e) = gpu::wgsl::check(&gpu::wgsl::join(&super::parts(tail))) {
                panic!("{name}: {e}");
            }
        }
        if let Err(e) = gpu::wgsl::check(&gpu::wgsl::join(&[super::COMP])) {
            panic!("comp: {e}");
        }
    }
}
