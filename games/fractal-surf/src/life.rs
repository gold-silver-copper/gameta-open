//! The world's creatures. Motes: swarms of tiny lights that drift through
//! the hollows and pool in the still air near the walls. Schools: flocks
//! of small fractal bodies that stream along the walls, turn as one and
//! part before the player (simulated and tested; not yet drawn).
//!
//! Nothing places them and nothing scripts their paths. Space is cut into
//! each kind's cells; a hash of the world's seed and a cell says whether a
//! group haunts it and how many members it has, and its home is, of a few
//! hashed points of the cell asked of the world's own field, the one in
//! open air nearest the room its kind looks for: so a place holds the same
//! creatures every time, and nothing is kept of places left behind. A
//! member rides a flow fixed in the world, is pushed off the world and
//! slides along it, turns back when it strays too far from home, and gives
//! way to the player; a school's also go with their group. They never
//! touch the game: no collision, no hook.
//!
//! The simulation runs on a thread of its own a few times a second
//! (`run`), asking the field the chunks are meshed from; the renderer
//! draws the last state, carried on along each member's velocity.

use glam::{DVec3, IVec3, Vec3};
use seed::num::smoothstep;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use web_time::Instant;

/// A kind of creature: its cells, its groups and how its members move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    /// A cell's side, metres: one group to a cell at most.
    pub cell: f64,
    /// The cells held round the player, each way.
    reach: IVec3,
    /// Over how much of a cell, at the edge of the reach, a group grows in
    /// and shrinks away: none appears or vanishes in sight.
    fade: f32,
    /// The share of cells that are a haunt.
    share: f32,
    /// The fewest and the most members of a group.
    members: (u32, u32),
    /// The least room a home has round it, metres, and the room a home is
    /// looked for with, which its group is whole in (with less it has
    /// fewer members).
    room: (f32, f32),
    /// The points of its cell a home is looked for among.
    tries: u64,
    /// How far a member keeps off the world, metres, and how much more a
    /// metre of its body.
    keep: (f32, f32),
    /// How fast a member goes in open air, metres a second.
    pace: f32,
    /// How far from home a member strays before it turns back, metres.
    range: f32,
    /// The berth it gives the player, a share of the player's own (4 m
    /// and 0.45 m more for each metre a second of theirs).
    berth: f32,
    /// The fastest a member goes, giving way.
    fastest: f32,
    /// How far from a member the field is asked, metres: four points
    /// round it, one each time it steers.
    tap: f32,
    /// How much of the air's flow carries it, and whether it slows in the
    /// still air by the walls (motes pool there).
    drift: f32,
    pools: bool,
    /// Whether its members flock: keep apart, go the same way and keep
    /// together with their own group.
    flocks: bool,
    /// How much it leans toward the walls while the room round it is
    /// wide, to stream along them.
    hug: f32,
    /// Whether its members are bodies (their length their region's) or
    /// lights.
    pub bodies: bool,
    salt: u64,
}

/// Motes: swarms of tiny lights in nearly every cell, drifting on the air
/// and pooling where it is still. Their homes are looked for near the
/// walls, where a player rides, not out in the empty air.
pub const MOTES: Kind = Kind {
    cell: 72.0,
    reach: IVec3::new(5, 3, 5),
    fade: 0.5,
    share: 0.8,
    members: (20, 31),
    room: (4.0, 10.0),
    tries: 12,
    keep: (1.5, 0.0),
    pace: 1.2,
    range: 60.0,
    berth: 0.5,
    fastest: 9.0,
    tap: 1.0,
    drift: 1.0,
    pools: true,
    flocks: false,
    hug: 0.0,
    bodies: false,
    salt: 0x307E_5A11,
};

