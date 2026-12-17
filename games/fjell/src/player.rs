//! The climber: walking, climbing on two ice axes, hanging on a rope,
//! skiing (carving, jumps), flying and tumbling. Simple rigid-point
//! dynamics on the heightfield: gravity, ground contact, edge grip that
//! turns sideways slip into speed along the skis, a rope that catches a
//! fall as a distance constraint.

use crate::world::{Terrain, WALKABLE};
use glam::{Vec2, Vec3};
use seed::Rng;
use seed::num::wrap_angle;
use ::world::terrain::Ground as _;

pub const GRAVITY: f32 = 9.81;
pub const EYE: f32 = 1.65;

// The new stances and leans, in numbers (the owner tunes these by hand).
/// How far down a full crouch takes the eyes, m.
pub const CROUCH: f32 = 0.45;
/// How far the head turns from the body's heading either way, radians (110°).
pub const NECK: f32 = 1.92;
/// How fast A/D turn the body walking, or on a rope, radians a second.
pub const WALK_TURN: f32 = 2.4;
/// The body's middle over the feet, m: what it turns about in the air.
pub const MIDDLE: f32 = 0.95;
/// How much edge a full Q/E lean adds, in units of a full A/D carve.
pub const LEAN_EDGE: f32 = 0.7;
/// How far the view rolls with a full lean on snow, radians.
pub const LEAN_ROLL: f32 = 0.12;
/// Weight fully forward: the skis turn this much faster and grip this much more
/// (back: as much slower and looser), and run with this much less drag.
pub const FORE_TURN: f32 = 0.3;
pub const FORE_GRIP: f32 = 0.25;
pub const FORE_DRAG: f32 = 0.1;
/// A full crouch edges this much less.
pub const CROUCH_EDGE: f32 = 0.4;
/// Crouched, the legs take this many m/s more of a blow before it is a crash.
pub const ABSORB: f32 = 8.0;
/// Crouched, the legs reach down this fast, m/s, to keep the skis on the snow.
pub const REACH_DOWN: f32 = 1.5;
/// A jump from a full crouch is this much stronger.
pub const POP: f32 = 0.5;
/// In the air: turning pushed at this rate, radians/s², up to this fast,
/// radians/s, both this much more when tucked.
pub const AIR_TURN: f32 = 7.0;
pub const AIR_SPIN: f32 = 4.0;
pub const TUCK_SPIN: f32 = 0.6;
/// A landing turned off by more than this (radians) is crooked: it throws the
/// skier off balance (`CROOKED`).
pub const LAND_CLEAN: f32 = 0.35;
/// Balance (the owner tunes these by hand): past `STUMBLE` a stumble, past
/// `FALL` a fall; it comes back at `BALANCE_BACK` a second.
pub const STUMBLE: f32 = 0.6;
pub const FALL: f32 = 1.2;
pub const BALANCE_BACK: f32 = 0.5;
/// What a stumble costs of the speed.
pub const STUMBLE_LOSS: f32 = 0.3;
/// Balance lost: for each radian a landing is turned past clean; for each
/// m/s the legs were still bending when they bottomed out; a second of
/// weight fully back at 15 m/s; a second of the tips fully dug into powder
/// at 10 m/s.
pub const CROOKED: f32 = 2.5;
pub const BOTTOMED: f32 = 0.25;
pub const BACK_UPSET: f32 = 1.0;
pub const DIVE_UPSET: f32 = 0.6;
/// The legs as a spring: stiffness (per kg; about 2.5 bounces a second),
/// damping (1 = none past the first dip), how far they bend and stretch, m.
pub const LEGS_STIFF: f32 = 250.0;
pub const LEGS_DAMPING: f32 = 0.65;
pub const LEGS_BENT: f32 = 0.5;
pub const LEGS_STRETCH: f32 = -0.12;
/// Powder: how hard deep powder holds a ski at a crawl, m/s²; the speed,
/// m/s, at which the skis are half afloat; how much more weight on the tips
/// digs them in (and weight on the tails floats them).
pub const POWDER_SINK: f32 = 3.0;
/// Braking and (all but) stopped (slower than `HELD`, m/s), the skis hold the
/// skier still while the slope pulls along them less than this (of their
/// weight: a plough holds on about 31 degrees).
pub const HELD: f32 = 0.5;
pub const PLOUGH_HOLD: f32 = 0.6;
/// Braking, skis sliding sideways scrape at this friction (of their weight).
pub const SKID: f32 = 1.2;
/// A pole planted as a turn starts turns the skis this much faster while it bites.
pub const POLE_PIVOT: f32 = 0.6;
pub const POWDER_FLOAT: f32 = 12.0;
pub const POWDER_TIPS: f32 = 0.6;

/// How much powder (0..1) slows skis at `speed` with the weight `fore`
/// (-1 back .. 1 forward), m/s²: the skis sink in at a crawl and float up
/// as speed builds.
pub fn powder_sink(powder: f32, speed: f32, fore: f32) -> f32 {
    powder * POWDER_SINK * (1.0 + POWDER_TIPS * fore) / (1.0 + (speed / POWDER_FLOAT).powi(2))
}
/// A crash at this speed or more (m/s; 180 km/h) is one that can kill: runs here pass
/// 130 km/h within seconds of tucking.
pub const SEVERE: f32 = 50.0;
/// Your body's radius, against trunks and branches.
const BODY: f32 = 0.3;
const REACH: f32 = 2.4;
const ARM_SPAN: f32 = 2.1;
const MAX_PITONS: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Walk,
    Ski,
    Air,
    /// On one or two axes.
    Climb,
    /// Hanging from the rope, axes out.
    Hang,
    /// Down after a crash, seconds left.
    Tumble(f32),
}

/// What happened this step, for sounds, the score and the camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Step {
        snow: f32,
    },
    Plant {
        ice: bool,
        at: Vec3,
    },
    Miss,
    Slip,
    Land {
        speed: f32,
    },
    Crash {
        speed: f32,
    },
    /// Thrown off balance, and saved: the legs give, speed is lost.
    Stumble,
    Piton {
        at: Vec3,
    },
    Unclip,
    RopeCatch,
    Jump,
    Skis(bool),
    Tree,
    /// The poles bite: a stroke begins (well timed or not).
    Pole {
        good: bool,
    },
}

/// What the player asks for this step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    /// Strafe (right +) and forward (+), -1..1.
    pub move_x: f32,
    pub move_z: f32,
    pub sprint: bool,
    pub jump: bool,
    /// Swing the left / right axe.
    pub axe: [bool; 2],
    pub skis: bool,
    pub piton: bool,
    pub unclip: bool,
    /// Pay out rope (rappel) while held.
    pub lower: bool,
    /// Push with the poles (double-pole); W at low speed skates.
    pub pole: bool,
    /// Analog triggers held (a pull swings once).
    pub axe_held: [bool; 2],
    /// Lean the body left (-1) or right (+1): Q / E. On snow it puts the skis
    /// on edge beyond what A/D give; in the air it rolls the body.
    pub lean: f32,
    /// Weight forward (+1) or back (-1): the up / down arrows. On snow it loads
    /// the tips or the tails; in the air it pitches the body.
    pub fore: f32,
    /// Crouch, held: Ctrl or C (or Q and E together).
    pub crouch: bool,
}

/// A pole stroke: reach and plant, push, recover.
#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    /// Seconds since it began.
    pub t: f32,
    /// Both poles (a double-pole push) or one (a skating stroke).
    pub double: bool,
    /// -1 left, 1 right: the skating side.
    pub side: f32,
    /// Where the pole tips bite, left and right.
    pub tips: [Vec3; 2],
    /// Push, m/s^2 at a standstill.
    pub power: f32,
}

/// A stroke's phases, seconds.
pub const PLANT: f32 = 0.15;
pub const PUSH: f32 = 0.45;
pub const STROKE: f32 = 0.72;

#[derive(Clone, Copy, Debug)]
pub struct Rope {
    pub anchor: Vec3,
    /// How much rope is out: the most the climber can be from the anchor.
    pub length: f32,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub pos: Vec3,
    pub vel: Vec3,
    /// Where the head looks (the mouse turns it, and only it), within `NECK`
    /// of the body's heading; it is carried round when the body turns.
    pub yaw: f32,
    /// Where the body (and the skis) point: turned by the keys alone, never
    /// by the look.
    pub heading: f32,
    pub pitch: f32,
    pub mode: Mode,
    pub skis: bool,
    pub axes: [Option<Vec3>; 2],
    pub rope: Option<Rope>,
    pub pitons: u32,
    pub stamina: f32,
    pub health: f32,
    /// Seconds off the ground this jump.
    pub air_time: f32,
    /// How hard the edges bite (for sound), 0..1.
    pub carve: f32,
    /// Which way the carve leans, -1..1.
    pub carve_dir: f32,
    /// The pole stroke under way, if any.
    pub stroke: Option<Stroke>,
    /// Seconds left of each axe's swing (for the arms).
    pub swing: [f32; 2],
    /// Distance walked since the last footstep.
    stride: f32,
    pub events: Vec<Event>,
    /// Camera roll, radians (carving lean, tumbling).
    pub roll: f32,
    /// The lean, the weight fore and aft and the crouch as the body has them
    /// (it follows the keys in about a tenth of a second): -1..1, -1..1, 0..1.
    pub lean: f32,
    pub fore: f32,
    pub crouch: f32,
    /// In the air: how far the body has been turned off a clean landing by
    /// the player (pitch forward +, roll right +), radians, and how fast it
    /// is turning (radians a second; it keeps turning until turned back).
    pub tilt: Vec2,
    pub spin: Vec2,
    /// The view's roll and pitch as the skier left the snow, which a turn in
    /// the air adds to; and the pitch the body gives the view now.
    air_view: (f32, f32),
    view_pitch: f32,
    /// How much of the speed ran along the skis as they left the snow (1 all of
    /// it; little in a sideways skid).
    took_off_along: f32,
    /// The legs: how far they are bent beyond standing (m; less than 0 is
    /// stretched) and how fast that changes. The snow pushes the feet; the
    /// body rides on the legs, a damped spring.
    pub legs: f32,
    legs_v: f32,
    /// The feet's height and upward speed last step.
    feet: (f32, f32),
    /// How far off balance (0 steady; past `STUMBLE` a stumble, past `FALL`
    /// a fall). Time brings it back.
    pub balance: f32,
    rng: Rng,
}

impl Player {
    pub fn new(pos: Vec3) -> Player {
        Player {
            pos,
            vel: Vec3::ZERO,
            yaw: 0.0,
            heading: 0.0,
            pitch: -0.05,
            mode: Mode::Walk,
            skis: false,
            axes: [None; 2],
            rope: None,
            pitons: MAX_PITONS,
            stamina: 1.0,
            health: 1.0,
            air_time: 0.0,
            carve: 0.0,
            carve_dir: 0.0,
            stroke: None,
            swing: [0.0; 2],
            stride: 0.0,
            events: Vec::with_capacity(16),
            roll: 0.0,
            lean: 0.0,
            fore: 0.0,
            crouch: 0.0,
            tilt: Vec2::ZERO,
            spin: Vec2::ZERO,
            air_view: (0.0, 0.0),
            view_pitch: 0.0,
            took_off_along: 1.0,
            legs: 0.0,
            legs_v: 0.0,
            feet: (pos.y, 0.0),
            balance: 0.0,
            rng: Rng::new(0x1234_5678),
        }
    }

    /// The eyes: a crouch takes them down 45 cm, and they ride on the legs.
    pub fn eye(&self) -> Vec3 {
        let up = Vec3::Y * (EYE - CROUCH * self.crouch - self.legs - MIDDLE);
        self.pos + Vec3::Y * MIDDLE + self.body_turn() * up
    }

