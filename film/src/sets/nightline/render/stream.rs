//! The world drawn as the car goes. The tiles' ground and what stands on
//! it are built in cells of `CELL` metres on worker threads as the car
//! comes near, sent to the GPU a slice a frame (`gpu::Uploads`), and freed
//! when it has left them behind. Further out each tile is drawn as its far
//! version (`far.rs`): the ground's shape with the lamps' pools on it,
//! the tall blocks with their windows, the lamps as points of light; and
//! the mountain ranges as dark land against the sky out to the horizon.
//! What is near and what is far never overlap: a cell is drawn in full
//! while its middle is nearer the eye than the cut, and its part of the
//! far version only once it is further (or while it is not built in full:
//! a tile the map has not made, a cell still on its way).

use super::far;
use super::mesh::{self, FarVertex, Mesh, SQUARE, Vertex};
use crate::sets::nightline::city::{City, EXTENT};
use crate::sets::nightline::map::{self, Key, Kind, Map, SIDE, Tile};
use glam::{DVec2, Mat4, Vec2, Vec3};
use gpu::wgpu;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};

/// A cell's side: what is built and freed as one.
pub const CELL: f64 = 2.0 * SQUARE;
/// Cells along a tile's side.
pub const CELLS: usize = (SIDE / CELL) as usize;
/// Cells whose middle is this near the car are built in full; they are
/// freed beyond `DROP`.
pub const LOAD: f64 = 1150.0;
const DROP: f64 = 1350.0;
/// A tile's water, decks and railway are kept sorted for its cells within
/// this of the car (made again for a cell further off when it is wanted).
const STORE: f64 = LOAD + 400.0;
/// How many tiles out (counted in tiles, the car's own being 0) a city
/// tile is drawn far with its blocks; with its tallest blocks and its
/// lamps; and a mountain tile is drawn as land against the sky.
const RING_BLOCKS: i32 = 1;
const RING_LIGHTS: i32 = 3;
const RING_RANGE: i32 = 6;
/// A far city's lower blocks (`Level::Blocks` has them) are drawn only
/// in its cells this near the eye; further, as where `Level::Lights`
/// is drawn, only the tallest stand out (the lower are a few pixels high,
/// mostly behind the rest, and most of a tile's triangles).
const DETAIL: f64 = SIDE;
/// Bytes sent to the GPU a frame, at most (the cells' and far versions'
/// meshes arrive over a few frames rather than in one long one).
const BUDGET: usize = 1 << 20;
/// Threads that build.
const WORKERS: usize = 2;

/// The tiles the drawing has: those the map has made (shared with it),
/// and, for a far version of one it has not, made here (a tile is a pure
/// function of the seed and its key) and let go once drawn.
pub struct Tiles {
    seed: u32,
    made: Mutex<BTreeMap<Key, Arc<Tile>>>,
}

impl Tiles {
    /// The tile at `key`: the map's if it has made it, else, with `make`,
    /// made now.
    fn get(&self, key: Key, make: bool) -> Option<Arc<Tile>> {
        let made = self.made.lock().ok()?.get(&key).cloned();
        match made {
            Some(t) => Some(t),
            None if make => Some(Arc::new(Tile::generate(self.seed, key))),
            None => None,
        }
    }
}

/// Where the middle of cell `c` of tile `key` is in the world.
pub fn cell_middle(key: Key, c: [usize; 2]) -> DVec2 {
    key.origin() - DVec2::splat(EXTENT) + DVec2::new(c[0] as f64 + 0.5, c[1] as f64 + 0.5) * CELL
}

/// The cell a tile-local point is in.
pub fn cell_of(local: DVec2) -> [usize; 2] {
    let c = ((local + EXTENT) / CELL).floor();
    let clamp = |v: f64| (v.max(0.0) as usize).min(CELLS - 1);
    [clamp(c.x), clamp(c.y)]
}

/// How many tiles apart two keys are, the most of either way.
fn ring(a: Key, b: Key) -> i32 {
    (a.i - b.i).abs().max((a.j - b.j).abs())
}

/// How much of a tile a far version shows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Level {
    /// The ground's shape and its pools of light, the blocks, the lamps.
    Blocks,
    /// The ground, the tallest blocks, the lamps.
    Lights,
    /// A mountain tile: its land, and the lamps of its roads.
    Range,
}

