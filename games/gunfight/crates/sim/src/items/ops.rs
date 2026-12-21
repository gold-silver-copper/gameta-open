//! Item operations: a move of an item from where it is to another place,
//! planned against the world as it is and refused with a reason, or
//! applied once. The inventory screen asks `plan` while an item is dragged
//! (what fits, and why not); the hands stage carries out `Act::Move` with
//! `apply` when the hand gets there, planning it again then. A bot or the
//! player's keys (take, drop, pick up) go through the same two calls.
//!
//! What a person reaches: what it carries, what lies on the ground within
//! `REACH_M` of it (and what is in a bag lying there), and what a body
//! lying within reach carries (looting).

use glam::{Vec2, Vec3};
use voxphys::{BodyId, Filter, Kind};

use super::{Place, Wear, carrier, grid, holds, lies, room, taken};
use crate::{
    body::{LOOSE, Part, STILL},
    bots::{self, Status},
    content::{
        ItemDef,
        items::{Category, Layer, Region},
    },
    ids::{DefId, ItemId, PersonId},
    world::World,
};

/// How far a person reaches from where it stands (m): a stoop and an arm.
pub const REACH_M: f32 = 1.5;

/// Where an item is to go, as the mover means it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum To {
    /// Into the mover's hands.
    Hands,
    /// On the mover's body: put on (`Wear::Dressed`) or slung in a weapon
    /// slot (`Wear::Slung`, 0 to 2).
    Worn(Wear),
    /// At a cell of a container's compartment, turned a quarter or not.
    Grid {
        owner: ItemId,
        compartment: u8,
        cell: [u8; 2],
        turned: bool,
    },
    /// Into the first room of a container (onto a heap of its kind first).
    Into(ItemId),
    /// Into the mover's own kit as a pick-up means it: a gun to a free
    /// weapon slot, a thing worn put on if nothing is worn there, else into
    /// the first room of what it wears.
    Stow,
    /// On a socket of a gun, a part or a carrier (its place in the
    /// parent's list, `sockets`).
    Mounted { parent: ItemId, slot: u16 },
    /// A magazine seated in a gun's feed.
    Fed(ItemId),
    /// Let go at the mover's feet: it falls as matter.
    Ground,
    /// Not the item but its rounds (a magazine's, a gun's): out into the
    /// mover's kit as loose heaps, at its feet what finds no room. The
    /// item stays where it is.
    Unload,
    /// Half a heap split off into the mover's kit; the rest stays.
    Half,
}

/// A move: which item, to where.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Move {
    pub item: ItemId,
    pub to: To,
}

/// Why a move is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Gone,
    OutOfReach,
    Busy,
    HandsFull,
    Lit,
    Inside,
    NotAContainer,
    NotAccepted,
    DoesNotFit,
    Full,
    Taken,
    /// A weapon slot kept for the gun now in the hands.
    Kept,
    NotWorn,
    Clash,
    WrongInterface,
    WrongCartridge,
    Excluded,
    Requires,
    Needed,
    WrongFeed,
    Same,
    Empty,
    Whole,
}

impl Refusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Gone => "it is not there",
            Self::OutOfReach => "out of reach",
            Self::Busy => "the hands are busy",
            Self::HandsFull => "the hands are full",
            Self::Lit => "it is about to go off",
            Self::Inside => "a container cannot go inside itself",
            Self::NotAContainer => "that holds nothing",
            Self::NotAccepted => "that compartment does not take it",
            Self::DoesNotFit => "it does not fit there",
            Self::Full => "no room for it",
            Self::Taken => "something is already there",
            Self::Kept => "kept for the gun in your hands",
            Self::NotWorn => "it is not worn there",
            Self::Clash => "already wearing something there",
            Self::WrongInterface => "it does not mount there",
            Self::WrongCartridge => "wrong cartridge",
            Self::Excluded => "a mounted part rules it out",
            Self::Requires => "it needs another part first",
            Self::Needed => "another part needs it",
            Self::WrongFeed => "it does not feed this gun",
            Self::Same => "it is already there",
            Self::Empty => "there is nothing in it",
            Self::Whole => "it does not split",
        }
    }
}

/// A move as planned: where the item lands (for `Into` and `Stow`, the
/// room found), and the heap it joins instead, if it does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub to: Place,
    pub onto: Option<ItemId>,
}

/// What a socket takes: a part whose mount tag is this, or a plate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Takes {
    Tag(String),
    Plate,
}

/// A socket of a gun, a part or a carrier, and what is on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Socket {
    pub slot: u16,
    pub name: String,
    pub takes: Takes,
    pub required: bool,
    pub on: Option<ItemId>,
}

