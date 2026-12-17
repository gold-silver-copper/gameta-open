//! The few shapes the country's dressing is made of, each of a handful of
//! flat faces: a solid turned on an upright axis (a trunk, a crown, a
//! boulder, a rick, a reed), a beam between two points (a log), a wall
//! or a bank between two feet (a field's wall, a length of corn), a
//! sheet seen from both sides (a fern's frond, a rail, a vine).

use glam::{Vec2, Vec3};
use gothic::stone::Builder;
use std::f32::consts::TAU;

/// How a turned solid ends at its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Top {
    /// Open: its top is inside something else.
    Open,
    Flat,
    /// A point this far over its foot.
    Point(f32),
}

/// A solid turned on an upright axis.
#[derive(Clone, Copy, Debug)]
pub struct Turn {
    /// Sides.
    pub n: usize,
    /// The first corner's turn, and how much more each ring is turned
    /// than the one under it.
    pub turn: f32,
    pub twist: f32,
    /// How far the axis leans, metres a metre of height.
    pub lean: Vec2,
    /// How much wider it is along the first corner's way than across it.
    pub stretch: f32,
    /// Whether its underside is closed (it is seen from below).
    pub under: bool,
    /// How far every other corner of its lowest ring hangs under the rest.
    pub hem: f32,
    pub top: Top,
}

impl Turn {
    /// An upright solid of `n` sides, its foot hidden, its top flat.
    pub fn of(n: usize, turn: f32) -> Turn {
        Turn {
            n,
            turn,
            twist: 0.0,
            lean: Vec2::ZERO,
            stretch: 1.0,
            under: false,
            hem: 0.0,
            top: Top::Flat,
        }
    }

    pub fn top(self, top: Top) -> Turn {
        Turn { top, ..self }
    }

    pub fn twist(self, twist: f32) -> Turn {
        Turn { twist, ..self }
    }

    pub fn lean(self, lean: Vec2) -> Turn {
        Turn { lean, ..self }
    }

    pub fn stretch(self, stretch: f32) -> Turn {
        Turn { stretch, ..self }
    }

    pub fn under(self) -> Turn {
        Turn {
            under: true,
            ..self
        }
    }

    pub fn hem(self, hem: f32) -> Turn {
        Turn { hem, ..self }
    }

    /// The axis at height `y` over a foot at `at`.
    pub fn axis(&self, at: Vec3, y: f32) -> Vec3 {
        at + Vec3::new(self.lean.x * y, y, self.lean.y * y)
    }

    /// The ring `k` of radius `r` at height `y` over `at`: counter-clockwise
    /// seen from above.
    fn ring(&self, at: Vec3, k: usize, y: f32, r: f32) -> Vec<Vec3> {
        let centre = self.axis(at, y);
        let (sin, cos) = self.turn.sin_cos();
        (0..self.n)
            .map(|i| {
                let a = self.twist * k as f32 - i as f32 / self.n as f32 * TAU;
                // (Stretched along the first corner's way, then turned.)
                let (x, z) = (a.cos() * r * self.stretch, a.sin() * r);
                let hang = if k == 0 && i % 2 == 1 { self.hem } else { 0.0 };
                centre + Vec3::new(x * cos - z * sin, -hang, x * sin + z * cos)
            })
            .collect()
    }

    /// Where the corners of its foot (its lowest ring, of radius `r`)
    /// are on the ground's plan when it is built at `p`.
    pub fn foot(&self, p: Vec2, r: f32) -> impl Iterator<Item = Vec2> + use<> {
        self.ring(lift(p, 0.0), 0, 0.0, r)
            .into_iter()
            .map(|v| Vec2::new(v.x, v.z))
    }

    /// Builds it from `at` up through `rings` (each a height over `at`
    /// and a radius, rising).
    pub fn build(&self, b: &mut Builder, at: Vec3, rings: &[(f32, f32)]) {
        let made: Vec<Vec<Vec3>> = rings
            .iter()
            .enumerate()
            .map(|(k, &(y, r))| self.ring(at, k, y, r))
            .collect();
        let (Some(first), Some(last)) = (made.first(), made.last()) else {
            return;
        };
        let around = |ring: &[Vec3]| -> Vec<(Vec3, Vec3)> {
            ring.iter()
                .copied()
                .zip(ring.iter().copied().cycle().skip(1))
                .collect()
        };
        if self.under {
            let middle = first.iter().sum::<Vec3>() / first.len().max(1) as f32;
            for (a, c) in around(first) {
                b.face(&[middle, c, a]);
            }
        }
        for (lo, hi) in made.iter().zip(made.iter().skip(1)) {
            for ((a, c), (ta, tc)) in around(lo).into_iter().zip(around(hi)) {
                b.quad(a, c, tc, ta);
            }
        }
        match self.top {
            Top::Open => {}
            Top::Flat => b.face(last),
            Top::Point(y) => {
                let apex = self.axis(at, y);
                for (a, c) in around(last) {
                    b.face(&[a, c, apex]);
                }
            }
        }
    }
}

/// A beam of `n` sides and radius `r` from `a` to `c`, its ends closed.
pub fn beam(b: &mut Builder, a: Vec3, c: Vec3, r: f32, n: usize) {
    let along = (c - a).normalize_or_zero();
    if along == Vec3::ZERO || n < 3 {
        return;
    }
    let side = along.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = side.cross(along);
    let ring = |at: Vec3| -> Vec<Vec3> {
        (0..n)
            .map(|i| {
                let t = i as f32 / n as f32 * TAU;
                at + (side * t.cos() + up * t.sin()) * r
            })
            .collect()
    };
    b.taper(&ring(a), &ring(c));
}

/// A flat sheet seen from both sides: its corners in order round it.
pub fn sheet(b: &mut Builder, pts: [Vec3; 4]) {
    let [p, q, r, s] = pts;
    b.quad(p, q, r, s);
    b.quad(s, r, q, p);
}

/// An upright sheet seen from both sides: its foot from `a` to `c`, its
/// top `tall` over each.
pub fn upright(b: &mut Builder, a: Vec3, c: Vec3, tall: f32) {
    sheet(b, [a, c, c + Vec3::Y * tall, a + Vec3::Y * tall]);
}

/// A wall between two feet (each under the ground), its top `tops`
/// over each foot, `thick` across.
pub fn wall(b: &mut Builder, a: Vec3, c: Vec3, tops: (f32, f32), thick: f32) {
    ridge(b, a, c, tops, thick, thick);
}

/// A bank between two feet (each under the ground), its top `tops` over
/// each foot: `thick` across at its foot and `crown` across at its top.
pub fn ridge(b: &mut Builder, a: Vec3, c: Vec3, tops: (f32, f32), thick: f32, crown: f32) {
    let along = (c - a).with_y(0.0).normalize_or_zero();
    if along == Vec3::ZERO {
        return;
    }
    let across = Vec3::new(-along.z, 0.0, along.x) * 0.5;
    let (side, over) = (across * thick, across * crown);
    let base = [a - side, a + side, c + side, c - side];
    let top = [
        a - over + Vec3::Y * tops.0,
        a + over + Vec3::Y * tops.0,
        c + over + Vec3::Y * tops.1,
        c - over + Vec3::Y * tops.1,
    ];
    b.taper(&base, &top);
}

/// The point `p` of the ground at height `y`.
pub fn lift(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}
