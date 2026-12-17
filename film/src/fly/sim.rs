//! The flight over the valley, as numbers: the fighter and the way it
//! flies, and the life in the air and on the water round it: a bomber
//! formation droning far off, ships at anchor and one under way, and the
//! vapour, wakes and smoke they leave. Everything is in the land place's
//! frame (x to the side, y up from the town's ground, z along the valley).

use crate::sets::land::{Body, Kind, Particle};
use glam::{Quat, Vec3};

pub const G: f32 = 9.81;
/// Lift per (speed squared, lift coefficient): level flight at 120 m/s needs a little angle.
const KL: f32 = 0.0025;
const KD: f32 = 0.00045;
const CL_MAX: f32 = 1.35;
/// Below this the wing cannot hold the plane up (m/s): KL * CL_MAX * v^2 = g.
pub const STALL: f32 = 54.0;
/// Under these turns a minute the blades are seen; over, a disc.
pub const SPIN: f32 = 420.0;

/// A small dice: xorshift.
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Dice {
        Dice(seed | 1)
    }
    pub fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / 16_777_216.0
    }
    /// -1..1.
    pub fn signed(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }
    pub fn ball(&mut self) -> Vec3 {
        Vec3::new(self.signed(), self.signed(), self.signed())
    }
}

/// The fighter.
pub struct Plane {
    pub pos: Vec3,
    pub vel: Vec3,
    pub q: Quat,
    pub throttle: f32,
    pub stalled: bool,
    /// How hard the wing works (its lift coefficient over the most it can).
    pub load: f32,
    /// The engine's turns a minute, and the airscrew's angle.
    pub rpm: f32,
    pub screw: f32,
}

impl Plane {
    pub fn new(pos: Vec3, ahead: Vec3, speed: f32) -> Plane {
        let ahead = ahead.normalize_or(Vec3::Z);
        let q = Quat::from_rotation_arc(Vec3::Z, ahead);
        Plane { pos, vel: ahead * speed, q, throttle: 0.7, stalled: false, load: 0.0, rpm: 2000.0, screw: 0.0 }
    }
    pub fn fwd(&self) -> Vec3 {
        self.q * Vec3::Z
    }
    pub fn up(&self) -> Vec3 {
        self.q * Vec3::Y
    }
    pub fn side(&self) -> Vec3 {
        self.q * Vec3::X
    }
    pub fn speed(&self) -> f32 {
        self.vel.length()
    }

    /// One step of flight: `pitch` +1 pulls the nose up, `roll` +1 rolls right.
    pub fn fly(&mut self, dt: f32, pitch: f32, roll: f32) {
        let v = self.vel.length().max(1.0);
        let vh = self.vel / v;
        let (f, u, s) = (self.fwd(), self.up(), self.side());
        let aoa = (-vh.dot(u)).atan2(vh.dot(f).max(0.05));
        let cl = if aoa.abs() < 0.27 { aoa * 5.0 } else { aoa.signum() * CL_MAX * (1.0 - (aoa.abs() - 0.27) * 2.0).max(0.35) };
        let cl = cl.clamp(-CL_MAX, CL_MAX);
        self.load = cl.abs() / CL_MAX;
        // the engine: idle to full with the throttle, the air windmilling it a little
        let want = 120.0 + self.throttle * 2600.0 + v * 1.5;
        self.rpm += (want - self.rpm) * (1.5 * dt).min(1.0);
        self.screw = (self.screw + self.rpm / 60.0 * std::f32::consts::TAU * dt).rem_euclid(std::f32::consts::TAU);
        self.stalled = v < STALL + 4.0 && cl.abs() >= CL_MAX * 0.95 || v < STALL - 6.0;
        let lift_dir = (u - vh * u.dot(vh)).normalize_or(u);
        let lift = lift_dir * cl * KL * v * v;
        let drag = -vh * v * v * (KD + 0.0009 * cl * cl);
        let thrust = f * self.throttle * 21.0 * (1.0 - v / 250.0).max(0.12);
        let acc = lift + drag + thrust - Vec3::Y * G;
        self.vel += acc * dt;
        self.pos += self.vel * dt;
        // The controls: they bite harder the faster the air goes by.
        let bite = (v / 95.0).clamp(0.2, 1.15);
        let pitch_rate = pitch * 1.6 * bite;
        // +1 rolls right: the right wing (+side, as the screen shows it) goes down
        let mut roll_rate = roll * 2.9 * bite.min(1.0);
        if roll.abs() < 0.05 {
            // the wings come back level by themselves, slowly
            roll_rate += s.y * 0.9;
        }
        // the trim: the nose rides a little over the way it goes, enough to hold level flight
        // and eases off when climbing or diving, so the plane left alone settles level
        let trim = (G / (KL * 5.0 * v * v) - vh.y * 0.12).clamp(-0.05, 0.25);
        let mut q = self.q;
        q = Quat::from_axis_angle(s, -pitch_rate * dt) * q;
        q = Quat::from_axis_angle(f, -roll_rate * dt) * q;
        // The nose follows the air: the turn coordinates itself, and a
        // stalled plane's nose drops.
        let axis = f.cross(vh);
        let ang = axis.length();
        if ang > 1e-5 {
            let k = (6.0 * bite).min(7.0);
            q = Quat::from_axis_angle(axis / ang, ang.asin() * (k * dt).min(1.0)) * q;
        }
        q = Quat::from_axis_angle(s, -trim * (6.0 * bite).min(7.0) * dt) * q;
        if self.stalled {
            q = Quat::from_axis_angle(s, 0.9 * dt) * q;
        }
        self.q = q.normalize();
    }

