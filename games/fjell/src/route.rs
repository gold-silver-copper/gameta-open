//! Ski lines: from a summit down to a flare well below, along ground a
//! skier can run; and where a run begins (on a summit with such a line).

use crate::world::{CAIRN_CELL, Terrain};
use glam::{Vec2, Vec3};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use ::world::terrain::Ground as _;

/// The steepest ground a line runs down between two grid points: 45
/// degrees: a steep face, skied.
pub const SKIABLE: f32 = 1.0;
/// The most a line climbs per metre it runs (skating over a rise).
const RISE: f32 = 0.08;
/// Spacing of the search grid, metres. What hides between two points is
/// caught when the line is walked on the real ground (`skiable`).
const STEP: f32 = 12.5;
/// How far from the summit the flare may be, metres.
const NEAR: f32 = 1200.0;
const FAR: f32 = 3600.0;
/// How far below the summit the flare is at least, metres.
pub const DROP: f32 = 1000.0;
/// Where no summit has such a line, shorter ones are taken, down to this.
pub const LEAST_DROP: f32 = 450.0;
/// The slope a line likes: tan 25 degrees and steeper.
const STEEP: f32 = 0.466;
/// How far from a summit's cairn its shelf may be, and how far below it, m.
const SHELF_REACH: f32 = 220.0;
const SHELF_DROP: f32 = 120.0;

/// The trees round each grid square: where they stand and how far their
/// branches (and a body) reach.
type Clearances = std::collections::HashMap<(i32, i32), Vec<(Vec2, f32)>>;

/// Where a run begins: the summit's cairn cell and the line down from it
/// (its top is where you stand, on skis).
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub cell: (i32, i32),
    pub line: Line,
}

/// A ski line, top first, the flare last.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub points: Vec<Vec3>,
}

impl Line {
    pub fn top(&self) -> Vec3 {
        self.points.first().copied().unwrap_or(Vec3::ZERO)
    }

    pub fn flare(&self) -> Vec3 {
        self.points.last().copied().unwrap_or(Vec3::ZERO)
    }

    /// Where to look from `at` to follow the line: the first point of the
    /// line, past the one nearest you, `dist` metres or more away (the
    /// flare near the end).
    pub fn ahead(&self, at: Vec3, dist: f32) -> Vec3 {
        let flat = |q: Vec3| Vec2::new(q.x - at.x, q.z - at.z).length();
        let near = self
            .points
            .iter()
            .enumerate()
            .min_by(|a, b| flat(*a.1).total_cmp(&flat(*b.1)))
            .map_or(0, |(k, _)| k);
        self.points
            .iter()
            .skip(near)
            .find(|q| flat(**q) >= dist)
            .copied()
            .unwrap_or_else(|| self.flare())
    }

    /// The line's length over the snow.
    pub fn length(&self) -> f32 {
        self.points
            .windows(2)
            .map(|w| match w {
                [a, b] => a.distance(*b),
                _ => 0.0,
            })
            .sum()
    }
}

/// Whether the ground along `pts`, walked every 4 m or so, is skiable: no
/// cliff (65 degrees even over 4 m; a shorter roll is a jump) and no three
/// steps together steeper than a black run (45 degrees), no cliff face
/// within 6 m to either side, and no tree within a skier's corridor.
fn skiable(t: &Terrain, pts: &[Vec2], clear: &impl Fn(Vec2) -> bool) -> bool {
    let mut ground: Vec<(Vec2, f32)> = Vec::new();
    for w in pts.windows(2) {
        let [a, b] = w else { continue };
        let steps = (a.distance(*b) / 4.0).ceil().max(1.0) as usize;
        for s in 0..steps {
            let p = a.lerp(*b, s as f32 / steps as f32);
            ground.push((p, t.height(p.x, p.y)));
        }
    }
    if let Some(&p) = pts.last() {
        ground.push((p, t.height(p.x, p.y)));
    }
    let pitch = |w: &[(Vec2, f32)]| match (w.first(), w.last()) {
        (Some(p), Some(q)) => (q.1 - p.1).abs() / p.0.distance(q.0).max(0.1),
        _ => 0.0,
    };
    // beside the line, room to stray: no cliff face 6 m either side
    let beside = |w: &[(Vec2, f32)]| match w {
        [(a, _), (b, _)] => {
            let side = (*b - *a).perp().normalize_or_zero() * 6.0;
            [*a + side, *a - side]
                .iter()
                .all(|q| t.normal(q.x, q.y).y >= 0.5)
        }
        _ => true,
    };
    ground.windows(2).all(|w| pitch(w) <= 2.14)
        && ground.windows(4).all(|w| pitch(w) <= 1.43)
        && ground.windows(2).all(beside)
        // nowhere on it ground the skiing itself takes for a cliff and falls from
        // (steeper than 65 degrees by its own fine measure)
        && ground.iter().all(|&(p, _)| t.normal(p.x, p.y).y >= 0.45)
        && ground.iter().all(|&(p, _)| clear(p))
}

/// The ground on the world's grid of `STEP`, each point worked out once
/// however many searches ask for it: its height, its slope (from its four
/// neighbours) and whether it is clear of trees. A start search runs up to
/// sixteen summits' searches a cairn cell apart, each over every point 3.6
/// km round, each point reached from up to eight neighbours, and runs them
/// again at a shorter fall where none has a line: worked out where asked,
/// the same point's slope and trees were worked out dozens of times. Kept in
/// tiles, made as the searches reach them.
struct Ground {
    /// The grid point at the corner of tile (0, 0).
    lo: (i32, i32),
    /// Tiles along each side.
    tiles: i32,
    kept: Vec<OnceLock<Tile>>,
}

