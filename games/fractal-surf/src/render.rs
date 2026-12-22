//! Drawing the fractal world: one full-screen raymarch of the same field the
//! body collides with (`field.wgsl` + `march.wgsl`) into an HDR target at a
//! share of the window, then the finish (`post.wgsl`: upscale, tone map,
//! grade) into the window.

use crate::field::{self, REGION};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use gpu::{Gpu, wgpu};
use std::sync::Arc;
use world_gen::content::BiomeKit;
use world_gen::explore::view::View as WorldView;

/// The march: the field's numbers (field.rs) and the materials' table
/// (look.rs), then the field and the march.
pub fn shader() -> String {
    format!(
        "{}{}{}{}{}",
        depth_const(),
        crate::field::wgsl_consts(TABLE),
        crate::look::materials_wgsl(),
        include_str!("field.wgsl"),
        include_str!("march.wgsl")
    )
}
const NO_CLIP: &str = "const HAS_CLIP: bool = false;\nfn clip_sdf(p: vec3<f32>) -> f32 { return -1.0; }\n";

fn clip_prefix(clip: Option<&str>) -> String {
    match clip {
        Some(src) => format!("const HAS_CLIP: bool = true;\n{src}\n"),
        None => NO_CLIP.to_string(),
    }
}

/// A single field on a dedicated ride; the whole library in a mixed atlas.
fn world_shader_with(kit: Option<BiomeKit>, clip: Option<&str>) -> String {
    use world_gen::explore::gpu::{Fields, library};
    format!(
        "const PLANETS: bool = {};\nconst ISLAND_AIR: bool = {};\n{}{}{}{}{}",
        kit == Some(BiomeKit::Planets),
        kit.is_some_and(BiomeKit::is_archipelago),
        depth_const(),
        clip_prefix(clip),
        include_str!("air.wgsl"),
        include_str!("world.wgsl"),
        library(kit.map_or(Fields::All, Fields::Only))
    )
}

#[cfg(test)]
fn world_shader(kit: Option<BiomeKit>) -> String {
    world_shader_with(kit, None)
}

/// Full-atlas world march shader with a custom `clip_sdf(p)` cut.
pub fn world_shader_clipped(clip: &str) -> String {
    world_shader_with(None, Some(clip))
}

/// The chunks' shader with an optional custom `clip_sdf(p)` cut.
pub fn chunk_shader_clipped(clip: Option<&str>) -> String {
    format!(
        "{}{}\nconst NEAR: f32 = {:?};\n{}{}",
        depth_const(),
        clip_prefix(clip),
        crate::chunkpass::NEAR,
        include_str!("air.wgsl"),
        include_str!("chunks.wgsl")
    )
}

/// The chunks' shader: the same camera, air and light, then the triangles.
pub fn chunk_shader() -> String {
    chunk_shader_clipped(None)
}
const POST: &str = include_str!("post.wgsl");
/// The temporal resolve, with the march's depth scale.
fn resolve_shader() -> String {
    format!("{}{}", depth_const(), include_str!("resolve.wgsl"))
}

/// The march keeps each pixel's distance (metres) in its picture's alpha,
/// a 16-bit float (largest 65,504), scaled by this: 0.05 a Source unit, the
/// scale it had when the picture counted in units, so the sky's distance
/// (the fog's end and a fifth, up to about 2,600 m) stays in range at the
/// same precision it had.
pub const DEPTH: f32 = 0.05 / crate::body::U2M;

/// The sky is this far past the fog's end.
const FAR: f32 = 1.2;

fn depth_const() -> String {
    format!("const DEPTH: f32 = {DEPTH:?};\nconst FAR: f32 = {FAR:?};\n")
}
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// What a pass over the whole picture clears it to.
const BLACK: Option<wgpu::Color> = Some(wgpu::Color::BLACK);
/// The most pixels the march counts its share and its detail in (a 1080p
/// screen's): on a bigger window it marches what it would on a 1080p one
/// of the same shape, so what a frame costs stops growing with the window.
/// The temporal resolve and the finish still work at the window's own
/// size: a still view settles to the window's sharpness.
const INNER_PIXELS: f32 = 1920.0 * 1080.0;

/// The size the march counts in for a window.
fn inner(window: [u32; 2]) -> [u32; 2] {
    let k = (INNER_PIXELS / (window[0] as f32 * window[1] as f32))
        .sqrt()
        .min(1.0);
    window.map(|v| ((v as f32 * k).round() as u32).max(1))
}

/// The march scale (a share of `inner`'s size, each side) the
/// game starts at (what desk's GTX 1060, the slowest machine we time,
/// holds at 60 fps from the first frame, the title's vista included), and
/// the range the engine's `gpu::Budget` moves it in (the budget's load is
/// the share of the march's pixels: the scale squared).
pub const START_SCALE: f32 = 0.26;
pub const MIN_SCALE: f32 = 0.26;
pub const MAX_SCALE: f32 = 1.0;
/// What a bench draws with: a fixed march scale (None: from the start
/// scale, adapting as the game does), shadow steps, detail, occlusion taps.
pub struct Quality {
    pub scale: Option<f32>,
    pub shadows: u32,
    pub lod: f32,
    pub ao: u32,
}

/// What fractal surf asks of the GPU: timestamps where it has them (the frame's
/// own GPU time picks the march scale).
pub fn options() -> gpu::Options {
    gpu::Options {
        label: "fractal surf",
        optional_features: wgpu::Features::TIMESTAMP_QUERY,
        ..gpu::Options::default()
    }
}

/// The shipped quality: shadow steps, detail (a cell this many window
/// pixels across) and occlusion taps.
pub const SHADOWS: u32 = 8;
pub const LOD: f32 = 3.0;
pub const AO: u32 = 3;

/// The regions the shader can see: TABLE x TABLE cells round the eye's (it
/// reads a point's cell and its neighbours, so the march sees cleanly
/// (TABLE / 2 - 1) cells out: farther than the fog's end). The shader is
/// given the same number (field::wgsl_consts).
const TABLE: i32 = 9;
const ENTRIES: usize = (TABLE * TABLE * 2) as usize;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    eye: [f32; 4],
    fwd: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    screen: [f32; 4],
    base: [f32; 4],
    sun: [f32; 4],
    sun_col: [f32; 4],
    zenith: [f32; 4],
    horizon: [f32; 4],
    /// The march's sub-pixel jitter this frame.
    jit: [f32; 4],
    regions: [[f32; 4]; ENTRIES],
}

/// At full load trace one ray per history pixel. The
/// budget changes only the active viewport, never the history or targets.
const FAR_LEAST: f32 = 1.0 / 1152.0; // Keep the floor of the former one-in-three grid.

fn far_grid(history: [u32; 2], load: f32) -> [u32; 2] {
    let scale = load.clamp(FAR_LEAST, 1.0).sqrt();
    history.map(|v| ((v as f32 * scale).round() as u32).max(1))
}

/// Frames between drawings of the sun's map.
const SHADOW_EVERY: u32 = 4;

/// Whether the sun's map is drawn this frame: every few frames (the sun
/// hardly moves and the map reaches 200 m round the eye), and at once from
/// a new origin, which the old map's view no longer means anything from.
fn shadow_due(frame: u32, drawn_from: Option<glam::DVec3>, origin: glam::DVec3) -> bool {
    frame.is_multiple_of(SHADOW_EVERY) || drawn_from != Some(origin)
}

/// The world's passes, begun on their thread if they are not yet (a free
/// function, so a caller holding other parts of the renderer can ask).
fn world_passes<'a>(
    world: &'a mut Option<work::Later<WorldPass>>,
    gpu: &Gpu,
    clip: Option<String>,
) -> &'a mut work::Later<WorldPass> {
    world.get_or_insert_with(|| {
        let device = gpu.device.clone();
        work::Later::new("world passes", move || WorldPass::new(&device, clip))
    })
}

/// A world's picture keeps one size, whatever its frames cost: a step of
/// the scale makes every target anew (a frame of 50 to 270 ms on desk, and
/// the far world's gathered picture lost). What a world costs is bounded by
/// its far march's share of a frame instead (`FarShare`); only the
/// player's FAST and SHARP move this.
fn world_scale(chosen: f32) -> f32 {
    chosen.clamp(0.5, MAX_SCALE)
}

/// The far march's load is its share of the full grid's rays. Every
/// frame samples the whole view, even when the budget is at its floor.
struct FarShare {
    budget: gpu::Budget,
    seeing: bool,
    room: f32,
}

impl FarShare {
    fn new(room: f32) -> Self {
        let mut budget = gpu::Budget::new(FAR_LEAST);
        budget.set_room(room);
        Self {
            budget,
            seeing: false,
            room,
        }
    }

    fn frame(
        &mut self,
        seeing: bool,
        initial: f32,
        load: impl FnOnce(&mut gpu::Budget) -> f32,
    ) -> f32 {
        if seeing != self.seeing {
            *self = Self::new(self.room);
            self.seeing = seeing;
            self.budget.set_load(initial);
        }
        if seeing {
            load(&mut self.budget)
        } else {
            FAR_LEAST
        }
    }

    fn set_room(&mut self, room: f32) {
        self.room = room;
        self.budget.set_room(room);
    }
}

/// A mote's light at its middle, at noon (night: four and a half times).
const MOTE_LIGHT: f32 = 0.5;

/// A region's light as the world's passes take it: hyper-surf's physical
/// light (lux, cd/m2) through its camera's exposure.
#[derive(Clone, Copy, Debug)]
pub struct WorldLight {
    /// Toward the sun.
    pub sun: Vec3,
    pub sun_col: Vec3,
    pub fill_col: Vec3,
    pub ambient: Vec3,
    pub zenith: Vec3,
    pub horizon: Vec3,
    /// The sky's light from below (the fog's colour, dimmed), and how
    /// strong the sky's light is on a surface (hyper-surf's environment
    /// map, 2,600 cd/m2, through the exposure).
    pub ground: Vec3,
    pub env: f32,
    /// The haze's colour: the sky's own horizon.
    pub haze: Vec3,
    /// Where the haze takes 95%, metres.
    pub fog_end: f32,
    pub saturation: f32,
    pub contrast: f32,
    /// The white balance: a matrix on linear colour.
    pub balance: glam::Mat3,
    /// The still sky, as read by `sky.wgsl`.
    pub sky: crate::skypass::SkyU,
}

/// The white balance of a grade's temperature and tint, as Bevy's colour
/// grading (which hyper-surf is drawn through) makes it: the white point
/// moved from D65 by them in CIE xy, the colour scaled in LMS to take that
/// point to white.
fn white_balance(temperature: f32, tint: f32) -> glam::Mat3 {
    use glam::{Mat3, vec3};
    let (x, y) = (0.31272 - temperature, 0.32903 + tint);
    let white = vec3(0.701_634, 1.158_56, -0.904_175)
        + (vec3(-0.051_461, 0.045_854, 0.953_127) + vec3(0.452_749, -0.296_122, -0.955_206) * x)
            / y;
    let rgb_to_lms = Mat3::from_cols(
        vec3(0.311_692, 0.090_513_8, 0.007_644_33),
        vec3(0.652_085, 0.901_341, 0.048_655_4),
        vec3(0.036_222_5, 0.008_144_78, 0.943_700),
    );
    let lms_to_rgb = Mat3::from_cols(
        vec3(4.063_05, -0.407_91, -0.011_881_2),
        vec3(-2.932_41, 1.404_37, -0.048_653_2),
        vec3(-0.130_646, 0.003_536_30, 1.060_534_4),
    );
    lms_to_rgb * Mat3::from_diagonal(vec3(0.975_538, 1.016_48, 1.084_75) / white) * rgb_to_lms
}

impl WorldLight {
    /// Let the surrounding brass, leaves, ice or violet rails colour the
    /// bounce, not the whole picture. The sky map stays still throughout.
    pub fn coastal(mut self, coast: world_cpu::Coast, inland: f32) -> Self {
        use world_cpu::Coast;
        let bounce = match coast {
            Coast::Lagoon => return self,
            Coast::Sunwheel => Vec3::new(1.48, 0.79, 0.54),
            Coast::Grove => Vec3::new(0.73, 1.29, 0.76),
            Coast::Rime => Vec3::new(0.69, 0.98, 1.52),
            Coast::Loom => Vec3::new(1.15, 0.72, 1.48),
        };
        let colour = Vec3::ONE.lerp(bounce, inland);
        self.fill_col *= colour;
        self.ground *= colour;
        self.ambient *= colour;
        self
    }

    pub fn of(look: &world_gen::explore::Look) -> WorldLight {
        let l = &look.light;
        let exposure = 1.0 / (1.2 * 2f32.powf(l.exposure_ev100));
        // The sun stands 10 to 60 degrees up, as hyper-surf holds it.
        let toward = -Vec3::from_array(l.sun_direction).normalize_or(Vec3::NEG_Y);
        let flat = Vec3::new(toward.x, 0.0, toward.z).normalize_or(Vec3::X);
        let up = toward
            .y
            .clamp(10f32.to_radians().sin(), 60f32.to_radians().sin());
        let sun = (flat * (1.0 - up * up).sqrt() + Vec3::Y * up).normalize();
        let fill = Vec3::from_array(l.fill_color) * l.fill_illuminance * exposure;
        WorldLight {
            sun,
            sun_col: Vec3::from_array(l.sun_color) * l.sun_illuminance * exposure,
            fill_col: fill,
            ambient: Vec3::from_array(l.ambient_color) * l.ambient_brightness * exposure
                + fill / std::f32::consts::TAU,
            // The sky's light and the haze are the fractal sky's own
            // colours (made from the region's palette), as hyper-surf's
            // environment map is: each world is flooded in its own hue.
            zenith: Vec3::from_array(look.sky.zenith()),
            horizon: Vec3::from_array(look.sky.horizon),
            ground: Vec3::new(l.fog_color[0], l.fog_color[1], l.fog_color[2]) * 0.6,
            // (A face gathers the sky over half the directions it faces,
            // the dark ground among them: about six tenths of the sky's
            // own brightness.)
            env: 2_600.0 * exposure * 0.6,
            haze: Vec3::from_array(look.sky.horizon),
            fog_end: l.fog_end.clamp(4_000.0, 20_000.0),
            saturation: look.grade.saturation,
            contrast: look.grade.contrast,
            balance: white_balance(look.grade.temperature, look.grade.tint),
            sky: {
                let p = &look.sky.palette;
                // The sun's glow, its own hue at the sky's brightness:
                // never brighter than the folds.
                let c = Vec3::from_array(l.sun_color);
                let c = c / c.max_element().max(1e-3)
                    * (Vec3::from_array(look.sky.horizon).max_element() * 1.6 + 0.05);
                [
                    Vec3::from_array(p.a).extend(look.sky.glow).to_array(),
                    Vec3::from_array(p.b)
                        .extend(look.sky.fractal.code())
                        .to_array(),
                    Vec3::from_array(p.c).extend(0.0).to_array(),
                    Vec3::from_array(p.d).extend(0.0).to_array(),
                    Vec3::from_array(look.sky.horizon).extend(0.0).to_array(),
                    sun.extend(0.0).to_array(),
                    c.extend(0.0).to_array(),
                    look.sky.shape,
                ]
            },
        }
    }
}

