//! The renderer: terrain and plants lit by a harsh desert sun with cascaded
//! shadows, a dusty sky, distance haze, then tone mapping to the screen.
//!
//! Frame order: shadow maps (one per cascade), the scene into a multisampled
//! (single-sampled on GL) HDR target (terrain, plants, then sky behind them), tone mapping into the
//! output. Depth is reversed (near = 1, far = 0) for precision to the horizon.

mod dynamic;
mod jobs;
mod plants;
mod rocks;
mod shaders;
mod sky;
mod terrain;
mod town;

use crate::sets::borrego::World;
use ::mesh::Frustum;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::error::Error;
use std::sync::Arc;
use std::time::{Duration, Instant};
use view::Eye;
use wgpu::util::DeviceExt;

pub use dynamic::{Bent, BentVertex, FxVertex};
#[cfg(test)]
pub use rocks::drawn_rock_point;
pub use town::Hidden;
/// Plants are drawn out to this distance (m).
pub const PLANT_REACH: f32 = plants::REACH;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The scene's samples per pixel. wgpu's GL backend cannot read a multisampled texture in a
/// shader (it makes it a plain one), so there the scene is drawn with one.
const MSAA: u32 = 4;
const SHADOW_SIZE: u32 = 2048;
/// How far each shadow cascade reaches from the eye, in metres.
const SPLITS: [f32; 4] = [20.0, 80.0, 320.0, 1300.0];
/// Vertical field of view.
const FOV_Y: f32 = 60.0 * std::f32::consts::PI / 180.0;
const NEAR: f32 = 0.1;

/// A mesh vertex for the ground and plants. Mirrors `VERTEX_LAYOUT`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pos: [f32; 3],
    normal: [i8; 4],
    /// sRGB colour; the ground keeps its rock share in alpha.
    colour: [u8; 4],
}

impl Vertex {
    pub fn new(pos: Vec3, normal: Vec3, colour: [u8; 4]) -> Self {
        // Rounded half away from zero, as `round` does, without its library call: the bodies'
        // meshes make a few hundred thousand of these a frame.
        let snorm = |v: f32| {
            let x = v.clamp(-1.0, 1.0) * 127.0;
            (x + 0.5f32.copysign(x)) as i8
        };
        Self {
            pos: pos.to_array(),
            normal: [snorm(normal.x), snorm(normal.y), snorm(normal.z), 0],
            colour,
        }
    }

    #[cfg(test)]
    pub fn pos(&self) -> [f32; 3] {
        self.pos
    }

    #[cfg(test)]
    pub fn alpha(&self) -> u8 {
        self.colour[3]
    }
}

pub const VERTEX_LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4],
};

/// The shadow shaders, with the plant placement they share with the scene.
pub fn shadow_source() -> String {
    shaders::SHADOW.to_string()
}

/// The light and air of the scene. One place, so the sky, the haze and the
/// lit ground all agree: the sun, and what the air makes of it (sky.rs).
struct Light {
    /// Unit vector towards the sun.
    sun: Vec3,
    air: sky::Air,
    /// Haze extinction per metre at `haze_base`, falloff per metre of height.
    haze_density: f32,
    haze_falloff: f32,
    haze_base: f32,
    exposure: f32,
}

impl Light {
    /// A mid-afternoon desert sun from the south-west, 35° up: hard and
    /// white, under a sky paled by dust towards the horizon.
    #[cfg(test)]
    fn desert() -> Self {
        Self::of(&Sun::default())
    }

    fn of(s: &Sun) -> Self {
        let sun = s.dir.normalize();
        Self {
            sun,
            air: sky::air_for(sun),
            haze_density: s.haze,
            haze_falloff: 1.0 / 1400.0,
            haze_base: 0.0,
            exposure: s.exposure,
        }
    }
}

/// Where the sun stands and what the air does with it: the scene's choice.
#[derive(Clone, Copy, Debug)]
pub struct Sun {
    /// Towards the sun (normalised here).
    pub dir: Vec3,
    /// Haze extinction per metre at the ground.
    pub haze: f32,
    pub exposure: f32,
    /// The plants kept: a burnt-out town has no green trees.
    pub plants: fn(borrego_world::Form) -> bool,
}

