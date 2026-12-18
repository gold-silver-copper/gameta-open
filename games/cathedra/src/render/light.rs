//! Light. The world comes and goes in parts round the walker, so the
//! light follows a region that moves: [`Lighting::region`] is told the box
//! round the walker and its flames whenever the walker has changed cell or
//! parts in the box came or went, [`Lighting::touched`] when a part became
//! whole or left, and [`Lighting::update`] is given the sky's lights each
//! frame. It keeps what the scene's shader reads (light.wgsl):
//!
//! - **The key light's maps**: what the sun (by night the moon) sees of
//!   the box, as depth, and the colours of the glass its light passes.
//!   Drawn again whenever the light has moved a tenth of a degree or the
//!   region changed: one pass over the parts in the box, a few
//!   milliseconds, on that frame only.
//! - **Each flame's own shadows**: six small depth maps round every candle
//!   and lantern, in a slot the flame keeps for as long as it is in the
//!   box. A flame's maps are drawn when it gets its slot and again when a
//!   part within its reach comes or goes; `LAMPS_A_FRAME` flames a frame,
//!   the nearest first; a flame gives no light until its maps are drawn.
//!   The box holds 255 flames: when there are more, the 255 nearest the
//!   walker are kept (`dropped` says how many were not).
//! - **The probes** (probe.rs): a grid of points 256 m each way round the
//!   walker that each look round once, with rays on the CPU, on a thread
//!   of their own (nothing waits for them: until a region's probes are
//!   there the last region's go on being used, and what they do not cover
//!   is lit as open ground). What they saw is sent to the GPU a sheet a
//!   frame. Whenever the key light's maps are redrawn, one small pass asks
//!   every probe's sixteen places on the stone whether the light reaches
//!   them now: the light that bounces, with the sky's and the flames' share.
//!
//! No ray-tracing hardware is used: the rays are the CPU's, once per
//! region, and the maps are plain depth and colour.

use super::probe::{self, Probes, RAYS, Region};
use super::{Item, pixel};
use crate::sky::Lights;
use crate::world::Piece;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use gothic::stone::Light as Flame;
use gpu::{Gpu, texture, wgpu};
use std::collections::HashMap;

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// The key light's maps: pixels a side.
const SUN_MAP: u32 = 4096;
/// A flame's maps: pixels a side (light.wgsl's LAMP_MAP), how many flames
/// to a row of the sheet they share, and how near a flame starts to see.
const LAMP_MAP: u32 = 64;
const LAMP_ROW: u32 = 4;
const LAMP_NEAR: f32 = 0.05;
/// The lamps' grid: cells a side, and lamps a cell.
const GRID: usize = 48;
/// A lamp's number is a byte, and 0 is none.
pub const LAMPS: usize = 255;
/// Bytes between two maps' numbers in their buffer.
const SLOT: u64 = 256;
/// The key light's maps are drawn again when it has moved this far, radians.
const MOVED: f32 = 0.002;
/// Flames whose maps are drawn in one frame.
const LAMPS_A_FRAME: usize = 4;
/// The probes' grid starts this far under the ground.
#[cfg(test)]
pub const PROBES_FOOT: f32 = -4.0;
/// Light is counted in this many steps up to full.
pub const STEPS: f32 = 14.0;
/// What stone gives back of the light that falls on it, warm as limestone
/// (with a share for the bounces after the first).
pub const STONE_BACK: Vec3 = Vec3::new(0.66, 0.58, 0.47);
/// What a face that looks sideways or down keeps of the sky's light on
/// one that looks straight up.
pub const HEMI_LOW: f32 = 0.72;
/// The share of the light the open ground gives back ([`STONE_BACK`] of
/// what falls on it) that reaches a face looking sideways or down.
pub const GROUND_BACK: f32 = 0.16;
/// The share of a probe's rays that find lit ground, over open ground:
/// what the land beyond the probes' grid is given of the key light's
/// bounce, so it is lit as the land inside the grid is.
pub const OPEN_BACK: f32 = 0.5;
/// The steps a face darkens in as it turns from the key light.
pub const FACINGS: f32 = 6.0;
/// The share of the flames a probe sees that it gives as fill beyond their rings.
pub const FLAME_FILL: f32 = 0.1;
/// The share of the sky's light that still finds its way into a place no
/// sky is seen from: under doors, down stairs, by more bounces than the
/// probes follow.
pub const SHUT_SKY: f32 = 0.6;
/// What is left when even the sky is dark, so that shapes always read.
pub const SHUT_AIR: Vec3 = Vec3::new(0.08, 0.08, 0.104);
/// What a flame's light is worth on a face, of its colour.
pub const LAMP_GAIN: f32 = 1.8;
/// How fast a flame's own light fades with distance: a pool round it,
/// not a wash over the room. (Its fill, through the probes, spreads
/// further: probe.rs `falloff`.)
pub const FADE: f32 = 0.5;

pub const SCENE: &[&str] = &[
    include_str!("glass.wgsl"),
    include_str!("sun.wgsl"),
    include_str!("light.wgsl"),
    include_str!("scene.wgsl"),
];
pub const MAPS: &[&str] = &[include_str!("glass.wgsl"), include_str!("maps.wgsl")];
pub const RELIGHT: &[&str] = &[include_str!("sun.wgsl"), include_str!("relight.wgsl")];

