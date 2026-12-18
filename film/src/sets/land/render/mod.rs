//! land's GPU side, fjell's renderer reshaped: two sun shadow cascades, an
//! HDR pass at the small picture's size (terrain in rings of chunks to a
//! far horizon, the sea, forests and stones, props as instanced meshes,
//! searchlight beams, particles, falling snow, the sky), then cathedra's
//! look: pressed to the palette and shown in big hard pixels.

use crate::sets::land::chunks::{self, Builder, Key, Square as _};
use crate::sets::land::palette;
use crate::sets::land::props::{self, PropVertex};
use crate::sets::land::sky::Sky;
use crate::sets::land::world::{Terrain, Tree};
use glam::{Mat4, Vec2, Vec3};
use gpu::wgpu;
use gpu::{Gpu, GpuError};
use std::collections::{HashMap, HashSet};
use wgpu::util::DeviceExt;

pub use fjell::render::{Instance, MeshVertex, Particle};

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const SHADOW_SIZE: u32 = 2048;
/// How far round the eye each shadow cascade reaches (metres).
const CASCADES: [f32; 2] = [220.0, 4200.0];
/// How far either side of the eye along the sun's line the shadow maps hold
/// casters and the ground they fall on, beyond the cascade's own reach.
const SHADOW_DEPTH: f32 = 3000.0;

/// The shaders, as parts joined after the prelude.
const WORLD: [&str; 2] = [fjell::render::HASH_WGSL, include_str!("world.wgsl")];
const SHADOW: [&str; 1] = [include_str!("shadow.wgsl")];
const POST: [&str; 1] = [include_str!("pixel.wgsl")];
/// Rows the small picture aims for.
const ROWS: f32 = 300.0;
/// The most lights a frame has.
pub const LIGHTS: usize = 16;
/// Falling flakes at the height of a storm.
const SNOWFLAKES: u32 = 24000;
/// Chunk bytes sent to the GPU a frame, nearest first: 4 MB, some 78
/// chunks of 53.7 KB, more than the workers build in a frame, so the queue
/// empties every frame in play and only a new world's burst is spread over
/// frames, no frame copying more than this.
const CHUNK_BUDGET: usize = 4 << 20;
/// Room for the chunks a view wants (400) and the old ones kept while
/// they fill, before the buffer has to grow.
const CHUNK_SLOTS: u32 = 640;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    shadow0: [[f32; 4]; 4],
    shadow1: [[f32; 4]; 4],
    cam_pos: [f32; 4],
    sun_dir: [f32; 4],
    sun_color: [f32; 4],
    zenith: [f32; 4],
    horizon: [f32; 4],
    wind: [f32; 4],
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    flash: [f32; 4],
    extra: [f32; 4],
    land: [f32; 4],
    fx: [f32; 4],
    cloud: [f32; 4],
    lights: [[f32; 4]; 2 * LIGHTS],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ShadowU {
    view_proj: [[f32; 4]; 4],
    wind: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PostU {
    /// Exposure, the pixel's side in screen pixels, colour kept, lift.
    tone: [f32; 4],
    /// The sun on the small picture (0..1), god rays, flare.
    sun: [f32; 4],
    /// The sun's colour, the picture's aspect.
    sun_color: [f32; 4],
    /// Beat pulse, lightning flash, dither, palette cycling.
    fx: [f32; 4],
    /// Time, far softening, 1 when the target takes linear colour.
    more: [f32; 4],
    palette: [[f32; 4]; 64],
}

/// The demoscene effects of a frame, each 0 to leave it out. `Default` is
/// the good look; a game sets the beat and flash fields frame by frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fx {
    /// The cloud deck: 0 none .. 1 the full deck (more is denser).
    pub clouds: f32,
    /// The deck's base and top, metres above the sea.
    pub cloud_base: f32,
    pub cloud_top: f32,
    /// How much of the sky the deck covers, 0..1 (a storm adds to it).
    pub cloud_cover: f32,
    /// How fast the deck drifts with the wind (times the wind).
    pub cloud_drift: f32,
    /// God rays from the sun, strongest low at dawn and dusk.
    pub rays: f32,
    /// The lens flare when the sun is on screen.
    pub flare: f32,
    /// Ordered dithering of the sky, air and cloud gradients.
    pub dither: f32,
    /// Palette cycling: water glitter, firelight, the aurora's shimmer.
    pub cycle: f32,
    /// A beat, 0..1: lifts the exposure and the clouds' rim light.
    pub pulse: f32,
    /// Lightning, 0..1: the clouds lit from inside, the eye opened.
    pub flash: f32,
    /// The far ranges softened a palette step (close shots), 0..1.
    pub dof: f32,
    /// The valley inversion: a lid of mist in the low ground at dawn.
    pub inversion: f32,
}

