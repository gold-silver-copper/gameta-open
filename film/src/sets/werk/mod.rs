//! DAS WERK's morph: a raymarched shot that can grow out of the shot
//! before it. While a morph runs, both shots' machines are marched and
//! their distances mixed, so the one machine melts into the other, and the
//! camera glides from one framing to the other. Every machine set's scenes
//! are here by name (`zug.finale`); a shader is put together from just the
//! two scenes a shot needs, their map_NN/look_NN renamed to A and B.

use gpu::Gpu;

/// Every raymarched set: its name, its scenes' names and their sources.
const SETS: [(&str, [&str; 12], [&str; 12]); 7] = [
    ("maschine", super::maschine::NAMES, [
        include_str!("../maschine/scene_00.wgsl"),
        include_str!("../maschine/scene_01.wgsl"),
        include_str!("../maschine/scene_02.wgsl"),
        include_str!("../maschine/scene_03.wgsl"),
        include_str!("../maschine/scene_04.wgsl"),
        include_str!("../maschine/scene_05.wgsl"),
        include_str!("../maschine/scene_06.wgsl"),
        include_str!("../maschine/scene_07.wgsl"),
        include_str!("../maschine/scene_08.wgsl"),
        include_str!("../maschine/scene_09.wgsl"),
        include_str!("../maschine/scene_10.wgsl"),
        include_str!("../maschine/scene_11.wgsl"),
    ]),
    ("wehr", super::wehr::NAMES, [
        include_str!("../wehr/scene_00.wgsl"),
        include_str!("../wehr/scene_01.wgsl"),
        include_str!("../wehr/scene_02.wgsl"),
        include_str!("../wehr/scene_03.wgsl"),
        include_str!("../wehr/scene_04.wgsl"),
        include_str!("../wehr/scene_05.wgsl"),
        include_str!("../wehr/scene_06.wgsl"),
        include_str!("../wehr/scene_07.wgsl"),
        include_str!("../wehr/scene_08.wgsl"),
        include_str!("../wehr/scene_09.wgsl"),
        include_str!("../wehr/scene_10.wgsl"),
        include_str!("../wehr/scene_11.wgsl"),
    ]),
    ("uhr", super::uhr::NAMES, [
        include_str!("../uhr/scene_00.wgsl"),
        include_str!("../uhr/scene_01.wgsl"),
        include_str!("../uhr/scene_02.wgsl"),
        include_str!("../uhr/scene_03.wgsl"),
        include_str!("../uhr/scene_04.wgsl"),
        include_str!("../uhr/scene_05.wgsl"),
        include_str!("../uhr/scene_06.wgsl"),
        include_str!("../uhr/scene_07.wgsl"),
        include_str!("../uhr/scene_08.wgsl"),
        include_str!("../uhr/scene_09.wgsl"),
        include_str!("../uhr/scene_10.wgsl"),
        include_str!("../uhr/scene_11.wgsl"),
    ]),
    ("luft", super::luft::NAMES, [
        include_str!("../luft/scene_00.wgsl"),
        include_str!("../luft/scene_01.wgsl"),
        include_str!("../luft/scene_02.wgsl"),
        include_str!("../luft/scene_03.wgsl"),
        include_str!("../luft/scene_04.wgsl"),
        include_str!("../luft/scene_05.wgsl"),
        include_str!("../luft/scene_06.wgsl"),
        include_str!("../luft/scene_07.wgsl"),
        include_str!("../luft/scene_08.wgsl"),
        include_str!("../luft/scene_09.wgsl"),
        include_str!("../luft/scene_10.wgsl"),
        include_str!("../luft/scene_11.wgsl"),
    ]),
    ("zug", super::zug::NAMES, [
        include_str!("../zug/scene_00.wgsl"),
        include_str!("../zug/scene_01.wgsl"),
        include_str!("../zug/scene_02.wgsl"),
        include_str!("../zug/scene_03.wgsl"),
        include_str!("../zug/scene_04.wgsl"),
        include_str!("../zug/scene_05.wgsl"),
        include_str!("../zug/scene_06.wgsl"),
        include_str!("../zug/scene_07.wgsl"),
        include_str!("../zug/scene_08.wgsl"),
        include_str!("../zug/scene_09.wgsl"),
        include_str!("../zug/scene_10.wgsl"),
        include_str!("../zug/scene_11.wgsl"),
    ]),
    ("tauch", super::tauch::NAMES, [
        include_str!("../tauch/scene_00.wgsl"),
        include_str!("../tauch/scene_01.wgsl"),
        include_str!("../tauch/scene_02.wgsl"),
        include_str!("../tauch/scene_03.wgsl"),
        include_str!("../tauch/scene_04.wgsl"),
        include_str!("../tauch/scene_05.wgsl"),
        include_str!("../tauch/scene_06.wgsl"),
        include_str!("../tauch/scene_07.wgsl"),
        include_str!("../tauch/scene_08.wgsl"),
        include_str!("../tauch/scene_09.wgsl"),
        include_str!("../tauch/scene_10.wgsl"),
        include_str!("../tauch/scene_11.wgsl"),
    ]),
    ("rechen", super::rechen::NAMES, [
        include_str!("../rechen/scene_00.wgsl"),
        include_str!("../rechen/scene_01.wgsl"),
        include_str!("../rechen/scene_02.wgsl"),
        include_str!("../rechen/scene_03.wgsl"),
        include_str!("../rechen/scene_04.wgsl"),
        include_str!("../rechen/scene_05.wgsl"),
        include_str!("../rechen/scene_06.wgsl"),
        include_str!("../rechen/scene_07.wgsl"),
        include_str!("../rechen/scene_08.wgsl"),
        include_str!("../rechen/scene_09.wgsl"),
        include_str!("../rechen/scene_10.wgsl"),
        include_str!("../rechen/scene_11.wgsl"),
    ]),
];

