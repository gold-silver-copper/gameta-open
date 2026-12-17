//! Roads: the cheapest way over the land between two places, then
//! smoothed and given a level along it that never climbs faster than
//! its grade. A way's cost rises with the square of its grade, water is
//! dear to cross (so it is crossed seldom and square-on), lakes, the sea,
//! crags and the mountains' flanks are not crossed at all. So roads keep
//! to valleys and gentle ground, go through the mountains by their
//! passes, and meet rivers where a ford or a bridge would be.

use super::hydro::BRIDGE;
use super::{Land, Site, Tile, relief, settle, tile_of};
use glam::Vec2;
use ::world::roads::grade::{self, End};
use ::world::roads::{Area, At};
use std::collections::HashSet;
use std::sync::Arc;

/// The lattice ways are found on.
const GRID: f32 = 32.0;
/// Metres between a finished road's points.
pub const SPAN: f32 = 8.0;
/// The steepest a town road climbs, and a lane.
pub const GRADE: f32 = 0.10;
pub const LANE_GRADE: f32 = 0.14;
/// No way goes where the mountains stand this high and higher over the
/// broad land: it keeps to their valleys, their feet and their passes.
pub const CLIMB: f32 = 40.0;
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

    /// A fixed order for roads, whichever tile lists them.
    pub fn key(&self) -> [u32; 4] {
        let bits = |p: Option<&Vec2>| p.map_or([0, 0], |p| [p.x.to_bits(), p.y.to_bits()]);
        let (a, b) = (bits(self.pts.first()), bits(self.pts.last()));
        [a[0], a[1], b[0], b[1]]
    }
}

/// What a way would walk on at a lattice point.
#[derive(Clone, Copy)]
enum Foot {
    Dry(f32),
    /// A river: its level and flow.
    River(f32, f32),
    No,
}

/// Whether the mountains stand too high at `p` for any way ([`CLIMB`]).
fn barred(land: &Land, p: Vec2) -> bool {
    relief::mountains(land.seed, p, relief::base(land.seed, p)) >= CLIMB
}

