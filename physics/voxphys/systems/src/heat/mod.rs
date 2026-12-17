//! Heat in the matter (`docs/engine.md` §13): one temperature per voxel of
//! a row with `thermal`, kept only where it differs from ambient (hot
//! bricks, `Layers::heat`). It ticks every `Rates::heat_every` steps, the
//! tick's work spread over them: conduction across faces (explicit, the
//! row's tables read at the tick's start) and an exact relaxation toward
//! the gas at bare faces (`Surroundings`), into each voxel's `gain`; at
//! the tick's end every gain is taken into the voxel's temperature through
//! its row's enthalpy. Energy is booked in one ledger (`Ledger`).

mod slice;
mod swap;
mod touch;

use std::collections::BTreeMap;
use std::time::Instant;

use glam::{IVec3, Vec3};
use voxphys_matter::{Heat, MaterialId, Materials, Object, Table16, Thermal};

use crate::{Key, Owner, Physics, SystemWork};

/// Stefan–Boltzmann's constant (W/m²·K⁴).
pub(crate) const SIGMA: f64 = 5.670374e-8;
/// Kelvin at 0 °C.
pub(crate) const KELVIN: f64 = 273.15;
/// A brick is hot while a voxel in it is this far from ambient (K;
/// estimated).
pub(crate) const HOT_K: f32 = 0.5;
/// The temperatures a voxel is kept between (°C).
pub(crate) const COLDEST_C: f32 = -273.0;
pub(crate) const HOTTEST_C: f32 = 5000.0;
/// The share of the plastic work of crushing that becomes heat (Taylor &
/// Quinney 1934).
pub(crate) const CRUSH_HEAT: f64 = 0.9;
/// The most substeps a tick is cut into for a row that would be unstable
/// in one.
const MOST_SUBSTEPS: u32 = 256;

/// A bare face of a voxel, where its heat meets the gas: whose voxel, the
/// way it faces (0 +x, 1 −x, 2 +y, 3 −y, 4 +z, 5 −z, in its object's
/// frame), and its middle and outward normal in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    pub owner: Owner,
    pub voxel: IVec3,
    pub dir: u8,
    pub at: Vec3,
    pub normal: Vec3,
}

/// The gas at a face: its temperature for convection (°C) and the
/// convective coefficient (W/m²·K); the temperature of what radiates onto
/// the face (°C) and the effective emissivity between them (the face's
/// own, the configuration and any layer folded in); and the flux absorbed
/// from flames and point sources (W/m², already times the face's
/// emissivity).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gas {
    pub t_c: f32,
    pub alpha: f32,
    pub t_rad_c: f32,
    pub eps_rad: f32,
    pub extra_w_m2: f32,
}

impl Gas {
    /// Nothing at all: the face is adiabatic.
    pub const NONE: Self = Self {
        t_c: 0.0,
        alpha: 0.0,
        t_rad_c: 0.0,
        eps_rad: 0.0,
        extra_w_m2: 0.0,
    };
}

/// What surrounds the matter, to its heat: the gas at each bare face.
/// Replaces the engine's own air for heat exchange (`set_surroundings`).
pub trait Surroundings: Send + Sync {
    fn gas(&self, face: &Face) -> Gas;
}

/// Where the energy went (J, summed in doubles): what the matter holds
/// over ambient (`stored`: its voxels' heat and this tick's gains); what
/// fire released into it, crushing made of its work, and the user (or a
/// held temperature) added; what it gave the air, what left with matter
/// knocked out, taken away or changed, what was let go with a brick gone
/// cold, and what boiled off or gasified a burning fuel. The books balance:
/// `released + crush + added = Δstored + air + gone + settled + boiled`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ledger {
    pub stored: f64,
    pub released: f64,
    pub crush: f64,
    pub added: f64,
    pub air: f64,
    pub gone: f64,
    pub settled: f64,
    pub boiled: f64,
}

impl Ledger {
    /// What the books do not account for (J): nought when they balance.
    pub fn imbalance(&self, stored_before: f64) -> f64 {
        self.released + self.crush + self.added
            - (self.stored - stored_before)
            - self.air
            - self.gone
            - self.settled
            - self.boiled
    }
}

