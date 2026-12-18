//! fjell's GPU side: two sun shadow cascades, an HDR pass (terrain in
//! rings of chunks, the frozen sea, forests and stones, rope and tools,
//! particles, falling snow, the sky), then a filmic tonemap and the HUD.

pub mod gear;
pub mod meshes;

use crate::chunks::{self, Builder, Key, Square as _};
use crate::sky::Sky;
use crate::world::{Terrain, Tree};
use glam::{Mat4, Vec2, Vec3};
use gpu::wgpu;
use gpu::{Gpu, GpuError, Paint, Painter, Surface};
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
pub const HASH_WGSL: &str = include_str!("hash.wgsl");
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

/// Optional atmosphere and surface overrides for a frame (defaults match
/// the game's normal frozen-fjord world).
#[derive(Clone, Copy, Debug)]
pub struct Extra {
    /// The wool colour of the bodies drawn with the rope and tracks.
    pub wool: [f32; 3],
    /// A point light in the clouds/air: world position and brightness (0: none).
    pub flash: [f32; 4],
    /// Sea state: 0 frozen fjord ice, 1 open dark water, -1 snow-buried plain.
    pub water: f32,
    /// The sea's level in metres (above 0 it floods the valleys).
    pub sea: f32,
    /// Extra distance fog wall: [density per metre, start distance in metres].
    pub haze: [f32; 2],
    /// Multiplier on exposure.
    pub exposure: f32,
}

impl Default for Extra {
    fn default() -> Extra {
        let [r, g, b, _] = crate::game::LODEN;
        Extra {
            wool: [r, g, b],
            flash: [0.0; 4],
            water: 0.0,
            sea: 0.0,
            haze: [0.0; 2],
            exposure: 1.0,
        }
    }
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
    /// The skier's own body, built this frame.
    pub body: &'a gear::Builder,
    /// What of the body throws a shadow but is not drawn (the head the view is in).
    pub unseen: &'a gear::Builder,
    /// A scripted run's switch: shade the skier point by point, as before.
    pub point_shade: bool,
    pub particles: &'a [Particle],
    pub danger: f32,
    pub hurt: f32,
    pub cold: f32,
    pub hud: &'a Paint,
    pub extra: Extra,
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
    surface: Option<Surface>,
    format: wgpu::TextureFormat,
    size: [u32; 2],
    painter: Painter,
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
    /// The chunks drawn this frame: they cover the ground once.
    drawn: Vec<Key>,
    builder: Builder,
    trees_dirty: bool,
    tree_mesh: Mesh,
    rock_mesh: Mesh,
    tree_instances: gpu::Dynamic,
    rock_instances: gpu::Dynamic,
    gear_meshes: [Mesh; 5],
    gear_instances: gpu::Dynamic,
    rope_vb: gpu::Dynamic,
    rope_ib: gpu::Dynamic,
    particles: gpu::Dynamic,
    keep: HashSet<Key>,
    gear_scratch: Vec<GearInstance>,
    rope_v: Vec<gear::GearVertex>,
    rope_i: Vec<u32>,
}

/// The chunks' builder for a world, on the threads the game can spare.
fn builder(terrain: Terrain) -> Builder {
    let threads =
        std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2).clamp(1, 4));
    Builder::new(terrain, threads)
}

fn mat(m: Mat4) -> [[f32; 4]; 4] {
    m.to_cols_array_2d()
}

impl Renderer {
    pub fn new(ctx: &window::Ctx, terrain: Terrain) -> Result<Renderer, GpuError> {
        let (gpu, surface) = Surface::open(
            ctx,
            &gpu::Options {
                label: "fjell",
                ..gpu::Options::default()
            },
        )?;
        let format = surface.format();
        let size = surface.size();
        Renderer::init(gpu, Some(surface), terrain, format, size)
    }

    /// An offscreen renderer drawing into caller-provided `format` targets.
    pub fn offscreen(
        gpu: &Gpu,
        terrain: Terrain,
        format: wgpu::TextureFormat,
        size: [u32; 2],
    ) -> Result<Renderer, GpuError> {
        Renderer::init(gpu.clone(), None, terrain, format, size)
    }

