//! The way around the map for a body: a half-metre grid of what a body
//! can stand in, read from the still matter's heights. Over each cell,
//! the top of what stands up to a person's height within a body's half
//! breadth of its middle: none, or no higher than a step, is open ground;
//! no higher than a vault goes over, low cover, crossed at the vault's
//! cost; higher, in the way. The tops are kept per voxel column and read
//! again where the still matter changes (`World::changes`: a hole knocked
//! through a wall is a way the next step). Paths are the cheapest over the
//! grid (A*), pulled straight where the grid says the way is open.

use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    sync::atomic::{AtomicBool, Ordering},
};

use glam::{IVec3, Vec2};
use rayon::prelude::*;
use voxphys::Owner;
use voxphys_matter::Object;

use crate::{map::VOXEL_M, world::World};

/// A cell's side (m).
pub const CELL_M: f32 = 0.5;
/// The most cells a search opens before giving up (a whole field's grid
/// is about 40,000: a way that is not there is given up on well before).
const SEARCH_LIMIT: usize = 12_000;
/// The most cells the bots' route searches open in one step, together
/// (about 75 ns each); a search that would go past it waits for a later
/// step.
const STEP_BUDGET: usize = 16_000;

/// What a route search found: a way, no way, or no time left this step.
#[derive(Debug, Clone, PartialEq)]
pub enum Routed {
    Way(Vec<Vec2>),
    NoWay,
    Later,
}

/// Tactical cover derived from the walking grid relative to a threat.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CoverKind {
    /// Adjacent to `Cell::Low` toward the threat: crouch to hide, stand to fire.
    Crouch,
    /// Adjacent to `Cell::Blocked` toward the threat with an open perpendicular
    /// peek edge: `lean` is `+1.0` (right) or `-1.0` (left) in body frame.
    Corner { lean: f32 },
    /// Adjacent to `Cell::Blocked` breaking line of sight with no immediate
    /// peek edge: shelter for reloading, bandaging, or fleeing a blast.
    Shelter,
}

/// A usable cover position on the walking grid.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CoverSpot {
    pub at: Vec2,
    pub kind: CoverKind,
}
/// How far either side of a straight way must be open too (m).
const CLEAR_M: f32 = 0.3;
/// A brick's side in voxels (the engine's).
const BRICK: i32 = 8;

/// How a cell stands in a body's way.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Cell {
    #[default]
    Open,
    Low,
    Blocked,
}

/// The heights the way is read by (m): what is no higher is stepped over
/// (`step_m`), vaulted (`vault_m`), or no matter to a body (over
/// `head_m`); how far a path keeps a body's middle from what is in its
/// way (`pad_m`); and what a vault costs a path, as open cells.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename = "NavMeasures")]
pub struct Reach {
    pub step_m: f32,
    pub vault_m: f32,
    pub head_m: f32,
    pub pad_m: f32,
    pub vault_cost: u32,
}

/// A route search's buffers, kept between searches: each search has its
/// number, and a cell's visit counts only when stamped with it.
#[derive(Debug, Default)]
#[derive(Clone)]
struct Search {
    visits: Vec<Visit>,
    /// Per-cell cached threat-LOS result for `route_flank` (`stamp == number`).
    los: Vec<(u32, bool)>,
    number: u32,
    open: BinaryHeap<Reverse<(u32, usize)>>,
}

#[derive(Debug, Clone, Copy)]
struct Visit {
    cost: u32,
    came: usize,
    stamp: u32,
}

impl Search {
    fn begin(&mut self, cells: usize) {
        if self.visits.len() != cells || self.number == u32::MAX {
            self.visits = vec![
                Visit {
                    cost: u32::MAX,
                    came: usize::MAX,
                    stamp: 0,
                };
                cells
            ];
            self.los = vec![(0, false); cells];
            self.number = 0;
        }
        self.number += 1;
        self.open.clear();
    }

    fn los_cached(&mut self, i: usize, compute: impl FnOnce() -> bool) -> bool {
        if let Some((stamp, exposed)) = self.los.get(i).copied()
            && stamp == self.number
        {
            return exposed;
        }
        let exposed = compute();
        if let Some(slot) = self.los.get_mut(i) {
            *slot = (self.number, exposed);
        }
        exposed
    }

    fn visit(&self, i: usize) -> Option<&Visit> {
        self.visits.get(i).filter(|v| v.stamp == self.number)
    }

    fn cost(&self, i: usize) -> u32 {
        self.visit(i).map_or(u32::MAX, |v| v.cost)
    }

    fn reach(&mut self, i: usize, cost: u32, came: usize) {
        if let Some(v) = self.visits.get_mut(i) {
            *v = Visit {
                cost,
                came,
                stamp: self.number,
            };
        }
    }
}

