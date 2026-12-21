//! Drawing: the sky, then the land's nodes around the eye, then (on the map
//! screen) the continent's picture. Positions reach the GPU relative to the
//! eye, so a metre is a metre anywhere on the 6000 km map.

use crate::chunks::{self, Mesh, Node};
use crate::tracks;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use gpu::wgpu;
use std::collections::HashMap;

pub fn options() -> gpu::Options {
    gpu::Options {
        label: "antarctica",
        // Without first instances each node is drawn on its own (gpu::Slots).
        optional_features: wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::INDIRECT_FIRST_INSTANCE,
        ..gpu::Options::default()
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniform {
    view_proj: [[f32; 4]; 4],
    sun: [f32; 4],
    sun_color: [f32; 4],
    zenith: [f32; 4],
    horizon: [f32; 4],
    misc: [f32; 4],
    wind: [f32; 4],
    inv_view_proj: [[f32; 4]; 4],
    moon: [f32; 4],
    sun_disc: [f32; 4],
    aurora: [f32; 4],
    origin: [f32; 4],
    cirrus: [f32; 4],
    close_map: [f32; 4],
    contact: Contact,
    tracks: [f32; 4],
    lamp: [f32; 4],
    hut: [f32; 4],
    tractor: [f32; 4],
    shelters: [Shelter; 8],
    pier: [f32; 4],
}

/// Oriented boxes casting shadows into the ground and tracks. `pose`
/// contains eye-relative XZ and the unit right axis in drawing space;
/// `size` gives half extents, height and kind (-1 high wing, 0 body,
/// 1 house with glowing windows). A zero width ends the list.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Shelter {
    pub pose: [f32; 4],
    pub size: [f32; 4],
}

/// Local tangent frame and positions of the soles relative to the eye.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Contact {
    pub right: [f32; 4],
    pub back: [f32; 4],
    pub soles: [[f32; 4]; 2],
}

/// The small snow patterns repeat within 1024 map metres. Reduce the eye
/// before adding the fragment offset: the node origin may be 50 km away.
fn close_map(x: f64, y: f64) -> [f32; 4] {
    [
        x.rem_euclid(1024.) as f32,
        (-y).rem_euclid(1024.) as f32,
        0.,
        0.,
    ]
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    offset: [f32; 4],
    anchor: [f32; 4],
}

/// Where the eye is and what the sky is like, for one frame.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Sample the eye and all fading meshes at the very same instant.
    pub sampled: std::time::Instant,
    /// Map metres.
    pub x: f64,
    pub y: f64,
    /// Metres above sea level.
    pub h: f64,
    /// Eye to drawing axes, including aircraft bank and the pilot’s head turn.
    pub axes: glam::Mat3,
    /// Vertical field of view, radians.
    pub fov: f32,
    /// Towards the sun in drawing axes (x map east, y up, z map south), and its height in degrees.
    pub sun: Vec3,
    /// Towards the sun itself (its disc in the sky), whatever lights the land.
    pub sun_disc: Vec3,
    pub sun_disc_elevation: f32,
    pub sun_elevation: f32,
    pub sun_color: Vec3,
    pub zenith: Vec3,
    pub horizon: Vec3,
    /// The wind's way in drawing axes (x, z), unit.
    pub wind: [f32; 2],
    /// Metres of air that fade a view by e.
    pub haze: f32,
    /// Towards the moon (drawing axes) and the share of its face lit.
    pub moon: Vec3,
    pub moon_lit: f32,
    /// The aurora: brightness, the height of its band (radians), and the way to it (drawing x, z).
    pub aurora: [f32; 4],
    /// Seconds, for what drifts in the sky.
    pub time: f32,
    /// The eye's height above the ground under it, metres
    /// ([`chunks::Eye::above`]: the land's nodes are chosen by it).
    pub above: f32,
    pub contact: Contact,
    /// Headlamp or vehicle light in drawing axes, intensity in w.
    pub lamp: glam::Vec4,
    /// Deck centre from the eye, w = 1 while deployed, 2 with kit on bench.
    pub hut: glam::Vec4,
    /// Parked cat: XZ from the eye, unit right axis (zero when absent).
    pub tractor: [f32; 4],
    pub shelters: [Shelter; 8],
    /// Centre of the loading pier at deck level, w = 0 away from port.
    pub pier: [f32; 4],
}

impl View {
    /// Kilometres in the coordinates of a thin sheet of ice cloud. Its
    /// upper wind turns slowly (~9 m/s), independent of surface gusts.
    /// One turn per clock wrap keeps the drift continuous across wraps.
    fn cirrus(&self) -> [f32; 4] {
        let phase = f64::from(self.time) * std::f64::consts::TAU / 100_000.;
        let (s, c) = phase.sin_cos();
        [
            (self.x * 0.001 - 145. * c) as f32,
            (-self.y * 0.001 - 145. * s) as f32,
            (6.0 - self.h * 0.001) as f32,
            (1.0 - self.haze / 150_000.).clamp(0., 1.),
        ]
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let proj = gpu::depth::projection(self.fov, aspect.max(0.01), 0.05);
        let look = Mat4::from_mat3(self.axes.transpose());
        proj * look
    }
}

/// Inward side planes through the eye. Use the actual projection (including
/// bank, head turn and the camera finder), not a fixed cone about travel.
pub struct Frustum([Vec3; 4]);

impl Frustum {
    #[cfg(test)]
    pub const ALL: Self = Self([Vec3::ZERO; 4]);

    pub fn new(vp: Mat4) -> Self {
        let rows = vp.transpose();
        let x = rows.x_axis.truncate();
        let y = rows.y_axis.truncate();
        let w = rows.w_axis.truncate();
        Self([w + y, w - y, w + x, w - x].map(Vec3::normalize_or_zero))
    }

    /// At 2 km the drop is 31.4 cm on Earth, 26.9 cm with the effective
    /// radius in vs_thing. Allow 35 cm including the far edge of the hull.
    pub fn sphere(&self, centre: Vec3, radius: f32) -> bool {
        self.0.iter().all(|n| n.dot(centre) >= -radius - 0.35)
    }

    /// The hull of two bevelled sections is inside the hull of their
    /// rectangles. Test their support along each plane normal before
    /// sewing any triangles. Positive scaling about the eye doesn't
    /// affect the test. A millimetre covers curvature at arm's length.
    pub fn garment(&self, a: Vec3, b: Vec3, x: Vec3, y: Vec3, taper: f32) -> bool {
        self.0.iter().all(|n| {
            let half = n.dot(x).abs() + n.dot(y).abs();
            n.dot(a) + half >= -0.001 || n.dot(b) + half * taper.abs() >= -0.001
        })
    }
}

/// Seconds a node takes to fade from the land it was to the land it is
/// (when 32 m data arrives under it).
pub const FADE: f32 = 1.0;

/// How far through its fade a mesh whose fade began at `born` is, 0 to 1
/// (0 while it waits to begin).
pub fn fade(born: Option<std::time::Instant>, at: std::time::Instant) -> f32 {
    born.map_or(0.0, |b| {
        (at.saturating_duration_since(b).as_secs_f32() / FADE).min(1.0)
    })
}

