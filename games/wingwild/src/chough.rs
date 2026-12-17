//! Resident gliders sample short banked paths over the summit shoulder.
use crate::{
    flight::Bird,
    plumage::{Mesh, tint},
    range::Range,
};
use glam::{FloatExt, Vec3, Vec3Swizzles};
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
struct Pose {
    pos: Vec3,
    fwd: Vec3,
    bank: f32,
    effort: f32,
    phase: f32,
}
struct Glider {
    last: Pose,
    now: Pose,
    speed: f32,
    offset: Vec3,
    wind: Vec3,
    target_bank: f32,
    deck: f32,
    vz: f32,
    tone: f32,
}
pub struct Residents {
    birds: [Glider; 7],
    home: Vec3,
    slot: usize,
}
fn heading(yaw: f32) -> Vec3 {
    let (s, c) = yaw.sin_cos();
    Vec3::new(s, 0., -c)
}
fn sink(bank: f32) -> f32 {
    0.73 / bank.cos().powi(2)
}
impl Residents {
    pub fn new(land: Range, perch: Bird) -> Self {
        let ahead = heading(perch.yaw);
        let side = ahead.cross(Vec3::Y);
        // Resident choughs work the nearest rising shoulder. Prefer the
        // side that can carry a whole turn, not just one lucky gust.
        let mut home = perch.pos + ahead * 32.;
        let mut best = f32::NEG_INFINITY;
        for d in [27., 38., 54.] {
            for lateral in [-0.42, -0.18, 0.18, 0.42] {
                let p = perch.pos + (ahead + side * lateral) * d - Vec3::Y * d * 0.14;
                let mut strength = 0.;
                for offset in [-side * 8., side * 8., ahead * 10.] {
                    let q = p + offset;
                    let h = q.y - land.floor(q.xz());
                    strength += land.wind(q, 0.).y.clamp(-2., 4.) - 0.25 * (18. - h).max(0.);
                }
                if strength > best {
                    best = strength;
                    home = p;
                }
            }
        }
        let birds = std::array::from_fn(|i| {
            let hash = |k| land.scatter(glam::vec2(i as f32, k));
            let offset = side * (2.3 * (i as f32 - 3.)) + ahead * (16. * hash(1.) - 8.);
            let mut pos = home + offset;
            let floor = land.floor(pos.xz());
            pos.y = (pos.y + 9. * hash(2.) - 5.).max(floor + 8.);
            let now = Pose {
                pos,
                fwd: heading(perch.yaw - 1. + 2. * hash(3.)),
                bank: 0.,
                effort: 0.,
                phase: TAU * hash(4.),
            };
            Glider {
                now,
                last: now,
                speed: 8. + 1.8 * hash(5.),
                offset,
                wind: Vec3::ZERO,
                target_bank: 0.,
                deck: floor,
                vz: 0.,
                tone: 0.85 + 0.3 * hash(6.),
            }
        });
        Self {
            birds,
            home,
            slot: 0,
        }
    }

    /// Advance once per caller-owned 120 Hz tick, independent of player motion.
    pub fn step(&mut self, land: Range, time: f32, dt: f32) {
        let Some(leader) = self.birds.first().map(|b| b.now) else {
            return;
        };
        for (i, b) in self.birds.iter_mut().enumerate() {
            if self.slot == i * 7 {
                let follow = (i != 0).then_some(leader.pos + leader.fwd * 1.5 + b.offset);
                b.sense(land, time, self.home, follow);
            }
            b.advance(self.home, dt);
        }
        self.slot = (self.slot + 1) % 49;
    }

    pub fn nearest(&self, pos: Vec3) -> Option<(Vec3, f32)> {
        self.birds
            .iter()
            .map(|b| b.now)
            .min_by(|a, b| {
                a.pos
                    .distance_squared(pos)
                    .total_cmp(&b.pos.distance_squared(pos))
            })
            .map(|b| (b.pos, b.effort))
    }

