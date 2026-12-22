//! The world bake: an island's last few million years, run once per seed.
//!
//! The story in `geology.rs` pushes rock up and builds lava; rivers carve it.
//! Each step routes water over the land, sums drainage, then solves stream
//! power with deposition (Yuan 2019): `dh/dt = U + C - K(rock) A^m S + G qs/A`.
//! Rock read from the event list sets how fast rivers cut, how steep slopes
//! stand and how much soil creeps, so hard beds make cliffs and soft beds make
//! valleys. Coarse grids run the old part of the story and are refined.

use crate::borrego_world::World;
use crate::borrego_world::climate::{self, Weather};
use crate::borrego_world::geology::{self, Rows, Story, rock_at};
use seed::Noise;
use seed::num::smoothstep;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// World edge length in metres.
pub const WORLD_SIZE: f32 = 65_536.0;
/// Final bake resolution, in cells per side.
pub const BAKE_SIZE: usize = 2048;
const AREA_EXPONENT: f32 = 0.45;
/// River erodibility of sandstone, per thousand years.
const ERODIBILITY: f32 = 1.0 / 60.0;
/// Yuan's deposition coefficient: 0 removes all sediment, 1 is sand and gravel.
const DEPOSITION: f32 = 1.0;
/// How much faster rivers cut loose sediment than sandstone.
const SEDIMENT_ERODIBILITY: f32 = 2.0;
/// Loose debris stands at about 35 degrees.
const TALUS: f32 = 0.7;
/// Above this drainage area a cell is a channel, in m².
const CHANNEL: f32 = 1.0e6;
/// Soil creep, m² per thousand years.
const CREEP: f32 = 10.0;
/// Share of the difference between two wet neighbours that evens out in a step.
const WATER_SPREAD: f32 = 0.2;
/// Steepest face of sediment building out under water.
const FORESET: f32 = 0.04;
/// Passes of `round_hills`: each spreads a crease over about half a cell more.
const HILL_ROUNDING: u32 = 8;
/// How far a cell's dice can lean its water, see `route`.
const GRAIN: f32 = 0.6;
/// How much faster floods strip ground no plants hold than ground roots bind.
const BARE_ERODIBILITY: f32 = 1.0;
/// The range crest the first stage is scaled to reach, in metres.
const CREST: f32 = 1_980.0;
/// The height magma can reach, in metres.
const MAGMA_HEAD: f32 = 2_600.0;
/// Lava floor where no lava ever fell.
const NO_LAVA: f32 = 1.0e6;

/// Square grid of `f32`. Reads clamp to the edge, so no access can panic.
#[derive(Clone)]
pub struct Grid {
    pub size: usize,
    pub data: Vec<f32>,
}

impl Grid {
    pub fn new(size: usize) -> Self {
        Self {
            size,
            data: vec![0.0; size * size],
        }
    }

    pub fn at(&self, x: i64, z: i64) -> f32 {
        let last = self.size as i64 - 1;
        let index = z.clamp(0, last) as usize * self.size + x.clamp(0, last) as usize;
        self.data.get(index).copied().unwrap_or(0.0)
    }

    pub fn index(&self, i: usize) -> f32 {
        self.data.get(i).copied().unwrap_or(0.0)
    }

    pub fn put(&mut self, i: usize, value: f32) {
        if let Some(cell) = self.data.get_mut(i) {
            *cell = value;
        }
    }

    fn add(&mut self, i: usize, value: f32) {
        if let Some(cell) = self.data.get_mut(i) {
            *cell += value;
        }
    }

    fn upsampled(&self) -> Self {
        let mut out = Self::new(self.size * 2);
        let n = out.size;
        rows(&mut out.data, n, |z, row| {
            for (x, cell) in row.iter_mut().enumerate() {
                let (sx, sz) = (x as f32 * 0.5 - 0.25, z as f32 * 0.5 - 0.25);
                let (ix, iz) = (sx.floor() as i64, sz.floor() as i64);
                let (tx, tz) = (sx - sx.floor(), sz - sz.floor());
                let top = self.at(ix, iz) * (1.0 - tx) + self.at(ix + 1, iz) * tx;
                let bottom = self.at(ix, iz + 1) * (1.0 - tx) + self.at(ix + 1, iz + 1) * tx;
                *cell = top * (1.0 - tz) + bottom * tz;
            }
        });
        out
    }

    /// Twice the size by nearest cell, for values that must not be blended.
    fn doubled(&self) -> Self {
        let mut out = Self::new(self.size * 2);
        rows(&mut out.data, self.size * 2, |z, row| {
            for (x, cell) in row.iter_mut().enumerate() {
                *cell = self.at(x as i64 / 2, z as i64 / 2);
            }
        });
        out
    }
}

/// Runs `job` on each row of an `n`-wide buffer, spread over threads.
pub fn rows<T: Send>(data: &mut [T], n: usize, job: impl Fn(usize, &mut [T]) + Sync) {
    // One core is left for whatever else the machine is doing.
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .saturating_sub(1)
        .clamp(1, 8);
    let per_thread = (data.len() / n.max(1)).div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (t, block) in data.chunks_mut(per_thread * n).enumerate() {
            let job = &job;
            scope.spawn(move || {
                for (i, row) in block.chunks_mut(n).enumerate() {
                    job(t * per_thread + i, row);
                }
            });
        }
    });
}

const NEIGHBOURS: [(i64, i64, f32); 8] = [
    (1, 0, 1.0),
    (-1, 0, 1.0),
    (0, 1, 1.0),
    (0, -1, 1.0),
    (1, 1, std::f32::consts::SQRT_2),
    (-1, 1, std::f32::consts::SQRT_2),
    (1, -1, std::f32::consts::SQRT_2),
    (-1, -1, std::f32::consts::SQRT_2),
];

pub struct Routing {
    /// Cells with every receiver before its donors.
    pub order: Vec<u32>,
    /// Where each cell drains to. A root drains to itself.
    pub receiver: Vec<u32>,
    /// Distance to the receiver in metres.
    pub length: Grid,
    /// Water surface: ground height, or the level of the lake or sea over it.
    pub level: Grid,
}

