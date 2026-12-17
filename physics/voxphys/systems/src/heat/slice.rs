//! One hot brick's share of a heat tick: the conduction of the faces it
//! owns and the exchange at its voxels' bare faces, into gains, read from
//! the temperatures at the tick's start (`Hood`: the brick and its six
//! face neighbours, padded by a voxel).

use glam::IVec3;
use voxphys_matter::{BRICK, Burn, MaterialId, Object, Occupant, Pose, Voxel};

use super::{Gas, KELVIN, Row, Rows, SIGMA, Surroundings};
use crate::Owner;
use crate::air::{Met, Source};
use crate::fire::{BURNING, FireCtx, FuelRow, Read};
use crate::heat::Face;

/// A padded brick's side, and its cells.
const SIDE: i32 = BRICK + 2;
const PADDED: usize = (SIDE * SIDE * SIDE) as usize;
const CELLS: usize = (BRICK * BRICK * BRICK) as usize;

/// The ways a voxel faces, as `Face::dir` numbers them: (axis, sign).
pub(crate) const DIRS: [(usize, i32); 6] = [(0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)];

/// Place `l` (each of −1 to 8) in a padded brick.
fn padded(l: IVec3) -> usize {
    ((l.x + 1) + SIDE * (l.y + 1) + SIDE * SIDE * (l.z + 1)) as usize
}

/// Cell `i` of a brick, as its place in it.
pub(crate) fn local(i: usize) -> IVec3 {
    let i = i as i32;
    IVec3::new(i % BRICK, (i / BRICK) % BRICK, i / (BRICK * BRICK))
}

/// A brick and its six face neighbours' faces beside it: each cell's
/// material (+ 1; 0 empty) and temperature over ambient (K).
struct Hood {
    code: [u16; PADDED],
    theta: [f32; PADDED],
}

impl Hood {
    fn of(object: &Object, key: IVec3) -> Self {
        let mut hood = Self {
            code: [0; PADDED],
            theta: [0.0; PADDED],
        };
        hood.lay(object, key, (0..CELLS).map(|i| (i, padded(local(i)))));
        for (axis, sign) in DIRS {
            let e = IVec3::AXES.get(axis).copied().unwrap_or(IVec3::ZERO);
            let (edge, from) = if sign > 0 {
                (BRICK, 0)
            } else {
                (-1, BRICK - 1)
            };
            let face = (0..BRICK * BRICK).map(|uv| {
                let (u, v) = (uv % BRICK, uv / BRICK);
                let (l, at) = match axis {
                    0 => (IVec3::new(from, u, v), IVec3::new(edge, u, v)),
                    1 => (IVec3::new(u, from, v), IVec3::new(u, edge, v)),
                    _ => (IVec3::new(u, v, from), IVec3::new(u, v, edge)),
                };
                (cell(l), padded(at))
            });
            hood.lay(object, key + e * sign, face);
        }
        hood
    }

    /// Brick `brick`'s cells `cells` (each its cell there and its place
    /// here) laid in.
    fn lay(&mut self, object: &Object, brick: IVec3, cells: impl Iterator<Item = (usize, usize)>) {
        let Some(read) = object.brick_reader(brick) else {
            return;
        };
        let theta = object.layers().heat.brick(brick);
        let code = |v: Option<Voxel>| v.map_or(0, |v| u16::from(v.material.0) + 1);
        let uniform = read.uniform().map(|v| code(Some(v)));
        for (i, at) in cells {
            if let Some(c) = self.code.get_mut(at) {
                *c = uniform.unwrap_or_else(|| code(read.get(i)));
            }
            if let (Some(t), Some(h)) = (self.theta.get_mut(at), theta.and_then(|b| b.get(i))) {
                *t = h.theta;
            }
        }
    }
}

/// Place `l` (inside a brick) as its cell.
fn cell(l: IVec3) -> usize {
    (l.x + l.y * BRICK + l.z * BRICK * BRICK) as usize
}