/// What pixel.rs gives every shader, and the light's own numbers, kept
/// here so that what is measured without a GPU (readable.rs) is measured
/// with the shaders' numbers.
fn head() -> String {
    let mut s = pixel::wgsl();
    let [r, g, b] = STONE_BACK.to_array();
    let [ar, ag, ab] = SHUT_AIR.to_array();
    s.push_str(&format!(
        "const STEPS: f32 = {STEPS:?};\nconst STONE_BACK: vec3<f32> = vec3<f32>({r:?}, {g:?}, {b:?});\n\
         const FLAME_FILL: f32 = {FLAME_FILL:?};\nconst FADE: f32 = {FADE:?};\nconst SHUT_SKY: f32 = {SHUT_SKY:?};\n\
         const SHUT_AIR: vec3<f32> = vec3<f32>({ar:?}, {ag:?}, {ab:?});\n\
         const HEMI_LOW: f32 = {HEMI_LOW:?};\nconst GROUND_BACK: f32 = {GROUND_BACK:?};\n\
         const FACINGS: f32 = {FACINGS:?};\nconst OPEN_BACK: f32 = {OPEN_BACK:?};\n\
         const STAND_CLEAR: f32 = {:?};\nconst STAND_GONE: f32 = {:?};\n\
         const TALL_CLEAR: f32 = {:?};\nconst TALL_GONE: f32 = {:?};\nconst NO_RIDGE: f32 = {:?};\n\
         const END_FROM: f32 = {:?};\nconst END_OVER: f32 = {:?};\n",
        crate::world::STAND_CLEAR,
        crate::world::STAND_GONE,
        crate::world::TALL_CLEAR,
        crate::world::TALL_GONE,
        crate::land::NO_RIDGE,
        crate::world::END_FROM,
        crate::world::END_OVER,
    ));
    s
}

/// A shader's whole text: the prelude (`gpu::wgsl`), [`head`], then `parts`.
#[cfg(test)]
pub fn source(parts: &[&str]) -> String {
    let head = head();
    gpu::wgsl::join(&[&[head.as_str()], parts].concat())
}

