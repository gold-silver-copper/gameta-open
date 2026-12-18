//! What stands on the land, and where: every building of the country as
//! a [`Stand`] (a kind on a lot, turned and set in the world), worked out
//! a tile at a time from the land's sites (`land::Site`, whose rules are
//! in GENERATION.md section 5) and kept per tile.
//!
//! - A town or a city grows on its pad (`town.rs`, GENERATION.md section
//!   9): streets off its roads, a wall with gates, squares, landmarks by
//!   its size (a cathedral and a minster only in a city), plots along every
//!   street front, suburbs outside the gates.
//! - A village or a hamlet is its buildings set along the roads and lanes
//!   through its pad, fronting them, the church nearest the middle.
//! - A castle on a broad height stands in wards (`compound.rs`): a
//!   barbican, a curtain with a tower at each corner, an outer bailey, and
//!   an inner ward of great hall, chapel and keep, each on a lot of its own.
//! - The rest stand on their own site's lot: a farm's house, barn, stable
//!   and well round its yard; a monastery; a castle on a crag's top (a
//!   keep in a ring of walls with a gate) or what is left of one; a
//!   watermill; a wayside cross; a hermit's cell.
//!
//! Every stand's lot is level (the kinds build on a flat lot): its floor
//! is at the highest ground under it, and the world raises a plinth from
//! the land up to it, with steps down from any door that stands above
//! the ground (`world.rs`). Nothing here reads the GPU or the frame;
//! everything is pure and the same in any order.

use crate::kinds::{self, District, Kind, Lot};
use crate::land::{self, Land, Place, STEP, Site, Surface, Tile};
use crate::town::{Role, Town, role};
use glam::{Vec2, Vec3};
use ::world::plane::{Rect, Turned};
use seed::{Rng, mix};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use ::world::terrain::Kept;

/// Where a walk begins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Start {
    /// Before the cathedral of the city nearest the middle of the world.
    #[default]
    Cathedral,
    /// Before the gate of the castle nearest the middle of the world.
    Castle,
    /// Before the ruin nearest the middle of the world.
    Ruin,
    /// Before the lighthouse nearest the middle of the world.
    Lighthouse,
    /// Before the aqueduct nearest the middle of the world.
    Aqueduct,
    /// Before the stone circle nearest the middle of the world.
    Circle,
    /// Before the gate of the catacomb nearest the middle of the world.
    Catacomb,
    /// Below the mountain nearest the middle of the world, looking up at it.
    Mountain,
}

impl Start {
    /// Every start, with what `--start` calls it.
    pub const ALL: [(&'static str, Start); 8] = [
        ("cathedral", Start::Cathedral),
        ("castle", Start::Castle),
        ("ruin", Start::Ruin),
        ("lighthouse", Start::Lighthouse),
        ("aqueduct", Start::Aqueduct),
        ("circle", Start::Circle),
        ("catacomb", Start::Catacomb),
        ("mountain", Start::Mountain),
    ];

    /// The start called `name` (one of [`Start::ALL`]).
    pub fn named(name: &str) -> Option<Start> {
        Start::ALL
            .iter()
            .find(|(called, _)| *called == name)
            .map(|(_, start)| *start)
    }

    /// The place one starts before: None before the cathedral, where any
    /// walk starts, and below the mountain, which is no place of the land's.
    pub fn place(self) -> Option<Place> {
        match self {
            Start::Cathedral | Start::Mountain => None,
            Start::Castle => Some(Place::Castle),
            Start::Ruin => Some(Place::Ruin),
            Start::Lighthouse => Some(Place::Lighthouse),
            Start::Aqueduct => Some(Place::Aqueduct),
            Start::Circle => Some(Place::StoneCircle),
            Start::Catacomb => Some(Place::Catacomb),
        }
    }
}

/// How far from the middle of the world a mountain to start below is
/// looked for: four tiles.
pub(crate) const MOUNTAIN_REACH: f32 = 4.0 * land::TILE;

/// How far up a walker looks where a walk starts before something
/// built (radians): up at its front.
pub(crate) const LOOK_UP: f32 = 0.418_879;
/// The furthest up a walk below the mountain starts looking (radians,
/// 22 degrees): the summit is in the picture, and the ground too.
const SUMMIT_UP: f32 = 0.383_972;

/// The most the ground under a village's lot may fall (its plinth's height, at most).
pub(crate) const ROW_FALL: f32 = 3.0;

/// A building in the world: what kind, on what lot, and where that lot
/// lies (its corner, `x = 0, z = 0` of the lot, and the way its front looks).
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    pub kind: Kind,
    pub lot: Lot,
    pub corner: Vec2,
    /// The way out of its front (a unit).
    pub facing: Vec2,
    /// What it belongs to.
    pub of: Place,
    /// Its lot's ground is setts (in a town), else trodden earth.
    pub paved: bool,
    /// A floor on the road's level: a crossing's over the water, a gatehouse's passage (else the lot is level with the highest ground under it).
    pub deck: Option<f32>,
}

impl Stand {
    /// Along its front, and back from it (units).
    pub fn axes(&self) -> (Vec2, Vec2) {
        let z = -self.facing;
        (Vec2::new(z.y, -z.x), z)
    }

    /// A point of the lot (`u` along the front, `v` back) in the world.
    pub fn at(&self, u: f32, v: f32) -> Vec2 {
        let (x, z) = self.axes();
        self.corner + x * u + z * v
    }

    pub fn centre(&self) -> Vec2 {
        self.at(self.lot.size.x * 0.5, self.lot.size.y * 0.5)
    }

    /// Its lot on the ground.
    pub fn shape(&self) -> Turned {
        Turned::from_corner(self.corner, self.axes().0, self.lot.size)
    }

    /// Its corners, counter-clockwise seen from above (y up), from its own.
    pub fn corners(&self) -> [Vec2; 4] {
        self.shape().corners()
    }

    /// The box round it on the ground.
    pub fn bounds(&self) -> Rect {
        self.shape().bounds()
    }

    /// Whether `p` is on the lot, or within `margin` of it.
    pub fn holds(&self, p: Vec2, margin: f32) -> bool {
        self.shape().holds(p, margin)
    }

