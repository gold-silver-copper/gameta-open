//! Every kind of building the town can hold. The world asks for a
//! [`Kind`] on a [`Lot`] and is given what stands there ([`Built`]), in
//! the lot's own frame; it turns and moves that into place and never
//! looks inside.
//!
//! A lot: the building's front is on the line z = 0 from x = 0 to
//! x = `size.x`, facing -z (the street); the ground is y = 0; the lot
//! runs back to z = `size.y`. Everything built stays inside the lot
//! (eaves, steps and lamps may overhang the front by up to 1.5 m).

// The world does not ask for every kind yet (the town still builds its
// churches itself); the tests do. Goes when the world builds through here alone.
#![allow(dead_code)]

mod church;
mod cloister;
mod compose;
mod farm;
mod fittings;
#[cfg(test)]
mod great;
mod keep;
mod mills;
mod old;
mod roofing;
#[cfg(test)]
mod roofs;
mod ruin;
pub mod secular;

pub mod water;
mod wayside;
pub mod works;

use crate::sets::cathedra::geom::{Builder, Layer, Light, Mesh};
use glam::{Vec2, Vec3};
use std::ops::Range;

/// Every kind of building: [`Kind::ALL`] lists those the town holds,
/// [`Kind::COUNTRY`] those that stand in the country.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A city's cathedral, in Cologne's league: one of the twelve designs of
    /// great church (west towers, nave and aisles, transept, choir, east end).
    Cathedral,
    /// A minster or an abbey church: a great church of the same designs,
    /// clearly smaller than a cathedral.
    Minster,
    /// The same church at about half the size.
    ParishChurch,
    /// Four covered walks round a garth.
    Cloister,
    /// A town house: a hall and a kitchen, chambers over them.
    House,
    /// A gate tower in the town wall (its front is the town's side).
    Gatehouse,
    /// A small gate through the wall itself, for a lane (a water gate to
    /// the quays): an arch, its door-wide way on the lane's level.
    Postern,
    /// A stretch of the town wall, as long as its lot is wide.
    Wall,
    /// A round tower of the town wall.
    WallTower,
    /// A cross on steps, for a square.
    Cross,
    /// A rotunda, or an aisleless chapel in a graveyard, with a crypt.
    Chapel,
    /// Cloister walks, monastic ranges, a chapter house, maybe a tower.
    Monastery,
    /// A palace round a courtyard.
    Palace,
    /// A curtain wall with drum towers, a gatehouse, a keep, a great hall.
    Castle,
    /// A square with a bell tower, a town hall, guild houses, a fountain and stalls.
    Piazza,
    /// Houses round a courtyard garden.
    TownBlock,
    /// A formal garden with a fountain and a little temple.
    Garden,
    /// A square bell tower with a stair to its belfry.
    BellTower,
    /// An arcaded market hall under a council hall.
    TownHall,
    /// A town house of its era in timber, stone or brick, as the gothic
    /// grammar fronts it (some can be walked through to the yard).
    TownHouse,
    /// A low small house: one room deep, a loft at most.
    Cottage,
    /// A merchant's house: a shop or a cart gate, a hall and counting room above, a cellar.
    MerchantHouse,
    /// A shop: counters to the street, the trade behind, living above.
    Shop,
    /// An inn: a taproom and kitchen, beds above, a cellar of barrels.
    Inn,
    /// A tavern: a taproom over its cellar.
    Tavern,
    /// A guild's hall over a market floor.
    Guildhall,
    /// The council's house: an arcade for the market, the council chamber above, a bell.
    CouncilHouse,
    /// A warehouse: floors of goods behind a cart gate.
    Warehouse,
    /// A granary over a threshing floor.
    Granary,
    /// A smithy: a forge and an anvil behind an open arch.
    Smithy,
    /// A bakery: an oven behind a shop.
    Bakery,
    /// A tannery: vats and drying racks.
    Tannery,
    /// A weaver's or another craft's workshop.
    Workshop,
    /// A water mill: stones on the floor, a wheel on its side.
    Mill,
    /// A covered market: open arches all along.
    MarketHall,
    /// A hospital: a ward of beds that ends in a chapel.
    Hospital,
    /// An almshouse: a common hall, beds above.
    Almshouse,
    /// A school: a schoolroom, the master's chamber.
    School,
    /// A bathhouse: tubs and a stove.
    Bathhouse,
    /// A stable: stalls below, hay above.
    Stable,
    /// A barn.
    Barn,
    /// A charnel house: a chapel over an ossuary.
    CharnelHouse,
    /// A monastery's range: the refectory and kitchen, the dormitory above.
    Dormitory,
    /// A well.
    Well,
    /// A fountain, for a square.
    Fountain,
    /// A walled graveyard.
    Cemetery,
    // The countryside's.
    /// A farmstead: the farmhouse, a barn and a byre round a yard.
    Farmhouse,
    /// A post mill or a tower mill, its sails to the front, climbed to its top.
    Windmill,
    /// A water mill with its wheel in a leat; the stream runs along the lot's front.
    Watermill,
    /// A plain arched stone bridge. Its road runs along x, from the lot's
    /// left side to its right, across the water.
    Bridge,
    /// A bridge with a row of houses either side of its road.
    HouseBridge,
    /// A bridge with a gate tower over its road.
    FortifiedBridge,
    /// Stepping stones across a ford, along x as a bridge's road.
    Ford,
    /// A wayside shrine.
    Shrine,
    /// Gallows on a mound.
    Gallows,
    /// A hermit's cell and chapel.
    Hermitage,
    /// A quarry: a cut face with ledges, a crane, a hut.
    Quarry,
    /// An abbey church fallen into ruin, its vaults and roof down.
    RuinedAbbey,
    /// A row of houses burnt out.
    BurntRow,
    /// A quay with a crane; the water is at the lot's back.
    Quay,
    /// A small castle: a keep and a bailey inside a curtain wall.
    Keep,
}

