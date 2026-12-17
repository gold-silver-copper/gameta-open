//! One flight: the player's bird, the other birds, what is loose in the air,
//! and the goal. Everything here runs at the fixed physics tick; the same
//! input on the same frame schedule gives the same flight.
//!
//! Combat is contact, swept between ticks: at 80 m/s a bird moves a third of
//! a metre per tick, so the test is the closest approach of the attacker's
//! feet path to the target's body path, not a distance check at the end of
//! the tick. A contact is a clean strike, a glancing blow, or (without
//! talons) a collision that hurts both. Encounters end in retreat: every
//! bird has a resolve that passes and strikes wear down, and a bird out of
//! resolve flies for home.

use crate::aces::Sample;
use crate::ai::{self, Intent, Tactic};
use crate::assist::Tuning;
use crate::brain::Brain;
use crate::flight::{Bird, Controls, STEP};
use crate::flock::{Flock, Threat};
use crate::mind::{HORIZON, Mind, Sight};
use crate::moves::Moves;
use crate::scene::{Feather, Loose, Ring};
use crate::species::Species;
use crate::world::{G, World};
use glam::{Vec3, vec3};
use seed::Rng;
use std::sync::Arc;

/// Teams: who fights whom.
pub const PLAYER_TEAM: u8 = 0;
pub const ENEMY_TEAM: u8 = 1;
pub const PREY_TEAM: u8 = 2;
pub const NEUTRAL_TEAM: u8 = 3;

/// Fastest two birds can meet and still lock feet, m/s (a proposed, tuned
/// value). Anything harder is a strike.
pub const GRIP_SPEED: f32 = 7.0;
/// Metres between looks along a line of sight: half a terrain cell.
const SIGHT_STEP: f32 = 8.0;
/// Physics ticks between looks at the player: ten a second.
const SIGHT_TICKS: u64 = 24;
/// How long a bird remembers where it last saw another, seconds.
pub const MEMORY: f32 = 8.0;

/// A catch with an identity, so a theft is counted once however many feet it
/// passes through.
#[derive(Clone, Copy, Debug)]
pub struct Catch {
    pub id: u32,
    pub fish: bool,
}

/// Where a bird last knew another to be.
#[derive(Clone, Copy, Debug)]
pub struct Sighting {
    pub who: usize,
    pub pos: Vec3,
    pub vel: Vec3,
    /// Seconds since it was last seen or heard.
    pub age: f32,
}

/// Two birds locked talon to talon: a stiff, force-limited link between their
/// bodies. Each keeps its own weight, wings and power; the link only passes
/// equal and opposite pulls, so the fall and the spin come from the air.
#[derive(Clone, Copy, Debug)]
pub struct Grip {
    pub a: usize,
    pub b: usize,
    pub t: f32,
    pub start_y: f32,
    /// Radians the pair has turned about the vertical.
    pub angle: f32,
    last_dir: Vec3,
    /// The pair's built-in twist, radians: which way it spins.
    twist: f32,
    /// Seconds the link has spent past its grip force.
    overload: f32,
    /// The legs start at full stretch and draw in.
    rest: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Player,
    /// Flies with the player and answers a call.
    Wingmate,
    /// A raptor that attacks the player's side.
    Rival,
    /// A corvid that harasses with repeated passes.
    Mobber,
    /// Carries a catch home; drops it when pressed hard enough.
    Carrier,
    /// Hunted.
    Prey,
    /// A practice target: flies a straight course and presents its feet.
    Lure,
    /// Soars, scavenges, and stays out of fights.
    Soarer,
    /// Goes for the nest, not for you: dodges, and raids while it sits over it.
    Raider,
    /// Waits low and slow by cover, and strikes whatever passes with its back to it.
    Ambusher,
}

pub struct Actor {
    pub bird: Bird,
    /// Position and feet at the previous tick, for swept contact and drawing.
    pub prev: Vec3,
    pub prev_feet: Vec3,
    pub role: Role,
    pub team: u8,
    pub name: String,
    /// 0..nerve: how much more it will take before breaking off.
    pub resolve: f32,
    /// Full nerve, which resolve grows back to: 100, more or less by difficulty.
    pub nerve: f32,
    /// Seconds a raider struck while its nerve is low keeps off the nest.
    pub shaken: f32,
    /// An ambusher has sprung and is fighting; it lurks again once it has
    /// lost its quarry.
    pub sprung: bool,
    pub tactic: Tactic,
    pub intent: Intent,
    pub think_in: f32,
    pub target: Option<usize>,
    pub home: Vec3,
    /// Seconds before talons can strike again.
    pub cooldown: f32,
    /// Left the area, caught, or downed.
    pub gone: bool,
    /// Carrying a catch (a fish or carrion).
    pub carrying: Option<Catch>,
    /// How pressed a carrier feels, 0..1.
    pub pressure: f32,
    pub tactic_t: f32,
    /// A wingmate answering the player's call, seconds left.
    pub called: f32,
    /// 0..1, this bird's own caution: how much height it wants before a pass.
    pub rng_mark: f32,
    /// Seconds since a hostile bird last sat on this one's tail.
    pub harried: f32,
    /// A talon pass in progress: target and closest distance so far.
    pub pass: Option<(usize, f32)>,
    /// What this bird knows of its quarry: it can only act on what it saw.
    pub sighting: Option<Sighting>,
    /// An evolved ace's aim (see aces.rs), if this bird is one.
    pub ace: Option<Arc<Brain>>,
}

impl Actor {
    pub fn new(bird: Bird, role: Role, team: u8, name: &str, home: Vec3, seed: u64) -> Actor {
        Actor {
            prev: bird.pos,
            prev_feet: bird.feet(),
            bird,
            role,
            team,
            name: name.to_string(),
            resolve: 100.0,
            nerve: 100.0,
            shaken: 0.0,
            sprung: false,
            tactic: Tactic::Patrol,
            intent: Intent::default(),
            think_in: 0.0,
            target: None,
            home,
            cooldown: 0.0,
            gone: false,
            carrying: None,
            pressure: 0.0,
            tactic_t: 0.0,
            called: 0.0,
            rng_mark: Rng::new(seed).unit(),
            harried: 0.0,
            pass: None,
            sighting: None,
            ace: None,
        }
    }

    /// A raider hit or passed close while its nerve is low gives the nest up a while.
    fn shake(&mut self) {
        if self.role == Role::Raider && self.resolve < 60.0 {
            self.shaken = 8.0;
        }
    }

    pub fn active(&self) -> bool {
        !self.gone && self.bird.crashed.is_none()
    }
}

