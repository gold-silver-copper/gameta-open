//! The ground's heights near moving things, sampled ahead of each step for the solver.
//!
//! The solver samples the ground thousands of times a step: each contact's foot point is found
//! afresh every substep as it moves, from three heights and three normals, and a normal is four
//! heights. The world's own function costs 150–550 ns a call, which made sampling it half the
//! physics. So before each step the ground under everything that moves is sampled once on a grid
//! `SPACING` apart, in tiles, and the solver reads a cubic through those samples (Catmull-Rom).
//! The world has nothing finer than a 2 m wavelength; the cubic follows that within 1% of its
//! height (0.1% at 4 m): under a millimetre and 0.2° for the world's relief, about what the
//! world's own `f32` coordinates round to this far from the origin. Where the ground bends hard
//! it is off by more (tested): 1.4 mm and 0.24° on a town curb (0.12 m up a 1 m ramp), 7.6 mm
//! and 1.2° on ledges harsher than any the world makes (2.8 m risers over 2.4 m; the world's are
//! at least 8 m across), both far less than the 0.5 m
//! mesh drawn there cuts off. A normal is taken as the world takes it, from heights a quarter
//! metre either side, so wheels lean the same way on the same slope.
//! Tiles nothing has been over for a while are forgotten; a point off every tile reads the world.

use glam::{DVec2, DVec3};

/// Grid spacing, m; also the step either side the normal is taken over, as `World::normal` does.
const SPACING: f64 = 0.25;
/// Cells along a tile's side.
const CELLS: i64 = 16;
/// Samples kept before a tile's first cell, and the row length with those after its last: the
/// cubic in a cell reads one sample before it and two after, and a normal reads the cubic one
/// sample either side.
const BEFORE: i64 = 2;
const SIDE: i64 = CELLS + BEFORE + 3;
/// Steps a tile is kept after nothing was last over it (2 s at 300 steps a second).
const FORGET: u64 = 600;
/// Tiles one area may ask for along each side, so a body flung far in a step cannot ask for
/// thousands; past it the area is left to the world itself.
const MOST_ACROSS: i64 = 8;
/// Tiles filled on one thread before more threads help.
const PER_THREAD: usize = 2;

type Key = (i64, i64);

struct Tile {
    key: Key,
    /// `SIDE` × `SIDE` heights, rows along x, from the sample `BEFORE` before the tile's corner.
    samples: Vec<f32>,
    /// The last step something was over it.
    seen: u64,
}

/// The sampled tiles, in key order.
#[derive(Default)]
pub struct Heights {
    tiles: Vec<Tile>,
    step: u64,
}

impl Heights {
    /// Samples `height` over the tiles under each of `areas` (boxes in x and z) not sampled yet,
    /// and forgets the tiles nothing has been over for `FORGET` steps. Each tile's samples depend
    /// only on where it is, so threads may fill them in any order.
    pub fn prepare(&mut self, height: &(dyn Fn(f32, f32) -> f32 + Sync), areas: &[(DVec2, DVec2)]) {
        self.step += 1;
        let mut wanted: Vec<Key> = Vec::new();
        for (lo, hi) in areas {
            let (a, b) = (key_of(*lo), key_of(*hi));
            if b.0 - a.0 >= MOST_ACROSS || b.1 - a.1 >= MOST_ACROSS {
                continue;
            }
            wanted.extend((a.0..=b.0).flat_map(|i| (a.1..=b.1).map(move |j| (i, j))));
        }
        wanted.sort_unstable();
        wanted.dedup();
        let mut missing = Vec::new();
        for key in wanted {
            match self.find(key) {
                Ok(i) => {
                    if let Some(t) = self.tiles.get_mut(i) {
                        t.seen = self.step;
                    }
                }
                Err(_) => missing.push(key),
            }
        }
        let step = self.step;
        self.tiles.retain(|t| t.seen + FORGET >= step);
        if missing.is_empty() {
            return;
        }
        let threads = crate::sets::borrego::cores()
            .min(missing.len().div_ceil(PER_THREAD))
            .max(1);
        let fill = |keys: &[Key]| -> Vec<Tile> {
            keys.iter().map(|&key| sample(key, height, step)).collect()
        };
        let filled: Vec<Tile> = if threads == 1 {
            fill(&missing)
        } else {
            std::thread::scope(|s| {
                // Tiles no thread could be started for are filled here.
                let jobs: Vec<Result<_, &[Key]>> = missing
                    .chunks(missing.len().div_ceil(threads))
                    .map(|keys| {
                        std::thread::Builder::new()
                            .spawn_scoped(s, move || fill(keys))
                            .map_err(|_| keys)
                    })
                    .collect();
                // A thread that panicked leaves its tiles to the world itself.
                jobs.into_iter()
                    .flat_map(|j| match j {
                        Ok(j) => j.join().unwrap_or_default(),
                        Err(keys) => fill(keys),
                    })
                    .collect()
            })
        };
        self.tiles.extend(filled);
        self.tiles.sort_unstable_by_key(|t| t.key);
    }

