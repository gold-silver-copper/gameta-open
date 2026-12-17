//! The land baked for the GPU: heights and ground colour over the valley
//! (16 m texels, the world's own grid) and over the far country around it
//! (128 m texels, 65 km across), made once per world.

use crate::sets::eyrie::world::{Ground, HALF, World};
use crate::sets::eyrie::bare::{V3, v3};
use seed::Rng;

/// Texels a side of each map.
pub const SIDE: usize = 513;
/// Half the side of the far map, metres.
pub const OUTER: f32 = 32768.0;

pub struct Land {
    /// Which world this is (seed, season).
    pub key: (u64, usize),
    pub inner: Vec<f32>,
    pub outer: Vec<f32>,
    /// sRGB albedo, and tree cover in the top byte (0xAABBGGRR as bytes RGBA).
    pub inner_albedo: Vec<u32>,
    pub outer_albedo: Vec<u32>,
    /// Trees: ground position and height (negative for a conifer), in
    /// tile order: tile `i` holds `trees[tiles[i].0 ..][.. tiles[i].1]`.
    pub trees: Vec<[f32; 4]>,
    pub tiles: Vec<(u32, u32)>,
    /// Boulders: position and size, by tile like the trees.
    pub rocks: Vec<[f32; 4]>,
    pub rock_tiles: Vec<(u32, u32)>,
    /// How much of the sun reaches the surface (ground or sea), 0..255,
    /// past the land itself: the long shadows, baked once (the sun stands
    /// still in a world).
    pub inner_sun: Vec<u8>,
    pub outer_sun: Vec<u8>,
}

/// The two height maps as one height function, like the shader's.
struct Heights<'a> {
    inner: &'a [f32],
    outer: &'a [f32],
}

fn bilinear(map: &[f32], half: f32, x: f32, z: f32) -> f32 {
    let n = (SIDE - 1) as f32;
    let gx = ((x + half) / (2.0 * half) * n).clamp(0.0, n - 0.001);
    let gz = ((z + half) / (2.0 * half) * n).clamp(0.0, n - 0.001);
    let (i, j) = (gx as usize, gz as usize);
    let (fx, fz) = (gx - i as f32, gz - j as f32);
    let at = |i: usize, j: usize| map.get(j * SIDE + i).copied().unwrap_or(0.0);
    let top = at(i, j) * (1.0 - fx) + at(i + 1, j) * fx;
    let bottom = at(i, j + 1) * (1.0 - fx) + at(i + 1, j + 1) * fx;
    top * (1.0 - fz) + bottom * fz
}

impl Heights<'_> {
    fn at(&self, x: f32, z: f32) -> f32 {
        if x.abs().max(z.abs()) < HALF * 0.99 {
            bilinear(self.inner, HALF, x, z)
        } else if x.abs().max(z.abs()) < OUTER {
            bilinear(self.outer, OUTER, x, z)
        } else {
            -60.0
        }
    }

    /// Sun reaching the surface at `(x, z)`: a march toward the sun out to
    /// about 8 km, soft at the edge (the sun is not a point).
    fn lit(&self, x: f32, z: f32, sun: V3) -> u8 {
        if sun.y <= 0.0 {
            return 0;
        }
        let y0 = self.at(x, z).max(0.0) + 2.0;
        let mut lit = 1.0f32;
        let mut t = 8.0;
        for _ in 0..28 {
            let (qx, qy, qz) = (x + sun.x * t, y0 + sun.y * t, z + sun.z * t);
            if qy > 1400.0 {
                break;
            }
            let clear = qy - self.at(qx, qz);
            lit = lit.min((clear / (t * 0.035) + 0.5).clamp(0.0, 1.0));
            t *= 1.3;
        }
        (lit * 255.0) as u8
    }
}

fn sun_map(h: &Heights, half: f32, sun: V3) -> Option<Vec<u8>> {
    let step = 2.0 * half / (SIDE - 1) as f32;
    let at = |i: usize| -half + i as f32 * step;
    rows(|j| (0..SIDE).map(|i| h.lit(at(i), at(j), sun)).collect())
}

