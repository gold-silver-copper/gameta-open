//! Terrain meshes with distance level of detail.
//!
//! The ground is a quadtree of square chunks, each a grid of `QUADS` x
//! `QUADS` quads sampled from the world's height, normal and ground
//! functions. Near the eye chunks split into four smaller ones; far away one
//! chunk covers kilometres. A chunk splits only once all four children are
//! drawn, so the ground is always covered exactly once and detail arrives
//! gradually while flying. Each chunk hangs a skirt down from its edges, which
//! hides the gaps where a fine chunk meets a coarse one.
//!
//! Every chunk has the same number of vertices, so they share one buffer of `gpu::Slots`, each
//! in a slot of its own, and each pass draws all its chunks in one indirect call: hundreds of
//! chunks a pass, five passes a frame, were thousands of draw calls to record. A built chunk is
//! sent to the GPU a budget of bytes a frame, nearest first, and drawn once it is all there.

use super::jobs::Jobs;
use super::{Done, Kit, Pass, shaders};
use crate::sets::borrego::World;
use ::mesh::Frustum;
use crate::borrego_world::{FINEST, Ground, WORLD_SIZE};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use wgpu::util::DeviceExt;

/// Quads along each side of a chunk.
const QUADS: u32 = 32;
const SIDE: u32 = QUADS + 1;
/// Side of the smallest chunks. Their quads are half the world's finest cell:
/// a mesh at `FINEST` cuts the smallest bumps short, and wheels should sit on
/// the ground that is drawn.
const CHUNK: f32 = FINEST * 0.5 * QUADS as f32;
/// Levels above the finest; the root chunk, `CHUNK << ROOT_LEVEL` wide,
/// covers the whole world.
const ROOT_LEVEL: u8 = 12;
/// A chunk splits when the eye is closer than this many chunk widths. Larger
/// is finer: at 3.5 a quad spans about half a degree of view.
const SPLIT: f32 = 3.5;
/// Chunks being built or waiting to be sent at once; more wait until the eye still wants them.
const IN_FLIGHT: usize = 32;
/// Builds of one chunk that may fail before it is given up on.
pub const TRIES: u32 = 3;
/// Chunks kept drawn before those used least lately are freed.
const KEEP: usize = 3000;
/// Vertices in every chunk: the grid, then the skirt.
const VERTICES: u32 = SIDE * SIDE + 4 * QUADS;
/// Indices of every chunk: two triangles a grid quad, then two a skirt quad.
const INDICES: u32 = 6 * (QUADS * QUADS + 4 * QUADS);
/// Chunk slots the shared buffer starts with; it doubles when full.
const FIRST_SLOTS: u32 = 512;
/// Bytes of chunks sent to the GPU a frame while playing (settling sends all at once). A chunk
/// is 34 KB, so this is about 30 chunks, near a whole `IN_FLIGHT` batch: the workers rarely
/// finish more in a frame, and a frame where many land at once writes no more than this.
pub const SEND: usize = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    level: u8,
    x: i32,
    z: i32,
}

impl Key {
    fn size(self) -> f32 {
        CHUNK * (1u32 << self.level) as f32
    }

    /// The chunk's corner with the least x and z.
    fn origin(self) -> (f32, f32) {
        let half = WORLD_SIZE * 0.5;
        let s = self.size();
        (self.x as f32 * s - half, self.z as f32 * s - half)
    }

    /// This chunk, or the one at `level` it was split from.
    fn at_least(self, level: u8) -> Key {
        let up = level
            .saturating_sub(self.level)
            .min(ROOT_LEVEL - self.level.min(ROOT_LEVEL));
        Key {
            level: self.level + up,
            x: self.x >> up,
            z: self.z >> up,
        }
    }

    fn children(self) -> Option<[Key; 4]> {
        let level = self.level.checked_sub(1)?;
        let (x, z) = (self.x * 2, self.z * 2);
        Some([(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dz)| Key {
            level,
            x: x + dx,
            z: z + dz,
        }))
    }

    /// Distance from `eye` to the chunk's box spanning heights `lo..hi`.
    fn distance(self, eye: Vec3, lo: f32, hi: f32) -> f32 {
        let (x, z) = self.origin();
        let s = self.size();
        let min = Vec3::new(x, lo, z);
        let max = Vec3::new(x + s, hi, z + s);
        (eye.clamp(min, max) - eye).length()
    }

    /// How soon the eye wants this chunk: its distance in chunk widths, nearest first.
    fn rank(self, eye: Vec3) -> f32 {
        self.distance(eye, 0.0, 0.0) / self.size()
    }
}

/// A chunk's mesh, sampled by a worker and waiting to be uploaded.
pub struct Built {
    key: Key,
    vertices: Vec<TerrainVertex>,
    /// The water surface over the chunk, if any water lies on it.
    water: Option<Vec<TerrainVertex>>,
    lo: f32,
    hi: f32,
}

