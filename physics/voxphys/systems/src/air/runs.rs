//! Where the hot layer can lie (contract §5.2): a layer column is an `n×n`
//! block of voxel columns of the still matter (`n = round(cell_m / s)`);
//! its open runs are the stretches where at least half the block is empty.
//! The top run, with no matter over it, is outside; each other is a storey
//! whose ceiling is the matter over it, cut from the top down into stacked
//! cells at most `stack_m` tall. Pipes join a cell to the cells of each
//! side column whose span overlaps its own, through the voxel faces open
//! across the boundary, and a stacked cell to the one over it.

use glam::{IVec2, IVec3};
use voxphys_matter::Object;

use crate::barrier::Barriers;

/// An open run of a layer column: voxel z `[lo, hi)`, and whether it is
/// outside (no matter over it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) lo: i32,
    pub(crate) hi: i32,
    pub(crate) outside: bool,
}

/// A pipe from a cell: its way (0 +x, 1 −x, 2 +y, 3 −y, 4 up), the cell it
/// reaches (none: outside), its opening (voxel z `[lo, hi)`) and its open
/// area (m²).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pipe {
    pub(crate) way: u8,
    pub(crate) to: Option<[i32; 3]>,
    pub(crate) lo: i32,
    pub(crate) hi: i32,
    pub(crate) area: f32,
}

/// Voxels a fire's base may lie in matter under the gas it burns in: a
/// pool's place, weighed over its films on floors a voxel apart (a spill
/// over a slab and the contents on it), falls inside the higher floor.
const BASE_RISE: i32 = 2;

/// The run of `runs` a fire based at voxel z `z` burns in, and the voxel z
/// in it its base is: the run holding it, or, its base in matter, the one
/// opening within `BASE_RISE` voxels over it.
pub(crate) fn fire_run(runs: &[Run], z: i32) -> Option<(Run, i32)> {
    let run = runs
        .iter()
        .copied()
        .find(|r| r.hi > z && r.lo <= z + BASE_RISE)?;
    Some((run, z.max(run.lo)))
}

/// What the layer reads as matter: the still matter and the barriers on it.
pub(crate) type Matter<'a> = (&'a Object, &'a Barriers);

/// The four sides, in order.
pub(crate) const SIDES: [IVec2; 4] = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y];

/// The layer's geometry over `object` (voxels `s`), blocks `n` voxels a
/// side, stacked cells at most `k` voxels tall.
#[derive(Clone, Copy)]
pub(crate) struct Grid {
    pub(crate) n: i32,
    pub(crate) k: i32,
}

impl Grid {
    /// The layer column of voxel `p`.
    pub(crate) fn column_of(&self, p: IVec3) -> IVec2 {
        IVec2::new(p.x.div_euclid(self.n), p.y.div_euclid(self.n))
    }

    /// The open runs of layer column `c`, lowest first.
    pub(crate) fn runs(&self, (object, walls): Matter<'_>, c: IVec2) -> Vec<Run> {
        let n = self.n;
        let mut filled: std::collections::BTreeMap<i32, i32> = Default::default();
        for dy in 0..n {
            for dx in 0..n {
                let (x, y) = (c.x * n + dx, c.y * n + dy);
                let mut column: Vec<i32> = object.column(x, y).map(|(z, _)| z).collect();
                column.extend_from_slice(walls.column(x, y));
                column.sort_unstable();
                column.dedup();
                for z in column {
                    *filled.entry(z).or_insert(0) += 1;
                }
            }
        }
        let half = n * n / 2;
        let shut: Vec<i32> = filled
            .into_iter()
            .filter(|(_, k)| *k > half)
            .map(|(z, _)| z)
            .collect();
        let mut runs = Vec::new();
        for pair in shut.windows(2) {
            if let [a, b] = pair
                && b - a > 1
            {
                runs.push(Run {
                    lo: a + 1,
                    hi: *b,
                    outside: false,
                });
            }
        }
        match shut.last() {
            Some(top) => runs.push(Run {
                lo: top + 1,
                hi: i32::MAX,
                outside: true,
            }),
            None => runs.push(Run {
                lo: i32::MIN,
                hi: i32::MAX,
                outside: true,
            }),
        }
        runs
    }

