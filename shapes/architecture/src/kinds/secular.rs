//! The town's own buildings: houses, shops, inns, halls, workshops,
//! stores, stables. One builder raises them all from a [`Spec`] (what the
//! walls are made of, how many storeys, how it meets the street, what
//! each room is for): walls with real doors and windows, a floor to every
//! storey, a stair from each to the next, a cellar under some, and in
//! every room the things that say what it is.
//!
//! A building fills its lot's width (its side walls are party walls), its
//! front wall on the street line.

use super::fittings::{self, Spot};
use super::roofing::{self, End, Part, Seat, THICK};
use super::{Built, District, Door, Kind, Lot, Room, RoomKind, rect, slabs};
use glam::{Vec2, Vec3};
use gothic::church::FLAME;
use gothic::stone::{Builder, Frame, lancet, mat};
use seed::Rng;

/// The ground storey's floor above the street.
pub const FLOOR: f32 = 0.15;
/// How far in from the front wall's inner face the way straight in from
/// the front door is kept clear of furniture: past where one stands just
/// inside (0.9 m), a good step further.
const ENTRY: f32 = 2.4;
/// A floor's thickness.
const SLAB: f32 = 0.22;
/// A stair's step, and its width.
const RISE: f32 = 0.2;
const RUN: f32 = 0.26;
const STAIR: f32 = 1.0;
/// A partition's thickness.
const PART: f32 = 0.2;
/// From a stair's head to the back wall: a hearth (0.6 m) or a breast
/// (0.5 m) on that wall leaves a walker (0.64 m across) room to pass.
const LANDING: f32 = 1.4;
/// The cellar's floor.
const CELLAR: f32 = -2.75;
/// How far the roof hangs over the street (with the jetties, under what a front may overhang).
const EAVES: f32 = 0.3;
/// The widest one gable spans: a wider front has several side by side.
const GABLE: f32 = 10.0;
/// The most a roof rises over its walls.
const RISE_MOST: f32 = 6.4;
/// A door lantern's glass: how far out from its middle.
const LANTERN_R: f32 = 0.12;
/// How high a door's head stands over its storey's floor.
const DOOR_HEAD: f32 = 2.1;
/// A timber frame's sill beam and wall plate: how deep each is.
const BEAM: f32 = 0.18;
/// A chimney's breast: half its length along the wall, and how far it stands out from it.
const BREAST: (f32, f32) = (0.42, 0.5);

/// A timber-framed building's upper storeys each stand out over the one
/// below: all the jetties and the eaves together stay under what a front
/// may overhang. (One storey: no jetty.)
pub fn jettied(s: &mut Spec, rng: &mut Rng) {
    if s.rooms.len() > 1 {
        s.jetty = rng.range(0.3, 0.45).min(1.1 / (s.rooms.len() - 1) as f32);
    }
}

/// What the walls are made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fabric {
    /// A timber frame filled with plaster, on a low stone sill.
    Timber,
    Stone,
    Brick,
}

/// How the ground storey meets the street.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Front {
    /// A door and windows.
    Door,
    /// A door, and openings with counters to sell over.
    Shop,
    /// A wide arch a cart goes through.
    Gate,
    /// Open arches all along.
    Arcade,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Roof {
    /// A gable to the street, the ridge running back.
    Gable,
    /// The ridge along the street.
    Eaves,
    /// Sloping on all four sides.
    Hip,
}

/// What a room is for: its name, its kind, and what stands in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Use {
    Hall,
    Kitchen,
    Chamber,
    Bedroom,
    Dormitory,
    Shop,
    Counting,
    Taproom,
    Store,
    Granary,
    Smithy,
    Bakery,
    Tannery,
    Weaving,
    Mill,
    Market,
    Ward,
    Chapel,
    School,
    Bath,
    Stable,
    Barn,
    Loft,
    Guild,
    Council,
    Guard,
    Ossuary,
    Refectory,
    Cellar,
}

impl Use {
    pub fn kind(self) -> RoomKind {
        match self {
            Use::Hall | Use::Guild | Use::Council | Use::Refectory | Use::Market => RoomKind::Hall,
            Use::Kitchen | Use::Bakery => RoomKind::Kitchen,
            Use::Chamber | Use::Bedroom | Use::Dormitory | Use::Counting | Use::Guard => {
                RoomKind::Chamber
            }
            Use::Shop => RoomKind::Shop,
            Use::Taproom => RoomKind::Taproom,
            Use::Store | Use::Granary | Use::Loft | Use::Barn => RoomKind::Store,
            Use::Smithy | Use::Tannery | Use::Weaving | Use::Mill => RoomKind::Workshop,
            Use::Ward | Use::School => RoomKind::Ward,
            Use::Chapel => RoomKind::Chapel,
            Use::Bath => RoomKind::Bath,
            Use::Stable => RoomKind::Stable,
            Use::Ossuary => RoomKind::Crypt,
            Use::Cellar => RoomKind::Cellar,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Use::Hall => "the hall",
            Use::Kitchen => "the kitchen",
            Use::Chamber => "a chamber",
            Use::Bedroom => "a bedroom",
            Use::Dormitory => "the dormitory",
            Use::Shop => "the shop",
            Use::Counting => "the counting room",
            Use::Taproom => "the taproom",
            Use::Store => "a store room",
            Use::Granary => "the granary floor",
            Use::Smithy => "the smithy",
            Use::Bakery => "the bakehouse",
            Use::Tannery => "the tanyard floor",
            Use::Weaving => "the weaving room",
            Use::Mill => "the mill floor",
            Use::Market => "the market hall",
            Use::Ward => "the ward",
            Use::Chapel => "the chapel",
            Use::School => "the schoolroom",
            Use::Bath => "the bath",
            Use::Stable => "the stable",
            Use::Barn => "the threshing floor",
            Use::Loft => "the loft",
            Use::Guild => "the guild's hall",
            Use::Council => "the council chamber",
            Use::Guard => "the guard room",
            Use::Ossuary => "the ossuary",
            Use::Refectory => "the refectory",
            Use::Cellar => "the cellar",
        }
    }
}

/// Everything that makes one building what it is.
#[derive(Clone, Debug)]
pub struct Spec {
    pub fabric: Fabric,
    /// The ground storey's height and an upper storey's.
    pub ground: f32,
    pub upper: f32,
    /// How far each upper storey stands out over the one below.
    pub jetty: f32,
    pub front: Front,
    pub roof: Roof,
    /// Each storey's front and back room, the ground storey first.
    pub rooms: Vec<(Use, Use)>,
    pub cellar: Option<Use>,
    /// Tall pointed windows (a hall, a chapel), else square ones.
    pub pointed: bool,
    /// Stained glass in its windows (a town's hall, a chapel), else clear
    /// leaded quarries.
    pub stained: bool,
    pub sign: bool,
    pub lantern: bool,
    /// A bell under a little roof on the ridge.
    pub bellcote: bool,
    /// Its bellcote a flèche: a spire over the bell, as tall as the ridge
    /// stands over the ground (a chapel's).
    pub spire: bool,
    /// A water wheel on the building's right side.
    pub wheel: bool,
    /// How far its walls and its ground floor go down below its floor's
    /// foot: into the ground, or not at all on a deck.
    pub footing: f32,
}

