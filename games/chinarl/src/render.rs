//! A [`Scene`] drawn: the map in one pass over the picture, the figures and
//! words as quads, two blurs of that, and the look's finish over it all.

use crate::glyphs::{SIDE, Type};
use crate::look::Look;
use crate::scene::{MAP, SIZE, Scene};
use gpu::wgpu::{self, BindingResource as Res, ShaderStages, TextureFormat, TextureUsages};
use gpu::{Dynamic, Gpu, GpuError, Texture, post};

const HDR: TextureFormat = TextureFormat::Rgba16Float;
const BASE: &str = include_str!("base.wgsl");

/// The whole shader of a look.
pub fn source(look: &Look) -> String {
    gpu::wgsl::join(&[BASE, look.wgsl])
}

struct Pipes {
    ground: wgpu::RenderPipeline,
    quads: wgpu::RenderPipeline,
    across: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
}

/// A picture half blurred and the one it is finished in.
struct Blur {
    half: wgpu::TextureView,
    done: wgpu::TextureView,
}

pub struct Render {
    format: TextureFormat,
    drawing: wgpu::BindGroupLayout,
    reading: wgpu::BindGroupLayout,
    finishing: wgpu::BindGroupLayout,
    /// Each look's pipelines, made when it is first drawn.
    pipes: Vec<(&'static str, Pipes)>,
    frame: wgpu::Buffer,
    cells: Dynamic,
    quads: Dynamic,
    atlas: Texture,
    sampler: wgpu::Sampler,
    scene: wgpu::TextureView,
    soft: Blur,
    wide: Blur,
}

impl Render {
    /// `format` is the target's: an sRGB one (the finish writes linear light).
    pub fn new(gpu: &Gpu, format: TextureFormat) -> Render {
        let d = &gpu.device;
        let both = ShaderStages::VERTEX_FRAGMENT;
        let drawing = post::layout(
            d,
            "drawing",
            &[
                post::uniform_in(0, both),
                post::storage_in(1, both, true),
                post::storage_in(2, both, true),
                post::picture(3, true),
                post::sampler(4),
            ],
        );
        let reading = post::layout(d, "blurring", &[post::sampler(4), post::picture(5, true)]);
        let finishing = post::layout(
            d,
            "finishing",
            &[
                post::uniform_in(0, both),
                post::sampler(4),
                post::picture(5, true),
                post::picture(6, true),
                post::picture(7, true),
            ],
        );
        let target = |label, by: u32| {
            let size = SIZE.map(|v| v as u32 / by);
            let usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
            gpu::texture(d, label, size, 1, HDR, usage)
        };
        let blur = |by| Blur {
            half: target("half blurred", by),
            done: target("blurred", by),
        };
        Render {
            format,
            drawing,
            reading,
            finishing,
            pipes: Vec::new(),
            frame: post::uniform_buffer(d, "frame", size_of::<crate::scene::Frame>() as u64),
            cells: Dynamic::new("cells", wgpu::BufferUsages::STORAGE),
            quads: Dynamic::new("quads", wgpu::BufferUsages::STORAGE),
            atlas: Texture::new(gpu, "glyphs", [SIDE, SIDE], TextureFormat::Rg8Unorm),
            sampler: post::sampler_linear(d, "smooth"),
            scene: target("scene", 1),
            soft: blur(4),
            wide: blur(16),
        }
    }

    fn pipes(&self, gpu: &Gpu, look: &Look) -> Pipes {
        let d = &gpu.device;
        let module = gpu::wgsl::module(d, look.key, &[BASE, look.wgsl]);
        let plain = |format| wgpu::ColorTargetState {
            format,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        };
        let whole = |label, layout, fs, format| {
            post_pipeline(d, label, layout, &module, ("vs_post", fs), plain(format), 3)
        };
        let blended = wgpu::ColorTargetState {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ..plain(HDR)
        };
        Pipes {
            ground: post_pipeline(
                d,
                "ground",
                &self.drawing,
                &module,
                ("vs", "fs_ground"),
                plain(HDR),
                3,
            ),
            quads: post_pipeline(
                d,
                "quads",
                &self.drawing,
                &module,
                ("vs_quad", "fs_quad"),
                blended,
                4,
            ),
            across: whole("across", &self.reading, "fs_across", HDR),
            down: whole("down", &self.reading, "fs_down", HDR),
            finish: whole("finish", &self.finishing, "fs_finish", self.format),
        }
    }

