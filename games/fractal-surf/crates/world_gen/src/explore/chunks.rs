//! The world in chunks, built round the player.
//!
//! An octree over all of space: a chunk splits into eight finer ones while
//! the player is nearer it than `REFINE` of its side, so the cells are
//! smallest round the player and double with each step out. A chunk is
//! meshed on the GPU (`service::WorldService::mesh`) in its own frame, its
//! corner at zero; its lattice is whole cells from the world's origin, so
//! chunks of one level, or of two whose cells nest, meet without a crack.

use glam::{DVec3, IVec3};
use crate::art::ColoredMesh;

/// The finest cell, metres: level `k`'s is this times `2^k`.
pub const FINEST_CELL: f32 = 2.0;

/// Cells along a chunk's side.
pub const CHUNK_CELLS: u32 = 16;

/// The octree's levels: its roots are the coarsest, 256 m a side.
pub const LEVELS: u8 = 4;

/// The coarsest level built: a root within `VIEW` is always nearer than
/// `REFINE` of its side, so every root splits and its own level is never
/// meshed. The cells built are 2, 4 and 8 m.
pub const COARSEST: u8 = LEVELS - 2;

/// How near the player a chunk must be, in its own sides, to split.
pub const REFINE: f64 = 2.0;

/// How far from the player chunks are built at all, metres: well past the
/// hook's reach (`build::HOOK_REACH`), so everything a player can touch is
/// meshed and solid. Past it the far pass marches the same field on the
/// GPU (`game::rendering::far`).
pub const VIEW: f64 = 500.0;

/// The side of the octree's roots, metres. Chunks stand in every root
/// within `VIEW` of the player, all of it tiled: the far pass draws the
/// world's own solid only outside them.
pub fn root_side() -> f64 {
    ChunkKey {
        level: LEVELS - 1,
        at: IVec3::ZERO,
    }
    .side()
}

/// The cell of the chunk standing at `p` among those [`wanted`] round
/// `focus`, metres: the coarsest chunk holding `p` that is not near enough
/// the focus to split. Past the chunks, the coarsest built, as at their
/// edge. The world's field is asked at it wherever it must match what the
/// chunks draw: `chunk_cell` in `world.wgsl` is this rule on the GPU.
pub fn cell_at(focus: DVec3, p: DVec3) -> f32 {
    (0..=COARSEST)
        .rev()
        .map(|level| ChunkKey::holding(p, level))
        .find(|key| key.distance(focus) >= REFINE * key.side())
        .map_or(FINEST_CELL, ChunkKey::cell)
}

/// A chunk: its level and its index on that level's grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkKey {
    pub level: u8,
    pub at: IVec3,
}

impl ChunkKey {
    /// The chunk of `level` holding `p`.
    pub fn holding(p: DVec3, level: u8) -> Self {
        let side = Self {
            level,
            at: IVec3::ZERO,
        }
        .side();
        Self {
            level,
            at: (p / side).floor().as_ivec3(),
        }
    }

    /// Every chunk of `level` from the one holding `lo` to the one holding
    /// `hi`: x outermost, z innermost. Empty when `level >= LEVELS`.
    pub fn spanning(lo: DVec3, hi: DVec3, level: u8) -> impl Iterator<Item = Self> {
        let bounds =
            (level < LEVELS).then(|| (Self::holding(lo, level).at, Self::holding(hi, level).at));
        bounds.into_iter().flat_map(move |(k0, k1)| {
            let (ys, zs) = (k0.y..=k1.y, k0.z..=k1.z);
            (k0.x..=k1.x)
                .flat_map(move |x| ys.clone().map(move |y| (x, y)))
                .flat_map(move |(x, y)| zs.clone().map(move |z| IVec3::new(x, y, z)))
                .map(move |at| Self { level, at })
        })
    }

    pub fn cell(self) -> f32 {
        FINEST_CELL * f32::from(1u16 << self.level)
    }

    pub fn side(self) -> f64 {
        f64::from(self.cell()) * f64::from(CHUNK_CELLS)
    }

    /// The chunk's least corner in the world.
    pub fn corner(self) -> DVec3 {
        self.at.as_dvec3() * self.side()
    }

    pub fn centre(self) -> DVec3 {
        self.corner() + DVec3::splat(self.side() * 0.5)
    }

    /// How far `p` is from the chunk's box, metres (0 inside).
    pub fn distance(self, p: DVec3) -> f64 {
        let min = self.corner();
        let max = min + DVec3::splat(self.side());
        (min - p).max(p - max).max(DVec3::ZERO).length()
    }