/// What the heat reads of a row with `thermal`: its mass a cubic metre of
/// voxel (its density times its fill), its fill and density, its tables,
/// and the pressure (Pa) that strips it off as a coat.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Row {
    pub(crate) kg_m3: f32,
    pub(crate) fill: f32,
    pub(crate) density: f32,
    pub(crate) thermal: Thermal,
    pub(crate) strip_pa: f32,
    /// Whether its conductivity is one value throughout.
    pub(crate) k_constant: bool,
    /// The temperature (°C) it falls out at (`Gives` into nothing, with no
    /// latent heat: glass out of its frame), if it does.
    pub(crate) falls_c: Option<f32>,
}

impl Row {
    /// The heat (J) a voxel `kg` of it holds at `theta` over ambient
    /// `ambient_c`.
    pub(crate) fn energy(&self, kg: f64, theta: f32, ambient_c: f32) -> f64 {
        let c: &Table16 = &self.thermal.specific_heat;
        kg * (c.integral(ambient_c + theta) - c.integral(ambient_c))
    }
}

/// The rows with `thermal`, by material.
#[derive(Debug, Clone, Default)]
pub(crate) struct Rows {
    rows: Vec<Option<Row>>,
    /// The least pressure (Pa) that strips a coat of any row: none if no
    /// row insulates.
    pub(crate) least_strip_pa: Option<f32>,
}

impl Rows {
    fn of(materials: &Materials) -> Self {
        let rows: Vec<Option<Row>> = (0..materials.len())
            .map(|i| {
                let m = materials.get(MaterialId(u8::try_from(i).ok()?))?;
                Some(Row {
                    kg_m3: m.voxel_density(),
                    fill: m.fill,
                    density: m.density_kg_m3,
                    thermal: m.thermal?,
                    strip_pa: m.crush_mpa * 1e6,
                    k_constant: m.thermal?.conductivity.is_constant(),
                    falls_c: m
                        .gives
                        .filter(|g| g.into.is_none() && g.latent_j_kg <= 0.0)
                        .map(|g| g.at_c),
                })
            })
            .collect();
        let least_strip_pa = rows.iter().flatten().map(|r| r.strip_pa).reduce(f32::min);
        Self {
            rows,
            least_strip_pa,
        }
    }

    /// Material `id`'s, if it has `thermal`.
    pub(crate) fn get(&self, id: MaterialId) -> Option<&Row> {
        self.rows.get(usize::from(id.0)).and_then(Option::as_ref)
    }

    pub(crate) fn any(&self) -> bool {
        self.rows.iter().any(Option::is_some)
    }
}

/// Where heat handed in came from (booked by its source).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    Crush,
    Added,
}

/// The tick under way: its step (0 to `heat_every − 1`), its length (s),
/// the hot bricks listed at its start (owner order, then key order) and,
/// by owner, their keys (sorted), the substeps it runs in, and the largest
/// rate (ΣG/C, 1/s) its conduction met.
#[derive(Debug, Clone, Default)]
pub(crate) struct Tick {
    step: u32,
    dt: f32,
    list: Vec<(Owner, IVec3)>,
    listed: BTreeMap<Owner, Vec<[i32; 3]>>,
    substeps: u32,
    rate: f32,
    /// What its slices went through: voxels and bare faces.
    pub(crate) voxels: usize,
    pub(crate) faces: usize,
}

/// The heat's own state, in `Physics`.
#[derive(Default)]
pub(crate) struct HeatState {
    rows: Option<Rows>,
    surroundings: Option<Box<dyn Surroundings>>,
    tick: Tick,
    pending: Vec<(Owner, IVec3, f64, Source)>,
    holds: BTreeMap<(Owner, [i32; 3]), f32>,
    ledger: Ledger,
    /// What the last finished tick went through (voxels, bare faces).
    pub(crate) last_tick: (usize, usize),
    /// The ticks swapped so far (what the load reads its temperatures
    /// again after).
    pub(crate) swaps: u64,
}

impl HeatState {
    pub(crate) fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// The rows, if read.
    pub(crate) fn rows_ref(&self) -> Option<&Rows> {
        self.rows.as_ref()
    }

    /// The user's surroundings, if set.
    pub(crate) fn surroundings(&self) -> Option<&dyn Surroundings> {
        self.surroundings.as_deref()
    }

    /// The length of the tick's swaps (s): its length over its substeps.
    pub(crate) fn sub_dt(&self) -> f32 {
        self.tick.dt / self.tick.substeps.max(1) as f32
    }

    /// The books, to write.
    pub(crate) fn ledger_mut(&mut self) -> &mut Ledger {
        &mut self.ledger
    }