/// `parent`'s sockets in order: a gun's, a part's own (a rail on a
/// handguard), a carrier's plate slots.
pub fn sockets(world: &World, parent: ItemId) -> Vec<Socket> {
    let Some(def) = world.def(parent) else {
        return Vec::new();
    };
    let on = |slot: u16| {
        super::mounted(&world.items, parent)
            .find(|(s, ..)| *s == slot)
            .map(|(_, id, _)| id)
    };
    let tagged = def
        .weapon()
        .map(|w| &w.sockets)
        .or_else(|| def.attachment().map(|a| &a.provides));
    let mut out: Vec<Socket> = (0u16..)
        .zip(tagged.into_iter().flatten())
        .map(|(slot, s)| Socket {
            slot,
            name: s.id.clone(),
            takes: Takes::Tag(s.interface.clone()),
            required: s.required,
            on: on(slot),
        })
        .collect();
    if let Some(a) = def.armor() {
        out.extend((0u16..).zip(&a.insert_slots).map(|(slot, s)| Socket {
            slot,
            name: s.id.clone(),
            takes: Takes::Plate,
            required: false,
            on: on(slot),
        }));
    }
    out
}

/// What `person` reaches beyond what it carries: the items lying on the
/// ground near it, and the bodies lying near it (to loot).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reach {
    pub ground: Vec<ItemId>,
    pub bodies: Vec<PersonId>,
    pub fixtures: Vec<ItemId>,
}

pub fn reach(world: &World, person: PersonId) -> Reach {
    let Some(me) = world.people.get(person) else {
        return Reach::default();
    };
    let mut fixtures = Vec::new();
    let mut ground = Vec::new();
    for (id, item) in world.items.iter() {
        match item.place {
            Place::Fixture { .. } if reaches(world, person, id) => fixtures.push(id),
            // Movable furniture is handled separately by `crate::home`.
            Place::Ground(_)
                if item.lit.is_none()
                    && world.def(id).is_some_and(|d| d.furniture().is_none())
                    && reaches(world, person, id) =>
            {
                ground.push(id)
            }
            _ => {}
        }
    }
    let bodies = world
        .people
        .iter()
        .filter(|(id, _)| *id != person && reaches_body(world, me.at, *id))
        .map(|(id, _)| id)
        .collect();
    Reach {
        ground,
        bodies,
        fixtures,
    }
}

/// What lying on the ground `person` would pick up: of what it reaches,
/// the item nearest its aimed point (the F key's prompt).
pub fn under_hand(world: &World, person: PersonId) -> Option<ItemId> {
    reach(world, person).under_hand(world, person)
}

impl Reach {
    /// Same choice when the interface already needs the entire reach.
    pub fn under_hand(&self, world: &World, person: PersonId) -> Option<ItemId> {
        let aim = world.people.get(person)?.intent.aim;
        self.ground.iter().copied().min_by(|a, b| {
            let d = |i| position(world, i).map_or(f32::INFINITY, |p| p.truncate().distance(aim));
            d(*a).total_cmp(&d(*b))
        })
    }
}

/// Where `item` is in the world, when it lies on the ground (its matter's
/// middle while it has a body there).
pub fn position(world: &World, item: ItemId) -> Option<Vec3> {
    let i = world.items.get(item)?;
    let Place::Ground(at) = i.place else {
        return None;
    };
    Some(
        i.body
            .and_then(|b| world.physics.body(b))
            .map_or(at, |b| b.middle()),
    )
}

/// The cells `item` takes as it lies (its grid place turned, or not).
pub fn footprint(world: &World, item: ItemId) -> Option<(u8, u8)> {
    let i = world.items.get(item)?;
    let turned = matches!(i.place, Place::Grid { turned: true, .. });
    Some(lies(world.content.item(i.def)?, turned))
}

/// The gun `item` is mounted on or fed into, however deep (itself, if it
/// is a gun).
pub fn gun_of(world: &World, item: ItemId) -> Option<ItemId> {
    let is_gun = |at: &ItemId| world.def(*at).is_some_and(|d| d.weapon().is_some());
    super::outward(&world.items, item).find(is_gun)
}

/// Where the tree `place` is part of rests: on a person, in hands, or on
/// the ground (the root item's place), and the root item.
fn base(world: &World, item: ItemId) -> Option<(ItemId, Place)> {
    let root = super::root(&world.items, item);
    Some((root, world.items.get(root)?.place))
}

/// A hand cannot pass through glass even if the eye can. Skip the
/// target's own matter, not the door or wall between us and it.
fn unobstructed(world: &World, from: Vec3, to: Vec3, skip: &[BodyId]) -> bool {
    let origin = from + Vec3::Z * 0.9;
    let d = to - origin;
    let length = d.length();
    length < 1e-4
        || world
            .physics
            .ray_among(origin, d / length, length, crate::sight::but(skip))
            .is_none()
}

fn reaches_body(world: &World, from: Vec3, person: PersonId) -> bool {
    let Some(body) = world.people.get(person) else {
        return false;
    };
    if body.at.truncate().distance(from.truncate()) > REACH_M
        || matches!(bots::status(world, person), Status::Active | Status::Escaped)
    {
        return false;
    }
    let to = if body.ragdoll.is_some() {
        body.rig.at(Part::Torso)
    } else {
        body.at + Vec3::Z * 0.25
    };
    unobstructed(world, from, to, &crate::sight::matter(world, person))
}

