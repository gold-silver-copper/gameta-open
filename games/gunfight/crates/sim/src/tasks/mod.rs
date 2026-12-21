//! The hands' tasks: what a person's `Act` begins, each on its own clock
//! (`tasks.ron`, the item's own times), one at a time, the next waiting
//! its turn. A gun fires only with the hands free of a task. The player's
//! keys and a bot's mind write the same acts.
//!
//! - **Reload** (`Act::Reload`): a magazine change as the support hand
//!   does it, each step at its share of the clock: the old magazine out of
//!   the well (an emergency lets it drop free; a tactical one keeps it in
//!   the hand), at the pouch (the old one stowed, the fullest that fits
//!   taken), the fresh one home, and an empty chamber fed as the bolt goes
//!   forward. A gun loaded by hand takes loose rounds one at a time until
//!   it is full, out of rounds, or the trigger is pulled.
//! - **Rack** (`Act::Rack`): the action worked by hand, a live round
//!   thrown out of the port, the next fed.
//! - **Fire mode** (`Act::FireMode`): the selector to its next mode.
//! - **Slots** (`Act::Slot`): 1 to 3 the guns slung in their weapon slots,
//!   4 to 10 an item kind each, taken from the pouch; what was in the
//!   hands put away first. **Put away** (`Act::PutAway`) empties the hands.
//! - **Treatment** (`treat`): a medical item in the hands is worked while
//!   its key is held (`Intent::use_held`).
//! - **Kick** (`Act::Kick`): the leg drawn back, out and back on the
//!   kick's own clock, the foot landing at its share of it (`body::kick`).
//! - **Throw**: a grenade in the hands, its trigger pulled, the arm drawn
//!   back for longer the harder the throw (`throw_least_s` to
//!   `throw_most_s`), then let go (`weapon::throw`).

pub mod pose;
pub mod treat;

use std::collections::BTreeMap;

use serde::Deserialize;

/// The shares of a magazine change's clock at which its steps happen.
const RELOAD_MARKS: [f32; 4] = [0.2, 0.55, 0.85, 1.0];

use crate::event::Handling;
use crate::{
    body::Condition,
    content::items::{Category, MagazineKind},
    ids::{DefId, ItemId, PersonId},
    intent::Act,
    items::{self, Place, Wear},
    world::{STEP_S, World},
};

/// `tasks.ron`: how long the tasks take whose time is not an item's (s).
#[derive(Debug, Clone, Deserialize)]
pub struct Timings {
    /// A gun drawn from its sling, and one slung.
    pub draw_s: f32,
    pub sling_s: f32,
    /// An item taken from its pouch into the hands, and put back.
    pub ready_s: f32,
    pub put_away_s: f32,
    /// The selector to the next mode.
    pub fire_mode_s: f32,
    /// An item carried by the hand from one place to another (the
    /// inventory), and one picked up off the floor (a stoop).
    pub move_s: f32,
    pub pick_up_s: f32,
    /// A magazine changed: kept, and let drop free; the action worked by
    /// hand.
    pub reload_s: f32,
    pub emergency_reload_s: f32,
    pub rack_s: f32,
    /// A belt changed, cover and all; the extra time a drum takes.
    pub belt_reload_s: f32,
    pub drum_more_s: f32,
    /// A grenade's arm drawn back: for the gentlest throw, and the
    /// hardest an arm throws.
    pub throw_least_s: f32,
    pub throw_most_s: f32,
}

impl Timings {
    pub(crate) fn problem(&self) -> Option<String> {
        let all = [
            self.draw_s,
            self.sling_s,
            self.ready_s,
            self.put_away_s,
            self.fire_mode_s,
            self.move_s,
            self.pick_up_s,
            self.reload_s,
            self.emergency_reload_s,
            self.rack_s,
            self.belt_reload_s,
            self.drum_more_s,
            self.throw_least_s,
            self.throw_most_s,
        ];
        all.iter()
            .any(|t| !(t.is_finite() && *t > 0.0))
            .then(|| "every time above 0".into())
    }
}

/// Weapon slots (keys 1 to 3) and quick slots (keys 4 to 0).
pub const WEAPON_SLOTS: usize = 3;
pub const QUICK_SLOTS: usize = 7;

/// Every person's hands: their tasks and the keys bound.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Hands {
    pub of: BTreeMap<PersonId, Kept>,
}

impl Hands {
    pub fn get(&self, person: PersonId) -> Option<&Kept> {
        self.of.get(&person)
    }

    fn get_mut(&mut self, person: PersonId) -> &mut Kept {
        self.of.entry(person).or_default()
    }
}

