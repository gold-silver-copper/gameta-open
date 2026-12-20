//! The GPU side: a Monte Carlo path tracer in a compute pass. The staves
//! and runes go up once as segments and are baked into a distance-field
//! array ([`crate::staves`]); each frame the tracer runs a few paths a
//! pixel through the scene's distance field and gathers them into a
//! history (two ping-pong textures of colour and sample count, and of
//! depth) reprojected through the last frame's camera, so a still picture
//! converges and a moving one stays steady. The scene pass shows the
//! history (with an edge-aware blur while samples are few), then the
//! title in gold dot-matrix.

use crate::staves;
use bytemuck::{Pod, Zeroable};
pub use engine::gfx::LogoU;
use engine::gfx::{
    Frame, Glyph, Gpu, LogoPass, PipeDesc, PostU, Scene, Stage, Views, entries, uniform_entry,
};
use engine::shader::Shaders;

const COMMON: &str = include_str!("shaders/common.wgsl");
const SCENES: &str = include_str!("shaders/scenes.wgsl");
const TRACE: &str = include_str!("shaders/trace.wgsl");
const BAKE: &str = include_str!("shaders/bake.wgsl");
const SHOW: &str = include_str!("shaders/show.wgsl");
const LOGO: &str = include_str!("shaders/logo.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");
pub const TITLE: &str = "GALDR";

/// The baked layers' resolution (`GRES` in common.wgsl, `RES` in bake.wgsl).
pub const GLYPH_RES: u32 = 1024;
/// Paths a pixel a frame while the picture moves, and while it holds still.
pub const MOVING_SPP: f32 = 1.0;
pub const STILL_SPP: f32 = 8.0;
/// Samples the history holds while the picture moves (its memory: more is
/// smoother and trails longer).
pub const MOVING_CAP: f32 = 10.0;
/// ... and while it holds still (a converging picture).
pub const STILL_CAP: f32 = 65_536.0;

/// The demo's shader modules: the tracer is one module of three parts.
pub fn shaders() -> Shaders {
    Shaders::new()
        .with_logo(TITLE)
        .with("trace", format!("{COMMON}\n{SCENES}\n{TRACE}"))
        .with("bake", BAKE)
        .with("show", SHOW)
        .with("logo_z", LOGO_Z)
        .with("logo", LOGO)
}

/// The tracer's uniform (`U` in common.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, Default, PartialEq)]
pub struct TraceU {
    pub eye: [f32; 4],
    pub fwd: [f32; 4],
    pub right: [f32; 4],
    pub up: [f32; 4],
    pub peye: [f32; 4],
    pub pfwd: [f32; 4],
    pub pright: [f32; 4],
    pub pup: [f32; 4],
    /// Scene, scene time, focal stave layer, kick.
    pub scene: [f32; 4],
    /// Bounces, samples a pixel, dispersion, firefly clamp.
    pub look: [f32; 4],
    /// Direction to the sun, its irradiance.
    pub sun: [f32; 4],
    /// The sun's colour, cosine of its angular radius.
    pub sun2: [f32; 4],
    /// Rune glow, hearth, corona, embers.
    pub glow: [f32; 4],
    pub anim: [f32; 4],
    pub anim2: [f32; 4],
    /// Frame number, history cap, reset, exposure.
    pub frame: [f32; 4],
}

impl TraceU {
    /// Points the camera from `eye` at `target` with a vertical field of
    /// view of `fov` degrees, for a picture `aspect` wide.
    pub fn look_at(&mut self, eye: glam::Vec3, target: glam::Vec3, fov: f32, aspect: f32) {
        let f = (target - eye).normalize_or(glam::Vec3::NEG_Z);
        let r = f.cross(glam::Vec3::Y).normalize_or(glam::Vec3::X);
        let up = r.cross(f);
        let t = (fov.to_radians() * 0.5).tan();
        self.eye = [eye.x, eye.y, eye.z, t];
        self.fwd = [f.x, f.y, f.z, aspect];
        self.right = [r.x, r.y, r.z, 0.0];
        self.up = [up.x, up.y, up.z, 0.0];
    }

