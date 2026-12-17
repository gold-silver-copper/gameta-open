//! Each air tick (contract §5.3, every `Rates::air_every` steps): what the
//! faces took from the gas, the plumes (Heskestad's entrainment, the
//! flame's height, its radiant share as point sources), the spread as the
//! flipped film step (virtual pipes driven by `g'` across the interface
//! heights, weirs into the stacked cell over), the vents (Emmons), and the
//! cells grown thin and cool let go.

use std::collections::BTreeMap;
use std::time::Instant;

use glam::{IVec2, IVec3, Vec3};

use super::runs::{Grid, Pipe, Run, SIDES};
use super::{COOL_K, CP, Cell, KAPPA, Plume, RHO_T, Source, THIN_M};
use crate::heat::{KELVIN, SIGMA};
use crate::{Key, Owner, Physics, SystemWork};

pub(crate) use super::gas::state;

/// Emmons' vent coefficient and the weir's into a stacked cell (sharp
/// edges).
const VENT_CD: f64 = 0.7;
const WEIR_CD: f64 = 0.6;
/// The layer's friction along a ceiling (Manning n, s/m^⅓; estimated: the
/// film's for a smooth floor, a little more).
const MANNING: f64 = 0.02;
const MOST_SUBSTEPS: u32 = 64;
/// The least entrainment height (m).
const LEAST_Z: f64 = 0.1;
/// A cell holding less gas than this (kg) is let go whatever its heat
/// (estimated: a wisp at the front, too thin to matter).
const LEAST_KG: f64 = 1e-6;

/// What a flame's gas rises over the air about it (K: McCaffrey's
/// continuous flame, 800–900 °C): a plume with little height left under a
/// deep layer has still drawn this much gas through its flame.
const FLAME_RISE_K: f64 = 900.0;

/// A cell a plume rises into: its key and floor, its layer's depth (m),
/// the top cell of its run if the flame reaches that ceiling, and whether
/// it is over the fire's middle.
struct Foot {
    key: [i32; 3],
    lo: i32,
    depth: f64,
    top: Option<(i32, i32)>,
    middle: bool,
}

/// A fire's plume in a tick: its power (W), radiant share, soot and the
/// fuel its air cannot burn (kg/s), its radiation's place, its cells (a range of the tick's), the air
/// Heskestad's law entrains below their interfaces (kg/s) and its
/// compartment's seed.
struct Rise {
    q: f64,
    chi: f64,
    soot: f64,
    unburnt: f64,
    at: Vec3,
    flame: (f32, f32),
    feet: (usize, usize),
    heskestad: f64,
    room: Option<[i32; 3]>,
}

/// A cell's radiation in a tick: what it gives (W), that times where from,
/// and its widest flame and tallest (m).
#[derive(Default)]
struct Lit {
    power_w: f64,
    sum: Vec3,
    flame: (f32, f32),
}

impl Lit {
    fn add(&mut self, w: f64, at: Vec3, (radius, height): (f32, f32)) {
        self.power_w += w;
        self.sum += at * w as f32;
        self.flame = (self.flame.0.max(radius), self.flame.1.max(height));
    }
}

impl Rise {
    /// What of its power its gas carries (W).
    fn convected(&self) -> f64 {
        (1.0 - self.chi) * self.q
    }
}

/// A cell in a tick: its key, span, contents and its pipes (a range of
/// the sheet's).
struct Slot {
    key: [i32; 3],
    cell: Cell,
    pipes: (usize, usize),
}

/// One tick's cells and their pipes: each pipe's cell at the far end (none:
/// outside, or not in the tick) and its flow (m³/s), flat, a range a slot.
#[derive(Default)]
struct Sheet {
    slots: Vec<Slot>,
    pipes: Vec<Pipe>,
    to: Vec<Option<usize>>,
    flux: Vec<f64>,
}

/// What a tick reads: voxels `s` and cells `width` a side (m), the
/// ambient (K) and gravity.
#[derive(Clone, Copy)]
struct Frame {
    s: f64,
    width: f64,
    t0: f64,
    g: f64,
}

impl Frame {
    /// Cell `c`'s state.
    fn now(&self, c: &Cell) -> Now {
        let height = f64::from(c.hi - c.lo) * self.s;
        let ceiling = f64::from(c.hi) * self.s;
        if c.m <= 0.0 {
            return Now {
                interface: ceiling,
                height,
                ..Now::default()
            };
        }
        let t = self.t0 + c.rise();
        let rho = RHO_T / t;
        let depth = (c.m / (rho * self.width * self.width)).min(height);
        Now {
            rho,
            depth,
            interface: ceiling - depth,
            height,
            g: self.g * (t - self.t0) / t,
            t,
        }
    }
}

/// A cell's state in a substep: its density, layer depth and
/// the interface's height (m), its height (m), its reduced gravity and its
/// temperature (K).
#[derive(Clone, Copy, Default)]
struct Now {
    rho: f64,
    depth: f64,
    interface: f64,
    height: f64,
    g: f64,
    t: f64,
}

