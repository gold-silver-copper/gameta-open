//! HARD RESET blends instanced scenery and equipment with a dynamic
//! character mesh. Both share procedural materials, sun and shadow cascades,
//! lamps kept in their rooms by a grid of the room's own blocks, glass,
//! light effects, then bloom, contact occlusion, the film curve and FXAA.
//! The HUD is painted last and the frame is submitted here.

mod avatar;
mod bots;
mod cargo;
mod draw;
mod fx;
mod gear;
mod mesh;
mod tailor;
#[cfg(test)]
mod tests;
mod visibility;
mod voxel;

use crate::api::{Light, Mat, Preview, Room, View};
use avatar::{Mode, Pose};
pub(crate) use draw::two_bone;
use draw::{Inst, Item, Pen, Shape, Vis};
use glam::{Mat4, Quat, Vec3, Vec4};
use gpu::wgpu;
use gpu::wgpu::util::DeviceExt as _;
use std::f32::consts::FRAC_PI_2;
use std::ops::Range;
use visibility::{BINS, Bounds, Frustum};

const SCENE: &str = include_str!("render/scene.wgsl");
const SHADOW: &str = include_str!("render/shadow.wgsl");
const POST: &str = include_str!("render/post.wgsl");

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const LDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Texels along a side of each shadow cascade.
const SHADOW_SIZE: u32 = 2048;
/// How far along the view each cascade ends (m).
const CASCADES: [f32; 2] = [11.0, 48.0];
/// The most lamps a frame lights with (the shader's array).
const MAX_LIGHTS: usize = 32;
/// What a lamp of power 1 is worth to the shader.
const LAMP: f32 = 10.0;
/// The eye's near plane (m).
const NEAR: f32 = 0.05;

/// The scene shader's `Globals`, field for field.
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Globals {
    to_clip: Mat4,
    from_clip: Mat4,
    shadow: [Mat4; 2],
    eye: Vec4,
    sun_dir: Vec4,
    sun_col: Vec4,
    sky_col: Vec4,
    hor_col: Vec4,
    vox_min: Vec4,
    vox_dim: Vec4,
    misc: Vec4,
    lights: [Vec4; MAX_LIGHTS * 2],
    panels: [voxel::Panels; MAX_LIGHTS],
    light_bins: visibility::LightBins,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PostUniform {
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
}

/// Instances of one shape, next to each other in a buffer.
#[derive(Clone, Copy)]
struct Run {
    shape: Shape,
    vis: Vis,
    start: u32,
    end: u32,
}

struct Pipes {
    depth: wgpu::RenderPipeline,
    skin_depth: wgpu::RenderPipeline,
    opaque: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    snow: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    fx: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    skin: wgpu::RenderPipeline,
    skin_shadow: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    blur_h: wgpu::RenderPipeline,
    blur_v: wgpu::RenderPipeline,
    tone: wgpu::RenderPipeline,
    fxaa: wgpu::RenderPipeline,
}

/// What a frame is drawn into before it reaches the window, for one size.
struct Targets {
    size: [u32; 2],
    hdr: wgpu::TextureView,
    depth: wgpu::TextureView,
    bloom_a: wgpu::TextureView,
    bloom_b: wgpu::TextureView,
    ldr: wgpu::TextureView,
    bright: wgpu::BindGroup,
    blur_h: wgpu::BindGroup,
    blur_v: wgpu::BindGroup,
    tone: wgpu::BindGroup,
    fxaa: wgpu::BindGroup,
}

/// The eye for one frame.
struct Cam {
    eye: Vec3,
    fwd: Vec3,
    /// From the eye's frame (-Z ahead) to the world.
    rot: Quat,
    fov: f32,
    aspect: f32,
    view_proj: Mat4,
}

/// The sun and sky for one frame.
struct Sky {
    toward: Vec3,
    sun: Vec3,
    zenith: Vec3,
    horizon: Vec3,
}

pub struct Renderer {
    srgb_target: bool,
    pipes: Pipes,
    meshes: mesh::Meshes,
    figure: tailor::Stream,
    gait: avatar::Gait,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    grid: voxel::Grid,
    moving: voxel::Moving,
    /// The room's fixed blocks, and its fixed glass.
    statics: gpu::Dynamic,
    static_glass: gpu::Dynamic,
    room_bounds: Vec<Bounds>,
    room_ranges: Vec<Range<u32>>,
    glass_count: u32,
    solids: gpu::Dynamic,
    glass: gpu::Dynamic,
    effects: gpu::Dynamic,
    items: Vec<Item>,
    glass_items: Vec<Item>,
    fx_items: Vec<Item>,
    runs: [Vec<Run>; 3],
    scratch: Vec<Inst>,
    lights_scratch: Vec<Light>,
    globals: wgpu::Buffer,
    scene_bind: wgpu::BindGroup,
    shadow_layers: Vec<wgpu::TextureView>,
    shadow_uniforms: Vec<wgpu::Buffer>,
    shadow_binds: Vec<wgpu::BindGroup>,
    post_layout: wgpu::BindGroupLayout,
    post_uniform: wgpu::Buffer,
    linear: wgpu::Sampler,
    targets: Option<Targets>,
    painter: gpu::Painter,
    /// Where a previewed character or device stands, and which way it faces.
    podium: (Vec3, f32),
    exposure: f32,
    /// How much of the sky the eye sees, 0..1.
    open: f32,
    reviewing: bool,
    last_time: f32,
}

/// The way `yaw` and `pitch` look (yaw 0 is -Z, turning right; pitch up).
fn heading(yaw: f32, pitch: f32) -> Vec3 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    Vec3::new(sy * cp, sp, -cy * cp)
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0.0, 1.0))
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// Camera cover must not thin the snow visible through a doorway. The
// shader tests shelter at each flake, not at the viewer.
fn snowfall(amount: f32, preview: bool) -> u32 {
    if preview {
        return 0;
    }
    (10_240.0 * amount.clamp(0.0, 1.0)) as u32
}