impl Spec {
    /// What tells two buildings of a kind apart at a glance.
    pub fn fingerprint(&self, lot: &Lot) -> String {
        format!(
            "{:?} {:?} {:?} {}st{}{}{} {}b",
            self.fabric,
            self.front,
            self.roof,
            self.rooms.len(),
            if self.cellar.is_some() { " cellar" } else { "" },
            if self.jetty > 0.0 { " jetty" } else { "" },
            if self.pointed { " pointed" } else { "" },
            bays(lot.size.x - if self.wheel { WHEEL } else { 0.0 }),
        )
    }
}

/// Room for a water wheel beside a mill.
const WHEEL: f32 = 2.4;

fn thick(f: Fabric) -> f32 {
    match f {
        Fabric::Timber => 0.32,
        Fabric::Stone => 0.55,
        Fabric::Brick => 0.45,
    }
}

fn bays(w: f32) -> usize {
    ((w / 2.3).floor() as usize).clamp(2, 9)
}

/// The fabric a district builds in, mostly.
fn fabric(lot: &Lot, rng: &mut Rng, weights: [f32; 3]) -> Fabric {
    let lean = match lot.district {
        District::Rich => [0.5, 2.0, 1.5],
        District::Poor => [2.0, 0.4, 0.5],
        District::Market => [1.2, 1.0, 1.0],
        District::Riverside => [0.9, 0.6, 2.0],
        District::Clerical => [0.5, 2.5, 0.8],
    };
    let w = [
        weights[0] * lean[0],
        weights[1] * lean[1],
        weights[2] * lean[2],
    ];
    match rng.weighted(&w) {
        Some(1) => Fabric::Stone,
        Some(2) => Fabric::Brick,
        _ => Fabric::Timber,
    }
}

/// Whether `kind` is one this module raises.
#[cfg(test)]
pub fn is(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::House
            | Kind::Cottage
            | Kind::MerchantHouse
            | Kind::Shop
            | Kind::Inn
            | Kind::Tavern
            | Kind::Guildhall
            | Kind::CouncilHouse
            | Kind::Warehouse
            | Kind::Granary
            | Kind::Smithy
            | Kind::Bakery
            | Kind::Tannery
            | Kind::Workshop
            | Kind::Mill
            | Kind::MarketHall
            | Kind::Hospital
            | Kind::Almshouse
            | Kind::School
            | Kind::Bathhouse
            | Kind::Stable
            | Kind::Barn
            | Kind::CharnelHouse
            | Kind::Dormitory
    )
}

/// `a` with probability `p`, else `c`.
fn either<T>(rng: &mut Rng, p: f32, a: T, c: T) -> T {
    if rng.chance(p) { a } else { c }
}

