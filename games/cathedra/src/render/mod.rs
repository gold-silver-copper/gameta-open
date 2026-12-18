//! Drawing (LOOK.md). The world comes and goes in parts (`world.rs`):
//! each part that arrives is queued for the GPU (`gpu::Uploads`: a vertex
//! and an index buffer of its own, filled `UPLOAD` bytes a frame, in the
//! world's order, `World::rank`), and is drawn once it is whole (the
//! world is told, so it knows what is drawn); a part that goes gives its
//! buffers back, queued or drawn. Parts differ in size (a cell of a city,
//! a bare field, a block of the far land), so each keeps buffers of its
//! own and its pieces are drawn one by one, nearest first.
//!
//! Each frame: the light is brought up to the hour and to the region
//! round the walker (light.rs: the key light's maps, the probes, the
//! flames' maps); the pieces in view are drawn small, into a picture of
//! light about 300 rows high, from their pixel-art textures (pixel.rs),
//! with the painted sky, the glass and the flames' sprites; the key
//! light's shafts in the air are added; and the small picture is pressed
//! to the palette and shown big (post.rs). Depth runs backwards (1 near,
//! 0 far), so a candle at arm's length and a spire across the town both
//! resolve.

mod light;
pub mod pixel;
mod post;
mod probe;
#[cfg(test)]
mod readable;
mod trace;

use crate::sky::Lights;
use crate::world::{Drawn, Key, Piece};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use gothic::stone::{Light, Vertex};
use gpu::{Gpu, wgpu};
use std::sync::Arc;

/// The most bytes of new parts sent to the GPU in one frame.
pub const UPLOAD: usize = 1 << 20;

/// A piece whose ball is wholly further than this is not drawn. (A
/// distance pieces are culled at, whole: the projection has no far
/// plane and no fragment is cut here. The far land is whole blocks out
/// to at least `world::RING` from the walker's cell, with no edge at an
/// exact distance; it has gone into what is painted behind it well
/// short of this, scene.wgsl's `fog`.)
const FAR: f32 = 2800.0;
const NEAR: f32 = 0.08;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameU {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    fwd: [f32; 4],
    sun: [f32; 4],
    moon: [f32; 4],
    size: [f32; 4],
    /// The far hills in each of `SKYLINE` directions from +x towards +z:
    /// the tangents of the near, the middle and the far ridge's height,
    /// then of where the snow begins on each (`Land::skyline`; `Ridges`
    /// in scene.wgsl). A range that is not there is `land::NO_RIDGE`.
    skyline: [[[f32; 4]; 2]; SKYLINE],
    atmosphere: [[f32; 4]; 3],
}

/// Directions the far hills' skyline is given in.
pub const SKYLINE: usize = 128;

/// Where the eye is, what it looks at, and the hour's light.
pub struct View {
    /// Where it is and which way it looks.
    pub eye: view::Eye,
    /// How tall the view is, radians.
    pub fov: f32,
    pub time: f32,
    /// How open the eye is: 1 in the square, more in the dark.
    pub exposure: f32,
    pub sky: Lights,
    /// The far hills ([`SKYLINE`] directions; see `FrameU`).
    pub skyline: [[[f32; 4]; 2]; SKYLINE],
    /// Optional atmospheric fire, smoke and flash overlay (default: none).
    pub atmosphere: Atmosphere,
}

/// Optional atmospheric fire, smoke and flash overlay in the air.
#[derive(Clone, Copy, Debug, Default)]
pub struct Atmosphere {
    /// 0 none, 1 a city burning at night, 2 a shelled height at dawn.
    pub mode: f32,
    /// How thick the smoke is (1: a fire's), and how bright the fires' glow.
    pub smoke: f32,
    pub glow: f32,
    /// Where the fires burn, and how far their glow and smoke spread.
    pub fire: Vec3,
    pub spread: f32,
    /// A flash: where, how bright (0: none), how far it lights.
    pub flash: Vec3,
    pub flash_power: f32,
    pub flash_reach: f32,
}

/// One part of the world wholly on the GPU, and drawn.
pub struct Item {
    key: Key,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Its pieces, with their vertices and indices, kept for the probes'
    /// rays (probe.rs).
    drawn: Arc<Drawn>,
    centre: Vec3,
    radius: f32,
}

