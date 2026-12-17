//! Heat in films (contract §7.6): one temperature a film cell, both its
//! liquids mixed. Each heat tick it conducts to the floor voxel under it,
//! `G = s² / (d/(2 k_liq) + s/(2 k_floor))`, and relaxes toward the gas
//! above as a bare face does (§4.4), taking flame and point-source flux
//! as `extra`: one exact relaxation toward both. Past its upper liquid's
//! boiling point the heat beyond boils that liquid off at its latent
//! heat. The books: a film's and a drop's heat over ambient are `stored`
//! (`Physics::ledger`), what the gas takes is `air`, what boils `boiled`.

use glam::{IVec3, Vec3};
use voxphys_matter::{Film, MaterialId};

use super::film::{capacity, density, flows, take_top, volume};
use super::quench::{BOILS_W_M2, boils_away, held_over, quenches};
use crate::fire::{BESIDE_W_M2, Burnt, Lit, PoolFireSum, Pools, burn};
use crate::heat::{Face, Gas, KELVIN, SIGMA, row_of};
use crate::{Key, Owner, Physics};

/// A liquid surface's emissivity where the surroundings give none (water
/// 0.96, oils about 0.95: estimated) and its convective coefficient in
/// still air (the heat's own default, W/m²·K).
const FILM_EPS: f64 = 0.95;
const STILL_ALPHA: f64 = 4.0;
/// A film this close to ambient (K) on a floor as close, under no set
/// surroundings, is left alone.
const LUKEWARM_K: f32 = 1e-3;

/// What a film cell's tick changed: the cell, its film after, the heat
/// into its floor (J), into the film from the gas less the flames' part,
/// from flames, and what boiled (row + 1, m³, J).
struct Warmed {
    p: IVec3,
    film: Film,
    floor_j: f64,
    gas_j: f64,
    flame_j: f64,
    boiled: Option<(u8, f64, f64)>,
    /// A lit film's fuel burned (row + 1, m³, kg) and its burning area.
    burned: Option<((u8, f64, f64), usize)>,
    /// What it boils on hot or burning matter (the voxels and their J), at
    /// its boiling point (°C).
    quenched: (Vec<(IVec3, f64)>, f32),
}

impl Warmed {
    /// An unlit film's tick, at `p`: the heat into its floor, from the gas
    /// and from flames (J).
    fn plain(
        p: IVec3,
        film: Film,
        (floor_j, gas_j, flame_j): (f64, f64, f64),
        boiled: Option<(u8, f64, f64)>,
    ) -> Self {
        let quenched = (Vec::new(), 0.0);
        Self {
            p,
            film,
            floor_j,
            gas_j,
            flame_j,
            boiled,
            burned: None,
            quenched,
        }
    }

    /// A lit film's tick, at `p`, of burning area `id`.
    fn burnt(p: IVec3, b: Burnt, id: usize) -> Self {
        Self {
            p,
            film: b.film,
            floor_j: b.floor_j,
            gas_j: b.gas_j,
            flame_j: b.flame_j,
            boiled: Some((0, 0.0, b.boiled_j)),
            burned: Some((b.fuel, id)),
            quenched: (Vec::new(), 0.0),
        }
    }
}

impl<K: Key> Physics<K> {
    /// Each owner's films heated over a heat tick of `dt` (s). Gives the
    /// cells warmed.
    pub(crate) fn films_heat(&mut self, dt: f32) -> usize {
        let owners: Vec<Owner> = self.liquid.film_owners.iter().copied().collect();
        self.fire.pools.clear();
        self.fire.lit_films = 0;
        let n = owners
            .into_iter()
            .map(|o| self.film_owner_heat(o, f64::from(dt)))
            .sum();
        self.liquid.warm = n;
        n
    }

