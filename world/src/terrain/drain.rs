//! Water on a lattice, for an endless world worked out a piece at a time.
//!
//! A [`Lattice`] of points, rows offset like bricks, each with six
//! neighbours. A point drains to one of its lower neighbours (the one the
//! [`Basin`] pulls hardest to) or nowhere (a hollow, or the sea). The
//! streams are the lattice's own edges, so two streams never cross: they
//! meet at a point and run on as one.
//!
//! How much drains through a point is counted up to a cap: the points it
//! drains from, and theirs, up to `cap` of them. A point `cap` steps
//! upstream or more already makes the count `cap`, so the count is exact
//! from the points within `cap` steps, and a piece of the world worked out
//! with that margin gets the same rivers as its neighbours. The count never
//! falls downstream.

use crate::terrain::Memo;
use glam::Vec2;

/// The points: on row `j`, point `i` stands at `((i + s) * spacing,
/// j * row)` (`s` a half on odd rows, `row` the height of the lattice's
/// equilateral triangles), moved by its jitter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lattice {
    seed: u64,
    salt: u64,
    spacing: f32,
    jitter: f32,
}

/// One point of the lattice, with the land's height there and how much it
/// holds water off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub i: i32,
    pub j: i32,
    pub at: Vec2,
    pub z: f32,
    /// [`Basin::lean`] at the point.
    pub lean: f32,
}

impl Lattice {
    /// The most a point is moved, as a share of the spacing, each way along
    /// x and along z. The streams are the edges of the lattice's triangles;
    /// no two cross while no triangle turns over. A triangle's turn (twice
    /// its signed area) is linear in each coordinate of each corner taken
    /// alone, so over the squares its corners may move in it is least at
    /// one of the 4 x 4 x 4 ways of putting each corner at a corner of its
    /// square; every one of those keeps the turn above 0 for a jitter up to
    /// about 0.317 of the spacing (the tests check the 64 at this bound,
    /// and that one turns over at 0.32). This leaves room under it.
    pub const MOST_JITTER: f32 = 0.3;

    /// Points `spacing` metres apart, each moved by up to `jitter` of the
    /// spacing (held to `0..=MOST_JITTER`) each way, by draws from `seed`
    /// and `salt`.
    pub fn new(seed: u64, salt: u64, spacing: f32, jitter: f32) -> Lattice {
        Lattice {
            seed,
            salt,
            spacing,
            jitter: jitter.clamp(0.0, Lattice::MOST_JITTER),
        }
    }

    /// Metres between the points of a row.
    pub fn spacing(&self) -> f32 {
        self.spacing
    }

    /// Metres between rows.
    pub fn row(&self) -> f32 {
        self.spacing * 0.866_025_4
    }

    /// Where point `(i, j)` stands.
    pub fn point(&self, i: i32, j: i32) -> Vec2 {
        // Two independent draws from one hash: its top 24 bits, and the 24
        // below them.
        let h = seed::cell(self.seed, self.salt, i, j);
        let jitter = (Vec2::new(seed::unit(h), seed::unit(h.rotate_left(24))) - 0.5)
            * (2.0 * self.jitter * self.spacing);
        let shift = if j.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
        Vec2::new((i as f32 + shift) * self.spacing, j as f32 * self.row()) + jitter
    }

    /// The six points round `(i, j)`, always in this order: before and
    /// after it on its row, then the two of the row before, then the two of
    /// the row after. A point at the end of the numbering (`i32`'s) has
    /// none past it: `None` in that place.
    pub fn around(i: i32, j: i32) -> [Option<(i32, i32)>; 6] {
        let s = if j.rem_euclid(2) == 1 { 0 } else { -1 };
        let at = |di: i32, dj: i32| Some((i.checked_add(di)?, j.checked_add(dj)?));
        [
            at(-1, 0),
            at(1, 0),
            at(s, -1),
            at(s + 1, -1),
            at(s, 1),
            at(s + 1, 1),
        ]
    }

    /// The point whose place before its jitter is nearest `p` (by rows,
    /// then along the row).
    pub fn nearest(&self, p: Vec2) -> (i32, i32) {
        let j = (p.y / self.row()).round() as i32;
        let shift = if j.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
        ((p.x / self.spacing - shift).round() as i32, j)
    }
}

/// The land water runs over: the game's own.
pub trait Basin {
    /// The land's height at a point of the lattice.
    fn height(&self, at: Vec2) -> f32;

    /// How much the land at a point holds water off (its hills, say), for
    /// [`Basin::pull`]: none unless the game says.
    fn lean(&self, _at: Vec2) -> f32 {
        0.0
    }

