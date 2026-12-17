//! What the lot cutters promise, over many seeds.

use glam::DVec2;
use seed::Rng;
use settle::{Rect, fit, grid, overlapping, rim, row};

const SEEDS: u64 = 300;

/// A block somewhere, 10 to 400 m a side.
fn block(rng: &mut Rng) -> Rect {
    let lo = DVec2::new(
        f64::from(rng.range(-500.0, 500.0)),
        f64::from(rng.range(-500.0, 500.0)),
    );
    let size = DVec2::new(
        f64::from(rng.range(10.0, 400.0)),
        f64::from(rng.range(10.0, 400.0)),
    );
    Rect::of(lo, lo + size)
}

/// Whether `inner` lies within `outer` (a micrometre given for rounding).
fn within(inner: &Rect, outer: &Rect) -> bool {
    let e = 1e-6;
    inner.lo().cmpge(outer.lo() - e).all() && inner.hi().cmple(outer.hi() + e).all()
}

/// A row's pieces follow on from its start with no gap, each `least..most`
/// wide but the last (which takes what a full piece would leave short), and
/// what is left uncut at the end is no more than `rest`.
#[test]
fn a_row_covers_its_line_in_pieces_of_its_widths() {
    for s in 0..SEEDS {
        let mut rng = Rng::new(s);
        let from = f64::from(rng.range(-100.0, 100.0));
        let to = from + f64::from(rng.range(0.0, 600.0));
        let least = f64::from(rng.range(2.0, 30.0));
        let most = least + f64::from(rng.range(0.0, 30.0));
        let rest = f64::from(rng.range(0.0, 12.0));
        let pieces = row(from, to, (least, most), rest, &mut rng);
        let mut at = from;
        for (k, &(a, wide)) in pieces.iter().enumerate() {
            assert_eq!(a, at, "seed {s}: piece {k} starts where the last ended");
            assert!(wide > 0.0, "seed {s}: piece {k} has no width");
            if k + 1 < pieces.len() {
                assert!(
                    (least..=most).contains(&wide),
                    "seed {s}: piece {k} {wide} m"
                );
            } else {
                assert!(wide <= most + least, "seed {s}: the last piece {wide} m");
            }
            at = a + wide;
        }
        assert!(at <= to + 1e-9, "seed {s}: the row runs past its end");
        assert!(
            to - at <= rest + 1e-9,
            "seed {s}: {} m left uncut, at most {rest}",
            to - at
        );
    }
}

/// A block's grid: every lot inside it, none longer than its most a side,
/// none overlapping another, and every two at least the gap apart.
#[test]
fn a_grid_keeps_its_lots_inside_apart_and_within_size() {
    for s in 0..SEEDS {
        let mut rng = Rng::new(s);
        let r = block(&mut rng);
        let most = f64::from(rng.range(12.0, 120.0));
        let gap = f64::from(rng.range(0.0, 8.0));
        let mut lots = Vec::new();
        grid(r, most, gap, &mut rng, &mut lots);
        assert!(!lots.is_empty(), "seed {s}");
        for lot in &lots {
            assert!(within(lot, &r), "seed {s}: a lot outside its block");
            assert!(
                lot.h.max_element() * 2.0 <= most + 1e-9,
                "seed {s}: a lot {} m long",
                lot.h.max_element() * 2.0
            );
        }
        // Grown by just under half the gap each, still none overlap.
        let grown: Vec<Rect> = lots
            .iter()
            .map(|l| Rect {
                c: l.c,
                h: l.h + DVec2::splat((gap * 0.5 - 1e-6).max(0.0)),
            })
            .collect();
        assert_eq!(
            overlapping(&grown, 0.0),
            None,
            "seed {s}: two lots closer than the gap"
        );
    }
}

