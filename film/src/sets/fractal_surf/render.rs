//! Drawing the fractal world: one full-screen raymarch of the same field the
//! body collides with (`field.wgsl` + `march.wgsl`) into an HDR target at a
//! share of the window, then the finish (`post.wgsl`: upscale, tone map,
//! grade, speed) into the window.

use crate::sets::fractal_surf::field::{self, REGION};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use gpu::{Gpu, wgpu};
use std::sync::Arc;
use world_gen::explore::view::View as WorldView;

/// The march: the field's numbers (field.rs) and the materials' table
/// (look.rs), then the field and the march.
pub fn shader() -> String {
    format!(
        "{}{}{}{}{}",
        depth_const(),
        crate::sets::fractal_surf::field::wgsl_consts(TABLE),
        crate::sets::fractal_surf::look::materials_wgsl(),
        include_str!("field.wgsl"),
        include_str!("march.wgsl")
    )
}
/// The world's march: its uniform and its fragment stage, then the
/// library of every world's field (its bindings in group 1).
pub fn world_shader(shape: &str) -> String {
    format!(
        "{}{}{}{}{}",
        depth_const(),
        shape,
        include_str!("air.wgsl"),
        include_str!("world.wgsl"),
        world_gen::explore::gpu::library(world_gen::explore::gpu::Fields::All)
    )
}

