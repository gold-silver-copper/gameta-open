//! Four contact patches and a rigid planar chassis. Local x is forward,
//! y is right, so positive torque means clockwise yaw. All quantities SI.
use super::power::WHEEL_MASS;
use super::*;

const MASS: f32 = 1650.;
const INERTIA: f32 = 2300.;
const CG: f32 = 0.72;
const ARMS: [Vec2; 4] = [
    Vec2::new(WHEELBASE * 0.5, -TRACK * 0.5),
    Vec2::new(WHEELBASE * 0.5, TRACK * 0.5),
    Vec2::new(-WHEELBASE * 0.5, -TRACK * 0.5),
    Vec2::new(-WHEELBASE * 0.5, TRACK * 0.5),
];

// Longitudinal and lateral acceleration move the centre of pressure;
// diagonal spring compression shares the remaining load on rough ground.
fn loads(weight: f32, reaction: Vec2, twist: f32) -> [f32; 4] {
    let raw = ARMS.map(|arm| {
        let transfer = CG * (reaction.x / arm.x + reaction.y / arm.y);
        let diagonal = 23_000. * twist * (arm.x * arm.y).signum();
        (0.25 * (weight - transfer) - diagonal).max(0.)
    });
    let scale = weight / raw.iter().sum::<f32>();
    raw.map(|load| load * scale)
}

// Wheel-local combined slip. Finite creep stiffness through zero speed;
// the longitudinal stiffness sees half a step of rim inertia to avoid a
// high-frequency wheel hop at low speed. A locked patch slides isotropically.
fn tyre(slip: Vec2, speed: f32, load: f32, mu: f32, locked: bool, dt: f32) -> Vec2 {
    let pull = if locked {
        -slip * (load * 8.)
    } else {
        let longitudinal = 13. * load / speed.max(2.);
        let lateral = 10. * load / speed.max(1.5);
        -slip
            * Vec2::new(
                longitudinal / (1. + 0.5 * longitudinal * dt / WHEEL_MASS),
                lateral,
            )
    };
    // In gross sliding the tread skates against the slip direction, not
    // the carcass stiffness axes. In particular, as the brakes come off,
    // a barely rolling wheel can't immediately generate full side force.
    let slide = (slip.length() - 0.6).max(0.);
    let grip = mu * load * (0.82 + 0.18 / (1. + slide * 0.6));
    let kinetic = (slide / (0.3 * speed).max(1.)).min(1.);
    pull.lerp(-slip.normalize_or_zero() * pull.length(), kinetic)
        .clamp_length_max(grip)
}

