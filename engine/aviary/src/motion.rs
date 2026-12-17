//! Pose in wingspans. Flight owns the centre of mass; the rig moves around it.
use crate::flight::Bird;
use glam::{Quat, Vec3, vec3};

pub struct Pose {
    pub heave: f32,
    pub roll: f32,
    pub gaze: Quat,
    pub rudder: f32,
    pub fan: f32,
    pub elevator: f32,
    breeze: f32,
    trim: f32,
    clock: f32,
}

impl Pose {
    pub fn new(b: Bird, time: f32) -> Self {
        // A broad gust travels through the span. Shorter eddies turn the
        // shoulders unevenly. Sample in space too, so dives read faster.
        let clock = time * 2.1 + 0.047 * b.pos.x - 0.061 * b.pos.z;
        let open = 1. - b.fold;
        let breeze = open * (0.064 * clock.sin() + 0.039 * (clock * 1.73 + 1.4).sin());
        let trim = open * (0.055 * (clock * 0.79).sin() + 0.025 * (clock * 2.31).cos());
        let roll = trim * 0.52 - b.flex.y * 0.15;
        let heave = -0.019 * b.effort * (b.phase - 0.35).sin() - 0.083 * breeze;
        // Short glances separated by holds. A turn draws the gaze inward;
        // counter-roll the skull so the eyes stay near the horizon.
        let scan = (time * 1.36 + 1.7 * (time * 0.61).sin()).sin();
        let glance = 0.38 * (scan * 3.5).tanh() * (time * 0.81).sin().powi(2);
        let gaze = Quat::from_rotation_z(0.83 * b.bank - roll)
            * Quat::from_rotation_y(glance - 0.43 * b.bank)
            * Quat::from_rotation_x(-0.39 * b.pitch - 0.15 * scan * scan);
        Self {
            heave,
            roll,
            gaze,
            rudder: open * (0.035 * b.bank + 0.21 * b.flex.y + 0.23 * trim),
            fan: open * (0.013 * (clock * 0.69).sin() + 0.019 * b.bank.abs() + 0.04 * b.flex.x),
            elevator: open
                * (0.16 * breeze - 0.11 * b.flex.x + 0.019 * b.effort * (b.phase - 1.5).sin()),
            breeze,
            trim,
            clock,
        }
    }

    pub fn wing(&self, b: Bird, side: f32) -> Wing {
        // The outer wing trails the elbow and folds back on the recovery
        // stroke. Rotate two bones instead of stretching a flat wing up/down.
        let drive = b.effort;
        let recovery = b.phase.cos().max(0.) * drive;
        let bias = self.breeze + b.flex.x - side * (self.trim + b.flex.y);
        let shoulder = 0.16 + bias + drive * 0.81 * b.phase.sin();
        let wrist = -0.12 + 1.46 * bias + drive * (b.phase - 0.83).sin() - 0.47 * recovery;
        let sweep = 0.32 * recovery + 0.16 * b.brake + 0.21 * b.flex.x.abs();
        let bone = |angle: f32, yaw: f32| {
            vec3(
                side * angle.cos() * yaw.cos(),
                angle.sin(),
                angle.cos() * yaw.sin(),
            )
        };
        Wing {
            arm: bone(shoulder, sweep * 0.35),
            hand: bone(wrist, sweep),
            twist: 0.44 * drive * (b.phase - 0.52).cos() + bias + b.brake * 0.26,
            flutter: self.clock * 3.3 + side + b.phase * 0.7,
            amplitude: 0.007 + drive * 0.018 + b.flex.x.abs() * 0.04,
        }
    }
}

pub struct Wing {
    arm: Vec3,
    hand: Vec3,
    twist: f32,
    flutter: f32,
    amplitude: f32,
}
impl Wing {
    pub fn bend(&self, p: Vec3, trail: f32) -> Vec3 {
        let span = (p.x.abs() - 0.031).max(0.);
        let outer = (span - 0.20).max(0.);
        let joint = self.arm * span.min(0.20) + self.hand * outer;
        let tip = outer * 3.8;
        let ripple = self.amplitude * tip * (self.flutter - span * 13.).sin();
        let pitch = self.twist * (0.45 + tip);
        vec3(p.x.signum() * 0.031, p.y, p.z)
            + joint
            + vec3(0., ripple + trail * pitch.sin(), trail * (pitch.cos() - 1.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::range::Range;

    #[test]
    fn gliding_tips_move_without_stretching_the_bones() {
        let b = Bird::new(Range(0));
        let root = vec3(0.031, 0., 0.);
        let joints = |t| {
            let wing = Pose::new(b, t).wing(b, 1.);
            (
                wing.bend(root + Vec3::X * 0.20, 0.),
                wing.bend(root + Vec3::X * 0.45, 0.),
            )
        };
        let mut travel = 0_f32;
        for frame in 0..120 {
            let (elbow, tip) = joints(frame as f32 / 60.);
            assert!((elbow.distance(root) - 0.20).abs() < 0.001);
            // The outer feathers can flutter by a few millimetres.
            assert!((tip.distance(elbow) - 0.25).abs() < 0.01);
            travel = travel.max(tip.distance(joints(0.).1));
        }
        assert!((0.01..0.16).contains(&travel));
    }
}