/// Water runs down the steepest neighbour from every cell, as dice from `roll`
/// lean it: over many steps it tries all the ways down a slope, as real water
/// does, instead of etching the same eight directions into the land in ruled
/// lines and herringbones. The dice change every step and have no pattern of
/// their own, or the land would take that up instead. A walk up from the outlets
/// reaches most of the map at once; only what drains into a pit needs the
/// priority queue, which finds each lake's level and its way out.
pub fn route(height: &Grid, cell: f32, roll: u32) -> Routing {
    let n = height.size;
    let total = n * n;
    let mut receiver: Vec<u32> = (0..total as u32).collect();
    let mut length = Grid::new(n);
    let mut level = height.clone();
    for value in &mut level.data {
        *value = value.max(0.0);
    }
    let mut donors = vec![0u32; total + 1];
    let mut roots = Vec::new();
    for i in 0..total {
        let (x, z) = ((i % n) as i64, (i / n) as i64);
        if x == 0 || z == 0 || x == n as i64 - 1 || z == n as i64 - 1 {
            roots.push(i as u32);
            continue;
        }
        let here = height.index(i);
        let dice = seed::cell(u64::from(roll), 0, x, z);
        let lean_x = GRAIN * ((dice & 0xffff) as f32 / 32_768.0 - 1.0);
        let lean_z = GRAIN * (((dice >> 16) & 0xffff) as f32 / 32_768.0 - 1.0);
        let (mut steepest, mut target, mut dist) = (0.0, i, 0.0);
        for (dx, dz, step) in NEIGHBOURS {
            let j = ((z + dz) * n as i64 + x + dx) as usize;
            let lean = (1.0 + (dx as f32 * lean_x + dz as f32 * lean_z) / step).max(0.15);
            let slope = (here - height.index(j)) / step * lean;
            if slope > steepest {
                (steepest, target, dist) = (slope, j, step);
            }
        }
        if target != i {
            if let Some(r) = receiver.get_mut(i) {
                *r = target as u32;
            }
            length.put(i, dist * cell);
            if let Some(count) = donors.get_mut(target + 1) {
                *count += 1;
            }
        } else if here <= 0.0 {
            roots.push(i as u32);
        }
    }
    let mut sum = 0;
    for count in &mut donors {
        sum += *count;
        *count = sum;
    }
    let mut lists = vec![0u32; sum as usize];
    let mut cursor = donors.clone();
    for (i, &r) in receiver.iter().enumerate() {
        if r as usize != i
            && let Some(at) = cursor.get_mut(r as usize)
        {
            if let Some(slot) = lists.get_mut(*at as usize) {
                *slot = i as u32;
            }
            *at += 1;
        }
    }
    let mut order = Vec::with_capacity(total);
    let mut seen = vec![false; total];
    for &root in &roots {
        order.push(root);
        if let Some(s) = seen.get_mut(root as usize) {
            *s = true;
        }
    }
    let mut next = 0;
    while let Some(&i) = order.get(next) {
        next += 1;
        let from = donors.get(i as usize).copied().unwrap_or(0) as usize;
        let to = donors.get(i as usize + 1).copied().unwrap_or(0) as usize;
        for &j in lists.get(from..to).unwrap_or(&[]) {
            if let Some(s) = seen.get_mut(j as usize) {
                *s = true;
            }
            order.push(j);
        }
    }
    if order.len() < total {
        let mut heap = BinaryHeap::new();
        for z in 1..n as i64 - 1 {
            for x in 1..n as i64 - 1 {
                let i = z as usize * n + x as usize;
                if seen.get(i).copied().unwrap_or(true) {
                    continue;
                }
                for (dx, dz, _) in NEIGHBOURS {
                    let j = ((z + dz) * n as i64 + x + dx) as usize;
                    if seen.get(j).copied().unwrap_or(false) {
                        heap.push(Reverse((level.index(j).to_bits(), j as u32)));
                    }
                }
            }
        }
        while let Some(Reverse((bits, i))) = heap.pop() {
            let surface = f32::from_bits(bits);
            let (x, z) = ((i as usize % n) as i64, (i as usize / n) as i64);
            for (dx, dz, step) in NEIGHBOURS {
                let (nx, nz) = (x + dx, z + dz);
                if nx < 0 || nz < 0 || nx >= n as i64 || nz >= n as i64 {
                    continue;
                }
                let j = nz as usize * n + nx as usize;
                let Some(s) = seen.get_mut(j).filter(|s| !**s) else {
                    continue;
                };
                *s = true;
                let lake = level.index(j).max(surface + 1e-3);
                level.put(j, lake);
                if let Some(r) = receiver.get_mut(j) {
                    *r = i;
                }
                length.put(j, step * cell);
                order.push(j as u32);
                heap.push(Reverse((lake.to_bits(), j as u32)));
            }
        }
    }
    Routing {
        order,
        receiver,
        length,
        level,
    }
}

/// Upstream area of every cell, in m².
pub fn drainage(routing: &Routing, n: usize, cell: f32) -> Grid {
    gathered(routing, n, cell, |_| 1.0)
}

/// Upstream area of every cell, each upstream cell counted by `share` of its
/// area: what flows there, in square metres of a wet climate's runoff.
fn gathered(routing: &Routing, n: usize, cell: f32, share: impl Fn(usize) -> f32) -> Grid {
    let mut area = Grid::new(n);
    for (i, a) in area.data.iter_mut().enumerate() {
        *a = cell * cell * share(i);
    }
    for &i in routing.order.iter().rev() {
        let r = routing.receiver.get(i as usize).copied().unwrap_or(i);
        if r != i {
            area.add(r as usize, area.index(i as usize));
        }
    }
    area
}