    /// Where the kinds' frame of the lot lies, its ground at `level`.
    pub fn place(&self, level: f32) -> kinds::Place {
        let f = self.facing;
        kinds::Place::new(
            f.x.atan2(-f.y),
            Vec3::new(self.corner.x, level, self.corner.y),
        )
    }

    /// Whether it is a church (its music is the organ's).
    pub fn church(&self) -> bool {
        matches!(role(self.kind), Role::Great | Role::Parish)
    }

    /// Whether the two lots overlap, or come within `gap` of each other.
    pub(crate) fn meets(&self, o: &Stand, gap: f32) -> bool {
        self.shape().meets(&o.shape(), gap)
    }
}

/// The land's lattice points under a lot: within a square of it, or beside one.
fn under(s: &Stand) -> impl Iterator<Item = Vec2> + '_ {
    under_by(s, STEP * 1.5)
}

/// The land's lattice points on a lot or within `margin` of it.
fn under_by(s: &Stand, margin: f32) -> impl Iterator<Item = Vec2> + '_ {
    let r = s.bounds().grown(STEP.max(margin));
    let (lo, hi) = ((r.lo / STEP).floor(), (r.hi / STEP).ceil());
    (lo.y as i32..=hi.y as i32)
        .flat_map(move |j| {
            (lo.x as i32..=hi.x as i32).map(move |i| Vec2::new(i as f32, j as f32) * STEP)
        })
        .filter(move |p| s.holds(*p, margin))
}

/// The highest and the lowest of the land's lattice points under a lot
/// and 2 m round it (the mesh is flat between them): where its floor is,
/// and how far down its plinth reaches.
pub fn ground_under(land: &Land, s: &Stand) -> (f32, f32) {
    let mut span = (f32::MAX, f32::MIN);
    for p in under(s) {
        let h = land.height(p.x, p.y);
        span = (span.0.min(h), span.1.max(h));
    }
    if span.0 > span.1 {
        let c = s.centre();
        let h = land.height(c.x, c.y);
        span = (h, h);
    }
    (span.1, span.0)
}

/// Everything that stands in a tile: the stands whose lot's middle is
/// in it, by the cell that middle is in, and the towns laid in it.
#[derive(Default)]
pub struct Plan {
    pub stands: Vec<Stand>,
    /// The steps the world builds before each stand's doors, on the map
    /// (by the stand's number).
    pub steps: Vec<Vec<[Vec2; 4]>>,
    cells: HashMap<(i32, i32), Vec<u32>>,
    pub towns: Vec<Arc<Town>>,
}

impl Plan {
    fn new(country: &Country, tile: Tile) -> Plan {
        let land = &country.land;
        let mut plan = Plan::default();
        for site in land.sites(tile) {
            if land::tile_of(site.at) != tile {
                continue;
            }
            let mut rng = Rng::new(mix(site.seed, 0xc0a7));
            let stands = match site.place {
                Place::City | Place::Town => {
                    let home = country.home().is_some_and(|h| h.at == site.at);
                    let seed = if home {
                        country.seed
                    } else {
                        (site.seed ^ (site.seed >> 32)) as u32
                    };
                    let town = Arc::new(Town::grow(land, &site, seed));
                    let stands = town.stands.clone();
                    plan.towns.push(town);
                    stands
                }
                Place::Village | Place::Hamlet => village(land, &site, &mut rng),
                Place::Castle => crate::compound::castle(land, &site, &mut rng)
                    .unwrap_or_else(|| lone_castle(land, &site, &mut rng)),
                _ => lone(land, &site, &mut rng),
            };
            plan.stands.extend(stands);
        }
        for (s, n) in plan.stands.iter().zip(0u32..) {
            let c = crate::world::cell_of(s.centre());
            plan.cells.entry(c).or_default().push(n);
        }
        plan.steps = plan.stands.iter().map(|s| steps_of(land, s)).collect();
        plan
    }

    /// The steps before the doors of the stands whose lot's middle is in
    /// cell `(i, j)`.
    pub fn steps_in_cell(&self, i: i32, j: i32) -> impl Iterator<Item = &[Vec2; 4]> + '_ {
        self.cells
            .get(&(i, j))
            .into_iter()
            .flatten()
            .filter_map(|&n| self.steps.get(n as usize))
            .flatten()
    }

    /// The stands whose lot's middle is in cell `(i, j)`.
    pub fn in_cell(&self, i: i32, j: i32) -> impl Iterator<Item = &Stand> + '_ {
        self.cells
            .get(&(i, j))
            .into_iter()
            .flatten()
            .filter_map(|&n| self.stands.get(n as usize))
    }
}

/// Optional override for how each lot's building is constructed.
type BuildFn = dyn Fn(Kind, &Lot) -> crate::kinds::Built + Send + Sync;

/// The land and what stands on it, worked out as it is asked for and
/// kept a tile at a time (forgotten when many are kept, and worked out
/// the same again). Shared by the world's workers.
pub struct Country {
    pub seed: u32,
    pub land: Land,
    /// The city nearest the middle of the world, where a walker starts
    /// (else the nearest town): its seed is the world's, so the next
    /// world's first cathedral is the next design. (Worked out when first
    /// asked for, on whichever thread asks: not when made.)
    home: OnceLock<Option<Site>>,
    /// The plans of the tiles about the walker (and those another tile's
    /// plan asked for), the oldest forgotten first.
    plans: Kept<Tile, Plan>,
    build: Option<Arc<BuildFn>>,
}

/// Shared starting tile for the town and roof inspection tools.
#[cfg(test)]
pub fn town_for_pictures() -> (Country, Vec2, Arc<Plan>) {
    let seed: u32 = std::env::var("TOWN")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let country = crate::country::Country::new(seed);
    let (start, _) = country.start();
    let at = Vec2::new(start.x, start.z);
    let plan = country.plan(crate::land::tile_of(at));
    (country, at, plan)
}

impl Country {
    /// The country of `seed`, with nothing of it worked out yet.
    pub fn new(seed: u32) -> Country {
        Country {
            seed,
            land: Land::new(seed),
            home: OnceLock::new(),
            plans: Kept::new(24),
            build: None,
        }
    }