/// What a kind is on this lot.
pub fn spec(kind: Kind, lot: &Lot) -> Spec {
    let rng = &mut Rng::stream(lot.seed, 0x5ec, kind as u64);
    let rich = match lot.district {
        District::Rich => 1,
        District::Poor => -1,
        _ => 0,
    };
    let wide = lot.size.x >= 8.0;
    let roof = |rng: &mut Rng| {
        if lot.size.x < 9.5 && rng.chance(0.65) {
            Roof::Gable
        } else {
            either(rng, 0.25, Roof::Hip, Roof::Eaves)
        }
    };
    // A plain building, for the kinds to change.
    let mut s = Spec {
        fabric: Fabric::Timber,
        ground: rng.range(2.8, 3.2),
        upper: rng.range(2.6, 2.9),
        jetty: 0.0,
        front: Front::Door,
        roof: roof(rng),
        rooms: Vec::new(),
        cellar: None,
        pointed: false,
        stained: false,
        footing: 0.3,
        sign: false,
        lantern: rng.chance(0.3),
        bellcote: false,
        spire: false,
        wheel: false,
    };
    let ups = |rng: &mut Rng, lo: i32, hi: i32| {
        (lo + rng.below((hi - lo + 1) as usize) as i32 + rich).clamp(lo, hi + 1) as usize
    };
    match kind {
        Kind::Cottage => {
            s.fabric = fabric(lot, rng, [3.0, 1.0, 0.5]);
            s.ground = rng.range(2.5, 2.8);
            s.rooms = vec![(Use::Hall, Use::Kitchen)];
            s.rooms
                .extend(rng.chance(0.5).then_some((Use::Bedroom, Use::Loft)));
            s.lantern = false;
        }
        Kind::House => {
            s.fabric = fabric(lot, rng, [2.0, 1.0, 1.0]);
            s.rooms = vec![(Use::Hall, Use::Kitchen)];
            for k in 0..ups(rng, 1, 2) {
                s.rooms.push(if k == 0 {
                    (Use::Chamber, Use::Bedroom)
                } else {
                    (Use::Bedroom, Use::Loft)
                });
            }
            s.cellar = rng.chance(0.3).then_some(Use::Cellar);
        }
        Kind::MerchantHouse => {
            s.fabric = fabric(lot, rng, [0.6, 1.5, 1.5]);
            s.ground = rng.range(3.2, 3.6);
            s.upper = rng.range(2.8, 3.1);
            s.front = either(rng, 0.5, Front::Gate, Front::Shop);
            s.rooms = vec![(Use::Shop, Use::Store), (Use::Hall, Use::Counting)];
            for _ in 0..ups(rng, 1, 2) {
                s.rooms.push((Use::Chamber, Use::Bedroom));
            }
            s.cellar = Some(Use::Cellar);
            s.sign = rng.chance(0.6);
            s.lantern = true;
        }
        Kind::Shop => {
            s.fabric = fabric(lot, rng, [2.0, 0.8, 1.0]);
            s.front = Front::Shop;
            let trade = *rng
                .pick(&[Use::Store, Use::Weaving, Use::Kitchen, Use::Store])
                .unwrap_or(&Use::Store);
            s.rooms = vec![(Use::Shop, trade)];
            for _ in 0..ups(rng, 1, 2) {
                s.rooms.push((Use::Chamber, Use::Bedroom));
            }
            s.cellar = rng.chance(0.25).then_some(Use::Cellar);
            s.sign = true;
        }
        Kind::Inn => {
            s.fabric = fabric(lot, rng, [1.5, 1.0, 1.0]);
            s.ground = rng.range(3.0, 3.4);
            s.front = if wide && rng.chance(0.4) {
                Front::Gate
            } else {
                Front::Door
            };
            s.rooms = vec![(Use::Taproom, Use::Kitchen)];
            for k in 0..ups(rng, 1, 2) {
                s.rooms.push(if k == 0 {
                    (Use::Chamber, Use::Dormitory)
                } else {
                    (Use::Bedroom, Use::Bedroom)
                });
            }
            s.cellar = Some(Use::Cellar);
            s.sign = true;
            s.lantern = true;
        }
        Kind::Tavern => {
            s.fabric = fabric(lot, rng, [2.0, 1.0, 0.8]);
            s.rooms = vec![(Use::Taproom, Use::Store)];
            s.rooms
                .extend(rng.chance(0.6).then_some((Use::Bedroom, Use::Loft)));
            s.cellar = Some(Use::Cellar);
            s.sign = true;
            s.lantern = true;
        }
        Kind::Guildhall => {
            s.fabric = fabric(lot, rng, [0.3, 2.0, 1.5]);
            s.ground = rng.range(3.4, 3.9);
            s.upper = rng.range(3.6, 4.4);
            s.front = either(rng, 0.5, Front::Arcade, Front::Gate);
            s.rooms = vec![(Use::Market, Use::Store), (Use::Guild, Use::Counting)];
            s.rooms
                .extend(rng.chance(0.4).then_some((Use::Chamber, Use::Loft)));
            s.cellar = rng.chance(0.5).then_some(Use::Cellar);
            s.pointed = true;
            s.roof = either(rng, 0.5, Roof::Gable, Roof::Hip);
            s.lantern = true;
            s.sign = rng.chance(0.5);
        }
        Kind::CouncilHouse => {
            s.fabric = fabric(lot, rng, [0.1, 2.0, 1.5]);
            s.ground = rng.range(3.6, 4.0);
            s.upper = rng.range(3.8, 4.6);
            s.front = Front::Arcade;
            s.rooms = vec![(Use::Market, Use::Guard), (Use::Council, Use::Counting)];
            s.cellar = Some(Use::Cellar);
            s.pointed = true;
            s.roof = either(rng, 0.5, Roof::Hip, Roof::Eaves);
            s.bellcote = true;
            s.lantern = true;
        }
        Kind::Warehouse => {
            s.fabric = fabric(lot, rng, [1.0, 0.8, 2.0]);
            s.ground = rng.range(3.2, 3.6);
            s.front = Front::Gate;
            s.rooms = vec![(Use::Store, Use::Store)];
            for _ in 0..ups(rng, 1, 3) {
                s.rooms.push((Use::Store, Use::Store));
            }
            s.cellar = rng.chance(0.4).then_some(Use::Cellar);
            s.roof = either(rng, 0.7, Roof::Gable, Roof::Eaves);
            s.lantern = false;
        }
        Kind::Granary => {
            s.fabric = fabric(lot, rng, [1.5, 1.2, 1.0]);
            s.front = Front::Gate;
            s.ground = rng.range(3.2, 3.5);
            s.rooms = vec![(Use::Barn, Use::Granary)];
            for _ in 0..ups(rng, 1, 2) {
                s.rooms.push((Use::Granary, Use::Granary));
            }
            s.roof = either(rng, 0.5, Roof::Hip, Roof::Gable);
            s.lantern = false;
        }
        Kind::Smithy => {
            s.fabric = fabric(lot, rng, [1.0, 2.0, 1.2]);
            s.ground = rng.range(3.2, 3.5);
            s.front = Front::Gate;
            s.rooms = vec![(Use::Smithy, Use::Store)];
            s.rooms
                .extend(rng.chance(0.6).then_some((Use::Chamber, Use::Bedroom)));
            s.sign = rng.chance(0.5);
        }
        Kind::Bakery => {
            s.fabric = fabric(lot, rng, [1.5, 1.2, 1.2]);
            s.front = Front::Shop;
            s.rooms = vec![(Use::Shop, Use::Bakery)];
            for _ in 0..ups(rng, 0, 1) {
                s.rooms.push((Use::Chamber, Use::Granary));
            }
            s.sign = true;
        }
        Kind::Tannery => {
            s.fabric = fabric(lot, rng, [2.0, 0.8, 1.2]);
            s.ground = rng.range(3.2, 3.5);
            s.front = either(rng, 0.6, Front::Gate, Front::Door);
            s.rooms = vec![(Use::Tannery, Use::Tannery)];
            s.rooms
                .extend(rng.chance(0.7).then_some((Use::Loft, Use::Loft)));
            s.lantern = false;
        }
        Kind::Workshop => {
            s.fabric = fabric(lot, rng, [2.0, 1.0, 1.0]);
            s.front = either(rng, 0.5, Front::Shop, Front::Door);
            s.rooms = vec![(Use::Weaving, Use::Store)];
            for _ in 0..ups(rng, 0, 2) {
                s.rooms.push((Use::Weaving, Use::Bedroom));
            }
            s.sign = rng.chance(0.4);
        }
        Kind::Mill => {
            s.fabric = fabric(lot, rng, [1.2, 1.5, 1.0]);
            s.ground = rng.range(3.2, 3.6);
            s.rooms = vec![(Use::Mill, Use::Store)];
            for _ in 0..ups(rng, 1, 2) {
                s.rooms.push((Use::Granary, Use::Loft));
            }
            s.wheel = true;
            s.roof = either(rng, 0.5, Roof::Gable, Roof::Hip);
        }
        Kind::MarketHall => {
            s.fabric = fabric(lot, rng, [1.0, 1.5, 1.0]);
            s.ground = rng.range(3.6, 4.2);
            s.front = Front::Arcade;
            s.rooms = vec![(Use::Market, Use::Market)];
            if rng.chance(0.6) {
                s.upper = rng.range(3.0, 3.6);
                s.rooms.push((Use::Hall, Use::Store));
            }
            s.roof = either(rng, 0.5, Roof::Hip, Roof::Eaves);
            s.bellcote = rng.chance(0.4);
            s.lantern = true;
        }
        Kind::Hospital => {
            s.fabric = fabric(lot, rng, [0.4, 2.0, 1.2]);
            s.ground = rng.range(3.6, 4.4);
            s.rooms = vec![(Use::Ward, Use::Chapel)];
            s.rooms
                .extend(rng.chance(0.5).then_some((Use::Dormitory, Use::Store)));
            s.pointed = true;
            s.bellcote = rng.chance(0.6);
            s.lantern = true;
        }
        Kind::Almshouse => {
            s.fabric = fabric(lot, rng, [1.2, 1.5, 1.2]);
            s.ground = rng.range(2.6, 2.9);
            s.rooms = vec![(Use::Hall, Use::Kitchen), (Use::Dormitory, Use::Bedroom)];
            s.roof = Roof::Eaves;
            s.bellcote = rng.chance(0.3);
        }
        Kind::School => {
            s.fabric = fabric(lot, rng, [0.8, 1.8, 1.2]);
            s.ground = rng.range(3.2, 3.8);
            s.rooms = vec![(Use::School, Use::Chamber)];
            s.rooms
                .extend(rng.chance(0.5).then_some((Use::Dormitory, Use::Counting)));
            s.pointed = rng.chance(0.6);
            s.bellcote = true;
        }
        Kind::Bathhouse => {
            s.fabric = fabric(lot, rng, [0.6, 1.5, 1.5]);
            s.ground = rng.range(3.0, 3.4);
            s.rooms = vec![(Use::Bath, Use::Bath)];
            s.rooms
                .extend(rng.chance(0.4).then_some((Use::Chamber, Use::Store)));
            s.roof = either(rng, 0.5, Roof::Hip, Roof::Eaves);
            s.sign = rng.chance(0.5);
        }
        Kind::Stable => {
            s.fabric = fabric(lot, rng, [2.5, 0.8, 0.8]);
            s.ground = rng.range(3.0, 3.3);
            s.front = Front::Gate;
            s.rooms = vec![(Use::Stable, Use::Stable)];
            s.rooms
                .extend(rng.chance(0.7).then_some((Use::Loft, Use::Loft)));
            s.lantern = rng.chance(0.5);
        }
        Kind::Barn => {
            s.fabric = fabric(lot, rng, [3.0, 0.8, 0.5]);
            s.ground = rng.range(3.6, 4.4);
            s.front = Front::Gate;
            s.rooms = vec![(Use::Barn, Use::Barn)];
            s.rooms
                .extend(rng.chance(0.4).then_some((Use::Loft, Use::Loft)));
            s.roof = either(rng, 0.5, Roof::Hip, Roof::Gable);
            s.lantern = false;
        }
        Kind::CharnelHouse => {
            s.fabric = Fabric::Stone;
            s.ground = rng.range(3.4, 4.0);
            s.rooms = vec![(Use::Chapel, Use::Chapel)];
            s.cellar = Some(Use::Ossuary);
            s.pointed = true;
            s.roof = either(rng, 0.5, Roof::Gable, Roof::Hip);
            s.bellcote = rng.chance(0.5);
        }
        Kind::Dormitory => {
            s.fabric = either(rng, 0.8, Fabric::Stone, Fabric::Brick);
            s.ground = rng.range(3.4, 4.0);
            s.upper = rng.range(3.0, 3.6);
            s.front = either(rng, 0.4, Front::Arcade, Front::Door);
            s.rooms = vec![
                (Use::Refectory, Use::Kitchen),
                (Use::Dormitory, Use::Dormitory),
            ];
            s.cellar = rng.chance(0.5).then_some(Use::Cellar);
            s.pointed = true;
            s.roof = Roof::Eaves;
        }
        _ => {
            s.rooms = vec![(Use::Hall, Use::Store)];
        }
    }
    if s.fabric == Fabric::Timber && rng.chance(0.75) {
        jettied(&mut s, rng);
    }
    // A wide gate needs a high ground storey.
    if s.front == Front::Gate {
        s.ground = s.ground.max(3.2);
    }
    s
}

