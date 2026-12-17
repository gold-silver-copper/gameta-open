//! The rider and driver: an 11-body ragdoll (pelvis, torso, head, upper arms, forearms, thighs,
//! shins with boots) whose joints carry muscles, springs inside the solver that hold the pose it
//! was built in, plus a lean. Its hands and feet hold the vehicle by joints that break past a
//! grip force, so in a crash the body tears loose when the forces say so, and on a bump it stays.
//! Masses and sizes are an 80 kg adult's (ported from vectorcraft).

use xpbd::{
    BodyId, Collider, DQuat, DVec3, Error, Filter, JointId, JointKind, Material, Shape, Sim,
};

use crate::body::Frame;
use crate::body::{
    BONES, Bone, FOREARM, HEAD_UP, HIP, Joints, Person, SHIN, SHOULDER, SHOULDER_DOWN, SPINE_UP,
    Skeleton, Strength, THIGH, TRUNK, UPPER_ARM, inertia, two_bone,
};
use crate::look::Look;
use crate::look::person;
use crate::rig::{RIDER, Rig, SEAT, SITTING};

const SKIN: Material = Material {
    static_friction: 0.7,
    dynamic_friction: 0.6,
    restitution: 0.05,
};

/// Muscles: (stiffness N·m/rad, most torque N·m, and the turning inertia they carry, kg·m²,
/// for their damping; 0 for just the limb beyond them).
///
/// The arms pull towards the pose, the hands where the vehicle says they hold (the bike's bars
/// where the rider steers them), so on the bars they are the steering's steadiness: at 250
/// N·m/rad the bars hardly turn under the balance controller's most torque and the bike
/// over-leans in a turn; at 40 the bars bang between the controller's limits at about 4 Hz.
/// Half of vectorcraft's strength rides straight and settles a turn at the lean asked
/// (measured on flat ground, 10 m/s, when the arms held the bars where they were built).
///
/// Standing, the legs carry the body: about 70 kg on a 0.2 m lever at the knee and hip, damped
/// for that, so a landing sinks into them and they do not spring the rider off the pegs.
/// Sitting, the seat carries it, and they are damped for the leg alone.
const MUSCLES: Joints<(f64, f64, f64)> = Joints {
    spine: (1800.0, 500.0, 0.0),
    neck: (120.0, 60.0, 0.0),
    shoulders: (125.0, 120.0, 0.0),
    elbows: (150.0, 160.0, 0.0),
    hips: (1200.0, 400.0, 3.0),
    knees: (2500.0, 600.0, 3.0),
};

/// The muscle across the joint `bone` hangs from: its strength seated, damped for the bone
/// beyond it (critically, for its turning inertia), and its damping standing, when it also
/// carries what the table says.
fn muscle(bone: Bone) -> (Strength, f64) {
    let (stiffness, most, carried) = MUSCLES.of(bone);
    let i = inertia(bone.segment()).max_element().min(2.0);
    let strength = Strength {
        stiffness,
        most,
        damping: 2.0 * (stiffness * i).sqrt(),
    };
    (strength, 2.0 * (stiffness * i.max(carried)).sqrt())
}

/// The pull, beyond `FOOT_HOOK`, a boot must gather to leave its peg (N·s): enough to move
/// a 5 kg shin away at 1.2 m/s, which the knee and hip cannot pull back at once. (At 2 N·s
/// one 3 ms solver spike at a front wheel's touchdown lifted a boot.)
const LIFT: f64 = 6.0;
/// How far a boot must have got from its peg (m) before it can land back on it, so a boot
/// that came off does not hook on again in the same breath; and how near it must come back to
/// stand on it again: a leg held by its muscles hangs a few centimetres short of the peg under
/// its own weight, and one just lifted off is back on as soon as it has been clear.
const BOOT_CLEAR: f64 = 0.04;
const BOOT_LAND: f64 = 0.1;
/// The most a peg may pull a boot down onto it (N): what a knurled peg's teeth hold.
const FOOT_HOOK: f64 = 400.0;
/// What a thrown body's muscles keep of their strength: it braces, but goes with the fall.
const THROWN: f64 = 0.25;

/// Where the rider is put: pelvis centre, the trunk's direction up from it, the body's right,
/// its forward, and where the palms and the balls of the feet go. All in vehicle-local terms.
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    pub pelvis: DVec3,
    pub trunk: DVec3,
    pub right: DVec3,
    pub forward: DVec3,
    pub hands: [DVec3; 2],
    pub feet: [DVec3; 2],
}

