//! The dirt bike: a 450 cc enduro, 142 kg wet, with an 80 kg rider (geometry and tuning ported
//! from vectorcraft). Vehicle-local axes: x right, y up, forward -z; the origin is on the ground
//! midway between the axles, laden at sag.
//!
//! The frame is 20 heavy nodes (tank, spars, cradle, pivot plates, subframe) in a triangulated
//! web of plastic beams. Three rigid parts sit in it on bracket beams: the steering head, the
//! engine (which carries the swingarm pivot, the countershaft and the pegs) and the seat. The
//! fork's crown and bars turn in the head on a hinge; the stanchions hang from the crown by weld
//! beams, so a hard hit bends the fork for good and the bike then steers off line; the sliders
//! run on the stanchions on a sprung prismatic joint. The swingarm pivots on the engine, sprung
//! by its hinge's drive. The chain pulls the rear sprocket towards the countershaft, so it also
//! lifts the swingarm under power, as a real chain does.

use xpbd::{BodyId, Collider, DQuat, DVec3, Drive, Error, Give, JointId, JointKind, Shape, Sim};

use crate::engine::{Engine, Spec};
use crate::look::bike::{self, Carriers};
use crate::rider::{Holds, Pose, Rider, Stance, seat_collider};
use crate::rig::{Member, Rig, STEEL, VEHICLE};
use crate::suspension::{Curves, Damper, Strut};
use crate::tyre::{CORNERING, DRIVING, RELAXATION, ROUND_CAMBER, TyreSpec};
use crate::wheel::{Wheel, WheelSpec};
use crate::{Controls, Ground, smooth};

/// Each wheel's tyre tread radius, crown radius and width, and the rim's bead seat radius.
pub(crate) const FRONT_WHEEL: (f64, f64, f64, f64) = (0.345, 0.045, 0.09, 0.2667);
pub(crate) const REAR_WHEEL: (f64, f64, f64, f64) = (0.335, 0.065, 0.12, 0.2286);
pub const REAR_AXLE: DVec3 = DVec3::new(0.0, REAR_WHEEL.0, 0.74);
pub const FRONT_AXLE: DVec3 = DVec3::new(0.0, FRONT_WHEEL.0, -0.74);
const WHEELBASE: f64 = 1.48;
pub const PIVOT: DVec3 = DVec3::new(0.0, 0.47, 0.15);
/// The top of the head tube, and the steering axis up it: 27° rake, 115 mm trail.
pub(crate) const HEAD_TOP: DVec3 = DVec3::new(0.0, 1.0, -0.3455);
const RAKE: f64 = 0.471;
const HEAD_LENGTH: f64 = 0.2;
const MAX_STEER: f64 = 0.6;
/// How fast the rider's asked-for lean moves (rad/s): full lean one way to full lean the other
/// in about half a second, a quick flick on a dirt bike.
const LEAN_RATE: f64 = 2.5;
/// The balance's gains: N·m on the bars per radian of lean off the lean asked for, and per
/// rad/s of lean rate, below 12 m/s.
const BALANCE: (f64, f64) = (600.0, 240.0);
/// How long the rider takes to feel the bike's roll (s): through hands, feet and seat, not
/// the frame's every shiver. Read straight off the frame, a rider standing on the pegs swaying
/// at a few hertz set the bars banging between their limits.
const FEEL_ROLL: f64 = 0.02;
/// The chain runs on the left, from the countershaft (on the engine) to the rear sprocket.
const CHAIN_X: f64 = -0.085;
pub(crate) const COUNTERSHAFT: DVec3 = DVec3::new(CHAIN_X, 0.45, 0.07);
pub(crate) const SPROCKETS: (f64, f64) = (0.03285, 0.12633);
pub(crate) const ENGINE_AT: DVec3 = DVec3::new(0.0, 0.45, -0.07);
pub(crate) const GRIPS: [DVec3; 2] = [
    DVec3::new(-0.3425, 1.24, -0.245),
    DVec3::new(0.3425, 1.24, -0.245),
];
pub(crate) const PEGS: [DVec3; 2] = [DVec3::new(-0.2, 0.48, 0.24), DVec3::new(0.2, 0.48, 0.24)];
pub(crate) const SEAT: (DVec3, DVec3) = (DVec3::new(0.0, 0.81, 0.32), DVec3::new(0.14, 0.05, 0.31));
/// Air drag: ½·ρ·Cd·A (N per (m/s)²).
const DRAG: f64 = 0.5 * 1.2 * 0.7;
/// The most the rider's hands turn the bars with (N·m), and how long the arms take to follow
/// the bars where they are steered (s): stiff against a jolt, they give to a turn the rider
/// means. Held where the bars were built, the arms were a spring pulling them straight that
/// took most of the hands' push at 0.3 rad, so at a crawl the bars stopped short of the lock
/// and the bike fell out of a slow full-lock turn.
const HANDS: f64 = 80.0;
const ARMS_FOLLOW: f64 = 0.3;
/// The steering damper (N·m·s/rad) and the brakes' most torque (N·m).
const STEER_DAMPER: f64 = 40.0;
const BRAKES: (f64, f64) = (520.0, 260.0);
/// Brake squeeze rates on and off (1/s).
const SQUEEZE: (f64, f64) = (7.0, 20.0);
/// The tip-over switch kills the engine past this lean (rad) held this long (s).
const TIP_OVER: (f64, f64) = (1.2, 0.5);
/// A foot put down at walking pace: how stiffly and how damped it holds the bike up against
/// lean (N·m per rad, N·m·s per rad), and the most a leg pushing on the ground holds (N·m):
/// about 13° of lean with the rider aboard, so a bike leaning further still goes over.
const FOOT_DOWN: (f64, f64, f64) = (3000.0, 1300.0, 400.0);
/// The rider stands between these speeds of the wheels working in their travel (m/s), as
/// remembered over ROUGH_MEMORY (s), gets up or sits down at no more than STAND_RATE (per s),
/// and moves the pelvis this far over the outside peg in a full turn (m).
const STAND_ROUGH: (f64, f64) = (0.12, 0.4);
const ROUGH_MEMORY: f64 = 0.6;
const STAND_RATE: f64 = 3.0;
/// How long after touching down the rider stays up as it was in the air (s): the landing.
const LANDING: f64 = 0.25;
const OUTSIDE_PEG: f64 = 0.06;
/// Below the first speed (m/s) the rider puts a foot down; above the second it is back on its
/// peg. What the planted foot holds is `FOOT_DOWN`.
pub const DAB_SPEEDS: (f64, f64) = (1.8, 3.0);
/// A dabbing boot whose ball is this near the ground (m) stands on it: the sole and toes
/// reach below the ball of the foot the leg is solved to.
const BOOT_REACH: f64 = 0.12;

