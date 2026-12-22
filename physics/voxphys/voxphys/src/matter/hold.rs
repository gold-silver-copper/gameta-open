//! What holds together: an object's voxels joined face to face. A piece no
//! longer joined to what holds the object up (the ground under a wall, a
//! hinge) is loose: it splits off as an object of its own.

use std::{cmp::Reverse, collections::BinaryHeap};

use glam::IVec3;

use crate::matter::{BRICK, FACES, Map, Set, Voxel, object::Object};

/// O(1) lowest-z-first voxel queue (buckets by `z - base`, growing on demand).
struct ZQueue {
    base: i32,
    min_i: usize,
    len: usize,
    buckets: Vec<Vec<IVec3>>,
}

impl ZQueue {
    fn new(start: IVec3) -> Self {
        let mut q = Self {
            base: start.z - 64,
            min_i: 64,
            len: 0,
            buckets: vec![Vec::new(); 128],
        };
        q.push(start);
        q
    }

    fn push(&mut self, p: IVec3) {
        if p.z < self.base {
            let shift = (self.base - p.z + 32) as usize;
            let mut grown = vec![Vec::new(); self.buckets.len() + shift];
            for (i, b) in std::mem::take(&mut self.buckets).into_iter().enumerate() {
                if let Some(slot) = grown.get_mut(i + shift) {
                    *slot = b;
                }
            }
            self.buckets = grown;
            self.base -= shift as i32;
            self.min_i += shift;
        }
        let idx = (p.z - self.base) as usize;
        if idx >= self.buckets.len() {
            self.buckets.resize_with(idx + 32, Vec::new);
        }
        if let Some(b) = self.buckets.get_mut(idx) {
            b.push(p);
            self.len += 1;
            if idx < self.min_i {
                self.min_i = idx;
            }
        }
    }

    fn pop(&mut self) -> Option<IVec3> {
        if self.len == 0 {
            return None;
        }
        while self.min_i < self.buckets.len() {
            if let Some(p) = self.buckets.get_mut(self.min_i).and_then(Vec::pop) {
                self.len -= 1;
                return Some(p);
            }
            self.min_i += 1;
        }
        None
    }

    fn into_vec(self) -> Vec<IVec3> {
        let mut out = Vec::with_capacity(self.len);
        for b in self.buckets {
            out.extend(b);
        }
        out
    }
}

/// Per-brick 8x8x8 bitmask set of visited voxels: 1 bit per cell, zero
/// per-voxel hashing inside a brick.
#[derive(Default)]
struct BrickSet {
    bricks: Map<IVec3, [u64; BRICK as usize]>,
}

impl BrickSet {
    fn insert(&mut self, p: IVec3) -> bool {
        let key = brick_of(p);
        let l = p - key * BRICK;
        let bit = 1u64 << (l.x + l.y * BRICK);
        let entry = self.bricks.entry(key).or_insert([0u64; BRICK as usize]);
        let Some(plane) = entry.get_mut(l.z as usize) else {
            return false;
        };
        if (*plane & bit) != 0 {
            return false;
        }
        *plane |= bit;
        true
    }

    fn contains(&self, p: IVec3) -> bool {
        let key = brick_of(p);
        let Some(planes) = self.bricks.get(&key) else {
            return false;
        };
        let l = p - key * BRICK;
        let bit = 1u64 << (l.x + l.y * BRICK);
        planes.get(l.z as usize).is_some_and(|w| (*w & bit) != 0)
    }

    fn brick(&self, key: IVec3) -> Option<&[u64; BRICK as usize]> {
        self.bricks.get(&key)
    }

    fn consume(&mut self, other: BrickSet) {
        for (key, planes) in other.bricks {
            match self.bricks.entry(key) {
                std::collections::hash_map::Entry::Vacant(v) => {
                    v.insert(planes);
                }
                std::collections::hash_map::Entry::Occupied(mut o) => {
                    for (d, s) in o.get_mut().iter_mut().zip(planes) {
                        *d |= s;
                    }
                }
            }
        }
    }
}

