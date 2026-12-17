//! Two streams of swifts braid together ahead of the caller. Each pair
//! responds a little later, so a bank ripples back through the flock.
use crate::{
    flight::Bird,
    plumage::{Mesh, tint},
    range::Range,
};
use glam::{Vec3, Vec3Swizzles};

#[derive(Default)]
pub struct Flock {
    birds: Vec<Swift>,
    age: f32,
    remaining: f32,
}
struct Swift {
    last: Vec3,
    pos: Vec3,
    v: Vec3,
    side: f32,
    rank: f32,
    phase: f32,
    bank: f32,
}

impl Flock {
    pub fn call(&mut self, b: Bird, land: Range) {
        self.remaining = 22.;
        if !self.birds.is_empty() {
            // A second call keeps the formation together without teleporting it.
            return;
        }
        self.age = 0.;
        let ahead = b.forward();
        for i in 0..32 {
            for side in [-1., 1.] {
                let rank = i as f32;
                let phase = rank * 2.4 + side;
                let mut pos = b.pos
                    + ahead * (44. + rank)
                    + ahead.cross(Vec3::Y) * side * (34. + rank)
                    + Vec3::Y * (7. + phase.sin() * 4.);
                pos.y = pos.y.max(land.floor(pos.xz()) + 5.);
                self.birds.push(Swift {
                    last: pos,
                    pos,
                    v: b.v,
                    side,
                    rank,
                    phase,
                    bank: 0.,
                });
            }
        }
    }
    pub fn step(&mut self, b: Bird, land: Range, dt: f32) {
        if self.birds.is_empty() {
            return;
        }
        self.age += dt;
        self.remaining -= dt;
        if self.remaining <= 0. {
            self.birds.clear();
            return;
        }
        let ahead = b.forward();
        let right = ahead.cross(Vec3::Y);
        for a in &mut self.birds {
            let delay = a.rank * 0.042;
            let t = self.age - delay;
            let arc = t * 1.36 - a.rank * 0.19;
            let leave = (8. - self.remaining - delay).max(0.);
            let width = 1.65 + 0.21 * a.rank + 0.74 * arc.sin() + leave * leave * 2.;
            let height = 1.35 * arc.cos() * a.side + 0.52 * (t + a.phase).sin() + leave * 3.;
            let mut goal = if b.walking {
                let angle = t * 0.95 + a.rank * 0.31 + a.side * std::f32::consts::FRAC_PI_2;
                let radial = Vec3::X * angle.cos() + Vec3::Z * angle.sin();
                b.pos
                    + radial * (8. + a.rank * 0.26 + leave * leave)
                    + Vec3::Y * (6. + a.rank * 0.15 + height)
            } else {
                b.pos
                    + ahead * (4. + a.rank * 0.83 + leave * 5.)
                    + right * width * a.side
                    + Vec3::Y * height
            };
            goal.y = goal.y.max(land.floor(goal.xz()) + 2.);
            let desired = b.v + (goal - a.pos) * (2.5 - delay);
            let acceleration = ((desired - a.v) * 3.).clamp_length_max(22.);
            a.bank += ((-acceleration.dot(a.v.normalize_or(ahead).cross(Vec3::Y)) * 0.056)
                .clamp(-1., 1.)
                - a.bank)
                * dt
                * 6.;
            a.last = a.pos;
            a.v = (a.v + acceleration * dt).clamp_length_max(42.);
            a.pos += a.v * dt;
            let floor = land.floor(a.pos.xz()) + 1.;
            if a.pos.y < floor {
                a.pos.y = floor;
                a.v.y = a.v.y.max(0.);
            }
        }
    }
    pub fn draw(&self, mesh: &mut Mesh, blend: f32) {
        let fade = (self.remaining * 0.5).clamp(0., 1.) * (self.age * 2.).min(1.);
        for a in &self.birds {
            let pos = a.last.lerp(a.pos, blend);
            let f = a.v.normalize_or(Vec3::NEG_Z);
            let r = f.cross(Vec3::Y).normalize_or(Vec3::X);
            let up = r.cross(f);
            let (s, c) = a.bank.sin_cos();
            let wing = r * c + up * s;
            let normal = up * c - r * s;
            let cycle = self.age * 38. + a.phase;
            let beat = (self.age * 3.1 + a.phase).sin().max(0.);
            let ink = tint(0x202039);
            for side in [-1., 1.] {
                let edge = wing * side;
                let wrist = pos
                    + (edge * 0.15 + f * 0.046 + normal * (0.03 + beat * cycle.sin() * 0.11))
                        * fade;
                let tip = wrist
                    + (edge * 0.17 - f * 0.16
                        + normal * (0.02 + beat * (cycle - 0.94).sin() * 0.16))
                        * fade;
                let tail = pos - f * 0.11 * fade;
                mesh.tri(pos + f * 0.094 * fade, wrist, tail, tint(0x60657b), 6.);
                mesh.tri(wrist, tip, tail, ink, 6.);
                mesh.tri(
                    pos,
                    tail + edge * 0.032 * fade,
                    tail + (edge * 0.075 - f * 0.11) * fade,
                    ink,
                    6.,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recall_extends_flight_without_restarting_the_formation() {
        let land = Range(47);
        let mut b = Bird::new(land);
        let mut flock = Flock::default();
        flock.call(b, land);
        for i in 0..40 * 120 {
            if i == 12 * 120 {
                b.walking = true;
                b.pos.y -= b.clearance(land);
                b.v = Vec3::ZERO;
            }
            if i == 16 * 120 {
                let age = flock.age;
                let count = flock.birds.len();
                flock.call(b, land);
                assert_eq!(flock.age, age);
                assert_eq!(flock.birds.len(), count);
            }
            flock.step(b, land, 1. / 120.);
            if i < 30 * 120 {
                assert!(!flock.birds.is_empty());
            }
            for a in &flock.birds {
                assert!(a.pos.is_finite() && a.pos.y > land.floor(a.pos.xz()));
            }
        }
        assert!(flock.birds.is_empty());
    }
}
