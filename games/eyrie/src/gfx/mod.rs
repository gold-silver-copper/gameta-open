//! eyrie on the GPU. The game describes a frame as a [`Shot`] (camera,
//! light, the land it flies over, lists of lit triangles and lines, the
//! murmuration, the cumulus); [`Gfx`] draws it with wgpu:
//!
//! 1. a sun shadow map around the player (land and birds);
//! 2. the land (a geometry clipmap over baked height maps), the sea, the
//!    lists and the sky into an HDR target;
//! 3. the cumulus, raymarched up to the depth the scene left;
//! 4. bloom, then the finish: speed blur, exposure, a filmic curve, cloud
//!    whiteout and vignette;
//! 5. the game's 2D layer (menus, HUD) on top, through `gpu::Painter`.

mod bake;

pub use bake::Land;

use crate::camera::Cam;
use bytemuck::{Pod, Zeroable};
use glam::{Vec3, vec3};
use gpu::wgpu;
use gpu::{Gpu, Options, Surface};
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
    pub fn new(p: Vec3, c: (f32, f32, f32), a: f32) -> Vert {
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
    /// If true, solid triangle lists are lit without terrain-shadow dimming.
    pub unshadowed_tris: bool,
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
        self.deck = [0.0; 4];
        self.unshadowed_tris = false;
    }

    pub fn tri(&mut self, p: [Vec3; 3], c: [(f32, f32, f32); 3]) {
        for (p, c) in p.into_iter().zip(c) {
            self.tris.push(Vert::new(p, c, 1.0));
        }
    }

    /// A line; `glow` adds it as light (scaled by the colour), else solid.
    pub fn line(&mut self, a: Vec3, b: Vec3, color: u32, glow: bool) {
        let c = rgb(color);
        let list = if glow { &mut self.glow } else { &mut self.ink };
        list.push(Vert::new(a, c, 1.0));
        list.push(Vert::new(b, c, 1.0));
    }
}

/// A colour `0xRRGGBB` as its channels, 0..255.
pub fn rgb(c: u32) -> (f32, f32, f32) {
    let [r, g, b] = seed::num::rgb(c).map(f32::from);
    (r, g, b)
}

/// A colour's channels, 0..255, to light 0..1 by the 2.2 power, as
/// common.wgsl's `srgb` takes every other colour (and post.wgsl gives it
/// back), so a colour sent as light matches one the shaders convert.
pub fn linear(c: (f32, f32, f32)) -> [f32; 3] {
    let f = |v: f32| (v.max(0.0) / 255.0).powf(2.2);
    [f(c.0), f(c.1), f(c.2)]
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

fn ext(v: Vec3, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}

fn v4(c: [f32; 3], w: f32) -> [f32; 4] {
    [c[0], c[1], c[2], w]
}

/// The camera's view and projection. `cam.fov` is the horizontal angle,
/// so the projection's height is found from it and `aspect`.
fn view_proj(cam: &Cam, aspect: f32) -> [[f32; 4]; 4] {
    let aspect = aspect.max(1e-3);
    let fov_y = 2.0 * ((cam.fov * 0.5).tan().max(1e-3) / aspect).atan();
    let view = glam::camera::rh::view::look_to_mat4(cam.pos, cam.fwd, cam.up);
    (gpu::depth::projection(fov_y, aspect, NEAR) * view).to_cols_array_2d()
}

/// The sun's view of the shadow map round `at`: [`SHADOW_REACH`] either
/// side of it across the map, and [`SHADOW_DEPTH`] either side of it along
/// the sun's line.
fn shadow_proj(sun: Vec3, at: Vec3) -> [[f32; 4]; 4] {
    let toward = sun.normalize_or(Vec3::Y);
    // The ball sits SHADOW_DEPTH - SHADOW_REACH beyond `at` and reaches
    // as far again toward the sun past `at`: SHADOW_DEPTH either side.
    let centre = at - toward * (SHADOW_DEPTH - SHADOW_REACH);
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
    hdr_copy: wgpu::TextureView,
    depth_copy: wgpu::TextureView,
    sea_group: wgpu::BindGroup,
    bloom: wgpu::TextureView,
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

/// A list on the GPU: its buffer and how many items it holds.
type List = Option<(wgpu::Buffer, u32)>;

/// `items` written to `list`: none when there are none.
fn put<T: Pod>(list: &mut gpu::Dynamic, gpu: &Gpu, items: &[T]) -> List {
    list.write(gpu, bytemuck::cast_slice(items));
    let buffer = list.buffer().filter(|_| !list.is_empty())?;
    Some((buffer.clone(), items.len() as u32))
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
    /// The window's surface; `None` when drawing offscreen (tests).
    surface: Option<Surface>,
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
    cover: wgpu::TextureView,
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
    /// Draws the game's 2D layer over the finished frame.
    painter: gpu::Painter,
}

/// Every stage of the scene's shaders may read the frame's group.
const STAGES: wgpu::ShaderStages = wgpu::ShaderStages::VERTEX_FRAGMENT;

/// One thing in the frame's group.
fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: STAGES,
        ty,
        count: None,
    }
}

