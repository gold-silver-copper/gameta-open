//! Terrain as squares of a quadtree (`::world::terrain::chunks`): fine near the
//! camera, coarser out to the horizon, 32 x 32 quads each. A square is drawn
//! until all four of its finer ones are built, so the ground never has a
//! hole. Chunks are built on the process's pool from the one height
//! function, nearest first; the renderer uploads what comes back.

use crate::world::{Terrain, Tree};
use glam::{DVec2, Vec2, Vec3};
use std::sync::Arc;
use ::world::terrain::chunks::Tiling;
pub use ::world::terrain::chunks::{Builds, Key, Selection};

/// Quads along a chunk's side.
pub const N: usize = 32;
/// Levels of detail: the coarsest squares, `BASE << (LEVELS - 1)` wide
/// (32.8 km), are the roots, an 8 x 8 block of them round the camera, so the
/// land is drawn some 131 km out each way: from a summit, ranges far beyond
/// the valleys stand in the haze (clear air lets about a quarter of their
/// light through at 100 km from 1500 m up).
pub const LEVELS: u8 = 10;
/// A square splits when the camera is nearer it than this many of its sides.
const SPLIT: f32 = 2.0;
/// Builds of one chunk that may fail before its coarser square stands in.
const TRIES: u32 = 3;
/// The finest chunk's side, metres (2 m between vertices).
pub const BASE: f32 = 64.0;
/// Chunks at these levels and finer carry their forests.
pub const TREE_LEVELS: u8 = 2;

/// Where fjell's squares lie: level 0 is `BASE` wide, from the world's middle.
const TILING: Tiling = Tiling {
    origin: DVec2::ZERO,
    finest: BASE as f64,
};

/// A chunk's square of ground.
pub trait Square {
    fn size(&self) -> f32;
    /// Its corner with the least x and z.
    fn origin(&self) -> Vec2;
    /// How far `cam` is from it (0 over it): the nearest are built and
    /// sent to the GPU first.
    fn distance(&self, cam: Vec2) -> f32;
}

impl Square for Key {
    fn size(&self) -> f32 {
        TILING.size(self.level) as f32
    }

    fn origin(&self) -> Vec2 {
        TILING.corner(*self).as_vec2()
    }

    fn distance(&self, cam: Vec2) -> f32 {
        TILING.distance(*self, cam.as_dvec2()) as f32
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

/// The metres between the finest ring's vertices.
pub const FINE: f32 = BASE / N as f32;

/// The height at (fx, fz) (0..1 each way) inside one cell of the finest
/// ring, whose corners stand at `a` (0,0), `b` (1,0), `c` (0,1) and `d`
/// (1,1): on the triangle drawn there. `even`: the cell's column and row
/// add to an even number, which is how `indices` picks the diagonal.
fn facet([a, b, c, d]: [f32; 4], fx: f32, fz: f32, even: bool) -> f32 {
    if even {
        // split from b to c
        if fx + fz <= 1.0 {
            a + (b - a) * fx + (c - a) * fz
        } else {
            d + (c - d) * (1.0 - fx) + (b - d) * (1.0 - fz)
        }
    } else if fx >= fz {
        // split from a to d
        a + (b - a) * fx + (d - b) * fz
    } else {
        a + (c - a) * fz + (d - c) * fx
    }
}

/// The height of the ground as it is drawn near the eye: the finest
/// ring's triangles (vertices 2 m apart) over the one height function, and
/// the sea's ice over that. The skiing runs on the height function itself,
/// which has detail finer than the triangles; what must not show through
/// the snow is seated on this.
pub fn drawn_height(t: &Terrain, x: f32, z: f32) -> f32 {
    let (cx, cz) = ((x / FINE).floor(), (z / FINE).floor());
    let at = |i: f32, j: f32| t.raw((cx + i) * FINE, (cz + j) * FINE);
    let corners = [at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0), at(1.0, 1.0)];
    let even = (cx as i64 + cz as i64).rem_euclid(2) == 0;
    facet(corners, x / FINE - cx, z / FINE - cz, even).max(crate::world::SEA)
}

/// A square of the drawn ground kept as its vertices' heights, so that
/// something that asks for the ground thousands of times a second (a
/// ragdoll's contacts) works the height function out once a vertex and no
/// more: the function costs microseconds a point. A vertex's height is
/// worked out the first time it is asked for, so making a patch costs
/// nothing and no step pays for ground the body never touches; when the
/// square moves on, the vertices it still covers are kept. Outside the
/// square the ground is taken to be as at its nearest edge.
pub struct Patch {
    vertices: ::world::terrain::Patch<f32>,
}

impl Patch {
    /// The ground within `reach` metres of (x, z).
    pub fn round(x: f32, z: f32, reach: f32) -> Patch {
        let (first, side) = Patch::square(x, z, reach);
        Patch {
            vertices: ::world::terrain::Patch::new(first, side),
        }
    }

