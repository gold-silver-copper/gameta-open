//! Walking: `walk`'s walker, built as a person here is: a body of three balls carried a step's
//! height above the feet, and the feet kept on the ground found under them. Stairs are climbed
//! because the ground under the feet rises, walls stop the balls, and a slope too steep to stand
//! on is slid down.

use crate::solid::{Solid, WALKABLE};
use glam::{DVec2, Vec2, Vec3};

/// Steps a second.
pub const RATE: u32 = 120;
pub const DT: f32 = 1.0 / RATE as f32;

pub const EYE: f32 = 1.64;
const WALK: f32 = 3.6;

/// A person's build.
pub const BODY: walk::Body = walk::Body {
    radius: 0.32,
    height: 1.8,
    // The tallest step taken without jumping.
    step: 0.5,
    feet: 0.32 * 0.6,
    walk: WALK as f64,
    run: 7.0,
    gravity: 21.0,
    jump: 6.6,
    // Metres a second each second: on the ground, in the air.
    grip: 48.0,
    air: 11.0,
    // How fast the feet follow the ground up or down a stair, metres a second.
    follow: 9.0,
    steepest: WALKABLE as f64,
    slide: 2.0,
    braced: 0.0,
};

/// What the walker wants this step.
#[derive(Clone, Copy, Default, Debug)]
pub struct Wish {
    /// Sideways (right positive) and ahead, each -1..1.
    pub go: Vec2,
    pub run: bool,
    /// Jump was pressed since the last step.
    pub jump: bool,
}

/// The walker, and which way its head is tilted.
#[derive(Clone, Debug)]
pub struct Walker {
    pub on: walk::Walker,
    pub pitch: f32,
}

impl Walker {
    pub fn new(pos: Vec3, yaw: f32) -> Walker {
        Walker {
            on: walk::Walker::new(pos.as_dvec3(), f64::from(yaw)),
            pitch: 0.0,
        }
    }

    /// The feet.
    pub fn pos(&self) -> Vec3 {
        self.on.pos.as_vec3()
    }

    /// The feet when the last step began.
    pub fn before(&self) -> Vec3 {
        self.on.before.as_vec3()
    }

    /// Which way the walker faces: `view::Eye`'s yaw (0 along -z, turning right).
    pub fn yaw(&self) -> f32 {
        self.on.yaw as f32
    }

    pub fn grounded(&self) -> bool {
        self.on.grounded
    }

    /// Metres walked on the ground (the head's bob follows it).
    pub fn stride(&self) -> f32 {
        self.on.stride as f32
    }

    /// The eye at `at`, looking the way the walker looks.
    pub fn eye(&self, at: Vec3) -> view::Eye {
        view::Eye {
            pos: at,
            yaw: self.yaw(),
            pitch: self.pitch,
            roll: 0.0,
        }
    }

    /// Turns the head: right and up positive, radians (`view::Eye::turn`).
    pub fn look(&mut self, right: f32, up: f32) {
        let mut eye = self.eye(Vec3::ZERO);
        eye.turn(glam::Vec2::new(right, up));
        (self.on.yaw, self.pitch) = (f64::from(eye.yaw), eye.pitch);
    }

    pub fn step(&mut self, solid: &Solid, wish: &Wish) {
        let wish = walk::Wish {
            go: DVec2::new(f64::from(wish.go.x), f64::from(wish.go.y)),
            run: wish.run,
            jump: wish.jump,
            push: DVec2::ZERO,
        };
        self.on.step(&BODY, &mut &*solid, &wish, f64::from(DT));
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Walks `w` towards each point of `way` in turn. Err with where it
    /// stopped when a point isn't reached in the time walking there
    /// should take, three times over.
    pub fn follow(w: &mut Walker, solid: &Solid, way: &[Vec3], run: bool) -> Result<(), String> {
        for (i, &to) in way.iter().enumerate() {
            let far = (to - w.pos()).with_y(0.0).length() + (to.y - w.pos().y).abs();
            let limit = ((far / WALK * 3.0 + 3.0) * RATE as f32) as usize;
            let mut steps = 0;
            loop {
                let d = (to - w.pos()).with_y(0.0);
                if d.length() < 0.5 && (to.y - w.pos().y).abs() < 1.2 {
                    break;
                }
                if steps > limit {
                    return Err(format!(
                        "stopped at {:.2} on the way to point {i} at {to:.2}",
                        w.pos()
                    ));
                }
                w.on.yaw = f64::from(d.x.atan2(-d.z));
                w.step(
                    solid,
                    &Wish {
                        go: Vec2::Y,
                        run,
                        jump: false,
                    },
                );
                steps += 1;
            }
        }
        Ok(())
    }
}