/// The state of the land while the story runs.
struct Land {
    height: Grid,
    /// Rock uplift so far, in metres.
    risen: Grid,
    sediment: Grid,
    /// Where lava first landed, in the rock frame.
    lava_floor: Grid,
    /// Material id of the bedrock at the surface.
    rock: Vec<u8>,
}

impl Land {
    fn new(n: usize, story: &Story) -> Self {
        let cell = WORLD_SIZE / n as f32;
        let mut height = Grid::new(n);
        rows(&mut height.data, n, |z, row| {
            for (x, h) in row.iter_mut().enumerate() {
                let (wx, wz) = world(x, z, cell);
                *h = story.crust(wx, wz);
            }
        });
        let mut lava_floor = Grid::new(n);
        lava_floor.data.fill(NO_LAVA);
        Self {
            height,
            risen: Grid::new(n),
            sediment: Grid::new(n),
            lava_floor,
            rock: vec![0; n * n],
        }
    }

    fn refined(&self) -> Self {
        let n = self.height.size * 2;
        Self {
            height: self.height.upsampled(),
            risen: self.risen.upsampled(),
            sediment: self.sediment.upsampled(),
            lava_floor: self.lava_floor.doubled(),
            rock: vec![0; n * n],
        }
    }

    /// Reads the rock at the bedrock surface of every cell from the story.
    fn read_rock(&mut self, table: &Rows) {
        let n = self.height.size;
        let cell = WORLD_SIZE / n as f32;
        let (height, risen) = (&self.height, &self.risen);
        let (sediment, floor) = (&self.sediment, &self.lava_floor);
        rows(&mut self.rock, n, |z, row| {
            for (x, rock) in row.iter_mut().enumerate() {
                let (wx, wz) = world(x, z, cell);
                let i = z * n + x;
                let y = height.index(i) - sediment.index(i) - risen.index(i);
                *rock = rock_at(table, wx, y, wz, floor.index(i)).material as u8;
            }
        });
    }
}

fn world(x: usize, z: usize, cell: f32) -> (f32, f32) {
    (
        (x as f32 + 0.5) * cell - WORLD_SIZE * 0.5,
        (z as f32 + 0.5) * cell - WORLD_SIZE * 0.5,
    )
}

/// Per rock id: river erodibility, critical slope, creep.
fn rock_laws() -> [(f32, f32, f32); 16] {
    let mut laws = [(1.0, 1.0, 1.0); 16];
    for (id, law) in laws.iter_mut().enumerate() {
        let id = id as u32;
        *law = (
            geology::erodibility(id),
            geology::critical_slope(id),
            geology::creep(id),
        );
    }
    laws
}

/// The forces on one stage's grid.
struct Forces {
    uplift: Grid,
    cone: Grid,
    /// The climate the land has made so far, kept up as it rises.
    weather: Weather,
}

impl Forces {
    /// The forces on `land` from `age` thousand years before now.
    fn new(land: &Land, story: &Story, scale: f32, age: f32) -> Self {
        let n = land.height.size;
        let folding = age <= geology::FOLDING_STARTS;
        let cell = WORLD_SIZE / n as f32;
        let (mut uplift, mut cone) = (Grid::new(n), Grid::new(n));
        rows(&mut uplift.data, n, |z, row| {
            for (x, u) in row.iter_mut().enumerate() {
                let (wx, wz) = world(x, z, cell);
                let young = if folding { story.folding(wx, wz) } else { 0.0 };
                *u = (story.uplift(wx, wz) + young) * scale;
            }
        });
        rows(&mut cone.data, n, |z, row| {
            for (x, c) in row.iter_mut().enumerate() {
                let (wx, wz) = world(x, z, cell);
                *c = story.cone(wx, wz);
            }
        });
        Self {
            uplift,
            cone,
            weather: climate::weather(&land.height, story.seed),
        }
    }
}

/// One step of `dt` thousand years, `age` thousand years before the present.
fn step(land: &mut Land, forces: &Forces, story: &Story, dt: f32, age: f32, passes: u32) {
    let n = land.height.size;
    let cell = WORLD_SIZE / n as f32;
    let laws = rock_laws();
    let routing = route(&land.height, cell, story.seed.wrapping_add(age.to_bits()));
    let area = drainage(&routing, n, cell);
    let weather = &forces.weather;
    // Rivers cut and carry with their floods, not with their catchment's area.
    let floods = gathered(&routing, n, cell, |i| weather.floods(i));
    let erupting = story
        .volcano
        .is_some_and(|v| age <= v.start && age >= v.end);

    // Everything that does not depend on the river solve, in one sweep.
    let total = n * n;
    let mut base = vec![0.0f32; total];
    let mut factor = vec![0.0f32; total];
    for i in 0..total {
        let up = dt * forces.uplift.index(i);
        land.risen.add(i, up);
        let before = land.height.index(i);
        // Magma only climbs so high: a tall cone stops growing at its summit.
        let head = (1.0 - before / MAGMA_HEAD).max(0.0);
        let lava = if erupting {
            dt * forces.cone.index(i) * head
        } else {
            0.0
        };
        if lava > 0.0 {
            if land.lava_floor.index(i) >= NO_LAVA * 0.5 {
                land.lava_floor.put(i, before - land.risen.index(i) + up);
            }
            // Whatever lay loose here is now under rock, and part of the floor.
            land.sediment.put(i, 0.0);
        }
        let h = before + up + lava;
        let rock = land.rock.get(i).copied().unwrap_or(0) as usize;
        let k = if land.sediment.index(i) > 1.0 {
            SEDIMENT_ERODIBILITY
        } else {
            laws.get(rock).map_or(1.0, |law| law.0)
        } * (1.0 + BARE_ERODIBILITY * (1.0 - weather.plant_hold(i)));
        if let Some(b) = base.get_mut(i) {
            *b = h;
        }
        if let Some(f) = factor.get_mut(i) {
            *f = dt * ERODIBILITY * k * floods.index(i).max(1.0).powf(AREA_EXPONENT)
                / routing.length.index(i).max(1.0);
        }
    }

    // Base level upward, then summits downward to total the sediment, a few
    // times over because each pass depends on the other.
    let mut solved = base.clone();
    let mut load = vec![0.0f32; total];
    let ca = cell * cell;
    for _ in 0..passes {
        for &i in &routing.order {
            let i = i as usize;
            let r = routing.receiver.get(i).copied().unwrap_or(i as u32) as usize;
            let own = base.get(i).copied().unwrap_or(0.0);
            let incoming = load.get(i).copied().unwrap_or(0.0);
            let bed = solved.get(r).copied().unwrap_or(0.0);
            let value = if r == i {
                own
            } else if routing.level.index(i) > own {
                // Under water: sediment settles up to the surface, or to the
                // steepest front it can hold above the deeper bed ahead.
                let cap =
                    (routing.level.index(i) + 0.2).min(bed + routing.length.index(i) * FORESET);
                own + incoming.min((cap - own).max(0.0))
            } else {
                let below = bed.max(routing.level.index(r));
                let f = factor.get(i).copied().unwrap_or(0.0);
                let raised = own + DEPOSITION * incoming * ca / floods.index(i).max(ca * 0.01);
                ((raised + f * below) / (1.0 + f)).max(below + 1e-3)
            };
            if let Some(s) = solved.get_mut(i) {
                *s = value;
            }
        }
        load.fill(0.0);
        for &i in routing.order.iter().rev() {
            let i = i as usize;
            let r = routing.receiver.get(i).copied().unwrap_or(i as u32) as usize;
            if r != i {
                let change =
                    base.get(i).copied().unwrap_or(0.0) - solved.get(i).copied().unwrap_or(0.0);
                let passed = (load.get(i).copied().unwrap_or(0.0) + change).max(0.0);
                if let Some(l) = load.get_mut(r) {
                    *l += passed;
                }
            }
        }
    }
    for i in 0..total {
        let new = solved.get(i).copied().unwrap_or(0.0);
        let change = new - base.get(i).copied().unwrap_or(0.0);
        land.sediment
            .put(i, (land.sediment.index(i) + change).max(0.0));
        land.height.put(i, new);
    }
    creep(land, &area, &routing.level, weather, dt, cell, &laws);
    fail_slopes(land, &routing, &laws);
}

