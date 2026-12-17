//! Bodies at rest in a film (contract §7.5): a sleeping dynamic body
//! blocks the film cells its voxels fill (the first voxel over a floor),
//! so rubble at rest holds liquid back, and a slab come to rest in a pool
//! squeezes out what was under it, into the cells beside it that are not
//! blocked. A body that wakes or goes lets them flow again.

use std::collections::{BTreeMap, BTreeSet};

use glam::IVec3;
use voxphys_matter::Film;

use super::film::{add_parcel, floor_below_of, volume};
use super::{is_liquid, object_centre};
use crate::{BodyId, Key, Kind, Owner, Physics};

/// How far down (voxels) a body's voxel looks for the floor of the cell it
/// fills: the voxel just over it only.
const OVER: i32 = 1;
/// How many cells through blocked ones a squeezed film looks for room
/// (estimated: a fallen storey's width at 0.25 m).
const SQUEEZE_REACH: usize = 256;

impl<K: Key> Physics<K> {
    /// The sleeping dynamic bodies, in order, if films lie anywhere.
    pub(crate) fn sleepers(&self) -> Vec<BodyId> {
        self.bodies()
            .filter(|(_, b)| b.kind() == Kind::Dynamic && b.asleep())
            .map(|(id, _)| id)
            .collect()
    }

    /// The film cells blocked made again if the bodies asleep changed:
    /// those newly blocked squeezed out, those let go woken. Gives the
    /// cells it changed.
    pub(crate) fn block_step(&mut self) -> usize {
        let sleepers = self.sleepers();
        if sleepers == self.liquid.sleepers {
            return 0;
        }
        self.liquid.sleepers = sleepers.clone();
        let rows = self.liquid_rows();
        let owners: Vec<Owner> = self.liquid.film_owners.iter().copied().collect();
        let mut now: BTreeMap<Owner, BTreeSet<[i32; 3]>> = BTreeMap::new();
        for owner in owners {
            let Some((object, pose)) = self.placed(owner) else {
                continue;
            };
            let mut cells = BTreeSet::new();
            for id in &sleepers {
                let Some((body, at)) = self.placed(Owner::Body(*id)) else {
                    continue;
                };
                let bs = body.voxel_m();
                for (p, v) in body.voxels() {
                    if is_liquid(rows, v) {
                        continue;
                    }
                    let q = object.voxel_at(pose.to_local(at.to_world(object_centre(bs, p))));
                    if object.get(q).is_some() {
                        continue;
                    }
                    if let Some(floor) = floor_below_of(object, rows, q, OVER) {
                        cells.insert(floor.to_array());
                    }
                }
            }
            if !cells.is_empty() {
                now.insert(owner, cells);
            }
        }
        let was = std::mem::replace(&mut self.liquid.blocked, now);
        let mut changed = 0;
        for (owner, cells) in &was {
            let kept = self.liquid.blocked.get(owner);
            let freed: Vec<[i32; 3]> = cells
                .iter()
                .filter(|c| kept.is_none_or(|k| !k.contains(*c)))
                .copied()
                .collect();
            changed += freed.len();
            if !freed.is_empty() {
                let moved: Vec<IVec3> = freed.iter().map(|c| IVec3::from_array(*c)).collect();
                self.film_touched(*owner, &moved);
                self.liquid.awake.entry(*owner).or_default().extend(freed);
            }
        }
        let blocked: Vec<(Owner, Vec<[i32; 3]>)> = self
            .liquid
            .blocked
            .iter()
            .map(|(o, c)| {
                let old = was.get(o);
                (
                    *o,
                    c.iter()
                        .filter(|k| old.is_none_or(|w| !w.contains(*k)))
                        .copied()
                        .collect(),
                )
            })
            .collect();
        for (owner, fresh) in blocked {
            changed += fresh.len();
            for c in fresh {
                self.squeeze(owner, c);
            }
        }
        changed
    }

    /// Whether `owner`'s film cell `key` is blocked by a body at rest.
    pub(crate) fn blocked(&self, owner: Owner, key: [i32; 3]) -> bool {
        self.liquid
            .blocked
            .get(&owner)
            .is_some_and(|b| b.contains(&key))
    }

    /// The film in blocked cell `key` of `owner` moved into the nearest
    /// cells not blocked (through the blocked ones beside it, on the same
    /// floor or a step down; an equal share each); with none within reach,
    /// it stays.
    fn squeeze(&mut self, owner: Owner, key: [i32; 3]) {
        let rows = self.liquid_rows();
        let Some(object) = self.object(owner) else {
            return;
        };
        let p = IVec3::from_array(key);
        let film = object.layers().films.get(p);
        if volume(&film) <= 0.0 {
            return;
        }
        let mut seen: BTreeSet<[i32; 3]> = BTreeSet::from([key]);
        let mut ring = vec![p];
        let mut free = Vec::new();
        for _ in 0..SQUEEZE_REACH {
            let mut next = Vec::new();
            for c in &ring {
                for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y] {
                    let q = *c + d + IVec3::Z;
                    if object.get(q).is_some() {
                        continue;
                    }
                    let Some(f) = floor_below_of(object, rows, q, 2) else {
                        continue;
                    };
                    if !seen.insert(f.to_array()) {
                        continue;
                    }
                    if self.blocked(owner, f.to_array()) {
                        next.push(f);
                    } else {
                        free.push(f);
                    }
                }
            }
            if !free.is_empty() || next.is_empty() {
                break;
            }
            ring = next;
        }
        if free.is_empty() {
            return;
        }
        let Some(k) = self.key(owner) else { return };
        let Some((object, materials)) = self.core.object_mut_with_materials(k) else {
            return;
        };
        object.layers_mut().films.set(p, Film::default());
        let n = free.len() as f64;
        let mut renamed = Vec::new();
        for f in &free {
            let mut there = object.layers().films.get(*f);
            for (row, vol) in [film.lower, film.upper] {
                if row > 0 && vol > 0.0 {
                    renamed.extend(add_parcel(
                        materials,
                        &mut there,
                        (row, vol / n, film.theta),
                    ));
                }
            }
            object.layers_mut().films.set(*f, there);
        }
        for (from, to, v) in renamed {
            self.liquid
                .book(voxphys_matter::MaterialId(from - 1))
                .poured -= v;
            self.liquid.book(voxphys_matter::MaterialId(to - 1)).poured += v;
        }
        let awake = self.liquid.awake.entry(owner).or_default();
        awake.extend(free.iter().map(|f| f.to_array()));
        self.load.films_changed(owner);
    }
}
