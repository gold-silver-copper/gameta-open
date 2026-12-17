use super::super::smooth;
use super::{Body, Quat, Vec3, grip::Grip, stature};
use crate::api::View;
use crate::space::Space;
use std::f32::consts::PI;

#[derive(Clone, Copy, Default)]
struct Plant {
    lock: Option<Vec3>,
    yaw: f32,
    swing_from: Option<Vec3>,
    offset: Vec3,
    lift: f32,
}

/// Rendering only. Ground velocity has already been zeroed by Surf at
/// touchdown, so retain the last airborne sample, not the current one.
#[derive(Clone, Copy, Default)]
struct Landing {
    descending: Option<f32>,
    air: f32,
    strength: f32,
    age: f32,
}

impl Landing {
    fn step(&mut self, b: &Body, dt: f32, recorded: bool) {
        let speed = (-b.vel.y).max(0.0);
        // Extend the legs before touchdown instead of holding the jump tuck
        // through the absorption phase. The equipment follows more slowly.
        let tuck = 1.0 - 0.92 * smooth(0.8, 6.0, speed);
        let target = if b.ground { 0.0 } else { tuck };
        let rate = if b.ground {
            55.0
        } else if speed > 0.0 {
            22.0
        } else {
            9.0
        };
        self.air += (target - self.air) * (1.0 - (-rate * dt).exp());
        self.age += dt;
        if !b.ground {
            self.descending = Some(speed);
        } else if let Some(fall) = self.descending.take() {
            // A recorded interval starts at the known touchdown sample.
            // Only live play estimates when contact occurred between draws.
            self.strength = ((fall - 0.9) / 9.5).clamp(0.0, 1.0);
            self.age = if recorded { dt } else { dt.min(0.035) };
        }
    }

    fn compression(self, peak: f32) -> f32 {
        let end = peak + 0.15 + 0.14 * self.strength;
        self.strength * smooth(0.0, peak, self.age) * (1.0 - smooth(peak, end, self.age))
    }
}

#[derive(Clone, Copy, Default)]
pub struct Gait {
    pub prone: f32,
    pub ski: f32,
    pub slide: f32,
    pub bank: f32,
    pub climb: f32,
    pub reach: f32,
    pub target: Vec3,
    pub walk: f32,
    pub phase: f32,
    plants: [Plant; 2],
    last: Option<Vec3>,
    heading: Vec3,
    strafe: f32,
    landing: Landing,
    pub(super) grip: Option<Grip>,
}