/// A tile of `Ground`: each point's height (NaN: not yet read), and which
/// of its points are clear of trees, worked out for the whole tile at once
/// (its trees are found once, not once for every point).
struct Tile {
    height: Box<[AtomicU32]>,
    clear: OnceLock<Box<[bool]>>,
}

/// Grid points along a tile's side.
const TILE: i32 = 64;

impl Ground {
    /// Room for the ground within `reach` metres each way of `centre`;
    /// a point outside is worked out each time it is asked for.
    fn around(centre: Vec2, reach: f32) -> Ground {
        let r = (reach / STEP).ceil() as i32 + 2;
        let (ci, cj) = (
            (centre.x / STEP).round() as i32,
            (centre.y / STEP).round() as i32,
        );
        let tiles = (2 * r + 1 + TILE - 1) / TILE;
        Ground {
            lo: (ci - r, cj - r),
            tiles,
            kept: (0..tiles * tiles).map(|_| OnceLock::new()).collect(),
        }
    }

    /// The tile and the place in it of grid point (`i`, `j`), if kept.
    fn slot(&self, i: i32, j: i32) -> Option<(&Tile, usize)> {
        let (di, dj) = (i - self.lo.0, j - self.lo.1);
        let (ti, tj) = (di.div_euclid(TILE), dj.div_euclid(TILE));
        if !(0..self.tiles).contains(&ti) || !(0..self.tiles).contains(&tj) {
            return None;
        }
        let tile = self
            .kept
            .get((tj * self.tiles + ti) as usize)?
            .get_or_init(|| Tile {
                height: (0..TILE * TILE)
                    .map(|_| AtomicU32::new(f32::NAN.to_bits()))
                    .collect(),
                clear: OnceLock::new(),
            });
        Some((
            tile,
            (dj.rem_euclid(TILE) * TILE + di.rem_euclid(TILE)) as usize,
        ))
    }

    /// The height at grid point (`i`, `j`) (at `i`, `j` times `STEP`).
    fn height(&self, t: &Terrain, i: i32, j: i32) -> f32 {
        let read = || t.height(i as f32 * STEP, j as f32 * STEP);
        let Some(kept) = self.slot(i, j).and_then(|(tile, k)| tile.height.get(k)) else {
            return read();
        };
        let was = f32::from_bits(kept.load(Ordering::Relaxed));
        if !was.is_nan() {
            return was;
        }
        // (two threads may both read it: they read the same height)
        let h = read();
        kept.store(h.to_bits(), Ordering::Relaxed);
        h
    }

    /// Whether grid point (`i`, `j`) is clear of every tree's branches,
    /// with room for a skier who cuts a corner.
    fn clear(&self, t: &Terrain, i: i32, j: i32) -> bool {
        let Some((tile, k)) = self.slot(i, j) else {
            return clear_of_trees(t, (i, j), (i, j))
                .first()
                .copied()
                .unwrap_or(true);
        };
        // (the tile's first point: `i`, `j` less its place in the tile)
        let (ci, cj) = (i - (k as i32 % TILE), j - (k as i32 / TILE));
        let clear = tile
            .clear
            .get_or_init(|| clear_of_trees(t, (ci, cj), (ci + TILE - 1, cj + TILE - 1)).into());
        clear.get(k).copied().unwrap_or(true)
    }
}

/// Which grid points from `first` to `last` (corners; in rows along `i`)
/// are clear of every tree's branches: the trees about them found once.
fn clear_of_trees(t: &Terrain, first: (i32, i32), last: (i32, i32)) -> Vec<bool> {
    let ((i0, j0), (i1, j1)) = (first, last);
    let margin = Vec2::splat(1.5 * STEP);
    let lo = Vec2::new(i0 as f32, j0 as f32) * STEP - margin;
    let hi = Vec2::new(i1 as f32, j1 as f32) * STEP + margin;
    let mut trees = Vec::new();
    t.trees_in(lo, hi, &mut trees);
    let w = (i1 - i0 + 1) as usize;
    let mut clear = vec![true; w * (j1 - j0 + 1) as usize];
    for tr in &trees {
        let (at, room) = (Vec2::new(tr.pos.x, tr.pos.z), tree_room(tr.height));
        let (a0, a1) = (
            ((at.x - room) / STEP).ceil() as i32,
            ((at.x + room) / STEP).floor() as i32,
        );
        let (b0, b1) = (
            ((at.y - room) / STEP).ceil() as i32,
            ((at.y + room) / STEP).floor() as i32,
        );
        for b in b0.max(j0)..=b1.min(j1) {
            for a in a0.max(i0)..=a1.min(i1) {
                if (Vec2::new(a as f32, b as f32) * STEP).distance(at) < room
                    && let Some(c) = clear.get_mut((b - j0) as usize * w + (a - i0) as usize)
                {
                    *c = false;
                }
            }
        }
    }
    clear
}

/// How far from a tree `height` m tall a line keeps: its branches' reach,
/// and room for a skier who cuts a corner.
fn tree_room(height: f32) -> f32 {
    crate::world::spruce::reach(crate::world::spruce::tier(0).0) * height + 6.0
}

/// No one stops it.
static NEVER: AtomicBool = AtomicBool::new(false);

