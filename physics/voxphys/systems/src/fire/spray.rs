//! Sprays, fireballs and sparks (contract §6.3): a drop of a liquid that
//! burns is lit after its `ignition_delay_s` near a pilot (a flame within
//! 1 m, a lit drop within twice its cloud's diameter, or a spark: a voxel
//! just knocked out above the liquid's hot-surface temperature, there for
//! that step). A lit drop burns by the d² law, `d² = d₀² − K t` (so
//! `dm/dt = −(3/2) m K / d²`), its heat release handed to the air where it
//! is (the layer cell it is in, or outside), gathered by metre cube. A lit
//! drop that lands lights the film it joins, if that is at or over its
//! flash point.

use std::collections::BTreeMap;

use glam::{IVec3, Vec3};

use super::{FlameKind, Kind};
use crate::air::Burner;
use crate::liquid::Drop;
use crate::{Key, Physics};
use crate::{Map, Set};

/// A flame lights a drop within this distance (m).
const PILOT_REACH_M: f32 = 1.0;
/// The cube the drops' fires and the pilots are gathered by (m).
const CUBE_M: f32 = 1.0;

/// The metre cube `at` (the world) is in.
fn cube(at: Vec3) -> [i32; 3] {
    (at / CUBE_M).floor().as_ivec3().to_array()
}

/// What lights drops this step: places of flames and sparks (the world),
/// by metre cube, each with how far it reaches (m) and, for a spark, the
/// least hot-surface temperature it is over (°C; none for a flame); and
/// the cubes within the search's span of any (`seal`), so that a drop far
/// from every pilot is told so in one look-up, not one a cube of its span.
#[derive(Default)]
struct Pilots {
    by_cube: Map<[i32; 3], Vec<Pilot>>,
    near: Set<[i32; 3]>,
}

/// The cubes about a drop's searched for a pilot, each way.
fn span() -> i32 {
    (2.0 * PILOT_REACH_M / CUBE_M).ceil() as i32
}

/// A pilot: where, how far it reaches, the temperature a spark is at.
type Pilot = (Vec3, f32, Option<f32>);

impl Pilots {
    fn add(&mut self, at: Vec3, reach: f32, hot_c: Option<f32>) {
        self.by_cube
            .entry(cube(at))
            .or_default()
            .push((at, reach, hot_c));
    }

    /// The pilots all added: the cubes near any marked.
    fn seal(&mut self) {
        let span = span();
        for c in self.by_cube.keys() {
            let c = IVec3::from_array(*c);
            for x in -span..=span {
                for y in -span..=span {
                    for z in -span..=span {
                        self.near.insert((c + IVec3::new(x, y, z)).to_array());
                    }
                }
            }
        }
    }

    /// Whether drop `d` (of hot-surface temperature `hot_surface_c`) is
    /// near one.
    fn near(&self, d: &Drop, hot_surface_c: f32) -> bool {
        if !self.near.contains(&cube(d.at)) {
            return false;
        }
        let c = IVec3::from_array(cube(d.at));
        let span = span();
        (-span..=span).any(|x| {
            (-span..=span).any(|y| {
                (-span..=span).any(|z| {
                    self.by_cube
                        .get(&(c + IVec3::new(x, y, z)).to_array())
                        .is_some_and(|list| {
                            list.iter().any(|(at, reach, hot)| {
                                at.distance(d.at) <= *reach
                                    && hot.is_none_or(|t| t >= hot_surface_c)
                            })
                        })
                })
            })
        })
    }
}

/// A lit drop's sum by cube: its power (W), power-weighted place, its
/// cloud's area (m²), power-weighted radiant share, soot (kg/s), the
/// first drop's index and the fuel burned over the step (kg).
#[derive(Default, Clone, Copy)]
struct Sum {
    w: f64,
    place: Vec3,
    area: f64,
    radiant: f64,
    soot: f64,
    first: u32,
    kg: f64,
}

impl<K: Key> Physics<K> {
    /// The drops lit, and the lit ones burnt by the d² law, over a step of
    /// `dt` (s): their fires handed to the air. Gives the drops lit.
    pub(crate) fn sprays_step(&mut self, dt: f32) -> usize {
        let started = std::time::Instant::now();
        let n = self.sprays_burn(dt);
        self.fire.time += started.elapsed();
        n
    }

