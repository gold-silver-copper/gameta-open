//! The fires handed to the air, each air tick: the user's burners as they
//! are; the fuels' fires inside a compartment held to its ventilation
//! limit (contract §5.4: each releases its share of `1.5 Σ A √H` MW
//! inside), the rest burning at its vents in proportion to their `A √H`
//! as vent flames (their heat to the air outside); and the flames as the
//! user draws them (§6.6), with Heskestad's flame height.

use std::collections::BTreeMap;

use glam::{IVec3, Vec3};

use crate::air::runs::Grid;
use crate::air::{Burner, HUGGETT_J_KG};
use crate::{Key, Owner, Physics};

/// A flame as drawn: where it stands (the world: the middle of its base),
/// which way is up, its heat release (W), height (Heskestad's `L_f`, m),
/// width (m), the soot it makes (kg/s) and what it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flame {
    pub at: Vec3,
    pub up: Vec3,
    pub power_w: f32,
    pub height_m: f32,
    pub width_m: f32,
    pub soot_kg_s: f32,
    pub kind: FlameKind,
}

/// What a flame is of: a burning solid's faces (its owner, and the first
/// burning voxel of the brick it burns in), a burning pool (its owner and
/// its least cell's floor voxel), a lit drop (its index in `drops()`), or
/// fuel gas burning at a compartment's vent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlameKind {
    Surface(Owner, IVec3),
    Pool(Owner, IVec3),
    Spray(u32),
    Vent,
}

/// Heskestad's flame height `0.235 Q^{2/5} − 1.02 D` (m) for `q` W over a
/// diameter `d` m (none under nought).
pub(crate) fn flame_height(q: f64, d: f64) -> f64 {
    (0.235 * (q.max(0.0) / 1000.0).powf(0.4) - 1.02 * d).max(0.0)
}

/// A compartment's fires over a tick: the power they would release (W),
/// and their indices in the list.
#[derive(Default)]
struct Held {
    power: f64,
    soot: f64,
    fires: Vec<usize>,
}

/// The time (s) a compartment's gas takes to go round through its fires
/// (estimated: a room's flashover takes its air in tens of seconds, not at
/// once): its own air burns at what it holds over this.
const MIXED_S: f64 = 20.0;

impl<K: Key> Physics<K> {
    /// The flames burning at the last air tick.
    pub fn flames(&self) -> &[Flame] {
        &self.fire.flames
    }

    /// The fires the air takes this tick (the user's burners, then the
    /// fuels' fires held to their compartment's limit), each with the soot
    /// it makes, the fuel its air cannot burn (kg/s) and whether it is a
    /// flame that stands to be stood in (a solid's is its surface's); the flames set for drawing, the vent flames among
    /// them, their heat booked to the air outside over `dt` (s).
    pub(crate) fn fires_for_air(&mut self, grid: Grid, dt: f64) -> Vec<(Burner, f64, f64, bool)> {
        let started = std::time::Instant::now();
        let out = self.limited_fires(grid, dt);
        self.fire.time += started.elapsed();
        out
    }