/// What the world's march asks of the camera and the light (`world.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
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
    chart: [f32; 4],
    jit: [f32; 4],
    light: [[f32; 4]; 4],
    /// Active far grid, backdrop mode and view aspect (`air.wgsl`).
    far: [f32; 4],
    waves: [[f32; 4]; 2],
}

/// The world's passes: the march pipelines (specialized per visited kit,
/// plus a lazy full-atlas fallback), the chunks, and the buffers of the
/// view last seen.
struct WorldPass {
    clip: Option<String>,
    marches: std::collections::HashMap<Option<BiomeKit>, wgpu::RenderPipeline>,
    /// Whether the sun's map is drawn this frame, the view it was last
    /// drawn from, and the origin that view counts from.
    shadow_now: bool,
    shadow_view: Option<[[f32; 4]; 4]>,
    shadow_from: Option<glam::DVec3>,
    ubuf: wgpu::Buffer,
    /// The camera alone (the chunks' group 0).
    cam_bind: wgpu::BindGroup,
    /// The camera and the chunks' cover (the march's group 0), made anew
    /// with the targets.
    march_bgl: wgpu::BindGroupLayout,
    march_bind: Option<wgpu::BindGroup>,
    /// The sky, and its fill over each of the two histories (made anew
    /// with the targets).
    sky: crate::skypass::SkyPass,
    sky_over: Option<[wgpu::BindGroup; 2]>,
    layout: wgpu::BindGroupLayout,
    held: Option<Held>,
    chunks: crate::chunkpass::Chunks,
    lights_scratch: Vec<f32>,
}

/// A view's words on the GPU.
struct Held {
    view: Arc<WorldView>,
    chart: [f32; 4],
    uniform: wgpu::Buffer,
    columns: wgpu::Buffer,
    heads: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

impl WorldPass {
    fn new(device: &wgpu::Device, clip: Option<String>) -> WorldPass {
        let storage = |binding| wgpu::BindGroupLayoutEntry {
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            ..gpu::post::uniform(binding)
        };
        let camera = gpu::post::uniform_in(0, wgpu::ShaderStages::VERTEX_FRAGMENT);
        let cam_bgl = gpu::post::layout(device, "world camera", &[camera]);
        let march_bgl = gpu::post::layout(device, "world march", &[camera, gpu::post::picture(1, true)]);
        let layout = gpu::post::layout(device, "world", &[gpu::post::uniform(0), storage(1), storage(2), storage(3)]);
        let size = std::mem::size_of::<WorldU>() as u64;
        let ubuf = gpu::post::uniform_buffer(device, "world camera", size);
        let cam_bind = gpu::post::bind(
            device,
            "world camera",
            &cam_bgl,
            &[ubuf.as_entire_binding()],
        );
        let chunks = crate::chunkpass::Chunks::new(device, &cam_bgl, &chunk_shader_clipped(clip.as_deref()), HDR);
        let sky = crate::skypass::SkyPass::new(
            device,
            &cam_bgl,
            &format!(
                "{}{}{}",
                depth_const(),
                include_str!("air.wgsl"),
                include_str!("skyfill.wgsl")
            ),
            HDR,
        );
        WorldPass {
            clip,
            shadow_now: true,
            shadow_view: None,
            shadow_from: None,
            marches: std::collections::HashMap::new(),
            ubuf,
            cam_bind,
            march_bgl,
            march_bind: None,
            sky,
            sky_over: None,
            layout,
            held: None,
            chunks,
            lights_scratch: Vec::new(),
        }
    }

    fn prepare_march(&mut self, device: &wgpu::Device, kit: Option<BiomeKit>) {
        self.marches.entry(kit).or_insert_with(|| {
            let label = kit.map_or("fractal surf world march", |k| k.def().name);
            let module = gpu::wgsl::module(device, label, &[&world_shader_with(kit, self.clip.as_deref())]);
            fullscreen(
                device,
                label,
                &module,
                &[&self.march_bgl, &self.layout],
                HDR,
                None,
            )
        });
    }

