//! The GPU side: the engine's star sky and Earth, the tracks (every route,
//! logbook, trajectory and orbit as time-stamped polylines lit up to "now"),
//! points of light, the Moon and planets ray traced, and the title in gold.
//! The camera, clock and Sun are the engine's view at group 0; each
//! pipeline's own data is group 1.

use bytemuck::{Pod, Zeroable};
use engine::gfx::{
    Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, Views, entries, sampler_entry, storage_entry,
    texture_entry, uniform_entry,
};
use engine::layers::{Globe, GlobeU, SkyU, Stars};
use engine::shader::Shaders;

const TRAILS: &str = include_str!("shaders/trails.wgsl");
const SPRITES: &str = include_str!("shaders/sprites.wgsl");
const BODIES: &str = include_str!("shaders/bodies.wgsl");
const LOGO: &str = include_str!("shaders/logo.wgsl");
const LOGO_U: &str = include_str!("shaders/logo_u.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");
pub const TITLE: &str = "VOYAGERS";
pub const MAX_SPRITES: usize = 8192;
pub const MAX_BODIES: usize = 32;

pub fn shaders() -> Shaders {
    Shaders::new()
        .with_logo(TITLE)
        .with("trails", TRAILS)
        .with("sprites", SPRITES)
        .with("bodies", BODIES)
        .with("logo_u", LOGO_U)
        .with("logo_z", LOGO_Z)
        .with("logo", LOGO)
}

/// A point of a track: where, when (the group's own time units), its
/// colour and the track it belongs to.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, Default)]
pub struct Pt {
    pub p: [f32; 3],
    pub t: f32,
    pub c: [f32; 4],
}

/// How a group of tracks shows this frame (`T` in trails.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct TrailU {
    /// Now, fully lit length behind it, what stays of the old, width px.
    pub a: [f32; 4],
    /// Gain, longest gap, head boost, limb fade.
    pub b: [f32; 4],
    pub tint: [f32; 4],
}

impl TrailU {
    /// Lit up to `now`, fading over `trail` to `rest`, `width` pixels.
    pub fn new(now: f32, trail: f32, rest: f32, width: f32) -> TrailU {
        TrailU {
            a: [now, trail, rest, width],
            b: [1.0, f32::MAX, 0.0, 0.0],
            tint: [1.0; 4],
        }
    }
    pub fn gain(mut self, g: f32) -> TrailU {
        self.b[0] = g;
        self
    }
    pub fn gap(mut self, g: f32) -> TrailU {
        self.b[1] = g;
        self
    }
    pub fn head(mut self, h: f32) -> TrailU {
        self.b[2] = h;
        self
    }
    /// Fades lines at a globe's limb.
    pub fn limb(mut self) -> TrailU {
        self.b[3] = 1.0;
        self
    }
    pub fn alpha(mut self, a: f32) -> TrailU {
        self.tint[3] = a;
        self
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Sprite {
    pub p: [f32; 3],
    pub size: f32,
    pub c: [f32; 4],
    pub k: [f32; 4],
}

impl Sprite {
    pub fn glow(p: glam::DVec3, size: f32, c: [f32; 4]) -> Sprite {
        Sprite {
            p: p.as_vec3().to_array(),
            size,
            c,
            k: [0.0; 4],
        }
    }
    pub fn ring(p: glam::DVec3, size: f32, c: [f32; 4]) -> Sprite {
        Sprite {
            k: [1.0, 0.0, 0.0, 0.0],
            ..Sprite::glow(p, size, c)
        }
    }
    pub fn star(p: glam::DVec3, size: f32, c: [f32; 4]) -> Sprite {
        Sprite {
            k: [2.0, 0.0, 0.0, 0.0],
            ..Sprite::glow(p, size, c)
        }
    }
}

/// What a body is painted with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Skin {
    Plain = 0,
    Moon = 1,
    Jupiter = 2,
    Saturn = 3,
    Ice = 4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Body {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub d: [f32; 4],
    pub e: [f32; 4],
}

impl Body {
    /// A sphere at `centre` of `radius`, its `pole` and prime `meridian`,
    /// lit from `sun`, painted with `skin` in `colour`.
    pub fn new(
        centre: glam::DVec3,
        radius: f64,
        pole: glam::DVec3,
        meridian: glam::DVec3,
        sun: glam::DVec3,
        skin: Skin,
        colour: [f32; 3],
    ) -> Body {
        let pole = pole.normalize_or(glam::DVec3::Y);
        let meridian = (meridian - pole * meridian.dot(pole)).normalize_or(glam::DVec3::X);
        let v = |x: glam::DVec3, w: f32| {
            let x = x.as_vec3();
            [x.x, x.y, x.z, w]
        };
        Body {
            a: v(centre, radius as f32),
            b: v(pole, 0.0),
            c: v(meridian, 0.0),
            d: v(sun.normalize_or(glam::DVec3::X), skin as i32 as f32),
            e: [colour[0], colour[1], colour[2], 1.0],
        }
    }
    /// With a ring from `inner` to `outer` radii.
    pub fn ringed(mut self, inner: f32, outer: f32) -> Body {
        self.b[3] = inner;
        self.c[3] = outer;
        self
    }
    pub fn exposure(mut self, e: f32) -> Body {
        self.e[3] = e;
        self
    }
}

/// The title's settings (`O` in logo_u.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct LogoU {
    /// Shown, kick, spin, lens.
    pub a: [f32; 4],
    /// Height on screen (dots above the centre).
    pub b: [f32; 4],
}

/// The track groups, in [`Gfx::new`]'s order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Polynesia = 0,
    Magellan,
    Cook,
    Logbooks,
    ApolloEarth,
    ApolloMoon,
    Probes,
    Orbits,
    Jupiter,
    Saturn,
}

