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
#[cfg(test)]
pub(crate) mod maps;
mod mesh;
mod relief;
mod roads;
mod settle;
#[cfg(test)]
mod tests;
mod works;

pub use cover::Cover;
pub use hydro::{Crag, Reach, Waters, Wet};
pub use mesh::{CellMesh, FIELD_BLOCK, NO_RIDGE, Strip, strip};
pub use relief::SEA;
pub use roads::{Road, SPAN};
pub use settle::{CURTAIN, Group, Local, Place, Site, WARDS, Want, warded};
pub use works::{Surface, Works};

use crate::walk::EYE;
use glam::Vec2;
use seed::mix;
use std::hash::Hash;
use std::sync::Arc;
use ::world::terrain::Kept;

/// A tile's side: one town at most, and the unit everything is kept by.
pub const TILE: f32 = 3072.0;
/// A cell's side: what the world raises at once (`world::CELL`).
pub const CELL: f32 = 64.0;
/// The mesh's lattice: the ground is flat triangles this far across.
pub const STEP: f32 = 2.0;
/// Water is never deeper than this: the walker wades, anywhere.
pub const WADE: f32 = 0.9;

/// The furthest from the middle of the world a mountain is looked for
/// to look at ([`Land::vantage`]).
pub const VANTAGE_REACH: f32 = 20_000.0;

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

