//! Each promise holds in every world of 1 to 64 (a world here is a seed for
//! the random shapes, sequences and grounds the test makes).

use crate::terrain::*;
use glam::{Vec2, Vec3};
use seed::{Noise, Rng};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

const WORLDS: u64 = 64;

fn each(mut check: impl FnMut(u64, &mut Rng)) {
    for w in 1..=WORLDS {
        check(w, &mut Rng::stream(w, 0x7e44, 0));
    }
}

/// Rolling ground of a world: smooth noise tens of metres high.
struct Hills(Noise);

impl Ground for Hills {
    fn height(&self, x: f32, z: f32) -> f32 {
        40.0 * self.0.at(x / 90.0, z / 90.0)
    }
    fn span(&self) -> f32 {
        0.5
    }
}

/// A tilted plane through the origin: `y = a x + b z`.
struct Tilt(f32, f32);

impl Ground for Tilt {
    fn height(&self, x: f32, z: f32) -> f32 {
        self.0 * x + self.1 * z
    }
    fn span(&self) -> f32 {
        3.0
    }
}

#[test]
fn a_planes_normal_is_its_own_and_a_ray_meets_it_where_it_should() {
    each(|w, r| {
        let plane = Tilt(r.range(-1.5, 1.5), r.range(-1.5, 1.5));
        let up = Vec3::new(-plane.0, 1.0, -plane.1).normalize();
        let at = Vec2::new(r.range(-500.0, 500.0), r.range(-500.0, 500.0));
        assert!(plane.normal(at.x, at.y).distance(up) < 1e-4, "world {w}");
        // A ray down at the plane from above meets it on it, near where the
        // line meets the plane.
        let from = Vec3::new(at.x, plane.height(at.x, at.y) + r.range(1.0, 50.0), at.y);
        let dir = Vec3::new(r.bipolar(), -1.0, r.bipolar());
        // How fast the ray comes down to the plane, and where they meet.
        let closing = plane.0 * dir.x + plane.1 * dir.z - dir.y;
        let t = (from.y - plane.height(from.x, from.z)) / closing;
        let hit = plane.ray(from, dir, 400.0);
        if !(closing > 0.0 && t < 390.0) {
            // It rises away from the ray, or they meet past its reach.
            assert_eq!(hit, None, "world {w}");
            return;
        }
        let Some(hit) = hit else {
            panic!("world {w}: the ray from {from} along {dir} never met the plane");
        };
        assert!(
            (hit.y - plane.height(hit.x, hit.z)).abs() < 0.05,
            "world {w}: {hit}"
        );
        assert!(
            hit.distance(from + dir * t) < 0.05,
            "world {w}: {hit} not {}",
            from + dir * t
        );
        // Straight up never meets it.
        assert_eq!(plane.ray(from, Vec3::Y, 400.0), None);
    });
}

#[test]
fn a_ray_over_hills_stops_at_the_first_ground_it_meets() {
    each(|w, r| {
        let hills = Hills(Noise::gradient(w, 1));
        // Aimed down at a point on the ground from 80 m over it: the hills
        // are 40 m either way, so 80 m past that point the ray is under
        // them, and it must meet the ground on the way.
        let q = Vec2::new(r.range(-900.0, 900.0), r.range(-900.0, 900.0));
        let target = Vec3::new(q.x, hills.height(q.x, q.y), q.y);
        let dir = Vec3::new(r.bipolar(), -r.range(0.3, 1.0), r.bipolar()).normalize();
        let from = target - dir * (80.0 / -dir.y);
        let max = 2.0 * from.distance(target);
        let Some(hit) = hills.ray(from, dir, max) else {
            panic!("world {w}: the ray from {from} at {target} never met the ground");
        };
        assert!(
            (hit.y - hills.height(hit.x, hit.z)).abs() < 0.05,
            "world {w}"
        );
        // The march's own steps before the hit are all above the ground
        // (what lies between two steps is not looked at: a step is a
        // sixtieth of the reach).
        let t = (hit - from).dot(dir);
        let step = max / 60.0;
        for k in 0..(t / step) as usize {
            let p = from + dir * (k as f32 * step);
            assert!(
                p.y > hills.height(p.x, p.z),
                "world {w}: a step under at {p}"
            );
        }
    });
}

#[test]
fn a_grid_holds_the_field_at_its_points_and_is_exact_for_a_plane_between_them() {
    each(|w, r| {
        let (a, b, c) = (r.range(-2.0, 2.0), r.range(-2.0, 2.0), r.range(-50.0, 50.0));
        let plane = move |p: Vec2| a * p.x + b * p.y + c;
        let lo = Vec2::new(r.range(-300.0, 300.0), r.range(-300.0, 300.0));
        let cell = r.range(0.5, 20.0);
        let (n, m) = (1 + r.below(40), 1 + r.below(40));
        let grid = Grid::bake(lo, cell, n, m, plane).unwrap();
        assert_eq!(grid.size(), (n, m));
        for j in 0..m {
            for i in 0..n {
                assert_eq!(grid.get(i, j).copied(), Some(plane(grid.point(i, j))));
            }
        }
        let tolerance = 1e-3 * (1.0 + c.abs() + (a.abs() + b.abs()) * (lo.length() + 40.0 * cell));
        for _ in 0..50 {
            let p = lo + Vec2::new(r.unit() * (n - 1) as f32, r.unit() * (m - 1) as f32) * cell;
            let got = grid.at(p);
            assert!(
                got.is_some_and(|h| (h - plane(p)).abs() < tolerance),
                "world {w}: {got:?} at {p}"
            );
        }
        // Off the lattice, and at what is not a number: nothing.
        assert_eq!(grid.at(lo - Vec2::splat(cell)), None);
        assert_eq!(grid.at(lo + Vec2::new(n as f32, 0.0) * cell), None);
        assert_eq!(grid.at(Vec2::NAN), None);
        assert_eq!(grid.get(n, 0), None);
    });
}