    fn sprays_burn(&mut self, dt: f32) -> usize {
        let sparks = std::mem::take(&mut self.fire.sparks);
        self.fire.sprays.clear();
        if self.liquid.drops.is_empty() {
            return 0;
        }
        let mut pilots = Pilots::default();
        let users = self.layer.burners.iter().flatten();
        for b in users.chain(
            self.fire
                .fires
                .iter()
                .chain(&self.fire.pools)
                .map(|(b, _)| b),
        ) {
            pilots.add(b.at, PILOT_REACH_M, None);
        }
        for (at, t) in sparks {
            pilots.add(at, PILOT_REACH_M, Some(t));
        }
        let mut drops = std::mem::take(&mut self.liquid.drops);
        for d in drops.iter().filter(|d| d.lit) {
            let cloud = self.cloud_diameter(d);
            pilots.add(d.at, (2.0 * cloud).max(d.diameter_m), None);
        }
        pilots.seal();
        let mut sums: BTreeMap<[i32; 3], Sum> = BTreeMap::new();
        let mut lit = 0;
        for (i, d) in drops.iter_mut().enumerate() {
            let Some(m) = self.core.materials().get(d.material) else {
                continue;
            };
            let (rho, Some(fl)) = (m.density_kg_m3, m.flows) else {
                continue;
            };
            let Some(pool) = fl.pool else { continue };
            if !d.lit {
                if pilots.near(d, pool.hot_surface_c) {
                    d.pilot_s += dt;
                    d.lit = d.pilot_s >= fl.ignition_delay_s;
                } else {
                    d.pilot_s = 0.0;
                }
                if !d.lit {
                    continue;
                }
            }
            lit += 1;
            // (The d² law on the drop's own diameter.)
            let k = f64::from(pool.burn_k_mm2_s) * 1e-6;
            let d0 = f64::from(d.diameter_m.max(1e-6));
            let d2 = d0 * d0 - k * f64::from(dt);
            let keep = if d2 > 0.0 {
                (d2.sqrt() / d0).powi(3)
            } else {
                0.0
            };
            let burnt = d.volume_m3 * (1.0 - keep);
            let held = self.drop_heat(d) * (1.0 - keep);
            d.volume_m3 -= burnt;
            d.diameter_m = d2.max(0.0).sqrt() as f32;
            let kg = burnt * f64::from(rho);
            let j = kg * f64::from(pool.heat_mj_kg) * 1e6;
            self.liquid.book(d.material).burned += burnt;
            self.heat.ledger_mut().boiled += held;
            self.fire.books.burned_kg += kg;
            self.fire.books.released_j += j;
            let w = j / f64::from(dt.max(1e-6));
            let cloud = f64::from(self.cloud_diameter(d));
            let e = sums.entry(cube(d.at)).or_insert_with(|| Sum {
                first: i as u32,
                ..Sum::default()
            });
            e.w += w;
            e.place += d.at * w as f32;
            e.area += std::f64::consts::FRAC_PI_4 * cloud * cloud;
            e.radiant += f64::from(pool.radiant) * w;
            e.soot += f64::from(pool.soot) * kg / f64::from(dt.max(1e-6));
            e.kg += kg;
        }
        drops.retain(|d| d.volume_m3 > 1e-15);
        self.liquid.drops = drops;
        for s in sums.into_values().filter(|s| s.w > 0.0 && s.w.is_finite()) {
            let burner = Burner {
                at: s.place / s.w as f32,
                power_w: s.w as f32,
                diameter_m: (4.0 * s.area / std::f64::consts::PI).sqrt() as f32,
                radiant: (s.radiant / s.w) as f32,
            };
            let kind = Kind {
                kind: FlameKind::Spray(s.first),
                soot_kg_s: s.soot as f32,
                fuel_kg_s: (s.kg / f64::from(dt.max(1e-6))) as f32,
            };
            self.fire.sprays.push((burner, kind));
        }
        lit
    }

    /// The diameter of drop `d`'s cloud (m): its volume spread to its
    /// liquid's cloud fraction, as a sphere.
    pub(crate) fn cloud_diameter(&self, d: &Drop) -> f32 {
        let cloud = self
            .core
            .materials()
            .get(d.material)
            .and_then(|m| m.flows)
            .map_or(0.01, |f| f.cloud_fraction)
            .max(1e-6);
        (6.0 * (d.volume_m3 / f64::from(cloud)) as f32 / std::f32::consts::PI).cbrt()
    }
}