    pub fn draw(&self, mesh: &mut Mesh, viewer: Vec3, blend: f32) {
        for b in &self.birds {
            b.draw(mesh, viewer, blend.clamp(0., 1.));
        }
    }
}
impl Glider {
    fn sense(&mut self, land: Range, time: f32, home: Vec3, follow: Option<Vec3>) {
        let p = self.now;
        self.wind = land.wind(p.pos, time);
        let yaw = p.fwd.x.atan2(-p.fwd.z);
        let track = heading(yaw) * self.speed + self.wind;
        self.deck = [0., 0.5, 1., 1.5]
            .into_iter()
            .map(|t| land.floor((p.pos + track * t).xz()))
            .fold(f32::NEG_INFINITY, f32::max);
        let mut best = f32::NEG_INFINITY;
        for bank in [-0.95_f32, -0.48, 0., 0.48, 0.95] {
            let horizon = 2.3;
            // Check the middle as well as the exit of each turning arc.
            let arc = |t: f32| {
                let half = 0.5 * 9.81 * bank.tan() / self.speed * t;
                let chord = if half.abs() < 0.001 {
                    1.
                } else {
                    half.sin() / half
                };
                p.pos
                    + (self.wind + heading(yaw + half) * (self.speed * chord)
                        - Vec3::Y * sink(bank))
                        * t
            };
            let mid = arc(horizon * 0.5);
            let end = arc(horizon);
            let clear = (end.y - land.floor(end.xz())).min(mid.y - land.floor(mid.xz()));
            let radius = end.xz().distance(home.xz());
            let score = land.wind(end, time + horizon).y
                - sink(bank)
                - 1.8 * (7. - clear).max(0.)
                - 0.025 * (radius - 10.).max(0.).powi(2)
                - follow.map_or(0., |q| 0.11 * (q.xz().distance(end.xz()) - 6.).max(0.))
                - 0.22 * (bank - p.bank).abs();
            if score > best {
                best = score;
                self.target_bank = bank;
            }
        }
    }

    fn advance(&mut self, home: Vec3, dt: f32) {
        self.last = self.now;
        let p = &mut self.now;
        p.bank += (self.target_bank - p.bank) * (3. * dt).min(1.);
        let yaw = p.fwd.x.atan2(-p.fwd.z) + dt * 9.81 * p.bank.tan() / self.speed;
        let dir = heading(yaw);
        let glide = self.wind.y - sink(p.bank);
        let target = (self.deck + 8.).max(home.y + 2. + self.offset.x * 0.18);
        let power = ((target - p.pos.y - glide * 1.5) / 4.).clamp(0., 1.);
        p.effort += (power - p.effort) * (4. * dt).min(1.);
        // Spill height in sustained lift instead of drifting out of the summit view.
        let dive = ((p.pos.y - (home.y + 11.).max(self.deck + 9.)) * 0.65).clamp(0., 12.);
        self.vz += (glide + 8. * p.effort - dive - self.vz) * (3. * dt).min(1.);
        p.fwd = (dir * self.speed + Vec3::Y * (self.vz - self.wind.y)).normalize_or(dir);
        let mut velocity = dir * self.speed + self.wind;
        velocity.y = self.vz;
        p.pos += velocity * dt;
        p.phase = (p.phase + dt * TAU * (self.speed * 0.5)) % TAU;
    }

