//! The GPU side: the Earth textures and the scene's views (background, map
//! mesh, terrain, the city, the grid, the logo). The engine owns the
//! cameras (its view uniform at bind group 0) and draws the text, bloom
//! and the composite; each view's look is ours, at group 1.

use crate::city::{City, CityVertex, RoadVertex};
use crate::earth::{self, Earth};
use crate::hexgrid::{HexGrid, HexVertex};
use crate::poly::PolyU;
use bytemuck::{Pod, Zeroable};
use engine::clock::Clock;
use engine::gfx::{
    Frame, Glyph, Gpu, HDR, PipeDesc, PostU, Scene, Stage, View, Views, additive, dynamic_binding, entries, halves,
    sampler_entry, storage_entry, texture_entry, uniform_entry,
};
use engine::layers::{SkyU, Stars};
use engine::shader::Shaders;
use engine::world::{Camera, Space};

pub const MAX_VIEWS: usize = engine::gfx::MAX_VIEWS;
const VIEW_STRIDE: u64 = 512;
const MAP_VERTICES: u32 = 720 * 360 * 6;
// Kept in step with common.wgsl and lines.wgsl.
const N_PART: u32 = 16384;
const PART_H: u32 = 16;
const PARTICLE_VERTICES: u32 = N_PART * (PART_H - 1) * 2;
const ARC_VERTICES: u32 = 96 * 48 * 2;
const POLY_VERTICES: u32 = 20 * 32 * 32 * 3;
const SATS: u32 = 72 * 22;
const FLIGHT_SEG: u32 = 14;
/// The city's last six vertices are its ground plane.
const CITY_GROUND: u32 = 6;

/// A view's look (scene.wgsl `View`, group 1 at a dynamic offset): what
/// it shows; where from is the engine's camera.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct ViewU {
    pub rot: [[f32; 4]; 4],
    pub proj: [f32; 4],
    pub pan: [f32; 4],
    pub style: [f32; 4],
    pub focus: [f32; 4],
    pub terr: [f32; 4],
    pub misc: [f32; 4],
    pub ov: [[f32; 4]; 4],
    pub fx: [f32; 4],
    pub fx2: [f32; 4],
    /// Globe weight, space amount, kick envelope, lead envelope.
    pub env: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GlobalsU {
    pub cities: [[f32; 4]; 48],
    pub countries: [[f32; 4]; 256],
    pub counts: [f32; 4],
    pub detail: [f32; 4],
    pub quakes: [[f32; 4]; 128],
    pub quake_t: [[f32; 4]; 32],
    pub pyr: [[f32; 4]; 12],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Map,
    Terrain,
    /// The unfolding icosahedron (FrameDesc::poly).
    Poly,
    /// Midtown Manhattan at night, on its own ground.
    City,
    /// Midtown's buildings and streets alone, in front of what the views
    /// before drew (the world layer's globe under them).
    Streets,
    /// The Mercator tunnel.
    Tunnel,
    /// The hexagonal global grid over a globe.
    Hex,
}

/// One view: the engine's camera and rectangle, and our look.
pub struct ViewDesc {
    pub camera: Camera,
    /// x, y, w, h as fractions of the frame.
    pub rect: [f32; 4],
    pub u: ViewU,
    pub kind: Kind,
}

pub struct FrameDesc {
    stage: Stage,
    looks: Vec<(ViewU, Kind)>,
    pub glyphs: Vec<Glyph>,
    pub post: PostU,
    pub poly: Option<PolyU>,
}

impl FrameDesc {
    /// The frame at `clock` lit by the Sun towards `sun` (on the globe).
    pub fn new(clock: Clock, sun: glam::Vec3, views: Vec<ViewDesc>, glyphs: Vec<Glyph>, post: PostU, poly: Option<PolyU>) -> FrameDesc {
        let (cams, looks) = views
            .into_iter()
            .take(MAX_VIEWS)
            .map(|v| (View { camera: v.camera, rect: v.rect }, (v.u, v.kind)))
            .unzip();
        FrameDesc {
            stage: Stage {
                clock,
                sun: (Stage::sun_from(Space::Globe, sun.as_dvec3()), 1.0),
                views: cams,
            },
            looks,
            glyphs,
            post,
            poly,
        }
    }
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

/// One step of the wind particles (sim.wgsl `Sim`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SimU {
    dt: f32,
    shift: f32,
    count: f32,
    unused: f32,
}

