//! The GPU side: per city its buildings, streets, trees and lights, and the
//! traffic on them; every frame a shadow map and a mirrored reflection
//! pass per view, then the views in the engine's HDR scene pass (MSAA),
//! which adds the text, bloom and composite. The camera, clock and lens
//! are the engine's view at group 0; the demo's own per-view parameters
//! are group 1, the city's ground mask group 2. The globe between the
//! cities is the engine's Earth layer.

use crate::osm::{City, CityVertex, Instance, MASK, Mesh, RoadVertex};
use crate::sim::Sim;
use bytemuck::{Pod, Zeroable};
use engine::clock::Clock;
use engine::gfx::{
    DEPTH, Frame, Glyph, Gpu, HDR, PostU, Scene, Stage, View, ViewU, Views, additive,
    dynamic_binding, entries, sampler_entry, set_view, texture_entry, uniform_entry,
};
use engine::layers::{Globe, GlobeU};
use engine::shader::Shaders;
use engine::world::Camera;
use glam::{DVec3, Mat4, Vec3};
use std::sync::Arc;

pub const MAX_VIEWS: usize = 4;
/// Uniform slots are this far apart (the engine's view stride).
const STRIDE: u64 = engine::gfx::VIEW_STRIDE;
const MAX_AGENTS: usize = 16_384;
pub const SHADOW_N: u32 = 3072;
/// Vertices per instance of each instanced shape (kept in step with the shaders).
const AGENT_VERTS: u32 = 72;
const TREE_VERTS: u32 = 78;
const GLOW_VERTS: u32 = 12;

/// A view's own parameters (group 1, `V` in the shaders).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct LookU {
    pub light_vp: [[f32; 4]; 4],
    /// Unit vector to the Sun, its strength: each view's own (the four
    /// cities at once stand at four hours; the stage has one Sun).
    pub sun: [f32; 4],
    /// Night 0..1 (windows and street lights), fog density, wetness, exposure.
    pub sky: [f32; 4],
    /// Data view (0 none, 1 heights, 2 isochrone, 3 x-ray), its mix, isochrone minutes shown, cloud cover.
    pub data: [f32; 4],
    /// Half the city's side (m), kick envelope, unused, shadow layer.
    pub city: [f32; 4],
    /// Logo rise, mirror pass (1), city index, lead envelope.
    pub fx: [f32; 4],
    /// Globe: arc from (lat, lon) to (lat, lon), radians.
    pub arc: [f32; 4],
    /// Globe: arc progress, unused, unused, city markers shown.
    pub globe: [f32; 4],
    /// The city's untagged wall colour, window bay width (m).
    pub wall: [f32; 4],
    /// The city's untagged roof colour, unused.
    pub roof: [f32; 4],
    /// Street light colour, the Eiffel Tower's sparkle.
    pub lamp: [f32; 4],
    /// Street lights on 0..1, no ground past the mapped square (1: a
    /// layer over another world).
    pub misc: [f32; 4],
}