/// A person's hands: the guns in its weapon slots, the item kind on each
/// quick key, the task under way and those waiting, the weapon slot last
/// in the hands (what comes back after a treatment).
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Kept {
    pub weapons: [Option<ItemId>; WEAPON_SLOTS],
    pub quick: [Option<DefId>; QUICK_SLOTS],
    pub doing: Option<Doing>,
    pub next: Vec<Task>,
    pub last_weapon: u8,
}

/// A task under way: what, how far along (s) of how long, and how many of
/// its steps are done.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Doing {
    pub task: Task,
    pub elapsed_s: f32,
    pub duration_s: f32,
    pub done: u8,
}

impl Doing {
    /// How far along it is, 0 to 1.
    pub fn progress(&self) -> f32 {
        (self.elapsed_s / self.duration_s.max(1e-3)).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Task {
    Reload {
        emergency: bool,
    },
    /// One loose round into a gun loaded by hand, then the next.
    LoadRound,
    Rack,
    FireMode,
    /// An item taken into the hands from its sling or pouch.
    Take(ItemId),
    /// What is in the hands put where it is kept.
    PutAway,
    /// A medical item worked while its key is held.
    Treat,
    /// An item carried by the hand to another place, the move done when
    /// the hand gets there (planned again then).
    Move(items::Move),
    /// A kick (`body::kick`).
    Kick,
    /// A grenade in the hands, the arm drawn back to throw it.
    Throw(ItemId),
    /// Cast a held item as loose matter, without using it.
    Toss(ItemId),
    /// A single short swing, or an empty-handed shove.
    Melee,
}

impl Task {
    /// What it is called on the screen.
    pub fn name(self) -> &'static str {
        match self {
            Task::Reload { emergency: false } => "RELOAD",
            Task::Reload { emergency: true } => "EMERGENCY RELOAD",
            Task::LoadRound => "LOADING",
            Task::Rack => "RACK",
            Task::FireMode => "SELECTOR",
            Task::Take(_) => "DRAW",
            Task::PutAway => "PUT AWAY",
            Task::Treat => "TREATING",
            Task::Move(m) => match m.to {
                items::To::Stow => "PICK UP",
                items::To::Ground => "DROP",
                items::To::Unload => "UNLOAD",
                items::To::Half => "SPLIT",
                items::To::Hands
                | items::To::Worn(_)
                | items::To::Grid { .. }
                | items::To::Into(_)
                | items::To::Mounted { .. }
                | items::To::Fed(_) => "MOVE",
            },
            Task::Kick => "KICK",
            Task::Throw(_) | Task::Toss(_) => "THROW",
            Task::Melee => "MELEE",
        }
    }
}

/// `person`'s keys bound from what it has: `gun` in weapon slot 1, and
/// on the quick keys the medical kinds it carries, then a grenade.
pub fn bind(world: &mut World, person: PersonId, gun: ItemId, slung: &[ItemId]) {
    let content = world.content.clone();
    let mut quick: Vec<DefId> = Vec::new();
    for category in [Category::Medical, Category::Grenade] {
        for (_, item) in items::stowed(&world.items, person) {
            let of = content.item(item.def).map(|d| d.category());
            if of == Some(category) && !quick.contains(&item.def) {
                quick.push(item.def);
            }
        }
    }
    let kept = world.hands.get_mut(person);
    kept.weapons = [Some(gun), slung.first().copied(), slung.get(1).copied()];
    for (key, def) in kept
        .quick
        .iter_mut()
        .zip(quick.into_iter().map(Some).chain(std::iter::repeat(None)))
    {
        *key = def;
    }
}

pub use pose::{hands as hand_places, lowered};

/// Whether `person`'s hands are busy with a task (its gun won't fire).
pub fn busy(world: &World, person: PersonId) -> bool {
    world
        .hands
        .get(person)
        .is_some_and(|k| k.doing.is_some() || !k.next.is_empty())
}

/// The task `person`'s hands are at, if any.
pub fn doing(world: &World, person: PersonId) -> Option<Doing> {
    world.hands.get(person)?.doing
}

/// The hands stage: each person's act begins its tasks, and the tasks
/// under way go on by a step.
pub fn hands(world: &mut World) {
    let ids: Vec<PersonId> = world.people.iter().map(|(id, _)| id).collect();
    for person in ids {
        let Some(p) = world.people.get(person) else {
            continue;
        };
        let up = p.condition() == Condition::Up;
        let (act, use_held, trigger) = (p.intent.act, p.intent.use_held, p.intent.trigger);
        let hit = p.health.hit_at == world.steps.checked_sub(1);
        // Fallen or hit, the hands let go: the task stops and what is in
        // the support hand falls.
        if !up || hit {
            let k = world.hands.get_mut(person);
            // A released item is independent of its thrower. Keep only
            // its flight clock until the first contact or landing.
            k.doing = k
                .doing
                .filter(|d| matches!(d.task, Task::Toss(_)) && d.done == 1);
            k.next.clear();
            drop_palm(world, person);
            if !up {
                go_on(world, person, false);
            }
        }
        if !up {
            continue;
        }
        // An act is begun once: a bot's intent stands between its thoughts
        // (but `Interact`, which the doors read after the hands).
        if let Some(p) = world.people.get_mut(person)
            && p.intent.act.is_some_and(|a| a != Act::Interact)
        {
            p.intent.act = None;
        }
        if let Some(act) = act {
            begin(world, person, act);
        }
        treat::follow(world, person, use_held);
        // A gun loaded by hand stops loading when the trigger is pulled.
        if trigger {
            let k = world.hands.get_mut(person);
            if k.doing.is_some_and(|d| d.task == Task::LoadRound) {
                k.doing = None;
            }
        }
        // A grenade in the hands, its trigger pulled: the pin comes out and
        // the arm draws back.
        if trigger
            && !busy(world, person)
            && let Some(g) = items::in_hands(&world.items, person)
                .filter(|&g| crate::weapon::throw::is_grenade(world, g))
        {
            handled(world, person, Handling::PinPull);
            world.hands.get_mut(person).next = vec![Task::Throw(g)];
        }
        go_on(world, person, use_held);
    }
}

/// Queue a manual rack after firing a pump shotgun, unless the hands are
/// already busy or have another task queued.
pub(crate) fn queue_rack(world: &mut World, person: PersonId) {
    let k = world.hands.get_mut(person);
    if k.doing.is_none() && k.next.is_empty() {
        k.next.push(Task::Rack);
    }
}

/// The tasks `act` asks for, queued; none when the hands can't do it now.
fn begin(world: &mut World, person: PersonId, act: Act) {
    let held = items::in_hands(&world.items, person);
    let gun = held.filter(|&h| crate::weapon::is_gun(world, h));
    let queue: Vec<Task> = match act {
        Act::Reload { emergency } => match gun {
            Some(g)
                if crate::weapon::takes_magazine(world, g)
                    && fresh_magazine(world, person, g).is_some() =>
            {
                vec![Task::Reload { emergency }]
            }
            // No magazine to change to: loose rounds pressed into the one
            // seated, or the gun's own.
            Some(g)
                if loose_round(world, person, g).is_some()
                    && room_for_round(world, g).is_some() =>
            {
                vec![Task::LoadRound]
            }
            _ => Vec::new(),
        },
        Act::Rack => Vec::from_iter(gun.map(|_| Task::Rack)),
        Act::FireMode => Vec::from_iter(gun.map(|_| Task::FireMode)),
        Act::Slot(n) => slot(world, person, n, held),
        Act::PutAway => Vec::from_iter(held.map(|_| Task::PutAway)),
        Act::Move(m) => moving(world, person, m),
        Act::Kick => vec![Task::Kick],
        Act::Melee => vec![Task::Melee],
        Act::Throw => Vec::from_iter(held.map(Task::Toss)),
        Act::Torch => {
            if let Some(p) = world.people.get_mut(person) {
                p.torch = !p.torch;
            }
            handled(world, person, Handling::Selector);
            Vec::new()
        }
        // Work what is in front: pick up what lies nearest the aim (a door
        // is the doors' own).
        Act::Interact => items::under_hand(world, person)
            .map(|item| pick_up(world, person, item))
            .unwrap_or_default(),
    };
    if queue.is_empty() {
        return;
    }
    let k = world.hands.get_mut(person);
    // The same act again while it is under way (an intent that stands)
    // begins nothing more.
    if let [task] = queue.as_slice()
        && k.doing.is_some_and(|d| d.task == *task)
    {
        return;
    }
    // Once a tossed item has left the hands (`done >= 1`), any new act (picking up
    // another gun, drawing a weapon slot, reloading) interrupts the flight follow-through
    // immediately so disposing of extra guns feels snappy.
    if k.doing
        .is_some_and(|d| matches!(d.task, Task::Toss(_)) && d.done >= 1)
    {
        k.doing = None;
    }
    // A new act takes over from what waits; the task under way finishes.
    k.next = queue;
}

/// What key `n` asks for: its gun or its kind of item taken in hand,
/// what is held put away first; the same key again with it held, nothing.
fn slot(world: &mut World, person: PersonId, n: u8, held: Option<ItemId>) -> Vec<Task> {
    let Some(kept) = world.hands.get(person) else {
        return Vec::new();
    };
    let index = usize::from(n.saturating_sub(1));
    let wanted = if index < WEAPON_SLOTS {
        kept.weapons.get(index).copied().flatten()
    } else {
        let def = kept.quick.get(index - WEAPON_SLOTS).copied().flatten();
        let in_hand = held.and_then(|h| world.items.get(h)).map(|i| i.def);
        if def.is_some() && def == in_hand {
            return Vec::new();
        }
        def.and_then(|d| items::first_stowed(&world.items, person, d))
    };
    let Some(item) = wanted.filter(|w| Some(*w) != held) else {
        return Vec::new();
    };
    let mut queue = Vec::new();
    if held.is_some() {
        queue.push(Task::PutAway);
    }
    queue.push(Task::Take(item));
    queue
}

/// Move `m` as a task, when it can be done now.
fn moving(world: &World, person: PersonId, m: items::Move) -> Vec<Task> {
    items::plan(world, person, m)
        .map(|_| vec![Task::Move(m)])
        .unwrap_or_default()
}

/// `item` off the floor into `person`'s kit, or into its hands where the
/// kit has no room for it.
fn pick_up(world: &World, person: PersonId, item: ItemId) -> Vec<Task> {
    let to = |to| moving(world, person, items::Move { item, to });
    let stow = to(items::To::Stow);
    if stow.is_empty() {
        to(items::To::Hands)
    } else {
        stow
    }
}

/// How long `task` takes `person`, as it begins.
fn duration(world: &World, person: PersonId, task: Task) -> f32 {
    let t = &world.content.tasks;
    let gun = items::in_hands(&world.items, person);
    let gun_def = gun.and_then(|g| world.def(g));
    let seconds = match task {
        Task::Reload { emergency } => {
            // A box's time; a drum's or a belt's as the feed takes it.
            let feed = gun
                .and_then(|g| {
                    items::fed(&world.items, g).or_else(|| fresh_magazine(world, person, g))
                })
                .and_then(|m| world.def(m)?.magazine())
                .map(|m| m.kind);
            let box_s = if emergency {
                t.emergency_reload_s
            } else {
                t.reload_s
            };
            match feed {
                Some(MagazineKind::Belt) => t.belt_reload_s,
                Some(MagazineKind::Drum) => box_s + t.drum_more_s,
                _ => box_s,
            }
        }
        Task::Rack => t.rack_s + gun.map_or(0.0, |g| crate::weapon::service_s(world, g)),
        Task::LoadRound => {
            let seated = gun
                .and_then(|g| items::fed(&world.items, g))
                .and_then(|m| world.items.get(m));
            let magazine = seated.and_then(|m| world.content.item(m.def)?.magazine());
            magazine
                .map(|m| m.load_round_time_s)
                .or_else(|| {
                    gun_def
                        .and_then(|d| d.weapon())
                        .map(|w| w.load_round_time_s)
                })
                .unwrap_or(0.0)
        }
        Task::FireMode => t.fire_mode_s,
        Task::Take(item) => match world.items.get(item).map(|i| i.place) {
            Some(Place::Worn {
                on: Wear::Slung(_), ..
            }) => t.draw_s,
            _ => t.ready_s,
        },
        Task::PutAway => {
            if gun.is_some_and(|g| crate::weapon::is_gun(world, g)) {
                t.sling_s
            } else {
                t.put_away_s
            }
        }
        // Worked while held; its own clock is the item's (`treat`).
        Task::Treat => f32::INFINITY,
        Task::Move(m) => match world.items.get(m.item).map(|i| i.place) {
            Some(Place::Ground(_)) => t.pick_up_s,
            _ => t.move_s,
        },
        Task::Kick => world.content.people.kick.time_s,
        Task::Melee => 0.42,
        Task::Toss(_) => crate::brawl::TOSS_S,
        Task::Throw(_) => {
            let s = crate::weapon::throw::strength(world, person);
            t.throw_least_s + (t.throw_most_s - t.throw_least_s) * s
        }
    };
    if matches!(task, Task::Reload { .. } | Task::Rack | Task::LoadRound) {
        seconds * (1.0 + 0.75 * world.people.get(person).map_or(0.0, |p| p.health.arms()))
    } else {
        seconds
    }
}

/// `person`'s task under way goes on by a step (the next begun when the
/// hands are free), each of its steps done at its share of the clock.
fn go_on(world: &mut World, person: PersonId, use_held: bool) {
    let k = world.hands.get_mut(person);
    if k.doing.is_none() && !k.next.is_empty() {
        let task = k.next.remove(0);
        let duration_s = duration(world, person, task);
        let k = world.hands.get_mut(person);
        k.doing = Some(Doing {
            task,
            elapsed_s: 0.0,
            duration_s,
            done: 0,
        });
    }
    let Some(mut d) = world.hands.get_mut(person).doing else {
        return;
    };
    d.elapsed_s += STEP_S;
    let finished = match d.task {
        Task::Reload { emergency } => reload(world, person, &mut d, emergency),
        Task::Treat => treat::work(world, person, use_held, &mut d),
        Task::Kick => kick(world, person, &mut d),
        Task::Melee => {
            if d.done == 0 && d.progress() >= crate::brawl::CONTACT {
                d.done = 1;
                crate::brawl::swing(world, person);
            }
            d.elapsed_s >= d.duration_s
        }
        Task::Toss(item) => crate::brawl::toss(world, person, item, &mut d),
        _ => {
            if d.elapsed_s >= d.duration_s {
                // The hands free as it is done (a move checks they are).
                world.hands.get_mut(person).doing = None;
                finish(world, person, d.task);
                true
            } else {
                false
            }
        }
    };
    world.hands.get_mut(person).doing = (!finished).then_some(d);
}

/// A task done at the end of its clock.
fn finish(world: &mut World, person: PersonId, task: Task) {
    let held = items::in_hands(&world.items, person);
    match task {
        Task::LoadRound => {
            if let Some(g) = held
                && load_round(world, person, g)
                && loose_round(world, person, g).is_some()
            {
                world.hands.get_mut(person).next.insert(0, Task::LoadRound);
            }
        }
        Task::Rack => {
            if let Some(g) = held {
                handled(world, person, Handling::Bolt);
                crate::weapon::rack(world, g);
            }
        }
        Task::FireMode => {
            if let Some(g) = held {
                handled(world, person, Handling::Selector);
                crate::weapon::next_mode(world, g);
            }
        }
        Task::Take(item) => take(world, person, item),
        Task::PutAway => {
            if let Some(h) = held {
                put_away(world, person, h);
            }
        }
        Task::Move(m) => {
            // Refused now (it went, or the room was taken), nothing moves.
            let _ = items::apply(world, person, m);
        }
        // Let go, if it is in the hands still.
        Task::Throw(item) if held == Some(item) => crate::weapon::throw::throw(world, person, item),
        Task::Reload { .. }
        | Task::Treat
        | Task::Kick
        | Task::Throw(_)
        | Task::Toss(_)
        | Task::Melee => {}
    }
}

/// The magazine change's steps, each at its share of the clock: the old
/// one out (let drop free, or kept in the hand), at the pouch (the old one
/// in, the fresh one out), the fresh one home, the hand back on the gun.
/// Whether it is over.
fn reload(world: &mut World, person: PersonId, d: &mut Doing, emergency: bool) -> bool {
    let marks = RELOAD_MARKS.map(|m| m * d.duration_s);
    let Some(gun) = items::in_hands(&world.items, person) else {
        return true;
    };
    while let Some(&mark) = marks.get(usize::from(d.done)) {
        if d.elapsed_s < mark {
            return false;
        }
        let palm = items::worn(&world.items, person, Wear::Palm).next();
        match d.done {
            0 => {
                if let Some(old) = items::fed(&world.items, gun) {
                    handled(world, person, Handling::MagOut);
                    if emergency {
                        // Let drop free: it falls from the well as matter.
                        items::ops::lay_loose(world, person, old);
                    } else {
                        into_palm(world, person, old);
                    }
                }
            }
            1 => {
                // The fresh one out of its pouch, then the old one in (it may
                // take the room the fresh one left); none left, the old one
                // goes back in the gun.
                let Some(fresh) = fresh_magazine(world, person, gun) else {
                    if let Some(old) = palm {
                        seat(world, old, gun);
                    }
                    return true;
                };
                if let Some(old) = palm {
                    put_away(world, person, old);
                }
                into_palm(world, person, fresh);
            }
            2 => {
                if let Some(fresh) = palm {
                    let chamber_empty = world
                        .items
                        .get(gun)
                        .is_some_and(|g| g.rounds.is_empty());
                    handled(world, person, Handling::MagIn);
                    seat(world, fresh, gun);
                    crate::weapon::bolt_home(world, gun);
                    if chamber_empty
                        && world
                            .items
                            .get(gun)
                            .is_some_and(|g| !g.rounds.is_empty())
                    {
                        handled(world, person, Handling::Bolt);
                    }
                }
            }
            _ => return true,
        }
        d.done += 1;
    }
    true
}

/// The kick's clock: the foot lands at its `contact` share. Whether it is
/// over.
fn kick(world: &mut World, person: PersonId, d: &mut Doing) -> bool {
    if d.done == 0 && d.progress() >= world.content.people.kick.contact {
        d.done = 1;
        crate::body::kick::land(world, person);
    }
    d.elapsed_s >= d.duration_s
}

/// `item` taken into `person`'s support hand.
fn into_palm(world: &mut World, person: PersonId, item: ItemId) {
    items::put(&mut world.items, item, Place::worn(person, Wear::Palm));
}

/// Magazine `item` seated in `gun`'s well.
fn seat(world: &mut World, item: ItemId, gun: ItemId) {
    items::put(&mut world.items, item, Place::Fed(gun));
}

/// What is in `person`'s support hand let go: it falls as matter.
fn drop_palm(world: &mut World, person: PersonId) {
    let palm: Vec<ItemId> = items::worn(&world.items, person, Wear::Palm).collect();
    for item in palm {
        items::ops::lay_loose(world, person, item);
    }
}

/// The fullest magazine `person` has stowed that fits `gun`, if any has
/// rounds.
pub fn fresh_magazine(world: &World, person: PersonId, gun: ItemId) -> Option<ItemId> {
    items::stowed(&world.items, person)
        .filter(|(_, i)| !i.rounds.is_empty() && crate::weapon::fits_feed(world, gun, i.def))
        .max_by_key(|(_, i)| i.rounds.len())
        .map(|(id, _)| id)
}

/// A heap of loose rounds `person` has stowed that fit `gun`, if any.
fn loose_round(world: &World, person: PersonId, gun: ItemId) -> Option<ItemId> {
    let cartridge = world.def(gun).and_then(|d| d.weapon());
    let cartridge = &cartridge?.cartridge;
    items::stowed(&world.items, person)
        .find(|(_, i)| {
            i.count > 0
                && world
                    .content
                    .item(i.def)
                    .and_then(|d| d.ammo())
                    .is_some_and(|a| a.cartridge == *cartridge)
        })
        .map(|(id, _)| id)
}

/// One loose round into `gun`'s own magazine, if it has room. Whether
/// one went in.
fn load_round(world: &mut World, person: PersonId, gun: ItemId) -> bool {
    let Some(into) = room_for_round(world, gun) else {
        return false;
    };
    let Some(heap) = loose_round(world, person, gun) else {
        return false;
    };
    let Some(h) = world.items.get_mut(heap) else {
        return false;
    };
    h.count -= 1;
    let (round, empty) = (h.def, h.count == 0);
    if empty {
        world.items.remove(heap);
    }
    if let Some(g) = world.items.get_mut(into) {
        // Under those already in: the one on top is fired first.
        g.rounds.insert(0, round);
    }
    handled(world, person, Handling::RoundIn);
    true
}

/// What a loose round goes into for `gun`, if it has room: its own
/// magazine, or the one seated in it.
fn room_for_round(world: &World, gun: ItemId) -> Option<ItemId> {
    let content = &world.content;
    let into = items::fed(&world.items, gun).unwrap_or(gun);
    let item = world.items.get(into)?;
    let def = content.item(item.def)?;
    let capacity = def
        .magazine()
        .map(|m| m.capacity)
        .or_else(|| def.weapon().map(|w| w.internal_capacity))?;
    (u32::try_from(item.rounds.len()).ok()? < capacity).then_some(into)
}

/// `item` taken into `person`'s hands.
fn take(world: &mut World, person: PersonId, item: ItemId) {
    if items::in_hands(&world.items, person).is_some() {
        return;
    }
    let Some(place) = world.items.get(item).map(|i| i.place) else {
        return;
    };
    if items::carrier(&world.items, place) != Some(person) {
        return;
    }
    items::put(&mut world.items, item, Place::Hands(person));
}

/// `item`, in `person`'s hands, put where it is kept: a gun slung in its
/// weapon slot, anything else stowed where it fits, else dropped.
pub fn put_away(world: &mut World, person: PersonId, item: ItemId) {
    let slot = world
        .hands
        .get(person)
        .and_then(|k| k.weapons.iter().position(|w| *w == Some(item)))
        .and_then(|n| u8::try_from(n).ok());
    if let Some(n) = slot {
        world.hands.get_mut(person).last_weapon = n;
        items::put(&mut world.items, item, Place::worn(person, Wear::Slung(n)));
        return;
    }
    let content = world.content.clone();
    if !items::stow(&content, &mut world.items, person, item) {
        let at = world.people.get(person).map_or(glam::Vec3::ZERO, |p| p.at);
        items::put(&mut world.items, item, Place::Ground(at));
    }
}

/// What a bot's hands should do now (the hook in its mind), as the act
/// it begins and whether it holds its use: treat a wound that bleeds when
/// no foe is in sight, its use held until it is done; work an action not
/// closed on a round; change an empty magazine at once, a low one when no
/// foe is in sight; the gun back in the hands when they hold anything
/// else.
pub fn bot_hands(world: &World, me: PersonId, threatened: bool) -> (Option<Act>, bool) {
    if !world.up(me) || busy(world, me) {
        let treating = doing(world, me).is_some_and(|d| d.task == Task::Treat);
        return (None, treating);
    }
    let bleeding = world.people.get(me).map_or(0.0, |p| p.health.bleed_hp_s());
    let held = items::in_hands(&world.items, me);
    let medical = held
        .and_then(|h| world.def(h))
        .is_some_and(|d| d.medical().is_some());
    if medical && bleeding > 0.0 {
        if treat::usable_in_hand(world, me) {
            return (None, true);
        }
        // A remaining wound may be out of reach of this treatment.
        let armed = world.hands.get(me).is_some_and(|k| k.weapons[0].is_some());
        return (Some(if armed { Act::Slot(1) } else { Act::PutAway }), false);
    }
    if !threatened
        && bleeding > treat::WORTH_HP_S
        && let Some(key) = treat::key_for(world, me)
    {
        return (Some(Act::Slot(key)), true);
    }
    let Some(gun) = held.filter(|&g| crate::weapon::is_gun(world, g)) else {
        return (Some(Act::Slot(1)), false);
    };
    let (ready, in_gun, magazine) = crate::weapon::state(world, gun);
    let act = if !ready && in_gun + magazine > 0 {
        Some(Act::Rack)
    } else if in_gun + magazine == 0 {
        Some(Act::Reload { emergency: true })
    } else if !threatened && crate::weapon::low(world, gun) {
        Some(Act::Reload { emergency: false })
    } else {
        None
    };
    (act, false)
}

/// The gun last in `person`'s hands taken back into them, once the hands
/// are free (after a treatment, a throw).
pub fn rearm(world: &mut World, person: PersonId) {
    let k = world.hands.get_mut(person);
    let gun = k.weapons.get(usize::from(k.last_weapon)).copied().flatten();
    k.next.extend(gun.map(Task::Take));
}

/// The hands at `person`'s gear are heard.
pub(super) fn handled(world: &mut World, person: PersonId, what: Handling) {
    let at = world
        .people
        .get(person)
        .map_or(glam::Vec3::ZERO, |p| p.at + glam::Vec3::Z);
    world.events.push(crate::event::Event::Handled {
        by: person,
        at,
        what,
    });
}

#[cfg(test)]
mod injury_tests {
    use super::*;
    use crate::{body::{self, Part, Wound}, items::Item, weapon};
    use voxphys::{Owner, Physics};
    use voxphys::matter::Object;

