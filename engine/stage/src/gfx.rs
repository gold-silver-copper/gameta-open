//! The renderer the demos share: an HDR multisampled scene pass that each
//! demo fills through [`Scene`], the dot-matrix text over it, then bloom
//! and the composite (tone map, aberration, CRT, grain, lens flare, the
//! hexagon wipe from the previous scene's last frame), plus the helpers
//! demos build their own pipelines with.

use crate::clock::Clock;
use crate::shader::Shaders;
use crate::world::{Camera, Space};
use bytemuck::{Pod, Zeroable};
use std::num::NonZeroU64;

/// The scene's colour format.
pub const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The scene's depth format (when the renderer keeps a depth buffer).
pub const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const MAX_GLYPHS: usize = 8192;

const POST: &str = include_str!("shaders/post.wgsl");
const TEXT: &str = include_str!("shaders/text.wgsl");
const WIPE: &str = include_str!("shaders/wipe.wgsl");
const COMPOSE: &str = include_str!("shaders/compose.wgsl");

/// The composite's settings for one frame.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct PostU {
    /// Fade, flash, aberration, scanlines.
    pub a: [f32; 4],
    /// Time, grain, bloom, encode sRGB by hand (set by the renderer).
    pub b: [f32; 4],
    /// Texel w, h, glitch, CRT curve (or the water's wobble, see [`Look`]).
    pub c: [f32; 4],
    /// Wipe progress (0..1, else none), lens flare x, y (uv) and strength.
    pub d: [f32; 4],
}

/// One 5x7 dot-matrix character, drawn into the HDR scene so it blooms.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Glyph {
    /// Top-left, pixels of the scene.
    pub pos: [f32; 2],
    /// Pixels per dot.
    pub size: f32,
    pub glow: f32,
    pub colour: [f32; 4],
    /// The glyph's 35 bits ([`crate::font::glyph`]), low word first.
    pub bits: [u32; 2],
}

/// A demo's fixed choices for the composite: the post shader's
/// `engine::look` module.
#[derive(Clone, Copy)]
pub struct Look {
    /// The lens flare's starburst: ray sharpness, falloff and gain.
    pub flare_rays: [f32; 3],
    /// An underwater wobble instead of the CRT curve (`PostU::c[3]` sets
    /// either's amount).
    pub water: bool,
    /// A flash brightens what is there and only a strong one goes white,
    /// instead of every flash washing towards white.
    pub flash_lifts: bool,
    /// How dark the picture's corners are, 0 for not at all.
    pub vignette: f32,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            flare_rays: [40.0, 7.0, 0.6],
            water: false,
            flash_lifts: false,
            vignette: 0.45,
        }
    }
}

impl Look {
    fn module(&self) -> String {
        let [a, b, c] = self.flare_rays;
        format!(
            "const FLARE_RAYS: vec3<f32> = vec3<f32>({a:?}, {b:?}, {c:?});\nconst WATER: bool = {};\nconst FLASH_LIFTS: bool = {};\nconst VIGNETTE: f32 = {:?};\n",
            self.water, self.flash_lifts, self.vignette
        )
    }
}

// ---------------------------------------------------------------- views

/// One view of a frame: the world from `camera`, in `rect` (x, y, w, h as
/// fractions of the frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub camera: Camera,
    pub rect: [f32; 4],
}

impl View {
    /// The whole frame from `camera`.
    pub fn full(camera: Camera) -> View {
        View {
            camera,
            rect: [0.0, 0.0, 1.0, 1.0],
        }
    }
}

/// What the engine needs to know of a frame to set up its views: the
/// clock, the Sun and the cameras. The renderer turns each view into a
/// [`ViewU`] at bind group 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    pub clock: Clock,
    /// The direction to the Sun on the globe ([`Space::Globe`]), and its
    /// strength.
    pub sun: (glam::DVec3, f32),
    pub views: Vec<View>,
}

impl Default for Stage {
    fn default() -> Stage {
        Stage {
            clock: Clock::default(),
            sun: (glam::DVec3::Z, 1.0),
            views: Vec::new(),
        }
    }
}

impl Stage {
    /// The Sun's direction `dir` in `space`, as the stage keeps it.
    pub fn sun_from(space: Space, dir: glam::DVec3) -> glam::DVec3 {
        (space.to_globe(dir) - space.to_globe(glam::DVec3::ZERO)).normalize_or(glam::DVec3::Z)
    }
}

/// The engine's view uniform, `package::engine::view::eng` in WGSL.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct ViewU {
    pub view_proj: [[f32; 4]; 4],
    pub inv_view_proj: [[f32; 4]; 4],
    /// The eye, and metres in one unit of its space.
    pub eye: [f32; 4],
    /// Demo seconds, beat in the bar, bar, beat pulse.
    pub clock: [f32; 4],
    /// The direction to the Sun in the view's space, and its strength.
    pub sun: [f32; 4],
    /// The view's pixels: w, h, 1/w, 1/h.
    pub viewport: [f32; 4],
    /// Near, far (0: infinite reversed Z), vertical fov in radians, the
    /// depth clear value.
    pub lens: [f32; 4],
}

impl ViewU {
    /// The uniform for `camera` seen in a `px` pixel view at `stage`.
    pub fn new(stage: &Stage, camera: Option<&Camera>, px: [f32; 2]) -> ViewU {
        let [w, h] = [px[0].max(1.0), px[1].max(1.0)];
        let c = stage.clock;
        let mut u = ViewU {
            clock: [c.t as f32, c.beat as f32, c.bar as f32, c.pulse],
            viewport: [w, h, 1.0 / w, 1.0 / h],
            view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            inv_view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            lens: [0.0, 1.0, 1.0, 1.0],
            ..Default::default()
        };
        if let Some(cam) = camera {
            let vp = cam.view_proj(f64::from(w / h));
            u.view_proj = vp.to_cols_array_2d();
            u.inv_view_proj = vp.inverse().to_cols_array_2d();
            let e = cam.eye.as_vec3();
            u.eye = [e.x, e.y, e.z, cam.space.metres() as f32];
            let s = (cam.space.from_globe(stage.sun.0) - cam.space.from_globe(glam::DVec3::ZERO))
                .normalize_or(glam::DVec3::Y)
                .as_vec3();
            u.sun = [s.x, s.y, s.z, stage.sun.1];
            u.lens = [
                cam.near as f32,
                cam.far.unwrap_or(0.0) as f32,
                cam.fov.to_radians() as f32,
                cam.depth_clear(),
            ];
        }
        u
    }
}

/// Views in one uniform buffer, one [`VIEW_STRIDE`] slot each: slot 0 is
/// the whole frame (from the first view's camera), then the frame's views.
pub const MAX_VIEWS: usize = 16;
pub const VIEW_STRIDE: u64 = 256;

/// A frame's views on the GPU, for a scene's draws.
pub struct Views {
    buf: wgpu::Buffer,
    group: wgpu::BindGroup,
    rects: Vec<[f32; 4]>,
    size: [u32; 2],
}