/// What a slice reads: whose matter, where it is, the rows, the bricks
/// listed this tick (sorted), the time its gains are over (s), ambient
/// (°C), whether bare faces lose heat, and the user's surroundings.
pub(crate) struct Ctx<'a> {
    pub(crate) owner: Owner,
    pub(crate) object: &'a Object,
    pub(crate) pose: Pose,
    pub(crate) rows: &'a Rows,
    pub(crate) listed: &'a [[i32; 3]],
    pub(crate) dt: f32,
    pub(crate) ambient_c: f32,
    pub(crate) loss: bool,
    pub(crate) surroundings: Option<&'a dyn Surroundings>,
    /// The engine's air, when it is what the faces meet: each face's share
    /// of the exchange is booked to the layer outside it.
    pub(crate) layer: Option<&'a crate::air::View<'a>>,
    /// The rows that burn and the faces flames fall on, if any row burns.
    pub(crate) fire: Option<FireCtx<'a>>,
}

/// What a brick's share of a tick gave: the gains of its own voxels (by
/// cell) and of voxels beyond it, what went to the air and came from
/// flames (J), the largest ΣG/C it met (1/s), and its voxels and bare
/// faces.
#[derive(Debug, Default)]
pub(crate) struct Out {
    pub(crate) key: IVec3,
    pub(crate) own: Vec<(u16, f32)>,
    /// (Brick key, cell, gain), sorted by brick.
    pub(crate) far: Vec<([i32; 3], u16, f32)>,
    pub(crate) air: f64,
    pub(crate) released: f64,
    pub(crate) rate: f32,
    pub(crate) voxels: usize,
    pub(crate) faces: usize,
    /// Each face's share of what the air gave (J), by the layer cell it
    /// met, when the engine's layer is the gas.
    pub(crate) booked: Vec<([i32; 3], f64)>,
    /// What it read of its fuel voxels, in cell order.
    pub(crate) fuel: Vec<Read>,
}

/// A conductance (W/K) of a half voxel: across `area` (m²) along `path` (m).
fn half(k: f32, (area, path): (f32, f32)) -> f64 {
    if path > 0.0 && k > 0.0 {
        2.0 * f64::from(k) * f64::from(area) / f64::from(path)
    } else {
        0.0
    }
}

/// Two conductances in series.
fn series(a: f64, b: f64) -> f64 {
    if a > 0.0 && b > 0.0 {
        1.0 / (1.0 / a + 1.0 / b)
    } else {
        0.0
    }
}

/// A voxel's own: its material, fill, temperature (°C), conductivity and
/// capacity (J/K).
struct Me {
    material: MaterialId,
    fill: f32,
    t_c: f32,
    k: f32,
    cap: f64,
}

/// What coats a voxel: its material and kilograms.
type Laid = Option<(MaterialId, f32)>;

/// The padded cells' strides along each axis.
const STRIDES: [usize; 3] = [1, SIDE as usize, (SIDE * SIDE) as usize];

/// A voxel's six face neighbours in a hood: each one's padded place,
/// material (+ 1) and temperature over ambient, in `DIRS` order.
struct Around {
    at: [usize; 6],
    code: [u16; 6],
    theta: [f32; 6],
}

impl Around {
    fn of(hood: &Hood, c: usize) -> Self {
        let mut a = Self {
            at: [0; 6],
            code: [0; 6],
            theta: [0.0; 6],
        };
        for (d, (axis, sign)) in DIRS.iter().enumerate() {
            let stride = STRIDES.get(*axis).copied().unwrap_or(0);
            let at = if *sign > 0 {
                c + stride
            } else {
                c.saturating_sub(stride)
            };
            if let (Some(slot), Some(code), Some(theta)) =
                (a.at.get_mut(d), a.code.get_mut(d), a.theta.get_mut(d))
            {
                *slot = at;
                *code = hood.code.get(at).copied().unwrap_or(0);
                *theta = hood.theta.get(at).copied().unwrap_or(0.0);
            }
        }
        a
    }

    /// How the voxel's matter lies (`Object::occupant`), its own material
    /// `code`.
    fn occupant(&self, code: u16) -> Occupant {
        let alone = |a: usize| {
            self.code.get(2 * a).is_none_or(|c| *c != code)
                && self.code.get(2 * a + 1).is_none_or(|c| *c != code)
        };
        match (alone(0), alone(1), alone(2)) {
            (true, false, false) => Occupant::Panel(0),
            (false, true, false) => Occupant::Panel(1),
            (false, false, true) => Occupant::Panel(2),
            (false, true, true) => Occupant::Bar(0),
            (true, false, true) => Occupant::Bar(1),
            (true, true, false) => Occupant::Bar(2),
            _ => Occupant::Solid,
        }
    }
}