/// One storey's stair: along which side wall, and from where to where it climbs.
#[derive(Clone, Copy)]
pub(super) struct Flight {
    /// Its x range, and its well's (wider on the open side, so a head clears the floor above).
    pub x: (f32, f32),
    pub well: (f32, f32),
    /// Where its foot and its head are (it climbs towards the back).
    pub z: (f32, f32),
    pub steps: usize,
}

impl Flight {
    pub(super) fn hole(&self) -> (Vec2, Vec2) {
        (
            Vec2::new(self.well.0, self.z.0),
            Vec2::new(self.well.1, self.z.1),
        )
    }
}

/// A window pane in the opening `hole` of the wall `f`, facing `out` (±1 along the wall's z).
fn pane(b: &mut Builder, f: &Frame, hole: &[Vec2], depth: f32, out: f32, seed: u8, stained: bool) {
    let (lo, hi) = hole.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), &p| {
        (lo.min(p), hi.max(p))
    });
    let mut pts: Vec<Vec3> = hole.iter().map(|&p| f.at(p, depth)).collect();
    if out < 0.0 {
        pts.reverse();
    }
    let hw = (hi.x - lo.x) * 0.5;
    let local = f.moved((lo.x + hi.x) * 0.5, lo.y, 0.0);
    b.of_all([mat::GLASS, seed, 0, (hw * 20.0).min(255.0) as u8]);
    // Stained glass (white: the glass draws its own colours), or clear
    // leaded quarries, the light's width in units of 10 cm.
    b.tinted(if stained {
        [255; 3]
    } else {
        [255, (hw * 20.0).min(255.0) as u8, 0]
    });
    b.mapped(local, |b| b.face(&pts));
    b.tinted([255; 3]);
}

/// The colours a building wears: its walls', its timbers', its roof's.
struct Colours {
    wall: (u8, [u8; 3]),
    low: (u8, [u8; 3]),
    wood: [u8; 3],
    roof: (u8, [u8; 3]),
}

fn colours(spec: &Spec, rng: &mut Rng) -> Colours {
    let pick = |rng: &mut Rng, of: &[[u8; 3]]| rng.pick(of).copied().unwrap_or([200; 3]);
    let stone = pick(
        rng,
        &[
            [207, 194, 166],
            [201, 174, 134],
            [184, 178, 166],
            [214, 203, 180],
            [191, 165, 138],
        ],
    );
    let wall = match spec.fabric {
        Fabric::Timber => (
            mat::PLASTER,
            pick(
                rng,
                &[
                    [234, 224, 200],
                    [232, 216, 184],
                    [240, 232, 216],
                    [216, 200, 160],
                    [216, 176, 136],
                    [200, 208, 192],
                ],
            ),
        ),
        Fabric::Stone => (mat::STONE, stone),
        Fabric::Brick => (
            mat::BRICK,
            pick(
                rng,
                &[[160, 74, 50], [142, 62, 42], [176, 90, 58], [154, 80, 56]],
            ),
        ),
    };
    Colours {
        wall,
        low: if spec.fabric == Fabric::Timber {
            (mat::STONE, stone)
        } else {
            wall
        },
        wood: pick(
            rng,
            &[[58, 40, 24], [46, 32, 24], [74, 48, 32], [90, 58, 36]],
        ),
        roof: if rng.chance(0.6) {
            (
                mat::TILE,
                pick(rng, &[[160, 74, 42], [142, 66, 40], [176, 84, 50]]),
            )
        } else {
            (
                mat::ROOF,
                pick(rng, &[[78, 86, 92], [92, 96, 100], [70, 76, 84]]),
            )
        },
    }
}