#[test]
fn grids_that_share_an_edge_agree_along_it() {
    each(|w, r| {
        let hills = Hills(Noise::gradient(w, 2));
        let f = |p: Vec2| hills.height(p.x, p.y);
        let cell = r.range(1.0, 8.0);
        let n = 16;
        let lo = Vec2::new(r.range(-500.0, 500.0), r.range(-500.0, 500.0));
        let left = Grid::bake(lo, cell, n, n, f).unwrap();
        let right = Grid::bake(lo + Vec2::X * (n - 1) as f32 * cell, cell, n, n, f).unwrap();
        for k in 0..=60 {
            let p = lo
                + Vec2::new(
                    (n - 1) as f32 * cell,
                    k as f32 / 60.0 * (n - 1) as f32 * cell,
                );
            let (a, b) = (left.at(p), right.at(p));
            assert!(
                matches!((a, b), (Some(a), Some(b)) if (a - b).abs() < 1e-3),
                "world {w}: {a:?} and {b:?} at {p}"
            );
        }
    });
}

#[test]
fn a_grid_with_a_row_that_failed_is_refused() {
    let half = Grid::bake(Vec2::ZERO, 1.0, 4, 4, |p| {
        assert!(p.y < 2.0, "a row the field cannot work out");
        p.x
    });
    assert_eq!(half, Err(work::Panicked));
}

#[test]
fn a_patch_works_each_point_out_once_and_keeps_it_when_the_window_moves() {
    each(|w, r| {
        let made = Cell::new(0usize);
        let value = |i: i64, j: i64| (i * 1_000 + j) as f64 + w as f64;
        let side = 4 + r.below(30);
        let mut patch: Patch<f64> = Patch::new((0, 0), side);
        let mut at = (0i64, 0i64);
        for _ in 0..40 {
            // A body moves a few points, now and then far.
            let far = r.chance(0.1);
            let reach = if far { 500.0 } else { 3.0 };
            at = (
                at.0 + (r.bipolar() * reach) as i64,
                at.1 + (r.bipolar() * reach) as i64,
            );
            let half = (side as i64 / 2 - 1).max(0);
            let (lo, hi) = ((at.0 - half, at.1 - half), (at.0 + half, at.1 + half));
            let known: Vec<(i64, i64)> = (lo.1..=hi.1)
                .flat_map(|j| (lo.0..=hi.0).map(move |i| (i, j)))
                .filter(|&(i, j)| patch.get(i, j).is_some())
                .collect();
            patch.follow(lo, hi);
            assert!(
                patch.holds(lo.0, lo.1) && patch.holds(hi.0, hi.1),
                "world {w}"
            );
            // What was known of the region still is, with its value.
            for &(i, j) in &known {
                assert_eq!(
                    patch.get(i, j),
                    Some(&value(i, j)),
                    "world {w}: ({i}, {j}) lost"
                );
            }
            for j in lo.1..=hi.1 {
                for i in lo.0..=hi.0 {
                    let before = made.get();
                    let got = patch.get_or(i, j, || {
                        made.set(made.get() + 1);
                        value(i, j)
                    });
                    assert_eq!(got, Some(&value(i, j)));
                    // A point already known is not worked out again.
                    if known.contains(&(i, j)) {
                        assert_eq!(made.get(), before, "world {w}: ({i}, {j}) worked out twice");
                    }
                }
            }
        }
        let (start, side) = patch.window();
        assert_eq!(patch.get_or(start.0 - 1, start.1, || 0.0), None);
        assert!(!patch.holds(start.0 + side as i64, start.1));
    });
}

#[test]
fn a_patch_follows_any_region_that_fits_it_whole() {
    each(|w, r| {
        let side = 1 + r.below(70);
        let mut patch: Patch<u8> = Patch::new((0, 0), side);
        // Every width up to the side, odd and even, anywhere.
        for width in 1..=side as i64 {
            for _ in 0..4 {
                let lo = (r.range(-1e6, 1e6) as i64, r.range(-1e6, 1e6) as i64);
                let tall = 1 + r.below(side) as i64;
                let hi = (lo.0 + width - 1, lo.1 + tall - 1);
                patch.follow(lo, hi);
                assert!(
                    patch.holds(lo.0, lo.1) && patch.holds(hi.0, hi.1),
                    "world {w}: {lo:?}..={hi:?} not held by {:?}",
                    patch.window()
                );
            }
        }
    });
}

#[test]
fn questions_far_past_any_lattice_are_answered_nothing() {
    let grid = Grid::bake(Vec2::ZERO, 1.0, 4, 4, |p| p.x).unwrap();
    for (i, j) in [
        (0, 1 << 62),
        (1 << 62, 0),
        (usize::MAX, usize::MAX),
        (0, usize::MAX),
    ] {
        assert_eq!(grid.get(i, j), None, "({i}, {j})");
    }
    let patch: Patch<u8> = Patch::new((0, 0), 8);
    for (i, j) in [
        (0, i64::MAX),
        (i64::MAX, 0),
        (i64::MIN, i64::MIN),
        (0, i64::MIN),
    ] {
        assert!(!patch.holds(i, j), "({i}, {j})");
        assert_eq!(patch.get_or(i, j, || 1), None);
    }
    let mut far: Patch<u8> = Patch::new((i64::MAX - 3, i64::MIN), 8);
    assert!(!far.holds(i64::MAX, i64::MIN + 8));
    far.follow((i64::MIN, i64::MIN), (i64::MIN + 2, i64::MIN + 2));
    assert!(far.holds(i64::MIN, i64::MIN));
}

