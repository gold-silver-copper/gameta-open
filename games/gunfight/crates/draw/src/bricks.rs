//! The world image, drawn by the bricks compute shader
//! (`assets/shaders/bricks.wesl`) from the engine's matter: the still map's
//! chunk columns (`still`) kept in one pool of words on the GPU, written
//! again only where the still matter changed, found through a table of the
//! map's chunk-column slots; the moving things' columns (`moving`) after
//! them, made each frame; the look's tables, the still voxels' owners and
//! the frame's view beside them. The passes, a thread a world pixel: the
//! tiles' starting heights and lights, the ground under the tiles nothing
//! stands over, and each ray of the rest walked down through the bricks.
//! Before them, the sight's passes: what the player's eyes see (`gunfight_sim::sight::looker`),
//! what is out of it drawn as unseen. The air's pass stays idle until the
//! world has air to give it.
//!
//! The moving things are drawn between the last step and the next: each
//! body where it stood a step ago, carried toward where it stands now by
//! the frame's blend (`Blend`).

use std::collections::HashMap;

use glam::{IVec2, IVec3, Quat, UVec2, Vec2, Vec3};
use gunfight_sim::{Lamp, LampKind, World};
use seed::num::srgb_to_linear;
use voxphys::Owner;
use voxphys_matter::{MaterialId, Object, Pose, Voxel};

use crate::constants::{MOST_MATERIALS, R_SKY};
use crate::figures::{Figure, Prop, placed};
use crate::look::Look;
use crate::marks::Marks;
use crate::models::Models;
use crate::moving::{MovingMap, Region, Sampled};
use crate::pack::{PaintGpu, ViewGpu};
use crate::people::{Group, Groups};
use crate::pool::Pool;
use crate::still::{DENSITY, StillMap};
use crate::{DrawError, View};

const _: () = assert!(MOST_MATERIALS as usize == voxphys_matter::Materials::MOST);
const _: () = assert!(R_SKY == 14);

/// The shader, compiled from WESL and checked by naga as the crate built.
const SHADER: &str = include_str!(concat!(env!("OUT_DIR"), "/bricks.wgsl"));

/// The passes, in the order they run.
const ENTRIES: [&str; 9] = [
    "first_pass",
    "sight_cols_pass",
    "sight_pass",
    "air_pass",
    "tiles_pass",
    "ground_air_pass",
    "ground_pass",
    "ray_args",
    "ray_pass",
];

const IMAGE_BINDING: u32 = 9;

/// Reference illumination for visibility and the cached material tables.
/// Grade their output with the regional light, not the sight calculation.
struct Daylight {
    to_sun: Vec2,
    shadow_len: f32,
    sun: f32,
    sky: f32,
}

const CLEAR: Daylight = Daylight {
    to_sun: Vec2::new(-0.62, -0.78),
    shadow_len: 0.42,
    sun: 1.0,
    sky: 0.35,
};

impl Daylight {
    fn sun3(&self) -> Vec3 {
        Vec3::new(
            self.to_sun.x,
            self.to_sun.y,
            1.0 / self.shadow_len.max(0.01),
        )
        .normalize()
    }
}

/// Multipliers for the palette's encoded colours. Keep some moonlight even
/// under cloud, and warm the short transition through sunrise and sunset.
fn sky_colour(daylight: f32, cloud: f32, warmth: f32) -> Vec3 {
    let night = Vec3::new(0.56, 0.66, 0.83);
    let noon = Vec3::ONE + warmth * Vec3::new(0.045, 0.0, -0.055);
    let twilight = 4.0 * daylight * (1.0 - daylight) * (1.0 - cloud);
    let clear = night.lerp(noon, daylight) + twilight * Vec3::new(0.21, -0.015, -0.13);
    clear * Vec3::ONE.lerp(Vec3::new(0.81, 0.87, 0.94), cloud * daylight)
}

fn atmosphere(view: &mut ViewGpu, world: &World, sky: Option<gunfight_sim::calendar::Weather>) {
    let w = sky.unwrap_or_else(|| gunfight_sim::calendar::weather(world));
    view.daylight = sky_colour(w.daylight, w.cloud, w.warmth).to_array();
    // Fresh greens in spring, ochre in autumn and pale straw under frost.
    let autumn = (-w.green).max(0.0);
    let frost = (-w.warmth).max(0.0).powi(4);
    let turf = Vec3::ONE
        + Vec3::new(-0.06, 0.09, 0.0) * w.green.max(0.0)
        + Vec3::new(0.42, -0.11, -0.19) * autumn
        + Vec3::new(0.35, 0.05, 0.48) * frost;
    view.turf = turf.to_array();
    view.rain = w.rain;
    view.snow = w.snow;
    if w.rain > 0.25 {
        view.flags |= 1;
    }
    view.fall_tick = world.steps as u32;
    view.fall_seed = world.seed;
    view.time = world.steps as f32 * gunfight_sim::STEP_S;
    let low = (1.0 - w.daylight).clamp(0.0, 1.0);
    view.s_lamp = 1.1 + 3.1 * low;
    view.s_beam_edge = 1.65;
    view.s_sky_up = 3.0;
    // Modulate local fixture colour by scene warmth: warm amber tungsten in
    // dim/dawn/dusk/lower-storey interiors, crisp clinical white on cold floors.
    let warm = Vec3::new(1.0, 0.78, 0.48);
    let cold = Vec3::new(0.86, 0.94, 1.0);
    let t = ((w.warmth + 0.6) / 1.4).clamp(0.0, 1.0);
    let lamp_srgb = cold.lerp(warm, t);
    view.lamp_c = [lamp_srgb.x, lamp_srgb.y, lamp_srgb.z].map(srgb_to_linear);
    // Subtle atmospheric haze during heavy rain or overcast twilight.
    let rain_mist = ((w.rain - 0.35) / 0.65).clamp(0.0, 1.0);
    let dusk_mist = ((w.cloud - 0.60) / 0.40).clamp(0.0, 1.0) * low;
    let haze = (rain_mist * 0.012 + dusk_mist * 0.008).min(0.015)
        + 0.055 * w.fog.clamp(0.0, 1.0);
    view.haze = haze;
    if haze > 0.0 {
        let hz = Vec3::new(0.62, 0.70, 0.80).lerp(Vec3::new(0.45, 0.52, 0.64), low);
        view.haze_r = srgb_to_linear(hz.x);
        view.haze_g = srgb_to_linear(hz.y);
        view.haze_b = srgb_to_linear(hz.z);
    }
}

/// Where each body stood at the last two steps the frames saw, by its
/// key: what a frame draws it between.
#[derive(Default)]
struct Blend {
    step: Option<u64>,
    poses: HashMap<u64, (Pose, Pose)>,
    prev: HashMap<u64, (Pose, Pose)>,
}

impl Blend {
    /// Taken up to the world's step (`now`: each body's key and pose):
    /// on a new step, each body's last pose becomes its one before.
    fn follow(&mut self, step: u64, now: impl Iterator<Item = (u64, Pose)>) {
        if self.step == Some(step) {
            return;
        }
        self.step = Some(step);
        self.prev.clear();
        std::mem::swap(&mut self.prev, &mut self.poses);
        for (key, pose) in now {
            let before = self.prev.get(&key).map_or(pose, |p| p.1);
            self.poses.insert(key, (before, pose));
        }
    }

    /// Body `key` (now at `pose`) `blend` of the way from its last step to
    /// this one; a jump of more than a metre is not smoothed.
    fn at(&self, key: u64, pose: Pose, blend: f32) -> Pose {
        let Some(&(before, _)) = self.poses.get(&key) else {
            return pose;
        };
        if before.at.distance_squared(pose.at) > 1.0 {
            return pose;
        }
        let t = blend.clamp(0.0, 1.0);
        Pose {
            at: before.at.lerp(pose.at, t),
            rot: before.rot.slerp(pose.rot, t),
        }
    }
}

