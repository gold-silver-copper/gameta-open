//! Things scattered over the ground: trees, plants, rocks, stones. The
//! ground is cut into square cells and each cell has one spot: a point
//! somewhere in it and its own random generator, from the world's seed,
//! the kind of thing (a salt) and the cell. A game keeps only what it
//! decides at a spot (whether something grows there, what, how big):
//!
//! ```
//! # use world::plane::{Rect, Vec2};
//! let trees = world::scatter::Scatter::new(7, 0x7ee5, 12.0);
//! for mut spot in trees.cells(Rect::around(Vec2::ZERO, 100.0))? {
//!     if spot.dice.chance(0.3) {
//!         let height = spot.dice.range(4.0, 18.0);
//!         # let _ = (spot.at, height);
//!     }
//! }
//! # Ok::<(), world::scatter::Refused>(())
//! ```
//!
//! What a spot draws is unrelated to where it is and to what any other
//! spot draws, and draws of one spot are unrelated to each other: a
//! tree's height says nothing about its turn or its place in the cell.
//! The same seed gives the same spots in any order, from any question.

use glam::Vec2;
use crate::plane::Rect;
use seed::Rng;

/// One kind of thing scattered over the ground: one spot in every cell of
/// `size` metres, cell `(i, j)` running from `(i, j) * size`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scatter {
    seed: u64,
    salt: u64,
    size: f32,
    spread: f32,
    bounds: Rect,
}

/// One cell's spot.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    /// The cell: column and row.
    pub i: i32,
    pub j: i32,
    /// Where in the cell the spot lies.
    pub at: Vec2,
    /// The spot's own draws, for everything decided there.
    pub dice: Rng,
}

impl Scatter {
    /// The most cells a side one question may ask: 4096, at most 16.8
    /// million spots.
    pub const MOST: u32 = 4096;

    /// Spots anywhere in their cells of `size` metres, for the thing named by
    /// `salt` in the world of `seed`.
    pub fn new(seed: u64, salt: u64, size: f32) -> Scatter {
        Scatter {
            seed,
            salt,
            size,
            spread: 1.0,
            bounds: Rect::around(Vec2::ZERO, f32::INFINITY),
        }
    }

    /// Spots only inside `bounds` (a world's edge; its low edges in, its high
    /// edges out): no question, however wide, reaches past it.
    pub fn within(self, bounds: Rect) -> Scatter {
        Scatter { bounds, ..self }
    }

    /// Spots only in the middle `spread` of their cells (0 to 1: 0 at the
    /// middle, the grid of an orchard; 0.9 keeps a twentieth of a cell's
    /// side clear at each edge, so neighbours never touch).
    pub fn spread(self, spread: f32) -> Scatter {
        Scatter {
            spread: spread.clamp(0.0, 1.0),
            ..self
        }
    }

    /// Metres a side of a cell.
    pub fn size(&self) -> f32 {
        self.size
    }

    /// The square of cell `(i, j)`.
    pub fn square(&self, i: i32, j: i32) -> Rect {
        let lo = Vec2::new(i as f32, j as f32) * self.size;
        Rect {
            lo,
            hi: lo + self.size,
        }
    }

    /// The spot of cell `(i, j)`. Its point takes the generator's first two
    /// draws.
    pub fn spot(&self, i: i32, j: i32) -> Spot {
        let mut dice = Rng::new(seed::cell(self.seed, self.salt, i, j));
        let shift = Vec2::new(dice.unit(), dice.unit()) - 0.5;
        let at = (Vec2::new(i as f32, j as f32) + 0.5 + shift * self.spread) * self.size;
        Spot { i, j, at, dice }
    }

    /// The spots of the cells whose square shares ground with `area` and the
    /// scatter's bounds, row by row, but for those lying past the bounds.
    /// Every box here holds its low edges and not its high ones (as
    /// [`Rect::contains`]), so boxes that tile the plane ask each cell once:
    /// neighbouring areas never find the same spot twice. None when the area
    /// and the bounds share no ground. A spot may lie just outside the area
    /// (not the bounds): the caller keeps what it wants.
    ///
    /// Refused: an area or a cell size that is not a finite number, an area
    /// of more than [`Scatter::MOST`] cells a side, and one past the cells'
    /// numbering (an `i32` each way).
    pub fn cells(self, area: Rect) -> Result<impl Iterator<Item = Spot>, Refused> {
        if !(area.is_finite() && self.size > 0.0 && self.size.is_finite()) {
            return Err(Refused::NotANumber);
        }
        let shared = area.clipped(&self.bounds);
        let (lo, hi) = if shared.is_empty() {
            (Vec2::ONE, Vec2::ZERO)
        } else {
            (
                (shared.lo / self.size).floor(),
                (shared.hi / self.size).ceil() - 1.0,
            )
        };
        let side = (hi - lo + 1.0).max(Vec2::ZERO);
        if side.max_element() > Self::MOST as f32 {
            return Err(Refused::TooWide {
                columns: side.x,
                rows: side.y,
            });
        }
        let numbered = |v: f32| (i32::MIN as f32..i32::MAX as f32).contains(&v);
        if !(numbered(lo.min_element()) && numbered(hi.max_element())) {
            return Err(Refused::TooFar);
        }
        let (i0, j0, i1, j1) = (lo.x as i32, lo.y as i32, hi.x as i32, hi.y as i32);
        let bounds = self.bounds;
        Ok((j0..=j1)
            .flat_map(move |j| (i0..=i1).map(move |i| self.spot(i, j)))
            .filter(move |s| bounds.contains(s.at)))
    }

    /// The spots within `reach` metres of `p`, asked of the square round it
    /// as [`Scatter::cells`] asks (so not one exactly `reach` past `p` along
    /// +x or +z, on the square's high edge), and refused as it refuses.
    pub fn near(self, p: Vec2, reach: f32) -> Result<impl Iterator<Item = Spot>, Refused> {
        Ok(self
            .cells(Rect::around(p, reach))?
            .filter(move |s| s.at.distance(p) <= reach))
    }
}

/// Why a question of a [`Scatter`] was refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refused {
    /// The area or the cell size is not a finite number.
    NotANumber,
    /// The area is more cells a side than [`Scatter::MOST`]: this many.
    TooWide { columns: f32, rows: f32 },
    /// The area lies past the cells' numbering.
    TooFar,
}

/// How far two lists of numbers depend on each other, for tests of what is
/// scattered: Pearson's chi-square of their ranks in an 8 by 8 table.
/// Unrelated lists give about 49 (the table's degrees of freedom; above 120
/// once in ten million tries); one a function of the other, hundreds or
/// more. Pairs past the shorter list are not counted; no pairs give 0.
pub fn dependence(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    // Each number's eighth of the list's order.
    let eighths = |v: &[f32]| {
        let mut order: Vec<(usize, f32)> = v.iter().copied().take(n).enumerate().collect();
        order.sort_by(|x, y| x.1.total_cmp(&y.1));
        let mut eighth = vec![0; n];
        for (rank, (i, _)) in order.into_iter().enumerate() {
            if let Some(e) = eighth.get_mut(i) {
                *e = rank * 8 / n;
            }
        }
        eighth
    };
    let mut table = [[0.0f32; 8]; 8];
    for (i, j) in eighths(a).into_iter().zip(eighths(b)) {
        if let Some(cell) = table.get_mut(i).and_then(|row| row.get_mut(j)) {
            *cell += 1.0;
        }
    }
    let expected = n as f32 / 64.0;
    table
        .iter()
        .flatten()
        .map(|&seen| (seen - expected) * (seen - expected) / expected)
        .sum()
}

#[cfg(test)]
mod tests;