pub struct Gfx {
    scene_bg: wgpu::BindGroup,
    stars: Stars,
    bg_pipe: wgpu::RenderPipeline,
    map_pipe: wgpu::RenderPipeline,
    terrain_pipe: wgpu::RenderPipeline,
    particle_pipe: wgpu::RenderPipeline,
    arc_pipe: wgpu::RenderPipeline,
    poly_pipe: wgpu::RenderPipeline,
    sim_pipe: wgpu::ComputePipeline,
    city_pipe: wgpu::RenderPipeline,
    road_pipe: wgpu::RenderPipeline,
    hex_pipe: wgpu::RenderPipeline,
    sat_pipe: wgpu::RenderPipeline,
    link_pipe: wgpu::RenderPipeline,
    flight_pipe: wgpu::RenderPipeline,
    cloud_pipe: wgpu::RenderPipeline,
    logo_pipe: wgpu::RenderPipeline,
    tunnel_pipe: wgpu::RenderPipeline,
    route_count: u32,
    city_buf: wgpu::Buffer,
    road_buf: wgpu::Buffer,
    hex_buf: wgpu::Buffer,
    city_count: u32,
    road_count: u32,
    hex_count: u32,
    sim_bg: wgpu::BindGroup,
    sim_buf: wgpu::Buffer,
    part_buf: wgpu::Buffer,
    /// The particles are to start over (after a seek).
    fresh: bool,
    poly_buf: wgpu::Buffer,
    view_buf: wgpu::Buffer,
}

const COMMON: &str = include_str!("shaders/common.wgsl");
const SCENE: &str = include_str!("shaders/scene.wgsl");
const MAP: &str = include_str!("shaders/map.wgsl");
const TERRAIN: &str = include_str!("shaders/terrain.wgsl");
const LINES: &str = include_str!("shaders/lines.wgsl");
const SIM: &str = include_str!("shaders/sim.wgsl");
const CITY: &str = include_str!("shaders/city.wgsl");
const FX: &str = include_str!("shaders/fx.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");

/// MERIDIAN's shader modules beside the engine's.
pub fn shaders() -> Shaders {
    Shaders::new()
        .with("common", COMMON)
        .with("scene", SCENE)
        .with("map", MAP)
        .with("terrain", TERRAIN)
        .with("lines", LINES)
        .with("city", CITY)
        .with("fx", FX)
        .with("sim", SIM)
        .with("logo_z", LOGO_Z)
        .with_logo("MERIDIAN")
}