    /// What decides the picture (not the frame's bookkeeping): two frames
    /// that agree here show the same thing.
    fn content(&self) -> TraceU {
        TraceU {
            peye: [0.0; 4],
            pfwd: [0.0; 4],
            pright: [0.0; 4],
            pup: [0.0; 4],
            frame: [0.0, 0.0, 0.0, self.frame[3]],
            look: [self.look[0], 0.0, self.look[2], self.look[3]],
            ..*self
        }
    }
}

pub struct FrameDesc {
    pub stage: Stage,
    pub trace: TraceU,
    pub logo: Option<LogoU>,
    pub glyphs: Vec<Glyph>,
    pub post: PostU,
}

impl Frame for FrameDesc {
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
    fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
    fn stage(&self) -> &Stage {
        &self.stage
    }
}

/// The history at one size: two of each texture, and the groups reading
/// one and writing the other.
struct History {
    size: [u32; 2],
    _textures: Vec<wgpu::Texture>,
    trace: [wgpu::BindGroup; 2],
    show: [wgpu::BindGroup; 2],
}

pub struct Gfx {
    bake_pipe: wgpu::ComputePipeline,
    bake_group: wgpu::BindGroup,
    baked: bool,
    glyph_view: wgpu::TextureView,
    _glyph_tex: wgpu::Texture,
    _segs: wgpu::Buffer,
    _ranges: wgpu::Buffer,
    trace_pipe: wgpu::ComputePipeline,
    trace_layout: wgpu::BindGroupLayout,
    show_pipe: wgpu::RenderPipeline,
    show_layout: wgpu::BindGroupLayout,
    ubuf: wgpu::Buffer,
    history: Option<History>,
    /// Which history the last frame wrote.
    current: usize,
    last: Option<TraceU>,
    frame: u32,
    reset: bool,
    logo: LogoPass,
}

fn unfilterable(binding: u32, vis: wgpu::ShaderStages, dim: wgpu::TextureViewDimension) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: dim,
            multisampled: false,
        },
        count: None,
    }
}

fn storage_tex(binding: u32, format: wgpu::TextureFormat, dim: wgpu::TextureViewDimension) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format,
            view_dimension: dim,
        },
        count: None,
    }
}

fn compute(gpu: &Gpu, label: &str, layout: &wgpu::BindGroupLayout, module: &wgpu::ShaderModule, entry: &str) -> wgpu::ComputePipeline {
    let pl = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(label),
        layout: Some(&pl),
        module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    })
}

fn view(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor::default())
}