/// Schools: flocks of small fractal bodies now and then, streaming along
/// the walls, turning as one and parting before the player. (Simulated
/// and tested; not living in the worlds until they are drawn. Pacing a
/// fast player, as hyper-surf's do, is not written.)
#[cfg(test)]
pub const SCHOOLS: Kind = Kind {
    cell: 320.0,
    reach: IVec3::new(2, 1, 2),
    fade: 0.25,
    share: 0.6,
    members: (24, 160),
    room: (6.0, 40.0),
    tries: 12,
    keep: (2.0, 2.0),
    pace: 6.0,
    range: 260.0,
    berth: 1.0,
    fastest: 40.0,
    tap: 3.0,
    drift: 0.5,
    pools: false,
    flocks: true,
    hug: 0.25,
    bodies: true,
    salt: 0x5C00_15E5,
};

/// The kinds living in the worlds, in the order a shot's groups name them.
pub const KINDS: [Kind; 1] = [MOTES];
#[cfg(test)]
const ALL: [Kind; 2] = [MOTES, SCHOOLS];

/// The air's eddies, metres to a radian.
const EDDY: f64 = 14.0;
/// How far ahead of the player a member keeps clear, seconds.
const FORESEE: f32 = 0.5;
/// A member steers every this many steps, each in its turn.
const EVERY: u64 = 2;
/// The simulation's step, seconds.
pub const STEP: f32 = 0.05;
/// The cell the field is asked at, metres: the finest the chunks are
/// drawn at, so a member keeps off the surface as it is drawn.
pub const ASK: f32 = 2.0;
/// The most time a step spends making new groups.
const MAKING: Duration = Duration::from_millis(6);
/// The four corners of a tetrahedron: where the field is asked.
const TAPS: [Vec3; 4] = [
    Vec3::new(1.0, -1.0, -1.0),
    Vec3::new(-1.0, -1.0, 1.0),
    Vec3::new(-1.0, 1.0, -1.0),
    Vec3::new(1.0, 1.0, 1.0),
];

/// What the creatures ask of the world.
pub trait Air: Send + Sync {
    /// How far the nearest surface is from a point of the world, metres;
    /// below zero inside it.
    fn room(&self, at: DVec3) -> f32;
    /// What the creatures of the region at `at` are like.
    fn nature(&self, at: DVec3) -> Nature;
}

/// What a region's creatures are like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nature {
    /// How fast they go, a share of their own pace.
    pub speed: f32,
    /// How far they keep from the player, 0 to 1.
    pub skittish: f32,
    /// How tightly a school holds together, 0 to 1.
    pub tight: f32,
    /// A school body's length, metres; a mote's radius is a twelfth of it.
    pub size: f32,
    /// Which body its schools wear (`chunks.wgsl`).
    pub body: u8,
    /// How brightly they glow, 0 (a clear noon) to 1 (night).
    pub glow: f32,
    /// The two colours they lie between, linear, as bright as they go.
    pub colours: [[f32; 3]; 2],
}