/// Soil creep. It rounds soil, barely touches bare hard rock, and never fills
/// a channel: what creeps into a river leaves with the river. Under water it is
/// waves and currents that spread what rivers drop, much faster, so a lagoon
/// fills as a sheet and not along the single line each river took.
fn creep(
    land: &mut Land,
    area: &Grid,
    level: &Grid,
    weather: &Weather,
    dt: f32,
    cell: f32,
    laws: &[(f32, f32, f32); 16],
) {
    let n = land.height.size;
    let rate = (dt * CREEP / (cell * cell)).min(0.2);
    let before = land.height.clone();
    let (rock, sediment) = (&land.rock, &land.sediment);
    rows(&mut land.height.data, n, |z, row| {
        if z == 0 || z + 1 == n {
            return;
        }
        let (zi, last) = (z as i64, n - 1);
        for (x, h) in row.iter_mut().enumerate() {
            let i = z * n + x;
            let here = *h;
            if x == 0 || x == last {
                continue;
            }
            let xi = x as i64;
            let mean = (before.at(xi + 1, zi)
                + before.at(xi - 1, zi)
                + before.at(xi, zi + 1)
                + before.at(xi, zi - 1))
                * 0.25;
            if level.index(i) > here {
                *h = here + spread_under_water(&before, level, sediment, xi, zi);
                continue;
            }
            let soft = if sediment.index(i) > 0.5 {
                1.0
            } else {
                laws.get(rock.get(i).copied().unwrap_or(0) as usize)
                    .map_or(1.0, |law| law.2)
            };
            let change = rate * soft * creeping(weather.plant_hold(i)) * (mean - here) * 4.0;
            if change < 0.0 || area.index(i) < CHANNEL {
                *h = here + change;
            }
        }
    });
    let (after, sediment) = (&land.height, &mut land.sediment);
    rows(&mut sediment.data, n, |z, row| {
        for (x, s) in row.iter_mut().enumerate() {
            let i = z * n + x;
            *s = (*s + after.index(i) - before.index(i)).max(0.0);
        }
    });
}

/// What a wet cell gains from its wet neighbours. Each pair trades the same
/// amount in opposite directions, and only loose sediment moves, so nothing is
/// made from nothing and no bed can rise above the water it lies under.
fn spread_under_water(height: &Grid, level: &Grid, sediment: &Grid, x: i64, z: i64) -> f32 {
    let here = height.at(x, z);
    let mut gain = 0.0;
    for (nx, nz) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
        let there = height.at(nx, nz);
        let higher = if there > here {
            sediment.at(nx, nz)
        } else {
            sediment.at(x, z)
        };
        if level.at(nx, nz) > there && higher > 0.1 {
            gain += (WATER_SPREAD * (there - here)).clamp(-higher, higher);
        }
    }
    gain
}

/// How much of a wet climate's creep goes on under this much plant cover: frost
/// and rain splash move bare ground a little, roots and burrows most of it.
fn creeping(plant_hold: f32) -> f32 {
    0.2 + 0.8 * plant_hold
}

/// Ground steeper than its rock can stand collapses down the slope. Summits
/// go first, so debris carries on until it lies at the angle of loose scree.
fn fail_slopes(land: &mut Land, routing: &Routing, laws: &[(f32, f32, f32); 16]) {
    for &i in routing.order.iter().rev() {
        let i = i as usize;
        let r = routing.receiver.get(i).copied().unwrap_or(i as u32) as usize;
        if r == i {
            continue;
        }
        let run = routing.length.index(i);
        let drop = land.height.index(i) - land.height.index(r).max(routing.level.index(r));
        let crit = laws
            .get(land.rock.get(i).copied().unwrap_or(0) as usize)
            .map_or(1.0, |law| law.1);
        let loose = land.sediment.index(i).min(drop - TALUS * run);
        let moved = loose.max(drop - crit * run);
        if moved > 0.0 {
            // Never so much that the cell ends up below what it fell onto.
            let moved = moved.min(drop * 0.5);
            land.height.add(i, -moved);
            land.height.add(r, moved);
            land.sediment
                .put(i, (land.sediment.index(i) - moved).max(0.0));
            land.sediment.add(r, moved);
        }
    }
}