impl Gfx {
    pub fn new(gpu: &Gpu) -> Result<Gfx, String> {
        let shaders = shaders();
        let cs = wgpu::ShaderStages::COMPUTE;
        let d2 = wgpu::TextureViewDimension::D2;
        let d2a = wgpu::TextureViewDimension::D2Array;

        // The staves: segments in, a distance field per layer out.
        let (segs, ranges) = staves::segments();
        let seg_buf = gpu.buffer("stave segments", wgpu::BufferUsages::STORAGE, bytemuck::cast_slice(&segs), 32);
        let range_buf = gpu.buffer("stave ranges", wgpu::BufferUsages::UNIFORM, bytemuck::cast_slice(&ranges), 16);
        let glyph_tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("staves"),
            size: wgpu::Extent3d {
                width: GLYPH_RES,
                height: GLYPH_RES,
                depth_or_array_layers: staves::LAYERS,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let glyph_view = glyph_tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(d2a),
            ..Default::default()
        });
        let bake_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bake"),
            entries: &[
                engine::gfx::storage_entry(0, cs, true),
                uniform_entry(1, cs, false, std::mem::size_of_val(&ranges) as u64),
                storage_tex(2, wgpu::TextureFormat::R32Float, d2a),
            ],
        });
        let bake_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bake"),
            layout: &bake_layout,
            entries: &entries(&[
                seg_buf.as_entire_binding(),
                range_buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&glyph_view),
            ]),
        });
        let bake_pipe = compute(gpu, "bake", &bake_layout, &shaders.module(gpu, "bake"), "bake");

        // The tracer.
        let trace_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("trace"),
            entries: &[
                uniform_entry(0, cs, false, std::mem::size_of::<TraceU>() as u64),
                unfilterable(1, cs, d2a),
                unfilterable(2, cs, d2),
                unfilterable(3, cs, d2),
                storage_tex(4, wgpu::TextureFormat::Rgba32Float, d2),
                storage_tex(5, wgpu::TextureFormat::R32Float, d2),
            ],
        });
        let trace_pipe = compute(gpu, "trace", &trace_layout, &shaders.module(gpu, "trace"), "trace");
        let ubuf = gpu.empty("trace", wgpu::BufferUsages::UNIFORM, std::mem::size_of::<TraceU>() as u64);

        // Showing it.
        let fs = wgpu::ShaderStages::FRAGMENT;
        let show_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("show"),
            entries: &[unfilterable(0, fs, d2), unfilterable(1, fs, d2)],
        });
        let sl = gpu.layout("show", &[&show_layout]);
        let module = shaders.module(gpu, "show");
        let show_pipe = gpu.pipeline(PipeDesc::scene(gpu, "show", &sl, &module, "vs_show", "fs_show"));

        let module = shaders.module(gpu, "logo");
        let logo = LogoPass::new(gpu, &module);

        Ok(Gfx {
            bake_pipe,
            bake_group,
            baked: false,
            glyph_view,
            _glyph_tex: glyph_tex,
            _segs: seg_buf,
            _ranges: range_buf,
            trace_pipe,
            trace_layout,
            show_pipe,
            show_layout,
            ubuf,
            history: None,
            current: 0,
            last: None,
            frame: 0,
            reset: true,
            logo,
        })
    }

    fn make_history(&self, gpu: &Gpu, size: [u32; 2]) -> History {
        let tex = |label: &str, format: wgpu::TextureFormat| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size[0].max(1),
                    height: size[1].max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let rgba = wgpu::TextureFormat::Rgba32Float;
        let r = wgpu::TextureFormat::R32Float;
        let (c0, c1, z0, z1) = (tex("history colour", rgba), tex("history colour", rgba), tex("history depth", r), tex("history depth", r));
        let (vc0, vc1, vz0, vz1) = (view(&c0), view(&c1), view(&z0), view(&z1));
        let trace_group = |read: (&wgpu::TextureView, &wgpu::TextureView), write: (&wgpu::TextureView, &wgpu::TextureView)| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("trace"),
                layout: &self.trace_layout,
                entries: &entries(&[
                    self.ubuf.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&self.glyph_view),
                    wgpu::BindingResource::TextureView(read.0),
                    wgpu::BindingResource::TextureView(read.1),
                    wgpu::BindingResource::TextureView(write.0),
                    wgpu::BindingResource::TextureView(write.1),
                ]),
            })
        };
        let show_group = |c: &wgpu::TextureView, z: &wgpu::TextureView| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("show"),
                layout: &self.show_layout,
                entries: &entries(&[wgpu::BindingResource::TextureView(c), wgpu::BindingResource::TextureView(z)]),
            })
        };
        History {
            size,
            trace: [trace_group((&vc1, &vz1), (&vc0, &vz0)), trace_group((&vc0, &vz0), (&vc1, &vz1))],
            show: [show_group(&vc0, &vz0), show_group(&vc1, &vz1)],
            _textures: vec![c0, c1, z0, z1],
        }
    }
}

/// How the history takes this frame: samples, cap, and whether it starts
/// over, from whether it shows what the last one did.
pub fn gather(same: bool, reset: bool) -> (f32, f32, bool) {
    if same && !reset {
        (STILL_SPP, STILL_CAP, false)
    } else {
        (MOVING_SPP, MOVING_CAP, reset)
    }
}

impl Scene for Gfx {
    type Frame = FrameDesc;

    fn seek(&mut self, _t: f64) {
        self.reset = true;
    }