fn horizontal(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

impl Gait {
    pub fn air(&self) -> f32 {
        self.landing.air
    }

    pub(super) fn absorb(&self, peak: f32) -> f32 {
        self.landing.compression(peak) * (1.0 - self.prone) * (1.0 - self.climb)
    }

    fn discontinuity(&self, b: &Body, dt: f32) -> bool {
        !(0.0..=0.25).contains(&dt) || self.last.is_none_or(|p| p.distance(b.feet) > 2.0)
    }

    fn contacts(&mut self, b: &Body, view: &View<'_>, dt: f32, recorded: bool) {
        if self.discontinuity(b, dt) {
            self.landing = Landing::default();
            self.grip = None;
            if !b.ground {
                self.landing.air = 1.0;
            }
        }
        // Holding jump can put the only grounded tick between two draws.
        // Require both a velocity reversal and a nearby standable surface;
        // a wall kick in open air is not a footfall.
        let mut sample = *b;
        if !b.ground
            && self.climb == 0.0
            && b.vel.y > 1.0
            && self.landing.descending.is_some_and(|fall| fall > 1.0)
        {
            let floor = view
                .terrain
                .ray(b.feet + Vec3::Y * 0.035, Vec3::NEG_Y * 0.22);
            sample.ground =
                floor.blocked && !floor.inside && floor.normal.y >= surf::body::STANDABLE;
        }
        self.landing.step(&sample, dt.clamp(0.0, 0.1), recorded);
        // Traversal publishes the planned lip through Body.hand. Keep
        // the contact frame fixed as the body moves up and over it.
        if self.climb <= 0.0 {
            self.grip = None;
        } else if let Some(lip) = b.hand
            && self.grip.is_none_or(|g| g.lip.distance(lip) > 0.01)
        {
            self.grip = Grip::find(view.terrain, b, lip, stature(&view.avatar));
        }
    }

    /// Always reconstruct from the tape, even on uninterrupted playback.
    /// Sixteen 20 Hz samples cover the longest recovery (395 ms), plus
    /// the preceding downstroke and enough lead-in for the airborne blend.
    pub fn follow(b: &Body, view: &View<'_>) -> Self {
        let samples = view.route_samples;
        let previous = samples.iter().rev().nth(1).map(|frame| frame.vel);
        let mut replay = Self::replay(b, stature(&view.avatar), previous);
        let climb = replay.climb;
        let start = samples.len().saturating_sub(16);
        for (i, sample) in samples.iter().enumerate().skip(start) {
            // Samples start at tick 1. Limit the last interval to the
            // fractional playhead, including a final segment shorter than
            // five ticks. An appended finish pose has zero elapsed time.
            let ticks = (view.route_ticks - (1.0 + 5.0 * i as f32)).clamp(0.0, 5.0);
            let [_, _, weight] = sample.gait;
            replay.climb = weight;
            replay.contacts(sample, view, ticks * crate::sim::DT, true);
            replay.last = Some(sample.feet);
        }
        replay.climb = climb;
        if replay.grip.is_some() {
            replay.reach = 0.0;
        }
        replay
    }

    pub fn update(&mut self, view: &View<'_>, dt: f32) {
        let b = &view.body;
        let h = stature(&view.avatar);
        let distance = self.last.map_or(0.0, |p| horizontal(p - b.feet).length());
        if self.discontinuity(b, dt) || distance > h * 0.55 {
            *self = Self::default();
        }
        let fresh = self.last.is_none();
        let dt = dt.clamp(0.0, 0.1);
        let ease = if fresh { 1.0 } else { 1.0 - (-dt * 18.0).exp() };
        self.prone = view.prone.clamp(0.0, 1.0);
        self.climb = view.traversing.clamp(0.0, 1.0);
        self.contacts(b, view, dt, false);
        let upright = (1.0 - self.prone) * (1.0 - self.climb);
        let ski = if view.skis { upright } else { 0.0 };
        self.ski += (ski - self.ski) * ease;
        let v = horizontal(b.vel);
        let speed = v.length();
        let skate = if b.ground && view.ducking && !view.skis {
            ((speed - 3.0) / 2.0).clamp(0.0, 1.0) * upright
        } else {
            0.0
        };
        self.slide += (skate - self.slide) * ease;
        let hand = b.hand.filter(|_| self.grip.is_none());
        let reach = if hand.is_some() { 1.0 } else { 0.0 };
        self.reach += (reach - self.reach) * ease;
        if let Some(to) = hand {
            let old = self.target;
            self.target = if self.reach <= ease {
                to
            } else {
                old.lerp(to, ease)
            };
        }
        let rot = Quat::from_rotation_y(-b.yaw);
        let forward = rot * Vec3::NEG_Z;
        let dir = v.normalize_or(forward);
        let turn = self.heading.cross(dir).y / dt.max(0.01);
        if dt > 0.0 || fresh {
            self.bank += ((-turn * speed * 0.06).clamp(-1.0, 1.0) - self.bank) * ease;
            self.heading = dir;
        }
        let drive = if b.ground {
            (speed / 1.5).min(1.0)
        } else {
            0.0
        };
        self.walk += (drive * (1.0 - self.ski) * (1.0 - self.slide) - self.walk) * ease;
        // Integrate interpolated displacement, not render time or camera yaw.
        // One half-cycle covers one step; the stance foot stays in world space.
        self.strafe += (dir.dot(rot * Vec3::X).abs() - self.strafe) * ease;
        let stride = 0.26 + 0.11 * (speed / 7.0).min(1.0);
        let step = h * (stride + (0.153 - stride) * self.strafe);
        if !fresh && b.ground {
            self.phase = (self.phase + distance * PI / step) % (2.0 * PI);
        }
        let width = h * (0.046 + 0.008 * view.avatar.build.clamp(0.0, 1.0));
        let spread = self.spread(h, width);
        for (plant, side) in self.plants.iter_mut().zip([-1.0, 1.0]) {
            let t = (self.phase / PI + if side > 0.0 { 1.0 } else { 0.0 }) % 2.0;
            let lead = dir * (step * 0.5);
            let walking =
                b.ground && self.walk > 0.1 && upright > 0.8 && self.ski.max(self.slide) < 0.05;
            if t < 1.0 && walking {
                // Capture the whole footprint once, including stance width,
                // heading and the short lead at touchdown. Updating yaw or
                // changing speed must not rotate this point about the body.
                if plant.lock.is_none() {
                    let lateral = rot * Vec3::X * (side * spread);
                    plant.lock = Some(b.feet + lateral + lead * ((1.0 - t * 2.0) * self.walk));
                    plant.yaw = b.yaw;
                }
                plant.lift = 0.0;
                plant.swing_from = None;
            } else {
                if let Some(lock) = plant.lock.take() {
                    plant.swing_from = Some(lock);
                }
                if !walking {
                    plant.swing_from = None;
                }
                let end = (t - 1.0).max(0.0);
                plant.offset = lead * (end * 2.0 - 1.0 - (end * PI * 2.0).sin() / PI);
                plant.lift = (end * PI).sin() * h * (0.045 + 0.036 * (speed / 6.0).min(1.0));
            }
        }
        self.last = Some(b.feet);
    }

    pub fn replay(body: &Body, h: f32, previous: Option<Vec3>) -> Self {
        let [ski, slide, climb] = body.gait.map(|weight| weight.clamp(0.0, 1.0));
        let velocity = horizontal(body.vel);
        let dir = velocity.normalize_or_zero();
        let turn = horizontal(previous.unwrap_or(body.vel))
            .normalize_or_zero()
            .cross(dir)
            .y;
        let mut gait = Self {
            ski,
            slide,
            climb,
            bank: (-turn * velocity.length() * 0.06 / 0.05).clamp(-1.0, 1.0),
            reach: if body.hand.is_some() { 1.0 } else { 0.0 },
            target: body.hand.unwrap_or_default(),
            phase: body.stride,
            walk: (velocity.length() / 3.0).min(1.0) * (1.0 - ski) * (1.0 - slide) * (1.0 - climb),
            prone: ((0.73 - body.height / h) / 0.37).clamp(0.0, 1.0),
            ..Self::default()
        };
        for (p, side) in gait.plants.iter_mut().zip([-1.0, 1.0]) {
            p.offset =
                horizontal(body.vel).normalize_or_zero() * side * h * 0.15 * body.stride.sin();
            p.lift = (side * body.stride.cos()).max(0.0) * h * 0.07;
        }
        gait
    }

    fn spread(&self, h: f32, width: f32) -> f32 {
        width * (1.28 + 0.45 * self.ski + 0.85 * self.prone) + self.strafe * self.walk * h * 0.066
    }

    pub fn foot(&self, body: &Body, h: f32, side: f32, width: f32) -> (Vec3, f32, Quat) {
        let [left, right] = self.plants;
        let plant = if side < 0.0 { left } else { right };
        let rot = Quat::from_rotation_y(-body.yaw);
        let lateral = rot * Vec3::X;
        let forward = rot * Vec3::NEG_Z;
        let mut offset = plant.offset * self.walk * (1.0 - self.prone);
        // Keep a crossover step on its own side of the other boot.
        let across = offset.dot(lateral);
        let spread = self.spread(h, width);
        let room = spread - h * 0.037;
        offset += lateral * (across.clamp(-room, room) - across);
        let slide = horizontal(body.vel).normalize_or(forward) * h * (0.32 + side * 0.06);
        let crawl = forward * h * (-0.826 + side * self.phase.sin() * self.walk * 0.04);
        let base = body.feet + lateral * (side * spread);
        let stride = offset + slide * self.slide + crawl * self.prone;
        let target = base + stride;
        let lift = plant.lift * self.walk * (1.0 - self.prone);
        let phase = (self.phase / PI + if side > 0.0 { 1.0 } else { 0.0 }) % 2.0;
        let transfer = super::super::smooth(1.0, 1.65, phase);
        if let Some(lock) = plant.lock.or(plant.swing_from) {
            let pinned = body.feet + horizontal(lock - body.feet);
            return (
                pinned.lerp(target, transfer),
                lift,
                Quat::from_rotation_y(-plant.yaw).slerp(rot, transfer),
            );
        }
        (target, lift, rot)
    }
}

/// Probe within a step of the hull. Starting inside an overhang, a wall or
/// an unsupported foot over a drop must not pull the leg across the room.
pub fn contact(space: Option<&Space>, sole: Vec3) -> (Vec3, Vec3) {
    if let Some(space) = space {
        let hit = space.ray(sole + Vec3::Y * 0.34, Vec3::NEG_Y * 0.74);
        if hit.blocked && !hit.inside && hit.normal.y > 0.55 {
            return (hit.end, hit.normal.normalize_or(Vec3::Y));
        }
    }
    (sole, Vec3::Y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Avatar, Block, Room};

    #[test]
    fn landing_is_speed_sensitive_bounded_and_recovers_on_the_game_clock() {
        let ground = Body {
            ground: true,
            ..Body::default()
        };
        let land = |speed: f32| {
            let mut motion = Landing::default();
            let falling = Body {
                vel: Vec3::NEG_Y * speed,
                ..Body::default()
            };
            motion.step(&falling, 0.04, false);
            motion.step(&ground, 0.01, false);
            motion.step(&ground, 0.065, false);
            motion
        };
        let hop = land(3.0);
        let mut drop = land(11.0);
        for peak in [0.075, 0.105] {
            let soft = hop.compression(peak);
            let hard = drop.compression(peak);
            assert!(soft > 0.0 && hard > soft && hard <= 1.0);
            drop.step(&ground, 0.0, false);
            assert_eq!(hard, drop.compression(peak));
        }
        for _ in 0..5 {
            drop.step(&ground, 0.1, false);
        }
        assert!(drop.compression(0.105) < 0.001);
    }

    #[test]
    fn replay_preserves_recorded_actions_and_banks_on_a_turn() {
        let body = Body {
            vel: Vec3::X * 6.0,
            height: 1.8,
            ground: true,
            gait: [1.0, 0.0, 0.0],
            ..Body::default()
        };
        let ski = Gait::replay(&body, 1.8, Some(Vec3::NEG_Z));
        assert!(ski.ski > 0.99 && ski.walk < 0.01 && ski.bank.abs() > 0.0);
        let action = Body {
            gait: [0.0, 0.3, 0.7],
            ..body
        };
        let ghost = Gait::replay(&action, 1.8, None);
        assert!(ghost.climb > ghost.slide && ghost.slide > ghost.ski);
    }

    #[test]
    fn support_resolves_separate_treads_and_inclines() {
        let block = Block {
            center: Vec3::new(-0.21, -0.1, 0.0),
            half: Vec3::new(0.21, 0.1, 0.4),
            solid: true,
            ..Block::default()
        };
        let angle = Quat::from_rotation_x(0.31);
        let space = Space::new(&Room {
            blocks: vec![
                block,
                Block {
                    center: Vec3::new(0.21, 0.07, 0.0),
                    rot: angle,
                    ..block
                },
            ],
            ..Room::default()
        });
        let (low, up) = contact(Some(&space), Vec3::NEG_X * 0.12);
        let (high, tilted) = contact(Some(&space), Vec3::X * 0.12);
        assert!(high.y - low.y > 0.15);
        assert!(up.dot(Vec3::Y) > 0.999);
        assert!(tilted.dot(angle * Vec3::Y) > 0.999);
    }

    fn view(space: &Space) -> View<'_> {
        View {
            review: false,
            route_samples: &[],
            route_ticks: 0.0,
            terrain: space,
            prone: 0.0,
            ducking: false,
            skis: false,
            traversing: 0.0,
            props: &[],
            lights: &[],
            eye: Vec3::Y * 1.68,
            yaw: 0.0,
            pitch: 0.0,
            fov: 1.0,
            body: Body {
                height: 1.8,
                vel: Vec3::X * 2.0,
                ground: true,
                hand: Some(Vec3::NEG_Z * 12.0),
                ..Body::default()
            },
            avatar: Avatar {
                height: 1.8,
                ..Avatar::default()
            },
            gear: Default::default(),
            bots: &[],
            effects: &[],
            ghost: None,
            time: 0.0,
            daylight: 1.0,
            rain: 0.0,
            snow: 0.0,
            preview: None,
        }
    }

    #[test]
    fn seeking_back_into_recovery_restores_knees_and_equipment() {
        use crate::sim::{DT, Route};
        let space = Space::new(&Room::default());
        let falling = Body {
            height: 1.8,
            vel: Vec3::NEG_Y * 11.0,
            ..Body::default()
        };
        let landed = Body {
            ground: true,
            vel: Vec3::ZERO,
            ..falling
        };
        // First grounded sample on tick 101; shortened final interval 151..154.
        let mut route = Route {
            ghost: vec![falling; 20],
            best: 154,
            exact_finish: true,
            ..Route::default()
        };
        route.ghost.resize(32, landed);
        let at = |ticks| {
            let mut v = view(&space);
            v.review = true;
            v.route_ticks = ticks;
            v.route_samples = route.ghost.get(..=route.frame(ticks) as usize).unwrap();
            Gait::follow(&route.pose(ticks).unwrap(), &v)
        };
        let impact = at(108.5);
        assert!((impact.landing.age - 7.5 * DT).abs() < 1e-5);
        assert!(at(154.0).absorb(0.105) < 0.001);
        let scrubbed = at(108.5);
        for peak in [0.075, 0.105] {
            assert!(impact.absorb(peak) > 0.0);
            assert_eq!(impact.absorb(peak), scrubbed.absorb(peak));
        }
        assert_eq!(impact.air(), scrubbed.air());
        assert!(at(100.5).absorb(0.075) < 0.001);
    }

    #[test]
    fn planted_boot_holds_world_position_during_strafe_and_reach_releases() {
        let space = Space::new(&Room::default());
        let mut v = view(&space);
        let mut gait = Gait::default();
        gait.update(&v, 0.01);
        let (start, _, heading) = gait.foot(&v.body, 1.8, -1.0, 0.09);
        v.body.hand = None;
        v.body.feet.x += 0.08;
        v.body.yaw += 0.37;
        gait.update(&v, 0.04);
        let (end, lift, turned) = gait.foot(&v.body, 1.8, -1.0, 0.09);
        assert!(heading.dot(turned).abs() > 0.999);
        assert!(start.distance(end) < 0.001 && lift < 0.001);
        assert!(gait.reach > 0.0 && gait.reach < 1.0);
    }
}