    fn film_owner_heat(&mut self, owner: Owner, dt: f64) -> usize {
        let ambient = self.air.ambient_c;
        let rows = self.heat.rows(self.core.materials()).clone();
        let (Some((object, pose)), sur) = (self.placed(owner), self.heat.surroundings()) else {
            return 0;
        };
        let s = object.voxel_m();
        let (s64, area) = (f64::from(s), f64::from(s * s));
        let started = std::time::Instant::now();
        let pools = Pools::of(object);
        let mut fire_time = started.elapsed();
        let view = self.layer_view(owner).filter(|_| sur.is_none());
        let cold_air = sur.is_none() && pools.beside.is_empty() && view.is_none();
        let mut over: Over = Default::default();
        let mut taken: Vec<([i32; 3], f64)> = Vec::new();
        let mut out: Vec<Warmed> = Vec::new();
        for (key, b) in object.layers().films.bricks() {
            // (A cold brick of films on cold floors, under the engine's own
            // ambient air, does nothing.)
            let floor_brick = IVec3::new(key.x, key.y, key.z.div_euclid(voxphys_matter::BRICK));
            if cold_air
                && object.layers().heat.brick(floor_brick).is_none()
                && b.iter().all(|f| f.theta.abs() <= LUKEWARM_K)
            {
                continue;
            }
            for (i, f) in b.iter().enumerate().filter(|(_, f)| volume(f) > 0.0) {
                let i = i as i32;
                let p = IVec3::new(key.x * 8 + i % 8, key.y * 8 + i / 8, key.z);
                let floor_theta = object.layers().heat.get(p).theta;
                let lukewarm = f.theta.abs() <= LUKEWARM_K && floor_theta.abs() <= LUKEWARM_K;
                if cold_air && lukewarm {
                    continue;
                }
                let c = capacity(self.core.materials(), f);
                if c <= 1e-12 {
                    continue;
                }
                let depth = volume(f) / area;
                let t_c = ambient + f.theta;
                let ts = f64::from(t_c) + KELVIN;
                let (g, tf) = self.floor_link((&rows, object), (p, f), (depth, s64, area), ts);
                let face = (owner, p, pose);
                let gas = film_gas(sur, face, (s, depth as f32), ambient);
                let mut film = *f;
                if let Some(&id) = pools.area_of.get(&p.to_array()).filter(|_| f.lit) {
                    let lit = Lit {
                        film: *f,
                        area,
                        capacity: c,
                        floor: (g, tf),
                        gas: &gas,
                        diameter: pools.diameter.get(id).copied().unwrap_or(0.0),
                        dt,
                        ambient,
                    };
                    let started = std::time::Instant::now();
                    let burnt = burn(self.core.materials(), &lit);
                    fire_time += started.elapsed();
                    if let Some(b) = burnt {
                        out.push(Warmed::burnt(p, b, id));
                        continue;
                    }
                    // (Covered, or a slick gone thin: it is out.)
                    film.lit = false;
                }
                let (on, boils) =
                    self.on_hot_matter((&rows, object), (p, f), (depth, s64, dt), ambient);
                if !on.is_empty() {
                    let joules: f64 = on.iter().map(|(_, j)| j).sum();
                    film.theta = (f64::from(f.theta) + joules / c) as f32;
                    let boiled = self.boil(&mut film, ambient);
                    let plain = Warmed::plain(p, film, (0.0, 0.0, 0.0), boiled);
                    out.push(Warmed {
                        quenched: (on, boils),
                        ..plain
                    });
                    continue;
                }
                // (Water meets the layer over it, read once a layer column;
                // under no fire's reach it stays as cold as it was.)
                let wet = flows(self.core.materials(), f.lower.0).is_some_and(quenches);
                let read = view
                    .as_ref()
                    .filter(|_| wet)
                    .map(|v| gas_over(v, &mut over, face, (s, depth as f32)));
                let (gas, met) = read.unwrap_or((gas, None));
                if view.is_some() && lukewarm && !f.lit && calm(&gas, ambient) {
                    continue;
                }
                let beside = if pools.beside.contains(&p.to_array()) {
                    BESIDE_W_M2
                } else {
                    0.0
                };
                let extra = f64::from(gas.extra_w_m2) + beside;
                let (joules, parts) = relax((c, ts), (g, tf), (area, dt), (&gas, extra));
                film.theta = (f64::from(f.theta) + joules / c) as f32;
                if let Some(met) = met.filter(|_| joules != 0.0) {
                    taken.push((met.cell, (met.share(ts) * area * dt).min(parts.1)));
                }
                let boiled = self.boil(&mut film, ambient);
                out.push(Warmed::plain(p, film, parts, boiled));
            }
        }
        let n = out.len();
        self.layer.faces.extend(taken);
        self.film_warmed(owner, out, dt);
        let started = std::time::Instant::now();
        self.fire.lit_films += self.pool_spread(owner, &pools, dt as f32);
        self.fire.time += fire_time + started.elapsed();
        n
    }