/// How the frame's world image covers the picture: the world pixel at the
/// image's bottom left (in the image's own pixels, `32 / stride` a metre), the
/// image's size, the world voxels a pixel of it stands for, how many of
/// the picture's pixels a pixel of it takes, and where in the image the
/// picture's top left falls (the picture's pixels).
#[derive(Debug, Clone, Copy)]
pub struct Canvas {
    pub origin: IVec2,
    pub size: UVec2,
    pub stride: i32,
    pub enlarge: u32,
    pub offset: IVec2,
}

impl Canvas {
    /// The canvas for a picture `size` pixels seen through `view`: the image
    /// drawn at 32 world pixels a metre (16 when the view takes fewer than
    /// 32 pixels a metre: every other ray), enlarged by the nearest whole
    /// number to what the view asks.
    pub fn of(view: View, [w, h]: [u32; 2]) -> Self {
        let ppm = if view.pixels_per_m.is_finite() {
            view.pixels_per_m.max(16.0)
        } else {
            DENSITY
        };
        let density = if ppm >= DENSITY {
            DENSITY
        } else {
            DENSITY / 2.0
        };
        let enlarge = (ppm / density).round().max(1.0) as u32;
        let size = UVec2::new(w.div_ceil(enlarge) + 2, h.div_ceil(enlarge) + 2);
        let c = if view.centre.is_finite() {
            view.centre * density
        } else {
            Vec2::ZERO
        };
        let origin = c.floor().as_ivec2() - (size / 2).as_ivec2();
        let k = enlarge as f32;
        let ox = ((c.x - origin.x as f32) * k - w as f32 / 2.0).round() as i32;
        let oy = ((size.y as f32 - (c.y - origin.y as f32)) * k - h as f32 / 2.0).round() as i32;
        Self {
            origin,
            size,
            stride: (DENSITY / density).round() as i32,
            enlarge,
            offset: IVec2::new(ox.max(0), oy.max(0)),
        }
    }
}

impl View {
    /// The same world pixel and eye as the upscaler and `trace_pixel`.
    /// XY at height z is `floor + rise * z`, not the floor point itself.
    pub fn pixel_line(self, pixel: Vec2, size: [u32; 2]) -> Option<(Vec2, Vec2)> {
        static HEIGHT: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
        let height = (*HEIGHT.get_or_init(|| Look::load().ok().map(|look| look.camera_m)))?;
        let canvas = Canvas::of(self, size);
        let image = ((pixel + canvas.offset.as_vec2()) / canvas.enlarge as f32).floor();
        let column =
            canvas.origin.as_vec2() + Vec2::new(image.x, canvas.size.y as f32 - 1.0 - image.y);
        let floor = (column * canvas.stride as f32 + 0.5) / DENSITY;
        let eye = ((self.centre * DENSITY).floor() + 0.5) / DENSITY;
        Some((floor, (eye - floor) / height))
    }
}

/// A storage buffer that grows to what it is asked to hold.
#[derive(Default)]
struct Grow {
    buffer: Option<wgpu::Buffer>,
    size: u64,
    epoch: u64,
}

impl Grow {
    /// At least `bytes` (and 256); true if made anew.
    fn ensure(
        &mut self,
        device: &wgpu::Device,
        label: &'static str,
        bytes: u64,
        extra: wgpu::BufferUsages,
    ) -> bool {
        let want = bytes.max(256);
        if self.buffer.is_some() && self.size >= want {
            return false;
        }
        let size = want
            .next_power_of_two()
            .min(device.limits().max_storage_buffer_binding_size)
            .max(want);
        self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | extra,
            mapped_at_creation: false,
        }));
        self.size = size;
        self.epoch += 1;
        true
    }

    /// `data` written from its start (grown to hold it first).
    fn put(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        label: &'static str,
        data: &[u8],
    ) {
        self.ensure(
            device,
            label,
            data.len() as u64,
            wgpu::BufferUsages::empty(),
        );
        if let Some(b) = &self.buffer
            && !data.is_empty()
        {
            queue.write_buffer(b, 0, data);
        }
    }
}

/// The passes' buffers: those of group 0, and the dispatches' (`args`).
#[derive(Default)]
struct Buffers {
    pool_buf: Grow,
    view: Grow,
    tables_buf: Grow,
    s_slots: Grow,
    d_slots: Grow,
    overlay: Grow,
    owners: Grow,
    paints: Grow,
    lights: Grow,
    tiles: Grow,
    counts: Grow,
    args: Grow,
    lists: Grow,
    marks: Grow,
    sight: Grow,
    smoke: Grow,
    air: Grow,
    sight_cols: Grow,
    pick: Grow,
    ground_air: Grow,
}

impl Buffers {
    /// Group 0's buffers in the shader's order: each one's binding, and
    /// whether the shader writes it.
    fn bound(&self) -> [(u32, bool, &Grow); 19] {
        [
            (0, false, &self.view),
            (1, false, &self.tables_buf),
            (2, false, &self.s_slots),
            (3, false, &self.pool_buf),
            (4, false, &self.d_slots),
            (5, false, &self.overlay),
            (6, false, &self.owners),
            (7, false, &self.paints),
            (8, false, &self.lights),
            (10, true, &self.tiles),
            (11, true, &self.counts),
            (12, true, &self.lists),
            (13, false, &self.marks),
            (14, true, &self.sight),
            (15, false, &self.smoke),
            (16, true, &self.air),
            (17, true, &self.sight_cols),
            (18, true, &self.pick),
            (19, true, &self.ground_air),
        ]
    }
    fn generation(&self) -> u64 {
        let mut h = self.args.epoch.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        for (b, _, g) in self.bound() {
            h = h.rotate_left(5)
                ^ g.epoch
                    .wrapping_add(u64::from(b))
                    .wrapping_mul(0xbf58_476d_1ce4_e5b9);
        }
        h
    }
}

/// Cached world image texture, its two views, size, and allocation generation.
struct WorldImage {
    texture: wgpu::Texture,
    write: wgpu::TextureView,
    shown: wgpu::TextureView,
    size: UVec2,
    epoch: u64,
}

/// The GPU's side of the bricks.
pub struct Bricks {
    pub first: Option<crate::FirstPerson>,
    look: Look,
    models: Models,
    /// Whether the content has been checked against the models.
    checked: bool,
    /// People and things drawn from fixed transforms (`Renderer::lineup`).
    pub lineup: (Vec<Figure>, Vec<Prop>),
    layout: wgpu::BindGroupLayout,
    args_layout: wgpu::BindGroupLayout,
    pipelines: Vec<wgpu::ComputePipeline>,
    still: StillMap,
    moving: MovingMap,
    orchard: crate::orchard::Stand,
    bundles: crate::bundles::Bundles,
    pool: Pool,
    /// The look's tables, made for the still map and materials they were
    /// made for.
    tables: Option<(u64, usize)>,
    /// The ground's map the tables hold, made for the still map it was
    /// made of: a material shared mid-fight (an item's first fall) remakes
    /// the tables, not the map (39 ms a whole map on desk).
    ground: Option<(u64, Vec<u32>)>,
    buf: Buffers,
    /// The world image: written by the passes (`Rgba8Unorm`, its bytes the
    /// palette's sRGB), read through an sRGB view; and its size.
    image: Option<WorldImage>,
    /// Cached compute bind groups, invalidated only when buffers or image reallocate.
    bind_cache: Option<(u64, u64, wgpu::BindGroup, wgpu::BindGroup)>,
    blend: Blend,
    lying: Marks,
    effects: crate::effects::Effects,
    dynamic: Vec<u32>,
    d_slots_words: Vec<u32>,
    uploaded_dynamic_gen: u64,
    last_paints: Vec<PaintGpu>,
    material_tones: HashMap<(u8, u8), u8>,
    material_tones_key: Option<(u64, usize)>,
    item_nearest: HashMap<[u32; 3], u8>,
    light_words: Vec<f32>,
    torches: Vec<(bool, f32, u32, Vec3, Vec3)>,
    near_lamps: Vec<(f32, Lamp)>,
    clear_mat: [bool; 256],
    clear_mat_len: usize,
    smoke_words: Vec<u32>,
    lamps: Option<(u64, Vec<Lamp>)>,
    lamp_meshes: [Object; 3],
}