/// Whether `person` reaches `item` where it is.
fn reaches(world: &World, person: PersonId, item: ItemId) -> bool {
    let Some(me) = world.people.get(person) else {
        return false;
    };
    let near = |p: Vec3| p.truncate().distance(me.at.truncate()) <= REACH_M;
    match base(world, item) {
        Some((_, Place::Hands(p) | Place::Worn { person: p, .. })) => {
            p == person || reaches_body(world, me.at, p)
        }
        Some((_, Place::Fixture { at, half })) => {
            // Stop just outside the nearest face, not inside its solid matter.
            let feet = me.at.truncate();
            let centre = at.truncate();
            let edge = feet.clamp(centre - half, centre + half);
            let to = edge + (feet - edge).normalize_or_zero() * 0.04;
            near(at) && unobstructed(world, me.at, to.extend(at.z), &[])
        }
        Some((root, Place::Ground(_))) => position(world, root).is_some_and(|p| {
            near(p)
                && !crate::brawl::flying(world, root)
                && unobstructed(
                    world,
                    me.at,
                    p + Vec3::Z * 0.06,
                    world.items.get(root).and_then(|i| i.body).as_slice(),
                )
        }),
        _ => false,
    }
}

/// Whether `item` is in `person`'s hands or rests on what is (a magazine
/// in the gun held, a part on it).
fn at_hands(world: &World, person: PersonId, item: ItemId) -> bool {
    base(world, item)
        .is_some_and(|(_, p)| p == Place::Hands(person) || p == Place::worn(person, Wear::Palm))
}

/// Plans move `m` for `person` against the world as it is.
pub fn plan(world: &World, person: PersonId, m: Move) -> Result<Plan, Refusal> {
    let content = &world.content;
    let item = world.items.get(m.item).ok_or(Refusal::Gone)?;
    let def = content.item(item.def).ok_or(Refusal::Gone)?;
    if !world.up(person) || crate::needs::reserved(world, m.item) {
        return Err(Refusal::Busy);
    }
    if item.lit.is_some() {
        return Err(Refusal::Lit);
    }
    // Furniture is never carried, worn or stowed (`crate::home::act` moves it).
    if def.furniture().is_some() || matches!(item.place, Place::Fixture { .. }) {
        return Err(Refusal::DoesNotFit);
    }
    if !reaches(world, person, m.item) {
        return Err(Refusal::OutOfReach);
    }
    if matches!(
        item.place,
        Place::Worn {
            on: Wear::Tied(_) | Wear::Palm,
            ..
        }
    ) {
        return Err(Refusal::Busy);
    }
    let target = match m.to {
        To::Grid { owner, .. } | To::Into(owner) => Some(owner),
        To::Mounted { parent, .. } => Some(parent),
        To::Fed(gun) => Some(gun),
        _ => None,
    };
    if let Some(t) = target {
        if !world.items.contains(t) {
            return Err(Refusal::Gone);
        }
        if !reaches(world, person, t) {
            return Err(Refusal::OutOfReach);
        }
        if t == m.item || holds(&world.items, m.item, t) {
            return Err(Refusal::Inside);
        }
    }
    let busy = crate::tasks::busy(world, person);
    let touches_hands = at_hands(world, person, m.item)
        || m.to == To::Hands
        || target.is_some_and(|t| at_hands(world, person, t));
    if busy && touches_hands {
        return Err(Refusal::Busy);
    }
    if !matches!(m.to, To::Unload | To::Half) {
        leaves(world, m.item)?;
    }
    let plan = |to: Place| Ok(Plan { to, onto: None });
    match m.to {
        To::Hands => {
            if item.place == Place::Hands(person) {
                return Err(Refusal::Same);
            }
            if super::in_hands(&world.items, person).is_some() {
                return Err(Refusal::HandsFull);
            }
            plan(Place::Hands(person))
        }
        To::Worn(on) => plan(wear(world, person, m.item, def, on)?),
        To::Grid {
            owner,
            compartment,
            cell,
            turned,
        } => at_cell(world, m.item, def, (owner, compartment, cell, turned)),
        To::Into(owner) => {
            let holder = world.items.get(owner).and_then(|i| content.item(i.def));
            holder
                .and_then(ItemDef::container)
                .ok_or(Refusal::NotAContainer)?;
            fill(world, m.item, &[owner])
        }
        To::Stow => stow(world, person, m.item, def),
        To::Mounted { parent, slot } => plan(mount(world, m.item, def, parent, slot)?),
        To::Fed(gun) => {
            if !crate::weapon::fits_feed(world, gun, item.def) {
                return Err(Refusal::WrongFeed);
            }
            match super::fed(&world.items, gun) {
                Some(seated) if seated == m.item => Err(Refusal::Same),
                Some(_) => Err(Refusal::Taken),
                None => plan(Place::Fed(gun)),
            }
        }
        To::Ground => {
            let at = world.people.get(person).map_or(Vec3::ZERO, |p| p.at);
            plan(Place::Ground(at))
        }
        To::Unload => {
            if item.rounds.is_empty() {
                return Err(Refusal::Empty);
            }
            plan(item.place)
        }
        To::Half => {
            if def.stack.is_none() || item.count < 2 {
                return Err(Refusal::Whole);
            }
            heaped(
                world,
                item.def,
                item.count / 2,
                m.item,
                None,
                &holders(world, person),
            )
        }
    }
}