impl Default for Fx {
    fn default() -> Fx {
        Fx {
            clouds: 1.0,
            cloud_base: 1700.0,
            cloud_top: 2700.0,
            cloud_cover: 0.45,
            cloud_drift: 6.0,
            rays: 1.0,
            flare: 1.0,
            dither: 1.0,
            cycle: 1.0,
            pulse: 0.0,
            flash: 0.0,
            dof: 0.0,
            inversion: 1.0,
        }
    }
}

/// One prop drawn: which mesh of the library, model to world, its tint
/// (rgb times the paint, w times its own light).
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub mesh: usize,
    pub model: Mat4,
    pub tint: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct PropInstance {
    model: [[f32; 4]; 4],
    tint: [f32; 4],
}

/// A searchlight's beam: from, its half width there; to, its half width there; colour.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Beam {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub color: [f32; 4],
}

/// A light: where, how far it reaches, its colour.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub pos: Vec3,
    pub reach: f32,
    pub color: Vec3,
}

/// Everything a frame shows.
pub struct Scene<'a> {
    pub eye: view::Eye,
    pub fov: f32,
    pub sky: Sky,
    pub time: f32,
    pub rocks: &'a [Instance],
    pub props: &'a [Placed],
    pub beams: &'a [Beam],
    pub lights: &'a [Light],
    pub particles: &'a [Particle],
    /// A light in the clouds: where, and how bright (gunfire).
    pub flash: [f32; 4],
    /// 1: the sea is open water; 0 ice; below 0 buried in snow.
    pub water: f32,
    /// The sea's level.
    pub sea: f32,
    /// Past `haze[1]` metres the air thickens by `haze[0]` a metre.
    pub haze: [f32; 2],
    /// Snow cover 0..1, the snowline, the bare ground (0 grass .. 1 earth).
    pub snow: [f32; 3],
    pub exposure: f32,
    /// How much colour the picture keeps (1 all), and a lift of the darks.
    pub grade: [f32; 2],
}

/// A chunk drawn: what the renderer keeps of it beside its slot.
struct Chunk {
    trees: Vec<Tree>,
    min: Vec3,
    max: Vec3,
}

struct Mesh {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    count: u32,
}

struct Targets {
    hdr: wgpu::TextureView,
    depth: wgpu::TextureView,
    post_bg: wgpu::BindGroup,
}

struct Pipelines {
    terrain: wgpu::RenderPipeline,
    sea: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    mesh: wgpu::RenderPipeline,
    prop: wgpu::RenderPipeline,
    beam: wgpu::RenderPipeline,
    particle: wgpu::RenderPipeline,
    snow: wgpu::RenderPipeline,
    shadow_terrain: wgpu::RenderPipeline,
    shadow_mesh: wgpu::RenderPipeline,
    shadow_prop: wgpu::RenderPipeline,
    post: wgpu::RenderPipeline,
}

pub struct Renderer {
    pub gpu: Gpu,
    /// The effects of the next frame.
    pub fx: Fx,
    /// Whether the target decodes sRGB (the palette is written linear).
    srgb: bool,
    /// The screen's size, and the small picture's.
    size: [u32; 2],
    small: [u32; 2],
    pixel: u32,
    press: wgpu::TextureView,
    pipes: Pipelines,
    globals: wgpu::Buffer,
    globals_bg: wgpu::BindGroup,
    shadow_views: Vec<wgpu::TextureView>,
    shadow_bufs: [wgpu::Buffer; 2],
    shadow_bgs: [wgpu::BindGroup; 2],
    post_buf: wgpu::Buffer,
    post_layout: wgpu::BindGroupLayout,
    targets: Targets,
    /// The ground's meshes, each chunk's in a slot of one buffer.
    slots: gpu::Slots<chunks::Built>,
    chunks: HashMap<Key, Chunk>,
    drawn: Vec<Key>,
    builder: Builder,
    trees_dirty: bool,
    tree_mesh: Mesh,
    rock_mesh: Mesh,
    tree_instances: gpu::Dynamic,
    tree_count: u32,
    rock_instances: gpu::Dynamic,
    library: Vec<Mesh>,
    prop_instances: gpu::Dynamic,
    beams: gpu::Dynamic,
    particles: gpu::Dynamic,
    palette: [[f32; 4]; 64],
    keep_scratch: HashSet<Key>,
    tree_scratch: Vec<Instance>,
    prop_scratch: Vec<PropInstance>,
    prop_ranges: Vec<(u32, u32)>,
    prop_counts: Vec<u32>,
    order_scratch: Vec<Key>,
}