impl Default for Sun {
    /// The game's mid-afternoon sun from the south-west, 35° up.
    fn default() -> Self {
        Self { dir: Vec3::new(-0.6, 0.55, 0.5), haze: 3.0e-5, exposure: 0.2, plants: |_| true }
    }
}

/// Mirrors `Frame` in common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniform {
    view_proj: [[f32; 4]; 4],
    sky_from_clip: [[f32; 4]; 4],
    cascades: [[[f32; 4]; 4]; 4],
    cam: [f32; 4],
    sun_dir: [f32; 4],
    sun_colour: [f32; 4],
    splits: [f32; 4],
    texel: [f32; 4],
    sky_light: [f32; 4],
    wind: [f32; 4],
    haze: [f32; 4],
    bounce: [f32; 4],
    screen: [f32; 4],
}

/// Mirrors `Cascade` in shadow.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CascadeUniform {
    light: [[f32; 4]; 4],
    wind: [f32; 4],
}

/// Work the jobs hand back.
pub enum Done {
    Chunk(terrain::Built),
    Plants(plants::Gathered),
    /// A job panicked: what it was for, so it can be asked for again.
    ChunkLost(terrain::Key),
    PlantsLost,
}

/// What one frame draws from: the eye, and this frame's simulated things (world-space
/// triangles, three vertices each) and blended effects.
pub struct View<'a> {
    pub eye: Eye,
    pub solids: &'a [Vertex],
    /// Meshes carried by bodies, kept on the GPU and placed there.
    pub carried: &'a [crate::sets::borrego::look::Placed],
    /// Skins and figures, kept on the GPU at rest and bent there.
    pub bent: &'a [Bent],
    pub effects: &'a [FxVertex],
    /// Flat shapes and text over the finished frame.
    pub overlay: &'a gpu::Paint,
    /// The town's furniture the simulation draws instead of the standing drawing.
    pub hidden: Hidden<'a>,
    /// Trampled plants' stems, drawn instead of the plants they belong to.
    pub stems: &'a [crate::sets::borrego::brush::StemDraw],
    pub trampled: &'a std::collections::HashSet<borrego_world::PlantKey>,
}

pub struct Renderer {
    gpu: gpu::Gpu,
    size: (u32, u32),
    /// The scene's samples per pixel.
    samples: u32,
    light: Light,
    frame_buf: wgpu::Buffer,
    frame_bg: wgpu::BindGroup,
    shadow: Shadow,
    targets: Targets,
    sky: wgpu::RenderPipeline,
    tonemap: wgpu::RenderPipeline,
    tonemap_bgl: wgpu::BindGroupLayout,
    terrain: terrain::Terrain,
    plants: plants::Plants,
    rocks: rocks::Rocks,
    dynamic: dynamic::Dynamic,
    town: town::TownDraw,
    overlay: gpu::Painter,
    world: Arc<World>,
    jobs: jobs::Jobs<Done>,
    /// When the renderer started: plants sway and air shimmers by it.
    born: Instant,
}

struct Shadow {
    layers: Vec<wgpu::TextureView>,
    bufs: Vec<wgpu::Buffer>,
    bgs: Vec<wgpu::BindGroup>,
}

struct Targets {
    /// The scene, multisampled (but on GL): the tone map reads each sample.
    hdr: wgpu::TextureView,
    depth: wgpu::TextureView,
    tonemap_bg: wgpu::BindGroup,
}

/// The GPU objects every pipeline is built from, passed to the parts.
pub struct Kit<'a> {
    pub device: &'a wgpu::Device,
    pub frame_bgl: &'a wgpu::BindGroupLayout,
    pub cascade_bgl: &'a wgpu::BindGroupLayout,
    /// The scene's samples per pixel.
    pub samples: u32,
}

/// What a pipeline draws, which sets its bindings, depth test and target.
#[derive(Clone, Copy, PartialEq)]
pub enum Pass {
    /// Lit geometry into the HDR scene, nearest wins (reversed depth).
    Scene,
    /// The sky, behind everything: only where nothing else was drawn.
    Sky,
    /// Depth only, from the sun, into a shadow cascade.
    Shadow,
    /// See-through effects over the scene: tested against its depth, never written, blended.
    Blend,
}