#[test]
fn a_full_memo_forgets_its_oldest_and_keeps_the_newest_whatever_comes() {
    each(|w, r| {
        let most = 1 + r.below(20);
        let mut memo: Memo<u32, u64> = Memo::new(most);
        for _ in 0..400 {
            let key = r.below(3 * most) as u32;
            let value = r.next_u64();
            memo.insert(key, value);
            assert!(memo.len() <= most, "world {w}");
            assert_eq!(memo.get(&key), Some(&value), "world {w}");
        }
        // A key is forgotten only after `most` newer keys came.
        let mut memo: Memo<u32, u32> = Memo::new(most);
        for k in 0..(most as u32 * 3) {
            memo.get_or_insert_with(k, || k * 2);
            for older in k.saturating_sub(most as u32 - 1)..=k {
                assert_eq!(
                    memo.get(&older),
                    Some(&(older * 2)),
                    "world {w}: {older} forgotten at {k}"
                );
            }
            if k >= most as u32 {
                assert_eq!(memo.get(&(k - most as u32)), None, "world {w}");
            }
        }
    });
}

#[test]
fn a_memo_keeps_its_bound_when_working_a_thing_out_fails() {
    // Every way of failing among a few things kept two at a time: which of
    // eight questions fail, all 256 ways.
    for fails in 0..256u32 {
        let mut memo: Memo<u32, u32> = Memo::new(2);
        for k in 0..8u32 {
            let fail = fails >> k & 1 == 1;
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                *memo.get_or_insert_with(k, || {
                    assert!(!fail, "{k} cannot be worked out");
                    k
                })
            }));
            assert_eq!(made.is_err(), fail);
            assert!(
                memo.len() <= 2,
                "{} kept after {k} (fails {fails:08b})",
                memo.len()
            );
            assert_eq!(memo.get(&k).is_some(), !fail, "fails {fails:08b}");
        }
    }
}

/// A peek gives what is worked out, waits for nothing, works nothing out
/// and keeps nothing: what is being worked out is not there yet.
#[test]
fn a_peek_at_kept_works_nothing_out() {
    let kept: Kept<u32, u32> = Kept::new(1);
    assert_eq!(kept.peek(&1), None);
    assert_eq!(*kept.get(1, || 10), 10);
    assert_eq!(kept.peek(&1).as_deref(), Some(&10));
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let kept = &kept;
    std::thread::scope(|s| {
        s.spawn(move || {
            kept.get(2, || {
                let _ = wait.recv();
                20
            })
        });
        // (2 is being worked out, or about to be: it has pushed 1 out.)
        while kept.peek(&1).is_some() {
            std::thread::yield_now();
        }
        assert_eq!(kept.peek(&2), None, "not made yet");
        let _ = go.send(());
    });
    assert_eq!(kept.peek(&2).as_deref(), Some(&20));
    assert_eq!(kept.made(), 2, "peeks worked nothing out");
}

#[test]
fn whoever_asks_kept_while_a_thing_is_worked_out_waits_for_it() {
    let kept: Kept<u32, u32> = Kept::new(4);
    let (started, start) = std::sync::mpsc::channel();
    let asking = AtomicUsize::new(0);
    std::thread::scope(|s| {
        s.spawn(|| {
            kept.get(1, || {
                let _ = started.send(());
                // Held open until the others have asked (or a second has
                // passed: then they asked late and found it made).
                let t = std::time::Instant::now();
                while asking.load(Ordering::SeqCst) < 7 && t.elapsed().as_secs() < 1 {
                    std::thread::yield_now();
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
                10
            })
        });
        let _ = start.recv();
        for _ in 0..7 {
            s.spawn(|| {
                asking.fetch_add(1, Ordering::SeqCst);
                let v = kept.get(1, || panic!("worked out twice"));
                assert_eq!(*v, 10);
            });
        }
    });
    assert_eq!(asking.load(Ordering::SeqCst), 7);
    assert_eq!(kept.made(), 1);
}

#[test]
fn kept_works_each_thing_out_once_however_many_threads_ask_and_forgets_only_the_oldest() {
    let kept: Kept<u32, u32> = Kept::new(64);
    let made = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                for k in 0..64u32 {
                    let v = kept.get(k, || {
                        made.fetch_add(1, Ordering::Relaxed);
                        k + 1
                    });
                    assert_eq!(*v, k + 1);
                }
            });
        }
    });
    assert_eq!(made.load(Ordering::Relaxed), 64);
    assert_eq!(kept.made(), 64);
    // One more: only key 0, the oldest, is forgotten.
    kept.get(64, || 65);
    for k in 1..=64u32 {
        kept.get(k, || panic!("{k} was forgotten"));
    }
    assert_eq!(kept.made(), 65);
    kept.get(0, || 1);
    assert_eq!(kept.made(), 66);
}

mod drain {
    use super::{Rng, each};
    use crate::terrain::drain::{Basin, Drain, Lattice, Node};
    use glam::Vec2;
    use seed::Noise;
    use std::collections::HashMap;

    /// Rolling land with chance in its pulls, as a game's might be.
    struct Hills {
        land: Noise,
        seed: u64,
        sea: f32,
    }

    impl Basin for Hills {
        fn height(&self, at: Vec2) -> f32 {
            300.0 * self.land.at(at.x / 3000.0, at.y / 3000.0) + 0.01 * at.x
        }
        fn pull(&self, from: &Node, to: &Node, k: usize) -> f32 {
            let chance = seed::unit(seed::cell(self.seed, 9, from.i * 8 + k as i32, from.j));
            (from.z - to.z) + 20.0 * chance
        }
        fn runs(&self, node: &Node) -> bool {
            node.z > self.sea
        }
    }

    fn hills(w: u64, r: &mut Rng) -> Hills {
        Hills {
            land: Noise::gradient(w, 3),
            seed: w,
            sea: r.range(-200.0, 0.0),
        }
    }

