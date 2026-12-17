//! eyrie on the GPU. The game describes a frame as a [`Shot`] (camera,
//! light, the land it flies over, lists of lit triangles and lines, the
//! murmuration, the cumulus); [`Gfx`] draws it with wgpu:
//!
//! 1. a sun shadow map around the player (land and birds);
//! 2. the land (a geometry clipmap over baked height maps), the sea, the
//!    lists and the sky into an HDR target;
//! 3. the cumulus, raymarched up to the depth the scene left;
//! 4. bloom, then the finish: speed blur, exposure, a filmic curve, cloud
//!    whiteout, vignette, and the game's 2D layer (menus, HUD) on top.

mod bake;

pub use bake::Land;

use crate::sets::eyrie::bare::{self, Cam, V3, v3};
use bytemuck::{Pod, Zeroable};
use gpu::wgpu;
use gpu::Gpu;
use std::sync::Arc;
use wgpu::util::DeviceExt;

/// A vertex of the lists: a world position and an sRGB colour (0..255) with
/// alpha 0..1.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, Default)]
pub struct Vert {
    pub pos: [f32; 3],
    pub color: [f32; 4],
}

impl Vert {
    pub fn new(p: V3, c: (f32, f32, f32), a: f32) -> Vert {
        Vert {
            pos: [p.x, p.y, p.z],
            color: [c.0, c.1, c.2, a],
        }
    }
}

/// The light of a frame in the GPU's terms (linear colours).
#[derive(Clone, Copy, Default)]
pub struct Lighting {
    pub sun: [f32; 3],
    pub day: f32,
    pub sun_col: [f32; 3],
    pub ambient: [f32; 3],
    pub haze: [f32; 3],
    pub zenith: [f32; 3],
    pub horizon: [f32; 3],
    pub sea_deep: [f32; 3],
    pub sea_shallow: [f32; 3],
    pub rock: [f32; 3],
    pub sand: [f32; 3],
    /// How much snow the season lays on high ground, 0..1.
    pub snow: f32,
}

/// Everything one frame draws. Built by the game on the CPU, drawn by [`Gfx`].
#[derive(Default)]
pub struct Shot {
    pub cam: Option<Cam>,
    pub light: Lighting,
    pub t: f32,
    /// Overall brightness (the intro rises out of the dark).
    pub exposure: f32,
    pub tris: Vec<Vert>,
    /// Lines (pairs of vertices) drawn solid.
    pub ink: Vec<Vert>,
    /// Lines added as light; their colour is light, faded linearly
    /// (0..255 per channel is 0..1 of the light).
    pub glow: Vec<Vert>,
    /// The murmuration: position and size in metres.
    pub dots: Vec<[f32; 4]>,
    /// Soft coloured puffs (spray, dust): position, size in metres, and a
    /// linear colour with its opacity.
    pub sprites: Vec<[f32; 8]>,
    /// The cumulus, heap by heap: a bounding sphere then `HEAP - 1` puffs,
    /// each a centre and radius.
    pub puffs: Vec<[f32; 4]>,
    /// Cloud cover over the valley in the cloud base's plane,
    /// `COVER` x `COVER` bytes (empty: none).
    pub cover: Vec<u8>,
    pub cloud_base: f32,
    pub wind: [f32; 2],
    /// Radial blur strength and its centre (0..1 of the frame).
    pub blur: f32,
    pub blur_at: [f32; 2],
    /// 0..1: inside a cloud.
    pub inside: f32,
    pub vignette: f32,
    /// 0..1: how much mist lies in the valleys.
    pub mist: f32,
    /// 0..1: how much grass to draw around the camera (flying low).
    pub grass: f32,
    /// 0 spring .. 3 winter: what drifts in the air (snow in winter).
    pub season: usize,
    /// A colour over the whole world (linear rgb) and how much of it.
    pub tint: [f32; 4],
    /// Where the shadow map is centred (the player).
    pub focus: [f32; 3],
    pub land: Option<Arc<Land>>,
    /// A sea of cloud: its top (m), its relief (m), and its cover 0..1
    /// (0: none); w: how far the lumps drift (m).
    pub deck: [f32; 4],
}

