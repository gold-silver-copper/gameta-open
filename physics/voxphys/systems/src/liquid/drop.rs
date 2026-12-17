//! Drops (contract §7.4): liquid flying between owners, each moved by
//! gravity and the drag of the cloud it stands for, walked through the
//! scene, laid as film where it meets a still owner and run off a moving
//! one.

use glam::Vec3;
use voxphys_matter::MaterialId;

use super::is_liquid;
use crate::{Key, Owner, Physics};

/// The most drops by default (`Rates::drops`): past it a new one joins
/// the newest within 0.5 m, or else the newest.
pub const DROPS: u32 = 8192;
/// Air's density (kg/m³), a sphere's drag coefficient, and the time a
/// drop skips the body it left (s).
const AIR_KG_M3: f32 = 1.2;
const SPHERE_CD: f32 = 0.47;
const SKIP_S: f32 = 0.1;
/// The critical Weber number of break-up (Pilch & Erdman 1987) and the
/// sizes a drop is clamped to at release (m, estimated).
const WE_C: f32 = 12.0;
const SIZES: (f32, f32) = (20e-6, 3e-3);

/// A drop: where it is and how it moves (the world), its volume (m³) and
/// liquid row, its diameter at release (m), its temperature (°C), whether
/// it burns and how long since it was let go (s); the owner it skips for
/// its first 0.1 s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drop {
    pub at: Vec3,
    pub velocity: Vec3,
    pub volume_m3: f64,
    pub material: MaterialId,
    pub diameter_m: f32,
    pub temperature_c: f32,
    pub lit: bool,
    pub age_s: f32,
    /// How long it has been near a pilot (s).
    pub(crate) pilot_s: f32,
    pub(crate) skip: Option<Owner>,
    pub(crate) skip_s: f32,
}

impl Drop {
    /// A drop of `vol` (m³) of `row` at `at` moving at `velocity` (the
    /// world), at `temperature_c`.
    pub(crate) fn new(
        (at, velocity): (Vec3, Vec3),
        (row, vol): (MaterialId, f64),
        temperature_c: f32,
    ) -> Self {
        Self {
            at,
            velocity,
            volume_m3: vol,
            material: row,
            diameter_m: SIZES.1,
            temperature_c,
            lit: false,
            age_s: 0.0,
            skip: None,
            skip_s: 0.0,
            pilot_s: 0.0,
        }
    }
}

impl<K: Key> Physics<K> {
    /// The drops flying, in the order made.
    pub fn drops(&self) -> &[Drop] {
        &self.liquid.drops
    }

    /// Adds drop `d` (its size by break-up at its speed relative to the
    /// air), the owner whose matter it is in skipped; past `Rates::drops`, joined
    /// to the newest within 0.5 m, or else the newest.
    pub(crate) fn drop_new(&mut self, mut d: Drop) {
        if d.volume_m3.is_nan() || d.volume_m3 <= 0.0 {
            return;
        }
        let sigma = self
            .core
            .materials()
            .get(d.material)
            .and_then(|m| m.flows)
            .map_or(0.07, |f| f.surface_tension);
        let v2 = d.velocity.length_squared().max(1e-6);
        d.diameter_m = (WE_C * sigma / (AIR_KG_M3 * v2)).clamp(SIZES.0, SIZES.1);
        let rows = self.liquid_rows();
        let inside = self
            .core
            .scene()
            .at(d.at, |_| true)
            .filter(|(_, v)| !is_liquid(rows, *v));
        if let Some((k, _)) = inside {
            d.skip = self.owner(k);
            d.skip_s = SKIP_S;
        }
        if self.liquid.drops.len() < self.rates.drops as usize {
            self.liquid.drops.push(d);
            return;
        }
        let near = self
            .liquid
            .drops
            .iter()
            .rposition(|x| x.material == d.material && x.at.distance(d.at) < 0.5);
        let i = near.unwrap_or_else(|| self.liquid.drops.len().saturating_sub(1));
        let mut renamed = None;
        if let Some(x) = self.liquid.drops.get_mut(i) {
            let (a, b) = (x.volume_m3, d.volume_m3);
            if x.material != d.material {
                renamed = Some(x.material);
            }
            x.velocity = (x.velocity * a as f32 + d.velocity * b as f32) / (a + b) as f32;
            x.volume_m3 = a + b;
        }
        if let Some(to) = renamed {
            self.liquid.book(d.material).poured -= d.volume_m3;
            self.liquid.book(to).poured += d.volume_m3;
        }
    }