    const N: i32 = 40;

    fn window() -> impl Iterator<Item = (i32, i32)> {
        (-N..N).flat_map(|j| (-N..N).map(move |i| (i, j)))
    }

    #[test]
    fn streams_run_down_to_a_neighbour_and_never_cross() {
        let mut crossings = 0;
        each(|w, r| {
            let basin = hills(w, r);
            let jitter = if w % 2 == 0 {
                Lattice::MOST_JITTER
            } else {
                r.range(0.0, 0.3)
            };
            let mut drain = Drain::new(Lattice::new(w, 1, 200.0, jitter), 20, 1 << 16);
            let mut streams = Vec::new();
            for (i, j) in window() {
                let n = drain.node(&basin, i, j);
                if let Some((di, dj)) = drain.down(&basin, i, j) {
                    let d = drain.node(&basin, di, dj);
                    assert!(d.z < n.z, "world {w}: ({i}, {j}) drains up");
                    assert!(Lattice::around(i, j).contains(&Some((di, dj))));
                    assert!(basin.runs(&n));
                    streams.push((n.at, d.at));
                }
            }
            assert!(streams.len() > 1000, "world {w}: {} streams", streams.len());
            // Bins of streams by the lattice's rows, to compare only near ones.
            let mut near: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
            for (k, (a, b)) in streams.iter().enumerate() {
                let c = ((*a + *b) * 0.5 / 400.0).floor();
                near.entry((c.x as i32, c.y as i32)).or_default().push(k);
            }
            for (k, &(a, b)) in streams.iter().enumerate() {
                let c = ((a + b) * 0.5 / 400.0).floor();
                for dj in -1..=1 {
                    for di in -1..=1 {
                        for &m in near
                            .get(&(c.x as i32 + di, c.y as i32 + dj))
                            .into_iter()
                            .flatten()
                        {
                            let (p, q) = streams[m];
                            let shared = a == p || a == q || b == p || b == q;
                            if m > k && !shared && crate::plane::crossing(a, b, p, q).is_some() {
                                crossings += 1;
                            }
                        }
                    }
                }
            }
        });
        assert_eq!(crossings, 0);
    }

    #[test]
    fn the_flow_is_the_capped_count_of_all_upstream_and_never_falls_downstream() {
        each(|w, r| {
            let basin = hills(w, r);
            let cap = 1 + r.below(30) as u32;
            let lattice = Lattice::new(w, 1, 200.0, 0.2);
            let mut drain = Drain::new(lattice, cap, 1 << 16);
            // Every stream of a wide window, and each point's whole upstream
            // counted directly.
            let all: Vec<(i32, i32)> = window().collect();
            let down: HashMap<(i32, i32), (i32, i32)> = all
                .iter()
                .filter_map(|&(i, j)| Some(((i, j), drain.down(&basin, i, j)?)))
                .collect();
            let mut size: HashMap<(i32, i32), u32> = HashMap::new();
            let mut by_height = all.clone();
            by_height.sort_by(|a, b| {
                let (za, zb) = (
                    drain.node(&basin, a.0, a.1).z,
                    drain.node(&basin, b.0, b.1).z,
                );
                zb.total_cmp(&za)
            });
            for p in &by_height {
                let s = *size.entry(*p).or_insert(0) + 1;
                size.insert(*p, s);
                if let Some(d) = down.get(p) {
                    *size.entry(*d).or_insert(0) += s;
                }
            }
            // Away from the window's edge (more than the cap in), the count is
            // the whole upstream's, capped.
            let inner = N - cap as i32 - 2;
            for (i, j) in window().filter(|&(i, j)| i.abs() < inner && j.abs() < inner) {
                let f = drain.flow(&basin, i, j);
                let whole = size.get(&(i, j)).copied().unwrap_or(1);
                assert_eq!(f, whole.min(cap), "world {w}: ({i}, {j}) cap {cap}");
                if let Some(&(di, dj)) = down.get(&(i, j)) {
                    assert!(drain.flow(&basin, di, dj) >= f, "world {w}: the flow falls");
                }
            }
        });
    }

    #[test]
    fn the_water_is_the_same_whatever_was_asked_before_and_however_little_is_kept() {
        each(|w, r| {
            let basin = hills(w, r);
            let lattice = Lattice::new(w, 2, 150.0, 0.25);
            let mut wide = Drain::new(lattice, 12, 1 << 16);
            let mut small = Drain::new(lattice, 12, 7);
            let asked: Vec<(i32, i32)> = (0..300)
                .map(|_| (r.range(-30.0, 30.0) as i32, r.range(-30.0, 30.0) as i32))
                .collect();
            let first: Vec<_> = asked
                .iter()
                .map(|&(i, j)| (wide.down(&basin, i, j), wide.flow(&basin, i, j)))
                .collect();
            let again: Vec<_> = asked
                .iter()
                .rev()
                .map(|&(i, j)| (small.down(&basin, i, j), small.flow(&basin, i, j)))
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            assert_eq!(first, again, "world {w}");
        });
    }

    /// The least turn of a lattice triangle (twice its signed area, side 1)
    /// over every way of moving its corners to the corners of their jitter
    /// squares of half-side `j`.
    fn least_turn(j: f32) -> f32 {
        let h = 0.866_025_4;
        // The two triangles of the lattice, each counter-clockwise.
        let triangles = [
            [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(0.5, h)],
            [Vec2::new(0.5, h), Vec2::new(1.0, 0.0), Vec2::new(1.5, h)],
        ];
        let corners = [
            Vec2::new(-j, -j),
            Vec2::new(j, -j),
            Vec2::new(j, j),
            Vec2::new(-j, j),
        ];
        let mut least = f32::INFINITY;
        for [a, b, c] in triangles {
            let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
            // (The second triangle is clockwise as listed: its turn is negated.)
            let sign = turn(a, b, c).signum();
            for da in corners {
                for db in corners {
                    for dc in corners {
                        least = least.min(sign * turn(a + da, b + db, c + dc));
                    }
                }
            }
        }
        least
    }