/// A part on its way to the GPU: its vertices, then its indices.
struct Part {
    key: Key,
    drawn: Drawn,
}

impl gpu::Upload for Part {
    fn parts(&self) -> impl Iterator<Item = (wgpu::BufferUsages, &[u8])> {
        [
            (
                wgpu::BufferUsages::VERTEX,
                bytemuck::cast_slice(&self.drawn.vertices),
            ),
            (
                wgpu::BufferUsages::INDEX,
                bytemuck::cast_slice(&self.drawn.indices),
            ),
        ]
        .into_iter()
    }
}

/// The ball round all of `drawn`.
fn ball(drawn: &Drawn) -> (Vec3, f32) {
    (
        (drawn.lo + drawn.hi) * 0.5,
        (drawn.hi - drawn.lo).length() * 0.5,
    )
}

/// A piece in view: how near, then which part and which of its pieces.
type Seen = (f32, u32, u32);

struct Targets {
    size: [u32; 2],
    depth: wgpu::TextureView,
    /// The depth, for the beams to read.
    depth_bind: wgpu::BindGroup,
}

pub struct Renderer {
    scene: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    flames: wgpu::RenderPipeline,
    beams: wgpu::RenderPipeline,
    depth_layout: wgpu::BindGroupLayout,
    frame_buf: wgpu::Buffer,
    frame_bind: wgpu::BindGroup,
    /// The parts drawn.
    items: Vec<Item>,
    /// Loaded `Key::Cell` coordinates (kept in sync with `items` so `draw` never allocates).
    cells: std::collections::HashSet<(i32, i32)>,
    /// The parts on their way.
    uploads: gpu::Uploads<Part>,
    /// The pieces in view this frame (kept so no frame allocates them).
    seen: [Vec<Seen>; 2],
    /// Parts came whole or went since the light was last told of its region.
    pub stale: bool,
    lighting: light::Lighting,
    post: post::Post,
    targets: Option<Targets>,
    clock: gpu::FrameClock,
    /// Triangles drawn last frame.
    pub triangles: u32,
    /// What the light's part of the last frame's drawing took here, ms.
    pub light_ms: f32,
}

/// How a pipeline of the scene differs from the others.
#[derive(Clone, Copy)]
struct Kind<'a> {
    label: &'a str,
    stages: (&'a str, &'a str),
    /// It reads the world's vertices.
    meshes: bool,
    cull: Option<wgpu::Face>,
    /// Depth written, and the depth test; none at all for the beams.
    depth: Option<(bool, wgpu::CompareFunction)>,
    /// Added to what is there, not drawn over it.
    added: bool,
    strip: bool,
}

