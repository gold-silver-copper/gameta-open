//! Roofs. A roof is the lowest of a few slopes over a rectangle of walls:
//! two that rise from the long walls to a ridge, and one from each end
//! that is hipped (from the wall's top, or from part of the way up a
//! gable: a half hip). Where one slope is the lowest it is the roof, so
//! the slopes meet along ridges and hips with nothing between them, for
//! any such plan. It is built in two layers: a body under the slopes (the
//! gables' walls, and the ceiling of the storey below), and a covering of
//! tiles over them, which may hang over the walls at the eaves and verges.
//! A wide building has several such roofs side by side, with valleys
//! between them.

use glam::{Vec2, Vec3};
use gothic::stone::Builder;

/// How thick the covering is, measured upright.
pub const THICK: f32 = 0.14;

/// One slope: how high it is over the walls' top, at each place on the ground.
#[derive(Clone, Copy, Debug)]
struct Slope {
    grad: Vec2,
    at: f32,
}

impl Slope {
    /// The slope that is `from` high along the line through `foot` and
    /// climbs `pitch` a metre the way `up` (a unit vector on the ground).
    fn rising(foot: Vec2, up: Vec2, pitch: f32, from: f32) -> Slope {
        Slope {
            grad: up * pitch,
            at: from - up.dot(foot) * pitch,
        }
    }

    fn height(&self, p: Vec2) -> f32 {
        self.at + self.grad.dot(p)
    }
}

/// How a roof ends at an end of its ridge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// A wall up to the ridge.
    Gable,
    /// A slope: over this part of the roof's height (1: from the walls'
    /// top, a hip; less: from part of the way up a gable, a half hip).
    Hip(f32),
}

/// How a chimney's stack sits in a roof.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seat {
    /// In one slope.
    Slope,
    /// Square on the ridge.
    Ridge,
}

/// One ridged roof over a rectangle of walls (`lo` to `hi` on the ground: x and z).
#[derive(Clone, Debug)]
pub struct Part {
    pub lo: Vec2,
    pub hi: Vec2,
    /// How far the covering hangs over the walls at the low x, the high x, the low z, the high z.
    over: [f32; 4],
    slopes: Vec<Slope>,
    /// The ridge's ends on the ground, and how high it is over the walls' top.
    pub ridge: (Vec2, Vec2),
    pub rise: f32,
}

/// The part of the convex polygon `poly` where `n·p + c` is not below 0.
pub(super) fn cut(poly: &[Vec2], n: Vec2, c: f32) -> Vec<Vec2> {
    kept(poly, |p| n.dot(p) + c)
}

/// The part of the convex polygon `poly` where `side` is not below 0.
pub(super) fn kept(poly: &[Vec2], side: impl Fn(Vec2) -> f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    for (i, &p) in poly.iter().enumerate() {
        let Some(&q) = poly.get((i + 1) % poly.len()) else {
            continue;
        };
        let (sp, sq) = (side(p), side(q));
        if sp >= 0.0 {
            out.push(p);
        }
        if (sp > 0.0 && sq < 0.0) || (sp < 0.0 && sq > 0.0) {
            out.push(p + (q - p) * (sp / (sp - sq)));
        }
    }
    out
}

/// `pts` as a face that looks the way `toward` does, each corner once.
fn facing(mut pts: Vec<Vec3>, toward: Vec3) -> Vec<Vec3> {
    pts.dedup_by(|a, b| a.distance(*b) < 1e-4);
    if pts.len() > 1
        && pts
            .first()
            .zip(pts.last())
            .is_some_and(|(a, b)| a.distance(*b) < 1e-4)
    {
        pts.pop();
    }
    let n: Vec3 = (0..pts.len())
        .filter_map(|i| Some(pts.get(i)?.cross(*pts.get((i + 1) % pts.len())?)))
        .sum();
    if n.dot(toward) < 0.0 {
        pts.reverse();
    }
    pts
}

impl Part {
    /// A roof over the walls from `lo` to `hi` whose ridge runs along x
    /// (or along z) `rise` over the walls' top, ending as `ends` say at
    /// the ridge's low and high end.
    pub fn new(lo: Vec2, hi: Vec2, along_x: bool, rise: f32, ends: [End; 2]) -> Part {
        let (axis, across) = if along_x {
            (Vec2::X, Vec2::Y)
        } else {
            (Vec2::Y, Vec2::X)
        };
        let size = hi - lo;
        let (long, half) = (size.dot(axis), (size.dot(across) * 0.5).max(0.05));
        let mut slopes = vec![
            Slope::rising(lo, across, rise / half, 0.0),
            Slope::rising(hi, -across, rise / half, 0.0),
        ];
        // A hip is as steep as the slopes beside it, or steeper on a short
        // roof: a little ridge is always left.
        let run = half.min(long * 0.5 - 0.1).max(0.05);
        let mut ridge = [lo.dot(axis), hi.dot(axis)];
        for (i, end) in ends.into_iter().enumerate() {
            let End::Hip(part) = end else {
                continue;
            };
            let part = part.clamp(0.05, 1.0);
            let (foot, up, inward) = if i == 0 {
                (lo, axis, 1.0)
            } else {
                (hi, -axis, -1.0)
            };
            slopes.push(Slope::rising(foot, up, rise / run, rise * (1.0 - part)));
            if let Some(r) = ridge.get_mut(i) {
                *r += inward * run * part;
            }
        }
        let middle = (lo + hi).dot(across) * 0.5;
        let at = |u: f32| axis * u + across * middle;
        Part {
            lo,
            hi,
            over: [0.0; 4],
            slopes,
            ridge: (at(ridge[0]), at(ridge[1])),
            rise,
        }
    }

