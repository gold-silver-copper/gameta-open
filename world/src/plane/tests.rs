//! Each promise is checked over many random shapes: worlds 1 to 64 of
//! draws, a few hundred shapes each.

use crate::plane::*;
use seed::Rng;

const WORLDS: u64 = 64;

fn point(r: &mut Rng, reach: f32) -> Vec2 {
    Vec2::new(r.bipolar(), r.bipolar()) * reach
}

fn turned(r: &mut Rng) -> Turned {
    let a = r.range(0.0, std::f32::consts::TAU);
    Turned {
        centre: point(r, 40.0),
        along: Vec2::from_angle(a),
        half: Vec2::new(r.range(0.5, 20.0), r.range(0.5, 20.0)),
    }
}

fn rect(r: &mut Rng, reach: f32) -> Rect {
    let (a, b) = (point(r, reach), point(r, reach));
    Rect {
        lo: a.min(b),
        hi: a.max(b),
    }
}

/// Every world's draws, `n` at a time.
fn each(n: usize, mut check: impl FnMut(&mut Rng)) {
    for w in 1..=WORLDS {
        let mut r = Rng::stream(w, 0x91a2e, 0);
        for _ in 0..n {
            check(&mut r);
        }
    }
}

#[test]
fn boxes_that_tile_the_plane_hold_each_point_once() {
    each(200, |r| {
        let p = point(r, 100.0);
        let size = r.range(0.5, 30.0);
        let holding = (-8..8)
            .flat_map(|j| (-8..8).map(move |i| (i, j)))
            .filter(|&(i, j)| {
                let lo = Vec2::new(i as f32, j as f32) * size;
                Rect { lo, hi: lo + size }.contains(p)
            })
            .count();
        let inside = p.abs().max_element() < 8.0 * size - 1e-3;
        assert!(
            !inside || holding == 1,
            "{p} is in {holding} tiles of {size}"
        );
    });
}

#[test]
fn boxes_that_share_an_edge_do_not_overlap_and_ones_that_share_ground_do() {
    each(200, |r| {
        let a = rect(r, 50.0);
        let beside = Rect {
            lo: Vec2::new(a.hi.x, a.lo.y),
            hi: Vec2::new(a.hi.x + 5.0, a.hi.y),
        };
        assert!(
            !a.overlaps(&beside) && !beside.overlaps(&a),
            "{a:?} {beside:?}"
        );
        let b = rect(r, 50.0);
        let shared = Rect::of([a.lo.max(b.lo), a.hi.min(b.hi)]);
        let ground = (a.hi.min(b.hi) - a.lo.max(b.lo)).min_element() > 0.0;
        assert_eq!(a.overlaps(&b), ground, "{a:?} {b:?} {shared:?}");
        assert_eq!(a.overlaps(&b), b.overlaps(&a));
        let p = point(r, 60.0);
        assert_eq!(
            a.distance(p) == 0.0,
            p.cmpge(a.lo).all() && p.cmple(a.hi).all()
        );
        // What two boxes share holds a point exactly when they overlap: a
        // box holds its low edges and not its high ones, so boxes that only
        // touch share none, and a box from a point to itself holds nothing.
        let shared = a.clipped(&b);
        assert_eq!(!shared.is_empty(), a.overlaps(&b), "{a:?} {b:?}");
        assert!(shared.is_empty() || shared.contains(shared.lo));
        assert!(Rect { lo: p, hi: p }.is_empty() && a.clipped(&beside).is_empty());
    });
}

#[test]
fn a_turned_box_maps_its_frame_both_ways_and_holds_what_is_inside() {
    each(200, |r| {
        let t = turned(r);
        let p = point(r, 60.0);
        assert!(t.world(t.local(p)).distance(p) < 1e-3);
        assert_eq!(t.edge(p) <= 0.0, t.holds(p, 0.0), "{t:?} {p}");
        // Inside, as far from the edge as from the nearest side.
        if t.holds(p, 0.0) {
            let sides = (t.local(p).abs() - t.half).max_element();
            assert!((t.edge(p) - sides).abs() < 1e-4);
        }
        // Outside, as far as the nearest point of its outline.
        let c = t.corners();
        let outline = (0..4)
            .map(|k| near(p, c[k], c[(k + 1) % 4]).0)
            .fold(f32::INFINITY, f32::min);
        if !t.holds(p, 0.0) {
            assert!((t.edge(p) - outline).abs() < 1e-3, "{t:?} {p}");
        }
        // Its corners are its polygon, and the polygon agrees with it
        // away from its edges.
        let edge = t.local(p).abs() - t.half;
        if edge.max_element().abs() > 1e-3 {
            assert_eq!(inside(p, &t.corners()), t.holds(p, 0.0), "{t:?} {p}");
        }
        let b = t.bounds();
        for c in t.corners() {
            assert!(t.holds(c, 1e-3) && b.grown(1e-3).contains(c));
        }
        let corner = t.corners()[0];
        let again = Turned::from_corner(corner, t.along, t.half * 2.0);
        assert!(again.centre.distance(t.centre) < 1e-3, "{again:?} {t:?}");
    });
}