    pub fn body(&self) -> Body {
        Body { kind: Kind::Airframe, pos: self.pos, ahead: self.fwd(), up: self.up(), tint: [1.0; 4] }
    }

    /// The airscrew's blades while they turn slowly enough to be seen (a
    /// faster one is a disc, drawn by the cockpit).
    pub fn airscrew(&self, bodies: &mut Vec<Body>) {
        if self.rpm < SPIN {
            let (f, u, s) = (self.fwd(), self.up(), self.side());
            let up = u * self.screw.cos() + s * self.screw.sin();
            bodies.push(Body { kind: Kind::Airscrew, pos: self.pos + f * 4.05 + u * 0.05, ahead: f, up, tint: [1.0; 4] });
        }
    }
}

/// A puff of smoke or vapour: it grows, drifts and fades.
#[derive(Clone, Copy)]
pub struct Puff {
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: [f32; 2],
    pub from: [f32; 4],
    pub to: [f32; 4],
}

/// The bomber formation's circle round the town (seen from the title):
/// its middle's distance from the town, its height, its speed.
const RING: f32 = 2600.0;
const FORMATION_HEIGHT: f32 = 1050.0;
const DRONE: f32 = 70.0;
/// A pass across the fighter's way: it crosses this far ahead of the fighter, this
/// many seconds after the pass is set, this high over it; a new pass this often.
const PASS_AHEAD: f32 = 1500.0;
const PASS_AT: f32 = 30.0;
const PASS_OVER: f32 = 350.0;
const PASS_EVERY: f32 = 180.0;

/// A straight pass of the formation: where it crosses, its heading, the clock when it crosses.
#[derive(Clone, Copy)]
struct Pass {
    cross: Vec3,
    ahead: Vec3,
    at: f32,
}

/// The air and water round the fighter.
pub struct Air {
    pub plane: Plane,
    pub puffs: Vec<Puff>,
    pub dice: Dice,
    pub wind: Vec3,
    /// Where the ships lie, at the water's level, if the world has water near.
    pub harbour: Option<Vec3>,
    clock: f32,
    vapour: f32,
    pass: Option<Pass>,
}

impl Air {
    pub fn new() -> Air {
        Air {
            plane: Plane::new(Vec3::new(0.0, 600.0, -2600.0), Vec3::Z, 120.0),
            puffs: Vec::new(),
            dice: Dice::new(0x5eed),
            wind: Vec3::new(2.0, 0.0, 1.0),
            harbour: None,
            clock: 0.0,
            vapour: 0.0,
            pass: None,
        }
    }

    fn puff(&mut self, pos: Vec3, vel: Vec3, life: f32, size: [f32; 2], from: [f32; 4], to: [f32; 4]) {
        if self.puffs.len() < 6000 {
            self.puffs.push(Puff { pos, vel, age: 0.0, life, size, from, to });
        }
    }