    fn draw(&self, mesh: &mut Mesh, viewer: Vec3, blend: f32) {
        let (a, b) = (self.last, self.now);
        let pos = a.pos.lerp(b.pos, blend);
        let fade = ((380. - pos.distance(viewer)) / 120.).clamp(0., 1.);
        if fade <= 0. {
            return;
        }
        let fwd = a.fwd.lerp(b.fwd, blend).normalize_or(b.fwd);
        let side0 = fwd.cross(Vec3::Y).normalize_or(Vec3::X);
        let up0 = side0.cross(fwd);
        let bank = a.bank.lerp(b.bank, blend);
        let (sb, cb) = bank.sin_cos();
        let (side, up) = (side0 * cb - up0 * sb, up0 * cb + side0 * sb);
        let amp = a.effort.lerp(b.effort, blend);
        let ph = a.phase + (b.phase - a.phase).rem_euclid(TAU) * blend;
        let centre = pos - up * (0.015 * amp * amp * (ph - 0.3).sin());
        let at = |x: f32, y: f32, z: f32| centre + (side * x + up * y + fwd * z) * fade;
        let tone = self.tone;
        let (coat, dark) = (tint(0x171b26) * tone, tint(0x0c0e14) * tone);
        let (nose, tail, top, belly) = (
            at(0., 0.01, 0.14),
            at(0., 0.005, -0.10),
            at(0., 0.045, 0.),
            at(0., -0.04, 0.),
        );
        let (left, right_b) = (at(-0.04, 0., 0.01), at(0.04, 0., 0.01));
        for (a, b, c) in [
            (nose, top, right_b),
            (nose, right_b, belly),
            (nose, belly, left),
            (nose, left, top),
            (tail, right_b, top),
            (tail, belly, right_b),
            (tail, left, belly),
            (tail, top, left),
        ] {
            mesh.tri(a, b, c, coat, 0.);
        }
        let bill_tip = at(0., -0.012, 0.185);
        mesh.tri(
            at(-0.014, 0.008, 0.125),
            at(0.014, 0.008, 0.125),
            bill_tip,
            tint(0xf2b51e),
            0.,
        );
        mesh.tri(
            at(0., 0.028, 0.125),
            at(0., -0.014, 0.125),
            bill_tip,
            tint(0xf2b51e),
            0.,
        );
        let fan = 0.028 + 0.035 * (1. - amp) + 0.016 * bank.abs();
        mesh.tri(tail, at(-fan, 0.002, -0.20), at(0., 0.004, -0.21), dark, 0.);
        mesh.tri(tail, at(0., 0.004, -0.21), at(fan, 0.002, -0.20), dark, 0.);
        let a1 = 0.10 + 0.10 * (1. - amp) + 0.75 * amp * amp * ph.sin();
        let a2 = 0.06
            + 0.08 * (1. - amp)
            + 0.95 * amp * amp * (ph - 0.6).sin()
            + 0.05 * (1. - amp) * bank;
        for s in [-1., 1.] {
            let (x1, y1, z1) = (
                s * (0.035 + 0.165 * a1.cos()),
                0.02 + 0.165 * a1.sin(),
                0.01,
            );
            let (x2, y2, z2) = (
                x1 + s * 0.20 * a2.cos(),
                y1 + 0.20 * a2.sin(),
                z1 - 0.03 - 0.045 * amp * amp * (ph - 0.6).sin().max(0.),
            );
            let (rl, rt, wl, wt, ol, ot) = (
                at(s * 0.035, 0.02, 0.075),
                at(s * 0.035, 0.015, -0.085),
                at(x1, y1, z1 + 0.06),
                at(x1, y1 - 0.005, z1 - 0.07),
                at(x2, y2, z2 + 0.04),
                at(x2, y2, z2 - 0.04),
            );
            mesh.tri(rl, wl, wt, coat, 0.);
            mesh.tri(rl, wt, rt, coat, 0.);
            mesh.tri(wl, ol, ot, dark, 0.);
            mesh.tri(wl, ot, wt, dark, 0.);
            let splay = 0.55 + 0.45 * (1. - amp);
            for k in 0..4 {
                let f = k as f32 / 3.;
                let tip = at(
                    x2 + s * (0.06 - 0.018 * f) * splay,
                    y2 + 0.02 * (a2 - 0.25 * f).sin(),
                    z2 + 0.035 - 0.115 * f * splay,
                );
                mesh.tri(
                    at(x2, y2, z2 + 0.035 - 0.075 * f),
                    at(x2, y2, z2 + 0.007 - 0.075 * f),
                    tip,
                    dark,
                    0.,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rising_air_carries_an_unpowered_glider_but_still_air_does_not() {
        let land = Range::new(47);
        let mut flock = Residents::new(land, Bird::new(land));
        for b in &mut flock.birds {
            let home = b.now.pos - Vec3::Y * 10.;
            b.deck = home.y - 10.;
            for lift in [0., 2.] {
                b.wind = Vec3::Y * lift;
                b.vz = 0.;
                let y = b.now.pos.y;
                for _ in 0..120 {
                    b.advance(home, 1. / 120.);
                }
                assert_eq!(b.now.effort, 0.);
                assert!(if lift > 0. {
                    b.now.pos.y > y
                } else {
                    b.now.pos.y < y
                });
            }
        }
    }

    #[test]
    fn fixed_ticks_keep_residents_local_and_continuous() {
        let land = Range::new(95);
        let mut flock = Residents::new(land, crate::summit::perched(land));
        for tick in 0..7200 {
            flock.step(land, tick as f32 / 120., 1. / 120.);
            for b in &flock.birds {
                assert!(b.now.pos.y > land.floor(b.now.pos.xz()) + 1.);
                assert!(b.now.pos.distance(b.last.pos) < 0.25);
                assert!(b.now.pos.distance(flock.home) < 85.);
                assert!((0. ..=1.).contains(&b.now.effort));
            }
        }
    }
}