/// A brick's share of the tick under way: what it reads, and the gains,
/// capacities and conductances (each voxel's faces' met here: its rate)
/// it has found so far.
struct Work<'a> {
    ctx: &'a Ctx<'a>,
    hood: Hood,
    key: IVec3,
    /// The faces to a listed brick of a lower key are its, by way.
    theirs: [bool; 6],
    own: [f32; CELLS],
    caps: [f32; CELLS],
    conducts: [f32; CELLS],
    out: Out,
    /// The brick's burning, and the faces flames fall on in it.
    burn: Option<&'a [Burn; CELLS]>,
    flamed: &'a [(u16, u8, f32)],
    /// The layer's point sources that see the brick.
    lit: Vec<&'a Source>,
}

/// A voxel in its brick: its cell and place, its own, how its matter lies,
/// and its temperature over ambient.
struct At {
    i: usize,
    l: IVec3,
    me: Me,
    row: Row,
    occupant: Occupant,
    theta: f32,
}

/// Brick `key`'s share of the tick: none if it left its owner.
pub(crate) fn brick(ctx: &Ctx, key: IVec3) -> Option<Out> {
    let object = ctx.object;
    object.layers().heat.brick(key)?;
    object.brick_reader(key)?;
    let theirs = DIRS.map(|(axis, sign)| {
        let next = (key + IVec3::AXES.get(axis).copied().unwrap_or(IVec3::ZERO) * sign).to_array();
        next < key.to_array() && ctx.listed.binary_search(&next).is_ok()
    });
    let mut work = Work {
        ctx,
        hood: Hood::of(object, key),
        key,
        theirs,
        own: [0.0; CELLS],
        caps: [0.0; CELLS],
        conducts: [0.0; CELLS],
        out: Out {
            key,
            ..Out::default()
        },
        burn: ctx
            .fire
            .as_ref()
            .and_then(|_| object.layers().burn.brick(key)),
        flamed: ctx
            .fire
            .as_ref()
            .and_then(|f| f.flamed)
            .and_then(|f| f.get(&key.to_array()))
            .map_or(&[], Vec::as_slice),
        lit: ctx.layer.map_or_else(Vec::new, |view| view.lit(key)),
    };
    let coats = object.brick_coats(key);
    for i in 0..CELLS {
        work.voxel(i, coats);
    }
    let mut out = work.out;
    // (A voxel's faces met by a brick beside it are not counted here: its
    // rate is taken twice.)
    for (cap, g) in work.caps.iter().zip(&work.conducts) {
        if *cap > 0.0 {
            out.rate = out.rate.max(2.0 * g / cap);
        }
    }
    out.far.sort_by_key(|f| f.0);
    out.own = work
        .own
        .iter()
        .enumerate()
        .filter(|(_, g)| **g != 0.0)
        .map(|(i, g)| (i as u16, *g))
        .collect();
    Some(out)
}

