//! MASCHINE: German mechanical engineering as a demo. One raymarching
//! shader: core.wgsl (shapes, gears, materials), one file a scene
//! (scene_NN.wgsl: its machine and its camera), dispatch.wgsl, shade.wgsl
//! (the march and the studio light). Everything moves on the beat.
//!
//! Also provides the shared half-resolution raymarch runner (`Film`) used
//! by `luft`, `rechen`, `schwing`, `tauch`, `uhr`, `wehr` and `zug`.

use gpu::Gpu;

/// The scenes, by number and name.
pub const NAMES: [&str; 12] = [
    "titel", "zahnraeder", "uhrwerk", "viertakt", "differential", "lokomotive",
    "turbine", "planeten", "drehbank", "zeppelin", "wankel", "finale",
];
/// The beat everything turns to.
pub const BPM: f32 = 125.0;

pub const CORE: &str = include_str!("core.wgsl");
pub const SHADE: &str = include_str!("shade.wgsl");

/// Static descriptor for a pure-WGSL raymarched 12-scene film.
pub struct Film {
    pub name: &'static str,
    pub bpm: f32,
    pub parts: &'static [&'static str],
    /// Optional 4-voice shader uniform feed (used by `schwing`).
    pub voices: Option<fn(usize, f32, f32) -> [[f32; 4]; 4]>,
}

impl Film {
    #[cfg(test)]
    pub fn check(&self) -> Result<(), String> {
        gpu::wgsl::check(&gpu::wgsl::join(self.parts))
    }
}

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

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct VoiceUniform {
    res: [f32; 2],
    t: f32,
    len: f32,
    scene: f32,
    bpm: f32,
    pad: [f32; 2],
    v: [[f32; 4]; 4],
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
    film: &'static Film,
    which: u32,
    gfx: Option<Gfx>,
}

pub fn run(film: &'static Film, which: u32) -> Box<dyn crate::stage::Scene> {
    Box::new(Shader { film, which, gfx: None })
}

impl crate::stage::Scene for Shader {
    fn open(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, _size: [u32; 2]) -> Result<(), String> {
        let name = self.film.name;
        let blit_label = format!("{name} blit");
        let module = gpu::wgsl::module(&gpu.device, name, self.film.parts);
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(name),
            entries: &[gpu::post::uniform(0)],
        });
        let pipeline = gpu::post::pipeline(&gpu.device, name, &layout, &module, "fs", format.into());
        let uniform_size = if self.film.voices.is_some() {
            std::mem::size_of::<VoiceUniform>()
        } else {
            std::mem::size_of::<Uniform>()
        };
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(name),
            size: uniform_size as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        let bmod = gpu::wgsl::module(&gpu.device, &blit_label, &[BLIT]);
        let blit_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(&blit_label),
            entries: &[gpu::post::picture(0, true), gpu::post::sampler(1)],
        });
        let blit = gpu::post::pipeline(&gpu.device, &blit_label, &blit_layout, &bmod, "fs", format.into());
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
        let name = self.film.name;
        let want = size.map(|v| ((v as f32 * SCALE) as u32).max(1));
        if g.small.as_ref().is_none_or(|s| s.1 != want) {
            let small_label = format!("{name} small");
            let blit_label = format!("{name} blit");
            let view = gpu::texture(
                &gpu.device,
                &small_label,
                want,
                1,
                g.format,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            );
            let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&blit_label),
                layout: &g.blit_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&g.sampler) },
                ],
            });
            g.small = Some((view, want, bind));
        }
        let Some((small, _, blit_bind)) = &g.small else { return Ok(()) };
        if let Some(voices) = self.film.voices {
            let u = VoiceUniform {
                res: want.map(|v| v as f32),
                t,
                len: length,
                scene: self.which as f32,
                bpm: self.film.bpm,
                pad: [0.0; 2],
                v: voices(self.which as usize, t, length),
            };
            gpu.queue.write_buffer(&g.buffer, 0, bytemuck::bytes_of(&u));
        } else {
            let u = Uniform {
                res: want.map(|v| v as f32),
                t,
                len: length,
                scene: self.which as f32,
                bpm: self.film.bpm,
                pad: [0.0; 2],
            };
            gpu.queue.write_buffer(&g.buffer, 0, bytemuck::bytes_of(&u));
        }
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(name),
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
            let blit_label = format!("{name} blit");
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(&blit_label),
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

macro_rules! define_shader_film {
    ($name:literal, $bpm:expr, $core:expr, $shade:expr, $voices:expr, $names:expr) => {
        /// The scenes, by number and name.
        pub const NAMES: [&str; 12] = $names;
        /// The beat everything turns to.
        pub const BPM: f32 = $bpm;

        static FILM: crate::sets::maschine::Film = crate::sets::maschine::Film {
            name: $name,
            bpm: BPM,
            parts: &[
                $core,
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
                $shade,
                "",
            ],
            voices: $voices,
        };

        pub fn scene(which: u32) -> Box<dyn crate::stage::Scene> {
            crate::sets::maschine::run(&FILM, which)
        }

        #[cfg(test)]
        mod tests {
            #[test]
            fn the_shader_compiles() {
                if let Err(e) = super::FILM.check() {
                    panic!("{e}");
                }
            }
        }
    };
}
pub(crate) use define_shader_film;

static FILM: Film = Film {
    name: "maschine",
    bpm: BPM,
    parts: &[
        CORE,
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
        SHADE,
        "",
    ],
    voices: None,
};

pub fn scene(which: u32) -> Box<dyn crate::stage::Scene> {
    run(&FILM, which)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shader_compiles() {
        if let Err(e) = super::FILM.check() {
            panic!("{e}");
        }
    }
}