/// What each hand and foot holds, and how hard before it lets go (N).
#[derive(Debug, Clone, Copy)]
pub struct Holds {
    pub hands: BodyId,
    pub feet: BodyId,
    pub hand_grip: f64,
    pub foot_grip: f64,
}

/// How the rider holds itself, each step: the muscles pull the body towards the pose this
/// asks for, and the hands and feet on the vehicle and the forces of riding decide how far it
/// gets.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stance {
    /// The trunk pitched forward (rad; back is negative).
    pub lean: f64,
    /// 0 sitting, 1 standing on the pegs.
    pub rise: f64,
    /// The pelvis moved towards the vehicle's right (m): over the right peg, weighting it.
    pub side: f64,
    /// Each boot (left, right) taken off its peg and put down beside the vehicle, to dab.
    pub dab: [bool; 2],
    /// Where the hands reach for (vehicle-local), if not where they were built: the bars or
    /// wheel turned to where the rider is steering them.
    pub hands: Option<[DVec3; 2]>,
}

/// Where a dabbing boot reaches for, from its peg (m, vehicle-local, for the right side): a
/// little out, below the ground and a little forward. Seated on a tall enduro the leg cannot
/// reach the ground beside an upright bike, so it straightens and the boot meets the ground as
/// the bike leans a little onto it.
const DAB: DVec3 = DVec3::new(0.15, -0.65, -0.1);

/// Standing: how far the pelvis rises and comes forward over the pegs (m), and how much more
/// the trunk pitches forward, chest over the bars (rad).
const STAND_UP: f64 = 0.24;
const STAND_FORWARD: f64 = 0.08;
const STAND_PITCH: f64 = 0.25;

/// A rider: the bodies, their muscles, and the joints holding the vehicle.
#[derive(Debug, Clone)]
pub struct Rider {
    pub pelvis: BodyId,
    pub torso: BodyId,
    pub head: BodyId,
    /// Every body of it, in `Bone` order.
    pub bodies: [BodyId; BONES],
    /// The body, its muscles and the frames it was built in.
    person: Person,
    /// The pose it was built in, and the trunk's direction then.
    pose: Pose,
    trunk: DVec3,
    /// Hands, then feet; None once let go.
    pub holds: [Option<JointId>; 4],
    /// What the feet stand on, and its up in its own frame: a foot rests on it, so the joint
    /// may push the boot up but not pull it down.
    stand: (BodyId, DVec3),
    /// Each boot's spot on its peg, in the peg's body and in the shin, and the grip force.
    pegs: [Option<(DVec3, BodyId, DVec3)>; 2],
    /// Whether each boot, once off its peg, has been seen clear of it: only then can it land
    /// back on it.
    clear: [bool; 2],
    /// Each boot's gathered pull off its peg (N·s).
    pull: [f64; 2],
    foot_grip: f64,
    /// The forearms, whose hands hold, and how hard the hands grip (N).
    forearms: [BodyId; 2],
    hand_grip: f64,
    pub thrown: bool,
    /// Harness straps holding the body in, if it wears one: while any holds, it is not thrown.
    pub harness: Vec<xpbd::BeamId>,
}

/// Where every joint of a rider in `pose` with its trunk along `trunk` is: the arms and legs
/// reach from the shoulders and hips to the hands and feet, bending the way limbs bend (a
/// limb out of reach points straight at its hand or foot).
fn solve(pose: &Pose, trunk: DVec3) -> Skeleton {
    let p = pose.pelvis;
    let x = pose.right.normalize_or(DVec3::X);
    let top = p + trunk * TRUNK;
    let mut sk = Skeleton {
        pelvis: p,
        right: x,
        forward: pose.forward,
        spine: p + trunk * SPINE_UP,
        chest: top,
        head: top + trunk * HEAD_UP,
        shoulders: [p; 2],
        elbows: [p; 2],
        palms: [p; 2],
        hips: [p; 2],
        knees: [p; 2],
        feet: [p; 2],
    };
    for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
        let shoulder = top - trunk * SHOULDER_DOWN + x * (s * SHOULDER);
        let hand = pose.hands.get(i).copied().unwrap_or(shoulder);
        let pole = (x * s * 0.6 - pose.forward * 0.3 - trunk * 0.5).normalize_or(DVec3::NEG_Y);
        let elbow = two_bone(shoulder, hand, UPPER_ARM.length, FOREARM.length, pole);
        let wrist = elbow + (hand - elbow).normalize_or(DVec3::NEG_Y) * FOREARM.length;
        let hip = p + x * (s * HIP);
        let foot = pose.feet.get(i).copied().unwrap_or(hip);
        let knee = two_bone(
            hip,
            foot,
            THIGH.length,
            SHIN.length,
            pose.forward + x * s * 0.1,
        );
        let ankle = knee + (foot - knee).normalize_or(DVec3::NEG_Y) * SHIN.length;
        sk.set_side(i, [shoulder, elbow, wrist, hip, knee, ankle]);
    }
    sk
}

