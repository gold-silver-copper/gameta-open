//! fjell's GPU side: two sun shadow cascades, an HDR pass (terrain in
//! rings of chunks, the frozen sea, forests and stones, rope and tools,
//! particles, falling snow, the sky), then a filmic tonemap, into the
//! picture the stage gives it.

pub mod gear;
mod meshes;

use crate::sets::fjell::chunks::{self, Builder, Key};
use crate::sets::fjell::sky::Sky;
use crate::sets::fjell::world::{Terrain, Tree};
use glam::{Mat4, Vec2, Vec3, Vec4};
use gpu::wgpu;
use gpu::{Gpu, GpuError};
use std::collections::{HashMap, HashSet};
use wgpu::util::DeviceExt;

pub use meshes::MeshVertex;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const SHADOW_SIZE: u32 = 2048;
/// How far round the eye each shadow cascade reaches (metres).
const CASCADES: [f32; 2] = [220.0, 4200.0];
/// How far either side of the eye along the sun's line the shadow maps hold
/// casters and the ground they fall on, beyond the cascade's own reach.
const SHADOW_DEPTH: f32 = 3000.0;

/// The shaders, as parts joined after the prelude.
const WORLD: [&str; 2] = [include_str!("hash.wgsl"), include_str!("world.wgsl")];
const SHADOW: [&str; 1] = [include_str!("shadow.wgsl")];
const POST: [&str; 2] = [include_str!("hash.wgsl"), include_str!("post.wgsl")];
/// Falling flakes at the height of a storm.
const SNOWFLAKES: u32 = 24000;
/// Chunk bytes sent to the GPU a frame, nearest first: 4 MB, some 78
/// chunks of 53.7 KB, more than the workers build in a frame, so the queue
/// empties every frame in play and only a new world's burst is spread over
/// frames, no frame copying more than this.
const CHUNK_BUDGET: usize = 4 << 20;
/// Room for the chunks a view wants (400) and the old ones kept while
/// they fill, before the buffer has to grow.
const CHUNK_SLOTS: u32 = 512;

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
    params: [f32; 4],
    screen: [f32; 4],
    /// The sun on screen (uv), how much of it shows, the shafts' colour scale.
    sun: [f32; 4],
    sun_color: [f32; 4],
}

/// One instance of a mesh: where, how big, turned how, its tint and snow.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    pub pos: [f32; 3],
    pub scale: f32,
    pub yaw: f32,
    pub tint: f32,
    pub snow: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GearInstance {
    /// Model to world, columns.
    pub model: [[f32; 4]; 4],
    pub tint: [f32; 4],
}

/// The gear meshes, in the order the renderer keeps them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Ski,
    Pole,
    Axe,
    Glove,
    Stone,
}

const PIECES: [Piece; 5] = [
    Piece::Ski,
    Piece::Pole,
    Piece::Axe,
    Piece::Glove,
    Piece::Stone,
];

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Particle {
    pub pos: [f32; 3],
    pub size: f32,
    pub color: [f32; 4],
}

/// Everything a frame shows.
pub struct Scene<'a> {
    /// Where it is seen from, roll and all.
    pub eye: view::Eye,
    pub fov: f32,
    pub sky: Sky,
    pub time: f32,
    pub rocks: &'a [Instance],
    pub gear: &'a [(Piece, GearInstance)],
    /// The rope's points, anchor to harness.
    pub rope: &'a [Vec3],
    /// Ski tracks behind the skier.
    pub tracks: &'a [gear::TrackPoint],
    /// The skiers' bodies, built this frame.
    pub body: &'a gear::Builder,
    /// The wool of the bodies (and the tint of the tracks).
    pub wool: [f32; 3],
    pub particles: &'a [Particle],
    /// A light in the clouds: where, and how bright (gunfire).
    pub flash: [f32; 4],
    /// 1: the sea is open dark water, not ice.
    pub water: f32,
    /// The sea's level: above 0 it floods the valleys.
    pub sea: f32,
    /// A wall of weather: past `haze[1]` metres the air thickens by
    /// `haze[0]` a metre (0: none).
    pub haze: [f32; 2],
    /// Times the exposure.
    pub exposure: f32,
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
    gear: wgpu::RenderPipeline,
    particle: wgpu::RenderPipeline,
    snow: wgpu::RenderPipeline,
    shadow_terrain: wgpu::RenderPipeline,
    shadow_mesh: wgpu::RenderPipeline,
    shadow_gear: wgpu::RenderPipeline,
    post: wgpu::RenderPipeline,
}