    fn prepare(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, _views: &Views, frame: &FrameDesc, size: [u32; 2]) {
        let size = [size[0].max(1), size[1].max(1)];
        if !self.baked {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("bake staves"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.bake_pipe);
            pass.set_bind_group(0, &self.bake_group, &[]);
            pass.dispatch_workgroups(GLYPH_RES / 8, GLYPH_RES / 8, staves::LAYERS);
            drop(pass);
            self.baked = true;
        }
        if self.history.as_ref().is_none_or(|h| h.size != size) {
            self.history = Some(self.make_history(gpu, size));
            self.reset = true;
        }
        let content = frame.trace.content();
        let previous = self.last;
        let scene_changed = previous.is_none_or(|p| p.scene[0] != content.scene[0] || p.scene[2] != content.scene[2] || p.look[2] != content.look[2] || p.look[0] != content.look[0]);
        let (spp, cap, reset) = gather(previous == Some(content), self.reset || scene_changed);
        self.reset = false;
        self.last = Some(content);
        self.frame = self.frame.wrapping_add(1);
        let mut u = frame.trace;
        let prev = previous.unwrap_or(content);
        u.peye = prev.eye;
        u.pfwd = prev.fwd;
        u.pright = prev.right;
        u.pup = prev.up;
        u.look[1] = spp;
        u.frame = [(self.frame % 1_000_000) as f32, cap, if reset { 1.0 } else { 0.0 }, frame.trace.frame[3]];
        gpu.queue.write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&u));
        let write = 1 - self.current;
        if let Some(h) = &self.history
            && let Some(group) = h.trace.get(write)
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("trace"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.trace_pipe);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(size[0].div_ceil(8), size[1].div_ceil(8), 1);
            drop(pass);
            self.current = write;
        }
        self.logo.prepare(gpu, frame.logo.as_ref());
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, frame: &FrameDesc, _size: [u32; 2]) {
        if views.is_empty() {
            return;
        }
        if let Some(group) = self.history.as_ref().and_then(|h| h.show.get(self.current)) {
            views.bind_frame(pass);
            pass.set_pipeline(&self.show_pipe);
            pass.set_bind_group(1, group, &[]);
            pass.draw(0..3, 0..1);
        }
        if frame.logo.is_some_and(|l| l.a[0] > 0.0) {
            views.bind_frame(pass);
            self.logo.draw(pass, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaders_are_valid() {
        engine::shader::validate(&shaders(), &["trace", "bake", "show", "logo"]).unwrap();
    }

    /// The tracer's uniform is the shader's: sixteen vec4s.
    #[test]
    fn uniform_layout() {
        assert_eq!(std::mem::size_of::<TraceU>(), 256);
        assert!(COMMON.contains("frame: vec4<f32>,\n};"));
        assert!(COMMON.contains(&format!("const GRES: i32 = {GLYPH_RES};")));
        assert!(BAKE.contains(&format!("const RES: u32 = {GLYPH_RES}u;")));
        assert!(BAKE.contains(&format!("array<vec4<u32>, {}>", staves::LAYERS)));
        assert!(GLYPH_RES.is_multiple_of(8));
    }

    /// A still picture gathers more and keeps it; a moving or new one
    /// takes one sample and holds a short memory; a reset starts over.
    #[test]
    fn the_history_gathers_when_still() {
        let (s, c, r) = gather(true, false);
        assert!(s > MOVING_SPP && c > 1000.0 && !r);
        let (s, c, r) = gather(false, false);
        assert!(s == MOVING_SPP && c < 100.0 && !r);
        assert!(gather(true, true).2 && gather(false, true).2);
        // Changing only the bookkeeping is the same picture.
        let mut a = TraceU::default();
        a.look_at(glam::Vec3::new(0.0, 2.0, 8.0), glam::Vec3::ZERO, 40.0, 1.6);
        let mut b = a;
        b.frame = [9.0, 3.0, 1.0, a.frame[3]];
        b.peye = [1.0; 4];
        assert_eq!(a.content(), b.content());
        b.scene[1] = 1.0;
        assert_ne!(a.content(), b.content());
    }

    /// The camera's frame is orthonormal and looks at its target.
    #[test]
    fn the_camera_frame() {
        let mut u = TraceU::default();
        let eye = glam::Vec3::new(3.0, 1.7, 5.0);
        let target = glam::Vec3::new(-0.4, 1.0, -2.5);
        u.look_at(eye, target, 45.0, 1.6);
        let v = |a: [f32; 4]| glam::Vec3::new(a[0], a[1], a[2]);
        let (f, r, up) = (v(u.fwd), v(u.right), v(u.up));
        for x in [f, r, up] {
            assert!((x.length() - 1.0).abs() < 1e-5);
        }
        assert!(f.dot(r).abs() < 1e-5 && f.dot(up).abs() < 1e-5 && r.dot(up).abs() < 1e-5);
        assert!(f.dot((target - eye).normalize()) > 0.9999);
        assert!(up.y > 0.0);
    }
}