/// Adds fresh small-scale relief after refining, so new tributaries can form.
/// Only slopes get it: on flat land it would only make puddles.
fn roughen(height: &mut Grid, seed: u32) {
    let n = height.size;
    let cell = WORLD_SIZE / n as f32;
    let before = height.clone();
    let bumps = Noise::value(u64::from(seed), 0);
    rows(&mut height.data, n, |z, row| {
        for (x, h) in row.iter_mut().enumerate() {
            if *h <= 0.0 {
                continue;
            }
            let (xi, zi) = (x as i64, z as i64);
            let fall = (before.at(xi + 1, zi) - before.at(xi - 1, zi)).abs()
                + (before.at(xi, zi + 1) - before.at(xi, zi - 1)).abs();
            // Coarser than two cells, or the lattice beats against the grid
            // in rows that erosion then deepens.
            let bump = bumps.at(x as f32 * 0.37, z as f32 * 0.37);
            *h += bump * (cell * 0.22).min(fall * 0.25);
        }
    });
}

/// Grid size, steps and step length in thousands of years. Coarse grids run
/// the old part of the story; the finest refines the last moments.
const STAGES: [(usize, u32, f32); 4] = [
    (256, 160, 25.0),
    (512, 100, 20.0),
    (1024, 40, 18.0),
    (BAKE_SIZE, 28, 10.0),
];

/// How far from a fault's trace ground water reaches the surface, metres.
const FAULT_SEEP: f32 = 160.0;
/// Upstream runoff, in m² of a metre of rain's runoff, over which enough
/// ground water comes down a valley to rise as a spring.
const SPRING_RUNOFF: (f32, f32) = (2.0e6, 8.0e6);

/// Steps between new reckonings of the rain while the land evolves.
const WEATHER_STEPS: u32 = 10;

/// Runs the stages and returns the land.
fn evolve(story: &Story) -> Land {
    let total: f32 = STAGES.iter().map(|s| s.1 as f32 * s.2).sum();
    // The whole story on the coarsest grid is cheap, so run it until the crest
    // stands where the story wants it: uplift meets different rock on each
    // island, and only the rock decides how high a range can stand.
    let mut scale = 0.7;
    let (coarse, _, dt) = STAGES[0];
    let mut quiet = story.clone();
    quiet.volcano = None;
    for _ in 0..4 {
        let mut trial = Land::new(coarse, &quiet);
        run_stage(
            &mut trial,
            &quiet,
            (coarse, (total / dt) as u32, dt),
            total,
            scale,
        );
        let peak = trial.height.data.iter().copied().fold(0.0, f32::max);
        eprintln!("world: trial crest {peak:.0} m at uplift {scale:.2}");
        let ratio = CREST / peak.max(1.0);
        if (0.92..1.08).contains(&ratio) {
            break;
        }
        scale *= ratio.clamp(0.5, 2.0).powf(0.8);
    }
    let mut land = Land::new(coarse, story);
    let mut age = total;
    for (i, stage) in STAGES.into_iter().enumerate() {
        eprintln!("world: eroding {0}x{0} grid, {1} steps", stage.0, stage.1);
        if i > 0 {
            land = land.refined();
            roughen(&mut land.height, story.seed.wrapping_add(stage.0 as u32));
        }
        run_stage(&mut land, story, stage, age, scale);
        age -= stage.1 as f32 * stage.2;
    }
    land
}

fn run_stage(land: &mut Land, story: &Story, stage: (usize, u32, f32), age: f32, scale: f32) {
    let (n, steps, dt) = stage;
    let mut forces = Forces::new(land, story, scale, age);
    let passes = if n >= BAKE_SIZE { 2 } else { 3 };
    for s in 0..steps {
        if s % 4 == 0 {
            land.read_rock(story.rows());
        }
        // The rain follows the hills as they rise.
        if s > 0 && s % WEATHER_STEPS == 0 {
            forces.weather = climate::weather(&land.height, story.seed);
        }
        step(land, &forces, story, dt, age - s as f32 * dt, passes);
    }
}

/// The solve above carves in grid steps, and on ground too gentle for rock to
/// matter that leaves planar facets meeting in stepped creases, in the shape of
/// the grid. Soil creep over the ages rounds such hills on a scale the steps
/// of the bake cannot reach, so it is applied in one go at the end. Crags keep
/// their edges and valley floors their courses.
fn round_hills(height: &mut Grid, weather: &Weather, seed: u32) {
    let n = height.size;
    let cell = WORLD_SIZE / n as f32;
    let area = drainage(&route(height, cell, seed), n, cell);
    for _ in 0..HILL_ROUNDING {
        let before = height.clone();
        rows(&mut height.data, n, |z, row| {
            let zi = z as i64;
            for (x, h) in row.iter_mut().enumerate() {
                let xi = x as i64;
                let [e, w, s, t] = [
                    before.at(xi + 1, zi),
                    before.at(xi - 1, zi),
                    before.at(xi, zi + 1),
                    before.at(xi, zi - 1),
                ];
                let slope = ((e - w).powi(2) + (s - t).powi(2)).sqrt() / (2.0 * cell);
                let valley = smoothstep(1.0e5, 1.5e6, area.at(xi, zi));
                let share = 0.8
                    * (1.0 - smoothstep(0.35, 0.8, slope))
                    * smoothstep(0.0, 3.0, *h)
                    * (1.0 - valley)
                    * creeping(weather.plant_hold(z * n + x));
                *h += share * ((e + w + s + t) * 0.25 - *h);
            }
        });
    }
}