impl gpu::Slotted for Built {
    type Key = Key;
    type Vertex = TerrainVertex;
    fn key(&self) -> Key {
        self.key
    }
    fn vertices(&self) -> &[TerrainVertex] {
        &self.vertices
    }
}

/// What a drawn chunk keeps beside its vertices in the slots.
struct Chunk {
    water: Option<wgpu::Buffer>,
    lo: f32,
    hi: f32,
}

pub struct Terrain {
    stream: Stream,
    pipeline: wgpu::RenderPipeline,
    water_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    /// Scratch buffers reused across frames in `prepare`.
    drawn_bounds: Vec<(Key, f32, f32)>,
    coarse_bounds: Vec<(Key, f32, f32)>,
    up_keys: Vec<Key>,
}

/// The chunks: being built, on their way to the GPU, and drawn.
struct Stream {
    /// Every chunk's vertices, a slot each, and the chunks waiting to be sent.
    slots: gpu::Slots<Built>,
    /// What each chunk drawn from `slots` keeps beside it.
    chunks: HashMap<Key, Chunk>,
    /// The chunks covering the ground this frame.
    drawn: Vec<Key>,
    /// Chunks the workers are building.
    pending: HashSet<Key>,
    /// How many times each chunk's build has failed.
    failures: HashMap<Key, u32>,
    /// Where the eye was last: chunks are sent nearest it first.
    eye: Vec3,
    /// Chunks kept drawn before those used least lately are freed.
    keep: usize,
}

const ROOT: Key = Key {
    level: ROOT_LEVEL,
    x: 0,
    z: 0,
};

impl Terrain {
    pub fn new(kit: &Kit, gpu: &gpu::Gpu, world: &World) -> Result<Self, gpu::GpuError> {
        let layout = [Some(TERRAIN_LAYOUT)];
        let pipeline = kit.pipeline("terrain", shaders::TERRAIN, "vs_main", Pass::Scene, &layout);
        let water_pipeline = kit.pipeline("water", shaders::WATER, "vs_main", Pass::Scene, &layout);
        let shadow_pipeline = kit.pipeline(
            "terrain shadow",
            shaders::SHADOW,
            "vs_terrain",
            Pass::Shadow,
            &layout,
        );
        Ok(Self {
            stream: Stream::new(gpu, mesh(world, ROOT))?,
            pipeline,
            water_pipeline,
            shadow_pipeline,
            drawn_bounds: Vec::new(),
            coarse_bounds: Vec::new(),
            up_keys: Vec::new(),
        })
    }

    /// Sends up to `budget` bytes of built chunks to the GPU, chooses the chunks to draw from
    /// `eye` and asks `jobs` for the missing finer ones, nearest first. Returns how many were
    /// missing: zero means the chunks drawn are the ones `eye` wants.
    pub fn update(
        &mut self,
        gpu: &gpu::Gpu,
        eye: Vec3,
        jobs: &Jobs<Done>,
        world: &Arc<World>,
        budget: usize,
    ) -> usize {
        let wanted = self.stream.frame(gpu, eye, budget);
        let s = &mut self.stream;
        let room = IN_FLIGHT.saturating_sub(s.pending.len() + s.slots.queue().count());
        let start: Vec<Key> = wanted
            .iter()
            .copied()
            .filter(|k| !s.pending.contains(k) && !s.slots.is_queued(*k))
            .filter(|k| s.failures.get(k).is_none_or(|&n| n < TRIES))
            .take(room)
            .collect();
        for key in start {
            s.pending.insert(key);
            let world = Arc::clone(world);
            jobs.spawn(move || Done::Chunk(mesh(&world, key)), Done::ChunkLost(key));
        }
        wanted.len()
    }

    /// A chunk's build failed: it is asked for again, up to `TRIES` times;
    /// after that its parent stays drawn in its place.
    pub fn lost(&mut self, key: Key) {
        self.stream.lost(key);
    }

    /// A chunk given up on, if any.
    pub fn failed(&self) -> Option<Key> {
        self.stream
            .failures
            .iter()
            .find(|&(_, &n)| n >= TRIES)
            .map(|(&k, _)| k)
    }

    /// Takes in a chunk a worker built, to be sent to the GPU.
    pub fn receive(&mut self, gpu: &gpu::Gpu, built: Built) {
        self.stream.receive(gpu, built);
    }