    fn init(
        gpu: Gpu,
        surface: Option<Surface>,
        terrain: Terrain,
        format: wgpu::TextureFormat,
        size: [u32; 2],
    ) -> Result<Renderer, GpuError> {
        let device = &gpu.device;
        let painter = Painter::new(device, format);

        let world = gpu::wgsl::module(device, "world", &WORLD);
        let shadow = gpu::wgsl::module(device, "shadow", &SHADOW);
        let post = gpu::wgsl::module(device, "post", &POST);

        let world_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world"),
            entries: &[
                gpu::post::uniform_in(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    ..gpu::post::depth(1)
                },
                wgpu::BindGroupLayoutEntry {
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    ..gpu::post::sampler(2)
                },
            ],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow"),
            entries: &[gpu::post::uniform_in(0, wgpu::ShaderStages::VERTEX)],
        });
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                gpu::post::uniform(0),
                gpu::post::picture(1, true),
                gpu::post::sampler(2),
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

        let terrain_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32, 3 => Float32, 4 => Float32, 5 => Float32, 6 => Float32];
        let terrain_bufs = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<chunks::Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &terrain_attrs,
        })];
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
        let part_bufs = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Particle>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &part_attrs,
        })];

        // One pipeline: its vertex stage, and its fragment stage and blend
        // where it draws colour (the shadow maps take depth alone).
        let pipe = |label: &str,
                    pl: &wgpu::PipelineLayout,
                    module: &wgpu::ShaderModule,
                    vs: &str,
                    fs: Option<(&str, Option<wgpu::BlendState>)>,
                    buffers: &[Option<wgpu::VertexBufferLayout>],
                    depth: &wgpu::DepthStencilState| {
            let targets = [Some(wgpu::ColorTargetState {
                format: HDR,
                blend: fs.and_then(|(_, blend)| blend),
                write_mask: wgpu::ColorWrites::ALL,
            })];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(pl),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers,
                },
                fragment: fs.map(|(entry, _)| wgpu::FragmentState {
                    module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                primitive: Default::default(),
                depth_stencil: Some(depth.clone()),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let ge = wgpu::CompareFunction::GreaterEqual;
        let solid = gpu::depth::state(true, ge);
        let over = gpu::depth::state(false, ge);
        let behind = gpu::depth::state(false, wgpu::CompareFunction::Equal);
        let shadow_depth = wgpu::DepthStencilState {
            bias: wgpu::DepthBiasState {
                constant: 2,
                slope_scale: 2.0,
                clamp: 0.0,
            },
            ..gpu::depth::state(true, wgpu::CompareFunction::LessEqual)
        };
        let premul = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        type Buffers<'a> = [Option<wgpu::VertexBufferLayout<'a>>];
        let lit = |label: &str, vs: &str, fs: &str, blend, buffers: &Buffers, depth| {
            pipe(
                label,
                &world_pl,
                &world,
                vs,
                Some((fs, blend)),
                buffers,
                depth,
            )
        };
        let cast = |label: &str, vs: &str, buffers: &Buffers| {
            pipe(label, &shadow_pl, &shadow, vs, None, buffers, &shadow_depth)
        };
        let pipes = Pipelines {
            terrain: lit(
                "terrain",
                "vs_terrain",
                "fs_terrain",
                None,
                &terrain_bufs,
                &solid,
            ),
            sea: lit("sea", "vs_sea", "fs_sea", None, &[], &solid),
            sky: lit("sky", "vs_sky", "fs_sky", None, &[], &behind),
            mesh: lit("mesh", "vs_mesh", "fs_mesh", None, &mesh_bufs, &solid),
            gear: lit("gear", "vs_gear", "fs_gear", None, &gear_bufs, &solid),
            particle: lit(
                "particle",
                "vs_particle",
                "fs_particle",
                premul,
                &part_bufs,
                &over,
            ),
            snow: lit("snow", "vs_snow", "fs_particle", premul, &[], &over),
            shadow_terrain: cast("shadow terrain", "vs_terrain", &terrain_bufs),
            shadow_mesh: cast("shadow mesh", "vs_mesh", &mesh_bufs),
            shadow_gear: cast("shadow gear", "vs_gear", &gear_bufs),
            post: gpu::post::pipeline(
                device,
                "post",
                &post_layout,
                &post,
                "fs",
                format.into(),
            ),
        };

        let uniform_buf =
            |label: &str, size: usize| gpu::post::uniform_buffer(device, label, size as u64);
        let globals = uniform_buf("globals", std::mem::size_of::<Globals>());
        let gpu::shadow::Map {
            all: shadow_all,
            layers: shadow_views,
        } = gpu::shadow::map(device, "shadow", SHADOW_SIZE, 2);
        let compare = gpu::shadow::sampler(device, "shadow", wgpu::CompareFunction::LessEqual);
        let linear = gpu::post::sampler_linear(device, "linear");
        let globals_bg = gpu::post::bind(
            device,
            "world",
            &world_layout,
            &[
                globals.as_entire_binding(),
                wgpu::BindingResource::TextureView(&shadow_all),
                wgpu::BindingResource::Sampler(&compare),
            ],
        );
        let shadow_bufs = [(); 2].map(|()| uniform_buf("shadow u", std::mem::size_of::<ShadowU>()));
        let shadow_bgs = shadow_bufs
            .each_ref()
            .map(|b| gpu::post::bind(device, "shadow", &shadow_layout, &[b.as_entire_binding()]));
        let post_buf = uniform_buf("post u", std::mem::size_of::<PostU>());
        let targets = make_targets(device, &post_layout, &post_buf, &linear, size);
        let slots = gpu::Slots::new(
            device,
            "chunks",
            chunks::VERTS as u32,
            &chunks::indices(),
            CHUNK_SLOTS,
        )?;
        let gear_meshes = [
            upload(device, gear::ski(), "ski"),
            upload(device, gear::pole(), "pole"),
            upload(device, gear::axe(), "axe"),
            upload(device, gear::glove(), "glove"),
            upload(device, gear::runestone(), "runestone"),
        ];
        let tree_mesh = upload(device, meshes::spruce(), "spruce");
        let rock_mesh = upload(device, meshes::rock(), "rock");
        let v = wgpu::BufferUsages::VERTEX;
        Ok(Renderer {
            tree_instances: gpu::Dynamic::new("trees", v),
            rock_instances: gpu::Dynamic::new("rocks", v),
            gear_meshes,
            gear_instances: gpu::Dynamic::new("gear", v),
            rope_vb: gpu::Dynamic::new("rope", v),
            rope_ib: gpu::Dynamic::new("rope idx", wgpu::BufferUsages::INDEX),
            particles: gpu::Dynamic::new("particles", v),
            keep: HashSet::new(),
            gear_scratch: Vec::new(),
            rope_v: Vec::new(),
            rope_i: Vec::new(),
            gpu: gpu.clone(),
            surface,
            format,
            size,
            painter,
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
            drawn: Vec::new(),
            builder: builder(terrain),
            trees_dirty: true,
            tree_mesh,
            rock_mesh,
        })
    }

    /// A new world: every chunk is built again.
    pub fn set_terrain(&mut self, terrain: Terrain) {
        self.builder = builder(terrain);
        self.slots.retain(|_| false);
        self.chunks.clear();
        self.drawn.clear();
        self.trees_dirty = true;
    }

    pub fn resize(&mut self, size: [u32; 2]) -> Result<(), GpuError> {
        let new_size = match &mut self.surface {
            Some(surface) => {
                surface.resize(&self.gpu, size)?;
                surface.size()
            }
            None => {
                if size == self.size {
                    return Ok(());
                }
                size
            }
        };
        self.size = new_size;
        self.targets = make_targets(
            &self.gpu.device,
            &self.post_layout,
            &self.post_buf,
            &self.linear,
            new_size,
        );
        Ok(())
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Whether every chunk wanted around `cam` is already loaded.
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
                eprintln!("fjell: chunk {key:?} not drawn: {e}");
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
        // Kept: what is drawn and walked through, and the finer chunks
        // built while their siblings are not (drawn once all four are).
        let siblings = chosen.drawn.iter().filter_map(|k| k.children()).flatten();
        self.keep.clear();
        self.keep.extend(chosen.visited.iter().copied().chain(siblings));
        self.slots.retain(|k| self.keep.contains(&k));
        self.chunks.retain(|k, _| self.keep.contains(k));
        if chosen.drawn != self.drawn {
            self.trees_dirty = true;
            self.drawn = chosen.drawn;
        }
        if self.trees_dirty {
            self.trees_dirty = false;
            let trees = self.drawn.iter().filter_map(|k| self.chunks.get(k));
            let inst: Vec<Instance> = trees
                .flat_map(|c| &c.trees)
                .map(|t| Instance {
                    pos: t.pos.to_array(),
                    scale: t.height,
                    yaw: t.yaw,
                    tint: t.tint,
                    snow: t.snow,
                })
                .collect();
            self.tree_instances
                .write(&self.gpu, bytemuck::cast_slice(&inst));
        }
    }

    pub fn render(&mut self, ctx: &mut window::Ctx, scene: &Scene) -> Result<(), GpuError> {
        let Some(surface) = &mut self.surface else {
            return Ok(());
        };
        let Some(frame) = surface.frame(&self.gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        let size = surface.size();
        self.render_to(&frame.view, size, scene);
        frame.present(&self.gpu);
        Ok(())
    }

    /// Renders `scene` into `target` of `size` pixels.
    pub fn render_to(&mut self, target: &wgpu::TextureView, size: [u32; 2], scene: &Scene) {
        if size != self.size {
            self.size = size;
            self.targets = make_targets(
                &self.gpu.device,
                &self.post_layout,
                &self.post_buf,
                &self.linear,
                size,
            );
        }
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
            flash: scene.extra.flash,
            extra: [
                scene.extra.water,
                scene.extra.sea,
                scene.extra.haze[0],
                scene.extra.haze[1],
            ],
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
        let exposure = (0.65 + 1.2 * (1.0 - sky.daylight)) * scene.extra.exposure;
        let encoded = if self.format.is_srgb() {
            0.0
        } else {
            1.0
        };
        q.write_buffer(
            &self.post_buf,
            0,
            bytemuck::bytes_of(&PostU {
                params: [exposure, scene.danger, scene.time, scene.hurt],
                screen: [w as f32, h as f32, sky.storm, scene.cold],
                sun: sun_screen,
                sun_color: [sky.sun_color.x, sky.sun_color.y, sky.sun_color.z, encoded],
            }),
        );
        self.rock_instances
            .write(&self.gpu, bytemuck::cast_slice(scene.rocks));
        // gear: instances grouped by mesh, then the rope with no transform
        self.gear_scratch.clear();
        let mut ranges = [(0u32, 0u32); 5];
        for (range, piece) in ranges.iter_mut().zip(PIECES) {
            let start = self.gear_scratch.len() as u32;
            self.gear_scratch.extend(
                scene
                    .gear
                    .iter()
                    .filter(|(p, _)| *p == piece)
                    .map(|(_, g)| *g),
            );
            *range = (start, self.gear_scratch.len() as u32);
        }
        if scene.point_shade {
            for g in &mut self.gear_scratch {
                if let Some(a) = g.tint.get_mut(3) {
                    *a = 0.0;
                }
            }
        }
        let rope_at = self.gear_scratch.len() as u32;
        // (The tint is the wool of the body drawn with the rope and tracks: undyed loden.)
        self.gear_scratch.push(GearInstance {
            model: mat(Mat4::IDENTITY),
            tint: {
                let [r, g, b] = scene.extra.wool;
                [r, g, b, if scene.point_shade { 0.0 } else { 1.0 }]
            },
        });
        self.rope_v.clear();
        self.rope_i.clear();
        gear::rope(scene.rope, &mut self.rope_v, &mut self.rope_i);
        gear::tracks(scene.tracks, &mut self.rope_v, &mut self.rope_i);
        let first = self.rope_v.len() as u32;
        // (from here the body, then the unseen head: what throws the skier's shadow)
        let body_at = self.rope_i.len() as u32;
        self.rope_v.extend_from_slice(&scene.body.mesh.vertices);
        self.rope_i
            .extend(scene.body.mesh.indices.iter().map(|i| i + first));
        let seen_end = self.rope_i.len() as u32;
        let first = self.rope_v.len() as u32;
        self.rope_v.extend_from_slice(&scene.unseen.mesh.vertices);
        self.rope_i
            .extend(scene.unseen.mesh.indices.iter().map(|i| i + first));
        self.gear_instances
            .write(&self.gpu, bytemuck::cast_slice(&self.gear_scratch));
        self.rope_vb
            .write(&self.gpu, bytemuck::cast_slice(&self.rope_v));
        self.rope_ib
            .write(&self.gpu, bytemuck::cast_slice(&self.rope_i));
        self.particles
            .write(&self.gpu, bytemuck::cast_slice(scene.particles));

        // the ground each pass draws: each cascade what lies within its
        // reach, the view what the frustum holds, finest first (the depth
        // test then skips most hidden fragments)
        let view = ::mesh::Frustum::new(view_proj);
        let eye = Vec2::new(scene.eye.pos.x, scene.eye.pos.z);
        self.slots.begin_draws();
        let drawn: Vec<(Key, &Chunk)> = self
            .drawn
            .iter()
            .filter_map(|k| Some((*k, self.chunks.get(k)?)))
            .collect();
        let cascades = CASCADES.map(|reach| {
            let near = drawn.iter().filter(|(_, ch)| {
                let centre = (ch.min + ch.max) * 0.5;
                let half = (ch.max - ch.min).length() * 0.5;
                Vec2::new(centre.x, centre.z).distance(eye) - half <= reach * 1.5
            });
            self.slots.pass(near.map(|(k, _)| *k))
        });
        let mut order: Vec<Key> = drawn
            .iter()
            .filter(|(_, ch)| view.sees_box(ch.min, ch.max))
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
                depth_stencil_attachment: Some(gpu::depth::cleared_to(view, 1.0)),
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
                if self.rope_i.len() as u32 > body_at
                    && let (Some(vb), Some(ib)) = (self.rope_vb.buffer(), self.rope_ib.buffer())
                {
                    pass.set_vertex_buffer(0, vb.slice(..));
                    pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(body_at..self.rope_i.len() as u32, 0, rope_at..rope_at + 1);
                }
                pass.set_pipeline(&self.pipes.shadow_mesh);
                draw_mesh(&mut pass, &self.tree_mesh, &self.tree_instances);
                draw_mesh(&mut pass, &self.rock_mesh, &self.rock_instances);
            }
        }

        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("world"),
                color_attachments: &[Some(gpu::post::color(
                    &self.targets.hdr,
                    Some(wgpu::Color::BLACK),
                ))],
                depth_stencil_attachment: Some(gpu::depth::cleared(&self.targets.depth)),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.globals_bg, &[]);
            pass.set_pipeline(&self.pipes.terrain);
            self.slots.draw(&mut pass, ground);
            pass.set_pipeline(&self.pipes.mesh);
            draw_mesh(&mut pass, &self.tree_mesh, &self.tree_instances);
            draw_mesh(&mut pass, &self.rock_mesh, &self.rock_instances);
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
            let black = Some(wgpu::Color::BLACK);
            let mut pass = gpu::post::pass(&mut enc, "post", target, black);
            pass.set_pipeline(&self.pipes.post);
            pass.set_bind_group(0, &self.targets.post_bg, &[]);
            pass.draw(0..3, 0..1);
        }
        self.painter.draw(
            &self.gpu,
            &mut enc,
            (target, [w, h]),
            None,
            &[scene.hud],
        );
        self.gpu.queue.submit([enc.finish()]);
    }
}