impl Gfx {
    pub fn new(gpu: &Gpu, earth: &Earth, city: City) -> Gfx {
        let device = &gpu.device;
        let frag_vert = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let filtering = wgpu::SamplerBindingType::Filtering;
        let view_size = std::mem::size_of::<ViewU>() as u64;
        let globals_size = std::mem::size_of::<GlobalsU>() as u64;
        let lib = shaders();

        // ---- the Earth
        let mut globals = GlobalsU::zeroed();
        for (slot, c) in globals.cities.iter_mut().zip(&earth.cities) {
            let d = earth::dir(c.lat, c.lon);
            *slot = [d[0], d[1], d[2], c.pop];
        }
        for (slot, c) in globals.countries.iter_mut().zip(&earth.countries) {
            *slot = *c;
        }
        globals.counts = [earth.cities.len() as f32, earth.countries.len() as f32, 0.0, 0.0];
        let [la0, la1, lo0, lo1] = earth::DETAIL_BOUNDS;
        globals.detail = [la0.to_radians(), la1.to_radians(), lo0.to_radians(), lo1.to_radians()];
        for (slot, q) in globals.quakes.iter_mut().zip(&earth.quakes) {
            let d = earth::dir(q.lat, q.lon);
            let s = 1.0 + q.depth_km / 1000.0;
            *slot = [d[0] * s, d[1] * s, d[2] * s, q.mag];
        }
        for (i, q) in earth.quakes.iter().take(128).enumerate() {
            if let Some(slot) = globals.quake_t.get_mut(i / 4).and_then(|v| v.get_mut(i % 4)) {
                *slot = q.when;
            }
        }
        globals.counts[2] = earth.quakes.len().min(128) as f32;
        for (slot, o) in globals.pyr.iter_mut().zip(&earth.pyramid.origins) {
            *slot = *o;
        }
        let route_count = earth.routes.len() as u32;
        let route_buf = gpu.buffer("flight routes", wgpu::BufferUsages::STORAGE, bytemuck::cast_slice(&earth.routes), 32);
        let globals_buf = gpu.buffer("globals", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&globals), 0);
        let upload = |label: &str, size: [usize; 2], format, data: &[u8]| {
            gpu.upload(label, [size[0] as u32, size[1] as u32], format, data).create_view(&Default::default())
        };
        let world_view = upload("world", [earth::WORLD_W, earth::WORLD_H], HDR, &halves(earth.world.as_flattened()));
        let imagery_view = upload("imagery", earth.imagery_size, wgpu::TextureFormat::Rgba8UnormSrgb, earth.imagery.as_flattened());
        let pyr_size = earth::PYR_SIZE as u32;
        let pyr_tex = gpu.upload_layers(
            "sentinel-2 pyramid",
            [pyr_size, pyr_size],
            earth::PYR_LEVELS as u32,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            &earth.pyramid.layers,
        );
        let pyr_view = pyr_tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let drape_view = upload("himalaya drape", [earth::DETAIL_N, earth::DETAIL_N], wgpu::TextureFormat::Rgba8UnormSrgb, &earth.drape);
        let detail_view = upload("detail", [earth::DETAIL_N, earth::DETAIL_N], wgpu::TextureFormat::R16Float, &halves(&earth.detail));

