//! The air the matter sits in (contract §5): its ambient temperature, and
//! the hot layer under the ceilings of the still matter, CFAST's two zones
//! laid out as cells (`Air::cell_m` square) under each ceiling. Each cell
//! holds a layer's mass, its heat over ambient, soot and fuel vapour; it
//! spreads to the cells beside it as an upside-down shallow liquid driven
//! by reduced gravity `g' = g (T_u − T_0)/T_u`, leaves at openings to the
//! outside by Emmons' vent law, rises into the stacked cell over it in a
//! tall run, takes what plumes put in under it (Heskestad's entrainment)
//! and gives and takes heat at the matter's faces (`Surroundings`).
//! Flames also radiate as point sources to the faces near them.

mod gas;
mod room;
pub(crate) mod runs;
mod tick;

use std::collections::{BTreeMap, BTreeSet};

use glam::{IVec3, Vec3};

use crate::Map;
use crate::heat::{Face, Gas, Surroundings};
use crate::{Key, Owner, Physics};

pub(crate) use gas::{Met, View};
pub(crate) use room::HUGGETT_J_KG;
pub(crate) use runs::fire_run;

/// The air: its ambient temperature (°C); the hot layer's cells (m) and
/// tall runs' stacks (m); whether bare faces lose heat at all (false: each
/// is adiabatic, for conduction alone); the leakage of a closed
/// compartment (its share of the wall area open); and the point sources
/// of radiation (how many, and how far they reach, m); the wind (m/s over
/// the still matter's x and y: nought, the default, costs nothing), which
/// leans flames along it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Air {
    pub ambient_c: f32,
    pub cell_m: f32,
    pub stack_m: f32,
    pub surface_loss: bool,
    pub leakage: f32,
    pub radiant_sources: u32,
    pub radiant_reach_m: f32,
    pub wind: glam::Vec2,
}

impl Default for Air {
    fn default() -> Self {
        Self {
            ambient_c: 20.0,
            cell_m: 1.0,
            stack_m: 4.0,
            surface_loss: true,
            leakage: 1e-4,
            radiant_sources: 64,
            radiant_reach_m: 3.0,
            wind: glam::Vec2::ZERO,
        }
    }
}

/// A fire of fixed power the user places (a gas burner, a test's source):
/// where it burns (the world: the middle of its base), its heat release
/// (W), its diameter (m) and the share of it radiated (`χ_r`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Burner {
    pub at: Vec3,
    pub power_w: f32,
    pub diameter_m: f32,
    pub radiant: f32,
}

/// A layer cell as drawn: the box its layer fills (the world), its
/// temperature and its soot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Smoke {
    pub lo: Vec3,
    pub hi: Vec3,
    pub temperature_c: f32,
    pub soot_kg_m3: f32,
}

/// What a vent lets out: where (the world), which way, how much (kg/s),
/// how hot, and its soot (kg/s).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plume {
    pub at: Vec3,
    pub out: Vec3,
    pub kg_s: f32,
    pub temperature_c: f32,
    pub soot_kg_s: f32,
}

/// The specific heat of the layer's gas (J/kg·K) and the density of air
/// times its temperature (kg·K/m³: the ideal gas at one atmosphere).
pub(crate) const CP: f64 = 1000.0;
/// How the specific heat of hot gas grows with its rise (J/kg·K per K of
/// rise over `CP`: combustion gases read 1,100 near 1,000 K and 1,400–1,500
/// past 2,000 K, dissociation in it), so the 3.0 MJ a kilogram of air burns
/// with reaches about 2,300 K with nothing lost, a flame's own temperature.
const CP_RISE: f64 = 0.25 / CP;
/// The specific heat of unburnt fuel vapour (J/kg·K; estimated: hydrocarbon
/// vapours near 1,000 K, 2.5–3.3 kJ/kg·K).
pub(crate) const CP_VAPOUR: f64 = 2500.0;
pub(crate) const RHO_T: f64 = 353.0;
/// The layer's absorption coefficient (1/m; estimated: Drysdale gives
/// 0.5–1.5 for sooty layers).
pub(crate) const KAPPA: f64 = 1.0;
/// Below this depth (m) and this heat over ambient (K) a cell is let go
/// (estimated).
const THIN_M: f64 = 0.01;
const COOL_K: f64 = 5.0;

