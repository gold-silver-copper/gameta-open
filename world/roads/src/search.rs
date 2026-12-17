//! The cheapest way across a lattice.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// A point of the lattice.
pub type At = (i32, i32);

/// The lattice points `lo..=hi` a search may go to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub lo: At,
    pub hi: At,
}

/// The most lattice cells a single search may allocate (well below `u32::MAX`
/// so predecessor indices never truncate or collide with the sentinel).
const MAX_SEARCH_CELLS: usize = 16_777_216;

impl Area {
    /// The square of points within `reach` of `centre` each way.
    pub fn round((i, j): At, reach: i32) -> Area {
        Area {
            lo: (i.saturating_sub(reach), j.saturating_sub(reach)),
            hi: (i.saturating_add(reach), j.saturating_add(reach)),
        }
    }

    fn checked_width(&self) -> Option<usize> {
        side(self.lo.0, self.hi.0)
    }

    fn checked_size(&self) -> Option<usize> {
        self.checked_width()?
            .checked_mul(side(self.lo.1, self.hi.1)?)
    }

    /// How many points the area has (saturated at `usize::MAX` if wider than
    /// `usize` can count).
    pub fn size(&self) -> usize {
        self.checked_size().unwrap_or(usize::MAX)
    }

    /// Where `at` is in a list of the area's points, row by row (z, then
    /// x); None outside the area or when the area's count does not fit in
    /// `usize`.
    pub fn index(&self, at: At) -> Option<usize> {
        let inside =
            at.0 >= self.lo.0 && at.0 <= self.hi.0 && at.1 >= self.lo.1 && at.1 <= self.hi.1;
        if !inside {
            return None;
        }
        let w = self.checked_width()?;
        let n = self.checked_size()?;
        let i = usize::try_from(at.0.abs_diff(self.lo.0)).ok()?;
        let j = usize::try_from(at.1.abs_diff(self.lo.1)).ok()?;
        j.checked_mul(w)?.checked_add(i).filter(|&idx| idx < n)
    }

    fn at(&self, k: usize) -> At {
        let w = self.checked_width().unwrap_or(1).max(1);
        let (i, j) = ((k % w) as i32, (k / w) as i32);
        (self.lo.0.wrapping_add(i), self.lo.1.wrapping_add(j))
    }
}

/// How many whole numbers `lo..=hi` holds, wherever in an `i32` they are;
/// None if that count does not fit in `usize` (e.g. a full `i32` axis on
/// 32-bit).
fn side(lo: i32, hi: i32) -> Option<usize> {
    let span = i64::from(hi) - i64::from(lo) + 1;
    if span <= 0 {
        Some(0)
    } else {
        usize::try_from(span).ok()
    }
}

/// The eight steps from a point: along the lattice first, then across it.
const STEPS: [At; 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// What a step's cost may be counted in: a whole number, or a float.
pub trait Cost: Copy + PartialOrd + std::ops::Add<Output = Self> {
    const ZERO: Self;
    /// A total order (a float's `total_cmp`): how the search orders what
    /// waits, exactly.
    fn order(&self, other: &Self) -> Ordering;
    /// Checked addition: `None` if the sum overflows or is non-finite.
    fn checked_add(self, other: Self) -> Option<Self>;
}

macro_rules! whole {
    ($t:ty) => {
        impl Cost for $t {
            const ZERO: Self = 0;
            fn order(&self, other: &Self) -> Ordering {
                self.cmp(other)
            }
            fn checked_add(self, other: Self) -> Option<Self> {
                self.checked_add(other)
            }
        }
    };
}
whole!(u32);
whole!(u64);

macro_rules! float {
    ($t:ty) => {
        impl Cost for $t {
            const ZERO: Self = 0.0;
            fn order(&self, other: &Self) -> Ordering {
                self.total_cmp(other)
            }
            fn checked_add(self, other: Self) -> Option<Self> {
                let sum = self + other;
                sum.is_finite().then_some(sum)
            }
        }
    };
}
float!(f32);
float!(f64);

/// A point waiting its turn: by its way's cost and its guess, exactly, the
/// least first (an unrepresentable priority `None` waits after every
/// representable one); among equals by its place (z, then x).
struct Waiting<C> {
    key: Option<C>,
    k: usize,
}

impl<C: Cost> Ord for Waiting<C> {
    fn cmp(&self, other: &Self) -> Ordering {
        // (Reversed: the heap gives the greatest.)
        let ord = match (&other.key, &self.key) {
            (Some(o), Some(s)) => o.order(s),
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (None, None) => Ordering::Equal,
        };
        ord.then(other.k.cmp(&self.k))
    }
}

impl<C: Cost> PartialOrd for Waiting<C> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<C: Cost> PartialEq for Waiting<C> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<C: Cost> Eq for Waiting<C> {}

/// What a search found: what the cheapest way from its start to each point
/// costs, the way itself, and the goal it reached first, if any.
#[derive(Clone, Debug)]
pub struct Searched<C> {
    area: Area,
    from: usize,
    cost: Vec<Option<C>>,
    came: Vec<u32>,
    /// The goal reached (the search stops there), or None.
    pub reached: Option<At>,
}

impl<C: Cost> Searched<C> {
    /// What the cheapest way to `at` costs; None where none was found.
    pub fn cost(&self, at: At) -> Option<C> {
        self.cost.get(self.area.index(at)?).copied().flatten()
    }

    /// The cheapest way from the start to `to`, the start first; None where
    /// none was found.
    pub fn way(&self, to: At) -> Option<Vec<At>> {
        self.cost(to)?;
        let mut k = self.area.index(to)?;
        let mut way = vec![to];
        while k != self.from {
            k = *self.came.get(k).filter(|&&p| p != u32::MAX)? as usize;
            way.push(self.area.at(k));
        }
        way.reverse();
        Some(way)
    }

    /// Every point the search reached, with what its way costs.
    pub fn reached_all(&self) -> impl Iterator<Item = (At, C)> + '_ {
        self.cost
            .iter()
            .enumerate()
            .filter_map(|(k, c)| Some((self.area.at(k), (*c)?)))
    }
}