    /// Puts `view`'s words on the GPU: all of them for a new table, only
    /// what an origin's move changes where the regions are the ones held.
    fn see(&mut self, gpu: &Gpu, view: &Arc<WorldView>) {
        if let Some(h) = &mut self.held {
            if Arc::ptr_eq(&h.view, view) {
                return;
            }
            if h.view
                .holds(view.seed, view.chosen, view.origin, view.table)
            {
                let q = &gpu.queue;
                q.write_buffer(&h.uniform, 0, bytemuck::cast_slice(&view.uniform));
                q.write_buffer(&h.columns, 0, bytemuck::cast_slice(&view.columns));
                q.write_buffer(&h.heads, 0, bytemuck::cast_slice(&view.heads));
                h.chart = world_cpu::atlas_chart(view).unwrap_or_default().to_array();
                h.view = view.clone();
                return;
            }
        }
        let make = |label: &str, words: &[u32], usage| {
            gpu::post::buffer_init(
                &gpu.device,
                label,
                bytemuck::cast_slice(words),
                usage | wgpu::BufferUsages::COPY_DST,
            )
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
            &[&uniform, &records, &columns, &heads].map(wgpu::Buffer::as_entire_binding),
        );
        self.held = Some(Held {
            view: view.clone(),
            chart: world_cpu::atlas_chart(view).unwrap_or_default().to_array(),
            uniform,
            columns,
            heads,
            bind,
        });
    }
}

pub struct View {
    /// Where it is seen from (metres from the view's origin).
    pub eye: view::Eye,
    /// Horizontal field of view, degrees.
    pub fov: f32,
    pub pulse: f32,
    pub time: f32,
    pub look: crate::look::Look,
}

impl View {
    /// What every pass is drawn from: the eye's place and its axes (the
    /// eye's own, `view::Eye`), the tangent of half the view across, on a
    /// picture `aspect` wide over tall (the sun overhead until the light
    /// that draws it is known).
    pub fn sight(&self, aspect: f32) -> crate::chunkpass::Sight {
        crate::chunkpass::Sight {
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

/// The old field's region table round the eye (metres), and its first
/// cell.
fn table(eye: Vec3) -> ([i32; 2], [[f32; 4]; ENTRIES]) {
    let eye = crate::body::units(eye);
    let cx = (eye.x / REGION).floor() as i32 - TABLE / 2;
    let cz = (eye.z / REGION).floor() as i32 - TABLE / 2;
    let mut t = [[0.0; 4]; ENTRIES];
    for iz in 0..TABLE {
        for ix in 0..TABLE {
            let r = field::region(cx + ix, cz + iz);
            let k = ((ix + iz * TABLE) * 2) as usize;
            if let Some(a) = t.get_mut(k) {
                *a = [r.centre.x, r.centre.y, r.kind as f32, r.size];
            }
            if let Some(b) = t.get_mut(k + 1) {
                *b = [r.turn, r.tilt, r.hue, r.day];
            }
        }
    }
    ([cx, cz], t)
}

/// Everything sized to the window and the march: the march's target, the
/// two history pictures (ping-pong) and the bind groups that read them.
struct Targets {
    history: [u32; 2],
    world: bool,
    window: [u32; 2],
    /// What the march counts in: the window's size, at most INNER_PIXELS.
    inner: [u32; 2],
    march: [u32; 2],
    low: wgpu::TextureView,
    hist: [wgpu::TextureView; 2],
    distance: [wgpu::TextureView; 2],
    /// Resolve reading history `i`, writing `1 - i`.
    resolve: [wgpu::BindGroup; 2],
    /// The finish reading history `i`.
    post: [wgpu::BindGroup; 2],
    /// The far world's march and the resolve reading it.
    far: wgpu::TextureView,
    resolve_far: [wgpu::BindGroup; 2],
    /// The world's: how far the chunks' surface is at each march pixel,
    /// and the scene the far world and the chunks are composed in.
    cover: wgpu::TextureView,
    cover_depth: wgpu::TextureView,
    scene: wgpu::TextureView,
    scene_depth: wgpu::TextureView,
    post_scene: wgpu::BindGroup,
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
}

pub struct Renderer {
    pipeline: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    bind: wgpu::BindGroup,
    size: [u32; 2],
    resolve: wgpu::RenderPipeline,
    resolve_bgl: wgpu::BindGroupLayout,
    resolve_ubuf: wgpu::Buffer,
    blit: wgpu::RenderPipeline,
    blit_bgl: wgpu::BindGroupLayout,
    blit_ubuf: wgpu::Buffer,
    encoded: bool,
    sampler: wgpu::Sampler,
    /// Optional WGSL `clip_sdf(p)` snippet for scenes that cut the world.
    clip: Option<String>,
    /// The world's passes, made on a thread of their own the first time
    /// they are wanted (their shaders take seconds the first time a machine
    /// sees them; the menu goes on drawing meanwhile).
    world: Option<work::Later<WorldPass>>,
    /// The world seen, if one is (else the old field is drawn).
    pub seen: Option<Arc<WorldView>>,
    /// The light it is seen in.
    pub light: Option<WorldLight>,
    /// Nothing is drawn where no world is seen (a world is being woven).
    pub blank: bool,
    /// Its creatures, as last simulated (`life.rs`).
    pub creatures: Option<Arc<crate::life::Shot>>,
    /// Whether the far world is marched and the chunks drawn (each off to
    /// time the other: FRACTAL_SURF_NO_FAR, FRACTAL_SURF_NO_CHUNKS).
    far: bool,
    near: bool,
    /// Practice ramps end at the sky. Fractal courses continue as a
    /// raymarch of the same field past the mesh.
    pub open_sky: bool,
    pub waves: [[f32; 4]; 2],
    targets: Option<Targets>,
    /// Which history holds the last frame.
    flip: usize,
    prev: Option<Cam>,
    frame: u32,
    /// The march's resolution as a share of the window's (0.3-1).
    pub scale: f32,
    /// Steps of the march toward the sun for shadows (0: none).
    pub shadows: u32,
    /// The field is asked at this many pixels' footprint (level of detail).
    pub lod: f32,
    /// Occlusion taps.
    pub ao: u32,
    /// The GPU's own clock for each frame (None without timestamps).
    clock: gpu::FrameClock,
    /// The clock's readings taken.
    read: u64,
    /// When the frame being drawn began, and the time it has (`adapt`).
    when: Option<(std::time::Instant, std::time::Duration)>,
    far_share: FarShare,
    /// The march's scale while a world is seen (FAST and SHARP move it).
    pub world_scale: f32,
    budget: gpu::Budget,
    /// The share of a frame the GPU may take (the sheet's FAST asks for
    /// less, a softer picture; SHARP for more).
    room: f32,
}

pub fn fullscreen(
    device: &wgpu::Device,
    label: &str,
    module: &wgpu::ShaderModule,
    bgls: &[&wgpu::BindGroupLayout],
    format: wgpu::TextureFormat,
    depth: Option<wgpu::DepthStencilState>,
) -> wgpu::RenderPipeline {
    fullscreen_into(device, label, module, bgls, &[Some(format.into())], depth)
}

fn fullscreen_into(
    device: &wgpu::Device,
    label: &str,
    module: &wgpu::ShaderModule,
    bgls: &[&wgpu::BindGroupLayout],
    targets: &[Option<wgpu::ColorTargetState>],
    depth: Option<wgpu::DepthStencilState>,
) -> wgpu::RenderPipeline {
    let groups: Vec<Option<&wgpu::BindGroupLayout>> = bgls.iter().map(|b| Some(*b)).collect();
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: depth,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// A pass into `target`, timed under `label` by the GPU's clock: the
/// picture cleared to `clear` or kept and drawn over, and with `depth` a
/// depth buffer, cleared (nearer is greater: `chunkpass::depth`).
pub fn pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    clock: &mut gpu::FrameClock,
    label: &'static str,
    target: &wgpu::TextureView,
    clear: Option<wgpu::Color>,
    depth: Option<&wgpu::TextureView>,
) -> wgpu::RenderPass<'a> {
    clock.render_pass(
        encoder,
        label,
        &wgpu::RenderPassDescriptor {
            color_attachments: &[Some(gpu::post::color(target, clear))],
            depth_stencil_attachment: depth.map(gpu::depth::cleared),
            ..Default::default()
        },
    )
}

impl Renderer {
    /// Puts a built chunk on the GPU (its mesh from its corner, metres).
    pub fn chunk_put(
        &mut self,
        gpu: &Gpu,
        key: world_gen::explore::ChunkKey,
        corner: glam::DVec3,
        mesh: &world_gen::art::ColoredMesh,
        family: world_gen::art::MaterialFamily,
    ) {
        use world_gen::art::MaterialFamily as F;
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
        if let Some(w) = self.world_made(gpu) {
            w.chunks.put(gpu, key, corner, mesh, code);
        }
    }

    /// Install a custom WGSL `clip_sdf(p)` cut before building world passes.
    pub fn set_clip(&mut self, clip: String) {
        self.clip = Some(clip);
        self.world = None;
    }

    /// The world's passes, begun on their thread if they are not yet.
    fn world_passes(&mut self, gpu: &Gpu) -> &mut work::Later<WorldPass> {
        world_passes(&mut self.world, gpu, self.clip.clone())
    }

    /// Whether the world's passes are made (never waits).
    pub fn world_ready(&mut self, gpu: &Gpu) -> bool {
        self.world_passes(gpu).get().is_some()
    }

    /// The world's passes, waited for (a picture that must have them).
    fn world_made(&mut self, gpu: &Gpu) -> Option<&mut WorldPass> {
        self.world_passes(gpu).wait()
    }

    /// Forgets every chunk (another world's are coming).
    pub fn chunks_clear(&mut self) {
        self.creatures = None;
        self.prev = None;
        // A new world starts with a fresh far budget.
        self.far_share = FarShare::new(self.room);
        if let Some(w) = self.world.as_mut().and_then(work::Later::get) {
            w.chunks.clear();
            // A landscape can change under the same --seed and table
            // coordinates. Discard its region records.
            w.held = None;
            w.shadow_from = None;
        }
    }

    pub fn chunk_remove(&mut self, key: world_gen::explore::ChunkKey) {
        if let Some(w) = self.world.as_mut().and_then(work::Later::get) {
            w.chunks.remove(key);
        }
    }

    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, size: [u32; 2]) -> Renderer {
        let device = &gpu.device;
        let uniform = |binding| gpu::post::uniform_in(binding, wgpu::ShaderStages::VERTEX_FRAGMENT);
        let (texture, sampler_entry) = (|b| gpu::post::picture(b, true), gpu::post::sampler);
        let module = |label: &str, src: &str| gpu::wgsl::module(device, label, &[src]);
        let buffer = |label: &str, size: u64| gpu::post::uniform_buffer(device, label, size);
        let bgl = gpu::post::layout(device, "march", &[uniform(0)]);
        let ubuf = buffer("march", std::mem::size_of::<Uniform>() as u64);
        let bind = gpu::post::bind(device, "march", &bgl, &[ubuf.as_entire_binding()]);
        let pipeline = fullscreen(
            device,
            "fractal surf march",
            &module("march", &shader()),
            &[&bgl],
            HDR,
            None,
        );
        let resolve_bgl = gpu::post::layout(device, "resolve", &[
                uniform(0),
                texture(1),
                texture(2),
                sampler_entry(3),
                texture(4),
            ]);
        let resolve = fullscreen_into(
            device,
            "fractal surf resolve",
            &module("resolve", &resolve_shader()),
            &[&resolve_bgl],
            &[Some(HDR.into()), Some(wgpu::TextureFormat::R16Float.into())],
            None,
        );
        let resolve_ubuf = buffer("resolve", std::mem::size_of::<ResolveU>() as u64);
        let blit_bgl = gpu::post::layout(device, "finish", &[uniform(0), texture(1), sampler_entry(2)]);
        let blit = fullscreen(
            device,
            "fractal surf finish",
            &module("finish", POST),
            &[&blit_bgl],
            format,
            None,
        );
        let blit_ubuf = buffer("finish", 80);
        let sampler = gpu::post::sampler_linear(device, "linear");
        Renderer {
            pipeline,
            ubuf,
            bind,
            size,
            resolve,
            resolve_bgl,
            resolve_ubuf,
            blit,
            blit_bgl,
            blit_ubuf,
            encoded: !format.is_srgb(),
            sampler,
            clip: None,
            world: None,
            seen: None,
            creatures: None,
            blank: false,
            light: None,
            far: std::env::var_os("FRACTAL_SURF_NO_FAR").is_none(),
            open_sky: false,
            waves: [[0.; 4]; 2],
            near: std::env::var_os("FRACTAL_SURF_NO_CHUNKS").is_none(),
            targets: None,
            flip: 0,
            prev: None,
            frame: 0,
            scale: START_SCALE,
            shadows: SHADOWS,
            lod: LOD,
            ao: AO,
            clock: gpu::FrameClock::new(&gpu.device, &gpu.queue),
            read: 0,
            when: None,
            far_share: FarShare::new(0.8),

            world_scale: MAX_SCALE,
            budget: gpu::Budget::new(MIN_SCALE * MIN_SCALE),
            room: 0.8,
        }
    }

    pub fn resize(&mut self, _gpu: &Gpu, size: [u32; 2]) {
        self.size = size;
    }

    /// Forget the last frame (a cut: a teleport, the title).
    pub fn cut(&mut self) {
        self.prev = None;
    }

    fn targets(&mut self, gpu: &Gpu) {
        let window = self.size.map(|v| v.max(1));
        let inner = inner(window);
        let march =
            inner.map(|v| ((v as f32 * self.scale.clamp(MIN_SCALE, 1.0)).round() as u32).max(1));
        // The planets own most of the screen beyond mesh range. Keep a
        // full history of their fine coastlines even at low ray budgets.
        let world = self.seen.is_some();
        let kept = match self.seen.as_deref() {
            Some(view) if view.chosen.kit == Some(BiomeKit::Planets) => march,
            Some(_) => march.map(|v| v.div_ceil(2)),
            None => window,
        };
        if self.targets.as_ref().is_some_and(|t| {
            t.window == window && t.march == march && t.world == world && t.history == kept
        }) {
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
        let low = tex("march", march, HDR);
        let hist = [tex("history 0", kept, HDR), tex("history 1", kept, HDR)];
        let distance =
            ["distance 0", "distance 1"].map(|name| tex(name, kept, wgpu::TextureFormat::R16Float));
        let depth = crate::chunkpass::DEPTH_FORMAT;
        let cover = tex("cover", march, HDR);
        let cover_depth = tex("cover depth", march, depth);
        let scene = tex("scene", window, HDR);
        let scene_depth = tex("scene depth", window, depth);
        let resolve_bind =
            |low: &wgpu::TextureView, prev: &wgpu::TextureView, z: &wgpu::TextureView| {
                gpu::post::bind(
                    &gpu.device,
                    "resolve",
                    &self.resolve_bgl,
                    &[
                        self.resolve_ubuf.as_entire_binding(),
                        wgpu::BindingResource::TextureView(low),
                        wgpu::BindingResource::TextureView(prev),
                        wgpu::BindingResource::Sampler(&self.sampler),
                        wgpu::BindingResource::TextureView(z),
                    ],
                )
            };
        let post_bind = |src: &wgpu::TextureView| {
            gpu::post::bind(
                &gpu.device,
                "finish",
                &self.blit_bgl,
                &[
                    self.blit_ubuf.as_entire_binding(),
                    wgpu::BindingResource::TextureView(src),
                    wgpu::BindingResource::Sampler(&self.sampler),
                ],
            )
        };
        let resolve = [
            resolve_bind(&low, &hist[0], &distance[0]),
            resolve_bind(&low, &hist[1], &distance[1]),
        ];
        let far = tex("far", far_grid(kept, 1.0), HDR);
        let resolve_far = [
            resolve_bind(&far, &hist[0], &distance[0]),
            resolve_bind(&far, &hist[1], &distance[1]),
        ];
        let post = [post_bind(&hist[0]), post_bind(&hist[1])];
        let post_scene = post_bind(&scene);
        self.targets = Some(Targets {
            history: kept,
            world,
            window,
            inner,
            march,
            low,
            hist,
            distance,
            resolve,
            post,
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
        self.draw_inner(gpu, encoder, Some(target), v);
    }

    /// Draw the world into its internal HDR scene texture (with `t * DEPTH`
    /// in alpha) and return that view so a caller can run its own finish pass.
    pub fn draw_scene(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        v: &View,
    ) -> Option<&wgpu::TextureView> {
        self.draw_inner(gpu, encoder, None, v);
        self.targets.as_ref().map(|t| &t.scene)
    }

    fn draw_inner(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: Option<&wgpu::TextureView>,
        v: &View,
    ) {
        // Set the picture size before asking for this frame's ray budget.
        let backdrop = self.seen.is_some() && (!self.far || (self.open_sky && self.near));
        if self.seen.is_some() {
            self.scale = world_scale(self.world_scale);
        }
        self.targets(gpu);
        let Some(t) = &self.targets else { return };
        // A chosen fractal asks only its own field. Start with the same
        // ray budget on small and large displays. The
        // survey map starts at the floor: its fields can cost much more.
        let march_kit = self.seen.as_deref().and_then(|view| view.chosen.kit);
        let initial = if !backdrop
            && !self.far_share.seeing
            && march_kit.is_some_and(world_gen::content::BiomeKit::is_fractal)
        {
            let [x, y] = far_grid(t.history, 1.0);
            // Two overlapping fields per step on the planets. Start with
            // fewer rays, not a smaller history; the live budget takes over.
            let rays = if march_kit == Some(BiomeKit::Planets) {
                160.0 * 90.0
            } else {
                240.0 * 135.0
            };
            (rays / (x as f32 * y as f32)).min(1.0)
        } else {
            FAR_LEAST
        };
        let (clock, when) = (&self.clock, self.when);
        let load = self
            .far_share
            .frame(t.world && !backdrop, initial, |b| match when {
                Some((now, period)) => b.frame(clock, now, period),
                None => b.load(),
            });
        if t.world && !backdrop {
            crate::prof::add("n:far load", f64::from(load));
        }
        // A jump (a teleport, the title to play) is a cut: no history.
        if self
            .prev
            .is_some_and(|p| (Vec3::new(p.eye[0], p.eye[1], p.eye[2]) - v.eye.pos).length() > 38.0)
        {
            self.prev = None;
        }
        let [w, h] = t.march.map(|x| x as f32);
        let sight = v.sight(w / h);
        let (eye, fwd, right, up, th) = (sight.eye, sight.fwd, sight.right, sight.up, sight.tan);
        // Halton (2, 3) jitter inside a march pixel.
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
        // The GPU's clock starts before the frame's first pass.
        self.clock.begin(&gpu.device, encoder);
        if self.clock.readings() != self.read {
            self.read = self.clock.readings();
            crate::prof::gpu(&self.clock);
        }
        let k = self.frame % 16 + 1;
        let jit = if t.world && self.prev.is_none() {
            [0.0; 2]
        } else {
            [halton(k, 2) - 0.5, halton(k, 3) - 0.5]
        };
        let [fw, fh] = far_grid(t.history, load).map(|x| x as f32);
        // The world's march, where a world is seen: its buffers follow the
        // view, its uniform the camera.
        if let Some(seen) = self.seen.clone() {
            // (A world seen has its passes: the game waits for them, and a
            // picture of a world wants them.)
            let Some(world) = world_passes(&mut self.world, gpu, self.clip.clone()).wait() else {
                return;
            };
            world.see(gpu, &seen);
            if !backdrop {
                world.prepare_march(&gpu.device, march_kit);
            }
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
                sky: Default::default(),
            });
            let fill = Vec3::new(-0.45 * l.sun.x, 1.0, -0.45 * l.sun.z).normalize_or(Vec3::Y);
            // Chunks stand everywhere within their view: the march starts
            // a little short of where they end.
            let start = world_gen::explore::chunks::VIEW as f32 * 0.85;
            // The sun's map is drawn every few frames, and read with the
            // view it was drawn from until the next.
            world.shadow_now = shadow_due(self.frame, world.shadow_from, seen.origin);
            let light = if let (false, Some(held)) = (world.shadow_now, world.shadow_view) {
                held
            } else {
                let drawn = {
                    // The sun's view of the chunks round the eye, its
                    // middle held to whole texels so the map doesn't swim.
                    let reach = crate::chunkpass::SHADOW_REACH;
                    let side = l.sun.cross(Vec3::Y).normalize_or(Vec3::X);
                    let upward = side.cross(l.sun);
                    let texel = reach / 1024.0;
                    let snap = |a: f32| (a / texel).floor() * texel;
                    let middle = side * snap(eye.dot(side))
                        + upward * snap(eye.dot(upward))
                        + l.sun * eye.dot(l.sun);
                    let view = glam::camera::rh::view::look_to_mat4(
                        middle + l.sun * 600.0,
                        -l.sun,
                        upward,
                    );
                    let proj = glam::camera::rh::proj::directx::orthographic(
                        -reach, reach, -reach, reach, 0.0, 1200.0,
                    );
                    (proj * view).to_cols_array_2d()
                };
                world.shadow_view = Some(drawn);
                world.shadow_from = Some(seen.origin);
                drawn
            };
            // Leave every surface the claw can reach sharp. Dissolve the
            // outermost tiers of the mesh into the horizon beyond it.
            let fog = if backdrop {
                world_gen::explore::chunks::VIEW as f32
            } else {
                l.fog_end
            };
            let max_step = if march_kit.is_some_and(world_gen::content::BiomeKit::is_fractal) {
                1600.0
            } else {
                400.0
            };
            let wu = WorldU {
                waves: self.waves,
                eye: eye.extend(th).to_array(),
                fwd: fwd.extend(0.0).to_array(),
                right: right.extend(0.0).to_array(),
                up: up.extend(0.0).to_array(),
                screen: [w, h, v.time, v.pulse],
                air: [
                    3.0f32.sqrt() / fog,
                    l.fog_end * FAR,
                    world_gen::explore::chunks::VIEW as f32,
                    max_step,
                ],
                sun: l.sun.extend(v.look.glow).to_array(),
                sun_col: l.sun_col.extend(0.0).to_array(),
                fill: fill.extend(0.0).to_array(),
                fill_col: l.fill_col.extend(0.0).to_array(),
                ambient: l
                    .ambient
                    .extend(f32::from(u8::from(march_kit == Some(BiomeKit::Planets))))
                    .to_array(),
                zenith: l.zenith.extend(l.env).to_array(),
                horizon: l.horizon.extend(0.0).to_array(),
                ground: l.ground.extend(0.0).to_array(),
                // (w of the haze and of the origin: the window's height
                // and width, for the pass that composes at its size.)
                haze: l.haze.extend(t.window[1] as f32).to_array(),
                origin: seen
                    .origin
                    .rem_euclid(glam::DVec3::splat(8192.0))
                    .as_vec3()
                    .extend(t.window[0] as f32)
                    .to_array(),
                chart: world.held.as_ref().map_or([0.; 4], |h| h.chart),
                jit: [jit[0], jit[1], t.inner[0] as f32, start],
                light,
                far: [fw, f32::from(u8::from(backdrop)), fh, w / h],
            };
            gpu.queue
                .write_buffer(&world.ubuf, 0, bytemuck::bytes_of(&wu));
            world.chunks.place(
                gpu,
                seen.origin,
                &crate::chunkpass::Sight {
                    sun: l.sun,
                    ..sight
                },
            );
            // The swarms' lights, each carried on from where the
            // simulation last had it.
            if let Some(shot) = &self.creatures {
                let age = shot.when.elapsed().as_secs_f32().min(0.25);
                world.lights_scratch.clear();
                for g in shot.groups.iter().filter(|g| g.kind == 0) {
                    let home = (g.home - seen.origin).as_vec3();
                    let n = &g.nature;
                    let bright = g.presence * MOTE_LIGHT * (1.0 + 3.5 * n.glow);
                    let [a, b] = n.colours.map(Vec3::from);
                    for m in shot.lights.iter().skip(g.first).take(g.count) {
                        let at = home + m.at + m.vel * age;
                        let twinkle = 0.65
                            + 0.35
                                * (std::f32::consts::TAU
                                    * (m.phase * 7.0 + v.time * (0.3 + m.phase)))
                                    .sin();
                        let c = a.lerp(b, m.phase) * (bright * twinkle);
                        world.lights_scratch.extend_from_slice(&[
                            at.x,
                            at.y,
                            at.z,
                            n.size / 12.0,
                            c.x,
                            c.y,
                            c.z,
                            m.phase,
                        ]);
                    }
                }
                world.chunks.lights(gpu, &world.lights_scratch);
            }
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
        }
        let ([bx, bz], regions) = table(eye);
        let l = &v.look;
        let u = Uniform {
            eye: eye.extend(th).to_array(),
            fwd: fwd.extend(self.shadows as f32).to_array(),
            right: right.extend(self.lod).to_array(),
            up: up.extend(self.ao as f32).to_array(),
            screen: [w, h, v.time, v.pulse],
            base: [bx as f32, bz as f32, l.hue, l.fog],
            sun: l.sun.extend(l.glow).to_array(),
            sun_col: l.sun_col.extend(0.0).to_array(),
            zenith: l.zenith.extend(0.0).to_array(),
            horizon: l.horizon.extend(0.0).to_array(),
            jit: [jit[0], jit[1], t.inner[0] as f32, 0.0],
            regions,
        };
        gpu.queue
            .write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&u));
        let cam = Cam {
            eye: u.eye,
            fwd: fwd.extend(th).to_array(),
            right: u.right,
            up: u.up,
        };
        let full = t.window.map(|x| x as f32);
        let r = ResolveU {
            cur: cam,
            prev: self.prev.unwrap_or(cam),
            size: if t.world {
                let [rw, rh] = t.history.map(|x| x as f32);
                [rw, rh, fw, fh]
            } else {
                [full[0], full[1], w, h]
            },
            misc: [
                if t.world { w / h } else { -1.0 },
                if self.prev.is_some() { 1.0 } else { 0.0 },
                jit[0],
                jit[1],
            ],
        };
        gpu.queue
            .write_buffer(&self.resolve_ubuf, 0, bytemuck::bytes_of(&r));
        self.prev = (!backdrop).then_some(cam);
        let encoded = if self.encoded { 1.0 } else { 0.0 };
        let post = match self.light.filter(|_| self.seen.is_some()) {
            Some(g) => {
                let b = g.balance.to_cols_array_2d();
                [
                    [full[0], full[1], 0.0, 0.0],
                    [1.0, g.saturation, g.contrast, 0.0],
                    // w: no sharpening (the near world is triangles at
                    // the window's own size already).
                    [b[0][0], b[0][1], b[0][2], 1.0],
                    [b[1][0], b[1][1], b[1][2], encoded],
                    [b[2][0], b[2][1], b[2][2], f32::from(u8::from(backdrop))],
                ]
            }
            None => [
                [full[0], full[1], 0.0, 0.0],
                [l.exposure, l.saturation, l.contrast, l.warmth],
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, encoded],
                [0.0, 0.0, 1.0, 0.0],
            ],
        };
        gpu.queue
            .write_buffer(&self.blit_ubuf, 0, bytemuck::bytes_of(&post));
        let (old, new) = (self.flip, 1 - self.flip);
        self.flip = new;
        // The world seen, with everything its passes need.
        let world = self
            .world
            .as_mut()
            .and_then(work::Later::get)
            .map(|w| &*w)
            .filter(|_| self.seen.is_some())
            .and_then(|w| Some((w, w.held.as_ref()?, w.march_bind.as_ref()?)));
        let chunks = self.near;
        if let Some((w, _, _)) = world {
            if !backdrop {
                // How far the chunks' surface is, at the march's size.
                let (clear, depth) = (Some(wgpu::Color::TRANSPARENT), Some(&t.cover_depth));
                let mut p = pass(encoder, &mut self.clock, "cover", &t.cover, clear, depth);
                p.set_bind_group(0, &w.cam_bind, &[]);
                if chunks {
                    w.chunks.draw(&mut p, crate::chunkpass::Draw::Cover);
                }
            }
            // The sun's shadow map, when its turn comes.
            if w.shadow_now {
                let mut p = self.clock.render_pass(
                    encoder,
                    "shadow",
                    &wgpu::RenderPassDescriptor {
                        label: Some("shadow"),
                        color_attachments: &[],
                        depth_stencil_attachment: Some(gpu::depth::cleared_to(
                            &w.chunks.shadow_view,
                            1.0,
                        )),
                        ..Default::default()
                    },
                );
                p.set_bind_group(0, &w.cam_bind, &[]);
                if chunks {
                    w.chunks.draw(&mut p, crate::chunkpass::Draw::Shadow);
                }
            }
        }
        if !backdrop {
            let into = if world.is_some() { &t.far } else { &t.low };
            let mut p = pass(
                encoder,
                &mut self.clock,
                "march",
                into,
                Some(wgpu::Color::TRANSPARENT),
                None,
            );
            match world {
                Some((w, held, march_bind)) => {
                    if let Some(pipe) = w.marches.get(&march_kit) {
                        p.set_viewport(0.0, 0.0, fw, fh, 0.0, 1.0);
                        p.set_pipeline(pipe);
                        p.set_bind_group(0, march_bind, &[]);
                        p.set_bind_group(1, &held.bind, &[]);
                        p.draw(0..3, 0..1);
                    }
                }
                None => {
                    p.set_pipeline(&self.pipeline);
                    p.set_bind_group(0, &self.bind, &[]);
                    // While a world is being woven nothing is behind the menu's
                    // words: the pass is left cleared.
                    if !self.blank {
                        p.draw(0..3, 0..1);
                    }
                }
            }
        }
        let resolving = if backdrop {
            None
        } else if world.is_some() {
            t.resolve_far.get(old)
        } else {
            t.resolve.get(old)
        };
        if let (Some(hist), Some(z), Some(bind)) = (t.hist.get(new), t.distance.get(new), resolving)
        {
            let mut p = self.clock.render_pass(
                encoder,
                "resolve",
                &wgpu::RenderPassDescriptor {
                    color_attachments: &[
                        Some(gpu::post::color(hist, BLACK)),
                        Some(gpu::post::color(z, BLACK)),
                    ],
                    ..Default::default()
                },
            );
            p.set_pipeline(&self.resolve);
            p.set_bind_group(0, bind, &[]);
            p.draw(0..3, 0..1);
        }
        // The scene: the far world as resolved, the chunks drawn over it.
        if let Some((w, _, _)) = world {
            // The chunks, then behind them (wherever they left the view
            // open) the far world as resolved and the sky where it met
            // nothing, composed at the window's size; the motes over all.
            let (clear, depth) = (Some(wgpu::Color::TRANSPARENT), Some(&t.scene_depth));
            let mut p = pass(encoder, &mut self.clock, "chunks", &t.scene, clear, depth);
            p.set_bind_group(0, &w.cam_bind, &[]);
            if chunks {
                w.chunks.draw(&mut p, crate::chunkpass::Draw::Lit);
            }
            if let Some(over) = w.sky_over.as_ref().and_then(|o| o.get(new)) {
                w.sky.show(&mut p, over);
            }
            p.set_bind_group(0, &w.cam_bind, &[]);
            w.chunks.draw_motes(&mut p);
        }
        let finish = if world.is_some() {
            Some(&t.post_scene)
        } else {
            t.post.get(new)
        };
        if let (Some(target), Some(bind)) = (target, finish) {
            let mut p = pass(encoder, &mut self.clock, "finish", target, BLACK, None);
            p.set_pipeline(&self.blit);
            p.set_bind_group(0, bind, &[]);
            p.draw(0..3, 0..1);
        }
    }

