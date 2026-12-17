//! Buoyancy and drag (contract §7.5): each bare face of an awake dynamic
//! body under a film's surface takes the film's pressure `ρ g (η − z)`
//! over its area along its inward normal, and drag from the film's flow
//! relative to it. Summed per body: so a hollow hull floats (its dry
//! inside faces have no liquid outside them: Archimedes, by integrating
//! the pressure).

use glam::{IVec2, IVec3, Vec3};
use rayon::prelude::*;
use voxphys_matter::scene::box_of;
use voxphys_matter::{BRICK, FACES, Object, Pose};

use super::film::volume;
use super::object_centre;
use crate::{BodyId, Key, Kind, Owner, Physics};

/// Drag coefficients: a bluff face's, normal to it, and a turbulent flat
/// plate's skin friction along it (estimated).
const NORMAL_CD: f32 = 1.0;
const SKIN_CF: f32 = 0.004;

/// Where an owner's films can press, in its frame: the voxel columns of
/// its film cells that hold liquid, and the highest surface over them (m).
/// A point outside the columns, or at or over that surface, is under none
/// of its films (`Physics::film_under`): its faces are not looked up.
#[derive(Debug, Clone, Copy)]
struct Reach {
    lo: IVec2,
    hi: IVec2,
    top: f32,
}

impl Reach {
    /// `object`'s, if any of its film cells holds liquid; each surface as
    /// `film_under` reckons it.
    fn of(object: &Object) -> Option<Self> {
        let s = object.voxel_m();
        let mut reach: Option<Self> = None;
        for (key, brick) in object.layers().films.bricks() {
            for (i, f) in brick.iter().enumerate() {
                let vol = volume(f);
                if vol <= 0.0 {
                    continue;
                }
                let i = i as i32;
                let xy = IVec2::new(key.x * BRICK + i % BRICK, key.y * BRICK + i / BRICK);
                let eta = (key.z + 1) as f32 * s + (vol / f64::from(s * s)) as f32;
                reach = Some(match reach {
                    None => Self {
                        lo: xy,
                        hi: xy,
                        top: eta,
                    },
                    Some(r) => Self {
                        lo: r.lo.min(xy),
                        hi: r.hi.max(xy),
                        top: r.top.max(eta),
                    },
                });
            }
        }
        reach
    }

    /// Whether a point `local` (its owner's frame) of an object of voxels
    /// `s` a side may be under one of its films.
    fn may_hold(&self, local: Vec3, s: f32) -> bool {
        let p = (local / s).floor().as_ivec3().truncate();
        local.z < self.top && p.cmpge(self.lo).all() && p.cmple(self.hi).all()
    }

    /// Whether any point of the world box `lo`..`hi` may be under one of
    /// its films, its owner at `pose`.
    fn may_reach(&self, pose: Pose, (lo, hi): (Vec3, Vec3), s: f32) -> bool {
        let (a, b) = box_of((lo, hi), |c| pose.to_local(c));
        let (pa, pb) = (
            (a / s).floor().as_ivec3().truncate(),
            (b / s).floor().as_ivec3().truncate(),
        );
        a.z < self.top && pb.cmpge(self.lo).all() && pa.cmple(self.hi).all()
    }
}