    /// The legs as a damped spring under the body. On the snow the feet are
    /// pushed up as fast as the ground lifts them (a landing, the foot of a
    /// slope, a bump): the legs take it and spring back; in the air they
    /// straighten. Bent in a crouch they are softer. This moves the body and
    /// the view, never where the skis go.
    fn legs(&mut self, dt: f32) {
        let on_snow = matches!(self.mode, Mode::Ski | Mode::Walk);
        let up = (self.pos.y - self.feet.0) / dt;
        if up.abs() > 60.0 {
            // put somewhere (a new run, up from a fall): nothing for the legs to take
            (self.legs, self.legs_v, self.feet) = (0.0, 0.0, (self.pos.y, 0.0));
            return;
        }
        let lift = if on_snow {
            (up - self.feet.1) / dt
        } else {
            0.0
        };
        self.feet = (self.pos.y, if on_snow { up } else { self.vel.y });
        // (crouched, the legs brake a blow harder: they take more before they bottom out)
        let k = LEGS_STIFF;
        let c = 2.0 * LEGS_DAMPING * (1.0 + self.crouch) * k.sqrt();
        self.legs_v += (lift.clamp(-400.0, 4000.0) - k * self.legs - c * self.legs_v) * dt;
        self.legs += self.legs_v * dt;
        if !(LEGS_STRETCH..=LEGS_BENT).contains(&self.legs) {
            // bent all the way, the rest of the blow goes into the balance
            if self.legs > LEGS_BENT && on_snow {
                self.upset(self.legs_v.max(0.0) * BOTTOMED);
            }
            self.legs = self.legs.clamp(LEGS_STRETCH, LEGS_BENT);
            self.legs_v = 0.0;
        }
    }

    /// Thrown `by` off balance: past `STUMBLE` the skier stumbles (the legs
    /// give, the view lurches, speed is lost) and can still save it; past
    /// `FALL` they fall.
    fn upset(&mut self, by: f32) {
        if by <= 0.0 || self.mode != Mode::Ski {
            return;
        }
        let was = self.balance;
        self.balance += by;
        if self.balance > FALL {
            self.balance = 0.0;
            self.crash(self.speed());
        } else if self.balance > STUMBLE && was <= STUMBLE {
            self.vel *= 1.0 - STUMBLE_LOSS;
            self.legs_v += 2.5;
            self.roll += if self.rng.unit() < 0.5 { -0.3 } else { 0.3 };
            self.events.push(Event::Stumble);
        }
    }

    /// Balance lost to how the skier stands: weight far back at speed, or the
    /// tips dug into powder.
    fn stance(&mut self, dt: f32, powder: f32) {
        let speed = self.speed();
        let back = (-self.fore - 0.6).max(0.0) * (speed / 15.0).powi(2) * BACK_UPSET;
        let dive = (self.fore - 0.3).max(0.0) * powder * (speed / 10.0) * DIVE_UPSET;
        self.upset((back + dive) * dt);
    }

    /// How the view is pitched by the body beyond the look: turned in the
    /// air, a little down with the weight forward on snow.
    pub fn body_pitch(&self) -> f32 {
        self.view_pitch
    }

    /// How the body is turned beyond standing: in the air, by the turn the
    /// player gave it (pitch about the skis' right, roll about their
    /// length), about its middle, `MIDDLE` over the feet.
    pub fn body_turn(&self) -> glam::Quat {
        if self.mode != Mode::Air {
            return glam::Quat::IDENTITY;
        }
        let ahead = self.ski_forward();
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        glam::Quat::from_axis_angle(ahead, self.tilt.y)
            * glam::Quat::from_axis_angle(right, -self.tilt.x)
    }

    pub fn look(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(sy * cp, sp, -cy * cp)
    }

    fn ski_forward(&self) -> Vec3 {
        let (s, c) = self.heading.sin_cos();
        Vec3::new(s, 0.0, -c)
    }

    /// The body's forward, flat.
    fn forward(&self) -> Vec3 {
        self.ski_forward()
    }

    /// The head turned by `turn` (radians, from the mouse), never past the
    /// neck's reach either side of the body's heading: there it stops.
    pub fn look_by(&mut self, turn: f32) {
        // (from where the head is, so a big move stops at the limit it moves
        // toward and never comes round the far side)
        let rel = wrap_angle(self.yaw - self.heading) + turn;
        self.yaw = self.heading + rel.clamp(-NECK, NECK);
    }

    pub fn speed(&self) -> f32 {
        self.vel.length()
    }

    pub fn refill(&mut self) {
        self.pitons = MAX_PITONS;
        self.stamina = 1.0;
    }

    /// The body takes up the lean, the weight and the crouch the keys ask for
    /// (in about a tenth of a second).
    fn posture(&mut self, dt: f32, c: &Controls) {
        let k = (dt * 10.0).min(1.0);
        self.lean += (c.lean.clamp(-1.0, 1.0) - self.lean) * k;
        self.fore += (c.fore.clamp(-1.0, 1.0) - self.fore) * k;
        self.crouch += (if c.crouch { 1.0 } else { 0.0 } - self.crouch) * (dt * 7.0).min(1.0);
    }

    /// A step held still on skis (the summit, before the first push): the
    /// skiing does not run, but the body leans, shifts its weight and
    /// crouches as asked, and the view goes with it.
    pub fn hold(&mut self, dt: f32, c: &Controls) {
        self.events.clear();
        self.vel = Vec3::ZERO;
        self.posture(dt, c);
        let k = (dt * 6.0).min(1.0);
        self.roll += (-LEAN_ROLL * self.lean - self.roll) * k;
        self.view_pitch += (-0.06 * self.fore - self.view_pitch) * k;
    }

    /// One fixed step.
    pub fn step(&mut self, dt: f32, c: &Controls, t: &Terrain) {
        self.events.clear();
        self.posture(dt, c);
        for s in &mut self.swing {
            *s = (*s - dt).max(0.0);
        }
        self.handle_tools(c, t);
        let was_air = self.mode == Mode::Air;
        let body = self.heading;
        match self.mode {
            Mode::Walk => self.walk(dt, c, t),
            Mode::Ski => self.ski(dt, c, t),
            Mode::Air => self.air(dt, c, t),
            Mode::Climb => self.climb(dt, c, t),
            Mode::Hang => self.hang(dt, c, t),
            Mode::Tumble(left) => self.tumble(dt, left, t),
        }
        if self.mode != Mode::Ski {
            self.stroke = None;
        }
        self.rope_constraint(t);
        self.trees(t);
        if matches!(self.mode, Mode::Ski | Mode::Walk | Mode::Air) {
            self.legs(dt);
        } else {
            (self.legs, self.legs_v, self.feet) = (0.0, 0.0, (self.pos.y, 0.0));
        }
        self.balance = (self.balance - BALANCE_BACK * dt).max(0.0);
        // stamina comes back on solid ground
        if matches!(self.mode, Mode::Walk | Mode::Ski) {
            self.stamina = (self.stamina + dt * 0.12).min(1.0);
        }
        // the camera leans into turns and settles
        let target_roll = match self.mode {
            Mode::Tumble(left) => (left * 7.0).sin() * 0.8,
            Mode::Ski => -self.carve_dir * self.carve * 0.25 - LEAN_ROLL * self.lean,
            _ => 0.0,
        };
        // the head turns with the body that carries it
        let turned = wrap_angle(self.heading - body);
        self.yaw += turned;
        self.look_by(0.0);
        let air = self.mode == Mode::Air;
        if air && !was_air {
            // off the snow: the turn in the air starts from the view as it was
            (self.tilt, self.spin) = (Vec2::ZERO, Vec2::ZERO);
            self.air_view = (self.roll, self.view_pitch);
            let flat = Vec3::new(self.vel.x, 0.0, self.vel.z);
            self.took_off_along = if flat.length() > 1.0 {
                flat.normalize().dot(self.ski_forward()).abs()
            } else {
                1.0
            };
        }
        if !air && was_air {
            // back down: a whole turn is none, and the rest eases back
            (self.tilt, self.spin) = (Vec2::ZERO, Vec2::ZERO);
            self.roll = wrap_angle(self.roll);
            self.view_pitch = wrap_angle(self.view_pitch);
        }
        if air {
            // turned in the air, the view turns with the body, at once
            self.roll = self.air_view.0 + self.tilt.y;
            self.view_pitch = self.air_view.1 - self.tilt.x;
        } else {
            let k = (dt * 6.0).min(1.0);
            self.roll += (target_roll - self.roll) * k;
            let pitch = if self.mode == Mode::Ski {
                -0.06 * self.fore
            } else {
                0.0
            };
            self.view_pitch += (pitch - self.view_pitch) * k;
        }
        if !self.pos.is_finite() || !self.vel.is_finite() {
            // never let a numeric blow-up escape: put the climber back on the ground
            self.pos = Vec3::new(
                self.pos.x.clamp(-1e6, 1e6),
                0.0,
                self.pos.z.clamp(-1e6, 1e6),
            );
            if !self.pos.is_finite() {
                self.pos = Vec3::ZERO;
            }
            self.pos.y = t.height(self.pos.x, self.pos.z);
            self.vel = Vec3::ZERO;
            self.mode = Mode::Walk;
        }
    }

    fn handle_tools(&mut self, c: &Controls, t: &Terrain) {
        if c.skis && matches!(self.mode, Mode::Walk | Mode::Ski) {
            self.skis = !self.skis;
            self.mode = if self.skis { Mode::Ski } else { Mode::Walk };
            self.events.push(Event::Skis(self.skis));
        }
        for side in 0..2 {
            if c.axe.get(side).copied().unwrap_or(false) {
                self.swing(side, t);
            }
        }
        if c.piton {
            self.drive_piton(t);
        }
        if c.unclip && self.rope.is_some() {
            self.rope = None;
            self.events.push(Event::Unclip);
            if self.mode == Mode::Hang {
                self.mode = Mode::Air;
            }
        }
    }

    /// Swings an axe at where you look: plants it in steep ground within
    /// reach (and within arm span of the other axe), or pulls it out.
    fn swing(&mut self, side: usize, t: &Terrain) {
        if self.skis && self.mode == Mode::Ski {
            return;
        }
        if let Some(s) = self.swing.get_mut(side) {
            *s = 0.25;
        }
        let other = self.axes.get(1 - side).copied().flatten();
        let was = self.axes.get(side).copied().flatten();
        if let Some(slot) = self.axes.get_mut(side) {
            *slot = None;
        }
        let hit = t.ray(self.eye(), self.look(), REACH);
        let planted = hit.and_then(|p| {
            let s = t.surface(p.x, p.z);
            let steep = s.normal.y < 0.88;
            let span_ok = other.is_none_or(|o| o.distance(p) < ARM_SPAN);
            (steep && span_ok).then_some((p, s))
        });
        match planted {
            Some((p, s)) => {
                if let Some(slot) = self.axes.get_mut(side) {
                    *slot = Some(p);
                }
                let ice = s.ice > 0.3 || s.snow > 0.5;
                // rock is harder work than ice
                self.stamina -= if ice { 0.025 } else { 0.05 };
                self.events.push(Event::Plant { ice, at: p });
                if matches!(
                    self.mode,
                    Mode::Walk | Mode::Air | Mode::Hang | Mode::Tumble(_)
                ) {
                    self.mode = Mode::Climb;
                    self.vel = Vec3::ZERO;
                }
            }
            None => {
                if hit.is_some() || was.is_some() {
                    self.events.push(Event::Miss);
                }
                if self.mode == Mode::Climb && self.axes.iter().all(Option::is_none) {
                    self.let_go(t);
                }
            }
        }
    }