    /// The frame `draw` began, with whatever was drawn over it since (the
    /// screen's UI), submitted: the GPU clock's span ends after all of it,
    /// and its time is read back a frame or two later.
    pub fn submit(&mut self, gpu: &Gpu, mut encoder: wgpu::CommandEncoder) {
        self.clock.end(&mut encoder);
        {
            let _t = crate::prof::span("cpu:submit");
            gpu.queue.submit([encoder.finish()]);
        }
        self.clock.after();
        // Profiling, every frame is waited for and read, so no slow frame
        // goes unseen.
        if crate::prof::on() {
            let _ = gpu.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            });
        }
    }

    /// The sheet's FAST (`k` < 1) and SHARP: the picture steps that way at
    /// once, and the pace keeps it there, holding more or less margin.
    pub fn prefer(&mut self, k: f32) {
        self.world_scale = (self.world_scale * k).clamp(0.5, MAX_SCALE);
        self.scale = (self.scale * k).clamp(MIN_SCALE, MAX_SCALE);
        self.room = (self.room + if k < 1.0 { -0.1 } else { 0.1 }).clamp(0.5, 0.9);
        self.budget.set_room(self.room);
        self.budget.set_load(self.scale * self.scale);
        self.far_share.set_room(self.room);
    }

    /// The march scale follows the GPU's own frame time (or, without
    /// timestamps, the frame time). Once for each frame drawn, before it is
    /// drawn: the frame begins at `now` and has `period`
    /// (`window::Ctx::now`, `budget`).
    pub fn adapt(&mut self, now: std::time::Instant, period: std::time::Duration) {
        self.when = Some((now, period));
        // A world's picture follows its far march (`draw`).
        if self.seen.is_none() {
            self.scale = self.budget.frame(&self.clock, now, period).sqrt();
        }
    }
}

/// `--gpu-bench FRAMES WxH [PNG]`: no window. The flat bot hops through the
/// world at 60 Hz of game time; each frame steps the body
/// and draws the world offscreen, then waits for the GPU. Prints
/// frame-time percentiles; saves the last frame as a PNG if asked.
pub fn gpu_bench(
    frames: usize,
    size: [u32; 2],
    png: Option<&str>,
    q: Quality,
) -> Result<String, String> {
    let Quality {
        scale,
        shadows,
        lod,
        ao,
    } = q;
    let adapt = scale.is_none();
    let scale = scale.unwrap_or(START_SCALE);
    use crate::bot::{Hands, Scene};
    use crate::game::Run;
    let began = std::time::Instant::now();
    let gpu = Gpu::headless(&options())?;
    let pic = gpu::Picture::with_format(&gpu, size, wgpu::TextureFormat::Rgba8UnormSrgb);
    let mut run = Run::new();
    let mut renderer = Renderer::new(&gpu, pic.format(), size);
    // Adapting: from the game's start scale, stepped as the game steps it.
    renderer.scale = scale;
    renderer.shadows = shadows;
    renderer.lod = lod;
    renderer.ao = ao;
    let mut startup = 0.0;
    let mut hands = Hands::new(Scene::Flat);
    let mut times = Vec::with_capacity(frames);
    let mut cpu = Vec::with_capacity(frames);
    for f in 0..frames {
        let t0 = std::time::Instant::now();
        let secs = f as f32 / 60.0;
        let target = ((f + 1) as f32 * run.cv.tickrate.per_second() / 60.0) as u64;
        let landings = run.tally.landings;
        while run.tick < target {
            run.intent = hands.intent(&mut run, secs);
            run.step();
        }
        let eye = run.view(0.5, -0.05);
        let v = View {
            eye,
            fov: 100.0,
            pulse: if run.tally.landings > landings {
                1.0
            } else {
                0.0
            },
            time: secs,
            look: crate::look::at(eye.pos).0,
        };
        let c = t0.elapsed();
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        renderer.draw(&gpu, &mut enc, &pic.view, &v);
        renderer.submit(&gpu, enc);
        gpu.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .map_err(|e| format!("gpu bench: {e}"))?;
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        if f == 0 {
            startup = began.elapsed().as_secs_f64() * 1000.0;
        }
        if adapt {
            renderer.adapt(std::time::Instant::now(), window::SIXTY_HZ);
        }
        times.push(ms);
        cpu.push(c.as_secs_f64() * 1000.0);
    }
    // The first second as it is (the device and the pipelines warming).
    let first_second = times.iter().take(60).copied().fold(0.0f64, f64::max);
    gpu.check()?;
    if let Some(path) = png {
        std::fs::write(path, pic.png(&gpu)?).map_err(|e| format!("{path}: {e}"))?;
    }
    let pct = |v: &mut Vec<f64>, p: f64| {
        v.sort_by(f64::total_cmp);
        v.get(((v.len().saturating_sub(1)) as f64 * p) as usize)
            .copied()
            .unwrap_or(f64::NAN)
    };
    let (mut t, mut c) = (
        times.split_off(30.min(times.len())),
        cpu.split_off(30.min(cpu.len())),
    );
    Ok(format!(
        "gpu-bench {}x{} (march at {} of {}x{}, shadow steps {}, lod {}, ao {}) on {} ({}): start-up {:.0} ms (device, pipelines, first frame), worst frame in the first second {:.1} ms; after the first 30, {} frames: frame ms p50 {:.2} p95 {:.2} p99 {:.2} max {:.2}; cpu part (sim) ms p50 {:.3} p99 {:.3}; end speed {:.0} u/s at {:.0?}",
        size[0],
        size[1],
        if adapt {
            format!("{START_SCALE:.2} adapting, ending at {:.2}", renderer.scale)
        } else {
            format!("{scale:.2}")
        },
        inner(size)[0],
        inner(size)[1],
        shadows,
        lod,
        ao,
        gpu.adapter.name,
        if renderer.clock.timed() {
            "GPU clock"
        } else {
            "no GPU clock, the frame time alone"
        },
        startup,
        first_second,
        t.len(),
        pct(&mut t, 0.5),
        pct(&mut t, 0.95),
        pct(&mut t, 0.99),
        pct(&mut t, 1.0),
        pct(&mut c, 0.5),
        pct(&mut c, 0.99),
        run.body.hspeed(),
        run.body.pos
    ))
}