impl Views {
    fn new(gpu: &Gpu) -> Views {
        let buf = gpu.empty(
            "views",
            wgpu::BufferUsages::UNIFORM,
            VIEW_STRIDE * (MAX_VIEWS as u64 + 1),
        );
        let group = gpu::post::bind(
            &gpu.device,
            "views",
            &gpu.view_layout,
            &[dynamic_binding(&buf, std::mem::size_of::<ViewU>() as u64)],
        );
        Views {
            buf,
            group,
            rects: Vec::new(),
            size: [1, 1],
        }
    }

    /// Writes `stage`'s views for a `size` frame.
    fn write(&mut self, gpu: &Gpu, stage: &Stage, size: [u32; 2]) {
        let [w, h] = [size[0] as f32, size[1] as f32];
        let mut bytes = vec![0u8; VIEW_STRIDE as usize * (MAX_VIEWS + 1)];
        let mut put = |slot: usize, u: &ViewU| {
            let at = slot * VIEW_STRIDE as usize;
            if let Some(dst) = bytes.get_mut(at..at + std::mem::size_of::<ViewU>()) {
                dst.copy_from_slice(bytemuck::bytes_of(u));
            }
        };
        put(
            0,
            &ViewU::new(stage, stage.views.first().map(|v| &v.camera), [w, h]),
        );
        self.rects.clear();
        for (i, v) in stage.views.iter().take(MAX_VIEWS).enumerate() {
            let [_, _, vw, vh] = view_rect(v.rect, size);
            put(i + 1, &ViewU::new(stage, Some(&v.camera), [vw, vh]));
            self.rects.push(v.rect);
        }
        self.size = size;
        gpu.queue.write_buffer(&self.buf, 0, &bytes);
    }

    /// How many views the frame has.
    pub fn len(&self) -> usize {
        self.rects.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }

    /// Binds view `i` at group 0 and sets the viewport and scissor to it,
    /// with the depth range `depth`.
    pub fn bind(&self, pass: &mut wgpu::RenderPass<'_>, i: usize, depth: [f32; 2]) {
        let rect = self.rects.get(i).copied().unwrap_or([0.0, 0.0, 1.0, 1.0]);
        pass.set_bind_group(0, &self.group, &[(VIEW_STRIDE * (i as u64 + 1)) as u32]);
        set_view(pass, rect, self.size, depth);
    }

    /// Binds the whole frame's view at group 0 (and the whole viewport).
    pub fn bind_frame(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, &self.group, &[0]);
        pass.set_viewport(0.0, 0.0, self.size[0] as f32, self.size[1] as f32, 0.0, 1.0);
        pass.set_scissor_rect(0, 0, self.size[0].max(1), self.size[1].max(1));
    }

    /// Binds view `i` (or the frame's, `None`) at group 0 of a compute pass.
    pub fn bind_compute(&self, pass: &mut wgpu::ComputePass<'_>, i: Option<usize>) {
        let slot = i.map(|i| i as u64 + 1).unwrap_or(0);
        pass.set_bind_group(0, &self.group, &[(VIEW_STRIDE * slot) as u32]);
    }
}

// ---------------------------------------------------------------- scenes

/// What the renderer needs from a demo's frame description.
pub trait Frame {
    fn post(&mut self) -> &mut PostU;
    fn glyphs(&self) -> &[Glyph];
    /// The clock, the Sun and the cameras.
    fn stage(&self) -> &Stage;
    /// What the scene pass clears depth to: the first camera's (1 for a
    /// less-is-nearer test, 0 for reversed Z).
    fn depth_clear(&self) -> f32 {
        self.stage()
            .views
            .first()
            .map(|v| v.camera.depth_clear())
            .unwrap_or(1.0)
    }
}

/// A demo's own drawing: its uploads and passes before the scene pass, and
/// its views inside it. The renderer draws the text over them.
///
/// A stateful scene (particles, traffic, schools of fish) moves on only in
/// [`Scene::advance`], by the clock's steps; the engine finds the seeks
/// (a step back, or one longer than half a second), calls
/// [`Scene::seek`], and warms it up over [`Scene::warmup`] seconds of
/// frames before showing one.
pub trait Scene {
    type Frame: Frame;
    /// Seconds of simulation it needs behind a moment to look right there
    /// (0 for a stateless scene).
    fn warmup(&self) -> f64 {
        0.0
    }
    /// The demo jumped to `t`: forget the simulation's state.
    fn seek(&mut self, _t: f64) {}
    /// Moves the simulation on by `dt` seconds of demo time, before
    /// [`Scene::prepare`].
    fn advance(
        &mut self,
        _gpu: &Gpu,
        _enc: &mut wgpu::CommandEncoder,
        _views: &Views,
        _frame: &Self::Frame,
        _dt: f32,
    ) {
    }
    /// Per-frame uploads and any passes of the demo's own before the scene
    /// pass (shadow maps, reflections). `size` is the scene's.
    fn prepare(
        &mut self,
        gpu: &Gpu,
        enc: &mut wgpu::CommandEncoder,
        views: &Views,
        frame: &Self::Frame,
        size: [u32; 2],
    );
    /// Draws into the scene pass (HDR, [`Gpu::samples`] samples, [`DEPTH`]:
    /// every pipeline has a depth state, so scenes of different demos can
    /// share one pass). `views` binds group 0 and sets each view's
    /// viewport.
    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        views: &Views,
        frame: &Self::Frame,
        size: [u32; 2],
    );
}

/// A frame of text alone over black (the loading and error cards).
#[derive(Default)]
pub struct Card {
    pub post: PostU,
    pub glyphs: Vec<Glyph>,
    pub stage: Stage,
}

impl Frame for Card {
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
    fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
    fn stage(&self) -> &Stage {
        &self.stage
    }
}

/// A scene that draws nothing: the text of a [`Card`] is all there is.
pub struct Empty;

impl Scene for Empty {
    type Frame = Card;
    fn prepare(&mut self, _: &Gpu, _: &mut wgpu::CommandEncoder, _: &Views, _: &Card, _: [u32; 2]) {
    }
    fn draw(&self, _: &mut wgpu::RenderPass<'_>, _: &Views, _: &Card, _: [u32; 2]) {}
}

/// The GPU device every screen's pipelines are built on: one per program,
/// opened by the app shell (cloning it shares the same device).
#[derive(Clone)]
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// MSAA samples of the scene pass (4, or 1 where the GPU can't, or
    /// where `DEMOS_MSAA=1`).
    pub samples: u32,
    /// The most samples the scene's format takes here.
    pub max_samples: u32,
    /// Bind group 0 of every pipeline: the view ([`ViewU`], at a dynamic
    /// offset).
    pub view_layout: wgpu::BindGroupLayout,
}

/// The `engine/gpu` options every stage device uses: high performance,
/// adapter limits and GPU timestamps where available.
pub(crate) fn gpu_options(label: &'static str) -> gpu::Options {
    gpu::Options {
        label,
        power: wgpu::PowerPreference::HighPerformance,
        limits: gpu::Limits::Adapter,
        optional_features: wgpu::Features::TIMESTAMP_QUERY,
    }
}