/// The longest new meshes wait for the rest of the land new data changed
/// before fading in anyway, seconds.
const FADE_WAIT: f32 = 3.0;

/// What the renderer keeps of a node drawn from the slots.
struct Resident {
    light: u64,
    /// The land's data it was built from ([`chunks::Have::data`]), and when
    /// it came (it fades in from the land before over [`FADE`]).
    data: u64,
    /// When its fade began (`None`: it waits, showing what was there, until
    /// [`Renderer::start_fades`]).
    born: Option<std::time::Instant>,
    /// Its vertices, for a node drawn from 32 m data (whose land changes
    /// when data arrives): what the mesh replacing it fades from ([`chunks::carry`]).
    shown: Option<Vec<chunks::Vertex>>,
    low: f32,
    high: f32,
}

/// Nodes drawn in the last frames are kept however many there are.
const FRESH_FRAMES: u64 = 60;

/// Slots the nodes' buffer has to begin with (it doubles when full).
const FIRST_SLOTS: u32 = 1024;

/// The frame's ground origin (map metres east, north; a whole number of
/// 4096 m) in the land shader's 128 m crevasse cells (east, south): whole
/// numbers under 25,000, exact in an f32, so a cell counted from the origin
/// is the same cell of the world wherever the origin is. With them goes the
/// eye's height above the ground (`above`), for the land's nodes giving way
/// to their parents' land with distance ([`chunks::morph`]).
fn origin_cells(origin: (f64, f64), above: f32) -> [f32; 4] {
    [
        (origin.0 / 128.0) as f32,
        (-origin.1 / 128.0) as f32,
        above,
        0.0,
    ]
}

/// Samples a pixel of the land and sky is drawn from (4x MSAA: ridges and
/// skylines a pixel thick crawled as the view bobbed), resolved into the
/// frame's picture at the end of the pass.
pub const SAMPLES: u32 = 4;

/// Shared with land.wgsl. Zero is matte linework, including dial markings.
#[repr(u32)]
#[derive(Clone, Copy)]
pub enum Finish {
    Matte,
    Enamel,
    Timber,
    Wool,
    Glazing,
    Pane,
    Dial,
    Track,
    Window,
    Beacon,
    Siding,
}

/// A corner of a building's face, placed around the eye (drawing axes,
/// metres), with its face's normal and the building's colour (linear).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct ThingVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub finish: u32,
    /// In-plane offsets and half extents (metres on panels, radii on dials).
    pub face: [f32; 4],
}

impl ThingVertex {
    pub fn quad(
        [a, b, c, d]: [Vec3; 4],
        axes: glam::Mat3,
        origin: Vec3,
        color: [f32; 3],
        finish: Finish,
    ) -> [Self; 4] {
        let normal = (axes * (b - a).cross(c - a).normalize()).to_array();
        let u = a.distance(b) * 0.5;
        let v = a.distance(d) * 0.5;
        [(a, -u, -v), (b, u, -v), (c, u, v), (d, -u, v)].map(|(p, x, y)| Self {
            pos: (origin + axes * p).to_array(),
            normal,
            color,
            finish: finish as u32,
            face: [x, y, u, v],
        })
    }
}

