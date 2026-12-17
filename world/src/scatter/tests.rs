//! The promises hold in every world of 1 to 64.

use crate::scatter::{Refused, Scatter, Spot, dependence};
use crate::plane::{Rect, Vec2};

const WORLDS: u64 = 64;

/// The part of `x` below its first `bits` binary places: what a draw that
/// shares bits with `x` would follow.
fn fine(x: f32, bits: i32) -> f32 {
    (x * 2f32.powi(bits)).fract()
}

/// A spot's three draws after its point.
fn draws(mut s: Spot) -> [f32; 3] {
    [s.dice.unit(), s.dice.unit(), s.dice.unit()]
}

#[test]
fn what_a_spot_draws_is_unrelated_to_its_place_to_its_other_draws_and_to_its_neighbours() {
    for world in 1..=WORLDS {
        let scatter = Scatter::new(world, 0x51ed, 3.0);
        let (mut offset, mut column, mut first, mut second, mut third, mut beside) =
            (vec![], vec![], vec![], vec![], vec![], vec![]);
        for j in -32..32 {
            for i in -32..32 {
                let s = scatter.spot(i, j);
                let o = s.at / scatter.size() - Vec2::new(i as f32, j as f32);
                let [a, b, c] = draws(s);
                offset.push(o);
                column.push((i.rem_euclid(8)) as f32 / 8.0);
                first.push(a);
                second.push(b);
                third.push(c);
                beside.push(draws(scatter.spot(i + 1, j))[0]);
            }
        }
        let (ox, oz): (Vec<f32>, Vec<f32>) = offset.iter().map(|o| (o.x, o.y)).unzip();
        let fine_x: Vec<f32> = ox.iter().map(|&x| fine(x, 8)).collect();
        let fine_first: Vec<f32> = first.iter().map(|&x| fine(x, 12)).collect();
        for (pair, a, b) in [
            ("x and z in the cell", &ox, &oz),
            ("the first draw and x in the cell", &first, &ox),
            ("the first draw and z in the cell", &first, &oz),
            ("the first draw and the column", &first, &column),
            ("the first and second draws", &first, &second),
            ("the second and third draws", &second, &third),
            ("the first draw and its fine x", &first, &fine_x),
            (
                "the second draw and the first's fine bits",
                &second,
                &fine_first,
            ),
            ("the first draws of neighbours", &first, &beside),
        ] {
            let d = dependence(a, b);
            assert!(
                d < 120.0,
                "world {world}: {pair} depend on each other: chi-square {d}"
            );
        }
    }
}

#[test]
fn every_question_finds_the_same_spot_in_a_cell_and_another_world_moves_them() {
    for world in 1..=WORLDS {
        let scatter = Scatter::new(world, 9, 5.0);
        let area = Rect {
            lo: Vec2::new(-23.0, 7.5),
            hi: Vec2::new(31.0, 40.0),
        };
        let spots: Vec<Spot> = scatter.cells(area).unwrap().collect();
        // Exactly the cells that share ground with the area, row by row.
        let cells: Vec<(i32, i32)> = spots.iter().map(|s| (s.j, s.i)).collect();
        let mut sorted = cells.clone();
        sorted.sort_unstable();
        assert_eq!(cells, sorted);
        assert_eq!(cells.len(), 12 * 7, "world {world}");
        for s in &spots {
            assert!(scatter.square(s.i, s.j).overlaps(&area));
            assert!(scatter.square(s.i, s.j).contains(s.at));
            assert_eq!(*s, scatter.spot(s.i, s.j));
        }
        let p = Vec2::new(3.0, 20.0);
        for s in scatter.near(p, 12.0).unwrap() {
            assert!(s.at.distance(p) <= 12.0);
            assert!(spots.contains(&s));
        }
        let missed = spots
            .iter()
            .filter(|s| s.at.distance(p) <= 12.0)
            .filter(|s| !scatter.near(p, 12.0).unwrap().any(|t| t == **s))
            .count();
        assert_eq!(missed, 0);
        let other = Scatter::new(world + 1000, 9, 5.0);
        let same = spots
            .iter()
            .filter(|s| other.spot(s.i, s.j).at == s.at)
            .count();
        assert_eq!(
            same, 0,
            "world {world}: {same} spots stay with another seed"
        );
        let salt = Scatter::new(world, 10, 5.0);
        assert!(spots.iter().all(|s| salt.spot(s.i, s.j).at != s.at));
    }
}

#[test]
fn a_spot_keeps_to_the_middle_spread_of_its_cell() {
    for world in 1..=WORLDS {
        for spread in [0.0, 0.5, 0.9, 1.0] {
            let scatter = Scatter::new(world, 3, 4.0).spread(spread);
            let mut widest = 0.0f32;
            for s in scatter.cells(Rect::around(Vec2::ZERO, 40.0)).unwrap() {
                let middle = scatter.square(s.i, s.j).centre();
                let off = ((s.at - middle) / 4.0).abs().max_element();
                assert!(off <= spread * 0.5 + 1e-5, "{off} past {spread}");
                widest = widest.max(off);
            }
            assert!(
                widest >= spread * 0.45,
                "world {world}: spots crowd the middle"
            );
        }
    }
}

#[test]
fn an_area_that_is_not_a_number_has_no_spots() {
    let scatter = Scatter::new(1, 1, 2.0);
    for area in [
        Rect {
            lo: Vec2::NAN,
            hi: Vec2::ONE,
        },
        Rect::around(Vec2::ZERO, f32::INFINITY),
    ] {
        assert_eq!(scatter.cells(area).err(), Some(Refused::NotANumber));
    }
    let nan = Scatter::new(1, 1, f32::NAN).cells(Rect::around(Vec2::ZERO, 9.0));
    assert_eq!(nan.err(), Some(Refused::NotANumber));
    assert_eq!(
        scatter.near(Vec2::NAN, 5.0).err(),
        Some(Refused::NotANumber)
    );
    let far = scatter.near(Vec2::ZERO, f32::INFINITY);
    assert_eq!(far.err(), Some(Refused::NotANumber));
}