    /// Each drop moved a step of `dt` (s): gravity and the cloud's drag,
    /// then walked along its way; one meeting a still owner laid as film
    /// in front of the face it met, one meeting a moving body given its
    /// velocity there (skipping it 0.1 s), one below the world off it.
    /// Gives the drops moved.
    pub(crate) fn drops_step(&mut self, dt: f32) -> usize {
        if self.liquid.drops.is_empty() {
            self.fire.sparks.clear();
            self.fire.sprays.clear();
            return 0;
        }
        self.sprays_step(dt);
        let drops = std::mem::take(&mut self.liquid.drops);
        let drops = self.drops_in_gas(drops, dt);
        let n = drops.len();
        let floor = self.object(Owner::Still).and_then(|o| {
            o.brick_bounds()
                .map(|(lo, _)| (lo.z * 8) as f32 * o.voxel_m())
        });
        let floor = floor.unwrap_or(f32::NEG_INFINITY) - 1.0;
        let mut kept = Vec::with_capacity(n);
        let mut laid = Vec::new();
        let mut struck = Vec::new();
        for mut d in drops {
            let rho = self
                .core
                .materials()
                .get(d.material)
                .map_or(1000.0, |m| m.density_kg_m3);
            let diameter = self.cloud_diameter(&d);
            let area = std::f32::consts::PI * diameter * diameter / 4.0;
            let mass = rho * d.volume_m3 as f32;
            let cloud_k = 0.5 * AIR_KG_M3 * SPHERE_CD * area / mass.max(1e-12);
            // (A cloud too thin to hold more than a drop falls as its drops
            // do: a drip takes seconds off a wall, not minutes.)
            let k = cloud_k.min(0.75 * AIR_KG_M3 * SPHERE_CD / (rho * d.diameter_m).max(1e-9));
            let v = d.velocity + self.core.gravity() * dt;
            d.velocity = v / (1.0 + dt * k * v.length());
            d.age_s += dt;
            d.skip_s -= dt;
            let way = d.velocity * dt;
            let len = way.length();
            let skip = (d.skip_s > 0.0).then_some(d.skip).flatten();
            let hit = (len > 0.0)
                .then(|| {
                    let keep = |k: K| self.owner(k).is_some_and(|o| Some(o) != skip);
                    self.core
                        .scene()
                        .first((d.at, way / len, len), keep, |_| true)
                })
                .flatten();
            match hit.and_then(|h| self.owner(h.owner).map(|o| (o, h))) {
                Some((owner, h)) if self.holds_films(owner) => laid.push((owner, h, d)),
                Some((owner, h)) => {
                    d.at += way / len * h.t_in;
                    d.velocity = self.velocity_of(owner, d.at);
                    d.skip = Some(owner);
                    d.skip_s = SKIP_S;
                    struck.push((owner, h.voxel, h.normal, kept.len()));
                    kept.push(d);
                }
                None => {
                    d.at += way;
                    if d.at.z < floor {
                        self.liquid.book(d.material).off_world += d.volume_m3;
                        let gone = self.drop_heat(&d);
                        self.heat.ledger_mut().gone += gone;
                    } else {
                        kept.push(d);
                    }
                }
            }
        }
        for (owner, voxel, normal, i) in struck {
            let Some((_, pose)) = self.placed(owner) else {
                continue;
            };
            let n = pose.rot.inverse() * normal;
            if let Some(d) = kept.get_mut(i) {
                self.drop_strike(owner, (voxel, n), d);
            }
        }
        kept.retain(|d| d.volume_m3 > 1e-15);
        self.liquid.drops = kept;
        let ambient = self.air.ambient_c;
        for (owner, h, mut d) in laid {
            let Some((_, pose)) = self.placed(owner) else {
                continue;
            };
            let normal = pose.rot.inverse() * h.normal;
            if !self.drop_strike(owner, (h.voxel, normal), &mut d) {
                continue;
            }
            let n = normal.round().as_ivec3();
            let at = h.voxel + n;
            self.film_add(
                owner,
                at,
                (d.material, d.volume_m3, d.temperature_c - ambient),
            );
            if d.lit {
                // (A lit drop lights the film it joins, at or over its flash point.)
                self.light_film(owner, at - glam::IVec3::Z);
            }
        }
        n
    }
}