    /// What film `f` on voxel `p` of `object` boils on matter hotter than
    /// its lower liquid's boiling point, or burning, over `dt` (s): the
    /// voxels it touches (its floor; burning voxels beside it, on as much
    /// of their faces as its `depth` m covers, voxels `s` m) and the heat
    /// each gives, up to what the film can take. None for a film of a
    /// liquid that does not quench, or on cold matter.
    fn on_hot_matter(
        &self,
        (rows, object): (&crate::heat::Rows, &voxphys_matter::Object),
        (p, f): (IVec3, &Film),
        (depth, s, dt): (f64, f64, f64),
        ambient: f32,
    ) -> (Vec<(IVec3, f64)>, f32) {
        let Some(fl) = flows(self.core.materials(), f.lower.0).filter(|fl| quenches(*fl)) else {
            return (Vec::new(), 0.0);
        };
        let burning = |q: IVec3| object.layers().burn.get(q).state == crate::fire::BURNING;
        let mut on = Vec::new();
        if burning(p) {
            on.push((p, BOILS_W_M2 * s * s * dt));
        } else if ambient + object.layers().heat.get(p).theta > fl.boils_c {
            let over = held_over(rows, object, p, (fl.boils_c, ambient)).max(0.0);
            on.push((p, (BOILS_W_M2 * s * s * dt).min(over)));
        }
        if !object.layers().burn.is_empty() {
            for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y] {
                let q = p + IVec3::Z + d;
                if burning(q) {
                    on.push((q, BOILS_W_M2 * depth.min(s) * s * dt));
                }
            }
        }
        // (No more than boils the lower liquid off.)
        let whole: f64 = on.iter().map(|(_, j)| j).sum();
        let rho = f64::from(density(self.core.materials(), f.lower.0));
        let lower = Film {
            lower: f.lower,
            theta: f.theta,
            ..Film::default()
        };
        let most = boils_away(&lower, capacity(self.core.materials(), f), fl, rho, ambient);
        if whole > most && whole > 0.0 {
            on.iter_mut().for_each(|(_, j)| *j *= most / whole);
        }
        (on, fl.boils_c)
    }

    /// The liquid of `film` that boils first (its least boiling point)
    /// boiled off by the heat past that point: what boiled (row + 1, m³, J
    /// it took: latent and the heat it held over ambient).
    pub(super) fn boil(&self, film: &mut Film, ambient: f32) -> Option<(u8, f64, f64)> {
        let boils = |r: u8| flows(self.core.materials(), r).map_or(f32::MAX, |fl| fl.boils_c);
        let lower_first = film.upper.0 == 0 || boils(film.lower.0) < boils(film.upper.0);
        let row = if lower_first {
            film.lower.0
        } else {
            film.upper.0
        };
        let fl = flows(self.core.materials(), row)?;
        let (theta_b, latent) = (fl.boils_c - ambient, f64::from(fl.latent_j_kg));
        if film.theta <= theta_b || latent <= 0.0 {
            return None;
        }
        let c = capacity(self.core.materials(), film);
        let rho = f64::from(density(self.core.materials(), row));
        let top = if lower_first {
            film.lower.1
        } else {
            film.upper.1
        };
        let beyond = c * f64::from(film.theta - theta_b);
        let vol = (beyond / (rho * latent).max(1e-12)).min(top);
        if vol <= 0.0 || !vol.is_finite() {
            return None;
        }
        let held = c * f64::from(film.theta);
        if lower_first && film.upper.0 > 0 {
            film.lower.1 -= vol;
            if film.lower.1 <= 0.0 {
                film.lower = std::mem::take(&mut film.upper);
            }
        } else {
            take_top(film, vol);
        }
        let c_after = capacity(self.core.materials(), film);
        film.theta = if c_after > 1e-12 {
            (f64::from(theta_b) + (beyond - vol * rho * latent) / c_after) as f32
        } else {
            0.0
        };
        // (What left: its latent heat and what it held over ambient; the
        // last of a film boiled dry leaves the rest with it, superheated.)
        Some((row, vol, held - c_after * f64::from(film.theta)))
    }

    /// The warmed films written back, their floors' share handed in to
    /// the heat, and the books kept.
    fn film_warmed(&mut self, owner: Owner, out: Vec<Warmed>, dt: f64) {
        let lit: Vec<IVec3> = out
            .iter()
            .filter(|w| w.burned.is_some())
            .map(|w| w.p)
            .collect();
        self.films_light_floors(owner, &lit, dt as f32);
        let Some(key) = self.key(owner) else { return };
        let pose = self.core.scene().pose(key);
        let Some(object) = self.core.object_mut(key) else {
            return;
        };
        let s = object.voxel_m();
        let mut woken = Vec::new();
        for w in &out {
            let film = if volume(&w.film) > 0.0 {
                w.film
            } else {
                Film::default()
            };
            object.layers_mut().films.set(w.p, film);
            if w.boiled.is_some() || w.burned.is_some() {
                woken.push(w.p.to_array());
            }
        }
        let mut fires: std::collections::BTreeMap<usize, PoolFireSum> = Default::default();
        for w in &out {
            let Some(((row, m3, kg), id)) = w.burned else {
                continue;
            };
            let Some(pool) = flows(self.core.materials(), row).and_then(|f| f.pool) else {
                continue;
            };
            let j = kg * f64::from(pool.heat_mj_kg) * 1e6;
            self.fire.books.burned_kg += kg;
            self.fire.books.released_j += j;
            if let Some(r) = row.checked_sub(1) {
                self.liquid.book(MaterialId(r)).burned += m3;
            }
            let local = (w.p.as_vec3() + Vec3::new(0.5, 0.5, 1.0)) * s;
            let at = pose.map_or(local, |p| p.to_world(local));
            let watts = j / dt.max(1e-6);
            let e = fires.entry(id).or_insert_with(|| PoolFireSum {
                first: w.p,
                ..Default::default()
            });
            e.w += watts;
            e.place += at * watts as f32;
            e.area += f64::from(s * s);
            e.radiant += f64::from(pool.radiant) * watts;
            e.soot += f64::from(pool.soot) * kg / dt.max(1e-6);
            e.kg += kg / dt.max(1e-6);
        }
        self.pool_fires(owner, fires);
        for w in out {
            for (q, joules) in &w.quenched.0 {
                self.quench(owner, *q, *joules, w.quenched.1);
            }
            let gone = if self.heat_gain(owner, w.p, w.floor_j) {
                0.0
            } else {
                w.floor_j
            };
            let books = self.heat.ledger_mut();
            books.gone += gone;
            books.air -= w.gas_j;
            books.released += w.flame_j;
            if let Some((row, vol, joules)) = w.boiled {
                books.boiled += joules;
                let Some(r) = row.checked_sub(1) else {
                    continue;
                };
                let fuel = flows(self.core.materials(), row).is_some_and(|f| f.pool.is_some());
                let l = self.liquid.book(MaterialId(r));
                if fuel {
                    l.vapour += vol;
                    let kg = vol * f64::from(density(self.core.materials(), row));
                    self.vapour_up(owner, w.p, kg);
                } else {
                    l.boiled += vol;
                }
            }
        }
        if !woken.is_empty() {
            self.liquid.awake.entry(owner).or_default().extend(woken);
            self.load.films_changed(owner);
        }
    }

    /// The heat the films and drops hold over ambient (J).
    pub(crate) fn liquid_stored(&self) -> f64 {
        let films: f64 = self
            .liquid
            .film_owners
            .iter()
            .filter_map(|o| self.object(*o))
            .flat_map(|o| o.layers().films.bricks())
            .flat_map(|(_, b)| b.iter())
            .map(|f| capacity(self.core.materials(), f) * f64::from(f.theta))
            .sum();
        let drops: f64 = self.liquid.drops.iter().map(|d| self.drop_heat(d)).sum();
        films + drops
    }

    /// The heat drop `d` holds over ambient (J).
    pub(crate) fn drop_heat(&self, d: &super::Drop) -> f64 {
        let f = Film {
            lower: (d.material.0 + 1, d.volume_m3),
            ..Film::default()
        };
        capacity(self.core.materials(), &f) * f64::from(d.temperature_c - self.air.ambient_c)
    }
}

