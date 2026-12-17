//! A building as a few solids standing on the ground: a [`Mass`] is a box,
//! a gable (a roof's prism) or a drum, turned any way on the map, from a
//! bottom to a top height, narrowing upward or not. The same mass is what is
//! collided with ([`Mass::colliders`]) and what is drawn ([`Mass::faces`]):
//! a closed solid, each face wound counter-clockwise seen from outside.

use glam::{DVec2, DVec3, Vec3};
use std::f64::consts::TAU;

/// What a mass is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    /// Four upright walls (sloping in where it narrows), a flat top.
    Box,
    /// A roof's prism: its ridge along the mass's `right` at the top, falling
    /// to its full width across at the bottom; two gable ends.
    Gable,
    /// A round wall, `half` its radii, a flat top: as many sides as its size
    /// needs ([`Mass::sides`]).
    Drum,
}

/// A drum with more sides than this is collided with as one slab for each
/// side (the solver's hulls stay small); fewer, as one hull.
const SLABS_OVER: usize = 12;

/// How thick a large drum's wall slabs are, as a share of its radius.
const SLAB: f64 = 0.1;

/// One solid of a building.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mass {
    pub form: Form,
    /// The middle of its foot on the map (x, z).
    pub centre: DVec2,
    /// Its own x on the map: a unit vector. Its own z is `right.perp()`.
    pub right: DVec2,
    /// Half its size at its foot, along its x and its z.
    pub half: DVec2,
    pub bottom: f64,
    pub top: f64,
    /// How wide its top is, as a share of its foot (along its x for a gable).
    pub taper: f64,
}

impl Mass {
    /// A mass of `form`, square to the map, `half` its foot, from `y.0` to
    /// `y.1`, as wide at its top as at its foot.
    pub fn new(form: Form, centre: DVec2, half: DVec2, (bottom, top): (f64, f64)) -> Mass {
        Mass {
            form,
            centre,
            right: DVec2::X,
            half,
            bottom,
            top,
            taper: 1.0,
        }
    }

    /// The same, its x along `right` (made a unit vector; none keeps it).
    pub fn turned(self, right: DVec2) -> Mass {
        Mass {
            right: right.try_normalize().unwrap_or(self.right),
            ..self
        }
    }

    /// The same, its top `taper` as wide as its foot.
    pub fn tapered(self, taper: f64) -> Mass {
        Mass { taper, ..self }
    }

    /// How many walls it has: a drum's by how wide it is, so that each is a
    /// few metres at most.
    pub fn sides(&self) -> usize {
        match self.form {
            Form::Box | Form::Gable => 4,
            Form::Drum => {
                let r = self.half.max_element() * self.taper.max(1.0);
                match r {
                    r if r < 1.0 => 6,
                    r if r < 3.0 => 8,
                    r if r < 7.0 => 12,
                    r if r < 30.0 => 20,
                    _ => 36,
                }
            }
        }
    }

    /// Its half size `t` of the way up (0 its foot, 1 its top), along its x and z.
    fn half_at(&self, t: f64) -> DVec2 {
        let wide = self.half * (1.0 + (self.taper - 1.0) * t);
        match self.form {
            Form::Gable => DVec2::new(wide.x, self.half.y * (1.0 - t)),
            Form::Box | Form::Drum => wide,
        }
    }

    /// The map point of `local` (along its x and z) from its middle.
    fn at(&self, local: DVec2) -> DVec2 {
        self.centre + self.right * local.x + self.right.perp() * local.y
    }

    /// Its outline `t` of the way up, corner after corner so that each
    /// wall's outside is to the left of the way round (a gable's top: its
    /// ridge's ends, each twice).
    pub fn outline(&self, t: f64) -> Vec<DVec2> {
        let h = self.half_at(t);
        match self.form {
            Form::Drum => {
                let n = self.sides();
                (0..n)
                    .map(|i| {
                        let a = -TAU * i as f64 / n as f64;
                        self.at(h * DVec2::new(a.cos(), a.sin()))
                    })
                    .collect()
            }
            Form::Box | Form::Gable => [(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)]
                .into_iter()
                .map(|(x, z)| self.at(h * DVec2::new(x, z)))
                .collect(),
        }
    }