    #[test]
    fn no_triangle_of_the_lattice_turns_over_within_the_most_jitter() {
        assert!(least_turn(0.0) > 0.8);
        assert!(
            least_turn(Lattice::MOST_JITTER) > 0.0,
            "{}",
            least_turn(Lattice::MOST_JITTER)
        );
        assert!(
            least_turn(0.32) < 0.0,
            "the bound is near 0.317: {}",
            least_turn(0.32)
        );
    }

    #[test]
    fn the_edges_of_the_numbering_have_fewer_neighbours_and_never_wrap() {
        each(|w, r| {
            let basin = hills(w, r);
            let mut drain = Drain::new(Lattice::new(w, 4, 100.0, 0.2), 20, 64);
            for i in [i32::MIN, i32::MIN + 1, 0, i32::MAX - 1, i32::MAX] {
                for j in [i32::MIN, i32::MIN + 1, 0, i32::MAX - 1, i32::MAX] {
                    let near = |(ni, nj): (i32, i32)| {
                        (i64::from(ni) - i64::from(i)).abs() <= 1
                            && (i64::from(nj) - i64::from(j)).abs() <= 1
                    };
                    assert!(
                        drain.down(&basin, i, j).is_none_or(near),
                        "({i}, {j}) wraps"
                    );
                    assert!(
                        drain.ups(&basin, i, j).into_iter().all(near),
                        "({i}, {j}) wraps"
                    );
                    assert!(drain.flow(&basin, i, j) >= 1);
                }
            }
        });
    }

    #[test]
    fn a_point_lies_within_its_jitter_of_its_place_and_is_nearest_its_own() {
        each(|w, r| {
            let jitter = r.range(0.0, 0.5);
            let lattice = Lattice::new(w, 3, 100.0, jitter);
            let held = jitter.min(Lattice::MOST_JITTER);
            for _ in 0..200 {
                let (i, j) = (r.range(-1e4, 1e4) as i32, r.range(-1e4, 1e4) as i32);
                let shift = if j.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
                let place = Vec2::new((i as f32 + shift) * 100.0, j as f32 * lattice.row());
                let off = (lattice.point(i, j) - place).abs().max_element();
                assert!(off <= held * 100.0 + 0.5, "world {w}: {off} past {held}");
                assert_eq!(lattice.nearest(place), (i, j));
            }
        });
    }
}

mod works {
    use super::each;
    use crate::terrain::works::{Grading, On, Pad, Ribbon, Works};
    use glam::Vec2;
    use crate::plane::{Rect, Turned};

    /// A grading of the test's own: wider reaches, a gentler skirt.
    const GRADING: Grading = Grading {
        meet: 10.0,
        shoulder: 2.0,
        ribbon_skirt: 0.4,
        ribbon_free: 50.0,
        ribbon_reach: 80.0,
        pad_free: 70.0,
        pad_reach: 120.0,
    };

    struct Lot {
        shape: Turned,
        level: f32,
        slack: f32,
    }

    impl Pad for Lot {
        fn edge(&self, p: Vec2) -> f32 {
            self.shape.edge(p)
        }
        fn level(&self, _p: Vec2) -> f32 {
            self.level
        }
        fn slack(&self) -> f32 {
            self.slack
        }
        fn skirt(&self) -> f32 {
            0.5
        }
        fn bounds(&self) -> Rect {
            self.shape.bounds()
        }
    }

    /// A track: its middle, the height it runs at along it, its width.
    struct Track {
        line: Vec<Vec2>,
        at: Vec<f32>,
        width: f32,
    }

    impl Ribbon for Track {
        fn half(&self) -> f32 {
            0.5 * self.width
        }
        fn levels(&self) -> &[f32] {
            self.at.as_slice()
        }
        fn points(&self) -> &[Vec2] {
            self.line.as_slice()
        }
    }

    /// Wild land: hills and gullies tens of metres high.
    fn land(w: u64, p: Vec2) -> f32 {
        60.0 * seed::Noise::gradient(w, 4).at(p.x / 120.0, p.y / 120.0)
    }

    fn road(r: &mut seed::Rng) -> Track {
        let start = Vec2::new(r.range(-300.0, 300.0), r.range(-300.0, 300.0));
        let way = Vec2::from_angle(r.range(0.0, std::f32::consts::TAU));
        Track {
            line: (0..20).map(|k| start + way * (k as f32 * 30.0)).collect(),
            at: (0..20)
                .map(|k| 10.0 + k as f32 * r.range(-0.5, 0.5))
                .collect(),
            width: r.range(4.0, 10.0),
        }
    }

