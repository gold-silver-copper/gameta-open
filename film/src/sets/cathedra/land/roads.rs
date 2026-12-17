//! Roads: the cheapest way over the land between two places, then
//! smoothed and given a level along it that never climbs faster than
//! its grade. A way's cost rises with the square of its grade, water is
//! dear to cross (so it is crossed seldom and square-on), lakes, the sea
//! and crags are not crossed at all. So roads keep to valleys and gentle
//! ground and meet rivers where a ford or a bridge would be.

use super::hydro::BRIDGE;
use super::{Land, Site, Tile, settle, tile_of};
use glam::Vec2;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};
use std::sync::Arc;

/// The lattice ways are found on.
const GRID: f32 = 32.0;
/// Metres between a finished road's points.
pub const SPAN: f32 = 8.0;
/// The steepest a town road climbs, and a lane.
pub const GRADE: f32 = 0.10;
pub const LANE_GRADE: f32 = 0.14;
/// How far a lane may go to find a road.
const LANE_REACH: f32 = 1300.0;

/// Where a road meets water: its points `from..=to` are over it.
#[derive(Clone, Copy, Debug)]
pub struct Crossing {
    pub from: usize,
    pub to: usize,
    /// The water's level.
    pub level: f32,
    pub flow: f32,
    /// A bridge (else a ford: the road goes through the water).
    pub bridge: bool,
}

/// A road or a lane: points [`SPAN`] apart with the road's level at each.
#[derive(Clone, Debug)]
pub struct Road {
    pub pts: Vec<Vec2>,
    pub level: Vec<f32>,
    /// Half its width.
    pub half: f32,
    pub lane: bool,
    pub crossings: Vec<Crossing>,
    /// Its first so many points are a stair (a crag's ramp, steeper than a lane's grade).
    pub stairs: usize,
    /// What stands along it: villages, farms, bridges, fords, a shrine at its summit.
    pub sites: Vec<Site>,
}

impl Road {
    #[cfg(test)]
    pub fn length(&self) -> f32 {
        self.spans().sum()
    }

    /// The distance from each point to the next.
    pub fn spans(&self) -> impl Iterator<Item = f32> + '_ {
        self.pts
            .iter()
            .zip(self.pts.iter().skip(1))
            .map(|(a, b)| a.distance(*b))
    }

    /// Its stretches: both ends with their levels.
    pub fn stretches(&self) -> impl Iterator<Item = ((Vec2, f32), (Vec2, f32))> + '_ {
        let ends = || self.pts.iter().copied().zip(self.level.iter().copied());
        ends().zip(ends().skip(1))
    }

    /// A fixed order for roads, whichever tile lists them.
    pub fn key(&self) -> [u32; 4] {
        let bits = |p: Option<&Vec2>| p.map_or([0, 0], |p| [p.x.to_bits(), p.y.to_bits()]);
        let (a, b) = (bits(self.pts.first()), bits(self.pts.last()));
        [a[0], a[1], b[0], b[1]]
    }
}

