//! The GPU side: the sky backdrop, stars and trails, lines, ray-traced
//! worlds, the engine's globe for the Earth, the black hole and the logo
//! into the engine's HDR scene (which adds the text, bloom, lens flare,
//! the hexagon wipe and the composite). Every pipeline has the engine's
//! view at group 0 (the camera, clock and lens) and the demo's own
//! bindings at group 1, its per-view settings at a dynamic offset.

use crate::data::Data;
use crate::sky;
use bytemuck::{Pod, Zeroable};
use engine::gfx::{
    Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, Views, additive, dynamic_binding, entries, sampler_entry,
    storage_entry, texture_entry, uniform_entry,
};
use engine::layers::{Globe, GlobeU};
use engine::shader::Shaders;
use glam::DVec3;
use std::ops::Range;

pub const MAX_VIEWS: usize = 8;
const LOOK_STRIDE: u64 = 512;
pub const MAX_DYN_STARS: usize = 512;
pub const MAX_DYN_SEGS: usize = 65536;
pub const MAX_SPHERES: usize = 64;
const SKY_VERTICES: u32 = 192 * 96 * 6;
const TRAIL_SEG: u32 = 40;

/// A view's own settings (`Look` in common.wgsl); its camera is the
/// engine's.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct LookU {
    pub proj: [f32; 4],
    pub scale: [f32; 4],
    pub scam: [f32; 4],
    pub lcam: [f32; 4],
    pub horizon: [[f32; 4]; 4],
    pub atmo: [f32; 4],
    pub sun: [f32; 4],
    pub hits: [f32; 4],
    pub stars: [f32; 4],
    pub fx: [f32; 4],
    pub fx2: [f32; 4],
    pub hole: [f32; 4],
    pub trail_axis: [f32; 4],
    pub groups: [[f32; 4]; 16],
}