/// Which part of the town a lot is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum District {
    Rich,
    #[default]
    Poor,
    Market,
    Riverside,
    Clerical,
}

impl District {
    pub const ALL: &[District] = &[
        District::Rich,
        District::Poor,
        District::Market,
        District::Riverside,
        District::Clerical,
    ];
}

/// How much ground a kind wants: the smallest and the largest lot it is
/// built on, in metres (x along the street, y deep). A larger lot is
/// allowed; the building then stands at its front, in the middle.
#[derive(Clone, Copy, Debug)]
pub struct Need {
    pub min: Vec2,
    pub max: Vec2,
    /// It stands free: it has ways in on other sides than its front, so
    /// it wants a street or open ground all round its lot.
    pub around: bool,
}

impl Kind {
    pub const ALL: &[Kind] = &[
        Kind::Cathedral,
        Kind::Minster,
        Kind::ParishChurch,
        Kind::Chapel,
        Kind::Monastery,
        Kind::BellTower,
        Kind::Palace,
        Kind::Castle,
        Kind::Piazza,
        Kind::TownBlock,
        Kind::Garden,
        Kind::TownHall,
        Kind::TownHouse,
        Kind::Cloister,
        Kind::House,
        Kind::Gatehouse,
        Kind::Postern,
        Kind::Wall,
        Kind::WallTower,
        Kind::Cross,
        Kind::Cottage,
        Kind::MerchantHouse,
        Kind::Shop,
        Kind::Inn,
        Kind::Tavern,
        Kind::Guildhall,
        Kind::CouncilHouse,
        Kind::Warehouse,
        Kind::Granary,
        Kind::Smithy,
        Kind::Bakery,
        Kind::Tannery,
        Kind::Workshop,
        Kind::Mill,
        Kind::MarketHall,
        Kind::Hospital,
        Kind::Almshouse,
        Kind::School,
        Kind::Bathhouse,
        Kind::Stable,
        Kind::Barn,
        Kind::CharnelHouse,
        Kind::Dormitory,
        Kind::Well,
        Kind::Fountain,
        Kind::Cemetery,
    ];

    /// The kinds that stand in the country (the town does not put them in its streets).
    pub const COUNTRY: &[Kind] = &[
        Kind::Farmhouse,
        Kind::Windmill,
        Kind::Watermill,
        Kind::Bridge,
        Kind::HouseBridge,
        Kind::FortifiedBridge,
        Kind::Ford,
        Kind::Shrine,
        Kind::Gallows,
        Kind::Hermitage,
        Kind::Quarry,
        Kind::RuinedAbbey,
        Kind::BurntRow,
        Kind::Quay,
        Kind::Keep,
    ];

    /// The kinds the `gothic` grammar derives (the old game's buildings,
    /// through `kinds/old.rs`). All of them are whole and in [`Kind::ALL`].
    pub const GOTHIC: &[Kind] = &[
        Kind::Chapel,
        Kind::Monastery,
        Kind::Palace,
        Kind::Castle,
        Kind::Piazza,
        Kind::TownBlock,
        Kind::Garden,
        Kind::BellTower,
        Kind::TownHall,
        Kind::TownHouse,
    ];