/// The cheapest ways from `from` across `area`, a step to each of a point's
/// eight neighbours costing what `step(here, there)` says (None: no step
/// there), until a point `goal` says is one is reached (then
/// [`Searched::reached`]) or everything that can be reached is.
///
/// `guess` hurries a search for a goal. The cheapest way is found if a
/// point's guess is never more than a step's cost on to a neighbour plus
/// that neighbour's guess, and a goal's guess is zero (so it is never more
/// than the cost left to a goal either); zero everywhere is always right,
/// and so is the straight-line distance to the one goal when no step costs
/// less than its length. Points wait their turn by what their way costs
/// plus their guess, exactly (however close two are), and among equals by
/// their place (z, then x), so a search is the same whatever came before
/// it. `go_on` is asked now and then: false ends the search, and it gives
/// None (as does a start outside the area).
pub fn search<C: Cost>(
    area: Area,
    from: At,
    mut step: impl FnMut(At, At) -> Option<C>,
    mut goal: impl FnMut(At) -> bool,
    mut guess: impl FnMut(At) -> C,
    mut go_on: impl FnMut() -> bool,
) -> Option<Searched<C>> {
    let n = area.checked_size().filter(|&n| n <= MAX_SEARCH_CELLS)?;
    let start = area.index(from)?;
    let mut found = Searched {
        area,
        from: start,
        cost: vec![None; n],
        came: vec![u32::MAX; n],
        reached: None,
    };
    let mut done = vec![false; n];
    if let Some(c) = found.cost.get_mut(start) {
        *c = Some(C::ZERO);
    }
    let mut heap = BinaryHeap::new();
    heap.push(Waiting {
        key: Some(C::ZERO),
        k: start,
    });
    let mut popped = 0u32;
    while let Some(Waiting { k, .. }) = heap.pop() {
        popped = popped.wrapping_add(1);
        if popped.is_multiple_of(2048) && !go_on() {
            return None;
        }
        // (A point is in the heap once for each cheaper way found to it:
        // only the first taken counts.)
        match done.get_mut(k) {
            Some(d) if !*d => *d = true,
            _ => continue,
        }
        let here = area.at(k);
        if goal(here) {
            found.reached = Some(here);
            return Some(found);
        }
        let Some(c) = found.cost.get(k).copied().flatten() else {
            continue;
        };
        for (di, dj) in STEPS {
            let (Some(nx), Some(ny)) = (here.0.checked_add(di), here.1.checked_add(dj)) else {
                continue;
            };
            let there = (nx, ny);
            let Some(m) = area.index(there) else { continue };
            if done.get(m).copied().unwrap_or(true) {
                continue;
            }
            let Some(cost) = step(here, there) else {
                continue;
            };
            let Some(next) = c.checked_add(cost) else {
                continue;
            };
            if found
                .cost
                .get(m)
                .copied()
                .flatten()
                .is_none_or(|best| next < best)
            {
                if let Some(slot) = found.cost.get_mut(m) {
                    *slot = Some(next);
                }
                if let Some(slot) = found.came.get_mut(m) {
                    *slot = k as u32;
                }
                heap.push(Waiting {
                    key: next.checked_add(guess(there)),
                    k: m,
                });
            }
        }
    }
    Some(found)
}
