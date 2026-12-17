//! The film step (contract §7.2): virtual pipes (O'Brien & Hodgins 1995;
//! Mei, Decaudin & Hu 2007) between the film cells of a still owner, each
//! cell the floor surface on top of a voxel with room above it, piped to
//! every cell of each side column whose room overlaps its own. Manning
//! friction, a weir at a step down, a fall into a drop past 2 m, never more
//! out than in, and sleep.

use glam::{IVec3, Quat, Vec3};
use voxphys_matter::{Film, Flows, MaterialId, Materials, Object, Wet};

use super::{Drop, is_liquid, object_centre};
use crate::barrier::Barriers;
use crate::{BodyId, Key, Owner, Physics};

/// The four side columns, in order: +x, −x, +y, −y.
const SIDES: [IVec3; 4] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y];
/// The most voxels a room is read up for its ceiling (more: open), and up
/// over a cell's floor for its pipes' openings (estimated).
const ROOM_MOST: i32 = 64;
const PIPE_MOST: i32 = 16;
/// A step down past this many voxels below the sill is a weir; past this
/// far (m) a fall, the outflow leaving as a drop (§7.2, estimated).
const WEIR_VOXELS: i32 = 2;
const FALL_M: f32 = 2.0;
/// The weir's discharge coefficient (a sharp-crested weir is 0.62).
const WEIR_CD: f64 = 0.6;
/// A cell sleeps when its outflows are under this (m/s of its depth) and
/// no surface beside it is higher by more than this (m) (estimated).
const STILL_M_S: f64 = 1e-5;
const HEAD_TOL: f64 = 1e-5;
const MOST_SUBSTEPS: u32 = 64;
/// The most pipes on a side (more are merged into the lowest).
const MOST_PIPES: usize = 4;
/// How far (voxels) a film under new matter looks for the water beside it.
const COVERED_MOST: i32 = 8;

/// A pipe from a cell to one in a side column: to that cell (its floor
/// voxel; none: a fall), its sill and opening's top (voxel z), and whether
/// it is a weir.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pipe {
    side: u8,
    k: u8,
    to: Option<[i32; 3]>,
    sill: i32,
    top: i32,
    weir: bool,
}

impl Pipe {
    /// Whether it steps down from `slot` into a cell lower than it.
    fn down(&self, slot: &Slot) -> bool {
        self.to.is_some_and(|t| t[2] < slot.key[2])
    }
}

/// A film cell's room (its ceiling, voxel z, past its floor's top) and
/// pipes: derived from the matter, made again where an edit touched it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Cell {
    ceil: i32,
    pipes: Vec<Pipe>,
    /// The most its floor voxel soaks (m³; nought: it does not).
    soak_m3: f64,
}

/// A film cell as drawn: its owner, its floor voxel, the middle of its
/// surface (the world), its depth, the liquid on top, whether it burns,
/// its temperature and its flow's velocity (the world).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilmView {
    pub owner: Owner,
    pub cell: IVec3,
    pub top: Vec3,
    pub depth_m: f32,
    pub material: MaterialId,
    pub lit: bool,
    pub temperature_c: f32,
    pub velocity: Vec3,
}

/// What a film lies on and between: an owner's matter, and, on the still
/// matter, the barriers.
type Floor<'a> = (&'a Object, Option<&'a Barriers>);

/// Whether voxel `q` of a floor is matter that is not liquid (`rows` the
/// liquid rows).
fn is_solid((object, walls): Floor<'_>, rows: [u64; 4], q: IVec3) -> bool {
    object.get(q).is_some_and(|v| !is_liquid(rows, v)) || walls.is_some_and(|w| w.holds(q))
}

/// The film cell on top of voxel `p` of `object` (the matter that is not
/// liquid, `rows` the liquid rows).
fn read_cell((object, walls): Floor<'_>, materials: &Materials, rows: [u64; 4], p: IVec3) -> Cell {
    let solid = |q: IVec3| is_solid((object, walls), rows, q);
    let za = p.z + 1;
    let mut ceil = za;
    while ceil < za + ROOM_MOST && !solid(IVec3::new(p.x, p.y, ceil)) {
        ceil += 1;
    }
    let deep = (FALL_M / object.voxel_m()).ceil() as i32 + 1;
    let (lo, hi) = (za - deep, ceil.min(za + PIPE_MOST));
    let mut pipes = Vec::new();
    for (side, d) in SIDES.iter().enumerate() {
        let q = p + *d;
        // (The gaps of the side column, lowest first: each its floor, or
        // none found within the fall, and its top.)
        let mut gaps: Vec<(Option<i32>, i32)> = Vec::new();
        let (mut start, mut seen_solid) = (None, false);
        for z in lo..hi {
            if solid(IVec3::new(q.x, q.y, z)) {
                if let Some(f) = start.take()
                    && z > za
                {
                    gaps.push((f, z));
                }
                seen_solid = true;
            } else if start.is_none() {
                start = Some(seen_solid.then_some(z));
            }
        }
        if let Some(f) = start {
            gaps.push((f, hi));
        }
        if gaps.len() > MOST_PIPES {
            gaps.truncate(MOST_PIPES);
        }
        for (k, (floor, top)) in gaps.into_iter().enumerate() {
            let sill = floor.map_or(za, |f| f.max(za));
            let fall = floor.is_none_or(|f| (za - f) as f32 * object.voxel_m() > FALL_M);
            let to = (!fall).then(|| floor.map(|f| [q.x, q.y, f - 1])).flatten();
            let weir = floor.is_some_and(|f| sill - f > WEIR_VOXELS);
            pipes.push(Pipe {
                side: side as u8,
                k: k as u8,
                to,
                sill,
                top: top.min(ceil),
                weir,
            });
        }
    }
    let soak_m3 = object
        .get(p)
        .and_then(|v| materials.get(v.material))
        .map_or(0.0, |m| {
            f64::from(m.soaks.max(0.0) * (1.0 - m.fill).max(0.0))
                * f64::from(object.voxel_m()).powi(3)
        });
    Cell {
        ceil,
        pipes,
        soak_m3,
    }
}