/// A question is at most `Scatter::MOST` cells a side, so none runs for
/// ever: a wider one is refused with its size; within bounds, only the
/// bounds count.
#[test]
fn a_question_too_wide_is_refused_with_its_size() {
    let scatter = Scatter::new(1, 1, 1.0);
    let edge = Scatter::MOST as f32;
    let up_to = |x: f32, z: f32| Rect {
        lo: Vec2::ZERO,
        hi: Vec2::new(x, z),
    };
    assert_eq!(
        scatter.cells(up_to(edge, edge)).map(Iterator::count),
        Ok(4096 * 4096)
    );
    assert_eq!(
        scatter.cells(up_to(edge + 1.0, 3.0)).err(),
        Some(Refused::TooWide {
            columns: edge + 1.0,
            rows: 3.0
        })
    );
    let huge = Rect::around(Vec2::ZERO, 1e20);
    assert!(matches!(scatter.cells(huge), Err(Refused::TooWide { .. })));
    let bounded = scatter.within(Rect::around(Vec2::ZERO, 10.0));
    assert_eq!(bounded.cells(huge).map(Iterator::count), Ok(20 * 20));
}

#[test]
fn no_spot_lies_past_the_bounds() {
    for world in 1..=WORLDS {
        let bounds = Rect::around(Vec2::new(10.0, -4.0), 30.0);
        let scatter = Scatter::new(world, 2, 4.0).within(bounds);
        let all: Vec<Spot> = scatter
            .cells(Rect::around(Vec2::ZERO, 1e6))
            .unwrap()
            .collect();
        // Every spot lies inside the bounds, in one of the 15 x 16 cells that
        // share ground with them, and every such spot inside them is found.
        assert!(all.iter().all(|s| bounds.contains(s.at)), "world {world}");
        let sharing: Vec<Spot> = (-12..12)
            .flat_map(|j| (-12..12).map(move |i| (i, j)))
            .filter(|&(i, j)| scatter.square(i, j).overlaps(&bounds))
            .map(|(i, j)| scatter.spot(i, j))
            .collect();
        assert_eq!(sharing.len(), 15 * 16);
        let inside: Vec<&Spot> = sharing.iter().filter(|s| bounds.contains(s.at)).collect();
        assert_eq!(all.iter().collect::<Vec<_>>(), inside, "world {world}");
        assert!(
            inside.len() > 15 * 14,
            "world {world}: only {}",
            inside.len()
        );
        assert_eq!(
            scatter.near(Vec2::new(100.0, 0.0), 50.0).unwrap().count(),
            0
        );
    }
}

/// One rule for which spots a question finds, every box half-open (low
/// edges in, high edges out): the spots of the cells whose square shares
/// ground with the area and the bounds, but for those lying past the
/// bounds; none when the area and the bounds share no ground (a point, a box
/// turned inside out, boxes that only touch). Over random
/// bounds, areas, points and cell sizes in every world of 1 to 64, with
/// edges often exactly on a cell's.
#[test]
fn a_question_finds_the_spots_of_the_cells_sharing_ground_with_it_inside_the_bounds() {
    let mut empty = 0;
    for world in 1..=WORLDS {
        let mut r = seed::Rng::stream(world, 0xa2ea, 0);
        let size = [1.0, 2.5, 4.0][r.below(3)];
        // On a cell's edge half the time, anywhere the rest.
        let edge = |r: &mut seed::Rng| {
            let x = r.range(-12.0, 12.0);
            if r.chance(0.5) {
                (x / size).round() * size
            } else {
                x
            }
        };
        for _ in 0..200 {
            let corner = |r: &mut seed::Rng| Vec2::new(edge(r), edge(r));
            let (a, b, c, d) = (
                corner(&mut r),
                corner(&mut r),
                corner(&mut r),
                corner(&mut r),
            );
            let bounds = Rect {
                lo: a.min(b),
                hi: a.max(b),
            };
            // Areas the right way round, a point, or turned inside out.
            let area = match r.below(3) {
                0 => Rect {
                    lo: c.min(d),
                    hi: c.max(d),
                },
                1 => Rect { lo: c, hi: c },
                _ => Rect {
                    lo: c.max(d),
                    hi: c.min(d),
                },
            };
            let scatter = Scatter::new(world, 1, size).within(bounds);
            let got: Vec<(i32, i32)> = scatter.cells(area).unwrap().map(|s| (s.i, s.j)).collect();
            let shared = area.clipped(&bounds);
            let holds = |i: i32, j: i32| {
                scatter.square(i, j).overlaps(&shared) && bounds.contains(scatter.spot(i, j).at)
            };
            let want: Vec<(i32, i32)> = (-16..16)
                .flat_map(|j| (-16..16).map(move |i| (i, j)))
                .filter(|&(i, j)| holds(i, j))
                .collect();
            let mut sorted = got.clone();
            sorted.sort_by_key(|&(i, j)| (j, i));
            assert_eq!(
                sorted, want,
                "world {world}: {area:?} within {bounds:?}, cells of {size}"
            );
            empty += usize::from(want.is_empty());
        }
    }
    let all = WORLDS as usize * 200;
    assert!(
        empty > all / 10 && empty < all * 9 / 10,
        "{empty} of {all} questions found nothing"
    );
}
