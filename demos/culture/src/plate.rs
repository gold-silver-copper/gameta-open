//! Shared fullscreen-shader / relief-gallery runtime for the culture studies.
//!
//! Unifies the repeated `Frame`, `wgpu` bind-group/pipeline setup, PNG relief
//! decoding, and optional `Stars` background pass previously duplicated across
//! ten separate culture crates.

use bytemuck::Pod;
use engine::{
    gfx::{self, Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, Views},
    layers::{SkyU, Stars},
    shader::Shaders,
};
use std::io::Cursor;

/// Shared `Frame` payload carrying a Pod uniform block and optional starfield.
pub struct PlateFrame<U: Pod> {
    pub stage: Stage,
    pub post: PostU,
    pub glyphs: Vec<Glyph>,
    pub uniform: U,
    pub sky: Option<SkyU>,
}

impl<U: Pod> Frame for PlateFrame<U> {
    fn stage(&self) -> &Stage {
        &self.stage
    }

    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }

    fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
}

/// How the optional starfield layer is driven by a [`PlateScene`].
#[derive(Clone, Copy)]
pub enum StarsMode {
    None,
    Always(SkyU),
    PerFrame,
}

/// Optional extra binding attached at slot 1 (and sampler at slot 2 for textures).
pub enum PlateExtra<'a> {
    None,
    StaticUniform(&'a [u8]),
    Storage(&'a [u8]),
    Texture2d {
        size: [u32; 2],
        format: wgpu::TextureFormat,
        pixels: &'a [u8],
        repeat: bool,
    },
    Texture2dArray {
        size: [u32; 2],
        layers: u32,
        format: wgpu::TextureFormat,
        pixels: &'a [u8],
    },
}

/// Configuration for building a [`PlateScene`].
pub struct PlateSpec<'a> {
    pub label: &'static str,
    pub shaders: &'a Shaders,
    pub module: &'a str,
    pub vs: &'static str,
    pub fs: &'static str,
    pub uniform_vis: wgpu::ShaderStages,
    pub blend: Option<wgpu::BlendState>,
    pub extra: PlateExtra<'a>,
    pub stars: StarsMode,
    pub bind_view_zero: bool,
    pub extra_pass: Option<(&'static str, &'static str, Option<wgpu::BlendState>, u32, u32)>,
}

impl<'a> PlateSpec<'a> {
    pub fn simple(label: &'static str, shaders: &'a Shaders, module: &'a str) -> Self {
        Self {
            label,
            shaders,
            module,
            vs: "vs",
            fs: "fs",
            uniform_vis: wgpu::ShaderStages::FRAGMENT,
            blend: None,
            extra: PlateExtra::None,
            stars: StarsMode::None,
            bind_view_zero: false,
            extra_pass: None,
        }
    }
}

/// Generic fullscreen-quad `engine::gfx::Scene` for uniform/texture/storage plates.
pub struct PlateScene<U: Pod> {
    pipe: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    buf: wgpu::Buffer,
    stars: Option<(Stars, bool)>,
    bind_view_zero: bool,
    extra_pass: Option<(wgpu::RenderPipeline, u32, u32)>,
    _marker: std::marker::PhantomData<U>,
}

