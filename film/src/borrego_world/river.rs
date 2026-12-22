//! Rivers as lines. Water drains cell to cell, but a channel that keeps to a
//! 32 m grid is a staircase, so the bake's river cells only say where a river
//! goes. Each stretch becomes a polyline: smoothed, and set wandering where the
//! valley floor leaves it room. Near a line every cell keeps the vector to it,
//! which stays exact between cells however thin the river is, and the ground
//! around it is graded to the river's level so the water lies in a valley.

use crate::borrego_world::bake::{Grid, Routing, WORLD_SIZE};
use seed::Noise;
use seed::num::smoothstep;

/// Above this drainage area a channel holds a visible river, in m².
pub const RIVER_AREA: f32 = 4.0e6;
/// How far from a river the map reaches, in metres.
pub(crate) const REACH: f32 = 112.0;
/// Half the width of the widest river, metres.
pub(crate) const WIDEST_HALF: f32 = 40.0;
const SMOOTHING: u32 = 18;
/// Half-length of the stretch that stays pinned at each end of a reach.
const PINNED: f32 = 400.0;
const SEED: u64 = 451;

/// Per bake cell, for filtering between cells: the vector to the nearest river
/// line, that river's half width, and the distance. Filtering cannot make the
/// distance, and where two rivers share a cell it tells a real channel from the
/// false one the two opposite vectors would blend into.
pub struct RiverMap {
    pub texels: Vec<[f32; 4]>,
}

impl RiverMap {
    pub fn empty(cells: usize) -> Self {
        Self {
            texels: vec![[0.0; 4]; cells],
        }
    }
}

/// Discharge at about a metre of rain a year, bankfull ten times the mean:
/// width follows measured hydraulic geometry.
fn half_width(area: f32) -> f32 {
    (1.5 * (area * 3.2e-7).powf(0.45)).clamp(1.2, WIDEST_HALF)
}

#[derive(Clone, Copy)]
struct Point {
    x: f32,
    z: f32,
    /// Height of the valley floor here.
    level: f32,
    half: f32,
}

fn centre(i: usize, n: usize, cell: f32) -> (f32, f32) {
    (
        ((i % n) as f32 + 0.5) * cell - WORLD_SIZE * 0.5,
        ((i / n) as f32 + 0.5) * cell - WORLD_SIZE * 0.5,
    )
}

/// Walks river cells into stretches that run from a source or junction to the
/// next junction or the river's end, which all share their end cells.
fn reaches(wet: &[bool], height: &Grid, routing: &Routing, area: &Grid) -> Vec<Vec<Point>> {
    let n = height.size;
    let cell = WORLD_SIZE / n as f32;
    let receiver = |i: usize| routing.receiver.get(i).copied().unwrap_or(i as u32) as usize;
    let is_wet = |i: usize| wet.get(i).copied().unwrap_or(false);
    let mut inflow = vec![0u8; wet.len()];
    for i in (0..wet.len()).filter(|&i| is_wet(i)) {
        if let Some(count) = inflow.get_mut(receiver(i)).filter(|_| receiver(i) != i) {
            *count = count.saturating_add(1);
        }
    }
    let point = |i: usize, area: f32| {
        let (x, z) = centre(i, n, cell);
        Point {
            x,
            z,
            level: height.index(i).max(0.0),
            half: half_width(area),
        }
    };
    let mut out = Vec::new();
    for head in (0..wet.len()).filter(|&i| is_wet(i)) {
        let joins = inflow.get(head).copied().unwrap_or(0);
        if joins == 1 {
            continue;
        }
        let mut line = vec![point(head, area.index(head))];
        let mut at = head;
        loop {
            let next = receiver(at);
            if next == at {
                break;
            }
            line.push(point(next, area.index(at)));
            if !is_wet(next) || inflow.get(next).copied().unwrap_or(0) != 1 {
                break;
            }
            at = next;
        }
        grade(&mut line);
        if joins == 0 {
            // A stream starts as a trickle, not at full width.
            for (i, p) in line.iter_mut().enumerate() {
                p.half *= 0.4 + 0.6 * (i as f32 / 12.0).min(1.0);
            }
        }
        out.push(line);
    }
    out
}