    /// The first vertex and the side of the square within `reach` of (x, z).
    fn square(x: f32, z: f32, reach: f32) -> ((i64, i64), usize) {
        let cells = (reach / FINE).ceil() as i64;
        let first = (
            (x / FINE).floor() as i64 - cells,
            (z / FINE).floor() as i64 - cells,
        );
        (first, (2 * cells + 2) as usize)
    }

    /// Moves the square to (x, z), keeping the vertices it still covers.
    pub fn centre_on(&mut self, x: f32, z: f32) {
        let (_, side) = self.vertices.window();
        let reach = (side as f32 - 2.0) * 0.5 * FINE;
        let (first, side) = Patch::square(x, z, reach);
        let last = side as i64 - 1;
        self.vertices
            .follow(first, (first.0 + last, first.1 + last));
    }

    /// How far (x, z) is inside the patch's edge, m (negative outside).
    pub fn inside(&self, x: f32, z: f32) -> f32 {
        let (first, side) = self.vertices.window();
        let (gx, gz) = (x / FINE - first.0 as f32, z / FINE - first.1 as f32);
        let far = (side - 1) as f32;
        gx.min(gz).min(far - gx).min(far - gz) * FINE
    }

    /// Vertex (i, j)'s height (the sea's level off the square).
    fn vertex(&self, t: &Terrain, i: i64, j: i64) -> f32 {
        self.vertices
            .get_or(i, j, || t.raw(i as f32 * FINE, j as f32 * FINE))
            .copied()
            .unwrap_or(crate::world::SEA)
    }