    /// As [`Country::new`], with a custom building builder for each lot.
    pub fn with_builder(
        seed: u32,
        build: impl Fn(Kind, &Lot) -> crate::kinds::Built + Send + Sync + 'static,
    ) -> Country {
        Country {
            seed,
            land: Land::new(seed),
            home: OnceLock::new(),
            plans: Kept::new(24),
            build: Some(Arc::new(build)),
        }
    }

    /// Builds `kind` on `lot`, using the custom builder when one was supplied.
    pub fn build(&self, kind: Kind, lot: &Lot) -> crate::kinds::Built {
        match &self.build {
            Some(f) => f(kind, lot),
            None => kinds::build(kind, lot),
        }
    }

    fn home(&self) -> Option<Site> {
        *self.home.get_or_init(|| home(&self.land))
    }

    /// What stands in tile `t`.
    pub fn plan(&self, t: Tile) -> Arc<Plan> {
        land::asked();
        // Made by the first to ask, while any other asking for the same tile
        // waits for it (making one asks the land, which other workers share).
        self.plans.get(t, || Plan::new(self, t))
    }

    /// The steps before the doors of the stands whose lot's middle is in
    /// cell `(i, j)`, on the map.
    pub fn steps_in(&self, i: i32, j: i32) -> Vec<[Vec2; 4]> {
        let mut out = Vec::new();
        for t in tiles_round(i, j) {
            out.extend(self.plan(t).steps_in_cell(i, j).copied());
        }
        out
    }

    /// The stands whose lot's middle is in cell `(i, j)`.
    pub fn stands_in(&self, i: i32, j: i32) -> Vec<Stand> {
        let mut out = Vec::new();
        for t in tiles_round(i, j) {
            out.extend(self.plan(t).in_cell(i, j).copied());
        }
        out
    }

    /// Where a walker starts: before the cathedral of the city nearest
    /// the middle of the world, else in the nearest town, else at the middle.
    pub fn start(&self) -> (Vec3, f32) {
        let land = &self.land;
        // With nothing to face, the walker faces east (+x: a quarter turn
        // right of -z, the shared convention's yaw 0).
        let east = std::f32::consts::FRAC_PI_2;
        let Some(home) = self.home() else {
            return (Vec3::new(0.0, land.height(0.0, 0.0) + 0.05, 0.0), east);
        };
        let plan = self.plan(land::tile_of(home.at));
        let town = plan.towns.iter().find(|t| t.site.at == home.at);
        if let Some(start) = town.and_then(|t| t.start) {
            return start;
        }
        let at = home.at;
        (Vec3::new(at.x, land.height(at.x, at.y) + 0.05, at.y), east)
    }

    /// The site of `place` that builds something nearest the middle of the
    /// world, of those in the tiles within three rings of it
    /// ([`nearest_by`]).
    fn nearest(&self, place: Place) -> Option<Site> {
        nearest_by(
            |t| {
                let mut sites = self.land.sites(t);
                sites
                    .retain(|s| s.place == place && s.kind().is_some() && land::tile_of(s.at) == t);
                sites
            },
            |s| s.at,
        )
    }

    /// The castle nearest the middle of the world ([`Country::nearest`]).
    #[cfg(test)]
    pub fn castle(&self) -> Option<Site> {
        self.nearest(Place::Castle)
    }

    /// Where one stands before what is built on the site of `place`
    /// nearest the middle of the world, on the ground outside its front,
    /// looking in at it: an aqueduct from before its way in, straight
    /// through an arch that stands (its lot's middle may be a pier).
    fn start_before(&self, place: Place) -> Option<(Vec3, f32)> {
        let site = self.nearest(place)?;
        let plan = self.plan(land::tile_of(site.at));
        let stands: Vec<Stand> = plan
            .stands
            .iter()
            .filter(|s| s.of == place && s.centre().distance(site.at) <= site.radius())
            .copied()
            .collect();
        let (at, looking) = match place {
            Place::Aqueduct => before_door(stands.first()?)?,
            _ => crate::compound::before_gate(&stands)?,
        };
        Some((
            Vec3::new(at.x, self.land.height(at.x, at.y) + 0.05, at.y),
            looking.x.atan2(-looking.y),
        ))
    }

    /// Where a walk from the castle starts: before the gate of the castle
    /// nearest the middle of the world (its barbican's, where it stands in
    /// wards), looking straight in through it. None in a world with no
    /// castle within three tiles of its middle.
    #[cfg(test)]
    pub fn start_at_castle(&self) -> Option<(Vec3, f32)> {
        self.start_before(Place::Castle)
    }

    /// Where a walk below the mountain starts: on low dry ground 700 to
    /// 1800 m from the summit nearest the middle of the world, of those
    /// within [`MOUNTAIN_REACH`] of it, turned to it and looking up at it
    /// from the walker's eye (level at least, [`SUMMIT_UP`] at most).
    /// Where, the yaw and the pitch. None in a world with no mountain
    /// that near.
    pub fn start_at_mountain(&self) -> Option<(Vec3, f32, f32)> {
        let (at, peak) = self.land.vantage(MOUNTAIN_REACH)?;
        let to = Vec2::new(peak.x, peak.z) - at;
        let looking = to.try_normalize()?;
        let ground = self.land.height(at.x, at.y);
        let up = (peak.y - (ground + 0.05 + crate::walk::EYE)).atan2(to.length());
        Some((
            Vec3::new(at.x, ground + 0.05, at.y),
            looking.x.atan2(-looking.y),
            up.clamp(0.0, SUMMIT_UP),
        ))
    }

    /// Where a walk asked to start `from` there starts, the way it is
    /// turned (yaw) and how far up it looks (pitch): [`LOOK_UP`] before
    /// anything built. [`Country::start`] where the world has no such
    /// place near its middle.
    pub fn start_from(&self, from: Start) -> (Vec3, f32, f32) {
        let before = |(at, yaw): (Vec3, f32)| (at, yaw, LOOK_UP);
        let found = match from {
            Start::Mountain => self.start_at_mountain(),
            _ => from
                .place()
                .and_then(|place| self.start_before(place))
                .map(before),
        };
        found.unwrap_or_else(|| before(self.start()))
    }
}

/// Where one stands before the first door of what is built on `stand`,
/// outside it, and the way to look: along the door's way in.
fn before_door(stand: &Stand) -> Option<(Vec2, Vec2)> {
    let door = kinds::build(stand.kind, &stand.lot)
        .doors
        .first()
        .copied()?;
    let at = |p: Vec3| stand.at(p.x, p.z);
    let (outside, inside) = (at(door.outside), at(door.inside));
    Some((outside, (inside - outside).try_normalize()?))
}

