//! A big body stopped hard (`Rates::landing_kg`): the one time a moving
//! body's matter is asked what it carries. A frame dropped a storey lands
//! on its stubs; for the step it is stopped the load solve reads it as it
//! reads a static body, what it pressed on holding it up and its weight
//! that of its stop, and what gives breaks it up. What is left lands again.

use std::collections::BTreeSet;

use glam::{IVec3, Vec3};

use super::graph::Graph;
use super::{Owned, Stand};
use crate::{BodyId, Key, Kind, Owner, Physics};

/// The distance a landing body's matter stops in (m; estimated: what a
/// storey's columns shorten by as they yield). A rigid contact stops it in
/// a step, which tells nothing of the force.
const STOP_M: f32 = 0.5;
/// A stop under this (m/s²) is no landing (estimated: 1 g, the weight
/// doubled: a fall of a quarter of a metre).
const HARD_MS2: f32 = 9.81;

/// A body losing speed faster than this (m/s a step) is being stopped; its
/// stop is over under this speed (m/s), or this long (s) from its last push
/// (estimated).
const STOPPING_M_S: f32 = 0.2;
const STILL_M_S: f32 = 0.5;
const QUIET_S: f32 = 0.2;

/// A body bearing its load is read once it stands: moving under this (m/s;
/// estimated).
const BEARS_M_S: f32 = 0.05;

/// A stop under way: the speed down it began at (m/s), the voxels pressed
/// so far, and how long since its last push (s).
#[derive(Debug, Default)]
pub(crate) struct Stop {
    from: f32,
    held: BTreeSet<[i32; 3]>,
    quiet_s: f32,
}

/// What a landing reads differently: the voxels pressed on, held; how many
/// times its weight its matter takes; and the steps it lasts, its stop's.
#[derive(Debug, Clone, Default)]
pub(crate) struct Landing {
    pub(crate) held: BTreeSet<[i32; 3]>,
    pub(crate) weight: f64,
    steps: u32,
}

impl<K: Key> Physics<K> {
    /// The voxels `owner`'s landing holds.
    pub(crate) fn load_landing_held(&self, owner: Owner) -> Option<BTreeSet<[i32; 3]>> {
        self.load.landings.get(&owner).map(|l| l.held.clone())
    }

    /// The body `id` lost `dv` (m/s) of its speed down this step, from
    /// `was` to `now`, a step of `dt` (s): a stop goes in pushes over a few
    /// steps; once it is still, or the pushes end, noted if it was a landing.
    pub(crate) fn note_stop(&mut self, id: BodyId, dv: f32, (was, now): (f32, f32), dt: f32) {
        if dv > STOPPING_M_S {
            let up = -self.core.gravity().normalize_or_zero();
            let held = self.pressed_voxels(Owner::Body(id), up);
            let stop = self.load.stopping.entry(id).or_default();
            stop.from = if stop.held.is_empty() { was } else { stop.from };
            stop.held.extend(held);
            stop.quiet_s = 0.0;
        }
        let Some(stop) = self.load.stopping.get_mut(&id) else {
            return;
        };
        stop.quiet_s += dt;
        if now > STILL_M_S && stop.quiet_s <= QUIET_S {
            return;
        }
        let Some(stop) = self.load.stopping.remove(&id) else {
            return;
        };
        let lost = stop.from - now.max(0.0);
        if lost * lost / (2.0 * STOP_M) >= HARD_MS2 {
            self.load.landed.push((id, lost, stop.held));
        }
    }

    /// Makes moving body `id` bear its load, or no longer: resting upright
    /// on something, what it rests on holds it and its matter is read as a
    /// static body's is, as it heats and as it changes; tipped past 15° or
    /// off the ground it is rigid until it stands again. A big body's
    /// landing is read whether it bears its load or not (`Rates::landing_kg`).
    pub fn set_bears_load(&mut self, id: BodyId, on: bool) {
        let owner = Owner::Body(id);
        if on && self.body(id).is_some() {
            self.load.bearers.insert(owner);
        } else if self.load.bearers.remove(&owner) && self.load.landings.remove(&owner).is_some() {
            self.load_forget(owner);
        }
    }