    fn find(&self, key: Key) -> Result<usize, usize> {
        self.tiles.binary_search_by_key(&key, |t| t.key)
    }

    /// The tile under (x, z) and the point in its samples' coordinates.
    fn under(&self, x: f64, z: f64) -> Option<(&Tile, f64, f64)> {
        let (gx, gz) = (x / SPACING, z / SPACING);
        let key = key_of(DVec2::new(x, z));
        let tile = self.tiles.get(self.find(key).ok()?)?;
        let u = gx - (key.0 * CELLS - BEFORE) as f64;
        let v = gz - (key.1 * CELLS - BEFORE) as f64;
        Some((tile, u, v))
    }

    /// The ground's height at (x, z), if a tile is there.
    pub fn height(&self, x: f64, z: f64) -> Option<f64> {
        let (tile, u, v) = self.under(x, z)?;
        tile.cubic(u, v)
    }

    /// The ground's height and unit normal at (x, z), if a tile is there: the cubic at the point
    /// and a sample either side of it, from the six by six samples around it read once.
    pub fn sample(&self, x: f64, z: f64) -> Option<(f64, DVec3)> {
        let (tile, u, v) = self.under(x, z)?;
        let (iu, iv) = (u.floor(), v.floor());
        let (wu, wv) = (weights(u - iu), weights(v - iv));
        let (iu, iv) = (iu as i64, iv as i64);
        if iu < 2 || iv < 2 || iu + 3 >= SIDE || iv + 3 >= SIDE {
            return None;
        }
        // Along each of the six rows: the cubic across at u, and at a sample either side.
        let mut at = [0.0; 6];
        let mut side = [0.0; 6];
        for (k, row) in (iv - 2..iv + 4).enumerate() {
            let start = usize::try_from(row * SIDE + iu - 2).ok()?;
            let mut s = [0.0; 6];
            for (to, h) in s.iter_mut().zip(tile.samples.get(start..start + 6)?) {
                *to = f64::from(*h);
            }
            let across =
                |shift: usize| -> f64 { s.iter().skip(shift).zip(wu).map(|(h, w)| h * w).sum() };
            if let (Some(a), Some(d)) = (at.get_mut(k), side.get_mut(k)) {
                *a = across(1);
                *d = across(2) - across(0);
            }
        }
        let down = |values: &[f64], shift: usize| -> f64 {
            values.iter().skip(shift).zip(wv).map(|(h, w)| h * w).sum()
        };
        let height = down(&at, 1);
        let dx = down(&side, 1);
        let dz = down(&at, 2) - down(&at, 0);
        let normal = DVec3::new(-dx, 2.0 * SPACING, -dz).normalize_or(DVec3::Y);
        Some((height, normal))
    }
}

fn key_of(p: DVec2) -> Key {
    let tile = SPACING * CELLS as f64;
    ((p.x / tile).floor() as i64, (p.y / tile).floor() as i64)
}

/// The tile at `key`, sampled from `height`.
fn sample(key: Key, height: &(dyn Fn(f32, f32) -> f32 + Sync), seen: u64) -> Tile {
    let (i0, j0) = (key.0 * CELLS - BEFORE, key.1 * CELLS - BEFORE);
    // Whole multiples of a quarter metre are exact in f32 out to a thousand kilometres.
    let samples = (0..SIDE)
        .flat_map(|j| (0..SIDE).map(move |i| (i, j)))
        .map(|(i, j)| {
            let (x, z) = ((i0 + i) as f64 * SPACING, (j0 + j) as f64 * SPACING);
            height(x as f32, z as f32)
        })
        .collect();
    Tile { key, samples, seen }
}

/// Catmull-Rom weights of the four samples around fraction `t` of the way through a cell.
fn weights(t: f64) -> [f64; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        0.5 * (-t3 + 2.0 * t2 - t),
        0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
        0.5 * (-3.0 * t3 + 4.0 * t2 + t),
        0.5 * (t3 - t2),
    ]
}