/// Of what `in_tile` gives for each tile (each thing in the tile it is
/// asked for, at `at`), the nearest the middle of the world within three
/// rings of tiles round it. The middle is a corner of four tiles, so a
/// ring's tiles are no guide to how near a thing is: the rings are asked
/// in turn, the nearest of all kept, until no tile of the next ring comes
/// as near as that (ring `r + 1` is `r` tiles from the middle at its
/// nearest: the next ring is always asked after the first).
fn nearest_by<T>(in_tile: impl Fn(Tile) -> Vec<T>, at: impl Fn(&T) -> Vec2) -> Option<T> {
    let mut best: Option<(f32, T)> = None;
    for r in 0..=3i32 {
        if best
            .as_ref()
            .is_some_and(|(d, _)| *d < (r - 1) as f32 * land::TILE)
        {
            break;
        }
        for j in -r..=r {
            for i in -r..=r {
                if i.abs().max(j.abs()) != r {
                    continue;
                }
                for thing in in_tile((i, j)) {
                    let d = at(&thing).length();
                    if best.as_ref().is_none_or(|(least, _)| d < *least) {
                        best = Some((d, thing));
                    }
                }
            }
        }
    }
    best.map(|(_, thing)| thing)
}

/// The city nearest the middle of the world (the tiles round it, ring
/// by ring, three rings at most), else the nearest town.
pub(crate) fn home(land: &Land) -> Option<Site> {
    let mut towns: Vec<Site> = Vec::new();
    for r in 0..=3i32 {
        for j in -r..=r {
            for i in -r..=r {
                if i.abs().max(j.abs()) == r {
                    towns.extend(land.town((i, j)));
                }
            }
        }
        if towns.iter().any(|t| t.place == Place::City) {
            break;
        }
    }
    let near = |a: &&Site, b: &&Site| a.at.length().total_cmp(&b.at.length());
    let city = towns.iter().filter(|t| t.place == Place::City).min_by(near);
    city.or_else(|| towns.iter().min_by(near)).copied()
}

/// What the ground under a lot is: whether all of it and a metre round is
/// dry and off the roads (a village's fronts stand 2.5 m off the road's
/// edge), and how far it falls: the drawn ground's, as its floor is
/// ([`ground_under`]: the same points, the same height).
pub(crate) fn looked(land: &Land, s: &Stand) -> (bool, bool, f32) {
    let (dry, clear, _) = looked_in(land, s, 1.0);
    let (hi, lo) = ground_under(land, s);
    (dry, clear, hi - lo)
}

/// The same over the lattice points on the lot and within `margin` of it
/// (a town's lot, its front at a road's edge, is looked at on itself).
pub(crate) fn looked_in(land: &Land, s: &Stand, margin: f32) -> (bool, bool, f32) {
    let (mut dry, mut clear) = (true, true);
    let (mut hi, mut lo) = (f32::MIN, f32::MAX);
    for p in under_by(s, margin) {
        let g = land.sample(p, None);
        dry &= g.dry();
        clear &= !matches!(g.surface, Surface::Road | Surface::Lane);
        let h = land.height(p.x, p.y);
        (hi, lo) = (hi.max(h), lo.min(h));
    }
    (dry, clear, (hi - lo).max(0.0))
}

/// A town's lot's ground, the lattice walked once: whether it is dry and
/// off the roads on the lot itself (its front stands at a street's edge),
/// how far it falls there, and its floor (the highest ground under it and
/// 3 m round, as [`ground_under`] has it).
pub(crate) fn lot_ground(land: &Land, s: &Stand) -> (bool, bool, f32, f32) {
    let mut clear = true;
    let (mut hi, mut lo, mut floor) = (f32::MIN, f32::MAX, f32::MIN);
    for p in under(s) {
        let h = land.height(p.x, p.y);
        floor = floor.max(h);
        if s.holds(p, 0.0) {
            let g = land.sample(p, None);
            if !g.dry() {
                return (false, clear, 0.0, floor);
            }
            clear &= !matches!(g.surface, Surface::Road | Surface::Lane);
            (hi, lo) = (hi.max(h), lo.min(h));
        }
    }
    if floor == f32::MIN {
        let c = s.centre();
        floor = land.height(c.x, c.y);
    }
    (true, clear, (hi - lo).max(0.0), floor)
}

/// What a site wants that is built here, in order (the first nearest
/// the middle), each with a lot size.
fn wanted(site: &Site, rng: &mut Rng) -> Vec<(Kind, Vec2)> {
    let mut out = Vec::new();
    for &(want, n) in site.wants() {
        let land::Want::Has(kind) = want else {
            continue;
        };
        for _ in 0..n {
            let need = kind.need();
            let size = need.min + (need.max - need.min) * Vec2::new(rng.unit(), rng.unit()) * 0.4;
            out.push((kind, size));
        }
    }
    // The church first, then the larger, then the rest as they come.
    let rank = |k: Kind| match role(k) {
        Role::Great | Role::Parish => 0,
        _ => 1,
    };
    out.sort_by_key(|&(k, _)| rank(k));
    out
}