    /// Lays out each pass's draws: the chunks inside its clip `planes` (the view's, then each
    /// cascade's). A cascade whose texels are `texel` metres across draws, near the eye, the
    /// coarser chunks the fine ones were split from, down to quads about two texels wide: finer
    /// ground casts no different a shadow there.
    pub fn prepare(&mut self, gpu: &gpu::Gpu, passes: &[(Frustum, f32)]) {
        let Stream {
            slots,
            chunks,
            drawn,
            ..
        } = &mut self.stream;
        slots.begin_draws();
        // The chunks drawn, looked up once.
        self.drawn_bounds.clear();
        self.drawn_bounds.extend(
            drawn
                .iter()
                .filter_map(|k| chunks.get(k).map(|c| (*k, c.lo, c.hi))),
        );
        for (planes, texel) in passes {
            let quad = CHUNK / QUADS as f32;
            let level = (2.0 * texel / quad).max(1.0).log2().floor() as u8;
            let these: &[(Key, f32, f32)] = if level == 0 {
                &self.drawn_bounds
            } else {
                // A coarser chunk not drawn (given up on) leaves its fine ones drawn.
                self.up_keys.clear();
                self.up_keys.extend(self.drawn_bounds.iter().map(|(k, _, _)| k.at_least(level)));
                self.up_keys.sort_unstable();
                self.up_keys.dedup();
                self.coarse_bounds.clear();
                for &a in &self.up_keys {
                    if let Some(c) = chunks.get(&a) {
                        self.coarse_bounds.push((a, c.lo, c.hi));
                    } else {
                        self.coarse_bounds.extend(
                            self.drawn_bounds
                                .iter()
                                .filter(|(d, _, _)| d.at_least(level) == a)
                                .copied(),
                        );
                    }
                }
                &self.coarse_bounds
            };
            slots.pass(
                these
                    .iter()
                    .filter(|&&(key, lo, hi)| visible_bounds(planes, key, lo, hi))
                    .map(|&(key, _, _)| key),
            );
        }
        slots.finish_draws(gpu);
    }

    fn visible<'a>(&'a self, planes: &'a Frustum) -> impl Iterator<Item = &'a Chunk> + 'a {
        let s = &self.stream;
        s.drawn.iter().filter_map(move |key| {
            let chunk = s.chunks.get(key)?;
            visible(planes, *key, chunk).then_some(chunk)
        })
    }

    /// Draws the ground, then the water over it, as `prepare` laid out pass 0.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, planes: &Frustum) {
        pass.set_pipeline(&self.pipeline);
        self.stream.slots.draw(pass, 0);
        pass.set_pipeline(&self.water_pipeline);
        // The water sheets are the chunks' grid: the slots' own index list.
        let indices = self.stream.slots.indices();
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        for chunk in self.visible(planes) {
            if let Some(water) = &chunk.water {
                pass.set_vertex_buffer(0, water.slice(..));
                pass.draw_indexed(0..INDICES, 0, 0..1);
            }
        }
    }

    /// Draws pass `index` (a cascade, from 1) as `prepare` laid it out.
    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass, index: usize) {
        pass.set_pipeline(&self.shadow_pipeline);
        self.stream.slots.draw(pass, index);
    }
}

impl Stream {
    /// Chunks streamed under `root`, which is sent whole: there is ground from the first frame.
    fn new(gpu: &gpu::Gpu, root: Built) -> Result<Stream, gpu::GpuError> {
        let mut stream = Stream {
            slots: gpu::Slots::new(
                &gpu.device,
                "terrain chunks",
                VERTICES,
                &indices(),
                FIRST_SLOTS,
            )?,
            chunks: HashMap::new(),
            drawn: Vec::new(),
            pending: HashSet::new(),
            failures: HashMap::new(),
            eye: Vec3::ZERO,
            keep: KEEP,
        };
        stream.receive(gpu, root);
        stream.send(gpu, usize::MAX);
        Ok(stream)
    }

    /// Queues a chunk a worker built, to be sent nearest the eye first. One that does not fill a
    /// slot is reported and asked for again, as a lost build is.
    fn receive(&mut self, gpu: &gpu::Gpu, built: Built) {
        let key = built.key;
        self.pending.remove(&key);
        if let Err(e) = self.slots.push(gpu, key.rank(self.eye), built) {
            eprintln!("terrain chunk {key:?} not taken: {e}");
            self.lost(key);
        }
    }

    fn lost(&mut self, key: Key) {
        self.pending.remove(&key);
        let n = self.failures.entry(key).or_insert(0);
        *n += 1;
        if *n == TRIES {
            eprintln!(
                "terrain chunk {key:?} failed to build {TRIES} times; drawing coarser ground there"
            );
        }
    }