/// The voxels a walk for what holds goes through one by one before it
/// goes on a brick at a time (estimated: a storey's floor at 0.25 m is
/// about 25 k voxels; the walk stays exact through four of them).
pub const WALK_VOXELS: usize = 100_000;

/// A piece of an object that is no longer held up (`Object::loose`): the
/// bricks it holds whole (brick coordinates, sorted), its voxels elsewhere
/// (sorted by z, y, x), and how many voxels it has in all.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Piece {
    pub whole: Vec<IVec3>,
    pub voxels: Vec<IVec3>,
    pub len: usize,
}

impl Piece {
    /// Whether voxel `p` is the piece's (`whole` is sorted, `voxels` too).
    pub fn holds(&self, p: IVec3) -> bool {
        let key = p.div_euclid(IVec3::splat(BRICK));
        self.whole
            .binary_search_by_key(&order(key), |k| order(*k))
            .is_ok()
            || self
                .voxels
                .binary_search_by_key(&order(p), |v| order(*v))
                .is_ok()
    }

    /// Its least voxel's place in the order (or its least brick's).
    fn first(&self) -> Option<(i32, i32, i32)> {
        let v = self.voxels.first().map(|p| order(*p));
        let b = self.whole.first().map(|k| order(*k * BRICK));
        v.into_iter().chain(b).min()
    }
}

/// The order voxels and bricks are listed in: by z, then y, then x.
fn order(p: IVec3) -> (i32, i32, i32) {
    (p.z, p.y, p.x)
}

/// When two voxels sharing an uncracked face are joined: both are matter
/// that joins, and the face between them holds (`Object::loose_across`).
struct Joins<J, A> {
    joins: J,
    across: A,
}

/// What one walk found.
enum Walked {
    /// It met what holds.
    Held(BrickSet),
    /// It ran out of matter: these voxels are loose.
    Loose(BrickSet),
    /// It walked `WALK_VOXELS` without meeting what holds: these voxels,
    /// and the ones still to walk.
    Long(BrickSet, Vec<IVec3>),
}

/// What the walks so far found holds and is loose, so that no start is
/// walked twice: by voxel, and by brick where a walk went brick by brick.
#[derive(Default)]
struct Found {
    holds: BrickSet,
    apart: BrickSet,
    holds_bricks: Set<IVec3>,
    apart_bricks: Set<IVec3>,
}

/// A voxel's cell in its brick, by its place there.
fn cell(l: IVec3) -> usize {
    (l.x + l.y * BRICK + l.z * BRICK * BRICK) as usize
}

fn brick_of(p: IVec3) -> IVec3 {
    p.div_euclid(IVec3::splat(BRICK))
}

impl Found {
    fn holds(&self, p: IVec3) -> bool {
        self.holds_bricks.contains(&brick_of(p)) || self.holds.contains(p)
    }

    fn apart(&self, p: IVec3) -> bool {
        self.apart_bricks.contains(&brick_of(p)) || self.apart.contains(p)
    }
}

impl Object {
    /// The still matter is held below this layer (voxel z): its lowest
    /// layer of bricks is the bottom of the world. None if it is empty.
    pub fn bottom(&self) -> Option<i32> {
        self.brick_bounds().map(|(lo, _)| lo.z + BRICK)
    }