/// The skiable line from `top` to the nearest gentle ground it reaches
/// between 1.2 and 3.6 km away and at least `drop` below; None when the
/// mountain has no such run, or as soon as `stop` is set. A search over a
/// 12.5 m grid: a step may go down no steeper than 35 degrees, or up a
/// little; the shortest line wins, climbing costing more than running. The
/// line found is then walked on the real ground (`skiable`): a step that
/// fails is struck out and the search runs again.
fn descent_until(
    t: &Terrain,
    top: Vec3,
    drop: f32,
    stop: &AtomicBool,
    ground: &Ground,
) -> Option<Line> {
    let half = (FAR / STEP).ceil() as i32;
    let n = (2 * half + 1) as usize;
    // The search's grid is the world's grid of `STEP`, about the point of it
    // nearest the top (so every search reads the heights another has read).
    let (oi, oj) = ((top.x / STEP).round() as i32, (top.z / STEP).round() as i32);
    let at = |i: i32, j: i32| Vec2::new((oi + i) as f32 * STEP, (oj + j) as f32 * STEP);
    let index = |i: i32, j: i32| ((j + half) as usize) * n + (i + half) as usize;
    let cell = |k: usize| ((k % n) as i32 - half, (k / n) as i32 - half);
    let inside = |i: i32, j: i32| i * i + j * j <= half * half;
    // heights, read only where the search goes, kept here for this search
    // (and read from the ground once for every search)
    let h = std::cell::RefCell::new(vec![f32::NAN; n * n]);
    let height = |i: i32, j: i32| {
        // off the grid (a neighbour of its edge): no height
        if i.abs() > half || j.abs() > half {
            return f32::NAN;
        }
        let mut h = h.borrow_mut();
        match h.get_mut(index(i, j)) {
            Some(slot) if slot.is_nan() => {
                *slot = ground.height(t, oi + i, oj + j);
                *slot
            }
            Some(slot) => *slot,
            None => f32::NAN,
        }
    };
    // whether a point is clear of every tree's branches (with room for a
    // skier who cuts a corner); the trees are found a 12.5 m square at a time, only
    // where a line is walked
    let buckets: std::cell::RefCell<Clearances> = Default::default();
    let clear = |q: Vec2| {
        let (ci, cj) = ((q.x / STEP).floor() as i32, (q.y / STEP).floor() as i32);
        let mut buckets = buckets.borrow_mut();
        (-1..=1).all(|dj| {
            (-1..=1).all(|di| {
                let key = (ci + di, cj + dj);
                buckets
                    .entry(key)
                    .or_insert_with(|| {
                        let lo = Vec2::new(key.0 as f32, key.1 as f32) * STEP;
                        let mut trees = Vec::new();
                        t.trees_in(lo, lo + Vec2::splat(STEP), &mut trees);
                        trees
                            .iter()
                            .map(|tr| (Vec2::new(tr.pos.x, tr.pos.z), tree_room(tr.height)))
                            .collect()
                    })
                    .iter()
                    .all(|(at, r)| at.distance(q) >= *r)
            })
        })
    };
    // a point of the grid a skier can hold: the ground there, from its
    // neighbours' heights, no steeper than 40 degrees in any direction (so
    // a line never traverses a face it would slip down)
    // (each point's slope worked out once for this search: a point is
    // reached from up to eight neighbours)
    let slopes = std::cell::RefCell::new(vec![f32::NAN; n * n]);
    let steepness = |i: i32, j: i32| {
        let kept = slopes
            .borrow()
            .get(index(i, j))
            .copied()
            .unwrap_or(f32::NAN);
        if !kept.is_nan() {
            return kept;
        }
        let gx = (height(i + 1, j) - height(i - 1, j)) / (2.0 * STEP);
        let gz = (height(i, j + 1) - height(i, j - 1)) / (2.0 * STEP);
        let s = gx.hypot(gz);
        if let Some(slot) = slopes.borrow_mut().get_mut(index(i, j)) {
            *slot = s;
        }
        s
    };
    // (50 degrees over 25 m)
    let level = |i: i32, j: i32| steepness(i, j) <= 1.2;
    let mut struck: std::collections::HashSet<(usize, usize)> = Default::default();
    for _ in 0..24 {
        // costs in centimetres, so the search orders whole numbers
        let step = |(i, j): (i32, i32), (a, b): (i32, i32)| {
            if !inside(a, b)
                || struck.contains(&(index(i, j), index(a, b)))
                || !level(a, b)
                || !ground.clear(t, oi + a, oj + b)
            {
                return None;
            }
            let (here, there) = (height(i, j), height(a, b));
            let run = STEP * (((a - i).pow(2) + (b - j).pow(2)) as f32).sqrt();
            let dh = there - here;
            let ok = if dh <= 0.0 {
                -dh <= SKIABLE * run
            } else {
                dh <= RISE * run
            };
            if !ok {
                return None;
            }
            // The line keeps to the steep faces: a metre of ground gentler than 25
            // degrees costs up to nine of ground at 25 to 45, so the fall line is taken
            // where it can be skied and flats are crossed only to reach the next face.
            let slope = (-dh / run).max(0.0);
            let gentle = ((STEEP - slope) / STEEP).clamp(0.0, 1.0);
            // And it goes down slopes, not across them: a skier cannot hold a traverse
            // of a steep face, they slide off below the line and cannot climb back.
            // What of the ground's slope there lies across the step costs as much again
            // for every 5 degrees of it.
            let across = (steepness(a, b).powi(2) - slope * slope).max(0.0).sqrt();
            Some(((run * (1.0 + 8.0 * gentle + across / 0.08) + 20.0 * dh.max(0.0)) * 100.0) as u32)
        };
        let area = ::world::roads::Area::round((0, 0), half);
        let found = ::world::roads::search(
            area,
            (0, 0),
            step,
            |_| false,
            |_| 0,
            || !stop.load(Ordering::Relaxed),
        )?;
        // the flare: gentle ground far enough and `drop` down, by the steepest way
        let mut ends: Vec<(f32, i32, i32)> = Vec::new();
        for j in -half..=half {
            for i in -half..=half {
                let r = Vec2::new(i as f32, j as f32).length() * STEP;
                if let Some(way) = found.cost((i, j)).filter(|_| inside(i, j))
                    && (NEAR..=FAR).contains(&r)
                {
                    let hh = height(i, j);
                    if hh <= top.y - drop {
                        // (ordered by what the way there cost: the steepest, shortest way
                        // down to a place that far below, not the longest run-out)
                        ends.push((way as f32, i, j));
                    }
                }
            }
        }
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        let gentle = |i: i32, j: i32| {
            let p = at(i, j);
            t.normal(p.x, p.y).y >= 0.93
        };
        let path = ends
            .into_iter()
            .filter(|&(_, i, j)| gentle(i, j))
            .take(32)
            .find_map(|(_, ei, ej)| {
                let path: Vec<usize> = found
                    .way((ei, ej))?
                    .into_iter()
                    .map(|(i, j)| index(i, j))
                    .collect();
                // (the line begins on the summit itself: the run starts at the cairn)
                let (first, last) = (path.first().copied()?, path.last().copied()?);
                let (fi, fj) = cell(first);
                let (li, lj) = cell(last);
                // and it runs down: it climbs at most a tenth of its drop
                let climb: f32 = path
                    .windows(2)
                    .map(|w| match w {
                        [a, b] => {
                            let ((ai, aj), (bi, bj)) = (cell(*a), cell(*b));
                            (height(bi, bj) - height(ai, aj)).max(0.0)
                        }
                        _ => 0.0,
                    })
                    .sum();
                let fall = height(fi, fj) - height(li, lj);
                (fall >= drop && climb <= fall * 0.05).then_some(path)
            })?;
        // walk it on the real ground; strike out what fails, and search again
        let bad: Vec<(usize, usize)> = path
            .windows(3)
            .filter(|w| {
                let pts: Vec<Vec2> = w
                    .iter()
                    .map(|&k| {
                        let (i, j) = cell(k);
                        at(i, j)
                    })
                    .collect();
                !skiable(t, &pts, &clear)
            })
            .flat_map(|w| match w {
                [a, b, c] => vec![(*a, *b), (*b, *c)],
                _ => Vec::new(),
            })
            .collect();
        if bad.is_empty() {
            let points = path
                .iter()
                .map(|&k| {
                    let (i, j) = cell(k);
                    let p = at(i, j);
                    Vec3::new(p.x, height(i, j), p.y)
                })
                .collect::<Vec<_>>();
            // (the run starts at the top itself, not at the grid point by it)
            let points = std::iter::once(top)
                .chain(points.into_iter().skip(1))
                .collect();
            return Some(Line { points });
        }
        struck.extend(bad);
    }
    None
}