    /// Sends up to `budget` bytes of the queued chunks; those now whole are drawn from now on.
    fn send(&mut self, gpu: &gpu::Gpu, budget: usize) {
        for built in self.slots.send(gpu, budget) {
            let water = built.water.as_deref().map(|w| {
                gpu.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("water chunk"),
                        contents: bytemuck::cast_slice(w),
                        usage: wgpu::BufferUsages::VERTEX,
                    })
            });
            let (lo, hi) = (built.lo, built.hi);
            self.chunks.insert(built.key, Chunk { water, lo, hi });
        }
    }

    /// A frame seen from `eye`: sends up to `budget` bytes of queued chunks, chooses the chunks
    /// to draw, and frees those used least lately once more than `keep` are drawn. Gives the
    /// finer chunks the eye wants that are not drawn yet, nearest first.
    fn frame(&mut self, gpu: &gpu::Gpu, eye: Vec3, budget: usize) -> Vec<Key> {
        self.eye = eye;
        self.slots.next_frame();
        self.slots.rank(|b| b.key.rank(eye));
        self.send(gpu, budget);
        let chunks = &self.chunks;
        let Selection {
            drawn,
            wanted,
            visited,
        } = select(eye, &|k| chunks.get(&k).map(|c| (c.lo, c.hi)));
        // Ancestors count as used too: selection walks down through them, from the root, so the
        // root and every chunk drawn are used each frame and never freed.
        for key in visited {
            self.slots.touch(key);
        }
        // Nearest first, so hidden ground fails the depth test before shading. Each key's
        // distance is worked out once, not in every comparison (each a map lookup).
        let near = |k: &Key| {
            let (lo, hi) = chunks.get(k).map_or((0.0, 0.0), |c| (c.lo, c.hi));
            k.distance(eye, lo, hi)
        };
        let drawn = by_distance(drawn, near);
        self.drawn = drawn;
        for key in self.slots.evict(self.keep, 0) {
            self.chunks.remove(&key);
        }
        by_distance(wanted, |k| k.rank(eye))
    }
}

/// Whether any of chunk `key` lies inside `planes`.
fn visible(planes: &Frustum, key: Key, chunk: &Chunk) -> bool {
    visible_bounds(planes, key, chunk.lo, chunk.hi)
}

fn visible_bounds(planes: &Frustum, key: Key, lo_y: f32, hi_y: f32) -> bool {
    let (x, z) = key.origin();
    let s = key.size();
    // The skirt hangs below the lowest vertex.
    let lo = Vec3::new(x, lo_y - skirt(s), z);
    let hi = Vec3::new(x + s, hi_y, z + s);
    planes.sees_box(lo, hi)
}

/// The chunks to draw, the finer ones the eye wants that are not built, and
/// every built chunk the choice walked through.
#[derive(Debug, Default)]
struct Selection {
    drawn: Vec<Key>,
    wanted: Vec<Key>,
    visited: Vec<Key>,
}

/// Walks down from the root through the built chunks (`built` gives each one's
/// height range): a chunk splits when the eye is near and all four children
/// are built; if some are not, it is drawn and they are wanted.
fn select(eye: Vec3, built: &dyn Fn(Key) -> Option<(f32, f32)>) -> Selection {
    fn walk(key: Key, eye: Vec3, built: &dyn Fn(Key) -> Option<(f32, f32)>, out: &mut Selection) {
        let Some((lo, hi)) = built(key) else {
            return;
        };
        out.visited.push(key);
        let split = key.distance(eye, lo, hi) < key.size() * SPLIT;
        match key.children() {
            Some(children) if split => {
                let before = out.wanted.len();
                for child in children {
                    if built(child).is_none() {
                        out.wanted.push(child);
                    }
                }
                if out.wanted.len() == before {
                    for child in children {
                        walk(child, eye, built, out);
                    }
                } else {
                    out.drawn.push(key);
                }
            }
            _ => out.drawn.push(key),
        }
    }
    let mut out = Selection::default();
    walk(ROOT, eye, built, &mut out);
    out
}

/// How far a chunk's skirt hangs below its edge: more than the step between
/// its surface and a neighbour's finer or coarser one.
fn skirt(size: f32) -> f32 {
    // Streaming can leave neighbours a few levels apart, so cover several
    // quads of slope, not one.
    2.0 + size / QUADS as f32 * 4.0
}

/// The grid cells along the edge of a chunk, once each, in order round it.
fn rim() -> impl Iterator<Item = (u32, u32)> {
    let q = QUADS;
    (0..q)
        .map(move |i| (i, 0))
        .chain((0..q).map(move |j| (q, j)))
        .chain((0..q).map(move |i| (q - i, q)))
        .chain((0..q).map(move |j| (0, q - j)))
}

/// Grid vertices sampled beyond each edge of a chunk: normals and sky occlusion
/// are worked out from the grid itself, so chunks sharing an edge agree on it.
const HALO: i32 = 4;

/// A ground vertex: what lies there as well as where. Mirrors `TERRAIN_LAYOUT`
/// and the inputs of terrain.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct TerrainVertex {
    pos: [f32; 3],
    /// The normal, and in w how much of the sky the ground around hides.
    normal: [i8; 4],
    /// The ground's own colour (sRGB) and its bare rock share.
    colour: [u8; 4],
    /// Shares of wash, desert pavement, playa and sand (drifted or beach).
    flats: [u8; 4],
    /// Shares of scree, of mudstone and of crystalline rock among the rock,
    /// and of the ground the scrub's crowns cover.
    rock: [u8; 4],
}

impl TerrainVertex {
    fn pos(&self) -> [f32; 3] {
        self.pos
    }

    fn lowered(mut self, by: f32) -> Self {
        let [x, y, z] = self.pos;
        self.pos = [x, y - by, z];
        self
    }
}

