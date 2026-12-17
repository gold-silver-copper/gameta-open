//! What is built into the ground of a tile: the pads sites stand on and
//! the roads graded in. Each holds the ground to its own level where it
//! is, and lets it return to the land beside it at a walkable grade.

use super::roads::Road;
use super::{Land, Place, Site, TILE, Tile, tile_min, tile_of};
use glam::{Vec2, Vec3};
use ::world::plane::Rect;
use std::sync::Arc;
use ::world::terrain::works::{self, Grading, On, Pad, Ribbon};

const BIN: f32 = 64.0;
/// How the land is graded: no pad shapes ground further than 100 m from its
/// footprint (free again past 60 m), no road further than 64 m from its
/// strip (free past 40 m, its sides at 1 in 2); a road's level is held
/// 1.5 m beyond its edge (so every lattice point of the mesh under its
/// middle line is level), and roads within 8 m of one another's strips
/// share the ground between them.
const GRADING: Grading = Grading {
    pad_reach: 100.0,
    pad_free: 60.0,
    ribbon_reach: 64.0,
    ribbon_free: 40.0,
    ribbon_skirt: 0.5,
    shoulder: 1.5,
    meet: 8.0,
};

/// What the ground at a point has been made into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Land,
    Road,
    Lane,
    Pad(Place),
}

/// A bridge's deck: its middle line (top of the deck) and half its width.
#[derive(Clone, Debug)]
pub struct Deck {
    pub line: Vec<Vec3>,
    pub half: f32,
}

pub struct Works {
    /// Every site that could matter in the tile (its own and its neighbours'), in a fixed order.
    pub sites: Vec<Site>,
    /// The decks of the bridges whose middle is in the tile.
    pub decks: Vec<Deck>,
    /// The padded sites and every road and lane, graded in.
    graded: works::Works<Site, Arc<Road>>,
}

/// A site's lot or a settlement's ground, held to its level.
impl Pad for Site {
    fn edge(&self, p: Vec2) -> f32 {
        self.outside(p)
    }
    fn level(&self, p: Vec2) -> f32 {
        self.level_at(p)
    }
    fn slack(&self) -> f32 {
        self.slack
    }
    fn skirt(&self) -> f32 {
        self.skirt
    }
    fn bounds(&self) -> Rect {
        Rect::around(self.at, self.radius())
    }
}

impl Ribbon for Road {
    fn points(&self) -> &[Vec2] {
        &self.pts
    }
    fn levels(&self) -> &[f32] {
        &self.level
    }
    fn half(&self) -> f32 {
        self.half
    }
}

impl Works {
    pub fn new(land: &Land, tile: Tile) -> Works {
        let min = tile_min(tile);
        let mut roads = land.roads_about(tile, 1);
        let mut sites: Vec<Site> = Vec::new();
        for dj in -1..=1 {
            for di in -1..=1 {
                let t = (tile.0 + di, tile.1 + dj);
                sites.extend(land.town(t));
                let local = land.local(t);
                sites.extend(local.sites.iter());
                roads.extend(local.lanes.iter().cloned());
            }
        }
        // The same order whichever tile lists them: ground is shaped by each in turn.
        roads.sort_by_key(|r| r.key());
        sites.sort_by_key(|s| (s.at.x.to_bits(), s.at.y.to_bits(), s.seed));

        let mut decks = Vec::new();
        for r in &roads {
            for c in r.crossings.iter().filter(|c| c.bridge) {
                let line: Vec<Vec3> = r
                    .pts
                    .iter()
                    .zip(&r.level)
                    .skip(c.from)
                    .take(c.to - c.from + 1)
                    .map(|(p, &l)| Vec3::new(p.x, l, p.y))
                    .collect();
                let mid = line.get(line.len() / 2).copied().unwrap_or(Vec3::ZERO);
                if tile_of(Vec2::new(mid.x, mid.z)) == tile && line.len() >= 2 {
                    decks.push(Deck { line, half: r.half });
                }
            }
        }
        let pads = sites.iter().filter(|s| s.padded()).copied().collect();
        let area = Rect {
            lo: min,
            hi: min + Vec2::splat(TILE),
        };
        Works {
            sites,
            decks,
            graded: works::Works::new(area, BIN, GRADING, pads, roads),
        }
    }

    /// Every road and lane that could matter in the tile, in a fixed order.
    pub fn roads(&self) -> &[Arc<Road>] {
        self.graded.ribbons()
    }

    /// Ground of height `h` at `p` (a point of this tile) with the pads
    /// and roads near it worked in.
    pub fn apply(&self, p: Vec2, h: f32) -> (f32, Surface) {
        let (h, on) = self.graded.apply(p, h);
        let surface = match on {
            On::Land => Surface::Land,
            On::Pad(k) => self
                .graded
                .pads()
                .get(k)
                .map_or(Surface::Land, |s| Surface::Pad(s.place)),
            On::Ribbon(k) => match self.roads().get(k) {
                Some(r) if r.lane => Surface::Lane,
                Some(_) => Surface::Road,
                None => Surface::Land,
            },
        };
        (h, surface)
    }
}
