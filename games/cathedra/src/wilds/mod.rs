//! What grows, lies and is worked on the open country between the lots:
//! the trees of its woods, orchards, banks and heaths (`trees`); the
//! undergrowth, rocks and reeds under and between them (`scrub`); the
//! vineyards' rows, the fields' crops, ricks and walls, and what stands
//! by the roads (`farm`); the rare small places of the wild, a cairn, a
//! sheepfold, a woodcutters' camp with its fire (`sites`); and the smoke
//! over the chimneys (`smoke`).
//!
//! Everything here is a pure function of the land's seed and of where it
//! stands (a cell of a scatter of its own, a post of a vineyard's row, a
//! point of a road), so a cell's dressing is the same in any order and
//! there is no seam where two cells meet. Each thing belongs to the cell
//! its own middle is in.
//!
//! Two laws hold of all of it ([`Ground`]):
//! - nothing solid stands where a walker goes or in the water: its whole
//!   foot is dry and off every lot, every flight of steps before a door,
//!   every road and lane and every pad of the land, with room to pass;
//!   leaves, reeds and crops are drawn only; and nothing at all stands in
//!   a camp's clearing but the camp;
//! - nothing floats: every foot is sunk under the lowest ground round
//!   its rim, as the land is there ([`Ground::root`]), and what cannot be
//!   (at a cliff's edge) is not set down.

mod farm;
mod scrub;
mod shapes;
mod sites;
mod smoke;
#[cfg(test)]
mod tests;
pub(crate) mod trees;

pub use smoke::plumes;

use crate::country::Stand;
use crate::land::{self, Land, Site};
use glam::{Vec2, Vec3};
use gothic::stone::{Builder, Light, Mesh};
use ::world::plane::Rect;
use shapes::Turn;
use std::f32::consts::TAU;

/// The wind's way over the whole country (a unit): smoke drifts along it
/// and the heath's trees lean with it.
pub(crate) const WIND: Vec2 = Vec2::new(0.8, 0.6);

/// How far beyond its cell a cell's dressing looks for ways, lots and
/// steps: the widest thing set down (a sheepfold, a camp) with the room
/// kept round it.
pub(crate) const MARGIN: f32 = 16.0;

/// A foot is sunk this far under the lowest ground round its rim, and
/// by [`SUNK`] at least.
const UNDER: f32 = 0.2;
const SUNK: f32 = 0.3;

/// A camp's clearing reaches this far from its fire: its lean-to, its
/// firewood and its block (5.5 m), and room for the light to see out.
pub(crate) const CLEARING: f32 = 7.5;

/// The deepest a foot reaching `r` is sunk: where the ground falls
/// further under it (a slope of more than 3 in 2, a cliff's edge) the
/// thing is not set down.
pub(crate) const fn deepest(r: f32) -> f32 {
    1.5 * r + 0.7
}

/// A stretch of a road or a lane near a cell.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Way {
    pub a: Vec2,
    pub b: Vec2,
    /// Half the way's width.
    pub half: f32,
    pub lane: bool,
}

/// Where a thing's foot is: sunk into the ground.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Root {
    /// The middle of its foot, under the ground.
    pub base: Vec3,
    /// How far the ground at its middle is over that.
    pub up: f32,
}

impl Root {
    /// The point `h` over the ground at its middle.
    pub fn over(&self, h: f32) -> Vec3 {
        self.base + Vec3::Y * (self.up + h)
    }
}

/// A cell's ground as its dressing asks about it: the land, and what a
/// walker uses of it (lots, steps, ways, pads) in the cell and
/// [`MARGIN`] round it.
pub(crate) struct Ground<'a> {
    pub land: &'a Land,
    pub i: i32,
    pub j: i32,
    pub cell: Rect,
    lots: &'a [Stand],
    steps: &'a [[Vec2; 4]],
    pub ways: Vec<Way>,
    pads: Vec<Site>,
    /// The sites of the tiles round the cell (vineyards, orchards, shrines).
    pub sites: Vec<Site>,
    /// The fires of the camps' clearings of the cell and the eight round
    /// it ([`sites::clearing`]): nothing but the camp is within
    /// [`CLEARING`] of one, from whichever cell it is set down.
    camps: Vec<Vec2>,
}

