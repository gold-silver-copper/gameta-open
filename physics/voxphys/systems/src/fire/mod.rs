//! Fire in the matter (`docs/engine.md` §13): solid fuels lit by the
//! flux-time product of the flux on their most exposed face, burning at
//! Tewarson's rate on their bare faces (held at their ignition
//! temperature there; heat that takes the voxel past it gasifies it too),
//! stepping down their burn rows as their fuel goes, to their char or
//! burnt through (applied by `give_way`); a burning voxel's flame on the
//! faces about it; their heat release handed to the air as fires. It runs
//! at each heat tick's swap, on what the tick's slices read of each fuel
//! voxel (`Read`).

mod flame;
mod pool;
mod solid;
mod spray;

pub use flame::{Flame, FlameKind};
pub(crate) use pool::{BESIDE_W_M2, Burnt, Lit, PoolFireSum, Pools, burn};

use std::collections::BTreeMap;
use std::time::Duration;

use glam::IVec3;
use voxphys_matter::{Burns, MaterialId, Materials};

use crate::air::Burner;
use crate::{Key, Owner, Physics};

/// Burn states (`Burn::state`).
pub(crate) const HEATING: u8 = 1;
pub(crate) const BURNING: u8 = 2;
pub(crate) const OUT: u8 = 3;

/// The flux-time product halves in this time while the flux is under the
/// critical (s; estimated).
const FTP_HALF_S: f32 = 60.0;
/// A pilot's flame lights a film at or over its flash point within this
/// height over the film's surface (m; estimated: the vapour over a pool
/// at its flash point is flammable only near it).
const PILOT_M: f32 = 0.15;

/// What the fire reads of a row with `burns` (and `thermal`): its burning,
/// the solid it is of, the fuel it holds over its char (kg a cubic metre
/// of voxel), its next burn row down, whether it is its solid's char, the
/// flux-time product that lights it (W²·s/m⁴).
#[derive(Debug, Clone, Copy)]
pub(crate) struct FuelRow {
    pub(crate) burns: Burns,
    pub(crate) solid: MaterialId,
    pub(crate) fuel_kg_m3: f32,
    pub(crate) next: Option<MaterialId>,
    pub(crate) char: bool,
    pub(crate) ftp_ignites: f32,
}

impl FuelRow {
    /// Whether a voxel of it can light: it holds fuel.
    pub(crate) fn lights(&self) -> bool {
        !self.char && self.fuel_kg_m3 > 0.0
    }
}

/// The rows that burn, by material.
#[derive(Debug, Clone, Default)]
pub(crate) struct FuelRows {
    rows: Vec<Option<FuelRow>>,
}

impl FuelRows {
    /// Read from `materials`, ambient `ambient_c` (°C): a row with its
    /// burn rows (`Materials::burnt`) is a chain down to its char (its
    /// last, if it chars); a row that burns outside any chain is its own.
    fn of(materials: &Materials, ambient_c: f32) -> Self {
        let n = materials.len();
        let id = |i: usize| u8::try_from(i).ok().map(MaterialId);
        // (Each row's base and its char's fill, from the chains.)
        let mut chain: Vec<Option<(MaterialId, f32, bool)>> = vec![None; n];
        for i in 0..n {
            let Some(base) = id(i) else { continue };
            let Some(m) = materials.get(base) else {
                continue;
            };
            let Some(burns) = m.burns.filter(|b| b.steps > 0) else {
                continue;
            };
            let mut rows = vec![base];
            while let Some(next) = rows.last().and_then(|r| materials.burnt(*r)) {
                if rows.contains(&next) || rows.len() > 255 {
                    break;
                }
                rows.push(next);
            }
            let chars = burns.char > 0.0;
            let char_fill = match rows.last() {
                Some(last) if chars => materials.get(*last).map_or(0.0, |m| m.fill),
                _ => 0.0,
            };
            let len = rows.len();
            for (k, r) in rows.into_iter().enumerate() {
                if let Some(slot) = chain.get_mut(usize::from(r.0)) {
                    *slot = Some((base, char_fill, chars && k + 1 == len && len > 1));
                }
            }
        }
        let rows = (0..n)
            .map(|i| {
                let me = id(i)?;
                let m = materials.get(me)?;
                // (A row burns only with its heat: the slice reads it.)
                let burns = m.burns.filter(|_| m.thermal.is_some())?;
                let (solid, char_fill, char) = chain
                    .get(i)
                    .copied()
                    .flatten()
                    .unwrap_or_else(|| (me, m.fill * burns.char.clamp(0.0, 1.0), false));
                let rise = f64::from((burns.ignites_c - ambient_c).max(0.0));
                let ftp =
                    std::f64::consts::FRAC_PI_4 * f64::from(burns.ignition_inertia) * rise * rise;
                Some(FuelRow {
                    burns,
                    solid,
                    fuel_kg_m3: m.density_kg_m3 * (m.fill - char_fill).max(0.0),
                    next: materials.burnt(me),
                    char,
                    ftp_ignites: ftp as f32,
                })
            })
            .collect();
        Self { rows }
    }

    /// Material `id`'s, if it burns.
    pub(crate) fn get(&self, id: MaterialId) -> Option<&FuelRow> {
        self.rows.get(usize::from(id.0)).and_then(Option::as_ref)
    }

