//! What the checks promise (the README's Guarantees): each tried on meshes
//! whose faults are known beforehand, over many seeded shapes and places.

use glam::{Mat3, Quat, Vec3};
use mesh::check::{self, FAR, Fault, WELD};
use mesh::{Corner, Quad, Tri, aabb, cuboid, cylinder, disc, flat, lift, tris};
use seed::Rng;
use std::cell::RefCell;

fn point(rng: &mut Rng, reach: f32) -> Vec3 {
    Vec3::new(rng.bipolar(), rng.bipolar(), rng.bipolar()) * reach
}

/// Any turn of space.
fn turn(rng: &mut Rng) -> Mat3 {
    let q = Quat::from_xyzw(rng.bipolar(), rng.bipolar(), rng.bipolar(), rng.bipolar());
    if q.length() < 0.1 {
        Mat3::IDENTITY
    } else {
        Mat3::from_quat(q.normalize())
    }
}

/// The flat four-sided face from `o` along `u` then `v`, facing `u` cross `v`.
fn rect(o: Vec3, u: Vec3, v: Vec3) -> [Tri; 2] {
    tris(flat([o, o + u, o + u + v, o + v]))
}

fn solid(faces: impl IntoIterator<Item = Quad>) -> Vec<Tri> {
    faces.into_iter().flat_map(tris).collect()
}

/// A mesh turned, then moved.
fn placed(mesh: &[Tri], turn: Mat3, by: Vec3) -> Vec<Tri> {
    let corner = |c: Corner| Corner {
        p: turn * c.p + by,
        n: turn * c.n,
    };
    mesh.iter().map(|t| t.map(corner)).collect()
}

/// A triangle the other way round, its normals with it.
fn flipped([a, b, c]: Tri) -> Tri {
    [c, b, a].map(|c| Corner { p: c.p, n: -c.n })
}

/// The area a fault says fights or shows (none for the other kinds).
fn area(fault: &Fault) -> f32 {
    match fault {
        Fault::Overlap { area, .. } | Fault::BackSeen { area, .. } => *area,
        _ => 0.0,
    }
}

/// The area of the overlaps found; nothing else may have been.
fn fighting(found: &[Fault]) -> f32 {
    assert!(
        found.iter().all(|f| matches!(f, Fault::Overlap { .. })),
        "{found:?}"
    );
    found.iter().map(area).sum()
}

/// The area of the backs seen; nothing else may have been.
fn shown(found: &[Fault]) -> f32 {
    assert!(
        found.iter().all(|f| matches!(f, Fault::BackSeen { .. })),
        "{found:?}"
    );
    found.iter().map(area).sum()
}

fn close(a: f32, b: f32, by: f32) -> bool {
    (a - b).abs() <= by * (1.0 + b.abs())
}

#[test]
fn an_overlap_is_found_and_measured_in_any_plane() {
    let mut rng = Rng::new(21);
    let (mut some, mut none) = (0, 0);
    for round in 0..200 {
        let (frame, o) = (turn(&mut rng), point(&mut rng, 100.0));
        let (u, v, n) = (frame.x_axis, frame.z_axis, -frame.y_axis);
        let mut size = || (rng.range(0.5, 4.0), rng.range(0.5, 4.0));
        let ((w0, h0), (w1, h1)) = (size(), size());
        let (dx, dy) = (rng.range(-4.0, 4.0), rng.range(-4.0, 4.0));
        // The second face a hair off the first's plane: still in it.
        let off = n * rng.range(-0.0002, 0.0002);
        let first = rect(o, u * w0, v * h0);
        let second = rect(o + u * dx + v * dy + off, u * w1, v * h1);
        let span = |lo0: f32, len0: f32, lo1: f32, len1: f32| {
            ((lo0 + len0).min(lo1 + len1) - lo0.max(lo1)).max(0.0)
        };
        let shared = span(0.0, w0, dx, w1) * span(0.0, h0, dy, h1);
        let found = check::surface(&[first, second].concat());
        assert!(
            close(fighting(&found), shared, 2e-3),
            "round {round}: {found:?}, {shared} m² shared"
        );
        if shared > 0.01 {
            some += 1;
            for fault in &found {
                let Fault::Overlap {
                    tris: (a, b), at, ..
                } = fault
                else {
                    continue;
                };
                assert!(*a < 2 && (2..4).contains(b), "{fault}");
                // Where it says: in the plane, inside what both faces cover.
                let d = *at - o;
                let (x, y) = (d.dot(u), d.dot(v));
                assert!(d.dot(n).abs() < 2e-3, "{fault}");
                assert!(
                    x > dx.max(0.0) - 1e-3 && x < w0.min(dx + w1) + 1e-3,
                    "{fault}"
                );
                assert!(
                    y > dy.max(0.0) - 1e-3 && y < h0.min(dy + h1) + 1e-3,
                    "{fault}"
                );
            }
        } else if shared == 0.0 {
            none += 1;
        }
        // Faces that only lie together do not fight: back to back (a
        // wall's two sides), one lifted off the other, one a way in front.
        let back: Vec<Tri> = second.map(flipped).to_vec();
        assert_eq!(check::surface(&[first.to_vec(), back].concat()), vec![]);
        let lifted = second.map(|t| t.map(|c| Corner { p: lift(c.p, n), n }));
        assert_eq!(check::surface(&[first, lifted].concat()), vec![]);
        let before = second.map(|t| {
            t.map(|c| Corner {
                p: c.p + n * 0.02,
                n,
            })
        });
        assert_eq!(check::surface(&[first, before].concat()), vec![]);
    }
    assert!(
        some > 50 && none > 50,
        "{some} overlapping, {none} apart: the test tries both"
    );
}

#[test]
fn faces_that_meet_at_edges_and_corners_do_not_fight() {
    let mut rng = Rng::new(22);
    for round in 0..20 {
        // Built where it is easy, then turned any way and moved: near the
        // origin, and kilometres from it. (Moved whole, so a corner two
        // boxes share stays one corner: built far off box by box, corners
        // 0.2 mm apart in `f32` are not welded, and the faces beside one
        // another overlap by a sliver that is reported.)
        let (frame, by) = (
            turn(&mut rng),
            point(&mut rng, if round % 2 == 0 { 60.0 } else { 3000.0 }),
        );
        // Boxes packed side by side and on top of each other, with a few
        // left out: every face against another's back, or beside it.
        let mut mesh = Vec::new();
        for k in 0..27 {
            if rng.chance(0.2) {
                continue;
            }
            let lo = Vec3::new((k % 3) as f32, (k / 3 % 3) as f32, (k / 9) as f32);
            let one = solid(aabb(lo * 0.7, (lo + 1.0) * 0.7));
            assert_eq!(
                check::closed(&placed(&one, frame, by)),
                vec![],
                "round {round}"
            );
            mesh.extend(one);
        }
        let boxes = mesh.len();
        // A floor of tiles under them, and a wall rising from its middle.
        for k in 0..16 {
            let at = Vec3::new((k % 4) as f32 - 0.5, -2.5, (k / 4) as f32 - 0.5);
            mesh.extend(rect(at, Vec3::Z, Vec3::X));
        }
        mesh.extend(rect(Vec3::new(1.5, -2.5, -0.5), Vec3::Z * 4.0, Vec3::Y));
        // Thin things are no overlap: a step a centimetre high, and two
        // faces a degree apart along the edge they share.
        let degree = 1f32.to_radians();
        mesh.extend(rect(Vec3::Y * 9.0, Vec3::Z * 2.0, Vec3::X * 2.0));
        mesh.extend(rect(Vec3::Y * 9.01, Vec3::Z, Vec3::X * 2.0));
        mesh.extend(rect(
            Vec3::Y * 9.0,
            Vec3::new(0.0, degree.sin(), -degree.cos()) * 2.0,
            Vec3::NEG_X * 2.0,
        ));
        let mesh = placed(&mesh, frame, by);
        assert_eq!(check::surface(&mesh), vec![], "round {round}");
        // The boxes are solids: no back of theirs shows from any side.
        for way in [Vec3::X, Vec3::NEG_Y, frame * Vec3::Z, frame * Vec3::NEG_X] {
            assert_eq!(
                check::backs(mesh.get(..boxes).unwrap_or_default(), way),
                vec![],
                "round {round} along {way}"
            );
        }
    }
}

