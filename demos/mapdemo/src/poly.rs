//! The Dymaxion unfolding: an icosahedron whose 20 faces hinge open,
//! each about the edge it shares with its parent, into a flat net.
//!
//! The net is the classic one: a band of ten faces round the middle, five
//! caps above it and five below. Folding is exact (each face turns by the
//! exterior dihedral angle times `s`); a global move then lays the open net
//! flat facing the camera.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct PolyFace {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub m: [[f32; 4]; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct PolyU {
    pub faces: [PolyFace; 20],
    /// Inflate to the sphere, edge glow.
    pub params: [f32; 4],
}

struct Hinge {
    parent: usize,
    e0: Vec3,
    axis: Vec3,
    angle: f32,
}

pub struct Net {
    faces: Vec<[Vec3; 3]>,
    /// Faces in an order where every parent comes before its children.
    order: Vec<usize>,
    hinges: Vec<Option<Hinge>>,
    band_ends: (usize, usize),
}

fn centroid(f: &[Vec3; 3]) -> Vec3 {
    (f[0] + f[1] + f[2]) / 3.0
}

fn normal(f: &[Vec3; 3]) -> Vec3 {
    (f[1] - f[0]).cross(f[2] - f[0]).normalize_or_zero()
}

impl Net {
    pub fn new() -> Net {
        let phi = (1.0 + 5f32.sqrt()) / 2.0;
        let raw = [
            (0.0, 1.0, phi),
            (0.0, 1.0, -phi),
            (0.0, -1.0, phi),
            (0.0, -1.0, -phi),
            (1.0, phi, 0.0),
            (1.0, -phi, 0.0),
            (-1.0, phi, 0.0),
            (-1.0, -phi, 0.0),
            (phi, 0.0, 1.0),
            (phi, 0.0, -1.0),
            (-phi, 0.0, 1.0),
            (-phi, 0.0, -1.0),
        ];
        let top = Vec3::new(0.0, 1.0, phi).normalize();
        let q = Quat::from_rotation_arc(top, Vec3::Y);
        let v: Vec<Vec3> = raw.iter().map(|&(x, y, z)| q * Vec3::new(x, y, z).normalize()).collect();
        let edge = 2.0 / (1.0 + phi * phi).sqrt();
        let near = |a: Vec3, b: Vec3| ((a - b).length() - edge).abs() < 1e-3;
        let mut faces = Vec::new();
        for i in 0..v.len() {
            for j in i + 1..v.len() {
                for k in j + 1..v.len() {
                    if let (Some(&a), Some(&b), Some(&c)) = (v.get(i), v.get(j), v.get(k))
                        && near(a, b)
                        && near(b, c)
                        && near(a, c)
                    {
                        // Wind them outward.
                        let f = if (b - a).cross(c - a).dot(a + b + c) < 0.0 { [a, c, b] } else { [a, b, c] };
                        faces.push(f);
                    }
                }
            }
        }
        let has = |f: &[Vec3; 3], y: f32| f.iter().any(|p| (p.y - y).abs() < 1e-3);
        let azimuth = |f: &[Vec3; 3]| {
            let c = centroid(f);
            c.x.atan2(c.z)
        };
        let mut band: Vec<usize> = (0..faces.len())
            .filter(|&i| faces.get(i).is_some_and(|f| !has(f, 1.0) && !has(f, -1.0)))
            .collect();
        band.sort_by(|&a, &b| {
            let fa = faces.get(a).map(azimuth).unwrap_or(0.0);
            let fb = faces.get(b).map(azimuth).unwrap_or(0.0);
            fa.total_cmp(&fb)
        });
        let shared = |a: usize, b: usize| -> Option<(Vec3, Vec3)> {
            let (fa, fb) = (faces.get(a)?, faces.get(b)?);
            let common: Vec<Vec3> = fa
                .iter()
                .filter(|p| fb.iter().any(|q| (**p - *q).length() < 1e-4))
                .copied()
                .collect();
            match common.as_slice() {
                [x, y] => Some((*x, *y)),
                _ => None,
            }
        };
        // Parents: the band is a chain out from its middle face; each cap
        // hangs off the band face it touches.
        let mut parent: Vec<Option<usize>> = vec![None; faces.len()];
        let mid = band.len() / 2;
        let mut order = Vec::new();
        if let Some(&root) = band.get(mid) {
            order.push(root);
        }
        for d in 1..band.len() {
            for idx in [mid.checked_sub(d), Some(mid + d)].into_iter().flatten() {
                let toward = if idx < mid { idx + 1 } else { idx - 1 };
                if let (Some(&f), Some(&p)) = (band.get(idx), band.get(toward))
                    && shared(f, p).is_some()
                    && !order.contains(&f)
                {
                    if let Some(slot) = parent.get_mut(f) {
                        *slot = Some(p);
                    }
                    order.push(f);
                }
            }
        }
        for f in 0..faces.len() {
            if order.contains(&f) {
                continue;
            }
            if let Some(&p) = band.iter().find(|&&b| order.contains(&b) && shared(f, b).is_some()) {
                if let Some(slot) = parent.get_mut(f) {
                    *slot = Some(p);
                }
                order.push(f);
            }
        }
        let hinges = (0..faces.len())
            .map(|f| {
                let p = (*parent.get(f)?)?;
                let (e0, e1) = shared(f, p)?;
                let axis = (e1 - e0).normalize();
                let (nf, np) = (normal(faces.get(f)?), normal(faces.get(p)?));
                let angle = nf.cross(np).dot(axis).atan2(nf.dot(np));
                Some(Hinge {
                    parent: p,
                    e0,
                    axis,
                    angle,
                })
            })
            .collect();
        let band_ends = (band.first().copied().unwrap_or(0), band.last().copied().unwrap_or(0));
        Net {
            faces,
            order,
            hinges,
            band_ends,
        }
    }