/// A block's rim: every lot inside the block, none overlapping, each facing
/// the side of the block it is nearest.
#[test]
fn a_rim_keeps_its_lots_inside_apart_and_facing_their_street() {
    for s in 0..SEEDS {
        let mut rng = Rng::new(s);
        let r = block(&mut rng);
        let deep = f64::from(rng.range(6.0, 30.0));
        let least = f64::from(rng.range(5.0, 25.0));
        let most = least + f64::from(rng.range(0.0, 25.0));
        let lots = rim(r, (deep, least, most), &mut rng);
        let rects: Vec<Rect> = lots.iter().map(|l| l.0).collect();
        let pair = overlapping(&rects, 1e-6);
        assert_eq!(
            pair,
            None,
            "seed {s}: two lots of the rim overlap: {:?}",
            pair.map(|(a, b)| (rects[a], rects[b]))
        );
        for (lot, front) in &lots {
            assert!(within(lot, &r), "seed {s}: a lot outside its block");
            // Its front edge, the way it faces, is on the block's edge.
            let edge = lot.c + *front * lot.h;
            let block_edge = r.c + *front * r.h;
            let off = (edge - block_edge) * front.abs();
            assert!(
                off.length() < 1e-6,
                "seed {s}: a lot faces away from its street"
            );
        }
    }
}

/// The parts `fit` keeps are clear by the game's rule, inside the lot and
/// never overlapping; one it is given clear is kept whole.
#[test]
fn fit_keeps_only_clear_parts() {
    for s in 0..SEEDS {
        let mut rng = Rng::new(s);
        let r = block(&mut rng);
        // Some round holes in the ground.
        let holes: Vec<(DVec2, f64)> = (0..rng.below(6))
            .map(|_| {
                let p =
                    r.lo() + r.h * 2.0 * DVec2::new(f64::from(rng.unit()), f64::from(rng.unit()));
                (p, f64::from(rng.range(2.0, 40.0)))
            })
            .collect();
        let clear = |q: Rect| {
            holes.iter().all(|(p, rad)| {
                let near = p.clamp(q.lo(), q.hi());
                near.distance(*p) >= *rad
            })
        };
        let mut parts = Vec::new();
        fit(r, 3.4, 7.0, &clear, &mut parts);
        assert_eq!(overlapping(&parts, 1e-6), None, "seed {s}");
        for part in &parts {
            assert!(clear(*part), "seed {s}: a part that is not clear");
            assert!(within(part, &r), "seed {s}: a part outside its lot");
        }
        if holes.is_empty() {
            assert_eq!(parts, [r], "seed {s}: a clear lot is kept whole");
        }
    }
}

/// `overlapping` finds two lots that share ground, and passes over two that
/// only touch.
#[test]
fn overlapping_finds_lots_that_share_ground() {
    let a = Rect::of(DVec2::ZERO, DVec2::new(10.0, 10.0));
    let touching = Rect::of(DVec2::new(10.0, 0.0), DVec2::new(20.0, 10.0));
    let over = Rect::of(DVec2::new(19.0, 9.0), DVec2::new(25.0, 15.0));
    assert_eq!(overlapping(&[a, touching], 0.0), None);
    assert_eq!(overlapping(&[over, a, touching], 0.0), Some((0, 2)));
}