    /// From its middle to the furthest it reaches each way on the map.
    pub fn reach(&self) -> DVec2 {
        let h = self.half_at(0.0).max(self.half_at(1.0));
        let (r, f) = (self.right.abs(), self.right.perp().abs());
        r * h.x + f * h.y
    }

    /// Whether `p` on the map is within `margin` of its outline `t` of the way up.
    pub fn holds(&self, p: DVec2, t: f64, margin: f64) -> bool {
        let d = p - self.centre;
        let local = DVec2::new(d.dot(self.right), d.dot(self.right.perp())).abs();
        let h = self.half_at(t) + margin;
        match self.form {
            Form::Drum => (local / h.max(DVec2::splat(1e-9))).length_squared() <= 1.0,
            Form::Box | Form::Gable => local.cmple(h).all(),
        }
    }

    /// Every corner of it: what a convex collider is built round.
    pub fn corners(&self) -> Vec<DVec3> {
        let mut all = self.rings(self.top).concat();
        all.dedup_by(|a, b| a.distance_squared(*b) < 1e-18);
        all
    }

    /// Its foot and its outline at height `up`, as points.
    fn rings(&self, up: f64) -> [Vec<DVec3>; 2] {
        let up = up.min(self.top);
        let t = ((up - self.bottom) / (self.top - self.bottom).max(1e-9)).clamp(0.0, 1.0);
        let lift =
            |ring: Vec<DVec2>, y: f64| ring.into_iter().map(|p| DVec3::new(p.x, y, p.y)).collect();
        [
            lift(self.outline(0.0), self.bottom),
            lift(self.outline(t), up),
        ]
    }

    /// What can be hit of it from its foot to `up` (its top, if that is
    /// lower; none if `up` is at or below its foot), as convex shapes, each by its corners: one, or for a large
    /// drum one slab of wall for each side, so that the solid is the wall
    /// that is drawn and the hulls stay small.
    pub fn colliders(&self, up: f64) -> Vec<Vec<DVec3>> {
        // (Cut at or below its foot: nothing of it is there.)
        if up <= self.bottom {
            return Vec::new();
        }
        let [foot, top] = self.rings(up);
        if foot.len() <= SLABS_OVER {
            return vec![foot.into_iter().chain(top).collect()];
        }
        let middle = DVec3::new(self.centre.x, 0.0, self.centre.y);
        let inner = |p: DVec3| {
            let d = (p - middle).with_y(0.0);
            p - d * SLAB
        };
        let n = foot.len();
        (0..n)
            .filter_map(|i| {
                let j = (i + 1) % n;
                let ring = [foot.get(i)?, foot.get(j)?, top.get(j)?, top.get(i)?].map(|p| *p);
                Some(ring.into_iter().chain(ring.map(inner)).collect())
            })
            .collect()
    }

    /// Its faces, each a flat polygon wound counter-clockwise seen from
    /// outside: its walls (a gable's ends three-cornered), its top (none on
    /// a gable) and its underside.
    pub fn faces(&self) -> Vec<Vec<DVec3>> {
        let [foot, top] = self.rings(self.top);
        let n = foot.len();
        let mut out: Vec<Vec<DVec3>> = (0..n)
            .filter_map(|i| {
                let j = (i + 1) % n;
                let mut face = vec![*foot.get(i)?, *foot.get(j)?, *top.get(j)?, *top.get(i)?];
                face.dedup_by(|a, b| a.distance_squared(*b) < 1e-18);
                (face.len() >= 3).then_some(face)
            })
            .collect();
        if self.form != Form::Gable {
            out.push(top);
        }
        out.push(foot.into_iter().rev().collect());
        out
    }

    /// Its faces as triangles with their normals, in single precision:
    /// what the mesh checks take, and a drawing's start.
    pub fn tris(&self) -> Vec<mesh::Tri> {
        self.faces()
            .iter()
            .flat_map(|face| {
                let p: Vec<Vec3> = face.iter().map(|p| p.as_vec3()).collect();
                let n = mesh::normal(&p);
                let corner = move |p: Vec3| mesh::Corner { p, n };
                let first = p.first().copied().unwrap_or_default();
                p.windows(2)
                    .skip(1)
                    .filter_map(move |w| {
                        Some([corner(first), corner(*w.first()?), corner(*w.get(1)?)])
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
