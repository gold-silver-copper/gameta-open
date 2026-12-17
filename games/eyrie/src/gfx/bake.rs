//! The land baked for the GPU: heights and ground colour over the valley
//! (16 m texels, the world's own grid) and over the far country around it
//! (128 m texels, 65 km across), made once per world.

use crate::world::{Ground, HALF, World};
use glam::{Vec2, Vec3, vec3};
use ::world::plane::Rect;
use ::world::scatter::{Scatter, Spot};
use seed::Rng;
use seed::num::smoothstep;
use ::world::terrain::Grid;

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
    inner: &'a Grid<f32>,
    outer: &'a Grid<f32>,
}

impl Heights<'_> {
    /// The ground at `(x, z)` as `common.wgsl`'s `height` draws it: the
    /// valley's map, blended into the far map over the valley's last few
    /// hundred metres, and the far map faded to open sea at its edge.
    fn at(&self, x: f32, z: f32) -> f32 {
        let p = Vec2::new(x, z);
        let m = x.abs().max(z.abs());
        let k = smoothstep(HALF * 0.92, HALF * 0.995, m);
        let mut h = 0.0;
        if k < 1.0 {
            h = self.inner.at(p).unwrap_or(-60.0);
        }
        if k > 0.0 {
            h = h + (self.outer.at(p).unwrap_or(-60.0) - h) * k;
        }
        // Past the outer map: open sea.
        h + (-60.0 - h) * smoothstep(OUTER * 0.97, OUTER, m)
    }

    /// Sun reaching the surface at `(x, z)`: a march toward the sun out to
    /// about 8 km, soft at the edge (the sun is not a point).
    fn lit(&self, x: f32, z: f32, sun: Vec3) -> u8 {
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

fn sun_map(h: &Heights, map: &Grid<f32>, sun: Vec3) -> Option<Vec<u8>> {
    let lit = map.derive(|i, j| {
        let p = map.point(i, j);
        h.lit(p.x, p.y, sun)
    });
    Some(lit.ok()?.into_values())
}

/// Tiles a side the valley's trees are sorted into, so only near ones draw.
pub const TILES: usize = 16;
pub const TILE: f32 = 2.0 * HALF / TILES as f32;
/// Metres between the places a tree may stand.
const SPACING: f32 = 9.0;
/// What the woods' and the boulders' spots are drawn with, beside the seed.
const WOODS: u64 = 0x7EE5;
const BOULDERS: u64 = 0xB01D;

/// The tile a point is in, if it is on the baked valley.
pub fn tile_of(x: f32, z: f32) -> Option<(usize, usize)> {
    let (i, j) = ((x + HALF) / TILE, (z + HALF) / TILE);
    ((0.0..TILES as f32).contains(&i) && (0.0..TILES as f32).contains(&j))
        .then_some((i as usize, j as usize))
}

/// The woods, one tree per few metres of cover, sorted by tile.
fn woods(world: &World) -> (Vec<[f32; 4]>, Vec<(u32, u32)>) {
    let mut by_tile: Vec<Vec<[f32; 4]>> = vec![Vec::new(); TILES * TILES];
    let spots = Scatter::new(world.seed, WOODS, SPACING)
        .cells(Rect::around(Vec2::ZERO, HALF))
        .into_iter()
        .flatten();
    for Spot { at, mut dice, .. } in spots {
        let (x, z) = (at.x, at.y);
        let wood = world.woodland(x, z);
        if wood <= 0.0 || dice.unit() > (wood * 1.6).min(0.9) {
            continue;
        }
        let h = world.height(x, z);
        if h < 1.5 {
            continue;
        }
        // Conifers up high and on the cold side; broadleaf in the valley.
        let conifer = dice.unit() < ((h - 120.0) / 260.0).clamp(0.1, 0.9);
        let tall = if conifer {
            dice.range(11.0, 24.0)
        } else {
            dice.range(8.0, 17.0)
        };
        if let Some((ti, tj)) = tile_of(x, z)
            && let Some(t) = by_tile.get_mut(tj * TILES + ti)
        {
            t.push([x, h, z, if conifer { -tall } else { tall }]);
        }
    }
    sorted(by_tile, &mut Rng::stream(world.seed, WOODS, 1))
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
    let mut by_tile: Vec<Vec<[f32; 4]>> = vec![Vec::new(); TILES * TILES];
    let spots = Scatter::new(world.seed, BOULDERS, 13.0)
        .cells(Rect::around(Vec2::ZERO, HALF))
        .into_iter()
        .flatten();
    for Spot { at, mut dice, .. } in spots {
        let (x, z) = (at.x, at.y);
        let (chance, small, big) = match world.ground(x, z) {
            Ground::Scree => (0.5, 0.5, 2.2),
            Ground::Rock => (0.3, 1.2, 4.5),
            Ground::Beach => (0.05, 0.4, 1.6),
            Ground::Meadow => (0.012, 0.6, 2.4),
            _ => (0.0, 0.0, 0.0),
        };
        if dice.unit() >= chance {
            continue;
        }
        let mut size = dice.range(small, big);
        if dice.chance(0.02) {
            size *= 3.0;
        }
        let h = world.height(x, z);
        if let Some((ti, tj)) = tile_of(x, z)
            && let Some(t) = by_tile.get_mut(tj * TILES + ti)
        {
            t.push([x, h, z, size]);
        }
    }
    sorted(by_tile, &mut Rng::stream(world.seed, BOULDERS, 1))
}

fn rgba(c: u32, a: f32) -> u32 {
    let [r, g, b] = seed::num::rgb(c).map(u32::from);
    r | (g << 8) | (b << 16) | (((a.clamp(0.0, 1.0) * 255.0) as u32) << 24)
}

/// The heights and the ground's colour over the square of `half` metres
/// round the middle, [`SIDE`] texels a side.
fn map(world: &World, half: f32) -> Option<(Grid<f32>, Vec<u32>)> {
    let step = 2.0 * half / (SIDE - 1) as f32;
    let heights = Grid::bake(Vec2::splat(-half), step, SIDE, SIDE, |p| {
        world.height(p.x, p.y)
    })
    .ok()?;
    let h = |i: usize, j: usize| {
        let at = heights.get(i.min(SIDE - 1), j.min(SIDE - 1));
        at.copied().unwrap_or(0.0)
    };
    let albedo = heights.derive(|i, j| {
        let p = heights.point(i, j);
        // The normal from the map itself: no more samples of the world.
        let dx = h(i + 1, j) - h(i.saturating_sub(1), j);
        let dz = h(i, j + 1) - h(i, j.saturating_sub(1));
        let n = vec3(-dx, 2.0 * step, -dz).normalize_or_zero();
        rgba(world.albedo(p.x, p.y, h(i, j), n), world.woodland(p.x, p.y))
    });
    Some((heights, albedo.ok()?.into_values()))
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
        Land::bake_with_sun(world, crate::sky::low_sun(world.sun))
    }

    /// Bakes the world's maps with shadows cast from `sun` directly.
    pub fn bake_with_sun(world: &World, sun: Vec3) -> Option<Land> {
        let (inner, inner_albedo) = map(world, HALF)?;
        let (outer, outer_albedo) = map(world, OUTER)?;
        let (trees, tiles) = woods(world);
        let (rocks, rock_tiles) = boulders(world);
        let heights = Heights {
            inner: &inner,
            outer: &outer,
        };
        let inner_sun = sun_map(&heights, &inner, sun)?;
        let outer_sun = sun_map(&heights, &outer, sun)?;
        Some(Land {
            key: (world.seed, world.season),
            inner: inner.into_values(),
            outer: outer.into_values(),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The land the sun's shadows are baked from has no step where the
    /// valley's map gives way to the far map, nor where the far map gives
    /// way to the sea: across either edge the ground moves no more than its
    /// slope allows over 2 cm, in every world of 1 to 3, all the way round.
    /// Found in W2: the shader blends the two maps (and fades to the sea),
    /// but this copy of it switched at a line, so the shadows were cast by
    /// ground with steps the drawn ground has not.
    #[test]
    fn the_baked_land_has_no_step_where_its_maps_meet() {
        let mut steps = Vec::new();
        for seed in 1..=3u64 {
            let world = World::new(seed, 1);
            let (Some((inner, _)), Some((outer, _))) = (map(&world, HALF), map(&world, OUTER))
            else {
                panic!("world {seed}: no map");
            };
            let land = Heights {
                inner: &inner,
                outer: &outer,
            };
            for k in 0..64 {
                let a = k as f32 / 64.0 * std::f32::consts::TAU;
                let way = Vec2::new(a.cos(), a.sin());
                // A point `m` metres out by the maps' measure (the larger of |x| and |z|).
                let at = |m: f32| {
                    let p = way * m / way.abs().max_element();
                    land.at(p.x, p.y)
                };
                for edge in [HALF * 0.99, OUTER] {
                    let jump = (at(edge + 0.01) - at(edge - 0.01)).abs();
                    if jump > 0.15 {
                        steps.push(format!(
                            "world {seed}: {jump:.2} m at {edge} m out, heading {k}/64"
                        ));
                    }
                }
            }
        }
        assert!(
            steps.is_empty(),
            "{} steps:\n{}",
            steps.len(),
            steps.join("\n")
        );
    }
}