    /// Each face's hinge transform, `s` = 0 folded, 1 flat.
    fn hinged(&self, s: f32) -> Vec<Mat4> {
        let mut t = vec![Mat4::IDENTITY; self.faces.len()];
        for &f in &self.order {
            if let Some(Some(h)) = self.hinges.get(f) {
                let parent = t.get(h.parent).copied().unwrap_or(Mat4::IDENTITY);
                let r = Mat4::from_translation(h.e0)
                    * Mat4::from_axis_angle(h.axis, h.angle * s)
                    * Mat4::from_translation(-h.e0);
                if let Some(slot) = t.get_mut(f) {
                    *slot = parent * r;
                }
            }
        }
        t
    }

    /// The uniform for unfold `s`, inflation `inflate` and edge glow `edge`.
    pub fn uniform(&self, s: f32, inflate: f32, edge: f32) -> PolyU {
        // Where the fully open net lies, to lay it flat facing the camera.
        let open = self.hinged(1.0);
        let root = self.order.first().copied().unwrap_or(0);
        let n_root = self.faces.get(root).map(normal).unwrap_or(Vec3::Z);
        let q1 = Quat::from_rotation_arc(n_root, Vec3::Z);
        let flat_c = |f: usize| -> Vec3 {
            let m = open.get(f).copied().unwrap_or(Mat4::IDENTITY);
            q1 * m.transform_point3(self.faces.get(f).map(centroid).unwrap_or(Vec3::ZERO))
        };
        let along = flat_c(self.band_ends.1) - flat_c(self.band_ends.0);
        let q = Quat::from_rotation_z(-along.y.atan2(along.x)) * q1;
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for (f, face) in self.faces.iter().enumerate() {
            let m = open.get(f).copied().unwrap_or(Mat4::IDENTITY);
            for p in face {
                let w = q * m.transform_point3(*p);
                lo = lo.min(w);
                hi = hi.max(w);
            }
        }
        let center = (lo + hi) * 0.5;
        let scale = 4.9 / (hi.x - lo.x).max(1e-3);
        let w = s * s * (3.0 - 2.0 * s);
        let place = Mat4::from_scale_rotation_translation(
            Vec3::splat(1.0 + (scale - 1.0) * w),
            Quat::IDENTITY.slerp(q, w),
            -center * scale * w,
        );
        let hinge = self.hinged(s);
        let mut faces = [PolyFace::zeroed(); 20];
        for (slot, (f, face)) in faces.iter_mut().zip(self.faces.iter().enumerate()) {
            let m = place * hinge.get(f).copied().unwrap_or(Mat4::IDENTITY);
            *slot = PolyFace {
                a: face[0].extend(1.0).to_array(),
                b: face[1].extend(1.0).to_array(),
                c: face[2].extend(1.0).to_array(),
                m: m.to_cols_array_2d(),
            };
        }
        PolyU {
            faces,
            params: [inflate, edge, 0.0, 0.0],
        }
    }
}
