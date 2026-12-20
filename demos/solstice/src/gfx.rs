//! GPU pipeline for SOLSTICE:
//! 1. One-time compute bake of 6 geometric stave layers into 1024x1024x6 R32Float SDFs (`bake.wgsl`)
//! 2. Per-frame 4-bounce Monte Carlo compute path tracer with ping-pong RGBA32F/R32F temporal
//!    reprojection accumulation (`common.wgsl` + `scenes.wgsl` + `trace.wgsl`)
//! 3. Depth-aware edge-preserving resolve (`show.wgsl`)
//! 4. Additive HDR GPU-instanced motes depth-occluded against the path-traced distance buffer (`motes.wgsl`)
//! 5. Gold-veined obsidian dot-matrix title (`logo.wgsl` + `logo_z.wgsl`)

use crate::staves;
use bytemuck::{Pod, Zeroable};
pub use engine::gfx::LogoU;
use engine::gfx::{
    Frame, Glyph, Gpu, LogoPass, PipeDesc, PostU, Scene, Stage, Views, additive, entries,
    uniform_entry,
};
use engine::shader::Shaders;

const COMMON: &str = include_str!("shaders/common.wgsl");
const SCENES: &str = include_str!("shaders/scenes.wgsl");
const TRACE: &str = include_str!("shaders/trace.wgsl");
const BAKE: &str = include_str!("shaders/bake.wgsl");
const SHOW: &str = include_str!("shaders/show.wgsl");
const MOTES: &str = include_str!("shaders/motes.wgsl");
const LOGO: &str = include_str!("shaders/logo.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");

pub const TITLE: &str = "SOLSTICE";
pub const GLYPH_RES: u32 = 1024;
pub const N_MOTES: u32 = 3600;
pub const MOVING_SPP: f32 = 1.0;
pub const STILL_SPP: f32 = 8.0;
pub const MOVING_CAP: f32 = 10.0;
pub const STILL_CAP: f32 = 65_536.0;

pub fn shaders() -> Shaders {
    Shaders::new()
        .with_logo(TITLE)
        .with("trace", format!("{COMMON}\n{SCENES}\n{TRACE}"))
        .with("bake", BAKE)
        .with("show", SHOW)
        .with("motes", MOTES)
        .with("logo_z", LOGO_Z)
        .with("logo", LOGO)
}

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
    pub scene: [f32; 4],
    pub look: [f32; 4],
    pub sun: [f32; 4],
    pub sun2: [f32; 4],
    pub glow: [f32; 4],
    pub anim: [f32; 4],
    pub anim2: [f32; 4],
    pub frame: [f32; 4],
}

