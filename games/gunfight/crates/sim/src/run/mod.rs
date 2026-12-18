//! The run: the generated map's sites cleared in order as its rooms,
//! the nearest the start first, on the run's clock (its steps: a paused
//! world takes none). A room is clear once every hostile placed in and
//! around its building is dead or down for good (alive but unable to
//! stand); clear, it stays so, and the next is the room. The run is won
//! when the last room is clear and lost when the player dies, what hit
//! them last kept for the death page.

use glam::Vec2;

use crate::{
    body::{Condition, Death},
    event::Event,
    ids::{DefId, PersonId},
    items,
    map::layout::Laid,
    world::{STEPS_PER_S, World},
};

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Run {
    /// The rooms, in the order they are cleared.
    pub rooms: Vec<Room>,
    /// The step the run began at.
    pub began: u64,
    pub ended: Option<Ending>,
    /// The last round or blow that struck the player.
    pub last_hit: Option<Hit>,
}

/// A building as a room of the run: its walls' bounds (m), its way in, the hostiles
/// placed in and around it, and the step it was cleared at.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Room {
    pub min: Vec2,
    pub max: Vec2,
    /// Where to stand outside its way in nearest the start (m).
    pub door: Option<Vec2>,
    pub hostiles: Vec<PersonId>,
    pub cleared: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Ending {
    /// The last room cleared, at this step.
    Won { step: u64 },
    /// The player died at this step, of this, last struck by this.
    Lost {
        step: u64,
        death: Option<Death>,
        hit: Option<Hit>,
    },
}

/// What struck a person: whose round or blow, the gun they held (none: a
/// blow, or nothing in hand), from how far (m), at which step.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hit {
    pub by: PersonId,
    pub gun: Option<DefId>,
    pub from_m: f32,
    pub step: u64,
}

/// The run as the screen's line says it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    /// The room being cleared, from 1 (the last once all are clear).
    pub room: usize,
    pub rooms: usize,
    /// Its hostiles still fighting, and those down for good.
    pub left: usize,
    pub down: usize,
    /// The run's clock (s), stopped at its end.
    pub clock_s: f32,
    pub seed: u32,
    pub ended: Option<Ending>,
}

/// The run of the map of `seed` laid as `laid`: the rooms nearest the
/// start first, each hostile in
/// the room of the building nearest its home.
pub fn plan(world: &mut World, laid: &Laid) -> Result<(), String> {
    let start = laid.start;
    let mut rooms: Vec<Room> = laid
        .sites
        .iter()
        .map(|s| Room {
            min: s.bounds.min,
            max: s.bounds.max,
            door: Some(s.entry),
            hostiles: Vec::new(),
            cleared: None,
        })
        .collect();
    let middle = |r: &Room| (r.min + r.max) * 0.5;
    rooms.sort_by(|a, b| {
        middle(a)
            .distance(start)
            .total_cmp(&middle(b).distance(start))
    });
    let off = |r: &Room, at: Vec2| at.clamp(r.min, r.max).distance(at);
    for (person, mind) in world.bots.minds.iter().filter(|(_, m)| m.hostile) {
        let nearest = rooms
            .iter_mut()
            .min_by(|a, b| off(a, mind.home).total_cmp(&off(b, mind.home)));
        if let Some(room) = nearest {
            room.hostiles.push(*person);
        }
    }
    rooms.retain(|r| !r.hostiles.is_empty());
    if rooms.is_empty() {
        return Err("no populated rooms for an ordered run".to_owned());
    }
    world.run = Run {
        rooms,
        began: world.steps,
        ended: None,
        last_hit: None,
    };
    Ok(())
}

/// A crawler can still fire; a surrender or completed escape ends pursuit.
fn out(world: &World, person: PersonId) -> bool {
    crate::bots::status(world, person) != crate::bots::Status::Active
}

/// The run judged after a step: the player's last hit kept, the rooms
/// cleared in turn, the run won or lost.
pub fn judge(world: &mut World) {
    if world.run.ended.is_some() {
        return;
    }
    let Some(player) = world.player else { return };
    let player_at = world.people.get(player).map(|p| p.at);
    for e in &world.events {
        if let Event::Wounded {
            person,
            by: Some(by),
            ..
        } = *e
            && person == player
        {
            let shooter = world.people.get(by);
            let gun = items::in_hands(&world.items, by)
                .and_then(|g| world.items.get(g))
                .map(|i| i.def);
            let from_m = shooter
                .zip(player_at)
                .map_or(0.0, |(s, at)| s.at.distance(at));
            world.run.last_hit = Some(Hit {
                by,
                gun,
                from_m,
                step: world.steps,
            });
        }
    }
    let steps = world.steps;
    let mut rooms = std::mem::take(&mut world.run.rooms);
    for room in rooms.iter_mut().filter(|r| r.cleared.is_none()) {
        if !room.hostiles.iter().all(|&h| out(world, h)) {
            break;
        }
        room.cleared = Some(steps);
    }
    world.run.rooms = rooms;
    let died = world
        .people
        .get(player)
        .is_none_or(|p| p.condition() == Condition::Dead);
    if died {
        let death = world.people.get(player).and_then(|p| p.health.dead);
        world.run.ended = Some(Ending::Lost {
            step: steps,
            death,
            hit: world.run.last_hit,
        });
    } else if !world.run.rooms.is_empty() && world.run.rooms.iter().all(|r| r.cleared.is_some()) {
        world.run.ended = Some(Ending::Won { step: steps });
    }
}

/// The run's line now.
pub fn line(world: &World) -> Line {
    let run = &world.run;
    let current = run.rooms.iter().position(|r| r.cleared.is_none());
    let shown = current.unwrap_or_else(|| run.rooms.len().saturating_sub(1));
    let (left, down) = run.rooms.get(shown).map_or((0, 0), |r| {
        let left = r.hostiles.iter().filter(|&&h| !out(world, h)).count();
        let down = r
            .hostiles
            .iter()
            .filter_map(|&h| world.people.get(h))
            .filter(|p| p.condition() == Condition::Down)
            .count();
        (left, down)
    });
    let end = match run.ended {
        Some(Ending::Won { step } | Ending::Lost { step, .. }) => step,
        None => world.steps,
    };
    Line {
        room: (shown + 1).min(run.rooms.len()),
        rooms: run.rooms.len(),
        left,
        down,
        clock_s: end.saturating_sub(run.began) as f32 / STEPS_PER_S as f32,
        seed: world.seed,
        ended: run.ended,
    }
}

/// The run begun at room `n` (from 1, `gunfight --room N`): the player
/// stood outside its way in, facing it, the rooms before it left behind as
/// cleared.
pub fn start_in(world: &mut World, n: usize) -> Result<(), String> {
    let index = n.checked_sub(1).filter(|&i| i < world.run.rooms.len());
    let index =
        index.ok_or_else(|| format!("--room {n}: the map has {} rooms", world.run.rooms.len()))?;
    let room = world.run.rooms.get(index).ok_or("--room: no such room")?;
    let at = room
        .door
        .ok_or_else(|| format!("--room {n}: its building has no way in"))?;
    let middle = (room.min + room.max) * 0.5;
    let steps = world.steps;
    for room in world.run.rooms.iter_mut().take(index) {
        room.cleared = Some(steps);
    }
    let player = world.player.ok_or("--room: no player")?;
    let p = world.people.get_mut(player).ok_or("--room: no player")?;
    p.at = at.extend(0.0);
    p.facing = (middle - at).to_angle();
    p.intent.aim = middle;
    // Its bodies are put where it stands (each far from its pose).
    crate::body::walk::place(world);
    Ok(())
}