/// `--shots DIR [SCALE]`: the eight frames the director looks at, at
/// 1920x1080 through the whole picture and the screen's own UI.
pub fn shots(dir: &str, scale: f32, shadows: u32) -> Result<String, String> {
    use crate::field::{GALLERIES, Spot, WALL_DEG, hull};
    use crate::ui;
    use glam::{vec2, vec3};
    let size = [1920u32, 1080];
    let (w, h) = (size[0] as f32, size[1] as f32);
    let gpu = Gpu::headless(&options())?;
    let pic = gpu::Picture::with_format(&gpu, size, wgpu::TextureFormat::Rgba8UnormSrgb);
    let mut renderer = Renderer::new(&gpu, pic.format(), size);
    renderer.scale = scale;
    renderer.shadows = shadows;
    let mut painter = gpu::Painter::new(&gpu.device, pic.format());
    // (Laid out in the field's own units; the eye's yaw looks along a
    // level way.)
    let yaw_of = |way: Vec3| view::Eye::looking(Vec3::ZERO, way).yaw;
    let (spacing, floor, half, turn) = GALLERIES[0];
    let (s, c) = turn.sin_cos();
    let along = yaw_of(vec3(-s, 0.0, c));
    let at = |u: f32, v: f32, y: f32| vec3(c * u - s * v, y, s * u + c * v);
    let (start, _) = Spot::Start.units_in((0, 0));
    let u0 = c * start.x + s * start.z;
    let v0 = -s * start.x + c * start.z;
    let tan = WALL_DEG.to_radians().tan();
    let (top, _) = Spot::Top.units_in((0, 0));
    // The tight hall: a ninth-size gallery's floor.
    let (s2, f2, _, t2) = GALLERIES[2];
    let (ss, cc) = t2.sin_cos();
    let uh = cc * top.x + ss * top.z;
    let vh = -ss * top.x + cc * top.z;
    let uh = ((uh + 0.31 * s2) / s2).round() * s2 - 0.31 * s2;
    let vh = ((vh + 0.17 * s2) / s2).round() * s2 - 0.17 * s2 + 0.5 * s2;
    let hall = vec3(cc * uh - ss * vh, f2, ss * uh + cc * vh);
    // A frontier between two saturated stones: home (jade) and the nearest
    // rust and violet region. On the big gallery line nearest the middle of
    // their centres, 1500 u on home's side of the bisector, looking across
    // it (inside the band where the two stones mix).
    let rust = crate::look::region_of(3).unwrap_or((1, 0));
    let (ha, hb) = (
        crate::field::region(0, 0).centre,
        crate::field::region(rust.0, rust.1).centre,
    );
    let mid = (ha + hb) * 0.5;
    let n = (hb - ha).normalize_or_zero();
    // The big galleries run two ways: walk the one that crosses the
    // frontier most squarely. `(across, along)` -> place, with the lines'
    // offsets.
    let cross_v = vec2(-s, c).dot(n).abs() >= vec2(c, s).dot(n).abs();
    let place = |across: f32, al: f32| {
        if cross_v {
            at(across, al, floor)
        } else {
            at(al, across, floor)
        }
    };
    let (a0, l0, off) = if cross_v {
        (c * mid.x + s * mid.y, -s * mid.x + c * mid.y, 0.31)
    } else {
        (-s * mid.x + c * mid.y, c * mid.x + s * mid.y, 0.17)
    };
    let a0 = ((a0 + spacing * off) / spacing).round() * spacing - spacing * off;
    let past = |l: f32| {
        let p = place(a0, l);
        (vec2(p.x, p.z) - mid).dot(n)
    };
    // Which way along it goes toward rust, and where it crosses.
    let rate = (past(l0 + 100.0) - past(l0)) / 100.0;
    let toward = rate.signum();
    let cross = l0
        - past(l0)
            / if rate.abs() < 1e-3 {
                1e-3 * toward
            } else {
                rate
            };
    let frontier = place(a0, cross - toward * 1500.0);
    let way = if cross_v { vec2(-s, c) } else { vec2(c, s) } * toward;
    let frontier_yaw = yaw_of(vec3(way.x, 0.0, way.y));
    // Inside two other regions: the first view of each.
    let first_in = |m: usize| {
        let (p, way) = Spot::Start.units_in(crate::look::region_of(m).unwrap_or((1, 1)));
        (p + Vec3::Y * 64.0, yaw_of(way))
    };
    let (rust_eye, rust_yaw) = first_in(3);
    let (bone_eye, bone_yaw) = first_in(2);
    let lift = |p: Vec3| {
        let mut p = p;
        for _ in 0..400 {
            if hull(p).0 > -0.01 {
                break;
            }
            p.y += 16.0;
        }
        p
    };
    // name, eye, yaw, pitch, speed, screen (0 play, 1 title, 2 settings).
    let frames: [(&str, Vec3, f32, f32, f32, u8); 11] = [
        ("1-title", top + Vec3::Y * 900.0, along - 0.4, -0.16, 0.0, 1),
        (
            "2-first",
            lift(at(u0, v0, floor)) + Vec3::Y * 64.0,
            along,
            0.0,
            0.0,
            0,
        ),
        (
            "3-standing",
            lift(at(u0 + 300.0, v0 + 900.0, floor)) + Vec3::Y * 64.0,
            along - 1.1,
            0.12,
            0.0,
            0,
        ),
        (
            "4-hopping",
            at(u0 - 200.0, v0 + 2500.0, floor + 110.0),
            along - 0.12,
            -0.04,
            1150.0,
            0,
        ),
        (
            "5-surfing",
            at(u0 + half + 520.0, v0 + 1800.0, floor + 520.0 * tan + 90.0),
            along + 0.18,
            -0.12,
            1550.0,
            0,
        ),
        (
            "6-vista",
            top + Vec3::Y * 150.0,
            along - 0.9,
            -0.2,
            300.0,
            0,
        ),
        (
            "7-tight-hall",
            lift(hall) + Vec3::Y * 64.0,
            yaw_of(vec3(-ss, 0.0, cc)),
            0.05,
            650.0,
            0,
        ),
        (
            "8-frontier",
            lift(frontier) + Vec3::Y * 64.0,
            frontier_yaw,
            0.04,
            800.0,
            0,
        ),
        (
            "9-settings",
            top + Vec3::Y * 900.0,
            along - 0.4,
            -0.16,
            0.0,
            2,
        ),
        ("10-rust-violet", rust_eye, rust_yaw, 0.02, 600.0, 0),
        ("11-bone-cobalt", bone_eye, bone_yaw, 0.02, 600.0, 0),
    ];
    std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
    let mut lines = String::new();
    for (name, eye, yaw, pitch, speed, screen) in frames {
        let eye = view::Eye {
            pos: crate::body::metres(eye),
            yaw,
            pitch,
            roll: 0.0,
        };
        let (look, place) = crate::look::at(eye.pos);
        let v = View {
            eye,
            fov: 100.0,
            pulse: 0.0,
            time: 12.0,
            look,
        };
        let d = ui::dot(h);
        let mut small = gpu::Paint::new(gpu::Rect::new(0.0, 0.0, w, h), d);
        let mut big = gpu::Paint::new(gpu::Rect::new(0.0, 0.0, w, h), d * 3.0);
        if screen > 0 {
            let title = screen == 1;
            let bs = ui::buttons(w, h, d, Spot::Start, title, "surf aa100");
            ui::menu(&mut small, &mut big, w, h, &bs, title, look.hue, &place);
        } else {
            ui::play(&mut small, w, h, speed, look.hue, 0.0);
        }
        // A new view: no history; then the frames a still view takes to
        // settle (the jitter's cycle twice), the last with the screen's UI.
        renderer.cut();
        let mut ms = 0.0;
        for k in 0..32 {
            let t0 = std::time::Instant::now();
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            renderer.draw(&gpu, &mut enc, &pic.view, &v);
            if k == 31 {
                painter.draw(&gpu, &mut enc, (&pic.view, size), None, &[&small, &big]);
            }
            renderer.submit(&gpu, enc);
            gpu.device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: None,
                })
                .map_err(|e| format!("shots: {e}"))?;
            ms = t0.elapsed().as_secs_f64() * 1000.0;
        }
        let path = format!("{dir}/{name}.png");
        std::fs::write(&path, pic.png(&gpu)?).map_err(|e| format!("{path}: {e}"))?;
        lines.push_str(&format!(
            "{name}: {place} at {:.0?} m, a settled frame {ms:.1} ms\n",
            eye.pos
        ));
    }
    gpu.check()?;
    Ok(lines)
}

/// Builds `keys` on `threads` threads: each chunk meshed from the field.
pub fn build_chunks(
    cpu: &world_cpu::Cpu,
    map: &world_gen::explore::WorldMap,
    keys: &[world_gen::explore::ChunkKey],
    threads: usize,
) -> Vec<world_gen::explore::BuiltChunk> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let built = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(key) = keys.get(k) else { break };
                    if let Ok(chunk) = cpu.chunk(map, *key) {
                        built
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .push(chunk);
                    }
                }
            });
        }
    });
    built
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `--world-shots DIR [SEED] [SCALE]`: the world of `seed` from where its
/// search starts a player, the chunks round it built, looking six ways,
/// each a settled frame.
pub fn world_shots(dir: &str, seed: u64, scale: f32) -> Result<String, String> {
    use world_gen::explore::gpu::Table;
    use world_gen::explore::{Lens, WorldMap, WorldService, spawn_near, wanted};
    let size = [1920u32, 1080];
    let gpu = Gpu::headless(&options())?;
    let pic = gpu::Picture::with_format(&gpu, size, wgpu::TextureFormat::Rgba8UnormSrgb);
    let mut renderer = Renderer::new(&gpu, pic.format(), size);
    renderer.scale = scale;
    let map = WorldMap::new(seed);
    let cpu = Arc::new(world_cpu::Cpu::default());
    let t0 = std::time::Instant::now();
    let lens = Lens {
        tall: 1.431_17,
        wide: 16.0 / 9.0,
    };
    let spawn = spawn_near(
        &mut WorldService::new(cpu.clone()),
        &map,
        glam::DVec3::ZERO,
        lens,
    )?
    .ok_or("no place to stand near where this world starts")?;
    let mut lines = format!(
        "world {seed:x}: spawn at {:.1} found in {:.0} ms\n",
        spawn.at,
        t0.elapsed().as_secs_f64() * 1000.0
    );
    let origin = (spawn.at / 256.0).round() * 256.0;
    let view = Arc::new(WorldView::new(&map, origin, Table::NEAR)?);
    renderer.seen = Some(view);
    let keys = wanted(spawn.at);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2));
    let t0 = std::time::Instant::now();
    let built = build_chunks(&cpu, &map, &keys, threads);
    let (mut with, mut triangles) = (0, 0);
    for chunk in &built {
        if let Some(mesh) = &chunk.mesh {
            with += 1;
            triangles += mesh.triangles().len();
            let family = chunk
                .region
                .as_ref()
                .map(|r| r.family())
                .unwrap_or_default();
            renderer.chunk_put(&gpu, chunk.key, chunk.key.corner(), mesh, family);
        }
    }
    lines.push_str(&format!(
        "{} chunks wanted, {with} with a surface, {triangles} triangles, built in {:.0} ms on {threads} threads\n",
        keys.len(),
        t0.elapsed().as_secs_f64() * 1000.0
    ));
    let (look, _) = crate::look::at(Vec3::ZERO);
    let region = map.region_at(spawn.at);
    renderer.light = Some(WorldLight::of(&region.look()));
    lines.push_str(&format!("in {}: {:?}\n", region.name(), renderer.light));
    // The spawn stands 2 m over its floor; the eye is 64 u over the feet.
    let start = crate::place::Start::of(&spawn, origin);
    let eye = start.pos - Vec3::Y * 0.5 + crate::body::metres(Vec3::Y * crate::body::EYE);
    std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
    for (k, (yaw, pitch)) in [
        // hyper-surf's opening view: 6 degrees down.
        (0.0f32, -0.105f32),
        (1.5, 0.0),
        (3.0, 0.0),
        (4.5, 0.0),
        (0.8, -0.7),
        (2.4, 0.6),
    ]
    .into_iter()
    .enumerate()
    {
        let v = View {
            eye: view::Eye {
                pos: eye,
                yaw: start.yaw + yaw,
                pitch,
                roll: 0.0,
            },
            // 82 degrees tall on 16:9, as hyper-surf opens.
            fov: 114.2,
            pulse: 0.0,
            time: 12.0,
            look,
        };
        renderer.cut();
        let mut ms = 0.0;
        for _ in 0..160 {
            let t0 = std::time::Instant::now();
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            renderer.draw(&gpu, &mut enc, &pic.view, &v);
            renderer.submit(&gpu, enc);
            gpu.device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: None,
                })
                .map_err(|e| format!("world shots: {e}"))?;
            ms = t0.elapsed().as_secs_f64() * 1000.0;
        }
        let path = format!("{dir}/world-{k}.png");
        std::fs::write(&path, pic.png(&gpu)?).map_err(|e| format!("{path}: {e}"))?;
        lines.push_str(&format!(
            "world-{k}: yaw {yaw} pitch {pitch}, a settled frame {ms:.1} ms\n"
        ));
    }
    gpu.check()?;
    Ok(lines)
}