    fn let_go(&mut self, t: &Terrain) {
        self.axes = [None; 2];
        let ground = t.height(self.pos.x, self.pos.z);
        let n = t.normal(self.pos.x, self.pos.z);
        self.mode = if self.pos.y - ground < 0.3 && n.y >= WALKABLE {
            if self.skis { Mode::Ski } else { Mode::Walk }
        } else if self.rope.is_some_and(|r| r.anchor.y > self.pos.y) {
            Mode::Hang
        } else {
            Mode::Air
        };
    }

    fn drive_piton(&mut self, t: &Terrain) {
        if self.pitons == 0 {
            self.events.push(Event::Miss);
            return;
        }
        // into the wall you look at, else the ground at your feet
        let at = t
            .ray(self.eye(), self.look(), REACH)
            .unwrap_or_else(|| Vec3::new(self.pos.x, t.height(self.pos.x, self.pos.z), self.pos.z));
        self.pitons -= 1;
        let length = at.distance(self.pos + Vec3::Y) + 0.5;
        self.rope = Some(Rope { anchor: at, length });
        self.events.push(Event::Piton { at });
    }

    fn ground_contact(&mut self, t: &Terrain) -> (f32, Vec3) {
        (
            t.height(self.pos.x, self.pos.z),
            t.normal(self.pos.x, self.pos.z),
        )
    }

    fn walk(&mut self, dt: f32, c: &Controls, t: &Terrain) {
        let (ground, n) = self.ground_contact(t);
        if self.pos.y > ground + 0.35 {
            self.mode = Mode::Air;
            return self.air(dt, c, t);
        }
        let surface = t.surface_at(self.pos.x, self.pos.z, ground, n);
        let deep = 1.0 - 0.3 * surface.snow;
        let speed = if c.sprint { 6.5 } else { 3.6 } * deep;
        // A/D turn the body; W/S walk along it (the look goes where it likes)
        self.heading += c.move_x * WALK_TURN * dt;
        let mut wish = self.forward() * c.move_z.clamp(-1.0, 1.0) * speed;
        if n.y < WALKABLE {
            // too steep to stand: slide down, with a little say in it
            let g = Vec3::new(0.0, -GRAVITY, 0.0);
            let gt = g - n * g.dot(n);
            self.vel += gt * dt;
            self.vel = self.vel - n * self.vel.dot(n);
            self.vel *= 1.0 - (dt * 0.5).min(1.0);
            wish *= 0.2;
            self.vel += Vec3::new(wish.x, 0.0, wish.z) * dt;
        } else {
            // walking uphill into steep ground is refused
            let ahead = self.pos + wish.normalize_or_zero() * 0.6;
            if t.normal(ahead.x, ahead.z).y < WALKABLE
                && t.height(ahead.x, ahead.z) > self.pos.y + 0.3
            {
                wish = Vec3::ZERO;
            }
            let k = (dt * 10.0).min(1.0);
            self.vel.x += (wish.x - self.vel.x) * k;
            self.vel.z += (wish.z - self.vel.z) * k;
            self.vel.y = 0.0;
        }
        let before = self.pos;
        self.pos += self.vel * dt;
        let g2 = t.height(self.pos.x, self.pos.z);
        self.pos.y = g2;
        let moved = Vec2::new(self.pos.x - before.x, self.pos.z - before.z).length();
        self.stride += moved;
        if self.stride > if c.sprint { 1.6 } else { 1.1 } {
            self.stride = 0.0;
            self.events.push(Event::Step { snow: surface.snow });
        }
        if c.jump {
            self.vel.y = 4.6;
            self.vel += wish * 0.2;
            self.mode = Mode::Air;
            self.events.push(Event::Jump);
        }
    }

    fn ski(&mut self, dt: f32, c: &Controls, t: &Terrain) {
        let (ground, n) = self.ground_contact(t);
        if self.pos.y > ground + 0.35 {
            self.mode = Mode::Air;
            return self.air(dt, c, t);
        }
        if n.y < 0.42 && self.speed() > 3.0 {
            // over the edge of a cliff face: you fall, skis and all
            self.mode = Mode::Air;
            return self.air(dt, c, t);
        }
        let surface = t.surface_at(self.pos.x, self.pos.z, ground, n);
        // steering: A/D carve, the mouse points the skis
        // the skis turn toward where you look as fast as their edges allow:
        // quick when slow, long carved arcs at speed; A/D carve harder
        let sp0 = self.speed();
        // The keys turn the skis, never the look: A/D put them on edge and Q/E lean
        // them further over (or back, leaning out of the turn), and they come round
        // at the rate the edge allows: quick when slow, long carved arcs at speed.
        // Weight on the tips turns them in sooner, on the tails later.
        let edge = (c.move_x + LEAN_EDGE * self.lean).clamp(-1.0 - LEAN_EDGE, 1.0 + LEAN_EDGE);
        // a pole in the snow at the start of a turn is a pivot: the skis come round
        // faster about it while it bites
        let planted = self
            .stroke
            .is_some_and(|s| s.double && s.t < PUSH && edge.abs() > 0.3);
        let rate = ((3.5 / (1.0 + sp0 * 0.12)).max(0.9) * edge.abs().min(1.0) + edge.abs() * 1.2)
            * (1.0 + FORE_TURN * self.fore)
            * if planted { 1.0 + POLE_PIVOT } else { 1.0 };
        self.heading += edge.signum() * rate * dt;
        let fwd = self.ski_forward();
        let h = (fwd - n * fwd.dot(n)).normalize_or(fwd);
        let l = n.cross(h);
        let g = Vec3::new(0.0, -GRAVITY, 0.0);
        let gt = g - n * g.dot(n);
        // keep velocity in the tangent plane
        self.vel -= n * self.vel.dot(n);
        self.vel += gt * dt;

        let brake = c.move_z < -0.1;
        let tuck = c.move_z > 0.1;
        let mut vh = self.vel.dot(h);
        let vl = self.vel.dot(l);
        // (a deep crouch is a tuck: it edges less)
        let steer = edge.abs() * (1.0 - CROUCH_EDGE * self.crouch);
        let grip = (3.0 + 7.0 * steer + if brake { 9.0 } else { 0.0 } + 4.0 * (1.0 - surface.ice))
            * (1.0 + FORE_GRIP * self.fore);
        // Braking, the edges scrape rather than steer: sideways speed is taken off
        // by friction at `SKID` of the skier's weight, not turned along the skis, so
        // skis swung across the way they run stop the skier (a hockey stop), and
        // skis near the travel lose little. Otherwise the edges grip and the travel
        // follows the skis round (a carve). (Slower than a metre a second sideways
        // the edges hold: a skier stopped on a steep face is not slid down it.)
        let vl_new = if brake && vl.abs() > 1.0 {
            vl.signum() * (vl.abs() - SKID * GRAVITY * n.y * dt).max(0.0)
        } else {
            vl * (-grip * dt).exp()
        };
        // a carved turn keeps most of the speed; a skid scrubs it
        // (braking, a skid's sideways speed is scraped off, not turned along the
        // skis: a hockey stop)
        let eff = if brake { 0.0 } else { 0.9 - 0.4 * surface.ice };
        let gained = (vl * vl - vl_new * vl_new) * eff;
        vh = vh.signum() * (vh * vh + gained).sqrt();
        self.carve = ((vl.abs() - vl_new.abs()) / dt / 20.0)
            .clamp(0.0, 1.0)
            .max(steer * (vh.abs() / 25.0).min(1.0));
        self.carve_dir = vl.signum() * if vl.abs() > 0.05 { 1.0 } else { 0.0 } + edge * 0.5;

        let mu = if surface.snow < 0.25 && surface.ice < 0.3 {
            0.45
        } else if surface.ice > 0.3 || ground <= crate::world::SEA + 0.01 {
            0.02
        } else {
            0.045
        } + if brake { 0.22 } else { 0.0 };
        let fric = (mu * GRAVITY * n.y + powder_sink(surface.powder, sp0, self.fore)) * dt;
        vh = if vh.abs() <= fric {
            0.0
        } else {
            vh - fric * vh.signum()
        };
        self.vel = h * vh + l * vl_new;
        // Braking, a skier who has (all but) stopped stays put, as long as the slope
        // pulls them along the skis less than the plough holds and across them less
        // than the edges hold (static friction, a little more than sliding).
        if brake && self.vel.length() < HELD {
            let hold = GRAVITY * n.y;
            if gt.dot(h).abs() < PLOUGH_HOLD * hold && gt.dot(l).abs() < SKID * hold {
                self.vel = Vec3::ZERO;
                vh = 0.0;
            }
        }
        // a crouch is as slippery as the tuck, and steers; weight forward runs a little faster
        let upright = if tuck { 0.0016 } else { 0.0034 };
        let drag = (upright + (0.0016 - upright) * self.crouch)
            * (1.0 - FORE_DRAG * self.fore.max(0.0))
            + if brake { 0.01 } else { 0.0 };
        let sp = self.vel.length();
        self.vel *= 1.0 / (1.0 + drag * sp * dt);
        // (after the velocity is made: a stumble's loss of speed must stand)
        self.stance(dt, surface.powder);
        if self.mode != Mode::Ski {
            return;
        }
        // standing still on the flat, skis can be pushed along with poles
        self.poles(dt, c, t, h, l, n, vh);

        self.pos += self.vel * dt;
        let g2 = t.height(self.pos.x, self.pos.z);
        let gap = self.pos.y - g2;
        // the ground falls away faster than gravity can pull you down: air
        // (crouched, the legs reach down to keep the skis on the snow over a roller)
        let hold = 0.5 * GRAVITY * dt * dt + 0.004 + REACH_DOWN * self.crouch * dt;
        if gap > hold && sp > 6.0 {
            self.mode = Mode::Air;
            self.air_time = 0.0;
        } else {
            self.pos.y = g2;
            let n2 = t.normal(self.pos.x, self.pos.z);
            // hitting a rising slope costs the speed that went into it
            let into = self.vel.dot(n2);
            if into < 0.0 {
                self.vel -= n2 * into;
                // crouched, the legs take more of the blow
                if -into > 14.0 + ABSORB * self.crouch {
                    self.crash(-into);
                }
            }
        }
        if c.jump && self.mode == Mode::Ski {
            // from a crouch the legs spring: a bigger pop
            self.vel += n * 4.2 * (1.0 + POP * self.crouch);
            self.mode = Mode::Air;
            self.air_time = 0.0;
            self.events.push(Event::Jump);
        }
    }

    /// Pole pushing: a press plants both poles ahead of the bindings and
    /// pushes; pressed again as the arms come back, the next stroke carries
    /// the rhythm and pushes harder. Holding W at low speed on the flat or
    /// uphill skates, poling one side after the other. A push can't add
    /// speed beyond what arms can follow.
    #[allow(clippy::too_many_arguments)]
    fn poles(&mut self, dt: f32, c: &Controls, t: &Terrain, h: Vec3, l: Vec3, n: Vec3, vh: f32) {
        if let Some(st) = self.stroke.as_mut() {
            st.t += dt;
            if st.t > PLANT && st.t < PUSH {
                let limit = if st.double { 13.0 } else { 8.5 };
                let a = st.power * (1.0 - vh / limit).max(0.0);
                self.vel += h * a * dt;
            }
        }
        let busy = self.stroke.map_or(0.0, |s| s.t);
        let free = self.stroke.is_none_or(|s| s.t > PUSH);
        let ground = |p: Vec3| Vec3::new(p.x, t.height(p.x, p.z), p.z);
        if c.pole && free && self.stamina > 0.03 {
            // in rhythm: pressed as the arms swing forward again
            let good = busy > 0.5 && busy <= STROKE + 0.05;
            let ahead = self.pos + h * 0.35;
            self.stroke = Some(Stroke {
                t: 0.0,
                double: true,
                side: 0.0,
                tips: [ground(ahead + l * 0.38), ground(ahead - l * 0.38)],
                power: if good { 9.5 } else { 7.0 },
            });
            self.stamina -= 0.03;
            self.events.push(Event::Pole { good });
        } else if self.stroke.is_none()
            && c.move_z > 0.1
            && vh < 7.0
            && n.y > 0.93
            && self.stamina > 0.03
        {
            let side = if self.carve_dir >= 0.0 { -1.0 } else { 1.0 };
            self.carve_dir = side;
            let tip = ground(self.pos + h * 0.2 - l * (0.4 * side));
            self.stroke = Some(Stroke {
                t: 0.0,
                double: false,
                side,
                tips: [tip, tip],
                power: 5.0,
            });
            self.stamina -= 0.012;
            self.events.push(Event::Pole { good: false });
        }
        if self.stroke.is_some_and(|s| s.t > STROKE) {
            self.stroke = None;
        }
    }