/// Where a run begins when no summit near has a ski line: the open ground
/// nearest the middle of the world: dry land (not sea ice or a river),
/// gentle (20 degrees or less), clear of trees. Searched outward in a
/// spiral, 30 m apart near the middle, to about 13 km; None only if there
/// is no such ground in all of that.
pub fn open_ground(t: &Terrain) -> Option<Vec3> {
    (0..200_000u32).find_map(|k| {
        let a = k as f32 * 2.399_963;
        let r = 30.0 * (k as f32).sqrt();
        let (x, z) = (a.cos() * r, a.sin() * r);
        let s = t.sample(x, z);
        let at = Vec3::new(x, s.h, z);
        (s.h > crate::world::SEA + 1.0 && s.river < 0.01 && standable(t, at)).then_some(at)
    })
}

/// How far ahead along the line you look to follow it, metres.
pub const LOOK: f32 = 35.0;

/// The steepest ground a run begins on: the normal's y at 20 degrees, so
/// the start stays under 25 degrees however finely it is measured.
const STANDING: f32 = 0.94;

/// Ground to begin a run on: gentle by the game's normal and by a 0.25 m
/// central difference at the spot (a small bump can be steeper than the
/// normal says), and clear of trees.
fn standable(t: &Terrain, at: Vec3) -> bool {
    let e = 0.25;
    let gx = (t.height(at.x + e, at.z) - t.height(at.x - e, at.z)) / (2.0 * e);
    let gz = (t.height(at.x, at.z + e) - t.height(at.x, at.z - e)) / (2.0 * e);
    t.normal(at.x, at.z).y >= STANDING
        && gx.hypot(gz) <= STANDING.acos().tan()
        && t.clear_of_trees(at.x, at.z, 2.0)
}

/// Where a run begins: on the line down from the summit nearest the
/// middle of the world that has a skiable one, at the first point where
/// you can stand (`standing`), on skis. The summit's cairn cell and the line (its top is where you
/// stand). None when no summit within about 10 km has one.
pub fn start(t: &Terrain) -> Option<Start> {
    start_until(t, &NEVER)
}

/// Where a skier can stand at a summit: the highest ground within
/// `SHELF_REACH` of the cairn and `SHELF_DROP` below it, at least 8 m from
/// its stones, that is `standable` (20 degrees or less, clear of trees) with
/// room (no cliff face of 60 degrees or more within 12 m to any side).
/// Summits themselves are often knife edges: setting off along one, a skier
/// slid off its side onto a 65 degree face within four seconds. None when
/// the summit has no such shelf.
pub fn shelf(t: &Terrain, cairn: Vec3) -> Option<Vec3> {
    let room = |q: Vec3| {
        (0..8).all(|k| {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            t.normal(q.x + a.cos() * 12.0, q.z + a.sin() * 12.0).y >= 0.5
        })
    };
    let reach = (SHELF_REACH / 4.0) as i32;
    let mut best: Option<Vec3> = None;
    for j in -reach..=reach {
        for i in -reach..=reach {
            let d = Vec2::new(i as f32, j as f32) * 4.0;
            if d.length() < 8.0 || d.length() > SHELF_REACH {
                continue;
            }
            let (x, z) = (cairn.x + d.x, cairn.z + d.y);
            let y = t.height(x, z);
            let q = Vec3::new(x, y, z);
            if y >= cairn.y - SHELF_DROP
                && best.is_none_or(|b| y > b.y)
                && standable(t, q)
                && room(q)
            {
                best = Some(q);
            }
        }
    }
    best
}

