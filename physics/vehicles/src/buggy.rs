//! The dune buggy: a two-seat rear-engine sand rail, about 760 kg with an 80 kg driver
//! (geometry and tuning ported from vectorcraft), as a plan for `car.rs`'s builder.
//! Vehicle-local axes: x right, y up, forward -z; the origin is on the ground midway between
//! the axles, laden at sag.
//!
//! The cage is 30 heavy nodes at its tube junctions, joined by its tubes and a triangulating web
//! of plastic beams. Three rigid parts are beamed into it: the floor pan (seats, fuel, battery,
//! and the crossmember with the trailing-arm pivots), the front bulkhead (lower wishbone pivots,
//! upper wishbone bushes, steering rack), and the engine with its transaxle. Each front wheel turns
//! on an upright held by a lower wishbone (a sprung hinge), an upper wishbone of two beams and a
//! tie-rod beam from the rack: bend a beam and the wheel's camber or toe changes for good. The
//! rear wheels ride on sprung trailing arms, driven through an open differential.

use xpbd::{DVec3, Drive, Give};

use crate::car::{
    Carrier, Corner, Differential, Hold, Loose, Part, Plan, Rear, Seat, Steering, mirrored,
};
use crate::engine::Spec;
use crate::keys::Pace;
use crate::look::buggy;
use crate::rig::Member;
use crate::suspension::{Curves, Damper};
use crate::tyre::{CORNERING, DRIVING, FLAT_CAMBER, RELAXATION, TyreSpec};
use crate::wheel::WheelSpec;

/// The cage's corners on the right (the left mirrors them), named because the look draws its
/// tubes through them.
pub(crate) const NOSE_LOW: DVec3 = DVec3::new(0.30, 0.46, -2.08);
pub(crate) const NOSE_TOP: DVec3 = DVec3::new(0.34, 0.74, -1.98);
pub(crate) const FLOOR_FRONT: DVec3 = DVec3::new(0.40, 0.40, -1.72);
pub(crate) const FLOOR_TOE: DVec3 = DVec3::new(0.55, 0.40, -1.0);
pub(crate) const FLOOR_SEAT: DVec3 = DVec3::new(0.62, 0.40, 0.40);
pub(crate) const FLOOR_REAR: DVec3 = DVec3::new(0.46, 0.44, 1.05);
pub(crate) const TAIL_LOW: DVec3 = DVec3::new(0.40, 0.46, 2.04);
pub(crate) const TAIL_TOP: DVec3 = DVec3::new(0.40, 1.02, 1.94);
pub(crate) const DASH: DVec3 = DVec3::new(0.55, 0.78, -1.02);
pub(crate) const ROOF_FRONT: DVec3 = DVec3::new(0.48, 1.50, -0.45);
pub(crate) const HOOP_LOW: DVec3 = DVec3::new(0.62, 0.75, 0.38);
pub(crate) const HOOP_MID: DVec3 = DVec3::new(0.62, 1.15, 0.37);
pub(crate) const HOOP_TOP: DVec3 = DVec3::new(0.52, 1.55, 0.30);
pub(crate) const FRONT_TOWER: DVec3 = DVec3::new(0.38, 1.02, -1.33);
pub(crate) const REAR_TOWER: DVec3 = DVec3::new(0.53, 1.10, 0.98);
/// How many nodes each side has, and which are the coilovers' top mounts.
pub(crate) const CAGE_SIDE: usize = 15;
pub(crate) const NODE_FRONT_TOWER: usize = 13;
pub(crate) const NODE_REAR_TOWER: usize = 14;
/// The tyres' tread radius and width.
pub(crate) const FRONT_TYRE: (f64, f64) = (0.39, 0.27);
pub(crate) const REAR_TYRE: (f64, f64) = (0.405, 0.36);
/// The driver's seat cushion: centre and half size.
pub(crate) const SEAT: (DVec3, DVec3) =
    (DVec3::new(-0.36, 0.39, 0.02), DVec3::new(0.19, 0.03, 0.2));