    pub fn need(self) -> Need {
        let (min, max) = match self {
            Kind::Farmhouse | Kind::Hermitage | Kind::BurntRow => return farm::need(self),
            Kind::RuinedAbbey => return ruin::need(self),
            Kind::Windmill | Kind::Watermill => return mills::need(self),
            Kind::Bridge | Kind::HouseBridge | Kind::FortifiedBridge | Kind::Ford | Kind::Quay => {
                return water::need(self);
            }
            Kind::Shrine | Kind::Gallows | Kind::Quarry => return wayside::need(self),
            Kind::Keep => return keep::need(self),
            Kind::Cathedral => (church::CATHEDRAL, church::CATHEDRAL),
            Kind::Minster => (church::MINSTER, church::MINSTER),
            Kind::ParishChurch => (church::PARISH, church::PARISH),
            Kind::Cloister => (Vec2::splat(22.0), Vec2::splat(32.0)),
            Kind::House | Kind::Shop | Kind::Workshop | Kind::Bakery | Kind::Tavern => {
                (Vec2::new(6.0, 9.0), Vec2::new(16.0, 12.5))
            }
            Kind::Cottage => (Vec2::new(6.0, 9.0), Vec2::new(9.0, 10.5)),
            Kind::MerchantHouse | Kind::Inn => (Vec2::new(7.5, 10.5), Vec2::new(16.0, 14.0)),
            Kind::Guildhall | Kind::CouncilHouse | Kind::Hospital | Kind::Dormitory => {
                (Vec2::new(10.0, 11.5), Vec2::new(22.0, 16.0))
            }
            Kind::Warehouse | Kind::Granary | Kind::Barn | Kind::MarketHall => {
                (Vec2::new(8.0, 11.0), Vec2::new(20.0, 16.0))
            }
            Kind::Smithy | Kind::Tannery | Kind::Stable | Kind::Bathhouse | Kind::School => {
                (Vec2::new(7.0, 10.0), Vec2::new(14.0, 13.0))
            }
            Kind::Almshouse => (Vec2::new(8.0, 9.5), Vec2::new(18.0, 12.0)),
            Kind::Mill => (Vec2::new(9.5, 10.5), Vec2::new(15.0, 13.0)),
            Kind::CharnelHouse => (Vec2::new(6.5, 10.5), Vec2::new(10.0, 13.0)),
            Kind::Well => (Vec2::splat(4.0), Vec2::splat(6.0)),
            Kind::Fountain => (Vec2::splat(6.5), Vec2::splat(10.0)),
            Kind::Cemetery => (Vec2::new(14.0, 14.0), Vec2::new(32.0, 30.0)),
            Kind::Gatehouse => (works::GATE, works::GATE),
            Kind::Postern => (works::POSTERN, works::POSTERN),
            Kind::Wall => (
                Vec2::new(3.0, works::WALL_THICK),
                Vec2::new(400.0, works::WALL_THICK),
            ),
            Kind::WallTower => (Vec2::splat(works::TOWER), Vec2::splat(works::TOWER)),
            Kind::Cross => (Vec2::splat(works::CROSS), Vec2::splat(works::CROSS)),
            Kind::Chapel
            | Kind::Monastery
            | Kind::Palace
            | Kind::Castle
            | Kind::Piazza
            | Kind::TownBlock
            | Kind::Garden => (old::PLOT, old::PLOT),
            Kind::BellTower => (Vec2::splat(9.0), Vec2::splat(11.0)),
            Kind::TownHall => (Vec2::new(24.0, 14.0), Vec2::new(40.0, 17.0)),
            Kind::TownHouse => (Vec2::new(6.4, 11.6), Vec2::new(10.6, 14.6)),
        };
        let around = matches!(
            self,
            Kind::Chapel
                | Kind::Monastery
                | Kind::Palace
                | Kind::Castle
                | Kind::Piazza
                | Kind::TownBlock
                | Kind::Garden
                | Kind::Cathedral
                | Kind::Minster
                | Kind::ParishChurch
        );
        Need { min, max, around }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Cathedral => "cathedral",
            Kind::Minster => "minster",
            Kind::ParishChurch => "parish church",
            Kind::Cloister => "cloister",
            Kind::House => "house",
            Kind::Gatehouse => "gatehouse",
            Kind::Postern => "postern",
            Kind::Wall => "town wall",
            Kind::WallTower => "wall tower",
            Kind::Cross => "cross",
            Kind::Chapel => "chapel",
            Kind::Monastery => "monastery",
            Kind::Palace => "palace",
            Kind::Castle => "castle",
            Kind::Piazza => "piazza",
            Kind::TownBlock => "town block",
            Kind::Garden => "garden",
            Kind::BellTower => "bell tower",
            Kind::TownHall => "town hall",
            Kind::TownHouse => "town house",
            Kind::Cottage => "cottage",
            Kind::MerchantHouse => "merchant's house",
            Kind::Shop => "shop",
            Kind::Inn => "inn",
            Kind::Tavern => "tavern",
            Kind::Guildhall => "guildhall",
            Kind::CouncilHouse => "council house",
            Kind::Warehouse => "warehouse",
            Kind::Granary => "granary",
            Kind::Smithy => "smithy",
            Kind::Bakery => "bakery",
            Kind::Tannery => "tannery",
            Kind::Workshop => "workshop",
            Kind::Mill => "mill",
            Kind::MarketHall => "market hall",
            Kind::Hospital => "hospital",
            Kind::Almshouse => "almshouse",
            Kind::School => "school",
            Kind::Bathhouse => "bathhouse",
            Kind::Stable => "stable",
            Kind::Barn => "barn",
            Kind::CharnelHouse => "charnel house",
            Kind::Dormitory => "monastic range",
            Kind::Well => "well",
            Kind::Fountain => "fountain",
            Kind::Cemetery => "cemetery",
            Kind::Farmhouse => "farmhouse",
            Kind::Windmill => "windmill",
            Kind::Watermill => "watermill",
            Kind::Bridge => "bridge",
            Kind::HouseBridge => "bridge with houses",
            Kind::FortifiedBridge => "fortified bridge",
            Kind::Ford => "stepping stones",
            Kind::Shrine => "wayside shrine",
            Kind::Gallows => "gallows",
            Kind::Hermitage => "hermitage",
            Kind::Quarry => "quarry",
            Kind::RuinedAbbey => "ruined abbey",
            Kind::BurntRow => "burnt row",
            Kind::Quay => "quay",
            Kind::Keep => "keep",
        }
    }
}

