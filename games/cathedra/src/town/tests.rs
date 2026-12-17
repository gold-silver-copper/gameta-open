//! The statements of GENERATION.md section 9, over towns and cities grown.
//! The city a walk starts in and the town nearest it, in each of three
//! worlds (a test a world): every statement that holds of each town.

use super::*;
use crate::land::{Land, Place};
use std::collections::HashMap;

/// The worlds of [`census`].
const SEEDS: [u32; 5] = [1, 2, 3, 4, 7];

/// How many times a lot could not stand, by why (`Grow::unfit`).
pub static UNFIT: [std::sync::atomic::AtomicUsize; 8] =
    [const { std::sync::atomic::AtomicUsize::new(0) }; 8];

struct Grown {
    seed: u32,
    land: Land,
    towns: Vec<Town>,
}

/// The towns of the tiles round `(ci, cj)`.
fn round(land: &Land, (ci, cj): (i32, i32)) -> impl Iterator<Item = Site> + '_ {
    (-1..=1)
        .flat_map(move |j| (-1..=1).map(move |i| (ci + i, cj + j)))
        .filter_map(|t| land.town(t))
}

/// The city a walk of world `seed` starts in and the town nearest it, grown.
fn by_the_start(seed: u32) -> Grown {
    let land = Land::new(seed);
    let home = crate::country::home(&land);
    let town = home.and_then(|h| {
        round(&land, crate::land::tile_of(h.at))
            .filter(|s| s.place == Place::Town)
            .min_by(|a, b| a.at.distance(h.at).total_cmp(&b.at.distance(h.at)))
    });
    let towns = home
        .iter()
        .chain(&town)
        .map(|site| Town::grow(&land, site, seed))
        .collect();
    Grown { seed, land, towns }
}

/// Every town of the nine tiles round the middle of world `seed` and round
/// the city a walk starts in, grown.
fn wide(seed: u32) -> Grown {
    let land = Land::new(seed);
    let mut sites: Vec<Site> = Vec::new();
    let home = crate::country::home(&land).map_or((0, 0), |h| crate::land::tile_of(h.at));
    for t in round(&land, (0, 0)).chain(round(&land, home)) {
        if sites.iter().all(|s| s.at != t.at) {
            sites.push(t);
        }
    }
    let towns = sites
        .iter()
        .map(|site| Town::grow(&land, site, seed))
        .collect();
    Grown { seed, land, towns }
}

/// A statement, looked at over towns grown; over a census of them (`true`)
/// with what holds only of many towns together.
type Statement = fn(&[Grown], bool);

const STATEMENTS: [(&str, Statement); 16] = [
    (
        "there_are_towns_and_cities_to_look_at",
        there_are_towns_and_cities_to_look_at,
    ),
    ("streets_climb_gently", streets_climb_gently),
    ("every_street_leads_somewhere", every_street_leads_somewhere),
    (
        "every_plot_fronts_a_street_or_a_square",
        every_plot_fronts_a_street_or_a_square,
    ),
    ("nothing_is_built_on_a_street", nothing_is_built_on_a_street),
    (
        "no_doors_steps_stand_in_a_street",
        no_doors_steps_stand_in_a_street,
    ),
    (
        "every_plot_is_reached_from_the_market",
        every_plot_is_reached_from_the_market,
    ),
    (
        "a_square_opens_inside_every_gate",
        a_square_opens_inside_every_gate,
    ),
    (
        "the_cathedral_fronts_the_market_and_the_start_sees_it",
        the_cathedral_fronts_the_market_and_the_start_sees_it,
    ),
    (
        "the_wall_is_closed_and_every_road_passes_a_gate",
        the_wall_is_closed_and_every_road_passes_a_gate,
    ),
    (
        "the_wall_stands_where_the_ground_falls_outside",
        the_wall_stands_where_the_ground_falls_outside,
    ),
    (
        "the_old_core_bends_and_planned_quarters_are_straight",
        the_old_core_bends_and_planned_quarters_are_straight,
    ),
    (
        "each_town_has_the_landmarks_of_its_size",
        each_town_has_the_landmarks_of_its_size,
    ),
    (
        "a_castle_outside_the_wall_stands_at_it",
        a_castle_outside_the_wall_stands_at_it,
    ),
    (
        "every_town_has_what_its_size_promises",
        every_town_has_what_its_size_promises,
    ),
    (
        "districts_lie_where_they_belong",
        districts_lie_where_they_belong,
    ),
];

/// Every statement over `grown`, each telling what it found; fails with
/// the names of those broken.
fn statements(grown: &[Grown], census: bool) {
    // (A city and a town of every world looked at: nothing holds of no town.)
    for g in grown {
        let has = |place: Place| g.towns.iter().any(|t| t.site.place == place);
        assert!(
            has(Place::City) && has(Place::Town),
            "seed {}: no city or no town to look at",
            g.seed
        );
    }
    let broken: Vec<&str> = STATEMENTS
        .iter()
        .filter(|(_, holds)| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| holds(grown, census))).is_err()
        })
        .map(|(name, _)| *name)
        .collect();
    assert!(
        broken.is_empty(),
        "statements broken (each told above): {broken:?}"
    );
}

#[test]
fn the_towns_of_world_1_keep_the_statements() {
    statements(&[by_the_start(1)], false);
}

#[test]
fn the_towns_of_world_2_keep_the_statements() {
    statements(&[by_the_start(2)], false);
}

#[test]
fn the_towns_of_world_3_keep_the_statements() {
    statements(&[by_the_start(3)], false);
}

/// Every town of the worlds of [`SEEDS`], grown a world a thread.
fn census() -> Vec<Grown> {
    std::thread::scope(|s| {
        let hands: Vec<_> = SEEDS
            .into_iter()
            .map(|seed| s.spawn(move || wide(seed)))
            .collect();
        hands.into_iter().filter_map(|h| h.join().ok()).collect()
    })
}

/// Notes a statement broken (the tests go on, and list them all at the end).
macro_rules! check {
    ($w:expr, $ok:expr, $($msg:tt)+) => {{
        let ok: bool = $ok;
        if !ok {
            $w.push(format!($($msg)+));
        }
    }};
}

