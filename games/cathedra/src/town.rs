//! A town grown on its site (GENERATION.md section 9): from the land and
//! the town's seed alone, in the order a real one grew.
//!
//! The market is where the roads meet; the roads are its main streets. A
//! city's cathedral opens its west front on the market across a parvis.
//! The wall goes round on the most defensible line, with a gatehouse
//! wherever a road or a lane crosses it and a street just inside it.
//! Streets and lanes branch off the streets there are and grow a few
//! metres at a time, bending in the old core and along the contours,
//! straight in a city's planned quarters, until they meet another street,
//! a square or the water; one that meets nothing is not kept. Squares
//! open inside the gates, where main streets cross and here and there in
//! the core. Where the river runs through, a street follows each bank
//! with quays along it. Then the landmarks take the street fronts that
//! suit them, plots fill every front that is left, by district, and the
//! roads out of the gates are lined with suburbs.
//!
//! Everything here is pure: the same town for the same site and seed in
//! any order, on any thread.

use crate::country::{ROW_FALL, Stand, looked_in, lot_ground};
use crate::kinds::{self, District, Kind, Lot};
use crate::land::{Land, Place, Site};
use crate::world::TREAD;
use glam::{Vec2, Vec3};

use gothic::room::Door;
use ::world::plane::{Bins, Rect, crossing, inside, near, polygons_meet, stretch_to_polygon};
use seed::{Rng, mix};
use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::rc::Rc;

/// What a kind of building is to the town.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// A great church: rare, on its own close and square.
    Great,
    /// A parish church on its small square.
    Parish,
    /// Stands in a great church's close.
    Close,
    /// Stands in the middle of a square.
    Monument,
    /// A landmark of the town's life: a hall, a hospital, a castle.
    Civic,
    /// Stands in a graveyard beside a church.
    Graves,
    /// Fills the lots along the streets.
    Row,
    /// The town wall: its stretches, towers and gates.
    Wall,
}

/// The town's reading of each kind. A kind it does not name fills lots.
pub fn role(kind: Kind) -> Role {
    match kind {
        Kind::Cathedral | Kind::Minster => Role::Great,
        Kind::ParishChurch | Kind::Chapel | Kind::Monastery | Kind::CastleChapel => Role::Parish,
        Kind::Cloister => Role::Close,
        Kind::Cross | Kind::Fountain | Kind::Well => Role::Monument,
        Kind::Gatehouse | Kind::Postern | Kind::Wall | Kind::WallTower => Role::Wall,
        Kind::Guildhall
        | Kind::CouncilHouse
        | Kind::MarketHall
        | Kind::Hospital
        | Kind::Mill
        | Kind::Palace
        | Kind::Castle
        | Kind::Keep
        | Kind::Piazza
        | Kind::TownBlock
        | Kind::Garden
        | Kind::BellTower
        | Kind::TownHall
        | Kind::School
        | Kind::Bathhouse => Role::Civic,
        Kind::Cemetery | Kind::CharnelHouse => Role::Graves,
        _ => Role::Row,
    }
}

/// Whether a kind is a way through the town wall.
pub fn gateway(kind: Kind) -> bool {
    matches!(kind, Kind::Gatehouse | Kind::Postern)
}

/// What sort of way a street is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// A road of the land, through the town: its main streets.
    Main,
    /// A street off a main one, or a land's lane through the town.
    Street,
    Lane,
    /// The street just inside the wall.
    Wall,
    /// The street along a river bank, with quays on its water side.
    Quayside,
}

/// A street: its middle line, points about 8 m apart, and half its width.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug)]
pub struct Street {
    pub pts: Vec<Vec2>,
    pub half: f32,
    pub way: Way,
    /// Grown in the old core (it bends), or in a planned quarter (straight).
    pub core: bool,
    pub planned: bool,
    /// A road or a lane of the land (not grown by the town).
    pub land: bool,
}

impl Street {
    pub fn length(&self) -> f32 {
        self.pts.windows(2).map(seg_len).sum()
    }

    /// The point `s` metres along it, and the way it runs there.
    fn at(&self, s: f32) -> (Vec2, Vec2) {
        let mut left = s.max(0.0);
        let mut last = (Vec2::ZERO, Vec2::X);
        for w in self.pts.windows(2) {
            let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else {
                continue;
            };
            let len = a.distance(b);
            let t = (b - a).try_normalize().unwrap_or(Vec2::X);
            if left <= len {
                return (a + t * left, t);
            }
            left -= len;
            last = (b, t);
        }
        last
    }

    /// How far `p` is from its middle line.
    pub fn distance(&self, p: Vec2) -> f32 {
        self.pts
            .windows(2)
            .filter_map(|w| Some(near(p, *w.first()?, *w.get(1)?).0))
            .fold(f32::INFINITY, f32::min)
    }
}

fn seg_len(w: &[Vec2]) -> f32 {
    match (w.first(), w.get(1)) {
        (Some(a), Some(b)) => a.distance(*b),
        _ => 0.0,
    }
}

/// What an open square is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    Market,
    /// Before a great church's west front.
    Parvis,
    /// Round a great church and its cloister.
    Close,
    /// Inside a gate.
    Gate,
    /// Where two main streets meet.
    Crossing,
    /// Before a parish church's west door.
    Church,
    /// Where lanes of the old core meet.
    Odd,
    /// Open ground where streets cross with no room for a square's piece.
    Crossroads,
}

/// Open ground: a polygon, counter-clockwise or not.
#[derive(Clone, Debug)]
pub struct Square {
    pub poly: Vec<Vec2>,
    pub what: Open,
}

impl Square {
    pub fn contains(&self, p: Vec2) -> bool {
        inside(p, &self.poly)
    }

    pub fn centre(&self) -> Vec2 {
        let n = self.poly.len().max(1) as f32;
        self.poly.iter().copied().sum::<Vec2>() / n
    }
}

/// A gate in the wall: where its street crosses it, and the way out.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Gate {
    pub at: Vec2,
    pub out: Vec2,
    /// On a road of the land (else a lane's or a way to the quays).
    pub main: bool,
    /// The stand of its gatehouse.
    pub stand: usize,
}

/// A grown town. (The world builds its stands; the tests walk the rest.)
#[cfg_attr(not(test), allow(dead_code))]
pub struct Town {
    pub site: Site,
    pub market: Vec2,
    pub streets: Vec<Street>,
    pub squares: Vec<Square>,
    pub stands: Vec<Stand>,
    /// The wall's line, closed (empty where there is none).
    pub wall: Vec<Vec2>,
    pub gates: Vec<Gate>,
    /// Where a walker starts (before a city's cathedral) and the way they face.
    pub start: Option<(Vec3, f32)>,
    /// How far out the suburbs reach.
    pub reach: f32,
    /// How far each lot stands back from its street for its door's steps.
    #[cfg(test)]
    pub backs: Vec<f32>,
    /// Metres of street front left empty where a lot fit at the street's
    /// edge but no set-back kept its steps off the street and the lots
    /// round it.
    #[cfg(test)]
    pub unstepped: f32,
}

/// How many bearings the wall's line is chosen at.
const BEARINGS: usize = 64;
/// Metres a street grows at a step.
const STEP: f32 = 8.0;
/// The steepest a street the town grows may climb.
pub const GRADE: f32 = 0.14;
/// A growing lane joins a street whose middle line comes this near.
const JOIN: f32 = 12.0;
/// The ground round a great church kept open (its close).
const CLOSE: f32 = 8.0;
/// How far the street inside the wall runs from the wall's line, and lots keep from it.
const WALL_STREET: f32 = 11.0;
const WALL_KEEP: f32 = 8.0;
/// The ground kept free of other lots round a landmark (its precinct).
const PRECINCT: f32 = 5.0;
/// How deep a parvis is before a cathedral's front, and a parish church's square before its door.
const PARVIS: f32 = 50.0;
const CHURCH_SQUARE: f32 = 14.0;
/// The most the ground under a landmark's lot may fall (a house's: `ROW_FALL`).
const GREAT_FALL: f32 = 9.0;
/// The dry depth of a quay (its face stands 3.5 m in from its lot's back, over the water).
const QUAY_DRY: f32 = 8.5;
/// How far the wall keeps from a river or a shore: room for quays and their street outside it.
const RIVERSIDE: f32 = 24.0;

/// The design a city's cathedral is dealt: the next seed's is the next in the ring.
fn design(seed: u32, k: u32) -> u32 {
    (seed.wrapping_add(k * 5)) % gothic::church::DESIGNS
}

/// A great church's lot seed: its two lowest bits its stone, the rest its design and measures.
fn church_seed(seed: u32, salt: u64, k: u32) -> u64 {
    let stone = mix(u64::from(seed) ^ 0x7374_6f6e_6500, salt) & 3;
    let deal = mix(u64::from(seed), salt) as u32;
    u64::from(gothic::church::dealing(
        deal & !3 | stone as u32,
        design(seed, k),
    ))
}

/// The cathedral of the city of `seed`: its kind and lot (what the
/// walker starts before; the land decides only where it stands).
pub fn cathedral(seed: u32) -> (Kind, Lot) {
    let seed = church_seed(seed, 0xca7e, 0);
    (
        Kind::Cathedral,
        Lot {
            size: kinds::church_ground(&gothic::church::Plan::cathedral(seed as u32)),
            seed,
            district: District::Clerical,
        },
    )
}

/// The minster of the city of `seed`.
pub fn minster(seed: u32) -> (Kind, Lot) {
    let seed = church_seed(seed, 0x313e, 1);
    (
        Kind::Minster,
        Lot {
            size: kinds::church_ground(&gothic::church::Plan::minster(seed as u32)),
            seed,
            district: District::Clerical,
        },
    )
}

/// The street fronts a lot can take: where its front's middle would be,
/// the way from the street to the lot, and along the street.
#[derive(Clone, Copy, Debug)]
struct Spot {
    at: Vec2,
    out: Vec2,
    along: Vec2,
    /// The square whose side it is on, if any.
    square: Option<usize>,
}

/// Where a city's cathedral could open its west door: the door's middle,
/// the way from it into the church, how far the parvis reaches out before
/// it (and the walker starts), and how much deeper or shallower than
/// [`PARVIS`] the parvis is.
#[derive(Clone, Copy, Debug)]
struct Front {
    door: Vec2,
    out: Vec2,
    parvis: f32,
    start: f32,
    far: f32,
}

/// How a lane grows: straight (in a planned quarter) or bending (in the
/// core), for at most `max` steps, and whether it may leave the wall (a
/// way in from the quays).
#[derive(Clone, Copy)]
struct How {
    planned: bool,
    core: bool,
    max: usize,
    free: bool,
}

/// Where a lot may go.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Region {
    /// Inside the wall.
    In,
    /// Outside the wall, in the suburbs.
    Out,
}

/// Metres a side of the bins streets, lots and steps are filed in.
const BIN: f32 = 16.0;

/// A lot as a key: its kind, seed, size (as bits) and district.
type LotKey = (Kind, u64, [u32; 2], District);

/// A town as it grows.
struct Grow<'a> {
    land: &'a Land,
    site: Site,
    seed: u32,
    c: Vec2,
    r: f32,
    rng: Rng,
    streets: Vec<Street>,
    squares: Vec<Square>,
    stands: Vec<Stand>,
    /// Each street stretch (street << 16 | stretch), by the ground within 20 m of it.
    street_bins: Bins,
    lot_bins: Bins,
    /// The landings and steps before the lots' doors (none stands on them).
    steps: Vec<[Vec2; 4]>,
    step_bins: Bins,
    #[cfg(test)]
    backs: Vec<f32>,
    #[cfg(test)]
    unstepped: f32,
    ring: Vec<f32>,
    gates: Vec<Gate>,
    /// The wall's line as laid, through its gatehouses (closed).
    wall: Vec<Vec2>,
    core: f32,
    reach: f32,
    /// Bearings (from, to) of a city's planned quarters.
    planned: Vec<(f32, f32)>,
    /// The other sites whose ground is near (bridges, fords, farms ...).
    others: Vec<Site>,
    /// Where lanes of the core met (for squares).
    meets: Vec<Vec2>,
    market_r: f32,
    start: Option<(Vec2, Vec2)>,
    /// Where the land's roads and lanes will pass the wall: their
    /// gatehouses' places, held from the churches laid before the gates.
    held: Vec<Stand>,
    /// The doors of each lot built so far, in its own frame, by its kind
    /// and lot: a lot tried at many places has the same doors at each
    /// (a great church's are found by building it, the town's slowest step).
    doors: RefCell<HashMap<LotKey, Rc<Vec<Door>>>>,
}

impl Town {
    /// The town or city of `site`, grown from the land round it; `seed`
    /// deals its great churches' designs (a city's cathedral is
    /// [`cathedral`]`(seed)`).
    pub fn grow(land: &Land, site: &Site, seed: u32) -> Town {
        let city = site.place == Place::City;
        let r = site.radius();
        let c = site.at;
        let works = land.works(crate::land::tile_of(c));
        let reach = if city { 140.0 } else { 90.0 };
        let others = works
            .sites
            .iter()
            .filter(|s| !s.place.settled() && s.at.distance(c) < r + reach + 150.0)
            .copied()
            .collect();
        // Everything the town touches is filed here (what reaches past it, at its edge).
        let area = Rect::around(c, r + reach + 150.0);
        let mut g = Grow {
            land,
            site: *site,
            seed,
            c,
            r,
            rng: Rng::new(mix(site.seed, 0x70b1)),
            streets: Vec::new(),
            squares: Vec::new(),
            stands: Vec::new(),
            street_bins: Bins::new(area, BIN),
            lot_bins: Bins::new(area, BIN),
            steps: Vec::new(),
            step_bins: Bins::new(area, BIN),
            #[cfg(test)]
            backs: Vec::new(),
            #[cfg(test)]
            unstepped: 0.0,
            ring: Vec::new(),
            gates: Vec::new(),
            wall: Vec::new(),
            core: r * 0.42,
            reach,
            planned: Vec::new(),
            others,
            meets: Vec::new(),
            market_r: 0.0,
            start: None,
            held: Vec::new(),
            doors: RefCell::default(),
        };
        g.main_streets(works.roads());
        g.market();
        if city {
            g.cathedral();
        }
        g.wall_line();
        g.riverside();
        g.wall_street();
        g.quarters();
        g.churches();
        g.lanes();
        g.odd_squares();
        g.prune();
        g.connect();
        // (The wall's gates where the streets that stayed cross its line.)
        g.walls();
        g.gate_squares();
        g.landmarks();
        g.monuments();
        g.quays();
        g.fill(Region::In);
        g.fill(Region::Out);
        g.finish()
    }

    /// Whether `p` is within `margin` of a street's edge (on it when 0).
    #[cfg(test)]
    pub fn on_street(&self, p: Vec2, margin: f32) -> bool {
        self.streets
            .iter()
            .any(|s| s.distance(p) <= s.half + margin)
    }

    /// The square `p` is in, if any.
    #[cfg(test)]
    pub fn square_at(&self, p: Vec2) -> Option<&Square> {
        self.squares.iter().find(|s| s.contains(p))
    }
}

fn ring_at(ring: &[f32], a: f32) -> Option<f32> {
    if ring.is_empty() {
        return None;
    }
    let n = ring.len();
    let f = a.rem_euclid(TAU) / TAU * n as f32;
    let k = f.floor() as usize % n;
    let t = f.fract();
    Some(ring.get(k)? * (1.0 - t) + ring.get((k + 1) % n)? * t)
}

/// `v` turned by `a` radians (from +x towards +z).
fn turn(v: Vec2, a: f32) -> Vec2 {
    Vec2::from_angle(a).rotate(v)
}

/// The angle between two bearings, 0 to pi.
fn apart(a: f32, b: f32) -> f32 {
    seed::num::wrap_angle(a - b).abs()
}

/// A stand for a lot with its front's middle at `front`, the street on
/// the side opposite `out` (its front faces back along `out`).
fn stand(
    kind: Kind,
    size: Vec2,
    front: Vec2,
    out: Vec2,
    seed: u64,
    district: District,
    of: Place,
) -> Stand {
    let z = out;
    let x = Vec2::new(z.y, -z.x);
    Stand {
        kind,
        lot: Lot {
            size,
            seed,
            district,
        },
        corner: front - x * size.x * 0.5,
        facing: -out,
        of,
        paved: true,
        deck: None,
    }
}

