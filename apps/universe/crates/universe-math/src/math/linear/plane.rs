//! A plane of numbers drawn on the stage, for the branch's pictures: where a point of the
//! plane falls, its grid and axes, and arrows from one point to another.

use crate::{Anchor, Rgb, Stage, ink};

/// A plane drawn on the stage: its origin's place, stage units a unit, and how far it reaches
/// either way.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Plane {
    pub mid: [f32; 2],
    pub k: f32,
    pub reach: f64,
}

impl Plane {
    /// A plane with its origin at `mid`, reaching `reach` (at least 1) either way in `half`
    /// stage units.
    pub const fn new(mid: [f32; 2], half: f32, reach: f64) -> Self {
        let reach = if reach.is_finite() { reach.max(1.) } else { 1. };
        Self {
            mid,
            k: half / reach as f32,
            reach,
        }
    }
    /// The stage point of a point of the plane.
    pub fn to(&self, p: [f64; 2]) -> [f32; 2] {
        [
            self.mid[0] + p[0] as f32 * self.k,
            self.mid[1] - p[1] as f32 * self.k,
        ]
    }
    /// Grid lines a whole step apart, the axes brighter, and the step's numbers along them.
    pub fn grid(&self, stage: &mut Stage) {
        let step = crate::kit::tick_step(self.reach, 5.);
        let n = (self.reach / step).floor() as i32;
        let r = self.reach;
        for i in -n..=n {
            let v = f64::from(i) * step;
            let (color, alpha) = if i == 0 {
                (ink::DIM, 1.)
            } else {
                (ink::WALL, 0.6)
            };
            stage.line(self.to([v, -r]), self.to([v, r]), 0.0012, color, alpha, 0.);
            stage.line(self.to([-r, v]), self.to([r, v]), 0.0012, color, alpha, 0.);
            if i != 0 && i % 2 == 0 {
                let p = self.to([v, 0.]);
                stage.tag(
                    [p[0], p[1] + 0.035],
                    crate::short(v),
                    ink::DIM,
                    Anchor::Middle,
                );
            }
        }
    }
    /// An arrow from `a` to `b` of the plane.
    pub fn arrow(&self, stage: &mut Stage, a: [f64; 2], b: [f64; 2], color: Rgb, half: f32) {
        stage.arrow(self.to(a), self.to(b), half, color, 0.95, 0.4);
    }
    /// A line from `a` to `b` of the plane.
    pub fn line(&self, stage: &mut Stage, a: [f64; 2], b: [f64; 2], color: Rgb, alpha: f32) {
        stage.line(self.to(a), self.to(b), 0.0016, color, alpha, 0.);
    }
    /// A curve through points of the plane.
    pub fn path(&self, stage: &mut Stage, pts: &[[f64; 2]], color: Rgb, half: f32) {
        let line: Vec<[f32; 2]> = pts.iter().map(|p| self.to(*p)).collect();
        stage.path(&line, half, color, 0.9, 0.3);
    }
    /// The circle of radius `r` about the origin.
    pub fn circle(&self, stage: &mut Stage, r: f64, color: Rgb, half: f32) {
        stage.ring(self.mid, r as f32 * self.k, half, color, 0.9, 0.3);
    }
    /// The arc of radius `r` about `at` from angle `from` to angle `to`.
    pub fn arc(&self, stage: &mut Stage, at: [f64; 2], r: f64, from: f64, to: f64, color: Rgb) {
        let pts: Vec<[f64; 2]> = (0..=24)
            .map(|i| {
                let a = from + (to - from) * f64::from(i) / 24.;
                [at[0] + r * a.cos(), at[1] + r * a.sin()]
            })
            .collect();
        self.path(stage, &pts, color, 0.0018);
    }
}

/// The unit circle as 73 points, from angle 0 round to a whole turn.
pub(crate) fn unit_circle() -> impl Iterator<Item = [f64; 2]> {
    (0..=72).map(|i| {
        let a = std::f64::consts::TAU * f64::from(i) / 72.;
        [a.cos(), a.sin()]
    })
}

/// Space seen from above and to the side, turned about its upright axis: where a point of
/// space falls on the stage.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Space {
    pub mid: [f32; 2],
    /// Stage units a unit.
    pub k: f32,
    /// The turn about the upright axis, radians.
    pub yaw: f64,
    /// How far above the floor it is seen from, radians.
    pub tilt: f64,
}

impl Space {
    /// The stage point of a point of space (x, y on the floor, z up).
    pub fn to(&self, p: [f64; 3]) -> [f32; 2] {
        let (s, c) = self.yaw.sin_cos();
        let across = p[0] * c - p[1] * s;
        let deep = p[0] * s + p[1] * c;
        let up = p[2] * self.tilt.cos() + deep * self.tilt.sin();
        [
            self.mid[0] + across as f32 * self.k,
            self.mid[1] - up as f32 * self.k,
        ]
    }
    /// The three axes, `reach` long, and a square of the floor's grid.
    pub fn axes(&self, stage: &mut Stage, reach: f64) {
        let n = reach.floor() as i32;
        for i in -n..=n {
            let v = f64::from(i);
            stage.line(
                self.to([v, -reach, 0.]),
                self.to([v, reach, 0.]),
                0.001,
                ink::WALL,
                0.5,
                0.,
            );
            stage.line(
                self.to([-reach, v, 0.]),
                self.to([reach, v, 0.]),
                0.001,
                ink::WALL,
                0.5,
                0.,
            );
        }
        for (end, name) in [
            ([reach, 0., 0.], "x"),
            ([0., reach, 0.], "y"),
            ([0., 0., reach], "z"),
        ] {
            stage.line(self.to([0.; 3]), self.to(end), 0.0014, ink::DIM, 1., 0.);
            stage.tag(
                self.to(end.map(|v| v * 1.08)),
                name,
                ink::DIM,
                Anchor::Middle,
            );
        }
    }
    /// An arrow from `a` to `b` of space.
    pub fn arrow(&self, stage: &mut Stage, a: [f64; 3], b: [f64; 3], color: Rgb, half: f32) {
        stage.arrow(self.to(a), self.to(b), half, color, 0.95, 0.4);
    }
    /// A line from `a` to `b` of space.
    pub fn line(&self, stage: &mut Stage, a: [f64; 3], b: [f64; 3], color: Rgb, alpha: f32) {
        stage.line(self.to(a), self.to(b), 0.0016, color, alpha, 0.);
    }
}

/// The point `a` + `s`·`u` of space.
pub(crate) fn along(a: [f64; 3], u: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] + s * u[0], a[1] + s * u[1], a[2] + s * u[2]]
}

/// An angle brought into −π..π.
pub(crate) fn wrap(a: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    let w = (a + PI).rem_euclid(TAU) - PI;
    if w.is_finite() { w } else { 0. }
}