impl Default for LookU {
    fn default() -> LookU {
        LookU {
            light_vp: Mat4::IDENTITY.to_cols_array_2d(),
            sun: [0.0, 1.0, 0.0, 1.0],
            sky: [0.0, 0.0, 0.0, 1.0],
            data: [0.0; 4],
            city: [1000.0, 0.0, 0.0, 0.0],
            fx: [0.0; 4],
            arc: [0.0; 4],
            globe: [0.0; 4],
            wall: [0.5, 0.5, 0.5, 3.2],
            roof: [0.3, 0.3, 0.3, 0.0],
            lamp: [1.0, 0.8, 0.5, 0.0],
            misc: [0.0; 4],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Rose {
    /// Centre x, y (pixels), radius (pixels), alpha.
    pub at: [f32; 4],
    /// Colour, growth 0..1.
    pub colour: [f32; 4],
    pub bins: [[f32; 4]; 9],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct OverlayU {
    pub roses: [Rose; 4],
    /// Screen size (pixels), rose count, unused.
    pub res: [f32; 4],
}

impl Default for OverlayU {
    fn default() -> OverlayU {
        OverlayU::zeroed()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A city by index (4 is the logo's).
    City(usize),
    Globe,
}

/// One view as the timeline makes it: the camera, where on the frame,
/// what it shows and how.
pub struct ViewDesc {
    pub camera: Camera,
    /// x, y, w, h as fractions of the frame.
    pub rect: [f32; 4],
    pub kind: Kind,
    pub u: LookU,
}

pub struct FrameDesc {
    stage: Stage,
    /// What each of the stage's views shows, and how.
    looks: Vec<(Kind, LookU)>,
    pub glyphs: Vec<Glyph>,
    pub post: PostU,
    pub overlay: OverlayU,
}

impl FrameDesc {
    /// The frame of `views` at `clock`; the stage's Sun is the first view's.
    pub fn new(
        clock: Clock,
        views: Vec<ViewDesc>,
        glyphs: Vec<Glyph>,
        post: PostU,
        overlay: OverlayU,
    ) -> FrameDesc {
        let sun = views.first().map_or((DVec3::Y, 0.0), |v| {
            let [x, y, z, strength] = v.u.sun;
            (
                Stage::sun_from(v.camera.space, DVec3::new(x.into(), y.into(), z.into())),
                strength,
            )
        });
        let (views, looks): (Vec<View>, Vec<(Kind, LookU)>) = views
            .into_iter()
            .take(MAX_VIEWS)
            .map(|v| {
                (
                    View {
                        camera: v.camera,
                        rect: v.rect,
                    },
                    (v.kind, v.u),
                )
            })
            .unzip();
        FrameDesc {
            stage: Stage { clock, sun, views },
            looks,
            glyphs,
            post,
            overlay,
        }
    }

    /// Each view's rectangle, camera, kind and parameters.
    fn views(&self) -> impl Iterator<Item = (usize, &View, Kind, &LookU)> {
        self.stage
            .views
            .iter()
            .zip(&self.looks)
            .enumerate()
            .map(|(i, (v, (k, u)))| (i, v, *k, u))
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

/// The GPU copy of one city.
struct CityGpu {
    mesh: wgpu::Buffer,
    mesh_idx: wgpu::Buffer,
    mesh_n: u32,
    roads: wgpu::Buffer,
    road_idx: wgpu::Buffer,
    road_n: u32,
    trees: wgpu::Buffer,
    tree_n: u32,
    lamps: wgpu::Buffer,
    lamp_n: u32,
    group: wgpu::BindGroup,
}

/// The reflection targets and the bind group reading them, for one size.
struct Own {
    size: [u32; 2],
    refl: wgpu::TextureView,
    refl_depth: wgpu::TextureView,
    refl_size: [u32; 2],
    main_bg: wgpu::BindGroup,
}

struct Pipes {
    sky: wgpu::RenderPipeline,
    /// Depth only, so the costly shading runs once per pixel.
    city_pre: wgpu::RenderPipeline,
    city: wgpu::RenderPipeline,
    ground: wgpu::RenderPipeline,
    road: wgpu::RenderPipeline,
    tree: wgpu::RenderPipeline,
    agent: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    xray: wgpu::RenderPipeline,
}

/// The cities' traffic: each city's moves on only while it is on screen
/// (by the clock's steps); after a seek it starts again from the state it
/// settled into at load.
struct Traffic {
    cities: Arc<[City]>,
    settled: Vec<Sim>,
    sims: Vec<Sim>,
    /// The instances of the frame's views, and how many each has.
    scratch: Vec<Instance>,
    counts: [u32; MAX_VIEWS],
}

pub struct Gfx {
    frame_layout: wgpu::BindGroupLayout,
    main: Pipes,
    refl: Pipes,
    shadow_city: wgpu::RenderPipeline,
    shadow_tree: wgpu::RenderPipeline,
    overlay_pipe: wgpu::RenderPipeline,
    stars_pipe: wgpu::RenderPipeline,
    route_pipe: wgpu::RenderPipeline,
    globe: Globe,
    cities: Vec<CityGpu>,
    /// Group 1: two slots per view, as drawn and mirrored.
    look_buf: wgpu::Buffer,
    /// Group 0 for the demo's own passes: two slots per view, the mirrored
    /// camera and the Sun's.
    aux_buf: wgpu::Buffer,
    aux_bg: wgpu::BindGroup,
    overlay_buf: wgpu::Buffer,
    agent_bufs: Vec<wgpu::Buffer>,
    _shadow_tex: wgpu::Texture,
    shadow_layers: Vec<wgpu::TextureView>,
    shadow_view: wgpu::TextureView,
    _dummy_shadow: wgpu::TextureView,
    _dummy_hdr: wgpu::TextureView,
    lin: wgpu::Sampler,
    cmp: wgpu::Sampler,
    refl_bg: wgpu::BindGroup,
    shadow_bg: wgpu::BindGroup,
    own: Option<Own>,
    traffic: Traffic,
}

const COMMON: &str = include_str!("shaders/common.wgsl");
const SKY: &str = include_str!("shaders/sky.wgsl");
const CITY: &str = include_str!("shaders/city.wgsl");
const GLOBE: &str = include_str!("shaders/globe.wgsl");

/// The demo's shader modules: `sky`, `city` and `globe` hold the entry
/// points, `common` what they share.
pub fn shaders() -> Shaders {
    Shaders::new()
        .with("common", COMMON)
        .with("sky", SKY)
        .with("city", CITY)
        .with("globe", GLOBE)
}

/// How the Earth looks between the cities: no clouds (the flights see the
/// ground), the night side's lights strong, a thin blue limb.
const EARTH: GlobeU = GlobeU {
    centre: [0.0, 0.0, 0.0, 1.0],
    to_planet: [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ],
    look: [1.05, 2.2, 0.0, 1.0],
    look2: [2.5, 0.0, 0.025, 0.0],
    sky: [0.25, 0.5, 1.2, 1.0],
};

/// A render pipeline of the demo's own: like the engine's, with alpha to
/// coverage (the iron lattice), a colour mask (the depth pre-pass) and no
/// colour target at all (the shadow maps).
struct PipeDesc<'a> {
    label: &'a str,
    layout: &'a wgpu::PipelineLayout,
    module: &'a wgpu::ShaderModule,
    vs: &'a str,
    fs: &'a str,
    format: Option<wgpu::TextureFormat>,
    blend: Option<wgpu::BlendState>,
    depth: (bool, wgpu::CompareFunction),
    samples: u32,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    a2c: bool,
    bias: wgpu::DepthBiasState,
    mask: wgpu::ColorWrites,
}

impl<'a> PipeDesc<'a> {
    /// `vs` and `fs` into the HDR scene: depth untested and unwritten, no
    /// blending, no vertex buffers.
    fn new(
        label: &'a str,
        layout: &'a wgpu::PipelineLayout,
        module: &'a wgpu::ShaderModule,
        vs: &'a str,
        fs: &'a str,
        samples: u32,
    ) -> PipeDesc<'a> {
        PipeDesc {
            label,
            layout,
            module,
            vs,
            fs,
            format: Some(HDR),
            blend: None,
            depth: (false, wgpu::CompareFunction::Always),
            samples,
            buffers: &[],
            a2c: false,
            bias: wgpu::DepthBiasState::default(),
            mask: wgpu::ColorWrites::ALL,
        }
    }
}

fn pipeline(device: &wgpu::Device, d: PipeDesc) -> wgpu::RenderPipeline {
    let targets = [d.format.map(|format| wgpu::ColorTargetState {
        format,
        blend: d.blend,
        write_mask: d.mask,
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(d.label),
        layout: Some(d.layout),
        vertex: wgpu::VertexState {
            module: d.module,
            entry_point: Some(d.vs),
            buffers: d.buffers,
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: d.module,
            entry_point: Some(d.fs),
            targets: if d.format.is_some() { &targets } else { &[] },
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: None,
            topology: wgpu::PrimitiveTopology::TriangleList,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(d.depth.0),
            depth_compare: Some(d.depth.1),
            stencil: Default::default(),
            bias: d.bias,
        }),
        multisample: wgpu::MultisampleState {
            count: d.samples,
            alpha_to_coverage_enabled: d.a2c && d.samples > 1,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

/// The uniform slot of view `i`'s variant `k` (0 as drawn, 1 mirrored or the Sun's).
fn slot(i: usize, k: usize) -> u32 {
    ((i * 2 + k) as u64 * STRIDE) as u32
}

impl Gfx {
    pub fn new(gpu: &Gpu, cities: Arc<[City]>, logo: &Mesh) -> Result<Gfx, String> {
        let (device, samples) = (&gpu.device, gpu.samples);
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let look_size = std::mem::size_of::<LookU>() as u64;
        let overlay_size = std::mem::size_of::<OverlayU>() as u64;
        let slots = STRIDE * (MAX_VIEWS * 2) as u64;

        // ---- textures shared by every view
        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow maps"),
            size: wgpu::Extent3d {
                width: SHADOW_N,
                height: SHADOW_N,
                depth_or_array_layers: MAX_VIEWS as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let shadow_layers = (0..MAX_VIEWS as u32)
            .map(|i| {
                shadow_tex.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: i,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let dummy_shadow = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("no shadow"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: MAX_VIEWS as u32,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            });
        let dummy_hdr = gpu
            .texture(
                "no reflection",
                [1, 1],
                HDR,
                1,
                wgpu::TextureUsages::TEXTURE_BINDING,
            )
            .create_view(&Default::default());
        let lin = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let cmp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        // ---- layouts and uniforms
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[
                uniform_entry(0, vf, true, look_size),
                sampler_entry(1, vf, wgpu::SamplerBindingType::Filtering),
                sampler_entry(2, vf, wgpu::SamplerBindingType::Comparison),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: vf,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                texture_entry(4, vf, wgpu::TextureViewDimension::D2),
                uniform_entry(5, vf, false, overlay_size),
            ],
        });
        let city_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("city"),
            entries: &[texture_entry(0, vf, wgpu::TextureViewDimension::D2)],
        });
        let uniform = wgpu::BufferUsages::UNIFORM;
        let look_buf = gpu.empty("looks", uniform, slots);
        let aux_buf = gpu.empty("mirror and sun views", uniform, slots);
        let aux_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mirror and sun views"),
            layout: &gpu.view_layout,
            entries: &entries(&[dynamic_binding(
                &aux_buf,
                std::mem::size_of::<ViewU>() as u64,
            )]),
        });
        let overlay_buf = gpu.empty("overlay", uniform, overlay_size);
        let refl_bg = frame_group(
            gpu,
            &frame_layout,
            &look_buf,
            &lin,
            &cmp,
            &shadow_view,
            &dummy_hdr,
            &overlay_buf,
        );
        let shadow_bg = frame_group(
            gpu,
            &frame_layout,
            &look_buf,
            &lin,
            &cmp,
            &dummy_shadow,
            &dummy_hdr,
            &overlay_buf,
        );

        // ---- cities
        let vtx = wgpu::BufferUsages::VERTEX;
        let index = wgpu::BufferUsages::INDEX;
        let blank_mask = vec![0u8; 4 * 4 * 4];
        let gpu_cities = cities
            .iter()
            .map(Some)
            .chain([None])
            .map(|c| {
                let (mesh, mask, n): (&Mesh, &[u8], u32) = match c {
                    Some(c) => (&c.mesh, &c.mask, MASK as u32),
                    None => (logo, &blank_mask, 4),
                };
                let mask_view = gpu
                    .upload("ground mask", [n, n], wgpu::TextureFormat::Rgba8Unorm, mask)
                    .create_view(&Default::default());
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("city"),
                    layout: &city_layout,
                    entries: &entries(&[wgpu::BindingResource::TextureView(&mask_view)]),
                });
                let (roads, road_idx, trees, lamps): (
                    &[RoadVertex],
                    &[u32],
                    &[Instance],
                    &[Instance],
                ) = match c {
                    Some(c) => (&c.roads, &c.road_idx, &c.trees, &c.lamps),
                    None => (&[], &[], &[], &[]),
                };
                CityGpu {
                    mesh: gpu.buffer("buildings", vtx, bytemuck::cast_slice(&mesh.verts), 64),
                    mesh_idx: gpu.buffer(
                        "building indices",
                        index,
                        bytemuck::cast_slice(&mesh.idx),
                        64,
                    ),
                    mesh_n: mesh.idx.len() as u32,
                    roads: gpu.buffer("roads", vtx, bytemuck::cast_slice(roads), 64),
                    road_idx: gpu.buffer("road indices", index, bytemuck::cast_slice(road_idx), 64),
                    road_n: road_idx.len() as u32,
                    trees: gpu.buffer("trees", vtx, bytemuck::cast_slice(trees), 64),
                    tree_n: trees.len() as u32,
                    lamps: gpu.buffer("lamps", vtx, bytemuck::cast_slice(lamps), 64),
                    lamp_n: lamps.len() as u32,
                    group,
                }
            })
            .collect();
        let agent_bufs = (0..MAX_VIEWS)
            .map(|_| {
                gpu.empty(
                    "agents",
                    vtx,
                    (MAX_AGENTS * std::mem::size_of::<Instance>()) as u64,
                )
            })
            .collect();

        // ---- pipelines
        let scene_pl = gpu.layout("scene", &[&frame_layout, &city_layout]);
        let shaders = shaders();
        let sky_mod = shaders.module(gpu, "sky");
        let city_mod = shaders.module(gpu, "city");
        let globe_mod = shaders.module(gpu, "globe");
        let city_vl = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<CityVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4],
        };
        let road_vl = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<RoadVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
        };
        let inst_vl = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Instance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
        };
        let rev = wgpu::CompareFunction::GreaterEqual;
        let over = (false, wgpu::CompareFunction::Always);
        let pl = &scene_pl;
        let make_pipes = |samples: u32| {
            let solid = (true, rev);
            let glow = (false, rev);
            let city = [Some(city_vl.clone())];
            let road = [Some(road_vl.clone())];
            let inst = [Some(inst_vl.clone())];
            let mk = |label: &str,
                      vs: &str,
                      fs: &str,
                      buffers: &[Option<wgpu::VertexBufferLayout>],
                      depth,
                      blend,
                      a2c| {
                pipeline(
                    device,
                    PipeDesc {
                        buffers,
                        depth,
                        blend,
                        a2c,
                        ..PipeDesc::new(label, pl, &city_mod, vs, fs, samples)
                    },
                )
            };
            Pipes {
                sky: pipeline(
                    device,
                    PipeDesc::new("sky", pl, &sky_mod, "vs_sky", "fs_sky", samples),
                ),
                city_pre: pipeline(
                    device,
                    PipeDesc {
                        buffers: &city,
                        depth: solid,
                        mask: wgpu::ColorWrites::empty(),
                        ..PipeDesc::new(
                            "building depth",
                            pl,
                            &city_mod,
                            "vs_city",
                            "fs_city_pre",
                            samples,
                        )
                    },
                ),
                city: mk("buildings", "vs_city", "fs_city", &city, glow, None, true),
                ground: mk("ground", "vs_ground", "fs_ground", &[], solid, None, false),
                road: mk("roads", "vs_road", "fs_road", &road, solid, None, false),
                tree: mk("trees", "vs_tree", "fs_tree", &inst, solid, None, false),
                agent: mk("agents", "vs_agent", "fs_agent", &inst, solid, None, false),
                glow: mk("glow", "vs_glow", "fs_glow", &inst, glow, additive(), false),
                xray: mk(
                    "x-ray",
                    "vs_road",
                    "fs_xray",
                    &road,
                    over,
                    additive(),
                    false,
                ),
            }
        };
        let main = make_pipes(samples);
        let refl = make_pipes(1);
        let shadow_bias = wgpu::DepthBiasState {
            constant: 2,
            slope_scale: 2.5,
            clamp: 0.0,
        };
        let shadow_pipe =
            |label: &str, vs: &str, fs: &str, buffers: &[Option<wgpu::VertexBufferLayout>]| {
                pipeline(
                    device,
                    PipeDesc {
                        format: None,
                        depth: (true, wgpu::CompareFunction::LessEqual),
                        buffers,
                        bias: shadow_bias,
                        ..PipeDesc::new(label, pl, &city_mod, vs, fs, 1)
                    },
                )
            };
        let shadow_city = shadow_pipe(
            "shadow buildings",
            "vs_city",
            "fs_city_shadow",
            &[Some(city_vl.clone())],
        );
        let shadow_tree = shadow_pipe(
            "shadow trees",
            "vs_tree",
            "fs_shadow",
            &[Some(inst_vl.clone())],
        );
        let overlay_pipe = pipeline(
            device,
            PipeDesc {
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                ..PipeDesc::new(
                    "overlay",
                    pl,
                    &city_mod,
                    "vs_overlay",
                    "fs_overlay",
                    samples,
                )
            },
        );
        let stars_pipe = pipeline(
            device,
            PipeDesc::new("stars", pl, &globe_mod, "vs_globe", "fs_stars", samples),
        );
        let route_pipe = pipeline(
            device,
            PipeDesc {
                blend: additive(),
                ..PipeDesc::new("route", pl, &globe_mod, "vs_globe", "fs_route", samples)
            },
        );
        let globe = Globe::earth(gpu, 3840, true)?;
        globe.set(gpu, &EARTH);
        let settled: Vec<Sim> = cities.iter().map(|c| Sim::new(c, 0.0)).collect();

        Ok(Gfx {
            frame_layout,
            main,
            refl,
            shadow_city,
            shadow_tree,
            overlay_pipe,
            stars_pipe,
            route_pipe,
            globe,
            cities: gpu_cities,
            look_buf,
            aux_buf,
            aux_bg,
            overlay_buf,
            agent_bufs,
            _shadow_tex: shadow_tex,
            shadow_layers,
            shadow_view,
            _dummy_shadow: dummy_shadow,
            _dummy_hdr: dummy_hdr,
            lin,
            cmp,
            refl_bg,
            shadow_bg,
            own: None,
            traffic: Traffic {
                cities,
                sims: settled.clone(),
                settled,
                scratch: Vec::new(),
                counts: [0; MAX_VIEWS],
            },
        })
    }

