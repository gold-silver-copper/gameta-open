//! The trees of the country, each of its own kind by where it grows:
//! spreading oaks, birches and beeches in the lowland woods and meadows;
//! tiered pines in the woods of the uplands and the mountains' flanks;
//! willows on the banks; cypresses in file by vineyards, orchards,
//! shrines and roads; fruit trees in the orchards' rows; and on the
//! heath trees bent by the wind, and here and there a dead one.
//!
//! A tree's trunk is solid; its crown is drawn only (a walker passes
//! under and through leaves). Every colour is a face's own (`Vertex.tint`),
//! pressed to the palette with everything else.

use super::shapes::{Top, Turn};
use super::{Ground, Props, Root, WIND, deepest};
use crate::land::{self, Cover, Land, Place};
use glam::{Vec2, Vec3};
use gothic::stone::{Builder, mat};
use ::world::scatter::{Scatter, Spot};
use std::f32::consts::TAU;

/// Metres between trees in a wood (and an orchard's rows), and the
/// salt of their scatter.
pub(crate) const GROVE: f32 = 6.4;
const SALT: u64 = 0x7ee5;
/// A willow grows on dry ground this near the water's edge.
const BANK: f32 = 22.0;
/// A pine may stand in a wood from this height up, and above
/// `PINES` over it nearly every tree of a wood is one.
const UPLAND: f32 = 45.0;
const PINES: f32 = 100.0;
/// A cypress stands this near a vineyard, an orchard, a shrine or a
/// monastery, and a road's poplar this far beyond its crown from the
/// road's edge.
const BESIDE: std::ops::Range<f32> = 1.0..9.0;
const WAYSIDE: std::ops::Range<f32> = 1.0..7.0;
/// The widest a trunk's foot is from its middle, and the deepest it is
/// sunk under the ground there.
const FOOT: f32 = 0.6;
const DEEP: f32 = deepest(FOOT);
/// A tree of the heath: how far its crown is blown beyond its trunk's
/// head and how wide its widest ring is (both by its crown's radius),
/// and how much longer that crown is than wide.
const BLOWN: f32 = 0.45;
const SPREAD: f32 = 0.8;
const LONG: f32 = 1.3;
/// A dead tree's bough: how far it leans a metre, and its length (by
/// the tree's size).
const BOUGH: f32 = 0.7;
const STUB: f32 = 1.1;

/// What kind of tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Species {
    Oak,
    Pine,
    Birch,
    Beech,
    Willow,
    Cypress,
    /// An orchard's tree, in blossom or in fruit.
    Fruit,
    /// A tree of the heath, bent by the wind.
    Gnarled,
    /// A dead tree, bare.
    Snag,
}

/// A tree of the country: where it stands, its kind, and its own draws
/// (its size, its turn, its colour among its kind's).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tree {
    pub at: Vec2,
    pub species: Species,
    /// It stands only where a road passes near.
    wayside: bool,
    size: f32,
    pub turn: f32,
    tone: f32,
}

/// A wood's tree at height `h`: the higher, the more pines.
fn of_the_wood(h: f32, pick: f32, mix: f32) -> Species {
    let up = ((h - UPLAND) / PINES).clamp(0.0, 1.0);
    if h > UPLAND && pick < 0.3 + 0.62 * up {
        Species::Pine
    } else if mix < 0.5 {
        Species::Oak
    } else if mix < 0.74 {
        Species::Birch
    } else {
        Species::Beech
    }
}

/// Whether `p` is beside a place cypresses are planted round.
fn beside(land: &Land, p: Vec2) -> bool {
    land.works(land::tile_of(p)).sites.iter().any(|s| {
        matches!(
            s.place,
            Place::Vineyard | Place::Orchard | Place::Shrine | Place::Monastery
        ) && BESIDE.contains(&s.outside(p))
    })
}