fn texture_entry(binding: u32, sample: wgpu::TextureSampleType) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::Texture {
        sample_type: sample,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    entry(binding, ty)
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
    let (points, faces) = mesh::icosphere(u32::from(subdivide));
    let points = points.iter().map(|p| [p.x, p.y, p.z, 0.0]);
    (points.collect(), faces.into_iter().flatten().collect())
}

impl Gfx {
    pub fn open(ctx: &window::Ctx) -> Result<Gfx, String> {
        let (gpu, surface) = Surface::open(
            ctx,
            &Options {
                label: "eyrie",
                ..Options::default()
            },
        )?;
        let format = surface.format();
        Gfx::new(gpu, format, Some(surface))
    }

    /// An offscreen renderer drawing frames in `format` on `gpu`.
    pub fn offscreen(gpu: Gpu, format: wgpu::TextureFormat) -> Result<Gfx, String> {
        Gfx::new(gpu, format, None)
    }

    /// The pipelines for frames in `format`.
    fn new(gpu: Gpu, format: wgpu::TextureFormat, surface: Option<Surface>) -> Result<Gfx, String> {
        let device = &gpu.device;
        let shader = |name: &str, body: &str| {
            gpu::wgsl::module(device, name, &[include_str!("common.wgsl"), body])
        };
        let land_m = shader("eyrie land", include_str!("land.wgsl"));
        let sky_m = shader("eyrie sky", include_str!("sky.wgsl"));
        let list_m = shader("eyrie lists", include_str!("lists.wgsl"));
        let post_m = shader("eyrie post", include_str!("post.wgsl"));
        let tree_m = shader("eyrie trees", include_str!("trees.wgsl"));

        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let puffs_entry = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let layout0 = layout(
            "eyrie frame",
            &[
                gpu::post::uniform_in(0, STAGES),
                texture_entry(1, RAW),
                texture_entry(2, RAW),
                texture_entry(3, FLOAT),
                texture_entry(4, FLOAT),
                entry(
                    5,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(6, puffs_entry),
                texture_entry(7, wgpu::TextureSampleType::Depth),
                entry(
                    8,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                ),
                texture_entry(9, FLOAT),
                texture_entry(10, FLOAT),
                texture_entry(11, FLOAT),
            ],
        );
        // What the passes after the scene read of it, in their fragments.
        let picture = |binding| gpu::post::picture(binding, true);
        let layout_depth = layout("eyrie scene depth", &[gpu::post::depth(0)]);
        let layout_post = layout("eyrie post", &[picture(0), picture(1), picture(2)]);
        let layout_sea = layout("eyrie sea", &[picture(0), gpu::post::depth(1)]);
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

        // (`_v`: how a list's vertices lie in its buffers.)
        let grid_v = [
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
        let vert_v = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vert>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
        }];
        let dot_v = [wgpu::VertexBufferLayout {
            array_stride: 16,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4],
        }];
        let tree_v = [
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
        let line_v = [wgpu::VertexBufferLayout {
            array_stride: 2 * std::mem::size_of::<Vert>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Float32x4, 2 => Float32x3, 3 => Float32x4
            ],
        }];
        let sprite_v = [wgpu::VertexBufferLayout {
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
        // How what is not solid is laid over the scene: added as light, or
        // blended by its own alpha (already multiplied in).
        let add = Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        });
        let pre = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        // What is drawn in the scene reads the frame's group, and the nearer
        // surface wins: a solid one writes its depth, one blended over the
        // scene only tests it. (A pipeline is labelled by its entry point.)
        let scene = |module, vs, fs, buffers, topology, blend: Option<wgpu::BlendState>| {
            let look = Look {
                label: vs,
                vs,
                fs: Some(fs),
                buffers,
                topology,
                color: Some((HDR, blend)),
                depth: Some((blend.is_none(), nearer, none)),
            };
            pipeline(device, module, &main_l, look)
        };
        // What casts a shadow: depth alone, into the sun's map.
        let shadow = |module, vs, buffers| {
            let look = Look {
                label: vs,
                vs,
                fs: None,
                buffers,
                topology: tri,
                color: None,
                depth: Some((true, wgpu::CompareFunction::LessEqual, caster)),
            };
            pipeline(device, module, &main_l, look)
        };
        // A pass over the whole picture: no vertices and no depth.
        let full = |module, layout, vs, fs, color| {
            let look = Look {
                label: fs,
                vs,
                fs: Some(fs),
                buffers: &[],
                topology: tri,
                color: Some(color),
                depth: None,
            };
            pipeline(device, module, layout, look)
        };
        let (opaque, over) = ((HDR, None), (HDR, pre));
        let pipes = Pipes {
            land: scene(&land_m, "vs_land", "fs_land", &grid_v, tri, None),
            land_shadow: shadow(&land_m, "vs_land_shadow", &grid_v),
            // The sea is blended over the scene and still writes its depth.
            sea: pipeline(
                device,
                &land_m,
                &sea_l,
                Look {
                    label: "sea",
                    vs: "vs_sea",
                    fs: Some("fs_sea"),
                    buffers: &[],
                    topology: strip,
                    color: Some((HDR, Some(wgpu::BlendState::ALPHA_BLENDING))),
                    depth: Some((true, nearer, none)),
                },
            ),
            // The sky is at the far plane: drawn only where nothing is.
            sky: pipeline(
                device,
                &sky_m,
                &main_l,
                Look {
                    label: "sky",
                    vs: "vs_full",
                    fs: Some("fs_sky"),
                    buffers: &[],
                    topology: tri,
                    color: Some(opaque),
                    depth: Some((false, gpu::depth::NEARER_OR_SAME, none)),
                },
            ),
            solid: scene(&list_m, "vs_list", "fs_solid", &vert_v, tri, None),
            ink: scene(&list_m, "vs_line", "fs_solid", &line_v, strip, None),
            glow: scene(&list_m, "vs_glow_line", "fs_glow", &line_v, strip, add),
            list_shadow: shadow(&list_m, "vs_list_shadow", &vert_v),
            dots: scene(&list_m, "vs_dot", "fs_dot", &dot_v, strip, pre),
            sprites: scene(&list_m, "vs_sprite", "fs_dot", &sprite_v, strip, pre),
            motes: scene(&list_m, "vs_mote", "fs_mote", &[], strip, pre),
            trees: scene(&tree_m, "vs_tree", "fs_tree", &tree_v, tri, None),
            trees_shadow: shadow(&tree_m, "vs_tree_shadow", &tree_v),
            rocks: scene(&tree_m, "vs_rock", "fs_rock", &tree_v, tri, None),
            rocks_shadow: shadow(&tree_m, "vs_rock_shadow", &tree_v),
            grass: scene(&tree_m, "vs_grass", "fs_tree", &[], tri, None),
            clouds: full(&sky_m, &clouds_l, "vs_full", "fs_clouds", opaque),
            cloud_mix: full(&post_m, &post_l, "vs_post", "fs_cloud_mix", over),
            bright: full(&post_m, &post_l, "vs_post", "fs_bright", opaque),
            blur: full(&post_m, &post_l, "vs_post", "fs_blur", opaque),
            post: full(&post_m, &post_l, "vs_post", "fs_post", (format, None)),
        };

