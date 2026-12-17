//! The scenes drawn by one fullscreen shader: the station clock that
//! opens and closes the show, the rails in the snow, the rubble at dawn.

use gpu::Gpu;

pub const CLOCK: u32 = 0;
pub const RAILS: u32 = 1;
pub const DAWN: u32 = 2;
pub const ZERO: u32 = 3;

const SHADER: &str = include_str!("shader.wgsl");


#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    res: [f32; 2],
    time: f32,
    scene: f32,
    local: f32,
    length: f32,
    beat: f32,
    pad: f32,
}

struct Gfx {
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

pub struct Shader {
    which: u32,
    gfx: Option<Gfx>,
}

pub fn scene(which: u32) -> Box<dyn crate::stage::Scene> {
    Box::new(Shader { which, gfx: None })
}

impl crate::stage::Scene for Shader {
    fn open(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, _size: [u32; 2]) -> Result<(), String> {
        let module = gpu::wgsl::module(&gpu.device, "interlude", &[SHADER]);
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("interlude"),
            entries: &[gpu::post::uniform(0)],
        });
        let pipeline = gpu::post::pipeline(&gpu.device, "interlude", &layout, &module, "fs", format.into());
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("interlude"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("interlude"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        self.gfx = Some(Gfx { pipeline, buffer, bind });
        Ok(())
    }

    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: [u32; 2], t: f32, length: f32) -> Result<(), String> {
        let Some(g) = &self.gfx else { return Ok(()) };
        let u = Uniform {
            res: size.map(|v| v as f32),
            time: t,
            scene: self.which as f32,
            local: t,
            length,
            beat: (t * crate::score::BPM / 60.0).fract(),
            pad: 0.0,
        };
        gpu.queue.write_buffer(&g.buffer, 0, bytemuck::bytes_of(&u));
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("interlude"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&g.pipeline);
            pass.set_bind_group(0, &g.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([encoder.finish()]);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shader_compiles() {
        if let Err(e) = gpu::wgsl::check(&gpu::wgsl::join(&[super::SHADER])) {
            panic!("{e}");
        }
    }
}