const CORE: &str = include_str!("../maschine/core.wgsl");
const SHADE: &str = include_str!("../maschine/shade.wgsl");
const GLUE: &str = include_str!("glue.wgsl");
/// The beat every machine turns to.
const BPM: f32 = 125.0;
/// The machines are marched at this fraction of the picture's size.
const SCALE: f32 = 0.5;

/// Where the shot called `name` ("zug.finale") is: its set's place in
/// SETS and its scene number, if it is a raymarched shot.
pub fn source(name: &str) -> Option<(usize, usize)> {
    let (set, scene) = name.split_once('.')?;
    let si = SETS.iter().position(|(s, _, _)| *s == set)?;
    let (_, names, _) = SETS.get(si)?;
    Some((si, names.iter().position(|n| *n == scene)?))
}

/// `src` with every map_NN/look_NN renamed to map_X_NN/look_X_NN (a set's
/// scenes may call each other's helpers, so a set comes whole).
fn rename(src: &str, x: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(at) = rest.find(|c| c == 'm' || c == 'l') {
        let (head, tail) = rest.split_at(at);
        out.push_str(head);
        let hit = ["map_", "look_"].iter().find_map(|w| {
            let after = tail.strip_prefix(w)?;
            let digits = after.get(..2)?;
            let boundary = out.chars().next_back().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
            (digits.chars().all(|c| c.is_ascii_digit()) && boundary
                && after.get(2..3).is_none_or(|c| !c.chars().all(|c| c.is_alphanumeric() || c == '_')))
            .then_some(w)
        });
        match hit {
            Some(w) => {
                out.push_str(w);
                out.push_str(x);
                out.push('_');
                rest = tail.get(w.len()..).unwrap_or("");
            }
            None => {
                out.push_str(tail.get(..1).unwrap_or(""));
                rest = tail.get(1..).unwrap_or("");
            }
        }
    }
    out.push_str(rest);
    out
}

/// core.wgsl without its uniform and vertex entry, shade.wgsl without its
/// fragment entry: the glue brings its own.
fn base() -> (String, String) {
    let core = match (CORE.find("struct U {"), CORE.find("var<private> T")) {
        (Some(a), Some(b)) => format!("{}{}", CORE.get(..a).unwrap_or(""), CORE.get(b..).unwrap_or("")),
        _ => CORE.to_string(),
    };
    let shade = match SHADE.find("@fragment") {
        Some(a) => SHADE.get(..a).unwrap_or(SHADE).to_string(),
        None => SHADE.to_string(),
    };
    (core, shade)
}

/// The whole shader for B alone, or A morphing into B: each set they
/// come from, whole and renamed, and map_A/look_A, map_B/look_B pointing
/// at the two scenes.
pub fn shader(a: Option<(usize, usize)>, b: (usize, usize)) -> String {
    let (core, shade) = base();
    let mut out = format!("{core}\n");
    let mut sets = vec![b.0];
    if let Some(a) = a
        && a.0 != b.0
    {
        sets.push(a.0);
    }
    for si in sets {
        if let Some((name, _, srcs)) = SETS.get(si) {
            for src in srcs {
                out.push_str(&rename(src, name));
                out.push('\n');
            }
        }
    }
    let call = |(si, i): (usize, usize)| SETS.get(si).map_or("maschine", |s| s.0).to_string() + &format!("_{i:02}");
    let bn = call(b);
    let an = a.map_or_else(|| bn.clone(), call);
    out.push_str(&format!(
        "fn map_A(p: vec3<f32>) -> vec2<f32> {{ return map_{an}(p); }}\nfn look_A() -> Look {{ return look_{an}(); }}\nfn map_B(p: vec3<f32>) -> vec2<f32> {{ return map_{bn}(p); }}\nfn look_B() -> Look {{ return look_{bn}(); }}\n"
    ));
    out.push_str(crate::sets::maschine::DISPATCH_NO_VOL);
    out.push_str(GLUE);
    out.push('\n');
    out.push_str(&shade);
    out
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    res: [f32; 2],
    t: f32,
    len: f32,
    scene: f32,
    bpm: f32,
    k: f32,
    t_prev: f32,
    len_prev: f32,
    morph: f32,
    pad: [f32; 2],
}

