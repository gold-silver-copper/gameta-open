//! Things kept by the room they take, whatever their size.
//!
//! A pyramid of grids over whole-number space: cells of a side `unit` at
//! level 0, twice that at level 1, and so on. A thing goes in the finest
//! level at which its box is in at most `span` cells along each axis: a
//! face a kilometre wide is kept in no more cells than a face a metre
//! wide. Asking what meets a box goes through each level
//! from the one asked for up, and at each through no more cells than that
//! level has filled.

use std::collections::{BTreeMap, HashMap};
use std::ops::ControlFlow;

/// A box in whole-number space: its least and most corners.
pub(super) type Span<const D: usize> = ([i64; D], [i64; D]);

pub(super) struct Bins<const D: usize, T> {
    unit: i64,
    span: i64,
    cells: HashMap<(u32, [i64; D]), Vec<T>>,
    /// The filled cells of each level, in order.
    filled: BTreeMap<u32, Vec<[i64; D]>>,
}

/// The cells of a grid of `side` that the box meets, as a range on each axis.
fn range<const D: usize>((lo, hi): Span<D>, side: i64) -> Span<D> {
    (
        lo.map(|v| v.div_euclid(side)),
        hi.map(|v| v.div_euclid(side)),
    )
}

/// Every cell of a range, in order.
fn each<const D: usize>((lo, hi): Span<D>) -> impl Iterator<Item = [i64; D]> {
    let mut next = lo.iter().zip(&hi).all(|(l, h)| l <= h).then_some(lo);
    std::iter::from_fn(move || {
        let now = next?;
        let mut step = now;
        let mut carry = true;
        for ((v, l), h) in step.iter_mut().zip(&lo).zip(&hi) {
            if *v < *h {
                *v += 1;
                carry = false;
                break;
            }
            *v = *l;
        }
        next = (!carry).then_some(step);
        Some(now)
    })
}

/// How many cells a range holds (saturating).
fn count<const D: usize>((lo, hi): Span<D>) -> i64 {
    lo.iter()
        .zip(&hi)
        .fold(1i64, |n, (l, h)| n.saturating_mul((h - l + 1).max(0)))
}

/// The side of a cell at `level` of a pyramid whose finest cells are `unit`.
fn side(unit: i64, level: u32) -> i64 {
    unit.max(1).checked_shl(level).unwrap_or(i64::MAX)
}

/// The level a box is kept at in a pyramid whose finest cells are `unit`:
/// the finest at which it is in at most `span` cells along each axis.
pub(super) fn level_of<const D: usize>(unit: i64, span: i64, (lo, hi): Span<D>) -> u32 {
    let extent = lo
        .iter()
        .zip(&hi)
        .map(|(l, h)| h.saturating_sub(*l))
        .max()
        .unwrap_or(0);
    let across = (span - 1).max(1);
    (0..62)
        .find(|l| side(unit, *l).saturating_mul(across) > extent)
        .unwrap_or(62)
}

impl<const D: usize, T: Clone> Bins<D, T> {
    /// `things` kept by their boxes, each in at most `span` cells along
    /// each axis, each cell holding its things in the order given.
    pub(super) fn new(
        unit: i64,
        span: i64,
        things: impl IntoIterator<Item = (Span<D>, T)>,
    ) -> Self {
        let mut bins = Bins {
            unit: unit.max(1),
            span,
            cells: HashMap::new(),
            filled: BTreeMap::new(),
        };
        for (span, thing) in things {
            let level = bins.level(span);
            for cell in each(range(span, bins.side(level))) {
                let kept = bins.cells.entry((level, cell)).or_default();
                if kept.is_empty() {
                    bins.filled.entry(level).or_default().push(cell);
                }
                kept.push(thing.clone());
            }
        }
        for cells in bins.filled.values_mut() {
            cells.sort_unstable();
        }
        bins
    }

    fn side(&self, level: u32) -> i64 {
        side(self.unit, level)
    }

    fn level(&self, span: Span<D>) -> u32 {
        level_of(self.unit, self.span, span)
    }

    /// What each filled cell holds that meets the box, at level `from` and
    /// every coarser one, the coarsest first (the widest things, which
    /// cover most), until `found` breaks. A thing in two cells the box meets
    /// is given twice.
    pub(super) fn meeting(
        &self,
        span: Span<D>,
        from: u32,
        mut found: impl FnMut(&[T]) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        for (&level, filled) in self.filled.range(from..).rev() {
            let (lo, hi) = range(span, self.side(level));
            let mut look = |cell: [i64; D]| match self.cells.get(&(level, cell)) {
                Some(kept) => found(kept),
                None => ControlFlow::Continue(()),
            };
            if count((lo, hi)) as u128 <= filled.len() as u128 {
                each((lo, hi)).try_for_each(&mut look)?;
            } else {
                let inside = |c: &[i64; D]| {
                    c.iter()
                        .zip(lo.iter().zip(&hi))
                        .all(|(v, (l, h))| l <= v && v <= h)
                };
                filled
                    .iter()
                    .copied()
                    .filter(inside)
                    .try_for_each(&mut look)?;
            }
        }
        ControlFlow::Continue(())
    }
}
