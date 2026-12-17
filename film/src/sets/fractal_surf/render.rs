//! WW2 film world renderer built on `fractal_surf` (`chunkpass`, `skypass`,
//! `WorldLight`, `fullscreen`, `pass`) and `surf::body`, adding `Shape`
//! (`clip_sdf`) cuts for dams/walls/breaches and `post.wgsl`'s `FX` finish
//! (water, reflections, moon, aircraft, splashes, breach torrent).

use bytemuck::{Pod, Zeroable};
use fractal_surf::chunkpass::{self, Chunks, Draw, Sight};
use fractal_surf::look::Look;
use fractal_surf::prof;
use fractal_surf::render::{WorldLight, fullscreen, pass};
use fractal_surf::skypass::SkyPass;
use glam::Vec3;
use gpu::{Gpu, wgpu};
use std::sync::Arc;
use world_gen::explore::view::View as WorldView;

/// The march keeps each pixel's distance (metres) in its picture's alpha,
/// a 16-bit float, scaled by 0.05 per Source unit so depths up to the sky
/// stay in range.
const DEPTH: f32 = 0.05 / surf::body::U2M;

/// The sky is this far past the fog's end.
const FAR: f32 = 1.2;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Cap the march's base pixel count at 1080p.
const INNER_PIXELS: f32 = 1920.0 * 1080.0;

/// The far world is marched one pixel per `FAR_BLOCK` x `FAR_BLOCK` block per
/// frame, sliced into `FAR_BANDS` bands at `FAR_COARSE` ray coarseness and
/// `FAR_SCALE` of the inner picture size.
const FAR_BLOCK: u32 = 12;
const FAR_TURNS: u32 = FAR_BLOCK * FAR_BLOCK;
const FAR_BANDS: u32 = 32;
const FAR_COARSE: f32 = 4.0;
const FAR_SCALE: f32 = 0.5;

/// Frames between drawings of the sun's shadow map.
const SHADOW_EVERY: u32 = 4;

/// Finest cell asked of the world's field, metres.
const WORLD_FINEST: f32 = 0.5;

/// The finish's effects (`post.wgsl`): water, moon, aircraft, spotlights,
/// splashes and breach torrent.
pub const FX: usize = 14;

fn depth_const() -> String {
    format!(
        "const DEPTH: f32 = {DEPTH:?};\nconst FAR: f32 = {FAR:?};\nconst FAR_BLOCK: i32 = {FAR_BLOCK};\n"
    )
}

fn world_shader(shape: &str) -> String {
    format!(
        "{}{}{}{}{}",
        depth_const(),
        shape,
        include_str!("air.wgsl"),
        include_str!("world.wgsl"),
        world_gen::explore::gpu::library(world_gen::explore::gpu::Fields::All)
    )
}

fn chunk_shader(shape: &str) -> String {
    format!(
        "{}{}const NEAR: f32 = {:?};\n{}{}",
        depth_const(),
        shape,
        chunkpass::NEAR,
        include_str!("air.wgsl"),
        include_str!("chunks.wgsl")
    )
}

fn resolve_shader() -> String {
    format!("{}{}", depth_const(), include_str!("resolve.wgsl"))
}

fn skyfill_shader() -> String {
    format!(
        "{}{}{}",
        depth_const(),
        include_str!("air.wgsl"),
        include_str!("skyfill.wgsl")
    )
}

fn post_shader() -> String {
    format!("{}{}", depth_const(), include_str!("post.wgsl"))
}

fn inner(window: [u32; 2]) -> [u32; 2] {
    let k = (INNER_PIXELS / (window[0] as f32 * window[1] as f32))
        .sqrt()
        .min(1.0);
    window.map(|v| ((v as f32 * k).round() as u32).max(1))
}

fn shadow_due(frame: u32, drawn_from: Option<glam::DVec3>, origin: glam::DVec3) -> bool {
    frame.is_multiple_of(SHADOW_EVERY) || drawn_from != Some(origin)
}

/// Where a scene cuts the world away: solid only where
/// `dot(p, cut.xyz) < cut.w` and under `top` (metres from the view's
/// origin), so one wall of a world stands over open water.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub cut: [f32; 4],
    pub top: f32,
    /// A breach torn down through the wall's crest: its middle (x, from
    /// the view's origin), half its width, how deep under `top`, and the
    /// crest's thickness. A zero width: none.
    pub breach: [f32; 4],
}

