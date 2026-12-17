//! What touching the ground throws up and leaves behind: trails, flying grains and dust.
//!
//! Nothing here knows about wheels. Every body touching the ground is watched the same way: the
//! contact's load, how fast its surface slides over the ground, and the ground there. A sliding
//! contact does friction work, load times slip; how much it tears loose goes with that power
//! and with how loose the ground is (after vectorcraft's dirt.rs). What is torn loose leaves at
//! about the speed the body's surface has there, kicked up by the knob or edge that tore it, so
//! a spinning wheel roosts backwards, a sliding box ploughs dirt ahead of it and a tumbling
//! ragdoll sprays it about, with no rule for any of them. Soft ground also takes a print from
//! anything heavy rolling over it, slipping or not.
//!
//! Grains, dust and trail pieces live in fixed rings; the oldest makes way.

use crate::sets::borrego::render::{FxVertex, Vertex};
use borrego_world::{Surface, World};
use glam::{DVec3, Quat, Vec2, Vec3};
use seed::Rng;
use seed::num::smoothstep;
use std::collections::HashMap;
use xpbd::{BodyId, Sim};

const MOST_GRAINS: usize = 1200;
const MOST_PUFFS: usize = 600;
/// Trail pieces: four wheels at 20 m/s lay about 240 a second (see `MARK_TIME`), so this keeps
/// a minute of them.
const MOST_MARKS: usize = 16_000;

/// Slip slower than this is the tread or the surface flexing, not sliding (m/s, plus a share
/// of the rolling speed).
const QUIET_SLIP: f32 = 0.1;
const QUIET_SHARE: f32 = 0.015;
/// Friction power is counted per this much load (N) at a metre a second. Grains and puffs a
/// second thrown per such unit on loose ground; a contact throws less for each further unit.
const POWER_LOAD: f32 = 1_000.0;
const GRAINS_PER_POWER: f32 = 320.0;
const DUST_PER_POWER: f32 = 14.0;
const PLUME_PER_POWER: f32 = 70.0;
const POWER_SHARE: f32 = 0.6;
const MOST_DIGGING_SLIP: f32 = 8.0;
/// The fastest a surface shoves what it digs along the slip (m/s).
const MOST_KICK: f32 = 5.0;
/// Hitting the ground faster than this along the normal (m/s) is a landing: a burst of dust and
/// grains for each N·s of the blow.
const LANDING_SPEED: f64 = 2.0;
const LANDING_PUFFS: f32 = 0.08;
const LANDING_GRAINS: f32 = 0.3;
/// Trails: a new piece every `MARK_EVERY` of travel (m); a jump longer than `MARK_BREAK` starts
/// a new trail. Lifted off the ground by `MARK_LIFT`; fx.wgsl draws it nearer the eye to clear
/// the drawn mesh's chords.
const MARK_EVERY: f32 = 0.14;
/// Trail pieces farther than this from the eye are not drawn (m): they would be under a pixel.
const MARK_DRAWN: f32 = 300.0;
/// Above walking pace a piece covers this much time of travel instead (s).
const MARK_TIME: f32 = 1.0 / 60.0;
const MARK_BREAK: f32 = 0.6;
const MARK_LIFT: f32 = 0.01;
/// The narrowest trail (m): a point contact still presses a groove this wide.
const MARK_NARROWEST: f32 = 0.05;
/// Slip that scuffs any ground (m/s); load that prints soft ground (N).
const MARK_SLIP: f32 = 0.5;
const MARK_LOAD: f32 = 60.0;
/// How long a mark lasts, the last part of it fading (s).
const MARK_LIFE: f32 = 90.0;
const MARK_FADES: f32 = 25.0;
/// A body not seen touching for this long has left the ground (s); a shorter hop keeps its
/// trail going, as a tyre's print runs on over small bumps.
const FORGET: f64 = 0.2;
/// A flying grain looks at the ground again after going this far (m).
const GRAIN_LOOK: f32 = 1.0;
const SLOPE_REACH: f32 = 0.5;
/// Hitting the ground faster than this a grain skips (m/s); what a skip keeps along and out.
const SKIPS_FROM: f32 = 2.5;
const SKIP_ALONG: f32 = 0.4;
const SKIP_OUT: f32 = 0.3;
const GRAVITY: f32 = 9.81;
const FASTEST_THROW: f32 = 18.0;
/// Leaves torn off per joule of twigs dragged over what moves, and the most from one touch in
/// one step.
const LEAVES_PER_JOULE: f32 = 0.6;
const MOST_LEAVES: usize = 6;
/// Splinters thrown by a stem breaking, per unit of how hard it broke.
const SPLINTERS: f32 = 4.0;

