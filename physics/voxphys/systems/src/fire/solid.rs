//! Solid fuels at each heat tick's swap: what the slices read taken into
//! each fuel voxel's burning (lighting by the flux-time product or a
//! flame beside it, the fuel its burning faces gasified, its going out),
//! its burn rows due, its flame on the faces about it, and its heat
//! release as fires for the air; `ignite`; `give_way`'s part.

use std::collections::BTreeMap;
use std::time::Instant;

use glam::{IVec3, Vec2, Vec3};
use voxphys_matter::{BRICK, Burn, Burns, FACES, Heat, MaterialId, Object, Voxel};

use super::pool::pool_of;
use super::{
    BESIDE_W_M2, BURNING, FTP_HALF_S, FlameKind, Flamed, FuelRow, FuelRows, HEATING, Kind, OUT,
    PILOT_M, Read,
};
use crate::air::Burner;
use crate::give::{Gave, How};
use crate::heat::Rows;
use crate::{BodyId, Key, Owner, Physics};

/// The share of the heat a burning face takes that goes on into its voxel
/// (Tewarson's `L_g` holds it: raising the solid to its ignition
/// temperature is about 0.3 of wood's 1.8 MJ/kg). So a board warms through
/// as it burns, and a thick post stays cool under its char.
const INTO_SOLID: f64 = 0.3;

/// What a burning face's own flame and the flames facing it give it at
/// least (W/m²; estimated: just past what a face at wood's ignition
/// temperature loses to still air, 8.8 kW/m²).
const FACING_W_M2: f32 = 10e3;

/// Cell `i` of brick `key`, as a voxel.
pub(super) fn voxel_of(key: IVec3, i: u16) -> IVec3 {
    let i = i32::from(i);
    key * BRICK + IVec3::new(i % BRICK, (i / BRICK) % BRICK, i / (BRICK * BRICK))
}

/// What a tick's burning handed the air, by owner, brick and space (a brick
/// may hold two storeys, and a fire heats the room it burns in): power (W),
/// its power-weighted place (the world), the area burning (m²) and its
/// power-weighted radiant share.
#[derive(Debug, Default)]
struct Fires(BTreeMap<(Owner, [i32; 3], Space), Fire>);

/// The gas a burning face looks into: its compartment's seed cell and the
/// top of its cell (voxels, a storey of a compartment joined by a stair);
/// none in the open or on a body.
type Space = Option<([i32; 3], i32)>;

/// One brick's fire: power (W), power-weighted place, area (m²),
/// power-weighted radiant share, soot (kg/s), its first burning voxel and
/// the fuel it gasifies (kg/s).
type Fire = (f64, Vec3, f32, f64, f64, Option<IVec3>, f64);

impl Fires {
    fn add(
        &mut self,
        at: (Owner, IVec3, Space),
        power: f64,
        place: Vec3,
        (area, burns): (f32, Burns),
    ) {
        if power <= 0.0 || !power.is_finite() {
            return;
        }
        let key = (at.0, at.1.div_euclid(IVec3::splat(BRICK)).to_array(), at.2);
        let e = self.0.entry(key).or_default();
        e.0 += power;
        e.1 += place * power as f32;
        e.2 += area;
        e.3 += f64::from(burns.radiant) * power;
        let heat = f64::from(burns.heat_mj_kg) * 1e6;
        if heat > 0.0 {
            e.4 += f64::from(burns.soot) * power / heat;
            e.6 += power / heat;
        }
        e.5 = Some(match e.5 {
            Some(f) if (f.z, f.y, f.x) <= (at.1.z, at.1.y, at.1.x) => f,
            _ => at.1,
        });
    }

    fn burners(self) -> Vec<(Burner, Kind)> {
        self.0
            .into_iter()
            .map(
                |((owner, key, _), (w, sum, area, radiant, soot, first, kg))| {
                    let burner = Burner {
                        at: sum / w as f32,
                        power_w: w as f32,
                        diameter_m: (4.0 * area / std::f32::consts::PI).sqrt(),
                        radiant: (radiant / w) as f32,
                    };
                    let at = first.unwrap_or_else(|| IVec3::from_array(key) * BRICK);
                    let kind = Kind {
                        kind: FlameKind::Surface(owner, at),
                        soot_kg_s: soot as f32,
                        fuel_kg_s: kg as f32,
                    };
                    (burner, kind)
                },
            )
            .collect()
    }
}

/// What a tick's burning did to the books: heat gasifying fuel (J), and
/// what was added raising a lit voxel to its ignition temperature (J).
#[derive(Debug, Default, Clone, Copy)]
struct Booked {
    gasified: f64,
}