impl Kit<'_> {
    /// A pipeline for `pass` from WGSL `source`, with vertex entry `vs` and,
    /// for the scene and sky, fragment entry `fs_main`.
    pub fn pipeline(
        &self,
        label: &str,
        source: &str,
        vs: &str,
        pass: Pass,
        buffers: &[Option<wgpu::VertexBufferLayout>],
    ) -> wgpu::RenderPipeline {
        self.pipeline_with(label, source, vs, pass, buffers, None)
    }

    /// `pipeline`, with `extra` bound as group 1 after the pass's own.
    pub fn pipeline_with(
        &self,
        label: &str,
        source: &str,
        vs: &str,
        pass: Pass,
        buffers: &[Option<wgpu::VertexBufferLayout>],
        extra: Option<&wgpu::BindGroupLayout>,
    ) -> wgpu::RenderPipeline {
        let module = gpu::wgsl::module(self.device, label, &[source]);
        let shadow = pass == Pass::Shadow;
        let own = if shadow {
            self.cascade_bgl
        } else {
            self.frame_bgl
        };
        let groups: Vec<Option<&wgpu::BindGroupLayout>> =
            std::iter::once(Some(own)).chain(extra.map(Some)).collect();
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &groups,
                immediate_size: 0,
            });
        let (write, compare, bias) = match pass {
            Pass::Scene => (true, gpu::depth::NEARER, Default::default()),
            Pass::Blend => (false, gpu::depth::NEARER, Default::default()),
            Pass::Sky => (false, gpu::depth::NEARER_OR_SAME, Default::default()),
            Pass::Shadow => (
                true,
                wgpu::CompareFunction::LessEqual,
                wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.5,
                    clamp: 0.0,
                },
            ),
        };
        let targets = [Some(wgpu::ColorTargetState {
            format: HDR,
            blend: (pass == Pass::Blend).then_some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        self.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    bias,
                    ..gpu::depth::state(write, compare)
                }),
                multisample: wgpu::MultisampleState {
                    count: if shadow { 1 } else { self.samples },
                    ..Default::default()
                },
                fragment: (!shadow).then(|| wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            })
    }
}

/// How the game's device is opened: wgpu's default limits and no optional features.
pub fn options() -> gpu::Options {
    gpu::Options {
        label: "borrego",
        ..gpu::Options::default()
    }
}

impl Renderer {
    /// Draws into `out_format` images of `size` on `gpu`'s device.
    pub fn new(
        gpu: &gpu::Gpu,
        out_format: wgpu::TextureFormat,
        size: (u32, u32),
        world: Arc<World>,
        sun: Sun,
    ) -> Result<Self, Box<dyn Error>> {
        eprintln!("gpu: {} ({:?})", gpu.adapter.name, gpu.adapter.backend);
        let (device, queue) = (gpu.device.clone(), gpu.queue.clone());
        let samples = if gpu.adapter.backend == wgpu::Backend::Gl {
            1
        } else {
            MSAA
        };
        let frame_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let all = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[
                uniform_entry(0, all),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: all,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: all,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: all,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: all,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let cascade_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cascade"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX)],
        });

