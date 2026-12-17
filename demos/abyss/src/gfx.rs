//! The GPU side: the ocean data as textures, and the scene pass (one
//! raymarched full-screen scene that writes depth, then particles, the
//! logo and the HUD into it), every pipeline drawn from the engine's view
//! at group 0 with ABYSS's own parameters and data at group 1; the engine
//! adds the text, bloom and the composite.

use crate::ocean::{self, Ocean};
use bytemuck::{Pod, Zeroable};
use engine::gfx::{Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, Views, additive, entries, f16, halves, sampler_entry, storage_entry, texture_entry, uniform_entry};
use engine::shader::Shaders;

// Kept in step with base.wgsl.
pub const N_SWARM: u32 = 32768;
pub const N_SNOW: u32 = 24000;

/// A shot's parameters beside the engine's view (`Params` in base.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct Params {
    /// Depth below the surface (m), unused, kick, snare.
    pub hits: [f32; 4],
    /// Crash, lead, seconds since the sonar ping, pluck.
    pub pulse: [f32; 4],
    /// Seconds into the scene, progress 0..1, act, swarm mode.
    pub scene: [f32; 4],
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub d: [f32; 4],
    /// Site layer, km per pixel, origin pixel x, y.
    pub site: [f32; 4],
    /// Vertical exaggeration, scene units per metre, unused x2.
    pub site2: [f32; 4],
    /// Overlays: snow, swarm, argo floats, logo.
    pub layers: [f32; 4],
    /// HUD amount, depth gauge (m), unused x2.
    pub hud: [f32; 4],
    /// A guest in the scene (the whale, the bathyscaphe): position, amount.
    pub e: [f32; 4],
    /// Its heading xyz, and a phase (tail beat) or lamp strength.
    pub f: [f32; 4],
    /// Seafloor charts: how bright the chart is between pings, distance fog,
    /// made-up fine detail near the floor.
    pub g: [f32; 4],
    /// The melody: (seconds since the note, MIDI) pairs, newest first.
    pub notes: [[f32; 4]; 4],
}

/// The swarm's step (`Sim` in sim.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct SimU {
    /// dt (set by the scene), mode (0 school, 1 swarm, 2 off, 3 shrimp),
    /// kick, reset (set by the scene: 1 to scatter afresh).
    pub a: [f32; 4],
    /// Swarm centre xyz (scene units), radius.
    pub centre: [f32; 4],
    /// Shape morph, pluck, crash, unused.
    pub b: [f32; 4],
    /// A predator the school flees: xyz, radius of fear (0: none).
    pub threat: [f32; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// The sea surface from above and below, the sunlit shallows.
    Surface,
    /// The ocean from orbit: sea-surface temperature and Argo floats.
    Globe,
    /// Open water in the twilight and midnight zones.
    Deep,
    /// A raymarched flight over a site's real seafloor.
    Bathy,
    /// The black smokers.
    Vents,
}

pub struct FrameDesc {
    pub kind: Kind,
    pub stage: Stage,
    pub params: Params,
    pub sim: SimU,
    pub glyphs: Vec<Glyph>,
    pub post: PostU,
}

impl Frame for FrameDesc {
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
    fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
    fn stage(&self) -> &Stage {
        &self.stage
    }
}

const BASE: &str = include_str!("shaders/base.wgsl");
const SURFACE: &str = include_str!("shaders/surface.wgsl");
const GLOBE: &str = include_str!("shaders/globe.wgsl");
const DEEP: &str = include_str!("shaders/deep.wgsl");
const BATHY: &str = include_str!("shaders/bathy.wgsl");
const VENTS: &str = include_str!("shaders/vents.wgsl");
const DOTS: &str = include_str!("shaders/dots.wgsl");
const LOGO: &str = include_str!("shaders/logo.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");
const HUD: &str = include_str!("shaders/hud.wgsl");
const SIM: &str = include_str!("shaders/sim.wgsl");

