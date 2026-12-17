//! The engine's air as the heat's `Surroundings` (contract §4.3): within a
//! cell's layer, the layer's gas at 25 W/m²·K; under it facing up, ambient
//! convection; elsewhere the ambient air. A face that meets a layer sees
//! radiation through it, of emissivity `ε_L = 1 − e^(−κδ)`, from the layer
//! and from the room beyond it: `T⁴ = ε_L T_u⁴ + (1 − ε_L) T_0⁴` (the flux
//! that brings flashover, and a thin layer's face still exchanging with the
//! room). Flames striking a ceiling and the point sources add their flux.

use std::collections::BTreeMap;

use glam::{IVec3, Vec3};
use voxphys_matter::{Object, Pose};

use super::runs::Grid;
use super::{AirState, KAPPA, RHO_T, Source};
use crate::heat::{Face, Gas, KELVIN, Rows, SIGMA, Surroundings};
use crate::{Key, Owner, Physics};

/// Convection in a hot layer (W/m²·K; EN 1991-1-2 §3.2.1, the standard
/// fire) and in still ambient air (§3.1(5)).
const LAYER_ALPHA: f32 = 25.0;
const STILL_ALPHA: f32 = 4.0;
/// A flame striking a ceiling gives it this (W/m²; estimated: SFPE gives
/// 40–100 kW/m²).
pub(crate) const CEILING_FLAME_W_M2: f32 = 60e3;
/// The most a flame beside it gives a face, however big the fire (W/m²:
/// what is measured on things engulfed in large pool fires, 150–250 kW/m²;
/// Beyler, SFPE Handbook). A point source close to is no more than the
/// flame it stands for.
const FLAME_W_M2: f64 = 200e3;
/// What a flame gives every face that stands in it (W/m²: a body engulfed
/// in a pool fire, gas near 1,000 °C all round; Sandia's tests read about
/// 100–150 kW/m²).
const ENGULFED_W_M2: f64 = 150e3;
/// The emissivity of a face of no row with `thermal` (estimated).
const FACE_EPS: f32 = 0.9;

/// The layer cell a face meets, and what of the face's exchange is with it
/// (the rest is with the ambient air and the room beyond the layer).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Met {
    pub(crate) cell: [i32; 3],
    /// The layer's temperature (K) and emissivity `ε_L`, the face's own
    /// emissivity, and the layer's convection at the face (W/m²·K; none
    /// for a face under the layer).
    t_k: f64,
    eps_l: f64,
    eps: f64,
    alpha: f64,
}

impl Met {
    /// The layer's part (W/m²) of the heat the face takes at `ts` (K): its
    /// convection and `ε ε_L σ (T_u⁴ − T_s⁴)`.
    pub(crate) fn share(&self, ts: f64) -> f64 {
        self.alpha * (self.t_k - ts)
            + self.eps * self.eps_l * SIGMA * (self.t_k.powi(4) - ts.powi(4))
    }
}

/// The bricks each point source (by its cell) sees, sorted.
pub(crate) type Seen = BTreeMap<[i32; 3], Vec<[i32; 3]>>;

/// The ambient air at a face of emissivity `eps`.
pub(crate) fn ambient(ambient_c: f32, eps: f32) -> Gas {
    Gas {
        t_c: ambient_c,
        alpha: STILL_ALPHA,
        t_rad_c: ambient_c,
        eps_rad: eps,
        extra_w_m2: 0.0,
    }
}

/// What the heat's faces read of the air: the layer, the still matter it
/// lies in (its frame and voxels), the faces' owner's matter and the bricks
/// of it each source sees, the rows (for a face's emissivity), and the
/// air's ambient and reach.
pub(crate) struct View<'a> {
    pub(crate) layer: &'a AirState,
    pub(crate) still: &'a Object,
    pub(crate) pose: Pose,
    pub(crate) matter: &'a Object,
    pub(crate) seen: Option<&'a Seen>,
    pub(crate) rows: Option<&'a Rows>,
    pub(crate) grid: Grid,
    pub(crate) ambient_c: f32,
    pub(crate) reach_m: f32,
}