/// Whether `device` accepts 4x MSAA on [`HDR`] colour targets.
fn max_hdr_samples(device: &wgpu::Device) -> u32 {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let _ = texture(
        device,
        "msaa probe",
        [1, 1],
        HDR,
        4,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    match gpu::block_on(scope.pop()) {
        Ok(Some(_)) => 1,
        // (A page cannot wait for WebGPU's answer; WebGPU promises 4.)
        Ok(None) | Err(_) => 4,
    }
}

impl Gpu {
    /// Wraps an already-opened [`gpu::Gpu`] for stage scenes and renderers.
    pub fn from_gpu(raw: &gpu::Gpu) -> Gpu {
        let max_samples = max_hdr_samples(&raw.device);
        Gpu::from_parts(raw.device.clone(), raw.queue.clone(), max_samples)
    }

    fn from_parts(device: wgpu::Device, queue: wgpu::Queue, max_samples: u32) -> Gpu {
        let samples = match std::env::var("DEMOS_MSAA").ok().as_deref() {
            Some("1") => 1,
            _ => max_samples,
        };
        let view_layout = gpu::post::layout(&device, "view", &[uniform_entry(
                0,
                wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                true,
                std::mem::size_of::<ViewU>() as u64,
            )]);
        Gpu {
            device,
            queue,
            samples,
            max_samples,
            view_layout,
        }
    }

    /// Opens a headless device on a high-performance adapter.
    pub fn open_headless(_label: &str) -> Result<Gpu, String> {
        let raw = gpu::Gpu::headless(&gpu_options("stage")).map_err(|e| e.0)?;
        Ok(Gpu::from_gpu(&raw))
    }

    /// Opens the device, with timestamps if the adapter has them.
    pub fn open(adapter: &wgpu::Adapter, label: &str) -> Result<Gpu, String> {
        let features = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        let (device, queue) = gpu::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some(label),
            required_features: features,
            required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
            ..Default::default()
        }))?
        .map_err(|e| format!("cannot open the GPU device: {e}"))?;
        device.on_uncaptured_error(std::sync::Arc::new(|e: wgpu::Error| {
            eprintln!("gpu error: {e}");
        }));
        let max_samples = if adapter
            .get_texture_format_features(HDR)
            .flags
            .sample_count_supported(4)
        {
            4
        } else {
            1
        };
        Ok(Gpu::from_parts(device, queue, max_samples))
    }

    /// The same device with `samples` MSAA samples (4 where it can, else 1)
    /// for the scenes and renderers built from it. A quality setting:
    /// rebuild them to change it.
    pub fn with_samples(&self, samples: u32) -> Gpu {
        let mut g = self.clone();
        g.samples = if samples >= 4 { self.max_samples } else { 1 };
        g
    }

    /// A pipeline layout: the engine's view at group 0, then `groups`.
    pub fn layout(&self, label: &str, groups: &[&wgpu::BindGroupLayout]) -> wgpu::PipelineLayout {
        let mut all = vec![Some(&self.view_layout)];
        all.extend(groups.iter().map(|g| Some(*g)));
        self.device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &all,
                immediate_size: 0,
            })
    }

    pub fn module(&self, label: &str, src: &str) -> wgpu::ShaderModule {
        self.device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            })
    }

    pub fn texture(
        &self,
        label: &str,
        size: [u32; 2],
        format: wgpu::TextureFormat,
        samples: u32,
        usage: wgpu::TextureUsages,
    ) -> wgpu::Texture {
        texture(&self.device, label, size, format, samples, usage)
    }

    /// A sampled 2D texture holding `data` (rows of `size[0]` texels of
    /// `format`, tightly packed).
    pub fn upload(
        &self,
        label: &str,
        size: [u32; 2],
        format: wgpu::TextureFormat,
        data: &[u8],
    ) -> wgpu::Texture {
        self.upload_layers(label, size, 1, format, data)
    }

    /// A sampled 2D texture array of `layers` layers holding `data`.
    pub fn upload_layers(
        &self,
        label: &str,
        size: [u32; 2],
        layers: u32,
        format: wgpu::TextureFormat,
        data: &[u8],
    ) -> wgpu::Texture {
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size[0].max(1),
                height: size[1].max(1),
                depth_or_array_layers: layers.max(1),
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let bpp = format.block_copy_size(None).unwrap_or(4);
        self.queue.write_texture(
            tex.as_image_copy(),
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * bpp),
                rows_per_image: Some(size[1]),
            },
            wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: layers.max(1),
            },
        );
        tex
    }

    /// A buffer holding `bytes` (at least `min` bytes long, so an empty
    /// list still binds).
    pub fn buffer(
        &self,
        label: &str,
        usage: wgpu::BufferUsages,
        bytes: &[u8],
        min: u64,
    ) -> wgpu::Buffer {
        let buf = gpu::post::buffer(
            &self.device,
            label,
            (bytes.len() as u64).max(min).next_multiple_of(4),
            usage | wgpu::BufferUsages::COPY_DST,
        );
        if !bytes.is_empty() {
            self.queue.write_buffer(&buf, 0, bytes);
        }
        buf
    }

    /// An empty buffer of `size` bytes, written later.
    pub fn empty(&self, label: &str, usage: wgpu::BufferUsages, size: u64) -> wgpu::Buffer {
        gpu::post::buffer(&self.device, label, size, usage | wgpu::BufferUsages::COPY_DST)
    }

    /// A render pipeline into the scene pass.
    pub fn pipeline(&self, d: PipeDesc) -> wgpu::RenderPipeline {
        pipeline(&self.device, d)
    }
}

/// A growable GPU buffer that reuses its backing allocation via
/// [`wgpu::Queue::write_buffer`] whenever new data fits, reallocating with
/// geometric growth only when capacity is exceeded.
pub struct DynBuf {
    label: &'static str,
    usage: wgpu::BufferUsages,
    buf: wgpu::Buffer,
    cap: u64,
}

impl DynBuf {
    /// Allocates an empty buffer of at least `min` bytes (rounded up to 4).
    pub fn new(gpu: &Gpu, label: &'static str, usage: wgpu::BufferUsages, min: u64) -> DynBuf {
        let cap = min.max(4).next_multiple_of(4);
        DynBuf {
            label,
            usage,
            buf: gpu.empty(label, usage, cap),
            cap,
        }
    }

    /// Uploads `bytes`, reallocating with geometric growth only when
    /// `bytes.len() as u64 > cap`.
    pub fn write(&mut self, gpu: &Gpu, bytes: &[u8]) {
        let need = bytes.len() as u64;
        if need > self.cap {
            self.cap = need.max(self.cap.saturating_mul(2)).next_multiple_of(4);
            self.buf = gpu.empty(self.label, self.usage, self.cap);
        }
        if !bytes.is_empty() {
            gpu.queue.write_buffer(&self.buf, 0, bytes);
        }
    }

    /// Uploads a slice of `Pod` values, returning their count as `u32`.
    pub fn write_slice<T: Pod>(&mut self, gpu: &Gpu, items: &[T]) -> u32 {
        self.write(gpu, bytemuck::cast_slice(items));
        items.len() as u32
    }

    pub fn slice(&self) -> wgpu::BufferSlice<'_> {
        self.buf.slice(..)
    }
}

// ---------------------------------------------------------------- helpers

/// Draw calls issued since the last [`take_draws`] (every engine draw site
/// counts itself, so a screen's profiler can say how many a frame takes).
static DRAWS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Counts `n` draw calls (or compute dispatches) just issued.
pub fn count_draws(n: u32) {
    DRAWS.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
}

/// The draw calls counted since the last call, and starts again from 0.
pub fn take_draws() -> u32 {
    DRAWS.swap(0, std::sync::atomic::Ordering::Relaxed)
}