impl Default for Nature {
    fn default() -> Nature {
        Nature {
            speed: 1.0,
            skittish: 0.5,
            tight: 0.5,
            size: 2.5,
            body: 0,
            glow: 0.5,
            colours: [[1.0, 0.9, 0.7], [0.7, 0.9, 1.0]],
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Member {
    /// From its group's home, metres.
    at: Vec3,
    vel: Vec3,
    /// The field at its four taps, as last asked.
    taps: [f32; 4],
    /// 0 to 1: where in its twinkle or its stroke it is, and where
    /// between its group's colours.
    phase: f32,
    /// Its body's length, metres (a light has none).
    size: f32,
}

#[derive(Clone, Debug)]
struct Flock {
    home: DVec3,
    nature: Nature,
    members: Vec<Member>,
    /// Its members' middle (from home) and the way they go, as of the
    /// step before: what each flocks with, no neighbour sought.
    middle: Vec3,
    going: Vec3,
}

/// A creature as it is drawn.
#[derive(Clone, Copy, Debug, Default)]
pub struct Light {
    /// From its group's home, metres, and how it is moving.
    pub at: Vec3,
    pub vel: Vec3,
    pub phase: f32,
}

/// A group as it is drawn: its members are `first..first + count` of the
/// shot's lights.
#[derive(Clone, Copy, Debug)]
pub struct Group {
    /// Which of `KINDS` it is.
    pub kind: usize,
    pub home: DVec3,
    pub nature: Nature,
    /// 0 to 1: how much of it is here (the reach's edge).
    pub presence: f32,
    pub first: usize,
    pub count: usize,
}

/// The creatures at one moment.
#[derive(Clone, Debug)]
pub struct Shot {
    pub when: Instant,
    pub groups: Vec<Group>,
    pub lights: Vec<Light>,
}

impl Shot {
    pub fn none() -> Shot {
        Shot {
            when: Instant::now(),
            groups: Vec::new(),
            lights: Vec::new(),
        }
    }
}

/// The groups round the player.
pub struct Life {
    seed: u64,
    kinds: &'static [Kind],
    /// For each kind, every cell in reach that has been asked: its group,
    /// or none.
    cells: Vec<HashMap<IVec3, Option<Flock>>>,
    steps: u64,
    time: f64,
}

/// A number from 0 up to 1 of a kind's cell, one for each `k`.
fn roll(seed: u64, kind: &Kind, cell: IVec3, k: u64) -> f32 {
    seed::unit(seed::cell3(
        seed::mix(seed, kind.salt),
        k,
        cell.x,
        cell.y,
        cell.z,
    ))
}

/// The air's flow at a point of the world: an Arnold-Beltrami-Childress
/// flow, which has no sources or sinks and streamlines that wander,
/// turning slowly over time. Each part within -1..1.
fn flow(at: DVec3, time: f64) -> Vec3 {
    let q = at / EDDY;
    let t = time * 0.04;
    (DVec3::new(
        (q.z + t).sin() + q.y.cos(),
        q.x.sin() + (q.z - t).cos(),
        (q.y + t * 0.7).sin() + q.x.cos(),
    ) * 0.5)
        .as_vec3()
}

impl Kind {
    /// The cell holding a point of the world.
    pub fn cell_of(&self, at: DVec3) -> IVec3 {
        (at / self.cell).floor().as_ivec3()
    }

    /// How much of the group of `cell` is here for a player at `player`:
    /// all of it well inside the reach, none at its edge.
    fn presence(&self, cell: IVec3, player: DVec3) -> f32 {
        let off = ((cell.as_dvec3() + 0.5) - player / self.cell)
            .abs()
            .as_vec3();
        let p = ((self.reach.as_vec3() - off) / self.fade).clamp(Vec3::ZERO, Vec3::ONE);
        smoothstep(0.0, 1.0, p.min_element())
    }

    /// The group of a cell, if it is a haunt and has the room.
    fn group(&self, seed: u64, cell: IVec3, air: &dyn Air) -> Option<Flock> {
        let roll = |k: u64| roll(seed, self, cell, k);
        if roll(0) >= self.share {
            return None;
        }
        let corner = cell.as_dvec3() * self.cell;
        let sought = self.room.1;
        let mut best: Option<(DVec3, f32)> = None;
        for k in 0..self.tries {
            let at = corner
                + DVec3::new(
                    f64::from(roll(10 + 3 * k)),
                    f64::from(roll(11 + 3 * k)),
                    f64::from(roll(12 + 3 * k)),
                ) * self.cell;
            let room = air.room(at);
            if room >= self.room.0
                && best.is_none_or(|(_, r)| (room - sought).abs() < (r - sought).abs())
            {
                best = Some((at, room));
            }
        }
        let (home, room) = best?;
        let room = room.min(sought);
        let nature = air.nature(home);
        // A group in less room is smaller, down to 30% in the least, and
        // none of its bodies longer than 0.4 of its room.
        let (least, most) = self.members;
        let whole = least as f32 + roll(1) * (most - least + 1) as f32;
        let count = (whole * (0.3 + 0.7 * smoothstep(self.room.0, sought, room))).max(1.0) as u64;
        // A school sets out together, one way.
        let way = (Vec3::new(roll(2), roll(3) * 0.3, roll(4)) - Vec3::new(0.5, 0.15, 0.5))
            .normalize_or(Vec3::X);
        let going = if self.flocks {
            way * self.pace * nature.speed
        } else {
            Vec3::ZERO
        };
        let members = (0..count)
            .map(|m| {
                let r = |k: u64| roll(100 + m * 8 + k);
                // Within 70% of the home's room: every one starts in open
                // air.
                let dir = (Vec3::new(r(0), r(1), r(2)) - 0.5).normalize_or(Vec3::Y);
                let at = dir * (room * 0.7 * r(3).cbrt());
                Member {
                    at,
                    vel: going,
                    // The field is no nearer than this, the home's room
                    // being what it is.
                    taps: [room - at.length() - self.tap * 1.8; 4],
                    phase: r(4),
                    size: if self.bodies {
                        (nature.size * (0.7 + 0.6 * r(5))).min(room * 0.4)
                    } else {
                        0.0
                    },
                }
            })
            .collect();
        Some(Flock {
            home,
            nature,
            members,
            middle: Vec3::ZERO,
            going,
        })
    }
}

/// What a member steers by besides the world: its group and the player.
struct Round {
    /// The group's middle and the way it goes.
    middle: Vec3,
    going: Vec3,
    /// Two of its fellows, to keep apart from.
    fellows: [Vec3; 2],
    /// The player (from the group's home), how they move, and the berth
    /// this group gives them.
    player: Vec3,
    moving: Vec3,
    berth: f32,
    pace: f32,
    tight: f32,
    time: f64,
}

impl Life {
    pub fn new(seed: u64, kinds: &'static [Kind]) -> Life {
        Life {
            seed,
            kinds,
            cells: kinds.iter().map(|_| HashMap::new()).collect(),
            steps: 0,
            time: 0.0,
        }
    }

    /// One step of `STEP` seconds for a player at `player` (a point of
    /// the world, metres) moving at `moving` (metres a second).
    pub fn step(&mut self, air: &dyn Air, player: DVec3, moving: Vec3) {
        let began = Instant::now();
        let (steps, time, seed) = (self.steps, self.time, self.seed);
        let speed = moving.length();
        for (kind, cells) in self.kinds.iter().zip(&mut self.cells) {
            let centre = kind.cell_of(player);
            // Cells left behind are forgotten; those come into reach are
            // asked, nearest first, as many as the step has time for.
            cells.retain(|c, _| ((*c - centre).abs() - kind.reach).max_element() <= 1);
            let mut missing: Vec<IVec3> = Vec::new();
            for x in -kind.reach.x..=kind.reach.x {
                for y in -kind.reach.y..=kind.reach.y {
                    for z in -kind.reach.z..=kind.reach.z {
                        let c = centre + IVec3::new(x, y, z);
                        if !cells.contains_key(&c) {
                            missing.push(c);
                        }
                    }
                }
            }
            missing.sort_by_key(|c| (*c - centre).abs().max_element());
            for c in missing {
                cells.insert(c, kind.group(seed, c, air));
                if began.elapsed() > MAKING {
                    break;
                }
            }
            for (cell, flock) in cells.iter_mut() {
                let Some(flock) = flock else {
                    continue;
                };
                let turn = seed::cell(0, 0, cell.x, cell.z) % EVERY;
                let from_home = (player - flock.home).as_vec3();
                let mut round = Round {
                    middle: flock.middle,
                    going: flock.going,
                    fellows: [Vec3::ZERO; 2],
                    player: from_home,
                    moving,
                    berth: (4.0 + 0.45 * speed) * kind.berth * (0.6 + 0.8 * flock.nature.skittish),
                    pace: kind.pace * flock.nature.speed,
                    tight: flock.nature.tight,
                    time,
                };
                let count = flock.members.len();
                let (mut middle, mut going) = (Vec3::ZERO, Vec3::ZERO);
                for m in 0..count {
                    let fellow = |k: usize| {
                        flock
                            .members
                            .get((m + 1 + (steps as usize * 7 + k * 13) % count.max(2)) % count)
                            .map_or(Vec3::ZERO, |f| f.at)
                    };
                    round.fellows = [fellow(0), fellow(1)];
                    let Some(member) = flock.members.get_mut(m) else {
                        continue;
                    };
                    if (steps + m as u64) % EVERY == turn {
                        let tap = ((steps / EVERY + m as u64) % 4) as usize;
                        steer(kind, member, flock.home, air, tap, &round);
                    }
                    member.at += member.vel * STEP;
                    middle += member.at;
                    going += member.vel;
                }
                flock.middle = middle / count.max(1) as f32;
                flock.going = going / count.max(1) as f32;
            }
        }
        self.steps += 1;
        self.time += f64::from(STEP);
    }

    /// The creatures as they are now, for a player at `player`.
    pub fn shot(&self, player: DVec3) -> Shot {
        let mut shot = Shot::none();
        for (k, (kind, cells)) in self.kinds.iter().zip(&self.cells).enumerate() {
            for (cell, flock) in cells {
                let Some(flock) = flock else {
                    continue;
                };
                let presence = kind.presence(*cell, player);
                if presence <= 0.0 {
                    continue;
                }
                shot.groups.push(Group {
                    kind: k,
                    home: flock.home,
                    nature: flock.nature,
                    presence,
                    first: shot.lights.len(),
                    count: flock.members.len(),
                });
                shot.lights.extend(flock.members.iter().map(|m| Light {
                    at: m.at,
                    vel: m.vel,
                    phase: m.phase,
                }));
            }
        }
        shot
    }

    /// Every member of kind `k`: where it is in the world and how it is
    /// moving.
    #[cfg(test)]
    pub fn members(&self, k: usize) -> impl Iterator<Item = (DVec3, Vec3)> + '_ {
        self.cells
            .get(k)
            .into_iter()
            .flat_map(|c| c.values().flatten())
            .flat_map(|s| s.members.iter().map(|m| (s.home + m.at.as_dvec3(), m.vel)))
    }
}

/// One member's steer: it asks the field at one of its four taps, where
/// it will be a fifth of a second on, and turns its velocity toward the
/// way the air, the walls, its group, its home and the player would have
/// it go.
fn steer(kind: &Kind, member: &mut Member, home: DVec3, air: &dyn Air, tap: usize, r: &Round) {
    let soon = member.at + member.vel * 0.2;
    if let (Some(dir), Some(slot)) = (TAPS.get(tap), member.taps.get_mut(tap)) {
        *slot = air.room(home + (soon + *dir * kind.tap).as_dvec3());
    }
    let d = member.taps.iter().sum::<f32>() * 0.25;
    // The way out of the world: the field's slope from the four taps.
    let slope = TAPS
        .iter()
        .zip(member.taps)
        .map(|(dir, t)| *dir * t)
        .sum::<Vec3>()
        / (4.0 * kind.tap);
    let out = slope.normalize_or(Vec3::Y);
    let keep = kind.keep.0 + kind.keep.1 * member.size;
    if d < -keep.max(3.0) {
        // Deep in the world: home again.
        member.at = Vec3::ZERO;
        member.vel = r.going;
        member.taps = [kind.room.0; 4];
        return;
    }
    if d < 0.0 {
        // Stepped into the world through a corner: put back out.
        member.at += out * (0.5 - d);
    }
    let pace = r.pace;
    // The air carries it; a mote slower the nearer the walls, so motes
    // pool in the still air of corners and hollows.
    let still = if kind.pools {
        0.12 + 0.88 * smoothstep(keep, 9.0, d)
    } else {
        1.0
    };
    let mut want = flow(home + member.at.as_dvec3(), r.time) * pace * kind.drift * still;
    if kind.flocks {
        // With its group: the way the group goes, toward its middle (the
        // tighter the school the more), apart from its fellows; and on
        // at its own pace, for a school never rests.
        want += r.going.normalize_or(member.vel.normalize_or(Vec3::X)) * pace;
        want += (r.middle - member.at) * (0.04 + 0.1 * r.tight);
        for fellow in r.fellows {
            let off = member.at - fellow;
            let apart = off.length();
            let room = member.size * 1.6 + 0.5;
            if apart < room && apart > 1e-3 {
                want += off / apart * (1.0 - apart / room) * pace;
            }
        }
        // Toward the walls while the room is wide, to stream along them.
        want -= out * kind.hug * pace * smoothstep(keep * 3.0, keep * 8.0, d);
        want = want.normalize_or(Vec3::X) * pace;
    }
    // Past its range it turns back.
    let far = member.at.length();
    if far > kind.range * 0.6 {
        want -= member.at / far * pace * smoothstep(kind.range * 0.6, kind.range, far) * 2.0;
    }
    // Off the world: pushed out the nearer it gets, and the part of its
    // way that runs into the wall is lost, so it slides along the wall.
    let close = 1.0 - smoothstep(0.0, keep * 3.0, d);
    if close > 0.0 {
        let into = want.dot(out).min(0.0);
        want -= out * into * close;
        want += out * pace * close * close * 2.0;
        let into = member.vel.dot(out).min(0.0);
        member.vel -= out * into * close;
    }
    // The player: aside from the way they are going, the body's own half
    // length further.
    let ahead = r.moving * FORESEE;
    let from = member.at - r.player;
    let along = if ahead.length_squared() > 0.01 {
        (from.dot(ahead) / ahead.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let off = from - ahead * along;
    let near = off.length();
    let berth = r.berth + member.size * 0.5;
    let quick = (STEP * EVERY as f32 * 1.5).min(1.0);
    member.vel += (want - member.vel) * quick;
    if near < berth {
        let away = off.normalize_or(Vec3::Y);
        member.vel += away * (1.0 - near / berth) * (pace * 2.0 + r.moving.length() * 0.5);
    }
    member.vel = member.vel.clamp_length_max(kind.fastest);
}

/// What the simulation's thread and the game share.
pub struct Link {
    /// Where the player is (a point of the world, metres) and how they
    /// are moving (metres a second).
    pub player: Mutex<(DVec3, Vec3)>,
    shot: Mutex<Arc<Shot>>,
    pub alive: AtomicBool,
}

impl Link {
    pub fn new(player: DVec3) -> Link {
        Link {
            player: Mutex::new((player, Vec3::ZERO)),
            shot: Mutex::new(Arc::new(Shot::none())),
            alive: AtomicBool::new(true),
        }
    }

    /// The creatures as last simulated.
    pub fn shot(&self) -> Arc<Shot> {
        self.shot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// The simulation, for `work::again` to run until the link is no longer
/// alive: a step every `STEP` seconds (a slow machine falls behind rather
/// than catching up).
pub fn run<A: Air + 'static>(
    seed: u64,
    air: Arc<A>,
    link: Arc<Link>,
) -> impl FnMut() -> Option<Duration> {
    let mut life = Life::new(seed, &KINDS);
    let step = Duration::from_secs_f32(STEP);
    move || {
        if !link.alive.load(Ordering::Relaxed) {
            return None;
        }
        let began = Instant::now();
        let (player, going) = *link.player.lock().unwrap_or_else(PoisonError::into_inner);
        life.step(&*air, player, going);
        let shot = Arc::new(life.shot(player));
        *link.shot.lock().unwrap_or_else(PoisonError::into_inner) = shot;
        Some(step.saturating_sub(began.elapsed()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A world of pillars: round columns 9 m thick every 40 m, on a floor.
    struct Pillars;

    impl Air for Pillars {
        fn room(&self, at: DVec3) -> f32 {
            let x = (at.x.rem_euclid(40.0) - 20.0) as f32;
            let z = (at.z.rem_euclid(40.0) - 20.0) as f32;
            ((x * x + z * z).sqrt() - 4.5).min(at.y as f32 + 30.0)
        }

        fn nature(&self, _at: DVec3) -> Nature {
            Nature::default()
        }
    }

    /// Open air over a floor 60 m down.
    struct Floor;

    impl Air for Floor {
        fn room(&self, at: DVec3) -> f32 {
            at.y as f32 + 60.0
        }

        fn nature(&self, _at: DVec3) -> Nature {
            Nature::default()
        }
    }

    const ONLY_MOTES: [Kind; 1] = [MOTES];
    const ONLY_SCHOOLS: [Kind; 1] = [SCHOOLS];

    fn settled(
        kinds: &'static [Kind],
        air: &dyn Air,
        player: DVec3,
        moving: Vec3,
        steps: u32,
    ) -> Life {
        let mut life = Life::new(7, kinds);
        let mut at = player;
        for _ in 0..steps {
            life.step(air, at, moving);
            at += (moving * STEP).as_dvec3();
        }
        life
    }

    /// A place holds the same group every time, its home in open air.
    #[test]
    fn a_cell_holds_the_same_group_every_time() {
        for kind in ALL {
            let mut found = 0;
            for x in -4..4 {
                for z in -4..4 {
                    let cell = IVec3::new(x, 0, z);
                    let a = kind.group(3, cell, &Pillars);
                    let b = kind.group(3, cell, &Pillars);
                    assert_eq!(a.as_ref().map(|s| s.home), b.as_ref().map(|s| s.home));
                    if let Some(s) = a {
                        found += 1;
                        assert_eq!(kind.cell_of(s.home), cell);
                        assert!(Pillars.room(s.home) >= kind.room.0);
                        assert!(
                            s.members.len() <= kind.members.1 as usize && !s.members.is_empty()
                        );
                        for m in &s.members {
                            assert!(Pillars.room(s.home + m.at.as_dvec3()) > 0.0);
                            assert!(m.size <= Pillars.room(s.home) * 0.4 + 1e-3);
                        }
                    }
                }
            }
            assert!(found > 24, "{found} of 64 cells are haunts");
        }
    }

    /// Two minutes of drifting among the pillars: the motes move, none
    /// ends inside the world, and none is lost beyond its range.
    #[test]
    fn motes_drift_and_keep_out_of_the_world() {
        let life = settled(
            &ONLY_MOTES,
            &Pillars,
            DVec3::new(10.0, 20.0, 5.0),
            Vec3::ZERO,
            2400,
        );
        let all: Vec<_> = life.members(0).collect();
        assert!(all.len() > 2000, "{} motes", all.len());
        let inside = all.iter().filter(|(p, _)| Pillars.room(*p) < 0.0).count();
        assert_eq!(inside, 0, "of {}", all.len());
        let moving = all.iter().filter(|(_, v)| v.length() > 0.02).count();
        assert!(moving > all.len() / 2, "{moving} of {} move", all.len());
        for s in life.cells.iter().flat_map(|c| c.values().flatten()) {
            for m in &s.members {
                assert!(m.at.length() < MOTES.range * 1.3, "{m:?}");
            }
        }
    }

    /// Motes pool near the walls: after two minutes, more of them are
    /// within 6 m of a surface than were when they were made.
    #[test]
    fn motes_pool_in_the_still_air() {
        let near = |life: &Life| {
            life.members(0)
                .filter(|(p, _)| Pillars.room(*p) < 6.0)
                .count()
        };
        let at = DVec3::new(10.0, 20.0, 5.0);
        let fresh = settled(&ONLY_MOTES, &Pillars, at, Vec3::ZERO, 60);
        let late = settled(&ONLY_MOTES, &Pillars, at, Vec3::ZERO, 2400);
        assert!(
            near(&late) > near(&fresh),
            "{} then {}",
            near(&fresh),
            near(&late)
        );
    }

    /// A player surfing through at 25 m/s: no creature of either kind is
    /// left within a third of the berth its kind gives them.
    #[test]
    fn creatures_give_way_to_a_fast_player() {
        let moving = Vec3::new(25.0, 0.0, 0.0);
        let start = DVec3::new(0.0, 12.0, 0.0);
        for (kinds, air) in [
            (&ONLY_MOTES, &Pillars as &dyn Air),
            (&ONLY_SCHOOLS, &Floor as &dyn Air),
        ] {
            let life = settled(kinds, air, start, moving, 600);
            let at = start + (moving * STEP * 600.0).as_dvec3();
            let berth = (4.0 + 0.45 * 25.0) * kinds.first().map_or(1.0, |k| k.berth);
            let close = life
                .members(0)
                .filter(|(p, _)| p.distance(at) < f64::from(berth) / 3.0)
                .count();
            assert_eq!(close, 0);
            assert!(life.members(0).count() > 300);
        }
    }

    /// A minute of a school among the pillars: no body ends in the world,
    /// each school goes one way (its bodies' headings agree) and holds
    /// together, at about its pace.
    #[test]
    fn a_school_goes_together_and_keeps_out_of_the_world() {
        let life = settled(
            &ONLY_SCHOOLS,
            &Pillars,
            DVec3::new(10.0, 40.0, 5.0),
            Vec3::ZERO,
            1200,
        );
        let all: Vec<_> = life.members(0).collect();
        assert!(all.len() > 200, "{} bodies", all.len());
        let inside = all.iter().filter(|(p, _)| Pillars.room(*p) < 0.0).count();
        assert!(
            inside * 100 <= all.len(),
            "{inside} of {} in the world",
            all.len()
        );
        let mut schools = 0;
        for s in life.cells.iter().flat_map(|c| c.values().flatten()) {
            let n = s.members.len() as f32;
            let agree = s
                .members
                .iter()
                .map(|m| m.vel.normalize_or_zero())
                .sum::<Vec3>()
                .length()
                / n;
            let pace = s.members.iter().map(|m| m.vel.length()).sum::<f32>() / n;
            let spread = s
                .members
                .iter()
                .map(|m| (m.at - s.middle).length())
                .sum::<f32>()
                / n;
            assert!(agree > 0.5, "headings agree {agree}");
            assert!(pace > 2.0 && pace < 12.0, "pace {pace}");
            assert!(spread < 90.0, "spread {spread} m");
            schools += 1;
        }
        assert!(schools > 5, "{schools} schools");
    }

    /// A group is whole round the player and gone at the reach's edge.
    #[test]
    fn a_group_comes_and_goes_out_of_sight() {
        let player = DVec3::new(30.0, 30.0, 30.0);
        for kind in ALL {
            let cell = kind.cell_of(player);
            assert!((kind.presence(cell, player) - 1.0).abs() < 1e-6);
            assert!(kind.presence(cell + IVec3::new(kind.reach.x, 0, 0), player) < 0.01);
        }
        let life = settled(&ALL, &Pillars, player, Vec3::ZERO, 200);
        let shot = life.shot(player);
        assert_eq!(
            shot.groups.iter().map(|g| g.count).sum::<usize>(),
            shot.lights.len()
        );
        assert!(shot.groups.iter().all(|g| g.presence > 0.0));
        assert!(shot.groups.iter().any(|g| g.kind == 1));
    }
}