/// A polygon round `c`: `n` corners at about `r` (by `stretch` along
/// `long`), the bearings and distances shaken by the rng.
fn odd_poly(c: Vec2, r: f32, long: Vec2, stretch: f32, n: usize, rng: &mut Rng) -> Vec<Vec2> {
    (0..n)
        .map(|k| {
            let a = (k as f32 + rng.range(-0.3, 0.3)) / n as f32 * TAU;
            let (ca, sa) = (a.cos(), a.sin());
            let ellipse = 1.0 / ((ca / stretch).powi(2) + sa * sa).sqrt();
            c + turn(long, a) * r * ellipse * rng.range(0.82, 1.18)
        })
        .collect()
}

impl Grow<'_> {
    fn city(&self) -> bool {
        self.site.place == Place::City
    }

    fn bearing(&self, p: Vec2) -> f32 {
        (p - self.c).to_angle()
    }

    fn dry(&self, p: Vec2) -> bool {
        self.land.sample(p, None).dry()
    }

    /// Whether the ground within `d` of `p` is all dry.
    fn dry_round(&self, p: Vec2, d: f32) -> bool {
        self.dry(p) && (0..6).all(|k| self.dry(p + Vec2::from_angle(k as f32 * TAU / 6.0) * d))
    }

    fn height(&self, p: Vec2) -> f32 {
        self.land.height(p.x, p.y)
    }

    fn grade(&self, a: Vec2, b: Vec2) -> f32 {
        (self.height(b) - self.height(a)).abs() / a.distance(b).max(0.1)
    }

    /// The wall's distance on `p`'s bearing (the pad's rim when there is none).
    fn ring_of(&self, p: Vec2) -> f32 {
        ring_at(&self.ring, self.bearing(p)).unwrap_or(self.r - 6.0)
    }

    /// How far `p` is from the wall's line.
    fn wall_distance(&self, p: Vec2) -> f32 {
        self.ring_points()
            .windows(2)
            .filter_map(|w| Some(near(p, *w.first()?, *w.get(1)?).0))
            .fold(f32::INFINITY, f32::min)
    }

    /// Whether `p` is inside the wall by `keep` at least.
    fn within(&self, p: Vec2, keep: f32) -> bool {
        p.distance(self.c) <= self.ring_of(p) - keep
    }

    fn add_street(&mut self, s: Street) -> usize {
        let n = self.streets.len();
        for (k, w) in s.pts.windows(2).enumerate() {
            if let (Some(&a), Some(&b)) = (w.first(), w.get(1)) {
                let pad = Vec2::splat(20.0);
                self.street_bins.add(
                    Rect {
                        lo: a.min(b) - pad,
                        hi: a.max(b) + pad,
                    },
                    ((n as u32) << 16) | k as u32,
                );
            }
        }
        self.streets.push(s);
        n
    }

    fn rebin_streets(&mut self) {
        let all = std::mem::take(&mut self.streets);
        self.street_bins.clear();
        for s in all.into_iter().filter(|s| s.pts.len() >= 2) {
            self.add_street(s);
        }
    }

    /// The nearest street to `p` within 20 m but `not`: which, how far its middle line is, and the nearest point.
    fn nearest(&self, p: Vec2, not: &[usize]) -> Option<(usize, f32, Vec2)> {
        let mut best: Option<(usize, f32, Vec2)> = None;
        for &id in self.street_bins.at(p) {
            let (n, k) = ((id >> 16) as usize, (id & 0xffff) as usize);
            if not.contains(&n) {
                continue;
            }
            let Some(s) = self.streets.get(n) else {
                continue;
            };
            let (Some(&a), Some(&b)) = (s.pts.get(k), s.pts.get(k + 1)) else {
                continue;
            };
            let (d, q) = near(p, a, b);
            if best.is_none_or(|b| d < b.1) {
                best = Some((n, d, q));
            }
        }
        best
    }

    /// Whether `p` is on a street, within `margin` beyond its edge.
    fn on_street(&self, p: Vec2, margin: f32) -> bool {
        self.street_bins.at(p).iter().any(|&id| {
            let (n, k) = ((id >> 16) as usize, (id & 0xffff) as usize);
            self.streets.get(n).is_some_and(|s| {
                matches!((s.pts.get(k), s.pts.get(k + 1)), (Some(&a), Some(&b))
                    if near(p, a, b).0 <= s.half + margin)
            })
        })
    }

    /// Whether a street comes within `margin` of its edge to the polygon `poly` (whose box is `b`).
    fn street_near(&self, poly: &[Vec2], b: Rect, margin: f32) -> bool {
        self.street_bins.near(b).into_iter().any(|id| {
            let (n, k) = ((id >> 16) as usize, (id & 0xffff) as usize);
            self.streets.get(n).is_some_and(|s| {
                matches!((s.pts.get(k), s.pts.get(k + 1)), (Some(&a), Some(&c))
                    if stretch_to_polygon(a, c, poly) < s.half + margin)
            })
        })
    }

    /// Whether no lot stands on the polygon (for a square laid late).
    fn open(&self, poly: &[Vec2]) -> bool {
        self.stands
            .iter()
            .all(|s| !polygons_meet(&s.corners(), poly))
    }

    fn square_at(&self, p: Vec2) -> Option<usize> {
        self.squares.iter().position(|s| s.contains(p))
    }

    fn add_square(&mut self, poly: Vec<Vec2>, what: Open) {
        self.squares.push(Square { poly, what });
    }

    fn add_stand(&mut self, s: Stand) -> usize {
        let n = self.stands.len();
        let b = s.bounds();
        self.lot_bins.add(b, n as u32);
        self.stands.push(s);
        #[cfg(test)]
        self.backs.push(0.0);
        n
    }

    /// (Step 1) The roads in: the town's main streets, as far as its suburbs reach.
    fn main_streets(&mut self, roads: &[std::sync::Arc<crate::land::Road>]) {
        let reach = self.r + self.reach;
        for road in roads {
            let mut run: Vec<Vec2> = Vec::new();
            let way = if road.lane { Way::Street } else { Way::Main };
            let flush = |run: &mut Vec<Vec2>, g: &mut Grow| {
                if run.len() >= 2 {
                    g.add_street(Street {
                        pts: std::mem::take(run),
                        half: road.half,
                        way,
                        core: false,
                        planned: false,
                        land: true,
                    });
                }
                run.clear();
            };
            for p in &road.pts {
                if p.distance(self.c) <= reach {
                    run.push(*p);
                } else {
                    flush(&mut run, self);
                }
            }
            flush(&mut run, self);
        }
    }

    /// The market where the roads meet: an odd polygon, longer along them.
    fn market(&mut self) {
        let c = self.c;
        let long = self
            .streets
            .iter()
            .filter(|s| s.way == Way::Main)
            .find_map(|s| {
                let (first, last) = (*s.pts.first()?, *s.pts.last()?);
                let far = if first.distance(c) < last.distance(c) {
                    s.at(30.0).0
                } else {
                    s.at(s.length() - 30.0).0
                };
                (far - c).try_normalize()
            })
            .unwrap_or(Vec2::X);
        let r = if self.city() {
            self.rng.range(18.0, 24.0)
        } else {
            self.rng.range(12.0, 17.0)
        };
        let mut poly = odd_poly(c, r, long, 1.35, 7, &mut self.rng);
        for p in &mut poly {
            while !self.dry(*p) && p.distance(c) > 6.0 {
                *p = c + (*p - c) * 0.85;
            }
        }
        self.market_r = r;
        self.add_square(poly, Open::Market);
    }

    /// The points of a lot every `step` metres and on its edges.
    fn lot_points(s: &Stand, step: f32) -> Vec<Vec2> {
        let size = s.lot.size;
        let n = (size / step).ceil().max(Vec2::ONE);
        let (nu, nv) = (n.x as usize, n.y as usize);
        let mut out = Vec::with_capacity((nu + 1) * (nv + 1));
        for b in 0..=nv {
            for a in 0..=nu {
                let u = 0.05 + (size.x - 0.1) * a as f32 / nu as f32;
                let v = 0.05 + (size.y - 0.1) * b as f32 / nv as f32;
                out.push(s.at(u, v));
            }
        }
        out
    }

    /// Whether a lot can stand: in its region, off every street and
    /// square, on no other lot or site, on dry ground off the land's
    /// roads that falls no more than `fall` under it.
    fn fits(&self, s: &Stand, region: Region, fall: f32, square: bool) -> bool {
        self.floor_if_fits(s, region, fall, square).is_some()
    }

    /// Its floor's height, where it [`fits`](Self::fits).
    fn floor_if_fits(&self, s: &Stand, region: Region, fall: f32, square: bool) -> Option<f32> {
        let why = self.unfit(s, region, fall, square);
        #[cfg(test)]
        if let Err(n) = why
            && let Some(c) = tests::UNFIT.get(n)
        {
            c.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        why.ok()
    }

    /// Whether `p` is in `region`: inside the wall by the room it keeps,
    /// or outside it by as much and within the suburbs' reach.
    fn in_region(&self, p: Vec2, region: Region) -> bool {
        match region {
            Region::In => self.within(p, WALL_KEEP),
            Region::Out => {
                let d = p.distance(self.c);
                d >= self.ring_of(p) + WALL_KEEP && d <= self.r + self.reach
            }
        }
    }

    /// Why a lot cannot stand (see `fits`), by number: its region, a lot,
    /// a street, a square, another site, the water, a road, its fall;
    /// where it can, its floor's height.
    fn unfit(&self, s: &Stand, region: Region, fall: f32, square: bool) -> Result<f32, usize> {
        let corners = s.corners();
        if !corners.iter().all(|p| self.in_region(*p, region)) {
            return Err(0);
        }
        let b = s.bounds();
        for n in self.lot_bins.near(b) {
            if self
                .stands
                .get(n as usize)
                .is_some_and(|o| o.meets(s, -0.02))
            {
                return Err(1);
            }
        }
        if self.street_near(&corners, b, 0.2) {
            return Err(2);
        }
        // (Nor where a gatehouse is to stand, by room for a churchyard round it.)
        if self.held.iter().any(|g| g.meets(s, CLOSE)) {
            return Err(1);
        }
        // (Nor on the landing and steps before another lot's door.)
        if self.step_bins.near(b).into_iter().any(|n| {
            self.steps
                .get(n as usize)
                .is_some_and(|p| polygons_meet(&corners, p))
        }) {
            return Err(1);
        }
        if !square
            && self
                .squares
                .iter()
                .any(|q| polygons_meet(&corners, &q.poly))
        {
            return Err(3);
        }
        let pts = Grow::lot_points(s, 2.5);
        if pts
            .iter()
            .any(|p| self.others.iter().any(|o| o.outside(*p) < 1.0))
        {
            return Err(4);
        }
        // (Over the lowest ground along its front: its door may be anywhere on it.)
        let front = [0.0, 0.5, 1.0]
            .map(|f| self.height(s.at(s.lot.size.x * f, 0.0)))
            .into_iter()
            .fold(f32::MAX, f32::min);
        // (A great lot's ground looked at every 8 m first: its floor stands
        // at least as high as the highest point seen, so where that is too
        // far over its front the lattice walk over thousands of points is
        // not needed.)
        if s.lot.size.x * s.lot.size.y > 600.0 {
            let n = (s.lot.size / 8.0).ceil();
            let hi = (0..=n.y as usize)
                .flat_map(|b| (0..=n.x as usize).map(move |a| (a, b)))
                .map(|(a, b)| {
                    self.height(s.at(s.lot.size.x * a as f32 / n.x, s.lot.size.y * b as f32 / n.y))
                })
                .fold(f32::MIN, f32::max);
            if hi - front > rise_most(s.kind, fall) {
                return Err(7);
            }
        }
        // (Looked at on the lot itself: its front is at a road's edge.)
        let (dry, clear, f, floor) = lot_ground(self.land, s);
        let rise = floor - front;
        if !dry {
            Err(5)
        } else if !clear {
            Err(6)
        } else if f > fall || rise > rise_most(s.kind, fall) {
            // (Its floor is the highest ground under it: steps from its door
            // down to a street far below would stand in the street.)
            Err(7)
        } else {
            Ok(floor)
        }
    }

    /// (Step 2) A city's cathedral: its west front on the market across a
    /// parvis, its axis to the east as far as it can, a cloister on its
    /// north side, a close round both: of the ways it could lie, the best
    /// with room for its cloister too.
    fn cathedral(&mut self) {
        let (kind, lot) = cathedral(self.seed);
        // (Its cloister's measure and seed, dealt first: the church's site
        // is chosen with room for it.)
        let cloister = (self.rng.range(24.0, 30.0), self.rng.next_u64());
        let found = self.cathedral_site(kind, lot, &self.market_fronts(), cloister);
        let Some((church, cloister, front)) = found else {
            return;
        };
        let n = self.add_stand(church);
        let c = self.add_stand(cloister);
        for k in [n, c] {
            if let Some(s) = self.stands.get(k) {
                let poly = grown_poly(s, CLOSE);
                self.add_square(poly, Open::Close);
            }
        }
        // The parvis: from its front out as deep as it is.
        let (x, _) = church.axes();
        let door = church.at(lot.size.x * 0.5, 0.0);
        let out = church.facing;
        let w = lot.size.x * 0.5;
        self.add_square(
            vec![
                door - x * w,
                door + x * w,
                door + x * w + out * front.parvis,
                door - x * w + out * front.parvis,
            ],
            Open::Parvis,
        );
        self.start = Some((door + out * front.start, door));
    }

    /// Where a cathedral could open on the market: every way out of it, its
    /// parvis 26-98 m deep (shallower where the ground runs out).
    fn market_fronts(&self) -> Vec<Front> {
        let mut out = Vec::new();
        for k in 0..32 {
            let dir = Vec2::from_angle(k as f32 / 32.0 * TAU);
            for far in [0.0, 16.0, 32.0, -12.0, -24.0, 48.0] {
                let d = self.market_r * 1.1 + PARVIS + far;
                out.push(Front {
                    door: self.c + dir * d,
                    out: dir,
                    far,
                    // (Back to the market, and the walker on it.)
                    parvis: d - self.market_r * 0.5,
                    start: (d + self.market_r * 0.3).clamp(64.0, 120.0),
                });
            }
        }
        out
    }

    /// The best of `fronts` a cathedral of `lot` fits behind with its close,
    /// and its cloister (`cloister`'s measure and seed) beside it: the
    /// church, its cloister and the front. Judged first on its ground every
    /// 8 m (the lattice under a lot this size is thousands of points), then
    /// the best that fits on the lattice itself.
    fn cathedral_site(
        &self,
        kind: Kind,
        lot: Lot,
        fronts: &[Front],
        cloister: (f32, u64),
    ) -> Option<(Stand, Stand, Front)> {
        let mut ways: Vec<(f32, Stand, f32, Front)> = Vec::new();
        for f in fronts {
            let s = Stand {
                lot,
                ..stand(
                    kind,
                    lot.size,
                    f.door,
                    f.out,
                    0,
                    District::Clerical,
                    self.site.place,
                )
            };
            // Inside the pad by room for its close and the wall beyond,
            // and no street through its close.
            let close = grown(&s, CLOSE);
            let inside = s
                .corners()
                .iter()
                .all(|p| p.distance(self.c) <= self.r - 30.0);
            if !inside
                || self.street_near(&close.corners(), close.bounds(), 0.0)
                || self
                    .squares
                    .iter()
                    .any(|q| polygons_meet(&s.corners(), &q.poly))
            {
                continue;
            }
            // (Its close and the wall beyond keep from the water by a
            // riverside's room where they can: a city crowded by its
            // rivers has its cathedral all the same.)
            let room = grown(&s, CLOSE + 14.0 + RIVERSIDE);
            let Some(fall) = self.coarse(&close, 8.0) else {
                continue;
            };
            let crowded = if self.coarse(&room, 8.0).is_some() {
                0.0
            } else {
                60.0
            };
            // Westward is its front's way out.
            let west = -s.facing.x;
            ways.push((
                30.0 * west - fall * 2.0 - f.far.abs() * 0.2 - crowded,
                s,
                fall,
                *f,
            ));
        }
        ways.sort_by(|a, b| b.0.total_cmp(&a.0));
        for relax in [GREAT_FALL, 14.0, 24.0] {
            let found = ways.iter().filter(|w| w.2 <= relax).find_map(|w| {
                let fits = self.fits(&grown(&w.1, CLOSE), Region::In, f32::MAX, true)
                    && self.fits(&w.1, Region::In, relax, false);
                if !fits {
                    return None;
                }
                let c = self.cloister_beside(&w.1, cloister.0, cloister.1)?;
                Some((w.1, c, w.3))
            });
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// (Step 3) The wall's line: at each bearing, where the ground falls most outside it.
    fn wall_line(&mut self) {
        // How far out the closes reach on each bearing, and 14 m: every
        // point of their edges, every 2 m, on the bearings either side of it.
        let mut clear_of = vec![0.0f32; BEARINGS];
        for q in self.squares.iter().filter(|q| q.what == Open::Close) {
            let n = q.poly.len();
            for i in 0..n {
                let (Some(&a), Some(&b)) = (q.poly.get(i), q.poly.get((i + 1) % n)) else {
                    continue;
                };
                let steps = (a.distance(b) / 2.0).ceil().max(1.0) as usize;
                for m in 0..=steps {
                    let p = a + (b - a) * (m as f32 / steps as f32);
                    let f = self.bearing(p).rem_euclid(TAU) / TAU * BEARINGS as f32;
                    let k0 = f.floor() as usize % BEARINGS;
                    for k in [k0, (k0 + 1) % BEARINGS] {
                        if let Some(c) = clear_of.get_mut(k) {
                            *c = c.max(p.distance(self.c) + 14.0);
                        }
                    }
                }
            }
        }
        let mut least = vec![self.r * 0.6; BEARINGS];
        let mut most = vec![self.r - 6.0; BEARINGS];
        let mut radii = vec![self.r - 6.0; BEARINGS];
        for k in 0..BEARINGS {
            let dir = Vec2::from_angle(k as f32 / BEARINGS as f32 * TAU);
            // Clear of the closes (and what a church stands on) by 14 m.
            let close = clear_of.get(k).copied().unwrap_or(0.0);
            // Inside the first water out along it, by room for a quay and
            // its street between (the river is the wall there).
            let mut wet = f32::INFINITY;
            let mut t = self.market_r + 10.0;
            while t < self.r + 10.0 {
                if !self.dry(self.c + dir * t) {
                    wet = t;
                    break;
                }
                t += 4.0;
            }
            // (A close's room wins over the water's, the water's over 60 % of the radius.)
            let top = (self.r - 6.0)
                .min(wet - RIVERSIDE)
                .max(self.market_r + 30.0);
            let m = (self.r * 0.6).min(top).max(close).min(self.r - 6.0);
            let top = top.max(m);
            if let Some(l) = least.get_mut(k) {
                *l = m;
            }
            if let Some(l) = most.get_mut(k) {
                *l = top;
            }
            let mut best: Option<(f32, f32)> = None;
            let mut r = m;
            while r <= top + 0.01 {
                let p = self.c + dir * r;
                if self.land.sample(p, None).wet.edge >= RIVERSIDE && !self.along_a_road(p, dir) {
                    let drop = self.height(p) - self.height(self.c + dir * (r + 25.0));
                    // (Where a road crosses, where it is flattest: its gate's
                    // floor stands over the road by what the road climbs.)
                    let score = drop + 0.01 * r - 40.0 * self.road_climb(p);
                    if best.is_none_or(|b| score > b.0) {
                        best = Some((score, r));
                    }
                }
                r += 6.0;
            }
            if let (Some(slot), Some((_, r))) = (radii.get_mut(k), best) {
                *slot = r;
            }
        }
        // Smoothed so it turns gently.
        for _ in 0..4 {
            let was = radii.clone();
            for k in 0..BEARINGS {
                let at = |d: usize| was.get((k + d) % BEARINGS).copied().unwrap_or(0.0);
                let smooth = 0.25 * at(BEARINGS - 1) + 0.5 * at(0) + 0.25 * at(1);
                let lo = least.get(k).copied().unwrap_or(0.0);
                let hi = most.get(k).copied().unwrap_or(self.r - 6.0).max(lo);
                if let Some(r) = radii.get_mut(k) {
                    *r = smooth.clamp(lo, hi);
                }
            }
        }
        self.ring = radii;
    }

    /// How far the ground under a lot falls, looked at every `step` metres
    /// (None where any of it is under water).
    fn coarse(&self, s: &Stand, step: f32) -> Option<f32> {
        let size = s.lot.size;
        let n = (size / step).ceil().max(Vec2::ONE);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for b in 0..=n.y as usize {
            for a in 0..=n.x as usize {
                let p = s.at(size.x * a as f32 / n.x, size.y * b as f32 / n.y);
                let g = self.land.sample(p, None);
                if !g.dry() {
                    return None;
                }
                (lo, hi) = (lo.min(g.h), hi.max(g.h));
            }
        }
        Some(hi - lo)
    }

    /// How steeply a road of the land climbs where it passes within 6 m of `p`
    /// (0 where none does).
    fn road_climb(&self, p: Vec2) -> f32 {
        self.street_bins
            .at(p)
            .iter()
            .filter_map(|&id| {
                let (n, k) = ((id >> 16) as usize, (id & 0xffff) as usize);
                let st = self.streets.get(n).filter(|st| st.land)?;
                let (a, b) = (*st.pts.get(k)?, *st.pts.get(k + 1)?);
                (near(p, a, b).0 < st.half + 6.0).then(|| self.grade(a, b))
            })
            .fold(0.0, f32::max)
    }

    /// Whether a road runs along beside `p` (within 14 m of it, more
    /// across the bearing `dir` than along it): the wall does not follow a road.
    fn along_a_road(&self, p: Vec2, dir: Vec2) -> bool {
        self.street_bins.at(p).iter().any(|&id| {
            let (n, k) = ((id >> 16) as usize, (id & 0xffff) as usize);
            self.streets.get(n).is_some_and(|s| {
                s.land
                    && matches!((s.pts.get(k), s.pts.get(k + 1)), (Some(&a), Some(&b))
                        if near(p, a, b).0 < s.half + 14.0
                            && (b - a).normalize_or_zero().dot(dir).abs() < 0.6)
            })
        })
    }

    /// The wall's line, a point every 4 m or less, so it is led into every gate.
    fn wall_ring(&self) -> Vec<Vec2> {
        self.ring_points()
            .windows(2)
            .flat_map(|w| {
                let (a, b) = (
                    w.first().copied().unwrap_or(self.c),
                    w.get(1).copied().unwrap_or(self.c),
                );
                let n = (a.distance(b) / 4.0).ceil().max(1.0) as usize;
                (0..n).map(move |k| a + (b - a) * (k as f32 / n as f32))
            })
            .chain(self.ring_points().first().copied())
            .collect()
    }

    /// The wall's line, its corners in order (the first again at the end).
    fn ring_points(&self) -> Vec<Vec2> {
        let mut pts: Vec<Vec2> = (0..=BEARINGS)
            .map(|k| {
                let a = k as f32 / BEARINGS as f32 * TAU;
                self.c + Vec2::from_angle(a) * ring_at(&self.ring, a).unwrap_or(self.r)
            })
            .collect();
        if let Some(first) = pts.first().copied()
            && let Some(last) = pts.last_mut()
        {
            *last = first;
        }
        pts
    }

    /// The wall: a gatehouse where each street crosses it, towers about
    /// every 60 m, the wall between; gaps where the water passes, a
    /// tower each side of it.
    fn walls(&mut self) {
        // (The gates' places, held till now, are the gates'.)
        self.held.clear();
        let ring = self.wall_ring();
        // The gates, and the wall's line led into each gatehouse at the
        // middle of one side and out at the other (so it meets it square
        // whatever the road's slant) and kept off the roads beside it. A
        // street of the town's own that crosses that line but through a
        // gate's passage goes (and what it alone led to): not beside it,
        // through its towers.
        let mut path = ring.clone();
        for tries in 0..4 {
            let (gates, mut lost) = self.gates_at(&ring);
            let stands: Vec<Stand> = gates.iter().map(|g| g.1).collect();
            path = self.wall_path(&ring, &stands);
            for (k, st) in self.streets.iter().enumerate() {
                let crosses = st.pts.windows(2).any(|w| {
                    path.windows(2)
                        .any(|r| match (w.first(), w.get(1), r.first(), r.get(1)) {
                            (Some(&a), Some(&b), Some(&c), Some(&d)) => crossing(a, b, c, d)
                                .is_some_and(|x| stands.iter().all(|g| !passage(g).holds(x, 0.5))),
                            _ => false,
                        })
                });
                if crosses && !st.land && !lost.contains(&k) {
                    lost.push(k);
                }
            }
            if lost.is_empty() || tries == 3 {
                for g in gates {
                    let stand = self.add_stand(g.1);
                    self.gates.push(Gate { stand, ..g.0 });
                }
                break;
            }
            for k in lost {
                if let Some(s) = self.streets.get_mut(k) {
                    s.pts.clear();
                }
            }
            self.rebin_streets();
            self.prune();
            self.connect();
        }
        let ring = path;
        self.wall = ring.clone();
        // The ring, a metre at a time: in a gate, by the water, or wall.
        let total: f32 = ring.windows(2).map(seg_len).sum();
        let n = total.ceil() as usize;
        let mut is: Vec<Ring> = (0..n)
            .map(|i| {
                let p = along_ring(&ring, i as f32, total);
                let in_gate = self
                    .gates
                    .iter()
                    .any(|g| self.stands.get(g.stand).is_some_and(|s| s.holds(p, -0.3)))
                    || self.on_street(p, 0.8);
                if in_gate {
                    Ring::Gate
                } else if !self.dry_round(p, 8.0) {
                    Ring::Wet
                } else {
                    Ring::Wall
                }
            })
            .collect();
        // (A gap only where the water passes: where the line comes near the
        // water but the wall's own breadth keeps to the bank, the wall
        // stands on. Looked at round the ring from a metre that is not wet,
        // so a run of wet metres is not split at its start.)
        let half = kinds::works::WALL_THICK * 0.5;
        let footing_dry = |s: f32| {
            let p = along_ring(&ring, s, total);
            let along = (along_ring(&ring, s + 0.5, total) - along_ring(&ring, s - 0.5, total))
                .normalize_or_zero();
            let across = along.perp() * half;
            self.dry(p) && self.dry(p + across) && self.dry(p - across)
        };
        if let Some(start) = is.iter().position(|&x| x != Ring::Wet) {
            let wet = |is: &[Ring], j: usize| is.get((start + j) % n) == Some(&Ring::Wet);
            let mut j = 0;
            while j < n {
                if !wet(&is, j) {
                    j += 1;
                    continue;
                }
                let end = (j..n).find(|&k| !wet(&is, k)).unwrap_or(n);
                let crosses = (j..end).any(|k| !footing_dry(((start + k) % n) as f32));
                if !crosses {
                    for k in j..end {
                        if let Some(r) = is.get_mut((start + k) % n) {
                            *r = Ring::Wall;
                        }
                    }
                }
                j = end;
            }
        }
        // Runs of wall, each from `s0` to `s1`, and what is at each end.
        let mut runs: Vec<(f32, f32, Ring, Ring)> = Vec::new();
        match is.iter().position(|&x| x != Ring::Wall) {
            None => runs.push((0.0, total, Ring::Wall, Ring::Wall)),
            Some(start) => {
                let (mut i, mut count) = (start, 0);
                while count < n {
                    while count < n && is.get(i % n) != Some(&Ring::Wall) {
                        i += 1;
                        count += 1;
                    }
                    if count >= n {
                        break;
                    }
                    let before = is.get((i + n - 1) % n).copied().unwrap_or(Ring::Wet);
                    let s0 = i as f32;
                    while count < n && is.get(i % n) == Some(&Ring::Wall) {
                        i += 1;
                        count += 1;
                    }
                    let after = is.get(i % n).copied().unwrap_or(Ring::Wet);
                    runs.push((s0, i as f32, before, after));
                }
            }
        }
        self.lay_runs(&ring, &runs, total);
    }

    /// Lays each run of wall (from `s0` to `s1` metres round the ring,
    /// each end at a gate, the water or itself): straight
    /// stretches between the ring's corners, a tower at every other
    /// corner, and one at an end by the water.
    fn lay_runs(&mut self, ring: &[Vec2], runs: &[(f32, f32, Ring, Ring)], total: f32) {
        use kinds::works::{TOWER, WALL_THICK};
        let place = self.site.place;
        // The arc length of each corner of the ring.
        let mut corner_s = vec![0.0];
        let mut acc = 0.0;
        for w in ring.windows(2) {
            acc += seg_len(w);
            corner_s.push(acc);
        }
        let point = |s: f32| along_ring(ring, s, total);
        let every = if self.city() { 58.0 } else { 54.0 };
        // (Each with the run it is of, and where along it it stands.)
        let mut pieces: Vec<(usize, f32, Stand)> = Vec::new();
        for (k, &(s0, s1, e0, e1)) in runs.iter().enumerate() {
            // A run wrapping past the ring's start is laid in metres past `total`.
            let s1 = if s1 < s0 { s1 + total } else { s1 };
            // (An end by a gate is at the gate's side: the corner of the line
            // there, within the metre the line is looked at by.)
            let snap = |s: f32, e: Ring| {
                if e != Ring::Gate {
                    return s;
                }
                [0.0, total]
                    .into_iter()
                    .flat_map(|lap| corner_s.iter().map(move |c| c + lap))
                    .filter(|c| (c - s).abs() <= 1.5)
                    .min_by(|x, y| (x - s).abs().total_cmp(&(y - s).abs()))
                    .unwrap_or(s)
            };
            let (a, b) = (snap(s0, e0), snap(s1, e1));
            // Each stretch reaches half the wall's thickness past the
            // corners it meets (so the joins are closed), not into a gate:
            // a run is laid when that makes a stretch long enough to stand.
            let reach = |gate: bool| if gate { 0.0 } else { WALL_THICK * 0.5 };
            if b - a + reach(e0 == Ring::Gate) + reach(e1 == Ring::Gate) < Kind::Wall.need().min.x {
                continue;
            }
            // Its breaks: the ring's corners inside it.
            // (Every corner inside it: a stretch across one would stand off the line.)
            let mut breaks = vec![a];
            for lap in [0.0, total] {
                for &cs in &corner_s {
                    let s = cs + lap;
                    if s > a + 0.05 && s < b - 0.05 {
                        breaks.push(s);
                    }
                }
            }
            breaks.push(b);
            breaks.sort_by(f32::total_cmp);
            let last = breaks.len().saturating_sub(2);
            for (m, w) in breaks.windows(2).enumerate() {
                let (Some(&u), Some(&v)) = (w.first(), w.get(1)) else {
                    continue;
                };
                let (p, q) = (point(u), point(v));
                let Some(along) = (q - p).try_normalize() else {
                    continue;
                };
                let (p, q) = (
                    p - along * reach(m == 0 && e0 == Ring::Gate),
                    q + along * reach(m == last && e1 == Ring::Gate),
                );
                let len = p.distance(q);
                let mut out = Vec2::new(along.y, -along.x);
                if out.dot((p + q) * 0.5 - self.c) < 0.0 {
                    out = -out;
                }
                let mid = (p + q) * 0.5;
                pieces.push((
                    k,
                    (u + v) * 0.5,
                    stand(
                        Kind::Wall,
                        Vec2::new(len.min(400.0), WALL_THICK),
                        mid + out * WALL_THICK * 0.5,
                        -out,
                        mix(self.site.seed, (k * 64 + m) as u64 ^ 0x3a11),
                        District::Poor,
                        place,
                    ),
                ));
                // (Its front faces out: the walk is behind the battlements on both faces.)
                if let Some((_, _, last)) = pieces.last_mut() {
                    last.facing = out;
                    let z = -out;
                    let x = Vec2::new(z.y, -z.x);
                    last.corner = mid + out * WALL_THICK * 0.5 - x * last.lot.size.x * 0.5;
                }
            }
            // Towers: about every `every` metres along it, and at an end by the water.
            let mut towers: Vec<f32> = Vec::new();
            let room = b - a - 2.0 * TOWER;
            if room > 0.0 {
                let n = (room / every).round() as usize;
                for k in 0..=n {
                    towers.push(a + TOWER + room * (k as f32 + 0.5) / (n as f32 + 1.0));
                }
            }
            if e0 == Ring::Wet {
                towers.push(a + TOWER * 0.5 + 0.5);
            }
            if e1 == Ring::Wet {
                towers.push(b - TOWER * 0.5 - 0.5);
            }
            // (Each where the line runs straight across it, as near its
            // place as there is such a stretch of line, else none: astride
            // the wall, it takes the walk through on a straight way. Square
            // to the line there, as the stretches face.)
            let straight = |s: f32| {
                let r = TOWER * 0.5;
                let (p0, p1) = (point(s - r), point(s + r));
                let along = (p1 - p0).try_normalize()?;
                let strays = (-8..=8).any(|t| {
                    let q = point(s + t as f32 / 8.0 * r);
                    (q - p0).perp_dot(along).abs() > TOWER_STRAY
                });
                (!strays).then_some(((p0 + p1) * 0.5, along))
            };
            let (lo, hi) = (a + TOWER * 0.5, b - TOWER * 0.5);
            for (m, s) in towers.into_iter().enumerate() {
                let Some((s, p, along)) = (0..=(every * 0.25) as i32)
                    .flat_map(|d| [d, -d])
                    .map(|d| s + d as f32)
                    .filter(|t| (lo..=hi).contains(t))
                    .find_map(|t| straight(t).map(|(p, along)| (t, p, along)))
                else {
                    continue;
                };
                let mut out = Vec2::new(along.y, -along.x);
                if out.dot(p - self.c) < 0.0 {
                    out = -out;
                }
                pieces.push((
                    k,
                    s,
                    stand(
                        Kind::WallTower,
                        Vec2::splat(TOWER),
                        p + out * TOWER * 0.5,
                        -out,
                        mix(self.site.seed, (k * 64 + m) as u64 ^ 0x70e7),
                        District::Poor,
                        place,
                    ),
                ));
                if let Some((_, _, last)) = pieces.last_mut() {
                    last.facing = out;
                    let x = Vec2::new(-out.y, out.x);
                    last.corner = p + out * TOWER * 0.5 - x * TOWER * 0.5;
                }
            }
        }
        // The stretches and towers of each run, in order along it.
        pieces.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut laid: Vec<Vec<usize>> = vec![Vec::new(); runs.len()];
        for (k, _, p) in pieces {
            // (A stretch that reaches a street crossing it slantwise, or into
            // a gate, is cut back from it; a tower there is left out.)
            // (A tower is left out where it would stand into a gatehouse too:
            // into its stair.)
            let p = if p.kind == Kind::WallTower {
                let in_gate = self.gates.iter().any(|g| {
                    self.stands
                        .get(g.stand)
                        .is_some_and(|gate| gate.meets(&p, -0.05))
                });
                if in_gate || self.in_the_way(&p) {
                    continue;
                }
                p
            } else {
                let Some(p) = self.clear_of_streets(p) else {
                    continue;
                };
                p
            };
            // (Dry on itself: a stretch by the water was kept only where its
            // breadth keeps to the bank; a tower, broader, may still reach
            // the water there, and is left out.)
            let on_square = p.kind == Kind::WallTower
                && self
                    .squares
                    .iter()
                    .any(|q| polygons_meet(&p.corners(), &q.poly));
            if looked_in(self.land, &p, 0.0).0 && !on_square {
                let n = self.add_stand(p);
                if let Some(run) = laid.get_mut(k) {
                    run.push(n);
                }
            }
        }
        // Each stretch's walk within a step of the next one's, and of a
        // gate's top where it comes into one; a tower's floor on the walk's
        // level, so the walk goes on through it (a tower one of the run,
        // over its own ground, as a stretch is).
        for (run, &(s0, s1, e0, e1)) in laid.iter().zip(runs) {
            let gate_at = |s: f32, e: Ring| {
                let p = point(s);
                (e == Ring::Gate)
                    .then(|| {
                        self.stands
                            .iter()
                            .filter(|g| gateway(g.kind) && g.holds(p, 1.5))
                            .find_map(|g| g.deck)
                    })
                    .flatten()
            };
            let ends = [gate_at(s0, e0), gate_at(s1, e1)];
            let ground: Vec<f32> = run
                .iter()
                .filter_map(|&n| self.stands.get(n))
                .map(|s| crate::country::level_of(self.land, s))
                .collect();
            for (k, level) in walk_levels(&ground, ends).into_iter().enumerate() {
                if let Some(s) = run.get(k).and_then(|&n| self.stands.get_mut(n)) {
                    s.deck = Some(level);
                }
            }
        }
    }

    /// Whether a piece of wall stands on a street, or in a gate (more than
    /// where it joins it).
    fn in_the_way(&self, s: &Stand) -> bool {
        self.street_near(&s.corners(), s.bounds(), 0.0)
            || self.gates.iter().any(|g| {
                self.stands
                    .get(g.stand)
                    .is_some_and(|gate| passage(gate).meets(s, -0.05))
            })
    }

    /// A piece of wall shortened at either end or both, half a metre at a
    /// time (8 m at most from each), the least in all first, until it is
    /// off every street; None when it cannot be.
    fn clear_of_streets(&self, p: Stand) -> Option<Stand> {
        let on = |s: &Stand| self.in_the_way(s);
        if !on(&p) {
            return Some(p);
        }
        let (x, _) = p.axes();
        for cut in 1..=32 {
            let d = cut as f32 * 0.5;
            if p.lot.size.x - d < Kind::Wall.need().min.x {
                break;
            }
            // (All from the start, all from the end, then shared between them.)
            let starts = [cut, 0].into_iter().chain(1..cut);
            for from_start in starts.filter(|&k| k <= 16 && cut - k <= 16) {
                let mut q = p;
                q.lot.size.x -= d;
                q.corner += x * (from_start as f32 * 0.5);
                if !on(&q) {
                    return Some(q);
                }
            }
        }
        None
    }

    /// The wall's line `ring` (closed) led through the gatehouses `gates`:
    /// the corners near a gate left out, and the middles of its two sides
    /// put in their place, in the order the line runs; a corner by a road
    /// running along the line moved in off it (10 m at most).
    fn wall_path(&self, ring: &[Vec2], gates: &[Stand]) -> Vec<Vec2> {
        let near = |p: Vec2| gates.iter().position(|s| s.holds(p, 6.0));
        let n = ring.len().saturating_sub(1);
        let Some(first) = (0..n).find(|&k| ring.get(k).is_some_and(|p| near(*p).is_none())) else {
            return ring.to_vec();
        };
        let mut out: Vec<Vec2> = Vec::new();
        let mut inside: Option<usize> = None;
        for k in 0..n {
            let Some(&p) = ring.get((first + k) % n) else {
                continue;
            };
            match near(p) {
                Some(g) if inside != Some(g) => {
                    if let Some(s) = gates.get(g) {
                        let half = s.lot.size.y * 0.5;
                        let (a, b) = (s.at(0.0, half), s.at(s.lot.size.x, half));
                        // (In by the side that makes the shorter way from the
                        // line before the gate to the line after it.)
                        let from = out.last().copied().unwrap_or(p);
                        let to = (1..n)
                            .filter_map(|m| ring.get((first + k + m) % n).copied())
                            .find(|q| near(*q) != Some(g))
                            .unwrap_or(p);
                        let (a, b) = if a.distance(from) + b.distance(to)
                            <= b.distance(from) + a.distance(to)
                        {
                            (a, b)
                        } else {
                            (b, a)
                        };
                        // (Square into it and out: along its own axis 2.5 m either side.)
                        let along = (b - a).try_normalize().unwrap_or(Vec2::X);
                        out.extend([a - along * 2.5, a, b, b + along * 2.5]);
                    }
                    inside = Some(g);
                }
                Some(_) => {}
                None => {
                    // (In off a road of the land running along beside it.)
                    let inward = (self.c - p).try_normalize().unwrap_or(Vec2::ZERO);
                    let clear = |q: Vec2| {
                        self.streets
                            .iter()
                            .filter(|st| st.land)
                            .all(|st| st.distance(q) > st.half + kinds::works::WALL_THICK + 1.5)
                            && !self
                                .squares
                                .iter()
                                .any(|sq| sq.what == Open::Close && sq.contains(q))
                    };
                    let q = (0..=10)
                        .map(|m| p + inward * m as f32)
                        .find(|q| clear(*q))
                        .unwrap_or(p);
                    out.push(q);
                    inside = None;
                }
            }
        }
        if let Some(&p) = out.first() {
            out.push(p);
        }
        out
    }

    /// A gatehouse wherever a street crosses the wall's line `ring`, along
    /// the street (its front inwards); and the streets of the town's own
    /// that cross where none can stand.
    fn gates_at(&self, ring: &[Vec2]) -> (Vec<(Gate, Stand)>, Vec<usize>) {
        use kinds::works::GATE;
        let mut gates: Vec<(Gate, Stand)> = Vec::new();
        let mut lost = Vec::new();
        for (k, s) in self.streets.iter().enumerate() {
            let mut along_s = 0.0;
            for w in s.pts.windows(2) {
                let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else {
                    continue;
                };
                for r in ring.windows(2) {
                    let (Some(&p), Some(&q)) = (r.first(), r.get(1)) else {
                        continue;
                    };
                    let Some(x) = crossing(a, b, p, q) else {
                        continue;
                    };
                    if gates.iter().any(|g| g.1.holds(x, 0.5)) {
                        continue;
                    }
                    // Along the street where it crosses: its floor is the
                    // highest ground over its passage and before its ways in
                    // (so no ground stands over its floor where one walks in),
                    // and where the road lies lower its doors have steps down
                    // to it. Its towers stand in the ground where it rises
                    // beside the road.
                    let sx = along_s + a.distance(x);
                    // (A road or a lane of the land passes a gatehouse; a lane
                    // of the town's own, up from the quays, a postern.)
                    let (kind, size) = if s.land {
                        (Kind::Gatehouse, GATE)
                    } else {
                        (Kind::Postern, kinds::works::POSTERN)
                    };
                    let place_at = || {
                        let (u, v) = (s.at(sx - size.y * 0.5).0, s.at(sx + size.y * 0.5).0);
                        let (inner, outer) = if u.distance(self.c) < v.distance(self.c) {
                            (u, v)
                        } else {
                            (v, u)
                        };
                        let out = (outer - inner).try_normalize().unwrap_or(Vec2::X);
                        let mut g = stand(
                            kind,
                            size,
                            (inner + outer) * 0.5 - out * size.y * 0.5,
                            out,
                            mix(self.site.seed, x.x.to_bits() as u64 ^ 0x9a7e),
                            District::Poor,
                            self.site.place,
                        );
                        g.deck = Some(self.gate_floor(&g));
                        (g, out)
                    };
                    // (Of the places where it can stand: dry, on no lot, square or churchyard.)
                    let clear = |g: &Stand| {
                        looked_in(self.land, g, 0.0).0
                            && gates.iter().all(|o| !o.1.meets(g, 0.5))
                            && self.stands.iter().all(|o| !o.meets(g, 0.0))
                            && !self
                                .squares
                                .iter()
                                .any(|q| polygons_meet(&g.corners(), &q.poly))
                    };
                    let Some((g, out)) = Some(place_at()).filter(|c| clear(&c.0)) else {
                        if !s.land && !lost.contains(&k) {
                            lost.push(k);
                        }
                        continue;
                    };
                    gates.push((
                        Gate {
                            at: x,
                            out,
                            main: s.way == Way::Main,
                            stand: 0,
                        },
                        g,
                    ));
                }
                along_s += a.distance(b);
            }
        }
        (gates, lost)
    }

    /// A gatehouse's floor: over the highest of the land's lattice points
    /// under its passage and before its ends, 2.5 m out (its stair's door
    /// opens off the passage), as a lot's floor is over those under it.
    fn gate_floor(&self, g: &Stand) -> f32 {
        let size = g.lot.size;
        let side = if g.kind == Kind::Postern { 2.6 } else { 5.6 };
        let mut strip = *g;
        strip.corner = g.at(side, -2.5);
        strip.lot.size = Vec2::new(size.x - 2.0 * side, size.y + 5.0);
        crate::country::ground_under(self.land, &strip).0 + crate::country::OVER
    }

    /// The street just inside the wall, broken where the water or a close is.
    fn wall_street(&mut self) {
        if self.ring.is_empty() {
            return;
        }
        // The wall's line, moved in square to it (each corner along the
        // middle of its two stretches' ways in), a point every 8 m or less.
        let ring = self.ring_points();
        let n = ring.len().saturating_sub(1);
        let inward = |a: Vec2, b: Vec2| {
            let t = (b - a).try_normalize().unwrap_or(Vec2::X);
            let i = Vec2::new(-t.y, t.x);
            if i.dot(self.c - a) < 0.0 { -i } else { i }
        };
        let mut corners: Vec<Vec2> = Vec::new();
        for k in 0..=n {
            let (Some(&p), Some(&prev), Some(&next)) = (
                ring.get(k % n.max(1)),
                ring.get((k + n - 1) % n.max(1)),
                ring.get((k + 1) % n.max(1)),
            ) else {
                continue;
            };
            let (a, b) = (inward(prev, p), inward(p, next));
            let mid = (a + b).try_normalize().unwrap_or(a);
            let stretch = 1.0 / mid.dot(a).max(0.5);
            corners.push(p + mid * WALL_STREET * stretch);
        }
        let mut pts: Vec<Vec2> = Vec::new();
        for w in corners.windows(2) {
            let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else {
                continue;
            };
            let steps = (a.distance(b) / STEP).ceil().max(1.0) as usize;
            for k in 0..steps {
                pts.push(a + (b - a) * (k as f32 / steps as f32));
            }
        }
        if let Some(&first) = pts.first() {
            pts.push(first);
        }
        let ok = |g: &Grow, p: Vec2| {
            g.dry_round(p, 3.0)
                && !g
                    .squares
                    .iter()
                    .any(|s| s.what == Open::Close && s.contains(p))
                && !g
                    .gates
                    .iter()
                    .any(|gt| g.stands.get(gt.stand).is_some_and(|s| s.holds(p, 1.0)))
        };
        let mut runs: Vec<Vec<Vec2>> = vec![Vec::new()];
        let mut last: Option<Vec2> = None;
        for p in pts {
            let fine = ok(self, p) && last.is_none_or(|l| self.grade(l, p) <= GRADE);
            if fine {
                if let Some(run) = runs.last_mut() {
                    run.push(p);
                }
            } else {
                runs.push(Vec::new());
            }
            last = Some(p);
        }
        // The line's first and last points are one: a run through them is one run.
        if runs.len() >= 2
            && runs.first().is_some_and(|r| !r.is_empty())
            && runs.last().is_some_and(|r| !r.is_empty())
        {
            let first = runs.remove(0);
            if let Some(last) = runs.last_mut() {
                last.extend(first.into_iter().skip(1));
            }
        }
        for run in runs {
            if run.len() >= 3 {
                self.add_street(Street {
                    pts: run,
                    half: 2.5,
                    way: Way::Wall,
                    core: false,
                    planned: false,
                    land: false,
                });
            }
        }
    }

    /// A small square inside each gate, and where two main streets meet away from the market.
    fn gate_squares(&mut self) {
        let gates = self.gates.clone();
        for g in gates {
            let r = self.rng.range(9.0, 13.0);
            let along = Vec2::new(-g.out.y, g.out.x);
            // (To one side of the street in, so its well has room beside it.)
            let tries = [1.0, 0.8, 0.6, 0.45].into_iter().flat_map(|shrink| {
                [0.0, 6.0, 12.0].into_iter().flat_map(move |further| {
                    [0.6, -0.6, 0.0].map(move |side| (shrink, further, side))
                })
            });
            for (shrink, further, side) in tries {
                let r = r * shrink;
                let c = g.at - g.out * (kinds::works::GATE.y * 0.5 + 3.0 + r * 1.2 + further)
                    + along * side * r;
                let poly = odd_poly(c, r, along, 1.3, 6, &mut self.rng);
                if poly.iter().all(|p| self.dry(*p) && self.within(*p, 1.0)) && self.open(&poly) {
                    self.add_square(poly, Open::Gate);
                    break;
                }
            }
        }
        // Main streets that meet (or a land's lane on one) away from the market.
        let mains: Vec<usize> = (0..self.streets.len())
            .filter(|&n| {
                self.streets
                    .get(n)
                    .is_some_and(|s| matches!(s.way, Way::Main | Way::Street))
            })
            .collect();
        let mut meets: Vec<Vec2> = Vec::new();
        for (i, &a) in mains.iter().enumerate() {
            for &b in mains.iter().skip(i + 1) {
                let (Some(sa), Some(sb)) = (self.streets.get(a), self.streets.get(b)) else {
                    continue;
                };
                for (one, other) in [(sa, sb), (sb, sa)] {
                    for p in [one.pts.first(), one.pts.last()].into_iter().flatten() {
                        if other.distance(*p) < 4.0
                            && p.distance(self.c) > self.market_r * 1.5 + 20.0
                            && self.within(*p, 14.0)
                            && meets.iter().all(|m| m.distance(*p) > 40.0)
                        {
                            meets.push(*p);
                        }
                    }
                }
            }
        }
        for m in meets {
            let r = self.rng.range(10.0, 14.0);
            let poly = odd_poly(m, r, Vec2::X, 1.2, 6, &mut self.rng);
            if poly.iter().all(|p| self.dry(*p)) && self.square_at(m).is_none() && self.open(&poly)
            {
                self.add_square(poly, Open::Crossing);
            }
        }
    }

    /// (Step 6) A street along each bank of the river where it runs inside the
    /// wall, a quay's depth back from the water.
    fn riverside(&mut self) {
        let waters = self.land.waters(crate::land::tile_of(self.c));
        let reaches: Vec<crate::land::Reach> = waters
            .reaches
            .iter()
            .filter(|r| !r.lake && near(self.c, r.a, r.b).0 < self.r)
            .copied()
            .collect();
        // Chained, upstream to down.
        let mut used = vec![false; reaches.len()];
        let mut chains: Vec<Vec<crate::land::Reach>> = Vec::new();
        for i in 0..reaches.len() {
            if used.get(i).copied().unwrap_or(true) {
                continue;
            }
            let Some(&first) = reaches.get(i) else {
                continue;
            };
            // Back to the head of its chain.
            let mut head = first;
            let mut guard = 0;
            while let Some(k) = reaches.iter().position(|r| r.b.distance(head.a) < 1.0) {
                if used.get(k).copied().unwrap_or(true) || guard > reaches.len() {
                    break;
                }
                head = *reaches.get(k).unwrap_or(&head);
                guard += 1;
            }
            let mut chain = Vec::new();
            let mut at = Some(head);
            while let Some(r) = at {
                let Some(k) = reaches.iter().position(|q| q.a == r.a && q.b == r.b) else {
                    break;
                };
                if used.get(k).copied().unwrap_or(true) {
                    break;
                }
                if let Some(u) = used.get_mut(k) {
                    *u = true;
                }
                chain.push(r);
                at = reaches.iter().find(|q| q.a.distance(r.b) < 1.0).copied();
            }
            chains.push(chain);
        }
        for chain in chains {
            for side in [1.0f32, -1.0] {
                let mut run: Vec<Vec2> = Vec::new();
                let mut runs: Vec<Vec<Vec2>> = Vec::new();
                for r in &chain {
                    let len = r.a.distance(r.b);
                    let Some(along) = (r.b - r.a).try_normalize() else {
                        continue;
                    };
                    let n = Vec2::new(-along.y, along.x) * side;
                    let steps = (len / STEP).ceil().max(1.0) as usize;
                    for k in 0..steps {
                        let m = r.a + along * (k as f32 * len / steps as f32);
                        // The water's edge on this side.
                        let mut e = 0.0;
                        while e < 40.0 && !self.dry(m + n * e) {
                            e += 1.0;
                        }
                        let p = m + n * (e + QUAY_DRY + 0.3 + 2.5);
                        let fine = e < 40.0
                            && p.distance(self.c) < self.r - 3.0
                            && self.wall_distance(p) > 12.0
                            && self.dry_round(p, 3.0)
                            && self.square_at(p).is_none()
                            && run.last().is_none_or(|l| {
                                self.grade(*l, p) <= GRADE && l.distance(p) < STEP * 1.8
                            });
                        if fine {
                            run.push(p);
                        } else {
                            runs.push(std::mem::take(&mut run));
                            if fine_alone(self, p, e) {
                                run.push(p);
                            }
                        }
                    }
                }
                runs.push(run);
                for run in runs {
                    if run.len() >= 3 {
                        // Ways from it into the town about every 100 m (through
                        // a gate where they cross the wall): it stays if one is found.
                        let k = self.streets.len();
                        let n = run.len();
                        let ways = (n / 15).max(1);
                        let mut ins = Vec::new();
                        for w in 0..ways {
                            let mid = run
                                .get(n * (2 * w + 1) / (2 * ways))
                                .copied()
                                .unwrap_or(self.c);
                            let inward = (self.c - mid).try_normalize().unwrap_or(Vec2::X);
                            let how = How {
                                planned: false,
                                core: false,
                                max: 40,
                                free: true,
                            };
                            ins.extend(self.grow_lane(mid, inward, k, how));
                        }
                        if ins.is_empty() {
                            continue;
                        }
                        self.add_street(Street {
                            pts: run,
                            half: 2.5,
                            way: Way::Quayside,
                            core: false,
                            planned: false,
                            land: false,
                        });
                        for pts in ins {
                            self.add_street(Street {
                                pts,
                                half: 1.4,
                                way: Way::Lane,
                                core: false,
                                planned: false,
                                land: false,
                            });
                        }
                    }
                }
            }
        }
        fn fine_alone(g: &Grow, p: Vec2, e: f32) -> bool {
            e < 40.0
                && p.distance(g.c) < g.r - 3.0
                && g.wall_distance(p) > 12.0
                && g.dry_round(p, 3.0)
                && g.square_at(p).is_none()
        }
    }

    /// A city's planned quarters: one or two of the sectors between its
    /// main streets, outside the core.
    fn quarters(&mut self) {
        let mut bearings: Vec<f32> = self
            .streets
            .iter()
            .filter(|s| s.way == Way::Main)
            .filter_map(|s| {
                let p = s.pts.iter().min_by(|a, b| {
                    (a.distance(self.c) - self.core - 20.0)
                        .abs()
                        .total_cmp(&(b.distance(self.c) - self.core - 20.0).abs())
                })?;
                Some(self.bearing(*p).rem_euclid(TAU))
            })
            .collect();
        bearings.sort_by(f32::total_cmp);
        bearings.dedup_by(|a, b| apart(*a, *b) < 0.2);
        let n = bearings.len();
        if n < 2 {
            return;
        }
        let mut sectors: Vec<(f32, f32)> = (0..n)
            .filter_map(|i| {
                let a = *bearings.get(i)?;
                let b = *bearings.get((i + 1) % n)?;
                let b = if b <= a { b + TAU } else { b };
                (b - a >= 70f32.to_radians()).then_some((a + 0.15, b - 0.15))
            })
            .collect();
        let want = if self.city() {
            1 + usize::from(self.rng.chance(0.5))
        } else {
            usize::from(self.rng.chance(0.35))
        };
        while self.planned.len() < want && !sectors.is_empty() {
            let k = self.rng.below(sectors.len());
            self.planned.push(sectors.remove(k));
        }
    }

    fn planned_at(&self, p: Vec2) -> bool {
        if p.distance(self.c) < self.core {
            return false;
        }
        let a = self.bearing(p).rem_euclid(TAU);
        self.planned
            .iter()
            .any(|&(lo, hi)| (a >= lo && a <= hi) || (a + TAU >= lo && a + TAU <= hi))
    }

    /// (Step 4) Streets and lanes, grown off the streets there are.
    fn lanes(&mut self) {
        let mut queue: Vec<(usize, u32)> = (0..self.streets.len()).map(|n| (n, 0)).collect();
        let most = if self.city() { 520 } else { 240 };
        let mut q = 0;
        while let Some(&(parent, depth)) = queue.get(q) {
            q += 1;
            if self.streets.len() >= most {
                break;
            }
            let Some(p) = self.streets.get(parent).cloned() else {
                continue;
            };
            let len = p.length();
            let mut s = self.rng.range(10.0, 24.0);
            let mut side = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
            while s < len - 10.0 {
                let (at, t) = p.at(s);
                let planned = self.planned_at(at);
                let core = at.distance(self.c) < self.core;
                let gap = if planned {
                    46.0
                } else if core {
                    self.rng.range(30.0, 42.0)
                } else {
                    self.rng.range(38.0, 52.0)
                };
                let both = planned || (p.way == Way::Main && !core);
                let sides: Vec<f32> = if both { vec![1.0, -1.0] } else { vec![side] };
                side = -side;
                for sd in sides {
                    let deepest = if core { 4 } else { 3 };
                    if depth >= deepest {
                        continue;
                    }
                    let n = Vec2::new(-t.y, t.x) * sd;
                    // From the wall street and the quays only inwards.
                    if matches!(p.way, Way::Wall) && n.dot(self.c - at) < 0.0 {
                        continue;
                    }
                    if !self.within(at, WALL_STREET - 2.0)
                        || self.square_at(at + n * 6.0).is_some()
                        || self
                            .nearest(at + n * (p.half + 4.0), &[parent])
                            .is_some_and(|b| b.1 < 10.0)
                    {
                        continue;
                    }
                    let jitter = if planned {
                        0.0
                    } else if core {
                        self.rng.range(-0.45, 0.45)
                    } else {
                        self.rng.range(-0.2, 0.2)
                    };
                    let dir = turn(n, jitter);
                    let max = if planned {
                        30
                    } else if core {
                        16
                    } else {
                        26
                    };
                    let how = How {
                        planned,
                        core,
                        max,
                        free: false,
                    };
                    if let Some(pts) = self.grow_lane(at, dir, parent, how) {
                        // (A lane where a street would reach a lot's steps.)
                        let way = if (planned || depth == 0) && !self.over_steps(&pts, 2.5) {
                            Way::Street
                        } else {
                            Way::Lane
                        };
                        let half = if way == Way::Street { 2.5 } else { 1.8 };
                        let k = self.add_street(Street {
                            pts,
                            half,
                            way,
                            core,
                            planned,
                            land: false,
                        });
                        queue.push((k, depth + 1));
                    }
                }
                s += gap;
            }
        }
    }

    /// A lane from `from` (on street `parent`) going `dir`, 8 m a step:
    /// its points, ending where it meets a street, a square or the water;
    /// None when it meets none of these in `max` steps.
    fn grow_lane(&mut self, from: Vec2, dir: Vec2, parent: usize, how: How) -> Option<Vec<Vec2>> {
        let How {
            planned,
            core,
            max,
            free,
        } = how;
        let mut pts = vec![from];
        let (mut cur, mut d) = (from, dir);
        let mut bend = 0.0f32;
        let turns = [0.0, 0.26, -0.26, 0.52, -0.52, 0.79, -0.79, 1.05, -1.05];
        for step in 0..max {
            // (In the core a lane's bend drifts, so it curves this way and that.)
            let wobble = if planned {
                0.0
            } else if core {
                bend = (bend + self.rng.range(-0.14, 0.14)).clamp(-0.3, 0.3);
                bend
            } else {
                self.rng.range(-0.06, 0.06)
            };
            let mut chosen = None;
            for t in turns {
                let nd = turn(d, wobble + t);
                let next = cur + nd * STEP;
                if self.grade(cur, next) <= GRADE {
                    chosen = Some((nd, next));
                    break;
                }
            }
            let (nd, next) = chosen?;
            if !self.dry_round(next, 2.5) {
                // A landing at the water.
                return (pts.len() >= 3 && !self.dry(cur + nd * (STEP + 4.0))).then_some(pts);
            }
            // Into a square: to where it is entered.
            if let Some(entry) = (1..=STEP as usize)
                .map(|m| cur + nd * m as f32)
                .find(|p| self.square_at(*p).is_some())
            {
                return self.end_at(pts, entry);
            }
            // (Where a square's edge comes as near as a street it would
            // join, onto the square instead, unless the street is nearer: a
            // lane opens on a square it comes by, not on a churchyard. It
            // ends the first whole metre in from the edge.)
            let edge = self
                .squares
                .iter()
                .filter(|q| q.what != Open::Close)
                .flat_map(|q| {
                    let n = q.poly.len();
                    (0..n).filter_map(move |i| {
                        Some(near(next, *q.poly.get(i)?, *q.poly.get((i + 1) % n)?))
                    })
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let not: &[usize] = if step < 2 { &[parent] } else { &[] };
            let street = self.nearest(next, not);
            if let Some((dist, at)) = edge
                && dist < JOIN
                && street.is_none_or(|s| dist <= s.1)
                && (step >= 1 || at.distance(from) > 14.0)
                && (free || self.within(at, 2.0))
                && let Some(aim) = (at - cur).try_normalize()
                && let Some(entry) = (1..=cur.distance(at).ceil() as usize + 1)
                    .map(|m| cur + aim * m as f32)
                    .find(|p| self.square_at(*p).is_some())
            {
                return self.end_at(pts, entry);
            }
            if let Some((_, dist, q)) = street
                && dist < JOIN
                && (step >= 1 || q.distance(from) > 14.0)
                && (free || self.within(q, 2.0))
            {
                if core && self.rng.chance(0.25) {
                    self.meets.push(q);
                }
                return self.end_at(pts, q);
            }
            if !free && !self.within(next, WALL_STREET + 2.0) {
                return None;
            }
            pts.push(next);
            cur = next;
            d = nd;
        }
        None
    }

    /// A lane's last point `end`: a short last step is taken with the one
    /// before; None when its last step climbs too much.
    fn end_at(&self, mut pts: Vec<Vec2>, end: Vec2) -> Option<Vec<Vec2>> {
        if pts.len() >= 2 && pts.last().is_some_and(|l| l.distance(end) < 3.0) {
            pts.pop();
        }
        let last = *pts.last()?;
        if self.grade(last, end) > GRADE {
            return None;
        }
        // (Nor through a churchyard on the way.)
        let len = last.distance(end);
        let through = (0..len.floor() as usize).any(|m| {
            let p = last + (end - last) * (m as f32 / len.max(1e-3));
            p.distance(end) > 1.0
                && self
                    .squares
                    .iter()
                    .any(|q| q.what == Open::Close && q.contains(p))
        });
        if through {
            return None;
        }
        pts.push(end);
        // (Nor over the landing and steps before a lot's door, a lane wide.)
        if self.over_steps(&pts, 1.8) {
            return None;
        }
        // (A lane of a few metres is no lane.)
        (pts.windows(2).map(seg_len).sum::<f32>() >= 6.0).then_some(pts)
    }

    /// Whether a street along `pts`, `half` wide each side, would reach the
    /// landing or steps before a lot's door.
    fn over_steps(&self, pts: &[Vec2], half: f32) -> bool {
        pts.windows(2).any(|w| {
            let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else {
                return false;
            };
            let near = self.step_bins.near(Rect {
                lo: a.min(b) - half,
                hi: a.max(b) + half,
            });
            near.into_iter().any(|n| {
                self.steps
                    .get(n as usize)
                    .is_some_and(|p| stretch_to_polygon(a, b, p) < half)
            })
        })
    }

    /// Odd small squares where lanes of the core meet.
    fn odd_squares(&mut self) {
        let meets = std::mem::take(&mut self.meets);
        for m in meets {
            if self.squares.iter().any(|s| s.centre().distance(m) < 40.0) {
                continue;
            }
            let r = self.rng.range(7.0, 11.0);
            let long = Vec2::from_angle(self.rng.range(0.0, TAU));
            let poly = odd_poly(m, r, long, 1.4, 5 + self.rng.below(3), &mut self.rng);
            if poly
                .iter()
                .all(|p| self.dry(*p) && self.within(*p, WALL_STREET + 3.0))
                && !self.on_start_line(m, r + 4.0)
                && self.open(&poly)
            {
                self.add_square(poly, Open::Odd);
            }
        }
    }

    fn on_start_line(&self, p: Vec2, d: f32) -> bool {
        self.start.is_some_and(|(a, b)| near(p, a, b).0 < d)
    }

    /// Whether an end of street `k` meets something: another street, a
    /// square, a gate, the pad's rim, the water.
    fn end_ok(&self, k: usize, p: Vec2, prev: Vec2) -> bool {
        // (A quayside runs along the water to its ends.)
        if self.streets.get(k).is_some_and(|s| s.way == Way::Quayside) {
            return true;
        }
        let others = self
            .streets
            .iter()
            .enumerate()
            .any(|(n, s)| n != k && s.distance(p) <= s.half + 1.5);
        let closed = self
            .streets
            .get(k)
            .and_then(|s| Some(s.pts.first()?.distance(*s.pts.last()?) < 1.0))
            .unwrap_or(false);
        let square = self.squares.iter().any(|s| s.contains(p));
        let gate = self
            .gates
            .iter()
            .any(|g| self.stands.get(g.stand).is_some_and(|s| s.holds(p, 3.0)));
        let rim = p.distance(self.c) >= self.r + self.reach - 10.0;
        let ahead = (p - prev).try_normalize().unwrap_or(Vec2::ZERO);
        let water = (0..=8).any(|m| !self.dry(p + ahead * m as f32));
        others || closed || square || gate || rim || water
    }

    /// No dead ends: a street end that meets nothing is cut back to the
    /// last place it met something, or the street goes.
    fn prune(&mut self) {
        for _ in 0..8 {
            let mut changed = false;
            for k in 0..self.streets.len() {
                let Some(s) = self.streets.get(k) else {
                    continue;
                };
                if s.land || s.pts.len() < 2 {
                    continue;
                }
                let pts = s.pts.clone();
                let n = pts.len();
                let end = |i: usize, j: usize| {
                    self.end_ok(
                        k,
                        *pts.get(i).unwrap_or(&Vec2::ZERO),
                        *pts.get(j).unwrap_or(&Vec2::ZERO),
                    )
                };
                let (head, tail) = (end(0, 1), end(n - 1, n - 2));
                if head && tail {
                    continue;
                }
                let joined = |i: usize| -> bool {
                    let Some(&p) = pts.get(i) else { return false };
                    self.streets
                        .iter()
                        .enumerate()
                        .any(|(m, o)| m != k && o.distance(p) <= o.half + 1.5)
                        || self.squares.iter().any(|q| q.contains(p))
                };
                let (mut lo, mut hi) = (0, n - 1);
                if !head {
                    lo = (1..n).find(|&i| joined(i)).unwrap_or(n);
                }
                if !tail {
                    hi = (0..n - 1).rev().find(|&i| joined(i)).unwrap_or(0);
                }
                let kept: Vec<Vec2> = if lo < hi {
                    pts.get(lo..=hi).map(<[Vec2]>::to_vec).unwrap_or_default()
                } else {
                    Vec::new()
                };
                if let Some(s) = self.streets.get_mut(k) {
                    // (A stub of a few metres left at a junction goes too.)
                    let long = kept.windows(2).map(seg_len).sum::<f32>() >= 6.0;
                    s.pts = if kept.len() >= 2 && long {
                        kept
                    } else {
                        Vec::new()
                    };
                }
                changed = true;
            }
            if !changed {
                break;
            }
            self.rebin_streets();
        }
        self.rebin_streets();
    }

    /// Every street front a lot could take, every 4 m on both sides, and
    /// along the sides of the squares (their lots face in).
    fn spots(&self, region: Region) -> Vec<(usize, Spot)> {
        let mut out = Vec::new();
        for (n, s) in self.streets.iter().enumerate() {
            let len = s.length();
            let mut d = 2.0;
            while d < len - 2.0 {
                let (p, t) = s.at(d);
                for side in [1.0, -1.0] {
                    let o = Vec2::new(-t.y, t.x) * side;
                    let at = p + o * (s.half + 0.3);
                    let fine = match region {
                        Region::In => self.within(at, WALL_KEEP),
                        Region::Out => !self.within(at, -8.0),
                    };
                    if fine {
                        out.push((
                            n,
                            Spot {
                                at,
                                out: o,
                                along: t,
                                square: None,
                            },
                        ));
                    }
                }
                d += 4.0;
            }
        }
        if region == Region::In {
            for (n, a, t, o, len) in self.square_sides() {
                let mut d = 2.0;
                while d < len - 2.0 {
                    out.push((
                        usize::MAX - n,
                        Spot {
                            at: a + t * d + o * 0.3,
                            out: o,
                            along: t,
                            square: Some(n),
                        },
                    ));
                    d += 3.0;
                }
            }
        }
        out
    }

    /// Each side of each square a lot can front (not a church's own
    /// ground): the square's place in `squares`, where the side starts,
    /// the way along it, the way out of the square across it, its length.
    fn square_sides(&self) -> Vec<(usize, Vec2, Vec2, Vec2, f32)> {
        let mut sides = Vec::new();
        for (n, sq) in self.squares.iter().enumerate() {
            if matches!(sq.what, Open::Close | Open::Parvis | Open::Church) {
                continue;
            }
            let c = sq.centre();
            let k = sq.poly.len();
            for i in 0..k {
                let (Some(&a), Some(&b)) = (sq.poly.get(i), sq.poly.get((i + 1) % k)) else {
                    continue;
                };
                let Some(t) = (b - a).try_normalize() else {
                    continue;
                };
                let mut o = Vec2::new(-t.y, t.x);
                if o.dot((a + b) * 0.5 - c) < 0.0 {
                    o = -o;
                }
                sides.push((n, a, t, o, a.distance(b)));
            }
        }
        sides
    }

    /// (Step 7) The landmarks a town of its size has, each on the street front that suits it.
    fn landmarks(&mut self) {
        let mut wanted: Vec<Kind> = Vec::new();
        for &(want, n) in self.site.wants() {
            let crate::land::Want::Has(kind) = want else {
                continue;
            };
            let skip = matches!(
                kind,
                Kind::Cathedral
                    | Kind::Minster
                    | Kind::ParishChurch
                    | Kind::Monastery
                    | Kind::Castle
                    | Kind::Cloister
                    | Kind::Gatehouse
                    | Kind::Wall
                    | Kind::WallTower
                    | Kind::Fountain
                    | Kind::Cross
                    | Kind::Well
                    | Kind::Cemetery
                    | Kind::CharnelHouse
            );
            if !skip {
                wanted.extend(std::iter::repeat_n(kind, n as usize));
            }
        }
        // And the grammar's: a city's bishop's palace by its cathedral and
        // a bell tower on its market; houses round a court and a garden in
        // the rich quarters; a chapel by a gate.
        if self.city() {
            wanted.push(Kind::BellTower);
        }
        // The market's halls first, then the great houses, then the rest.
        let rank = |k: &Kind| match k {
            Kind::TownHall | Kind::CouncilHouse | Kind::MarketHall | Kind::Guildhall => 0,
            Kind::BellTower | Kind::Palace => 1,
            Kind::Castle | Kind::Monastery => 2,
            _ => 3,
        };
        wanted.sort_by_key(rank);
        let spots = self.spots(Region::In);
        for kind in wanted {
            self.landmark(kind, &spots, 0);
        }
    }

    /// The churches, before the lanes grow round them: a city's minster
    /// with its cloister, and the parish churches, each on a street front
    /// with a small square before its west door and its churchyard round
    /// it (a graveyard beside the first).
    fn churches(&mut self) {
        let mut want: Vec<Kind> = Vec::new();
        let mut graves = 0;
        for &(w, n) in self.site.wants() {
            match w {
                crate::land::Want::Has(
                    k @ (Kind::Minster | Kind::ParishChurch | Kind::Monastery | Kind::Castle),
                ) => {
                    want.extend(std::iter::repeat_n(k, n as usize));
                }
                crate::land::Want::Has(Kind::Cemetery) => graves += n,
                _ => {}
            }
        }
        // (And the grammar's great grounds, 60 m square: a city's bishop's
        // palace, houses round a court and a garden in the rich quarters, a
        // chapel by a gate. Each is laid before the lanes grow round it.)
        want.extend(if self.city() {
            &[
                Kind::Palace,
                Kind::TownBlock,
                Kind::TownBlock,
                Kind::Garden,
                Kind::Chapel,
            ][..]
        } else {
            &[Kind::TownBlock, Kind::Garden, Kind::Chapel][..]
        });
        // (The minster and the castle first, the hardest to fit; then the
        // parish churches; then the friaries, which may stand outside a gate.)
        let rank = |k: &Kind| match k {
            Kind::Minster => 0,
            Kind::Castle => 1,
            Kind::ParishChurch => 2,
            Kind::Monastery => 3,
            _ => 4,
        };
        want.sort_by_key(rank);
        // (Where a road or a lane of the land will pass the wall, its
        // gatehouse's place is held: a church does not stand in its way.)
        self.held = self
            .gates_at(&self.wall_ring())
            .0
            .into_iter()
            .map(|g| g.1)
            .filter(|g| g.kind == Kind::Gatehouse)
            .collect();
        let joined = self.joined();
        let spots: Vec<(usize, Spot)> = self
            .spots(Region::In)
            .into_iter()
            .filter(|(n, s)| s.square.is_some() || joined.get(*n).copied().unwrap_or(false))
            .collect();
        let mut parishes = 0;
        for kind in want {
            // (Where a city has no room for a castle's 60 m, a keep and
            // bailey. Where a town has none for a friary's precinct inside
            // its wall, it stands outside a gate on a way out, as the
            // friars' often did; so does a city's minster, as many an abbey
            // did, and its keep and bailey.)
            let placed = self
                .landmark(kind, &spots, parishes)
                .or_else(|| match kind {
                    Kind::Castle => self
                        .landmark(Kind::Keep, &spots, parishes)
                        .or_else(|| self.landmark(Kind::Keep, &self.out_spots(), parishes)),
                    Kind::Monastery | Kind::Minster => {
                        self.landmark(kind, &self.out_spots(), parishes)
                    }
                    _ => None,
                });
            let Some((n, back)) = placed else {
                continue;
            };
            let mut owned = vec![n];
            if kind == Kind::Minster {
                owned.extend(self.cloister(n));
            } else if kind == Kind::ParishChurch {
                parishes += 1;
                if graves > 0 {
                    let yard = self.graveyard(n, back);
                    if !yard.is_empty() {
                        graves -= 1;
                    }
                    owned.extend(yard);
                }
            }
            let margin = if kind == Kind::Minster { CLOSE } else { 5.0 };
            for k in owned {
                if let Some(s) = self.stands.get(k) {
                    let poly = grown_poly(s, margin);
                    self.add_square(poly, Open::Close);
                }
            }
        }
    }

    /// The fronts outside the wall on the land's roads and lanes out.
    fn out_spots(&self) -> Vec<(usize, Spot)> {
        self.spots(Region::Out)
            .into_iter()
            .filter(|(n, _)| self.streets.get(*n).is_some_and(|st| st.land))
            .collect()
    }

    /// Streets joined to the main ones by no way (a quayside no lane
    /// came to) go.
    fn connect(&mut self) {
        let reached = self.joined();
        for (s, r) in self.streets.iter_mut().zip(&reached) {
            if !r {
                s.pts.clear();
            }
        }
        self.rebin_streets();
    }

    /// Which streets are joined to the land's roads, by way of others and of squares.
    fn joined(&self) -> Vec<bool> {
        let n = self.streets.len();
        let mut reached: Vec<bool> = self.streets.iter().map(|s| s.land).collect();
        let mut queue: Vec<usize> = (0..n)
            .filter(|&k| reached.get(k).copied().unwrap_or(false))
            .collect();
        let mut q = 0;
        while let Some(&k) = queue.get(q) {
            q += 1;
            let Some(s) = self.streets.get(k) else {
                continue;
            };
            let squares: Vec<usize> = (0..self.squares.len())
                .filter(|&m| {
                    self.squares
                        .get(m)
                        .is_some_and(|sq| s.pts.iter().any(|p| sq.contains(*p)))
                })
                .collect();
            for p in &s.pts {
                for &id in self.street_bins.at(*p) {
                    let (m, i) = ((id >> 16) as usize, (id & 0xffff) as usize);
                    if reached.get(m).copied().unwrap_or(true) {
                        continue;
                    }
                    let Some(o) = self.streets.get(m) else {
                        continue;
                    };
                    let near = matches!((o.pts.get(i), o.pts.get(i + 1)), (Some(&a), Some(&b))
                        if near(*p, a, b).0 <= o.half + 1.5);
                    if near {
                        if let Some(r) = reached.get_mut(m) {
                            *r = true;
                        }
                        queue.push(m);
                    }
                }
            }
            // And those that come into one of its squares.
            for (m, o) in self.streets.iter().enumerate() {
                if reached.get(m).copied().unwrap_or(true) {
                    continue;
                }
                let shares = squares.iter().any(|&sq| {
                    self.squares
                        .get(sq)
                        .is_some_and(|sq| o.pts.iter().any(|p| sq.contains(*p)))
                });
                if shares {
                    if let Some(r) = reached.get_mut(m) {
                        *r = true;
                    }
                    queue.push(m);
                }
            }
        }
        reached
    }

    /// How well a landmark of `kind` suits the spot.
    fn suits(&self, kind: Kind, s: &Spot) -> Option<f32> {
        let d = s.at.distance(self.c);
        let ring = self.ring_of(s.at);
        let gate = self
            .gates
            .iter()
            .map(|g| g.at.distance(s.at))
            .fold(f32::INFINITY, f32::min);
        let churches: Vec<Vec2> = self
            .stands
            .iter()
            .filter(|t| matches!(role(t.kind), Role::Great | Role::Parish))
            .map(Stand::centre)
            .collect();
        let near_church = churches
            .iter()
            .map(|c| c.distance(s.at))
            .fold(f32::INFINITY, f32::min);
        let on_market = s
            .square
            .and_then(|n| self.squares.get(n))
            .is_some_and(|q| q.what == Open::Market);
        Some(match kind {
            Kind::Minster => {
                if near_church < 150.0 {
                    return None;
                }
                -(d / ring - 0.55).abs() * 60.0 + 25.0 * s.out.x
            }
            Kind::ParishChurch => {
                if near_church < 110.0 || d < self.market_r + 40.0 {
                    return None;
                }
                25.0 * s.out.x - (d / ring - 0.5).abs() * 30.0
            }
            Kind::TownHall | Kind::CouncilHouse | Kind::MarketHall | Kind::Guildhall => {
                (if on_market { 100.0 } else { 0.0 }) - d * 0.3
            }
            Kind::Monastery => {
                if near_church < 50.0 {
                    return None;
                }
                50.0 * d / ring
            }
            Kind::Castle | Kind::Keep => self.height(s.at) - self.site.level + 40.0 * d / ring,
            Kind::BellTower => (if on_market { 100.0 } else { 0.0 }) - d * 0.3,
            Kind::Palace => {
                let great = self
                    .stands
                    .iter()
                    .filter(|t| role(t.kind) == Role::Great)
                    .map(|t| t.centre().distance(s.at))
                    .fold(f32::INFINITY, f32::min);
                -great
            }
            Kind::TownBlock | Kind::Garden => {
                let rich = if self.district(s.at) == District::Rich {
                    60.0
                } else {
                    0.0
                };
                rich - d * 0.2
            }
            Kind::Chapel => -gate,
            Kind::Hospital => -gate,
            Kind::Inn => {
                let other = self
                    .stands
                    .iter()
                    .filter(|t| t.kind == Kind::Inn)
                    .map(|t| t.centre().distance(s.at))
                    .fold(f32::INFINITY, f32::min);
                if other < 50.0 {
                    return None;
                }
                -gate.min(d - self.market_r)
            }
            _ => -d * 0.5,
        })
    }

    /// Places one landmark: its stand, and how far it stands back behind a square.
    fn landmark(
        &mut self,
        kind: Kind,
        spots: &[(usize, Spot)],
        parishes: u32,
    ) -> Option<(usize, f32)> {
        let mut scored: Vec<(f32, Spot)> = spots
            .iter()
            .filter_map(|(_, s)| Some((self.suits(kind, s)?, *s)))
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        let need = kind.need();
        let (size, seed) = match kind {
            Kind::Minster => {
                let (_, lot) = minster(self.seed);
                (lot.size, lot.seed)
            }
            Kind::ParishChurch => {
                let seed = gothic::church::dealing(
                    self.rng.next_u64() as u32,
                    design(self.seed, 3 + parishes * 2),
                );
                (
                    kinds::church_ground(&gothic::church::Plan::parish(seed)),
                    u64::from(seed),
                )
            }
            _ => (need.max, self.rng.next_u64()),
        };
        let church = matches!(role(kind), Role::Great | Role::Parish) && kind != Kind::Monastery;
        let fall = if role(kind) == Role::Row {
            ROW_FALL
        } else {
            GREAT_FALL
        };
        let district = match kind {
            Kind::Minster | Kind::ParishChurch | Kind::Monastery => District::Clerical,
            Kind::TownHall | Kind::CouncilHouse | Kind::MarketHall | Kind::Guildhall => {
                District::Market
            }
            _ => District::Rich,
        };
        let sizes = if matches!(role(kind), Role::Great | Role::Parish) {
            vec![size]
        } else {
            vec![size, (need.min + need.max) * 0.5, need.min]
        };
        // (A great ground of the grammar's, a court of houses or a garden,
        // is looked for at the best 200 spots: it may not be had.)
        let tries = if matches!(kind, Kind::TownBlock | Kind::Garden | Kind::Palace) {
            200
        } else {
            600
        };
        for (size, (_, s)) in sizes
            .into_iter()
            .flat_map(|z| scored.iter().take(tries).map(move |s| (z, s)))
        {
            // A church stands back behind a small square before its door.
            let back = if church && s.square.is_none() {
                CHURCH_SQUARE
            } else {
                0.0
            };
            let front = s.at + s.out * back;
            // (In the suburbs where its front is outside the wall.)
            let region = if self.within(s.at, 0.0) {
                Region::In
            } else {
                Region::Out
            };
            // (Its precinct free of other lots too; a minster's close
            // outside the wall, off the wall's room too. A keep outside
            // stands at the wall, as a city's castle is built into its
            // defences: nothing but its precinct between it and the
            // wall's room.)
            let fits = |g: &Self, t: &Stand| {
                let precinct = grown(t, PRECINCT);
                if g.stands.iter().any(|o| o.meets(&precinct, 0.0)) {
                    return None;
                }
                if kind == Kind::Keep
                    && region == Region::Out
                    && !t
                        .corners()
                        .iter()
                        .any(|p| p.distance(g.c) <= g.ring_of(*p) + WALL_KEEP + PRECINCT)
                {
                    return None;
                }
                if kind == Kind::Minster
                    && region == Region::Out
                    && !grown(t, CLOSE)
                        .corners()
                        .iter()
                        .all(|p| g.in_region(*p, region))
                {
                    return None;
                }
                g.floor_if_fits(t, region, fall, false)
            };
            let place = self.site.place;
            let at = |b: f32| stand(kind, size, front + s.out * b, s.out, seed, district, place);
            // (Its steps keep off the streets. A church's go down onto its
            // own square, however far: where they reach past it, it stands
            // back for them and its square comes up to it. A friary has no
            // square before it: it is set back for its steps, as any other
            // lot is.)
            let first = at(0.0);
            let t = church
                .then(|| {
                    let floor = fits(self, &first)?;
                    Some((first, self.steps_of(&first, floor)?, 0.0))
                })
                .flatten()
                .or_else(|| self.stepped(&at, fits));
            let Some(t) = t else {
                continue;
            };
            let back = back + t.2;
            let front = s.at + s.out * back;
            let mut square = None;
            if church && back > 0.0 {
                let w = size.x.min(30.0) * 0.5 + 3.0;
                let poly = vec![
                    s.at - s.along * w,
                    s.at + s.along * w,
                    front + s.along * w,
                    front - s.along * w,
                ];
                // (Dry, inside the wall as its church is, on no lot and
                // on no gatehouse's place.)
                let clear = poly
                    .iter()
                    .all(|p| self.dry(*p) && (region == Region::Out || self.within(*p, WALL_KEEP)))
                    && self
                        .stands
                        .iter()
                        .all(|o| !(o.holds(s.at, 0.0) || poly.iter().any(|p| o.holds(*p, -0.3))))
                    && !self.held.iter().any(|g| polygons_meet(&poly, &g.corners()));
                if !clear {
                    continue;
                }
                square = Some(poly);
            }
            let n = self.add_stepped(t);
            if let Some(poly) = square {
                self.add_square(poly, Open::Church);
            }
            return Some((n, back));
        }
        None
    }

    /// A cloister on a great church's north side: its stand. Beside the
    /// nave with its east walk on the transept's line where it fits, else a
    /// bay further west at a time, else beside the choir, else smaller,
    /// else on the south side where the north has no room.
    fn cloister(&mut self, n: usize) -> Option<usize> {
        let church = self.stands.get(n).copied()?;
        let first = self.rng.range(24.0, 30.0);
        let seed = self.rng.next_u64();
        let c = self.cloister_beside(&church, first, seed)?;
        Some(self.add_stand(c))
    }

    /// Where [`cloister`](Self::cloister) stands beside `church`, `first`
    /// metres square where it fits.
    fn cloister_beside(&self, church: &Stand, first: f32, seed: u64) -> Option<Stand> {
        let (x, _) = church.axes();
        let north = if x.y < 0.0 { 1.0 } else { -1.0 };
        let long = church.lot.size.y;
        let (front, cross0, cross1, bay) = kinds::church_nave(church.kind, church.lot.seed)?;
        // (Outside the wall with its church, where that stands outside it.)
        let region = if self.ring.is_empty() || self.within(church.centre(), 0.0) {
            Region::In
        } else {
            Region::Out
        };
        for side in [north, -north] {
            let out = x * side;
            for size in [first, 22.0] {
                // (Its near edge, from the street: westward along the nave
                // from the crossing, then eastward along the choir.)
                let bays = if bay > 0.0 { bay } else { size };
                let west = (0..)
                    .map(|k| cross0 - size - k as f32 * bays)
                    .take_while(|&z| z >= front);
                let east = (0..)
                    .map(|k| cross1 + k as f32 * bays)
                    .take_while(|&z| z + size <= long);
                for near in west.chain(east) {
                    let cs = Vec2::splat(size);
                    let flank = church.at(
                        if side > 0.0 { church.lot.size.x } else { 0.0 },
                        near + cs.x * 0.5,
                    );
                    let c = stand(
                        Kind::Cloister,
                        cs,
                        flank + out * cs.y,
                        -out,
                        seed,
                        District::Clerical,
                        self.site.place,
                    );
                    // (Before the wall is laid, inside the pad by room for the
                    // close and the wall beyond, as the church is.)
                    let room = !self.ring.is_empty()
                        || c.corners()
                            .iter()
                            .all(|p| p.distance(self.c) <= self.r - 30.0);
                    if room && self.fits(&c, region, GREAT_FALL, false) {
                        return Some(c);
                    }
                }
            }
        }
        None
    }

    /// A graveyard beside parish church `n`, on either hand along its front
    /// (a charnel house beside it in a city): their stands.
    fn graveyard(&mut self, n: usize, back: f32) -> Vec<usize> {
        let mut out = Vec::new();
        let Some(church) = self.stands.get(n).copied() else {
            return out;
        };
        let (x, z) = church.axes();
        let need = Kind::Cemetery.need();
        let size = Vec2::new(
            self.rng.range(need.min.x, need.max.x * 0.8),
            self.rng.range(need.min.y, need.max.y * 0.8),
        );
        for (u, dir) in [(church.lot.size.x, 1.0f32), (0.0, -1.0)] {
            // (Its front on the street, where the church's square begins.)
            let corner = church.at(u, -back);
            let front = corner + x * dir * (size.x * 0.5 + 0.5);
            let g = stand(
                Kind::Cemetery,
                size,
                front,
                z,
                self.rng.next_u64(),
                District::Clerical,
                self.site.place,
            );
            if self.fits(&g, Region::In, ROW_FALL, false) {
                out.push(self.add_stand(g));
                if self.city() {
                    let ch = Kind::CharnelHouse.need().max;
                    let f = front + x * dir * (size.x * 0.5 + ch.x * 0.5 + 0.5);
                    let h = stand(
                        Kind::CharnelHouse,
                        ch,
                        f,
                        z,
                        self.rng.next_u64(),
                        District::Clerical,
                        self.site.place,
                    );
                    if self.fits(&h, Region::In, ROW_FALL, false) {
                        out.push(self.add_stand(h));
                    }
                }
                return out;
            }
        }
        out
    }

    /// A fountain, a cross or a well in each square, off the streets' lines.
    fn monuments(&mut self) {
        let mut bare: Vec<usize> = Vec::new();
        for n in 0..self.squares.len() {
            let Some(sq) = self.squares.get(n).cloned() else {
                continue;
            };
            // What it wants, and what it takes when that cannot stand there.
            let kinds: &[Kind] = match sq.what {
                Open::Market if self.city() => &[Kind::Fountain, Kind::Cross, Kind::Well],
                Open::Market => &[Kind::Cross, Kind::Well],
                Open::Gate => &[Kind::Well],
                Open::Crossing => &[Kind::Cross, Kind::Well],
                Open::Odd if self.rng.chance(0.5) => &[Kind::Well, Kind::Cross],
                Open::Odd => &[Kind::Cross, Kind::Well],
                _ => continue,
            };
            let c = sq.centre();
            bare.push(n);
            // (Where it has no room, the square opened wider where the
            // ground round it is free.)
            'scale: for scale in [1.0, 1.35, 1.7] {
                let poly: Vec<Vec2> = sq.poly.iter().map(|p| c + (*p - c) * scale).collect();
                if scale > 1.0 && !(self.open(&poly) && poly.iter().all(|p| self.dry(*p))) {
                    continue;
                }
                let sq = Square {
                    poly,
                    what: sq.what,
                };
                for &kind in kinds {
                    let size = kind.need().min;
                    let r = size.length() * 0.5;
                    // From the middle outwards, every way it can face.
                    for k in 0..60 {
                        let p = c + Vec2::from_angle(k as f32 * 2.4) * (k as f32).sqrt() * 1.6;
                        if !sq.contains(p) || self.on_start_line(p, r + 4.0) {
                            continue;
                        }
                        for face in [Vec2::Y, Vec2::X, -Vec2::Y, -Vec2::X] {
                            let t = stand(
                                kind,
                                size,
                                p - face * size.y * 0.5,
                                face,
                                self.rng.next_u64(),
                                District::Market,
                                self.site.place,
                            );
                            // (Its front on the square or a street.)
                            let before = p - face * (size.y * 0.5 + 1.0);
                            let open = sq.contains(before) || self.on_street(before, 0.0);
                            if open && self.fits(&t, Region::In, ROW_FALL, true) {
                                self.add_stand(t);
                                bare.pop();
                                if let Some(q) = self.squares.get_mut(n) {
                                    q.poly = sq.poly;
                                }
                                break 'scale;
                            }
                        }
                    }
                }
            }
        }
        // A square with no room for its piece is where streets cross, no
        // more (open ground still: it may join them).
        for n in bare {
            if let Some(q) = self.squares.get_mut(n) {
                q.what = Open::Crossroads;
            }
        }
    }

    /// Quays along the water side of each quayside street.
    fn quays(&mut self) {
        let need = Kind::Quay.need();
        for n in 0..self.streets.len() {
            let Some(s) = self.streets.get(n).cloned() else {
                continue;
            };
            if s.way != Way::Quayside {
                continue;
            }
            let len = s.length();
            let mut d = 2.0;
            while d < len - need.min.x {
                let (p, t) = s.at(d);
                let mut placed = false;
                for side in [1.0, -1.0] {
                    let o = Vec2::new(-t.y, t.x) * side;
                    let front = p + o * (s.half + 0.3);
                    // The water must be behind it, a quay's dry depth back.
                    let mut e = 0.0;
                    while e < 24.0 && self.dry(front + o * e) {
                        e += 0.5;
                    }
                    let deep = e + kinds::water::REACH;
                    if !(need.min.y..=need.max.y).contains(&deep) {
                        continue;
                    }
                    let w = self.rng.range(need.min.x, need.min.x + 8.0).min(len - d);
                    let (pm, tm) = s.at(d + w * 0.5);
                    let om = Vec2::new(-tm.y, tm.x) * side;
                    let (seed, place) = (self.rng.next_u64(), self.site.place);
                    // (Set back, it reaches the water as before.)
                    let at = |b: f32| {
                        stand(
                            Kind::Quay,
                            Vec2::new(w, deep - b),
                            pm + om * (s.half + 0.3 + b),
                            om,
                            seed,
                            District::Riverside,
                            place,
                        )
                    };
                    let fits = |g: &Self, q: &Stand| {
                        (q.lot.size.y >= need.min.y && g.quay_fits(q))
                            .then(|| lot_ground(g.land, q).3)
                    };
                    if let Some(q) = self.stepped(&at, fits) {
                        self.add_stepped(q);
                        d += w;
                        placed = true;
                        break;
                    }
                }
                if !placed {
                    d += 3.0;
                }
            }
        }
    }

    /// A quay's lot: off the streets and lots, its front dry, its back on the water.
    fn quay_fits(&self, q: &Stand) -> bool {
        if !q.corners().iter().all(|p| p.distance(self.c) <= self.r) {
            return false;
        }
        let b = q.bounds();
        if self.lot_bins.near(b).into_iter().any(|n| {
            self.stands
                .get(n as usize)
                .is_some_and(|o| o.meets(q, -0.02))
        }) {
            return false;
        }
        let pts = Grow::lot_points(q, 2.0);
        if pts.iter().any(|p| {
            self.on_street(*p, 0.2)
                || self.square_at(*p).is_some()
                || self.others.iter().any(|o| o.outside(*p) < 1.0)
        }) {
            return false;
        }
        let size = q.lot.size;
        let dry_front = (0..=4).all(|k| self.dry(q.at(size.x * k as f32 / 4.0, 0.5)));
        let wet_back = (0..=4).all(|k| !self.dry(q.at(size.x * k as f32 / 4.0, size.y - 0.5)));
        dry_front && wet_back
    }

    /// The district of the ground at `p`.
    fn district(&self, p: Vec2) -> District {
        let great = self
            .stands
            .iter()
            .any(|s| role(s.kind) == Role::Great && s.holds(p, 45.0));
        if great {
            return District::Clerical;
        }
        if !self.within(p, 0.0) {
            return District::Poor;
        }
        let d = p.distance(self.c);
        if d < self.market_r * 1.4 + 28.0 {
            return District::Market;
        }
        if self.land.sample(p, None).wet.edge < 45.0 {
            return District::Riverside;
        }
        let q = (p / 40.0).floor();
        let noise = seed::unit(seed::cell(self.site.seed, 0xd157, q.x as i32, q.y as i32));
        let above = self.height(p) - self.site.level_at(p);
        if d < self.ring_of(p) * 0.62 && above + (noise - 0.5) * 2.0 > 0.0 {
            District::Rich
        } else {
            District::Poor
        }
    }

    /// The kind a plot of `district` takes (`gate`: by a gate; `out`: in the suburbs).
    fn row_kind(&mut self, district: District, gate: bool, out: bool) -> Kind {
        use Kind as K;
        let mix: &[(Kind, f32)] = if out {
            &[
                (K::Cottage, 4.0),
                (K::House, 2.0),
                (K::Smithy, 1.0),
                (K::Stable, 1.0),
                (K::Barn, 1.0),
                (K::Inn, 0.6),
                (K::Tannery, 0.5),
                (K::Workshop, 1.0),
            ]
        } else {
            match district {
                District::Market => &[
                    (K::MerchantHouse, 3.0),
                    (K::Shop, 4.0),
                    (K::Inn, 0.6),
                    (K::Tavern, 1.0),
                    (K::Bakery, 1.0),
                    (K::TownHouse, 2.0),
                    (K::House, 1.0),
                ],
                District::Rich => &[
                    (K::TownHouse, 4.0),
                    (K::MerchantHouse, 3.0),
                    (K::House, 2.0),
                    (K::Shop, 1.0),
                ],
                District::Riverside => &[
                    (K::Mill, 0.8),
                    (K::Warehouse, 3.0),
                    (K::Workshop, 1.5),
                    (K::Tannery, 1.5),
                    (K::Granary, 1.0),
                    (K::House, 1.0),
                    (K::Tavern, 0.6),
                ],
                District::Clerical => &[
                    (K::TownHouse, 2.0),
                    (K::House, 2.0),
                    (K::Almshouse, 1.0),
                    (K::School, 0.4),
                    (K::Shop, 0.5),
                ],
                District::Poor if gate => &[
                    (K::Inn, 2.0),
                    (K::Stable, 1.5),
                    (K::Smithy, 1.5),
                    (K::House, 2.0),
                    (K::Workshop, 1.0),
                ],
                District::Poor => &[
                    (K::House, 3.0),
                    (K::Cottage, 3.0),
                    (K::Workshop, 2.0),
                    (K::Smithy, 0.6),
                    (K::Bakery, 0.6),
                    (K::Tavern, 0.6),
                    (K::Stable, 0.4),
                    (K::Almshouse, 0.2),
                    (K::TownHouse, 1.0),
                ],
            }
        };
        let weights: Vec<f32> = mix.iter().map(|m| m.1).collect();
        self.rng
            .weighted(&weights)
            .and_then(|i| mix.get(i))
            .map_or(Kind::House, |m| m.0)
    }

    /// (Step 8) Plots along every street front and square side that is left
    /// (in `region`: inside the wall, or the suburbs along the roads out).
    fn fill(&mut self, region: Region) {
        // Main streets first, then the rest as they grew; then the squares' sides.
        let mut order: Vec<usize> = (0..self.streets.len()).collect();
        order.sort_by_key(|&n| {
            self.streets.get(n).map_or(9, |s| match s.way {
                Way::Main => 0,
                Way::Quayside => 1,
                Way::Street => 2,
                Way::Lane => 3,
                Way::Wall => 4,
            })
        });
        if region == Region::Out {
            order.retain(|&n| self.streets.get(n).is_some_and(|s| s.way == Way::Main));
        }
        for n in order {
            let Some(s) = self.streets.get(n).cloned() else {
                continue;
            };
            let len = s.length();
            for side in [1.0f32, -1.0] {
                let mut d = 1.0;
                while d < len - 5.0 {
                    let (p, t) = s.at(d + 3.0);
                    let o = Vec2::new(-t.y, t.x) * side;
                    let front = p + o * (s.half + 0.3);
                    let took = self.plot(
                        front,
                        region,
                        |at| {
                            let (pm, tm) = s.at(d + at);
                            let om = Vec2::new(-tm.y, tm.x) * side;
                            (pm + om * (s.half + 0.3), om)
                        },
                        len - d,
                        s.core,
                        s.planned,
                    );
                    d += took.unwrap_or(2.0);
                }
            }
        }
        if region == Region::In {
            for (_, a, t, o, len) in self.square_sides() {
                let mut d = 0.5;
                while d < len - 5.0 {
                    let took = self.plot(
                        a + t * d,
                        region,
                        |at| (a + t * (d + at) + o * 0.3, o),
                        len - d,
                        true,
                        false,
                    );
                    d += took.unwrap_or(1.5);
                }
            }
        }
    }

    /// One plot from a street front: `place(w)` gives the middle of a front
    /// `w` wide starting here, and the way to the lot; `room` is how much
    /// front is left. The front it took, if it took one.
    fn plot(
        &mut self,
        at: Vec2,
        region: Region,
        place: impl Fn(f32) -> (Vec2, Vec2),
        room: f32,
        core: bool,
        planned: bool,
    ) -> Option<f32> {
        let district = self.district(at);
        let gate = self.gates.iter().any(|g| g.at.distance(at) < 60.0);
        let kind = self.row_kind(district, gate, region == Region::Out);
        let need = kind.need();
        if need.min.x > room {
            return None;
        }
        let span = need.max.x - need.min.x;
        let w = if planned {
            8.0f32.clamp(need.min.x, need.max.x)
        } else if core {
            need.min.x + span * self.rng.range(0.0, 0.35)
        } else if district == District::Rich {
            need.min.x + span * self.rng.range(0.3, 0.9)
        } else {
            need.min.x + span * self.rng.range(0.0, 0.6)
        }
        .min(room);
        let (front, out) = place(w * 0.5);
        let seed = self.rng.next_u64();
        let place = self.site.place;
        for deep in [need.max.y, (need.min.y + need.max.y) * 0.5, need.min.y] {
            // (Set back, it keeps its back where it can.)
            let at = |back: f32| {
                let mut t = stand(
                    kind,
                    Vec2::new(w, (deep - back).max(need.min.y)),
                    front + out * back,
                    out,
                    seed,
                    district,
                    place,
                );
                t.paved = region == Region::In;
                t
            };
            if let Some(t) = self.stepped(&at, |g, t| g.floor_if_fits(t, region, ROW_FALL, false)) {
                self.add_stepped(t);
                return Some(w);
            }
            #[cfg(test)]
            if self.fits(&at(0.0), region, ROW_FALL, false) {
                // (The front is passed by 2 m at a time.)
                self.unstepped += 2.0;
                return None;
            }
        }
        None
    }

    /// A lot made by `at(back)` set back from its street by `back`, as
    /// far as the run of the steps from its door needs where its floor
    /// stands over the street (they stand on its own ground: the 0.3 m
    /// before its front and what it is set back by, 0.2 m to spare), if
    /// it `fits` there.
    fn stepped(
        &self,
        at: &impl Fn(f32) -> Stand,
        floor_if_fits: impl Fn(&Self, &Stand) -> Option<f32>,
    ) -> Option<Stepped> {
        let (t, floor, back) = self.set_back(at, floor_if_fits)?;
        let steps = self.steps_of(&t, floor)?;
        Some((t, steps, back))
    }

    /// [`Self::stepped`]'s lot, before its steps are looked at, its floor and
    /// how far it is set back.
    fn set_back(
        &self,
        at: impl Fn(f32) -> Stand,
        floor_if_fits: impl Fn(&Self, &Stand) -> Option<f32>,
    ) -> Option<(Stand, f32, f32)> {
        let first = at(0.0);
        let mut floor = floor_if_fits(self, &first)?;
        let reach = self.reach(&first, floor);
        if reach <= 0.1 {
            return Some((first, floor, 0.0));
        }
        // Back half a tread at a time, to where its steps end before the
        // street, its floor taken as it was (looked for from as far back as
        // they reach now, nearer while they still end before it, further
        // while not); then again from its floor there, until they end
        // before the street from that.
        let half = TREAD * 0.5;
        let ends = |k: i32, floor: f32| {
            let b = k as f32 * half;
            self.reach(&at(b), floor) <= b + 0.1
        };
        // (Looked for as far back as its steps reach from where it stands
        // first, and a little more: a house's 4 m at the least.)
        let last = (((reach - 0.1) / half).ceil() as i32 + 1).max(24);
        let from = ((reach - 0.1) / half).ceil().clamp(1.0, (last - 1) as f32) as i32;
        for _ in 0..3 {
            let mut k = from;
            if ends(k, floor) {
                while k > 1 && ends(k - 1, floor) {
                    k -= 1;
                }
            } else {
                k = (k + 1..last).find(|&k| ends(k, floor))?;
            }
            let back = k as f32 * half;
            let t = at(back);
            let there = floor_if_fits(self, &t)?;
            if self.reach(&t, there) <= back + 0.1 {
                return Some((t, there, back));
            }
            floor = there;
        }
        None
    }

    /// How far before `t`'s front the steps to its doors reach, its floor's
    /// ground at `floor`: a row building's door may be anywhere along its
    /// front ([`steps_out`]); any other's doors are its own, built.
    fn reach(&self, t: &Stand, floor: f32) -> f32 {
        if kinds::front_door(t.kind) {
            return steps_out(self.land, t, floor);
        }
        self.own_steps(t, floor)
            .into_iter()
            .flatten()
            .map(|p| -p.y)
            .fold(0.0, f32::max)
    }

    /// The footprints of the landings and steps before `t`'s own doors, in
    /// its lot's frame, its floor's ground at `floor`.
    fn own_steps(&self, t: &Stand, floor: f32) -> Vec<[Vec2; 4]> {
        let level = floor + crate::country::OVER;
        let ground = |p: Vec2| self.height(t.at(p.x, p.y)) - level;
        self.doors_of(t)
            .iter()
            .flat_map(|d| crate::world::door_steps(d, t.lot.size, ground))
            .map(|step| step.0)
            .collect()
    }

    /// The doors of `t`'s lot, in its own frame (built once for each lot).
    fn doors_of(&self, t: &Stand) -> Rc<Vec<Door>> {
        let key = (
            t.kind,
            t.lot.seed,
            [t.lot.size.x.to_bits(), t.lot.size.y.to_bits()],
            t.lot.district,
        );
        if let Some(d) = self.doors.borrow().get(&key) {
            return Rc::clone(d);
        }
        let d = Rc::new(kinds::doors_off_lot(
            &kinds::build(t.kind, &t.lot),
            t.lot.size,
        ));
        self.doors.borrow_mut().insert(key, Rc::clone(&d));
        d
    }

    /// The landings and steps the world builds before the doors of `t`, its
    /// floor's ground at `floor`, where they keep off every street and every
    /// other lot: for a row building, the strip before its front as deep as
    /// they reach (its door may be anywhere along it); for any other, those
    /// of its own doors, built.
    fn steps_of(&self, t: &Stand, floor: f32) -> Option<Vec<[Vec2; 4]>> {
        let polys: Vec<[Vec2; 4]> = if kinds::front_door(t.kind) {
            let out = steps_out(self.land, t, floor);
            if out <= 0.0 {
                return Some(Vec::new());
            }
            let (x, _) = t.axes();
            let (a, b) = (
                t.at(0.0, 0.0) + x * 0.05,
                t.at(t.lot.size.x, 0.0) - x * 0.05,
            );
            vec![[a, b, b + t.facing * out, a + t.facing * out]]
        } else {
            self.own_steps(t, floor)
                .into_iter()
                .map(|base| {
                    // (A hair in from its edges: a step may touch a street.)
                    let c = base.iter().sum::<Vec2>() * 0.25;
                    base.map(|p| t.at(p.x, p.y) + (t.at(c.x, c.y) - t.at(p.x, p.y)) * 0.01)
                })
                .collect()
        };
        let clear = |p: &[Vec2; 4]| {
            let b = Rect {
                lo: p.iter().copied().fold(Vec2::MAX, Vec2::min),
                hi: p.iter().copied().fold(Vec2::MIN, Vec2::max),
            };
            !self.street_near(p, b, 0.0)
                && !self.lot_bins.near(b).into_iter().any(|n| {
                    self.stands
                        .get(n as usize)
                        .is_some_and(|o| polygons_meet(p, &o.corners()))
                })
        };
        polys.iter().all(clear).then_some(polys)
    }

    /// A lot with the landings and steps before its doors.
    fn add_stepped(&mut self, (t, steps, _back): Stepped) -> usize {
        for p in steps {
            if let Some(b) = Rect::of(p.iter().copied()) {
                self.step_bins.add(b, self.steps.len() as u32);
            }
            self.steps.push(p);
        }
        let n = self.add_stand(t);
        #[cfg(test)]
        if let Some(b) = self.backs.get_mut(n) {
            *b = _back;
        }
        n
    }

    fn finish(self) -> Town {
        let start = self.start.map(|(p, front)| {
            let d = front - p;
            (
                Vec3::new(p.x, self.land.height(p.x, p.y) + 0.05, p.y),
                // Facing the front (the shared convention: yaw 0 along -z).
                d.x.atan2(-d.y),
            )
        });
        let wall = self.wall;
        Town {
            site: self.site,
            market: self.c,
            streets: self.streets,
            squares: self.squares,
            stands: self.stands,
            wall,
            gates: self.gates,
            start,
            reach: self.reach,
            #[cfg(test)]
            backs: self.backs,
            #[cfg(test)]
            unstepped: self.unstepped,
        }
    }
}

/// The way through a gatehouse or a postern, from a metre before it to a
/// metre beyond: what no wall or tower may stand on (one may join its towers).
pub fn passage(g: &Stand) -> Stand {
    let (w, d) = (g.lot.size.x, g.lot.size.y);
    let (u0, u1) = if g.kind == Kind::Postern {
        (2.4, w - 2.4)
    } else {
        (5.2, w - 5.2)
    };
    let mut p = *g;
    p.corner = g.at(u0, -1.0);
    p.lot.size = Vec2::new(u1 - u0, d + 2.0);
    p
}

/// What a metre of the wall's line is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ring {
    Gate,
    Wet,
    Wall,
}

/// The point `s` metres round the closed line `ring` (`total` long).
fn along_ring(ring: &[Vec2], s: f32, total: f32) -> Vec2 {
    let mut left = s.rem_euclid(total.max(1.0));
    for w in ring.windows(2) {
        let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else {
            continue;
        };
        let len = a.distance(b);
        if left <= len {
            return a + (b - a) * (left / len.max(1e-3));
        }
        left -= len;
    }
    ring.first().copied().unwrap_or(Vec2::ZERO)
}

/// How far a lot's floor may stand over the ground before its front: a
/// house's steps keep to the street's edge, a landmark's reach a little
/// further, a church's go down onto its own square (a great church's onto
/// its parvis, however far). A friary's court stands terraced on its
/// slope as a great church does, its gate up steps from the road (they
/// are set back off it, as any lot's are): the fall under it is what
/// bounds it.
fn rise_most(kind: Kind, fall: f32) -> f32 {
    match role(kind) {
        _ if kind == Kind::Monastery => f32::INFINITY,
        Role::Great => f32::INFINITY,
        Role::Parish => 3.0,
        _ if fall <= ROW_FALL => 0.8,
        _ => 1.6,
    }
}

/// A lot, the landings and steps before its doors, and how far it is set
/// back from its street for them.
type Stepped = (Stand, Vec<[Vec2; 4]>, f32);

/// How far out of a lot's front the landing and steps the world builds
/// from a door in it reach ([`crate::world::door_steps`]), the highest
/// ground under it at `floor`: for a door whose way starts
/// [`kinds::DOOR_OUT`] before the front, anywhere along it (looked at
/// every quarter of a stair's width: a door's landing is as wide as its
/// stair, and the ground under one a little way along may be lower).
/// The doors stand a quarter stair apart, so a stair's sides fall on its
/// neighbours' middles, and each place's ground is found once.
pub(crate) fn steps_out(land: &Land, s: &Stand, floor: f32) -> f32 {
    let level = floor + crate::country::OVER;
    let w = s.lot.size.x;
    let half = (crate::world::STAIR * 0.5).min(w * 0.5);
    let apart = crate::world::STAIR * 0.25;
    let n = ((w - half * 2.0) / apart).floor() as usize;
    // (The last door at the far end, where the spacing leaves it short.)
    let xs = (0..=n)
        .map(|k| half + k as f32 * apart)
        .chain(std::iter::once(w - half));
    // The ground of each place looked at, by the millimetre.
    let known: RefCell<HashMap<(i32, i32), f32>> = RefCell::default();
    let ground = |p: Vec2| {
        let key = ((p.x * 1000.0).round() as i32, (p.y * 1000.0).round() as i32);
        if let Some(&h) = known.borrow().get(&key) {
            return h;
        }
        let at = s.at(p.x, p.y);
        let h = land.height(at.x, at.y) - level;
        known.borrow_mut().insert(key, h);
        h
    };
    xs.flat_map(|x| {
        let door = gothic::room::Door {
            outside: Vec3::new(x, 0.0, -kinds::DOOR_OUT),
            inside: Vec3::new(x, 0.0, 1.0),
        };
        crate::world::door_steps(&door, s.lot.size, ground)
    })
    .flat_map(|(base, _, _)| base)
    .map(|p| -p.y)
    .fold(0.0, f32::max)
}

/// How far the wall's line may stray from straight across a tower that
/// stands astride it: a person walking the line keeps inside the way
/// through it (as wide as the walk between the battlements), with a
/// step's move of room to spare (one tick's walk).
const TOWER_STRAY: f32 = kinds::works::WAY_HALF
    - crate::walk::BODY.radius as f32
    - crate::walk::BODY.walk as f32 * crate::walk::DT;

/// The most a wall's walk steps up or down from one stretch to the next.
const WALK_STEP: f32 = 0.45;

/// The levels of a run of the wall's stretches standing on `ground` (each
/// one's own level), each within [`WALK_STEP`] of the next and of the
/// gate's floor at an end that comes into one (`ends`): raised where the
/// ground falls faster than that, never let down into it but beside a
/// gate whose floor is lower.
fn walk_levels(ground: &[f32], ends: [Option<f32>; 2]) -> Vec<f32> {
    let n = ground.len();
    let s = WALK_STEP;
    let far = |k: usize, j: usize| k.abs_diff(j) as f32 * s;
    (0..n)
        .map(|k| {
            // (The end gates as stretches one past either end.)
            let (to0, to1) = ((k + 1) as f32 * s, (n - k) as f32 * s);
            let mut up = (0..n)
                .filter_map(|j| ground.get(j).map(|g| g - far(k, j)))
                .fold(f32::MIN, f32::max);
            let mut cap = f32::INFINITY;
            for (end, to) in ends.iter().zip([to0, to1]) {
                if let Some(e) = end {
                    up = up.max(e - to);
                    cap = cap.min(e + to);
                }
            }
            up.min(cap)
        })
        .collect()
}

/// The lot grown by `d` on every side (for its close).
fn grown(s: &Stand, d: f32) -> Stand {
    let (x, z) = s.axes();
    let mut g = *s;
    g.corner = s.corner - x * d - z * d;
    g.lot.size = s.lot.size + Vec2::splat(2.0 * d);
    g
}

/// The lot grown by `d`, as a polygon.
fn grown_poly(s: &Stand, d: f32) -> Vec<Vec2> {
    grown(s, d).corners().to_vec()
}

#[cfg(test)]
mod tests;