/// One body's touch on the ground over the last step.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub body: BodyId,
    /// Where it presses, weighted by how hard, and the ground's up there.
    pub point: DVec3,
    pub up: Vec3,
    /// The body's centre: the steady point a trail follows.
    pub centre: DVec3,
    /// Unit direction across its travel along the ground, which `width` is measured along.
    pub across: Vec3,
    /// The pressing force, N.
    pub load: f32,
    /// How its surface moves over the ground at the contact, along the ground (m/s).
    pub slip: Vec3,
    /// How the body itself moves along the ground (m/s).
    pub motion: Vec3,
    /// How wide it touches across its travel, along `across` (m).
    pub width: f32,
    /// The hardest blow along the normal in the step: speed (m/s) and normal impulse (N·s).
    pub approach: f64,
    pub impulse: f64,
    /// The ground there, unless water stands over it.
    pub ground: Option<Surface>,
}

impl Touch {
    /// How fast the body moves along the ground (m/s).
    pub fn rolling(&self) -> f32 {
        self.motion.length()
    }

    /// Slip left once the surface's own flexing is taken away.
    fn working_slip(&self) -> f32 {
        (self.slip.length() - QUIET_SLIP - QUIET_SHARE * self.rolling()).max(0.0)
    }

    /// Friction power, in units of `POWER_LOAD` newtons at a metre a second.
    pub fn scrub_power(&self) -> f32 {
        self.working_slip() * self.load / POWER_LOAD
    }

    /// How hard it digs: friction power, except that skating fast digs no deeper than slipping
    /// at a moderate speed.
    fn digging(&self) -> f32 {
        (self.working_slip().min(MOST_DIGGING_SLIP) * self.load / POWER_LOAD).powf(POWER_SHARE)
    }

    fn kick(&self) -> Vec3 {
        self.slip.clamp_length_max(MOST_KICK)
    }
}

/// The ground contacts of the last step, one `Touch` per body.
pub fn touches(sim: &Sim, world: &World, dt: f64) -> Vec<Touch> {
    let mut ground: Vec<&xpbd::ContactReport> = sim
        .contacts()
        .iter()
        .filter(|c| c.b == BodyId::WORLD && c.impulse > 0.0)
        .collect();
    ground.sort_by_key(|c| c.a);
    ground
        .chunk_by(|x, y| x.a == y.a)
        .filter_map(|list| {
            let id = list.first()?.a;
            let body = sim.body(id)?;
            let total: f64 = list.iter().map(|c| c.impulse).sum();
            let point = list.iter().map(|c| c.point * c.impulse).sum::<DVec3>() / total;
            let up = list
                .iter()
                .map(|c| c.normal * c.impulse)
                .sum::<DVec3>()
                .normalize_or(DVec3::Y);
            let along = |v: DVec3| v - up * v.dot(up);
            let slip = along(body.point_velocity(point));
            // The trail runs the way the body goes (steadier than the slip, which swings as a
            // wheel spins up or locks), and its width is measured across that same way.
            let travel = along(body.velocity)
                .try_normalize()
                .or_else(|| slip.try_normalize())
                .unwrap_or(DVec3::X);
            let across = travel.cross(up).normalize_or(DVec3::Z);
            let spread = list.iter().map(|c| (c.point - point).dot(across));
            let (lo, hi) = spread.fold((0.0f64, 0.0f64), |(lo, hi), s| (lo.min(s), hi.max(s)));
            let width = (hi - lo).max(patch_width(body, up, across));
            let hardest = list
                .iter()
                .max_by(|a, b| a.approach_speed.total_cmp(&b.approach_speed));
            Some(Touch {
                body: id,
                point,
                centre: body.position,
                across: across.as_vec3(),
                up: up.as_vec3(),
                load: (total / dt) as f32,
                slip: slip.as_vec3(),
                motion: along(body.velocity).as_vec3(),
                width: (width as f32).max(MARK_NARROWEST),
                approach: hardest.map_or(0.0, |c| c.approach_speed),
                impulse: total,
                ground: dry_ground(world, point),
            })
        })
        .collect()
}