        // ---- scene (group 1)
        let scene_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene"),
            entries: &[
                uniform_entry(0, frag_vert, true, view_size),
                uniform_entry(1, frag_vert, false, globals_size),
                texture_entry(2, frag_vert, d2),
                sampler_entry(3, frag_vert, filtering),
                sampler_entry(4, frag_vert, filtering),
                texture_entry(5, frag_vert, d2),
                texture_entry(6, frag_vert, d2),
                uniform_entry(7, frag_vert, false, std::mem::size_of::<PolyU>() as u64),
                storage_entry(8, wgpu::ShaderStages::VERTEX, true),
                storage_entry(9, wgpu::ShaderStages::VERTEX, true),
                texture_entry(10, frag_vert, wgpu::TextureViewDimension::D2Array),
                texture_entry(11, frag_vert, d2),
            ],
        });
        let poly_buf = gpu.empty("poly", wgpu::BufferUsages::UNIFORM, std::mem::size_of::<PolyU>() as u64);
        let part_buf = gpu.empty("particles", wgpu::BufferUsages::STORAGE, u64::from(N_PART * (PART_H + 1)) * 16);
        let sim_buf = gpu.empty("sim", wgpu::BufferUsages::UNIFORM, std::mem::size_of::<SimU>() as u64);
        let sim_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sim"),
            entries: &[
                storage_entry(0, wgpu::ShaderStages::COMPUTE, false),
                uniform_entry(1, wgpu::ShaderStages::COMPUTE, false, std::mem::size_of::<SimU>() as u64),
            ],
        });
        let sim_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sim"),
            layout: &sim_layout,
            entries: &entries(&[part_buf.as_entire_binding(), sim_buf.as_entire_binding()]),
        });
        let sim_mod = lib.module(gpu, "sim");
        let sim_pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("sim"),
            layout: Some(&gpu.layout("sim", &[&sim_layout])),
            module: &sim_mod,
            entry_point: Some("cs_sim"),
            compilation_options: Default::default(),
            cache: None,
        });
        let view_buf = gpu.empty("views", wgpu::BufferUsages::UNIFORM, VIEW_STRIDE * MAX_VIEWS as u64);
        let lin = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let near = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nearest"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let scene_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene"),
            layout: &scene_layout,
            entries: &entries(&[
                dynamic_binding(&view_buf, view_size),
                globals_buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&world_view),
                wgpu::BindingResource::Sampler(&lin),
                wgpu::BindingResource::Sampler(&near),
                wgpu::BindingResource::TextureView(&imagery_view),
                wgpu::BindingResource::TextureView(&detail_view),
                poly_buf.as_entire_binding(),
                part_buf.as_entire_binding(),
                route_buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&pyr_view),
                wgpu::BindingResource::TextureView(&drape_view),
            ]),
        });
        let scene_pl = gpu.layout("scene", &[&scene_layout]);
        let [scene_mod, map_mod, lines_mod, terrain_mod, city_mod, fx_mod] =
            ["scene", "map", "lines", "terrain", "city", "fx"].map(|m| lib.module(gpu, m));

        let tri = wgpu::PrimitiveTopology::TriangleList;
        let lines = wgpu::PrimitiveTopology::LineList;
        let solid = Some((true, wgpu::CompareFunction::LessEqual));
        let glow = Some((false, wgpu::CompareFunction::LessEqual));
        let over = Some((false, wgpu::CompareFunction::Always));
        let alpha = Some(wgpu::BlendState::ALPHA_BLENDING);
        let premul = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let add = additive();
        // The background lets the star sky under it show by its alpha.
        let sky_through = Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::SrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        });
        #[allow(clippy::too_many_arguments)]
        let mk = |label: &'static str,
                  module: &wgpu::ShaderModule,
                  vs: &'static str,
                  fs: &'static str,
                  blend: Option<wgpu::BlendState>,
                  depth: Option<(bool, wgpu::CompareFunction)>,
                  buffers: &[Option<wgpu::VertexBufferLayout>],
                  topology,
                  cull: Option<wgpu::Face>| {
            gpu.pipeline(PipeDesc {
                blend,
                depth,
                buffers,
                topology,
                cull,
                ..PipeDesc::scene(gpu, label, &scene_pl, module, vs, fs)
            })
        };
        let bg_pipe = mk("background", &scene_mod, "vs_full", "fs_bg", sky_through, over, &[], tri, None);
        let map_pipe = mk("map", &map_mod, "vs_map", "fs_map", alpha, solid, &[], tri, Some(wgpu::Face::Back));
        let poly_pipe = mk("poly", &map_mod, "vs_poly", "fs_map", alpha, solid, &[], tri, None);
        let terrain_pipe = mk("terrain", &terrain_mod, "vs_full", "fs_terrain", None, over, &[], tri, None);
        let particle_pipe = mk("particles", &lines_mod, "vs_particle", "fs_line", add, glow, &[], lines, None);
        let arc_pipe = mk("arcs", &lines_mod, "vs_arc", "fs_line", add, glow, &[], lines, None);

        let vertex_buffer = |label: &str, bytes: &[u8]| gpu.buffer(label, wgpu::BufferUsages::VERTEX, bytes, 64);
        let city_buf = vertex_buffer("city", bytemuck::cast_slice(&city.mesh));
        let road_buf = vertex_buffer("roads", bytemuck::cast_slice(&city.roads));
        let hex = HexGrid::new();
        eprintln!("hex grid: {} cells", hex.cells);
        let hex_buf = vertex_buffer("hex grid", bytemuck::cast_slice(&hex.vertices));
        let (city_count, road_count, hex_count) = (city.mesh.len() as u32, city.roads.len() as u32, hex.vertices.len() as u32);
        let city_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<CityVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
        };
        let road_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<RoadVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
        };
        let hex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<HexVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
        };
        let city_pipe = mk("city", &city_mod, "vs_city", "fs_city", None, solid, &[Some(city_layout)], tri, None);
        let road_pipe = mk("roads", &city_mod, "vs_road", "fs_road", add, glow, &[Some(road_layout)], lines, None);
        let hex_pipe = mk("hex grid", &lines_mod, "vs_hex", "fs_hex", None, solid, &[Some(hex_layout)], tri, None);
        let sat_pipe = mk("starlink", &lines_mod, "vs_sat", "fs_sat", add, glow, &[], tri, None);
        let link_pipe = mk("starlink links", &lines_mod, "vs_link", "fs_line", add, glow, &[], lines, None);
        let flight_pipe = mk("flights", &lines_mod, "vs_flight", "fs_line", add, glow, &[], lines, None);
        let cloud_pipe = mk("clouds", &fx_mod, "vs_full", "fs_clouds", premul, over, &[], tri, None);
        let logo_pipe = mk("logo", &fx_mod, "vs_full", "fs_logo", premul, over, &[], tri, None);
        let tunnel_pipe = mk("tunnel", &fx_mod, "vs_full", "fs_tunnel", None, over, &[], tri, None);
        let stars = Stars::new(gpu);
        stars.set(gpu, &SkyU::default());

        Gfx {
            scene_bg,
            stars,
            bg_pipe,
            map_pipe,
            terrain_pipe,
            particle_pipe,
            arc_pipe,
            poly_pipe,
            sim_pipe,
            city_pipe,
            road_pipe,
            hex_pipe,
            sat_pipe,
            link_pipe,
            flight_pipe,
            cloud_pipe,
            logo_pipe,
            tunnel_pipe,
            route_count,
            city_buf,
            road_buf,
            hex_buf,
            city_count,
            road_count,
            hex_count,
            sim_bg,
            sim_buf,
            part_buf,
            fresh: false,
            poly_buf,
            view_buf,
        }
    }

    /// Binds view `i` (the engine's camera at group 0, our look at group
    /// 1) in the depth range `depth`.
    fn bind(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, i: usize, depth: [f32; 2]) {
        views.bind(pass, i, depth);
        pass.set_bind_group(1, &self.scene_bg, &[(i as u64 * VIEW_STRIDE) as u32]);
    }

    /// The star sky and the style's background over it.
    fn background(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, i: usize, depth: [f32; 2]) {
        self.stars.draw(pass, views, i);
        self.bind(pass, views, i, depth);
        pass.set_pipeline(&self.bg_pipe);
        pass.draw(0..3, 0..1);
    }
}