const TERRAIN_LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<TerrainVertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4, 3 => Unorm8x4, 4 => Unorm8x4
    ],
};

/// Samples the world over chunk `key`: the grid, then the skirt, one vertex
/// under each rim vertex. Returns its lowest and highest surface heights.
fn mesh(world: &World, key: Key) -> Built {
    let (ox, oz) = key.origin();
    let step = key.size() / QUADS as f32;
    let wide = SIDE as i32 + 2 * HALO;
    let at = |i: i32, j: i32| (ox + i as f32 * step, oz + j as f32 * step);
    // Detail finer than this chunk's spacing would alias: leave it out.
    let heights: Vec<f32> = (0..wide * wide)
        .map(|k| {
            let (x, z) = at(k % wide - HALO, k / wide - HALO);
            world.surface(x, z, step)
        })
        .collect();
    let h = |i: i32, j: i32| {
        heights
            .get(((j + HALO) * wide + i + HALO) as usize)
            .copied()
            .unwrap_or(0.0)
    };
    let mut vertices = Vec::with_capacity((SIDE * SIDE + 4 * QUADS) as usize);
    let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
    for j in 0..SIDE as i32 {
        for i in 0..SIDE as i32 {
            let (x, z) = at(i, j);
            let y = h(i, j);
            let slope =
                Vec2::new(h(i + 1, j) - h(i - 1, j), h(i, j + 1) - h(i, j - 1)) / (2.0 * step);
            let normal = Vec3::new(-slope.x, 1.0, -slope.y).normalize_or(Vec3::Y);
            let hidden = sky_hidden(&h, i, j, step, slope);
            vertices.push(TerrainVertex::new(
                Vec3::new(x, y, z),
                normal,
                hidden,
                &world.ground_at(x, z, step),
                world.canopy(x, z),
            ));
            lo = lo.min(y);
            hi = hi.max(y);
        }
    }
    let ground = |i: i32, j: i32| h(i, j);
    let water_at = |i: i32, j: i32| {
        let (x, z) = at(i, j);
        world.water(x, z).map(|l| (l, l - world.height(x, z)))
    };
    let sheet = water_sheet(step, ground, water_at);
    let water: Option<Vec<TerrainVertex>> = sheet.map(|sheet| {
        vertices
            .iter()
            .zip(sheet)
            .map(|(v, (top, depth))| {
                let [x, _, z] = v.pos();
                hi = hi.max(top);
                TerrainVertex::water(Vec3::new(x, top, z), depth / WATER_DEPTH)
            })
            .collect()
    });
    let drop = skirt(key.size());
    let hang = |grid: &[TerrainVertex]| -> Vec<TerrainVertex> {
        rim()
            .filter_map(|(i, j)| grid.get((j * SIDE + i) as usize).copied())
            .map(|v| v.lowered(drop))
            .collect()
    };
    let skirt = hang(&vertices);
    vertices.extend(skirt);
    let water = water.map(|mut water| {
        let hem = hang(&water);
        water.extend(hem);
        water
    });
    Built {
        key,
        vertices,
        water,
        lo,
        hi,
    }
}

/// How much of the sky the ground around grid vertex (i, j) hides, 0 to 1:
/// how far it rises above the vertex's own slope, two and four steps out in
/// eight directions. Hollows and the floors of gullies see less sky than
/// crests, which shows in the soft light where the sun does not reach.
fn sky_hidden(h: &impl Fn(i32, i32) -> f32, i: i32, j: i32, step: f32, slope: Vec2) -> f32 {
    const AROUND: [(i32, i32); 8] = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    let here = h(i, j);
    let mut hidden = 0.0;
    for (di, dj) in AROUND {
        for reach in [2, 4] {
            let (si, sj) = (di * reach, dj * reach);
            let off = Vec2::new(si as f32, sj as f32) * step;
            let rise = h(i + si, j + sj) - here - slope.dot(off);
            let t = rise.max(0.0) / off.length();
            hidden += t / (1.0 + t * t).sqrt();
        }
    }
    hidden / (AROUND.len() * 2) as f32
}

/// Water closer than this many vertices to a chunk's edge decides how the
/// edge looks, so it is sampled that far beyond: one for whether a vertex
/// carries water, one more for whether a vertex is beside water.
const WATER_HALO: i32 = 2;