impl Default for Shape {
    fn default() -> Shape {
        Shape {
            cut: [0.0, 0.0, 0.0, 1e9],
            top: 1e9,
            breach: [0.0; 4],
        }
    }
}

impl Shape {
    fn wgsl(&self) -> String {
        let [x, y, z, w] = self.cut;
        let [bx, bw, bd, bt] = self.breach;
        if bw > 0.0 {
            let floor = self.top - bd;
            return format!(
                "fn clip_sdf(p: vec3<f32>) -> f32 {{ let cell = abs(fract(p.x / 170.0) - 0.5) * 170.0; let tower = select(0.0, 24.0, cell < 9.0 && p.z * {z:?} > {w:?} - 26.0); \
                 let face = dot(p, vec3<f32>({x:?}, {y:?}, {z:?})) - {w:?}; \
                 var crest = max(max(face, p.y - {:?} - tower), {w:?} - {bt:?} - p.z * {z:?}); \
                 let ragged = {bw:?} + (p.y - {floor:?}) * 0.55 + 5.0 * sin(p.y * 0.21 + p.z * 0.05) + 3.0 * sin(p.y * 0.67 + 1.3); \
                 let notch = max(abs(p.x - {bx:?}) - ragged, {floor:?} + 2.0 * sin(p.x * 0.13) - p.y); \
                 crest = max(crest, -notch); \
                 let behind = max(p.z * {z:?} - ({w:?} - {bt:?}), p.y - {floor:?} + 1.5); \
                 return min(crest, behind); }}\n",
                self.top
            );
        }
        format!(
            "fn clip_sdf(p: vec3<f32>) -> f32 {{ let cell = abs(fract(p.x / 170.0) - 0.5) * 170.0; let tower = select(0.0, 24.0, cell < 9.0 && p.z * {z:?} > {w:?} - 26.0); return max(dot(p, vec3<f32>({x:?}, {y:?}, {z:?})) - {w:?}, p.y - {:?} - tower); }}\n",
            self.top
        )
    }
}

pub struct View {
    /// Where it is seen from (metres from the view's origin).
    pub eye: view::Eye,
    /// Horizontal field of view, degrees.
    pub fov: f32,
    pub pulse: f32,
    pub time: f32,
    /// 0 at a walk to 1 flat out.
    pub rush: f32,
    pub look: Look,
}

impl View {
    fn sight(&self, aspect: f32) -> Sight {
        Sight {
            eye: self.eye.pos,
            fwd: self.eye.forward(),
            right: self.eye.right(),
            up: self.eye.up(),
            tan: (self.fov.to_radians() * 0.5).tan(),
            aspect,
            sun: Vec3::Y,
        }
    }
}