/// Where the driver's feet rest, on the pedals.
pub(crate) const PEDALS: [DVec3; 2] = [
    DVec3::new(-0.46, 0.52, -0.78),
    DVec3::new(-0.26, 0.52, -0.78),
];

const WHEELBASE: f64 = 2.7;
pub(crate) const FRONT_Z: f64 = -1.35;
pub(crate) const REAR_Z: f64 = 1.35;
pub(crate) const FRONT_X: f64 = 0.86;
pub(crate) const REAR_X: f64 = 0.88;
pub(crate) const LOWER_PIVOT: DVec3 = DVec3::new(0.30, 0.30, -1.35);
pub(crate) const LOWER_BALL: DVec3 = DVec3::new(0.78, 0.22, -1.385);
pub(crate) const UPPER_BUSHES: [DVec3; 2] =
    [DVec3::new(0.34, 0.66, -1.49), DVec3::new(0.34, 0.66, -1.17)];
pub(crate) const UPPER_BALL: DVec3 = DVec3::new(0.70, 0.62, -1.30);
pub(crate) const RACK: DVec3 = DVec3::new(0.0, 0.495, -1.19);
pub(crate) const RACK_END: f64 = 0.30;
const RACK_TRAVEL: f64 = 0.075;
pub(crate) const STEERING_ARM: DVec3 = DVec3::new(0.698, 0.44, -1.19);
pub(crate) const ARM_PIVOT: DVec3 = DVec3::new(0.42, 0.44, 0.25);
const DRAG: f64 = 0.5 * 1.2 * 1.1;
const BRAKES: (f64, f64) = (800.0, 530.0);
const SQUEEZE: (f64, f64) = (6.0, 15.0);

pub static ENGINE: Spec = Spec {
    idle: 1100.0,
    limit: 8500.0,
    stall: 500.0,
    peak_torque: 95.0,
    peak_revs: 5500.0,
    engine_braking: 4.0,
    crank_inertia: 0.09,
    clutch_most: 200.0,
    clutch_closes: (1500.0, 3800.0),
    gears: &[2.75, 1.95, 1.5, 1.22, 1.0],
    reverse: Some(3.0),
    drive: 10.2,
    wheels_inertia: 5.6,
    shift_up_hard: 8000.0,
    shift_up_easy: 5000.0,
    shift_down: 2400.0,
    cylinders: 2.0,
};

const FRONT: Curves = Curves {
    travel: 0.40,
    sag: 0.13,
    load: 1294.0,
    rate: 8200.0,
    rising: 0.8,
    lateness: 5,
    compression: Damper {
        slow: 600.0,
        knee: 0.3,
        fast: 250.0,
    },
    rebound: Damper {
        slow: 2000.0,
        knee: 0.35,
        fast: 800.0,
    },
};
const REAR: Curves = Curves {
    travel: 0.50,
    sag: 0.14,
    load: 2041.0,
    rate: 12500.0,
    rising: 0.8,
    lateness: 5,
    compression: Damper {
        slow: 850.0,
        knee: 0.3,
        fast: 350.0,
    },
    // Twice vectorcraft's: with its rebound the rear relaunched off a 1 m drop and bounced
    // for seconds (about 0.46 of critical damping, less past the knee).
    rebound: Damper {
        slow: 3000.0,
        knee: 0.35,
        fast: 1200.0,
    },
};