    /// The pieces of it no longer joined to any voxel `held` says is held
    /// up, walked from each voxel of `from` (callers pass the voxels beside
    /// what changed, and both sides of each new crack): largest first,
    /// then by their least voxel. Two voxels join when they share a face,
    /// `joins` says so of both (callers say no of liquids: a liquid
    /// carries no tension), and the face is not cracked.
    ///
    /// Each piece is walked lowest voxel first (what holds a wall up is
    /// under it), until it meets what holds or there is no more of it.
    /// After `WALK_VOXELS` voxels without meeting what holds, the walk goes
    /// on a brick at a time: two bricks join if any face across their
    /// boundary joins, and a brick holds if any voxel in it is held. A
    /// piece found loose so is loose (nothing out of it joins, nothing in
    /// it is held), and it lists the bricks it holds whole; one found held
    /// may be loose only where it shares a brick with held matter.
    pub fn loose(
        &self,
        from: &[IVec3],
        held: impl Fn(IVec3) -> bool,
        joins: impl Fn(Voxel) -> bool,
    ) -> Vec<Piece> {
        self.loose_across(from, held, joins, |_, _| true)
    }

    /// `loose`, where two voxels that share an uncracked face and both
    /// join are joined only if `across` says so of them (`p`, then the one
    /// across from it): what a face holds may depend on the matter on its
    /// two sides and on which way it faces (matter that carries nothing
    /// but its own weight holds only down, onto what it rests on).
    pub fn loose_across(
        &self,
        from: &[IVec3],
        held: impl Fn(IVec3) -> bool,
        joins: impl Fn(Voxel) -> bool,
        across: impl Fn(IVec3, IVec3) -> bool,
    ) -> Vec<Piece> {
        self.loose_across_voxels(from, held, joins, |p, _, q, _| across(p, q))
    }

    /// As `loose_across`, handing `across` the two voxels `(p, pv, q, qv)`
    /// already fetched so callers need not re-query the object.
    pub fn loose_across_voxels(
        &self,
        from: &[IVec3],
        held: impl Fn(IVec3) -> bool,
        joins: impl Fn(Voxel) -> bool,
        across: impl Fn(IVec3, Voxel, IVec3, Voxel) -> bool,
    ) -> Vec<Piece> {
        let joins = Joins { joins, across };
        let mut found = Found::default();
        let mut pieces: Vec<Piece> = Vec::new();
        for start in from {
            if !self.get(*start).is_some_and(&joins.joins)
                || found.holds(*start)
                || found.apart(*start)
            {
                continue;
            }
            match self.walk_voxels(*start, (&held, &joins), &found) {
                Walked::Held(seen) => found.holds.consume(seen),
                Walked::Loose(seen) => {
                    pieces.push(self.piece(&seen, &Set::default()));
                    found.apart.consume(seen);
                }
                Walked::Long(seen, next) => {
                    match self.walk_bricks((&seen, &next), (&held, &joins), &mut found) {
                        None => found.holds.consume(seen),
                        Some(bricks) => {
                            pieces.push(self.piece(&seen, &bricks));
                            found.apart.consume(seen);
                            found.apart_bricks.extend(bricks);
                        }
                    }
                }
            }
        }
        pieces.sort_by(|a, b| b.len.cmp(&a.len).then(a.first().cmp(&b.first())));
        pieces
    }

    /// The piece of the voxels `seen` and the bricks `bricks` (whole): a
    /// brick all of whose voxels are in `seen` is listed whole too.
    fn piece(&self, seen: &BrickSet, bricks: &Set<IVec3>) -> Piece {
        let mut whole: Vec<IVec3> = bricks.iter().copied().collect();
        let mut voxels: Vec<IVec3> = Vec::new();
        for (&key, planes) in &seen.bricks {
            if bricks.contains(&key) {
                continue;
            }
            let count: usize = planes.iter().map(|w| w.count_ones() as usize).sum();
            if count > 0 && count == self.brick_len(key) {
                whole.push(key);
                continue;
            }
            let base = key * BRICK;
            for (z, &mask_init) in planes.iter().enumerate() {
                let mut mask = mask_init;
                while mask != 0 {
                    let b = mask.trailing_zeros() as i32;
                    mask &= mask - 1;
                    voxels.push(base + IVec3::new(b & (BRICK - 1), b >> 3, z as i32));
                }
            }
        }
        voxels.sort_unstable_by_key(|p| order(*p));
        whole.sort_unstable_by_key(|k| order(*k));
        let len = voxels.len() + whole.iter().map(|k| self.brick_len(*k)).sum::<usize>();
        Piece { whole, voxels, len }
    }

