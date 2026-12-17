use crate::range::{Range, point};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Hawk,
    Jay,
    Kite,
}
impl Kind {
    // Mass (kg), planform (m²), span (m), beats per second.
    pub fn anatomy(self) -> (f32, f32, f32, f32) {
        match self {
            Self::Hawk => (1.12, 0.29, 1.32, 3.6),
            Self::Jay => (0.093, 0.043, 0.51, 6.8),
            Self::Kite => (0.86, 0.30, 1.57, 3.1),
        }
    }
    pub fn trim(self) -> f32 {
        let (m, s, ..) = self.anatomy();
        (m * G / (0.60 * s * 0.55)).sqrt()
    }
    pub fn span(self) -> f32 {
        self.anatomy().2
    }
}
const G: f32 = 9.81;
#[derive(Default, Clone, Copy)]
pub struct Stick {
    pub roll: f32,
    pub pull: f32,
    pub beat: bool,
    pub flare: bool,
    pub dive: bool,
    pub hop: bool,
    pub feed: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Bird {
    pub kind: Kind,
    pub pos: Vec3,
    pub v: Vec3,
    pub yaw: f32,
    pub bank: f32,
    pub pitch: f32,
    pub phase: f32,
    /// Symmetric wing bend and differential twist, in radians.
    pub flex: Vec2,
    flex_rate: Vec2,
    pub fold: f32,
    pub effort: f32,
    pub brake: f32,
    pub fatigue: f32,
    pub strike: f32,
    pub walking: bool,
    pub stalled: bool,
    pub health: f32,
    pub food: f32,
    pub speed: f32,
}
impl Bird {
    pub fn new(land: Range) -> Self {
        let kind = Kind::Hawk;
        let pos = vec3(0., 165., 0.);
        Self {
            kind,
            pos,
            v: land.wind(pos, 0.) + vec3(0., -1., -kind.trim()),
            yaw: 0.,
            bank: 0.,
            pitch: 0.,
            phase: 0.,
            flex: Vec2::ZERO,
            flex_rate: Vec2::ZERO,
            fold: 0.,
            effort: 0.,
            brake: 0.,
            fatigue: 0.,
            strike: 0.,
            walking: false,
            stalled: false,
            health: 1.,
            food: 1.,
            speed: kind.trim(),
        }
    }
    pub fn forward(self) -> Vec3 {
        vec3(self.yaw.sin(), 0., -self.yaw.cos())
    }
    pub fn clearance(self, land: Range) -> f32 {
        self.pos.y - land.floor(self.pos.xz()) - self.kind.span() * 0.133
    }
    pub fn pose(self) -> Quat {
        Quat::from_rotation_y(-self.yaw)
            * Quat::from_rotation_x(self.pitch)
            * Quat::from_rotation_z(-self.bank)
    }
    pub fn tick(&mut self, land: Range, time: f32, u: Stick, dt: f32) {
        let contact = self.clearance(land) < 0.002;
        let wet = land.bed(self.pos.xz()) < 0.;
        self.strike = (self.strike - dt).max(0.);
        if u.feed && self.strike == 0. {
            self.strike = 0.32;
        }
        self.food = (self.food - dt * (0.001 + 0.003 * self.effort)).max(0.);
        self.fatigue = (self.fatigue + dt * (0.26 * self.effort - 0.115)).clamp(0., 1.);
        if self.walking && u.beat && self.fatigue < 0.98 {
            self.walking = false;
            self.effort = 1.;
            self.fold = 0.;
            self.brake = 0.;
            self.v += self.forward() * self.kind.trim() * 0.59 + Vec3::Y * 4.35;
        }
        if self.walking {
            self.yaw += dt * u.roll * 2.9;
            let step = self.forward() * u.pull * (if wet { 0.9 } else { 2.4 });
            self.v += (step - point(self.v.xz(), 0.)) * dt * 10.;
            if u.hop && contact {
                self.v.y = 2.8;
            }
            self.v.y -= G * dt;
            self.phase += dt * 9. * self.v.xz().length();
            self.brake *= 1. - dt * 9.;
            self.fold += (1. - self.fold) * dt * 10.;
            self.bank *= 1. - dt * 10.;
            self.pitch *= 1. - dt * 10.;
            self.effort = 0.;
            self.flex = Vec2::ZERO;
            self.flex_rate = Vec2::ZERO;
            self.stalled = false;
            self.speed = self.v.xz().length();
        } else {
            self.fly(land.wind(self.pos, time), u, dt);
        }
        self.pos += self.v * dt;
        let gap = self.clearance(land);
        if gap <= 0. {
            if !self.walking {
                let normal = point(-land.slope(self.pos.xz()), 1.).normalize();
                let impact = (-self.v.dot(normal) - 3.5).max(0.) + 0.22 * (self.speed - 8.).max(0.);
                self.health = (self.health - impact * 0.055).max(0.);
                self.v *= 0.27;
            }
            self.walking = true;
            self.pos.y -= gap;
            self.v.y = 0.;
        } else if self.walking && gap > 0.55 {
            self.walking = false;
            self.fold = 0.;
        }
    }
    fn fly(&mut self, air: Vec3, u: Stick, dt: f32) {
        let (mass, area, span, hz) = self.kind.anatomy();
        let rel = self.v - air;
        let speed = rel.length();
        self.speed = speed;
        let dir = rel.normalize_or(self.forward());
        let flat = rel.xz().length();
        if flat > 0.8 {
            self.yaw = rel.x.atan2(-rel.z);
        }
        let right = self.forward().cross(Vec3::Y);
        let up = right.cross(dir).normalize_or(Vec3::Y);
        let flap = u.beat && !u.dive && !u.flare;
        let power = if flap {
            (1. - 0.7 * self.fatigue) * (0.55 + 0.45 * self.food)
        } else {
            0.
        };
        self.effort += (power - self.effort) * dt * 11.;
        self.phase += dt * TAU * hz * (0.12 + 0.88 * self.effort);
        self.brake += (f32::from(u.flare) - self.brake) * dt * 6.;
        self.fold += (0.84 * f32::from(u.dive && !u.flare) - self.fold) * dt * 5.;
        let roll_rate = (u.roll * 1.19 - self.bank) * (3.9 / span.sqrt());
        self.bank += roll_rate * dt;
        // Trim feathers unload at high dynamic pressure. Pulling beyond
        // critical incidence separates the flow: less lift and much more drag.
        let ratio = speed / self.kind.trim();
        let trim = 0.55 / (0.45 + 0.55 * ratio * ratio);
        let demand = trim + 0.79 * u.pull + 0.48 * self.brake + 0.07 * self.effort;
        let separation = ((demand - 1.32) / 0.46).clamp(0., 1.);
        self.stalled = separation > 0.38 && self.fold < 0.4;
        // Limit high-speed pull-out loads by flexing the wrists.
        let cap = 2.7 / (ratio * ratio).max(0.01);
        let cl = (demand.min(1.32) * (1. - 0.69 * separation) * (1. - self.fold)).clamp(-cap, cap);
        let cd = 0.023
            + 0.01 * (1. - self.fold)
            + cl * cl * area / (2.48 * span * span)
            + 0.43 * self.brake
            + 0.46 * separation;
        let pressure = 0.60 * speed * speed * area / mass * (1. - 0.70 * self.fold);
        // A damped spring lets the wings take a load before the tips settle.
        // Keep this response at the physics rate, independent of rendering.
        let load = cl * pressure / G - 1.;
        let bend = (0.14 * load + 0.024 * air.y).clamp(-0.19, 0.31);
        let twist = (0.043 * roll_rate + 0.05 * self.bank).clamp(-0.19, 0.19);
        let frequency = 16. / span.sqrt();
        let target = vec2(bend, twist) * (1. - self.fold);
        self.flex_rate +=
            ((target - self.flex) * frequency - self.flex_rate * 1.25) * frequency * dt;
        self.flex += self.flex_rate * dt;
        let lift = up * self.bank.cos() + right * self.bank.sin();
        let beat = self.effort * (1. - 0.62 * self.phase.cos());
        let muscle = (self.forward() * 3.6 + Vec3::Y * (3.1 + 3.4 * (1. - ratio).max(0.))) * beat;
        self.v += dt * ((lift * cl - dir * cd) * pressure + muscle - Vec3::Y * G);
        let path = rel.y.atan2(flat.max(0.8));
        self.pitch += (path + 0.14 * cl + 0.32 * self.brake - self.pitch) * dt * 8.;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn still_air_costs_height_or_speed() {
        for kind in [Kind::Jay, Kind::Kite, Kind::Hawk] {
            let mut b = Bird::new(Range(8));
            b.kind = kind;
            b.v = b.forward() * kind.trim();
            let energy = |b: Bird| G * b.pos.y + 0.5 * b.v.length_squared();
            let start = energy(b);
            for _ in 0..1200 {
                b.fly(Vec3::ZERO, Stick::default(), 1. / 120.);
                b.pos += b.v / 120.;
            }
            assert!(
                energy(b) < start && b.v.y < 0. && b.speed > kind.trim() * 0.75,
                "{b:?}"
            );
        }
    }
    #[test]
    fn a_slow_pull_stalls_and_releasing_recovers() {
        let mut b = Bird::new(Range(1));
        b.v = b.forward() * b.kind.trim() * 0.6;
        b.fly(
            Vec3::ZERO,
            Stick {
                pull: 1.,
                ..Stick::default()
            },
            1. / 120.,
        );
        assert!(b.stalled);
        for _ in 0..480 {
            b.fly(Vec3::ZERO, Stick::default(), 1. / 120.);
        }
        assert!(
            !b.stalled && b.speed > b.kind.trim() * 0.8 && b.v.y > -4.,
            "{b:?}"
        );
    }
    #[test]
    fn diving_then_banking_spends_altitude_and_changes_heading() {
        let mut b = Bird::new(Range(7));
        b.v = b.forward() * b.kind.trim();
        for _ in 0..240 {
            b.fly(
                Vec3::ZERO,
                Stick {
                    dive: true,
                    ..Stick::default()
                },
                1. / 120.,
            );
        }
        assert!(b.v.y < -8. && b.speed > b.kind.trim());
        for _ in 0..120 {
            b.fly(
                Vec3::ZERO,
                Stick {
                    roll: 0.6,
                    ..Stick::default()
                },
                1. / 120.,
            );
        }
        assert!(b.v.x > 1.);
    }
}
