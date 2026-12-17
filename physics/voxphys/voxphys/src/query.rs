//! Queries over the one scene (`docs/engine.md` §9): rays walk the
//! matter (`Scene::walk`); overlaps and sweeps are the contact test, with
//! no margin, or along a motion.

use glam::{IVec3, Vec3};
use voxphys_matter::{BRICK, Hit, Object, Pose};

use crate::contact::{self, Met, Motion, Side, Touch};
use crate::field::{Access, Shape};
use crate::{Key, Owner, Physics};

/// What a sweep met first: whose matter, how far along the motion (its
/// share, 0 to 1), and the face's outward normal there (the world).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swept {
    pub owner: Owner,
    pub share: f32,
    pub normal: Vec3,
}

impl<K: Key> Physics<K> {
    /// The matter the ray from `origin` along `dir` (a unit vector) meets
    /// within `max_t` (m), voxel by voxel, in order.
    pub fn ray(&self, origin: Vec3, dir: Vec3, max_t: f32) -> Vec<Hit<K>> {
        self.scene.walk(origin, dir, max_t)
    }

    /// The first voxel the ray from `origin` along `dir` (a unit vector)
    /// meets within `max_t` (m) of the matter of the owners `among` takes
    /// (`ray`, as `overlaps_among` and `sweep_among` choose): the others'
    /// matter is not walked, nor is an object that is no owner (one only
    /// placed). A ray cast from inside a body's own matter, say, takes all
    /// but that body.
    pub fn ray_among(
        &self,
        origin: Vec3,
        dir: Vec3,
        max_t: f32,
        among: impl Fn(Owner) -> bool,
    ) -> Option<Hit<K>> {
        let keep = |key: K| self.owner(key).is_some_and(&among);
        self.scene.first((origin, dir, max_t), keep, |_| true)
    }

    /// As `ray_among`, stopping only at voxels `stops` accepts (e.g. opaque
    /// matter, passing through glass in one walk).
    pub fn ray_stops(
        &self,
        origin: Vec3,
        dir: Vec3,
        max_t: f32,
        among: impl Fn(Owner) -> bool,
        stops: impl Fn(voxphys_matter::Voxel) -> bool,
    ) -> Option<Hit<K>> {
        let keep = |key: K| self.owner(key).is_some_and(&among);
        self.scene.first((origin, dir, max_t), keep, stops)
    }

    /// The smoothed surface's outward normal of `owner`'s matter at
    /// `point` (the world), if the point is near its surface.
    pub fn normal_at(&mut self, owner: Owner, point: Vec3) -> Option<Vec3> {
        let key = self.key(owner)?;
        let (object, pose) = (self.scene.object(key)?, self.scene.pose(key)?);
        let shape = match owner {
            Owner::Still => &mut self.still,
            Owner::Body(id) => self.shapes.get_mut(id.0 as usize)?,
        };
        shape.sync(object);
        let p = pose.to_local(point) / object.voxel_m();
        shape.probe(object, p).map(|(_, n)| pose.rot * n)
    }

    /// Whose matter `object` placed at `pose` would overlap, in order.
    pub fn overlaps(&mut self, object: &Object, pose: Pose) -> Vec<Owner> {
        self.overlaps_among(object, pose, |_| true)
    }

    /// Whose matter, of the owners `among` takes, `object` placed at
    /// `pose` would overlap, in order: the others' matter is not read (nor
    /// its fields made).
    pub fn overlaps_among(
        &mut self,
        object: &Object,
        pose: Pose,
        among: impl Fn(Owner) -> bool,
    ) -> Vec<Owner> {
        self.meet(
            object,
            pose,
            Motion {
                margin: 0.0,
                sweep: None,
                both: true,
            },
            &among,
        )
        .into_iter()
        .filter(|(_, t)| t.iter().any(|t| t.sep < 0.0))
        .map(|(o, _)| o)
        .collect()
    }

    /// What `object` at `pose` moved by `motion` (m) meets first, if
    /// anything: its matter's samples walked along the motion through the
    /// voxels of all near it.
    pub fn sweep(&mut self, object: &Object, pose: Pose, motion: Vec3) -> Option<Swept> {
        self.sweep_among(object, pose, motion, |_| true)
    }

    /// What, of the owners `among` takes, `object` at `pose` moved by
    /// `motion` (m) meets first (`sweep`): the others' matter is not read.
    /// What it already overlaps it is not stopped by (it may leave it).
    pub fn sweep_among(
        &mut self,
        object: &Object,
        pose: Pose,
        motion: Vec3,
        among: impl Fn(Owner) -> bool,
    ) -> Option<Swept> {
        let length = motion.length();
        let sweep = Motion {
            margin: 0.0,
            sweep: Some(motion),
            both: true,
        };
        let met = self.meet(object, pose, sweep, &among);
        let mut first: Option<Swept> = None;
        for (owner, touches) in met {
            for t in touches.iter().filter(|t| t.sep >= 0.0) {
                let closing = -motion.dot(t.normal) / length.max(1e-9);
                let share = if closing > 0.0 {
                    t.sep / closing / length.max(1e-9)
                } else {
                    continue;
                };
                if share <= 1.0 && first.is_none_or(|f| share < f.share) {
                    first = Some(Swept {
                        owner,
                        share,
                        normal: t.normal,
                    });
                }
            }
        }
        first
    }

