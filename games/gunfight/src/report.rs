//! What a `--sim --bot` fight came to, room by room: the figures a tuning
//! pass reads over many seeds (survival, hits taken, time to kill).

use std::collections::{HashMap, HashSet};

use gunfight_sim::{Event, PersonId, World, body::Condition};

/// A room as the run went through it.
#[derive(Debug, Default, Clone, Copy)]
struct Room {
    hits: u32,
    downs: u32,
    ttk_s: f32,
    /// When it was cleared (s since the run began), and the hits taken
    /// at the farthest shooter's distance (m).
    cleared_s: Option<f32>,
}

/// One run's tally.
#[derive(Debug, Default)]
pub struct Report {
    rooms: Vec<Room>,
    /// When each hostile was first wounded by the player (s).
    wounded: HashMap<PersonId, f32>,
    counted: HashSet<PersonId>,
    /// The worst and the sum of the distances a hit on the player came
    /// from (m), and how many.
    far_m: (f32, f32, u32),
    hostile_shots: u32,
    player_shots: u32,
    /// Kicks landed by anyone: on matter, and on people.
    kicks: (u32, u32),
    /// Where the player stood at the last look, the shots then, and the
    /// seconds spent going nowhere with no one firing.
    last: Option<(glam::Vec3, u32)>,
    stuck_s: f32,
    /// A stall: the player on their feet with a room still to clear, no
    /// shot of theirs and no hostile going down. When the one under way
    /// began (s), and the longest (s) and when it began.
    stall_from: f32,
    stall: (f32, f32),
}

impl Report {
    pub fn new(world: &World) -> Self {
        Self {
            rooms: vec![Room::default(); world.run.rooms.len()],
            ..Self::default()
        }
    }

    /// The step just taken seen.
    pub fn saw(&mut self, world: &World) {
        let player = world.player;
        let now = world.steps as f32 / gunfight_sim::STEPS_PER_S as f32;
        let room = world.run.rooms.iter().position(|r| r.cleared.is_none());
        let at = player.and_then(|p| world.people.get(p)).map(|p| p.at);
        if world.steps.is_multiple_of(180)
            && world.run.ended.is_none()
            && world.run.rooms.iter().any(|r| r.cleared.is_none())
            && let Some(here) = at
        {
            let shots = self.player_shots + self.hostile_shots;
            if let Some((was, before)) = self.last
                && was.distance(here) < 0.3
                && shots == before
            {
                self.stuck_s += 3.0;
            }
            self.last = Some((here, shots));
        }
        let up = player.is_some_and(|p| world.up(p));
        let mut moved = !up || room.is_none() || world.run.ended.is_some();
        for event in &world.events {
            match *event {
                Event::Shot { by, .. } if Some(by) == player => {
                    self.player_shots += 1;
                    moved = true;
                }
                Event::Shot { .. } => self.hostile_shots += 1,
                Event::Kicked { on: None, .. } => self.kicks.0 += 1,
                Event::Kicked { .. } => self.kicks.1 += 1,
                Event::Wounded {
                    person,
                    by: Some(by),
                    ..
                } if Some(by) == player => {
                    self.wounded.entry(person).or_insert(now);
                }
                Event::Struck {
                    by, on: Some(on), ..
                } if Some(on) == player => {
                    if let Some(r) = room.and_then(|i| self.rooms.get_mut(i)) {
                        r.hits += 1;
                    }
                    if let Some((s, at)) = world.people.get(by).zip(at) {
                        let d = s.at.distance(at);
                        self.far_m.0 = self.far_m.0.max(d);
                        self.far_m.1 += d;
                        self.far_m.2 += 1;
                    }
                }
                _ => {}
            }
        }
        for (id, _) in world.bots.minds.iter().filter(|(_, m)| m.hostile) {
            let id = *id;
            if world.up(id) || self.counted.contains(&id) {
                continue;
            }
            self.counted.insert(id);
            moved = true;
            if let (Some(w), Some(r)) = (
                self.wounded.get(&id),
                room.and_then(|i| self.rooms.get_mut(i)),
            ) {
                r.downs += 1;
                r.ttk_s += now - w;
            }
        }
        if moved {
            self.stall_from = now;
        } else if now - self.stall_from > self.stall.0 {
            self.stall = (now - self.stall_from, self.stall_from);
        }
        for (r, seen) in world.run.rooms.iter().zip(&mut self.rooms) {
            if let (Some(step), None) = (r.cleared, seen.cleared_s) {
                seen.cleared_s = Some(step as f32 / gunfight_sim::STEPS_PER_S as f32);
            }
        }
    }

    /// The tally, one `room` line each and a `RESULT` line for the seed
    /// (read by a script over many seeds).
    pub fn say(&self, world: &World) {
        let mut before = 0.0;
        let cleared = self.rooms.iter().filter(|r| r.cleared_s.is_some()).count();
        for (i, (r, room)) in self.rooms.iter().zip(&world.run.rooms).enumerate() {
            let at = match r.cleared_s {
                Some(s) => {
                    let t = format!("cleared in {:.1} s (at {s:.1})", s - before);
                    before = s;
                    t
                }
                None => "not cleared".to_owned(),
            };
            println!(
                "room {}: {} hostiles, {at}, {} hits on the player, {} downed, ttk {:.1} s",
                i + 1,
                room.hostiles.len(),
                r.hits,
                r.downs,
                r.ttk_s / r.downs.max(1) as f32
            );
        }
        let total: u32 = self.rooms.iter().map(|r| r.hits).sum();
        let downs: u32 = self.rooms.iter().map(|r| r.downs).sum();
        let ttk: f32 = self.rooms.iter().map(|r| r.ttk_s).sum();
        let player = world.me();
        let dead = player.is_none_or(|p| p.condition() != Condition::Up);
        let (far, sum, n) = self.far_m;
        println!(
            "RESULT rooms {cleared}/{} dead {} hits {total} player_shots {} hostile_shots {} \
             downs {downs} ttk {:.2} hit_m_mean {:.1} hit_m_max {far:.1} hp {:.0} clock {:.1} \
             stuck_s {:.0} stall_s {:.0} stall_at {:.0} kicks_matter {} kicks_people {}",
            self.rooms.len(),
            u8::from(dead),
            self.player_shots,
            self.hostile_shots,
            ttk / downs.max(1) as f32,
            sum / n.max(1) as f32,
            player.map_or(0.0, |p| p.health.hp),
            gunfight_sim::run::line(world).clock_s,
            self.stuck_s,
            self.stall.0,
            self.stall.1,
            self.kicks.0,
            self.kicks.1,
        );
    }
}