    /// The rows, made from `materials` if they are not yet.
    pub(crate) fn rows(&mut self, materials: &Materials) -> &Rows {
        self.rows.get_or_insert_with(|| Rows::of(materials))
    }

    /// The rows are made again before they are next read (the table
    /// changed).
    pub(crate) fn forget_rows(&mut self) {
        self.rows = None;
    }
}

/// Voxel `p`'s heat layer entry in `object`, and its row, if it has one.
pub(crate) fn row_of<'a>(rows: &'a Rows, object: &Object, p: IVec3) -> Option<&'a Row> {
    object.get(p).and_then(|v| rows.get(v.material))
}

/// What every heat entry of `object` holds over ambient (J).
pub(crate) fn stored_in(rows: &Rows, object: &Object, ambient_c: f32) -> f64 {
    let kg = f64::from(object.voxel_m()).powi(3);
    let mut sum = 0.0;
    for (key, brick) in object.layers().heat.bricks() {
        let read = object.brick_reader(key);
        for (i, h) in brick.iter().enumerate() {
            if *h == Heat::default() {
                continue;
            }
            let row = read
                .and_then(|r| r.get(i))
                .and_then(|v| rows.get(v.material));
            let held = row.map_or(0.0, |r| {
                r.energy(kg * f64::from(r.kg_m3), h.theta, ambient_c)
            });
            sum += held + f64::from(h.gain);
        }
    }
    sum
}

impl<K: Key> Physics<K> {
    /// Every owner, in `Owner` order (the still matter, then the bodies by
    /// id).
    pub(crate) fn owners(&self) -> Vec<Owner> {
        let bodies = self.bodies().map(|(id, _)| Owner::Body(id));
        std::iter::once(Owner::Still).chain(bodies).collect()
    }

    /// Replaces the engine's own air for heat exchange at bare faces with
    /// `surroundings` (a fixed climate, a test's gas); none: back to it.
    /// While it is set, every brick holding a voxel of a row with
    /// `thermal` takes part in each heat tick, hot or not: the
    /// surroundings may heat any face.
    pub fn set_surroundings(&mut self, surroundings: Option<Box<dyn Surroundings>>) {
        self.heat.surroundings = surroundings;
        self.busy.hot_bricks = self.busy.hot_bricks.max(1);
    }

    /// Every brick of every owner holding a voxel of a row with `thermal`
    /// given a heat brick (cold), so that the tick lists it.
    fn list_all_thermal(&mut self) {
        let rows = self.heat.rows(self.core.materials());
        let owners: Vec<K> = std::iter::once(Owner::Still)
            .chain(self.core.bodies().map(|(id, _)| Owner::Body(id)))
            .filter_map(|o| self.core.key(o))
            .collect();
        for k in owners {
            let Some(object) = self.core.object_mut(k) else {
                continue;
            };
            let mut keys: Vec<IVec3> = object
                .brick_keys()
                .filter(|key| object.layers().heat.brick(*key).is_none())
                .filter(|key| {
                    object.brick_reader(*key).is_some_and(|r| {
                        (0..512).any(|i| r.get(i).is_some_and(|v| rows.get(v.material).is_some()))
                    })
                })
                .collect();
            keys.sort_by_key(|k| k.to_array());
            for key in keys {
                object.layers_mut().heat.keep_brick(key);
            }
        }
    }

    /// Hands `joules` to `owner`'s voxel `voxel` (a torch's, a game's own
    /// heat), taken in at the next step; booked as added. Nothing if the
    /// voxel is not of a row with `thermal`.
    pub fn heat(&mut self, owner: Owner, voxel: IVec3, joules: f64) {
        if joules.is_finite() && joules != 0.0 {
            self.heat
                .pending
                .push((owner, voxel, joules, Source::Added));
        }
    }

    /// Holds `owner`'s voxel `voxel` at `temperature` (°C) from now, written
    /// at each heat tick's end, the difference booked as added; none lets
    /// go of it (it keeps the temperature it has).
    pub fn set_temperature(&mut self, owner: Owner, voxel: IVec3, temperature: Option<f32>) {
        let key = (owner, voxel.to_array());
        match temperature.filter(|t| t.is_finite()) {
            Some(t) => {
                self.heat.holds.insert(key, t.clamp(COLDEST_C, HOTTEST_C));
                self.write_hold(owner, voxel, t);
            }
            None => {
                self.heat.holds.remove(&key);
            }
        }
        self.busy.holds = self.heat.holds.len();
    }