/// Spreads each cell over its neighbours. Debris falls along one receiver per
/// cell, a line no thicker than the grid; the soil it becomes lies wider.
pub fn blurred(grid: &Grid) -> Grid {
    let n = grid.size;
    let mut out = grid.clone();
    for _ in 0..3 {
        let before = out.clone();
        rows(&mut out.data, n, |z, row| {
            let zi = z as i64;
            for (x, cell) in row.iter_mut().enumerate() {
                let xi = x as i64;
                let edges = before.at(xi - 1, zi)
                    + before.at(xi + 1, zi)
                    + before.at(xi, zi - 1)
                    + before.at(xi, zi + 1);
                *cell = (4.0 * before.at(xi, zi)
                    + 2.0 * edges
                    + before.at(xi - 1, zi - 1)
                    + before.at(xi + 1, zi - 1)
                    + before.at(xi - 1, zi + 1)
                    + before.at(xi + 1, zi + 1))
                    / 16.0;
            }
        });
    }
    out
}

/// Runs the whole bake: about a minute.
pub fn generate(seed: u32) -> World {
    let story = Story::new(seed);
    let land = evolve(&story);
    let n = land.height.size;
    let cell = WORLD_SIZE / n as f32;
    let mut land = land;
    land.read_rock(story.rows());
    let mut height = land.height;
    let weather = climate::weather(&height, seed);
    round_hills(&mut height, &weather, story.seed);
    let routing = route(&height, cell, story.seed);
    let area = drainage(&routing, n, cell);
    let runoff = gathered(&routing, n, cell, |i| weather.runoff(i));
    let mut own = Grid::new(n);
    for (i, o) in own.data.iter_mut().enumerate() {
        *o = cell * cell * weather.runoff(i);
    }
    let (water, rivers, playa) = water::lay(&mut height, &routing, &own, &runoff);
    let mut flow = area;
    for value in &mut flow.data {
        *value = value.max(1.0).ln();
    }
    let (mut strata, mut fabric) = (Grid::new(n), Grid::new(n));
    for i in 0..n * n {
        let (wx, wz) = world(i % n, i / n, cell);
        let rock = rock_at(
            story.rows(),
            wx,
            height.index(i) - land.risen.index(i),
            wz,
            land.lava_floor.index(i),
        );
        strata.put(i, rock.coord);
        fabric.put(i, rock.material as f32 * 64.0 + rock.bed.min(63.0));
    }
    // Where a range-front fault crosses ground water seeping down from the
    // wet hills, the crushed rock along it dams the water and sends it up.
    let mut spring = Grid::new(n);
    rows(&mut spring.data, n, |z, row| {
        for (x, s) in row.iter_mut().enumerate() {
            let i = z * n + x;
            let (wx, wz) = world(x, z, cell);
            *s = (1.0 - smoothstep(FAULT_SEEP * 0.4, FAULT_SEEP, story.fault_distance(wx, wz)))
                * smoothstep(SPRING_RUNOFF.0, SPRING_RUNOFF.1, runoff.index(i))
                * smoothstep(1.0, 6.0, height.index(i));
        }
    });
    let sediment = blurred(&land.sediment);
    let cover = climate::settle(
        &climate::Terrain {
            height: &height,
            flow: &flow,
            sediment: &sediment,
            rock: &land.rock,
            playa: &playa,
            spring: &blurred(&spring),
        },
        &weather,
        seed,
    );
    World {
        seed,
        height,
        water,
        strata,
        fabric,
        cover,
        rivers,
        town: None,
    }
}

/// Rivers and lakes, laid on the finished ground.
mod water {
    use super::{Grid, NEIGHBOURS, Routing, WORLD_SIZE};
    use crate::borrego_world::climate;
    use crate::borrego_world::river::{self, RIVER_AREA, RiverMap};

    /// Ponds smaller than this many cells drain away.
    const LAKE_CELLS: usize = 12;
    /// What open water gives back to the air, metres a year.
    const LAKE_EVAPORATION: f32 = 1.1;