const _: () = assert!(std::mem::size_of::<LookU>() as u64 <= LOOK_STRIDE);

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct StarGpu {
    pub pos: [f32; 4],
    pub col: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct SegGpu {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub col: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct SphereGpu {
    pub centre: [f32; 4],
    pub axis: [f32; 4],
    pub meridian: [f32; 4],
    pub tint: [f32; 4],
}

/// What a view draws.
#[derive(Clone, Default)]
pub struct Draw {
    pub sky: bool,
    /// Catalogue stars (instances, brightest first).
    pub stars: Range<u32>,
    /// Stars drawn with trails (the brightest N).
    pub trails: u32,
    pub galaxy: bool,
    /// The galaxy as a ray-marched volume (dust lanes and all).
    pub volume: bool,
    pub dyn_stars: bool,
    pub static_segs: bool,
    pub dyn_segs: bool,
    /// The Earth: the engine's globe, as the frame's [`FrameDesc::globe`]
    /// sets it.
    pub globe: bool,
    pub spheres: bool,
    pub hole: bool,
    pub logo: bool,
}

/// A view's settings and draws; its camera and rectangle are the stage's
/// view of the same index.
pub struct ViewDesc {
    pub look: LookU,
    pub draw: Draw,
}

pub struct FrameDesc {
    pub stage: Stage,
    pub views: Vec<ViewDesc>,
    pub glyphs: Vec<Glyph>,
    pub post: PostU,
    pub dyn_stars: Vec<StarGpu>,
    pub dyn_segs: Vec<SegGpu>,
    pub spheres: Vec<SphereGpu>,
    /// How the Earth looks, where a view draws it.
    pub globe: Option<GlobeU>,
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

/// Geometry that never changes: the catalogue, the galaxy model and the
/// fixed lines (graticules, ecliptic, constellation figures).
pub struct Static {
    pub stars: Vec<StarGpu>,
    pub galaxy: Vec<StarGpu>,
    pub segs: Vec<SegGpu>,
}

pub struct Gfx {
    scene_bg: wgpu::BindGroup,
    sky_pipe: wgpu::RenderPipeline,
    sky_ray_pipe: wgpu::RenderPipeline,
    star_pipe: wgpu::RenderPipeline,
    trail_pipe: wgpu::RenderPipeline,
    line_pipe: wgpu::RenderPipeline,
    sphere_pipe: wgpu::RenderPipeline,
    hole_pipe: wgpu::RenderPipeline,
    volume_pipe: wgpu::RenderPipeline,
    logo_pipe: wgpu::RenderPipeline,
    globe: Globe,
    look_buf: wgpu::Buffer,
    star_buf: wgpu::Buffer,
    seg_buf: wgpu::Buffer,
    sphere_buf: wgpu::Buffer,
    n_stars: u32,
    galaxy: Range<u32>,
    dyn_star_at: u32,
    n_segs: u32,
}

const COMMON: &str = include_str!("shaders/common.wgsl");
const SKY: &str = include_str!("shaders/sky.wgsl");
const STARS: &str = include_str!("shaders/stars.wgsl");
const LINES: &str = include_str!("shaders/lines.wgsl");
const SPHERES: &str = include_str!("shaders/spheres.wgsl");
const HOLE: &str = include_str!("shaders/hole.wgsl");
const GALAXY: &str = include_str!("shaders/galaxy.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");
const LOGO: &str = include_str!("shaders/logo.wgsl");

pub const LOGO_TEXT: &str = "EPHEMERIS";

/// The generated `space` module: the demo's equatorial world into the
/// engine's ecliptic space ([`sky::to_space`]), as a matrix.
fn space_module() -> String {
    let col = |v: DVec3| {
        let e = sky::to_space(v).as_vec3();
        format!("vec3<f32>({:?}, {:?}, {:?})", e.x, e.y, e.z)
    };
    format!(
        "const EQ_TO_SPACE: mat3x3<f32> = mat3x3<f32>({}, {}, {});\n",
        col(DVec3::X),
        col(DVec3::Y),
        col(DVec3::Z)
    )
}

/// Every shader module of the demo.
fn shaders() -> Shaders {
    Shaders::new()
        .with_logo(LOGO_TEXT)
        .with("space", space_module())
        .with("common", COMMON)
        .with("sky", SKY)
        .with("stars", STARS)
        .with("lines", LINES)
        .with("spheres", SPHERES)
        .with("hole", HOLE)
        .with("galaxy", GALAXY)
        .with("logo_z", LOGO_Z)
        .with("logo", LOGO)
}

impl Gfx {
    pub fn new(gpu: &Gpu, data: &Data, st: &Static) -> Result<Gfx, String> {
        let (device, queue) = (&gpu.device, &gpu.queue);
        let fv = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let look_size = std::mem::size_of::<LookU>() as u64;

        let size = |s: [usize; 2]| [s[0] as u32, s[1] as u32];
        let view = |t: wgpu::Texture| t.create_view(&Default::default());
        let srgb = wgpu::TextureFormat::Rgba8UnormSrgb;
        let half = wgpu::TextureFormat::R16Float;
        let milky = view(gpu.upload(
            "milky way",
            size(data.milky_way.size),
            engine::gfx::HDR,
            bytemuck::cast_slice(&data.milky_way.pixels),
        ));
        let moon = view(gpu.upload("moon", size(data.moon.size), srgb, &data.moon.pixels));
        let moon_dem = view(gpu.upload(
            "moon elevation",
            size(data.moon_dem.size),
            half,
            bytemuck::cast_slice(&data.moon_dem.pixels),
        ));
        let jupiter = view(gpu.upload("jupiter", size(data.jupiter.size), srgb, &data.jupiter.pixels));
        let cmb = view(gpu.upload(
            "microwave background",
            size(data.cmb.size),
            half,
            bytemuck::cast_slice(&data.cmb.pixels),
        ));

        // Stars: catalogue, then the galaxy model, then per-frame slots.
        let n_stars = st.stars.len() as u32;
        let galaxy = n_stars..n_stars + st.galaxy.len() as u32;
        let dyn_star_at = galaxy.end;
        let storage = wgpu::BufferUsages::STORAGE;
        let star_buf = gpu.empty("stars", storage, (u64::from(dyn_star_at) + MAX_DYN_STARS as u64) * 32);
        queue.write_buffer(&star_buf, 0, bytemuck::cast_slice(&st.stars));
        queue.write_buffer(&star_buf, u64::from(n_stars) * 32, bytemuck::cast_slice(&st.galaxy));
        let n_segs = st.segs.len() as u32;
        let seg_buf = gpu.empty("segments", storage, (u64::from(n_segs) + MAX_DYN_SEGS as u64) * 48);
        queue.write_buffer(&seg_buf, 0, bytemuck::cast_slice(&st.segs));
        let sphere_buf = gpu.empty("spheres", storage, (MAX_SPHERES * 64) as u64);
        let look_buf = gpu.empty("looks", wgpu::BufferUsages::UNIFORM, LOOK_STRIDE * MAX_VIEWS as u64);
        let lin = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let scene_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ephemeris"),
            entries: &[
                uniform_entry(0, fv, true, look_size),
                texture_entry(1, fv, d2),
                sampler_entry(2, fv, wgpu::SamplerBindingType::Filtering),
                texture_entry(3, fv, d2),
                texture_entry(4, fv, d2),
                storage_entry(5, fv, true),
                storage_entry(6, fv, true),
                storage_entry(7, fv, true),
                texture_entry(8, fv, d2),
                texture_entry(9, fv, d2),
            ],
        });
        let tv = wgpu::BindingResource::TextureView;
        let scene_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ephemeris"),
            layout: &scene_layout,
            entries: &entries(&[
                dynamic_binding(&look_buf, look_size),
                tv(&milky),
                wgpu::BindingResource::Sampler(&lin),
                tv(&moon),
                tv(&moon_dem),
                star_buf.as_entire_binding(),
                seg_buf.as_entire_binding(),
                sphere_buf.as_entire_binding(),
                tv(&jupiter),
                tv(&cmb),
            ]),
        });
        let layout = gpu.layout("ephemeris", &[&scene_layout]);
        let lib = shaders();
        let modules = ["sky", "stars", "lines", "spheres", "hole", "galaxy", "logo"].map(|m| (m, lib.module(gpu, m)));
        let module = |name: &str| modules.iter().find(|(m, _)| *m == name).map(|(_, m)| m);
        let mk = |main: &str, label: &'static str, vs: &'static str, fs: &'static str, blend, depth| {
            let m = module(main).ok_or(format!("no shader module {main}"))?;
            Ok::<_, String>(gpu.pipeline(PipeDesc {
                blend,
                depth,
                ..PipeDesc::scene(gpu, label, &layout, m, vs, fs)
            }))
        };
        let premul = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        // Nothing but the worlds tests or writes depth; they meet the globe
        // by it (the cameras are reversed and infinite).
        let flat = Some((false, wgpu::CompareFunction::Always));
        let deep = Some((true, wgpu::CompareFunction::GreaterEqual));
        // Additive: where an all-sky morph folds, the far side (dimmed) adds
        // instead of painting over the near side.
        let sky_pipe = mk("sky", "sky", "vs_sky", "fs_sky", additive(), flat)?;
        let sky_ray_pipe = mk("sky", "sky traced", "vs_full", "fs_sky_ray", additive(), flat)?;
        let star_pipe = mk("stars", "stars", "vs_star", "fs_star", additive(), flat)?;
        let trail_pipe = mk("stars", "trails", "vs_trail", "fs_trail", additive(), flat)?;
        let line_pipe = mk("lines", "lines", "vs_line", "fs_line", additive(), flat)?;
        let sphere_pipe = mk("spheres", "spheres", "vs_full", "fs_spheres", premul, deep)?;
        let hole_pipe = mk("hole", "black hole", "vs_full", "fs_hole", premul, flat)?;
        let volume_pipe = mk("galaxy", "galaxy volume", "vs_full", "fs_galaxy", premul, flat)?;
        let logo_pipe = mk("logo", "logo", "vs_full", "fs_logo", premul, flat)?;

        Ok(Gfx {
            scene_bg,
            sky_pipe,
            sky_ray_pipe,
            star_pipe,
            trail_pipe,
            line_pipe,
            sphere_pipe,
            hole_pipe,
            volume_pipe,
            logo_pipe,
            globe: Globe::earth(gpu, 2048, true)?,
            look_buf,
            star_buf,
            seg_buf,
            sphere_buf,
            n_stars,
            galaxy,
            dyn_star_at,
            n_segs,
        })
    }
}