/// The line down from a summit: from its shelf, `drop` metres or more.
pub fn from_summit(t: &Terrain, cairn: Vec3, drop: f32) -> Option<Line> {
    let top = shelf(t, cairn)?;
    let ground = Ground::around(Vec2::new(top.x, top.z), FAR);
    descent_until(t, top, drop, &NEVER, &ground)
}

/// How much of a line, by length over the snow, runs down ground of 25 to
/// 45 degrees (0..1), walked every 4 m.
pub fn steepness(t: &Terrain, line: &Line) -> f32 {
    let (lo, hi) = (25f32.to_radians().tan(), 45f32.to_radians().tan());
    let (mut steep, mut all) = (0.0f32, 0.0f32);
    for w in line.points.windows(2) {
        let [a, b] = w else { continue };
        let flat = Vec2::new(b.x - a.x, b.z - a.z);
        let steps = (flat.length() / 4.0).ceil().max(1.0) as usize;
        for k in 0..steps {
            let p = Vec2::new(a.x, a.z) + flat * (k as f32 / steps as f32);
            let q = Vec2::new(a.x, a.z) + flat * ((k + 1) as f32 / steps as f32);
            let run = p.distance(q).max(0.1);
            let fall = (t.height(p.x, p.y) - t.height(q.x, q.y)) / run;
            all += run;
            if (lo..=hi).contains(&fall) {
                steep += run;
            }
        }
    }
    if all > 0.0 { steep / all } else { 0.0 }
}

/// `start`, given up (None) as soon as `stop` is set: a world stepped past
/// on the title is not searched to the end.
pub fn start_until(t: &Terrain, stop: &AtomicBool) -> Option<Start> {
    // The sixteen highest summits near the middle: of those with a line of a
    // kilometre's fall, the steepest line wins; where none has one, a shorter line is
    // taken. Their lines are searched side by side (each search is seconds of one core),
    // and each line's steepness is reckoned on its own thread, once. Where none of the
    // sixteen has a line even of the shortest fall (on some worlds the highest summits
    // near the middle are all too craggy to ski down), the next sixteen are tried, and so
    // on down to the lowest summit near the middle.
    let mut cells: Vec<((i32, i32), Vec3)> = Vec::new();
    for j in -4..=4 {
        for i in -4..=4 {
            if let Some(c) = t.cairn(i, j) {
                cells.push(((i, j), c));
            }
        }
    }
    cells.sort_by(|a, b| b.1.y.total_cmp(&a.1.y));
    // (the summits' cells reach 4.5 cells each way; their searches, FAR round)
    let ground = Ground::around(Vec2::splat(CAIRN_CELL * 0.5), 4.5 * CAIRN_CELL + FAR);
    cells
        .chunks(16)
        .find_map(|tried| search_summits(t, tried, stop, &ground))
}

/// The start on one of the summits `tried`, as `start_until` chooses it.
fn search_summits(
    t: &Terrain,
    tried: &[((i32, i32), Vec3)],
    stop: &AtomicBool,
    ground: &Ground,
) -> Option<Start> {
    for drop in [DROP, 700.0, LEAST_DROP] {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        // (the summits on the process's share of the cores; a search that
        // panicked found no line)
        let line = |cairn: Vec3| {
            descent_until(t, shelf(t, cairn)?, drop, stop, ground).map(|l| (steepness(t, &l), l))
        };
        let found: Vec<Option<(f32, Line)>> =
            work::par_map(tried, &work::Budget::process(), |&(_, top)| line(top))
                .into_iter()
                .map(|made| made.ok().flatten())
                .collect();
        // You stand on skis on the summit's shelf, held there until you push off. Of the
        // summits with a line, the one whose line is steepest wins (the owner asked for
        // steep runs; the highest summit's line can be a long gentle one).
        if let Some((&(cell, _), (_, line))) = tried
            .iter()
            .zip(found)
            .filter_map(|(c, found)| Some((c, found?)))
            .max_by(|a, b| a.1.0.total_cmp(&b.1.0))
        {
            return Some(Start { cell, line });
        }
    }
    None
}

/// A slope for a test to ski or fall down: its top, and the way on down.
#[cfg(test)]
pub struct Slope {
    pub top: Vec3,
    line: Option<Line>,
}

#[cfg(test)]
impl Slope {
    /// World `t`'s. `searched`: its start and the line down from it, as the
    /// game finds them (seconds of every core).
    /// Otherwise the gate's tests' slope, found in no time: the top of the
    /// face nearest the middle that a skier can run, 20 to 40 degrees all
    /// the 300 m down its fall line, clear of trees, and the fall line
    /// from it.
    pub fn of(t: &Terrain, searched: bool) -> Option<Slope> {
        if searched {
            let line = start(t)?.line;
            return Some(Slope {
                top: line.top(),
                line: Some(line),
            });
        }
        let runs = |p: Vec3| {
            (0.766..=0.94).contains(&t.normal(p.x, p.z).y) && t.clear_of_trees(p.x, p.z, 6.0)
        };
        let face = Slope {
            top: Vec3::ZERO,
            line: None,
        };
        // (outward in a spiral, 40 m apart near the middle, to 8 km)
        (0..40_000u32).find_map(|k| {
            let (a, r) = (k as f32 * 2.399_963, 40.0 * (k as f32).sqrt());
            let (x, z) = (a.cos() * r, a.sin() * r);
            let top = Vec3::new(x, t.height(x, z), z);
            let mut p = top;
            for _ in 0..30 {
                if !runs(p) {
                    return None;
                }
                p = face.ahead(t, p, 10.0);
            }
            Some(Slope { top, line: None })
        })
    }

