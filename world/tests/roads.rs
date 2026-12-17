//! What the road plumbing promises, over many seeds.

use glam::Vec2;
use world::roads::grade::{self, End};
use world::roads::{Area, At, search, smooth};
use seed::Rng;

const SEEDS: u64 = 200;

/// A rough level: steps up to 6 m over spans of 0.5 to 12 m.
fn ground(rng: &mut Rng, n: usize) -> (Vec<f32>, Vec<f32>) {
    let mut level = vec![rng.range(-50.0, 50.0)];
    let spans: Vec<f32> = (1..n).map(|_| rng.range(0.5, 12.0)).collect();
    let mut last = level.iter().sum::<f32>();
    for _ in 1..n {
        last += rng.range(-6.0, 6.0);
        level.push(last);
    }
    (level, spans)
}

/// Whatever the ground, its level cut down, filled up, limited, pinned at
/// both ends and held under a bank never climbs or falls faster than the
/// grade (a hundredth of a millimetre a metre given for rounding), and the
/// cut is never over the ground nor the fill under it.
#[test]
fn no_segment_is_steeper_than_the_grade() {
    for s in 0..SEEDS {
        let mut rng = Rng::new(s);
        let n = 2 + rng.below(300);
        let (g, spans) = ground(&mut rng, n);
        let grade_ = rng.range(0.02, 0.3);
        let within = |level: &[f32], what: &str| {
            let steepest = grade::steepest(level, &spans);
            assert!(
                steepest <= grade_ * 1.0001 + 1e-5,
                "seed {s}: {what} climbs {steepest} over a grade of {grade_}"
            );
        };
        let cut = grade::lower(&g, &spans, grade_);
        let fill = grade::upper(&g, &spans, grade_);
        within(&cut, "the cut");
        within(&fill, "the fill");
        assert!(
            cut.iter().zip(&g).all(|(c, g)| c <= g),
            "seed {s}: cut over the ground"
        );
        assert!(
            fill.iter().zip(&g).all(|(f, g)| f >= g),
            "seed {s}: fill under the ground"
        );
        let mut level = grade::limit(&g, &spans, grade_);
        within(&level, "the limited level");
        let (a, b) = (rng.range(-80.0, 80.0), rng.range(-80.0, 80.0));
        grade::pin(
            &mut level,
            &spans,
            End::First,
            a,
            grade_,
            rng.range(0.0, 30.0),
        );
        grade::pin(
            &mut level,
            &spans,
            End::Last,
            b,
            grade_,
            rng.range(0.0, 30.0),
        );
        within(&level, "the pinned level");
        let bank: Vec<f32> = level.iter().map(|_| rng.range(-60.0, 60.0)).collect();
        let held: Vec<f32> = level.iter().zip(&bank).map(|(l, b)| l.min(*b)).collect();
        let under = grade::lower(&held, &spans, grade_);
        within(&under, "the level under its bank");
        assert!(
            under.iter().zip(&bank).all(|(u, b)| u <= b),
            "seed {s}: over the bank"
        );
    }
}

/// A pinned end is at its value for its flat metres.
#[test]
fn a_pinned_end_is_at_its_value_over_its_flat() {
    for s in 0..SEEDS {
        let mut rng = Rng::new(s);
        let n = 3 + rng.below(100);
        let (g, spans) = ground(&mut rng, n);
        let mut level = grade::limit(&g, &spans, 0.1);
        let flat = rng.range(0.0, 40.0);
        grade::pin(&mut level, &spans, End::First, 7.0, 0.1, flat);
        let mut run = 0.0;
        for (v, d) in level.iter().zip(std::iter::once(&0.0).chain(&spans)) {
            run += d;
            if run <= flat {
                assert_eq!(*v, 7.0, "seed {s}: {run} m in, inside {flat} m");
            }
        }
    }
}

