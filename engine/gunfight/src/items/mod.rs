//! Items: each has exactly one place, and a gun is a tree of parts mounted
//! on one another (`docs/rewrite-contract.md`). What is in a bag is read
//! from the places; a gun's stats are derived from its parts
//! (`weapon::Assembly`).

pub mod grid;
pub mod model;
pub mod ops;

pub use ops::{
    Move, Plan, Reach, Refusal, Socket, Takes, To, apply, footprint, plan, reach, sockets,
    under_hand,
};

use glam::Vec3;
use voxphys::BodyId;

use crate::{
    body::Part,
    content::{Content, items::Category},
    ids::{Arena, DefId, ItemId, PersonId},
};

/// An item: what it is (its definition in `Content`, never copied), where
/// it is, and what it holds.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Item {
    pub def: DefId,
    pub place: Place,
    /// The rounds in it, by their definitions, the last on top: a
    /// magazine's; a gun's chamber (at most one) when it takes a magazine,
    /// or its own magazine and chamber together when it is loaded by hand
    /// (a tube, a cylinder: the last is the one fired next).
    pub rounds: Vec<DefId>,
    /// How many it is, heaped (loose rounds); 1 for anything else.
    pub count: u32,
    /// What is left of what it is used up by (a dressing's gauze, %).
    pub left: f32,
    /// Portions taken from a provision. An empty package keeps its place.
    pub consumed: u8,
    /// Its matter in the engine while it lies in the world.
    pub body: Option<BodyId>,
    /// A gun's body made ahead and parked under the world, its fields made,
    /// waiting to be let go of (`ops::park`, `ops::lay_loose`).
    pub parked: Option<BodyId>,
    /// A gun's mechanism: the step it may fire again at, whether its
    /// trigger has been let go since the last shot (its sear reset),
    /// whether its action is closed on the round to fire (a pump or a bolt
    /// not worked since the last shot is not), its selector (a place in
    /// its modes) and the rounds of the burst still to come.
    pub ready_step: u64,
    pub reset: bool,
    pub cocked: bool,
    pub mode: u8,
    pub burst: u32,
    /// A thrown grenade: the step it goes off at, and who threw it.
    pub lit: Option<(u64, PersonId)>,
    /// A gun's stats from its parts, kept since its parts last changed
    /// (none: worked out afresh when asked, `weapon::reassemble`). Not
    /// saved: a restored gun's is worked out afresh.
    #[serde(skip)]
    pub assembly: Option<crate::weapon::Assembly>,
    /// How many hits armour has taken (`people.ron`'s `armour`: stops
    /// until worn through).
    pub wear: u32,
    /// Local map data: pencil marks on paper or saved locations on a phone.
    pub marks: Vec<crate::atlas::Mark>,
}

impl Item {
    pub fn portions(&self, content: &Content) -> Option<u8> {
        let p = content.item(self.def)?.provision()?;
        Some(p.portions.get().saturating_sub(self.consumed))
    }

    pub fn mass_kg(&self, content: &Content) -> f32 {
        let Some(def) = content.item(self.def) else {
            return 0.0;
        };
        let Some(p) = def.provision() else {
            return def.mass_kg * self.count as f32;
        };
        let full = p.portions.get();
        let left = f32::from(full.saturating_sub(self.consumed)) / f32::from(full);
        p.empty_kg + (def.mass_kg - p.empty_kg) * left
    }

    pub fn new(def: DefId, place: Place) -> Self {
        Self {
            def,
            place,
            rounds: Vec::new(),
            count: 1,
            left: 100.0,
            consumed: 0,
            body: None,
            parked: None,
            ready_step: 0,
            reset: true,
            cocked: true,
            mode: 0,
            burst: 0,
            lit: None,
            assembly: None,
            wear: 0,
            marks: Vec::new(),
        }
    }
}