impl Work<'_> {
    /// Cell `i`'s conduction over the faces it owns and its exchange at
    /// its bare faces (`coats` the brick's).
    fn voxel(&mut self, i: usize, coats: Option<&[(u16, voxphys_matter::Coat)]>) {
        let ctx = self.ctx;
        let l = local(i);
        let c = padded(l);
        let code = self.hood.code.get(c).copied().unwrap_or(0);
        let Some(material) = code
            .checked_sub(1)
            .and_then(|m| u8::try_from(m).ok())
            .map(MaterialId)
        else {
            return;
        };
        let Some(row) = ctx.rows.get(material).copied() else {
            return;
        };
        let theta = self.hood.theta.get(c).copied().unwrap_or(0.0);
        let around = Around::of(&self.hood, c);
        // (A cold voxel in the ambient air does nothing but meet a hot one
        // beyond the brick over a face it owns: a hot voxel meets its
        // faces to cold ones in the brick.)
        let (hot, ambient) = (theta != 0.0, ctx.surroundings.is_none());
        let meets = (0..6).any(|d| {
            around.theta.get(d).is_some_and(|t| *t != 0.0) && self.beyond(l, d).is_some_and(|t| !t)
        });
        let flamed = self.flamed_of(i);
        let lit = flamed.iter().any(|w| *w > 0.0);
        if ambient && !hot && !meets && !lit {
            return;
        }
        let s = ctx.object.voxel_m();
        let t_c = ctx.ambient_c + theta;
        let cap = f64::from(s).powi(3)
            * f64::from(row.kg_m3)
            * f64::from(row.thermal.specific_heat.at(t_c));
        if cap <= 0.0 {
            return;
        }
        let me = Me {
            material,
            fill: row.fill,
            t_c,
            k: row.thermal.conductivity.at(t_c),
            cap,
        };
        let at = At {
            i,
            l,
            me,
            row,
            occupant: around.occupant(code),
            theta,
        };
        let mut bare: [Option<f32>; 6] = [None; 6];
        for (d, slot) in bare.iter_mut().enumerate() {
            *slot = self.face(&at, &around, d);
        }
        if let Some(c) = self.caps.get_mut(i) {
            *c = at.me.cap as f32;
        }
        self.out.voxels += 1;
        let fuel = ctx.fire.as_ref().and_then(|f| f.rows.get(material));
        let burning = fuel.is_some()
            && self
                .burn
                .and_then(|b| b.get(i))
                .is_some_and(|b| b.state == BURNING);
        let mut fired = Fired {
            flamed,
            burning: fuel.filter(|_| burning).map(|f| {
                (
                    f64::from(f.burns.ignites_c) + KELVIN,
                    f64::from(f.burns.flame_kw_m2) * 1e3,
                )
            }),
            ..Fired::default()
        };
        // (In the ambient air, a cold face exchanges nothing.)
        if ctx.loss && (hot || !ambient || lit) && bare.iter().any(Option::is_some) {
            self.out.faces += bare.iter().flatten().count();
            let laid = coats
                .and_then(|c| {
                    c.binary_search_by_key(&(i as u16), |(j, _)| *j)
                        .ok()
                        .and_then(|at| c.get(at))
                })
                .and_then(|(_, c)| c.laid);
            let p = self.key * BRICK + l;
            let lit = self.lit.as_slice();
            let de = exchange(
                ctx,
                (p, &at.me, laid),
                (&bare, lit),
                (&mut self.out, &mut fired),
            );
            if let Some(gain) = self.own.get_mut(i) {
                *gain += de as f32;
            }
        }
        // (A fuel voxel unlit, with nothing building to light it, under its
        // critical flux and its ignition temperature, and dry: nothing for
        // the fire to read.)
        let idle = |f: &FuelRow| {
            let b = self
                .burn
                .and_then(|b| b.get(i))
                .copied()
                .unwrap_or_default();
            !burning
                && b.ftp <= 0.0
                && fired.q <= f.burns.critical_kw_m2 * 1e3
                && t_c < f.burns.ignites_c
                && ctx.object.layers().wet.get(self.key * BRICK + l).m3 <= 0.0
        };
        if let Some(fuel) = fuel.filter(|f| !idle(f)) {
            self.read_fuel((i, fuel, burning), (&around, &bare), &fired);
        }
    }

    /// The flames' flux on cell `i`'s faces this tick (W/m², by way).
    fn flamed_of(&self, i: usize) -> [f32; 6] {
        let mut out = [0.0f32; 6];
        let i = i as u16;
        let from = self.flamed.partition_point(|f| f.0 < i);
        for (_, d, w) in self
            .flamed
            .get(from..)
            .unwrap_or(&[])
            .iter()
            .take_while(|f| f.0 == i)
        {
            if let Some(slot) = out.get_mut(usize::from(*d)) {
                *slot = slot.max(*w);
            }
        }
        out
    }

    /// What fuel voxel `i` (of `fuel`, `burning` or not) gave the fire: its
    /// faces onto its own char, its bare faces and what they read.
    fn read_fuel(
        &mut self,
        (i, fuel, burning): (usize, &FuelRow, bool),
        (around, bare): (&Around, &[Option<f32>; 6]),
        fired: &Fired,
    ) {
        let s = self.ctx.object.voxel_m();
        let mut char_area = 0.0;
        if burning && let Some(rows) = self.ctx.fire.as_ref().map(|f| f.rows) {
            for code in around.code {
                let row = code
                    .checked_sub(1)
                    .and_then(|m| u8::try_from(m).ok())
                    .map(MaterialId);
                if row
                    .and_then(|m| rows.get(m))
                    .is_some_and(|r| r.char && r.solid == fuel.solid)
                {
                    char_area += s * s;
                }
            }
        }
        let mut out = [0i8; 3];
        for (d, a) in bare.iter().enumerate() {
            if a.is_some() {
                let (axis, sign) = DIRS.get(d).copied().unwrap_or((0, 1));
                if let Some(o) = out.get_mut(axis) {
                    *o = o.saturating_add(sign as i8);
                }
            }
        }
        self.out.fuel.push(Read {
            cell: i as u16,
            q: fired.q,
            gasify: fired.gasify,
            char_area,
            burn_area: fired.area as f32,
            out,
        });
    }

    /// Whether way `d` from `l` leaves the brick: none if not; else
    /// whether the brick it meets owns the face.
    fn beyond(&self, l: IVec3, d: usize) -> Option<bool> {
        let (axis, sign) = DIRS.get(d).copied().unwrap_or((0, 1));
        let along = [l.x, l.y, l.z].get(axis).copied().unwrap_or(0) + sign;
        (!(0..BRICK).contains(&along)).then(|| self.theirs.get(d).copied().unwrap_or(true))
    }

    /// The voxel `at`'s face `d`: its conduction into the gains, if it owns
    /// it; its area (m²) if it is bare.
    fn face(&mut self, at: &At, around: &Around, d: usize) -> Option<f32> {
        let (ctx, s) = (self.ctx, self.ctx.object.voxel_m());
        let (axis, sign) = DIRS.get(d).copied().unwrap_or((0, 1));
        let a = axis as u8;
        let (&code_q, &theta_q, &at_q) =
            (around.code.get(d)?, around.theta.get(d)?, around.at.get(d)?);
        if code_q == 0 {
            // (A panel's edges are its fill of the face.)
            let share = match at.occupant {
                Occupant::Panel(n) if n != a => at.me.fill,
                _ => 1.0,
            };
            return Some(share * s * s);
        }
        let mq = MaterialId(u8::try_from(code_q - 1).ok()?);
        let row_q = ctx.rows.get(mq)?;
        // (Each face once: its owner's, which credits both sides' rates:
        // in the brick, the hot side's, or the upper of two hot ones.)
        let hot = at.theta != 0.0;
        let beyond = self.beyond(at.l, d);
        let mine = match beyond {
            None => hot && (sign > 0 || theta_q == 0.0),
            Some(theirs) => !theirs,
        };
        if !mine || (!hot && theta_q == at.theta) {
            return None;
        }
        let e = IVec3::AXES.get(axis).copied().unwrap_or(IVec3::ZERO) * sign;
        let t_q = ctx.ambient_c + theta_q;
        let me = &at.me;
        let g = if mq == me.material {
            // (One row on both sides: the same area and path.)
            let (area, path) = Occupant::Solid.across(a, me.fill);
            let k_q = if at.row.k_constant {
                me.k
            } else {
                at.row.thermal.conductivity.at(t_q)
            };
            let k = 2.0 * f64::from(me.k) * f64::from(k_q) / f64::from(me.k + k_q).max(1e-12);
            k * f64::from(area * s) / f64::from(path)
        } else {
            let occupant_q = match beyond {
                None => Around::of(&self.hood, at_q).occupant(code_q),
                Some(_) => {
                    let q = self.key * BRICK + at.l + e;
                    ctx.object.occupant(q, |v: Voxel| v.material == mq)
                }
            };
            let side = |o: Occupant, fill: f32| {
                let (area, path) = o.across(a, fill);
                (area * s * s, path * s)
            };
            series(
                half(me.k, side(at.occupant, me.fill)),
                half(
                    row_q.thermal.conductivity.at(t_q),
                    side(occupant_q, row_q.fill),
                ),
            )
        };
        if g <= 0.0 {
            return None;
        }
        let q = (g * f64::from(t_q - me.t_c) * f64::from(ctx.dt)) as f32;
        self.gain(at.i, q, g);
        match beyond {
            None => self.gain(cell(at.l + e), -q, g),
            Some(_) => {
                let (b, c) = voxphys_matter::layer::cell_of(self.key * BRICK + at.l + e);
                self.out.far.push((b, c as u16, -q));
            }
        }
        None
    }

    /// Cell `i` gains `q` (J) over a face of conductance `g` (W/K).
    fn gain(&mut self, i: usize, q: f32, g: f64) {
        if let Some(gain) = self.own.get_mut(i) {
            *gain += q;
        }
        if let Some(sum) = self.conducts.get_mut(i) {
            *sum += g as f32;
        }
    }
}