    /// The walk from `start`, voxel by voxel, lowest first.
    fn walk_voxels(
        &self,
        start: IVec3,
        (held, joins): (
            &impl Fn(IVec3) -> bool,
            &Joins<impl Fn(Voxel) -> bool, impl Fn(IVec3, Voxel, IVec3, Voxel) -> bool>,
        ),
        found: &Found,
    ) -> Walked {
        let mut seen = BrickSet::default();
        seen.insert(start);
        let mut queue = ZQueue::new(start);
        let mut walked = 0;
        let has_cracks = !self.layers.cracks.is_empty();
        let mut cached_key: Option<IVec3> = None;
        let mut cached_brick: Option<&crate::matter::object::Brick> = None;
        while let Some(p) = queue.pop() {
            if held(p) || found.holds(p) {
                return Walked::Held(seen);
            }
            walked += 1;
            if walked > WALK_VOXELS {
                let mut next = queue.into_vec();
                next.push(p);
                return Walked::Long(seen, next);
            }
            let pk = brick_of(p);
            if cached_key != Some(pk) {
                cached_key = Some(pk);
                cached_brick = self.brick_at(pk);
            }
            let pl = p - pk * BRICK;
            let Some(pv) = cached_brick.and_then(|b| Voxel::unpack(b.cell(cell(pl)))) else {
                continue;
            };
            // (`p` is matter that joins: only what is across is asked.)
            for f in FACES {
                let q = p + f;
                let ql = pl + f;
                let inside = ql.x >= 0
                    && ql.x < BRICK
                    && ql.y >= 0
                    && ql.y < BRICK
                    && ql.z >= 0
                    && ql.z < BRICK;
                let qv = if inside {
                    cached_brick.and_then(|b| Voxel::unpack(b.cell(cell(ql))))
                } else {
                    self.get(q)
                };
                if let Some(qv) = qv
                    && (joins.joins)(qv)
                    && (joins.across)(p, pv, q, qv)
                    && (!has_cracks || !self.crack_between(p, q))
                    && seen.insert(q)
                {
                    queue.push(q);
                }
            }
        }
        Walked::Loose(seen)
    }

    /// The walk on from the voxels `next` still to walk (`seen` walked or
    /// met), a brick at a time, lowest first: the bricks walked, or none
    /// if it met what holds.
    fn walk_bricks(
        &self,
        (seen, next): (&BrickSet, &[IVec3]),
        (held, joins): (
            &impl Fn(IVec3) -> bool,
            &Joins<impl Fn(Voxel) -> bool, impl Fn(IVec3, Voxel, IVec3, Voxel) -> bool>,
        ),
        found: &mut Found,
    ) -> Option<Set<IVec3>> {
        let mut bricks: Set<IVec3> = next.iter().map(|p| brick_of(*p)).collect();
        let mut parent: Map<IVec3, IVec3> = Map::default();
        let mut queue: BinaryHeap<Reverse<(i32, [i32; 3])>> = bricks
            .iter()
            .map(|k| Reverse((k.z, k.to_array())))
            .collect();
        let has_cracks = !self.layers.cracks.is_empty();
        while let Some(Reverse((_, key))) = queue.pop() {
            let key = IVec3::from_array(key);
            if found.holds_bricks.contains(&key)
                || found.holds.brick(key).is_some()
                    && self.brick_voxels_at(key).any(|p| found.holds.contains(p))
                || self.brick_voxels_at(key).any(held)
            {
                // Backtrack the held chain into `found.holds_bricks` so later
                // walks hitting this chain stop immediately.
                let mut cur = Some(key);
                while let Some(k) = cur {
                    if !found.holds_bricks.insert(k) {
                        break;
                    }
                    cur = parent.get(&k).copied();
                }
                return None;
            }
            for f in FACES {
                let other = key + f;
                if !bricks.contains(&other)
                    && self.has_brick(other)
                    && self.bricks_join((key, f), seen, joins, has_cracks)
                {
                    bricks.insert(other);
                    parent.insert(other, key);
                    queue.push(Reverse((other.z, other.to_array())));
                }
            }
        }
        Some(bricks)
    }