/// The tree of grove cell `(qi, qj)` (cells of [`GROVE`] metres from the
/// world's middle), if the land's cover has one there: a wood thick, an
/// orchard in rows, here and there one in a meadow or on the heath, a
/// file of them by a vineyard (and by a road: `wayside`, which
/// [`standing`] keeps only there).
pub(crate) fn seedling(land: &Land, qi: i32, qj: i32) -> Option<Tree> {
    let groves = Scatter::new(land.seed, SALT, GROVE);
    let Spot {
        at: wild, mut dice, ..
    } = groves.spot(qi, qj);
    let roll = dice.unit();
    let size = dice.range(0.75, 1.25);
    let turn = dice.range(0.0, TAU);
    let (pick, mix, tone) = (dice.unit(), dice.unit(), dice.unit());
    let (cover, s) = land.growth(wild);
    let banked = s.wet.edge < BANK;
    let open = matches!(cover, Cover::Meadow | Cover::Field);
    let grown = |at: Vec2, species: Species, wayside: bool| {
        Some(Tree {
            at,
            species,
            wayside,
            size,
            turn,
            tone,
        })
    };
    match cover {
        Cover::Forest if roll < 0.8 => {
            let species = if banked && pick < 0.6 {
                Species::Willow
            } else {
                of_the_wood(s.h, pick, mix)
            };
            return grown(wild, species, false);
        }
        Cover::Meadow | Cover::Field if banked && roll < 0.1 => {
            return grown(wild, Species::Willow, false);
        }
        Cover::Meadow | Cover::Field if roll < 0.012 => {
            let species = [Species::Oak, Species::Birch, Species::Beech]
                .get((mix * 3.0) as usize)
                .copied()
                .unwrap_or(Species::Oak);
            return grown(wild, species, false);
        }
        Cover::Marsh if roll < 0.05 => return grown(wild, Species::Willow, false),
        Cover::Heath if roll < 0.05 => {
            let species = if pick < 0.72 {
                Species::Gnarled
            } else {
                Species::Snag
            };
            return grown(wild, species, false);
        }
        _ => {}
    }
    let row = groves.square(qi, qj).centre();
    if land.cover(row) == Cover::Orchard {
        return grown(row, Species::Fruit, false);
    }
    if open && roll < 0.3 {
        // (By a road they stand further apart.)
        let wayside = !beside(land, wild);
        if !wayside || roll < 0.16 {
            return grown(wild, Species::Cypress, wayside);
        }
    }
    None
}

/// A kind's measures at size 1: its trunk's height under its crown, its
/// crown's radius and its crown's height.
fn measures(species: Species) -> (f32, f32, f32) {
    match species {
        Species::Oak => (2.0, 2.9, 4.2),
        Species::Pine => (2.2, 2.0, 7.4),
        Species::Birch => (2.6, 1.6, 4.4),
        Species::Beech => (2.3, 2.3, 5.0),
        Species::Willow => (2.3, 2.9, 3.0),
        Species::Cypress => (0.7, 0.95, 7.6),
        Species::Fruit => (1.3, 1.6, 2.2),
        Species::Gnarled => (1.5, 1.6, 1.6),
        Species::Snag => (4.2, 0.5, 0.0),
    }
}

impl Tree {
    /// Its trunk's height, its crown's radius and its crown's height.
    fn sizes(&self) -> (f32, f32, f32) {
        let (trunk, r, tall) = measures(self.species);
        (trunk * self.size, r * self.size, tall * self.size)
    }

    /// How far its crown's middle stands off its trunk's foot (a willow
    /// leans; the wind bends a tree of the heath).
    fn lean(&self) -> Vec2 {
        match self.species {
            Species::Willow => Vec2::from_angle(self.turn) * 0.16,
            Species::Gnarled | Species::Snag => (WIND + Vec2::from_angle(self.turn) * 0.35) * 0.3,
            _ => Vec2::ZERO,
        }
    }

    /// Its trunk's radius, and how many times wider its foot is.
    fn girth(&self) -> (f32, f32) {
        let (thick, thin, flare) = match self.species {
            Species::Oak => (0.2, 0.08, 1.7),
            Species::Pine => (0.13, 0.07, 1.0),
            Species::Birch => (0.09, 0.05, 1.0),
            Species::Beech => (0.15, 0.07, 1.3),
            Species::Willow => (0.19, 0.08, 1.4),
            Species::Cypress => (0.1, 0.05, 1.0),
            Species::Fruit => (0.11, 0.06, 1.0),
            Species::Gnarled => (0.13, 0.07, 1.5),
            Species::Snag => (0.15, 0.07, 1.3),
        };
        (thick * self.size + thin, flare)
    }