/// How far `p` is from the stretch `a`-`b`, and the level there.
pub fn near_stretch(p: Vec2, a: (Vec2, f32), b: (Vec2, f32)) -> (f32, f32) {
    let ab = b.0 - a.0;
    let t = if ab.length_squared() > 1e-6 {
        ((p - a.0).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.distance(a.0 + ab * t), a.1 + (b.1 - a.1) * t)
}

/// What a way would walk on at a lattice point.
#[derive(Clone, Copy)]
enum Foot {
    Dry(f32),
    /// A river: its level and flow.
    River(f32, f32),
    No,
}

fn foot(land: &Land, p: Vec2) -> Foot {
    let waters = land.waters(tile_of(p));
    if waters.crag(p).is_some() {
        return Foot::No;
    }
    let (h, level, wet) = waters.ground0(p);
    if level <= h {
        Foot::Dry(h)
    } else if wet.level >= level && !wet.lake {
        Foot::River(level, wet.flow)
    } else {
        Foot::No
    }
}

type At = (i32, i32);

fn place(at: At) -> Vec2 {
    Vec2::new(at.0 as f32, at.1 as f32) * GRID
}

fn lattice(p: Vec2) -> At {
    let q = (p / GRID).round();
    (q.x as i32, q.y as i32)
}

/// The cheapest way on the lattice from `from` to any of `goals`, inside
/// the box `lo..=hi`. `aim` (the one goal's place) hurries the search.
fn way(
    land: &Land,
    from: At,
    goals: &HashSet<At>,
    aim: Option<Vec2>,
    lo: At,
    hi: At,
    avoid: &dyn Fn(Vec2) -> bool,
) -> Option<Vec<At>> {
    let w = (hi.0 - lo.0 + 1).max(1) as usize;
    let h = (hi.1 - lo.1 + 1).max(1) as usize;
    let index = |at: At| {
        (at.0 >= lo.0 && at.0 <= hi.0 && at.1 >= lo.1 && at.1 <= hi.1)
            .then(|| (at.1 - lo.1) as usize * w + (at.0 - lo.0) as usize)
    };
    let back = |k: usize| (lo.0 + (k % w) as i32, lo.1 + (k / w) as i32);
    let mut best = vec![f32::INFINITY; w * h];
    let mut came = vec![u32::MAX; w * h];
    let mut done = vec![false; w * h];
    let mut feet: Vec<Option<Foot>> = vec![None; w * h];
    let mut foot_at = |k: usize, at: At| -> Foot {
        match feet.get(k).copied().flatten() {
            Some(f) => f,
            None => {
                let f = if avoid(place(at)) {
                    Foot::No
                } else {
                    foot(land, place(at))
                };
                if let Some(slot) = feet.get_mut(k) {
                    *slot = Some(f);
                }
                f
            }
        }
    };
    let stand = |f: Foot| match f {
        Foot::Dry(h) => Some(h),
        Foot::River(level, _) => Some(level + 0.5),
        Foot::No => None,
    };
    let start = index(from)?;
    // Wherever the way starts is ground, whatever it is.
    let start_h = land.ground0(place(from)).0;
    if let Some(b) = best.get_mut(start) {
        *b = 0.0;
    }
    let mut heap = BinaryHeap::new();
    heap.push(Reverse((0u64, start)));
    while let Some(Reverse((_, k))) = heap.pop() {
        if done.get(k).copied().unwrap_or(true) {
            continue;
        }
        if let Some(d) = done.get_mut(k) {
            *d = true;
        }
        let at = back(k);
        if goals.contains(&at) {
            let mut path = vec![at];
            let mut k = k;
            while let Some(&prev) = came.get(k).filter(|&&p| p != u32::MAX) {
                k = prev as usize;
                path.push(back(k));
            }
            path.reverse();
            return Some(path);
        }
        let here = best.get(k).copied().unwrap_or(f32::INFINITY);
        let here_h = if k == start {
            start_h
        } else {
            stand(foot_at(k, at)).unwrap_or(start_h)
        };
        for (di, dj) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            let to = (at.0 + di, at.1 + dj);
            let Some(n) = index(to) else { continue };
            if done.get(n).copied().unwrap_or(true) {
                continue;
            }
            let f = foot_at(n, to);
            let Some(to_h) = stand(f) else { continue };
            let run = GRID
                * if di != 0 && dj != 0 {
                    std::f32::consts::SQRT_2
                } else {
                    1.0
                };
            let grade = (to_h - here_h).abs() / run;
            let mut cost = run * (1.0 + (grade / 0.06).powi(2).min(40.0));
            if let Foot::River(_, flow) = f {
                cost += 150.0 + 25.0 * flow;
            }
            let new = here + cost;
            if new < best.get(n).copied().unwrap_or(0.0) {
                if let Some(b) = best.get_mut(n) {
                    *b = new;
                }
                if let Some(c) = came.get_mut(n) {
                    *c = k as u32;
                }
                let guess = aim.map_or(0.0, |a| a.distance(place(to)));
                heap.push(Reverse((((new + guess) * 16.0) as u64, n)));
            }
        }
    }
    None
}