impl<K: Key> Physics<K> {
    /// The hot layer's part of a step of `dt` (s): its tick every
    /// `air_every` steps.
    pub(crate) fn air_step(&mut self, dt: f32) -> SystemWork {
        let started = Instant::now();
        self.layer.steps += 1;
        let every = self.rates.air_every.max(1);
        let mut items = 0;
        if self.layer.steps.is_multiple_of(u64::from(every)) {
            items = self.layer_tick(f64::from(dt) * f64::from(every));
        }
        SystemWork {
            time: started.elapsed(),
            items,
            calls: 1,
        }
    }

    fn layer_tick(&mut self, dt: f64) -> usize {
        let Some(s) = self.object(Owner::Still).map(|o| o.voxel_m()) else {
            return 0;
        };
        let grid = self.layer_grid(s);
        self.layer_revalidate(grid);
        self.layer_faces();
        self.layer_plumes(grid, dt);
        self.see_sources();
        let n = self.layer_spread(grid, dt);
        self.layer_thin(s);
        n
    }

    /// Layer column `c`'s runs, read if not kept.
    pub(crate) fn layer_runs(&mut self, grid: Grid, c: IVec2) -> Vec<Run> {
        self.keep_runs(grid, c);
        self.layer
            .runs
            .get(&c.to_array())
            .cloned()
            .unwrap_or_default()
    }

    /// Layer column `c`'s runs read and kept, if they are not.
    fn keep_runs(&mut self, grid: Grid, c: IVec2) {
        if self.layer.runs.contains_key(&c.to_array()) {
            return;
        }
        let Some(object) = self.object(Owner::Still) else {
            return;
        };
        let runs = grid.runs((object, &self.barriers), c);
        self.layer.runs.insert(c.to_array(), runs);
    }

    /// Cell `key`'s pipes read and kept (with no flow), if they are not.
    pub(crate) fn keep_pipes(&mut self, grid: Grid, key: [i32; 3], lo: i32) {
        if self.layer.pipes.contains_key(&key) {
            return;
        }
        let c = IVec2::new(key[0], key[1]);
        let runs = self.layer_runs(grid, c);
        let run = runs.iter().copied().find(|r| r.lo <= lo && key[2] <= r.hi);
        let mut beside: BTreeMap<[i32; 2], Vec<Run>> = BTreeMap::new();
        for d in SIDES {
            let b = c + d;
            beside.insert(b.to_array(), self.layer_runs(grid, b));
        }
        let Some(object) = self.object(Owner::Still) else {
            return;
        };
        let pipes = match run {
            Some(run) => grid.pipes((object, &self.barriers), (c, run, (lo, key[2])), &mut |b| {
                beside.get(&b.to_array()).cloned().unwrap_or_default()
            }),
            None => Vec::new(),
        };
        let flux = vec![0.0; pipes.len()];
        self.layer.pipes.insert(key, (pipes, flux));
    }

    /// The layer columns edits touched read again: their cells and their
    /// neighbours' pipes made again, a cell whose ceiling moved poured into
    /// the cell now there, one whose ceiling went let out to the air.
    fn layer_revalidate(&mut self, grid: Grid) {
        let touched = std::mem::take(&mut self.layer.touched);
        for c in &touched {
            self.layer.runs.remove(c);
        }
        if !touched.is_empty() {
            // (Pipes of the columns touched and of those beside them.)
            let near: std::collections::BTreeSet<[i32; 2]> = touched
                .iter()
                .flat_map(|c| {
                    let col = IVec2::from_array(*c);
                    std::iter::once(IVec2::ZERO)
                        .chain(SIDES)
                        .map(move |d| (col + d).to_array())
                })
                .collect();
            self.layer
                .pipes
                .retain(|k, _| !near.contains(&[k[0], k[1]]));
            // (The compartments through those columns are found again.)
            let gone: Vec<[i32; 3]> = self
                .layer
                .rooms
                .iter()
                .filter(|(_, r)| {
                    near.iter().any(|c| {
                        r.cells
                            .range([c[0], c[1], i32::MIN]..=[c[0], c[1], i32::MAX])
                            .next()
                            .is_some()
                    })
                })
                .map(|(k, _)| *k)
                .collect();
            for seed in gone {
                if let Some(room) = self.layer.rooms.remove(&seed) {
                    for c in &room.cells {
                        self.layer.room_of.remove(c);
                    }
                }
            }
        }
        for c in &touched {
            let col = IVec2::from_array(*c);
            let range = [col.x, col.y, i32::MIN]..=[col.x, col.y, i32::MAX];
            let cells: Vec<([i32; 3], Cell)> = self
                .layer
                .cells
                .range(range)
                .map(|(k, v)| (*k, *v))
                .collect();
            if cells.is_empty() {
                continue;
            }
            let runs = self.layer_runs(grid, col);
            for (k, cell) in cells {
                let now = grid.span_at(&runs, k[2] - 1);
                match now {
                    Some(((lo, hi), false)) if hi == k[2] => {
                        if let Some(c) = self.layer.cells.get_mut(&k) {
                            c.lo = lo;
                        }
                    }
                    Some(((lo, hi), false)) => {
                        self.layer.cells.remove(&k);
                        let e = self
                            .layer
                            .cells
                            .entry([k[0], k[1], hi])
                            .or_insert_with(|| Cell::empty(lo, hi));
                        e.m += cell.m;
                        e.h += cell.h;
                        e.soot += cell.soot;
                        e.fuel += cell.fuel;
                    }
                    _ => {
                        self.layer.cells.remove(&k);
                        self.layer.books.vented += cell.h;
                    }
                }
            }
        }
    }

