//! State kept per voxel beside an object's matter: its temperature, its
//! burning, the liquid soaked into it and lying on it, and the faces that
//! no longer join (`Layers`). Each layer is sparse, in 8³ bricks keyed as
//! the object's, allocated only where some value is not its default, and
//! read in sorted key order. The layers go with the voxels: a voxel
//! knocked out takes its entries with it into `Object::dropped`, and a
//! voxel moved (`Object::move_voxel`) or split off carries them.

use std::collections::{BTreeMap, BTreeSet};

use glam::IVec3;

use crate::matter::{BRICK, Object, Voxel};

/// A brick's cells, and a plane brick's columns.
const CELLS: usize = (BRICK * BRICK * BRICK) as usize;
const COLUMNS: usize = (BRICK * BRICK) as usize;

mod sealed {
    pub trait Sealed {}
}

/// Brick geometry for [`Sparse`]: either a 3D [`Volume`] (8³ cells) or a 2D
/// [`Slice`] (8×8 columns). Sealed so brick length and key split can never disagree.
pub trait Layout: sealed::Sealed {
    type Brick<T: Copy + Default + PartialEq>: AsRef<[T]> + AsMut<[T]> + Clone;
    fn empty<T: Copy + Default + PartialEq>() -> Box<Self::Brick<T>>;
    fn split(p: IVec3) -> ([i32; 3], usize);
}

/// 8³ voxel bricks (`Layer`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Volume;
impl sealed::Sealed for Volume {}
impl Layout for Volume {
    type Brick<T: Copy + Default + PartialEq> = [T; CELLS];
    fn empty<T: Copy + Default + PartialEq>() -> Box<[T; CELLS]> {
        Box::new([T::default(); CELLS])
    }
    fn split(p: IVec3) -> ([i32; 3], usize) {
        cell_of(p)
    }
}

/// 8×8 floor-surface bricks (`Plane`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Slice;
impl sealed::Sealed for Slice {}
impl Layout for Slice {
    type Brick<T: Copy + Default + PartialEq> = [T; COLUMNS];
    fn empty<T: Copy + Default + PartialEq>() -> Box<[T; COLUMNS]> {
        Box::new([T::default(); COLUMNS])
    }
    fn split(p: IVec3) -> ([i32; 3], usize) {
        column_of(p)
    }
}

/// Sparse state in bricks keyed by `[i32; 3]`, allocated only where some
/// value is not the default, read in sorted key order, each brick marked
/// dirty when written: per voxel ([`Layer`]) or per floor surface ([`Plane`]).
#[derive(Clone)]
pub struct Sparse<T: Copy + Default + PartialEq, L: Layout> {
    bricks: BTreeMap<[i32; 3], Box<L::Brick<T>>>,
    dirty: BTreeSet<[i32; 3]>,
}

// Serde supports slices but not arrays of either brick size. Keep even
// allocated default bricks and dirty keys with no remaining brick.
impl<T: Copy + Default + PartialEq + serde::Serialize, L: Layout> serde::Serialize
    for Sparse<T, L>
{
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let bricks: Vec<_> = self
            .bricks
            .iter()
            .map(|(k, b)| (k, (**b).as_ref()))
            .collect();
        serde::Serialize::serialize(&(bricks, &self.dirty), serializer)
    }
}

impl<'de, T: Copy + Default + PartialEq + serde::Deserialize<'de>, L: Layout>
    serde::Deserialize<'de> for Sparse<T, L>
{
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        type Entries<T> = (Vec<([i32; 3], Vec<T>)>, BTreeSet<[i32; 3]>);
        let (entries, dirty): Entries<T> = serde::Deserialize::deserialize(deserializer)?;
        let mut bricks = BTreeMap::new();
        for (key, values) in entries {
            let mut brick = L::empty::<T>();
            let cells = (*brick).as_mut();
            if cells.len() != values.len() {
                return Err(serde::de::Error::custom("invalid layer brick length"));
            }
            for (cell, value) in cells.iter_mut().zip(values) {
                *cell = value;
            }
            if bricks.insert(key, brick).is_some() {
                return Err(serde::de::Error::custom("duplicate layer brick"));
            }
        }
        Ok(Self { bricks, dirty })
    }
}

impl<T: Copy + Default + PartialEq + std::fmt::Debug, L: Layout> std::fmt::Debug for Sparse<T, L>
where
    L::Brick<T>: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sparse")
            .field("bricks", &self.bricks)
            .field("dirty", &self.dirty)
            .finish()
    }
}