#[cfg(test)]
mod tests {
    /// With a world seen the picture keeps its size through slow frames:
    /// no step of the scale, so no frame spent making every target anew
    /// (frames of 170 to 270 ms in play on desk). The old field's still
    /// steps down. Needs a GPU; where there is none there is nothing to
    /// hold.
    #[test]
    fn a_worlds_picture_keeps_its_size_through_slow_frames() {
        let Ok(gpu) = gpu::Gpu::headless(&super::options()) else {
            return;
        };
        let mut r = super::Renderer::new(&gpu, super::wgpu::TextureFormat::Rgba8Unorm, [640, 360]);
        let map = world_gen::explore::WorldMap::new(7);
        let view = super::WorldView::new(
            &map,
            glam::DVec3::ZERO,
            world_gen::explore::gpu::Table::NEAR,
        );
        assert!(view.is_ok());
        r.seen = view.ok().map(std::sync::Arc::new);
        // Frames 50 ms apart: slow ones.
        let mut now = std::time::Instant::now();
        let mut slow = |r: &mut super::Renderer| {
            now += std::time::Duration::from_millis(50);
            r.adapt(now, window::SIXTY_HZ);
        };
        slow(&mut r);
        let settled = r.scale;
        for _ in 0..600 {
            slow(&mut r);
            assert_eq!(r.scale, settled, "the scale stepped in a world");
        }
        r.seen = None;
        r.budget.set_load(1.0);
        slow(&mut r);
        assert_eq!(r.scale, 1.0);
        for _ in 0..600 {
            slow(&mut r);
        }
        assert!(r.scale < 0.9, "the old field steps down: {}", r.scale);
    }

    /// The sheet's FAST and SHARP: the picture steps that way at once, the
    /// budget goes on from there, and the GPU gets less or more of a frame.
    #[test]
    fn fast_and_sharp_step_the_picture_and_the_gpus_share() {
        let Ok(gpu) = gpu::Gpu::headless(&super::options()) else {
            return;
        };
        let mut r = super::Renderer::new(&gpu, super::wgpu::TextureFormat::Rgba8Unorm, [640, 360]);
        r.prefer(1.0 / 0.85);
        let sharp = r.scale;
        assert!(sharp > super::START_SCALE);
        assert!((r.budget.load() - sharp * sharp).abs() < 1e-6);
        assert!((r.room - 0.9).abs() < 1e-6);
        r.prefer(0.85);
        assert!(r.scale < sharp);
        assert!((r.budget.load() - r.scale * r.scale).abs() < 1e-6);
        assert!((r.room - 0.8).abs() < 1e-6);
    }

    /// The sun's map is drawn one frame in `SHADOW_EVERY`, and always the
    /// first time and from a new origin.
    #[test]
    fn the_suns_map_is_drawn_every_few_frames_and_from_a_new_origin() {
        let (a, b) = (glam::DVec3::ZERO, glam::DVec3::X * 1024.0);
        let drawn = (1..=400)
            .filter(|f| super::shadow_due(*f, Some(a), a))
            .count();
        assert_eq!(drawn, 400 / super::SHADOW_EVERY as usize);
        assert!(super::shadow_due(1, None, a), "the first");
        assert!(super::shadow_due(1, Some(a), b), "a new origin");
    }

    /// Where the far march is after a run of a world's frames on a model
    /// GPU, and how its frames went.
    struct FarRun {
        load: f32,
        /// Late frames in the run's last half.
        late: u32,
        /// Each frame's GPU time (ms).
        gpu_ms: Vec<f32>,
    }

    /// The display's period (ms) and the GPU's share of it.
    const PERIOD: f32 = 1000.0 / 60.0;
    const SHARE: f32 = 0.8 * PERIOD;

    /// A world's `frames` on a model GPU: marching the whole far picture
    /// costs `whole(frame)` ms (0: no world is marched, as while one loads),
    /// a frame's share of it `load`, the rest of a
    /// frame 4 ms. With a GPU clock (`lag`: `Some`) one frame is timed at a
    /// time and its reading lands `lag` frames later, as `gpu::FrameClock`
    /// does; without one, with `vsync` a frame takes a whole number of the
    /// display's periods.
    fn far_run(whole: impl Fn(u64) -> f32, lag: Option<u64>, vsync: bool, frames: u64) -> FarRun {
        let mut share = super::FarShare::new(0.8);
        let mut flight: Option<(u64, gpu::Reading)> = None;
        let (mut reading, mut wall, mut late) = (None, PERIOD, 0);
        let mut gpu_ms = Vec::new();
        for i in 1..=frames {
            if let Some((_, r)) = flight.take_if(|(lands, _)| *lands <= i) {
                reading = Some(r);
            }
            let seeing = whole(i) > 0.0;
            let load = share.frame(seeing, super::FAR_LEAST, |b| {
                b.step(i - 1, lag.is_some(), reading, wall, PERIOD)
            });
            let far = whole(i) * load;
            let ms = 4.0 + if seeing { far } else { 0.0 };
            gpu_ms.push(ms);
            if let (Some(lag), None) = (lag, flight) {
                flight = Some((i + lag, gpu::Reading { frame: i, ms }));
            }
            wall = if vsync {
                (ms / PERIOD).ceil().max(1.0) * PERIOD
            } else {
                ms.max(PERIOD * 0.5)
            };
            late += u32::from(i > frames / 2 && wall > PERIOD * 1.1);
        }
        FarRun {
            load: share.budget.load(),
            late,
            gpu_ms,
        }
    }

    /// The dearest frame of a run from frame `from` on (ms).
    fn dearest(r: &FarRun, from: u64) -> f32 {
        let frames = r.gpu_ms.iter().skip(from as usize);
        frames.fold(0.0, |a, b| a.max(*b))
    }

    /// The median frame of a run from frame `from` on (ms).
    fn median(r: &FarRun, from: u64) -> f32 {
        let mut tail: Vec<f32> = r.gpu_ms.iter().skip(from as usize).copied().collect();
        tail.sort_by(f32::total_cmp);
        tail.get(tail.len() / 2).copied().unwrap_or(f32::MAX)
    }

    /// Budget steps move the active viewport within a fixed allocation.
    /// Each side tracks sqrt(load) to the nearest ray, never going empty.
    #[test]
    fn far_grids_are_dense_and_follow_the_budget() {
        for size in [[1, 1], [19, 7], [639, 361], [1920, 1080], [1080, 1920]] {
            let full = super::far_grid(size, 1.0);
            let mut was = [1, 1];
            for k in 0..=1000 {
                let load = super::FAR_LEAST * (1.0 / super::FAR_LEAST).powf(k as f32 / 1000.0);
                let grid = super::far_grid(size, load);
                for ((n, max), prev) in grid.into_iter().zip(full).zip(was) {
                    assert!((prev..=max).contains(&n));
                    let ideal = (max as f32 * load.sqrt()).max(1.0);
                    assert!((n as f32 - ideal).abs() <= 0.501);
                }
                was = grid;
            }
        }
    }

    /// The far march settles where a frame fits its share, whatever a
    /// world's field costs, by the GPU's clock with its readings two
    /// frames late or six: a cheap world at full load or nearly, a dear
    /// one at the frame's share and never far over it, also where the
    /// whole grid is just too dear (12 to 24 ms, a laptop's or a
    /// middling GPU's).
    #[test]
    fn the_far_march_settles_where_a_frame_fits() {
        for lag in [2, 6] {
            for whole in [1.2f32, 2.4, 5.1, 8.6, 12.0, 16.0, 24.0, 30.0, 120.0, 400.0] {
                let r = far_run(|_| whole, Some(lag), false, 4800);
                let says = format!("a far picture of {whole} ms, readings {lag} frames late");
                if whole + 4.0 < SHARE {
                    assert!(r.load >= 1.0 / 1.1, "{says}: load {}", r.load);
                    continue;
                }
                assert!(
                    dearest(&r, 2400) <= SHARE * 1.1,
                    "{says}: {}",
                    dearest(&r, 2400)
                );
                assert!(
                    median(&r, 2400) >= SHARE * 0.7,
                    "{says}: {}",
                    median(&r, 2400)
                );
            }
        }
        // With no GPU clock, with vsync and without: late frames are rare
        // once settled, and a cheap world loosens to full load.
        for vsync in [false, true] {
            for whole in [1.2f32, 30.0, 120.0, 300.0] {
                // (A minute of frames on the wall: without vsync a frame
                // takes half a period.)
                let r = far_run(|_| whole, None, vsync, 14400);
                assert!(r.late <= 40, "{whole} ms, vsync {vsync}: {} late", r.late);
                if whole < 5.0 {
                    assert_eq!(r.load, 1.0, "{whole} ms, vsync {vsync}");
                }
            }
        }
    }

    /// A world coming into view is not one long frame: after seconds of
    /// loading (no world marched), the slowest world there is (seed 4's
    /// far picture, 400 ms of a laptop's GPU) has every one of its frames
    /// within its share by the GPU's clock (readings two frames late or
    /// six), and under 26 ms on the wall's (which learns of a late frame
    /// only after it).
    #[test]
    fn a_world_coming_into_view_is_no_long_frame() {
        let load = 600;
        for (lag, vsync, most) in [
            (Some(2), false, SHARE * 1.1),
            (Some(6), false, SHARE * 1.1),
            (None, false, 26.0),
            (None, true, 26.0),
        ] {
            let world = |i| if i < load { 0.0 } else { 400.0 };
            let r = far_run(world, lag, vsync, load + 3600);
            let first = dearest(&r, load);
            assert!(
                first <= most,
                "clock {lag:?}, vsync {vsync}: a frame of {first} ms"
            );
        }
    }

    /// Turning back to a dear view (400 ms whole) after a cheap one (2 ms)
    /// is a frame of at most three times its share, not of the whole
    /// picture: a second each way, or ten seconds dear and five cheap.
    #[test]
    fn turning_back_to_a_dear_view_keeps_a_frame_bounded() {
        let seconds = |i: u64| {
            if (i / 60).is_multiple_of(2) {
                2.0
            } else {
                400.0
            }
        };
        let long = |i: u64| if (600..900).contains(&i) { 2.0 } else { 400.0 };
        for lag in [2, 6] {
            let r = far_run(seconds, Some(lag), false, 1800);
            let back = dearest(&r, 600);
            assert!(
                back <= 3.0 * SHARE,
                "readings {lag} frames late, by seconds: {back} ms"
            );
            let r = far_run(long, Some(lag), false, 1500);
            let back = dearest(&r, 900);
            assert!(
                back <= 3.0 * SHARE,
                "readings {lag} frames late, after 5 s: {back} ms"
            );
        }
    }

    /// A very expensive view on a slow GPU (a laptop's: seed 4's far picture in one
    /// direction cost it about 1900 ms whole), its readings six frames
    /// late and noisy: the picture is drawn smaller and its frames keep
    /// to their share; once the world is cheap (looking another way),
    /// at full load again.
    #[test]
    fn a_view_too_dear_on_a_slow_gpu_is_drawn_smaller() {
        let noisy = |i: u64| 1900.0 * if i.is_multiple_of(2) { 0.75 } else { 1.25 };
        let r = far_run(noisy, Some(6), false, 4800);
        assert!(r.load < 1.0 / 128.0, "load {}", r.load);
        let median = median(&r, 2400);
        assert!(median <= SHARE * 1.09, "a frame of {median} ms");
        for lag in [Some(2), None] {
            let view = |i| if i < 2000 { 1900.0 } else { 1.2 };
            let r = far_run(view, lag, false, 16000);
            assert_eq!(r.load, 1.0, "clock {lag:?}");
        }
    }

    /// Without a GPU clock, under vsync, a view whose frames hover about
    /// late (one a third dearer, the next a third cheaper, never four late
    /// in a row) is brought down until its frames are on time.
    #[test]
    fn frames_hovering_about_late_without_a_clock_are_brought_down() {
        let hover = |i: u64| 30.0 * if i.is_multiple_of(2) { 0.67 } else { 1.33 };
        let r = far_run(hover, None, true, 14400);
        assert!(r.late <= 140, "{} late of 7200", r.late);
    }

    /// A window up to a 1080p screen's pixels is marched by its own size; a
    /// bigger one by its own shape within that many pixels, so a frame's
    /// march on the laptop's 3024x1964 screen costs what one at 1080p does.
    #[test]
    fn a_big_window_marches_at_most_1080p_pixels() {
        for w in [[640, 360], [1280, 720], [1920, 1080], [1080, 1920]] {
            assert_eq!(super::inner(w), w);
        }
        for w in [[3024, 1964], [2560, 1440], [3840, 2160], [5120, 1440]] {
            let [x, y] = super::inner(w);
            assert!(
                (x * y) as f32 <= super::INNER_PIXELS * 1.002,
                "{w:?} at {x}x{y}"
            );
            assert!(
                (x * y) as f32 >= super::INNER_PIXELS * 0.99,
                "{w:?} at {x}x{y}"
            );
            let (shape, was) = (x as f32 / y as f32, w[0] as f32 / w[1] as f32);
            assert!((shape / was - 1.0).abs() < 0.005, "{w:?} at {x}x{y}");
        }
    }