/// A film's liquids' heat capacity (J/K).
pub(crate) fn capacity(materials: &Materials, f: &Film) -> f64 {
    [f.lower, f.upper]
        .iter()
        .filter(|(r, _)| *r > 0)
        .map(|(r, v)| {
            let m = materials.get(MaterialId(r - 1));
            let (rho, c) = m.map_or((0.0, 0.0), |m| {
                (m.density_kg_m3, m.flows.map_or(0.0, |fl| fl.specific_heat))
            });
            v * f64::from(rho) * f64::from(c)
        })
        .sum()
}

pub(crate) fn flows(materials: &Materials, row: u8) -> Option<Flows> {
    row.checked_sub(1)
        .and_then(|r| materials.get(MaterialId(r)))
        .and_then(|m| m.flows)
}

pub(super) fn density(materials: &Materials, row: u8) -> f32 {
    row.checked_sub(1)
        .and_then(|r| materials.get(MaterialId(r)))
        .map_or(0.0, |m| m.density_kg_m3)
}

/// Adds `vol` (m³) of liquid `row` (+ 1) at `theta` (K over ambient) to
/// `f`, mixed by heat capacity, the denser below. A third liquid joins
/// the upper one: gives the volume so renamed (from, to).
pub(crate) fn add_parcel(
    materials: &Materials,
    f: &mut Film,
    (row, vol, theta): (u8, f64, f32),
) -> Option<(u8, u8, f64)> {
    if vol.is_nan() || vol <= 0.0 || row == 0 {
        return None;
    }
    let (c0, c1) = (capacity(materials, f), {
        let p = Film {
            lower: (row, vol),
            ..Film::default()
        };
        capacity(materials, &p)
    });
    if c0 + c1 > 0.0 {
        f.theta = ((c0 * f64::from(f.theta) + c1 * f64::from(theta)) / (c0 + c1)) as f32;
    } else {
        f.theta = theta;
    }
    let mut renamed = None;
    if f.lower.0 == row || f.lower.0 == 0 {
        f.lower = (row, f.lower.1 + vol);
    } else if f.upper.0 == row || f.upper.0 == 0 {
        f.upper = (row, f.upper.1 + vol);
    } else {
        renamed = Some((row, f.upper.0, vol));
        f.upper.1 += vol;
    }
    if f.upper.0 > 0 && density(materials, f.upper.0) > density(materials, f.lower.0) {
        std::mem::swap(&mut f.lower, &mut f.upper);
    }
    renamed
}

/// Takes `q` (m³) off the top of `f`: what was taken of each liquid.
pub(crate) fn take_top(f: &mut Film, q: f64) -> [(u8, f64); 2] {
    let up = q.min(f.upper.1).max(0.0);
    let low = (q - up).min(f.lower.1).max(0.0);
    f.upper.1 -= up;
    f.lower.1 -= low;
    let out = [(f.upper.0, up), (f.lower.0, low)];
    for l in [&mut f.upper, &mut f.lower] {
        if l.1 <= 0.0 {
            *l = (0, 0.0);
        }
    }
    if f.lower.0 == 0 && f.upper.0 > 0 {
        std::mem::swap(&mut f.lower, &mut f.upper);
    }
    out
}

pub(super) fn volume(f: &Film) -> f64 {
    f.lower.1 + f.upper.1
}

/// What leaves a cell's top: each liquid (row + 1) and its volume (m³).
type Parcel = [(u8, f64); 2];
/// A fall's outflow in a substep: its slot, side, flux (m³/s), what it
/// took and its temperature (K over ambient).
type Fall = (usize, u8, f64, Parcel, f32);

/// A cell in a tick: its floor voxel, floor surface and room (m, m³), its
/// film (and as it was read), its pipes (a range of the sheet's), whether
/// it flows this tick, what came in, the depth that stays, its Manning n
/// and kinematic viscosity, and what its floor soaks.
struct Slot {
    key: [i32; 3],
    z: f64,
    room: f64,
    film: Film,
    was: Film,
    pipes: (usize, usize),
    active: bool,
    inflow: f64,
    stop_m: f64,
    manning: f64,
    viscosity: f64,
    soak_m3: f64,
    blocked: bool,
}

/// One owner's tick: its slots, and their pipes, each pipe's slot at the
/// far end (none: a fall, or a cell not in the tick) and its outflow
/// (m³/s), all three flat, a range a slot.
#[derive(Default)]
struct Sheet {
    slots: Vec<Slot>,
    pipes: Vec<Pipe>,
    to: Vec<Option<usize>>,
    flux: Vec<f64>,
}

