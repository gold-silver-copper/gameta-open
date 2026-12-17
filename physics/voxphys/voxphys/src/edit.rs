//! Changing an object's voxels in place: what was made of the matter near
//! them forgotten, a body weighed again by them, and what rests on them
//! woken.

use glam::{IVec3, Vec3};
use voxphys_matter::{Pose, Voxel};

use crate::{Hooks, Key, Owner, Physics, sheet};

impl<K: Key> Physics<K> {
    /// Changes voxels of `owner`'s matter (none: knocked out). What was
    /// made of the matter near them is made again, a body's mass taken
    /// again, and whatever rests on or against them woken.
    pub fn edit(&mut self, owner: Owner, changes: &[(IVec3, Option<Voxel>)]) {
        Self::edit_in(self, owner, changes);
    }

    /// `edit`, its host `h` told (`Hooks::rerowed`, `Hooks::changed`).
    pub fn edit_in(h: &mut impl Hooks<K>, owner: Owner, changes: &[(IVec3, Option<Voxel>)]) {
        let p = h.physics_mut();
        let Some(key) = p.key(owner) else { return };
        let Some(object) = p.scene.object_mut(key) else {
            return;
        };
        let before = sheet::Before::of(object);
        let (mut rerowed, mut reshaped) = (Vec::new(), Vec::new());
        let changed: Vec<IVec3> = changes
            .iter()
            .map(|(v, voxel)| {
                match (object.get(*v).is_some(), voxel.is_some()) {
                    (true, true) => rerowed.push(*v),
                    (true, false) | (false, true) => reshaped.push(*v),
                    (false, false) => {}
                }
                object.set(*v, *voxel);
                *v
            })
            .collect();
        h.rerowed(rerowed);
        Self::changed_in(h, owner, (&changed, &reshaped), (before, &[]));
    }

    /// `owner`'s voxels `changed` changed in place, matter come or gone at
    /// those of them `reshaped` (the rest made another voxel): what was
    /// made of the matter near them forgotten (`Shape::forget_later`), a
    /// body's mass taken again where they changed (by what its object
    /// kept of them, `Body::reweigh`), and whatever rests on or against
    /// them woken. `before`, its voxels as they were before these changes,
    /// and the bricks among them changed whole (`bricks`): what its sheets
    /// read is carried over the edit where it did not change
    /// (`sheet::carry`).
    /// (Its host told of them, `Hooks::changed`, before what was made of
    /// them is forgotten.)
    pub(crate) fn changed_in(
        h: &mut impl Hooks<K>,
        owner: Owner,
        (changed, reshaped): (&[IVec3], &[IVec3]),
        (before, bricks): (sheet::Before, &[IVec3]),
    ) {
        let p = h.physics_mut();
        let Some(key) = p.key(owner) else { return };
        if let Some(object) = p.scene.object(key) {
            p.edited.push(sheet::Edited::new(
                owner,
                (before, object),
                (changed, bricks),
            ));
        }
        h.changed(owner, changed);
        h.physics_mut().forget(owner, key, (changed, reshaped));
    }

    /// What `changed_in` does once its host is told: what `owner`'s voxels
    /// took struck off, its body weighed again and what was made of them
    /// forgotten, and what rests on or against them woken.
    fn forget(&mut self, owner: Owner, key: K, (changed, reshaped): (&[IVec3], &[IVec3])) {
        // (What a changed voxel took is not the new one's: `knock_yields`.)
        for v in changed {
            self.taken.remove(&(owner, v.to_array()));
        }
        self.scene.edited(key);
        let still = self.is_still(owner);
        if let Owner::Body(id) = owner {
            self.reweigh(id);
        }
        let Some(object) = self.scene.object(key) else {
            return;
        };
        let pose = self.scene.pose(key).unwrap_or(Pose::IDENTITY);
        let shape = match owner {
            Owner::Still => &mut self.still,
            Owner::Body(id) => match self.shapes.get_mut(id.0 as usize) {
                Some(s) => s,
                None => return,
            },
        };
        shape.forget_later(object, changed, reshaped);
        let s = object.voxel_m();
        let places: Vec<Vec3> = match owner {
            _ if still => changed
                .iter()
                .map(|v| pose.to_world(object.centre_of(*v)))
                .collect(),
            Owner::Still => Vec::new(),
            Owner::Body(id) => {
                self.wake(id);
                Vec::new()
            }
        };
        self.wake_touching(owner, &places, 2.0 * s);
    }
}