/// How wide `body` touches the ground across `across`: the spread of its collider's points
/// within `PATCH_BAND` of its lowest, plus the radius of a rounded shape. A wheel touches
/// across its tread, a box flat on the ground across its face, the same box on an edge along
/// that edge.
fn patch_width(body: &xpbd::Body, up: DVec3, across: DVec3) -> f64 {
    const PATCH_BAND: f64 = 0.03;
    let Some((points, round)) = body.collider_points() else {
        return 0.0;
    };
    let low = points
        .iter()
        .map(|p| p.dot(up))
        .fold(f64::INFINITY, f64::min);
    let (lo, hi) = points
        .iter()
        .filter(|p| p.dot(up) < low + PATCH_BAND)
        .map(|p| p.dot(across))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| {
            (lo.min(s), hi.max(s))
        });
    if hi >= lo { hi - lo + round } else { round }
}

/// A clod, a stone or a pinch of grit: a small tumbling flake.
#[derive(Clone, Copy, Debug)]
struct Grain {
    at: Vec3,
    velocity: Vec3,
    spin: Vec3,
    colour: [u8; 4],
    size: f32,
    age: f32,
    /// How long it lies once at rest (s), and when it came to rest, by its age.
    rest_life: f32,
    rested_at: Option<f32>,
    /// Air drag per metre a second of its speed (1/m).
    drag: f32,
    /// The ground it last looked at: a point and its slope there.
    base: Vec3,
    tilt: Vec2,
}

impl Grain {
    fn look_down(&mut self, world: &World) {
        let (x, z) = (self.at.x, self.at.z);
        let y = world.height(x, z);
        self.base = Vec3::new(x, y, z);
        self.tilt = Vec2::new(
            world.height(x + SLOPE_REACH, z) - y,
            world.height(x, z + SLOPE_REACH) - y,
        ) / SLOPE_REACH;
    }

    fn floor(&self) -> f32 {
        self.base.y
            + self
                .tilt
                .dot(Vec2::new(self.at.x, self.at.z) - Vec2::new(self.base.x, self.base.z))
    }

    fn land(&mut self) {
        self.at.y = self.floor();
        if self.velocity.length() > SKIPS_FROM {
            let up = Vec3::new(-self.tilt.x, 1.0, -self.tilt.y).normalize_or(Vec3::Y);
            let out = self.velocity.dot(up);
            self.velocity = (self.velocity - up * out) * SKIP_ALONG + up * out.abs() * SKIP_OUT;
            self.spin *= 0.5;
        } else {
            self.rested_at = Some(self.age);
        }
    }
}

/// A soft puff of dust, drawn facing the eye.
#[derive(Clone, Copy, Debug)]
struct Puff {
    at: Vec3,
    velocity: Vec3,
    colour: Vec3,
    size: f32,
    age: f32,
    life: f32,
    thick: f32,
    /// How much it falls (fine dirt does, dust hangs) and how fast the air stops it (1/s).
    fall: f32,
    stops: f32,
    floor: f32,
}

/// A piece of a trail: its four corners on the ground, how dark and how deep it is.
#[derive(Clone, Copy, Debug)]
struct Mark {
    corners: [Vec3; 4],
    up: Vec3,
    colour: Vec3,
    strength: f32,
    depth: f32,
    made: f32,
}

/// What a body touching the ground has left so far: its trail's last edge and what it still
/// owes in grains and puffs, a fraction at a time.
#[derive(Clone, Copy, Debug)]
struct Watch {
    seen: f64,
    /// When it last pressed hard enough to print: the load flickers from step to step, so a
    /// trail ends only after `FORGET` without.
    printed: f64,
    mark_from: Option<[Vec3; 2]>,
    mark_at: Vec3,
    /// The trail's width so far: a shape's touching points change as it turns, so the width is
    /// followed smoothly rather than jumping with them.
    width: f32,
    /// Where the trail lies from the body's centre, along the ground. The contact point jumps
    /// across a tread as the touching points change (an 18-sided wheel's two rims take turns),
    /// so this is followed smoothly too.
    offset: Vec3,
    owed_grains: f32,
    owed_dust: f32,
    owed_plume: f32,
}

impl Watch {
    /// Where the next edge of the trail goes for touch `t`, centred on the contact; None until
    /// the contact has moved a piece's length. The contact's offset from the body's centre is
    /// followed smoothly in all three directions: under a wheel it is mostly along the ground's
    /// normal, so on a slope it also says how far downhill of the centre the tread is.
    fn next_edge(&mut self, t: &Touch) -> Option<Vec3> {
        let c = t.centre.as_vec3();
        let raw = t.point.as_vec3() - c;
        let at = c + raw;
        let moved = at.distance(self.mark_at);
        // Faster, longer pieces: about one a frame, so a fast vehicle's trail lasts.
        let every = MARK_EVERY.max(t.rolling() * MARK_TIME);
        if self.mark_from.is_some() && moved < every {
            return None;
        }
        if moved > MARK_BREAK.max(3.0 * every) {
            self.mark_from = None;
        }
        let k = if self.mark_from.is_none() { 1.0 } else { 0.2 };
        self.width += (t.width - self.width) * k;
        self.offset += (raw - self.offset) * k;
        self.mark_at = at;
        Some(c + self.offset)
    }
}

