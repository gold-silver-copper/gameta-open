//! Terrain in nested rings of chunks: fine near the camera, coarser with
//! each ring out to the horizon, 32 x 32 quads each. Chunks are built on
//! worker threads from the one height function; the renderer uploads what
//! comes back.

use crate::sets::land::world::{Terrain, Tree};
use glam::{Vec2, Vec3};
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// Quads along a chunk's side.
pub const N: usize = 32;
/// Rings of detail.
pub const LEVELS: u8 = 9;
/// The finest chunk's side, metres (2 m between vertices).
pub const BASE: f32 = 64.0;
/// Chunks at these levels and finer carry their forests.
pub const TREE_LEVELS: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub level: u8,
    pub i: i32,
    pub j: i32,
}

impl Key {
    pub fn size(&self) -> f32 {
        BASE * (1u32 << self.level) as f32
    }

    pub fn origin(&self) -> Vec2 {
        Vec2::new(self.i as f32, self.j as f32) * self.size()
    }

    /// How far `cam` is from the chunk's square of ground (0 over it):
    /// the nearest are sent to the GPU first.
    pub fn distance(&self, cam: Vec2) -> f32 {
        let o = self.origin();
        (cam - cam.clamp(o, o + Vec2::splat(self.size()))).length()
    }

    fn overlaps(&self, o: &Key) -> bool {
        let (a0, a1) = (self.origin(), self.origin() + Vec2::splat(self.size()));
        let (b0, b1) = (o.origin(), o.origin() + Vec2::splat(o.size()));
        a0.x < b1.x && b0.x < a1.x && a0.y < b1.y && b0.y < a1.y
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub snow: f32,
    pub ice: f32,
    pub scree: f32,
    /// How thick the forest stands (drawn as a tint where trees are not).
    pub forest: f32,
    pub powder: f32,
}

pub struct Built {
    pub key: Key,
    pub vertices: Vec<Vertex>,
    pub trees: Vec<Tree>,
    pub min: Vec3,
    pub max: Vec3,
}

/// A built chunk fills a slot of the renderer's with its vertices.
impl gpu::Slotted for Built {
    type Key = Key;
    type Vertex = Vertex;
    fn key(&self) -> Key {
        self.key
    }
    fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
}

/// Vertices in the grid plus one skirt row per edge.
pub const GRID: usize = (N + 1) * (N + 1);
pub const VERTS: usize = GRID + 4 * (N + 1);

/// The index list every chunk shares.
pub fn indices() -> Vec<u32> {
    let mut idx = Vec::with_capacity(N * N * 6 + 4 * N * 6);
    let v = |x: usize, z: usize| (z * (N + 1) + x) as u32;
    for z in 0..N {
        for x in 0..N {
            let (a, b, c, d) = (v(x, z), v(x + 1, z), v(x, z + 1), v(x + 1, z + 1));
            // alternate the diagonal for a less regular look
            if (x + z) % 2 == 0 {
                idx.extend_from_slice(&[a, c, b, b, c, d]);
            } else {
                idx.extend_from_slice(&[a, c, d, a, d, b]);
            }
        }
    }
    // skirts: edge vertex k of side s is at GRID + s*(N+1) + k
    let edges: [Box<dyn Fn(usize) -> u32>; 4] = [
        Box::new(move |k| v(k, 0)),
        Box::new(move |k| v(N, k)),
        Box::new(move |k| v(N - k, N)),
        Box::new(move |k| v(0, N - k)),
    ];
    for (s, edge) in edges.iter().enumerate() {
        for k in 0..N {
            let top0 = edge(k);
            let top1 = edge(k + 1);
            let low0 = (GRID + s * (N + 1) + k) as u32;
            let low1 = low0 + 1;
            idx.extend_from_slice(&[top0, low0, top1, top1, low0, low1]);
        }
    }
    idx
}

pub fn build(t: &Terrain, key: Key) -> Built {
    let size = key.size();
    let step = size / N as f32;
    let o = key.origin();
    let w = N + 3;
    // the raw ground: under the sea it dips below the ice, which covers it
    let mut samples = Vec::with_capacity(w * w);
    for z in 0..w {
        for x in 0..w {
            let px = o.x + (x as f32 - 1.0) * step;
            let pz = o.y + (z as f32 - 1.0) * step;
            samples.push(t.sample(px, pz));
        }
    }
    let at = |x: usize, z: usize| samples.get(z * w + x).map_or(0.0, |s| s.h);
    let mut vertices = Vec::with_capacity(VERTS);
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for z in 0..=N {
        for x in 0..=N {
            let (gx, gz) = (x + 1, z + 1);
            let y = at(gx, gz);
            let nx = at(gx - 1, gz) - at(gx + 1, gz);
            let nz = at(gx, gz - 1) - at(gx, gz + 1);
            let normal = Vec3::new(nx, 2.0 * step, nz).normalize_or(Vec3::Y);
            let px = o.x + x as f32 * step;
            let pz = o.y + z as f32 * step;
            let Some(sample) = samples.get(gz * w + gx) else {
                continue;
            };
            let s = t.surface_of(px, pz, sample, normal);
            let pos = Vec3::new(px, y, pz);
            min = min.min(pos);
            max = max.max(pos);
            vertices.push(Vertex {
                pos: pos.to_array(),
                normal: normal.to_array(),
                snow: s.snow,
                ice: s.ice,
                scree: s.scree,
                forest: t.growth(px, pz, sample, normal).forest,
                powder: s.powder,
            });
        }
    }
    let skirt = (step * 3.0).max(6.0);
    let grid_at = |x: usize, z: usize, vs: &Vec<Vertex>| vs.get(z * (N + 1) + x).copied();
    let sides: [fn(usize) -> (usize, usize); 4] =
        [|k| (k, 0), |k| (N, k), |k| (N - k, N), |k| (0, N - k)];
    for side in sides {
        for k in 0..=N {
            let (x, z) = side(k);
            if let Some(mut v) = grid_at(x, z, &vertices) {
                v.pos[1] -= skirt;
                vertices.push(v);
            }
        }
    }
    min.y -= skirt;
    let mut trees = Vec::new();
    if key.level <= TREE_LEVELS {
        t.trees_in(o, o + Vec2::splat(size), &mut trees);
    }
    Built {
        key,
        vertices,
        trees,
        min,
        max,
    }
}

/// The chunks to draw around `cam`: each ring an 8 x 8 grid of its level
/// minus the 4 x 4 hole the finer ring fills.
pub fn wanted(cam: Vec2) -> Vec<Key> {
    let mut out = Vec::with_capacity(64 + 48 * LEVELS as usize);
    for level in 0..LEVELS {
        let size = BASE * (1u32 << level) as f32;
        let g = |s: f32| 2 * (cam / (2.0 * s)).round().as_ivec2();
        let c = g(size);
        let hole = if level == 0 {
            None
        } else {
            let fine = g(size * 0.5);
            Some(fine / 2)
        };
        for j in c.y - 4..c.y + 4 {
            for i in c.x - 4..c.x + 4 {
                if let Some(hc) = hole
                    && i >= hc.x - 2
                    && i < hc.x + 2
                    && j >= hc.y - 2
                    && j < hc.y + 2
                {
                    continue;
                }
                out.push(Key { level, i, j });
            }
        }
    }
    out
}

/// Builds chunks on worker threads.
pub struct Builder {
    jobs: Sender<Key>,
    done: Receiver<Built>,
    pending: HashSet<Key>,
    _workers: Vec<std::thread::JoinHandle<()>>,
}

impl Builder {
    pub fn new(terrain: Terrain, threads: usize) -> Builder {
        let (jobs, rx) = channel::<Key>();
        let rx = Arc::new(Mutex::new(rx));
        let (tx, done) = channel::<Built>();
        let workers = (0..threads.max(1))
            .map(|_| {
                let rx = rx.clone();
                let tx = tx.clone();
                std::thread::spawn(move || {
                    loop {
                        let key = match rx.lock() {
                            Ok(r) => r.recv(),
                            Err(_) => return,
                        };
                        let Ok(key) = key else { return };
                        if tx.send(build(&terrain, key)).is_err() {
                            return;
                        }
                    }
                })
            })
            .collect();
        Builder {
            jobs,
            done,
            pending: HashSet::new(),
            _workers: workers,
        }
    }

    /// Asks for every chunk in `want` that is not `had` (drawn or on its
    /// way to the GPU) or on the way here.
    pub fn request(&mut self, want: &[Key], had: impl Fn(Key) -> bool) {
        for k in want {
            if !had(*k) && !self.pending.contains(k) && self.jobs.send(*k).is_ok() {
                self.pending.insert(*k);
            }
        }
    }

    /// Chunks finished since the last call.
    pub fn finished(&mut self) -> Vec<Built> {
        let mut out = Vec::new();
        while let Ok(b) = self.done.try_recv() {
            self.pending.remove(&b.key);
            out.push(b);
        }
        out
    }
}

/// Which chunks to keep, drawn or on their way to the GPU: the wanted
/// ones, and old ones still covering ground whose wanted chunks are not
/// drawn yet, so that no ground is left undrawn while it fills.
pub fn keep(want: &[Key], drawn: &HashSet<Key>) -> impl Fn(Key) -> bool + use<> {
    let wanted: HashSet<Key> = want.iter().copied().collect();
    let missing: Vec<Key> = want
        .iter()
        .filter(|k| !drawn.contains(k))
        .copied()
        .collect();
    move |k| wanted.contains(&k) || missing.iter().any(|m| m.overlaps(&k))
}