    /// Each bearer that has come to stand read; each no longer standing let
    /// go.
    fn load_bearers(&mut self) {
        let up = -self.core.gravity().normalize_or_zero();
        for owner in self.load.bearers.clone() {
            let Owner::Body(id) = owner else { continue };
            let reading = self
                .load
                .landings
                .get(&owner)
                .is_some_and(|l| l.steps == u32::MAX);
            let upright = self.body(id).is_some() && self.upright(owner);
            let settled = self
                .body(id)
                .is_some_and(|b| b.linear().length() < BEARS_M_S);
            if reading && !upright {
                self.load.landings.remove(&owner);
                self.load_forget(owner);
            } else if !reading && upright && !self.load.landings.contains_key(&owner) && settled {
                let held = self.pressed_voxels(owner, up);
                if !held.is_empty() {
                    self.load_read_on(
                        owner,
                        Landing {
                            held,
                            weight: 1.0,
                            steps: u32::MAX,
                        },
                        false,
                    );
                }
            }
        }
    }

    /// `owner`'s matter read as `landing` says, from now on.
    fn load_read_on(&mut self, owner: Owner, landing: Landing, blow: bool) {
        let Some(s) = self.object(owner).map(|o| o.voxel_m()) else {
            return;
        };
        let mut graph = Graph::new(self.cell_voxels(s));
        graph.blow = blow;
        if let Some(object) = self.object(owner) {
            graph.pending = graph.all_columns(object);
        }
        self.load.landings.insert(owner, landing);
        self.load.graphs.insert(
            owner,
            Owned {
                graph,
                ..Owned::default()
            },
        );
        self.load_rebuild(owner);
        self.load_solve(owner, None, &mut Stand::default());
        self.load_gave(Some(owner));
    }

    /// The landings over let go, and each body landed this step read. While
    /// it lasts a landing's load is the load step's, as a static body's is:
    /// what gives is applied by `give_way`, and what that leaves read again.
    pub(crate) fn load_landings(&mut self, dt: f32) {
        let over: Vec<Owner> = self
            .load
            .landings
            .iter_mut()
            .filter_map(|(o, l)| {
                l.steps = if l.steps == u32::MAX {
                    l.steps
                } else {
                    l.steps.saturating_sub(1)
                };
                (l.steps == 0).then_some(*o)
            })
            .collect();
        for owner in over {
            self.load.landings.remove(&owner);
            self.load_forget(owner);
        }
        let g = self.core.gravity().length();
        for (id, dv, held) in std::mem::take(&mut self.load.landed) {
            let owner = Owner::Body(id);
            let moving = self.body(id).is_some_and(|b| b.kind() == Kind::Dynamic);
            let landing = self
                .load
                .landings
                .get(&owner)
                .is_some_and(|l| l.steps != u32::MAX);
            if g <= 0.0 || !moving || landing {
                continue;
            }
            if held.is_empty() || !self.upright(owner) {
                continue;
            }
            let weight = f64::from(1.0 + dv * dv / (2.0 * STOP_M) / g);
            let steps = (2.0 * STOP_M / dv / dt.max(1e-6)).ceil() as u32;
            self.load_read_on(
                owner,
                Landing {
                    held,
                    weight,
                    steps,
                },
                true,
            );
        }
        self.load_bearers();
    }

    /// `owner`'s lowest voxels with matter of what pushes it up this step
    /// under them.
    fn pressed_voxels(&self, owner: Owner, up: Vec3) -> BTreeSet<[i32; 3]> {
        let mut held = BTreeSet::new();
        let Some((object, pose)) = self.placed(owner) else {
            return held;
        };
        let asleep = self.resting_of(owner);
        let mut under: Vec<Owner> = self
            .reports_of(owner)
            .chain(asleep)
            .filter(|r| (if r.a == owner { r.normal } else { -r.normal }).dot(up) > 0.5)
            .filter(|r| r.force > 0.0)
            .map(|r| if r.a == owner { r.b } else { r.a })
            .collect();
        under.sort_unstable();
        under.dedup();
        let under: Vec<_> = under.into_iter().filter_map(|o| self.placed(o)).collect();
        let s = object.voxel_m();
        for (v, _) in object
            .voxels()
            .filter(|(v, _)| object.get(*v - IVec3::Z).is_none())
        {
            let at = pose.to_world(object.centre_of(v)) - up * s;
            if under
                .iter()
                .any(|(o, p)| o.get(o.voxel_at(p.to_local(at))).is_some())
            {
                held.insert(v.to_array());
            }
        }
        held
    }
}