/// The wind's lean on a surface's flames: along the wind by the flame's
/// height times `LEAN` for each m/s (Thomas's tilt on a flame some metres
/// long; a wind-driven front reaches about that far ahead of its fire).
struct Leaning {
    /// Unit, in voxels, along the wind.
    along: Vec2,
    /// How far (voxels) a flame reaches, by brick.
    reach: BTreeMap<[i32; 3], f32>,
    wind_m_s: f32,
    s: f32,
}

/// How far a flame and the hot gas behind it reach for its height and each
/// m/s of wind (1/(m/s); estimated: 4 m/s lies it over four of its heights).
const LEAN: f32 = 1.0;
/// The least a surface's flame stands (m; estimated: low scrub's).
const LEAST_FLAME_M: f32 = 0.5;

impl Leaning {
    /// None in still air.
    fn of(wind: Vec2, s: f32, fires: &[(Burner, Kind)]) -> Option<Self> {
        let wind_m_s = wind.length();
        (wind_m_s > 0.0 && wind_m_s.is_finite()).then(|| {
            let mut reach = BTreeMap::new();
            for (b, kind) in fires {
                if let FlameKind::Surface(_, at) = kind.kind {
                    // (Byram's: a front's flame from its power a metre wide.)
                    let kw_m = 1e-3 * b.power_w / (BRICK as f32 * s);
                    let key = at.div_euclid(IVec3::splat(BRICK)).to_array();
                    reach.insert(key, (0.0775 * kw_m.powf(0.46)).max(LEAST_FLAME_M));
                }
            }
            Self {
                along: wind / wind_m_s,
                reach,
                wind_m_s,
                s,
            }
        })
    }

    /// The share of a flame's flux that reaches a face way `side` of it,
    /// the wind laying the flame away from what lies against it.
    fn against(&self, side: IVec3) -> f32 {
        let along = self.along.dot(Vec2::new(side.x as f32, side.y as f32));
        1.0 / (1.0 + (-along).max(0.0) * self.wind_m_s)
    }

    /// The faces burning voxel `p` of `object` leans over: `give` each
    /// (voxel, way it faces, share of the flame's flux): the tops of the
    /// surface along the wind, and the first thing standing in the way.
    fn falls_on(&self, object: &Object, p: IVec3, mut give: impl FnMut(IVec3, usize, f32)) {
        if object.get(p + IVec3::Z).is_some() {
            return;
        }
        let key = p.div_euclid(IVec3::splat(BRICK)).to_array();
        let height = self.reach.get(&key).copied().unwrap_or(LEAST_FLAME_M);
        let reach = (LEAN * self.wind_m_s * height / self.s).max(1.0);
        let mut z = p.z;
        let mut k = 1.0;
        while k <= reach {
            let (x, y) = (
                (self.along.x * k).round() as i32,
                (self.along.y * k).round() as i32,
            );
            let col = IVec3::new(p.x + x, p.y + y, z);
            let share = 1.0 - (k - 1.0) / reach;
            k += 1.0;
            // (The surface there, a voxel up or down; else what stands up.)
            let Some(top) = [col + IVec3::Z, col, col - IVec3::Z]
                .into_iter()
                .find(|q| object.get(*q).is_some())
            else {
                continue;
            };
            if object.get(top + IVec3::Z).is_some() {
                let way = if self.along.x.abs() >= self.along.y.abs() {
                    usize::from(self.along.x > 0.0)
                } else {
                    2 + usize::from(self.along.y > 0.0)
                };
                give(top, way, share);
                return;
            }
            z = top.z;
            give(top, 4, share);
        }
    }
}

/// Where burning voxel `p` of `object` at `pose` stands its flame (the
/// world): out of the faces burning (`read`).
fn flame_place(object: &Object, pose: voxphys_matter::Pose, p: IVec3, read: &Read) -> Vec3 {
    let n = Vec3::new(
        f32::from(read.out[0]),
        f32::from(read.out[1]),
        f32::from(read.out[2]),
    );
    let n = if n == Vec3::ZERO {
        Vec3::Z
    } else {
        n.normalize()
    };
    pose.to_world(object.centre_of(p) + n * (0.75 * object.voxel_m()))
}

/// Whether a flame stands beside voxel `p` of `object`: a burning voxel,
/// or a char of a row that burns at or over its ignition temperature.
fn flame_beside(object: &Object, rows: &FuelRows, p: IVec3, ambient_c: f32) -> bool {
    FACES.iter().any(|w| {
        let q = p + *w;
        let burn = object.layers().burn.get(q);
        burn.state == BURNING
            || object
                .get(q)
                .and_then(|v| rows.get(v.material))
                .is_some_and(|r| {
                    r.char && ambient_c + object.layers().heat.get(q).theta >= r.burns.ignites_c
                })
    })
}