/// What the frame's passes dispatch.
pub struct Work {
    bind: wgpu::BindGroup,
    args: wgpu::BindGroup,
    image: UVec2,
    air: Option<u32>,
    ground_air: Option<UVec2>,
    /// The sight passes' rays, and its region's columns (its rows a whole
    /// number of words long); none, no eyes.
    sight: Option<UVec2>,
}

fn storage(binding: u32, writes: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: !writes },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn bytes<T: bytemuck::Pod>(v: &[T]) -> &[u8] {
    bytemuck::cast_slice(v)
}

fn compact_before_growth(top: u32, cap: u32, waste: u32, moving: usize, limit: u64) -> bool {
    waste > 0 && (top > cap || u64::from(top) + moving as u64 > limit / 4)
}

impl Bricks {
    pub fn new(device: &wgpu::Device) -> Result<Self, DrawError> {
        let look = Look::load()?;
        let lamp_meshes = build_lamp_meshes(&look);
        let models = Models::load()?;
        let buf = Buffers::default();
        let mut entries: Vec<wgpu::BindGroupLayoutEntry> =
            buf.bound().iter().map(|&(b, w, _)| storage(b, w)).collect();
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: IMAGE_BINDING,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: wgpu::TextureFormat::Rgba8Unorm,
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bricks"),
            entries: &entries,
        });
        let args_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bricks dispatches"),
            entries: &[storage(0, true)],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bricks"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let one = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bricks"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let two = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bricks with dispatches"),
            bind_group_layouts: &[Some(&layout), Some(&args_layout)],
            immediate_size: 0,
        });
        let pipelines = ENTRIES
            .iter()
            .map(|entry| {
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: Some(if entry.ends_with("_args") { &two } else { &one }),
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        zero_initialize_workgroup_memory: false,
                        ..Default::default()
                    },
                    cache: None,
                })
            })
            .collect();
        Ok(Self {
            look,
            models,
            checked: false,
            first: None,
            lineup: (Vec::new(), Vec::new()),
            layout,
            args_layout,
            pipelines,
            still: StillMap::default(),
            moving: MovingMap::default(),
            orchard: crate::orchard::Stand::default(),
            bundles: crate::bundles::Bundles::default(),
            pool: Pool::default(),
            tables: None,
            ground: None,
            buf,
            image: None,
            bind_cache: None,
            blend: Blend::default(),
            lying: Marks::default(),
            effects: crate::effects::Effects::default(),
            dynamic: Vec::new(),
            d_slots_words: Vec::new(),
            uploaded_dynamic_gen: u64::MAX,
            last_paints: Vec::new(),
            material_tones: HashMap::new(),
            material_tones_key: None,
            item_nearest: HashMap::new(),
            light_words: Vec::new(),
            torches: Vec::new(),
            near_lamps: Vec::new(),
            clear_mat: [false; 256],
            clear_mat_len: usize::MAX,
            smoke_words: Vec::new(),
            lamps: None,
            lamp_meshes,
        })
    }

    /// The step just taken seen, for its effects.
    pub fn saw(&mut self, world: &World) {
        self.effects.saw(world, &self.look);
    }

    /// Drops world-lifetime voxel maps, GPU pool bookkeeping, pose history,
    /// marks and effects while keeping compiled pipelines, layouts, buffers,
    /// world image and immutable models.
    pub fn reset_world(&mut self) {
        self.lineup = (Vec::new(), Vec::new());
        self.still = StillMap::default();
        self.moving = MovingMap::default();
        self.orchard = crate::orchard::Stand::default();
        self.bundles = crate::bundles::Bundles::default();
        self.pool = Pool::default();
        self.tables = None;
        self.ground = None;
        self.blend = Blend::default();
        self.lying = Marks::default();
        self.effects = crate::effects::Effects::default();
        self.dynamic.clear();
        self.d_slots_words.clear();
        self.uploaded_dynamic_gen = u64::MAX;
        self.last_paints.clear();
        self.material_tones.clear();
        self.material_tones_key = None;
        self.item_nearest.clear();
        self.light_words.clear();
        self.clear_mat_len = usize::MAX;
        self.smoke_words.clear();
        self.lamps = None;
    }

    pub fn models(&self) -> &Models {
        &self.models
    }

    /// The frame's world laid and written to the GPU: the still map
    /// followed, the moving things sampled, the tables when they changed,
    /// the view. The world image's sRGB view to show, and the passes'
    /// work.
    pub fn prepare(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        world: &World,
        (view, canvas, blend): (View, Canvas, f32),
        sky: Option<gunfight_sim::calendar::Weather>,
        outline: Option<gunfight_sim::PersonId>,
    ) -> Result<(wgpu::TextureView, u64, Work), DrawError> {
        if !self.checked {
            self.models.check(&world.content)?;
            self.checked = true;
        }
        let scene = world.physics.scene();
        let still_object = scene
            .object(Owner::Still)
            .ok_or_else(|| DrawError("the world has no still matter".into()))?;
        let mats = world.physics.materials();
        if self.clear_mat_len != mats.len() {
            for (i, slot) in self.clear_mat.iter_mut().enumerate() {
                *slot = world
                    .content
                    .material(mats, MaterialId(i as u8))
                    .is_some_and(|m| m.look.clear);
            }
            self.clear_mat_len = mats.len();
        }
        self.still
            .follow_with_clear(still_object, &world.changes, &self.clear_mat);
        let d = DENSITY;
        // The camera over the view's middle, on a world voxel's centre.
        let centre = if view.centre.is_finite() {
            view.centre
        } else {
            Vec2::ZERO
        };
        let eye = (centre * d).floor() + 0.5;
        let hv = self.look.camera_m * d;
        let zcap = (self.look.tallest_m * d)
            .max(f32::from(self.still.tallest))
            .min(255.0);
        let light = CLEAR;
        let climb = light.to_sun * light.shadow_len;
        let region = if let Some(camera) = self.first {
            // Include off-axis occluders for sun shadows, independent of resolution.
            let centre = camera.eye.truncate() * d;
            let pad = Vec2::splat(crate::FirstPerson::RANGE_M * d + 3.0) + climb.abs() * zcap;
            Region {
                min: ((centre - pad) / 16.0).floor().as_ivec2(),
                max: ((centre + pad) / 16.0).floor().as_ivec2(),
            }
        } else {
            build_region(canvas, (eye, hv), zcap, climb)
        };
        let (paints, player_owner) = self.moving_things(world, (region, blend));
        // The still pool, then the moving columns after it.
        self.pool.keep(&self.still, region);
        let limit = device.limits().max_storage_buffer_binding_size;
        let mut dynamic_dirty = self.moving.generation() != self.uploaded_dynamic_gen;
        if dynamic_dirty {
            self.moving_records();
        }
        // Reserve the moving tail first. Compact before growing: a new GPU
        // buffer loses its contents, so we'll need every still record anyway.
        let moving = self.dynamic.len();
        let bytes_needed = |words: u32| (u64::from(words) + moving as u64) * 4;
        let target = |top: u32, cap: u32| {
            if top > cap {
                top.saturating_add(top / 4).max(1 << 16)
            } else {
                cap
            }
        };
        let current = target(self.pool.top, self.pool.cap);
        if !self.pool.was_fresh
            && (bytes_needed(current) > self.buf.pool_buf.size
                || compact_before_growth(
                    self.pool.top,
                    self.pool.cap,
                    self.pool.waste,
                    moving,
                    limit,
                ))
        {
            self.pool.forget();
            self.pool.keep(&self.still, region);
        }
        let minimum = bytes_needed(self.pool.top);
        if minimum > limit {
            return Err(DrawError(format!(
                "visible geometry requires {minimum} bytes; device allows {limit}"
            )));
        }
        let available = (limit / 4 - moving as u64).min(u64::from(u32::MAX)) as u32;
        let cap = target(self.pool.top, self.pool.cap).min(available);
        if cap != self.pool.cap {
            self.pool.cap = cap;
            self.moving_records();
            dynamic_dirty = true;
        }
        let need = bytes_needed(cap);
        if need > self.buf.pool_buf.size || self.buf.pool_buf.buffer.is_none() {
            self.buf.pool_buf.ensure(
                device,
                "bricks pool",
                (need + need / 4).min(limit),
                wgpu::BufferUsages::empty(),
            );
            dynamic_dirty = true;
        }
        let Some(pool) = &self.buf.pool_buf.buffer else {
            return Err(DrawError("the bricks' pool was not made".into()));
        };
        self.pool.drain_uploads(|at, words| {
            queue.write_buffer(pool, u64::from(at) * 4, bytes(words));
        });
        let gpu = (device, queue);
        if std::mem::take(&mut self.pool.slots_changed) || self.buf.s_slots.buffer.is_none() {
            self.buf
                .s_slots
                .put(gpu, "bricks slots", bytes(&self.pool.slots));
        }
        if dynamic_dirty {
            if !self.dynamic.is_empty() {
                queue.write_buffer(pool, u64::from(self.pool.cap) * 4, bytes(&self.dynamic));
            }
            self.buf
                .d_slots
                .put(gpu, "bricks moving slots", bytes(&self.d_slots_words));
            self.uploaded_dynamic_gen = self.moving.generation();
        }
        // The look's tables, for this map and these materials.
        let materials = world.physics.materials();
        let key = (self.still.id, materials.len());
        if self.tables != Some(key) {
            if self
                .ground
                .as_ref()
                .is_none_or(|(id, _)| *id != self.still.id)
            {
                self.ground = Some((self.still.id, crate::tables::ground_map(still_object)));
            }
            let ground = self.ground.as_ref().map_or(&[][..], |(_, g)| g.as_slice());
            let c = &self.look.colours;
            let rgb = |(r, g, b): (f32, f32, f32)| [r, g, b].map(srgb_to_linear);
            let shade = crate::tables::ShadeLut {
                sun3: light.sun3(),
                sun: light.sun,
                sky: light.sky,
                sun_c: rgb(c.sun),
                sky_c: rgb(c.sky),
                white: self.look.light.white
                    * ((light.sun + light.sky) / self.look.light.white).powf(self.look.light.adapt),
                knee: self.look.light.knee,
                shoulder: self.look.light.shoulder,
            };
            let tables =
                crate::tables::look_tables(&self.look, (materials, &world.content), ground, shade);
            self.buf
                .tables_buf
                .put(gpu, "bricks tables", bytes(&tables));
            self.tables = Some(key);
            self.lying = Marks::default();
        }
        let (look, content) = (&self.look, &world.content);
        let code = |m| crate::tables::material_code(look, (materials, content), m, 0);
        if self.lying.keep(world, (still_object, canvas.stride), code) {
            let m = &self.lying;
            let owners = crate::tables::owner_words(m.lo, m.across, still_object.voxel_m());
            self.buf.owners.put(gpu, "bricks owners", bytes(&owners));
            self.buf.marks.put(gpu, "bricks marks", bytes(&m.words));
            self.buf.overlay.put(gpu, "bricks paint", bytes(&m.paint));
        }
        let mut v = self.view_gpu(canvas, (eye, hv, zcap), &light);
        atmosphere(&mut v, world, sky);
        if let Some(camera) = self.first {
            (v.eye_x, v.eye_y, v.hv) = (camera.eye * d).into();
            (v.dir_x, v.dir_y, v.dir_z) = camera.forward.into();
            v.half_tan = (camera.vertical_fov * 0.5).tan();
            v.far_m = crate::FirstPerson::RANGE_M;
            v.player_owner = player_owner;
        } else {
            self.sight_words(&mut v, canvas, world, player_owner);
        }
        let cell_m = crate::map::SIDE as f32 / DENSITY;
        let reg_min = region.min.as_vec2() * cell_m;
        let reg_max = (region.max + IVec2::ONE).as_vec2() * cell_m;
        if world.lamps.is_empty() && self.lamps.as_ref().is_none_or(|(id, _)| *id != self.still.id) {
            self.lamps = Some((self.still.id, derive_lamps(world, still_object)));
        }
        let w = sky.unwrap_or_else(|| gunfight_sim::calendar::weather(world));
        self.light_words.clear();
        let n_lamps = self.pack_visible_lamps(world, w.daylight, centre, (reg_min, reg_max));
        let (n_flashes, n_streaks) = self.effects.append_lights(
            world,
            blend,
            (reg_min, reg_max),
            32usize.saturating_sub(n_lamps as usize),
            &mut self.light_words,
        );
        v.n_lamps = n_lamps;
        v.n_flashes = n_flashes;
        v.n_streaks = n_streaks;
        self.buf
            .lights
            .ensure(device, "bricks lights", 32 * 48, wgpu::BufferUsages::empty());
        self.buf
            .smoke
            .ensure(device, "bricks smoke", 8192, wgpu::BufferUsages::empty());
        self.buf
            .air
            .ensure(device, "bricks air", 16384, wgpu::BufferUsages::empty());
        if !self.light_words.is_empty() {
            self.buf
                .lights
                .put(gpu, "bricks lights", bytes(&self.light_words));
        }
        let mut air_cells = None;
        if let Some(smoke_box) =
            self.effects
                .pack_smoke(world, blend, (reg_min, reg_max), &mut self.smoke_words)
        {
            self.buf
                .smoke
                .put(gpu, "bricks smoke", bytes(&self.smoke_words));
            let air_m = 0.375f32;
            let ax0 = (smoke_box.min_m.x / air_m).floor() as i32;
            let ay0 = (smoke_box.min_m.y / air_m).floor() as i32;
            let ax1 = (smoke_box.max_m.x / air_m).ceil() as i32;
            let ay1 = (smoke_box.max_m.y / air_m).ceil() as i32;
            let aw = (ax1 - ax0).clamp(1, 64) as u32;
            let ah = (ay1 - ay0).clamp(1, 64) as u32;
            let an = 8u32;
            v.n_clouds = smoke_box.n_blocks;
            v.air_x = ax0;
            v.air_y = ay0;
            v.air_w = aw;
            v.air_h = ah;
            v.air_n = an;
            v.air_m = air_m;
            let cells = aw * ah * an;
            self.buf
                .air
                .ensure(device, "bricks air", u64::from(cells) * 16, wgpu::BufferUsages::empty());
            air_cells = Some(cells);
        }
        // Same owner numbering as people::groups, before any culling.
        v.outline_owner = outline
            .and_then(|who| world.people.iter().position(|(id, _)| id == who))
            .map_or(0, |i| i as u32 + 1);
        v.n_paints = paints.len() as u32;
        if paints.iter().any(|p| p.glow != 0) {
            v.flags |= 2;
        }
        v.n_marks = self.lying.size;
        let (pt, pt_size) = self.lying.paint_grid;
        (v.pt_x, v.pt_y, v.pt_w, v.pt_h) = (pt.x, pt.y, pt_size.x as u32, pt_size.y as u32);
        self.buf
            .view
            .put(gpu, "bricks view", bytes(std::slice::from_ref(&v)));
        if self.buf.paints.buffer.is_none() || self.last_paints != paints {
            self.buf.paints.put(gpu, "bricks paints", bytes(&paints));
            self.last_paints = paints;
        }
        let over = self.size_frame((device, queue), &v);
        let (write, shown, image_gen) = self.image_views(device, canvas)?;
        let buf_gen = self.buf.generation();
        let (bind, args) = match &self.bind_cache {
            Some((bg, ig, b, a)) if *bg == buf_gen && *ig == image_gen => (b.clone(), a.clone()),
            _ => {
                let bind = self.bind_all(device, &write)?;
                let args = (self.buf.args.buffer.as_ref())
                    .map(|b| {
                        let args = [b.as_entire_binding()];
                        gpu::post::bind(device, "bricks dispatches", &self.args_layout, &args)
                    })
                    .ok_or_else(|| DrawError("the bricks' dispatch buffer was not made".into()))?;
                self.bind_cache = Some((buf_gen, image_gen, bind.clone(), args.clone()));
                (bind, args)
            }
        };
        let ground_air = (v.air_n > 0 || v.n_clouds > 0).then_some(over);
        let sight =
            (v.has_eye != 0).then(|| UVec2::new(v.sight_rays, v.sr_w.div_ceil(32) * 32 * v.sr_h));
        let image = UVec2::new(v.size_x, v.size_y);
        Ok((
            shown,
            image_gen,
            Work {
                bind,
                args,
                image,
                air: air_cells,
                ground_air,
                sight,
            },
        ))
    }

    /// The frame's own buffers sized for view `v` (the work's count
    /// emptied; the sight's, for its region); those of what the world has
    /// none of yet (lights, air) made, empty. The air over the ground's
    /// reckoned pixels, across and down.
    fn size_frame(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), v: &ViewGpu) -> UVec2 {
        let gpu = (device, queue);
        let none = wgpu::BufferUsages::empty();
        self.buf.overlay.ensure(device, "bricks paint", 0, none);
        self.buf.lights.ensure(device, "bricks lights", 0, none);
        self.buf.marks.ensure(device, "bricks marks", 0, none);
        // What the eyes see: a word per column of the sight's region (each
        // emptied by the sight's first pass); its columns as the rays read
        // them: a bit each, then four words each.
        let columns = u64::from(v.sr_w * v.sr_h);
        self.buf
            .sight
            .ensure(device, "bricks sight", columns * 4, none);
        let bits = u64::from(v.sr_w.div_ceil(32) * v.sr_h).next_multiple_of(4) * 4;
        self.buf
            .sight_cols
            .ensure(device, "bricks sight columns", bits + columns * 16, none);
        self.buf.smoke.ensure(device, "bricks smoke", 0, none);
        self.buf.air.ensure(device, "bricks air", 0, none);
        self.buf.pick.ensure(device, "bricks pick", 16, none);
        let tiles = u64::from(v.size_x.div_ceil(8) * v.size_y.div_ceil(8));
        self.buf
            .tiles
            .ensure(device, "bricks tiles", tiles * 8, none);
        self.buf
            .lists
            .ensure(device, "bricks lists", tiles * 4, none);
        self.buf.counts.put(gpu, "bricks counts", bytes(&[0u32; 4]));
        self.buf.args.ensure(
            device,
            "bricks dispatches",
            12,
            wgpu::BufferUsages::INDIRECT,
        );
        let over = UVec2::new(v.size_x.div_ceil(4) + 1, v.size_y.div_ceil(4) + 1);
        let air_bytes = u64::from(over.x * over.y) * 32;
        self.buf
            .ground_air
            .ensure(device, "bricks air over the ground", air_bytes, none);
        over
    }

    /// The world image's views, written and shown, plus its allocation generation;
    /// the image and views are made again only when the canvas outgrows it.
    fn image_views(
        &mut self,
        device: &wgpu::Device,
        canvas: Canvas,
    ) -> Result<(wgpu::TextureView, wgpu::TextureView, u64), DrawError> {
        let want = canvas.size.max(UVec2::ONE);
        if self
            .image
            .as_ref()
            .is_none_or(|img| img.size.x < want.x || img.size.y < want.y)
        {
            let (has, next_epoch) = self
                .image
                .as_ref()
                .map_or((UVec2::ZERO, 1), |img| (img.size, img.epoch + 1));
            let size = want.max(has) + UVec2::splat(64);
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("world image"),
                size: wgpu::Extent3d {
                    width: size.x,
                    height: size.y,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[wgpu::TextureFormat::Rgba8UnormSrgb],
            });
            let write = texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("world image, written"),
                format: Some(wgpu::TextureFormat::Rgba8Unorm),
                ..Default::default()
            });
            let shown = texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("world image, shown"),
                format: Some(wgpu::TextureFormat::Rgba8UnormSrgb),
                usage: Some(wgpu::TextureUsages::TEXTURE_BINDING),
                ..Default::default()
            });
            self.image = Some(WorldImage {
                texture,
                write,
                shown,
                size,
                epoch: next_epoch,
            });
        }
        let Some(img) = &self.image else {
            return Err(DrawError("the world image was not made".into()));
        };
        let _ = &img.texture;
        Ok((img.write.clone(), img.shown.clone(), img.epoch))
    }

    /// The moving chunk columns as records after the pool's static part,
    /// and their slots over the frame's region.
    fn moving_records(&mut self) {
        self.moving
            .write_records(self.pool.cap, &mut self.dynamic, &mut self.d_slots_words);
    }

    fn bind_all(
        &self,
        device: &wgpu::Device,
        image: &wgpu::TextureView,
    ) -> Result<wgpu::BindGroup, DrawError> {
        let mut entries = Vec::with_capacity(20);
        for (binding, _, g) in self.buf.bound() {
            let b = g
                .buffer
                .as_ref()
                .ok_or_else(|| DrawError(format!("bricks: binding {binding} not made")))?;
            entries.push(wgpu::BindGroupEntry {
                binding,
                resource: b.as_entire_binding(),
            });
        }
        entries.push(wgpu::BindGroupEntry {
            binding: IMAGE_BINDING,
            resource: wgpu::BindingResource::TextureView(image),
        });
        Ok(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bricks"),
            layout: &self.layout,
            entries: &entries,
        }))
    }

    /// The passes recorded into `encoder`.
    pub fn dispatch(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        timer: &mut gpu::FrameClock,
        work: &Work,
    ) {
        let groups = |n: u32, by: u32| n.div_ceil(by).max(1);
        let image = (groups(work.image.x, 8), groups(work.image.y, 8));
        for (entry, pipeline) in ENTRIES.iter().zip(&self.pipelines) {
            if self.first.is_some() != (*entry == "first_pass") {
                continue;
            }
            let run = match *entry {
                "first_pass" => Some(image),
                "tiles_pass" | "ground_pass" => Some(image),
                "ground_air_pass" => work.ground_air.map(|g| (groups(g.x, 16), groups(g.y, 16))),
                "ray_args" => Some((1, 1)),
                "sight_cols_pass" => work.sight.map(|s| rows(groups(s.y, 64))),
                "sight_pass" => work.sight.map(|s| (s.x.max(1), 1)),
                "air_pass" => work.air.map(|n| rows(groups(n, 64))),
                // Dispatched by what `ray_args` counted.
                "ray_pass" => None,
                _ => continue,
            };
            // Nothing to run over: no air over the ground, no eyes.
            if run.is_none() && *entry != "ray_pass" {
                continue;
            }
            let mut pass = timer.compute_pass(encoder, entry);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &work.bind, &[]);
            if entry.ends_with("_args") {
                pass.set_bind_group(1, &work.args, &[]);
            }
            match (run, &self.buf.args.buffer) {
                (Some((x, y)), _) => pass.dispatch_workgroups(x, y, 1),
                (None, Some(args)) => pass.dispatch_workgroups_indirect(args, 0),
                (None, None) => {}
            }
        }
    }

    /// The moving things laid over chunk columns `region`: every body
    /// between its last step and this one by `blend`, in its person's paint
    /// group if it has one, and the shots' effects (`effects`). Their paints, and the
    /// player's owner number.
    fn moving_things(
        &mut self,
        world: &World,
        (region, blend): (Region, f32),
    ) -> (Vec<PaintGpu>, u32) {
        let scene = world.physics.scene();
        let (mut groups, mut figures) = crate::people::groups(world, &mut self.models, &self.look);
        figures.extend(self.lineup.0.iter().cloned());
        let props = &self.lineup.1;
        // Keep `groups.list` indices stable across all figures even when off-screen
        // figures are culled before model-part decomposition (`placed`).
        let of_model = groups.models(&self.models, &figures, props);
        let glow = groups.glow();
        let cell_m = crate::map::SIDE as f32 / DENSITY;
        let reg_min = region.min.as_vec2() * cell_m;
        let reg_max = (region.max + IVec2::ONE).as_vec2() * cell_m;
        let figures_len = figures.len();
        let mut visible_indices = Vec::with_capacity(figures_len);
        let mut visible_figures = Vec::with_capacity(figures_len);
        for (i, fig) in figures.into_iter().enumerate() {
            if figure_near_region(&fig, reg_min, reg_max) {
                visible_indices.push(i);
                visible_figures.push(fig);
            }
        }
        let placed = if self.first.is_some() {
            crate::figures::assemble(&self.models, &visible_figures, props, 0.0)
        } else {
            placed(&self.models, &visible_figures, props)
        };
        // Keep a 2 m (4 chunk) margin around `region` so `blend` already holds
        // previous poses before any body enters the rendered region.
        let body_region = Region {
            min: region.min - IVec2::splat(4),
            max: region.max + IVec2::splat(4),
        };
        let mut bundles = self.bundles.draw(world, &mut groups);
        let visible_bodies: Vec<(u64, &voxphys_matter::Object, Pose)> = scene
            .each()
            .filter_map(|(key, object, pose)| match key {
                Owner::Body(id)
                    if !groups.hidden.contains(&u64::from(id.0))
                        && crate::moving::overlaps_region(object, pose, body_region, DENSITY) =>
                {
                    Some((u64::from(id.0), object, pose))
                }
                _ => None,
            })
            .collect();
        self.blend.follow(
            world.steps,
            visible_bodies
                .iter()
                .map(|&(k, _, p)| (k, p))
                .chain(placed.iter().map(|p| (p.key, p.pose))),
        );
        self.effects.saw(world, &self.look);
        let streaks = self.effects.streaks(world, blend, (reg_min, reg_max));
        let mut things: Vec<Sampled> = visible_bodies
            .into_iter()
            .map(|(key, object, pose)| Sampled {
                object,
                pose: self.blend.at(key, pose, blend),
                key,
                group: groups.of_body.get(&key).copied(),
            })
            .collect();
        things.append(&mut bundles);
        self.orchard.draw(world, &mut groups, &mut things);
        things.extend(placed.iter().filter_map(|p| {
            // The eye sits inside the skull. Omit only its own head and
            // headwear. Keep the hands, held model and body on the same tick.
            let own = self.first.is_some() && visible_figures.get(p.of)
                .is_some_and(|f| f.owner == groups.player_owner && f.owner != 0);
            if own && p.part == Some(crate::Part::Head) {
                return None;
            }
            let group = if let Some(&orig) = visible_indices.get(p.of) {
                of_model.get(orig).copied()
            } else {
                of_model
                    .get(figures_len + p.of.saturating_sub(visible_indices.len()))
                    .copied()
            };
            Some(Sampled {
                object: &self.models.get(p.model)?.object,
                pose: if own { p.pose } else { self.blend.at(p.key, p.pose, blend) },
                key: p.key,
                group,
            })
        }));
        things.extend(streaks.iter().map(|s| Sampled {
            object: &s.object,
            pose: s.pose,
            key: s.key,
            group: Some(glow),
        }));
        // Render live world light fixtures as glowing overhead bulbs/bars.
        for (idx, lamp) in world.lamps.iter().enumerate() {
            if !lamp.alive {
                continue;
            }
            let p = lamp.at.truncate();
            if !p.cmpge(reg_min).all() || !p.cmple(reg_max).all() {
                continue;
            }
            let mesh_i = match lamp.kind {
                LampKind::Warm => 0,
                LampKind::Cool => 1,
                LampKind::Beacon => 2,
            };
            if let Some(object) = self.lamp_meshes.get(mesh_i) {
                things.push(Sampled {
                    object,
                    pose: Pose {
                        at: lamp.at,
                        rot: Quat::IDENTITY,
                    },
                    key: 0x4C41_4D50_0000_0000 | (idx as u64),
                    group: Some(glow),
                });
            }
        }
        self.moving.build(&things, (region, DENSITY, self.still.nz));
        (self.paints(world, &groups), groups.player_owner)
    }

    /// The frame's paints (`moving`'s, in its order): a person's voxel in
    /// its material's tone, its skin as what shows there (`Group::
    /// skin_tone`), its armour in its item's colour; an item's in its
    /// parts' colours; an effect's in its own colour, glowing, seen
    /// through (light, no matter).
    fn paints(&mut self, world: &World, groups: &Groups) -> Vec<PaintGpu> {
        let materials = world.physics.materials();
        let mat_key = (self.still.id, materials.len());
        if self.material_tones_key != Some(mat_key) {
            self.material_tones.clear();
            self.material_tones_key = Some(mat_key);
        }
        let (look, models, moving, material_tones, item_nearest) = (
            &self.look,
            &self.models,
            &self.moving,
            &mut self.material_tones,
            &mut self.item_nearest,
        );
        moving
            .paints
            .iter()
            .map(|&(g, code)| match groups.list.get(g as usize) {
                Some(Group::Model {
                    owner,
                    look,
                    skin,
                    hair,
                }) => {
                    let tone = models.tone(*look, (*skin, *hair), code as u8);
                    PaintGpu {
                        tone: u32::from(tone) | crate::people::FLAT_LIT,
                        owner: *owner,
                        ..PaintGpu::default()
                    }
                }
                Some(Group::Item { owner, item }) => {
                    let tone = item
                        .and_then(|i| crate::tables::item_rgb(world, code, i))
                        .map(|rgb| {
                            let bits = rgb.map(f32::to_bits);
                            if let Some(&t) = item_nearest.get(&bits) {
                                t
                            } else {
                                let t = look.nearest(rgb).code();
                                if item_nearest.len() < 4096 {
                                    item_nearest.insert(bits, t);
                                }
                                t
                            }
                        })
                        .unwrap_or_else(|| {
                            let key = ((code >> 8) as u8, code as u8);
                            *material_tones.entry(key).or_insert_with(|| {
                                let (m, t) = (voxphys_matter::MaterialId(key.0), key.1);
                                crate::tables::material_code(
                                    look,
                                    (materials, &world.content),
                                    m,
                                    t,
                                )
                                .unwrap_or(0)
                            })
                        });
                    // What lies loose is lit flat, as a person is: the
                    // shadow of a body beside it does not hide it.
                    let flat = if *owner == 0 {
                        crate::people::FLAT_LIT
                    } else {
                        0
                    };
                    PaintGpu {
                        tone: u32::from(tone) | flat,
                        owner: *owner,
                        ..PaintGpu::default()
                    }
                }
                Some(Group::Fixture) => PaintGpu {
                    tone: u32::from(code & 255),
                    ..PaintGpu::default()
                },
                Some(Group::Glow) => PaintGpu {
                    tone: u32::from(code & 255),
                    glow: 1,
                    owner: 0,
                    passes: 1,
                },
                None => PaintGpu::default(),
            })
            .collect()
    }

    /// The view's words of the player's eyes (`sight.wesl`): where (voxels,
    /// snapped to quarters: what they see changes as they cross a quarter,
    /// not as they creep), which way and what they reach, the light they
    /// need, the region the sight pass looks over (the cells the frame
    /// shows and the eyes', a cell about; a cell two voxel columns a side,
    /// or the picture's pixel if coarser) and its rays, and the player's
    /// own owner number (its body hides nothing from its eyes). An eye far
    /// off the view (put somewhere new, the view to follow it next frame)
    /// sees nothing this frame.
    fn sight_words(&self, v: &mut ViewGpu, canvas: Canvas, world: &World, player_owner: u32) {
        // The player's eyes as the one sight rule takes every pair.
        let eyes = world
            .player
            .and_then(|p| gunfight_sim::sight::looker(world, p));
        let need = &world.content.senses.sight.light;
        v.player_owner = player_owner;
        let s = canvas.stride;
        let size = canvas.size.as_ivec2() * s;
        let (lo, hi) = (
            canvas.origin * s,
            (canvas.origin + canvas.size.as_ivec2()) * s,
        );
        // At 6x zoom the edge pan can put the eyes 2.7 picture widths
        // from centre. Dropping them switches the shader to spectator sight.
        let pad = size * 3;
        let near =
            |p: Vec2| p.cmpge((lo - pad).as_vec2()).all() && p.cmple((hi + pad).as_vec2()).all();
        let Some((e, at)) = eyes
            .map(|e| (e, (e.eye * DENSITY * 4.0).round() / 4.0))
            .filter(|(_, at)| at.is_finite() && near(at.truncate()))
        else {
            v.has_eye = 0;
            return;
        };
        let cell = s.max(2);
        let a = at.truncate().floor().as_ivec2();
        let (r0, r1) = (lo.min(a) - cell, hi.max(a) + cell);
        let (r0, r1) = (
            r0.div_euclid(IVec2::splat(cell)),
            r1.div_euclid(IVec2::splat(cell)),
        );
        let rs = r1 - r0 + IVec2::ONE;
        v.has_eye = 1;
        (v.sight_x, v.sight_y, v.sight_z) = (at.x, at.y, at.z);
        (v.face_x, v.face_y) = (e.facing.x, e.facing.y);
        let e = e.view;
        (v.v_near, v.v_half, v.v_range) = (e.near_m, e.half_angle, e.range_m);
        (v.v_edge, v.v_fade, v.v_join, v.v_least) = (e.edge_rad, e.fade_m, e.join_m, e.least);
        (v.s_reach, v.s_power) = (need.reach_m, need.power);
        v.sight_rays = 2 * (rs.x + rs.y) as u32;
        v.sight_band = self.look.air.cell_m * DENSITY;
        (v.sr_x, v.sr_y, v.sr_w, v.sr_h) = (r0.x, r0.y, rs.x as u32, rs.y as u32);
        v.sight_cell = cell as u32;
    }

    /// The frame's view (the shader's `View`).
    fn view_gpu(
        &self,
        canvas: Canvas,
        (eye, hv, zcap): (Vec2, f32, f32),
        light: &Daylight,
    ) -> ViewGpu {
        let (sg, sg_size) = self.still.grid();
        let look = &self.look;
        let sun = light.sun3();
        let climb = light.to_sun * light.shadow_len;
        let c = &look.colours;
        let rgb = |(r, g, b): (f32, f32, f32)| [r, g, b].map(srgb_to_linear);
        ViewGpu {
            origin_x: canvas.origin.x,
            origin_y: canvas.origin.y,
            size_x: canvas.size.x,
            size_y: canvas.size.y,
            eye_x: eye.x,
            eye_y: eye.y,
            hv,
            zcap,
            d: DENSITY,
            tallest_s: u32::from(self.still.tallest),
            tallest_d: u32::from(self.moving.tallest),
            sg_x: sg.x,
            sg_y: sg.y,
            sg_w: sg_size.x.max(0) as u32,
            sg_h: sg_size.y.max(0) as u32,
            dg_x: self.moving.origin.x,
            dg_y: self.moving.origin.y,
            dg_w: self.moving.size.x.max(0) as u32,
            dg_h: self.moving.size.y.max(0) as u32,
            face_x: 1.0,
            v_fade: 1.0,
            v_join: 1.0,
            s_flash: 3.5,
            s_tracer: 0.8,
            s_near: 0.5,
            s_cull: 0.05,
            s_power: 1.0,
            exposure: 1.0,
            sun_x: sun.x,
            sun_y: sun.y,
            sun_z: sun.z,
            sun: light.sun,
            climb_x: climb.x,
            climb_y: climb.y,
            sky: light.sky,
            white: look.light.white
                * ((light.sun + light.sky) / look.light.white).powf(look.light.adapt),
            knee: look.light.knee,
            shoulder: look.light.shoulder,
            sky_cell: if self.still.tallest > 0 {
                crate::still::SKY_CELL
            } else {
                0
            },
            stride: canvas.stride,
            n_owners: 1,
            pick_i: i32::MIN,
            pick_j: i32::MIN,
            air_m: look.air.cell_m,
            dim_dark: look.fog.dark,
            dim_light: look.fog.light,
            dim_chroma: look.fog.chroma,
            dim_cool: look.fog.cool,
            dim_edge: look.fog.edge,
            dim_behind: look.fog.behind,
            sun_c: rgb(c.sun),
            sky_c: rgb(c.sky),
            lamp_c: rgb(c.lamp),
            flash_c: rgb(c.flash),
            ..Default::default()
        }
    }
}