/// Every cut returns, whatever it is given: no width, a negative rest or
/// size, NaN, a gap wider than the block or under nought, a start too large
/// for a piece to move, a rule that is never clear.
#[test]
fn every_cut_returns_whatever_it_is_given() {
    let block = Rect::of(DVec2::ZERO, DVec2::new(400.0, 300.0));
    let nan = Rect {
        c: DVec2::splat(f64::NAN),
        h: DVec2::splat(f64::NAN),
    };
    type Cut = Box<dyn FnOnce() + Send>;
    let cases: Vec<(&str, Cut)> = vec![
        (
            "a row of no widths",
            Box::new(|| drop(row(0.0, 100.0, (0.0, 0.0), 0.0, &mut Rng::new(1)))),
        ),
        (
            "a row with a negative rest",
            Box::new(|| drop(row(0.0, 100.0, (5.0, 10.0), -1.0, &mut Rng::new(1)))),
        ),
        (
            "a row of negative widths",
            Box::new(|| drop(row(0.0, 100.0, (-10.0, -5.0), 0.0, &mut Rng::new(1)))),
        ),
        (
            "a row of NaN widths",
            Box::new(|| drop(row(0.0, 100.0, (f64::NAN, 10.0), 0.0, &mut Rng::new(1)))),
        ),
        (
            "a grid of negative size",
            Box::new(move || grid(block, -1.0, 0.0, &mut Rng::new(1), &mut Vec::new())),
        ),
        (
            "a grid of no size",
            Box::new(move || grid(block, 0.0, 0.0, &mut Rng::new(1), &mut Vec::new())),
        ),
        (
            "a grid with a gap wider than the block",
            Box::new(move || grid(block, 10.0, 500.0, &mut Rng::new(1), &mut Vec::new())),
        ),
        (
            "a grid with a negative gap",
            Box::new(move || grid(block, 10.0, -1000.0, &mut Rng::new(1), &mut Vec::new())),
        ),
        (
            "a row from too far out for its pieces to move it",
            Box::new(|| drop(row(1e17, 2e17, (1.0, 1.0), 0.0, &mut Rng::new(1)))),
        ),
        (
            "a grid of a NaN block",
            Box::new(move || grid(nan, 10.0, 1.0, &mut Rng::new(1), &mut Vec::new())),
        ),
        (
            "a fit never clear, of no sizes",
            Box::new(move || fit(block, 0.0, 0.0, &|_| false, &mut Vec::new())),
        ),
        (
            "a fit never clear, of negative sizes",
            Box::new(move || fit(block, -1.0, -1.0, &|_| false, &mut Vec::new())),
        ),
        (
            "a fit of a NaN lot",
            Box::new(move || fit(nan, 3.4, 7.0, &|_| false, &mut Vec::new())),
        ),
        (
            "a rim of no widths",
            Box::new(move || drop(rim(block, (10.0, 0.0, 0.0), &mut Rng::new(1)))),
        ),
    ];
    for (what, cut) in cases {
        let (done, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            cut();
            let _ = done.send(());
        });
        assert!(
            wait.recv_timeout(std::time::Duration::from_secs(10))
                .is_ok(),
            "{what}: still cutting after 10 s"
        );
    }
}

/// Negative or NaN gap behaves identically to zero gap, a stuck row emits no
/// piece, and unsupported huge subdivisions are refused without allocating.
#[test]
fn settle_edge_contracts_match_documented_bounds() {
    let block = Rect::of(DVec2::ZERO, DVec2::new(200.0, 150.0));
    let (mut zero, mut neg, mut nan) = (Vec::new(), Vec::new(), Vec::new());
    grid(block, 30.0, 0.0, &mut Rng::new(7), &mut zero);
    grid(block, 30.0, -50.0, &mut Rng::new(7), &mut neg);
    grid(block, 30.0, f64::NAN, &mut Rng::new(7), &mut nan);
    assert!(!zero.is_empty());
    assert_eq!(neg, zero);
    assert_eq!(nan, zero);

    // At 1e17, +1.0 rounds back to 1e17, so the stuck row emits nothing.
    assert!(row(1e17, 1e17 + 32.0, (1.0, 1.0), 0.0, &mut Rng::new(1)).is_empty());

    // Huge subdivisions and subnormal `most` overflow are refused immediately.
    assert!(row(0.0, 1e16, (1.0, 1.0), 0.0, &mut Rng::new(1)).is_empty());
    let mut huge = Vec::new();
    grid(
        Rect::of(DVec2::ZERO, DVec2::splat(1e10)),
        1.0,
        0.0,
        &mut Rng::new(1),
        &mut huge,
    );
    assert!(huge.is_empty());
    let mut subnormal = Vec::new();
    grid(
        Rect::of(DVec2::ZERO, DVec2::splat(2.0)),
        f64::from_bits(1),
        0.0,
        &mut Rng::new(1),
        &mut subnormal,
    );
    assert!(subnormal.is_empty());
}