impl<K: Key> Physics<K> {
    /// Before a swap: a burning voxel's flame on its faces onto its own
    /// char, into its gain (booked released), and the share of what its
    /// burning faces took that goes on into it (booked out of the gasifying).
    pub(crate) fn fire_before_swap(&mut self) {
        let started = Instant::now();
        let dt = f64::from(self.heat.sub_dt());
        let ambient = self.air.ambient_c;
        let rows = self.fire.rows(self.core.materials(), ambient).clone();
        let adds: Vec<(Owner, IVec3, f64, f64)> = self
            .fire
            .read
            .iter()
            .filter(|(_, _, r)| r.char_area > 0.0 || r.gasify > 0.0)
            .filter_map(|(o, key, r)| {
                let object = self.object(*o)?;
                let p = voxel_of(*key, r.cell);
                let row = rows.get(object.get(p)?.material)?;
                (object.layers().burn.get(p).state == BURNING).then(|| {
                    let flame = f64::from(row.burns.flame_kw_m2) * 1e3;
                    let cool = ambient + object.layers().heat.get(p).theta < row.burns.ignites_c;
                    let inward = if cool { INTO_SOLID * r.gasify } else { 0.0 };
                    (*o, p, flame * f64::from(r.char_area) * dt, inward)
                })
            })
            .collect();
        for (o, p, flame, inward) in adds {
            if self.heat_gain(o, p, flame + inward) {
                let ledger = self.heat.ledger_mut();
                ledger.released += flame;
                ledger.boiled -= inward;
            }
        }
        self.fire.time += started.elapsed();
    }

    /// After a swap: each fuel voxel read this tick lit, burnt or put out;
    /// the burn rows due; the flames about the burning ones; the fires
    /// for the air; the films a pilot lights.
    pub(crate) fn fire_after_swap(&mut self) {
        let started = Instant::now();
        let reads = std::mem::take(&mut self.fire.read);
        let ambient = self.air.ambient_c;
        let rows = self.fire.rows(self.core.materials(), ambient).clone();
        let heat_rows = self.heat.rows(self.core.materials()).clone();
        let spaces = self.fire_spaces(&reads);
        let mut fires = Fires::default();
        let mut booked = Booked::default();
        let mut from = 0;
        while let Some((owner, _, _)) = reads.get(from) {
            let owner = *owner;
            let len = reads
                .get(from..)
                .map_or(0, |r| r.iter().take_while(|x| x.0 == owner).count());
            let mine = reads.get(from..from + len).unwrap_or(&[]);
            let rooms = spaces.get(from..from + len).unwrap_or(&[]);
            from += len.max(1);
            self.fire_owner(
                owner,
                (mine, rooms),
                (&rows, &heat_rows),
                (&mut fires, &mut booked),
            );
        }
        self.fire.items += reads.len();
        let ledger = self.heat.ledger_mut();
        ledger.boiled += booked.gasified;
        self.fire.fires = fires.burners();
        if self.fire.spread_dirty {
            self.fire.spread_dirty = false;
            let mut burning = 0;
            for owner in self.owners() {
                burning += self.fire_spread(owner, (&rows, &heat_rows));
            }
            self.fire.burning = burning;
        } else {
            // (The faces the flames fall on keep their heat bricks.)
            let flamed: Vec<(Owner, Vec<[i32; 3]>)> = self
                .fire
                .flamed
                .iter()
                .map(|(o, f)| (*o, f.keys().copied().collect()))
                .collect();
            for (owner, keys) in flamed {
                let Some(object) = self.key(owner).and_then(|k| self.core.object_mut(k)) else {
                    continue;
                };
                for k in keys.into_iter().map(IVec3::from_array) {
                    object.layers_mut().heat.keep_brick(k);
                }
            }
        }
        self.fire_pilots();
        self.busy.burning = self.fire_busy();
        self.fire.time += started.elapsed();
    }

    /// The space each of `reads` burns into, if it is of the still matter
    /// and burning (each cell column's height asked once a tick).
    fn fire_spaces(&mut self, reads: &[(Owner, IVec3, Read)]) -> Vec<Space> {
        let mut known: BTreeMap<[i32; 3], Space> = BTreeMap::new();
        let Some((s, pose)) = self.placed(Owner::Still).map(|(o, p)| (o.voxel_m(), p)) else {
            return vec![None; reads.len()];
        };
        let grid = self.layer_grid(s);
        let mut out = Vec::with_capacity(reads.len());
        for (owner, key, r) in reads {
            let p = voxel_of(*key, r.cell);
            let at = self
                .object(Owner::Still)
                .filter(|o| *owner == Owner::Still && o.layers().burn.get(p).state == BURNING);
            let Some(place) = at.map(|o| flame_place(o, pose, p, r)) else {
                out.push(None);
                continue;
            };
            let q = (place / s).floor().as_ivec3();
            let n = grid.n.max(1);
            let cell = [q.x.div_euclid(n), q.y.div_euclid(n), q.z];
            let space = match known.get(&cell) {
                Some(space) => *space,
                None => {
                    let space = self.fire_cell(grid, place);
                    known.insert(cell, space);
                    space
                }
            };
            out.push(space);
        }
        out
    }

