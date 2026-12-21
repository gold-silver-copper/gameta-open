//! Shared 4-bounce temporal Monte Carlo compute path-tracer engine used by
//! `galdr` and `solstice` (one-time 1024x1024 SDF layer bake, ping-pong
//! RGBA32F/R32F temporal reprojection accumulation, edge-preserving resolve,
//! optional additive depth-occluded motes pass, and dot-matrix `LogoPass`).

use bytemuck::{Pod, Zeroable};
pub use engine::gfx::LogoU;
use engine::gfx::{
    Frame, Glyph, Gpu, LogoPass, PipeDesc, PostU, Scene, Stage, Views, additive, entries,
    uniform_entry,
};
use engine::shader::Shaders;

pub const GLYPH_RES: u32 = 1024;
pub const MOVING_SPP: f32 = 1.0;
pub const STILL_SPP: f32 = 8.0;
pub const MOVING_CAP: f32 = 10.0;
pub const STILL_CAP: f32 = 65_536.0;

/// Compute tracer uniform (`U` in common.wgsl — 16 vec4s = 256 bytes).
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

    pub fn content(&self) -> TraceU {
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

pub fn gather(still: bool, reset: bool) -> (f32, f32, bool) {
    if still {
        (STILL_SPP, STILL_CAP, reset)
    } else {
        (MOVING_SPP, MOVING_CAP, reset)
    }
}

struct History {
    size: [u32; 2],
    _textures: Vec<wgpu::Texture>,
    trace: [wgpu::BindGroup; 2],
    show: [wgpu::BindGroup; 2],
    motes: Option<[wgpu::BindGroup; 2]>,
}

pub struct PathtraceGfx {
    label: &'static str,
    layers: u32,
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
    motes: Option<(wgpu::RenderPipeline, wgpu::BindGroupLayout, u32)>,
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

impl PathtraceGfx {
    pub fn new(
        gpu: &Gpu,
        label: &'static str,
        shaders: &Shaders,
        layers: u32,
        segs_bytes: &[u8],
        ranges_bytes: &[u8],
        motes_count: Option<u32>,
    ) -> Result<Self, String> {
        let cs = wgpu::ShaderStages::COMPUTE;
        let fs = wgpu::ShaderStages::FRAGMENT;
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let d2a = wgpu::TextureViewDimension::D2Array;
        let u_size = size_of::<TraceU>() as u64;

        let seg_buf = gpu.buffer("stave segments", wgpu::BufferUsages::STORAGE, segs_bytes, 32);
        let range_buf = gpu.buffer("stave ranges", wgpu::BufferUsages::UNIFORM, ranges_bytes, 16);
        let glyph_tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("staves"),
            size: wgpu::Extent3d {
                width: GLYPH_RES,
                height: GLYPH_RES,
                depth_or_array_layers: layers,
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
        let bake_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("bake"),
                entries: &[
                    engine::gfx::storage_entry(0, cs, true),
                    uniform_entry(1, cs, false, ranges_bytes.len() as u64),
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

        let trace_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("trace"),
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
            "trace",
            &trace_layout,
            &shaders.module(gpu, "trace"),
            "trace",
        );
        let ubuf = gpu.empty("trace u", wgpu::BufferUsages::UNIFORM, u_size);

        let show_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("show"),
                entries: &[unfilterable(0, fs, d2), unfilterable(1, fs, d2)],
            });
        let sl = gpu.layout("show", &[&show_layout]);
        let show_mod = shaders.module(gpu, "show");
        let show_pipe = gpu.pipeline(PipeDesc::scene(
            gpu,
            "show",
            &sl,
            &show_mod,
            "vs_show",
            "fs_show",
        ));

        let motes = motes_count.map(|count| {
            let layout = gpu
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("motes"),
                    entries: &[uniform_entry(0, vf, false, u_size), unfilterable(1, fs, d2)],
                });
            let ml = gpu.layout("motes", &[&layout]);
            let mmod = shaders.module(gpu, "motes");
            let pipe = gpu.pipeline(PipeDesc {
                blend: additive(),
                ..PipeDesc::scene(gpu, "motes", &ml, &mmod, "vs_mote", "fs_mote")
            });
            (pipe, layout, count)
        });

        let logo_mod = shaders.module(gpu, "logo");
        let logo = LogoPass::new(gpu, &logo_mod);

        Ok(Self {
            label,
            layers,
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
            motes,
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
        let c0 = tex("pt col 0", wgpu::TextureFormat::Rgba32Float);
        let c1 = tex("pt col 1", wgpu::TextureFormat::Rgba32Float);
        let d0 = tex("pt dep 0", wgpu::TextureFormat::R32Float);
        let d1 = tex("pt dep 1", wgpu::TextureFormat::R32Float);
        let (cv0, cv1) = (view(&c0), view(&c1));
        let (dv0, dv1) = (view(&d0), view(&d1));

        let mk_trace = |rc: &wgpu::TextureView, rd: &wgpu::TextureView, wc: &wgpu::TextureView, wd: &wgpu::TextureView| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("trace"),
                layout: &self.trace_layout,
                entries: &entries(&[
                    self.ubuf.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&self.glyph_view),
                    wgpu::BindingResource::TextureView(rc),
                    wgpu::BindingResource::TextureView(rd),
                    wgpu::BindingResource::TextureView(wc),
                    wgpu::BindingResource::TextureView(wd),
                ]),
            })
        };
        let mk_show = |c: &wgpu::TextureView, d: &wgpu::TextureView| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("show"),
                layout: &self.show_layout,
                entries: &entries(&[
                    wgpu::BindingResource::TextureView(c),
                    wgpu::BindingResource::TextureView(d),
                ]),
            })
        };
        let motes = self.motes.as_ref().map(|(_, ml, _)| {
            let mk = |d: &wgpu::TextureView| {
                gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("motes"),
                    layout: ml,
                    entries: &entries(&[
                        self.ubuf.as_entire_binding(),
                        wgpu::BindingResource::TextureView(d),
                    ]),
                })
            };
            [mk(&dv0), mk(&dv1)]
        });
        History {
            size,
            _textures: vec![c0, c1, d0, d1],
            trace: [mk_trace(&cv1, &dv1, &cv0, &dv0), mk_trace(&cv0, &dv0, &cv1, &dv1)],
            show: [mk_show(&cv0, &dv0), mk_show(&cv1, &dv1)],
            motes,
        }
    }
}

