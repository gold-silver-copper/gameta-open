use super::*;
use mesh::check;
use seed::Rng;

/// Masses of every form: square to the map and turned, from 16 cm to a
/// hundred metres across, narrowing to a twentieth or widening by half,
/// standing on the ground or high over it, far from the map's middle.
fn masses() -> Vec<Mass> {
    let mut rng = Rng::new(0x3a55);
    let mut r = |lo: f64, hi: f64| f64::from(rng.range(lo as f32, hi as f32));
    let mut out = Vec::new();
    for form in [Form::Box, Form::Gable, Form::Drum] {
        for k in 0..400 {
            let size = r(0.0, 1.0).powi(3) * 50.0 + 0.08;
            let half = DVec2::new(size, size * r(0.3, 1.5));
            let half = if form == Form::Drum && k % 2 == 0 {
                DVec2::splat(size)
            } else {
                half
            };
            let bottom = r(-40.0, 300.0);
            let m = Mass::new(
                form,
                DVec2::new(r(-9e3, 9e3), r(-9e3, 9e3)),
                half,
                (bottom, bottom + r(0.2, 400.0)),
            )
            .turned(if k % 3 == 0 {
                DVec2::X
            } else {
                DVec2::from_angle(r(0.0, TAU))
            })
            .tapered(if k % 4 == 0 { 1.0 } else { r(0.05, 1.5) });
            out.push(m);
        }
    }
    out
}

/// Every mass is a closed solid wound outward, and nothing of it fights
/// for depth, has no area or faces against its normals.
#[test]
fn every_mass_passes_the_mesh_checks() {
    let mut wrong = Vec::new();
    for m in masses() {
        // (Checked about its own middle, as a game's drawing near the eye is.)
        let mut m = m;
        let shift = DVec3::new(m.centre.x, m.bottom, m.centre.y);
        m.centre = DVec2::ZERO;
        (m.bottom, m.top) = (0.0, m.top - m.bottom);
        let tris = m.tris();
        let faults: Vec<_> = check::closed(&tris)
            .into_iter()
            .chain(check::surface(&tris))
            .collect();
        if !faults.is_empty() {
            wrong.push(format!("{m:?} (at {shift}): {faults:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} masses fail:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// What is collided with is what is drawn, both ways: a mass's one hull
/// is its drawn corners, every one; a large drum's slabs are one for each
/// wall, each its own, its outer face that wall's corners and its inner
/// face [`SLAB`] of the way in towards the middle. Cut lower, it reaches no
/// higher than the cut; cut at or below its foot, it is nothing.
#[test]
fn a_mass_is_collided_with_as_drawn() {
    let near = |a: DVec3, b: DVec3| a.distance(b) < 1e-9;
    for m in masses() {
        let faces = m.faces();
        let drawn: Vec<DVec3> = faces.concat();
        let pieces = m.colliders(m.top);
        if m.sides() <= SLABS_OVER {
            assert_eq!(pieces.len(), 1, "{m:?}");
            let hull = pieces.concat();
            for p in &hull {
                assert!(
                    drawn.iter().any(|d| near(*d, *p)),
                    "{m:?}: {p} is not drawn"
                );
            }
            for d in &drawn {
                assert!(
                    hull.iter().any(|p| near(*d, *p)),
                    "{m:?}: {d} is drawn, not collided with"
                );
            }
        } else {
            assert_eq!(pieces.len(), m.sides(), "{m:?}");
            for (k, piece) in pieces.iter().enumerate() {
                let (outer, inner) = piece.split_at(4.min(piece.len()));
                // (Its outer face: the corners of wall `k`, its first faces.)
                let wall = faces.get(k).map(Vec::as_slice).unwrap_or_default();
                assert_eq!(outer.len(), 4, "{m:?}");
                for p in outer {
                    assert!(
                        wall.iter().any(|d| near(*d, *p)),
                        "{m:?}: slab {k}'s {p} is off its wall"
                    );
                }
                for (o, i) in outer.iter().zip(inner) {
                    let middle = DVec3::new(m.centre.x, o.y, m.centre.y);
                    let way_in = (middle - *o) * SLAB;
                    assert!(
                        near(*o + way_in, *i),
                        "{m:?}: slab {k} is not {SLAB} of the way in at {o}"
                    );
                }
                for other in pieces.iter().skip(k + 1) {
                    assert!(other != piece, "{m:?}: two slabs the same");
                }
            }
        }
        // (Cut lower: no higher than the cut, and nothing at its foot or under.)
        let up = m.bottom + (m.top - m.bottom) * 0.3;
        for p in m.colliders(up).concat() {
            assert!(
                p.y <= up + 1e-9 && p.y >= m.bottom - 1e-9,
                "{m:?}: {p} past the cut at {up}"
            );
        }
        assert!(m.colliders(m.bottom).is_empty(), "{m:?}: a cut at its foot");
        assert!(
            m.colliders(m.bottom - 1.0).is_empty(),
            "{m:?}: a cut under its foot"
        );
    }
}

/// Its reach bounds every corner on the map, and its outline holds its middle.
#[test]
fn a_mass_reaches_as_far_as_its_corners() {
    for m in masses() {
        for p in m.corners() {
            let d = (DVec2::new(p.x, p.z) - m.centre).abs();
            assert!(
                d.cmple(m.reach() + 1e-6).all(),
                "{m:?}: {p} past its reach {}",
                m.reach()
            );
        }
        assert!(
            m.holds(m.centre, 0.0, 0.0) && m.holds(m.centre, 0.5, 0.0),
            "{m:?}"
        );
        for p in m.outline(0.0) {
            assert!(m.holds(p, 0.0, 1e-6), "{m:?}: its own corner {p}");
            let out = m.centre + (p - m.centre) * 1.01;
            assert!(!m.holds(out, 0.0, 0.0), "{m:?}: {out} past its corner");
        }
    }
}