/// Where a face meets the layer of a cell: in it, or under it facing up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Meets {
    In,
    Under,
}

impl View<'_> {
    /// The cell (and how) the face at `at` facing `normal` (the world)
    /// meets, with its layer's temperature (°C) and depth (m).
    pub(crate) fn cell_for(&self, at: Vec3, normal: Vec3) -> Option<([i32; 3], Meets, f64, f64)> {
        let s = self.still.voxel_m();
        let local = self.pose.to_local(at + normal * (0.05 * s));
        let p = self.still.voxel_at(local);
        let c = self.grid.column_of(p);
        let runs = self.layer.runs.get(&c.to_array())?;
        let ((_, hi), outside) = self.grid.span_at(runs, p.z)?;
        if outside {
            return None;
        }
        let key = [c.x, c.y, hi];
        let cell = self.layer.cells.get(&key)?;
        let width = self.grid.n as f32 * s;
        let (t, depth) = state(cell, (f64::from(self.ambient_c), width, s));
        if depth <= 0.0 {
            return None;
        }
        let interface = f64::from(hi as f32 * s) - depth;
        let up = (self.pose.rot.inverse() * normal).z;
        if f64::from(local.z) >= interface {
            Some((key, Meets::In, t, depth))
        } else if up > 0.5 {
            Some((key, Meets::Under, t, depth))
        } else {
            None
        }
    }

    /// The layer cell the point `at` (the world) lies in, and its gas's
    /// temperature (°C): none if it is under the layer or out of one.
    pub(crate) fn gas_about(&self, at: Vec3) -> Option<([i32; 3], f64)> {
        let (key, meets, t, _) = self.cell_for(at, Vec3::Z)?;
        (meets == Meets::In).then_some((key, t))
    }

    fn eps_of(&self, face: &Face) -> f32 {
        self.rows
            .and_then(|r| self.matter.get(face.voxel).and_then(|v| r.get(v.material)))
            .map_or(FACE_EPS, |r| r.thermal.emissivity)
    }

    /// The point sources that see brick `brick` of its owner, asked once a
    /// brick: every face of it reads them.
    pub(crate) fn lit(&self, brick: IVec3) -> Vec<&super::Source> {
        let brick = brick.to_array();
        let sees = |src: &&super::Source| {
            let seen = self.seen.and_then(|s| s.get(&src.cell));
            seen.is_some_and(|v| v.binary_search(&brick).is_ok())
        };
        self.layer.sources.iter().filter(sees).collect()
    }

    /// The flux (W/m²) the point sources `lit` give a face at `at` facing
    /// `normal`.
    fn radiant(&self, (at, normal): (Vec3, Vec3), lit: &[&super::Source]) -> f32 {
        let mut q = 0.0f64;
        let least = 0.5 * self.grid.n as f32 * self.still.voxel_m();
        for src in lit {
            let to = src.at - at;
            let r = to.length();
            if r > src.reach(self.reach_m) || r <= 0.0 {
                continue;
            }
            if src.engulfs(at) {
                return ENGULFED_W_M2 as f32;
            }
            let cos = normal.dot(to) / r;
            if cos <= 0.0 || r > self.reach_m {
                continue;
            }
            let r = f64::from(r.max(least));
            q += src.power_w * f64::from(cos) / (4.0 * std::f64::consts::PI * r * r);
        }
        q.min(FLAME_W_M2) as f32
    }
}

impl Surroundings for View<'_> {
    fn gas(&self, face: &Face) -> Gas {
        let brick = face.voxel.div_euclid(IVec3::splat(voxphys_matter::BRICK));
        self.gas_of(face, &self.lit(brick)).0
    }
}

