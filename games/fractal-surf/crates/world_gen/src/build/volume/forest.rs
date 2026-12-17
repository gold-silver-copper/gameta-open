//! A forest filling all space, for the worlds of trees (`mega::branching`,
//! `mega::garden`, `mega::world_tree`'s canopy): what a visit grows; the
//! trees themselves are `forest.wgsl`'s.

use super::sdf;

/// A forest filling all space: in each cell of a grid `across` metres wide
/// and `tall` high, one tree grown by `growth` from the middle of the cell's
/// floor, a trunk `trunk` metres long (hung from the ceiling if `hang`, or
/// with limbs out of a heart at the middle every way if `heart`) -- each
/// tree cut to its cell, so the trees of a column stand crown to root. The
/// tips of its fourth generation are lamps: within `lamp` metres of one a
/// limb glows (0 for none).
///
/// Its sizes are metres before the visit's scale. The cells and the trees
/// are its layout (`Visit::layout`): a larger tree takes more limbs, so its
/// finest twigs, and the lamps at their tips, keep their authored size; the
/// lamps' glow is at the visit's scale alone.
#[derive(Clone, Copy, Debug)]
pub struct Forest {
    pub across: f32,
    pub tall: f32,
    pub trunk: f32,
    pub growth: sdf::Growth,
    pub hang: bool,
    pub heart: bool,
    pub lamp: f32,
}

impl Forest {
    pub fn varied(self, visit: &super::Visit, salt: u64) -> Self {
        let g = self.growth;
        let around = |k: u64, value: f32, lo: f32, hi: f32| visit.vary(salt + k, value, lo, hi);
        Self {
            across: self.across * around(1, 1.0, 0.85, 1.2),
            tall: self.tall * around(2, 1.0, 0.85, 1.2),
            trunk: self.trunk * around(3, 1.0, 0.85, 1.15),
            growth: sdf::Growth {
                spread: around(4, g.spread, g.spread * 0.75, g.spread * 1.25),
                ratio: around(5, g.ratio, g.ratio - 0.05, (g.ratio + 0.04).min(0.82)),
                girth: around(6, g.girth, g.girth * 0.75, g.girth * 1.35),
                twist: around(7, g.twist, g.twist * 0.5, g.twist * 1.5 + 0.2),
                ..g
            },
            ..self
        }
    }
}