pub const GROUPS: usize = 10;

pub struct FrameDesc {
    pub stage: Stage,
    pub stars: Option<SkyU>,
    pub globe: Option<GlobeU>,
    pub bodies: Vec<Body>,
    pub trails: Vec<(Group, TrailU)>,
    pub sprites: Vec<Sprite>,
    pub logo: Option<LogoU>,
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

struct TrailGpu {
    buf: wgpu::Buffer,
    group: wgpu::BindGroup,
    segments: u32,
}

pub struct Gfx {
    stars: Stars,
    globe: Globe,
    trail_pipe: wgpu::RenderPipeline,
    trails: Vec<TrailGpu>,
    sprite_pipe: wgpu::RenderPipeline,
    sprite_buf: wgpu::Buffer,
    sprite_group: wgpu::BindGroup,
    sprites: u32,
    body_pipe: wgpu::RenderPipeline,
    body_buf: wgpu::Buffer,
    body_group: wgpu::BindGroup,
    bodies: u32,
    logo_pipe: wgpu::RenderPipeline,
    logo_buf: wgpu::Buffer,
    logo_group: wgpu::BindGroup,
    /// What this frame draws, set in prepare.
    drawn: Vec<usize>,
}

/// The maps the bodies are painted with.
pub struct Maps<'a> {
    pub moon: &'a crate::data::Map,
    pub jupiter: &'a crate::data::Map,
}

impl Gfx {
    /// The scene, with `groups` of track points (in [`Group`] order).
    pub fn new(gpu: &Gpu, groups: &[Vec<Pt>], maps: &Maps) -> Result<Gfx, String> {
        let shaders = shaders();
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let fs = wgpu::ShaderStages::FRAGMENT;
        let reversed = Some((false, wgpu::CompareFunction::GreaterEqual));

        // Tracks.
        let trail_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("trails"),
                entries: &[
                    uniform_entry(0, vf, false, std::mem::size_of::<TrailU>() as u64),
                    storage_entry(1, vf, true),
                ],
            });
        let trails = groups
            .iter()
            .map(|pts| {
                let buf = gpu.empty(
                    "trail",
                    wgpu::BufferUsages::UNIFORM,
                    std::mem::size_of::<TrailU>() as u64,
                );
                let points = gpu.buffer(
                    "trail points",
                    wgpu::BufferUsages::STORAGE,
                    bytemuck::cast_slice(pts),
                    64,
                );
                let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("trail"),
                    layout: &trail_layout,
                    entries: &entries(&[buf.as_entire_binding(), points.as_entire_binding()]),
                });
                TrailGpu {
                    buf,
                    group,
                    segments: pts.len().saturating_sub(1) as u32,
                }
            })
            .collect();
        let tl = gpu.layout("trails", &[&trail_layout]);
        let module = shaders.module(gpu, "trails");
        let trail_pipe = gpu.pipeline(PipeDesc {
            blend: engine::gfx::additive(),
            depth: reversed,
            ..PipeDesc::scene(gpu, "trails", &tl, &module, "vs_trail", "fs_trail")
        });

        // Points of light.
        let sprite_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("sprites"),
                entries: &[storage_entry(0, vf, true)],
            });
        let sprite_buf = gpu.empty(
            "sprites",
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            (std::mem::size_of::<Sprite>() * MAX_SPRITES) as u64,
        );
        let sprite_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sprites"),
            layout: &sprite_layout,
            entries: &entries(&[sprite_buf.as_entire_binding()]),
        });
        let sl = gpu.layout("sprites", &[&sprite_layout]);
        let module = shaders.module(gpu, "sprites");
        let sprite_pipe = gpu.pipeline(PipeDesc {
            blend: engine::gfx::additive(),
            depth: reversed,
            ..PipeDesc::scene(gpu, "sprites", &sl, &module, "vs_sprite", "fs_sprite")
        });

        // Moons and planets.
        let d2 = wgpu::TextureViewDimension::D2;
        let body_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("bodies"),
                entries: &[
                    storage_entry(0, vf, true),
                    texture_entry(1, fs, d2),
                    texture_entry(2, fs, d2),
                    sampler_entry(3, fs, wgpu::SamplerBindingType::Filtering),
                ],
            });
        let body_buf = gpu.empty(
            "bodies",
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            (std::mem::size_of::<Body>() * MAX_BODIES) as u64,
        );
        let srgb = wgpu::TextureFormat::Rgba8UnormSrgb;
        let moon = gpu.upload("moon map", maps.moon.1, srgb, &maps.moon.0);
        let jupiter = gpu.upload("jupiter map", maps.jupiter.1, srgb, &maps.jupiter.0);
        let (mv, jv) = (
            moon.create_view(&Default::default()),
            jupiter.create_view(&Default::default()),
        );
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let body_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bodies"),
            layout: &body_layout,
            entries: &entries(&[
                body_buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&mv),
                wgpu::BindingResource::TextureView(&jv),
                wgpu::BindingResource::Sampler(&sampler),
            ]),
        });
        let bl = gpu.layout("bodies", &[&body_layout]);
        let module = shaders.module(gpu, "bodies");
        let body_pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: Some((true, wgpu::CompareFunction::GreaterEqual)),
            ..PipeDesc::scene(gpu, "bodies", &bl, &module, "vs_body", "fs_body")
        });

        // The title.
        let logo_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("logo"),
                entries: &[uniform_entry(
                    0,
                    vf,
                    false,
                    std::mem::size_of::<LogoU>() as u64,
                )],
            });
        let logo_buf = gpu.empty(
            "logo",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<LogoU>() as u64,
        );
        let logo_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("logo"),
            layout: &logo_layout,
            entries: &entries(&[logo_buf.as_entire_binding()]),
        });
        let lo = gpu.layout("logo", &[&logo_layout]);
        let module = shaders.module(gpu, "logo");
        let logo_pipe = gpu.pipeline(PipeDesc::scene(
            gpu, "logo", &lo, &module, "vs_logo", "fs_logo",
        ));

        Ok(Gfx {
            stars: Stars::new(gpu),
            globe: Globe::earth(gpu, 3840, true)?,
            trail_pipe,
            trails,
            sprite_pipe,
            sprite_buf,
            sprite_group,
            sprites: 0,
            body_pipe,
            body_buf,
            body_group,
            bodies: 0,
            logo_pipe,
            logo_buf,
            logo_group,
            drawn: Vec::new(),
        })
    }
}