pub fn uniform_entry(
    binding: u32,
    vis: wgpu::ShaderStages,
    dynamic: bool,
    size: u64,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: NonZeroU64::new(size),
        },
        count: None,
    }
}

pub fn storage_entry(
    binding: u32,
    vis: wgpu::ShaderStages,
    read_only: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// A filterable float texture of `dim`.
pub fn texture_entry(
    binding: u32,
    vis: wgpu::ShaderStages,
    dim: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: dim,
            multisampled: false,
        },
        count: None,
    }
}

pub fn sampler_entry(
    binding: u32,
    vis: wgpu::ShaderStages,
    ty: wgpu::SamplerBindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Sampler(ty),
        count: None,
    }
}

/// Bind group entries for `resources`, numbered from 0.
pub fn entries<'a>(resources: &[wgpu::BindingResource<'a>]) -> Vec<wgpu::BindGroupEntry<'a>> {
    resources
        .iter()
        .enumerate()
        .map(|(i, r)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: r.clone(),
        })
        .collect()
}

/// One uniform of `size` bytes at a dynamic offset into `buf`.
pub fn dynamic_binding(buf: &wgpu::Buffer, size: u64) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
        buffer: buf,
        offset: 0,
        size: NonZeroU64::new(size),
    })
}

/// Colour added on top (glows, lines, particles).
pub fn additive() -> Option<wgpu::BlendState> {
    Some(wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent::OVER,
    })
}

pub struct PipeDesc<'a> {
    pub label: &'a str,
    pub layout: &'a wgpu::PipelineLayout,
    pub module: &'a wgpu::ShaderModule,
    pub vs: &'a str,
    /// The fragment entry point; `None` draws depth only.
    pub fs: Option<&'a str>,
    pub format: wgpu::TextureFormat,
    pub blend: Option<wgpu::BlendState>,
    /// Depth write and test, if the pass has depth.
    pub depth: Option<(bool, wgpu::CompareFunction)>,
    pub samples: u32,
    pub buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    pub cull: Option<wgpu::Face>,
    pub topology: wgpu::PrimitiveTopology,
    pub depth_bias: wgpu::DepthBiasState,
}

impl<'a> PipeDesc<'a> {
    /// A triangle list from `vs` and `fs` into the scene pass: HDR, the
    /// GPU's samples, depth untested and unwritten, no blending, no
    /// culling, no vertex buffers.
    pub fn scene(
        gpu: &Gpu,
        label: &'a str,
        layout: &'a wgpu::PipelineLayout,
        module: &'a wgpu::ShaderModule,
        vs: &'a str,
        fs: &'a str,
    ) -> PipeDesc<'a> {
        PipeDesc {
            label,
            layout,
            module,
            vs,
            fs: Some(fs),
            format: HDR,
            blend: None,
            depth: Some((false, wgpu::CompareFunction::Always)),
            samples: gpu.samples,
            buffers: &[],
            cull: None,
            topology: wgpu::PrimitiveTopology::TriangleList,
            depth_bias: wgpu::DepthBiasState::default(),
        }
    }
}