    /// The eight chunks of the next level down.
    pub fn children(self) -> impl Iterator<Item = Self> {
        let level = self.level.saturating_sub(1);
        let base = self.at * 2;
        (0..8).map(move |i| Self {
            level,
            at: base + IVec3::new(i & 1, (i >> 1) & 1, (i >> 2) & 1),
        })
    }

    /// The chunk of `level` (at least this one's) holding this one.
    pub fn ancestor(self, level: u8) -> Self {
        let shift = u32::from(level.saturating_sub(self.level));
        Self {
            level: level.max(self.level),
            at: IVec3::new(self.at.x >> shift, self.at.y >> shift, self.at.z >> shift),
        }
    }

    /// Whether `other` lies within this chunk's box.
    pub fn holds(self, other: Self) -> bool {
        other.level <= self.level && other.ancestor(self.level) == self
    }
}

/// The chunks to stand round `player`, nearest first.
pub fn wanted(player: DVec3) -> Vec<ChunkKey> {
    let top = LEVELS - 1;
    let side = ChunkKey {
        level: top,
        at: IVec3::ZERO,
    }
    .side();
    let reach = crate::num::floor_i32_f64((VIEW / side).ceil()) + 1;
    let home = (player / side).floor().as_ivec3();
    let mut out = Vec::new();
    let mut stack: Vec<ChunkKey> = Vec::new();
    for x in -reach..=reach {
        for y in -reach..=reach {
            for z in -reach..=reach {
                let key = ChunkKey {
                    level: top,
                    at: home + IVec3::new(x, y, z),
                };
                if key.distance(player) <= VIEW {
                    stack.push(key);
                }
            }
        }
    }
    while let Some(key) = stack.pop() {
        if key.level > 0 && key.distance(player) < REFINE * key.side() {
            stack.extend(key.children());
        } else {
            out.push(key);
        }
    }
    out.sort_by(|a, b| a.distance(player).total_cmp(&b.distance(player)));
    out
}

/// A built chunk: its mesh in its own frame, about its centre.
pub struct BuiltChunk {
    pub key: ChunkKey,
    /// `None` for a chunk with no surface in it.
    pub mesh: Option<ColoredMesh>,
    /// The region most of its surface is painted by: what it is drawn as.
    pub region: Option<std::sync::Arc<super::map::Region>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The chunks round a point tile space without gaps or overlaps near
    /// it, and are finest where it stands.
    #[test]
    fn the_chunks_round_the_player_nest() {
        let player = DVec3::new(12_345.6, -789.0, 40_321.9);
        let chunks = wanted(player);
        let finest = chunks.iter().map(|c| c.level).min().unwrap_or(LEVELS);
        assert_eq!(finest, 0);
        let here = chunks.iter().filter(|c| c.distance(player) == 0.0).count();
        assert_eq!(here, 1, "one chunk holds the player");
        for (i, a) in chunks.iter().enumerate() {
            for b in chunks.iter().skip(i + 1) {
                assert!(!a.holds(*b) && !b.holds(*a), "{a:?} overlaps {b:?}");
            }
        }
        assert!(chunks.len() < 6_000, "{} chunks", chunks.len());
    }

    /// `cell_at` is the cell of the wanted chunk holding a point, wherever
    /// it falls among them, and the coarsest built past them.
    #[test]
    fn the_cell_rule_is_what_is_built() {
        let focus = DVec3::new(-3_071.3, 517.9, 88_064.2);
        let chunks = wanted(focus);
        let mut draws = seed::Rng::new(0x2545_F491);
        let mut unit = || f64::from(draws.bipolar());
        let coarsest = ChunkKey::holding(focus, COARSEST).cell();
        for _ in 0..600 {
            let p = focus + DVec3::new(unit(), unit(), unit()) * 900.0;
            let holder = chunks.iter().find(|key| key.holds(ChunkKey::holding(p, 0)));
            let want = holder.map_or(coarsest, |key| key.cell());
            assert_eq!(cell_at(focus, p), want, "at {p}, held by {holder:?}");
        }
        assert!(chunks.iter().all(|key| key.level <= COARSEST));
    }

    #[test]
    fn spanning_rejects_invalid_levels_and_includes_endpoints() {
        for bad in [LEVELS, 16, u8::MAX] {
            assert_eq!(ChunkKey::spanning(DVec3::ZERO, DVec3::ZERO, bad).count(), 0);
        }
        let lo = DVec3::new(-1.0, 0.0, 10.0);
        let hi = DVec3::new(40.0, 32.0, 10.0);
        let span: Vec<_> = ChunkKey::spanning(lo, hi, 0).collect();
        assert!(span.contains(&ChunkKey::holding(lo, 0)));
        assert!(span.contains(&ChunkKey::holding(hi, 0)));
    }
}