impl Scene for Gfx {
    type Frame = FrameDesc;

    fn prepare(
        &mut self,
        gpu: &Gpu,
        _enc: &mut wgpu::CommandEncoder,
        _views: &Views,
        frame: &FrameDesc,
        _size: [u32; 2],
    ) {
        if let Some(s) = &frame.stars {
            self.stars.set(gpu, s);
        }
        if let Some(g) = &frame.globe {
            self.globe.set(gpu, g);
        }
        self.drawn.clear();
        for (g, u) in &frame.trails {
            let i = *g as usize;
            if let Some(t) = self.trails.get(i)
                && !self.drawn.contains(&i)
            {
                gpu.queue.write_buffer(&t.buf, 0, bytemuck::bytes_of(u));
                self.drawn.push(i);
            }
        }
        let n = frame.sprites.len().min(MAX_SPRITES);
        if let Some(s) = frame.sprites.get(..n)
            && n > 0
        {
            gpu.queue
                .write_buffer(&self.sprite_buf, 0, bytemuck::cast_slice(s));
        }
        self.sprites = n as u32;
        let n = frame.bodies.len().min(MAX_BODIES);
        if let Some(b) = frame.bodies.get(..n)
            && n > 0
        {
            gpu.queue
                .write_buffer(&self.body_buf, 0, bytemuck::cast_slice(b));
        }
        self.bodies = n as u32;
        if let Some(l) = &frame.logo {
            gpu.queue
                .write_buffer(&self.logo_buf, 0, bytemuck::bytes_of(l));
        }
    }

    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        views: &Views,
        frame: &FrameDesc,
        _size: [u32; 2],
    ) {
        if views.is_empty() {
            return;
        }
        if frame.stars.is_some() {
            self.stars.draw(pass, views, 0);
        }
        if frame.globe.is_some() {
            self.globe.draw(pass, views, 0);
        }
        views.bind(pass, 0, [0.0, 1.0]);
        if self.bodies > 0 {
            pass.set_pipeline(&self.body_pipe);
            pass.set_bind_group(1, &self.body_group, &[]);
            pass.draw(0..6, 0..self.bodies);
        }
        pass.set_pipeline(&self.trail_pipe);
        for &i in &self.drawn {
            if let Some(t) = self.trails.get(i)
                && t.segments > 0
            {
                pass.set_bind_group(1, &t.group, &[]);
                pass.draw(0..6, 0..t.segments);
            }
        }
        if self.sprites > 0 {
            pass.set_pipeline(&self.sprite_pipe);
            pass.set_bind_group(1, &self.sprite_group, &[]);
            pass.draw(0..6, 0..self.sprites);
        }
        if frame.logo.is_some_and(|l| l.a[0] > 0.0) {
            views.bind_frame(pass);
            pass.set_pipeline(&self.logo_pipe);
            pass.set_bind_group(1, &self.logo_group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shaders_are_valid() {
        engine::shader::validate(&super::shaders(), &["trails", "sprites", "bodies", "logo"])
            .unwrap();
    }
}