    /// `owner`'s voxel `voxel`'s temperature (°C): ambient where it holds
    /// no heat (or is not of a row with `thermal`).
    pub fn temperature(&self, owner: Owner, voxel: IVec3) -> f32 {
        let theta = self
            .object(owner)
            .map_or(0.0, |o| o.layers().heat.get(voxel).theta);
        self.air.ambient_c + theta
    }

    /// Each voxel of `owner` hotter or colder than ambient, with its
    /// temperature (°C), in brick order.
    pub fn hot(&self, owner: Owner) -> Vec<(IVec3, f32)> {
        let Some(object) = self.object(owner) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (key, brick) in object.layers().heat.bricks() {
            for (i, h) in brick.iter().enumerate() {
                if h.theta != 0.0 {
                    let i = i as i32;
                    let local = IVec3::new(i % 8, (i / 8) % 8, i / 64);
                    out.push((key * 8 + local, self.air.ambient_c + h.theta));
                }
            }
        }
        out
    }

    /// The energy books (`Ledger`), what is stored summed now.
    pub fn ledger(&mut self) -> Ledger {
        let ambient = self.air.ambient_c;
        let mut ledger = self.heat.ledger;
        let owners = self.owners();
        let rows = self.heat.rows(self.core.materials()).clone();
        ledger.stored = owners
            .iter()
            .filter_map(|o| self.object(*o))
            .map(|o| stored_in(&rows, o, ambient))
            .sum::<f64>()
            + self.liquid_stored();
        ledger
    }

    /// `joules` moved into `owner`'s voxel `p` from what the books already
    /// count as stored (a film's heat), into its gain at once, unbooked:
    /// whether it took them (a voxel of a row with `thermal`).
    pub(crate) fn heat_gain(&mut self, owner: Owner, p: IVec3, joules: f64) -> bool {
        if !joules.is_finite() || joules == 0.0 {
            return true;
        }
        let Some(key) = self.key(owner) else {
            return false;
        };
        let rows = self.heat.rows(self.core.materials());
        let Some(object) = self.core.object_mut(key) else {
            return false;
        };
        if row_of(rows, object, p).is_none() {
            return false;
        }
        let mut h = object.layers().heat.get(p);
        h.gain += joules as f32;
        object.layers_mut().heat.set(p, h);
        self.busy.hot_bricks = self.busy.hot_bricks.max(1);
        true
    }

    /// Writes held temperature `t` (°C) into `owner`'s voxel `voxel`, the
    /// change booked as added; nothing if it is not of a row with
    /// `thermal`.
    pub(crate) fn write_hold(&mut self, owner: Owner, voxel: IVec3, t: f32) {
        let ambient = self.air.ambient_c;
        let theta = t.clamp(COLDEST_C, HOTTEST_C) - ambient;
        let Some(key) = self.key(owner) else { return };
        let rows = self.heat.rows(self.core.materials());
        let Some(object) = self.core.object_mut(key) else {
            return;
        };
        let Some(row) = row_of(rows, object, voxel).copied() else {
            return;
        };
        let kg = f64::from(row.kg_m3) * f64::from(object.voxel_m()).powi(3);
        let was = object.layers().heat.get(voxel);
        let added = row.energy(kg, theta, ambient) - row.energy(kg, was.theta, ambient);
        object.layers_mut().heat.set(
            voxel,
            Heat {
                theta,
                gain: was.gain,
            },
        );
        self.heat.ledger.added += added;
        self.busy.hot_bricks = self.busy.hot_bricks.max(1);
    }

    /// Heat handed in this step from what the contacts did: 0.9 of each
    /// yield's work to the voxel that gave, if its row has `thermal`
    /// (Taylor & Quinney 1934); and the insulating coats stripped where a
    /// contact pressed past them or their voxel yielded.
    pub(crate) fn heat_inputs(&mut self) {
        self.gave.clear();
        let rows = self
            .heat
            .rows
            .get_or_insert_with(|| Rows::of(self.core.materials()));
        if !rows.any() {
            return;
        }
        for y in self.core.yields() {
            if rows.get(y.material).is_some() && y.work > 0.0 {
                let joules = CRUSH_HEAT * f64::from(y.work);
                self.heat
                    .pending
                    .push((y.owner, y.voxel, joules, Source::Crush));
            }
        }
        if rows.least_strip_pa.is_some() {
            self.strip_coats();
        }
    }