impl Rover {
    pub(super) fn forces(&mut self, input: Intent, brake: bool, dt: f32) {
        let speed = self.velocity.length();
        let drive = if brake { 0. } else { input.forward };
        self.engine.select(drive, self.along(), dt);
        // W/S through a reversal first applies the brakes, not reverse
        // torque through a gearbox still spinning in the other direction.
        let hold = brake || drive * f32::from(self.gear()) < 0. || (speed < 0.08 && drive == 0.);
        let demand = if hold { 0. } else { drive.abs() };
        let response = if demand == 0. { 14. } else { 7. };
        self.throttle += (demand - self.throttle) * (1. - (-response * dt).exp());
        let rate = if input.right == 0. {
            5.5
        } else {
            3.8 / (1. + speed * 0.065)
        };
        self.steer += (input.right - self.steer).clamp(-rate * dt, rate * dt);
        let rack = (0.55 * self.steer / (1. + 0.003 * speed * speed)).tan();
        // Ackermann: both fronts share one centre on the rear axle line.
        let directions = ARMS.map(|arm| {
            if arm.x > 0. {
                Vec2::new(1. - arm.y * rack / WHEELBASE, rack).normalize()
            } else {
                Vec2::X
            }
        });
        let surface = if input.blue { 0.16 } else { 0.66 };
        let grip = self.rock.map(|rock| surface + rock * (0.78 - surface));
        let snow_drag = if input.blue { 0.09 } else { 0.43 };
        let rolling = snow_drag + (1.15 - snow_drag) * self.rock.iter().sum::<f32>() * 0.25;
        let grade = self.grade();
        let normal = 1. / (1. + grade.length_squared()).sqrt();
        let gravity = grade * (-9.81 * normal * normal);
        let weight = MASS * 9.81 * normal;
        // Resolve the rim and clutch between the more expensive map samples.
        let steps = (dt * 400.).ceil();
        let h = dt / steps;
        for _ in 0..steps as usize {
            if hold
                && self.velocity.length() < 0.08
                && self.yaw_rate.abs() < 0.04
                && self.wheel_speed() < 0.2
                && grip.iter().all(|&mu| mu > grade.length())
            {
                self.velocity = Vec2::ZERO;
                self.yaw_rate = 0.;
                self.tread = [0.; 4];
                self.reaction = Vec2::ZERO;
                self.slip = 0.;
                self.engine.couple(&mut self.tread, 0., true, h);
                continue;
            }
            let fore = self.ahead();
            let right = -fore.perp();
            let velocity = Vec2::new(self.velocity.dot(fore), self.velocity.dot(right));
            let loads = loads(weight, self.reaction, self.twist);
            self.reaction = Vec2::ZERO;
            self.slip = 0.;
            let mut torque = 0.;
            let geometry = ARMS.into_iter().zip(directions);
            let contact = loads.into_iter().zip(grip);
            for ((arm, axis), ((load, mu), tread)) in geometry.zip(contact.zip(&mut self.tread)) {
                let locked = hold && *tread == 0.;
                let axis = if locked { Vec2::X } else { axis };
                let hub = velocity + arm.perp() * self.yaw_rate;
                let along = hub.dot(axis);
                let slip = Vec2::new(along - *tread, hub.dot(axis.perp()));
                self.slip = self.slip.max(slip.length());
                let patch = tyre(slip, along.abs(), load, mu, locked, h);
                let force = axis * patch.x + axis.perp() * patch.y;
                self.reaction += force;
                torque += arm.perp_dot(force);
                *tread -= patch.x * h / WHEEL_MASS;
                if hold {
                    let limit = if arm.x > 0. { 5200. } else { 3700. } * h / WHEEL_MASS;
                    *tread -= (*tread).clamp(-limit, limit);
                }
            }
            self.engine.couple(&mut self.tread, self.throttle, hold, h);
            let force = fore * self.reaction.x + right * self.reaction.y;
            self.velocity += (gravity + force / MASS) * h;
            self.velocity -= self
                .velocity
                .clamp_length_max((rolling + 0.002 * speed * speed) * h);
            self.yaw_rate += torque * h / INERTIA;
            self.yaw = (self.yaw + self.yaw_rate * h).rem_euclid(std::f32::consts::TAU);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_moves_the_centre_of_pressure_without_creating_load() {
        let weight = MASS * 9.81;
        for accel in [Vec2::ZERO, Vec2::new(-4., 3.), Vec2::new(3., -2.)] {
            let support = loads(weight, accel * MASS, 0.025);
            let centre = ARMS
                .into_iter()
                .zip(support)
                .map(|(r, load)| r * (load / weight))
                .sum::<Vec2>();
            assert!((centre + accel * (CG / 9.81)).length() < 1e-5);
        }
        for twist in [-0.13, 0., 0.13] {
            let support = loads(weight, Vec2::splat(MASS * 5.), twist);
            assert!(support.iter().all(|&load| load >= 0.));
            assert!((support.iter().sum::<f32>() - weight).abs() < 0.01);
        }
    }

    #[test]
    fn a_patch_dissipates_slip_and_spends_one_budget_for_both_axes() {
        for slip in [Vec2::ZERO, Vec2::new(-0.1, 0.3), Vec2::new(5., -8.)] {
            for mu in [0.16, 0.66, 0.78] {
                for load in [0., 100., 8000.] {
                    for locked in [true, false] {
                        let f = tyre(slip, 6., load, mu, locked, 0.0025);
                        assert!(f.length() <= mu * load + 0.001 && f.dot(slip) <= 0.);
                    }
                }
            }
        }
        let corner = |spin| tyre(Vec2::new(spin, 1.), 8., 4000., 0.66, false, 0.0025);
        assert!(corner(-2.).y.abs() < corner(0.).y.abs());
    }
}