/// A fixed ring: once full, each new item replaces the oldest.
#[derive(Clone, Debug)]
struct Ring<T> {
    items: Vec<T>,
    next: usize,
    most: usize,
}

impl<T> Ring<T> {
    fn new(most: usize) -> Self {
        Ring {
            items: Vec::with_capacity(most),
            next: 0,
            most,
        }
    }

    fn put(&mut self, item: T) {
        if let Some(slot) = self.items.get_mut(self.next) {
            *slot = item;
        } else {
            self.items.push(item);
        }
        self.next = (self.next + 1) % self.most.max(1);
    }
}

/// Everything thrown up or left behind.
#[derive(Debug)]
pub struct Fx {
    dice: Rng,
    grains: Ring<Grain>,
    puffs: Ring<Puff>,
    marks: Ring<Mark>,
    watches: HashMap<BodyId, Watch>,
    /// The simulation's clock (s), for the marks.
    now: f64,
}

impl Default for Fx {
    fn default() -> Self {
        Fx {
            dice: Rng::new(0x51ED_270B),
            grains: Ring::new(MOST_GRAINS),
            puffs: Ring::new(MOST_PUFFS),
            marks: Ring::new(MOST_MARKS),
            watches: HashMap::new(),
            now: 0.0,
        }
    }
}

/// The ground's surface at `p`, unless water stands over it there.
fn dry_ground(world: &World, p: DVec3) -> Option<Surface> {
    let (x, z) = (p.x as f32, p.z as f32);
    if world
        .water(x, z)
        .is_some_and(|w| w > world.height(x, z) + 0.02)
    {
        return None;
    }
    Some(world.ground(x, z).surface)
}

impl Fx {
    /// Takes in the last step's touches: throws what they tear loose and lays their trails.
    pub fn after_step(&mut self, touches: &[Touch], world: &World, now: f64, dt: f64) {
        self.now = now;
        for t in touches {
            let mut watch = self.watches.get(&t.body).copied().unwrap_or(Watch {
                seen: now,
                printed: now,
                mark_from: None,
                mark_at: t.point.as_vec3(),
                width: t.width,
                offset: Vec3::ZERO,
                owed_grains: 0.0,
                owed_dust: 0.0,
                owed_plume: 0.0,
            });
            if now - watch.seen > FORGET {
                watch.mark_from = None;
            }
            watch.seen = now;
            match &t.ground {
                Some(ground) => self.touch(t, &mut watch, ground, world, dt as f32),
                None => watch.mark_from = None,
            }
            self.watches.insert(t.body, watch);
        }
        self.watches.retain(|_, w| now - w.seen < 1.0);
    }

    fn touch(&mut self, t: &Touch, watch: &mut Watch, ground: &Surface, world: &World, dt: f32) {
        let digging = t.digging();
        watch.owed_grains += GRAINS_PER_POWER * digging * ground.loose * dt;
        watch.owed_dust += DUST_PER_POWER * digging * ground.dust * dt;
        watch.owed_plume += PLUME_PER_POWER * digging * ground.loose * ground.dust * dt;
        // A landing bursts out all round, by how hard the blow was.
        if t.approach > LANDING_SPEED {
            let blow = t.impulse as f32 * (t.approach - LANDING_SPEED) as f32;
            for _ in 0..((blow * LANDING_PUFFS * ground.dust) as usize).min(24) {
                let out = self.round();
                self.throw_puff(t, ground, out, 4.0, 0.8);
            }
            for _ in 0..((blow * LANDING_GRAINS * ground.loose) as usize).min(40) {
                let out = self.round();
                let speed = 1.5 + 2.0 * self.dice.unit();
                let v = out * speed + t.up * speed * self.dice.unit();
                let at = t.point.as_vec3() + out * 0.1 + t.up * 0.03;
                self.throw_grain(ground, at, v);
            }
        }
        while watch.owed_grains >= 1.0 {
            watch.owed_grains -= 1.0;
            self.throw_off(t, ground);
        }
        while watch.owed_plume >= 1.0 {
            watch.owed_plume -= 1.0;
            self.throw_plume(t, ground);
        }
        let power = t.scrub_power();
        while watch.owed_dust >= 1.0 {
            watch.owed_dust -= 1.0;
            let thick = 0.4 + 0.5 * (power / 4.0).min(1.0);
            let along = t.slip.normalize_or_zero();
            self.throw_puff(t, ground, along, t.slip.length(), thick);
        }
        self.lay_mark(t, watch, ground, world);
    }

