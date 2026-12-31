//! The ground the war is fought on: Europe cut into cells of about 25 km on
//! a grid with six neighbours, so that a front has no favourite direction.
//! Height, coast and rivers are real; the railways are laid here, by least
//! effort between neighbouring cities.

use super::cities::{CAPITALS, CITIES, STRAITS};
use super::field::Field;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const W: usize = 156;
pub const H: usize = 104;
pub const WEST_EDGE: f32 = -11.0;
pub const NORTH_EDGE: f32 = 62.0;
pub const DLON: f32 = 0.36;
pub const DLAT: f32 = 0.27;
/// About how far it is from a cell to the next.
pub const CELL_KM: f32 = 27.0;
pub const NONE: u16 = u16::MAX;
/// The seventh neighbour is across a strait.
pub const SIDES: usize = 7;
/// Cells to a block, along and down: what intelligence is counted in.
pub const BLOCK: usize = 4;
pub const BW: usize = W / BLOCK;
pub const BH: usize = H / BLOCK;

/// Where the real Earth comes from.
pub trait Ground {
    /// Metres; below nothing is said of the sea.
    fn height(&self, lat: f32, lon: f32) -> f32;
    fn dry(&self, lat: f32, lon: f32) -> bool;
    /// Each as (latitude, longitude) along its course.
    fn rivers(&self) -> Vec<Vec<(f32, f32)>>;
}

#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub x: u8,
    pub y: u8,
    pub near: [u16; SIDES],
    /// Bit `d`: a great river runs between this cell and `near[d]`.
    pub river: u8,
    /// 0 is plain, 1 is high mountain.
    pub rough: f32,
    /// How hard winter and mud bite here, 0 to 1.
    pub cold: f32,
    pub wet: f32,
    pub rail: bool,
    /// Which city's country it is.
    pub region: u8,
    /// The city standing on it, or `u8::MAX`.
    pub city: u8,
    pub height: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct City {
    pub name: &'static str,
    pub cell: u16,
    pub points: f32,
    pub owner: u8,
    pub capital: bool,
}

#[derive(Clone, Debug)]
pub struct Land {
    pub cells: Vec<Cell>,
    /// Cell number by grid place, `NONE` at sea.
    pub grid: Vec<u16>,
    pub cities: Vec<City>,
    /// The cell of each power's capital.
    pub capitals: [u16; 8],
}

const NOWHERE: Cell = Cell {
    x: 0,
    y: 0,
    near: [NONE; SIDES],
    river: 0,
    rough: 1.0,
    cold: 0.0,
    wet: 0.0,
    rail: false,
    region: 0,
    city: u8::MAX,
    height: 0.0,
};

/// The grid place beside another, the way `d` (0 is east, then clockwise).
fn beside(x: i32, y: i32, d: usize) -> (i32, i32) {
    let odd = y & 1;
    match d {
        0 => (x + 1, y),
        1 => (x + odd, y + 1),
        2 => (x + odd - 1, y + 1),
        3 => (x - 1, y),
        4 => (x + odd - 1, y - 1),
        _ => (x + odd, y - 1),
    }
}

/// The same side seen from the other cell.
pub fn facing(d: usize) -> usize {
    if d < 6 { (d + 3) % 6 } else { d }
}

pub fn place(x: f32, y: f32) -> (f32, f32) {
    (NORTH_EDGE - (y + 0.5) * DLAT, WEST_EDGE + (x + 0.5) * DLON)
}

/// The middle of a grid place as (latitude, longitude).
fn middle(x: usize, y: usize) -> (f32, f32) {
    place(x as f32 + 0.5 * (y & 1) as f32, y as f32)
}

fn crosses(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)) -> bool {
    let turn = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    (turn(a, b, c) > 0.0) != (turn(a, b, d) > 0.0) && (turn(c, d, a) > 0.0) != (turn(c, d, b) > 0.0)
}

