//! The land: an endless country with relief, water, roads and the
//! places things stand, the same for a seed wherever and in whatever
//! order it is asked for. Pure code: no window, no GPU, callable from
//! any thread. `GENERATION.md` beside the game's README says how it is
//! derived and why things stand where they do.
//!
//! [`Land::height`] is the one height of what is built and walked on:
//! the mesh of a cell ([`Land::mesh`]) is that surface, the walker stands
//! on it, and every lot's floor and fall are read from it. Sites are
//! placed and levelled earlier, on the ground before anything is built
//! ([`Land::ground0`]): the pads are made from them.

mod cover;
mod hydro;
mod mesh;
mod relief;
mod roads;
mod settle;

mod works;

pub use cover::Cover;
pub use hydro::{Crag, Reach, Waters, Wet};
pub use mesh::CellMesh;
pub use relief::SEA;
pub use roads::{Road, SPAN};
pub use settle::{Group, Local, Place, Site, Want};
pub use works::{Surface, Works};

use glam::Vec2;
use seed::mix;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// A tile's side: one town at most, and the unit everything is kept by.
pub const TILE: f32 = 3072.0;
/// A cell's side: what the world raises at once (`world::CELL`).
pub const CELL: f32 = 64.0;
/// The mesh's lattice: the ground is flat triangles this far across.
pub const STEP: f32 = 2.0;
/// Water is never deeper than this: the walker wades, anywhere.
pub const WADE: f32 = 0.9;

pub type Tile = (i32, i32);

pub fn tile_of(p: Vec2) -> Tile {
    let t = (p / TILE).floor();
    (t.x as i32, t.y as i32)
}

pub fn tile_min(t: Tile) -> Vec2 {
    Vec2::new(t.0 as f32, t.1 as f32) * TILE
}