/// ABYSS's shader modules beside the engine's.
pub fn shaders() -> Shaders {
    Shaders::new()
        .with_logo("ABYSS")
        .with("base", BASE)
        .with("surface", SURFACE)
        .with("globe", GLOBE)
        .with("deep", DEEP)
        .with("bathy", BATHY)
        .with("vents", VENTS)
        .with("dots", DOTS)
        .with("logo", LOGO)
        .with("logo_z", LOGO_Z)
        .with("hud", HUD)
        .with("sim", SIM)
}

pub struct Gfx {
    group: wgpu::BindGroup,
    sim_group: wgpu::BindGroup,
    scenes: [(Kind, wgpu::RenderPipeline); 5],
    snow_pipe: wgpu::RenderPipeline,
    swarm_pipe: wgpu::RenderPipeline,
    fish_pipe: wgpu::RenderPipeline,
    argo_pipe: wgpu::RenderPipeline,
    logo_pipe: wgpu::RenderPipeline,
    hud_pipe: wgpu::RenderPipeline,
    sim_pipe: wgpu::ComputePipeline,
    params_buf: wgpu::Buffer,
    sim_buf: wgpu::Buffer,
    float_count: u32,
    /// The demo jumped: the swarm scatters afresh on its next step.
    scatter: bool,
}

fn sampler(gpu: &Gpu, label: &str, wrap_u: bool) -> wgpu::Sampler {
    gpu.device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label),
        address_mode_u: if wrap_u { wgpu::AddressMode::Repeat } else { wgpu::AddressMode::ClampToEdge },
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