/// The chunks' shader: the same camera, air and light, then the triangles.
pub fn chunk_shader(shape: &str) -> String {
    format!(
        "{}{}const NEAR: f32 = {:?};\n{}{}",
        depth_const(),
        shape,
        crate::sets::fractal_surf::chunkpass::NEAR,
        include_str!("air.wgsl"),
        include_str!("chunks.wgsl")
    )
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
const DEPTH: f32 = 0.05 / crate::sets::fractal_surf::body::U2M;

/// The sky is this far past the fog's end.
const FAR: f32 = 1.2;

fn depth_const() -> String {
    format!(
        "const DEPTH: f32 = {DEPTH:?};\nconst FAR: f32 = {FAR:?};\nconst FAR_BLOCK: i32 = {FAR_BLOCK};\n"
    )
}
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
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

/// The far world is marched one pixel in this many a frame, each in its
/// turn (a block of `FAR_BLOCK` a side): it is far, hazed and kept over frames, and its
/// field is dear.
const FAR_BLOCK: u32 = 12;
const FAR_TURNS: u32 = FAR_BLOCK * FAR_BLOCK;
/// The most bands the far picture is marched in.
const FAR_BANDS_MOST: u32 = 32;
/// How much coarser the far march's rays may be made, at most (a ray takes
/// `world.wgsl`'s steps divided by it).
const FAR_COARSEST: f32 = 4.0;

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
    shape: &Shape,
) -> &'a mut work::Later<WorldPass> {
    world.get_or_insert_with(|| {
        let device = gpu.device.clone();
        let shape = shape.wgsl();
        work::Later::new("world passes", move || WorldPass::new(&device, &shape))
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

/// The far march's share of a frame. Some worlds' fields cost many times
/// others' to march (one took 8.6 ms of a GTX 1060's frame where most take
/// 1 to 2.5, and a laptop's GPU ten times that), so what is marched a frame
/// is bounded by its own `gpu::Budget`, whose load is the share of the whole
/// far march drawn a frame: the far picture is marched in bands (every
/// so-manieth tile of it, so each costs alike), one a frame; past the most
/// bands the rays are made coarser and take fewer steps; and past the
/// coarsest, the world's picture is drawn smaller (`scale`). A slow world
/// is drawn less sharply, never in a frame long enough for a GPU's
/// watchdog. The budget judges the whole frame's time (by the GPU's clock
/// where it keeps one, on the wall where it keeps none), as the title's
/// does. A world begins at the cheapest, before anything is measured, and
/// loosens as its frames show room.
pub struct FarShare {
    budget: gpu::Budget,
    /// The share of a frame's time the GPU may take (`Renderer::room`).
    room: f32,
    bands: u32,
    /// How much coarser the far march resolves the field and how many
    /// times fewer steps a ray takes (1: as it is): a band of a few hundred
    /// rays costs what its slowest ray does, so more bands stop helping.
    coarse: f32,
    /// A share of the world's picture size, 1 down to `SCALE_LEAST`.
    scale: f32,
    /// Whether a world was marched last frame.
    seeing: bool,
}

/// The least share of its picture size a world is drawn at, and a step of
/// it (a step makes every target anew, so it moves by steps, not freely).
const SCALE_LEAST: f32 = 0.5;
const SCALE_STEP: f32 = 0.85;
/// The cheapest far march there is, a share of the whole: the most bands
/// of the coarsest rays, at the least picture. A world begins there (seed
/// 4's whole far picture took 400 ms of a laptop GPU).
const FAR_LEAST: f32 = SCALE_LEAST * SCALE_LEAST / (FAR_BANDS_MOST as f32 * FAR_COARSEST);

/// The far march drawn at `load` of its whole: first the bands (1 to the
/// most), with the rays a little coarser between whole bands, so a band
/// costs just the load (a load of 0.6 is one band of rays 1.67 times
/// coarser, not two bands: from two bands to one doubles a frame's march,
/// past the budget's step of half again); then the rays coarser at the
/// most bands; then the picture smaller, by steps (never dearer than the
/// load).
fn far_knobs(load: f32) -> (u32, f32, f32) {
    let most = FAR_BANDS_MOST as f32;
    let load = load.clamp(FAR_LEAST, 1.0);
    if load * most >= 1.0 {
        let bands = (1.0 / load).floor().clamp(1.0, most);
        (bands as u32, (1.0 / (load * bands)).max(1.0), 1.0)
    } else if load * most * FAR_COARSEST >= 1.0 {
        (FAR_BANDS_MOST, 1.0 / (load * most), 1.0)
    } else {
        let scale = (load * most * FAR_COARSEST).sqrt();
        let steps = (scale.ln() / SCALE_STEP.ln()).ceil();
        let scale = SCALE_STEP.powf(steps).max(SCALE_LEAST);
        (FAR_BANDS_MOST, FAR_COARSEST, scale)
    }
}

impl Default for FarShare {
    fn default() -> FarShare {
        FarShare::new(0.8)
    }
}

impl FarShare {
    /// A far share giving the GPU `room` of a frame (`gpu::Budget::set_room`).
    fn new(room: f32) -> FarShare {
        let mut budget = gpu::Budget::new(FAR_LEAST);
        budget.set_room(room);
        let (bands, coarse, scale) = far_knobs(budget.load());
        FarShare {
            budget,
            room,
            bands,
            coarse,
            scale,
            seeing: false,
        }
    }

    /// The bands to march the far picture in this frame, given whether a
    /// world is marched at all (`seeing`); `load` steps the budget a frame
    /// (`gpu::Budget::frame`). The share is a seen world's: what the GPU
    /// took while none was marched (loading, the old field) says nothing
    /// of it, so a world that comes into view begins at the cheapest far
    /// march again, and its first picture is not one long frame.
    pub fn frame(&mut self, seeing: bool, load: impl FnOnce(&mut gpu::Budget) -> f32) -> u32 {
        if seeing != self.seeing {
            *self = FarShare {
                seeing,
                ..FarShare::new(self.room)
            };
        }
        if !seeing {
            return 1;
        }
        (self.bands, self.coarse, self.scale) = far_knobs(load(&mut self.budget));
        self.bands
    }

    /// The share of a frame's time the GPU may take (FAST and SHARP).
    pub fn set_room(&mut self, room: f32) {
        self.room = room;
        self.budget.set_room(room);
    }

    /// How much coarser the far rays are (the shader takes that many times
    /// fewer steps).
    pub fn coarse(&self) -> f32 {
        self.coarse
    }

    /// The share of the world's picture size it is drawn at.
    pub fn scale(&self) -> f32 {
        self.scale
    }
}

/// The finest cell the world's field is asked at, metres: the picture's
/// and the collision's alike, so what is drawn is what is stood on.
pub const WORLD_FINEST: f32 = 0.5;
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
    /// The fractal sky (`sky.wgsl`'s numbers, but for the time's), and how
    /// fast its hue swings.
    pub sky: crate::sets::fractal_surf::skypass::SkyU,
    pub sky_flow: f32,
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
                    Vec3::from_array(p.b).extend(0.0).to_array(),
                    Vec3::from_array(p.c).extend(0.0).to_array(),
                    Vec3::from_array(p.d).extend(0.0).to_array(),
                    Vec3::from_array(look.sky.horizon).extend(0.0).to_array(),
                    sun.extend(0.0).to_array(),
                    c.extend(0.0).to_array(),
                    [0.0; 4],
                    look.sky.shape,
                    [0.0; 4],
                    [look.sky.fractal.code(), 0.0, 0.0, 0.0],
                ]
            },
            sky_flow: look.sky.flow,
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
    jit: [f32; 4],
    light: [[f32; 4]; 4],
    /// The far rays: how much coarser they resolve the field, and so how
    /// many times fewer steps they take (`FarShare::coarse`).
    far: [f32; 4],
}