impl View<'_> {
    /// The gas at `face` of a brick the sources `lit` see, and the layer it
    /// meets (to book what the face takes to its cell).
    pub(crate) fn gas_of(&self, face: &Face, lit: &[&super::Source]) -> (Gas, Option<Met>) {
        let eps = self.eps_of(face);
        let radiant = eps * self.radiant((face.at, face.normal), lit);
        let mut gas = ambient(self.ambient_c, eps);
        let met = self
            .cell_for(face.at, face.normal)
            .map(|(key, meets, t, depth)| {
                let eps_l = 1.0 - (-KAPPA * depth).exp();
                let (t_k, t0) = (t + KELVIN, f64::from(self.ambient_c) + KELVIN);
                let seen = (eps_l * t_k.powi(4) + (1.0 - eps_l) * t0.powi(4)).powf(0.25);
                gas.t_rad_c = (seen - KELVIN) as f32;
                let mut alpha = 0.0;
                if meets == Meets::In {
                    gas.t_c = t as f32;
                    gas.alpha = LAYER_ALPHA;
                    alpha = f64::from(LAYER_ALPHA);
                    let up = (self.pose.rot.inverse() * face.normal).z;
                    if up < -0.5 && self.layer.flamed.contains(&key) {
                        gas.extra_w_m2 += eps * CEILING_FLAME_W_M2;
                    }
                }
                Met {
                    cell: key,
                    t_k,
                    eps_l,
                    eps: f64::from(eps),
                    alpha,
                }
            });
        gas.extra_w_m2 += radiant;
        (gas, met)
    }
}

/// A cell's layer temperature (°C) and depth (m, at most its height), for
/// ambient `ambient_c`, cells `width` (m) wide and voxels `s`.
pub(crate) fn state(c: &super::Cell, (ambient_c, width, s): (f64, f32, f32)) -> (f64, f64) {
    if c.m <= 0.0 {
        return (ambient_c, 0.0);
    }
    let t0 = ambient_c + KELVIN;
    let t = t0 + c.rise();
    let rho = RHO_T / t;
    let area = f64::from(width).powi(2);
    let height = f64::from((c.hi - c.lo) as f32 * s);
    ((t - KELVIN), (c.m / (rho * area)).min(height))
}