    /// Whether brick `key` joins its neighbour across face `f`: any voxel
    /// on its side of that face joins the one across (one already walked,
    /// in `seen`, is not counted: it is in the piece).
    fn bricks_join(
        &self,
        (key, f): (IVec3, IVec3),
        seen: &BrickSet,
        joins: &Joins<impl Fn(Voxel) -> bool, impl Fn(IVec3, Voxel, IVec3, Voxel) -> bool>,
        has_cracks: bool,
    ) -> bool {
        let other = key + f;
        let (Some(a), Some(b)) = (self.brick_at(key), self.brick_at(other)) else {
            return false;
        };
        let seen_b = seen.brick(other);
        // (The face's cells on each side: the axis along `f` held at the
        // brick's last or first layer, the other two run over.)
        let axis = if f.x != 0 {
            0
        } else if f.y != 0 {
            1
        } else {
            2
        };
        let (mine, theirs) = if f.cmpgt(IVec3::ZERO).any() {
            (BRICK - 1, 0)
        } else {
            (0, BRICK - 1)
        };
        let local = |u: i32, v: i32, w: i32| match axis {
            0 => IVec3::new(w, u, v),
            1 => IVec3::new(u, w, v),
            _ => IVec3::new(u, v, w),
        };
        let base = key * BRICK;
        let other_base = other * BRICK;
        (0..BRICK * BRICK).any(|i| {
            let (u, v) = (i % BRICK, i / BRICK);
            let (l, m) = (local(u, v, mine), local(u, v, theirs));
            if let Some(planes) = seen_b
                && planes
                    .get(m.z as usize)
                    .is_some_and(|w| (*w & (1u64 << (m.x + m.y * BRICK))) != 0)
            {
                return false;
            }
            let (Some(pv), Some(qv)) = (
                Voxel::unpack(a.cell(cell(l))),
                Voxel::unpack(b.cell(cell(m))),
            ) else {
                return false;
            };
            if !(joins.joins)(pv) || !(joins.joins)(qv) {
                return false;
            }
            let (p, q) = (base + l, other_base + m);
            (joins.across)(p, pv, q, qv) && (!has_cracks || !self.crack_between(p, q))
        })
    }