const CAGE: Member = Member {
    yield_force: 60_000.0,
    break_strain: 0.25,
    damping: 400.0,
};
const MOUNTS: Member = Member {
    yield_force: 50_000.0,
    break_strain: 0.15,
    damping: 400.0,
};
/// Upper wishbone arms and tie rods: they bend before the cage does.
const LINKS: Member = Member {
    yield_force: 20_000.0,
    break_strain: 0.2,
    damping: 100.0,
};
/// A lower wishbone on its pivots, bending for good (N·m) and snapping (rad): bent, the
/// wheel's camber and toe change for good.
const WISHBONE: (f64, f64) = (6000.0, 0.8);
/// A trailing arm on its pivot: bent, the rear wheel steers the buggy off line.
const TRAILING_ARM: (f64, f64) = (9000.0, 0.8);
/// The steering wheel's centre and rim radius. The driver's hands are jointed to the floor at
/// its quarter-to-three; the wheel turns under them (their arms are at 97% of reach, so grips
/// that went round with the rim tear off).
pub(crate) const WHEEL_AT: DVec3 = DVec3::new(-0.36, 0.98, -0.42);
pub(crate) const WHEEL_RIM: f64 = 0.165;
/// The steering column's axis, up and back towards the driver.
pub(crate) fn column() -> DVec3 {
    DVec3::new(0.0, 0.42, 1.0).normalize()
}
/// How far the steering wheel turns for the rack's full travel (rad): two turns lock to lock.
const WHEEL_LOCK: f64 = std::f64::consts::TAU;

/// The light bar's clips on the roof tubes: they bend, then snap.
const CLIPS: Member = Member {
    yield_force: 4000.0,
    break_strain: 0.08,
    damping: 20.0,
};
/// The headlights' and tail lights' brackets: bending for good (N·m) and snapping (rad).
const LAMPS: (f64, f64) = (150.0, 0.5);
/// The harness webbing: it stretches a little and holds. At 15 kN a 12 m/s wall stretched the
/// straps to their break; 2-inch webbing holds about 25 kN.
const HARNESS: Member = Member {
    yield_force: 22_000.0,
    break_strain: 0.3,
    damping: 300.0,
};

/// A buggy's big low-pressure knobbly pressed by a rock or a wall: it gives about 2.5 cm under
/// 25 kN.
const SIDEWALL: Give = Give {
    stiffness: 1.0e6,
    damping: 1000.0,
};