pub static ENGINE: Spec = Spec {
    idle: 1700.0,
    limit: 10_500.0,
    stall: 700.0,
    peak_torque: 47.0,
    peak_revs: 7000.0,
    engine_braking: 1.6,
    crank_inertia: 0.02,
    clutch_most: 110.0,
    clutch_closes: (2200.0, 6000.0),
    gears: &[2.4, 1.8, 1.45, 1.19, 1.0, 0.88],
    reverse: None,
    drive: 2.9 * 50.0 / 13.0,
    wheels_inertia: 0.8,
    shift_up_hard: 9800.0,
    shift_up_easy: 6500.0,
    shift_down: 3200.0,
    cylinders: 1.0,
};

/// The rider's and bike's weight shares on each end (N), for the springs' preload at sag.
const LADEN: f64 = 222.0 * 9.81;
pub(crate) const FORK: Curves = Curves {
    travel: 0.30,
    sag: 0.09,
    load: 0.47 * LADEN * 0.891,
    rate: 7500.0,
    rising: 0.7,
    lateness: 5,
    compression: Damper {
        slow: 900.0,
        knee: 0.35,
        fast: 380.0,
    },
    rebound: Damper {
        slow: 1500.0,
        knee: 0.4,
        fast: 500.0,
    },
};
const SHOCK: Curves = Curves {
    travel: 0.30,
    sag: 0.10,
    load: 0.53 * LADEN,
    rate: 7500.0,
    rising: 0.45,
    lateness: 3,
    compression: Damper {
        slow: 1000.0,
        knee: 0.35,
        fast: 420.0,
    },
    rebound: Damper {
        slow: 1700.0,
        knee: 0.4,
        fast: 550.0,
    },
};

const FRAME: Member = Member {
    yield_force: 30_000.0,
    break_strain: 0.25,
    damping: 200.0,
};
const MOUNTS: Member = Member {
    yield_force: 20_000.0,
    break_strain: 0.15,
    damping: 200.0,
};
/// The steering head's gussets: twice the other mounts, so in a frontal hit the fork bends
/// before the head tube tears out of the frame, as on a real bike.
const HEAD: Member = Member {
    yield_force: 40_000.0,
    break_strain: 0.15,
    damping: 200.0,
};
/// The stanchions in the crowns, bending for good (N·m) and tearing out (rad).
const FORK_LEGS: (f64, f64) = (4500.0, 1.2);
/// The swingarm on its pivot, across and about its length: a bend twists the rear wheel out of
/// line with the front, and the bike crabs.
const SWINGARM: (f64, f64) = (5000.0, 0.8);
/// The number plate with its headlight on the crown, the rear fender with its tail light
/// behind the seat, and the exhaust off the cylinder: their brackets bend for good (N·m) and
/// snap (rad). Strong enough that tipping over at a standstill bends the plate only about 2°:
/// at a third of this, a tip-over bent it 16° and the bent parts made the bike pull.
const PLATE: (f64, f64) = (600.0, 0.5);
const FENDER: (f64, f64) = (400.0, 0.5);
const EXHAUST: (f64, f64) = (1200.0, 0.4);
/// Twelve spokes standing for 36: each flows at three spokes' strength. They must carry a locked
/// clutch's torque in first gear (about 3 kN·m) without yielding.
const SPOKE: Member = Member {
    yield_force: 20_000.0,
    break_strain: 0.08,
    damping: 20.0,
};

/// A motorcycle tyre's carcass pressed by a rail or a wall: narrower and lighter loaded than a
/// car's, it gives about 2.5 cm under 15 kN.
const SIDEWALL: Give = Give {
    stiffness: 0.6e6,
    damping: 600.0,
};

fn wheel((radius, crown, width, bead): (f64, f64, f64, f64), mass: f64, axial: f64) -> WheelSpec {
    WheelSpec {
        tyre: TyreSpec {
            radius,
            crown,
            camber: ROUND_CAMBER,
            width,
            cornering: CORNERING,
            driving: DRIVING,
            relaxation: RELAXATION,
            grip: 1.0,
            load_response: 1.0,
            rated_load: 1.0,
            braking: 1.0,
            sidewall: SIDEWALL,
        },
        rim_mass: mass - 1.5,
        rim_inertia: (axial, axial / 2.0),
        hub_mass: 1.5,
        rim_radius: bead,
        flange: 0.035,
        flange_half_width: 0.04,
        spokes: 12,
        spoke: SPOKE,
        brake: 0.0,
    }
}