/// A layer cell: its span (voxel z `[lo, hi)`: `hi` its ceiling), its mass
/// (kg), heat over ambient (J), soot and fuel vapour (kg).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Cell {
    pub(crate) lo: i32,
    pub(crate) hi: i32,
    pub(crate) m: f64,
    pub(crate) h: f64,
    pub(crate) soot: f64,
    pub(crate) fuel: f64,
}

/// A point source of radiation: where (the world), what it radiates (W),
/// the cell it is of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Source {
    pub(crate) at: Vec3,
    pub(crate) power_w: f64,
    pub(crate) cell: [i32; 3],
    /// Its flame's radius and height (m); `at` a third of the way up it.
    pub(crate) flame: (f32, f32),
}

impl Source {
    /// How far it is seen (m), the air's `reach` at least: its flame's tip.
    pub(crate) fn reach(&self, reach: f32) -> f32 {
        reach.max(self.flame.0).max(self.flame.1)
    }

    /// Whether `at` (the world) stands in its flame: one taller than it is
    /// wide (a low wide burning is a surface, not a flame to stand in).
    pub(crate) fn engulfs(&self, at: Vec3) -> bool {
        let to = at - self.at;
        let (radius, height) = self.flame;
        height >= 2.0 * radius
            && to.truncate().length() <= radius
            && (-height / 3.0..=2.0 * height / 3.0).contains(&to.z)
    }
}

/// Where the air's heat went (J): released into it by fires, taken by the
/// matter's faces (less what they gave it), let out at vents, and let go
/// with cells grown thin and cool or lost with their ceilings.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Books {
    pub(crate) released: f64,
    pub(crate) to_matter: f64,
    pub(crate) vented: f64,
    pub(crate) settled: f64,
    /// Burnt at vent flames, outside.
    pub(crate) vent_flames: f64,
}

/// The hot layer's state, in `Physics`.
#[derive(Debug, Default)]
pub(crate) struct AirState {
    /// Each layer column's open runs (derived: read again where an edit
    /// touched it).
    pub(crate) runs: Map<[i32; 2], Vec<runs::Run>>,
    /// Each cell's pipes and their flows (m³/s), by cell (derived; looked
    /// up, never walked for an order).
    pub(crate) pipes: Map<[i32; 3], (Vec<runs::Pipe>, Vec<f64>)>,
    /// The cells, by layer column and ceiling.
    pub(crate) cells: BTreeMap<[i32; 3], Cell>,
    pub(crate) burners: Vec<Option<Burner>>,
    pub(crate) steps: u64,
    pub(crate) sources: Vec<Source>,
    /// The bricks each source sees (sorted), and the edit they were seen at.
    pub(crate) seen: gas::Seen,
    pub(crate) seen_at: u64,
    /// The same of each body within a source's reach (its bricks; read
    /// again while it moves), and the edit they were seen at.
    pub(crate) seen_of: BTreeMap<Owner, gas::Seen>,
    pub(crate) seen_of_at: u64,
    /// The cells whose ceiling a flame strikes.
    pub(crate) flamed: BTreeSet<[i32; 3]>,
    pub(crate) plumes: Vec<Plume>,
    /// What the faces took from the gas outside them over the last heat
    /// slices (J), by cell, to be taken from them.
    pub(crate) faces: Vec<([i32; 3], f64)>,
    /// The layer columns an edit touched since the last tick.
    pub(crate) touched: BTreeSet<[i32; 2]>,
    /// The still matter's edits seen.
    pub(crate) edits: u64,
    /// The voxels of the edit under way only made another row (sorted
    /// by `air_touched`; taken by it).
    pub(crate) rerowed: Vec<IVec3>,
    /// The compartments found, by their least cell, and each cell's.
    pub(crate) rooms: BTreeMap<[i32; 3], room::Room>,
    pub(crate) room_of: Map<[i32; 3], [i32; 3]>,
    /// The fresh air (kg) each compartment, by its seed, still holds of
    /// what it held (none listed: all of it), and the air (kg/s) its fires
    /// could burn at the last air tick.
    pub(crate) air_left: BTreeMap<[i32; 3], f64>,
    pub(crate) air_now: BTreeMap<[i32; 3], f64>,
    pub(crate) books: Books,
}

