//! The tyre: what the contact patch pulls on its wheel (ported from vectorcraft's tyre model).
//!
//! The wheel's collider is a frictionless sphere, so `xpbd` gives only the ground's push. The
//! patch here is a spring that follows the slip with a relaxation length, clipped to a friction
//! circle of grip × load: driving and braking pull, cornering pull, camber thrust from the lean,
//! an aligning torque from the pneumatic trail, and rolling resistance at the hub (a force at the
//! patch of a rolling wheel does no work). The load is what the axle joint presses down plus the
//! wheel's own weight, along the ground's normal: per-substep contact impulses over-count.
//! On soft ground the tyre also runs in its own rut, which holds it sideways outside the
//! friction circle, so a tyre spinning in sand still tracks.

use xpbd::{BodyId, DVec3, Give, Sim};

use crate::Grip;

/// A knobbly tyre's lateral pull per radian of slip angle, and lengthwise per unit of slip, per
/// newton of load, on firm ground (a road tyre's are about twice these).
pub const CORNERING: f64 = 10.0;
pub const DRIVING: f64 = 12.0;
/// Sideways push per radian of lean, per newton of load: a motorcycle tyre's round section
/// rolls on a cone when leaned and pushes hard towards its lean; a car's flat one only a little.
pub const ROUND_CAMBER: f64 = 0.75;
pub const FLAT_CAMBER: f64 = 0.12;
/// How far a knobbly tyre rolls before its pull settles to a new slip (m).
pub const RELAXATION: f64 = 0.3;
/// How far behind the patch's centre the sideways pull acts (m).
const PNEUMATIC_TRAIL: f64 = 0.035;
/// The carcass damps its own twisting at walking pace, where relaxation alone would let it ring
/// (N·s/m per newton of load).
const CARCASS_DAMPING: f64 = 0.06;
/// On soft ground the tyre sinks and runs in its own rut, so moving the patch sideways shoves
/// sand aside, which pushes back whether or not the tread slides: a tyre spinning in sand still
/// tracks. The most push per newton of load where the ground has no firmness at all, the slip
/// angle (rad) at which all of it is there, and the rolling speed (m/s) below which the angle is
/// taken against this speed instead (a tyre at a crawl still sits in its rut).
const RUT: f64 = 0.4;
const RUT_ANGLE: f64 = 0.05;
const RUT_CRAWL: f64 = 1.0;
/// The most load a tyre is taken to carry (N): a hard landing's worth. The joint force also holds
/// the solver's corrections, which can spike for a step.
const MOST_LOAD: f64 = 15_000.0;
/// Below this rolling speed (m/s) rolling resistance fades out.
const CRAWL: f64 = 0.05;
/// Between these leans the tread runs out and the sidewall touches (rad).
const TREAD_EDGE: (f64, f64) = (0.9, 1.3);
/// Past its peak every tyre on firm ground (a car's, a bike's, a buggy's, on asphalt, rock, wood
/// or ice alike) pulls less the faster its patch slides over it, as sliding rubber grips less
/// than rubber that holds (it is the rubber's friction falling with sliding speed): a passenger
/// tyre on dry asphalt slid outright keeps about four fifths of its peak
/// (sideways, by some 30 degrees of slip angle at road speeds; a locked wheel brakes with about
/// four fifths of what it does at its best slip). The share left sliding outright, and how much
/// faster than at its peak (m/s) the patch slides for it to fall a further 1/e of the way there:
/// at 20 m/s a tyre peaking near 5 degrees keeps about 0.94 of its peak at 10 degrees of slip
/// angle, 0.87 at 20 and 0.84 at 30, the way a passenger tyre's measured curve falls. So at a
/// crawl, sliding slowly, it keeps nearly all its grip. Its peak is where the patch holds the
/// most the ground and the load allow, so on wet or ice it slides, and falls, sooner. On loose
/// ground a tyre ploughs and loses nothing: the fall is by the ground's firmness.
const SLIDING: f64 = 0.8;
const FALL: f64 = 5.0;

/// The rut's sideways push on a tyre (N, along the patch's sideways slip, against it): on ground
/// of `firmness` carrying `load`, its patch slipping sideways at `slip` (m/s) while it rolls at
/// `rolling` (m/s). It grows with the slip angle, so it is the same at any speed, and it does
/// not care how the tread slips along the tyre.
fn rut(firmness: f64, load: f64, slip: f64, rolling: f64) -> f64 {
    let softness = (1.0 - firmness).clamp(0.0, 1.0);
    let angle = slip / rolling.max(RUT_CRAWL);
    -RUT * softness * load * (angle / RUT_ANGLE).clamp(-1.0, 1.0)
}