/// A town of boxes square to the axes, their corners on a half-metre
/// grid, so they share planes, cross and hold one another: each as its
/// least and greatest corner, in half metres.
type Town = Vec<([i32; 3], [i32; 3])>;

/// The side of a town, in half metres.
const TOWN: i32 = 10;

fn town(rng: &mut Rng) -> Town {
    (0..3 + rng.below(8))
        .map(|_| {
            let lo = [0; 3].map(|_| rng.below(7) as i32);
            (lo, lo.map(|l| l + 1 + rng.below(3) as i32))
        })
        .collect()
}

fn town_mesh(town: &Town) -> Vec<Tri> {
    let at = |p: [i32; 3]| Vec3::from(p.map(|v| v as f32 * 0.5));
    town.iter()
        .flat_map(|(lo, hi)| solid(aabb(at(*lo), at(*hi))))
        .collect()
}

/// The area of a town's fighting faces that can be seen, counted square by
/// square of the grid: where two or more boxes have a face on one plane
/// facing one way, each pair of them fights over the square, unless just in
/// front of it is inside a box.
fn town_fights(town: &Town) -> f32 {
    let mut squares = 0;
    for axis in 0..3 {
        // Each box with this axis first: (across, along one side, along the other).
        let turned = |[x, y, z]: [i32; 3]| match axis {
            0 => (x, y, z),
            1 => (y, z, x),
            _ => (z, x, y),
        };
        let boxes: Vec<_> = town
            .iter()
            .map(|(lo, hi)| (turned(*lo), turned(*hi)))
            .collect();
        for front in [true, false] {
            for (plane, i, j) in (0..=TOWN).flat_map(|plane| {
                (0..TOWN).flat_map(move |i| (0..TOWN).map(move |j| (plane, i, j)))
            }) {
                let over = boxes
                    .iter()
                    .filter(|(lo, hi)| lo.1 <= i && i < hi.1 && lo.2 <= j && j < hi.2);
                let faces = over
                    .clone()
                    .filter(|(lo, hi)| (if front { hi.0 } else { lo.0 }) == plane)
                    .count();
                let hidden = over.clone().any(|(lo, hi)| {
                    if front {
                        lo.0 <= plane && plane < hi.0
                    } else {
                        lo.0 < plane && plane <= hi.0
                    }
                });
                if !hidden {
                    squares += faces * faces.saturating_sub(1) / 2;
                }
            }
        }
    }
    squares as f32 * 0.25
}

#[test]
fn what_fights_in_a_town_of_boxes_is_what_can_be_seen_of_it() {
    let mut rng = Rng::new(23);
    let (mut fights, mut clean) = (0, 0);
    for round in 0..40 {
        let town = town(&mut rng);
        let (mesh, expected) = (town_mesh(&town), town_fights(&town));
        if expected > 0.0 {
            fights += 1;
        } else {
            clean += 1;
        }
        let found = check::surface(&mesh);
        assert!(
            close(fighting(&found), expected, 1e-3),
            "town {round} {town:?}: {found:?}, not {expected} m²"
        );
        // The same town elsewhere, turned a quarter and given in another
        // order: no place, direction or order is special.
        let quarter =
            Mat3::from_rotation_y(std::f32::consts::FRAC_PI_2 * (1 + rng.below(3)) as f32);
        let quarter = Mat3::from_cols(
            quarter.x_axis.round(),
            quarter.y_axis.round(),
            quarter.z_axis.round(),
        );
        let by = (point(&mut rng, 60.0)).round();
        let mut moved = placed(&mesh, quarter, by);
        for k in (1..moved.len()).rev() {
            moved.swap(k, rng.below(k + 1));
        }
        let again = check::surface(&moved);
        assert_eq!(
            again.len(),
            found.len(),
            "town {round} {town:?} moved by {by}"
        );
        assert!(
            close(fighting(&again), expected, 1e-3),
            "town {round} {town:?} moved by {by}: {again:?}"
        );
        // Turned any way at all (closed boxes are solids whichever way up).
        let tilted = placed(&mesh, turn(&mut rng), by);
        assert!(
            close(fighting(&check::surface(&tilted)), expected, 1e-2),
            "town {round} {town:?} tilted"
        );
        // Boxes are solids: no back shows from anywhere, and each alone is closed.
        for way in mesh::AXES.into_iter().chain([point(&mut rng, 1.0)]) {
            assert_eq!(
                check::backs(&mesh, way),
                vec![],
                "town {round} {town:?} along {way}"
            );
        }
        assert_eq!(
            check::backs(&tilted, point(&mut rng, 1.0)),
            vec![],
            "town {round} {town:?} tilted"
        );
    }
    assert!(
        fights > 10 && clean > 1,
        "{fights} towns fight, {clean} do not: the test tries both"
    );
}

/// A level ground of `side` metres, given twice so all of it fights, and
/// the area found fighting once `on` is set on it.
fn ground_left(side: f32, on: &[Tri]) -> f32 {
    let half = side * 0.5;
    let ground = rect(Vec3::new(-half, 0.0, -half), Vec3::Z * side, Vec3::X * side);
    fighting(&check::surface(&[&ground[..], &ground[..], on].concat()))
}