fn pipeline(device: &wgpu::Device, d: PipeDesc) -> wgpu::RenderPipeline {
    let targets = [Some(wgpu::ColorTargetState {
        format: d.format,
        blend: d.blend,
        write_mask: wgpu::ColorWrites::ALL,
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(d.label),
        layout: Some(d.layout),
        vertex: wgpu::VertexState {
            module: d.module,
            entry_point: Some(d.vs),
            buffers: d.buffers,
            compilation_options: Default::default(),
        },
        fragment: d.fs.map(|fs| wgpu::FragmentState {
            module: d.module,
            entry_point: Some(fs),
            targets: &targets,
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: d.cull,
            topology: d.topology,
            ..Default::default()
        },
        depth_stencil: d.depth.map(|(write, compare)| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias: d.depth_bias,
        }),
        multisample: wgpu::MultisampleState {
            count: d.samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

pub fn texture(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    samples: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size[0].max(1),
            height: size[1].max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

/// A view's rectangle (x, y, w, h as fractions of the frame) in pixels of
/// a `size` target, kept inside it.
pub fn view_rect(rect: [f32; 4], size: [u32; 2]) -> [f32; 4] {
    let [w, h] = [size[0] as f32, size[1] as f32];
    let [rx, ry, rw, rh] = rect;
    let x = (rx * w).clamp(0.0, w - 1.0);
    let y = (ry * h).clamp(0.0, h - 1.0);
    [x, y, (rw * w).clamp(1.0, w - x), (rh * h).clamp(1.0, h - y)]
}

/// Sets the viewport and scissor to `rect` (fractions of a `size` target)
/// with the depth range `depth`.
pub fn set_view(pass: &mut wgpu::RenderPass<'_>, rect: [f32; 4], size: [u32; 2], depth: [f32; 2]) {
    let [x, y, w, h] = view_rect(rect, size);
    pass.set_viewport(x, y, w, h, depth[0], depth[1]);
    pass.set_scissor_rect(x as u32, y as u32, (w as u32).max(1), (h as u32).max(1));
}

/// f32 to IEEE half (round to nearest; tiny values flush to zero).
pub fn f16(x: f32) -> u16 {
    let bits = x.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mant = bits & 0x7f_ffff;
    if exp <= 0 {
        sign
    } else if exp >= 31 {
        sign | 0x7c00
    } else {
        let h = (u32::from(sign) | ((exp as u32) << 10) | (mant >> 13)) + ((mant >> 12) & 1);
        h as u16
    }
}

/// Floats as the bytes of a half-float texture.
pub fn halves(data: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() * 2);
    for &v in data {
        out.extend_from_slice(&f16(v).to_le_bytes());
    }
    out
}

/// Copies `tex` into `buf` (stride `row`) and returns its mapped bytes.
pub fn read_texture(
    gpu: &Gpu,
    tex: &wgpu::Texture,
    buf: &wgpu::Buffer,
    size: [u32; 2],
    row: u32,
) -> Result<Vec<u8>, String> {
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(size[1]),
            },
        },
        wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([enc.finish()]);
    read_buffer(&gpu.device, buf)
}

/// Maps `buf` and copies its bytes out.
pub fn read_buffer(device: &wgpu::Device, buf: &wgpu::Buffer) -> Result<Vec<u8>, String> {
    let slice = buf.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("gpu poll: {e}"))?;
    rx.recv()
        .map_err(|e| format!("readback: {e}"))?
        .map_err(|e| format!("readback: {e}"))?;
    let bytes = slice
        .get_mapped_range()
        .map_err(|e| format!("readback: {e}"))?
        .to_vec();
    buf.unmap();
    Ok(bytes)
}

// ---------------------------------------------------------------- renderer

/// A layer's own colour and depth, for the compositor.
struct LayerTargets {
    msaa: Option<wgpu::TextureView>,
    colour: wgpu::TextureView,
    depth: wgpu::TextureView,
}

struct Targets {
    size: [u32; 2],
    hdr_msaa: Option<wgpu::TextureView>,
    hdr: wgpu::TextureView,
    depth: wgpu::TextureView,
    bright_bg: wgpu::BindGroup,
    blur_h_bg: wgpu::BindGroup,
    blur_v_bg: wgpu::BindGroup,
    composite_bg: wgpu::BindGroup,
    bloom_a: wgpu::TextureView,
    bloom_b: wgpu::TextureView,
    /// The live scene, and the scene as it was before a wipe began.
    hdr_tex: wgpu::Texture,
    prev_tex: wgpu::Texture,
    /// The two layers of a mixed frame and their combining group, made the
    /// first time one is drawn.
    layers: Option<([LayerTargets; 2], wgpu::BindGroup)>,
}

/// GPU timestamps round a frame: its first pass (0), the scene's end (1)
/// and the composite's end (2), for timing frames headless while other
/// programs share the GPU, and for the live governor and profiler.
struct Timer {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    period_ns: f32,
    /// Read without waiting, for [`Renderer::gpu_ms`]: in flight, mapped.
    read_async: wgpu::Buffer,
    pending: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ready: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

/// How two layers combine, by `amount` 0..1 (0 the first alone).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mix {
    Fade(f32),
    /// The hexagon wipe between the two live pictures.
    Hex(f32),
    /// Each pixel from the nearer layer (in metres), faded in by `amount`
    /// (a fade on WebGL2, whose shaders cannot read depth).
    Depth(f32),
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MixU {
    mode: [f32; 4],
    za: [f32; 4],
    zb: [f32; 4],
}

/// A scene's clock, for its simulation's steps.
#[derive(Default)]
struct Sim {
    last: Option<f64>,
}

impl Sim {
    /// The step to `t`, or `None` for a seek.
    fn step(&mut self, t: f64) -> Option<f32> {
        let dt = self.last.map(|l| t - l);
        self.last = Some(t);
        dt.filter(|d| (0.0..=0.5).contains(d)).map(|d| d as f32)
    }
}

pub struct Renderer {
    pub gpu: Gpu,
    out_format: wgpu::TextureFormat,
    post_layout: wgpu::BindGroupLayout,
    mix_layout: wgpu::BindGroupLayout,
    /// Whether layers mix by depth here ([`reads_depth`]).
    reads_depth: bool,
    text_pipe: wgpu::RenderPipeline,
    bright_pipe: wgpu::RenderPipeline,
    blur_h_pipe: wgpu::RenderPipeline,
    blur_v_pipe: wgpu::RenderPipeline,
    composite_pipe: wgpu::RenderPipeline,
    mix_pipe: wgpu::RenderPipeline,
    post_buf: wgpu::Buffer,
    mix_buf: wgpu::Buffer,
    glyph_buf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    views: [Views; 3],
    sims: [Sim; 2],
    targets: Option<Targets>,
    timer: Option<Timer>,
    /// Bloom on (off saves its passes: a quality setting).
    pub bloom: bool,
    /// Each frame is kept for a wipe into the next scene (a full-frame
    /// copy every frame; off for a program that never wipes).
    pub keep_last: bool,
    /// Time frames on the GPU without waiting ([`Renderer::gpu_ms`]).
    pub watch_gpu: bool,
    gpu_ms: Option<f32>,
    /// The same frame's scene and post (bloom and composite) shares.
    gpu_split: Option<[f32; 2]>,
}

/// Whether a shader here can read a layer's depth, pixel by pixel. WebGL2
/// loads no depth texture and binds no multisampled one.
fn reads_depth(device: &wgpu::Device) -> bool {
    device.adapter_info().backend != wgpu::Backend::Gl
}

/// The shaders of the renderer's own pipelines (`depth`: [`reads_depth`]).
fn shaders(look: Look, samples: u32, depth: bool) -> Shaders {
    let depths = if depth {
        let kind = if samples > 1 {
            "texture_depth_multisampled_2d"
        } else {
            "texture_depth_2d"
        };
        format!(
            "@group(1) @binding(3) var za: {kind};
@group(1) @binding(4) var zb: {kind};
fn depth_a(p: vec2<i32>) -> f32 {{ return textureLoad(za, p, 0); }}
fn depth_b(p: vec2<i32>) -> f32 {{ return textureLoad(zb, p, 0); }}"
        )
    } else {
        "fn depth_a(p: vec2<i32>) -> f32 { return 0.0; }
fn depth_b(p: vec2<i32>) -> f32 { return 0.0; }"
            .to_owned()
    };
    Shaders::new()
        .with("engine::look", look.module())
        .with("engine::wipe", WIPE)
        .with("post", POST)
        .with("text", TEXT)
        .with("compose", COMPOSE.replace("DEPTHS", &depths))
}

impl Renderer {
    /// A renderer on `gpu` for frames composited into `out_format`.
    pub fn new(gpu: &Gpu, out_format: wgpu::TextureFormat, look: Look) -> Renderer {
        let gpu = gpu.clone();
        let device = &gpu.device;
        let reads_depth = reads_depth(device);
        let lib = shaders(look, gpu.samples, reads_depth);

        // ---- text
        let glyph_buf = gpu.empty(
            "glyphs",
            wgpu::BufferUsages::VERTEX,
            (std::mem::size_of::<Glyph>() * MAX_GLYPHS) as u64,
        );
        let text_pl = gpu.layout("text", &[]);
        let text_mod = lib.module(&gpu, "text");
        let glyph_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Glyph>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32, 2 => Float32, 3 => Float32x4, 4 => Uint32x2],
        };
        let text_pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: Some((false, wgpu::CompareFunction::Always)),
            buffers: &[Some(glyph_layout)],
            ..PipeDesc::scene(&gpu, "text", &text_pl, &text_mod, "vs_text", "fs_text")
        });

        // ---- post
        let fs = wgpu::ShaderStages::FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let post_layout = gpu::post::layout(device, "post", &[
                uniform_entry(0, fs, false, std::mem::size_of::<PostU>() as u64),
                gpu::post::picture(1, true),
                gpu::post::picture(2, true),
                gpu::post::sampler(3),
                gpu::post::picture(4, true),
            ]);
        let post_pl = gpu.layout("post", &[&post_layout]);
        let post_mod = lib.module(&gpu, "post");
        let post_pipe = |label, fs, format| {
            gpu.pipeline(PipeDesc {
                format,
                samples: 1,
                depth: None,
                ..PipeDesc::scene(&gpu, label, &post_pl, &post_mod, "vs_full", fs)
            })
        };
        let bright_pipe = post_pipe("bright", "fs_bright", HDR);
        let blur_h_pipe = post_pipe("blur h", "fs_blur_h", HDR);
        let blur_v_pipe = post_pipe("blur v", "fs_blur_v", HDR);
        let composite_pipe = post_pipe("composite", "fs_composite", out_format);
        let post_buf = gpu.empty(
            "post",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<PostU>() as u64,
        );

        // ---- the compositor
        let depth_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fs,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: d2,
                multisampled: gpu.samples > 1,
            },
            count: None,
        };
        let mut mix_entries = vec![
            uniform_entry(0, fs, false, std::mem::size_of::<MixU>() as u64),
            gpu::post::picture(1, false),
            gpu::post::picture(2, false),
        ];
        if reads_depth {
            mix_entries.extend([depth_entry(3), depth_entry(4)]);
        }
        let mix_layout = gpu::post::layout(device, "mix", &mix_entries);
        let mix_pl = gpu.layout("mix", &[&mix_layout]);
        let mix_mod = lib.module(&gpu, "compose");
        let mix_pipe = gpu.pipeline(PipeDesc::scene(
            &gpu, "mix", &mix_pl, &mix_mod, "vs_mix", "fs_mix",
        ));
        let mix_buf = gpu.empty(
            "mix",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<MixU>() as u64,
        );

        let sampler = gpu::post::sampler_linear(device, "post");
        let timer = device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY)
            .then(|| Timer {
                set: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("frame time"),
                    ty: wgpu::QueryType::Timestamp,
                    count: STAMPS,
                }),
                resolve: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("frame time"),
                    size: STAMP_BYTES,
                    usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                read: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("frame time read"),
                    size: STAMP_BYTES,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                period_ns: gpu.queue.get_timestamp_period(),
                read_async: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("frame time read async"),
                    size: STAMP_BYTES,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                pending: Default::default(),
                ready: Default::default(),
            });
        Renderer {
            out_format,
            post_layout,
            mix_layout,
            reads_depth,
            text_pipe,
            bright_pipe,
            blur_h_pipe,
            blur_v_pipe,
            composite_pipe,
            mix_pipe,
            post_buf,
            mix_buf,
            glyph_buf,
            sampler,
            views: [Views::new(&gpu), Views::new(&gpu), Views::new(&gpu)],
            sims: [Sim::default(), Sim::default()],
            targets: None,
            timer,
            gpu,
            bloom: true,
            keep_last: true,
            watch_gpu: false,
            gpu_ms: None,
            gpu_split: None,
        }
    }

    fn make_targets(&self, size: [u32; 2]) -> Targets {
        let d = &self.gpu.device;
        let samples = self.gpu.samples;
        let att = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let tex = wgpu::TextureUsages::TEXTURE_BINDING;
        let copy = wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
        let hdr_tex = texture(d, "hdr", size, HDR, 1, att | tex | copy);
        let hdr = hdr_tex.create_view(&Default::default());
        let prev_tex = texture(d, "previous scene", size, HDR, 1, tex | copy);
        let prev = prev_tex.create_view(&Default::default());
        let hdr_msaa = (samples > 1).then(|| gpu::texture(d, "hdr msaa", size, samples, HDR, att));
        let depth = gpu::texture(d, "depth", size, samples, DEPTH, att);
        let bsize = [(size[0] / 4).max(1), (size[1] / 4).max(1)];
        let bloom_a = gpu::texture(d, "bloom a", bsize, 1, HDR, att | tex);
        let bloom_b = gpu::texture(d, "bloom b", bsize, 1, HDR, att | tex);
        let group = |label, a: &wgpu::TextureView, b: &wgpu::TextureView| {
            gpu::post::bind(
                d,
                label,
                &self.post_layout,
                &[
                    self.post_buf.as_entire_binding(),
                    wgpu::BindingResource::TextureView(a),
                    wgpu::BindingResource::TextureView(b),
                    wgpu::BindingResource::Sampler(&self.sampler),
                    wgpu::BindingResource::TextureView(&prev),
                ],
            )
        };
        Targets {
            size,
            bright_bg: group("bright", &hdr, &hdr),
            blur_h_bg: group("blur h", &bloom_a, &hdr),
            blur_v_bg: group("blur v", &bloom_b, &hdr),
            composite_bg: group("composite", &hdr, &bloom_a),
            hdr_tex,
            prev_tex,
            hdr_msaa,
            hdr,
            depth,
            bloom_a,
            bloom_b,
            layers: None,
        }
    }

    fn make_layers(&self, size: [u32; 2]) -> ([LayerTargets; 2], wgpu::BindGroup) {
        let d = &self.gpu.device;
        let samples = self.gpu.samples;
        let att = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let tex = wgpu::TextureUsages::TEXTURE_BINDING;
        let depth_use = if self.reads_depth { att | tex } else { att };
        let layer = |label| LayerTargets {
            msaa: (samples > 1).then(|| gpu::texture(d, label, size, samples, HDR, att)),
            colour: gpu::texture(d, label, size, 1, HDR, att | tex),
            depth: gpu::texture(d, label, size, samples, DEPTH, depth_use),
        };
        let [a, b] = [layer("layer a"), layer("layer b")];
        let mut bound = vec![
            self.mix_buf.as_entire_binding(),
            wgpu::BindingResource::TextureView(&a.colour),
            wgpu::BindingResource::TextureView(&b.colour),
        ];
        if self.reads_depth {
            bound.extend([
                wgpu::BindingResource::TextureView(&a.depth),
                wgpu::BindingResource::TextureView(&b.depth),
            ]);
        }
        let group = gpu::post::bind(d, "mix", &self.mix_layout, &bound);
        ([a, b], group)
    }

    fn ensure_targets(&mut self, size: [u32; 2], layers: bool) {
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            self.targets = Some(self.make_targets(size));
        }
        if layers && self.targets.as_ref().is_some_and(|t| t.layers.is_none()) {
            let l = self.make_layers(size);
            if let Some(t) = &mut self.targets {
                t.layers = Some(l);
            }
        }
    }

    fn start(&self) -> wgpu::CommandEncoder {
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        // The clock starts before the demo's own passes.
        self.stamp(&mut enc, 0);
        enc
    }

    /// Writes timestamp `i` (an empty pass between the frame's passes).
    fn stamp(&self, enc: &mut wgpu::CommandEncoder, i: u32) {
        if let Some(tm) = &self.timer {
            drop(enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("timestamp"),
                timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                    query_set: &tm.set,
                    beginning_of_pass_write_index: Some(i),
                    end_of_pass_write_index: None,
                }),
            }));
        }
    }

    /// Uploads `frame`'s views into view set `slot`, steps the scene's
    /// simulation (`sim`) and runs its own passes.
    fn stage_scene<S: Scene>(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        scene: &mut S,
        frame: &S::Frame,
        size: [u32; 2],
        slot: usize,
        sim: usize,
    ) {
        let stage = frame.stage();
        if let Some(v) = self.views.get_mut(slot) {
            v.write(&self.gpu, stage, size);
        }
        let t = stage.clock.t;
        let Some(views) = self.views.get(slot) else {
            return;
        };
        match self.sims.get_mut(sim).map(|s| s.step(t)) {
            Some(Some(dt)) => scene.advance(&self.gpu, enc, views, frame, dt),
            _ => scene.seek(t),
        }
        scene.prepare(&self.gpu, enc, views, frame, size);
    }

    /// Draws `frame` at `size` (the internal resolution) with `scene`, puts
    /// its text over it and composites it into `out`.
    pub fn render<S: Scene>(
        &mut self,
        scene: &mut S,
        frame: &mut S::Frame,
        size: [u32; 2],
        out: &wgpu::TextureView,
    ) {
        self.ensure_targets(size, false);
        let mut enc = self.start();
        self.stage_scene(&mut enc, scene, frame, size, 0, 0);
        let Some(t) = self.targets.as_ref() else {
            return;
        };
        let Some(views) = self.views.first() else {
            return;
        };
        {
            let mut pass = scene_pass(
                &mut enc,
                t.hdr_msaa.as_ref(),
                &t.hdr,
                &t.depth,
                frame.depth_clear(),
            );
            scene.draw(&mut pass, views, frame, size);
            self.text(&mut pass, views, frame.glyphs());
        }
        self.stamp(&mut enc, 1);
        self.finish(enc, frame.post(), size, out);
    }

    /// Draws two layers, each into its own colour and depth, combines them
    /// by `mix`, puts `hud`'s text over them and composites the result with
    /// `hud`'s settings into `out`.
    #[allow(clippy::too_many_arguments)]
    pub fn render_mix<A: Scene, B: Scene>(
        &mut self,
        a: (&mut A, &A::Frame),
        b: (&mut B, &B::Frame),
        mix: Mix,
        hud: &mut Card,
        size: [u32; 2],
        out: &wgpu::TextureView,
    ) {
        self.ensure_targets(size, true);
        let mut enc = self.start();
        self.stage_scene(&mut enc, a.0, a.1, size, 1, 0);
        self.stage_scene(&mut enc, b.0, b.1, size, 2, 1);
        if let Some(v) = self.views.get_mut(0) {
            v.write(&self.gpu, &hud.stage, size);
        }
        let lens = |stage: &Stage| {
            stage
                .views
                .first()
                .map(|v| {
                    let c = &v.camera;
                    [
                        c.near as f32,
                        c.far.unwrap_or(0.0) as f32,
                        c.space.metres() as f32,
                        0.0,
                    ]
                })
                .unwrap_or([1.0, 0.0, 1.0, 0.0])
        };
        let (mode, amount) = match mix {
            Mix::Fade(k) => (0.0, k),
            Mix::Hex(k) => (1.0, k),
            Mix::Depth(k) if self.reads_depth => (2.0, k),
            Mix::Depth(k) => (0.0, k),
        };
        let u = MixU {
            mode: [mode, amount, size[0] as f32 / size[1].max(1) as f32, 0.0],
            za: lens(a.1.stage()),
            zb: lens(b.1.stage()),
        };
        self.gpu
            .queue
            .write_buffer(&self.mix_buf, 0, bytemuck::bytes_of(&u));
        let Some(t) = self.targets.as_ref() else {
            return;
        };
        let Some((layers, mix_bg)) = &t.layers else {
            return;
        };
        let [la, lb] = layers;
        if let (Some(va), Some(vb)) = (self.views.get(1), self.views.get(2)) {
            let mut pass = scene_pass(
                &mut enc,
                la.msaa.as_ref(),
                &la.colour,
                &la.depth,
                a.1.depth_clear(),
            );
            a.0.draw(&mut pass, va, a.1, size);
            drop(pass);
            let mut pass = scene_pass(
                &mut enc,
                lb.msaa.as_ref(),
                &lb.colour,
                &lb.depth,
                b.1.depth_clear(),
            );
            b.0.draw(&mut pass, vb, b.1, size);
        }
        if let Some(views) = self.views.first() {
            let mut pass = scene_pass(&mut enc, t.hdr_msaa.as_ref(), &t.hdr, &t.depth, 1.0);
            views.bind_frame(&mut pass);
            pass.set_pipeline(&self.mix_pipe);
            pass.set_bind_group(1, mix_bg, &[]);
            pass.draw(0..3, 0..1);
            crate::gfx::count_draws(1);
            self.text(&mut pass, views, &hud.glyphs);
        }
        self.stamp(&mut enc, 1);
        self.finish(enc, &mut hud.post, size, out);
    }

    fn text(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, glyphs: &[Glyph]) {
        let glyphs = glyphs.get(..glyphs.len().min(MAX_GLYPHS)).unwrap_or(&[]);
        if glyphs.is_empty() {
            return;
        }
        self.gpu
            .queue
            .write_buffer(&self.glyph_buf, 0, bytemuck::cast_slice(glyphs));
        views.bind_frame(pass);
        pass.set_pipeline(&self.text_pipe);
        pass.set_vertex_buffer(0, self.glyph_buf.slice(..));
        pass.draw(0..6, 0..glyphs.len() as u32);
        crate::gfx::count_draws(1);
    }

    /// Bloom and the composite of the frame's HDR into `out`.
    fn finish(
        &self,
        mut enc: wgpu::CommandEncoder,
        post: &mut PostU,
        size: [u32; 2],
        out: &wgpu::TextureView,
    ) {
        let Some(t) = self.targets.as_ref() else {
            return;
        };
        let Some(views) = self.views.first() else {
            return;
        };
        post.b[3] = if self.out_format.is_srgb() { 0.0 } else { 1.0 };
        self.gpu
            .queue
            .write_buffer(&self.post_buf, 0, bytemuck::bytes_of(post));
        let fullscreen = |enc: &mut wgpu::CommandEncoder,
                          target: &wgpu::TextureView,
                          pipe: &wgpu::RenderPipeline,
                          bg: &wgpu::BindGroup,
                          last: bool| {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post"),
                color_attachments: &[Some(gpu::post::color(target, Some(wgpu::Color::BLACK)))],
                timestamp_writes: self.timer.as_ref().filter(|_| last).map(|tm| {
                    wgpu::RenderPassTimestampWrites {
                        query_set: &tm.set,
                        beginning_of_pass_write_index: None,
                        end_of_pass_write_index: Some(2),
                    }
                }),
                ..Default::default()
            });
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &views.group, &[0]);
            pass.set_bind_group(1, bg, &[]);
            pass.draw(0..3, 0..1);
            crate::gfx::count_draws(1);
        };
        // Keep the last frame of a scene for the wipe into the next.
        let wiping = post.d[0] > 0.0 && post.d[0] < 1.0;
        if !wiping && self.keep_last {
            enc.copy_texture_to_texture(
                t.hdr_tex.as_image_copy(),
                t.prev_tex.as_image_copy(),
                wgpu::Extent3d {
                    width: size[0].max(1),
                    height: size[1].max(1),
                    depth_or_array_layers: 1,
                },
            );
        }
        if self.bloom {
            fullscreen(&mut enc, &t.bloom_a, &self.bright_pipe, &t.bright_bg, false);
            fullscreen(&mut enc, &t.bloom_b, &self.blur_h_pipe, &t.blur_h_bg, false);
            fullscreen(&mut enc, &t.bloom_a, &self.blur_v_pipe, &t.blur_v_bg, false);
            fullscreen(&mut enc, &t.bloom_b, &self.blur_h_pipe, &t.blur_h_bg, false);
            fullscreen(&mut enc, &t.bloom_a, &self.blur_v_pipe, &t.blur_v_bg, false);
        } else {
            // No bloom: the composite adds a black one.
            drop(gpu::post::pass(
                &mut enc,
                "no bloom",
                &t.bloom_a,
                Some(wgpu::Color::BLACK),
            ));
        }
        fullscreen(&mut enc, out, &self.composite_pipe, &t.composite_bg, true);
        use std::sync::atomic::Ordering;
        let mut watch = None;
        if let Some(tm) = &self.timer {
            enc.resolve_query_set(&tm.set, 0..STAMPS, &tm.resolve, 0);
            enc.copy_buffer_to_buffer(&tm.resolve, 0, &tm.read, 0, STAMP_BYTES);
            if self.watch_gpu && !tm.pending.swap(true, Ordering::AcqRel) {
                enc.copy_buffer_to_buffer(&tm.resolve, 0, &tm.read_async, 0, STAMP_BYTES);
                watch = Some(tm);
            }
        }
        self.gpu.queue.submit([enc.finish()]);
        if let Some(tm) = watch {
            let (ready, pending) = (tm.ready.clone(), tm.pending.clone());
            tm.read_async
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |r| match r {
                    Ok(()) => ready.store(true, Ordering::Release),
                    Err(_) => pending.store(false, Ordering::Release),
                });
        }
    }

    /// GPU milliseconds of a recent frame, without waiting (needs
    /// [`Renderer::watch_gpu`] and timestamps; `None` until one is in).
    pub fn gpu_ms(&mut self) -> Option<f32> {
        use std::sync::atomic::Ordering;
        if let Some(tm) = &self.timer
            && tm.ready.swap(false, Ordering::AcqRel)
        {
            let split = tm
                .read_async
                .slice(..)
                .get_mapped_range()
                .ok()
                .and_then(|b| stamps_ms(&b, tm.period_ns));
            tm.read_async.unmap();
            tm.pending.store(false, Ordering::Release);
            if let Some(s) = split {
                self.gpu_ms = Some(s[0] + s[1]);
                self.gpu_split = Some(s);
            }
        }
        self.gpu_ms
    }

    /// The scene's and the post passes' shares of [`Renderer::gpu_ms`].
    pub fn gpu_split_ms(&self) -> Option<[f32; 2]> {
        self.gpu_split
    }

    /// GPU milliseconds the last frame took, if the GPU keeps timestamps.
    /// Waits for the GPU.
    pub fn last_gpu_ms(&self) -> Option<f32> {
        self.last_gpu_split_ms().map(|[a, b]| a + b)
    }

    /// The last frame's scene and post milliseconds. Waits for the GPU.
    pub fn last_gpu_split_ms(&self) -> Option<[f32; 2]> {
        let tm = self.timer.as_ref()?;
        let bytes = read_buffer(&self.gpu.device, &tm.read).ok()?;
        stamps_ms(&bytes, tm.period_ns)
    }
}