/// The dirt bike and its rider.
#[derive(Debug, Clone)]
pub struct Bike {
    pub nodes: Vec<BodyId>,
    pub head: BodyId,
    pub engine_body: BodyId,
    pub seat: BodyId,
    pub crown: BodyId,
    pub stanchions: BodyId,
    pub slider: BodyId,
    pub swingarm: BodyId,
    pub front: Wheel,
    pub rear: Wheel,
    steering: JointId,
    fork: JointId,
    pivot: JointId,
    fork_strut: Strut,
    shock_strut: Strut,
    /// The steering axis and right, in the head's and engine's own frames.
    axis_local: DVec3,
    right_local: DVec3,
    pub engine: Engine,
    engine_mounts: Vec<xpbd::BeamId>,
    pub rider: Option<Rider>,
    /// The crown's vehicle-local pose as built, for seating a rider later.
    pub(crate) crown_home: (DVec3, DQuat),
    squeeze: (f64, f64),
    hold: f64,
    tipped: f64,
    /// The rider's last torque on the bars (N·m, + right).
    pub hands: f64,
    wanted: f64,
    /// Where the arms hold the bars, + right (rad): at a crawl the angle steered to, faster
    /// where the bars have been lately.
    aim: f64,
    /// How fast the wheels have been working in their travel lately (m/s), the last flight,
    /// and how far up on the pegs the rider is (0 to 1).
    rough: f64,
    flight: Flight,
    rise: f64,
    felt_rate: f64,
    /// The boot put down at a crawl (0 left, 1 right), if any.
    dab: Option<usize>,
}

/// The last flight: how long both wheels were off the ground, and how long they have been back
/// down since. Leaving the ground again while still landing (a bounce) carries on the same
/// flight, so the rider stays up through it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Flight {
    flying: f64,
    landed: f64,
}

impl Flight {
    fn step(&mut self, airborne: bool, dt: f64) {
        if airborne {
            if !self.landing() {
                self.flying = 0.0;
            }
            self.flying += dt;
            self.landed = 0.0;
        } else {
            self.landed += dt;
        }
    }

    /// Whether the wheels came down from a flight less than `LANDING` ago (or are up now).
    fn landing(&self) -> bool {
        self.landed < LANDING
    }

    /// How far up on the pegs the flight asks the rider to be (0 to 1): up in the air, and
    /// through the landing.
    fn stand(&self) -> f64 {
        if self.landing() {
            smooth(0.05, 0.2, self.flying)
        } else {
            0.0
        }
    }
}

/// The most lean the rider asks for on ground of this grip (rad), with margin under what the
/// front tyre holds: at atan(0.85 μ), vectorcraft's, full steer slid the front out and fell on
/// firm ground.
fn most_lean(grip: f64) -> f64 {
    (grip.max(0.05) * 0.65).atan().min(0.8)
}

/// The lean a turn on `steer`'s share of half the lock needs at `speed`, within what the front
/// tyre holds on ground of `grip` (rad, + right).
fn crawl_lean(steer: f64, speed: f64, grip: f64) -> f64 {
    let tightest = (speed * speed * (MAX_STEER / 2.0).tan() / (WHEELBASE * 9.81)).atan();
    steer * most_lean(grip).min(tightest)
}

/// How far the bars are balanced by pushes, as when moving (1), rather than steered to an
/// angle, as at a crawl (0), at `speed` (m/s).
fn crawl_to_moving(speed: f64) -> f64 {
    smooth(1.5, 3.5, speed.abs())
}

pub(crate) fn axis() -> DVec3 {
    DVec3::new(0.0, RAKE.cos(), RAKE.sin())
}

