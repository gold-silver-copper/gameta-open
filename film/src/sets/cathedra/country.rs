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
//! - The rest stand on their own site's lot: a farm's house, barn, stable
//!   and well round its yard; a monastery; a castle (on a crag top too
//!   small for the castle kind, a keep in a ring of walls with a gate); a
//!   watermill; a wayside cross; a hermit's cell.
//!
//! Every stand's lot is level (the kinds build on a flat lot): its floor
//! is at the highest ground under it, and the world raises a plinth from
//! the land up to it, with steps down from any door that stands above
//! the ground (`world.rs`). Nothing here reads the GPU or the frame;
//! everything is pure and the same in any order.

use crate::sets::cathedra::geom::{self, Builder, Mesh, mat};
use crate::sets::cathedra::kinds::{self, District, Kind, Lot};
use crate::sets::cathedra::land::{self, Land, Place, STEP, Site, Surface, Tile};
use crate::sets::cathedra::town::{Rect, Role, Town, role};
use glam::{Vec2, Vec3};
use seed::{Rng, mix};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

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

    /// Its corners, counter-clockwise seen from above (y up).
    pub fn corners(&self) -> [Vec2; 4] {
        let s = self.lot.size;
        [
            self.at(0.0, 0.0),
            self.at(s.x, 0.0),
            self.at(s.x, s.y),
            self.at(0.0, s.y),
        ]
    }

    /// The box round it on the ground.
    pub fn bounds(&self) -> Rect {
        let c = self.corners();
        let lo = c.iter().copied().fold(Vec2::splat(f32::MAX), Vec2::min);
        let hi = c.iter().copied().fold(Vec2::splat(f32::MIN), Vec2::max);
        Rect { lo, hi }
    }

    /// Whether `p` is on the lot, or within `margin` of it.
    pub fn holds(&self, p: Vec2, margin: f32) -> bool {
        let (x, z) = self.axes();
        let d = p - self.corner;
        let (u, v) = (d.dot(x), d.dot(z));
        u >= -margin
            && v >= -margin
            && u <= self.lot.size.x + margin
            && v <= self.lot.size.y + margin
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
        // Separating axes: the two lots' own.
        let (a, b) = (self.corners(), o.corners());
        let (ax, az) = self.axes();
        let (bx, bz) = o.axes();
        [ax, az, bx, bz].iter().all(|&axis| {
            let span = |c: &[Vec2; 4]| {
                c.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                    let d = p.dot(axis);
                    (lo.min(d), hi.max(d))
                })
            };
            let ((a0, a1), (b0, b1)) = (span(&a), span(&b));
            a0 < b1 + gap && b0 < a1 + gap
        })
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
                _ => lone(land, &site, &mut rng),
            };
            plan.stands.extend(stands);
        }
        for (s, n) in plan.stands.iter().zip(0u32..) {
            let c = crate::sets::cathedra::world::cell_of(s.centre());
            plan.cells.entry(c).or_default().push(n);
        }
        plan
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

/// The land and what stands on it, worked out as it is asked for and
/// kept a tile at a time (forgotten when many are kept, and worked out
/// the same again). Shared by the world's workers.
pub struct Country {
    pub seed: u32,
    pub war: crate::sets::cathedra::kinds::War,
    pub land: Land,
    /// The city nearest the middle of the world, where a walker starts
    /// (else the nearest town): its seed is the world's, so the next
    /// world's first cathedral is the next design. (Worked out when first
    /// asked for, on whichever thread asks: not when made.)
    home: OnceLock<Option<Site>>,
    plans: Mutex<HashMap<Tile, Arc<OnceLock<Arc<Plan>>>>>,
    /// (For the tests: how many plans have been worked out.)
    #[cfg(test)]
    made: std::sync::atomic::AtomicUsize,
}

impl Country {
    /// The country of `seed`, with nothing of it worked out yet.
    pub fn new(seed: u32) -> Country {
        Country::at_war(seed, crate::sets::cathedra::kinds::War::Peace)
    }