/// What `kept` holds for `key`, worked out by `make` if it holds nothing
/// (counted for [`asked_here`]). Each thing is worked out once: whoever
/// asks while it is being worked out waits for it. (No waiting goes round
/// in a ring: each thing asks only for things before it in the land's
/// order of derivation.)
fn kept<K: Hash + Eq + Clone, V>(kept: &Kept<K, V>, key: K, make: impl FnOnce() -> V) -> Arc<V> {
    asked();
    kept.get(key, make)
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
        kept(&self.waters, t, || Waters::new(self.seed, t))
    }

    /// The ground at `p` with its rivers cut in and nothing built (what
    /// towns, roads and sites are placed by): the height, the water's
    /// level over it (-inf when dry), and the water near.
    pub fn ground0(&self, p: Vec2) -> (f32, f32, Wet) {
        self.waters(tile_of(p)).ground0(p)
    }

    /// The town of a tile, if it has one.
    pub fn town(&self, t: Tile) -> Option<Site> {
        *kept(&self.towns, t, || settle::town(self, t))
    }

    /// The road between the towns of two tiles, if one runs.
    pub fn road(&self, a: Tile, b: Tile) -> Option<Arc<Road>> {
        let key = if a <= b { (a, b) } else { (b, a) };
        (*kept(&self.roads, key, || roads::between(self, key.0, key.1))).clone()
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
        kept(&self.placed, t, || settle::placed(self, t))
    }

    /// The sites whose middle is in a tile but its town (those on the
    /// roads and its own), and the lanes to them: what is kept of them
    /// clear of the tiles round.
    pub fn local(&self, t: Tile) -> Arc<Local> {
        kept(&self.locals, t, || settle::local(self, t))
    }

    /// Everything built that shapes ground in a tile.
    pub fn works(&self, t: Tile) -> Arc<Works> {
        kept(&self.works, t, || Works::new(self, t))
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
        self.growth(p).0
    }

    /// What grows or lies at `p`, and the smooth ground there (its
    /// height, its water and the water near it) that made it so.
    pub fn growth(&self, p: Vec2) -> (Cover, Sample) {
        let t = tile_of(p);
        let works = self.works(t);
        let s = self.sample_in(&self.waters(t), &works, p, None);
        let rise = |d: Vec2| self.sample(p + d * STEP, None).h - s.h;
        let grade = Vec2::new(rise(Vec2::X), rise(Vec2::Y)).length() / STEP;
        (cover::of(self, &works, p, &s, grade), s)
    }

    /// The ground, cliffs, water and bridge decks of cell `(i, j)` (64 m).
    pub fn mesh(&self, i: i32, j: i32) -> CellMesh {
        mesh::cell(self, i, j)
    }

    /// The land far off, cheaply: a square of `n` by `n` squares of
    /// `step` metres from `min`, without roads or pads, for beyond the cells.
    pub fn far(&self, min: Vec2, n: usize, step: f32) -> gothic::stone::Mesh {
        mesh::far(self, min, n, step)
    }

    /// A place to look at a mountain from, and the mountain's summit
    /// (x, height, z): the summit nearest the middle of the world, of
    /// those within `reach` metres of it ([`VANTAGE_REACH`] at most) that
    /// stand 200 m and more over the broad land, from the open ground
    /// ([`Land::open`]) 700 to 1800 m off it and 150 m and more under it
    /// where it stands highest in the view, with nothing between a
    /// walker's eye there and the summit ([`Land::sees`]).
    /// None where no mountain is that near, or none is seen so, or
    /// `reach` is no distance (not a number over 0).
    pub fn vantage(&self, reach: f32) -> Option<(Vec2, glam::Vec3)> {
        if !(reach.is_finite() && reach > 0.0) {
            return None;
        }
        let reach = reach.min(VANTAGE_REACH);
        let seed = self.seed;
        // The summits: the highest point of each square of 512 m, climbed
        // to from the highest of a lattice over it.
        let over = |p: Vec2| relief::mountains(seed, p, relief::base(seed, p));
        let n = (reach / 512.0).ceil() as i32;
        let mut summits: Vec<Vec2> = Vec::new();
        for j in -n..n {
            for i in -n..n {
                let min = Vec2::new(i as f32, j as f32) * 512.0;
                let best = (0..16)
                    .map(|k| min + (Vec2::new((k % 4) as f32, (k / 4) as f32) + 0.5) * 128.0)
                    .map(|p| (over(p), p))
                    .max_by(|a, b| a.0.total_cmp(&b.0));
                let Some((mut high, mut top)) = best else {
                    continue;
                };
                for step in [64.0, 32.0, 16.0, 8.0] {
                    for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                        while over(top + d * step) > high {
                            top += d * step;
                            high = over(top);
                        }
                    }
                }
                if high >= 200.0 && top.length() <= reach {
                    summits.push(top);
                }
            }
        }
        summits.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        // (So many places are tried on the ground and no more: a world
        // whose summits are seen from no open ground is not searched long.)
        let tried = std::cell::Cell::new(0);
        summits.into_iter().find_map(|top| {
            let peak = relief::rough(seed, top);
            // Seen from `p`, whose eye is at `eye`, over the land far off:
            // enough to choose by (the one chosen is looked from, `sees`).
            let seen = |p: Vec2, eye: f32| {
                let far = p.distance(top);
                peak >= eye + 150.0
                    && (1..(far / 48.0) as usize).all(|k| {
                        let t = k as f32 * 48.0 / far;
                        relief::rough(seed, p.lerp(top, t)) < eye + (peak - eye) * t - 3.0
                    })
            };
            // The places it is seen from, where it stands highest in the
            // view first: its height over the eye by how far off it is.
            let mut spots: Vec<(f32, Vec2)> = [700.0, 975.0, 1250.0, 1525.0, 1800.0]
                .into_iter()
                .flat_map(|far| {
                    (0..24).map(move |k| {
                        top + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 24.0) * far
                    })
                })
                .filter_map(|p| {
                    let rough = relief::rough(seed, p);
                    seen(p, rough + EYE).then(|| ((peak - rough) / p.distance(top), p))
                })
                .collect();
            spots.sort_by(|a, b| b.0.total_cmp(&a.0));
            spots
                .into_iter()
                .take_while(|_| tried.replace(tried.get() + 1) < 4000)
                .find(|&(_, p)| self.open(p) && self.sees(p, top, peak))
                .map(|(_, p)| (p, glam::Vec3::new(top.x, peak, top.y)))
        })
    }

    /// Whether a walker standing at `p` sees the summit at `top`, `peak`
    /// high: it is 150 m and more over their eye (on the ground as it is
    /// walked, [`Land::height`]), and the straight line from the eye to
    /// it clears every triangle of that ground in the first 400 m (with
    /// its river cuts, crags and works), and by 3 m the land far off
    /// ([`relief::rough`]) every 48 m from there to the summit's foot.
    fn sees(&self, p: Vec2, top: Vec2, peak: f32) -> bool {
        let eye = self.height(p.x, p.y) + EYE;
        let far = p.distance(top);
        if far <= 1.0 || peak < eye + 150.0 {
            return false;
        }
        let ray = |d: f32| eye + (peak - eye) * d / far;
        let steps = |from: f32, to: f32, by: f32| {
            (0..)
                .map(move |k| from + k as f32 * by)
                .take_while(move |d| *d < to)
        };
        clear_foreground(p, eye, top, peak, 400.0, |x, z| self.height(x, z))
            && steps(400.0, far - 48.0, 48.0)
                .all(|d| relief::rough(self.seed, p.lerp(top, d / far)) < ray(d) - 3.0)
    }

    /// Whether `p` is open ground to stand and look out from: dry,
    /// gentle, no crag, nothing built on it, and no wood on it or 24 m
    /// round it.
    fn open(&self, p: Vec2) -> bool {
        let (h, level, _) = self.ground0(p);
        let rise = |d: Vec2| self.ground0(p + d * 4.0).0 - h;
        let grade = Vec2::new(rise(Vec2::X), rise(Vec2::Y)).length() / 4.0;
        let wooded = |k: i32| {
            let q = p + Vec2::new((k % 3 - 1) as f32, (k / 3 - 1) as f32) * 24.0;
            let (h, _, wet) = self.ground0(q);
            cover::wild(self.seed, q, h, grade, &wet, f32::INFINITY) == Cover::Forest
        };
        level <= h
            && h > SEA + 1.0
            && grade <= 0.2
            && self.crag(p).is_none()
            && !(0..9).any(wooded)
            && self.sample(p, None).surface == Surface::Land
    }

    /// How high the horizon stands seen from `at` (x, eye height, z), in
    /// each of `n` directions from +x turning towards +z: the tangents of
    /// the near hills' height (from `from` metres off), the middle ones'
    /// and the far ones' (out to 14 km), then of where the snow begins on
    /// each of the three (over its ridge where it has none). A range the
    /// walk starts beyond is [`NO_RIDGE`].
    pub fn skyline(&self, at: glam::Vec3, n: usize, from: f32) -> Vec<[[f32; 4]; 2]> {
        mesh::skyline(self, at, n, from)
    }
}