/// Raises the building of `spec` on `lot`.
pub fn raise(lot: &Lot, spec: &Spec) -> Built {
    let rng = &mut Rng::stream(lot.seed, 0x5ec, 0xb111d);
    let mut b = Builder::default();
    let c = colours(spec, rng);
    let glass = rng.below(256) as u8;
    let t = thick(spec.fabric);
    let (x0, x1) = (0.0, lot.size.x - if spec.wheel { WHEEL } else { 0.0 });
    let d = lot.size.y;
    let w = x1 - x0;
    let storeys = spec.rooms.len().max(1);
    // Each storey's floor, and the walls' top.
    let mut y = vec![FLOOR];
    for k in 0..storeys {
        let h = if k == 0 { spec.ground } else { spec.upper };
        y.push(y.last().copied().unwrap_or(FLOOR) + h);
    }
    let level = |k: usize| y.get(k).copied().unwrap_or(FLOOR);
    let top = level(storeys);
    let front = |k: usize| -spec.jetty * k as f32;
    // The stairs: each storey's along the other side wall than the one
    // below, so a flight never stands in the well of the last.
    let flight = |k: usize, rise_to: f32, from: f32| -> Flight {
        let steps = ((rise_to - from) / RISE).ceil().max(1.0) as usize;
        // Behind its head a landing deep enough to step off it sideways
        // past a hearth or a chimney's breast on the back wall.
        let head = d - t - LANDING;
        let x = if k.is_multiple_of(2) {
            (x1 - t - STAIR, x1 - t)
        } else {
            (x0 + t, x0 + t + STAIR)
        };
        let well = if k.is_multiple_of(2) {
            (x.0 - 0.4, x.1)
        } else {
            (x.0, x.1 + 0.4)
        };
        Flight {
            x,
            well,
            z: (head - steps as f32 * RUN, head),
            steps,
        }
    };
    let flights: Vec<Flight> = (0..storeys - 1)
        .map(|k| flight(k, level(k + 1), level(k)))
        .collect();
    let down = spec.cellar.map(|_| flight(1, FLOOR, CELLAR));
    // The wall between the front room and the back: before the longest stair's foot.
    let foot = flights
        .iter()
        .chain(&down)
        .map(|f| f.z.0)
        .fold(d - t - 3.2, f32::min);
    let part = (foot - 1.3).min(d * 0.55);
    let two_rooms = part - t > 2.4;
    // Where the doors are: the front one, and each storey's between its rooms.
    let nb = bays(w);
    let bay = w / nb as f32;
    let door_bay = match spec.front {
        Front::Gate | Front::Arcade => nb / 2,
        _ => 1 + rng.below(nb.saturating_sub(2).max(1)),
    }
    .min(nb - 1);
    let gate_hw = ((w - 2.0 * t) / nb as f32 * 0.5 - 0.3).clamp(0.6, 1.5);
    // An arch as high as the storey lets it be.
    let gate = |mid: f32, y1: f32| {
        let apex = (FLOOR + 3.0).min(y1 - 0.25);
        // A hall's arches pointed, as its windows; else round.
        let rise = if spec.pointed { gate_hw * 1.4 } else { gate_hw };
        lancet(mid, gate_hw, FLOOR, apex - rise, rise, 6)
    };
    let door_x = x0 + (door_bay as f32 + 0.5) * bay;
    let inner_door = |k: usize| x0 + w * 0.5 + if k.is_multiple_of(2) { -0.3 } else { 0.3 };

    // --- The ground floor, with the cellar stair's well: from the walls'
    // inner faces (reaching into them, its edges would lie in their planes
    // under a threshold or by the well, and fight them for depth).
    let inside = (Vec2::new(x0 + t, t), Vec2::new(x1 - t, d - t));
    b.of(mat::FLOOR);
    let wells: Vec<(Vec2, Vec2)> = down.iter().map(Flight::hole).collect();
    slabs(&mut b, inside.0, inside.1, &wells, (-spec.footing, FLOOR));
    // --- Each storey.
    for k in 0..storeys {
        let (y0, y1) = (level(k), level(k + 1));
        let zf = front(k);
        // Walls stand from under their floor to under the next.
        let (w0, w1) = (
            if k == 0 { -spec.footing } else { y0 - SLAB },
            if k + 1 == storeys { y1 } else { y1 - SLAB },
        );
        let (kind, tint) = if k == 0 { c.low } else { c.wall };
        b.of(kind).tinted(tint);
        for (xa, xb) in [(x0, x0 + t), (x1 - t, x1)] {
            b.block(Vec3::new(xa, w0, zf), Vec3::new(xb, w1, d));
        }
        // The front and the back wall, a panel a bay.
        let walls = [
            (
                Frame::wall(Vec3::new(x0 + t, 0.0, zf), Vec3::new(x1 - t, 0.0, zf)),
                -1.0,
                true,
            ),
            (
                Frame::wall(Vec3::new(x0 + t, 0.0, d - t), Vec3::new(x1 - t, 0.0, d - t)),
                1.0,
                false,
            ),
        ];
        let span = w - 2.0 * t;
        for (f, out, is_front) in walls {
            // A timber frame's front stands on its sill beam and carries
            // its wall plate: both are the wall's full thickness, the
            // panels between them.
            let framed = spec.fabric == Fabric::Timber && k > 0 && is_front;
            let (foot, head) = if framed {
                (w0 + BEAM, w1 - BEAM)
            } else {
                (w0, w1)
            };
            for i in 0..nb {
                let (u0, u1) = (
                    i as f32 * span / nb as f32,
                    (i + 1) as f32 * span / nb as f32,
                );
                let mid = (u0 + u1) * 0.5;
                let room = (u1 - u0) * 0.5;
                let window = {
                    let hw = (room - 0.42).min(if spec.pointed { 0.6 } else { 0.5 });
                    let (sill, head) = (y0 + 1.0, (y0 + 2.05).min(y1 - SLAB - 0.35));
                    if hw < 0.24 || head - sill < 0.5 {
                        Vec::new()
                    } else if spec.pointed && y1 - y0 > 3.3 {
                        lancet(mid, hw, sill, y1 - SLAB - 0.5 - hw * 1.4, hw * 1.4, 5)
                    } else {
                        rect(mid, hw, sill, head)
                    }
                };
                let mut glazed = true;
                let hole = if !(is_front && k == 0) {
                    window
                } else if i == door_bay {
                    glazed = false;
                    match spec.front {
                        Front::Gate | Front::Arcade => gate(mid, w1),
                        _ => rect(mid, 0.55, FLOOR, y0 + DOOR_HEAD),
                    }
                } else {
                    match spec.front {
                        Front::Arcade => {
                            glazed = false;
                            gate(mid, w1)
                        }
                        Front::Shop => {
                            glazed = false;
                            rect(mid, (room - 0.3).min(0.9), y0 + 0.95, y0 + DOOR_HEAD)
                        }
                        _ => window,
                    }
                };
                b.of(kind).tinted(tint);
                b.panel(&f, Vec2::new(u0, foot), Vec2::new(u1, head), &hole, 0.0, t);
                if hole.is_empty() {
                    continue;
                }
                if glazed {
                    pane(
                        &mut b,
                        &f,
                        &hole,
                        t * 0.5,
                        out,
                        glass.wrapping_add((k * 16 + i) as u8),
                        spec.stained,
                    );
                } else if spec.front == Front::Shop && i != door_bay {
                    // The board the shop sells over, laid on the opening's
                    // sill (through it, its top would lie in the sill's
                    // plane and fight it for depth).
                    let hw = (room - 0.3).min(0.9);
                    b.of(mat::WOOD).tinted(c.wood);
                    b.block_in(
                        &f,
                        Vec3::new(mid - hw, y0 + 0.95, -0.3),
                        Vec3::new(mid + hw, y0 + 1.03, t + 0.25),
                    );
                }
            }
            // The frame's sill beam and wall plate, and its posts and
            // middle rail laid on the panels' street face.
            if framed {
                b.of(mat::WOOD).tinted(c.wood);
                b.block_in(&f, Vec3::new(0.0, w0, -0.04), Vec3::new(span, foot, t));
                b.block_in(&f, Vec3::new(0.0, head, -0.04), Vec3::new(span, w1, t));
                b.fine(|b| {
                    for i in 0..=nb {
                        let u = (i as f32 * span / nb as f32).clamp(0.08, span - 0.08);
                        b.block_in(
                            &f,
                            Vec3::new(u - 0.08, foot, -0.04),
                            Vec3::new(u + 0.08, head, 0.0),
                        );
                    }
                    b.block_in(
                        &f,
                        Vec3::new(0.0, y0 + 0.86, -0.04),
                        Vec3::new(span, y0 + 1.0, 0.0),
                    );
                });
            }
        }
        // Inside from here: the wall between the rooms, with its door (cut
        // down into the floor, its foot under the floor's top).
        b.inner(true);
        if two_rooms {
            let f = Frame::wall(Vec3::new(x0 + t, 0.0, part), Vec3::new(x1 - t, 0.0, part));
            let u = inner_door(k) - x0 - t;
            b.of(mat::PLASTER).tinted([226, 218, 200]);
            b.panel(
                &f,
                Vec2::new(0.0, y0 - 0.1),
                Vec2::new(span, w1),
                &rect(u, 0.55, y0 - 0.05, y0 + 2.05),
                0.0,
                PART,
            );
        }
        // The floor over this storey, with the stair's well.
        if k + 1 < storeys {
            let zn = front(k + 1);
            b.of(mat::WOOD).tinted(c.wood);
            let wells: Vec<(Vec2, Vec2)> = flights.get(k).map(Flight::hole).into_iter().collect();
            let lo = Vec2::new(inside.0.x, zn + t);
            slabs(&mut b, lo, inside.1, &wells, (y1 - SLAB, y1));
        }
        // The stair up.
        if let Some(fl) = flights.get(k) {
            b.of(mat::WOOD).tinted(c.wood);
            stair(&mut b, fl, y0, y1);
        }
        b.inner(false);
    }
    // --- The cellar under the back room.
    let cellar_front = if two_rooms { part } else { t };
    if let Some(fl) = &down {
        let low = c.low;
        b.of(low.0).tinted(low.1);
        let (cx0, cx1, cz0, cz1) = (x0 + t, x1 - t, cellar_front + PART, d - t);
        for (lo, hi) in [
            (Vec2::new(x0, cz0 - PART), Vec2::new(cx0, d)),
            (Vec2::new(cx1, cz0 - PART), Vec2::new(x1, d)),
            (Vec2::new(cx0, cz0 - PART), Vec2::new(cx1, cz0)),
            (Vec2::new(cx0, cz1), Vec2::new(cx1, d)),
        ] {
            b.block(
                Vec3::new(lo.x, CELLAR - 0.3, lo.y),
                Vec3::new(hi.x, -0.3, hi.y),
            );
        }
        b.of(mat::FLOOR).tinted([150, 140, 128]);
        b.block(
            Vec3::new(cx0, CELLAR - 0.3, cz0),
            Vec3::new(cx1, CELLAR, cz1),
        );
        b.of(mat::STONE).tinted(low.1);
        b.inner(true);
        stair(&mut b, fl, CELLAR, FLOOR);
        b.inner(false);
    }
    // --- The roof, and the bell on it.
    let zf = front(storeys - 1);
    let shape = roof_of(spec, (x0, x1), (zf, d), top, rng);
    shape.build(&mut b, c.roof, c.wall, (mat::WOOD, c.wood));
    let bell = spec
        .bellcote
        .then(|| shape.parts.get(shape.parts.len() / 2))
        .flatten()
        .map(|p| ((p.ridge.0 + p.ridge.1) * 0.5, top + p.rise + THICK - 0.5))
        .map(|(p, y)| Vec3::new(p.x, y, p.y));
    if let Some(p) = bell {
        bellcote(&mut b, p, &c, spec.spire);
    }
    let around = |f: &Flight, m: f32| {
        (
            Vec2::new(f.well.0 - m, f.z.0 - 1.1),
            Vec2::new(f.well.1 + m, d),
        )
    };
    // Where a chimney can rise from a fire in the spot `lo` to `hi` of
    // storey `k` (against the side wall `toward` says): its breast on
    // the ground. Clear of the stairs of every storey above, off the
    // bell's posts, and in one slope of the roof or square on its ridge:
    // a little along the wall from the spot's middle when that helps.
    let rises = |k: usize, a: Vec2, c: Vec2, margin: f32| {
        let stairs = (k + 1..storeys).all(|j| {
            flights
                .get(j)
                .into_iter()
                .chain(flights.get(j - 1))
                .all(|f| {
                    let (p, q) = around(f, margin);
                    !(a.x < q.x && c.x > p.x && a.y < q.y && c.y > p.y)
                })
        });
        let off_bell = bell.is_none_or(|p| {
            let at = Vec2::new(p.x, p.z);
            (at - at.clamp(a, c)).length() > 1.1
        });
        stairs && off_bell && shape.seat(a + 0.03, c - 0.03).is_some()
    };
    let flue = |k: usize, lo: Vec2, hi: Vec2, toward: f32| -> Option<(Vec2, Vec2)> {
        let (xa, xb) = if toward > 0.0 {
            (lo.x - 0.05, lo.x + BREAST.1)
        } else {
            (hi.x - BREAST.1, hi.x + 0.05)
        };
        let mid = (lo.y + hi.y) * 0.5;
        let ridges = shape.parts.iter().map(|p| p.ridge.0.y);
        ridges
            .chain(
                (0..=6)
                    .flat_map(|i| [i as f32 * 0.055, i as f32 * -0.055])
                    .map(|by| mid + by),
            )
            .filter(|z| (z - mid).abs() <= 0.3301)
            .map(|z| (Vec2::new(xa, z - BREAST.0), Vec2::new(xb, z + BREAST.0)))
            .find(|&(a, c)| rises(k, a, c, 0.25))
    };
    // --- What stands in the rooms, and the rooms themselves.
    b.inner(true);
    let mut built_rooms = Vec::new();
    let mut lights = 0;
    // The chimneys' breasts, on the ground: nothing stands in them on the storeys above their fires.
    let mut flues: Vec<(Vec2, Vec2)> = Vec::new();
    let chimney = if spec.fabric == Fabric::Stone {
        c.wall
    } else {
        (mat::BRICK, [150, 84, 60])
    };
    for k in 0..storeys {
        let (y0, y1) = (level(k), level(k + 1));
        let zf = front(k);
        let Some(&(use_front, use_back)) = spec.rooms.get(k) else {
            continue;
        };
        // Where nothing may stand: the stair and the way to its foot, the
        // well of the stair below and the landing behind it, the cellar's well.
        let mut keep: Vec<(Vec2, Vec2)> = Vec::new();
        keep.extend(flights.get(k).map(|f| around(f, 0.25)));
        if k > 0 {
            keep.extend(flights.get(k - 1).map(|f| around(f, 0.25)));
        } else {
            keep.extend(down.iter().map(|f| around(f, 0.25)));
        }
        // The same, close about the stairs: for a fire on the back wall, out of the way to them.
        let keep_tight: Vec<(Vec2, Vec2)> = flights
            .get(k)
            .into_iter()
            .chain(if k > 0 {
                flights.get(k - 1)
            } else {
                down.as_ref()
            })
            .map(|f| around(f, 0.05))
            .collect();
        let halves: Vec<(Use, f32, f32)> = if two_rooms {
            vec![(use_front, zf + t, part), (use_back, part + PART, d - t)]
        } else {
            vec![(use_front, zf + t, d - t)]
        };
        for (n, &(what, z0, z1)) in halves.iter().enumerate() {
            built_rooms.push(Room {
                kind: what.kind(),
                name: what.name(),
                lo: Vec3::new(x0 + t, y0, z0),
                hi: Vec3::new(x1 - t, y1 - SLAB, z1),
                way: Vec::new(),
            });
            // Bands along the side walls, in spots a fitting long.
            let mut spots = Vec::new();
            // Clear of the doors: the front door's bay, the inner door's reach.
            let lane = 0.95;
            // Nothing stands before the front door: the way straight in
            // from it stays clear this far into the room.
            let entry = zf + t + ENTRY;
            let front_room = n == 0 && k == 0;
            for (xa, xb, toward) in [(x0 + t, x0 + t + lane, 1.0), (x1 - t - lane, x1 - t, -1.0)] {
                let mut z = z0 + 0.25;
                while z + 1.5 <= z1 - 0.25 {
                    let (lo, hi) = (Vec2::new(xa, z), Vec2::new(xb, z + 1.5));
                    let hit = keep
                        .iter()
                        .chain(&flues)
                        .any(|(a, c)| lo.x < c.x && hi.x > a.x && lo.y < c.y && hi.y > a.y);
                    let at_door = front_room
                        && z < entry
                        && (door_x - (xa + xb) * 0.5).abs() < gate_hw.max(0.55) + lane * 0.5 + 0.45;
                    if !hit && !at_door {
                        spots.push(Spot {
                            lo,
                            hi,
                            floor: y0,
                            toward,
                            back: false,
                            flue: flue(k, lo, hi, toward),
                        });
                    }
                    z += 1.6;
                }
            }
            // A room for a fire whose side walls have the stairs along
            // them has its fire against the back wall, on a pier between
            // two windows, the nearest the middle that is clear.
            let span = w - 2.0 * t;
            if fittings::for_a_fire(what)
                && n + 1 == halves.len()
                && spots.iter().all(|s| s.flue.is_none())
            {
                let hw = (span / nb as f32 * 0.5 - 0.42).min(if spec.pointed { 0.6 } else { 0.5 });
                let half = (span / nb as f32 * 0.5 - hw - 0.03).min(0.75);
                let breast = BREAST.0.min(half - 0.1);
                let mut piers: Vec<f32> = (1..nb)
                    .map(|i| x0 + t + span * i as f32 / nb as f32)
                    .collect();
                piers.sort_by(|a, c| {
                    (a - (x0 + x1) * 0.5)
                        .abs()
                        .total_cmp(&(c - (x0 + x1) * 0.5).abs())
                });
                let clear = |a: Vec2, c: Vec2| {
                    !keep_tight
                        .iter()
                        .chain(&flues)
                        .any(|(p, q)| a.x < q.x && c.x > p.x && a.y < q.y && c.y > p.y)
                };
                let spot = piers.into_iter().find_map(|x| {
                    let (lo, hi) = (Vec2::new(x - half, z1 - 0.95), Vec2::new(x + half, z1));
                    let (a, c) = (
                        Vec2::new(x - breast, z1 - BREAST.1),
                        Vec2::new(x + breast, z1 + 0.05),
                    );
                    (clear(lo, hi) && rises(k, a, c, 0.05)).then_some(Spot {
                        lo,
                        hi,
                        floor: y0,
                        toward: 1.0,
                        back: true,
                        flue: Some((a, c)),
                    })
                });
                if let Some(spot) = spot {
                    spots.insert(0, spot);
                }
            }
            // A wide room has room in its middle too.
            let clear = (x1 - x0 - 2.0 * t) * 0.5 - lane - 0.6;
            let free = keep.is_empty() || (two_rooms && n == 0);
            let mid = (x0 + x1) * 0.5;
            let before_door = front_room && (door_x - mid).abs() < gate_hw.max(0.55) + 0.95;
            let from = if before_door { entry } else { z0 + 1.5 };
            let middle = (clear >= 0.9 && z1 - 1.5 - from > 1.6 && free).then(|| Spot {
                lo: Vec2::new(mid - 0.5, from),
                hi: Vec2::new(mid + 0.5, z1 - 1.5),
                floor: y0,
                toward: 1.0,
                back: false,
                flue: None,
            });
            b.tinted([255; 3]);
            let (lit, fires) =
                fittings::furnish(&mut b, what, &spots, middle, c.wood, rng, lights < 5);
            lights += lit;
            // Each fire's chimney breast: from over the fire, through every floor above, into the roof.
            for fire in &fires {
                let Some((lo, hi)) = fire.spot.flue else {
                    continue;
                };
                b.of(chimney.0).tinted(chimney.1);
                b.block(
                    Vec3::new(lo.x, y0 + fire.from, lo.y),
                    Vec3::new(hi.x, top + 0.12, hi.y),
                );
                flues.push((lo, hi));
            }
        }
    }
    if let Some(what) = spec.cellar {
        let (z0, z1) = (cellar_front + PART, d - t);
        built_rooms.push(Room {
            kind: what.kind(),
            name: what.name(),
            lo: Vec3::new(x0 + t, CELLAR, z0),
            hi: Vec3::new(x1 - t, -0.3, z1),
            way: Vec::new(),
        });
        // Along the wall the stair is not on (the cellar's stair is on the left).
        let mut spots = Vec::new();
        let mut z = z0 + 0.3;
        while z + 1.5 <= z1 - 0.3 {
            spots.push(Spot {
                lo: Vec2::new(x1 - t - 0.95, z),
                hi: Vec2::new(x1 - t, z + 1.5),
                floor: CELLAR,
                toward: -1.0,
                back: false,
                flue: None,
            });
            z += 1.6;
        }
        fittings::furnish(&mut b, what, &spots, None, c.wood, rng, lights < 6);
    }
    b.tinted([255; 3]);
    b.inner(false);
    // --- The chimneys' stacks, from the breasts up through the roof.
    let chimneys: Vec<Vec3> = flues
        .iter()
        .map(|&(lo, hi)| stack(&mut b, &shape, lo + 0.03, hi - 0.03, chimney))
        .collect();
    b.tinted([255; 3]);
    // --- Outside: a lantern by the door, a sign, a wheel.
    // The lantern hangs on the side of the door with room for it (the
    // right, else the left), a sign on the other side (with no lantern,
    // on the left).
    let beside = gate_hw.max(0.55) + 0.35;
    let lantern_right = spec.lantern && door_x + beside + LANTERN_R <= x1;
    let side = |right: bool| if right { 1.0 } else { -1.0 };
    if spec.lantern {
        let at = Vec3::new(door_x + side(lantern_right) * beside, level(0) + 2.3, 0.0);
        b.of(mat::IRON);
        b.fine(|b| {
            b.bar(&[at, at - Vec3::Z * 0.5], Vec3::Y, 0.05, 0.05, false);
            b.of(mat::GLOW);
            b.column(at - Vec3::Z * 0.5 - Vec3::Y * 0.4, LANTERN_R, 0.32, 4, 0.0);
        });
        b.light(at - Vec3::Z * 0.6 - Vec3::Y * 0.25, FLAME * 1.3, 13.0);
    }
    if spec.sign {
        // (Its bracket is fixed over the door's head and its lintel, under
        // whatever carries the floor above.)
        let at = Vec3::new(
            door_x - side(!spec.lantern || lantern_right) * (gate_hw.max(0.55) + 0.4),
            level(0) + DOOR_HEAD + 0.3,
            0.0,
        );
        let paint = rng
            .pick(&[
                [160, 58, 42],
                [42, 90, 138],
                [200, 160, 64],
                [58, 106, 58],
                [90, 58, 106],
            ])
            .copied()
            .unwrap_or([160, 58, 42]);
        b.fine(|b| {
            b.of(mat::IRON);
            b.bar(&[at, at - Vec3::Z * 1.1], Vec3::Y, 0.05, 0.05, false);
            b.of(mat::CLOTH).tinted(paint);
            b.block(
                at + Vec3::new(-0.03, -0.75, -1.0),
                at + Vec3::new(0.03, -0.08, -0.3),
            );
        });
        b.tinted([255; 3]);
    }
    if spec.wheel {
        wheel(&mut b, x1, d, c.wood);
    }
    let mut built = Built::from(b);
    built.chimneys = chimneys;
    built.rooms = built_rooms;
    built.doors = vec![Door {
        outside: Vec3::new(door_x, 0.0, -super::DOOR_OUT),
        inside: Vec3::new(door_x, FLOOR, t + 0.9),
    }];
    built.pits = down.iter().map(Flight::hole).collect();
    #[cfg(test)]
    {
        let ends = |f: &Flight, y0: f32, y1: f32| {
            let x = (f.x.0 + f.x.1) * 0.5;
            Door {
                outside: Vec3::new(x, y0, f.z.0),
                inside: Vec3::new(x, y1, f.z.1),
            }
        };
        built.stairs = flights
            .iter()
            .enumerate()
            .map(|(k, f)| ends(f, level(k), level(k + 1)))
            .chain(down.iter().map(|f| ends(f, CELLAR, FLOOR)))
            .collect();
    }
    built
}