    /// What the faces took from the gas over the last heat slices taken
    /// from the cells they met.
    fn layer_faces(&mut self) {
        let faces = std::mem::take(&mut self.layer.faces);
        for (k, j) in faces {
            if let Some(c) = self.layer.cells.get_mut(&k) {
                c.h -= j;
                self.layer.books.to_matter += j;
                if c.h < 0.0 {
                    // (A face cannot take more than the layer holds.)
                    self.layer.books.to_matter += c.h;
                    c.h = 0.0;
                }
            }
        }
    }

    /// Each fire's plume: its convective heat and the air it entrains
    /// below the interface into the cells over its base (in a tall run,
    /// the lowest whose cells above are full), its flame striking the
    /// ceiling, and its radiant share, the layer's part into it and the
    /// rest as a point source.
    fn layer_plumes(&mut self, grid: Grid, dt: f64) {
        self.layer.flamed.clear();
        let Some((object, pose)) = self.placed(Owner::Still) else {
            return;
        };
        let (s, up) = (object.voxel_m(), -self.core.gravity().normalize_or_zero());
        let width = grid.n as f32 * s;
        let ambient = f64::from(self.air.ambient_c);
        let burners = self.fires_for_air(grid, dt);
        let mut sources: BTreeMap<[i32; 3], Lit> = BTreeMap::new();
        let mut feet: Vec<Foot> = Vec::new();
        let mut plumes: Vec<Rise> = Vec::new();
        for (b, soot, unburnt, stands) in burners {
            let q = f64::from(b.power_w.max(0.0));
            if q <= 0.0 || !q.is_finite() {
                continue;
            }
            self.layer.books.released += q * dt;
            let local = pose.to_local(b.at);
            let p = object_voxel(self, local);
            let c = grid.column_of(p);
            let q_kw = q / 1000.0;
            let l_f = (0.235 * q_kw.powf(0.4) - 1.02 * f64::from(b.diameter_m)).max(0.0);
            let chi = f64::from(b.radiant.clamp(0.0, 1.0));
            let at = b.at + up * (l_f / 3.0) as f32;
            // (A plume rises over its whole base: a fire wider than a cell
            // feeds each cell its base covers, by its share of it.)
            let cols: Vec<(IVec2, Run)> = footprint(grid, (local, b.diameter_m, width), c)
                .into_iter()
                .filter_map(|col| {
                    let runs = self.layer_runs(grid, col);
                    let (run, _) = super::runs::fire_run(&runs, p.z)?;
                    (!run.outside || col == c).then_some((col, run))
                })
                .collect();
            let inside: Vec<(IVec2, Run)> =
                cols.iter().copied().filter(|(_, r)| !r.outside).collect();
            let flame = if stands {
                (0.5 * b.diameter_m, l_f as f32)
            } else {
                (0.0, 0.0)
            };
            if inside.is_empty() {
                if !cols.is_empty() {
                    let e = sources.entry([c.x, c.y, i32::MAX]).or_default();
                    e.add(chi * q, at, flame);
                }
                continue;
            }
            let share = 1.0 / inside.len() as f64;
            let q_c = (1.0 - chi) * q_kw;
            let first = feet.len();
            let mut heskestad = 0.0;
            for (col, run) in inside {
                let spans: Vec<(i32, i32)> = grid.spans(run).collect();
                // (The interface cell: from the top down, the first not full.)
                let mut pick = None;
                for (lo, hi) in &spans {
                    let cell = self
                        .layer
                        .cells
                        .get(&[col.x, col.y, *hi])
                        .copied()
                        .unwrap_or_else(|| Cell::empty(*lo, *hi));
                    let (_, depth) = state(&cell, (ambient, width, s));
                    pick = Some((*lo, *hi, depth));
                    if depth < f64::from((hi - lo) as f32 * s) - 1e-6 {
                        break;
                    }
                }
                let Some((lo, hi, depth)) = pick else {
                    continue;
                };
                let interface = f64::from(hi as f32 * s) - depth;
                let z = (interface - f64::from(local.z)).max(LEAST_Z);
                let entrained = if z > l_f {
                    0.071 * q_c.cbrt() * z.powf(5.0 / 3.0) + 0.0018 * q_c
                } else {
                    0.0056 * q_c * z / l_f.max(1e-6)
                };
                heskestad += entrained * share;
                let top = spans.first().copied().filter(|_| {
                    // (The flame reaching the ceiling of its run.)
                    l_f >= f64::from(run.hi as f32 * s - local.z)
                });
                feet.push(Foot {
                    key: [col.x, col.y, hi],
                    lo,
                    depth,
                    top,
                    middle: col == c,
                });
            }
            if feet.len() > first {
                let room = self.room_seed(grid, b.at);
                let feet = (first, feet.len());
                let heskestad = heskestad.max((1.0 - chi) * q / (CP * FLAME_RISE_K));
                plumes.push(Rise {
                    q,
                    chi,
                    soot,
                    unburnt,
                    at,
                    flame,
                    feet,
                    heskestad,
                    room,
                });
            }
        }
        self.layer_rise(&plumes, &feet, &mut sources, dt);
        self.layer_sources(sources, dt);
    }

