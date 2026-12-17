//! The ground drawn as chunks: squares of a quadtree, finer near the eye,
//! each built off the drawing thread.
//!
//! - [`Key`] and [`Tiling`]: a square at one level of the quadtree (level 0
//!   the finest), and where the squares lie on the ground.
//! - [`select`]: which squares to draw and which to build next. A square
//!   splits when the game says the eye is near enough, but is drawn itself
//!   until all four of its children are built, so the ground has no hole
//!   and no two drawn squares overlap.
//! - [`Builds`]: builds the squares asked for on [`work::Pool`], nearest
//!   first (a camera that jumps never waits behind what it left). A build
//!   that fails (panics) is asked for again a few times and then reported;
//!   its parent stays drawn in its place.

use glam::DVec2;
use std::collections::HashMap;
use std::hash::Hash;
use work::{Done, Pool};

/// A square of the quadtree: at `level` (0 the finest, each level up twice
/// as wide), column `i` and row `j` of that level's squares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub level: u8,
    pub i: i32,
    pub j: i32,
}

impl Key {
    /// The four squares it splits into, if it is not of the finest level.
    pub fn children(self) -> Option<[Key; 4]> {
        let level = self.level.checked_sub(1)?;
        let (i, j) = (self.i.checked_mul(2)?, self.j.checked_mul(2)?);
        let (i1, j1) = (i.checked_add(1)?, j.checked_add(1)?);
        Some([(i, j), (i1, j), (i, j1), (i1, j1)].map(|(i, j)| Key { level, i, j }))
    }

    /// The square it was split from (none past level 31's numbering).
    pub fn parent(self) -> Option<Key> {
        Some(Key {
            level: self.level.checked_add(1)?,
            i: self.i >> 1,
            j: self.j >> 1,
        })
    }

    /// This square if it is at `level` or coarser, else the square at
    /// `level` it lies in.
    pub fn at_least(self, level: u8) -> Key {
        let up = level.saturating_sub(self.level).min(31);
        Key {
            level: self.level.max(level),
            i: self.i >> up,
            j: self.j >> up,
        }
    }
}

/// Where the squares lie: square `(level, i, j)` runs from `origin + (i, j)
/// * size` over `size = finest * 2^level` metres each way (x, and z as
/// `y`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tiling {
    pub origin: DVec2,
    /// Metres a side of a square of level 0.
    pub finest: f64,
}

impl Tiling {
    /// Metres a side of a square of `level`.
    pub fn size(&self, level: u8) -> f64 {
        self.finest * 2f64.powi(i32::from(level))
    }

    /// The corner of `key` with the least x and z.
    pub fn corner(&self, key: Key) -> DVec2 {
        self.origin + DVec2::new(f64::from(key.i), f64::from(key.j)) * self.size(key.level)
    }

    pub fn centre(&self, key: Key) -> DVec2 {
        self.corner(key) + DVec2::splat(self.size(key.level) * 0.5)
    }

    /// The square of `level` that holds `p` (its low edges in, its high
    /// edges out), held to `i32`'s numbering.
    pub fn key_at(&self, p: DVec2, level: u8) -> Key {
        let g = ((p - self.origin) / self.size(level)).floor();
        let keep = |v: f64| v.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
        Key {
            level,
            i: keep(g.x),
            j: keep(g.y),
        }
    }

    /// How far `p` is from `key`'s square on the ground (0 inside).
    pub fn distance(&self, key: Key, p: DVec2) -> f64 {
        let lo = self.corner(key);
        let hi = lo + DVec2::splat(self.size(key.level));
        p.distance(p.clamp(lo, hi))
    }
}

/// The squares to draw, those to build next, and every built square the
/// choice walked through.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    /// Built squares that together cover the roots' ground once (but where
    /// a root is not built yet).
    pub drawn: Vec<Key>,
    /// Squares not built that the eye wants: the unbuilt roots, and the
    /// missing children of squares that would split.
    pub wanted: Vec<Key>,
    /// Every built square walked through, drawn or split.
    pub visited: Vec<Key>,
}