/// The grid: each voxel column's top (in voxels over the ground, up to a
/// person's height; 0 nothing), each cell as it stands, the heights it is
/// read by, and the generation of the still matter's changes read.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Nav {
    half: Vec2,
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
    /// The voxel columns' tops, from voxel column `origin` on.
    tops: Vec<u8>,
    origin: (i32, i32),
    span: (usize, usize),
    reach: Reach,
    seen: u64,
    /// Not saved: a restored grid's searches start from fresh buffers.
    #[serde(skip)]
    search: Search,
    /// Built at all (a world with no grid finds every way straight).
    built: bool,
    /// The cells route searches may still open this step.
    budget: usize,
    /// Monotonic counter bumped whenever destructive geometry changes flip any `Cell`.
    #[serde(default)]
    topology_rev: u32,
}

impl Nav {
    /// The grid over a field `half` wide each way, read from `still`.
    pub fn build(still: &Object, half: Vec2, reach: Reach, generation: u64) -> Self {
        let cols = (half.x * 2.0 / CELL_M).ceil().max(1.0) as usize;
        let rows = (half.y * 2.0 / CELL_M).ceil().max(1.0) as usize;
        let origin = (
            (-half.x / VOXEL_M).floor() as i32,
            (-half.y / VOXEL_M).floor() as i32,
        );
        let span = (
            (half.x * 2.0 / VOXEL_M).ceil() as usize + 1,
            (half.y * 2.0 / VOXEL_M).ceil() as usize + 1,
        );
        let mut nav = Self {
            half,
            cols,
            rows,
            cells: vec![Cell::Open; cols * rows],
            tops: vec![0; span.0 * span.1],
            origin,
            span,
            reach,
            seen: generation,
            search: Search::default(),
            built: true,
            budget: STEP_BUDGET,
            topology_rev: 0,
        };
        let head = nav.head_voxels();
        let keys: Vec<IVec3> = still
            .brick_keys()
            .filter(|k| k.z >= 0 && k.z * BRICK < head)
            .collect();
        let per_brick: Vec<(IVec3, [u8; (BRICK * BRICK) as usize])> = keys
            .par_iter()
            .filter_map(|&key| {
                let cells = still.brick_cells(key)?;
                let mut local = [0u8; (BRICK * BRICK) as usize];
                let z_base = key.z * BRICK;
                for (i, voxel) in (0i32..).zip(cells) {
                    if voxel.is_none() {
                        continue;
                    }
                    let z = z_base + i / (BRICK * BRICK);
                    if z < head {
                        let xy = (i % (BRICK * BRICK)) as usize;
                        if let Some(slot) = local.get_mut(xy) {
                            *slot = (*slot).max(u8::try_from(z + 1).unwrap_or(u8::MAX));
                        }
                    }
                }
                Some((key, local))
            })
            .collect();
        for (key, local) in per_brick {
            let bx = key.x * BRICK;
            let by = key.y * BRICK;
            for ly in 0..BRICK {
                for lx in 0..BRICK {
                    let v = local.get((lx + ly * BRICK) as usize).copied().unwrap_or(0);
                    if v > 0
                        && let Some(top) = nav.top_mut(bx + lx, by + ly)
                    {
                        *top = (*top).max(v);
                    }
                }
            }
        }
        nav.read((-half, half));
        nav
    }

    fn head_voxels(&self) -> i32 {
        ((self.reach.head_m / VOXEL_M).ceil() as i32).clamp(1, 127)
    }

    fn top_index(&self, x: i32, y: i32) -> Option<usize> {
        let (dx, dy) = (
            usize::try_from(x - self.origin.0).ok()?,
            usize::try_from(y - self.origin.1).ok()?,
        );
        (dx < self.span.0 && dy < self.span.1).then_some(dy * self.span.0 + dx)
    }

    fn top_mut(&mut self, x: i32, y: i32) -> Option<&mut u8> {
        let i = self.top_index(x, y)?;
        self.tops.get_mut(i)
    }

    fn top(&self, x: i32, y: i32) -> u8 {
        self.top_index(x, y)
            .and_then(|i| self.tops.get(i))
            .copied()
            .unwrap_or(0)
    }

    /// Monotonic counter bumped whenever any `Cell` changes after map build (e.g. a wall breach).
    pub fn topology_rev(&self) -> u32 {
        self.topology_rev
    }