/// A flight's steps from `y0` to `y1`, each a block down to the floor.
pub(super) fn stair(b: &mut Builder, f: &Flight, y0: f32, y1: f32) {
    let rise = (y1 - y0) / f.steps as f32;
    for i in 0..f.steps {
        let z = f.z.0 + i as f32 * RUN;
        b.block(
            Vec3::new(f.x.0, y0 - 0.02, z),
            Vec3::new(f.x.1, y0 + (i + 1) as f32 * rise, z + RUN),
        );
    }
}

/// The roof over the walls' top `y`, between `x` and `z` (front and back).
/// Only its front hangs over: the sides and the back are other lots'.
fn roof_of(spec: &Spec, x: (f32, f32), z: (f32, f32), y: f32, rng: &mut Rng) -> roofing::Roof {
    let (w, deep) = (x.1 - x.0, z.1 - z.0);
    let (lo, hi) = (Vec2::new(x.0, z.0), Vec2::new(x.1, z.1));
    let over = [0.0, 0.0, EAVES, 0.0];
    let parts = match spec.roof {
        Roof::Gable => {
            // A wide front has several gables side by side, valleys between them.
            let n = (w / GABLE).ceil().max(1.0) as usize;
            let span = w / n as f32;
            let rise = (span * 0.5 * rng.range(0.95, 1.25)).min(RISE_MOST);
            // Now and then a gable's point is hipped back.
            let front = if n == 1 && !spec.bellcote && rng.chance(0.25) {
                End::Hip(0.4)
            } else {
                End::Gable
            };
            (0..n)
                .map(|i| {
                    let a = x.0 + span * i as f32;
                    let c = if i + 1 == n { x.1 } else { a + span };
                    Part::new(
                        Vec2::new(a, z.0),
                        Vec2::new(c, z.1),
                        false,
                        rise,
                        [front, End::Gable],
                    )
                    .over(over)
                })
                .collect()
        }
        Roof::Eaves => {
            let rise = (deep * 0.5 * rng.range(0.8, 1.0)).min(RISE_MOST);
            vec![Part::new(lo, hi, true, rise, [End::Gable; 2]).over(over)]
        }
        Roof::Hip => {
            let rise = (w.min(deep) * 0.5 * rng.range(0.9, 1.15)).min(RISE_MOST);
            vec![Part::new(lo, hi, w >= deep, rise, [End::Hip(1.0); 2]).over(over)]
        }
    };
    roofing::Roof { plate: y, parts }
}