/// The shader module of [`source`]`(parts)`.
pub fn module(device: &wgpu::Device, label: &str, parts: &[&str]) -> wgpu::ShaderModule {
    let head = head();
    gpu::wgsl::module(device, label, &[&[head.as_str()], parts].concat())
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LightU {
    key_proj: [[f32; 4]; 4],
    key: [f32; 4],
    key_colour: [f32; 4],
    sky_colour: [f32; 4],
    probe_lo: [f32; 4],
    probe_dims: [f32; 4],
    grid: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LampsU {
    lamps: [[f32; 8]; 256],
    cells: [[u32; 4]; GRID * GRID / 2],
}

/// The probes on the GPU: their light, a level of the grid to each slice,
/// and what relights it.
struct Grid {
    light: wgpu::TextureView,
    /// The grid's low corner, and the metres between probes.
    lo: [f32; 4],
    dims: [u32; 3],
    relight_bind: wgpu::BindGroup,
    /// What the probes saw (kept: the next bake but one is written over it).
    seen: wgpu::Texture,
}

/// Probes that have come from the baker, being sent to the GPU a sheet a frame.
struct Incoming {
    probes: Probes,
    seen: wgpu::Texture,
    next: usize,
}

pub struct Lighting {
    /// Depth only; depth and the glass's colours; a map wiped clean.
    maps: [wgpu::RenderPipeline; 3],
    map_buf: wgpu::Buffer,
    map_bind: wgpu::BindGroup,
    sun_map: wgpu::TextureView,
    glass_map: wgpu::TextureView,
    glass_depth: wgpu::TextureView,
    lamp_maps: wgpu::TextureView,
    relight: wgpu::RenderPipeline,
    relight_layout: wgpu::BindGroupLayout,
    layout: wgpu::BindGroupLayout,
    light_buf: wgpu::Buffer,
    lamps_buf: wgpu::Buffer,
    compare: wgpu::Sampler,
    smooth: wgpu::Sampler,
    /// The box the key light's maps and the lamps' grid cover.
    lo: Vec3,
    hi: Vec3,
    /// The flame in each slot, and whether its maps are drawn.
    slots: Vec<Option<Flame>>,
    ready: Vec<bool>,
    /// Slots whose maps are to be drawn (again).
    pending: Vec<usize>,
    /// The lamps' grid: its corner (x, z) and a cell's side.
    grid: [f32; 3],
    /// Flames in the box that got no slot (the furthest from the walker).
    pub dropped: usize,
    probes: Grid,
    /// The scene's group.
    bind: wgpu::BindGroup,
    /// Where the key light stood when its maps were last drawn.
    drawn: Option<Vec3>,
    /// The maps are to be drawn again whether or not the light has moved.
    dirty: bool,
    baker: Baker,
    /// The region to bake next (the latest asked for).
    want: Option<Region>,
    incoming: Option<Incoming>,
    /// The sheets the probes before these were relit from, for the next to be written to
    /// (no texture is made while the game runs).
    spare: Option<wgpu::Texture>,
    /// How often probes were baked and installed; the longest bake, ms
    /// (on its own thread), and the most triangles one looked at.
    pub bakes: usize,
    pub bake_ms: f32,
    pub bake_triangles: usize,
}

/// A flat (no perspective) view of the box `lo..hi` looking along `dir`:
/// x and y across the picture, depth 0 at the box's near side and 1 at
/// its far side. Up in the picture is +Y, or +Z when looking (nearly)
/// straight down or up, as `gpu::shadow::sun_view` chooses it.
fn flat_view(lo: Vec3, hi: Vec3, dir: Vec3) -> Mat4 {
    let f = dir.normalize_or(Vec3::NEG_Y);
    let up = if f.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    let r = up.cross(f).normalize();
    let u = f.cross(r);
    let corners = (0..8).map(|i| {
        Vec3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        )
    });
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for c in corners {
        let p = Vec3::new(c.dot(r), c.dot(u), c.dot(f));
        min = min.min(p);
        max = max.max(p);
    }
    let (mid, half) = ((min + max) * 0.5, (max - min) * 0.5);
    let deep = max.z - min.z;
    Mat4::from_cols(
        Vec4::new(r.x / half.x, u.x / half.y, f.x / deep, 0.0),
        Vec4::new(r.y / half.x, u.y / half.y, f.y / deep, 0.0),
        Vec4::new(r.z / half.x, u.z / half.y, f.z / deep, 0.0),
        Vec4::new(-mid.x / half.x, -mid.y / half.y, -min.z / deep, 1.0),
    )
}

/// What a flame at `at` that reaches `far` sees through side `face` of
/// the box round it (+x, -x, +y, -y, +z, -z): light.wgsl's `lamp_sees`
/// reads the map back with the same sums.
fn lamp_view(at: Vec3, far: f32, face: usize) -> Mat4 {
    let sign = if face.is_multiple_of(2) { 1.0 } else { -1.0 };
    let (f, u) = match face / 2 {
        0 => (Vec3::X * sign, Vec3::Y),
        1 => (Vec3::Y * sign, Vec3::Z),
        _ => (Vec3::Z * sign, Vec3::Y),
    };
    let r = f.cross(u);
    let far = far.max(LAMP_NEAR * 2.0);
    let (a, b) = (
        far / (far - LAMP_NEAR),
        -LAMP_NEAR * far / (far - LAMP_NEAR),
    );
    // clip = (r.v, u.v, a f.v + b, f.v), v = p - at.
    Mat4::from_cols(
        Vec4::new(r.x, u.x, a * f.x, f.x),
        Vec4::new(r.y, u.y, a * f.y, f.y),
        Vec4::new(r.z, u.z, a * f.z, f.z),
        Vec4::new(-r.dot(at), -u.dot(at), b - a * f.dot(at), -f.dot(at)),
    )
}

/// A slot's lamp as the shader reads it: dark until its maps are drawn.
fn lamp_u(flame: &Flame, ready: bool) -> [f32; 8] {
    let c = flame.colour * LAMP_GAIN;
    let reach = if ready { flame.radius } else { 0.0 };
    [
        flame.pos.x,
        flame.pos.y,
        flame.pos.z,
        reach,
        c.x,
        c.y,
        c.z,
        0.0,
    ]
}

/// The lamps in their slots and, for each cell of their grid over the
/// box `lo..hi`, the eight that matter most there.
fn lamps(lo: Vec3, hi: Vec3, slots: &[Option<Flame>], ready: &[bool]) -> (Box<LampsU>, [f32; 3]) {
    let mut u: Box<LampsU> = bytemuck::zeroed_box();
    let wide = (hi.x - lo.x).max(hi.z - lo.z);
    let cell = (wide / GRID as f32).max(1.0);
    let mut near: Vec<[(f32, u32); 8]> = vec![[(f32::INFINITY, 0); 8]; GRID * GRID];
    for (id, (slot, flame)) in u.lamps.iter_mut().zip(slots).enumerate() {
        let Some(l) = flame else { continue };
        *slot = lamp_u(l, ready.get(id).copied().unwrap_or(false));
        let flat = l.pos.with_y(0.0);
        let r2 = l.radius * l.radius;
        // Every cell its reach touches.
        let cells = |v: f32, o: f32| {
            let at = |d: f32| (((v + d - o) / cell).floor() as i64).clamp(0, GRID as i64 - 1);
            at(-l.radius) as usize..=at(l.radius) as usize
        };
        for z in cells(l.pos.z, lo.z) {
            for x in cells(l.pos.x, lo.x) {
                let corner = Vec3::new(lo.x + x as f32 * cell, 0.0, lo.z + z as f32 * cell);
                let gap2 = flat.distance_squared(flat.clamp(corner, corner + Vec3::new(cell, 0.0, cell)));
                if gap2 >= r2 {
                    continue;
                }
                let score = gap2.sqrt() - l.radius;
                if let Some(top) = near.get_mut(z * GRID + x)
                    && top.last().is_some_and(|last| score < last.0)
                {
                    let mut pos = 7;
                    while pos > 0 && top.get(pos - 1).is_some_and(|p| score < p.0) {
                        if let Some(&prev) = top.get(pos - 1)
                            && let Some(cur) = top.get_mut(pos)
                        {
                            *cur = prev;
                        }
                        pos -= 1;
                    }
                    if let Some(cur) = top.get_mut(pos) {
                        *cur = (score, id as u32 + 1);
                    }
                }
            }
        }
    }
    for (n, top) in near.iter().enumerate() {
        let mut packed = [0u32; 2];
        for (k, &(_, id)) in top.iter().enumerate() {
            if id == 0 {
                break;
            }
            if let Some(p) = packed.get_mut(k / 4) {
                *p |= id << (8 * (k % 4));
            }
        }
        let half = n % 2;
        if let Some(word) = u.cells.get_mut(n / 2) {
            if let (Some(a), Some(b)) = (word.get_mut(half * 2), packed.first()) {
                *a = *b;
            }
            if let (Some(a), Some(b)) = (word.get_mut(half * 2 + 1), packed.get(1)) {
                *a = *b;
            }
        }
    }
    (u, [lo.x, lo.z, cell])
}

fn depth_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    colour: Option<&wgpu::TextureView>,
    depth: &wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    // (A pass with no colour has no colour attachments at all.)
    let colour_att = colour.map(|view| Some(gpu::post::color(view, Some(wgpu::Color::WHITE))));
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("map"),
        color_attachments: colour_att.as_slice(),
        depth_stencil_attachment: Some(gpu::depth::cleared_to(depth, 1.0)),
        ..Default::default()
    })
}