impl<T: Copy + Default + PartialEq, L: Layout> Default for Sparse<T, L> {
    fn default() -> Self {
        Self {
            bricks: BTreeMap::new(),
            dirty: BTreeSet::new(),
        }
    }
}

/// Sparse state per voxel, in 8³ bricks keyed as the object's.
pub type Layer<T> = Sparse<T, Volume>;

/// The same over floor surfaces: 8×8 columns keyed by (bx, by, z), `z`
/// the voxel the surface is the top of.
pub type Plane<T> = Sparse<T, Slice>;

impl<T: Copy + Default + PartialEq, L: Layout> Sparse<T, L> {
    /// The value at `p`: the default where none is kept.
    pub fn get(&self, p: IVec3) -> T {
        let (key, i) = L::split(p);
        self.bricks
            .get(&key)
            .and_then(|b| (**b).as_ref().get(i))
            .copied()
            .unwrap_or_default()
    }

    /// Keeps `v` at `p`, the brick marked dirty: a brick made for it
    /// unless it is the default; a brick left all default let go.
    pub fn set(&mut self, p: IVec3, v: T) {
        let (key, i) = L::split(p);
        let empty = v == T::default();
        if empty && !self.bricks.contains_key(&key) {
            return;
        }
        let brick = self.bricks.entry(key).or_insert_with(L::empty::<T>);
        if let Some(cell) = (**brick).as_mut().get_mut(i) {
            *cell = v;
        }
        if empty && (**brick).as_ref().iter().all(|c| *c == T::default()) {
            self.bricks.remove(&key);
        }
        self.dirty.insert(key);
    }

    /// Brick `key`'s values, if it is kept.
    pub fn brick(&self, key: IVec3) -> Option<&L::Brick<T>> {
        self.bricks.get(&key.to_array()).map(|b| &**b)
    }

    /// The same to write (not marked dirty: its writer says what it
    /// changed).
    pub fn brick_mut(&mut self, key: IVec3) -> Option<&mut L::Brick<T>> {
        self.bricks.get_mut(&key.to_array()).map(|b| &mut **b)
    }

    /// Every kept brick, in sorted key order.
    pub fn bricks(&self) -> impl Iterator<Item = (IVec3, &L::Brick<T>)> {
        self.bricks
            .iter()
            .map(|(k, b)| (IVec3::from_array(*k), &**b))
    }

    /// Every kept brick to write, in sorted key order (not marked
    /// dirty: its writer says what it changed).
    pub fn bricks_mut(&mut self) -> impl Iterator<Item = (IVec3, &mut L::Brick<T>)> {
        self.bricks
            .iter_mut()
            .map(|(k, b)| (IVec3::from_array(*k), &mut **b))
    }

    /// The bricks written since this was last asked, in sorted order.
    pub fn take_dirty(&mut self) -> Vec<IVec3> {
        std::mem::take(&mut self.dirty)
            .into_iter()
            .map(IVec3::from_array)
            .collect()
    }

    /// Takes brick `key` out whole.
    pub fn remove_brick(&mut self, key: IVec3) -> Option<Box<L::Brick<T>>> {
        self.bricks.remove(&key.to_array())
    }

    /// Puts brick `key` in whole (a brick moved from another object), in
    /// place of what was there; marked dirty.
    pub fn insert_brick(&mut self, key: IVec3, brick: Box<L::Brick<T>>) {
        self.dirty.insert(key.to_array());
        self.bricks.insert(key.to_array(), brick);
    }

    /// Keeps brick `key`, all default and marked dirty, if it is not kept:
    /// a brick to write whole (`brick_mut`).
    pub fn keep_brick(&mut self, key: IVec3) {
        if !self.bricks.contains_key(&key.to_array()) {
            self.insert_brick(key, L::empty::<T>());
        }
    }

    pub fn is_empty(&self) -> bool {
        self.bricks.is_empty()
    }

    pub fn bricks_len(&self) -> usize {
        self.bricks.len()
    }
}

/// Voxel `p`'s brick and its place there (x fastest, then y, then z).
pub fn cell_of(p: IVec3) -> ([i32; 3], usize) {
    let b = p.div_euclid(IVec3::splat(BRICK));
    let l = p.rem_euclid(IVec3::splat(BRICK));
    (
        b.to_array(),
        (l.x + l.y * BRICK + l.z * BRICK * BRICK) as usize,
    )
}