impl Rider {
    /// Builds the rider in `pose` (vehicle-local) holding `holds`; the pelvis rests on whatever
    /// seat collider the vehicle gives it.
    pub fn build(rig: &mut Rig, pose: Pose, holds: Holds) -> Result<Rider, Error> {
        // In the vehicle's own group: the rider never collides with its own vehicle, only
        // sits on its seat (whose group is 0, and which only the pelvis's layer touches).
        let filter = Filter {
            layer: RIDER,
            mask: u32::MAX,
            group: rig.group,
        };
        let x = pose.right.normalize_or(DVec3::X);
        // Lean the trunk forward until the arms reach the bars (at 97% of their length).
        let reach = (UPPER_ARM.length + FOREARM.length) * 0.97;
        let mut trunk = pose.trunk.normalize_or(DVec3::Y);
        for _ in 0..20 {
            let top = pose.pelvis + trunk * TRUNK;
            let far = pose
                .hands
                .iter()
                .zip([-1.0, 1.0])
                .map(|(h, s)| h.distance(top - trunk * SHOULDER_DOWN + x * (s * SHOULDER)))
                .fold(0.0, f64::max);
            if far <= reach {
                break;
            }
            trunk = (DQuat::from_axis_angle(x, -0.08) * trunk).normalize();
        }
        let sk = solve(&pose, trunk);
        // Only the pelvis sits on the seat.
        let sitting = Filter {
            layer: RIDER | SITTING,
            ..filter
        };
        let place = Frame {
            at: rig.at,
            turn: rig.turn,
        };
        let person = Person::build(
            rig.sim,
            place,
            &sk,
            |bone, shape| {
                let filter = if bone == Bone::Pelvis {
                    sitting
                } else {
                    filter
                };
                Collider::new(shape, SKIN).with_filter(filter)
            },
            |bone| muscle(bone).0,
        )?;
        rig.bodies.extend(person.bones);
        let [
            pelvis,
            torso,
            head,
            _,
            fore_l,
            _,
            fore_r,
            _,
            shin_l,
            _,
            shin_r,
        ] = person.bones;
        let mut holds_at = [None; 4];
        let mut pegs = [None; 2];
        for (i, (fore, shin)) in [(fore_l, shin_l), (fore_r, shin_r)].into_iter().enumerate() {
            let get = |a: &[DVec3; 2]| a.get(i).copied().unwrap_or(sk.pelvis);
            // Like the boots, a hand's hold is broken by what tears it off (`update`), not by
            // the push of the arm onto the bar.
            let grip = rig.joint(
                holds.hands,
                fore,
                get(&sk.palms),
                DVec3::X,
                JointKind::ball(),
            )?;
            // A boot pressed onto its peg never breaks this joint; what tears it off is worked
            // out each step (`update`).
            let ankle = get(&sk.feet);
            let peg = rig.joint(holds.feet, shin, ankle, DVec3::X, JointKind::ball())?;
            if let (Some(b), Some(sh), Some(slot)) = (
                rig.sim.body(holds.feet),
                rig.sim.body(shin),
                pegs.get_mut(i),
            ) {
                let w = rig.world(ankle);
                *slot = Some((b.local_point(w), shin, sh.local_point(w)));
            }
            if let Some(h) = holds_at.get_mut(i) {
                *h = Some(grip);
            }
            if let Some(h) = holds_at.get_mut(2 + i) {
                *h = Some(peg);
            }
        }
        dress(rig, &sk, person.bones);
        let stand = (
            holds.feet,
            rig.sim
                .body(holds.feet)
                .map_or(DVec3::Y, |b| b.rotation.inverse() * rig.dir(DVec3::Y)),
        );
        let mut rider = Rider {
            pelvis,
            torso,
            head,
            bodies: person.bones,
            person,
            pose,
            trunk,
            holds: holds_at,
            stand,
            pegs,
            clear: [false; 2],
            pull: [0.0; 2],
            foot_grip: holds.foot_grip,
            forearms: [fore_l, fore_r],
            hand_grip: holds.hand_grip,
            thrown: false,
            harness: Vec::new(),
        };
        rider.tense(rig.sim, Stance::default(), 1.0)?;
        Ok(rider)
    }