#[test]
fn only_a_solid_hides_a_fight_and_only_where_it_stands() {
    let mut rng = Rng::new(24);
    assert!(close(ground_left(10.0, &[]), 100.0, 1e-4));
    for round in 0..25 {
        let yaw = Mat3::from_rotation_y(rng.range(-3.0, 3.0));
        let half = Vec3::new(
            rng.range(0.3, 2.0),
            rng.range(0.3, 2.0),
            rng.range(0.3, 2.0),
        );
        let (foot, at) = (
            4.0 * half.x * half.z,
            Vec3::new(rng.range(-2.0, 2.0), 0.0, rng.range(-2.0, 2.0)),
        );
        let faces = |lift: f32| cuboid(at + Vec3::Y * (half.y + lift), half, yaw);
        let left = |on: &[Tri]| ground_left(10.0, on);
        let what = format!("round {round}: a box {half} at {at}");
        // A box standing on the ground hides what is under it, and so does
        // one sunk into it.
        assert!(
            close(left(&solid(faces(0.0))), 100.0 - foot, 1e-3),
            "{what}"
        );
        assert!(
            close(left(&solid(faces(-0.5 * half.y))), 100.0 - foot, 1e-3),
            "{what}, sunk"
        );
        // With no bottom it stands open on its feet, a solid still.
        let [px, nx, py, _, pz, nz] = faces(0.0);
        assert!(
            close(left(&solid([px, nx, py, pz, nz])), 100.0 - foot, 1e-3),
            "{what}, no bottom"
        );
        // With no top, or a wall gone, it is a sheet round a hole: it hides nothing.
        let [_, _, _, ny, _, _] = faces(0.0);
        assert!(
            close(left(&solid([px, nx, ny, pz, nz])), 100.0, 1e-3),
            "{what}, no top"
        );
        assert!(
            close(left(&solid([nx, py, pz, nz])), 100.0, 1e-3),
            "{what}, no bottom, a wall gone"
        );
        // Held over the ground it hides nothing, nor does a roof alone.
        assert!(
            close(left(&solid(faces(0.1))), 100.0, 1e-3),
            "{what}, held up"
        );
        assert!(
            close(left(&solid([py])), 100.0, 1e-3),
            "{what}, its top alone"
        );
        // A sheet hung from one of its edges does not stop it being a solid.
        let [a, b, ..] = py.map(|c| c.p);
        let flag = rect(a, b - a, Vec3::Y);
        let hung = [solid(faces(0.0)), flag.to_vec()].concat();
        assert!(
            close(left(&hung), 100.0 - foot, 1e-3),
            "{what}, a sheet on its edge"
        );
        // Two boxes through each other hide what either does.
        let other = cuboid(
            at + Vec3::Y * half.y,
            Vec3::new(half.z, half.y, half.x) * 0.5,
            yaw,
        );
        let both = [solid(faces(0.0)), solid(other)].concat();
        assert!(
            close(left(&both), 100.0 - foot, 1e-3),
            "{what}, another inside it"
        );
        // A box that covers the ground leaves nothing to see.
        assert_eq!(
            ground_left(
                0.5 * half.x.min(half.z),
                &solid(cuboid(Vec3::ZERO, half, yaw))
            ),
            0.0
        );
    }
}

#[test]
fn a_point_under_an_edge_or_a_corner_is_inside_once() {
    let mut rng = Rng::new(25);
    for round in 0..40 {
        let (w, d, h) = (
            rng.range(0.5, 3.0),
            rng.range(0.5, 3.0),
            rng.range(0.5, 3.0),
        );
        let corner = |x: f32, z: f32| Vec3::new(x * w, 0.0, z * d);
        let base = [
            corner(-1.0, -1.0),
            corner(-1.0, 1.0),
            corner(1.0, 1.0),
            corner(1.0, -1.0),
        ];
        let [a, b, c, e] = base;
        let floor = tris(flat([e, c, b, a]));
        // A pyramid: the middle of the ground under it is straight under
        // its tip, where four faces meet.
        let tip = Vec3::Y * h;
        let mut pyramid = floor.to_vec();
        pyramid.extend([[a, b, tip], [b, c, tip], [c, e, tip], [e, a, tip]].map(flat));
        assert_eq!(check::closed(&pyramid), vec![], "round {round}");
        // What it hides is its foot, less the rim where it is under 2 mm high.
        let rim = 4.0 * (w + d) * 0.004 * (w.max(d) / h).max(1.0);
        let left = ground_left(12.0, &pyramid);
        assert!(
            (left - (144.0 - 4.0 * w * d)).abs() < rim + 0.01,
            "round {round}: {left} left by the pyramid"
        );
        // A ridged roof on its floor: the middle is straight under the ridge.
        let (r0, r1) = (Vec3::new(-w, h, 0.0), Vec3::new(w, h, 0.0));
        let mut roof = floor.to_vec();
        roof.extend(tris(flat([a, b, r0, r0])).into_iter().take(1));
        roof.extend(tris(flat([c, e, r1, r1])).into_iter().take(1));
        roof.extend(tris(flat([b, c, r1, r0])));
        roof.extend(tris(flat([e, a, r0, r1])));
        assert_eq!(check::closed(&roof), vec![], "round {round}");
        let left = ground_left(12.0, &roof);
        assert!(
            (left - (144.0 - 4.0 * w * d)).abs() < rim + 0.01,
            "round {round}: {left} left by the roof"
        );
        // A drum: the middle is straight under the middle of its lid, a
        // corner of every face of it.
        let sides = 3 + rng.below(20);
        let drum: Vec<Tri> = cylinder(Vec3::ZERO, tip, (w, w), sides)
            .flat_map(tris)
            .chain(disc(Vec3::ZERO, Vec3::NEG_Y, w, sides))
            .chain(disc(tip, Vec3::Y, w, sides))
            .collect();
        let foot = 0.5 * sides as f32 * w * w * (std::f32::consts::TAU / sides as f32).sin();
        let left = ground_left(12.0, &drum);
        assert!(
            close(left, 144.0 - foot, 1e-3),
            "round {round}: {left} left by a drum of {sides} sides"
        );
    }
}

#[test]
fn a_solid_open_on_its_feet_hides_a_wall_from_its_feet_up() {
    let mut rng = Rng::new(26);
    for round in 0..40 {
        // A wall given twice, facing +x; against it a box with no bottom,
        // standing on a ledge part of the way up.
        let wall = rect(Vec3::new(0.0, 0.0, -5.0), Vec3::Y * 6.0, Vec3::Z * 10.0);
        let half = Vec3::new(
            rng.range(0.3, 2.0),
            rng.range(0.3, 1.5),
            rng.range(0.3, 2.0),
        );
        let (up, along) = (rng.range(0.2, 2.5), rng.range(-2.0, 2.0));
        let [px, nx, py, ny, pz, nz] =
            cuboid(Vec3::new(half.x, up + half.y, along), half, Mat3::IDENTITY);
        let side = 4.0 * half.y * half.z;
        let left =
            |on: Vec<Tri>| fighting(&check::surface(&[&wall[..], &wall[..], &on[..]].concat()));
        assert!(close(left(vec![]), 60.0, 1e-4));
        assert!(
            close(left(solid([px, nx, py, ny, pz, nz])), 60.0 - side, 1e-3),
            "round {round}: closed"
        );
        assert!(
            close(left(solid([px, nx, py, pz, nz])), 60.0 - side, 1e-3),
            "round {round}: on its feet"
        );
        // On its side instead (open toward +z) it is no solid.
        assert!(
            close(left(solid([px, nx, py, ny, nz])), 60.0, 1e-3),
            "round {round}: open sideways"
        );
    }
}