    /// The nearest point of `owner`'s matter to `point` (the world), and
    /// whether `point` is inside it (then the point itself): each of its
    /// voxels a cube, the nearest of them (what a hand reaching for it
    /// closes on); none within `within` (m). Searched brick by brick
    /// outward from the brick nearest the point, until no brick farther out
    /// can be nearer, or is within.
    pub fn closest(&self, owner: Owner, point: Vec3, within: f32) -> Option<(Vec3, bool)> {
        let (object, pose) = self.placed(owner)?;
        let s = object.voxel_m();
        let local = pose.to_local(point) / s;
        let (lo, hi) = object.brick_bounds()?;
        let b = BRICK as f32;
        let start = (local / b).floor().as_ivec3().clamp(lo, hi - IVec3::ONE);
        let reach = (hi - lo).max_element();
        let within = within / s;
        let mut best: Option<(f32, Vec3)> = None;
        for r in 0..=reach {
            // Every brick of this shell is at least `r − 1` bricks off.
            let off = (r - 1).max(0) as f32 * b;
            if off > within || best.is_some_and(|(d, _)| d < off * off) {
                break;
            }
            for key in shell(start, r).filter(|k| k.cmpge(lo).all() && k.cmplt(hi).all()) {
                // (A brick no nearer than the nearest yet, or than reach,
                // has none nearer; one filled throughout, its box's
                // nearest point.)
                let base = key * BRICK;
                let (blo, bhi) = (base.as_vec3(), (base + IVec3::splat(BRICK)).as_vec3());
                let boxed = local.clamp(blo, bhi);
                let d = boxed.distance_squared(local);
                if d > within * within || best.is_some_and(|(x, _)| d >= x) {
                    continue;
                }
                if object.brick_filled(key) {
                    best = Some((d, boxed));
                    continue;
                }
                let Some(cells) = object.brick_cells(key) else {
                    continue;
                };
                for (i, cell) in cells.enumerate() {
                    if cell.is_none() {
                        continue;
                    }
                    let i = i as i32;
                    let v = base + IVec3::new(i % BRICK, (i / BRICK) % BRICK, i / (BRICK * BRICK));
                    let lo = v.as_vec3();
                    let near = local.clamp(lo, lo + Vec3::ONE);
                    let d = near.distance_squared(local);
                    if best.is_none_or(|(x, _)| d < x) {
                        best = Some((d, near));
                    }
                }
            }
        }
        let best = best.filter(|(d, _)| *d <= within * within);
        best.map(|(d, near)| (pose.to_world(near * s), d == 0.0))
    }

    /// `object` at `pose` against the still matter and every body whose
    /// box its box (widened by the motion) overlaps, of those `among`
    /// takes: each one's touches.
    fn meet(
        &mut self,
        object: &Object,
        pose: Pose,
        motion: Motion,
        among: &dyn Fn(Owner) -> bool,
    ) -> Vec<(Owner, Vec<Touch>)> {
        let Some((lo, hi)) = object.brick_bounds() else {
            return Vec::new();
        };
        let s = object.voxel_m();
        let grow = motion.sweep.map_or(0.0, Vec3::length) + 2.0 * s;
        let (lo, hi) = (lo.as_vec3() * s, hi.as_vec3() * s);
        let mut owners: Vec<Owner> = Some(Owner::Still)
            .filter(|o| among(*o))
            .into_iter()
            .collect();
        let centre = pose.to_world((lo + hi) * 0.5);
        let radius = (hi - lo).length() * 0.5 + grow;
        // (The bodies the scene's grid files near, not every body.)
        let near = self
            .scene
            .within(centre - Vec3::splat(radius), centre + Vec3::splat(radius));
        for owner in near.into_iter().filter_map(|k| self.owner(k)) {
            let Owner::Body(id) = owner else { continue };
            if let Some((a, b)) = self.bounds(id, radius)
                && centre.cmpge(a).all()
                && centre.cmple(b).all()
                && among(owner)
            {
                owners.push(owner);
            }
        }
        let stamp = object.stamp();
        let mut shape = self
            .queried
            .remove(&stamp)
            .map_or_else(|| Shape::new(crate::field::BODY), |q| q.0);
        shape.sync(object);
        let mut out = Vec::new();
        for owner in owners {
            let Some(key) = self.key(owner) else { continue };
            let (Some(other), Some(at)) = (self.scene.object(key), self.scene.pose(key)) else {
                continue;
            };
            let bounds = self.voxel_box_of(owner);
            let theirs = match owner {
                Owner::Still => &mut self.still,
                Owner::Body(id) => match self.shapes.get_mut(id.0 as usize) {
                    Some(s) => s,
                    None => continue,
                },
            };
            theirs.sync(other);
            let mut touches = Vec::new();
            let mut a = Side {
                object,
                bounds: object.bounds(),
                shape: Access::Make(&mut shape),
                pose,
                passes: &[],
                came: &[],
                met: Met::default(),
            };
            let mut b = Side {
                object: other,
                bounds,
                shape: Access::Make(theirs),
                pose: at,
                passes: &[],
                came: &[],
                met: Met::default(),
            };
            contact::collide(&mut a, &mut b, motion, &mut touches);
            if !touches.is_empty() {
                out.push((owner, touches));
            }
        }
        self.queried.insert(stamp, (shape, true));
        out
    }
}

/// The bricks `r` bricks out from `c` (its shell of a cube, Chebyshev).
fn shell(c: IVec3, r: i32) -> impl Iterator<Item = IVec3> {
    (-r..=r).flat_map(move |z| {
        (-r..=r).flat_map(move |y| {
            let edge = z.abs() == r || y.abs() == r;
            let xs: Vec<i32> = if edge {
                (-r..=r).collect()
            } else {
                vec![-r, r]
            };
            let xs = if r == 0 { vec![0] } else { xs };
            xs.into_iter().map(move |x| c + IVec3::new(x, y, z))
        })
    })
}