/// A piece of ground to build on (see the module's notes for its frame).
#[derive(Clone, Copy, Debug)]
pub struct Lot {
    pub size: Vec2,
    pub seed: u64,
    pub district: District,
}

/// How far before a row building's front its door's way starts (where one
/// stands outside it): the world's landing under the door reaches past it.
pub const DOOR_OUT: f32 = 1.0;

/// Whether the one door of a kind's building is in its front, its way
/// starting [`DOOR_OUT`] before it, anywhere along it (the row buildings
/// [`secular::raise`] builds); a town places such a lot by its front alone.
pub fn front_door(kind: Kind) -> bool {
    !matches!(
        kind,
        Kind::Farmhouse
            | Kind::Hermitage
            | Kind::BurntRow
            | Kind::RuinedAbbey
            | Kind::Windmill
            | Kind::Watermill
            | Kind::Bridge
            | Kind::HouseBridge
            | Kind::FortifiedBridge
            | Kind::Ford
            | Kind::Quay
            | Kind::Shrine
            | Kind::Gallows
            | Kind::Quarry
            | Kind::Keep
            | Kind::Cathedral
            | Kind::Minster
            | Kind::ParishChurch
            | Kind::Cloister
            | Kind::Gatehouse
            | Kind::Postern
            | Kind::Wall
            | Kind::WallTower
            | Kind::Cross
            | Kind::Chapel
            | Kind::Monastery
            | Kind::Palace
            | Kind::Castle
            | Kind::Piazza
            | Kind::TownBlock
            | Kind::Garden
            | Kind::BellTower
            | Kind::TownHall
            | Kind::TownHouse
            | Kind::Well
            | Kind::Fountain
            | Kind::Cemetery
    )
}

/// A way in from outside: where one stands just outside it (on the
/// ground) and just inside it (on the floor).
#[derive(Clone, Copy, Debug)]
pub struct Door {
    pub outside: Vec3,
    pub inside: Vec3,
}

/// What a room is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoomKind {
    // A church's spaces first (see [`RoomKind::sacred`]).
    Nave,
    Aisle,
    Ambulatory,
    /// The room over a church tower's foot, halfway up its stair.
    TowerChamber,
    Belfry,
    /// A cloister's covered walk.
    Walk,
    /// A cloister's open middle.
    Garth,
    /// A chapel, a chapter house.
    Chapel,
    /// A hall: a palace's, a castle's, a council's.
    Hall,
    /// A tower's stair.
    TowerStair,
    /// A crypt under a church, an ossuary.
    Crypt,
    /// A room behind a hanging.
    Hidden,
    /// A roof terrace, a tower's top, a wall walk.
    Roof,
    /// Open ground inside the lot.
    Yard,
    Shop,
    Kitchen,
    /// A room to live or sleep in.
    Chamber,
    Taproom,
    /// Goods, grain, hay.
    Store,
    Workshop,
    /// A room of many beds or benches: a hospital's, a school's.
    Ward,
    Bath,
    Stable,
    Cellar,
}