/// A tyre's fixed shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TyreSpec {
    /// Outer radius, and the tread's radius across the crown (m); crown = radius is a flat tyre
    /// whose patch stays under the hub.
    pub radius: f64,
    pub crown: f64,
    /// `ROUND_CAMBER` or `FLAT_CAMBER`.
    pub camber: f64,
    /// Width of the tread (m), for drawing and trails.
    pub width: f64,
    /// Lateral pull per radian of slip angle and lengthwise per unit of slip, per newton of
    /// load on firm ground, and how far it rolls before its pull settles to a new slip (m).
    pub cornering: f64,
    pub driving: f64,
    pub relaxation: f64,
    /// The rubber's own share of what the ground gives: 1 for a knobbly on earth, a little more
    /// for a wide road tyre on asphalt.
    pub grip: f64,
    /// How much of a change in load the grip follows: 1, the pull it can give grows with the
    /// load as a real tyre's nearly does; less, and it stays nearer what it gives at
    /// `rated_load` (N), so weight moving about the car changes its balance less (at 0 not at
    /// all). The most pull is grip x rated_load^(1 - r) x load^r.
    pub load_response: f64,
    pub rated_load: f64,
    /// How much more it can pull lengthwise when braking than sideways (1: the same): the
    /// grip's circle drawn out into an ellipse, so braking costs less cornering.
    pub braking: f64,
    /// How the carcass gives when pressed against a solid (a rail, a wall, a block, another
    /// car): a spring and damper between the rim and what it meets. A knock on a rail is then
    /// held by the sidewall over the centimetres it gives, as a real tyre's is, and not stopped
    /// dead on the rim within a substep. It gives against the terrain too (a kerb, a rock's
    /// edge), so the rim is not stopped dead there either; the ground's push on it is this
    /// model's load.
    pub sidewall: Give,
}

impl TyreSpec {
    /// The most this tyre pulls on ground giving `ground`, carrying `load` (N).
    fn most(&self, ground: f64, load: f64) -> f64 {
        if self.load_response == 1.0 {
            return ground * self.grip * load;
        }
        let r = self.load_response.clamp(0.0, 1.0);
        ground * self.grip * self.rated_load.max(1.0).powf(1.0 - r) * load.powf(r)
    }
}

/// Where a tyre meets the ground in the last step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// The point the tread touches, and the ground's up there.
    pub point: DVec3,
    pub normal: DVec3,
    /// How that point of the tread moves along the ground (m/s): zero when rolling cleanly.
    pub slip: DVec3,
    /// The ground's push on the tyre (N).
    pub load: f64,
    /// What the ground gave the tyre.
    pub grip: Grip,
    /// Whether the patch slid (pull clipped to grip × load).
    pub sliding: bool,
    /// The other body, or `BodyId::WORLD` for the terrain.
    pub on: BodyId,
}

/// A tyre on a wheel body, and the state of its contact patch.
#[derive(Debug, Clone)]
pub struct Tyre {
    pub spec: TyreSpec,
    /// The body the tyre is on (the rim) and the body the hub joint turns it in.
    pub(crate) rim: BodyId,
    /// The joint whose force is the load, and the weight of everything outboard of it (N).
    pub(crate) axle: xpbd::JointId,
    pub(crate) weight: f64,
    /// How far the patch is pulled, along the tyre and across it (m).
    deflection: (f64, f64),
    pub contact: Option<Contact>,
}

impl Tyre {
    pub(crate) fn new(spec: TyreSpec, rim: BodyId, axle: xpbd::JointId, mass: f64) -> Tyre {
        Tyre {
            spec,
            rim,
            axle,
            weight: mass * 9.81,
            deflection: (0.0, 0.0),
            contact: None,
        }
    }