    /// A unit direction along the level ground, at random.
    fn round(&mut self) -> Vec3 {
        let a = self.dice.unit() * std::f32::consts::TAU;
        Vec3::new(a.cos(), 0.0, a.sin())
    }

    /// A grain from where the surface tears it loose, at about the speed the surface slides
    /// over the ground there, kicked up and along the slip.
    fn throw_off(&mut self, t: &Touch, ground: &Surface) {
        let d = &mut self.dice;
        let kick = t.kick();
        let side = t.slip.cross(t.up).normalize_or_zero();
        let v = t.slip * (0.45 + 0.5 * d.unit())
            + kick * 0.3 * d.unit()
            + t.up * kick.length() * (0.25 + 0.6 * d.unit())
            + side * kick.length() * 0.3 * d.bipolar();
        let at = t.point.as_vec3() + t.up * 0.04 + side * t.width * 0.5 * d.bipolar();
        self.throw_grain(ground, at, v);
    }

    fn throw_grain(&mut self, ground: &Surface, at: Vec3, velocity: Vec3) {
        let d = &mut self.dice;
        let shade = 0.45 + 0.6 * d.unit();
        let colour = srgb(ground.colour * shade);
        // Mostly fine dirt, now and then a real clod: big ones don't care about the air.
        let chance = d.unit();
        let size =
            ground.grain.max(0.2) * (0.011 + 0.03 * chance * chance * chance + 0.011 * d.unit());
        let spin = Vec3::new(d.bipolar(), d.bipolar(), d.bipolar()) * 14.0;
        let mut grain = Grain {
            at,
            velocity: velocity.clamp_length_max(FASTEST_THROW),
            spin,
            colour,
            size,
            age: 0.0,
            rest_life: 1.0 + 3.0 * d.unit(),
            rested_at: None,
            drag: (0.0012 / size.max(0.003)).min(0.6),
            base: at,
            tilt: Vec2::ZERO,
        };
        grain.base.y = at.y - 0.04;
        self.grains.put(grain);
    }

    /// Leaves torn off where twigs were dragged over something moving at `mover`, by the
    /// `work` (J) that did: thrown along with it and fluttering down.
    pub fn leaves(&mut self, at: Vec3, mover: Vec3, colour: [u8; 4], work: f32) {
        let owed = work * LEAVES_PER_JOULE + self.dice.unit();
        for _ in 0..(owed as usize).min(MOST_LEAVES) {
            let d = &mut self.dice;
            let v = mover * (0.2 + 0.4 * d.unit())
                + Vec3::new(d.bipolar(), 0.5 + d.unit(), d.bipolar()) * 1.2;
            let size = 0.012 + 0.012 * d.unit();
            let shade = 0.8 + 0.4 * d.unit();
            let tint = colour.map(|c| (f32::from(c) * shade).min(255.0) as u8);
            self.throw_bit(at, v, [tint[0], tint[1], tint[2], 255], size, 0.6);
        }
    }

    /// Splinters and bits thrown where a stem broke, `strength` (about 1 to 4) by how hard.
    pub fn splinters(&mut self, at: Vec3, velocity: Vec3, colour: [u8; 4], strength: f32) {
        for _ in 0..((strength * SPLINTERS) as usize).min(24) {
            let d = &mut self.dice;
            let v = velocity * 0.5
                + Vec3::new(d.bipolar(), 0.4 + d.unit(), d.bipolar()) * (1.0 + strength);
            let size = 0.008 + 0.014 * d.unit() * d.unit();
            self.throw_bit(at, v, colour, size, 0.15);
        }
    }

    /// A bit of plant thrown from `at`: grains and bits fly, land and lie alike.
    fn throw_bit(&mut self, at: Vec3, velocity: Vec3, colour: [u8; 4], size: f32, drag: f32) {
        let d = &mut self.dice;
        let spin = Vec3::new(d.bipolar(), d.bipolar(), d.bipolar()) * 10.0;
        let mut bit = Grain {
            at,
            velocity: velocity.clamp_length_max(FASTEST_THROW),
            spin,
            colour,
            size,
            age: 0.0,
            rest_life: 2.0 + 4.0 * d.unit(),
            rested_at: None,
            drag,
            base: at,
            tilt: Vec2::ZERO,
        };
        // Looks for the real ground once it first falls below where it started.
        bit.base.y = at.y - 0.04;
        self.grains.put(bit);
    }