fn sky(daylight: f32, precipitation: f32) -> Sky {
    let day = daylight.clamp(0.0, 1.0);
    let cloud = precipitation.clamp(0.0, 1.0);
    let elev = 0.14 + 0.72 * day;
    // From the north-west: into the window wall of a room that looks north.
    let toward = Vec3::new(-0.42 * elev.cos(), elev.sin(), -0.9 * elev.cos()).normalize_or(Vec3::Y);
    let warm = mix(
        Vec3::new(1.0, 0.5, 0.26),
        Vec3::new(1.0, 0.95, 0.88),
        smooth(0.2, 0.75, day),
    );
    let moon = Vec3::new(0.3, 0.42, 0.7) * 0.14 * (1.0 - smooth(0.04, 0.22, day));
    let sun = warm * (4.6 * smooth(0.06, 0.4, day) * (1.0 - 0.8 * cloud)) + moon;
    let grey = Vec3::splat(0.32) * (0.08 + day);
    let zenith = mix(
        Vec3::new(0.005, 0.009, 0.024),
        Vec3::new(0.2, 0.42, 0.85),
        smooth(0.05, 0.5, day),
    );
    let dusk =
        Vec3::new(0.85, 0.42, 0.24) * smooth(0.05, 0.25, day) * (1.0 - smooth(0.3, 0.6, day));
    let horizon = mix(
        Vec3::new(0.016, 0.022, 0.042),
        Vec3::new(0.72, 0.82, 0.93),
        smooth(0.08, 0.55, day),
    ) + dusk;
    Sky {
        toward,
        sun,
        zenith: mix(zenith, grey, cloud * 0.8),
        horizon: mix(horizon, grey * 1.3, cloud * 0.8),
    }
}

/// The eye, its aim, its field of view and the picture's shift for something
/// small held over the podium: `reach` off at zoom 1, nearer as it zooms.
fn close_up(podium: Vec3, front: Vec3, reach: f32, zoom: f32) -> (Vec3, Vec3, f32, f32) {
    let aim = podium + Vec3::Y * 1.3;
    let eye = aim + front * (reach / zoom.clamp(0.6, 2.0)) + Vec3::Y * (reach * 0.1);
    (eye, (aim - eye).normalize_or(-front), 0.7, 0.4)
}

/// A layout entry for something the fragment stage reads.
fn reads(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        count: None,
        visibility: wgpu::ShaderStages::FRAGMENT,
        binding,
        ty,
    }
}

/// A texture of one sample a texel, read as `sample_type` says.
fn texture_of(
    sample_type: wgpu::TextureSampleType,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        multisampled: false,
        view_dimension,
        sample_type,
    }
}

/// The runs of one shape (and one visibility) in `items`, as they lie.
fn runs_of(items: &[Item], runs: &mut Vec<Run>) {
    runs.clear();
    for (i, item) in (0u32..).zip(items) {
        match runs.last_mut() {
            Some(r) if r.shape == item.shape && r.vis == item.vis => r.end = i + 1,
            _ => runs.push(Run {
                shape: item.shape,
                vis: item.vis,
                start: i,
                end: i + 1,
            }),
        }
    }
}

