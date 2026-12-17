//! The town in three dimensions (`solid/town.wgsl`): houses in blocks along bent streets
//! with their people at the door, each person in the state the model counts; or households of two kinds on
//! their plots. Shared by the lenses on a town's people.

use crate::solid::scattered;
use crate::solid::{Solid, View};

/// Where the scene reads each person's or plot's state.
pub const SLOTS: usize = 16;

/// A person's state as the town scene draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Person {
    Well = 0,
    Sick = 1,
    Recovered = 2,
    Immune = 3,
    TakenUp = 4,
}

/// The town's width or depth: `n` plots `gap` apart, in blocks of `block` with a street
/// `street` wide between blocks (as the scene lays them out).
fn across(n: usize, gap: f32, block: usize, street: f32) -> f32 {
    n as f32 * gap + (n.div_ceil(block.max(1)).max(1) - 1) as f32 * street
}

/// A grid of plots in blocks of `block` plots (along x, along z) with streets between:
/// how far across, and the view down on it.
fn view(cols: usize, rows: usize, block: [usize; 2], pitch: f32) -> View {
    let span = across(cols, 0.36, block[0], 0.2).max(across(rows, 0.5, block[1], 0.28));
    View {
        at: [0., 0., 0.4],
        distance: span * 1.1 + 1.2,
        yaw: 0.3,
        pitch,
    }
}

/// Put the blocks' size where the scene reads it.
fn put_blocks(s: &mut Solid, block: [usize; 2]) {
    s.put(9, block[0] as f32);
    s.put(10, block[1] as f32);
}

// The old town's plan: rings of houses round a market square, each ring a run of houses
// between the lanes that cut it, doors facing the ring road on their side. The market
// square's radius, a ring of plots' depth, a ring road's width, a plot's width along its
// ring and a lane's width.
const SQUARE: f32 = 1.1;
const DEPTH: f32 = 0.64;
const ROAD: f32 = 0.4;
const PITCH: f32 = 0.4;
const LANE: f32 = 0.36;
/// The main streets, from the square out through the gates (radians).
const MAIN: [f32; 5] = [0.35, 1.62, 2.78, 3.9, 5.12];
/// The town is not round: at angle θ every ring stands at its radius times
/// 1 + 0.15 cos 2θ + 0.05 sin(3θ + 1.3) (the scene draws it so), so it is at least 0.8 of
/// its radius from the square.
const NARROWEST: f32 = 0.8;

/// One ring of houses: its radius, whether its doors face out (else in), and its runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    pub radius: f32,
    pub out: bool,
    pub runs: Vec<Run>,
}

/// A run of houses along a ring between two lanes: from an angle, over a span (radians),
/// `count` houses evenly spaced, the first of them house number `first`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub from: f32,
    pub span: f32,
    pub count: usize,
    pub first: usize,
}

/// The old town's plan for `houses` houses: pairs of rings back to back (the inner one's
/// doors on the road inside it, the outer one's on the road outside), the main streets
/// cutting every ring and an alley of its own cutting each pair; the last pair holds only
/// as many as are left, spread along it.
pub fn old_town(houses: usize) -> Vec<Ring> {
    use std::f32::consts::TAU;
    let mut rings = Vec::new();
    let mut placed = 0usize;
    let mut pair = 0usize;
    while placed < houses && pair < 12 {
        let inner = SQUARE + ROAD + DEPTH * 0.5 + pair as f32 * (2. * DEPTH + ROAD);
        let alley = (0.9 + 1.7 * pair as f32) % TAU;
        let mut cuts: Vec<f32> = MAIN.iter().copied().chain([alley]).collect();
        cuts.sort_by(f32::total_cmp);
        // Each ring of the pair: its radius, doors out, and its runs' from, span and room.
        type Plan = (f32, bool, Vec<(f32, f32, usize)>);
        let plan: Vec<Plan> = [(inner, false), (inner + DEPTH, true)]
            .into_iter()
            .map(|(radius, out)| {
                // Room counted where the ring runs narrowest, so houses never crowd.
                let half = LANE * 0.5 / (radius * NARROWEST);
                let runs = cuts
                    .iter()
                    .enumerate()
                    .filter_map(|(i, a)| {
                        let b = cuts
                            .get(i + 1)
                            .copied()
                            .unwrap_or(cuts.first().copied().unwrap_or(0.) + TAU);
                        let span = b - a - 2. * half;
                        let count = (span * radius * NARROWEST / PITCH).floor() as usize;
                        (count > 0).then_some(((a + half) % TAU, span, count))
                    })
                    .collect();
                (radius, out, runs)
            })
            .collect();
        let room: usize = plan.iter().flat_map(|r| &r.2).map(|r| r.2).sum();
        let left = houses - placed;
        for (radius, out, runs) in plan {
            let mut ring = Ring {
                radius,
                out,
                runs: Vec::new(),
            };
            for (from, span, count) in runs {
                // The last pair: each run holds its share of those left, spread along it.
                let take = if left >= room {
                    count
                } else {
                    ((count * left) as f32 / room as f32).round() as usize
                }
                .min(houses - placed);
                if take > 0 {
                    ring.runs.push(Run {
                        from,
                        span,
                        count: take,
                        first: placed,
                    });
                    placed += take;
                }
            }
            rings.push(ring);
        }
        pair += 1;
    }
    // Rounding may leave a few: the outermost run takes them.
    if let Some(run) = rings.last_mut().and_then(|r| r.runs.last_mut()) {
        run.count += houses - placed;
    }
    rings
}