/// A village's or a hamlet's buildings, along the roads and lanes
/// through its pad: each fronting the road, set back from its edge,
/// none on another, on a road or in water, the church nearest the middle.
fn village(land: &Land, site: &Site, rng: &mut Rng) -> Vec<Stand> {
    let r = site.radius();
    let works = land.works(land::tile_of(site.at));
    // The places a front can stand: beside each road, every few metres.
    let mut spots: Vec<(Vec2, Vec2, f32)> = Vec::new();
    for road in works.roads() {
        for (a, b) in road.pts.iter().zip(road.pts.iter().skip(1)) {
            let Some(along) = (*b - *a).try_normalize() else {
                continue;
            };
            let n = Vec2::new(-along.y, along.x);
            let len = a.distance(*b);
            let mut t = 0.0;
            while t < len {
                let p = *a + along * t;
                if p.distance(site.at) < r {
                    for side in [n, -n] {
                        spots.push((p + side * (road.half + 2.5), side, p.distance(site.at)));
                    }
                }
                t += 3.0;
            }
        }
    }
    spots.sort_by(|a, b| a.2.total_cmp(&b.2));
    let mut out: Vec<Stand> = Vec::new();
    for (kind, size) in wanted(site, rng) {
        // The church takes the spot nearest the middle; the rest a spot
        // among the nearest few free ones.
        let skip = if out.is_empty() { 0 } else { rng.below(3) };
        let mut tried = 0;
        for &(front, out_of, _) in &spots {
            // The lot's front middle at `front`, its front facing the road.
            let facing = -out_of;
            let z = -facing;
            let x = Vec2::new(z.y, -z.x);
            let stand = Stand {
                kind,
                lot: Lot {
                    size,
                    seed: rng.next_u64(),
                    district: District::Poor,
                },
                corner: front - x * size.x * 0.5,
                facing,
                of: site.place,
                paved: false,
                deck: None,
            };
            let fits = stand
                .corners()
                .iter()
                .all(|c| c.distance(site.at) <= r + 6.0)
                && out.iter().all(|o| !o.meets(&stand, 2.0));
            if !fits {
                continue;
            }
            let (dry, clear, fall) = looked(land, &stand);
            if !(dry && clear && fall <= ROW_FALL) {
                continue;
            }
            if tried < skip {
                tried += 1;
                continue;
            }
            out.push(stand);
            break;
        }
    }
    out
}

/// What stands on a castle's site whose wards are not built (it is no
/// broad height's, or they would stand in water): a castle or a keep in
/// its bailey on one lot about the site's middle, no larger than its kind
/// builds on (the wards' ground is more than any one castle's lot).
pub(crate) fn lone_castle(land: &Land, site: &Site, rng: &mut Rng) -> Vec<Stand> {
    let mut site = *site;
    if let Some(kind) = site.kind() {
        site.half = site.half.min(kind.need().max * 0.5);
    }
    lone(land, &site, rng)
}

/// A site that is one lot: what stands on it. The lot is the site's own,
/// or, where its kind wants more ground than the site was given (a
/// windmill's sails, a ruined abbey's nave), as much as the kind wants
/// about the same middle, its front the same way.
fn lone(land: &Land, site: &Site, rng: &mut Rng) -> Vec<Stand> {
    let (corner, x, z) = site.frame();
    let size = site.half * 2.0;
    let kind = match site.place {
        Place::Shrine if rng.chance(0.5) => Kind::Shrine,
        // Over a river near a city, a bridge with a gate tower.
        Place::Bridge if near_city(land, site.at) => Kind::FortifiedBridge,
        _ => match site.kind() {
            Some(kind) => kind,
            None => return Vec::new(),
        },
    };
    let need = kind.need();
    let mut want = size.max(need.min);
    if kind == Kind::BurntRow {
        want = need.max;
    }
    // A crossing's site runs between the road's first and last points over
    // the water: its lot reaches a road's step (8 m) on to each bank. Too
    // long, and the land's own deck, or the road through the water, stays.
    let mut level = site.level;
    if crossing(kind) {
        want.x = size.x + 2.0 * (crate::land::SPAN - 1.0);
        // (Its parapets a metre clear of the road's edges: a road may
        // bend as it comes on to it.)
        want.y = (size.y + 2.0).clamp(need.min.y, need.max.y);
        if want.x > need.max.x {
            return Vec::new();
        }
    }
    let mut mid = corner + x * (size.x * 0.5) + z * (size.y * 0.5);
    let (mut x, mut z) = (x, z);
    if crossing(kind) {
        // A crossing's front is upstream (a bridge's cutwaters face the
        // flow): the side where the water stands higher.
        let level = |side: f32| {
            land.water(mid - z * side * (want.y * 0.5 + 6.0))
                .map_or(f32::MIN, |w| w.1)
        };
        if level(-1.0) > level(1.0) {
            (x, z) = (-x, -z);
        }
    }
    let end = |mid: Vec2, u: f32| {
        let p = mid + x * u;
        land.height(p.x, p.y)
    };
    if matches!(kind, Kind::Bridge | Kind::FortifiedBridge) {
        // A bridge's banks are level with each other: where the road
        // climbs across the river, the land's own sloping deck stays.
        let (a, b) = (end(mid, -want.x * 0.5), end(mid, want.x * 0.5));
        let water = land.water(site.at).map_or(f32::MIN, |w| w.1);
        level = (a + b) * 0.5;
        // And the road runs on straight past both its ends (a bridge laid
        // straight across a bend would stand off the road).
        let on_road = |u: f32, v: f32| {
            let p = mid + x * u + z * v;
            matches!(land.sample(p, None).surface, Surface::Road | Surface::Lane)
        };
        let straight = [-want.x * 0.5 - 3.0, want.x * 0.5 + 3.0]
            .iter()
            .all(|&u| on_road(u, -2.0) && on_road(u, 2.0));
        if (a - b).abs() > 0.6 || level < water + 0.5 || !straight {
            return Vec::new();
        }
    }
    if kind == Kind::SteppingStones {
        // Stepping stones for those on foot beside the ford the carts
        // wade (the road), from bank to bank at the banks' level.
        want.y = need.min.y + 0.5;
        mid += z * (size.y * 0.5 + 1.0 + want.y * 0.5);
        // (On the lower bank's level: its first stone is a step up from either.)
        let (a, b) = (end(mid, -want.x * 0.5), end(mid, want.x * 0.5));
        if (a - b).abs() > 1.0 {
            return Vec::new();
        }
        level = a.min(b);
    }
    vec![Stand {
        kind,
        lot: Lot {
            size: want,
            seed: rng.next_u64(),
            district: District::Poor,
        },
        corner: mid - x * want.x * 0.5 - z * want.y * 0.5,
        facing: -z,
        of: site.place,
        paved: false,
        deck: crossing(kind).then_some(level),
    }]
}

/// Whether a city's middle is within 900 m of `p`.
fn near_city(land: &Land, p: Vec2) -> bool {
    let t = land::tile_of(p);
    (-1..=1).any(|dj| {
        (-1..=1).any(|di| {
            land.town((t.0 + di, t.1 + dj))
                .is_some_and(|c| c.place == Place::City && c.at.distance(p) < 900.0)
        })
    })
}