impl Shot {
    pub fn clear(&mut self) {
        self.tris.clear();
        self.ink.clear();
        self.glow.clear();
        self.dots.clear();
        self.sprites.clear();
        self.puffs.clear();
        self.cover.clear();
        self.blur = 0.0;
        self.inside = 0.0;
        self.vignette = 0.0;
        self.tint = [0.0; 4];
        self.exposure = 1.0;
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    view_proj: [[f32; 4]; 4],
    cam: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    fwd: [f32; 4],
    sun: [f32; 4],
    sun_col: [f32; 4],
    ambient: [f32; 4],
    haze: [f32; 4],
    zenith: [f32; 4],
    horizon: [f32; 4],
    sea_deep: [f32; 4],
    sea_shallow: [f32; 4],
    screen: [f32; 4],
    fx: [f32; 4],
    land: [f32; 4],
    wind: [f32; 4],
    shadow_vp: [[f32; 4]; 4],
    tint: [f32; 4],
    weather: [f32; 4],
    rock: [f32; 4],
    sand: [f32; 4],
    deck: [f32; 4],
}

const NEAR: f32 = 0.15;
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const SHADOW: u32 = 2048;
/// Metres the shadow map spans either side of the player.
const SHADOW_REACH: f32 = 700.0;
/// Metres the shadow map holds either side of the player along the sun's
/// line.
const SHADOW_DEPTH: f32 = 4000.0;
const MAX_PUFFS: usize = HEAP * 96;
/// A cumulus heap in `Shot::puffs`: its bounding sphere and twelve puffs.
pub const HEAP: usize = 13;
/// Texels a side of the cloud cover map.
pub const COVER: usize = 256;
/// Grass tufts around the camera (a square grid, `GRASS_N` a side in the shader).
const GRASS: u32 = 180 * 180;
/// Specks drifting in the air around the camera.
const MOTES: u32 = 6000;
/// Ring grid: vertices from -N to N each way.
const N: i32 = 32;
/// Cells either side of the centre a ring leaves to the finer one.
const HOLE: i32 = 14;
const LEVELS: u32 = 8;
const FINEST: f32 = 8.0;

fn ext(v: V3, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}

fn v4(c: [f32; 3], w: f32) -> [f32; 4] {
    [c[0], c[1], c[2], w]
}

fn vec(v: V3) -> glam::Vec3 {
    glam::Vec3::new(v.x, v.y, v.z)
}

/// The camera's view and projection. `cam.fov` is the horizontal angle,
/// so the projection's height is found from it and `aspect`.
fn view_proj(cam: &Cam, aspect: f32) -> [[f32; 4]; 4] {
    let aspect = aspect.max(1e-3);
    let fov_y = 2.0 * ((cam.fov * 0.5).tan().max(1e-3) / aspect).atan();
    let view = glam::camera::rh::view::look_to_mat4(vec(cam.pos), vec(cam.fwd), vec(cam.up));
    (gpu::depth::projection(fov_y, aspect, NEAR) * view).to_cols_array_2d()
}

/// The sun's view of the shadow map round `at`: [`SHADOW_REACH`] either
/// side of it across the map, and [`SHADOW_DEPTH`] either side of it along
/// the sun's line.
fn shadow_proj(sun: V3, at: V3) -> [[f32; 4]; 4] {
    let toward = vec(sun).normalize_or(glam::Vec3::Y);
    // The ball sits SHADOW_DEPTH - SHADOW_REACH beyond `at` and reaches
    // as far again toward the sun past `at`: SHADOW_DEPTH either side.
    let centre = vec(at) - toward * (SHADOW_DEPTH - SHADOW_REACH);
    let reach = 2.0 * (SHADOW_DEPTH - SHADOW_REACH);
    gpu::shadow::sun_view(centre, toward, SHADOW_REACH, SHADOW, reach)
        .view_proj
        .to_cols_array_2d()
}

struct Targets {
    size: [u32; 2],
    hdr: wgpu::TextureView,
    depth: wgpu::TextureView,
    /// The scene and its depth before the sea, copied for its reflections.
    hdr_tex: wgpu::Texture,
    depth_tex: wgpu::Texture,
    hdr_copy: wgpu::Texture,
    depth_copy: wgpu::Texture,
    sea_group: wgpu::BindGroup,
    bloom: wgpu::TextureView,
    overlay: wgpu::Texture,
    clouds_group: wgpu::BindGroup,
    /// The cumulus at half resolution, and what lays it over the scene.
    clouds: wgpu::TextureView,
    cloud_mix_group: wgpu::BindGroup,
    post_group: wgpu::BindGroup,
    bright_group: wgpu::BindGroup,
    wide: wgpu::TextureView,
    blur_group: wgpu::BindGroup,
}

/// Things standing on the land, instanced, sorted by tile.
struct Props {
    buf: Option<wgpu::Buffer>,
    tiles: Vec<(u32, u32)>,
}

struct LandTex {
    key: (u64, usize),
    main: wgpu::BindGroup,
    shadow: wgpu::BindGroup,
    woods: Props,
    rocks: Props,
}

/// `bytes` written to `list`: its buffer, or none when there are none.
fn put(list: &mut gpu::Dynamic, gpu: &Gpu, bytes: &[u8]) -> Option<wgpu::Buffer> {
    list.write(gpu, bytes);
    list.buffer().filter(|_| !list.is_empty()).cloned()
}

struct Pipes {
    land: wgpu::RenderPipeline,
    land_shadow: wgpu::RenderPipeline,
    sea: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    ink: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    list_shadow: wgpu::RenderPipeline,
    dots: wgpu::RenderPipeline,
    sprites: wgpu::RenderPipeline,
    motes: wgpu::RenderPipeline,
    trees: wgpu::RenderPipeline,
    trees_shadow: wgpu::RenderPipeline,
    rocks: wgpu::RenderPipeline,
    rocks_shadow: wgpu::RenderPipeline,
    grass: wgpu::RenderPipeline,
    clouds: wgpu::RenderPipeline,
    cloud_mix: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    post: wgpu::RenderPipeline,
}

pub struct Gfx {
    gpu: Gpu,
    uniform: wgpu::Buffer,
    puffs: wgpu::Buffer,
    layout0: wgpu::BindGroupLayout,
    layout_depth: wgpu::BindGroupLayout,
    layout_post: wgpu::BindGroupLayout,
    layout_sea: wgpu::BindGroupLayout,
    smooth: wgpu::Sampler,
    compare: wgpu::Sampler,
    shadow: wgpu::TextureView,
    dummy_depth: wgpu::TextureView,
    black: wgpu::TextureView,
    cover: wgpu::Texture,
    grid: wgpu::Buffer,
    full: (wgpu::Buffer, u32),
    ring: (wgpu::Buffer, u32),
    rings: wgpu::Buffer,
    /// Each prop's mesh near and (past `DETAIL` metres) far.
    tree: (Mesh, Mesh),
    rock: (Mesh, Mesh),
    pipes: Pipes,
    targets: Option<Targets>,
    /// The land drawn while the real one bakes.
    empty: Arc<Land>,
    land: Option<LandTex>,
    tris: gpu::Dynamic,
    ink: gpu::Dynamic,
    glow: gpu::Dynamic,
    dots: gpu::Dynamic,
    sprites: gpu::Dynamic,
    encode: bool,
}

fn entry(binding: u32, v: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(v),
    }
}

fn texture_entry(binding: u32, sample: wgpu::TextureSampleType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: sample,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

const FLOAT: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: true };
const RAW: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: false };