/// Surface `p`'s (the top of voxel `p`) plane brick and its place there.
pub fn column_of(p: IVec3) -> ([i32; 3], usize) {
    let (bx, lx) = (p.x.div_euclid(BRICK), p.x.rem_euclid(BRICK));
    let (by, ly) = (p.y.div_euclid(BRICK), p.y.rem_euclid(BRICK));
    ([bx, by, p.z], (lx + ly * BRICK) as usize)
}

/// A voxel's temperature over ambient (K) and the joules it gained this
/// heat tick.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Heat {
    pub theta: f32,
    pub gain: f32,
}

/// A voxel's burning: its state (0 none, 1 heating, 2 burning, 3 out), its
/// flux-time product, the fuel it has left (kg), and the heat water has
/// taken from its burning and its burning has not yet won back (J).
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Burn {
    pub state: u8,
    pub ftp: f32,
    pub fuel_kg: f32,
    pub doused_j: f32,
}

/// Liquid soaked into a voxel: one liquid (its row + 1; 0: none) and its
/// volume (m³). Pores full of one take no other.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Wet {
    pub row: u8,
    pub m3: f32,
}

/// Liquid lying on a voxel's top face: up to two liquids, the denser
/// below, each its row + 1 (0: none) and volume (m³, f64: volume is kept
/// to rounding as it flows); their temperature
/// over ambient (K), mixed; the outflow kept through the first pipe on
/// each side (m³/s); and whether it burns.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Film {
    pub lower: (u8, f64),
    pub upper: (u8, f64),
    pub theta: f32,
    pub out: [f32; 4],
    pub lit: bool,
}

/// An object's per-voxel state, beside its matter.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Layers {
    pub heat: Layer<Heat>,
    pub burn: Layer<Burn>,
    /// Liquid soaked into the voxel.
    pub wet: Layer<Wet>,
    /// Liquid lying on the voxel's top face.
    pub films: Plane<Film>,
    /// The face between `p` and `p + axis` (0 x, 1 y, 2 z) no longer joins.
    pub cracks: BTreeSet<([i32; 3], u8)>,
}

/// What a voxel held in its layers.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Held {
    pub heat: Heat,
    pub burn: Burn,
    pub wet: Wet,
    pub film: Film,
}

impl Layers {
    /// Whether nothing is kept in any layer.
    pub fn is_empty(&self) -> bool {
        self.heat.is_empty()
            && self.burn.is_empty()
            && self.wet.is_empty()
            && self.films.is_empty()
            && self.cracks.is_empty()
    }

    /// What `p` holds, taken out of every layer, and its faces' cracks
    /// gone.
    pub(crate) fn take(&mut self, p: IVec3) -> Held {
        if self.is_empty() {
            return Held::default();
        }
        let held = self.take_entries(p);
        for axis in 0..3u8 {
            self.cracks.remove(&(p.to_array(), axis));
            self.cracks.remove(&((p - unit(axis)).to_array(), axis));
        }
        held
    }

    /// What `p` holds, taken out of every layer; its faces' cracks left.
    pub(crate) fn take_entries(&mut self, p: IVec3) -> Held {
        let held = Held {
            heat: self.heat.get(p),
            burn: self.burn.get(p),
            wet: self.wet.get(p),
            film: self.films.get(p),
        };
        self.put(p, Held::default());
        held
    }

    /// Writes `held` at `p` (each entry only where it differs, so that an
    /// absent brick stays absent).
    pub(crate) fn put(&mut self, p: IVec3, held: Held) {
        if self.heat.get(p) != held.heat {
            self.heat.set(p, held.heat);
        }
        if self.burn.get(p) != held.burn {
            self.burn.set(p, held.burn);
        }
        if self.wet.get(p) != held.wet {
            self.wet.set(p, held.wet);
        }
        if self.films.get(p) != held.film {
            self.films.set(p, held.film);
        }
    }
}

/// The unit step along `axis` (0 x, 1 y, 2 z; anything else none).
pub fn unit(axis: u8) -> IVec3 {
    IVec3::AXES
        .get(usize::from(axis))
        .copied()
        .unwrap_or(IVec3::ZERO)
}

/// The face between `p` and `q` as the cracks key it (the lower voxel and
/// the axis), if they are face neighbours.
pub fn face(p: IVec3, q: IVec3) -> Option<([i32; 3], u8)> {
    let d = q - p;
    let axis = (0..3u8).find(|a| d.abs() == unit(*a))?;
    Some((p.min(q).to_array(), axis))
}