impl RoomKind {
    /// A church's or chapel's space (an organ plays there), not a town's.
    pub fn sacred(self) -> bool {
        matches!(
            self,
            RoomKind::Nave
                | RoomKind::Aisle
                | RoomKind::Ambulatory
                | RoomKind::TowerChamber
                | RoomKind::Belfry
                | RoomKind::Chapel
                | RoomKind::TowerStair
                | RoomKind::Crypt
        )
    }
}

/// A room: the box round it (its floor is `lo.y`, its size `hi - lo`), and a way to walk into it from outside one
/// of the building's doors (through the door, up whatever stairs).
#[derive(Clone, Debug)]
pub struct Room {
    pub kind: RoomKind,
    /// What it is called ("the crypt").
    pub name: &'static str,
    pub lo: Vec3,
    pub hi: Vec3,
    /// From outside a door to a place in the room: each point is walked
    /// to in a straight line from the one before. Empty when the builder
    /// does not know one (the tests then find their own).
    pub way: Vec<Vec3>,
}

impl Room {
    /// Whether the point `at` is in the room.
    pub fn holds(&self, at: Vec3) -> bool {
        at.cmpge(self.lo).all() && at.cmple(self.hi).all()
    }
}

/// What stands on a lot, in the lot's own frame.
#[derive(Clone, Default)]
pub struct Built {
    /// Drawn and solid (the walker collides with exactly these triangles).
    pub stone: Mesh,
    /// Drawn only.
    pub trim: Mesh,
    /// Drawn as glass, and solid.
    pub glass: Mesh,
    pub lights: Vec<Light>,
    /// Every way in from outside.
    pub doors: Vec<Door>,
    /// (For the tests.) Each flight of a house's stairs: `outside` on the
    /// floor at its foot, `inside` at its head.
    #[cfg(test)]
    pub stairs: Vec<Door>,
    pub rooms: Vec<Room>,
    /// Where each closed piece of `stone` begins in its indices, and each
    /// open sheet's indices (for the tests of closedness).
    pub pieces: Vec<u32>,
    pub sheets: Vec<Range<u32>>,
    /// Rectangles of the lot (x and z, low and high corners) where the
    /// building goes below the ground (a stair down to a crypt or a
    /// cellar): the world leaves its ground out there. See [`ground`].
    pub pits: Vec<(Vec2, Vec2)>,
    /// The building's inside: floors over the ground one, partitions,
    /// stairs, furniture, the lights indoors. Everything above is its
    /// SHELL: all that is seen or touched from outside (outer walls with
    /// both their faces, roofs, window glass, lamps and signs) and what
    /// keeps it closed without the inside (the ground floor, a cellar's
    /// walls and floor). A shell alone looks right from the street: every
    /// window looks onto the inner face of a wall, the floor or the
    /// underside of the roof, never the sky. It is not for walking in:
    /// the world has the inside there before a walker reaches a door.
    /// A church's great spaces (piers, arcades, vaults, tower floors) are
    /// seen through its doors and windows from afar and are shell; its
    /// tower stairs' steps, candle stands and hanging lights are inside.
    pub inside: Layer,
}

/// The rectangle `lo..hi` of ground without `pits`: rectangles that
/// together cover what is left.
pub fn ground(lo: Vec2, hi: Vec2, pits: &[(Vec2, Vec2)]) -> Vec<(Vec2, Vec2)> {
    let mut pieces = vec![(lo, hi)];
    for &(h0, h1) in pits {
        let mut next = Vec::new();
        for (lo, hi) in pieces {
            if h1.x <= lo.x || h0.x >= hi.x || h1.y <= lo.y || h0.y >= hi.y {
                next.push((lo, hi));
                continue;
            }
            let (z0, z1) = (h0.y.max(lo.y), h1.y.min(hi.y));
            next.push((lo, Vec2::new(hi.x, z0)));
            next.push((Vec2::new(lo.x, z1), hi));
            next.push((Vec2::new(lo.x, z0), Vec2::new(h0.x.max(lo.x), z1)));
            next.push((Vec2::new(h1.x.min(hi.x), z0), Vec2::new(hi.x, z1)));
        }
        pieces = next;
    }
    pieces.retain(|(lo, hi)| hi.x - lo.x > 1e-3 && hi.y - lo.y > 1e-3);
    pieces
}