/// The town wall's radius: just outside the outermost ring of plots.
fn wall(rings: &[Ring]) -> f32 {
    rings.last().map_or(SQUARE, |r| r.radius) + DEPTH * 0.5 + ROAD
}

/// Put the old town's plan at `D(base)`: each ring as radius, doors out (1) or in (0), its
/// first run and its runs; then each run as from, span, houses, first house. `D(5)` says
/// where it starts, `D(6)` how many rings, `D(7)` the wall's radius, `D(8)` the square's,
/// `D(11)` the first ring's radius, `D(12)` from one pair of rings to the next and `D(13)`
/// a ring's depth (so the scene finds a ring without looking through them all).
fn put_plan(s: &mut Solid, base: usize, rings: &[Ring]) {
    s.put(5, base as f32);
    s.put(6, rings.len() as f32);
    s.put(7, wall(rings));
    s.put(8, SQUARE);
    s.put(11, rings.first().map_or(SQUARE, |r| r.radius));
    s.put(12, 2. * DEPTH + ROAD);
    s.put(13, DEPTH);
    let runs = base + 4 * rings.len();
    let mut r = 0usize;
    for (i, ring) in rings.iter().enumerate() {
        s.put(base + 4 * i, ring.radius);
        s.put(base + 4 * i + 1, if ring.out { 1. } else { 0. });
        s.put(base + 4 * i + 2, r as f32);
        s.put(base + 4 * i + 3, ring.runs.len() as f32);
        for run in &ring.runs {
            s.put(runs + 4 * r, run.from);
            s.put(runs + 4 * r + 1, run.span);
            s.put(runs + 4 * r + 2, run.count as f32);
            s.put(runs + 4 * r + 3, run.first as f32);
            r += 1;
        }
    }
}

/// Looking down on the old town, the wall in view.
fn old_view(rings: &[Ring], pitch: f32, closer: f32) -> View {
    View {
        at: [0., 0., 0.3],
        distance: wall(rings) * 1.8 * closer + 0.6,
        yaw: 0.3,
        pitch,
    }
}

/// `cols` by `rows` houses with `per` people at each door; the people in `groups` (a state
/// and how many) are spread over the town by a fixed stride, so a count that changes by one
/// changes one person; places past the last person stay empty. The houses stand in the old
/// town's rings, house k always in the same place.
pub fn people(cols: usize, rows: usize, per: usize, groups: &[(Person, u64)]) -> Solid {
    // A town larger than a count holds has no houses; places no memory holds, no one in them.
    let houses = cols.checked_mul(rows).unwrap_or(0);
    let plan = old_town(houses);
    let mut s = Solid::new("town", old_view(&plan, 0.9, 1.05));
    let places = (houses.checked_mul(per))
        .filter(|p| {
            SLOTS
                .checked_add(*p)
                .is_some_and(|end| s.data.try_reserve(end).is_ok())
        })
        .unwrap_or(0);
    put_plan(&mut s, SLOTS + places, &plan);
    s.put(0, 0.);
    s.put(1, cols as f32);
    s.put(2, rows as f32);
    s.put(3, per as f32);
    for k in 0..places {
        s.put(SLOTS + k, -1.);
    }
    let n: u64 = groups.iter().map(|g| g.1).sum();
    let n = (n as usize).min(places);
    let mut idx = 0usize;
    for (state, count) in groups {
        for _ in 0..*count {
            if idx >= n {
                break;
            }
            s.put(SLOTS + scattered(idx, n), *state as u8 as f32);
            idx += 1;
        }
    }
    s
}