impl<'a> Ground<'a> {
    /// The ground of cell `(i, j)`; `lots` and `steps` are those within
    /// [`MARGIN`] of it.
    pub fn new(
        land: &'a Land,
        i: i32,
        j: i32,
        lots: &'a [Stand],
        steps: &'a [[Vec2; 4]],
    ) -> Ground<'a> {
        let cell = crate::world::cell_rect(i, j);
        let about = cell.grown(MARGIN);
        let works = land.works(land::tile_of(cell.centre()));
        let ways = works
            .roads()
            .iter()
            .flat_map(|r| {
                r.pts.windows(2).filter_map(|w| {
                    Some(Way {
                        a: *w.first()?,
                        b: *w.get(1)?,
                        half: r.half,
                        lane: r.lane,
                    })
                })
            })
            .filter(|w| {
                Rect {
                    lo: w.a.min(w.b) - w.half,
                    hi: w.a.max(w.b) + w.half,
                }
                .overlaps(&about)
            })
            .collect();
        let near = |s: &&Site| Rect::around(s.at, s.radius()).overlaps(&about);
        Ground {
            land,
            i,
            j,
            cell,
            lots,
            steps,
            ways,
            pads: works
                .sites
                .iter()
                .filter(|s| s.padded())
                .filter(near)
                .copied()
                .collect(),
            sites: works.sites.iter().filter(near).copied().collect(),
            camps: (-1..=1)
                .flat_map(|dj| (-1..=1).map(move |di| (i + di, j + dj)))
                .filter_map(|(ci, cj)| sites::clearing(land, ci, cj))
                .collect(),
        }
    }

    /// Whether a thing reaching `r` from `p` reaches over nothing a
    /// walker uses: no lot, no steps before a door, no road or lane (its
    /// strip, half its width each side of its line) and no pad of the land.
    pub fn open(&self, p: Vec2, r: f32) -> bool {
        let off = |st: &[Vec2; 4]| {
            !::world::plane::inside(p, st)
                && (0..4).all(|k| match (st.get(k), st.get((k + 1) % 4)) {
                    (Some(&a), Some(&b)) => ::world::plane::near(p, a, b).0 >= r,
                    _ => true,
                })
        };
        !self.lots.iter().any(|s| s.holds(p, r))
            && self.steps.iter().all(off)
            && self.gap(p) > r
            && self.pads.iter().all(|s| s.outside(p) > r)
    }

    /// Whether a thing reaching `r` from `p` is [`Ground::open`] and
    /// reaches into no camp's clearing.
    pub fn clear(&self, p: Vec2, r: f32) -> bool {
        self.camps.iter().all(|c| c.distance(p) >= r + CLEARING) && self.open(p, r)
    }

    /// Whether the ground is out of the water (sea, lake and river, each
    /// point asked of its own tile) across the whole disk of radius `r`
    /// round `p` (padded slightly for shores curving inward).
    pub fn dry(&self, p: Vec2, r: f32) -> bool {
        dry_disk_with(p, r, |q| self.land.water(q).is_some())
    }

    /// Whether the ground is out of the water along the whole strip from
    /// `a` to `c` of half-width `r`, sampled every [`PACE`] at both edges
    /// and the middle, and across both end disks.
    pub fn dry_span(&self, a: Vec2, c: Vec2, r: f32) -> bool {
        dry_span_with(a, c, r, |q| self.land.water(q).is_some())
    }

    /// Whether something solid whose foot reaches `r` from `p` may stand
    /// there: its whole foot dry, and [`Ground::clear`] with `room` for
    /// a walker to pass.
    pub fn stands(&self, p: Vec2, r: f32, room: f32) -> bool {
        self.clear(p, r + room) && self.dry(p, r)
    }

    /// Metres from `p` to the edge of the nearest way's strip (infinite
    /// where none is near the cell).
    pub fn gap(&self, p: Vec2) -> f32 {
        self.ways
            .iter()
            .map(|w| ::world::plane::near(p, w.a, w.b).0 - w.half)
            .fold(f32::INFINITY, f32::min)
    }

    /// The foot at `p` of a thing reaching `r`, sunk [`UNDER`] under the
    /// lowest of the ground at `p` and at `under`, and [`SUNK`] at least.
    /// None where that is deeper than [`deepest`].
    fn sunk(&self, p: Vec2, r: f32, under: impl Iterator<Item = Vec2>) -> Option<Root> {
        sunk_with(p, r, under, |q| self.land.height(q.x, q.y))
    }

    /// The foot of a thing whose foot reaches `r` from `p`: under the
    /// ground as it is at `p` and at eight points round its rim. None
    /// where the ground falls away under it.
    pub fn root(&self, p: Vec2, r: f32) -> Option<Root> {
        self.sunk(p, r, rim(p, r))
    }

    /// [`Ground::root`] for the turned solid `turn` of radius `r` at its
    /// foot: under the ground at every corner of that foot.
    pub fn seat(&self, turn: &Turn, p: Vec2, r: f32) -> Option<Root> {
        self.sunk(p, r, rim(p, r).chain(turn.foot(p, r)))
    }

    /// Seats a fallen log of radius `r` lying from `a` to `c` so its
    /// underside (`centre.y - r`) stays bedded in the ground along its
    /// entire length, including over any dip between the ends. Returns
    /// `None` if either end or the span hits water or if the drop/dip
    /// would bury the log or exceed safe seating.
    pub fn log_span(&self, a: Vec2, c: Vec2, r: f32) -> Option<(Vec3, Vec3)> {
        if !self.dry_span(a, c, r) {
            return None;
        }
        log_span_with(a, c, r, |q| self.land.height(q.x, q.y))
    }

    /// The two feet of a piece lying from `a` to `c` and reaching `r`
    /// to each side (a wall, a bank of corn, a pile of wood): each end
    /// rooted, and both sunk further by as much as the ground between
    /// them, every [`PACE`] along the piece and at both its sides, falls
    /// under the line from foot to foot. None where an end cannot be
    /// rooted or the dip between is deeper than [`deepest`].
    pub fn span(&self, a: Vec2, c: Vec2, r: f32) -> Option<(Root, Root)> {
        let (ra, rc) = (self.root(a, r)?, self.root(c, r)?);
        let along = c - a;
        let across = along.perp().normalize_or_zero() * r;
        let n = (along.length() / PACE).ceil().max(1.0) as usize;
        let mut sag = 0.0f32;
        for k in 1..n {
            let t = k as f32 / n as f32;
            let under = ra.base.y + (rc.base.y - ra.base.y) * t;
            for side in [-1.0, 0.0, 1.0] {
                let q = a + along * t + across * side;
                sag = sag.max(under - (self.land.height(q.x, q.y) - UNDER));
            }
        }
        let sink = |root: Root| Root {
            base: root.base - Vec3::Y * sag,
            up: root.up + sag,
        };
        (ra.up.max(rc.up) + sag <= deepest(r)).then(|| (sink(ra), sink(rc)))
    }
}