    fn throw_puff(&mut self, t: &Touch, ground: &Surface, along: Vec3, speed: f32, thick: f32) {
        let d = &mut self.dice;
        let wander = Vec3::new(d.bipolar(), 0.0, d.bipolar()) * 0.5;
        let p = t.point.as_vec3();
        self.puffs.put(Puff {
            at: p + along * (0.1 + 0.25 * d.unit()) + t.up * 0.08,
            velocity: along * speed * (0.15 + 0.3 * d.unit())
                + t.up * (0.2 + 0.7 * d.unit())
                + wander,
            colour: ground.dust_colour * (0.85 + 0.3 * d.unit()),
            size: 0.14 + 0.14 * d.unit(),
            age: 0.0,
            life: 1.4 + 2.2 * d.unit(),
            thick,
            fall: 0.0,
            stops: 2.2,
            floor: p.y,
        });
    }

    /// Fine dirt flung off with the grains: the plume that makes a roost look like one. It
    /// slows much sooner in the air than the grains, and falls.
    fn throw_plume(&mut self, t: &Touch, ground: &Surface) {
        let d = &mut self.dice;
        let kick = t.kick();
        let v = t.slip * (0.35 + 0.45 * d.unit())
            + kick * (0.2 + 0.4 * d.unit())
            + t.up * kick.length() * (0.25 + 0.4 * d.unit());
        let spread = 1.0 + t.rolling() / 10.0;
        let p = t.point.as_vec3();
        self.puffs.put(Puff {
            at: p + t.up * 0.1,
            velocity: v.clamp_length_max(FASTEST_THROW),
            colour: ground.colour.lerp(ground.dust_colour, 0.35) * (0.8 + 0.3 * d.unit()),
            size: (0.08 + 0.08 * d.unit()) * ground.grain.max(0.5) * spread,
            age: 0.0,
            life: 0.5 + 0.7 * d.unit(),
            thick: 0.85 / spread,
            fall: 0.6,
            stops: 3.5,
            floor: p.y,
        });
    }

    /// The trail: rock takes a scuff, soft ground a groove pressed by the load.
    fn lay_mark(&mut self, t: &Touch, watch: &mut Watch, ground: &Surface, world: &World) {
        let working = t.working_slip();
        let prints = t.load > MARK_LOAD && (working > MARK_SLIP || ground.loose > 0.15);
        if !prints {
            if self.now - watch.printed > FORGET {
                watch.mark_from = None;
            }
            return;
        }
        watch.printed = self.now;
        let Some(p) = watch.next_edge(t) else {
            return;
        };
        let across = t.across * watch.width * 0.5;
        let edge = |q: Vec3| Vec3::new(q.x, world.height(q.x, q.z) + MARK_LIFT, q.z);
        let (left, right) = (edge(p - across), edge(p + across));
        if let Some([was_left, was_right]) = watch.mark_from {
            let soft = (1.0 - ground.firmness).clamp(0.0, 1.0).max(ground.loose);
            let press = (t.load / 800.0).min(1.0);
            let depth = (soft * press).clamp(0.0, 1.0);
            let strength = (0.45 + 0.08 * working + 0.45 * depth).min(0.95);
            self.marks.put(Mark {
                corners: [was_left, was_right, right, left],
                up: t.up,
                colour: ground
                    .colour
                    .lerp(Vec3::splat(0.012), 0.35 + 0.45 * ground.hard),
                strength,
                depth,
                made: self.now as f32,
            });
        }
        watch.mark_from = Some([left, right]);
    }