    /// The cells' radiation as the point sources: the strongest
    /// `Air::radiant_sources`, the weaker's into their layer over `dt` (s).
    fn layer_sources(&mut self, sources: BTreeMap<[i32; 3], Lit>, dt: f64) {
        let mut list: Vec<Source> = sources
            .into_iter()
            .filter(|(_, lit)| lit.power_w > 0.0)
            .map(|(cell, lit)| Source {
                at: lit.sum / lit.power_w as f32,
                power_w: lit.power_w,
                cell,
                flame: lit.flame,
            })
            .collect();
        list.sort_by(|a, b| b.power_w.total_cmp(&a.power_w).then(a.cell.cmp(&b.cell)));
        let most = self.air.radiant_sources as usize;
        for extra in list.iter().skip(most) {
            // (The weaker sources' radiation goes into their layer.)
            if let Some(c) = self.layer.cells.get_mut(&extra.cell) {
                c.h += extra.power_w * dt;
            }
        }
        list.truncate(most);
        self.layer.sources = list;
    }

    /// The plumes' gas into their cells over `dt` (s), their radiation not
    /// taken by the layer as a point source from their middle.
    fn layer_rise(
        &mut self,
        plumes: &[Rise],
        feet: &[Foot],
        sources: &mut BTreeMap<[i32; 3], Lit>,
        dt: f64,
    ) {
        // (A compartment's plumes draw in at most the air its vents let in,
        // Kawagoe's `0.5 Σ A √H` kg/s; what they entrain past it is the
        // layer's own gas going round again. Every fire burns at least the
        // air its heat took, Huggett's 3.0 MJ a kilogram.)
        let mut drawn: BTreeMap<[i32; 3], f64> = BTreeMap::new();
        for r in plumes {
            if let Some(room) = r.room {
                *drawn.entry(room).or_default() += r.heskestad;
            }
        }
        // (The heat that gas going round takes, by compartment: it is the
        // compartment's, not the cells' over the fire.)
        let mut round: BTreeMap<[i32; 3], f64> = BTreeMap::new();
        for r in plumes {
            let k = r.room.map_or(1.0, |room| {
                let most = self.plume_air(room, dt);
                let all = drawn.get(&room).copied().unwrap_or(0.0);
                if all > most && all > 0.0 {
                    most / all
                } else {
                    1.0
                }
            });
            let entrained = (r.heskestad * k).max(r.q / super::room::HUGGETT_J_KG);
            let own = (entrained / r.heskestad.max(entrained)).min(1.0);
            if let Some(room) = r.room {
                *round.entry(room).or_default() += (1.0 - own) * r.convected() * dt;
            }
            let (f0, f1) = r.feet;
            let share = 1.0 / (f1 - f0).max(1) as f64;
            let radiant = r.chi * r.q;
            let mut free = 0.0;
            let mut middle = None;
            for foot in feet.get(f0..f1).unwrap_or_default() {
                let eps_l = 1.0 - (-KAPPA * foot.depth).exp();
                let cell = self
                    .layer
                    .cells
                    .entry(foot.key)
                    .or_insert_with(|| Cell::empty(foot.lo, foot.key[2]));
                cell.m += entrained * share * dt;
                cell.h += (own * r.convected() + eps_l * radiant) * share * dt;
                cell.soot += r.soot.max(0.0) * share * dt;
                // (The fuel its air cannot burn rises with it at ambient
                // heat, the gasifying booked, and is heated in the layer
                // till it leaves at the vents.)
                cell.m += r.unburnt * share * dt;
                cell.fuel += r.unburnt * share * dt;
                free += (1.0 - eps_l) * radiant * share;
                if foot.middle || middle.is_none() {
                    middle = Some(foot.key);
                }
                if let Some((tl, th)) = foot.top {
                    let key = [foot.key[0], foot.key[1], th];
                    self.layer
                        .cells
                        .entry(key)
                        .or_insert_with(|| Cell::empty(tl, th));
                    self.layer.flamed.insert(key);
                }
            }
            // (Its radiation not taken by the layer leaves from its middle.)
            if let Some(key) = middle {
                sources.entry(key).or_default().add(free, r.at, r.flame);
            }
        }
        for (seed, j) in round {
            self.layer_share(seed, j);
        }
    }

