//! Tanks (contract §7.3): the liquid voxels of a moving body, in regions
//! joined through liquid. Each region pours out of its open faces (a face
//! of a liquid voxel on empty space that a straight way along its normal
//! leads out of the body by) that look down or sideways, at the Torricelli
//! rate `C_d s² √(2 g h)` a face, `h` from the region's top along the
//! world's up. Whole voxels leave: each time a region's outflow reaches a
//! voxel's volume, its highest voxel along the world's up is taken out (the
//! tank does not slosh, so its liquid stays where it lies) and a drop made
//! at the open face, at `√(2 g h)` out of it.

use std::collections::{BTreeMap, BTreeSet};

use glam::{IVec3, Vec3};
use voxphys_matter::{FACES, MaterialId, Object, Voxel};

use super::{Drop, is_liquid, object_centre};
use crate::{BodyId, Key, Kind, Owner, Physics};

/// The pour's discharge coefficient (a sharp-edged orifice: 0.6).
const ORIFICE_CD: f64 = 0.6;
/// A face pours when its normal is under this along the world's up.
const MOST_UP: f32 = 0.5;

/// A region of a tank: its liquid voxels, its open faces (voxel and
/// normal, the object's frame), and the outflow owed and not yet let go
/// (m³).
#[derive(Debug, Clone, Default)]
pub(crate) struct Region {
    voxels: Vec<IVec3>,
    open: Vec<(IVec3, IVec3)>,
    owed: f64,
}

/// A body's tank: its regions, read again when the body is edited.
#[derive(Debug, Clone, Default)]
pub(crate) struct Tank {
    pub(crate) dirty: bool,
    regions: Vec<Region>,
}

impl Tank {
    /// Whether it pours or is to be read again.
    pub(crate) fn busy(&self) -> bool {
        self.dirty || self.regions.iter().any(|r| !r.open.is_empty())
    }
}

/// The regions of `object`'s liquid voxels, each found by a flood through
/// liquid from its lowest-keyed voxel, with its open faces.
fn regions(object: &Object, rows: [u64; 4]) -> Vec<Region> {
    let liquid: BTreeSet<[i32; 3]> = object
        .voxels()
        .filter(|(_, v)| is_liquid(rows, *v))
        .map(|(p, _)| p.to_array())
        .collect();
    let mut seen: BTreeSet<[i32; 3]> = BTreeSet::new();
    let bounds = object.bounds();
    let mut out = Vec::new();
    for start in &liquid {
        if seen.contains(start) {
            continue;
        }
        let mut region = Region::default();
        let mut queue = vec![IVec3::from_array(*start)];
        seen.insert(*start);
        while let Some(p) = queue.pop() {
            region.voxels.push(p);
            for f in FACES {
                let q = p + f;
                if liquid.contains(&q.to_array()) {
                    if seen.insert(q.to_array()) {
                        queue.push(q);
                    }
                } else if object.get(q).is_none() && leads_out(object, q, f, bounds) {
                    region.open.push((p, f));
                }
            }
        }
        region.voxels.sort_unstable_by_key(|p| p.to_array());
        region
            .open
            .sort_unstable_by_key(|(p, f)| (p.to_array(), f.to_array()));
        out.push(region);
    }
    out
}

/// Whether the way from empty voxel `q` along `f` leaves the object's box
/// without meeting its matter.
fn leads_out(object: &Object, q: IVec3, f: IVec3, bounds: Option<(IVec3, IVec3)>) -> bool {
    let Some((lo, hi)) = bounds else { return true };
    let mut p = q;
    while p.cmpge(lo).all() && p.cmple(hi).all() {
        if object.get(p).is_some() {
            return false;
        }
        p += f;
    }
    true
}

impl<K: Key> Physics<K> {
    /// Each tank's regions read again where it was edited (the outflow
    /// owed kept by the region its first voxel left is in), then poured for
    /// a step of `dt` (s). Gives the voxels poured.
    pub(crate) fn tanks_step(&mut self, dt: f32) -> usize {
        let ids: Vec<BodyId> = self
            .liquid
            .tanks
            .iter()
            .filter(|(_, t)| t.busy())
            .map(|(id, _)| *id)
            .collect();
        let rows = self.liquid_rows();
        let mut poured = 0;
        for id in ids {
            let alive = self.body(id).is_some_and(|b| b.kind() != Kind::Static);
            let Some(object) = self.object(Owner::Body(id)).filter(|_| alive) else {
                self.liquid.tanks.remove(&id);
                continue;
            };
            if self.liquid.tanks.get(&id).is_some_and(|t| t.dirty) {
                let mut fresh = regions(object, rows);
                if let Some(old) = self.liquid.tanks.get(&id) {
                    carry_owed(&old.regions, &mut fresh);
                }
                if fresh.is_empty() {
                    self.liquid.tanks.remove(&id);
                    continue;
                }
                self.liquid.tanks.insert(
                    id,
                    Tank {
                        dirty: false,
                        regions: fresh,
                    },
                );
            }
            poured += self.tank_pour(id, dt);
        }
        poured
    }