impl Tile {
    /// The cubic through the samples at (u, v), in samples from the first; None near the edge.
    fn cubic(&self, u: f64, v: f64) -> Option<f64> {
        let (iu, iv) = (u.floor(), v.floor());
        let (wu, wv) = (weights(u - iu), weights(v - iv));
        let (iu, iv) = (iu as i64, iv as i64);
        if iu < 1 || iv < 1 || iu + 2 >= SIDE || iv + 2 >= SIDE {
            return None;
        }
        let mut sum = 0.0;
        for (row, w) in (iv - 1..iv + 3).zip(wv) {
            let start = usize::try_from(row * SIDE + iu - 1).ok()?;
            let along: f64 = self
                .samples
                .get(start..start + 4)?
                .iter()
                .zip(wu)
                .map(|(h, w)| f64::from(*h) * w)
                .sum();
            sum += w * along;
        }
        Some(sum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seed::num::smoothstep;

    /// Relief at the world's finest wavelength (2 m), and longer, in a few directions.
    fn relief(x: f32, z: f32) -> f32 {
        let wave = |k: f32, dx: f32, dz: f32| (std::f32::consts::TAU / k * (x * dx + z * dz)).sin();
        120.0 + 0.1 * wave(2.0, 0.6, 0.8) + 0.4 * wave(4.0, -0.8, 0.6) + 3.0 * wave(37.0, 1.0, 0.0)
    }

    /// A sidewalk's curb as the town lays it: 0.12 m up over a 1 m rolled ramp, at a slant.
    fn curb(x: f32, z: f32) -> f32 {
        let d = 0.8 * x + 0.6 * z;
        40.0 + 0.12 * (smoothstep(3.0, 4.0, d) - smoothstep(-4.0, -3.0, d))
    }

    /// Ledges shaped as hard beds crop out on a hillside (world surface.rs `ledge`), but harsher
    /// than any the world makes: risers 0.3 of a 4 m tread, rising 2.8 m over 2.4 m of ground,
    /// where the world keeps each riser at least 8 m across or fades it flat.
    fn ledges(x: f32, z: f32) -> f32 {
        let coord = 0.5 * x + 0.1 * z;
        let (tread, riser) = (4.0, 0.3);
        let t = coord / tread;
        let f = t - t.floor();
        60.0 + 0.3 * x + tread * (smoothstep(0.85 - riser, 0.85, f) - f) * 0.7
    }

    /// The worst height (m) and normal (degrees) the cache is off `ground` by, near the origin
    /// where f32 coordinates are fine enough to judge a millimetre by. The world's normal is
    /// taken as `World::normal` takes it.
    fn worst(ground: &(dyn Fn(f32, f32) -> f32 + Sync)) -> (f64, f64) {
        let normal = |x: f32, z: f32| {
            let h = 0.25;
            let dx = ground(x + h, z) - ground(x - h, z);
            let dz = ground(x, z + h) - ground(x, z - h);
            glam::Vec3::new(-dx, 2.0 * h, -dz).normalize().as_dvec3()
        };
        let mut heights = Heights::default();
        let (lo, hi) = (DVec2::new(-9.0, -5.0), DVec2::new(6.0, 7.0));
        heights.prepare(ground, &[(lo, hi)]);
        let mut worst = (0.0f64, 0.0f64);
        for i in 0..300 {
            for j in 0..200 {
                let (x, z) = (lo.x + 0.0501 * f64::from(i), lo.y + 0.0601 * f64::from(j));
                let h = heights.height(x, z).unwrap_or(f64::NAN);
                let n = heights.sample(x, z).map_or(DVec3::ZERO, |(_, n)| n);
                let off = (h - f64::from(ground(x as f32, z as f32))).abs();
                let turn = n.angle_between(normal(x as f32, z as f32)).to_degrees();
                worst = (worst.0.max(off), worst.1.max(turn));
            }
        }
        println!("worst: {:.2} mm, {:.3}°", worst.0 * 1e3, worst.1);
        worst
    }

    #[test]
    fn the_sampled_ground_follows_the_world_within_a_millimetre_on_its_relief() {
        let (off, turn) = worst(&relief);
        assert!(off < 1e-3 && turn < 0.2, "{off} m, {turn}°");
    }

    #[test]
    fn the_sampled_ground_follows_curbs_and_ledges_within_their_bounds() {
        let (off, turn) = worst(&curb);
        assert!(off < 2.5e-3 && turn < 0.3, "curb: {off} m, {turn}°");
        let (off, turn) = worst(&ledges);
        assert!(off < 1e-2 && turn < 1.5, "ledges: {off} m, {turn}°");
    }

    #[test]
    fn ground_off_every_tile_is_left_to_the_world() {
        let mut heights = Heights::default();
        let at = DVec2::new(100.0, -40.0);
        heights.prepare(&relief, &[(at, at)]);
        assert!(heights.height(at.x, at.y).is_some());
        assert!(heights.sample(at.x + 3.0, at.y).is_some());
        assert!(heights.height(at.x + 10.0, at.y).is_none());
        // Nothing over it for long enough, it is forgotten.
        for _ in 0..=FORGET {
            heights.prepare(&relief, &[]);
        }
        assert!(heights.height(at.x, at.y).is_none());
    }
}