/// Something built to be drawn: one cell in full, or a tile's far version.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum What {
    Cell(Key, [usize; 2]),
    Far(Key, Level),
}

impl What {
    /// Where it is (the middle, on the ground), to rank it by.
    fn at(self) -> DVec2 {
        match self {
            What::Cell(key, c) => cell_middle(key, c),
            What::Far(key, _) => key.origin(),
        }
    }
}

/// A built mesh, in the world's coordinates (a cell's vertices are
/// [`Vertex`]es, a far version's the smaller [`FarVertex`]es), the ball
/// round it, and, for a far version, its cells' parts in order.
pub struct Built {
    what: What,
    vertices: Vec<u8>,
    indices: Vec<u32>,
    ball: (Vec3, f32),
    cells: Vec<FarCell>,
}

impl Built {
    fn empty(what: What) -> Built {
        Built {
            what,
            vertices: Vec::new(),
            indices: Vec::new(),
            ball: (Vec3::ZERO, 0.0),
            cells: Vec::new(),
        }
    }
}

/// The ball round a mesh's vertices: its middle and radius.
fn ball(m: &Mesh) -> (Vec3, f32) {
    ball_of(&m.vertices)
}

/// The ball round some vertices: its middle and radius.
fn ball_of(vertices: &[Vertex]) -> (Vec3, f32) {
    let (lo, hi) = vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| {
        let p = Vec3::from(v.pos);
        (lo.min(p), hi.max(p))
    });
    ((lo + hi) * 0.5, (hi - lo).length() * 0.5)
}

impl gpu::Upload for Built {
    fn parts(&self) -> impl Iterator<Item = (wgpu::BufferUsages, &[u8])> {
        [
            (wgpu::BufferUsages::VERTEX, self.vertices.as_slice()),
            (
                wgpu::BufferUsages::INDEX,
                bytemuck::cast_slice::<u32, u8>(&self.indices),
            ),
        ]
        .into_iter()
    }
}

/// A part of a far version's cell: which cell, its indices, the ball
/// round it, and whether it is the detail drawn only within
/// `DETAIL` of the eye (a city's lower blocks; the rest of the cell, its
/// ground, lamps and tallest blocks, is drawn however far it is).
#[derive(Clone, Debug)]
struct FarCell {
    cell: [usize; 2],
    indices: std::ops::Range<u32>,
    ball: (Vec3, f32),
    detail: bool,
}

/// A built mesh on the GPU.
struct Drawn {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// The ball round it.
    centre: Vec3,
    radius: f32,
    count: u32,
    /// A far version's cells' parts.
    cells: Vec<FarCell>,
    /// Bytes it takes on the GPU.
    bytes: u64,
}

/// A tile's water, decks and railway (and its mountain's road, rails,
/// tunnel and forest), sorted into its cells, while the car is near the
/// tile (they are made for the whole tile at once); each cell's part is
/// taken out as the cell is built.
type Scenery = Arc<Mutex<Sorted>>;

#[derive(Default)]
struct Sorted {
    cells: Vec<Option<Mesh>>,
    /// The squares (64 m) whose ground the mountain draws itself (along
    /// its road); the rest of a mountain tile's ground is drawn as the
    /// city's is, from the same land.
    mountain: Vec<bool>,
}

struct Queue {
    jobs: Vec<What>,
    car: DVec2,
    quit: bool,
    /// What the drawing has let go of, to be freed by a worker (a tile's
    /// scenery or a whole tile is hundreds of megabytes: freeing it on the
    /// frame's thread would be a hitch).
    trash: Vec<Box<dyn Send>>,
}

struct Shared {
    tiles: Tiles,
    queue: Mutex<Queue>,
    wake: Condvar,
    scenery: Mutex<HashMap<Key, Scenery>>,
}

/// The streamed world: what is asked for, being built, being sent, and on
/// the GPU.
pub struct Stream {
    shared: Arc<Shared>,
    workers: Vec<std::thread::JoinHandle<()>>,
    done: mpsc::Receiver<Built>,
    uploads: gpu::Uploads<Built>,
    near: HashMap<What, Drawn>,
    far: HashMap<What, Drawn>,
    /// Asked for and not yet on the GPU.
    asked: HashSet<What>,
    /// What is wanted now, from where the car was when it was last worked out.
    wanted: HashSet<What>,
    kinds: HashMap<Key, Kind>,
    from: Option<DVec2>,
    /// The map's version its tiles were last taken at.
    version: Option<u64>,
    worst: [f32; 4],
}