impl Sheet {
    fn pipes_of(&self, slot: &Slot) -> impl Iterator<Item = (&Pipe, Option<usize>, f64)> {
        let (a, b) = slot.pipes;
        let pipes = self.pipes.get(a..b).unwrap_or_default();
        let to = self.to.get(a..b).unwrap_or_default();
        let flux = self.flux.get(a..b).unwrap_or_default();
        pipes
            .iter()
            .zip(to.iter().copied())
            .zip(flux.iter().copied())
            .map(|((p, t), f)| (p, t, f))
    }
}

/// What one owner's tick reads: voxels `s` a side, gravity along its down
/// axis and its whole in its frame.
#[derive(Clone, Copy)]
struct Frame {
    s: f64,
    g_n: f64,
    g: Vec3,
}

impl<K: Key> Physics<K> {
    /// Lays `(row, vol, theta)` (theta K over ambient) on `owner`'s floor
    /// at or below voxel `p` (above it if `p` is matter): woken. With no
    /// floor below, it is off the world.
    pub(crate) fn film_add(
        &mut self,
        owner: Owner,
        p: IVec3,
        (row, vol, theta): (MaterialId, f64, f32),
    ) {
        let rows = self.liquid_rows();
        let walls = (owner == Owner::Still).then_some(&self.barriers);
        let Some(object) = self.object(owner) else {
            return;
        };
        let Some(floor) = floor_at((object, walls), rows, p) else {
            self.liquid.book(row).off_world += vol;
            return;
        };
        let Some(key) = self.key(owner) else { return };
        let Some((object, materials)) = self.core.object_mut_with_materials(key) else {
            return;
        };
        let mut f = object.layers().films.get(floor);
        let renamed = add_parcel(materials, &mut f, (row.0 + 1, vol, theta));
        object.layers_mut().films.set(floor, f);
        if let Some((from, to, v)) = renamed {
            self.liquid.book(MaterialId(from - 1)).poured -= v;
            self.liquid.book(MaterialId(to - 1)).poured += v;
        }
        self.liquid
            .awake
            .entry(owner)
            .or_default()
            .insert(floor.to_array());
        self.liquid.film_owners.insert(owner);
        self.load.films_changed(owner);
    }