    fn make_own(&self, gpu: &Gpu, size: [u32; 2]) -> Own {
        let att = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let tex = wgpu::TextureUsages::TEXTURE_BINDING;
        let refl_size = [(size[0] / 2).max(1), (size[1] / 2).max(1)];
        let refl = gpu
            .texture("reflection", refl_size, HDR, 1, att | tex)
            .create_view(&Default::default());
        let refl_depth = gpu
            .texture("reflection depth", refl_size, DEPTH, 1, att)
            .create_view(&Default::default());
        let main_bg = frame_group(
            gpu,
            &self.frame_layout,
            &self.look_buf,
            &self.lin,
            &self.cmp,
            &self.shadow_view,
            &refl,
            &self.overlay_buf,
        );
        Own {
            size,
            refl,
            refl_depth,
            refl_size,
            main_bg,
        }
    }

    /// Draws a city view's contents with `pipes` (the main or the mirrored pass).
    fn draw_city(
        &self,
        pass: &mut wgpu::RenderPass,
        pipes: &Pipes,
        c: &CityGpu,
        agents: Option<(&wgpu::Buffer, u32)>,
        mirror: bool,
        u: &LookU,
    ) {
        pass.set_bind_group(2, &c.group, &[]);
        pass.set_pipeline(&pipes.sky);
        pass.draw(0..3, 0..1);
        if c.mesh_n > 0 {
            pass.set_pipeline(&pipes.city_pre);
            pass.set_vertex_buffer(0, c.mesh.slice(..));
            pass.set_index_buffer(c.mesh_idx.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..c.mesh_n, 0, 0..1);
        }

        if !mirror {
            pass.set_pipeline(&pipes.ground);
            pass.draw(0..6, 0..1);
            if c.road_n > 0 {
                pass.set_pipeline(&pipes.road);
                pass.set_vertex_buffer(0, c.roads.slice(..));
                pass.set_index_buffer(c.road_idx.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..c.road_n, 0, 0..1);
            }
        }
        if c.mesh_n > 0 {
            pass.set_pipeline(&pipes.city);
            pass.set_vertex_buffer(0, c.mesh.slice(..));
            pass.set_index_buffer(c.mesh_idx.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..c.mesh_n, 0, 0..1);
        }
        // Trees stay out of the mirror: small there, and costly in Paris.
        if c.tree_n > 0 && !mirror {
            pass.set_pipeline(&pipes.tree);
            pass.set_vertex_buffer(0, c.trees.slice(..));
            pass.draw(0..TREE_VERTS, 0..c.tree_n);
        }
        if let Some((buf, n)) = agents.filter(|a| a.1 > 0) {
            if !mirror {
                pass.set_pipeline(&pipes.agent);
                pass.set_vertex_buffer(0, buf.slice(..));
                pass.draw(0..AGENT_VERTS, 0..n);
            }
            if u.misc[0] > 0.01 || u.data[0] == 3.0 {
                pass.set_pipeline(&pipes.glow);
                pass.set_vertex_buffer(0, buf.slice(..));
                pass.draw(0..GLOW_VERTS, 0..n);
            }
        }
        if c.lamp_n > 0 && u.misc[0] > 0.01 {
            pass.set_pipeline(&pipes.glow);
            pass.set_vertex_buffer(0, c.lamps.slice(..));
            pass.draw(0..GLOW_VERTS, 0..c.lamp_n);
        }
        if !mirror && u.data[0] == 3.0 && u.data[1] > 0.0 && c.road_n > 0 {
            pass.set_pipeline(&pipes.xray);
            pass.set_vertex_buffer(0, c.roads.slice(..));
            pass.set_index_buffer(c.road_idx.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..c.road_n, 0, 0..1);
        }
    }