impl<U: Pod> PlateScene<U> {
    pub fn new(gpu: &Gpu, spec: PlateSpec<'_>) -> Result<Self, String> {
        let u_size = size_of::<U>() as u64;
        let buf = gpu.empty(spec.label, wgpu::BufferUsages::UNIFORM, u_size);
        let fs = wgpu::ShaderStages::FRAGMENT;

        let mut layout_entries = vec![gfx::uniform_entry(0, spec.uniform_vis, false, u_size)];
        let extra_buf: Option<wgpu::Buffer>;
        let _extra_tex: Option<wgpu::Texture>;
        let extra_view: Option<wgpu::TextureView>;
        let extra_sampler: Option<wgpu::Sampler>;

        match spec.extra {
            PlateExtra::None => {
                extra_buf = None;
                _extra_tex = None;
                extra_view = None;
                extra_sampler = None;
            }
            PlateExtra::StaticUniform(bytes) => {
                let b = gpu.empty("plate_static", wgpu::BufferUsages::UNIFORM, bytes.len() as u64);
                gpu.queue.write_buffer(&b, 0, bytes);
                layout_entries.push(gfx::uniform_entry(1, fs, false, bytes.len() as u64));
                extra_buf = Some(b);
                _extra_tex = None;
                extra_view = None;
                extra_sampler = None;
            }
            PlateExtra::Storage(bytes) => {
                let b = gpu.buffer("plate_storage", wgpu::BufferUsages::STORAGE, bytes, 0);
                layout_entries.push(gfx::storage_entry(1, fs, true));
                extra_buf = Some(b);
                _extra_tex = None;
                extra_view = None;
                extra_sampler = None;
            }
            PlateExtra::Texture2d {
                size,
                format,
                pixels,
                repeat,
            } => {
                let tex = gpu.upload(spec.label, size, format, pixels);
                let view = tex.create_view(&Default::default());
                let sampler = gfx::linear_sampler(gpu, repeat);
                layout_entries.push(gfx::texture_entry(1, fs, wgpu::TextureViewDimension::D2));
                layout_entries.push(gfx::sampler_entry(2, fs, wgpu::SamplerBindingType::Filtering));
                extra_buf = None;
                _extra_tex = Some(tex);
                extra_view = Some(view);
                extra_sampler = Some(sampler);
            }
            PlateExtra::Texture2dArray {
                size,
                layers,
                format,
                pixels,
            } => {
                let tex = gpu.upload_layers(spec.label, size, layers, format, pixels);
                let view = tex.create_view(&Default::default());
                let sampler = gfx::linear_sampler(gpu, false);
                layout_entries.push(gfx::texture_entry(1, fs, wgpu::TextureViewDimension::D2Array));
                layout_entries.push(gfx::sampler_entry(2, fs, wgpu::SamplerBindingType::Filtering));
                extra_buf = None;
                _extra_tex = Some(tex);
                extra_view = Some(view);
                extra_sampler = Some(sampler);
            }
        }

        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(spec.label),
                entries: &layout_entries,
            });
        let mut resources: Vec<wgpu::BindingResource<'_>> = vec![buf.as_entire_binding()];
        if let Some(b) = &extra_buf {
            resources.push(b.as_entire_binding());
        }
        if let Some(v) = &extra_view {
            resources.push(wgpu::BindingResource::TextureView(v));
        }
        if let Some(s) = &extra_sampler {
            resources.push(wgpu::BindingResource::Sampler(s));
        }
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(spec.label),
            layout: &layout,
            entries: &gfx::entries(&resources),
        });

        let pl = gpu.layout(spec.label, &[&layout]);
        let module = gpu.module(spec.label, &spec.shaders.wgsl(spec.module)?);
        let pipe = gpu.pipeline(PipeDesc {
            blend: spec.blend,
            ..PipeDesc::scene(gpu, spec.label, &pl, &module, spec.vs, spec.fs)
        });
        let extra_pass = spec.extra_pass.map(|(vs, fs_e, blend, verts, insts)| {
            let p = gpu.pipeline(PipeDesc {
                blend,
                ..PipeDesc::scene(gpu, spec.label, &pl, &module, vs, fs_e)
            });
            (p, verts, insts)
        });
        let stars = match spec.stars {
            StarsMode::None => None,
            StarsMode::Always(sky) => {
                let s = Stars::new(gpu);
                s.set(gpu, &sky);
                Some((s, true))
            }
            StarsMode::PerFrame => Some((Stars::new(gpu), false)),
        };
        Ok(Self {
            pipe,
            group,
            buf,
            stars,
            bind_view_zero: spec.bind_view_zero,
            extra_pass,
            _marker: std::marker::PhantomData,
        })
    }
}

impl<U: Pod> Scene for PlateScene<U> {
    type Frame = PlateFrame<U>;

    fn prepare(
        &mut self,
        gpu: &Gpu,
        _: &mut wgpu::CommandEncoder,
        _: &Views,
        f: &PlateFrame<U>,
        _: [u32; 2],
    ) {
        gpu.queue
            .write_buffer(&self.buf, 0, bytemuck::bytes_of(&f.uniform));
        if let (Some((stars, false)), Some(sky)) = (&self.stars, &f.sky) {
            stars.set(gpu, sky);
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, f: &PlateFrame<U>, _: [u32; 2]) {
        if let Some((stars, always)) = &self.stars
            && (*always || f.sky.is_some())
        {
            stars.draw(pass, views, 0);
        }
        if self.bind_view_zero {
            views.bind(pass, 0, [0.0, 1.0]);
        } else {
            views.bind_frame(pass);
        }
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..3, 0..1);
        if let Some((extra, verts, insts)) = &self.extra_pass {
            pass.set_pipeline(extra);
            pass.draw(0..*verts, 0..*insts);
        }
    }
}

/// Decode an embedded 8-bit RGBA PNG into raw pixels, validating exact dimensions.
pub fn decode_png_rgba(bytes: &[u8], expected: [u32; 2]) -> Result<Vec<u8>, String> {
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(|e| e.to_string())?;
    let info = reader.info();
    if [info.width, info.height] != expected
        || info.color_type != png::ColorType::Rgba
        || info.bit_depth != png::BitDepth::Eight
    {
        return Err(format!(
            "unexpected PNG format: {}x{} {:?} {:?}",
            info.width, info.height, info.color_type, info.bit_depth
        ));
    }
    let mut pixels = vec![0u8; (expected[0] as usize) * (expected[1] as usize) * 4];
    reader.next_frame(&mut pixels).map_err(|e| e.to_string())?;
    Ok(pixels)
}