/// What `air.wgsl`, `world.wgsl`, `chunks.wgsl`, and `skyfill.wgsl` read.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WorldU {
    eye: [f32; 4],
    fwd: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    screen: [f32; 4],
    air: [f32; 4],
    sun: [f32; 4],
    sun_col: [f32; 4],
    fill: [f32; 4],
    fill_col: [f32; 4],
    ambient: [f32; 4],
    zenith: [f32; 4],
    horizon: [f32; 4],
    ground: [f32; 4],
    haze: [f32; 4],
    origin: [f32; 4],
    jit: [f32; 4],
    light: [[f32; 4]; 4],
    far: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct Cam {
    eye: [f32; 4],
    fwd: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ResolveU {
    cur: Cam,
    prev: Cam,
    size: [f32; 4],
    misc: [f32; 4],
    haze: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostU {
    head: [[f32; 4]; 9],
    fx: [[f32; 4]; FX],
}

struct Held {
    view: Arc<WorldView>,
    uniform: wgpu::Buffer,
    columns: wgpu::Buffer,
    heads: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

struct WorldPass {
    pipeline: wgpu::RenderPipeline,
    shadow_now: bool,
    shadow_view: Option<[[f32; 4]; 4]>,
    shadow_from: Option<glam::DVec3>,
    ubuf: wgpu::Buffer,
    cam_bind: wgpu::BindGroup,
    march_bgl: wgpu::BindGroupLayout,
    march_bind: Option<wgpu::BindGroup>,
    sky: SkyPass,
    sky_over: Option<[wgpu::BindGroup; 2]>,
    layout: wgpu::BindGroupLayout,
    held: Option<Held>,
    chunks: Chunks,
}

impl WorldPass {
    fn new(device: &wgpu::Device, shape: &str) -> WorldPass {
        let storage = |binding| wgpu::BindGroupLayoutEntry {
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            ..gpu::post::uniform(binding)
        };
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let cam_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world camera"),
            entries: &[gpu::post::uniform_in(0, both)],
        });
        let march_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world march"),
            entries: &[
                gpu::post::uniform_in(0, both),
                gpu::post::picture(1, true),
            ],
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world"),
            entries: &[
                gpu::post::uniform(0),
                storage(1),
                storage(2),
                storage(3),
            ],
        });
        let ubuf =
            gpu::post::uniform_buffer(device, "world camera", std::mem::size_of::<WorldU>() as u64);
        let cam_bind = gpu::post::bind(
            device,
            "world camera",
            &cam_bgl,
            &[ubuf.as_entire_binding()],
        );
        let module = gpu::wgsl::module(device, "world march", &[&world_shader(shape)]);
        let pipeline = fullscreen(
            device,
            "fractal surf world march",
            &module,
            &[&march_bgl, &layout],
            HDR,
            None,
        );
        let chunks = Chunks::new(device, &cam_bgl, &chunk_shader(shape), HDR);
        let sky = SkyPass::new(device, &cam_bgl, &skyfill_shader(), HDR);
        WorldPass {
            shadow_now: true,
            shadow_view: None,
            shadow_from: None,
            pipeline,
            ubuf,
            cam_bind,
            march_bgl,
            march_bind: None,
            sky,
            sky_over: None,
            layout,
            held: None,
            chunks,
        }
    }

    fn see(&mut self, gpu: &Gpu, view: &Arc<WorldView>) {
        if let Some(h) = &mut self.held {
            if Arc::ptr_eq(&h.view, view) {
                return;
            }
            if h.view.seed == view.seed && h.view.least == view.least && h.view.table == view.table
            {
                let q = &gpu.queue;
                q.write_buffer(&h.uniform, 0, bytemuck::cast_slice(&view.uniform));
                q.write_buffer(&h.columns, 0, bytemuck::cast_slice(&view.columns));
                q.write_buffer(&h.heads, 0, bytemuck::cast_slice(&view.heads));
                h.view = view.clone();
                return;
            }
        }
        let make = |label: &str, words: &[u32], usage| {
            let b = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (words.len() * 4) as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            gpu.queue.write_buffer(&b, 0, bytemuck::cast_slice(words));
            b
        };
        let (st, un) = (wgpu::BufferUsages::STORAGE, wgpu::BufferUsages::UNIFORM);
        let uniform = make("world", &view.uniform, un);
        let records = make("regions", &view.records, st);
        let columns = make("columns", &view.columns, st);
        let heads = make("heads", &view.heads, st);
        let bind = gpu::post::bind(
            &gpu.device,
            "world",
            &self.layout,
            &[
                uniform.as_entire_binding(),
                records.as_entire_binding(),
                columns.as_entire_binding(),
                heads.as_entire_binding(),
            ],
        );
        self.held = Some(Held {
            view: view.clone(),
            uniform,
            columns,
            heads,
            bind,
        });
    }
}

fn world_passes<'a>(
    world: &'a mut Option<work::Later<WorldPass>>,
    gpu: &Gpu,
    shape: &Shape,
) -> &'a mut work::Later<WorldPass> {
    world.get_or_insert_with(|| {
        let device = gpu.device.clone();
        let shape = shape.wgsl();
        work::Later::new("world passes", move || WorldPass::new(&device, &shape))
    })
}

struct Targets {
    window: [u32; 2],
    inner: [u32; 2],
    march: [u32; 2],
    hist: [wgpu::TextureView; 2],
    far: wgpu::TextureView,
    resolve_far: [wgpu::BindGroup; 2],
    cover: wgpu::TextureView,
    cover_depth: wgpu::TextureView,
    scene: wgpu::TextureView,
    scene_depth: wgpu::TextureView,
    post_scene: wgpu::BindGroup,
}