/// The world's passes: the march's pipeline (every world's field,
/// compiled once), the chunks, and the buffers of the view last seen.
struct WorldPass {
    pipeline: wgpu::RenderPipeline,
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
    /// with the targets); the sky last painted whole.
    sky: crate::sets::fractal_surf::skypass::SkyPass,
    sky_over: Option<[wgpu::BindGroup; 2]>,
    sky_whole: Option<[f32; 5]>,
    layout: wgpu::BindGroupLayout,
    held: Option<Held>,
    chunks: crate::sets::fractal_surf::chunkpass::Chunks,
}

/// A view's words on the GPU.
struct Held {
    view: Arc<WorldView>,
    uniform: wgpu::Buffer,
    columns: wgpu::Buffer,
    heads: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

impl WorldPass {
    fn new(device: &wgpu::Device, shape: &str) -> WorldPass {
        let entry = |binding, ty, visibility| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let (frag, both) = (
            wgpu::ShaderStages::FRAGMENT,
            wgpu::ShaderStages::VERTEX_FRAGMENT,
        );
        let storage = wgpu::BufferBindingType::Storage { read_only: true };
        let uniform = wgpu::BufferBindingType::Uniform;
        let cam_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world camera"),
            entries: &[entry(0, uniform, both)],
        });
        let march_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world march"),
            entries: &[
                entry(0, uniform, both),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: frag,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world"),
            entries: &[
                entry(0, uniform, frag),
                entry(1, storage, frag),
                entry(2, storage, frag),
                entry(3, storage, frag),
            ],
        });
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("world camera"),
            size: std::mem::size_of::<WorldU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let cam_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("world camera"),
            layout: &cam_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ubuf.as_entire_binding(),
            }],
        });
        let module = gpu::wgsl::module(device, "world march", &[&world_shader(shape)]);
        let pipeline = fullscreen(
            device,
            "fractal surf world march",
            &module,
            &[&march_bgl, &layout],
            HDR,
            None,
        );
        let chunks = crate::sets::fractal_surf::chunkpass::Chunks::new(device, &cam_bgl, &chunk_shader(shape), HDR);
        let sky = crate::sets::fractal_surf::skypass::SkyPass::new(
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
            sky_whole: None,
            layout,
            held: None,
            chunks,
        }
    }

    /// Puts `view`'s words on the GPU: all of them for a new table, only
    /// what an origin's move changes where the regions are the ones held.
    fn see(&mut self, gpu: &Gpu, view: &Arc<WorldView>) {
        if let Some(h) = &mut self.held {
            if Arc::ptr_eq(&h.view, view) {
                return;
            }
            let same_table = h.view.seed == view.seed
                && h.view.least == view.least
                && h.view.table == view.table;
            if same_table {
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
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("world"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: records.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: columns.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: heads.as_entire_binding(),
                },
            ],
        });
        self.held = Some(Held {
            view: view.clone(),
            uniform,
            columns,
            heads,
            bind,
        });
    }
}

/// The finish's effects (`post.wgsl`): the water, the moon, the aircraft,
/// its lights and the bombs' splashes, as a scene sets them.
pub const FX: usize = 14;
const POST_VECS: usize = 9 + FX;

/// Where a scene cuts the world away: solid only where
/// `dot(p, cut.xyz) < cut.w` and under `top` (metres from the view's
/// origin), so one wall of a world stands over open water.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub cut: [f32; 4],
    pub top: f32,
    /// A breach torn down through the wall's crest: its middle (x, from
    /// the view's origin), half its width, how deep under `top`, and the
    /// crest's thickness (behind it the ground stands only as high as the
    /// breach's floor). A zero width: none.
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
    pub look: crate::sets::fractal_surf::look::Look,
}