impl<K: Key> Physics<K> {
    /// A film's mass (kg).
    pub(crate) fn film_kg(&self, f: &Film) -> f64 {
        [f.lower, f.upper]
            .iter()
            .filter(|(r, v)| *r > 0 && *v > 0.0)
            .map(|(r, v)| v * f64::from(density(self.core.materials(), *r)))
            .sum()
    }
}

impl<K: Key> Physics<K> {
    /// The conductance (W/K) from the film `f` on voxel `p` of `object`
    /// to its floor, and the floor's temperature (K): in series, half the
    /// film (`depth` m) and half the voxel (`s` m, its face `area` m²), its
    /// conductivity times its fill (estimated for a smeared floor); none,
    /// at the film's own `ts` (K), with no floor that holds heat.
    fn floor_link(
        &self,
        (rows, object): (&crate::heat::Rows, &voxphys_matter::Object),
        (p, f): (IVec3, &Film),
        (depth, s64, area): (f64, f64, f64),
        ts: f64,
    ) -> (f64, f64) {
        let ambient = self.air.ambient_c;
        let floor_theta = object.layers().heat.get(p).theta;
        match row_of(rows, object, p) {
            Some(row) => {
                let t_f = ambient + floor_theta;
                let k_f = f64::from(row.thermal.conductivity.at(t_f) * row.fill);
                let k_l = flows(self.core.materials(), f.lower.0)
                    .map_or(0.0, |fl| f64::from(fl.conductivity));
                let r = depth / (2.0 * k_l).max(1e-12) + s64 / (2.0 * k_f).max(1e-12);
                (
                    if k_f > 0.0 && k_l > 0.0 {
                        area / r
                    } else {
                        0.0
                    },
                    f64::from(t_f) + KELVIN,
                )
            }
            None => (0.0, ts),
        }
    }
}