impl Land {
    pub fn build(ground: &dyn Ground) -> Result<Land, String> {
        let mut cells: Vec<Cell> = Vec::new();
        let mut grid = vec![NONE; W * H];
        for y in 0..H {
            for x in 0..W {
                let (lat, lon) = middle(x, y);
                let around = [(0.0, 0.0), (0.09, 0.0), (-0.09, 0.0), (0.0, 0.12), (0.0, -0.12), (0.09, 0.12), (-0.09, -0.12)];
                let dry = around.iter().filter(|(a, b)| ground.dry(lat + a, lon + b)).count();
                if dry < 4 {
                    continue;
                }
                let heights = around.map(|(a, b)| ground.height(lat + a, lon + b).max(0.0));
                let mean = heights.iter().sum::<f32>() / 7.0;
                let (low, high) = heights.iter().fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
                let rough = ((high - low) / 1100.0 + (mean - 250.0).max(0.0) / 2200.0).clamp(0.0, 1.0);
                let east = ((lon - 12.0) / 26.0).clamp(0.0, 1.0);
                let north = ((lat - 43.0) / 14.0).clamp(0.0, 1.0);
                if let Some(slot) = grid.get_mut(y * W + x) {
                    *slot = cells.len() as u16;
                }
                cells.push(Cell {
                    x: x as u8,
                    y: y as u8,
                    rough,
                    cold: (0.25 * north + 0.75 * north * east + 0.6 * rough).min(1.0),
                    wet: ((0.25 + 0.75 * east) * (0.4 + 0.6 * north) * (1.0 - rough)).clamp(0.0, 1.0),
                    height: mean,
                    ..NOWHERE
                });
            }
        }
        let mut land = Land { cells, grid, cities: Vec::new(), capitals: [NONE; 8] };
        land.join();
        land.settle()?;
        land.join();
        land.ferries();
        land.water(&ground.rivers());
        land.borders();
        land.rails();
        Ok(land)
    }