    /// The drawn height at (x, z) and the normal of the triangle there.
    pub fn ground(&self, t: &Terrain, x: f32, z: f32) -> (f32, Vec3) {
        // inside the square, or on its nearest edge
        let (first, side) = self.vertices.window();
        let last = (side - 2) as f32;
        let gx = (x / FINE - first.0 as f32).clamp(0.0, last + 0.999);
        let gz = (z / FINE - first.1 as f32).clamp(0.0, last + 0.999);
        let (cx, cz) = (gx.floor(), gz.floor());
        let (i, j) = (first.0 + cx as i64, first.1 + cz as i64);
        let corners = [
            self.vertex(t, i, j),
            self.vertex(t, i + 1, j),
            self.vertex(t, i, j + 1),
            self.vertex(t, i + 1, j + 1),
        ];
        let even = (i + j).rem_euclid(2) == 0;
        let (fx, fz) = (gx - cx, gz - cz);
        let h = facet(corners, fx, fz, even);
        // on the sea the drawn ground is the ice: level, whatever the seabed under it does
        if h <= crate::world::SEA {
            return (crate::world::SEA, Vec3::Y);
        }
        // the triangle's own slope, from the same rule a little to each side within it
        let e = 0.01;
        let (px, pz) = (fx.clamp(e, 1.0 - e), fz.clamp(e, 1.0 - e));
        let slope = |dx: f32, dz: f32| {
            (facet(corners, px + dx, pz + dz, even) - facet(corners, px - dx, pz - dz, even))
                / (2.0 * e * FINE)
        };
        let normal = Vec3::new(-slope(e, 0.0), 1.0, -slope(0.0, e)).normalize_or(Vec3::Y);
        (h, normal)
    }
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

/// The chunks to draw round `cam` and the finer ones to build, nearest
/// first, of those `built` (sent to the GPU): from the roots, the 8 x 8
/// coarsest squares round the camera, each split while the camera is nearer
/// it than `SPLIT` of its sides.
pub fn select(cam: Vec2, built: impl Fn(Key) -> bool) -> Selection {
    let top = LEVELS - 1;
    let c = TILING.key_at(cam.as_dvec2(), top);
    // (The block's middle on an even line, as the rings had it.)
    let (ci, cj) = (2 * ((c.i + 1).div_euclid(2)), 2 * ((c.j + 1).div_euclid(2)));
    let roots =
        (cj - 4..cj + 4).flat_map(|j| (ci - 4..ci + 4).map(move |i| Key { level: top, i, j }));
    let mut s = ::world::terrain::chunks::select(roots, |k| k.distance(cam) < SPLIT * k.size(), built);
    s.wanted
        .sort_unstable_by(|a, b| a.distance(cam).total_cmp(&b.distance(cam)));
    s
}

/// Builds chunks on the process's pool, nearest first.
pub struct Builder {
    builds: Builds<Key, Built>,
}

impl Builder {
    pub fn new(terrain: Terrain, threads: usize) -> Builder {
        let terrain = Arc::new(terrain);
        Builder {
            builds: Builds::new(
                work::Pool::new(
                    "fjell chunks",
                    threads.max(1),
                    work::Budget::process(),
                    move |k: &Key| build(&terrain, *k),
                ),
                TRIES,
            ),
        }
    }

    /// Asks for the chunks in `want` (nearest first) that are not `had`
    /// (drawn or on their way to the GPU), in place of what was still
    /// waiting.
    pub fn request(&mut self, want: &[Key], had: impl Fn(Key) -> bool) {
        self.builds.ask(want.iter().copied().filter(|k| !had(*k)));
    }

    /// A chunk built that could not be drawn (its mesh did not fit a slot)
    /// counts as a failed build: asked for again until it has failed `TRIES`
    /// times, then said once.
    pub fn failed(&mut self, key: Key) {
        if self.builds.failed(key) {
            eprintln!(
                "fjell: chunk {key:?} failed to build {TRIES} times; coarser ground stands in"
            );
        }
    }