/// Whether `item` may leave where it is: a part another part on its gun
/// needs stays.
fn leaves(world: &World, item: ItemId) -> Result<(), Refusal> {
    let Some(Place::Mounted { .. }) = world.items.get(item).map(|i| i.place) else {
        return Ok(());
    };
    let Some(gun) = gun_of(world, item) else {
        return Ok(());
    };
    let content = &world.content;
    let name = |id: ItemId| Some(content.item(world.items.get(id)?.def)?.id.as_str());
    // Leaving with it: itself and what is mounted on it.
    let going = |id: ItemId| id == item || holds(&world.items, item, id);
    let Some(own) = name(item) else { return Ok(()) };
    let staying = parts(world, gun).into_iter().filter(|&p| !going(p));
    let needed = staying.into_iter().any(|p| {
        world
            .items
            .get(p)
            .and_then(|i| content.item(i.def)?.attachment())
            .is_some_and(|a| a.requires.iter().any(|r| r == own))
    });
    if needed { Err(Refusal::Needed) } else { Ok(()) }
}

/// Every part mounted on `gun`, however deep.
fn parts(world: &World, gun: ItemId) -> Vec<ItemId> {
    world
        .items
        .iter()
        .filter(|(id, i)| matches!(i.place, Place::Mounted { .. }) && holds(&world.items, gun, *id))
        .map(|(id, _)| id)
        .collect()
}

/// Where `item` goes on `person`'s body as `on` says.
fn wear(
    world: &World,
    person: PersonId,
    item: ItemId,
    def: &ItemDef,
    on: Wear,
) -> Result<Place, Refusal> {
    let to = Place::Worn { person, on };
    if world.items.get(item).is_some_and(|i| i.place == to) {
        return Err(Refusal::Same);
    }
    match on {
        Wear::Dressed | Wear::Band(_)
            if def.worn.as_ref().is_some_and(|w| w.layer == Layer::Band) =>
        {
            let worn = def.worn.as_ref().ok_or(Refusal::NotWorn)?;
            let banded = |part| Place::worn(person, Wear::Band(part));
            let place = world.items.get(item).map(|i| i.place);
            if matches!(place, Some(Place::Worn { person: p, on: Wear::Band(_) }) if p == person) {
                return Err(Refusal::Same);
            }
            // The limb asked, else the first it goes round with none there.
            let limbs: Vec<Part> = worn
                .covers
                .iter()
                .filter_map(|&r| band_part(r))
                .filter(|&p| on == Wear::Dressed || on == Wear::Band(p))
                .collect();
            if limbs.is_empty() {
                return Err(Refusal::NotWorn);
            }
            limbs
                .into_iter()
                .find(|&p| !world.items.iter().any(|(_, i)| i.place == banded(p)))
                .map(banded)
                .ok_or(Refusal::Clash)
        }
        Wear::Dressed => {
            let worn = def.worn.as_ref().ok_or(Refusal::NotWorn)?;
            let clash = world
                .items
                .iter()
                .filter(|(id, i)| *id != item && i.place == to)
                .filter_map(|(_, i)| world.content.item(i.def)?.worn.as_ref())
                .any(|other| worn.clashes(other));
            if clash { Err(Refusal::Clash) } else { Ok(to) }
        }
        Wear::Slung(n) => {
            if def.weapon().is_none() || usize::from(n) >= crate::tasks::WEAPON_SLOTS {
                return Err(Refusal::NotWorn);
            }
            if let Some(holder) = slot_holder(world, person, n).filter(|g| *g != item) {
                // An empty-looking sling whose gun is in the hands is kept
                // for that gun: said as what it is.
                let in_hands = world.items.get(holder).is_some_and(|g| g.place == Place::Hands(person));
                return Err(if in_hands { Refusal::Kept } else { Refusal::Taken });
            }
            Ok(to)
        }
        Wear::Tied(_) | Wear::Palm | Wear::Band(_) => Err(Refusal::NotWorn),
    }
}

/// The segment a band goes round on limb `region`: its upper one.
pub fn band_part(region: Region) -> Option<Part> {
    match region {
        Region::LeftArm => Some(Part::UpperArmL),
        Region::RightArm => Some(Part::UpperArmR),
        Region::LeftLeg => Some(Part::ThighL),
        Region::RightLeg => Some(Part::ThighR),
        _ => None,
    }
}