/// Whether the straight sightline from `(p, eye)` to `(top, peak)` clears
/// every triangle of a [`STEP`]-metre lattice height field (`x = k*STEP`,
/// `z = m*STEP`, `x - z = c*STEP`) over its first `max_d` metres. Because
/// each crossed triangle is planar, checking both ends of every open
/// interval between boundary crossings cannot miss an obstruction between
/// samples or across a vertical crag wall.
pub(crate) fn clear_foreground(
    p: Vec2,
    eye: f32,
    top: Vec2,
    peak: f32,
    max_d: f32,
    height: impl Fn(f32, f32) -> f32,
) -> bool {
    let far = p.distance(top);
    if !far.is_finite() || far <= 1e-3 || max_d <= 0.0 {
        return true;
    }
    let limit_t = (max_d / far).min(1.0);
    let end = p.lerp(top, limit_t);
    let mut ts = Vec::with_capacity(((max_d / STEP).ceil() as usize + 2) * 3);
    ts.push(0.0);
    ts.push(limit_t);
    let mut push_crossings = |start_v: f32, end_v: f32, full_dv: f32| {
        if full_dv.abs() <= 1e-6 {
            return;
        }
        let lo = (start_v.min(end_v) / STEP).ceil() as i32;
        let hi = (start_v.max(end_v) / STEP).floor() as i32;
        for k in lo..=hi {
            let t = (k as f32 * STEP - start_v) / full_dv;
            if t > 0.0 && t < limit_t {
                ts.push(t);
            }
        }
    };
    let delta = top - p;
    push_crossings(p.x, end.x, delta.x);
    push_crossings(p.y, end.y, delta.y);
    push_crossings(p.x - p.y, end.x - end.y, delta.x - delta.y);
    ts.sort_by(f32::total_cmp);
    let ray = |t: f32| eye + (peak - eye) * t;
    ts.windows(2).all(|w| match w {
        [t0, t1] if *t1 - *t0 > 1e-6 => {
            let inset = (*t1 - *t0) * 1e-3;
            let (ta, tb) = (*t0 + inset, *t1 - inset);
            let (qa, qb) = (p.lerp(top, ta), p.lerp(top, tb));
            height(qa.x, qa.y) < ray(ta) && height(qb.x, qb.y) < ray(tb)
        }
        _ => true,
    })
}