impl Gfx {
    pub fn new(gpu: &Gpu, ocean: &Ocean) -> Gfx {
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let params_size = std::mem::size_of::<Params>() as u64;
        let sim_size = std::mem::size_of::<SimU>() as u64;
        let half = wgpu::TextureFormat::R16Float;
        let size = |w: usize, h: usize| [w as u32, h as u32];

        // ---- the ocean
        let sites: Vec<f32> = ocean.sites.iter().flat_map(|s| s.km.iter().copied()).collect();
        let site_tex = gpu.upload_layers("sites", size(ocean::SITE_W, ocean::SITE_H), ocean.sites.len() as u32, half, &halves(&sites));
        let site_view = site_tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let world_view = gpu
            .upload("world", size(ocean::WORLD_N, ocean::WORLD_N), half, &halves(&ocean.world))
            .create_view(&Default::default());
        // Land is marked -10 (no temperature), so filtering never meets a NaN.
        let sst: Vec<f32> = ocean.sst.iter().map(|v| if v.is_finite() { *v } else { -10.0 }).collect();
        let sst_view = gpu.upload("sst", size(ocean::SST_W, ocean::SST_H), half, &halves(&sst)).create_view(&Default::default());
        let float_count = ocean.floats.len() as u32;
        let storage = wgpu::BufferUsages::STORAGE;
        let float_buf = gpu.buffer("argo floats", storage, bytemuck::cast_slice(&ocean.floats), 16);
        let swarm_buf = gpu.empty("swarm", storage, u64::from(N_SWARM) * 32);
        let params_buf = gpu.empty("params", wgpu::BufferUsages::UNIFORM, params_size);
        let sim_buf = gpu.empty("sim", wgpu::BufferUsages::UNIFORM, sim_size);
        let clamp = sampler(gpu, "linear clamp", false);
        let wrap = sampler(gpu, "linear wrap", true);

        // ---- the scene: group 1 of every scene pipeline
        let d2 = wgpu::TextureViewDimension::D2;
        let filtering = wgpu::SamplerBindingType::Filtering;
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("abyss"),
            entries: &[
                uniform_entry(0, vf, false, params_size),
                texture_entry(1, vf, wgpu::TextureViewDimension::D2Array),
                texture_entry(2, vf, d2),
                texture_entry(3, vf, d2),
                sampler_entry(4, vf, filtering),
                sampler_entry(5, vf, filtering),
                storage_entry(6, wgpu::ShaderStages::VERTEX, true),
                storage_entry(7, wgpu::ShaderStages::VERTEX, true),
            ],
        });
        let tv = wgpu::BindingResource::TextureView;
        let sm = wgpu::BindingResource::Sampler;
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("abyss"),
            layout: &layout,
            entries: &entries(&[
                params_buf.as_entire_binding(),
                tv(&site_view),
                tv(&world_view),
                tv(&sst_view),
                sm(&clamp),
                sm(&wrap),
                swarm_buf.as_entire_binding(),
                float_buf.as_entire_binding(),
            ]),
        });
        let pl = gpu.layout("abyss", &[&layout]);
        let shaders = shaders();
        let module = |main: &str| shaders.module(gpu, main);
        let [surface, globe, deep, bathy, vents, dots, logo, hud] = ["surface", "globe", "deep", "bathy", "vents", "dots", "logo", "hud"].map(module);
        let solid = (true, wgpu::CompareFunction::Always);
        let glow = (false, wgpu::CompareFunction::LessEqual);
        let over = (false, wgpu::CompareFunction::Always);
        let premul = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let mk = |label: &str, module: &wgpu::ShaderModule, vs: &str, fs: &str, blend: Option<wgpu::BlendState>, depth: (bool, wgpu::CompareFunction)| {
            gpu.pipeline(PipeDesc {
                blend,
                depth: Some(depth),
                ..PipeDesc::scene(gpu, label, &pl, module, vs, fs)
            })
        };
        let scenes = [
            (Kind::Surface, mk("surface", &surface, "vs_full", "fs_surface", None, solid)),
            (Kind::Globe, mk("globe", &globe, "vs_full", "fs_globe", None, solid)),
            (Kind::Deep, mk("deep", &deep, "vs_full", "fs_deep", None, solid)),
            (Kind::Bathy, mk("bathy", &bathy, "vs_full", "fs_bathy", None, solid)),
            (Kind::Vents, mk("vents", &vents, "vs_full", "fs_vents", None, solid)),
        ];
        let snow_pipe = mk("snow", &dots, "vs_snow", "fs_dot", additive(), glow);
        let swarm_pipe = mk("swarm", &dots, "vs_swarm", "fs_dot", additive(), glow);
        let fish_pipe = mk("fish", &dots, "vs_swarm", "fs_fish", premul, glow);
        let argo_pipe = mk("argo", &dots, "vs_argo", "fs_dot", additive(), glow);
        let logo_pipe = mk("logo", &logo, "vs_full", "fs_logo", premul, over);
        let hud_pipe = mk("hud", &hud, "vs_full", "fs_hud", premul, over);

        // ---- the swarm
        let sim_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sim"),
            entries: &[
                storage_entry(0, wgpu::ShaderStages::COMPUTE, false),
                uniform_entry(1, wgpu::ShaderStages::COMPUTE, false, sim_size),
            ],
        });
        let sim_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sim"),
            layout: &sim_layout,
            entries: &entries(&[swarm_buf.as_entire_binding(), sim_buf.as_entire_binding()]),
        });
        let sim_module = shaders.module(gpu, "sim");
        let sim_pipe = gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("sim"),
            layout: Some(&gpu.layout("sim", &[&sim_layout])),
            module: &sim_module,
            entry_point: Some("cs_sim"),
            compilation_options: Default::default(),
            cache: None,
        });

        Gfx {
            group,
            sim_group,
            scenes,
            snow_pipe,
            swarm_pipe,
            fish_pipe,
            argo_pipe,
            logo_pipe,
            hud_pipe,
            sim_pipe,
            params_buf,
            sim_buf,
            float_count,
            scatter: true,
        }
    }
}

impl Scene for Gfx {
    type Frame = FrameDesc;

    /// The school needs a couple of seconds to find its mill.
    fn warmup(&self) -> f64 {
        2.0
    }

    fn seek(&mut self, _t: f64) {
        self.scatter = true;
    }

