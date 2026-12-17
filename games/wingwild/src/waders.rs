//! Pearl cranes. Each bird commutes between two real shallows.
use crate::{
    day::Day,
    flight::Bird,
    plumage::{Mesh, tint},
    range::{Range, point},
};
use glam::{FloatExt, Vec2, Vec3, Vec3Swizzles, vec2};
use std::f32::consts::TAU;

const COUNT: usize = 14;
const HIP: f32 = 0.74;
const LOCAL_SQ: f32 = 950. * 950.;

#[derive(Clone, Copy)]
struct Patch {
    center: Vec2,
    tangent: Vec2,
}

// Bisect the waterline. Require room for the legs to wander along it,
// so an underwater wall or a near-vertical drop never hosts a feeding line.
fn shore(land: Range, mut dry: Vec2, mut wet: Vec2) -> Option<Patch> {
    if land.bed(dry) < 0. || land.bed(wet) > -0.2 {
        return None;
    }
    for _ in 0..12 {
        let mid = dry.lerp(wet, 0.5);
        if land.bed(mid) > -0.08 {
            dry = mid;
        } else {
            wet = mid;
        }
    }
    let slope = land.slope(wet);
    let tangent = slope.perp().normalize_or(Vec2::X);
    (slope.length() < 0.55
        && [-1., 1.]
            .into_iter()
            .all(|d| land.bed(wet + tangent * d) > -0.35))
    .then_some(Patch {
        center: wet,
        tangent,
    })
}

#[derive(Clone, Copy)]
struct Crane {
    patch: Patch,
    other: Patch,
    home: bool,
    pos: Vec3,
    last: Vec3,
    facing: Vec2,
    velocity: Vec3,
    escape: Vec2,
    wind: Vec3,
    sample: f32,
    alarm: f32,
    rest: f32,
    air: f32,
    spread: f32,
    bank: f32,
    pace: f32,
    beat: f32,
    gait: f32,
    vigor: f32,
}

pub struct Colony {
    center: Vec3,
    pending: f32,
    birds: [Crane; COUNT],
}

impl Colony {
    pub fn survey(land: Range, at: Vec2) -> Option<Self> {
        // A pair of spits on the same bay. Search outwards so a near
        // crossing wins, but don't force a colony on an unsuitable coast.
        for step in 1..=18 {
            for i in 0..20 {
                let dir = Vec2::from_angle(TAU * i as f32 / 20.);
                let wet = at + dir * (step as f32 * 96.);
                let Some(first) = shore(land, wet - dir * 96., wet) else {
                    continue;
                };
                let p = first.center;
                let along = first.tangent;
                let inland = land.slope(p).normalize_or(-dir);
                let patches = (0..COUNT)
                    .map(|j| {
                        let d = (j as f32 - 6.5) * 3.;
                        let bank = |shift| {
                            let q = p + along * (d + shift);
                            shore(land, q + inland * 28., q - inland * 28.)
                        };
                        Some((bank(0.)?, bank(124.)?))
                    })
                    .collect::<Option<Vec<_>>>();
                if let Some(pairs) = patches.and_then(|v| v.try_into().ok()) {
                    return Some(Self::new(land, pairs));
                }
            }
        }
        None
    }
    fn new(land: Range, patches: [(Patch, Patch); COUNT]) -> Self {
        let center = patches
            .iter()
            .map(|(a, b)| a.center + b.center)
            .sum::<Vec2>()
            / (2 * COUNT) as f32;
        let mut index = 0;
        let birds = patches.map(|(patch, other)| {
            let i = index;
            index += 1;
            let n = |k| land.scatter(vec2(741. + i as f32, k));
            let pace = TAU * n(5.);
            let p = patch.center + patch.tangent * (0.72 * pace.sin());
            let pos = point(p, (land.bed(p) + HIP).max(0.35));
            Crane {
                patch,
                other,
                home: true,
                pos,
                last: pos,
                facing: patch.tangent * pace.cos().signum(),
                velocity: Vec3::ZERO,
                escape: Vec2::ZERO,
                wind: Vec3::ZERO,
                sample: 0.18 * n(6.),
                alarm: 0.,
                rest: 0.,
                air: 0.,
                spread: 0.,
                bank: 0.,
                pace,
                beat: TAU * n(7.),
                gait: TAU * n(8.),
                vigor: n(9.),
            }
        });
        Self {
            center: point(center, 0.),
            pending: 0.,
            birds,
        }
    }

    /// Stable slot order; world position and optional flight velocity.
    pub fn observe(&self) -> [(Vec3, Option<Vec3>); COUNT] {
        self.birds
            .each_ref()
            .map(|b| (b.pos, (b.air > 0.).then_some(b.velocity)))
    }