/// The pieces (stone, or glass) of the parts among `items` that
/// `near` lets through, drawn into a map through the view in `slot` of the
/// maps' buffer.
fn draw_into(
    pass: &mut wgpu::RenderPass,
    bind: &wgpu::BindGroup,
    slot: u64,
    items: &[Item],
    glass: bool,
    near: &dyn Fn(Vec3, f32) -> bool,
) {
    pass.set_bind_group(0, bind, &[(slot * SLOT) as u32]);
    for item in items {
        if !near(item.centre, item.radius) {
            continue;
        }
        let pieces: &[Piece] = if glass {
            &item.drawn.glass
        } else {
            &item.drawn.stone
        };
        let mut bound = false;
        for p in pieces.iter().filter(|p| near(p.centre, p.radius)) {
            if !std::mem::replace(&mut bound, true) {
                pass.set_vertex_buffer(0, item.vertices.slice(..));
                pass.set_index_buffer(item.indices.slice(..), wgpu::IndexFormat::Uint32);
            }
            pass.draw_indexed(p.indices.clone(), p.base, 0..1);
        }
    }
}

/// Probes baked off the game's thread: a region in, its probes out, one
/// bake at a time. A bake that fails (its thread panicked, or none could be
/// had) is said and over: the next region is baked.
struct Baker {
    bake: fn(&Region) -> Probes,
    baking: Option<work::Later<Probes>>,
    /// What is being baked is of a town that is gone: not to be used.
    stale: bool,
}

impl Baker {
    fn new(bake: fn(&Region) -> Probes) -> Baker {
        Baker {
            bake,
            baking: None,
            stale: false,
        }
    }

    /// Whether a bake is under way.
    fn busy(&self) -> bool {
        self.baking.is_some()
    }

    /// Bakes `region`.
    fn start(&mut self, region: Region) {
        let bake = self.bake;
        self.baking = Some(work::Later::new("cathedra probes", move || bake(&region)));
    }

    /// What is baked, if it has come and is not of a town gone since.
    fn done(&mut self) -> Option<Probes> {
        let baking = self.baking.as_mut()?;
        if baking.get().is_none() && !baking.failed() {
            return None;
        }
        let probes = self.baking.take().and_then(work::Later::into_inner);
        if probes.is_none() {
            eprintln!("cathedra: a bake of the light failed; the next is baked");
        }
        let stale = std::mem::take(&mut self.stale);
        probes.filter(|_| !stale)
    }

    /// What is being baked is not to be used.
    fn forget(&mut self) {
        self.stale = self.busy();
    }
}