/// What a fuel voxel's exchange reads and does: the flames' flux on each
/// of its faces (W/m²), its ignition temperature (K) and own flame's flux
/// (W/m²) if it burns; and found: the flux on its most exposed bare face
/// were it at ambient (W/m²), the heat its burning faces took to gasify
/// it (J) and their area (m²).
#[derive(Debug, Default)]
struct Fired {
    flamed: [f32; 6],
    burning: Option<(f64, f64)>,
    q: f32,
    gasify: f64,
    area: f64,
}

/// A burning fuel's bare face of `area` (m², the layer it meets)
/// in gas `(alpha, eps_rad, t_g, t_r, extra)` (K; W/m²) over `dt` (s):
/// whether it nets heat held at its ignition temperature with its own
/// flame's flux in (Tewarson's burning: that heat gasifies the fuel,
/// booked, and the face takes no part in the relaxation).
fn burn_face(
    dt: f32,
    (alpha, eps_rad, tg, tr, extra): (f64, f64, f64, f64, f64),
    (area, met): (f64, Option<Met>),
    (out, fired): (&mut Out, &mut Fired),
) -> bool {
    let Some((t_ig, own)) = fired.burning else {
        return false;
    };
    let heat = alpha * (tg - t_ig) + eps_rad * SIGMA * (tr.powi(4) - t_ig.powi(4));
    if heat + extra + own <= 0.0 {
        return false;
    }
    let dt = f64::from(dt);
    fired.gasify += (heat + extra + own) * area * dt;
    fired.area += area;
    out.released += (extra + own) * area * dt;
    out.air -= heat * area * dt;
    if let Some(met) = met {
        let j = met.share(t_ig) * area * dt;
        match out.booked.last_mut() {
            Some((c, sum)) if *c == met.cell => *sum += j,
            _ => out.booked.push((met.cell, j)),
        }
    }
    true
}