    /// `owner`'s fuel voxels read this tick (`reads`, and the space each
    /// burns into), taken into their burning.
    fn fire_owner(
        &mut self,
        owner: Owner,
        (reads, spaces): (&[(Owner, IVec3, Read)], &[Space]),
        (rows, heat_rows): (&FuelRows, &Rows),
        (fires, booked): (&mut Fires, &mut Booked),
    ) {
        let dt = self.heat.sub_dt();
        let ambient = self.air.ambient_c;
        let Some(key) = self.key(owner) else { return };
        let Some(pose) = self.core.scene().pose(key) else {
            return;
        };
        let Some((object, materials)) = self.core.object_mut_with_materials(key) else {
            return;
        };
        let s = object.voxel_m();
        let kg = f64::from(s).powi(3);
        for ((_, bk, r), space) in reads.iter().zip(spaces) {
            let p = voxel_of(*bk, r.cell);
            let Some(v) = object.get(p) else { continue };
            let (Some(row), Some(hrow)) = (rows.get(v.material), heat_rows.get(v.material)) else {
                continue;
            };
            // (The liquid soaked into it, if that burns: its row, density, pool.)
            let wet = object.layers().wet.get(p);
            let soaked = wet
                .row
                .checked_sub(1)
                .map(MaterialId)
                .filter(|_| wet.m3 > 0.0);
            let soaked = soaked.and_then(|r| {
                let m = materials.get(r)?;
                Some((r, f64::from(m.density_kg_m3), m.flows?.pool?))
            });
            let mut b = object.layers().burn.get(p);
            let was = b;
            if b.state == BURNING {
                let mut h = object.layers().heat.get(p);
                let m = kg * f64::from(hrow.kg_m3);
                let t_ig = row.burns.ignites_c;
                let mut gasify = r.gasify.max(0.0);
                // (What gasifies dries it first: the water it fights.)
                b.doused_j = (f64::from(b.doused_j) - gasify).max(0.0) as f32;
                // (The faces' share is booked as the slice read it.)
                let mut past = 0.0;
                // (Held at its ignition temperature: heat past it gasifies.)
                if ambient + h.theta > t_ig && m > 0.0 {
                    let excess =
                        hrow.energy(m, h.theta, ambient) - hrow.energy(m, t_ig - ambient, ambient);
                    if excess.is_finite() && excess > 0.0 {
                        gasify += excess;
                        past += excess;
                        h.theta = t_ig - ambient;
                        object.layers_mut().heat.set(
                            p,
                            Heat {
                                theta: h.theta,
                                gain: h.gain,
                            },
                        );
                    }
                }
                booked.gasified += past;
                let lg = f64::from(row.burns.gasify_mj_kg) * 1e6;
                let burnt = if lg > 0.0 {
                    (gasify / lg).min(f64::from(b.fuel_kg))
                } else {
                    0.0
                };
                b.fuel_kg = (f64::from(b.fuel_kg) - burnt).max(0.0) as f32;
                let q = burnt * f64::from(row.burns.heat_mj_kg) * 1e6;
                self.fire.books.burned_kg += burnt;
                self.fire.books.released_j += q;
                let place = flame_place(object, pose, p, r);
                let area = r.burn_area + r.char_area;
                fires.add(
                    (owner, p, *space),
                    q / f64::from(dt),
                    place,
                    (area, row.burns),
                );
                if let Some((liquid, _, pool)) = soaked
                    && let Some((m3, kg)) = burn_soaked(object, p, soaked, area.max(s * s), dt)
                {
                    let j = kg * f64::from(pool.heat_mj_kg) * 1e6;
                    soaked_books(self.liquid.book(liquid), &mut self.fire.books, (m3, kg, j));
                    let burns = Burns {
                        radiant: pool.radiant,
                        soot: pool.soot,
                        ..row.burns
                    };
                    let burns = Burns {
                        heat_mj_kg: pool.heat_mj_kg,
                        ..burns
                    };
                    fires.add((owner, p, *space), j / f64::from(dt), place, (0.0, burns));
                }
                let cold = ambient + h.theta < t_ig && r.gasify <= 0.0 && soaked.is_none();
                if b.fuel_kg <= 0.0 || (cold && r.q < row.burns.critical_kw_m2 * 1e3) {
                    b.state = OUT;
                }
                let due = due_row(rows, v.material, b.fuel_kg, kg as f32);
                match due {
                    Some(to) => self
                        .fire
                        .due
                        .insert((owner, p.to_array()), (v.material, to)),
                    None => self.fire.due.remove(&(owner, p.to_array())),
                };
            } else if row.lights() && !(b.state == OUT && b.fuel_kg <= 0.0) {
                lights(
                    object,
                    (rows, row),
                    (p, r.q),
                    soaked.map(|s| s.2),
                    (&mut b, dt, ambient),
                );
            }
            if b != was {
                object.layers_mut().burn.set(p, b);
                self.fire.spread_dirty |= (b.state == BURNING) != (was.state == BURNING);
            }
        }
    }