    /// `j` joules into compartment `seed`'s gas, by what each cell holds.
    fn layer_share(&mut self, seed: [i32; 3], j: f64) {
        let Some(room) = self.layer.rooms.get(&seed) else {
            return;
        };
        let held = |k: &[i32; 3]| self.layer.cells.get(k).map_or(0.0, |c| c.m);
        let all: f64 = room.cells.iter().map(held).sum();
        if all <= 0.0 {
            return;
        }
        let cells = &mut self.layer.cells;
        for k in &room.cells {
            if let Some(c) = cells.get_mut(k) {
                c.h += j * c.m / all;
            }
        }
    }

    /// The air (kg/s) the plumes of compartment `seed` can draw over `dt`
    /// (s): what its fires could burn, or with only burners in it, what its
    /// vents let in and what of its gas no layer holds yet.
    fn plume_air(&self, seed: [i32; 3], dt: f64) -> f64 {
        if let Some(air) = self.layer.air_now.get(&seed) {
            return *air;
        }
        let Some(room) = self.layer.rooms.get(&seed) else {
            return f64::MAX;
        };
        let held: f64 = room
            .cells
            .iter()
            .filter_map(|k| self.layer.cells.get(k))
            .map(|c| c.m)
            .sum();
        let free = room.holds_kg(f64::from(self.air.ambient_c)) - held;
        room.air_kg_s() + free.max(0.0) / dt.max(1e-9)
    }

    /// The layer spread over `dt` (s) in as many substeps as its fastest
    /// wave needs, out at the vents. Gives the cells stepped.
    fn layer_spread(&mut self, grid: Grid, dt: f64) -> usize {
        let Some(s) = self.object(Owner::Still).map(|o| o.voxel_m()) else {
            return 0;
        };
        let width = f64::from(grid.n as f32 * s);
        let t0 = f64::from(self.air.ambient_c) + KELVIN;
        let g = f64::from(self.core.gravity().length());
        let mut sheet = self.layer_sheet(grid);
        let frame = Frame {
            s: f64::from(s),
            width,
            t0,
            g,
        };
        // (The substeps: the fastest front `√(g' δ)` and flow over half a
        // cell.)
        let fastest = sheet
            .slots
            .iter()
            .map(|x| {
                let n = frame.now(&x.cell);
                let (a, b) = x.pipes;
                let most = sheet
                    .flux
                    .get(a..b)
                    .unwrap_or_default()
                    .iter()
                    .fold(0.0f64, |m, f| m.max(*f));
                let u = most / (width * n.depth.max(1e-3));
                (n.g.max(0.0) * n.depth).sqrt() + u.min(50.0)
            })
            .fold(0.0, f64::max);
        let subs = ((dt * fastest / (0.5 * width)).ceil() as u32).clamp(1, MOST_SUBSTEPS);
        let dts = dt / f64::from(subs);
        let mut vented: BTreeMap<usize, (f64, f64, f64)> = BTreeMap::new();
        for _ in 0..subs {
            exchange(&mut sheet, frame, dts);
            self.layer.books.vented += substep(&mut sheet, frame, dts, &mut vented);
        }
        self.layer.books.vented += shine_out(&mut sheet, frame, dt);
        self.layer_plumes_out(grid, (&sheet.slots, &sheet.pipes), (&vented, dt));
        let stepped = sheet.slots.len();
        for slot in sheet.slots {
            let (p0, p1) = slot.pipes;
            if let (Some(e), Some(f)) =
                (self.layer.pipes.get_mut(&slot.key), sheet.flux.get(p0..p1))
                && e.1.len() == f.len()
            {
                e.1.copy_from_slice(f);
            }
            if slot.cell.m > 0.0 {
                match self.layer.cells.get_mut(&slot.key) {
                    Some(c) => *c = slot.cell,
                    None => {
                        self.layer.cells.insert(slot.key, slot.cell);
                    }
                }
            }
        }
        stepped
    }

    /// The tick's sheet: every cell holding gas, and the cells its pipes
    /// reach, with their pipes and flows flat.
    fn layer_sheet(&mut self, grid: Grid) -> Sheet {
        let mut index: crate::Map<[i32; 3], usize> = Default::default();
        let mut sheet = Sheet::default();
        let held: Vec<([i32; 3], Cell)> = self
            .layer
            .cells
            .iter()
            .filter(|(_, c)| c.m > 0.0)
            .map(|(k, c)| (*k, *c))
            .collect();
        let mut queued: crate::Map<[i32; 3], ()> = Default::default();
        queued.reserve(held.len() * 2);
        queued.extend(held.iter().map(|(k, _)| (*k, ())));
        let mut queue: Vec<([i32; 3], Cell, bool)> =
            held.into_iter().map(|(k, c)| (k, c, true)).collect();
        let mut at = 0;
        while let Some((key, cell, reach)) = queue.get(at).copied() {
            at += 1;
            if index.contains_key(&key) {
                continue;
            }
            self.keep_pipes(grid, key, cell.lo);
            let start = sheet.pipes.len();
            if let Some((p, f)) = self.layer.pipes.get(&key) {
                sheet.pipes.extend_from_slice(p);
                sheet.flux.extend_from_slice(f);
            }
            if reach {
                for j in start..sheet.pipes.len() {
                    let Some(to) = sheet.pipes.get(j).and_then(|p| p.to) else {
                        continue;
                    };
                    if queued.insert(to, ()).is_none() {
                        let c = match self.layer.cells.get(&to) {
                            Some(c) => *c,
                            None => Cell::empty(self.cell_lo(grid, to), to[2]),
                        };
                        queue.push((to, c, false));
                    }
                }
            }
            index.insert(key, sheet.slots.len());
            sheet.slots.push(Slot {
                key,
                cell,
                pipes: (start, sheet.pipes.len()),
            });
        }
        sheet.to = sheet
            .pipes
            .iter()
            .map(|p| p.to.and_then(|k| index.get(&k).copied()))
            .collect();
        sheet
    }