    /// The same, the town having been through `war`.
    pub fn at_war(seed: u32, war: crate::sets::cathedra::kinds::War) -> Country {
        Country {
            war,
            seed,
            land: Land::new(seed),
            home: OnceLock::new(),
            plans: Mutex::default(),
            #[cfg(test)]
            made: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    fn home(&self) -> Option<Site> {
        *self.home.get_or_init(|| home(&self.land))
    }

    /// What stands in tile `t`.
    pub fn plan(&self, t: Tile) -> Arc<Plan> {
        land::asked();
        // The tile's place, taken under the lock; the plan made outside it
        // (making one asks the land, which other workers share) by the first
        // to ask, while any other asking for the same tile waits for it.
        let slot = {
            let mut kept = self.plans.lock().unwrap_or_else(PoisonError::into_inner);
            if kept.len() >= 24 && !kept.contains_key(&t) {
                kept.clear();
            }
            kept.entry(t).or_default().clone()
        };
        slot.get_or_init(|| {
            #[cfg(test)]
            self.made.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Arc::new(Plan::new(self, t))
        })
        .clone()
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
    let (mut dry, mut clear) = (true, true);
    let (mut hi, mut lo, mut floor) = (f32::MIN, f32::MAX, f32::MIN);
    for p in under(s) {
        let h = land.height(p.x, p.y);
        floor = floor.max(h);
        if s.holds(p, 0.0) {
            let g = land.sample(p, None);
            dry &= g.dry();
            clear &= !matches!(g.surface, Surface::Road | Surface::Lane);
            (hi, lo) = (hi.max(h), lo.min(h));
        }
    }
    if floor == f32::MIN {
        let c = s.centre();
        floor = land.height(c.x, c.y);
    }
    (dry, clear, (hi - lo).max(0.0), floor)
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
    for road in &works.roads {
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
        want.x = size.x + 2.0 * (crate::sets::cathedra::land::SPAN - 1.0);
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
    if kind == Kind::Ford {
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
        Kind::Bridge | Kind::HouseBridge | Kind::FortifiedBridge | Kind::Ford
    )
}

/// How far a lot's floor stands over the highest ground under it.
pub(crate) const OVER: f32 = 0.02;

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
    let r = crate::sets::cathedra::world::cell_rect(i, j);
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

/// Metres between trees in a wood (and an orchard's rows).
const GROVE: f32 = 6.4;

/// The trees of cell `(i, j)` where the land's cover has them (a wood
/// thick, an orchard in rows, here and there one in a meadow or on the
/// heath), none on a lot of `lots`: their trunks (solid) and their crowns
/// (drawn only: the walker passes under and through leaves).
pub fn trees(land: &Land, i: i32, j: i32, lots: &[Stand]) -> (Mesh, Mesh) {
    use crate::sets::cathedra::land::Cover;
    let (mut trunks, mut crowns) = (Builder::default(), Builder::default());
    trunks.of(mat::WOOD);
    crowns.of(mat::LEAF);
    let min = Vec2::new(i as f32, j as f32) * land::CELL;
    let n = (land::CELL / GROVE) as i32;
    for gj in 0..n {
        for gi in 0..n {
            let (qi, qj) = (i * n + gi, j * n + gj);
            let h = seed::cell(land.seed, 0x7ee5, qi, qj);
            let jitter = Vec2::new(seed::unit(h), seed::unit(h.rotate_left(17)));
            let square = min + Vec2::new(gi as f32, gj as f32) * GROVE;
            let wild = square + jitter * GROVE;
            let row = square + Vec2::splat(GROVE * 0.5);
            let roll = seed::unit(h.rotate_left(34));
            let (p, kind) = match land.cover(wild) {
                Cover::Forest if roll < 0.8 => (wild, Cover::Forest),
                Cover::Meadow | Cover::Field if roll < 0.012 => (wild, Cover::Meadow),
                Cover::Heath | Cover::Marsh if roll < 0.05 => (wild, Cover::Heath),
                _ if land.cover(row) == Cover::Orchard => (row, Cover::Orchard),
                _ => continue,
            };
            if lots.iter().any(|s| s.holds(p, 2.5)) {
                continue;
            }
            let ground = land.height(p.x, p.y);
            let size = 0.75 + 0.5 * seed::unit(h.rotate_left(51));
            let turn = seed::unit(h.rotate_left(9)) * std::f32::consts::TAU;
            let (trunk, r, tall) = match kind {
                Cover::Orchard => (1.3, 1.6, 2.2),
                _ => (2.2, 2.6, 4.5),
            };
            let (trunk, r, tall) = (trunk * size, r * size, tall * size);
            let foot = Vec3::new(p.x, ground - 0.3, p.y);
            trunks.column(foot, 0.16 * size + 0.08, trunk + 0.6, 4, turn);
            let base = foot + Vec3::Y * (trunk + 0.3);
            // A pine on high ground, else a broad crown.
            if kind == Cover::Forest && ground > 45.0 && roll < 0.5 {
                crowns.cone(
                    &geom::ring(base, r * 0.8, 6, turn),
                    base + Vec3::Y * tall * 1.5,
                );
            } else {
                let top = base + Vec3::Y * tall * 0.55;
                crowns.taper(
                    &geom::ring(base, r * 0.75, 6, turn),
                    &geom::ring(top, r, 6, turn + 0.5),
                );
                crowns.taper(
                    &geom::ring(top, r, 6, turn + 0.5),
                    &geom::ring(top + Vec3::Y * tall * 0.45, r * 0.45, 6, turn),
                );
            }
        }
    }
    (trunks.stone, crowns.stone)
}

#[cfg(test)]
mod tests {
    use super::*;

    type Heights = HashMap<(i32, i32), Vec<f32>>;

    /// One height: a lot is judged on the ground that is drawn. Over lots
    /// of the tiles where a few seeds start, how far `looked` finds the
    /// ground under a lot to fall is the span of the drawn mesh's points
    /// under it (and 3 m round), and the lot's floor stands on their top.
    #[test]
    fn a_lot_is_judged_on_the_ground_that_is_drawn() -> Result<(), String> {
        let mut looked_at = 0;
        for seed in [1, 2, 3] {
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
                        let c = crate::sets::cathedra::world::cell_of(p + 0.01);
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
        }
        assert!(looked_at > 100, "only {looked_at} lots looked at");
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
        let made = country.made.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(
            made, 1,
            "four workers asking at once made {made} plans of one tile"
        );
    }

    /// A village keeps its houses along the road: its lots front the road
    /// 2.5 m off its edge, and are judged dry and off the road on
    /// themselves and a metre round, so over the villages and hamlets of
    /// the tiles round a few starts most of what they want is built (724 of
    /// 808 when written; one in eight of a hamlet before the fix), and none
    /// keeps less than a third.
    #[test]
    fn a_village_keeps_its_roadside_lots() {
        let (mut wants, mut built, mut villages) = (0, 0, 0);
        for seed in 1..=3 {
            let land = Land::new(seed);
            for t in (-1..=1).flat_map(|j| (-1..=1).map(move |i| (i, j))) {
                for site in land.sites(t).iter().filter(|s| {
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
            }
        }
        assert!(villages >= 10, "only {villages} villages");
        assert!(
            100 * built >= 85 * wants,
            "{built} of {wants} built in {villages} villages"
        );
    }

    /// A lone site is built on its own lot: the land's site is the lot the
    /// country builds (so what the land checks of a site's ground, water and
    /// neighbours holds of the building), crossings apart.
    #[test]
    fn a_lone_site_is_built_on_the_lot_the_land_gave_it() {
        let mut looked = 0;
        for seed in 1..=3 {
            let land = Land::new(seed);
            for t in (-1..=1).flat_map(|j| (-1..=1).map(move |i| (i, j))) {
                for site in land.sites(t).iter().filter(|s| !s.round) {
                    let stands = lone(&land, site, &mut Rng::new(1));
                    let Some(s) = stands.first().filter(|s| !crossing(s.kind)) else {
                        continue;
                    };
                    looked += 1;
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
        assert!(looked > 50, "{looked} lone sites");
    }
}