    /// Body `id`'s tank poured for `dt` (s): its regions' flow summed, its
    /// whole voxels taken out in one edit and made drops.
    fn tank_pour(&mut self, id: BodyId, dt: f32) -> usize {
        let owner = Owner::Body(id);
        let Some(k) = self.key(owner) else { return 0 };
        let (Some(object), Some(pose)) = (self.core.scene().object(k), self.core.scene().pose(k))
        else {
            return 0;
        };
        let g = f64::from(self.core.gravity().length());
        let up = pose.rot.inverse() * -self.core.gravity().normalize_or_zero();
        let s = object.voxel_m();
        let unit = f64::from(s).powi(3);
        let ambient = self.air.ambient_c;
        let Some(tank) = self.liquid.tanks.get_mut(&id) else {
            return 0;
        };
        let mut out: Vec<(IVec3, Vec3, Vec3, MaterialId)> = Vec::new();
        for region in &mut tank.regions {
            let top = region
                .voxels
                .iter()
                .map(|p| object_centre(s, *p).dot(up) + 0.5 * s)
                .fold(f32::NEG_INFINITY, f32::max);
            let mut faces: Vec<(f64, Vec3, Vec3)> = Vec::new();
            for (p, f) in &region.open {
                let n = f.as_vec3();
                if n.dot(up) >= MOST_UP {
                    continue;
                }
                let at = object_centre(s, *p) + n * 0.5 * s;
                let h = f64::from((top - at.dot(up)).max(0.5 * s));
                faces.push((h, at, n));
            }
            if faces.is_empty() {
                continue;
            }
            let flow: f64 = faces
                .iter()
                .map(|(h, ..)| ORIFICE_CD * f64::from(s * s) * (2.0 * g * h).sqrt())
                .sum();
            region.owed += flow * f64::from(dt);
            // (Its highest voxels first, out of its lowest open faces in
            // turn.)
            faces.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut order: Vec<IVec3> = region.voxels.clone();
            order.sort_by(|a, b| {
                let (ha, hb) = (object_centre(s, *a).dot(up), object_centre(s, *b).dot(up));
                hb.total_cmp(&ha).then(a.to_array().cmp(&b.to_array()))
            });
            let mut j = 0;
            while region.owed >= unit && j < order.len() {
                let (Some(p), Some((h, at, n))) = (order.get(j), faces.get(j % faces.len())) else {
                    break;
                };
                let Some(v) = object.get(*p) else { break };
                let speed = (2.0 * g * h).sqrt() as f32;
                out.push((*p, *at, *n * speed, v.material));
                region.owed -= unit;
                j += 1;
            }
        }
        if out.is_empty() {
            return 0;
        }
        let made: Vec<Drop> = out
            .iter()
            .map(|(p, at, v, m)| {
                let w = pose.to_world(*at);
                let theta = object.layers().heat.get(*p).theta;
                let velocity = self.velocity_of(owner, w) + pose.rot * *v;
                Drop::new((w, velocity), (*m, unit), ambient + theta)
            })
            .collect();
        let changes: Vec<(IVec3, Option<Voxel>)> = out.iter().map(|(p, ..)| (*p, None)).collect();
        self.liquid.quiet = true;
        self.edit(owner, &changes);
        self.liquid.quiet = false;
        for d in made {
            self.drop_new(d);
        }
        changes.len()
    }
}

/// The outflow owed by each old region given to the fresh region its
/// first voxel still there is in.
fn carry_owed(old: &[Region], fresh: &mut [Region]) {
    let mut of: BTreeMap<[i32; 3], usize> = BTreeMap::new();
    for (i, r) in fresh.iter().enumerate() {
        for p in &r.voxels {
            of.insert(p.to_array(), i);
        }
    }
    for r in old.iter().filter(|r| r.owed > 0.0) {
        if let Some(i) = r.voxels.iter().find_map(|p| of.get(&p.to_array()))
            && let Some(f) = fresh.get_mut(*i)
        {
            f.owed += r.owed;
        }
    }
}