impl Renderer {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Result<Renderer, gpu::GpuError> {
        let device = &gpu.device;
        // The smaller float format where the device can draw into it.
        let hdr = if device
            .features()
            .contains(wgpu::Features::RG11B10UFLOAT_RENDERABLE)
        {
            wgpu::TextureFormat::Rg11b10Ufloat
        } else {
            wgpu::TextureFormat::Rgba16Float
        };
        let scene_shader = light::module(device, "scene", light::SCENE);

        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Float32x2, 3 => Uint8x4, 4 => Uint8x4];
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        };

        let lighting = light::Lighting::new(gpu, &vertex_layout);

        // The frame's own numbers and the pixel art, bound once.
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[
                gpu::post::uniform_in(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                gpu::post::sampler(2),
            ],
        });
        let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("depth"),
            entries: &[gpu::post::depth(0)],
        });
        let frame_buf = gpu::post::uniform_buffer(device, "frame", size_of::<FrameU>() as u64);
        // Texels are sharp squares; far away a smaller copy is used whole.
        let nearest = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nearest"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            ..Default::default()
        });
        let frame_bound = [
            frame_buf.as_entire_binding(),
            wgpu::BindingResource::TextureView(&pixel::upload(gpu)),
            wgpu::BindingResource::Sampler(&nearest),
        ];
        let frame_bind = gpu::post::bind(device, "frame", &frame_layout, &frame_bound);

        let scene_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[Some(&frame_layout), Some(lighting.layout())],
            immediate_size: 0,
        });
        let beams_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("beams"),
            bind_group_layouts: &[
                Some(&frame_layout),
                Some(lighting.layout()),
                Some(&depth_layout),
            ],
            immediate_size: 0,
        });
        let world_buffers = [Some(vertex_layout.clone())];
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = |k: Kind| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(k.label),
                layout: Some(if k.depth.is_some() {
                    &scene_layout
                } else {
                    &beams_layout
                }),
                vertex: wgpu::VertexState {
                    module: &scene_shader,
                    entry_point: Some(k.stages.0),
                    buffers: if k.meshes { &world_buffers } else { &[] },
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &scene_shader,
                    entry_point: Some(k.stages.1),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: hdr,
                        // (The beams carry optional smoke too: what it hides is taken away.)
                        blend: k.added.then_some(wgpu::BlendState {
                            color: if k.label == "beams" {
                                wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::One,
                                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                                    operation: wgpu::BlendOperation::Add,
                                }
                            } else {
                                add
                            },
                            alpha: add,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: k.cull,
                    topology: if k.strip {
                        wgpu::PrimitiveTopology::TriangleStrip
                    } else {
                        wgpu::PrimitiveTopology::TriangleList
                    },
                    ..Default::default()
                },
                depth_stencil: k
                    .depth
                    .map(|(write, compare)| gpu::depth::state(write, compare)),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let nearer = gpu::depth::NEARER;
        let plain = Kind {
            label: "scene",
            stages: ("vs", "fs"),
            meshes: true,
            cull: Some(wgpu::Face::Back),
            depth: Some((true, nearer)),
            added: false,
            strip: false,
        };
        let post = post::Post::new(gpu, hdr, format)?;
        Ok(Renderer {
            glass: pipeline(Kind {
                label: "glass",
                stages: ("vs", "fs_glass"),
                cull: None,
                ..plain
            }),
            // The sky is at the far plane: drawn only where nothing is.
            sky: pipeline(Kind {
                label: "sky",
                stages: ("whole_vs", "sky_fs"),
                meshes: false,
                cull: None,
                depth: Some((false, gpu::depth::NEARER_OR_SAME)),
                ..plain
            }),
            flames: pipeline(Kind {
                label: "flames",
                stages: ("flame_vs", "flame_fs"),
                meshes: false,
                cull: None,
                depth: Some((false, nearer)),
                added: true,
                strip: true,
            }),
            beams: pipeline(Kind {
                label: "beams",
                stages: ("whole_vs", "beams_fs"),
                meshes: false,
                cull: None,
                depth: None,
                added: true,
                strip: false,
            }),
            scene: pipeline(plain),
            depth_layout,
            frame_buf,
            frame_bind,
            items: Vec::new(),
            cells: std::collections::HashSet::new(),
            uploads: gpu::Uploads::new(),
            seen: [Vec::new(), Vec::new()],
            stale: false,
            lighting,
            post,
            targets: None,
            clock: gpu::FrameClock::new(&gpu.device, &gpu.queue),
            triangles: 0,
            light_ms: 0.0,
        })
    }

    /// A part has come: it is queued for the GPU (`upload` sends it).
    pub fn add(&mut self, gpu: &Gpu, key: Key, drawn: Drawn) {
        self.remove(key);
        // (Ranked by `upload` before anything of it is sent.)
        self.uploads
            .push(&gpu.device, f32::MAX, Part { key, drawn });
    }

    /// A part has gone, drawn or on its way.
    pub fn remove(&mut self, key: Key) {
        self.uploads.retain(|p| p.key != key);
        if let Some(n) = self.items.iter().position(|i| i.key == key) {
            let item = self.items.swap_remove(n);
            if let Key::Cell(a, b) = item.key {
                self.cells.remove(&(a, b));
            }
            self.stale = true;
            self.lighting.touched(item.centre, item.radius);
        }
    }

    /// Every part has gone (another town).
    pub fn clear(&mut self, gpu: &Gpu) {
        self.items.clear();
        self.cells.clear();
        self.uploads = gpu::Uploads::new();
        self.lighting.clear(gpu);
        self.stale = true;
    }

    /// How many parts are not yet whole on the GPU.
    pub fn uploading(&self) -> usize {
        self.uploads.len()
    }

    /// Sends the next `UPLOAD` bytes of the parts on their way, the
    /// lowest `rank(key, centre, radius)` first (the world's order,
    /// `World::rank`; asked again each frame, as the walker moves). The
    /// parts now whole are drawn from now on: their keys, and the bytes sent.
    pub fn upload(&mut self, gpu: &Gpu, rank: impl Fn(Key, Vec3, f32) -> f32) -> (Vec<Key>, usize) {
        self.uploads.rank(|p| {
            let (centre, radius) = ball(&p.drawn);
            rank(p.key, centre, radius)
        });
        let owed = self.uploads.bytes();
        let whole = self.uploads.drain(&gpu.queue, UPLOAD);
        let sent = owed.saturating_sub(self.uploads.bytes());
        let mut keys = Vec::with_capacity(whole.len());
        for (Part { key, drawn }, buffers) in whole {
            keys.push(key);
            let mut buffers = buffers.into_iter();
            let (Some(Some(vertices)), Some(Some(indices))) = (buffers.next(), buffers.next())
            else {
                // (Nothing to draw: the world hands over no such part.)
                continue;
            };
            let (centre, radius) = ball(&drawn);
            self.stale = true;
            self.lighting.touched(centre, radius);
            if let Key::Cell(a, b) = key {
                self.cells.insert((a, b));
            }
            self.items.push(Item {
                key,
                vertices,
                indices,
                drawn: Arc::new(drawn),
                centre,
                radius,
            });
        }
        (keys, sent)
    }

    /// The seam with the lighting: the walker's surroundings are now the
    /// box `lo..hi`, or the parts in it changed. `lights`: the flames in
    /// the box, the nearest the walker first (light.rs keeps 255).
    /// `foot`: the height the probes' grid stands on (it is 64 m tall).
    pub fn region_changed(&mut self, gpu: &Gpu, lo: Vec3, hi: Vec3, foot: f32, lights: &[Light]) {
        self.lighting
            .region(gpu, &self.items, (lo, hi), foot, lights);
        self.stale = false;
    }

    /// What the light still has to do: flames whose shadows are to be
    /// drawn, probes on their way (0 or 1), flames that got no slot, how
    /// often probes were installed, the longest bake (ms, on its own
    /// thread) and the most triangles one looked at.
    pub fn light_behind(&self) -> [usize; 6] {
        let (flames, probes) = self.lighting.behind();
        let l = &self.lighting;
        [
            flames,
            probes,
            l.dropped,
            l.bakes,
            l.bake_ms as usize,
            l.bake_triangles,
        ]
    }

    fn targets(&mut self, gpu: &Gpu, size: [u32; 2]) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let read = wgpu::TextureUsages::TEXTURE_BINDING;
        let depth = gpu::depth::texture(&gpu.device, size, 1, read);
        let bound = [wgpu::BindingResource::TextureView(&depth)];
        self.targets = Some(Targets {
            size,
            depth_bind: gpu::post::bind(&gpu.device, "depth", &self.depth_layout, &bound),
            depth,
        });
    }

    /// The side, in screen pixels, of the square each pixel of the small
    /// picture is shown as on a screen of `size`: text and menus are
    /// drawn on that grid.
    pub fn dot(size: [u32; 2]) -> f32 {
        post::small(size).1 as f32
    }

    /// Draws the frame into `target` (`size` pixels).
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: [u32; 2],
        view: &View,
    ) {
        let (small, scale) = post::small(size);
        self.targets(gpu, small);
        let aspect = small[0] as f32 / small[1] as f32;
        let fwd = view.eye.forward();
        let right = fwd.cross(view.eye.up()).normalize_or(Vec3::X);
        let up = right.cross(fwd);
        let tan = (view.fov * 0.5).tan();
        let proj = gpu::depth::projection(view.fov, aspect, NEAR);
        let [w, h] = small.map(|v| v as f32);
        let u = FrameU {
            view_proj: (proj * view.eye.view()).to_cols_array_2d(),
            eye: view.eye.pos.extend(view.time).into(),
            right: right.extend(tan * aspect).into(),
            up: up.extend(tan).into(),
            fwd: fwd.extend(NEAR).into(),
            sun: view.sky.sun.extend(view.sky.night).into(),
            moon: view.sky.moon.extend(view.sky.phase).into(),
            size: [w, h, 1.0 / w, 1.0 / h],
            skyline: view.skyline,
            atmosphere: {
                let a = &view.atmosphere;
                [
                    [a.smoke, a.glow, a.flash_power, a.mode],
                    [a.fire.x, a.fire.y, a.fire.z, a.spread.max(1.0)],
                    [a.flash.x, a.flash.y, a.flash.z, a.flash_reach.max(1.0)],
                ]
            },
        };
        gpu.queue
            .write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&u));
        self.clock.begin(&gpu.device, encoder);
        let Some(scene) = self.post.image(gpu, small).cloned() else {
            return;
        };
        let Some(t) = &self.targets else { return };
        let black = Some(wgpu::Color::BLACK);
        drop(gpu::post::pass(encoder, "clear", &scene, black));
        let lighting = std::time::Instant::now();
        self.lighting
            .update(gpu, encoder, &self.items, &view.sky, view.eye.pos);
        self.light_ms = lighting.elapsed().as_secs_f32() * 1000.0;
        let light_bind = self.lighting.bind();

        // The pieces whose ball touches the view's cone, nearest first:
        // what is near hides what is far before the far is shaded.
        let wide = (tan * tan * (1.0 + aspect * aspect)).sqrt().atan();
        let (sin, cos) = wide.sin_cos();
        let in_view = |centre: Vec3, radius: f32| -> Option<f32> {
            let to = centre - view.eye.pos;
            let ahead = to.dot(fwd);
            let off = (to - fwd * ahead).length();
            let far = to.length();
            (far <= FAR + radius && off * cos - ahead * sin <= radius).then_some(far - radius)
        };
        let [stone, panes] = &mut self.seen;
        stone.clear();
        panes.clear();
        let cells = &self.cells;
        for (n, item) in self.items.iter().enumerate() {
            if in_view(item.centre, item.radius).is_none() {
                continue;
            }
            for (pieces, seen) in [
                (&item.drawn.stone, &mut *stone),
                (&item.drawn.glass, &mut *panes),
            ] {
                seen.extend(
                    pieces
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| crate::world::shown(item.key, p, cells))
                        .filter_map(|(k, p)| {
                            in_view(p.centre, p.radius).map(|near| (near, n as u32, k as u32))
                        }),
                );
            }
        }
        stone.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        panes.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let items = &self.items;
        let draw = |pass: &mut wgpu::RenderPass, seen: &[Seen], glass: bool| -> u32 {
            let (mut bound, mut triangles) = (u32::MAX, 0);
            for &(_, n, k) in seen {
                let Some(item) = items.get(n as usize) else {
                    continue;
                };
                let pieces: &[Piece] = if glass {
                    &item.drawn.glass
                } else {
                    &item.drawn.stone
                };
                let Some(p) = pieces.get(k as usize) else {
                    continue;
                };
                if bound != n {
                    pass.set_vertex_buffer(0, item.vertices.slice(..));
                    pass.set_index_buffer(item.indices.slice(..), wgpu::IndexFormat::Uint32);
                    bound = n;
                }
                triangles += p.indices.len() as u32 / 3;
                pass.draw_indexed(p.indices.clone(), p.base, 0..1);
            }
            triangles
        };
        let mut triangles = 0;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(gpu::post::color(&scene, None))],
                depth_stencil_attachment: Some(gpu::depth::cleared(&t.depth)),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame_bind, &[]);
            pass.set_bind_group(1, light_bind, &[]);
            pass.set_pipeline(&self.scene);
            triangles += draw(&mut pass, stone, false);
            pass.set_pipeline(&self.sky);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.glass);
            triangles += draw(&mut pass, panes, true);
            pass.set_pipeline(&self.flames);
            pass.draw(0..4, 0..self.lighting.flames());
        }
        self.triangles = triangles;
        {
            let mut pass = gpu::post::pass(encoder, "beams", &scene, None);
            pass.set_pipeline(&self.beams);
            pass.set_bind_group(0, &self.frame_bind, &[]);
            pass.set_bind_group(1, light_bind, &[]);
            pass.set_bind_group(2, &t.depth_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.post.run(gpu, encoder, target, view.exposure, scale);
    }

    /// The frame `draw` began, with what was drawn over it since, sent to
    /// the GPU; its clock's span ends after all of it.
    pub fn submit(&mut self, gpu: &Gpu, encoder: wgpu::CommandEncoder) {
        self.clock.submit(gpu, encoder);
    }

    /// What the last frame read back cost the GPU, ms, where it keeps time.
    pub fn gpu_ms(&self) -> Option<f32> {
        self.clock.frame_ms()
    }
}