const BLIT: &str = r#"
@group(0) @binding(0) var pic: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return fullscreen(i); }
@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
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
    small: Option<(wgpu::TextureView, [u32; 2], wgpu::BindGroup)>,
}

/// A raymarched shot of DAS WERK.
pub struct Shot {
    name: String,
    prev: Option<String>,
    /// Seconds of morph at the start (0: none).
    morph: f32,
    /// The shot before's length: its clock runs on past it during the morph.
    prev_len: f32,
    gfx: Option<Gfx>,
}

/// The shot `name`, morphing out of `prev` over its first `morph` seconds.
pub fn shot(name: &str, prev: Option<&str>, morph: f32, prev_len: f32) -> Option<Box<dyn crate::stage::Scene>> {
    source(name)?;
    let prev = prev.filter(|p| source(p).is_some() && morph > 0.0).map(String::from);
    Some(Box::new(Shot { name: name.into(), morph: if prev.is_some() { morph } else { 0.0 }, prev, prev_len, gfx: None }))
}

impl crate::stage::Scene for Shot {
    fn open(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, _size: [u32; 2]) -> Result<(), String> {
        let b = source(&self.name).ok_or("no such shot")?;
        let a = self.prev.as_deref().and_then(source);
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("werk"),
            entries: &[gpu::post::uniform(0)],
        });
        let make = |a| {
            let module = gpu::wgsl::module(&gpu.device, "werk", &[&shader(a, b)]);
            let pipeline = gpu::post::pipeline(&gpu.device, "werk", &layout, &module, "fs", format.into());
            gpu.check().map(|()| pipeline)
        };
        // A morph the GPU refuses plays as the machine alone, not as an
        // error that stops the film.
        let pipeline = match make(a) {
            Ok(p) => p,
            Err(e) if a.is_some() => {
                eprintln!("werk {}: no morph ({}); the machine alone", self.name, e.0);
                self.morph = 0.0;
                make(None).map_err(|e| format!("werk {}: {}", self.name, e.0))?
            }
            Err(e) => return Err(format!("werk {}: {}", self.name, e.0)),
        };
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("werk"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("werk"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        let bmod = gpu::wgsl::module(&gpu.device, "werk blit", &[BLIT]);
        let blit_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("werk blit"),
            entries: &[gpu::post::picture(0, true), gpu::post::sampler(1)],
        });
        let blit = gpu::post::pipeline(&gpu.device, "werk blit", &blit_layout, &bmod, "fs", format.into());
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
                "werk small",
                want,
                1,
                g.format,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            );
            let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("werk blit"),
                layout: &g.blit_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&g.sampler) },
                ],
            });
            g.small = Some((view, want, bind));
        }
        let Some((small, _, blit_bind)) = &g.small else { return Ok(()) };
        let morphing = self.morph > 0.0 && t < self.morph;
        let u = Uniform {
            res: want.map(|v| v as f32),
            t,
            len: length,
            scene: 0.0,
            bpm: BPM,
            k: if self.morph > 0.0 { (t / self.morph).clamp(0.0, 1.0) } else { 1.0 },
            t_prev: self.prev_len + t,
            len_prev: self.prev_len,
            morph: if morphing { 1.0 } else { 0.0 },
            pad: [0.0; 2],
        };
        gpu.queue.write_buffer(&g.buffer, 0, bytemuck::bytes_of(&u));
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        for (view, pipeline, bind) in [(small, &g.pipeline, &g.bind), (target, &g.blit, blit_bind)] {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("werk"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([encoder.finish()]);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every scene stands alone (no helper from a sibling file), and every
    /// pair in the film compiles as a morph.
    #[test]
    fn every_scene_alone_and_every_morph_in_das_werk_compiles() {
        let mut bad = vec![];
        for si in 0..SETS.len() {
            let src = shader(None, (si, 0));
            if let Err(e) = gpu::wgsl::check(&gpu::wgsl::join(&[&src])) {
                bad.push(format!("{}: {}", SETS.get(si).map_or("", |s| s.0), e.lines().next().unwrap_or("")));
            }
        }
        let film = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("movies/das-werk.film");
        if let Ok(text) = std::fs::read_to_string(&film) {
            let movie = crate::movie::parse(&text).unwrap_or_else(|e| panic!("{e}"));
            for w in movie.shots.windows(2) {
                if let [a, b] = w
                    && b.morph > 0
                    && let (Some(sa), Some(sb)) = (source(&a.set), source(&b.set))
                    && let Err(e) = gpu::wgsl::check(&gpu::wgsl::join(&[&shader(Some(sa), sb)]))
                {
                    bad.push(format!("{} -> {}: {}", a.set, b.set, e.lines().next().unwrap_or("")));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
