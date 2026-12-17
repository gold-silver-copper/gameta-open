//! What `build` promises whoever makes a mesh from numbers: every solid closed, the right way
//! out and as big as it was made; curves through their points.

use glam::{Vec2, Vec3};
use mesh::build::{Build, catmull, oval, pod};
use seed::Rng;

/// The volume a build's triangles enclose (positive when they face outward), and whether its
/// indices and normals are sound.
fn volume(b: &Build) -> f32 {
    assert!(b.indices.len().is_multiple_of(3));
    assert!(b.indices.iter().all(|i| (*i as usize) < b.vertices.len()));
    assert!(b.vertices.iter().all(|c| c.p.is_finite()));
    assert!(
        b.vertices.iter().all(|c| (c.n.length() - 1.0).abs() < 1e-3),
        "normals are unit length"
    );
    let at = |i: u32| b.vertices.get(i as usize).map(|c| c.p).unwrap_or_default();
    let corners = b.indices.as_chunks::<3>().0.iter();
    corners
        .map(|&[i, j, k]| at(i).dot(at(j).cross(at(k))) / 6.0)
        .sum()
}

/// How many triangles' faces look the way their corners' normals do.
fn facing(b: &Build) -> f32 {
    let at = |i: u32| b.vertices.get(i as usize).map(|c| c.p).unwrap_or_default();
    let normal = |i: u32| b.vertices.get(i as usize).map(|c| c.n).unwrap_or_default();
    let face = |&[i, j, k]: &[u32; 3]| (at(j) - at(i)).cross(at(k) - at(i));
    let agree = |t: &[u32; 3]| t.iter().map(|i| normal(*i).dot(face(t))).sum::<f32>() >= 0.0;
    let triangles = b
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| face(t).length() > 1e-9);
    let (all, good) = triangles.fold((0, 0), |(all, good), t| {
        (all + 1, good + usize::from(agree(t)))
    });
    good as f32 / all.max(1) as f32
}

