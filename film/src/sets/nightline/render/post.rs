//! After the scene: bloom, speed streaks and the pressing of light into a
//! picture (post.wgsl). The scene arrives as light in a float image; its
//! bright parts go down a chain of ever smaller images and come back up
//! added together, then scene and bloom are composed into the frame.

use bytemuck::{Pod, Zeroable};
use gpu::{Gpu, texture, wgpu};

const SHADER: &str = include_str!("post.wgsl");
/// The bloom's images: a quarter of the frame each way, then halves.
const LEVELS: usize = 5;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostU {
    drive: [f32; 4],
    aim: [f32; 4],
    texel: [f32; 4],
}

/// What changes frame to frame.
pub struct Drive {
    /// 0 standing .. 1 at 250 km/h.
    pub speed: f32,
    /// The beat's weight, 0..1.
    pub beat: f32,
    pub time: f32,
    /// Where on the frame the car is heading (0..1 each way, y down).
    pub aim: [f32; 2],
    pub exposure: f32,
}

/// One pass: what it reads (through its bind group) and writes.
struct Step {
    pipeline: usize,
    bind: wgpu::BindGroup,
    target: wgpu::TextureView,
}

struct Sized {
    size: [u32; 2],
    scene: wgpu::TextureView,
    steps: Vec<Step>,
    compose: wgpu::BindGroup,
    compose_buf: wgpu::Buffer,
}

pub struct Post {
    hdr: wgpu::TextureFormat,
    encoded: bool,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// bright, down, up.
    pipelines: [wgpu::RenderPipeline; 3],
    compose: wgpu::RenderPipeline,
    sized: Option<Sized>,
}

impl Post {
    /// `hdr`: the scene's float format; `out`: the frame's.
    pub fn new(gpu: &Gpu, hdr: wgpu::TextureFormat, out: wgpu::TextureFormat) -> Post {
        let device = &gpu.device;
        let shader = gpu::wgsl::module(device, "post", &[SHADER]);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                gpu::post::uniform(0),
                gpu::post::sampler(1),
                gpu::post::picture(2, true),
                gpu::post::picture(3, true),
            ],
        });
        let pipeline = |fs: &str, format: wgpu::TextureFormat, add: bool| {
            let target = wgpu::ColorTargetState {
                format,
                blend: add.then_some(wgpu::BlendState {
                    color: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::One,
                        dst_factor: wgpu::BlendFactor::One,
                        operation: wgpu::BlendOperation::Add,
                    },
                    alpha: wgpu::BlendComponent::REPLACE,
                }),
                write_mask: wgpu::ColorWrites::ALL,
            };
            gpu::post::pipeline(device, fs, &layout, &shader, fs, target)
        };
        Post {
            hdr,
            encoded: !out.is_srgb(),
            pipelines: [
                pipeline("bright", hdr, false),
                pipeline("down", hdr, false),
                pipeline("up", hdr, true),
            ],
            compose: pipeline("compose", out, false),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("post"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            layout,
            sized: None,
        }
    }

    /// Makes the images for a frame of `size`; returns the image the scene
    /// is to be drawn (resolved) into.
    pub fn scene(&mut self, gpu: &Gpu, size: [u32; 2]) -> Option<&wgpu::TextureView> {
        if self.sized.as_ref().is_none_or(|s| s.size != size) {
            self.sized = Some(self.sized_for(gpu, size));
        }
        self.sized.as_ref().map(|s| &s.scene)
    }

    fn sized_for(&self, gpu: &Gpu, size: [u32; 2]) -> Sized {
        let device = &gpu.device;
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let scene = texture(device, "scene", size, 1, self.hdr, usage);
        let sizes: Vec<[u32; 2]> = (0..LEVELS)
            .map(|i| size.map(|v| (v >> (i + 2)).max(1)))
            .collect();
        let levels: Vec<wgpu::TextureView> = sizes
            .iter()
            .map(|&s| texture(device, "bloom", s, 1, self.hdr, usage))
            .collect();
        let uniform = |read: [u32; 2]| {
            let u = PostU {
                drive: [0.0; 4],
                aim: [0.0; 4],
                texel: [
                    1.0 / read[0].max(1) as f32,
                    1.0 / read[1].max(1) as f32,
                    0.0,
                    0.0,
                ],
            };
            wgpu::util::DeviceExt::create_buffer_init(
                device,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("post"),
                    contents: bytemuck::bytes_of(&u),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                },
            )
        };
        let bind = |buf: &wgpu::Buffer, first: &wgpu::TextureView, second: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(first),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(second),
                    },
                ],
            })
        };
        // Down the chain (the first step takes the scene's lights), then back up.
        let mut steps = Vec::new();
        let mut read = (&scene, size);
        for (i, (view, &s)) in levels.iter().zip(&sizes).enumerate() {
            steps.push(Step {
                pipeline: usize::from(i > 0),
                bind: bind(&uniform(read.1), read.0, read.0),
                target: view.clone(),
            });
            read = (view, s);
        }
        let pairs = levels
            .iter()
            .zip(&sizes)
            .zip(levels.iter().skip(1).zip(sizes.iter().skip(1)));
        for ((larger, _), (smaller, &s)) in pairs.rev() {
            steps.push(Step {
                pipeline: 2,
                bind: bind(&uniform(s), smaller, smaller),
                target: larger.clone(),
            });
        }
        let compose_buf = uniform(size);
        let bloom = levels.first().unwrap_or(&scene);
        Sized {
            size,
            compose: bind(&compose_buf, &scene, bloom),
            compose_buf,
            scene,
            steps,
        }
    }

    /// The scene (already drawn into [`Post::scene`]'s image) made into the
    /// frame in `target`.
    pub fn run(
        &self,
        gpu: &Gpu,
        (encoder, clock): (&mut wgpu::CommandEncoder, &mut gpu::FrameClock),
        target: &wgpu::TextureView,
        drive: &Drive,
    ) {
        let Some(s) = &self.sized else { return };
        let u = PostU {
            drive: [
                drive.speed,
                drive.beat,
                drive.time,
                if self.encoded { 1.0 } else { 0.0 },
            ],
            aim: [drive.aim[0], drive.aim[1], drive.exposure, 0.32],
            texel: [
                1.0 / s.size[0].max(1) as f32,
                1.0 / s.size[1].max(1) as f32,
                0.0,
                0.0,
            ],
        };
        gpu.queue
            .write_buffer(&s.compose_buf, 0, bytemuck::bytes_of(&u));
        let mut pass = |view: &wgpu::TextureView,
                        pipeline: &wgpu::RenderPipeline,
                        bind: &wgpu::BindGroup,
                        keep: bool| {
            let desc = wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if keep {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            };
            let mut pass = clock.render_pass(encoder, "post", &desc);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        };
        for step in &s.steps {
            if let Some(p) = self.pipelines.get(step.pipeline) {
                pass(&step.target, p, &step.bind, step.pipeline == 2);
            }
        }
        pass(target, &self.compose, &s.compose, false);
    }
}