/// Water only runs down, whatever the grid's heights made of the line. Bumps
/// are not left as flats behind them: the bed falls evenly from each low point
/// on the way down to the next.
fn grade(line: &mut [Point]) {
    let mut lowest = f32::MAX;
    let mut from = 0;
    let last = line.len().saturating_sub(1);
    for i in 0..line.len() {
        let here = line.get(i).map_or(lowest, |p| p.level);
        if here >= lowest && i < last {
            continue;
        }
        lowest = lowest.min(here);
        let start = line.get(from).map_or(lowest, |p| p.level);
        for (k, p) in line.iter_mut().enumerate().take(i + 1).skip(from) {
            p.level = start + (lowest - start) * (k - from) as f32 / (i - from).max(1) as f32;
        }
        from = i;
    }
}

/// One pass of a binomial filter; the ends stay where they are.
fn soften<T: Copy>(line: &mut [T], mix: impl Fn(T, T, T) -> T) {
    let mut before = None;
    for i in 1..line.len().saturating_sub(1) {
        let (Some(&here), Some(&next)) = (line.get(i), line.get(i + 1)) else {
            break;
        };
        let last = before.or(line.first().copied()).unwrap_or(here);
        before = Some(here);
        if let Some(slot) = line.get_mut(i) {
            *slot = mix(last, here, next);
        }
    }
}

/// Moves a smoothed line sideways, as far as the valley allows: rivers wander
/// over a plain and stay put in a gorge. Both ends stay on their junctions.
fn wander(line: &mut [Point], height: &Grid, id: u32) {
    let n = height.size;
    let cell = WORLD_SIZE / n as f32;
    let ground = |x: f32, z: f32| {
        let (gx, gz) = ((x + WORLD_SIZE * 0.5) / cell, (z + WORLD_SIZE * 0.5) / cell);
        height.at(gx as i64, gz as i64)
    };
    let mut along = Vec::with_capacity(line.len());
    let mut total = 0.0;
    let mut last = line.first().copied();
    for p in line.iter() {
        if let Some(l) = last {
            total += ((p.x - l.x).powi(2) + (p.z - l.z).powi(2)).sqrt();
        }
        last = Some(*p);
        along.push(total);
    }
    let half = line.get(line.len() / 2).map_or(2.0, |p| p.half);
    let wavelength = 340.0 + 30.0 * half;
    let at = |i: isize| {
        line.get(i.clamp(0, line.len() as isize - 1) as usize)
            .copied()
    };
    let mut sideways = vec![(0.0f32, 0.0f32); line.len()];
    for (i, (slot, &s)) in sideways.iter_mut().zip(&along).enumerate() {
        let i = i as isize;
        let (Some(a), Some(b), Some(p)) = (at(i - 6), at(i + 6), at(i)) else {
            continue;
        };
        let (dx, dz) = (b.x - a.x, b.z - a.z);
        let length = (dx * dx + dz * dz).sqrt().max(1.0);
        let slope = (a.level - b.level) / length;
        let plain = 1.0 - smoothstep(0.002, 0.02, slope);
        let room = plain * (90.0 + 16.0 * p.half).min(360.0);
        let swing = 0.62 * Noise::value(0, SEED).at(s / wavelength, id as f32 * 3.1)
            + 0.38 * Noise::value(0, SEED + 1).at(s / (wavelength * 0.37), id as f32 * 3.1);
        let ends = smoothstep(0.0, PINNED, s) * smoothstep(0.0, PINNED, total - s);
        let offset = room * 1.6 * swing * ends;
        let (nx, nz) = (-dz / length, dx / length);
        // Never up a valley wall.
        let rise = ground(p.x + nx * offset, p.z + nz * offset) - p.level;
        let held = offset * (4.0 / (rise + 1.0).max(4.0));
        *slot = (nx * held, nz * held);
    }
    for _ in 0..8 {
        soften(&mut sideways, |a, b, c| {
            (
                (a.0 + 2.0 * b.0 + c.0) * 0.25,
                (a.1 + 2.0 * b.1 + c.1) * 0.25,
            )
        });
    }
    for (p, (dx, dz)) in line.iter_mut().zip(sideways) {
        p.x += dx;
        p.z += dz;
    }
}