#[test]
fn solids_are_closed_the_right_way_out_and_as_big_as_they_are_made() {
    use std::f32::consts::PI;
    let made = |make: &dyn Fn(&mut Build)| {
        let mut b = Build::default();
        make(&mut b);
        b
    };
    let a = Vec3::new(0.3, -0.2, 0.5);
    let z = Vec3::new(-0.4, 0.6, 1.1);
    let length = a.distance(z);
    let path = [a, Vec3::new(0.0, 0.4, 0.6), Vec3::new(-0.2, 0.5, 0.9), z];
    let stations = [
        (Vec3::ZERO, Vec3::new(0.2, 0.1, 2.0)),
        (Vec3::Z * 0.5, Vec3::new(0.3, 0.2, 4.0)),
        (Vec3::Z, Vec3::new(0.1, 0.1, 2.0)),
    ];
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let hexa: Vec<Vec3> = [-0.5, 0.5]
        .iter()
        .flat_map(|y| corners.map(|(x, z)| Vec3::new(x * 0.2, *y, z * 0.3)))
        .collect();
    let solids: [(&str, Build, Option<f32>); 11] = [
        (
            "block",
            made(&|b| b.block(a, Vec3::new(0.1, 0.2, 0.3))),
            Some(8.0 * 0.006),
        ),
        (
            "hexa",
            made(&|b| {
                b.hexa([
                    hexa[0], hexa[1], hexa[2], hexa[3], hexa[4], hexa[5], hexa[6], hexa[7],
                ])
            }),
            Some(0.4 * 0.6 * 1.0),
        ),
        (
            "beam",
            made(&|b| b.beam(a, a + Vec3::X, Vec3::Z * 0.05, Vec3::Y * 0.1)),
            Some(0.1 * 0.2),
        ),
        (
            "rod",
            made(&|b| b.rod(a, z, 0.05)),
            Some(0.9 * PI * 0.0025 * length),
        ),
        (
            "cone",
            made(&|b| b.cone(a, z, 0.1, 0.0)),
            Some(0.95 * PI * 0.01 * length / 3.0),
        ),
        ("ball", made(&|b| b.ball(a, 0.2)), None),
        (
            "tube",
            made(&|b| b.tube(&path, 12, |t| 0.05 + 0.02 * t)),
            None,
        ),
        ("hose", made(&|b| b.hose(&path, 0.03)), None),
        (
            "lathe",
            made(&|b| {
                b.lathe(
                    a,
                    Vec3::X,
                    &[
                        (0.0, 0.0),
                        (0.0, 0.1),
                        (0.2, 0.1),
                        (0.2, 0.05),
                        (0.4, 0.05),
                        (0.4, 0.0),
                    ],
                    24,
                    true,
                )
            }),
            Some(0.99 * PI * (0.2 * 0.01 + 0.2 * 0.0025)),
        ),
        (
            "smooth lathe",
            made(&|b| b.lathe(a, Vec3::Y, &[(0.0, 0.0), (0.1, 0.1), (0.3, 0.0)], 16, false)),
            None,
        ),
        (
            "pod",
            made(&|b| pod(b, &stations, (Vec3::X, Vec3::Y), 16)),
            None,
        ),
    ];
    for (name, build, expected) in &solids {
        let found = volume(build);
        assert!(
            !build.indices.is_empty() && found > 0.0,
            "{name} is inside out or open: {found}"
        );
        assert!(
            facing(build) > 0.95,
            "{name}: {} of its faces look where their normals do",
            facing(build)
        );
        if let Some(expected) = expected {
            // Round things are a little under their circles, having flat sides.
            assert!(
                found <= expected * 1.12 && found >= expected * 0.99,
                "{name}: {found} m3, for about {expected}"
            );
        }
    }
    // A solid made inside out is turned the right way; a short path makes no tube.
    let mut inside_out = Build::default();
    inside_out.solid(|b| {
        b.block(Vec3::ZERO, Vec3::splat(0.5));
        for t in b.indices.as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
        for c in &mut b.vertices {
            c.n = -c.n;
        }
    });
    assert!((volume(&inside_out) - 1.0).abs() < 1e-5 && facing(&inside_out) == 1.0);
    let mut none = Build::default();
    none.tube(&[a], 8, |_| 0.1);
    none.quad(mesh::flat([
        a,
        a + Vec3::X,
        a + Vec3::X + Vec3::Y,
        a + Vec3::Y,
    ]));
    assert_eq!((none.vertices.len(), none.indices.len()), (4, 6));
}

#[test]
fn curves_pass_through_their_points_and_an_oval_is_as_square_as_asked() {
    let mut rng = Rng::new(6);
    for _ in 0..50 {
        let points: Vec<Vec3> = (0..2 + rng.below(6))
            .map(|_| Vec3::new(rng.bipolar(), rng.bipolar(), rng.bipolar()) * 2.0)
            .collect();
        let per = 1 + rng.below(6);
        let curve = catmull(&points, per);
        assert_eq!(curve.len(), (points.len() - 1) * per + 1);
        for (k, p) in points.iter().enumerate() {
            assert!(curve[k * per].distance(*p) < 1e-5);
        }
        // Smooth: no step much longer than its span's share.
        let longest = points
            .windows(2)
            .map(|w| w[0].distance(w[1]))
            .fold(0.0, f32::max);
        assert!(
            curve
                .windows(2)
                .all(|w| w[0].distance(w[1]) < 3.0 * longest / per as f32 + 1e-4)
        );
        // An oval of any squareness: |x|^p + |y|^p = 1.
        let (angle, power) = (rng.range(0.0, std::f32::consts::TAU), rng.range(1.0, 8.0));
        let o = oval(angle, power);
        assert!(
            (o.x.abs().powf(power) + o.y.abs().powf(power) - 1.0).abs() < 1e-4,
            "{o} at power {power}"
        );
        assert!(o.x * angle.cos() >= 0.0 && o.y * angle.sin() >= 0.0);
    }
    assert!(catmull(&[], 4).is_empty() && catmull(&[Vec3::X], 4) == [Vec3::X]);
    assert!(oval(0.3, 2.0).distance(Vec2::new(0.3f32.cos(), 0.3f32.sin())) < 1e-6);
}