/// Walks down from each of `roots`: a built square that `split` says is
/// near enough is split if all four of its children are built, and drawn
/// with its missing children wanted if not; a square not split is drawn. A
/// root not built is wanted. The game orders `wanted` (nearest first) and
/// `drawn` as it likes.
pub fn select(
    roots: impl IntoIterator<Item = Key>,
    split: impl Fn(Key) -> bool,
    built: impl Fn(Key) -> bool,
) -> Selection {
    let mut out = Selection::default();
    let mut stack: Vec<Key> = Vec::new();
    for root in roots {
        if built(root) {
            stack.push(root);
        } else {
            out.wanted.push(root);
        }
        while let Some(key) = stack.pop() {
            out.visited.push(key);
            match key.children() {
                Some(children) if split(key) => {
                    let missing: Vec<Key> =
                        children.iter().copied().filter(|&c| !built(c)).collect();
                    if missing.is_empty() {
                        stack.extend(children.iter().rev());
                    } else {
                        out.wanted.extend(missing);
                        out.drawn.push(key);
                    }
                }
                _ => out.drawn.push(key),
            }
        }
    }
    out
}

/// Builds on a [`work::Pool`], with each lost build asked for again until it
/// has failed `tries` times, and then reported.
pub struct Builds<K, T> {
    pool: Pool<K, T>,
    tries: u32,
    failed: HashMap<K, u32>,
}

/// What came of the builds since the last time.
#[derive(Debug, PartialEq)]
pub struct Taken<K, T> {
    pub built: Vec<(K, T)>,
    /// Builds that failed for the last time: never asked for again (the
    /// game draws coarser ground there and says so).
    pub given_up: Vec<K>,
}

impl<K, T> Builds<K, T>
where
    K: Eq + Hash + Clone + Send + 'static,
    T: Send + 'static,
{
    /// Builds on `pool`, a build that fails tried up to `tries` times (at
    /// least once).
    pub fn new(pool: Pool<K, T>, tries: u32) -> Builds<K, T> {
        Builds {
            pool,
            tries: tries.max(1),
            failed: HashMap::new(),
        }
    }

    /// The keys wanted now, nearest first, in place of whatever was still
    /// waiting; those given up on are left out.
    pub fn ask(&self, keys: impl IntoIterator<Item = K>) {
        let tries = self.tries;
        let failed = &self.failed;
        self.pool.ask(
            keys.into_iter()
                .filter(|k| failed.get(k).is_none_or(|&n| n < tries)),
        );
    }

    /// What has finished since the last time.
    pub fn take(&mut self) -> Taken<K, T> {
        let done = self.pool.take();
        self.sort(done)
    }

    /// Waits until nothing is waiting or being built, then takes what
    /// finished (a loading screen, a test).
    pub fn finish(&mut self) -> Taken<K, T> {
        let done = self.pool.finish();
        self.sort(done)
    }

    fn sort(&mut self, done: Vec<Done<K, T>>) -> Taken<K, T> {
        let mut taken = Taken {
            built: Vec::new(),
            given_up: Vec::new(),
        };
        for done in done {
            match done {
                Done::Built(k, t) => taken.built.push((k, t)),
                Done::Lost(k) => {
                    if self.failed(k.clone()) {
                        taken.given_up.push(k);
                    }
                }
            }
        }
        taken
    }

    /// A key built that the game could not use (its mesh did not fit, say)
    /// counts as a failed build: asked for again until it has failed
    /// `tries` times. Whether this was its last try.
    pub fn failed(&mut self, key: K) -> bool {
        let n = self.failed.entry(key).or_insert(0);
        *n += 1;
        *n == self.tries
    }

    /// How many times `key`'s build has failed (counted for as long as the
    /// builds last: a key that fails now and then is given up on in the end,
    /// its coarser square standing in).
    pub fn failures(&self, key: &K) -> u32 {
        self.failed.get(key).copied().unwrap_or(0)
    }

    /// Whether `key` was given up on.
    pub fn given_up(&self, key: &K) -> bool {
        self.failed.get(key).is_some_and(|&n| n >= self.tries)
    }

    /// Keys asked for and not built yet.
    pub fn waiting(&self) -> usize {
        self.pool.waiting()
    }

    /// Nothing is waiting or being built.
    pub fn idle(&self) -> bool {
        self.pool.idle()
    }

    /// How many threads build.
    pub fn threads(&self) -> usize {
        self.pool.threads()
    }
}