/// Timestamps a frame writes ([`Timer`]), and their bytes.
const STAMPS: u32 = 3;
const STAMP_BYTES: u64 = STAMPS as u64 * 8;

/// The scene's and the post passes' milliseconds from a frame's resolved
/// timestamps.
fn stamps_ms(b: &[u8], period_ns: f32) -> Option<[f32; 2]> {
    let at = |i: usize| -> Option<u64> {
        Some(u64::from_le_bytes(
            b.get(i * 8..i * 8 + 8)?.try_into().ok()?,
        ))
    };
    let (a, m, z) = (at(0)?, at(1)?, at(2)?);
    let ms = |d: u64| d as f32 * period_ns / 1e6;
    Some([ms(m.saturating_sub(a)), ms(z.saturating_sub(m))])
}

/// A scene pass into `colour` (through `msaa` when multisampled), with
/// `depth` cleared to `depth_clear` and kept for the compositor.
fn scene_pass<'e>(
    enc: &'e mut wgpu::CommandEncoder,
    msaa: Option<&wgpu::TextureView>,
    colour: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    depth_clear: f32,
) -> wgpu::RenderPass<'e> {
    let (view, resolve) = match msaa {
        Some(m) => (m, Some(colour)),
        None => (colour, None),
    };
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("scene"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: resolve,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(depth_clear),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    })
}


