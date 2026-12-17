//! What `Mesh` promises a generator: triangles as given, quads either way
//! round wound to their normals, joins that keep every triangle's corners,
//! and the corners the checks take.

use glam::{Mat4, Quat, Vec3};
use mesh::check;
use mesh::{Corner, Mesh, Vertex, across};
use seed::Rng;

/// A vertex carrying something of its own beside its place and facing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tagged {
    c: Corner,
    tag: u32,
}

impl Vertex for Tagged {
    fn corner(&self) -> Corner {
        self.c
    }

    fn at(self, c: Corner) -> Tagged {
        Tagged { c, ..self }
    }
}

fn tagged(p: Vec3, n: Vec3, tag: u32) -> Tagged {
    Tagged {
        c: Corner { p, n },
        tag,
    }
}

#[test]
fn a_quad_either_way_round_faces_its_normals_and_a_collapsed_side_leaves_a_triangle() {
    let mut rng = Rng::new(3);
    for _ in 0..200 {
        let o = Vec3::new(rng.bipolar(), rng.bipolar(), rng.bipolar()) * 50.0;
        let (u, v) = across(Vec3::new(rng.bipolar(), rng.bipolar(), rng.bipolar()));
        let n = if rng.chance(0.5) {
            u.cross(v)
        } else {
            -u.cross(v)
        };
        let at = [o, o + u * 2.0, o + u * 2.0 + v, o + v];
        for corners in [at, [at[3], at[2], at[1], at[0]]] {
            let mut m = Mesh::new();
            m.facing(corners.map(|p| tagged(p, n, 7)));
            assert_eq!((m.vertices.len(), m.indices.len()), (4, 6));
            let tris = m.corners();
            assert_eq!(check::surface(&tris), vec![]);
            assert!(
                tris.iter()
                    .all(|t| mesh::normal(&t.map(|c| c.p)).dot(n) > 0.9)
            );
            // As given, a quad is drawn as given.
            let mut plain = Mesh::new();
            plain.quad(corners.map(|p| tagged(p, n, 7)));
            assert_eq!(plain.vertices.len(), 4);
        }
        for k in 0..4 {
            let mut corners = at;
            corners[(k + 1) % 4] = corners[k];
            let mut m = Mesh::new();
            m.facing(corners.map(|p| tagged(p, n, 1)));
            assert_eq!((m.vertices.len(), m.indices.len()), (3, 3), "side {k}");
            assert_eq!(check::surface(&m.corners()), vec![], "side {k}");
            m.facing([corners[k], corners[k], at[(k + 2) % 4]].map(|p| tagged(p, n, 1)));
            assert_eq!(
                m.indices.len(),
                3,
                "a triangle with two corners at one place"
            );
        }
    }
}

#[test]
fn a_join_keeps_every_triangle_and_a_moved_join_moves_place_and_facing_only() {
    let mut rng = Rng::new(4);
    for _ in 0..50 {
        let mut a = Mesh::new();
        a.cuboid(
            Vec3::ZERO,
            [Vec3::X, Vec3::Y * 2.0, Vec3::Z * 0.5],
            |p, n| tagged(p, n, 1),
        );
        let mut b = Mesh::new();
        b.bar(
            Vec3::ZERO,
            Vec3::new(rng.bipolar(), 3.0, rng.bipolar()),
            0.2,
            |p, n| tagged(p, n, 2),
        );
        assert_eq!(check::closed(&a.corners()), vec![]);
        assert_eq!(check::closed(&b.corners()), vec![]);
        let turn = Quat::from_rotation_arc(
            Vec3::Y,
            Vec3::new(rng.bipolar(), 1.0, rng.bipolar()).normalize(),
        );
        let by = Mat4::from_rotation_translation(
            turn,
            Vec3::new(rng.bipolar(), rng.bipolar(), rng.bipolar()) * 100.0,
        );
        let mut joined = a.clone();
        joined.join_moved(&b, by);
        assert_eq!(joined.indices.len(), a.indices.len() + b.indices.len());
        let moved: Vec<_> = joined.faces().skip(a.indices.len() / 3).collect();
        for (t, was) in moved.iter().zip(b.faces()) {
            for (v, w) in t.iter().zip(was) {
                assert_eq!(v.tag, 2);
                assert!(v.c.p.distance(by.transform_point3(w.c.p)) < 1e-3);
                assert!(v.c.n.distance(turn * w.c.n) < 1e-4);
            }
        }
        // Still closed and outward once moved, and the first part untouched.
        assert_eq!(check::closed(&joined.corners()), vec![]);
        assert!(joined.faces().zip(a.faces()).all(|(x, y)| x == y));
        let mut plain = a.clone();
        plain.join(&b);
        assert_eq!(plain.triangles().count(), joined.triangles().count());
    }
}

/// A mesh whose list names a corner it has not (which `faces` leaves out)
/// joins like any other: the name stays one of no corner.
#[test]
fn a_join_of_a_mesh_naming_no_corner_keeps_it_naming_none() {
    let mut a = Mesh::new();
    a.cuboid(Vec3::ZERO, [Vec3::X, Vec3::Y, Vec3::Z], |p, n| {
        tagged(p, n, 1)
    });
    let mut odd = a.clone();
    odd.indices.extend([u32::MAX, u32::MAX - 1, 0]);
    let (mut plain, mut moved) = (a.clone(), a.clone());
    plain.join(&odd);
    moved.join_moved(&odd, Mat4::IDENTITY);
    for joined in [plain, moved] {
        assert_eq!(joined.indices.len(), a.indices.len() + odd.indices.len());
        assert_eq!(joined.faces().count(), 2 * a.faces().count());
    }
}

#[test]
fn an_index_past_the_last_vertex_leaves_its_triangle_out() {
    let mut m = Mesh::new();
    m.tri([Vec3::ZERO, Vec3::X, Vec3::Z].map(|p| tagged(p, Vec3::NEG_Y, 0)));
    m.indices.extend([0, 1, 9]);
    assert_eq!(m.triangles().count(), 1);
    assert_eq!(m.corners().len(), 1);
    m.clear();
    assert!(m.is_empty() && m.vertices.is_empty());
}
