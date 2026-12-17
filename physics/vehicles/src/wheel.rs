//! A wheel: a hub turning in its carrier (fork slider, swingarm, upright) on a hinge, and a rim
//! with the tyre, held to the hub by laced spokes. The spokes are beams, so a hard hit bends them
//! for good: the rim then sits off true on its hub and wobbles as it turns, and a big enough hit
//! snaps them. The brake is the hinge's damper. The vehicle draws its own wheels. The tyre is
//! the rim's collider, and its surface gives as the tyre's carcass does (`TyreSpec::sidewall`).

use std::f64::consts::{PI, TAU};

use xpbd::{BodyId, Collider, DQuat, DVec3, Drive, Error, JointId, JointKind, Shape, Sim};

use crate::rig::{Member, Rig, TYRE, VEHICLE};
use crate::tyre::{Tyre, TyreSpec};

/// What a wheel is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WheelSpec {
    pub tyre: TyreSpec,
    /// Rim and tyre together: mass (kg) and inertia about the axle and across it (kg·m²).
    pub rim_mass: f64,
    pub rim_inertia: (f64, f64),
    /// Hub, disc and sprocket (kg); its inertia is a solid drum of `flange` radius.
    pub hub_mass: f64,
    /// Where the spokes meet the rim (bead seat), and the hub's flanges: radius, half spacing.
    pub rim_radius: f64,
    pub flange: f64,
    pub flange_half_width: f64,
    pub spokes: usize,
    pub spoke: Member,
    /// The brake's most torque (N·m).
    pub brake: f64,
}

/// How far the hub turns in its carrier against pads squeezed with the brake's full torque
/// before they slip (rad), which sets the pads' stiffness: 0.005 rad, a millimetre and a half
/// at a 0.3 m tyre, for the pads, caliper and bearings together (their stiffness is fixed, so
/// squeezed less they give less before they slip).
const PAD_GIVE: f64 = 0.005;
/// The pads' damping while they hold (N·m·s/rad): they soak up the wheel's ringing on their
/// stiffness as rubber and pad material do. Solved inside the step, it cannot overshoot.
const PAD_DAMPING: f64 = 2000.0;
/// The hub's inertia about its axle per kilogram (m²): the disc and sprocket out at about 0.1 m.
const HUB_INERTIA: f64 = 0.5 * 0.1 * 0.1;

#[derive(Debug, Clone)]
pub struct Wheel {
    pub spec: WheelSpec,
    pub hub: BodyId,
    pub rim: BodyId,
    pub carrier: BodyId,
    pub axle: JointId,
    /// The rim's axle in the rim's own frame.
    rim_axis: DVec3,
    spokes: Vec<xpbd::BeamId>,
    pub tyre: Tyre,
    /// Where the pads have hold of the disc (the axle's angle), while the brake is on.
    gripped: Option<f64>,
    /// The rim's angle in its carrier at the last `hold`: how far it turned over the step, read
    /// off where it is (the light carrier shivers under a hard brake, which its speed shows as
    /// spin; the light hub winds its spokes up against the pads).
    turned: Option<f64>,
    /// The pads' torque on the sliding wheel over the last step (N·m, + turning it forwards).
    pushed: f64,
}