/// Linear sampler clamped on V, optionally repeating on U (equirectangular maps).
pub fn linear_sampler(gpu: &Gpu, repeat_u: bool) -> wgpu::Sampler {
    gpu.device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: if repeat_u {
            wgpu::AddressMode::Repeat
        } else {
            wgpu::AddressMode::ClampToEdge
        },
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

/// A texture view with an explicit dimension (`D2`, `D2Array`, `D3`, `Cube`).
pub fn view_of(t: &wgpu::Texture, dim: wgpu::TextureViewDimension) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(dim),
        ..Default::default()
    })
}

/// Group-1 uniform for the shared 3D dot-matrix logo overlay (`package::engine::logo_u`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, Default)]
pub struct LogoU {
    /// Shown (0..1), kick/hit, spin (radians), lens (screen size).
    pub a: [f32; 4],
    /// Height on screen (dots above centre) + material parameters.
    pub b: [f32; 4],
}

/// Shared render pipeline and group-1 uniform buffer for a demo's 3D dot-matrix logo.
pub struct LogoPass {
    pipe: wgpu::RenderPipeline,
    buf: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl LogoPass {
    pub fn new(gpu: &Gpu, module: &wgpu::ShaderModule) -> LogoPass {
        LogoPass::with_blend(gpu, module, None)
    }

    pub fn additive(gpu: &Gpu, module: &wgpu::ShaderModule) -> LogoPass {
        LogoPass::with_blend(gpu, module, additive())
    }

    pub fn with_blend(gpu: &Gpu, module: &wgpu::ShaderModule, blend: Option<wgpu::BlendState>) -> LogoPass {
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let layout = gpu::post::layout(&gpu.device, "logo", &[uniform_entry(0, vf, false, std::mem::size_of::<LogoU>() as u64)]);
        let buf = gpu.empty("logo", wgpu::BufferUsages::UNIFORM, std::mem::size_of::<LogoU>() as u64);
        let group = gpu::post::bind(&gpu.device, "logo", &layout, &[buf.as_entire_binding()]);
        let lo = gpu.layout("logo", &[&layout]);
        let mut desc = PipeDesc::scene(gpu, "logo", &lo, module, "vs_logo", "fs_logo");
        desc.blend = blend;
        let pipe = gpu.pipeline(desc);
        LogoPass { pipe, buf, group }
    }

    pub fn prepare(&self, gpu: &Gpu, logo: Option<&LogoU>) {
        if let Some(l) = logo {
            gpu.queue.write_buffer(&self.buf, 0, bytemuck::bytes_of(l));
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, active: bool) {
        if active {
            pass.set_pipeline(&self.pipe);
            pass.set_bind_group(1, &self.group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats_round_trip() {
        for x in [0.0f32, 1.0, -2.5, 0.333, 1000.0, 65504.0] {
            let h = f16(x);
            let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
            let exp = i32::from((h >> 10) & 0x1f);
            let mant = f32::from(h & 0x3ff);
            let back = if exp == 0 {
                0.0
            } else {
                sign * (1.0 + mant / 1024.0) * 2f32.powi(exp - 15)
            };
            assert!((back - x).abs() <= x.abs() / 1000.0, "{x} -> {back}");
        }
        assert_eq!(f16(1e9), 0x7c00, "too big becomes infinity");
    }

    #[test]
    fn renderer_shaders_are_valid() {
        for (samples, depth) in [(1, true), (4, true), (1, false), (4, false)] {
            crate::shader::validate(
                &shaders(Look::default(), samples, depth),
                &["post", "text", "compose"],
            )
            .unwrap();
        }
    }

    #[test]
    fn view_rects_stay_inside() {
        assert_eq!(
            view_rect([0.0, 0.0, 1.0, 1.0], [800, 600]),
            [0.0, 0.0, 800.0, 600.0]
        );
        let [x, y, w, h] = view_rect([0.9, 0.9, 0.5, 0.5], [100, 100]);
        assert!(x + w <= 100.0 && y + h <= 100.0 && w >= 1.0 && h >= 1.0);
    }
}
