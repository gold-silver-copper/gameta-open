//! Bodies that stand to the air and the films as the still matter does
//! (`Physics::set_barrier`): a door in its frame, a sandbag on a levee, a
//! tower's decks. Each barrier's voxels are laid on the still matter's grid
//! and read with it, by the layer for its runs and openings and by the
//! films for their rooms and sills. A body is no barrier unless it is told
//! to be: a hull floats on the films it would otherwise push aside.

use std::collections::BTreeMap;

use glam::{IVec3, Quat, Vec3};
use voxphys_matter::{Film, MaterialId, Object, Pose};

use crate::Map;
use crate::{BodyId, Key, Owner, Physics};

/// A body's pose and its voxels' stamp.
type Read = (Pose, u64);

/// A barrier as laid: the pose and voxels it was read at, and the voxels of
/// the still matter's grid it fills (sorted).
#[derive(Debug, Default)]
struct Laid {
    read: Option<Read>,
    voxels: Vec<[i32; 3]>,
}

/// The barriers, and the voxels they fill by the still matter's voxel
/// columns (a voxel two fill, twice).
#[derive(Debug, Default)]
pub(crate) struct Barriers {
    laid: BTreeMap<BodyId, Laid>,
    columns: Map<[i32; 2], Vec<i32>>,
}

impl Barriers {
    /// Whether a barrier fills voxel `q` of the still matter's grid.
    pub(crate) fn holds(&self, q: IVec3) -> bool {
        self.columns
            .get(&[q.x, q.y])
            .is_some_and(|c| c.contains(&q.z))
    }

    /// The voxel z's barriers fill in column `(x, y)`.
    pub(crate) fn column(&self, x: i32, y: i32) -> &[i32] {
        self.columns.get(&[x, y]).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn any(&self) -> bool {
        !self.laid.is_empty()
    }

    pub(crate) fn is_barrier(&self, id: BodyId) -> bool {
        self.laid.contains_key(&id)
    }

    fn lay(&mut self, v: [i32; 3]) {
        self.columns.entry([v[0], v[1]]).or_default().push(v[2]);
    }

    fn lift(&mut self, v: [i32; 3]) {
        let Some(column) = self.columns.get_mut(&[v[0], v[1]]) else {
            return;
        };
        if let Some(i) = column.iter().position(|z| *z == v[2]) {
            column.swap_remove(i);
        }
        if column.is_empty() {
            self.columns.remove(&[v[0], v[1]]);
        }
    }
}

/// The voxels of `still`'s grid (at `still_pose`) that `object` (at `pose`)
/// fills: each of its voxels sampled finely enough to leave no hole, turned
/// or finer-gridded.
fn laid_on(object: &Object, pose: Pose, still: &Object, still_pose: Pose) -> Vec<[i32; 3]> {
    let (s, t) = (object.voxel_m(), still.voxel_m());
    let turned = (still_pose.rot.inverse() * pose.rot).angle_between(Quat::IDENTITY) > 1e-3;
    let n = ((s / t).ceil() as i32).max(1) * if turned { 2 } else { 1 };
    let mut out = Vec::new();
    for (v, _) in object.voxels() {
        for i in 0..n * n * n {
            let d = IVec3::new(i % n, (i / n) % n, i / (n * n)).as_vec3() + Vec3::splat(0.5);
            let at = pose.to_world((v.as_vec3() + d / n as f32) * s);
            out.push(still.voxel_at(still_pose.to_local(at)).to_array());
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

impl<K: Key> Physics<K> {
    /// Makes body `id` a barrier to the air and the films, or no longer
    /// one: while it is, the hot layer and the liquid films of the still
    /// matter meet its voxels as they meet still voxels, wherever it moves.
    /// What it breaks into stays one. For a body of a voxel size at or under
    /// the still matter's; costs nothing for a body that is not one.
    pub fn set_barrier(&mut self, id: BodyId, on: bool) {
        match on {
            true if self.body(id).is_some() => {
                self.barriers.laid.entry(id).or_default();
            }
            _ => self.barrier_forget(id),
        }
    }

    /// Body `id` is no barrier any more: what it filled lifted.
    pub(crate) fn barrier_forget(&mut self, id: BodyId) {
        let Some(laid) = self.barriers.laid.remove(&id) else {
            return;
        };
        for v in &laid.voxels {
            self.barriers.lift(*v);
        }
        self.barrier_moved(&laid.voxels, &laid.voxels);
    }

    /// Each barrier that moved or changed laid again. `matter_step`'s first
    /// work, before anything reads them.
    pub(crate) fn barriers_step(&mut self) {
        if self.barriers.laid.is_empty() {
            return;
        }
        let Some((still, still_pose)) = self.placed(Owner::Still) else {
            return;
        };
        let mut moved: Vec<(BodyId, Read, Vec<[i32; 3]>)> = Vec::new();
        for (id, laid) in &self.barriers.laid {
            let Some((object, pose)) = self.placed(Owner::Body(*id)) else {
                continue;
            };
            let read = (pose, object.stamp());
            if laid.read != Some(read) {
                moved.push((*id, read, laid_on(object, pose, still, still_pose)));
            }
        }
        for (id, read, voxels) in moved {
            let Some(laid) = self.barriers.laid.get_mut(&id) else {
                continue;
            };
            laid.read = Some(read);
            if laid.voxels == voxels {
                continue;
            }
            let was = std::mem::replace(&mut laid.voxels, voxels.clone());
            let came: Vec<[i32; 3]> = voxels
                .iter()
                .filter(|v| was.binary_search(v).is_err())
                .copied()
                .collect();
            let went: Vec<[i32; 3]> = was
                .iter()
                .filter(|v| voxels.binary_search(v).is_err())
                .copied()
                .collect();
            for v in &went {
                self.barriers.lift(*v);
            }
            for v in &came {
                self.barriers.lay(*v);
            }
            self.barrier_moved(&came, &went);
        }
    }

    /// What barriers `came` to and `went` from told to the air and the
    /// films: a film left on a voxel gone falls to the floor under it.
    fn barrier_moved(&mut self, came: &[[i32; 3]], went: &[[i32; 3]]) {
        let changed: Vec<IVec3> = came
            .iter()
            .chain(went)
            .map(|v| IVec3::from_array(*v))
            .collect();
        self.film_touched(Owner::Still, &changed);
        self.layer_touched(&changed);
        let Some(key) = self.key(Owner::Still) else {
            return;
        };
        for v in went.iter().map(|v| IVec3::from_array(*v)) {
            if self.barriers.holds(v) {
                continue;
            }
            let Some(object) = self.core.object_mut(key) else {
                return;
            };
            let f = object.layers().films.get(v);
            if (f.lower.1 + f.upper.1) <= 0.0 || object.get(v).is_some() {
                continue;
            }
            object.layers_mut().films.set(v, Film::default());
            for (row, vol) in [f.lower, f.upper] {
                if row > 0 && vol > 0.0 {
                    self.film_add(Owner::Still, v, (MaterialId(row - 1), vol, f.theta));
                }
            }
        }
    }
}
