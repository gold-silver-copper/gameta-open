//! MASCHINE: German mechanical engineering as a demo. One raymarching
//! shader: core.wgsl (shapes, gears, materials), one file a scene
//! (scene_NN.wgsl: its machine and its camera), shared dispatch, shade.wgsl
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
pub const VOICES: &str = "fn V0() -> vec4<f32> { return u.v[0]; }\nfn V1() -> vec4<f32> { return u.v[1]; }\nfn V2() -> vec4<f32> { return u.v[2]; }\nfn V3() -> vec4<f32> { return u.v[3]; }\n";

/// Scene dispatch (`map` + `look`) shared by every 12-scene raymarched film.
pub const DISPATCH_BASE: &str = r#"
fn map(p: vec3<f32>) -> vec2<f32> {
    switch i32(u.scene) {
        case 1: { return map_01(p); }
        case 2: { return map_02(p); }
        case 3: { return map_03(p); }
        case 4: { return map_04(p); }
        case 5: { return map_05(p); }
        case 6: { return map_06(p); }
        case 7: { return map_07(p); }
        case 8: { return map_08(p); }
        case 9: { return map_09(p); }
        case 10: { return map_10(p); }
        case 11: { return map_11(p); }
        default: { return map_00(p); }
    }
}

fn look() -> Look {
    switch i32(u.scene) {
        case 1: { return look_01(); }
        case 2: { return look_02(); }
        case 3: { return look_03(); }
        case 4: { return look_04(); }
        case 5: { return look_05(); }
        case 6: { return look_06(); }
        case 7: { return look_07(); }
        case 8: { return look_08(); }
        case 9: { return look_09(); }
        case 10: { return look_10(); }
        case 11: { return look_11(); }
        default: { return look_00(); }
    }
}
"#;

/// Volume stub for films without per-scene `vol_NN`.
pub const DISPATCH_NO_VOL: &str =
    "fn vol(_ro: vec3<f32>, _rd: vec3<f32>, _tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
";

/// Volume dispatch for films that define per-scene `vol_00`..`vol_11` (`schwing` + science sets).
pub const DISPATCH_VOL: &str = r#"
fn vol(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    switch i32(u.scene) {
        case 1: { return vol_01(ro, rd, tmax); }
        case 2: { return vol_02(ro, rd, tmax); }
        case 3: { return vol_03(ro, rd, tmax); }
        case 4: { return vol_04(ro, rd, tmax); }
        case 5: { return vol_05(ro, rd, tmax); }
        case 6: { return vol_06(ro, rd, tmax); }
        case 7: { return vol_07(ro, rd, tmax); }
        case 8: { return vol_08(ro, rd, tmax); }
        case 9: { return vol_09(ro, rd, tmax); }
        case 10: { return vol_10(ro, rd, tmax); }
        case 11: { return vol_11(ro, rd, tmax); }
        default: { return vol_00(ro, rd, tmax); }
    }
}
"#;

/// Static descriptor for a pure-WGSL raymarched 12-scene film.
pub type VoicesFn = fn(usize, f32, f32) -> [[f32; 4]; 4];

pub struct Film {
    pub name: &'static str,
    pub bpm: f32,
    pub parts: &'static [&'static str],
    /// Optional 4-voice shader uniform feed (used by `schwing`).
    pub voices: Option<VoicesFn>,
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
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(name),
            size: std::mem::size_of::<Uniform>() as u64,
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
        let v = self.film.voices.map_or([[0.0; 4]; 4], |f| f(self.which as usize, t, length));
        let u = Uniform {
            res: want.map(|x| x as f32),
            t,
            len: length,
            scene: self.which as f32,
            bpm: self.film.bpm,
            pad: [0.0; 2],
            v,
        };
        gpu.queue.write_buffer(&g.buffer, 0, bytemuck::bytes_of(&u));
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
    ($name:literal, $bpm:expr, $vol:expr, $voices:expr, $names:expr) => {
        /// The scenes, by number and name.
        pub const NAMES: [&str; 12] = $names;
        /// The beat everything turns to.
        pub const BPM: f32 = $bpm;

        static FILM: crate::sets::maschine::Film = crate::sets::maschine::Film {
            name: $name,
            bpm: BPM,
            parts: &[
                crate::sets::maschine::CORE,
                crate::sets::maschine::VOICES,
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
                crate::sets::maschine::DISPATCH_BASE,
                $vol,
                crate::sets::maschine::SHADE,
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
        DISPATCH_BASE,
        DISPATCH_NO_VOL,
        SHADE,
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
