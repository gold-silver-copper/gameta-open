//! Compartments (contract §5.4): the layer cells of a storey joined by
//! open pipes, found by flood fill (again after an edit). Their vents are
//! their pipes to the outside, each of area `A_i` (its open voxel faces)
//! and height `H_i`; air comes in at `0.5 Σ A_i √H_i` kg/s (Kawagoe 1958)
//! and burns at 3.0 MJ a kilogram (Huggett 1980), so the heat a fire
//! releases inside is at most `1.5 Σ A_i √H_i` MW once the air it held is
//! burnt; till then its fires burn that too. A sealed compartment leaks
//! through `Air::leakage` of its bounding area.

use std::collections::BTreeSet;

use glam::{IVec2, Vec3};

use super::runs::{Grid, SIDES};
use crate::{Key, Owner, Physics};

/// Air drawn in through a vent (kg/s per m^{5/2}: Kawagoe) and the heat it
/// burns with (J/kg of air: Huggett).
const KAWAGOE: f64 = 0.5;
pub(crate) const HUGGETT_J_KG: f64 = 3.0e6;
/// The most cells a flood fill walks (estimated: a storey of the
/// reference tower at 1 m is 1,600).
const MOST_CELLS: usize = 100_000;

/// A compartment: its cells and `Σ A_i √H_i` of its vents (m^{5/2}; the
/// leakage's if it has none).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Room {
    pub(crate) cells: BTreeSet<[i32; 3]>,
    pub(crate) vents: f64,
    /// Its volume (m³): its cells' spans.
    pub(crate) volume: f64,
    /// Its openings to the outside: where (its object's frame: the middle
    /// of the opening), which way out, its width (m) and its `A √H`.
    pub(crate) openings: Vec<Opening>,
}

/// An opening of a compartment to the outside.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Opening {
    pub(crate) at: Vec3,
    pub(crate) out: Vec3,
    pub(crate) width_m: f32,
    pub(crate) a_root_h: f64,
}

impl Room {
    /// The air (kg/s) its vents let in at most.
    pub(crate) fn air_kg_s(&self) -> f64 {
        KAWAGOE * self.vents
    }

    /// The air (kg) it holds at ambient.
    pub(crate) fn holds_kg(&self, ambient_c: f64) -> f64 {
        self.volume * super::RHO_T / (ambient_c + crate::heat::KELVIN)
    }

    /// The most heat (W) released inside it.
    pub(crate) fn limit_w(&self) -> f64 {
        KAWAGOE * self.vents * HUGGETT_J_KG
    }
}

impl<K: Key> Physics<K> {
    /// The most heat (W) a fire at `at` (the world) can release inside its
    /// compartment by the air its vents let in (Kawagoe's limit, `1.5 Σ A
    /// √H` MW); none in the open.
    pub fn ventilation_limit(&mut self, at: Vec3) -> Option<f32> {
        let (object, pose) = self.placed(Owner::Still)?;
        let s = object.voxel_m();
        let grid = self.layer_grid(s);
        let p = object.voxel_at(pose.to_local(at));
        let c = grid.column_of(p);
        let runs = self.layer_runs(grid, c);
        let ((_, hi), outside) = grid.span_at(&runs, p.z)?;
        if outside {
            return None;
        }
        let room = self.room_of(grid, [c.x, c.y, hi]);
        Some(room.limit_w() as f32)
    }

    /// The compartment of cell `key` (found if not known).
    pub(crate) fn room_of(&mut self, grid: Grid, key: [i32; 3]) -> Room {
        if let Some(r) = self
            .layer
            .room_of
            .get(&key)
            .and_then(|k| self.layer.rooms.get(k))
        {
            return r.clone();
        }
        let Some(s) = self.object(Owner::Still).map(|o| f64::from(o.voxel_m())) else {
            return Room::default();
        };
        let width = f64::from(grid.n) * s;
        let mut room = Room::default();
        let mut queue = vec![key];
        let mut open = 0.0f64;
        let mut height = 0.0f64;
        while let Some(k) = queue.pop() {
            if room.cells.len() >= MOST_CELLS || !room.cells.insert(k) {
                continue;
            }
            let lo = self.cell_lo(grid, k);
            height += f64::from(k[2] - lo) * s;
            room.volume += f64::from(k[2] - lo) * s * width * width;
            self.keep_pipes(grid, k, lo);
            let pipes = self
                .layer
                .pipes
                .get(&k)
                .map(|p| p.0.clone())
                .unwrap_or_default();
            for pipe in pipes {
                match pipe.to {
                    Some(to) => queue.push(to),
                    None => {
                        let h = f64::from(pipe.hi - pipe.lo) * s;
                        let a_root_h = f64::from(pipe.area) * h.max(0.0).sqrt();
                        open += a_root_h;
                        let d = SIDES
                            .get(usize::from(pipe.way))
                            .copied()
                            .unwrap_or(IVec2::X);
                        let edge = Vec3::new(d.x as f32, d.y as f32, 0.0);
                        let middle = (Vec3::new(k[0] as f32, k[1] as f32, 0.0) + Vec3::splat(0.5))
                            * width as f32;
                        let z = (pipe.lo + pipe.hi) as f32 * 0.5 * s as f32;
                        room.openings.push(Opening {
                            at: Vec3::new(middle.x, middle.y, z) + edge * 0.5 * width as f32,
                            out: edge,
                            width_m: if h > 0.0 {
                                (f64::from(pipe.area) / h) as f32
                            } else {
                                0.0
                            },
                            a_root_h,
                        });
                    }
                }
            }
            // (The stacked cell under it, which pipes up into it.)
            let c = IVec2::new(k[0], k[1]);
            let runs = self.layer_runs(grid, c);
            if let Some(((_, below), false)) = grid.span_at(&runs, lo - 1)
                && below == lo
            {
                queue.push([k[0], k[1], below]);
            }
        }
        // (Sealed: what leaks through its bounding area, floors, ceilings
        // and a wall round them.)
        let n = room.cells.len() as f64;
        let bounding =
            2.0 * n * width * width + 4.0 * (n * width * width).sqrt() * height / n.max(1.0);
        room.vents = if open > 0.0 {
            open
        } else {
            let a = f64::from(self.air.leakage) * bounding;
            a * (height / n.max(1.0)).sqrt()
        };
        let seed = room.cells.first().copied().unwrap_or(key);
        for c in &room.cells {
            self.layer.room_of.insert(*c, seed);
        }
        self.layer.rooms.insert(seed, room.clone());
        room
    }
}