/// The wind particles show in `frame`.
fn windy(frame: &FrameDesc) -> bool {
    frame.looks.iter().any(|(u, kind)| u.terr[0] > 0.0 && *kind == Kind::Map)
}

impl Scene for Gfx {
    type Frame = FrameDesc;

    /// The particles' lives (up to six and a half seconds) settle into
    /// their mix in about three.
    fn warmup(&self) -> f64 {
        3.0
    }

    fn seek(&mut self, _t: f64) {
        self.fresh = true;
    }

    /// Wind particles: step by `dt`; trails take a new point 15 times a
    /// second.
    fn advance(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, views: &Views, frame: &FrameDesc, dt: f32) {
        if !windy(frame) {
            return;
        }
        let t = frame.stage.clock.t;
        let shift = (t * 15.0).floor() != ((t - f64::from(dt)) * 15.0).floor();
        let sim = SimU {
            dt: dt.min(0.05),
            shift: if shift { 1.0 } else { 0.0 },
            count: N_PART as f32,
            unused: 0.0,
        };
        gpu.queue.write_buffer(&self.sim_buf, 0, bytemuck::bytes_of(&sim));
        let mut cp = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("sim"),
            timestamp_writes: None,
        });
        cp.set_pipeline(&self.sim_pipe);
        views.bind_compute(&mut cp, None);
        cp.set_bind_group(1, &self.sim_bg, &[]);
        cp.dispatch_workgroups(N_PART.div_ceil(64), 1, 1);
    }

    fn prepare(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, _views: &Views, frame: &FrameDesc, _size: [u32; 2]) {
        if std::mem::take(&mut self.fresh) {
            enc.clear_buffer(&self.part_buf, 0, None);
        }
        for (i, (u, _)) in frame.looks.iter().enumerate() {
            gpu.queue.write_buffer(&self.view_buf, i as u64 * VIEW_STRIDE, bytemuck::bytes_of(u));
        }
        if let Some(p) = &frame.poly {
            gpu.queue.write_buffer(&self.poly_buf, 0, bytemuck::bytes_of(p));
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, frame: &FrameDesc, _size: [u32; 2]) {
        let n = frame.looks.len().min(views.len());
        for (i, (u, kind)) in frame.looks.iter().take(n).enumerate() {
            // Later views draw in front: each gets a slice of the depth range.
            let depth = [(n - 1 - i) as f32 / n as f32, (n - i) as f32 / n as f32];
            match kind {
                Kind::Map => {
                    self.background(pass, views, i, depth);
                    pass.set_pipeline(&self.map_pipe);
                    let div = (u.misc[3].max(1.0) as u32).clamp(1, 8);
                    pass.draw(0..MAP_VERTICES / (div * div), 0..1);
                    if u.fx2[3] > 0.0 && u.env[0] > 0.0 {
                        pass.set_pipeline(&self.cloud_pipe);
                        pass.draw(0..3, 0..1);
                    }
                    if u.fx2[1] > 0.0 {
                        pass.set_pipeline(&self.flight_pipe);
                        pass.draw(0..self.route_count * FLIGHT_SEG * 2, 0..1);
                    }
                    if u.terr[0] > 0.0 {
                        pass.set_pipeline(&self.particle_pipe);
                        pass.draw(0..PARTICLE_VERTICES, 0..1);
                    }
                    if u.terr[1] > 0.0 {
                        pass.set_pipeline(&self.arc_pipe);
                        pass.draw(0..ARC_VERTICES, 0..1);
                    }
                    if u.fx[0] > 0.0 {
                        pass.set_pipeline(&self.link_pipe);
                        pass.draw(0..SATS * 2, 0..1);
                        pass.set_pipeline(&self.sat_pipe);
                        pass.draw(0..SATS * 6, 0..1);
                    }
                    if u.fx2[2] > 0.0 {
                        pass.set_pipeline(&self.logo_pipe);
                        pass.draw(0..3, 0..1);
                    }
                }
                Kind::Tunnel => {
                    self.bind(pass, views, i, depth);
                    pass.set_pipeline(&self.tunnel_pipe);
                    pass.draw(0..3, 0..1);
                }
                Kind::City | Kind::Streets => {
                    let buildings = if *kind == Kind::City {
                        self.background(pass, views, i, depth);
                        self.city_count
                    } else {
                        self.bind(pass, views, i, depth);
                        self.city_count.saturating_sub(CITY_GROUND)
                    };
                    pass.set_pipeline(&self.city_pipe);
                    pass.set_vertex_buffer(0, self.city_buf.slice(..));
                    pass.draw(0..buildings, 0..1);
                    pass.set_pipeline(&self.road_pipe);
                    pass.set_vertex_buffer(0, self.road_buf.slice(..));
                    pass.draw(0..self.road_count, 0..1);
                }
                Kind::Hex => {
                    self.background(pass, views, i, depth);
                    pass.set_pipeline(&self.map_pipe);
                    pass.draw(0..MAP_VERTICES / 4, 0..1);
                    pass.set_pipeline(&self.hex_pipe);
                    pass.set_vertex_buffer(0, self.hex_buf.slice(..));
                    pass.draw(0..self.hex_count, 0..1);
                }
                Kind::Poly => {
                    self.background(pass, views, i, depth);
                    pass.set_pipeline(&self.poly_pipe);
                    pass.draw(0..POLY_VERTICES, 0..1);
                }
                Kind::Terrain => {
                    self.bind(pass, views, i, depth);
                    pass.set_pipeline(&self.terrain_pipe);
                    pass.draw(0..3, 0..1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// Every module with entry points (one per family of pipelines)
    /// links and validates.
    #[test]
    fn shaders_are_valid() -> Result<(), String> {
        engine::shader::validate(&super::shaders(), &["scene", "map", "lines", "terrain", "city", "fx", "sim"])
    }
}