/// What a sortie asks of the player.
#[derive(Clone)]
pub enum Goal {
    /// Fly through the rings in order.
    Rings(Vec<Ring>),
    /// Gain this much height while flapping less than a tenth of the time.
    Soar { gain: f32 },
    /// Reach this airspeed, then pull out and level off above 15 m.
    Stoop { speed: f32 },
    /// Reverse direction through a climbing, banked turn.
    Wingover,
    /// Catch this many prey.
    Hunt(u32),
    /// Every hostile bird driven off.
    DriveOff,
    /// Steal this many catches in the air. With more than one, each but the
    /// last has to be carried to the place given, then fly back for the next.
    Pirate(u32, Vec3),
    /// Lock talons, fall a real distance together, let go and recover.
    Grapple { fall: f32, turns: f32 },
    /// Make this many committed passes at you miss.
    Evade(u32),
    /// Bring what you carry home, here.
    Deliver(Vec3),
    /// Reach this place alive.
    Escape(Vec3),
    /// Keep raiders off the nest for `hold` seconds, or drive them all off.
    Defend { nest: Vec3, hold: f32 },
    /// Nothing: free flight.
    Free,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Running,
    Won,
    Lost(String),
}

#[derive(Clone, Debug)]
pub enum Event {
    Strike {
        by: usize,
        on: usize,
        clean: bool,
        speed: f32,
    },
    Collision,
    /// A close pass with talons out, no contact.
    Pass {
        by: usize,
        on: usize,
        miss: f32,
        loss: f32,
    },
    /// Two birds locked talons.
    Locked {
        a: usize,
        b: usize,
    },
    /// The lock ended: who let go (None if it tore or a bird was lost).
    Unlocked {
        a: usize,
        b: usize,
        by: Option<usize>,
        turns: f32,
        fell: f32,
    },
    Caught {
        by: usize,
    },
    Dropped {
        by: usize,
    },
    Stolen {
        by: usize,
        /// It was already this bird's: a recovery, not a theft.
        own: bool,
    },
    /// A stolen catch left at the ledge.
    Banked,
    DrivenOff(usize),
    Downed(usize),
    Crashed(String),
    Call,
    Ring(usize),
    Technique(String),
    /// A wingmate has gone for a bird committed to a pass at the player.
    Covering {
        by: usize,
        from: usize,
    },
    /// A leader broke, and the birds with it lost heart.
    Shaken(usize),
    Goal,
}

/// Running statistics for the results screen.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub top_speed: f32,
    pub top_g: f32,
    pub strikes: u32,
    pub clean: u32,
    pub taken: u32,
    pub caught: u32,
    pub stolen: u32,
    /// Stolen catches carried to the ledge.
    pub banked: u32,
    /// Committed passes at the player that missed.
    pub evaded: u32,
    /// The player's best talon lock: turns and metres fallen.
    pub grip_turns: f32,
    pub grip_fell: f32,
    pub driven: u32,
    pub climbed: f32,
    pub flapping: f32,
    pub seconds: f32,
}

pub struct Sortie {
    pub world: World,
    pub actors: Vec<Actor>,
    pub loose: Vec<Loose>,
    pub grips: Vec<Grip>,
    pub feathers: Vec<Feather>,
    pub flock: Option<Flock>,
    pub goal: Goal,
    pub ring: usize,
    pub outcome: Outcome,
    pub events: Vec<Event>,
    pub stats: Stats,
    pub moves: Moves,
    pub time: f32,
    pub limit: Option<f32>,
    pub centre: Vec3,
    /// How far from the centre counts as having left.
    pub arena: f32,
    acc: f32,
    flock_acc: f32,
    /// The point the rivals' mind expects the player at, `HORIZON` ahead.
    pub ghost: Option<Vec3>,
    start_height: f32,
    stoop_reached: bool,
    pub dusk: f32,
    /// The player's own target, for the HUD and for calls.
    pub lock: Option<usize>,
    /// Physics ticks run so far.
    pub ticks: u64,
    pub respawn: bool,
    /// Every actor's position this tick, for pass scoring.
    positions: Vec<Vec3>,
    next_catch: u32,
    /// Catches the player has already been credited with stealing.
    stolen_ids: Vec<u32>,
    /// A rival has the player in sight right now.
    pub watched: bool,
    /// Tests: the mind watches even with no rival in sight.
    pub always_watched: bool,
    /// The player's flight as the rivals saw it, ten samples a second.
    pub shadow: Vec<Vec<Sample>>,
    /// A locked talon pair let go and the player is now pulling out.
    grapple_released: bool,
    /// What the chosen difficulty changes (nothing by default).
    pub tuning: Tuning,
    /// How far the nest has been raided, 0..100 (`Goal::Defend`).
    pub raid: f32,
}

impl Sortie {
    pub fn new(world: World, player: Bird, goal: Goal, centre: Vec3) -> Sortie {
        let start_height = player.pos.y;
        let actors = vec![Actor::new(
            player,
            Role::Player,
            PLAYER_TEAM,
            "YOU",
            centre,
            1,
        )];
        Sortie {
            world,
            actors,
            loose: Vec::new(),
            grips: Vec::new(),
            feathers: Vec::new(),
            flock: None,
            goal,
            ring: 0,
            outcome: Outcome::Running,
            events: Vec::new(),
            stats: Stats::default(),
            moves: Moves::default(),
            time: 0.0,
            limit: None,
            centre,
            arena: 1400.0,
            acc: 0.0,
            flock_acc: 0.0,
            ghost: None,
            start_height,
            stoop_reached: false,
            dusk: 0.0,
            lock: None,
            ticks: 0,
            respawn: false,
            positions: Vec::new(),
            next_catch: 1,
            stolen_ids: Vec::new(),
            watched: false,
            always_watched: false,
            shadow: Vec::new(),
            grapple_released: false,
            tuning: Tuning::default(),
            raid: 0.0,
        }
    }

    pub fn player(&self) -> Option<&Actor> {
        self.actors.first()
    }

    pub fn add(
        &mut self,
        sp: Species,
        role: Role,
        team: u8,
        name: &str,
        pos: Vec3,
        heading: f32,
    ) -> usize {
        let speed = sp.v_best * 1.1;
        let bird = Bird::new(sp, pos, heading, speed);
        let seed = (self.actors.len() as u64)
            .wrapping_mul(7919)
            .wrapping_add(self.world.seed);
        let mut a = Actor::new(bird, role, team, name, pos, seed);
        a.tactic = match role {
            Role::Carrier => Tactic::Carry,
            Role::Prey => Tactic::Wander,
            Role::Soarer => Tactic::Soar,
            Role::Wingmate => Tactic::Escort,
            _ => Tactic::Patrol,
        };
        if role == Role::Carrier {
            a.carrying = Some(self.new_catch(true));
            a.bird.cargo = 0.3;
        }
        self.actors.push(a);
        self.actors.len() - 1
    }

    /// A new, never-before-seen catch.
    pub fn new_catch(&mut self, fish: bool) -> Catch {
        let id = self.next_catch;
        self.next_catch += 1;
        Catch { id, fish }
    }

    /// How far between the last tick and the next the world is now, 0..1,
    /// for drawing between physics ticks.
    pub fn blend(&self) -> f32 {
        (self.acc / STEP).clamp(0.0, 1.0)
    }