    #[test]
    fn a_pad_holds_its_ground_and_lets_it_go_at_its_grade() {
        each(|w, r| {
            let lot = Lot {
                shape: Turned {
                    centre: Vec2::new(r.range(-50.0, 50.0), r.range(-50.0, 50.0)),
                    along: Vec2::from_angle(r.range(0.0, 6.3)),
                    half: Vec2::new(r.range(5.0, 40.0), r.range(5.0, 40.0)),
                },
                level: r.range(-20.0, 20.0),
                slack: r.range(0.0, 3.0),
            };
            let (slack, level) = (lot.slack, lot.level);
            let works: Works<Lot, Track> = Works::new(
                Rect::around(Vec2::ZERO, 400.0),
                32.0,
                GRADING,
                vec![lot],
                Vec::new(),
            );
            for _ in 0..300 {
                let p = Vec2::new(r.range(-300.0, 300.0), r.range(-300.0, 300.0));
                let wild = land(w, p);
                let (h, on) = works.apply(p, wild);
                let e = works.pads()[0].edge(p).max(0.0);
                let may = slack + 0.5 * e + 0.2 * (e - GRADING.pad_free).max(0.0).powi(2);
                if e < GRADING.pad_reach {
                    assert!(
                        (h - level).abs() <= may + 1e-3,
                        "world {w}: {h} off {level} by more than {may}"
                    );
                    // The land keeps its own shape where it is within the cone.
                    if (wild - level).abs() <= may {
                        assert!((h - wild).abs() < 1e-4, "world {w}: {h} for {wild}");
                    }
                } else {
                    assert_eq!(h, wild, "world {w}: past its reach");
                }
                assert_eq!(on == On::Pad(0), works.pads()[0].edge(p) <= 0.0);
            }
        });
    }

    #[test]
    fn a_pad_with_no_slack_or_slack_that_is_not_a_number_holds_its_ground_to_its_level() {
        for slack in [-5.0, f32::NAN, f32::NEG_INFINITY] {
            let lot = Lot {
                shape: Turned {
                    centre: Vec2::ZERO,
                    along: Vec2::X,
                    half: Vec2::splat(10.0),
                },
                level: 3.0,
                slack,
            };
            let works: Works<Lot, Track> = Works::new(
                Rect::around(Vec2::ZERO, 200.0),
                16.0,
                GRADING,
                vec![lot],
                Vec::new(),
            );
            assert_eq!(
                works.apply(Vec2::new(2.0, -4.0), 40.0),
                (3.0, On::Pad(0)),
                "slack {slack}"
            );
            let (h, _) = works.apply(Vec2::new(30.0, 0.0), 40.0);
            assert!(h.is_finite() && h < 40.0, "slack {slack}: {h}");
        }
    }

    #[test]
    fn a_road_holds_its_strip_to_its_level_and_its_sides_come_back_to_the_land() {
        each(|w, r| {
            let road = road(r);
            let works: Works<Lot, Track> = Works::new(
                Rect::around(Vec2::ZERO, 900.0),
                32.0,
                GRADING,
                Vec::new(),
                vec![road],
            );
            let rd = &works.ribbons()[0];
            let (line, at, half) = (rd.points(), rd.levels(), rd.half());
            let (first, last) = (line[0], line[19]);
            let held = half + GRADING.shoulder;
            for _ in 0..300 {
                let k = r.below(19);
                let (a, b) = (line[k], line[k + 1]);
                let t = r.unit();
                let across = (b - a).normalize().perp() * r.range(-held, held);
                let p = a.lerp(b, t) + across;
                // Its level there, from the nearest stretch's ends.
                let level = at[k] + (at[k + 1] - at[k]) * t;
                let (h, on) = works.apply(p, land(w, p));
                assert!(
                    (h - level).abs() < 0.05,
                    "world {w}: {h} on a road at {level}"
                );
                assert_eq!(on == On::Ribbon(0), crate::plane::near(p, first, last).0 <= half);
                // Far off, the land as it was.
                let far = p + (b - a).normalize().perp() * 200.0;
                if crate::plane::near(far, first, last).0 > GRADING.ribbon_reach + held {
                    assert_eq!(works.apply(far, land(w, far)).0, land(w, far));
                }
            }
        });
    }

    #[test]
    fn where_many_roads_meet_the_ground_is_one_surface_at_their_level() {
        each(|w, r| {
            // A dozen roads out from one point, all leaving it at one level.
            let centre = Vec2::new(r.range(-50.0, 50.0), r.range(-50.0, 50.0));
            let level = r.range(-10.0, 30.0);
            let roads: Vec<Track> = (0..12)
                .map(|k| {
                    let way = Vec2::from_angle(
                        k as f32 / 12.0 * std::f32::consts::TAU + r.range(0.0, 0.3),
                    );
                    Track {
                        line: (0..6).map(|n| centre + way * (n as f32 * 40.0)).collect(),
                        at: (0..6)
                            .map(|n| level + n as f32 * r.range(-1.0, 1.0))
                            .collect(),
                        width: r.range(4.0, 8.0),
                    }
                })
                .collect();
            let works: Works<Lot, Track> = Works::new(
                Rect::around(Vec2::ZERO, 600.0),
                16.0,
                GRADING,
                Vec::new(),
                roads,
            );
            // At the junction and a little round it, every road holds the
            // ground: it is their shared level.
            for _ in 0..50 {
                let p = centre + Vec2::new(r.bipolar(), r.bipolar()) * 1.5;
                let (h, on) = works.apply(p, land(w, p));
                assert!(
                    (h - level).abs() < 0.2,
                    "world {w}: {h} at a junction at {level}"
                );
                assert!(matches!(on, On::Ribbon(_)), "world {w}: {on:?}");
            }
        });
    }

    #[test]
    fn pieces_of_the_world_shape_their_shared_ground_alike() {
        each(|w, r| {
            let make = |area: Rect, r: &mut seed::Rng| -> Works<Lot, Track> {
                let mut r = *r;
                let lots = (0..4)
                    .map(|_| Lot {
                        shape: Turned {
                            centre: Vec2::new(r.range(-200.0, 200.0), r.range(-200.0, 200.0)),
                            along: Vec2::from_angle(r.range(0.0, 6.3)),
                            half: Vec2::new(r.range(5.0, 30.0), r.range(5.0, 30.0)),
                        },
                        level: r.range(-20.0, 20.0),
                        slack: r.range(0.0, 3.0),
                    })
                    .collect();
                let roads = (0..3).map(|_| road(&mut r)).collect();
                Works::new(area, 16.0, GRADING, lots, roads)
            };
            let left = make(
                Rect {
                    lo: Vec2::new(-400.0, -400.0),
                    hi: Vec2::new(0.0, 400.0),
                },
                r,
            );
            let right = make(
                Rect {
                    lo: Vec2::new(0.0, -400.0),
                    hi: Vec2::new(400.0, 400.0),
                },
                r,
            );
            for _ in 0..300 {
                let p = Vec2::new(r.range(-100.0, 100.0), r.range(-400.0, 400.0));
                let h = land(w, p);
                assert_eq!(left.apply(p, h), right.apply(p, h), "world {w} at {p}");
            }
        });
    }
}