/// Lists what was found wrong (the first few), and fails if anything was.
fn report(what: &str, wrong: &[String]) {
    for w in wrong.iter().take(90) {
        println!("  {w}");
    }
    assert!(
        wrong.is_empty(),
        "{what}: {} wrong (the first listed above)",
        wrong.len()
    );
}

fn all(grown: &[Grown]) -> impl Iterator<Item = (&Grown, &Town)> {
    grown
        .iter()
        .flat_map(|g| g.towns.iter().map(move |t| (g, t)))
}

fn name(g: &Grown, t: &Town) -> String {
    format!(
        "seed {} {} at {:.0}",
        g.seed,
        t.site.place.name(),
        t.site.at
    )
}

fn there_are_towns_and_cities_to_look_at(grown: &[Grown], census: bool) {
    let towns = all(grown)
        .filter(|(_, t)| t.site.place == Place::Town)
        .count();
    let cities = all(grown)
        .filter(|(_, t)| t.site.place == Place::City)
        .count();
    println!("{towns} towns and {cities} cities");
    for (g, t) in all(grown) {
        println!(
            "{}: {} streets, {} squares, {} lots, {} gates",
            name(g, t),
            t.streets.len(),
            t.squares.len(),
            t.stands.len(),
            t.gates.len()
        );
    }
    let why = [
        "region", "lot", "street", "square", "site", "water", "road", "fall",
    ];
    let unfit: Vec<String> = why
        .iter()
        .zip(&UNFIT)
        .map(|(w, n)| format!("{w} {}", n.load(std::sync::atomic::Ordering::Relaxed)))
        .collect();
    println!("lots that could not stand, by why: {}", unfit.join(", "));
    assert!(
        !census || (towns >= 8 && cities >= 4),
        "{towns} towns, {cities} cities"
    );
}

/// N1: every step of every street the town grew climbs at most 0.14.
fn streets_climb_gently(grown: &[Grown], _: bool) {
    let mut wrong: Vec<String> = Vec::new();
    let mut steepest: f32 = 0.0;
    for (g, t) in all(grown) {
        for s in t.streets.iter().filter(|s| !s.land) {
            for w in s.pts.windows(2) {
                let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else {
                    continue;
                };
                let rise = (g.land.height(b.x, b.y) - g.land.height(a.x, a.y)).abs();
                let grade = rise / a.distance(b).max(0.1);
                steepest = steepest.max(grade);
                check!(
                    wrong,
                    grade <= GRADE + 1e-3,
                    "{}: a {:?} climbs {grade:.3} from {a} to {b}",
                    name(g, t),
                    s.way
                );
            }
        }
    }
    println!("the steepest step of a grown street: {steepest:.3}");
    report("streets_climb_gently", &wrong);
}

/// Whether the end `p` of street `k` (coming from `prev`) meets something.
fn meets(g: &Grown, t: &Town, k: usize, p: Vec2, prev: Vec2) -> bool {
    let other = t
        .streets
        .iter()
        .enumerate()
        .any(|(n, s)| n != k && s.distance(p) <= s.half + 1.5);
    let closed = t
        .streets
        .get(k)
        .and_then(|s| Some(s.pts.first()?.distance(*s.pts.last()?) < 1.0))
        .unwrap_or(false);
    let square = t.square_at(p).is_some();
    let gate = t
        .gates
        .iter()
        .any(|gt| t.stands.get(gt.stand).is_some_and(|s| s.holds(p, 3.0)));
    let rim = p.distance(t.site.at) >= t.site.radius() + t.reach - 10.0;
    // (A quayside runs along the water to its ends.)
    let quay = t.streets.get(k).is_some_and(|s| s.way == Way::Quayside)
        && (0..16).any(|m| {
            let q = p + Vec2::from_angle(m as f32 * TAU / 16.0) * 16.0;
            !g.land.sample(q, None).dry()
        });
    let ahead = (p - prev).try_normalize().unwrap_or(Vec2::ZERO);
    let water = (0..=8).any(|m| !g.land.sample(p + ahead * m as f32, None).dry());
    other || closed || square || gate || rim || water || quay
}

/// N2: no dead end.
fn every_street_leads_somewhere(grown: &[Grown], _: bool) {
    let mut wrong: Vec<String> = Vec::new();
    let mut ends = 0;
    for (g, t) in all(grown) {
        for (k, s) in t.streets.iter().enumerate() {
            let n = s.pts.len();
            for (i, j) in [(0, 1), (n - 1, n.saturating_sub(2))] {
                let (Some(&p), Some(&q)) = (s.pts.get(i), s.pts.get(j)) else {
                    continue;
                };
                // (A land's lane may end at the site it was laid to.)
                let site = s.land
                    && g.land
                        .sites(crate::land::tile_of(p))
                        .iter()
                        .any(|o| o.outside(p) < 12.0 && !o.place.settled());
                check!(
                    wrong,
                    site || meets(g, t, k, p, q),
                    "{}: a {:?} ends at nothing at {p}",
                    name(g, t),
                    s.way
                );
                ends += 1;
            }
        }
    }
    println!("{ends} ends of streets meet something");
    report("every_street_leads_somewhere", &wrong);
}

/// Whether the stand is of the wall, or stands in a square.
fn walled(s: &Stand) -> bool {
    role(s.kind) == Role::Wall
}

fn in_square(s: &Stand) -> bool {
    role(s.kind) == Role::Monument
}

/// N3: every plot fronts a street or a square.
fn every_plot_fronts_a_street_or_a_square(grown: &[Grown], census: bool) {
    let mut wrong: Vec<String> = Vec::new();
    let mut plots = 0;
    for (g, t) in all(grown) {
        for (n, s) in t
            .stands
            .iter()
            .enumerate()
            .filter(|(_, s)| !walled(s) || gateway(s.kind))
        {
            // (Out past what it is set back by for the steps before its
            // door: half a metre more where its street bends away.)
            let back = t.backs.get(n).copied().unwrap_or(0.0);
            let front = s.at(s.lot.size.x * 0.5, 0.0) + s.facing * (1.0 + back);
            check!(
                wrong,
                t.on_street(front, if back > 0.0 { 0.5 } else { 0.0 })
                    || t.square_at(front).is_some(),
                "{}: the {} at {:.1} fronts nothing (set back {back:.2} m, a street {:.2} m off)",
                name(g, t),
                s.kind.name(),
                s.centre(),
                t.streets
                    .iter()
                    .map(|st| st.distance(front) - st.half)
                    .fold(f32::MAX, f32::min)
            );
            plots += 1;
        }
    }
    println!("{plots} plots front a street or a square");
    check!(wrong, !census || plots > 3000, "only {plots} plots");
    report("every_plot_fronts_a_street_or_a_square", &wrong);
}

