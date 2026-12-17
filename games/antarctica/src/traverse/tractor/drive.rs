//! A steering differential drives the *shoes*. Only their reactions against
//! the snow can turn the hull. Body coordinates here are (forward, right);
//! positive yaw is clockwise. Belt pairs are always (port, starboard).
use super::*;

// Estimated loaded machine, SI. Each belt mass includes reflected drive inertia.
const MASS: f64 = 6400.;
const INERTIA: f64 = 10_500.;
const BELT_MASS: f64 = 320.;
const OFFSET: f64 = 0.90;
const ARM: f64 = 1.05;
const CG: f64 = 0.85;
const POWER: f64 = 180_000.;

impl Cat {
    pub fn belts(&self) -> [f32; 2] {
        self.belts.as_vec2().to_array()
    }

    pub fn belt_travel(&self, side: f32) -> f64 {
        if side < 0. {
            self.travel.x
        } else {
            self.travel.y
        }
    }

    pub fn slip(&self) -> f32 {
        self.slip as f32
    }

    pub fn rpm(&self) -> f32 {
        // Governed diesel with a variable reduction. At high road speed
        // the transmission can't gear up any further on the overrun.
        let back_drive = self.belts.abs().max_element() as f32 * 170.;
        (850. + (2050. * self.throttle).max(back_drive - 850.)).min(3150.)
    }

    pub(in crate::traverse) fn load(&self) -> f32 {
        let pull = self.reaction.x * self.belts.element_sum() * 0.5;
        (self.throttle * 0.65 + (pull / POWER) as f32 * 0.35).clamp(-0.1, 1.)
    }

    pub(in crate::traverse) fn stop(&mut self) {
        self.coast = Default::default();
        self.v = DVec2::ZERO;
        self.yaw_rate = 0.;
        self.throttle = 0.;
        self.belts = DVec2::ZERO;
        self.reaction = DVec2::ZERO;
        self.slip = 0.;
    }

    // The inner brake can absorb power while the outer track pulls.
    // Limit both output thrust and net shaft work, not the hull's speed.
    fn drive_force(&self, drive: f64, turn: f64) -> DVec2 {
        let run = self.belts.element_sum() * 0.5;
        let differential = (self.belts.x - self.belts.y) * 0.5;
        let throttle = f64::from(self.throttle);
        let range = if drive < 0. { 5. } else { 15. };
        let governor = ((range - drive.signum() * run) * 0.55).clamp(0., 1.);
        let pull = 13_000. * drive.clamp(-throttle, throttle) * governor * (1. - 0.30 * turn.abs());
        let target = 1.12 * turn * (throttle / 0.40).min(1.) / (1. + self.v.length() * 0.12);
        let split = ((target - differential) * 45_000.).clamp(-19_000., 19_000.);
        let force = DVec2::new(pull + split, pull - split);
        let available = POWER * throttle;
        force * (available / force.dot(self.belts).max(1.)).min(1.)
    }

    pub(in crate::traverse) fn forces(&mut self, input: Intent, brake: bool, dt: f64) {
        let turn = f64::from(input.right);
        let drive = if brake { 0. } else { f64::from(input.forward) };
        let demand = drive.abs().max(0.75 * turn.abs()) as f32;
        let response = if demand > self.throttle { 4. } else { 9. };
        self.throttle += (demand - self.throttle) * (1. - (-response * dt).exp()) as f32;
        let grade = DVec2::new(self.pitch.tan(), self.roll.tan());
        let normal = 1. / (1. + grade.length_squared()).sqrt();
        let weight = MASS * 9.81 * normal;
        let gravity = -grade * (9.81 * normal * normal);
        let rock = self.rock.element_sum() * 0.5;
        let drag = if input.blue { 0.21 } else { 0.62 };
        let rolling = drag + rock * (1.9 - drag);
        let snow = if input.blue { 0.23 } else { 0.65 };
        let grip = DVec2::splat(snow) + self.rock * (0.36 - snow);
        // Resolve the much lighter sprockets faster than the terrain checks.
        let steps = (dt * 400.).ceil();
        let h = dt / steps;
        for _ in 0..steps as usize {
            let fore = heading(self.yaw);
            let right = -fore.perp();
            let speed = self.v.length();
            let hold = brake || (drive == 0. && speed < 0.08);
            if hold
                && turn == 0.
                && speed < 0.08
                && self.yaw_rate.abs() < 0.04
                && self.belts.abs().max_element() < 0.2
                && grade.length() < grip.min_element()
            {
                self.stop();
                return;
            }
            let velocity = DVec2::new(self.v.dot(fore), self.v.dot(right));
            let mut drive_force = self.drive_force(drive, turn);
            // Pressure transfer follows the ground reaction, so it also
            // sees a climb at steady speed, but not free downhill acceleration.
            let bias = self.reaction * (CG / weight);
            let fore_bias = (bias.x / ARM).clamp(-0.38, 0.38);
            let side_bias = (bias.y / OFFSET).clamp(-0.85, 0.85);
            self.reaction = DVec2::ZERO;
            self.slip = 0.;
            let mut torque = 0.;
            for (side, run, mu, shaft) in [
                (-1., self.belts.x, grip.x, &mut drive_force.x),
                (1., self.belts.y, grip.y, &mut drive_force.y),
            ] {
                let load = 0.5 * weight * (1. - side * side_bias);
                // A centre and two end groups on each bogie. In a pivot
                // the ends scrub in opposite directions even with no drift.
                for (x, share) in [
                    (-ARM, 0.2 + 0.5 * fore_bias),
                    (0., 0.6),
                    (ARM, 0.2 - 0.5 * fore_bias),
                ] {
                    let arm = DVec2::new(x, side * OFFSET);
                    let slip = velocity + arm.perp() * self.yaw_rate - DVec2::X * run;
                    let speed = velocity.x.abs();
                    let shear = DVec2::new(14. / speed.max(4.), 31. / speed.max(7.));
                    let force = (-slip * shear).clamp_length_max(mu) * (load * share);
                    self.slip = self.slip.max(slip.length());
                    self.reaction += force;
                    torque += arm.perp_dot(force);
                    *shaft -= force.x;
                }
            }
            self.belts += drive_force * (h / BELT_MASS);
            if hold {
                // Brake the common shaft, leaving the differential free
                // for a powered pivot; no sign reversal from brake torque.
                let limit = 25_000. * h / BELT_MASS;
                self.belts -= DVec2::splat((self.belts.element_sum() * 0.5).clamp(-limit, limit));
            }
            self.travel += self.belts * h;
            let a = gravity + self.reaction / MASS;
            self.v += (fore * a.x + right * a.y) * h;
            self.v -= self
                .v
                .clamp_length_max((rolling + 0.003 * speed * speed) * h);
            self.yaw_rate += torque * h / INERTIA;
            self.yaw += self.yaw_rate * h;
        }
    }
}