pub enum Output<'a> {
    Window(&'a wgpu::TextureView, [u32; 2]),
    Film(&'a gpu::Picture),
}

pub struct Renderer {
    /// Since when meshes have waited for the land new data changed to be
    /// built ([`Renderer::start_fades`]).
    unsettled: Option<std::time::Instant>,
    land: wgpu::RenderPipeline,
    things: wgpu::RenderPipeline,
    thing_buffer: gpu::Dynamic,
    sky: wgpu::RenderPipeline,
    map: wgpu::RenderPipeline,
    frame: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    pressure: gpu::Texture,
    marked: std::collections::HashSet<[u32; 2]>,
    tracks: [f32; 4],
    /// Each drawn node's corner and fade, in the land pass's order.
    instances: gpu::Dynamic,
    inst_scratch: Vec<Instance>,
    drawn_scratch: Vec<Node>,
    /// What the land's pass draws into, [`SAMPLES`] a pixel: the colour
    /// (resolved into the frame's picture) and the depth.
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    format: wgpu::TextureFormat,
    size: [u32; 2],
    resident: HashMap<Node, Resident>,
    /// The nodes' meshes, all in one buffer, drawn in one call.
    slots: gpu::Slots<Mesh>,
    map_layout: wgpu::BindGroupLayout,
    map_rect: wgpu::Buffer,
    map_group: Option<wgpu::BindGroup>,
    sampler: wgpu::Sampler,
    pub clock: gpu::FrameClock,
    /// Nodes drawn in the last frame.
    pub drawn: usize,
    /// Where the ground's patterns are counted from (map metres).
    origin: Option<(f64, f64)>,
}

/// The land pass's own colour picture, [`SAMPLES`] a pixel.
fn color_view(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    size: [u32; 2],
) -> wgpu::TextureView {
    gpu::texture(
        device,
        "land colour",
        size,
        SAMPLES,
        format,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    )
}

impl Renderer {
    pub fn new(
        gpu: &gpu::Gpu,
        format: wgpu::TextureFormat,
        size: [u32; 2],
    ) -> Result<Renderer, String> {
        let device = &gpu.device;
        let land_src = gpu::wgsl::module(device, "land", &[include_str!("land.wgsl")]);
        let map_src = gpu::wgsl::module(device, "map", &[include_str!("map.wgsl")]);
        let uniform = |visibility| gpu::post::uniform_in(0, visibility);
        let pipeline_layout = |label: &str, group: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(group)],
                immediate_size: 0,
            })
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[
                uniform(wgpu::ShaderStages::VERTEX_FRAGMENT),
                gpu::post::picture(1, true),
                gpu::post::sampler(2),
            ],
        });
        let frame_size = std::mem::size_of::<FrameUniform>() as u64;
        let frame = gpu::post::uniform_buffer(device, "frame", frame_size);
        let pressure = gpu::Texture::new(
            gpu,
            "tracks",
            [tracks::SIZE; 2],
            wgpu::TextureFormat::R8Unorm,
        );
        let wrap = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let frame_group = gpu::post::bind(
            device,
            "frame",
            &frame_layout,
            &[
                frame.as_entire_binding(),
                wgpu::BindingResource::TextureView(&pressure.view),
                wgpu::BindingResource::Sampler(&wrap),
            ],
        );
        let layout = pipeline_layout("land", &frame_layout);
        let map_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map"),
            entries: &[
                uniform(wgpu::ShaderStages::VERTEX),
                gpu::post::picture(1, true),
                gpu::post::sampler(2),
            ],
        });
        let map_pl = pipeline_layout("map", &map_layout);
        // One pipeline: the stages `vs_NAME` and `fs_NAME` of its shader,
        // into the window's format.
        let pipe = |name: &str,
                    (layout, module): (&wgpu::PipelineLayout, &wgpu::ShaderModule),
                    buffers: &[Option<wgpu::VertexBufferLayout>],
                    primitive: wgpu::PrimitiveState,
                    depth_stencil: Option<wgpu::DepthStencilState>,
                    samples: u32| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(&format!("vs_{name}")),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive,
                depth_stencil,
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(&format!("fs_{name}")),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: (name == "thing").then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let world = (&layout, &land_src);
        let nearer = Some(gpu::depth::state(true, gpu::depth::NEARER));
        let vertex_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4, 5 => Snorm8x4, 6 => Float32, 7 => Snorm8x4, 8 => Unorm8x4, 9 => Float32, 10 => Snorm8x4, 11 => Float32];
        let instance_attrs = wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4];
        let land = pipe(
            "land",
            world,
            &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<chunks::Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &vertex_attrs,
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &instance_attrs,
                }),
            ],
            Default::default(),
            nearer.clone(),
            SAMPLES,
        );
        let thing_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Uint32, 4 => Float32x4];
        let things = pipe(
            "thing",
            world,
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<ThingVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &thing_attrs,
            })],
            wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            nearer,
            SAMPLES,
        );
        let always = gpu::depth::state(false, wgpu::CompareFunction::Always);
        let sky = pipe("sky", world, &[], Default::default(), Some(always), SAMPLES);
        let strip = wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        };
        let map = pipe("map", (&map_pl, &map_src), &[], strip, None, 1);
        let map_rect = gpu::post::uniform_buffer(device, "map rect", 16);
        let sampler = gpu::post::sampler_linear(device, "map");
        Ok(Renderer {
            land,
            things,
            thing_buffer: gpu::Dynamic::new("things", wgpu::BufferUsages::VERTEX),
            sky,
            map,
            frame,
            frame_group,
            pressure,
            marked: Default::default(),
            tracks: [0.; 4],
            instances: gpu::Dynamic::new("land instances", wgpu::BufferUsages::VERTEX),
            inst_scratch: Vec::new(),
            drawn_scratch: Vec::new(),
            color: color_view(device, format, size),
            depth: gpu::depth::texture(device, size, SAMPLES, wgpu::TextureUsages::empty()),
            format,
            size,
            resident: HashMap::new(),
            slots: gpu::Slots::new(
                device,
                "land",
                chunks::VERTICES as u32,
                &chunks::indices(),
                FIRST_SLOTS,
            )
            .map_err(|e| e.to_string())?,
            map_layout,
            map_rect,
            map_group: None,
            sampler,
            clock: gpu::FrameClock::new(device, &gpu.queue),
            drawn: 0,
            origin: None,
            unsettled: None,
        })
    }

    pub fn tracks(&mut self, gpu: &gpu::Gpu, view: &View, trail: &mut tracks::Tracks) {
        self.tracks = trail.update(view.x, view.y, |at, bytes| {
            // A newly exposed strip is normally virgin snow. Only upload
            // empty tiles when erasing an old mark from the same slot.
            if bytes.iter().any(|&v| v != 0) {
                self.marked.insert(at);
            } else if !self.marked.remove(&at) {
                return;
            }
            let [x, y] = at;
            let mut dest = self.pressure.texture.as_image_copy();
            dest.origin = wgpu::Origin3d { x, y, z: 0 };
            gpu.queue.write_texture(
                dest,
                bytes,
                wgpu::TexelCopyBufferLayout {
                    bytes_per_row: Some(tracks::SIDE),
                    ..Default::default()
                },
                wgpu::Extent3d {
                    width: tracks::SIDE,
                    height: tracks::SIDE,
                    depth_or_array_layers: 1,
                },
            );
        });
    }

    pub fn resize(&mut self, gpu: &gpu::Gpu, size: [u32; 2]) {
        self.size = size;
        self.color = color_view(&gpu.device, self.format, size);
        self.depth = gpu::depth::texture(&gpu.device, size, SAMPLES, wgpu::TextureUsages::empty());
    }

    /// The continent's picture for the map screen (RGBA, `w` by `h`, rows from the top).
    pub fn set_map(
        &mut self,
        gpu: &gpu::Gpu,
        rgba: &[u8],
        size: [u32; 2],
    ) -> Result<(), gpu::GpuError> {
        let view = gpu::texture_with(gpu, "map", size, wgpu::TextureFormat::Rgba8UnormSrgb, rgba)?;
        self.map_group = Some(gpu::post::bind(
            &gpu.device,
            "map",
            &self.map_layout,
            &[
                self.map_rect.as_entire_binding(),
                wgpu::BindingResource::TextureView(&view),
                wgpu::BindingResource::Sampler(&self.sampler),
            ],
        ));
        Ok(())
    }

    /// Takes newly built meshes (nearest first) and sends up to `budget`
    /// bytes of them this frame.
    pub fn take(
        &mut self,
        gpu: &gpu::Gpu,
        meshes: Vec<Mesh>,
        rank: impl Fn(Node) -> f32,
        budget: usize,
    ) {
        for mut m in meshes {
            // It fades from what the mesh it replaces shows now.
            if let Some(old) = self.resident.get(&m.node)
                && let Some(v) = &old.shown
            {
                chunks::carry(v, fade(old.born, std::time::Instant::now()), &mut m);
            }
            let node = m.node;
            if let Err(e) = self.slots.push(gpu, rank(node), m) {
                eprintln!("antarctica: node {node:?}: {e}");
            }
        }
        // The mesh a node had stays drawn, and faded from, until its new one is whole.
        for mesh in self.slots.send(gpu, budget) {
            let fine =
                crate::terrain::level_for(mesh.node.spacing()) == antarctica::tiles::Level::Fine;
            self.resident.insert(
                mesh.node,
                Resident {
                    light: mesh.light,
                    data: mesh.data,
                    born: (!mesh.fades).then(std::time::Instant::now),
                    shown: fine.then_some(mesh.vertices),
                    low: mesh.low,
                    high: mesh.high,
                },
            );
        }
    }

    /// Starts the fades of the meshes waiting to fade in, all at once, when
    /// the land new data changed is all built (`settled`) or they have
    /// waited [`FADE_WAIT`]. Give the eye the same starting instant.
    pub fn start_fades(&mut self, settled: bool) -> Option<std::time::Instant> {
        let now = std::time::Instant::now();
        let since = *self.unsettled.get_or_insert(now);
        let go = settled || (now - since).as_secs_f32() > FADE_WAIT;
        if settled {
            self.unsettled = None;
        }
        if go {
            for r in self.resident.values_mut() {
                r.born.get_or_insert(now);
            }
            self.unsettled = None;
        }
        go.then_some(now)
    }

    /// What the GPU has of each node: the light it was traced for and its heights.
    pub fn have(&self) -> HashMap<Node, chunks::Have> {
        let held = self.resident.iter().map(|(n, r)| (*n, r.light, r.data));
        // Queued for the GPU counts as had (it will be there in a frame or two).
        let queued = self.slots.queue().map(|m| (m.node, m.light, m.data));
        held.chain(queued)
            .map(|(node, light, data)| (node, chunks::Have { light, data }))
            .collect()
    }

    pub fn ready(&self, n: Node) -> bool {
        self.slots.has(n)
    }

    /// Forgets the nodes not drawn for a while once there are more than `most`.
    pub fn evict(&mut self, most: usize) {
        for n in self.slots.evict(most, FRESH_FRAMES) {
            self.resident.remove(&n);
        }
    }

    pub fn resident(&self) -> usize {
        self.slots.len()
    }

    /// Records the frame: the sky, then `nodes` of land seen from `view`.
    pub fn draw(
        &mut self,
        gpu: &gpu::Gpu,
        encoder: &mut wgpu::CommandEncoder,
        output: Output<'_>,
        view: &View,
        nodes: &[Node],
        things: &[ThingVertex],
    ) {
        // On a shutter frame the same pass resolves onto a small sheet
        // of film instead. Do not resize or discard the window's buffers.
        let film = matches!(output, Output::Film(_));
        let (film_colour, film_depth);
        let (target, [w, h], color, depth) = match output {
            Output::Window(target, size) => {
                if size != self.size {
                    self.resize(gpu, size);
                }
                (target, size, &self.color, &self.depth)
            }
            Output::Film(picture) => {
                let size = picture.size();
                film_colour = color_view(&gpu.device, self.format, size);
                film_depth =
                    gpu::depth::texture(&gpu.device, size, SAMPLES, wgpu::TextureUsages::empty());
                (&picture.view, size, &film_colour, &film_depth)
            }
        };
        self.slots.next_frame();
        // One origin for every node's ground patterns, so they join across
        // nodes; moved (a jump of the near patterns) only after 50 km.
        let origin = match self.origin {
            Some(o) if (o.0 - view.x).hypot(o.1 - view.y) < 50_000.0 => o,
            _ => (
                (view.x / 4096.0).floor() * 4096.0,
                (view.y / 4096.0).floor() * 4096.0,
            ),
        };
        self.origin = Some(origin);
        let vp = view.view_proj(w as f32 / h.max(1) as f32);
        let k = chunks::scale_at(view.x, view.y) as f32;
        let u = FrameUniform {
            view_proj: vp.to_cols_array_2d(),
            sun: [view.sun.x, view.sun.y, view.sun.z, view.sun_elevation],
            sun_color: [view.sun_color.x, view.sun_color.y, view.sun_color.z, 0.0],
            zenith: [view.zenith.x, view.zenith.y, view.zenith.z, 0.0],
            horizon: [view.horizon.x, view.horizon.y, view.horizon.z, 0.0],
            misc: [k, view.h as f32, view.time, chunks::EARTH as f32],
            wind: [
                view.wind[0],
                view.wind[1],
                view.haze,
                if film { 1. } else { 0. },
            ],
            inv_view_proj: vp.inverse().to_cols_array_2d(),
            moon: [view.moon.x, view.moon.y, view.moon.z, view.moon_lit],
            sun_disc: [
                view.sun_disc.x,
                view.sun_disc.y,
                view.sun_disc.z,
                view.sun_disc_elevation,
            ],
            aurora: view.aurora,
            origin: origin_cells(origin, view.above),
            cirrus: view.cirrus(),
            close_map: close_map(view.x, view.y),
            contact: view.contact,
            tracks: self.tracks,
            lamp: view.lamp.to_array(),
            hut: view.hut.to_array(),
            tractor: view.tractor,
            shelters: view.shelters,
            pier: view.pier,
        };
        gpu.queue
            .write_buffer(&self.frame, 0, bytemuck::bytes_of(&u));
        // Each node's corner from the eye; nodes outside the view are left out.
        self.inst_scratch.clear();
        self.drawn_scratch.clear();
        for &n in nodes {
            let Some(r) = self.resident.get(&n) else {
                continue;
            };
            self.slots.touch(n);
            let (cx, cy) = n.corner();
            let off = [(cx - view.x) as f32, -view.h as f32, -(cy - view.y) as f32];
            if !visible(&vp, off, n.size() as f32, r.low, r.high, k) {
                continue;
            }
            self.inst_scratch.push(Instance {
                offset: [off[0], off[1], off[2], fade(r.born, view.sampled)],
                anchor: [
                    (cx - origin.0) as f32,
                    (origin.1 - cy) as f32,
                    n.size() as f32 * chunks::MORPH.0,
                    n.size() as f32 * chunks::MORPH.1,
                ],
            });
            self.drawn_scratch.push(n);
        }
        self.instances
            .write(gpu, bytemuck::cast_slice(&self.inst_scratch));
        // One pass of numbered draws: draw i reads instance i.
        self.slots.begin_draws();
        let land = self.slots.pass_numbered(self.drawn_scratch.iter().copied());
        self.slots.finish_draws(gpu);
        self.drawn = self.slots.drawn(land) as usize;
        let mut pass = self.clock.render_pass(
            encoder,
            "land",
            &wgpu::RenderPassDescriptor {
                label: Some("land"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color,
                    depth_slice: None,
                    resolve_target: Some(target),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            },
        );
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_pipeline(&self.sky);
        pass.draw(0..3, 0..1);
        if let Some(instances) = self.instances.buffer() {
            pass.set_pipeline(&self.land);
            pass.set_vertex_buffer(1, instances.slice(..));
            self.slots.draw(&mut pass, land);
        }
        self.thing_buffer.write(gpu, bytemuck::cast_slice(things));
        if let Some(buffer) = self.thing_buffer.buffer().filter(|_| !things.is_empty()) {
            pass.set_pipeline(&self.things);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..things.len() as u32, 0..1);
        }
    }

    /// Records the map's picture into `rect` (pixels) of `target` (`size` pixels), over what is there.
    pub fn draw_map(
        &mut self,
        gpu: &gpu::Gpu,
        encoder: &mut wgpu::CommandEncoder,
        (target, size): (&wgpu::TextureView, [u32; 2]),
        rect: gpu::Rect,
    ) {
        let Some(group) = &self.map_group else { return };
        let [w, h] = size.map(|v| v.max(1) as f32);
        let r = [
            rect.x / w * 2.0 - 1.0,
            1.0 - rect.y / h * 2.0,
            rect.w / w * 2.0,
            rect.h / h * 2.0,
        ];
        gpu.queue
            .write_buffer(&self.map_rect, 0, bytemuck::cast_slice(&r));
        let mut pass = self.clock.render_pass(
            encoder,
            "map",
            &wgpu::RenderPassDescriptor {
                color_attachments: &[Some(gpu::post::color(target, None))],
                ..Default::default()
            },
        );
        pass.set_pipeline(&self.map);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..4, 0..1);
    }
}