/// `side` by `side` plots, plot k holding `plots[k]`: 0 empty, 1 and 2 the two kinds.
pub fn households(side: usize, plots: &[u8]) -> Solid {
    // Long blocks two plots deep, a street before every house and an avenue across.
    let block = [side.div_ceil(2).max(1), 2];
    let mut s = Solid::new("town", view(side, side, block, 0.85));
    put_blocks(&mut s, block);
    s.put(0, 1.);
    s.put(1, side as f32);
    s.put(2, side as f32);
    s.put(3, 1.);
    for (k, v) in plots.iter().enumerate().take(side * side) {
        s.put(SLOTS + k, f32::from(*v));
    }
    s
}

/// `cols` by `rows` houses at night, house k's window lit when `lit[k]`, in the old town's
/// rings.
pub fn windows(cols: usize, rows: usize, lit: &[bool]) -> Solid {
    let plan = old_town(cols * rows);
    // Lower, to look at the house fronts.
    let mut s = Solid::new("town", old_view(&plan, 0.55, 0.95));
    put_plan(&mut s, SLOTS + cols * rows, &plan);
    s.put(0, 2.);
    s.put(1, cols as f32);
    s.put(2, rows as f32);
    s.put(3, 0.);
    for (k, on) in lit.iter().enumerate().take(cols * rows) {
        s.put(SLOTS + k, if *on { 1. } else { 0. });
    }
    s
}

/// `cols` by `rows` houses on blocks of streets, each with a sign on its lawn: house k's
/// gold (A) when `a[k]`, else blue (B).
pub fn signs(cols: usize, rows: usize, a: &[bool]) -> Solid {
    let block = [cols.div_ceil(2).max(1), 2];
    let mut s = Solid::new(
        "town",
        View {
            distance: across(cols, 0.36, block[0], 0.2) * 1.35 + 1.2,
            ..view(cols, rows, block, 0.62)
        },
    );
    put_blocks(&mut s, block);
    s.put(0, 6.);
    s.put(1, cols as f32);
    s.put(2, rows as f32);
    for (k, on) in a.iter().enumerate().take(cols * rows) {
        s.put(
            SLOTS + k,
            if *on {
                Stance::HoldsA as u8 as f32
            } else {
                Stance::HoldsB as u8 as f32
            },
        );
    }
    s
}

/// What a person in a crowd is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Waiting = 0,
    Joined = 1,
    HoldsB = 2,
    HoldsA = 3,
}

/// A crowd on a square, `cols` by `rows`, `gap` apart, person k doing `stances[k]`.
pub fn crowd(cols: usize, rows: usize, gap: f32, stances: &[Stance]) -> Solid {
    let span = (cols.max(rows) as f32) * gap;
    let mut s = Solid::new(
        "town",
        View {
            at: [0., 0.05, span * 0.06],
            distance: span * 1.15 + 0.8,
            yaw: 0.25,
            pitch: 0.7,
        },
    );
    s.put(0, 3.);
    s.put(1, cols as f32);
    s.put(2, rows as f32);
    s.put(3, 0.);
    s.put(4, gap);
    for (k, st) in stances.iter().enumerate().take(cols * rows) {
        s.put(SLOTS + k, *st as u8 as f32);
    }
    s
}

/// The most shortcut tellings the ring scene draws.
pub const HOPS: usize = 16;

/// People standing in a ring, each tied to the next; person k lit when `knows[k]`; the
/// latest shortcut tellings (from, to) as lines across the ring.
pub fn ring(knows: &[bool], hops: &[(usize, usize)]) -> Solid {
    let n = knows.len().max(1);
    let radius = n as f32 * 0.085 / std::f32::consts::TAU;
    let mut s = Solid::new(
        "town",
        View {
            at: [0., 0., radius * 0.25],
            distance: radius * 2.,
            yaw: 0.3,
            pitch: 0.55,
        },
    );
    s.put(0, 4.);
    s.put(1, n as f32);
    s.put(2, radius);
    let shown: Vec<&(usize, usize)> = hops.iter().rev().take(HOPS).collect();
    s.put(5, shown.len() as f32);
    for (k, on) in knows.iter().enumerate() {
        s.put(SLOTS + k, if *on { 1. } else { 0. });
    }
    for (j, (from, to)) in shown.iter().enumerate() {
        s.put(SLOTS + n + 2 * j, *from as f32);
        s.put(SLOTS + n + 2 * j + 1, *to as f32);
    }
    s
}