/// The small picture for a screen of `size`, and the side of the square
/// of screen pixels each of its pixels is shown as (cathedra's rule).
pub fn small(size: [u32; 2]) -> ([u32; 2], u32) {
    let k = ((size[1] as f32 / ROWS).round() as u32).max(1);
    (size.map(|v| v.div_ceil(k).max(1)), k)
}

fn mat(m: Mat4) -> [[f32; 4]; 4] {
    m.to_cols_array_2d()
}

impl Renderer {
    pub fn new(
        gpu: &Gpu,
        terrain: Terrain,
        format: wgpu::TextureFormat,
        size: [u32; 2],
        library: &[props::Mesh],
    ) -> Result<Renderer, GpuError> {
        let device = &gpu.device;

        let world = gpu::wgsl::module(device, "world", &WORLD);
        let shadow = gpu::wgsl::module(device, "shadow", &SHADOW);
        let post = gpu::wgsl::module(device, "post", &POST);

        let uniform_entry = |binding: u32, vis: wgpu::ShaderStages| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: vis,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let world_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world"),
            entries: &[
                uniform_entry(0, vf),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX)],
        });
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pixel"),
            entries: &[gpu::post::uniform(0), gpu::post::picture(1, false), gpu::post::picture(2, false)],
        });
        let layout = |l: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(l)],
                immediate_size: 0,
            })
        };
        let world_pl = layout(&world_layout);
        let shadow_pl = layout(&shadow_layout);
        let post_pl = layout(&post_layout);

        let terrain_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32, 3 => Float32, 4 => Float32, 5 => Float32, 6 => Float32];
        let terrain_buf = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<chunks::Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &terrain_attrs,
        };
        let mesh_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3];
        let inst_attrs = wgpu::vertex_attr_array![3 => Float32x3, 4 => Float32x4];
        let mesh_bufs = [
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<MeshVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &mesh_attrs,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &inst_attrs,
            }),
        ];
        let prop_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32];
        let prop_inst_attrs = wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4];
        let prop_bufs = [
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<PropVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &prop_attrs,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<PropInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &prop_inst_attrs,
            }),
        ];
        let beam_attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let beam_buf = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Beam>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &beam_attrs,
        };
        // (what is blended over keeps the picture's alpha: pixel.wgsl's tag)
        let keep = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let add = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: keep,
        };
        let part_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32x4];
        let part_buf = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Particle>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &part_attrs,
        };

        let depth = |write: bool, cmp: wgpu::CompareFunction| {
            Some(wgpu::DepthStencilState {
                format: gpu::depth::FORMAT,
                depth_write_enabled: Some(write),
                depth_compare: Some(cmp),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            })
        };
        let premul = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: keep,
        };
        let pipe = |label: &str,
                    pl: &wgpu::PipelineLayout,
                    module: &wgpu::ShaderModule,
                    vs: &str,
                    fs: Option<(&str, wgpu::TextureFormat, Option<wgpu::BlendState>)>,
                    buffers: &[Option<wgpu::VertexBufferLayout>],
                    depth_stencil: Option<wgpu::DepthStencilState>,
                    cull: Option<wgpu::Face>| {
            let targets = fs.map(|(_, format, blend)| {
                [Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })]
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(pl),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers,
                },
                fragment: match (&fs, &targets) {
                    (Some((entry, _, _)), Some(t)) => Some(wgpu::FragmentState {
                        module,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        targets: t,
                    }),
                    _ => None,
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let ge = wgpu::CompareFunction::GreaterEqual;
        let shadow_depth = Some(wgpu::DepthStencilState {
            format: gpu::depth::FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState {
                constant: 2,
                slope_scale: 2.0,
                clamp: 0.0,
            },
        });
        let pipes = Pipelines {
            terrain: pipe(
                "terrain",
                &world_pl,
                &world,
                "vs_terrain",
                Some(("fs_terrain", HDR, None)),
                &[Some(terrain_buf.clone())],
                depth(true, ge),
                None,
            ),
            sea: pipe(
                "sea",
                &world_pl,
                &world,
                "vs_sea",
                Some(("fs_sea", HDR, None)),
                &[],
                depth(true, ge),
                None,
            ),
            sky: pipe(
                "sky",
                &world_pl,
                &world,
                "vs_sky",
                Some(("fs_sky", HDR, None)),
                &[],
                depth(false, wgpu::CompareFunction::Equal),
                None,
            ),
            mesh: pipe(
                "mesh",
                &world_pl,
                &world,
                "vs_mesh",
                Some(("fs_mesh", HDR, None)),
                &mesh_bufs,
                depth(true, ge),
                None,
            ),
            prop: pipe(
                "prop",
                &world_pl,
                &world,
                "vs_prop",
                Some(("fs_prop", HDR, None)),
                &prop_bufs,
                depth(true, ge),
                None,
            ),
            beam: pipe(
                "beam",
                &world_pl,
                &world,
                "vs_beam",
                Some(("fs_beam", HDR, Some(add))),
                &[Some(beam_buf)],
                depth(false, ge),
                None,
            ),
            particle: pipe(
                "particle",
                &world_pl,
                &world,
                "vs_particle",
                Some(("fs_particle", HDR, Some(premul))),
                &[Some(part_buf)],
                depth(false, ge),
                None,
            ),
            snow: pipe(
                "snow",
                &world_pl,
                &world,
                "vs_snow",
                Some(("fs_flake", HDR, Some(premul))),
                &[],
                depth(false, ge),
                None,
            ),
            shadow_terrain: pipe(
                "shadow terrain",
                &shadow_pl,
                &shadow,
                "vs_terrain",
                None,
                &[Some(terrain_buf)],
                shadow_depth.clone(),
                None,
            ),
            shadow_mesh: pipe(
                "shadow mesh",
                &shadow_pl,
                &shadow,
                "vs_mesh",
                None,
                &mesh_bufs,
                shadow_depth.clone(),
                None,
            ),
            shadow_prop: pipe(
                "shadow prop",
                &shadow_pl,
                &shadow,
                "vs_prop",
                None,
                &prop_bufs,
                shadow_depth,
                None,
            ),
            post: pipe(
                "post",
                &post_pl,
                &post,
                "vs",
                Some(("fs", format, None)),
                &[],
                None,
                None,
            ),
        };

        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let gpu::shadow::Map {
            all: shadow_all,
            layers: shadow_views,
        } = gpu::shadow::map(device, "shadow", SHADOW_SIZE, 2);
        let compare = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let globals_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("world"),
            layout: &world_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_all),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&compare),
                },
            ],
        });
        let make_shadow_buf = || {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("shadow u"),
                size: std::mem::size_of::<ShadowU>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let shadow_bufs = [make_shadow_buf(), make_shadow_buf()];
        let sbg = |b: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shadow"),
                layout: &shadow_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: b.as_entire_binding(),
                }],
            })
        };
        let shadow_bgs = [sbg(&shadow_bufs[0]), sbg(&shadow_bufs[1])];
        let post_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("post u"),
            size: std::mem::size_of::<PostU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // The palette's own bytes come out of the table as they went in.
        let press_format = if format.is_srgb() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        let press = gpu::texture_with(gpu, "press", [palette::PRESS * palette::PRESS, palette::PRESS], press_format, &palette::press())?;
        let (small_size, pixel) = small(size);
        let targets = make_targets(device, &post_layout, &post_buf, &press, small_size);
        let slots = gpu::Slots::new(
            device,
            "chunks",
            chunks::VERTS as u32,
            &chunks::indices(),
            CHUNK_SLOTS,
        )?;
        let upload = |m: ::mesh::Mesh<MeshVertex>, label: &str| Mesh {
            vb: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(&m.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            ib: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(&m.indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            count: m.indices.len() as u32,
        };
        let library = library
            .iter()
            .enumerate()
            .map(|(k, m)| Mesh {
                vb: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(&format!("prop {k}")),
                    contents: bytemuck::cast_slice(&m.v),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                ib: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(&format!("prop {k}")),
                    contents: bytemuck::cast_slice(&m.i),
                    usage: wgpu::BufferUsages::INDEX,
                }),
                count: m.i.len() as u32,
            })
            .collect();
        let tree_mesh = upload(fjell::render::meshes::spruce(), "spruce");
        let rock_mesh = upload(fjell::render::meshes::rock(), "rock");
        let threads = std::thread::available_parallelism()
            .map_or(2, |n| n.get().saturating_sub(2).clamp(1, 4));
        let v = wgpu::BufferUsages::VERTEX;
        Ok(Renderer {
            fx: Fx::default(),
            srgb: format.is_srgb(),
            tree_instances: gpu::Dynamic::new("trees", v),
            rock_instances: gpu::Dynamic::new("rocks", v),
            library,
            prop_instances: gpu::Dynamic::new("props", v),
            beams: gpu::Dynamic::new("beams", v),
            particles: gpu::Dynamic::new("particles", v),
            gpu: gpu.clone(),
            size,
            small: small_size,
            pixel,
            pipes,
            globals,
            globals_bg,
            shadow_views,
            shadow_bufs,
            shadow_bgs,
            post_buf,
            post_layout,
            press,
            targets,
            slots,
            chunks: HashMap::new(),
            drawn: Vec::new(),
            builder: Builder::new(terrain, threads),
            trees_dirty: true,
            tree_mesh,
            rock_mesh,
            tree_count: 0,
            palette: palette::colours(),
            keep_scratch: HashSet::new(),
            tree_scratch: Vec::new(),
            prop_scratch: Vec::new(),
            prop_ranges: Vec::new(),
            prop_counts: Vec::new(),
            order_scratch: Vec::new(),
        })
    }

    /// The picture is now `size`: the sized targets are made again.
    pub fn resize(&mut self, size: [u32; 2]) {
        if size == self.size {
            return;
        }
        self.size = size;
        (self.small, self.pixel) = small(size);
        self.targets = make_targets(&self.gpu.device, &self.post_layout, &self.post_buf, &self.press, self.small);
    }

    /// Whether every chunk wanted around `cam` is drawn.
    pub fn loaded(&self, cam: Vec3) -> bool {
        let eye = Vec2::new(cam.x, cam.z);
        chunks::select(eye, |k| self.chunks.contains_key(&k))
            .wanted
            .is_empty()
    }

    /// Asks for the chunks around `cam`, takes in the finished ones and
    /// lets go of the ones no longer needed.
    pub fn stream(&mut self, cam: Vec3) {
        let eye = Vec2::new(cam.x, cam.z);
        for b in self.builder.finished() {
            let key = b.key;
            if let Err(e) = self.slots.push(&self.gpu, key.distance(eye), b) {
                eprintln!("land: chunk {key:?} not drawn: {e}");
                self.builder.failed(key);
            }
        }
        self.slots.rank(|b| b.key.distance(eye));
        for b in self.slots.send(&self.gpu, CHUNK_BUDGET) {
            self.chunks.insert(
                b.key,
                Chunk {
                    trees: b.trees,
                    min: b.min,
                    max: b.max,
                },
            );
        }
        let sent = &self.chunks;
        let chosen = chunks::select(eye, |k| sent.contains_key(&k));
        let slots = &self.slots;
        self.builder.request(&chosen.wanted, |k| slots.is_queued(k));
        self.keep_scratch.clear();
        self.keep_scratch.extend(chosen.visited.iter().copied());
        self.keep_scratch.extend(chosen.drawn.iter().filter_map(|k| k.children()).flatten());
        let keep = &self.keep_scratch;
        self.slots.retain(|k| keep.contains(&k));
        self.chunks.retain(|k, _| keep.contains(k));
        if chosen.drawn != self.drawn {
            self.trees_dirty = true;
            self.drawn = chosen.drawn;
        }
        if self.trees_dirty {
            self.trees_dirty = false;
            self.tree_scratch.clear();
            self.tree_scratch.extend(
                self.drawn
                    .iter()
                    .filter_map(|k| self.chunks.get(k))
                    .flat_map(|c| &c.trees)
                    .map(|t| Instance {
                        pos: t.pos.to_array(),
                        scale: t.height,
                        yaw: t.yaw,
                        tint: t.tint,
                        snow: t.snow,
                    }),
            );
            self.tree_count = self.tree_scratch.len() as u32;
            self.tree_instances
                .write(&self.gpu, bytemuck::cast_slice(&self.tree_scratch));
        }
    }

    pub fn render(&mut self, target: &wgpu::TextureView, scene: &Scene) {
        let [w, h] = self.small;
        let aspect = w.max(1) as f32 / h.max(1) as f32;
        let fwd = scene.eye.forward();
        let up = scene.eye.up();
        let right = fwd.cross(up).normalize_or(scene.eye.right());
        let view = scene.eye.view();
        let proj = gpu::depth::projection(scene.fov, aspect, 0.05);
        let view_proj = proj * view;
        let sky = &scene.sky;
        let sun = if sky.sun.y > 0.02 {
            sky.sun
        } else {
            Vec3::new(sky.sun.x, 0.02, sky.sun.z).normalize_or(Vec3::Y)
        };
        // Each cascade's ball sits SHADOW_DEPTH beyond the eye, so the map
        // holds SHADOW_DEPTH either side of it along the sun's line.
        let shadow_mats = CASCADES.map(|r| {
            let centre = scene.eye.pos - sun * SHADOW_DEPTH;
            gpu::shadow::sun_view(centre, sun, r, SHADOW_SIZE, 2.0 * SHADOW_DEPTH).view_proj
        });

        let fx = self.fx;
        let smooth = |a: f32, b: f32, x: f32| {
            let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        // how low and golden the sun is: rays and the inversion want it
        let low = (1.0 - smooth(0.04, 0.4, sky.sun.y)) * (1.0 - sky.storm);
        let dawn = low * smooth(0.3, 0.4, sky.daylight);
        let g = Globals {
            fx: [fx.pulse, fx.flash, fx.cloud_drift, fx.inversion * dawn],
            cloud: [
                scene.sea + fx.cloud_base,
                scene.sea + fx.cloud_top.max(fx.cloud_base + 50.0),
                (fx.cloud_cover + 0.35 * sky.storm).clamp(0.0, 1.0),
                fx.clouds,
            ],
            view_proj: mat(view_proj),
            inv_view_proj: mat(view_proj.inverse()),
            shadow0: mat(shadow_mats[0]),
            shadow1: mat(shadow_mats[1]),
            cam_pos: [
                scene.eye.pos.x,
                scene.eye.pos.y,
                scene.eye.pos.z,
                scene.time,
            ],
            sun_dir: [sky.sun.x, sky.sun.y, sky.sun.z, sky.daylight],
            sun_color: [sky.sun_color.x, sky.sun_color.y, sky.sun_color.z, sky.storm],
            zenith: [sky.zenith.x, sky.zenith.y, sky.zenith.z, sky.aurora],
            horizon: [sky.horizon.x, sky.horizon.y, sky.horizon.z, sky.fog],
            wind: [sky.wind.x, sky.wind.y, sky.storm, 0.0],
            cam_right: [right.x, right.y, right.z, 0.0],
            cam_up: [up.x, up.y, up.z, 0.0],
            flash: scene.flash,
            extra: [scene.water, scene.sea, scene.haze[0], scene.haze[1]],
            land: [scene.snow[0], scene.snow[1], scene.lights.len().min(LIGHTS) as f32, scene.snow[2]],
            lights: {
                let mut l = [[0.0; 4]; 2 * LIGHTS];
                for (k, light) in scene.lights.iter().take(LIGHTS).enumerate() {
                    if let Some(a) = l.get_mut(2 * k) {
                        *a = [light.pos.x, light.pos.y, light.pos.z, light.reach];
                    }
                    if let Some(c) = l.get_mut(2 * k + 1) {
                        *c = [light.color.x, light.color.y, light.color.z, 0.0];
                    }
                }
                l
            },
        };
        let q = &self.gpu.queue;
        q.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));
        for (buf, m) in self.shadow_bufs.iter().zip(shadow_mats) {
            q.write_buffer(
                buf,
                0,
                bytemuck::bytes_of(&ShadowU {
                    view_proj: mat(m),
                    wind: [sky.wind.x, sky.wind.y, 0.0, 0.0],
                }),
            );
        }
        // the eye opens and narrows in eighths, as cathedra's does
        let exposure = (((0.65 + 1.2 * (1.0 - sky.daylight)) * scene.exposure) / 0.125).round() * 0.125;
        q.write_buffer(
            &self.post_buf,
            0,
            bytemuck::bytes_of(&PostU {
                tone: [exposure, self.pixel as f32, scene.grade[0], scene.grade[1]],
                sun: {
                    // the sun (or moon) on the small picture, if before the eye
                    let c = view_proj * (scene.eye.pos + sky.sun * 10000.0).extend(1.0);
                    let s = Vec2::new(c.x, c.y) / c.w.max(1e-4);
                    let uv = Vec2::new(s.x * 0.5 + 0.5, 0.5 - s.y * 0.5);
                    let ahead = if c.w > 0.0 { 1.0 } else { 0.0 };
                    // rays from just off the edge still fall in; the flare wants the disc in view
                    let edge = (uv - Vec2::splat(0.5)).abs().max_element();
                    let near = ahead * (1.0 - smooth(0.6, 1.1, edge));
                    let inside = ahead * (1.0 - smooth(0.45, 0.5, edge));
                    let light = (sky.daylight * 2.0 + 0.15).min(1.0) * (1.0 - sky.storm);
                    [uv.x, uv.y, fx.rays * near * light * (0.3 + 0.7 * low), fx.flare * inside * light]
                },
                sun_color: [sky.sun_color.x, sky.sun_color.y, sky.sun_color.z, aspect],
                fx: [fx.pulse, fx.flash, fx.dither, fx.cycle],
                more: [scene.time, fx.dof, if self.srgb { 1.0 } else { 0.0 }, 0.0],
                palette: self.palette,
            }),
        );
        self.rock_instances
            .write(&self.gpu, bytemuck::cast_slice(scene.rocks));
        // props: instances grouped by mesh in O(M + N) with reusable scratch
        self.prop_counts.clear();
        self.prop_counts.resize(self.library.len(), 0);
        for p in scene.props {
            if let Some(c) = self.prop_counts.get_mut(p.mesh) {
                *c += 1;
            }
        }
        self.prop_ranges.clear();
        let mut total = 0u32;
        for c in &mut self.prop_counts {
            let start = total;
            total += *c;
            self.prop_ranges.push((start, total));
            *c = start;
        }
        self.prop_scratch.resize(total as usize, bytemuck::Zeroable::zeroed());
        for p in scene.props {
            if let Some(cursor) = self.prop_counts.get_mut(p.mesh) {
                if let Some(slot) = self.prop_scratch.get_mut(*cursor as usize) {
                    *slot = PropInstance { model: mat(p.model), tint: p.tint };
                }
                *cursor += 1;
            }
        }
        self.prop_instances.write(&self.gpu, bytemuck::cast_slice(&self.prop_scratch));
        self.beams.write(&self.gpu, bytemuck::cast_slice(scene.beams));
        self.particles
            .write(&self.gpu, bytemuck::cast_slice(scene.particles));

        // the ground each pass draws: each cascade what lies within its
        // reach, the view what the frustum holds, finest first (the depth
        // test then skips most hidden fragments)
        let view = ::mesh::Frustum::new(view_proj);
        let eye = Vec2::new(scene.eye.pos.x, scene.eye.pos.z);
        self.slots.begin_draws();
        let chunks = &self.chunks;
        let cascades = CASCADES.map(|reach| {
            let near = self.drawn.iter().copied().filter(|k| {
                chunks.get(k).is_some_and(|ch| {
                    let centre = (ch.min + ch.max) * 0.5;
                    let half = (ch.max - ch.min).length() * 0.5;
                    Vec2::new(centre.x, centre.z).distance(eye) - half <= reach * 1.5
                })
            });
            self.slots.pass(near)
        });
        self.order_scratch.clear();
        self.order_scratch.extend(
            self.drawn
                .iter()
                .copied()
                .filter(|k| chunks.get(k).is_some_and(|ch| view.sees_box(ch.min, ch.max))),
        );
        self.order_scratch.sort_by_key(|k| k.level);
        let ground = self.slots.pass(self.order_scratch.iter().copied());
        self.slots.finish_draws(&self.gpu);
        let mut enc = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("land"),
            });

        // the sun's two cascades
        for (c, view) in self.shadow_views.iter().enumerate() {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            let Some(bg) = self.shadow_bgs.get(c) else {
                continue;
            };
            pass.set_bind_group(0, bg, &[]);
            pass.set_pipeline(&self.pipes.shadow_terrain);
            if let Some(&near) = cascades.get(c) {
                self.slots.draw(&mut pass, near);
            }
            pass.set_pipeline(&self.pipes.shadow_prop);
            draw_props(&mut pass, &self.library, &self.prop_instances, &self.prop_ranges);
            if c == 0 {
                pass.set_pipeline(&self.pipes.shadow_mesh);
                draw_mesh(&mut pass, &self.tree_mesh, &self.tree_instances, self.tree_count);
                draw_mesh(&mut pass, &self.rock_mesh, &self.rock_instances, scene.rocks.len() as u32);
            }
        }

        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("world"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.hdr,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.globals_bg, &[]);
            pass.set_pipeline(&self.pipes.terrain);
            self.slots.draw(&mut pass, ground);
            pass.set_pipeline(&self.pipes.mesh);
            draw_mesh(
                &mut pass,
                &self.tree_mesh,
                &self.tree_instances,
                self.tree_count,
            );
            draw_mesh(
                &mut pass,
                &self.rock_mesh,
                &self.rock_instances,
                scene.rocks.len() as u32,
            );
            pass.set_pipeline(&self.pipes.sea);
            pass.draw(0..6, 0..1);
            pass.set_pipeline(&self.pipes.prop);
            draw_props(&mut pass, &self.library, &self.prop_instances, &self.prop_ranges);
            pass.set_pipeline(&self.pipes.sky);
            pass.draw(0..3, 0..1);
            if !scene.beams.is_empty()
                && let Some(b) = self.beams.buffer()
            {
                pass.set_pipeline(&self.pipes.beam);
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..6, 0..scene.beams.len() as u32);
            }
            if !scene.particles.is_empty()
                && let Some(b) = self.particles.buffer()
            {
                pass.set_pipeline(&self.pipes.particle);
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..6, 0..scene.particles.len() as u32);
            }
            let flakes = (SNOWFLAKES as f32 * sky.storm) as u32;
            if flakes > 0 {
                pass.set_pipeline(&self.pipes.snow);
                pass.draw(0..6, 0..flakes);
            }
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post"),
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
            pass.set_pipeline(&self.pipes.post);
            pass.set_bind_group(0, &self.targets.post_bg, &[]);
            pass.draw(0..3, 0..1);
        }
        self.gpu.queue.submit([enc.finish()]);
    }
}