    /// Chunks finished since the last call. One that failed `TRIES` times
    /// is said once: its coarser square stays drawn in its place.
    pub fn finished(&mut self) -> Vec<Built> {
        let taken = self.builds.take();
        for key in taken.given_up {
            eprintln!(
                "fjell: chunk {key:?} failed to build {TRIES} times; coarser ground stands in"
            );
        }
        taken.built.into_iter().map(|(_, b)| b).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::HashSet;

    const CAMS: [Vec2; 3] = [
        Vec2::ZERO,
        Vec2::new(1234.0, -777.0),
        Vec2::new(-90000.5, 4100.0),
    ];

    fn under(cam: Vec2) -> Key {
        TILING.key_at(cam.as_dvec2(), 0)
    }

    /// Whether `a` lies within `b` (or is it).
    fn within(a: Key, b: Key) -> bool {
        a.level <= b.level && a.at_least(b.level) == b
    }

    /// The drawn chunks tile the ground: with everything built, no two
    /// overlap, and the ground under the camera is drawn at the finest
    /// level.
    #[test]
    fn rings_tile() {
        for cam in CAMS {
            let s = select(cam, |_| true);
            for (a, ka) in s.drawn.iter().enumerate() {
                for kb in &s.drawn[a + 1..] {
                    assert!(
                        !within(*ka, *kb) && !within(*kb, *ka),
                        "{ka:?} overlaps {kb:?} at {cam}"
                    );
                }
            }
            assert!(s.drawn.contains(&under(cam)), "{cam}");
            assert!(s.wanted.is_empty());
        }
    }

    /// A coarser chunk is drawn while a finer one it splits into is not
    /// built, and gives way once all four are.
    #[test]
    fn old_ground_stays_until_the_new_is_drawn() {
        let cam = Vec2::new(1234.0, -777.0);
        let under = under(cam);
        let old = under.parent().unwrap_or(under);
        let s = select(cam, |k| k != under);
        assert!(
            s.drawn.contains(&old),
            "the ground under the eye was let go undrawn"
        );
        assert!(s.wanted.contains(&under));
        assert!(!s.drawn.iter().any(|&k| within(k, old) && k != old));
        let s = select(cam, |_| true);
        assert!(!s.drawn.contains(&old));
    }

    /// How many chunks are built, one at a time and the nearest wanted
    /// first, before the finest chunk under `cam` is drawn.
    fn builds_before_underfoot(cam: Vec2) -> usize {
        let mut built: HashSet<Key> = HashSet::new();
        while !select(cam, |k| built.contains(&k))
            .drawn
            .contains(&under(cam))
        {
            let s = select(cam, |k| built.contains(&k));
            let Some(&first) = s.wanted.first() else {
                break;
            };
            built.insert(first);
        }
        built.len()
    }

    /// The ground under the eye is built first. A budget measured, not a
    /// bound derived: building one chunk at a time, the nearest wanted, the
    /// finest chunk under the eye was drawn after at most 62 builds over 200
    /// eyes anywhere in 200 km (10 levels); 64 eyes of them are held to 64
    /// builds (the finest ring alone was 64 chunks).
    #[test]
    fn the_ground_underfoot_goes_first() {
        let mut r = seed::Rng::new(3);
        for _ in 0..64 {
            let cam = Vec2::new(
                r.range(-100_000.0, 100_000.0),
                r.range(-100_000.0, 100_000.0),
            );
            let builds = builds_before_underfoot(cam);
            assert!(
                builds <= 64,
                "{builds} builds before the ground underfoot at {cam}"
            );
        }
    }

    /// An eye exactly on the corner that squares of every level share is
    /// near four chains of squares at once, each built before it descends:
    /// a budget of its own, measured at 415 builds on such corners at 0, 32
    /// km and 262 km out (10 levels), held to 420.
    #[test]
    fn the_ground_underfoot_on_a_corner_of_every_level_comes_within_its_budget() {
        for cam in [
            Vec2::ZERO,
            Vec2::new(-32_768.0, 32_768.0),
            Vec2::new(65_536.0, 0.0),
            Vec2::new(262_144.0, -131_072.0),
        ] {
            let builds = builds_before_underfoot(cam);
            assert!(
                builds <= 420,
                "{builds} builds before the ground underfoot at {cam}"
            );
        }
    }
}

#[cfg(test)]
mod patch_tests {
    use super::*;

    /// A patch gives the same ground as is drawn, wherever inside it it is asked.
    #[test]
    fn a_patch_is_the_drawn_ground() -> Result<(), String> {
        let t = Terrain::new(7);
        let patch = Patch::round(300.0, -500.0, 40.0);
        let mut places = seed::Rng::new(0);
        for _ in 0..2000 {
            let x = 300.0 + places.bipolar() * 38.0;
            let z = -500.0 + places.bipolar() * 38.0;
            let (got, n) = patch.ground(&t, x, z);
            let want = drawn_height(&t, x, z);
            if (got - want).abs() > 2e-3 || n.y <= 0.0 {
                return Err(format!("at {x}, {z}: {got} for {want}, normal {n}"));
            }
        }
        Ok(())
    }