    /// The traffic of view `i`, as drawn this frame.
    fn agents(&self, i: usize) -> Option<(&wgpu::Buffer, u32)> {
        Some((
            self.agent_bufs.get(i)?,
            self.traffic.counts.get(i).copied().unwrap_or(0),
        ))
    }
}

/// The demo's group 1 over `look` (at a dynamic offset), reading `shadow`
/// and the reflection `refl`.
#[allow(clippy::too_many_arguments)]
fn frame_group(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    look: &wgpu::Buffer,
    lin: &wgpu::Sampler,
    cmp: &wgpu::Sampler,
    shadow: &wgpu::TextureView,
    refl: &wgpu::TextureView,
    overlay: &wgpu::Buffer,
) -> wgpu::BindGroup {
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("frame"),
        layout,
        entries: &entries(&[
            dynamic_binding(look, std::mem::size_of::<LookU>() as u64),
            wgpu::BindingResource::Sampler(lin),
            wgpu::BindingResource::Sampler(cmp),
            wgpu::BindingResource::TextureView(shadow),
            wgpu::BindingResource::TextureView(refl),
            overlay.as_entire_binding(),
        ]),
    })
}

impl Scene for Gfx {
    type Frame = FrameDesc;

    /// The traffic restarts settled (a minute of it ran at load, in
    /// [`Sim::new`]): no frames of warm-up are needed.
    fn warmup(&self) -> f64 {
        0.0
    }

