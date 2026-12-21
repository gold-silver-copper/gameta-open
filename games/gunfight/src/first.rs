//! Gameta's view convention is Y up, looking down -Z. Gunfight is Z up,
//! looking north (+Y). Keep the conversion here for both movement and aim.
use glam::{Vec2, Vec3};
use gunfight_draw::FirstPerson;
use gunfight_sim::{World, sight};

#[derive(Clone, Copy, Default)]
pub struct Eyes {
    look: view::Eye,
    focus: f32,
}

impl Eyes {
    pub fn new(world: &World) -> Self {
        let facing = world.me().map_or(0.0, |p| p.facing);
        Self {
            look: view::Eye {
                yaw: std::f32::consts::FRAC_PI_2 - facing,
                pitch: -0.08,
                ..Default::default()
            },
            focus: 0.0,
        }
    }

    pub fn turn(&mut self, input: &window::Input, dt: f32) {
        let raised = input.held(window::Button::Mouse(window::MouseButton::Right));
        let goal = if raised { 1.0 } else { 0.0 };
        self.focus += (goal - self.focus) * (1.0 - (-16.0 * dt).exp());
        self.look
            .turn(view::Look::default().turn(input) * (1.0 - 0.42 * self.focus));
    }

    pub fn walk(self, local: Vec2) -> Vec2 {
        local.rotate(Vec2::from_angle(-self.look.yaw))
    }

    pub fn camera(self, world: &World) -> Option<FirstPerson> {
        let eye = sight::looker(world, world.player?)?.eye;
        let f = self.look.forward();
        Some(FirstPerson {
            eye,
            forward: Vec3::new(f.x, -f.z, f.y),
            vertical_fov: (72.0 - 26.0 * self.focus).to_radians(),
        })
    }

    // Converge the gun on the first surface, not a point above the cursor.
    // The simulation still owns the muzzle, obstruction, sway and recoil.
    pub fn aim(self, world: &World) -> Option<Vec3> {
        let camera = self.camera(world)?;
        let from = camera.eye;
        let dir = camera.forward;
        let skip = sight::matter(world, world.player?);
        let far = FirstPerson::RANGE_M.min(from.z / (-dir.z).max(0.0001));
        let hit = world
            .physics
            .ray_stops(from, dir, far, sight::but(&skip), |_| true);
        let distance = hit.map_or(far, |h| h.t_in);
        // Gunfight treats a close cursor as a request to lower the weapon.
        // Extend along the sight line, keeping that gesture out of mouse look.
        Some(from + dir * distance.max(2.5 / dir.truncate().length().max(0.01)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ground_axes_follow_yaw_and_ignore_pitch() {
        let mut eyes = Eyes::default();
        for _ in 0..8 {
            let f = eyes.look.forward();
            let ahead = eyes.walk(Vec2::Y);
            let right = eyes.walk(Vec2::X);
            assert!(ahead.distance(Vec2::new(f.x, -f.z).normalize()) < 1e-5);
            assert!((right.perp_dot(ahead) - 1.0).abs() < 1e-5);
            eyes.look.turn(Vec2::new(0.8, 0.3));
        }
    }
}
