use glam::Vec2;

/// A box along the axes: from `lo` to `hi`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub lo: Vec2,
    pub hi: Vec2,
}

impl Rect {
    /// The square of half-side `reach` round `p`.
    pub fn around(p: Vec2, reach: f32) -> Rect {
        Rect {
            lo: p - reach,
            hi: p + reach,
        }
    }

    /// The smallest box holding every point; `None` for no points.
    pub fn of(points: impl IntoIterator<Item = Vec2>) -> Option<Rect> {
        points.into_iter().fold(None, |b: Option<Rect>, p| {
            Some(b.map_or(Rect { lo: p, hi: p }, |b| Rect {
                lo: b.lo.min(p),
                hi: b.hi.max(p),
            }))
        })
    }

    pub fn centre(&self) -> Vec2 {
        (self.lo + self.hi) * 0.5
    }

    /// Whether `p` is in it: its low edges are, its high edges are not, so
    /// boxes that tile the plane hold each point once.
    pub fn contains(&self, p: Vec2) -> bool {
        p.cmpge(self.lo).all() && p.cmplt(self.hi).all()
    }

    /// The box with every edge moved out by `d` (in, when negative).
    pub fn grown(&self, d: f32) -> Rect {
        Rect {
            lo: self.lo - d,
            hi: self.hi + d,
        }
    }

    /// Whether the two share ground (more than an edge or a corner).
    pub fn overlaps(&self, o: &Rect) -> bool {
        let (lo, hi) = (self.lo.max(o.lo), self.hi.min(o.hi));
        (hi - lo).min_element() > 0.0
    }

    /// The ground the two share: a box with `lo` past `hi` somewhere when
    /// they share none.
    pub fn clipped(&self, o: &Rect) -> Rect {
        Rect {
            lo: self.lo.max(o.lo),
            hi: self.hi.min(o.hi),
        }
    }

    /// How far `p` is from it (0 inside).
    pub fn distance(&self, p: Vec2) -> f32 {
        p.distance(p.clamp(self.lo, self.hi))
    }

    /// Whether it holds no point: as [`Rect::contains`] has it, a low edge
    /// at or past its high edge (a box from a point to itself holds nothing).
    pub fn is_empty(&self) -> bool {
        self.lo.cmpge(self.hi).any()
    }

    /// Whether every edge is a number (an infinite edge is not one).
    pub fn is_finite(&self) -> bool {
        self.lo.is_finite() && self.hi.is_finite()
    }
}