    /// `owner`'s voxels `moved` changed: the film cells of their columns
    /// and those beside made again and woken, and the cells on the voxels
    /// under them, which may never have flowed.
    pub(crate) fn film_touched(&mut self, owner: Owner, moved: &[IVec3]) {
        if !self.liquid.film_owners.contains(&owner) {
            return;
        }
        let mut woken = Vec::new();
        for p in moved {
            for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                woken.push([p.x + dx, p.y + dy, p.z - 1]);
                if let Some(column) = self.liquid.cells.remove(&(owner, [p.x + dx, p.y + dy])) {
                    woken.extend(column.into_iter().map(|(z, _)| [p.x + dx, p.y + dy, z]));
                }
            }
        }
        let Some(object) = self.object(owner) else {
            return;
        };
        let wet: Vec<[i32; 3]> = woken
            .into_iter()
            .filter(|k| volume(&object.layers().films.get(IVec3::from_array(*k))) > 0.0)
            .collect();
        if !wet.is_empty() {
            self.liquid.awake.entry(owner).or_default().extend(wet);
        }
    }

    /// Each owner's film tick of `dt` (s). Gives the cells stepped.
    pub(crate) fn films_tick(&mut self, dt: f32) -> usize {
        self.films_shed_tilted();
        let owners: Vec<Owner> = self.liquid.awake.keys().copied().collect();
        owners
            .into_iter()
            .map(|o| self.film_owner_tick(o, dt))
            .sum()
    }

    /// Whether `owner` keeps the films on it: it stands still, or was told to.
    pub(crate) fn holds_films(&self, owner: Owner) -> bool {
        self.is_still(owner) || self.liquid.keepers.contains(&owner)
    }

    /// Makes moving body `id` keep what lands on it as films, as a static
    /// body does, or no longer. They ride with it, flow over it as its
    /// tilt allows, burn and warm it; tilted past 15° it sheds them as drops.
    /// A body told nothing lets liquid run off it: a hull, a car in the rain.
    pub fn set_keeps_films(&mut self, id: BodyId, on: bool) {
        let owner = Owner::Body(id);
        if on && self.body(id).is_some() {
            self.liquid.keepers.insert(owner);
        } else if self.liquid.keepers.remove(&owner) {
            self.film_shed(owner);
        }
    }

    /// Each keeper tilted past what a film lies on sheds them.
    fn films_shed_tilted(&mut self) {
        let wet: Vec<Owner> = self
            .liquid
            .keepers
            .intersection(&self.liquid.film_owners)
            .copied()
            .collect();
        for owner in wet {
            if self.awake(owner) && self.film_frame(owner).is_none() {
                self.film_shed(owner);
            }
        }
    }

    /// All `owner`'s films let go as drops where they lie, with its velocity.
    fn film_shed(&mut self, owner: Owner) {
        let Some(key) = self.key(owner) else { return };
        let Some(object) = self.core.object_mut(key) else {
            return;
        };
        let s = object.voxel_m();
        let mut cells: Vec<(IVec3, Film)> = Vec::new();
        for (brick, films) in object.layers().films.bricks() {
            for (i, f) in films.iter().enumerate().filter(|(_, f)| volume(f) > 0.0) {
                let (b, i) = (voxphys_matter::BRICK, i as i32);
                cells.push((
                    IVec3::new(brick.x * b + i % b, brick.y * b + i / b, brick.z),
                    *f,
                ));
            }
        }
        for (p, _) in &cells {
            object.layers_mut().films.set(*p, Film::default());
        }
        self.liquid.awake.remove(&owner);
        self.liquid.film_owners.remove(&owner);
        self.load.films_changed(owner);
        let ambient = self.air.ambient_c;
        for (p, f) in cells {
            let at = self.world_of(owner, object_centre(s, p + IVec3::Z));
            let velocity = self.velocity_of(owner, at);
            for (row, vol) in [f.lower, f.upper] {
                if row > 0 && vol > 0.0 {
                    let d = (MaterialId(row - 1), vol);
                    self.drop_new(Drop::new((at, velocity), d, ambient + f.theta));
                }
            }
        }
    }

    /// `owner`'s gravity in its frame: none if it is no still owner or is
    /// tilted past 15°.
    fn film_frame(&self, owner: Owner) -> Option<Frame> {
        if !self.holds_films(owner) {
            return None;
        }
        let (object, pose) = self.placed(owner)?;
        let g = pose.rot.inverse() * self.core.gravity();
        let tilt = g.angle_between(Vec3::NEG_Z);
        (g.length() > 0.0 && tilt <= 15f32.to_radians()).then_some(Frame {
            s: f64::from(object.voxel_m()),
            g_n: f64::from(-g.z),
            g,
        })
    }

    /// The sheet of a tick: the awake cells of `owner`, flowing, and the
    /// cells their pipes reach.
    fn film_sheet(&mut self, owner: Owner, awake: Vec<[i32; 3]>, frame: Frame) -> Sheet {
        let rows = self.liquid_rows();
        let Some(k) = self.key(owner) else {
            return Sheet::default();
        };
        let (scene, liquid, materials) =
            (self.core.scene(), &mut self.liquid, self.core.materials());
        let walls = (owner == Owner::Still).then_some(&self.barriers);
        let Some(object) = scene.object(k) else {
            return Sheet::default();
        };
        let mut index: crate::Map<[i32; 3], usize> = Default::default();
        index.reserve(awake.len() * 2);
        let mut sheet = Sheet::default();
        sheet.slots.reserve(awake.len() * 2);
        let mut queue: Vec<([i32; 3], bool)> = awake.into_iter().map(|k| (k, true)).collect();
        let mut at = 0;
        while let Some((key, active)) = queue.get(at).copied() {
            at += 1;
            let std::collections::hash_map::Entry::Vacant(slot_at) = index.entry(key) else {
                continue;
            };
            slot_at.insert(sheet.slots.len());
            let column = liquid.cells.entry((owner, [key[0], key[1]])).or_default();
            let found = match column.iter().position(|(z, _)| *z == key[2]) {
                Some(i) => i,
                None => {
                    let p = IVec3::from_array(key);
                    column.push((key[2], read_cell((object, walls), materials, rows, p)));
                    column.len() - 1
                }
            };
            let Some((_, cell)) = column.get(found) else {
                continue;
            };
            let film = object.layers().films.get(IVec3::from_array(key));
            let top = flows(materials, film.upper.0).or_else(|| flows(materials, film.lower.0));
            let (stop_m, manning, viscosity) = top.map_or((0.0, 0.0, 0.0), |f| {
                (
                    f64::from(f.film_m),
                    f64::from(f.manning),
                    f64::from(f.viscosity),
                )
            });
            let start = sheet.pipes.len();
            for p in &cell.pipes {
                sheet.pipes.push(*p);
                sheet.flux.push(match p.k {
                    0 => f64::from(film.out.get(usize::from(p.side)).copied().unwrap_or(0.0)),
                    k => f64::from(
                        liquid
                            .extra
                            .get(&(owner, key, p.side, k))
                            .copied()
                            .unwrap_or(0.0),
                    ),
                });
                if active && let Some(t) = p.to {
                    queue.push((t, false));
                }
            }
            sheet.slots.push(Slot {
                key,
                z: f64::from(key[2] + 1) * frame.s,
                room: f64::from(cell.ceil - key[2] - 1) * frame.s.powi(3),
                film,
                was: film,
                pipes: (start, sheet.pipes.len()),
                active,
                inflow: 0.0,
                stop_m,
                manning,
                viscosity,
                soak_m3: cell.soak_m3,
                blocked: liquid.blocked.get(&owner).is_some_and(|b| b.contains(&key)),
            });
        }
        sheet.to = sheet
            .pipes
            .iter()
            .map(|p| p.to.and_then(|k| index.get(&k).copied()))
            .collect();
        sheet
    }

    /// One owner's film tick: its awake cells flowed over the substeps the
    /// fastest wave allows, written back, and put to sleep or kept awake.
    fn film_owner_tick(&mut self, owner: Owner, dt: f32) -> usize {
        let awake: Vec<[i32; 3]> = self
            .liquid
            .awake
            .remove(&owner)
            .map(|a| a.into_iter().collect())
            .unwrap_or_default();
        let Some(frame) = self.film_frame(owner) else {
            return 0;
        };
        let mut sheet = self.film_sheet(owner, awake, frame);
        let n = substeps(&sheet, frame, f64::from(dt));
        let dts = f64::from(dt) / f64::from(n);
        let mut falls: Vec<Fall> = Vec::new();
        for _ in 0..n {
            outflows(&mut sheet, frame, dts);
            self.move_films(&mut sheet, dts, &mut falls);
        }
        self.soak(owner, &mut sheet.slots, f64::from(dt));
        let stepped = sheet.slots.iter().filter(|s| s.active).count();
        self.film_write(owner, sheet, frame, &falls);
        stepped
    }

    /// Each slot's outflows taken off it and put in the cells they reach
    /// (a fall's kept to leave as a drop): every removal first, from the
    /// substep's start, then every addition.
    fn move_films(&mut self, sheet: &mut Sheet, dts: f64, falls: &mut Vec<Fall>) {
        let mut moves: Vec<(usize, Parcel, f32)> = Vec::new();
        let Sheet {
            slots,
            pipes,
            to,
            flux,
        } = sheet;
        for (i, slot) in slots.iter_mut().enumerate().filter(|(_, s)| s.active) {
            let (a, b) = slot.pipes;
            let pipes = pipes.get(a..b).unwrap_or_default();
            let ends = to.get(a..b).unwrap_or_default();
            let fluxes = flux.get(a..b).unwrap_or_default();
            for ((pipe, end), f) in pipes.iter().zip(ends).zip(fluxes) {
                let q = f * dts;
                if q <= 0.0 {
                    continue;
                }
                let theta = slot.film.theta;
                let parcel = take_top(&mut slot.film, q);
                match end {
                    Some(b) => moves.push((*b, parcel, theta)),
                    None if pipe.to.is_none() => falls.push((i, pipe.side, q / dts, parcel, theta)),
                    None => {}
                }
            }
        }
        for (to, parcel, theta) in moves {
            let Some(b) = slots.get_mut(to) else { continue };
            for (row, vol) in parcel.into_iter().filter(|(r, v)| *r > 0 && *v > 0.0) {
                b.inflow += vol;
                if let Some((from, to, v)) =
                    add_parcel(self.core.materials(), &mut b.film, (row, vol, theta))
                {
                    self.liquid.book(MaterialId(from - 1)).poured -= v;
                    self.liquid.book(MaterialId(to - 1)).poured += v;
                }
            }
        }
    }

    /// The tick's slots written back to `owner`'s films (those changed):
    /// their volumes, outflows (the first pipe a side in the film, the rest
    /// beside), the awake for the next tick, and the falls let go as drops.
    fn film_write(&mut self, owner: Owner, sheet: Sheet, frame: Frame, falls: &[Fall]) {
        let s = frame.s;
        let area = s * s;
        let slots = &sheet.slots;
        let mut awake = vec![false; slots.len()];
        let mut roomless = Vec::new();
        let heads: Vec<f64> = slots.iter().map(|x| x.z + volume(&x.film) / area).collect();
        for (i, slot) in slots.iter().enumerate() {
            let vol = volume(&slot.film);
            let mut stirred = slot.inflow > STILL_M_S * area * 1e-2;
            let h_a = heads.get(i).copied().unwrap_or(0.0);
            for (pipe, to, f) in sheet.pipes_of(slot) {
                stirred |= f > STILL_M_S * area;
                let Some((j, b)) = to.and_then(|j| slots.get(j).map(|b| (j, b))) else {
                    continue;
                };
                let h_b = heads.get(j).copied().unwrap_or(0.0);
                let sill = f64::from(pipe.sill) * s;
                let a_up = h_a - slot.stop_m - slot.z > 0.0 && h_a - h_b.max(sill) > HEAD_TOL;
                let b_up = h_b - b.stop_m - b.z > 0.0 && h_b - h_a.max(sill) > HEAD_TOL;
                stirred |= a_up;
                if b_up && let Some(w) = awake.get_mut(j) {
                    *w = true;
                }
            }
            if vol > 0.0 && slot.room <= 0.0 {
                roomless.push(slot.key);
            }
            if vol > 0.0
                && stirred
                && let Some(w) = awake.get_mut(i)
            {
                *w = true;
            }
        }
        let Some(key) = self.key(owner) else { return };
        let Some(object) = self.core.object_mut(key) else {
            return;
        };
        let (mut woken, mut weighed) = (Vec::new(), false);
        for (slot, still) in slots.iter().zip(awake.iter().map(|a| !a)) {
            let mut film = slot.film;
            film.out = [0.0; 4];
            for (pipe, _, f) in sheet.pipes_of(slot) {
                let f = if still { 0.0 } else { f as f32 };
                if pipe.k == 0 {
                    if let Some(o) = film.out.get_mut(usize::from(pipe.side)) {
                        *o = f;
                    }
                } else if f > 0.0 {
                    self.liquid
                        .extra
                        .insert((owner, slot.key, pipe.side, pipe.k), f);
                } else {
                    self.liquid
                        .extra
                        .remove(&(owner, slot.key, pipe.side, pipe.k));
                }
            }
            if volume(&film) <= 0.0 {
                film = Film::default();
            }
            if film != slot.was {
                object
                    .layers_mut()
                    .films
                    .set(IVec3::from_array(slot.key), film);
                weighed |= volume(&film) != volume(&slot.was);
            }
            if !still {
                woken.push(slot.key);
            }
        }
        let voxel_m = object.voxel_m();
        if weighed {
            self.load.films_changed(owner);
        }
        if !woken.is_empty() {
            woken.sort_unstable();
            let woken: std::collections::BTreeSet<[i32; 3]> = woken.into_iter().collect();
            match self.liquid.awake.entry(owner) {
                std::collections::btree_map::Entry::Vacant(e) => {
                    e.insert(woken);
                }
                std::collections::btree_map::Entry::Occupied(mut e) => e.get_mut().extend(woken),
            }
        }
        for k in roomless {
            self.film_lift(owner, IVec3::from_array(k));
        }
        self.film_falls(owner, slots, falls, voxel_m);
    }

    /// The film on a floor with no room left (matter laid on it) moved to
    /// the water it was part of (`film_beside`), or else lifted to the top
    /// of what covers it. It leaves its flame behind.
    fn film_lift(&mut self, owner: Owner, p: IVec3) {
        let rows = self.liquid_rows();
        let Some(key) = self.key(owner) else { return };
        let walls = (owner == Owner::Still).then_some(&self.barriers);
        let Some(object) = self.core.object_mut(key) else {
            return;
        };
        let f = object.layers().films.get(p);
        object.layers_mut().films.set(p, Film::default());
        let to = film_beside((object, walls), rows, p).map_or(p + IVec3::Z, |q| q + IVec3::Z);
        for (row, vol) in [f.lower, f.upper] {
            if row > 0 && vol > 0.0 {
                self.film_add(owner, to, (MaterialId(row - 1), vol, f.theta));
            }
        }
    }

    /// Each fall's outflow let go as a drop at its cell's edge, with the
    /// flow's speed out of it.
    fn film_falls(&mut self, owner: Owner, slots: &[Slot], falls: &[Fall], s: f32) {
        let ambient = self.air.ambient_c;
        let mut summed: std::collections::BTreeMap<(usize, u8, u8), (f64, f64, f32)> =
            Default::default();
        for (i, side, f, parcel, theta) in falls {
            for (row, vol) in parcel.iter().filter(|(r, v)| *r > 0 && *v > 0.0) {
                let e = summed
                    .entry((*i, *side, *row))
                    .or_insert((0.0, 0.0, *theta));
                e.0 += vol;
                e.1 = e.1.max(*f);
            }
        }
        for ((i, side, row), (vol, f, theta)) in summed {
            let Some(slot) = slots.get(i) else { continue };
            let d = SIDES.get(usize::from(side)).copied().unwrap_or(IVec3::X);
            let p = IVec3::from_array(slot.key) + IVec3::Z;
            let local = object_centre(s, p) + d.as_vec3() * 0.5 * s - Vec3::Z * 0.4 * s;
            let at = self.world_of(owner, local);
            let h = (volume(&slot.film) / f64::from(s * s)).max(1e-3);
            let speed = (f / (f64::from(s) * h)) as f32;
            let rot = self.placed(owner).map_or(Quat::IDENTITY, |(_, p)| p.rot);
            let velocity = self.velocity_of(owner, at) + rot * d.as_vec3() * speed.min(20.0);
            self.drop_new(Drop::new(
                (at, velocity),
                (MaterialId(row - 1), vol),
                ambient + theta,
            ));
        }
    }

    /// Porous floors soak their films in at up to 1 mm/s (estimated), until
    /// the voxel holds `soaks (1 − fill) s³`.
    fn soak(&mut self, owner: Owner, slots: &mut [Slot], dt: f64) {
        let Some(key) = self.key(owner) else { return };
        let Some((object, materials)) = self.core.object_mut_with_materials(key) else {
            return;
        };
        let s = f64::from(object.voxel_m());
        let mut warm = Vec::new();
        for slot in slots
            .iter_mut()
            .filter(|x| x.soak_m3 > 0.0 && volume(&x.film) > 0.0)
        {
            let p = IVec3::from_array(slot.key);
            let wet = object.layers().wet.get(p);
            let row = slot.film.lower.0;
            let held = f64::from(wet.m3);
            let q = (1e-3 * s * s * dt)
                .min(slot.soak_m3 - held)
                .min(slot.film.lower.1);
            if q > 0.0 && (wet.row == 0 || wet.row == row) {
                let before = capacity(materials, &slot.film);
                slot.film.lower.1 -= q;
                let after = capacity(materials, &slot.film);
                if slot.film.lower.1 <= 0.0 {
                    take_top(&mut slot.film, 0.0);
                }
                object.layers_mut().wet.set(
                    p,
                    Wet {
                        row,
                        m3: (held + q) as f32,
                    },
                );
                if let Some(r) = row.checked_sub(1) {
                    self.liquid.books.entry(r).or_default().soaked += q;
                }
                if slot.film.theta != 0.0 {
                    warm.push((p, (before - after) * f64::from(slot.film.theta)));
                }
            }
        }
        // (What soaks in takes its heat into the floor; a floor with no
        // heat of its own lets it go.)
        for (p, joules) in warm {
            if !self.heat_gain(owner, p, joules) {
                self.heat.ledger_mut().gone += joules;
            }
        }
    }

    /// Takes up to `m3` (m³) off the top of the film on `owner`'s voxel
    /// `floor` (a pump, a drain, a bucket), out of the books as it came in:
    /// each liquid taken and its volume. The cell and those beside it wake.
    pub fn take_film(&mut self, owner: Owner, floor: IVec3, m3: f64) -> Vec<(MaterialId, f64)> {
        let Some(object) = self.key(owner).and_then(|k| self.core.object_mut(k)) else {
            return Vec::new();
        };
        let mut f = object.layers().films.get(floor);
        if m3.is_nan() || m3 <= 0.0 || volume(&f) <= 0.0 {
            return Vec::new();
        }
        let taken = take_top(&mut f, m3);
        let lit = f.lit && volume(&f) > 0.0;
        let f = if volume(&f) > 0.0 {
            Film { lit, ..f }
        } else {
            Film::default()
        };
        object.layers_mut().films.set(floor, f);
        let mut out = Vec::new();
        for (row, vol) in taken.into_iter().filter(|(r, v)| *r > 0 && *v > 0.0) {
            let row = MaterialId(row - 1);
            self.liquid.book(row).poured -= vol;
            out.push((row, vol));
        }
        let awake = self.liquid.awake.entry(owner).or_default();
        awake.insert(floor.to_array());
        awake.extend(SIDES.iter().map(|d| (floor + *d).to_array()));
        self.load.films_changed(owner);
        out
    }

    /// Every film cell of `owner` (the still matter or a static body), in
    /// sorted order.
    pub fn films(&self, owner: Owner) -> Vec<FilmView> {
        let Some((object, pose)) = self.placed(owner) else {
            return Vec::new();
        };
        let s = object.voxel_m();
        let ambient = self.air.ambient_c;
        let mut out = Vec::new();
        for (key, b) in object.layers().films.bricks() {
            for (i, f) in b.iter().enumerate().filter(|(_, f)| volume(f) > 0.0) {
                let i = i as i32;
                let p = IVec3::new(key.x * 8 + i % 8, key.y * 8 + i / 8, key.z);
                let depth = (volume(f) / f64::from(s * s)) as f32;
                let top = pose.to_world(Vec3::new(
                    (p.x as f32 + 0.5) * s,
                    (p.y as f32 + 0.5) * s,
                    (p.z + 1) as f32 * s + depth,
                ));
                let h = depth.max(1e-6) * s;
                let u = Vec3::new(
                    f.out.first().copied().unwrap_or(0.0) - f.out.get(1).copied().unwrap_or(0.0),
                    f.out.get(2).copied().unwrap_or(0.0) - f.out.get(3).copied().unwrap_or(0.0),
                    0.0,
                ) / h;
                let row = if f.upper.0 > 0 { f.upper.0 } else { f.lower.0 };
                out.push(FilmView {
                    owner,
                    cell: p,
                    top,
                    depth_m: depth,
                    material: MaterialId(row.saturating_sub(1)),
                    lit: f.lit,
                    temperature_c: ambient + f.theta,
                    velocity: pose.rot * u,
                });
            }
        }
        out
    }

    /// The film cell under `point` (the world) of `owner`, if it holds
    /// liquid there: its surface (the owner's z, m), its liquid's density
    /// and its flow's velocity (the world).
    pub(crate) fn film_under(&self, owner: Owner, point: Vec3) -> Option<(f32, f32, Vec3)> {
        let (object, pose) = self.placed(owner)?;
        let rows = self.liquid.rows?;
        let local = pose.to_local(point);
        let p = object.voxel_at(local);
        let floor = floor_below(object, rows, p, 2 * PIPE_MOST)?;
        let f = object.layers().films.get(floor);
        let s = object.voxel_m();
        let vol = volume(&f);
        if vol <= 0.0 {
            return None;
        }
        let eta = (floor.z + 1) as f32 * s + (vol / f64::from(s * s)) as f32;
        let row = if f.upper.0 > 0 && local.z > eta - (f.upper.1 / f64::from(s * s)) as f32 {
            f.upper.0
        } else {
            f.lower.0
        };
        let h = (vol / f64::from(s * s)) as f32 * s;
        let u = Vec3::new(
            f.out.first().copied().unwrap_or(0.0) - f.out.get(1).copied().unwrap_or(0.0),
            f.out.get(2).copied().unwrap_or(0.0) - f.out.get(3).copied().unwrap_or(0.0),
            0.0,
        ) / h.max(1e-6);
        (local.z < eta).then(|| {
            (
                eta - local.z,
                density(self.core.materials(), row),
                pose.rot * u,
            )
        })
    }
}