/// A voxel knocked out of an object, with what its layers held.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Dropped {
    pub at: IVec3,
    pub was: Voxel,
    pub heat: Heat,
    pub burn: Burn,
    pub wet: Wet,
    pub film: Film,
}

impl Object {
    /// Its per-voxel state.
    pub fn layers(&self) -> &Layers {
        &self.layers
    }

    /// The same to write.
    pub fn layers_mut(&mut self) -> &mut Layers {
        &mut self.layers
    }

    /// The voxels knocked out since this was last asked, each with what its
    /// layers held, in the order knocked out.
    pub fn take_dropped(&mut self) -> Vec<Dropped> {
        std::mem::take(&mut self.dropped)
    }

    /// Voxel `p` (`was`) went: what its layers held is taken out and kept
    /// as dropped. (`Object::set`'s.)
    pub(crate) fn voxel_gone(&mut self, p: IVec3, was: Voxel) {
        let Held {
            heat,
            burn,
            wet,
            film,
        } = self.layers.take(p);
        self.dropped.push(Dropped {
            at: p,
            was,
            heat,
            burn,
            wet,
            film,
        });
    }

    /// The voxels made another row while they held heat since this was
    /// last asked, each with the voxel it was, in the order made: their
    /// layers are kept, and the heat books the change in what they hold.
    pub fn take_rerowed(&mut self) -> Vec<(IVec3, Voxel)> {
        std::mem::take(&mut self.rerowed)
    }

    /// Keeps, from now, each voxel set to or from a row `rows` holds (a bit
    /// a row: row `r` is bit `r % 64` of word `r / 64`) with what it was,
    /// for `take_arrived`. The liquids watch their rows so.
    pub fn watch(&mut self, rows: [u64; 4]) {
        self.watch = rows;
    }

    /// The voxels set since this was last asked that are, or were, of a
    /// row `watch` holds, each with what it was (none: empty), in the
    /// order set. A voxel knocked out is not in it (`take_dropped`).
    pub fn take_arrived(&mut self) -> Vec<(IVec3, Option<Voxel>)> {
        std::mem::take(&mut self.arrived)
    }

    /// Voxel `p` (`was`) was set to `now`: kept if either's row is
    /// watched. (`Object::set`'s.)
    pub(crate) fn voxel_arrived(&mut self, p: IVec3, was: Option<Voxel>, now: Voxel) {
        let watched = |v: Voxel| {
            let r = usize::from(v.material.0);
            self.watch
                .get(r / 64)
                .is_some_and(|w| w >> (r % 64) & 1 == 1)
        };
        if watched(now) || was.is_some_and(watched) {
            self.arrived.push((p, was));
        }
    }

    /// Voxel `p` (`was`) was made another row: kept for the heat if it
    /// holds any. (`Object::set`'s.)
    pub(crate) fn voxel_rerowed(&mut self, p: IVec3, was: Voxel) {
        if !self.layers.heat.is_empty() && self.layers.heat.get(p) != Heat::default() {
            self.rerowed.push((p, was));
        }
    }

    /// Moves the voxel at `from` to `to`, with its coat and every layer
    /// entry (its cracks stay behind: its faces meet new neighbours).
    /// False, and nothing done, if `from` is empty, `to` is matter or they
    /// are the same.
    pub fn move_voxel(&mut self, from: IVec3, to: IVec3) -> bool {
        if from == to || self.get(from).is_none() || self.get(to).is_some() {
            return false;
        }
        let (held, coat) = (self.layers.take(from), self.coats.get(from));
        let voxel = self.put(from, None, false);
        self.put(to, voxel, false);
        self.layers.put(to, held);
        if let Some(c) = coat {
            self.coats.insert(to, c);
            self.coat_edits.push(to);
        }
        true
    }

    /// Cracks the face between `p` and `p + axis` (0 x, 1 y, 2 z): it no
    /// longer joins (`Object::loose`). False, and nothing done, unless both
    /// are matter. A crack goes when either voxel does.
    pub fn crack(&mut self, p: IVec3, axis: u8) -> bool {
        let q = p + unit(axis);
        if axis > 2 || self.get(p).is_none() || self.get(q).is_none() {
            return false;
        }
        self.layers.cracks.insert((p.to_array(), axis));
        true
    }

    /// Whether the face between `p` and `p + axis` is cracked.
    pub fn cracked(&self, p: IVec3, axis: u8) -> bool {
        self.layers.cracks.contains(&(p.to_array(), axis))
    }