        let uniform_size = std::mem::size_of::<Uniform>() as u64;
        let uniform = gpu::post::uniform_buffer(device, "eyrie frame", uniform_size);
        let puffs = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("eyrie cumulus"),
            size: (MAX_PUFFS * 16) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let smooth = gpu::post::sampler_linear(device, "eyrie smooth");
        let nearer_the_sun = wgpu::CompareFunction::LessEqual;
        let compare = gpu::shadow::sampler(device, "eyrie shadow", nearer_the_sun);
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
        let cover = gpu::texture(
            device,
            "eyrie cloud cover",
            [COVER as u32; 2],
            1,
            wgpu::TextureFormat::R8Unorm,
            read | wgpu::TextureUsages::COPY_DST,
        );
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
        let painter = gpu::Painter::new(device, format);
        Ok(Gfx {
            gpu,
            surface,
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
            painter,
        })
    }

    pub fn resized(&mut self, size: [u32; 2]) -> Result<(), String> {
        match &mut self.surface {
            Some(s) => Ok(s.resize(&self.gpu, size)?),
            None => Ok(()),
        }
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
        let group = |shadow: &wgpu::TextureView| {
            let view = wgpu::BindingResource::TextureView;
            let [a, b, c, d] = &views;
            let bound = [
                self.uniform.as_entire_binding(),
                view(a),
                view(b),
                view(c),
                view(d),
                wgpu::BindingResource::Sampler(&self.smooth),
                self.puffs.as_entire_binding(),
                view(shadow),
                wgpu::BindingResource::Sampler(&self.compare),
                view(&self.cover),
                view(&inner_sun),
                view(&outer_sun),
            ];
            gpu::post::bind(device, "eyrie frame", &self.layout0, &bound)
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
        // (A side of no pixels is made one.)
        let tex = |label, size, format, usage| gpu::texture(device, label, size, 1, format, usage);
        let read = wgpu::TextureUsages::TEXTURE_BINDING;
        let attach = read | wgpu::TextureUsages::RENDER_ATTACHMENT;
        let copy_src = attach | wgpu::TextureUsages::COPY_SRC;
        let copy_dst = read | wgpu::TextureUsages::COPY_DST;
        let depth_format = gpu::depth::FORMAT;
        let hdr = tex("eyrie hdr", size, HDR, copy_src);
        let depth = tex("eyrie depth", size, depth_format, copy_src);
        let hdr_copy = tex("eyrie scene for the sea", size, HDR, copy_dst);
        let depth_copy = tex("eyrie depth for the sea", size, depth_format, copy_dst);
        let bloom = tex("eyrie bloom", size.map(|v| v / 4), HDR, attach);
        // The wide bloom: the bloom blurred again at an eighth of the size.
        let wide = tex("eyrie wide bloom", size.map(|v| v / 8), HDR, attach);
        let clouds = tex("eyrie cumulus", size.map(|v| v.div_ceil(2)), HDR, attach);
        let view = wgpu::BindingResource::TextureView;
        let bind = |label, layout, views: &[wgpu::BindingResource]| {
            gpu::post::bind(device, label, layout, views)
        };
        // A pass after the scene reads three pictures; black where it has fewer.
        let post = |label, src, bloom, wide| {
            bind(
                label,
                &self.layout_post,
                &[view(src), view(bloom), view(wide)],
            )
        };
        let black = &self.black;
        self.targets = Some(Targets {
            size,
            sea_group: bind(
                "eyrie sea",
                &self.layout_sea,
                &[view(&hdr_copy), view(&depth_copy)],
            ),
            clouds_group: bind("eyrie scene depth", &self.layout_depth, &[view(&depth)]),
            cloud_mix_group: post("eyrie cumulus over the scene", &clouds, black, black),
            post_group: post("eyrie post", &hdr, &bloom, &wide),
            bright_group: post("eyrie post", &hdr, black, &wide),
            blur_group: post("eyrie post", &bloom, black, black),
            hdr,
            depth,
            hdr_copy,
            depth_copy,
            bloom,
            clouds,
            wide,
        });
    }

    /// Draws `shot` with `layer` (the game's 2D layer, in window pixels)
    /// on top.
    pub fn render(
        &mut self,
        ctx: &mut window::Ctx,
        shot: &Shot,
        layer: &gpu::Paint,
    ) -> Result<(), String> {
        let Some(surface) = &mut self.surface else {
            return Ok(());
        };
        let Some(frame) = surface.frame(&self.gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        let size = surface.size();
        self.draw(&frame.view, size, shot, layer)?;
        frame.present(&self.gpu);
        Ok(())
    }

    /// Draws `shot` and `layer` over it into `target`, `size` pixels.
    pub fn draw(
        &mut self,
        target: &wgpu::TextureView,
        size: [u32; 2],
        shot: &Shot,
        layer: &gpu::Paint,
    ) -> Result<(), String> {
        let Some(cam) = &shot.cam else {
            return Ok(());
        };
        // While a world's land bakes: open sea under the sky, with the 2D
        // layer over it as always.
        let land_key = shot.land.as_ref().map_or(self.empty.key, |l| l.key);
        if !self.land.as_ref().is_some_and(|l| l.key == land_key) {
            let land = shot.land.clone().unwrap_or_else(|| self.empty.clone());
            self.land_groups(&land)?;
        }
        self.targets(size);
        let (Some(t), Some(lt)) = (&self.targets, &self.land) else {
            return Ok(());
        };
        let gpu = &self.gpu;
        let [w, h] = size.map(|v| v as f32);
        let l = &shot.light;
        let focus = Vec3::from(shot.focus);
        let puff_count = shot.puffs.len().min(MAX_PUFFS) / HEAP * HEAP;
        let uniform = Uniform {
            view_proj: view_proj(cam, w / h.max(1.0)),
            cam: ext(cam.pos, shot.t),
            right: ext(cam.right, (cam.fov * 0.5).tan()),
            up: ext(cam.up, w / h.max(1.0)),
            fwd: ext(cam.fwd, 0.0),
            sun: v4(l.sun, l.day),
            sun_col: v4(l.sun_col, shot.exposure),
            ambient: v4(l.ambient, if shot.unshadowed_tris { 1.0 } else { 0.0 }),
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
                crate::world::HALF,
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
            weather: [shot.season as f32, 1.0, shot.grass, shot.mist],
            rock: v4(l.rock, l.snow),
            sand: v4(l.sand, 0.0),
            deck: shot.deck,
            shadow_vp: shadow_proj(Vec3::from(l.sun), focus),
        };
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        static BLANK_COVER: [u8; COVER * COVER] = [0u8; COVER * COVER];
        let cover: &[u8] = if shot.cover.len() == COVER * COVER {
            &shot.cover
        } else {
            &BLANK_COVER
        };
        gpu.queue.write_texture(
            self.cover.texture().as_image_copy(),
            cover,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(COVER as u32),
                rows_per_image: Some(COVER as u32),
            },
            self.cover.texture().size(),
        );
        if let Some(p) = shot.puffs.get(..puff_count)
            && !p.is_empty()
        {
            gpu.queue
                .write_buffer(&self.puffs, 0, bytemuck::cast_slice(p));
        }
        let rings: [[f32; 4]; LEVELS as usize] = std::array::from_fn(|lv| {
            let cell = FINEST * (1u32 << lv) as f32;
            let snap = |v: f32| (v / (2.0 * cell)).round() * 2.0 * cell;
            [snap(cam.pos.x), snap(cam.pos.z), cell, lv as f32]
        });
        gpu.queue
            .write_buffer(&self.rings, 0, bytemuck::cast_slice(&rings));
        let tris = put(&mut self.tris, gpu, &shot.tris);
        let ink = put(&mut self.ink, gpu, &shot.ink);
        let glow = put(&mut self.glow, gpu, &shot.glow);
        let dots = put(&mut self.dots, gpu, &shot.dots);
        let sprites = put(&mut self.sprites, gpu, &shot.sprites);
        let pipes = &self.pipes;
        // A list, if it holds anything: its triangles, or a quad to every
        // `quad` of its items (a line is two).
        let draw_list = |pass: &mut wgpu::RenderPass,
                         pipe: &wgpu::RenderPipeline,
                         list: &List,
                         quad: Option<u32>| {
            let Some((buffer, n)) = list else { return };
            pass.set_pipeline(pipe);
            pass.set_vertex_buffer(0, buffer.slice(..));
            match quad {
                Some(items) => pass.draw(0..4, 0..n / items.max(1)),
                None => pass.draw(0..*n, 0..1),
            }
        };

        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let black = Some(wgpu::Color::BLACK);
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
                          at: Vec3,
                          reach: f32,
                          view: Option<Vec3>| {
            let Some(buf) = &props.buf else {
                return;
            };
            pass.set_pipeline(pipe);
            pass.set_vertex_buffer(1, buf.slice(..));
            let half = crate::world::HALF;
            let reach2 = reach * reach;
            let flat_view = view.map(|fwd| {
                let flat = vec3(fwd.x, 0.0, fwd.z);
                (flat, -bake::TILE * 0.75 * flat.length())
            });
            let mut bound_detail: Option<bool> = None;
            for (k, &(start, n)) in props.tiles.iter().enumerate() {
                if n == 0 {
                    continue;
                }
                let (ti, tj) = (k % bake::TILES, k / bake::TILES);
                let cx = -half + (ti as f32 + 0.5) * bake::TILE;
                let cz = -half + (tj as f32 + 0.5) * bake::TILE;
                let dx = ((cx - at.x).abs() - bake::TILE * 0.5).max(0.0);
                let dz = ((cz - at.z).abs() - bake::TILE * 0.5).max(0.0);
                let d2 = dx * dx + dz * dz;
                if d2 >= reach2 {
                    continue;
                }
                if let Some((flat, limit)) = flat_view
                    && d2 > 0.0
                    && vec3(cx - at.x, 0.0, cz - at.z).dot(flat) < limit
                {
                    continue;
                }
                let near = d2.sqrt();
                let share = (900.0 / near.max(1.0)).clamp(0.3, 1.0);
                let n = ((n as f32 * share).ceil() as u32).min(n);
                let detail = near < DETAIL;
                let mesh = if detail { &meshes.0 } else { &meshes.1 };
                if bound_detail != Some(detail) {
                    pass.set_vertex_buffer(0, mesh.0.slice(..));
                    pass.set_index_buffer(mesh.1.slice(..), wgpu::IndexFormat::Uint32);
                    bound_detail = Some(detail);
                }
                pass.draw_indexed(0..mesh.2, 0, start..start + n);
            }
        };
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("eyrie shadow"),
                depth_stencil_attachment: Some(gpu::depth::cleared_to(&self.shadow, 1.0)),
                ..Default::default()
            });
            pass.set_bind_group(0, &lt.shadow, &[]);
            draw_land(&mut pass, &pipes.land_shadow);
            let woods = (&lt.woods, &self.tree);
            let rocks = (&lt.rocks, &self.rock);
            draw_props(
                &mut pass,
                &pipes.trees_shadow,
                woods,
                focus,
                SHADOW_REACH,
                None,
            );
            draw_props(
                &mut pass,
                &pipes.rocks_shadow,
                rocks,
                focus,
                SHADOW_REACH,
                None,
            );
            draw_list(&mut pass, &pipes.list_shadow, &tris, None);
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("eyrie scene"),
                color_attachments: &[Some(gpu::post::color(&t.hdr, black))],
                depth_stencil_attachment: Some(gpu::depth::cleared(&t.depth)),
                ..Default::default()
            });
            pass.set_bind_group(0, &lt.main, &[]);
            draw_list(&mut pass, &pipes.solid, &tris, None);
            draw_list(&mut pass, &pipes.ink, &ink, Some(2));
            let woods = (&lt.woods, &self.tree);
            let rocks = (&lt.rocks, &self.rock);
            draw_props(
                &mut pass,
                &pipes.trees,
                woods,
                cam.pos,
                2800.0,
                Some(cam.fwd),
            );
            draw_props(
                &mut pass,
                &pipes.rocks,
                rocks,
                cam.pos,
                1600.0,
                Some(cam.fwd),
            );
            if shot.grass > 0.0 {
                pass.set_pipeline(&pipes.grass);
                pass.draw(0..9, 0..GRASS);
            }
            draw_land(&mut pass, &pipes.land);
            pass.set_pipeline(&pipes.sky);
            pass.draw(0..3, 0..1);
        }
        // The sea reflects what was drawn before it: copy the scene and its
        // depth for its shader to read.
        for (from, to) in [(&t.hdr, &t.hdr_copy), (&t.depth, &t.depth_copy)] {
            let (from, to) = (from.texture(), to.texture());
            enc.copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), from.size());
        }
        {
            // Over the scene, and tested against the depth it left.
            let (load, store) = (wgpu::LoadOp::Load, wgpu::StoreOp::Store);
            let kept = wgpu::Operations { load, store };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("eyrie sea and air"),
                color_attachments: &[Some(gpu::post::color(&t.hdr, None))],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(kept),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &lt.main, &[]);
            pass.set_pipeline(&pipes.sea);
            pass.set_bind_group(1, &t.sea_group, &[]);
            pass.draw(0..4, 0..1);
            draw_list(&mut pass, &pipes.dots, &dots, Some(1));
            draw_list(&mut pass, &pipes.sprites, &sprites, Some(1));
            pass.set_pipeline(&pipes.motes);
            pass.draw(0..4, 0..MOTES);
            draw_list(&mut pass, &pipes.glow, &glow, Some(2));
        }
        // A pass over the whole of `target`: cleared to `clear`, or drawn
        // over what it holds.
        let full_pass = |enc: &mut wgpu::CommandEncoder,
                         target: &wgpu::TextureView,
                         clear: Option<wgpu::Color>,
                         pipe: &wgpu::RenderPipeline,
                         group: &wgpu::BindGroup| {
            let mut pass = gpu::post::pass(enc, "eyrie post", target, clear);
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &lt.main, &[]);
            pass.set_bind_group(1, group, &[]);
            pass.draw(0..3, 0..1);
        };
        if puff_count > 0 || shot.deck[2] > 0.0 {
            let clear = Some(wgpu::Color::TRANSPARENT);
            full_pass(&mut enc, &t.clouds, clear, &pipes.clouds, &t.clouds_group);
            full_pass(&mut enc, &t.hdr, None, &pipes.cloud_mix, &t.cloud_mix_group);
        }
        full_pass(&mut enc, &t.bloom, black, &pipes.bright, &t.bright_group);
        full_pass(&mut enc, &t.wide, black, &pipes.blur, &t.blur_group);
        full_pass(&mut enc, target, black, &pipes.post, &t.post_group);
        self.painter
            .draw(gpu, &mut enc, (target, size), None, &[layer]);
        gpu.queue.submit([enc.finish()]);
        gpu.check()?;
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::panic)]
mod tests {
    use super::*;
    use crate::scene::Scene;
    use crate::view::View;
    use crate::world::World;