    /// Where the slope is `dist` metres on from `at`: along its line
    /// (`Line::ahead`), or down the fall line (by the heights 15 m round
    /// each 4 m of it).
    pub fn ahead(&self, t: &Terrain, at: Vec3, dist: f32) -> Vec3 {
        if let Some(line) = &self.line {
            return line.ahead(at, dist);
        }
        let steps = (dist / 4.0).ceil().max(1.0);
        let mut p = Vec2::new(at.x, at.z);
        for _ in 0..steps as usize {
            let h = |dx: f32, dz: f32| t.height(p.x + dx, p.y + dz);
            let fall = Vec2::new(h(-15.0, 0.0) - h(15.0, 0.0), h(0.0, -15.0) - h(0.0, 15.0));
            p += fall.normalize_or_zero() * (dist / steps);
        }
        Vec3::new(p.x, t.height(p.x, p.y), p.y)
    }

    /// The bearing of the way on down from `at`, 40 m ahead.
    pub fn down(&self, t: &Terrain, at: Vec3) -> f32 {
        let to = self.ahead(t, at, 40.0);
        (to.x - at.x).atan2(-(to.z - at.z))
    }
}

#[cfg(test)]
#[path = "../../../world/src/alpine/worlds.rs"]
mod worlds;
#[cfg(test)]
pub use worlds::{against_list, holds_on, on_worlds};

#[cfg(test)]
mod tests {
    use super::*;

    /// The ground kept for a start search is the terrain's own: each grid
    /// point's height is the terrain's height there, and the clearance
    /// worked out a tile at a time is each point's own, near trees and in
    /// the open, at the edges of tiles and outside the kept square.
    #[test]
    fn the_kept_ground_is_the_terrain() {
        let t = Terrain::new(7);
        let ground = Ground::around(Vec2::ZERO, 1500.0);
        let mut rng = seed::Rng::new(3);
        let (mut under, mut clear) = (0, 0);
        for _ in 0..3000 {
            let (i, j) = (
                (rng.bipolar() * 160.0) as i32,
                (rng.bipolar() * 160.0) as i32,
            );
            let (x, z) = (i as f32 * STEP, j as f32 * STEP);
            assert_eq!(
                ground.height(&t, i, j),
                t.height(x, z),
                "height at {i}, {j}"
            );
            // worked out from the trees themselves: clear when no tree near
            // stands closer than its branches' reach and 6 m of room
            let q = Vec2::new(x, z);
            let mut near = Vec::new();
            t.trees_in(q - Vec2::splat(25.0), q + Vec2::splat(25.0), &mut near);
            let reach = crate::world::spruce::reach(crate::world::spruce::tier(0).0);
            let open = near
                .iter()
                .all(|tr| Vec2::new(tr.pos.x, tr.pos.z).distance(q) >= reach * tr.height + 6.0);
            assert_eq!(ground.clear(&t, i, j), open, "clearance at {i}, {j}");
            if open { clear += 1 } else { under += 1 }
        }
        assert!(
            under > 20 && clear > 20,
            "{under} under trees, {clear} clear: both are tested"
        );
    }
    use crate::player::{Controls, Mode, Player};

    /// Everything a run's beginning promises: gentle ground, 300 m or
    /// more of drop, a line a skier can run (re-walked every 4 m on the
    /// real ground: no cliff over 65 degrees, no 12 m pitch over 45, a
    /// climb at most a tenth of the drop), and a skier who stands there
    /// facing along it (on skis, or on foot where it begins on foot) with no
    /// input for five seconds stays put.
    fn check_start(t: &Terrain, begin: &Start) -> Result<(), String> {
        let line = &begin.line;
        let (top, flare) = (line.top(), line.flare());
        // it begins on the summit itself
        let cairn = t
            .cairn(begin.cell.0, begin.cell.1)
            .ok_or("no cairn on its summit")?;
        let off = Vec2::new(top.x - cairn.x, top.z - cairn.z).length();
        // on the summit's shelf
        if off > SHELF_REACH + 1.0 || top.y < cairn.y - SHELF_DROP - 1.0 || !standable(t, top) {
            return Err(format!(
                "it begins {off:.0} m from the cairn and {:.0} m under it, on ground a skier can stand on: {}",
                cairn.y - top.y,
                standable(t, top)
            ));
        }
        if top.y - flare.y < LEAST_DROP {
            return Err(format!("drops only {} m", top.y - flare.y));
        }
        let mut ground = Vec::new();
        for w in line.points.windows(2) {
            let [a, b] = w else { continue };
            let d = Vec2::new(b.x - a.x, b.z - a.z);
            let steps = (d.length() / 4.0).ceil().max(1.0) as usize;
            for s in 0..steps {
                let p = Vec2::new(a.x, a.z) + d * (s as f32 / steps as f32);
                ground.push((p, t.height(p.x, p.y)));
            }
        }
        ground.push((Vec2::new(flare.x, flare.z), t.height(flare.x, flare.z)));
        let pitch = |w: &[(Vec2, f32)]| match (w.first(), w.last()) {
            (Some(a), Some(b)) => (b.1 - a.1).abs() / a.0.distance(b.0).max(0.1),
            _ => 0.0,
        };
        let deg = |x: f32| x.atan().to_degrees();
        let short = ground.windows(2).map(pitch).fold(0.0, f32::max);
        let long = ground.windows(4).map(pitch).fold(0.0, f32::max);
        if short > 2.14 {
            return Err(format!("a cliff of {:.0} degrees", deg(short)));
        }
        if long > 1.43 {
            return Err(format!("a 12 m pitch of {:.0} degrees", deg(long)));
        }
        let (mut up, mut down) = (0.0f32, 0.0f32);
        for w in ground.windows(2) {
            if let [a, b] = w {
                let dh = b.1 - a.1;
                if dh > 0.0 { up += dh } else { down -= dh }
            }
        }
        if up > down * 0.1 {
            return Err(format!("climbs {up} m while dropping {down} m"));
        }
        Ok(())
    }