/// The gun weapon slot `n` of `person`'s holds: slung there, or taken from
/// it into the hands (the sling is then empty to look at and still that
/// gun's: where it goes back to). The one truth for a move's refusal and
/// for how the kit screen names the slot.
pub fn slot_holder(world: &World, person: PersonId, n: u8) -> Option<ItemId> {
    let slung = Place::worn(person, Wear::Slung(n));
    world
        .items
        .iter()
        .find(|(_, i)| i.place == slung)
        .map(|(id, _)| id)
        .or_else(|| {
            let kept = world
                .hands
                .get(person)?
                .weapons
                .get(usize::from(n))
                .copied()
                .flatten()?;
            (world.items.get(kept)?.place == Place::Hands(person)).then_some(kept)
        })
}

/// A heap of `item`'s kind at `cell` of `owner`'s compartment with room
/// for all of it.
fn heap_at(
    world: &World,
    item: ItemId,
    owner: ItemId,
    compartment: u8,
    cell: [u8; 2],
) -> Option<ItemId> {
    let i = world.items.get(item)?;
    let stack = world.content.item(i.def)?.stack?;
    world
        .items
        .iter()
        .find(|(id, h)| {
            *id != item
                && h.def == i.def
                && h.count + i.count <= stack
                && matches!(h.place, Place::Grid { owner: o, compartment: c, cell: at, .. }
                    if o == owner && c == compartment && at == cell)
        })
        .map(|(id, _)| id)
}

/// `item` into the first of `holders` with room: onto a heap of its kind
/// with room for all of it, else the first cell it fits.
fn fill(world: &World, item: ItemId, holders: &[ItemId]) -> Result<Plan, Refusal> {
    let i = world.items.get(item).ok_or(Refusal::Gone)?;
    heaped(world, i.def, i.count, item, Some(item), holders)
}

/// `count` of `def` (all of `item`, or split off it: `moving` none) into
/// the first of `holders` with room: onto a heap of its kind other than
/// `item` with room for them, else the first cell they fit.
fn heaped(
    world: &World,
    def: DefId,
    count: u32,
    item: ItemId,
    moving: Option<ItemId>,
    holders: &[ItemId],
) -> Result<Plan, Refusal> {
    if let Some(stack) = world.content.item(def).and_then(|d| d.stack) {
        let heap = world.items.iter().find(|(id, h)| {
            *id != item
                && h.def == def
                && h.count + count <= stack
                && matches!(h.place, Place::Grid { owner, .. } if holders.contains(&owner))
        });
        if let Some((onto, h)) = heap {
            return Ok(Plan {
                to: h.place,
                onto: Some(onto),
            });
        }
    }
    let to = room(&world.content, &world.items, def, moving, holders).ok_or(Refusal::Full)?;
    Ok(Plan { to, onto: None })
}

/// What `person` wears that holds things.
fn holders(world: &World, person: PersonId) -> Vec<ItemId> {
    super::worn(&world.items, person, Wear::Dressed).collect()
}

/// `item` into `person`'s own kit as a pick-up means it.
fn stow(world: &World, person: PersonId, item: ItemId, def: &ItemDef) -> Result<Plan, Refusal> {
    let place = world
        .items
        .get(item)
        .map(|i| i.place)
        .ok_or(Refusal::Gone)?;
    let mine = carrier(&world.items, place) == Some(person) && place != Place::Hands(person);
    if !mine {
        if def.weapon().is_some() {
            let free = (0..crate::tasks::WEAPON_SLOTS as u8)
                .find(|&n| slot_holder(world, person, n).is_none());
            if let Some(n) = free {
                return Ok(Plan {
                    to: Place::worn(person, Wear::Slung(n)),
                    onto: None,
                });
            }
        }
        // A band picked up is pocketed: put on only by asking.
        let band = def.worn.as_ref().is_some_and(|w| w.layer == Layer::Band);
        if !band && let Ok(to) = wear(world, person, item, def, Wear::Dressed) {
            return Ok(Plan { to, onto: None });
        }
    }
    fill(world, item, &holders(world, person))
}