/// A spanned piece's underside is checked against the ground this often
/// along it.
const PACE: f32 = 0.5;

/// Spacing of concentric rings when testing a disk's interior for water.
const DRY_STEP: f32 = 0.75;

/// Pure disk-dryness check over concentric rings of `p` out to
/// `r * 1.1 + 0.1`, catching both shore edges and interior wet patches.
pub(super) fn dry_disk_with(p: Vec2, r: f32, is_wet: impl Fn(Vec2) -> bool) -> bool {
    if is_wet(p) {
        return false;
    }
    let outer = r * 1.1 + 0.1;
    let rings = (outer / DRY_STEP).ceil().max(1.0) as usize;
    for ring in 1..=rings {
        let rad = outer * (ring as f32 / rings as f32);
        let n = ((TAU * rad) / DRY_STEP).ceil().max(8.0) as usize;
        for k in 0..n {
            let q = p + Vec2::from_angle(k as f32 * TAU / n as f32) * rad;
            if is_wet(q) {
                return false;
            }
        }
    }
    true
}

/// Pure span-dryness check over both end disks and every [`PACE`] along
/// the strip from `a` to `c` (both edges and middle).
pub(super) fn dry_span_with(a: Vec2, c: Vec2, r: f32, is_wet: impl Fn(Vec2) -> bool) -> bool {
    if !dry_disk_with(a, r, &is_wet) || !dry_disk_with(c, r, &is_wet) {
        return false;
    }
    let along = c - a;
    let across = along.perp().normalize_or_zero() * (r + 0.1);
    let n = (along.length() / PACE).ceil().max(1.0) as usize;
    for k in 1..n {
        let t = k as f32 / n as f32;
        for side in [-1.0, 0.0, 1.0] {
            if is_wet(a + along * t + across * side) {
                return false;
            }
        }
    }
    true
}

/// Pure rooting helper shared by [`Ground::sunk`] and targeted unit tests.
pub(super) fn sunk_with(
    p: Vec2,
    r: f32,
    under: impl Iterator<Item = Vec2>,
    height: impl Fn(Vec2) -> f32,
) -> Option<Root> {
    let h = height(p);
    let low = under.map(height).fold(h, f32::min);
    let up = (h - low + UNDER).max(SUNK);
    (up <= deepest(r)).then(|| Root {
        base: Vec3::new(p.x, h - up, p.y),
        up,
    })
}

