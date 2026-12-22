//! An object: a voxel model in its own frame, stored as sparse 8³ bricks
//! (only where there is matter). Voxel `p` fills `[p, p + 1) · voxel_m` of
//! the object's frame.

use glam::{DMat3, DVec3, IVec2, IVec3, Mat3, Vec3};
use rayon::prelude::*;

use crate::matter::{
    Map,
    material::{Material, Materials, Voxel},
};

/// A brick's side, in voxels.
pub const BRICK: i32 = 8;
const CELLS: usize = (BRICK * BRICK * BRICK) as usize;

/// A brick: one voxel throughout (most of a wall's, a bank's), or each of
/// its cells (0 empty) and how many are filled.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) enum Brick {
    Full(u16),
    Cells(Box<Cells>),
}

#[derive(Clone)]
pub(crate) struct Cells {
    cells: [u16; CELLS],
    filled: u16,
}

impl serde::Serialize for Cells {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize(self.cells.as_slice(), serializer)
    }
}

impl<'de> serde::Deserialize<'de> for Cells {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let cells: [u16; CELLS] = <Vec<u16> as serde::Deserialize>::deserialize(deserializer)?
            .try_into()
            .map_err(|_| serde::de::Error::custom("invalid voxel brick length"))?;
        let filled = cells.iter().filter(|&&v| v != 0).count() as u16;
        Ok(Self { cells, filled })
    }
}

impl Brick {
    pub(crate) fn cell(&self, i: usize) -> u16 {
        match self {
            Brick::Full(bits) => *bits,
            Brick::Cells(c) => c.cells.get(i).copied().unwrap_or(0),
        }
    }

    /// How many of its cells are filled.
    pub(crate) fn filled(&self) -> usize {
        match self {
            Brick::Full(_) => CELLS,
            Brick::Cells(c) => usize::from(c.filled),
        }
    }

    /// Its cells, to edit (one voxel throughout made each of its cells).
    fn cells(&mut self) -> Option<&mut Cells> {
        if let Brick::Full(bits) = *self {
            *self = Brick::Cells(Box::new(Cells {
                cells: [bits; CELLS],
                filled: CELLS as u16,
            }));
        }
        match self {
            Brick::Cells(c) => Some(c),
            Brick::Full(_) => None,
        }
    }

    /// Kept as one voxel throughout if it is.
    fn settle(cells: Box<Cells>) -> Brick {
        match cells.cells.split_first() {
            Some((first, rest))
                if usize::from(cells.filled) == CELLS && rest.iter().all(|c| c == first) =>
            {
                Brick::Full(*first)
            }
            _ => Brick::Cells(cells),
        }
    }
}

/// A brick's voxels, read cell by cell (`Object::brick_reader`).
#[derive(Clone, Copy)]
pub struct BrickRead<'a>(&'a Brick);

impl BrickRead<'_> {
    /// The voxel at cell `i` (x fastest, then y, then z).
    pub fn get(&self, i: usize) -> Option<Voxel> {
        Voxel::unpack(self.0.cell(i))
    }

    /// The voxel it is throughout, if it is one throughout.
    pub fn uniform(&self) -> Option<Voxel> {
        match self.0 {
            Brick::Full(bits) => Voxel::unpack(*bits),
            Brick::Cells(_) => None,
        }
    }
}

/// Which brick `p` is in, and its cell there.
fn split(p: IVec3) -> (IVec3, usize) {
    let brick = p.div_euclid(IVec3::splat(BRICK));
    let l = p.rem_euclid(IVec3::splat(BRICK));
    (brick, (l.x + l.y * BRICK + l.z * BRICK * BRICK) as usize)
}

/// A voxel model in its own frame.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Object {
    voxel_m: f32,
    bricks: Map<IVec3, Brick>,
    count: usize,
    /// The bricks' box (brick coordinates, the upper one past the last).
    brick_box: Option<(IVec3, IVec3)>,
    /// The voxels changed since they were last taken (`take_edits`).
    edits: Vec<IVec3>,
    /// Its voxels as they are, among every object's (`stamp`); and where
    /// they are, whatever they are of (`form`).
    #[serde(deserialize_with = "load_stamp")]
    stamp: u64,
    #[serde(deserialize_with = "load_stamp")]
    form: u64,
    /// What its voxels were before they changed since a stamp of its own,
    /// once asked to keep it (`Object::log_from_now`): what its weighing
    /// is taken again by (`Object::since`).
    log: Option<Log>,
    /// What coats its voxels (`coat`), and the voxels whose coats changed
    /// since they were last taken.
    pub(crate) coats: crate::matter::coat::Coats,
    pub(crate) coat_edits: Vec<IVec3>,
    pub(crate) coat_stamp: u64,
    /// Its per-voxel state (`layer`), and the voxels knocked out since
    /// they were last taken, with what their layers held.
    pub(crate) layers: crate::matter::layer::Layers,
    pub(crate) dropped: Vec<crate::matter::layer::Dropped>,
    /// The voxels made another row while hot, each with what it was.
    pub(crate) rerowed: Vec<(IVec3, Voxel)>,
    /// The rows whose voxels set are kept with what they were (`watch`),
    /// and those voxels (`take_arrived`).
    pub(crate) watch: [u64; 4],
    pub(crate) arrived: Vec<(IVec3, Option<Voxel>)>,
}

/// The voxels an object changed since its stamp `from`, each with what it
/// was (packed), in the order changed: a voxel changed twice is in it
/// twice.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Log {
    from: u64,
    changed: Vec<(IVec3, u16)>,
}

/// The next object's voxels' stamp.
static STAMPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

// Keep clone identities and the links to edit logs and body weighings.
// Never hand out a loaded identity again, even in a fresh process.
fn load_stamp<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    let stamp = <u64 as serde::Deserialize>::deserialize(deserializer)?;
    if stamp > u64::MAX / 2 {
        return Err(serde::de::Error::custom("object stamp out of range"));
    }
    STAMPS.fetch_max(stamp + 1, std::sync::atomic::Ordering::Relaxed);
    Ok(stamp)
}