/// Corners cut twice, then points [`SPAN`] apart; the ends stay.
fn smooth(pts: &[Vec2]) -> Vec<Vec2> {
    let mut pts = pts.to_vec();
    for _ in 0..2 {
        let mut cut = Vec::with_capacity(pts.len() * 2);
        cut.extend(pts.first());
        for (a, b) in pts.iter().zip(pts.iter().skip(1)) {
            cut.push(a.lerp(*b, 0.25));
            cut.push(a.lerp(*b, 0.75));
        }
        cut.extend(pts.last());
        pts = cut;
    }
    let Some(&first) = pts.first() else {
        return pts;
    };
    let total: f32 = pts
        .iter()
        .zip(pts.iter().skip(1))
        .map(|(a, b)| a.distance(*b))
        .sum();
    let n = (total / SPAN).round().max(1.0) as usize;
    let each = total / n as f32;
    let mut out = vec![first];
    let (mut want, mut gone) = (each, 0.0);
    for (a, b) in pts.iter().zip(pts.iter().skip(1)) {
        let d = a.distance(*b);
        while out.len() < n && want <= gone + d && d > 0.0 {
            out.push(a.lerp(*b, (want - gone) / d));
            want += each;
        }
        gone += d;
    }
    out.extend(pts.last());
    out
}

/// `g` brought down so that it never climbs or falls faster than `grade`.
fn lower(g: &[f32], spans: &[f32], grade: f32) -> Vec<f32> {
    let mut out = g.to_vec();
    let mut run = f32::INFINITY;
    for (v, d) in out.iter_mut().zip(std::iter::once(&0.0).chain(spans)) {
        run = v.min(run + grade * d);
        *v = run;
    }
    let mut run = f32::INFINITY;
    for (v, d) in out
        .iter_mut()
        .rev()
        .zip(std::iter::once(&0.0).chain(spans.iter().rev()))
    {
        run = v.min(run + grade * d);
        *v = run;
    }
    out
}

/// `g` brought up likewise.
fn upper(g: &[f32], spans: &[f32], grade: f32) -> Vec<f32> {
    let neg: Vec<f32> = g.iter().map(|v| -v).collect();
    lower(&neg, spans, grade).into_iter().map(|v| -v).collect()
}