    pub fn step(&mut self, land: Range, player: Bird, time: f32, dt: f32, day: Day) {
        // Batch fixed ticks only beyond the draw gate. Keep the same alarm,
        // flight and landing states: there is no resurvey on either edge.
        // A tenth of a second keeps even the fastest blend (spread) below 1.
        if self.center.distance_squared(player.pos) > LOCAL_SQ {
            self.pending += dt;
            if self.pending >= 0.1 {
                let elapsed = std::mem::take(&mut self.pending);
                self.advance(land, player, time, elapsed, day);
            }
            return;
        }
        // Finish the partial batch before recording the local interpolation pair.
        if self.pending > 0. {
            let elapsed = std::mem::take(&mut self.pending);
            self.advance(land, player, time - dt, elapsed, day);
        }
        self.advance(land, player, time, dt, day);
    }

    fn advance(&mut self, land: Range, player: Bird, time: f32, dt: f32, day: Day) {
        // Short winter days draw more birds to the sheltered lagoon. Fly
        // between both surveyed sites rather than resetting at sundown.
        let [_, _, autumn, winter] = day.seasons();
        let light = day.daylight() - 0.19 * autumn - 0.38 * winter;
        let flock = self.observe();
        for b in &mut self.birds {
            b.last = b.pos;
            let n = b.vigor;
            if b.air > 0. {
                let mut repel = Vec3::ZERO;
                for &(p, flying) in &flock {
                    let d = b.pos - p;
                    if flying.is_some() && d.length_squared() < 16. {
                        repel += d.normalize_or_zero() * (4. - d.length());
                    }
                }
                b.fly(land, time, dt, repel);
            } else {
                let range = if player.walking {
                    13. + 9. * n
                } else {
                    76. + 14. * n
                };
                let threat = b.pos - player.pos;
                let disturbed = threat.length() < range;
                // A nearby takeoff ripples along the feeding line. Ignore
                // arrivals on the opposite bank and birds already settling.
                let alarm = flock.iter().any(|&(p, flying)| {
                    flying.is_some_and(|v| v.y > 1.)
                        && p.y < 4.
                        && p.distance_squared(b.pos) < 14. * 14.
                });
                if b.alarm <= 0. && b.rest >= 0. && (disturbed || alarm) {
                    b.alarm = 0.19 + 0.52 * n;
                    let away = threat.xz().normalize_or_zero();
                    b.wind = land.wind(b.pos, time);
                    let out = away - b.wind.xz().normalize_or_zero() * 0.34;
                    // Fan out along the bank. Reject climbs into wooded ground
                    // before committing to the first two seconds of flight.
                    let axis = b.patch.tangent;
                    let across = (b.other.center - b.pos.xz()).normalize_or(Vec2::X);
                    let mut best = f32::NEG_INFINITY;
                    b.escape = across;
                    for dir in [axis, -axis, across, out.normalize_or(axis)] {
                        let score = dir.dot(out + across * 0.33);
                        if score > best
                            && [7_f32, 15., 24., 32.].into_iter().all(|d| {
                                land.floor((b.pos.xz() + dir * d).round()) < (0.2 * d).min(2.8)
                            })
                        {
                            best = score;
                            b.escape = dir;
                        }
                    }
                }
                b.rest += dt;
                let threshold = 0.48 * n - 0.19;
                let commute = if b.home {
                    light < threshold - 0.07
                } else {
                    light > threshold + 0.07
                };
                if b.alarm <= 0.
                    && commute
                    && b.rest > 19. + 17. * n
                    && b.other.center.distance(player.pos.xz()) > 105.
                {
                    // Each bird takes off at its own moment.
                    b.alarm = 0.48 + 0.72 * n;
                    b.escape = (b.other.center - b.pos.xz()).normalize_or(-Vec2::X);
                }
                b.feed(land, dt);
            }
            b.spread += ((if b.air > 0. { 1. } else { 0. }) - b.spread) * (dt * 7.);
            b.beat = (b.beat + dt * TAU * (2.45 + 0.42 * n)) % TAU;
        }
    }

    pub fn draw(&self, mesh: &mut Mesh, eye: Vec3, blend: f32) {
        if self.center.distance_squared(eye) < LOCAL_SQ {
            for b in &self.birds {
                b.draw(mesh, eye, blend);
            }
        }
    }
}

impl Crane {
    fn face(&mut self, dir: Vec2, turn: f32) {
        let angle = self.facing.perp_dot(dir).atan2(self.facing.dot(dir));
        self.facing = Vec2::from_angle(angle.clamp(-turn, turn))
            .rotate(self.facing)
            .normalize_or(dir);
    }