#[test]
fn pairs_drawn_alike_are_left_out_when_asked() {
    let both = [
        rect(Vec3::ZERO, Vec3::Z, Vec3::X),
        rect(Vec3::splat(0.0), Vec3::Z * 2.0, Vec3::X * 2.0),
    ]
    .concat();
    assert!(close(fighting(&check::surface(&both)), 1.0, 1e-3));
    let asked = RefCell::new(Vec::new());
    let alike = |a: usize, b: usize| {
        asked.borrow_mut().push((a, b));
        true
    };
    assert_eq!(check::surface_with(&both, alike), vec![]);
    // Asked of each pair that might fight, the earlier triangle first.
    let asked = asked.into_inner();
    assert!(asked.iter().all(|(a, b)| a < b && *b < 4));
    assert!(
        [(0, 2), (1, 3)].iter().all(|pair| asked.contains(pair)),
        "{asked:?}"
    );
    // Only the pairs named alike are left out.
    let found = check::surface_with(&both, |a, b| (a, b) == (0, 2));
    assert!(
        found
            .iter()
            .all(|f| !matches!(f, Fault::Overlap { tris: (0, 2), .. }))
    );
    assert!(
        fighting(&found) > 0.2 && fighting(&found) < 0.8,
        "{found:?}"
    );
    // Other faults are not overlaps: they stay.
    let against = flipped_normals(&both);
    let found = check::surface_with(&against, |_, _| true);
    assert_eq!(found.len(), 4);
    assert!(
        found
            .iter()
            .all(|f| matches!(f, Fault::AgainstNormals { .. }))
    );
}

/// A mesh with every normal turned round and its winding left as it was.
fn flipped_normals(mesh: &[Tri]) -> Vec<Tri> {
    mesh.iter()
        .map(|t| t.map(|c| Corner { p: c.p, n: -c.n }))
        .collect()
}