/// The first `max` of `items`.
fn upto<T>(items: &[T], max: usize) -> &[T] {
    items.get(..items.len().min(max)).unwrap_or(&[])
}

impl Scene for Gfx {
    type Frame = FrameDesc;

    fn prepare(&mut self, gpu: &Gpu, _enc: &mut wgpu::CommandEncoder, _views: &Views, frame: &FrameDesc, _size: [u32; 2]) {
        for (i, v) in frame.views.iter().take(MAX_VIEWS).enumerate() {
            gpu.queue.write_buffer(&self.look_buf, i as u64 * LOOK_STRIDE, bytemuck::bytes_of(&v.look));
        }
        let dyn_stars = upto(&frame.dyn_stars, MAX_DYN_STARS);
        if !dyn_stars.is_empty() {
            gpu.queue.write_buffer(&self.star_buf, u64::from(self.dyn_star_at) * 32, bytemuck::cast_slice(dyn_stars));
        }
        let dyn_segs = upto(&frame.dyn_segs, MAX_DYN_SEGS);
        if !dyn_segs.is_empty() {
            gpu.queue.write_buffer(&self.seg_buf, u64::from(self.n_segs) * 48, bytemuck::cast_slice(dyn_segs));
        }
        let spheres = upto(&frame.spheres, MAX_SPHERES);
        if !spheres.is_empty() {
            gpu.queue.write_buffer(&self.sphere_buf, 0, bytemuck::cast_slice(spheres));
        }
        if let Some(g) = &frame.globe {
            self.globe.set(gpu, g);
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, frame: &FrameDesc, _size: [u32; 2]) {
        let dyn_stars = upto(&frame.dyn_stars, MAX_DYN_STARS);
        let dyn_segs = upto(&frame.dyn_segs, MAX_DYN_SEGS);
        let spheres = upto(&frame.spheres, MAX_SPHERES);
        let n = frame.views.len().min(views.len()).min(MAX_VIEWS);
        for (i, v) in frame.views.iter().take(n).enumerate() {
            let own = |pass: &mut wgpu::RenderPass<'_>| {
                pass.set_bind_group(1, &self.scene_bg, &[(i as u64 * LOOK_STRIDE) as u32]);
            };
            views.bind(pass, i, [0.0, 1.0]);
            own(pass);
            let d = &v.draw;
            if d.sky {
                // A perspective can't project the backdrop's mesh behind
                // the eye: it is traced per pixel instead.
                if v.look.proj[0] == sky::M_PERSP {
                    pass.set_pipeline(&self.sky_ray_pipe);
                    pass.draw(0..3, 0..1);
                } else {
                    pass.set_pipeline(&self.sky_pipe);
                    pass.draw(0..SKY_VERTICES, 0..1);
                }
            }
            if d.volume {
                pass.set_pipeline(&self.volume_pipe);
                pass.draw(0..3, 0..1);
            }
            if d.trails > 0 {
                pass.set_pipeline(&self.trail_pipe);
                pass.draw(0..TRAIL_SEG * 6, 0..d.trails.min(self.n_stars));
            }
            pass.set_pipeline(&self.star_pipe);
            let stars = d.stars.start.min(self.n_stars)..d.stars.end.min(self.n_stars);
            if !stars.is_empty() {
                pass.draw(0..6, stars);
            }
            if d.galaxy && !self.galaxy.is_empty() {
                pass.draw(0..6, self.galaxy.clone());
            }
            if d.dyn_stars && !dyn_stars.is_empty() {
                pass.draw(0..6, self.dyn_star_at..self.dyn_star_at + dyn_stars.len() as u32);
            }
            if d.globe && frame.globe.is_some() {
                self.globe.draw(pass, views, i);
                own(pass);
            }
            if d.spheres && !spheres.is_empty() {
                pass.set_pipeline(&self.sphere_pipe);
                pass.draw(0..3, 0..1);
            }
            if d.static_segs || (d.dyn_segs && !dyn_segs.is_empty()) {
                pass.set_pipeline(&self.line_pipe);
                if d.static_segs && self.n_segs > 0 {
                    pass.draw(0..6, 0..self.n_segs);
                }
                if d.dyn_segs && !dyn_segs.is_empty() {
                    pass.draw(0..6, self.n_segs..self.n_segs + dyn_segs.len() as u32);
                }
            }
            if d.hole {
                pass.set_pipeline(&self.hole_pipe);
                pass.draw(0..3, 0..1);
            }
            if d.logo {
                pass.set_pipeline(&self.logo_pipe);
                pass.draw(0..3, 0..1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// Every pipeline's module links and validates.
    #[test]
    fn shaders_are_valid() {
        let mains = ["sky", "stars", "lines", "spheres", "hole", "galaxy", "logo"];
        let checked = engine::shader::validate(&super::shaders(), &mains);
        assert!(checked.is_ok(), "{checked:?}");
    }
}