    /// The cells whose middles lie between `lo` and `hi` read again from
    /// the columns' tops. Returns `true` if any cell transitioned state.
    fn read(&mut self, (lo, hi): (Vec2, Vec2)) -> bool {
        let ((c0, r0), (c1, r1)) = (self.cell_of(lo), self.cell_of(hi));
        let cols = self.cols;
        let reach = self.reach;
        let half = self.half;
        let origin = self.origin;
        let span = self.span;
        let tops = &self.tops;
        let pad = reach.pad_m;
        let top_m_at = |centre: Vec2| -> f32 {
            let a = ((centre - Vec2::splat(pad)) / VOXEL_M).floor().as_ivec2();
            let b = ((centre + Vec2::splat(pad)) / VOXEL_M).floor().as_ivec2();
            let x0 = (a.x - origin.0).max(0) as usize;
            let y0 = (a.y - origin.1).max(0) as usize;
            let x1 = ((b.x - origin.0).min(span.0 as i32 - 1)).max(-1);
            let y1 = ((b.y - origin.1).min(span.1 as i32 - 1)).max(-1);
            if x1 < x0 as i32 || y1 < y0 as i32 {
                return 0.0;
            }
            let (x1, y1) = (x1 as usize, y1 as usize);
            let mut best = 0u8;
            for y in y0..=y1 {
                let row = y * span.0;
                if let Some(slice) = tops.get(row + x0..=row + x1) {
                    for &t in slice {
                        if t > best {
                            best = t;
                        }
                    }
                }
            }
            f32::from(best) * VOXEL_M
        };
        let row_count = r1.saturating_sub(r0) + 1;
        let mut changed = false;
        if row_count >= 16 && (c1 - c0 + 1) >= 16 {
            let any = AtomicBool::new(false);
            let start = r0 * cols;
            let end = ((r1 + 1) * cols).min(self.cells.len());
            if let Some(slice) = self.cells.get_mut(start..end) {
                slice
                    .par_chunks_mut(cols)
                    .enumerate()
                    .for_each(|(dr, row)| {
                        let r = r0 + dr;
                        let mut row_changed = false;
                        for c in c0..=c1 {
                            let centre = Vec2::new(c as f32 + 0.5, r as f32 + 0.5) * CELL_M - half;
                            let top_m = top_m_at(centre);
                            let cell = if top_m <= reach.step_m {
                                Cell::Open
                            } else if top_m <= reach.vault_m {
                                Cell::Low
                            } else {
                                Cell::Blocked
                            };
                            if let Some(at) = row.get_mut(c)
                                && *at != cell
                            {
                                *at = cell;
                                row_changed = true;
                            }
                        }
                        if row_changed {
                            any.store(true, Ordering::Relaxed);
                        }
                    });
            }
            changed = any.load(Ordering::Relaxed);
        } else {
            for r in r0..=r1 {
                for c in c0..=c1 {
                    let centre = Vec2::new(c as f32 + 0.5, r as f32 + 0.5) * CELL_M - half;
                    let top_m = top_m_at(centre);
                    let cell = if top_m <= reach.step_m {
                        Cell::Open
                    } else if top_m <= reach.vault_m {
                        Cell::Low
                    } else {
                        Cell::Blocked
                    };
                    if let Some(at) = self.cells.get_mut(r * cols + c)
                        && *at != cell
                    {
                        *at = cell;
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    /// The grid brought up to the still matter's changes since it was last
    /// read: their columns' tops read again, then the cells over them.
    fn follow(&mut self, world_changes: &crate::world::Changes, still: &Object) {
        let generation = world_changes.generation();
        if generation == self.seen {
            return;
        }
        let boxes: Vec<(Vec2, Vec2)> = match world_changes.since(self.seen) {
            Some(changed) => changed.collect(),
            None => vec![(-self.half, self.half)],
        };
        self.seen = generation;
        let head = self.head_voxels();
        let mask = (1u128 << head) - 1;
        for (lo, hi) in boxes {
            let (vlo, vhi) = ((lo / VOXEL_M).floor(), (hi / VOXEL_M).ceil());
            for y in vlo.y as i32..=vhi.y as i32 {
                for x in vlo.x as i32..=vhi.x as i32 {
                    let bits = still.column_bits_from((x, y), 0, |_| true) & mask;
                    let top = 128 - bits.leading_zeros();
                    if let Some(t) = self.top_mut(x, y) {
                        *t = u8::try_from(top).unwrap_or(u8::MAX);
                    }
                }
            }
            let pad = Vec2::splat(self.reach.pad_m + CELL_M);
            if self.read((lo - pad, hi + pad)) {
                self.topology_rev = self.topology_rev.wrapping_add(1);
            }
        }
    }

    fn cell_of(&self, p: Vec2) -> (usize, usize) {
        let c = ((p.x + self.half.x) / CELL_M)
            .floor()
            .clamp(0.0, self.cols as f32 - 1.0);
        let r = ((p.y + self.half.y) / CELL_M)
            .floor()
            .clamp(0.0, self.rows as f32 - 1.0);
        (c as usize, r as usize)
    }

    fn centre(&self, (c, r): (usize, usize)) -> Vec2 {
        Vec2::new(c as f32 + 0.5, r as f32 + 0.5) * CELL_M - self.half
    }

    fn at(&self, (c, r): (usize, usize)) -> Cell {
        self.cells
            .get(r * self.cols + c)
            .copied()
            .unwrap_or(Cell::Blocked)
    }

    /// How the cell `p` lies in stands in a body's way (a point off the
    /// field: in the way).
    pub fn cell(&self, p: Vec2) -> Cell {
        if !self.built {
            return Cell::Open;
        }
        if p.x.abs() >= self.half.x || p.y.abs() >= self.half.y {
            return Cell::Blocked;
        }
        self.at(self.cell_of(p))
    }

    /// How high the still matter stands within a body's half breadth of
    /// `p` (m over the ground, up to the head's height the grid reads).
    pub fn top_m(&self, p: Vec2) -> f32 {
        let pad = self.reach.pad_m;
        let (lo, hi) = (((p - pad) / VOXEL_M).floor(), ((p + pad) / VOXEL_M).ceil());
        let mut top = 0u8;
        for y in lo.y as i32..hi.y as i32 {
            for x in lo.x as i32..hi.x as i32 {
                top = top.max(self.top(x, y));
            }
        }
        f32::from(top) * VOXEL_M
    }

    /// `p`'s place in `reachable`'s answer.
    pub fn index(&self, p: Vec2) -> usize {
        let (c, r) = self.cell_of(p);
        r * self.cols + c
    }

    /// Whether each cell can be walked to from `from`, by open ground or
    /// over low cover; a cell's answer is at its `index`.
    pub fn reachable(&self, from: Vec2) -> Vec<bool> {
        self.flood(from, |cell| cell != Cell::Blocked)
    }

    /// The same by open ground alone, with nothing to climb over.
    pub fn on_foot(&self, from: Vec2) -> Vec<bool> {
        self.flood(from, |cell| cell == Cell::Open)
    }

    fn flood(&self, from: Vec2, passes: impl Fn(Cell) -> bool) -> Vec<bool> {
        let mut seen = vec![false; self.cols * self.rows];
        let start = self
            .nearest_open(from)
            .unwrap_or_else(|| self.cell_of(from));
        let mut stack = vec![start];
        while let Some(cell) = stack.pop() {
            let i = cell.1 * self.cols + cell.0;
            if seen.get(i).copied().unwrap_or(true) || !passes(self.at(cell)) {
                continue;
            }
            if let Some(s) = seen.get_mut(i) {
                *s = true;
            }
            // Straight steps alone: a corner may be cut only where both its
            // sides are passed, and then two straight steps go there too.
            let straight = self.neighbours(cell).map(|(next, _)| next);
            stack.extend(straight.filter(|next| next.0 == cell.0 || next.1 == cell.1));
        }
        seen
    }

    /// Whether a body may stand at `p` (open ground or low cover).
    pub fn open(&self, p: Vec2) -> bool {
        self.cell(p) != Cell::Blocked
    }

    /// Whether the straight way from `a` to `b` crosses only open ground,
    /// a body's breadth of it: its middle and a line either side, so a way
    /// pulled straight does not clip a door's jamb or a wall's end.
    pub fn line_clear(&self, a: Vec2, b: Vec2) -> bool {
        let n = (a.distance(b) / (CELL_M * 0.2)).ceil().max(1.0) as u32;
        let side = (b - a).normalize_or_zero().perp() * CLEAR_M;
        [Vec2::ZERO, side, -side].into_iter().all(|off| {
            (0..=n).all(|i| self.cell(a.lerp(b, i as f32 / n as f32) + off) == Cell::Open)
        })
    }

    /// The open cell nearest `p` (of its cell or those about it): a body
    /// pressed to a wall belongs to the side it stands on, so the nearest
    /// to `p` itself of each ring's, not the ring's first.
    fn nearest_open(&self, p: Vec2) -> Option<(usize, usize)> {
        let cell = self.cell_of(p);
        (0..=4i32).find_map(|ring| {
            (-ring..=ring)
                .flat_map(|dc| (-ring..=ring).map(move |dr| (dc, dr)))
                .filter(|(dc, dr)| dc.abs() == ring || dr.abs() == ring)
                .filter_map(|(dc, dr)| {
                    let (c, r) = (cell.0 as i32 + dc, cell.1 as i32 + dr);
                    (c >= 0 && r >= 0 && (c as usize) < self.cols && (r as usize) < self.rows)
                        .then_some((c as usize, r as usize))
                })
                .filter(|n| self.at(*n) != Cell::Blocked)
                .min_by(|a, b| {
                    self.centre(*a)
                        .distance(p)
                        .total_cmp(&self.centre(*b).distance(p))
                })
        })
    }

    fn neighbours(
        &self,
        (c, r): (usize, usize),
    ) -> impl Iterator<Item = ((usize, usize), u32)> + '_ {
        const STEPS: [(i32, i32, u32); 8] = [
            (1, 0, 10),
            (-1, 0, 10),
            (0, 1, 10),
            (0, -1, 10),
            (1, 1, 14),
            (1, -1, 14),
            (-1, 1, 14),
            (-1, -1, 14),
        ];
        STEPS.into_iter().filter_map(move |(dc, dr, cost)| {
            let (nc, nr) = (c as i32 + dc, r as i32 + dr);
            if nc < 0 || nr < 0 || nc as usize >= self.cols || nr as usize >= self.rows {
                return None;
            }
            let next = (nc as usize, nr as usize);
            // No corner cut past what is in the way.
            let cut = dc != 0
                && dr != 0
                && (self.at((nc as usize, r)) == Cell::Blocked
                    || self.at((c, nr as usize)) == Cell::Blocked);
            match self.at(next) {
                Cell::Blocked => None,
                _ if cut => None,
                Cell::Low if self.at((c, r)) != Cell::Low => {
                    Some((next, cost.saturating_mul(self.reach.vault_cost)))
                }
                Cell::Low | Cell::Open => Some((next, cost)),
            }
        })
    }

    /// The cheapest way from `from` to `to` over the grid, as waypoints
    /// (the corners of the way pulled straight, then `to`); none if there
    /// is none within the search's limit. With no grid, straight there.
    pub fn path(&mut self, from: Vec2, to: Vec2) -> Option<Vec<Vec2>> {
        self.search(from, to, SEARCH_LIMIT, None).0
    }

    /// The way as `path` finds it, however far round: for a reader outside
    /// the game's step, which nothing waits on.
    pub fn whole_path(&mut self, from: Vec2, to: Vec2) -> Option<Vec<Vec2>> {
        self.search(from, to, usize::MAX, None).0
    }

    /// Whether no `Cell::Blocked` cell lies on the segment `a..b` on the
    /// walking grid (fast 2D LOS check for cover evaluation and flank routing).
    pub fn grid_los(&self, a: Vec2, b: Vec2) -> bool {
        if !self.built {
            return true;
        }
        let dist = a.distance(b);
        let n = (dist / CELL_M).ceil().max(1.0) as u32;
        for i in 1..n {
            let p = a.lerp(b, i as f32 / n as f32);
            if self.cell(p) == Cell::Blocked {
                return false;
            }
        }
        true
    }

    /// Evaluates whether `pos` offers tactical cover against `threat`:
    /// `CoverKind::Crouch` behind low cover, `CoverKind::Corner { lean }` at a
    /// solid wall corner with an open peek side (`+1.0` right, `-1.0` left), or
    /// `CoverKind::Shelter` behind solid cover breaking LOS.
    pub fn cover_at(&self, pos: Vec2, threat: Vec2) -> Option<CoverSpot> {
        if !self.built {
            return None;
        }
        let cell = self.cell_of(pos);
        if self.at(cell) != Cell::Open {
            return None;
        }
        let centre = self.centre(cell);
        let to = threat - centre;
        let dist = to.length();
        if dist < 1.0 {
            return None;
        }
        let forward = to / dist;
        let ahead = self.cell(centre + forward * (CELL_M * 1.1));
        if ahead == Cell::Blocked {
            // In body frame (`body::moves::lean`), `+1.0` leans right = `-forward.perp()`.
            let right = -forward.perp();
            let left = forward.perp();
            let peek_open = |side: Vec2| -> bool {
                // Check one cell out (0.5 m) and 1.7 cells out (0.85 m) so corners
                // remain detectable despite the 0.25 m nav wall-padding radius.
                [CELL_M, CELL_M * 1.7].into_iter().any(|reach| {
                    let p1 = centre + side * reach;
                    let p2 = p1 + forward * (CELL_M * 1.4);
                    self.cell(centre + side * CELL_M) == Cell::Open
                        && self.cell(p1) == Cell::Open
                        && self.cell(p2) != Cell::Blocked
                        && self.grid_los(p2, threat)
                })
            };
            let r_ok = peek_open(right);
            let l_ok = peek_open(left);
            let kind = match (r_ok, l_ok) {
                (true, false) => CoverKind::Corner { lean: 1.0 },
                (false, true) => CoverKind::Corner { lean: -1.0 },
                (true, true) => {
                    // Narrow pillar: prefer side with wider open clearance.
                    let r2 = self.cell(centre + right * (CELL_M * 2.0)) == Cell::Open;
                    CoverKind::Corner {
                        lean: if r2 { 1.0 } else { -1.0 },
                    }
                }
                (false, false) => CoverKind::Shelter,
            };
            return Some(CoverSpot { at: centre, kind });
        }
        if ahead == Cell::Low {
            return Some(CoverSpot {
                at: centre,
                kind: CoverKind::Crouch,
            });
        }
        // Also accept solid shelter when a wall within 2 cells breaks LOS.
        if !self.grid_los(centre, threat) {
            let blocked_near = [
                Vec2::X,
                Vec2::NEG_X,
                Vec2::Y,
                Vec2::NEG_Y,
                forward,
                forward * 2.0,
            ]
            .into_iter()
            .any(|d| self.cell(centre + d * CELL_M) == Cell::Blocked);
            if blocked_near {
                return Some(CoverSpot {
                    at: centre,
                    kind: CoverKind::Shelter,
                });
            }
        }
        None
    }

    /// Finds the best reachable cover spot within `radius_m` walking distance
    /// of `at` against `threat`, avoiding positions within 1.5 m of `claimed`.
    /// When `retreat` is true (reloading, bandaging, shaken, or fleeing a
    /// blast), prefers LOS-breaking shelter farther from `threat`; otherwise
    /// prefers peekable `Corner` or `Crouch` cover near `ideal_m`.
    pub fn cover_near(
        &mut self,
        at: Vec2,
        threat: Vec2,
        (radius_m, ideal_m, retreat): (f32, f32, bool),
        claimed: &[Vec2],
    ) -> Option<CoverSpot> {
        if !self.built {
            return None;
        }
        let start = self.nearest_open(at)?;
        let cols = self.cols;
        let max_cost = (radius_m / CELL_M * 10.0).max(10.0) as u32;
        let cur_threat_d = at.distance(threat);
        let mut search = std::mem::take(&mut self.search);
        search.begin(self.cells.len());
        let start_i = start.1 * cols + start.0;
        search.reach(start_i, 0, usize::MAX);
        search.open.push(Reverse((0, start_i)));
        let mut best: Option<(f32, CoverSpot)> = None;
        let mut expanded = 0usize;
        const COVER_LIMIT: usize = 360;
        while let Some(Reverse((g, i))) = search.open.pop() {
            if g > max_cost || expanded >= COVER_LIMIT {
                break;
            }
            if g > search.cost(i) {
                continue;
            }
            expanded += 1;
            let cell = (i % cols, i / cols);
            let centre = self.centre(cell);
            let taken = claimed.iter().any(|c| c.distance_squared(centre) < 2.25);
            if !taken && let Some(spot) = self.cover_at(centre, threat) {
                let walk_m = g as f32 * (CELL_M / 10.0);
                let d_threat = centre.distance(threat);
                let kind_score = match (retreat, spot.kind) {
                    (true, CoverKind::Shelter) => -3.0,
                    (true, CoverKind::Corner { .. }) => -2.2,
                    (true, CoverKind::Crouch) => -1.5,
                    (false, CoverKind::Corner { .. }) => -2.6,
                    (false, CoverKind::Crouch) => -2.4,
                    (false, CoverKind::Shelter) => 1.5,
                };
                let range_score = if retreat {
                    // Reward moving farther from the threat; penalize closing in.
                    (cur_threat_d - d_threat) * 0.8
                } else {
                    (d_threat - ideal_m).abs() * 0.3
                };
                let score = walk_m * 0.75 + kind_score + range_score;
                if best.is_none_or(|(b, _)| score < b) {
                    best = Some((score, spot));
                }
            }
            for (next, step) in self.neighbours(cell) {
                let through = g.saturating_add(step);
                if through <= max_cost && through < search.cost(next.1 * cols + next.0) {
                    let ni = next.1 * cols + next.0;
                    search.reach(ni, through, i);
                    search.open.push(Reverse((through, ni)));
                }
            }
        }
        self.search = search;
        best.map(|(_, s)| s)
    }

    /// A bot's route from `from` to `to`, as `path` finds it, within what
    /// is left of this step's budget: past it, `Later`.
    pub fn route(&mut self, from: Vec2, to: Vec2) -> Routed {
        self.route_weighted(from, to, None)
    }

    /// A threat-weighted flanking route from `from` to `to`: cells within
    /// 28 m of `threat` that have open grid LOS to `threat` incur an extra
    /// traversal cost `penalty`, steering flankers through side doors and
    /// cover instead of straight down the threat's sightline.
    pub fn route_flank(&mut self, from: Vec2, to: Vec2, threat: Vec2, penalty: u32) -> Routed {
        self.route_weighted(from, to, Some((threat, penalty)))
    }

    fn route_weighted(&mut self, from: Vec2, to: Vec2, flank: Option<(Vec2, u32)>) -> Routed {
        let cap = if flank.is_some() { 900 } else { SEARCH_LIMIT };
        let limit = cap.min(self.budget);
        let (way, opened) = self.search(from, to, limit, flank);
        self.budget = self.budget.saturating_sub(opened);
        match way {
            Some(way) => Routed::Way(way),
            None if opened >= limit && limit < cap => Routed::Later,
            None => Routed::NoWay,
        }
    }

    /// The search behind `path`, opening at most `limit` cells: its way,
    /// and how many cells it opened.
    fn search(
        &mut self,
        from: Vec2,
        to: Vec2,
        limit: usize,
        flank: Option<(Vec2, u32)>,
    ) -> (Option<Vec<Vec2>>, usize) {
        if !self.built {
            return (Some(vec![to]), 0);
        }
        let (Some(start), Some(goal)) = (self.nearest_open(from), self.nearest_open(to)) else {
            return (None, 0);
        };
        let cols = self.cols;
        let index = |(c, r): (usize, usize)| r * cols + c;
        let h = |(c, r): (usize, usize)| {
            let (dc, dr) = (c.abs_diff(goal.0) as u32, r.abs_diff(goal.1) as u32);
            10 * dc.max(dr) + 4 * dc.min(dr)
        };
        let mut search = std::mem::take(&mut self.search);
        search.begin(self.cells.len());
        search.reach(index(start), 0, usize::MAX);
        search.open.push(Reverse((h(start), index(start))));
        let mut opened = 0;
        let mut found = false;
        while let Some(Reverse((_, i))) = search.open.pop() {
            let cell = (i % cols, i / cols);
            if cell == goal {
                found = true;
                break;
            }
            opened += 1;
            if opened >= limit {
                break;
            }
            for (next, step) in self.neighbours(cell) {
                let ni = index(next);
                let base = search.cost(i).saturating_add(step);
                if base >= search.cost(ni) {
                    continue;
                }
                let extra = match flank {
                    Some((threat, penalty)) if penalty > 0 => {
                        let p = self.centre(next);
                        let exposed = p.distance_squared(threat) < 24.0 * 24.0
                            && search.los_cached(ni, || self.grid_los(p, threat));
                        if exposed { penalty } else { 0 }
                    }
                    _ => 0,
                };
                let through = base.saturating_add(extra);
                if through < search.cost(ni) {
                    search.reach(ni, through, i);
                    search
                        .open
                        .push(Reverse((through.saturating_add(h(next)), ni)));
                }
            }
        }
        let path = found.then(|| {
            let mut cells = Vec::new();
            let mut at = index(goal);
            while let Some(visit) = search.visit(at) {
                cells.push(self.centre((at % cols, at / cols)));
                at = visit.came;
            }
            cells.reverse();
            if flank.is_some() {
                // Keep flanking waypoints closer to cover (do not pull straight across threat LOS).
                self.pull_flank(from, &cells, to, flank)
            } else {
                self.pull(from, &cells, to)
            }
        });
        self.search = search;
        (path, opened)
    }

    /// Pulls a flanking path straight only where the shortcut stays covered.
    fn pull_flank(
        &self,
        from: Vec2,
        cells: &[Vec2],
        to: Vec2,
        flank: Option<(Vec2, u32)>,
    ) -> Vec<Vec2> {
        let Some((threat, _)) = flank else {
            return self.pull(from, cells, to);
        };
        let mut out = Vec::new();
        let mut anchor = from;
        let mut i = 0;
        while let Some(mut corner) = cells.get(i).copied() {
            while let Some(next) = cells.get(i + 1).copied().filter(|n| {
                self.line_clear(anchor, *n)
                    && (!self.grid_los(anchor.lerp(*n, 0.5), threat)
                        || self.grid_los(corner, threat))
            }) {
                corner = next;
                i += 1;
            }
            out.push(corner);
            anchor = corner;
            i += 1;
        }
        if self.open(to) {
            out.push(to);
        }
        out
    }

    /// The cells of a way pulled straight: from each corner, on to the
    /// farthest next cell the way to is open.
    fn pull(&self, from: Vec2, cells: &[Vec2], to: Vec2) -> Vec<Vec2> {
        let mut out = Vec::new();
        let mut anchor = from;
        let mut i = 0;
        while let Some(mut corner) = cells.get(i).copied() {
            while let Some(next) = cells
                .get(i + 1)
                .copied()
                .filter(|n| self.line_clear(anchor, *n))
            {
                corner = next;
                i += 1;
            }
            out.push(corner);
            anchor = corner;
            i += 1;
        }
        if self.open(to) {
            out.push(to);
        }
        out
    }
}

/// The grid built over the world's still matter (the field, `half` wide
/// each way).
pub fn build(world: &mut World, half: Vec2) {
    let reach = world.content.minds.nav;
    let generation = world.changes.generation();
    if let Some(still) = world.physics.object(Owner::Still) {
        world.nav = Nav::build(still, half, reach, generation);
    }
}

/// The derive stage's part: the grid follows the still matter's changes.
pub fn follow(world: &mut World) {
    let World {
        nav,
        changes,
        physics,
        ..
    } = world;
    nav.budget = STEP_BUDGET;
    if !nav.built {
        return;
    }
    if let Some(still) = physics.object(Owner::Still) {
        nav.follow(changes, still);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank_nav(cols: usize, rows: usize) -> Nav {
        Nav {
            built: true,
            half: Vec2::new(cols as f32 * CELL_M * 0.5, rows as f32 * CELL_M * 0.5),
            cols,
            rows,
            cells: vec![Cell::Open; cols * rows],
            tops: Vec::new(),
            origin: (0, 0),
            span: (0, 0),
            reach: Reach {
                step_m: 0.3,
                vault_m: 1.05,
                head_m: 2.0,
                pad_m: 0.25,
                vault_cost: 5,
            },
            seen: 0,
            budget: STEP_BUDGET,
            topology_rev: 0,
            search: Search::default(),
        }
    }

    fn set_cell(nav: &mut Nav, p: Vec2, cell: Cell) {
        let (c, r) = nav.cell_of(p);
        nav.cells[r * nav.cols + c] = cell;
    }

    /// A way on foot climbs nothing, not even a corner: two open squares
    /// that touch at a corner between two low walls are reached from one
    /// another over the walls and not on foot; with either wall gone, both.
    #[test]
    fn on_foot_never_cuts_between_two_low_walls() {
        let [here, there] = [Vec2::new(-0.25, -0.25), Vec2::new(0.25, 0.25)];
        let [a, b] = [Vec2::new(-0.25, 0.25), Vec2::new(0.25, -0.25)];
        let mut nav = blank_nav(2, 2);
        set_cell(&mut nav, a, Cell::Low);
        set_cell(&mut nav, b, Cell::Low);
        let at = nav.index(there);
        assert!(nav.reachable(here)[at] && !nav.on_foot(here)[at]);
        set_cell(&mut nav, b, Cell::Open);
        assert!(nav.reachable(here)[at] && nav.on_foot(here)[at]);
        // Nor does anybody cut past what cannot be climbed at all.
        set_cell(&mut nav, a, Cell::Blocked);
        set_cell(&mut nav, b, Cell::Blocked);
        assert!(!nav.reachable(here)[at] && !nav.on_foot(here)[at]);
    }

    #[test]
    fn cover_at_detects_low_cover_and_corner_lean_sign() {
        let mut nav = blank_nav(40, 40);
        // Low cover barrier along x = 0.0, threat at +X (6, 0).
        for y in -2..=2 {
            set_cell(&mut nav, Vec2::new(0.25, y as f32 * 0.5), Cell::Low);
        }
        let behind_low = nav
            .cover_at(Vec2::new(-0.25, 0.25), Vec2::new(6.0, 0.25))
            .expect("behind low cover");
        assert_eq!(behind_low.kind, CoverKind::Crouch);

        // Tall solid wall at x = 0.25 blocking y >= 0.0 (open to the RIGHT = -Y when facing +X).
        let mut nav = blank_nav(40, 40);
        for y in 0..=6 {
            set_cell(
                &mut nav,
                Vec2::new(0.25, y as f32 * 0.5 + 0.25),
                Cell::Blocked,
            );
        }
        let right_open = nav
            .cover_at(Vec2::new(-0.25, 0.25), Vec2::new(6.0, 0.25))
            .expect("corner with right open");
        assert_eq!(right_open.kind, CoverKind::Corner { lean: 1.0 });

        // Tall solid wall at x = 0.25 blocking y <= 0.0 (open to the LEFT = +Y when facing +X).
        let mut nav = blank_nav(40, 40);
        for y in -6..=0 {
            set_cell(
                &mut nav,
                Vec2::new(0.25, y as f32 * 0.5 - 0.25),
                Cell::Blocked,
            );
        }
        let left_open = nav
            .cover_at(Vec2::new(-0.25, -0.25), Vec2::new(6.0, -0.25))
            .expect("corner with left open");
        assert_eq!(left_open.kind, CoverKind::Corner { lean: -1.0 });
    }

    #[test]
    fn route_flank_prefers_covered_corridor_over_exposed_shortcut() {
        let mut nav = blank_nav(40, 40);
        // Threat stands at (6, 0). A long solid shielding wall runs along y = -1.5
        // from x = -4 to x = 4, shielding the southern corridor (y = -3.0) from threat LOS.
        for xi in -8..=8 {
            set_cell(&mut nav, Vec2::new(xi as f32 * 0.5, -1.25), Cell::Blocked);
        }
        let from = Vec2::new(-5.0, -0.25);
        let to = Vec2::new(5.0, -2.5);
        let threat = Vec2::new(6.0, 0.5);

        let direct = match nav.route(from, to) {
            Routed::Way(w) => w,
            other => panic!("direct route failed: {other:?}"),
        };
        let flank = match nav.route_flank(from, to, threat, 50) {
            Routed::Way(w) => w,
            other => panic!("flank route failed: {other:?}"),
        };
        let exposed_len = |pts: &[Vec2]| -> f32 {
            let mut total = 0.0;
            let mut prev = from;
            for &next in pts {
                let seg = prev.distance(next);
                let steps = (seg / 0.5).ceil().max(1.0) as u32;
                let ds = seg / steps as f32;
                for s in 0..steps {
                    let mid = prev.lerp(next, (s as f32 + 0.5) / steps as f32);
                    if nav.grid_los(mid, threat) {
                        total += ds;
                    }
                }
                prev = next;
            }
            total
        };
        let exposed_direct = exposed_len(&direct);
        let exposed_flank = exposed_len(&flank);
        assert!(
            exposed_flank < exposed_direct,
            "flank should expose less path length than direct ({exposed_flank:.1} m vs {exposed_direct:.1} m)"
        );
        // The flank path should dip below the shielding wall (y < -1.5).
        assert!(
            flank.iter().any(|p| p.y < -1.5),
            "expected flank path to use shielded southern corridor: {flank:?}"
        );
    }
}