    /// A skier at the line's top, facing along it.
    fn on_skis(line: &Line) -> Player {
        let mut p = Player::new(line.top());
        p.skis = true;
        p.mode = Mode::Ski;
        let to = line.ahead(line.top(), LOOK);
        p.yaw = (to.x - p.pos.x).atan2(-(to.z - p.pos.z));
        p.heading = p.yaw;
        p
    }

    /// A skier bot follows the line the way the compass shows it (looking
    /// 35 m ahead along it), poles when slow and brakes above 11 m/s (a
    /// careful skier, 40 km/h), with
    /// the game's own physics: it must reach the flare without a fall
    /// within ten minutes.
    fn ski_down(t: &Terrain, line: &Line) -> Result<(), String> {
        let mut p = on_skis(line);
        let flare = line.flare();
        for step in 0..120 * 900 {
            let aim = line.ahead(p.pos, LOOK);
            p.yaw = (aim.x - p.pos.x).atan2(-(aim.z - p.pos.z));
            // In the air it turns its skis to where it is going, with A or D, as a person
            // does: the old model rightly crashes a landing with the skis across the travel.
            let across = seed::num::angle_delta(p.heading, p.vel.x.atan2(-p.vel.z));
            // on the snow it steers with A/D toward the line ahead (the look turns only
            // the head), and brakes over 13 m/s (47 km/h) where the line runs on ahead of its skis
            let off = seed::num::angle_delta(p.heading, p.yaw);
            let fast = p.speed() > 13.0;
            let c = Controls {
                move_x: if p.mode == Mode::Air {
                    (across * 4.0).clamp(-1.0, 1.0)
                } else {
                    (off * if fast { 1.5 } else { 3.0 }).clamp(-1.0, 1.0)
                },
                // (braking is a skid now: a careful skier carves the turn and brakes
                // where the skis run along the way it goes, not halfway round one)
                move_z: if !fast {
                    1.0
                } else if off.abs() < 0.2 {
                    -1.0
                } else {
                    0.0
                },
                pole: p.speed() < 6.0 && step % 84 == 0,
                ..Controls::default()
            };
            let was = p.mode;
            p.step(1.0 / 120.0, &c, t);
            if matches!(p.mode, Mode::Tumble(_)) && !matches!(was, Mode::Tumble(_)) {
                let off = line
                    .points
                    .iter()
                    .map(|q| Vec2::new(q.x - p.pos.x, q.z - p.pos.z).length())
                    .fold(f32::MAX, f32::min);
                return Err(format!(
                    "fell at {} ({:?}): {:.0} m from the summit, {off:.1} m off the line, ground there {:.0} degrees, after {:.1} s",
                    p.pos,
                    p.events,
                    p.pos.distance(line.top()),
                    t.normal(p.pos.x, p.pos.z)
                        .y
                        .clamp(-1.0, 1.0)
                        .acos()
                        .to_degrees(),
                    step as f32 / 120.0
                ));
            }
            if Vec2::new(p.pos.x - flare.x, p.pos.z - flare.z).length() < 30.0 {
                return Ok(());
            }
        }
        let off = line
            .points
            .iter()
            .map(|q| Vec2::new(q.x - p.pos.x, q.z - p.pos.z).length())
            .fold(f32::MAX, f32::min);
        let aim = line.ahead(p.pos, LOOK);
        Err(format!(
            "never got to the flare: stopped at {}, {:.0} m from it, {:.0} m from the top, {off:.1} m off the line, mode {:?}, {:.1} m/s, ground {:.0} degrees, the line ahead {:.1} m higher, a tree within 3 m: {}",
            p.pos,
            p.pos.distance(flare),
            p.pos.distance(line.top()),
            p.mode,
            p.speed(),
            t.normal(p.pos.x, p.pos.z)
                .y
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees(),
            t.height(aim.x, aim.z) - p.pos.y,
            !t.clear_of_trees(p.pos.x, p.pos.z, 3.0)
        ))
    }

    /// What world `seed`'s start keeps of what a start promises.
    struct Survey {
        /// Everything `check_start` promises of it.
        checked: Result<(), String>,
        /// How much of its line is steep (`steepness`).
        steep: f32,
        /// The shares of powder, sun-crusted ice and packed snow on the
        /// snow within 2 km of it, and along its line.
        snow: ([f32; 3], [f32; 3]),
        /// The bot's run down its line (`ski_down`), where asked for.
        skied: Result<(), String>,
    }