fn next_stamp() -> u64 {
    STAMPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// An object's mass, where its middle is (its frame, m) and its rotational
/// inertia about that middle (kg·m², its frame's axes).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MassProperties {
    pub kg: f32,
    pub centre: Vec3,
    pub inertia: Mat3,
}

impl MassProperties {
    /// The two of them as one rigid thing (in one frame): their masses
    /// summed, about their common middle (each inertia moved there by the
    /// parallel axis theorem).
    pub fn with(self, other: MassProperties) -> Self {
        let kg = self.kg + other.kg;
        if kg <= 0.0 {
            return self;
        }
        let centre = (self.centre * self.kg + other.centre * other.kg) / kg;
        let moved = |m: &MassProperties| {
            let r = m.centre - centre;
            m.inertia + (Mat3::from_diagonal(Vec3::splat(r.dot(r))) - outer(r, r)) * m.kg
        };
        Self {
            kg,
            centre,
            inertia: moved(&self) + moved(&other),
        }
    }
}

impl Object {
    /// An empty object of voxels `voxel_m` (m) on a side.
    pub fn new(voxel_m: f32) -> Self {
        let (bricks, edits, stamp) = (Map::default(), Vec::new(), next_stamp());
        Self {
            voxel_m,
            bricks,
            count: 0,
            brick_box: None,
            edits,
            stamp,
            form: next_stamp(),
            log: None,
            coats: Default::default(),
            coat_edits: Vec::new(),
            coat_stamp: 0,
            layers: Default::default(),
            dropped: Vec::new(),
            rerowed: Vec::new(),
            watch: [0; 4],
            arrived: Vec::new(),
        }
    }

    /// An object of voxels `voxel_m` (m) on a side, built column by column
    /// over the columns from `lo` to (not) `hi`: `column` puts each one's
    /// runs (from, to (not), and their voxel) into the list it is given.
    /// Laid straight into its bricks, no edits made: each column of bricks
    /// on its own, all of them at once, and kept in their order (a map's
    /// still matter, 6 million columns, took a second on one core).
    pub fn from_columns(
        voxel_m: f32,
        (lo, hi): (IVec2, IVec2),
        column: impl Fn(i32, i32, &mut Vec<(i32, i32, Voxel)>) + Sync,
    ) -> Self {
        Self::from_brick_columns(voxel_m, (lo, hi), |_| None, column)
    }

    /// As `from_columns`, with a fast path `uniform(brick_xy)` for 8x8 brick
    /// columns wholly inside `(lo, hi)` whose vertical runs are identical
    /// across all 64 columns and brick-aligned (each emitted directly as
    /// `Brick::Full` without per-voxel loops or `Box<Cells>` allocations).
    pub fn from_brick_columns(
        voxel_m: f32,
        (lo, hi): (IVec2, IVec2),
        uniform: impl Fn(IVec2) -> Option<(i32, i32, Voxel)> + Sync,
        column: impl Fn(i32, i32, &mut Vec<(i32, i32, Voxel)>) + Sync,
    ) -> Self {
        let mut o = Self::new(voxel_m);
        if hi.x <= lo.x || hi.y <= lo.y {
            return o;
        }
        let (b0, b1) = (
            lo.div_euclid(IVec2::splat(BRICK)),
            (hi - 1).div_euclid(IVec2::splat(BRICK)),
        );
        let keys: Vec<IVec2> = (b0.y..=b1.y)
            .flat_map(|by| (b0.x..=b1.x).map(move |bx| IVec2::new(bx, by)))
            .collect();
        let stacks: Vec<_> = keys
            .par_iter()
            .map_init(
                || {
                    (
                        Vec::<(i32, i32, Voxel)>::new(),
                        Vec::<(i32, Box<Cells>)>::new(),
                    )
                },
                |(runs, stack), &b| {
                    let x_start = b.x * BRICK;
                    let y_start = b.y * BRICK;
                    let whole = x_start >= lo.x
                        && y_start >= lo.y
                        && x_start + BRICK <= hi.x
                        && y_start + BRICK <= hi.y;
                    if whole && let Some((bz0, bz1, voxel)) = uniform(b) {
                        let bits = voxel.pack();
                        let settled: Vec<(i32, Brick)> =
                            (bz0..bz1).map(|bz| (bz, Brick::Full(bits))).collect();
                        let count = settled.len() * CELLS;
                        return (b, settled, count);
                    }
                    stack.clear();
                    let mut count = 0;
                    for ly in 0..BRICK {
                        let y = y_start + ly;
                        if y < lo.y || y >= hi.y {
                            continue;
                        }
                        for lx in 0..BRICK {
                            let x = x_start + lx;
                            if x < lo.x || x >= hi.x {
                                continue;
                            }
                            runs.clear();
                            column(x, y, runs);
                            let xy = (lx + ly * BRICK) as usize;
                            for &(z0, z1, voxel) in runs.iter() {
                                if z0 >= z1 {
                                    continue;
                                }
                                let bits = voxel.pack();
                                let mut z = z0;
                                while z < z1 {
                                    let bz = z.div_euclid(BRICK);
                                    let lz0 = z - bz * BRICK;
                                    let lz1 = (z1 - bz * BRICK).min(BRICK);
                                    let slot = match stack.iter().position(|(k, _)| *k == bz) {
                                        Some(i) => i,
                                        None => {
                                            stack.push((
                                                bz,
                                                Box::new(Cells {
                                                    cells: [0; CELLS],
                                                    filled: 0,
                                                }),
                                            ));
                                            stack.len() - 1
                                        }
                                    };
                                    if let Some((_, c)) = stack.get_mut(slot) {
                                        for lz in lz0..lz1 {
                                            let i = xy + (lz * BRICK * BRICK) as usize;
                                            if let Some(cell) = c.cells.get_mut(i) {
                                                if *cell == 0 {
                                                    c.filled += 1;
                                                    count += 1;
                                                }
                                                *cell = bits;
                                            }
                                        }
                                    }
                                    z += lz1 - lz0;
                                }
                            }
                        }
                    }
                    stack.sort_unstable_by_key(|(bz, _)| *bz);
                    let settled: Vec<(i32, Brick)> = stack
                        .drain(..)
                        .map(|(bz, c)| (bz, Brick::settle(c)))
                        .collect();
                    (b, settled, count)
                },
            )
            .collect();
        let total_bricks: usize = stacks.iter().map(|(_, s, _)| s.len()).sum();
        o.bricks.reserve(total_bricks);
        for (b, stack, count) in stacks {
            o.count += count;
            for (bz, brick) in stack {
                let key = b.extend(bz);
                o.bricks.insert(key, brick);
                o.brick_box = Some(match o.brick_box {
                    Some((lo, hi)) => (lo.min(key), hi.max(key + IVec3::ONE)),
                    None => (key, key + IVec3::ONE),
                });
            }
        }
        o
    }