/// Where `item` mounts on socket `slot` of `parent`.
fn mount(
    world: &World,
    item: ItemId,
    def: &ItemDef,
    parent: ItemId,
    slot: u16,
) -> Result<Place, Refusal> {
    let content = &world.content;
    let socket = sockets(world, parent)
        .into_iter()
        .find(|s| s.slot == slot)
        .ok_or(Refusal::WrongInterface)?;
    match socket.takes {
        Takes::Plate if def.category() == Category::Insert => {}
        Takes::Tag(tag) => {
            let a = def
                .attachment()
                .filter(|a| a.mount == tag)
                .ok_or(Refusal::WrongInterface)?;
            let gun = gun_of(world, parent);
            let cartridge = gun
                .and_then(|g| content.item(world.items.get(g)?.def)?.weapon())
                .map(|w| w.cartridge.as_str());
            if let (Some(want), Some(have)) = (a.cartridge.as_deref(), cartridge)
                && want != have
            {
                return Err(Refusal::WrongCartridge);
            }
            let on: Vec<DefId> = gun
                .map(|g| parts(world, g))
                .unwrap_or_default()
                .into_iter()
                .filter(|&p| p != item && !holds(&world.items, item, p))
                .filter_map(|p| world.items.get(p).map(|i| i.def))
                .collect();
            let names: Vec<&str> = on
                .iter()
                .filter_map(|&d| content.item(d).map(|d| d.id.as_str()))
                .collect();
            let excluded_by = on.iter().any(|&d| {
                content
                    .item(d)
                    .and_then(ItemDef::attachment)
                    .is_some_and(|o| o.excludes.contains(&def.id))
            });
            if excluded_by || a.excludes.iter().any(|x| names.contains(&x.as_str())) {
                return Err(Refusal::Excluded);
            }
            if !a.requires.iter().all(|r| names.contains(&r.as_str())) {
                return Err(Refusal::Requires);
            }
        }
        Takes::Plate => return Err(Refusal::WrongInterface),
    }
    match socket.on {
        Some(on) if on == item => Err(Refusal::Same),
        Some(_) => Err(Refusal::Taken),
        None => Ok(Place::Mounted { parent, slot }),
    }
}

/// Plans move `m` for `person` now and applies it once: the item moved
/// (or joined to its heap), its matter made or let go of, the armour it
/// takes off or puts on laid, the guns it leaves and joins assembled
/// again.
pub fn apply(world: &mut World, person: PersonId, m: Move) -> Result<Plan, Refusal> {
    let plan = plan(world, person, m)?;
    let item = m.item;
    match m.to {
        To::Unload => {
            unload(world, person, item);
            return Ok(plan);
        }
        To::Half => {
            split(world, item, plan);
            return Ok(plan);
        }
        _ => {}
    }
    let guns_before = gun_of(world, item).filter(|&g| g != item);
    let body = world.items.get_mut(item).and_then(|i| i.body.take());
    if let Some(body) = body {
        world.physics.remove(body);
    }
    match plan.onto {
        Some(onto) => {
            let count = world.items.remove(item).map_or(0, |i| i.count);
            if let Some(h) = world.items.get_mut(onto) {
                h.count += count;
            }
        }
        None => super::put(&mut world.items, item, plan.to),
    }
    tidy_slots(world, item);
    if let Place::Worn {
        on: Wear::Slung(n), ..
    } = plan.to
    {
        let kept = world.hands.of.entry(person).or_default();
        if let Some(s) = kept.weapons.get_mut(usize::from(n)) {
            *s = Some(item);
        }
    }
    // Bind newly picked-up medical supplies and grenades to a free quick slot
    // (or one whose previous item kind is exhausted) so 4..0 works without Tab.
    if super::carrier(&world.items, plan.to) == Some(person)
        && let Some(def) = world.items.get(plan.onto.unwrap_or(item)).map(|i| i.def)
        && matches!(
            world.content.item(def).map(|d| d.category()),
            Some(Category::Medical | Category::Grenade)
        )
    {
        let already = world
            .hands
            .get(person)
            .is_some_and(|k| k.quick.contains(&Some(def)));
        if !already {
            let existing = world
                .hands
                .get(person)
                .map(|k| k.quick)
                .unwrap_or_default();
            let free = existing.iter().position(Option::is_none).or_else(|| {
                existing.iter().position(|q| {
                    q.is_some_and(|d| super::first_stowed(&world.items, person, d).is_none())
                })
            });
            if let Some(idx) = free
                && let Some(slot) = world.hands.of.entry(person).or_default().quick.get_mut(idx)
            {
                *slot = Some(def);
            }
        }
    }
    if matches!(plan.to, Place::Ground(_)) && plan.onto.is_none() {
        lay_loose(world, person, item);
    }
    let guns_after = gun_of(world, item).filter(|&g| g != item);
    for gun in [guns_before, guns_after].into_iter().flatten() {
        crate::weapon::reassemble(world, gun);
    }
    Ok(plan)
}

/// Every weapon slot that names `item` let go of where the gun is no
/// longer its own (slung there, or in its person's hands).
fn tidy_slots(world: &mut World, item: ItemId) {
    let place = world.items.get(item).map(|i| i.place);
    for (person, kept) in &mut world.hands.of {
        for (n, slot) in (0u8..).zip(kept.weapons.iter_mut()) {
            let own = place == Some(Place::Hands(*person))
                || place == Some(Place::worn(*person, Wear::Slung(n)));
            if *slot == Some(item) && !own {
                *slot = None;
            }
        }
    }
}

/// From the hands, ahead of the feet. Shared with drop previews.
pub(crate) fn release_point(p: &crate::body::Person) -> Vec3 {
    let ahead = Vec2::from_angle(p.facing) * 0.4;
    p.at + ahead.extend(0.9)
}

/// `item`, let go by `person`, made matter falling loose from its hands.
pub fn lay_loose(world: &mut World, person: PersonId, item: ItemId) {
    let Some(p) = world.people.get(person) else {
        return;
    };
    lay_at(world, person, item, release_point(p));
}