    /// The farthest distance the march keeps (the sky past the farthest
    /// fog, metres) fits its picture's 16-bit alpha, scaled; and the scale
    /// keeps the alpha the march wrote when it counted in units (0.05 a
    /// unit), so the half float's range and precision are as they were.
    #[test]
    fn the_farthest_depth_fits_a_half_float() {
        let far_units = (crate::look::FOG_NEAR + crate::look::FOG_SPAN) * super::FAR;
        let far = far_units * crate::body::U2M;
        assert!(
            far * super::DEPTH < 65_504.0,
            "{far} m scaled to {}",
            far * super::DEPTH
        );
        assert!(
            (far * super::DEPTH - far_units * 0.05).abs() < 1e-3,
            "{far} m scaled to {}, in units it was {}",
            far * super::DEPTH,
            far_units * 0.05
        );
    }

    fn a_view(eye: view::Eye) -> super::View {
        super::View {
            eye,
            fov: 100.0,
            pulse: 0.0,
            time: 0.0,
            look: crate::look::at(glam::Vec3::ZERO).0,
        }
    }

    /// The camera is the eye's: for yaws and pitches all round, every
    /// pass is drawn along `view::Eye`'s own axes, a point straight ahead
    /// is in the middle of the picture, one to the eye's right is right of
    /// the middle and one above it above, as the eye's right-handed view
    /// matrix (`view::Eye::view`) has them.
    #[test]
    fn the_camera_is_the_eyes() {
        use glam::Vec3;
        for k in 0..240 {
            let eye = view::Eye {
                pos: Vec3::new(3.0, -2.0, 7.0),
                yaw: k as f32 * 0.37 - 20.0,
                pitch: (k as f32 * 0.61).sin() * 1.5,
                roll: 0.0,
            };
            let sight = a_view(eye).sight(16.0 / 9.0);
            assert!(sight.fwd.distance(eye.forward()) < 1e-6);
            assert!(sight.right.distance(eye.right()) < 1e-6);
            assert!(sight.up.distance(eye.up()) < 1e-6);
            let ahead = eye.pos + eye.forward() * 10.0;
            let on = |p: Vec3| sight.screen(p).map(|(s, _)| s);
            let Some(middle) = on(ahead) else {
                panic!("{eye:?}: straight ahead is not seen");
            };
            assert!(middle.length() < 1e-4, "{eye:?}: ahead at {middle}");
            let (Some(r), Some(a)) = (on(ahead + eye.right() * 2.0), on(ahead + eye.up() * 2.0))
            else {
                panic!("{eye:?}: right or above is not seen");
            };
            assert!(r.x > 0.1 && r.y.abs() < 1e-4, "{eye:?}: right at {r}");
            assert!(a.y > 0.1 && a.x.abs() < 1e-4, "{eye:?}: above at {a}");
            let seen = eye
                .view()
                .transform_point3(ahead + eye.right() + eye.up() * 0.5);
            assert!(seen.x > 0.0 && seen.y > 0.0 && seen.z < 0.0, "{seen}");
        }
    }

    /// A chunk's vertex is drawn where it stands from the eye: one known
    /// chunk (world 7's, under where it starts a player), one of its
    /// vertices (P, a point of the world, metres), seen from a game eye a
    /// few metres off it, is put on the screen where the eye's own
    /// right-handed view matrix puts P. Through what the game hands the
    /// renderer: the eye in metres from the place's origin shifted to the
    /// view's, the chunk's corner from the view's origin (as `chunkpass`
    /// places it), and the camera of `View::sight` (what `vs_chunk` reads).
    /// A unit's scale or a mirror at the renderer puts P elsewhere.
    #[test]
    fn a_chunks_vertex_is_drawn_where_it_stands_from_the_eye() -> Result<(), String> {
        use glam::DVec3;
        use world_gen::explore::{ChunkKey, WorldMap, WorldService, spawn_near};
        let map = WorldMap::new(7);
        let cpu = std::sync::Arc::new(world_cpu::Cpu::default());
        let lens = world_gen::explore::Lens {
            tall: 1.431_17,
            wide: 16.0 / 9.0,
        };
        let spawn = spawn_near(&mut WorldService::new(cpu.clone()), &map, DVec3::ZERO, lens)?
            .ok_or("no spawn")?;
        let key = ChunkKey::holding(spawn.at - DVec3::Y * 2.0, 0);
        let mesh = cpu
            .chunk(&map, key)?
            .mesh
            .ok_or("no surface under the spawn")?;
        let place = (spawn.at / 256.0).round() * 256.0;
        let seen = place + DVec3::new(256.0, 0.0, -512.0);
        let aspect = 16.0 / 9.0;
        let mut checked = 0;
        for (k, vertex) in mesh.positions().iter().step_by(97).take(12).enumerate() {
            let p = key.corner() + vertex.as_dvec3();
            let look = view::Eye {
                yaw: k as f32 * 1.3,
                pitch: (k as f32).sin() * 0.6,
                ..view::Eye::default()
            };
            // The game's eye: 6 m back from P, 2 m to its left and 1 m
            // under it, metres from the place's origin.
            let at = (p - place).as_vec3();
            let game = view::Eye {
                pos: at - look.forward() * 6.0 - look.right() * 2.0 - look.up(),
                ..look
            };
            let drawn = a_view(view::Eye {
                pos: game.pos + (place - seen).as_vec3(),
                ..game
            })
            .sight(aspect);
            let corner = (key.corner() - seen).as_vec3();
            let Some((on, ahead)) = drawn.screen(corner + *vertex) else {
                return Err(format!("{p} is not drawn"));
            };
            let e = game.view().transform_point3(at);
            let want = glam::Vec2::new(e.x, e.y * aspect) / (-e.z * drawn.tan);
            assert!(
                on.distance(want) < 1e-3 && (ahead + e.z).abs() < 1e-3,
                "{p}: drawn at {on}, {ahead} m ahead; the eye has it at {want}, {} m ahead",
                -e.z
            );
            assert!(
                on.x > 0.0 && on.y > 0.0,
                "{p} is to the right and above: {on}"
            );
            checked += 1;
        }
        assert!(checked > 3, "{checked} vertices");
        Ok(())
    }

    /// Every shader, joined to the prelude, is valid WGSL.
    #[test]
    fn the_shaders_compile() {
        for src in [
            super::shader().as_str(),
            super::world_shader(None).as_str(),
            super::chunk_shader().as_str(),
            format!(
                "const SKY_SIZE: vec2<f32> = vec2<f32>(2048.0, 1024.0);\n{}",
                include_str!("sky.wgsl")
            )
            .as_str(),
            format!(
                "{}{}{}",
                super::depth_const(),
                include_str!("air.wgsl"),
                include_str!("skyfill.wgsl")
            )
            .as_str(),
            super::POST,
            super::resolve_shader().as_str(),
        ] {
            if let Err(e) = gpu::wgsl::check(&gpu::wgsl::join(&[src])) {
                panic!("{e}");
            }
        }
        for kit in world_gen::content::BiomeKit::FRACTALS {
            let src = super::world_shader(Some(kit));
            if let Err(e) = gpu::wgsl::check(&gpu::wgsl::join(&[src.as_str()])) {
                panic!("{kit:?}: {e}");
            }
        }
    }

    /// Views identify a dedicated fractal and distinguish it from a
    /// mixed atlas view so the specialized far pipeline is only selected
    /// when every populated region uses the same field.
    #[test]
    fn uniform_kit_distinguishes_dedicated_fractals_from_the_atlas() -> Result<(), String> {
        use world_gen::content::BiomeKit;
        use world_gen::explore::{Chosen, WorldMap, gpu::Table, view::View};
        let atlas = View::new(&WorldMap::new(7), glam::DVec3::ZERO, Table::NEAR)?;
        assert_eq!(atlas.chosen.kit, None);
        for kit in BiomeKit::FRACTALS {
            let map = WorldMap::chosen(
                7,
                Chosen {
                    kit: Some(kit),
                    grow: None,
                },
            );
            let view = View::new(&map, glam::DVec3::ZERO, Table::NEAR)?;
            assert_eq!(view.chosen.kit, Some(kit));
        }
        Ok(())
    }

    /// Probe the actual specialized shader, not two paths through the
    /// transpiler. Use the render target as a buffer of floating-point
    /// field samples across several frontiers, above and below the tide.
    #[test]
    fn atlas_march_agrees_with_the_mesher() -> Result<(), String> {
        check_mixed_march(world_gen::content::BiomeKit::Atlas, 41).map(drop)
    }

    #[test]
    fn chasm_march_agrees_with_the_mesher() -> Result<(), String> {
        check_mixed_march(world_gen::content::BiomeKit::Chasm, 41).map(drop)
    }

    /// The march begins in front of the bank, beside the transfer.
    /// Even when the first sample is in clear air, a step that skips
    /// the steep wall changes both the visible depth and its lighting.
    #[test]
    fn planet_march_stops_at_the_transfer_wall_and_bank() -> Result<(), String> {
        use glam::{DVec3, Vec3};
        use gpu::wgpu;
        use world_gen::{
            content::BiomeKit,
            explore::{Chosen, WorldMap, gpu::Table, view::View},
        };
        let Ok(gpu) = gpu::Gpu::headless(&super::options()) else {
            return Ok(());
        };
        let device = &gpu.device;
        let mut pass = super::WorldPass::new(device, None);
        let kit = Some(BiomeKit::Planets);
        let map = WorldMap::chosen(43, Chosen { kit, grow: None });
        let view = std::sync::Arc::new(View::new(&map, DVec3::ZERO, Table::NEAR)?);
        pass.see(&gpu, &view);
        let seen = world_cpu::Seen::new(view);
        let held = pass.held.as_ref().ok_or("no planet view")?;
        let cover = gpu::texture(
            device,
            "uncovered",
            [1, 1],
            1,
            super::HDR,
            wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let camera = gpu::post::bind(
            device,
            "march probe",
            &pass.march_bgl,
            &[
                pass.ubuf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&cover),
            ],
        );
        let module = gpu::wgsl::module(device, "planet march", &[&super::world_shader(kit)]);
        let fmt = wgpu::TextureFormat::Rgba32Float;
        let pipeline = super::fullscreen(
            device,
            "march probe",
            &module,
            &[&pass.march_bgl, &pass.layout],
            fmt,
            None,
        );
        let start = world_gen::explore::chunks::VIEW as f32 * 0.85;
        let side = Vec3::new(1., 0., 1.).normalize();
        let along = Vec3::new(1., 0., -1.).normalize();
        for (first, aim) in [
            (
                along * 108. + side * 29. - Vec3::Y * 55.,
                side - Vec3::Y * 0.22,
            ),
            (Vec3::new(-9., 164., 0.), -Vec3::X - Vec3::Y),
        ] {
            let dir = aim.normalize();
            let eye = first - dir * start;
            let u = super::WorldU {
                eye: eye.extend(1.0).to_array(),
                fwd: dir.extend(0.).to_array(),
                screen: [1., 1., 0., 0.],
                far: [1., 0., 1., 1.],
                jit: [0., 0., 960., start],
                air: [
                    0.0001,
                    18_000.,
                    world_gen::explore::chunks::VIEW as f32,
                    1600.,
                ],
                ..bytemuck::Zeroable::zeroed()
            };
            gpu.queue
                .write_buffer(&pass.ubuf, 0, bytemuck::bytes_of(&u));
            let data = gpu::Picture::drawn(&gpu, [1, 1], fmt, |draw| {
                draw.set_pipeline(&pipeline);
                draw.set_bind_group(0, &camera, &[]);
                draw.set_bind_group(1, &held.bind, &[]);
                draw.draw(0..3, 0..1);
            })
            .map_err(|e| e.to_string())?;
            let [_, _, _, depth] = bytemuck::pod_read_unaligned::<[f32; 4]>(&data);
            let at = |t| seen.met(eye + dir * t, 2.0).probe.d;
            let hit = (0..7500)
                .map(|i| i as f32 * 0.1)
                .find(|&t| at(t) < 0.0)
                .ok_or("no wall")?;
            let drawn = depth / super::DEPTH;
            eprintln!(
                "{eye} toward {dir}: field boundary at {hit}, GPU drew {drawn}, first step {}",
                at(start)
            );
            assert!(hit > start && (hit - drawn).abs() < 1.5);
        }
        Ok(())
    }

    #[test]
    fn planet_march_agrees_with_the_mesher() -> Result<(), String> {
        // Three consecutive visits cover all eastern orbits.
        let mut guests = std::collections::HashSet::new();
        for seed in 41..44 {
            let Some(guest) = check_mixed_march(world_gen::content::BiomeKit::Planets, seed)?
            else {
                return Ok(()); // No headless device.
            };
            assert!(guests.insert(guest));
        }
        assert_eq!(guests.len(), 3);
        Ok(())
    }