    /// Fuel voxels `floors` of `owner` under lit films, over `dt` (s): their
    /// flame's flux on them lights them by the flux-time product, as it
    /// would a bare face (the film burnt thin, or soaked into the boards).
    pub(crate) fn films_light_floors(&mut self, owner: Owner, floors: &[IVec3], dt: f32) {
        if floors.is_empty() {
            return;
        }
        let ambient = self.air.ambient_c;
        let rows = self.fire.rows(self.core.materials(), ambient).clone();
        let Some(key) = self.key(owner) else { return };
        let Some((object, materials)) = self.core.object_mut_with_materials(key) else {
            return;
        };
        let s = object.voxel_m();
        let mut lit: Vec<(IVec3, f32)> = Vec::new();
        let mut warmed: Vec<IVec3> = Vec::new();
        for p in floors {
            let Some(row) = object
                .get(*p)
                .and_then(|v| rows.get(v.material))
                .filter(|r| r.lights())
            else {
                continue;
            };
            let mut b = object.layers().burn.get(*p);
            if b.state == BURNING {
                warmed.push(*p);
                continue;
            }
            if (b.state == OUT && b.fuel_kg <= 0.0) || b.doused_j > 0.0 {
                continue;
            }
            let q = BESIDE_W_M2 as f32;
            b.ftp += q * q * dt;
            b.state = HEATING;
            // (Soaked with what burns over it, it lights as that liquid does.)
            let wet = object.layers().wet.get(*p);
            let liquid = wet
                .row
                .checked_sub(1)
                .map(MaterialId)
                .filter(|_| wet.m3 > 0.0);
            let pool = liquid.and_then(|l| materials.get(l)?.flows?.pool);
            let t = ambient + object.layers().heat.get(*p).theta;
            if b.ftp >= row.ftp_ignites || pool.is_some_and(|f| t >= f.flash_c) {
                b.state = BURNING;
                if b.fuel_kg <= 0.0 {
                    b.fuel_kg = row.fuel_kg_m3 * s.powi(3);
                }
                lit.push((*p, row.burns.ignites_c));
            }
            object.layers_mut().burn.set(*p, b);
        }
        self.fire.spread_dirty |= !lit.is_empty();
        // (Lit, its top is as `ignite` makes it: the film's flame is on it.)
        for (p, t) in lit {
            if self.temperature(owner, p) < t {
                self.write_hold(owner, p, t);
            }
        }
        // (Burning, the film's flame goes on feeding it.)
        let j = BESIDE_W_M2 * f64::from(s * s) * f64::from(dt);
        for p in warmed {
            if self.heat_gain(owner, p, j) {
                self.heat.ledger_mut().released += j;
            }
        }
    }