    fn any(&self) -> bool {
        self.rows.iter().any(Option::is_some)
    }
}

/// What a heat slice read of a fuel voxel over its share of the tick: its
/// cell in its brick, the flux on its most exposed bare face were it at
/// ambient (W/m²: what lights it), the heat its burning bare faces took
/// to gasify it (J), the area of its faces onto its own char (m²: they
/// burn too), and the area of its faces burning (m²) and their outward
/// sum (in its object's frame).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Read {
    pub(crate) cell: u16,
    pub(crate) q: f32,
    pub(crate) gasify: f64,
    pub(crate) char_area: f32,
    pub(crate) burn_area: f32,
    pub(crate) out: [i8; 3],
}

/// The faces a flame's flux falls on (W/m², absorbed by the face's
/// emissivity) over the next heat tick, by brick: (cell, way, flux),
/// sorted.
pub(crate) type Flamed = BTreeMap<[i32; 3], Vec<(u16, u8, f32)>>;

/// What the slices read of one owner's fuel and its flames, for a heat
/// slice.
pub(crate) struct FireCtx<'a> {
    pub(crate) rows: &'a FuelRows,
    pub(crate) flamed: Option<&'a Flamed>,
}

/// Where the fire's mass and heat went: fuel burned (kg), the heat it
/// released (J), and how many times a liquid put a burning voxel out.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FireBooks {
    pub burned_kg: f64,
    pub released_j: f64,
    pub put_out: u64,
}

/// What a fire handed to the air is of (as its flame is drawn), the soot
/// it makes and the fuel it gasifies (kg/s).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Kind {
    pub(crate) kind: FlameKind,
    pub(crate) soot_kg_s: f32,
    pub(crate) fuel_kg_s: f32,
}

/// The fire's own state, in `Physics`.
#[derive(Debug, Default)]
pub(crate) struct FireState {
    rows: Option<FuelRows>,
    /// What this tick's slices read of the fuel voxels: (owner, brick,
    /// read), in slice order.
    pub(crate) read: Vec<(Owner, IVec3, Read)>,
    pub(crate) flamed: BTreeMap<Owner, Flamed>,
    /// Burn rows due to step down (from, to; to none: burnt through), by
    /// voxel.
    pub(crate) due: BTreeMap<(Owner, [i32; 3]), (MaterialId, Option<MaterialId>)>,
    /// The fires the air takes, from the last tick's burning: the solids'
    /// (by owner and brick) and the pools' (by burning area).
    pub(crate) fires: Vec<(Burner, Kind)>,
    pub(crate) pools: Vec<(Burner, Kind)>,
    /// The lit drops' fires, by metre cube, from the last step.
    pub(crate) sprays: Vec<(Burner, Kind)>,
    /// Sparks this step: voxels knocked out hot (the world, °C).
    pub(crate) sparks: Vec<(glam::Vec3, f32)>,
    /// How far the flame has crossed each film beside a burning one (m).
    pub(crate) crossing: BTreeMap<(Owner, [i32; 3]), f32>,
    /// Whether the flames about the burning faces are to be found again
    /// (a voxel lit or out, matter come or gone).
    pub(crate) spread_dirty: bool,
    /// Films lit (at the last heat tick, and lit since).
    pub(crate) lit_films: usize,
    /// The flames as drawn, from the last air tick (the fires inside a
    /// compartment held to its share of the ventilation limit, the rest
    /// at its vents).
    pub(crate) flames: Vec<Flame>,
    /// Voxels burning at the last tick.
    pub(crate) burning: usize,
    /// The fire's time inside the heat's (taken out of it for `MatterWork`).
    pub(crate) time: Duration,
    pub(crate) items: usize,
    pub(crate) books: FireBooks,
}

impl FireState {
    /// The rows that burn, read from `materials` if they are not yet.
    pub(crate) fn rows(&mut self, materials: &Materials, ambient_c: f32) -> &FuelRows {
        self.rows
            .get_or_insert_with(|| FuelRows::of(materials, ambient_c))
    }

    pub(crate) fn rows_ref(&self) -> Option<&FuelRows> {
        self.rows.as_ref()
    }

    /// The rows are read again before they are next used.
    pub(crate) fn forget_rows(&mut self) {
        self.rows = None;
    }

    /// Whether any row burns (the rows read).
    pub(crate) fn any(&self) -> bool {
        self.rows.as_ref().is_some_and(FuelRows::any)
    }
}

impl<K: Key> Physics<K> {
    /// The fire's counter for the matter stage: voxels burning and burn
    /// rows due.
    pub(crate) fn fire_busy(&self) -> usize {
        self.fire.burning + self.fire.due.len() + self.fire.lit_films
    }

    /// `owner`'s voxels burning, in sorted order.
    pub fn burning(&self, owner: Owner) -> Vec<IVec3> {
        let Some(object) = self.object(owner) else {
            return Vec::new();
        };
        let mut out: Vec<IVec3> = Vec::new();
        for (key, brick) in object.layers().burn.bricks() {
            let lit = brick.iter().enumerate().filter(|(_, b)| b.state == BURNING);
            out.extend(lit.map(|(i, _)| solid::voxel_of(key, i as u16)));
        }
        out
    }

    /// Where the fire's fuel and heat went so far.
    pub fn fire_books(&self) -> FireBooks {
        self.fire.books
    }
}
