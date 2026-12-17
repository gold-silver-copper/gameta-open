//! What the heat takes from outside its tick: conduction across contacts,
//! insulating coats stripped by what presses them, and the books of
//! matter edited, knocked out, taken away or brought in.

use glam::{IVec3, Vec3};
use voxphys_matter::{Heat, Object, Pose};

use super::{Rows, stored_in};
use crate::give::{Gave, How};
use crate::{Key, Owner, Physics, Report};

/// The conductance of a pressed contact (W/m²·K; estimated: Madhusudana,
/// *Thermal Contact Conductance*, 1996, gives 10³–10⁴ for pressed metal).
const CONTACT_W_M2K: f64 = 2000.0;
/// A voxel knocked out this far over ambient (K) or more is a spark a
/// drop may light by (the least hot-surface temperature of any liquid
/// read against each drop's own).
const SPARK_K: f32 = 200.0;

/// The voxel on each side of a contact report's point `at`: `a`'s half a
/// voxel along the normal (it points from `b` to `a`), `b`'s half a voxel
/// against it.
fn sides(
    (oa, pa): (&Object, Pose),
    (ob, pb): (&Object, Pose),
    r: &Report,
    at: Vec3,
) -> (IVec3, IVec3) {
    let va = oa.voxel_at(pa.to_local(at + r.normal * (0.5 * oa.voxel_m())));
    let vb = ob.voxel_at(pb.to_local(at - r.normal * (0.5 * ob.voxel_m())));
    (va, vb)
}

/// What a contact pressed with (Pa), its finer voxel `finer` (m) a side:
/// the most a sample's spring pressed past the slop (`Report::peak`), or
/// its force over the faces its samples stand for, whichever is more (a
/// rigid or stiff row's spring presses within the slop: its peak is
/// nought).
fn pressure_of(r: &Report, finer: f32) -> f32 {
    let faces = r.samples as f32 * finer * finer;
    let mean = if faces > 0.0 { r.force / faces } else { 0.0 };
    r.peak.max(mean)
}

impl<K: Key> Physics<K> {
    /// The heat each contact between two owners conducts over a tick of
    /// `dt` (s) where a voxel beside one of its points is hot: through
    /// `CONTACT_W_M2K` over its area shared among its points, in series
    /// with the two half voxels. Into both gains. A contact asleep conducts
    /// as it was last reported (`resting`).
    pub(crate) fn contact_heat(&mut self, dt: f32) {
        if self.core.reports().is_empty() && self.core.resting().is_empty() {
            return;
        }
        let ambient = self.air.ambient_c;
        let rows = self.heat.rows(self.core.materials());
        let mut moves: Vec<(Owner, IVec3, f32)> = Vec::new();
        for r in self.core.reports().iter().chain(self.core.resting()) {
            let placed = |o: Owner| self.core.placed(o);
            let (Some(a), Some(b)) = (placed(r.a), placed(r.b)) else {
                continue;
            };
            if a.0.layers().heat.is_empty() && b.0.layers().heat.is_empty() || r.points.is_empty() {
                continue;
            }
            let share = CONTACT_W_M2K * f64::from(r.area) / r.points.len() as f64;
            for at in &r.points {
                let (va, vb) = sides(a, b, r, *at);
                let (ha, hb) = (a.0.layers().heat.get(va), b.0.layers().heat.get(vb));
                if ha.theta == 0.0 && hb.theta == 0.0 {
                    continue;
                }
                let row = |o: &Object, v: IVec3| o.get(v).and_then(|x| rows.get(x.material));
                let (Some(ra), Some(rb)) = (row(a.0, va), row(b.0, vb)) else {
                    continue;
                };
                let (ta, tb) = (ambient + ha.theta, ambient + hb.theta);
                let half = |k: f32, s: f32| 2.0 * f64::from(k) * f64::from(s);
                let ga = half(ra.thermal.conductivity.at(ta), a.0.voxel_m());
                let gb = half(rb.thermal.conductivity.at(tb), b.0.voxel_m());
                if ga.min(gb).min(share).is_nan() || ga.min(gb).min(share) <= 0.0 {
                    continue;
                }
                let g = 1.0 / (1.0 / share + 1.0 / ga + 1.0 / gb);
                let q = (g * f64::from(tb - ta) * f64::from(dt)) as f32;
                moves.push((r.a, va, q));
                moves.push((r.b, vb, -q));
            }
        }
        for (owner, v, q) in moves {
            let Some(object) = self.key(owner).and_then(|k| self.core.object_mut(k)) else {
                continue;
            };
            let heat = &mut object.layers_mut().heat;
            let mut h = heat.get(v);
            h.gain += q;
            heat.set(v, h);
        }
    }