impl Lighting {
    /// `vertices`: how the region's vertices lie in their buffer.
    pub fn new(gpu: &Gpu, vertices: &wgpu::VertexBufferLayout) -> Lighting {
        let device = &gpu.device;
        let (maps_shader, relight_shader) = (
            module(device, "maps", MAPS),
            module(device, "relight", RELIGHT),
        );
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let uniform = |binding, visibility, size: u64, moving: bool| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: moving,
                min_binding_size: wgpu::BufferSize::new(size),
            },
            count: None,
        };
        let picture = |binding, sample_type, view_dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fragment,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension,
                multisampled: false,
            },
            count: None,
        };
        let sampler = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fragment,
            ty: wgpu::BindingType::Sampler(ty),
            count: None,
        };
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let depth = wgpu::TextureSampleType::Depth;
        let (d2, array, d3) = (
            wgpu::TextureViewDimension::D2,
            wgpu::TextureViewDimension::D2Array,
            wgpu::TextureViewDimension::D3,
        );
        let light_size = size_of::<LightU>() as u64;

        // The maps' own pipelines: one buffer of views, a slot to each map.
        let map_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map"),
            entries: &[uniform(0, wgpu::ShaderStages::VERTEX, 64, true)],
        });
        let map_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("map"),
            bind_group_layouts: &[Some(&map_layout)],
            immediate_size: 0,
        });
        let map_pipeline = |label, coloured: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&map_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &maps_shader,
                    entry_point: Some("vs"),
                    buffers: &[Some(vertices.clone())],
                    compilation_options: Default::default(),
                },
                fragment: coloured.then_some(wgpu::FragmentState {
                    module: &maps_shader,
                    entry_point: Some("glass_fs"),
                    targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    bias: if coloured {
                        Default::default()
                    } else {
                        wgpu::DepthBiasState {
                            constant: 2,
                            slope_scale: 2.0,
                            clamp: 0.0,
                        }
                    },
                    ..gpu::depth::state(true, wgpu::CompareFunction::Less)
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let buffer = |label, size| gpu::post::uniform_buffer(device, label, size);
        let map_buf = buffer("maps", SLOT * (1 + LAMPS as u64 * 6));
        let map_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map"),
            layout: &map_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &map_buf,
                    offset: 0,
                    size: wgpu::BufferSize::new(64),
                }),
            }],
        });
        let map_usage =
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let sun_size = [SUN_MAP; 2];
        let lamp_maps = texture(
            device,
            "lamp maps",
            [
                LAMP_MAP * 6 * LAMP_ROW,
                LAMP_MAP * (LAMPS as u32).div_ceil(LAMP_ROW),
            ],
            1,
            DEPTH,
            map_usage,
        );
        let wipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("wipe"),
            layout: Some(&map_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &maps_shader,
                entry_point: Some("wipe_vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: None,
            primitive: Default::default(),
            depth_stencil: Some(gpu::depth::state(true, wgpu::CompareFunction::Always)),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        // The probes' relighting.
        let relight_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("relight"),
            entries: &[
                uniform(0, fragment, light_size, false),
                picture(1, depth, d2),
                sampler(2, wgpu::SamplerBindingType::Comparison),
                picture(3, float, d2),
                picture(4, depth, d2),
                picture(5, float, array),
            ],
        });
        let relight = gpu::post::pipeline(
            device,
            "relight",
            &relight_layout,
            &relight_shader,
            "fs",
            wgpu::TextureFormat::Rgba16Float.into(),
        );

        // What the scene reads.
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("light"),
            entries: &[
                uniform(0, fragment, light_size, false),
                uniform(
                    1,
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
                    size_of::<LampsU>() as u64,
                    false,
                ),
                picture(2, depth, d2),
                sampler(3, wgpu::SamplerBindingType::Comparison),
                picture(4, float, d2),
                picture(5, depth, d2),
                picture(6, float, d3),
                sampler(7, wgpu::SamplerBindingType::Filtering),
                picture(8, depth, d2),
            ],
        });
        let maps = [
            map_pipeline("depth map", false),
            map_pipeline("glass map", true),
            wipe,
        ];
        let parts = Parts {
            sun_map: texture(device, "sun", sun_size, 1, DEPTH, map_usage),
            glass_map: texture(
                device,
                "glass",
                sun_size,
                1,
                wgpu::TextureFormat::Rgba8Unorm,
                map_usage,
            ),
            glass_depth: texture(device, "glass depth", sun_size, 1, DEPTH, map_usage),
            lamp_maps,
            relight_layout,
            layout,
            light_buf: buffer("light", light_size),
            lamps_buf: buffer("lamps", size_of::<LampsU>() as u64),
            compare: gpu::shadow::sampler(device, "compare", wgpu::CompareFunction::LessEqual),
            smooth: gpu::post::sampler_linear(device, "smooth"),
        };
        // Until a region's probes are baked: a grid far away, so
        // everything is lit as open ground.
        let (probes, bind) = parts.grid(
            device,
            seen_texture(device, probe::DIMS),
            Vec3::splat(1e9),
            probe::DIMS,
        );
        let spare = Some(seen_texture(device, probe::DIMS));
        let Parts {
            sun_map,
            glass_map,
            glass_depth,
            lamp_maps,
            relight_layout,
            layout,
            light_buf,
            lamps_buf,
            compare,
            smooth,
        } = parts;
        Lighting {
            maps,
            map_buf,
            map_bind,
            sun_map,
            glass_map,
            glass_depth,
            lamp_maps,
            relight,
            relight_layout,
            layout,
            light_buf,
            lamps_buf,
            compare,
            smooth,
            lo: Vec3::splat(-1.0),
            hi: Vec3::splat(1.0),
            slots: vec![None; LAMPS],
            ready: vec![false; LAMPS],
            pending: Vec::new(),
            grid: [0.0, 0.0, 1.0],
            dropped: 0,
            probes,
            bind,
            drawn: None,
            dirty: true,
            baker: Baker::new(probe::bake),
            want: None,
            incoming: None,
            spare,
            bakes: 0,
            bake_ms: 0.0,
            bake_triangles: 0,
        }
    }

    fn parts(&self) -> Parts {
        Parts {
            sun_map: self.sun_map.clone(),
            glass_map: self.glass_map.clone(),
            glass_depth: self.glass_depth.clone(),
            lamp_maps: self.lamp_maps.clone(),
            relight_layout: self.relight_layout.clone(),
            layout: self.layout.clone(),
            light_buf: self.light_buf.clone(),
            lamps_buf: self.lamps_buf.clone(),
            compare: self.compare.clone(),
            smooth: self.smooth.clone(),
        }
    }

    /// The scene's group 1 is laid out like this.
    pub fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    /// The scene's group 1.
    pub fn bind(&self) -> &wgpu::BindGroup {
        &self.bind
    }

    /// How many slots may hold a flame (each is drawn as a sprite if it does).
    pub fn flames(&self) -> u32 {
        LAMPS as u32
    }

    /// What is still to be done before the light is all there: flames
    /// whose maps are to be drawn, and 1 while probes are being baked or sent.
    pub fn behind(&self) -> (usize, usize) {
        let probes = self.baker.busy() || self.want.is_some() || self.incoming.is_some();
        (self.pending.len(), usize::from(probes))
    }

    /// The walker's surroundings are now the box `lo..hi`, or the parts
    /// in it changed. `flames`: those in the box, the nearest the walker
    /// first (only the first 255 get a slot). The maps are fitted to the
    /// box and drawn again on the next frame, and new probes are asked for.
    pub fn region(
        &mut self,
        gpu: &Gpu,
        items: &[Item],
        (lo, hi): (Vec3, Vec3),
        foot: f32,
        flames: &[Flame],
    ) {
        (self.lo, self.hi, self.dirty) = (lo, hi, true);
        // Flames that stay keep their slots (and their maps); those that
        // went free theirs for those that came.
        let name = |l: &Flame| l.pos.to_array().map(f32::to_bits);
        let wanted: HashMap<[u32; 3], &Flame> =
            flames.iter().take(LAMPS).map(|l| (name(l), l)).collect();
        self.dropped = flames.len().saturating_sub(LAMPS);
        let mut have: HashMap<[u32; 3], usize> = HashMap::new();
        let mut used = [false; LAMPS];
        for (id, (slot, occupied)) in self.slots.iter_mut().zip(&mut used).enumerate() {
            match slot {
                Some(l) if wanted.contains_key(&name(l)) => {
                    have.insert(name(l), id);
                    *occupied = true;
                }
                _ => *slot = None,
            }
        }
        self.pending
            .retain(|&id| self.slots.get(id).is_some_and(Option::is_some));
        let mut free = used
            .iter()
            .enumerate()
            .filter_map(|(id, &occupied)| (!occupied).then_some(id));
        for l in flames.iter().take(LAMPS) {
            if have.contains_key(&name(l)) {
                continue;
            }
            let Some(id) = free.next() else { break };
            if let (Some(slot), Some(ready)) = (self.slots.get_mut(id), self.ready.get_mut(id)) {
                (*slot, *ready) = (Some(*l), false);
                self.pending.push(id);
                for face in 0..6 {
                    gpu.queue.write_buffer(
                        &self.map_buf,
                        (1 + (id * 6 + face) as u64) * SLOT,
                        bytemuck::bytes_of(&lamp_view(l.pos, l.radius, face).to_cols_array_2d()),
                    );
                }
            }
        }
        let (lamps_u, grid) = lamps(lo, hi, &self.slots, &self.ready);
        gpu.queue
            .write_buffer(&self.lamps_buf, 0, bytemuck::bytes_of(&*lamps_u));
        self.grid = grid;

        // The probes: a grid round the box's middle, its corner on the
        // lattice of probes, baked from the parts that are whole.
        let mid = (lo + hi) * 0.5;
        let [nx, ny, nz] = probe::DIMS;
        let corner = |v: f32, n: u32| ((v / probe::CELL).floor() - (n / 2) as f32) * probe::CELL;
        let _ = ny;
        self.want = Some(Region {
            lo: Vec3::new(
                corner(mid.x, nx),
                (foot / probe::CELL).floor() * probe::CELL,
                corner(mid.z, nz),
            ),
            dims: probe::DIMS,
            // (Not the far land: no probe is near it.)
            parts: items
                .iter()
                .filter(|i| !i.key.far())
                .map(|i| i.drawn.clone())
                .collect(),
            lights: self.slots.iter().flatten().copied().collect(),
        });
    }

    /// A part whose ball is `centre`, `radius` became whole or went: the
    /// flames it could shadow have their maps drawn again.
    pub fn touched(&mut self, centre: Vec3, radius: f32) {
        for (id, slot) in self.slots.iter().enumerate() {
            let near = slot
                .as_ref()
                .is_some_and(|l| l.pos.distance(centre) < l.radius + radius);
            if near && !self.pending.contains(&id) {
                self.pending.push(id);
            }
        }
    }

    /// Every part went (another town): no flame, no probe.
    pub fn clear(&mut self, gpu: &Gpu) {
        self.slots.fill(None);
        self.pending.clear();
        self.want = None;
        if let Some(inc) = self.incoming.take() {
            self.spare = Some(inc.seen);
        }
        self.baker.forget();
        // (The probes that are there are moved out of the way.)
        self.probes.lo = [1e9, 1e9, 1e9, probe::CELL];
        self.dirty = true;
        let (lamps_u, grid) = lamps(self.lo, self.hi, &self.slots, &self.ready);
        gpu.queue
            .write_buffer(&self.lamps_buf, 0, bytemuck::bytes_of(&*lamps_u));
        self.grid = grid;
    }

    /// The probes' part of a frame: what the baker has finished is taken
    /// and sent on a sheet a frame, and the next region is given it.
    fn probes(&mut self, gpu: &Gpu) {
        if let Some(probes) = self.baker.done() {
            self.bake_ms = self.bake_ms.max(probes.ms);
            self.bake_triangles = self.bake_triangles.max(probes.triangles);
            let seen = self
                .spare
                .take()
                .filter(|_| probes.dims == probe::DIMS)
                .unwrap_or_else(|| seen_texture(&gpu.device, probes.dims));
            self.incoming = Some(Incoming {
                seen,
                probes,
                next: 0,
            });
        }
        if let Some(inc) = &mut self.incoming {
            let [nx, ny, nz] = inc.probes.dims;
            if let Some(sheet) = inc.probes.sheets.get(inc.next) {
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &inc.seen,
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: inc.next as u32,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(sheet),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(nx * 8),
                        rows_per_image: Some(nz * ny),
                    },
                    wgpu::Extent3d {
                        width: nx,
                        height: nz * ny,
                        depth_or_array_layers: 1,
                    },
                );
                inc.next += 1;
            }
        }
        if let Some(inc) = self.incoming.take_if(|i| i.next >= i.probes.sheets.len()) {
            let (probes, bind) =
                self.parts()
                    .grid(&gpu.device, inc.seen, inc.probes.lo, inc.probes.dims);
            self.spare = Some(std::mem::replace(&mut self.probes, probes).seen);
            (self.bind, self.dirty) = (bind, true);
            self.bakes += 1;
        }
        if !self.baker.busy()
            && self.incoming.is_none()
            && let Some(region) = self.want.take()
        {
            self.baker.start(region);
        }
    }

    /// Before the frame's scene is drawn: the key light's maps and the
    /// probes' light are made again if the light has moved or the region
    /// changed, and a few of the flames' maps still waiting are drawn (the
    /// nearest `eye` first).
    pub fn update(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        items: &[Item],
        sky: &Lights,
        eye: Vec3,
    ) {
        self.probes(gpu);
        let moved = self.drawn.is_none_or(|d| d.angle_between(sky.key) > MOVED);
        let redraw = moved || std::mem::take(&mut self.dirty);
        let key = if redraw {
            sky.key
        } else {
            self.drawn.unwrap_or(sky.key)
        };
        self.drawn = Some(key);
        let (lo, hi) = (self.lo, self.hi);
        let key_proj = flat_view(lo, hi, -key);
        let [nx, ny, nz] = self.probes.dims;
        let u = LightU {
            key_proj: key_proj.to_cols_array_2d(),
            key: key.extend(0.0).into(),
            key_colour: sky.key_colour.extend(0.0).into(),
            sky_colour: sky.sky_colour.extend(0.0).into(),
            probe_lo: self.probes.lo,
            probe_dims: [nx as f32, ny as f32, nz as f32, 0.0],
            grid: [self.grid[0], self.grid[1], self.grid[2], GRID as f32],
        };
        gpu.queue
            .write_buffer(&self.light_buf, 0, bytemuck::bytes_of(&u));
        let [depth_only, coloured, wipe] = &self.maps;
        if redraw {
            gpu.queue.write_buffer(
                &self.map_buf,
                0,
                bytemuck::bytes_of(&key_proj.to_cols_array_2d()),
            );
            // The parts that stand in the box (seen from above).
            let mid = (lo + hi) * 0.5;
            let half = (hi - lo) * 0.5;
            let boxed = |c: Vec3, r: f32| {
                (c.x - mid.x).abs() <= half.x + r && (c.z - mid.z).abs() <= half.z + r
            };
            {
                let mut pass = depth_pass(encoder, None, &self.sun_map);
                pass.set_pipeline(depth_only);
                draw_into(&mut pass, &self.map_bind, 0, items, false, &boxed);
            }
            {
                let mut pass = depth_pass(encoder, Some(&self.glass_map), &self.glass_depth);
                pass.set_pipeline(coloured);
                draw_into(&mut pass, &self.map_bind, 0, items, true, &boxed);
            }
            for level in 0..ny {
                // One level of the grid's light: a slice of its 3D picture.
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("relight"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        depth_slice: Some(level),
                        ..gpu::post::color(&self.probes.light, Some(wgpu::Color::BLACK))
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(&self.relight);
                pass.set_bind_group(0, &self.probes.relight_bind, &[]);
                pass.draw(0..3, level..level + 1);
            }
        }
        if self.pending.is_empty() {
            return;
        }
        // The flames' six squares on the sheet, each wiped and drawn again.
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lamp maps"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.lamp_maps,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        for _ in 0..LAMPS_A_FRAME {
            let far = |id: &usize| {
                self.slots
                    .get(*id)
                    .and_then(Option::as_ref)
                    .map_or(f32::MAX, |l| l.pos.distance_squared(eye))
            };
            let next = (0..self.pending.len()).min_by(|&a, &b| {
                let of = |n: usize| self.pending.get(n).map_or(f32::MAX, far);
                of(a).total_cmp(&of(b))
            });
            let Some(n) = next else { break };
            let id = self.pending.swap_remove(n);
            let Some(l) = self.slots.get(id).and_then(Option::as_ref) else {
                continue;
            };
            for face in 0..6u32 {
                let (x, y) = (
                    (id as u32 % LAMP_ROW * 6 + face) * LAMP_MAP,
                    id as u32 / LAMP_ROW * LAMP_MAP,
                );
                let side = LAMP_MAP as f32;
                pass.set_viewport(x as f32, y as f32, side, side, 0.0, 1.0);
                pass.set_scissor_rect(x, y, LAMP_MAP, LAMP_MAP);
                pass.set_pipeline(wipe);
                pass.set_bind_group(0, &self.map_bind, &[0]);
                pass.draw(0..3, 0..1);
                pass.set_pipeline(depth_only);
                let near = |c: Vec3, r: f32| {
                    let reach = r + l.radius;
                    c.distance_squared(l.pos) < reach * reach
                };
                let slot = 1 + (id as u64 * 6 + u64::from(face));
                draw_into(&mut pass, &self.map_bind, slot, items, false, &near);
            }
            // Its maps are there: it shines.
            if let Some(ready) = self.ready.get_mut(id) {
                *ready = true;
            }
            gpu.queue.write_buffer(
                &self.lamps_buf,
                id as u64 * 32,
                bytemuck::bytes_of(&lamp_u(l, true)),
            );
        }
    }
}