impl Stream {
    /// The world of `seed`, nothing of it built yet.
    pub fn new(seed: u32) -> Stream {
        let shared = Arc::new(Shared {
            tiles: Tiles {
                seed,
                made: Mutex::new(BTreeMap::new()),
            },
            queue: Mutex::new(Queue {
                jobs: Vec::new(),
                car: DVec2::ZERO,
                quit: false,
                trash: Vec::new(),
            }),
            wake: Condvar::new(),
            scenery: Mutex::new(HashMap::new()),
        });
        let (send, done) = mpsc::channel();
        let workers = (0..WORKERS)
            .filter_map(|i| {
                let (shared, send) = (shared.clone(), send.clone());
                std::thread::Builder::new()
                    .name(format!("nightline build {i}"))
                    .spawn(move || work(&shared, &send))
                    .ok()
            })
            .collect();
        Stream {
            shared,
            workers,
            done,
            uploads: gpu::Uploads::new(),
            near: HashMap::new(),
            far: HashMap::new(),
            asked: HashSet::new(),
            wanted: HashSet::new(),
            kinds: HashMap::new(),
            from: None,
            version: None,
            worst: [0.0; 4],
        }
    }

    /// Hands `things` to the workers to free.
    fn throw(&self, things: impl Iterator<Item = Box<dyn Send>>) {
        if let Ok(mut q) = self.shared.queue.lock() {
            q.trash.extend(things);
        }
        self.shared.wake.notify_one();
    }

    /// The tiles the map has made (in place of those it had, when it has
    /// made or let go of one since): their cells are built in full as the
    /// car comes near.
    pub fn offer(&mut self, map: &Map) {
        if self.version == Some(map.version()) {
            return;
        }
        let clock = std::time::Instant::now();
        self.take(map);
        self.worst[3] = self.worst[3].max(clock.elapsed().as_secs_f32() * 1000.0);
    }

    fn take(&mut self, map: &Map) {
        self.version = Some(map.version());
        let old = match self.shared.tiles.made.lock() {
            Ok(mut made) => std::mem::replace(
                &mut *made,
                map.tiles().map(|t| (t.key, t.clone())).collect(),
            ),
            Err(_) => BTreeMap::new(),
        };
        self.throw(old.into_values().map(|t| Box::new(t) as Box<dyn Send>));
        // What is wanted is worked out anew.
        self.from = None;
    }

    /// Works out what is wanted with the car at `car`, asks for what is
    /// missing and lets go of what is left behind.
    fn want(&mut self, car: DVec2) {
        let tiles = self.shared.tiles.made.lock().map_or_else(
            |_| HashSet::new(),
            |m| m.keys().copied().collect::<HashSet<Key>>(),
        );
        let seed = self.shared.tiles.seed;
        let kinds = &mut self.kinds;
        let wanted = wanted(
            car,
            |k| tiles.contains(&k),
            |k| *kinds.entry(k).or_insert_with(|| map::kind(seed, k)),
        );
        // (The kinds of tiles beyond those a far version is kept for are let go.)
        let here = Key::of(car);
        self.kinds.retain(|k, _| ring(*k, here) <= RING_RANGE + 1);
        let keep = |w: &What| kept(*w, car);
        self.near.retain(|w, _| keep(w));
        self.far.retain(|w, _| keep(w));
        self.uploads.retain(|b| keep(&b.what));
        self.asked.retain(|w| keep(w));
        let new: Vec<What> = wanted
            .iter()
            .filter(|w| {
                !self.asked.contains(w) && !self.near.contains_key(w) && !self.far.contains_key(w)
            })
            .copied()
            .collect();
        self.asked.extend(&new);
        if let Ok(mut q) = self.shared.queue.lock() {
            q.jobs.retain(|w| keep(w));
            q.jobs.extend(new);
            q.car = car;
        }
        self.shared.wake.notify_all();
        // A tile's scenery is kept only while some of its cells are wanted.
        let near_tiles: HashSet<Key> = wanted
            .iter()
            .chain(&self.asked)
            .filter_map(|w| match w {
                What::Cell(key, _) => Some(*key),
                What::Far(..) => None,
            })
            .collect();
        let gone: Vec<Scenery> = match self.shared.scenery.lock() {
            Ok(mut s) => {
                let gone = s
                    .iter()
                    .filter(|(k, _)| !near_tiles.contains(k))
                    .map(|(k, _)| *k)
                    .collect::<Vec<_>>();
                gone.iter().filter_map(|k| s.remove(k)).collect()
            }
            Err(_) => Vec::new(),
        };
        self.throw(gone.into_iter().map(|g| Box::new(g) as Box<dyn Send>));
        self.wanted = wanted;
        self.uploads.rank(|b| b.what.at().distance(car) as f32);
    }