    /// A voxel's side (m).
    pub fn voxel_m(&self) -> f32 {
        self.voxel_m
    }

    /// How many voxels it holds.
    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The voxel at `p`.
    pub fn get(&self, p: IVec3) -> Option<Voxel> {
        let (brick, cell) = split(p);
        self.bricks
            .get(&brick)
            .and_then(|b| Voxel::unpack(b.cell(cell)))
    }

    /// The brick `key` (brick coordinates), if it holds anything.
    pub(crate) fn brick_at(&self, key: IVec3) -> Option<&Brick> {
        self.bricks.get(&key)
    }

    /// How many bricks hold anything.
    pub fn bricks_len(&self) -> usize {
        self.bricks.len()
    }

    /// The bricks that hold anything (brick coordinates), in no order.
    pub fn brick_keys(&self) -> impl Iterator<Item = IVec3> + '_ {
        self.bricks.keys().copied()
    }

    /// Whether the brick `brick` (brick coordinates) holds anything.
    pub fn has_brick(&self, brick: IVec3) -> bool {
        self.bricks.contains_key(&brick)
    }

    /// Whether the brick `brick` (brick coordinates) is matter throughout.
    pub fn brick_filled(&self, brick: IVec3) -> bool {
        match self.bricks.get(&brick) {
            Some(Brick::Full(_)) => true,
            Some(Brick::Cells(c)) => usize::from(c.filled) == CELLS,
            None => false,
        }
    }

    /// A reader of brick `key`'s voxels by cell (x fastest, then y, then
    /// z); none if it holds nothing.
    pub fn brick_reader(&self, key: IVec3) -> Option<BrickRead<'_>> {
        self.bricks.get(&key).map(BrickRead)
    }

    /// The voxels of brick `key` (brick coordinates), cell by cell (x
    /// fastest, then y, then z); none if it holds nothing.
    pub fn brick_cells(&self, key: IVec3) -> Option<impl Iterator<Item = Option<Voxel>> + '_> {
        let brick = self.bricks.get(&key)?;
        Some((0..CELLS).map(move |i| Voxel::unpack(brick.cell(i))))
    }

    /// Its voxels in the bricks from `lo` to (not) `hi` (brick
    /// coordinates) alone, where they are: what reads only those reads it
    /// as it reads this (a part of a large object read off its owner's
    /// thread). Nothing else of it is kept: no layers, coats or log.
    pub fn crop(&self, (lo, hi): (IVec3, IVec3)) -> Self {
        let mut o = Self::new(self.voxel_m);
        let inside = |k: IVec3| k.cmpge(lo).all() && k.cmplt(hi).all();
        // (By the box's bricks or its own, whichever are fewer.)
        let span = (hi - lo).max(IVec3::ZERO).as_i64vec3().element_product();
        let kept: Vec<(IVec3, &Brick)> = if span < self.bricks.len() as i64 {
            (lo.z..hi.z)
                .flat_map(|z| (lo.y..hi.y).flat_map(move |y| (lo.x..hi.x).map(move |x| (x, y, z))))
                .map(|(x, y, z)| IVec3::new(x, y, z))
                .filter_map(|k| self.bricks.get(&k).map(|b| (k, b)))
                .collect()
        } else {
            self.bricks
                .iter()
                .filter(|(k, _)| inside(**k))
                .map(|(k, b)| (*k, b))
                .collect()
        };
        for (key, brick) in kept {
            o.count += brick.filled();
            o.bricks.insert(key, brick.clone());
            o.brick_box = Some(match o.brick_box {
                Some((a, b)) => (a.min(key), b.max(key + IVec3::ONE)),
                None => (key, key + IVec3::ONE),
            });
        }
        o
    }

    /// Makes brick `key` (brick coordinates) `voxel` throughout, as it is
    /// built: no edits made.
    pub fn fill(&mut self, key: IVec3, voxel: Voxel) {
        self.lay(key, Brick::Full(voxel.pack()));
    }

    /// Lays brick `key` (brick coordinates) cell by cell, each cell's voxel
    /// `voxel` of its place in the brick, as it is built: no edits made.
    pub fn fill_with(&mut self, key: IVec3, mut voxel: impl FnMut(IVec3) -> Option<Voxel>) {
        let mut c = Box::new(Cells {
            cells: [0; CELLS],
            filled: 0,
        });
        for (i, cell) in c.cells.iter_mut().enumerate() {
            let i = i as i32;
            let at = IVec3::new(i % BRICK, (i / BRICK) % BRICK, i / (BRICK * BRICK));
            *cell = voxel(at).map_or(0, Voxel::pack);
        }
        c.filled = c.cells.iter().filter(|x| **x != 0).count() as u16;
        if c.filled == 0 {
            if self.bricks.remove(&key).is_some() {
                self.count = self.voxels().count();
                self.brick_box = self.bricks_box();
                self.stamp = next_stamp();
                self.form = next_stamp();
                self.log_lost();
                self.brick_laid(key);
            }
            return;
        }
        self.lay(key, Brick::settle(c));
    }

    /// Puts `brick` at `key`, in place of what was there.
    fn lay(&mut self, key: IVec3, brick: Brick) {
        let filled = brick.filled();
        let had = self.bricks.insert(key, brick).map_or(0, |b| b.filled());
        self.count = self.count + filled - had;
        self.brick_box = Some(match self.brick_box {
            Some((lo, hi)) => (lo.min(key), hi.max(key + IVec3::ONE)),
            None => (key, key + IVec3::ONE),
        });
        self.stamp = next_stamp();
        self.form = next_stamp();
        self.log_lost();
        self.brick_laid(key);
    }

    /// Takes brick `key` out whole, no edits made and nothing dropped (a
    /// piece split off: `Object::split_off`), its box left as it was until
    /// `rebox`. None if it holds nothing.
    pub(crate) fn lift_brick(&mut self, key: IVec3) -> Option<Brick> {
        let brick = self.bricks.remove(&key)?;
        self.count -= brick.filled();
        self.stamp = next_stamp();
        self.form = next_stamp();
        self.log_lost();
        Some(brick)
    }

    /// Puts a brick lifted out of another object at `key` (`lift_brick`).
    pub(crate) fn lay_lifted(&mut self, key: IVec3, brick: Brick) {
        self.lay(key, brick);
    }

    /// Whether brick `key` lies on the boundary of `self.brick_box` (so removing
    /// it could shrink the box).
    pub(crate) fn on_brick_box_edge(&self, key: IVec3) -> bool {
        let Some((lo, hi)) = self.brick_box else {
            return true;
        };
        key.x <= lo.x
            || key.y <= lo.y
            || key.z <= lo.z
            || key.x + 1 >= hi.x
            || key.y + 1 >= hi.y
            || key.z + 1 >= hi.z
    }

    /// Its bricks' box taken again (after `lift_brick`).
    pub(crate) fn rebox(&mut self) {
        self.brick_box = self.bricks_box();
    }

    /// Puts `voxel` at `p` (none: empties it); returns what was there. A
    /// voxel emptied takes what its layers held into `dropped`; one made
    /// something else keeps them.
    pub fn set(&mut self, p: IVec3, voxel: Option<Voxel>) -> Option<Voxel> {
        self.put(p, voxel, true)
    }

    /// `set`, a voxel emptied booked as dropped or not (moved: its caller
    /// carries its layers).
    pub(crate) fn put(&mut self, p: IVec3, voxel: Option<Voxel>, book: bool) -> Option<Voxel> {
        let (key, cell) = split(p);
        let bits = voxel.map_or(0, Voxel::pack);
        let was = match self.bricks.get_mut(&key) {
            Some(brick) if brick.cell(cell) == bits => bits,
            Some(brick) => {
                let c = brick.cells()?;
                let at = c.cells.get_mut(cell)?;
                let was = std::mem::replace(at, bits);
                if was == 0 && bits != 0 {
                    c.filled += 1;
                } else if was != 0 && bits == 0 {
                    c.filled -= 1;
                }
                if c.filled == 0 {
                    self.bricks.remove(&key);
                    if self.bricks.is_empty() {
                        self.brick_box = None;
                    } else if self.on_brick_box_edge(key) {
                        self.brick_box = self.bricks_box();
                    }
                }
                was
            }
            None if bits != 0 => {
                let mut cells = [0; CELLS];
                let at = cells.get_mut(cell)?;
                *at = bits;
                let c = Box::new(Cells { cells, filled: 1 });
                self.bricks.insert(key, Brick::Cells(c));
                self.brick_box = Some(match self.brick_box {
                    Some((lo, hi)) => (lo.min(key), hi.max(key + IVec3::ONE)),
                    None => (key, key + IVec3::ONE),
                });
                0
            }
            None => 0,
        };
        if was != bits {
            match (was, bits) {
                (0, _) => self.count += 1,
                (_, 0) => self.count -= 1,
                _ => {}
            }
            if (was == 0) != (bits == 0) {
                self.form = next_stamp();
            }
            if bits == 0 && self.coats.remove(p).is_some() {
                self.coat_edits.push(p);
                self.coat_stamp = self.coat_stamp.wrapping_add(1);
            }
            match (book, Voxel::unpack(was), Voxel::unpack(bits)) {
                (true, Some(v), None) => self.voxel_gone(p, v),
                (true, Some(v), Some(now)) if v.material != now.material => {
                    self.voxel_rerowed(p, v);
                    self.voxel_arrived(p, Some(v), now);
                }
                (true, None, Some(now)) => self.voxel_arrived(p, None, now),
                _ => {}
            }
            self.edits.push(p);
            if let Some(log) = &mut self.log {
                log.changed.push((p, was));
            }
            self.stamp = next_stamp();
        }
        Voxel::unpack(was)
    }

    /// Keeps from here what its voxels were before they change, until
    /// asked again (`since`).
    pub fn log_from_now(&mut self) {
        let log = self.log.get_or_insert_with(|| Log {
            from: 0,
            changed: Vec::new(),
        });
        log.from = self.stamp;
        log.changed.clear();
    }

    /// Keeps no more what its voxels were (an object no body's now: none
    /// asks).
    pub fn log_off(&mut self) {
        self.log = None;
    }

    /// Its bricks laid or taken whole, not voxel by voxel: what was before
    /// is not kept, the log known only from here.
    fn log_lost(&mut self) {
        if self.log.is_some() {
            self.log_from_now();
        }
    }

    /// Each voxel changed since its voxels were at stamp `stamp`, once,
    /// with what it was then (it may be so again); none if that is not
    /// known (not kept from then, `log_from_now`).
    pub fn since(&self, stamp: u64) -> Option<Vec<(IVec3, Option<Voxel>)>> {
        let log = self.log.as_ref().filter(|log| log.from == stamp)?;
        let mut seen = crate::matter::Set::default();
        let first = log.changed.iter().filter(|(p, _)| seen.insert(*p));
        Some(first.map(|(p, was)| (*p, Voxel::unpack(*was))).collect())
    }

    /// Its voxels as they are: a new stamp whenever one changes, no two
    /// objects' the same (but a copy's), so what was made of it is still
    /// right while its stamp is the same.
    pub fn stamp(&self) -> u64 {
        self.stamp
    }

    /// Where its voxels are, whatever they are of: new whenever one comes
    /// or goes, not when one is made of something else (a body dressed),
    /// so what is made of their places alone is the same for every object
    /// whose form is the same.
    pub fn form(&self) -> u64 {
        self.form
    }

    pub(crate) fn validate_loaded(&self, materials: &Materials) -> Result<(), String> {
        if !self.voxel_m.is_finite() || self.voxel_m <= 0.0 {
            return Err("invalid voxel size".into());
        }
        let valid =
            |bits: u16| Voxel::unpack(bits).is_some_and(|v| materials.get(v.material).is_some());
        let mut count = 0usize;
        for (key, brick) in &self.bricks {
            if key
                .to_array()
                .into_iter()
                .any(|k| k <= i32::MIN / BRICK || k >= i32::MAX / BRICK)
            {
                return Err("voxel brick out of bounds".into());
            }
            let ok = match brick {
                Brick::Full(bits) => valid(*bits),
                Brick::Cells(c) => c.cells.iter().all(|&v| v == 0 || valid(v)),
            };
            if !ok {
                return Err("invalid voxel material".into());
            }
            count = count
                .checked_add(brick.filled())
                .ok_or("voxel count overflow")?;
        }
        if count != self.count || self.bricks_box() != self.brick_box {
            return Err("inconsistent object count or bounds".into());
        }
        Ok(())
    }

    fn bricks_box(&self) -> Option<(IVec3, IVec3)> {
        let mut keys = self.bricks.keys();
        let first = *keys.next()?;
        Some(keys.fold((first, first + IVec3::ONE), |(lo, hi), k| {
            (lo.min(*k), hi.max(*k + IVec3::ONE))
        }))
    }

    /// The box its bricks fill (voxel coordinates, the upper one past the
    /// last): every voxel lies inside it.
    pub fn brick_bounds(&self) -> Option<(IVec3, IVec3)> {
        self.brick_box.map(|(lo, hi)| (lo * BRICK, hi * BRICK))
    }

    /// The box its voxels fill, exactly (voxel coordinates, the upper one
    /// past the last).
    pub fn bounds(&self) -> Option<(IVec3, IVec3)> {
        // Its least voxel along an axis is in a brick of the least layer of
        // its bricks along it (none is empty: each holds a voxel there, and
        // every brick past that layer only voxels past it), and its most in
        // one of the most: only those bricks read, of a shell some few of
        // its hundreds.
        let (first, last) = self.brick_box.map(|(lo, hi)| (lo, hi - IVec3::ONE))?;
        let (mut lo, mut hi) = (IVec3::MAX, IVec3::MIN);
        for (key, brick) in &self.bricks {
            let (low, high) = (key.cmpeq(first), key.cmpeq(last));
            if !(low | high).any() {
                continue;
            }
            // (A brick of one voxel throughout fills its own box.)
            let base = *key * BRICK;
            let (a, b) = match brick {
                Brick::Full(_) => (base, base + IVec3::splat(BRICK)),
                Brick::Cells(_) => brick_voxels(*key, brick)
                    .map(|(p, _)| (p, p + IVec3::ONE))
                    .reduce(|(lo, hi), (a, b)| (lo.min(a), hi.max(b)))?,
            };
            lo = IVec3::select(low, lo.min(a), lo);
            hi = IVec3::select(high, hi.max(b), hi);
        }
        Some((lo, hi))
    }

    /// Every voxel, by where it is (in no fixed order).
    pub fn voxels(&self) -> impl Iterator<Item = (IVec3, Voxel)> + '_ {
        self.bricks
            .iter()
            .flat_map(|(key, brick)| brick_voxels(*key, brick))
    }

    /// How many voxels in a row from `p` on by `step`, `p` first, `keep`
    /// keeps (`most` at most): a brick looked up once, not each voxel.
    pub fn run(&self, p: IVec3, step: IVec3, most: i32, keep: impl Fn(Voxel) -> bool) -> i32 {
        let mut held: Option<(IVec3, Option<&Brick>)> = None;
        let (mut n, mut p) = (0, p);
        while n < most {
            let (key, cell) = split(p);
            let brick = match held {
                Some((k, b)) if k == key => b,
                _ => {
                    let b = self.bricks.get(&key);
                    held = Some((key, b));
                    b
                }
            };
            if !brick
                .and_then(|b| Voxel::unpack(b.cell(cell)))
                .is_some_and(&keep)
            {
                break;
            }
            n += 1;
            p += step;
        }
        n
    }

    /// The voxels of column `(x, y)`, bottom up: each how high and it.
    pub fn column(&self, x: i32, y: i32) -> impl Iterator<Item = (i32, Voxel)> + '_ {
        self.column_within(x, y, (i32::MIN, i32::MAX))
    }

    /// The voxels of column `(x, y)` from voxel `z0` to `z1`, bottom up.
    pub fn column_within(
        &self,
        x: i32,
        y: i32,
        (z0, z1): (i32, i32),
    ) -> impl Iterator<Item = (i32, Voxel)> + '_ {
        let (bx, lx) = (x.div_euclid(BRICK), x.rem_euclid(BRICK));
        let (by, ly) = (y.div_euclid(BRICK), y.rem_euclid(BRICK));
        let (lo, hi) = self.brick_box.map_or((0, 0), |(lo, hi)| (lo.z, hi.z));
        (lo.max(z0.div_euclid(BRICK))..hi.min(z1.div_euclid(BRICK).saturating_add(1)))
            .filter_map(move |bz| self.bricks.get(&IVec3::new(bx, by, bz)).map(|b| (bz, b)))
            .flat_map(move |(bz, b)| {
                (0..BRICK).filter_map(move |lz| {
                    let bits = b.cell((lx + ly * BRICK + lz * BRICK * BRICK) as usize);
                    Voxel::unpack(bits).map(|v| (bz * BRICK + lz, v))
                })
            })
            .filter(move |(z, _)| (z0..=z1).contains(z))
    }

    /// The voxels of column `(x, y)` from voxel 0 up to voxel 63 that
    /// `stops` keeps, a bit each (bit `k` voxel `k`): a brick at a time.
    pub fn column_bits(&self, (x, y): (i32, i32), stops: impl Fn(Voxel) -> bool) -> u64 {
        self.column_bits_from((x, y), 0, stops) as u64
    }

    /// The voxels of column `(x, y)` from voxel `z0` up 128 that `stops`
    /// keeps, a bit each (bit `k` voxel `z0 + k`): a brick at a time.
    pub fn column_bits_from(
        &self,
        (x, y): (i32, i32),
        z0: i32,
        stops: impl Fn(Voxel) -> bool,
    ) -> u128 {
        let (bx, lx) = (x.div_euclid(BRICK), x.rem_euclid(BRICK));
        let (by, ly) = (y.div_euclid(BRICK), y.rem_euclid(BRICK));
        let Some((lo, hi)) = self.brick_box else {
            return 0;
        };
        if bx < lo.x || bx >= hi.x || by < lo.y || by >= hi.y {
            return 0;
        }
        let mut bits = 0u128;
        for bz in lo.z.max(z0.div_euclid(BRICK))..hi.z.min((z0 + 127).div_euclid(BRICK) + 1) {
            let Some(b) = self.bricks.get(&IVec3::new(bx, by, bz)) else {
                continue;
            };
            let stopped = |bits: u16| Voxel::unpack(bits).is_some_and(&stops);
            let byte = match b {
                Brick::Full(v) => u128::from(stopped(*v)) * 0xFF,
                Brick::Cells(c) => (0..BRICK).fold(0u128, |byte, lz| {
                    let i = (lx + ly * BRICK + lz * BRICK * BRICK) as usize;
                    byte | u128::from(c.cells.get(i).is_some_and(|v| stopped(*v))) << lz
                }),
            };
            let at = bz * BRICK - z0;
            bits |= if at >= 0 { byte << at } else { byte >> -at };
        }
        bits
    }

    /// Lets go of the edits made so far (a model just built is none).
    pub fn forget_edits(&mut self) {
        self.edits.clear();
    }

    /// The voxels changed since this was last asked, each once, in the
    /// order first changed.
    pub fn take_edits(&mut self) -> Vec<IVec3> {
        if self.edits.is_empty() {
            return Vec::new();
        }
        let mut edits = std::mem::take(&mut self.edits);
        let mut seen = crate::matter::Set::default();
        edits.retain(|p| seen.insert(*p));
        edits
    }

    /// Where voxel `p`'s middle is in the object's frame (m).
    pub fn centre_of(&self, p: IVec3) -> Vec3 {
        (p.as_vec3() + Vec3::splat(0.5)) * self.voxel_m
    }

    /// The voxel at `point` of the object's frame (m).
    pub fn voxel_at(&self, point: Vec3) -> IVec3 {
        (point / self.voxel_m).floor().as_ivec3()
    }

    /// Knocks out every voxel whose middle is within `radius` (m) of
    /// `centre` (its frame); returns what was knocked out.
    pub fn carve(&mut self, centre: Vec3, radius: f32) -> Vec<(IVec3, Voxel)> {
        let lo = self.voxel_at(centre - Vec3::splat(radius));
        let hi = self.voxel_at(centre + Vec3::splat(radius));
        let mut out = Vec::new();
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let p = IVec3::new(x, y, z);
                    if self.centre_of(p).distance(centre) <= radius
                        && let Some(v) = self.set(p, None)
                    {
                        out.push((p, v));
                    }
                }
            }
        }
        out
    }

    /// Its mass, middle and inertia from its materials' densities: each
    /// voxel a cube of its material, a sheet's as much of it as it fills.
    pub fn mass(&self, materials: &Materials) -> MassProperties {
        Weighing::of(self, materials).mass()
    }
}