impl Bike {
    pub fn build(rig: &mut Rig) -> Result<Bike, Error> {
        // Frame nodes, each side: (point, mass).
        let side = [
            (DVec3::new(0.07, 0.90, -0.03), 6.0),    // spar by the tank
            (DVec3::new(0.052, 0.965, -0.2), 1.0),   // spar by the head
            (DVec3::new(0.08, 0.78, 0.075), 4.0),    // spar, shock top
            (DVec3::new(0.068, 0.60, 0.12), 4.0),    // pivot plate top
            (DVec3::new(0.05, 0.40, 0.12), 4.0),     // pivot plate foot
            (DVec3::new(0.06, 0.52, -0.285), 3.0),   // down tube, radiators
            (DVec3::new(0.068, 0.335, -0.215), 4.0), // cradle front
            (DVec3::new(0.07, 0.30, 0.05), 3.0),     // cradle under the engine
            (DVec3::new(0.094, 0.825, 0.30), 3.0),   // subframe, airbox
            (DVec3::new(0.075, 0.88, 0.62), 1.5),    // subframe tail
        ];
        let mut nodes = Vec::new();
        for s in [-1.0, 1.0] {
            for &(p, m) in &side {
                let p = DVec3::new(s * p.x, p.y, p.z);
                nodes.push((rig.node(p, m)?, p));
            }
        }
        rig.web(&nodes, 0.6, FRAME)?;

        // The steering head, on brackets off its own axis so it carries the steering's torque.
        let axis = axis();
        let head_foot = HEAD_TOP - axis * HEAD_LENGTH;
        let head_mid = HEAD_TOP - axis * (HEAD_LENGTH / 2.0);
        // The head carries the radiators' and gussets' share of the mass: a light part between a
        // hard hinge and its beams tore loose at coarse substeps and recorded more work than
        // the crash had.
        let head = rig.part(head_mid, DQuat::IDENTITY, 7.0, DVec3::splat(0.03), None)?;
        // Brackets round the tube at both ends, behind it and to either side, so they do not
        // lie in one plane.
        // Behind the tube: forward is -z, so behind is +x crossed with the axis.
        let back = DVec3::X.cross(axis).normalize();
        let brackets: Vec<DVec3> = [HEAD_TOP, head_foot]
            .iter()
            .flat_map(|&p| {
                // Gusset-wide, so they also hold the steering's twist about the axis.
                [
                    p + back * 0.07 + DVec3::X * 0.08,
                    p + back * 0.07 - DVec3::X * 0.08,
                    p - back * 0.05,
                ]
            })
            .collect();
        rig.mount(head, &brackets, &nodes, 3, HEAD)?;
        // Cross braces from the back brackets to the far side's spar and down-tube nodes, so
        // the head does not rock sideways on the narrow frame. Few and chosen: many redundant
        // beams on one light part, all yielding at once, record more work than the crash had.
        // Brackets 0 and 3 are on the right (to the left side's nodes, listed first), 1 and 4
        // on the left; side nodes 1 and 5 are the spar by the head and the down tube.
        let n_side = side.len();
        for (bracket, near) in [(0, 1), (1, 1), (3, 5), (4, 5)] {
            let far = if bracket % 3 == 0 {
                near
            } else {
                n_side + near
            };
            if let (Some(&p), Some(&(id, q))) = (brackets.get(bracket), nodes.get(far)) {
                rig.beam(head, p, id, q, HEAD)?;
            }
        }

        // The engine, a rigid lump carrying pivot, countershaft and pegs.
        let engine_half = DVec3::new(0.12, 0.15, 0.2);
        let engine_body = rig.part(
            ENGINE_AT,
            DQuat::IDENTITY,
            30.0,
            DVec3::new(0.62, 0.54, 0.37),
            Some(
                Collider::new(Shape::cuboid(engine_half)?, STEEL)
                    .with_filter(rig.filter(VEHICLE, u32::MAX)),
            ),
        )?;
        let brackets: Vec<DVec3> = [
            DVec3::new(0.06, 0.58, -0.24),
            DVec3::new(0.06, 0.32, -0.2),
            DVec3::new(0.06, 0.32, 0.1),
            DVec3::new(0.06, 0.58, 0.1),
        ]
        .iter()
        .flat_map(|p| [*p, DVec3::new(-p.x, p.y, p.z)])
        .collect();
        let engine_mounts = rig.mount(engine_body, &brackets, &nodes, 2, MOUNTS)?;

        // The seat: a body only the rider sits on.
        let seat = rig.part(
            SEAT.0,
            DQuat::IDENTITY,
            2.0,
            DVec3::new(0.07, 0.08, 0.02),
            Some(seat_collider(SEAT.1)?),
        )?;
        let (c, h) = SEAT;
        let corners: Vec<DVec3> = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
            .iter()
            .map(|&(sx, sz)| c + DVec3::new(sx * h.x * 0.6, -h.y, sz * h.z * 0.8))
            // and two up at the seat's ends, so the mounts are not all in one plane
            .chain([
                c + DVec3::new(0.0, h.y, -h.z),
                c + DVec3::new(0.0, h.y, h.z),
            ])
            .collect();
        rig.mount(seat, &corners, &nodes, 2, MOUNTS)?;

        // The fork: crown and bars turn in the head; stanchions hang from the crown by welds;
        // sliders run on them.
        let offset = DVec3::new(0.0, 0.0244, -0.0482);
        // The fork's parts collide, as every part that can come off must: torn off at the
        // head, a fork without colliders hung through the ground under its wheel and swung
        // there for good. A leg is a capsule along the fork, the crown a bar across it.
        let filter = rig.filter(VEHICLE, u32::MAX);
        let leg = |half_height: f64| {
            let mut c = Collider::new(
                Shape::Capsule {
                    half_height,
                    radius: 0.03,
                },
                STEEL,
            )
            .with_filter(filter);
            c.rotation = DQuat::from_rotation_x(RAKE);
            c
        };
        let crown = rig.part(
            head_mid + offset,
            DQuat::IDENTITY,
            4.0,
            DVec3::new(0.15, 0.05, 0.15),
            Some(
                Collider::new(Shape::cuboid(DVec3::new(0.11, 0.03, 0.05))?, STEEL)
                    .with_filter(filter),
            ),
        )?;
        let steering = rig.joint(
            head,
            crown,
            head_mid,
            axis,
            JointKind::Hinge {
                limits: Some((-MAX_STEER, MAX_STEER)),
                drive: Some(Drive {
                    stiffness: 0.0,
                    damping: STEER_DAMPER,
                    max_force: 500.0,
                }),
                target: 0.0,
                target_speed: 0.0,
            },
        )?;
        let lower = head_foot - axis * 0.02;
        let stanchion_mid = lower - axis * 0.15;
        let stanchions = rig.part(
            stanchion_mid + offset,
            DQuat::IDENTITY,
            3.0,
            // Two legs 0.2 m apart, 0.6 m long.
            DVec3::new(0.09, 0.03, 0.09),
            Some(leg(0.27)),
        )?;
        // The legs held in the crowns, bending for good just under the lower crown, where a
        // fork folds in a frontal hit.
        let weld = rig.joint(crown, stanchions, lower + offset, axis, JointKind::Fixed)?;
        rig.plastic(weld, FORK_LEGS.0, FORK_LEGS.1)?;
        let slider_at = FRONT_AXLE + axis * 0.18;
        let slider = rig.part(
            slider_at,
            DQuat::IDENTITY,
            4.0,
            DVec3::new(0.04, 0.01, 0.04),
            Some(leg(0.17)),
        )?;
        let fork_strut = Strut {
            curves: FORK,
            arm: 1.0,
            sign: 1.0,
            slider: true,
        };
        let fork = rig.joint(
            stanchions,
            slider,
            slider_at,
            axis,
            fork_strut.kind(0.0, 0.0),
        )?;

        // The swingarm on the engine, sprung by its pivot's drive.
        let reach = REAR_AXLE - PIVOT;
        let shock_strut = Strut {
            curves: SHOCK,
            arm: reach.length(),
            // Which way the pivot turns as the axle rises: for an arm reaching back and down, a
            // turn about +X lowers it, so the sign is negative.
            sign: DVec3::X.cross(reach).y.signum(),
            slider: false,
        };
        let swingarm = rig.part(
            (PIVOT + REAR_AXLE) / 2.0,
            DQuat::IDENTITY,
            6.0,
            DVec3::new(0.9, 0.9, 0.3),
            Some(
                Collider::new(Shape::cuboid(DVec3::new(0.09, 0.03, 0.3))?, STEEL)
                    .with_filter(rig.filter(VEHICLE, u32::MAX)),
            ),
        )?;
        let pivot = rig.joint(
            engine_body,
            swingarm,
            PIVOT,
            DVec3::X,
            shock_strut.kind(0.0, 0.0),
        )?;
        rig.plastic(pivot, SWINGARM.0, SWINGARM.1)?;

        let mut front = wheel(FRONT_WHEEL, 8.0, 0.55);
        front.brake = BRAKES.0;
        let mut rear = wheel(REAR_WHEEL, 11.0, 0.8);
        rear.brake = BRAKES.1;
        let front = Wheel::build(rig, slider, FRONT_AXLE, front)?;
        let rear = Wheel::build(rig, swingarm, REAR_AXLE, rear)?;
        // Parts on brackets that bend and then snap: knocked off, they fall away and keep
        // colliding. Each is welded to what holds it by a plastic joint.
        let fore = DVec3::new(0.0, axis.z, -axis.y);
        let ahead = (FRONT_AXLE - HEAD_TOP).dot(fore);
        let plate_at = HEAD_TOP - axis * 0.03 + fore * (ahead + 0.065);
        // Leaning with the fork, as drawn.
        let plate = rig.block(
            plate_at,
            DQuat::from_rotation_arc(DVec3::Y, axis),
            0.7,
            DVec3::new(0.1, 0.13, 0.03),
        )?;
        let weld = rig.joint(
            crown,
            plate,
            HEAD_TOP - axis * 0.1 + fore * ahead,
            axis,
            JointKind::Fixed,
        )?;
        rig.plastic(weld, PLATE.0, PLATE.1)?;
        let fender = rig.block(
            DVec3::new(0.0, 0.92, 0.72),
            DQuat::IDENTITY,
            0.5,
            DVec3::new(0.09, 0.03, 0.27),
        )?;
        let weld = rig.joint(
            seat,
            fender,
            DVec3::new(0.0, 0.86, 0.45),
            DVec3::X,
            JointKind::Fixed,
        )?;
        rig.plastic(weld, FENDER.0, FENDER.1)?;
        let (start, end) = (
            DVec3::new(0.168, 0.735, 0.38),
            DVec3::new(0.178, 0.84, 0.86),
        );
        let line = (end - start).normalize_or(DVec3::Z);
        // A box round the silencer: a loose round one would roll for ever, as the solver has
        // no rolling resistance.
        let exhaust = rig.block(
            (start + end) / 2.0,
            DQuat::from_rotation_arc(DVec3::Y, line),
            4.0,
            DVec3::new(0.045, start.distance(end) / 2.0, 0.045),
        )?;
        // Held at the header and the strap both, so the weld sits between them, at the
        // silencer's middle: its own weight in a landing hardly loads it.
        let weld = rig.joint(
            engine_body,
            exhaust,
            (start + end) / 2.0,
            DVec3::X,
            JointKind::Fixed,
        )?;
        rig.plastic(weld, EXHAUST.0, EXHAUST.1)?;
        bike::dress(
            rig,
            &Carriers {
                frame: nodes.iter().map(|x| x.0).collect(),
                head,
                engine: engine_body,
                seat,
                crown,
                stanchions,
                slider,
                swingarm,
                front: (front.hub, front.rim),
                rear: (rear.hub, rear.rim),
                plate,
                fender,
                exhaust,
            },
        );

        let axis_local = rig
            .sim
            .body(head)
            .map_or(DVec3::Y, |b| b.rotation.inverse() * rig.dir(axis));
        let right_local = rig
            .sim
            .body(engine_body)
            .map_or(DVec3::X, |b| b.rotation.inverse() * rig.dir(DVec3::X));

        let crown_home = rig
            .local_pose(crown)
            .ok_or(Error::NotFinite("crown pose"))?;
        let rider = Bike::seat(rig, crown, crown_home, engine_body)?;

        Ok(Bike {
            nodes: nodes.iter().map(|n| n.0).collect(),
            head,
            engine_body,
            seat,
            crown,
            stanchions,
            slider,
            swingarm,
            front,
            rear,
            steering,
            fork,
            pivot,
            fork_strut,
            shock_strut,
            axis_local,
            right_local,
            engine: Engine::new(&ENGINE),
            engine_mounts,
            rider: Some(rider),
            crown_home,
            squeeze: (0.0, 0.0),
            hold: 0.0,
            tipped: 0.0,
            hands: 0.0,
            wanted: 0.0,
            rough: 0.0,
            flight: Flight::default(),
            rise: 0.0,
            felt_rate: 0.0,
            dab: None,
            aim: 0.0,
        })
    }