fn lamp_linear_rgb(kind: LampKind) -> [f32; 3] {
    let srgb = match kind {
        LampKind::Warm => [1.0, 0.84, 0.56],
        LampKind::Cool => [0.78, 0.92, 1.0],
        LampKind::Beacon => [1.0, 0.24, 0.12],
    };
    srgb.map(srgb_to_linear)
}

fn build_lamp_meshes(look: &Look) -> [Object; 3] {
    let make = |half_x: i32, half_y: i32, rgb: [f32; 3]| {
        let mut obj = Object::new(1.0 / DENSITY);
        let tone = look.nearest(rgb).code();
        let v = Voxel::new(MaterialId(0), tone);
        for z in 0..2 {
            for y in -half_y..=half_y {
                for x in -half_x..=half_x {
                    obj.set(IVec3::new(x, y, z), Some(v));
                }
            }
        }
        obj
    };
    [
        make(1, 1, [1.0, 0.90, 0.65]),
        make(2, 1, [0.84, 0.95, 1.0]),
        make(1, 1, [1.0, 0.30, 0.15]),
    ]
}

impl Bricks {
    /// Packs up to 16 visible directional character torches and live overhead
    /// lamps (`LAMP_WORDS = 12`) into `self.light_words`.
    fn pack_visible_lamps(
        &mut self,
        world: &World,
        daylight: f32,
        centre: Vec2,
        (reg_min, reg_max): (Vec2, Vec2),
    ) -> u32 {
        const MOST_LAMPS: usize = 16;
        const MOST_TORCHES: usize = 6;
        let mut packed = 0u32;
        let dim = (1.0 - daylight.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let torch_pad = Vec2::splat(14.0);
        let t_lo = reg_min - torch_pad;
        let t_hi = reg_max + torch_pad;
        // 1. Directional character flashlights (player first, then nearest standing hostiles).
        self.torches.clear();
        for (idx, (id, p)) in world.people.iter().enumerate() {
            if !p.torch || p.condition() != gunfight_sim::body::Condition::Up {
                continue;
            }
            let pos2 = p.at.truncate();
            if !pos2.cmpge(t_lo).all() || !pos2.cmple(t_hi).all() {
                continue;
            }
            let is_player = world.player == Some(id);
            let (from, fwd) = if let Some(held) = p.held {
                let dir = Vec3::from(held.at.matrix3 * glam::Vec3A::X)
                    .truncate()
                    .normalize_or(Vec2::from_angle(p.facing));
                (held.muzzle.with_z(held.muzzle.z.max(0.85)), dir)
            } else {
                let dir = Vec2::from_angle(p.facing);
                (p.at + Vec3::Z * 1.32 + dir.extend(0.0) * 0.25, dir)
            };
            let axis = Vec3::new(fwd.x, fwd.y, -0.34).normalize_or(Vec3::X);
            self.torches.push((
                is_player,
                pos2.distance_squared(centre),
                idx as u32 + 1,
                from,
                axis,
            ));
        }
        self.torches
            .sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.total_cmp(&b.1)));
        self.torches.truncate(MOST_TORCHES);
        let player_rgb = [1.0, 0.95, 0.84].map(srgb_to_linear);
        let hostile_rgb = [0.80, 0.92, 1.0].map(srgb_to_linear);
        for &(is_player, _, owner, from, axis) in &self.torches {
            let half_angle = if is_player { 0.44 } else { 0.34 };
            let inten = (if is_player { 9.5 } else { 6.5 }) * (1.0 + 0.85 * dim);
            let rgb = if is_player { player_rgb } else { hostile_rgb };
            self.light_words.extend_from_slice(&[
                from.x,
                from.y,
                from.z,
                axis.x,
                axis.y,
                axis.z,
                half_angle,
                f32::from_bits(owner),
                inten,
                rgb[0],
                rgb[1],
                rgb[2],
            ]);
            packed += 1;
        }
        // 2. Overhead & doorway world lamps fill the remaining slots.
        let room_left = MOST_LAMPS.saturating_sub(packed as usize);
        if room_left == 0 {
            return packed;
        }
        let source: &[Lamp] = if !world.lamps.is_empty() {
            &world.lamps
        } else if let Some((_, derived)) = &self.lamps {
            derived
        } else {
            return packed;
        };
        let pad = Vec2::splat(8.0);
        let lo = reg_min - pad;
        let hi = reg_max + pad;
        self.near_lamps.clear();
        self.near_lamps.extend(
            source
                .iter()
                .copied()
                .filter(|l| {
                    l.alive && l.at.truncate().cmpge(lo).all() && l.at.truncate().cmple(hi).all()
                })
                .map(|l| (l.at.truncate().distance_squared(centre), l)),
        );
        self.near_lamps.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.near_lamps.truncate(room_left);
        let base_s = 1.05 + 1.55 * dim;
        let t_s = world.steps as f32 / gunfight_sim::STEPS_PER_S as f32;
        for &(_, lamp) in &self.near_lamps {
            let rgb = lamp_linear_rgb(lamp.kind);
            let phase = lamp.at.x * 0.73 + lamp.at.y * 1.19;
            let mod_s = if world.steps == 0 {
                1.0
            } else {
                match lamp.kind {
                    LampKind::Beacon => 0.72 + 0.34 * (0.5 + 0.5 * (t_s * 2.4 + phase).sin()),
                    LampKind::Cool => {
                        let cell_hash = (lamp.at.x.round() as i32).wrapping_mul(374_761_393)
                            ^ (lamp.at.y.round() as i32).wrapping_mul(668_265_263);
                        if (cell_hash & 3) == 0 {
                            let cyc = (t_s * 0.35 + phase.abs() * 0.17).fract();
                            if cyc > 0.94 {
                                0.86 + 0.08 * (t_s * 42.0 + phase).sin().abs()
                            } else {
                                1.0
                            }
                        } else {
                            1.0
                        }
                    }
                    LampKind::Warm => 1.0,
                }
            };
            self.light_words.extend_from_slice(&[
                lamp.at.x,
                lamp.at.y,
                lamp.at.z,
                0.0,
                0.0,
                -1.0,
                lamp.half_angle,
                f32::from_bits(0),
                base_s * lamp.intensity * mod_s,
                rgb[0],
                rgb[1],
                rgb[2],
            ]);
            packed += 1;
        }
        packed
    }
}

