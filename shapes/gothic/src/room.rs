//! Where one goes into a building and what its rooms are: what a builder
//! says of what it built, for a walker and for the music.

use glam::Vec3;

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
    /// Whether it is indoors (a yard, a garth and a roof are under the sky).
    pub fn indoors(self) -> bool {
        !matches!(self, RoomKind::Yard | RoomKind::Garth | RoomKind::Roof)
    }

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
