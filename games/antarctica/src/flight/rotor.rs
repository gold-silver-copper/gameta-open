//! One rigid disc with a lagged inflow and a governed shaft. The cyclic
//! changes the disc normal first; the airframe has to follow on the mast.

use super::{Axes, Controls, DT, Flight, G, ROTOR, forward};
use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug)]
pub(super) struct Rotor {
    /// Main rotor speed as a fraction of nominal, not engine throttle.
    pub(super) speed: f32,
    /// Induced downwash in m/s through the disc.
    induced: f32,
    flap: Vec2,
    tail: f32,
}

impl Default for Rotor {
    fn default() -> Self {
        Self {
            speed: 1.,
            induced: 2.7,
            flap: Vec2::ZERO,
            tail: 0.16,
        }
    }
}

impl Flight {
    pub(super) fn rotor(&mut self, c: Controls, air: Vec3, axes: Axes) -> Vec3 {
        let nose = forward(self.yaw);
        let right = -nose.perp();
        let drag = self.density
            * (air.truncate() * (0.034 + 0.0021 * air.truncate().length())
                + right * (0.06 * air.truncate().dot(right)));
        let range = Vec2::new(0.42, 0.36);
        let trim = Vec2::Y * self.trim;
        let stick = if c.brake {
            // Flare on ground track, not indicated airspeed. Neither
            // collective nor pedals are coupled to the velocity damper.
            let lean = ((drag - self.velocity * 1.05) / G).clamp_length_max(0.32);
            (Vec2::new(lean.dot(right), -lean.dot(nose)) - trim) / range
        } else {
            c.stick()
        };
        self.stick = self.stick.lerp(stick.clamp_length_max(1.), 12. * DT);
        // Stability augmentation works through the cyclic; the hub has
        // limited throw and the rotor cannot reorient instantaneously.
        let error = self.stick * range + trim - Vec2::new(self.roll, self.pitch);
        let cyclic = (error * 0.68 - self.rates.truncate() * 0.09).clamp_length_max(0.18);
        let rotor = &mut self.rotor;
        rotor.flap = rotor.flap.lerp(cyclic, 15. * rotor.speed * DT);
        let disc = (axes.up + axes.right * rotor.flap.x - axes.nose * rotor.flap.y).normalize();
        let axial = air.dot(disc);
        let edgewise = (air - disc * axial).length_squared();

        // Linear blade element approximation: blade pitch gives lift
        // proportional to rpm²; through-flow takes away incidence. Allow
        // extra collective travel in thin air but not extra engine torque.
        let rpm = rotor.speed;
        let blade = (3.8 + 19.6 * self.throttle + 2. * (self.throttle - 0.55).max(0.))
            / self.density.powf(0.32);
        let thrust = (self.density * rpm * (rpm * blade - 0.70 * (axial + rotor.induced))).max(0.);

        // T = 2 rho A vi sqrt(vi² + V²) for edgewise flight, reduced by
        // mass (~1050 kg). Blend the ideal translational gain with hover
        // to approximate nonuniform inflow. The surface impedes downwash.
        let hover2 = thrust / (0.214 * self.density);
        let ideal = hover2
            / (0.5 * edgewise + hover2.hypot(0.5 * edgewise))
                .max(1.)
                .sqrt();
        let cushion = 0.11 / (1. + (2. * self.clearance / ROTOR).powi(2));
        let downwash = 0.5 * (ideal + hover2.sqrt()) * (1. - cushion);
        rotor.induced += (downwash - rotor.induced) * 4. * DT;

        // Specific power in W/kg: induced, climb and profile. Divide by
        // shaft speed to obtain resisting torque in rated torque units.
        // Pitching up the blades borrows kinetic energy before the engine
        // catches up. High/hot air can leave the governor out of authority.
        let work = thrust * (1.15 * rotor.induced + axial) + 25. * self.density * rpm.powi(3);
        let torque = work / (195. * rpm);
        let governor = (torque + 6. * (1. - rpm)).clamp(0., self.density.min(1.));
        self.power += (governor - self.power) * 5. * DT;
        rotor.speed = (rpm + (self.power - torque) * DT / 2.4).clamp(0.55, 1.10);
        rotor.tail += (self.power - rotor.tail) * 1.8 * DT;
        if let Some(grade) = self.support {
            self.on_gear(grade, 0., 0.);
        } else {
            let angular = rotor.flap * (4.6 * thrust) - 5.6 * self.rates.truncate();
            // The anti-torque trim follows shaft torque with a lag; pedals
            // add tail rotor force, the vertical fin sees the relative wind.
            let fin = 0.0015 * air.dot(axes.right) * self.airspeed;
            let yaw = 3.5 * c.pedal * rpm * rpm + 2.7 * (self.power - rotor.tail) + fin
                - 4. * self.rates.z;
            self.rates += angular.extend(yaw) * DT;
        }
        disc * thrust - drag.extend(0.022 * self.vertical * self.vertical.abs())
    }
}