    /// The floor of the cell with ceiling `key` (its span's `lo`).
    pub(crate) fn cell_lo(&mut self, grid: Grid, key: [i32; 3]) -> i32 {
        let c = IVec2::new(key[0], key[1]);
        self.keep_runs(grid, c);
        let runs = self
            .layer
            .runs
            .get(&c.to_array())
            .map_or(&[][..], Vec::as_slice);
        grid.span_at(runs, key[2] - 1)
            .map_or(key[2] - 1, |((lo, _), _)| lo)
    }

    /// The vents' outflows over the tick reported as plumes.
    fn layer_plumes_out(
        &mut self,
        grid: Grid,
        (slots, pipes): (&[Slot], &[Pipe]),
        (vented, dt): (&BTreeMap<usize, (f64, f64, f64)>, f64),
    ) {
        let Some((object, pose)) = self.placed(Owner::Still) else {
            return;
        };
        let s = object.voxel_m();
        let n = grid.n as f32;
        let t0 = f64::from(self.air.ambient_c) + KELVIN;
        let mut out = Vec::new();
        for slot in slots {
            let (p0, p1) = slot.pipes;
            for j in p0..p1 {
                let (Some((m, h, soot)), Some(p)) = (vented.get(&j), pipes.get(j)) else {
                    continue;
                };
                if *m <= 0.0 {
                    continue;
                }
                let d = SIDES.get(usize::from(p.way)).copied().unwrap_or(IVec2::X);
                let c = Vec3::new(slot.key[0] as f32 + 0.5, slot.key[1] as f32 + 0.5, 0.0) * n * s;
                let edge = Vec3::new(d.x as f32, d.y as f32, 0.0);
                let local = c + edge * 0.5 * n * s + Vec3::Z * ((p.lo + p.hi) as f32 * 0.5 * s);
                out.push(Plume {
                    at: pose.to_world(local),
                    out: pose.rot * edge,
                    kg_s: (*m / dt) as f32,
                    temperature_c: (t0 + super::rise_of(h / (m * CP)) - KELVIN) as f32,
                    soot_kg_s: (*soot / dt) as f32,
                });
            }
        }
        self.layer.plumes = out;
    }

    /// Cells grown thin and cool, or all but empty, let go (what they held
    /// settled).
    fn layer_thin(&mut self, s: f32) {
        let grid = self.layer_grid(s);
        let ambient = f64::from(self.air.ambient_c);
        let width = grid.n as f32 * s;
        let flamed = &self.layer.flamed;
        let gone: Vec<[i32; 3]> = self
            .layer
            .cells
            .iter()
            .filter(|(k, c)| {
                let (t, depth) = state(c, (ambient, width, s));
                !flamed.contains(*k) && (depth < THIN_M && t - ambient < COOL_K || c.m < LEAST_KG)
            })
            .map(|(k, _)| *k)
            .collect();
        for k in gone {
            if let Some(c) = self.layer.cells.remove(&k) {
                self.layer.books.settled += c.h;
            }
            self.layer.pipes.remove(&k);
        }
    }
}

/// The layer columns under a fire's base: those whose middle lies within
/// its radius of its middle `local` (its object's frame), `diameter` across,
/// on cells `width` (m) wide; at least its own column `c`.
fn footprint(grid: Grid, (local, diameter, width): (Vec3, f32, f32), c: IVec2) -> Vec<IVec2> {
    let r = 0.5 * diameter;
    if r <= 0.5 * width || grid.n <= 0 {
        return vec![c];
    }
    let reach = (r / width).ceil() as i32;
    let mut out = Vec::new();
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let col = c + IVec2::new(dx, dy);
            let mid = (col.as_vec2() + glam::Vec2::splat(0.5)) * width;
            if (mid - local.truncate()).length() <= r {
                out.push(col);
            }
        }
    }
    if !out.contains(&c) {
        out.push(c);
    }
    out
}

/// The still matter's voxel at `local` (its frame).
fn object_voxel<K: Key>(p: &Physics<K>, local: Vec3) -> IVec3 {
    p.object(Owner::Still)
        .map_or(IVec3::ZERO, |o| o.voxel_at(local))
}