/// A level for each point of a way: half way between the ground cut
/// down and the ground filled up to the grade, and over water at the
/// height of a bridge's deck (a ford's stones).
fn profile(land: &Land, pts: &[Vec2], grade: f32) -> (Vec<f32>, Vec<Crossing>, Vec<f32>) {
    let spans: Vec<f32> = pts
        .iter()
        .zip(pts.iter().skip(1))
        .map(|(a, b)| a.distance(*b))
        .collect();
    let mut ground = Vec::with_capacity(pts.len());
    let mut over = Vec::with_capacity(pts.len());
    // The highest each point may be for the banks of the water near it.
    let mut bank = Vec::with_capacity(pts.len());
    let mut crossings: Vec<Crossing> = Vec::new();
    let mut open = false;
    for (&p, i) in pts.iter().zip(0usize..) {
        let (h, level, wet) = land.ground0(p);
        bank.push(if level <= h {
            wet.bank()
        } else {
            f32::INFINITY
        });
        if level <= h {
            ground.push(h);
            over.push(f32::NEG_INFINITY);
            open = false;
            continue;
        }
        let river = wet.level >= level && !wet.lake;
        let (flow, bridge) = if river {
            (wet.flow, wet.flow >= BRIDGE)
        } else {
            (0.0, true)
        };
        match crossings.last_mut().filter(|_| open) {
            Some(c) => {
                c.to = i;
                c.level = c.level.max(level);
                c.flow = c.flow.max(flow);
                c.bridge |= bridge;
            }
            None => crossings.push(Crossing {
                from: i,
                to: i,
                level,
                flow,
                bridge,
            }),
        }
        open = true;
        ground.push(level);
        over.push(level);
    }
    // A bridge's deck is a metre over the water and lands a point beyond
    // each bank; a ford is just above it.
    let last = pts.len().saturating_sub(1);
    for c in &mut crossings {
        let clear = if c.bridge { 1.0 } else { 0.1 };
        if c.bridge {
            c.from = c.from.saturating_sub(1);
            c.to = (c.to + 1).min(last);
        }
        for (g, o) in ground
            .iter_mut()
            .zip(over.iter_mut())
            .skip(c.from)
            .take(c.to - c.from + 1)
        {
            *g = g.max(c.level + clear);
            *o = c.level + clear;
        }
        for b in bank.iter_mut().skip(c.from).take(c.to - c.from + 1) {
            *b = f32::INFINITY;
        }
        // The deck lands one point further on, where the road is on
        // the bank's own ground again.
        if c.bridge {
            c.from = c.from.saturating_sub(1);
            c.to = (c.to + 1).min(last);
        }
    }
    let (cut, fill) = (lower(&ground, &spans, grade), upper(&ground, &spans, grade));
    let deck = upper(&over, &spans, grade);
    let mut level: Vec<f32> = cut.iter().zip(&fill).map(|(a, b)| (a + b) * 0.5).collect();
    for _ in 0..2 {
        let was = level.clone();
        let around = was.iter().zip(was.iter().skip(1)).zip(was.iter().skip(2));
        for (v, ((a, b), c)) in level.iter_mut().skip(1).zip(around) {
            *v = (a + 2.0 * b + c) * 0.25;
        }
    }
    // Smoothing by the count of points can steepen a bend's short spans: limit once more.
    let (cut, fill) = (lower(&level, &spans, grade), upper(&level, &spans, grade));
    let mut level: Vec<f32> = cut.iter().zip(&fill).map(|(a, b)| (a + b) * 0.5).collect();
    for (v, d) in level.iter_mut().zip(&deck) {
        *v = v.max(*d);
    }
    (level, crossings, bank)
}

/// `level` kept under `bank` and still within the grade.
fn under(level: &[f32], bank: &[f32], spans: &[f32], grade: f32) -> Vec<f32> {
    let held: Vec<f32> = level.iter().zip(bank).map(|(l, b)| l.min(*b)).collect();
    lower(&held, spans, grade)
}

/// Holds the level at one end of a way to `value` for its first `flat`
/// metres (where ways meet they are all at one level), and beyond
/// that within the grade.
fn pin(level: &mut [f32], spans: &[f32], last: bool, value: f32, grade: f32, flat: f32) {
    let mut run = 0.0;
    let hold = |v: &mut f32, run: f32| {
        let may = grade * (run - flat).max(0.0);
        *v = v.clamp(value - may, value + may);
    };
    if last {
        for (v, d) in level
            .iter_mut()
            .rev()
            .zip(std::iter::once(&0.0).chain(spans.iter().rev()))
        {
            run += d;
            hold(v, run);
        }
    } else {
        for (v, d) in level.iter_mut().zip(std::iter::once(&0.0).chain(spans)) {
            run += d;
            hold(v, run);
        }
    }
}