    /// `owner`'s burning voxels' flames on the faces about them (each
    /// burning bare face's: the faces beside it along the surface, and
    /// those that look into the empty voxel before it), for the next tick,
    /// their bricks given heat bricks so the tick lists them. Gives how many
    /// burn.
    fn fire_spread(&mut self, owner: Owner, (rows, heat_rows): (&FuelRows, &Rows)) -> usize {
        let Some(object) = self.object(owner) else {
            return 0;
        };
        let mut flamed: Flamed = BTreeMap::new();
        let mut burning = 0;
        let leaning = Leaning::of(self.air.wind, object.voxel_m(), &self.fire.fires);
        let thermal = |q: IVec3| {
            object
                .get(q)
                .is_some_and(|v| heat_rows.get(v.material).is_some())
        };
        let mut give = |q: IVec3, d: usize, w: f32| {
            // (What burns too is kept to this: flames facing flames keep wood
            // alight that burns out alone.)
            let lit = object.layers().burn.get(q).state == BURNING;
            let w = if lit { (FACING_W_M2 - w).max(0.0) } else { w };
            let (b, c) = voxphys_matter::layer::cell_of(q);
            flamed.entry(b).or_default().push((c as u16, d as u8, w));
        };
        for (key, brick) in object.layers().burn.bricks() {
            for (i, _) in brick.iter().enumerate().filter(|(_, b)| b.state == BURNING) {
                let p = voxel_of(key, i as u16);
                let Some(row) = object.get(p).and_then(|v| rows.get(v.material)) else {
                    continue;
                };
                burning += 1;
                let w = row.burns.flame_kw_m2 * 1e3;
                if let Some(wind) = leaning.as_ref() {
                    wind.falls_on(object, p, |q, d, share| {
                        if thermal(q) {
                            give(q, d, w * share);
                        }
                    });
                }
                for (d, n) in FACES.iter().enumerate() {
                    let c = p + *n;
                    if object.get(c).is_some() {
                        continue;
                    }
                    for (e, side) in FACES.iter().enumerate() {
                        // (Along the surface: the next voxel's same face, if bare.)
                        let w = leaning.as_ref().map_or(w, |l| w * l.against(*side));
                        if e / 2 != d / 2 && thermal(p + *side) && object.get(c + *side).is_none() {
                            give(p + *side, d, w);
                        }
                        // (Looking into the empty voxel before the face.)
                        if *side != -*n && thermal(c + *side) {
                            give(c + *side, e ^ 1, w);
                        }
                    }
                }
            }
        }
        for faces in flamed.values_mut() {
            faces.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(b.2.total_cmp(&a.2)));
            faces.dedup_by_key(|f| (f.0, f.1));
        }
        let keys: Vec<[i32; 3]> = flamed.keys().copied().collect();
        if let Some(object) = self.key(owner).and_then(|k| self.core.object_mut(k)) {
            for k in keys {
                object.layers_mut().heat.keep_brick(IVec3::from_array(k));
            }
        }
        if flamed.is_empty() {
            self.fire.flamed.remove(&owner);
        } else {
            self.fire.flamed.insert(owner, flamed);
        }
        burning
    }

    /// The films a pilot lights: those at or over their flash point
    /// within `PILOT_M` under a burner.
    fn fire_pilots(&mut self) {
        let burners: Vec<Burner> = self.layer.burners.iter().flatten().copied().collect();
        for b in burners {
            let Some((object, pose)) = self.placed(Owner::Still) else {
                return;
            };
            let s = object.voxel_m();
            let local = pose.to_local(b.at);
            let p = object.voxel_at(local);
            let most = (PILOT_M / s).ceil() as i32 + 2;
            let Some(floor) = (0..=most).map(|k| p - IVec3::Z * k).find(|q| {
                object.get(*q).is_some_and(|v| {
                    self.core
                        .materials()
                        .get(v.material)
                        .is_none_or(|m| m.flows.is_none())
                })
            }) else {
                continue;
            };
            let f = object.layers().films.get(floor);
            let depth = ((f.lower.1 + f.upper.1) / f64::from(s * s)) as f32;
            let surface = (floor.z + 1) as f32 * s + depth;
            if depth > 0.0 && local.z - surface <= PILOT_M {
                self.light_film(Owner::Still, floor);
            }
        }
    }

    /// Lights the film on `owner`'s voxel `floor` if its top liquid burns
    /// as a pool and is at or over its flash point: whether it is lit.
    pub(crate) fn light_film(&mut self, owner: Owner, floor: IVec3) -> bool {
        let ambient = self.air.ambient_c;
        let Some(key) = self.key(owner) else {
            return false;
        };
        let Some((object, materials)) = self.core.object_mut_with_materials(key) else {
            return false;
        };
        let mut f = object.layers().films.get(floor);
        let area = f64::from(object.voxel_m()).powi(2);
        let Some((_, pool)) = pool_of(materials, &f, area) else {
            return false;
        };
        if f.lit {
            return true;
        }
        if f.lower.1 + f.upper.1 <= 0.0 || ambient + f.theta < pool.flash_c {
            return false;
        }
        f.lit = true;
        object.layers_mut().films.set(floor, f);
        self.fire.lit_films += 1;
        self.busy.burning = self.fire_busy();
        true
    }

    /// Lights `owner`'s voxel `voxel` if it is a fuel that holds fuel
    /// (raised to its ignition temperature if under it, booked added), or
    /// the film on it if that is at or over its flash point. Whether
    /// anything is alight there now.
    pub fn ignite(&mut self, owner: Owner, voxel: IVec3) -> bool {
        let ambient = self.air.ambient_c;
        let rows = self.fire.rows(self.core.materials(), ambient).clone();
        let Some(object) = self.object(owner) else {
            return false;
        };
        let row = object
            .get(voxel)
            .and_then(|v| rows.get(v.material).copied());
        let Some(row) = row.filter(FuelRow::lights) else {
            return self.light_film(owner, voxel);
        };
        let s = object.voxel_m();
        let b = object.layers().burn.get(voxel);
        if b.state == BURNING {
            return true;
        }
        if b.state == OUT && b.fuel_kg <= 0.0 {
            return false;
        }
        let fuel_kg = if b.fuel_kg > 0.0 {
            b.fuel_kg
        } else {
            row.fuel_kg_m3 * s.powi(3)
        };
        let Some(object) = self.key(owner).and_then(|k| self.core.object_mut(k)) else {
            return false;
        };
        object.layers_mut().burn.set(
            voxel,
            Burn {
                state: BURNING,
                ftp: b.ftp,
                fuel_kg,
                doused_j: 0.0,
            },
        );
        self.fire.spread_dirty = true;
        if self.temperature(owner, voxel) < row.burns.ignites_c {
            self.write_hold(owner, voxel, row.burns.ignites_c);
        }
        self.fire.burning += 1;
        self.busy.burning = self.fire_busy();
        true
    }

    /// Lights the fuel voxel nearest `point` (the world) within a voxel of
    /// it, of any owner, else the film under it: whether anything is
    /// alight there now.
    pub fn ignite_at(&mut self, point: Vec3) -> bool {
        let ambient = self.air.ambient_c;
        let rows = self.fire.rows(self.core.materials(), ambient).clone();
        let mut best: Option<(f32, Owner, IVec3)> = None;
        for owner in self.owners() {
            let Some((object, pose)) = self.placed(owner) else {
                continue;
            };
            let local = pose.to_local(point);
            let p = object.voxel_at(local);
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let q = p + IVec3::new(dx, dy, dz);
                        let fuel = object
                            .get(q)
                            .and_then(|v| rows.get(v.material))
                            .is_some_and(FuelRow::lights);
                        let d = object.centre_of(q).distance(local);
                        if fuel && best.is_none_or(|(b, _, _)| d < b) {
                            best = Some((d, owner, q));
                        }
                    }
                }
            }
        }
        if let Some((_, owner, q)) = best {
            return self.ignite(owner, q);
        }
        let Some((object, pose)) = self.placed(Owner::Still) else {
            return false;
        };
        let p = object.voxel_at(pose.to_local(point));
        let floor = (0..=2)
            .map(|k| p - IVec3::Z * k)
            .find(|q| object.get(*q).is_some());
        floor.is_some_and(|f| self.light_film(Owner::Still, f))
    }

    /// The burn rows due, told in `gave` (each step until applied).
    pub(crate) fn fire_gave(&mut self) {
        let ambient = self.air.ambient_c;
        let gave: Vec<Gave> = self
            .fire
            .due
            .iter()
            .filter_map(|((owner, p), (_, to))| {
                let (object, pose) = self.placed(*owner)?;
                let p = IVec3::from_array(*p);
                Some(Gave {
                    owner: *owner,
                    voxel: p,
                    at: pose.to_world(object.centre_of(p)),
                    how: match (
                        to,
                        self.fire
                            .rows_ref()
                            .and_then(|r| r.get(object.get(p)?.material)),
                    ) {
                        (Some(_), _) => How::Charred,
                        (None, Some(_)) => How::BurntOut,
                        (None, None) => How::FellOut,
                    },
                    utilisation: 0.0,
                    temperature_c: ambient + object.layers().heat.get(p).theta,
                })
            })
            .collect();
        self.gave.extend(gave);
    }

    /// `give_way`'s part for the fire: each burn row due on the owners
    /// `of` takes stepped down (or knocked out, burnt through), and what
    /// no longer holds released (bodies known by `fresh`'s keys).
    pub(crate) fn fire_give_way(
        &mut self,
        of: &impl Fn(Owner) -> bool,
        fresh: &mut impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        let due = std::mem::take(&mut self.fire.due);
        let mut by_owner: BTreeMap<Owner, Vec<(IVec3, voxphys_matter::MaterialId, Option<_>)>> =
            BTreeMap::new();
        for ((owner, p), (from, to)) in due {
            if of(owner) {
                by_owner
                    .entry(owner)
                    .or_default()
                    .push((IVec3::from_array(p), from, to));
            } else {
                self.fire.due.insert((owner, p), (from, to));
            }
        }
        let mut made = Vec::new();
        for (owner, list) in by_owner {
            let Some(object) = self.object(owner) else {
                continue;
            };
            let changes: Vec<(IVec3, Option<Voxel>)> = list
                .iter()
                .filter_map(|(p, from, to)| {
                    let v = object.get(*p).filter(|v| v.material == *from)?;
                    Some((*p, to.map(|m| Voxel { material: m, ..v })))
                })
                .collect();
            if changes.is_empty() {
                continue;
            }
            self.edit(owner, &changes);
            let from: Vec<IVec3> = changes
                .iter()
                .filter(|(_, v)| v.is_none())
                .flat_map(|(p, _)| FACES.map(|w| *p + w))
                .collect();
            if !from.is_empty() {
                made.extend(self.release(owner, &from, &mut *fresh));
            }
        }
        self.busy.burning = self.fire_busy();
        made
    }
}