#[cfg(test)]
thread_local! {
    static ASKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Counts a question for what is worked out and kept (the tests read
/// [`asked_here`]: which thread works the land out).
pub(crate) fn asked() {
    #[cfg(test)]
    ASKED.with(|a| a.set(a.get() + 1));
}

/// How many times what is worked out and kept (the land's, the
/// country's) has been asked for on this thread.
#[cfg(test)]
pub fn asked_here() -> u64 {
    ASKED.with(std::cell::Cell::get)
}

/// What has been worked out, kept by what it was asked for. It forgets
/// everything when it holds `most` (and works it out again the same).
/// Each thing is worked out once: whoever asks while it is being worked
/// out waits for it. (No waiting goes round in a ring: each thing asks
/// only for things before it in the land's order of derivation.)
struct Kept<K, V> {
    map: Mutex<HashMap<K, Arc<OnceLock<Arc<V>>>>>,
    most: usize,
    /// (For the tests: how many things have been worked out.)
    #[cfg(test)]
    made: std::sync::atomic::AtomicUsize,
}

impl<K: Hash + Eq + Copy, V> Kept<K, V> {
    fn new(most: usize) -> Kept<K, V> {
        Kept {
            map: Mutex::new(HashMap::new()),
            most,
            #[cfg(test)]
            made: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    fn get(&self, key: K, make: impl FnOnce() -> V) -> Arc<V> {
        asked();
        let slot = {
            let mut map = self.map.lock().unwrap_or_else(PoisonError::into_inner);
            if map.len() >= self.most && !map.contains_key(&key) {
                map.clear();
            }
            map.entry(key).or_default().clone()
        };
        // Made outside the lock: making one thing asks for others.
        slot.get_or_init(|| {
            #[cfg(test)]
            self.made.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Arc::new(make())
        })
        .clone()
    }
}

/// What is at a point of the smooth ground.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub h: f32,
    /// The level of the water over it (-inf when dry).
    pub level: f32,
    pub surface: Surface,
    pub wet: Wet,
}

impl Sample {
    pub fn dry(&self) -> bool {
        self.level <= self.h
    }
}

/// What kind of water a point is under.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Water {
    Sea,
    Lake,
    /// A river, with how many lattice points drain through it (5 to 20).
    River(f32),
}

pub struct Land {
    pub seed: u64,
    waters: Kept<Tile, Waters>,
    towns: Kept<Tile, Option<Site>>,
    roads: Kept<(Tile, Tile), Option<Arc<Road>>>,
    placed: Kept<Tile, Vec<Group>>,
    locals: Kept<Tile, Local>,
    works: Kept<Tile, Works>,
}

impl Land {
    pub fn new(seed: u32) -> Land {
        Land {
            seed: mix(u64::from(seed), 0x1A4D),
            waters: Kept::new(96),
            towns: Kept::new(1024),
            roads: Kept::new(1024),
            placed: Kept::new(128),
            locals: Kept::new(128),
            works: Kept::new(48),
        }
    }

    /// The water of a tile.
    pub fn waters(&self, t: Tile) -> Arc<Waters> {
        self.waters.get(t, || Waters::new(self.seed, t))
    }

    /// The ground at `p` with its rivers cut in and nothing built (what
    /// towns, roads and sites are placed by): the height, the water's
    /// level over it (-inf when dry), and the water near.
    pub fn ground0(&self, p: Vec2) -> (f32, f32, Wet) {
        self.waters(tile_of(p)).ground0(p)
    }

    /// The town of a tile, if it has one.
    pub fn town(&self, t: Tile) -> Option<Site> {
        *self.towns.get(t, || settle::town(self, t))
    }

    /// The road between the towns of two tiles, if one runs.
    pub fn road(&self, a: Tile, b: Tile) -> Option<Arc<Road>> {
        let key = if a <= b { (a, b) } else { (b, a) };
        (*self.roads.get(key, || roads::between(self, key.0, key.1))).clone()
    }

    /// Every road with an end within `reach` tiles of `t`, in a fixed order.
    pub fn roads_about(&self, t: Tile, reach: i32) -> Vec<Arc<Road>> {
        let mut out = Vec::new();
        let within = |q: Tile| (q.0 - t.0).abs() <= reach && (q.1 - t.1).abs() <= reach;
        for j in t.1 - reach - 1..=t.1 + reach + 1 {
            for i in t.0 - reach - 1..=t.0 + reach + 1 {
                // Each pair once: from a tile to the four after it.
                for (di, dj) in [(1, 0), (-1, 1), (0, 1), (1, 1)] {
                    let (a, b) = ((i, j), (i + di, j + dj));
                    if within(a) || within(b) {
                        out.extend(self.road(a, b));
                    }
                }
            }
        }
        out
    }

    /// A tile's own placings (sites off the town roads with their lanes),
    /// placed in the tile alone: what [`Land::local`] keeps from.
    pub fn placed(&self, t: Tile) -> Arc<Vec<Group>> {
        self.placed.get(t, || settle::placed(self, t))
    }

    /// The sites whose middle is in a tile but its town (those on the
    /// roads and its own), and the lanes to them: what is kept of them
    /// clear of the tiles round.
    pub fn local(&self, t: Tile) -> Arc<Local> {
        self.locals.get(t, || settle::local(self, t))
    }

    /// Everything built that shapes ground in a tile.
    pub fn works(&self, t: Tile) -> Arc<Works> {
        self.works.get(t, || Works::new(self, t))
    }

    /// Every site whose middle is in tile `t`: its town, the villages,
    /// farms, bridges and shrines of the roads through it, and the rest.
    pub fn sites(&self, t: Tile) -> Vec<Site> {
        let mut out: Vec<Site> = self.town(t).into_iter().collect();
        out.extend(self.local(t).sites.iter());
        out
    }

    /// The smooth ground at `p`: on `crag`'s lifted top when one is given.
    pub fn sample(&self, p: Vec2, crag: Option<&Crag>) -> Sample {
        let t = tile_of(p);
        self.sample_in(&self.waters(t), &self.works(t), p, crag)
    }

    /// [`Land::sample`] with the tile of `p` in hand.
    fn sample_in(&self, waters: &Waters, works: &Works, p: Vec2, crag: Option<&Crag>) -> Sample {
        let wet = waters.scan(p);
        let mut h = hydro::natural(self.seed, p, &wet);
        if let Some(c) = crag {
            h = c.lift(p, h);
        }
        let (h, surface) = works.apply(p, h);
        let (h, level) = hydro::finish(hydro::banks(h, &wet), &wet);
        Sample {
            h,
            level,
            surface,
            wet,
        }
    }

    /// The ground's height at `(x, z)`: the surface of the mesh itself
    /// (the smooth ground on the 2 m lattice, read off the triangle
    /// under the point; on a crag, its lifted top).
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let p = Vec2::new(x, z);
        let q = (p / STEP).floor();
        let crag = self.crag((q + 0.5) * STEP);
        let at = |dx: f32, dz: f32| self.sample((q + Vec2::new(dx, dz)) * STEP, crag.as_ref()).h;
        let (u, v) = (x / STEP - q.x, z / STEP - q.y);
        let (h00, h11) = (at(0.0, 0.0), at(1.0, 1.0));
        if u >= v {
            let h10 = at(1.0, 0.0);
            h00 + (h10 - h00) * u + (h11 - h10) * v
        } else {
            let h01 = at(0.0, 1.0);
            h00 + (h11 - h01) * u + (h01 - h00) * v
        }
    }

    /// The crag whose top `p` is on, if any.
    pub fn crag(&self, p: Vec2) -> Option<Crag> {
        self.waters(tile_of(p)).crag(p).copied()
    }

    /// The water `p` is under, and its level.
    pub fn water(&self, p: Vec2) -> Option<(Water, f32)> {
        let s = self.sample(p, None);
        (!s.dry()).then(|| {
            let kind = if s.wet.level < s.level || s.level <= SEA {
                Water::Sea
            } else if s.wet.lake {
                Water::Lake
            } else {
                Water::River(s.wet.flow)
            };
            (kind, s.level)
        })
    }

    /// What grows or lies at `p`.
    pub fn cover(&self, p: Vec2) -> Cover {
        let t = tile_of(p);
        let works = self.works(t);
        let s = self.sample_in(&self.waters(t), &works, p, None);
        let rise = |d: Vec2| self.sample(p + d * STEP, None).h - s.h;
        let grade = Vec2::new(rise(Vec2::X), rise(Vec2::Y)).length() / STEP;
        cover::of(self, &works, p, &s, grade)
    }

    /// The ground, cliffs, water and bridge decks of cell `(i, j)` (64 m).
    pub fn mesh(&self, i: i32, j: i32) -> CellMesh {
        mesh::cell(self, i, j)
    }

    /// The land far off, cheaply: a square of `n` by `n` squares of
    /// `step` metres from `min`, without roads or pads, for beyond the fog.
    pub fn far(&self, min: Vec2, n: usize, step: f32) -> crate::sets::cathedra::geom::Mesh {
        mesh::far(self, min, n, step)
    }

    /// How high the horizon stands seen from `at` (x, eye height, z), as
    /// the tangent of its angle, in each of `n` directions from +x
    /// turning towards +z: hills from `from` metres off out to 6 km.
    pub fn skyline(&self, at: glam::Vec3, n: usize, from: f32) -> Vec<f32> {
        mesh::skyline(self, at, n, from)
    }
}
