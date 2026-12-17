//! The app's own full-screen pass behind everything.
use gpu::{Color, Gpu, wgpu};

pub struct Backdrop {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    srgb: bool,
}

/// What the background shows this frame.
pub struct Scene {
    pub size: [u32; 2],
    pub time: f32,
    pub pulse: f32,
    pub tint: Color,
    pub ground: Color,
    pub on: bool,
}

const SHADER: &str = include_str!("backdrop.wgsl");

impl Backdrop {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let srgb = format.is_srgb();
        let encode = if srgb {
            "fn out_color(c: vec3<f32>) -> vec3<f32> { return c; }"
        } else {
            "fn out_color(c: vec3<f32>) -> vec3<f32> { return srgb_encode(c); }"
        };
        let module = gpu::wgsl::module(
            device,
            "atlas backdrop",
            &[
                encode,
                &SHADER.replace(
                    "return vec4<f32>(color * vignette, 1.0);",
                    "return vec4<f32>(out_color(color * vignette), 1.0);",
                ),
            ],
        );
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("atlas backdrop"),
            entries: &[gpu::post::uniform(0)],
        });
        let pipeline = gpu::post::pipeline(
            device,
            "atlas backdrop",
            &layout,
            &module,
            "fs",
            wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            },
        );
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("atlas backdrop"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = gpu::post::bind(
            device,
            "atlas backdrop",
            &layout,
            &[uniform.as_entire_binding()],
        );
        Self {
            pipeline,
            uniform,
            group,
            srgb,
        }
    }
    pub fn draw(
        &self,
        gpu: &Gpu,
        enc: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        s: &Scene,
    ) {
        let [tr, tg, tb, _] = s.tint.encoded();
        let [gr, gg, gb, _] = s.ground.encoded();
        let values = [
            s.size[0] as f32,
            s.size[1] as f32,
            s.time,
            s.pulse,
            tr,
            tg,
            tb,
            f32::from(u8::from(s.on)),
            gr,
            gg,
            gb,
            f32::from(u8::from(self.srgb)),
        ];
        // The fixed 48 bytes, packed on the stack.
        let mut bytes = [0u8; 48];
        let (chunks, _) = bytes.as_chunks_mut::<4>();
        for (chunk, v) in chunks.iter_mut().zip(values) {
            *chunk = v.to_ne_bytes();
        }
        gpu.queue.write_buffer(&self.uniform, 0, &bytes);
        let mut pass = gpu::post::pass(enc, "atlas backdrop", view, None);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