    /// How strongly water at `from` is drawn to `to`, its `k`th neighbour
    /// (as [`Lattice::around`] lists them) and lower than it: the strongest
    /// pull wins. By default, the drop.
    fn pull(&self, from: &Node, to: &Node, _k: usize) -> f32 {
        from.z - to.z
    }

    /// Whether water at `node` runs on at all (none runs on out of the sea).
    fn runs(&self, _node: &Node) -> bool {
        true
    }
}

#[derive(Clone, Copy, Debug)]
struct Slot {
    node: Node,
    down: Option<Option<(i32, i32)>>,
    flow: Option<u32>,
}

/// The water of one lattice over one basin, worked out where it is asked
/// for and kept (up to a number of points, the oldest forgotten first).
/// Every answer depends only on the lattice and the basin, never on what
/// was asked before.
#[derive(Clone, Debug)]
pub struct Drain {
    lattice: Lattice,
    cap: u32,
    kept: Memo<(i32, i32), Slot>,
}

impl Drain {
    /// The water of `lattice`, its flow counted up to `cap` (at least 1),
    /// keeping up to `most` points.
    pub fn new(lattice: Lattice, cap: u32, most: usize) -> Drain {
        Drain {
            lattice,
            cap: cap.max(1),
            kept: Memo::new(most),
        }
    }

    pub fn lattice(&self) -> &Lattice {
        &self.lattice
    }

    /// What the flow is counted up to.
    pub fn cap(&self) -> u32 {
        self.cap
    }

    fn slot(&mut self, basin: &impl Basin, i: i32, j: i32) -> Slot {
        let lattice = self.lattice;
        *self.kept.get_or_insert_with((i, j), || {
            let at = lattice.point(i, j);
            Slot {
                node: Node {
                    i,
                    j,
                    at,
                    z: basin.height(at),
                    lean: basin.lean(at),
                },
                down: None,
                flow: None,
            }
        })
    }

    fn keep(&mut self, s: Slot) {
        self.kept.insert((s.node.i, s.node.j), s);
    }

    /// Point `(i, j)`.
    pub fn node(&mut self, basin: &impl Basin, i: i32, j: i32) -> Node {
        self.slot(basin, i, j).node
    }

    /// The point `(i, j)` drains into: the lower neighbour the basin pulls
    /// hardest to (the first listed of equals), or none.
    pub fn down(&mut self, basin: &impl Basin, i: i32, j: i32) -> Option<(i32, i32)> {
        let mut s = self.slot(basin, i, j);
        if let Some(d) = s.down {
            return d;
        }
        let mut best: Option<((i32, i32), f32)> = None;
        if basin.runs(&s.node) {
            for (k, (ni, nj)) in Lattice::around(i, j)
                .into_iter()
                .enumerate()
                .filter_map(|(k, n)| Some((k, n?)))
            {
                let n = self.node(basin, ni, nj);
                if n.z < s.node.z {
                    let pull = basin.pull(&s.node, &n, k);
                    if best.is_none_or(|(_, b)| pull > b) {
                        best = Some(((ni, nj), pull));
                    }
                }
            }
        }
        let d = best.map(|(c, _)| c);
        s = self.slot(basin, i, j);
        s.down = Some(d);
        self.keep(s);
        d
    }

    /// The neighbours that drain into `(i, j)`, in [`Lattice::around`]'s
    /// order.
    pub fn ups(&mut self, basin: &impl Basin, i: i32, j: i32) -> Vec<(i32, i32)> {
        Lattice::around(i, j)
            .into_iter()
            .flatten()
            .filter(|&(ni, nj)| self.down(basin, ni, nj) == Some((i, j)))
            .collect()
    }

    /// How many points drain through `(i, j)`, itself included, counted up
    /// to the cap: from 1 at a spring to the cap.
    pub fn flow(&mut self, basin: &impl Basin, i: i32, j: i32) -> u32 {
        if let Some(f) = self.slot(basin, i, j).flow {
            return f;
        }
        // The points upstream, nearest first, within cap - 1 steps.
        let mut count = 1;
        let mut ring = vec![(i, j)];
        let mut steps = 1;
        while count < self.cap && steps < self.cap && !ring.is_empty() {
            let mut next = Vec::new();
            for &(a, b) in &ring {
                next.extend(self.ups(basin, a, b));
            }
            count = (count + next.len() as u32).min(self.cap);
            ring = next;
            steps += 1;
        }
        let mut s = self.slot(basin, i, j);
        s.flow = Some(count);
        self.keep(s);
        count
    }
}
