//! After the scene: the small picture of light is pressed to the palette
//! and shown big (post.wgsl). LOOK.md: about 300 rows, each pixel a square
//! of whole screen pixels, every pixel one of 64 colours, with no pattern
//! anywhere: what is flat is one colour, and a colour gives way to the next at a line.

use super::pixel;
use bytemuck::{Pod, Zeroable};
use gpu::{Gpu, GpuError, texture, wgpu};

pub const SHADER: &str = include_str!("post.wgsl");
/// Rows the small picture aims for.
const ROWS: f32 = 300.0;
/// The eye opens and narrows in steps of this.
const EXPOSURE_STEP: f32 = 0.125;

/// The exposure the picture is shown at: `exposure` to the nearest step.
pub fn shown(exposure: f32) -> f32 {
    (exposure / EXPOSURE_STEP).round() * EXPOSURE_STEP
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostU {
    tone: [f32; 4],
}

struct Sized {
    size: [u32; 2],
    scene: wgpu::TextureView,
    bind: wgpu::BindGroup,
}

pub struct Post {
    hdr: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    buf: wgpu::Buffer,
    press: wgpu::TextureView,
    sized: Option<Sized>,
}

/// The small picture for a screen of `size`, and the side of the square
/// of screen pixels each of its pixels is shown as: a whole number, so
/// the picture is as sharp big as small. (The last row and column may
/// show less than a whole square.)
pub fn small(size: [u32; 2]) -> ([u32; 2], u32) {
    let k = ((size[1] as f32 / ROWS).round() as u32).max(1);
    (size.map(|v| v.div_ceil(k).max(1)), k)
}

impl Post {
    /// `hdr`: the scene's float format; `out`: the frame's.
    pub fn new(
        gpu: &Gpu,
        hdr: wgpu::TextureFormat,
        out: wgpu::TextureFormat,
    ) -> Result<Post, GpuError> {
        let device = &gpu.device;
        let shader = gpu::wgsl::module(device, "compose", &[SHADER]);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("compose"),
            entries: &[
                gpu::post::uniform(0),
                gpu::post::picture(1, false),
                gpu::post::picture(2, false),
            ],
        });
        let pipeline =
            gpu::post::pipeline(device, "compose", &layout, &shader, "compose", out.into());
        // The palette's own bytes come out of the table as they went in,
        // whether or not the frame's format encodes what is written to it.
        let format = if out.is_srgb() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        let press = gpu::texture_with(
            gpu,
            "press",
            [pixel::PRESS * pixel::PRESS, pixel::PRESS],
            format,
            &pixel::press(),
        )?;
        Ok(Post {
            hdr,
            layout,
            pipeline,
            buf: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("post"),
                size: size_of::<PostU>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            press,
            sized: None,
        })
    }

    /// The small picture the scene is to be drawn into, `size` pixels.
    pub fn image(&mut self, gpu: &Gpu, size: [u32; 2]) -> Option<&wgpu::TextureView> {
        if self.sized.as_ref().is_none_or(|s| s.size != size) {
            let usage =
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
            let scene = texture(&gpu.device, "scene", size, 1, self.hdr, usage);
            let entry = |binding, view| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            };
            self.sized = Some(Sized {
                size,
                bind: gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("post"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.buf.as_entire_binding(),
                        },
                        entry(1, &scene),
                        entry(2, &self.press),
                    ],
                }),
                scene,
            });
        }
        self.sized.as_ref().map(|s| &s.scene)
    }

    /// The small picture (already drawn into [`Post::image`]) made into
    /// the frame in `target`: the light multiplied by `exposure`, each
    /// pixel shown `scale` screen pixels a side.
    pub fn run(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        exposure: f32,
        scale: u32,
    ) {
        let Some(s) = &self.sized else { return };
        let u = PostU {
            tone: [shown(exposure), scale as f32, 0.0, 0.0],
        };
        gpu.queue.write_buffer(&self.buf, 0, bytemuck::bytes_of(&u));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("post"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &s.bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    /// LOOK.md's sizes: a whole number of screen pixels to each pixel of
    /// a picture about 300 rows high, covering the whole screen.
    #[test]
    fn the_small_picture_is_scaled_by_a_whole_number() {
        assert_eq!(super::small([1920, 1080]), ([480, 270], 4));
        assert_eq!(super::small([3024, 1964]), ([432, 281], 7));
        assert_eq!(super::small([1280, 720]), ([640, 360], 2));
        for size in [
            [640, 400],
            [1366, 768],
            [2560, 1440],
            [3840, 2160],
            [100, 50],
        ] {
            let (small, k) = super::small(size);
            assert!(k >= 1 && small[0] * k >= size[0] && small[1] * k >= size[1]);
            assert!((small[0] - 1) * k < size[0] && (small[1] - 1) * k < size[1]);
        }
    }
}