/// Pure fallen-log seating over a terrain height function: beds the log
/// underside at least `0.04 m` into the ground at both ends and every
/// [`PACE`] along the beam (center and edges), rejecting if a dip or
/// sharp drop would push the log deeper than `r * 0.9` below its natural
/// resting height or if ends differ steeply.
pub(super) fn log_span_with(
    a: Vec2,
    c: Vec2,
    r: f32,
    height: impl Fn(Vec2) -> f32,
) -> Option<(Vec3, Vec3)> {
    const LOG_UNDER: f32 = 0.04;
    let (ha, hc) = (height(a), height(c));
    let along = c - a;
    let len = along.length();
    if len <= 1e-3 || (ha - hc).abs() > len * 0.55 {
        return None;
    }
    // Natural centre height on flat ground: bottom bedded `0.6 r` under grade,
    // top rising `1.4 r` above grade.
    let (mut ya, mut yc) = (ha + r * 0.4, hc + r * 0.4);
    let across = along.perp().normalize_or_zero() * r;
    let n = (len / PACE).ceil().max(1.0) as usize;
    let mut sag = 0.0f32;
    for k in 0..=n {
        let t = k as f32 / n as f32;
        let bottom = (ya + (yc - ya) * t) - r;
        for side in [-1.0, 0.0, 1.0] {
            let q = a + along * t + across * side;
            sag = sag.max(bottom - (height(q) - LOG_UNDER));
        }
    }
    if sag > r * 0.9 {
        return None;
    }
    ya -= sag;
    yc -= sag;
    Some((Vec3::new(a.x, ya, a.y), Vec3::new(c.x, yc, c.y)))
}

/// Eight points `r` round `p`.
fn rim(p: Vec2, r: f32) -> impl Iterator<Item = Vec2> {
    (0..8).map(move |k| p + Vec2::from_angle(k as f32 * TAU / 8.0) * r)
}

/// What a thing set down is (for the tests, which ask where each kind
/// stands and that the solid ones are out of a walker's way).
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum What {
    Bush,
    Fern,
    Heather,
    Log,
    Stump,
    Boulder,
    Reeds,
    Crop,
    Haystack,
    Vine,
    Wall,
    /// A fence's post.
    Fence,
    /// A fence's rails from a post to the next.
    Rail,
    Milestone,
    Hedge,
    Cairn,
    Sheepfold,
    Camp,
}

/// One thing set down: where, how far it reaches, and whether a walker
/// is stopped by it.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Prop {
    pub what: What,
    pub at: Vec2,
    pub reach: f32,
    pub solid: bool,
}

/// A cell's dressing as it is built.
#[derive(Default)]
pub(crate) struct Props {
    /// What a walker is stopped by (its `stone`).
    pub solid: Builder,
    /// What is drawn only (its `stone`).
    pub soft: Builder,
    #[cfg(test)]
    pub list: Vec<Prop>,
}

#[cfg(test)]
impl Props {
    /// Notes a thing set down: where, and how far its foot reaches.
    pub fn note(&mut self, what: What, at: Vec2, reach: f32, solid: bool) {
        self.list.push(Prop {
            what,
            at,
            reach,
            solid,
        });
    }
}

/// What grows, lies and is worked in a cell.
#[derive(Default)]
pub struct Dressing {
    /// Drawn and solid: trunks, boulders, walls, posts, ricks.
    pub stone: Mesh,
    /// Drawn only: leaves, reeds, crops, vines, a fire's embers.
    pub trim: Mesh,
    /// The camps' fires.
    pub lights: Vec<Light>,
    #[cfg(test)]
    pub(crate) list: Vec<Prop>,
}

/// The dressing of cell `(i, j)`; `lots` and `steps` (the steps before
/// the lots' doors) are those within [`MARGIN`] of it.
pub fn dress(land: &Land, i: i32, j: i32, lots: &[Stand], steps: &[[Vec2; 4]]) -> Dressing {
    let ground = Ground::new(land, i, j, lots, steps);
    let mut props = Props::default();
    trees::grow(&ground, &mut props);
    scrub::scatter(&ground, &mut props);
    farm::work(&ground, &mut props);
    sites::place(&ground, &mut props);
    Dressing {
        stone: props.solid.stone,
        trim: props.soft.stone,
        lights: props.solid.lights,
        #[cfg(test)]
        list: props.list,
    }
}
