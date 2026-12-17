//! Seven resident hawks work one thermal: they circle its leaning core, rise
//! with the sampled air, beat clear of terrain, spill out at the top and
//! glide back in low. Nothing here reads or writes the player's energy.
use crate::{
    flight::{Bird, Kind},
    range::{Range, point},
};
use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use std::f32::consts::TAU;

const G: f32 = 9.81;
/// Begin beating when the terrain ahead comes within this many metres.
const MARGIN: f32 = 34.;

#[derive(Clone, Copy)]
struct Site {
    foot: Vec2,
    ground: f32,
    /// +1 circles with yaw increasing, -1 the other way; shared by the kettle.
    turn: f32,
}
struct Hawk {
    last: Bird,
    now: Bird,
    /// Wind at the last sample, held between samples.
    air: Vec3,
    /// Surface below, and the highest surface along the next three seconds.
    under: f32,
    deck: f32,
    vy: f32,
    radius: f32,
    /// Where this bird believes the core is, relative to the nominal shaft.
    bias: Vec2,
    mean: f32,
    spill: bool,
    /// Height above the site that ends the current climb or descent.
    mark: f32,
    laps: u32,
}
pub struct Kettle {
    site: Site,
    slot: usize,
    birds: [Hawk; 7],
}
fn roll(land: Range, foot: Vec2, i: usize, k: u32) -> f32 {
    land.scatter(foot.floor() + vec2(31. * i as f32 + 7., 17. * k as f32 + 3.))
}
impl Kettle {
    pub fn new(land: Range, foot: Vec2, ground: f32) -> Self {
        let turn = if roll(land, foot, 9, 0) < 0.5 {
            -1.
        } else {
            1.
        };
        let egg = Bird::new(land);
        let birds = std::array::from_fn(|i| {
            let r = |k| roll(land, foot, i, k);
            let radius = 19. + 12. * r(0);
            // Stride two through seven height bands so neighbours start apart.
            let h = 34. + 17. * ((i * 2 % 7) as f32 + r(1));
            let out = Vec2::from_angle(TAU * r(2));
            let inbound = i < 5;
            let p = foot + land.lean(h) + out * if inbound { 185. + r(8) * 55. } else { radius };
            let under = land.floor(p);
            let along = if inbound {
                -out
            } else {
                turn * vec2(-out.y, out.x)
            };
            let mut now = egg;
            now.kind = Kind::Hawk;
            now.pos = point(p, (ground + h).max(under + 34.));
            now.yaw = along.x.atan2(-along.y);
            now.bank = turn * 0.4;
            now.pitch = -0.07;
            now.phase = TAU * r(3);
            now.speed = now.kind.trim();
            now.v = point(along * now.speed, 0.);
            Hawk {
                last: now,
                now,
                air: Vec3::ZERO,
                under,
                deck: under,
                vy: 0.,
                radius,
                bias: Vec2::ZERO,
                mean: 1.5,
                spill: false,
                mark: (190. + 240. * r(4)).max(h + 30.),
                laps: 0,
            }
        });
        Self {
            site: Site { foot, ground, turn },
            slot: (roll(land, foot, 8, 0) * 14.) as usize % 14,
            birds,
        }
    }

    /// One 120 Hz tick. One bird senses per tick, alternating wind and
    /// terrain: half a wind query and one and a half surface queries a tick.
    pub fn step(&mut self, land: Range, player: Bird, time: f32, dt: f32) {
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        let site = self.site;
        if let Some(h) = self.birds.get_mut(self.slot / 2) {
            if self.slot.is_multiple_of(2) {
                h.feel(land, site.foot, time);
            } else {
                h.scan(land);
            }
        }
        self.slot = (self.slot + 1) % 14;
        for (i, h) in self.birds.iter_mut().enumerate() {
            h.fly(land, site, i, player, dt);
        }
    }