impl Wheel {
    /// A wheel at vehicle-local `centre` turning about vehicle-local X, in `carrier`.
    pub fn build(
        rig: &mut Rig,
        carrier: BodyId,
        centre: DVec3,
        spec: WheelSpec,
    ) -> Result<Wheel, Error> {
        let f = spec.flange;
        // The disc and sprocket out at about 0.1 m carry most of the hub's inertia.
        let hub_inertia = HUB_INERTIA * spec.hub_mass;
        let hub = rig.part(
            centre,
            DQuat::IDENTITY,
            spec.hub_mass,
            DVec3::new(hub_inertia, 0.6 * hub_inertia, 0.6 * hub_inertia),
            None,
        )?;
        let collider = Collider::new(
            Shape::Sphere {
                radius: spec.tyre.radius,
            },
            TYRE,
        )
        .with_filter(rig.filter(VEHICLE, u32::MAX))
        .with_give(spec.tyre.sidewall);
        let (axial, across) = spec.rim_inertia;
        let rim = rig.part(
            centre,
            DQuat::IDENTITY,
            spec.rim_mass,
            DVec3::new(axial, across, across),
            Some(collider),
        )?;
        // Laced spokes: each leaves its flange and meets the rim a lacing angle round, half one
        // way and half the other, so they carry drive and brake torque both ways.
        let n = spec.spokes.max(6);
        // About a three-cross lacing: each spoke leaves the hub nearly tangent to it, so the
        // spokes carry the hub's torque with a lever of almost the flange radius.
        let lace = 1.2;
        let mut spokes = Vec::new();
        for k in 0..n {
            let theta = TAU * k as f64 / n as f64;
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let turn = if (k / 2) % 2 == 0 { lace } else { -lace };
            let at_hub = centre
                + DVec3::new(
                    side * spec.flange_half_width,
                    f * theta.cos(),
                    f * theta.sin(),
                );
            let phi = theta + turn;
            let at_rim = centre
                + DVec3::new(
                    0.0,
                    spec.rim_radius * phi.cos(),
                    spec.rim_radius * phi.sin(),
                );
            spokes.push(rig.beam(hub, at_hub, rim, at_rim, spec.spoke)?);
        }
        let axle = rig.joint(carrier, hub, centre, DVec3::X, JointKind::hinge())?;
        let rim_axis = rig
            .sim
            .body(rim)
            .map_or(DVec3::X, |b| b.rotation.inverse() * rig.dir(DVec3::X));
        let tyre = Tyre::new(spec.tyre, rim, axle, spec.rim_mass + spec.hub_mass);
        Ok(Wheel {
            spec,
            hub,
            rim,
            carrier,
            axle,
            rim_axis,
            spokes,
            tyre,
            gripped: None,
            turned: None,
            pushed: 0.0,
        })
    }

    /// The rim's axle in the world: off the hub's once the spokes are bent.
    pub fn axis(&self, sim: &Sim) -> DVec3 {
        sim.body(self.rim)
            .map_or(DVec3::X, |b| b.rotation * self.rim_axis)
    }

    /// The hub's spin against its carrier (rad/s), positive rolling forwards (-Z ahead).
    /// Read off the rim, not the light hub, which rings against its spokes.
    pub fn spin(&self, sim: &Sim) -> f64 {
        self.spin_against(sim, self.carrier)
    }

    /// The rim's spin (rad/s, positive rolling forwards) against the body `against`. A light
    /// carrier shivers under a hard brake (its last substep's turning is not motion), which
    /// reads as wheel speed; a heavy part of the vehicle does not.
    pub fn spin_against(&self, sim: &Sim, against: BodyId) -> f64 {
        let (Some(rim), Some(carrier)) = (sim.body(self.rim), sim.body(against)) else {
            return 0.0;
        };
        -(rim.angular_velocity - carrier.angular_velocity).dot(self.axis(sim))
    }

    /// How far its most bent spoke has flowed for good (plastic strain; 0 for a true wheel):
    /// past a little, the rim sits off true on its hub and wobbles as it turns. A spoke that
    /// broke has flowed past its break, and reads as infinite.
    pub fn flowed(&self, sim: &Sim) -> f64 {
        self.spokes
            .iter()
            .map(|&b| {
                sim.beam(b)
                    .map_or(f64::INFINITY, |b| b.plastic_strain().abs())
            })
            .fold(0.0, f64::max)
    }

    /// Whether the rim is still held to its hub by a spoke.
    pub fn on_hub(&self, sim: &Sim) -> bool {
        self.spokes.iter().any(|&b| sim.beam(b).is_some())
    }

    /// Whether the wheel is still on: the hub in its carrier, the rim on its hub.
    pub fn attached(&self, sim: &Sim) -> bool {
        sim.joint(self.axle).is_some() && self.on_hub(sim)
    }

    /// The tyre's grip for the next step, from the last step's contact.
    pub fn grip(
        &mut self,
        sim: &mut Sim,
        ground: &dyn crate::Ground,
        dt: f64,
    ) -> Result<(), Error> {
        let axis = self.axis(sim);
        let held = sim.joint(self.axle).is_some() && self.on_hub(sim);
        self.tyre.grip(sim, ground, axis, held, dt)
    }

    /// Squeezes the brake to `share` of its most torque, for a step of `dt`.
    pub fn brake(&mut self, sim: &mut Sim, share: f64, dt: f64) -> Result<(), Error> {
        self.hold(sim, self.spec.brake * share.clamp(0.0, 1.0), dt)
    }

