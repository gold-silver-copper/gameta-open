use crate::plane::Rect;
use glam::Vec2;

/// A box turned to face any way: `half` its half extents along `along`
/// (a unit) and across it (`along.perp()`), round `centre`. A lot, a block
/// of a town, a town's own frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turned {
    pub centre: Vec2,
    pub along: Vec2,
    pub half: Vec2,
}

impl Turned {
    /// The box with `corner` at its low corner, `along` its first side (a
    /// unit) and `size` its sides along and across.
    pub fn from_corner(corner: Vec2, along: Vec2, size: Vec2) -> Turned {
        let half = size * 0.5;
        Turned {
            centre: corner + along * half.x + along.perp() * half.y,
            along,
            half,
        }
    }

    /// `p` in the box's own frame: along and across, from its centre.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let d = p - self.centre;
        Vec2::new(d.dot(self.along), d.dot(self.along.perp()))
    }

    /// The point at `local` in the box's frame.
    pub fn world(&self, local: Vec2) -> Vec2 {
        self.centre + self.along * local.x + self.along.perp() * local.y
    }

    /// Its corners in order round it, from the low corner: low along and
    /// across, high along, then both high.
    pub fn corners(&self) -> [Vec2; 4] {
        let h = self.half;
        [
            Vec2::new(-h.x, -h.y),
            Vec2::new(h.x, -h.y),
            Vec2::new(h.x, h.y),
            Vec2::new(-h.x, h.y),
        ]
        .map(|l| self.world(l))
    }

    /// The box along the axes round it.
    pub fn bounds(&self) -> Rect {
        let [a, b, c, d] = self.corners();
        Rect {
            lo: a.min(b).min(c).min(d),
            hi: a.max(b).max(c).max(d),
        }
    }

    /// Whether `p` is in it or within `margin` of each side (edges count).
    pub fn holds(&self, p: Vec2, margin: f32) -> bool {
        let q = self.local(p).abs();
        q.x <= self.half.x + margin && q.y <= self.half.y + margin
    }

    /// How far `p` is from its edge: outside, the distance to it; inside,
    /// less than 0 by the distance to the nearest side.
    pub fn edge(&self, p: Vec2) -> f32 {
        let q = self.local(p).abs() - self.half;
        q.max(Vec2::ZERO).length() + q.max_element().min(0.0)
    }

    /// Whether the two come within `gap` of each other along every axis of
    /// either box (separating axes): with a gap of 0, whether they share
    /// ground (more than an edge or a corner); a negative gap asks that they
    /// overlap by more than it.
    pub fn meets(&self, o: &Turned, gap: f32) -> bool {
        let (a, b) = (self.corners(), o.corners());
        [self.along, self.along.perp(), o.along, o.along.perp()]
            .iter()
            .all(|&axis| {
                let span = |c: &[Vec2; 4]| {
                    c.iter()
                        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
                            let d = p.dot(axis);
                            (lo.min(d), hi.max(d))
                        })
                };
                let ((a0, a1), (b0, b1)) = (span(&a), span(&b));
                a0 < b1 + gap && b0 < a1 + gap
            })
    }
}