impl From<Builder> for Built {
    fn from(b: Builder) -> Built {
        Built {
            stone: b.stone,
            trim: b.trim,
            glass: b.glass,
            lights: b.lights,
            #[cfg(test)]
            stairs: Vec::new(),
            doors: Vec::new(),
            rooms: Vec::new(),
            pieces: b.pieces,
            sheets: b.sheets,
            pits: Vec::new(),
            inside: b.inside,
        }
    }
}

/// A turn about the upright axis, then a move. `turn` is in radians, the
/// way the game counts yaw: a quarter turn takes +x to +z.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    sin: f32,
    cos: f32,
    at: Vec3,
}

impl Place {
    pub fn new(turn: f32, at: Vec3) -> Place {
        let (sin, cos) = turn.sin_cos();
        // Quarter turns are exact.
        let snap = |v: f32| {
            if (v - v.round()).abs() < 1e-6 {
                v.round()
            } else {
                v
            }
        };
        Place {
            sin: snap(sin),
            cos: snap(cos),
            at,
        }
    }

    /// A lot whose corner (its x = 0, z = 0) is at `corner` on the ground
    /// and whose front looks along `facing` (x and z of the world).
    pub fn of_lot(corner: Vec2, facing: Vec2) -> Place {
        let f = facing.normalize_or(-Vec2::Y);
        Place::new(f.x.atan2(-f.y), Vec3::new(corner.x, 0.0, corner.y))
    }

    pub fn turned(&self, v: Vec3) -> Vec3 {
        Vec3::new(
            v.x * self.cos - v.z * self.sin,
            v.y,
            v.x * self.sin + v.z * self.cos,
        )
    }

    pub fn point(&self, p: Vec3) -> Vec3 {
        self.turned(p) + self.at
    }

    fn mesh(&self, m: &mut Mesh) {
        for v in &mut m.vertices {
            v.pos = self.point(v.pos.into()).into();
            let n = self.turned(Vec3::new(
                f32::from(v.normal[0]),
                f32::from(v.normal[1]),
                f32::from(v.normal[2]),
            ));
            v.normal = [
                n.x.round() as i8,
                n.y.round() as i8,
                n.z.round() as i8,
                v.normal[3],
            ];
        }
    }
}

impl Built {
    /// The shell and the inside as one: the whole building, nothing left inside.
    pub fn whole(mut self) -> Built {
        let inside = std::mem::take(&mut self.inside);
        let first = self.stone.indices.len() as u32;
        self.pieces.extend(inside.pieces.iter().map(|p| p + first));
        self.sheets
            .extend(inside.sheets.iter().map(|s| s.start + first..s.end + first));
        for (to, from) in [
            (&mut self.stone, inside.stone),
            (&mut self.trim, inside.trim),
            (&mut self.glass, inside.glass),
        ] {
            let base = to.vertices.len() as u32;
            to.vertices.extend(from.vertices);
            to.indices.extend(from.indices.iter().map(|i| i + base));
        }
        self.lights.extend(inside.lights);
        self
    }