    /// The same with its covering hung over the walls: at the low x, the high x, the low z, the high z.
    pub fn over(mut self, over: [f32; 4]) -> Part {
        self.over = over;
        self
    }

    /// How high the roof's body is at `p`, over the walls' top.
    pub fn height(&self, p: Vec2) -> f32 {
        self.slopes
            .iter()
            .map(|s| s.height(p))
            .fold(f32::MAX, f32::min)
    }

    /// Which slope is the roof at `p`.
    fn lowest(&self, p: Vec2) -> usize {
        self.slopes
            .iter()
            .map(|s| s.height(p))
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |(i, _)| i)
    }

    /// The ground from `lo` to `hi` (this roof's with its overhang), and whether `p` is on it.
    fn ground(&self) -> (Vec2, Vec2) {
        (
            self.lo - Vec2::new(self.over[0], self.over[2]),
            self.hi + Vec2::new(self.over[1], self.over[3]),
        )
    }

    /// The rectangle `lo` to `hi` cut into the pieces each slope is the
    /// roof over: convex, and corner to corner with each other (a corner
    /// two of them share is the same point in both).
    fn faces(&self, lo: Vec2, hi: Vec2) -> Vec<Vec<Vec2>> {
        let rect = [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)];
        let mut all: Vec<Vec<Vec2>> = Vec::new();
        for (i, s) in self.slopes.iter().enumerate() {
            let mut poly = rect.to_vec();
            for (j, o) in self.slopes.iter().enumerate() {
                if i != j {
                    poly = cut(&poly, o.grad - s.grad, o.at - s.at);
                }
            }
            for p in &mut poly {
                if let Some(q) = all.iter().flatten().find(|q| q.distance(*p) < 1e-3) {
                    *p = *q;
                }
            }
            poly.dedup();
            if poly.len() > 1 && poly.first() == poly.last() {
                poly.pop();
            }
            let area: f32 = (0..poly.len())
                .filter_map(|k| Some(poly.get(k)?.perp_dot(*poly.get((k + 1) % poly.len())?)))
                .sum();
            if poly.len() >= 3 && area.abs() > 1e-4 {
                all.push(poly);
            }
        }
        all
    }
}

/// A building's roof: its parts side by side over the walls' top at `plate`.
#[derive(Clone, Debug)]
pub struct Roof {
    pub plate: f32,
    pub parts: Vec<Part>,
}

impl Roof {
    fn part_at(&self, p: Vec2) -> Option<&Part> {
        self.parts.iter().find(|q| {
            let (lo, hi) = q.ground();
            p.cmpge(lo).all() && p.cmple(hi).all()
        })
    }

    /// How high the roof's outer face is over the place `p` on the ground.
    pub fn top(&self, p: Vec2) -> f32 {
        self.plate + self.part_at(p).map_or(0.0, |q| q.height(p) + THICK)
    }

    /// How high the highest ridge's outer face is.
    pub fn ridge(&self) -> f32 {
        self.plate + self.parts.iter().map(|p| p.rise).fold(0.0, f32::max) + THICK
    }

    /// How a stack that stands on the ground from `lo` to `hi` sits in
    /// the roof: in one slope, or square on a ridge. None when it would
    /// stand half across a ridge, a hip or a valley.
    pub fn seat(&self, lo: Vec2, hi: Vec2) -> Option<Seat> {
        let part = self.part_at((lo + hi) * 0.5)?;
        // With room round it for its flashing.
        let (a, c) = (lo - 0.2, hi + 0.2);
        if !(a.cmpge(part.lo).all() && c.cmple(part.hi).all()) {
            return None;
        }
        let corners = [a, Vec2::new(c.x, a.y), c, Vec2::new(a.x, c.y)].map(|p| part.lowest(p));
        if corners.iter().all(|&s| s == corners[0]) {
            return Some(Seat::Slope);
        }
        // On the ridge: only the two long slopes under it, as much of it on one as on the other.
        let (r0, r1) = part.ridge;
        let across = (r1 - r0).perp().normalize_or_zero();
        let mid = (lo + hi) * 0.5;
        let on = (mid - r0).dot(across).abs() < 1e-3;
        let along = |p: Vec2| (p - r0).dot(r1 - r0) / (r1 - r0).length_squared().max(1e-6);
        let within = [a, c].iter().all(|&p| (0.0..=1.0).contains(&along(p)));
        (on && within && corners.iter().all(|&s| s < 2)).then_some(Seat::Ridge)
    }