/// Whether a node with its corner at `off` (from the eye, map metres), `size`
/// a side and heights `low` to `high` can be in view.
fn visible(vp: &Mat4, off: [f32; 3], size: f32, low: f32, high: f32, k: f32) -> bool {
    let mut outside = [true; 5];
    for c in 0..8 {
        let x = (off[0] + if c & 1 == 0 { 0.0 } else { size }) * k;
        let z = (off[2] - if c & 2 == 0 { 0.0 } else { size }) * k;
        let bend = (x * x + z * z) / (2.0 * chunks::EARTH as f32);
        let y = off[1] + if c & 4 == 0 { low } else { high } - bend;
        let p = *vp * glam::Vec4::new(x, y, z, 1.0);
        outside[0] &= p.x < -p.w;
        outside[1] &= p.x > p.w;
        outside[2] &= p.y < -p.w;
        outside[3] &= p.y > p.w;
        outside[4] &= p.w < 0.0;
    }
    !outside.iter().any(|&o| o)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ground point's crevasse cell, as land.wgsl's vertex and fragment
    /// stages count it: `ground` is the point east and south of the origin
    /// times the drawing's scale `k`; the cell is counted in map metres and
    /// numbered on the world's grid.
    fn shader_cell(p: (f64, f64), origin: (f64, f64), k: f32) -> (f32, f32) {
        let c = origin_cells(origin, 0.0);
        let ground = ((p.0 - origin.0) as f32 * k, (origin.1 - p.1) as f32 * k);
        let map = (ground.0 / k, ground.1 / k);
        let g = (map.0 / 128.0 - 0.5, map.1 / 128.0 - 0.5);
        (g.0.floor() + c[0], g.1.floor() + c[1])
    }

    #[test]
    fn a_crevasse_cell_is_the_same_cell_after_the_origin_moves() {
        // Points of the ground (map metres east, north) seen from origins
        // far apart, as the frame snaps them, each with the drawing's scale
        // at its own eye; one move crosses x = 131 km, where a cell count
        // kept modulo 1024 would wrap.
        let snap = |x: f64, y: f64| ((x / 4096.0).floor() * 4096.0, (y / 4096.0).floor() * 4096.0);
        for p in [
            (150_000.3f64, 20_000.7f64),
            (-1_234_567.0, 345_678.9),
            (987_654.3, -2_100_000.7),
        ] {
            // The world's own cell.
            let world = (
                ((p.0 / 128.0 - 0.5).floor()) as f32,
                ((-p.1 / 128.0 - 0.5).floor()) as f32,
            );
            for (dx, dy, k) in [
                (-50_000.0, 0.0, 0.97),
                (0.0, 0.0, 1.0),
                (10_000.0, -3_000.0, 1.02),
                (-60_000.0, 45_000.0, 0.99),
            ] {
                let cell = shader_cell(p, snap(p.0 + dx, p.1 + dy), k);
                assert_eq!(cell, world, "{p:?} {dx} {dy} {k}");
            }
        }
    }

    /// The number of the lattice point of land.wgsl's `world_noise` (step
    /// `wave` metres) south-west of the ground point `p`, as the shader
    /// counts it from the frame's origin.
    fn shader_patch(p: (f64, f64), origin: (f64, f64), wave: f32) -> (f32, f32) {
        let c = origin_cells(origin, 0.0);
        let map = ((p.0 - origin.0) as f32, (origin.1 - p.1) as f32);
        let wrap = |v: f32| v - 1024.0 * (v / 1024.0).floor();
        (
            wrap((map.0 / wave).floor() + c[0] * (128.0 / wave)),
            wrap((map.1 / wave).floor() + c[1] * (128.0 / wave)),
        )
    }

    #[test]
    fn close_snow_keeps_submillimetre_registration_across_wraps() {
        for (x, y) in [(2048000.03, -1023999.98), (-2048000.03, 1023999.98)] {
            for dx in [-1.7, 0., 2.1] {
                let [east, south, ..] = close_map(x + dx, y + dx);
                for (p, expected) in [(east - dx as f32, x), (south + dx as f32, -y)] {
                    let error = (f64::from(p) - expected + 512.).rem_euclid(1024.) - 512.;
                    assert!(error.abs() < 0.0001);
                }
            }
        }
    }

    #[test]
    fn a_snow_patch_is_the_same_patch_after_the_origin_moves() {
        // Snow and rock are told apart by noise fixed to the world: each
        // of its lattice points keeps its number wherever the frame's
        // origin is (it was a pattern of the screen's pixels, and the
        // ground slid under it).
        let snap = |x: f64, y: f64| ((x / 4096.0).floor() * 4096.0, (y / 4096.0).floor() * 4096.0);
        for p in [
            (150_000.3f64, 20_000.7f64),
            (-1_234_567.0, 345_678.9),
            (987_654.3, -2_100_000.7),
        ] {
            for wave in [512.0f32, 128.0, 32.0, 8.0, 2.0] {
                let w = f64::from(wave);
                let wrap = |v: f64| v.rem_euclid(1024.0) as f32;
                let world = (wrap((p.0 / w).floor()), wrap((-p.1 / w).floor()));
                for (dx, dy) in [(-49_000.0, 0.0), (0.0, 0.0), (10_000.0, -3_000.0)] {
                    let cell = shader_patch(p, snap(p.0 + dx, p.1 + dy), wave);
                    assert_eq!(cell, world, "{p:?} {dx} {dy} {wave}");
                }
            }
        }
    }

    /// Where a point lies across and along the slots of a cell, as
    /// land.wgsl reads them from the stretch's axis (its doubled angle).
    fn slot_place(q: [f32; 2], axis: [f32; 2]) -> (f32, f32) {
        let a = 0.5 * axis[1].atan2(axis[0]);
        let sdir = [a.cos(), -a.sin()];
        let dot = |u: [f32; 2], v: [f32; 2]| u[0] * v[0] + u[1] * v[1];
        (dot(q, sdir).abs(), dot(q, [-sdir[1], sdir[0]]).abs())
    }

    /// How far a pixel reaches across the slots, as land.wgsl takes it
    /// from the pixel's steps on the ground (`dx`, `dy`, map metres) and
    /// the stretch's axis.
    fn across_pixel(dx: [f32; 2], dy: [f32; 2], axis: [f32; 2]) -> f32 {
        let a = 0.5 * axis[1].atan2(axis[0]);
        let sdir = [a.cos(), -a.sin()];
        let dot = |u: [f32; 2], v: [f32; 2]| u[0] * v[0] + u[1] * v[1];
        dot(dx, sdir).abs() + dot(dy, sdir).abs()
    }

    #[test]
    fn a_slots_edge_holds_as_the_stretch_turns_through_north_south() {
        // The axis's half-angle jumps from +90 to -90 degrees where the
        // stretch runs north-south: the edge's width must not jump with it.
        let axis = |deg: f32| {
            let r = (2.0 * deg).to_radians();
            [r.cos(), r.sin()]
        };
        for (dx, dy) in [([0.05, 0.0], [0.0, 0.8]), ([0.3, -0.1], [0.2, 2.5])] {
            let (a, b) = (
                across_pixel(dx, dy, axis(89.99)),
                across_pixel(dx, dy, axis(90.01)),
            );
            assert!((a - b).abs() < 0.01, "{a} then {b}");
            // And it is the pixel's reach, a metre or so, not kilometres.
            assert!(a < 3.0, "{a}");
        }
    }

    #[test]
    fn slots_keep_their_place_as_the_stretch_turns_through_a_right_angle() {
        // Either side of 90 degrees the axis's half-angle jumps from +90 to
        // -90 degrees; the slots must not move.
        let axis = |deg: f32| {
            let r = (2.0 * deg).to_radians();
            [r.cos(), r.sin()]
        };
        for q in [[37.0, -12.5], [-60.0, 41.0], [5.0, 63.0]] {
            let (a, b) = (slot_place(q, axis(89.99)), slot_place(q, axis(90.01)));
            assert!(
                (a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05,
                "{q:?}: {a:?} then {b:?}"
            );
        }
    }

    /// A view from 3 km up at map `x`, `y`, under a high sun.
    fn noon_from(x: f64, y: f64) -> View {
        View {
            sampled: std::time::Instant::now(),
            x,
            y,
            h: 3000.0,
            axes: glam::Mat3::IDENTITY,
            fov: 1.0,
            sun: Vec3::Y,
            sun_disc: Vec3::Y,
            sun_disc_elevation: 90.0,
            sun_elevation: 30.0,
            sun_color: Vec3::ONE,
            zenith: Vec3::splat(0.2),
            horizon: Vec3::splat(0.6),
            wind: [1.0, 0.0],
            haze: 1e5,
            moon: -Vec3::Y,
            moon_lit: 0.0,
            aurora: [0.0; 4],
            time: 0.0,
            above: 1.7,
            contact: Contact::default(),
            hut: glam::Vec4::ZERO,
            tractor: [0.; 4],
            shelters: Default::default(),
            pier: [0.; 4],
            lamp: glam::Vec4::ZERO,
        }
    }

    #[test]
    fn cloud_sheet_tracks_position_not_camera_or_ground_gusts() {
        let mut v = noon_from(290000., 1965000.);
        let [x, z, up, _] = v.cirrus();
        v.time = 100_000.;
        v.axes = glam::Mat3::from_rotation_y(2.);
        v.wind = [0., -1.];
        v.x += 500.;
        v.y += 1200.;
        v.h += 200.;
        let [a, b, h, _] = v.cirrus();
        assert!((a - x - 0.5).abs() < 0.001);
        assert!((b - z + 1.2).abs() < 0.001);
        assert!((h - up + 0.2).abs() < 0.001);
        v.time = 1.;
        let [east, south, ..] = v.cirrus();
        assert!((8.0..10.0).contains(&(1000. * (east - a).hypot(south - b))));
    }

    /// A node's new mesh is drawn only once it is all on the GPU: until
    /// then the node's old mesh stays drawn, and is what a newer mesh fades
    /// from; a newer mesh for the node takes the place of one still being
    /// sent. The node is then drawn (one numbered pass) without a fault.
    /// Needs a GPU (desk); with none it says so and passes.
    #[test]
    fn a_nodes_old_mesh_stays_drawn_and_faded_from_until_its_new_one_is_whole() -> Result<(), String>
    {
        let Ok(gpu) = gpu::Gpu::headless(&options()) else {
            eprintln!("no GPU here: not run");
            return Ok(());
        };
        let mut node = Node::ROOT;
        while crate::terrain::level_for(node.spacing()) != antarctica::tiles::Level::Fine {
            node = node.children()[0];
        }
        // Flat land `height` metres up, faded in already.
        let mesh = |light: u64, height: f32| Mesh {
            node,
            light,
            data: 0,
            fades: false,
            vertices: vec![
                chunks::Vertex {
                    pos: [0.0, height, 0.0],
                    before: height,
                    coarse: height,
                    before_coarse: height,
                    ..Default::default()
                };
                chunks::VERTICES
            ],
            low: height,
            high: height,
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut r = Renderer::new(&gpu, format, [64, 64]).unwrap();
        let light = |r: &Renderer| r.resident.get(&node).map(|n| n.light);
        r.take(&gpu, vec![mesh(1, 100.0)], |_| 0.0, usize::MAX);
        assert!(r.ready(node));
        // A word of the second sent: the first stays drawn; the second counts as had.
        r.take(&gpu, vec![mesh(2, 200.0)], |_| 0.0, 4);
        assert_eq!(light(&r), Some(1));
        assert_eq!(r.have().get(&node).map(|h| h.light), Some(2));
        // The third takes the second's place, and fades from the first.
        r.take(&gpu, vec![mesh(3, 300.0)], |_| 0.0, usize::MAX);
        assert_eq!(light(&r), Some(3));
        assert_eq!(r.slots.queue().count(), 0);
        assert_eq!(r.resident(), 1);
        let before = r
            .resident
            .get(&node)
            .and_then(|n| n.shown.as_ref())
            .and_then(|v| v.first())
            .map(|v| v.before);
        assert_eq!(before, Some(100.0));
        let (cx, cy) = node.corner();
        let half = node.size() / 2.0;
        let target = gpu::texture(
            &gpu.device,
            "picture",
            [64, 64],
            1,
            format,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let view = noon_from(cx + half, cy + half);
        r.draw(
            &gpu,
            &mut encoder,
            Output::Window(&target, [64, 64]),
            &view,
            &[node],
            &[],
        );
        gpu.queue.submit([encoder.finish()]);
        gpu.check().map_err(|e| e.0)
    }

    /// A window resized while the passes were still being made: the land is
    /// drawn into a picture of a size the renderer was not made for, and
    /// draws without a fault (its depth follows the picture). Needs a GPU
    /// (desk); with none it says so and passes.
    #[test]
    fn the_land_draws_into_a_picture_of_another_size_than_it_was_made_for() -> Result<(), String> {
        let Ok(gpu) = gpu::Gpu::headless(&options()) else {
            eprintln!("no GPU here: not run");
            return Ok(());
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut r = Renderer::new(&gpu, format, [64, 64]).unwrap();
        let target = gpu::texture(
            &gpu.device,
            "bigger",
            [96, 80],
            1,
            format,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let view = noon_from(0.0, 0.0);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        r.draw(
            &gpu,
            &mut encoder,
            Output::Window(&target, [96, 80]),
            &view,
            &[],
            &[],
        );
        gpu.queue.submit([encoder.finish()]);
        gpu.check().map_err(|e| e.0)
    }

    // Mean displayed green (a proxy for brightness) on either side of
    // the frame. Measure light transport, not a particular image.
    struct Meter {
        gpu: gpu::Gpu,
        picture: gpu::Picture,
        renderer: Renderer,
    }

    impl Meter {
        fn new() -> Result<Option<Self>, String> {
            let Ok(gpu) = gpu::Gpu::headless(&options()) else {
                eprintln!("no GPU here: not run");
                return Ok(None);
            };
            let picture = gpu::Picture::new(&gpu, [64, 64]);
            let renderer = Renderer::new(&gpu, picture.format(), picture.size())?;
            Ok(Some(Self {
                gpu,
                picture,
                renderer,
            }))
        }

        fn halves(&mut self, view: &View, scene: &[ThingVertex]) -> Result<[f32; 2], String> {
            self.measure(view, &[], scene)
        }

        fn measure(
            &mut self,
            view: &View,
            land: &[Node],
            scene: &[ThingVertex],
        ) -> Result<[f32; 2], String> {
            let Self {
                gpu,
                picture,
                renderer,
            } = self;
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            renderer.draw(
                gpu,
                &mut encoder,
                Output::Window(&picture.view, picture.size()),
                view,
                land,
                scene,
            );
            gpu.queue.submit([encoder.finish()]);
            let pixels = picture.pixels(gpu).map_err(|e| e.0)?;
            let mut sums = [0.; 2];
            for row in pixels.as_chunks::<4>().0.as_chunks::<64>().0 {
                for (sum, half) in sums.iter_mut().zip(row.as_chunks::<32>().0) {
                    *sum += half.iter().map(|p| f32::from(p[1])).sum::<f32>();
                }
            }
            Ok(sums.map(|sum| sum / (32. * 64. * 255.)))
        }
    }

    #[test]
    fn only_unobstructed_sky_registers_on_field_film() -> Result<(), String> {
        let Some(mut meter) = Meter::new()? else {
            return Ok(());
        };
        let gpu = &meter.gpu;
        let mut scene = Vec::new();
        shop(&mut scene).panelled(
            Vec3::new(-0.6, 0., -1.05),
            Vec3::new(1.2, 2., 0.1),
            [0.45; 3],
            Finish::Matte,
        );
        let mut view = noon_from(0., 0.);
        view.sun_disc = Vec3::new(-0.5, 0.1, -1.).normalize();
        let film = gpu::Picture::with_format(gpu, crate::spires::SIZE, meter.picture.format());
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        meter
            .renderer
            .draw(gpu, &mut encoder, Output::Film(&film), &view, &[], &scene);
        gpu.queue.submit([encoder.finish()]);
        let negative = film.pixels(gpu).map_err(|e| e.0)?;
        let [w, h] = film.size();
        let mut cover = [0.; 2];
        for (i, pixel) in negative.as_chunks::<4>().0.iter().enumerate() {
            let x = i as u32 % w;
            cover[usize::from(x >= w / 2)] += f32::from(pixel[3]);
        }
        let [panel, sky] = cover.map(|sum| sum * 2. / (w * h) as f32 / 255.);
        assert!(panel > 0.97 && sky < 0.03, "panel {panel}, sky {sky}");
        // The exposure is smaller than a window in play, larger here.
        assert_eq!(meter.renderer.size, meter.picture.size());
        Ok(())
    }

    #[test]
    fn moonrise_does_not_switch_on_the_solar_return_from_snow() -> Result<(), String> {
        let Some(mut meter) = Meter::new()? else {
            return Ok(());
        };
        // Look down on a patch of plateau. Hold sky colour fixed and
        // block the direct beam, isolating the return from inland snow.
        let store = crate::terrain::Store::open(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data"),
        )?;
        let centre = 1 << (chunks::MAX_DEPTH - 1);
        let node = Node {
            depth: chunks::MAX_DEPTH,
            ix: centre,
            iy: centre,
        };
        let shadow = chunks::Sun {
            map: [0., 1.],
            elevation: -6.,
        };
        let mesh = chunks::build(&store, &chunks::Job::new(node, shadow, 0));
        let mut view = noon_from(node.size() / 2., node.size() / 2.);
        view.h = f64::from(mesh.high) + 20.;
        view.axes = glam::Mat3::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        meter
            .renderer
            .take(&meter.gpu, vec![mesh], |_| 0., usize::MAX);
        let mut sample = |key: Vec3, disc: Vec3| -> Result<f32, String> {
            view.sun = key;
            view.sun_disc = disc;
            view.sun_disc_elevation = disc.y.asin().to_degrees();
            let [a, b] = meter.measure(&view, &[node], &[])?;
            Ok((a + b) * 0.5)
        };
        let below = Vec3::new(0., -0.1, -1.).normalize();
        let high = Vec3::new(0., 0.8, -1.).normalize();
        let dusk = sample(below, below)?;
        let moon = sample(high, below)?;
        let sun = sample(high, high)?;
        assert!(
            (moon - dusk).abs() < 0.01 && sun > moon + 0.03,
            "dusk {dusk}, moon {moon}, sun {sun}"
        );
        Ok(())
    }

    fn shop(out: &mut Vec<ThingVertex>) -> crate::cockpit::Shop<'_> {
        crate::cockpit::Shop {
            out,
            axes: glam::Mat3::IDENTITY,
            origin: Vec3::ZERO,
        }
    }

    // Two adjacent flat samples facing the eye at z = -1.
    fn panels(left: Finish, right: Finish) -> Vec<ThingVertex> {
        let mut scene = Vec::new();
        for (x, finish) in [(-0.5, left), (0.5, right)] {
            shop(&mut scene).panelled(
                Vec3::new(x, 0., -1.05),
                Vec3::new(1., 2., 0.1),
                [0.55; 3],
                finish,
            );
        }
        scene
    }

    #[test]
    fn porch_light_fades_from_door_to_snow() -> Result<(), String> {
        let Some(mut meter) = Meter::new()? else {
            return Ok(());
        };
        let mut view = noon_from(0., 0.);
        view.sun_disc_elevation = -20.;
        view.sun_color = Vec3::ZERO;
        view.zenith = Vec3::splat(0.01);
        view.horizon = Vec3::splat(0.02);
        let boards = panels(Finish::Timber, Finish::Timber);
        let mut at = |distance: f32| {
            view.hut = glam::vec4(0., 0., 2.09 + distance, 1.);
            meter.halves(&view, &boards).map(|[l, r]| (l + r) * 0.5)
        };
        let ramp = [at(0.)?, at(2.)?, at(4.)?, at(4.9)?, at(5.1)?];
        let [door, middle, end, edge, beyond] = ramp;
        assert!(
            door > middle && middle > end && end > edge && (edge - beyond).abs() < 0.01,
            "ramp {ramp:?}"
        );
        Ok(())
    }

    #[test]
    fn only_the_track_receives_the_tractor_shadow() -> Result<(), String> {
        let Some(mut meter) = Meter::new()? else {
            return Ok(());
        };
        let mut view = noon_from(0., 0.);
        view.sun = Vec3::new(0., 0.5, 1.).normalize();
        let scene = panels(Finish::Track, Finish::Enamel);
        let [open, hull] = meter.halves(&view, &scene)?;
        view.tractor = [0., 2.5, 1., 0.];
        let [shade, parked] = meter.halves(&view, &scene)?;
        assert!(shade < open * 0.8, "track {open} vs {shade}");
        assert!((hull - parked).abs() < 0.01, "hull {hull} vs {parked}");
        Ok(())
    }

    /// The operator must still see the contrast of a dark marker against
    /// snow, but the pane must actually be there and catch the light.
    #[test]
    fn glazing_transmits_most_of_the_contrast() -> Result<(), String> {
        let Some(mut meter) = Meter::new()? else {
            return Ok(());
        };
        let mut scene = Vec::new();
        for (x, tone) in [(-1., 0.03), (1., 0.9)] {
            shop(&mut scene).panelled(
                Vec3::new(x, 0., -2.),
                Vec3::new(2., 4., 0.1),
                [tone; 3],
                Finish::Matte,
            );
        }
        let mut contrast =
            |scene: &[ThingVertex]| meter.halves(&noon_from(0., 0.), scene).map(|[l, r]| r - l);
        let open = contrast(&scene)?;
        shop(&mut scene).pane(-Vec3::Z, Vec3::X, Vec3::Y, Finish::Pane);
        let glazed = contrast(&scene)?;
        assert!(
            open > 0.25 && (0.65 * open..open).contains(&glazed),
            "open {open}, behind glass {glazed}"
        );
        Ok(())
    }

    fn field_hut() -> crate::hut::Hut {
        use crate::terrain::{Ground, Land};
        struct Flat;
        impl Land for Flat {
            fn ground(&mut self, _: f64, _: f64, _: f32) -> Ground {
                Ground::default()
            }
        }
        crate::hut::Hut::build(&mut Flat, crate::traverse::Line::East)
    }

    #[test]
    fn a_glimpse_of_the_aerial_keeps_the_station_in_the_scene() {
        let hut = field_hut();
        let p = crate::traverse::START;
        let mut view = noon_from(p.x, p.y - 112.);
        view.h = 1.6;
        view.fov = 0.025;
        let render = |view: &View| {
            let mut scene = Vec::new();
            hut.faces(
                &mut scene,
                view,
                crate::hut::Panel::Kit,
                0.9,
                &Frustum::new(view.view_proj(1.)),
            );
            scene
        };
        let centre = hut.origin(view.x, view.y, view.h);
        let ray = (centre + 12. * Vec3::Y).normalize();
        view.axes = glam::Mat3::from_quat(glam::Quat::from_rotation_arc(Vec3::NEG_Z, ray));
        assert!(view.view_proj(1.).project_point3(centre).y < -1.);
        assert!(
            render(&view)
                .iter()
                .any(|v| v.finish == Finish::Beacon as u32)
        );
        view.axes = glam::Mat3::from_rotation_y(std::f32::consts::PI);
        view.fov = 1.6;
        assert!(render(&view).is_empty());
    }

    #[test]
    fn north_and_side_glass_both_contribute_in_either_direction() -> Result<(), String> {
        use crate::traverse::START;
        let Some(mut meter) = Meter::new()? else {
            return Ok(());
        };
        let hut = field_hut();
        // From the ramp through the north opening at x = 1.8, over the
        // bunks and between two mullions of the eastern clerestory.
        // Reverse the ray too: a fixed ordering of the walls cannot work.
        let ramp = Vec3::new(0., 1.2, -7.);
        let east = ramp + 1.2 * (Vec3::new(3., 2.11, -0.33) - ramp);
        for (eye, target, near_normal) in [(ramp, east, Vec3::NEG_Z), (east, ramp, Vec3::X)] {
            let offset = hut.origin(START.x, START.y, 0.) + eye;
            let k = chunks::scale_at(START.x, START.y);
            let mut view = noon_from(
                START.x + f64::from(offset.x) / k,
                START.y - f64::from(offset.z) / k,
            );
            view.h = f64::from(offset.y);
            view.hut = hut.origin(view.x, view.y, view.h).extend(1.);
            let ray = (target - eye).normalize();
            view.axes = glam::Mat3::from_quat(glam::Quat::from_rotation_arc(Vec3::NEG_Z, ray));
            view.fov = 0.004;
            view.sun_disc_elevation = -20.;
            view.sun_color = Vec3::ZERO;
            view.zenith = Vec3::splat(0.01);
            view.horizon = Vec3::splat(0.02);
            let mut scene = Vec::new();
            hut.faces(
                &mut scene,
                &view,
                crate::hut::Panel::Wind(&[]),
                0.5,
                &Frustum::new(view.view_proj(1.)),
            );
            let mut light =
                |scene: &[ThingVertex]| meter.halves(&view, scene).map(|[l, r]| (l + r) * 0.5);
            let both = light(&scene)?;
            scene.retain(|v| {
                v.finish != Finish::Window as u32 || Vec3::from(v.normal).dot(near_normal) > 0.5
            });
            let near = light(&scene)?;
            scene.retain(|v| v.finish != Finish::Window as u32);
            let open = light(&scene)?;
            let sky = light(&[])?;
            assert!(
                (sky - open).abs() < 0.005,
                "blocked sightline: sky {sky}, open {open}"
            );
            assert!(
                near > open + 0.01 && both > near + 0.002,
                "eye {eye}, open {open}, near {near}, both {both}"
            );
        }
        Ok(())
    }

    /// Neither the light on the aerial nor the glowing window is a
    /// screen marker. Five optical depths should swallow both.
    #[test]
    fn the_lights_of_kestrel_disappear_in_a_whiteout() -> Result<(), String> {
        let Some(mut meter) = Meter::new()? else {
            return Ok(());
        };
        let mut view = noon_from(0., 0.);
        view.sun_disc_elevation = -20.;
        view.sun_color = Vec3::ZERO;
        view.zenith = Vec3::splat(0.01);
        view.horizon = Vec3::splat(0.02);
        view.hut = glam::vec4(0., 0., -223., 1.);
        let mut lights = Vec::new();
        for (x, finish) in [(-62., Finish::Beacon), (62., Finish::Window)] {
            shop(&mut lights).pane(
                Vec3::new(x, 0., -220.),
                Vec3::X * 62.,
                Vec3::Y * 124.,
                finish,
            );
        }
        let mut contrast = |range| -> Result<[f32; 2], String> {
            view.haze = range;
            let [a, b] = meter.halves(&view, &[])?;
            let [lens, glass] = meter.halves(&view, &lights)?;
            Ok([lens - a, glass - b])
        };
        let clear = contrast(150_000.)?;
        let fog = contrast(40.)?;
        for (bright, dim) in clear.into_iter().zip(fog) {
            assert!(
                bright > 0.04 && dim.abs() < bright * 0.15,
                "clear {clear:?}, fog {fog:?}"
            );
        }
        Ok(())
    }

    /// The shaders parse and validate (no GPU needed).
    #[test]
    fn the_shaders_are_valid() -> Result<(), String> {
        for (name, src) in [
            ("land", include_str!("land.wgsl")),
            ("map", include_str!("map.wgsl")),
        ] {
            gpu::wgsl::check(&gpu::wgsl::join(&[src])).map_err(|e| format!("{name}: {e}"))?;
        }
        Ok(())
    }
}