    /// A crash at `speed` (m/s, as the old game reckons it): it hurts a
    /// little and you get up. Under `SEVERE` it costs at most three tenths of
    /// your health and never the last of it; only a severe one (a tree met
    /// flat out, a landing from a cliff) can kill.
    pub fn crash(&mut self, speed: f32) {
        if speed < SEVERE {
            let cost = ((speed - 10.0) * 0.01).clamp(0.03, 0.3);
            self.health = (self.health - cost).max(self.health.min(0.12));
        } else {
            self.health -= (speed - 10.0) * 0.05;
        }
        self.mode = Mode::Tumble(1.6);
        self.axes = [None; 2];
        self.events.push(Event::Crash { speed });
    }

    fn air(&mut self, dt: f32, c: &Controls, t: &Terrain) {
        self.air_time += dt;
        self.vel.y -= GRAVITY * dt;
        // a little say in the air; drag
        // (a little say along the body; A/D spin the skis, below)
        let wish = self.forward() * c.move_z * 1.5;
        self.vel += wish * dt;
        // Tucked, the body turns faster (it falls the same). The arrows pitch it and
        // Q/E roll it; once turning it keeps turning until turned back.
        let tucked = 1.0 + TUCK_SPIN * self.crouch;
        if self.skis {
            self.heading += c.move_x * 1.2 * tucked * dt;
            let push = Vec2::new(c.fore, c.lean).clamp_length_max(1.0) * AIR_TURN * tucked;
            let most = AIR_SPIN * tucked;
            self.spin = (self.spin + push * dt).clamp(Vec2::splat(-most), Vec2::splat(most));
            self.tilt += self.spin * dt;
        }
        let sp = self.vel.length();
        self.vel *= 1.0 / (1.0 + 0.0035 * sp * dt);
        self.pos += self.vel * dt;
        let ground = t.height(self.pos.x, self.pos.z);
        if self.pos.y <= ground {
            self.pos.y = ground;
            let n = t.normal(self.pos.x, self.pos.z);
            let impact = -self.vel.dot(n);
            self.vel -= n * self.vel.dot(n).min(0.0);
            self.air_time = 0.0;
            if self.skis {
                // landing: skis must point roughly where you are going
                let fwd = self.ski_forward();
                let h = (fwd - n * fwd.dot(n)).normalize_or(fwd);
                let along = self.vel.normalize_or_zero().dot(h).abs();
                let sp = self.vel.length();
                // what the player turned the body by, a whole turn counted as none
                let off = wrap_angle(self.tilt.x)
                    .abs()
                    .max(wrap_angle(self.tilt.y).abs());
                // Skis that came across the way you go while you flew catch an edge and
                // throw you; a skid that left the snow sideways lands sideways, still
                // skidding, as it was.
                let crossed = sp > 8.0 && along < 0.6 && self.took_off_along >= 0.6;
                if impact > 15.0 + ABSORB * self.crouch || crossed || n.y < 0.42 {
                    self.crash(impact.max(sp * (1.0 - along) + 8.0));
                } else {
                    self.mode = Mode::Ski;
                    self.events.push(Event::Land { speed: impact });
                    // landed crooked: off balance (a stumble, most likely)
                    self.upset((off - LAND_CLEAN).max(0.0) * CROOKED);
                }
            } else if impact > 11.0 {
                self.health -= (impact - 11.0) * 0.075;
                self.mode = Mode::Tumble(1.2);
                self.events.push(Event::Crash { speed: impact });
            } else {
                self.mode = Mode::Walk;
                self.events.push(Event::Land { speed: impact });
            }
        }
    }

    fn climb(&mut self, dt: f32, c: &Controls, t: &Terrain) {
        let planted: Vec<Vec3> = self.axes.iter().flatten().copied().collect();
        let Some(first) = planted.first().copied() else {
            self.let_go(t);
            return;
        };
        let mid = planted.iter().copied().sum::<Vec3>() / planted.len() as f32;
        let n = t.normal(mid.x, mid.z);
        let out = Vec3::new(n.x, 0.0, n.z).normalize_or(-self.forward());
        // hang below the axes, held off the wall
        let mut target = mid + out * 0.55 - Vec3::Y * 1.45;
        let g = t.height(target.x, target.z);
        target.y = target.y.max(g + 0.05);
        let k = (dt * 5.0).min(1.0);
        self.pos += (target - self.pos) * k;
        self.vel = Vec3::ZERO;
        // on two axes you can shake out your arms; on one it is hard work
        self.stamina += dt * if planted.len() >= 2 { 0.02 } else { -0.06 };
        self.stamina = self.stamina.min(1.0);
        if self.stamina <= 0.0 {
            self.stamina = 0.0;
            // the grip fails: an axe tears out
            if self.rng.unit() < dt * 1.5 {
                self.axes = [None; 2];
                self.events.push(Event::Slip);
                self.let_go(t);
                return;
            }
        }
        // over the top: ground ahead is walkable and near the axes' height
        let ahead = first - out * 0.9;
        let ah = t.height(ahead.x, ahead.z);
        let top_ok = t.normal(ahead.x, ahead.z).y >= WALKABLE && ah < mid.y + 0.9;
        if (c.jump || (c.move_z > 0.5 && top_ok)) && top_ok {
            self.pos = Vec3::new(ahead.x, ah, ahead.z);
            self.axes = [None; 2];
            self.mode = if self.skis { Mode::Ski } else { Mode::Walk };
            self.events.push(Event::Step { snow: 1.0 });
            return;
        }
        if c.jump && !top_ok {
            // kick off the wall
            self.axes = [None; 2];
            self.vel = out * 3.0 + Vec3::Y * 1.0;
            self.let_go(t);
        }
    }

    fn hang(&mut self, dt: f32, c: &Controls, t: &Terrain) {
        // on the rope: gravity and the rope; climb it or pay it out
        self.vel.y -= GRAVITY * dt;
        self.vel *= 1.0 - (dt * 0.6).min(1.0);
        self.heading += c.move_x * WALK_TURN * dt;
        let wish = self.forward() * c.move_z * 2.0;
        self.vel += Vec3::new(wish.x, 0.0, wish.z) * dt;
        self.pos += self.vel * dt;
        if let Some(rope) = self.rope.as_mut() {
            if c.lower || c.move_z < -0.5 {
                rope.length += 2.5 * dt;
            } else if c.move_z > 0.5 && self.stamina > 0.0 {
                rope.length = (rope.length - 1.0 * dt).max(1.0);
                self.stamina -= dt * 0.08;
            } else {
                // hanging in the harness is a rest
                self.stamina = (self.stamina + dt * 0.06).min(1.0);
            }
        }
        let ground = t.height(self.pos.x, self.pos.z);
        if self.pos.y <= ground {
            self.pos.y = ground;
            let n = t.normal(self.pos.x, self.pos.z);
            self.vel -= n * self.vel.dot(n).min(0.0);
            if n.y >= WALKABLE {
                self.mode = if self.skis { Mode::Ski } else { Mode::Walk };
            }
        }
        if self.rope.is_none() {
            self.mode = Mode::Air;
        }
    }

    fn tumble(&mut self, dt: f32, left: f32, t: &Terrain) {
        let (ground, n) = self.ground_contact(t);
        let g = Vec3::new(0.0, -GRAVITY, 0.0);
        if self.pos.y > ground + 0.3 {
            self.vel += g * dt;
        } else {
            let gt = g - n * g.dot(n);
            self.vel -= n * self.vel.dot(n);
            self.vel += gt * dt;
            let sp = self.vel.length();
            let fric = 0.7 * GRAVITY * n.y * dt;
            self.vel = if sp <= fric {
                Vec3::ZERO
            } else {
                self.vel * (1.0 - fric / sp)
            };
        }
        self.pos += self.vel * dt;
        let g2 = t.height(self.pos.x, self.pos.z);
        if self.pos.y < g2 {
            self.pos.y = g2;
        }
        let left = left - dt;
        self.mode = if left <= 0.0 && self.vel.length() < 2.0 {
            if self.skis { Mode::Ski } else { Mode::Walk }
        } else {
            Mode::Tumble(left.max(0.0))
        };
    }

    /// The rope: never further from the anchor than the rope that is out.
    /// While climbing it pays out freely; a fall is caught by it.
    fn rope_constraint(&mut self, t: &Terrain) {
        let Some(rope) = self.rope.as_mut() else {
            return;
        };
        let harness = self.pos + Vec3::Y;
        let d = harness - rope.anchor;
        let dist = d.length();
        // on foot, on the axes and on skis the rope pays out freely; hanging
        // from it, it holds (rappelling lengthens it in `hang`)
        let paying = matches!(self.mode, Mode::Walk | Mode::Climb | Mode::Ski);
        if paying {
            rope.length = rope.length.max(dist + 0.5);
            if dist > 120.0 && matches!(self.mode, Mode::Walk | Mode::Ski) {
                // out of rope: it comes free
                self.rope = None;
                self.events.push(Event::Unclip);
            }
            return;
        }
        if dist > rope.length && dist > 1e-3 {
            let dir = d / dist;
            let radial = self.vel.dot(dir);
            self.pos = rope.anchor + dir * rope.length - Vec3::Y;
            if radial > 0.0 {
                // the rope stretches a little: some of the fall comes back as bounce
                self.vel -= dir * radial * 1.15;
                if radial > 4.0 {
                    self.events.push(Event::RopeCatch);
                    // a hard catch hurts a little
                    self.health -= ((radial - 12.0) * 0.02).max(0.0);
                }
            }
            if self.mode == Mode::Air && rope.anchor.y > self.pos.y {
                self.mode = Mode::Hang;
            }
            let ground = t.height(self.pos.x, self.pos.z);
            if self.pos.y < ground {
                self.pos.y = ground;
            }
        }
    }

