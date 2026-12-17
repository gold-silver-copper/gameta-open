//! Meshes made in code: a Norway spruce and a frost-split stone.

use crate::world::spruce;
use glam::Vec3;
use mesh::Mesh;
use seed::{mix, unit};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MeshVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

impl mesh::Vertex for MeshVertex {
    fn corner(&self) -> mesh::Corner {
        mesh::Corner {
            p: self.pos.into(),
            n: self.normal.into(),
        }
    }

    fn at(self, c: mesh::Corner) -> MeshVertex {
        MeshVertex {
            pos: c.p.into(),
            normal: c.n.into(),
            ..self
        }
    }
}

/// Where a mesh's inside is, seen from a triangle's middle: a tree's
/// axis (a little below, so a whorl's nearly flat faces count as facing
/// up and out), a stone's centre.
#[derive(Clone, Copy)]
enum Inside {
    Axis,
    Centre,
}

/// One triangle facing away from the mesh's inside: wound that way, its
/// normal the way it is wound.
#[allow(clippy::too_many_arguments)]
fn push_tri(
    v: &mut Vec<MeshVertex>,
    i: &mut Vec<u32>,
    a: Vec3,
    b: Vec3,
    c: Vec3,
    color: Vec3,
    inside: Inside,
) {
    let centroid = (a + b + c) / 3.0;
    let inside = match inside {
        Inside::Axis => Vec3::new(0.0, centroid.y - 0.25, 0.0),
        Inside::Centre => Vec3::ZERO,
    };
    let (b, c) = if (b - a).cross(c - a).dot(centroid - inside) < 0.0 {
        (c, b)
    } else {
        (b, c)
    };
    let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
    push_shaded(v, i, [a, b, c].map(|p| (p, color)), n);
}

/// One triangle with its own normal and a colour at each corner.
fn push_shaded(v: &mut Vec<MeshVertex>, i: &mut Vec<u32>, tri: [(Vec3, Vec3); 3], n: Vec3) {
    let base = v.len() as u32;
    for (p, color) in tri {
        v.push(MeshVertex {
            pos: p.to_array(),
            normal: n.to_array(),
            color: color.to_array(),
        });
    }
    i.extend_from_slice(&[base, base + 1, base + 2]);
}

/// A spruce one unit tall: a trunk under whorls of drooping branches.
/// Each branch is a frond with a raised spine and a ragged edge, dark by
/// the trunk and fresher green at the tip, round a dark core that keeps
/// the sky from showing through. The whorls fill the cones of
/// `world::spruce`, which the collisions use.
pub fn spruce() -> Mesh<MeshVertex> {
    use std::f32::consts::{PI, TAU};
    let mut v = Vec::new();
    let mut idx = Vec::new();
    let bark = Vec3::new(0.2, 0.13, 0.08);
    let around = |r: f32, y: f32, a: f32| Vec3::new(a.cos() * r, y, a.sin() * r);
    let trunk_r = spruce::TRUNK;
    let sides = 7;
    for k in 0..sides {
        let (a0, a1) = (
            k as f32 / sides as f32 * TAU,
            (k + 1) as f32 / sides as f32 * TAU,
        );
        let (b0, b1) = (around(trunk_r, 0.0, a0), around(trunk_r, 0.0, a1));
        let (c0, c1) = (
            around(trunk_r * 0.6, 0.35, a0),
            around(trunk_r * 0.6, 0.35, a1),
        );
        push_tri(&mut v, &mut idx, b0, c0, b1, bark, Inside::Axis);
        push_tri(&mut v, &mut idx, b1, c0, c1, bark * 0.8, Inside::Axis);
    }
    let fronds = 6;
    for t in 0..spruce::TIERS {
        let f = t as f32 / spruce::TIERS as f32;
        let (y0, y1, r) = spruce::tier(t);
        let green = Vec3::new(0.035, 0.085, 0.05) * (0.8 + 0.2 * f);
        let fresh = Vec3::new(0.06, 0.12, 0.055);
        let off = t as f32 * 2.1;
        // the cone of this whorl: height at a distance from the trunk
        let cone = |rho: f32| y1 - (y1 - y0) * rho / r;
        let core = 5;
        for k in 0..core {
            let (a0, a1) = (
                k as f32 / core as f32 * TAU + off,
                (k + 1) as f32 / core as f32 * TAU + off,
            );
            let rc = r * 0.55;
            push_tri(
                &mut v,
                &mut idx,
                around(rc, cone(rc) - 0.01, a0),
                Vec3::new(0.0, y1, 0.0),
                around(rc, cone(rc) - 0.01, a1),
                green * 0.4,
                Inside::Axis,
            );
        }
        for k in 0..fronds {
            // the frond's own draws, each named by a number
            let frond = mix(0x5f20, (t * 31 + k) as u64);
            let draw = |n: u64| unit(mix(frond, n));
            let a = (k as f32 + 0.35 * draw(0)) / fronds as f32 * TAU + off;
            let len = r * (0.88 + 0.12 * draw(1));
            let droop = spruce::DROOP * (0.4 + 0.6 * draw(2));
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let side = Vec3::new(-a.sin(), 0.0, a.cos());
            // the spine: from the trunk, arching a little, drooping at the tip
            let at = |rho: f32, lift: f32| out * rho + Vec3::Y * (cone(rho) + lift);
            let p0 = at(trunk_r, -0.25 * (y1 - y0));
            let p1 = at(0.45 * len, 0.015);
            let p2 = at(0.78 * len, -0.4 * droop);
            let p3 = out * len + Vec3::Y * (y0 - droop);
            // the frond's half-width fills most of its share of the whorl,
            // its edge lower than the spine and ragged
            let share = PI / fronds as f32;
            let rag = |s: u64| 0.75 + 0.5 * draw(10 + s);
            let (w1, w2) = (
                0.45 * len * share * rag(1),
                0.78 * len * share * 0.75 * rag(2),
            );
            let (c0, c1, c2, c3) = (green * 0.5, green * 0.85, green.lerp(fresh, 0.5), fresh);
            let up = (Vec3::Y + out * 0.6).normalize_or(Vec3::Y);
            for (s, nick) in [(-1.0f32, 3), (1.0, 4)] {
                let e1 = p1 + side * (s * w1) - Vec3::Y * (0.6 * w1)
                    + out * (0.08 * len * (rag(nick) - 1.0));
                let e2 = p2 + side * (s * w2) - Vec3::Y * (0.6 * w2);
                // a normal between the face's own and up-and-out, so the
                // fronds shade softly and never go black edge-on
                let mut tri = |a: (Vec3, Vec3), b: (Vec3, Vec3), c: (Vec3, Vec3)| {
                    // (Facing up and out: wound so, and its own normal so.)
                    let face = (b.0 - a.0).cross(c.0 - a.0).normalize_or(Vec3::Y);
                    let (b, c, face) = if face.dot(up) < 0.0 {
                        (c, b, -face)
                    } else {
                        (b, c, face)
                    };
                    push_shaded(
                        &mut v,
                        &mut idx,
                        [a, b, c],
                        (face + up * 0.5).normalize_or(Vec3::Y),
                    );
                };
                tri((p0, c0), (p1, c1), (e1, c1 * 0.8));
                tri((p1, c1), (p2, c2), (e1, c1 * 0.8));
                tri((p2, c2), (e2, c2 * 0.85), (e1, c1 * 0.8));
                tri((p2, c2), (p3, c3), (e2, c2 * 0.85));
            }
        }
    }
    Mesh {
        vertices: v,
        indices: idx,
    }
}