impl Cell {
    /// An empty cell spanning `[lo, hi)`.
    pub(crate) fn empty(lo: i32, hi: i32) -> Self {
        Self {
            lo,
            hi,
            m: 0.0,
            h: 0.0,
            soot: 0.0,
            fuel: 0.0,
        }
    }

    /// Its gas's heat capacity (J/K): the air's and the fuel vapour's.
    pub(crate) fn capacity(&self) -> f64 {
        let fuel = self.fuel.clamp(0.0, self.m.max(0.0));
        (self.m - fuel) * CP + fuel * CP_VAPOUR
    }

    /// Its gas's temperature over ambient (K): `h` the integral of its
    /// specific heat.
    pub(crate) fn rise(&self) -> f64 {
        rise_of(self.h.max(0.0) / self.capacity())
    }
}

/// The rise (K) of gas holding `flat` kelvin's worth of heat at `CP`.
pub(crate) fn rise_of(flat: f64) -> f64 {
    ((1.0 + 2.0 * CP_RISE * flat).sqrt() - 1.0) / CP_RISE
}

impl AirState {
    /// Whether the layer gives the faces anything but the ambient air.
    pub(crate) fn active(&self) -> bool {
        !self.cells.is_empty() || !self.sources.is_empty()
    }
}

impl<K: Key> Physics<K> {
    /// Sets the air (`Air`).
    pub fn set_air(&mut self, air: Air) {
        self.air = air;
        self.core.set_ambient_c(air.ambient_c);
        self.layer.runs.clear();
        self.layer.pipes.clear();
        self.layer.seen.clear();
        self.layer.seen_of.clear();
        self.layer.rooms.clear();
        self.layer.room_of.clear();
    }

    /// The wind now (m/s over the still matter's x and y): flames lean
    /// along it from the next time they are read.
    pub fn set_wind(&mut self, wind: glam::Vec2) {
        self.air.wind = wind;
        self.fire.spread_dirty = true;
    }

    /// The air.
    pub fn air(&self) -> Air {
        self.air
    }

    /// Lights a fire of fixed power (`Burner`), from the next air tick.
    /// Gives its index.
    pub fn add_burner(&mut self, burner: Burner) -> usize {
        self.layer.burners.push(Some(burner));
        self.layer.burners.len() - 1
    }

    /// Changes burner `i` (none: put out).
    pub fn set_burner(&mut self, i: usize, burner: Option<Burner>) {
        if let Some(b) = self.layer.burners.get_mut(i) {
            *b = burner;
        }
    }

    /// Each layer cell holding gas, as the box its layer fills, in the
    /// cells' sorted order.
    pub fn smoke(&self) -> Vec<Smoke> {
        let Some((object, pose)) = self.placed(Owner::Still) else {
            return Vec::new();
        };
        let s = object.voxel_m();
        let n = self.layer_grid(s).n as f32;
        let ambient = f64::from(self.air.ambient_c);
        self.layer
            .cells
            .iter()
            .filter(|(_, c)| c.m > 0.0)
            .map(|(k, c)| {
                let (t, depth) = tick::state(c, (ambient, n * s, s));
                let (x, y) = (k[0] as f32 * n * s, k[1] as f32 * n * s);
                let top = c.hi as f32 * s;
                let lo = pose.to_world(Vec3::new(x, y, top - depth as f32));
                let hi = pose.to_world(Vec3::new(x + n * s, y + n * s, top));
                let volume = depth * f64::from(n * s).powi(2);
                Smoke {
                    lo: lo.min(hi),
                    hi: lo.max(hi),
                    temperature_c: t as f32,
                    soot_kg_m3: if volume > 0.0 {
                        (c.soot / volume) as f32
                    } else {
                        0.0
                    },
                }
            })
            .collect()
    }

    /// Each vent's outflow at the last air tick.
    pub fn plumes(&self) -> &[Plume] {
        &self.layer.plumes
    }