/// Unlit fuel voxel `p` of `object` (of `row`), flux `q` (W/m²) on its most
/// exposed face, soaked in what burns as `soaked` if at all, its burning
/// `b` over a tick of `dt` (s): dried, and lit by the flux-time product or
/// a flame beside it.
fn lights(
    object: &Object,
    (rows, row): (&FuelRows, &FuelRow),
    (p, q): (IVec3, f32),
    soaked: Option<voxphys_matter::PoolFire>,
    (b, dt, ambient): (&mut Burn, f32, f32),
) {
    let s = object.voxel_m();
    let crit = row.burns.critical_kw_m2 * 1e3;
    b.ftp = if q > crit {
        b.ftp + q * q * dt
    } else {
        let kept = b.ftp * 0.5f32.powf(dt / FTP_HALF_S);
        if kept < 1e-6 * row.ftp_ignites {
            0.0
        } else {
            kept
        }
    };
    let t = ambient + object.layers().heat.get(p).theta;
    // (Doused, what falls on it dries it before anything lights.)
    let beside = flame_beside(object, rows, p, ambient);
    if b.doused_j > 0.0 {
        let flux = if beside {
            row.burns.flame_kw_m2 * 1e3
        } else {
            q
        };
        b.doused_j = (b.doused_j - flux * s * s * dt).max(0.0);
        b.ftp = 0.0;
    }
    let dry = b.doused_j <= 0.0;
    let lit_by_ftp = dry && b.ftp > 0.0 && b.ftp >= row.ftp_ignites;
    // (Soaked, it lights as its liquid would: a flame beside it at or over
    // the liquid's flash point.)
    let flash = soaked.map_or(row.burns.ignites_c, |pool| {
        pool.flash_c.min(row.burns.ignites_c)
    });
    if lit_by_ftp || (dry && t >= flash && beside) {
        b.state = BURNING;
        if b.fuel_kg <= 0.0 {
            b.fuel_kg = row.fuel_kg_m3 * s.powi(3);
        }
    } else if b.ftp > 0.0 {
        b.state = HEATING;
    } else if b.state == HEATING {
        b.state = 0;
    }
}