impl Renderer {
    pub fn new(gpu: &gpu::Gpu, format: wgpu::TextureFormat, room: &Room) -> Self {
        let device = &gpu.device;
        let meshes = mesh::Meshes::build();
        let buffer = |label: &str, contents: &[u8], usage: wgpu::BufferUsages| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                usage,
                contents,
                label: Some(label),
            })
        };
        let vertices = buffer(
            "hr vertices",
            bytemuck::cast_slice(&meshes.vertices),
            wgpu::BufferUsages::VERTEX,
        );
        let indices = buffer(
            "hr indices",
            bytemuck::cast_slice(&meshes.indices),
            wgpu::BufferUsages::INDEX,
        );

        // The room: its opaque blocks, its glass, and the grid of its walls.
        let clear = |m: Mat| matches!(m, Mat::Glass | Mat::Water);
        let part = |want: bool| -> Vec<Inst> {
            let of = room.blocks.iter().filter(|b| clear(b.mat) == want);
            of.map(|b| draw::block(b, 0.0)).collect()
        };
        let (opaque, see_through) = (part(false), part(true));
        let mut statics = gpu::Dynamic::new("hr room", wgpu::BufferUsages::VERTEX);
        let mut static_glass = gpu::Dynamic::new("hr room glass", wgpu::BufferUsages::VERTEX);
        statics.write(gpu, bytemuck::cast_slice(&opaque));
        static_glass.write(gpu, bytemuck::cast_slice(&see_through));
        let grid = voxel::Grid::build(&room.blocks);
        let [nx, ny, nz] = grid.dim;
        let extent = wgpu::Extent3d {
            width: nx,
            height: ny,
            depth_or_array_layers: nz,
        };
        let cells = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hr cells"),
            size: extent,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            mip_level_count: 1,
            sample_count: 1,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            cells.as_image_copy(),
            &grid.data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(nx),
                rows_per_image: Some(ny),
            },
            extent,
        );
        let cells = cells.create_view(&wgpu::TextureViewDescriptor::default());

        // What the shaders read.
        let stage = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let scene_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hr scene"),
            entries: &[
                gpu::post::uniform_in(0, stage),
                reads(
                    1,
                    texture_of(
                        wgpu::TextureSampleType::Depth,
                        wgpu::TextureViewDimension::D2Array,
                    ),
                ),
                reads(
                    2,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                ),
                reads(
                    3,
                    texture_of(
                        wgpu::TextureSampleType::Float { filterable: true },
                        wgpu::TextureViewDimension::D3,
                    ),
                ),
                gpu::post::sampler(4),
            ],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hr shadow"),
            entries: &[gpu::post::uniform_in(0, wgpu::ShaderStages::VERTEX)],
        });
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hr post"),
            entries: &[
                gpu::post::uniform(0),
                gpu::post::picture(1, true),
                gpu::post::picture(2, true),
                gpu::post::depth(3),
                gpu::post::sampler(4),
            ],
        });

        let pipes = pipelines(device, format, &scene_layout, &shadow_layout, &post_layout);

        let globals = gpu::post::uniform_buffer(device, "hr globals", size_of::<Globals>() as u64);
        let post_uniform =
            gpu::post::uniform_buffer(device, "hr post", size_of::<PostUniform>() as u64);
        let map = gpu::shadow::map(device, "hr shadow", SHADOW_SIZE, CASCADES.len() as u32);
        let compare = gpu::shadow::sampler(device, "hr shadow", wgpu::CompareFunction::LessEqual);
        let linear = gpu::post::sampler_linear(device, "hr linear");
        let scene_bind = gpu::post::bind(
            device,
            "hr scene",
            &scene_layout,
            &[
                globals.as_entire_binding(),
                wgpu::BindingResource::TextureView(&map.all),
                wgpu::BindingResource::Sampler(&compare),
                wgpu::BindingResource::TextureView(&cells),
                wgpu::BindingResource::Sampler(&linear),
            ],
        );
        let shadow_uniforms: Vec<wgpu::Buffer> = map
            .layers
            .iter()
            .map(|_| gpu::post::uniform_buffer(device, "hr sun", 64))
            .collect();
        let shadow_binds = shadow_uniforms
            .iter()
            .map(|b| gpu::post::bind(device, "hr sun", &shadow_layout, &[b.as_entire_binding()]))
            .collect();

        Renderer {
            srgb_target: format.is_srgb(),
            pipes,
            meshes,
            figure: tailor::Stream::new(),
            gait: avatar::Gait::default(),
            vertices,
            indices,
            grid,
            moving: voxel::Moving::default(),
            statics,
            static_glass,
            room_bounds: opaque.iter().map(|b| Bounds::new(b, Shape::Cube)).collect(),
            room_ranges: Vec::new(),
            glass_count: see_through.len() as u32,
            solids: gpu::Dynamic::new("hr solids", wgpu::BufferUsages::VERTEX),
            glass: gpu::Dynamic::new("hr glass", wgpu::BufferUsages::VERTEX),
            effects: gpu::Dynamic::new("hr effects", wgpu::BufferUsages::VERTEX),
            items: Vec::new(),
            glass_items: Vec::new(),
            fx_items: Vec::new(),
            runs: [Vec::new(), Vec::new(), Vec::new()],
            scratch: Vec::new(),
            lights_scratch: Vec::new(),
            globals,
            scene_bind,
            shadow_layers: map.layers,
            shadow_uniforms,
            shadow_binds,
            post_layout,
            post_uniform,
            linear,
            targets: None,
            painter: gpu::Painter::new(device, format),
            podium: (room.spawn, room.yaw),
            exposure: 1.0,
            open: 0.0,
            reviewing: false,
            last_time: 0.0,
        }
    }

    pub fn draw(
        &mut self,
        gpu: &gpu::Gpu,
        target: &wgpu::TextureView,
        size: [u32; 2],
        view: &View<'_>,
        hud: &gpu::Paint,
    ) {
        let size = size.map(|v| v.max(1));
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            self.targets = Some(self.make_targets(&gpu.device, size));
        }
        let elapsed = view.time - self.last_time;
        // Route time can pause, seek or go backwards independently of play.
        // Do not transfer contact history between a runner and the player.
        if self.reviewing != view.review {
            self.gait = avatar::Gait::default();
            self.reviewing = view.review;
        }
        if !view.review {
            self.gait.update(view, elapsed);
        }
        let dt = elapsed.clamp(0.0, 0.1);
        self.last_time = view.time;
        let ease = |rate: f32| 1.0 - (-dt * rate).exp();

        let cam = self.camera(view, size);
        let sky = sky(view.daylight, view.rain + view.snow);
        let day = view.daylight.clamp(0.0, 1.0);
        self.open = self.grid.sky(cam.eye);
        let indoors = 1.3 - 0.05 * day;
        let outdoors = 2.0 - 1.2 * day;
        let want = indoors + (outdoors - indoors) * self.open;
        self.exposure += (want - self.exposure) * ease(2.5);

        self.collect(view, &cam);
        self.upload(gpu);
        self.gather_lights(view, &cam);
        self.uniforms(gpu, view, &cam, &sky);

        let mut enc = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("hard reset"),
            });
        let flakes = snowfall(view.snow, view.preview.is_some());
        self.encode(&mut enc, target, flakes);
        self.painter
            .draw(gpu, &mut enc, (target, size), None, &[hud]);
        gpu.queue.submit([enc.finish()]);
    }

    fn make_targets(&self, device: &wgpu::Device, size: [u32; 2]) -> Targets {
        let both = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let small = size.map(|v| (v / 4).max(1));
        let hdr = gpu::texture(device, "hr hdr", size, 1, HDR, both);
        let depth = gpu::depth::texture(device, size, 1, wgpu::TextureUsages::TEXTURE_BINDING);
        let bloom_a = gpu::texture(device, "hr bloom a", small, 1, HDR, both);
        let bloom_b = gpu::texture(device, "hr bloom b", small, 1, HDR, both);
        let ldr = gpu::texture(device, "hr ldr", size, 1, LDR, both);
        let bind = |first: &wgpu::TextureView, second: &wgpu::TextureView| {
            gpu::post::bind(
                device,
                "hr post",
                &self.post_layout,
                &[
                    self.post_uniform.as_entire_binding(),
                    wgpu::BindingResource::TextureView(first),
                    wgpu::BindingResource::TextureView(second),
                    wgpu::BindingResource::TextureView(&depth),
                    wgpu::BindingResource::Sampler(&self.linear),
                ],
            )
        };
        Targets {
            size,
            bright: bind(&hdr, &hdr),
            blur_h: bind(&bloom_a, &bloom_a),
            blur_v: bind(&bloom_b, &bloom_b),
            tone: bind(&hdr, &bloom_a),
            fxaa: bind(&ldr, &ldr),
            hdr,
            depth,
            bloom_a,
            bloom_b,
            ldr,
        }
    }

    /// The play camera, or the fixed one a preview is seen from: in front
    /// of the podium, the subject at seven tenths of the screen's width.
    fn camera(&self, view: &View<'_>, [w, h]: [u32; 2]) -> Cam {
        let aspect = w as f32 / h as f32;
        let (podium, facing) = self.podium;
        let front = heading(facing, 0.0);
        let (eye, fwd, fov, shift) = match view.preview {
            None => {
                let pitch = view.pitch.clamp(-1.54, 1.54);
                (view.eye, heading(view.yaw, pitch), view.fov, 0.0)
            }
            Some(Preview::Avatar { zoom, .. }) => {
                let z = zoom.clamp(1.0, 2.5);
                let tall = avatar::stature(&view.avatar);
                let aim = podium + Vec3::Y * tall * (0.52 + 0.4 * (z - 1.0) / 1.5);
                let eye = aim + front * (1.86 * tall / z) + Vec3::Y * 0.12;
                (eye, (aim - eye).normalize_or(-front), 0.7, 0.4)
            }
            Some(Preview::Gear { zoom, .. }) => close_up(podium, front, 0.95, zoom),
            Some(Preview::Item { zoom, item, .. }) => {
                close_up(podium, front, cargo::frame(&item).1, zoom)
            }
        };
        let lean = if view.review && view.ghost.is_some() {
            0.0
        } else {
            view.body.lean.clamp(-1.0, 1.0) * 0.06
        };
        let right = fwd.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = (Vec3::Y + right * lean).normalize_or(Vec3::Y);
        let look = glam::camera::rh::view::look_to_mat4(eye, fwd, up);
        let fov = fov.clamp(0.3, 2.6);
        let slide = Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::Z, Vec4::new(shift, 0.0, 0.0, 1.0));
        let yaw = fwd.x.atan2(-fwd.z);
        let pitch = fwd.y.clamp(-1.0, 1.0).asin();
        Cam {
            eye,
            fwd,
            rot: Quat::from_rotation_y(-yaw) * Quat::from_rotation_x(pitch),
            fov,
            aspect,
            view_proj: slide * gpu::depth::projection(fov, aspect, NEAR) * look,
        }
    }

    /// A pen for something looked at on the podium: its `centre` held at
    /// eye height, bobbing a little, turned by `turn`.
    fn stand(&mut self, centre: Vec3, turn: f32, time: f32) -> Pen<'_> {
        let (podium, facing) = self.podium;
        let rot = Quat::from_rotation_y(-(facing + turn));
        let bob = Vec3::Y * (1.3 + 0.012 * (time * 1.1).sin());
        Pen {
            out: &mut self.items,
            base: Mat4::from_rotation_translation(rot, podium + bob - rot * centre),
            vis: Vis::Both,
            flag: 1.0,
        }
    }

    /// Everything that moves, as this frame's items.
    fn collect(&mut self, view: &View<'_>, cam: &Cam) {
        self.figure.cloth.clear();
        self.moving.clear();
        self.items.clear();
        self.glass_items.clear();
        self.fx_items.clear();
        for prop in view.props.iter().filter(|p| !p.broken) {
            for b in prop.blocks() {
                self.moving.add(b, prop.kind);
                let item = Item {
                    shape: Shape::Cube,
                    vis: Vis::Both,
                    inst: draw::block(&b, 1.0),
                };
                if matches!(b.mat, Mat::Glass | Mat::Water) {
                    self.glass_items.push(item);
                } else {
                    self.items.push(item);
                }
            }
        }
        let (podium, facing) = self.podium;
        match view.preview {
            None => {
                // During review a supplied ghost is the runner seen by a
                // detached camera. Draw just that runner, never an observer.
                let spectator = view.review && view.ghost.is_some();
                let gait = if view.review {
                    avatar::Gait::follow(&view.body, view)
                } else {
                    self.gait
                };
                let pose = Pose {
                    cam: (!spectator).then_some((
                        view.eye,
                        view.yaw,
                        view.pitch.clamp(-1.54, 1.54),
                    )),
                    air: gait.air(),
                    time: view.time,
                    mode: if spectator { Mode::Third } else { Mode::First },
                    terrain: Some(view.terrain),
                    gait,
                };
                // Free flight and a wall-shortened orbit can pass through
                // the runner. Hide the mesh while the lens is inside it.
                let delta = view.eye - view.body.feet;
                let axis = Vec3::Y * delta.y.max(0.0).min(view.body.height);
                if !spectator || delta.distance(axis) > 0.55 {
                    avatar::draw(
                        &mut self.figure.cloth,
                        &mut self.items,
                        &view.avatar,
                        &view.gear,
                        &view.body,
                        &pose,
                    );
                }
                if !view.review
                    && let Some(ghost) = &view.ghost
                {
                    let gait = avatar::Gait::follow(ghost, view);
                    let pose = Pose {
                        cam: None,
                        air: gait.air(),
                        time: view.time,
                        mode: Mode::Ghost,
                        terrain: Some(view.terrain),
                        gait,
                    };
                    avatar::draw(
                        &mut self.figure.cloth,
                        &mut self.items,
                        &view.avatar,
                        &view.gear,
                        ghost,
                        &pose,
                    );
                }
                for (i, bot) in view.bots.iter().enumerate() {
                    bots::draw(&mut self.items, bot, i, view.time);
                }
                for effect in view.effects {
                    fx::draw(&mut self.fx_items, effect, cam.rot);
                }
            }
            Some(Preview::Avatar { turn, .. }) => {
                let body = crate::api::Body {
                    feet: podium,
                    yaw: facing + turn,
                    ground: true,
                    ..Default::default()
                };
                let pose = Pose {
                    cam: None,
                    air: 0.0,
                    time: view.time,
                    mode: Mode::Third,
                    terrain: None,
                    gait: avatar::Gait::default(),
                };
                avatar::draw(
                    &mut self.figure.cloth,
                    &mut self.items,
                    &view.avatar,
                    &view.gear,
                    &body,
                    &pose,
                );
            }
            Some(Preview::Gear { turn, .. }) => {
                let mut pen = self.stand(gear::CENTRE, FRAC_PI_2 + turn, view.time);
                gear::draw(&mut pen, &view.gear, view.time, 0.0);
            }
            Some(Preview::Item { turn, item, .. }) => {
                let (centre, _, best) = cargo::frame(&item);
                let mut pen = self.stand(centre, best + turn, view.time);
                cargo::draw(&mut pen, &item, view.time);
            }
        }
        // Cull after collecting moving panels: even an offscreen door can
        // screen a visible lamp. Keep offscreen shadow casters in both cascades.
        let frustum = Frustum::new(cam.view_proj);
        frustum.ranges(&self.room_bounds, &mut self.room_ranges);
        let visible = |i: &Item| frustum.sees(&Bounds::new(&i.inst, i.shape));
        self.items.retain_mut(|i| {
            if i.vis == Vis::Shade || visible(i) {
                return true;
            }
            if i.vis == Vis::Main {
                return false;
            }
            i.vis = Vis::Shade;
            true
        });
        self.glass_items.retain(visible);
        self.fx_items.retain(visible);
        self.items.sort_unstable_by_key(|i| (i.vis, i.shape));
        self.fx_items.sort_unstable_by_key(|i| i.shape);
        let [solid, glass, effects] = &mut self.runs;
        runs_of(&self.items, solid);
        runs_of(&self.glass_items, glass);
        runs_of(&self.fx_items, effects);
    }

    fn upload(&mut self, gpu: &gpu::Gpu) {
        self.figure.upload(gpu);
        let lists = [
            (&self.items, &mut self.solids),
            (&self.glass_items, &mut self.glass),
            (&self.fx_items, &mut self.effects),
        ];
        for (items, buffer) in lists {
            self.scratch.clear();
            self.scratch.extend(items.iter().map(|i| i.inst));
            buffer.write(gpu, bytemuck::cast_slice(&self.scratch));
        }
    }

    /// The lit lamps nearest the eye, and the light of this frame's effects.
    fn gather_lights(&mut self, view: &View<'_>, cam: &Cam) {
        self.lights_scratch.clear();
        self.lights_scratch.extend(
            view.lights
                .iter()
                .filter(|l| l.power > 0.0 && l.radius > 0.0)
                .copied(),
        );
        let near = |l: &Light| l.pos.distance(cam.eye) - l.radius;
        self.lights_scratch
            .sort_unstable_by(|a, b| near(a).total_cmp(&near(b)));
        self.lights_scratch.truncate(MAX_LIGHTS - 4);
        if view.preview.is_none() {
            self.lights_scratch
                .extend(view.effects.iter().filter_map(fx::light).take(4));
            return;
        }
        // A preview is lit as a portrait: a warm key and a cool fill from the
        // viewer's side, and a rim from behind to lift the figure off the room.
        let (podium, facing) = self.podium;
        let front = heading(facing, 0.0);
        let side = front.cross(Vec3::Y).normalize_or(Vec3::X);
        let studio = [
            (front * 2.6 + side * 1.3 + Vec3::Y * 2.1, 0xfff0dc, 1.3),
            (front * 2.4 - side * 1.9 + Vec3::Y * 1.2, 0xbcd2ff, 0.5),
            (side * 0.7 - front * 1.5 + Vec3::Y * 2.3, 0xffffff, 1.1),
        ];
        // A device is small, close and glossy: it takes a third of the light.
        let small = matches!(
            view.preview,
            Some(Preview::Gear { .. } | Preview::Item { .. })
        );
        let dim = if small { 0.3 } else { 1.0 };
        self.lights_scratch
            .extend(studio.map(|(at, color, power)| Light {
                pos: podium + at,
                color,
                radius: 9.0,
                power: power * dim,
                group: 0,
            }));
    }

    fn uniforms(&self, gpu: &gpu::Gpu, view: &View<'_>, cam: &Cam, sky: &Sky) {
        let lights = &self.lights_scratch;
        let [w, h] = self.targets.as_ref().map_or([1, 1], |t| t.size);
        let seen = gpu::shadow::Seen {
            pos: cam.eye,
            forward: cam.fwd,
            fov_y: cam.fov,
            aspect: cam.aspect,
            near: NEAR,
        };
        let suns = gpu::shadow::cascades(seen, CASCADES, sky.toward, SHADOW_SIZE, 40.0);
        for (sun, buffer) in suns.iter().zip(&self.shadow_uniforms) {
            let m = sun.view_proj.to_cols_array_2d();
            gpu.queue.write_buffer(buffer, 0, bytemuck::bytes_of(&m));
        }
        let day = view.daylight.clamp(0.0, 1.0);
        let rain = view.rain.clamp(0.0, 1.0);
        let snow = view.snow.clamp(0.0, 1.0);
        let [nx, ny, nz] = self.grid.dim;
        let mut packed = [Vec4::ZERO; MAX_LIGHTS * 2];
        let mut panels = [[[Vec4::ZERO; 3]; 4]; MAX_LIGHTS];
        for (([pos, col], out), l) in packed
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(&mut panels)
            .zip(lights)
        {
            *pos = l.pos.extend(l.radius);
            *col = (draw::lin(l.color) * l.power * LAMP).extend(self.moving.pack(l, out) as f32);
        }
        let globals = Globals {
            to_clip: cam.view_proj,
            from_clip: cam.view_proj.inverse(),
            shadow: suns.map(|s| s.view_proj),
            eye: cam.eye.extend(view.time),
            sun_dir: sky.toward.extend(day),
            sun_col: sky.sun.extend(rain),
            sky_col: sky.zenith.extend(snow),
            hor_col: sky.horizon.extend(0.004 + 0.02 * (rain + snow)),
            vox_min: self.grid.min.extend(self.grid.cell),
            vox_dim: Vec4::new(nx as f32, ny as f32, nz as f32, 0.0),
            misc: Vec4::new(
                1.0 / SHADOW_SIZE as f32,
                1.0 - smooth(0.05, 0.35, day),
                BINS as f32 / w as f32,
                BINS as f32 / h as f32,
            ),
            lights: packed,
            panels,
            light_bins: visibility::light_bins(cam, lights),
        };
        gpu.queue
            .write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        let post = PostUniform {
            a: [1.0 / w as f32, 1.0 / h as f32, view.time, self.exposure],
            b: [(cam.fov * 0.5).tan(), cam.aspect, NEAR, rain * self.open],
            c: [if self.srgb_target { 1.0 } else { 0.0 }, day, 0.0, 0.0],
        };
        gpu.queue
            .write_buffer(&self.post_uniform, 0, bytemuck::bytes_of(&post));
    }

    fn geometry(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
    }

    /// Draws `count` boxes from `buffer`.
    fn boxes(&self, pass: &mut wgpu::RenderPass<'_>, buffer: &gpu::Dynamic, count: u32) {
        if let Some(b) = buffer.buffer().filter(|_| count > 0) {
            let (first, n) = self.meshes.range(Shape::Cube);
            pass.set_vertex_buffer(1, b.slice(..));
            pass.draw_indexed(first..first + n, 0, 0..count);
        }
    }

    /// Draws the runs of `buffer` that are not `skip`.
    fn shapes(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        buffer: &gpu::Dynamic,
        runs: &[Run],
        skip: Vis,
    ) {
        let Some(b) = buffer.buffer().filter(|_| !runs.is_empty()) else {
            return;
        };
        pass.set_vertex_buffer(1, b.slice(..));
        for run in runs.iter().filter(|r| r.vis != skip) {
            let (first, n) = self.meshes.range(run.shape);
            pass.draw_indexed(first..first + n, 0, run.start..run.end);
        }
    }

    fn encode(&self, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, flakes: u32) {
        let Some(t) = &self.targets else {
            return;
        };
        let [solid, glass, effects] = &self.runs;
        let room = self.room_bounds.len() as u32;
        for (layer, bind) in self.shadow_layers.iter().zip(&self.shadow_binds) {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                depth_stencil_attachment: Some(gpu::depth::cleared_to(layer, 1.0)),
                label: Some("hr shadow"),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipes.shadow);
            pass.set_bind_group(0, bind, &[]);
            self.geometry(&mut pass);
            self.boxes(&mut pass, &self.statics, room);
            self.shapes(&mut pass, &self.solids, solid, Vis::Main);
            self.figure
                .draw(&mut pass, &self.pipes.skin_shadow, Vis::Main);
        }
        {
            let black = Some(wgpu::Color::TRANSPARENT);
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                depth_stencil_attachment: Some(gpu::depth::cleared(&t.depth)),
                color_attachments: &[Some(gpu::post::color(&t.hdr, black))],
                label: Some("hr scene"),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.scene_bind, &[]);
            // Same geometry, transforms and coverage for depth and lighting.
            for (skin, shapes) in [
                (&self.pipes.skin_depth, &self.pipes.depth),
                (&self.pipes.skin, &self.pipes.opaque),
            ] {
                self.figure.draw(&mut pass, skin, Vis::Shade);
                self.geometry(&mut pass);
                pass.set_pipeline(shapes);
                self.shapes(&mut pass, &self.solids, solid, Vis::Shade);
                if let Some(b) = self.statics.buffer() {
                    let (first, n) = self.meshes.range(Shape::Cube);
                    pass.set_vertex_buffer(1, b.slice(..));
                    for range in &self.room_ranges {
                        pass.draw_indexed(first..first + n, 0, range.clone());
                    }
                }
            }
            pass.set_pipeline(&self.pipes.sky);
            pass.draw(0..3, 0..1);
            if flakes > 0 {
                pass.set_pipeline(&self.pipes.snow);
                pass.draw(0..3, 0..flakes);
            }
            pass.set_pipeline(&self.pipes.glass);
            self.boxes(&mut pass, &self.static_glass, self.glass_count);
            self.shapes(&mut pass, &self.glass, glass, Vis::Shade);
            pass.set_pipeline(&self.pipes.fx);
            self.shapes(&mut pass, &self.effects, effects, Vis::Shade);
        }
        let steps = [
            ("hr bright", &self.pipes.bright, &t.bright, &t.bloom_a),
            ("hr blur across", &self.pipes.blur_h, &t.blur_h, &t.bloom_b),
            ("hr blur down", &self.pipes.blur_v, &t.blur_v, &t.bloom_a),
            ("hr tone", &self.pipes.tone, &t.tone, &t.ldr),
            ("hr fxaa", &self.pipes.fxaa, &t.fxaa, target),
        ];
        for (label, pipe, bind, into) in steps {
            let mut pass = gpu::post::pass(enc, label, into, Some(wgpu::Color::BLACK));
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// The sun, opaque depth and lighting, sky, glass, effects and post passes.
fn pipelines(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    scene_layout: &wgpu::BindGroupLayout,
    shadow_layout: &wgpu::BindGroupLayout,
    post_layout: &wgpu::BindGroupLayout,
) -> Pipes {
    let scene = gpu::wgsl::module(device, "hr scene", &[SCENE]);
    let shadow = gpu::wgsl::module(device, "hr shadow", &[SHADOW]);
    let post = gpu::wgsl::module(device, "hr post", &[POST]);
    let laid = |layout: &wgpu::BindGroupLayout| {
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            immediate_size: 0,
            bind_group_layouts: &[Some(layout)],
            label: Some("hr"),
        })
    };
    let scene_laid = laid(scene_layout);
    let shadow_laid = laid(shadow_layout);
    let corner = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
    let instance = wgpu::vertex_attr_array![
        2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4
    ];
    let cloth = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3, 4 => Float32
    ];
    let posed = [Some(wgpu::VertexBufferLayout {
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &cloth,
        array_stride: size_of::<tailor::Vertex>() as u64,
    })];
    let shaped = [
        Some(wgpu::VertexBufferLayout {
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &corner,
            array_stride: size_of::<mesh::Vertex>() as u64,
        }),
        Some(wgpu::VertexBufferLayout {
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &instance,
            array_stride: size_of::<Inst>() as u64,
        }),
    ];
    // One pipeline over the shapes (or, with no `vs` buffers, the sky's
    // triangle): its stages, its blend, and its depth test.
    let make = |label: &str,
                stages: (&str, Option<&str>),
                with_shapes: bool,
                blend: Option<wgpu::BlendState>,
                depth: wgpu::DepthStencilState| {
        let (module, laid) = if stages.1.is_some() {
            (&scene, &scene_laid)
        } else {
            (&shadow, &shadow_laid)
        };
        let into = [Some(wgpu::ColorTargetState {
            write_mask: if stages.1 == Some("fs_depth") {
                wgpu::ColorWrites::empty()
            } else {
                wgpu::ColorWrites::ALL
            },
            blend,
            format: HDR,
        })];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            cache: None,
            multiview_mask: None,
            multisample: wgpu::MultisampleState::default(),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(depth),
            label: Some(label),
            layout: Some(laid),
            fragment: stages.1.map(|entry| wgpu::FragmentState {
                targets: &into,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                module,
            }),
            vertex: wgpu::VertexState {
                buffers: if stages.0 == "vs_body" {
                    &posed
                } else if with_shapes {
                    &shaped
                } else {
                    &[]
                },
                entry_point: Some(stages.0),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                module,
            },
        })
    };
    let added = wgpu::BlendComponent {
        operation: wgpu::BlendOperation::Add,
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
    };
    let sun_depth = wgpu::DepthStencilState {
        bias: wgpu::DepthBiasState {
            slope_scale: 2.0,
            constant: 2,
            ..Default::default()
        },
        ..gpu::depth::state(true, wgpu::CompareFunction::LessEqual)
    };
    let over = gpu::depth::state(false, gpu::depth::NEARER);
    let after = |label: &str, fs: &str, format: wgpu::TextureFormat| {
        let into = wgpu::ColorTargetState {
            write_mask: wgpu::ColorWrites::ALL,
            blend: None,
            format,
        };
        gpu::post::pipeline(device, label, post_layout, &post, fs, into)
    };
    // Equal depth alone would let the last coplanar surface win. Clear
    // alpha to zero and let only the first hit add its colour and alpha 1,
    // preserving the original strict depth test's draw-order tie break.
    let first = wgpu::BlendComponent {
        operation: wgpu::BlendOperation::Add,
        src_factor: wgpu::BlendFactor::OneMinusDstAlpha,
        dst_factor: wgpu::BlendFactor::One,
    };
    let prepass = |label, vs| {
        make(
            label,
            (vs, Some("fs_depth")),
            true,
            None,
            gpu::depth::state(true, gpu::depth::NEARER),
        )
    };
    let lit = |label, vs| {
        make(
            label,
            (vs, Some("fs_main")),
            true,
            Some(wgpu::BlendState {
                color: first,
                alpha: first,
            }),
            gpu::depth::state(false, wgpu::CompareFunction::Equal),
        )
    };
    Pipes {
        depth: prepass("hr depth", "vs_main"),
        skin_depth: prepass("hr fitted depth", "vs_body"),
        opaque: lit("hr opaque", "vs_main"),
        sky: make(
            "hr sky",
            ("vs_sky", Some("fs_sky")),
            false,
            None,
            gpu::depth::state(false, gpu::depth::NEARER_OR_SAME),
        ),
        snow: make(
            "hr drifting snow",
            ("vs_snow", Some("fs_snow")),
            false,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            over.clone(),
        ),
        glass: make(
            "hr glass",
            ("vs_main", Some("fs_glass")),
            true,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            over.clone(),
        ),
        fx: make(
            "hr fx",
            ("vs_main", Some("fs_fx")),
            true,
            Some(wgpu::BlendState {
                color: added,
                alpha: added,
            }),
            over,
        ),
        skin: lit("hr fitted", "vs_body"),
        skin_shadow: make(
            "hr fitted sun",
            ("vs_body", None),
            true,
            None,
            sun_depth.clone(),
        ),
        shadow: make("hr sun", ("vs_shadow", None), true, None, sun_depth),
        bright: after("hr bright", "fs_bright", HDR),
        blur_h: after("hr blur across", "fs_blur_h", HDR),
        blur_v: after("hr blur down", "fs_blur_v", HDR),
        tone: after("hr tone", "fs_tone", LDR),
        fxaa: after("hr fxaa", "fs_fxaa", format),
    }
}

#[test]
fn snowfall_tracks_intensity_and_skips_previews() {
    assert_eq!(snowfall(1.0, true), 0);
    assert_eq!(snowfall(0.0, false), 0);
    let light = snowfall(0.2, false);
    assert!(light > 0 && light < snowfall(1.0, false));
}