mod chunks {
    use super::each;
    use crate::terrain::chunks::{Builds, Key, Selection, Tiling, select};
    use glam::DVec2;
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use work::Budget;

    const TOP: u8 = 7;

    fn tiling() -> Tiling {
        Tiling {
            origin: DVec2::new(-1000.0, 500.0),
            finest: 16.0,
        }
    }

    /// Whether `a` lies within `b` (or is it).
    fn within(a: Key, b: Key) -> bool {
        a.level <= b.level && a.at_least(b.level) == b
    }

    /// The chunks a game has built, by chance: each square built with
    /// chance `p` (the roots too).
    fn built_by_chance(w: u64, p: f32) -> impl Fn(Key) -> bool {
        move |k: Key| {
            let h = seed::cell(w, u64::from(k.level), k.i, k.j);
            seed::unit(h) < p
        }
    }

    fn split_near(eye: DVec2) -> impl Fn(Key) -> bool {
        move |k: Key| tiling().distance(k, eye) < tiling().size(k.level) * 2.0
    }

    #[test]
    fn the_drawn_squares_cover_the_built_roots_once_whatever_is_built() {
        each(|w, r| {
            let eye = DVec2::new(
                f64::from(r.range(-1500.0, 1500.0)),
                f64::from(r.range(-1500.0, 1500.0)),
            );
            let roots: Vec<Key> = (-1..=1)
                .flat_map(|j| (-1..=1).map(move |i| Key { level: TOP, i, j }))
                .collect();
            let built = built_by_chance(w, r.range(0.3, 1.0));
            let Selection {
                drawn,
                wanted,
                visited,
            } = select(roots.clone(), split_near(eye), &built);
            // Only built squares are drawn, each inside a root, none inside
            // another: the drawn area is the built roots' area.
            let size = |k: Key| tiling().size(k.level).powi(2);
            let area: f64 = drawn.iter().map(|&k| size(k)).sum();
            let roots_built: f64 = roots.iter().filter(|&&k| built(k)).map(|&k| size(k)).sum();
            assert!(
                (area - roots_built).abs() < 1e-6 * roots_built.max(1.0),
                "world {w}: {area} of {roots_built}"
            );
            for (n, &a) in drawn.iter().enumerate() {
                assert!(built(a), "world {w}: {a:?} drawn unbuilt");
                for &b in &drawn[n + 1..] {
                    assert!(
                        !within(a, b) && !within(b, a),
                        "world {w}: {a:?} and {b:?} overlap"
                    );
                }
            }
            // A wanted square is not built, and is an unbuilt root or the
            // child of a drawn square.
            for &k in &wanted {
                assert!(!built(k), "world {w}");
                let parent_drawn = k.parent().is_some_and(|p| drawn.contains(&p));
                assert!(
                    roots.contains(&k) || parent_drawn,
                    "world {w}: {k:?} wanted out of nowhere"
                );
            }
            assert!(drawn.iter().all(|k| visited.contains(k)));
        });
    }

    #[test]
    fn with_everything_built_the_finest_square_lies_under_the_eye() {
        each(|w, r| {
            let eye = DVec2::new(
                f64::from(r.range(-1500.0, 1500.0)),
                f64::from(r.range(-1500.0, 1500.0)),
            );
            let root = tiling().key_at(eye, TOP);
            let s = select([root], split_near(eye), |_| true);
            let under = tiling().key_at(eye, 0);
            assert!(s.drawn.contains(&under), "world {w}: {under:?} not drawn");
            assert!(s.wanted.is_empty());
            // And the squares grow coarser away from the eye.
            for &k in &s.drawn {
                let d = tiling().distance(k, eye);
                assert!(
                    k.level == 0 || d >= tiling().size(k.level) * 2.0 - 1e-6,
                    "world {w}: {k:?} too coarse at {d}"
                );
            }
        });
    }

    #[test]
    fn a_key_knows_its_family_and_its_place() {
        each(|w, r| {
            let level = r.below(10) as u8;
            let k = Key {
                level: level + 1,
                i: r.range(-1e6, 1e6) as i32,
                j: r.range(-1e6, 1e6) as i32,
            };
            let Some(children) = k.children() else {
                panic!("world {w}")
            };
            for c in children {
                assert_eq!(c.parent(), Some(k));
                assert_eq!(c.at_least(k.level), k);
                let centre = tiling().centre(c);
                assert_eq!(tiling().key_at(centre, c.level), c, "world {w}");
                assert_eq!(tiling().key_at(centre, k.level), k, "world {w}");
                assert_eq!(tiling().distance(k, centre), 0.0);
            }
            assert_eq!(
                Key {
                    level: 0,
                    i: 1,
                    j: 1
                }
                .children(),
                None
            );
            assert_eq!(
                Key {
                    level: 1,
                    i: i32::MAX,
                    j: 0
                }
                .children(),
                None
            );
        });
    }

