//! Pools and spills burning (contract §6.2): a lit film cell burns at
//! Babrauskas' rate `m'' = m''∞ (1 − e^(−kβ D)) w(h) + q''_ext / L_v`
//! over the connected burning wet area (`D = √(4A/π)`, found each heat
//! tick), held at its boiling point (the heat into it beyond that
//! gasifies fuel, so the books stay closed), giving its neighbours a
//! flame's flux and lighting them at or over their flash point after the
//! gas-phase spread's time; films lit by a flame touching them (a burning
//! voxel beside or under them) or matter beside them above the liquid's
//! hot-surface temperature.

use std::collections::{BTreeMap, BTreeSet};

use glam::{IVec3, Vec3};
use voxphys_matter::{BRICK, Film, Materials, Object, PoolFire};

use super::BURNING;
use crate::Map;
use crate::air::Burner;
use crate::heat::{Gas, KELVIN, SIGMA};
use crate::liquid::{film_capacity, film_flows, take_top};
use crate::{Key, Owner, Physics};

/// The gas-phase flame spread over a spill above its flash point (m/s;
/// estimated: Akita 1972, Ross 1994).
const SPREAD_M_S: f32 = 1.5;
/// A burning cell's flux on the films beside it (W/m²; estimated).
pub(crate) const BESIDE_W_M2: f64 = 25e3;
/// The depth under which a spill burns at a fraction of the deep pool's
/// rate (m; estimated: Gottuk & White, SFPE "Liquid fuel fires").
const THIN_M: f64 = 0.010;
/// The thinnest slick that keeps burning on a liquid that does not burn
/// (m): under it what the flame gives is lost to the liquid below (Buist
/// and others, in-situ burning: about a millimetre of oil on water).
const SLICK_M: f64 = 0.001;
/// The most cells one burning area's flood fill walks.
const MOST_CELLS: usize = 1 << 20;

/// The ways along a floor, and a step up or down beside it.
const SIDES: [IVec3; 4] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y];

/// A film's top liquid (row + 1) and how it burns, if it does, on a cell
/// of `area` m²: a slick thinner than `SLICK_M` on a liquid that does not
/// burn does not.
pub(crate) fn pool_of(materials: &Materials, f: &Film, area: f64) -> Option<(u8, PoolFire)> {
    let upper = f.upper.0 > 0 && f.upper.1 > 0.0;
    let top = if upper { f.upper.0 } else { f.lower.0 };
    let pool = film_flows(materials, top).and_then(|fl| fl.pool)?;
    let on_water = film_flows(materials, f.lower.0).is_some_and(|fl| fl.pool.is_none());
    (!(upper && on_water && f.upper.1 < SLICK_M * area)).then_some((top, pool))
}

/// An owner's burning wet areas this heat tick: each lit cell's area (by
/// index), each area's diameter `√(4A/π)` (m), and the unlit cells beside
/// a lit one.
#[derive(Debug, Default)]
pub(crate) struct Pools {
    pub(crate) area_of: Map<[i32; 3], usize>,
    pub(crate) diameter: Vec<f64>,
    pub(crate) beside: BTreeSet<[i32; 3]>,
}

impl Pools {
    /// The lit films of `object`, joined into areas across floor sides
    /// (a step of a voxel up or down included), in the cells' sorted order.
    pub(crate) fn of(object: &Object) -> Self {
        let films = &object.layers().films;
        let mut lit: Vec<[i32; 3]> = Vec::new();
        // (Each wet cell, and whether it is lit.)
        let mut wet: Map<[i32; 3], bool> = Map::default();
        for (key, b) in films.bricks() {
            for (i, f) in b
                .iter()
                .enumerate()
                .filter(|(_, f)| f.lower.1 + f.upper.1 > 0.0)
            {
                let i = i as i32;
                let k = [key.x * BRICK + i % BRICK, key.y * BRICK + i / BRICK, key.z];
                wet.insert(k, f.lit);
                if f.lit {
                    lit.push(k);
                }
            }
        }
        let mut pools = Self::default();
        if lit.is_empty() {
            return pools;
        }
        lit.sort_unstable();
        let s = f64::from(object.voxel_m());
        let mut queue = Vec::new();
        for start in &lit {
            if pools.area_of.contains_key(start) {
                continue;
            }
            let id = pools.diameter.len();
            queue.push(*start);
            let mut n = 0usize;
            while let Some(k) = queue.pop() {
                if n >= MOST_CELLS || pools.area_of.contains_key(&k) {
                    continue;
                }
                pools.area_of.insert(k, id);
                n += 1;
                let p = IVec3::from_array(k);
                for d in SIDES {
                    for dz in -1..=1 {
                        let q = (p + d + IVec3::Z * dz).to_array();
                        match wet.get(&q) {
                            Some(true) => queue.push(q),
                            Some(false) => {
                                pools.beside.insert(q);
                            }
                            None => {}
                        }
                    }
                }
            }
            let area = n as f64 * s * s;
            pools
                .diameter
                .push((4.0 * area / std::f64::consts::PI).sqrt());
        }
        pools
    }
}