impl<K: Key> Physics<K> {
    /// Each awake dynamic body pressed and dragged by the films its faces
    /// are under, the bodies at once. Only a body within reach of a film
    /// (`Reach`) has its faces looked up, and only those faces within it.
    /// Gives the faces looked up.
    pub(crate) fn float_step(&mut self) -> usize {
        let holders: Vec<(Owner, Pose, f32, Reach)> = std::iter::once(Owner::Still)
            .chain(
                self.bodies()
                    .filter(|(_, b)| b.kind() == Kind::Static)
                    .map(|(id, _)| Owner::Body(id)),
            )
            .filter_map(|o| {
                let (object, pose) = self.placed(o)?;
                Some((o, pose, object.voxel_m(), Reach::of(object)?))
            })
            .collect();
        if holders.is_empty() {
            return 0;
        }
        // (A face's point looked up is half a voxel past its middle, and a
        // quarter of one out: the body's box grown by a voxel holds them.)
        let ids: Vec<BodyId> = self
            .bodies()
            .filter(|(_, b)| b.kind() == Kind::Dynamic && !b.asleep())
            .map(|(id, _)| id)
            .filter(|id| {
                let grow = self.object(Owner::Body(*id)).map_or(0.0, Object::voxel_m);
                self.bounds(*id, grow).is_some_and(|bounds| {
                    holders
                        .iter()
                        .any(|(_, pose, s, r)| r.may_reach(*pose, bounds, *s))
                })
            })
            .collect();
        let g = self.core.gravity().length();
        let this = &*self;
        let pushed: Vec<(BodyId, Vec3, Vec3, usize)> = ids
            .par_iter()
            .filter_map(|id| {
                let (object, pose) = this.placed(Owner::Body(*id))?;
                let body = this.body(*id)?;
                let s = object.voxel_m();
                let faces = near_faces(object, pose, |bounds| {
                    holders
                        .iter()
                        .any(|(_, hp, hs, r)| r.may_reach(*hp, bounds, *hs))
                });
                let area = s * s;
                let (mut force, mut torque, mut looked) = (Vec3::ZERO, Vec3::ZERO, 0);
                for (p, f) in &faces {
                    let n = pose.rot * f.as_vec3();
                    let at = pose.to_world(object_centre(s, *p) + f.as_vec3() * 0.5 * s);
                    let outside = at + n * 0.25 * s;
                    let (mut near, mut under) = (false, None);
                    for (h, hp, hs, r) in &holders {
                        if r.may_hold(hp.to_local(outside), *hs) {
                            near = true;
                            under = this.film_under(*h, outside);
                            if under.is_some() {
                                break;
                            }
                        }
                    }
                    looked += usize::from(near);
                    let Some((depth, rho, flow)) = under else {
                        continue;
                    };
                    let rel = flow - body.velocity_at(at);
                    let vn = rel.dot(n);
                    let vt = rel - n * vn;
                    let push = -n * (rho * g * depth * area)
                        + n * (0.5 * rho * NORMAL_CD * area * vn.abs() * vn)
                        + vt * (0.5 * rho * SKIN_CF * area * vt.length());
                    force += push;
                    torque += (at - body.middle()).cross(push);
                }
                Some((*id, force, torque, looked))
            })
            .collect();
        let mut looked = 0;
        for (id, force, torque, n) in pushed {
            looked += n;
            // (Awake: pushed, none woken.)
            self.core.push(id, force, torque);
        }
        looked
    }
}

/// `object`'s bare faces (each face of a voxel on empty space, sorted) in
/// its bricks whose box, `object` at `pose`, grown by a voxel (the world),
/// `near` takes.
fn near_faces(
    object: &Object,
    pose: Pose,
    near: impl Fn((Vec3, Vec3)) -> bool,
) -> Vec<(IVec3, IVec3)> {
    let s = object.voxel_m();
    let mut out = Vec::new();
    for key in object.brick_keys() {
        let base = key * BRICK;
        let corners = (
            base.as_vec3() * s,
            (base + IVec3::splat(BRICK)).as_vec3() * s,
        );
        let (a, b) = box_of(corners, |c| pose.to_world(c));
        if !near((a - Vec3::splat(s), b + Vec3::splat(s))) {
            continue;
        }
        for z in 0..BRICK {
            for y in 0..BRICK {
                for x in 0..BRICK {
                    let p = base + IVec3::new(x, y, z);
                    if object.get(p).is_some() {
                        let bare = FACES.into_iter().filter(|f| object.get(p + *f).is_none());
                        out.extend(bare.map(|f| (p, f)));
                    }
                }
            }
        }
    }
    out.sort_unstable_by_key(|(p, f)| (p.to_array(), f.to_array()));
    out
}