#[test]
fn turned_boxes_meet_exactly_when_their_outlines_do_and_a_gap_is_kept() {
    let mut met = 0;
    each(200, |r| {
        let (a, b) = (turned(r), turned(r));
        let meet = polygons_meet(&a.corners(), &b.corners());
        assert_eq!(a.meets(&b, 0.0), meet, "{a:?} {b:?}");
        assert_eq!(a.meets(&b, 0.0), b.meets(&a, 0.0));
        // A gap widens what meets, a negative one narrows it.
        assert!(!meet || a.meets(&b, 1.0));
        assert!(a.meets(&b, -1.0) <= meet);
        let moved = Turned {
            centre: a.centre + a.along * (2.0 * a.half.x + 0.5),
            ..a
        };
        assert!(!a.meets(&moved, 0.4) && a.meets(&moved, 0.6));
        met += usize::from(meet);
    });
    // Both answers came up often.
    let all = WORLDS as usize * 200;
    assert!(met > all / 10 && met < all * 9 / 10, "{met} of {all} met");
}

#[test]
fn the_nearest_point_of_a_stretch_lies_on_it_and_is_nearest() {
    each(200, |r| {
        let (p, a, b) = (point(r, 50.0), point(r, 50.0), point(r, 50.0));
        let (d, q) = near(p, a, b);
        assert!((p.distance(q) - d).abs() < 1e-4);
        // On the stretch...
        assert!((a.distance(q) + q.distance(b) - a.distance(b)).abs() < 1e-2);
        // ... and no point of it nearer.
        for k in 0..=32 {
            let s = a.lerp(b, k as f32 / 32.0);
            assert!(
                d <= p.distance(s) + 1e-3,
                "{p} {a} {b}: {d} > {}",
                p.distance(s)
            );
        }
    });
    assert_eq!(near(Vec2::ONE, Vec2::ZERO, Vec2::ZERO).1, Vec2::ZERO);
}

#[test]
fn a_crossing_lies_on_both_stretches_and_stretches_that_cross_are_found() {
    let mut found = 0;
    each(200, |r| {
        let (a, b, c, d) = (
            point(r, 50.0),
            point(r, 50.0),
            point(r, 50.0),
            point(r, 50.0),
        );
        // They cross when each one's ends lie on both sides of the other.
        let side = |p: Vec2, q: Vec2, x: Vec2| (q - p).perp_dot(x - p);
        let cross = side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0;
        let at = crossing(a, b, c, d);
        if let Some(x) = at {
            assert!(near(x, a, b).0 < 1e-2 && near(x, c, d).0 < 1e-2);
        }
        assert_eq!(at.is_some(), cross, "{a} {b} {c} {d}");
        found += usize::from(cross);
        // A stretch is no farther from a polygon than its nearer end is,
        // and meets it when an end is inside.
        let t = turned(r);
        let gap = stretch_to_polygon(a, b, &t.corners());
        let ends = t.edge(a).min(t.edge(b)).max(0.0);
        assert!(gap <= ends + 1e-3, "{gap} > {ends}");
        if inside(a, &t.corners()) {
            assert_eq!(gap, 0.0);
        }
    });
    assert!(found > 100, "only {found} crossings");
}

#[test]
fn bins_find_every_thing_that_touches_a_question_wherever_they_lie() {
    each(4, |r| {
        let area = rect(r, 300.0);
        let size = r.range(1.0, 40.0);
        let mut bins = Bins::new(area, size);
        // Things and questions inside, across and past the area.
        let things: Vec<Rect> = (0..300)
            .map(|_| Rect::around(point(r, 500.0), r.range(0.0, 30.0)))
            .collect();
        for (n, t) in things.iter().enumerate() {
            bins.add(*t, n as u32);
        }
        for _ in 0..100 {
            let q = Rect::around(point(r, 500.0), r.range(0.0, 60.0));
            let found = bins.near(q);
            assert!(found.windows(2).all(|w| w[0] < w[1]), "sorted, once each");
            for (n, t) in things.iter().enumerate() {
                if t.overlaps(&q) {
                    assert!(
                        found.contains(&(n as u32)),
                        "thing {n} {t:?} missed by {q:?}"
                    );
                }
            }
            let p = point(r, 500.0);
            let here = bins.at(p);
            for (n, t) in things.iter().enumerate() {
                if t.contains(p) {
                    assert!(here.contains(&(n as u32)), "thing {n} {t:?} missed at {p}");
                }
            }
        }
        bins.clear();
        assert!(bins.near(area).is_empty());
    });
}

#[test]
fn bins_over_any_area_are_bounded_and_answer() {
    let huge = Rect::around(Vec2::ZERO, 1e30);
    let nan = Rect {
        lo: Vec2::NAN,
        hi: Vec2::ONE,
    };
    for (area, size) in [(huge, 1e-3), (nan, 1.0), (huge, f32::NAN), (huge, -1.0)] {
        let mut bins = Bins::new(area, size);
        bins.add(Rect::around(Vec2::ZERO, 1.0), 7);
        assert_eq!(
            bins.near(Rect::around(Vec2::ONE, 0.5)),
            [7],
            "{area:?} {size}"
        );
        assert!(bins.columns <= Bins::MOST && bins.rows <= Bins::MOST);
    }
}