    /// Returns the water grid (see `World::water`), the river map and the
    /// cells of lakes that dried out, filling puddles and dry lakes and
    /// grading valley floors in `height`. `own` is each cell's own runoff and
    /// `runoff` the upstream total, both in m² of a metre of rain's: rivers
    /// and lakes hold what rain feeds them, and in a desert most channels are
    /// dry and most lakes clay pans.
    pub fn lay(
        height: &mut Grid,
        routing: &Routing,
        own: &Grid,
        runoff: &Grid,
    ) -> (Grid, RiverMap, Vec<bool>) {
        let n = height.size;
        let total = n * n;
        let cell = WORLD_SIZE / n as f32;
        let mut water = Grid::new(n);
        water.data.fill(-12.0);

        // Group water cells into lakes.
        let mut lake_of = vec![u32::MAX; total];
        let mut lakes: Vec<Vec<usize>> = Vec::new();
        let mut stack = Vec::new();
        let wet =
            |i: usize| height.index(i) > 0.0 && routing.level.index(i) > height.index(i) + 0.01;
        for start in 0..total {
            if lake_of.get(start).is_none_or(|l| *l != u32::MAX) || !wet(start) {
                continue;
            }
            let id = lakes.len() as u32;
            let mut members = Vec::new();
            stack.push(start);
            if let Some(l) = lake_of.get_mut(start) {
                *l = id;
            }
            while let Some(i) = stack.pop() {
                members.push(i);
                let (x, z) = ((i % n) as i64, (i / n) as i64);
                for (dx, dz, _) in NEIGHBOURS {
                    let (nx, nz) = (x + dx, z + dz);
                    if nx < 0 || nz < 0 || nx >= n as i64 || nz >= n as i64 {
                        continue;
                    }
                    let j = nz as usize * n + nx as usize;
                    if wet(j) && lake_of.get(j).is_some_and(|l| *l == u32::MAX) {
                        if let Some(l) = lake_of.get_mut(j) {
                            *l = id;
                        }
                        stack.push(j);
                    }
                }
            }
            lakes.push(members);
        }
        // A pond too small or shallow to matter is just filled in. A lake
        // lasts only where its streams bring more than its surface gives back
        // to the air; otherwise floods spread clay over its floor and it dries.
        let big: Vec<bool> = lakes
            .iter()
            .map(|members| {
                let depth = members
                    .iter()
                    .map(|&i| routing.level.index(i) - height.index(i))
                    .fold(0.0, f32::max);
                members.len() >= LAKE_CELLS && depth > 1.5
            })
            .collect();
        let thirst: Vec<f32> = lakes
            .iter()
            .zip(&big)
            .map(|(members, &big)| {
                if big {
                    members.len() as f32 * cell * cell * LAKE_EVAPORATION / climate::metre_runoff()
                } else {
                    0.0
                }
            })
            .collect();
        let gathered = water_balance(routing, own, &lake_of, &thirst);
        let mut lake = vec![false; total];
        let mut playa = vec![false; total];
        for ((members, &big), (&got, &thirst)) in
            lakes.iter().zip(&big).zip(gathered.iter().zip(&thirst))
        {
            let fed = got > thirst;
            for &i in members {
                if let Some(l) = lake.get_mut(i) {
                    *l = big && fed;
                }
                if let Some(p) = playa.get_mut(i) {
                    *p = big && !fed;
                }
            }
        }
        for i in 0..total {
            let level = routing.level.index(i);
            if height.index(i) > 0.0
                && level > height.index(i)
                && !lake.get(i).copied().unwrap_or(false)
            {
                height.put(i, level);
            }
        }

        let wet: Vec<bool> = (0..total)
            .map(|i| {
                runoff.index(i) >= RIVER_AREA
                    && height.index(i) > 0.0
                    && !lake.get(i).copied().unwrap_or(false)
            })
            .collect();
        let rivers = river::lay(height, routing, runoff, &wet, &lake);

        // Lakes last, so they own their cells and their shores.
        for i in 0..total {
            if lake.get(i).copied().unwrap_or(false) {
                let level = routing.level.index(i);
                water.put(i, level - height.index(i));
                let (x, z) = ((i % n) as i64, (i / n) as i64);
                for (dx, dz, _) in NEIGHBOURS {
                    let j = (z + dz).clamp(0, n as i64 - 1) as usize * n
                        + (x + dx).clamp(0, n as i64 - 1) as usize;
                    if !lake.get(j).copied().unwrap_or(false) {
                        let dry = (level - height.index(j)).clamp(-12.0, -0.05);
                        water.put(j, water.index(j).max(dry));
                    }
                }
            }
        }
        (water, rivers, playa)
    }