    /// Seats a rider: pitched forward, hands on the grips (on the `crown`, which stood at
    /// `crown_home` as built, so the hands find the grips wherever the bars are turned now),
    /// balls of the feet on the pegs (on the `engine`).
    pub fn seat(
        rig: &mut Rig,
        crown: BodyId,
        crown_home: (DVec3, DQuat),
        engine: BodyId,
    ) -> Result<Rider, Error> {
        let (at, rot) = rig
            .local_pose(crown)
            .ok_or(Error::NotFinite("crown pose"))?;
        let moved = rot * crown_home.1.inverse();
        let pitch: f64 = 0.35;
        let pose = Pose {
            pelvis: DVec3::new(0.0, 0.955, 0.34),
            trunk: DVec3::new(0.0, pitch.cos(), -pitch.sin()),
            right: DVec3::X,
            forward: DVec3::NEG_Z,
            hands: GRIPS.map(|g| at + moved * (g - crown_home.0)),
            feet: PEGS,
        };
        let holds = Holds {
            hands: crown,
            feet: engine,
            hand_grip: 1500.0,
            foot_grip: 4000.0,
        };
        Rider::build(rig, pose, holds)
    }

    /// Seats a new rider, who starts sitting with both feet up and nothing yet felt or asked.
    pub(crate) fn ride(&mut self, rider: Rider) {
        self.rider = Some(rider);
        self.hold = 0.0;
        self.wanted = 0.0;
        self.aim = 0.0;
        self.rough = 0.0;
        self.flight = Flight::default();
        self.rise = 0.0;
        self.felt_rate = 0.0;
        self.dab = None;
    }