/// The road between the towns of tiles `ta` and `tb`: there is one when
/// both have a town, the tiles touch, and no third town lies between
/// (nearer to both than they are to each other).
pub fn between(land: &Land, ta: Tile, tb: Tile) -> Option<Arc<Road>> {
    if ta == tb || (ta.0 - tb.0).abs() > 1 || (ta.1 - tb.1).abs() > 1 {
        return None;
    }
    let (a, b) = (land.town(ta)?, land.town(tb)?);
    let far = a.at.distance(b.at);
    for j in ta.1.min(tb.1) - 1..=ta.1.max(tb.1) + 1 {
        for i in ta.0.min(tb.0) - 1..=ta.0.max(tb.0) + 1 {
            if (i, j) != ta
                && (i, j) != tb
                && let Some(c) = land.town((i, j))
                && c.at.distance(a.at).max(c.at.distance(b.at)) < far
            {
                return None;
            }
        }
    }
    let (lo, hi) = (
        lattice(a.at.min(b.at) - Vec2::splat(600.0)),
        lattice(a.at.max(b.at) + Vec2::splat(600.0)),
    );
    let goals = HashSet::from([lattice(b.at)]);
    let path = way(land, lattice(a.at), &goals, Some(b.at), lo, hi, &|_| false)?;
    let mut pts = vec![a.at];
    let inner = path.len().saturating_sub(2);
    pts.extend(path.iter().skip(1).take(inner).map(|&at| place(at)));
    pts.push(b.at);
    let pts = smooth(&pts);
    let (mut level, crossings, bank) = profile(land, &pts, GRADE);
    let spans: Vec<f32> = pts
        .iter()
        .zip(pts.iter().skip(1))
        .map(|(a, b)| a.distance(*b))
        .collect();
    pin(&mut level, &spans, false, a.level, GRADE, 24.0);
    pin(&mut level, &spans, true, b.level, GRADE, 24.0);
    let level = under(&level, &bank, &spans, GRADE);
    let mut road = Road {
        pts,
        level,
        half: 3.0,
        lane: false,
        crossings,
        stairs: 0,
        sites: Vec::new(),
    };
    road.sites = settle::along(land, &road, &a, &b);
    Some(Arc::new(road))
}

/// A lane from `from` to the nearest road, lane or town centre it can
/// reach, round the ground `avoid` says to keep off: it ends on that
/// road, at the road's level.
pub fn lane<'a>(
    land: &Land,
    from: Vec2,
    targets: impl Iterator<Item = &'a Road> + Clone,
    avoid: &dyn Fn(Vec2) -> bool,
) -> Option<Road> {
    let (lo, hi) = (
        lattice(from - Vec2::splat(LANE_REACH)),
        lattice(from + Vec2::splat(LANE_REACH)),
    );
    let inside = |at: At| at.0 >= lo.0 && at.0 <= hi.0 && at.1 >= lo.1 && at.1 <= hi.1;
    let goals: HashSet<At> = targets
        .clone()
        .flat_map(|r| r.pts.iter().map(|&p| lattice(p)))
        .filter(|&at| inside(at))
        .collect();
    if goals.is_empty() {
        return None;
    }
    let path = way(land, lattice(from), &goals, None, lo, hi, avoid)?;
    let end = place(*path.last()?);
    // The lane ends on the road itself: its nearest point.
    let (_, join, join_level) = targets
        .flat_map(|r| r.pts.iter().copied().zip(r.level.iter().copied()))
        .map(|(p, l)| (p.distance_squared(end), p, l))
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    let mut pts = vec![from];
    let inner = path.len().saturating_sub(2);
    pts.extend(path.iter().skip(1).take(inner).map(|&at| place(at)));
    if join.distance(from) < 1.0 {
        return None;
    }
    pts.push(join);
    let pts = smooth(&pts);
    let (mut level, crossings, bank) = profile(land, &pts, LANE_GRADE);
    let spans: Vec<f32> = pts
        .iter()
        .zip(pts.iter().skip(1))
        .map(|(a, b)| a.distance(*b))
        .collect();
    // It leaves its site on the site's own ground (the site is not
    // raised on a mound or sunk in a pit to suit its lane).
    pin(
        &mut level,
        &spans,
        false,
        land.ground0(from).0,
        LANE_GRADE,
        6.0,
    );
    pin(&mut level, &spans, true, join_level, LANE_GRADE, 8.0);
    let level = under(&level, &bank, &spans, LANE_GRADE);
    Some(Road {
        pts,
        level,
        half: 1.5,
        lane: true,
        crossings,
        stairs: 0,
        sites: Vec::new(),
    })
}