/// A pipe's flow (m³/s of layer gas) in a substep: from cell `a` (now),
/// to `b` (now; none: outside or not in the tick) with `inner` whether it
/// leads to a cell; voxels `s`, cells `width` wide, the substep and the
/// flow before.
fn flow(
    pipe: &Pipe,
    (a, b, inner): (Now, Option<Now>, bool),
    (s, width, dts, f): (f64, f64, f64, f64),
) -> f64 {
    let lo = f64::from(pipe.lo) * s;
    let hi = f64::from(pipe.hi) * s;
    if pipe.way == 4 {
        // (Up into the stacked cell over: a weir while it is not full.)
        return match b {
            Some(b) if b.depth < b.height - 1e-6 => {
                2.0 / 3.0 * WEIR_CD * width * (2.0 * a.g).sqrt() * a.depth.powf(1.5)
            }
            _ => 0.0,
        };
    }
    let open = hi - lo;
    if open <= 0.0 {
        return 0.0;
    }
    let w = f64::from(pipe.area) / open;
    // (The layer's depth under the opening's soffit.)
    let h = (hi - a.interface.max(lo)).clamp(0.0, open);
    if h <= 1e-9 {
        return 0.0;
    }
    if !inner {
        // (A vent: Emmons' law, in kg/s, as a volume of the layer's gas.)
        return 2.0 / 3.0 * VENT_CD * w * (2.0 * a.g).sqrt() * h.powf(1.5);
    }
    let Some(b) = b else { return 0.0 };
    if b.depth >= b.height - 1e-6 {
        return 0.0;
    }
    let head = b.interface.min(hi) - a.interface.max(lo);
    let mut next = (f + dts * w * h * a.g * head / width).max(0.0);
    let u = next / (w * h);
    next /= 1.0 + dts * a.g * MANNING * MANNING * u.abs() / h.powf(4.0 / 3.0);
    next
}

/// The layer's radiation out of its openings to the outside over `dt`
/// (s): through each vent's open face within the layer's depth under its
/// soffit, `ε_L σ (T_u⁴ − T_0⁴)`, the cold outside a black body (CFAST's
/// vents; Drysdale ch. 10's loss through the openings), at most half a
/// cell's heat a tick. Gives the heat let out (J).
fn shine_out(sheet: &mut Sheet, frame: Frame, dt: f64) -> f64 {
    let Sheet {
        slots, pipes, to, ..
    } = sheet;
    let mut out = 0.0;
    for slot in slots.iter_mut() {
        if slot.cell.m <= 0.0 || slot.cell.h <= 0.0 {
            continue;
        }
        let a = frame.now(&slot.cell);
        let (p0, p1) = slot.pipes;
        let mut area = 0.0;
        for j in p0..p1 {
            let (Some(pipe), Some(None)) = (pipes.get(j), to.get(j)) else {
                continue;
            };
            if pipe.way == 4 || pipe.to.is_some() {
                continue;
            }
            let (lo, hi) = (f64::from(pipe.lo) * frame.s, f64::from(pipe.hi) * frame.s);
            let open = hi - lo;
            let h = (hi - a.interface.max(lo)).clamp(0.0, open.max(0.0));
            if open > 0.0 {
                area += f64::from(pipe.area) * h / open;
            }
        }
        if area <= 0.0 {
            continue;
        }
        let eps_l = 1.0 - (-KAPPA * a.depth).exp();
        let q = eps_l * SIGMA * (a.t.powi(4) - frame.t0.powi(4)).max(0.0) * area * dt;
        let q = q.min(0.5 * slot.cell.h);
        slot.cell.h -= q;
        out += q;
    }
    out
}