/// The resistance (m²·K/W) from a bare face of a solid voxel `me` (voxels
/// `s`, its bare faces `area_bare` m²) to its middle: the half-path at its
/// conductivity, as the faces between voxels conduct (§4.2). None for a
/// smeared voxel: plates or members thin beside it, heated through (EN
/// 1993-1-2's lumped section).
fn half_path(me: &Me, s: f64, area_bare: f64) -> Option<f64> {
    let depth = s.powi(3) / area_bare.max(1e-12);
    (me.fill >= 1.0 && me.k > 0.0).then(|| depth / (2.0 * f64::from(me.k)))
}

/// Of the half-path `r`, the part a face heating its voxel (`theta` K
/// over ambient) toward `seen` (K over ambient) has reached: the
/// semi-infinite solid's `√(π t/(kρc))`, read from the heat the voxel
/// holds, `(π/2) E/(kρc θ_s) = r π θ/θ_s`. A face cooling it, the whole.
fn reached(r: f64, theta: f64, seen: f64) -> f64 {
    if seen > theta {
        r * (std::f64::consts::PI * theta.max(0.0) / seen).min(1.0)
    } else {
        r
    }
}

/// The heat (J) voxel `p` takes over the tick through its bare faces
/// (`bare`: each way's area, m²), relaxed exactly toward the gas: its share
/// from the air and from flames booked into `out`. A burning fuel's face
/// that nets heat at its ignition temperature (its own flame's flux in)
/// is held there: what it nets gasifies the fuel (`fired`), Tewarson's
/// burning.
fn exchange(
    ctx: &Ctx,
    (p, me, laid): (IVec3, &Me, Laid),
    (bare, lit): (&[Option<f32>; 6], &[&Source]),
    (out, fired): (&mut Out, &mut Fired),
) -> f64 {
    let object = ctx.object;
    let s = object.voxel_m();
    let ts = f64::from(me.t_c) + KELVIN;
    let eps = ctx
        .rows
        .get(me.material)
        .map_or(0.0, |r| r.thermal.emissivity);
    let area_bare: f64 = bare.iter().flatten().map(|a| f64::from(*a)).sum();
    // (An insulating coat: its thickness over the bare faces.)
    let coat = laid.and_then(|(m, kg)| {
        let row = ctx.rows.get(m)?;
        let k = f64::from(row.thermal.conductivity.at(me.t_c));
        let d = f64::from(kg) / (f64::from(row.density) * area_bare).max(1e-12);
        (k > 0.0).then_some(d / k)
    });
    let half = half_path(me, f64::from(s), area_bare);
    let theta = f64::from(me.t_c - ctx.ambient_c);
    let t0 = f64::from(ctx.ambient_c) + KELVIN;
    let (mut h, mut target, mut flamed, mut direct) = (0.0, 0.0, 0.0, 0.0);
    // (With the engine's layer as the gas: each face's drive and the
    // layer's part of it, to book that share to the layer outside it.)
    let mut faces: [Option<([i32; 3], f64)>; 6] = [None; 6];
    for (d, area) in bare.iter().enumerate() {
        let Some(area) = area.map(f64::from) else {
            continue;
        };
        let mut placed = None;
        let gas = match ctx.surroundings {
            Some(sur) => {
                let (axis, sign) = DIRS.get(d).copied().unwrap_or((0, 1));
                let n = IVec3::AXES.get(axis).copied().unwrap_or(IVec3::ZERO) * sign;
                let centre = object.centre_of(p) + n.as_vec3() * (0.5 * s);
                let face = Face {
                    owner: ctx.owner,
                    voxel: p,
                    dir: d as u8,
                    at: ctx.pose.to_world(centre),
                    normal: ctx.pose.rot * n.as_vec3(),
                };
                match ctx.layer {
                    Some(view) => {
                        let (gas, cell) = view.gas_of(&face, lit);
                        placed = cell;
                        gas
                    }
                    None => sur.gas(&face),
                }
            }
            None => Gas {
                t_c: ctx.ambient_c,
                alpha: 4.0,
                t_rad_c: ctx.ambient_c,
                eps_rad: eps,
                extra_w_m2: 0.0,
            },
        };
        let (tg, tr) = (f64::from(gas.t_c) + KELVIN, f64::from(gas.t_rad_c) + KELVIN);
        let alpha = f64::from(gas.alpha.max(0.0));
        let eps_rad = f64::from(gas.eps_rad.max(0.0));
        let hr = eps_rad * SIGMA * (tr * tr + ts * ts) * (tr + ts);
        let flame = f64::from(fired.flamed.get(d).copied().unwrap_or(0.0)) * f64::from(eps);
        let extra = f64::from(gas.extra_w_m2) + flame;
        if ctx.fire.is_some() {
            let q = alpha * (tg - t0) + eps_rad * SIGMA * (tr.powi(4) - t0.powi(4)) + extra;
            fired.q = fired.q.max(q as f32);
        }
        if burn_face(
            ctx.dt,
            (alpha, eps_rad, tg, tr, extra),
            (area, placed),
            (out, fired),
        ) {
            continue;
        }
        let b = alpha + hr;
        if b.is_nan() || b <= 0.0 {
            direct += area * extra;
            continue;
        }
        let inner = half.map_or(0.0, |r| {
            reached(r, theta, (alpha * tg + hr * tr + extra) / b - t0)
        });
        let u = 1.0 / (1.0 / b + coat.unwrap_or(0.0) + inner);
        h += area * u;
        target += area * u * (alpha * tg + hr * tr + extra) / b;
        flamed += area * u * extra / b;
        if let (Some(met), Some(slot)) = (placed, faces.get_mut(d)) {
            *slot = Some((met.cell, area * u * met.share(ts) / b));
        }
    }
    let dt = f64::from(ctx.dt);
    let mut de = direct * dt;
    out.released += direct * dt;
    if h > 1e-9 {
        let t_star = target / h;
        let relaxed = me.cap * (t_star - ts) * (1.0 - (-h * dt / me.cap).exp());
        let drive = h * (t_star - ts);
        let from_flames = if drive.abs() > 1e-12 {
            relaxed * flamed / drive
        } else {
            0.0
        };
        de += relaxed;
        out.released += from_flames;
        out.air -= relaxed - from_flames;
        if drive.abs() > 1e-12 && relaxed.is_finite() {
            for (cell, d) in faces.into_iter().flatten() {
                let j = relaxed * d / drive;
                match out.booked.last_mut() {
                    Some((c, sum)) if *c == cell => *sum += j,
                    _ => out.booked.push((cell, j)),
                }
            }
        }
    }
    if de.is_finite() { de } else { 0.0 }
}