/// N4: no building on a street, a square or another lot.
fn nothing_is_built_on_a_street(grown: &[Grown], _: bool) {
    let mut wrong: Vec<String> = Vec::new();
    for (g, t) in all(grown) {
        // (A church stands in its close, with its cloister and graveyard,
        // and its front on its parvis.)
        let owner = |s: &Stand, q: &Square| {
            let church = matches!(
                role(s.kind),
                Role::Great | Role::Parish | Role::Close | Role::Graves
            );
            // (A castle, friary or palace stands in a precinct of its own.)
            let own = q.what == Open::Close && s.corners().iter().all(|c| q.contains(*c));
            own || (church && matches!(q.what, Open::Close | Open::Parvis | Open::Church))
        };
        for (n, s) in t.stands.iter().enumerate() {
            let corners = s.corners();
            if !gateway(s.kind) {
                for st in &t.streets {
                    for w in st.pts.windows(2) {
                        let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else {
                            continue;
                        };
                        check!(
                            wrong,
                            stretch_to_polygon(a, b, &corners) >= st.half,
                            "{}: the {} at {:.1} is on a {:?}",
                            name(g, t),
                            s.kind.name(),
                            s.centre(),
                            st.way
                        );
                    }
                }
            }
            if !in_square(s) {
                for q in &t.squares {
                    check!(
                        wrong,
                        owner(s, q) || !polygons_meet(&corners, &q.poly),
                        "{}: the {} at {:.1} is on a square ({:?})",
                        name(g, t),
                        s.kind.name(),
                        s.centre(),
                        q.what
                    );
                }
            }
            for o in t.stands.iter().skip(n + 1) {
                // (The wall's pieces join, overlapping where they meet (a
                // stretch into a gate's tower too), but none stands in a
                // gate's passage.)
                if walled(s) && walled(o) {
                    if gateway(s.kind) != gateway(o.kind) {
                        let (gate, piece) = if gateway(s.kind) { (s, o) } else { (o, s) };
                        check!(
                            wrong,
                            !passage(gate).meets(piece, -0.05),
                            "{}: the {} at {:.1} stands in the {} at {:.1}",
                            name(g, t),
                            o.kind.name(),
                            o.centre(),
                            s.kind.name(),
                            s.centre()
                        );
                    }
                    continue;
                }
                check!(
                    wrong,
                    !s.meets(o, -0.05),
                    "{}: the {} at {:.1} and the {} at {:.1} share ground",
                    name(g, t),
                    s.kind.name(),
                    s.centre(),
                    o.kind.name(),
                    o.centre()
                );
            }
        }
    }
    report("nothing_is_built_on_a_street", &wrong);
}

/// The streets and squares as a way to walk: from the market, how far
/// along them to each point of every street.
struct Walks {
    far: Vec<f32>,
    /// Where each street's points begin among them, and the squares' middles.
    first: Vec<usize>,
    squares: usize,
}

impl Walks {
    fn new(t: &Town) -> Walks {
        // Nodes: the streets' points, then the squares' middles.
        let mut pts: Vec<Vec2> = Vec::new();
        let mut first: Vec<usize> = Vec::new();
        for s in &t.streets {
            first.push(pts.len());
            pts.extend(&s.pts);
        }
        let squares = pts.len();
        pts.extend(t.squares.iter().map(Square::centre));
        let mut edges: Vec<Vec<(usize, f32)>> = vec![Vec::new(); pts.len()];
        let mut link = |a: usize, b: usize, pts: &[Vec2]| {
            let d = match (pts.get(a), pts.get(b)) {
                (Some(p), Some(q)) => p.distance(*q),
                _ => return,
            };
            if let Some(e) = edges.get_mut(a) {
                e.push((b, d));
            }
            if let Some(e) = edges.get_mut(b) {
                e.push((a, d));
            }
        };
        for (k, s) in t.streets.iter().enumerate() {
            let f = first.get(k).copied().unwrap_or(0);
            for i in 1..s.pts.len() {
                link(f + i - 1, f + i, &pts);
            }
            // Where a point of it is on another street: to that stretch's ends.
            for (i, p) in s.pts.iter().enumerate() {
                for (m, o) in t.streets.iter().enumerate() {
                    if m == k {
                        continue;
                    }
                    let fo = first.get(m).copied().unwrap_or(0);
                    for (j, w) in o.pts.windows(2).enumerate() {
                        let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else {
                            continue;
                        };
                        if near(*p, a, b).0 <= o.half + 1.5 {
                            link(f + i, fo + j, &pts);
                            link(f + i, fo + j + 1, &pts);
                        }
                    }
                }
                for (q, sq) in t.squares.iter().enumerate() {
                    if sq.contains(*p) || sq.poly.iter().any(|v| v.distance(*p) < 2.0) {
                        link(f + i, squares + q, &pts);
                    }
                }
            }
            // A square the street's band reaches is open to it, or one that
            // opens off it across the kerb a lot's front keeps (0.3 m):
            // joined to both ends of that stretch.
            for (j, w) in s.pts.windows(2).enumerate() {
                let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else {
                    continue;
                };
                for (q, sq) in t.squares.iter().enumerate() {
                    if stretch_to_polygon(a, b, &sq.poly) <= s.half + 0.5 {
                        link(f + j, squares + q, &pts);
                        link(f + j + 1, squares + q, &pts);
                    }
                }
            }
        }
        // Squares that touch.
        for (a, sa) in t.squares.iter().enumerate() {
            for (b, sb) in t.squares.iter().enumerate().skip(a + 1) {
                if polygons_meet(&sa.poly, &sb.poly) {
                    link(squares + a, squares + b, &pts);
                }
            }
        }
        // Dijkstra's, from the market.
        let source = t
            .squares
            .iter()
            .position(|q| q.what == Open::Market)
            .map_or(0, |q| squares + q);
        let mut far = vec![f32::INFINITY; pts.len()];
        let mut done = vec![false; pts.len()];
        if let Some(f) = far.get_mut(source) {
            *f = 0.0;
        }
        let mut heap = std::collections::BinaryHeap::new();
        heap.push((std::cmp::Reverse(0u32), source));
        while let Some((std::cmp::Reverse(_), n)) = heap.pop() {
            if done.get(n).copied().unwrap_or(true) {
                continue;
            }
            if let Some(d) = done.get_mut(n) {
                *d = true;
            }
            let here = far.get(n).copied().unwrap_or(f32::INFINITY);
            for &(m, d) in edges.get(n).into_iter().flatten() {
                if let Some(slot) = far.get_mut(m)
                    && here + d < *slot
                {
                    *slot = here + d;
                    heap.push((std::cmp::Reverse((here + d) as u32), m));
                }
            }
        }
        Walks {
            far,
            first,
            squares,
        }
    }