/// How tall a view of 100 stands in the council ring.
pub const COUNCIL_TALL: f32 = 1.3;

/// A town's people in a ring, each tied to the two beside it and standing on a column as
/// tall as its view (0 to 100, as `COUNCIL_TALL` at 100), in a colour from `low` to `high`
/// as its view; a mark on each column where its view began, and a gold ring at the height
/// of `mean`.
pub fn council(
    views: &[f64],
    began: &[f64],
    mean: f64,
    low: crate::Rgb,
    high: crate::Rgb,
) -> Solid {
    let n = views.len().max(1);
    let radius = n as f32 * 0.16 / std::f32::consts::TAU;
    let tall = |v: f64| (v / 100.).clamp(0., 1.) as f32 * COUNCIL_TALL;
    let mut s = Solid::new(
        "town",
        View {
            at: [0., COUNCIL_TALL * 0.4, 0.],
            distance: radius * 2.2 + 1.1,
            yaw: 0.35,
            pitch: 0.38,
        },
    );
    s.put(0, 7.);
    s.put(1, n as f32);
    s.put(2, radius);
    s.put(3, COUNCIL_TALL);
    s.put(4, tall(mean));
    for (j, c) in low.iter().chain(high.iter()).enumerate() {
        s.put(9 + j, *c);
    }
    for (k, v) in views.iter().enumerate() {
        s.put(SLOTS + k, tall(*v));
    }
    for (k, v) in began.iter().enumerate().take(n) {
        s.put(SLOTS + n + k, tall(*v));
    }
    s
}

/// A building's open storeys: places a storey (across, deep), a place's width, a storey's
/// height.
pub const STOREY_PLACES: [usize; 2] = [40, 10];
const STOREY_CELL: f32 = 0.12;
const STOREY_HIGH: f32 = 0.55;

/// A building of open storeys, the lowest first: on storey f stand the people of
/// `storeys[f]`, each given by the colour `inks[k]` it stands in, filling the storey from
/// the front row by row; a gold post on each storey where a count of `marks[f]` would end. Its storeys are named by `names`, each with its count and
/// `notes[f]` beside it.
pub fn storeys(
    storeys: &[Vec<usize>],
    marks: &[usize],
    inks: &[crate::Rgb],
    names: &[&str],
    notes: &[String],
) -> Solid {
    let [cols, rows] = STOREY_PLACES;
    let per = cols * rows;
    let floors = storeys.len();
    let wide = cols as f32 * STOREY_CELL;
    let tall = floors as f32 * STOREY_HIGH;
    let mut s = Solid::new(
        "town",
        View {
            at: [0.6, tall * 0.5, 0.],
            distance: wide * 1.1 + 1.6,
            yaw: 0.38,
            pitch: 0.2,
        },
    );
    let inks_at = SLOTS + floors * per;
    let marks_at = inks_at + 3 * inks.len();
    s.put(0, 8.);
    s.put(1, cols as f32);
    s.put(2, rows as f32);
    s.put(3, floors as f32);
    s.put(4, STOREY_HIGH);
    s.put(5, STOREY_CELL);
    s.put(6, inks_at as f32);
    s.put(7, marks_at as f32);
    for k in 0..floors * per {
        s.put(SLOTS + k, -1.);
    }
    for (f, people) in storeys.iter().enumerate() {
        // The first row the front one (towards the eye).
        for (i, kind) in people.iter().enumerate().take(per) {
            let place = (rows - 1 - i / cols) * cols + i % cols;
            s.put(SLOTS + f * per + place, *kind as f32);
        }
        let y = f as f32 * STOREY_HIGH + 0.2;
        let name = names.get(f).copied().unwrap_or("");
        let note = notes.get(f).map_or("", String::as_str);
        s.label(
            [wide * 0.5 + 0.9, y, 0.],
            format!("{name}: {} {note}", people.len()),
            crate::ink::INK,
        );
    }
    for (j, c) in inks.iter().flatten().enumerate() {
        s.put(inks_at + j, *c);
    }
    for (f, m) in marks.iter().enumerate() {
        s.put(marks_at + f, (*m).min(per) as f32);
    }
    s
}