/// The row a voxel of `row` with `fuel_kg` left steps down to (voxels of
/// `kg` m³... the voxel's volume `vol` m³): none if it stays; `Some(None)`
/// if it burns through (no char).
fn due_row(
    rows: &FuelRows,
    row: voxphys_matter::MaterialId,
    fuel_kg: f32,
    vol: f32,
) -> Option<Option<voxphys_matter::MaterialId>> {
    let mut at = row;
    let mut moved = false;
    for _ in 0..256 {
        let Some(next) = rows.get(at).and_then(|r| r.next) else {
            break;
        };
        let level = rows.get(next).map_or(0.0, |r| r.fuel_kg_m3 * vol);
        if fuel_kg > level + 1e-9 * vol {
            break;
        }
        at = next;
        moved = true;
    }
    let through = rows.get(at).is_some_and(|r| !r.char && r.next.is_none()) && fuel_kg <= 0.0;
    match (moved, through) {
        (_, true) => Some(None),
        (true, false) => Some(Some(at)),
        (false, false) => None,
    }
}

/// The liquid soaked into voxel `p` of `object` (of `soaked`: its row,
/// density and pool) burnt over `dt` (s) at its pool rate on a burning
/// area `a` (m², its diameter `√(4a/π)`): the volume (m³) and mass (kg)
/// gone, if any.
fn burn_soaked(
    object: &mut Object,
    p: IVec3,
    soaked: Option<(voxphys_matter::MaterialId, f64, voxphys_matter::PoolFire)>,
    a: f32,
    dt: f32,
) -> Option<(f64, f64)> {
    let (_, rho, pool) = soaked?;
    let wet = object.layers().wet.get(p);
    let held = f64::from(wet.m3);
    if held <= 0.0 || rho <= 0.0 {
        return None;
    }
    let a = f64::from(a);
    let d = (4.0 * a / std::f64::consts::PI).sqrt();
    let rate = f64::from(pool.burn_kg_m2s) * (1.0 - (-f64::from(pool.k_beta) * d).exp());
    let m3 = (rate * a * f64::from(dt) / rho).min(held);
    let left = (held - m3).max(0.0) as f32;
    let wet = if left > 0.0 {
        voxphys_matter::Wet { m3: left, ..wet }
    } else {
        Default::default()
    };
    object.layers_mut().wet.set(p, wet);
    Some((m3, m3 * rho))
}

/// Soaked liquid burnt: `m3` (m³) of its books moved from soaked to
/// burned; `kg` of fuel and `j` (J) released in the fire's.
fn soaked_books(
    l: &mut crate::LiquidLedger,
    books: &mut super::FireBooks,
    (m3, kg, j): (f64, f64, f64),
) {
    l.soaked -= m3;
    l.burned += m3;
    books.burned_kg += kg;
    books.released_j += j;
}