pub struct Renderer {
    size: [u32; 2],
    resolve: wgpu::RenderPipeline,
    resolve_bgl: wgpu::BindGroupLayout,
    resolve_ubuf: wgpu::Buffer,
    blit: wgpu::RenderPipeline,
    blit_bgl: wgpu::BindGroupLayout,
    blit_ubuf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    world: Option<work::Later<WorldPass>>,
    pub seen: Option<Arc<WorldView>>,
    pub light: Option<WorldLight>,
    pub shape: Shape,
    pub fx: [[f32; 4]; FX],
    far: bool,
    near: bool,
    targets: Option<Targets>,
    flip: usize,
    prev: Option<Cam>,
    frame: u32,
    clock: gpu::FrameClock,
    read: u64,
}

impl Renderer {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, size: [u32; 2]) -> Renderer {
        let device = &gpu.device;
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let module = |label: &str, src: &str| gpu::wgsl::module(device, label, &[src]);
        let resolve_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("resolve"),
            entries: &[
                gpu::post::uniform_in(0, both),
                gpu::post::picture(1, true),
                gpu::post::picture(2, true),
                gpu::post::sampler(3),
            ],
        });
        let resolve = fullscreen(
            device,
            "fractal surf resolve",
            &module("resolve", &resolve_shader()),
            &[&resolve_bgl],
            HDR,
            None,
        );
        let resolve_ubuf =
            gpu::post::uniform_buffer(device, "resolve", std::mem::size_of::<ResolveU>() as u64);
        let blit_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("finish"),
            entries: &[
                gpu::post::uniform_in(0, both),
                gpu::post::picture(1, true),
                gpu::post::sampler(2),
            ],
        });
        let blit = fullscreen(
            device,
            "fractal surf finish",
            &module("finish", &post_shader()),
            &[&blit_bgl],
            format,
            None,
        );
        let blit_ubuf =
            gpu::post::uniform_buffer(device, "finish", std::mem::size_of::<PostU>() as u64);
        let sampler = gpu::post::sampler_linear(device, "linear");
        Renderer {
            size,
            resolve,
            resolve_bgl,
            resolve_ubuf,
            blit,
            blit_bgl,
            blit_ubuf,
            sampler,
            world: None,
            seen: None,
            light: None,
            shape: Shape::default(),
            fx: [[0.0; 4]; FX],
            far: std::env::var_os("FRACTAL_SURF_NO_FAR").is_none(),
            near: std::env::var_os("FRACTAL_SURF_NO_CHUNKS").is_none(),
            targets: None,
            flip: 0,
            prev: None,
            frame: 0,
            clock: gpu::FrameClock::new(&gpu.device, &gpu.queue),
            read: 0,
        }
    }

    pub fn chunk_put(
        &mut self,
        gpu: &Gpu,
        key: world_gen::explore::ChunkKey,
        corner: glam::DVec3,
        mesh: &world_art::ColoredMesh,
        family: world_art::MaterialFamily,
    ) {
        use world_art::MaterialFamily as F;
        let code = match family {
            F::Rock => 0.0,
            F::Built => 1.0,
            F::Organic => 2.0,
            F::Void => 3.0,
            F::Paper => 4.0,
            F::Crystal => 5.0,
            F::Wet => 6.0,
            F::Water => 7.0,
            F::Cloud => 8.0,
            F::Glass => 9.0,
            F::Bark => 10.0,
            F::Edge => 11.0,
            F::Gas => 12.0,
            F::Ring => 13.0,
            F::Light => 14.0,
        };
        if let Some(w) = world_passes(&mut self.world, gpu, &self.shape).wait() {
            w.chunks.put(gpu, key, corner, mesh, code);
        }
    }

    pub fn world_ready(&mut self, gpu: &Gpu) -> bool {
        world_passes(&mut self.world, gpu, &self.shape)
            .get()
            .is_some()
    }

    pub fn resize(&mut self, _gpu: &Gpu, size: [u32; 2]) {
        self.size = size;
    }

    fn targets(&mut self, gpu: &Gpu) {
        let window = self.size.map(|v| v.max(1));
        let inner = inner(window);
        let march = inner.map(|v| ((v as f32 * FAR_SCALE).round() as u32).max(1));
        if self
            .targets
            .as_ref()
            .is_some_and(|t| t.window == window && t.march == march)
        {
            return;
        }
        let tex = |label: &str, size, format| {
            gpu::texture(
                &gpu.device,
                label,
                size,
                1,
                format,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            )
        };
        let hist = [tex("history 0", march, HDR), tex("history 1", march, HDR)];
        let cover = tex("cover", march, HDR);
        let cover_depth = gpu::depth::texture(&gpu.device, march, 1, wgpu::TextureUsages::empty());
        let scene = tex("scene", window, HDR);
        let scene_depth = gpu::depth::texture(&gpu.device, window, 1, wgpu::TextureUsages::empty());
        let far = tex("far", march.map(|v| v.div_ceil(FAR_BLOCK)), HDR);
        let resolve_bind = |prev: &wgpu::TextureView| {
            gpu::post::bind(
                &gpu.device,
                "resolve",
                &self.resolve_bgl,
                &[
                    self.resolve_ubuf.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&far),
                    wgpu::BindingResource::TextureView(prev),
                    wgpu::BindingResource::Sampler(&self.sampler),
                ],
            )
        };
        let resolve_far = [resolve_bind(&hist[0]), resolve_bind(&hist[1])];
        let post_scene = gpu::post::bind(
            &gpu.device,
            "finish",
            &self.blit_bgl,
            &[
                self.blit_ubuf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&scene),
                wgpu::BindingResource::Sampler(&self.sampler),
            ],
        );
        self.targets = Some(Targets {
            window,
            inner,
            march,
            hist,
            far,
            resolve_far,
            cover,
            cover_depth,
            scene,
            scene_depth,
            post_scene,
        });
        if let Some(w) = self.world.as_mut().and_then(work::Later::get) {
            w.march_bind = None;
            w.sky_over = None;
        }
        self.prev = None;
    }

    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        v: &View,
    ) {
        let Some(seen) = self.seen.clone() else {
            return;
        };
        self.targets(gpu);
        if self
            .prev
            .is_some_and(|p| (Vec3::new(p.eye[0], p.eye[1], p.eye[2]) - v.eye.pos).length() > 38.0)
        {
            self.prev = None;
        }
        let Some(t) = &self.targets else { return };
        let [w, h] = t.march.map(|x| x as f32);
        let sight = v.sight(w / h);
        let (eye, fwd, right, up, th) = (sight.eye, sight.fwd, sight.right, sight.up, sight.tan);
        self.frame = self.frame.wrapping_add(1);
        let halton = |mut i: u32, b: u32| {
            let (mut f, mut r) = (1.0f32, 0.0f32);
            while i > 0 {
                f /= b as f32;
                r += f * (i % b) as f32;
                i /= b;
            }
            r
        };
        self.clock.begin(&gpu.device, encoder);
        if self.clock.readings() != self.read {
            self.read = self.clock.readings();
            prof::gpu(&self.clock);
        }
        let k = self.frame % 16 + 1;
        let jit = [halton(k, 2) - 0.5, halton(k, 3) - 0.5];
        let band = self.frame % FAR_BANDS;
        let turn = ((self.frame / FAR_BANDS * 37) % FAR_TURNS) as f32;

        let Some(world) = world_passes(&mut self.world, gpu, &self.shape).wait() else {
            return;
        };
        world.see(gpu, &seen);
        let l = self.light.unwrap_or(WorldLight {
            sun: v.look.sun,
            sun_col: v.look.sun_col * 3.0,
            fill_col: v.look.zenith * 2.0,
            ambient: (v.look.horizon + v.look.zenith) * 0.5,
            zenith: v.look.zenith,
            horizon: v.look.horizon,
            ground: v.look.horizon * 0.5,
            env: 0.0,
            haze: v.look.horizon,
            fog_end: 6_000.0,
            saturation: 1.0,
            contrast: 1.0,
            balance: glam::Mat3::IDENTITY,
            sky: [[0.0; 4]; 8],
        });
        let fill = Vec3::new(-0.45 * l.sun.x, 1.0, -0.45 * l.sun.z).normalize_or(Vec3::Y);
        let start = world_gen::explore::chunks::VIEW as f32 * 0.85;
        world.shadow_now = shadow_due(self.frame, world.shadow_from, seen.origin);
        let light = if let (false, Some(held)) = (world.shadow_now, world.shadow_view) {
            held
        } else {
            let reach = chunkpass::SHADOW_REACH;
            let side = l.sun.cross(Vec3::Y).normalize_or(Vec3::X);
            let upward = side.cross(l.sun);
            let texel = reach / 1024.0;
            let snap = |a: f32| (a / texel).floor() * texel;
            let middle = side * snap(eye.dot(side))
                + upward * snap(eye.dot(upward))
                + l.sun * eye.dot(l.sun);
            let view = glam::camera::rh::view::look_to_mat4(middle + l.sun * 600.0, -l.sun, upward);
            let proj = glam::camera::rh::proj::directx::orthographic(
                -reach, reach, -reach, reach, 0.0, 1200.0,
            );
            let drawn = (proj * view).to_cols_array_2d();
            world.shadow_view = Some(drawn);
            world.shadow_from = Some(seen.origin);
            drawn
        };
        let wu = WorldU {
            eye: eye.extend(th).to_array(),
            fwd: fwd.extend(0.0).to_array(),
            right: right.extend(0.0).to_array(),
            up: up.extend(0.0).to_array(),
            screen: [w, h, v.time, v.pulse],
            air: [
                3.0f32.sqrt() / l.fog_end,
                l.fog_end * FAR,
                WORLD_FINEST,
                400.0,
            ],
            sun: l.sun.extend(v.look.glow).to_array(),
            sun_col: l.sun_col.extend(0.0).to_array(),
            fill: fill
                .extend(if self.far {
                    turn + 1000.0 * band as f32 + 100_000.0 * FAR_BANDS as f32
                } else {
                    -2.0
                })
                .to_array(),
            fill_col: l.fill_col.extend(0.0).to_array(),
            ambient: l.ambient.extend(0.0).to_array(),
            zenith: l.zenith.extend(l.env).to_array(),
            horizon: l.horizon.extend(0.0).to_array(),
            ground: l.ground.extend(0.0).to_array(),
            haze: l.haze.extend(t.window[1] as f32).to_array(),
            origin: seen
                .origin
                .rem_euclid(glam::DVec3::splat(8192.0))
                .as_vec3()
                .extend(t.window[0] as f32)
                .to_array(),
            jit: [jit[0], jit[1], t.inner[0] as f32, start],
            light,
            far: [FAR_COARSE, 0.0, 0.0, 0.0],
        };
        gpu.queue.write_buffer(&world.ubuf, 0, bytemuck::bytes_of(&wu));
        world.chunks.place(gpu, seen.origin, &Sight { sun: l.sun, ..sight });
        world.sky.paint(gpu, encoder, &l.sky, &mut self.clock);
        if world.sky_over.is_none() {
            world.sky_over = Some([
                world.sky.over(&gpu.device, &t.hist[0]),
                world.sky.over(&gpu.device, &t.hist[1]),
            ]);
        }
        if world.march_bind.is_none() {
            world.march_bind = Some(gpu::post::bind(
                &gpu.device,
                "world march",
                &world.march_bgl,
                &[
                    world.ubuf.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&t.cover),
                ],
            ));
        }

        let cam = Cam {
            eye: eye.extend(th).to_array(),
            fwd: fwd.extend(th).to_array(),
            right: right.extend(0.0).to_array(),
            up: up.extend(0.0).to_array(),
        };
        let full = t.window.map(|x| x as f32);
        let r = ResolveU {
            cur: cam,
            prev: self.prev.unwrap_or(cam),
            size: [w, h, w, h],
            misc: [turn, if self.prev.is_some() { 1.0 } else { 0.0 }, jit[0], jit[1]],
            haze: l.haze.extend(l.fog_end * FAR * DEPTH).to_array(),
        };
        gpu.queue
            .write_buffer(&self.resolve_ubuf, 0, bytemuck::bytes_of(&r));
        self.prev = Some(cam);
        let b = l.balance.to_cols_array_2d();
        let post = PostU {
            head: [
                [full[0], full[1], v.rush, v.time],
                [1.0, l.saturation, l.contrast, 0.0],
                [b[0][0], b[0][1], b[0][2], 1.0],
                [b[1][0], b[1][1], b[1][2], 0.0],
                [b[2][0], b[2][1], b[2][2], 0.0],
                eye.extend(th).to_array(),
                fwd.extend(0.0).to_array(),
                right.extend(0.0).to_array(),
                up.extend(0.0).to_array(),
            ],
            fx: self.fx,
        };
        gpu.queue
            .write_buffer(&self.blit_ubuf, 0, bytemuck::bytes_of(&post));

        let (old, new) = (self.flip, 1 - self.flip);
        self.flip = new;
        let Some((held, march_bind)) = world.held.as_ref().zip(world.march_bind.as_ref()) else {
            return;
        };

        // 1. Chunk depth cover at the march resolution.
        {
            let mut p = pass(
                encoder,
                &mut self.clock,
                "cover",
                &t.cover,
                Some(wgpu::Color::TRANSPARENT),
                Some(&t.cover_depth),
            );
            p.set_bind_group(0, &world.cam_bind, &[]);
            if self.near {
                world.chunks.draw(&mut p, Draw::Cover);
            }
        }
        // 2. Sun shadow map.
        if world.shadow_now {
            let mut p = self.clock.render_pass(
                encoder,
                "shadow",
                &wgpu::RenderPassDescriptor {
                    label: Some("shadow"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(gpu::depth::cleared_to(
                        &world.chunks.shadow_view,
                        1.0,
                    )),
                    ..Default::default()
                },
            );
            p.set_bind_group(0, &world.cam_bind, &[]);
            if self.near {
                world.chunks.draw(&mut p, Draw::Shadow);
            }
        }
        // 3. Far world raymarch.
        {
            let mut p = pass(
                encoder,
                &mut self.clock,
                "march",
                &t.far,
                Some(wgpu::Color {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: -1.0,
                }),
                None,
            );
            p.set_pipeline(&world.pipeline);
            p.set_bind_group(0, march_bind, &[]);
            p.set_bind_group(1, &held.bind, &[]);
            p.draw(0..3, 0..1);
        }
        // 4. Temporal resolve of far march.
        if let (Some(hist), Some(bind)) = (t.hist.get(new), t.resolve_far.get(old)) {
            let mut p = pass(
                encoder,
                &mut self.clock,
                "resolve",
                hist,
                Some(wgpu::Color::BLACK),
                None,
            );
            p.set_pipeline(&self.resolve);
            p.set_bind_group(0, bind, &[]);
            p.draw(0..3, 0..1);
        }
        // 5. Lit chunks + far world + sky composite at window resolution.
        {
            let mut p = pass(
                encoder,
                &mut self.clock,
                "chunks",
                &t.scene,
                Some(wgpu::Color::TRANSPARENT),
                Some(&t.scene_depth),
            );
            p.set_bind_group(0, &world.cam_bind, &[]);
            if self.near {
                world.chunks.draw(&mut p, Draw::Lit);
            }
            if let Some(over) = world.sky_over.as_ref().and_then(|o| o.get(new)) {
                world.sky.show(&mut p, over);
            }
        }
        // 6. WW2 post finish (water, moon, aircraft, splashes, breach, ACES).
        {
            let mut p = pass(
                encoder,
                &mut self.clock,
                "finish",
                target,
                Some(wgpu::Color::BLACK),
                None,
            );
            p.set_pipeline(&self.blit);
            p.set_bind_group(0, &t.post_scene, &[]);
            p.draw(0..3, 0..1);
        }
    }

    pub fn submit(&mut self, gpu: &Gpu, mut encoder: wgpu::CommandEncoder) {
        self.clock.end(&mut encoder);
        {
            let _t = prof::span("cpu:submit");
            gpu.queue.submit([encoder.finish()]);
        }
        self.clock.after();
        if prof::on() {
            let _ = gpu.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            });
            self.clock.after();
            if self.clock.readings() != self.read {
                self.read = self.clock.readings();
                prof::gpu(&self.clock);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ww2_shaders_are_valid_wgsl() -> Result<(), String> {
        let intact = Shape {
            cut: [0.0, 0.0, 1.0, -1700.0],
            top: 90.0,
            breach: [0.0; 4],
        }
        .wgsl();
        let breached = Shape {
            cut: [0.0, 0.0, 1.0, -1700.0],
            top: 80.0,
            breach: [0.0, 42.0, 52.0, 45.0],
        }
        .wgsl();
        for (name, src) in [
            ("world intact", world_shader(&intact)),
            ("world breached", world_shader(&breached)),
            ("chunks intact", chunk_shader(&intact)),
            ("chunks breached", chunk_shader(&breached)),
            ("resolve", resolve_shader()),
            ("skyfill", skyfill_shader()),
            ("post", post_shader()),
        ] {
            gpu::wgsl::check(&gpu::wgsl::join(&[&src]))
                .map_err(|e| format!("{name} WGSL failed:\n{e}"))?;
        }
        Ok(())
    }
}