    /// Every pipeline is made and a whole frame (land, sea, sky, cumulus,
    /// lists, bloom, finish, the 2D layer) drawn offscreen with no wgpu
    /// validation error. Skipped where there is no GPU.
    #[test]
    fn a_frame_draws_without_gpu_errors() {
        let Ok(gpu) = Gpu::headless(&Options::default()) else {
            println!("no GPU here: skipped");
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut gfx = Gfx::new(gpu.clone(), format, None).expect("eyrie's renderer");
        let size = [320u32, 180];
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test target"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view_tex = target.create_view(&Default::default());
        let world = World::new(7, 1);
        let mut view = View::new(7);
        let mut out = crate::layer::Layer::new(size[0] as usize, size[1] as usize);
        out.dim(4, 4, 120, 30);
        out.text(8, 8, 2, "EYRIE 0.5S", 0xFFC870);
        out.line_add((0.0, 0.0), (319.0, 179.0), 0x402000);
        let c = world.mouth();
        let scene = Scene {
            world: &world,
            cam: Cam::from_axes(
                vec3(c.x, world.surface(c.x, c.z + 400.0) + 30.0, c.z + 400.0),
                vec3(0.0, -0.3, -1.0),
                vec3(0.0, 1.0, 0.0),
                70.0,
            ),
            birds: &[],
            flock: &[],
            loose: &[],
            rings: &[],
            feathers: &[],
            speed: 60.0,
            stoop: 0.5,
            show_air: true,
            focus: vec3(c.x, 300.0, c.z),
            t: 1.0,
            dusk: 0.0,
        };
        view.bake_now(&world);
        view.render(out.w, out.h, &scene);
        assert!(!view.shot.puffs.is_empty() || world.thermals.is_empty());
        gfx.draw(&view_tex, size, &view.shot, &out.paint)
            .unwrap_or_else(|e| panic!("{e}"));
        // And while the land still bakes: the empty land.
        view.shot.land = None;
        gfx.draw(&view_tex, size, &view.shot, &out.paint)
            .unwrap_or_else(|e| panic!("{e}"));
        let _ = gpu.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        });
        gpu.check().unwrap_or_else(|e| panic!("{e}"));
    }

    /// Whole-frame cost on a real GPU, by part: the game's CPU drawing (the
    /// world's lists and the 2D layer's marks), the GPU frame waited for
    /// (every pass and the 2D layer), and the GPU frame without the clouds,
    /// the grass or the land. A timing run,
    /// not a check; run it alone on a quiet machine with a GPU:
    /// `cargo test --release -p eyrie gpu_frame_times -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gpu_frame_times() {
        use crate::game::{Game, Mode};
        use crate::species::{GOLDEN_EAGLE, PEREGRINE};
        use std::time::{Duration, Instant};
        use window::{Button, Headless, KeyCode};
        let Ok(gpu) = Gpu::headless(&Options::default()) else {
            println!("no GPU here: skipped");
            return;
        };
        println!("{} ({:?})", gpu.adapter.name, gpu.adapter.backend);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let wait = |gpu: &Gpu| {
            let _ = gpu.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            });
        };
        let ms = |t: Instant| t.elapsed().as_secs_f32() * 1000.0;
        for size in [[1280u32, 720], [1920, 1080]] {
            let mut gfx = Gfx::new(gpu.clone(), format, None).expect("eyrie's renderer");
            let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("timing target"),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let view = target.create_view(&Default::default());
            for (name, mode) in [
                ("menu", None),
                ("free", Some((Mode::Free, PEREGRINE))),
                ("dogfight", Some((Mode::Dogfight, GOLDEN_EAGLE))),
                ("campaign", Some((Mode::Campaign(0, 2), PEREGRINE))),
            ] {
                let config = window::Config {
                    size: [f64::from(size[0]), f64::from(size[1])],
                    ..crate::config()
                };
                let game = Game::new(
                    crate::game::DEFAULT_PROMPT.into(),
                    None,
                    crate::chip::Audio::silent(),
                );
                let Ok(mut h) = Headless::new(&config, game) else {
                    panic!("no headless runner");
                };
                h.hide(true);
                let step = |h: &mut Headless<Game>| {
                    h.frame(Duration::from_secs_f32(1.0 / 60.0))
                        .unwrap_or_else(|e| panic!("{e}"));
                };
                h.game_mut().bake_lands();
                h.input(|i| i.press(Button::Key(KeyCode::Escape)));
                step(&mut h);
                h.input(|i| i.release(Button::Key(KeyCode::Escape)));
                step(&mut h);
                if let Some((mode, sp)) = mode {
                    h.game_mut().start(mode, sp);
                }
                let mut out = crate::layer::Layer::new(size[0] as usize, size[1] as usize);
                let clock = Instant::now();
                while h.game_mut().draw_frame(&mut out).land.is_none()
                    && clock.elapsed() < Duration::from_secs(30)
                {
                    std::thread::sleep(Duration::from_millis(20));
                }
                for _ in 0..120 {
                    step(&mut h);
                }
                let shot = h.game_mut().draw_frame(&mut out);
                gfx.draw(&view, size, shot, &out.paint)
                    .unwrap_or_else(|e| panic!("{e}"));
                wait(&gpu);
                let mut rows = Vec::new();
                for _ in 0..240 {
                    step(&mut h);
                    let t = Instant::now();
                    let shot = h.game_mut().draw_frame(&mut out);
                    let cpu = ms(t);
                    let paint = &out.paint;
                    let mut gpu_ms = |shot: &Shot| {
                        let t = Instant::now();
                        gfx.draw(&view, size, shot, paint)
                            .unwrap_or_else(|e| panic!("{e}"));
                        wait(&gpu);
                        ms(t)
                    };
                    let full = gpu_ms(shot);
                    let (puffs, cover) = (
                        std::mem::take(&mut shot.puffs),
                        std::mem::take(&mut shot.cover),
                    );
                    let no_clouds = gpu_ms(shot);
                    (shot.puffs, shot.cover) = (puffs, cover);
                    let grass = std::mem::replace(&mut shot.grass, 0.0);
                    let no_grass = gpu_ms(shot);
                    shot.grass = grass;
                    let land = shot.land.take();
                    let no_land = gpu_ms(shot);
                    shot.land = land;
                    rows.push([cpu, full, no_clouds, no_grass, no_land]);
                }
                let shot = h.game_mut().draw_frame(&mut out);
                let stat = |k: usize| {
                    let mut v: Vec<f32> = rows.iter().filter_map(|r| r.get(k).copied()).collect();
                    v.sort_by(f32::total_cmp);
                    let at = |q: usize| v.get(v.len() * q / 100).copied().unwrap_or(0.0);
                    format!("{:5.2}/{:5.2}", at(50), at(95))
                };
                println!(
                    "{}x{} {name:9} cpu {}  gpu {}  -clouds {}  -grass {}  -land {}  ({} tris, {} puffs, grass {:.2})",
                    size[0],
                    size[1],
                    stat(0),
                    stat(1),
                    stat(2),
                    stat(3),
                    stat(4),
                    shot.tris.len() / 3,
                    shot.puffs.len(),
                    shot.grass,
                );
                gpu.check().unwrap_or_else(|e| panic!("{e}"));
            }
        }
    }

    #[test]
    fn every_shader_compiles() {
        for (name, body) in [
            ("land", include_str!("land.wgsl")),
            ("sky", include_str!("sky.wgsl")),
            ("lists", include_str!("lists.wgsl")),
            ("post", include_str!("post.wgsl")),
            ("trees", include_str!("trees.wgsl")),
        ] {
            let source = gpu::wgsl::join(&[include_str!("common.wgsl"), body]);
            gpu::wgsl::check(&source).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
}