/// An object's mass weighed about its frame's origin, its voxels added and
/// taken one by one as they change (`Weighing::change`): summed in doubles,
/// so taking out what was added leaves no drift over many edits.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Weighing {
    kg: f64,
    moment: DVec3,
    about_origin: DMat3,
}

impl Weighing {
    /// Nothing's.
    pub const NONE: Self = Self {
        kg: 0.0,
        moment: DVec3::ZERO,
        about_origin: DMat3::ZERO,
    };

    /// `object`'s, by its materials' densities.
    pub fn of(object: &Object, materials: &Materials) -> Self {
        let s = object.voxel_m;
        let mut w = Self::NONE;
        for (key, brick) in &object.bricks {
            match brick {
                // (A brick of one voxel throughout is one cube: the field
                // round the ground is millions of voxels.)
                Brick::Full(bits) => {
                    let Some(v) = Voxel::unpack(*bits) else {
                        continue;
                    };
                    let side = BRICK as f32 * s;
                    let middle = (key.as_vec3() + Vec3::splat(0.5)) * side;
                    w.add(density(materials, v) * side * side * side, middle, side);
                }
                Brick::Cells(_) => {
                    for (p, v) in brick_voxels(*key, brick) {
                        w.add(density(materials, v) * s * s * s, object.centre_of(p), s);
                    }
                }
            }
        }
        w
    }