    /// Turns the bars back to straight ahead, the whole front end turning about the steering
    /// axis: what a rider does first, getting on.
    pub fn straighten(&self, sim: &mut Sim) {
        let (Some(head), Some((angle, _))) =
            (sim.body(self.head), sim.joint_coordinate(self.steering))
        else {
            return;
        };
        let (centre, axis) = (head.position, head.rotation * self.axis_local);
        let turn = DQuat::from_axis_angle(axis.normalize_or(DVec3::Y), -angle);
        let front = [self.crown, self.stanchions, self.slider];
        for id in front.into_iter().chain([self.front.hub, self.front.rim]) {
            if let Some(b) = sim.body_mut(id) {
                b.position = centre + turn * (b.position - centre);
                b.rotation = (turn * b.rotation).normalize();
                b.angular_velocity = DVec3::ZERO;
            }
        }
    }

    /// The chassis: the engine body's pose and motion.
    fn chassis(&self, sim: &Sim) -> Option<(DVec3, DQuat, DVec3, DVec3)> {
        let b = sim.body(self.engine_body)?;
        Some((b.position, b.rotation, b.velocity, b.angular_velocity))
    }

    /// The bars' angle, + right, and its rate.
    pub fn steer(&self, sim: &Sim) -> (f64, f64) {
        sim.joint_coordinate(self.steering)
            .map_or((0.0, 0.0), |(a, r)| (-a, -r))
    }

    /// The lean the rider asks for (rad, + right) with the steer at `steer` (-1..1), at
    /// `speed` (m/s), on ground of front-tyre `grip`: at a crawl, the steer's share of the
    /// lean a turn on half the lock needs at this speed (half is left to catch the lean with);
    /// moving, where the bars are balanced by pushes, the steer's share of the most the front
    /// tyre holds, from nothing at 2 m/s to all of it at 10. The pushes and the crawl's bars
    /// both aim at this one lean. (Asked the whole half-lock lean at
    /// 5 m/s, 0.49 rad, the turn-in's countersteer rolled the bike in faster than the bars
    /// could follow and it fell.) Blended between as the bars go from one to the other.
    pub fn lean_asked(steer: f64, speed: f64, grip: f64) -> f64 {
        let moving = crawl_to_moving(speed);
        crawl_lean(steer, speed, grip) * (1.0 - moving)
            + steer * most_lean(grip) * smooth(2.0, 10.0, speed.abs()) * moving
    }

    /// Lean, + right (rad).
    pub fn lean(&self, sim: &Sim) -> f64 {
        self.chassis(sim).map_or(0.0, |(_, rot, _, _)| {
            (-(rot * self.right_local).y).clamp(-1.0, 1.0).asin()
        })
    }

    /// Speed along the bike's forward (m/s).
    pub fn speed(&self, sim: &Sim) -> f64 {
        self.chassis(sim).map_or(0.0, |(_, rot, v, _)| {
            let right = rot * self.right_local;
            let forward = DVec3::Y.cross(right).normalize_or_zero();
            v.dot(forward)
        })
    }