/// `mesh`, once for each of the `inst`ances last written.
fn draw_mesh(pass: &mut wgpu::RenderPass, mesh: &Mesh, inst: &gpu::Dynamic) {
    let count = (inst.len() / std::mem::size_of::<Instance>() as u64) as u32;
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
    let post_bg = gpu::post::bind(
        device,
        "post",
        layout,
        &[
            post.as_entire_binding(),
            wgpu::BindingResource::TextureView(&hdr),
            wgpu::BindingResource::Sampler(linear),
        ],
    );
    Targets {
        hdr,
        depth,
        post_bg,
    }
}

/// A mesh made in code, on the GPU.
fn upload<V: bytemuck::Pod>(device: &wgpu::Device, made: ::mesh::Mesh<V>, label: &str) -> Mesh {
    let buffer = |contents: &[u8], usage| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents,
            usage,
        })
    };
    Mesh {
        vb: buffer(
            bytemuck::cast_slice(&made.vertices),
            wgpu::BufferUsages::VERTEX,
        ),
        ib: buffer(
            bytemuck::cast_slice(&made.indices),
            wgpu::BufferUsages::INDEX,
        ),
        count: made.indices.len() as u32,
    }
}

#[cfg(test)]
mod tests {
    /// The shaders parse and validate (a broken one only shows as a black
    /// window at run time).
    #[test]
    fn shaders_validate() {
        for (name, parts) in [
            ("world", &super::WORLD[..]),
            ("shadow", &super::SHADOW[..]),
            ("post", &super::POST[..]),
        ] {
            let checked = gpu::wgsl::check(&gpu::wgsl::join(parts));
            assert!(checked.is_ok(), "{name}: {checked:?}");
        }
    }