    fn feed(&mut self, land: Range, dt: f32) {
        if self.alarm > 0. {
            self.face(self.escape, 6. * dt);
            self.alarm -= dt;
            if self.alarm <= 0. {
                std::mem::swap(&mut self.patch, &mut self.other);
                self.home = !self.home;
                self.air = dt;
                self.velocity = point(self.escape * 1.8, 2.1);
            }
            return;
        }
        self.pace = (self.pace + dt * (0.38 + 0.21 * self.vigor)) % TAU;
        let axis = self.patch.tangent;
        self.face(axis * self.pace.cos().signum(), 2.6 * dt);
        let goal = self.patch.center + axis * (0.72 * self.pace.sin());
        let step = (goal - self.pos.xz()).clamp_length_max(0.46 * dt);
        self.gait = (self.gait + step.length() * 9.) % TAU;
        let p = self.pos.xz() + step;
        self.pos = point(p, (land.bed(p) + HIP).max(0.35));
    }

    fn fly(&mut self, land: Range, time: f32, dt: f32, repel: Vec3) {
        let delta = self.patch.center - self.pos.xz();
        let d = delta.length();
        self.air += dt;
        self.sample -= dt;
        if self.sample <= 0. {
            self.wind = land.wind(self.pos, time);
            self.sample += 0.23;
        }
        // Wind triangle: spend part of cruise airspeed crabbing across the
        // breeze. Brake into a feet-first flare with bounded acceleration.
        let course = self
            .escape
            .lerp(delta.normalize_or_zero(), self.air.smoothstep(1., 3.));
        let dir = course.normalize_or(self.escape);
        let cruise = 11.8 + 1.9 * self.vigor;
        let cross = self.wind.xz().perp_dot(dir);
        let speed = (cruise * cruise - cross * cross).max(0.).sqrt() + self.wind.xz().dot(dir);
        let goal = dir * speed.max(0.).min((7. * d).sqrt()) + repel.xz() * 1.7;
        let v = self.velocity.xz();
        let accel = ((goal - v) * 3.).clamp_length_max(6.);
        let next = v + accel * dt;
        self.face((next - self.wind.xz()).normalize_or(dir), 2.8 * dt);
        self.bank += (self.facing.perp_dot(accel).atan2(9.81) - self.bank) * (dt * 5.);
        let p = self.pos.xz() + next * dt;
        let ground = land.surface(p);
        let floor = ground.water_y.max(ground.bed);
        let free = d.smoothstep(1., 9.);
        let ahead = land.floor((p + next * 0.85).round());
        let height = (9. + 5. * self.vigor).min((d - 0.35 * next.length()).max(0.) * 0.21);
        let target = floor + height + 0.37 + ((ahead - floor).max(0.) + repel.y) * free;
        let climb = ((target - self.pos.y) * 2. + 0.3 * self.wind.y * free).clamp(-3.8, 3.2);
        let vz = self.velocity.y + (climb - self.velocity.y).clamp(-6. * dt, 6. * dt);
        self.velocity = point(next, vz);
        let deck = (ground.bed + HIP).max(floor + 0.48);
        self.pos = point(p, (self.pos.y + vz * dt).max(deck));
        if d < 0.34 && self.pos.y <= deck + 0.03 {
            self.air = 0.;
            self.rest = -3.;
            self.pace = if self.facing.dot(self.patch.tangent) > 0. {
                0.
            } else {
                TAU * 0.5
            };
        }
    }

