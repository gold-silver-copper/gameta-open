//! Liquids that boil and do not burn on hot and burning matter: what puts
//! a fire out. A film boils on a floor hotter than its boiling point, at up
//! to the critical heat flux, taking what the floor holds over that point;
//! a drop that strikes boils a share of itself on what is hot about the
//! strike, and the rest runs off as film; a drop in a hot layer heats and
//! boils, taking the layer's heat. Water on burning matter is held against
//! the fire: the heat it took from the voxel's burning (`Burn::doused_j`)
//! is undone by the heat its faces gasify with, so a voxel goes out when the
//! water outruns its fire (Tewarson's critical application rate), once it
//! has taken the heat of its burning skin. Out, that skin must dry again
//! before the voxel can light.

use glam::{IVec3, Vec3};
use voxphys_matter::{Burn, Film, Flows};

use super::{Drop, film_capacity, flows_of};
use crate::fire::{BURNING, OUT};
use crate::heat::{Rows, row_of};
use crate::{Key, Owner, Physics};

/// The most a boiling film takes through a face (W/m²): the critical heat
/// flux of water at one atmosphere (Zuber 1959, about 1.1 MW/m²).
pub(super) const BOILS_W_M2: f64 = 1.0e6;
/// The share of a drop's whole boiling heat it takes from hot matter it
/// strikes; the rest of it runs off (estimated: spray cooling's
/// effectiveness, 0.1–0.5 for a hose's stream on a hot wall).
const STRIKE_SHARE: f64 = 0.3;
/// How far a strike's splash reaches (m) and at most (voxels) (estimated).
const SPLASH_M: f32 = 1.5;
const SPLASH_MOST: i32 = 3;
/// A burning voxel is out when the water has taken the heat of its burning
/// skin, this deep over a face (m), this share of the way from its ignition
/// temperature to the liquid's boiling point (both estimated: a hot char
/// layer of a couple of centimetres; about 0.2 kg of water a square metre
/// of burning wood).
const SKIN_M: f32 = 0.02;
const QUENCHED: f32 = 0.5;
/// A drop's coefficient to the hot gas about it (W/m²·K; estimated: a
/// millimetre drop falling through a hot layer, Ranz & Marshall).
const DROP_W_M2K: f64 = 300.0;

/// Whether a liquid of `flows` boils on hot matter and takes its heat: it
/// has a latent heat and does not burn.
pub(super) fn quenches(flows: Flows) -> bool {
    flows.latent_j_kg > 0.0 && flows.pool.is_none()
}

/// The heat a film holds, up to all of it boiled off (J): its lower
/// liquid's to its boiling point, and that liquid's latent heat.
pub(super) fn boils_away(f: &Film, c: f64, flows: Flows, rho: f64, ambient: f32) -> f64 {
    c * f64::from((flows.boils_c - ambient - f.theta).max(0.0))
        + f.lower.1 * rho * f64::from(flows.latent_j_kg)
}

/// What voxel `p`'s heat over `t_c` (°C) comes to (J), its gain counted:
/// none for a voxel with no heat.
pub(super) fn held_over(
    rows: &Rows,
    object: &voxphys_matter::Object,
    p: IVec3,
    (t_c, ambient): (f32, f32),
) -> f64 {
    let Some(row) = row_of(rows, object, p) else {
        return 0.0;
    };
    let kg = f64::from(row.kg_m3) * f64::from(object.voxel_m()).powi(3);
    let h = object.layers().heat.get(p);
    let over = row.energy(kg, h.theta, ambient) - row.energy(kg, t_c - ambient, ambient);
    over + f64::from(h.gain)
}

impl<K: Key> Physics<K> {
    /// `joules` of a liquid boiling at `boils_c` taken from `owner`'s voxel
    /// `p`, what it holds over that point first; on a burning voxel the
    /// rest comes from its fire (booked released), the water held against
    /// its burning, and it goes out once that is its skin's heat. Gives
    /// what was taken.
    pub(super) fn quench(&mut self, owner: Owner, p: IVec3, joules: f64, boils_c: f32) -> f64 {
        let ambient = self.air.ambient_c;
        let Some(key) = self.key(owner) else {
            return 0.0;
        };
        let fuels = self.fire.rows(self.core.materials(), ambient);
        let rows = self.heat.rows(self.core.materials());
        let Some(object) = self.core.object_mut(key) else {
            return 0.0;
        };
        let over = held_over(rows, object, p, (boils_c, ambient)).max(0.0);
        let mut b = object.layers().burn.get(p);
        let burning = b.state == BURNING;
        let taken = if burning { joules } else { joules.min(over) };
        let from_matter = taken.min(over);
        let mut h = object.layers().heat.get(p);
        h.gain -= from_matter as f32;
        object.layers_mut().heat.set(p, h);
        let row = object.get(p).map(|v| v.material);
        let fuel = row
            .filter(|_| burning)
            .and_then(|m| Some((fuels.get(m)?.burns, rows.get(m)?)));
        if let Some((burns, r)) = fuel {
            let s = object.voxel_m();
            let kg = f64::from(r.kg_m3 * s * s * s.min(SKIN_M));
            let t_ig = burns.ignites_c;
            let t_out = t_ig + QUENCHED * (boils_c - t_ig);
            let skin =
                r.energy(kg, t_ig - ambient, ambient) - r.energy(kg, t_out - ambient, ambient);
            b.doused_j += taken as f32;
            if f64::from(b.doused_j) >= skin {
                b = Burn {
                    state: OUT,
                    ftp: 0.0,
                    ..b
                };
                self.fire.spread_dirty = true;
                self.fire.books.put_out += 1;
            }
            object.layers_mut().burn.set(p, b);
        }
        self.heat.ledger_mut().released += taken - from_matter;
        self.busy.hot_bricks = self.busy.hot_bricks.max(1);
        taken
    }

