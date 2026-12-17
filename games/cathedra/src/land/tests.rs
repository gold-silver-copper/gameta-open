//! What must hold of the land over seeds: the numbered statements of
//! `GENERATION.md` section 5, the one height, cells that meet, the same
//! land in any order, and a road walked on the land's own triangles.

use super::settle::{leaves, prominence};
use super::*;
use super::{cover, hydro, mesh, relief};
use crate::solid::Solid;
use crate::walk::{self, Walker};
use glam::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::ops::RangeInclusive;

/// What is counted over a stretch of a world, for the tests and the tables.
#[derive(Default)]
pub struct Counts {
    pub tiles: usize,
    /// Of `probes` points looked at, how many were dry land.
    pub land: usize,
    pub probes: usize,
    pub places: HashMap<Place, usize>,
    pub was: HashMap<Place, usize>,
    /// From each town to the nearest other.
    pub town_near: Vec<f32>,
    /// Towns by a river, on the sea, by a lake, elsewhere.
    pub town_by: [usize; 4],
    pub town_roads: Vec<f32>,
    pub road_len: Vec<f32>,
    /// Each road's steepest stretch; each lane's (stairs apart).
    pub road_grade: Vec<f32>,
    /// The steepest 8 m of the ground itself along each road's middle (bridges apart).
    pub road_ground: Vec<f32>,
    pub lane_len: Vec<f32>,
    pub lane_grade: Vec<f32>,
    pub stair_grade: Vec<f32>,
    /// Along a road from one village or hamlet to the next.
    pub gaps: Vec<f32>,
    pub mon_town: Vec<f32>,
    pub mon_water: Vec<f32>,
    pub mon_road: Vec<f32>,
    pub castle_rise: Vec<f32>,
    pub castle_crag: usize,
    pub mill_fall: Vec<f32>,
    pub mill_edge: Vec<f32>,
    pub windmill_rise: Vec<f32>,
    pub vines: usize,
    pub vines_sunny: usize,
    pub hermit_far: Vec<f32>,
    pub hermit_road: Vec<f32>,
    pub quarry_grade: Vec<f32>,
    pub quarry_town: Vec<f32>,
    pub gallows_far: Vec<f32>,
    pub cover: HashMap<Cover, usize>,
    /// Ground faces by their normal's y: 0.8 and over, 0.62 to 0.8, under 0.62, upright.
    pub faces: [usize; 4],
    pub junctions: usize,
    pub junction_shrines: usize,
    /// Points of roads over water, and those a bridge or ford covers.
    pub wet: usize,
    pub wet_covered: usize,
    /// From each site's edge to the nearest road or lane.
    pub access: Vec<(Place, f32)>,
    /// Lanes that end on no road.
    pub loose: usize,
    pub villages_without_church: usize,
    pub cathedrals_out_of_cities: usize,
}

fn stat(v: &[f32]) -> (f32, f32, f32) {
    let mut v = v.to_vec();
    v.sort_by(f32::total_cmp);
    (
        v.first().copied().unwrap_or(f32::NAN),
        v.get(v.len() / 2).copied().unwrap_or(f32::NAN),
        v.last().copied().unwrap_or(f32::NAN),
    )
}

fn share(v: &[f32], f: impl Fn(f32) -> bool) -> f32 {
    v.iter().filter(|&&x| f(x)).count() as f32 / v.len().max(1) as f32
}

fn far_from(roads: &[std::sync::Arc<Road>], p: Vec2) -> f32 {
    roads
        .iter()
        .flat_map(|r| r.pts.iter())
        .map(|q| q.distance(p))
        .fold(f32::INFINITY, f32::min)
}

/// Counts the tiles `range` x `range` of `land` into `c`.
pub fn count(land: &Land, range: RangeInclusive<i32>, c: &mut Counts) {
    count_round(land, (0, 0), range, c);
}