/// How a pipeline writes colour and depth.
struct Look<'a> {
    label: &'a str,
    vs: &'a str,
    fs: Option<&'a str>,
    buffers: &'a [wgpu::VertexBufferLayout<'a>],
    topology: wgpu::PrimitiveTopology,
    color: Option<(wgpu::TextureFormat, Option<wgpu::BlendState>)>,
    depth: Option<(bool, wgpu::CompareFunction, wgpu::DepthBiasState)>,
}

fn pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    look: Look,
) -> wgpu::RenderPipeline {
    let buffers: Vec<Option<wgpu::VertexBufferLayout>> =
        look.buffers.iter().cloned().map(Some).collect();
    let targets = [look.color.map(|(format, blend)| wgpu::ColorTargetState {
        format,
        blend,
        write_mask: wgpu::ColorWrites::ALL,
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(look.label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(look.vs),
            compilation_options: Default::default(),
            buffers: &buffers,
        },
        fragment: look.fs.map(|fs| wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: if look.color.is_some() { &targets } else { &[] },
        }),
        primitive: wgpu::PrimitiveState {
            topology: look.topology,
            ..Default::default()
        },
        depth_stencil: look
            .depth
            .map(|(write, compare, bias)| wgpu::DepthStencilState {
                bias,
                ..gpu::depth::state(write, compare)
            }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// The ring grid's vertices, and its indices with and without the hole.
fn ring_mesh() -> (Vec<[f32; 2]>, Vec<u32>, Vec<u32>) {
    let side = 2 * N + 1;
    let mut verts = Vec::with_capacity((side * side) as usize);
    for j in -N..=N {
        for i in -N..=N {
            verts.push([i as f32, j as f32]);
        }
    }
    let at = |i: i32, j: i32| ((j + N) * side + (i + N)) as u32;
    let (mut full, mut ring) = (Vec::new(), Vec::new());
    for j in -N..N {
        for i in -N..N {
            let quad = [
                at(i, j),
                at(i, j + 1),
                at(i + 1, j),
                at(i + 1, j),
                at(i, j + 1),
                at(i + 1, j + 1),
            ];
            full.extend_from_slice(&quad);
            let inside = (-HOLE..HOLE).contains(&i) && (-HOLE..HOLE).contains(&j);
            if !inside {
                ring.extend_from_slice(&quad);
            }
        }
    }
    (verts, full, ring)
}

/// One tree: a crown of rings (y 0..1 on a unit circle) and a four-sided
/// trunk (w = 1); the shader shapes it per tree.
/// A vertex buffer, its index buffer and how many indices.
type Mesh = (wgpu::Buffer, wgpu::Buffer, u32);

/// Props past this many metres draw their simpler mesh.
const DETAIL: f32 = 500.0;

fn tree_mesh(rings: u32, segs: u32) -> (Vec<[f32; 4]>, Vec<u32>) {
    let mut v = Vec::new();
    let mut idx = Vec::new();
    for k in 0..=rings {
        let y = k as f32 / rings as f32;
        for sgm in 0..segs {
            let a = sgm as f32 / segs as f32 * std::f32::consts::TAU + k as f32 * 0.4;
            v.push([a.cos(), y, a.sin(), 0.0]);
        }
    }
    for k in 0..rings {
        for sgm in 0..segs {
            let a = k * segs + sgm;
            let b = k * segs + (sgm + 1) % segs;
            let (c, d) = (a + segs, b + segs);
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let bottom = v.len() as u32;
    v.push([0.0, 0.0, 0.0, 0.0]);
    for sgm in 0..segs {
        idx.extend_from_slice(&[bottom, sgm, (sgm + 1) % segs]);
    }
    let trunk = v.len() as u32;
    for (x, z) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
        v.push([x, -0.05, z, 1.0]);
        v.push([x, 0.4, z, 1.0]);
    }
    for f in 0..4 {
        let (a, b) = (trunk + f * 2, trunk + ((f + 1) % 4) * 2);
        idx.extend_from_slice(&[a, a + 1, b, b, a + 1, b + 1]);
    }
    (v, idx)
}

/// A unit icosphere, subdivided once (80 faces): the stone the shader
/// shapes into each boulder.
fn rock_mesh(subdivide: bool) -> (Vec<[f32; 4]>, Vec<u32>) {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut v: Vec<[f32; 4]> = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ]
    .iter()
    .map(|p| {
        let l = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        [p[0] / l, p[1] / l, p[2] / l, 0.0]
    })
    .collect();
    let faces: [[u32; 3]; 20] = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    let mut idx = Vec::with_capacity(240);
    let mid = |a: u32, b: u32, v: &mut Vec<[f32; 4]>| {
        let (Some(p), Some(q)) = (v.get(a as usize).copied(), v.get(b as usize).copied()) else {
            return a;
        };
        let m = [p[0] + q[0], p[1] + q[1], p[2] + q[2]];
        let l = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt().max(1e-6);
        v.push([m[0] / l, m[1] / l, m[2] / l, 0.0]);
        v.len() as u32 - 1
    };
    for [a, b, c] in faces {
        if !subdivide {
            idx.extend_from_slice(&[a, b, c]);
            continue;
        }
        let ab = mid(a, b, &mut v);
        let bc = mid(b, c, &mut v);
        let ca = mid(c, a, &mut v);
        idx.extend_from_slice(&[a, ab, ca, b, bc, ab, c, ca, bc, ab, bc, ca]);
    }
    (v, idx)
}

impl Gfx {
    /// The pipelines for frames in `format`.
    pub fn new(gpu: Gpu, format: wgpu::TextureFormat) -> Result<Gfx, String> {
        let device = &gpu.device;
        let shader = |name: &str, body: &str| {
            gpu::wgsl::module(device, name, &[include_str!("common.wgsl"), body])
        };
        let land_m = shader("eyrie land", include_str!("land.wgsl"));
        let sky_m = shader("eyrie sky", include_str!("sky.wgsl"));
        let list_m = shader("eyrie lists", include_str!("lists.wgsl"));
        let post_m = shader("eyrie post", include_str!("post.wgsl"));
        let tree_m = shader("eyrie trees", include_str!("trees.wgsl"));

        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let layout0 = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("eyrie frame"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: vf,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_entry(1, RAW),
                texture_entry(2, RAW),
                texture_entry(3, FLOAT),
                texture_entry(4, FLOAT),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: vf,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: vf,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_entry(7, wgpu::TextureSampleType::Depth),
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: vf,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                texture_entry(9, FLOAT),
                texture_entry(10, FLOAT),
                texture_entry(11, FLOAT),
            ],
        });
        let layout_depth = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("eyrie scene depth"),
            entries: &[texture_entry(0, wgpu::TextureSampleType::Depth)],
        });
        let layout_post = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("eyrie post"),
            entries: &[
                texture_entry(0, FLOAT),
                texture_entry(1, FLOAT),
                texture_entry(2, FLOAT),
                texture_entry(3, FLOAT),
            ],
        });
        let layout_sea = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("eyrie sea"),
            entries: &[
                texture_entry(0, FLOAT),
                texture_entry(1, wgpu::TextureSampleType::Depth),
            ],
        });
        let pl = |layouts: &[&wgpu::BindGroupLayout]| {
            let layouts: Vec<Option<&wgpu::BindGroupLayout>> =
                layouts.iter().map(|l| Some(*l)).collect();
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("eyrie"),
                bind_group_layouts: &layouts,
                immediate_size: 0,
            })
        };
        let main_l = pl(&[&layout0]);
        let clouds_l = pl(&[&layout0, &layout_depth]);
        let post_l = pl(&[&layout0, &layout_post]);
        let sea_l = pl(&[&layout0, &layout_sea]);

        let grid_layout = [
            wgpu::VertexBufferLayout {
                array_stride: 8,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x2],
            },
            wgpu::VertexBufferLayout {
                array_stride: 16,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![1 => Float32x4],
            },
        ];
        let vert_layout = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vert>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
        }];
        let dot_layout = [wgpu::VertexBufferLayout {
            array_stride: 16,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4],
        }];
        let tree_layout = [
            wgpu::VertexBufferLayout {
                array_stride: 16,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4],
            },
            wgpu::VertexBufferLayout {
                array_stride: 16,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![1 => Float32x4],
            },
        ];
        // A line: both ends (position, colour) per instance, drawn as a quad.
        let line_layout = [wgpu::VertexBufferLayout {
            array_stride: 2 * std::mem::size_of::<Vert>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Float32x4, 2 => Float32x3, 3 => Float32x4
            ],
        }];
        let sprite_layout = [wgpu::VertexBufferLayout {
            array_stride: 32,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
        }];
        let tri = wgpu::PrimitiveTopology::TriangleList;
        let strip = wgpu::PrimitiveTopology::TriangleStrip;
        let nearer = gpu::depth::NEARER;
        let none = wgpu::DepthBiasState::default();
        let caster = wgpu::DepthBiasState {
            constant: 2,
            slope_scale: 2.0,
            clamp: 0.0,
        };
        let opaque = Some((HDR, None));
        let add = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let pre = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
        let look = |label, vs, fs, buffers, topology, color, depth| Look {
            label,
            vs,
            fs,
            buffers,
            topology,
            color,
            depth,
        };
        let pipes = Pipes {
            land: pipeline(
                device,
                &land_m,
                &main_l,
                look(
                    "land",
                    "vs_land",
                    Some("fs_land"),
                    &grid_layout,
                    tri,
                    opaque,
                    Some((true, nearer, none)),
                ),
            ),
            land_shadow: pipeline(
                device,
                &land_m,
                &main_l,
                look(
                    "land shadow",
                    "vs_land_shadow",
                    None,
                    &grid_layout,
                    tri,
                    None,
                    Some((true, wgpu::CompareFunction::LessEqual, caster)),
                ),
            ),
            sea: pipeline(
                device,
                &land_m,
                &sea_l,
                look(
                    "sea",
                    "vs_sea",
                    Some("fs_sea"),
                    &[],
                    strip,
                    Some((HDR, Some(wgpu::BlendState::ALPHA_BLENDING))),
                    Some((true, nearer, none)),
                ),
            ),
            sky: pipeline(
                device,
                &sky_m,
                &main_l,
                look(
                    "sky",
                    "vs_full",
                    Some("fs_sky"),
                    &[],
                    tri,
                    opaque,
                    Some((false, gpu::depth::NEARER_OR_SAME, none)),
                ),
            ),
            solid: pipeline(
                device,
                &list_m,
                &main_l,
                look(
                    "solid",
                    "vs_list",
                    Some("fs_solid"),
                    &vert_layout,
                    tri,
                    opaque,
                    Some((true, nearer, none)),
                ),
            ),
            ink: pipeline(
                device,
                &list_m,
                &main_l,
                look(
                    "ink",
                    "vs_line",
                    Some("fs_solid"),
                    &line_layout,
                    strip,
                    opaque,
                    Some((true, nearer, none)),
                ),
            ),
            glow: pipeline(
                device,
                &list_m,
                &main_l,
                look(
                    "glow",
                    "vs_glow_line",
                    Some("fs_glow"),
                    &line_layout,
                    strip,
                    Some((HDR, Some(add))),
                    Some((false, nearer, none)),
                ),
            ),
            list_shadow: pipeline(
                device,
                &list_m,
                &main_l,
                look(
                    "list shadow",
                    "vs_list_shadow",
                    None,
                    &vert_layout,
                    tri,
                    None,
                    Some((true, wgpu::CompareFunction::LessEqual, caster)),
                ),
            ),
            dots: pipeline(
                device,
                &list_m,
                &main_l,
                look(
                    "murmuration",
                    "vs_dot",
                    Some("fs_dot"),
                    &dot_layout,
                    strip,
                    Some((HDR, Some(pre))),
                    Some((false, nearer, none)),
                ),
            ),
            sprites: pipeline(
                device,
                &list_m,
                &main_l,
                look(
                    "sprites",
                    "vs_sprite",
                    Some("fs_dot"),
                    &sprite_layout,
                    strip,
                    Some((HDR, Some(pre))),
                    Some((false, nearer, none)),
                ),
            ),
            motes: pipeline(
                device,
                &list_m,
                &main_l,
                look(
                    "motes",
                    "vs_mote",
                    Some("fs_mote"),
                    &[],
                    strip,
                    Some((HDR, Some(pre))),
                    Some((false, nearer, none)),
                ),
            ),
            trees: pipeline(
                device,
                &tree_m,
                &main_l,
                look(
                    "trees",
                    "vs_tree",
                    Some("fs_tree"),
                    &tree_layout,
                    tri,
                    opaque,
                    Some((true, nearer, none)),
                ),
            ),
            grass: pipeline(
                device,
                &tree_m,
                &main_l,
                look(
                    "grass",
                    "vs_grass",
                    Some("fs_tree"),
                    &[],
                    tri,
                    opaque,
                    Some((true, nearer, none)),
                ),
            ),
            rocks: pipeline(
                device,
                &tree_m,
                &main_l,
                look(
                    "rocks",
                    "vs_rock",
                    Some("fs_rock"),
                    &tree_layout,
                    tri,
                    opaque,
                    Some((true, nearer, none)),
                ),
            ),
            rocks_shadow: pipeline(
                device,
                &tree_m,
                &main_l,
                look(
                    "rocks shadow",
                    "vs_rock_shadow",
                    None,
                    &tree_layout,
                    tri,
                    None,
                    Some((true, wgpu::CompareFunction::LessEqual, caster)),
                ),
            ),
            trees_shadow: pipeline(
                device,
                &tree_m,
                &main_l,
                look(
                    "trees shadow",
                    "vs_tree_shadow",
                    None,
                    &tree_layout,
                    tri,
                    None,
                    Some((true, wgpu::CompareFunction::LessEqual, caster)),
                ),
            ),
            clouds: pipeline(
                device,
                &sky_m,
                &clouds_l,
                look(
                    "clouds",
                    "vs_full",
                    Some("fs_clouds"),
                    &[],
                    tri,
                    opaque,
                    None,
                ),
            ),
            cloud_mix: pipeline(
                device,
                &post_m,
                &post_l,
                look(
                    "cumulus over the scene",
                    "vs_post",
                    Some("fs_cloud_mix"),
                    &[],
                    tri,
                    Some((HDR, Some(pre))),
                    None,
                ),
            ),
            blur: pipeline(
                device,
                &post_m,
                &post_l,
                look(
                    "wide bloom",
                    "vs_post",
                    Some("fs_blur"),
                    &[],
                    tri,
                    opaque,
                    None,
                ),
            ),
            bright: pipeline(
                device,
                &post_m,
                &post_l,
                look(
                    "bloom",
                    "vs_post",
                    Some("fs_bright"),
                    &[],
                    tri,
                    opaque,
                    None,
                ),
            ),
            post: pipeline(
                device,
                &post_m,
                &post_l,
                look(
                    "finish",
                    "vs_post",
                    Some("fs_post"),
                    &[],
                    tri,
                    Some((format, None)),
                    None,
                ),
            ),
        };

        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("eyrie frame"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let puffs = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("eyrie cumulus"),
            size: (MAX_PUFFS * 16) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("eyrie smooth"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let compare = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("eyrie shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let read = wgpu::TextureUsages::TEXTURE_BINDING;
        let shadow = gpu::depth::texture(device, [SHADOW; 2], 1, read);
        let dummy_depth = gpu::depth::texture(device, [1; 2], 1, read);
        let black = gpu::texture_with(
            &gpu,
            "eyrie black",
            [1, 1],
            wgpu::TextureFormat::Rgba8Unorm,
            &[0, 0, 0, 0],
        )
        .map_err(String::from)?;
        let cover = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("eyrie cloud cover"),
            size: wgpu::Extent3d {
                width: COVER as u32,
                height: COVER as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let (verts, full, ring) = ring_mesh();
        let init = |label, bytes: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytes,
                usage,
            })
        };
        let grid = init(
            "eyrie grid",
            bytemuck::cast_slice(&verts),
            wgpu::BufferUsages::VERTEX,
        );
        let index = wgpu::BufferUsages::INDEX;
        let full = (
            init("eyrie grid full", bytemuck::cast_slice(&full), index),
            full.len() as u32,
        );
        let ring = (
            init("eyrie grid ring", bytemuck::cast_slice(&ring), index),
            ring.len() as u32,
        );
        let rings = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("eyrie rings"),
            size: u64::from(LEVELS) * 16,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mesh = |label, (v, i): (Vec<[f32; 4]>, Vec<u32>)| -> Mesh {
            (
                init(label, bytemuck::cast_slice(&v), wgpu::BufferUsages::VERTEX),
                init(label, bytemuck::cast_slice(&i), index),
                i.len() as u32,
            )
        };
        let tree = (
            mesh("eyrie tree", tree_mesh(6, 8)),
            mesh("eyrie far tree", tree_mesh(3, 5)),
        );
        let rock = (
            mesh("eyrie rock", rock_mesh(true)),
            mesh("eyrie far rock", rock_mesh(false)),
        );
        let encode = !format.is_srgb();
        let vertex = wgpu::BufferUsages::VERTEX;
        Ok(Gfx {
            gpu,
            uniform,
            puffs,
            layout0,
            layout_depth,
            layout_post,
            layout_sea,
            smooth,
            compare,
            shadow,
            dummy_depth,
            black,
            cover,
            grid,
            full,
            ring,
            rings,
            tree,
            rock,
            pipes,
            targets: None,
            empty: Arc::new(Land::empty()),
            land: None,
            tris: gpu::Dynamic::new("eyrie tris", vertex),
            ink: gpu::Dynamic::new("eyrie ink", vertex),
            glow: gpu::Dynamic::new("eyrie glow", vertex),
            dots: gpu::Dynamic::new("eyrie dots", vertex),
            sprites: gpu::Dynamic::new("eyrie sprites", vertex),
            encode,
        })
    }

    fn land_groups(&mut self, land: &Land) -> Result<(), String> {
        if self.land.as_ref().is_some_and(|l| l.key == land.key) {
            return Ok(());
        }
        let device = &self.gpu.device;
        let side = bake::SIDE as u32;
        let make = |label, format, bytes: &[u8]| {
            gpu::texture_with(&self.gpu, label, [side, side], format, bytes)
        };
        let r32 = wgpu::TextureFormat::R32Float;
        let srgb = wgpu::TextureFormat::Rgba8UnormSrgb;
        let views = [
            make(
                "eyrie inner heights",
                r32,
                bytemuck::cast_slice(&land.inner),
            )?,
            make(
                "eyrie outer heights",
                r32,
                bytemuck::cast_slice(&land.outer),
            )?,
            make(
                "eyrie inner albedo",
                srgb,
                bytemuck::cast_slice(&land.inner_albedo),
            )?,
            make(
                "eyrie outer albedo",
                srgb,
                bytemuck::cast_slice(&land.outer_albedo),
            )?,
        ];
        let r8 = wgpu::TextureFormat::R8Unorm;
        let inner_sun = make("eyrie inner sun", r8, &land.inner_sun)?;
        let outer_sun = make("eyrie outer sun", r8, &land.outer_sun)?;
        let cover = self.cover.create_view(&Default::default());
        let group = |shadow: &wgpu::TextureView| {
            let [a, b, c, d] = &views;
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("eyrie frame"),
                layout: &self.layout0,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(a),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(b),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(c),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(d),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::Sampler(&self.smooth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: self.puffs.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: wgpu::BindingResource::TextureView(shadow),
                    },
                    wgpu::BindGroupEntry {
                        binding: 8,
                        resource: wgpu::BindingResource::Sampler(&self.compare),
                    },
                    entry(9, &cover),
                    entry(10, &inner_sun),
                    entry(11, &outer_sun),
                ],
            })
        };
        let props = |label, list: &[[f32; 4]], tiles: &[(u32, u32)]| Props {
            buf: (!list.is_empty()).then(|| {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: bytemuck::cast_slice(list),
                    usage: wgpu::BufferUsages::VERTEX,
                })
            }),
            tiles: tiles.to_vec(),
        };
        self.land = Some(LandTex {
            key: land.key,
            main: group(&self.shadow),
            shadow: group(&self.dummy_depth),
            woods: props("eyrie woods", &land.trees, &land.tiles),
            rocks: props("eyrie boulders", &land.rocks, &land.rock_tiles),
        });
        Ok(())
    }

    fn targets(&mut self, size: [u32; 2]) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let device = &self.gpu.device;
        let tex = |label, [w, h]: [u32; 2], format, extra| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: w.max(1),
                    height: h.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | extra,
                view_formats: &[],
            })
        };
        let attach = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let copy_src = attach | wgpu::TextureUsages::COPY_SRC;
        let hdr_tex = tex("eyrie hdr", size, HDR, copy_src);
        let hdr = hdr_tex.create_view(&Default::default());
        let depth_tex = tex("eyrie depth", size, gpu::depth::FORMAT, copy_src);
        let depth = depth_tex.create_view(&Default::default());
        let hdr_copy = tex(
            "eyrie scene for the sea",
            size,
            HDR,
            wgpu::TextureUsages::COPY_DST,
        );
        let depth_copy = tex(
            "eyrie depth for the sea",
            size,
            gpu::depth::FORMAT,
            wgpu::TextureUsages::COPY_DST,
        );
        let sea_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("eyrie sea"),
            layout: &self.layout_sea,
            entries: &[
                entry(0, &hdr_copy.create_view(&Default::default())),
                entry(1, &depth_copy.create_view(&Default::default())),
            ],
        });
        let bloom =
            tex("eyrie bloom", size.map(|v| v / 4), HDR, attach).create_view(&Default::default());
        let overlay = tex(
            "eyrie 2d",
            size,
            wgpu::TextureFormat::Bgra8UnormSrgb,
            wgpu::TextureUsages::COPY_DST,
        );
        let overlay_view = overlay.create_view(&Default::default());
        let view = entry;
        let clouds_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("eyrie scene depth"),
            layout: &self.layout_depth,
            entries: &[view(0, &depth)],
        });
        // The wide bloom: the bloom blurred again at an eighth of the size.
        let wide = tex(
            "eyrie wide bloom",
            size.map(|v| (v / 8).max(1)),
            HDR,
            attach,
        )
        .create_view(&Default::default());
        let group = |src: &wgpu::TextureView, b: &wgpu::TextureView, w: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("eyrie post"),
                layout: &self.layout_post,
                entries: &[view(0, src), view(1, &overlay_view), view(2, b), view(3, w)],
            })
        };
        let post = |b: &wgpu::TextureView| group(&hdr, b, &wide);
        let post_group = post(&bloom);
        let blur_group = group(&bloom, &self.black, &self.black);
        let clouds = tex("eyrie cumulus", size.map(|v| v.div_ceil(2)), HDR, attach)
            .create_view(&Default::default());
        let cloud_mix_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("eyrie cumulus over the scene"),
            layout: &self.layout_post,
            entries: &[
                view(0, &clouds),
                view(1, &overlay_view),
                view(2, &self.black),
                view(3, &self.black),
            ],
        });
        let bright_group = post(&self.black);
        self.targets = Some(Targets {
            size,
            hdr,
            depth,
            hdr_tex,
            depth_tex,
            hdr_copy,
            depth_copy,
            sea_group,
            bloom,
            overlay,
            clouds_group,
            clouds,
            cloud_mix_group,
            post_group,
            bright_group,
            wide,
            blur_group,
        });
    }

    /// Draws `shot` and `overlay` into `target`, `size` pixels.
    pub fn draw(
        &mut self,
        target: &wgpu::TextureView,
        size: [u32; 2],
        shot: &Shot,
        overlay: &[u32],
        overlay_size: [u32; 2],
    ) -> Result<(), String> {
        let Some(cam) = &shot.cam else {
            return Ok(());
        };
        // While a world's land bakes: open sea under the sky, with the 2D
        // layer over it as always.
        let land = shot.land.clone().unwrap_or_else(|| self.empty.clone());
        self.land_groups(&land)?;
        self.targets(size);
        let (Some(t), Some(lt)) = (&self.targets, &self.land) else {
            return Ok(());
        };
        let gpu = &self.gpu;
        let [w, h] = size.map(|v| v as f32);
        let l = &shot.light;
        let sun = v3(l.sun[0], l.sun[1], l.sun[2]);
        let puff_count = shot.puffs.len().min(MAX_PUFFS) / HEAP * HEAP;
        let uniform = Uniform {
            view_proj: view_proj(cam, w / h.max(1.0)),
            cam: ext(cam.pos, shot.t),
            right: ext(cam.right, (cam.fov * 0.5).tan()),
            up: ext(cam.up, w / h.max(1.0)),
            fwd: ext(cam.fwd, 0.0),
            sun: v4(l.sun, l.day),
            sun_col: v4(l.sun_col, shot.exposure),
            ambient: v4(l.ambient, 0.0),
            haze: v4(l.haze, 0.0),
            zenith: v4(l.zenith, 0.0),
            horizon: v4(l.horizon, 0.0),
            sea_deep: v4(l.sea_deep, 0.0),
            sea_shallow: v4(l.sea_shallow, 0.0),
            screen: [w, h, shot.blur, shot.vignette],
            fx: [
                shot.blur_at[0],
                shot.blur_at[1],
                shot.inside,
                if self.encode { 1.0 } else { 0.0 },
            ],
            land: [
                crate::sets::eyrie::world::HALF,
                bake::OUTER,
                bake::SIDE as f32,
                bake::SIDE as f32,
            ],
            wind: [
                shot.wind[0],
                shot.wind[1],
                (puff_count / HEAP) as f32,
                shot.cloud_base,
            ],
            tint: shot.tint,
            weather: [shot.season as f32, 0.0, shot.grass, shot.mist],
            rock: v4(l.rock, l.snow),
            sand: v4(l.sand, 0.0),
            deck: shot.deck,
            shadow_vp: shadow_proj(sun, v3(shot.focus[0], shot.focus[1], shot.focus[2])),
        };
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        let blank = [0u8; COVER * COVER];
        let cover: &[u8] = if shot.cover.len() == COVER * COVER {
            &shot.cover
        } else {
            &blank
        };
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.cover,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            cover,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(COVER as u32),
                rows_per_image: Some(COVER as u32),
            },
            wgpu::Extent3d {
                width: COVER as u32,
                height: COVER as u32,
                depth_or_array_layers: 1,
            },
        );
        if let Some(p) = shot.puffs.get(..puff_count)
            && !p.is_empty()
        {
            gpu.queue
                .write_buffer(&self.puffs, 0, bytemuck::cast_slice(p));
        }
        let rings: Vec<[f32; 4]> = (0..LEVELS)
            .map(|lv| {
                let cell = FINEST * (1u32 << lv) as f32;
                let snap = |v: f32| (v / (2.0 * cell)).round() * 2.0 * cell;
                [snap(cam.pos.x), snap(cam.pos.z), cell, lv as f32]
            })
            .collect();
        gpu.queue
            .write_buffer(&self.rings, 0, bytemuck::cast_slice(&rings));
        // A 2D layer of another size (a resize in flight) is replaced by a
        // see-through one, so the world never goes black behind it.
        let clear;
        let overlay: &[u32] = if overlay.len() as u64
            == u64::from(overlay_size[0]) * u64::from(overlay_size[1])
            && overlay_size == size
        {
            overlay
        } else {
            clear = vec![bare::TRANSPARENT; size[0] as usize * size[1] as usize];
            &clear
        };
        {
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &t.overlay,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(overlay),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size[0] * 4),
                    rows_per_image: Some(size[1]),
                },
                wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
            );
        }
        let tris = put(&mut self.tris, gpu, bytemuck::cast_slice(&shot.tris));
        let ink = put(&mut self.ink, gpu, bytemuck::cast_slice(&shot.ink));
        let glow = put(&mut self.glow, gpu, bytemuck::cast_slice(&shot.glow));
        let dots = put(&mut self.dots, gpu, bytemuck::cast_slice(&shot.dots));
        let sprites = put(&mut self.sprites, gpu, bytemuck::cast_slice(&shot.sprites));
        let count = |v: &[Vert]| v.len() as u32;

        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let draw_land = |pass: &mut wgpu::RenderPass, pipe: &wgpu::RenderPipeline| {
            pass.set_pipeline(pipe);
            pass.set_vertex_buffer(0, self.grid.slice(..));
            pass.set_vertex_buffer(1, self.rings.slice(..));
            pass.set_index_buffer(self.full.0.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.full.1, 0, 0..1);
            pass.set_index_buffer(self.ring.0.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.ring.1, 0, 1..LEVELS);
        };
        // The tiles of props within `reach` of `at` (and, with `view`, not
        // behind it), far tiles thinned to a share of their props (shuffled
        // within the tile, so a share is a fair sample).
        let draw_props = |pass: &mut wgpu::RenderPass,
                          pipe: &wgpu::RenderPipeline,
                          (props, meshes): (&Props, &(Mesh, Mesh)),
                          at: V3,
                          reach: f32,
                          view: Option<V3>| {
            let Some(buf) = &props.buf else {
                return;
            };
            pass.set_pipeline(pipe);
            pass.set_vertex_buffer(1, buf.slice(..));
            let half = crate::sets::eyrie::world::HALF;
            for (k, &(start, n)) in props.tiles.iter().enumerate() {
                if n == 0 {
                    continue;
                }
                let (ti, tj) = (k % bake::TILES, k / bake::TILES);
                let cx = -half + (ti as f32 + 0.5) * bake::TILE;
                let cz = -half + (tj as f32 + 0.5) * bake::TILE;
                let dx = ((cx - at.x).abs() - bake::TILE * 0.5).max(0.0);
                let dz = ((cz - at.z).abs() - bake::TILE * 0.5).max(0.0);
                let near = (dx * dx + dz * dz).sqrt();
                if near >= reach {
                    continue;
                }
                if let Some(fwd) = view {
                    let to = v3(cx - at.x, 0.0, cz - at.z);
                    let flat = v3(fwd.x, 0.0, fwd.z);
                    if near > 0.0 && to.dot(flat) < -bake::TILE * 0.75 * flat.len() {
                        continue;
                    }
                }
                let share = (900.0 / near.max(1.0)).clamp(0.3, 1.0);
                let n = ((n as f32 * share).ceil() as u32).min(n);
                let mesh = if near < DETAIL { &meshes.0 } else { &meshes.1 };
                pass.set_vertex_buffer(0, mesh.0.slice(..));
                pass.set_index_buffer(mesh.1.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.2, 0, start..start + n);
            }
        };
        let focus = v3(shot.focus[0], shot.focus[1], shot.focus[2]);
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("eyrie shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &lt.shadow, &[]);
            draw_land(&mut pass, &self.pipes.land_shadow);
            let woods = (&lt.woods, &self.tree);
            let rocks = (&lt.rocks, &self.rock);
            draw_props(
                &mut pass,
                &self.pipes.trees_shadow,
                woods,
                focus,
                SHADOW_REACH,
                None,
            );
            draw_props(
                &mut pass,
                &self.pipes.rocks_shadow,
                rocks,
                focus,
                SHADOW_REACH,
                None,
            );
            if let Some(b) = &tris {
                pass.set_pipeline(&self.pipes.list_shadow);
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..count(&shot.tris), 0..1);
            }
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("eyrie scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.hdr,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(gpu::depth::cleared(&t.depth)),
                ..Default::default()
            });
            pass.set_bind_group(0, &lt.main, &[]);
            if let Some(b) = &tris {
                pass.set_pipeline(&self.pipes.solid);
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..count(&shot.tris), 0..1);
            }
            if let Some(b) = &ink {
                pass.set_pipeline(&self.pipes.ink);
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..4, 0..count(&shot.ink) / 2);
            }
            let woods = (&lt.woods, &self.tree);
            let rocks = (&lt.rocks, &self.rock);
            draw_props(
                &mut pass,
                &self.pipes.trees,
                woods,
                cam.pos,
                2800.0,
                Some(cam.fwd),
            );
            draw_props(
                &mut pass,
                &self.pipes.rocks,
                rocks,
                cam.pos,
                1600.0,
                Some(cam.fwd),
            );
            if shot.grass > 0.0 {
                pass.set_pipeline(&self.pipes.grass);
                pass.draw(0..9, 0..GRASS);
            }
            draw_land(&mut pass, &self.pipes.land);
            pass.set_pipeline(&self.pipes.sky);
            pass.draw(0..3, 0..1);
        }
        // The sea reflects what was drawn before it: copy the scene and its
        // depth for its shader to read.
        let whole = wgpu::Extent3d {
            width: t.size[0].max(1),
            height: t.size[1].max(1),
            depth_or_array_layers: 1,
        };
        enc.copy_texture_to_texture(t.hdr_tex.as_image_copy(), t.hdr_copy.as_image_copy(), whole);
        enc.copy_texture_to_texture(
            t.depth_tex.as_image_copy(),
            t.depth_copy.as_image_copy(),
            whole,
        );
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("eyrie sea and air"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.hdr,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &lt.main, &[]);
            pass.set_pipeline(&self.pipes.sea);
            pass.set_bind_group(1, &t.sea_group, &[]);
            pass.draw(0..4, 0..1);
            if let Some(b) = &dots {
                pass.set_pipeline(&self.pipes.dots);
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..4, 0..shot.dots.len() as u32);
            }
            if let Some(b) = &sprites {
                pass.set_pipeline(&self.pipes.sprites);
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..4, 0..shot.sprites.len() as u32);
            }
            pass.set_pipeline(&self.pipes.motes);
            pass.draw(0..4, 0..MOTES);
            if let Some(b) = &glow {
                pass.set_pipeline(&self.pipes.glow);
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..4, 0..count(&shot.glow) / 2);
            }
        }
        if puff_count > 0 || shot.deck[2] > 0.0 {
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("eyrie cumulus"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &t.clouds,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(&self.pipes.clouds);
                pass.set_bind_group(0, &lt.main, &[]);
                pass.set_bind_group(1, &t.clouds_group, &[]);
                pass.draw(0..3, 0..1);
            }
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("eyrie cumulus over the scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.hdr,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipes.cloud_mix);
            pass.set_bind_group(0, &lt.main, &[]);
            pass.set_bind_group(1, &t.cloud_mix_group, &[]);
            pass.draw(0..3, 0..1);
        }
        let full_pass = |enc: &mut wgpu::CommandEncoder,
                         target: &wgpu::TextureView,
                         pipe: &wgpu::RenderPipeline,
                         group: &wgpu::BindGroup| {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("eyrie finish"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &lt.main, &[]);
            pass.set_bind_group(1, group, &[]);
            pass.draw(0..3, 0..1);
        };
        full_pass(&mut enc, &t.bloom, &self.pipes.bright, &t.bright_group);
        full_pass(&mut enc, &t.wide, &self.pipes.blur, &t.blur_group);
        full_pass(&mut enc, target, &self.pipes.post, &t.post_group);
        gpu.queue.submit([enc.finish()]);
        gpu.check()?;
        Ok(())
    }
}