    /// Frames of a game: the eye asks for what `select` wants, the builds
    /// come in, and some squares can never be built (their build panics).
    /// However many frames pass, the ground drawn never has a hole; a square
    /// that cannot be built is attempted exactly `tries` times, then given up
    /// on, reported once and never attempted again.
    #[test]
    fn a_square_whose_build_fails_leaves_its_parent_drawn_never_a_hole() {
        each(|w, r| {
            let eye = DVec2::new(
                f64::from(r.range(-500.0, 500.0)),
                f64::from(r.range(-500.0, 500.0)),
            );
            let root = tiling().key_at(eye, 5);
            let broken = move |k: &Key| {
                seed::unit(seed::cell(w, 77, k.i + 31 * i32::from(k.level), k.j)) < 0.2
                    && k.level < 5
            };
            let attempts: Arc<Mutex<std::collections::HashMap<Key, u32>>> = Arc::default();
            let tried = Arc::clone(&attempts);
            let mut builds: Builds<Key, ()> = Builds::new(
                work::Pool::new("test chunks", 2, Budget::of(2), move |k: &Key| {
                    if let Ok(mut t) = tried.lock() {
                        *t.entry(*k).or_insert(0) += 1;
                    }
                    assert!(!broken(k), "a square that cannot be built");
                }),
                3,
            );
            let mut built: HashSet<Key> = HashSet::from([root]);
            let mut given_up = Vec::new();
            for _ in 0..40 {
                let s = select([root], split_near(eye), |k| built.contains(&k));
                // No hole: the drawn squares are the root's area.
                let area: f64 = s
                    .drawn
                    .iter()
                    .map(|&k| tiling().size(k.level).powi(2))
                    .sum();
                assert!(
                    (area - tiling().size(5).powi(2)).abs() < 1e-6,
                    "world {w}: a hole"
                );
                builds.ask(s.wanted);
                let taken = builds.finish();
                built.extend(taken.built.into_iter().map(|(k, ())| k));
                given_up.extend(taken.given_up);
            }
            let attempts = attempts.lock().map(|a| a.clone()).unwrap_or_default();
            let once: HashSet<Key> = given_up.iter().copied().collect();
            assert_eq!(once.len(), given_up.len(), "world {w}: reported twice");
            assert!(!given_up.is_empty(), "world {w}: nothing given up on");
            for (k, &n) in &attempts {
                if broken(k) {
                    // (The eye stays: a broken square stays wanted, so it is
                    // tried until given up.)
                    assert_eq!(n, 3, "world {w}: {k:?} attempted {n} times");
                    assert!(
                        once.contains(k) && builds.given_up(k),
                        "world {w}: {k:?} not given up"
                    );
                } else {
                    assert_eq!(n, 1, "world {w}: {k:?} built {n} times");
                }
            }
        });
    }

    /// A square built but not usable (its mesh does not fit, say) counts as
    /// a failed build: asked for again until it has failed `tries` times,
    /// then given up on, said once and never built again.
    #[test]
    fn a_build_the_game_cannot_use_is_given_up_after_its_tries() {
        let attempts = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let n = Arc::clone(&attempts);
        let mut builds: Builds<Key, ()> = Builds::new(
            work::Pool::new("test unusable", 1, Budget::of(1), move |_: &Key| {
                n.fetch_add(1, Ordering::SeqCst);
            }),
            3,
        );
        let key = Key {
            level: 0,
            i: 4,
            j: -2,
        };
        let mut said = 0;
        for _ in 0..10 {
            builds.ask([key]);
            let taken = builds.finish();
            said += taken.given_up.len();
            for (k, ()) in taken.built {
                // The game cannot use it.
                if builds.failed(k) {
                    said += 1;
                }
            }
        }
        assert_eq!(attempts.load(Ordering::SeqCst), 3);
        assert_eq!(said, 1);
        assert!(builds.given_up(&key));
    }

    /// After the eye jumps, the first square built is the nearest one to
    /// where it landed: what was asked before waits no more, and only what
    /// a thread had already started is finished first.
    #[test]
    fn after_a_jump_the_nearest_square_is_built_first() {
        let started = Arc::new(AtomicBool::new(false));
        let go = Arc::new(AtomicBool::new(false));
        let order = Arc::new(Mutex::new(Vec::new()));
        let (s, g, o) = (Arc::clone(&started), Arc::clone(&go), Arc::clone(&order));
        let mut builds: Builds<Key, ()> = Builds::new(
            work::Pool::new("test jump", 1, Budget::of(1), move |k: &Key| {
                // The first square held until the eye has jumped.
                s.store(true, Ordering::SeqCst);
                while !g.load(Ordering::SeqCst) {
                    std::thread::yield_now();
                }
                if let Ok(mut o) = o.lock() {
                    o.push(*k);
                }
            }),
            1,
        );
        let before: Vec<Key> = (0..50).map(|i| Key { level: 0, i, j: 0 }).collect();
        builds.ask(before.clone());
        while !started.load(Ordering::SeqCst) {
            std::thread::yield_now();
        }
        // The eye jumps: the squares round it, nearest first.
        let eye = DVec2::new(5000.0, 5000.0);
        let mut after: Vec<Key> = (-3..=3)
            .flat_map(|j| (-3..=3).map(move |i| (i, j)))
            .map(|(i, j)| {
                let k = tiling().key_at(eye, 0);
                Key {
                    level: 0,
                    i: k.i + i,
                    j: k.j + j,
                }
            })
            .collect();
        after.sort_by(|a, b| {
            tiling()
                .distance(*a, eye)
                .total_cmp(&tiling().distance(*b, eye))
        });
        builds.ask(after.clone());
        go.store(true, Ordering::SeqCst);
        builds.finish();
        let order = order.lock().map(|o| o.clone()).unwrap_or_default();
        // The square already being built, then the nearest after the jump.
        assert_eq!(order.first(), before.first());
        assert_eq!(order.get(1), after.first(), "{order:?}");
        assert_eq!(
            &order[1..],
            &after[..],
            "the rest nearest first, none of the old"
        );
    }
}