/// A chimney's stack over the ground from `lo` to `hi`: from inside the
/// roof up through it, a lead flashing where it comes out, a cap and a
/// pot. It tops the roof it stands in, and the ridge when it is near it.
/// Returns the middle of its pot's mouth, where its smoke comes out.
fn stack(b: &mut Builder, roof: &roofing::Roof, lo: Vec2, hi: Vec2, of: (u8, [u8; 3])) -> Vec3 {
    let ring = |m: f32| {
        [
            lo - m,
            Vec2::new(hi.x + m, lo.y - m),
            hi + m,
            Vec2::new(lo.x - m, hi.y + m),
        ]
    };
    let at = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    // Its middle too: square on a ridge, the corners are lower than the ridge.
    let own = ring(0.1)
        .map(|p| roof.top(p))
        .into_iter()
        .fold(roof.top((lo + hi) * 0.5), f32::max);
    let by_ridge = roof.by_ridge(lo, hi, 1.75);
    let top = (own + 0.9).max(if by_ridge { roof.ridge() + 0.45 } else { own });
    b.of(of.0).tinted(of.1);
    b.block(at(lo, roof.plate + 0.04), at(hi, top - 0.2));
    // The flashing: along the slope it stands in, or level across a ridge.
    b.of(mat::ROOF).tinted([120, 124, 130]);
    let round = ring(0.07);
    if roof.seat(lo, hi) == Some(Seat::Slope) {
        b.taper(
            &round.map(|p| at(p, roof.top(p) - THICK - 0.1)),
            &round.map(|p| at(p, roof.top(p) + 0.07)),
        );
    } else {
        let heights = round.map(|p| roof.top(p));
        let low = heights.into_iter().fold(f32::MAX, f32::min);
        let high = heights
            .into_iter()
            .fold(roof.top((lo + hi) * 0.5), f32::max);
        b.block(at(lo - 0.07, low - THICK - 0.1), at(hi + 0.07, high + 0.07));
    }
    b.of(mat::STONE).tinted([176, 168, 152]);
    b.block(at(lo - 0.06, top - 0.22), at(hi + 0.06, top - 0.12));
    b.of(mat::BRICK).tinted([70, 52, 44]);
    b.block(at(lo + 0.1, top - 0.14), at(hi - 0.1, top));
    at((lo + hi) * 0.5, top) + b.origin
}