impl<K: Key> Physics<K> {
    /// The air as the heat reads it for `owner`'s faces: none while the
    /// layer gives nothing but the ambient air.
    pub(crate) fn layer_view(&self, owner: Owner) -> Option<View<'_>> {
        if !self.layer.active() {
            return None;
        }
        let (still, pose) = self.placed(Owner::Still)?;
        Some(View {
            layer: &self.layer,
            still,
            pose,
            matter: self.object(owner)?,
            seen: match owner {
                Owner::Still => Some(&self.layer.seen),
                body => self.layer.seen_of.get(&body),
            },
            rows: self.heat.rows_ref(),
            grid: self.layer_grid(still.voxel_m()),
            ambient_c: self.air.ambient_c,
            reach_m: self.air.radiant_reach_m,
        })
    }

    /// The point sources' bricks seen (each brick of the still matter
    /// within reach whose middle a ray from the source reaches), read
    /// again after an edit of the still matter.
    pub(crate) fn see_sources(&mut self) {
        if self.layer.seen_at != self.layer.edits {
            self.layer.seen.clear();
            self.layer.seen_at = self.layer.edits;
        }
        let Some((still, pose)) = self.placed(Owner::Still) else {
            return;
        };
        let reach = self.air.radiant_reach_m;
        let b = voxphys_matter::BRICK;
        let size = b as f32 * still.voxel_m();
        let mut found = Vec::new();
        let wanted: Vec<Source> = self
            .layer
            .sources
            .iter()
            .filter(|s| !self.layer.seen.contains_key(&s.cell))
            .copied()
            .collect();
        for src in wanted {
            let local = pose.to_local(src.at);
            let reach = src.reach(reach);
            let lo = still
                .voxel_at(local - Vec3::splat(reach))
                .div_euclid(IVec3::splat(b));
            let hi = still
                .voxel_at(local + Vec3::splat(reach))
                .div_euclid(IVec3::splat(b));
            let mut seen = Vec::new();
            for key in still.brick_keys() {
                if key.cmplt(lo).any() || key.cmpgt(hi).any() {
                    continue;
                }
                let centre = pose.to_world((key.as_vec3() + Vec3::splat(0.5)) * size);
                if self.source_reaches(src.at, centre, size) {
                    seen.push(key.to_array());
                }
            }
            seen.sort_unstable();
            found.push((src.cell, seen));
        }
        self.layer.seen.extend(found);
        self.see_sources_from_bodies();
    }

    /// Whether a ray from a source at `from` reaches a brick `size` (m) a
    /// side about `centre` past the still matter.
    fn source_reaches(&self, from: Vec3, centre: Vec3, size: f32) -> bool {
        let way = centre - from;
        let len = way.length();
        if len <= 1e-6 {
            return true;
        }
        let still = self.core.key(Owner::Still);
        let any = self.barriers.any();
        let shades = |k: K| {
            Some(k) == still
                || (any
                    && matches!(self.core.owner(k),
                        Some(Owner::Body(id)) if self.barriers.is_barrier(id)))
        };
        let hit = self
            .core
            .scene()
            .first((from, way / len, len), shades, |_| true);
        hit.is_none_or(|h| h.t_in >= len - 0.87 * size)
    }

    /// The bricks of each body within a source's reach that it sees: read
    /// again for what moved, as the still matter's are after an edit.
    fn see_sources_from_bodies(&mut self) {
        let reach = self.air.radiant_reach_m;
        let sources = std::mem::take(&mut self.layer.sources);
        let mut seen_of = std::mem::take(&mut self.layer.seen_of);
        let edited = self.layer.seen_of_at != self.layer.edits;
        self.layer.seen_of_at = self.layer.edits;
        seen_of.retain(|o, _| !edited && !self.awake(*o) && self.object(*o).is_some());
        for (id, body) in self.core.bodies() {
            let owner = Owner::Body(id);
            if sources.is_empty() {
                continue;
            }
            let near = |s: &&Source| s.at.distance(body.middle()) <= s.reach(reach) + body.reach();
            let wanted = |s: &&Source| seen_of.get(&owner).is_none_or(|m| !m.contains_key(&s.cell));
            let list: Vec<Source> = sources
                .iter()
                .filter(near)
                .filter(wanted)
                .copied()
                .collect();
            let Some((object, pose)) = self.placed(owner).filter(|_| !list.is_empty()) else {
                continue;
            };
            let size = voxphys_matter::BRICK as f32 * object.voxel_m();
            for src in list {
                let mut seen: Vec<[i32; 3]> = object
                    .brick_keys()
                    .filter(|k| {
                        let centre = pose.to_world((k.as_vec3() + Vec3::splat(0.5)) * size);
                        centre.distance(src.at) <= src.reach(reach) + size
                            && self.source_reaches(src.at, centre, size)
                    })
                    .map(|k| k.to_array())
                    .collect();
                seen.sort_unstable();
                seen_of.entry(owner).or_default().insert(src.cell, seen);
            }
        }
        self.layer.sources = sources;
        self.layer.seen_of = seen_of;
    }
}

impl<K: Key> Physics<K> {
    /// Each brick of the still matter about a layer cell over ambient, or
    /// seen by a point source, that holds a voxel of a row with `thermal`
    /// given a heat brick (cold), so that the heat's tick lists it.
    pub(crate) fn list_near_layer(&mut self) {
        if !self.layer.active() {
            return;
        }
        let Some(s) = self.object(Owner::Still).map(|o| o.voxel_m()) else {
            return;
        };
        let grid = self.layer_grid(s);
        let n = grid.n;
        let b = voxphys_matter::BRICK;
        let ambient = f64::from(self.air.ambient_c);
        let mut keys: std::collections::BTreeSet<[i32; 3]> = Default::default();
        for (k, c) in &self.layer.cells {
            let (t, _) = state(c, (ambient, n as f32 * s, s));
            if t - ambient < 1.0 {
                continue;
            }
            let lo = IVec3::new(k[0] * n - 1, k[1] * n - 1, c.lo - 1).div_euclid(IVec3::splat(b));
            let hi = IVec3::new(k[0] * n + n, k[1] * n + n, c.hi).div_euclid(IVec3::splat(b));
            for z in lo.z..=hi.z {
                for y in lo.y..=hi.y {
                    for x in lo.x..=hi.x {
                        keys.insert([x, y, z]);
                    }
                }
            }
        }
        for seen in self.layer.seen.values() {
            keys.extend(seen.iter().copied());
        }
        let rows = self.heat.rows(self.core.materials()).clone();
        let Some(object) = self
            .core
            .key(Owner::Still)
            .and_then(|key| self.core.object_mut(key))
        else {
            return;
        };
        let mut made = false;
        for k in keys {
            let key = IVec3::from_array(k);
            if object.layers().heat.brick(key).is_some() {
                continue;
            }
            let thermal = object.brick_reader(key).is_some_and(|r| {
                (0..512).any(|i| r.get(i).is_some_and(|v| rows.get(v.material).is_some()))
            });
            if thermal {
                object.layers_mut().heat.keep_brick(key);
                made = true;
            }
        }
        if made {
            self.busy.hot_bricks = self.busy.hot_bricks.max(1);
        }
        self.list_bodies_near_layer(&rows);
    }