impl Scene for PathtraceGfx {
    type Frame = FrameDesc;

    fn prepare(
        &mut self,
        gpu: &Gpu,
        enc: &mut wgpu::CommandEncoder,
        _views: &Views,
        frame: &FrameDesc,
        size: [u32; 2],
    ) {
        if !self.baked {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("bake"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.bake_pipe);
            pass.set_bind_group(0, &self.bake_group, &[]);
            pass.dispatch_workgroups(GLYPH_RES / 8, GLYPH_RES / 8, self.layers);
            drop(pass);
            self.baked = true;
        }

        if self.history.as_ref().is_none_or(|h| h.size != size) {
            self.history = Some(self.make_history(gpu, size));
            self.current = 0;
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
                label: Some(self.label),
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

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, frame: &FrameDesc, _: [u32; 2]) {
        if views.is_empty() {
            return;
        }
        if let Some(h) = &self.history {
            if let Some(group) = h.show.get(self.current) {
                views.bind_frame(pass);
                pass.set_pipeline(&self.show_pipe);
                pass.set_bind_group(1, group, &[]);
                pass.draw(0..3, 0..1);
            }
            if let (Some((mpipe, _, count)), Some(mgroups)) = (&self.motes, &h.motes)
                && let Some(mgroup) = mgroups.get(self.current)
            {
                views.bind_frame(pass);
                pass.set_pipeline(mpipe);
                pass.set_bind_group(1, mgroup, &[]);
                pass.draw(0..6, 0..*count);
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
    fn pathtrace_uniform_layout_and_history_laws() {
        assert_eq!(size_of::<TraceU>(), 256);
        assert!(GLYPH_RES.is_multiple_of(8));
        let (s, c, r) = gather(true, false);
        assert!(s > MOVING_SPP && c > 1000.0 && !r);
        let (s, c, r) = gather(false, false);
        assert!(s == MOVING_SPP && c < 100.0 && !r);
        assert!(gather(true, true).2 && gather(false, true).2);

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
        assert!(up.y > 0.0);
    }
}