    fn patient() -> (World, PersonId) {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = std::sync::Arc::new(crate::Content::load(&data).unwrap());
        let physics = Physics::new(
            content.materials.clone(), content.surfaces.clone(),
            (Owner::Still, Object::new(crate::map::VOXEL_M)),
        );
        let mut w = World::new(content, physics);
        let who = body::spawn(&mut w, glam::Vec3::ZERO, 0.0);
        (w, who)
    }

    #[test]
    fn arm_trauma_spares_self_care_but_costs_reload_time_and_control() {
        let (mut w, who) = patient();
        let (def, gun) = w.content.items().find(|(_, d)| {
            d.weapon().is_some_and(|g| g.sockets.iter().all(|s| !s.required))
        }).unwrap();
        let cartridge = &gun.weapon().unwrap().cartridge;
        let ammo = w.content.items().find(|(_, d)| {
            d.ammo().is_some_and(|a| &a.cartridge == cartridge)
        }).unwrap().0;
        let gun = w.items.insert(Item::new(def, Place::Hands(who)));
        let reload = Task::Reload { emergency: false };
        let before = duration(&w, who, reload);
        let shoot = |w: &mut World| {
            let i = w.items.get_mut(gun).unwrap();
            i.rounds.push(ammo);
            i.cocked = true;
            i.reset = true;
            w.steps = i.ready_step;
            let p = w.people.get_mut(who).unwrap();
            p.intent.trigger = true;
            p.recoil = Default::default();
            body::walk::pose_one(w, who);
            weapon::weapons(w);
            (w.people.get(who).unwrap().recoil.climb_v, w.items.get(gun).unwrap().ready_step - w.steps)
        };
        let (healthy, clean) = shoot(&mut w);
        assert!(healthy > 0.0 && weapon::condition(&w, gun) < 1.0);
        w.people.get_mut(who).unwrap().health.injury.hit(Part::HandL, 24.0, true);
        assert!(duration(&w, who, reload) > before);
        let (hurt, _) = shoot(&mut w);
        assert!(hurt > healthy);
        for _ in 0..60 {
            shoot(&mut w);
        }
        assert!(shoot(&mut w).1 > clean);
        w.items.get_mut(gun).unwrap().cocked = false;
        finish(&mut w, who, Task::Rack);
        assert!(weapon::service_s(&w, gun) > 0.0, "manual cycling must not clean");
        let dirty = duration(&w, who, Task::Rack);
        finish(&mut w, who, Task::Rack);
        assert!(duration(&w, who, Task::Rack) < dirty);
        assert_eq!(shoot(&mut w).1, clean);
    }