    /// Each brick of a body that a point source sees, or that lies in or
    /// under a layer over ambient, given a heat brick as the still
    /// matter's is.
    fn list_bodies_near_layer(&mut self, rows: &Rows) {
        let ambient = f64::from(self.air.ambient_c);
        let mut wanted: Vec<(K, IVec3)> = Vec::new();
        let Some(view) = self.layer_view(Owner::Still) else {
            return;
        };
        let s = view.still.voxel_m();
        let hot_box = self.hot_box(view.grid, s);
        let hot = |at: Vec3| {
            view.cell_for(at, Vec3::Z)
                .is_some_and(|(_, _, t, _)| t - ambient >= 1.0)
        };
        for (id, body) in self.core.bodies() {
            let owner = Owner::Body(id);
            let seen = self.layer.seen_of.get(&owner);
            let by_layer = hot_box.is_some_and(|(lo, hi)| {
                let m = view.pose.to_local(body.middle());
                let r = Vec3::splat(body.reach());
                m.cmpge(lo - r).all() && m.cmple(hi + r).all()
            });
            if seen.is_none() && !by_layer {
                continue;
            }
            let Some(key) = self.core.key(owner) else {
                continue;
            };
            let Some((object, pose)) = self.placed(owner) else {
                continue;
            };
            let size = voxphys_matter::BRICK as f32 * object.voxel_m();
            for k in object.brick_keys() {
                if object.layers().heat.brick(k).is_some() {
                    continue;
                }
                let a = k.to_array();
                let lit = seen.is_some_and(|m| m.values().any(|v| v.binary_search(&a).is_ok()));
                let met = || {
                    let corners = (0..8).map(|c| IVec3::new(c & 1, (c >> 1) & 1, (c >> 2) & 1));
                    by_layer
                        && corners
                            .map(|c| (k + c).as_vec3() * size)
                            .any(|p| hot(pose.to_world(p)))
                };
                let thermal = || {
                    object.brick_reader(k).is_some_and(|r| {
                        (0..512).any(|i| r.get(i).is_some_and(|v| rows.get(v.material).is_some()))
                    })
                };
                if (lit || met()) && thermal() {
                    wanted.push((key, k));
                }
            }
        }
        for (key, k) in &wanted {
            if let Some(object) = self.core.object_mut(*key) {
                object.layers_mut().heat.keep_brick(*k);
            }
        }
        if !wanted.is_empty() {
            self.busy.hot_bricks = self.busy.hot_bricks.max(1);
        }
    }

    /// The box (in the still matter's frame) of the cells over ambient.
    fn hot_box(&self, grid: Grid, s: f32) -> Option<(Vec3, Vec3)> {
        let ambient = f64::from(self.air.ambient_c);
        let width = grid.n as f32 * s;
        let hot = self
            .layer
            .cells
            .iter()
            .filter(|(_, c)| state(c, (ambient, width, s)).0 - ambient >= 1.0);
        hot.fold(None, |b, (k, c)| {
            let lo = Vec3::new(k[0] as f32 * width, k[1] as f32 * width, c.lo as f32 * s);
            let hi = Vec3::new(lo.x + width, lo.y + width, c.hi as f32 * s);
            Some(b.map_or((lo, hi), |(a, z): (Vec3, Vec3)| (a.min(lo), z.max(hi))))
        })
    }
}