    /// Draws `scene` in `look` into `target`, over the part of it given as
    /// x, y, width and height.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        look: &'static Look,
        scene: &Scene,
        glyphs: &mut Type,
        target: &wgpu::TextureView,
        [x, y, w, h]: [f32; 4],
    ) -> Result<(), GpuError> {
        if !self.pipes.iter().any(|(key, _)| *key == look.key) {
            let made = self.pipes(gpu, look);
            self.pipes.push((look.key, made));
        }
        gpu.queue
            .write_buffer(&self.frame, 0, bytemuck::bytes_of(&scene.frame));
        self.cells.write(gpu, bytemuck::cast_slice(&scene.cells));
        self.quads.write(gpu, bytemuck::cast_slice(&scene.quads));
        if let Some(bytes) = glyphs.taken() {
            self.atlas.write(gpu, bytes, SIDE * 2);
        }
        let (Some((_, pipes)), Some(cells), Some(quads)) = (
            self.pipes.iter().find(|(key, _)| *key == look.key),
            self.cells.buffer(),
            self.quads.buffer(),
        ) else {
            return Ok(());
        };
        let d = &gpu.device;
        let sampler = || Res::Sampler(&self.sampler);
        let drawing = post::bind_at(
            d,
            "drawing",
            &self.drawing,
            &[
                (0, self.frame.as_entire_binding()),
                (1, cells.as_entire_binding()),
                (2, quads.as_entire_binding()),
                (3, Res::TextureView(&self.atlas.view)),
                (4, sampler()),
            ],
        );
        let mut encoder = d.create_command_encoder(&Default::default());
        {
            let mut pass = post::pass(&mut encoder, "scene", &self.scene, Some(wgpu::Color::BLACK));
            pass.set_bind_group(0, &drawing, &[]);
            pass.set_pipeline(&pipes.ground);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&pipes.quads);
            let all = u32::try_from(scene.quads.len()).unwrap_or(0);
            pass.set_scissor_rect(0, 0, MAP as u32, SIZE[1] as u32);
            pass.draw(0..4, 0..scene.on_map);
            pass.set_scissor_rect(0, 0, SIZE[0] as u32, SIZE[1] as u32);
            pass.draw(0..4, scene.on_map..all);
        }
        for (from, pipe, to) in [
            (&self.scene, &pipes.across, &self.soft.half),
            (&self.soft.half, &pipes.down, &self.soft.done),
            (&self.soft.done, &pipes.across, &self.wide.half),
            (&self.wide.half, &pipes.down, &self.wide.done),
        ] {
            let bound = post::bind_at(
                d,
                "blurring",
                &self.reading,
                &[(4, sampler()), (5, Res::TextureView(from))],
            );
            let mut pass = post::pass(&mut encoder, "blur", to, Some(wgpu::Color::BLACK));
            pass.set_bind_group(0, &bound, &[]);
            pass.set_pipeline(pipe);
            pass.draw(0..3, 0..1);
        }
        let finishing = post::bind_at(
            d,
            "finishing",
            &self.finishing,
            &[
                (0, self.frame.as_entire_binding()),
                (4, sampler()),
                (5, Res::TextureView(&self.scene)),
                (6, Res::TextureView(&self.soft.done)),
                (7, Res::TextureView(&self.wide.done)),
            ],
        );
        {
            let mut pass = post::pass(&mut encoder, "finish", target, Some(wgpu::Color::BLACK));
            pass.set_viewport(x, y, w, h, 0.0, 1.0);
            pass.set_bind_group(0, &finishing, &[]);
            pass.set_pipeline(&pipes.finish);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([encoder.finish()]);
        gpu.check()
    }
}

/// A pipeline of no vertex buffers: a triangle over the picture (three
/// corners) or quads (four, as a strip).
fn post_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    module: &wgpu::ShaderModule,
    (vs, fs): (&str, &str),
    target: wgpu::ColorTargetState,
    corners: u32,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    let topology = match corners {
        4 => wgpu::PrimitiveTopology::TriangleStrip,
        _ => wgpu::PrimitiveTopology::TriangleList,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vs),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            targets: &[Some(target)],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