/// What a lit film's heat tick did: its film after, the heat into its
/// floor, into it from the gas, from the flame holding it at its boiling
/// point (J), what left with the fuel gasified (J: the heat it held over
/// ambient and the heat past boiling), and the fuel burned (row + 1, m³,
/// kg).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Burnt {
    pub(crate) film: Film,
    pub(crate) floor_j: f64,
    pub(crate) gas_j: f64,
    pub(crate) flame_j: f64,
    pub(crate) boiled_j: f64,
    pub(crate) fuel: (u8, f64, f64),
}

/// What a lit film's tick reads: its film, area (m²) and heat capacity
/// (J/K), the conductance to its floor (W/K) and the floor's temperature
/// (K), the gas over it, its burning area's diameter (m), the tick (s)
/// and the ambient (°C).
pub(crate) struct Lit<'a> {
    pub(crate) film: Film,
    pub(crate) area: f64,
    pub(crate) capacity: f64,
    pub(crate) floor: (f64, f64),
    pub(crate) gas: &'a Gas,
    pub(crate) diameter: f64,
    pub(crate) dt: f64,
    pub(crate) ambient: f32,
}

/// A lit film burnt over a heat tick: held at its top liquid's boiling
/// point, it burns at Babrauskas' rate on its burning area's diameter
/// times the thin-spill factor, plus the heat the gas gives it past what
/// it loses to the floor over its heat of gasification. The flame makes up
/// a net loss (booked released). None if it does not burn (put out).
pub(crate) fn burn(materials: &Materials, lit: &Lit<'_>) -> Option<Burnt> {
    let f = lit.film;
    let (top, pool) = pool_of(materials, &f, lit.area)?;
    let fl = film_flows(materials, top)?;
    let vol = f.lower.1 + f.upper.1;
    let top_vol = if f.upper.0 == top {
        f.upper.1
    } else {
        f.lower.1
    };
    let rho = f64::from(
        materials
            .get(voxphys_matter::MaterialId(top - 1))?
            .density_kg_m3,
    );
    if vol <= 0.0 || top_vol <= 0.0 || rho <= 0.0 || lit.area <= 0.0 {
        return None;
    }
    let theta_b = fl.boils_c - lit.ambient;
    let tb = f64::from(fl.boils_c) + KELVIN;
    let gas = lit.gas;
    let (tg, tr) = (f64::from(gas.t_c) + KELVIN, f64::from(gas.t_rad_c) + KELVIN);
    let alpha = f64::from(gas.alpha.max(0.0));
    let eps = f64::from(gas.eps_rad.max(0.0));
    let (g, tf) = lit.floor;
    // (Raised to its boiling point by its flame when lit; heat it holds
    // past it gasifies it.)
    let raise = lit.capacity * f64::from(theta_b - f.theta);
    let floor_j = g * (tb - tf) * lit.dt;
    let gas_j = lit.area * (alpha * (tg - tb) + eps * SIGMA * (tr.powi(4) - tb.powi(4))) * lit.dt;
    let net = gas_j - floor_j + (-raise).max(0.0);
    let raise = raise.max(0.0);
    let lv = f64::from(pool.gasify_mj_kg) * 1e6;
    let depth = vol / lit.area;
    let w = 0.25 + 0.75 * (depth / THIN_M).min(1.0);
    let deep = f64::from(pool.burn_kg_m2s) * (1.0 - (-f64::from(pool.k_beta) * lit.diameter).exp());
    let mut kg = deep * w * lit.area * lit.dt;
    let mut past = 0.0;
    if net > 0.0 && lv > 0.0 {
        past = net;
        kg += net / lv;
    }
    kg = kg.min(top_vol * rho).max(0.0);
    let m3 = kg / rho;
    let mut film = f;
    take_top(&mut film, m3);
    let c_after = film_capacity(materials, &film);
    film.theta = if c_after > 1e-12 { theta_b } else { 0.0 };
    film.lit = film.lower.1 + film.upper.1 > 0.0 && pool_of(materials, &film, lit.area).is_some();
    // (What left with the fuel: what it held at its boiling point, and the
    // heat past it that gasified it.)
    let held = (lit.capacity - c_after).max(0.0) * f64::from(theta_b);
    Some(Burnt {
        film,
        floor_j,
        gas_j,
        flame_j: raise + (-net).max(0.0),
        boiled_j: held + past,
        fuel: (top, m3, kg),
    })
}