#[test]
fn bad_triangles_are_named_each_once_and_the_rest_still_checked() {
    let good = |x: f32| {
        flat([
            Vec3::new(x, 0.0, 0.0),
            Vec3::new(x, 0.0, 1.0),
            Vec3::new(x + 1.0, 0.0, 0.0),
        ])
    };
    let with = |x: f32, change: &dyn Fn(&mut Tri)| {
        let mut t = good(x);
        change(&mut t);
        t
    };
    let mesh = [
        good(0.0),
        with(10.0, &|t| t[1].p.y = f32::NAN),
        with(20.0, &|t| t[2].n.x = f32::INFINITY),
        with(30.0, &|t| t[0].p.z = FAR * 1.01),
        with(40.0, &|t| t[0].p.x = f32::NEG_INFINITY),
        with(50.0, &|t| t[2].p = t[0].p.lerp(t[1].p, 0.3)),
        with(60.0, &|t| t[1].p = t[0].p + Vec3::splat(WELD * 0.01)),
        with(70.0, &|t| t.swap(1, 2)),
        // No normals to be wound against.
        with(80.0, &|t| {
            *t = t.map(|c| Corner {
                p: c.p,
                n: Vec3::ZERO,
            })
        }),
        with(90.0, &|t| t[0].p.z = -FAR),
        good(100.0),
    ];
    let found = check::surface(&mesh);
    let kinds: Vec<(usize, &str)> = found
        .iter()
        .map(|f| match f {
            Fault::NotFinite { tri, at } => (*tri, at, "not finite"),
            Fault::Degenerate { tri, at } => (*tri, at, "no area"),
            Fault::AgainstNormals { tri, at } => (*tri, at, "against"),
            other => panic!("{other}"),
        })
        .map(|(tri, at, kind)| {
            // Where it says: the triangle's own corners (a number that is none equals nothing).
            let own = mesh[tri].map(|c| c.p);
            assert!(at.iter().zip(own).all(|(a, b)| *a == b || !b.is_finite()));
            (tri, kind)
        })
        .collect();
    let expected = [
        (1, "not finite"),
        (2, "not finite"),
        (3, "not finite"),
        (4, "not finite"),
        (5, "no area"),
        (6, "no area"),
        (7, "against"),
    ];
    assert_eq!(kinds, expected);
    // The good triangles are still checked against each other.
    let twice = check::surface_with(&mesh, |_, _| false);
    assert_eq!(twice.len(), found.len());
    let mut fights = mesh.to_vec();
    fights.push(good(0.5));
    fights.push(good(100.25));
    let found = check::surface(&fights);
    let pairs: Vec<_> = found
        .iter()
        .filter_map(|f| {
            if let Fault::Overlap { tris, .. } = f {
                Some(*tris)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(pairs, [(0, 11), (10, 12)]);
    // A solid's check names what it cannot place, and the holes the rest leaves.
    let found = check::closed(&mesh);
    let unplaced: Vec<usize> = found
        .iter()
        .filter_map(|f| {
            if let Fault::NotFinite { tri, .. } = f {
                Some(*tri)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(unplaced, [1, 3, 4]);
    assert!(
        found
            .iter()
            .skip(3)
            .all(|f| matches!(f, Fault::Open { .. } | Fault::Twice { .. })),
        "{found:?}"
    );
    assert!(found.len() > 3);
    // From afar the bad ones are left out, and say nothing.
    assert!(shown(&check::backs(&mesh, Vec3::Y)) > 0.0);
}

#[test]
fn every_fault_says_what_it_is_and_where() {
    let at = [
        Vec3::new(1.5, 2.5, 3.5),
        Vec3::new(4.5, 5.5, 6.5),
        Vec3::new(7.5, 8.5, 9.5),
    ];
    let edge = (at[0], at[1]);
    let faults = [
        (Fault::NotFinite { tri: 41, at }, "41", "not finite"),
        (Fault::Degenerate { tri: 42, at }, "42", "no area"),
        (Fault::AgainstNormals { tri: 43, at }, "43", "normals"),
        (
            Fault::Overlap {
                tris: (44, 45),
                at: at[2],
                area: 0.75,
            },
            "44 and 45",
            "overlap by 0.7500",
        ),
        (Fault::Open { edge }, "4.5", "open"),
        (Fault::Twice { edge }, "4.5", "twice"),
        (
            Fault::InsideOut {
                at: at[2],
                volume: -2.25,
            },
            "-2.25",
            "inward",
        ),
        (
            Fault::BackSeen {
                tri: 46,
                at: at[2],
                area: 0.5,
            },
            "46",
            "0.5000 m² of its back",
        ),
    ];
    let mut said = Vec::new();
    for (fault, which, what) in faults {
        let text = fault.to_string();
        assert!(text.contains(which) && text.contains(what), "{text}");
        // Where: a corner of it.
        assert!(text.contains("1.5") || text.contains("9.5"), "{text}");
        assert!(!said.contains(&text));
        said.push(text);
    }
}

#[test]
fn a_back_shows_only_from_behind_and_only_where_nothing_covers_it() {
    let mut rng = Rng::new(27);
    for round in 0..150 {
        let (frame, o) = (turn(&mut rng), point(&mut rng, 80.0));
        let (u, v, n) = (frame.x_axis, frame.z_axis, -frame.y_axis);
        let (w, h) = (rng.range(1.0, 6.0), rng.range(1.0, 6.0));
        let sheet = rect(o, u * w, v * h);
        let what = format!("round {round}: a sheet {w} by {h} at {o} facing {n}");
        // Along its normal is from behind: all of its back, and nothing from the front.
        assert!(
            close(shown(&check::backs(&sheet, n)), w * h, 1e-3),
            "{what}"
        );
        assert_eq!(check::backs(&sheet, -n), vec![], "{what}");
        // From any way: as much as that view has of it, or none.
        let way = point(&mut rng, 1.0).normalize_or(n);
        let facing = way.dot(n);
        let found = check::backs(&sheet, way * rng.range(0.1, 10.0));
        if facing > 0.05 {
            assert!(
                close(shown(&found), w * h * facing, 2e-3),
                "{what} along {way}: {found:?}"
            );
            for fault in &found {
                let Fault::BackSeen { tri, at, .. } = fault else {
                    continue;
                };
                let d = *at - o;
                assert!(*tri < 2 && d.dot(n).abs() < 2e-3, "{fault}");
                assert!(
                    d.dot(u) > 0.0 && d.dot(u) < w && d.dot(v) > 0.0 && d.dot(v) < h,
                    "{fault}"
                );
            }
        } else if facing < -0.05 {
            assert_eq!(found, vec![], "{what} along {way}");
        }
        // Edge on, it shows neither side.
        assert_eq!(check::backs(&sheet, u), vec![], "{what}, edge on");
        // Drawn from both sides, no back shows from either.
        let other = sheet.map(flipped);
        let two_sided = [sheet, other].concat();
        assert_eq!(check::backs(&two_sided, n), vec![], "{what}, two-sided");
        assert_eq!(check::backs(&two_sided, -n), vec![], "{what}, two-sided");
        // Two backs in one place both show.
        let twice = [sheet, sheet].concat();
        assert!(
            close(shown(&check::backs(&twice, n)), 2.0 * w * h, 1e-3),
            "{what}, twice"
        );
        // A smaller face nearer the viewer covers its part of the back: a
        // front wholly, and so does a back, which then shows itself.
        let (cw, ch) = (rng.range(0.2, 0.9) * w, rng.range(0.2, 0.9) * h);
        let from =
            o + u * rng.range(0.0, w - cw) + v * rng.range(0.0, h - ch) - n * rng.range(0.1, 3.0);
        let cover = rect(from, u * cw, v * ch);
        let front = cover.map(flipped);
        let found = check::backs(&[sheet, front].concat(), n);
        assert!(
            close(shown(&found), w * h - cw * ch, 1e-3),
            "{what}, covered by a front: {found:?}"
        );
        assert!(
            found
                .iter()
                .all(|f| matches!(f, Fault::BackSeen { tri: 0 | 1, .. }))
        );
        let found = check::backs(&[sheet, cover].concat(), n);
        assert!(
            close(shown(&found), w * h, 1e-3),
            "{what}, covered by a back: {found:?}"
        );
        // The same face farther off covers nothing.
        let beyond = front.map(|t| {
            t.map(|c| Corner {
                p: c.p + n * 6.0,
                n: c.n,
            })
        });
        assert!(
            close(
                shown(&check::backs(&[sheet, beyond].concat(), n)),
                w * h,
                1e-3
            ),
            "{what}, a face beyond"
        );
    }
}

#[test]
fn a_solid_inside_out_shows_its_back_over_its_whole_outline() {
    let mut rng = Rng::new(28);
    for round in 0..100 {
        let (frame, centre) = (turn(&mut rng), point(&mut rng, 40.0));
        let half = Vec3::new(
            rng.range(0.3, 3.0),
            rng.range(0.3, 3.0),
            rng.range(0.3, 3.0),
        );
        let mirrored = Mat3::from_cols(-frame.x_axis, frame.y_axis, frame.z_axis);
        let inside_out = solid(cuboid(centre, half, mirrored));
        let way = point(&mut rng, 1.0).normalize_or(Vec3::X);
        // A box's outline from a way: each pair of faces as that way sees it.
        let outline = 4.0
            * (half.y * half.z * way.dot(frame.x_axis).abs()
                + half.x * half.z * way.dot(frame.y_axis).abs()
                + half.x * half.y * way.dot(frame.z_axis).abs());
        let found = check::backs(&inside_out, way);
        assert!(
            close(shown(&found), outline, 3e-3),
            "round {round}: {found:?}, outline {outline}"
        );
        // A roof wound downward shows from above; a gable turned into its house from outside.
        let [_, _, top, ..] = cuboid(centre, half, Mat3::IDENTITY);
        let roof = tris(top).map(flipped);
        assert!(close(
            shown(&check::backs(&roof, Vec3::NEG_Y)),
            4.0 * half.x * half.z,
            1e-3
        ));
        let mut house = solid(cuboid(centre, half, Mat3::IDENTITY));
        house[0] = flipped(house[0]);
        let found = check::backs(&house, Vec3::NEG_X);
        assert!(
            close(shown(&found), 2.0 * half.y * half.z, 1e-3),
            "round {round}: {found:?}"
        );
        assert!(matches!(found.as_slice(), [Fault::BackSeen { tri: 0, .. }]));
        assert_eq!(check::backs(&house, Vec3::X), vec![]);
    }
}

/// Whether some edges are a triangle's three, each once, run either way
/// (to a millimetre).
fn its_edges(edges: &[(Vec3, Vec3)], [a, b, c]: [Vec3; 3]) -> bool {
    let is = |(p, q): (Vec3, Vec3), (r, s): (Vec3, Vec3)| {
        let near = |p: Vec3, q: Vec3| (p - q).length() < 1e-3;
        (near(p, r) && near(q, s)) || (near(p, s) && near(q, r))
    };
    edges.len() == 3
        && [(a, b), (b, c), (c, a)]
            .iter()
            .all(|side| edges.iter().filter(|e| is(**e, *side)).count() == 1)
}

#[test]
fn a_solid_has_every_edge_run_once_each_way() {
    let mut rng = Rng::new(29);
    for round in 0..100 {
        let (frame, centre) = (turn(&mut rng), point(&mut rng, 90.0));
        let half = Vec3::new(
            rng.range(0.1, 5.0),
            rng.range(0.1, 5.0),
            rng.range(0.1, 5.0),
        );
        let whole = solid(cuboid(centre, half, frame));
        assert_eq!(check::closed(&whole), vec![]);
        let gone = rng.below(whole.len());
        let corners = whole[gone].map(|c| c.p);
        // A triangle left out: a hole, its three edges open.
        let mut holed = whole.clone();
        holed.remove(gone);
        let found = check::closed(&holed);
        let open: Vec<_> = found
            .iter()
            .filter_map(|f| {
                if let Fault::Open { edge } = f {
                    Some(*edge)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(found.len(), 3, "round {round}: {found:?}");
        assert!(its_edges(&open, corners), "round {round}: {found:?}");
        // A triangle wound against its neighbours: its three edges run twice one way.
        let mut turned = whole.clone();
        turned[gone] = flipped(turned[gone]);
        let found = check::closed(&turned);
        let twice: Vec<_> = found
            .iter()
            .filter_map(|f| {
                if let Fault::Twice { edge } = f {
                    Some(*edge)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(found.len(), 3, "round {round}: {found:?}");
        assert!(its_edges(&twice, corners), "round {round}: {found:?}");
        // The same faults in the same order every time.
        assert_eq!(check::closed(&holed), check::closed(&holed));
        // Corners a little apart are one corner; far enough apart they are not.
        let mut shake = |by: f32| -> Vec<Tri> {
            whole
                .iter()
                .map(|t| {
                    t.map(|c| Corner {
                        p: c.p + point(&mut rng, by),
                        n: c.n,
                    })
                })
                .collect()
        };
        let near = shake(if centre.abs().max_element() < 30.0 {
            WELD * 0.3
        } else {
            0.0
        });
        assert_eq!(check::closed(&near), vec![], "round {round}");
        assert_eq!(check::surface(&near), vec![], "round {round}");
        assert!(
            check::closed(&shake(WELD * 40.0))
                .iter()
                .any(|f| matches!(f, Fault::Open { .. }))
        );
    }
}

#[test]
fn each_piece_of_a_solid_is_wound_outward() {
    let mut rng = Rng::new(30);
    for round in 0..100 {
        let (frame, centre) = (turn(&mut rng), point(&mut rng, 50.0));
        let half = Vec3::new(
            rng.range(0.2, 4.0),
            rng.range(0.2, 4.0),
            rng.range(0.2, 4.0),
        );
        let mirrored = Mat3::from_cols(frame.x_axis, frame.y_axis, -frame.z_axis);
        let volume = 8.0 * half.x * half.y * half.z;
        let apart = centre + frame.x_axis * (half.x * 2.0 + 20.0);
        // Two pieces, the second inside out: it is the one named, by a corner of its own.
        let pieces = [
            solid(cuboid(centre, half, frame)),
            solid(cuboid(apart, half, mirrored)),
        ]
        .concat();
        match check::closed(&pieces).as_slice() {
            [Fault::InsideOut { at, volume: v }] => {
                assert!(
                    close(*v, -volume, 2e-3),
                    "round {round}: {v}, not -{volume}"
                );
                assert!(
                    pieces
                        .iter()
                        .skip(12)
                        .flatten()
                        .any(|c| (c.p - *at).length() < 1e-3)
                );
            }
            other => panic!("round {round}: {other:?}"),
        }
        // Both outward: nothing, in either order.
        let outward = [
            solid(cuboid(apart, half, frame)),
            solid(cuboid(centre, half, frame)),
        ]
        .concat();
        assert_eq!(check::closed(&outward), vec![]);
        // A hollow in a solid is a piece wound inward.
        let hollow = [
            solid(cuboid(centre, half, frame)),
            solid(cuboid(centre, half * 0.5, mirrored)),
        ]
        .concat();
        match check::closed(&hollow).as_slice() {
            [Fault::InsideOut { volume: v, .. }] => assert!(close(*v, -volume / 8.0, 2e-3)),
            other => panic!("round {round}: {other:?}"),
        }
        // A piece that holds nothing: a face and its other side.
        let [face, _] = rect(centre, frame.x_axis, frame.z_axis);
        match check::closed(&[face, flipped(face)]).as_slice() {
            [Fault::InsideOut { volume: v, .. }] => assert_eq!(*v, 0.0),
            other => panic!("round {round}: {other:?}"),
        }
    }
}

#[test]
fn any_triangles_at_all_get_an_answer_and_the_same_one_again() {
    let mut rng = Rng::new(31);
    let odd = [
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.5,
        WELD,
        WELD * 0.5,
        1e-7,
        f32::MIN_POSITIVE,
        f32::EPSILON,
        4.0,
        -4.0,
        8.0,
        -FAR * 2.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        f32::MIN,
    ];
    for round in 0..10 {
        // Mostly numbers on a coarse grid, so corners, edges and planes
        // are shared by chance; now and then an odd one.
        let number = |rng: &mut Rng| {
            if rng.chance(0.03) {
                odd[rng.below(odd.len())]
            } else if rng.chance(0.2) {
                rng.range(-6.0, 6.0)
            } else {
                rng.below(7) as f32 - 3.0
            }
        };
        let corner = |rng: &mut Rng| Corner {
            p: Vec3::new(number(rng), number(rng), number(rng)),
            n: Vec3::new(number(rng), number(rng), number(rng)),
        };
        let mut mesh: Vec<Tri> = (0..30 + rng.below(90))
            .map(|_| [(); 3].map(|_| corner(&mut rng)))
            .collect();
        // A few whole solids among them, and faces given twice.
        for _ in 0..rng.below(4) {
            let lo = Vec3::new(
                rng.below(4) as f32,
                rng.below(4) as f32,
                rng.below(4) as f32,
            ) - 2.0;
            mesh.extend(solid(aabb(lo, lo + 1.0 + rng.below(3) as f32)));
        }
        let again: Vec<Tri> = (0..rng.below(10))
            .filter_map(|_| mesh.get(rng.below(mesh.len())).copied())
            .collect();
        mesh.extend(again);
        let said =
            |faults: Vec<Fault>| -> Vec<String> { faults.iter().map(Fault::to_string).collect() };
        assert_eq!(
            said(check::surface(&mesh)),
            said(check::surface(&mesh)),
            "round {round}"
        );
        assert_eq!(
            said(check::closed(&mesh)),
            said(check::closed(&mesh)),
            "round {round}"
        );
        let way = Vec3::new(number(&mut rng), number(&mut rng), number(&mut rng));
        assert_eq!(
            said(check::backs(&mesh, way)),
            said(check::backs(&mesh, way)),
            "round {round}"
        );
        // Every fault names a triangle that was given, and an area that is a number.
        for fault in check::surface(&mesh)
            .into_iter()
            .chain(check::backs(&mesh, way))
        {
            match fault {
                Fault::NotFinite { tri, .. }
                | Fault::Degenerate { tri, .. }
                | Fault::AgainstNormals { tri, .. } => {
                    assert!(tri < mesh.len());
                }
                Fault::Overlap {
                    tris: (a, b),
                    at,
                    area,
                } => {
                    assert!(a < b && b < mesh.len() && at.is_finite() && area > check::OVERLAP);
                }
                Fault::BackSeen { tri, at, area } => {
                    assert!(tri < mesh.len() && at.is_finite() && area > check::OVERLAP);
                }
                other => panic!("round {round}: {other}"),
            }
        }
    }
    // Nothing given, nothing wrong.
    assert_eq!(check::surface(&[]), vec![]);
    assert_eq!(check::closed(&[]), vec![]);
    assert_eq!(check::backs(&[], Vec3::X), vec![]);
    // No way to look: nothing shows.
    let sheet = rect(Vec3::ZERO, Vec3::X, Vec3::Z);
    assert_eq!(check::backs(&sheet, Vec3::ZERO), vec![]);
    assert_eq!(check::backs(&sheet, Vec3::NAN), vec![]);
}

#[test]
fn a_face_kilometres_wide_is_checked_like_any_other() {
    let tilt = Mat3::from_quat(Quat::from_rotation_arc(Vec3::Y, Vec3::ONE.normalize()));
    for (side, frame) in [
        (2_000.0, Mat3::IDENTITY),
        (2_000.0, tilt),
        (60_000.0, tilt),
        (190_000.0, Mat3::IDENTITY),
    ] {
        let (u, v, n) = (frame.z_axis, frame.x_axis, frame.y_axis);
        let what = format!("{side} m, facing {n}");
        let ground = rect((u + v) * -0.5 * side, u * side, v * side);
        // Given twice, all of it fights; alone, nothing does.
        assert_eq!(check::surface(&ground), vec![], "{what}");
        assert!(
            close(
                fighting(&check::surface(&[ground, ground].concat())),
                side * side,
                1e-3
            ),
            "{what}"
        );
        // Its back shows from behind and from nowhere else.
        assert!(
            close(shown(&check::backs(&ground, n)), side * side, 1e-3),
            "{what}"
        );
        assert_eq!(check::backs(&ground, -n), vec![], "{what}");
        assert_eq!(
            check::closed(&ground).len(),
            4,
            "{what}: its four sides are open"
        );
        // A rug on it given twice fights with it and with itself, but not
        // under the box that stands on the rug.
        let rug = rect((u + v) * -2.0, u * 4.0, v * 4.0);
        let half = Vec3::new(1.0, 1.5, 0.5);
        let crate_ = solid(cuboid(n * half.y, half, frame));
        let found = check::surface(&[&ground[..], &rug[..], &rug[..], &crate_[..]].concat());
        assert!(
            close(fighting(&found), 3.0 * (16.0 - 2.0), 1e-2),
            "{what}: {found:?}"
        );
        // A slab as wide as a town hides the fight under it; a triangle
        // that is no triangle beside them changes nothing.
        let slab = solid(cuboid(n, Vec3::new(600.0, 1.0, 600.0), frame));
        let none = [[Corner { p: Vec3::NAN, n }; 3]];
        let found = check::surface(&[&ground[..], &ground[..], &slab[..], &none[..]].concat());
        assert!(
            matches!(found.first(), Some(Fault::NotFinite { tri: 16, .. })),
            "{what}"
        );
        let left = fighting(found.get(1..).unwrap_or_default());
        assert!(
            close(left, side * side - 1200.0 * 1200.0, 1e-3),
            "{what}: {left}"
        );
        // Whichever is given first: the rug before the wide ground, the
        // ground before it, the ground between its two copies.
        for order in [
            [&rug[..], &rug[..], &ground[..]],
            [&ground[..], &rug[..], &rug[..]],
            [&rug[..], &ground[..], &rug[..]],
        ] {
            let found = check::surface(&order.concat());
            assert!(
                close(fighting(&found), 3.0 * 16.0, 1e-2),
                "{what}: {found:?}"
            );
        }
        // A cover given far from what it covers in the list (30 triangles
        // of other things between them), in either order: a small face
        // nearer the viewer hides its part of the wide back, and the wide
        // face nearer the viewer hides all of a small back behind it.
        let other: Vec<Tri> = (0..15)
            .flat_map(|k| {
                rect(
                    u * (side * 0.5 + 10.0 + 3.0 * k as f32) - n,
                    v * 2.0,
                    u * 2.0,
                )
            })
            .collect();
        let cover = rect((u + v) * -2.0 - n, v * 4.0, u * 4.0);
        // (The same face is a back to a viewer on the ground's front side.)
        let small_back = cover;
        for (first, last) in [(&ground[..], &cover[..]), (&cover[..], &ground[..])] {
            let found = check::backs(&[first, &other[..], last].concat(), n);
            assert!(
                close(shown(&found), side * side - 16.0, 1e-3),
                "{what}: a small cover: {found:?}"
            );
        }
        for (first, last) in [
            (&ground[..], &small_back[..]),
            (&small_back[..], &ground[..]),
        ] {
            // Looking along -n the ground is a front, nearer than the small back.
            let found = check::backs(&[first, &other[..], last].concat(), -n);
            // (Far out, `f32` corners are millimetres coarse: to half a percent.)
            let filler = 15.0 * 4.0;
            assert!(
                close(shown(&found), filler, 5e-3),
                "{what}: a wide cover: {found:?}"
            );
            let alone = check::backs(&[&small_back[..], &other[..]].concat(), -n);
            assert!(
                close(shown(&alone), filler + 16.0, 5e-3),
                "{what}: uncovered: {alone:?}"
            );
        }
        // From its front no back shows, the box's neither; from behind
        // the box beyond it covers nothing of its back.
        let both = [&ground[..], &crate_[..]].concat();
        assert_eq!(check::backs(&both, -n), vec![], "{what}");
        assert!(
            close(shown(&check::backs(&both, n)), side * side, 1e-3),
            "{what}"
        );
    }
}

#[test]
fn sheets_and_open_roofs_hide_nothing() {
    let mut rng = Rng::new(32);
    for round in 0..30 {
        let (w, d, h) = (
            rng.range(1.0, 4.0),
            rng.range(1.0, 4.0),
            rng.range(0.5, 3.0),
        );
        let left = |on: Vec<Tri>| ground_left(10.0, &on);
        let level = |y: f32, up: bool| {
            let face = rect(Vec3::new(-w, y, -d), Vec3::Z * 2.0 * d, Vec3::X * 2.0 * w);
            if up {
                face.to_vec()
            } else {
                face.map(flipped).to_vec()
            }
        };
        // A ceiling in the ground's own plane, facing down, with nothing behind it.
        assert!(
            close(left(level(0.0, false)), 100.0, 1e-3),
            "round {round}: a ceiling in the plane"
        );
        // Lone sheets, whatever lies round the fight: a floor under it and
        // ceilings over it, floors over those.
        let round_it = [
            level(-1.0, true),
            level(h, false),
            level(h, false),
            level(h + 1.0, true),
        ]
        .concat();
        let fights = left(round_it);
        // (The ceiling given twice fights with itself.)
        assert!(
            close(fights, 100.0 + 4.0 * w * d, 1e-3),
            "round {round}: sheets round it: {fights}"
        );
        // A roof with open ends: a ceiling in the plane under two slopes
        // that meet at a ridge. What fights under it is seen through its ends.
        let ridge = [Vec3::new(-w, h, 0.0), Vec3::new(w, h, 0.0)];
        let eaves = [
            Vec3::new(-w, 0.0, -d),
            Vec3::new(w, 0.0, -d),
            Vec3::new(w, 0.0, d),
            Vec3::new(-w, 0.0, d),
        ];
        let mut roof = level(0.0, false);
        roof.extend(tris(flat([eaves[1], eaves[0], ridge[0], ridge[1]])));
        roof.extend(tris(flat([eaves[3], eaves[2], ridge[1], ridge[0]])));
        assert!(
            close(left(roof.clone()), 100.0, 1e-3),
            "round {round}: an open roof"
        );
        // Its gables put in, it is a solid, and hides its foot.
        roof.push(flat([eaves[0], eaves[3], ridge[0]]));
        roof.push(flat([eaves[2], eaves[1], ridge[1]]));
        assert_eq!(check::closed(&roof), vec![], "round {round}");
        // (Less the strip along its eaves where it is under 2 mm high.)
        let (hides, strip) = (100.0 - left(roof), 2.0 * 2.0 * w * 0.004 * (d / h).max(1.0));
        assert!(
            (hides - 4.0 * w * d).abs() < strip + 0.01,
            "round {round}: a closed roof hides {hides}"
        );
    }
}

#[test]
fn a_round_solid_turned_any_way_holds_what_is_on_its_axis_and_nothing_beside_it() {
    let mut rng = Rng::new(33);
    for round in 0..40 {
        // A twelve-sided frustum with its caps, turned any way, near and kilometres off.
        let (frame, base) = (
            turn(&mut rng),
            point(&mut rng, if round % 2 == 0 { 10.0 } else { 3000.0 }),
        );
        let (axis, r0, r1) = (
            frame.y_axis * rng.range(2.0, 6.0),
            rng.range(1.0, 3.0),
            rng.range(1.0, 3.0),
        );
        let drum: Vec<Tri> = cylinder(base, axis, (r0, r1), 12)
            .flat_map(tris)
            .chain(disc(base, -axis, r0, 12))
            .chain(disc(base + axis, axis, r1, 12))
            .collect();
        assert_eq!(check::closed(&drum), vec![], "round {round}");
        // A patch given twice, square to the axis, somewhere along it: on
        // the axis it is inside and unseen; beside the solid it fights.
        let patch = |along: f32, out: f32| {
            let o = base + axis * along + frame.x_axis * out - (frame.x_axis + frame.z_axis) * 0.25;
            let face = rect(o, frame.z_axis * 0.5, frame.x_axis * 0.5);
            [face, face].concat()
        };
        for along in [0.1, 0.5, 0.9] {
            let inside = [drum.clone(), patch(along, 0.0)].concat();
            assert_eq!(
                check::surface(&inside),
                vec![],
                "round {round}: on the axis at {along}"
            );
            let beside = [drum.clone(), patch(along, r0.max(r1) + 1.0)].concat();
            assert!(
                close(fighting(&check::surface(&beside)), 0.25, 1e-2),
                "round {round}: beside it at {along}"
            );
        }
        // Past either end it is outside.
        for along in [-0.3, 1.3] {
            let past = [drum.clone(), patch(along, 0.0)].concat();
            assert!(
                close(fighting(&check::surface(&past)), 0.25, 1e-2),
                "round {round}: past its end at {along}"
            );
        }
    }
}

#[test]
fn an_overlap_is_reported_from_a_square_centimetre_up() {
    let mut rng = Rng::new(34);
    for round in 0..40 {
        let (frame, o) = (turn(&mut rng), point(&mut rng, 20.0));
        let (u, v) = (frame.x_axis, frame.z_axis);
        // Two triangles whose square corners reach `s` into each other:
        // what they share is a square of side `s`.
        let pair = |s: f32| {
            let first = flat([o, o + v, o + u]);
            let c = o + (u + v) * s;
            [first, flat([c, c - v, c - u])]
        };
        for (s, reported) in [
            (0.0085, false),
            (0.0095, false),
            (0.0105, true),
            (0.012, true),
            (0.03, true),
        ] {
            let found = check::surface(&pair(s));
            let what = format!("round {round}: sharing a square of {s} m: {found:?}");
            if reported {
                assert!(
                    matches!(found.as_slice(), [Fault::Overlap { tris: (0, 1), .. }]),
                    "{what}"
                );
                let area = fighting(&found);
                assert!(
                    (area - s * s).abs() < 0.1 * s * s && area > check::OVERLAP,
                    "{what}"
                );
            } else {
                assert_eq!(found, vec![], "{what}");
            }
        }
    }
}

/// A ground `side` metres across in faces about `step` metres wide,
/// sloping and rolling, turned any way.
fn rolling(rng: &mut Rng, side: f32, step: f32) -> Vec<Tri> {
    let n = (side / step).ceil() as i32;
    let (slope, waves) = (rng.bipolar(), (rng.unit(), rng.unit()));
    let frame = turn(rng);
    let at = |i: i32, j: i32| {
        let (x, z) = (i as f32 * step - side * 0.5, j as f32 * step - side * 0.5);
        let y = x * slope
            + (x * 0.01 + waves.0 * 6.0).sin() * 30.0
            + (z * 0.013 + waves.1 * 6.0).cos() * 20.0;
        frame * Vec3::new(x, y, z)
    };
    (0..n)
        .flat_map(|i| (0..n).map(move |j| (i, j)))
        .flat_map(|(i, j)| {
            tris(flat([
                at(i, j),
                at(i, j + 1),
                at(i + 1, j + 1),
                at(i + 1, j),
            ]))
        })
        .collect()
}

#[test]
fn faces_of_any_size_are_checked_in_the_same_bounded_time() {
    // The checks keep a face by the room it takes, never by how many small
    // cells its box would fill: grounds of faces from two metres to two
    // kilometres wide (up to two kilometres across, a few thousand faces
    // each), down to a single quad, all take well under a second.
    let mut rng = Rng::new(40);
    for round in 0..12 {
        let step = [
            2.0, 7.0, 20.0, 45.0, 60.0, 90.0, 140.0, 300.0, 700.0, 1000.0, 2000.0, 33.0,
        ]
        .get(round)
        .copied()
        .unwrap_or(50.0);
        // Forty faces a side at most: a few thousand faces.
        let side: f32 = (step * 40.0_f32).min(2_000.0);
        let ground = rolling(&mut rng, side, step);
        let what = format!("round {round}: {} faces about {step} m wide", ground.len());
        let start = std::time::Instant::now();
        assert_eq!(check::surface(&ground), vec![], "{what}");
        for way in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z] {
            check::backs(&ground, way);
        }
        let took = start.elapsed();
        assert!(took.as_secs_f32() < 1.0, "{what}: {took:?}");
        // Given twice, all of it fights, whatever the sizes.
        let twice = [&ground[..], &ground[..]].concat();
        let area: f32 = ground
            .iter()
            .map(|t| (t[1].p - t[0].p).cross(t[2].p - t[0].p).length() * 0.5)
            .sum();
        assert!(
            close(fighting(&check::surface(&twice)), area, 1e-3),
            "{what}"
        );
        assert!(
            start.elapsed().as_secs_f32() < 2.0,
            "{what}: {:?}",
            start.elapsed()
        );
    }
}

#[test]
fn a_list_of_known_faults_holds_each_part_to_exactly_its_own() {
    use mesh::check::{Tally, known};
    let bad = Tally {
        degenerate: 2,
        overlap: 1.23456,
        ..Tally::NONE
    };
    let made = |a: Tally, b: Tally| vec![("a".to_string(), a), ("b".to_string(), b)];
    let listed = [(
        "a",
        Tally {
            degenerate: 2,
            overlap: 1.2346,
            ..Tally::NONE
        },
    )];
    // Listed to the square centimetre, the rest clean: holds.
    assert_eq!(known(&made(bad, Tally::NONE), &listed), Ok(()));
    // A fault in a part not listed, a listed part mended or changed, a
    // listed part not made: each refused, and named.
    let worse = Tally { open: 1, ..bad };
    for (found, part) in [
        (known(&made(bad, worse), &listed), "\"b\""),
        (known(&made(Tally::NONE, Tally::NONE), &listed), "\"a\""),
        (known(&made(worse, Tally::NONE), &listed), "\"a\""),
        (
            known(&made(bad, Tally::NONE), &[listed[0], ("c", bad)]),
            "c:",
        ),
    ] {
        let said = found.err().unwrap_or_default();
        assert!(said.contains(part), "{said}");
    }
    assert_eq!(
        bad.literal(),
        "Tally { degenerate: 2, overlap: 1.2346, ..Tally::NONE }"
    );
}