/// Tiles a side the valley's trees are sorted into, so only near ones draw.
pub const TILES: usize = 16;
pub const TILE: f32 = 2.0 * HALF / TILES as f32;
/// Metres between the places a tree may stand.
const SPACING: f32 = 9.0;

/// The tile a point is in, if it is on the baked valley.
pub fn tile_of(x: f32, z: f32) -> Option<(usize, usize)> {
    let (i, j) = ((x + HALF) / TILE, (z + HALF) / TILE);
    ((0.0..TILES as f32).contains(&i) && (0.0..TILES as f32).contains(&j))
        .then_some((i as usize, j as usize))
}

/// The woods, one tree per few metres of cover, sorted by tile.
fn woods(world: &World) -> (Vec<[f32; 4]>, Vec<(u32, u32)>) {
    let mut rng = Rng::new(world.seed ^ 0x7EE5);
    let mut by_tile: Vec<Vec<[f32; 4]>> = vec![Vec::new(); TILES * TILES];
    let n = (2.0 * HALF / SPACING) as i32;
    for j in 0..n {
        for i in 0..n {
            let x = -HALF + (i as f32 + rng.range(0.0, 1.0)) * SPACING;
            let z = -HALF + (j as f32 + rng.range(0.0, 1.0)) * SPACING;
            let wood = world.woodland(x, z);
            if wood <= 0.0 || rng.range(0.0, 1.0) > (wood * 1.6).min(0.9) {
                continue;
            }
            let h = world.height(x, z);
            if h < 1.5 {
                continue;
            }
            // Conifers up high and on the cold side; broadleaf in the valley.
            let conifer = rng.range(0.0, 1.0) < ((h - 120.0) / 260.0).clamp(0.1, 0.9);
            let tall = if conifer {
                rng.range(11.0, 24.0)
            } else {
                rng.range(8.0, 17.0)
            };
            if let Some((ti, tj)) = tile_of(x, z)
                && let Some(t) = by_tile.get_mut(tj * TILES + ti)
            {
                t.push([x, h, z, if conifer { -tall } else { tall }]);
            }
        }
    }
    sorted(by_tile, &mut rng)
}

/// Things sorted by tile into one list and each tile's range of it, each
/// tile shuffled so its first share is a fair sample of it.
fn sorted(by_tile: Vec<Vec<[f32; 4]>>, rng: &mut Rng) -> (Vec<[f32; 4]>, Vec<(u32, u32)>) {
    let mut all = Vec::new();
    let mut tiles = Vec::with_capacity(TILES * TILES);
    for mut t in by_tile {
        for k in (1..t.len()).rev() {
            t.swap(k, rng.below(k + 1));
        }
        tiles.push((all.len() as u32, t.len() as u32));
        all.extend(t);
    }
    (all, tiles)
}

/// Boulders: thick on scree and bare rock, a few on the beaches and in
/// the meadows, now and then one the size of a house. Position and size.
fn boulders(world: &World) -> (Vec<[f32; 4]>, Vec<(u32, u32)>) {
    let mut rng = Rng::new(world.seed ^ 0xB0_1D);
    let mut by_tile: Vec<Vec<[f32; 4]>> = vec![Vec::new(); TILES * TILES];
    let step = 13.0;
    let n = (2.0 * HALF / step) as i32;
    for j in 0..n {
        for i in 0..n {
            let x = -HALF + (i as f32 + rng.range(0.0, 1.0)) * step;
            let z = -HALF + (j as f32 + rng.range(0.0, 1.0)) * step;
            let (chance, small, big) = match world.ground(x, z) {
                Ground::Scree => (0.5, 0.5, 2.2),
                Ground::Rock => (0.3, 1.2, 4.5),
                Ground::Beach => (0.05, 0.4, 1.6),
                Ground::Meadow => (0.012, 0.6, 2.4),
                _ => (0.0, 0.0, 0.0),
            };
            if rng.range(0.0, 1.0) >= chance {
                continue;
            }
            let mut size = rng.range(small, big);
            if rng.range(0.0, 1.0) < 0.02 {
                size *= 3.0;
            }
            let h = world.height(x, z);
            if let Some((ti, tj)) = tile_of(x, z)
                && let Some(t) = by_tile.get_mut(tj * TILES + ti)
            {
                t.push([x, h, z, size]);
            }
        }
    }
    sorted(by_tile, &mut rng)
}