    /// Holds the hub in its carrier with up to `most` N·m for a step of `dt`: the brake, or a
    /// handbrake's shoes. A wheel the pads can stop within the step is held, its hub gripped
    /// where they stop it, by their stiffness and with no more than `most`: a stopped wheel stays
    /// stopped against anything less (a car parked on a hill), and a stopping one is not pulled
    /// back. A wheel turning faster slides under them, slowed by `most` against its spin. (A damper on the light hub
    /// alone held nothing: the spokes pulled the hub round with the rim each substep, and it
    /// grabbed with no more than the hub's inertia over the substep.)
    pub fn hold(&mut self, sim: &mut Sim, most: f64, dt: f64) -> Result<(), Error> {
        let Some((angle, _)) = sim.joint_coordinate(self.axle) else {
            return Ok(());
        };
        let stiffness = self.spec.brake.max(1.0) / PAD_GIVE;
        let give = most / stiffness;
        let wrap = |a: f64| (a + PI).rem_euclid(TAU) - PI;
        let inertia = self.inertia();
        // Forwards rolling turns the rim negatively about its axle. Over the last step it turned
        // at its mean spin; it ends the step half a step's slowing by the pads further on.
        let rim = self.rim_angle(sim);
        let spin = match (rim, self.turned) {
            (Some(now), Some(was)) => -wrap(now - was) / dt + self.pushed / inertia * dt * 0.5,
            _ => self.spin(sim),
        };
        self.turned = rim;
        // Pads that have hold of the disc keep it while its hub stays within their give of where
        // they gripped (static friction: a wheel ringing on its spokes is still held); they take
        // hold of a wheel they can stop within the step, where they stop it (so it is not
        // pulled back); a faster one slides under them.
        let still = self
            .gripped
            .filter(|&g| most > 0.0 && wrap(angle - g).abs() <= give);
        let held = still.is_some() || most > 0.0 && inertia * spin.abs() <= most * dt;
        self.gripped =
            held.then(|| still.unwrap_or(angle - inertia * spin * spin.abs() / (2.0 * most)));
        sim.set_joint_kind(
            self.axle,
            JointKind::Hinge {
                limits: None,
                drive: self.gripped.map(|_| Drive {
                    stiffness,
                    damping: PAD_DAMPING,
                    max_force: most,
                }),
                target: self.gripped.unwrap_or(0.0),
                target_speed: 0.0,
            },
        )?;
        self.pushed = 0.0;
        if most > 0.0 && !held {
            // Sliding: the pads' torque against the spin, the carrier taking it back. (Turning
            // faster than they stop in a step, a free wheel is not turned back within it.) On
            // the heavy rim, which the disc turns with: on the light hub it winds the spokes up
            // and rings. (Forwards rolling is a negative turn about the axle.)
            self.pushed = -most * spin.signum();
            if let Some(axis) = self.hub_axis(sim) {
                sim.apply_torque(self.rim, -axis * self.pushed)?;
                sim.apply_torque(self.carrier, axis * self.pushed)?;
            }
        }
        Ok(())
    }

    /// The hub's and rim's inertia about the axle (kg·m²).
    fn inertia(&self) -> f64 {
        self.spec.rim_inertia.0 + HUB_INERTIA * self.spec.hub_mass
    }

    /// Turns the hub forwards with `torque` (N·m) against the carrier's `reaction` body.
    pub fn drive(&self, sim: &mut Sim, torque: f64) -> Result<(), Error> {
        let Some(axis) = self.hub_axis(sim) else {
            return Ok(());
        };
        // Forwards (-Z) rolling is a negative turn about +X.
        sim.apply_torque(self.hub, -axis * torque)
    }

    /// How far the rim is turned in its carrier about the axle (rad).
    fn rim_angle(&self, sim: &Sim) -> Option<f64> {
        let (carrier, rim, joint) = (
            sim.body(self.carrier)?,
            sim.body(self.rim)?,
            sim.joint(self.axle)?,
        );
        let axis = joint.frames_local().0 * DVec3::X;
        let q = carrier.rotation.inverse() * rim.rotation;
        Some(2.0 * q.xyz().dot(axis).atan2(q.w))
    }

    /// The axle the hub turns on, in the world, as its carrier holds it.
    fn hub_axis(&self, sim: &Sim) -> Option<DVec3> {
        sim.body(self.carrier)
            .zip(sim.joint(self.axle))
            .map(|(c, j)| c.rotation * j.frames_local().0 * DVec3::X)
    }
}