impl<K: Key> Physics<K> {
    /// `owner`'s films lit this heat tick of `dt` (s): those beside a lit
    /// cell at or over their flash point once the flame has crossed them,
    /// and those a burning voxel touches or hot matter beside them heats
    /// past the liquid's hot-surface temperature. Gives how many burn.
    pub(crate) fn pool_spread(&mut self, owner: Owner, pools: &Pools, dt: f32) -> usize {
        let ambient = self.air.ambient_c;
        let Some(object) = self.object(owner) else {
            return 0;
        };
        let s = object.voxel_m();
        let area = f64::from(s * s);
        let films = &object.layers().films;
        let mut light: Vec<IVec3> = Vec::new();
        let mut crossing: BTreeMap<(Owner, [i32; 3]), f32> = BTreeMap::new();
        for k in &pools.beside {
            let p = IVec3::from_array(*k);
            let f = films.get(p);
            let Some((_, pool)) = pool_of(self.core.materials(), &f, area) else {
                continue;
            };
            if ambient + f.theta < pool.flash_c {
                continue;
            }
            let was = self.fire.crossing.get(&(owner, *k)).copied().unwrap_or(0.0);
            let now = was + SPREAD_M_S * dt;
            if now >= s {
                light.push(p);
            } else {
                crossing.insert((owner, *k), now);
            }
        }
        // (Touched by a flame or by hot matter: the floor and the voxels
        // about the space over the film.)
        for (key, b) in films.bricks() {
            for (i, f) in b.iter().enumerate().filter(|(_, f)| !f.lit) {
                let Some((_, pool)) = pool_of(self.core.materials(), f, area) else {
                    continue;
                };
                if ambient + f.theta < pool.flash_c {
                    continue;
                }
                let i = i as i32;
                let p = IVec3::new(key.x * BRICK + i % BRICK, key.y * BRICK + i / BRICK, key.z);
                let over = p + IVec3::Z;
                let touched = std::iter::once(p)
                    .chain(SIDES.iter().map(|d| over + *d))
                    .chain(std::iter::once(over + IVec3::Z))
                    .any(|q| {
                        object.layers().burn.get(q).state == BURNING
                            || (object.get(q).is_some()
                                && ambient + object.layers().heat.get(q).theta
                                    >= pool.hot_surface_c)
                    });
                if touched {
                    light.push(p);
                }
            }
        }
        self.fire.crossing.retain(|(o, _), _| *o != owner);
        self.fire.crossing.extend(crossing);
        for p in light {
            self.light_film(owner, p);
        }
        pools.area_of.len()
    }

    /// The pool fires of a heat tick (`(area, place × W, W, m², radiant ×
    /// W, soot kg/s)` by owner and area) handed to the air.
    pub(crate) fn pool_fires(&mut self, owner: Owner, fires: BTreeMap<usize, PoolFireSum>) {
        for (id, f) in fires {
            if f.w <= 0.0 || !f.w.is_finite() {
                continue;
            }
            let at = f.place / f.w as f32;
            self.fire.pools.push((
                Burner {
                    at,
                    power_w: f.w as f32,
                    diameter_m: (4.0 * f.area / std::f64::consts::PI).sqrt() as f32,
                    radiant: (f.radiant / f.w) as f32,
                },
                super::Kind {
                    kind: super::FlameKind::Pool(owner, f.first),
                    soot_kg_s: f.soot as f32,
                    fuel_kg_s: f.kg as f32,
                },
            ));
            let _ = id;
        }
    }
}

/// One burning area's sum over a heat tick: its power (W), power-weighted
/// place (the world), area (m²), power-weighted radiant share, soot (kg/s),
/// its least cell and the fuel it gasified (kg/s).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct PoolFireSum {
    pub(crate) w: f64,
    pub(crate) place: Vec3,
    pub(crate) area: f64,
    pub(crate) radiant: f64,
    pub(crate) soot: f64,
    pub(crate) first: IVec3,
    /// The fuel gasified (kg/s).
    pub(crate) kg: f64,
}