    /// The voxels of matter in brick `key`.
    fn brick_voxels_at(&self, key: IVec3) -> impl Iterator<Item = IVec3> + '_ {
        let base = key * BRICK;
        let brick = self.brick_at(key);
        (0..BRICK * BRICK * BRICK).filter_map(move |i| {
            let filled = brick.is_some_and(|b| b.cell(i as usize) != 0);
            filled.then(|| base + IVec3::new(i % BRICK, (i / BRICK) % BRICK, i / (BRICK * BRICK)))
        })
    }

    /// How many voxels brick `key` holds.
    fn brick_len(&self, key: IVec3) -> usize {
        self.brick_at(key).map_or(0, |b| b.filled())
    }

    /// Takes `piece` out of it into an object of its own, in the same frame
    /// (it is placed where this one is): its whole bricks moved as bricks,
    /// its other voxels one by one, each with its coat and every layer's
    /// entries, and the cracks with both sides in the piece (a crack with
    /// one side left behind goes: that face is gone). Nothing it moves is
    /// dropped, and no edits are made of what moved whole: the caller says
    /// what changed.
    pub fn split_off(&mut self, piece: &Piece) -> Object {
        let mut out = Object::new(self.voxel_m());
        out.watch = self.watch;
        // (The voxels' bricks first: the layers' after, so that laying a
        // brick finds no layer entry to let go.)
        let mut moved = Vec::new();
        let mut edge = false;
        for key in &piece.whole {
            if self.on_brick_box_edge(*key) {
                edge = true;
            }
            if let Some(brick) = self.lift_brick(*key) {
                out.lay_lifted(*key, brick);
                moved.push(*key);
            }
        }
        if !moved.is_empty() && (edge || self.is_empty()) {
            self.rebox();
        }
        for key in &moved {
            self.move_brick_state(*key, &mut out);
        }
        self.move_coats(&moved, &mut out);
        for p in &piece.voxels {
            let (coat, held) = (self.coat(*p), self.layers.take_entries(*p));
            if let Some(v) = self.put(*p, None, false) {
                out.set(*p, Some(v));
                out.layers.put(*p, held);
                if let Some(c) = coat {
                    out.coats.insert(*p, c);
                }
            }
        }
        // (Each crack with a side moved: kept by the piece if both moved,
        // else gone.)
        if !self.layers.cracks.is_empty() {
            let cracks = std::mem::take(&mut self.layers.cracks);
            for (p, axis) in cracks {
                let (a, b) = (
                    IVec3::from_array(p),
                    IVec3::from_array(p) + crate::matter::layer::unit(axis),
                );
                match (out.get(a).is_some(), out.get(b).is_some()) {
                    (true, true) => {
                        out.layers.cracks.insert((p, axis));
                    }
                    (false, false) => {
                        self.layers.cracks.insert((p, axis));
                    }
                    _ => {}
                }
            }
        }
        out.take_edits();
        out.arrived.clear();
        out.take_coat_edits();
        out
    }

    /// The coats of bricks `moved` moved to `out` whole (their voxels
    /// already moved).
    fn move_coats(&mut self, moved: &[IVec3], out: &mut Object) {
        for key in moved {
            let Some(cells) = self.coats.remove_brick(*key) else {
                continue;
            };
            let base = *key * BRICK;
            for (i, _) in &cells {
                let i = i32::from(*i);
                self.coat_edits
                    .push(base + IVec3::new(i % BRICK, (i / BRICK) % BRICK, i / (BRICK * BRICK)));
            }
            out.coats.insert_brick(*key, cells);
            self.coat_stamp = self.coat_stamp.wrapping_add(1);
            out.coat_stamp = out.coat_stamp.wrapping_add(1);
        }
    }

    /// Brick `key`'s layer bricks moved to `out` (its voxels
    /// already moved: `split_off`).
    fn move_brick_state(&mut self, key: IVec3, out: &mut Object) {
        let (from, to) = (&mut self.layers, &mut out.layers);
        if let Some(b) = from.heat.remove_brick(key) {
            to.heat.insert_brick(key, b);
        }
        if let Some(b) = from.burn.remove_brick(key) {
            to.burn.insert_brick(key, b);
        }
        if let Some(b) = from.wet.remove_brick(key) {
            to.wet.insert_brick(key, b);
        }
        if !from.films.is_empty() {
            for z in key.z * BRICK..(key.z + 1) * BRICK {
                let plane = IVec3::new(key.x, key.y, z);
                if let Some(b) = from.films.remove_brick(plane) {
                    to.films.insert_brick(plane, b);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matter::{
        layer::{Burn, Film, Heat},
        material::{MaterialId, Voxel},
    };

    /// A wall 10 wide, 3 deep and 8 tall, standing on z = 0.
    fn wall() -> Object {
        let mut o = Object::new(0.1);
        for z in 0..8 {
            for y in 0..3 {
                for x in 0..10 {
                    o.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
                }
            }
        }
        o
    }

    fn on_the_ground(p: IVec3) -> bool {
        p.z == 0
    }

    fn all(_: Voxel) -> bool {
        true
    }

    /// The voxels beside `gone`.
    fn beside(gone: &[IVec3]) -> Vec<IVec3> {
        gone.iter().flat_map(|g| FACES.map(|f| *g + f)).collect()
    }

    /// A physical fact: a whole wall on the ground holds; cut through low
    /// across its whole length, what is above is loose, as one piece.
    #[test]
    fn a_wall_cut_through_low_lets_go_of_what_is_above() {
        let mut o = wall();
        // A hole most of the way across leaves it held at one end.
        let mut cut = Vec::new();
        for x in 0..9 {
            for y in 0..3 {
                o.set(IVec3::new(x, y, 2), None);
                cut.push(IVec3::new(x, y, 2));
            }
        }
        assert!(
            o.loose(&beside(&cut), on_the_ground, all).is_empty(),
            "held at its end"
        );
        let rest = [0, 1, 2].map(|y| IVec3::new(9, y, 2));
        for v in rest {
            o.set(v, None);
        }
        let loose = o.loose(&beside(&rest), on_the_ground, all);
        assert_eq!(loose.len(), 1);
        assert_eq!(loose[0].len, 10 * 3 * 5, "everything above the cut");
        let before = o.len();
        let piece = o.split_off(&loose[0]);
        assert_eq!((piece.len(), o.len()), (150, before - 150));
        assert!(
            o.loose(&beside(&rest), on_the_ground, all).is_empty(),
            "what is left holds"
        );
    }

    /// A physical fact: pieces joined only at an edge are apart (matter
    /// holds face to face), each loose on its own once what joined them
    /// face to face is gone.
    #[test]
    fn pieces_joined_at_an_edge_are_apart() {
        let mut o = Object::new(0.1);
        let v = Some(Voxel::new(MaterialId(0), 0));
        o.set(IVec3::new(0, 0, 5), v);
        o.set(IVec3::new(1, 1, 5), v);
        o.set(IVec3::new(1, 1, 6), v);
        let loose = o.loose(&beside(&[IVec3::new(0, 1, 5)]), on_the_ground, all);
        assert_eq!(loose.iter().map(|p| p.len).collect::<Vec<_>>(), vec![2, 1]);
    }

    /// A physical fact: a crack is a face that holds nothing, and a liquid
    /// carries no tension: a wall cracked through above its foot is loose
    /// above the crack, and so is one whose only join is a layer of
    /// liquid.
    #[test]
    fn a_crack_and_a_liquid_join_nothing() {
        let mut o = wall();
        let mut sides = Vec::new();
        for x in 0..10 {
            for y in 0..3 {
                let p = IVec3::new(x, y, 3);
                assert!(o.crack(p, 2));
                sides.extend([p, p + IVec3::Z]);
            }
        }
        let loose = o.loose(&sides, on_the_ground, all);
        assert_eq!(
            loose.iter().map(|p| p.len).collect::<Vec<_>>(),
            vec![10 * 3 * 4]
        );
        let mut o = wall();
        let liquid = MaterialId(1);
        for x in 0..10 {
            for y in 0..3 {
                o.set(IVec3::new(x, y, 3), Some(Voxel::new(liquid, 0)));
            }
        }
        let solid = |v: Voxel| v.material != liquid;
        let loose = o.loose(&[IVec3::new(0, 0, 4)], on_the_ground, solid);
        assert_eq!(
            loose.iter().map(|p| p.len).collect::<Vec<_>>(),
            vec![10 * 3 * 4]
        );
    }

    /// A content contract: past `WALK_VOXELS` the walk goes brick by brick,
    /// and still finds a tall block cut through at its foot loose as a
    /// whole, its bricks listed whole; and a block held at its foot held.
    #[test]
    fn a_long_walk_goes_by_bricks() {
        // 64 × 64 × 32 voxels (131 k), standing on a stub at z = 0.
        let mut o = Object::new(0.1);
        let v = Voxel::new(MaterialId(0), 0);
        for z in 1..33 {
            for y in 0..64 {
                for x in 0..64 {
                    o.set(IVec3::new(x, y, z), Some(v));
                }
            }
        }
        o.set(IVec3::new(5, 5, 0), Some(v));
        let held = |p: IVec3| p.z == 0;
        assert!(
            o.loose(&[IVec3::new(30, 30, 32)], held, all).is_empty(),
            "on its stub"
        );
        o.set(IVec3::new(5, 5, 0), None);
        let loose = o.loose(&[IVec3::new(5, 5, 1)], held, all);
        assert_eq!(loose.len(), 1);
        assert_eq!(loose[0].len, 64 * 64 * 32);
        assert!(!loose[0].whole.is_empty(), "walked by bricks");
        let n = loose[0].len;
        let piece = o.split_off(&loose[0]);
        assert_eq!((piece.len(), o.len()), (n, 0));
    }

    /// A content contract: what is split off takes its coats, every layer's
    /// entries and the cracks within it, by whole bricks and by voxels;
    /// a crack across the cut goes; nothing is dropped.
    #[test]
    fn split_off_moves_coats_and_every_layer() {
        let mut o = Object::new(0.1);
        let v = Voxel::new(MaterialId(0), 0);
        // Bricks (0..2, 0, 0..2) full, and one voxel more beyond.
        for z in 0..16 {
            for y in 0..8 {
                for x in 0..16 {
                    o.set(IVec3::new(x, y, z), Some(v));
                }
            }
        }
        o.set(IVec3::new(16, 0, 0), Some(v));
        o.take_dropped();
        let (deep, edge, out) = (
            IVec3::new(3, 3, 3),
            IVec3::new(16, 0, 0),
            IVec3::new(0, 0, 8),
        );
        let heat = Heat {
            theta: 400.0,
            gain: 1.0,
        };
        let burn = Burn {
            state: 2,
            ftp: 1.0,
            fuel_kg: 0.5,
            doused_j: 0.0,
        };
        let film = Film {
            lower: (3, 0.001),
            theta: 5.0,
            ..Film::default()
        };
        let wet = crate::matter::layer::Wet { row: 3, m3: 0.002 };
        for p in [deep, edge] {
            o.lay_coat(p, MaterialId(2), 0.3);
            o.layers_mut().heat.set(p, heat);
            o.layers_mut().burn.set(p, burn);
            o.layers_mut().wet.set(p, wet);
            o.layers_mut().films.set(p, film);
        }
        o.layers_mut().heat.set(out, heat);
        assert!(o.crack(deep, 0) && o.crack(IVec3::new(15, 0, 0), 0) && o.crack(out, 0));
        assert!(o.crack(IVec3::new(0, 0, 7), 2), "across the cut");
        // The lower layer of bricks whole, and the voxel beyond.
        let piece = Piece {
            whole: vec![IVec3::new(0, 0, 0), IVec3::new(1, 0, 0)],
            voxels: vec![edge],
            len: 1024 + 1,
        };
        let cut = o.split_off(&piece);
        assert_eq!((cut.len(), o.len()), (1025, 1024));
        for p in [deep, edge] {
            assert_eq!(cut.coat(p).and_then(|c| c.laid), Some((MaterialId(2), 0.3)));
            let l = cut.layers();
            assert_eq!(
                (l.heat.get(p), l.burn.get(p), l.wet.get(p)),
                (heat, burn, wet)
            );
            assert_eq!(l.films.get(p), film);
        }
        assert!(
            cut.cracked(deep, 0) && cut.cracked(IVec3::new(15, 0, 0), 0),
            "within it"
        );
        assert!(
            o.cracked(out, 0) && o.layers().heat.get(out) == heat,
            "left as it was"
        );
        assert_eq!(o.layers().cracks.len(), 1);
        assert!(o.coats().is_empty() && o.layers().wet.is_empty() && o.layers().films.is_empty());
        assert!(o.take_dropped().is_empty() && cut.layers().cracks.len() == 2);
        assert_eq!(
            o.brick_bounds(),
            Some((IVec3::new(0, 0, 8), IVec3::new(16, 8, 16)))
        );
    }
}
