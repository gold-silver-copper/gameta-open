//! Rivers derived from the land, at two scales, for an endless world.
//!
//! Each level is a lattice of nodes (`crate::terrain::drain`: rows offset like
//! bricks, each node with six neighbours, so no two streams cross), with
//! the land's height at each. A node drains the steepest way down to a
//! lower neighbour (or is a sink: a lake, or the sea). How much water a
//! node carries is counted from the nodes that drain into it, up to
//! [`CAP`], so every node's answer depends only on its neighbourhood and
//! two chunks built apart agree at their border. The segments from each
//! node to the one below are the rivers; the terrain is then carved down
//! to them (see `world.rs`).
//!
//! Nodes are kept per thread: the same node is asked for by every vertex
//! near it. And a sample reads the 5 x 5 nodes about it, which its
//! neighbours read too (a cell is hundreds of metres; samples are metres
//! apart), so each cell's block of nodes is kept as a whole for the next
//! sample, not looked up again node by node.

use glam::Vec2;
use seed::{Fractal, Noise};
use std::cell::RefCell;
use std::rc::Rc;
use crate::terrain::drain::{self, Basin, Drain, Lattice};

/// How far upstream the water is counted: a node with this many above it
/// carries the most. Valleys and lakes grow with the square root of the
/// water (hydraulic geometry: a channel's width goes as the square root of
/// what it carries), counted from the whole catchment, so they widen
/// steadily to the sea and never narrow downstream. Over worlds 1 to 4,
/// 0.4% of the big rivers' nodes and 2.6% of the side streams' reach the
/// cap; 32 is the 99th percentile of the catchments.
const CAP: u32 = 32;
/// Nodes kept per thread and level (the oldest forgotten first).
const MEMO: usize = 60_000;
/// Blocks kept per thread: the last few cells' 5 x 5 nodes, for the major
/// and the minor rivers and the major ones the minor nodes' heights read.
const BLOCKS: usize = 8;

#[derive(Clone, Copy, Debug, Default)]
pub struct Node {
    pub pos: Vec2,
    pub z: f32,
    /// The node this one drains into; None for a sink.
    pub down: Option<(i32, i32)>,
    /// Water carried: 1 for a spring, more for each node above, up to [`CAP`].
    pub acc: f32,
}

/// The nodes of the 5 x 5 about a node, each with the node it drains into
/// (none for a sink), in [`Level::around`]'s order.
type Block = [(Node, Option<Node>); AROUND];

/// The blocks a thread keeps, newest first, by the node they are about.
type Blocks = Vec<((u32, u8, i32, i32), Block)>;

/// The levels' water kept on a thread, each by its world's seed and its
/// level's id, each in a store of its own (a level's heights may read
/// another level's water while its own is held).
type Kept = Vec<((u32, u8), Rc<RefCell<Drain>>)>;

/// The most levels' water a thread keeps (the oldest forgotten first).
const LEVELS: usize = 8;

thread_local! {
    static DRAINS: RefCell<Kept> = const { RefCell::new(Vec::new()) };
    /// The blocks last read, newest first, by the node they are about.
    static MEMO_BLOCKS: RefCell<Blocks> = const { RefCell::new(Vec::new()) };
}

/// One level of the network: its spacing and how a node's height is found.
pub struct Level<'a> {
    pub seed: u32,
    pub id: u8,
    pub cell: f32,
    pub height: &'a dyn Fn(Vec2) -> f32,
}

/// A level's land, as the water sees it: it runs the steepest way down.
impl Basin for Level<'_> {
    fn height(&self, at: Vec2) -> f32 {
        (self.height)(at)
    }

    fn pull(&self, from: &drain::Node, to: &drain::Node, _k: usize) -> f32 {
        (from.z - to.z) / from.at.distance(to.at).max(1.0)
    }
}