    /// One step's controls: suspension, steering, engine and brakes, before `sim.step`.
    pub fn drive(
        &mut self,
        sim: &mut Sim,
        ground: &dyn Ground,
        c: &Controls,
        dt: f64,
    ) -> Result<(), Error> {
        let Some((at, rot, v, w)) = self.chassis(sim) else {
            return Ok(());
        };
        let right = rot * self.right_local;
        let flat_forward = DVec3::Y.cross(right).normalize_or_zero();
        let speed = v.dot(flat_forward);
        let lean = (-right.y).clamp(-1.0, 1.0).asin();
        self.felt_rate += (w.dot(flat_forward) - self.felt_rate) * (dt / FEEL_ROLL).min(1.0);
        let lean_rate = self.felt_rate;
        for wheel in [&mut self.front, &mut self.rear] {
            wheel.grip(sim, ground, dt)?;
        }
        // Springs: the curves, re-linearised where each joint stands. How fast the wheels
        // move in their travel says how rough the ground is.
        let mut working = 0.0;
        for (joint, strut) in [(self.fork, self.fork_strut), (self.pivot, self.shock_strut)] {
            if let Some((q, rate)) = sim.joint_coordinate(joint) {
                sim.set_joint_kind(joint, strut.kind(q, rate))?;
                working += (strut.arm * rate).abs();
            }
        }
        self.rough += (working - self.rough) * (dt / ROUGH_MEMORY).min(1.0);
        let airborne = self.front.tyre.contact.is_none() && self.rear.tyre.contact.is_none();
        self.flight.step(airborne, dt);
        if let Some(rider) = &mut self.rider {
            // Forward under throttle, back on the brakes, unless the player leans.
            let forward = if c.lean != 0.0 {
                c.lean
            } else {
                0.6 * c.throttle * (1.0 - c.brake) - 0.4 * c.brake
            };
            // Up on the pegs over rough ground and in the air, knees bent, so the legs take
            // the bumps and the landing; sitting at a crawl and on smooth ground. In the air it
            // stands whatever the speed (a drop straight down is landed on the legs too), and
            // stays up through the landing.
            let aloft = self.flight.stand();
            let stand = (smooth(STAND_ROUGH.0, STAND_ROUGH.1, self.rough)
                * smooth(2.0, 5.0, speed.abs()))
            .max(aloft);
            self.rise += (stand - self.rise).clamp(-STAND_RATE * dt, STAND_RATE * dt);
            // At a crawl a foot goes down on the side the bike leans, and stays down until it
            // rolls again; in the air, landing or rolling, both are on the pegs.
            let down = self.front.tyre.contact.is_some() || self.rear.tyre.contact.is_some();
            let tips = lean + 0.1 * c.steer;
            let toward = usize::from(tips > 0.0);
            // Not while landing: the legs are taking it on the pegs.
            self.dab = if !down || self.flight.landing() || speed.abs() > DAB_SPEEDS.1 {
                None
            } else if speed.abs() < DAB_SPEEDS.0
                && self
                    .dab
                    .is_none_or(|side| side != toward && tips.abs() > 0.02)
            {
                // Down on the side it leans (or is steered), and over to the other foot once it
                // tips that way.
                Some(toward)
            } else {
                self.dab
            };
            let stance = Stance {
                lean: 0.3 * forward,
                rise: self.rise,
                // Weight on the outside peg in a turn: the body stays more upright than the
                // bike leaned under it.
                side: -OUTSIDE_PEG * (self.wanted / most_lean(1.0)).clamp(-1.0, 1.0),
                dab: [self.dab == Some(0), self.dab == Some(1)],
                // The arms hold the bars where the rider steers them, not where they were built.
                hands: Some(GRIPS.map(|g| {
                    HEAD_TOP + DQuat::from_axis_angle(axis(), -self.aim) * (g - HEAD_TOP)
                })),
            };
            rider.update(sim, stance, dt)?;
        }
        // Throttle, brakes and bars are all under the hands: with both torn off, a foot still
        // on its peg works none of them.
        let steering = self.rider.as_ref().is_some_and(|r| r.steering());

        // The tip-over switch, and a blow to the engine cases.
        self.tipped = if lean.abs() > TIP_OVER.0 {
            self.tipped + dt
        } else {
            0.0
        };
        // An engine knocked loose in the frame (a mount snapped) has torn its wiring and
        // linkages, and dies.
        let knocked = self.engine_mounts.iter().any(|&b| sim.beam(b).is_none());
        if self.tipped > TIP_OVER.1 || knocked {
            self.engine.stop();
        }

        let front_load = self.front.tyre.contact.map_or(0.0, |k| k.load);
        let rear_load = self.rear.tyre.contact.map_or(0.0, |k| k.load);
        let front_grip = self.front.tyre.contact.map_or(1.0, |k| k.grip.grip);
        let (steer, _) = self.steer(sim);
        let moving = crawl_to_moving(speed);

        // The rider's hands on the bars: countersteer to balance, at most HANDS; past the
        // angle the front tyre can use, a restoring torque (up to 220 N·m more, beyond the
        // hands' limit) turns the bars back to it.
        let hands = if steering {
            let feel = smooth(0.0, 120.0, front_load);
            let g = 9.81;
            let v2 = speed * speed;
            // The lean asked for, reached at no more than LEAN_RATE: asked all at once, the bike
            // overshoots on turn-in.
            let goal = Bike::lean_asked(c.steer, speed, front_grip);
            self.wanted += (goal - self.wanted).clamp(-LEAN_RATE * dt, LEAN_RATE * dt);
            let wanted = self.wanted;
            // Faster, the bike answers the bars harder and the gyro of the wheels steadies it,
            // so the gains fall by the square of the speed. At 32 m/s that leaves the lean gain
            // where it was (84 against 82 N·m/rad) and the rate gain at a third (34 against 90):
            // the lower rate gain and the felt roll's lag are what stopped the weave there.
            let firm = (12.0 / speed.abs().max(12.0)).powi(2);
            // Several times vectorcraft's gains and ten times its integral: the trail's aligning
            // torque and the steering damper hold the bars back harder here; with its gains the
            // lean crept past any target above 0.35 rad and the bike fell, and with the lean
            // gain below the rate gain a flick from lean to lean took a second and a half.
            // (Tuned when the arms also pulled the bars straight. Rechecked with the arms
            // following: at three quarters of these gains the feel cases ride the same, at half
            // the full-steer turns at 5 m/s fall, at 1.25 times the bars shake twice as much in
            // a sand turn.)
            let push = (BALANCE.0 * (lean - wanted) + BALANCE.1 * lean_rate) * firm;
            // The integral only gathers while the hands are not already pushing their hardest,
            // so it does not wind up during a roll-in and overshoot after it. (The push is not
            // held to what the front tyre answers: pulling away hard in sand the front carries
            // a third of its weight, and held to that the hands could not turn the bars into a
            // lean against the arms and the rut, and the bike fell.)
            if feel <= 0.0 {
                self.hold = 0.0;
            } else if (push + self.hold).abs() < HANDS {
                self.hold =
                    (self.hold + 600.0 * (lean - wanted) * moving * feel * dt).clamp(-30.0, 30.0);
            }
            let balance = push + self.hold;
            let useful = (WHEELBASE * g * (front_grip * 0.85).min(0.8_f64.tan()) / (v2 + 1.0)
                + 0.12)
                .min(MAX_STEER);
            let stop = (800.0 * (steer.clamp(-useful, useful) - steer)).clamp(-220.0, 220.0);
            // At a crawl the bars are steered to an angle: the turn for the lean asked (the same
            // lean the pushes aim at, reached at the same LEAN_RATE), and into a fall, so the
            // bike's path swings back under it. Steering only stops a fall if the angle grows
            // with the lean faster than g·wheelbase/v² (gravity's pull over the turn's). The
            // catch is twice that, so a lean off the one asked comes back as a spring of g
            // beyond gravity's own, with damping. It stops growing below √2 times the speed the
            // foot goes down, so it is still enough down to that speed; slower it falls short
            // (at 1.5 m/s 0.69 of what balance needs), and the foot holds the bike.
            // (Capped at 2 rad per rad, as it was, it fell short below 2.7 m/s, and with the bars
            // turned half the lock and no lean to match, a full-lock turn at walking pace fell
            // out of the turn.)
            let turn = (WHEELBASE * g * wanted.tan() / v2.max(0.25)).atan();
            let catch = WHEELBASE * g / v2.max(2.0 * DAB_SPEEDS.0 * DAB_SPEEDS.0)
                * (2.0 * (lean - wanted) + 0.3 * lean_rate);
            let angle = (turn + catch).clamp(-MAX_STEER, MAX_STEER);
            let held = angle * (1.0 - moving) + steer * moving;
            self.aim += (held - self.aim) * (dt / ARMS_FOLLOW).min(1.0);
            let slow = 300.0 * (angle - steer);
            ((balance * feel + 300.0 * -steer * (1.0 - feel)) * moving + slow * (1.0 - moving))
                .clamp(-HANDS, HANDS)
                + stop * moving
        } else {
            self.aim = 0.0;
            0.0
        };
        self.hands = hands;
        if let Some(h) = sim.body(self.head) {
            let axis = h.rotation * self.axis_local;
            sim.apply_torque(self.crown, -axis * hands)?;
            sim.apply_torque(self.head, axis * hands)?;
        }
        // A rider holding the bars at walking pace, with the dabbing boot on the ground, is
        // held up by it as the steering cannot below the speed it balances at: the ground
        // pushes back through the leg against a lean towards that foot, and only that way.
        let planted = self.dab.filter(|&side| {
            self.rider
                .as_ref()
                .and_then(|r| r.boot(sim, side))
                .is_some_and(|b| b.y - ground.height(b) < BOOT_REACH)
        });
        if let Some(side) = planted.filter(|_| steering) {
            let (k, c, most) = FOOT_DOWN;
            let foot = 1.0 - smooth(0.5, 2.5, speed.abs());
            let push = (-(k * lean + c * lean_rate)).clamp(-most, most) * foot;
            // The right boot can only push a bike leaning right back up (a negative turn about
            // forward), the left one leaning left.
            let hold = if side == 1 {
                push.min(0.0)
            } else {
                push.max(0.0)
            };
            sim.apply_torque(self.engine_body, flat_forward * hold)?;
        }

        // Engine, clutch and chain.
        let wheel_spin = self.rear.spin(sim);
        let torque = if steering {
            let slip = wheel_spin * self.rear.spec.tyre.radius / speed.abs().max(2.0) - 1.0;
            let front_share = front_load / (front_load + rear_load).max(1.0);
            // Leaning back hard asks for a wheelie: no easing off for the lifting front.
            let ease = if c.lean < -0.5 {
                1.0
            } else {
                (1.0 - 3.0 * (slip - 0.15).max(0.0)).clamp(0.2, 1.0)
                    * (0.2 + 0.8 * smooth(0.02, 0.1, front_share))
                    * (0.2 + 0.8 * (1.0 - smooth(0.45, 0.8, lean.abs())))
            };
            // The starter cannot bring back an engine knocked loose in its frame.
            self.engine
                .drive(c.throttle, ease, wheel_spin, c.start && !knocked, dt)
        } else {
            self.engine.coast(wheel_spin, dt);
            0.0
        };
        self.chain(sim, torque)?;
        // The crank's reaction and gyro on the engine.
        let crank = -right * self.engine.spin();
        sim.apply_torque(
            self.engine_body,
            right * self.engine.spinning_up + crank.cross(w),
        )?;
        sim.apply_force(self.engine_body, -v * v.length() * DRAG, at)?;

        // Brakes: squeeze ramps, the front released before it locks, held still at a stop.
        let held = steering && speed.abs() < 1.5 && c.throttle == 0.0;
        let want = if !steering {
            0.0
        } else if held {
            1.0
        } else {
            c.brake
        };
        let ramp = |s: f64, to: f64| {
            if to > s {
                (s + SQUEEZE.0 * dt).min(to)
            } else {
                (s - SQUEEZE.1 * dt).max(to)
            }
        };
        self.squeeze = (ramp(self.squeeze.0, want), ramp(self.squeeze.1, want));
        let mut front = self.squeeze.0;
        if speed.abs() > 3.0 {
            // Signed: rolling backwards down a failed climb the wheel turns backwards too.
            let rolling = self.front.spin(sim) * self.front.spec.tyre.radius / speed;
            front *= smooth(0.45, 0.8, rolling);
        }
        if steering && speed.abs() > 1.5 && c.lean < 0.5 {
            let rear_share = rear_load / (front_load + rear_load).max(1.0);
            front *= smooth(0.03, 0.15, rear_share);
        }
        let upright = 1.0 - smooth(0.25, 0.8, lean.abs() / most_lean(front_grip));
        let limit = |load: f64, grip: f64, r: f64, most: f64, touching: bool| {
            if touching {
                (grip * load * r * 0.75 * upright / most).clamp(0.0, 1.0)
            } else {
                1.0
            }
        };
        let fl = limit(
            front_load,
            front_grip,
            self.front.spec.tyre.radius,
            BRAKES.0,
            self.front.tyre.contact.is_some(),
        );
        let rear_grip = self.rear.tyre.contact.map_or(1.0, |k| k.grip.grip);
        let rl = limit(
            rear_load,
            rear_grip,
            self.rear.spec.tyre.radius,
            BRAKES.1,
            self.rear.tyre.contact.is_some(),
        );
        self.front
            .brake(sim, front * fl.max(if held { 1.0 } else { 0.0 }), dt)?;
        self.rear.brake(
            sim,
            self.squeeze.1 * rl.max(if held { 1.0 } else { 0.0 }),
            dt,
        )?;
        Ok(())
    }

    /// The chain's pull for `torque` at the rear wheel: on the top run under drive, the bottom
    /// one under engine braking, from the rear sprocket towards the countershaft.
    fn chain(&self, sim: &mut Sim, torque: f64) -> Result<(), Error> {
        let (Some(e), Some(hub)) = (sim.body(self.engine_body), sim.body(self.rear.hub)) else {
            return Ok(());
        };
        if torque == 0.0 || !self.rear.attached(sim) {
            return Ok(());
        }
        let front = e.world_point(COUNTERSHAFT - ENGINE_AT);
        let rear = hub.position + e.rotation * DVec3::new(CHAIN_X, 0.0, 0.0);
        let along = (front - rear).normalize_or_zero();
        let up = e.rotation * DVec3::Y;
        let run = (up - along * up.dot(along)).normalize_or(up) * torque.signum();
        let at_rear = rear + run * SPROCKETS.1;
        let at_front = front + run * SPROCKETS.0;
        let pull = (at_front - at_rear).normalize_or(along) * (torque.abs() / SPROCKETS.1);
        sim.apply_force(self.rear.hub, pull, at_rear)?;
        sim.apply_force(self.engine_body, -pull, at_front)
    }
}