fn foot(land: &Land, p: Vec2) -> Foot {
    let waters = land.waters(tile_of(p));
    if waters.crag(p).is_some() || barred(land, p) {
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

fn place(at: At) -> Vec2 {
    Vec2::new(at.0 as f32, at.1 as f32) * GRID
}

fn lattice(p: Vec2) -> At {
    let q = (p / GRID).round();
    (q.x as i32, q.y as i32)
}

/// The cheapest way on the lattice from `from` to any of `goals`, inside
/// the box `lo..=hi`. `aim` (the one goal) hurries the search: the
/// straight way to it, never more than a step's cost plus the next point's
/// (no step costs less than its run), and nothing at the goal.
/// A step costs its run, more the steeper it climbs or falls (with the
/// square of its grade), and more again into a river; it is refused onto a
/// lake, the sea, a crag or ground the mountains bar.
fn way(
    land: &Land,
    from: At,
    goals: &HashSet<At>,
    aim: Option<At>,
    lo: At,
    hi: At,
    avoid: &dyn Fn(Vec2) -> bool,
) -> Option<Vec<At>> {
    let area = Area { lo, hi };
    let mut feet: Vec<Option<Foot>> = vec![None; area.size()];
    let mut foot_at = move |at: At| -> Foot {
        let k = area.index(at);
        if let Some(f) = k.and_then(|k| feet.get(k).copied().flatten()) {
            return f;
        }
        let f = if avoid(place(at)) {
            Foot::No
        } else {
            foot(land, place(at))
        };
        if let Some(slot) = k.and_then(|k| feet.get_mut(k)) {
            *slot = Some(f);
        }
        f
    };
    let stand = |f: Foot| match f {
        Foot::Dry(h) => Some(h),
        Foot::River(level, _) => Some(level + 0.5),
        Foot::No => None,
    };
    // Wherever the way starts is ground, whatever it is.
    let start_h = land.ground0(place(from)).0;
    let step = |here: At, to: At| {
        let here_h = if here == from {
            start_h
        } else {
            stand(foot_at(here)).unwrap_or(start_h)
        };
        let f = foot_at(to);
        let to_h = stand(f)?;
        let diagonal = here.0 != to.0 && here.1 != to.1;
        let run = GRID
            * if diagonal {
                std::f32::consts::SQRT_2
            } else {
                1.0
            };
        let grade = (to_h - here_h).abs() / run;
        let mut cost = run * (1.0 + (grade / 0.06).powi(2).min(40.0));
        if let Foot::River(_, flow) = f {
            cost += 150.0 + 25.0 * flow;
        }
        Some(cost)
    };
    let guess = |at: At| aim.map_or(0.0, |a| place(a).distance(place(at)));
    let found = ::world::roads::search(area, from, step, |at| goals.contains(&at), guess, || true)?;
    found.way(found.reached?)
}

/// The highest grade `relief::mountains` can reach (with headroom over
/// its flanks and spurs): used to rule out any hidden crossing between
/// two samples along a short road segment.
const MAX_MOUNTAIN_SLOPE: f32 = 1.6;

/// Whether the segment from `a` to `b` reaches `limit` anywhere along
/// it, given that `value` never changes faster than `max_slope` per
/// metre. Bisects only near `limit`, down to 0.125 m.
pub(crate) fn segment_crosses(
    a: Vec2,
    b: Vec2,
    max_slope: f32,
    limit: f32,
    value: &impl Fn(Vec2) -> f32,
) -> bool {
    let (va, vb) = (value(a), value(b));
    if va >= limit || vb >= limit {
        return true;
    }
    let mut stack = vec![(a, va, b, vb)];
    while let Some((p, vp, q, vq)) = stack.pop() {
        let len = p.distance(q);
        if vp.max(vq) + max_slope * (len * 0.5) < limit {
            continue;
        }
        let mid = (p + q) * 0.5;
        let vm = value(mid);
        if vm >= limit {
            return true;
        }
        if len > 0.25 {
            stack.push((p, vp, mid, vm));
            stack.push((mid, vm, q, vq));
        } else if vm + max_slope * (len * 0.25) >= limit {
            return true;
        }
    }
    false
}

/// Whether the segment from `a` to `b` anywhere enters barred mountain
/// ground ([`CLIMB`]).
pub(crate) fn segment_barred(land: &Land, a: Vec2, b: Vec2) -> bool {
    let rise = |p: Vec2| relief::mountains(land.seed, p, relief::base(land.seed, p));
    segment_crosses(a, b, MAX_MOUNTAIN_SLOPE, CLIMB, &rise)
}

/// The way through `pts` in points [`SPAN`] apart, its corners cut.
/// None where that way starts, ends or anywhere along any segment goes
/// on ground the mountains bar ([`barred`]): what is refused of the
/// lattice is refused of the way that is laid, whose ends are not the
/// lattice's and whose corners are cut across it.
fn laid(land: &Land, pts: &[Vec2]) -> Option<Vec<Vec2>> {
    let line = ::world::roads::smooth(pts, SPAN);
    let clear = match line.as_slice() {
        [] => true,
        [only] => !barred(land, *only),
        many => !many
            .windows(2)
            .any(|w| matches!(w, [a, b] if segment_barred(land, *a, *b))),
    };
    clear.then_some(line)
}

/// A level for each point of a way: half way between the ground cut
/// down and the ground filled up to the grade, and over water at the
/// height of a bridge's deck (a ford's stones).
fn profile(land: &Land, pts: &[Vec2], slope: f32) -> (Vec<f32>, Vec<Crossing>, Vec<f32>) {
    let spans = grade::spans(pts);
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
    let deck = grade::upper(&over, &spans, slope);
    let mut level = grade::limit(&ground, &spans, slope);
    for _ in 0..2 {
        let was = level.clone();
        let around = was.iter().zip(was.iter().skip(1)).zip(was.iter().skip(2));
        for (v, ((a, b), c)) in level.iter_mut().skip(1).zip(around) {
            *v = (a + 2.0 * b + c) * 0.25;
        }
    }
    // Smoothing by the count of points can steepen a bend's short spans: limit once more.
    let mut level = grade::limit(&level, &spans, slope);
    for (v, d) in level.iter_mut().zip(&deck) {
        *v = v.max(*d);
    }
    (level, crossings, bank)
}

/// `level` kept under `bank` and still within the grade.
fn under(level: &[f32], bank: &[f32], spans: &[f32], slope: f32) -> Vec<f32> {
    let held: Vec<f32> = level.iter().zip(bank).map(|(l, b)| l.min(*b)).collect();
    grade::lower(&held, spans, slope)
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
    let path = way(
        land,
        lattice(a.at),
        &goals,
        Some(lattice(b.at)),
        lo,
        hi,
        &|_| false,
    )?;
    let mut pts = vec![a.at];
    let inner = path.len().saturating_sub(2);
    pts.extend(path.iter().skip(1).take(inner).map(|&at| place(at)));
    pts.push(b.at);
    let pts = laid(land, &pts)?;
    let (mut level, crossings, bank) = profile(land, &pts, GRADE);
    let spans = grade::spans(&pts);
    grade::pin(&mut level, &spans, End::First, a.level, GRADE, 24.0);
    grade::pin(&mut level, &spans, End::Last, b.level, GRADE, 24.0);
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
    let pts = laid(land, &pts)?;
    let (mut level, crossings, bank) = profile(land, &pts, LANE_GRADE);
    let spans = grade::spans(&pts);
    // It leaves its site on the site's own ground (the site is not
    // raised on a mound or sunk in a pit to suit its lane).
    let site = land.ground0(from).0;
    grade::pin(&mut level, &spans, End::First, site, LANE_GRADE, 6.0);
    grade::pin(&mut level, &spans, End::Last, join_level, LANE_GRADE, 8.0);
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