/// What the probes saw, as the relighting reads it: a sheet to a layer.
fn seen_texture(device: &wgpu::Device, [nx, ny, nz]: [u32; 3]) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("probes seen"),
        size: wgpu::Extent3d {
            width: nx,
            height: nz * ny,
            depth_or_array_layers: (RAYS + 2) as u32,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// What a grid of probes and the scene's group are bound from.
struct Parts {
    sun_map: wgpu::TextureView,
    glass_map: wgpu::TextureView,
    glass_depth: wgpu::TextureView,
    lamp_maps: wgpu::TextureView,
    relight_layout: wgpu::BindGroupLayout,
    layout: wgpu::BindGroupLayout,
    light_buf: wgpu::Buffer,
    lamps_buf: wgpu::Buffer,
    compare: wgpu::Sampler,
    smooth: wgpu::Sampler,
}

impl Parts {
    /// A grid of probes with its corner at `lo`, relit from `seen`; and
    /// the scene's group that reads its light.
    fn grid(
        &self,
        device: &wgpu::Device,
        seen: wgpu::Texture,
        lo: Vec3,
        dims: [u32; 3],
    ) -> (Grid, wgpu::BindGroup) {
        let [nx, ny, nz] = dims;
        let sheets = seen.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let light = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("probes"),
                size: wgpu::Extent3d {
                    width: nx,
                    height: nz,
                    depth_or_array_layers: ny,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let view = wgpu::BindingResource::TextureView;
        let sampler = wgpu::BindingResource::Sampler;
        let relit = [
            self.light_buf.as_entire_binding(),
            view(&self.sun_map),
            sampler(&self.compare),
            view(&self.glass_map),
            view(&self.glass_depth),
            view(&sheets),
        ];
        let relight_bind = gpu::post::bind(device, "relight", &self.relight_layout, &relit);
        let lit = [
            self.light_buf.as_entire_binding(),
            self.lamps_buf.as_entire_binding(),
            view(&self.sun_map),
            sampler(&self.compare),
            view(&self.glass_map),
            view(&self.glass_depth),
            view(&light),
            sampler(&self.smooth),
            view(&self.lamp_maps),
        ];
        let bind = gpu::post::bind(device, "light", &self.layout, &lit);
        (
            Grid {
                light,
                lo: [lo.x, lo.y, lo.z, probe::CELL],
                dims,
                relight_bind,
                seen,
            },
            bind,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bake that fails is over: the next region is baked, and the light
    /// is not held for good waiting on what will never come.
    #[test]
    fn a_bake_that_fails_holds_no_other() {
        fn broken(region: &Region) -> Probes {
            assert!(region.dims != [1, 1, 1], "a bake that fails");
            probe::bake(region)
        }
        let region = |n| Region {
            lo: Vec3::ZERO,
            dims: [n, 1, 1],
            parts: Vec::new(),
            lights: Vec::new(),
        };
        let mut baker = Baker::new(broken);
        let until = |baker: &mut Baker, what: &str| {
            let start = std::time::Instant::now();
            loop {
                let done = baker.done();
                if done.is_some() || !baker.busy() {
                    return done;
                }
                assert!(
                    start.elapsed().as_secs() < 30,
                    "{what}: still baking after 30 s"
                );
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        baker.start(region(1));
        assert!(until(&mut baker, "the bake that fails").is_none());
        baker.start(region(2));
        let next = until(&mut baker, "the next bake");
        assert_eq!(
            next.map(|p| p.dims),
            Some([2, 1, 1]),
            "the next region is baked"
        );
    }

    /// The shaders are valid WGSL (checked without a GPU).
    #[test]
    fn the_shaders_are_valid() -> Result<(), String> {
        gpu::wgsl::check(&source(SCENE))?;
        gpu::wgsl::check(&source(MAPS))?;
        gpu::wgsl::check(&source(RELIGHT))?;
        gpu::wgsl::check(&gpu::wgsl::join(&[super::super::post::SHADER]))
    }

    /// The sun's map holds the town's box for a sun straight overhead (no
    /// up to turn the view by along the sun's line): a finite view that
    /// puts every corner of the box inside the map.
    #[test]
    fn an_overhead_sun_sees_the_town() {
        let (lo, hi) = (Vec3::new(-50.0, -5.0, -40.0), Vec3::new(60.0, 30.0, 45.0));
        for key in [Vec3::Y, Vec3::new(0.001, 1.0, 0.0).normalize(), -Vec3::Y] {
            let m = flat_view(lo, hi, -key);
            assert!(m.is_finite(), "{key}: {m}");
            for i in 0..8 {
                let c = Vec3::new(
                    if i & 1 == 0 { lo.x } else { hi.x },
                    if i & 2 == 0 { lo.y } else { hi.y },
                    if i & 4 == 0 { lo.z } else { hi.z },
                );
                let p = m.project_point3(c);
                assert!(
                    p.abs().max_element() <= 1.0 + 1e-4 && p.z >= -1e-4,
                    "{key}: {c} lands at {p}"
                );
            }
        }
    }

    /// A flame's map and the shader's reading of it agree: a point straight
    /// out through each side of the box lands in the middle of that side's
    /// map, at a depth between 0 and 1 that grows with distance.
    #[test]
    fn a_flame_sees_out_through_each_side() {
        let at = Vec3::new(3.0, 2.0, -5.0);
        let ways = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
        for (face, way) in ways.into_iter().enumerate() {
            let m = lamp_view(at, 10.0, face);
            let near = m.project_point3(at + way * 2.0);
            let far = m.project_point3(at + way * 8.0);
            assert!(near.x.abs() < 1e-5 && near.y.abs() < 1e-5, "{face}: {near}");
            assert!(
                0.0 < near.z && near.z < far.z && far.z < 1.0,
                "{face}: {near} {far}"
            );
            // Up in the map is the side's own up.
            let up = if face / 2 == 1 { Vec3::Z } else { Vec3::Y };
            assert!(m.project_point3(at + way * 2.0 + up).y > 0.4);
            // Behind the flame is not in this side's map at all.
            let behind = m * (at - way * 2.0).extend(1.0);
            assert!(behind.w < 0.0);
        }
    }
}