    fn draw(&self, mesh: &mut Mesh, eye: Vec3, blend: f32) {
        let pos = self.last.lerp(self.pos, blend);
        let range = pos.distance(eye);
        let scale = 1. - range.smoothstep(405., 640.);
        if scale <= 0. {
            return;
        }
        let a = self.spread;
        let f = point(self.facing, 0.);
        let r = f.cross(Vec3::Y);
        let room = pos.y.smoothstep(0.8, 2.);
        let (s, c) = (a * self.bank * room).sin_cos();
        let side = r * c - Vec3::Y * s;
        let up = r * s + Vec3::Y * c;
        let at = |x: f32, y: f32, z: f32| pos + scale * (side * x + up * y + f * z);
        let pearl = tint(0xfff5db) * (0.9 + 0.1 * self.vigor);
        let ink = tint(0x20233b);
        let coral = tint(0xf15e36);
        let mantle = tint(0xaccbda);
        let mut tri = |a, b, c, color| mesh.tri(a, b, c, color, 0.);
        let tail = at(0., 0.07, -0.53);
        let chest = at(0., 0.06, 0.36);
        let top = at(0., 0.22, 0.);
        let belly = at(0., -0.14, 0.);
        let probe = self.beat_feed() * (1. - a) * (1. - self.alarm.smoothstep(0., 0.15));
        let elbow = at(
            0.,
            0.28 - 0.38 * probe - 0.14 * a,
            0.27 + 0.18 * (probe + a),
        );
        let head = at(0., 0.59 - probe - 0.42 * a, 0.46 + 0.25 * probe + 0.41 * a);
        let bill = head + scale * (f * (0.29 - 0.2 * probe) - up * (0.035 + 0.31 * probe));
        for sign in [-1., 1.] {
            let rib = at(sign * 0.18, 0.03, 0.);
            tri(chest, rib, top, pearl);
            tri(tail, top, rib, mantle);
            tri(tail, rib, belly, ink);
            tri(chest, belly, rib, pearl);
            let stroke = |phase: f32| phase.sin().max(-0.54 - room);
            let wrist = at(
                sign * (0.16 + a * 0.43),
                0.1 + 0.4 * a * stroke(self.beat),
                0.14,
            );
            let back = wrist - f * (0.42 * scale);
            let outer = stroke(self.beat - 0.67);
            let tip = wrist
                + scale
                    * (side * (sign * a * (0.63 - 0.16 * outer.abs())) + up * (a * 0.48 * outer)
                        - f * (0.63 - 0.45 * a));
            tri(chest, wrist, top, pearl);
            tri(top, wrist, back, pearl);
            tri(top, back, tail, mantle);
            tri(wrist, tip, back, ink);
            tri(back, tip, tip - f * (0.23 * scale), ink);
            if range < 145. {
                let swing = sign * self.gait.sin() * self.pace.cos().abs();
                let lift = (sign * self.gait.cos()).max(0.) * self.pace.cos().abs();
                let foot = at(
                    sign * 0.075,
                    (-HIP + lift * 0.13) * (1. - a),
                    -0.95 * a + 0.15 * swing * (1. - a),
                );
                let heel = pos.lerp(foot, 0.49) - f * (0.095 * scale);
                let w = (side + up * 0.4 + f * 0.8)
                    * (scale * 0.022 * (1. - range.smoothstep(105., 145.)));
                tri(rib, heel - w, heel + w, ink);
                tri(foot, heel - w, heel + w, coral);
                tri(
                    foot - w,
                    foot + w,
                    foot + f * (scale * (0.13 - 0.26 * a)),
                    ink,
                );
            }
        }
        let crown = head + up * (0.071 * scale);
        tri(
            crown,
            head + side * (0.068 * scale),
            head - side * (0.068 * scale),
            coral,
        );
        tri(
            crown,
            head + f * (0.085 * scale),
            head - f * (0.19 * scale),
            ink,
        );
        for axis in [side, up + f * (0.5 + probe)] {
            let w = axis * (0.065 * scale);
            tri(chest - w, chest + w, elbow, pearl);
            tri(chest, elbow - w, elbow + w, pearl);
            tri(elbow - w, elbow + w, head, pearl);
            tri(elbow, head - w, head + w, pearl);
            tri(head - w, head + w, head + f * (0.13 * scale), ink);
            tri(head - w * 0.52, head + w * 0.52, bill, coral);
        }
    }

    fn beat_feed(&self) -> f32 {
        (self.pace * 3. + self.vigor * TAU)
            .sin()
            .smoothstep(0.64, 1.)
    }
}

#[cfg(test)]
pub fn estuary() -> (Range, Colony) {
    (0..64)
        .find_map(|seed| {
            let land = Range::generated(seed);
            Colony::survey(land, Vec2::ZERO).map(|c| (land, c))
        })
        .expect("a shallow beach")
}

#[test]
fn low_pass_lifts_the_line_without_crossing_the_bed() {
    let (land, mut colony) = estuary();
    let [(bank, _), ..] = colony.observe();
    let mut eagle = Bird::new(land);
    eagle.walking = false;
    let dt = 1. / crate::flight::HZ as f32;
    let mut airborne = false;
    for tick in 0..(crate::flight::HZ * 7) {
        let time = tick as f32 * dt;
        eagle.pos = bank + Vec3::Y * 10. + Vec3::X * (17. * time - 12.);
        colony.step(land, eagle, time, dt, Day::default());
        for (p, v) in colony.observe() {
            assert!(p.y >= land.floor(p.xz()) + 0.3);
            airborne |= v.is_some() && p.y > 3.;
        }
    }
    assert!(airborne);
}