/// Counts the tiles `range` x `range` from the tile `mid` of `land` into `c`.
fn count_round(land: &Land, mid: Tile, range: RangeInclusive<i32>, c: &mut Counts) {
    let mut seen: HashSet<[u32; 4]> = HashSet::new();
    for tj in range.clone() {
        for ti in range.clone() {
            let (ti, tj) = (mid.0 + ti, mid.1 + tj);
            let tile = (ti, tj);
            c.tiles += 1;
            let min = tile_min(tile);
            let sites = land.sites(tile);
            let local = land.local(tile);
            let main = land.roads_about(tile, 0);
            let wide = land.roads_about(tile, 1);
            let mut ways = wide.clone();
            for dj in -1..=1 {
                for di in -1..=1 {
                    ways.extend(land.local((ti + di, tj + dj)).lanes.iter().cloned());
                }
            }
            let towns: Vec<Site> = (-1..=1)
                .flat_map(|dj| (-1..=1).map(move |di| (ti + di, tj + dj)))
                .filter_map(|t| land.town(t))
                .collect();
            let mut settled = towns.clone();
            settled.extend(
                wide.iter()
                    .flat_map(|r| r.sites.iter())
                    .filter(|s| s.place.settled()),
            );

            for j in 0..12 {
                for i in 0..12 {
                    let p = min + (Vec2::new(i as f32, j as f32) + 0.5) * (TILE / 12.0);
                    let cover = land.cover(p);
                    c.probes += 1;
                    c.land += usize::from(!cover.wet());
                    *c.cover.entry(cover).or_default() += 1;
                }
            }
            for k in 0..3 {
                let h = seed::cell(land.seed, 0x7E57, ti * 7 + k, tj);
                let cell = (min / CELL).as_ivec2()
                    + glam::IVec2::new((h % 48) as i32, (h / 48 % 48) as i32);
                for t in land.mesh(cell.x, cell.y).ground.triangles() {
                    let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                    let slot = if n.y >= 0.8 {
                        0
                    } else if n.y >= 0.62 {
                        1
                    } else if n.y.abs() > 0.05 {
                        2
                    } else {
                        3
                    };
                    if let Some(f) = c.faces.get_mut(slot) {
                        *f += 1;
                    }
                }
            }

            if let Some(t) = land.town(tile) {
                let near = towns
                    .iter()
                    .map(|o| o.at.distance(t.at))
                    .filter(|&d| d > 1.0)
                    .fold(f32::INFINITY, f32::min);
                if near.is_finite() {
                    c.town_near.push(near);
                }
                let wet = land.ground0(t.at).2;
                let by = if settle::by_sea(land, t.at) {
                    1
                } else if wet.edge <= 260.0 && !wet.lake && wet.flow >= 10.0 {
                    0
                } else if wet.edge <= 300.0 && wet.lake {
                    2
                } else {
                    3
                };
                if let Some(n) = c.town_by.get_mut(by) {
                    *n += 1;
                }
                c.town_roads.push(main.len() as f32);
            }

            for road in main.iter().chain(&local.lanes) {
                if !seen.insert(road.key()) {
                    continue;
                }
                let steepest = |skip: usize, take: usize| {
                    let ends = || road.pts.iter().zip(&road.level);
                    ends()
                        .zip(ends().skip(1))
                        .skip(skip)
                        .take(take)
                        .map(|((a, la), (b, lb))| (la - lb).abs() / a.distance(*b).max(0.01))
                        .fold(0.0, f32::max)
                };
                if road.lane {
                    c.lane_len.push(road.length());
                    c.lane_grade.push(steepest(road.stairs, usize::MAX));
                    if road.stairs > 0 {
                        c.stair_grade.push(steepest(0, road.stairs));
                    }
                    // It ends on a road or on another lane.
                    if let Some(&end) = road.pts.last() {
                        let others = ways.iter().filter(|r| r.key() != road.key());
                        let join = others
                            .flat_map(|r| r.pts.iter())
                            .map(|q| q.distance(end))
                            .fold(f32::INFINITY, f32::min);
                        c.loose += usize::from(join > 0.5);
                        // What the lane leads to (it starts there).
                        let to = road.pts.first().and_then(|&from| {
                            local.sites.iter().find(|s| s.at.distance(from) < 1.0)
                        });
                        let marked = to.is_some_and(|s| {
                            matches!(
                                s.was.unwrap_or(s.place),
                                Place::Monastery | Place::Castle | Place::Hamlet | Place::Hermitage
                            )
                        });
                        // (Outside every settlement: the one it leads to too.)
                        let outside = settled
                            .iter()
                            .chain(to.filter(|s| s.round))
                            .all(|s| s.outside(end) > 20.0);
                        if marked && outside {
                            c.junctions += 1;
                            let shrine = local
                                .sites
                                .iter()
                                .any(|s| s.place == Place::Shrine && s.at.distance(end) <= 20.0);
                            c.junction_shrines += usize::from(shrine);
                        }
                    }
                } else {
                    c.road_len.push(road.length());
                    let high: Vec<f32> = road.pts.iter().map(|p| land.height(p.x, p.y)).collect();
                    let dry =
                        |k: usize| !road.crossings.iter().any(|x| k + 1 >= x.from && k <= x.to);
                    let ground = high
                        .iter()
                        .zip(high.iter().skip(1))
                        .zip(road.spans())
                        .zip(0usize..)
                        .filter(|&(_, k)| dry(k))
                        .map(|(((a, b), d), _)| (a - b).abs() / d.max(0.01))
                        .fold(0.0, f32::max);
                    c.road_ground.push(ground);
                    c.road_grade.push(steepest(0, usize::MAX));
                    let mut homes: Vec<f32> =
                        road.sites
                            .iter()
                            .filter(|s| s.place.settled())
                            .filter_map(|s| {
                                let (k, _) = road.pts.iter().enumerate().min_by(|a, b| {
                                    a.1.distance(s.at).total_cmp(&b.1.distance(s.at))
                                })?;
                                Some(k as f32 * roads::SPAN)
                            })
                            .collect();
                    homes.sort_by(f32::total_cmp);
                    c.gaps
                        .extend(homes.iter().zip(homes.iter().skip(1)).map(|(a, b)| b - a));
                }
                for (&p, k) in road.pts.iter().zip(0usize..) {
                    let (h, level, _) = land.ground0(p);
                    if level > h {
                        c.wet += 1;
                        c.wet_covered +=
                            usize::from(road.crossings.iter().any(|x| k >= x.from && k <= x.to));
                    }
                }
            }

            for s in &sites {
                *c.places.entry(s.place).or_default() += 1;
                if let Some(was) = s.was {
                    *c.was.entry(was).or_default() += 1;
                }
                let town = towns
                    .iter()
                    .map(|t| t.at.distance(s.at))
                    .fold(f32::INFINITY, f32::min);
                let lonely = settled
                    .iter()
                    .chain(sites.iter().filter(|o| {
                        matches!(o.place, Place::Hamlet | Place::Monastery | Place::Castle)
                    }))
                    .filter(|o| o.at.distance(s.at) > 1.0)
                    .map(|o| o.outside(s.at))
                    .fold(f32::INFINITY, f32::min);
                if !matches!(s.place, Place::City | Place::Town) {
                    c.access
                        .push((s.place, (far_from(&ways, s.at) - s.radius()).max(0.0)));
                }
                let has = |k: crate::kinds::Kind| s.wants().iter().any(|&(w, _)| w == Want::Has(k));
                if s.place == Place::Village && !has(crate::kinds::Kind::ParishChurch) {
                    c.villages_without_church += 1;
                }
                if s.place != Place::City && has(crate::kinds::Kind::Cathedral) {
                    c.cathedrals_out_of_cities += 1;
                }
                let slope = || {
                    let h = |d: Vec2| land.ground0(s.at + d * 24.0).0;
                    Vec2::new(h(Vec2::X) - h(-Vec2::X), h(Vec2::Y) - h(-Vec2::Y)) / 48.0
                };
                match s.was.unwrap_or(s.place) {
                    Place::Monastery => {
                        c.mon_town.push(town);
                        c.mon_water.push(land.ground0(s.at).2.edge);
                        c.mon_road.push(far_from(&wide, s.at));
                    }
                    Place::Castle => {
                        let ring: f32 = (0..8)
                            .map(|k| {
                                land.ground0(
                                    s.at + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4)
                                        * 150.0,
                                )
                                .0
                            })
                            .sum();
                        c.castle_rise.push(s.level - ring / 8.0);
                        c.castle_crag += usize::from(land.crag(s.at).is_some());
                    }
                    Place::Watermill => {
                        let wet = land.ground0(s.at).2;
                        c.mill_fall.push(wet.fall);
                        c.mill_edge.push(wet.edge - s.half.y);
                    }
                    Place::Windmill => c.windmill_rise.push(prominence(land, s.at, 150.0)),
                    Place::Vineyard => {
                        let g = slope();
                        c.vines += 1;
                        let sunny = -g.y / g.length().max(1e-3) >= 0.5
                            && (0.05..=0.35).contains(&g.length());
                        c.vines_sunny += usize::from(sunny);
                    }
                    Place::Hermitage => {
                        c.hermit_far.push(lonely);
                        c.hermit_road.push(far_from(&wide, s.at));
                    }
                    Place::Quarry => {
                        c.quarry_grade.push(slope().length());
                        c.quarry_town.push(town);
                    }
                    Place::Gallows => {
                        if let Some(t) = land.town(tile) {
                            c.gallows_far.push(t.outside(s.at));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

impl Counts {
    /// The counts as tables in plain words.
    pub fn report(&self, seeds: u32) -> String {
        let mut out = String::new();
        let km2 = self.tiles as f32 * (TILE / 1000.0).powi(2);
        let land = km2 * self.land as f32 / self.probes.max(1) as f32;
        let _ = writeln!(
            out,
            "\n## What was counted\n\n{seeds} seeds, {} tiles of {:.1} km: {km2:.0} km2, of it {land:.0} km2 land.\n",
            self.tiles,
            TILE / 1000.0
        );
        let _ = writeln!(
            out,
            "| Kind | Count | Per km2 of land | One every |\n|---|---|---|---|"
        );
        for &p in Place::ALL {
            let n = self.places.get(&p).copied().unwrap_or(0);
            let _ = writeln!(
                out,
                "| {} | {n} | {:.2} | {:.1} km2 |",
                p.name(),
                n as f32 / land,
                land / n.max(1) as f32
            );
        }
        let ruins: Vec<String> = Place::ALL
            .iter()
            .filter_map(|p| Some(format!("{} {}", self.was.get(p)?, p.name())))
            .collect();
        let _ = writeln!(out, "\nRuins were: {}.", ruins.join(", "));

        let _ = writeln!(
            out,
            "\n| Measure | Least | Median | Most |\n|---|---|---|---|"
        );
        let mut row = |name: &str, v: &[f32], unit: &str| {
            let (a, b, c) = stat(v);
            let _ = writeln!(
                out,
                "| {name} ({}) | {a:.2} {unit} | {b:.2} {unit} | {c:.2} {unit} |",
                v.len()
            );
        };
        row("town to the nearest town", &self.town_near, "m");
        row("roads at a town", &self.town_roads, "");
        row("a road's length", &self.road_len, "m");
        row("a road's steepest stretch (grade)", &self.road_grade, "");
        row(
            "the ground along a road's middle: its steepest 8 m",
            &self.road_ground,
            "",
        );
        row("a lane's length", &self.lane_len, "m");
        row(
            "a lane's steepest stretch, stairs apart",
            &self.lane_grade,
            "",
        );
        row("a crag stair's steepest stretch", &self.stair_grade, "");
        row(
            "village or hamlet to the next along a road",
            &self.gaps,
            "m",
        );
        row(
            "monastery to the nearest town's centre",
            &self.mon_town,
            "m",
        );
        row("monastery to water", &self.mon_water, "m");
        row("monastery to the nearest town road", &self.mon_road, "m");
        row(
            "castle over the land 150 m round it",
            &self.castle_rise,
            "m",
        );
        row("watermill's stream: fall", &self.mill_fall, "");
        row("watermill to its stream's edge", &self.mill_edge, "m");
        row(
            "windmill over the land 150 m round it",
            &self.windmill_rise,
            "m",
        );
        row(
            "hermitage to the nearest settlement, monastery or castle",
            &self.hermit_far,
            "m",
        );
        row("hermitage to the nearest town road", &self.hermit_road, "m");
        row("quarry's hillside (grade)", &self.quarry_grade, "");
        row(
            "quarry to the nearest town's centre",
            &self.quarry_town,
            "m",
        );
        row("gallows beyond the town's edge", &self.gallows_far, "m");
        let reach: Vec<f32> = self.access.iter().map(|a| a.1).collect();
        row("a site's edge to the nearest road or lane", &reach, "m");

        let (_, near, _) = stat(&self.town_near);
        let towns: usize = self.town_by.iter().sum();
        let [river, sea, lake, other] = self.town_by;
        let faces: usize = self.faces.iter().sum();
        let [gentle, steep, sticky, upright] =
            self.faces.map(|n| n as f32 * 100.0 / faces.max(1) as f32);
        let _ = writeln!(
            out,
            "\n- Town to town (median): {:.1} min at a walk (3.6 m/s), {:.1} min at a run (7 m/s).\n\
             - Of {towns} towns: {sea} within 300 m of the sea, {river} by a river of flow 10 or more, {lake} by a lake, {other} elsewhere (a rise or open ground).\n\
             - Monasteries within 200 m of water: {:.0} %. Castles on a crag: {} of {}.\n\
             - Vineyards facing within 60 degrees of south on a grade of 0.05-0.35: {} of {}.\n\
             - Lanes to a monastery, castle, hamlet or hermitage that leave a road outside any settlement: {}, with a shrine there: {}.\n\
             - Road and lane points over water: {}, under a bridge or ford site: {}. Lanes ending on no road: {}.\n\
             - Ground faces: {gentle:.2} % with normal y 0.8 or more, {steep:.2} % 0.62 to 0.8 (still stood on), {sticky:.3} % under 0.62 and not upright, {upright:.2} % upright (cliffs and decks' sides).",
            near / 3.6 / 60.0,
            near / 7.0 / 60.0,
            share(&self.mon_water, |d| d <= 200.0) * 100.0,
            self.castle_crag,
            self.castle_rise.len(),
            self.vines_sunny,
            self.vines,
            self.junctions,
            self.junction_shrines,
            self.wet,
            self.wet_covered,
            self.loose,
        );
        let _ = writeln!(out, "\n| Cover | Share |\n|---|---|");
        let mut cover: Vec<(&Cover, &usize)> = self.cover.iter().collect();
        cover.sort_by_key(|c| std::cmp::Reverse(*c.1));
        for (c, n) in cover {
            let _ = writeln!(
                out,
                "| {c:?} | {:.1} % |",
                *n as f32 * 100.0 / self.probes.max(1) as f32
            );
        }
        out
    }
}

/// The worlds a road is looked for in, until enough are walked.
const SEEDS: RangeInclusive<u32> = 1..=5;
/// The worlds looked at where one would do: two, so that none is the rule.
const FEW: RangeInclusive<u32> = 1..=2;

/// What a tile's land is (its water, its works) is worked out once,
/// however many workers ask for it at the same time; the others wait for
/// it: four asking at once for one tile's works make it once.
#[test]
fn a_tile_is_worked_out_once_when_many_ask_for_it_at_once() {
    let land = Land::new(1);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| land.works((0, 0)));
        }
    });
    let made = land.works.made();
    assert_eq!(
        made, 1,
        "four workers asking at once made a tile's works {made} times"
    );
}

/// The numbered rules of placement (`GENERATION.md` section 5) over what
/// was counted: what holds of every town, road, lane and site; and, over
/// a census of many tiles (`true`), what holds only of many together (how
/// many there are, a median, shares).
fn rules(c: &Counts, census: bool) {
    let least = |v: &[f32]| stat(v).0;
    let most = |v: &[f32]| stat(v).2;
    // T1, T2
    assert!(
        !census || c.town_near.len() >= 10,
        "towns: {}",
        c.town_near.len()
    );
    assert!(
        c.town_near.is_empty() || least(&c.town_near) >= 1400.0,
        "towns {} m apart",
        least(&c.town_near)
    );
    let (_, median, _) = stat(&c.town_near);
    assert!(
        !census || (2000.0..=3200.0).contains(&median),
        "median town spacing {median}"
    );
    assert_eq!(c.cathedrals_out_of_cities, 0);
    // R1, R2, R3
    assert!(
        // (No segment steeper than the grade: rounding alone.)
        most(&c.road_grade) <= roads::GRADE + 1e-4,
        "road grade {}",
        most(&c.road_grade)
    );
    assert!(
        most(&c.road_ground) <= 0.16,
        "the ground along a road climbs at {}",
        most(&c.road_ground)
    );
    assert!(
        most(&c.lane_grade) <= roads::LANE_GRADE + 1e-4,
        "lane grade {}",
        most(&c.lane_grade)
    );
    assert!(
        c.stair_grade.is_empty() || most(&c.stair_grade) <= 0.36,
        "stairs {}",
        most(&c.stair_grade)
    );
    assert_eq!(
        c.wet, c.wet_covered,
        "water under a road with no bridge or ford"
    );
    assert_eq!(c.loose, 0, "lanes that end on no road");
    for &(place, far) in &c.access {
        let reach = match place {
            Place::Vineyard => 130.0,
            Place::Orchard => 90.0,
            _ => 45.0,
        };
        assert!(far <= reach, "a {} {far} m from any road", place.name());
    }
    // V1
    assert!(
        c.gaps.is_empty() || least(&c.gaps) >= 500.0,
        "villages {} m apart",
        least(&c.gaps)
    );
    assert_eq!(c.villages_without_church, 0);
    // F1
    assert!(
        !census || c.vines_sunny * 100 >= c.vines * 85,
        "{} of {} vineyards sunny",
        c.vines_sunny,
        c.vines
    );
    // M1
    assert!(
        !census || !c.mon_town.is_empty(),
        "no monastery in {} tiles",
        c.tiles
    );
    assert!(
        c.mon_town.is_empty() || least(&c.mon_town) >= 1500.0,
        "a monastery {} m from a town",
        least(&c.mon_town)
    );
    assert!(
        c.mon_road.is_empty() || least(&c.mon_road) >= 250.0,
        "a monastery {} m from a road",
        least(&c.mon_road)
    );
    assert!(
        !census || share(&c.mon_water, |d| d <= 200.0) >= 0.9,
        "monasteries by water"
    );
    // C1
    assert!(
        c.castle_rise.is_empty() || least(&c.castle_rise) >= 8.0,
        "a castle {} m up",
        least(&c.castle_rise)
    );
    // L1
    assert!(
        c.mill_fall.is_empty() || least(&c.mill_fall) >= 0.008,
        "a mill on a fall of {}",
        least(&c.mill_fall)
    );
    assert!(
        c.mill_edge.is_empty() || most(&c.mill_edge) <= 25.0,
        "a mill {} m from its stream",
        most(&c.mill_edge)
    );
    assert!(
        c.windmill_rise.is_empty() || least(&c.windmill_rise) >= 3.0,
        "windmill {}",
        least(&c.windmill_rise)
    );
    // S1
    assert!(!census || c.junctions > 0);
    assert_eq!(
        c.junctions, c.junction_shrines,
        "lane ends without a shrine"
    );
    // X1
    assert!(
        c.gallows_far.iter().all(|d| (150.0..=450.0).contains(d)),
        "gallows {:?}",
        c.gallows_far
    );
    assert!(
        c.hermit_far.is_empty() || least(&c.hermit_far) >= 700.0,
        "hermit {}",
        least(&c.hermit_far)
    );
    assert!(c.hermit_road.is_empty() || least(&c.hermit_road) >= 300.0);
    assert!(
        c.quarry_grade.is_empty() || least(&c.quarry_grade) >= 0.15,
        "quarry {}",
        least(&c.quarry_grade)
    );
    assert!(c.quarry_town.is_empty() || most(&c.quarry_town) <= 1500.0);
    // G1
    let faces: usize = c.faces.iter().sum();
    assert!(c.faces[0] * 100 >= faces * 99, "gentle faces {:?}", c.faces);
}

#[test]
fn rivers_never_run_uphill_and_keep_their_beds() {
    for seed in FEW {
        let land = Land::new(seed);
        for tile in [(0, 0), (1, 0)] {
            let waters = land.waters(tile);
            for r in &waters.reaches {
                assert!(
                    r.wb <= r.wa,
                    "seed {seed}: a stretch climbs from {} to {}",
                    r.wa,
                    r.wb
                );
                // What it runs into is no higher than where it ends.
                for next in waters
                    .reaches
                    .iter()
                    .filter(|n| n.a.distance(r.b) < 0.01 && !n.lake)
                {
                    assert!(
                        next.wa <= r.wb + 1e-3,
                        "seed {seed}: water steps up at {}",
                        r.b
                    );
                }
                let mid = (r.a + r.b) * 0.5;
                if r.lake || tile_of(mid) != tile {
                    continue;
                }
                // In mid-stream the ground is under the water; beside it the bank is not.
                let s = land.sample(mid, None);
                assert!(!s.dry(), "seed {seed}: a dry river at {mid}");
                assert!(
                    s.level - s.h <= WADE + 1e-3,
                    "seed {seed}: {} m deep at {mid}",
                    s.level - s.h
                );
                let along = (r.b - r.a).normalize_or_zero();
                let bank = mid + Vec2::new(-along.y, along.x) * ((r.ha + r.hb) * 0.5 + 4.0);
                let b = land.sample(bank, None);
                assert!(
                    !b.dry() || b.h >= s.level - 0.6,
                    "seed {seed}: the bank at {bank} is far under water: {b:?} beside {s:?}"
                );
            }
        }
    }
}

/// Worlds 1 and 2 are the same land whatever is asked of them first:
/// their heights, and the sites of tiles near and far. In the middle
/// of the world, and across the edge of the tile their highest summit
/// stands in ([`same_in_any_order`]).
#[test]
fn the_land_is_the_same_in_any_order() {
    for seed in FEW {
        same_in_any_order(seed, Vec2::ZERO, (1, 0));
        let tile = tile_of(summit(&Land::new(seed)).0);
        // (Half in the summit's tile, half in the next: the edge between.)
        let lo = tile_min(tile) + Vec2::new(TILE * 0.5, 0.0);
        same_in_any_order(seed, lo, tile);
    }
}

/// The world of `seed` asked two ways is one land: the heights of 200
/// points of the square of a tile's side from `lo` asked in order, then
/// the sites of `tile`; and in a world new made the sites of `tile`
/// first, then the same points backwards.
fn same_in_any_order(seed: u32, lo: Vec2, tile: Tile) {
    let points: Vec<Vec2> = (0..200)
        .map(|k| {
            let h = seed::cell(9, 9, k, 0);
            lo + Vec2::new(seed::unit(h), seed::unit(h.rotate_left(20))) * TILE
        })
        .collect();
    let (a, b) = (Land::new(seed), Land::new(seed));
    let ha: Vec<u32> = points
        .iter()
        .map(|p| a.height(p.x, p.y).to_bits())
        .collect();
    let (sa, sb) = (b.sites(tile), a.sites(tile));
    assert_eq!(sa.len(), sb.len(), "seed {seed}, tile {tile:?}");
    for (x, y) in sa.iter().zip(&sb) {
        assert_eq!(
            (x.place, x.at, x.level.to_bits()),
            (y.place, y.at, y.level.to_bits()),
            "seed {seed}, tile {tile:?}"
        );
    }
    let mut hb: Vec<u32> = points
        .iter()
        .rev()
        .map(|p| b.height(p.x, p.y).to_bits())
        .collect();
    hb.reverse();
    assert_eq!(ha, hb, "seed {seed}, from {lo}");
}

/// The cells a set of points lies in or within 6 m of.
fn cells_of(points: impl Iterator<Item = Vec2>) -> HashSet<(i32, i32)> {
    let mut cells = HashSet::new();
    for p in points {
        for d in [
            Vec2::new(6.0, 6.0),
            Vec2::new(-6.0, 6.0),
            Vec2::new(6.0, -6.0),
            Vec2::new(-6.0, -6.0),
        ] {
            let c = ((p + d) / CELL).floor();
            cells.insert((c.x as i32, c.y as i32));
        }
    }
    cells
}

fn solid_of(land: &Land, cells: &HashSet<(i32, i32)>) -> Solid {
    let meshes: Vec<CellMesh> = cells.iter().map(|&(i, j)| land.mesh(i, j)).collect();
    crate::solid::of(meshes.iter().flat_map(|m| m.ground.triangles()))
}

#[test]
fn cells_meet_and_the_height_is_the_mesh() {
    for seed in FEW {
        let land = Land::new(seed);
        // Round a town (roads, pads, likely water), and across a tile's edge.
        let town = (-2..=2)
            .flat_map(|j| (-2..=2).map(move |i| (i, j)))
            .find_map(|t| land.town(t));
        let mut starts = vec![(47, 20)];
        starts.extend(town.map(|t| ((t.at.x / CELL) as i32, (t.at.y / CELL) as i32)));
        for (ci, cj) in starts {
            // The points of a mesh on the line x = `at` (or z = `at`): where
            // along it and how high. Of water, only those over wet ground:
            // a sheet's rim lies hidden in the bank.
            let edge = |m: &Mesh, along_x: bool, at: f32, wet: bool| -> HashSet<(u32, u32)> {
                m.vertices
                    .iter()
                    .filter(|v| {
                        if along_x {
                            v.pos[2] == at
                        } else {
                            v.pos[0] == at
                        }
                    })
                    .filter(|v| !wet || !land.sample(Vec2::new(v.pos[0], v.pos[2]), None).dry())
                    .map(|v| {
                        let along = if along_x { v.pos[0] } else { v.pos[2] };
                        (along.to_bits(), v.pos[1].to_bits())
                    })
                    .collect()
            };
            let here = land.mesh(ci, cj);
            let (east, south) = (land.mesh(ci + 1, cj), land.mesh(ci, cj + 1));
            let (x, z) = ((ci + 1) as f32 * CELL, (cj + 1) as f32 * CELL);
            for (a, b, along_x, at, wet) in [
                (&here.ground, &east.ground, false, x, false),
                (&here.ground, &south.ground, true, z, false),
                (&here.water, &east.water, false, x, true),
                (&here.water, &south.water, true, z, true),
            ] {
                // Every point of the far cell's edge is a point of this
                // cell's (which also holds the walls between them).
                let (ea, eb) = (edge(a, along_x, at, wet), edge(b, along_x, at, wet));
                assert!(
                    eb.is_subset(&ea),
                    "seed {seed} cell {ci},{cj}: a crack at {at}"
                );
                assert!(wet || !ea.is_empty());
            }

            let solid = crate::solid::of(here.ground.triangles());
            let decks = !land
                .works(tile_of(Vec2::new(ci as f32, cj as f32) * CELL + 1.0))
                .decks
                .is_empty();
            let (mut same, mut all, mut steep) = (0, 0, 0);
            for k in 0..600 {
                let h = seed::cell(u64::from(seed), 0x44, k, ci);
                let p = (Vec2::new(ci as f32, cj as f32)
                    + Vec2::new(seed::unit(h), seed::unit(h.rotate_left(24))))
                    * CELL;
                let want = land.height(p.x, p.y);
                all += 1;
                match crate::solid::ground(&solid, p.x, p.y, want + 0.2, want - 0.2) {
                    Some(y) if (y - want).abs() < 2e-3 => same += 1,
                    Some(y) => assert!(
                        decks,
                        "seed {seed}: the mesh is at {y}, the height {want}, at {p}"
                    ),
                    // A face too steep to stand on is not ground to the walker.
                    None => steep += 1,
                }
            }
            assert!(
                same * 100 >= all * 97,
                "seed {seed} cell {ci},{cj}: {same} of {all} heights on the mesh, {steep} on no ground"
            );
        }
    }
}

use gothic::stone::Mesh;

#[test]
fn a_road_is_walked_from_town_to_town() {
    let mut walked = 0;
    let mut bridged = 0;
    for seed in SEEDS {
        let land = Land::new(seed);
        let roads: Vec<_> = (-1..=1)
            .flat_map(|j| (-1..=1).map(move |i| (i, j)))
            .flat_map(|t| land.roads_about(t, 0))
            .collect();
        // The shortest, and the shortest with a bridge.
        let short = roads.iter().min_by_key(|r| r.pts.len());
        let bridge = roads
            .iter()
            .filter(|r| r.crossings.iter().any(|c| c.bridge))
            .min_by_key(|r| r.pts.len());
        for road in short.into_iter().chain(bridge) {
            if walked >= 4 && bridged >= 1 {
                break;
            }
            let solid = solid_of(&land, &cells_of(road.pts.iter().copied()));
            // The ground along it; on a bridge, its deck.
            let way: Vec<Vec3> = road
                .pts
                .iter()
                .zip(&road.level)
                .zip(0usize..)
                .map(|((p, &l), k)| {
                    let deck = road
                        .crossings
                        .iter()
                        .any(|c| c.bridge && k >= c.from && k <= c.to);
                    Vec3::new(p.x, if deck { l } else { land.height(p.x, p.y) }, p.y)
                })
                .collect();
            let Some(&from) = way.first() else { continue };
            let mut w = Walker::new(from + Vec3::Y * 0.3, 0.0);
            let went = walk::tests::follow(&mut w, &solid, &way, true);
            assert!(
                went.is_ok(),
                "seed {seed}: on a road of {:.0} m: {went:?}",
                road.length()
            );
            walked += 1;
            bridged += usize::from(road.crossings.iter().any(|c| c.bridge));
        }
    }
    assert!(walked >= 3, "{walked} roads walked");
    assert!(bridged >= 1, "no road with a bridge was walked");
}

#[test]
fn a_castle_on_its_crag_is_reached_by_its_stair() {
    let mut climbed = 0;
    for seed in 1..=12u32 {
        let land = Land::new(seed);
        for t in (-1..=1).flat_map(|j| (-1..=1).map(move |i| (i, j))) {
            let local = land.local(t);
            for lane in local.lanes.iter().filter(|l| l.stairs > 0) {
                if climbed >= 2 {
                    return;
                }
                let solid = solid_of(&land, &cells_of(lane.pts.iter().copied()));
                // From the road up to the top: the lane backwards.
                let way: Vec<Vec3> = lane
                    .pts
                    .iter()
                    .zip(&lane.level)
                    .zip(0usize..)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .map(|((p, &l), k)| {
                        let deck = lane
                            .crossings
                            .iter()
                            .any(|c| c.bridge && k >= c.from && k <= c.to);
                        Vec3::new(p.x, if deck { l } else { land.height(p.x, p.y) }, p.y)
                    })
                    .collect();
                let Some(&from) = way.first() else { continue };
                let mut w = Walker::new(from + Vec3::Y * 0.3, 0.0);
                let went = walk::tests::follow(&mut w, &solid, &way, false);
                assert!(went.is_ok(), "seed {seed}: up a crag: {went:?}");
                let top = lane.pts.first().copied().unwrap_or(Vec2::ZERO);
                assert!(
                    land.crag(top).is_some(),
                    "seed {seed}: the stair's top is on no crag"
                );
                climbed += 1;
            }
        }
    }
    assert!(climbed >= 1, "no castle on a crag in 12 seeds");
}

/// Where a way leaves a circle is on the circle and on the way: on the
/// stretch that crosses it, not at the first point beyond (a way that
/// bends outside the circle leaves it where it did before the bend).
#[test]
fn a_way_leaves_a_circle_on_the_stretch_that_crosses_it() {
    let c = Vec2::new(10.0, -4.0);
    let r = 36.0;
    // Out along +x to 30 m, then a stretch that crosses at a slant, then a
    // sharp bend away outside.
    let (a, b) = (c + Vec2::new(30.0, 0.0), c + Vec2::new(46.0, 12.0));
    let way = [c, a, b, c + Vec2::new(46.0, 80.0)];
    let Some(p) = leaves(&way, c, r) else {
        panic!("a way that goes 80 m out leaves a circle of {r}");
    };
    assert!((p.distance(c) - r).abs() < 1e-3, "{p} is not on the circle");
    assert!(
        (a.distance(p) + p.distance(b) - a.distance(b)).abs() < 1e-3,
        "{p} is not on the stretch that crosses"
    );
    // (The first point beyond is another way from the middle altogether.)
    let beyond = (b - c).normalize().dot((p - c).normalize());
    assert!(beyond < 0.9999, "aimed at the point beyond: {beyond}");
    // The same however far the bend is, and whichever way it turns.
    assert_eq!(
        leaves(&[c, a, b, c + Vec2::new(-90.0, 12.0)], c, r),
        Some(p)
    );
    assert_eq!(leaves(&[c, a], c, r), None, "a way that ends inside");
    assert_eq!(leaves(&[b, a], c, r), Some(b), "one begun outside");
    assert_eq!(leaves(&[], c, r), None);
}

/// A castle of wards' gate stands where its lane comes in: its front
/// looks at the point where the lane crosses its curtain's line, so the
/// lane meets the middle of the gate whatever it does further out.
#[test]
fn a_castle_of_wards_fronts_where_its_lane_crosses_its_curtain() {
    let mut seen = 0;
    for seed in 1..=4u32 {
        let land = Land::new(seed);
        for t in (-1..=0).flat_map(|j| (-1..=0).map(move |i| (i, j))) {
            let local = land.local(t);
            for s in local.sites.iter().filter(|s| warded(s)) {
                let Some(lane) = local
                    .lanes
                    .iter()
                    .find(|l| l.pts.first().is_some_and(|p| p.distance(s.at) < 0.5))
                else {
                    continue;
                };
                let Some(crossing) = leaves(&lane.pts, s.at, CURTAIN) else {
                    continue;
                };
                let gate = s.at + s.front * CURTAIN;
                assert!(
                    gate.distance(crossing) < 0.05,
                    "seed {seed}: the castle at {} has its gate at {gate}, its lane crosses at {crossing}",
                    s.at
                );
                seen += 1;
            }
        }
    }
    assert!(seen >= 2, "{seen} castles of wards with a lane looked at");
}

/// Every world of 1-3 has its far land and a skyline round the middle:
/// in each of 128 directions the three ranges' tangents, every one a
/// number under 1, and each range's snow's ([`skyline_keeps_its_laws`]).
#[test]
fn the_far_land_and_the_skyline_are_there() {
    let seeds: Vec<u32> = (1..=3).collect();
    let checked = work::par_map(&seeds, &work::Budget::process(), |&seed| {
        let land = Land::new(seed);
        let far = land.far(Vec2::new(-512.0, -512.0), 32, 32.0);
        assert_eq!(far.indices.len(), 32 * 32 * 6, "seed {seed}");
        let sky = land.skyline(Vec3::new(0.0, land.height(0.0, 0.0) + 1.6, 0.0), 128, 400.0);
        assert_eq!(sky.len(), 128, "seed {seed}");
        skyline_keeps_its_laws(&sky, seed);
    });
    for (made, seed) in checked.into_iter().zip(&seeds) {
        made.unwrap_or_else(|_| panic!("seed {seed}: no far land or skyline (above)"));
    }
}

/// Whether a range's tangent is of a ridge that is there (not
/// `NO_RIDGE`, which is far under any real one).
fn ridge(top: f32) -> bool {
    top > NO_RIDGE * 0.1
}

/// What holds of every direction of a skyline: each range's tangent is
/// a number under 1 (`NO_RIDGE` exactly where there is no range), and
/// its snow's a number no more than 1 over it (under it where the range
/// wears snow; over it, so no snow, where there is no range).
fn skyline_keeps_its_laws(sky: &[[[f32; 4]; 2]], seed: u32) {
    for [tops, snows] in sky {
        for (top, snow) in tops.iter().zip(snows).take(3) {
            assert!(
                top.is_finite() && *top < 1.0 && (ridge(*top) || *top == NO_RIDGE),
                "seed {seed}: {tops:?}"
            );
            assert!(
                snow.is_finite() && (*snow <= top + 1.0 || !ridge(*top) && snow >= top),
                "seed {seed}: {tops:?} {snows:?}"
            );
        }
    }
}

/// The highest summit of `land` on a lattice 15 km each way from the
/// middle of the world: where it is and how far it stands over the
/// broad land.
fn summit(land: &Land) -> (Vec2, f32) {
    let over = |p: Vec2| relief::mountains(land.seed, p, relief::base(land.seed, p));
    (-100..=100)
        .flat_map(|j: i32| (-100..=100).map(move |i: i32| Vec2::new(i as f32, j as f32) * 150.0))
        .map(|p| (p, over(p)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((Vec2::ZERO, 0.0))
}

/// Mountains stand in the worlds: in each of 1-4 a summit 200 m and more
/// over the broad land within 15 km each way of the middle, and none over what a
/// summit may be. Their height is a number everywhere, never under 0,
/// and none off the high country; the land with them is no wall (its
/// grade under 1.5 everywhere, and over 0.75 at 2 % of points at most:
/// G1 of `GENERATION.md` is kept among them). The land far off (`relief::rough`) is the ground
/// itself away from water, to the small unevenness the ground adds; it
/// is the same asked twice. No river runs in the high country: its
/// streams rise below it.
#[test]
fn mountains_rise_over_the_high_country_and_keep_their_laws() {
    for seed in 1..=4u32 {
        let land = Land::new(seed);
        let s = land.seed;
        let (top, high) = summit(&land);
        assert!(
            high > 200.0 && high <= relief::SUMMIT,
            "seed {seed}: the highest summit stands {high} m over the broad land"
        );
        let mut steep = 0;
        for k in 0..4000 {
            let h = seed::cell(u64::from(seed), 0x30A7, k, 0);
            let p = top + (Vec2::new(seed::unit(h), seed::unit(h.rotate_left(24))) - 0.5) * 9000.0;
            let b = relief::base(s, p);
            let m = relief::mountains(s, p, b);
            assert!(m.is_finite() && m >= 0.0, "seed {seed}: {m} at {p}");
            assert!(
                m == 0.0 || relief::alpine(b) > 0.0,
                "seed {seed}: {m} at {p}"
            );
            let rough = relief::rough(s, p);
            assert_eq!(
                rough.to_bits(),
                relief::rough(s, p).to_bits(),
                "seed {seed}"
            );
            let rise = |d: Vec2| relief::rough(s, p + d * 2.0) - rough;
            let grade = Vec2::new(rise(Vec2::X), rise(Vec2::Y)).length() / 2.0;
            assert!(
                grade < 1.5,
                "seed {seed}: a wall (a grade of {grade}) at {p}"
            );
            steep += usize::from(grade > 0.75);
        }
        assert!(
            steep <= 80,
            "seed {seed}: {steep} of 4000 points round the summit steeper than 0.75"
        );
        // The summit's own tile: its ground, and its water.
        let tile = tile_of(top);
        let waters = land.waters(tile);
        let mut dry = 0;
        for k in 0..400 {
            let h = seed::cell(u64::from(seed), 0x30A8, k, 0);
            let p = tile_min(tile) + Vec2::new(seed::unit(h), seed::unit(h.rotate_left(24))) * TILE;
            let wet = waters.scan(p);
            if wet.mask < 1.0 {
                continue;
            }
            dry += 1;
            let (ground, rough) = (hydro::natural(s, p, &wet), relief::rough(s, p));
            assert!(
                (ground - rough).abs() <= 1.0,
                "seed {seed}: the ground is {ground} at {p}, the far land {rough}"
            );
        }
        assert!(dry >= 100, "seed {seed}: only {dry} points away from water");
        for r in &waters.reaches {
            let b = relief::base(s, r.a);
            assert!(
                b < 190.0,
                "seed {seed}: a river in the high country at {}, the broad land {b} m",
                r.a
            );
        }
    }
}

/// A mountain is banded by its height: over worlds 1-3, on the ground
/// 4.5 km round the highest summit, snow lies and only above its line
/// there, no wood or field stands over the trees' line, and what is
/// over the snow's line is snow or rock. The far land is painted as the
/// same country: grass, rock and snow over the mountain, and water on
/// every square whose four corners are under it (the nearest sea's).
#[test]
fn a_mountain_is_wooded_below_and_white_on_top() {
    use gothic::stone::mat;
    let (mut snowy, mut wooded) = (0, 0);
    for seed in 1..=3u32 {
        let land = Land::new(seed);
        let (top, _) = summit(&land);
        for k in 0..600 {
            let h = seed::cell(u64::from(seed), 0x5A0E, k, 0);
            let p = top + (Vec2::new(seed::unit(h), seed::unit(h.rotate_left(24))) - 0.5) * 4500.0;
            let (cover, high) = (land.cover(p), land.height(p.x, p.y));
            let (trees, snow) = cover::lines(land.seed, p);
            assert!(trees < snow, "seed {seed}: the lines at {p}");
            // (The height is the mesh's, the cover's its lattice's: 2 m between them.)
            match cover {
                Cover::Snow => assert!(high > snow - 2.0, "seed {seed}: snow at {high} m, {p}"),
                Cover::Forest | Cover::Field => {
                    assert!(
                        high < trees + 2.0,
                        "seed {seed}: {cover:?} at {high} m, {p}"
                    );
                }
                _ => {}
            }
            if high > snow + 2.0 && !cover.wet() {
                assert!(
                    matches!(
                        cover,
                        Cover::Snow | Cover::Rock | Cover::Road | Cover::Lane | Cover::Yard
                    ),
                    "seed {seed}: {cover:?} over the snow line at {high} m, {p}"
                );
            }
            snowy += usize::from(cover == Cover::Snow);
            wooded += usize::from(cover == Cover::Forest);
        }
        // The far land over the summit, and over the nearest sea to it.
        let sea = (1..200)
            .flat_map(|r: i32| (0..16).map(move |k| (r as f32 * 500.0, k as f32)))
            .map(|(far, k)| top + Vec2::from_angle(k * std::f32::consts::FRAC_PI_8) * far)
            .find(|p| relief::base(land.seed, *p) < -20.0);
        let mut seen: HashSet<(u8, [u8; 4])> = HashSet::new();
        for at in std::iter::once(top).chain(sea) {
            let min = (at / 256.0).floor() * 256.0 - 768.0;
            let far = land.far(min, 96, 16.0);
            assert_eq!(far.indices.len(), 96 * 96 * 6, "seed {seed}");
            seen.extend(far.vertices.iter().map(|v| (v.mat[0], v.tint)));
            // A square is water where all four of its corners are under it.
            let wet = |qi: usize, qj: usize| {
                let (h, level, _) = land.ground0(min + Vec2::new(qi as f32, qj as f32) * 16.0);
                level > h
            };
            for (quad, k) in far.vertices.chunks(6).zip(0usize..) {
                let (qi, qj) = (k % 96, k / 96);
                let all = wet(qi, qj) && wet(qi + 1, qj) && wet(qi, qj + 1) && wet(qi + 1, qj + 1);
                assert!(
                    quad.iter().all(|v| (v.mat[0] == mat::WATER) == all),
                    "seed {seed}: square {qi},{qj} of the far land from {min}"
                );
            }
        }
        let snow = mesh::paint(Cover::Snow);
        let has = |kind: u8| seen.iter().any(|(k, _)| *k == kind);
        assert!(
            has(mat::GRASS) && has(mat::ROCK) && has(mat::WATER),
            "seed {seed}: the far land is painted {seen:?}"
        );
        assert!(
            seen.contains(&(snow.0, [snow.1[0], snow.1[1], snow.1[2], 255])),
            "seed {seed}: no snow on the far land: {seen:?}"
        );
        assert!(
            seen.len() >= 5,
            "seed {seed}: the far land is painted {seen:?}"
        );
    }
    assert!(
        snowy >= 30 && wooded >= 30,
        "{snowy} points of snow, {wooded} of wood, of 1800 round three summits"
    );
}

/// From below a mountain the skyline has its ranges: in 128 directions
/// numbers under 1, the same asked twice; the three ranges are not one
/// line (somewhere each differs from the others). Each range has its
/// own snow line beside its own ridge ([`skyline_keeps_its_laws`]), so
/// the two are drawn from one direction to the next together and no
/// range is given another's snow: somewhere a range wears snow (its
/// snow's tangent under its ridge's) and somewhere one is bare (not
/// under it). Each range is the land between its own two distances and
/// no other's: asked from just inside a range's far edge (4.8, 9 and
/// 14 km) that range is there, and from just beyond it it is not, with
/// the ranges behind it there still; a skyline asked from beyond where
/// the far hills end (14 km) is still numbers: no ridge (`NO_RIDGE`),
/// and no snow on it. From high over every crest the ranges are there
/// still, each under the eye (a tangent under 0, and under -1 from high
/// enough): never taken for a range that is not there.
#[test]
fn the_skyline_is_three_ranges_each_with_its_own_snow() {
    let (mut snowy, mut bare) = (0, 0);
    for seed in 1..=4u32 {
        let land = Land::new(seed);
        let (top, _) = summit(&land);
        let at = top + Vec2::new(2600.0, 900.0);
        let eye = Vec3::new(at.x, relief::rough(land.seed, at) + 1.6, at.y);
        let sky = land.skyline(eye, 128, 2304.0);
        assert_eq!(sky, land.skyline(eye, 128, 2304.0), "seed {seed}");
        assert_eq!(sky.len(), 128, "seed {seed}");
        skyline_keeps_its_laws(&sky, seed);
        let differ = |a: usize, b: usize| sky.iter().any(|l| (l[0][a] - l[0][b]).abs() > 1e-3);
        assert!(
            differ(0, 1) && differ(1, 2) && differ(0, 2),
            "seed {seed}: the ranges are one line"
        );
        for [tops, snows] in &sky {
            for (top, snow) in tops.iter().zip(snows).take(3) {
                snowy += usize::from(snow < top);
                bare += usize::from(snow >= top);
            }
        }
        // A range is the land from its near edge to its far one (4.8, 9
        // and 14 km): asked from just inside a range's far edge, it and
        // those behind it are there and those before it are not (they
        // have no ridge and no snow); from just beyond it, it is not
        // there either. From further off than any hill is looked for
        // (14 km, and no distance at all) there is none.
        for (from, gone) in [
            (4_799.0, 0),
            (4_801.0, 1),
            (8_999.0, 1),
            (9_001.0, 2),
            (13_999.0, 2),
            (14_001.0, 3),
            (1e9, 3),
            (f32::INFINITY, 3),
        ] {
            let beyond = land.skyline(eye, 16, from);
            assert_eq!(beyond.len(), 16, "seed {seed}");
            skyline_keeps_its_laws(&beyond, seed);
            assert!(
                beyond
                    .iter()
                    .all(|[t, s]| (0..gone).all(|b| t[b] == NO_RIDGE && s[b] >= t[b])),
                "seed {seed}: a ridge nearer than {from} m"
            );
            assert!(
                beyond.iter().all(|[t, _]| (gone..3).all(|b| ridge(t[b]))),
                "seed {seed}: a range beyond {from} m is missing"
            );
        }
        // From over every crest (a flight, a summit's tower): each range
        // is there under the eye, lower the higher the eye, and from
        // twenty kilometres up steeper than one in one.
        for (up, under) in [(6_000.0, 0.0), (20_000.0, -1.0)] {
            let high = land.skyline(eye + Vec3::Y * up, 128, 2304.0);
            skyline_keeps_its_laws(&high, seed);
            for ([low, _], [high, _]) in sky.iter().zip(&high) {
                for (low, high) in low.iter().zip(high).take(3) {
                    assert!(
                        ridge(*high) && *high < under && high < low,
                        "seed {seed}: from {up} m up a ridge at {low} is at {high}"
                    );
                }
            }
        }
    }
    assert!(
        snowy > 0 && bare > 0,
        "{snowy} ranges with snow and {bare} without, round four mountains"
    );
}

/// A walk below the mountain starts where the mountain is seen: in the
/// worlds of 1-10 that have a summit within four tiles of their middle
/// (three of them at least), on dry gentle ground off any crag, 700 to
/// 1800 m from a summit 200 m and more over the broad land and well over
/// the eye, with none of the ground a walker stands on between their
/// eye and it (every 8 m of the first 400 m, river cuts, crags and works
/// with it, and every 24 m beyond); the same asked twice. A reach that
/// is no distance finds none and one past any world's is cut short
/// ([`VANTAGE_REACH`]): neither is searched without end.
#[test]
fn a_mountain_is_looked_at_from_dry_ground_below_it() {
    let mut found = 0;
    for seed in 1..=10u32 {
        let land = Land::new(seed);
        let Some((at, peak)) = land.vantage(4.0 * TILE) else {
            continue;
        };
        found += 1;
        assert_eq!(Some((at, peak)), land.vantage(4.0 * TILE), "seed {seed}");
        let top = Vec2::new(peak.x, peak.z);
        let far = at.distance(top);
        assert!((699.0..=1801.0).contains(&far), "seed {seed}: {far} m off");
        assert!(
            top.length() <= 4.0 * TILE,
            "seed {seed}: the summit at {top}"
        );
        let over = peak.y - relief::base(land.seed, top);
        assert!(
            over >= 199.0,
            "seed {seed}: a summit {over} m over the broad land"
        );
        assert!(
            land.water(at).is_none() && land.crag(at).is_none(),
            "seed {seed}: {at} is wet or a crag"
        );
        let h = land.height(at.x, at.y);
        let grade = Vec2::new(
            land.height(at.x + 2.0, at.y) - h,
            land.height(at.x, at.y + 2.0) - h,
        )
        .length()
            / 2.0;
        assert!(
            grade <= 0.6,
            "seed {seed}: the ground at {at} climbs at {grade}"
        );
        let eye = h + walk::EYE;
        assert!(
            peak.y >= eye + 150.0,
            "seed {seed}: the summit is {} m up",
            peak.y - eye
        );
        assert!(
            clear_foreground(at, eye, top, peak.y, 400.0, |x, z| land.height(x, z)),
            "seed {seed}: foreground triangle hides the summit"
        );
        let beyond = (0..).map(|k| 424.0 + k as f32 * 24.0);
        for d in beyond.take_while(|d| *d < far - 48.0) {
            let p = at.lerp(top, d / far);
            assert!(
                land.height(p.x, p.y) < eye + (peak.y - eye) * d / far,
                "seed {seed}: the ground {d} m on, at {p}, hides the summit"
            );
        }
    }
    assert!(found >= 3, "a mountain to look at in {found} worlds of ten");
    // A raised triangle strictly between the old 16 m and 32 m taps blocks the ray.
    let blocked = |x: f32, _z: f32| {
        if (22.0..=26.0).contains(&x) {
            25.0
        } else {
            0.0
        }
    };
    assert!(
        !clear_foreground(
            Vec2::ZERO,
            walk::EYE,
            Vec2::new(1000.0, 0.0),
            300.0,
            400.0,
            blocked
        ),
        "between-tap obstruction at 24 m must block the sightline"
    );
    assert!(
        clear_foreground(
            Vec2::ZERO,
            walk::EYE,
            Vec2::new(1000.0, 0.0),
            300.0,
            400.0,
            |_, _| 0.0
        ),
        "flat foreground must clear the sightline"
    );
    let land = Land::new(1);
    let none = [
        f32::NEG_INFINITY,
        f32::INFINITY,
        f32::NAN,
        0.0,
        -0.0,
        -100.0,
    ];
    for reach in none {
        assert_eq!(land.vantage(reach), None, "a reach of {reach}");
    }
    let furthest = land.vantage(VANTAGE_REACH);
    for reach in [1e20, f32::MAX] {
        assert_eq!(land.vantage(reach), furthest, "a reach of {reach}");
    }
}

/// The lots of a stretch of the world: every site that is one lot and
/// gets a building (not a settlement's round pad, nor a crossing, which
/// lies on its road by design, nor an orchard's or a vineyard's field).
fn lots(sites: &[Site]) -> impl Iterator<Item = &Site> {
    sites.iter().filter(|s| {
        !s.round
            && !matches!(
                s.place,
                Place::Bridge | Place::Ford | Place::Orchard | Place::Vineyard
            )
    })
}

/// Points over a lot, every 2 m at most, its edges too.
fn lot_points(s: &Site) -> Vec<Vec2> {
    let (o, x, z) = s.frame();
    let size = s.half * 2.0;
    let n = (size / 2.0).ceil().max(Vec2::ONE);
    let mut out = Vec::new();
    for b in 0..=n.y as i32 {
        for a in 0..=n.x as i32 {
            out.push(o + x * (size.x * a as f32 / n.x) + z * (size.y * b as f32 / n.y));
        }
    }
    out
}

/// The sites of the 3x3 tiles round the middle of the world, and every
/// road and lane that can reach them.
fn round_middle(land: &Land) -> (Vec<Site>, Vec<std::sync::Arc<Road>>) {
    round_tile(land, (0, 0))
}

/// The sites of the 3x3 tiles round the tile `mid`, and every road and
/// lane that can reach them.
fn round_tile(land: &Land, mid: Tile) -> (Vec<Site>, Vec<std::sync::Arc<Road>>) {
    let mut sites = Vec::new();
    let mut ways: Vec<std::sync::Arc<Road>> = Vec::new();
    for tj in -2..=2i32 {
        for ti in -2..=2i32 {
            let t = (mid.0 + ti, mid.1 + tj);
            ways.extend(land.local(t).lanes.iter().cloned());
            if ti.abs() <= 1 && tj.abs() <= 1 {
                sites.extend(land.sites(t));
                ways.extend(land.roads_about(t, 1));
            }
        }
    }
    let mut seen = HashSet::new();
    ways.retain(|r| seen.insert(r.key()));
    (sites, ways)
}

/// Every lot stands where it can: wholly on dry ground and off any crag
/// it was not put on; on no other lot (nor within a metre of one) and in
/// no settlement's pad; off every road and lane but its own (whose lane
/// starts at its middle), so no lane runs through a lot either. Across
/// tiles as within one. Of the lots of `sites`, against `ways`; what is wrong.
fn lots_wrong(land: &Land, sites: &[Site], ways: &[std::sync::Arc<Road>]) -> (usize, Vec<String>) {
    let seed = land.seed;
    let mut bad: Vec<String> = Vec::new();
    let name = |s: &Site| format!("{} at {:.0}", s.was.unwrap_or(s.place).name(), s.at);
    let lots: Vec<&Site> = lots(sites).collect();
    let points: Vec<Vec<Vec2>> = lots.iter().map(|s| lot_points(s)).collect();
    for (k, (s, here)) in lots.iter().zip(&points).enumerate() {
        if let Some(p) = here.iter().find(|p| land.water(**p).is_some()) {
            bad.push(format!("seed {seed}: the {} has water at {p:.0}", name(s)));
        }
        if land.crag(s.at).is_none()
            && let Some(p) = here.iter().find(|p| land.crag(**p).is_some())
        {
            bad.push(format!(
                "seed {seed}: the {} is on a crag at {p:.0}",
                name(s)
            ));
        }
        for (o, there) in lots.iter().zip(&points).skip(k + 1) {
            if o.at.distance(s.at) > s.radius() + o.radius() + 2.0 {
                continue;
            }
            let meets = there.iter().any(|p| s.outside(*p) < 1.0)
                || here.iter().any(|p| o.outside(*p) < 1.0);
            if meets {
                bad.push(format!(
                    "seed {seed}: the {} and the {} meet",
                    name(s),
                    name(o)
                ));
            }
        }
        for pad in sites.iter().filter(|o| o.round) {
            if here.iter().any(|p| pad.outside(*p) <= 0.0) {
                bad.push(format!(
                    "seed {seed}: the {} is in the {}'s pad",
                    name(s),
                    name(pad)
                ));
            }
        }
        for road in ways {
            if road.lane && road.pts.first().is_some_and(|p| p.distance(s.at) < 1.0) {
                continue;
            }
            let on = road
                .pts
                .iter()
                .zip(road.pts.iter().skip(1))
                .filter(|(a, _)| a.distance(s.at) < s.radius() + 20.0)
                .find_map(|(a, b)| {
                    let n = (a.distance(*b).ceil() as usize).max(1);
                    (0..=n)
                        .map(|m| a.lerp(*b, m as f32 / n as f32))
                        .find(|p| s.outside(*p) < road.half)
                });
            if let Some(p) = on {
                bad.push(format!(
                    "seed {seed}: a {} runs over the {} at {p:.0}",
                    if road.lane { "lane" } else { "road" },
                    name(s)
                ));
            }
        }
    }
    println!(
        "seed {seed}: {} lots looked at, {} wrong",
        lots.len(),
        bad.len()
    );
    (lots.len(), bad)
}

/// The spacing rules hold across tiles as within one: a hermitage is
/// 700 m and more from any settlement, monastery or castle; a monastery
/// 400 m and more from any settlement and any other monastery; no
/// village or hamlet is within 450 m of any town's edge. Of `sites`; what
/// is wrong.
fn spacing_wrong(land: &Land, sites: &[Site]) -> (usize, Vec<String>) {
    let seed = land.seed;
    let mut bad: Vec<String> = Vec::new();
    let mut looked = 0;
    let towns: Vec<Site> = (-3..=3)
        .flat_map(|j| (-3..=3).map(move |i| (i, j)))
        .filter_map(|t| land.town(t))
        .collect();
    let was = |s: &Site| s.was.unwrap_or(s.place);
    for s in sites {
        let others = sites.iter().filter(|o| o.at.distance(s.at) > 1.0);
        let (least, near): (f32, Vec<&Site>) = match was(s) {
            Place::Hermitage => (
                700.0,
                others
                    .filter(|o| {
                        o.place.settled() || matches!(was(o), Place::Monastery | Place::Castle)
                    })
                    .collect(),
            ),
            Place::Monastery => (
                400.0,
                others
                    .filter(|o| o.place.settled() || was(o) == Place::Monastery)
                    .collect(),
            ),
            Place::Village | Place::Hamlet => (450.0, towns.iter().collect()),
            _ => continue,
        };
        looked += 1;
        for o in near {
            let d = o.outside(s.at);
            if d < least {
                bad.push(format!(
                    "seed {seed}: a {} at {:.0} is {d:.0} m from a {} at {:.0}",
                    was(s).name(),
                    s.at,
                    was(o).name(),
                    o.at
                ));
            }
        }
    }
    println!("seed {seed}: {looked} places held to a spacing looked at");
    (looked, bad)
}

/// World `seed` keeps the rules of placement round its middle: over its
/// 3x3 tiles there, the numbered rules ([`rules`]), every lot dry, apart
/// and off the roads ([`lots_wrong`]) and the spacing rules across tiles
/// ([`spacing_wrong`]). What is wrong; and to `looked` are added the lots
/// the one looked at and the places the other held to a spacing, each
/// counted by its own loop over its own sites.
fn keeps_the_rules(seed: u32, c: &mut Counts, looked: &mut [usize; 2]) -> Vec<String> {
    let land = Land::new(seed);
    count(&land, -1..=1, c);
    let (sites, ways) = round_middle(&land);
    let (lots, mut bad) = lots_wrong(&land, &sites, &ways);
    let (spaced, apart) = spacing_wrong(&land, &sites);
    bad.extend(apart);
    looked[0] += lots;
    looked[1] += spaced;
    bad
}

/// [`keeps_the_rules`] of world `seed` alone, with what holds of every
/// town, road, lane and site of it.
fn the_rules_hold_in(seed: u32) {
    let mut c = Counts::default();
    let mut looked = [0; 2];
    let bad = keeps_the_rules(seed, &mut c, &mut looked);
    assert!(
        looked[0] >= 50 && looked[1] >= 20,
        "seed {seed}: only {} lots and {} places held to a spacing looked at",
        looked[0],
        looked[1]
    );
    // (Something of each was counted: nothing holds of no road.)
    assert!(
        c.tiles == 9 && !c.road_len.is_empty() && !c.lane_len.is_empty() && c.access.len() >= 20,
        "seed {seed}: {} tiles, {} roads, {} lanes, {} sites",
        c.tiles,
        c.road_len.len(),
        c.lane_len.len(),
        c.access.len()
    );
    rules(&c, false);
    assert!(bad.is_empty(), "{} wrong: {bad:#?}", bad.len());
}

#[test]
fn the_rules_of_placement_hold_in_world_1() {
    the_rules_hold_in(1);
}

#[test]
fn the_rules_of_placement_hold_in_world_2() {
    the_rules_hold_in(2);
}

/// The rules of placement hold below a mountain as they do in the heart
/// of a world: over the 3x3 tiles round the place a mountain is looked
/// at from, in the first two worlds of 1-10 that have one, the numbered
/// rules ([`rules`]: roads and lanes within their grades, the ground
/// gentle or a cliff, every site reached), every lot dry, apart and off
/// the roads, and the spacing rules. The mountain is in what was looked
/// at: ground 100 m and more over the broad land. And no road or lane
/// that is laid there goes where the mountains stand 40 m and more over
/// the broad land (`roads::CLIMB`): not at its ends, nor at any point
/// along it (but up a crag's stair, which is the crag's), and ways are
/// laid (ten and more, lanes among them).
#[test]
fn the_rules_of_placement_hold_below_a_mountain() {
    let mut looked = 0;
    for seed in 1..=10u32 {
        let land = Land::new(seed);
        let Some((at, _)) = land.vantage(4.0 * TILE) else {
            continue;
        };
        let mid = tile_of(at);
        let mut c = Counts::default();
        count_round(&land, mid, -1..=1, &mut c);
        let high = (0..36 * 36)
            .map(|k| {
                tile_min((mid.0 - 1, mid.1 - 1))
                    + Vec2::new((k % 36) as f32, (k / 36) as f32) * 256.0
            })
            .filter(|p| relief::mountains(land.seed, *p, relief::base(land.seed, *p)) >= 100.0)
            .count();
        assert!(
            high >= 20,
            "seed {seed}: {high} of 1296 points on a mountain"
        );
        println!(
            "seed {seed}, round tile {mid:?}: {high} of 1296 points on a mountain; faces {:?}; {} roads (steepest {:.3}, ground {:.3}), {} lanes (steepest {:.3}); places {}",
            c.faces,
            c.road_len.len(),
            stat(&c.road_grade).2,
            stat(&c.road_ground).2,
            c.lane_len.len(),
            stat(&c.lane_grade).2,
            c.places.values().sum::<usize>(),
        );
        rules(&c, false);
        let (sites, ways) = round_tile(&land, mid);
        let (_, mut bad) = lots_wrong(&land, &sites, &ways);
        bad.extend(spacing_wrong(&land, &sites).1);
        assert!(bad.is_empty(), "seed {seed}: {} wrong: {bad:#?}", bad.len());
        assert!(
            ways.len() >= 10 && ways.iter().any(|r| r.lane) && ways.iter().any(|r| !r.lane),
            "seed {seed}: {} ways below the mountain",
            ways.len()
        );
        for way in &ways {
            let laid_pts = way.pts.get(way.stairs..).unwrap_or(&[]);
            for p in laid_pts {
                let over = relief::mountains(land.seed, *p, relief::base(land.seed, *p));
                assert!(
                    over < roads::CLIMB,
                    "seed {seed}: a {} at {p}, where the mountain stands {over} m over the broad land",
                    if way.lane { "lane" } else { "road" }
                );
            }
            for seg in laid_pts.windows(2) {
                if let [a, b] = seg {
                    assert!(
                        !roads::segment_barred(&land, *a, *b),
                        "seed {seed}: a {} segment {a}->{b} crosses barred mountain ground",
                        if way.lane { "lane" } else { "road" }
                    );
                }
            }
        }
        looked += 1;
        if looked == 2 {
            break;
        }
    }
    assert_eq!(looked, 2, "worlds with a mountain to look at");
    // A segment with both endpoints below CLIMB whose midpoint crosses above CLIMB is rejected.
    let ridge = |p: Vec2| 42.0 - (p.x - 4.0).abs() * 1.2;
    assert!(ridge(Vec2::new(0.0, 0.0)) < roads::CLIMB);
    assert!(ridge(Vec2::new(8.0, 0.0)) < roads::CLIMB);
    assert!(
        roads::segment_crosses(
            Vec2::new(0.0, 0.0),
            Vec2::new(8.0, 0.0),
            1.6,
            roads::CLIMB,
            &ridge
        ),
        "segment crossing a ridge strictly between vertices must be barred"
    );
    let low_ridge = |p: Vec2| 38.0 - (p.x - 4.0).abs() * 1.2;
    assert!(
        !roads::segment_crosses(
            Vec2::new(0.0, 0.0),
            Vec2::new(8.0, 0.0),
            1.6,
            roads::CLIMB,
            &low_ridge
        ),
        "segment staying strictly below CLIMB must pass"
    );
}

/// A tile of `land` with a coast in it: the nearest the middle of the
/// world, of those within six tiles of it, in which a lattice of points
/// has both sea and dry land well over it.
fn coastal_tile(land: &Land) -> Option<Tile> {
    let coastal = |t: &Tile| {
        let (mut sea, mut dry) = (0, 0);
        for j in 0..6 {
            for i in 0..6 {
                let p = tile_min(*t) + (Vec2::new(i as f32, j as f32) + 0.5) * (TILE / 6.0);
                let (h, level, wet) = land.ground0(p);
                sea += usize::from(level > h && wet.level < level);
                dry += usize::from(level <= h && h > 3.0);
            }
        }
        sea >= 4 && dry >= 12
    };
    (-6..=6)
        .flat_map(|j| (-6..=6).map(move |i| (i, j)))
        .filter(coastal)
        .min_by_key(|t: &Tile| t.0 * t.0 + t.1 * t.1)
}

/// The landmarks stand in the worlds, each where its rule puts it: over
/// the middles of three worlds and the nearest stretch of coast to each
/// (the sea is met every 10-30 km: seldom at a world's middle) every one
/// of the four is found, and each of them is one level lot its kind is built on, with a lane of its own
/// from its middle; a lighthouse on the coast, the sea on several sides, a
/// stone circle on a height, an aqueduct on ground near a river or a
/// lake, a catacomb out of every settlement. None of them breaks a rule
/// of the lots ([`lots_wrong`]): each is dry, apart from every other lot
/// and off every road and lane but its own.
#[test]
fn the_landmarks_stand_where_their_rules_put_them() {
    let landmarks = [
        Place::Lighthouse,
        Place::Aqueduct,
        Place::StoneCircle,
        Place::Catacomb,
    ];
    let mut found: HashMap<Place, usize> = HashMap::new();
    let stretches = (1..=3u32).flat_map(|seed| [(seed, false), (seed, true)]);
    for (seed, coast) in stretches {
        let land = Land::new(seed);
        let mid = if coast {
            coastal_tile(&land)
        } else {
            Some((0, 0))
        };
        let Some(mid) = mid else {
            continue;
        };
        let (sites, ways) = round_tile(&land, mid);
        for s in sites.iter().filter(|s| landmarks.contains(&s.place)) {
            *found.entry(s.place).or_default() += 1;
            let name = format!("seed {seed}: the {} at {:.0}", s.place.name(), s.at);
            let need = s.kind().map(|k| k.need());
            let size = s.half * 2.0;
            assert!(
                need.is_some_and(|n| size.cmpge(n.min).all() && size.cmple(n.max + 6.0).all()),
                "{name}: a lot of {size}"
            );
            assert!(
                !s.round && s.padded() && s.tilt == Vec2::ZERO && s.was.is_none(),
                "{name}: {s:?}"
            );
            let lane = ways
                .iter()
                .any(|r| r.lane && r.pts.first().is_some_and(|p| p.distance(s.at) < 1.0));
            assert!(lane, "{name}: no lane leads to it");
            let rise = prominence(&land, s.at, 150.0);
            let settled = sites
                .iter()
                .filter(|o| o.place.settled())
                .map(|o| o.outside(s.at))
                .fold(f32::INFINITY, f32::min);
            assert!(settled >= 100.0, "{name}: {settled} m from a settlement");
            match s.place {
                Place::Lighthouse => {
                    let sea = settle::sea_round(&land, s.at);
                    assert!(
                        settle::by_sea(&land, s.at) && sea >= 4 && rise >= 0.0,
                        "{name}: {rise} m up, sea at {sea} of 24 points round it"
                    );
                }
                Place::StoneCircle => assert!(rise >= 5.0, "{name}: {rise} m up"),
                Place::Aqueduct => {
                    let edge = land.ground0(s.at).2.edge;
                    assert!(edge <= 150.0, "{name}: {edge} m from water");
                }
                _ => {}
            }
        }
        let (_, bad) = lots_wrong(&land, &sites, &ways);
        let bad: Vec<String> = bad
            .into_iter()
            .filter(|b| landmarks.iter().any(|p| b.contains(p.name())))
            .collect();
        assert!(bad.is_empty(), "{} wrong: {bad:#?}", bad.len());
    }
    println!("landmarks in three worlds, their middles and a coast of each: {found:?}");
    for place in landmarks {
        assert!(
            found.get(&place).is_some_and(|n| *n > 0),
            "no {} in three worlds: {found:?}",
            place.name()
        );
    }
}

/// A landmark takes no ground from anything else, in its own tile or
/// across a tile's edge. Two tiles, a farm placed in one and a landmark
/// in the other, on the same ground or the landmark's lane over the
/// farm's lot: the farm is kept and the landmark is not, whichever of the
/// two tiles comes first in the order. Two landmarks on the same ground:
/// the one in the tile that comes first is kept, the other not (one
/// order, so never both, never neither).
#[test]
fn a_landmark_displaces_nothing_in_its_tile_or_the_next() {
    use std::sync::Arc;
    let lot = |place: Place, at: Vec2| Site {
        place,
        at,
        level: 0.0,
        tilt: Vec2::ZERO,
        half: Vec2::splat(10.0),
        front: Vec2::NEG_Y,
        round: false,
        slack: 0.3,
        skirt: 0.5,
        was: None,
        seed: 0,
    };
    let lane = |pts: Vec<Vec2>| {
        Arc::new(Road {
            level: vec![0.0; pts.len()],
            pts,
            half: 1.5,
            lane: true,
            crossings: Vec::new(),
            stairs: 0,
            sites: Vec::new(),
        })
    };
    let placing = |site: Site, lane: Option<Arc<Road>>| {
        Arc::new(vec![Group {
            sites: vec![site],
            lane,
            joined: None,
        }])
    };
    // (The tiles' edge is at x = 0: one placing on either side of it.)
    let farm = placing(lot(Place::Farm, Vec2::new(8.0, 0.0)), None);
    let on_it = lot(Place::Catacomb, Vec2::new(-8.0, 0.0));
    let aside = lot(Place::Aqueduct, Vec2::new(-80.0, 0.0));
    let over = lane(vec![aside.at, Vec2::new(8.0, 0.0), Vec2::new(80.0, 0.0)]);
    let ranks = [(1u64, (0, 0)), (2u64, (1, 0))];
    for (mine, theirs) in [(0, 1), (1, 0)] {
        let rank = |n: usize| ranks.get(n).copied().unwrap_or_default();
        for landmark in [placing(on_it, None), placing(aside, Some(over.clone()))] {
            let round = [(rank(mine), farm.clone()), (rank(theirs), landmark.clone())];
            let what = format!("the farm's tile {mine}, the landmark's {theirs}");
            assert_eq!(
                settle::keeps(&farm, rank(mine), &round, |_| false),
                [true],
                "{what}: the farm"
            );
            assert_eq!(
                settle::keeps(&landmark, rank(theirs), &round, |_| false),
                [false],
                "{what}: the landmark"
            );
        }
        let other = placing(lot(Place::StoneCircle, Vec2::new(8.0, 0.0)), None);
        let first = placing(on_it, None);
        let round = [(rank(mine), first.clone()), (rank(theirs), other.clone())];
        assert_eq!(
            settle::keeps(&first, rank(mine), &round, |_| false),
            [mine < theirs]
        );
        assert_eq!(
            settle::keeps(&other, rank(theirs), &round, |_| false),
            [theirs < mine]
        );
    }
}

/// A full store forgets the thing it kept first, not everything: asked
/// for one thing more than it holds, then for all the others again, it
/// works out only the new one. Found in W2: it cleared itself whole when
/// full, so every question after the one that filled it was worked out
/// again at once (a hitch as the walker crosses into new tiles).
#[test]
fn a_full_store_forgets_its_oldest_not_everything() {
    let made = std::sync::atomic::AtomicUsize::new(0);
    let kept: Kept<u32, u32> = Kept::new(8);
    let ask = |k: u32| {
        *kept.get(k, || {
            made.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            k * 3
        })
    };
    for k in 0..8 {
        assert_eq!(ask(k), k * 3);
    }
    assert_eq!(ask(8), 24);
    for k in 1..=8 {
        assert_eq!(ask(k), k * 3);
    }
    let made = made.load(std::sync::atomic::Ordering::Relaxed);
    assert_eq!(made, 9, "worked out {made} times for 9 things");
}
