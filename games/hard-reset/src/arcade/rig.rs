//! The live rig also supplies the initial conditions for collapse. A rigid
//! chassis carries four two-link chains. Their sockets stay in chassis space;
//! free joints move in world space so a foot can catch on a different tread.

use super::{BOT_GRAVITY, DT};
use crate::api::{Block, Bot};
use crate::render::two_bone;
use crate::space::Space;
use glam::{Quat, Vec3, vec3 as v};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Joint {
    at: Vec3,
    vel: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Chain {
    pub socket: Vec3,
    mid: Joint,
    end: Joint,
    lengths: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Rig {
    pub center: Vec3,
    pub rot: Quat,
    pub chains: [Chain; 4],
    motion: Vec3,
    spin: Vec3,
    kind: usize,
}

impl Bot {
    /// One fixed step, including the release tick. Old saves without a rig
    /// start at the retained pose rather than guessing past prop transforms.
    pub(crate) fn collapse(&mut self, index: usize, time: f32, space: &Space) {
        let mut rig = self.rig.unwrap_or_else(|| {
            let mut initial =
                Rig::animated(self, index, time + index as f32 * 1.7 - self.down - DT);
            initial.release(self.phase);
            initial
        });
        rig.step(space, BOT_GRAVITY);
        self.rig = Some(rig);
    }

    pub(crate) fn valid_collapse(&self, index: usize) -> bool {
        if !(0.0..=9.01).contains(&self.down) || !(self.phase * 2.0).is_finite() {
            return false;
        }
        if self.hp > 0.0 {
            return self.rig.is_none() && self.down == 0.0;
        }
        let Some(rig) = &self.rig else { return true };
        // Socket layout and lengths are authored, not user-defined. Also
        // constrain world positions and speeds before any pose reaches the
        // solver or renderer. Allow for rounding in metre-space near map edges.
        let rest = Rig::animated(self, index, 0.0);
        let speed_ok = |v: Vec3| v.is_finite() && v.length_squared() <= 8.01 * 8.01;
        rig.kind == index % 3
            && rig.rot.is_finite()
            && rig.rot.is_normalized()
            && rig.center.is_finite()
            && rig.center.distance(self.feet) < 128.0
            && speed_ok(rig.motion)
            && speed_ok(rig.spin)
            && rig.chains.iter().zip(rest.chains).all(|(chain, template)| {
                let [a, b] = chain.lengths;
                let root = rig.pivot() + rig.rot * chain.socket;
                chain.socket == template.socket
                    && chain
                        .lengths
                        .iter()
                        .zip(template.lengths)
                        .all(|(x, y)| (*x - y).abs() < 1e-5)
                    && speed_ok(chain.mid.vel)
                    && speed_ok(chain.end.vel)
                    && (root.distance(chain.mid.at) - a).abs() < 0.005
                    && (chain.mid.at.distance(chain.end.at) - b).abs() < 0.005
            })
    }
}

impl Rig {
    pub fn animated(b: &Bot, index: usize, time: f32) -> Self {
        let kind = index % 3;
        let yaw = Quat::from_rotation_y(-b.yaw);
        let walk = (v(b.vel.x, 0.0, b.vel.z).length() / 2.5).min(1.0);
        let bob = (b.phase * 2.0).sin() * walk;
        let (height, tilt) = match kind {
            0 => (0.95 + 0.02 * bob, -0.1 * walk),
            1 => (1.3 + 0.07 * (time * 1.8).sin(), -0.25 * walk),
            _ => (0.78 + 0.015 * bob, 0.0),
        };
        let rot = yaw * Quat::from_rotation_x(tilt);
        let pivot = b.feet + Vec3::Y * height;
        let center = pivot + rot * Self::offset(kind);
        let leg = |hip: Vec3, foot: Vec3, pole: Vec3, scale: f32| {
            let target = b.feet + yaw * foot + Vec3::Y * 0.05 * scale;
            let lengths = [0.5 * scale, 0.48 * scale];
            let [a, b] = lengths;
            let (knee, ankle) = two_bone(pivot + rot * hip, target, a, b, yaw * pole);
            (hip, knee, ankle, lengths)
        };
        let chains = std::array::from_fn(|i| {
            let side = if i.is_multiple_of(2) { -1.0 } else { 1.0 };
            let phase = b.phase + if side > 0.0 { PI } else { 0.0 };
            let lift = phase.cos().max(0.0) * walk;
            let stride = phase.sin() * walk;
            let (socket, mid, end, lengths) = match kind {
                0 if i < 2 => leg(
                    v(side * 0.16, 0.0, 0.0),
                    v(side * 0.18, lift * 0.12, -stride * 0.3),
                    v(0.0, 0.2, 1.0),
                    1.0,
                ),
                0 => {
                    let root = v(side * 0.31, 0.56, 0.0);
                    let raise = if side > 0.0 { b.charge.max(0.2) } else { 0.0 };
                    let down = root + v(side * 0.04, -0.52, -stride * 0.22 - 0.04);
                    let out = root + v(-side * 0.06, -0.06, -0.54);
                    let (mid, end) = two_bone(
                        root,
                        down.lerp(out, raise),
                        0.3,
                        0.28,
                        v(side * 0.3, -0.4, 1.0),
                    );
                    (root, pivot + rot * mid, pivot + rot * end, [0.3, 0.28])
                }
                1 => {
                    // Twin feelers, aerial and suspended thruster.
                    let (root, tip) = match i {
                        2 => (v(0.0, 0.3, 0.02), v(0.0, 0.46, 0.05)),
                        3 => (Vec3::NEG_Y * 0.2, Vec3::NEG_Y * (0.42 + walk * 0.1)),
                        _ => {
                            let a = v(side * 0.16, -0.12, -0.18);
                            (a, a + Vec3::NEG_Z * (0.17 + b.charge * 0.03))
                        }
                    };
                    (
                        root,
                        pivot + rot * root.lerp(tip, 0.5),
                        pivot + rot * tip,
                        [root.distance(tip) * 0.5; 2],
                    )
                }
                _ => {
                    let z = if i < 2 { -1.0 } else { 1.0 };
                    let x = -side * z;
                    leg(
                        v(x * 0.3, -0.05, z * 0.36),
                        v(x * 0.5, lift * 0.1, z * 0.46 - stride * 0.22),
                        v(x, 0.9, z * 0.2),
                        0.9,
                    )
                }
            };
            Chain {
                socket,
                mid: Joint {
                    at: mid,
                    vel: b.vel,
                },
                end: Joint {
                    at: end,
                    vel: b.vel,
                },
                lengths,
            }
        });
        Self {
            center,
            rot,
            chains,
            motion: b.vel,
            spin: Vec3::ZERO,
            kind,
        }
    }

    fn offset(kind: usize) -> Vec3 {
        if kind == 0 {
            Vec3::Y * 0.39
        } else {
            Vec3::ZERO
        }
    }

    pub fn pivot(&self) -> Vec3 {
        self.center - self.rot * Self::offset(self.kind)
    }

    pub fn local(&self, c: Chain) -> (Vec3, Vec3) {
        let inv = self.rot.conjugate();
        let pivot = self.pivot();
        (inv * (c.mid.at - pivot), inv * (c.end.at - pivot))
    }
}

// Keep the closest solids, not the first ones returned by the spatial tree.
// One neighbourhood query covers the chassis and all four chains.
struct Nearby([(f32, Block); 12]);

impl Nearby {
    fn new(space: &Space, at: Vec3) -> Self {
        let mut near = Self([(f32::INFINITY, Block::default()); 12]);
        space.candidates(at - 1.65, at + 1.65, 0, |_, block| {
            let local = block.rot.conjugate() * (at - block.center);
            let distance = (local.abs() - block.half).max(Vec3::ZERO).length_squared();
            if !distance.is_finite() {
                return false;
            }
            let mut entry = (distance, block);
            for slot in &mut near.0 {
                if entry.0 < slot.0 {
                    std::mem::swap(slot, &mut entry);
                }
            }
            false
        });
        near
    }

    fn push(&self, at: Vec3, radius: f32) -> Vec3 {
        let mut p = at;
        for (distance, b) in &self.0 {
            if !distance.is_finite() {
                break;
            }
            let q = b.rot.conjugate() * (p - b.center);
            let gap = q.abs() - b.half;
            let depth = gap.max_element();
            if depth >= radius {
                continue;
            }
            let delta = q - q.clamp(-b.half, b.half);
            if depth > 0.0 {
                p += b.rot * delta.normalize_or_zero() * (radius - delta.length()).max(0.0);
            } else {
                // Even if a moving prop surrounds a joint, exit through
                // the nearest face instead of normalizing a zero vector.
                let axis = if gap.x >= gap.y && gap.x >= gap.z {
                    Vec3::X
                } else if gap.y >= gap.z {
                    Vec3::Y
                } else {
                    Vec3::Z
                };
                p += b.rot * axis * (radius - depth).copysign(q.dot(axis));
            }
        }
        (p - at).clamp_length_max(0.18)
    }
}

impl Rig {
    fn release(&mut self, phase: f32) {
        let forward = self.rot * Vec3::NEG_Z;
        self.motion = self.motion.clamp_length_max(6.0);
        let travel = self.motion.normalize_or(forward);
        self.spin = Vec3::Y.cross(travel) * 1.85 + forward * (phase.cos() * 1.5);
        for chain in &mut self.chains {
            chain.mid.vel = self.motion + self.spin.cross(chain.mid.at - self.center);
            chain.end.vel = self.motion * 0.55;
        }
    }

    // Approximate the painted shells with small sets of contact spheres.
    // A correction away from the centre of mass also rotates the chassis.
    fn hull(&mut self, nearby: &Nearby) -> bool {
        let mut hit = false;
        let mut sample = |offset: Vec3, radius: f32| {
            let r = self.rot * offset;
            let delta = nearby.push(self.center + r, radius);
            if delta.length_squared() > 1e-10 {
                hit = true;
                let shift =
                    delta / (1.0 + 7.0 * r.cross(delta.normalize_or_zero()).length_squared());
                self.center += shift;
                self.rot = (Quat::from_scaled_axis(r.cross(shift) * 7.0) * self.rot).normalize();
            }
        };
        match self.kind {
            0 => {
                sample(Vec3::NEG_Y * 0.39, 0.14);
                sample(Vec3::Y * 0.4, 0.14);
                sample(Vec3::ZERO, 0.21);
                for side in [-0.28, 0.28] {
                    sample(v(side, 0.15, 0.0), 0.11);
                }
            }
            1 => {
                sample(Vec3::ZERO, 0.275);
                for axis in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                    sample(axis * 0.405, 0.07);
                }
            }
            _ => {
                sample(v(0.0, 0.22, -0.1), 0.19);
                for x in [-0.22, 0.22] {
                    for z in [-0.31, 0.31] {
                        sample(v(x, -0.04, z), 0.185);
                    }
                }
            }
        }
        hit
    }

    fn step(&mut self, space: &Space, gravity: f32) {
        let old = *self;
        let nearby = Nearby::new(space, self.center);
        let acceleration = Vec3::NEG_Y * (gravity * DT);
        self.center += (self.motion + acceleration) * DT;
        self.rot = (Quat::from_scaled_axis(self.spin * DT) * self.rot).normalize();
        let mut contact = self.hull(&nearby);
        contact |= self.hull(&nearby);
        self.motion = velocity(self.center - old.center, contact);
        let turn = self.rot * old.rot.conjugate();
        self.spin = (v(turn.x, turn.y, turn.z) * (2.0 / DT)).clamp_length_max(8.0)
            * if contact { 0.78 } else { 0.994 };
        let pivot = self.pivot();
        for c in &mut self.chains {
            let root = pivot + self.rot * c.socket;
            let [a, b] = c.lengths;
            let before = *c;
            let mut mid = c.mid.at + (c.mid.vel + acceleration) * DT;
            let mut end = c.end.at + (c.end.vel + acceleration) * DT;
            let size = if self.kind == 1 { 0.026 } else { 0.061 };
            let mut touch = false;
            // Alternate contact and fixed-length constraints. The minimum
            // socket-tip separation prevents folding a hinge through itself.
            for _ in 0..4 {
                let joint = nearby.push(mid, size);
                let tip = nearby.push(end, size * 1.25);
                touch |= joint.length_squared() + tip.length_squared() > 1e-10;
                mid += joint;
                end += tip;
                let reach = end - root;
                let min = (a + b) * 0.26;
                if reach.length_squared() < min * min {
                    end = root + reach.normalize_or(Vec3::NEG_Y) * min;
                }
                let delta = end - mid;
                let correction = (delta - delta.normalize_or(Vec3::NEG_Y) * b) * 0.5;
                mid += correction;
                end -= correction;
                mid = root + (mid - root).normalize_or(Vec3::NEG_Y) * a;
            }
            end = mid + (end - mid).normalize_or(Vec3::NEG_Y) * b;
            c.mid = Joint {
                at: mid,
                vel: velocity(mid - before.mid.at, touch),
            };
            c.end = Joint {
                at: end,
                vel: velocity(end - before.end.at, touch),
            };
        }
    }
}

fn velocity(delta: Vec3, contact: bool) -> Vec3 {
    (delta / DT).clamp_length_max(8.0) * if contact { 0.76 } else { 0.995 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Room;

    fn solid(center: Vec3, half: Vec3) -> Block {
        Block {
            center,
            half,
            solid: true,
            ..Block::default()
        }
    }

    #[test]
    fn all_rigs_preserve_links_and_land_on_raised_support() {
        let floor = solid(Vec3::Y * 0.1, v(10.0, 0.1, 10.0));
        let space = Space::new(&Room {
            blocks: vec![floor],
            ..Room::default()
        });
        for i in 0..3 {
            let b = Bot {
                feet: Vec3::Y * 0.3,
                vel: Vec3::X * 1.2,
                ..Bot::default()
            };
            let mut rig = Rig::animated(&b, i, 0.0);
            let start = rig.center;
            rig.release(b.phase);
            for _ in 0..160 {
                rig.step(&space, 16.0);
                assert!(rig.rot.is_normalized() && rig.center.y > 0.2);
                for c in rig.chains {
                    let (mid, end) = rig.local(c);
                    let [a, b] = c.lengths;
                    assert!((mid.distance(c.socket) - a).abs() < 0.001);
                    assert!((end.distance(mid) - b).abs() < 0.001);
                }
            }
            assert!(rig.center.y < start.y - 0.2);
            assert!(rig.center.x > start.x);
        }
    }

    #[test]
    fn nearest_face_push_follows_slope_even_in_a_busy_room() {
        let rot = Quat::from_rotation_z(0.4);
        let n = rot * Vec3::Y;
        let mut blocks = vec![solid(Vec3::Y, Vec3::splat(0.1)); 20];
        blocks.push(Block {
            rot,
            ..solid(-n * 0.1, v(2.0, 0.1, 2.0))
        });
        let space = Space::new(&Room {
            blocks,
            ..Room::default()
        });
        let near = Nearby::new(&space, Vec3::ZERO);
        assert!(near.push(n * 0.04, 0.1).dot(n) > 0.05);
        assert!(near.push(n * 0.12, 0.1).length() < 0.001);
    }

    #[test]
    fn replay_from_release_is_repeatable_and_gravity_matters() {
        let space = Space::new(&Room::default());
        let simulate = |gravity| {
            let mut rig = Rig::animated(&Bot::default(), 0, 0.0);
            rig.release(0.0);
            for _ in 0..20 {
                rig.step(&space, gravity);
            }
            (rig.center, rig.rot, rig.chains.map(|c| rig.local(c)))
        };
        assert_eq!(simulate(16.0), simulate(16.0));
        assert!(simulate(16.0).0.y < simulate(4.0).0.y);
    }

    #[test]
    fn lift_after_two_seconds_survives_rewind_and_save_without_rendering() {
        use crate::api::{Kind, Prop};
        use crate::settings::Cmd;
        let mut sim = crate::tests::arena();
        let pos = v(0.0, 1.0, -6.0);
        sim.w.props.push(Prop {
            id: 1,
            pos,
            kind: Kind::Lift(Vec3::Y),
            parts: vec![solid(Vec3::ZERO, v(3.0, 0.1, 3.0))],
            ..Prop::default()
        });
        sim.space.sync(&sim.w.props);
        sim.w.bots.push(Bot {
            feet: pos + Vec3::Y * 0.11,
            ..Bot::default()
        });
        for _ in 0..225 {
            sim.tick(Cmd::default());
        }
        sim.w.props.first_mut().unwrap().active = true;
        let bot = *sim.w.bots.first().unwrap();
        let before = bot.rig.unwrap();
        let saved = ron::ser::to_string(&bot).unwrap();
        let loaded: Bot = ron::from_str(&saved).unwrap();
        assert!(loaded.valid_collapse(0));
        assert_eq!(loaded.rig, Some(before));
        let advance = |sim: &mut crate::sim::Sim| {
            for _ in 0..24 {
                sim.tick(Cmd::default());
            }
            sim.w.bots.first().unwrap().rig.unwrap()
        };
        let after = advance(&mut sim);
        assert!(after.center.y > before.center.y + 0.2);
        sim.tick(Cmd {
            rewind: true,
            ..Cmd::default()
        });
        assert_eq!(sim.w.bots.first().unwrap().rig, Some(before));
        *sim.w.bots.first_mut().unwrap() = loaded;
        assert_eq!(after, advance(&mut sim));
    }

    #[test]
    fn invalid_saved_pose_is_rejected_before_simulation() {
        let mut bot = Bot::default();
        assert!(bot.valid_collapse(0));
        bot.collapse(0, DT, &Space::new(&Room::default()));
        assert!(bot.valid_collapse(0));
        assert!(!bot.valid_collapse(1));
        let good = bot.rig.unwrap();
        bot.rig.as_mut().unwrap().spin.y = f32::NAN;
        assert!(!bot.valid_collapse(0));
        let mut bad = good;
        bad.chains.first_mut().unwrap().mid.at.x += 10.0;
        bot.rig = Some(bad);
        assert!(!bot.valid_collapse(0));
        bot.rig = Some(good);
        bot.hp = 1.0;
        assert!(!bot.valid_collapse(0));
    }
}
