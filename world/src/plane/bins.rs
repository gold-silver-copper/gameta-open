use crate::plane::Rect;
use glam::Vec2;

/// Things filed by the ground they touch, so a question looks only at those
/// near it: a grid of square bins over an area, each holding the numbers of
/// the things whose box touches it.
///
/// A thing or a question that reaches past the area is filed under, or
/// asked of, the bins at its edge, so nothing is ever missed; only what lies
/// inside the area is sorted finely. The grid has at most [`Bins::MOST`]
/// bins a side (1024 x 1024: about 24 MB of empty bins at most): a larger
/// area gets larger bins.
#[derive(Clone, Debug)]
pub struct Bins {
    lo: Vec2,
    /// Metres a side of one bin.
    size: f32,
    pub(crate) columns: usize,
    pub(crate) rows: usize,
    bins: Vec<Vec<u32>>,
}

/// One bin for everything, until bins over an area replace it.
impl Default for Bins {
    fn default() -> Bins {
        Bins::new(Rect::around(Vec2::ZERO, 0.0), 0.0)
    }
}

impl Bins {
    /// The most bins along a side.
    pub const MOST: usize = 1024;

    /// Empty bins of `size` metres over `area`. An area or size that is not a
    /// number, or not positive, gives a single bin.
    pub fn new(area: Rect, size: f32) -> Bins {
        let span = area.hi - area.lo;
        let good = area.is_finite() && span.min_element() > 0.0 && size > 0.0 && size.is_finite();
        let (lo, size) = if good {
            (area.lo, size.max(span.max_element() / Self::MOST as f32))
        } else {
            (Vec2::ZERO, f32::INFINITY)
        };
        let count = |s: f32| ((s / size).ceil() as usize).clamp(1, Self::MOST);
        let (columns, rows) = if good {
            (count(span.x), count(span.y))
        } else {
            (1, 1)
        };
        Bins {
            lo,
            size,
            columns,
            rows,
            bins: vec![Vec::new(); columns * rows],
        }
    }

    /// The column and row of the bin holding `p`, kept to the grid. A
    /// coordinate that is not a number counts as the low edge.
    fn bin(&self, p: Vec2) -> (usize, usize) {
        let g = ((p - self.lo) / self.size).floor();
        // (`as` takes NaN to 0 and holds the rest inside usize.)
        let keep = |v: f32, n: usize| (v.max(0.0) as usize).min(n - 1);
        (keep(g.x, self.columns), keep(g.y, self.rows))
    }

    fn cells(&self, area: Rect) -> impl Iterator<Item = usize> + '_ {
        let ((i0, j0), (i1, j1)) = (self.bin(area.lo), self.bin(area.hi));
        (j0..=j1).flat_map(move |j| (i0..=i1).map(move |i| j * self.columns + i))
    }

    /// Files thing `id` under every bin its box `area` touches.
    pub fn add(&mut self, area: Rect, id: u32) {
        let ((i0, j0), (i1, j1)) = (self.bin(area.lo), self.bin(area.hi));
        for j in j0..=j1 {
            for i in i0..=i1 {
                if let Some(bin) = self.bins.get_mut(j * self.columns + i) {
                    bin.push(id);
                }
            }
        }
    }

    /// Takes every thing out.
    pub fn clear(&mut self) {
        self.bins.iter_mut().for_each(Vec::clear);
    }

    /// The things filed under the bin holding `p` (some may not reach `p`
    /// itself: the caller checks).
    pub fn at(&self, p: Vec2) -> &[u32] {
        let (i, j) = self.bin(p);
        self.bins
            .get(j * self.columns + i)
            .map_or(&[], Vec::as_slice)
    }

    /// Every thing filed under a bin the box `area` touches, each once, in
    /// order.
    pub fn near(&self, area: Rect) -> Vec<u32> {
        let mut out: Vec<u32> = self
            .cells(area)
            .filter_map(|c| self.bins.get(c))
            .flatten()
            .copied()
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}