    /// Known defect: the worlds of 1 to 8 with no shore in the 32 km
    /// square round their middle, so no sea ice to check there: the worlds
    /// of 1 to 8 that `world::tests::varied` lists as `FLAT` (no ground
    /// below the sea in that square). Main (34af9f93c, the same terrain
    /// code) has the same.
    const NO_SEA_NEAR: [u32; 1] = [5];

    /// On the sea the drawn ground is flat ice, so its normal points
    /// straight up, whatever the seabed under it does (a fallen body was
    /// pushed sideways by the hidden seabed's slope). Found on a shore of
    /// world 4, where the ground dips under the ice. Every world of 1 to 8
    /// on its nearest shore within 16 km of its middle, where the seabed
    /// dips under the ice; but the worlds of `NO_SEA_NEAR`, exactly, which
    /// have no sea there.
    #[test]
    fn sea_ice_is_level() -> Result<(), String> {
        let worlds: Vec<u32> = (1..=8).collect();
        crate::route::holds_on(&worlds, &NO_SEA_NEAR, |w| {
            let t = Terrain::new(w);
            // The nearest shore in the square `world::tests::varied` looks
            // at (16 km each way of the middle): sea 60 m from land, to any
            // side, outward from the middle.
            let mut shore = None;
            for k in 0..150_000 {
                let a = k as f32 * 2.4;
                let r = 60.0 * (k as f32).sqrt();
                let (x, z) = (a.cos() * r, a.sin() * r);
                if x.abs() > 16_000.0 || z.abs() > 16_000.0 || t.raw(x, z) >= -3.0 {
                    continue;
                }
                let land = [(60.0, 0.0), (-60.0, 0.0), (0.0, 60.0), (0.0, -60.0)]
                    .into_iter()
                    .find(|&(dx, dz)| t.raw(x + dx, z + dz) > 3.0);
                if let Some((dx, dz)) = land {
                    shore = Some((x + dx * 0.5, z + dz * 0.5));
                    break;
                }
            }
            let Some((sx, sz)) = shore else {
                return Err(format!("world {w}: no shore within 16 km, so no sea ice"));
            };
            let patch = Patch::round(sx, sz, 40.0);
            let mut seen = 0;
            let mut places = seed::Rng::new(77);
            for _ in 0..4000 {
                let x = sx + places.bipolar() * 38.0;
                let z = sz + places.bipolar() * 38.0;
                let (y, n) = patch.ground(&t, x, z);
                // the ice is the sea's own height, exactly; ground a hair
                // above it is the shore, and slopes as the shore does
                if y <= crate::world::SEA {
                    seen += 1;
                    if n.y < 0.9999 {
                        return Err(format!(
                            "on the ice at {x}, {z} (height {y}) the normal is {n}"
                        ));
                    }
                }
            }
            if seen < 100 {
                return Err(format!("only {seen} points on the ice"));
            }
            Ok(())
        })
    }

    /// After the eye jumps, the chunks round where it landed are built
    /// before what it asked for where it was: at most what a thread had
    /// already started comes first. Found in W3: the builders took keys
    /// first in, first out, so a jump waited behind every chunk asked for
    /// before it.
    #[test]
    fn after_a_jump_the_new_ground_is_built_first() {
        let mut builder = Builder::new(Terrain::new(7), 1);
        let before: Vec<Key> = (0..30).map(|i| Key { level: 0, i, j: 0 }).collect();
        builder.request(&before, |_| false);
        let after: Vec<Key> = (0..4)
            .map(|i| Key {
                level: 0,
                i: 800 + i,
                j: 800,
            })
            .collect();
        builder.request(&after, |_| false);
        let mut order: Vec<Key> = Vec::new();
        let start = std::time::Instant::now();
        while !after.iter().all(|k| order.contains(k)) && start.elapsed().as_secs() < 120 {
            order.extend(builder.finished().into_iter().map(|b| b.key));
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let first_new = order.iter().position(|k| after.contains(k));
        assert!(
            first_new.is_some_and(|n| n <= 1),
            "the new ground came after {first_new:?} old chunks: {order:?}"
        );
    }
}