/// Whether a kind crosses water on the road's level: it stands on no
/// plinth, and its lot's level is the road's over the water.
pub fn crossing(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Bridge | Kind::HouseBridge | Kind::FortifiedBridge | Kind::SteppingStones
    )
}

/// How far a lot's floor stands over the highest ground under it.
pub(crate) const OVER: f32 = 0.02;

/// The steps the world builds before the doors of `s` ([`crate::world::lot_steps`]), on the map.
fn steps_of(land: &Land, s: &Stand) -> Vec<[Vec2; 4]> {
    let level = level_of(land, s);
    let built = crate::kinds::build(s.kind, &s.lot);
    crate::world::lot_steps(&built, s.lot.size, |p| {
        let w = s.at(p.x, p.y);
        land.height(w.x, w.y) - level
    })
    .into_iter()
    .map(|(b, _, _)| b.map(|p| s.at(p.x, p.y)))
    .collect()
}

/// The level of a lot's floor: the highest ground under it, or for a
/// crossing its deck (the road's level over the water).
pub fn level_of(land: &Land, s: &Stand) -> f32 {
    match s.deck {
        Some(deck) => deck,
        None => ground_under(land, s).0 + OVER,
    }
}

/// The tiles whose plans can hold a stand reaching into cell `(i, j)`.
pub fn tiles_round(i: i32, j: i32) -> Vec<Tile> {
    let r = crate::world::cell_rect(i, j);
    let mut out = Vec::new();
    for p in [
        r.lo - 200.0,
        r.hi + 200.0,
        Vec2::new(r.lo.x - 200.0, r.hi.y + 200.0),
        Vec2::new(r.hi.x + 200.0, r.lo.y - 200.0),
    ] {
        let t = land::tile_of(p);
        if !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    type Heights = HashMap<(i32, i32), Vec<f32>>;

    /// One height: a lot is judged on the ground that is drawn. Over lots
    /// of the tile where each of worlds 1 and 4 starts, how far `looked`
    /// finds the ground under a lot to fall is the span of the drawn mesh's
    /// points under it (and 3 m round), and the lot's floor stands on
    /// their top.
    #[test]
    fn a_lot_is_judged_on_the_ground_that_is_drawn() -> Result<(), String> {
        let seeds: Vec<u32> = vec![1, 4];
        let counted = work::par_map(&seeds, &work::Budget::process(), |&seed| {
            let mut looked_at = 0;
            let country = Country::new(seed);
            let land = &country.land;
            let start = country.start().0;
            let plan = country.plan(land::tile_of(Vec2::new(start.x, start.z)));
            // (Each cell's mesh: the heights it draws at each lattice point.)
            let mut cells: HashMap<(i32, i32), Heights> = HashMap::new();
            'lots: for s in plan
                .stands
                .iter()
                .filter(|s| !crossing(s.kind) && s.deck.is_none())
                .step_by(5)
                .take(80)
            {
                let r = s.bounds().grown(STEP * 2.0);
                let (lo, hi) = ((r.lo / STEP).floor(), (r.hi / STEP).ceil());
                let (mut top, mut low) = (f32::MIN, f32::MAX);
                for j in lo.y as i32..=hi.y as i32 {
                    for i in lo.x as i32..=hi.x as i32 {
                        let p = Vec2::new(i as f32, j as f32) * STEP;
                        if !s.holds(p, STEP * 1.5) {
                            continue;
                        }
                        // The heights the cell's mesh draws at this point.
                        let c = crate::world::cell_of(p + 0.01);
                        let points = cells.entry(c).or_insert_with(|| {
                            let mut at = Heights::new();
                            for v in &land.mesh(c.0, c.1).ground.vertices {
                                let q = (Vec2::new(v.pos[0], v.pos[2]) / STEP).round();
                                at.entry((q.x as i32, q.y as i32))
                                    .or_default()
                                    .push(v.pos[1]);
                            }
                            at
                        });
                        let hs = points.get(&(i, j)).cloned().unwrap_or_default();
                        let (a, b) = hs
                            .iter()
                            .fold((f32::MAX, f32::MIN), |(a, b), &h| (a.min(h), b.max(h)));
                        // (A cliff's foot and top: not a lot to judge here.)
                        if hs.is_empty() || b - a > 1e-3 {
                            continue 'lots;
                        }
                        top = top.max(b);
                        low = low.min(a);
                    }
                }
                let (_, _, fall) = looked(land, s);
                assert!(
                    (fall - (top - low)).abs() < 0.01,
                    "seed {seed}: the {} at {:.1} is judged to fall {fall:.3} m; the drawn ground under it falls {:.3} m",
                    s.kind.name(),
                    s.corner,
                    top - low
                );
                let floor = level_of(land, s);
                assert!(
                    (floor - 0.02 - top).abs() < 0.01,
                    "seed {seed}: the {}'s floor at {floor:.3}, the drawn ground's top under it at {top:.3}",
                    s.kind.name()
                );
                looked_at += 1;
            }
            looked_at
        });
        let mut looked_at = 0;
        for (made, seed) in counted.into_iter().zip(&seeds) {
            looked_at += made.unwrap_or_else(|_| panic!("seed {seed}: a lot is misjudged (above)"));
        }
        assert!(looked_at > 25, "only {looked_at} lots looked at");
        Ok(())
    }

    /// What is nearest the middle of the world is so whichever tile it is
    /// in: the middle is a corner of four tiles, and a thing metres from it
    /// in one of the other three is nearer than one far off in tile (0, 0),
    /// as one in a ring further out may be. Law: the nearest of all the
    /// things in the tiles within three rings, for things anywhere; and no
    /// tile is asked that could hold nothing nearer.
    #[test]
    fn a_walk_starts_where_start_says_at_the_nearest_across_the_tiles_corners() {
        use std::cell::RefCell;
        let search = |things: &[Vec2]| {
            let asked = RefCell::new(Vec::new());
            let found = nearest_by(
                |t| {
                    asked.borrow_mut().push(t);
                    let mut here = things.to_vec();
                    here.retain(|p| land::tile_of(*p) == t);
                    here
                },
                |p| *p,
            );
            (found, asked.into_inner())
        };
        let far = Vec2::splat(2000.0);
        for near in [
            Vec2::new(-5.0, 10.0),
            Vec2::new(10.0, -5.0),
            Vec2::new(-5.0, -5.0),
        ] {
            assert_ne!(land::tile_of(near), (0, 0));
            assert_eq!(search(&[far, near]).0, Some(near));
        }
        // One in a ring further out, nearer than one in the first.
        let (corner, out) = (Vec2::splat(3000.0), Vec2::new(-3100.0, 5.0));
        assert_eq!(land::tile_of(out), (-2, 0));
        assert_eq!(search(&[corner, out]).0, Some(out));
        // Near the middle, the four tiles round it and their ring are
        // asked, and none beyond.
        let (found, asked) = search(&[Vec2::splat(10.0)]);
        assert_eq!((found, asked.len()), (Some(Vec2::splat(10.0)), 9));
        // With nothing anywhere: every tile of the three rings once, and none found.
        let (found, asked) = search(&[]);
        assert_eq!(found, None);
        let tiles: std::collections::HashSet<Tile> = asked.iter().copied().collect();
        assert_eq!((asked.len(), tiles.len()), (49, 49));
        // Things anywhere: the nearest of all that are in those tiles.
        let reach = 4.0 * land::TILE;
        for seed in 0..200u64 {
            let mut rng = Rng::new(mix(seed, 0x4ea2));
            let things: Vec<Vec2> = (0..1 + rng.below(4))
                .map(|_| Vec2::new(rng.range(-reach, reach), rng.range(-reach, reach)))
                .collect();
            let within = |p: &&Vec2| {
                let (i, j) = land::tile_of(**p);
                (-3..=3).contains(&i) && (-3..=3).contains(&j)
            };
            let nearest = things
                .iter()
                .filter(within)
                .min_by(|a, b| a.length().total_cmp(&b.length()))
                .copied();
            assert_eq!(search(&things).0, nearest, "of {things:?}");
        }
    }

    /// Where the world has no such place near its middle, a walk asked to
    /// start there starts where any walk does: nothing found is no start
    /// (asked here of a place that builds nothing to stand before, an
    /// orchard: every world has castles and ruins within its three rings),
    /// and a start from the castle or the ruin is that place's own, else
    /// the ordinary one, the same each time.
    #[test]
    fn a_walk_starts_where_start_says_or_where_any_walk_does() {
        let country = Country::new(1);
        assert_eq!(country.nearest(Place::Orchard).map(|s| s.at), None);
        assert_eq!(country.start_before(Place::Orchard), None);
        let before = |(at, yaw): (Vec3, f32)| (at, yaw, LOOK_UP);
        let ordinary = before(country.start());
        assert_eq!(country.start_from(Start::Cathedral), ordinary);
        for (_, start) in Start::ALL {
            let from = country.start_from(start);
            let own = match (start, start.place()) {
                (Start::Mountain, _) => country.start_at_mountain(),
                (_, Some(place)) => country.start_before(place).map(before),
                (_, None) => continue,
            };
            assert_eq!(from, own.unwrap_or(ordinary));
            assert_eq!(from, Country::new(1).start_from(start));
            assert!(
                from.0.is_finite() && from.1.is_finite() && from.2.is_finite(),
                "{start:?}: {from:?}"
            );
        }
    }

    /// A walk below the mountain starts on the land's own ground at the
    /// place the land gives, looking at the summit: in the first world of
    /// 1-10 with a mountain near its middle, the walker's feet are on the
    /// ground there, the way it is turned is the way to the summit, it
    /// looks up no further than the summit stands over its eye (so the
    /// summit is in the picture, at its middle where that is 22 degrees
    /// up or less), and along that line from its eye no ground it walks
    /// on stands in the way, every 8 m of the first 400 m.
    #[test]
    fn a_walk_below_the_mountain_looks_at_its_summit() {
        let near = (1..=10u32).find(|&seed| Land::new(seed).vantage(MOUNTAIN_REACH).is_some());
        let Some(seed) = near else {
            panic!("no mountain near the middle of ten worlds");
        };
        let country = Country::new(seed);
        let (Some((at, peak)), Some((feet, yaw, pitch))) = (
            country.land.vantage(MOUNTAIN_REACH),
            country.start_at_mountain(),
        ) else {
            panic!("seed {seed}: no start below its mountain");
        };
        assert_eq!(Vec2::new(feet.x, feet.z), at, "seed {seed}");
        let ground = country.land.height(at.x, at.y);
        assert!((feet.y - ground - 0.05).abs() < 1e-3, "seed {seed}: {feet}");
        // (Yaw 0 looks along -z, a quarter turn right of it along +x.)
        let looking = Vec2::new(yaw.sin(), -yaw.cos());
        let top = Vec2::new(peak.x, peak.z);
        let way = (top - at).normalize();
        assert!(
            looking.dot(way) > 0.9999,
            "seed {seed}: looking {looking}, the summit {way}"
        );
        let eye = feet.y + crate::walk::EYE;
        let far = at.distance(top);
        let up = (peak.y - eye).atan2(far);
        assert!(
            pitch > 0.0 && (pitch - up.min(SUMMIT_UP)).abs() < 1e-4,
            "seed {seed}: looking {pitch} up, the summit {up} up"
        );
        // (Half the picture's height is more than the summit can be over its middle.)
        assert!(up - pitch < 0.3, "seed {seed}: the summit {up} up");
        assert!(
            crate::land::clear_foreground(
                at,
                ground + crate::walk::EYE,
                top,
                peak.y,
                400.0,
                |x, z| { country.land.height(x, z) }
            ),
            "seed {seed}: foreground terrain hides the summit"
        );
        assert_eq!(country.start_from(Start::Mountain), (feet, yaw, pitch));
    }

    /// A world with no mountain near its middle starts a walk asked to
    /// begin below one where any walk starts, looking up as there. The
    /// first world of 1-10 with none within [`MOUNTAIN_REACH`].
    #[test]
    fn a_walk_below_no_mountain_starts_before_the_cathedral() {
        let seed = (1..=10u32)
            .find(|&seed| Land::new(seed).vantage(MOUNTAIN_REACH).is_none())
            .expect("at least one world of 1-10 has no mountain within MOUNTAIN_REACH");
        let country = Country::new(seed);
        assert_eq!(country.start_at_mountain(), None, "seed {seed}");
        let (at, yaw) = country.start();
        assert_eq!(
            country.start_from(Start::Mountain),
            (at, yaw, LOOK_UP),
            "seed {seed}"
        );
    }

    /// A walk from the aqueduct starts outside its lot, looking straight
    /// through an arch that stands: clear air at the eye from there to
    /// behind the arcade, an arch's crown overhead on the way, and the
    /// walker walks it. So where the lot's middle is a pier (an arcade of
    /// an even number of bays) as where it is an arch's opening, however
    /// the lot is turned.
    #[test]
    fn a_walk_starts_where_start_says_looking_through_an_arch_of_the_aqueduct() -> Result<(), String>
    {
        use crate::kinds::tests::solid_of;
        use crate::walk::{Walker, tests::follow};
        let (mut piers, mut openings) = (0, 0);
        let widths = [36.0, 38.0, 42.0, 44.0, 48.0, 50.0, 54.0];
        for (k, wide) in widths.into_iter().enumerate() {
            let lot = Lot {
                size: Vec2::new(wide, 9.0),
                seed: k as u64 + 1,
                district: District::default(),
            };
            let stand = Stand {
                kind: Kind::Aqueduct,
                lot,
                corner: Vec2::new(300.0, -120.0),
                facing: Vec2::from_angle(k as f32 * 0.9),
                of: Place::Aqueduct,
                paved: false,
                deck: None,
            };
            let name = format!("the aqueduct {wide} m long");
            let (at, looking) = before_door(&stand).ok_or(format!("{name}: no start"))?;
            // In the lot's own frame, where it is built.
            let (x, z) = stand.axes();
            let own =
                |p: Vec2| Vec3::new((p - stand.corner).dot(x), 0.0, (p - stand.corner).dot(z));
            let (from, to) = (own(at), own(at + looking * (lot.size.y + 2.0)));
            assert!(from.z < 0.0 && to.z > lot.size.y, "{name}: from {from}");
            assert!((to.x - from.x).abs() < 1e-2, "{name}: looking askew");
            let solid = solid_of(&kinds::build(Kind::Aqueduct, &lot).whole(), &lot);
            let eye = Vec3::Y * 1.6;
            for i in 0..=44 {
                let p = from.lerp(to, i as f32 / 44.0) + eye;
                assert!(
                    solid.push(p, 0.3).is_none(),
                    "{name}: stone before the eye at {p}"
                );
            }
            let over = solid.headroom(from.with_z(lot.size.y * 0.5) + Vec3::Y * 0.1);
            assert!(
                over.is_some_and(|h| h > 5.0),
                "{name}: {over:?} m under what it looks through"
            );
            let mut walker = Walker::new(from, 0.0);
            follow(&mut walker, &solid, &[to], false).map_err(|e| format!("{name}: {e}"))?;
            let middle = Vec3::new(lot.size.x * 0.5, 1.6, lot.size.y * 0.5);
            if solid.push(middle, 0.3).is_some() {
                piers += 1;
            } else {
                openings += 1;
            }
        }
        assert!(
            piers > 0 && openings > 0,
            "{piers} with a pier at the lot's middle, {openings} with an opening"
        );
        Ok(())
    }

    /// A tile's plan is worked out once, however many workers ask for it
    /// at the same time (a city's takes half a second and more: the walker
    /// leaving a town is held while every worker works out the same one):
    /// four workers asking at once for the start's tile make one plan.
    #[test]
    fn a_plan_is_worked_out_once_when_many_ask_for_it_at_once() {
        let country = Country::new(1);
        let home = country.home().map(|h| land::tile_of(h.at));
        assert!(home.is_some(), "no city to start in");
        let t = home.unwrap_or((0, 0));
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| country.plan(t));
            }
        });
        let made = country.plans.made();
        assert_eq!(
            made, 1,
            "four workers asking at once made {made} plans of one tile"
        );
    }

    /// Of two tiles at the middle of worlds 1 and 2, two things.
    ///
    /// A village keeps its houses along the road: its lots front the road
    /// 2.5 m off its edge, and are judged dry and off the road on
    /// themselves and a metre round, so over the villages and hamlets
    /// most of what they want is built (724 of 808 over worlds 1-3 when
    /// written; one in eight of a hamlet before the fix), and none keeps
    /// less than a third.
    ///
    /// A lone site is built on its own lot: the land's site is the lot the
    /// country builds (so what the land checks of a site's ground, water and
    /// neighbours holds of the building), crossings apart: every lone site.
    #[test]
    fn a_village_keeps_its_roadside_lots_and_a_lone_site_its_own() {
        let (mut wants, mut built, mut villages, mut lone_sites) = (0, 0, 0, 0);
        for seed in 1..=2u32 {
            let land = Land::new(seed);
            for t in [(0, 0), (1, 0)] {
                let sites = land.sites(t);
                for site in sites.iter().filter(|s| {
                    land::tile_of(s.at) == t && matches!(s.place, Place::Village | Place::Hamlet)
                }) {
                    let want = wanted(site, &mut Rng::new(1)).len();
                    let got = village(&land, site, &mut Rng::new(mix(site.seed, 0xc0a7))).len();
                    assert!(
                        3 * got >= want,
                        "seed {seed}: the {:?} at {:.0} built {got} of the {want} it wants",
                        site.place,
                        site.at
                    );
                    wants += want;
                    built += got;
                    villages += 1;
                }
                for site in sites.iter().filter(|s| !s.round) {
                    let stands = lone(&land, site, &mut Rng::new(1));
                    let Some(s) = stands.first().filter(|s| !crossing(s.kind)) else {
                        continue;
                    };
                    lone_sites += 1;
                    assert!(
                        (s.lot.size - site.half * 2.0).abs().max_element() < 0.01
                            && s.centre().distance(site.at) < 0.01,
                        "seed {seed}: the {} of a {} at {} is built on {} about {}, its site is {}",
                        s.kind.name(),
                        site.place.name(),
                        site.at,
                        s.lot.size,
                        s.centre(),
                        site.half * 2.0,
                    );
                }
            }
        }
        assert!(villages >= 1, "only {villages} villages");
        assert!(
            100 * built >= 85 * wants,
            "{built} of {wants} built in {villages} villages"
        );
        assert!(lone_sites > 3, "{lone_sites} lone sites");
    }
}