    fn check_mixed_march(
        kit: world_gen::content::BiomeKit,
        seed: u64,
    ) -> Result<Option<&'static str>, String> {
        use gpu::wgpu;
        use world_gen::content::BiomeKit;
        use world_gen::explore::{
            Chosen, WorldMap,
            gpu::{Fields, Table, library},
            view::View,
        };
        let Ok(gpu) = gpu::Gpu::headless(&super::options()) else {
            return Ok(None);
        };
        let device = &gpu.device;
        let mut pass = super::WorldPass::new(device, None);
        let camera = gpu::post::layout(
            device,
            "camera",
            &[gpu::post::uniform_in(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        );
        // Three texels per probe: position + distance, the far pass's
        // paint, and the shared engraving at three pixel footprints.
        let marker = if kit == BiomeKit::Planets {
            "fn marker(p: vec3<f32>) -> f32 {
                 let slot = world.seeds.w - 1u;
                 return f32(planet_at(slot, p + region_head(slot)).body);
             }"
        } else {
            "fn marker(p: vec3<f32>) -> f32 { return 0.0; }"
        };
        let sample = "
            @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
                return fullscreen(i);
            }
            @fragment fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
                let x = u32(frag.x) / 3u;
                let cycle = x * 29u + u32(frag.y) * 73u;
                let height = select(f32(cycle % 787u) - 328.0, f32(cycle % 1031u) - 692.5, u.chart.w < 0.0);
                var point = vec3<f32>(f32(x) * 11.0 - 880.0, height, frag.y * 11.0 - 880.0);
                if u.ambient.w > 0.0 {
                    if x % 4u == 0u { point += vec3<f32>(0.0, -420.0, -1240.0); }
                    if x % 4u == 1u { point += vec3<f32>(-470.0, 630.0, -2840.0); }
                    if x % 4u == 2u { point += vec3<f32>(2850.0, -30.0, -3360.0); }
                    if x % 4u == 3u { point += vec3<f32>(0.0, -1240.0, -4550.0); }
                    // Include whole distant berths beyond the launch system.
                    if u32(frag.y) % 4u == 0u {
                        point = vec3<f32>(f32(x) * 24.0 - 1920.0, height * 4.0, frag.y * 24.0 - 1920.0);
                        point.x += select(-20480.0, 20480.0, (x & 1u) == 0u);
                    }
                }
                if u32(frag.x) % 3u == 2u {
                    if u.ambient.w > 0.0 {
                        return vec4<f32>(marker(point - u.origin.xyz), length(flux(point, 0.005)), length(flux(point, 0.5)), length(flux(point, 16.0)));
                    }
                    let c = coating(point);
                    let n = vec3<f32>(0.0, 1.0, 0.0);
                    return vec4<f32>(f32(c.coast), length(inlay(point, c, n, 0.005).xy),
                        length(inlay(point, c, n, 0.5).xy), length(inlay(point, c, n, 2.0).xy));
                }
                let hit = world_at(point - u.origin.xyz, 8.0);
                if u32(frag.x) % 3u == 0u { return vec4<f32>(point, hit.s.d); }
                let paint = surface(hit.s, 1.0, hit.region);
                return vec4<f32>(paint.rgb * regions[hit.region].look.x, paint.a);
            }";
        let module = gpu::wgsl::module(
            device,
            "atlas probes",
            &[
                include_str!("air.wgsl"),
                &library(Fields::Only(kit)),
                marker,
                sample,
            ],
        );
        let fmt = wgpu::TextureFormat::Rgba32Float;
        let pipeline = super::fullscreen(
            device,
            "atlas probes",
            &module,
            &[&camera, &pass.layout],
            fmt,
            None,
        );
        let map = WorldMap::chosen(
            seed,
            Chosen {
                kit: Some(kit),
                grow: None,
            },
        );
        let view = std::sync::Arc::new(View::new(&map, glam::DVec3::ZERO, Table::NEAR)?);
        pass.see(&gpu, &view);
        let seen = world_cpu::Seen::new(view);
        // Keep CPU queries at launch, but exercise the GPU handover to
        // a different course anchor after a multi-kilometre crossing.
        let mut origin = glam::DVec3::ZERO;
        if kit == BiomeKit::Planets {
            origin = glam::DVec3::new(2048.0, -1024.0, -3072.0);
            let next = std::sync::Arc::new(View::new(&map, origin, Table::NEAR)?);
            pass.see(&gpu, &next);
        }
        let held = pass.held.as_ref().ok_or("atlas view not uploaded")?;
        let u = super::WorldU {
            chart: held.chart,
            origin: origin.as_vec3().extend(0.).to_array(),
            ambient: [0., 0., 0., f32::from(u8::from(kit == BiomeKit::Planets))],
            ..bytemuck::Zeroable::zeroed()
        };
        gpu.queue
            .write_buffer(&pass.ubuf, 0, bytemuck::bytes_of(&u));
        let data = gpu::Picture::drawn(&gpu, [480, 160], fmt, |draw| {
            draw.set_pipeline(&pipeline);
            draw.set_bind_group(0, &pass.cam_bind, &[]);
            draw.set_bind_group(1, &held.bind, &[]);
            draw.draw(0..3, 0..1);
        })
        .map_err(|e| e.to_string())?;
        let mut worst = 0.0_f32;
        let mut inside = 0;
        let mut drift = 0.;
        let mut detail = glam::Vec3::ZERO;
        let mut layers = std::collections::HashMap::new();
        let mut distant = 0;
        let probes = data.as_chunks::<48>().0;
        for probe in probes {
            let [x, y, z, d, r, g, b, a, dye, close, mid, far] =
                bytemuck::pod_read_unaligned::<[f32; 12]>(probe);
            let p = glam::Vec3::new(x, y, z);
            let here = seen.island(p).ok_or("no island")?;
            if kit == BiomeKit::Planets {
                if x.abs() > 10_000.0 {
                    distant += usize::from(d < -1.0);
                } else if d.abs() < 6.0 {
                    let id = dye as u32;
                    assert_eq!(*layers.entry(here.name).or_insert(id), id, "{p}");
                }
            } else if kit == BiomeKit::Chasm {
                // The name on the HUD and the visible material must
                // change together, whatever colours the layers wear.
                let d = dye as u32;
                assert_eq!(*layers.entry(here.name).or_insert(d), d, "{p}");
            } else if here.inland > 0.0 || here.coast == world_cpu::Coast::Lagoon {
                assert_eq!(
                    world_cpu::Coast::ALL.get(dye as usize),
                    Some(&here.coast),
                    "{p}"
                );
            }
            detail += glam::Vec3::new(close, mid, far);
            let cpu = seen.met(p, 2.0);
            let error = (d - cpu.probe.d).abs();
            let colour = glam::Vec4::from_array(seen.colour(&cpu, 1.0));
            drift += colour.distance(glam::Vec4::new(r, g, b, a));
            assert!(error < 0.5, "{p}: GPU {d}, CPU {:?}", cpu.probe);
            worst = worst.max(error);
            inside += usize::from(d < -1.0);
        }
        let mut guest = None;
        if kit == BiomeKit::Planets {
            let distinct: std::collections::HashSet<_> = layers.values().collect();
            assert!(distant > 0, "no distant planets");
            eprintln!("seed {seed} GPU near-surface identities {layers:?}");
            assert!(layers.contains_key("Mandelbrot") && layers.contains_key("Sierpinski"));
            guest = ["Menger", "Mandelbulb", "Julia"]
                .into_iter()
                .find(|&name| layers.contains_key(name));
            assert!(guest.is_some());
            assert_eq!(layers.len(), distinct.len());
        }
        if kit == BiomeKit::Chasm {
            let distinct: std::collections::HashSet<_> = layers.values().collect();
            assert!(layers.len() >= 4 && layers.len() == distinct.len());
        }
        let mean = drift / probes.len() as f32;
        detail /= probes.len() as f32;
        eprintln!("mean engraving near, mid and beyond filter: {detail}");
        assert!(detail.x > detail.y && detail.y > detail.z && detail.z < 0.01);
        eprintln!(
            "{kit:?} on {}: {} probes, max distance error {worst} m, mean paint error {mean}",
            gpu.adapter.name,
            probes.len()
        );
        // Two nearly equidistant forms can trade paint; compare the
        // population, not the exact winner of each floating-point tie.
        assert!(inside > 0 && mean < 0.005);
        Ok(guest)
    }

    /// Even a handful of rays must cover a cold view, including the
    /// borders. After a move, red foreground history cannot leak onto a
    /// newly exposed green surface, or into open sky.
    #[test]
    fn a_sparse_budget_still_resolves_the_whole_view() {
        use gpu::wgpu;
        let Ok(gpu) = gpu::Gpu::headless(&super::options()) else {
            return;
        };
        let size = [129, 79];
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let pic = gpu::Picture::with_format(&gpu, size, format);
        let mut renderer = super::Renderer::new(&gpu, format, size);
        renderer.targets(&gpu);
        let t = renderer.targets.as_ref().expect("targets");
        let resolve = super::fullscreen_into(
            &gpu.device,
            "resolve check",
            &gpu::wgsl::module(&gpu.device, "resolve", &[&super::resolve_shader()]),
            &[&renderer.resolve_bgl],
            &[
                Some(format.into()),
                Some(wgpu::TextureFormat::R16Float.into()),
            ],
            None,
        );
        let cur = super::Cam {
            eye: [0.0; 4],
            fwd: [0.0, 0.0, 1.0, 1.0],
            right: [1.0, 0.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0, 0.0],
        };
        for (valid, depth) in [(0.0, 100.0), (1.0, 100.0), (1.0, -100.0)] {
            let [w, h] = size.map(|x| x as f32);
            let u = super::ResolveU {
                cur,
                prev: super::Cam {
                    eye: [3.0, 0.0, 0.0, 0.0],
                    ..cur
                },
                size: [w, h, 5.0, 3.0],
                misc: [w / h, valid, -0.46, 0.43],
            };
            gpu.queue
                .write_buffer(&renderer.resolve_ubuf, 0, bytemuck::bytes_of(&u));
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            for (target, colour) in [
                (
                    &t.far,
                    wgpu::Color {
                        g: 1.0,
                        a: depth,
                        ..wgpu::Color::TRANSPARENT
                    },
                ),
                (&t.hist[0], wgpu::Color::RED),
                (&t.distance[0], wgpu::Color::RED),
            ] {
                drop(gpu::post::pass(&mut enc, "input", target, Some(colour)));
            }
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[
                        Some(gpu::post::color(&pic.view, super::BLACK)),
                        Some(gpu::post::color(&t.distance[1], super::BLACK)),
                    ],
                    ..Default::default()
                });
                pass.set_pipeline(&resolve);
                pass.set_bind_group(0, &t.resolve_far[0], &[]);
                pass.draw(0..3, 0..1);
            }
            gpu.queue.submit([enc.finish()]);
            let pixels = pic.pixels(&gpu).expect("resolve readback");
            assert!(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|&[red, green, _, coverage]| {
                        red < 16
                            && if depth > 0.0 {
                                green > 220 && coverage > 220
                            } else {
                                coverage < 16
                            }
                    }),
                "valid {valid}, depth {depth}"
            );
        }
    }

    /// With no terrain in front of a narrow, level view, the horizon
    /// must reflect the current sky, including on the very first frame.
    #[test]
    fn the_entire_horizon_changes_on_the_first_frame() -> Result<(), String> {
        let Ok(gpu) = gpu::Gpu::headless(&super::options()) else {
            return Ok(());
        };
        let format = gpu::wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut r = super::Renderer::new(&gpu, format, [128, 32]);
        let pic = gpu::Picture::with_format(&gpu, [128, 32], format);
        let map = world_gen::explore::WorldMap::new(0);
        let origin = glam::DVec3::ZERO;
        let mut light = super::WorldLight::of(&map.region_at(origin).look());
        light.balance = glam::Mat3::IDENTITY;
        let mut view = a_view(view::Eye::default());
        view.fov = 16.;
        r.open_sky = true;
        r.seen = Some(std::sync::Arc::new(super::WorldView::new(
            &map,
            origin,
            world_gen::explore::gpu::Table::NEAR,
        )?));
        for channel in [0, 1, 2] {
            let mut horizon = [0.; 4];
            horizon[channel] = 0.8;
            light.sky[4] = horizon;
            r.light = Some(light);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            r.draw(&gpu, &mut enc, &pic.view, &view);
            r.submit(&gpu, enc);
            let pixels = pic.pixels(&gpu).expect("sky readback");
            let mut dominant = 0;
            for px in pixels.as_chunks::<4>().0 {
                if px[channel] > 64
                    && px[channel] > px[(channel + 1) % 3]
                    && px[channel] > px[(channel + 2) % 3]
                {
                    dominant += 1;
                }
            }
            assert!(
                dominant > pixels.len() / 4 * 9 / 10,
                "sky channel {channel}: only {dominant} pixels changed"
            );
        }
        Ok(())
    }

    /// A linear target encodes the same bytes as an sRGB target through Renderer::draw.
    #[test]
    fn finish_matches_on_srgb_and_linear_targets() {
        use gpu::{Picture, wgpu};
        let Ok(gpu) = gpu::Gpu::headless(&super::options()) else {
            return;
        };
        let run = |format: wgpu::TextureFormat| {
            let mut r = super::Renderer::new(&gpu, format, [32, 32]);
            let pic = Picture::with_format(&gpu, [32, 32], format);
            let eye = view::Eye {
                pos: glam::Vec3::new(0.0, 2.0, 0.0),
                yaw: 0.0,
                pitch: -0.05,
                roll: 0.0,
            };
            let v = super::View {
                eye,
                fov: 100.0,
                pulse: 0.0,
                time: 0.0,
                look: crate::look::at(eye.pos).0,
            };
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            r.draw(&gpu, &mut enc, &pic.view, &v);
            r.submit(&gpu, enc);
            pic.pixels(&gpu).expect("fractal-surf readback")
        };
        let srgb = run(wgpu::TextureFormat::Rgba8UnormSrgb);
        let linear = run(wgpu::TextureFormat::Rgba8Unorm);
        assert!(
            srgb.as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[0] > 40 || px[1] > 40 || px[2] > 40)
        );
        let max_diff = srgb
            .iter()
            .zip(&linear)
            .map(|(&a, &b)| a.abs_diff(b))
            .max()
            .unwrap_or(0);
        assert!(max_diff <= 1, "sRGB vs linear max byte diff was {max_diff}");
    }
}