impl TraceU {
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

struct History {
    size: [u32; 2],
    _textures: Vec<wgpu::Texture>,
    trace: [wgpu::BindGroup; 2],
    show: [wgpu::BindGroup; 2],
    motes: [wgpu::BindGroup; 2],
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
    motes_pipe: wgpu::RenderPipeline,
    motes_layout: wgpu::BindGroupLayout,
    ubuf: wgpu::Buffer,
    history: Option<History>,
    current: usize,
    last: Option<TraceU>,
    frame: u32,
    reset: bool,
    logo: LogoPass,
}

fn unfilterable(
    binding: u32,
    vis: wgpu::ShaderStages,
    dim: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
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

fn storage_tex(
    binding: u32,
    format: wgpu::TextureFormat,
    dim: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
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

fn compute(
    gpu: &Gpu,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    module: &wgpu::ShaderModule,
    entry: &str,
) -> wgpu::ComputePipeline {
    let pl = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
    gpu.device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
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
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let fs = wgpu::ShaderStages::FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let d2a = wgpu::TextureViewDimension::D2Array;
        let u_size = std::mem::size_of::<TraceU>() as u64;

        // 1. One-time SDF stave baker.
        let (segs, ranges) = staves::segments();
        let seg_buf = gpu.buffer(
            "solstice stave segments",
            wgpu::BufferUsages::STORAGE,
            bytemuck::cast_slice(&segs),
            32,
        );
        let range_buf = gpu.buffer(
            "solstice stave ranges",
            wgpu::BufferUsages::UNIFORM,
            bytemuck::cast_slice(&ranges),
            16,
        );
        let glyph_tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("solstice staves"),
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
        let bake_layout =
            gpu.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("solstice bake"),
                    entries: &[
                        engine::gfx::storage_entry(0, cs, true),
                        uniform_entry(1, cs, false, std::mem::size_of_val(&ranges) as u64),
                        storage_tex(2, wgpu::TextureFormat::R32Float, d2a),
                    ],
                });
        let bake_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("solstice bake"),
            layout: &bake_layout,
            entries: &entries(&[
                seg_buf.as_entire_binding(),
                range_buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&glyph_view),
            ]),
        });
        let bake_pipe = compute(
            gpu,
            "solstice bake",
            &bake_layout,
            &shaders.module(gpu, "bake"),
            "bake",
        );

        // 2. Path tracer.
        let trace_layout =
            gpu.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("solstice trace"),
                    entries: &[
                        uniform_entry(0, cs, false, u_size),
                        unfilterable(1, cs, d2a),
                        unfilterable(2, cs, d2),
                        unfilterable(3, cs, d2),
                        storage_tex(4, wgpu::TextureFormat::Rgba32Float, d2),
                        storage_tex(5, wgpu::TextureFormat::R32Float, d2),
                    ],
                });
        let trace_pipe = compute(
            gpu,
            "solstice trace",
            &trace_layout,
            &shaders.module(gpu, "trace"),
            "trace",
        );
        let ubuf = gpu.empty("solstice trace u", wgpu::BufferUsages::UNIFORM, u_size);

        // 3. Edge-preserving show pass.
        let show_layout =
            gpu.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("solstice show"),
                    entries: &[unfilterable(0, fs, d2), unfilterable(1, fs, d2)],
                });
        let sl = gpu.layout("solstice show", &[&show_layout]);
        let show_mod = shaders.module(gpu, "show");
        let show_pipe = gpu.pipeline(PipeDesc::scene(
            gpu,
            "solstice show",
            &sl,
            &show_mod,
            "vs_show",
            "fs_show",
        ));

        // 4. Additive HDR GPU-instanced motes depth-occluded against traced depth.
        let motes_layout =
            gpu.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("solstice motes"),
                    entries: &[uniform_entry(0, vf, false, u_size), unfilterable(1, fs, d2)],
                });
        let ml = gpu.layout("solstice motes", &[&motes_layout]);
        let motes_mod = shaders.module(gpu, "motes");
        let motes_pipe = gpu.pipeline(PipeDesc {
            blend: additive(),
            ..PipeDesc::scene(
                gpu,
                "solstice motes",
                &ml,
                &motes_mod,
                "vs_mote",
                "fs_mote",
            )
        });

        // 5. Title overlay.
        let logo_mod = shaders.module(gpu, "logo");
        let logo = LogoPass::new(gpu, &logo_mod);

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
            motes_pipe,
            motes_layout,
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
        let (c0, c1, z0, z1) = (
            tex("solstice colour 0", rgba),
            tex("solstice colour 1", rgba),
            tex("solstice depth 0", r),
            tex("solstice depth 1", r),
        );
        let (vc0, vc1, vz0, vz1) = (view(&c0), view(&c1), view(&z0), view(&z1));
        let trace_group = |read: (&wgpu::TextureView, &wgpu::TextureView),
                           write: (&wgpu::TextureView, &wgpu::TextureView)| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("solstice trace"),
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
                label: Some("solstice show"),
                layout: &self.show_layout,
                entries: &entries(&[
                    wgpu::BindingResource::TextureView(c),
                    wgpu::BindingResource::TextureView(z),
                ]),
            })
        };
        let motes_group = |z: &wgpu::TextureView| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("solstice motes"),
                layout: &self.motes_layout,
                entries: &entries(&[
                    self.ubuf.as_entire_binding(),
                    wgpu::BindingResource::TextureView(z),
                ]),
            })
        };
        History {
            size,
            trace: [
                trace_group((&vc1, &vz1), (&vc0, &vz0)),
                trace_group((&vc0, &vz0), (&vc1, &vz1)),
            ],
            show: [show_group(&vc0, &vz0), show_group(&vc1, &vz1)],
            motes: [motes_group(&vz0), motes_group(&vz1)],
            _textures: vec![c0, c1, z0, z1],
        }
    }
}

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

    fn prepare(
        &mut self,
        gpu: &Gpu,
        enc: &mut wgpu::CommandEncoder,
        _views: &Views,
        frame: &FrameDesc,
        size: [u32; 2],
    ) {
        let size = [size[0].max(1), size[1].max(1)];
        if !self.baked {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("bake solstice staves"),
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
        let scene_changed = previous.is_none_or(|p| {
            p.scene[0] != content.scene[0]
                || p.scene[2] != content.scene[2]
                || p.look[0] != content.look[0]
                || p.look[2] != content.look[2]
        });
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
        u.frame = [
            (self.frame % 1_000_000) as f32,
            cap,
            if reset { 1.0 } else { 0.0 },
            frame.trace.frame[3],
        ];
        gpu.queue.write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&u));

        let write = 1 - self.current;
        if let Some(h) = &self.history
            && let Some(group) = h.trace.get(write)
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("solstice trace"),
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

    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        views: &Views,
        frame: &FrameDesc,
        _size: [u32; 2],
    ) {
        if views.is_empty() {
            return;
        }
        if let Some(h) = &self.history {
            if let Some(show_group) = h.show.get(self.current) {
                views.bind_frame(pass);
                pass.set_pipeline(&self.show_pipe);
                pass.set_bind_group(1, show_group, &[]);
                pass.draw(0..3, 0..1);
            }
            if frame.trace.glow[3] > 0.005
                && let Some(motes_group) = h.motes.get(self.current)
            {
                views.bind_frame(pass);
                pass.set_pipeline(&self.motes_pipe);
                pass.set_bind_group(1, motes_group, &[]);
                pass.draw(0..6, 0..N_MOTES);
            }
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
    fn all_shaders_validate() {
        engine::shader::validate(&shaders(), &["trace", "bake", "show", "motes", "logo"]).unwrap();
    }

    #[test]
    fn uniform_layout_and_bake_match() {
        assert_eq!(std::mem::size_of::<TraceU>(), 256);
        assert!(COMMON.contains("frame: vec4<f32>,\n};"));
        assert!(COMMON.contains(&format!("const GRES: i32 = {GLYPH_RES};")));
        assert!(BAKE.contains(&format!("const RES: u32 = {GLYPH_RES}u;")));
        assert!(BAKE.contains(&format!("array<vec4<u32>, {}>", staves::LAYERS)));
        assert!(GLYPH_RES.is_multiple_of(8));
    }

    #[test]
    fn history_gathering_and_camera_frame() {
        let (s, c, r) = gather(true, false);
        assert!(s > MOVING_SPP && c > 1000.0 && !r);
        let (s, c, r) = gather(false, false);
        assert!(s == MOVING_SPP && c < 100.0 && !r);
        assert!(gather(true, true).2 && gather(false, true).2);

        let mut u = TraceU::default();
        let eye = glam::Vec3::new(3.5, 2.0, 6.2);
        let target = glam::Vec3::new(0.0, 1.3, -1.2);
        u.look_at(eye, target, 45.0, 1.6);
        let v = |a: [f32; 4]| glam::Vec3::new(a[0], a[1], a[2]);
        let (f, r, up) = (v(u.fwd), v(u.right), v(u.up));
        for x in [f, r, up] {
            assert!((x.length() - 1.0).abs() < 1e-5);
        }
        assert!(f.dot(r).abs() < 1e-5 && f.dot(up).abs() < 1e-5 && r.dot(up).abs() < 1e-5);
        assert!(f.dot((target - eye).normalize()) > 0.9999);
    }
}