    /// Everything thrown flies on for `dt`.
    pub fn fly(&mut self, world: &World, dt: f32) {
        for g in &mut self.grains.items {
            g.age += dt;
            if let Some(rested) = g.rested_at {
                if g.age - rested > g.rest_life {
                    g.size = 0.0;
                }
                continue;
            }
            if g.size <= 0.0 {
                continue;
            }
            let speed = g.velocity.length();
            g.velocity *= 1.0 / (1.0 + g.drag * speed * dt);
            g.velocity.y -= GRAVITY * dt;
            g.at += g.velocity * dt;
            if Vec2::new(g.at.x - g.base.x, g.at.z - g.base.z).length() > GRAIN_LOOK {
                g.look_down(world);
            }
            if g.at.y < g.floor() {
                g.look_down(world);
                if g.at.y < g.floor() {
                    g.land();
                }
            }
            if g.age > 6.0 {
                g.size = 0.0;
            }
        }
        for p in &mut self.puffs.items {
            p.age += dt;
            if p.age >= p.life {
                continue;
            }
            // The air soon stops it; dust drifts up off the hot ground where dirt falls, and it
            // spreads as it thins.
            p.velocity *= (-p.stops * dt).exp();
            p.velocity.y += (0.25 - p.fall * GRAVITY) * dt;
            p.at += p.velocity * dt;
            p.size += (0.55 / (1.0 + p.age)) * dt;
            p.at.y = p.at.y.max(p.floor + p.size * 0.5);
        }
    }

    /// The grains as small tumbling tetrahedra, lit and shadowed like any solid.
    pub fn draw_grains(&self, out: &mut Vec<Vertex>) {
        const CORNERS: [Vec3; 4] = [
            Vec3::new(1.0, 1.0, 1.0),
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(-1.0, 1.0, -1.0),
            Vec3::new(-1.0, -1.0, 1.0),
        ];
        const FACES: [[usize; 3]; 4] = [[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]];
        for g in &self.grains.items {
            if g.size <= 0.0 {
                continue;
            }
            let turn = Quat::from_scaled_axis(g.spin * g.rested_at.unwrap_or(g.age));
            // Corners at `size` from the centre: the corner vectors are √3 long.
            let corner = |i: usize| {
                g.at + turn * (CORNERS.get(i).copied().unwrap_or(Vec3::Y) * g.size * 0.58)
            };
            for face in FACES {
                let [a, b, c] = face.map(corner);
                let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
                for p in [a, b, c] {
                    out.push(Vertex::new(p, n, g.colour));
                }
            }
        }
    }

    /// The trails, then the dust farthest first, as blended quads facing `eye`.
    pub fn draw_blended(&self, eye: Vec3, out: &mut Vec<FxVertex>) {
        let now = self.now as f32;
        for m in &self.marks.items {
            if m.corners[0].distance_squared(eye) > MARK_DRAWN * MARK_DRAWN {
                continue;
            }
            let age = now - m.made;
            let fade = 1.0 - smoothstep(MARK_LIFE - MARK_FADES, MARK_LIFE, age);
            if fade <= 0.0 {
                continue;
            }
            let colour = srgb(m.colour);
            let alpha = (m.strength * fade * 255.0) as u8;
            let rgba = [colour[0], colour[1], colour[2], alpha];
            // u across the trail (0 left, 1 right), v its depth.
            let uv = [
                [0.0, m.depth],
                [1.0, m.depth],
                [1.0, m.depth],
                [0.0, m.depth],
            ];
            quad(out, m.corners, uv, m.up, FxVertex::MARK, rgba);
        }
        let mut puffs: Vec<&Puff> = self.puffs.items.iter().filter(|p| p.age < p.life).collect();
        puffs.sort_by(|a, b| {
            b.at.distance_squared(eye)
                .total_cmp(&a.at.distance_squared(eye))
        });
        for p in puffs {
            let to_eye = (eye - p.at).normalize_or(Vec3::Z);
            let right = Vec3::Y.cross(to_eye).normalize_or(Vec3::X) * p.size;
            let up = to_eye.cross(right).normalize_or(Vec3::Y) * p.size;
            // Thick at first, thinning as it spreads and ages.
            let left = 1.0 - p.age / p.life;
            let alpha = (p.thick * left * left.sqrt() * 0.55 * 255.0) as u8;
            let c = srgb(p.colour);
            let corners = [
                p.at - right - up,
                p.at + right - up,
                p.at + right + up,
                p.at - right + up,
            ];
            let uv = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
            quad(
                out,
                corners,
                uv,
                to_eye,
                FxVertex::PUFF,
                [c[0], c[1], c[2], alpha],
            );
        }
    }

    /// How much there is of each, for tests and the frame report.
    pub fn counts(&self) -> (usize, usize, usize) {
        let grains = self.grains.items.iter().filter(|g| g.size > 0.0).count();
        let puffs = self.puffs.items.iter().filter(|p| p.age < p.life).count();
        (grains, puffs, self.marks.items.len())
    }
}