    /// The insulating coats (of rows with `thermal`) stripped this step: on
    /// a voxel beside a contact's point that pressed past the coat row's
    /// `crush_mpa` (its `Report::peak`), and on a voxel that yielded. Each
    /// is told in `gave`.
    pub(crate) fn strip_coats(&mut self) {
        let Some(rows) = self.heat.rows.as_ref() else {
            return;
        };
        let least = rows.least_strip_pa.unwrap_or(f32::INFINITY);
        let mut strip: Vec<(Owner, IVec3, f32)> = Vec::new();
        let placed = |o: Owner| self.core.placed(o);
        let coated = |o: &Object, v: IVec3| {
            let (m, _) = o
                .has_coats()
                .then(|| o.coat(v).and_then(|c| c.laid))
                .flatten()?;
            rows.get(m).map(|r| r.strip_pa)
        };
        for r in self.core.reports() {
            let (Some(a), Some(b)) = (placed(r.a), placed(r.b)) else {
                continue;
            };
            let pressure = pressure_of(r, a.0.voxel_m().min(b.0.voxel_m()));
            if pressure <= least {
                continue;
            }
            if !a.0.has_coats() && !b.0.has_coats() {
                continue;
            }
            for at in &r.points {
                let (va, vb) = sides(a, b, r, *at);
                for (owner, o, v) in [(r.a, a.0, va), (r.b, b.0, vb)] {
                    if coated(o, v).is_some_and(|pa| pressure > pa) {
                        strip.push((owner, v, pressure));
                    }
                }
            }
        }
        for y in self.core.yields() {
            if placed(y.owner).is_some_and(|(o, _)| coated(o, y.voxel).is_some()) {
                strip.push((y.owner, y.voxel, 0.0));
            }
        }
        strip.sort_by_key(|(o, v, _)| (*o, v.to_array()));
        strip.dedup_by_key(|(o, v, _)| (*o, *v));
        for (owner, v, _) in strip {
            let Some(k) = self.key(owner) else { continue };
            let pose = self.core.scene().pose(k).unwrap_or(Pose::IDENTITY);
            let Some(object) = self.core.object_mut(k) else {
                continue;
            };
            let temperature_c = self.air.ambient_c + object.layers().heat.get(v).theta;
            if object.strip_coat(v).is_some() {
                let at = pose.to_world(object.centre_of(v));
                let how = How::Stripped;
                self.gave.push(Gave {
                    owner,
                    voxel: v,
                    at,
                    how,
                    utilisation: 0.0,
                    temperature_c,
                });
            }
        }
    }