    /// How far it is to walk from the market to `p` (on a street or square).
    /// Along the street `p` is on, from that street's own points, or from
    /// the middle of the square it is in: not from whatever is near.
    fn to(&self, t: &Town, p: Vec2) -> f32 {
        let far = |n: usize| self.far.get(n).copied().unwrap_or(f32::INFINITY);
        let mut best = f32::INFINITY;
        for (k, st) in t.streets.iter().enumerate() {
            if st.distance(p) > st.half + 1.5 {
                continue;
            }
            // How far along the street each point is, and where `p` meets it.
            let mut cum = vec![0.0f32];
            for w in st.pts.windows(2) {
                let last = cum.last().copied().unwrap_or(0.0);
                cum.push(last + seg_len(w));
            }
            let Some((d, at)) = st
                .pts
                .windows(2)
                .enumerate()
                .filter_map(|(j, w)| {
                    let (a, b) = (*w.first()?, *w.get(1)?);
                    let (d, q) = near(p, a, b);
                    Some((d, cum.get(j)? + a.distance(q)))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
            else {
                continue;
            };
            let f = self.first.get(k).copied().unwrap_or(0);
            for (i, c) in cum.iter().enumerate() {
                best = best.min(far(f + i) + (c - at).abs() + d);
            }
        }
        for (q, sq) in t.squares.iter().enumerate() {
            if sq.contains(p) {
                best = best.min(far(self.squares + q) + sq.centre().distance(p));
            }
        }
        best
    }
}

/// N15: the steps the world builds from a house's door, or a landmark's
/// or a quay's (its landing first, where the door stands out past the
/// lot's front), stand on the lot's own ground before it: none in a street
/// or on another lot.
fn no_doors_steps_stand_in_a_street(grown: &[Grown], _: bool) {
    let mut wrong: Vec<String> = Vec::new();
    let (mut lots, mut stepped) = (0, 0);
    for (g, t) in all(grown) {
        // (The town's lots by the 32 m squares they reach into.)
        let mut near: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        let cell = |p: Vec2| ((p.x / 32.0).floor() as i32, (p.y / 32.0).floor() as i32);
        for (n, o) in t.stands.iter().enumerate() {
            let b = o.bounds();
            let (lo, hi) = (cell(b.lo), cell(b.hi));
            for j in lo.1..=hi.1 {
                for i in lo.0..=hi.0 {
                    near.entry((i, j)).or_default().push(n);
                }
            }
        }
        for (n, s) in t
            .stands
            .iter()
            .enumerate()
            .filter(|(_, s)| matches!(role(s.kind), Role::Row | Role::Civic))
        {
            lots += 1;
            let level = crate::country::level_of(&g.land, s);
            // (The doors the world builds steps from.)
            let built = crate::kinds::build(s.kind, &s.lot);
            let steps: Vec<[Vec2; 4]> = crate::world::lot_steps(&built, s.lot.size, |p| {
                let w = s.at(p.x, p.y);
                g.land.height(w.x, w.y) - level
            })
            .into_iter()
            // (A hair in from its edges: a step may touch the street.)
            .map(|(base, _, _)| {
                let c = base.iter().sum::<Vec2>() * 0.25;
                base.map(|p| s.at(p.x, p.y) + (s.at(c.x, c.y) - s.at(p.x, p.y)) * 0.01)
            })
            .collect();
            if steps.is_empty() {
                continue;
            }
            stepped += 1;
            for poly in &steps {
                for st in &t.streets {
                    let off = st
                        .pts
                        .windows(2)
                        .filter_map(|w| Some(stretch_to_polygon(*w.first()?, *w.get(1)?, poly)))
                        .fold(f32::MAX, f32::min);
                    check!(
                        wrong,
                        off >= st.half,
                        "{}: a step of the {} at {:.1} stands {:.2} m into a {:?}",
                        name(g, t),
                        s.kind.name(),
                        s.centre(),
                        st.half - off,
                        st.way
                    );
                }
                let mut others: Vec<usize> = poly
                    .iter()
                    .filter_map(|p| near.get(&cell(*p)))
                    .flatten()
                    .copied()
                    .filter(|&o| o != n)
                    .collect();
                others.sort_unstable();
                others.dedup();
                for o in others.iter().filter_map(|&o| t.stands.get(o)) {
                    check!(
                        wrong,
                        !polygons_meet(poly, &o.corners()),
                        "{}: a step of the {} at {:.1} stands on the {} at {:.1}",
                        name(g, t),
                        s.kind.name(),
                        s.centre(),
                        o.kind.name(),
                        o.centre()
                    );
                }
            }
        }
    }
    println!("{stepped} of {lots} lots have steps before their doors");
    report("no_doors_steps_stand_in_a_street", &wrong);
}

/// N5: every plot is reached on foot from the market, along streets and squares.
fn every_plot_is_reached_from_the_market(grown: &[Grown], census: bool) {
    let mut wrong: Vec<String> = Vec::new();
    let mut ratios: Vec<f32> = Vec::new();
    for (g, t) in all(grown) {
        let walks = Walks::new(t);
        for (n, s) in t.stands.iter().enumerate().filter(|(_, s)| !walled(s)) {
            // (Out past what it is set back by for the steps before its
            // door; a square's piece from where it stands in its square.)
            let back = t.backs.get(n).copied().unwrap_or(0.0);
            let front = if in_square(s) {
                s.centre()
            } else {
                s.at(s.lot.size.x * 0.5, 0.0) + s.facing * (1.0 + back)
            };
            let d = walks.to(t, front);
            check!(
                wrong,
                d.is_finite(),
                "{}: the {} at {:.1} is not reached from the market",
                name(g, t),
                s.kind.name(),
                s.centre()
            );
            let straight = front.distance(t.market).max(30.0);
            ratios.push(d / straight);
            check!(
                wrong,
                d <= 5.0 * straight,
                "{}: the {} at {:.1} is {d:.0} m from the market on foot, {straight:.0} m straight",
                name(g, t),
                s.kind.name(),
                s.centre()
            );
        }
    }
    ratios.sort_by(f32::total_cmp);
    let q = |f: f32| {
        ratios
            .get(((ratios.len() as f32 - 1.0) * f) as usize)
            .copied()
            .unwrap_or(0.0)
    };
    println!(
        "walk from the market over the straight line: p50 {:.2} p95 {:.2} max {:.2}",
        q(0.5),
        q(0.95),
        q(1.0)
    );
    check!(
        wrong,
        // (Walked along the plot's own street from past its set-back.)
        !census || q(0.95) <= 1.6,
        "the walk is more than 1.6 times the straight line for 5 % of plots ({:.2})",
        q(0.95)
    );
    report("every_plot_is_reached_from_the_market", &wrong);
}

/// N6: a square inside every gate (where the ground lets one be) and
/// where main streets meet away from the market.
fn a_square_opens_inside_every_gate(grown: &[Grown], census: bool) {
    let (mut gates, mut squared) = (0, 0);
    for (_, t) in all(grown) {
        for gt in t.gates.iter().filter(|g| g.main) {
            gates += 1;
            if t.squares
                .iter()
                .any(|q| q.what == Open::Gate && q.centre().distance(gt.at) < 32.0)
            {
                squared += 1;
            }
        }
    }
    println!("{squared} of {gates} gates on roads have a square inside");
    assert!(
        !census || squared * 10 >= gates * 9,
        "only {squared} of {gates} gates on roads have a square inside"
    );
}

/// N7: a city's cathedral opens on its parvis by the market; the walker
/// starts on it, 60-120 m before the front, nothing built between.
fn the_cathedral_fronts_the_market_and_the_start_sees_it(grown: &[Grown], _: bool) {
    let mut wrong: Vec<String> = Vec::new();
    for (g, t) in all(grown) {
        let cathedrals: Vec<&Stand> = t
            .stands
            .iter()
            .filter(|s| s.kind == Kind::Cathedral)
            .collect();
        if t.site.place != Place::City {
            check!(wrong, cathedrals.is_empty(), "{}: a cathedral", name(g, t));
            continue;
        }
        check!(
            wrong,
            cathedrals.len() == 1,
            "{}: {} cathedrals",
            name(g, t),
            cathedrals.len()
        );
        let Some(c) = cathedrals.first() else {
            continue;
        };
        let front = c.at(c.lot.size.x * 0.5, 0.0);
        let before = front + c.facing * 2.0;
        check!(
            wrong,
            t.squares
                .iter()
                .any(|q| q.what == Open::Parvis && q.contains(before)),
            "{}: the west door opens on no parvis",
            name(g, t)
        );
        check!(wrong, t.start.is_some(), "{}: no start", name(g, t));
        let Some((start, _)) = t.start else { continue };
        let s = Vec2::new(start.x, start.z);
        let far = s.distance(front);
        check!(
            wrong,
            (60.0..=120.5).contains(&far),
            "{}: the start is {far:.0} m before the front",
            name(g, t)
        );
        for k in 1..(far as usize) {
            let p = s + (front - s) * (k as f32 / far);
            check!(
                wrong,
                t.stands
                    .iter()
                    .all(|o| std::ptr::eq(o, *c) || !o.holds(p, 0.0)),
                "{}: something is built between the start and the front at {p}",
                name(g, t)
            );
        }
    }
    report(
        "the_cathedral_fronts_the_market_and_the_start_sees_it",
        &wrong,
    );
}

/// N8: the wall is closed, and every street that crosses it passes a gatehouse.
fn the_wall_is_closed_and_every_road_passes_a_gate(grown: &[Grown], _: bool) {
    let mut wrong: Vec<String> = Vec::new();
    for (g, t) in all(grown) {
        if t.wall.len() < 3 {
            continue;
        }
        // (The wall stops 8 m short of the water where the water passes.)
        let wet = |p: Vec2| {
            (0..16).any(|k| {
                let q = p + Vec2::from_angle(k as f32 * TAU / 16.0) * 9.0;
                !g.land.sample(q, None).dry()
            }) || !g.land.sample(p, None).dry()
        };
        let walls: Vec<&Stand> = t.stands.iter().filter(|s| walled(s)).collect();
        for w in t.wall.windows(2) {
            let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else {
                continue;
            };
            let len = a.distance(b);
            for k in 0..len.ceil() as usize {
                let p = a + (b - a) * (k as f32 / len.max(1e-3));
                check!(
                    wrong,
                    // (Or within 3 m of a street: it passes a gate, as is
                    // checked next, and the wall stops short of its edge.)
                    walls.iter().any(|s| s.holds(p, 0.3)) || wet(p) || t.on_street(p, 3.0),
                    "{}: the wall is open at {p}",
                    name(g, t)
                );
            }
            for s in &t.streets {
                for sw in s.pts.windows(2) {
                    let (Some(&c), Some(&d)) = (sw.first(), sw.get(1)) else {
                        continue;
                    };
                    if let Some(x) = crossing(a, b, c, d) {
                        check!(
                            wrong,
                            walls.iter().any(|s| gateway(s.kind) && s.holds(x, 0.5)) || wet(x),
                            "{}: a {:?} crosses the wall at {x} without a gate",
                            name(g, t),
                            s.way
                        );
                    }
                }
            }
        }
    }
    // How far a gatehouse's floor stands over the road at its ends (its steps).
    let step = all(grown)
        .flat_map(|(g, t)| {
            t.stands
                .iter()
                .filter(|s| gateway(s.kind))
                .filter_map(move |s| {
                    let low = [
                        s.at(s.lot.size.x * 0.5, -0.5),
                        s.at(s.lot.size.x * 0.5, s.lot.size.y + 0.5),
                    ]
                    .map(|p| g.land.height(p.x, p.y))
                    .into_iter()
                    .fold(f32::MAX, f32::min);
                    Some(s.deck? - low)
                })
        })
        .fold(0.0f32, f32::max);
    println!("a gate's floor stands at most {step:.2} m over the way through it at its ends");
    report("the_wall_is_closed_and_every_road_passes_a_gate", &wrong);
}

/// N9: the wall stands on a defensible line: the ground outside it is lower.
fn the_wall_stands_where_the_ground_falls_outside(grown: &[Grown], census: bool) {
    let mut drops: Vec<f32> = Vec::new();
    for (g, t) in all(grown) {
        let mut sum = 0.0;
        let mut n = 0;
        for p in t.wall.iter().take(t.wall.len().saturating_sub(1)) {
            let out = (*p - t.market).try_normalize().unwrap_or(Vec2::X);
            let q = *p + out * 25.0;
            if g.land.sample(*p, None).dry() && g.land.sample(q, None).dry() {
                sum += g.land.height(p.x, p.y) - g.land.height(q.x, q.y);
                n += 1;
            }
        }
        if n > 0 {
            drops.push(sum / n as f32);
        }
    }
    let mean = drops.iter().sum::<f32>() / drops.len().max(1) as f32;
    let lower = drops.iter().filter(|d| **d > 0.0).count();
    println!(
        "the ground 25 m outside the wall is {mean:.2} m lower on average; lower round {lower} of {} towns",
        drops.len()
    );
    assert!(
        !census || mean > 0.0,
        "the ground outside the wall is higher: {drops:?}"
    );
}

/// N10: lanes of the old core bend more than those of planned quarters.
fn the_old_core_bends_and_planned_quarters_are_straight(grown: &[Grown], census: bool) {
    let bend = |s: &Street| {
        let chord = match (s.pts.first(), s.pts.last()) {
            (Some(a), Some(b)) => a.distance(*b),
            _ => 0.0,
        };
        s.length() / chord.max(1.0)
    };
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    let (mut core, mut planned) = (Vec::new(), Vec::new());
    for (_, t) in all(grown) {
        for s in t.streets.iter().filter(|s| !s.land && s.pts.len() >= 4) {
            if s.core {
                core.push(bend(s));
            } else if s.planned {
                planned.push(bend(s));
            }
        }
    }
    println!(
        "length over chord: {} core lanes {:.3}, {} planned {:.3}",
        core.len(),
        mean(&core),
        planned.len(),
        mean(&planned)
    );
    if !census {
        return;
    }
    assert!(
        core.len() >= 20 && planned.len() >= 5,
        "too few lanes to tell"
    );
    assert!(mean(&core) > mean(&planned) + 0.01);
}

/// N11: the landmarks of a town of its size.
fn each_town_has_the_landmarks_of_its_size(grown: &[Grown], census: bool) {
    let mut wrong: Vec<String> = Vec::new();
    let (mut cities, mut minsters) = (0, 0);
    for (g, t) in all(grown) {
        let count = |k: Kind| t.stands.iter().filter(|s| s.kind == k).count();
        let city = t.site.place == Place::City;
        cities += usize::from(city);
        minsters += usize::from(city && count(Kind::Minster) == 1);
        check!(
            wrong,
            count(Kind::Cathedral) == usize::from(city),
            "{}: cathedrals",
            name(g, t)
        );
        if !city {
            check!(
                wrong,
                count(Kind::Minster) == 0,
                "{}: a minster",
                name(g, t)
            );
        }
        check!(
            wrong,
            count(Kind::ParishChurch) >= 1,
            "{}: no parish church",
            name(g, t)
        );
        for k in [Kind::Hospital, Kind::MarketHall, Kind::CouncilHouse] {
            check!(wrong, count(k) >= 1, "{}: no {}", name(g, t), k.name());
        }
    }
    // (A minster's lot is 80 by 134 m: a city squeezed between rivers may have no room.)
    println!("{minsters} of {cities} cities have their minster");
    check!(
        wrong,
        !census || minsters * 5 >= cities * 4,
        "only {minsters} of {cities} cities have a minster"
    );
    report("each_town_has_the_landmarks_of_its_size", &wrong);
}

/// A city's castle stands at its wall: one built outside it (where the
/// city had no room within) stands with nothing but its precinct between
/// it and the wall's room.
fn a_castle_outside_the_wall_stands_at_it(grown: &[Grown], _: bool) {
    let mut wrong: Vec<String> = Vec::new();
    let mut outside = 0;
    for (g, t) in all(grown) {
        if t.wall.len() < 3 {
            continue;
        }
        for s in t.stands.iter().filter(|s| s.kind == Kind::Keep) {
            if inside(s.centre(), &t.wall) {
                continue;
            }
            outside += 1;
            let gap = s
                .corners()
                .iter()
                .flat_map(|&p| {
                    t.wall
                        .windows(2)
                        .filter_map(move |w| match (w.first(), w.get(1)) {
                            (Some(&a), Some(&b)) => Some(near(p, a, b).0),
                            _ => None,
                        })
                })
                .fold(f32::MAX, f32::min);
            check!(
                wrong,
                gap <= WALL_KEEP + PRECINCT,
                "{}: a castle outside the wall stands {gap:.1} m off it",
                name(g, t)
            );
        }
    }
    println!("{outside} castles stand outside their wall");
    report("a_castle_outside_the_wall_stands_at_it", &wrong);
}

/// N14 (a census over every town and city looked at): each city has its
/// one cathedral, nearly all with their cloister, a castle and a friary;
/// each town a friary;
/// every square named in step 5 (the market, inside a gate, where main
/// streets meet, where lanes of the core meet) has its fountain, cross or
/// well; the riverside has its mills.
fn every_town_has_what_its_size_promises(grown: &[Grown], census: bool) {
    let mut wrong: Vec<String> = Vec::new();
    let (mut mills, mut cities, mut cloisters) = (0, 0, 0);
    let (mut front, mut unstepped) = (0.0, 0.0);
    for (g, t) in all(grown) {
        let count = |k: Kind| t.stands.iter().filter(|s| s.kind == k).count();
        front += t
            .stands
            .iter()
            .filter(|s| role(s.kind) == Role::Row)
            .map(|s| s.lot.size.x)
            .sum::<f32>();
        unstepped += t.unstepped;
        let city = t.site.place == Place::City;
        if city {
            check!(
                wrong,
                count(Kind::Cathedral) == 1,
                "{}: no cathedral",
                name(g, t)
            );
            cities += 1;
            // (A cathedral's cloister stands against its flank.)
            let cathedral = t.stands.iter().find(|s| s.kind == Kind::Cathedral);
            let cloistered = cathedral.is_some_and(|c| {
                t.stands
                    .iter()
                    .any(|s| s.kind == Kind::Cloister && s.centre().distance(c.centre()) < 120.0)
            });
            if cloistered {
                cloisters += 1;
            } else {
                println!("{}: no room for the cathedral's cloister", name(g, t));
            }
            check!(
                wrong,
                count(Kind::Castle) + count(Kind::Keep) >= 1,
                "{}: no castle",
                name(g, t)
            );
        }
        check!(
            wrong,
            count(Kind::Monastery) >= 1,
            "{}: no friary",
            name(g, t)
        );
        for q in &t.squares {
            if !matches!(
                q.what,
                Open::Market | Open::Gate | Open::Crossing | Open::Odd
            ) {
                continue;
            }
            let piece = t.stands.iter().any(|s| {
                matches!(s.kind, Kind::Fountain | Kind::Cross | Kind::Well)
                    && q.contains(s.centre())
            });
            check!(
                wrong,
                piece,
                "{}: the {:?} square at {:.0} has no fountain, cross or well",
                name(g, t),
                q.what,
                q.centre()
            );
        }
        mills += t
            .stands
            .iter()
            .filter(|s| s.kind == Kind::Mill && s.lot.district == District::Riverside)
            .count();
    }
    // (A city squeezed between two rivers may have no room on either flank.)
    println!("{cloisters} of {cities} cathedrals have their cloister");
    check!(
        wrong,
        !census || cloisters * 8 >= cities * 7,
        "only {cloisters} of {cities} cathedrals have their cloister"
    );
    println!("{mills} mills by the river");
    // (Where a street climbs, a lot whose steps no set-back keeps off it is
    // not built: few, or the steep streets stand empty.)
    println!("{unstepped:.0} m of street front left empty for steps, against {front:.0} m built");
    check!(
        wrong,
        !census || unstepped * 10.0 <= front,
        "{unstepped:.0} m of street front left empty for steps, against {front:.0} m built"
    );
    check!(
        wrong,
        !census || mills >= 5,
        "only {mills} mills by the river"
    );
    // (What is wrong, by sort.)
    let mut sorts: HashMap<String, usize> = HashMap::new();
    for w in &wrong {
        let key = w
            .split(": ")
            .nth(1)
            .unwrap_or(w)
            .replace(char::is_numeric, "");
        *sorts.entry(key).or_default() += 1;
    }
    println!("by sort: {sorts:?}");
    report("every_town_has_what_its_size_promises", &wrong);
}

/// N12: districts where they belong.
fn districts_lie_where_they_belong(grown: &[Grown], census: bool) {
    let mut wrong: Vec<String> = Vec::new();
    let mut by: HashMap<District, usize> = HashMap::new();
    for (g, t) in all(grown) {
        for s in t.stands.iter().filter(|s| role(s.kind) == Role::Row) {
            let front = s.at(s.lot.size.x * 0.5, 0.0);
            *by.entry(s.lot.district).or_default() += 1;
            match s.lot.district {
                District::Market => check!(
                    wrong,
                    front.distance(t.market) < 90.0,
                    "{}: a market lot {:.0} m from the market",
                    name(g, t),
                    front.distance(t.market)
                ),
                District::Riverside => check!(
                    wrong,
                    g.land.sample(front, None).wet.edge < 60.0,
                    "{}: a riverside lot far from the water",
                    name(g, t)
                ),
                _ => {}
            }
        }
    }
    println!("lots by district: {by:?}");
    check!(wrong, !census || by.len() >= 4, "{by:?}");
    report("districts_lie_where_they_belong", &wrong);
}

/// N13: the same town whatever was asked before, from its own site and the land only.
#[test]
fn a_town_grows_the_same_whatever_was_asked_before() {
    let a = Land::new(2);
    let b = Land::new(2);
    // (b is asked about a far tile first.)
    let _ = b.town((2, 2));
    let _ = b.works((2, 2));
    let sites: Vec<Site> = (-2..=2)
        .flat_map(|j| (-2..=2).map(move |i| (i, j)))
        .filter_map(|t| a.town(t))
        .take(1)
        .collect();
    assert!(!sites.is_empty());
    for site in &sites {
        let (x, y) = (Town::grow(&a, site, 2), Town::grow(&b, site, 2));
        assert_eq!(x.stands.len(), y.stands.len());
        assert_eq!(x.streets.len(), y.streets.len());
        for (s, t) in x.stands.iter().zip(&y.stands) {
            assert!(
                s.kind == t.kind
                    && s.corner == t.corner
                    && s.facing == t.facing
                    && s.lot.seed == t.lot.seed
                    && s.lot.size == t.lot.size
            );
        }
    }
}

/// Maps of the grown towns for a person to judge them by:
/// `TOWN_MAPS=<dir> cargo test -p cathedra town::tests::maps -- --nocapture`
/// writes one PNG a town (streets grey, squares sand, lots by district,
/// churches purple, the wall red, gates black, water blue). Without
/// `TOWN_MAPS` it does nothing.
#[test]
fn maps() -> Result<(), String> {
    use crate::land::maps::Canvas;
    let Ok(dir) = std::env::var("TOWN_MAPS") else {
        return Ok(());
    };
    let dir = std::path::PathBuf::from(dir);
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let grown = &census();
    for (g, t) in all(grown) {
        let side = 1200usize;
        let half = t.site.radius() + t.reach + 30.0;
        let px = side as f32 / (2.0 * half);
        let lo = t.market - Vec2::splat(half);
        let to = |p: Vec2| (p - lo) * px;
        let mut c = Canvas::new(side, side, [235, 235, 225]);
        // The ground: shaded by height, water blue.
        let step = 4usize;
        let level = t.site.level;
        for j in (0..side).step_by(step) {
            for i in (0..side).step_by(step) {
                let p = lo + Vec2::new(i as f32, j as f32) / px;
                let sm = g.land.sample(p, None);
                let colour = if !sm.dry() {
                    [120, 160, 210]
                } else {
                    let v = ((sm.h - level) * 6.0).clamp(-60.0, 60.0) as i32;
                    [
                        (200 + v / 2) as u8,
                        (215 + v / 3) as u8,
                        (180 + v / 3) as u8,
                    ]
                };
                c.rect(i as i32, j as i32, step as i32, step as i32, colour);
            }
        }
        let fill = |c: &mut Canvas, poly: &[Vec2], colour: [u8; 3]| {
            let lo = poly.iter().copied().fold(Vec2::splat(f32::MAX), Vec2::min);
            let hi = poly.iter().copied().fold(Vec2::splat(f32::MIN), Vec2::max);
            let (a, b) = (to(lo), to(hi));
            for y in a.y as i32..=b.y as i32 {
                for x in a.x as i32..=b.x as i32 {
                    let p = lo + (Vec2::new(x as f32, y as f32) - a) / px;
                    if inside(p, poly) {
                        c.set(x, y, colour);
                    }
                }
            }
        };
        for q in &t.squares {
            let colour = match q.what {
                Open::Close => [215, 225, 200],
                _ => [240, 220, 160],
            };
            fill(&mut c, &q.poly, colour);
        }
        for s in &t.streets {
            let colour = match s.way {
                Way::Main => [110, 100, 90],
                Way::Wall => [150, 120, 120],
                Way::Quayside => [90, 110, 150],
                _ if s.planned => [120, 140, 120],
                _ => [150, 145, 135],
            };
            let thick = ((s.half * 2.0 * px).round() as i32).max(1);
            for w in s.pts.windows(2) {
                if let (Some(&a), Some(&b)) = (w.first(), w.get(1)) {
                    c.line(to(a), to(b), thick, colour);
                }
            }
        }
        for s in &t.stands {
            let colour = match role(s.kind) {
                Role::Great | Role::Parish => [120, 60, 150],
                Role::Close => [150, 100, 170],
                Role::Wall if gateway(s.kind) => [0, 0, 0],
                Role::Wall => [190, 40, 40],
                Role::Civic => [60, 90, 160],
                Role::Graves => [90, 120, 90],
                Role::Monument => [250, 250, 250],
                Role::Row => match s.lot.district {
                    District::Market => [220, 150, 60],
                    District::Rich => [200, 120, 110],
                    District::Riverside => [80, 140, 160],
                    District::Clerical => [170, 140, 190],
                    District::Poor => [160, 130, 100],
                },
            };
            let corners = s.corners();
            fill(&mut c, &corners, colour);
            for k in 0..4 {
                if let (Some(&a), Some(&b)) = (corners.get(k), corners.get((k + 1) % 4)) {
                    c.line(to(a), to(b), 1, [60, 50, 40]);
                }
            }
        }
        if let Some((start, _)) = t.start {
            let p = to(Vec2::new(start.x, start.z));
            c.disc(p.x as i32, p.y as i32, 4, [255, 0, 0]);
        }
        let label = format!(
            "SEED {} {} {} STREETS {} LOTS",
            g.seed,
            t.site.place.name(),
            t.streets.len(),
            t.stands.len()
        );
        c.text(10, 10, 3, &label, [0, 0, 0]);
        let file = format!(
            "seed{}-{}-{:.0}_{:.0}.png",
            g.seed,
            t.site.place.name(),
            t.site.at.x,
            t.site.at.y
        );
        assert!(std::fs::write(dir.join(file), c.png()?).is_ok());
    }
    Ok(())
}

/// A walk for a person to take (and the desk to time): `TOWN_WAY=<file>
/// TOWN=<seed> cargo test -p cathedra town::tests::way -- --nocapture`
/// writes lines "x y z": from the start before the city's cathedral, across
/// the market, out along the main street that runs longest through the town,
/// through its gate and on along the road for a kilometre and more.
#[test]
fn way() {
    let Ok(file) = std::env::var("TOWN_WAY") else {
        return;
    };
    let (country, at, plan) = crate::country::town_for_pictures();
    let Some(town) = plan
        .towns
        .iter()
        .min_by(|a, b| a.market.distance(at).total_cmp(&b.market.distance(at)))
    else {
        return;
    };
    let land = &country.land;
    // The road out: of the land's roads ending at the market, the one whose
    // first kilometre out of the gate climbs least.
    let works = land.works(crate::land::tile_of(town.market));
    let roads: Vec<Vec<Vec2>> = works
        .roads()
        .iter()
        .filter(|r| !r.lane)
        .filter_map(|r| {
            let (a, b) = (*r.pts.first()?, *r.pts.last()?);
            if a.distance(town.market) < 30.0 {
                Some(r.pts.clone())
            } else if b.distance(town.market) < 30.0 {
                Some(r.pts.iter().rev().copied().collect())
            } else {
                None
            }
        })
        .collect();
    let climb = |pts: &Vec<Vec2>| {
        pts.windows(2)
            .take(160)
            .filter_map(|w| {
                let (a, b) = (w.first()?, w.get(1)?);
                Some((land.height(a.x, a.y) - land.height(b.x, b.y)).abs())
            })
            .sum::<f32>()
    };
    let Some(road) = roads.iter().min_by(|a, b| climb(a).total_cmp(&climb(b))) else {
        return;
    };
    let mut pts = vec![at, town.market];
    let mut walked = 0.0;
    for w in road.windows(2) {
        let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else {
            continue;
        };
        if a.distance(town.market) < 20.0 {
            continue;
        }
        pts.push(a);
        walked += a.distance(b);
        if walked > 1400.0 {
            break;
        }
    }
    let mut out = String::new();
    for p in &pts {
        let y = land.height(p.x, p.y) + 0.05;
        out.push_str(&format!("{:.2} {:.2} {:.2}\n", p.x, y, p.y));
    }
    assert!(std::fs::write(&file, out).is_ok());
    println!("{} points, {walked:.0} m of road", pts.len());
}