    /// `blend` 0 is the previous tick, 1 the current one.
    pub fn poses(&self, blend: f32) -> impl Iterator<Item = Bird> + '_ {
        let k = blend.clamp(0., 1.);
        self.birds.iter().map(move |h| {
            let (a, mut b) = (h.last, h.now);
            let mix = |from: f32, to: f32| from + (to - from) * k;
            let turn = b.yaw - a.yaw;
            b.pos = a.pos.lerp(b.pos, k);
            b.v = a.v.lerp(b.v, k);
            b.yaw = a.yaw + turn.sin().atan2(turn.cos()) * k;
            b.bank = mix(a.bank, b.bank);
            b.pitch = mix(a.pitch, b.pitch);
            b.phase = mix(a.phase, b.phase);
            b.fold = mix(a.fold, b.fold);
            b.effort = mix(a.effort, b.effort);
            b.speed = mix(a.speed, b.speed);
            b
        })
    }
}
impl Hawk {
    /// The shaft leans downwind with height, as `Range::wind` builds it.
    fn core(&self, land: Range, foot: Vec2) -> Vec2 {
        foot + land.lean((self.now.pos.y - self.under).max(0.)) + self.bias
    }
    fn feel(&mut self, land: Range, foot: Vec2, time: f32) {
        self.air = land.wind(self.now.pos, time);
        if !self.spill {
            // Shift the circle toward the side that lifts better than usual.
            let out = (self.now.pos.xz() - self.core(land, foot)).normalize_or_zero();
            self.bias = (self.bias + out * (self.air.y - self.mean) * 0.06).clamp_length_max(40.);
        }
        self.mean += (self.air.y - self.mean) * 0.006;
    }
    fn scan(&mut self, land: Range) {
        let (p, track) = (self.now.pos.xz(), self.now.v.xz());
        self.under = land.floor(p);
        self.deck = self
            .under
            .max(land.floor(p + track * 1.3))
            .max(land.floor(p + track * 3.));
    }
    fn fly(&mut self, land: Range, site: Site, i: usize, player: Bird, dt: f32) {
        // Wrap before copying so both ends of the blend share one turn.
        self.now.phase %= TAU;
        self.last = self.now;
        let pos = self.now.pos;
        let h = pos.y - site.ground;
        if self.spill && (h < self.mark || pos.y - self.deck < 40.) {
            self.spill = false;
            self.laps += 1;
            self.mark = (190. + 240. * roll(land, site.foot, i, self.laps)).max(h + 40.);
        } else if !self.spill && h > self.mark {
            self.spill = true;
            self.laps += 1;
            self.mark = 55. + 60. * roll(land, site.foot, i, self.laps);
        }
        // Soar inside the core; spill to a wide lap through the ring of sink.
        let r = if self.spill {
            90. + 1.5 * self.radius
        } else {
            self.radius
        };
        let offset = pos.xz() - self.core(land, site.foot);
        let dist = offset.length();
        let out = offset.normalize_or(Vec2::X);
        let along = site.turn * vec2(-out.y, out.x);
        let mut want = (along - out * ((dist - r) / 24.).clamp(-1., 2.)).normalize_or(along)
            - self.air.xz() / self.now.speed;
        // Give way only at a few wingspans; the player gets nothing back.
        let gap = pos - player.pos;
        let near = gap.length();
        if near < 16. {
            want += gap.xz().normalize_or(along) * (3. * (1. - near / 16.));
        }
        let b = &mut self.now;
        let err = want.x.atan2(-want.y) - b.yaw;
        let err = err.sin().atan2(err.cos());
        let lead = site.turn
            * (b.speed * b.speed / (G * r)).atan()
            * (1. - (dist - r).abs() / r).clamp(0., 1.);
        b.bank += ((lead + 1.4 * err).clamp(-0.85, 0.85) - b.bank) * (2.5 * dt).min(1.);
        b.yaw = (b.yaw + dt * G * b.bank.tan() / b.speed).rem_euclid(TAU);
        let power = ((self.deck + MARGIN - pos.y) / 10.).clamp(0., 1.);
        b.effort += (power - b.effort) * (4. * dt).min(1.);
        let tuck = if self.spill {
            0.55 * (1. - b.effort)
        } else {
            0.
        };
        b.fold += (tuck - b.fold) * (1.5 * dt).min(1.);
        b.speed += (b.kind.trim() * (1. + 0.4 * b.fold) - b.speed) * dt.min(1.);
        // Still-air sink grows with load factor and with a tucked wing.
        let sink = 0.8 * (1. + 3. * b.fold) / b.bank.cos().powf(1.5);
        let climb = self.air.y - sink + 5. * b.effort;
        self.vy += (climb - self.vy) * (3. * dt).min(1.);
        b.v = point(
            vec2(b.yaw.sin(), -b.yaw.cos()) * b.speed + self.air.xz(),
            self.vy,
        );
        let mut next = b.pos + b.v * dt;
        // A cliff can rise faster than a bird can climb. Block uphill
        // travel while turning away rather than snapping up the cliff.
        if next.y < self.deck + 24. && next.y < land.floor(next.xz()) + 5. {
            next = point(pos.xz(), next.y.max(pos.y));
            b.v = (next - pos) / dt;
        }
        b.pos = next;
        let nose = ((self.vy - self.air.y) / b.speed).clamp(-0.6, 0.6);
        b.pitch += (nose - b.pitch) * (4. * dt).min(1.);
        b.slip = 0.;
        if b.effort > 0.03 {
            b.phase += dt * TAU * b.kind.anatomy().3;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn residents_fly_continuously_and_gain_height_in_rising_air() {
        let land = Range::new(8);
        let player = Bird::new(land);
        let foot = (0..25)
            .find_map(|i| land.anchor(vec2((i % 5 - 2) as f32, (i / 5 - 2) as f32), |_| true))
            .unwrap();
        let mut flock = Kettle::new(land, foot, land.floor(foot));
        let dt = 1. / crate::flight::HZ as f32;
        let mut climbing = 0;
        for tick in 0..4800 {
            let t = tick as f32 * dt;
            flock.step(land, player, t, dt);
            for (a, b) in flock.poses(0.).zip(flock.poses(1.)) {
                assert!(a.pos.distance(b.pos) < dt * 30.);
                if tick % 24 == 0 {
                    assert!(b.clearance(land) > 0.);
                    if b.v.y > 0.5 && b.effort < 0.01 && land.wind(b.pos, t).y > 1. {
                        climbing += 1;
                    }
                }
            }
        }
        assert!(climbing > 0);
    }
}