    /// A burst: a ball of flame, then smoke (the fighter meeting the ground).
    pub fn burst(&mut self, at: Vec3, size: f32) {
        for _ in 0..(14.0 + size * 2.0) as u32 {
            let d = self.dice.ball();
            let life = 0.5 + self.dice.next() * 0.5;
            self.puff(at + d * size * 0.3, d * size * 2.5, life, [size * 0.5, size * 1.3], [9.0, 5.0, 1.6, 1.0], [1.2, 0.3, 0.05, 0.0]);
        }
        for _ in 0..(10.0 + size) as u32 {
            let d = self.dice.ball();
            let life = 5.0 + self.dice.next() * 4.0;
            self.puff(at + d * size * 0.5, d * size * 0.6 + Vec3::Y * 2.0, life, [size * 0.6, size * 2.4], [0.08, 0.07, 0.06, 0.8], [0.12, 0.11, 0.1, 0.0]);
        }
    }

    /// Sets the formation on a pass across the fighter's way: from its right,
    /// in sight from the start, over the nose [`PASS_AT`] seconds on.
    pub fn pass(&mut self) {
        let p = &self.plane;
        let fwd = Vec3::new(p.vel.x, 0.0, p.vel.z).normalize_or(Vec3::Z);
        let cross = p.pos + fwd * (p.speed() * PASS_AT + PASS_AHEAD) + Vec3::Y * PASS_OVER;
        // right to left across the view: the screen's right is +side
        self.pass = Some(Pass { cross, ahead: fwd.cross(Vec3::Y), at: self.clock + PASS_AT });
    }

    /// The formation at the shot's clock: each bomber's place and heading.
    pub fn formation(&self) -> Vec<(Vec3, Vec3)> {
        let (centre, ahead) = match self.pass {
            Some(p) => (p.cross + p.ahead * DRONE * (self.clock - p.at), p.ahead),
            None => {
                let a = self.clock * DRONE / RING;
                (Vec3::new(a.cos() * RING, FORMATION_HEIGHT, a.sin() * RING), Vec3::new(-a.sin(), 0.0, a.cos()))
            }
        };
        let side = Vec3::Y.cross(ahead);
        (0..9u32)
            .map(|i| {
                let row = (i / 3) as f32;
                let col = (i % 3) as f32 - 1.0;
                let off = side * (col * 70.0 + row * 10.0) - ahead * (row * 130.0 + col.abs() * 50.0) - Vec3::Y * (row * 12.0);
                (centre + off, ahead)
            })
            .collect()
    }

    /// The ships: three at anchor, a destroyer steaming slowly round them.
    fn ships(&self) -> Vec<(Kind, Vec3, Vec3)> {
        let Some(h) = self.harbour else { return Vec::new() };
        let t = self.clock;
        let mut out = vec![
            (Kind::Freighter, h + Vec3::new(-180.0, 0.0, 60.0), Vec3::new(0.3, 0.0, 1.0)),
            (Kind::Freighter, h + Vec3::new(120.0, 0.0, -90.0), Vec3::new(0.5, 0.0, 0.9)),
            (Kind::Freighter, h + Vec3::new(40.0, 0.0, 240.0), Vec3::new(0.2, 0.0, 1.0)),
        ];
        let a = t * 7.0 / 700.0;
        out.push((Kind::Destroyer, h + Vec3::new(a.cos() * 700.0, 0.0, a.sin() * 700.0), Vec3::new(-a.sin(), 0.0, a.cos())));
        out
    }