    /// Sets every muscle to pull towards the pose `stance` asks for, at `strength` of full:
    /// each joint's target is how its two bones turn from the built pose to that one.
    fn tense(&mut self, sim: &mut Sim, stance: Stance, strength: f64) -> Result<(), Error> {
        let x = self.pose.right.normalize_or(DVec3::X);
        let up = x.cross(self.pose.forward).normalize_or(DVec3::Y);
        let mut feet = self.pose.feet;
        for ((foot, down), s) in feet.iter_mut().zip(stance.dab).zip([-1.0, 1.0]) {
            if down {
                *foot += x * (s * DAB.x) + up * DAB.y - self.pose.forward * DAB.z;
            }
        }
        let pose = Pose {
            pelvis: self.pose.pelvis
                + up * (stance.rise * STAND_UP)
                + self.pose.forward * (stance.rise * STAND_FORWARD)
                + x * stance.side,
            feet,
            hands: stance.hands.unwrap_or(self.pose.hands),
            ..self.pose
        };
        let pitch = stance.lean + stance.rise * STAND_PITCH;
        let trunk = (DQuat::from_axis_angle(x, -pitch) * self.trunk).normalize();
        let rise = stance.rise.clamp(0.0, 1.0);
        self.person.aim(sim, &solve(&pose, trunk), |m| {
            let bone = Bone::ALL.get(m.bones.1).copied().unwrap_or(Bone::Torso);
            let (sitting, standing) = muscle(bone);
            let damping = sitting.damping + (standing - sitting.damping) * rise;
            Some(Strength { damping, ..sitting }.drive(strength))
        })
    }

    /// Each step: notices holds that broke, and holds the body as `stance` asks. Once both
    /// hands and both feet have let go, and no harness strap holds, the rider is thrown, and
    /// the muscles slacken.
    pub fn update(&mut self, sim: &mut Sim, stance: Stance, dt: f64) -> Result<(), Error> {
        // A boot lifts off its peg or pedal once the peg would have to pull it down for long
        // enough to move it.
        let up = sim
            .body(self.stand.0)
            .map_or(DVec3::Y, |b| b.rotation * self.stand.1);
        for h in &mut self.holds {
            if h.is_some_and(|j| sim.joint(j).is_none()) {
                *h = None;
            }
        }
        // A hand is torn off the bar by what pulls it or shoves it across, past the grip and
        // what the press holds by friction; pushed back up the arm onto the bar it holds however
        // hard: the palm and the arm's bones take it, landing nose first.
        for (h, arm) in self.holds.iter_mut().zip(self.forearms) {
            let (Some(j), Some(fore)) = (*h, sim.body(arm)) else {
                continue;
            };
            let up_arm = fore.rotation * DVec3::NEG_Y;
            let force = sim.joint(j).map_or(DVec3::ZERO, |j| j.force());
            if torn(force, up_arm, self.hand_grip) {
                sim.remove_joint(j);
                *h = None;
            }
        }
        for ((((h, peg), clear), pull), dab) in self
            .holds
            .iter_mut()
            .skip(2)
            .zip(self.pegs)
            .zip(&mut self.clear)
            .zip(&mut self.pull)
            .zip(stance.dab)
        {
            let Some((on_peg, shin, on_shin)) = peg else {
                continue;
            };
            // A boot put down to dab leaves its peg, and stays off it until it is wanted back.
            if let Some(j) = h.filter(|_| dab) {
                sim.remove_joint(j);
                *h = None;
                *clear = false;
                *pull = 0.0;
                continue;
            }
            if let Some(j) = *h {
                // A boot is torn off its peg by what pulls it or shoves it across, past the
                // grip and what the peg's teeth hold by friction (about the push, on knurled
                // steel); pressed down onto the peg it holds however hard: landing a jump, the
                // legs take it all.
                let force = sim.joint(j).map_or(DVec3::ZERO, |j| j.force());
                if torn(force, up, self.foot_grip) {
                    sim.remove_joint(j);
                    *h = None;
                    *clear = false;
                    *pull = 0.0;
                    continue;
                }
                // The pull beyond what the peg's teeth hold gathers as impulse, and a push
                // spends it (and banks up to as much again): a leg ringing on its peg pulls and
                // pushes by turns and stays.
                let down = sim.joint(j).map_or(0.0, |j| j.force().dot(-up));
                *pull = (*pull + (down - FOOT_HOOK) * dt).max(-LIFT);
                if *pull > LIFT {
                    sim.remove_joint(j);
                    *h = None;
                    *clear = false;
                    *pull = 0.0;
                }
                continue;
            }
            // A boot that has come clear of its peg and lands back on it stands on it again,
            // held where it landed.
            let (Some(stand), Some(leg)) = (sim.body(self.stand.0), sim.body(shin)) else {
                continue;
            };
            let boot = leg.world_point(on_shin);
            let gap = boot.distance(stand.world_point(on_peg));
            *clear |= gap > BOOT_CLEAR;
            if gap < BOOT_LAND && *clear && !self.thrown && !dab {
                let j =
                    sim.add_joint(self.stand.0, shin, boot, DQuat::IDENTITY, JointKind::ball())?;
                *h = Some(j);
                *clear = false;
            }
        }
        let strapped = self.harness.iter().any(|&b| sim.beam(b).is_some());
        if self.holds.iter().all(Option::is_none) && !strapped {
            self.thrown = true;
        }
        if self.thrown {
            self.tense(sim, Stance::default(), THROWN)
        } else {
            self.tense(sim, stance, 1.0)
        }
    }