    /// What `owner`'s voxels knocked out or made another row held, booked
    /// (`Object::take_dropped`, `take_rerowed`): a voxel knocked out takes
    /// its heat and gain with it (gone); one made another row keeps its
    /// temperature, the difference in what it holds gone with the matter
    /// that changed (all of it, to a row with no `thermal`).
    pub(crate) fn heat_dropped(&mut self, owner: Owner) {
        let Some(k) = self.key(owner) else { return };
        let Some(object) = self.core.object_mut(k) else {
            return;
        };
        let dropped = object.take_dropped();
        let rerowed = object.take_rerowed();
        let arrived = object.take_arrived();
        self.liquid_dropped(owner, (&dropped, arrived));
        let owed = self.heat_owed(owner, &dropped);
        let pose = self.core.scene().pose(k);
        let Some((object, materials)) = self.core.object_mut_with_materials(k) else {
            return;
        };
        if rerowed.is_empty()
            && owed.is_empty()
            && dropped.iter().all(|d| d.heat == Heat::default())
        {
            return;
        }
        // (Each voxel's gain with what was handed it this step and not yet
        // taken in.)
        let gain = |d: &voxphys_matter::Dropped| {
            f64::from(d.heat.gain) + owed.get(&d.at.to_array()).copied().unwrap_or(0.0)
        };
        let ambient = self.air.ambient_c;
        let rows = self.heat.rows.get_or_insert_with(|| Rows::of(materials));
        let kg = f64::from(object.voxel_m()).powi(3);
        let energy = |m: voxphys_matter::MaterialId, theta: f32| {
            rows.get(m)
                .map_or(0.0, |r| r.energy(kg * f64::from(r.kg_m3), theta, ambient))
        };
        let mut gone = 0.0;
        for d in &dropped {
            gone += energy(d.was.material, d.heat.theta) + gain(d);
        }
        // (A voxel knocked out hot is a spark this step: hot with the gain
        // it had not yet taken in, the work of its crushing the step it
        // was knocked out.)
        if let Some(pose) = pose {
            let s = object.voxel_m();
            for d in &dropped {
                let c = rows.get(d.was.material).map_or(0.0, |r| {
                    f64::from(r.thermal.specific_heat.at(ambient + d.heat.theta))
                        * kg
                        * f64::from(r.kg_m3)
                });
                let more = if c > 0.0 { gain(d) / c } else { 0.0 };
                let theta = d.heat.theta + more as f32;
                if theta > SPARK_K {
                    let at = pose.to_world((d.at.as_vec3() + glam::Vec3::splat(0.5)) * s);
                    self.fire.sparks.push((at, ambient + theta));
                }
            }
        }
        for (p, was) in rerowed {
            let h = object.layers().heat.get(p);
            match object.get(p).filter(|v| rows.get(v.material).is_some()) {
                Some(now) => gone += energy(was.material, h.theta) - energy(now.material, h.theta),
                None => {
                    gone += energy(was.material, h.theta) + f64::from(h.gain);
                    object.layers_mut().heat.set(p, Heat::default());
                }
            }
        }
        self.heat.ledger.gone += gone;
    }

    /// The heat handed to `owner`'s voxels `dropped` since the last step
    /// (the work of crushing them, the step it knocks them out), taken out
    /// of what is handed in and booked as taken: they take it with them
    /// (J, by voxel).
    fn heat_owed(
        &mut self,
        owner: Owner,
        dropped: &[voxphys_matter::Dropped],
    ) -> std::collections::BTreeMap<[i32; 3], f64> {
        let mut owed = std::collections::BTreeMap::new();
        if dropped.is_empty() || self.heat.pending.is_empty() {
            return owed;
        }
        let at: std::collections::BTreeSet<[i32; 3]> =
            dropped.iter().map(|d| d.at.to_array()).collect();
        let ledger = &mut self.heat.ledger;
        self.heat.pending.retain(|(o, p, joules, source)| {
            if *o != owner || !at.contains(&p.to_array()) {
                return true;
            }
            *owed.entry(p.to_array()).or_insert(0.0) += f64::from(*joules as f32);
            match source {
                super::Source::Crush => ledger.crush += f64::from(*joules as f32),
                super::Source::Added => ledger.added += f64::from(*joules as f32),
            }
            false
        });
        owed
    }

    /// The heat `object` brings in (added) or takes away (gone), as it is
    /// made a body or taken out.
    pub(crate) fn heat_moved(&mut self, object: &Object, arrives: bool) {
        if object.layers().heat.is_empty() {
            return;
        }
        let ambient = self.air.ambient_c;
        let rows = self.heat.rows(self.core.materials());
        let held = stored_in(rows, object, ambient);
        if arrives {
            self.heat.ledger.added += held;
            self.busy.hot_bricks = self.busy.hot_bricks.max(1);
        } else {
            self.heat.ledger.gone += held;
        }
    }
}