    /// One step of `dt` seconds: the fighter flies (if `flying`), the rest goes on.
    pub fn step(&mut self, dt: f32, input: (f32, f32), flying: bool) {
        self.clock += dt;
        if flying {
            if self.pass.is_none_or(|p| self.clock - p.at > PASS_EVERY - PASS_AT) {
                self.pass();
            }
            self.plane.fly(dt, input.0, input.1);
            // vapour off the wingtips in a hard pull, and a trail high up
            let p = &self.plane;
            let high = p.pos.y > 2200.0;
            self.vapour -= dt;
            if self.vapour <= 0.0 && (p.load > 0.75 && p.speed() > 90.0 || high) {
                self.vapour = 0.03;
                let (pos, side, fwd) = (p.pos, p.side(), p.fwd());
                let (life, size, a) = if high { (9.0, [0.5, 3.0], 0.3) } else { (0.7, [0.25, 0.6], 0.5) };
                for s in [-1.0f32, 1.0] {
                    self.puff(pos + side * s * 5.4 - fwd * 1.0, Vec3::ZERO, life, size, [0.9, 0.92, 0.95, a], [0.85, 0.87, 0.9, 0.0]);
                }
            }
        }
        // contrails behind the formation, wakes behind the destroyer
        if (self.clock * 8.0).floor() != ((self.clock - dt) * 8.0).floor() {
            for (pos, ahead) in self.formation() {
                let side = Vec3::Y.cross(ahead);
                for s in [-1.0f32, 1.0] {
                    self.puff(pos + side * s * 10.5 - ahead * 4.0, Vec3::ZERO, 14.0, [0.8, 6.0], [0.88, 0.89, 0.92, 0.32], [0.85, 0.86, 0.9, 0.0]);
                }
            }
            if let Some((_, pos, ahead)) = self.ships().into_iter().find(|s| s.0 == Kind::Destroyer) {
                for s in [-1.0f32, 1.0] {
                    let side = Vec3::Y.cross(ahead);
                    self.puff(pos - ahead * 50.0 + side * s * 4.0 + Vec3::Y * 0.5, side * s * 1.5, 24.0, [2.0, 9.0], [0.85, 0.88, 0.9, 0.5], [0.8, 0.84, 0.86, 0.0]);
                }
                self.puff(pos + ahead * 52.0 + Vec3::Y * 0.5, Vec3::ZERO, 4.0, [1.5, 4.0], [0.9, 0.92, 0.94, 0.5], [0.9, 0.92, 0.94, 0.0]);
            }
        }
        let wind = self.wind;
        self.puffs.retain_mut(|p| {
            p.age += dt;
            p.pos += (p.vel + wind) * dt;
            p.vel *= 1.0 - (2.0 * dt).min(1.0);
            p.age < p.life
        });
    }

    /// What is drawn: bodies and particles.
    /// `plane`: the airframe is drawn; `screw`: its airscrew (the cockpit sees only that).
    pub fn draw(&self, bodies: &mut Vec<Body>, parts: &mut Vec<Particle>, plane: bool, screw: bool) {
        if plane {
            bodies.push(self.plane.body());
        }
        if screw {
            self.plane.airscrew(bodies);
        }
        for (i, (pos, ahead)) in self.formation().into_iter().enumerate() {
            let bob = Vec3::Y * (self.clock * 0.7 + i as f32).sin() * 1.5;
            let bank = Vec3::Y.cross(ahead) * 0.08;
            bodies.push(Body { kind: Kind::Bomber, pos: pos + bob, ahead, up: (Vec3::Y + bank).normalize_or(Vec3::Y), tint: [1.0; 4] });
        }
        for (n, (kind, pos, ahead)) in self.ships().into_iter().enumerate() {
            let roll = (self.clock * 0.4 + n as f32 * 1.7).sin() * 0.015;
            let up = (Vec3::Y + Vec3::Y.cross(ahead) * roll).normalize_or(Vec3::Y);
            bodies.push(Body { kind, pos: pos + Vec3::Y * (self.clock * 0.5 + n as f32).sin() * 0.25, ahead: ahead.normalize_or(Vec3::Z), up, tint: [1.0; 4] });
        }
        for p in &self.puffs {
            let k = (p.age / p.life).clamp(0.0, 1.0);
            let c = |a: f32, b: f32| a + (b - a) * k;
            let fade_in = (p.age * 10.0).min(1.0);
            parts.push(Particle {
                pos: p.pos.to_array(),
                size: c(p.size[0], p.size[1]),
                color: [c(p.from[0], p.to[0]), c(p.from[1], p.to[1]), c(p.from[2], p.to[2]), c(p.from[3], p.to[3]) * fade_in],
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plane_holds_level_climbs_and_stalls() {
        let mut p = Plane::new(Vec3::new(0.0, 1000.0, 0.0), Vec3::Z, 120.0);
        for _ in 0..600 {
            p.fly(1.0 / 60.0, 0.0, 0.0);
        }
        assert!(p.speed() > 90.0 && (p.pos.y - 1000.0).abs() < 300.0, "level: {} m/s at {} m", p.speed(), p.pos.y);
        let (y, v) = (p.pos.y, p.speed());
        for _ in 0..120 {
            p.fly(1.0 / 60.0, 0.6, 0.0);
        }
        assert!(p.pos.y > y + 20.0 && p.vel.y > 20.0, "pulling up climbs: {} m, {} m/s up", p.pos.y - y, p.vel.y);
        assert!(p.speed() < v, "and costs speed");
        p.throttle = 0.0;
        for _ in 0..900 {
            p.fly(1.0 / 60.0, 1.0, 0.0);
        }
        assert!(p.speed() < 120.0);
    }
}