    #[test]
    fn bot_avoids_wrong_or_empty_supplies_and_rearms() {
        let (mut w, who) = patient();
        let pack = w.content.item_id("pack.large").unwrap();
        w.items.insert(Item::new(pack, Place::worn(who, Wear::Dressed)));
        let gun = w.content.items().find(|(_, d)| d.weapon().is_some()).unwrap().0;
        let gun = w.items.insert(Item::new(gun, Place::worn(who, Wear::Slung(0))));
        let [tie, empty, fresh] = ["med.tourniquet", "med.bandage", "med.bandage"].map(|name| {
            let def = w.content.item_id(name).unwrap();
            let id = w.items.insert(Item::new(def, Place::Ground(glam::Vec3::ZERO)));
            assert!(items::stow(&w.content, &mut w.items, who, id));
            id
        });
        w.items.get_mut(empty).unwrap().left = 0.0;
        bind(&mut w, who, gun, &[]);
        w.people.get_mut(who).unwrap().health.wounds.push(Wound {
            part: Part::Torso, bleed_hp_s: 1.0, stopped: false,
        });
        let (Some(Act::Slot(key)), true) = bot_hands(&w, who, false) else { panic!() };
        assert_eq!(slot(&mut w, who, key, None), vec![Task::Take(fresh)]);
        items::put(&mut w.items, fresh, Place::Hands(who));
        assert_eq!(bot_hands(&w, who, false), (None, true));
        assert_eq!(treat::key_for(&w, who), None);
        w.items.get_mut(fresh).unwrap().left = 0.0;
        assert_eq!(bot_hands(&w, who, false), (Some(Act::Slot(1)), false));
        w.items.remove(fresh);
        items::put(&mut w.items, tie, Place::Hands(who));
        assert_eq!(bot_hands(&w, who, false), (Some(Act::Slot(1)), false));
    }

    #[test]
    fn bleeding_stops_before_medkit_care_and_each_use_costs_supplies() {
        let (mut w, who) = patient();
        let h = &mut w.people.get_mut(who).unwrap().health;
        h.hp = 50.0;
        h.injury.hit(Part::ForearmR, 24.0, true);
        h.wounds.push(Wound { part: Part::ForearmR, bleed_hp_s: 1.0, stopped: false });
        for (name, treated) in [("med.bandage", false), ("med.medkit", true)] {
            let def = w.content.item_id(name).unwrap();
            let item = w.items.insert(Item::new(def, Place::Hands(who)));
            treat::follow(&mut w, who, true);
            for _ in 0..120 {
                go_on(&mut w, who, true);
                if !busy(&w, who) { break; }
            }
            assert!(w.items.remove(item).unwrap().left < 100.0);
            let h = &w.people.get(who).unwrap().health;
            assert_eq!(h.hp, 50.0);
            assert_eq!(h.bleed_hp_s(), 0.0);
            assert_eq!(h.needs_care().is_none(), treated);
            assert_eq!(h.arms() < 1.0, treated);
            assert!(h.arms() > 0.0);
        }
    }
}