    /// The trunk's turned shape and bottom-ring radius, shared by seating
    /// and building so every emitted foot corner is checked against ground.
    pub(super) fn stem(&self) -> (Turn, f32) {
        let (w, flare) = self.girth();
        (
            Turn::of(4, self.turn).lean(self.lean()).top(Top::Open),
            w * flare,
        )
    }

    /// How far its trunk is from where it stands (`at`) from its buried
    /// foot up to the ground, however deep that foot is sunk.
    fn foot(&self) -> f32 {
        let (w, flare) = self.girth();
        self.lean().length() * DEEP + w * flare
    }

    /// How far anything of it, trunk or crown, is from where it stands
    /// (`at`), however deep its foot is sunk ([`DEEP`] at most): its
    /// trunk leans from its buried foot, so its head stands off by its
    /// lean over all that height, and its crown reaches from there.
    pub fn reach(&self) -> f32 {
        let (trunk, r, _) = self.sizes();
        let (w, flare) = self.girth();
        let lean = self.lean().length();
        // (A leaning trunk ends half a metre over its crown's foot at most.)
        let stem = lean * (DEEP + trunk + 0.5) + w * flare;
        let head = lean * (DEEP + trunk);
        let crown = match self.species {
            Species::Gnarled => head + r * (BLOWN + SPREAD * LONG),
            Species::Snag => lean * (DEEP + trunk * 0.55) + (BOUGH * STUB * self.size).max(w),
            _ => head + r,
        };
        stem.max(crown)
    }

    /// One of its kind's colours, by its own draw.
    fn tone<const N: usize>(&self, of: [[u8; 3]; N]) -> [u8; 3] {
        of.get(((self.tone * N as f32) as usize).min(N.saturating_sub(1)))
            .copied()
            .unwrap_or([255; 3])
    }

    /// Its bark's and its leaves' colours.
    pub(crate) fn colours(&self) -> ([u8; 3], [u8; 3]) {
        match self.species {
            // Deep and mid olive.
            Species::Oak => (
                [98, 72, 52],
                self.tone([[52, 96, 50], [72, 116, 54], [60, 104, 44]]),
            ),
            // Dark bark under the deep green of conifers.
            Species::Pine => ([64, 46, 40], self.tone([[30, 72, 50], [38, 84, 56]])),
            // Pale bark; spring green, or gold in its turning.
            Species::Birch => (
                [216, 206, 190],
                self.tone([[150, 190, 88], [226, 172, 62], [176, 200, 96]]),
            ),
            // Warm bark; russet, ochre and copper.
            Species::Beech => (
                [142, 104, 72],
                self.tone([[178, 92, 44], [214, 148, 56], [150, 110, 48]]),
            ),
            // Silvery sage.
            Species::Willow => ([104, 86, 64], self.tone([[150, 178, 138], [136, 166, 124]])),
            Species::Cypress => ([84, 62, 48], self.tone([[28, 66, 40], [34, 76, 46]])),
            // Blossom, rose and white, or a warm leaf over fruit.
            Species::Fruit => (
                [110, 80, 58],
                self.tone([
                    [228, 168, 188],
                    [240, 226, 214],
                    [128, 164, 72],
                    [156, 172, 66],
                ]),
            ),
            Species::Gnarled => ([92, 78, 66], self.tone([[92, 112, 62], [112, 118, 58]])),
            Species::Snag => ([158, 150, 140], [158, 150, 140]),
        }
    }