/// Fallback lamp derivation for bare worlds that did not call `populate_lamps`.
fn derive_lamps(world: &World, still: &voxphys_matter::Object) -> Vec<Lamp> {
    const LAMP_Z: f32 = 2.25;
    const MIN_SEP_M2: f32 = 4.2 * 4.2;
    let mut out: Vec<Lamp> = Vec::new();
    let clear_of_wall = |p: Vec2| -> bool {
        let v = still.voxel_at(Vec3::new(p.x, p.y, 1.9));
        still.get(v).is_none()
    };
    let mut try_push = |p: Vec2| {
        if !p.is_finite() || !clear_of_wall(p) {
            return;
        }
        if out
            .iter()
            .any(|q| q.at.truncate().distance_squared(p) < MIN_SEP_M2)
        {
            return;
        }
        out.push(Lamp {
            at: Vec3::new(p.x, p.y, LAMP_Z),
            kind: LampKind::Warm,
            half_angle: 0.88,
            intensity: 1.0,
            alive: true,
        });
    };
    for room in &world.run.rooms {
        let size = room.max - room.min;
        if size.x < 2.2 || size.y < 2.2 {
            continue;
        }
        let nx = ((size.x / 6.5).round() as i32).clamp(1, 3);
        let ny = ((size.y / 6.5).round() as i32).clamp(1, 3);
        for iy in 0..ny {
            for ix in 0..nx {
                let fx = (ix as f32 + 0.5) / nx as f32;
                let fy = (iy as f32 + 0.5) / ny as f32;
                let p = room.min + Vec2::new(size.x * fx, size.y * fy);
                try_push(p);
            }
        }
    }
    for door in &world.doors {
        let mid = door.hinge + door.shut * (door.length * 0.5);
        let normal = door.shut.perp();
        if clear_of_wall(mid + normal * 1.1) {
            try_push(mid + normal * 1.1);
        } else if clear_of_wall(mid - normal * 1.1) {
            try_push(mid - normal * 1.1);
        }
    }
    for (_, item) in world.items.iter() {
        if let gunfight_sim::items::Place::Fixture { at, half } = item.place {
            let base = at.truncate();
            let off = half.max_element() + 0.9;
            for dir in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                let p = base + dir * off;
                if clear_of_wall(p) {
                    try_push(p);
                    break;
                }
            }
        }
    }
    out
}