    /// Reads the last step's contact and load, and applies the patch's pull for the next step.
    /// `axle` is the wheel's spin axis in the world. `on_hub` says whether the rim is still held
    /// by its spokes: the axle joint's force is its load only while it is.
    pub(crate) fn grip(
        &mut self,
        sim: &mut Sim,
        ground: &dyn crate::Ground,
        axle: DVec3,
        on_hub: bool,
        dt: f64,
    ) -> Result<(), xpbd::Error> {
        self.contact = None;
        // Of the rim's touches, the ground is the one facing up most: a tyre rubbing a tree is
        // not standing on it.
        let mut touch: Option<(DVec3, BodyId, f64)> = None;
        for c in sim.contacts() {
            let (normal, other) = if c.a == self.rim {
                (c.normal, c.b)
            } else if c.b == self.rim {
                (-c.normal, c.a)
            } else {
                continue;
            };
            if touch.is_none_or(|(n, _, _)| normal.y > n.y) {
                touch = Some((normal, other, c.impulse));
            }
        }
        let Some((up, on, impulse)) = touch else {
            self.deflection = (0.0, 0.0);
            return Ok(());
        };
        let load = if on_hub {
            let pressed = sim.joint(self.axle).map_or(DVec3::ZERO, |j| j.force());
            -pressed.dot(up) + self.weight * up.y
        } else {
            // A rim off its hub has only its own contact holding it up.
            impulse / dt
        }
        .clamp(0.0, MOST_LOAD);
        let Some(rim) = sim.body(self.rim) else {
            return Ok(());
        };
        let (centre, hub, spin) = (rim.position, rim.velocity, rim.angular_velocity);
        let ahead = up.cross(axle).normalize_or_zero();
        if load <= 1.0 || ahead == DVec3::ZERO {
            self.deflection = (0.0, 0.0);
            return Ok(());
        }
        let side = ahead.cross(up);
        let s = &self.spec;
        // Where the tread touches: down the wheel's plane to the crown, then across the crown.
        let down = (-up + axle * axle.dot(up)).normalize_or(-up);
        let lean_off = axle.dot(up).abs().min(1.0).asin();
        let edge = ((lean_off - TREAD_EDGE.0) / (TREAD_EDGE.1 - TREAD_EDGE.0)).clamp(0.0, 1.0);
        let tread = 1.0 - edge * edge * (3.0 - 2.0 * edge);
        let crown_at = centre + down * (s.radius - s.crown) - up * s.crown;
        let sphere = centre - up * s.radius;
        let at = sphere.lerp(crown_at, tread);
        // The body the tyre stands on, if not the terrain: its surface's motion and material.
        let other = (on != BodyId::WORLD)
            .then(|| sim.body(on))
            .flatten()
            .map(|b| {
                (
                    b.is_dynamic(),
                    b.point_velocity(at),
                    b.collider.as_ref().map(|c| c.material),
                )
            });
        let (grip, under) = match other {
            None => (ground.grip(at.x, at.z), DVec3::ZERO),
            // On a body: its own material's friction, firm, and slip measured against its
            // surface, so a tyre on a moving platform reads the platform's motion, not its own.
            Some((_, vel, material)) => (
                Grip {
                    // A tyre's own collider is frictionless (its grip is this model), so tyre
                    // on tyre grips as rubber on rubber.
                    grip: material.map_or(0.6, |m| {
                        if m == crate::rig::TYRE {
                            1.0
                        } else {
                            m.static_friction
                        }
                    }),
                    firmness: 1.0,
                    rolling: 0.015,
                },
                vel,
            ),
        };
        let patch = hub + spin.cross(at - centre) - under;
        let rolling = (hub - under).dot(ahead).abs();
        let slip = (patch.dot(ahead), patch.dot(side));
        // The patch spring follows the slip, relaxing as the tyre rolls on.
        let rate = rolling / s.relaxation;
        self.deflection = if rate > 1e-3 {
            let decay = (-rate * dt).exp();
            let settled = (slip.0 / rate, slip.1 / rate);
            (
                settled.0 + (self.deflection.0 - settled.0) * decay,
                settled.1 + (self.deflection.1 - settled.1) * decay,
            )
        } else {
            (
                self.deflection.0 + slip.0 * dt,
                self.deflection.1 + slip.1 * dt,
            )
        };
        let k = (
            s.driving * grip.firmness * load / s.relaxation,
            s.cornering * grip.firmness * load / s.relaxation,
        );
        let lean = (-axle.dot(up)).clamp(-1.0, 1.0).asin();
        let crawl = 1.0 - (rolling / 2.0).min(1.0);
        let carcass = CARCASS_DAMPING * load * crawl;
        // The spring's pull is applied for a whole step from where it stood, a step behind the
        // wheel, which feeds a crawling wheel energy unless it is damped by at least its
        // stiffness times the step (with less, a wreck's wheels drove it round for good). Like
        // the carcass's, it fades out by 2 m/s, where relaxation damps the patch.
        let damping = (carcass.max(k.0 * dt * crawl), carcass.max(k.1 * dt * crawl));
        let pull = (
            -k.0 * self.deflection.0 - slip.0 * damping.0,
            -k.1 * self.deflection.1 - slip.1 * damping.1,
        );
        // Camber thrust is the tread rolling on its cone: a wheel leaned onto its sidewall gets
        // none. (Without that fade a wreck's wheel lying near flat pushed itself sideways with
        // about its whole load and drove the wreck round for good.)
        let camber = s.camber * grip.firmness.min(1.0) * load * lean * tread;
        let mut force = (pull.0, pull.1 + camber);
        // Braking (the pull against the way the hub goes), the tyre may hold more.
        let long = if force.0 * (hub - under).dot(ahead) < 0.0 {
            s.braking
        } else {
            1.0
        };
        // Beyond what grip allows the patch slides, and holds no more pull; past the peak the
        // further it slides the less (`SLIDING`). Rolling steadily the patch pulls its
        // stiffness times the ground's firmness and the load for each unit of slip over the
        // rolling speed, so it reaches the most the ground and the load allow at this slip
        // speed, along and across: past that ellipse it slides by how far its slip runs on.
        let held = s.most(grip.grip, load);
        let stiff = (grip.firmness * load).max(1e-9);
        let peak = (
            held * long / (s.driving * stiff).max(1e-9) * rolling,
            held / (s.cornering * stiff).max(1e-9) * rolling,
        );
        let over = (slip.0 / peak.0.max(1e-9)).hypot(slip.1 / peak.1.max(1e-9));
        let slid = slip.0.hypot(slip.1) * (1.0 - 1.0 / over.max(1.0));
        let fall = (1.0 - SLIDING) * grip.firmness.clamp(0.0, 1.0);
        let most = held * (1.0 - fall * (1.0 - (-slid / FALL).exp()));
        let size = (force.0 / long).hypot(force.1);
        let sliding = size > most;
        if sliding {
            let scale = most / size;
            force = (force.0 * scale, force.1 * scale);
            self.deflection = (-force.0 / k.0.max(1.0), -(force.1 - camber) / k.1.max(1.0));
        }
        let aligning = if sliding {
            0.0
        } else {
            PNEUMATIC_TRAIL * pull.1
        };
        // The ground pushes at the tread, not under the hub where the sphere touches.
        // That is the round crown's, so it goes as the tread runs out onto the sidewall, as
        // camber thrust does; standing or rolling alike. (Kept whole there, it fed a wreck's
        // wheel lying on its sidewall energy and drove the wreck round.)
        let moment = (at - sphere).cross(up * load) * tread + up * aligning;
        // The rut is soft ground ploughed by whatever slides through it, sidewall or tread, so
        // it does not fade with the tread; it only ever pushes against the slip.
        let rut = rut(grip.firmness, load, slip.1, rolling);
        let pull = ahead * force.0 + side * (force.1 + rut);
        // Rolling resistance is about the same force at any speed; it fades out only at a crawl,
        // so it never pushes a stopped wheel back. (Faded over 1 m/s, a wreck on its wheels
        // crept for good.)
        let drag =
            -ahead * grip.rolling * load * ((hub - under).dot(ahead) / CRAWL).clamp(-1.0, 1.0);
        sim.apply_torque(self.rim, moment)?;
        sim.apply_force(self.rim, pull, at)?;
        sim.apply_force(self.rim, drag, centre)?;
        // A body under the tyre takes the same pull the other way: driving onto a loose box
        // pushes the box back.
        if other.is_some_and(|(dynamic, ..)| dynamic) {
            // Each force's reaction acts where the force does, so no moment is left over.
            sim.apply_torque(on, -moment)?;
            sim.apply_force(on, -pull, at)?;
            sim.apply_force(on, -drag, centre)?;
        }
        self.contact = Some(Contact {
            point: at,
            normal: up,
            slip: ahead * slip.0 + side * slip.1,
            load,
            grip,
            sliding,
            on,
        });
        Ok(())
    }
}