pub struct Renderer {
    pub gpu: Gpu,
    size: [u32; 2],
    pipes: Pipelines,
    globals: wgpu::Buffer,
    globals_bg: wgpu::BindGroup,
    shadow_views: Vec<wgpu::TextureView>,
    shadow_bufs: [wgpu::Buffer; 2],
    shadow_bgs: [wgpu::BindGroup; 2],
    post_buf: wgpu::Buffer,
    post_layout: wgpu::BindGroupLayout,
    linear: wgpu::Sampler,
    targets: Targets,
    /// The ground's meshes, each chunk's in a slot of one buffer.
    slots: gpu::Slots<chunks::Built>,
    chunks: HashMap<Key, Chunk>,
    builder: Builder,
    trees_dirty: bool,
    tree_mesh: Mesh,
    rock_mesh: Mesh,
    tree_instances: gpu::Dynamic,
    tree_count: u32,
    rock_instances: gpu::Dynamic,
    gear_meshes: [Mesh; 5],
    gear_instances: gpu::Dynamic,
    rope_vb: gpu::Dynamic,
    rope_ib: gpu::Dynamic,
    particles: gpu::Dynamic,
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
            label: Some("post"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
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
        let gear_attrs =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32];
        let gear_inst_attrs = wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4];
        let gear_bufs = [
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<gear::GearVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &gear_attrs,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GearInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &gear_inst_attrs,
            }),
        ];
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
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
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
            gear: pipe(
                "gear",
                &world_pl,
                &world,
                "vs_gear",
                Some(("fs_gear", HDR, None)),
                &gear_bufs,
                depth(true, ge),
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
                Some(("fs_particle", HDR, Some(premul))),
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
            shadow_gear: pipe(
                "shadow gear",
                &shadow_pl,
                &shadow,
                "vs_gear",
                None,
                &gear_bufs,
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
        let linear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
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
        let targets = make_targets(device, &post_layout, &post_buf, &linear, size);
        let slots = gpu::Slots::new(
            device,
            "chunks",
            chunks::VERTS as u32,
            &chunks::indices(),
            CHUNK_SLOTS,
        )?;
        let upload = |m: (Vec<MeshVertex>, Vec<u32>), label: &str| Mesh {
            vb: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(&m.0),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            ib: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(&m.1),
                usage: wgpu::BufferUsages::INDEX,
            }),
            count: m.1.len() as u32,
        };
        let upload_gear = |m: (Vec<gear::GearVertex>, Vec<u32>), label: &str| Mesh {
            vb: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(&m.0),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            ib: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(&m.1),
                usage: wgpu::BufferUsages::INDEX,
            }),
            count: m.1.len() as u32,
        };
        let gear_meshes = [
            upload_gear(gear::ski(), "ski"),
            upload_gear(gear::pole(), "pole"),
            upload_gear(gear::axe(), "axe"),
            upload_gear(gear::glove(), "glove"),
            upload_gear(gear::runestone(), "runestone"),
        ];
        let tree_mesh = upload(meshes::spruce(), "spruce");
        let rock_mesh = upload(meshes::rock(), "rock");
        let threads = std::thread::available_parallelism()
            .map_or(2, |n| n.get().saturating_sub(2).clamp(1, 4));
        let v = wgpu::BufferUsages::VERTEX;
        Ok(Renderer {
            tree_instances: gpu::Dynamic::new("trees", v),
            rock_instances: gpu::Dynamic::new("rocks", v),
            gear_meshes,
            gear_instances: gpu::Dynamic::new("gear", v),
            rope_vb: gpu::Dynamic::new("rope", v),
            rope_ib: gpu::Dynamic::new("rope idx", wgpu::BufferUsages::INDEX),
            particles: gpu::Dynamic::new("particles", v),
            gpu: gpu.clone(),
            size,
            pipes,
            globals,
            globals_bg,
            shadow_views,
            shadow_bufs,
            shadow_bgs,
            post_buf,
            post_layout,
            linear,
            targets,
            slots,
            chunks: HashMap::new(),
            builder: Builder::new(terrain, threads),
            trees_dirty: true,
            tree_mesh,
            rock_mesh,
            tree_count: 0,
        })
    }

    /// The picture is now `size`: the sized targets are made again.
    pub fn resize(&mut self, size: [u32; 2]) {
        if size == self.size {
            return;
        }
        self.size = size;
        self.targets = make_targets(
            &self.gpu.device,
            &self.post_layout,
            &self.post_buf,
            &self.linear,
            size,
        );
    }

    /// Whether every chunk wanted around `cam` is drawn.
    pub fn loaded(&self, cam: Vec3) -> bool {
        chunks::wanted(Vec2::new(cam.x, cam.z))
            .iter()
            .all(|k| self.chunks.contains_key(k))
    }

    /// Asks for the chunks around `cam`, takes in the finished ones and
    /// lets go of the ones no longer needed.
    pub fn stream(&mut self, cam: Vec3) {
        let eye = Vec2::new(cam.x, cam.z);
        let want = chunks::wanted(eye);
        let queued: HashSet<Key> = self.slots.queue().map(|b| b.key).collect();
        let slots = &self.slots;
        self.builder
            .request(&want, |k| slots.has(k) || queued.contains(&k));
        for b in self.builder.finished() {
            let key = b.key;
            if let Err(e) = self.slots.push(&self.gpu, key.distance(eye), b) {
                eprintln!("fjell: chunk {key:?} not drawn: {e}");
            }
        }
        self.slots.rank(|b| b.key.distance(eye));
        for b in self.slots.send(&self.gpu, CHUNK_BUDGET) {
            if !b.trees.is_empty() {
                self.trees_dirty = true;
            }
            self.chunks.insert(
                b.key,
                Chunk {
                    trees: b.trees,
                    min: b.min,
                    max: b.max,
                },
            );
        }
        let drawn: HashSet<Key> = self.chunks.keys().copied().collect();
        let keep = chunks::keep(&want, &drawn);
        self.slots.retain(&keep);
        let before = self.chunks.len();
        // trees go with their chunk
        self.chunks.retain(|k, _| keep(*k));
        if self.chunks.len() != before {
            self.trees_dirty = true;
        }
        if self.trees_dirty {
            self.trees_dirty = false;
            let mut inst: Vec<Instance> = Vec::new();
            for c in self.chunks.values() {
                for t in &c.trees {
                    inst.push(Instance {
                        pos: t.pos.to_array(),
                        scale: t.height,
                        yaw: t.yaw,
                        tint: t.tint,
                        snow: t.snow,
                    });
                }
            }
            self.tree_count = inst.len() as u32;
            self.tree_instances
                .write(&self.gpu, bytemuck::cast_slice(&inst));
        }
    }

    pub fn render(&mut self, target: &wgpu::TextureView, scene: &Scene) {
        let [w, h] = self.size;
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

        let g = Globals {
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
        // where the sun is on screen, for the shafts: fading out as it
        // leaves the view, sets or hides in the storm
        let sun_screen = {
            let c = view_proj * (scene.eye.pos + sky.sun * 1000.0).extend(1.0);
            if c.w > 0.0 {
                let ndc = c.truncate() / c.w;
                let uv = [ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5];
                let edge = 1.0 - ((ndc.x.abs().max(ndc.y.abs()) - 1.0) / 0.6).clamp(0.0, 1.0);
                let up = ((sky.sun.y + 0.02) / 0.1).clamp(0.0, 1.0);
                [uv[0], uv[1], edge * up * (1.0 - sky.storm), 0.0]
            } else {
                [0.5, 0.5, 0.0, 0.0]
            }
        };
        let exposure = (0.65 + 1.2 * (1.0 - sky.daylight)) * scene.exposure;
        q.write_buffer(
            &self.post_buf,
            0,
            bytemuck::bytes_of(&PostU {
                params: [exposure, 0.0, scene.time, 0.0],
                screen: [w as f32, h as f32, sky.storm, 0.0],
                sun: sun_screen,
                sun_color: [sky.sun_color.x, sky.sun_color.y, sky.sun_color.z, 0.0],
            }),
        );
        self.rock_instances
            .write(&self.gpu, bytemuck::cast_slice(scene.rocks));
        // gear: instances grouped by mesh, then the rope with no transform
        let mut gear_inst: Vec<GearInstance> = Vec::with_capacity(scene.gear.len() + 1);
        let mut ranges = [(0u32, 0u32); 5];
        for (range, piece) in ranges.iter_mut().zip(PIECES) {
            let start = gear_inst.len() as u32;
            gear_inst.extend(
                scene
                    .gear
                    .iter()
                    .filter(|(p, _)| *p == piece)
                    .map(|(_, g)| *g),
            );
            *range = (start, gear_inst.len() as u32);
        }
        let rope_at = gear_inst.len() as u32;
        // (The tint is the wool of the body drawn with the rope and tracks: undyed loden.)
        gear_inst.push(GearInstance {
            model: mat(Mat4::IDENTITY),
            tint: [scene.wool[0], scene.wool[1], scene.wool[2], 1.0],
        });
        let (mut rope_v, mut rope_i) = (Vec::new(), Vec::new());
        gear::rope(scene.rope, &mut rope_v, &mut rope_i);
        gear::tracks(scene.tracks, &mut rope_v, &mut rope_i);
        let first = rope_v.len() as u32;
        // (from here the body, then the unseen head: what throws the skier's shadow)
        let body_at = rope_i.len() as u32;
        rope_v.extend_from_slice(&scene.body.v);
        rope_i.extend(scene.body.i.iter().map(|i| i + first));
        let seen_end = rope_i.len() as u32;
        self.gear_instances
            .write(&self.gpu, bytemuck::cast_slice(&gear_inst));
        self.rope_vb.write(&self.gpu, bytemuck::cast_slice(&rope_v));
        self.rope_ib.write(&self.gpu, bytemuck::cast_slice(&rope_i));
        self.particles
            .write(&self.gpu, bytemuck::cast_slice(scene.particles));

        // the ground each pass draws: each cascade what lies within its
        // reach, the view what the frustum holds, finest first (the depth
        // test then skips most hidden fragments)
        let planes = frustum(view_proj);
        let eye = Vec2::new(scene.eye.pos.x, scene.eye.pos.z);
        self.slots.begin_draws();
        let cascades = CASCADES.map(|reach| {
            let near = self.chunks.iter().filter(|(_, ch)| {
                let centre = (ch.min + ch.max) * 0.5;
                let half = (ch.max - ch.min).length() * 0.5;
                Vec2::new(centre.x, centre.z).distance(eye) - half <= reach * 1.5
            });
            self.slots.pass(near.map(|(k, _)| *k))
        });
        let mut order: Vec<Key> = self
            .chunks
            .iter()
            .filter(|(_, ch)| visible(&planes, ch.min, ch.max))
            .map(|(k, _)| *k)
            .collect();
        order.sort_by_key(|k| k.level);
        let ground = self.slots.pass(order);
        self.slots.finish_draws(&self.gpu);
        let mut enc = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("fjell"),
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
            if c == 0 {
                // the skier: skis, poles, mittens (the gear meshes but the rune stone), body
                pass.set_pipeline(&self.pipes.shadow_gear);
                draw_gear(
                    &mut pass,
                    self.gear_meshes.iter().take(4),
                    &self.gear_instances,
                    &ranges,
                );
                if rope_i.len() as u32 > body_at
                    && let (Some(vb), Some(ib)) = (self.rope_vb.buffer(), self.rope_ib.buffer())
                {
                    pass.set_vertex_buffer(0, vb.slice(..));
                    pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(body_at..rope_i.len() as u32, 0, rope_at..rope_at + 1);
                }
                pass.set_pipeline(&self.pipes.shadow_mesh);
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
            pass.set_pipeline(&self.pipes.gear);
            draw_gear(&mut pass, &self.gear_meshes, &self.gear_instances, &ranges);
            if seen_end > 0
                && let (Some(vb), Some(ib)) = (self.rope_vb.buffer(), self.rope_ib.buffer())
            {
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..seen_end, 0, rope_at..rope_at + 1);
            }
            pass.set_pipeline(&self.pipes.sky);
            pass.draw(0..3, 0..1);
            if !scene.particles.is_empty()
                && let Some(b) = self.particles.buffer()
            {
                pass.set_pipeline(&self.pipes.particle);
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..6, 0..scene.particles.len() as u32);
            }
            let flakes = (SNOWFLAKES as f32 * (0.08 + 0.92 * sky.storm)) as u32;
            pass.set_pipeline(&self.pipes.snow);
            pass.draw(0..6, 0..flakes);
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

/// The gear `meshes`, each drawn for its `ranges` of the `inst`ances.
fn draw_gear<'a>(
    pass: &mut wgpu::RenderPass,
    meshes: impl IntoIterator<Item = &'a Mesh>,
    inst: &gpu::Dynamic,
    ranges: &[(u32, u32)],
) {
    let Some(inst) = inst.buffer() else {
        return;
    };
    pass.set_vertex_buffer(1, inst.slice(..));
    for (mesh, &(a, b)) in meshes.into_iter().zip(ranges) {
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
    linear: &wgpu::Sampler,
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
        label: Some("post"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: post.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&hdr),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(linear),
            },
        ],
    });
    Targets {
        hdr,
        depth,
        post_bg,
    }
}

fn frustum(m: Mat4) -> [Vec4; 5] {
    let r0 = m.row(0);
    let r1 = m.row(1);
    let r2 = m.row(2);
    let r3 = m.row(3);
    // reversed infinite depth: near is z <= w; no far plane
    [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r3 - r2]
}

fn visible(planes: &[Vec4; 5], min: Vec3, max: Vec3) -> bool {
    planes.iter().all(|p| {
        let v = Vec3::new(
            if p.x >= 0.0 { max.x } else { min.x },
            if p.y >= 0.0 { max.y } else { min.y },
            if p.z >= 0.0 { max.z } else { min.z },
        );
        p.truncate().dot(v) + p.w >= 0.0
    })
}