    fn seek(&mut self, t: f64) {
        self.traffic.sims = self
            .traffic
            .settled
            .iter()
            .map(|s| s.restarted(t))
            .collect();
    }

    /// The traffic of the cities on screen moves on.
    fn advance(
        &mut self,
        _gpu: &Gpu,
        _enc: &mut wgpu::CommandEncoder,
        _views: &Views,
        frame: &FrameDesc,
        dt: f32,
    ) {
        let mut shown: Vec<usize> = frame
            .looks
            .iter()
            .filter_map(|l| {
                if let Kind::City(c) = l.0 {
                    Some(c)
                } else {
                    None
                }
            })
            .collect();
        shown.sort_unstable();
        shown.dedup();
        for c in shown {
            if let (Some(sim), Some(city)) =
                (self.traffic.sims.get_mut(c), self.traffic.cities.get(c))
            {
                sim.advance(city, dt);
            }
        }
    }

    /// The views' own uniforms (each also mirrored), the mirrored and the
    /// Sun's cameras, the traffic and the overlay; then a shadow map per
    /// lit city view and the mirrored reflection pass.
    fn prepare(
        &mut self,
        gpu: &Gpu,
        enc: &mut wgpu::CommandEncoder,
        _views: &Views,
        frame: &FrameDesc,
        size: [u32; 2],
    ) {
        let mirror_m = Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
        let t = frame.stage.clock.t;
        for (i, v, kind, u) in frame.views() {
            let mut u = *u;
            u.city[3] = i as f32;
            gpu.queue.write_buffer(
                &self.look_buf,
                u64::from(slot(i, 0)),
                bytemuck::bytes_of(&u),
            );
            let mut m = u;
            m.fx[1] = 1.0;
            gpu.queue.write_buffer(
                &self.look_buf,
                u64::from(slot(i, 1)),
                bytemuck::bytes_of(&m),
            );
            // The camera mirrored in the ground, and the Sun's.
            let [_, _, w, h] = engine::gfx::view_rect(v.rect, size);
            let drawn = ViewU::new(&frame.stage, Some(&v.camera), [w, h]);
            let vp = Mat4::from_cols_array_2d(&drawn.view_proj) * mirror_m;
            let mut mirrored = drawn;
            mirrored.view_proj = vp.to_cols_array_2d();
            mirrored.inv_view_proj = vp.inverse().to_cols_array_2d();
            mirrored.eye[1] = -drawn.eye[1];
            gpu.queue.write_buffer(
                &self.aux_buf,
                u64::from(slot(i, 0)),
                bytemuck::bytes_of(&mirrored),
            );
            let light = Mat4::from_cols_array_2d(&u.light_vp);
            let mut sun = drawn;
            sun.view_proj = u.light_vp;
            sun.inv_view_proj = light.inverse().to_cols_array_2d();
            gpu.queue.write_buffer(
                &self.aux_buf,
                u64::from(slot(i, 1)),
                bytemuck::bytes_of(&sun),
            );
            // The traffic.
            let traffic = &mut self.traffic;
            traffic.scratch.clear();
            if let Kind::City(c) = kind
                && let (Some(sim), Some(city)) = (traffic.sims.get(c), traffic.cities.get(c))
            {
                sim.instances(city, t, &mut traffic.scratch);
            }
            let k = traffic.scratch.len().min(MAX_AGENTS);
            if let (Some(buf), Some(n), Some(list)) = (
                self.agent_bufs.get(i),
                traffic.counts.get_mut(i),
                traffic.scratch.get(..k),
            ) {
                if k > 0 {
                    gpu.queue.write_buffer(buf, 0, bytemuck::cast_slice(list));
                }
                *n = k as u32;
            }
        }
        let mut overlay = frame.overlay;
        overlay.res[0] = size[0] as f32;
        overlay.res[1] = size[1] as f32;
        gpu.queue
            .write_buffer(&self.overlay_buf, 0, bytemuck::bytes_of(&overlay));
        if self.own.as_ref().is_none_or(|o| o.size != size) {
            self.own = Some(self.make_own(gpu, size));
        }
        let Some(own) = self.own.as_ref() else {
            return;
        };

        // Shadows: one layer per view.
        for (i, _, kind, u) in frame.views() {
            let Kind::City(ci) = kind else { continue };
            let (Some(c), Some(layer)) = (self.cities.get(ci), self.shadow_layers.get(i)) else {
                continue;
            };
            if u.sun[3] <= 0.001 {
                continue;
            }
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: layer,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.aux_bg, &[slot(i, 1)]);
            pass.set_bind_group(1, &self.shadow_bg, &[slot(i, 0)]);
            pass.set_bind_group(2, &c.group, &[]);
            if c.mesh_n > 0 {
                pass.set_pipeline(&self.shadow_city);
                pass.set_vertex_buffer(0, c.mesh.slice(..));
                pass.set_index_buffer(c.mesh_idx.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..c.mesh_n, 0, 0..1);
            }
            if c.tree_n > 0 {
                pass.set_pipeline(&self.shadow_tree);
                pass.set_vertex_buffer(0, c.trees.slice(..));
                pass.draw(0..TREE_VERTS, 0..c.tree_n);
            }
        }
        // Reflections: the city mirrored in the ground plane, half size.
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("reflection"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &own.refl,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &own.refl_depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        for (i, v, kind, u) in frame.views() {
            let Kind::City(ci) = kind else { continue };
            let Some(c) = self.cities.get(ci) else {
                continue;
            };
            // Views a quarter of the screen or smaller go without (their
            // water shows the sky's colour only).
            if v.rect[2] * v.rect[3] < 0.3 {
                continue;
            }
            set_view(&mut pass, v.rect, own.refl_size, [0.0, 1.0]);
            pass.set_bind_group(0, &self.aux_bg, &[slot(i, 0)]);
            pass.set_bind_group(1, &self.refl_bg, &[slot(i, 1)]);
            self.draw_city(&mut pass, &self.refl, c, self.agents(i), true, u);
        }
    }

    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        views: &Views,
        frame: &FrameDesc,
        _size: [u32; 2],
    ) {
        let Some(own) = self.own.as_ref() else {
            return;
        };
        let Some(first) = self.cities.first() else {
            return;
        };
        for (i, _, kind, u) in frame.views() {
            views.bind(pass, i, [0.0, 1.0]);
            pass.set_bind_group(1, &own.main_bg, &[slot(i, 0)]);
            match kind {
                Kind::Globe => {
                    pass.set_bind_group(2, &first.group, &[]);
                    pass.set_pipeline(&self.stars_pipe);
                    pass.draw(0..3, 0..1);
                    self.globe.draw(pass, views, i);
                    pass.set_bind_group(1, &own.main_bg, &[slot(i, 0)]);
                    pass.set_pipeline(&self.route_pipe);
                    pass.draw(0..3, 0..1);
                }
                Kind::City(ci) => {
                    let Some(c) = self.cities.get(ci) else {
                        continue;
                    };
                    self.draw_city(pass, &self.main, c, self.agents(i), false, u);
                }
            }
        }
        if frame.overlay.res[2] > 0.0 {
            views.bind_frame(pass);
            pass.set_bind_group(1, &own.main_bg, &[slot(0, 0)]);
            pass.set_bind_group(2, &first.group, &[]);
            pass.set_pipeline(&self.overlay_pipe);
            pass.draw(0..3, 0..1);
        }
    }
}

/// The light's view-projection for a shadow map covering a square of
/// `radius` metres around `focus`, seen from the Sun.
pub fn light_matrix(sun: Vec3, focus: Vec3, radius: f32) -> Mat4 {
    let sun = if sun.y < 0.05 {
        Vec3::new(sun.x, 0.05, sun.z).normalize()
    } else {
        sun
    };
    let eye = focus + sun * 3000.0;
    let up = if sun.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    let view = glam::camera::rh::view::look_at_mat4(eye, focus, up);
    let proj = glam::camera::rh::proj::directx::orthographic(
        -radius, radius, -radius, radius, 10.0, 6000.0,
    );
    proj * view
}

#[cfg(test)]
mod tests {
    /// Every module with entry points links and validates.
    #[test]
    fn shaders_are_valid() {
        assert_eq!(
            engine::shader::validate(&super::shaders(), &["sky", "city", "globe"]),
            Ok(())
        );
    }
}