fn quad(
    out: &mut Vec<FxVertex>,
    c: [Vec3; 4],
    uv: [[f32; 2]; 4],
    n: Vec3,
    kind: i8,
    colour: [u8; 4],
) {
    for k in [0usize, 1, 2, 0, 2, 3] {
        if let (Some(p), Some(t)) = (c.get(k), uv.get(k)) {
            out.push(FxVertex::new(*p, *t, n, kind, colour));
        }
    }
}

/// A linear colour as bytes, by the 2.2 power the fx shader (`fx.wgsl`) takes
/// off again: the pair must match, so not the exact sRGB curve.
fn srgb(c: Vec3) -> [u8; 4] {
    let enc = |v: f32| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
    [enc(c.x), enc(c.y), enc(c.z), 255]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(slip: Vec3, load: f32) -> Touch {
        Touch {
            body: BodyId::WORLD,
            point: DVec3::ZERO,
            up: Vec3::Y,
            centre: DVec3::ZERO,
            across: Vec3::Z,
            load,
            slip,
            motion: Vec3::ZERO,
            width: 0.2,
            approach: 0.0,
            impulse: 0.0,
            ground: None,
        }
    }

    #[test]
    fn a_harder_slide_does_more_work_and_digs_more() {
        let gentle = touch(Vec3::X * 1.0, 2000.0);
        let hard = touch(Vec3::X * 5.0, 2000.0);
        let light = touch(Vec3::X * 5.0, 200.0);
        assert!(hard.scrub_power() > gentle.scrub_power());
        assert!(hard.digging() > gentle.digging());
        assert!(light.digging() < hard.digging());
        // Rolling cleanly is no slide at all.
        assert_eq!(touch(Vec3::X * 0.05, 2000.0).scrub_power(), 0.0);
    }

    #[test]
    fn a_box_touches_as_wide_as_it_is_across_its_travel() {
        use xpbd::{Body, Collider, Material, Shape};
        // 2 m long along x, 0.2 m wide, lying flat; turned 0.3 rad about the vertical.
        let turn = glam::DQuat::from_rotation_y(0.3);
        let shape = Shape::cuboid(DVec3::new(1.0, 0.1, 0.1)).unwrap();
        let c = Collider::new(shape, Material::new(0.5, 0.5, 0.0));
        let body = Body::solid(DVec3::new(20_000.0, 0.1, 0.0), turn, c, 500.0).unwrap();
        let along = turn * DVec3::X;
        let across = along.cross(DVec3::Y).normalize();
        let w = patch_width(&body, DVec3::Y, across);
        assert!((w - 0.2).abs() < 1e-6, "sliding lengthways: {w}");
        let w = patch_width(&body, DVec3::Y, along);
        assert!((w - 2.0).abs() < 1e-6, "sliding sideways: {w}");
    }

    #[test]
    fn a_trail_on_a_slope_runs_under_the_tread() {
        // A 0.33 m wheel rolling across a 30° slope at 5 m/s; its two rims take turns touching,
        // so the contact jumps 0.1 m either side of the tread's middle.
        let up = Vec3::new(0.5, 0.75f32.sqrt(), 0.0);
        let along = Vec3::Z;
        let across = along.cross(up).normalize();
        let mut watch = Watch {
            seen: 0.0,
            printed: 0.0,
            mark_from: None,
            mark_at: Vec3::ZERO,
            width: 0.2,
            offset: Vec3::ZERO,
            owed_grains: 0.0,
            owed_dust: 0.0,
            owed_plume: 0.0,
        };
        for step in 0..60 {
            let centre = along * (step as f32 * 0.1) + up * 0.33;
            let middle = centre - up * 0.33;
            let jump = if step % 2 == 0 { 0.1 } else { -0.1 };
            let mut t = touch(along * 0.0, 1000.0);
            t.up = up;
            t.motion = along * 5.0;
            t.centre = centre.as_dvec3();
            t.point = (middle + across * jump).as_dvec3();
            if let Some(p) = watch.next_edge(&t) {
                watch.mark_from = Some([p, p]);
                if step > 10 {
                    let off = p.distance(middle);
                    assert!(
                        off < 0.03,
                        "step {step}: the trail is {off} m off the tread"
                    );
                }
            }
        }
    }

    #[test]
    fn rings_hold_at_most_their_size_and_replace_the_oldest() {
        let mut r = Ring::new(3);
        for i in 0..10 {
            r.put(i);
        }
        assert_eq!(r.items.len(), 3);
        let mut kept = r.items.clone();
        kept.sort();
        assert_eq!(kept, vec![7, 8, 9]);
    }
}