/// What the nearest river line says about one cell.
#[derive(Clone, Copy)]
struct Near {
    distance: f32,
    to: (f32, f32),
    half: f32,
    level: f32,
}

fn rasterise(lines: &[Vec<Point>], n: usize) -> Vec<Near> {
    let cell = WORLD_SIZE / n as f32;
    let far = Near {
        distance: f32::MAX,
        to: (0.0, 0.0),
        half: 0.0,
        level: 0.0,
    };
    let mut near = vec![far; n * n];
    let span = (REACH / cell).ceil() as i64 + 1;
    for line in lines {
        for pair in line.windows(2) {
            let [a, b] = pair else {
                continue;
            };
            let (dx, dz) = (b.x - a.x, b.z - a.z);
            let squared = (dx * dx + dz * dz).max(1e-3);
            let (gx, gz) = (
                ((a.x + b.x) * 0.5 + WORLD_SIZE * 0.5) / cell,
                ((a.z + b.z) * 0.5 + WORLD_SIZE * 0.5) / cell,
            );
            for z in (gz as i64 - span).max(0)..=(gz as i64 + span).min(n as i64 - 1) {
                for x in (gx as i64 - span).max(0)..=(gx as i64 + span).min(n as i64 - 1) {
                    let i = z as usize * n + x as usize;
                    let (cx, cz) = centre(i, n, cell);
                    let t = (((cx - a.x) * dx + (cz - a.z) * dz) / squared).clamp(0.0, 1.0);
                    let to = (a.x + dx * t - cx, a.z + dz * t - cz);
                    let distance = (to.0 * to.0 + to.1 * to.1).sqrt();
                    if let Some(slot) = near
                        .get_mut(i)
                        .filter(|s| distance < s.distance && distance < REACH)
                    {
                        *slot = Near {
                            distance,
                            to,
                            half: a.half + (b.half - a.half) * t,
                            level: a.level + (b.level - a.level) * t,
                        };
                    }
                }
            }
        }
    }
    near
}

/// Turns `wet` river cells into river lines, grades the ground to them, and
/// returns the map. `kept` cells, lakes, keep their beds.
pub fn lay(
    height: &mut Grid,
    routing: &Routing,
    area: &Grid,
    wet: &[bool],
    kept: &[bool],
) -> RiverMap {
    let n = height.size;
    let mut lines = reaches(wet, height, routing, area);
    for (id, line) in lines.iter_mut().enumerate() {
        for _ in 0..SMOOTHING {
            soften(line, |a, b, c| Point {
                x: (a.x + 2.0 * b.x + c.x) * 0.25,
                z: (a.z + 2.0 * b.z + c.z) * 0.25,
                ..b
            });
        }
        wander(line, height, id as u32);
    }
    let near = rasterise(&lines, n);
    let mut map = RiverMap::empty(n * n);
    for (i, (cell, texel)) in near.iter().zip(&mut map.texels).enumerate() {
        if cell.half <= 0.0 {
            continue;
        }
        *texel = [cell.to.0, cell.to.1, cell.half, cell.distance];
        let h = height.index(i);
        if h > 0.0 && !kept.get(i).copied().unwrap_or(false) {
            let floor = cell.half + 4.0;
            let open = smoothstep(floor, floor + 24.0, cell.distance);
            height.put(i, cell.level + (h - cell.level) * open);
        }
    }
    map
}