    /// Trees are solid: the trunk is hard, the branches around you at
    /// the height of your body and head push you out softly and shed their
    /// snow. Running into either fast enough knocks you down.
    fn trees(&mut self, t: &Terrain) {
        if matches!(self.mode, Mode::Climb | Mode::Hang) {
            return;
        }
        let cell = crate::world::TREE_CELL;
        let (ci, cj) = (
            (self.pos.x / cell).floor() as i32,
            (self.pos.z / cell).floor() as i32,
        );
        // the widest spruce reaches about 6.5 m: two cells round cover it
        for j in cj - 2..=cj + 2 {
            for i in ci - 2..=ci + 2 {
                let Some(tree) = t.tree(i, j) else { continue };
                if self.pos.y > tree.pos.y + tree.height {
                    continue;
                }
                let trunk = tree.trunk() + BODY;
                // branch tips give a little at your body: 85 % of their
                // reach holds you; your head stays out of them
                let branches = [0.5, 1.1]
                    .map(|up| tree.reach(self.pos.y + up) * 0.85)
                    .into_iter()
                    .fold(tree.reach(self.pos.y + EYE) + 0.1, f32::max);
                let r = trunk.max(branches + BODY * 0.5);
                let d = Vec2::new(self.pos.x - tree.pos.x, self.pos.z - tree.pos.z);
                let dist = d.length();
                if dist >= r {
                    continue;
                }
                let nrm = if dist > 1e-4 {
                    d / dist
                } else {
                    // (standing on its very centre: out behind the body)
                    -Vec2::new(self.heading.sin(), -self.heading.cos())
                };
                self.pos.x = tree.pos.x + nrm.x * r;
                self.pos.z = tree.pos.z + nrm.y * r;
                let into = -Vec2::new(self.vel.x, self.vel.z).dot(nrm);
                if into <= 0.0 {
                    continue;
                }
                self.vel.x += nrm.x * into;
                self.vel.z += nrm.y * into;
                let hard = trunk >= branches;
                if into > 3.0 {
                    self.events.push(Event::Tree);
                }
                if into > if hard { 7.0 } else { 11.0 } {
                    self.crash(into + 6.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::Slope;

    /// Skiing down a mountain for a minute stays on (or above) the ground,
    /// finite, and actually moves.
    #[test]
    fn skiing_is_stable() {
        let t = Terrain::new(4);
        let found = Slope::of(&t, false);
        assert!(found.is_some(), "no face in world 4");
        let Some(slope) = found else { return };
        let start = slope.top;
        let mut p = Player::new(start);
        p.skis = true;
        p.mode = Mode::Ski;
        let c = Controls {
            move_z: 1.0,
            ..Controls::default()
        };
        let mut travelled = 0.0;
        for k in 0..120 * 60 {
            let before = p.pos;
            p.yaw += (k as f32 * 0.01).sin() * 0.01;
            p.step(1.0 / 120.0, &c, &t);
            travelled += before.distance(p.pos);
            assert!(p.pos.is_finite());
            assert!(p.pos.y >= t.height(p.pos.x, p.pos.z) - 0.01);
        }
        assert!(travelled > 10.0, "travelled {travelled}");
    }

    /// On the flat, poling in rhythm gets you going, and faster than
    /// poling out of time.
    #[test]
    fn poling_pushes() {
        let t = Terrain::new(4);
        // somewhere on the frozen sea: dead flat
        let mut at = None;
        for k in 0..20000 {
            let a = k as f32 * 2.4;
            let r = 120.0 * (k as f32).sqrt();
            let (x, z) = (a.cos() * r, a.sin() * r);
            if t.raw(x, z) < -20.0 && t.raw(x + 30.0, z) < -20.0 && t.raw(x - 30.0, z) < -20.0 {
                at = Some(Vec3::new(x, 0.0, z));
                break;
            }
        }
        assert!(at.is_some(), "no frozen sea near the start");
        let Some(at) = at else { return };
        let run = |period: f32| {
            let mut p = Player::new(at);
            p.skis = true;
            p.mode = Mode::Ski;
            let dt = 1.0 / 120.0;
            let mut since = period;
            for _ in 0..(4.0 / dt) as usize {
                since += dt;
                let press = since >= period;
                if press {
                    since = 0.0;
                }
                p.step(
                    dt,
                    &Controls {
                        pole: press,
                        ..Controls::default()
                    },
                    &t,
                );
            }
            p.speed()
        };
        let rhythm = run(0.62);
        let sloppy = run(1.1);
        assert!(rhythm > 3.0, "poling barely moved: {rhythm}");
        assert!(rhythm > sloppy, "rhythm {rhythm} vs sloppy {sloppy}");
    }

    /// Rappelling with the lower key pays the rope out steadily; the rope
    /// still holds you (it used to let go, and you fell).
    #[test]
    fn rappel_holds() {
        let t = Terrain::new(4);
        // (60 m over the middle of the world)
        let start = Vec3::new(0.0, t.height(0.0, 0.0) + 60.0, 0.0);
        let mut p = Player::new(start);
        let anchor = start + Vec3::Y * 3.0;
        p.rope = Some(Rope {
            anchor,
            length: 3.0,
        });
        p.mode = Mode::Hang;
        let c = Controls {
            lower: true,
            ..Controls::default()
        };
        for _ in 0..120 {
            p.step(1.0 / 120.0, &c, &t);
        }
        let d = (p.pos + Vec3::Y).distance(anchor);
        assert!(d < 3.0 + 2.5 + 0.3, "fell {d} m from the anchor");
        assert!(p.vel.length() < 6.0, "falling at {}", p.vel.length());
    }

    /// Walking at a tree stops at its branches, and the trunk stops
    /// skiing: you never end up inside one.
    #[test]
    fn trees_are_solid() {
        let t = Terrain::new(3);
        let mut tree = None;
        'find: for j in 0..400 {
            for i in 0..400 {
                if let Some(tr) = t.tree(i, j)
                    && tr.height > 10.0
                    && t.normal(tr.pos.x, tr.pos.z).y > 0.95
                {
                    tree = Some(tr);
                    break 'find;
                }
            }
        }
        assert!(tree.is_some(), "no big tree on flat ground");
        let Some(tree) = tree else { return };
        for (skis, speed) in [(false, 3.0), (true, 9.0)] {
            let start = tree.pos + Vec3::new(0.0, 0.0, 14.0);
            let mut p = Player::new(Vec3::new(start.x, t.height(start.x, start.z), start.z));
            p.yaw = 0.0;
            if skis {
                p.skis = true;
                p.mode = Mode::Ski;
                p.heading = 0.0;
                p.vel = Vec3::new(0.0, 0.0, -speed);
            }
            let c = Controls {
                move_z: 1.0,
                ..Controls::default()
            };
            let mut closest = f32::MAX;
            for _ in 0..(6.0 * 120.0) as usize {
                p.step(1.0 / 120.0, &c, &t);
                let d = Vec2::new(p.pos.x - tree.pos.x, p.pos.z - tree.pos.z).length();
                closest = closest.min(d);
            }
            assert!(
                closest >= tree.trunk(),
                "skis {skis}: {closest} m from a trunk of {} m",
                tree.trunk()
            );
            if !skis {
                let head = tree.reach(p.pos.y + EYE) * 0.8;
                assert!(
                    closest >= head,
                    "walked {closest} m into branches reaching {head} m"
                );
            }
        }
    }

    /// Seconds for the skis to come 45 degrees round (either way) at 15 m/s on
    /// the flat, with these keys (10 if they never do).
    fn turn_time(c: &Controls) -> Result<f32, String> {
        let t = Terrain::new(4);
        let at = sea(&t).ok_or("no sea")?;
        let mut p = skier(at, 0.0, 15.0);
        let mut time = 0.0;
        while p.heading.abs() < std::f32::consts::FRAC_PI_4 && time < 10.0 {
            p.step(1.0 / 120.0, c, &t);
            time += 1.0 / 120.0;
        }
        Ok(time)
    }

    /// Q/E put the skis further on edge: a lean alone turns them, and with
    /// the carve key leaning into the turn brings it round sooner. No key
    /// turns them not at all (the look does not).
    #[test]
    fn a_lean_tightens_the_turn() -> Result<(), String> {
        let d = |move_x: f32, lean: f32| {
            turn_time(&Controls {
                move_x,
                lean,
                ..Controls::default()
            })
        };
        let (nothing, lean, carve, leaning) =
            (d(0.0, 0.0)?, d(0.0, 1.0)?, d(1.0, 0.0)?, d(1.0, 1.0)?);
        if nothing < 10.0 || lean > 1.0 || leaning > carve * 0.85 {
            return Err(format!(
                "45 degrees: no key {nothing:.3} s, lean {lean:.3} s, carve {carve:.3} s, carve and lean {leaning:.3} s"
            ));
        }
        Ok(())
    }

    /// Weight on the tips turns the skis in sooner; on the tails, later.
    #[test]
    fn weight_forward_turns_in_sooner_and_back_later() -> Result<(), String> {
        let d = |fore: f32| {
            turn_time(&Controls {
                move_x: 1.0,
                fore,
                ..Controls::default()
            })
        };
        let (centred, forward, back) = (d(0.0)?, d(1.0)?, d(-1.0)?);
        if forward > centred * 0.9 || back < centred * 1.1 {
            return Err(format!(
                "forward {forward:.3} s, centred {centred:.3} s, back {back:.3} s"
            ));
        }
        Ok(())
    }

    /// A crouch has the tuck's drag (it glides further than standing) and
    /// still steers; and from a crouch a jump goes higher.
    #[test]
    fn a_crouch_glides_steers_and_pops() -> Result<(), String> {
        let t = Terrain::new(4);
        let at = sea(&t).ok_or("no sea")?;
        let glide = |c: &Controls| {
            let mut p = skier(at, 0.0, 15.0);
            let mut time = 0.0;
            while p.speed() > 3.0 && time < 120.0 {
                p.step(1.0 / 120.0, c, &t);
                time += 1.0 / 120.0;
            }
            Vec2::new(p.pos.x - at.x, p.pos.z - at.z).length()
        };
        let standing = glide(&Controls::default());
        // (the tuck itself is not run here: held on the flat at low speed W skates)
        let crouch = glide(&Controls {
            crouch: true,
            ..Controls::default()
        });
        if crouch < standing * 1.2 {
            return Err(format!(
                "glides: standing {standing:.0} m, crouched {crouch:.0} m"
            ));
        }
        let steering = turn_time(&Controls {
            move_x: 1.0,
            crouch: true,
            ..Controls::default()
        })?;
        if steering > 2.0 {
            return Err(format!("crouched, the carve took {steering:.2} s"));
        }
        let pop = |crouch: bool| {
            let mut p = skier(at, 0.0, 5.0);
            let mut c = Controls {
                crouch,
                ..Controls::default()
            };
            for _ in 0..60 {
                p.step(1.0 / 120.0, &c, &t);
            }
            c.jump = true;
            p.step(1.0 / 120.0, &c, &t);
            c.jump = false;
            let mut top = 0.0f32;
            for _ in 0..240 {
                p.step(1.0 / 120.0, &c, &t);
                top = top.max(p.pos.y - at.y);
            }
            top
        };
        let (plain, sprung) = (pop(false), pop(true));
        if sprung < plain * 1.5 {
            return Err(format!(
                "jumps: {plain:.2} m standing, {sprung:.2} m from a crouch"
            ));
        }
        Ok(())
    }

    /// In the air the arrows pitch the body and it keeps turning: untouched,
    /// a jump lands as it always did; turned a little, it lands crooked and
    /// loses speed; turned far, it is a crash.
    #[test]
    fn turned_in_the_air_lands_by_how_far() -> Result<(), String> {
        let t = Terrain::new(4);
        let at = sea(&t).ok_or("no sea")?;
        let jump = |pressed: usize| {
            let mut p = skier(at, 0.0, 10.0);
            let mut c = Controls {
                jump: true,
                ..Controls::default()
            };
            p.step(1.0 / 120.0, &c, &t);
            c.jump = false;
            let mut crashed = false;
            for k in 0..240 {
                c.fore = if k < pressed { 1.0 } else { 0.0 };
                p.step(1.0 / 120.0, &c, &t);
                crashed |= p.events.iter().any(|e| matches!(e, Event::Crash { .. }));
                if p.mode != Mode::Air {
                    break;
                }
            }
            (crashed, p.speed())
        };
        let (clean, kept) = jump(0);
        let (crooked, slowed) = jump(15);
        let (flipped, _) = jump(240);
        if clean || kept < 9.0 {
            return Err(format!("untouched: crashed {clean}, {kept:.1} m/s"));
        }
        if crooked || slowed > kept * 0.85 {
            return Err(format!(
                "an eighth of a second turning: crashed {crooked}, {slowed:.1} m/s"
            ));
        }
        if !flipped {
            return Err("turning all the way down did not crash".into());
        }
        Ok(())
    }

    /// The legs take a landing: a jump on the flat bends them a hand's
    /// breadth or more as it lands and they are straight again within a
    /// second; standing, they are still.
    #[test]
    fn the_legs_take_a_landing() -> Result<(), String> {
        let t = Terrain::new(4);
        let at = sea(&t).ok_or("no sea")?;
        let mut p = skier(at, 0.0, 10.0);
        let mut c = Controls::default();
        for _ in 0..120 {
            p.step(1.0 / 120.0, &c, &t);
        }
        if p.legs.abs() > 0.01 {
            return Err(format!(
                "gliding on the flat the legs are bent {:.3} m",
                p.legs
            ));
        }
        c.jump = true;
        p.step(1.0 / 120.0, &c, &t);
        c.jump = false;
        let (mut deepest, mut landed) = (0.0f32, None);
        for k in 0..360 {
            p.step(1.0 / 120.0, &c, &t);
            if p.mode == Mode::Ski && landed.is_none() {
                landed = Some(k);
            }
            deepest = deepest.max(p.legs);
            if landed.is_some_and(|l| k > l + 120) && p.legs.abs() > 0.02 {
                return Err(format!(
                    "a second after landing the legs are bent {:.3} m",
                    p.legs
                ));
            }
        }
        if deepest < 0.1 {
            return Err(format!("landing bent the legs only {deepest:.3} m"));
        }
        Ok(())
    }

    /// Powder holds skis at a crawl and lets them float fast; weight on
    /// the tips digs them in, on the tails floats them; packed snow (no
    /// powder) is not touched.
    #[test]
    fn powder_sinks_slow_and_floats_fast() {
        let crawl = powder_sink(1.0, 2.0, 0.0);
        let fast = powder_sink(1.0, 24.0, 0.0);
        assert!(crawl > 3.0 * fast, "crawl {crawl:.2}, fast {fast:.2} m/s²");
        let (tips, tails) = (powder_sink(1.0, 8.0, 1.0), powder_sink(1.0, 8.0, -1.0));
        let centred = powder_sink(1.0, 8.0, 0.0);
        assert!(
            tips > centred * 1.3 && tails < centred * 0.7,
            "{tips} {centred} {tails}"
        );
        assert_eq!(powder_sink(0.0, 8.0, 1.0), 0.0);
    }

    /// Skiing as before (no new key, packed snow and the flat) never puts
    /// the skier off balance; weight held far back at speed makes them
    /// stumble, and they save it: let go, the balance is back within two
    /// seconds and they are still skiing.
    #[test]
    fn a_stumble_can_be_saved() -> Result<(), String> {
        let t = Terrain::new(4);
        let at = sea(&t).ok_or("no sea")?;
        let mut p = skier(at, 0.0, 25.0);
        let mut c = Controls::default();
        for _ in 0..600 {
            p.step(1.0 / 120.0, &c, &t);
            if p.balance > 0.0 {
                return Err(format!(
                    "plain gliding put the skier {:.2} off balance",
                    p.balance
                ));
            }
        }
        let mut p = skier(at, 0.0, 25.0);
        c.fore = -1.0;
        let mut stumbled = None;
        for k in 0..360 {
            p.step(1.0 / 120.0, &c, &t);
            if p.events.iter().any(|e| matches!(e, Event::Stumble)) {
                stumbled = Some(k);
                break;
            }
        }
        if stumbled.is_none() {
            return Err(format!(
                "three seconds sitting back at 25 m/s: balance {:.2}, no stumble",
                p.balance
            ));
        }
        c.fore = 0.0;
        for _ in 0..240 {
            p.step(1.0 / 120.0, &c, &t);
        }
        if p.balance > 0.0 || p.mode != Mode::Ski {
            return Err(format!(
                "two seconds after: balance {:.2}, {:?}",
                p.balance, p.mode
            ));
        }
        Ok(())
    }

    /// A hockey stop comes out of the brake and a hard turn: the skis
    /// swung across the way they run scrub speed faster than braking
    /// straight. And a hop with A/D held pivots the skis in the air (a jump
    /// turn). No key of its own for either.
    #[test]
    fn hockey_stops_and_jump_turns_come_from_the_skiing() -> Result<(), String> {
        let t = Terrain::new(4);
        let at = sea(&t).ok_or("no sea")?;
        let stop = |turn: bool| {
            let mut p = skier(at, 0.0, 15.0);
            if turn {
                p.yaw = std::f32::consts::FRAC_PI_2;
            }
            let c = Controls {
                move_z: -1.0,
                move_x: if turn { 1.0 } else { 0.0 },
                ..Controls::default()
            };
            let mut time = 0.0;
            while p.speed() > 1.0 && time < 30.0 {
                p.step(1.0 / 120.0, &c, &t);
                time += 1.0 / 120.0;
            }
            Vec2::new(p.pos.x - at.x, p.pos.z - at.z).length()
        };
        let (straight, swung) = (stop(false), stop(true));
        if swung > straight * 0.8 {
            return Err(format!(
                "braking: {straight:.1} m straight, {swung:.1} m swung across"
            ));
        }
        let mut p = skier(at, 0.0, 6.0);
        let mut c = Controls {
            jump: true,
            ..Controls::default()
        };
        p.step(1.0 / 120.0, &c, &t);
        c.jump = false;
        c.move_x = 1.0;
        while p.mode == Mode::Air {
            p.step(1.0 / 120.0, &c, &t);
        }
        if p.heading < 0.5 {
            return Err(format!(
                "a hop with D held turned the skis {:.2} rad",
                p.heading
            ));
        }
        Ok(())
    }

    /// A pole planted as the turn starts sharpens it: the skis come round
    /// sooner than with the carve key alone.
    #[test]
    fn a_pole_plant_sharpens_a_turn() -> Result<(), String> {
        let t = Terrain::new(4);
        let at = sea(&t).ok_or("no sea")?;
        let turn = |pole: bool| {
            let mut p = skier(at, 0.0, 15.0);
            p.yaw = std::f32::consts::FRAC_PI_2;
            let mut time = 0.0;
            let mut c = Controls {
                move_x: 1.0,
                pole,
                ..Controls::default()
            };
            while p.heading < std::f32::consts::FRAC_PI_4 && time < 10.0 {
                p.step(1.0 / 120.0, &c, &t);
                c.pole = false;
                time += 1.0 / 120.0;
            }
            time
        };
        let (carve, planted) = (turn(false), turn(true));
        if planted > carve * 0.9 {
            return Err(format!(
                "45 degrees: {carve:.3} s carving, {planted:.3} s with a pole plant"
            ));
        }
        Ok(())
    }

    /// Dropped onto the flat: crouched the legs take more than standing, never
    /// less (at 14 m/s both land clean; at 20 m/s standing is a crash,
    /// crouched it is not).
    #[test]
    fn a_crouched_landing_is_no_worse() -> Result<(), String> {
        let t = Terrain::new(4);
        let at = sea(&t).ok_or("no sea")?;
        let land = |crouch: bool, down: f32| {
            let mut p = skier(at, 0.0, 5.0);
            p.mode = Mode::Air;
            p.crouch = if crouch { 1.0 } else { 0.0 };
            // (half a metre up: a few steps falling, as a real landing has)
            p.pos.y = at.y + 0.5;
            p.feet = (p.pos.y, -down);
            p.vel.y = -down;
            let c = Controls {
                crouch,
                ..Controls::default()
            };
            let (mut crashed, mut stumbled, mut after) = (false, false, 0);
            while after < 120 {
                p.step(1.0 / 120.0, &c, &t);
                crashed |= p.events.iter().any(|e| matches!(e, Event::Crash { .. }));
                stumbled |= p.events.iter().any(|e| matches!(e, Event::Stumble));
                if p.mode != Mode::Air {
                    after += 1;
                }
            }
            (crashed, stumbled)
        };
        for (crouch, down, want) in [
            (false, 14.0, (false, false)),
            (true, 14.0, (false, false)),
            (true, 20.0, (false, false)),
        ] {
            let got = land(crouch, down);
            if got != want {
                return Err(format!(
                    "crouched {crouch}, landing at {down} m/s: (crashed, stumbled) {got:?}"
                ));
            }
        }
        if !land(false, 20.0).0 {
            return Err("standing, a landing at 20 m/s did not crash".into());
        }
        Ok(())
    }

    /// A turn landed in the air leaves the view where the body is: a whole
    /// roll lands without the view spinning back round, and a forward pitch
    /// eases back rather than jumping; a jump in a carve keeps its lean.
    #[test]
    fn a_landed_turn_does_not_swing_the_view() -> Result<(), String> {
        let t = Terrain::new(4);
        let at = sea(&t).ok_or("no sea")?;
        let c = Controls::default();
        for tilt in [
            Vec2::new(0.0, std::f32::consts::TAU - 0.05),
            Vec2::new(0.3, 0.0),
        ] {
            let mut p = skier(at, 0.0, 8.0);
            p.mode = Mode::Air;
            p.pos.y = at.y + 0.3;
            p.vel.y = -2.0;
            p.tilt = tilt;
            let (mut was, mut landed) = ((p.roll, p.body_pitch()), 0);
            for _ in 0..240 {
                p.step(1.0 / 120.0, &c, &t);
                let now = (p.roll, p.body_pitch());
                if landed > 0 && ((now.0 - was.0).abs() > 0.08 || (now.1 - was.1).abs() > 0.08) {
                    return Err(format!(
                        "turned {tilt}: a step after landing the view went from {was:?} to {now:?}"
                    ));
                }
                if p.mode != Mode::Air {
                    landed += 1;
                }
                was = now;
            }
        }
        // a hop out of a carve: the view keeps the carve's lean as it leaves the snow
        let mut p = skier(at, 0.0, 15.0);
        p.roll = 0.3;
        let jump = Controls {
            jump: true,
            ..Controls::default()
        };
        p.step(1.0 / 120.0, &jump, &t);
        if (p.roll - 0.3).abs() > 0.08 {
            return Err(format!(
                "leaving the snow the view's roll went from 0.30 to {:.2}",
                p.roll
            ));
        }
        Ok(())
    }

    /// A stumble from how the skier stands (weight far back at speed) costs
    /// its speed like any other.
    #[test]
    fn a_stance_stumble_costs_speed() -> Result<(), String> {
        let t = Terrain::new(4);
        let at = sea(&t).ok_or("no sea")?;
        let mut p = skier(at, 0.0, 25.0);
        let c = Controls {
            fore: -1.0,
            ..Controls::default()
        };
        for _ in 0..600 {
            let before = p.speed();
            p.step(1.0 / 120.0, &c, &t);
            if p.events.iter().any(|e| matches!(e, Event::Stumble)) {
                let after = p.speed();
                if after > before * (1.0 - STUMBLE_LOSS) + 0.1 {
                    return Err(format!("stumbled at {before:.2} m/s and kept {after:.2}"));
                }
                return Ok(());
            }
        }
        Err("no stumble in five seconds sitting back at 25 m/s".into())
    }

    /// A lean helps a turn only on its own side: with the carve key, leaning
    /// out of the turn takes edge away (it comes round later), leaning in adds
    /// it (sooner).
    #[test]
    fn a_lean_out_of_the_turn_adds_no_edge() -> Result<(), String> {
        let d = |lean: f32| {
            turn_time(&Controls {
                move_x: 1.0,
                lean,
                ..Controls::default()
            })
        };
        let (carve, into, out) = (d(0.0)?, d(1.0)?, d(-1.0)?);
        if out < carve * 1.1 || into > carve * 0.85 {
            return Err(format!(
                "45 degrees with D: {carve:.3} s, leaning in {into:.3} s, leaning out {out:.3} s"
            ));
        }
        Ok(())
    }

    /// Q held alone at 15 m/s, looking ahead: the skis come round to the
    /// left steadily and settle, never turning back (a reviewer traced them
    /// chattering left and right as the lean's side flipped).
    #[test]
    fn a_lean_alone_turns_steadily() -> Result<(), String> {
        let t = Terrain::new(4);
        let at = sea(&t).ok_or("no sea")?;
        let mut p = skier(at, 0.0, 15.0);
        let c = Controls {
            lean: -1.0,
            ..Controls::default()
        };
        let mut was = p.heading;
        for k in 0..240 {
            p.step(1.0 / 120.0, &c, &t);
            if p.heading > was + 1e-5 {
                return Err(format!(
                    "step {k}: the skis turned back right, {was:.4} to {:.4}",
                    p.heading
                ));
            }
            was = p.heading;
        }
        if p.heading > -0.2 {
            return Err(format!(
                "two seconds of Q turned the skis {:.3} rad",
                p.heading
            ));
        }
        Ok(())
    }

    /// The worlds of `worlds` where a hockey stop does not beat the brake
    /// alone, with what happened: from 37 km/h down the slope, 40 m below
    /// its top, the brake held with A or D until the skis are a right angle
    /// round, uphill, against the brake alone: it comes to rest sooner and
    /// in less distance, and stays at rest. `searched`: down each world's
    /// start as the game finds it; otherwise down a face found in no time
    /// (`Slope::of`).
    fn brake_wins(worlds: &[u32], searched: bool) -> Vec<(u32, String)> {
        let each = crate::route::on_worlds(worlds, |seed| {
            let mut report = Vec::new();
            let mut held = true;
            let t = Terrain::new(seed);
            let Some(b) = Slope::of(&t, searched) else {
                return (false, vec![format!("world {seed}: no start")]);
            };
            // (40 m down the line: world 7's starts over a lip, and a hockey stop in the
            // air is a landing across the skis, rightly a fall)
            let from = b.ahead(&t, b.top, 40.0);
            let top = Vec3::new(from.x, t.height(from.x, from.z), from.z);
            let down = b.down(&t, top);
            // (seconds to rest, metres run, fastest after first coming to rest)
            let stop = |turn: f32| {
                let mut p = skier(top, down, 10.3);
                let mut c = Controls {
                    move_z: -1.0,
                    ..Controls::default()
                };
                let (mut time, mut run, mut slowest, mut again) =
                    (0.0f32, 0.0f32, f32::MAX, 0.0f32);
                let mut rest = None;
                while time < 15.0 {
                    // S held throughout, and A or D until the skis are a right angle round
                    let round = wrap_angle(p.heading - down);
                    c.move_x = if round.abs() < std::f32::consts::FRAC_PI_2 {
                        turn
                    } else {
                        0.0
                    };
                    let was = p.pos;
                    p.step(1.0 / 120.0, &c, &t);
                    time += 1.0 / 120.0;
                    run += Vec2::new(p.pos.x - was.x, p.pos.z - was.z).length();
                    slowest = slowest.min(p.speed());
                    if rest.is_some() {
                        again = again.max(p.speed());
                    }
                    if rest.is_none() && p.speed() < 0.5 {
                        rest = Some((time, run));
                    }
                }
                let (at, dist) = rest.unwrap_or((f32::INFINITY, run));
                (at, dist, again)
            };
            let brake = stop(0.0);
            // A skier stops turning uphill: of the two right angles, the one that
            // leaves the skis across the slope or above it (turned the other way,
            // down the fall line, nobody stops). Both ways where the run goes
            // straight down the fall line.
            // (downhill where the stop happens, 8 m on, from the heights 15 m round it:
            // the start itself may be a flat step)
            let at = top + Vec3::new(down.sin(), 0.0, -down.cos()) * 8.0;
            let h = |dx: f32, dz: f32| t.height(at.x + dx, at.z + dz);
            let fall = Vec2::new(h(-15.0, 0.0) - h(15.0, 0.0), h(0.0, -15.0) - h(0.0, 15.0))
                .normalize_or_zero();
            let ski = |turn: f32| {
                let a = down + turn * std::f32::consts::FRAC_PI_2;
                Vec2::new(a.sin(), -a.cos()).dot(fall)
            };
            let turns: Vec<f32> = [1.0f32, -1.0]
                .into_iter()
                .filter(|&turn| ski(turn) <= 0.2)
                .collect();
            for turn in turns {
                let hockey = stop(turn);
                report.push(format!(
                "world {seed} turn {turn}: brake at rest {:.2} s {:.1} m; hockey {:.2} s {:.1} m, back up to {:.1} m/s",
                brake.0, brake.1, hockey.0, hockey.1, hockey.2
            ));
                held &= !(hockey.0 >= brake.0 || hockey.1 >= brake.1 || hockey.2 > 1.0);
            }
            (held, report)
        });
        each.into_iter()
            .filter(|(_, (held, _))| !held)
            .map(|(seed, (_, report))| (seed, report.join("; ")))
            .collect()
    }

    /// Known defect: worlds of `a_hockey_stop_beats_the_brake` where the
    /// hockey stop does not beat the brake alone.
    const BRAKE_WINS: [u32; 0] = [];

    /// A hockey stop, as a player does it (`brake_wins`), beats the brake
    /// alone down a face on every one of worlds 1 to 4 but those
    /// listed in `BRAKE_WINS`. Nothing in the skiing knows it is a hockey
    /// stop. (Testers found it slower than the brake alone on worlds 1 and
    /// 42, speeding up again after nearly stopping.)
    #[test]
    fn a_hockey_stop_beats_the_brake() -> Result<(), String> {
        crate::route::against_list(&brake_wins(&[1, 2, 3, 4], false), &BRAKE_WINS)
    }

    /// The mouse moves only the head: a run down a face of world 1 with the look
    /// swung about every step skis exactly as the same run looking ahead,
    /// step for step (the owner: the mouse "shouldnt control the skis or body
    /// at all").
    #[test]
    fn the_mouse_moves_only_the_head() -> Result<(), String> {
        let t = Terrain::new(1);
        let b = Slope::of(&t, false).ok_or("no face in world 1")?;
        let (top, down) = (b.top, b.down(&t, b.top));
        let (mut still, mut looking) = (skier(top, down, 8.0), skier(top, down, 8.0));
        for k in 0..900 {
            // tucked, then a jump, a carve to the right, a tuck again
            let c = Controls {
                move_z: if (300..=600).contains(&k) { 0.0 } else { 1.0 },
                jump: k == 200,
                move_x: if (400..500).contains(&k) { 1.0 } else { 0.0 },
                ..Controls::default()
            };
            looking.look_by((k as f32 * 0.05).cos() * 0.08);
            still.step(1.0 / 120.0, &c, &t);
            looking.step(1.0 / 120.0, &c, &t);
            if still.pos != looking.pos
                || still.vel != looking.vel
                || still.heading != looking.heading
            {
                return Err(format!(
                    "step {k}: looking about moved the skier {} m off, {:.2} m/s apart",
                    still.pos.distance(looking.pos),
                    still.vel.distance(looking.vel)
                ));
            }
        }
        Ok(())
    }

    /// The head turns within the neck's reach: far enough to look back over
    /// a shoulder (100 degrees) while the skis run straight, and no further
    /// (110); the body and skis never turn with it.
    #[test]
    fn the_head_turns_within_the_neck() {
        let t = Terrain::new(4);
        let Some(at) = sea(&t) else { return };
        let mut p = skier(at, 0.0, 10.0);
        p.look_by(100f32.to_radians());
        assert!(
            (p.yaw - 100f32.to_radians()).abs() < 1e-4,
            "looked back to {}",
            p.yaw
        );
        for _ in 0..120 {
            p.look_by(0.05);
            p.step(1.0 / 120.0, &Controls::default(), &t);
        }
        assert!(
            (p.yaw - NECK).abs() < 1e-3,
            "the head went to {:.3} rad",
            p.yaw
        );
        assert!(
            p.heading.abs() < 1e-6,
            "the skis turned to {:.4} rad",
            p.heading
        );
        // and the body turned by the keys carries the head with it
        let c = Controls {
            move_x: -1.0,
            ..Controls::default()
        };
        for _ in 0..60 {
            p.step(1.0 / 120.0, &c, &t);
        }
        assert!(
            (p.yaw - p.heading - NECK).abs() < 1e-3,
            "head {:.3}, body {:.3}",
            p.yaw,
            p.heading
        );
    }

    /// A big mouse move stops the head at the neck's reach on the side it
    /// moved toward; it never comes round to the other shoulder (a tester's
    /// 1,500-pixel move swung the view 220 degrees the other way).
    #[test]
    fn a_big_look_stops_at_the_neck() {
        let mut p = Player::new(Vec3::ZERO);
        for (turn, want) in [(5.0, NECK), (-5.0, -NECK), (3.3, NECK), (-3.3, -NECK)] {
            p.yaw = p.heading;
            p.look_by(turn);
            assert!(
                (p.yaw - want).abs() < 1e-4,
                "a look of {turn} went to {:.3}",
                p.yaw
            );
        }
        p.yaw = p.heading;
        for _ in 0..4 {
            p.look_by(1.5);
        }
        assert!(
            (p.yaw - NECK).abs() < 1e-4,
            "four looks of 1.5 went to {:.3}",
            p.yaw
        );
    }

    /// Walking: W walks along the body whatever the head looks at, A/D turn
    /// the body (2.4 radians a second), and the mouse moves nothing.
    #[test]
    fn walking_goes_where_the_body_faces() {
        let t = Terrain::new(4);
        let Some(at) = sea(&t) else { return };
        let mut p = Player::new(at);
        p.look_by(1.5);
        let w = Controls {
            move_z: 1.0,
            ..Controls::default()
        };
        for _ in 0..120 {
            p.step(1.0 / 120.0, &w, &t);
        }
        let went = Vec2::new(p.pos.x - at.x, p.pos.z - at.z);
        assert!(
            went.y < -2.0 && went.x.abs() < 0.05,
            "W went {went} (the body faces -z)"
        );
        let d = Controls {
            move_x: 1.0,
            ..Controls::default()
        };
        for _ in 0..60 {
            p.step(1.0 / 120.0, &d, &t);
        }
        assert!(
            (p.heading - 1.2).abs() < 0.02,
            "half a second of D turned the body {:.3}",
            p.heading
        );
    }

    /// A hockey stop's turn, steps held, whether it threw the skier and the
    /// speed it left them, m/s.
    type Stop = (f32, usize, bool, f32);

    /// Hockey stops as a tester did them, down world `seed`'s slope
    /// (`searched`: its start as the game finds it; otherwise a face found
    /// in no time, `Slope::of`): W for
    /// five seconds from the summit, then a glide, until 40 m below and on
    /// the snow (`fast`: until 111 km/h), then S with A or D for `holds`
    /// steps and S alone after, six seconds in all. The speed when the stop
    /// began, the speed the brake alone leaves after six seconds, and each
    /// stop's (turn, steps held, thrown, speed left). None with no start.
    fn hockey_stops(
        seed: u32,
        fast: bool,
        holds: [usize; 2],
        searched: bool,
    ) -> Option<(f32, f32, Vec<Stop>)> {
        let t = Terrain::new(seed);
        let b = Slope::of(&t, searched)?;
        let (top, down) = (b.top, b.down(&t, b.top));
        let run = |turn: f32, hold: usize| {
            let mut p = skier(top, down, 0.0);
            let w = Controls {
                move_z: 1.0,
                ..Controls::default()
            };
            for _ in 0..600 {
                p.step(1.0 / 120.0, &w, &t);
            }
            // (40 m down, and on the snow: a run can be mid-flight there, and A/D in
            // the air spin the skis, which then land across: a fall)
            let mut on_snow = 0;
            for _ in 0..6000 {
                on_snow = if p.mode == Mode::Ski { on_snow + 1 } else { 0 };
                let there = if fast {
                    p.speed() >= 30.8
                } else {
                    top.y - p.pos.y >= 40.0 && on_snow > 12
                };
                if there {
                    break;
                }
                p.step(1.0 / 120.0, &Controls::default(), &t);
            }
            let begun = p.speed();
            let mut thrown = !fast && matches!(p.mode, Mode::Tumble(_));
            for j in 0..720 {
                let c = Controls {
                    move_z: -1.0,
                    move_x: if j < hold { turn } else { 0.0 },
                    ..Controls::default()
                };
                p.step(1.0 / 120.0, &c, &t);
                thrown |= p.events.iter().any(|e| matches!(e, Event::Crash { .. }));
            }
            (thrown, p.speed(), begun)
        };
        let (_, brake, begun) = run(0.0, 0);
        let stops = [1.0, -1.0]
            .into_iter()
            .flat_map(|turn| holds.map(|hold| (turn, hold)))
            .map(|(turn, hold)| {
                let (thrown, left, _) = run(turn, hold);
                (turn, hold, thrown, left)
            })
            .collect();
        Some((begun, brake, stops))
    }

    /// The hockey stops (`hockey_stops`) on `worlds` that fail (throw the
    /// skier, or leave them faster than the brake alone), as ((world, turn,
    /// steps held), what happened); a world with no start fails as (world,
    /// 0, 0). With `from`, only the worlds where the skier reached `from` m/s
    /// and the brake alone slows them from there are stops of that promise
    /// (and with no such world at all, nothing was judged: that fails, as
    /// (0, 0, 0)); without it, every world's stops are.
    fn stops_failed(
        worlds: &[u32],
        fast: bool,
        holds: [usize; 2],
        from: Option<f32>,
        searched: bool,
    ) -> Vec<((u32, f32, usize), String)> {
        let mut failed = Vec::new();
        let mut judged = 0;
        for (seed, found) in
            crate::route::on_worlds(worlds, |seed| hockey_stops(seed, fast, holds, searched))
        {
            let Some((begun, brake, stops)) = found else {
                failed.push(((seed, 0.0, 0), format!("world {seed}: no start")));
                continue;
            };
            if from.is_some_and(|least| begun < least || brake >= begun) {
                continue;
            }
            judged += 1;
            for (turn, hold, thrown, left) in stops {
                if thrown || left > brake + 0.5 {
                    failed.push((
                        (seed, turn, hold),
                        format!(
                            "world {seed} turn {turn} for {hold} steps from {:.0} km/h: thrown {thrown}, {:.0} km/h after six seconds (the brake alone {:.0})",
                            begun * 3.6,
                            left * 3.6,
                            brake * 3.6
                        ),
                    ));
                }
            }
        }
        if judged == 0 {
            failed.push((
                (0, 0.0, 0),
                format!("none of worlds {worlds:?} had a stop to judge"),
            ));
        }
        failed
    }

    /// Known defect: hockey stops of `a_hockey_stop_never_throws_you` that
    /// throw the skier (in the stop, or already in the glide before it) or
    /// leave them faster than the brake alone, as (world, turn, steps held).
    const HOCKEY_THROWS: [(u32, f32, usize); 0] = [];

    /// A hockey stop as a tester did it: from the top of a face, W for five
    /// seconds, a glide to 40 m below and onto the snow, then S with A or D
    /// for half a second or five sixths of one, and S alone after. On worlds
    /// 1 to 4, every stop never throws the skier (a tumble already in the
    /// glide counts as thrown) and never leaves them faster than the brake
    /// alone, but those listed in `HOCKEY_THROWS`. (On world 7
    /// the skid hopped a lip sideways and the old landing rule called it a
    /// fall.)
    #[test]
    fn a_hockey_stop_never_throws_you() -> Result<(), String> {
        let failed = stops_failed(&[1, 2, 3, 4], false, [60, 100], None, false);
        crate::route::against_list(&failed, &HOCKEY_THROWS)
    }

    /// Known defect: fast hockey stops of `a_fast_hockey_stop_never_throws_you`
    /// that throw the skier or leave them faster than the brake alone, as
    /// (world, turn, steps held).
    const FAST_THROWS: [(u32, f32, usize); 0] = [];

    /// From 111 km/h, S with A or D for two thirds of a second or a whole one
    /// never throws the skier and leaves them no faster than the brake alone:
    /// every such stop down a face on worlds 1 to 4 whose brake
    /// alone slows the skier from there, but those listed in `FAST_THROWS`.
    /// (A tester fell on world 1 in three tries of four, on faces of 54-61
    /// degrees: past about 50 the edges' scrape cannot hold a skier across
    /// the slope, and they slide until it eases.)
    #[test]
    fn a_fast_hockey_stop_never_throws_you() -> Result<(), String> {
        let failed = stops_failed(&[1, 2, 3, 4], true, [80, 120], Some(30.8), false);
        crate::route::against_list(&failed, &FAST_THROWS)
    }

    /// A crossed landing is judged by what happened, not the keys: a skid that
    /// left the snow sideways lands sideways and skids on, however long it
    /// flew; skis that came across in the air catch an edge; with S held or
    /// not alike. (A reviewer: holding S made any crossed landing safe.)
    #[test]
    fn a_crossed_landing_is_judged_by_the_flight_not_the_keys() {
        let t = Terrain::new(4);
        let Some(at) = sea(&t) else { return };
        let land = |sideways: bool, brake: bool| {
            let mut p = skier(at, 0.0, 0.0);
            // leaving the snow at 12 m/s, a metre up: sideways in a skid, or along
            // the skis (which then come across in the air)
            p.vel = if sideways {
                Vec3::new(12.0, 0.0, 0.0)
            } else {
                Vec3::new(0.0, 0.0, -12.0)
            };
            let c = Controls {
                move_z: if brake { -1.0 } else { 0.0 },
                jump: true,
                ..Controls::default()
            };
            p.step(1.0 / 120.0, &c, &t);
            let c = Controls { jump: false, ..c };
            if !sideways {
                p.heading += std::f32::consts::FRAC_PI_2;
            }
            let mut thrown = false;
            for _ in 0..600 {
                p.step(1.0 / 120.0, &c, &t);
                thrown |= p.events.iter().any(|e| matches!(e, Event::Crash { .. }));
                if p.mode != Mode::Air {
                    break;
                }
            }
            thrown
        };
        for (sideways, want) in [(true, false), (false, true)] {
            for brake in [false, true] {
                assert_eq!(
                    land(sideways, brake),
                    want,
                    "sideways {sideways}, S held {brake}"
                );
            }
        }
    }

    /// Standing on a tree's very centre, the trunk puts the skier out the same
    /// way wherever the head looks (it used the look).
    #[test]
    fn a_tree_pushes_out_whatever_the_look() {
        let t = Terrain::new(3);
        let tree = (0..400)
            .flat_map(|j| (0..400).map(move |i| (i, j)))
            .find_map(|(i, j)| t.tree(i, j).filter(|tr| tr.height > 10.0));
        let Some(tree) = tree else { return };
        let at = Vec3::new(tree.pos.x, t.height(tree.pos.x, tree.pos.z), tree.pos.z);
        let mut a = Player::new(at);
        let mut b = Player::new(at);
        b.yaw = 2.0;
        a.step(1.0 / 120.0, &Controls::default(), &t);
        b.step(1.0 / 120.0, &Controls::default(), &t);
        assert!(
            a.pos.distance(b.pos) < 1e-4,
            "looking elsewhere put the skier {} m apart",
            a.pos.distance(b.pos)
        );
    }

    /// The frozen sea: dead flat ice to measure on.
    fn sea(t: &Terrain) -> Option<Vec3> {
        (0..20000).find_map(|k| {
            let a = k as f32 * 2.4;
            let r = 120.0 * (k as f32).sqrt();
            let (x, z) = (a.cos() * r, a.sin() * r);
            let flat = [
                (0.0, 0.0),
                (300.0, 0.0),
                (-300.0, 0.0),
                (0.0, 300.0),
                (0.0, -300.0),
            ]
            .iter()
            .all(|(dx, dz)| t.height(x + dx, z + dz) <= crate::world::SEA + 0.01);
            flat.then(|| Vec3::new(x, t.height(x, z), z))
        })
    }

    fn skier(at: Vec3, yaw: f32, speed: f32) -> Player {
        let mut p = Player::new(at);
        p.skis = true;
        p.mode = Mode::Ski;
        p.yaw = yaw;
        p.heading = yaw;
        p.vel = Vec3::new(yaw.sin(), 0.0, -yaw.cos()) * speed;
        p
    }

    /// `got` within six parts in a hundred of `want`.
    fn near(got: f32, want: f32, what: &str) -> Result<(), String> {
        if (got / want - 1.0).abs() <= 0.06 {
            Ok(())
        } else {
            Err(format!("{what}: {got:.3}, was {want:.3}"))
        }
    }

    /// How the skiing felt in the game the owner preferred, measured there
    /// (2026-11-10) and held here so later work cannot drift from it: how
    /// quickly the skis come round to the look at three speeds and with the
    /// carve key, and how far a glide and a braked stop run on the flat.
    /// (Two speeds down the starts of runs were held too until the runs
    /// were moved onto the summits of taller mountains: those slopes are
    /// gone.)
    #[test]
    fn the_skiing_feels_as_it_did() -> Result<(), String> {
        let t = Terrain::new(4);
        let at = sea(&t).ok_or("no sea")?;
        let dt = 1.0 / 120.0;
        // Seconds for the skis to come 45 degrees round with D held. (The look no
        // longer turns the skis: the owner, 2026-11-11, "moving the mouse only moves
        // the head". The no-key turns toward a look, 0.358 / 0.625 / 0.867 s at 5 / 15
        // / 25 m/s, are gone with it. With the carve key the preferred game took
        // 0.325 s at 15 m/s; the key's rate is the same rule at every speed.)
        for (speed, key, want) in [(5.0, 1.0, 0.232), (15.0, 1.0, 0.325), (25.0, 1.0, 0.378)] {
            let mut p = skier(at, 0.0, speed);
            let c = Controls {
                move_x: key,
                ..Controls::default()
            };
            let mut time = 0.0;
            while p.heading < std::f32::consts::FRAC_PI_4 && time < 10.0 {
                p.step(dt, &c, &t);
                time += dt;
            }
            near(time, want, &format!("turning at {speed} m/s, key {key}"))?;
        }
        // metres from 15 m/s to 3 m/s on the flat: gliding, and braking
        for (brake, want) in [(0.0, 212.3), (-1.0, 28.9)] {
            let mut p = skier(at, 0.0, 15.0);
            let c = Controls {
                move_z: brake,
                ..Controls::default()
            };
            let mut time = 0.0;
            while p.speed() > 3.0 && time < 600.0 {
                p.step(dt, &c, &t);
                time += dt;
            }
            near(
                p.pos.distance(at),
                want,
                &format!("the flat, move_z {brake}"),
            )?;
        }
        Ok(())
    }

    /// Ten ordinary crashes one after another, at 40 to 80 km/h, never
    /// kill; a severe one can.
    #[test]
    fn ordinary_crashes_never_kill() {
        let mut p = Player::new(Vec3::ZERO);
        for k in 0..10 {
            p.crash(11.0 + k as f32 * 1.2);
            assert!(p.health > 0.1, "dead after crash {k}: {}", p.health);
        }
        let mut p = Player::new(Vec3::ZERO);
        p.crash(22.0);
        assert!(
            p.health >= 0.8,
            "one crash at 80 km/h took {}",
            1.0 - p.health
        );
        p.crash(SEVERE + 20.0);
        assert!(p.health <= 0.0);
    }
}