    /// The cells of `run` (voxel z spans `[lo, hi)`), top first.
    pub(crate) fn spans(&self, run: Run) -> impl Iterator<Item = (i32, i32)> + use<> {
        let (k, bottom) = (self.k, run.lo);
        let mut hi = if run.outside { run.lo } else { run.hi };
        std::iter::from_fn(move || {
            if hi <= bottom {
                return None;
            }
            let lo = (hi - k).max(bottom);
            // (A sliver under a stack's least height joins the cell above.)
            let lo = if lo - bottom < k / 2 { bottom } else { lo };
            let span = (lo, hi);
            hi = lo;
            Some(span)
        })
    }

    /// The cell (span) of `runs` holding voxel z `z`: its span and whether
    /// its run is outside.
    pub(crate) fn span_at(&self, runs: &[Run], z: i32) -> Option<((i32, i32), bool)> {
        let run = runs.iter().find(|r| r.lo <= z && z < r.hi)?;
        if run.outside {
            return Some(((run.lo, run.hi), true));
        }
        self.spans(*run)
            .find(|(lo, hi)| *lo <= z && z < *hi)
            .map(|s| (s, false))
    }

    /// Voxel faces open (both sides empty) across the boundary from layer
    /// column `a` to the one beside it along `side`, over voxel z
    /// `[lo, hi)`, times `s²` (m²), and the z extent they open over.
    pub(crate) fn open_area(
        &self,
        (object, walls): Matter<'_>,
        a: IVec2,
        side: usize,
        (lo, hi): (i32, i32),
    ) -> (f32, i32, i32) {
        let n = self.n;
        let s = object.voxel_m();
        let d = SIDES.get(side).copied().unwrap_or(IVec2::X);
        let (mut open, mut z0, mut z1) = (0u32, hi, lo);
        for i in 0..n {
            // (The voxel of `a` at the boundary, and the one across it.)
            let p = match side {
                0 => IVec2::new(a.x * n + n - 1, a.y * n + i),
                1 => IVec2::new(a.x * n, a.y * n + i),
                2 => IVec2::new(a.x * n + i, a.y * n + n - 1),
                _ => IVec2::new(a.x * n + i, a.y * n),
            };
            let q = p + d;
            for z in lo..hi {
                let empty = |v: IVec3| object.get(v).is_none() && !walls.holds(v);
                if empty(IVec3::new(p.x, p.y, z)) && empty(IVec3::new(q.x, q.y, z)) {
                    open += 1;
                    z0 = z0.min(z);
                    z1 = z1.max(z + 1);
                }
            }
        }
        (open as f32 * s * s, z0, z1)
    }

    /// The pipes of the cell of layer column `a` spanning `[lo, hi)` in
    /// `run`, beside columns' runs read through `runs_of`.
    pub(crate) fn pipes(
        &self,
        matter: Matter<'_>,
        (a, run, (lo, hi)): (IVec2, Run, (i32, i32)),
        runs_of: &mut dyn FnMut(IVec2) -> Vec<Run>,
    ) -> Vec<Pipe> {
        let mut pipes = Vec::new();
        for (side, d) in SIDES.iter().enumerate() {
            let b = a + *d;
            for r in runs_of(b) {
                let (o0, o1) = (lo.max(r.lo), hi.min(r.hi));
                if o0 >= o1 {
                    continue;
                }
                if r.outside {
                    let (area, z0, z1) = self.open_area(matter, a, side, (o0, o1));
                    if area > 0.0 {
                        pipes.push(Pipe {
                            way: side as u8,
                            to: None,
                            lo: z0,
                            hi: z1,
                            area,
                        });
                    }
                    continue;
                }
                for (bl, bh) in self.spans(r) {
                    let (p0, p1) = (o0.max(bl), o1.min(bh));
                    if p0 >= p1 {
                        continue;
                    }
                    let (area, z0, z1) = self.open_area(matter, a, side, (p0, p1));
                    if area > 0.0 {
                        let to = Some([b.x, b.y, bh]);
                        pipes.push(Pipe {
                            way: side as u8,
                            to,
                            lo: z0,
                            hi: z1,
                            area,
                        });
                    }
                }
            }
        }
        if hi < run.hi {
            // (The open top of a stacked cell, into the one over it.)
            let above = self.spans(run).find(|(l, _)| *l == hi);
            if let Some((_, top)) = above {
                let s = matter.0.voxel_m();
                let area = (self.n * self.n) as f32 * s * s;
                pipes.push(Pipe {
                    way: 4,
                    to: Some([a.x, a.y, top]),
                    lo: hi,
                    hi,
                    area,
                });
            }
        }
        pipes
    }
}