    /// What reaches each lake in a year, in m² of a metre of rain's runoff.
    /// Water runs down the water surface (`Routing::level`) from cell to cell,
    /// highest first, gathering each cell's `own` runoff. A lake (`lake_of`,
    /// `u32::MAX` for none) keeps all that reaches it, and once every cell
    /// of it has been counted, pours on only what it does not give back to the
    /// air (`thirst`) through its spill, so a lake below another gets the
    /// upper's overflow, not its catchment.
    pub(super) fn water_balance(
        routing: &Routing,
        own: &Grid,
        lake_of: &[u32],
        thirst: &[f32],
    ) -> Vec<f32> {
        let n = own.size;
        let level = &routing.level;
        let lake = |i: usize| {
            lake_of
                .get(i)
                .copied()
                .filter(|l| *l != u32::MAX)
                .map(|l| l as usize)
        };
        // Down the steepest fall of the water surface.
        let fall = |i: usize| {
            let (x, z) = ((i % n) as i64, (i / n) as i64);
            let mut next = i;
            let mut steepest = 0.0;
            for (dx, dz, step) in NEIGHBOURS {
                let (nx, nz) = (x + dx, z + dz);
                if nx < 0 || nz < 0 || nx >= n as i64 || nz >= n as i64 {
                    continue;
                }
                let j = nz as usize * n + nx as usize;
                let drop = (level.index(i) - level.index(j)) / step;
                if drop > steepest {
                    (steepest, next) = (drop, j);
                }
            }
            next
        };
        // A lake spills where its surface is lowest: route() raised it a
        // little at every cell away from the spill, so that is the lowest
        // member, and where it falls is below every member.
        let mut lowest: Vec<Option<usize>> = vec![None; thirst.len()];
        for i in 0..n * n {
            if let Some(l) = lake(i)
                && let Some(slot) = lowest.get_mut(l)
                && slot.is_none_or(|j| level.index(i) < level.index(j))
            {
                *slot = Some(i);
            }
        }
        let mut pours: std::collections::HashMap<usize, Vec<usize>> = Default::default();
        for (l, member) in lowest.iter().enumerate() {
            if let Some(&m) = member.as_ref() {
                let spill = fall(m);
                if spill != m && lake(spill) != Some(l) {
                    pours.entry(spill).or_default().push(l);
                }
            }
        }
        let mut order: Vec<u32> = (0..(n * n) as u32).collect();
        order.sort_unstable_by(|a, b| {
            level
                .index(*b as usize)
                .total_cmp(&level.index(*a as usize))
        });
        let mut flow = own.data.clone();
        let mut gathered = vec![0.0f32; thirst.len()];
        for &i in &order {
            let i = i as usize;
            let mut here = flow.get(i).copied().unwrap_or(0.0);
            for l in pours.remove(&i).unwrap_or_default() {
                let got = gathered.get(l).copied().unwrap_or(0.0);
                here += (got - thirst.get(l).copied().unwrap_or(0.0)).max(0.0);
            }
            if let Some(l) = lake(i) {
                if let Some(g) = gathered.get_mut(l) {
                    *g += here;
                }
                continue;
            }
            let next = fall(i);
            if next != i
                && let Some(f) = flow.get_mut(next)
            {
                *f += here;
            }
        }
        gathered
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borrego_world::layered;

    /// A lake below another gets only what the upper one does not give back
    /// to the air: as the rain on the hills above both grows, the upper lake
    /// fills first while the lower still lies dry, and the lower never holds
    /// water while the upper is dry.
    #[test]
    fn a_lake_below_a_lake_gets_only_its_overflow() {
        let n = 64;
        let cell = WORLD_SIZE / n as f32;
        let mut ground = Grid::new(n);
        for i in 0..n * n {
            let (x, z) = ((i % n) as f32, (i / n) as f32);
            let bowl = |at: f32| 40.0 * (-((x - at).powi(2) + (z - 32.0).powi(2)) / 25.0).exp();
            ground.put(i, 20.0 + 2.0 * x - bowl(44.0) - bowl(18.0));
        }
        let (upper, lower) = (32 * n + 44, 32 * n + 18);
        let states = |ground: &Grid| {
            (0..60)
                .map(|step| {
                    let share = 0.02 * 1.15f32.powi(step);
                    let mut height = ground.clone();
                    let routing = route(&height, cell, 1);
                    let rain = |i: usize| if i % n > 30 { share } else { 0.0 };
                    let runoff = gathered(&routing, n, cell, rain);
                    let mut own = Grid::new(n);
                    for (i, o) in own.data.iter_mut().enumerate() {
                        *o = cell * cell * rain(i);
                    }
                    let (water, _, _) = water::lay(&mut height, &routing, &own, &runoff);
                    let full = |i: usize| water.index(i) > 0.0;
                    (full(upper), full(lower))
                })
                .collect::<Vec<_>>()
        };
        let plain = states(&ground);
        for &(up, low) in &plain {
            assert!(!low || up, "lower lake full under a dry one");
        }
        assert!(plain.contains(&(false, false)), "{plain:?}");
        assert!(plain.contains(&(true, false)), "{plain:?}");
        assert!(plain.contains(&(true, true)), "{plain:?}");
    }

    /// A lake pours on through its spill, the low end of its surface, even
    /// where a far member's steepest fall runs into a shore too shallow to
    /// count as lake: there the water would go nowhere, or back in.
    #[test]
    fn a_lake_pours_at_its_spill_not_at_a_shallow_shore() {
        let n = 8;
        let mut level = Grid::new(n);
        level.data.fill(10.0);
        let at = |x: usize, z: usize| z * n + x;
        // A shallow shore cell beside the far member, lower than it, leading
        // nowhere; the lake's members rising from its spill; the spill, a
        // lake of its own below.
        for (x, z, l) in [
            (5, 4, 1.0012),
            (4, 4, 1.004),
            (3, 4, 1.002),
            (2, 4, 1.001),
            (5, 5, 1.0015),
            (1, 4, 1.0),
            (0, 4, 0.5),
        ] {
            level.put(at(x, z), l);
        }
        let mut lake_of = vec![u32::MAX; n * n];
        for (x, z, lake) in [(2, 4, 0), (3, 4, 0), (4, 4, 0), (5, 5, 0), (1, 4, 1)] {
            if let Some(slot) = lake_of.get_mut(at(x, z)) {
                *slot = lake;
            }
        }
        let routing = Routing {
            order: Vec::new(),
            receiver: Vec::new(),
            length: Grid::new(n),
            level,
        };
        // Rain only on the lakes, so their sums are easy to count.
        let mut own = Grid::new(n);
        for (i, o) in own.data.iter_mut().enumerate() {
            if lake_of.get(i).is_some_and(|l| *l != u32::MAX) {
                *o = 1.0;
            }
        }
        let gathered = water::water_balance(&routing, &own, &lake_of, &[1.0, 0.0]);
        // The upper lake's four cells, and the lower's own cell plus the
        // upper's overflow above its thirst of one.
        assert_eq!(gathered, vec![4.0, 1.0 + 3.0]);
    }

    /// A basin that rain cannot keep filled dries to a flat clay pan; fed
    /// well, the same basin holds a lake.
    #[test]
    fn a_lake_its_streams_cannot_feed_dries_to_a_playa() {
        let n = 64;
        let cell = WORLD_SIZE / n as f32;
        let bowl = || {
            let mut height = Grid::new(n);
            for i in 0..n * n {
                let (x, z) = ((i % n) as f32 - 32.0, (i / n) as f32 - 32.0);
                let r = (x * x + z * z).sqrt();
                height.put(i, 60.0 - 40.0 * (-(r / 8.0).powi(2)).exp() - 0.8 * r);
            }
            height
        };
        let middle = 32 * n + 32;
        // The lake fills its whole basin, so to last, every square metre must
        // gather more than open water gives back: three times what a wet
        // hill sheds, as streams from far off could bring.
        for (fed, share) in [(false, 0.01), (true, 3.0)] {
            let mut height = bowl();
            let routing = route(&height, cell, 1);
            let runoff = gathered(&routing, n, cell, |_| share);
            let own = Grid {
                size: n,
                data: vec![cell * cell * share; n * n],
            };
            let (water, _, playa) = water::lay(&mut height, &routing, &own, &runoff);
            let dry = playa.get(middle).copied().unwrap_or(false);
            assert_eq!(dry, !fed, "fed {fed}");
            assert_eq!(water.index(middle) > 0.0, fed, "fed {fed}");
        }
    }

    #[test]
    fn water_reaches_an_outlet_from_every_cell() {
        let n = 128;
        let mut height = Grid::new(n);
        for i in 0..n * n {
            let (x, z) = ((i % n) as f32 / 9.0, (i / n) as f32 / 9.0);
            height.put(i, 300.0 * layered(3, 0, 5, x, z));
        }
        let routing = route(&height, 32.0, 3);
        let mut placed = vec![false; n * n];
        assert_eq!(routing.order.len(), n * n);
        for &i in &routing.order {
            let r = routing.receiver[i as usize] as usize;
            assert!(
                r == i as usize || placed[r],
                "receiver comes before its donor"
            );
            placed[i as usize] = true;
            assert!(
                routing.level.index(r) <= routing.level.index(i as usize) + 1e-2 || r == i as usize
            );
        }
    }
}