    /// Takes what the workers have built and sends a slice of it to the
    /// GPU; works out anew what is wanted once the car has gone a way.
    pub fn update(&mut self, gpu: &gpu::Gpu, car: DVec2) {
        let clock = std::time::Instant::now();
        let lap = |slot: usize, worst: &mut [f32; 4]| {
            let ms = clock.elapsed().as_secs_f32() * 1000.0;
            if let Some(w) = worst.get_mut(slot) {
                *w = w.max(ms);
            }
        };
        if self.from.is_none_or(|f| f.distance(car) > 16.0) {
            self.want(car);
            self.from = Some(car);
        }
        lap(0, &mut self.worst);
        self.receive(gpu, car);
        lap(1, &mut self.worst);
        self.send(gpu, BUDGET);
        lap(2, &mut self.worst);
    }

    fn receive(&mut self, gpu: &gpu::Gpu, car: DVec2) {
        while let Ok(built) = self.done.try_recv() {
            if self.wanted.contains(&built.what) || self.asked.contains(&built.what) {
                let rank = built.what.at().distance(car) as f32;
                self.uploads.push(&gpu.device, rank, built);
            }
        }
    }

    fn send(&mut self, gpu: &gpu::Gpu, budget: usize) {
        for (built, buffers) in self.uploads.drain(&gpu.queue, budget) {
            self.asked.remove(&built.what);
            let mut buffers = buffers.into_iter();
            let (Some(Some(vertices)), Some(Some(indices))) = (buffers.next(), buffers.next())
            else {
                continue;
            };
            let drawn = Drawn {
                bytes: vertices.size() + indices.size(),
                vertices,
                indices,
                centre: built.ball.0,
                radius: built.ball.1,
                count: built.indices.len() as u32,
                cells: built.cells,
            };
            match built.what {
                What::Cell(..) => self.near.insert(built.what, drawn),
                What::Far(..) => self.far.insert(built.what, drawn),
            };
        }
    }

    /// Waits (at most `most`) until everything wanted near `car` is on
    /// the GPU, with the far versions of the tiles round it: for the
    /// start, which is drawn whole from its first frame.
    pub fn settle(&mut self, gpu: &gpu::Gpu, car: DVec2, most: std::time::Duration) {
        let began = std::time::Instant::now();
        self.want(car);
        self.from = Some(car);
        let here = Key::of(car);
        let waiting = |s: &Stream| {
            s.asked.iter().any(|w| match *w {
                What::Cell(..) => true,
                What::Far(key, _) => ring(key, here) <= RING_BLOCKS,
            })
        };
        while waiting(self) && began.elapsed() < most {
            if let Ok(built) = self.done.recv_timeout(std::time::Duration::from_millis(50)) {
                let rank = built.what.at().distance(car) as f32;
                self.uploads.push(&gpu.device, rank, built);
            }
            self.receive(gpu, car);
            self.send(gpu, usize::MAX);
        }
    }