        let gpu::shadow::Map {
            all: shadow_all,
            layers,
        } = gpu::shadow::map(&device, "shadow", SHADOW_SIZE, SPLITS.len() as u32);
        let bufs: Vec<wgpu::Buffer> = SPLITS
            .iter()
            .map(|_| {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("cascade"),
                    contents: bytemuck::bytes_of(&CascadeUniform::zeroed()),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                })
            })
            .collect();
        let bgs = bufs
            .iter()
            .map(|buf| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("cascade"),
                    layout: &cascade_bgl,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buf.as_entire_binding(),
                    }],
                })
            })
            .collect();
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let light = Light::of(&sun);
        let sky_table = device.create_texture_with_data(
            &queue,
            &wgpu::TextureDescriptor {
                label: Some("sky"),
                size: wgpu::Extent3d {
                    width: sky::WIDTH,
                    height: sky::HEIGHT,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&light.air.table),
        );
        let sky_view = sky_table.create_view(&Default::default());
        let sky_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sky"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &frame_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_all),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&sky_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&sky_sampler),
                },
            ],
        });

        let kit = Kit {
            device: &device,
            frame_bgl: &frame_bgl,
            cascade_bgl: &cascade_bgl,
            samples,
        };
        let sky = kit.pipeline("sky", shaders::SKY, "vs_main", Pass::Sky, &[]);
        let tonemap_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tonemap"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: samples > 1,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        // Read as plain floats: GL's shaders cannot load from a depth
                        // texture, and the depth is only read, never compared.
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: samples > 1,
                    },
                    count: None,
                },
            ],
        });
        let tonemap = tonemap_pipeline(&device, &tonemap_bgl, out_format, samples);
        let terrain = terrain::Terrain::new(&kit, gpu, &world)?;
        let mut plants = plants::Plants::new(&kit);
        plants.keep = sun.plants;
        let rocks = rocks::Rocks::new(&kit);
        let dynamic = dynamic::Dynamic::new(&kit);
        let town = town::TownDraw::new(&kit, &world);
        let overlay = gpu::Painter::new(&device, out_format);
        let targets = Targets::new(&device, &tonemap_bgl, &frame_buf, size, samples);
        let jobs = jobs::Jobs::new().map_err(|e| format!("cannot start worker threads: {e}"))?;
        Ok(Self {
            gpu: gpu.clone(),
            size,
            samples,
            light,
            frame_buf,
            frame_bg,
            shadow: Shadow { layers, bufs, bgs },
            targets,
            sky,
            tonemap,
            tonemap_bgl,
            terrain,
            plants,
            rocks,
            dynamic,
            town,
            overlay,
            world,
            jobs,
            born: Instant::now(),
        })
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.gpu.device
    }

    pub fn resize(&mut self, size: (u32, u32)) {
        let size = (size.0.max(1), size.1.max(1));
        if size != self.size {
            self.size = size;
            self.targets = Targets::new(
                &self.gpu.device,
                &self.tonemap_bgl,
                &self.frame_buf,
                size,
                self.samples,
            );
        }
    }

    /// Takes in what the workers finished, sends the GPU a frame's share of
    /// it and asks them for what `eye` now wants. Returns how much is still
    /// missing: terrain chunks, plus one while the plants are being gathered.
    /// Never waits.
    pub fn update(&mut self, eye: &Eye) -> usize {
        self.stream(eye, terrain::SEND)
    }

    /// As `update`, sending up to `budget` bytes of terrain.
    fn stream(&mut self, eye: &Eye, budget: usize) -> usize {
        for done in self.jobs.finished() {
            self.receive(done);
        }
        self.plants.update(eye.pos, &self.jobs, &self.world)
            + self
                .terrain
                .update(&self.gpu, eye.pos, &self.jobs, &self.world, budget)
    }

    /// Waits until everything `eye` wants is built, or nothing arrives for
    /// `patience`.
    pub fn settle(&mut self, eye: &Eye, patience: Duration) -> Result<(), Box<dyn Error>> {
        self.town.settle(&self.gpu.device, eye.pos);
        // Everything built is sent at once: nothing is drawn meanwhile.
        while self.stream(eye, usize::MAX) > 0 {
            if let Some(key) = self.terrain.failed() {
                return Err(format!("terrain chunk {key:?} failed to build").into());
            }
            if self.plants.failed() {
                return Err("gathering the plants failed".into());
            }
            let done = self
                .jobs
                .wait(patience)
                .map_err(|e| format!("terrain and plants not built: {e}"))?;
            self.receive(done);
        }
        Ok(())
    }

    fn receive(&mut self, done: Done) {
        match done {
            Done::Chunk(built) => self.terrain.receive(&self.gpu, built),
            Done::Plants(g) => {
                self.rocks.receive(&g.rocks);
                self.plants.receive(g);
            }
            Done::ChunkLost(key) => self.terrain.lost(key),
            Done::PlantsLost => self.plants.lost(),
        }
    }

    /// Draws `view` into `target` and submits the work.
    pub fn draw(&mut self, view: &View, target: &wgpu::TextureView) -> wgpu::SubmissionIndex {
        let aspect = self.size.0 as f32 / self.size.1 as f32;
        let proj = gpu::depth::projection(FOV_Y, aspect, NEAR);
        let view_proj = proj * view.eye.view();
        // The sky's directions from the view's rotation alone: subtracting
        // the eye from a far-off near-plane point would lose the sun's edge
        // to rounding kilometres from the origin.
        let turn = glam::camera::rh::view::look_to_mat4(Vec3::ZERO, view.eye.forward(), Vec3::Y);
        let sky_from_clip = (proj * turn).inverse();
        // Light bounced up from the ground around the viewer, averaged over a
        // few hundred metres so it does not jump at a playa's or a rock's edge.
        let p = view.eye.pos;
        let bounce = (-1..=1)
            .flat_map(|i| (-1..=1).map(move |j| (i as f32 * 100.0, j as f32 * 100.0)))
            .map(|(dx, dz)| self.world.ground(p.x + dx, p.z + dz).surface.colour)
            .sum::<Vec3>()
            / 9.0;
        let cascades = cascades(&view.eye, aspect, self.light.sun);
        let wind = self.world.wind();
        // Clip planes of each pass: the view, then each cascade.
        let passes: Vec<Frustum> = std::iter::once(view_proj)
            .chain(cascades.iter().map(|c| c.view_proj))
            .map(Frustum::sides)
            .collect();
        // A caster under four texels across leaves no shadow worth its cost.
        let smallest = std::iter::once(0.0).chain(cascades.iter().map(|c| 4.0 * c.texel));
        let plant_passes: Vec<(Frustum, f32)> = passes.iter().copied().zip(smallest).collect();
        self.plants.prepare(
            &self.gpu,
            view.eye.pos,
            &plant_passes,
            view.stems,
            view.trampled,
        );
        self.rocks.prepare(&self.gpu, view.eye.pos, &plant_passes);
        self.dynamic.prepare(
            &self.gpu,
            view.solids,
            view.carried,
            view.bent,
            view.effects,
        );
        self.town
            .prepare(&self.gpu.device, view.eye.pos, &passes, view.hidden);
        let texels: Vec<(Frustum, f32)> = passes
            .iter()
            .copied()
            .zip(std::iter::once(0.0).chain(cascades.iter().map(|c| c.texel)))
            .collect();
        self.terrain.prepare(&self.gpu, &texels);
        let l = &self.light;
        let uniform = FrameUniform {
            view_proj: view_proj.to_cols_array_2d(),
            sky_from_clip: sky_from_clip.to_cols_array_2d(),
            cascades: cascades.map(|c| c.view_proj.to_cols_array_2d()),
            cam: view.eye.pos.extend(0.0).to_array(),
            sun_dir: l.sun.extend(0.0).to_array(),
            sun_colour: l.air.sun.extend(l.exposure).to_array(),
            splits: SPLITS,
            texel: cascades.map(|c| c.texel),
            sky_light: l.air.sky.extend(0.0).to_array(),
            wind: [wind.x, wind.y, self.born.elapsed().as_secs_f32(), 0.0],
            haze: [l.haze_density, l.haze_falloff, l.haze_base, 0.0],
            bounce: bounce.extend(0.0).to_array(),
            screen: [self.size.0 as f32, self.size.1 as f32, 0.0, 0.0],
        };
        self.gpu
            .queue
            .write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&uniform));
        for (c, buf) in cascades.iter().zip(&self.shadow.bufs) {
            let cascade = CascadeUniform {
                light: c.view_proj.to_cols_array_2d(),
                wind: uniform.wind,
            };
            self.gpu
                .queue
                .write_buffer(buf, 0, bytemuck::bytes_of(&cascade));
        }

        let mut enc = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        for (i, ((_, layer), bg)) in passes
            .iter()
            .skip(1)
            .zip(&self.shadow.layers)
            .zip(&self.shadow.bgs)
            .enumerate()
        {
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
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, bg, &[]);
            self.terrain.draw_shadow(&mut pass, i + 1);
            self.plants.draw(&mut pass, i + 1);
            self.rocks.draw(&mut pass, i + 1);
            self.town.draw(&mut pass, i + 1);
            self.dynamic.draw_shadow(&mut pass);
        }
        {
            let t = &self.targets;
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.hdr,
                    depth_slice: None,
                    // The tone map resolves it, sample by sample (tonemap.wgsl).
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                // The tone map reads it for the heat shimmer.
                depth_stencil_attachment: Some(gpu::depth::cleared(&t.depth)),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.frame_bg, &[]);
            if let Some(planes) = passes.first() {
                self.terrain.draw(&mut pass, planes);
            }
            self.plants.draw(&mut pass, 0);
            self.rocks.draw(&mut pass, 0);
            self.town.draw(&mut pass, 0);
            self.dynamic.draw(&mut pass);
            pass.set_pipeline(&self.sky);
            pass.draw(0..3, 0..1);
            self.dynamic.draw_blended(&mut pass);
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tonemap"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.tonemap);
            pass.set_bind_group(0, &self.targets.tonemap_bg, &[]);
            pass.draw(0..3, 0..1);
        }
        self.overlay.draw(
            &self.gpu,
            &mut enc,
            (target, [self.size.0, self.size.1]),
            None,
            &[view.overlay],
        );
        self.gpu.queue.submit([enc.finish()])
    }
}