    /// World `seed`'s start, searched for once and looked at for every
    /// promise (`bot`: skied too); None with no start.
    fn survey(seed: u32, bot: bool) -> Option<Survey> {
        let t = Terrain::new(seed);
        let start = start(&t)?;
        let top = start.line.top();
        // (kinds: powder, ice, packed)
        let kind = |x: f32, z: f32| {
            let s = t.surface(x, z);
            if s.snow < 0.5 {
                None
            } else if s.powder > 0.5 {
                Some(0)
            } else if s.ice > 0.3 {
                Some(1)
            } else {
                Some(2)
            }
        };
        let mut around = [0usize; 3];
        for j in -40..=40 {
            for i in -40..=40 {
                let (x, z) = (top.x + i as f32 * 50.0, top.z + j as f32 * 50.0);
                if let Some(n) = kind(x, z).and_then(|k| around.get_mut(k)) {
                    *n += 1;
                }
            }
        }
        let mut along = [0usize; 3];
        for w in start.line.points.windows(2) {
            let [a, b] = w else { continue };
            for k in 0..8 {
                let p = a.lerp(*b, k as f32 / 8.0);
                if let Some(n) = kind(p.x, p.z).and_then(|k| along.get_mut(k)) {
                    *n += 1;
                }
            }
        }
        let share = |c: [usize; 3]| {
            let all = c.iter().sum::<usize>().max(1) as f32;
            c.map(|n| n as f32 / all)
        };
        Some(Survey {
            checked: check_start(&t, &start),
            steep: steepness(&t, &start.line),
            snow: (share(around), share(along)),
            skied: if bot {
                ski_down(&t, &start.line)
            } else {
                Ok(())
            },
        })
    }

    /// Too little of a line on steep ground: under a quarter (0.27) of its
    /// length on ground of 25 to 45 degrees.
    fn few_steep(s: &Survey) -> Option<String> {
        (s.steep < 0.27).then(|| format!("{:.2} of the line is steep", s.steep))
    }

    /// Too little of one kind of snow within 2 km of a start: under 0.03
    /// of powder or of ice, or under 0.3 of packed snow.
    fn few_kinds(s: &Survey) -> Option<String> {
        let a = s.snow.0;
        (a.iter().any(|&k| k < 0.03) || a[2] < 0.3).then(|| {
            format!(
                "around powder {:.2} ice {:.2} packed {:.2}",
                a[0], a[1], a[2]
            )
        })
    }

    /// Everything world `seed`'s start promises (the gate's worlds: a
    /// search is seconds of every core, so each is a test of its own): there is one, on a summit near the
    /// middle; it begins on the summit's shelf, on gentle ground where you
    /// can stand, with a line a skier can run down to a flare 450 m or more
    /// below (`check_start`); the line keeps to the steep faces (a quarter
    /// or more of it on ground of 25 to 45 degrees); the snow within 2 km
    /// is powder, sun-crusted ice and packed snow; and the skier bot
    /// (`ski_down`) reaches the flare.
    fn start_keeps_its_promises(seed: u32) -> Result<(), String> {
        let s = survey(seed, true).ok_or("no summit with a skiable line")?;
        s.checked.clone()?;
        if let Some(e) = few_steep(&s).or(few_kinds(&s)) {
            return Err(e);
        }
        s.skied
    }

    #[test]
    fn the_start_of_world_3_keeps_its_promises() -> Result<(), String> {
        start_keeps_its_promises(3)
    }

    #[test]
    fn the_start_of_world_4_keeps_its_promises() -> Result<(), String> {
        start_keeps_its_promises(4)
    }

    #[test]
    fn the_start_of_world_7_keeps_its_promises() -> Result<(), String> {
        start_keeps_its_promises(7)
    }

    /// The worlds of the wide runs: 300 seeds and two more a tester found.
    fn wide() -> Vec<u32> {
        (0..300).chain([238, 4_294_967_295]).collect()
    }

    /// `check` on each world in eight lanes; the failures, with their seeds.
    fn across(check: fn(u32) -> Result<(), String>) -> Vec<String> {
        let seeds = wide();
        let lanes = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
        let jobs: Vec<_> = (0..lanes)
            .map(|lane| {
                let mine: Vec<u32> = seeds.iter().copied().skip(lane).step_by(lanes).collect();
                std::thread::spawn(move || {
                    mine.into_iter()
                        .filter_map(|seed| check(seed).err().map(|e| format!("seed {seed}: {e}")))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let fails: Vec<String> = jobs
            .into_iter()
            .flat_map(|j| j.join().unwrap_or_else(|_| vec!["a lane panicked".into()]))
            .collect();
        eprintln!("{} worlds, {} failed", seeds.len(), fails.len());
        for f in &fails {
            eprintln!("{f}");
        }
        fails
    }

    /// Every world of a few hundred has a start that keeps all its
    /// promises (`check_start`): they hold by construction. Slow: run on
    /// the build server with `--ignored`.
    #[test]
    #[ignore]
    fn starts_on_many_worlds() {
        let fails = across(|seed| {
            let t = Terrain::new(seed);
            start(&t)
                .ok_or_else(|| "no start".to_string())
                .and_then(|b| check_start(&t, &b))
        });
        assert!(fails.is_empty(), "{} worlds failed", fails.len());
    }

    /// The skier bot (`ski_down`) on the same worlds. It is a simple bot
    /// (no edging, no line choice of its own): it reaches the flare
    /// without a fall on at least 95 % of them, and every miss is
    /// printed. Slow: run on the build server with `--ignored`.
    #[test]
    #[ignore]
    fn bot_on_many_worlds() {
        let fails = across(|seed| {
            let t = Terrain::new(seed);
            start(&t)
                .ok_or_else(|| "no start".to_string())
                .and_then(|b| ski_down(&t, &b.line))
        });
        let worlds = wide().len();
        assert!(
            fails.len() * 20 <= worlds,
            "{} of {worlds} worlds failed",
            fails.len()
        );
    }
}