/// The water sheet over a chunk's grid, row by row: at each vertex its height
/// and the water's depth there, or `None` if no vertex carries water or lies
/// beside it.
/// `ground(i, j)` is the chunk mesh's height at grid vertex (i, j); `water(i,
/// j)` the level and depth of water standing there, if any, asked for up to
/// `WATER_HALO` vertices beyond the grid, so chunks sharing an edge agree on it.
///
/// A vertex carries water if it and at least three of its four neighbours
/// are wet: water narrower than the spacing would only make spikes. A vertex
/// beside carried water sits a quarter quad below the lower of its level and
/// the ground, so the sheet slopes down into the ground and the ground cuts
/// the shoreline along its own contour, even where a beach is nearly level
/// with the water. Elsewhere the sheet lies well below the ground.
fn water_sheet(
    step: f32,
    ground: impl Fn(i32, i32) -> f32,
    water: impl Fn(i32, i32) -> Option<(f32, f32)>,
) -> Option<Vec<(f32, f32)>> {
    let side = SIDE as i32;
    let wide = side + 2 * WATER_HALO;
    let wet: Vec<Option<(f32, f32)>> = (0..wide * wide)
        .map(|k| water(k % wide - WATER_HALO, k / wide - WATER_HALO))
        .collect();
    let raw = |i: i32, j: i32| {
        let inside = (-WATER_HALO..side + WATER_HALO).contains(&i)
            && (-WATER_HALO..side + WATER_HALO).contains(&j);
        inside
            .then(|| {
                wet.get(((j + WATER_HALO) * wide + i + WATER_HALO) as usize)
                    .copied()
                    .flatten()
            })
            .flatten()
    };
    const AROUND: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let carried = |i: i32, j: i32| {
        raw(i, j).filter(|_| {
            AROUND
                .iter()
                .filter(|(di, dj)| raw(i + di, j + dj).is_some())
                .count()
                >= 3
        })
    };
    let mut any = false;
    let sheet: Vec<(f32, f32)> = (0..side * side)
        .map(|k| {
            let (i, j) = (k % side, k / side);
            let y = ground(i, j);
            if let Some(here) = carried(i, j) {
                any = true;
                return here;
            }
            let shore: Vec<f32> = AROUND
                .iter()
                .filter_map(|(di, dj)| carried(i + di, j + dj))
                .map(|(level, _)| level)
                .collect();
            if shore.is_empty() {
                (y - 2.0 * step, 0.0)
            } else {
                any = true;
                let level = shore.iter().sum::<f32>() / shore.len() as f32;
                (level.min(y) - 0.25 * step, 0.0)
            }
        })
        .collect();
    any.then_some(sheet)
}

/// Two triangles per grid quad, then two per skirt quad. Every chunk shares
/// this topology, so one index buffer serves them all.
fn indices() -> Vec<u32> {
    let mut out = Vec::with_capacity(INDICES as usize);
    for j in 0..QUADS {
        for i in 0..QUADS {
            let a = j * SIDE + i;
            let (b, c, d) = (a + 1, a + SIDE, a + SIDE + 1);
            out.extend([a, c, b, b, c, d]);
        }
    }
    let ring: Vec<u32> = rim().map(|(i, j)| j * SIDE + i).collect();
    let n = ring.len() as u32;
    let base = SIDE * SIDE;
    for (k, (&a, &b)) in ring.iter().zip(ring.iter().cycle().skip(1)).enumerate() {
        let k = k as u32;
        let (sa, sb) = (base + k, base + (k + 1) % n);
        out.extend([a, sa, b, b, sa, sb]);
    }
    out
}

/// Water this deep or deeper looks the same: the depth stored per vertex is
/// a share of it.
const WATER_DEPTH: f32 = 6.0;

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl TerrainVertex {
    /// The ground at `pos`: its colour gamma-encoded into bytes so dark ground
    /// keeps its precision (by the 2.2 power `terrain.wgsl` takes off again, so
    /// not the exact sRGB curve), and the shares the shader draws each material by.
    fn new(pos: Vec3, normal: Vec3, hidden: f32, g: &Ground, canopy: f32) -> Self {
        let c = g.surface.colour.max(Vec3::ZERO).powf(1.0 / 2.2);
        let s = &g.shares;
        Self {
            pos: pos.to_array(),
            normal: [
                gpu::pack::snorm8(normal.x),
                gpu::pack::snorm8(normal.y),
                gpu::pack::snorm8(normal.z),
                gpu::pack::snorm8(hidden),
            ],
            colour: [byte(c.x), byte(c.y), byte(c.z), byte(s.rock)],
            flats: [
                byte(s.wash),
                byte(s.pavement),
                byte(s.playa),
                byte(s.drift.max(s.sand)),
            ],
            rock: [byte(s.scree), byte(s.clay), byte(s.crystal), byte(canopy)],
        }
    }

    /// A vertex of the water sheet, with the water's depth there as a share of
    /// `WATER_DEPTH` in the colour's alpha.
    fn water(pos: Vec3, depth: f32) -> Self {
        Self {
            pos: pos.to_array(),
            normal: [0, 127, 0, 0],
            colour: [0, 0, 0, byte(depth)],
            flats: [0; 4],
            rock: [0; 4],
        }
    }
}