    /// Draws the cells in full whose middles are within `cut` of the eye
    /// (and whose ball is in its view's cone), nearest first; then, with
    /// `far`, the far versions' parts beyond `cut`. The pass has the scene's
    /// pipeline, its frame and the world's place (instance 0) set. Returns
    /// the triangles drawn.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        at: Vec3,
        (fwd, sin, cos): (Vec3, f32, f32),
        cut: f32,
        far: Option<&wgpu::RenderPipeline>,
    ) -> u32 {
        let eye = Vec2::new(at.x, at.z);
        let in_view = |(centre, radius): (Vec3, f32)| {
            let to = centre - at;
            let ahead = to.dot(fwd);
            let off = (to - fwd * ahead).length();
            off * cos - ahead * sin <= radius
        };
        let mut near: Vec<(f32, &Drawn)> = self
            .near
            .iter()
            .filter_map(|(w, d)| {
                let What::Cell(key, c) = *w else { return None };
                let middle = cell_middle(key, c).as_vec2();
                (middle.distance(eye) < cut && in_view((d.centre, d.radius)))
                    .then_some((d.centre.distance(at) - d.radius, d))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut triangles = 0;
        for (_, d) in near {
            pass.set_vertex_buffer(0, d.vertices.slice(..));
            pass.set_index_buffer(d.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..d.count, 0, 0..1);
            triangles += d.count / 3;
        }
        let Some(pipeline) = far else {
            return triangles;
        };
        pass.set_pipeline(pipeline);
        let mut far: Vec<(f32, Key, &Drawn)> = self
            .far
            .iter()
            .filter(|(w, d)| self.shown(**w) && in_view((d.centre, d.radius)))
            .filter_map(|(w, d)| match *w {
                What::Far(key, _) => Some((d.centre.distance(at) - d.radius, key, d)),
                What::Cell(..) => None,
            })
            .collect();
        far.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, key, d) in far {
            pass.set_vertex_buffer(0, d.vertices.slice(..));
            pass.set_index_buffer(d.indices.slice(..), wgpu::IndexFormat::Uint32);
            // (A far light is drawn as a square round its vertex, a metre or,
            // further off, a pixel or so wide: its ball is that much larger.)
            let shown = |part: &FarCell| {
                let (centre, radius) = part.ball;
                let dist = cell_middle(key, part.cell).as_vec2().distance(eye);
                (dist >= cut || !self.near.contains_key(&What::Cell(key, part.cell)))
                    && (!part.detail || dist < DETAIL as f32)
                    && in_view((centre, radius + 1.0 + centre.distance(at) * far::PIXEL))
            };
            for r in runs(&d.cells, shown) {
                triangles += r.len() as u32 / 3;
                pass.draw_indexed(r, 0, 0..1);
            }
        }
        triangles
    }

    /// Whether a far version is the one drawn of its tile (a tile's
    /// version with its blocks, once there, in place of the one without).
    fn shown(&self, w: What) -> bool {
        match w {
            What::Far(key, Level::Lights) => !self.far.contains_key(&What::Far(key, Level::Blocks)),
            _ => true,
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        if let Ok(mut q) = self.shared.queue.lock() {
            q.quit = true;
            q.jobs.clear();
        }
        self.shared.wake.notify_all();
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

/// A worker: takes the job nearest the car, builds it, sends it back;
/// until told to stop.
fn work(shared: &Shared, send: &mpsc::Sender<Built>) {
    loop {
        let job = {
            let Ok(mut q) = shared.queue.lock() else {
                return;
            };
            loop {
                if q.quit {
                    return;
                }
                if !q.trash.is_empty() {
                    let trash = std::mem::take(&mut q.trash);
                    drop(q);
                    drop(trash);
                    q = match shared.queue.lock() {
                        Ok(q) => q,
                        Err(_) => return,
                    };
                    continue;
                }
                let car = q.car;
                // The nearest first; a far version after the cells near it.
                let best = q
                    .jobs
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        let rank = |w: &What| {
                            let d = w.at().distance(car);
                            match w {
                                What::Cell(..) => d,
                                What::Far(..) => d + 1500.0,
                            }
                        };
                        rank(a).total_cmp(&rank(b))
                    })
                    .map(|(i, _)| i);
                if let Some(i) = best {
                    break q.jobs.swap_remove(i);
                }
                q = match shared.wake.wait(q) {
                    Ok(q) => q,
                    Err(_) => return,
                };
            }
        };
        let built = match job {
            What::Cell(key, c) => cell(shared, key, c),
            What::Far(key, level) => far::build(shared.tiles.get(key, true), level),
        };
        let built = built.unwrap_or_else(|| Built::empty(job));
        if send.send(Built { what: job, ..built }).is_err() {
            return;
        }
    }
}

/// What is wanted with the car at `car`: the cells within `LOAD` of the
/// tiles `made` says are made, and the far versions out to the horizon.
fn wanted(
    car: DVec2,
    made: impl Fn(Key) -> bool,
    mut kind: impl FnMut(Key) -> Kind,
) -> HashSet<What> {
    let mut wanted = HashSet::new();
    let here = Key::of(car);
    let reach = (LOAD / SIDE).ceil() as i32 + 1;
    for i in -reach..=reach {
        for j in -reach..=reach {
            let key = here.step(i, j);
            if !made(key) {
                continue;
            }
            for cz in 0..CELLS {
                for cx in 0..CELLS {
                    if cell_middle(key, [cx, cz]).distance(car) < LOAD {
                        wanted.insert(What::Cell(key, [cx, cz]));
                    }
                }
            }
        }
    }
    for i in -RING_RANGE..=RING_RANGE {
        for j in -RING_RANGE..=RING_RANGE {
            let key = here.step(i, j);
            let r = ring(key, here);
            let level = match kind(key) {
                Kind::Mountain => Level::Range,
                Kind::City if r <= RING_BLOCKS => Level::Blocks,
                Kind::City if r <= RING_LIGHTS => Level::Lights,
                Kind::City => continue,
            };
            wanted.insert(What::Far(key, level));
        }
    }
    wanted
}

/// The runs of a far version's cells' `parts` to draw, each one draw:
/// those `shown` says (beyond the cut or not built in full, near enough
/// for their detail, and in view).
fn runs(parts: &[FarCell], mut shown: impl FnMut(&FarCell) -> bool) -> Vec<std::ops::Range<u32>> {
    let mut runs: Vec<std::ops::Range<u32>> = Vec::new();
    for part in parts {
        if part.indices.is_empty() || !shown(part) {
            continue;
        }
        match runs.last_mut() {
            Some(r) if r.end == part.indices.start => r.end = part.indices.end,
            _ => runs.push(part.indices.clone()),
        }
    }
    runs
}

/// Whether what was built is kept with the car at `car`: a cell until it
/// is `DROP` away, a far version until two rings beyond where it is wanted.
fn kept(w: What, car: DVec2) -> bool {
    match w {
        What::Cell(key, c) => cell_middle(key, c).distance(car) < DROP,
        What::Far(key, level) => {
            ring(key, Key::of(car))
                <= 1 + match level {
                    Level::Blocks => RING_BLOCKS,
                    Level::Lights => RING_LIGHTS,
                    Level::Range => RING_RANGE,
                }
        }
    }
}

/// A far version's cells, put one after another, then their `detail`
/// (drawn only within `DETAIL` of the eye) one after another, so that
/// each set's neighbouring cells are drawn in one; moved into the world.
pub fn gather(key: Key, cells: Vec<Mesh>, detail: Vec<Mesh>, level: Level) -> Built {
    let mut all = Mesh::default();
    let mut parts = Vec::new();
    let to = moved_to(key);
    let both = cells.iter().map(|m| (m, false)).enumerate();
    let both = both.chain(detail.iter().map(|m| (m, true)).enumerate());
    for (i, (m, detail)) in both {
        if m.indices.is_empty() {
            continue;
        }
        let (first, start) = (all.vertices.len(), all.indices.len() as u32);
        all.add(m, to);
        parts.push(FarCell {
            cell: [i % CELLS, i / CELLS],
            indices: start..all.indices.len() as u32,
            ball: ball_of(all.vertices.get(first..).unwrap_or_default()),
            detail,
        });
    }
    let small: Vec<FarVertex> = all.vertices.iter().map(FarVertex::from).collect();
    Built {
        what: What::Far(key, level),
        ball: ball(&all),
        vertices: bytemuck::cast_slice(&small).to_vec(),
        indices: all.indices,
        cells: parts,
    }
}

/// From a tile's own coordinates to the world's.
fn moved_to(key: Key) -> Mat4 {
    let o = key.origin().as_vec2();
    Mat4::from_translation(Vec3::new(o.x, 0.0, o.y))
}

/// One cell in full: its ground, square by square, and what stands on it.
fn cell(shared: &Shared, key: Key, c: [usize; 2]) -> Option<Built> {
    let tile = shared.tiles.get(key, false)?;
    let city = &tile.city;
    let store = {
        let mut s = shared.scenery.lock().ok()?;
        s.entry(key).or_default().clone()
    };
    // The cell's part of the store, taken out of it (so the store shrinks
    // as the tile's cells are built); made anew if it was taken before (a
    // cell built again after it was freed).
    // Only the parts of cells within `STORE` of the car are kept: those
    // further are made again if the car comes near them.
    let car = shared.queue.lock().map_or(DVec2::ZERO, |q| q.car);
    let (works, mountain) = {
        let mut sorted = store.lock().ok()?;
        let i = c[1] * CELLS + c[0];
        if sorted.cells.get(i).is_none_or(Option::is_none) {
            *sorted = sort(city);
        }
        let works = sorted.cells.get_mut(i).and_then(Option::take);
        for (k, slot) in sorted.cells.iter_mut().enumerate() {
            if cell_middle(key, [k % CELLS, k / CELLS]).distance(car) > STORE {
                *slot = None;
            }
        }
        (works, sorted.mountain.clone())
    };
    let to = moved_to(key);
    let mut m = Mesh::default();
    let per = (CELL / SQUARE) as usize;
    for dz in 0..per {
        for dx in 0..per {
            let (sx, sz) = (c[0] * per + dx, c[1] * per + dz);
            if mountain.get(sz * mesh::SQUARES + sx) != Some(&true) {
                m.add(&mesh::ground(city, sx, sz), to);
            }
        }
    }
    if let Some(on) = &works {
        m.add(on, to);
    }
    // The buildings and lamps standing in the cell (each in the one cell
    // its middle or foot is in), made here: they are most of a tile's
    // scenery, and need not be kept between cells.
    let mut standing = Mesh::default();
    mesh::standing(city, |p| cell_of(p) == c, &mut standing);
    m.add(&standing, to);
    Some(Built {
        what: What::Cell(key, c),
        ball: ball(&m),
        vertices: bytemuck::cast_slice(&m.vertices).to_vec(),
        indices: m.indices,
        cells: Vec::new(),
    })
}

/// The square (64 m, of the tile) whose ground a mountain's square of land
/// draws: the one its first triangle is in (each such square's mesh
/// begins with its ground, `mountain/mesh.rs`); only those inside the
/// tile (the tile's neighbours draw their own).
fn square_of(m: &Mesh) -> Option<[usize; 2]> {
    let mut first = Vec3::ZERO;
    for i in m.indices.iter().take(3) {
        first += Vec3::from(m.vertices.get(*i as usize)?.pos) / 3.0;
    }
    if m.indices.len() < 3 {
        return None;
    }
    let s = ((DVec2::new(f64::from(first.x), f64::from(first.z)) + EXTENT) / SQUARE).floor();
    let n = mesh::SQUARES as f64;
    ((0.0..n).contains(&s.x) && (0.0..n).contains(&s.y)).then_some([s.x as usize, s.y as usize])
}

/// A tile's water, decks and railway (and its mountain's road, rails,
/// tunnel and forest), sorted into its cells.
fn sort(city: &City) -> Sorted {
    let mut cells: Vec<Mesh> = (0..CELLS * CELLS).map(|_| Mesh::default()).collect();
    let mut mountain = vec![false; mesh::SQUARES * mesh::SQUARES];
    let mut works = Mesh::default();
    mesh::works(city, &mut works);
    // (Every such mesh is made of quads: four vertices each, in order.)
    for corners in works.vertices.as_chunks::<4>().0 {
        let [x, _, z] = corners[0].pos;
        let p = DVec2::new(f64::from(x), f64::from(z));
        let [cx, cz] = cell_of(p);
        if let Some(m) = cells.get_mut(cz * CELLS + cx) {
            m.quad(*corners);
        }
    }
    // The mountain's squares, each in the cell its middle is in (only
    // what lies inside the tile: the tile's neighbours draw their own).
    for square in crate::sets::nightline::mountain::mesh::squares(city) {
        // What has no ground of its own goes in the cell it stands in.
        let middle = match square_of(&square) {
            Some([sx, sz]) => {
                if let Some(slot) = mountain.get_mut(sz * mesh::SQUARES + sx) {
                    *slot = true;
                }
                DVec2::new(sx as f64 + 0.5, sz as f64 + 0.5) * SQUARE - EXTENT
            }
            None => {
                let (c, _) = ball(&square);
                DVec2::new(f64::from(c.x), f64::from(c.z))
            }
        };
        if middle.x.abs() >= EXTENT || middle.y.abs() >= EXTENT {
            continue;
        }
        let [cx, cz] = cell_of(middle);
        if let Some(m) = cells.get_mut(cz * CELLS + cx) {
            m.add(&square, Mat4::IDENTITY);
        }
    }
    Sorted {
        cells: cells.into_iter().map(Some).collect(),
        mountain,
    }
}