fn draw_mesh(pass: &mut wgpu::RenderPass, mesh: &Mesh, inst: &gpu::Dynamic, count: u32) {
    let Some(inst) = inst.buffer().filter(|_| count > 0) else {
        return;
    };
    pass.set_vertex_buffer(0, mesh.vb.slice(..));
    pass.set_vertex_buffer(1, inst.slice(..));
    pass.set_index_buffer(mesh.ib.slice(..), wgpu::IndexFormat::Uint32);
    pass.draw_indexed(0..mesh.count, 0, 0..count);
}

/// The props' `meshes`, each drawn for its `ranges` of the `inst`ances.
fn draw_props(pass: &mut wgpu::RenderPass, meshes: &[Mesh], inst: &gpu::Dynamic, ranges: &[(u32, u32)]) {
    let Some(inst) = inst.buffer() else {
        return;
    };
    pass.set_vertex_buffer(1, inst.slice(..));
    for (mesh, &(a, b)) in meshes.iter().zip(ranges) {
        if b > a {
            pass.set_vertex_buffer(0, mesh.vb.slice(..));
            pass.set_index_buffer(mesh.ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.count, 0, a..b);
        }
    }
}

fn make_targets(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    post: &wgpu::Buffer,
    press: &wgpu::TextureView,
    size: [u32; 2],
) -> Targets {
    let hdr = gpu::texture(
        device,
        "hdr",
        size,
        1,
        HDR,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
    );
    let depth = gpu::depth::texture(device, size, 1, wgpu::TextureUsages::empty());
    let post_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("pixel"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: post.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&hdr) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(press) },
        ],
    });
    Targets { hdr, depth, post_bg }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shaders_compile() -> Result<(), String> {
        for parts in [&super::WORLD[..], &super::SHADOW[..], &super::POST[..]] {
            gpu::wgsl::check(&gpu::wgsl::join(parts))?;
        }
        Ok(())
    }
}