fn rgba(c: u32, a: f32) -> u32 {
    let [r, g, b] = seed::num::rgb(c).map(u32::from);
    r | (g << 8) | (b << 16) | (((a.clamp(0.0, 1.0) * 255.0) as u32) << 24)
}

/// Runs `row(j)` for every row on all cores and gathers the rows in order.
/// `None` if a worker died (its rows would be missing and every later row
/// shifted).
fn rows<T: Send>(row: impl Fn(usize) -> Vec<T> + Sync) -> Option<Vec<T>> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let per = SIDE.div_ceil(threads);
    let parts: Option<Vec<Vec<T>>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                let row = &row;
                s.spawn(move || {
                    (t * per..((t + 1) * per).min(SIDE))
                        .flat_map(row)
                        .collect::<Vec<T>>()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().ok()).collect()
    });
    Some(parts?.into_iter().flatten().collect())
}

fn map(world: &World, half: f32) -> Option<(Vec<f32>, Vec<u32>)> {
    let step = 2.0 * half / (SIDE - 1) as f32;
    let at = |i: usize| -half + i as f32 * step;
    let heights = rows(|j| (0..SIDE).map(|i| world.height(at(i), at(j))).collect())?;
    let h = |i: usize, j: usize| {
        heights
            .get(j.min(SIDE - 1) * SIDE + i.min(SIDE - 1))
            .copied()
            .unwrap_or(0.0)
    };
    let albedo = rows(|j| {
        (0..SIDE)
            .map(|i| {
                let (x, z) = (at(i), at(j));
                // The normal from the map itself: no more samples of the world.
                let dx = h(i + 1, j) - h(i.saturating_sub(1), j);
                let dz = h(i, j + 1) - h(i, j.saturating_sub(1));
                let n = v3(-dx, 2.0 * step, -dz).norm();
                rgba(world.albedo(x, z, h(i, j), n), world.woodland(x, z))
            })
            .collect()
    })?;
    Some((heights, albedo))
}

impl Land {
    /// No land yet (its bake is still running): open sea to the horizon.
    pub fn empty() -> Land {
        Land {
            key: (u64::MAX, usize::MAX),
            inner: vec![-60.0; SIDE * SIDE],
            outer: vec![-60.0; SIDE * SIDE],
            inner_albedo: vec![0; SIDE * SIDE],
            outer_albedo: vec![0; SIDE * SIDE],
            trees: Vec::new(),
            tiles: Vec::new(),
            rocks: Vec::new(),
            rock_tiles: Vec::new(),
            inner_sun: vec![255; SIDE * SIDE],
            outer_sun: vec![255; SIDE * SIDE],
        }
    }

    /// `None` if a baking thread died.
    pub fn bake(world: &World) -> Option<Land> {
        let (inner, inner_albedo) = map(world, HALF)?;
        let (outer, outer_albedo) = map(world, OUTER)?;
        let (trees, tiles) = woods(world);
        let (rocks, rock_tiles) = boulders(world);
        let sun = world.sun;
        let heights = Heights {
            inner: &inner,
            outer: &outer,
        };
        let inner_sun = sun_map(&heights, HALF, sun)?;
        let outer_sun = sun_map(&heights, OUTER, sun)?;
        Some(Land {
            key: (world.seed, world.season),
            inner,
            outer,
            inner_albedo,
            outer_albedo,
            trees,
            tiles,
            rocks,
            rock_tiles,
            inner_sun,
            outer_sun,
        })
    }
}