    /// Whether bird `i` can see bird `j` now: inside its range (shortened by
    /// the dark, unless it has an owl's eyes, and by a target hiding low over
    /// trees), outside the small blind cone behind its head, and with no
    /// ground in the way. Close by, it hears unsilenced wings as well.
    pub fn can_see(&self, i: usize, j: usize) -> bool {
        let (Some(me), Some(them)) = (self.actors.get(i), self.actors.get(j)) else {
            return false;
        };
        let (eye, at) = (me.bird.pos, them.bird.pos);
        let gap = at - eye;
        let d = gap.length();
        let hears = d < 60.0 && !them.bird.sp.silent && them.bird.flap > 0.1;
        if hears || d < 12.0 {
            return true;
        }
        let owl = me.bird.sp.silent;
        let mut range = 900.0
            * if owl {
                0.75 + 0.25 * self.dusk
            } else {
                1.0 - 0.75 * self.dusk
            };
        let w = &self.world;
        if them.bird.tele.agl < 26.0 && w.woodland(at.x, at.z) > 0.25 {
            range *= 0.3;
        }
        if d > range || (d > 60.0 && gap.normalize_or_zero().dot(me.bird.fwd()) < -0.85) {
            return false;
        }
        let steps = (d / SIGHT_STEP).ceil() as usize;
        (1..steps).all(|k| {
            let p = eye + gap * (k as f32 / steps as f32);
            p.y > w.surface(p.x, p.z)
        })
    }

    /// Bird `i` looks around: its quarry is whoever it can see (the bird it
    /// is already after, then the player, then the nearest), and what it
    /// cannot see it can only remember.
    fn sense(&mut self, i: usize) {
        let Some(me) = self.actors.get(i) else { return };
        let mine = me.sighting.map(|s| s.who).or(me.target);
        // A skua is a pirate: whoever carries something comes first.
        let pirate = me.bird.sp.name == crate::species::SKUA.name;
        let carriers = self
            .actors
            .iter()
            .enumerate()
            .filter(move |(j, a)| pirate && *j != i && a.carrying.is_some())
            .map(|(j, _)| j);
        let order = carriers.chain(mine).chain(std::iter::once(0)).chain(
            self.actors
                .iter()
                .enumerate()
                .filter(|(j, a)| *j != i && a.active() && Sortie::hostile(me, a))
                .map(|(j, _)| j),
        );
        let seen = order
            .filter(|&j| {
                j != i
                    && self
                        .actors
                        .get(j)
                        .is_some_and(|a| a.active() && Sortie::hostile(me, a))
            })
            .find(|&j| self.can_see(i, j));
        let now = seen.and_then(|j| {
            self.actors.get(j).map(|a| Sighting {
                who: j,
                pos: a.bird.pos,
                vel: a.bird.vel,
                age: 0.0,
            })
        });
        if let Some(a) = self.actors.get_mut(i) {
            a.sighting = now.or_else(|| {
                a.sighting
                    .map(|s| Sighting {
                        age: s.age + 0.1,
                        ..s
                    })
                    .filter(|s| s.age < MEMORY)
            });
        }
    }

    pub fn hostile(a: &Actor, b: &Actor) -> bool {
        match (a.team, b.team) {
            (x, y) if x == y => false,
            (PLAYER_TEAM, _) => true,
            (ENEMY_TEAM, PLAYER_TEAM) => true,
            // Rivals also hunt prey and rob carriers when nothing else is near.
            (ENEMY_TEAM, PREY_TEAM) => true,
            _ => false,
        }
    }

    /// Advances by `dt` seconds of real time, in fixed ticks. `ctrl` is the
    /// player's controls; `mind` watches and is asked for its expectations.
    pub fn update(&mut self, dt: f32, ctrl: Controls, mind: &mut Mind) {
        if self.outcome != Outcome::Running && !matches!(self.goal, Goal::Free) {
            return;
        }
        if let Some(p) = self.actors.first_mut() {
            p.bird.ctrl = ctrl;
        }
        self.acc = (self.acc + dt).min(0.25);
        while self.acc >= STEP {
            self.acc -= STEP;
            self.tick(mind);
        }
        self.flock_acc += dt;
        if self.flock_acc >= 1.0 / 30.0 {
            let step = self.flock_acc.min(0.1);
            self.flock_acc = 0.0;
            self.step_flock(step);
        }
        self.feathers.retain_mut(|f| {
            f.age += dt;
            f.vel = f.vel * (1.0 - 2.5 * dt).max(0.0) + vec3(0.0, -1.2 * dt, 0.0);
            f.pos += f.vel * dt;
            f.age < 3.0
        });
    }

    fn step_flock(&mut self, dt: f32) {
        let Some(flock) = self.flock.as_mut() else {
            return;
        };
        let mut threats = Vec::new();
        for (i, a) in self.actors.iter().enumerate() {
            if !a.active() || !matches!(a.role, Role::Player | Role::Rival) {
                continue;
            }
            let ghost = if i == 0 {
                self.ghost.unwrap_or(a.bird.pos + a.bird.vel * HORIZON)
            } else {
                a.bird.pos + a.bird.vel * HORIZON
            };
            threats.push(Threat {
                p: a.bird.pos,
                ghost,
                radius: 18.0 + a.bird.vel.length() * 0.6,
            });
        }
        flock.step(dt, &self.world, &threats);
    }

    fn tick(&mut self, mind: &mut Mind) {
        self.ticks += 1;
        self.time += STEP;
        self.world.step(STEP);
        let n = self.actors.len();
        // Brains think ten times a second, staggered.
        for i in 1..n {
            let due = self
                .actors
                .get(i)
                .is_some_and(|a| a.think_in <= 0.0 && a.active());
            if due {
                self.sense(i);
                let intent = ai::think(self, i);
                let mut drop = false;
                let covering = self.actors.get(i).and_then(|a| {
                    let j = intent.target?;
                    let newly = a.role == Role::Wingmate
                        && a.called <= 0.0
                        && a.target != Some(j)
                        && intent.tactic == Tactic::Attack;
                    let at_you = self.actors.get(j).is_some_and(|o| o.target == Some(0));
                    (newly && at_you).then_some(j)
                });
                if let Some(from) = covering {
                    self.events.push(Event::Covering { by: i, from });
                }
                if let Some(a) = self.actors.get_mut(i) {
                    a.think_in = if intent.urgent { 0.0 } else { 0.1 };
                    if a.tactic != intent.tactic {
                        a.tactic = intent.tactic;
                        a.tactic_t = 0.0;
                    }
                    a.target = intent.target;
                    a.pressure = intent.pressure;
                    if a.role == Role::Ambusher {
                        match intent.tactic {
                            Tactic::Attack => a.sprung = true,
                            Tactic::Patrol | Tactic::Lurk => a.sprung = false,
                            _ => {}
                        }
                    }
                    drop = intent.drop;
                    a.intent = intent;
                }
                if drop {
                    self.drop_cargo(i);
                }
            }
            if let Some(a) = self.actors.get_mut(i) {
                a.think_in -= STEP;
                a.tactic_t += STEP;
                a.called = (a.called - STEP).max(0.0);
                let ctrl = ai::controls(&a.bird, &a.intent, &self.world);
                a.bird.ctrl = ctrl;
            }
        }
        for a in &mut self.actors {
            a.prev = a.bird.pos;
            a.prev_feet = a.bird.feet();
            a.cooldown = (a.cooldown - STEP).max(0.0);
            if !a.gone {
                a.bird.step(&self.world, STEP);
            }
        }
        self.step_grips();
        self.contacts();
        self.step_loose();
        self.watch_player(mind);
        self.bookkeeping();
    }