    fn slot(&self, x: i32, y: i32) -> u16 {
        if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
            return NONE;
        }
        self.grid.get(y as usize * W + x as usize).copied().unwrap_or(NONE)
    }

    fn join(&mut self) {
        for i in 0..self.cells.len() {
            let c = self.cell(i);
            let mut near = [NONE; SIDES];
            for (d, n) in near.iter_mut().take(6).enumerate() {
                let (x, y) = beside(i32::from(c.x), i32::from(c.y), d);
                *n = self.slot(x, y);
            }
            if let Some(c) = self.cells.get_mut(i) {
                c.near = near;
            }
        }
    }

    /// Gives every cell to the city it reaches with least effort, and drops
    /// the land no city reaches (Africa, the far islands): it is not played.
    fn settle(&mut self) -> Result<(), String> {
        let mut seats = Vec::new();
        for (name, lat, lon, points, owner) in CITIES {
            let cell = self.nearest(*lat, *lon).ok_or_else(|| format!("{name} is at sea"))?;
            seats.push(City { name, cell: cell as u16, points: *points, owner: *owner, capital: CAPITALS.contains(name) });
        }
        let starts: Vec<(usize, f32)> = seats.iter().map(|c| (usize::from(c.cell), 0.0)).collect();
        let (_, from) = self.reach(&starts, 26.0, &|_, _, c: &Cell| 1.0 + 3.0 * c.rough);
        let kept: Vec<usize> = (0..self.cells.len()).filter(|i| from.at(*i) != NONE).collect();
        let mut renamed = vec![NONE; self.cells.len()];
        for (new, old) in kept.iter().enumerate() {
            if let Some(r) = renamed.get_mut(*old) {
                *r = new as u16;
            }
        }
        for g in &mut self.grid {
            *g = renamed.get(usize::from(*g)).copied().unwrap_or(NONE);
        }
        self.cells = kept.iter().map(|i| self.cell(*i)).collect();
        for (k, city) in seats.iter_mut().enumerate() {
            city.cell = renamed.get(usize::from(city.cell)).copied().unwrap_or(NONE);
            if let Some(c) = self.cells.get_mut(usize::from(city.cell)) {
                if c.city != u8::MAX {
                    return Err(format!("{} stands on another city", city.name));
                }
                c.city = k as u8;
            }
            if let Some(slot) = CAPITALS.iter().position(|n| *n == city.name).and_then(|p| self.capitals.get_mut(p)) {
                *slot = city.cell;
            }
        }
        self.cities = seats;
        Ok(())
    }

    fn ferries(&mut self) {
        for ((alat, alon), (blat, blon)) in STRAITS {
            let (Some(a), Some(b)) = (self.nearest(*alat, *alon), self.nearest(*blat, *blon)) else { continue };
            if a == b || self.near(a).any(|(_, j)| j == b) {
                continue;
            }
            for (from, to) in [(a, b), (b, a)] {
                if let Some(n) = self.cells.get_mut(from).and_then(|c| c.near.get_mut(6)) {
                    *n = to as u16;
                }
            }
        }
    }

    fn water(&mut self, rivers: &[Vec<(f32, f32)>]) {
        for river in rivers {
            for pair in river.windows(2) {
                let [a, b] = pair else { continue };
                let Some(at) = self.nearest_within((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5, 3) else { continue };
                let mut close = vec![at];
                for _ in 0..2 {
                    let more: Vec<usize> = close.iter().flat_map(|i| self.near(*i).map(|(_, j)| j)).collect();
                    close.extend(more);
                    close.sort_unstable();
                    close.dedup();
                }
                for i in close {
                    let here = self.latlon(i);
                    for (d, j) in self.near(i).collect::<Vec<_>>() {
                        if d < 6 && crosses(here, self.latlon(j), *a, *b) {
                            for (cell, side) in [(i, d), (j, facing(d))] {
                                if let Some(c) = self.cells.get_mut(cell) {
                                    c.river |= 1 << side;
                                }
                            }
                        }
                    }
                }
            }
        }
        // Ferries are waters too.
        for c in &mut self.cells {
            if c.near.get(6).is_some_and(|n| *n != NONE) {
                c.river |= 1 << 6;
            }
        }
    }

    fn borders(&mut self) {
        let starts: Vec<(usize, f32)> = self.cities.iter().map(|c| (usize::from(c.cell), 3.0 - 0.5 * c.points)).collect();
        // Across water and up mountains is dear, so borders come to lie there.
        let (_, from) = self.reach(&starts, f32::MAX, &|d, a: &Cell, b: &Cell| {
            1.0 + 5.0 * a.rough.max(b.rough) + if a.river & (1 << d) != 0 { 2.0 } else { 0.0 } + if d == 6 { 60.0 } else { 0.0 }
        });
        let mut region = vec![0u8; self.cells.len()];
        for (i, r) in region.iter_mut().enumerate() {
            let mut at = i;
            while from.at(at) != at as u16 && from.at(at) != NONE {
                at = usize::from(from.at(at));
            }
            *r = self.cell(at).city;
        }
        for (c, r) in self.cells.iter_mut().zip(region) {
            c.region = if r == u8::MAX { 0 } else { r };
        }
    }

    fn rails(&mut self) {
        let n = self.cities.len();
        let mut pairs = vec![false; n * n];
        for i in 0..self.cells.len() {
            for (_, j) in self.near(i) {
                let (a, b) = (usize::from(self.cell(i).region), usize::from(self.cell(j).region));
                if a < b && let Some(p) = pairs.get_mut(a * n + b) {
                    *p = true;
                }
            }
        }
        let cities = self.cities.clone();
        for (a, city) in cities.iter().enumerate() {
            let start = [(usize::from(city.cell), 0.0)];
            let (_, from) = self.reach(&start, f32::MAX, &|d, _, c: &Cell| {
                (if c.rail { 0.6 } else { 1.0 }) + 7.0 * c.rough * c.rough + if d == 6 { 6.0 } else { 0.0 }
            });
            for (b, other) in cities.iter().enumerate() {
                if !pairs.get(a * n + b).copied().unwrap_or(false) {
                    continue;
                }
                let mut at = usize::from(other.cell);
                for _ in 0..400 {
                    if let Some(c) = self.cells.get_mut(at) {
                        c.rail = true;
                    }
                    let next = from.at(at);
                    if next == NONE || usize::from(next) == at {
                        break;
                    }
                    at = usize::from(next);
                }
            }
        }
    }

    /// Least effort from some cells to all: the effort, and the cell each was
    /// reached from (itself for a start, `NONE` if never).
    pub fn reach(&self, starts: &[(usize, f32)], most: f32, step: &dyn Fn(usize, &Cell, &Cell) -> f32) -> (Field<f32>, Field<u16>) {
        let n = self.cells.len();
        let (mut far, mut from) = (Field::new(n, f32::MAX), Field::new(n, NONE));
        let mut heap = BinaryHeap::new();
        for (i, d) in starts {
            if *d < far.at(*i) && *i < n {
                far.set(*i, *d);
                from.set(*i, *i as u16);
                heap.push(Reverse(((d.max(0.0) * 256.0) as u32, *i as u16)));
            }
        }
        while let Some(Reverse((key, i))) = heap.pop() {
            let i = usize::from(i);
            let here = far.at(i);
            if key > (here.max(0.0) * 256.0) as u32 {
                continue;
            }
            let c = self.cell(i);
            for (d, j) in self.near(i) {
                let there = here + step(d, &c, &self.cell(j));
                if there < far.at(j) && there <= most {
                    far.set(j, there);
                    from.set(j, i as u16);
                    heap.push(Reverse(((there.max(0.0) * 256.0) as u32, j as u16)));
                }
            }
        }
        (far, from)
    }

    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    #[inline]
    pub fn cell(&self, i: usize) -> Cell {
        self.cells.get(i).copied().unwrap_or(NOWHERE)
    }

    /// The neighbours of a cell and the side each is on.
    #[inline]
    pub fn near(&self, i: usize) -> impl Iterator<Item = (usize, usize)> + use<> {
        let near = self.cells.get(i).map_or([NONE; SIDES], |c| c.near);
        near.into_iter().enumerate().filter(|(_, j)| *j != NONE).map(|(d, j)| (d, usize::from(j)))
    }

    pub fn latlon(&self, i: usize) -> (f32, f32) {
        let c = self.cell(i);
        middle(usize::from(c.x), usize::from(c.y))
    }

    pub fn block(&self, i: usize) -> usize {
        let c = self.cell(i);
        usize::from(c.y) / BLOCK * BW + usize::from(c.x) / BLOCK
    }

    /// Steps between two cells, as the crow flies.
    pub fn far(&self, a: usize, b: usize) -> f32 {
        let (a, b) = (self.cell(a), self.cell(b));
        let x = |c: Cell| f32::from(c.x) + 0.5 * f32::from(c.y & 1);
        let (dx, dy) = (x(a) - x(b), f32::from(a.y) - f32::from(b.y));
        (dx * dx + dy * dy).sqrt()
    }

    /// The played cell at a place, or none at sea.
    pub fn at(&self, lat: f32, lon: f32) -> Option<usize> {
        self.nearest_within(lat, lon, 1).filter(|i| {
            let (a, b) = self.latlon(*i);
            (a - lat).abs() < DLAT && (b - lon).abs() < DLON
        })
    }

    pub fn nearest(&self, lat: f32, lon: f32) -> Option<usize> {
        self.nearest_within(lat, lon, 5)
    }

    fn nearest_within(&self, lat: f32, lon: f32, most: i32) -> Option<usize> {
        let y = ((NORTH_EDGE - lat) / DLAT - 0.5).round() as i32;
        let x = ((lon - WEST_EDGE) / DLON - 0.5 - 0.5 * (y & 1) as f32).round() as i32;
        let mut best: Option<(f32, usize)> = None;
        for dy in -most..=most {
            for dx in -most..=most {
                let i = self.slot(x + dx, y + dy);
                if i == NONE {
                    continue;
                }
                let (a, b) = self.latlon(usize::from(i));
                let d = ((a - lat) / DLAT) * ((a - lat) / DLAT) + ((b - lon) / DLON) * ((b - lon) / DLON);
                if best.is_none_or(|(w, _)| d < w) {
                    best = Some((d, usize::from(i)));
                }
            }
        }
        best.map(|(_, i)| i)
    }

    /// The cells under a stroke, in order, each once in a row.
    pub fn stroke(&self, points: &[(f32, f32)]) -> Vec<u16> {
        let mut made: Vec<u16> = Vec::new();
        let mut put = |p: (f32, f32)| {
            if let Some(i) = self.at(p.0, p.1)
                && made.last() != Some(&(i as u16))
            {
                made.push(i as u16);
            }
        };
        if let [only] = points {
            put(*only);
        }
        for pair in points.windows(2) {
            let [a, b] = pair else { continue };
            let steps = (((a.0 - b.0) / DLAT).abs().max(((a.1 - b.1) / DLON).abs()) * 2.0).ceil().max(1.0);
            for k in 0..=steps as usize {
                let t = k as f32 / steps;
                put((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            }
        }
        made
    }
}