/// Where an item is: one of these, and only one.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Place {
    /// Lying on the ground at a point (m).
    Ground(Vec3),
    /// In a container's compartment (its place in the container's list),
    /// at a cell of its grid, turned a quarter (its footprint wide by long)
    /// or not.
    Grid {
        owner: ItemId,
        compartment: u8,
        cell: [u8; 2],
        turned: bool,
    },
    /// On a person's body, as `on` says.
    Worn { person: PersonId, on: Wear },
    /// In a person's hands.
    Hands(PersonId),
    /// Mounted on another item, in one of its sockets (by its place in the
    /// parent's definition: a gun's sockets, a carrier's plate slots), its
    /// tag matching the socket's.
    Mounted { parent: ItemId, slot: u16 },
    /// Seated in a gun's feed (a magazine in its well).
    Fed(ItemId),
    /// Campaign-only cupboard: the map owns its matter, the grid its contents.
    /// Keep skipped variants last: bincode encodes ordinal tags.
    #[serde(skip)]
    Fixture { at: Vec3, half: glam::Vec2 },
}

impl Place {
    /// On `person`'s body as `on` says.
    pub fn worn(person: PersonId, on: Wear) -> Self {
        Place::Worn { person, on }
    }

    /// The item this place is in, on or fed into, if it is one.
    pub fn within(self) -> Option<ItemId> {
        match self {
            Place::Grid { owner: up, .. } | Place::Mounted { parent: up, .. } | Place::Fed(up) => {
                Some(up)
            }
            Place::Ground(_) | Place::Fixture { .. } | Place::Worn { .. } | Place::Hands(_) => None,
        }
    }
}

/// How a thing is on a body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Wear {
    /// Worn as made to be (clothes, armour, a rig, a pack).
    Dressed,
    /// A gun slung, in its weapon slot (0 to 2: keys 1 to 3).
    Slung(u8),
    /// Tied round a segment (a tourniquet).
    Tied(Part),
    /// Round a limb's upper segment (an armband, `Layer::Band`), put on and
    /// taken off like what is dressed.
    Band(Part),
    /// In the support hand, for the moment a task needs it there (a
    /// magazine on its way out or in).
    Palm,
}

/// What `person` holds in the hands.
pub fn in_hands(items: &Arena<Item>, person: PersonId) -> Option<ItemId> {
    items
        .iter()
        .find(|(_, i)| i.place == Place::Hands(person))
        .map(|(id, _)| id)
}

/// What `person` has on as `on`.
pub fn worn(items: &Arena<Item>, person: PersonId, on: Wear) -> impl Iterator<Item = ItemId> {
    let place = Place::Worn { person, on };
    items
        .iter()
        .filter(move |(_, i)| i.place == place)
        .map(|(id, _)| id)
}

/// What is mounted on `parent`, with the socket each is on.
pub fn mounted(items: &Arena<Item>, parent: ItemId) -> impl Iterator<Item = (u16, ItemId, &Item)> {
    items.iter().filter_map(move |(id, i)| match i.place {
        Place::Mounted { parent: p, slot } if p == parent => Some((slot, id, i)),
        _ => None,
    })
}

/// The magazine seated in `gun`'s feed.
pub fn fed(items: &Arena<Item>, gun: ItemId) -> Option<ItemId> {
    items
        .iter()
        .find(|(_, i)| i.place == Place::Fed(gun))
        .map(|(id, _)| id)
}

/// Who carries the item at `place`, however deep (in a pouch of a rig
/// worn, mounted on a gun in the hands), if anyone.
pub fn carrier(items: &Arena<Item>, place: Place) -> Option<PersonId> {
    let rests = match place.within() {
        Some(up) => items.get(root(items, up))?.place,
        None => place,
    };
    match rests {
        Place::Hands(p) | Place::Worn { person: p, .. } => Some(p),
        Place::Ground(_) | Place::Fixture { .. } | Place::Grid { .. } | Place::Mounted { .. } | Place::Fed(_) => None,
    }
}

/// Everything `person` has stowed, in the containers it wears.
pub fn stowed(items: &Arena<Item>, person: PersonId) -> impl Iterator<Item = (ItemId, &Item)> {
    items.iter().filter(move |(_, i)| {
        matches!(i.place, Place::Grid { .. }) && carrier(items, i.place) == Some(person)
    })
}

/// Item `item` put in the first room it fits in a container `person`
/// wears (one whose compartment takes its kind, rows first, as it lies
/// before turned). Whether it found room.
pub fn stow(content: &Content, items: &mut Arena<Item>, person: PersonId, item: ItemId) -> bool {
    let holders: Vec<ItemId> = worn(items, person, Wear::Dressed).collect();
    let Some(def) = items.get(item).map(|i| i.def) else {
        return false;
    };
    let Some(place) = room(content, items, def, Some(item), &holders) else {
        return false;
    };
    put(items, item, place);
    true
}