    /// Voxel `p` of `object` changed from `was` to `now`.
    pub fn change(
        &mut self,
        (object, materials): (&Object, &Materials),
        p: IVec3,
        (was, now): (Option<Voxel>, Option<Voxel>),
    ) {
        let (s, at) = (object.voxel_m, object.centre_of(p));
        let volume = s * s * s;
        if let Some(v) = was {
            self.add(-density(materials, v) * volume, at, s);
        }
        if let Some(v) = now {
            self.add(density(materials, v) * volume, at, s);
        }
    }

    /// A cube of mass `m` (kg) at `r`, `side` (m) on a side: its own
    /// inertia a solid cube's.
    fn add(&mut self, m: f32, r: Vec3, side: f32) {
        let (m, r, side) = (f64::from(m), r.as_dvec3(), f64::from(side));
        self.kg += m;
        self.moment += r * m;
        let own = DMat3::from_diagonal(DVec3::splat(m * side * side / 6.0));
        self.about_origin +=
            own + (DMat3::from_diagonal(DVec3::splat(r.dot(r))) - outer_d(r, r)) * m;
    }

    /// The mass, middle and inertia about it.
    pub fn mass(&self) -> MassProperties {
        let kg = self.kg;
        let centre = if kg > 0.0 {
            self.moment / kg
        } else {
            DVec3::ZERO
        };
        let shift =
            (DMat3::from_diagonal(DVec3::splat(centre.dot(centre))) - outer_d(centre, centre)) * kg;
        MassProperties {
            kg: kg as f32,
            centre: centre.as_vec3(),
            inertia: (self.about_origin - shift).as_mat3(),
        }
    }
}