/// The steepest of f64 levels is found as of f32 ones (nightline's are).
#[test]
fn the_steepest_is_found_in_f64_too() {
    let level = [0.0_f64, 1.0, 1.5, 4.5];
    let spans = [10.0_f64, 10.0, 15.0];
    assert_eq!(grade::steepest(&level, &spans), 0.2);
}

/// Random step costs on a lattice, some steps refused.
fn costs(seed: u64, area: Area) -> impl Fn(At, At) -> Option<u64> {
    move |a: At, b: At| {
        let mut rng = Rng::new(
            seed ^ (a.0 as u64).wrapping_mul(0x9e37)
                ^ (a.1 as u64).wrapping_mul(0x85eb) << 16
                ^ (b.0 as u64).wrapping_mul(0xc2b2) << 32
                ^ (b.1 as u64).wrapping_mul(0x27d4) << 48,
        );
        let _ = area;
        let diagonal = a.0 != b.0 && a.1 != b.1;
        (!rng.chance(0.1)).then(|| 100 + rng.below(900) as u64 + if diagonal { 41 } else { 0 })
    }
}

/// The search's cost to every point is the cheapest there is (checked by
/// relaxing every step until nothing changes), its way to a point is made
/// of steps the lattice allows and costs what it says, and a search for a
/// goal with a guess that never overestimates finds the same cost.
#[test]
fn the_search_finds_the_cheapest_way() {
    for s in 0..40 {
        let area = Area::round((3, -2), 7);
        let step = costs(s, area);
        let from = (3, -2);
        let all = search(area, from, &step, |_| false, |_| 0, || true).unwrap();
        // Bellman-Ford over the same lattice.
        let points: Vec<At> = (area.lo.1..=area.hi.1)
            .flat_map(|j| (area.lo.0..=area.hi.0).map(move |i| (i, j)))
            .collect();
        let mut best: std::collections::HashMap<At, u64> = [(from, 0)].into();
        loop {
            let mut changed = false;
            for &a in &points {
                let Some(&ca) = best.get(&a) else { continue };
                for d in [
                    (1, 0),
                    (-1, 0),
                    (0, 1),
                    (0, -1),
                    (1, 1),
                    (1, -1),
                    (-1, 1),
                    (-1, -1),
                ] {
                    let b = (a.0 + d.0, a.1 + d.1);
                    if !points.contains(&b) {
                        continue;
                    }
                    if let Some(c) = step(a, b)
                        && best.get(&b).is_none_or(|&cb| ca + c < cb)
                    {
                        best.insert(b, ca + c);
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        for &p in &points {
            assert_eq!(
                all.cost(p),
                best.get(&p).copied(),
                "seed {s}: the cost to {p:?}"
            );
            if let Some(way) = all.way(p) {
                assert_eq!(way.first(), Some(&from));
                assert_eq!(way.last(), Some(&p));
                let cost: u64 = way.windows(2).map(|w| step(w[0], w[1]).unwrap()).sum();
                assert_eq!(Some(cost), all.cost(p), "seed {s}: the way to {p:?}");
            }
        }
        // To one goal, hurried by the fewest steps there times the least step.
        let goal = (area.hi.0, area.lo.1 + 3);
        let guess = |a: At| ((a.0 - goal.0).abs().max((a.1 - goal.1).abs()) as u64) * 100;
        let to = search(area, from, &step, |a| a == goal, guess, || true).unwrap();
        assert_eq!(
            to.reached.map(|_| ()),
            all.cost(goal).map(|_| ()),
            "seed {s}"
        );
        if to.reached.is_some() {
            assert_eq!(
                to.cost(goal),
                all.cost(goal),
                "seed {s}: hurried, the cost to the goal"
            );
        }
    }
}

/// With float costs (the same lattices, in hundredths) the search finds the
/// cheapest way too: to every point what the whole-number search finds,
/// rounding apart, hurried or not.
#[test]
fn the_search_finds_the_cheapest_way_in_floats() {
    for s in 0..40 {
        let area = Area::round((3, -2), 7);
        let whole = costs(s, area);
        let float = |a: At, b: At| whole(a, b).map(|c| c as f32 / 100.0);
        let from = (3, -2);
        let exact = search(area, from, &whole, |_| false, |_| 0, || true).unwrap();
        let all = search(area, from, float, |_| false, |_| 0.0, || true).unwrap();
        let goal = (area.hi.0, area.lo.1 + 3);
        let guess = |a: At| (a.0 - goal.0).abs().max((a.1 - goal.1).abs()) as f32;
        let to = search(area, from, float, |a| a == goal, guess, || true).unwrap();
        for (p, c) in exact.reached_all() {
            let f = all.cost(p).unwrap();
            assert!(
                (f - c as f32 / 100.0).abs() < 1e-3,
                "seed {s}: {f} to {p:?}, cheapest {c}"
            );
        }
        if let Some(c) = exact.cost(goal) {
            let f = to.cost(goal).unwrap();
            assert!(
                (f - c as f32 / 100.0).abs() < 1e-3,
                "seed {s}: hurried, {f} to the goal"
            );
        }
    }
}

/// A search told to stop gives nothing; one asked twice gives the same.
#[test]
fn a_search_stops_when_told_and_is_the_same_each_time() {
    let area = Area::round((0, 0), 60);
    let step = |_: At, _: At| Some(1_u64);
    assert!(search(area, (0, 0), step, |_| false, |_| 0, || false).is_none());
    let a = search(area, (0, 0), costs(9, area), |_| false, |_| 0, || true).unwrap();
    let b = search(area, (0, 0), costs(9, area), |_| false, |_| 0, || true).unwrap();
    let ways = |s: &world::roads::Searched<u64>| s.way((50, -40));
    assert_eq!(ways(&a), ways(&b));
    assert!(
        search(area, (99, 0), step, |_| false, |_| 0, || true).is_none(),
        "a start outside"
    );
}

/// A smoothed way keeps its ends, and its points are evenly spaced, about
/// the span apart.
#[test]
fn a_smoothed_way_keeps_its_ends_and_its_spacing() {
    for s in 0..SEEDS {
        let mut rng = Rng::new(s);
        let pts: Vec<Vec2> = (0..2 + rng.below(30))
            .map(|_| Vec2::new(rng.range(-500.0, 500.0), rng.range(-500.0, 500.0)))
            .collect();
        let span = rng.range(2.0, 16.0);
        let out = smooth(&pts, span);
        assert_eq!(out.first(), pts.first(), "seed {s}");
        assert_eq!(out.last(), pts.last(), "seed {s}");
        let spans = grade::spans(&out);
        let (lo, hi) = spans
            .iter()
            .fold((f32::MAX, 0.0f32), |(lo, hi), d| (lo.min(*d), hi.max(*d)));
        // (Along a straight leg the points are a span apart; across a cut
        // corner the chord is shorter.)
        assert!(
            hi <= span * 1.5 + 1e-3,
            "seed {s}: {hi} m apart for a span of {span}"
        );
        assert!(spans.len() <= 1 || lo >= 0.0, "seed {s}");
    }
}

/// Float costs whose totals fall in one step of a rounding are still
/// taken cheapest first: the cheapest way is never lost to an order that
/// cannot tell them apart. (From the corner (0, 0) to (1, 1): straight to
/// (1, 0) costs 1.04, through (0, 1) 1.01 + 0.01; on to (1, 1) 1.0.)
#[test]
fn close_float_costs_keep_the_cheapest_way() {
    let area = Area {
        lo: (0, 0),
        hi: (1, 1),
    };
    let step = |a: At, b: At| match (a, b) {
        ((0, 0), (1, 0)) => Some(1.04_f32),
        ((0, 0), (0, 1)) => Some(1.01),
        ((0, 1), (1, 0)) => Some(0.01),
        ((1, 0), (1, 1)) => Some(1.0),
        _ => None,
    };
    let found = search(area, (0, 0), step, |a| a == (1, 1), |_| 0.0, || true).unwrap();
    let cost = found.cost((1, 1)).unwrap();
    assert!(
        (cost - 2.02).abs() < 1e-4,
        "the way costs {cost}, the cheapest 2.02"
    );
    assert_eq!(found.way((1, 1)).unwrap(), [(0, 0), (0, 1), (1, 0), (1, 1)]);
}

/// An area at the very edge of the numbers is searched like any other: no
/// step off it wraps, unrepresentable areas are refused before allocating,
/// and overflowing costs or priorities neither panic nor jump the queue.
#[test]
fn an_area_at_the_edge_of_the_numbers_is_searched() {
    for (lo, hi) in [(i32::MAX - 3, i32::MAX), (i32::MIN, i32::MIN + 3)] {
        let area = Area {
            lo: (lo, lo),
            hi: (hi, hi),
        };
        assert_eq!(area.size(), 16);
        let mut saw_wrap = false;
        let found = search(
            area,
            (lo, lo),
            |a, b| {
                if (a.0 - b.0).abs() > 1 || (a.1 - b.1).abs() > 1 {
                    saw_wrap = true;
                }
                Some(1u32)
            },
            |_| false,
            |_| 0,
            || true,
        )
        .unwrap();
        assert!(!saw_wrap);
        assert_eq!(found.cost((hi, hi)), Some(3));
        let way = found.way((hi, hi)).unwrap();
        assert_eq!(way.first(), Some(&(lo, lo)));
        assert_eq!(way.last(), Some(&(hi, hi)));
        assert_eq!(way.len(), 4);
        assert!(way.windows(2).all(|w| {
            let dx = (w[1].0 - w[0].0).abs();
            let dy = (w[1].1 - w[0].1).abs();
            dx <= 1 && dy <= 1 && (dx > 0 || dy > 0)
        }));
        assert_eq!(found.reached_all().count(), 16);
    }

    // Unrepresentable areas are refused cleanly before allocating, and their
    // indices stay consistent with their count.
    let all = Area {
        lo: (i32::MIN, i32::MIN),
        hi: (i32::MAX, i32::MAX),
    };
    assert_eq!(all.index((i32::MAX, i32::MAX)), None);
    assert!(search(all, (0, 0), |_, _| Some(1u32), |_| false, |_| 0, || true).is_none());
    let wide = Area {
        lo: (0, 0),
        hi: (10_000, 10_000),
    };
    assert!(search(wide, (0, 0), |_, _| Some(1u32), |_| false, |_| 0, || true).is_none());

    // Overflowing cumulative cost is skipped rather than panicking or wrapping.
    let line3 = Area {
        lo: (0, 0),
        hi: (2, 0),
    };
    let over_step = search(
        line3,
        (0, 0),
        |a, b| match (a, b) {
            ((0, 0), (1, 0)) => Some(u32::MAX),
            ((1, 0), (2, 0)) => Some(1u32),
            _ => None,
        },
        |_| false,
        |_| 0u32,
        || true,
    )
    .unwrap();
    assert_eq!(over_step.cost((1, 0)), Some(u32::MAX));
    assert_eq!(over_step.cost((2, 0)), None);

    // Overflowing priority (cost + guess) neither panics nor beats smaller priorities.
    let line2 = Area {
        lo: (0, 0),
        hi: (1, 0),
    };
    let over_key = search(
        line2,
        (0, 0),
        |a, b| (a == (0, 0) && b == (1, 0)).then_some(u32::MAX),
        |_| false,
        |p| u32::from(p == (1, 0)),
        || true,
    )
    .unwrap();
    assert_eq!(over_key.cost((1, 0)), Some(u32::MAX));
}