/// The exchange flow between two cells' layers side by side at different
/// temperatures over the depth `h` both fill under their opening: the
/// hotter gas runs out along the ceiling and the cooler back under it, as
/// in a lock exchange (Benjamin 1968: each current half the depth at
/// `½ √(g' h)`, so `¼ W h √(g' h)` each way, `g' = g Δρ/ρ̄`). It is what
/// mixes a storey whose layer fills it to the floor, where no interface
/// lies to drive the spread. Equal volumes swap, from the substep's
/// start, at most a fifth of a cell's gas each way a substep; mass, heat,
/// soot and vapour are moved, never made.
fn exchange(sheet: &mut Sheet, frame: Frame, dts: f64) {
    let Sheet {
        slots, pipes, to, ..
    } = sheet;
    let nows: Vec<Now> = slots.iter().map(|x| frame.now(&x.cell)).collect();
    let start: Vec<Cell> = slots.iter().map(|x| x.cell).collect();
    let mut delta: Vec<[f64; 4]> = vec![[0.0; 4]; slots.len()];
    let mut any = false;
    for (i, slot) in slots.iter().enumerate() {
        let (Some(a), Some(ca)) = (nows.get(i), start.get(i)) else {
            continue;
        };
        if ca.m <= 0.0 {
            continue;
        }
        let (p0, p1) = slot.pipes;
        for j in p0..p1 {
            let (Some(pipe), Some(Some(k))) = (pipes.get(j), to.get(j)) else {
                continue;
            };
            let (Some(b), Some(cb)) = (nows.get(*k), start.get(*k)) else {
                continue;
            };
            // (Each pair once, from its hotter side.)
            if pipe.way == 4 || cb.m <= 0.0 || a.t <= b.t {
                continue;
            }
            let (lo, hi) = (f64::from(pipe.lo) * frame.s, f64::from(pipe.hi) * frame.s);
            let open = hi - lo;
            let h = hi - a.interface.max(b.interface).max(lo);
            if open <= 0.0 || h <= 1e-6 {
                continue;
            }
            let w = f64::from(pipe.area) / open;
            let g = frame.g * 2.0 * (a.t - b.t) / (a.t + b.t);
            let volume = 0.25 * w * h * (g * h).sqrt() * dts;
            let fa = (volume * a.rho / ca.m).min(0.2);
            let fb = (volume * b.rho / cb.m).min(0.2);
            let pa = [ca.m * fa, ca.h * fa, ca.soot * fa, ca.fuel * fa];
            let pb = [cb.m * fb, cb.h * fb, cb.soot * fb, cb.fuel * fb];
            if let Some(da) = delta.get_mut(i) {
                for (d, (x, y)) in da.iter_mut().zip(pa.iter().zip(&pb)) {
                    *d += y - x;
                }
            }
            if let Some(db) = delta.get_mut(*k) {
                for (d, (x, y)) in db.iter_mut().zip(pa.iter().zip(&pb)) {
                    *d += x - y;
                }
            }
            any = true;
        }
    }
    if !any {
        return;
    }
    for (slot, d) in slots.iter_mut().zip(&delta) {
        slot.cell.m = (slot.cell.m + d[0]).max(0.0);
        slot.cell.h += d[1];
        slot.cell.soot = (slot.cell.soot + d[2]).max(0.0);
        slot.cell.fuel = (slot.cell.fuel + d[3]).max(0.0);
    }
}

/// One substep `dts` of the sheet: each cell's flows, scaled so none
/// gives more than it holds, then every removal from the substep's start
/// and every addition; what leaves at vents summed by pipe. Gives the heat
/// let out (J).
fn substep(
    sheet: &mut Sheet,
    frame: Frame,
    dts: f64,
    vented: &mut BTreeMap<usize, (f64, f64, f64)>,
) -> f64 {
    let Sheet {
        slots,
        pipes,
        to,
        flux,
    } = sheet;
    let nows: Vec<Now> = slots.iter().map(|x| frame.now(&x.cell)).collect();
    for (slot, a) in slots.iter().zip(&nows) {
        let (p0, p1) = slot.pipes;
        let (Some(fluxes), Some(ps), Some(ends)) =
            (flux.get_mut(p0..p1), pipes.get(p0..p1), to.get(p0..p1))
        else {
            continue;
        };
        if slot.cell.m <= 0.0 || a.g <= 0.0 {
            fluxes.iter_mut().for_each(|x| *x = 0.0);
            continue;
        }
        let mut out = 0.0;
        for ((pipe, end), f) in ps.iter().zip(ends).zip(fluxes.iter_mut()) {
            let target = end.and_then(|b| nows.get(b).copied());
            *f = flow(
                pipe,
                (*a, target, pipe.to.is_some()),
                (frame.s, frame.width, dts, *f),
            );
            out += *f * dts * a.rho;
        }
        if out > slot.cell.m && out > 0.0 {
            let k = slot.cell.m / out;
            fluxes.iter_mut().for_each(|x| *x *= k);
        }
    }
    let mut moves: Vec<(Option<usize>, usize, [f64; 4])> = Vec::new();
    for (slot, a) in slots.iter_mut().zip(&nows) {
        if slot.cell.m <= 0.0 {
            continue;
        }
        let (p0, p1) = slot.pipes;
        let c0 = slot.cell;
        for j in p0..p1 {
            let f = flux.get(j).copied().unwrap_or(0.0);
            if f <= 0.0 {
                continue;
            }
            let share = (f * dts * a.rho / c0.m).min(1.0);
            let part = [c0.m * share, c0.h * share, c0.soot * share, c0.fuel * share];
            slot.cell.m -= part[0];
            slot.cell.h -= part[1];
            slot.cell.soot -= part[2];
            slot.cell.fuel -= part[3];
            moves.push((to.get(j).copied().flatten(), j, part));
        }
        slot.cell.m = slot.cell.m.max(0.0);
    }
    let mut out = 0.0;
    for (target, j, part) in moves {
        match target.and_then(|b| slots.get_mut(b)) {
            Some(b) => {
                b.cell.m += part[0];
                b.cell.h += part[1];
                b.cell.soot += part[2];
                b.cell.fuel += part[3];
            }
            None => {
                let e = vented.entry(j).or_default();
                e.0 += part[0];
                e.1 += part[1];
                e.2 += part[2];
                out += part[1];
            }
        }
    }
    out
}