    /// Turns and moves everything built (see [`Place`]).
    pub fn place(&mut self, to: Place) {
        to.mesh(&mut self.stone);
        to.mesh(&mut self.trim);
        to.mesh(&mut self.glass);
        to.mesh(&mut self.inside.stone);
        to.mesh(&mut self.inside.trim);
        to.mesh(&mut self.inside.glass);
        for l in self.lights.iter_mut().chain(&mut self.inside.lights) {
            l.pos = to.point(l.pos);
        }
        for d in &mut self.doors {
            d.outside = to.point(d.outside);
            d.inside = to.point(d.inside);
        }
        for r in &mut self.rooms {
            let (lo, hi) = (r.lo, r.hi);
            let corners = (0..8).map(|i| {
                to.point(Vec3::new(
                    if i & 1 == 0 { lo.x } else { hi.x },
                    if i & 2 == 0 { lo.y } else { hi.y },
                    if i & 4 == 0 { lo.z } else { hi.z },
                ))
            });
            (r.lo, r.hi) = corners.fold(
                (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                |(a, c), p| (a.min(p), c.max(p)),
            );
            for p in &mut r.way {
                *p = to.point(*p);
            }
        }
        #[cfg(test)]
        for s in &mut self.stairs {
            s.outside = to.point(s.outside);
            s.inside = to.point(s.inside);
        }
        for (lo, hi) in &mut self.pits {
            let corners = [*lo, Vec2::new(hi.x, lo.y), *hi, Vec2::new(lo.x, hi.y)].map(|c| {
                let p = to.point(Vec3::new(c.x, 0.0, c.y));
                Vec2::new(p.x, p.z)
            });
            *lo = corners.into_iter().reduce(Vec2::min).unwrap_or(*lo);
            *hi = corners.into_iter().reduce(Vec2::max).unwrap_or(*hi);
        }
    }

    /// The same, placed.
    pub fn placed(mut self, to: Place) -> Built {
        self.place(to);
        self
    }
}

impl Builder {
    /// Adds what was built elsewhere (already in this builder's frame; its
    /// `origin` is not applied).
    pub fn add(&mut self, built: Built) {
        let built = built.whole();
        let first = self.stone.indices.len() as u32;
        self.pieces.extend(built.pieces.iter().map(|p| p + first));
        self.sheets
            .extend(built.sheets.iter().map(|s| s.start + first..s.end + first));
        for (to, from) in [
            (&mut self.stone, built.stone),
            (&mut self.trim, built.trim),
            (&mut self.glass, built.glass),
        ] {
            let base = to.vertices.len() as u32;
            to.vertices.extend(from.vertices);
            to.indices.extend(from.indices.iter().map(|i| i + base));
        }
        self.lights.extend(built.lights);
    }
}

/// What a town has been through: nothing, a night of fire bombs, a siege's shelling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum War {
    #[default]
    Peace,
    /// The great church gutted and burning, the houses burnt out and burning.
    Blitz,
    /// The great church a broken abbey, the houses shelled, a few smouldering.
    Siege,
    /// The war over: the great church whole, the town round it flattened,
    /// a few heaps still smouldering.
    Fallen,
    /// A firestorm: the great church whole with fire inside it, every house ablaze.
    Firestorm,
}

/// What stands on `lot` when a `kind` is built there in a town at `war`.
pub fn build_in(war: War, kind: Kind, lot: &Lot) -> Built {
    let house = matches!(
        kind,
        Kind::House
            | Kind::TownHouse
            | Kind::Cottage
            | Kind::MerchantHouse
            | Kind::Shop
            | Kind::Inn
            | Kind::Tavern
            | Kind::Bakery
            | Kind::Workshop
            | Kind::Smithy
            | Kind::Tannery
    );
    let hall = matches!(
        kind,
        Kind::Guildhall
            | Kind::CouncilHouse
            | Kind::Warehouse
            | Kind::Granary
            | Kind::MarketHall
            | Kind::Hospital
            | Kind::Almshouse
            | Kind::School
            | Kind::TownHall
            | Kind::Palace
            | Kind::TownBlock
            | Kind::Cloister
            | Kind::Bathhouse
            | Kind::Stable
            | Kind::Barn
            | Kind::Dormitory
            | Kind::Farmhouse
    );
    match war {
        War::Peace => build(kind, lot),
        War::Blitz if matches!(kind, Kind::Cathedral | Kind::Minster) => ruin::gutted(kind, lot),
        War::Siege if matches!(kind, Kind::Cathedral | Kind::Minster) => {
            ruin::build(Kind::RuinedAbbey, lot).0
        }
        War::Fallen if matches!(kind, Kind::Cathedral | Kind::Minster) => {
            let mut b = build(kind, lot);
            b.lights.clear();
            b.inside.lights.clear();
            b
        }
        War::Firestorm if matches!(kind, Kind::Cathedral | Kind::Minster) => ruin::ablaze(kind, lot),
        War::Fallen | War::Firestorm if matches!(kind, Kind::ParishChurch) => {
            ruin::build(Kind::RuinedAbbey, lot).0
        }
        War::Fallen if house || hall => farm::flattened(lot, 0.12),
        War::Firestorm if house || hall => farm::ablaze(lot),
        War::Blitz if house => farm::burning(lot, 0.7),
        War::Siege if house => farm::burning(lot, 0.15),
        _ => build(kind, lot),
    }
}

/// What stands on `lot` when a `kind` is built there. The same lot gives
/// the same building; nothing outside the arguments is read.
pub fn build(kind: Kind, lot: &Lot) -> Built {
    if matches!(kind, Kind::Cathedral | Kind::Minster)
        && let Some(&shown) = SHOWN.get()
    {
        return show_on(shown, lot);
    }
    made(kind, lot)
}