impl Targets {
    fn new(
        device: &wgpu::Device,
        tonemap_bgl: &wgpu::BindGroupLayout,
        frame_buf: &wgpu::Buffer,
        (width, height): (u32, u32),
        samples: u32,
    ) -> Self {
        let make = |label, format, samples, usage| {
            gpu::texture(device, label, [width, height], samples, format, usage)
        };
        let attach = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let hdr = make(
            "hdr",
            HDR,
            samples,
            attach | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let depth = gpu::depth::texture(
            device,
            [width, height],
            samples,
            wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let tonemap_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tonemap"),
            layout: tonemap_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&hdr),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&depth),
                },
            ],
        });
        Self {
            hdr,
            depth,
            tonemap_bg,
        }
    }
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn tonemap_pipeline(
    device: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    out_format: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::RenderPipeline {
    let module = gpu::wgsl::module(device, "tonemap", &[&shaders::tonemap(samples)]);
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tonemap"),
        bind_group_layouts: &[Some(bgl)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("tonemap"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(out_format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// One orthographic sun view per slice of the eye's frustum, each fitted to a ball round its
/// slice and snapped to whole texels, so shadows do not shimmer as the camera turns or moves.
fn cascades(eye: &Eye, aspect: f32, sun: Vec3) -> [gpu::shadow::Sun; 4] {
    let seen = gpu::shadow::Seen {
        pos: eye.pos,
        forward: eye.forward(),
        fov_y: FOV_Y,
        aspect,
        near: NEAR,
    };
    // Room behind each cascade for casters (mountains) between it and the sun.
    gpu::shadow::cascades(seen, SPLITS, sun, SHADOW_SIZE, 4000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_cascade_holds_its_slice_of_the_view() {
        let eye = Eye {
            pos: Vec3::new(100.0, 20.0, -50.0),
            yaw: 0.7,
            pitch: -0.2,
            roll: 0.0,
        };
        let aspect = 16.0 / 9.0;
        let sun = Light::desert().sun;
        let tan_y = (FOV_Y * 0.5).tan();
        let fwd = eye.forward();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        let mut near = NEAR;
        for (c, far) in cascades(&eye, aspect, sun).iter().zip(SPLITS) {
            for z in [near, far] {
                for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let p =
                        eye.pos + fwd * z + right * sx * z * tan_y * aspect + up * sy * z * tan_y;
                    let clip = c.view_proj * p.extend(1.0);
                    assert!(
                        clip.x.abs() <= 1.0 + 1e-3 && clip.y.abs() <= 1.0 + 1e-3,
                        "{clip}"
                    );
                    assert!((0.0..=1.0).contains(&clip.z), "{clip}");
                }
            }
            near = far;
        }
    }

    #[test]
    fn boxes_behind_the_eye_are_culled() {
        let eye = Eye {
            pos: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
        };
        let proj = gpu::depth::projection(FOV_Y, 1.5, NEAR);
        let planes = Frustum::sides(proj * eye.view());
        let ahead = Vec3::new(0.0, 0.0, -50.0);
        assert!(planes.sees_box(ahead - Vec3::ONE, ahead + Vec3::ONE));
        assert!(!planes.sees_box(-ahead - Vec3::ONE, -ahead + Vec3::ONE));
    }
}