/// `keys` ordered by `distance`, nearest first, each distance worked out once.
fn by_distance(keys: Vec<Key>, distance: impl Fn(&Key) -> f32) -> Vec<Key> {
    let mut far: Vec<(f32, Key)> = keys.into_iter().map(|k| (distance(&k), k)).collect();
    far.sort_by(|a, b| a.0.total_cmp(&b.0));
    far.into_iter().map(|(_, k)| k).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(k: Key) -> (f64, f64, f64) {
        let (x, z) = k.origin();
        (f64::from(x), f64::from(z), f64::from(k.size()))
    }

    fn overlap(a: Key, b: Key) -> bool {
        let ((ax, az, asz), (bx, bz, bsz)) = (rect(a), rect(b));
        ax < bx + bsz && bx < ax + asz && az < bz + bsz && bz < az + asz
    }

    #[test]
    fn selection_covers_the_ground_once_while_chunks_are_missing() {
        let eye = Vec3::new(1234.0, 10.0, -987.0);
        // Some chunks are not built yet, as while streaming: a pseudo-random
        // third of those below level 6.
        let built = |k: Key| {
            let h = seed::cell(0, 0, k.x, k.z);
            (k.level >= 6 || !h.is_multiple_of(3)).then_some((0.0, 0.0))
        };
        let sel = select(eye, &built);
        let area: f64 = sel.drawn.iter().map(|&k| rect(k).2.powi(2)).sum();
        assert_eq!(area, f64::from(ROOT.size()).powi(2));
        for (i, &a) in sel.drawn.iter().enumerate() {
            assert!(built(a).is_some(), "drew {a:?}, which is not built");
            for &b in sel.drawn.iter().skip(i + 1) {
                assert!(!overlap(a, b), "{a:?} and {b:?} both drawn");
            }
        }
        // A shadow cascade's coarser chunks (each drawn one, or the one at a level it was split
        // from) cover the ground once too.
        for level in 1..4 {
            let mut up: Vec<Key> = sel.drawn.iter().map(|k| k.at_least(level)).collect();
            up.sort_unstable();
            up.dedup();
            let area: f64 = up.iter().map(|&k| rect(k).2.powi(2)).sum();
            assert_eq!(area, f64::from(ROOT.size()).powi(2));
            for (i, &a) in up.iter().enumerate() {
                assert!(a.level >= level);
                for &b in up.iter().skip(i + 1) {
                    assert!(
                        !overlap(a, b),
                        "{a:?} and {b:?} both drawn at level {level}"
                    );
                }
            }
        }
        assert!(!sel.wanted.is_empty());
        for w in &sel.wanted {
            assert!(built(*w).is_none());
            let parent_drawn = sel
                .drawn
                .iter()
                .any(|d| d.children().is_some_and(|c| c.contains(w)));
            assert!(parent_drawn, "wanted {w:?} under no drawn chunk");
        }
        // With everything built, the finest chunk lies under the eye.
        let all = select(eye, &|_| Some((0.0, 0.0)));
        let under = all.drawn.iter().find(|k| {
            let (x, z, s) = rect(**k);
            (x..x + s).contains(&f64::from(eye.x)) && (z..z + s).contains(&f64::from(eye.z))
        });
        assert_eq!(under.map(|k| k.level), Some(0));
    }

    #[test]
    fn neighbouring_chunks_agree_on_their_shared_water() {
        // A lake in a bowl, and a river too narrow for a coarse mesh.
        let ground_at =
            |x: f32, z: f32| 0.002 * ((x - 40.0).powi(2) + (z - 25.0).powi(2)).sqrt().powi(2) - 3.0;
        let water_at = |x: f32, z: f32| {
            let g = ground_at(x, z);
            let river = (z - 61.3).abs() < 1.2;
            (g < 0.0 || river).then_some((0.0f32.max(g + 0.3 * f32::from(u8::from(river))), 1.0))
        };
        let step = 2.0;
        let sheet = |ox: f32, oz: f32| {
            let at = |i: i32, j: i32| (ox + i as f32 * step, oz + j as f32 * step);
            water_sheet(
                step,
                |i, j| {
                    let (x, z) = at(i, j);
                    ground_at(x, z)
                },
                |i, j| {
                    let (x, z) = at(i, j);
                    water_at(x, z)
                },
            )
            .unwrap_or_else(|| (0..SIDE * SIDE).map(|_| (f32::NAN, 0.0)).collect())
        };
        let width = QUADS as f32 * step;
        let side = SIDE as usize;
        let here = sheet(0.0, 0.0);
        let east = sheet(width, 0.0);
        let north = sheet(0.0, width);
        let top = |s: &[(f32, f32)], i: usize, j: usize| s.get(j * side + i).map(|v| v.0);
        let mut wet = 0;
        for k in 0..side {
            let (a, b) = (top(&here, side - 1, k), top(&east, 0, k));
            let (c, d) = (top(&here, k, side - 1), top(&north, k, 0));
            assert_eq!(
                a.map(f32::to_bits),
                b.map(f32::to_bits),
                "east seam at row {k}"
            );
            assert_eq!(
                c.map(f32::to_bits),
                d.map(f32::to_bits),
                "north seam at column {k}"
            );
            wet += usize::from(a.is_some_and(|t| t >= -0.01));
        }
        assert!(wet > 0, "the lake should reach the east seam");
    }

    /// A device to test on, or none (the test then says so and passes).
    fn device() -> Option<gpu::Gpu> {
        gpu::Gpu::headless(&super::super::options())
            .map_err(|e| eprintln!("skipped: no GPU to test on here ({e})"))
            .ok()
    }

    /// A flat chunk of `vertices` vertices.
    fn flat(key: Key, vertices: u32) -> Built {
        let v = TerrainVertex::water(Vec3::ZERO, 0.0);
        Built {
            key,
            vertices: vec![v; vertices as usize],
            water: None,
            lo: 0.0,
            hi: 0.0,
        }
    }

    /// `key`'s quarters, in order.
    fn children(key: Key) -> [Key; 4] {
        let mut quarters = key.children().unwrap();
        quarters.sort_unstable();
        quarters
    }

    /// Where the eye stands: in the root's first quarter, by its corner.
    fn corner() -> Vec3 {
        Vec3::new(-WORLD_SIZE / 2.0 + 10.0, 0.0, -WORLD_SIZE / 2.0 + 10.0)
    }

    #[test]
    fn the_root_and_the_chunks_in_use_outlive_eviction() {
        let Some(gpu) = device() else { return };
        let mut stream = Stream::new(&gpu, flat(ROOT, VERTICES)).unwrap();
        // The root is drawn from the first frame.
        assert!(stream.slots.has(ROOT));
        stream.keep = 1;
        // The root's quarters, and two fine chunks no selection reaches (their parents are not
        // built).
        let unused = [
            Key {
                level: 0,
                x: 0,
                z: 0,
            },
            Key {
                level: 0,
                x: 9,
                z: 5,
            },
        ];
        for key in children(ROOT).into_iter().chain(unused) {
            stream.receive(&gpu, flat(key, VERTICES));
        }
        for _ in 0..3 {
            stream.frame(&gpu, corner(), usize::MAX);
        }
        let mut kept: Vec<Key> = stream.slots.keys().collect();
        kept.sort_unstable();
        let mut used = vec![ROOT];
        used.extend(children(ROOT));
        used.sort_unstable();
        assert_eq!(kept, used);
        // What a freed chunk kept beside its vertices goes with it.
        let mut side: Vec<Key> = stream.chunks.keys().copied().collect();
        side.sort_unstable();
        assert_eq!(side, used);
        let mut drawn = stream.drawn.clone();
        drawn.sort_unstable();
        assert_eq!(drawn, children(ROOT));
    }

    #[test]
    fn a_frame_sends_its_budget_of_chunks_nearest_first() {
        let Some(gpu) = device() else { return };
        let mut stream = Stream::new(&gpu, flat(ROOT, VERTICES)).unwrap();
        // Received farthest first.
        for key in children(ROOT).into_iter().rev() {
            stream.receive(&gpu, flat(key, VERTICES));
        }
        let chunk = VERTICES as usize * std::mem::size_of::<TerrainVertex>();
        let [near, rest @ ..] = children(ROOT);
        stream.frame(&gpu, corner(), chunk);
        assert!(stream.slots.has(near));
        for key in rest {
            assert!(!stream.slots.has(key) && stream.slots.is_queued(key));
        }
        // Until all four quarters are drawn the root covers the ground.
        assert_eq!(stream.drawn, [ROOT]);
        let wanted = stream.frame(&gpu, corner(), usize::MAX);
        assert!(children(ROOT).iter().all(|c| !wanted.contains(c)));
        let mut drawn = stream.drawn.clone();
        drawn.sort_unstable();
        assert_eq!(drawn, children(ROOT));
    }

    #[test]
    fn a_chunk_that_does_not_fill_a_slot_is_built_again() {
        let Some(gpu) = device() else { return };
        let mut stream = Stream::new(&gpu, flat(ROOT, VERTICES)).unwrap();
        let [short, ..] = children(ROOT);
        stream.pending.insert(short);
        stream.receive(&gpu, flat(short, VERTICES - 1));
        assert!(!stream.slots.is_queued(short) && !stream.slots.has(short));
        assert!(stream.pending.is_empty());
        assert_eq!(stream.failures.get(&short), Some(&1));
        // Still wanted, and under `TRIES` failures, so it is asked for again.
        let wanted = stream.frame(&gpu, corner(), usize::MAX);
        assert!(wanted.contains(&short));
        assert_eq!(stream.drawn, [ROOT]);
    }

    #[test]
    fn the_root_chunk_covers_the_world() {
        assert_eq!(ROOT.size(), WORLD_SIZE);
        assert_eq!(ROOT.origin(), (-WORLD_SIZE / 2.0, -WORLD_SIZE / 2.0));
    }

    #[test]
    fn every_index_points_at_a_vertex() {
        let count = SIDE * SIDE + 4 * QUADS;
        assert!(indices().iter().all(|&i| i < count));
        assert_eq!(indices().len(), INDICES as usize);
        assert_eq!(rim().count() as u32, 4 * QUADS);
    }
}