    fn limited_fires(&mut self, grid: Grid, dt: f64) -> Vec<(Burner, f64, f64, bool)> {
        let mut out: Vec<(Burner, f64, f64, bool)> = self
            .layer
            .burners
            .iter()
            .flatten()
            .map(|b| (*b, 0.0, 0.0, true))
            .collect();
        let fires: Vec<_> = (self.fire.fires.iter().chain(&self.fire.pools))
            .chain(&self.fire.sprays)
            .copied()
            .collect();
        let up = -self.core.gravity().normalize_or_zero();
        let mut flames = Vec::with_capacity(fires.len());
        if fires.is_empty() {
            self.fire.flames = flames;
            return out;
        }
        // (Each fire's compartment, by its seed cell; none in the open.)
        let mut rooms: BTreeMap<[i32; 3], Held> = BTreeMap::new();
        let mut scale = vec![1.0f64; fires.len()];
        for (i, (b, kind)) in fires.iter().enumerate() {
            if let Some(seed) = self.room_seed(grid, b.at) {
                let held = rooms.entry(seed).or_default();
                held.power += f64::from(b.power_w.max(0.0));
                held.soot += f64::from(kind.soot_kg_s.max(0.0));
                held.fires.push(i);
            }
        }
        let pose = self.placed(Owner::Still).map(|(_, p)| p);
        let ambient = f64::from(self.air.ambient_c);
        self.layer.air_now.clear();
        for (seed, held) in &rooms {
            let Some(room) = self.layer.rooms.get(seed) else {
                continue;
            };
            // (Its fires burn the air its vents let in and what it still
            // holds of its own, as fast as its gas goes round through them:
            // a closed room's fire burns the room's air, then what leaks in.)
            let holds = room.holds_kg(ambient);
            let left = self.layer.air_left.get(seed).copied().unwrap_or(holds);
            let air_s = room.air_kg_s() + left / MIXED_S.max(dt);
            let limit = HUGGETT_J_KG * air_s;
            let burnt = held.power.min(limit) * dt / HUGGETT_J_KG;
            let left = (left + room.air_kg_s() * dt - burnt).clamp(0.0, holds);
            self.layer.air_left.insert(*seed, left);
            self.layer.air_now.insert(*seed, air_s);
            if held.power <= limit || held.power <= 0.0 {
                continue;
            }
            let k = limit / held.power;
            for i in &held.fires {
                if let Some(x) = scale.get_mut(*i) {
                    *x = k;
                }
            }
            // (What the air let in cannot burn burns at the vents, by A √H.)
            let excess = held.power - limit;
            let total: f64 = room.openings.iter().map(|o| o.a_root_h).sum();
            self.layer.books.vent_flames += excess * dt;
            if total <= 0.0 {
                continue;
            }
            for o in &room.openings {
                let share = o.a_root_h / total;
                let q = excess * share;
                let at = pose.map_or(o.at, |p| p.to_world(o.at));
                flames.push(Flame {
                    at,
                    up: (pose.map_or(o.out, |p| p.rot * o.out) + up).normalize_or_zero(),
                    power_w: q as f32,
                    height_m: flame_height(q, f64::from(o.width_m)) as f32,
                    width_m: o.width_m,
                    soot_kg_s: (held.soot * (1.0 - k) * share) as f32,
                    kind: FlameKind::Vent,
                });
            }
        }
        for (i, (b, kind)) in fires.iter().enumerate() {
            let k = scale.get(i).copied().unwrap_or(1.0);
            let q = f64::from(b.power_w) * k;
            let burner = Burner {
                power_w: q as f32,
                ..*b
            };
            // (The fuel its air cannot burn rises unburnt with its plume, to
            // burn at the vents.)
            let unburnt = f64::from(kind.fuel_kg_s.max(0.0)) * (1.0 - k);
            let stands = matches!(kind.kind, FlameKind::Pool(..));
            out.push((burner, f64::from(kind.soot_kg_s) * k, unburnt, stands));
            flames.push(Flame {
                at: b.at,
                up,
                power_w: q as f32,
                height_m: flame_height(q, f64::from(b.diameter_m)) as f32,
                width_m: b.diameter_m,
                soot_kg_s: (f64::from(kind.soot_kg_s) * k) as f32,
                kind: kind.kind,
            });
        }
        // (Vent flames last; the fires in their list's order.)
        flames.sort_by_key(|f| matches!(f.kind, FlameKind::Vent));
        self.fire.flames = flames;
        out
    }

    /// The seed cell of the compartment a fire at `at` (the world) burns
    /// in, found if not known; none in the open.
    pub(crate) fn room_seed(&mut self, grid: Grid, at: Vec3) -> Option<[i32; 3]> {
        self.fire_cell(grid, at).map(|(seed, _)| seed)
    }

    /// The compartment's seed cell a fire at `at` (the world) burns in, as
    /// `room_seed`, and the top (voxels) of the cell it burns in.
    pub(crate) fn fire_cell(&mut self, grid: Grid, at: Vec3) -> Option<([i32; 3], i32)> {
        let (object, pose) = self.placed(Owner::Still)?;
        let p = object.voxel_at(pose.to_local(at));
        let c = grid.column_of(p);
        let runs = self.layer_runs(grid, c);
        // (Its base may lie in the matter under the gas it burns in.)
        let (_, z) = crate::air::fire_run(&runs, p.z)?;
        let ((_, hi), outside) = grid.span_at(&runs, z)?;
        if outside {
            return None;
        }
        let key = [c.x, c.y, hi];
        if let Some(seed) = self.layer.room_of.get(&key) {
            return Some((*seed, hi));
        }
        self.room_of(grid, key);
        self.layer.room_of.get(&key).map(|seed| (*seed, hi))
    }
}
