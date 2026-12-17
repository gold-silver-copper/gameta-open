//! Collision shapes in their own local frame, and their mass properties.

use std::sync::Arc;

use glam::{DMat3, DQuat, DVec3};

use crate::math::symmetric_eigen;
use crate::{Error, positive};

/// A convex collision shape, centred on its local origin unless built from off-centre points.
#[derive(Debug, Clone)]
pub enum Shape {
    Sphere {
        radius: f64,
    },
    /// A segment from -half_height to +half_height along local Y, swollen by `radius`.
    Capsule {
        half_height: f64,
        radius: f64,
    },
    Hull(Arc<Hull>),
}

impl Shape {
    /// A box with the given half extents.
    pub fn cuboid(half: DVec3) -> Result<Shape, Error> {
        let corners: Vec<DVec3> = (0..8)
            .map(|i| {
                let s = |bit: i32| if i & bit == 0 { -1.0 } else { 1.0 };
                half * DVec3::new(s(1), s(2), s(4))
            })
            .collect();
        Ok(Shape::Hull(Arc::new(Hull::new(&corners)?)))
    }

    /// A convex hull around the points.
    pub fn hull(points: &[DVec3]) -> Result<Shape, Error> {
        Ok(Shape::Hull(Arc::new(Hull::new(points)?)))
    }

    pub(crate) fn validate(&self) -> Result<(), Error> {
        match self {
            Shape::Sphere { radius } => positive(*radius, "sphere radius"),
            Shape::Capsule {
                half_height,
                radius,
            } => {
                positive(*radius, "capsule radius")?;
                // Its segment may have no length (a ball), not less than none.
                if !half_height.is_finite() {
                    Err(Error::NotFinite("capsule half height"))
                } else if *half_height < 0.0 {
                    Err(Error::OutOfRange("capsule half height", *half_height))
                } else {
                    Ok(())
                }
            }
            Shape::Hull(_) => Ok(()),
        }
    }

    /// Distance from the local origin to the farthest point of the shape.
    pub fn bounding_radius(&self) -> f64 {
        match self {
            Shape::Sphere { radius } => *radius,
            Shape::Capsule {
                half_height,
                radius,
            } => half_height + radius,
            Shape::Hull(h) => h.radius,
        }
    }

    /// The box square to the world's axes round the shape placed at `pos` turned by `rot`: its
    /// least and greatest corners.
    pub(crate) fn bounds(&self, pos: DVec3, rot: DQuat) -> (DVec3, DVec3) {
        match self {
            Shape::Sphere { radius } => (pos - DVec3::splat(*radius), pos + DVec3::splat(*radius)),
            Shape::Capsule {
                half_height,
                radius,
            } => {
                let half = (rot * DVec3::Y * *half_height).abs() + DVec3::splat(*radius);
                (pos - half, pos + half)
            }
            Shape::Hull(h) => {
                h.verts
                    .iter()
                    .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(lo, hi), v| {
                        let p = pos + rot * *v;
                        (lo.min(p), hi.max(p))
                    })
            }
        }
    }

    /// Mass, centre of mass, principal moments and the rotation from principal axes to the shape's
    /// frame, for a uniform density (kg/m³).
    pub(crate) fn mass_properties(&self, density: f64) -> (f64, DVec3, DVec3, DQuat) {
        use std::f64::consts::PI;
        match self {
            Shape::Sphere { radius: r } => {
                let m = density * 4.0 / 3.0 * PI * r.powi(3);
                (
                    m,
                    DVec3::ZERO,
                    DVec3::splat(0.4 * m * r * r),
                    DQuat::IDENTITY,
                )
            }
            Shape::Capsule {
                half_height,
                radius: r,
            } => {
                let h = 2.0 * half_height;
                let mc = density * PI * r * r * h;
                let ms = density * 4.0 / 3.0 * PI * r.powi(3);
                let iy = mc * r * r / 2.0 + ms * 0.4 * r * r;
                let ix = mc * (h * h / 12.0 + r * r / 4.0)
                    + ms * (0.4 * r * r + h * h / 4.0 + 3.0 * h * r / 8.0);
                (
                    mc + ms,
                    DVec3::ZERO,
                    DVec3::new(ix, iy, ix),
                    DQuat::IDENTITY,
                )
            }
            Shape::Hull(h) => h.mass_properties(density),
        }
    }
}

/// A face of a hull: its outward plane and its corners counter-clockwise seen from outside.
#[derive(Debug, Clone)]
pub(crate) struct Face {
    pub normal: DVec3,
    pub offset: f64,
    pub verts: Vec<u16>,
}

/// A convex polyhedron: corners, faces and edges in the shape's frame.
#[derive(Debug, Clone)]
pub struct Hull {
    pub(crate) verts: Vec<DVec3>,
    pub(crate) faces: Vec<Face>,
    pub(crate) edges: Vec<(u16, u16)>,
    /// The two faces each edge lies between, by their place in `faces`.
    pub(crate) edge_faces: Vec<(u16, u16)>,
    pub(crate) radius: f64,
}

impl Hull {
    /// The most points a hull takes. Building is a brute-force search over point triples, cheap at
    /// this size and simple enough to trust; collision cost also grows with the corner count.
    pub const MAX_POINTS: usize = 64;