/// A bell under its own little roof, its posts' feet at `p` in the ridge.
fn bellcote(b: &mut Builder, p: Vec3, c: &Colours, spire: bool) {
    b.of(mat::WOOD).tinted(c.wood);
    for (dx, dz) in [(-0.4, -0.4), (0.4, -0.4), (0.4, 0.4), (-0.4, 0.4)] {
        b.block(
            p + Vec3::new(dx - 0.07, 0.0, dz - 0.07),
            p + Vec3::new(dx + 0.07, 1.9, dz + 0.07),
        );
    }
    b.of(c.roof.0).tinted(c.roof.1);
    // A little roof over the bell; a flèche's spire as tall as the ridge
    // stands over the ground.
    let cap = if spire { p.y.max(1.2) } else { 1.2 };
    b.cone(
        &gothic::stone::ring(p + Vec3::Y * 1.9, 0.85, 4, std::f32::consts::FRAC_PI_4),
        p + Vec3::Y * (1.9 + cap),
    );
    b.of(mat::IRON).tinted([120, 100, 60]);
    b.taper(
        &gothic::stone::ring(p + Vec3::Y * 1.05, 0.3, 6, 0.0),
        &gothic::stone::ring(p + Vec3::Y * 1.6, 0.12, 6, 0.0),
    );
    b.block(
        p + Vec3::new(-0.04, 1.6, -0.04),
        p + Vec3::new(0.04, 1.92, 0.04),
    );
    b.tinted([255; 3]);
}

/// A water wheel beside the wall at `x`, over its race.
fn wheel(b: &mut Builder, x: f32, d: f32, wood: [u8; 3]) {
    let mid = Vec3::new(x + 0.25, 1.5, d * 0.5);
    let ring = |r: f32, px: f32| -> Vec<Vec3> {
        (0..12)
            .map(|i| {
                let a = i as f32 / 12.0 * std::f32::consts::TAU;
                Vec3::new(px, mid.y + a.sin() * r, mid.z + a.cos() * r)
            })
            .collect()
    };
    b.of(mat::WATER).tinted([60, 90, 110]);
    b.block(
        Vec3::new(x + 0.1, -0.3, 0.4),
        Vec3::new(x + WHEEL - 0.3, 0.06, d - 0.4),
    );
    b.of(mat::WOOD).tinted(wood);
    b.prism(&ring(1.75, mid.x + 0.2), Vec3::X * 0.9);
    b.prism(&ring(0.22, x - 0.1), Vec3::X * 1.9);
    // The far bearing's post.
    b.block(
        Vec3::new(x + 1.55, -0.3, mid.z - 0.2),
        Vec3::new(x + 1.85, mid.y + 0.25, mid.z + 0.2),
    );
    b.tinted([255; 3]);
}