    /// How far boot `i` (0 left, 1 right) is from its peg (m).
    pub fn boot_gap(&self, sim: &Sim, i: usize) -> Option<f64> {
        let (on_peg, shin, on_shin) = self.pegs.get(i).copied().flatten()?;
        let at = sim.body(self.stand.0)?.world_point(on_peg);
        Some(sim.body(shin)?.world_point(on_shin).distance(at))
    }

    /// Where boot `i` (0 left, 1 right) is: the ball of the foot, in the world.
    pub fn boot(&self, sim: &Sim, i: usize) -> Option<DVec3> {
        let (_, shin, on_shin) = self.pegs.get(i).copied().flatten()?;
        Some(sim.body(shin)?.world_point(on_shin))
    }

    /// Whether both hands still hold the bars or wheel.
    pub fn steering(&self) -> bool {
        self.holds.iter().take(2).all(Option::is_some)
    }
}

/// Whether a hold carrying `force` (on the hand or boot) is torn off: what pulls it or shoves
/// it across must pass the `grip` and what the press along `press` (the way the hold is pushed
/// home, unit) holds by friction, about as much again as the press.
fn torn(force: DVec3, press: DVec3, grip: f64) -> bool {
    let push = force.dot(press).max(0.0);
    (force - press * push).length() > grip + push
}

/// Dresses a ragdoll built with its joints at `sk` (vehicle-local) and its bodies `bones` (in
/// `person::Bone` order): the person's figure, each bone carrying it from the rest pose to
/// where that bone was built.
fn dress(rig: &mut Rig, sk: &Skeleton, bones: [BodyId; BONES]) {
    let figure = person::figure();
    let rest = Skeleton::rest().frames();
    let built = sk.frames();
    let placed = Frame {
        at: rig.at,
        turn: rig.turn,
    };
    let bones = bones
        .iter()
        .zip(rest.iter().zip(&built))
        .filter_map(|(id, (r, b))| {
            let body = rig.sim.body(*id)?;
            let body = Frame {
                at: body.position,
                turn: body.rotation,
            };
            // Rest space to the built bone, then into the body's own frame.
            let place = body.inverse().after(&placed.after(&b.after(&r.inverse())));
            Some((*id, place))
        })
        .collect::<Vec<_>>();
    if bones.len() == BONES {
        rig.looks.push(Look::Blended {
            bones,
            mesh: figure.mesh,
            weights: figure.weights,
        });
    }
}

/// The seat: a box only riders sit on, on its own body beamed into the frame by the caller.
pub fn seat_collider(half: DVec3) -> Result<Collider, Error> {
    Ok(
        Collider::new(Shape::cuboid(half)?, Material::new(0.8, 0.7, 0.0))
            // Group 0, so the rider (in the vehicle's group) still sits on it.
            .with_filter(Filter {
                layer: SEAT,
                mask: SITTING,
                group: 0,
            }),
    )
}