/// A loose item starts here; a toss starts closer in than a drop so the
/// first step of its flight also has to clear the scenery.
pub(crate) fn lay_at(world: &mut World, person: PersonId, item: ItemId, from: Vec3) {
    let Some(p) = world.people.get(person) else {
        return;
    };
    // Of its bearer's group: what it lets fall as it falls never meets it.
    let group = p
        .pool
        .and_then(|b| b.first().copied())
        .map_or(0, |b| world.physics.filter(b).group);
    let pose = voxphys::matter::Pose::new(from, glam::Quat::from_rotation_z(p.facing));
    let parked = world.items.get_mut(item).and_then(|i| i.parked.take());
    let body = match parked {
        Some(body) => {
            world.physics.set_pose(body, pose);
            world.physics.set_kind(body, Kind::Dynamic);
            body
        }
        None => {
            let Some(object) = made(world, item) else {
                return;
            };
            world.physics.add(object, pose, Kind::Dynamic)
        }
    };
    loose(world, item, body, group, from.with_z(0.0));
    tidy_slots(world, item);
}

/// Realize a newly placed item's matter just above its ground position.
pub(crate) fn on_ground(world: &mut World, item: ItemId) -> Result<(), String> {
    let Some(at) = position(world, item) else {
        return Err("Missing ground placement".into());
    };
    let object = made(world, item).ok_or("Could not make ground item")?;
    let pose = voxphys::matter::Pose::new(at + Vec3::Z * 0.09, glam::Quat::IDENTITY);
    let body = world.physics.add(object, pose, Kind::Dynamic);
    loose(world, item, body, 0, at);
    Ok(())
}

fn loose(world: &mut World, item: ItemId, body: voxphys::BodyId, group: i32, at: Vec3) {
    world.physics.set_filter(
        body,
        Filter {
            category: LOOSE,
            mask: STILL | LOOSE,
            group,
        },
    );
    if let Some(i) = world.items.get_mut(item) {
        i.place = Place::Ground(at);
        i.body = Some(body);
    }
}

/// `item`'s matter (`model::made`), of its assembly's mass if it is a gun's.
fn made(world: &mut World, item: ItemId) -> Option<voxphys::matter::Object> {
    let content = world.content.clone();
    let i = world.items.get(item)?;
    let def = content.item(i.def)?;
    if def.furniture().is_some() {
        return crate::home::object((&*content, world.physics.materials_mut()), def);
    }
    let kg = if def.provision().is_some() {
        i.mass_kg(&content)
    } else {
        crate::weapon::assembly(world, item).map_or(def.mass_kg, |a| a.mass_kg)
    };
    let matter = (&*content, world.physics.materials_mut());
    super::model::made(matter, &world.items, item, kg)
}

/// Gun `item`'s body made now and parked under the world (kept till it is
/// let go of): its first contact finds its fields made.
pub fn park(world: &mut World, item: ItemId) {
    let Some(object) = made(world, item) else {
        return;
    };
    let pose = voxphys::matter::Pose::new(glam::Vec3::new(0.0, 0.0, -60.0), glam::Quat::IDENTITY);
    let body = world.physics.add(object, pose, Kind::Kinematic);
    world.physics.set_filter(
        body,
        Filter {
            category: LOOSE,
            mask: 0,
            group: 0,
        },
    );
    world.physics.make_whole(body);
    if let Some(i) = world.items.get_mut(item) {
        i.parked = Some(body);
    }
}

/// The mass `person` carries (kg): everything on it, however deep, with
/// the rounds in it; but the armour laid on its body, whose matter is the
/// body's own mass.
pub fn load_kg(world: &World, person: PersonId) -> f32 {
    let content = &world.content;
    let kg = |d: DefId| content.item(d).map_or(0.0, |d| d.mass_kg);
    world
        .items
        .iter()
        .filter(|(_, i)| carrier(&world.items, i.place) == Some(person))
        .map(|(_, i)| i.mass_kg(content) + i.rounds.iter().map(|&r| kg(r)).sum::<f32>())
        .sum()
}

/// The share of its pace `person` keeps under what it carries: a body of
/// limited force moves more mass slower, a move over a set way under a
/// set force taking sqrt(2dm/F), so it keeps sqrt(m / (m + load)).
pub fn pace(world: &World, person: PersonId) -> f32 {
    let own = world.content.people.ragdoll.body_kg;
    let rested = world.people.get(person).map_or(1.0, |p| p.needs.pace());
    rested * (own / (own + load_kg(world, person))).sqrt()
}