/// The nearest wet film cell with room, on the level of the cell on `p`,
/// reached across the cells with no room about it within `COVERED_MOST`
/// voxels: where the liquid matter was laid on goes.
fn film_beside((object, walls): Floor<'_>, rows: [u64; 4], p: IVec3) -> Option<IVec3> {
    let open = |q: IVec3| !is_solid((object, walls), rows, q + IVec3::Z);
    let mut seen = crate::Set::default();
    let mut queue = std::collections::VecDeque::from([p]);
    while let Some(q) = queue.pop_front() {
        for d in SIDES {
            let n = q + d;
            if (n - p).abs().max_element() > COVERED_MOST || !seen.insert(n.to_array()) {
                continue;
            }
            if !open(n) {
                queue.push_back(n);
            } else if volume(&object.layers().films.get(n)) > 0.0 {
                return Some(n);
            }
        }
    }
    None
}

/// The floor voxel at or below `p` (above it, if `p` is matter): none
/// within the object.
fn floor_at((object, walls): Floor<'_>, rows: [u64; 4], p: IVec3) -> Option<IVec3> {
    let solid = |q: IVec3| is_solid((object, walls), rows, q);
    if solid(p) {
        let mut q = p;
        while solid(q + IVec3::Z) {
            q += IVec3::Z;
        }
        return Some(q);
    }
    let low = object
        .brick_bounds()
        .map_or(p.z, |(lo, _)| lo.z * voxphys_matter::BRICK);
    floor_below(object, rows, p, p.z - low + 1)
}