    /// The mind watches the player only while a rival has eyes on it.
    fn watch_player(&mut self, mind: &mut Mind) {
        let sampling = self.ticks.is_multiple_of(SIGHT_TICKS);
        let Some(p) = self.actors.first() else { return };
        let rivals: Vec<(usize, Vec3)> = self
            .actors
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, a)| a.active() && Sortie::hostile(a, p) && a.team == ENEMY_TEAM)
            .map(|(j, a)| (j, a.bird.pos))
            .collect();
        if sampling {
            let seen = self.always_watched || rivals.iter().any(|(j, _)| self.can_see(*j, 0));
            if seen && !self.watched {
                mind.begin();
            }
            self.watched = seen;
        }
        let Some(p) = self.actors.first() else { return };
        let b = &p.bird;
        if !self.watched || !p.active() || b.perched {
            // Whatever it did unseen is not in the recording: end the run,
            // so playback never joins two moments that were not 0.1 s apart.
            if self.shadow.last().is_some_and(|run| !run.is_empty()) {
                self.shadow.push(Vec::new());
            }
            return;
        }
        let rival = rivals
            .iter()
            .map(|(_, r)| *r)
            .filter(|r| (*r - b.pos).length() < 300.0)
            .min_by(|x, y| (*x - b.pos).length().total_cmp(&(*y - b.pos).length()));
        let sight = Sight {
            p: b.pos,
            v: b.vel,
            accel: vec3(0.0, 0.0, 0.0),
            jerk: vec3(0.0, 0.0, 0.0),
            bank: b.tele.bank,
            load: b.tele.load,
            tuck: b.tuck,
            flap: b.flap,
            agl: b.tele.agl,
            rival,
        };
        mind.watch(STEP, &sight);
        if sampling {
            self.ghost = Some(mind.ghost(&sight));
            mind.train(2);
            let sample = Sample {
                pos: b.pos,
                vel: b.vel,
                bank: b.tele.bank,
            };
            match self.shadow.last_mut() {
                Some(run) => run.push(sample),
                None => self.shadow.push(vec![sample]),
            }
        }
    }

    /// Holds locked pairs together: a spring and damper at the feet, limited
    /// to what the feet can hold, pulling equally and oppositely.
    fn step_grips(&mut self) {
        let mut ended: Vec<(usize, Option<usize>)> = Vec::new();
        let mut shed: Vec<(Vec3, Vec3, u32)> = Vec::new();
        for (k, g) in self.grips.iter_mut().enumerate() {
            let (Some(pa), Some(pb)) = (self.actors.get(g.a), self.actors.get(g.b)) else {
                ended.push((k, None));
                continue;
            };
            if !pa.active() || !pb.active() {
                ended.push((k, None));
                continue;
            }
            g.t += STEP;
            let (ma, mb) = (pa.bird.mass(), pb.bird.mass());
            let gap = pb.bird.pos - pa.bird.pos;
            let len = gap.length().max(1e-3);
            let n = gap * (1.0 / len);
            let drawn_in = 0.16 * (pa.bird.sp.span + pb.bird.sp.span);
            g.rest = (g.rest - 3.0 * STEP).max(drawn_in);
            let rest = g.rest;
            let mu = ma * mb / (ma + mb);
            let omega = std::f32::consts::TAU * 6.0;
            let raw = mu * omega * omega * (len - rest)
                + 1.6 * mu * omega * (pb.bird.vel - pa.bird.vel).dot(n);
            let hold = pa.bird.sp.grip.max(pb.bird.sp.grip);
            g.overload = if raw.abs() > hold {
                g.overload + STEP
            } else {
                (g.overload - STEP).max(0.0)
            };
            let force = raw.clamp(-hold, hold);
            // Who lets go. A bird without a grip of its own cannot end it.
            let released = [g.a, g.b].into_iter().find(|&who| {
                self.actors
                    .get(who)
                    .is_some_and(|x| g.t > 0.4 && x.bird.sp.grip > 0.0 && !x.bird.ctrl.talons)
            });
            let flat = vec3(n.x, 0.0, n.z);
            if flat.length() > 0.05 {
                let (d, l) = (flat.normalize_or_zero(), g.last_dir);
                g.angle += (l.x * d.z - l.z * d.x).atan2(l.dot(d)).abs();
                g.last_dir = d;
            }
            if let Some(x) = self.actors.get_mut(g.a) {
                x.bird.vel += n * (force * STEP / ma);
                x.bird.grip = Some((n, g.twist));
            }
            if let Some(x) = self.actors.get_mut(g.b) {
                x.bird.vel -= n * (force * STEP / mb);
                x.bird.grip = Some((n * -1.0, g.twist));
            }
            // Feet in each other: nerve drains, and fastest for the bird with
            // the weaker grip. A bird that has none is simply being carried.
            for (me, other) in [(g.a, g.b), (g.b, g.a)] {
                let theirs = self.actors.get(other).map_or(0.0, |o| o.bird.sp.grip);
                let tick = ((self.ticks as usize) + me).is_multiple_of(60);
                if let Some(x) = self.actors.get_mut(me) {
                    let weak = x.bird.sp.grip < theirs * 0.5;
                    x.resolve -= STEP * if weak { 30.0 } else { 9.0 };
                    x.harried = 0.5;
                    if weak {
                        x.bird.injury = (x.bird.injury + 0.08 * STEP).min(1.0);
                    }
                    if tick {
                        shed.push((x.bird.pos, x.bird.vel, x.bird.sp.ventral));
                    }
                }
            }
            if released.is_some() {
                ended.push((k, released));
            } else if g.overload > 0.12 {
                ended.push((k, None));
            }
        }
        for (pos, vel, color) in shed {
            self.shed_feathers(pos, vel, color, 1);
        }
        for (k, by) in ended.into_iter().rev() {
            self.end_grip(k, by);
        }
    }

    fn start_grip(&mut self, i: usize, j: usize) {
        let (Some(a), Some(b)) = (self.actors.get(i), self.actors.get(j)) else {
            return;
        };
        let busy = |k| self.grips.iter().any(|g| g.a == k || g.b == k);
        if busy(i) || busy(j) {
            return;
        }
        let n = (b.bird.pos - a.bird.pos).normalize_or_zero();
        let flat = vec3(n.x, 0.0, n.z);
        let last_dir = if flat.length() > 0.05 {
            flat.normalize_or_zero()
        } else {
            vec3(1.0, 0.0, 0.0)
        };
        let start_y = 0.5 * (a.bird.pos.y + b.bird.pos.y);
        // The side the pair twists to comes from how they met.
        let across = (b.bird.vel - a.bird.vel).cross(n).y;
        let twist = if across >= 0.0 { 0.5 } else { -0.5 };
        self.grips.push(Grip {
            a: i,
            b: j,
            t: 0.0,
            start_y,
            angle: 0.0,
            last_dir,
            twist,
            overload: 0.0,
            rest: (b.bird.pos - a.bird.pos).length(),
        });
        self.events.push(Event::Locked { a: i, b: j });
    }

    fn end_grip(&mut self, k: usize, by: Option<usize>) {
        if k >= self.grips.len() {
            return;
        }
        let g = self.grips.remove(k);
        let turns = g.angle / std::f32::consts::TAU;
        let mut y = g.start_y;
        for who in [g.a, g.b] {
            if let Some(x) = self.actors.get_mut(who) {
                x.bird.grip = None;
                x.cooldown = x.cooldown.max(1.5);
                y = y.min(x.bird.pos.y);
                // The one who lets go has blinked; the one still holding has not.
                x.resolve += match by {
                    Some(b) if b == who => -18.0,
                    Some(_) => 8.0,
                    None => -6.0,
                };
            }
        }
        let fell = g.start_y - y;
        if g.a == 0 || g.b == 0 {
            self.stats.grip_turns = self.stats.grip_turns.max(turns);
            self.stats.grip_fell = self.stats.grip_fell.max(fell);
            self.grapple_released = true;
        }
        self.events.push(Event::Unlocked {
            a: g.a,
            b: g.b,
            by,
            turns,
            fell,
        });
    }

    /// Feathers knocked loose, drifting with the air they fell into.
    fn shed_feathers(&mut self, at: Vec3, vel: Vec3, color: u32, n: usize) {
        let mut rng = Rng::new(self.ticks ^ 0xFEA7 ^ self.feathers.len() as u64);
        if self.feathers.len() > 320 {
            return;
        }
        for _ in 0..n {
            self.feathers.push(Feather {
                pos: at,
                vel: vec3(
                    rng.range(-1.0, 1.0),
                    rng.range(-0.5, 1.0),
                    rng.range(-1.0, 1.0),
                ) * 4.0
                    + vel * 0.3,
                age: rng.range(0.0, 0.5),
                color,
            });
        }
    }

    fn contacts(&mut self) {
        self.positions = self.actors.iter().map(|a| a.bird.pos).collect();
        let n = self.actors.len();
        let mut hits: Vec<(usize, usize, f32, f32)> = Vec::new();
        let mut grabs: Vec<(usize, usize)> = Vec::new();
        let mut bumps: Vec<(usize, usize)> = Vec::new();
        let mut near: Vec<(usize, usize, f32)> = Vec::new();
        for i in 0..n {
            for j in 0..n {
                if i == j {
                    continue;
                }
                let (Some(a), Some(b)) = (self.actors.get(i), self.actors.get(j)) else {
                    continue;
                };
                if !a.active() || !b.active() || !Sortie::hostile(a, b) {
                    continue;
                }
                if a.bird.talons > 0.6 && a.cooldown <= 0.0 {
                    // The feet's path against the target's body and wings,
                    // both moving: the closest approach between ticks.
                    let (d, at) = swept_point(a.prev_feet - b.prev, a.bird.feet() - b.bird.pos);
                    // The reach of open feet: a leg strike lunges out toward
                    // the target (a proposed 0.7 m, generous, tuned so a
                    // well-flown pass connects), and the target has width.
                    // A practice lure is forgiving: it wants to be caught.
                    let practice = match b.role {
                        Role::Lure => 1.4,
                        // Feet are made for small birds: wider reach on prey.
                        Role::Prey => 0.6,
                        _ => 0.0,
                    };
                    let body = a.bird.sp.span * 0.12 + b.bird.sp.span * 0.2 + 0.7 + practice;
                    // The player's feet are drawn to a near miss, as far as
                    // the difficulty allows: it lands, but as a glancing blow.
                    let magnet = if i == 0 { self.tuning.reach } else { 0.0 };
                    let up = b.bird.body_up();
                    let out_of_plane = at.dot(up).abs();
                    let span = (at - up * at.dot(up)).length();
                    let wing = out_of_plane < 0.06 + b.bird.sp.span * 0.06
                        && span < b.bird.sp.span * 0.5 * (1.0 - 0.6 * b.bird.tuck);
                    let rel = (a.bird.vel - b.bird.vel).length();
                    // Low-speed contact with feet presented, or a bird taken
                    // from above: a lock, if this bird's feet can hold one.
                    let presented = b.bird.talons > 0.5 || a.bird.pos.y > b.bird.pos.y + 0.2;
                    if d < body
                        && a.bird.sp.grip > 0.0
                        && rel < GRIP_SPEED
                        && presented
                        && a.bird.grip.is_none()
                        && b.role != Role::Prey
                    {
                        grabs.push((i, j));
                        continue;
                    }
                    if a.bird.grip.is_some() {
                        continue;
                    }
                    if d < body + magnet {
                        hits.push((i, j, (d / body).min(1.0), rel));
                        continue;
                    } else if wing {
                        hits.push((i, j, 1.0, rel));
                        continue;
                    } else if d < 8.0 && rel > 5.0 {
                        near.push((i, j, d));
                    }
                }
                if i < j {
                    let body = (a.bird.sp.span + b.bird.sp.span) * 0.09;
                    let d = swept(a.prev - b.prev, a.bird.pos - b.bird.pos);
                    if d < body && (a.bird.vel - b.bird.vel).length() > 5.0 {
                        bumps.push((i, j));
                    }
                }
            }
        }
        for (i, j) in grabs {
            self.start_grip(i, j);
        }
        for (i, j, core, rel) in hits {
            self.strike(i, j, core, rel);
        }
        for (i, j) in bumps {
            self.bump(i, j);
        }
        // A close pass with talons open frightens, even without contact:
        // the pass is scored at its closest point, when the gap opens again.
        for (i, j, d) in near {
            if let Some(a) = self.actors.get_mut(i) {
                a.pass = match a.pass {
                    Some((t, m)) if t == j => Some((j, m.min(d))),
                    _ => Some((j, d)),
                };
            }
        }
        let mut passes = Vec::new();
        for (i, a) in self.actors.iter_mut().enumerate() {
            let Some((j, m)) = a.pass else { continue };
            let gap = self
                .positions
                .get(j)
                .map(|p| (*p - a.bird.feet()).length())
                .unwrap_or(99.0);
            if gap > m + 2.0 || gap > 8.0 {
                a.pass = None;
                a.cooldown = a.cooldown.max(0.4);
                passes.push((i, j, m));
            }
        }
        for (i, j, m) in passes {
            if j == 0 {
                self.stats.evaded += 1;
            }
            let harm = if j == 0 { self.tuning.harm } else { 1.0 };
            let loss = (14.0 * (1.0 - m / 8.0) + 3.0) * harm;
            if let Some(b) = self.actors.get_mut(j)
                && b.role != Role::Lure
            {
                b.resolve -= loss;
                b.harried = 1.0;
                b.shake();
            }
            self.events.push(Event::Pass {
                by: i,
                on: j,
                miss: m,
                loss,
            });
            if i == 0 || j == 0 {
                let (at, vel, color) = self
                    .actors
                    .get(j)
                    .map_or((vec3(0.0, 0.0, 0.0), vec3(0.0, 0.0, 0.0), 0), |b| {
                        (b.bird.pos, b.bird.vel, b.bird.sp.ventral)
                    });
                self.shed_feathers(at, vel, color, 4);
            }
        }
        // Being sat on: a hostile bird close behind or above wears the nerve
        // down, the way a mob drives a raptor out without touching it.
        let mut worn: Vec<(usize, f32)> = Vec::new();
        for (j, b) in self.actors.iter().enumerate() {
            if !b.active() || matches!(b.role, Role::Prey | Role::Lure) {
                continue;
            }
            let mut wear = 0.0;
            for (i, a) in self.actors.iter().enumerate() {
                if i == j
                    || !a.active()
                    || !Sortie::hostile(a, b)
                    || a.role == Role::Prey
                    || a.role == Role::Carrier
                {
                    continue;
                }
                let rel = a.bird.pos - b.bird.pos;
                let d = rel.length();
                let behind = rel.dot(b.bird.path()) < 0.0 || rel.y > 5.0;
                let hunting =
                    i == 0 || matches!(a.tactic, Tactic::Attack | Tactic::Extend | Tactic::Harry);
                if d < 30.0 && behind && hunting {
                    wear += 5.0 * (1.0 - d / 30.0);
                }
            }
            if wear > 0.0 {
                worn.push((j, wear.min(6.0)));
            }
        }
        for (j, wear) in worn {
            if let Some(b) = self.actors.get_mut(j) {
                b.resolve -= wear * STEP * if j == 0 { self.tuning.harm } else { 1.0 };
                b.harried = 0.3;
            }
        }
    }

    fn strike(&mut self, i: usize, j: usize, core: f32, rel: f32) {
        let (Some(a), Some(b)) = (self.actors.get(i), self.actors.get(j)) else {
            return;
        };
        let clean = core < 0.7 && a.bird.talons > 0.8 && rel > 5.0;
        let (ma, mb) = (a.bird.mass(), b.bird.mass());
        let (va, vb) = (a.bird.vel, b.bird.vel);
        let a_talons_open = a.bird.talons > 0.8;
        let lure = b.role == Role::Lure;
        let prey = b.role == Role::Prey || lure;
        let colour = b.bird.sp.ventral;
        let at = b.bird.pos;
        // Momentum shared through the contact, partly inelastic.
        let dv = (va - vb) * 0.35;
        let harm = if j == 0 { self.tuning.harm } else { 1.0 };
        let mut caught = false;
        if let Some(b) = self.actors.get_mut(j) {
            if prey && (clean || lure || (a_talons_open && rel > 4.0)) {
                b.gone = true;
                caught = true;
            } else {
                let scale = (ma / mb).cbrt();
                let hurt = harm * scale * if clean { 0.22 + rel / 160.0 } else { 0.08 };
                b.bird.injury = (b.bird.injury + hurt.min(0.85)).min(1.0);
                b.resolve -= harm * if clean { 45.0 } else { 15.0 };
                b.shake();
                b.bird.vel += dv * (ma / (ma + mb));
                b.bird.roll_rate +=
                    if clean { 5.0 } else { 2.5 } * if core > 0.3 { 1.0 } else { -1.0 };
                if b.bird.injury >= 1.0 {
                    b.bird.crashed = Some("were brought down");
                }
            }
        }
        if let Some(a) = self.actors.get_mut(i) {
            a.cooldown = 0.9;
            a.bird.vel -= dv * (mb / (ma + mb));
            a.bird.injury = (a.bird.injury + 0.01 + rel / 1500.0).min(1.0);
            if caught {
                a.bird.cargo += 0.35;
                let id = self.next_catch;
                self.next_catch += 1;
                a.carrying = Some(Catch { id, fish: false });
            }
        }
        self.shed_feathers(at, vb, colour, if clean { 40 } else { 14 });
        self.events.push(Event::Strike {
            by: i,
            on: j,
            clean,
            speed: rel,
        });
        if caught {
            self.events.push(Event::Caught { by: i });
            if i == 0 {
                self.stats.caught += 1;
            }
        }
        if i == 0 {
            self.stats.strikes += 1;
            self.stats.clean += u32::from(clean);
        }
        if j == 0 {
            self.stats.taken += 1;
        }
        self.drop_cargo(j);
        if self.actors.get(j).is_some_and(|b| b.bird.crashed.is_some()) {
            self.events.push(Event::Downed(j));
            self.shake_pack(j);
        }
    }

    /// A leader (a named rival) brought down or driven off: the birds that
    /// flew with it, near enough to see, lose heart.
    fn shake_pack(&mut self, leader: usize) {
        let Some(l) = self.actors.get(leader) else {
            return;
        };
        if l.role != Role::Rival {
            return;
        }
        let (team, at) = (l.team, l.bird.pos);
        let mut any = false;
        for (k, a) in self.actors.iter_mut().enumerate() {
            if k != leader && a.team == team && a.active() && (a.bird.pos - at).length() < 500.0 {
                a.resolve -= 30.0;
                a.harried = 1.0;
                any = true;
            }
        }
        if any {
            self.events.push(Event::Shaken(leader));
        }
    }

    fn bump(&mut self, i: usize, j: usize) {
        for k in [i, j] {
            if let Some(a) = self.actors.get_mut(k) {
                a.bird.injury = (a.bird.injury + 0.06).min(1.0);
                a.resolve -= 10.0;
                a.bird.roll_rate += 3.0;
            }
        }
        self.events.push(Event::Collision);
    }

    /// A carrier lets go of its catch: it falls free.
    fn drop_cargo(&mut self, i: usize) {
        let Some(a) = self.actors.get_mut(i) else {
            return;
        };
        let Some(catch) = a.carrying.take() else {
            return;
        };
        a.bird.cargo = 0.0;
        if a.role == Role::Carrier {
            a.tactic = Tactic::Flee;
        }
        self.loose.push(Loose {
            pos: a.bird.feet(),
            vel: a.bird.vel,
            fish: catch.fish,
            id: catch.id,
            dropper: i,
            age: 0.0,
        });
        self.events.push(Event::Dropped { by: i });
    }

    fn step_loose(&mut self) {
        let mut claimed: Vec<usize> = Vec::new();
        let mut airborne = Vec::with_capacity(self.loose.len());
        for mut l in std::mem::take(&mut self.loose) {
            let prev = l.pos;
            // A fish falls with a little drag (about 0.004 m^2 for 0.3 kg).
            let sp = l.vel.length();
            let drag = l.vel * (-0.5 * 1.225 * 0.004 * sp / 0.3);
            l.vel += (drag - Vec3::Y * G) * STEP;
            l.pos += l.vel * STEP;
            l.age += STEP;
            let catcher = self.actors.iter().enumerate().find(|(i, a)| {
                // The bird that let it go must get clear before it can grip again.
                let released =
                    *i != l.dropper || (l.age > 0.7 && (a.bird.feet() - l.pos).length() > 3.0);
                a.active()
                    && a.bird.talons >= 0.5
                    && a.carrying.is_none()
                    && a.role != Role::Prey
                    && !claimed.contains(i)
                    && released
                    && swept(a.prev_feet - prev, a.bird.feet() - l.pos)
                        < 1.0 + a.bird.sp.span * 0.15
            });
            if let Some((i, _)) = catcher {
                claimed.push(i);
                if let Some(a) = self.actors.get_mut(i) {
                    a.carrying = Some(Catch {
                        id: l.id,
                        fish: l.fish,
                    });
                    a.bird.cargo = 0.3;
                }
                let own = i == 0 && self.stolen_ids.contains(&l.id);
                let theirs = i == 0 && !own && l.dropper != 0;
                if theirs {
                    self.stolen_ids.push(l.id);
                    self.stats.stolen += 1;
                }
                self.events.push(Event::Stolen {
                    by: i,
                    own: i == 0 && !theirs,
                });
            } else if l.pos.y >= self.world.surface(l.pos.x, l.pos.z) {
                airborne.push(l);
            }
        }
        self.loose = airborne;
    }

    fn bookkeeping(&mut self) {
        let centre = self.centre;
        let arena = self.arena;
        let mut driven = Vec::new();
        for (i, a) in self.actors.iter_mut().enumerate().skip(1) {
            if a.gone {
                continue;
            }
            // Resolve comes back slowly when nothing hostile is near.
            a.harried = (a.harried - STEP).max(0.0);
            a.shaken = (a.shaken - STEP).max(0.0);
            if a.harried <= 0.0 {
                a.resolve = (a.resolve + 0.45 * STEP).min(a.nerve);
            }
            if a.resolve <= 0.0 && a.tactic != Tactic::Flee {
                a.tactic = Tactic::Flee;
                if a.team == ENEMY_TEAM {
                    driven.push(i);
                }
            }
            let far = (a.bird.pos - centre).length() > arena;
            if far && (a.tactic == Tactic::Flee || a.role == Role::Carrier) {
                a.gone = true;
            }
            if a.bird.crashed.is_some() && !a.gone {
                a.gone = true;
            }
        }
        self.stats.driven += driven.len() as u32;
        self.events
            .extend(driven.iter().map(|&i| Event::DrivenOff(i)));
        for i in driven {
            self.shake_pack(i);
        }
        let Some(p) = self.actors.first_mut() else {
            return;
        };
        let b = &p.bird;
        self.stats.seconds += STEP;
        self.stats.top_speed = self.stats.top_speed.max(b.tele.airspeed);
        self.stats.top_g = self.stats.top_g.max(b.tele.load);
        if b.flap > 0.05 {
            self.stats.flapping += STEP;
        }
        let gain = b.pos.y - self.start_height;
        self.stats.climbed = self.stats.climbed.max(gain);
        if let Some(name) = self.moves.watch(b, STEP) {
            self.events.push(Event::Technique(name));
        }
        // The player's own resolve, worn by being struck and harried.
        p.harried = (p.harried - STEP).max(0.0);
        if p.harried <= 0.0 {
            p.resolve = (p.resolve + 1.0 * STEP).min(100.0);
        }
        if let Some(why) = p.bird.crashed {
            // Once, however many ticks are left in this frame.
            if self.outcome == Outcome::Running && !self.respawn {
                self.events.push(Event::Crashed(why.to_string()));
                if matches!(self.goal, Goal::Free) {
                    self.respawn = true;
                } else {
                    self.outcome = Outcome::Lost(format!("You {why}."));
                }
            }
            return;
        }
        if p.resolve <= 0.0 && self.outcome == Outcome::Running {
            self.outcome = Outcome::Lost("You were driven off.".to_string());
            return;
        }
        self.check_goal();
    }

    /// How many of the enemy still fight: in the air and not fleeing.
    pub fn foes_left(&self) -> usize {
        let fights = |a: &&Actor| a.team == ENEMY_TEAM && a.active() && a.tactic != Tactic::Flee;
        self.actors.iter().filter(fights).count()
    }

    fn check_goal(&mut self) {
        if self.outcome != Outcome::Running {
            return;
        }
        let Some(p) = self.actors.first() else { return };
        let b = &p.bird;
        let won = match &self.goal {
            Goal::Free => false,
            Goal::Rings(rings) => {
                if let Some(r) = rings.get(self.ring) {
                    let d = swept(p.prev - r.pos, b.pos - r.pos);
                    let through = (p.prev - r.pos).dot(r.normal).signum()
                        != (b.pos - r.pos).dot(r.normal).signum();
                    if d < r.radius && through {
                        self.events.push(Event::Ring(self.ring));
                        self.ring += 1;
                    }
                }
                self.ring >= rings.len()
            }
            Goal::Soar { gain } => {
                let share = self.stats.flapping / self.stats.seconds.max(1.0);
                b.pos.y - self.start_height >= *gain && share < 0.1
            }
            Goal::Stoop { speed } => {
                if b.tele.airspeed >= *speed {
                    self.stoop_reached = true;
                }
                self.stoop_reached
                    && b.vel.y > -1.0
                    && b.tele.agl > 15.0
                    && b.tele.airspeed < speed * 0.85
            }
            Goal::Wingover => self.moves.wingovers > 0,
            Goal::Hunt(n) => self.stats.caught >= *n,
            Goal::Pirate(n, ledge) => {
                let holding_stolen = p.carrying.is_some_and(|c| self.stolen_ids.contains(&c.id));
                if holding_stolen && self.stats.banked + 1 < *n && near_home(b.pos, *ledge) {
                    self.bank_catch();
                    return;
                }
                holding_stolen && self.stats.banked + 1 >= *n
            }
            Goal::Evade(n) => self.stats.evaded >= *n && self.moves.breaks > 0,
            Goal::Grapple { fall, turns } => {
                self.grapple_released
                    && self.stats.grip_fell >= *fall
                    && self.stats.grip_turns >= *turns
                    && b.grip.is_none()
                    && b.vel.y > -2.0
                    && b.tele.agl > 10.0
            }
            Goal::DriveOff => {
                self.actors.iter().any(|a| a.team == ENEMY_TEAM) && self.foes_left() == 0
            }
            Goal::Deliver(home) => p.carrying.is_some() && near_home(b.pos, *home),
            Goal::Escape(to) => near_home(b.pos, *to),
            Goal::Defend { nest, hold } => {
                let (nest, hold) = (*nest, *hold);
                let raiding = self
                    .actors
                    .iter()
                    .filter(|a| {
                        a.role == Role::Raider
                            && a.active()
                            && a.tactic != Tactic::Flee
                            && raiding(a.bird.pos, nest)
                    })
                    .count();
                // Slow to raid, and the nest settles again when left alone.
                let rate = if raiding > 0 {
                    raiding as f32 * 1.5
                } else {
                    -0.5
                };
                self.raid = (self.raid + rate * STEP).clamp(0.0, 100.0);
                if self.raid >= 100.0 {
                    self.outcome = Outcome::Lost("The nest was raided.".to_string());
                    return;
                }
                self.time >= hold || self.foes_left() == 0
            }
        };
        if won {
            self.outcome = Outcome::Won;
            self.events.push(Event::Goal);
            return;
        }
        // Failing conditions besides crashing and breaking.
        let carriers_gone = matches!(self.goal, Goal::Pirate(..))
            && p.carrying.is_none()
            && !self
                .actors
                .iter()
                .any(|a| a.active() && a.carrying.is_some())
            && self.loose.is_empty();
        if carriers_gone {
            self.outcome = Outcome::Lost("Every catch got away.".to_string());
        } else if matches!(self.goal, Goal::Deliver(_))
            && p.carrying.is_none()
            && self.loose.is_empty()
            && self.time > 1.0
        {
            self.outcome = Outcome::Lost("You lost what you carried.".to_string());
        } else if matches!(self.goal, Goal::Hunt(_))
            && !self
                .actors
                .iter()
                .any(|a| matches!(a.role, Role::Prey | Role::Lure) && a.active())
        {
            self.outcome = Outcome::Lost("The prey all got away.".to_string());
        } else if let Some(limit) = self.limit
            && self.time > limit
        {
            self.outcome = Outcome::Lost("Out of time.".to_string());
        }
    }

    /// Leaves a stolen catch at the ledge; the feet are free for the next.
    fn bank_catch(&mut self) {
        if let Some(p) = self.actors.get_mut(0) {
            p.carrying = None;
            p.bird.cargo = 0.0;
        }
        self.stats.banked += 1;
        self.events.push(Event::Banked);
    }

    /// The player calls: wingmates in earshot come to its target, and every
    /// rival in earshot now knows where the caller is.
    pub fn call(&mut self) {
        let target = self.lock.or_else(|| self.nearest_hostile(0));
        let Some(p) = self.actors.first() else { return };
        let at = p.bird.pos;
        for a in self.actors.iter_mut().skip(1) {
            if a.role == Role::Wingmate && a.active() && (a.bird.pos - at).length() < 600.0 {
                a.called = 25.0;
                a.target = target;
                a.tactic = Tactic::Attack;
                a.sighting = None;
            }
        }
        let vel = self
            .actors
            .first()
            .map_or(vec3(0.0, 0.0, 0.0), |p| p.bird.vel);
        for a in self.actors.iter_mut().skip(1) {
            if a.team == ENEMY_TEAM && a.active() && (a.bird.pos - at).length() < 700.0 {
                a.sighting = Some(Sighting {
                    who: 0,
                    pos: at,
                    vel,
                    age: 0.0,
                });
            }
        }
        self.events.push(Event::Call);
    }

    pub fn nearest_hostile(&self, i: usize) -> Option<usize> {
        let me = self.actors.get(i)?;
        self.actors
            .iter()
            .enumerate()
            .filter(|(j, a)| *j != i && a.active() && Sortie::hostile(me, a))
            .min_by(|(_, a), (_, b)| {
                (a.bird.pos - me.bird.pos)
                    .length()
                    .total_cmp(&(b.bird.pos - me.bird.pos).length())
            })
            .map(|(j, _)| j)
    }

    /// Cycles the player's target through hostile birds.
    pub fn cycle_lock(&mut self) {
        let Some(p) = self.actors.first() else { return };
        let list: Vec<usize> = self
            .actors
            .iter()
            .enumerate()
            .filter(|(j, a)| *j != 0 && a.active() && Sortie::hostile(p, a))
            .map(|(j, _)| j)
            .collect();
        self.lock = match self.lock.and_then(|l| list.iter().position(|&x| x == l)) {
            Some(k) => list.get(k + 1).copied(),
            None => list.first().copied(),
        };
    }

    #[cfg(test)]
    pub fn sense_for_test(&mut self, i: usize) {
        self.sense(i);
    }

    /// One tick of every grapple's link, with an instant lock.
    #[cfg(test)]
    pub fn link_for_test(&mut self) {
        self.start_grip(0, 1);
        self.step_grips();
    }

    #[cfg(test)]
    pub fn drop_for_test(&mut self, i: usize) {
        self.drop_cargo(i);
    }

    /// The rules brain flying the player's bird, for the tests.
    #[cfg(test)]
    pub fn autopilot(&mut self) -> Controls {
        self.sense(0);
        let mut intent = ai::think(self, 0);
        if let Some(p) = self.actors.first() {
            let b = &p.bird;
            // Goal first: go home with the catch, chase a falling fish.
            let home = match &self.goal {
                Goal::Deliver(h) | Goal::Escape(h) => Some(*h),
                Goal::Pirate(_, ledge) if p.carrying.is_some() => Some(*ledge),
                _ => None,
            };
            let fish = self
                .loose
                .iter()
                .map(|l| l.pos + l.vel * ((l.pos - b.pos).length() / 25.0).min(2.0))
                .min_by(|a, c| (*a - b.pos).length().total_cmp(&(*c - b.pos).length()));
            if intent.tactic != Tactic::Evade {
                if let Some(h) = home {
                    intent.dir = (h + Vec3::Y * 15.0 - b.pos).normalize_or_zero();
                    intent.gain = 1.5;
                    intent.flap = 1.0;
                    intent.tuck = 0.0;
                    intent.talons = false;
                } else if let Some(f) = fish {
                    intent.dir = (f - b.pos).normalize_or_zero();
                    intent.gain = 3.0;
                    intent.flap = 1.0;
                    intent.talons = (f - b.pos).length() < 25.0;
                }
            }
        }
        let Some(p) = self.actors.get_mut(0) else {
            return Controls::default();
        };
        if p.tactic != intent.tactic {
            p.tactic = intent.tactic;
            p.tactic_t = 0.0;
        }
        p.tactic_t += 1.0 / 60.0;
        p.target = intent.target;
        ai::controls(&p.bird, &intent, &self.world)
    }

    /// Puts a crashed player back in the air (free flight only).
    pub fn respawn_player(&mut self) {
        let centre = self.centre;
        let ground = self.world.surface(centre.x, centre.z);
        let Some(p) = self.actors.first_mut() else {
            return;
        };
        let sp = p.bird.sp;
        p.bird = Bird::new(
            sp,
            vec3(centre.x, ground + 220.0, centre.z),
            p.bird.heading(),
            sp.v_best * 1.2,
        );
        p.prev = p.bird.pos;
        p.prev_feet = p.bird.feet();
        p.resolve = 100.0;
        self.moves.interrupt();
        self.ghost = None;
        self.respawn = false;
    }
}

/// Over home: within 50 m across and 60 m up (nests sit in trees and on
/// ledges you cannot fly into).
fn near_home(p: Vec3, home: Vec3) -> bool {
    vec3(p.x - home.x, 0.0, p.z - home.z).length() < 50.0 && p.y - home.y < 60.0
}

/// Sitting over the nest: within 35 m across and 45 m above it.
pub fn raiding(p: Vec3, nest: Vec3) -> bool {
    vec3(p.x - nest.x, 0.0, p.z - nest.z).length() < 35.0 && p.y - nest.y < 45.0
}

/// Closest approach to the origin of a point moving linearly from `a` to `b`
/// over a tick: the swept-contact test.
pub fn swept(a: Vec3, b: Vec3) -> f32 {
    swept_point(a, b).0
}

/// The same, with where the closest point was.
pub fn swept_point(a: Vec3, b: Vec3) -> (f32, Vec3) {
    let d = b - a;
    let l2 = d.dot(d);
    let t = if l2 < 1e-9 {
        0.0
    } else {
        (-a.dot(d) / l2).clamp(0.0, 1.0)
    };
    let p = a + d * t;
    (p.length(), p)
}