    /// Builds it on its foot `root`: its trunk into `trunks` (solid),
    /// its crown into `crowns`.
    fn build(&self, root: Root, trunks: &mut Builder, crowns: &mut Builder) {
        let (trunk, r, tall) = self.sizes();
        let (size, turn) = (self.size, self.turn);
        let (w, flare) = self.girth();
        let (bark, leaf) = self.colours();
        let foot = root.base;
        // (Heights over the ground.)
        let up = |y: f32| y + root.up;
        trunks.of(mat::WOOD).tinted(bark);
        crowns.of(mat::LEAF).tinted(leaf);
        let (stem, _) = self.stem();
        let crown = Turn::of(5, turn + 0.4).twist(0.2).under();
        let head = stem.axis(foot, up(trunk));
        match self.species {
            Species::Oak => {
                // A thick trunk flared at its foot; a broad crown in two
                // tiers, the upper narrower and turned.
                stem.build(
                    trunks,
                    foot,
                    &[(0.0, w * flare), (up(0.45), w), (up(trunk + 0.5), w * 0.85)],
                );
                crown.build(
                    crowns,
                    head,
                    &[(0.0, r * 0.5), (tall * 0.26, r), (tall * 0.5, r * 0.94)],
                );
                Turn::of(5, turn + 1.1).top(Top::Point(tall)).build(
                    crowns,
                    head,
                    &[(tall * 0.46, r * 0.72), (tall * 0.74, r * 0.6)],
                );
            }
            Species::Pine => {
                // A tall straight trunk; three cones one over another,
                // the skirt wide, the spire narrow.
                stem.build(trunks, foot, &[(0.0, w), (up(trunk + tall * 0.5), w * 0.6)]);
                for (k, (at, wide, to)) in [(0.0, 1.0, 0.44), (0.3, 0.74, 0.72), (0.58, 0.48, 1.0)]
                    .into_iter()
                    .enumerate()
                {
                    Turn::of(6, turn + k as f32 * 0.5)
                        .under()
                        .top(Top::Point(tall * to))
                        .build(crowns, head, &[(tall * at, r * wide)]);
                }
            }
            Species::Birch => {
                // A slender pale trunk seen between airy layers of leaves.
                stem.build(trunks, foot, &[(0.0, w), (up(trunk + tall * 0.7), w * 0.5)]);
                for (k, (at, wide, to)) in [(0.0, 0.85, 0.36), (0.3, 1.0, 0.68), (0.62, 0.7, 1.0)]
                    .into_iter()
                    .enumerate()
                {
                    Turn::of(5, turn + k as f32 * 0.9)
                        .under()
                        .top(Top::Point(tall * to))
                        .build(
                            crowns,
                            head,
                            &[(tall * at, r * wide * 0.5), (tall * (at + 0.1), r * wide)],
                        );
                }
            }
            Species::Beech => {
                // A smooth warm trunk; one tall rounded crown.
                stem.build(trunks, foot, &[(0.0, w * flare), (up(trunk + 0.5), w)]);
                Turn::of(6, turn)
                    .twist(0.17)
                    .under()
                    .top(Top::Point(tall))
                    .build(
                        crowns,
                        head,
                        &[
                            (0.0, r * 0.42),
                            (tall * 0.2, r * 0.92),
                            (tall * 0.5, r),
                            (tall * 0.78, r * 0.62),
                        ],
                    );
            }
            Species::Willow => {
                // A leaning trunk; a broad dome whose skirts hang down
                // round it, lower at every other corner.
                stem.build(trunks, foot, &[(0.0, w * flare), (up(trunk + 0.4), w)]);
                let drop = (trunk - 0.9).max(0.4);
                Turn::of(8, turn)
                    .under()
                    .hem(0.55 * size)
                    .top(Top::Point(drop + tall))
                    .build(
                        crowns,
                        head - Vec3::Y * drop,
                        &[
                            (0.0, r),
                            (drop + tall * 0.3, r * 0.96),
                            (drop + tall * 0.74, r * 0.55),
                        ],
                    );
            }
            Species::Cypress => {
                // A short foot under a slender spire.
                stem.build(trunks, foot, &[(0.0, w), (up(trunk + 0.6), w)]);
                Turn::of(5, turn).under().top(Top::Point(tall)).build(
                    crowns,
                    head,
                    &[(0.0, r * 0.45), (tall * 0.22, r), (tall * 0.6, r * 0.72)],
                );
            }
            Species::Fruit => {
                // A compact round head on a short trunk.
                stem.build(trunks, foot, &[(0.0, w), (up(trunk + 0.4), w * 0.8)]);
                crown.top(Top::Flat).build(
                    crowns,
                    head,
                    &[
                        (0.0, r * 0.6),
                        (tall * 0.42, r),
                        (tall * 0.8, r * 0.82),
                        (tall, r * 0.4),
                    ],
                );
            }
            Species::Gnarled => {
                // A twisted trunk leaning with the wind; a thin flat
                // crown blown out beyond it.
                stem.twist(0.5).build(
                    trunks,
                    foot,
                    &[
                        (0.0, w * flare),
                        (up(trunk * 0.5), w),
                        (up(trunk + 0.3), w * 0.7),
                    ],
                );
                let blown = Vec3::new(WIND.x, 0.0, WIND.y) * r * BLOWN;
                Turn::of(5, turn)
                    .stretch(LONG)
                    .under()
                    .top(Top::Point(tall))
                    .build(
                        crowns,
                        head + blown,
                        &[(0.0, r * 0.55), (tall * 0.45, r * SPREAD)],
                    );
            }
            Species::Snag => {
                // A bare leaning trunk broken off to a point, a stub of
                // a bough.
                stem.top(Top::Point(up(trunk + 0.5))).build(
                    trunks,
                    foot,
                    &[(0.0, w * flare), (up(trunk * 0.6), w * 0.7)],
                );
                let fork = stem.axis(foot, up(trunk * 0.55));
                let out = Vec2::from_angle(turn + 2.0) * BOUGH;
                Turn::of(4, turn)
                    .lean(out)
                    .top(Top::Point(STUB * size))
                    .build(trunks, fork, &[(0.0, w * 0.4)]);
            }
        }
    }
}