/// Conservative check whether any part of `f` lies within 3 m of `[reg_min, reg_max]`
/// (metres), keeping held gear and next-step blend continuity intact while skipping
/// off-screen model-part decomposition.
fn figure_near_region(f: &Figure, reg_min: Vec2, reg_max: Vec2) -> bool {
    let pad = Vec2::splat(3.0);
    let lo = reg_min - pad;
    let hi = reg_max + pad;
    f.parts.iter().any(|p| {
        let t = p.translation;
        t.x >= lo.x && t.x <= hi.x && t.y >= lo.y && t.y <= hi.y
    })
}

/// The chunk columns a frame's moving things are built over: those its
/// rays cross from the camera down, and those toward the sun from them
/// that can stand in its way.
fn build_region(canvas: Canvas, (eye, hv): (Vec2, f32), zcap: f32, climb: Vec2) -> Region {
    let s = canvas.stride;
    let lo = (canvas.origin * s).as_vec2();
    let hi = ((canvas.origin + canvas.size.as_ivec2()) * s).as_vec2();
    let shrink = |p: Vec2| eye + (p - eye) * (1.0 - zcap / hv);
    let (a, b) = (lo.min(shrink(lo)), hi.max(shrink(hi)));
    let reach = climb * zcap;
    let (a, b) = ((a + reach).min(a), (b + reach).max(b));
    Region {
        min: ((a - 3.0) / 16.0).floor().as_ivec2(),
        max: ((b + 3.0) / 16.0).floor().as_ivec2(),
    }
}