/// What [`build`] builds, whatever `--show` asks for.
fn made(kind: Kind, lot: &Lot) -> Built {
    if let Some((built, _)) = country(kind, lot) {
        return built;
    }
    match kind {
        Kind::Cathedral => church::cathedral(lot),
        Kind::Minster => church::minster(lot),
        Kind::ParishChurch => church::parish(lot),
        Kind::Cloister => cloister::build(lot),
        Kind::Gatehouse => works::gate(lot),
        Kind::Postern => works::postern(lot),
        Kind::Wall => works::wall(lot),
        Kind::WallTower => works::wall_tower(lot),
        Kind::Cross => works::cross(lot),
        Kind::Chapel => old::chapel(lot),
        Kind::Monastery => old::monastery(lot),
        Kind::Palace => old::palace(lot),
        Kind::Castle => old::castle(lot),
        Kind::Piazza => old::piazza(lot),
        Kind::TownBlock => old::town_block(lot),
        Kind::Garden => old::garden(lot),
        Kind::BellTower => old::bell_tower(lot),
        Kind::TownHall => old::town_hall(lot),
        Kind::TownHouse => old::town_house(lot),
        Kind::Well => works::well(lot),
        Kind::Fountain => works::fountain(lot),
        Kind::Cemetery => works::cemetery(lot),
        _ => secular::raise(lot, &secular::spec(kind, lot)),
    }
}

/// A kind of the country built on `lot`, and what tells it apart from
/// others of its kind at a glance (None for the town's kinds).
fn country(kind: Kind, lot: &Lot) -> Option<(Built, String)> {
    Some(match kind {
        Kind::Farmhouse | Kind::Hermitage | Kind::BurntRow => farm::build(kind, lot),
        Kind::RuinedAbbey => ruin::build(kind, lot),
        Kind::Windmill | Kind::Watermill => mills::build(kind, lot),
        Kind::Bridge | Kind::HouseBridge | Kind::FortifiedBridge | Kind::Ford | Kind::Quay => {
            water::build(kind, lot)
        }
        Kind::Shrine | Kind::Gallows | Kind::Quarry => wayside::build(kind, lot),
        Kind::Keep => keep::build(kind, lot),
        _ => return None,
    })
}

/// For development (`--show KIND`): the kind every great church's lot
/// holds instead, and the first of the seeds shown.
static SHOWN: std::sync::OnceLock<(Kind, u64)> = std::sync::OnceLock::new();

/// For development: the great churches' lots hold buildings of the kind
/// named instead (see [`show_on`]); `name@N` begins at seed N (1 else).
/// Once only, before anything is built.
pub fn show(name: &str) -> Result<(), String> {
    let (name, first) = match name.split_once('@') {
        Some((n, s)) => (
            n,
            s.parse()
                .map_err(|_| format!("--show KIND@SEED, not {s:?}"))?,
        ),
        None => (name, 1),
    };
    let kind = Kind::ALL
        .iter()
        .chain(Kind::COUNTRY)
        .copied()
        .find(|k| k.name() == name || k.name().replace(' ', "-") == name)
        .ok_or_else(|| format!("--show: no kind is called {name:?}"))?;
    SHOWN
        .set((kind, first))
        .map_err(|_| "--show: once only".to_string())
}

/// One or three buildings of `kind` (of seeds `first` on, each on the
/// largest lot it takes that fits) side by side along the front of the
/// lot `host`, 6 m back from its street, 4 m apart, the middle one in the
/// middle of the lot. What meets water (bridges, a ford, a quay) is lifted
/// clear of the ground, so its arches, stones and face show.
fn show_on((kind, first): (Kind, u64), host: &Lot) -> Built {
    let need = kind.need();
    let room = Vec2::new(host.size.x, host.size.y - 6.0);
    let size = need.max.min(room).max(need.min);
    let fit = ((host.size.x + 4.0) / (size.x + 4.0)).floor();
    let n: usize = if fit >= 3.0 { 3 } else { 1 };
    let left = (host.size.x - n as f32 * size.x - (n - 1) as f32 * 4.0) * 0.5;
    let mut all = Built::default();
    for k in 0..n {
        let lot = Lot {
            size,
            seed: first + k as u64,
            district: host.district,
        };
        // What meets water is lifted, so that what the river would hide shows.
        let lift = match kind {
            Kind::Bridge | Kind::HouseBridge | Kind::FortifiedBridge => 5.0,
            Kind::Ford => 1.2,
            Kind::Quay => 4.0,
            _ => 0.0,
        };
        let at = Vec3::new(left + k as f32 * (size.x + 4.0), lift, 6.0);
        // (Not `build`: a great church shown would be shown again on its own lot.)
        let b = made(kind, &lot);
        compose::join(&mut all, b.placed(Place::new(0.0, at)));
    }
    all
}