    /// Whether the stack from `lo` to `hi` stands within `reach` of a ridge.
    pub fn by_ridge(&self, lo: Vec2, hi: Vec2, reach: f32) -> bool {
        self.parts.iter().any(|part| {
            let (r0, r1) = part.ridge;
            // The nearest of the ridge to the stack's box, tried along it.
            (0..=32).any(|i| {
                let p = r0.lerp(r1, i as f32 / 32.0);
                (p - p.clamp(lo, hi)).length() <= reach
            })
        })
    }

    /// Builds it: the covering in what `b` is set to build of now, the
    /// gables in `wall`, the ceiling under it in `ceiling` (a material
    /// and its colour each).
    pub fn build(
        &self,
        b: &mut Builder,
        tiles: (u8, [u8; 3]),
        wall: (u8, [u8; 3]),
        ceiling: (u8, [u8; 3]),
    ) {
        let y = self.plate;
        for part in &self.parts {
            // The body: one closed piece under the slopes.
            let height = |p: Vec2| {
                let h = part.height(p);
                if h < 1e-4 { 0.0 } else { h }
            };
            let at = |p: Vec2, h: f32| Vec3::new(p.x, y + h, p.y);
            let (lo, hi) = (part.lo, part.hi);
            b.closed(|b| {
                for poly in part.faces(lo, hi) {
                    b.of(ceiling.0).tinted(ceiling.1);
                    b.face(&facing(
                        poly.iter().map(|&p| at(p, height(p))).collect(),
                        Vec3::Y,
                    ));
                    b.face(&facing(
                        poly.iter().map(|&p| at(p, 0.0)).collect(),
                        -Vec3::Y,
                    ));
                    b.of(wall.0).tinted(wall.1);
                    for (i, &p) in poly.iter().enumerate() {
                        let Some(&q) = poly.get((i + 1) % poly.len()) else {
                            continue;
                        };
                        // An edge along the walls: the gable over it.
                        let out = [
                            (p.x == lo.x && q.x == lo.x, -Vec3::X),
                            (p.x == hi.x && q.x == hi.x, Vec3::X),
                            (p.y == lo.y && q.y == lo.y, -Vec3::Z),
                            (p.y == hi.y && q.y == hi.y, Vec3::Z),
                        ]
                        .into_iter()
                        .find(|(on, _)| *on)
                        .map(|(_, out)| out);
                        let (hp, hq) = (height(p), height(q));
                        if let Some(out) = out
                            && (hp > 0.0 || hq > 0.0)
                        {
                            b.face(&facing(
                                vec![at(p, 0.0), at(q, 0.0), at(q, hq), at(p, hp)],
                                out,
                            ));
                        }
                    }
                }
            });
            // The covering: a slab over each slope's piece, cut upright where two meet.
            b.of(tiles.0).tinted(tiles.1);
            let (lo, hi) = part.ground();
            for poly in part.faces(lo, hi) {
                let top: Vec<Vec3> = poly
                    .iter()
                    .map(|&p| at(p, part.height(p) + THICK))
                    .collect();
                b.prism(&top, -Vec3::Y * THICK);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hip, a half hip and a gable: each slope is the roof where it is
    /// the lowest, the pieces cover the walls once, and the ridge is where
    /// the long slopes meet.
    #[test]
    fn the_slopes_cover_the_walls_once() {
        for ends in [
            [End::Gable, End::Gable],
            [End::Hip(1.0), End::Hip(1.0)],
            [End::Hip(0.4), End::Gable],
        ] {
            for (lo, hi, along_x) in [
                (Vec2::new(0.0, -0.4), Vec2::new(7.0, 11.0), false),
                (Vec2::new(0.0, 0.0), Vec2::new(14.0, 9.0), true),
                (Vec2::new(1.0, 2.0), Vec2::new(9.0, 10.0), true),
            ] {
                let part = Part::new(lo, hi, along_x, 4.0, ends).over([0.0, 0.0, 0.3, 0.0]);
                let (a, c) = part.ground();
                let area: f32 = part
                    .faces(a, c)
                    .iter()
                    .map(|poly| {
                        (0..poly.len())
                            .filter_map(|k| {
                                Some(poly.get(k)?.perp_dot(*poly.get((k + 1) % poly.len())?))
                            })
                            .sum::<f32>()
                            .abs()
                            * 0.5
                    })
                    .sum();
                let whole = (c - a).x * (c - a).y;
                assert!((area - whole).abs() < 1e-2, "{ends:?}: {area} of {whole}");
                let (r0, r1) = part.ridge;
                for p in [r0, r1, (r0 + r1) * 0.5] {
                    assert!(
                        (part.height(p) - 4.0).abs() < 1e-3,
                        "{ends:?}: the ridge at {p}"
                    );
                }
                for p in [lo, hi, Vec2::new(lo.x, hi.y), Vec2::new(hi.x, lo.y)] {
                    assert!(part.height(p).abs() < 1e-3, "{ends:?}: the corner at {p}");
                }
            }
        }
    }
}