/// The walkers' town: its side in the scene, and its cells a side.
pub const WALK_SIDE: f32 = 6.;
pub const WALK_CELLS: usize = 24;
/// The most people the scene looks for in one cell.
pub const PER_CELL: usize = 12;

/// Walkers on a square town, each at `pos[k]` (shares of the side) in state `states[k]`
/// (0 well, 1 sick, 2 recovered), a ring `near` (a share of the side) round each sick one.
/// Returns the scene and how many people it holds (all, unless a cell overflowed).
pub fn walkers(pos: &[[f64; 2]], states: &[u8], near: f64) -> (Solid, usize) {
    let g = WALK_CELLS;
    let mut s = Solid::new(
        "town",
        View {
            at: [0., 0., 0.4],
            distance: WALK_SIDE * 1.25,
            yaw: 0.3,
            pitch: 0.75,
        },
    );
    let mut cells: Vec<Vec<usize>> = vec![Vec::new(); g * g];
    for (k, p) in pos.iter().enumerate() {
        let cx = ((p[0] * g as f64).floor().max(0.) as usize).min(g - 1);
        let cy = ((p[1] * g as f64).floor().max(0.) as usize).min(g - 1);
        if let Some(c) = cells.get_mut(cy * g + cx)
            && c.len() < PER_CELL
        {
            c.push(k);
        }
    }
    let base = SLOTS + 2 * g * g;
    s.put(0, 5.);
    s.put(1, g as f32);
    s.put(2, WALK_SIDE);
    s.put(3, near as f32 * WALK_SIDE);
    s.put(4, base as f32);
    let mut i = 0usize;
    for (c, people) in cells.iter().enumerate() {
        s.put(SLOTS + 2 * c, i as f32);
        s.put(SLOTS + 2 * c + 1, people.len() as f32);
        for k in people {
            let [x, z] = pos.get(*k).copied().unwrap_or([0.5, 0.5]);
            s.put(base + 3 * i, (x as f32 - 0.5) * WALK_SIDE);
            s.put(base + 3 * i + 1, (z as f32 - 0.5) * WALK_SIDE);
            s.put(
                base + 3 * i + 2,
                f32::from(states.get(*k).copied().unwrap_or(0)),
            );
            i += 1;
        }
    }
    (s, i)
}

/// The states the scene shows, one per place.
pub fn shown(s: &Solid) -> &[f32] {
    // People and lit windows stand in the old town, whose plan follows the places.
    let end = match s.data.first() {
        Some(m) if *m == 0. || *m == 2. => s.data.get(5).map_or(s.data.len(), |e| *e as usize),
        _ => s.data.len(),
    };
    s.data.get(SLOTS..end).unwrap_or(&[])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A town of any size asked is drawn, as many houses as its rings hold: no count of its
    /// places overflows.
    #[test]
    fn a_town_of_any_size_is_drawn() {
        let s = people(usize::MAX, 2, usize::MAX, &[(Person::Well, u64::MAX)]);
        assert!(!s.data.is_empty());
        let s = people(2, 2, usize::MAX, &[(Person::Well, 5)]);
        assert!(!s.data.is_empty());
    }

    #[test]
    fn the_old_town_has_a_place_for_every_house_once_and_none_overlap() {
        for houses in [500, 600, 37] {
            let plan = old_town(houses);
            let mut next = 0;
            for ring in &plan {
                for run in &ring.runs {
                    assert_eq!(run.first, next);
                    next += run.count;
                    // Houses along a run at least a house's width apart.
                    let narrowest = run.span * ring.radius * NARROWEST / run.count as f32;
                    assert!(narrowest >= 0.36, "{run:?}");
                }
            }
            assert_eq!(next, houses);
            // Rings far enough apart for a plot's depth (half a unit) where they run narrowest,
            // and where the scene looks for them: in pairs from the first, a pitch apart.
            for w in plan.windows(2) {
                assert!((w[1].radius - w[0].radius) * NARROWEST >= 0.5 - 1e-4);
            }
            for (i, ring) in plan.iter().enumerate() {
                let at = SQUARE
                    + ROAD
                    + DEPTH * 0.5
                    + (i / 2) as f32 * (2. * DEPTH + ROAD)
                    + (i % 2) as f32 * DEPTH;
                assert!((ring.radius - at).abs() < 1e-4 && ring.out == (i % 2 == 1));
            }
        }
    }
}