    /// The heat's part of a step of `dt` (s): what was handed in taken into
    /// the gains; at a tick's first step, its hot bricks listed and the
    /// contacts' conduction over it; then this step's slice; at its last,
    /// the swap.
    pub(crate) fn heat_step(&mut self, dt: f32) -> SystemWork {
        let started = Instant::now();
        let every = self.rates.heat_every.max(1);
        let mut items = self.fold_pending();
        if self.heat.tick.step == 0 {
            self.begin_tick(dt * every as f32);
        }
        let step = self.heat.tick.step;
        if self.heat.tick.substeps > 1 {
            if step == 0 {
                let n = self.heat.tick.substeps;
                let list = self.heat.tick.list.clone();
                let sub = self.heat.tick.dt / n as f32;
                for _ in 0..n {
                    items += self.run_slice(&list, sub);
                    self.swap();
                }
            }
        } else {
            let list = &self.heat.tick.list;
            let (len, e) = (list.len(), every as usize);
            let (from, to) = (len * step as usize / e, len * (step as usize + 1) / e);
            let slice: Vec<(Owner, IVec3)> = list.get(from..to).unwrap_or(&[]).to_vec();
            let tick_dt = self.heat.tick.dt;
            items += self.run_slice(&slice, tick_dt);
            if step + 1 == every {
                self.swap();
            }
        }
        self.heat.tick.step = (step + 1) % every;
        if self.heat.tick.step == 0 {
            let t = &mut self.heat.tick;
            self.heat.last_tick = (t.voxels, t.faces);
            (t.voxels, t.faces) = (0, 0);
        }
        SystemWork {
            time: started.elapsed(),
            items,
            calls: 1,
        }
    }

    /// The heat handed in since the last step taken into the gains, in
    /// sorted order, each booked by its source; what lands on no voxel of
    /// a row with `thermal` is not taken. Gives how many were.
    fn fold_pending(&mut self) -> usize {
        let mut pending = std::mem::take(&mut self.heat.pending);
        if pending.is_empty() {
            return 0;
        }
        pending.sort_by_key(|(o, p, _, _)| (*o, p.to_array()));
        let rows = self
            .heat
            .rows
            .get_or_insert_with(|| Rows::of(self.core.materials()));
        let mut taken = 0;
        for (owner, p, joules, source) in &pending {
            let key = self.core.key(*owner);
            let Some(object) = key.and_then(|k| self.core.object_mut(k)) else {
                continue;
            };
            if row_of(rows, object, *p).is_none() {
                continue;
            }
            let mut h = object.layers().heat.get(*p);
            h.gain += *joules as f32;
            object.layers_mut().heat.set(*p, h);
            match source {
                Source::Crush => self.heat.ledger.crush += f64::from(*joules as f32),
                Source::Added => self.heat.ledger.added += f64::from(*joules as f32),
            }
            taken += 1;
        }
        self.busy.hot_bricks = self.busy.hot_bricks.max(usize::from(taken > 0));
        taken
    }

    /// A tick of `dt` (s) begun: its hot bricks listed, the contacts'
    /// conduction over all of it, and the substeps it needs.
    fn begin_tick(&mut self, dt: f32) {
        if self.heat.surroundings.is_some() {
            self.list_all_thermal();
        } else {
            self.list_near_layer();
        }
        let mut list = Vec::new();
        let mut listed = BTreeMap::new();
        for owner in self.owners() {
            let Some(object) = self.object(owner) else {
                continue;
            };
            let keys: Vec<[i32; 3]> = object
                .layers()
                .heat
                .bricks()
                .map(|(k, _)| k.to_array())
                .collect();
            if keys.is_empty() {
                continue;
            }
            list.extend(keys.iter().map(|k| (owner, IVec3::from_array(*k))));
            listed.insert(owner, keys);
        }
        // (The substeps by the rates the last tick met: a row unstable in
        // one tick is so for one tick at most.)
        let rate = self.heat.tick.rate;
        let need = (f64::from(dt) * f64::from(rate) / 0.9).ceil();
        let substeps = if need.is_finite() {
            (need as u32).clamp(1, MOST_SUBSTEPS)
        } else {
            1
        };
        self.heat.tick = Tick {
            step: 0,
            dt,
            list,
            listed,
            substeps,
            rate: 0.0,
            voxels: 0,
            faces: 0,
        };
        self.contact_heat(dt);
    }
}