    /// The convex hull of `points` (interior points are dropped).
    pub fn new(points: &[DVec3]) -> Result<Hull, Error> {
        if points.iter().any(|p| !p.is_finite()) {
            return Err(Error::NotFinite("hull point"));
        }
        let scale = points
            .iter()
            .map(|p| p.abs().max_element())
            .fold(0.0f64, f64::max)
            .max(1e-6);
        let tol = 1e-5 * scale;
        let mut pts: Vec<DVec3> = Vec::new();
        for &p in points {
            if !pts.iter().any(|q| q.distance(p) <= tol) {
                pts.push(p);
            }
        }
        if pts.len() > Self::MAX_POINTS {
            return Err(Error::TooManyPoints(pts.len()));
        }
        let mut planes: Vec<(DVec3, f64)> = Vec::new();
        for (i, &a) in pts.iter().enumerate() {
            for (j, &b) in pts.iter().enumerate().skip(i + 1) {
                for &c in pts.iter().skip(j + 1) {
                    let n = (b - a).cross(c - a);
                    if n.length() <= tol * scale {
                        continue;
                    }
                    let n = n.normalize();
                    let o = n.dot(a);
                    let above = pts.iter().any(|p| n.dot(*p) - o > tol);
                    let below = pts.iter().any(|p| n.dot(*p) - o < -tol);
                    let (n, o) = match (above, below) {
                        (false, true) => (n, o),
                        (true, false) => (-n, -o),
                        _ => continue,
                    };
                    if !planes
                        .iter()
                        .any(|(m, q)| m.dot(n) > 1.0 - 1e-5 && (q - o).abs() <= tol)
                    {
                        planes.push((n, o));
                    }
                }
            }
        }
        if planes.len() < 4 {
            return Err(Error::FlatHull);
        }
        let on = |p: DVec3, (n, o): (DVec3, f64)| (n.dot(p) - o).abs() <= tol;
        // A corner is where three faces meet: a point on fewer lies along an edge, within a
        // face (a mesh's points do) or inside, and is no part of the shell.
        pts.retain(|p| planes.iter().filter(|pl| on(*p, **pl)).count() >= 3);
        let mut faces = Vec::with_capacity(planes.len());
        for &(normal, offset) in &planes {
            let mut idx: Vec<u16> = (0..pts.len() as u16)
                .filter(|&i| {
                    pts.get(i as usize)
                        .is_some_and(|p| on(*p, (normal, offset)))
                })
                .collect();
            let centre = idx
                .iter()
                .filter_map(|&i| pts.get(i as usize))
                .sum::<DVec3>()
                / idx.len().max(1) as f64;
            let u = normal.any_orthonormal_vector();
            let v = normal.cross(u);
            let angle = |i: &u16| {
                let d = pts.get(*i as usize).copied().unwrap_or(centre) - centre;
                d.dot(v).atan2(d.dot(u))
            };
            idx.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
            faces.push(Face {
                normal,
                offset,
                verts: idx,
            });
        }
        let mut edges: Vec<(u16, u16)> = Vec::new();
        let mut edge_faces: Vec<(u16, u16)> = Vec::new();
        for (fi, f) in (0u16..).zip(&faces) {
            for (k, &i) in f.verts.iter().enumerate() {
                let j = f.verts.get(k + 1).or(f.verts.first()).copied().unwrap_or(i);
                let e = (i.min(j), i.max(j));
                if i == j {
                    continue;
                }
                match edges.iter().position(|x| *x == e) {
                    Some(at) => {
                        if let Some(two) = edge_faces.get_mut(at) {
                            two.1 = fi;
                        }
                    }
                    None => {
                        edges.push(e);
                        edge_faces.push((fi, fi));
                    }
                }
            }
        }
        let radius = pts.iter().map(|p| p.length()).fold(0.0, f64::max);
        Ok(Hull {
            verts: pts,
            faces,
            edges,
            edge_faces,
            radius,
        })
    }

    /// The corners, in the shape's frame.
    pub fn points(&self) -> &[DVec3] {
        &self.verts
    }

    /// Each face's outward normal and its corners (indices into `points`),
    /// counter-clockwise seen from outside.
    pub fn faces(&self) -> impl Iterator<Item = (DVec3, &[u16])> {
        self.faces.iter().map(|f| (f.normal, f.verts.as_slice()))
    }

    pub(crate) fn vert(&self, i: u16) -> DVec3 {
        self.verts.get(i as usize).copied().unwrap_or(DVec3::ZERO)
    }

    /// Mass properties from the tetrahedra between the origin and each face's triangle fan.
    fn mass_properties(&self, density: f64) -> (f64, DVec3, DVec3, DQuat) {
        let mut volume = 0.0;
        let mut first = DVec3::ZERO;
        let mut second = DMat3::ZERO; // ∫ x xᵀ dV about the origin
        let canonical =
            DMat3::from_cols_array(&[2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 2.0]) * (1.0 / 120.0);
        for f in &self.faces {
            let Some(&i0) = f.verts.first() else { continue };
            let a = self.vert(i0);
            for w in f.verts.windows(2).skip(1) {
                let (b, c) = match w {
                    [i1, i2] => (self.vert(*i1), self.vert(*i2)),
                    _ => continue,
                };
                let m = DMat3::from_cols(a, b, c);
                let det = m.determinant();
                volume += det / 6.0;
                first += det / 24.0 * (a + b + c);
                second += m * canonical * m.transpose() * det;
            }
        }
        if volume <= 0.0 {
            return (0.0, DVec3::ZERO, DVec3::ZERO, DQuat::IDENTITY);
        }
        let centre = first / volume;
        let c = second
            - DMat3::from_cols(centre * centre.x, centre * centre.y, centre * centre.z) * volume;
        let trace = c.x_axis.x + c.y_axis.y + c.z_axis.z;
        let inertia = (DMat3::from_diagonal(DVec3::splat(trace)) - c) * density;
        let (moments, frame) = symmetric_eigen(inertia);
        (volume * density, centre, moments, frame)
    }
}