/// The one exact relaxation of a film of capacity `c` (J/K) at `ts` (K)
/// over `dt` (s), on an `area` (m²), toward its floor (conductance `g`, W/K,
/// at `tf`, K), `gas` and `extra` (W/m²): the heat it takes (J), and its
/// parts: into the floor, from the gas, from flames.
fn relax(
    (c, ts): (f64, f64),
    (g, tf): (f64, f64),
    (area, dt): (f64, f64),
    (gas, extra): (&Gas, f64),
) -> (f64, (f64, f64, f64)) {
    let (tg, tr) = (f64::from(gas.t_c) + KELVIN, f64::from(gas.t_rad_c) + KELVIN);
    let alpha = f64::from(gas.alpha.max(0.0));
    let hr = f64::from(gas.eps_rad.max(0.0)) * SIGMA * (tr * tr + ts * ts) * (tr + ts);
    let h = g + area * (alpha + hr);
    if h <= 1e-12 {
        let flame_j = if extra > 0.0 { area * extra * dt } else { 0.0 };
        return (flame_j, (0.0, 0.0, flame_j));
    }
    let t_star = (g * tf + area * (alpha * tg + hr * tr + extra)) / h;
    let relaxed = c * (t_star - ts) * (1.0 - (-h * dt / c).exp());
    let drive = h * (t_star - ts);
    if drive.abs() <= 1e-12 || !relaxed.is_finite() {
        return (0.0, (0.0, 0.0, 0.0));
    }
    let from_floor = relaxed * g * (tf - ts) / drive;
    let flame_j = relaxed * area * extra / drive;
    (
        relaxed,
        (-from_floor, relaxed - from_floor - flame_j, flame_j),
    )
}

/// Whether `gas` is the ambient air, still.
fn calm(gas: &Gas, ambient: f32) -> bool {
    gas.t_c == ambient && gas.t_rad_c == ambient && gas.extra_w_m2 <= 0.0
}

/// The gas read over a heat tick's films, by layer column and floor.
type Over = crate::Map<[i32; 3], (Gas, Option<crate::air::Met>)>;

/// The air over the film on voxel `p` of `owner` (posed `pose`, voxels
/// `s`), its surface `depth` m over the floor, as `view` reads it: the
/// point sources and the layer are the same across a layer column.
fn gas_over(
    view: &crate::air::View<'_>,
    over: &mut Over,
    (owner, p, pose): (Owner, IVec3, voxphys_matter::Pose),
    (s, depth): (f32, f32),
) -> (Gas, Option<crate::air::Met>) {
    let c = view.grid.column_of(p);
    *over.entry([c.x, c.y, p.z]).or_insert_with(|| {
        let local = (p.as_vec3() + Vec3::new(0.5, 0.5, 1.0)) * s + Vec3::Z * depth;
        let lit = view.lit(p.div_euclid(IVec3::splat(voxphys_matter::BRICK)));
        let at = pose.to_world(local);
        view.gas_of(
            &Face {
                owner,
                voxel: p,
                dir: 4,
                at,
                normal: pose.rot * Vec3::Z,
            },
            &lit,
        )
    })
}

/// The gas over the film on voxel `p` of `owner` (posed `pose`, voxels
/// `s`), its surface `depth` m over the floor: the surroundings', or the
/// engine's still ambient air.
fn film_gas(
    sur: Option<&dyn crate::heat::Surroundings>,
    (owner, p, pose): (Owner, IVec3, voxphys_matter::Pose),
    (s, depth): (f32, f32),
    ambient: f32,
) -> Gas {
    match sur {
        Some(sur) => {
            let local = (p.as_vec3() + Vec3::new(0.5, 0.5, 1.0)) * s + Vec3::Z * depth;
            sur.gas(&Face {
                owner,
                voxel: p,
                dir: 4,
                at: pose.to_world(local),
                normal: pose.rot * Vec3::Z,
            })
        }
        None => Gas {
            t_c: ambient,
            alpha: STILL_ALPHA as f32,
            t_rad_c: ambient,
            eps_rad: FILM_EPS as f32,
            extra_w_m2: 0.0,
        },
    }
}