/// The first room an item of `def` fits in among `holders`'
/// compartments that take its kind, in order, rows first, as it lies
/// before turned; `moving`, the item itself, its own cells free and never
/// into itself.
pub fn room(
    content: &Content,
    items: &Arena<Item>,
    def: DefId,
    moving: Option<ItemId>,
    holders: &[ItemId],
) -> Option<Place> {
    let def = content.item(def)?;
    let (category, (l, w)) = (def.category(), def.footprint);
    // A pouch made for its kind first (grenades into the grenade pouch),
    // then any that takes anything (a pocket): the pockets kept for the rest.
    let passes = [true, false]
        .into_iter()
        .flat_map(|made| holders.iter().map(move |o| (made, *o)));
    for (made_for, owner) in passes {
        if moving.is_some_and(|m| m == owner || holds(items, m, owner)) {
            continue;
        }
        let Some(c) = items
            .get(owner)
            .and_then(|i| content.item(i.def)?.container())
        else {
            continue;
        };
        for (n, room) in (0u8..).zip(&c.compartments) {
            if !room.takes(category) || room.accepts.is_empty() == made_for {
                continue;
            }
            let taken = taken(content, items, owner, n, moving);
            for (turned, size) in [(false, (l, w)), (true, (w, l))] {
                if let Some(cell) = grid::first_fit((room.w, room.h), &taken, size) {
                    return Some(Place::Grid {
                        owner,
                        compartment: n,
                        cell,
                        turned,
                    });
                }
            }
        }
    }
    None
}

/// The cells `def`'s footprint takes as it lies (turned: wide by long).
pub fn lies(def: &crate::content::ItemDef, turned: bool) -> (u8, u8) {
    let (l, w) = def.footprint;
    if turned { (w, l) } else { (l, w) }
}

/// The cells taken in compartment `n` of `owner`, as (cell, size), but
/// `except`'s.
pub fn taken(
    content: &Content,
    items: &Arena<Item>,
    owner: ItemId,
    n: u8,
    except: Option<ItemId>,
) -> Vec<([u8; 2], (u8, u8))> {
    items
        .iter()
        .filter(|(id, _)| Some(*id) != except)
        .filter_map(|(_, i)| match i.place {
            Place::Grid {
                owner: o,
                compartment,
                cell,
                turned,
            } if o == owner && compartment == n => Some((cell, lies(content.item(i.def)?, turned))),
            _ => None,
        })
        .collect()
}

/// `item`, then what it is in, on or fed into, and so on outward to the
/// root of its tree (a tree is never deeper than its items).
pub fn outward(items: &Arena<Item>, item: ItemId) -> impl Iterator<Item = ItemId> {
    let up = |at: &ItemId| items.get(*at)?.place.within();
    std::iter::successors(Some(item), up).take(items.len() + 1)
}

/// Whether `outer` holds `inner`, however deep (in its grid, mounted on
/// it, fed into it, or on something that is).
pub fn holds(items: &Arena<Item>, outer: ItemId, inner: ItemId) -> bool {
    outward(items, inner).skip(1).any(|at| at == outer)
}

/// The item at the root of `item`'s tree: what it is in, on or fed into,
/// however deep (itself when it is in none).
pub fn root(items: &Arena<Item>, item: ItemId) -> ItemId {
    outward(items, item).last().unwrap_or(item)
}

/// `item` put at `place` (nothing, if it is gone).
pub fn put(items: &mut Arena<Item>, item: ItemId, place: Place) {
    if let Some(i) = items.get_mut(item) {
        i.place = place;
    }
}

/// The first of `person`'s stowed items of kind `def` (the first found).
pub fn first_stowed(items: &Arena<Item>, person: PersonId, def: DefId) -> Option<ItemId> {
    stowed(items, person)
        .find(|(_, i)| i.def == def)
        .map(|(id, _)| id)
}

/// The kind of item `item` is.
pub fn category(content: &Content, items: &Arena<Item>, item: ItemId) -> Option<Category> {
    Some(content.item(items.get(item)?.def)?.category())
}