    /// The swarm steps with the demo clock, when one is shown.
    fn advance(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, views: &Views, frame: &FrameDesc, dt: f32) {
        if frame.params.layers[1] <= 0.0 {
            return;
        }
        let mut sim = frame.sim;
        sim.a[0] = dt.min(0.05);
        sim.a[3] = if std::mem::take(&mut self.scatter) { 1.0 } else { 0.0 };
        gpu.queue.write_buffer(&self.sim_buf, 0, bytemuck::bytes_of(&sim));
        let mut cp = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("swarm"),
            timestamp_writes: None,
        });
        cp.set_pipeline(&self.sim_pipe);
        views.bind_compute(&mut cp, Some(0));
        cp.set_bind_group(1, &self.sim_group, &[]);
        cp.dispatch_workgroups(N_SWARM.div_ceil(64), 1, 1);
    }

    fn prepare(&mut self, gpu: &Gpu, _enc: &mut wgpu::CommandEncoder, _views: &Views, frame: &FrameDesc, _size: [u32; 2]) {
        gpu.queue.write_buffer(&self.params_buf, 0, bytemuck::bytes_of(&frame.params));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, frame: &FrameDesc, _size: [u32; 2]) {
        let p = &frame.params;
        let l = p.layers;
        views.bind(pass, 0, [0.0, 1.0]);
        pass.set_bind_group(1, &self.group, &[]);
        if let Some((_, pipe)) = self.scenes.iter().find(|(k, _)| *k == frame.kind) {
            pass.set_pipeline(pipe);
            pass.draw(0..3, 0..1);
        }
        if l[2] > 0.0 && self.float_count > 0 {
            pass.set_pipeline(&self.argo_pipe);
            pass.draw(0..6, 0..self.float_count);
        }
        if l[0] > 0.0 {
            pass.set_pipeline(&self.snow_pipe);
            pass.draw(0..6, 0..((N_SNOW as f32 * l[0].min(1.0)) as u32));
        }
        if l[1] > 0.0 {
            // A school (mode 0) in silhouette; glowing animals added on.
            // Shrimp (mode 3) are solid too.
            let solid = p.scene[3] < 0.5 || p.scene[3] > 2.5;
            pass.set_pipeline(if solid { &self.fish_pipe } else { &self.swarm_pipe });
            pass.draw(0..6, 0..((N_SWARM as f32 * l[1].min(1.0)) as u32));
        }
        if l[3] > 0.0 {
            pass.set_pipeline(&self.logo_pipe);
            pass.draw(0..3, 0..1);
        }
        if p.hud[0] > 0.0 {
            pass.set_pipeline(&self.hud_pipe);
            pass.draw(0..3, 0..1);
        }
    }
}

/// `x` as the GPU sees it after it went through [`f16`] (so the CPU can
/// place things on the same seafloor the shaders draw).
pub fn half_round(x: f32) -> f32 {
    let h = f16(x);
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = i32::from((h >> 10) & 0x1f);
    let mant = f32::from(h & 0x3ff) / 1024.0;
    if exp == 0 {
        return 0.0;
    }
    sign * (1.0 + mant) * 2f32.powi(exp - 15)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pipeline's module links with what it imports and is valid WGSL.
    #[test]
    fn shaders_are_valid() {
        let mains = ["surface", "globe", "deep", "bathy", "vents", "dots", "logo", "hud", "sim"];
        assert_eq!(engine::shader::validate(&shaders(), &mains), Ok(()));
    }

    /// The CPU's view of the seafloor matches the GPU's half floats, so
    /// things placed on it sit on what is drawn.
    #[test]
    fn half_round_matches_the_gpu_values() {
        for v in [-10.83, -3.6, -0.5, 0.0, 2.0] {
            let h = half_round(v);
            assert!((h - v).abs() <= v.abs() * 0.001 + 1e-6, "{v} -> {h}");
            assert_eq!(half_round(h), h, "rounding is idempotent at {v}");
        }
    }

    #[test]
    fn half_floats_round_trip_depths() {
        // -10.9 km in half precision keeps metres-scale detail.
        let h = f16(-10.9);
        let sign = h >> 15;
        let exp = i32::from((h >> 10) & 0x1f) - 15;
        let mant = f32::from(h & 0x3ff) / 1024.0;
        let v = (1.0 + mant) * 2f32.powi(exp) * if sign == 1 { -1.0 } else { 1.0 };
        assert!((v + 10.9).abs() < 0.005, "{v}");
    }
}