/// The first matter not liquid below `p` (empty), within `most` voxels.
pub(super) fn floor_below_of(
    object: &Object,
    rows: [u64; 4],
    p: IVec3,
    most: i32,
) -> Option<IVec3> {
    floor_below(object, rows, p, most)
}

fn floor_below(object: &Object, rows: [u64; 4], p: IVec3, most: i32) -> Option<IVec3> {
    let solid = |q: IVec3| object.get(q).is_some_and(|v| !is_liquid(rows, v));
    (1..=most).map(|d| p - IVec3::Z * d).find(|q| solid(*q))
}

/// The substeps the tick needs for the fastest wave or flow to cross half
/// a cell in one (`n = ceil(Δt max(√(g h) + |u|) / (0.5 s))`).
fn substeps(sheet: &Sheet, frame: Frame, dt: f64) -> u32 {
    let area = frame.s * frame.s;
    let fastest = sheet
        .slots
        .iter()
        .filter(|x| x.active)
        .map(|x| {
            let h = volume(&x.film) / area;
            let most = sheet.pipes_of(x).fold(0.0f64, |m, (_, _, f)| m.max(f));
            let u = most / (frame.s * h.max(1e-6));
            (frame.g_n.max(0.0) * h).sqrt() + u.min(100.0)
        })
        .fold(0.0, f64::max);
    ((dt * fastest / (0.5 * frame.s)).ceil() as u32).clamp(1, MOST_SUBSTEPS)
}