impl Level<'_> {
    fn key(&self, i: i32, j: i32) -> (u32, u8, i32, i32) {
        (self.seed, self.id, i, j)
    }

    /// The lattice of this level's nodes, each moved up to a quarter of the
    /// spacing: under the bound at which streams could cross (0.317), and
    /// far enough under it that the thinnest triangle of the lattice keeps a
    /// fifth of a regular one's area, so no node sits almost on a stream it
    /// does not join (at 0.3, a twentieth: two valleys carved over each
    /// other).
    fn lattice(&self) -> Lattice {
        let salt = 0x0d1a_0000 + u64::from(self.id);
        Lattice::new(u64::from(self.seed), salt, self.cell, 0.25)
    }

    /// `ask` of this level's water, kept on this thread. (Water asked for
    /// while it is held, which no level's heights do, is worked out afresh.)
    fn water<T>(&self, ask: impl FnOnce(&mut Drain, &Self) -> T) -> T {
        let mine = (self.seed, self.id);
        let kept = DRAINS.with(|drains| {
            let mut drains = drains.borrow_mut();
            if let Some((_, water)) = drains.iter().find(|(key, _)| *key == mine) {
                return Rc::clone(water);
            }
            if drains.len() >= LEVELS {
                drains.remove(0);
            }
            let water = Rc::new(RefCell::new(Drain::new(self.lattice(), CAP, MEMO)));
            drains.push((mine, Rc::clone(&water)));
            water
        });
        match kept.try_borrow_mut() {
            Ok(mut water) => ask(&mut water, self),
            Err(_) => ask(&mut Drain::new(self.lattice(), CAP, MEMO), self),
        }
    }

    pub fn node(&self, i: i32, j: i32) -> Node {
        self.water(|water, level| {
            let n = water.node(level, i, j);
            Node {
                pos: n.at,
                z: n.z,
                down: water.down(level, i, j),
                acc: water.flow(level, i, j) as f32,
            }
        })
    }

    /// The block about node (`ci`, `cj`): kept from the last samples if
    /// they read it, else read node by node and kept.
    fn block(&self, ci: i32, cj: i32) -> Block {
        let key = self.key(ci, cj);
        let kept = MEMO_BLOCKS.with(|blocks| {
            let mut blocks = blocks.borrow_mut();
            let at = blocks.iter().position(|(k, _)| *k == key)?;
            let found = blocks.remove(at);
            let block = found.1;
            blocks.insert(0, found);
            Some(block)
        });
        if let Some(block) = kept {
            return block;
        }
        // (No block is borrowed while the nodes are read: a node's height
        // may read another level's blocks.)
        let mut block: Block = [(Node::default(), None); AROUND];
        for (k, slot) in block.iter_mut().enumerate() {
            let (i, j) = (ci - 2 + (k % 5) as i32, cj - 2 + (k / 5) as i32);
            let n = self.node(i, j);
            *slot = (n, n.down.map(|(di, dj)| self.node(di, dj)));
        }
        MEMO_BLOCKS.with(|blocks| {
            let mut blocks = blocks.borrow_mut();
            blocks.truncate(BLOCKS - 1);
            blocks.insert(0, (key, block));
        });
        block
    }

    /// Every stretch of river around `p` (the segments from the nodes of
    /// the 5 x 5 cells about it to the nodes below them, and the sinks), so
    /// the caller can carve the land by all of them at once: carving by the
    /// nearest alone makes a step where two stretches are equally near.
    pub fn around(&self, p: Vec2) -> [Reach; AROUND] {
        let (ci, cj) = self.lattice().nearest(p);
        // the rivers wind: distances are measured from a point pushed
        // about by smooth noise, so each straight stretch between two
        // nodes is seen as a meandering one
        let w = p / (0.4 * self.cell);
        let (seed, salt) = (u64::from(self.seed), 0x3e4d_0000 + u64::from(self.id));
        let wind = |salt: u64| Fractal::new(2).fbm(&Noise::gradient(seed, salt), w.x, w.y);
        let p = p + Vec2::new(wind(salt), wind(salt ^ 0x77)) * (0.07 * self.cell);
        let mut out = [Reach::default(); AROUND];
        for (slot, (n, below)) in out.iter_mut().zip(self.block(ci, cj)) {
            *slot = match below {
                Some(m) => {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A sample's stretches of river are the same read through the blocks
    /// kept for the cells about it as read node by node: samples hopping
    /// between cells (and levels) never read another cell's block.
    #[test]
    fn a_kept_block_is_its_nodes() {
        let height =
            |p: Vec2| (p.x * 0.004).sin() * 120.0 + (p.y * 0.003).cos() * 90.0 + p.y * 0.02;
        let levels = [
            Level {
                seed: 7,
                id: 3,
                cell: 400.0,
                height: &height,
            },
            Level {
                seed: 7,
                id: 4,
                cell: 150.0,
                height: &height,
            },
        ];
        let mut rng = seed::Rng::new(5);
        for k in 0..400 {
            let level = levels.get(k % 2).unwrap();
            let p = Vec2::new(rng.bipolar(), rng.bipolar()) * 6000.0;
            let kept = level.around(p);
            // the same stretches from the nodes themselves
            let (ci, cj) = level.lattice().nearest(p);
            for (n, r) in kept.iter().enumerate() {
                let (i, j) = (ci - 2 + (n % 5) as i32, cj - 2 + (n / 5) as i32);
                let node = level.node(i, j);
                match node.down {
                    Some((di, dj)) => {
                        let below = level.node(di, dj);
                        assert!(!r.sink, "{p}: node {n} drains, but reads as a sink");
                        let (lo, hi) = (node.z.min(below.z), node.z.max(below.z));
                        assert!(
                            (lo - 1e-3..=hi + 1e-3).contains(&r.bed),
                            "{p}: node {n}'s bed {}",
                            r.bed
                        );
                        assert!(r.acc >= node.acc - 1e-3, "{p}: node {n}'s water {}", r.acc);
                    }
                    None => {
                        assert!(r.sink, "{p}: node {n} is a sink, but reads as draining");
                        assert_eq!((r.bed, r.acc), (node.z, node.acc), "{p}: sink {n}");
                    }
                }
            }
            assert_eq!(
                format!("{kept:?}"),
                format!("{:?}", level.around(p)),
                "{p}: read twice"
            );
        }
    }

    /// A level whose heights read another level's water, whatever their
    /// ids, works: each level's water is kept apart (found in W2b review:
    /// levels 0 and 4 shared one store, and the second asked for it while
    /// the first held it).
    #[test]
    fn levels_that_read_each_other_keep_their_water_apart() {
        let land = |p: Vec2| (p.x * 0.004).sin() * 120.0 + p.y * 0.02;
        let below = Level {
            seed: 9,
            id: 0,
            cell: 400.0,
            height: &land,
        };
        let carved = |p: Vec2| land(p) - below.around(p)[0].dist.min(30.0);
        for id in [1, 4, 8] {
            let above = Level {
                seed: 9,
                id,
                cell: 150.0,
                height: &carved,
            };
            for k in 0..20 {
                let n = above.node(k, -k);
                assert!(n.z.is_finite(), "level {id}: node {k}");
            }
        }
    }
}
