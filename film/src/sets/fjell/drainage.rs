//! Rivers derived from the land, at two scales, for an endless world.
//!
//! Each cell of a coarse grid holds one node at a jittered point, with the
//! land's height there. A node drains to the lowest of its eight
//! neighbours (or is a sink: a lake, or the sea). How much water a node
//! carries is counted from the nodes that drain into it, a bounded number
//! of steps upstream, so every node's answer depends only on its
//! neighbourhood and two chunks built apart agree at their border. The
//! segments from each node to the one below are the rivers; the terrain is
//! then carved down to them (see `world.rs`).
//!
//! Nodes are memoised per thread: the same node is asked for by every
//! vertex near it.

use glam::Vec2;
use seed::{Fractal, Noise, cell, unit};
use std::cell::RefCell;
use std::collections::HashMap;

/// How many steps upstream the water is counted.
const UPSTREAM: u32 = 3;
/// Nodes kept per thread before the memo starts over.
const MEMO: usize = 120_000;

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub pos: Vec2,
    pub z: f32,
    /// The cell this node drains into; None for a sink.
    pub down: Option<(i32, i32)>,
    /// Water carried: 1 for a spring, more for each node above.
    pub acc: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    pos: Vec2,
    z: f32,
    down: Option<Option<(i32, i32)>>,
    acc: Option<f32>,
}

/// A fast hasher for the memo's small integer keys.
#[derive(Default)]
struct Fx(u64);

impl std::hash::Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(u64::from(*b));
        }
    }
    fn write_u8(&mut self, i: u8) {
        self.write_u64(u64::from(i));
    }
    fn write_u32(&mut self, i: u32) {
        self.write_u64(u64::from(i));
    }
    fn write_i32(&mut self, i: i32) {
        self.write_u64(u64::from(i as u32));
    }
    fn write_u64(&mut self, i: u64) {
        self.0 = (self.0.rotate_left(5) ^ i).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

type Memo = HashMap<(u32, u8, i32, i32), Slot, std::hash::BuildHasherDefault<Fx>>;

thread_local! {
    static MEMO_NODES: RefCell<Memo> = RefCell::new(Memo::default());
}

/// One level of the network: its cell size and how a node's height is
/// found.
pub struct Level<'a> {
    pub seed: u32,
    pub id: u8,
    pub cell: f32,
    pub height: &'a dyn Fn(Vec2) -> f32,
}