/// Each active slot's outflows for a substep `dts`: accelerated by the
/// head (and gravity along a tilted floor), Manning's friction and the
/// laminar `3ν u / h²` (a thin film's, which brings it to rest), a weir's
/// or fall's by the weir law; the bottom `film_m` held back but at the lip
/// of a step down, a full cell taking none, and scaled so no more leaves
/// than is there.
fn outflows(sheet: &mut Sheet, frame: Frame, dts: f64) {
    let area = frame.s * frame.s;
    let heads: Vec<(f64, bool)> = sheet
        .slots
        .iter()
        .map(|x| {
            (
                x.z + volume(&x.film) / area,
                x.blocked || volume(&x.film) >= x.room,
            )
        })
        .collect();
    let g = frame.g_n;
    let Sheet {
        slots,
        pipes,
        to,
        flux,
    } = sheet;
    for (i, slot) in slots.iter().enumerate().filter(|(_, s)| s.active) {
        let (eta_a, _) = heads.get(i).copied().unwrap_or_default();
        let vol = volume(&slot.film);
        let (a, b) = slot.pipes;
        let (Some(pipes), Some(ends), Some(fluxes)) =
            (pipes.get(a..b), to.get(a..b), flux.get_mut(a..b))
        else {
            continue;
        };
        for ((pipe, end), f) in pipes.iter().zip(ends).zip(fluxes.iter_mut()) {
            let sill = f64::from(pipe.sill) * frame.s;
            let top = f64::from(pipe.top) * frame.s;
            // (No film holds at the lip of a step down.)
            let held = if pipe.down(slot) { 0.0 } else { slot.stop_m };
            let h_up = (eta_a - sill.max(slot.z + held)).max(0.0).min(top - sill);
            let target = end.and_then(|b| heads.get(b).copied());
            if h_up <= 1e-9
                || target.is_some_and(|t| t.1)
                || (pipe.to.is_some() && target.is_none())
            {
                *f = 0.0;
                continue;
            }
            if pipe.weir || pipe.to.is_none() {
                *f = 2.0 / 3.0 * WEIR_CD * frame.s * (2.0 * g).max(0.0).sqrt() * h_up.powf(1.5);
                continue;
            }
            let eta_b = target.map_or(f64::NEG_INFINITY, |t| t.0);
            let d = SIDES
                .get(usize::from(pipe.side))
                .copied()
                .unwrap_or(IVec3::X)
                .as_vec3();
            let along = f64::from(frame.g.dot(d)) * frame.s;
            let mut next = (*f + dts * h_up * (g * (eta_a - eta_b.max(sill)) + along)).max(0.0);
            let u = next / (frame.s * h_up);
            let manning = g * slot.manning * slot.manning * u.abs() / h_up.powf(4.0 / 3.0);
            let laminar = 3.0 * slot.viscosity / (h_up * h_up);
            next /= 1.0 + dts * (manning + laminar);
            *f = next;
        }
        let out: f64 = fluxes.iter().sum::<f64>() * dts;
        let lip = pipes.iter().any(|p| p.down(slot));
        let avail = if lip {
            vol
        } else {
            (vol - slot.stop_m * area).max(0.0)
        };
        if out > avail && out > 0.0 {
            let k = avail / out;
            fluxes.iter_mut().for_each(|f| *f *= k);
        }
    }
}