/// The trees of cell `(i, j)` as the land's cover has them, each owned
/// by the one cell its middle is in: the grove cells of the cell and a
/// ring of them round it are asked, and a tree is the cell's if the
/// point it stands at, as it is in numbers, is in the cell (a grove
/// cell's point can round onto the next cell's edge).
pub(crate) fn sown(land: &Land, i: i32, j: i32) -> Vec<Tree> {
    let n = (land::CELL / GROVE) as i32;
    let groves = Scatter::new(land.seed, SALT, GROVE);
    let own = |p: Vec2| crate::world::cell_of(p) == (i, j);
    (-1..=n)
        .flat_map(|gj| (-1..=n).map(move |gi| (i * n + gi, j * n + gj)))
        // (A tree stands at its grove cell's spot or at its middle.)
        .filter(|&(qi, qj)| own(groves.spot(qi, qj).at) || own(groves.square(qi, qj).centre()))
        .filter_map(|(qi, qj)| seedling(land, qi, qj))
        .filter(|t| own(t.at))
        .collect()
}

/// The trees standing in the cell of `ground`, each with its foot, where
/// a walker does not go: its trunk's foot is dry and rooted, and its
/// crown (from walking height up) reaches over no lot, no steps before
/// a door, no road or lane (its strip, half its width each side of its
/// line), no pad of the land and no camp's clearing.
pub(crate) fn rooted(ground: &Ground) -> Vec<(Tree, Root)> {
    sown(ground.land, ground.i, ground.j)
        .into_iter()
        .filter(|t| {
            let r = t.reach();
            ground.clear(t.at, r)
                && ground.dry(t.at, FOOT.max(t.foot()))
                && (!t.wayside || WAYSIDE.contains(&(ground.gap(t.at) - r)))
        })
        .filter_map(|t| {
            let (stem, foot_r) = t.stem();
            Some((t, ground.seat(&stem, t.at, foot_r)?))
        })
        .collect()
}

/// [`rooted`] in cell `(i, j)`, whose lots and steps near are `lots`
/// and `steps`.
#[cfg(test)]
pub(crate) fn standing(
    land: &Land,
    i: i32,
    j: i32,
    lots: &[crate::country::Stand],
    steps: &[[Vec2; 4]],
) -> Vec<Tree> {
    rooted(&Ground::new(land, i, j, lots, steps))
        .into_iter()
        .map(|(t, _)| t)
        .collect()
}