    /// The gas that bare face `face` meets now: the user's surroundings if
    /// set, else the engine's air.
    pub fn gas(&self, face: &Face) -> Gas {
        if let Some(s) = self.heat.surroundings() {
            return s.gas(face);
        }
        match self.layer_view(face.owner) {
            Some(view) => view.gas(face),
            None => gas::ambient(self.air.ambient_c, 0.9),
        }
    }

    /// The layer's grid for voxels `s`.
    pub(crate) fn layer_grid(&self, s: f32) -> runs::Grid {
        let s = s.max(1e-6);
        runs::Grid {
            n: (self.air.cell_m / s).round().max(1.0) as i32,
            k: (self.air.stack_m / s).round().max(1.0) as i32,
        }
    }

    /// The hot layer's counter for the matter stage: its cells and the
    /// burners and fires alight.
    pub(crate) fn air_busy(&self) -> usize {
        self.layer.cells.len()
            + self.layer.burners.iter().flatten().count()
            + self.fire.fires.len()
            + self.fire.pools.len()
            + self.fire.sprays.len()
    }

    /// `owner`'s voxels `changed` changed: on the still matter, the layer
    /// columns over them read again.
    pub(crate) fn air_touched(&mut self, owner: Owner, changed: &[IVec3]) {
        let mut rerowed = std::mem::take(&mut self.layer.rerowed);
        if owner != Owner::Still || changed.is_empty() {
            return;
        }
        rerowed.sort_by_key(|p| p.to_array());
        let moved = |p: &&IVec3| {
            rerowed
                .binary_search_by_key(&p.to_array(), |q| q.to_array())
                .is_err()
        };
        if changed.iter().filter(moved).count() == 0 {
            return;
        }
        self.layer.edits += 1;
        if self.layer.runs.is_empty() && self.layer.cells.is_empty() {
            return;
        }
        let Some(s) = self.object(owner).map(|o| o.voxel_m()) else {
            return;
        };
        let grid = self.layer_grid(s);
        for p in changed.iter().filter(moved) {
            let c = grid.column_of(*p);
            self.layer.touched.insert(c.to_array());
        }
    }

    /// Voxels `changed` of the still matter's grid came or went as barriers:
    /// the layer columns over them read again, and what the sources see.
    pub(crate) fn layer_touched(&mut self, changed: &[IVec3]) {
        self.layer.edits += 1;
        let Some(s) = self.object(Owner::Still).map(|o| o.voxel_m()) else {
            return;
        };
        let grid = self.layer_grid(s);
        self.layer
            .touched
            .extend(changed.iter().map(|p| grid.column_of(*p).to_array()));
    }

    /// `joules` taken from layer cell `key`, up to what it holds: what it
    /// gave.
    pub(crate) fn layer_gives(&mut self, key: [i32; 3], joules: f64) -> f64 {
        let Some(c) = self.layer.cells.get_mut(&key) else {
            return 0.0;
        };
        let gave = joules.min(c.h).max(0.0);
        c.h -= gave;
        self.layer.books.to_matter += gave;
        gave
    }

    /// `kg` of fuel vapour boiled off the film on `owner`'s voxel `floor`
    /// joins the layer cell over it, unburnt (on the still matter: the
    /// layer lies nowhere else; in the open it is gone to the air).
    pub(crate) fn vapour_up(&mut self, owner: Owner, floor: IVec3, kg: f64) {
        if owner != Owner::Still || kg <= 0.0 || !kg.is_finite() {
            return;
        }
        let Some(s) = self.object(owner).map(|o| o.voxel_m()) else {
            return;
        };
        let grid = self.layer_grid(s);
        let p = floor + IVec3::Z;
        let c = grid.column_of(p);
        let runs = self.layer_runs(grid, c);
        if let Some(((lo, hi), false)) = grid.span_at(&runs, p.z) {
            let cell = self
                .layer
                .cells
                .entry([c.x, c.y, hi])
                .or_insert_with(|| Cell::empty(lo, hi));
            // (Gas of the layer: its mass too.)
            cell.fuel += kg;
            cell.m += kg;
        }
    }
}