    /// A linear target encodes the same bytes as an sRGB target.
    #[test]
    fn post_matches_on_srgb_and_linear_targets() {
        use gpu::{Picture, wgpu};
        let Ok(gpu) = gpu::Gpu::headless(&gpu::Options {
            label: "fjell-post-test",
            ..gpu::Options::default()
        }) else {
            return;
        };
        let dev = &gpu.device;
        let shader = gpu::wgsl::module(dev, "fjell-post", &super::POST);
        let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fjell-post"),
            entries: &[
                gpu::post::uniform(0),
                gpu::post::picture(1, true),
                gpu::post::sampler(2),
            ],
        });
        let hdr = gpu::texture(
            dev,
            "fjell-hdr",
            [4, 4],
            1,
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let mut fill = dev.create_command_encoder(&Default::default());
        drop(gpu::post::pass(
            &mut fill,
            "fill",
            &hdr,
            Some(wgpu::Color {
                r: 0.45,
                g: 0.30,
                b: 0.18,
                a: 1.0,
            }),
        ));
        gpu.queue.submit(Some(fill.finish()));
        let samp = dev.create_sampler(&Default::default());
        let draw = |fmt: wgpu::TextureFormat| {
            let out = Picture::with_format(&gpu, [4, 4], fmt);
            let ubuf = dev.create_buffer(&wgpu::BufferDescriptor {
                label: Some("fjell-post-u"),
                size: std::mem::size_of::<super::PostU>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let enc_flag = if fmt.is_srgb() { 0.0 } else { 1.0 };
            let uniform = super::PostU {
                params: [1.0, 0.0, 0.0, 0.0],
                screen: [4.0, 4.0, 0.0, 0.0],
                sun: [0.5, 0.5, 0.0, 0.0],
                sun_color: [1.0, 1.0, 1.0, enc_flag],
            };
            gpu.queue
                .write_buffer(&ubuf, 0, bytemuck::bytes_of(&uniform));
            let bg = gpu::post::bind(
                dev,
                "fjell-post-bg",
                &bgl,
                &[
                    ubuf.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&hdr),
                    wgpu::BindingResource::Sampler(&samp),
                ],
            );
            let pipe = gpu::post::pipeline(
                dev,
                "fjell-post",
                &bgl,
                &shader,
                "fs",
                wgpu::ColorTargetState {
                    format: fmt,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                },
            );
            let mut cmd = dev.create_command_encoder(&Default::default());
            {
                let mut p = gpu::post::pass(&mut cmd, "fjell-post", &out.view, None);
                p.set_pipeline(&pipe);
                p.set_bind_group(0, &bg, &[]);
                p.draw(0..3, 0..1);
            }
            gpu.queue.submit(Some(cmd.finish()));
            out.pixels(&gpu).expect("fjell readback")
        };
        let (srgb, linear) = (
            draw(wgpu::TextureFormat::Rgba8UnormSrgb),
            draw(wgpu::TextureFormat::Rgba8Unorm),
        );
        assert!(srgb[0] > 80 && srgb[1] > 60 && srgb[2] > 40);
        assert!(
            srgb.iter().zip(&linear).all(|(&a, &b)| a.abs_diff(b) <= 1),
            "srgb={srgb:?} linear={linear:?}"
        );
    }
}
