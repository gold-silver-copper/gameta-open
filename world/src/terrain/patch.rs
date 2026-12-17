use std::sync::OnceLock;

/// A square window of a lattice round something that moves (a car, a
/// falling body): `side` points a side, each worked out the first time it is
/// asked for, from `&self`, so a solver that asks for the ground thousands
/// of times a step pays for each point once. When the window moves, the
/// points it still covers keep what is known of them: no step pays for the
/// whole window again.
///
/// Points are named by whole numbers along x and z; what they stand for
/// (a height, a road's every surface) and how far apart they lie are the
/// caller's.
#[derive(Debug)]
pub struct Patch<T> {
    /// The window's first point.
    start: (i64, i64),
    side: usize,
    points: Vec<OnceLock<T>>,
}

impl<T> Patch<T> {
    /// A window of `side` points a side starting at point `start`, nothing
    /// known yet.
    pub fn new(start: (i64, i64), side: usize) -> Patch<T> {
        Patch {
            start,
            side,
            points: (0..side * side).map(|_| OnceLock::new()).collect(),
        }
    }

    /// The window's first point and its side.
    pub fn window(&self) -> ((i64, i64), usize) {
        (self.start, self.side)
    }

    fn index(&self, i: i64, j: i64) -> Option<usize> {
        index(self.start, self.side, i, j)
    }

    /// Whether point `(i, j)` is in the window.
    pub fn holds(&self, i: i64, j: i64) -> bool {
        self.index(i, j).is_some()
    }

    /// Point `(i, j)`, if it is in the window and known.
    pub fn get(&self, i: i64, j: i64) -> Option<&T> {
        self.points.get(self.index(i, j)?)?.get()
    }

    /// Point `(i, j)`, worked out by `make` if it is not known yet (once:
    /// whoever asks meanwhile waits for it). None outside the window.
    pub fn get_or(&self, i: i64, j: i64, make: impl FnOnce() -> T) -> Option<&T> {
        Some(self.points.get(self.index(i, j)?)?.get_or_init(make))
    }

    /// Moves the window, if it must, so that it holds every point from
    /// `lo` to `hi` (both included): centred on them, keeping what is known
    /// of the points the old window and the new one share. A region wider
    /// than the window gets the window centred on it.
    pub fn follow(&mut self, lo: (i64, i64), hi: (i64, i64)) {
        if self.holds(lo.0, lo.1) && self.holds(hi.0, hi.1) {
            return;
        }
        // On each axis the window starts half its spare points before the
        // region: holding all of it when it fits, centred on it when not.
        let side = i128::try_from(self.side).unwrap_or(i128::MAX);
        let start_of = |lo: i64, hi: i64| {
            let (lo, hi) = (i128::from(lo), i128::from(hi));
            let start = lo + (hi - lo + 1 - side).div_euclid(2);
            i64::try_from(start.clamp(i128::from(i64::MIN), i128::from(i64::MAX))).unwrap_or(0)
        };
        let start = (start_of(lo.0, hi.0), start_of(lo.1, hi.1));
        let mut old = std::mem::take(&mut self.points);
        let (was, side) = (self.start, self.side);
        self.points = (0..side * side)
            .map(|k| {
                let (a, b) = (k % side, k / side);
                let (i, j) = (
                    start.0.saturating_add(a as i64),
                    start.1.saturating_add(b as i64),
                );
                index(was, side, i, j)
                    .and_then(|o| old.get_mut(o))
                    .map(std::mem::take)
                    .unwrap_or_default()
            })
            .collect();
        self.start = start;
    }
}

/// Where point `(i, j)` is kept in a window of `side` starting at `start`.
fn index(start: (i64, i64), side: usize, i: i64, j: i64) -> Option<usize> {
    let a = usize::try_from(i.checked_sub(start.0)?).ok()?;
    let b = usize::try_from(j.checked_sub(start.1)?).ok()?;
    (a < side && b < side).then(|| b * side + a)
}