/// A voxel's density (kg/m³): its material's, as much as it fills.
fn density(materials: &Materials, v: Voxel) -> f32 {
    materials
        .get(v.material)
        .map_or(0.0, Material::voxel_density)
}

/// Brick `key`'s voxels, by where they are.
fn brick_voxels(key: IVec3, brick: &Brick) -> impl Iterator<Item = (IVec3, Voxel)> + '_ {
    let base = key * BRICK;
    (0..CELLS).filter_map(move |i| {
        let v = Voxel::unpack(brick.cell(i))?;
        let i = i as i32;
        let l = IVec3::new(i % BRICK, (i / BRICK) % BRICK, i / (BRICK * BRICK));
        Some((base + l, v))
    })
}

/// The outer product `a bᵀ`.
fn outer(a: Vec3, b: Vec3) -> Mat3 {
    Mat3::from_cols(a * b.x, a * b.y, a * b.z)
}

/// The same in doubles.
fn outer_d(a: DVec3, b: DVec3) -> DMat3 {
    DMat3::from_cols(a * b.x, a * b.y, a * b.z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matter::material::MaterialId;

    #[test]
    fn loaded_cells_require_one_brick_and_recount_occupancy() {
        use serde::Deserialize;
        use serde::de::value::{Error, SeqDeserializer};

        let decode = |len| {
            let words = (0..len).map(|i| if i == 0 { 0x100u16 } else { 0 });
            Cells::deserialize(SeqDeserializer::<_, Error>::new(words))
        };
        assert!(decode(CELLS - 1).is_err());
        assert!(decode(CELLS + 1).is_err());
        assert_eq!(decode(CELLS).unwrap().filled, 1);
    }

    fn steel() -> (Materials, MaterialId) {
        let mut m = Materials::default();
        let id = m.add(Material::solid("steel", 7850.0));
        (m, id.unwrap_or(MaterialId(0)))
    }

    fn cube(n: i32, s: f32, id: MaterialId) -> Object {
        let mut o = Object::new(s);
        for z in 0..n {
            for y in 0..n {
                for x in 0..n {
                    o.set(IVec3::new(x, y, z), Some(Voxel::new(id, 0)));
                }
            }
        }
        o
    }

    /// A physical fact: a cube of steel weighs its volume times steel's
    /// density, its middle is its centre, and its inertia is a solid
    /// cube's, `m a² / 6`.
    #[test]
    fn a_steel_cube_weighs_and_turns_as_a_solid_cube() {
        let (materials, id) = steel();
        let o = cube(10, 0.01, id);
        let m = o.mass(&materials);
        let side = 0.1;
        let want = 7850.0 * side * side * side;
        assert!((m.kg - want).abs() < want * 1e-4, "{} kg", m.kg);
        assert!(m.centre.distance(Vec3::splat(0.05)) < 1e-5, "{}", m.centre);
        let i = want * side * side / 6.0;
        for k in 0..3 {
            assert!(
                (m.inertia.col(k)[k] - i).abs() < i * 1e-3,
                "{:?}",
                m.inertia
            );
        }
        assert!(m.inertia.col(0)[1].abs() < i * 1e-4);
        // Laid as bricks of one voxel throughout, the same.
        let mut laid = Object::new(0.01);
        for key in (0..8).map(|k| IVec3::new(k & 1, (k >> 1) & 1, k >> 2)) {
            laid.fill(key, Voxel::new(id, 0));
        }
        let m = laid.mass(&materials);
        let (want, i) = (7850.0 * 0.16f32.powi(3), 7850.0 * 0.16f32.powi(5) / 6.0);
        assert!((m.kg - want).abs() < want * 1e-4, "{} kg", m.kg);
        assert!(m.centre.distance(Vec3::splat(0.08)) < 1e-5, "{}", m.centre);
        assert!(
            (m.inertia - Mat3::from_diagonal(Vec3::splat(i))).abs_diff_eq(Mat3::ZERO, i * 1e-3)
        );
        assert_eq!(laid.bounds(), Some((IVec3::ZERO, IVec3::splat(16))));
    }

    /// A content contract: what is set is got, an emptied voxel is none,
    /// and an emptied brick is gone.
    #[test]
    fn voxels_are_set_got_and_emptied() {
        let (_, id) = steel();
        let mut o = Object::new(0.01);
        let p = IVec3::new(-3, 9, 17);
        assert_eq!(o.set(p, Some(Voxel::new(id, 7))), None);
        assert_eq!(o.get(p), Some(Voxel::new(id, 7)));
        assert!(o.has_brick(IVec3::new(-1, 1, 2)));
        assert_eq!(o.len(), 1);
        assert_eq!(o.set(p, None), Some(Voxel::new(id, 7)));
        assert!(o.is_empty() && !o.has_brick(IVec3::new(-1, 1, 2)));
        assert_eq!(o.brick_bounds(), None);
        assert_eq!(o.take_edits(), vec![p]);
    }

    /// A content contract: the box its voxels fill is the least round
    /// every voxel, as voxels come and go at its edges and within.
    #[test]
    fn its_bounds_hold_its_voxels_exactly() {
        let (_, id) = steel();
        let mut o = Object::new(0.01);
        let mut seed = 7u32;
        let mut next = |n: i32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as i32 % n
        };
        for key in [IVec3::new(2, 0, 0), IVec3::new(-1, 1, 0)] {
            o.fill(key, Voxel::new(id, 0));
        }
        for i in 0..4000 {
            let p = IVec3::new(next(40) - 12, next(30) - 6, next(20) - 4);
            o.set(p, (i % 3 != 0).then(|| Voxel::new(id, 1)));
            if i % 50 == 0 {
                let all = o
                    .voxels()
                    .map(|(p, _)| (p, p + IVec3::ONE))
                    .reduce(|(lo, hi), (a, b)| (lo.min(a), hi.max(b)));
                assert_eq!(o.bounds(), all, "after {i}");
            }
        }
    }

    /// A physical fact: carving takes out what is within the radius and
    /// nothing else, and says so.
    #[test]
    fn carving_takes_out_what_is_within_reach() {
        let (_, id) = steel();
        let mut o = cube(20, 0.01, id);
        let before = o.len();
        let gone = o.carve(Vec3::new(0.1, 0.1, 0.2), 0.05);
        assert_eq!(o.len(), before - gone.len());
        assert!(!gone.is_empty());
        for (p, _) in &gone {
            assert!(o.get(*p).is_none());
            assert!(o.centre_of(*p).distance(Vec3::new(0.1, 0.1, 0.2)) <= 0.05);
        }
    }

    /// A content contract: a column's voxels are those got along it,
    /// bottom up, across bricks and below the frame's floor.
    #[test]
    fn a_column_is_its_voxels_bottom_up() {
        let (_, id) = steel();
        let mut o = Object::new(0.01);
        for z in [-9, -1, 0, 7, 8, 30] {
            o.set(
                IVec3::new(-5, 12, z),
                Some(Voxel::new(id, z.rem_euclid(5) as u8)),
            );
        }
        o.set(IVec3::new(-4, 12, 3), Some(Voxel::new(id, 0)));
        let got: Vec<(i32, Voxel)> = o.column(-5, 12).collect();
        let want: Vec<(i32, Voxel)> = (-20..40)
            .filter_map(|z| o.get(IVec3::new(-5, 12, z)).map(|v| (z, v)))
            .collect();
        assert_eq!(got, want);
        assert_eq!(got.len(), 6);
        // Its bits from the floor to voxel 63, those of it there.
        let bits = want
            .iter()
            .filter(|(z, _)| (0..64).contains(z))
            .fold(0, |b, (z, _)| b | 1 << z);
        assert_eq!(o.column_bits((-5, 12), |_| true), bits);
    }

    /// A content contract: an object built column by column holds what
    /// it was given, a full brick of one voxel as any other, and is edited
    /// as one built voxel by voxel.
    #[test]
    fn an_object_built_by_columns_is_its_columns() {
        let (_, id) = steel();
        let v = |t| Voxel::new(id, t);
        let column = |x: i32, y: i32, out: &mut Vec<(i32, i32, Voxel)>| {
            out.push((0, 20 + x, v(0)));
            if y == 3 {
                out.push((25, 27, v(1)));
            }
        };
        let mut o = Object::from_columns(0.01, (IVec2::new(-3, -2), IVec2::new(9, 6)), column);
        let mut want = Object::new(0.01);
        for y in -2..6 {
            for x in -3..9 {
                let mut runs = Vec::new();
                column(x, y, &mut runs);
                for (z0, z1, voxel) in runs {
                    for z in z0..z1 {
                        want.set(IVec3::new(x, y, z), Some(voxel));
                    }
                }
            }
        }
        assert_eq!(o.len(), want.len());
        for z in -1..30 {
            for y in -3..7 {
                for x in -4..10 {
                    let p = IVec3::new(x, y, z);
                    assert_eq!(o.get(p), want.get(p), "at {p}");
                }
            }
        }
        assert!(o.take_edits().is_empty());
        // A voxel out of a full brick, and another put back different.
        o.set(IVec3::new(1, 1, 1), None);
        o.set(IVec3::new(2, 1, 1), Some(v(3)));
        assert_eq!(o.get(IVec3::new(1, 1, 1)), None);
        assert_eq!(o.get(IVec3::new(2, 1, 1)), Some(v(3)));
        assert_eq!(o.get(IVec3::new(3, 1, 1)), Some(v(0)));
        assert_eq!(o.len(), want.len() - 1);
    }

    /// What a voxel was is kept from when asked: each voxel changed since,
    /// once, with what it was then; not known from any other stamp, nor
    /// past a brick laid whole.
    #[test]
    fn what_changed_is_kept_with_what_it_was() {
        let (_, id) = steel();
        let v = |t| Voxel::new(id, t);
        let mut o = cube(4, 0.01, id);
        assert_eq!(o.since(o.stamp()), None, "not kept until asked");
        o.log_from_now();
        let from = o.stamp();
        assert_eq!(o.since(from), Some(Vec::new()));
        let (a, b, c) = (
            IVec3::new(1, 1, 1),
            IVec3::new(2, 1, 1),
            IVec3::new(9, 0, 0),
        );
        o.set(a, None);
        o.set(b, Some(v(3)));
        o.set(c, Some(v(1)));
        o.set(a, Some(v(2)));
        o.set(b, Some(v(3)));
        assert_eq!(
            o.since(from),
            Some(vec![(a, Some(v(0))), (b, Some(v(0))), (c, None)])
        );
        assert_eq!(
            o.since(o.stamp()),
            None,
            "known only from where it was begun"
        );
        o.log_from_now();
        assert_eq!(o.since(o.stamp()), Some(Vec::new()));
        let before = o.stamp();
        o.fill(IVec3::ONE, v(0));
        assert_eq!(
            o.since(before),
            None,
            "a brick laid whole is not kept voxel by voxel"
        );
    }
}