    /// Whether face neighbours `p` and `q` join: both matter, `joins` says
    /// so of both, and the face between them is not cracked.
    pub fn joined(&self, (p, q): (IVec3, IVec3), joins: impl Fn(Voxel) -> bool) -> bool {
        let both = |v: Option<Voxel>| v.is_some_and(&joins);
        face(p, q).is_some() && both(self.get(p)) && both(self.get(q)) && !self.crack_between(p, q)
    }

    /// Whether the face between face neighbours `p` and `q` is cracked.
    pub(crate) fn crack_between(&self, p: IVec3, q: IVec3) -> bool {
        !self.layers.cracks.is_empty()
            && face(p, q).is_some_and(|f| self.layers.cracks.contains(&f))
    }

    /// Brick `key` was laid whole (`Object::fill`, `fill_with`): the layer
    /// entries of its cells left empty let go, unbooked (it is being built).
    pub(crate) fn brick_laid(&mut self, key: IVec3) {
        if self.layers.is_empty() {
            return;
        }
        let base = key * BRICK;
        for i in 0..CELLS as i32 {
            let p = base + IVec3::new(i % BRICK, (i / BRICK) % BRICK, i / (BRICK * BRICK));
            if self.get(p).is_none() {
                self.layers.take(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matter::MaterialId;

    /// A content contract: a layer keeps what is set where it differs from
    /// its default, and lets go of a brick left all default.
    #[test]
    fn a_layer_keeps_only_what_differs() {
        let mut l: Layer<f32> = Layer::default();
        l.set(IVec3::new(-1, 3, 9), 0.0);
        assert!(l.is_empty(), "a default makes no brick");
        l.set(IVec3::new(-1, 3, 9), 2.5);
        l.set(IVec3::new(20, 0, 0), 1.0);
        assert_eq!(
            (l.get(IVec3::new(-1, 3, 9)), l.get(IVec3::new(-2, 3, 9))),
            (2.5, 0.0)
        );
        let keys: Vec<IVec3> = l.bricks().map(|(k, _)| k).collect();
        assert_eq!(
            keys,
            vec![IVec3::new(-1, 0, 1), IVec3::new(2, 0, 0)],
            "sorted"
        );
        assert_eq!(l.take_dirty().len(), 2);
        l.set(IVec3::new(-1, 3, 9), 0.0);
        assert_eq!(l.bricks_len(), 1);
        let mut p: Plane<f32> = Plane::default();
        p.set(IVec3::new(3, 4, 100), 1.0);
        assert_eq!(
            p.brick(IVec3::new(0, 0, 100)).map(|b| b[3 + 4 * 8]),
            Some(1.0)
        );
    }

    /// A content contract: a voxel knocked out takes its layers' entries
    /// and its faces' cracks with it, into what was dropped; one made
    /// something else keeps them; one moved carries them and its coat.
    #[test]
    fn layers_go_with_their_voxel() {
        let mut o = Object::new(0.1);
        let v = Voxel::new(MaterialId(0), 0);
        let (p, q, r) = (
            IVec3::new(1, 1, 1),
            IVec3::new(2, 1, 1),
            IVec3::new(5, 5, 5),
        );
        o.set(p, Some(v));
        o.set(q, Some(v));
        let heat = Heat {
            theta: 300.0,
            gain: 2.0,
        };
        o.layers_mut().heat.set(p, heat);
        let wet = Wet { row: 1, m3: 0.001 };
        o.layers_mut().wet.set(p, wet);
        o.layers_mut().cracks.insert((p.to_array(), 0));
        o.set(p, Some(Voxel::new(MaterialId(1), 0)));
        assert_eq!(o.layers().heat.get(p), heat, "still matter: kept");
        assert!(
            o.move_voxel(p, r) && !o.move_voxel(q, r),
            "moved; not onto matter"
        );
        assert_eq!((o.layers().heat.get(r), o.layers().wet.get(r)), (heat, wet));
        assert!(
            o.layers().cracks.is_empty(),
            "its old faces' cracks stay with no voxel"
        );
        assert!(o.take_dropped().is_empty(), "a move drops nothing");
        o.set(r, None);
        let dropped = o.take_dropped();
        assert_eq!(dropped.len(), 1);
        assert_eq!(
            (dropped[0].at, dropped[0].heat, dropped[0].wet),
            (r, heat, wet)
        );
        assert!(o.layers().is_empty());
    }
}