/// The most workgroups a dispatch may have along one axis (WebGPU's
/// `maxComputeWorkgroupsPerDimension`).
const MOST_GROUPS: u32 = 65535;

/// `n` workgroups laid out in rows of no more than `MOST_GROUPS` (the
/// shader's `flat` reads a thread's place back; the last row's spare
/// threads find nothing to do).
fn rows(n: u32) -> (u32, u32) {
    let y = n.div_ceil(MOST_GROUPS).max(1);
    (n.div_ceil(y), y)
}

#[cfg(test)]
mod tests {
    use super::sky_colour;

    #[test]
    fn compact_before_rejecting_a_view_that_fits() {
        // Changing only the moving part can exhaust the binding even
        // when the still records are inside their original capacity.
        assert!(super::compact_before_growth(90, 95, 20, 15, 400));
        assert!(!super::compact_before_growth(90, 95, 20, 5, 400));
    }

    #[test]
    fn moonlight_is_cooler_and_dimmer_but_keeps_contrast() {
        for warmth in [-1.0, 0.0, 1.0] {
            for cloud in [0.0, 1.0] {
                let night = sky_colour(0.0, cloud, warmth);
                let day = sky_colour(1.0, cloud, warmth);
                assert!(night.z > night.x && night.min_element() >= 0.5);
                assert!(night.cmplt(day).all());
            }
        }
    }
}