impl Level<'_> {
    fn key(&self, i: i32, j: i32) -> (u32, u8, i32, i32) {
        (self.seed, self.id, i, j)
    }

    fn slot(&self, i: i32, j: i32) -> Slot {
        let key = self.key(i, j);
        if let Some(s) = MEMO_NODES.with(|m| m.borrow().get(&key).copied()) {
            return s;
        }
        let draw = |salt: u64| unit(cell(u64::from(self.seed), salt + u64::from(self.id), i, j));
        let (jx, jz) = (
            0.15 + 0.7 * draw(0x0d1a_0000),
            0.15 + 0.7 * draw(0x0d1b_0000),
        );
        let pos = Vec2::new((i as f32 + jx) * self.cell, (j as f32 + jz) * self.cell);
        let s = Slot {
            pos,
            z: (self.height)(pos),
            down: None,
            acc: None,
        };
        MEMO_NODES.with(|m| {
            let mut m = m.borrow_mut();
            if m.len() > MEMO {
                m.clear();
            }
            m.insert(key, s);
        });
        s
    }

    fn store(&self, i: i32, j: i32, s: Slot) {
        MEMO_NODES.with(|m| {
            m.borrow_mut().insert(self.key(i, j), s);
        });
    }

    fn down(&self, i: i32, j: i32) -> Option<(i32, i32)> {
        let mut s = self.slot(i, j);
        if let Some(d) = s.down {
            return d;
        }
        let mut best: Option<((i32, i32), f32)> = None;
        for dj in -1..=1 {
            for di in -1..=1 {
                if di == 0 && dj == 0 {
                    continue;
                }
                let n = self.slot(i + di, j + dj);
                // the steepest way down, not just the lowest neighbour
                let drop = (s.z - n.z) / s.pos.distance(n.pos).max(1.0);
                if drop > 0.0 && best.is_none_or(|(_, b)| drop > b) {
                    best = Some(((i + di, j + dj), drop));
                }
            }
        }
        let d = best.map(|(c, _)| c);
        s.down = Some(d);
        self.store(i, j, s);
        d
    }

    fn acc_depth(&self, i: i32, j: i32, depth: u32) -> f32 {
        if depth == UPSTREAM
            && let Some(a) = self.slot(i, j).acc
        {
            return a;
        }
        let mut a = 1.0;
        if depth > 0 {
            for dj in -1..=1 {
                for di in -1..=1 {
                    if (di != 0 || dj != 0) && self.down(i + di, j + dj) == Some((i, j)) {
                        a += self.acc_depth(i + di, j + dj, depth - 1);
                    }
                }
            }
        } else {
            // beyond the counted reach, assume a typical catchment
            a += 1.5;
        }
        if depth == UPSTREAM {
            let mut s = self.slot(i, j);
            s.acc = Some(a);
            self.store(i, j, s);
        }
        a
    }

    pub fn node(&self, i: i32, j: i32) -> Node {
        let s = self.slot(i, j);
        Node {
            pos: s.pos,
            z: s.z,
            down: self.down(i, j),
            acc: self.acc_depth(i, j, UPSTREAM),
        }
    }

    /// Every stretch of river around `p` (the segments from the nodes of
    /// the 5 x 5 cells about it to the nodes below them, and the sinks), so
    /// the caller can carve the land by all of them at once: carving by the
    /// nearest alone makes a step where two stretches are equally near.
    pub fn around(&self, p: Vec2) -> [Reach; AROUND] {
        let ci = (p.x / self.cell).floor() as i32;
        let cj = (p.y / self.cell).floor() as i32;
        // the rivers wind: distances are measured from a point pushed
        // about by smooth noise, so each straight stretch between two
        // nodes is seen as a meandering one
        let w = p / (0.4 * self.cell);
        let (seed, salt) = (u64::from(self.seed), 0x3e4d_0000 + u64::from(self.id));
        let wind = |salt: u64| Fractal::new(2).fbm(&Noise::gradient(seed, salt), w.x, w.y);
        let p = p + Vec2::new(wind(salt), wind(salt ^ 0x77)) * (0.07 * self.cell);
        let mut out = [Reach::default(); AROUND];
        for (k, slot) in out.iter_mut().enumerate() {
            let (i, j) = (ci - 2 + (k % 5) as i32, cj - 2 + (k / 5) as i32);
            let n = self.node(i, j);
            *slot = match n.down {
                Some((di, dj)) => {
                    let m = self.node(di, dj);
                    let ab = m.pos - n.pos;
                    let len2 = ab.length_squared().max(1e-3);
                    let t = ((p - n.pos).dot(ab) / len2).clamp(0.0, 1.0);
                    Reach {
                        dist: p.distance(n.pos + ab * t),
                        bed: n.z + (m.z - n.z) * t,
                        // the water grows toward the lower node
                        acc: n.acc + (m.acc - n.acc).max(0.0) * t,
                        sink: false,
                    }
                }
                None => Reach {
                    dist: p.distance(n.pos),
                    bed: n.z,
                    acc: n.acc,
                    sink: true,
                },
            };
        }
        out
    }
}

/// How many stretches of river `Level::around` gives.
pub const AROUND: usize = 25;

/// A stretch of river seen from a point.
#[derive(Clone, Copy, Debug, Default)]
pub struct Reach {
    /// How far the point is from it.
    pub dist: f32,
    /// The bed's height at its nearest point.
    pub bed: f32,
    /// The water it carries there.
    pub acc: f32,
    /// A basin the water can't leave (a lake), not a flowing stretch.
    pub sink: bool,
}