    /// The drop `d`, striking `voxel` of `owner` on its face `normal`,
    /// boils a share of itself on what is hot about the strike on that
    /// side (what burns first) if its liquid quenches. Whether any of it
    /// is left.
    pub(super) fn drop_strike(
        &mut self,
        owner: Owner,
        (voxel, normal): (IVec3, Vec3),
        d: &mut Drop,
    ) -> bool {
        let Some(fl) = flows_of(self.core.materials(), d.material).filter(|f| quenches(*f)) else {
            return true;
        };
        let ambient = self.air.ambient_c;
        let Some(key) = self.key(owner) else {
            return true;
        };
        let rows = self.heat.rows(self.core.materials());
        let Some(object) = self.core.scene().object(key) else {
            return true;
        };
        if object.layers().heat.is_empty() {
            return true;
        }
        let reach = ((SPLASH_M / object.voxel_m()).ceil() as i32).clamp(1, SPLASH_MOST);
        let (mut burning, mut hot) = (Vec::new(), Vec::new());
        for z in -reach..=reach {
            for y in -reach..=reach {
                for x in -reach..=reach {
                    let o = IVec3::new(x, y, z);
                    if o.as_vec3().dot(normal) < 0.0 {
                        continue;
                    }
                    let p = voxel + o;
                    if object.layers().burn.get(p).state == BURNING {
                        burning.push(p);
                    } else if ambient + object.layers().heat.get(p).theta > fl.boils_c
                        && held_over(rows, object, p, (fl.boils_c, ambient)) > 0.0
                    {
                        hot.push(p);
                    }
                }
            }
        }
        let on = if burning.is_empty() { hot } else { burning };
        if on.is_empty() {
            return true;
        }
        let row = d.material.0 + 1;
        let mut film = Film {
            lower: (row, d.volume_m3),
            theta: d.temperature_c - ambient,
            ..Film::default()
        };
        let c = film_capacity(self.core.materials(), &film);
        let rho = self
            .core
            .materials()
            .get(d.material)
            .map_or(0.0, |m| f64::from(m.density_kg_m3));
        let share = STRIKE_SHARE * boils_away(&film, c, fl, rho, ambient) / on.len() as f64;
        let taken: f64 = on
            .into_iter()
            .map(|p| self.quench(owner, p, share, fl.boils_c))
            .sum();
        self.take_into(d, &mut film, (c, taken))
    }

    /// `taken` (J) heats `film`, the parcel `d` is (of heat capacity `c`):
    /// past its boiling point it boils off, booked, and `d` is what is left.
    /// Whether any is.
    fn take_into(&mut self, d: &mut Drop, film: &mut Film, (c, taken): (f64, f64)) -> bool {
        let ambient = self.air.ambient_c;
        film.theta += (taken / c.max(1e-12)) as f32;
        if let Some((_, vol, joules)) = self.boil(film, ambient) {
            self.liquid.book(d.material).boiled += vol;
            self.heat.ledger_mut().boiled += joules;
        }
        d.volume_m3 = film.lower.1;
        d.temperature_c = ambient + film.theta;
        d.volume_m3 > 1e-15
    }

    /// Each drop that quenches, in a layer hotter than it, takes the
    /// layer's heat over a step of `dt` (s): through its own surface (the
    /// surface `6V/d` of a cloud of drops `d` across), up to what the cell
    /// holds; heated to its boiling point, it boils. Gives the drops
    /// left in `drops`.
    pub(super) fn drops_in_gas(&mut self, drops: Vec<Drop>, dt: f32) -> Vec<Drop> {
        if self.layer.cells.is_empty() {
            return drops;
        }
        let ambient = self.air.ambient_c;
        let met: Vec<_> = match self.layer_view(Owner::Still) {
            Some(view) => drops
                .iter()
                .map(|d| {
                    flows_of(self.core.materials(), d.material)
                        .filter(|f| quenches(*f))
                        .and_then(|_| view.gas_about(d.at))
                        .filter(|(_, t)| *t > f64::from(d.temperature_c))
                })
                .collect(),
            None => return drops,
        };
        let mut kept = Vec::with_capacity(drops.len());
        for (mut d, met) in drops.into_iter().zip(met) {
            let Some((key, t_c)) = met else {
                kept.push(d);
                continue;
            };
            let mut film = Film {
                lower: (d.material.0 + 1, d.volume_m3),
                theta: d.temperature_c - ambient,
                ..Film::default()
            };
            let c = film_capacity(self.core.materials(), &film);
            let area = 6.0 * d.volume_m3 / f64::from(d.diameter_m.max(1e-6));
            let q = DROP_W_M2K * area * (t_c - f64::from(d.temperature_c)) * f64::from(dt);
            let taken = self.layer_gives(key, q);
            self.heat.ledger_mut().air -= taken;
            if self.take_into(&mut d, &mut film, (c, taken)) {
                kept.push(d);
            }
        }
        kept
    }
}
