use crate::api::*;
use crate::audio::{self, Cue, Note};
use crate::content::{Library, Look};
use crate::items::{Bag, Cargo, Dice, Place};
use crate::maps::Map;
use crate::settings::{Cmd, Mode, Motion, Rules};
use crate::space::{Hull, Space, WIDTH};
use glam::{Vec3, vec3};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use surf::body::{self, Event, Intent, basis, metres, units};

pub mod replay;
mod traversal;
use replay::{Controls, Lines};
use traversal::Traversal;

pub const DT: f32 = 0.01;
pub const MAX_RECORD: usize = 18_000;

// Grounded surf velocity stores only horizontal components, in surf units.
// Project gravity into the contact plane, then rotate the tangent velocity
// about its normal. Steering changes direction, not surface speed.
fn carve(vel: &mut Vec3, n: Vec3, forward: Vec3, c: Cmd, gravity: f32) -> f32 {
    let mut tangent = *vel - Vec3::Y * (vel.dot(n) / n.y);
    tangent += (n * n.y - Vec3::Y) * gravity * DT;
    if c.fwd > 0.0 {
        let skate = (forward - n * forward.dot(n)).normalize_or_zero();
        let push = (205.0 - tangent.length()).clamp(0.0, 235.0 * DT);
        tangent += skate * push;
    }
    let speed = tangent.length();
    let edge = if c.crouch { 0.55 } else { 1.0 };
    let rate = (540.0 / speed.max(1.0)).min(2.35) * edge;
    tangent = glam::Quat::from_axis_angle(n, -c.side * rate * DT) * tangent;
    let drag = if c.crouch { 0.018 } else { 0.058 };
    let brake = if c.fwd < 0.0 { 660.0 } else { 0.0 };
    tangent *= (1.0 - DT * (drag + brake / speed.max(1.0))).max(0.0);
    vel.x = tangent.x;
    vel.z = tangent.z;
    tangent.y
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Route {
    pub start: Option<Vec3>,
    pub yaw: f32,
    pub pitch: f32,
    pub finish: Option<Vec3>,
    pub best: u32,
    #[serde(deserialize_with = "replay::bounded")]
    pub ghost: Vec<Body>,
    #[serde(default, deserialize_with = "replay::bounded")]
    pub controls: Vec<Controls>,
    #[serde(default)]
    pub practice: bool,
    // Earlier recordings contain only the regular ticks 1, 6, 11, ...
    #[serde(default)]
    pub exact_finish: bool,
    pub top: f32,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Orb {
    pub p: Vec3,
    pub v: Vec3,
    pub life: f32,
    pub color: u32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub time: u64,
    pub props: Vec<Prop>,
    pub lights: Vec<Light>,
    pub rules: Rules,
    pub avatar: Avatar,
    pub bag: Bag,
    pub body: Body,
    pub pitch: f32,
    pub bots: Vec<Bot>,
    pub orbs: Vec<Orb>,
    pub sync: f32,
    pub points: u32,
    pub resets: u32,
    pub chain: u32,
    pub combo: u16,
    pub hurt: u16,
    pub dash: u16,
    pub cooldown: u16,
    pub float: u16,
    pub prism: u16,
    pub prone: f32,
    pub start: Vec3,
    pub seed: u64,
    #[serde(default)]
    pub(crate) dynamics: crate::props::Dynamics,
    #[serde(default)]
    traversal: Traversal,
}
impl World {
    pub fn initial(room: &Room) -> Self {
        let mut dice = Dice(440);
        let avatar = Avatar {
            height: 1.79,
            build: 0.5,
            legs: 0.5,
            coat: 0x1c5361,
            shirt: 0xd3ccb0,
            trim: 0xff8751,
            pants: 0x242e36,
            gloves: 0x26303a,
            boots: 0x4f3931,
            jacket: 2,
            hat: 0,
            mask: false,
            glasses: false,
            headset: true,
            textile: Mat::Fabric,
            outfit: Default::default(),
            ..dice.avatar()
        };
        Self {
            props: room.props.clone(),
            lights: room.lights.clone(),
            time: 0,
            rules: Rules::default(),
            avatar,
            bag: Bag::default(),
            body: Body {
                feet: room.spawn,
                yaw: room.yaw,
                height: avatar.height,
                ..Body::default()
            },
            pitch: 0.0,
            bots: vec![],
            orbs: vec![],
            sync: 1.0,
            points: 0,
            resets: 0,
            chain: 0,
            combo: 0,
            hurt: 0,
            dash: 0,
            cooldown: 0,
            float: 0,
            prism: 0,
            prone: 0.0,
            start: room.spawn,
            seed: 7891,
            dynamics: crate::props::Dynamics::default(),
            traversal: Traversal::default(),
        }
    }
    pub fn parcel(&self, id: u32) -> bool {
        self.bag.items.iter().any(|it| it.place == Place::Floor(id))
    }
    pub fn reset_layout(&mut self, room: &Room) -> Result<Vec3, String> {
        let mut candidate = room.props.clone();
        candidate.extend(self.props.iter().filter(|p| self.parcel(p.id)).cloned());
        let mut space = Space::new(room);
        space.sync(&candidate);
        space.check_parcels(&candidate)?;
        let feet = space
            .spawn(room.spawn, self.avatar.height)
            .ok_or("No clear entry point")?;
        self.props = candidate;
        self.dynamics = crate::props::Dynamics::default();
        self.traversal = Traversal::default();
        self.lights.clone_from(&room.lights);
        self.start = room.spawn;
        Ok(feet)
    }
    // Surf switches the collision hull at the end of the crouch animation.
    // The visible height can already be shorter than the actual hull.
    pub fn hull_height(&self, mover: &body::Body) -> f32 {
        if mover.ducked {
            self.avatar.height * (0.73 - self.prone * 0.37)
        } else {
            self.avatar.height
        }
    }
    pub fn look(&self) -> Look {
        Look {
            avatar: self.avatar,
            gear: self.bag.gear(),
        }
    }
    pub fn speed(&self) -> f32 {
        (self.body.vel * vec3(1.0, 0.0, 1.0)).length()
    }
}

#[derive(Clone, Copy)]
pub struct Particle {
    pub fx: Fx,
    pub speed: Vec3,
    pub fade: f32,
}

#[derive(Clone)]
struct Moment {
    w: World,
    mover: body::Body,
    particles: Vec<Particle>,
    head: f32,
    held: Option<u32>,
    reach: f32,
    running: bool,
    elapsed: u32,
    frames: usize,
    qualified: bool,
}

pub struct Sim {
    pub map: Map,
    pub room: Room,
    pub space: Space,
    pub w: World,
    pub lib: Library,
    pub mover: body::Body,
    pub previous: Body,
    pub head: f32,
    pub held: Option<u32>,
    pub reach: f32,
    pub selected: Option<u32>,
    pub particles: Vec<Particle>,
    pub effects: Vec<Fx>,
    pub notes: Vec<Note>,
    pub enclosure: f32,
    pub notice: String,
    pub notice_time: f32,
    pub linked: f32,
    pub route: Route,
    pub lines: Lines,
    controls: Vec<Controls>,
    qualified: bool,
    pub elapsed: u32,
    pub running: bool,
    pub tape: Vec<Body>,
    pub step_count: u64,
    pub(crate) ground_velocity: Vec3,
    pub(crate) surface_velocity: Vec<Vec3>,
    pub(crate) loose_order: Vec<(f32, usize)>,
    pub(crate) push_group: Vec<usize>,
    checkpoint: Option<Moment>,
    history: VecDeque<Moment>,
    reversing: u8,
    gesture: u8,
    reach_point: Vec3,
}

impl Sim {
    pub fn new(map: Map, room: Room, lib: Library) -> Result<Self, String> {
        let space = Space::new(&room);
        let w = World::initial(&room);
        let mover = body::Body::at(units(room.spawn));
        let mut sim = Self {
            map,
            room,
            space,
            previous: w.body,
            w,
            lib,
            mover,
            head: 0.0,
            held: None,
            reach: 1.7,
            selected: None,
            particles: Vec::with_capacity(384),
            effects: Vec::with_capacity(512),
            notes: Vec::with_capacity(64),
            enclosure: 0.0,
            notice: String::new(),
            notice_time: 0.0,
            linked: 0.0,
            route: Route::default(),
            lines: Lines::default(),
            controls: vec![],
            qualified: false,
            elapsed: 0,
            running: false,
            tape: vec![],
            step_count: 0,
            ground_velocity: Vec3::ZERO,
            surface_velocity: vec![],
            loose_order: vec![],
            push_group: vec![],
            checkpoint: None,
            history: VecDeque::new(),
            reversing: 0,
            gesture: 0,
            reach_point: Vec3::ZERO,
        };
        sim.travel(sim.room.spawn, sim.room.yaw)?;
        sim.population();
        Ok(sim)
    }

    pub fn say(&mut self, msg: impl Into<String>) {
        self.notice = msg.into();
        self.notice_time = 2.6;
    }
    pub fn sound(&mut self, cue: Cue, p: Vec3, gain: f32, tone: f32) {
        if self.notes.len() < 64 {
            self.notes.push(Note(cue, p, gain, tone));
        }
    }
    pub fn flash(&mut self, kind: FxKind, a: Vec3, color: u32, size: f32, length: f32) {
        self.emit(
            Fx {
                kind,
                a,
                color,
                size,
                life: 1.0,
                ..Fx::default()
            },
            Vec3::ZERO,
            length,
        );
    }
    pub fn emit(&mut self, fx: Fx, speed: Vec3, length: f32) {
        if self.particles.len() < 384 {
            self.particles.push(Particle {
                fx,
                speed,
                fade: DT / length,
            });
        }
    }
    pub fn eye_at(&self, b: Body) -> Vec3 {
        let a = b.feet + Vec3::Y * (b.height - 0.115);
        let off = basis(b.yaw).1 * b.lean * 0.34;
        if off.length_squared() < 0.0001 {
            return a;
        }
        self.space
            .sweep(a, off, Vec3::splat(-0.06), Vec3::splat(0.06), 0)
            .end
    }
    pub fn eye(&self) -> Vec3 {
        self.eye_at(self.w.body)
    }
    pub fn aim(&self) -> Vec3 {
        let (s, c) = self.w.pitch.sin_cos();
        basis(self.w.body.yaw + self.head).0 * c + Vec3::Y * s
    }
    pub fn travel(&mut self, place: Vec3, yaw: f32) -> Result<(), String> {
        let feet = self
            .space
            .spawn(place, self.w.avatar.height)
            .ok_or("Destination blocked")?;
        self.w.start = place;
        self.w.body.yaw = yaw;
        self.w.pitch = 0.0;
        self.place_player(feet);
        self.history.clear();
        Ok(())
    }
    pub fn home(&mut self) -> bool {
        let spawn = |at| self.space.spawn(at, self.w.avatar.height);
        let Some(feet) = spawn(self.w.start).or_else(|| spawn(self.room.spawn)) else {
            self.say("Entry blocked; move an obstruction first");
            return false;
        };
        self.place_player(feet);
        true
    }
    pub fn place_player(&mut self, feet: Vec3) {
        self.running = false;
        self.mover = body::Body::at(units(feet));
        self.w.traversal = Traversal::default();
        self.ground_velocity = Vec3::ZERO;
        self.w.body = Body {
            feet,
            height: self.w.avatar.height,
            yaw: self.w.body.yaw,
            ..Body::default()
        };
        self.w.prone = 0.0;
        self.w.sync = 1.0;
        self.w.hurt = 0;
        self.w.orbs.clear();
        self.previous = self.w.body;
        self.held = None;
        self.head = 0.0;
    }
    pub fn replace(
        &mut self,
        w: World,
        mover: body::Body,
        held: Option<u32>,
        reach: f32,
    ) -> Result<(), String> {
        if !w.traversal_valid() {
            return Err("Invalid traversal state".into());
        }
        self.space.sync(&w.props);
        if let Err(e) = self.space.check_parcels(&w.props) {
            self.space.sync(&self.w.props);
            return Err(e);
        }
        if !self.space.clear(w.body.feet, w.hull_height(&mover)) {
            self.space.sync(&self.w.props);
            return Err("Saved position intersects geometry; session unchanged".into());
        }
        self.w = w;
        self.w.dynamics.sanitize(&self.w.props);
        self.ground_velocity = Vec3::ZERO;
        self.previous = self.w.body;
        self.mover = mover;
        self.head = 0.0;
        self.held = held;
        self.reach = reach;
        self.selected = None;
        self.gesture = 0;
        self.linked = 0.0;
        self.elapsed = 0;
        self.reversing = 0;
        self.notes.clear();
        self.particles.clear();
        self.invalidate();
        self.population();
        Ok(())
    }
    pub fn invalidate(&mut self) {
        self.history.clear();
        self.checkpoint = None;
        self.running = false;
        self.tape.clear();
        self.controls.clear();
    }
    fn moment(&self) -> Moment {
        Moment {
            w: self.w.clone(),
            mover: self.mover,
            held: self.held,
            particles: self.particles.clone(),
            head: self.head,
            reach: self.reach,
            running: self.running,
            elapsed: self.elapsed,
            frames: self.tape.len(),
            qualified: self.qualified,
        }
    }
    fn restore(&mut self, m: Moment) {
        self.w = m.w;
        self.mover = m.mover;
        self.held = m.held;
        self.reach = m.reach;
        self.running = m.running && self.tape.len() >= m.frames;
        self.gesture = 0;
        self.previous = self.w.body;
        self.particles = m.particles;
        self.space.sync(&self.w.props);
        self.elapsed = m.elapsed;
        self.tape.truncate(m.frames);
        self.controls.truncate(m.frames);
        self.qualified = m.qualified;
        self.head = m.head;
    }
    pub fn route_key(&mut self) {
        if self.route.start.is_none() || self.route.finish.is_some() {
            if self.lines.capacity() <= self.route.ghost.len() {
                self.say("Recording budget full / clear a slot in Routes");
                return;
            }
            if self.route.finish.is_some() {
                let Some(i) = (0..replay::NAMES.len()).find(|&i| self.line(i).is_none()) else {
                    self.say("All lines full / clear a slot in Routes");
                    return;
                };
                self.select_line(i);
            }
            self.stop_line();
            self.route = Route {
                start: Some(self.w.body.feet),
                yaw: self.w.body.yaw,
                pitch: self.w.pitch,
                ..Route::default()
            };
            self.running = true;
            self.qualified = false;
            self.say(format!(
                "{}   /   Practice   /   Set finish gate",
                self.lines.name()
            ));
        } else if self
            .route
            .start
            .is_some_and(|p| p.distance(self.w.body.feet) > 3.0)
        {
            self.route.finish = Some(self.w.body.feet);
            if !self.running {
                self.say("Gates set / F6 to race");
            }
        } else {
            self.say("Move at least 3 m from the start");
        }
    }
    pub fn retry(&mut self) {
        if let Some(start) = self.route.start {
            // Travel may search for an alternate spawn. A timed start may not.
            if !self.space.clear(start, self.w.avatar.height) {
                self.say("Start gate blocked / move the obstruction before retrying");
                return;
            }
            self.w.start = start;
            self.w.body.yaw = self.route.yaw;
            self.place_player(start);
            self.w.pitch = self.route.pitch;
            self.stop_line();
            self.running = true;
            self.qualified = self.route.finish.is_some();
            self.say(format!("{}   /   GO", self.lines.name()));
        } else {
            self.say("Set a start gate first");
        }
    }
    fn record(&mut self, c: Cmd) {
        if !self.running {
            return;
        }
        self.route.top = self.route.top.max(self.w.speed());
        self.elapsed = self.elapsed.saturating_add(1);
        if self.elapsed % 5 == 1 {
            self.tape.push(self.w.body);
            self.controls
                .push(Controls::sample(c, self.head, self.w.pitch));
        }
        if self.tape.len() >= MAX_RECORD {
            self.running = false;
            self.say("15 minute route limit");
        } else if self.route.finish.is_some_and(|p| {
            let a = self.previous.feet;
            let d = self.w.body.feet - a;
            let t = ((p - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
            p.distance(a + d * t) < 1.1
        }) {
            self.running = false;
            // Setting the second gate is a practice run. Only retries
            // start with both gates known and use the same finish radius.
            let record = self.route.best == 0
                || (self.qualified && (self.route.practice || self.elapsed < self.route.best));
            let append = self.elapsed % 5 != 1;
            if record && self.tape.len() + usize::from(append) > self.lines.capacity() {
                self.say("No room for recording / clear another slot in Routes");
                return;
            }
            if record {
                self.route.practice = !self.qualified;
                self.route.best = self.elapsed;
                // Leave the rewind tape on its regular cadence. Only the
                // saved line needs a short final interval.
                self.route.exact_finish = true;
                let count = self.tape.len() + usize::from(append);
                self.route.ghost = Vec::with_capacity(count);
                self.route.controls = Vec::with_capacity(count);
                self.route.ghost.extend_from_slice(&self.tape);
                self.route.controls.extend_from_slice(&self.controls);
                if append {
                    self.route.ghost.push(self.w.body);
                    self.route
                        .controls
                        .push(Controls::sample(c, self.head, self.w.pitch));
                }
            }
            self.sound(Cue::Bell, self.eye(), 0.8, 1.5);
            self.say(format!(
                "{}   {:.2} s   /   F6 retry",
                if !self.qualified {
                    "PRACTICE"
                } else if record {
                    "RECORD"
                } else {
                    "OUT"
                },
                self.elapsed as f32 * DT
            ));
        }
    }
    pub fn ghost(&self) -> Option<Body> {
        if !self.running {
            return None;
        }
        if self.elapsed > self.route.best {
            return None;
        }
        let b = self.route.pose(self.elapsed as f32)?;
        (b.feet.distance_squared(self.w.body.feet) >= 0.35).then_some(b)
    }
    pub fn consume(&mut self, id: u32) {
        let Some(item) = self.w.bag.get(id) else {
            return;
        };
        if !self.w.bag.carried(item) {
            return;
        }
        match item.cargo {
            Cargo::Charge => self.w.sync = 1.0,
            Cargo::Float => self.w.float = 1500,
            Cargo::Prism => self.w.prism = 1000,
            _ => return,
        }
        self.w.bag.items.retain_mut(|i| {
            if i.id == id {
                i.count = i.count.saturating_sub(1);
            }
            i.count > 0
        });
        self.sound(Cue::Bell, self.eye(), 0.6, 1.0);
        self.say(format!("{} active", item.name()));
    }
    pub fn drop_item(&mut self, id: u32) -> bool {
        let Some(it) = self.w.bag.get(id) else {
            return false;
        };
        if !self.w.bag.carried(it) || self.w.props.iter().any(|p| p.id == it.parcel_id()) {
            return false;
        }
        let mut prop = it.parcel(self.eye());
        let Some(b) = prop.parts.first() else {
            return false;
        };
        let d = basis(self.w.body.yaw).0 * 1.38;
        let hit = self.space.sweep(prop.pos, d, -b.half, b.half, 0);
        if hit.inside || hit.end.distance(prop.pos) < 0.7 {
            return false;
        }
        prop.pos = hit.end;
        prop.vel = d;
        self.w.props.push(prop);
        if !crate::save::valid_layout(&self.w.props, &self.w.lights)
            || !self.w.bag.transfer(id, Place::Floor(it.parcel_id()), false)
        {
            self.w.props.pop();
            return false;
        }
        self.space.sync(&self.w.props);
        true
    }
    pub fn floor_item(&self) -> Option<u32> {
        let id = self.pointed(3.1)?;
        self.w
            .bag
            .items
            .iter()
            .find(|i| i.place == Place::Floor(id))
            .map(|i| i.id)
    }

    // Change frames only at takeoff and landing, not when walking across
    // a level end. Surf stores only horizontal velocity while grounded.
    fn move_with_escalator(&mut self, c: Cmd) {
        let airborne = self.mover.ground.is_none();
        let belt = self.ride_escalator();
        self.move_player(c);
        let change = if self.mover.ground.is_none() {
            belt
        } else if airborne {
            let landed = self.escalator_velocity();
            vec3(-landed.x, 0.0, -landed.z)
        } else {
            return;
        };
        if change != Vec3::ZERO {
            self.mover.vel += units(change);
            self.w.body.vel = metres(self.mover.vel);
        }
    }

    pub fn tick(&mut self, c: Cmd) {
        if c.rewind {
            if self.reversing == 0 {
                if let Some(m) = self.history.pop_back() {
                    self.restore(m);
                    self.say("REWIND");
                } else {
                    self.say("Start of buffer");
                }
                self.reversing = 7;
            } else {
                self.reversing -= 1;
            }
            return;
        }
        self.reversing = 0;
        if c.mark {
            self.checkpoint = Some(self.moment());
            self.say("Checkpoint stored");
        }
        if c.recall {
            if let Some(m) = self.checkpoint.clone() {
                self.restore(m);
                // A checkpoint can predate a slot change. Restore the
                // world, but never import its timer into the active line.
                self.stop_line();
                self.say("Restored");
            } else {
                self.say("No checkpoint");
            }
            return;
        }
        if c.home {
            self.home();
        }
        if c.ski && self.map == Map::Resort {
            self.w.rules.skis = !self.w.rules.skis;
            self.say(if self.w.rules.skis {
                "SKIS   /   A D carve   S brake   Ctrl tuck"
            } else {
                "On foot"
            });
        }
        if c.route {
            self.route_key();
        }
        if self.w.time.is_multiple_of(25) {
            let limit = (50000 / (1 + self.w.props.iter().map(|p| p.parts.len()).sum::<usize>()))
                .clamp(4, 32);
            while self.history.len() >= limit {
                self.history.pop_front();
            }
            self.history.push_back(self.moment());
        }
        self.previous = self.w.body;
        self.w.time = self.w.time.wrapping_add(1);
        self.step_count = self.step_count.wrapping_add(1);
        for v in [
            &mut self.w.cooldown,
            &mut self.w.hurt,
            &mut self.w.combo,
            &mut self.w.dash,
            &mut self.w.float,
            &mut self.w.prism,
        ] {
            *v = v.saturating_sub(1);
        }
        if self.w.combo == 0 {
            self.w.chain = 0;
        }
        if self.w.hurt == 0 {
            self.w.sync = (self.w.sync + 0.0009).min(1.0);
        }
        self.w.body.kick *= 0.79;
        self.linked *= 0.9;
        self.particles.retain_mut(|p| {
            p.fx.life -= p.fade;
            p.fx.a += p.speed * DT;
            if matches!(p.fx.kind, FxKind::Spark) {
                p.speed.y -= 8.0 * DT;
            }
            if matches!(p.fx.kind, FxKind::Ring) {
                p.fx.size += DT * 2.8;
            }
            p.fx.life > 0.0
        });
        if self.w.time % 20 == 1 {
            self.enclosure = if self.space.ray(self.eye(), Vec3::Y * 6.0).blocked {
                1.0
            } else {
                0.0
            };
        }
        if let Some(n) = c.slot
            && self.w.bag.dock(n).is_some()
        {
            self.w.bag.slot = n;
        }
        if c.wheel != 0 && self.held.is_none() {
            for j in 1..=3 {
                let n = (self.w.bag.slot as i32 + j * c.wheel.signum()).rem_euclid(3) as u8;
                if self.w.bag.dock(n).is_some() {
                    self.w.bag.slot = n;
                    break;
                }
            }
        }
        let throwing = self.held.is_some() && c.pulse;
        if c.interact || throwing {
            self.interact(throwing);
        }
        self.physics(c.wheel);
        self.move_with_escalator(c);
        if c.pulse && !throwing && self.held.is_none() && self.w.cooldown == 0 {
            self.pulse();
        }
        // A lift pulse changes velocity after the movement step. Publish that
        // impulse immediately to the view, recording, and persistence layer.
        self.w.body.vel = metres(self.mover.vel);
        self.opponents();
        self.record(c);
    }

    fn move_player(&mut self, c: Cmd) {
        let before = (self.mover, self.w.prone);
        let mut cv = self.w.rules.movement();
        let height = self.w.avatar.height;
        let p = metres(self.mover.pos);
        let (f, r) = basis(self.w.body.yaw);
        let wish = (f * c.fwd + r * c.side).normalize_or_zero();
        let speed = self.w.speed();
        if c.sprint {
            cv.run *= 1.38;
            cv.maxspeed = cv.maxspeed.max(cv.run);
        }
        if c.walk {
            cv.run *= 0.42;
        }
        if self.w.float > 0 {
            cv.gravity *= 0.48;
        }
        if c.crouch && speed > 4.0 {
            cv.friction *= 0.06;
        }
        let target = if c.prone { 1.0 } else { 0.0 };
        let prone = self.w.prone + (target - self.w.prone).clamp(-0.075, 0.075);
        if prone >= self.w.prone || self.space.clear(p, height * (0.73 - prone * 0.37)) {
            self.w.prone = prone;
        }
        if self.w.prone > 0.05 {
            cv.run *= 0.49;
        }
        if c.dash && self.w.dash == 0 && self.w.rules.motion != Motion::Grounded {
            let dir = if wish == Vec3::ZERO { f } else { wish };
            self.mover.vel += units(dir * 7.0);
            self.w.dash = 105;
            self.sound(Cue::Dash, p, 0.7, 1.0);
            self.flash(FxKind::Ring, p, self.w.bag.gear().glow, 0.24, 0.25);
        }
        let drive = self.traverse(c, wish, cv.gravity);
        let mut jump = c.jump;
        if drive.is_none()
            && self.mover.ground.is_none()
            && c.fresh
            && self.w.rules.motion != Motion::Grounded
        {
            let d = if wish == Vec3::ZERO { f } else { wish };
            let wall = self.space.ray(p + Vec3::Y * 0.66, d * 0.62);
            if wall.blocked && wall.normal.y.abs() < 0.3 {
                let n = wall.normal;
                self.mover.vel += n * (226.0 - self.mover.vel.dot(n)).max(0.0);
                self.mover.vel.y = self.mover.vel.y.max(cv.jump_impulse * 0.88);
                self.sound(Cue::Hop, p, 0.7, 1.26);
                jump = false;
            }
        }
        let wet = self
            .room
            .blocks
            .iter()
            .filter(|b| b.mat == Mat::Water)
            .any(|b| {
                let q = b.rot.conjugate() * (p + Vec3::Y * 0.45 - b.center);
                q.abs().cmple(b.half).all()
            });
        if wet {
            cv.gravity *= 0.16;
            self.mover.vel *= 0.98;
            self.mover.vel.y += if c.jump {
                13.0
            } else if c.crouch {
                -6.0
            } else {
                2.0
            };
        }
        let mut intent = Intent {
            fwd: c.fwd,
            side: c.side,
            yaw: self.w.body.yaw,
            pitch: self.w.pitch,
            jump,
            duck: c.crouch || c.prone || self.w.prone > 0.01,
            ..Intent::default()
        };
        let skiing = self.map == Map::Resort && self.w.rules.skis && !wet && !c.prone;
        let mut launch = 0.0;
        if skiing
            && drive.is_none()
            && let Some(normal) = self.mover.ground
        {
            launch = carve(&mut self.mover.vel, normal, f, c, cv.gravity);
            // The skis supply ground forces, not a second position solver.
            // Leave collisions, jumps and off-snow air strafes to surf.
            intent.fwd = 0.0;
            intent.side = 0.0;
            cv.friction = 0.0;
            if speed > 2.0 && self.w.time.is_multiple_of(32) && (c.side != 0.0 || c.fwd < 0.0) {
                self.sound(Cue::Dash, p, 0.16, 0.85);
            }
        }
        let approach = self.mover.vel * vec3(1.0, 0.0, 1.0);
        // A vault can catch an existing jump. Only that jump's remaining
        // upward momentum can carry us higher if the hands let go.
        let carried_up = (self.mover.vel.y - cv.gravity * DT).max(0.0);
        if let Some(velocity) = drive {
            // The hands supply the force during a pull. Surf still sweeps
            // the full hull exactly once, on the ordinary 100 Hz clock.
            intent = Intent::default();
            cv.gravity = 0.0;
            cv.surf_everything = false;
            self.mover.ground = None;
            self.mover.vel = units(velocity);
        }
        let hull = Hull {
            space: &self.space,
            height,
            prone: self.w.prone,
        };
        let event = self.mover.step(&hull, intent, &cv);
        if drive.is_some() {
            if self.running_vault() {
                // The vertical drive was for this sweep only. Strip it before
                // saves, external impulses or next tick's cancellation, without
                // undoing Surf's horizontal motion or collision response.
                self.mover.vel.y = self.mover.vel.y.max(0.0).min(carried_up);
            } else {
                self.mover.vel = approach;
            }
        }
        // Surf integrates in the old support's frame. Convert once after
        // the step, including landing and walking between different decks.
        // Grounded vertical speed belongs to the support, not the rider.
        if self.mover.ground.is_some() {
            let change = self.ground_velocity - self.support_velocity(self.support());
            self.mover.vel += units(vec3(change.x, 0.0, change.z));
        } else {
            self.mover.vel += units(self.ground_velocity);
        }
        if self.mover.ground.is_none() && launch > 0.0 {
            self.mover.vel.y += launch.min(self.mover.hspeed());
        }
        let feet = metres(self.mover.pos);
        let vel = metres(self.mover.vel);
        if !feet.is_finite() || feet.y < -90.0 || feet.abs().max_element() > 8000.0 {
            if !self.home() {
                (self.mover, self.w.prone) = before;
                self.mover.vel = Vec3::ZERO;
                self.w.body.feet = metres(self.mover.pos);
            }
            self.running = false;
            return;
        }
        // Fade the running cycle while the hands carry the load.
        let climb = self.traversing();
        let stride_speed = speed.min(13.0) * (1.0 - climb);
        let b = &mut self.w.body;
        b.feet = feet;
        b.vel = vel;
        b.ground = self.mover.ground.is_some();
        let [ski, slide, _] = b.gait;
        let fade = |v: f32, on: bool| (v + if on { 0.1 } else { -0.08 }).clamp(0.0, 1.0);
        let sliding = !skiing && b.ground && c.crouch && !c.prone && vel.x.hypot(vel.z) > 4.0;
        b.gait = [
            fade(ski, skiing && drive.is_none()),
            fade(slide, sliding),
            climb,
        ];
        b.height = height * (self.mover.eye / body::EYE - 0.37 * self.w.prone).clamp(0.36, 1.0);
        b.lean += (c.lean - b.lean) * 0.18;
        b.focus += (c.focus as u8 as f32 - b.focus) * 0.22;
        let phase = b.stride;
        b.stride = (phase + stride_speed * DT * 3.6) % std::f32::consts::TAU;
        self.gesture = self.gesture.saturating_sub(1);
        b.hand = if self.gesture > 0 {
            Some(self.reach_point)
        } else {
            self.held
                .and_then(|id| self.w.props.iter().find(|p| p.id == id).map(|p| p.pos))
        };
        let step = !skiing
            && b.ground
            && phase.sin().is_sign_positive() != b.stride.sin().is_sign_positive();
        if step || matches!(event, Some(Event::Land { .. })) {
            let floor = self.space.sweep(
                feet,
                Vec3::NEG_Y * 0.24,
                vec3(-WIDTH, 0.0, -WIDTH),
                vec3(WIDTH, 0.05, WIDTH),
                0,
            );
            let gain = if step {
                (speed * 0.064).min(0.48)
            } else {
                0.63
            };
            self.sound(Cue::Step, feet, gain, audio::surface(floor.mat));
        }
        if event == Some(Event::Jump) {
            self.sound(Cue::Hop, feet, 0.42, 1.0);
        }
    }
    pub fn reach_for(&mut self, pos: Vec3) {
        self.gesture = 26;
        self.reach_point = pos;
    }
    pub fn gather(&mut self) {
        self.effects.clear();
        self.effects.extend(self.particles.iter().map(|p| p.fx));
        for o in &self.w.orbs {
            self.effects.push(Fx {
                kind: FxKind::Orb,
                a: o.p,
                color: o.color,
                size: 0.13,
                life: 1.0,
                ..Fx::default()
            });
        }
        for i in &self.w.bag.items {
            if let Place::Floor(id) = i.place
                && let Some(p) = self.w.props.iter().find(|p| p.id == id)
            {
                self.effects.push(Fx {
                    kind: FxKind::Marker,
                    a: p.pos + Vec3::Y * 0.21,
                    color: i.color(),
                    size: 0.08,
                    life: 1.0,
                    ..Fx::default()
                });
            }
        }
        for (p, color) in [(self.route.start, 0x50ffce), (self.route.finish, 0xff8545)] {
            if let Some(a) = p {
                self.effects.push(Fx {
                    kind: FxKind::Marker,
                    a: a + Vec3::Y,
                    color,
                    size: 0.64,
                    life: 1.0,
                    ..Fx::default()
                });
            }
        }
        if self.w.rules.mode == Mode::Creative
            && let Some(p) = self.w.props.iter().find(|p| Some(p.id) == self.selected)
        {
            self.effects.push(Fx {
                kind: FxKind::Ring,
                a: p.pos,
                color: 0x52ffe3,
                size: 0.46,
                life: 1.0,
                ..Fx::default()
            });
        }
    }
}
