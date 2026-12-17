//! MASCHINE: German mechanical engineering as a demo. One raymarching
//! shader: core.wgsl (shapes, gears, materials), one file a scene
//! (scene_NN.wgsl: its machine and its camera), dispatch.wgsl, shade.wgsl
//! (the march and the studio light). Everything moves on the beat.

use gpu::Gpu;

/// The scenes, by number and name.
pub const NAMES: [&str; 12] = [
    "titel", "zahnraeder", "uhrwerk", "viertakt", "differential", "lokomotive",
    "turbine", "planeten", "drehbank", "zeppelin", "wankel", "finale",
];
/// The beat everything turns to.
pub const BPM: f32 = 125.0;

const PARTS: [&str; 16] = [
    include_str!("core.wgsl"),
    include_str!("scene_00.wgsl"),
    include_str!("scene_01.wgsl"),
    include_str!("scene_02.wgsl"),
    include_str!("scene_03.wgsl"),
    include_str!("scene_04.wgsl"),
    include_str!("scene_05.wgsl"),
    include_str!("scene_06.wgsl"),
    include_str!("scene_07.wgsl"),
    include_str!("scene_08.wgsl"),
    include_str!("scene_09.wgsl"),
    include_str!("scene_10.wgsl"),
    include_str!("scene_11.wgsl"),
    include_str!("dispatch.wgsl"),
    include_str!("shade.wgsl"),
    "",
];


#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    res: [f32; 2],
    t: f32,
    len: f32,
    scene: f32,
    bpm: f32,
    pad: [f32; 2],
}

/// The machines are marched at this fraction of the picture's size and
/// scaled up: a raymarch costs by the pixel.
const SCALE: f32 = 0.5;

const BLIT: &str = r#"
@group(0) @binding(0) var pic: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return fullscreen(i); }
@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    // The picture is SCALE (0.5) of the target's size.
    let uv = frag.xy * 0.5 / vec2<f32>(textureDimensions(pic));
    return textureSampleLevel(pic, smp, uv, 0.0);
}
"#;

struct Gfx {
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
    format: wgpu::TextureFormat,
    blit: wgpu::RenderPipeline,
    blit_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// The small picture, its size and the blit's bind group reading it.
    small: Option<(wgpu::TextureView, [u32; 2], wgpu::BindGroup)>,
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
        let module = gpu::wgsl::module(&gpu.device, "maschine", &PARTS);
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("maschine"),
            entries: &[gpu::post::uniform(0)],
        });
        let pipeline = gpu::post::pipeline(&gpu.device, "maschine", &layout, &module, "fs", format.into());
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("maschine"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("maschine"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        let bmod = gpu::wgsl::module(&gpu.device, "maschine blit", &[BLIT]);
        let blit_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("maschine blit"),
            entries: &[gpu::post::picture(0, true), gpu::post::sampler(1)],
        });
        let blit = gpu::post::pipeline(&gpu.device, "maschine blit", &blit_layout, &bmod, "fs", format.into());
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        self.gfx = Some(Gfx { pipeline, buffer, bind, format, blit, blit_layout, sampler, small: None });
        Ok(())
    }

    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: [u32; 2], t: f32, length: f32) -> Result<(), String> {
        let Some(g) = &mut self.gfx else { return Ok(()) };
        let want = size.map(|v| ((v as f32 * SCALE) as u32).max(1));
        if g.small.as_ref().is_none_or(|s| s.1 != want) {
            let view = gpu::texture(
                &gpu.device,
                "maschine small",
                want,
                1,
                g.format,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            );
            let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("maschine blit"),
                layout: &g.blit_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&g.sampler) },
                ],
            });
            g.small = Some((view, want, bind));
        }
        let Some((small, _, blit_bind)) = &g.small else { return Ok(()) };
        let u = Uniform {
            res: want.map(|v| v as f32),
            t,
            len: length,
            scene: self.which as f32,
            bpm: BPM,
            pad: [0.0; 2],
        };
        gpu.queue.write_buffer(&g.buffer, 0, bytemuck::bytes_of(&u));
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("maschine"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: small,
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
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("maschine blit"),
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
            pass.set_pipeline(&g.blit);
            pass.set_bind_group(0, blit_bind, &[]);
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
        if let Err(e) = gpu::wgsl::check(&gpu::wgsl::join(&super::PARTS)) {
            panic!("{e}");
        }
    }
}