/// Grows the cell's trees: their trunks solid, their crowns drawn only.
pub(super) fn grow(ground: &Ground, out: &mut Props) {
    for (t, root) in rooted(ground) {
        t.build(root, &mut out.solid, &mut out.soft);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tree's turn is unrelated to its place: its turn's fraction of a
    /// full turn tells nothing of where, to a 512th of a grove, across its
    /// grove cell it stands, in worlds 1 and 2. Found in W1: every draw
    /// was a rotation of one hash, so the turn's first ten bits were the
    /// tree's x in the cell from its tenth bit on (chi-square 223871).
    #[test]
    fn a_trees_turn_is_unrelated_to_its_place() {
        let fine = |x: f32| (x * 512.0).fract();
        for seed in 1..=2u32 {
            let land = Land::new(seed);
            let (mut turn, mut place) = (Vec::new(), Vec::new());
            // Every grove cell of 2 km by the middle (as many as every
            // tenth of 20 km, on one tile of land, not forty).
            for qj in 0..300 {
                for qi in 0..300 {
                    let Some(t) = seedling(&land, qi, qj) else {
                        continue;
                    };
                    // (An orchard's tree stands in its row.)
                    if t.species == Species::Fruit {
                        continue;
                    }
                    turn.push(t.turn / TAU);
                    place.push(fine(t.at.x / GROVE - qi as f32));
                }
            }
            assert!(
                turn.len() > 2_000,
                "world {seed}: only {} trees",
                turn.len()
            );
            let d = ::world::scatter::dependence(&turn, &place);
            assert!(d < 120.0, "world {seed}: chi-square {d}");
        }
    }

    /// How tall and how wide a tree of `species` stands over level
    /// ground at size 1, and how low its leaves hang.
    fn outline(species: Species) -> (f32, f32, f32) {
        let tree = Tree {
            at: Vec2::ZERO,
            species,
            wayside: false,
            size: 1.0,
            turn: 0.0,
            tone: 0.0,
        };
        let root = Root {
            base: Vec3::NEG_Y * 0.5,
            up: 0.5,
        };
        let (mut trunks, mut crowns) = (Builder::default(), Builder::default());
        tree.build(root, &mut trunks, &mut crowns);
        let all = || trunks.stone.vertices.iter().chain(&crowns.stone.vertices);
        assert!(
            all().all(|v| v.pos.iter().all(|x| x.is_finite())),
            "{species:?}"
        );
        // (A trunk goes into the ground; nothing of a tree is under its foot.)
        let low = all().map(|v| v.pos[1]).fold(f32::MAX, f32::min);
        assert!((low + 0.5).abs() < 1e-4, "{species:?}: its foot at {low}");
        let tall = all().map(|v| v.pos[1]).fold(f32::MIN, f32::max);
        let wide = all()
            .map(|v| v.pos[0].hypot(v.pos[2]))
            .fold(f32::MIN, f32::max);
        let hangs = crowns
            .stone
            .vertices
            .iter()
            .map(|v| v.pos[1])
            .fold(f32::MAX, f32::min);
        (tall, wide, hangs)
    }

    const ALL: [Species; 9] = [
        Species::Oak,
        Species::Pine,
        Species::Birch,
        Species::Beech,
        Species::Willow,
        Species::Cypress,
        Species::Fruit,
        Species::Gnarled,
        Species::Snag,
    ];

    /// Each kind of tree has an outline of its own: no two kinds are as
    /// tall and as wide as each other; a cypress is the slenderest for
    /// its height and an oak and a willow the broadest; a pine and a
    /// cypress stand over every broadleaf; a willow's leaves hang
    /// lowest; an orchard's tree is the smallest in leaf; a dead tree
    /// has no leaves; and a walker passes under every crown but a
    /// cypress's and a willow's skirts (which are leaves: drawn only).
    #[test]
    fn each_kind_of_tree_has_its_own_outline() {
        let of: Vec<(Species, (f32, f32, f32))> = ALL.iter().map(|&s| (s, outline(s))).collect();
        let get = |s: Species| {
            of.iter()
                .find(|(k, _)| *k == s)
                .map_or((0.0, 0.0, 0.0), |(_, o)| *o)
        };
        for (k, &(a, (ta, wa, _))) in of.iter().enumerate() {
            for &(b, (tb, wb, _)) in of.iter().skip(k + 1) {
                let apart = (ta / tb).ln().abs().max((wa / wb).ln().abs());
                assert!(
                    apart > 0.08,
                    "{a:?} ({ta:.1} by {wa:.1}) and {b:?} ({tb:.1} by {wb:.1}) are one outline"
                );
            }
        }
        let slender = |s: Species| {
            let (tall, wide, _) = get(s);
            tall / wide
        };
        for &s in &ALL {
            if !matches!(s, Species::Cypress | Species::Snag) {
                assert!(slender(Species::Cypress) > slender(s) * 1.5, "{s:?}");
            }
            if !matches!(
                s,
                Species::Oak | Species::Willow | Species::Gnarled | Species::Fruit
            ) {
                assert!(slender(Species::Oak) < slender(s), "{s:?}");
                assert!(slender(Species::Willow) < slender(s), "{s:?}");
            }
        }
        for broad in [
            Species::Oak,
            Species::Birch,
            Species::Beech,
            Species::Willow,
        ] {
            assert!(get(Species::Pine).0 > get(broad).0, "{broad:?}");
            assert!(get(Species::Cypress).0 > get(broad).0, "{broad:?}");
            assert!(get(broad).0 > get(Species::Fruit).0, "{broad:?}");
        }
        let (_, _, snag) = get(Species::Snag);
        assert!(snag == f32::MAX, "a dead tree in leaf");
        for &s in &ALL {
            let (_, _, hangs) = get(s);
            match s {
                Species::Snag => {}
                Species::Willow => assert!(hangs < 1.2, "a willow's leaves hang at {hangs}"),
                Species::Cypress => assert!(hangs < 1.5, "{hangs}"),
                Species::Fruit | Species::Gnarled => assert!(hangs > 1.1, "{s:?}: {hangs}"),
                _ => assert!(hangs > 1.9, "{s:?}: its leaves at {hangs}"),
            }
        }
    }

    /// A tree's reach bounds all of it: of every kind, at its smallest,
    /// its middle and its largest size, at twelve turns, on a foot sunk
    /// as little and as deep as a foot is, no corner of its trunk or of
    /// its crown is further from where it stands than its reach. And the
    /// reach is no idle bound: some tree of each kind comes within a
    /// metre of its own.
    #[test]
    fn a_trees_reach_bounds_its_trunk_and_its_crown() {
        for &species in &ALL {
            let mut spare = f32::MAX;
            for size in [0.75, 1.0, 1.25] {
                for k in 0..12 {
                    for up in [0.3, 0.9, DEEP] {
                        let tree = Tree {
                            at: Vec2::new(31.0, -17.0),
                            species,
                            wayside: false,
                            size,
                            turn: k as f32 * TAU / 12.0,
                            tone: 0.0,
                        };
                        let root = Root {
                            base: Vec3::new(tree.at.x, 5.0 - up, tree.at.y),
                            up,
                        };
                        let (mut trunks, mut crowns) = (Builder::default(), Builder::default());
                        tree.build(root, &mut trunks, &mut crowns);
                        assert!(!trunks.stone.vertices.is_empty());
                        let far = trunks
                            .stone
                            .vertices
                            .iter()
                            .chain(&crowns.stone.vertices)
                            .map(|v| Vec2::new(v.pos[0], v.pos[2]).distance(tree.at))
                            .fold(0.0, f32::max);
                        let reach = tree.reach();
                        assert!(
                            far <= reach + 1e-3,
                            "a {species:?} of size {size}, turn {k}, sunk {up}: {far} of {reach}"
                        );
                        spare = spare.min(reach - far);
                    }
                }
            }
            assert!(spare < 1.0, "a {species:?}'s reach is {spare} m too wide");
        }
    }

    /// Each kind has its own colours: no two kinds share a leaf's
    /// colour, every kind in leaf has more than one, and a birch's bark
    /// is the palest.
    #[test]
    fn each_kind_of_tree_has_its_own_colours() {
        let mut seen: Vec<(Species, [u8; 3])> = Vec::new();
        for &species in &ALL {
            let mut own: Vec<[u8; 3]> = Vec::new();
            for k in 0..12 {
                let tree = Tree {
                    at: Vec2::ZERO,
                    species,
                    wayside: false,
                    size: 1.0,
                    turn: 0.0,
                    tone: k as f32 / 12.0,
                };
                let (bark, leaf) = tree.colours();
                let light = |c: [u8; 3]| c.iter().map(|&x| u32::from(x)).sum::<u32>();
                if species != Species::Birch && species != Species::Snag {
                    let birch = Tree {
                        species: Species::Birch,
                        ..tree
                    };
                    assert!(light(birch.colours().0) > light(bark) + 150, "{species:?}");
                }
                if !own.contains(&leaf) {
                    own.push(leaf);
                }
            }
            if species != Species::Snag {
                assert!(own.len() >= 2, "{species:?} has one colour");
            }
            for leaf in own {
                if let Some((other, _)) = seen.iter().find(|(_, c)| *c == leaf) {
                    panic!("{species:?} and {other:?} share {leaf:?}");
                }
                seen.push((species, leaf));
            }
        }
        assert!(seen.len() >= 20, "{} colours of leaf", seen.len());
    }
}