/// `item`'s rounds out into `person`'s kit as loose heaps of each kind
/// (each heap as big as the kind heaps), at its feet what finds no room.
fn unload(world: &mut World, person: PersonId, item: ItemId) {
    let Some(rounds) = world
        .items
        .get_mut(item)
        .map(|i| std::mem::take(&mut i.rounds))
    else {
        return;
    };
    let mut kinds: Vec<(DefId, u32)> = Vec::new();
    for round in rounds {
        match kinds.iter_mut().find(|(d, _)| *d == round) {
            Some((_, n)) => *n += 1,
            None => kinds.push((round, 1)),
        }
    }
    let at = world.people.get(person).map_or(Vec3::ZERO, |p| p.at);
    for (def, mut left) in kinds {
        let stack = world
            .content
            .item(def)
            .and_then(|d| d.stack)
            .unwrap_or(1)
            .max(1);
        while left > 0 {
            let mut heap = super::Item::new(def, Place::Ground(at));
            heap.count = left.min(stack);
            left -= heap.count;
            let new = world.items.insert(heap);
            if apply(
                world,
                person,
                Move {
                    item: new,
                    to: To::Stow,
                },
            )
            .is_err()
            {
                lay_loose(world, person, new);
            }
        }
    }
}

/// Half of heap `item` split off to where `plan` says (onto a heap there,
/// or a new heap in its room).
fn split(world: &mut World, item: ItemId, plan: Plan) {
    let Some(i) = world.items.get_mut(item) else {
        return;
    };
    let half = i.count / 2;
    i.count -= half;
    let def = i.def;
    match plan.onto.and_then(|onto| world.items.get_mut(onto)) {
        Some(heap) => heap.count += half,
        None => {
            let mut heap = super::Item::new(def, plan.to);
            heap.count = half;
            world.items.insert(heap);
        }
    }
}

/// Where `item` (of `def`) lands put at grid place `to`: onto a heap of
/// its kind there with room for it, else at that cell if it fits.
fn at_cell(
    world: &World,
    item: ItemId,
    def: &ItemDef,
    (owner, compartment, cell, turned): (ItemId, u8, [u8; 2], bool),
) -> Result<Plan, Refusal> {
    let to = Place::Grid {
        owner,
        compartment,
        cell,
        turned,
    };
    let holder = world.def(owner);
    let c = holder
        .and_then(ItemDef::container)
        .ok_or(Refusal::NotAContainer)?;
    let room = c
        .compartments
        .get(usize::from(compartment))
        .ok_or(Refusal::NotAccepted)?;
    if !room.takes(def.category()) {
        return Err(Refusal::NotAccepted);
    }
    if world.items.get(item).is_some_and(|i| i.place == to) {
        return Err(Refusal::Same);
    }
    if let Some(onto) = heap_at(world, item, owner, compartment, cell) {
        return Ok(Plan {
            to,
            onto: Some(onto),
        });
    }
    let taken = taken(&world.content, &world.items, owner, compartment, Some(item));
    if !grid::fits((room.w, room.h), &taken, cell, lies(def, turned)) {
        return Err(Refusal::DoesNotFit);
    }
    Ok(Plan { to, onto: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::Item;

    #[test]
    fn a_partition_blocks_discovery_and_transfer_even_within_reach() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = std::sync::Arc::new(crate::Content::load(&data).unwrap());
        let concrete = content.materials.id("concrete").unwrap();
        let mut wall = voxphys::matter::Object::new(crate::map::VOXEL_M);
        for y in -8..=8 {
            for z in 0..48 {
                wall.set(
                    glam::IVec3::new(0, y, z),
                    Some(voxphys::matter::Voxel::new(concrete, 0)),
                );
            }
        }
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (voxphys::Owner::Still, wall),
        );
        let mut world = World::new(content, physics);
        let at = Vec3::X * 0.65;
        let me = crate::body::spawn(&mut world, -at, 0.0);
        let them = crate::body::spawn(&mut world, at, 0.0);
        world.people.get_mut(them).unwrap().health.down = true;
        let bandage = world.content.item_id("med.bandage").unwrap();
        let loose = world.items.insert(Item::new(bandage, Place::Ground(at)));
        let held = world.items.insert(Item::new(bandage, Place::Hands(them)));
        let cabinet = world.content.item_id("container.cabinet").unwrap();
        let owner = world.items.insert(Item::new(
            cabinet,
            Place::Fixture {
                at: at.with_z(0.85),
                half: Vec2::splat(0.2),
            },
        ));
        let shelf = room(&world.content, &world.items, bandage, None, &[owner]).unwrap();
        let inside = world.items.insert(Item::new(bandage, shelf));
        for clear in [false, true] {
            if clear {
                world.people.get_mut(me).unwrap().at = at + Vec3::Y;
            }
            let r = reach(&world, me);
            assert_eq!(r.ground.contains(&loose), clear);
            assert_eq!(r.bodies.contains(&them), clear);
            assert_eq!(r.fixtures.contains(&owner), clear);
            for item in [loose, held, inside] {
                let result = plan(
                    &world,
                    me,
                    Move {
                        item,
                        to: To::Hands,
                    },
                );
                if clear {
                    assert!(result.is_ok(), "{result:?}");
                } else {
                    assert_eq!(result.unwrap_err(), Refusal::OutOfReach);
                }
            }
        }
    }
}