impl View {
    /// What every pass is drawn from: the eye's place and its axes (the
    /// eye's own, `view::Eye`), the tangent of half the view across, on a
    /// picture `aspect` wide over tall (the sun overhead until the light
    /// that draws it is known).
    pub fn sight(&self, aspect: f32) -> crate::sets::fractal_surf::chunkpass::Sight {
        crate::sets::fractal_surf::chunkpass::Sight {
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
    let eye = crate::sets::fractal_surf::body::units(eye);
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
    /// Made for a world (its far part kept at the march's size).
    world: bool,
    window: [u32; 2],
    /// What the march counts in: the window's size, at most INNER_PIXELS.
    inner: [u32; 2],
    march: [u32; 2],
    low: wgpu::TextureView,
    hist: [wgpu::TextureView; 2],
    /// Resolve reading history `i`, writing `1 - i`.
    resolve: [wgpu::BindGroup; 2],
    /// The finish reading history `i`.
    post: [wgpu::BindGroup; 2],
    /// The far world's march, a quarter of the march's size each way (one
    /// pixel of each 4 by 4 block a frame), and the resolve reading it.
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
    haze: [f32; 4],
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
    sampler: wgpu::Sampler,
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
    /// What a scene makes of the world: where it is cut away, its water.
    pub shape: Shape,
    /// The finish's effects for this frame (`post.wgsl`'s `fx`).
    pub fx: [[f32; 4]; FX],
    /// Its creatures, as last simulated (`life.rs`).
    pub creatures: Option<Arc<crate::sets::fractal_surf::life::Shot>>,
    /// Whether the far world is marched and the chunks drawn (each off to
    /// time the other: FRACTAL_SURF_NO_FAR, FRACTAL_SURF_NO_CHUNKS).
    far: bool,
    near: bool,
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

pub(crate) fn fullscreen(
    device: &wgpu::Device,
    label: &str,
    module: &wgpu::ShaderModule,
    bgls: &[&wgpu::BindGroupLayout],
    format: wgpu::TextureFormat,
    depth: Option<wgpu::DepthStencilState>,
) -> wgpu::RenderPipeline {
    let groups: Vec<Option<&wgpu::BindGroupLayout>> = bgls.iter().map(|b| Some(*b)).collect();
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    let targets = [Some(wgpu::ColorTargetState {
        format,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    })];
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
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// A full-screen pass into `target`, timed under `label` by the GPU's
/// clock.
fn pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    clock: &mut gpu::FrameClock,
    target: &wgpu::TextureView,
    label: &'static str,
) -> wgpu::RenderPass<'a> {
    clock.render_pass(
        encoder,
        label,
        &wgpu::RenderPassDescriptor {
            label: Some(label),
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
        },
    )
}

/// A pass into `target` with a depth buffer, cleared; the picture is
/// cleared too (`clear`) or kept and drawn over. Timed under `label`.
fn depth_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    clock: &mut gpu::FrameClock,
    target: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    label: &'static str,
    clear: bool,
) -> wgpu::RenderPass<'a> {
    clock.render_pass(
        encoder,
        label,
        &wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if clear {
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    // (Nearer is greater: `chunkpass::depth`.)
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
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
        if let Some(w) = self.world_made(gpu) {
            w.chunks.put(gpu, key, corner, mesh, code);
        }
    }

    /// The world's passes, begun on their thread if they are not yet.
    fn world_passes(&mut self, gpu: &Gpu) -> &mut work::Later<WorldPass> {
        world_passes(&mut self.world, gpu, &self.shape)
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
        // A new world begins at the cheapest far march again.
        self.far_share = FarShare::new(self.room);
        if let Some(w) = self.world.as_mut().and_then(work::Later::get) {
            w.chunks.clear();
        }
    }

    pub fn chunk_remove(&mut self, key: world_gen::explore::ChunkKey) {
        if let Some(w) = self.world.as_mut().and_then(work::Later::get) {
            w.chunks.remove(key);
        }
    }

    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, size: [u32; 2]) -> Renderer {
        let device = &gpu.device;
        let uniform = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampler_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let module = |label: &str, src: &str| gpu::wgsl::module(device, label, &[src]);
        let buffer = |label: &str, size: u64| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("march"),
            entries: &[uniform(0)],
        });
        let ubuf = buffer("march", std::mem::size_of::<Uniform>() as u64);
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("march"),
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ubuf.as_entire_binding(),
            }],
        });
        let pipeline = fullscreen(
            device,
            "fractal surf march",
            &module("march", &shader()),
            &[&bgl],
            HDR,
            None,
        );
        let resolve_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("resolve"),
            entries: &[uniform(0), texture(1), texture(2), sampler_entry(3)],
        });
        let resolve = fullscreen(
            device,
            "fractal surf resolve",
            &module("resolve", &resolve_shader()),
            &[&resolve_bgl],
            HDR,
            None,
        );
        let resolve_ubuf = buffer("resolve", std::mem::size_of::<ResolveU>() as u64);
        let blit_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("finish"),
            entries: &[uniform(0), texture(1), sampler_entry(2)],
        });
        let blit = fullscreen(
            device,
            "fractal surf finish",
            &module("finish", &format!("{}{}", depth_const(), POST)),
            &[&blit_bgl],
            format,
            None,
        );
        let blit_ubuf = buffer("finish", 16 * POST_VECS as u64);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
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
            sampler,
            world: None,
            seen: None,
            shape: Shape::default(),
            fx: [[0.0; 4]; FX],
            creatures: None,
            blank: false,
            light: None,
            far: std::env::var_os("FRACTAL_SURF_NO_FAR").is_none(),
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
            far_share: FarShare::default(),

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
        // A world's far part is resolved at the march's size (it is far
        // and soft, and what is near is triangles at the window's own);
        // the old field's picture at the window's.
        let world = self.seen.is_some();
        let kept = if world { march } else { window };
        if self
            .targets
            .as_ref()
            .is_some_and(|t| t.window == window && t.march == march && t.world == world)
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
        let low = tex("march", march, HDR);
        let hist = [tex("history 0", kept, HDR), tex("history 1", kept, HDR)];
        let depth = crate::sets::fractal_surf::chunkpass::DEPTH_FORMAT;
        let cover = tex("cover", march, HDR);
        let cover_depth = tex("cover depth", march, depth);
        let scene = tex("scene", window, HDR);
        let scene_depth = tex("scene depth", window, depth);
        let resolve_bind = |low: &wgpu::TextureView, prev: &wgpu::TextureView| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("resolve"),
                layout: &self.resolve_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.resolve_ubuf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(low),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(prev),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
        };
        let post_bind = |src: &wgpu::TextureView| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("finish"),
                layout: &self.blit_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.blit_ubuf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(src),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
        };
        let resolve = [resolve_bind(&low, &hist[0]), resolve_bind(&low, &hist[1])];
        let far = tex("far", march.map(|v| v.div_ceil(FAR_BLOCK)), HDR);
        let resolve_far = [resolve_bind(&far, &hist[0]), resolve_bind(&far, &hist[1])];
        let post = [post_bind(&hist[0]), post_bind(&hist[1])];
        let post_scene = post_bind(&scene);
        self.targets = Some(Targets {
            world,
            window,
            inner,
            march,
            low,
            hist,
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
        // The far march's share of this frame, and the picture's size by
        // it (before the frame's clock begins: the budget counts the frames
        // begun before it).
        let (clock, when) = (&self.clock, self.when);
        let bands = self.far_share.frame(self.seen.is_some(), |b| match when {
            Some((now, period)) => b.frame(clock, now, period),
            None => b.load(),
        });
        if self.seen.is_some() {
            self.scale = world_scale(self.world_scale) * self.far_share.scale();
            crate::sets::fractal_surf::prof::add("n:far bands", f64::from(bands));
            crate::sets::fractal_surf::prof::add("n:far coarse", f64::from(self.far_share.coarse()));
            crate::sets::fractal_surf::prof::add("n:far scale", f64::from(self.far_share.scale()));
        }
        self.targets(gpu);
        // A jump (a teleport, the title to play) is a cut: no history.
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
            crate::sets::fractal_surf::prof::gpu(&self.clock);
        }
        let k = self.frame % 16 + 1;
        let jit = [halton(k, 2) - 0.5, halton(k, 3) - 0.5];
        // Which pixel of each 4 by 4 block the far world's march takes this
        // frame: all sixteen in turn, scattered.
        // (A turn lasts as many frames as the far picture has bands.)
        let band = self.frame % bands;
        let turn = ((self.frame / bands * 37) % FAR_TURNS) as f32;
        // The world's march, where a world is seen: its buffers follow the
        // view, its uniform the camera.
        if let Some(seen) = self.seen.clone() {
            // (A world seen has its passes: the game waits for them, and a
            // picture of a world wants them.)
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
                sky: [[0.0; 4]; 11],
                sky_flow: 0.0,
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
                    let reach = crate::sets::fractal_surf::chunkpass::SHADOW_REACH;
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
                // (w: the far march's turn, with which of how many bands of
                // its picture it takes this frame.)
                fill: fill
                    .extend(if self.far {
                        turn + 1000.0 * band as f32 + 100_000.0 * bands as f32
                    } else {
                        -2.0
                    })
                    .to_array(),
                fill_col: l.fill_col.extend(0.0).to_array(),
                ambient: l.ambient.extend(0.0).to_array(),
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
                jit: [jit[0], jit[1], t.inner[0] as f32, start],
                light,
                far: { [self.far_share.coarse(), 0.0, 0.0, 0.0] },
            };
            gpu.queue
                .write_buffer(&world.ubuf, 0, bytemuck::bytes_of(&wu));
            world.chunks.place(
                gpu,
                seen.origin,
                &crate::sets::fractal_surf::chunkpass::Sight {
                    sun: l.sun,
                    ..sight
                },
            );
            // The swarms' lights, each carried on from where the
            // simulation last had it.
            if let Some(shot) = &self.creatures {
                let age = shot.when.elapsed().as_secs_f32().min(0.25);
                let mut data: Vec<f32> =
                    Vec::with_capacity(shot.lights.len() * crate::sets::fractal_surf::chunkpass::LIGHT);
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
                        data.extend_from_slice(&[
                            at.x,
                            at.y,
                            at.z,
                            n.size / 12.0,
                            c.x,
                            c.y,
                            c.z,
                            0.0,
                        ]);
                    }
                }
                world.chunks.lights(gpu, &data);
            }
            // The sky: this frame's band of it, or all of it when the
            // fractal is another (a new region's).
            let mut su = l.sky;
            let which = [su[10][0], su[8][0], su[8][1], su[8][2], su[8][3]];
            let whole = world.sky_whole != Some(which);
            world.sky_whole = Some(which);
            su[1][3] = 0.06 * (std::f32::consts::TAU * v.time * l.sky_flow).sin();
            su[2][3] = (v.time / 150.0).fract();
            su[3][3] = (v.time * 0.0015).fract();
            world.sky.paint(gpu, encoder, &su, whole, &mut self.clock);
            if world.sky_over.is_none() {
                world.sky_over = Some([
                    world.sky.over(&gpu.device, &t.hist[0]),
                    world.sky.over(&gpu.device, &t.hist[1]),
                ]);
            }
            if world.march_bind.is_none() {
                world.march_bind = Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("world march"),
                    layout: &world.march_bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: world.ubuf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&t.cover),
                        },
                    ],
                }));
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
                [w, h, w, h]
            } else {
                [full[0], full[1], w, h]
            },
            misc: [
                if self.seen.is_some() { turn } else { -1.0 },
                if self.prev.is_some() { 1.0 } else { 0.0 },
                jit[0],
                jit[1],
            ],
            haze: match self.light.filter(|_| self.seen.is_some()) {
                Some(g) => g.haze.extend(g.fog_end * FAR * DEPTH).to_array(),
                None => [0.0; 4],
            },
        };
        gpu.queue
            .write_buffer(&self.resolve_ubuf, 0, bytemuck::bytes_of(&r));
        self.prev = Some(cam);
        let post = match self.light.filter(|_| self.seen.is_some()) {
            Some(g) => {
                let b = g.balance.to_cols_array_2d();
                [
                    [full[0], full[1], v.rush, v.time],
                    [1.0, g.saturation, g.contrast, 0.0],
                    // w: no sharpening (the near world is triangles at
                    // the window's own size already).
                    [b[0][0], b[0][1], b[0][2], 1.0],
                    [b[1][0], b[1][1], b[1][2], 0.0],
                    [b[2][0], b[2][1], b[2][2], 0.0],
                ]
            }
            None => [
                [full[0], full[1], v.rush, v.time],
                [l.exposure, l.saturation, l.contrast, l.warmth],
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ],
        };
        let mut all = [[0.0f32; 4]; POST_VECS];
        all[..5].copy_from_slice(&post);
        all[5] = eye.extend(th).to_array();
        all[6] = fwd.extend(0.0).to_array();
        all[7] = right.extend(0.0).to_array();
        all[8] = up.extend(0.0).to_array();
        all[9..].copy_from_slice(&self.fx);
        gpu.queue
            .write_buffer(&self.blit_ubuf, 0, bytemuck::bytes_of(&all));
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
            // How far the chunks' surface is, at the march's size.
            let mut p = depth_pass(
                encoder,
                &mut self.clock,
                &t.cover,
                &t.cover_depth,
                "cover",
                true,
            );
            p.set_bind_group(0, &w.cam_bind, &[]);
            if chunks {
                w.chunks.draw(&mut p, crate::sets::fractal_surf::chunkpass::Draw::Cover);
            }
            drop(p);
            // The sun's shadow map, when its turn comes.
            if w.shadow_now {
                let mut p = self.clock.render_pass(
                    encoder,
                    "shadow",
                    &wgpu::RenderPassDescriptor {
                        label: Some("shadow"),
                        color_attachments: &[],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &w.chunks.shadow_view,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(1.0),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    },
                );
                p.set_bind_group(0, &w.cam_bind, &[]);
                if chunks {
                    w.chunks.draw(&mut p, crate::sets::fractal_surf::chunkpass::Draw::Shadow);
                }
            }
        }
        {
            let into = if world.is_some() { &t.far } else { &t.low };
            // Cleared to "not marched this frame" (alpha under 0), which
            // the resolve keeps its history for: the far world is marched
            // a band a frame.
            let mut p = self.clock.render_pass(
                encoder,
                "march",
                &wgpu::RenderPassDescriptor {
                    label: Some("march"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: into,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.0,
                                g: 0.0,
                                b: 0.0,
                                a: if world.is_some() { -1.0 } else { 0.0 },
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                },
            );
            match world {
                Some((w, held, march_bind)) => {
                    p.set_pipeline(&w.pipeline);
                    p.set_bind_group(0, march_bind, &[]);
                    p.set_bind_group(1, &held.bind, &[]);
                }
                None => {
                    p.set_pipeline(&self.pipeline);
                    p.set_bind_group(0, &self.bind, &[]);
                }
            }
            // While a world is being woven nothing is behind the menu's
            // words: the pass is left cleared.
            if world.is_some() || !self.blank {
                p.draw(0..3, 0..1);
            }
        }
        let resolving = if world.is_some() {
            t.resolve_far.get(old)
        } else {
            t.resolve.get(old)
        };
        if let (Some(hist), Some(bind)) = (t.hist.get(new), resolving) {
            let mut p = pass(encoder, &mut self.clock, hist, "resolve");
            p.set_pipeline(&self.resolve);
            p.set_bind_group(0, bind, &[]);
            p.draw(0..3, 0..1);
        }
        // The scene: the far world as resolved, the chunks drawn over it.
        if let Some((w, _, _)) = world {
            // The chunks, then behind them (wherever they left the view
            // open) the far world as resolved and the sky where it met
            // nothing, composed at the window's size; the motes over all.
            let mut p = depth_pass(
                encoder,
                &mut self.clock,
                &t.scene,
                &t.scene_depth,
                "chunks",
                true,
            );
            p.set_bind_group(0, &w.cam_bind, &[]);
            if chunks {
                w.chunks.draw(&mut p, crate::sets::fractal_surf::chunkpass::Draw::Lit);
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
        if let Some(bind) = finish {
            let mut p = pass(encoder, &mut self.clock, target, "finish");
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
            let _t = crate::sets::fractal_surf::prof::span("cpu:submit");
            gpu.queue.submit([encoder.finish()]);
        }
        self.clock.after();
        // Profiling, every frame is waited for and read, so no slow frame
        // goes unseen.
        if crate::sets::fractal_surf::prof::on() {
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
    let (look, _) = crate::sets::fractal_surf::look::at(Vec3::ZERO);
    let region = map.region_at(spawn.at);
    renderer.light = Some(WorldLight::of(&region.look()));
    lines.push_str(&format!("in {}: {:?}\n", region.name(), renderer.light));
    // The spawn stands 2 m over its floor; the eye is 64 u over the feet.
    let start = crate::sets::fractal_surf::place::Start::of(&spawn, origin);
    let eye = start.pos - Vec3::Y * 0.5 + crate::sets::fractal_surf::body::metres(Vec3::Y * crate::sets::fractal_surf::body::EYE);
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
            rush: 0.0,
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