fn wheel(radius: f64, width: f64, mass: f64, axial: f64, brake: f64) -> WheelSpec {
    WheelSpec {
        tyre: TyreSpec {
            radius,
            crown: radius,
            camber: FLAT_CAMBER,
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
        rim_mass: mass - 4.0,
        rim_inertia: (axial, axial * 0.55),
        hub_mass: 4.0,
        rim_radius: 0.19,
        flange: 0.06,
        flange_half_width: 0.06,
        spokes: 12,
        spoke: Member {
            yield_force: 40_000.0,
            break_strain: 0.08,
            damping: 50.0,
        },
        brake,
    }
}

/// The buggy's plan.
pub fn plan() -> Plan {
    // Cage nodes on the right, mirrored: (point, mass).
    let nodes: Vec<(DVec3, f64)> = vec![
        (NOSE_LOW, 8.0),     // 0
        (NOSE_TOP, 8.0),     // 1
        (FLOOR_FRONT, 14.0), // 2
        (FLOOR_TOE, 16.0),   // 3
        (FLOOR_SEAT, 26.0),  // 4
        (FLOOR_REAR, 26.0),  // 5
        (TAIL_LOW, 12.0),    // 6
        (TAIL_TOP, 8.0),     // 7
        (DASH, 12.0),        // 8
        (ROOF_FRONT, 7.0),   // 9
        (HOOP_LOW, 12.0),    // 10
        (HOOP_MID, 8.0),     // 11
        (HOOP_TOP, 7.0),     // 12
        (FRONT_TOWER, 12.0), // 13
        (REAR_TOWER, 12.0),  // 14
    ];
    let n = CAGE_SIDE;
    // The tubes, each side (the builder adds the cross tubes and the web).
    let tubes = vec![
        (2, 3),
        (3, 4),
        (4, 5),
        (5, 6),
        (4, 10),
        (10, 11),
        (11, 12),
        (12, 9),
        (3, 8),
        (8, 9),
        (10, 8),
        (8, 1),
        (1, 0),
        (0, 2),
        (12, 7),
        (7, 6),
        (11, 7),
        (2, 13),
        (13, 8),
        (5, 14),
        (14, 11),
        (14, 7),
    ];
    // X-braces under the floor pan across each floor bay (without them the floor shears in
    // plan view and the cage rang at 5 Hz), a diagonal across the windscreen opening, and
    // two in each side bay between the A-pillar and the main hoop, which swayed as a
    // four-bar linkage.
    let mut braces: Vec<(usize, usize)> = Vec::new();
    for (a, b) in [(2, 3), (3, 4), (4, 5)] {
        braces.extend([(a, n + b), (n + a, b)]);
    }
    for s in [0, n] {
        let o = n - s;
        braces.extend([(s + 9, o + 8), (s + 9, s + 11), (s + 8, s + 10)]);
    }
    let bar_at = DVec3::new(0.0, ROOF_FRONT.y + 0.06, ROOF_FRONT.z - 0.02);
    let tail_at = DVec3::new(0.0, 0.95, TAIL_TOP.z + 0.03);
    Plan {
        nodes,
        tubes,
        soft: Vec::new(),
        web: 0.95,
        braces,
        frame: CAGE,
        mounts: MOUNTS,
        // The floor pan, with the trailing arms' crossmember (15 kg, 0.55 m behind the pan's own
        // centre at z -0.3) as part of it: the centre of mass and turning inertia of the two.
        floor: Part {
            at: DVec3::new(0.0, 0.40, -0.19),
            mass: 75.0,
            inertia: DVec3::new(13.0, 18.1, 6.5),
            half: None,
            brackets: [(-0.5, -0.9), (0.5, -0.9), (-0.5, 0.5), (0.5, 0.5)]
                .iter()
                .map(|&(x, z)| DVec3::new(x, 0.4, z))
                .collect(),
            count: 2,
        },
        // The front bulkhead: wishbone pivots, bushes and the rack.
        bulkhead: Part {
            at: DVec3::new(0.0, 0.48, FRONT_Z),
            mass: 25.0,
            inertia: DVec3::new(1.5, 1.0, 1.0),
            half: None,
            brackets: mirrored(&[
                DVec3::new(0.3, 0.3, -1.5),
                DVec3::new(0.3, 0.3, -1.2),
                DVec3::new(0.34, 0.7, -1.5),
                DVec3::new(0.34, 0.7, -1.2),
            ]),
            count: 3,
        },
        // Engine and transaxle.
        engine_block: Part {
            at: DVec3::new(0.0, 0.62, 1.55),
            mass: 130.0,
            inertia: DVec3::new(8.4, 10.7, 6.5),
            half: Some(DVec3::new(0.32, 0.22, 0.38)),
            brackets: mirrored(&[
                DVec3::new(0.3, 0.45, 1.2),
                DVec3::new(0.3, 0.45, 1.9),
                DVec3::new(0.3, 0.8, 1.2),
                DVec3::new(0.3, 0.8, 1.9),
            ]),
            count: 2,
        },
        seat: Some(Seat {
            cushion: SEAT,
            pelvis: DVec3::new(-0.36, 0.51, 0.04),
            recline: 0.3,
            pedals: PEDALS,
            hoop: 10,
            shoulders: [DVec3::new(-0.5, 0.95, 0.12), DVec3::new(-0.22, 0.95, 0.12)],
            lap: [DVec3::new(-0.55, 0.42, 0.1), DVec3::new(-0.17, 0.42, 0.1)],
            harness: HARNESS,
            grips: (3000.0, 6000.0),
        }),
        steering: Steering {
            rack: RACK,
            travel: RACK_TRAVEL,
            lock: 0.5,
            wheelbase: WHEELBASE,
            share: 0.9,
            more: 0.06,
            speed: 0.35,
            drive: Drive {
                stiffness: 120_000.0,
                damping: 5500.0,
                max_force: 2827.0,
            },
            wheel_at: WHEEL_AT,
            wheel_rim: WHEEL_RIM,
            column: column(),
            wheel_lock: WHEEL_LOCK,
        },
        front: Corner {
            centre: DVec3::new(FRONT_X, FRONT_TYRE.0, FRONT_Z),
            lower_pivot: LOWER_PIVOT,
            lower_ball: LOWER_BALL,
            lower: (7.0, DVec3::new(0.15, 0.5, 0.5)),
            upper_bushes: UPPER_BUSHES,
            upper_ball: UPPER_BALL,
            link: [DVec3::new(RACK_END, RACK.y, RACK.z), STEERING_ARM],
            upright: (DVec3::new(0.76, 0.42, FRONT_Z), 8.0, DVec3::splat(0.12)),
            curves: FRONT,
            yields: WISHBONE,
            wheel: wheel(FRONT_TYRE.0, FRONT_TYRE.1, 21.0, 1.9, BRAKES.0),
        },
        // The trailing arms' pivot brackets, behind the seats: on the floor pan, braced to the
        // cage beside the pivots.
        rear: Rear::Trailing {
            centre: DVec3::new(REAR_X, REAR_TYRE.0, REAR_Z),
            pivot: ARM_PIVOT,
            arm: (16.0, DVec3::new(1.6, 1.6, 0.3)),
            curves: REAR,
            yields: TRAILING_ARM,
            wheel: wheel(REAR_TYRE.0, REAR_TYRE.1, 27.0, 2.8, BRAKES.1),
            brackets: mirrored(&[
                DVec3::new(0.45, 0.44, 0.15),
                DVec3::new(0.45, 0.44, 0.35),
                DVec3::new(0.3, 0.6, 0.25),
            ]),
            count: 3,
        },
        links: LINKS,
        bars: (0.0, 0.0),
        engine: &ENGINE,
        differential: Differential::OPEN,
        drive_in_subframe: false,
        wheelspin: 0.3,
        drag: DRAG,
        downforce: 0.0,
        squeeze: SQUEEZE,
        // The fronts are eased off before they lock.
        release: [Some((0.45, 0.8)), None],
        handbrake: 0.0,
        // Lights on brackets that bend and snap: knocked off, they fall away and keep
        // colliding. The light bar is clipped to the roof tubes (tabs down to the tubes and one
        // up on the bar, off the bar's own line, so the clips hold its pitch too); the
        // headlights and tail lights are welded to the bulkhead and the floor pan by plastic
        // joints.
        loose: vec![
            Loose {
                name: "light bar",
                at: bar_at,
                mass: 2.5,
                half: DVec3::new(0.42, 0.035, 0.03),
                hold: Hold::Clips {
                    tabs: [-0.38, 0.38]
                        .iter()
                        .flat_map(|&x| {
                            [
                                bar_at + DVec3::new(x, -0.09, 0.03),
                                bar_at + DVec3::new(x, -0.09, -0.03),
                                bar_at + DVec3::new(x, 0.03, 0.0),
                            ]
                        })
                        .collect(),
                    count: 2,
                    member: CLIPS,
                },
            },
            Loose {
                name: "headlights",
                at: DVec3::new(0.0, 0.62, -1.96),
                mass: 1.2,
                half: DVec3::new(0.25, 0.05, 0.04),
                hold: Hold::Weld {
                    to: Carrier::Bulkhead,
                    at: DVec3::new(0.0, 0.62, -1.9),
                    yields: LAMPS,
                },
            },
            Loose {
                name: "tail lights",
                at: tail_at,
                mass: 0.6,
                half: DVec3::new(0.41, 0.025, 0.012),
                hold: Hold::Weld {
                    to: Carrier::Floor,
                    at: tail_at,
                    yields: LAMPS,
                },
            },
        ],
        keys: Pace::DIRT,
        steady_wheel_speeds: false,
        dress: Some(buggy::dress),
    }
}