/// A stone one unit across: a lumpy octahedron, subdivided and split.
pub fn rock() -> Mesh<MeshVertex> {
    let mut tris: Vec<[Vec3; 3]> = Vec::new();
    let p = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
    let faces = [
        (0, 2, 4),
        (4, 2, 1),
        (1, 2, 5),
        (5, 2, 0),
        (4, 3, 0),
        (1, 3, 4),
        (5, 3, 1),
        (0, 3, 5),
    ];
    for (a, b, c) in faces {
        if let (Some(a), Some(b), Some(c)) = (p.get(a), p.get(b), p.get(c)) {
            tris.push([*a, *b, *c]);
        }
    }
    for _ in 0..2 {
        let mut next = Vec::with_capacity(tris.len() * 4);
        for [a, b, c] in tris {
            let (ab, bc, ca) = (
                ((a + b) * 0.5).normalize(),
                ((b + c) * 0.5).normalize(),
                ((c + a) * 0.5).normalize(),
            );
            next.extend_from_slice(&[[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
        }
        tris = next;
    }
    let lump = |q: Vec3| {
        let h = |x: f32| unit(mix(0x570e, (x * 1000.0) as i32 as u64));
        let n = h(q.x * 3.1 + q.y * 7.7) * 0.25 + h(q.z * 5.3 - q.y * 2.9) * 0.2;
        // flattened, like a stone that has lain long
        Vec3::new(q.x, q.y * 0.6, q.z) * (0.8 + n)
    };
    let mut v = Vec::new();
    let mut idx = Vec::new();
    let grey = Vec3::new(0.3, 0.29, 0.28);
    for [a, b, c] in tris {
        push_tri(
            &mut v,
            &mut idx,
            lump(a),
            lump(b),
            lump(c),
            grey,
            Inside::Centre,
        );
    }
    Mesh {
        vertices: v,
        indices: idx,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tree and the stone have no faces fighting for depth, none wound
    /// against their normals and none without area.
    #[test]
    fn the_tree_and_the_stone_are_sound() -> Result<(), String> {
        use mesh::check::{self, Tally};
        let mut made = Vec::new();
        for (name, m) in [("spruce", spruce()), ("rock", rock())] {
            assert!(!m.is_empty(), "{name}");
            made.push((name.to_string(), Tally::of(&check::surface(&m.corners()))));
        }
        check::known(&made, &[])
    }
}
