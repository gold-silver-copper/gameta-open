//! A road coupé: front engine, rear drive, about 1300 kg, low and stiff, as a plan for
//! `car.rs`'s builder. Vehicle-local axes: x right, y up, forward -z; the origin is on the
//! ground midway between the axles, laden at sag.
//!
//! Where the buggy has an open cage, this has a closed body shell: 16 heavy nodes a side at the
//! shell's corners (crash beams, chassis rails, suspension towers, sills, pillars, roof), joined
//! by its members and a triangulating web of plastic beams, so a crash folds the nose or the
//! tail and leaves it folded. The floor pan, the front subframe (wishbone pivots and the rack),
//! the engine with its gearbox, and the rear subframe with the final drive are rigid parts
//! beamed into it. Double wishbones at all four corners (the rear's tie rod is a toe link to the
//! subframe), anti-roll bars at both ends, a limited-slip differential. The bonnet, boot lid,
//! doors, bumpers and glass are parts on clips that bend and snap.
//!
//! Every number that decides how it drives is in this file.

use xpbd::{DVec3, Drive, Give};

use crate::car::{Corner, Differential, Hold, Loose, Part, Plan, Rear, Seat, Steering, mirrored};
use crate::engine::Spec;
use crate::keys::Pace;
use crate::rig::Member;
use crate::suspension::{Curves, Damper};
use crate::tyre::{FLAT_CAMBER, TyreSpec};
use crate::wheel::WheelSpec;

/// The shell's nodes on the right (the left mirrors them), in the order the plan numbers them.
pub const NOSE_LOW: usize = 0;
pub const NOSE_TOP: usize = 1;
pub const RAIL_FRONT: usize = 2;
pub const FRONT_TOWER: usize = 3;
pub const SILL_FRONT: usize = 4;
pub const SCUTTLE: usize = 5;
pub const ROOF_FRONT: usize = 6;
pub const SILL_MID: usize = 7;
pub const BELT_MID: usize = 8;
pub const ROOF_REAR: usize = 9;
pub const SILL_REAR: usize = 10;
pub const REAR_TOWER: usize = 11;
pub const BELT_REAR: usize = 12;
pub const RAIL_REAR: usize = 13;
pub const TAIL_LOW: usize = 14;
pub const TAIL_TOP: usize = 15;
/// How many nodes each side has.
pub const SHELL_SIDE: usize = 16;

/// Each node's place and mass (kg).
const SHELL: [(DVec3, f64); SHELL_SIDE] = [
    (DVec3::new(0.55, 0.30, -2.05), 10.0), // the front crash beam's end
    (DVec3::new(0.62, 0.64, -1.95), 8.0),  // the bonnet's front corner, over the headlight
    (DVec3::new(0.45, 0.28, -1.62), 14.0), // the chassis rail ahead of the axle
    (DVec3::new(0.52, 0.72, -1.30), 14.0), // the front suspension tower
    (DVec3::new(0.66, 0.20, -0.72), 22.0), // the sill's front, under the A-pillar
    (DVec3::new(0.74, 0.86, -0.78), 12.0), // the scuttle: the A-pillar's foot, the bonnet's rear corner
    (DVec3::new(0.56, 1.32, -0.20), 7.0),  // the roof's front corner, over the windscreen
    (DVec3::new(0.76, 0.20, 0.12), 26.0),  // the sill under the door's rear, the B-pillar's foot
    (DVec3::new(0.78, 0.86, 0.22), 10.0),  // the B-pillar at the belt line
    (DVec3::new(0.56, 1.30, 0.60), 7.0),   // the roof's rear corner
    (DVec3::new(0.70, 0.22, 0.86), 24.0),  // the sill's rear, ahead of the rear wheel
    (DVec3::new(0.52, 0.74, 1.30), 14.0),  // the rear suspension tower
    (DVec3::new(0.72, 0.88, 1.12), 9.0),   // the C-pillar's foot
    (DVec3::new(0.45, 0.30, 1.66), 14.0),  // the chassis rail behind the axle
    (DVec3::new(0.55, 0.32, 2.10), 10.0),  // the rear crash beam's end
    (DVec3::new(0.64, 0.82, 2.05), 8.0),   // the boot's rear corner
];

/// The tyres' tread radius and width, front and rear.
pub const FRONT_TYRE: (f64, f64) = (0.33, 0.245);
pub const REAR_TYRE: (f64, f64) = (0.33, 0.275);
const WHEELBASE: f64 = 2.6;
const FRONT_Z: f64 = -1.3;
const REAR_Z: f64 = 1.3;
/// Half the track.
const HALF_TRACK: f64 = 0.79;
const RACK_TRAVEL: f64 = 0.075;

/// A 3-litre six of about 320 hp with a six-speed box.
pub static ENGINE: Spec = Spec {
    idle: 850.0,
    limit: 7300.0,
    stall: 400.0,
    peak_torque: 400.0,
    peak_revs: 4800.0,
    engine_braking: 9.0,
    crank_inertia: 0.22,
    clutch_most: 650.0,
    clutch_closes: (1000.0, 2200.0),
    gears: &[3.25, 2.15, 1.58, 1.24, 1.0, 0.82],
    reverse: Some(3.1),
    drive: 3.55,
    wheels_inertia: 3.2,
    shift_up_hard: 6900.0,
    shift_up_easy: 3400.0,
    shift_down: 1500.0,
    cylinders: 6.0,
};

/// Springs and dampers at the wheel. `load` is filled in from the plan's own masses.
const FRONT: Curves = Curves {
    travel: 0.22,
    sag: 0.08,
    load: 0.0,
    rate: 38_000.0,
    rising: 1.5,
    lateness: 6,
    compression: Damper {
        slow: 2300.0,
        knee: 0.25,
        fast: 1100.0,
    },
    rebound: Damper {
        slow: 4400.0,
        knee: 0.25,
        fast: 2000.0,
    },
};
const REAR: Curves = Curves {
    travel: 0.22,
    sag: 0.08,
    load: 0.0,
    rate: 42_000.0,
    rising: 1.5,
    lateness: 6,
    compression: Damper {
        slow: 2200.0,
        knee: 0.25,
        fast: 1100.0,
    },
    rebound: Damper {
        slow: 4200.0,
        knee: 0.25,
        fast: 2000.0,
    },
};
/// Anti-roll bars, front and rear (N at each wheel per metre the two differ).
const BARS: (f64, f64) = (12_000.0, 6_000.0);

/// The shell's members: sheet steel boxed into rails, sills and pillars.
const SHELL_MEMBER: Member = Member {
    yield_force: 130_000.0,
    break_strain: 0.3,
    damping: 500.0,
};
/// What holds the floor pan, the subframes and the engine in the shell: stronger than the
/// shell's own members, so a crash folds the shell round them and does not shake them loose
/// (the cabin's frame, which the driver's eye rides in, is the floor pan's).
const MOUNTS: Member = Member {
    yield_force: 220_000.0,
    break_strain: 0.4,
    damping: 500.0,
};
/// Upper wishbone arms, tie rods and toe links: steel rods of about 20 mm, which hold some
/// 100 kN along them before they bend for good (at 35 kN a 5 m/s knock of a wheel on a rail,
/// held by the tyre's give, still bent one for good).
const LINKS: Member = Member {
    yield_force: 100_000.0,
    break_strain: 0.2,
    damping: 150.0,
};
/// A lower wishbone on its pivots, bending for good (N·m) and snapping (rad).
const WISHBONE: (f64, f64) = (11_000.0, 0.8);
/// Panel hinges and latches, and the bumpers' brackets.
const LATCHES: Member = Member {
    yield_force: 6_000.0,
    break_strain: 0.12,
    damping: 40.0,
};
/// Glass in its rubber: it holds until the opening is bent a little, then it is gone.
const GLAZING: Member = Member {
    yield_force: 3_000.0,
    break_strain: 0.02,
    damping: 20.0,
};
/// A three-point belt's webbing.
const HARNESS: Member = Member {
    yield_force: 22_000.0,
    break_strain: 0.3,
    damping: 300.0,
};

/// Brake torque at full pedal, front and rear (N·m a wheel): about 1.3 g, with the front doing
/// over four fifths of it. The rears are kept well inside what their lightened tyres hold, so
/// braking in a turn the fronts give out first and the car runs wide instead of round.
const BRAKES: (f64, f64) = (2300.0, 500.0);

/// A tyre's dials (driving-feel research, step 5): the most it pulls sideways per newton of
/// load, the slip angle it pulls hardest at (rad), and the load it carries standing (N).
/// Front, then rear: the rear holds a little more than the front and lets go a little
/// sooner in angle, so the car runs wide before its tail comes round.
const TYRES: [(f64, f64, f64); 2] = [(1.38, 0.105, 3400.0), (1.45, 0.095, 2850.0)];
/// Braking, a tyre holds this much more than cornering; it gives its most lengthwise at this
/// slip; and it follows this much of a change in its load (1: all of it, as a real tyre).
const BRAKING_GRIP: f64 = 1.18;
const PEAK_SLIP: f64 = 0.07;
const LOAD_RESPONSE: f64 = 0.5;

/// A road tyre's carcass pressed by a rail or a wall: 40 kN at 2.5 cm in, a stiffness that
/// keeps a hard knock within the sidewall's few centimetres (the rim striking through is not
/// modelled), damped so a knock rings out within a bounce or two.
const SIDEWALL: Give = Give {
    stiffness: 1.6e6,
    damping: 1500.0,
};

/// A road tyre on an alloy wheel.
fn wheel(
    radius: f64,
    width: f64,
    (grip, peak_angle, rated_load): (f64, f64, f64),
    brake: f64,
) -> WheelSpec {
    WheelSpec {
        tyre: TyreSpec {
            radius,
            crown: radius,
            camber: FLAT_CAMBER,
            width,
            // It pulls by its slip up to its grip and holds there: nothing is lost past
            // the peak.
            cornering: grip / peak_angle,
            driving: grip / PEAK_SLIP,
            relaxation: 0.3,
            grip,
            load_response: LOAD_RESPONSE,
            rated_load,
            braking: BRAKING_GRIP,
            sidewall: SIDEWALL,
        },
        // An alloy wheel hardly leans on its hub: a heavy hub (with the brake disc) and spokes
        // spread wide at it keep the rim true under a cornering tyre.
        rim_mass: 16.0,
        rim_inertia: (1.1, 0.62),
        hub_mass: 9.0,
        rim_radius: 0.215,
        flange: 0.08,
        flange_half_width: 0.11,
        spokes: 10,
        spoke: Member {
            yield_force: 60_000.0,
            break_strain: 0.08,
            damping: 50.0,
        },
        brake,
    }
}

/// A double-wishbone corner at `z` along the car: a short upper arm, lower at the body than at
/// the wheel, over a long level lower one, so the wheel leans in as it comes up (about a degree
/// in 35 mm) and the car rolls about a point 5 cm above the road; the kingpin leaned back and
/// in; and the tie rod or toe link `link_z` along the car, on the line between the arms' pivots
/// and aimed where the arms' lines meet, so the wheel does not steer as it moves.
fn corner(z: f64, link_z: f64, curves: Curves, tyre: (f64, f64), brake: f64) -> Corner {
    let dials = if z < 0.0 { TYRES[0] } else { TYRES[1] };
    // The kingpin leans back by this much between the two ball joints (caster), front only.
    let lean = if z < 0.0 { 0.02 } else { 0.0 };
    Corner {
        centre: DVec3::new(HALF_TRACK, tyre.0, z),
        lower_pivot: DVec3::new(0.36, 0.17, z),
        lower_ball: DVec3::new(0.72, 0.18, z - lean),
        lower: (7.0, DVec3::new(0.15, 0.4, 0.4)),
        upper_bushes: [
            DVec3::new(0.42, 0.47, z - 0.14),
            DVec3::new(0.42, 0.47, z + 0.14),
        ],
        upper_ball: DVec3::new(0.66, 0.52, z + lean),
        link: [
            DVec3::new(0.373, 0.237, link_z),
            DVec3::new(0.706, 0.26, link_z),
        ],
        upright: (DVec3::new(0.70, 0.34, z), 10.0, DVec3::splat(0.12)),
        curves,
        yields: WISHBONE,
        wheel: wheel(tyre.0, tyre.1, dials, brake),
    }
}

/// The coupé's plan, with a driver.
pub fn plan() -> Plan {
    let n = SHELL_SIDE;
    // The shell's members on each side: rails and sills along the floor, the wing's top, the
    // pillars, the roof rail, the belt line, the rear quarter.
    let tubes = vec![
        (NOSE_LOW, RAIL_FRONT),
        (RAIL_FRONT, SILL_FRONT),
        (SILL_FRONT, SILL_MID),
        (SILL_MID, SILL_REAR),
        (SILL_REAR, RAIL_REAR),
        (RAIL_REAR, TAIL_LOW),
        (NOSE_LOW, NOSE_TOP),
        (NOSE_TOP, FRONT_TOWER),
        (FRONT_TOWER, SCUTTLE),
        (RAIL_FRONT, FRONT_TOWER),
        (SILL_FRONT, SCUTTLE),
        (SCUTTLE, ROOF_FRONT),
        (ROOF_FRONT, ROOF_REAR),
        (SILL_MID, BELT_MID),
        (BELT_MID, ROOF_FRONT),
        (BELT_MID, ROOF_REAR),
        (SCUTTLE, BELT_MID),
        (BELT_MID, BELT_REAR),
        (ROOF_REAR, BELT_REAR),
        (SILL_REAR, BELT_REAR),
        (SILL_REAR, REAR_TOWER),
        (REAR_TOWER, BELT_REAR),
        (REAR_TOWER, RAIL_REAR),
        (BELT_REAR, TAIL_TOP),
        (TAIL_TOP, TAIL_LOW),
        (REAR_TOWER, TAIL_TOP),
    ];
    // X-braces across each floor bay (the floor pan's own sheet), a diagonal across the
    // windscreen and the rear window, and one across each door opening.
    let mut braces: Vec<(usize, usize)> = Vec::new();
    for (a, b) in [
        (RAIL_FRONT, SILL_FRONT),
        (SILL_FRONT, SILL_MID),
        (SILL_MID, SILL_REAR),
        (SILL_REAR, RAIL_REAR),
    ] {
        braces.extend([(a, n + b), (n + a, b)]);
    }
    braces.extend([(ROOF_FRONT, n + SCUTTLE), (ROOF_REAR, n + BELT_REAR)]);
    for s in [0, n] {
        braces.extend([(s + SILL_FRONT, s + BELT_MID), (s + SCUTTLE, s + SILL_MID)]);
    }
    let node = |i: usize| SHELL.get(i).map_or(DVec3::ZERO, |x| x.0);
    let across = |p: DVec3| DVec3::new(-p.x, p.y, p.z);
    // A panel between points of the shell: a box at their middle with a tab a little in from
    // each, clipped to the two nodes nearest it.
    let panel = |name, corners: &[DVec3], mass: f64, thick: f64, member: Member| {
        let lo = corners
            .iter()
            .copied()
            .reduce(DVec3::min)
            .unwrap_or_default();
        let hi = corners
            .iter()
            .copied()
            .reduce(DVec3::max)
            .unwrap_or_default();
        let at = (lo + hi) / 2.0;
        let half = ((hi - lo) / 2.0).max(DVec3::splat(thick));
        // Tabs stand off the panel's face, to one side and the other by turns, so the clips
        // hold it against being pushed in or lifted too.
        let through = if half.x <= half.y.min(half.z) {
            DVec3::X
        } else if half.y <= half.z {
            DVec3::Y
        } else {
            DVec3::Z
        };
        Loose {
            name,
            at,
            mass,
            half,
            hold: Hold::Clips {
                tabs: corners
                    .iter()
                    .enumerate()
                    .map(|(i, &c)| {
                        let off = if i.is_multiple_of(3) { 0.1 } else { -0.1 };
                        c + (at - c).clamp_length_max(0.15) + through * off
                    })
                    .collect(),
                count: 2,
                member,
            },
        }
    };
    let door = |name, s: f64| {
        let m = |p: DVec3| DVec3::new(s * p.x, p.y, p.z);
        panel(
            name,
            &[
                m(node(SILL_FRONT)),
                m(node(SCUTTLE)),
                m(node(SILL_MID)),
                m(node(BELT_MID)),
            ],
            24.0,
            0.04,
            LATCHES,
        )
    };
    let mut plan = Plan {
        nodes: SHELL.to_vec(),
        tubes,
        // The nose and the tail fold first; the cabin keeps its shape.
        soft: vec![
            (NOSE_LOW, 0.5),
            (NOSE_TOP, 0.5),
            (RAIL_FRONT, 0.65),
            (FRONT_TOWER, 0.8),
            (REAR_TOWER, 0.8),
            (RAIL_REAR, 0.65),
            (TAIL_LOW, 0.5),
            (TAIL_TOP, 0.5),
        ],
        web: 0.95,
        braces,
        frame: SHELL_MEMBER,
        mounts: MOUNTS,
        // The floor pan with the seats, the tank, the battery and the trim.
        floor: Part {
            at: DVec3::new(0.0, 0.24, 0.12),
            mass: 190.0,
            inertia: DVec3::new(64.0, 94.0, 32.0),
            half: None,
            // Mid-bay, so the beams to the sills run fore and aft as well as across, and one a
            // side up at the belt mounts.
            brackets: mirrored(&[
                DVec3::new(0.45, 0.2, -0.3),
                DVec3::new(0.45, 0.2, 0.5),
                DVec3::new(0.2, 0.2, -0.72),
                DVec3::new(0.2, 0.22, 0.86),
                DVec3::new(0.6, 0.45, 0.15),
            ]),
            count: 2,
        },
        // The front subframe: wishbone pivots, bushes and the rack.
        bulkhead: Part {
            at: DVec3::new(0.0, 0.32, FRONT_Z),
            mass: 55.0,
            inertia: DVec3::new(4.0, 5.0, 3.0),
            half: None,
            brackets: mirrored(&[
                DVec3::new(0.42, 0.26, -1.5),
                DVec3::new(0.42, 0.26, -1.1),
                DVec3::new(0.45, 0.6, -1.45),
                DVec3::new(0.45, 0.6, -1.15),
            ]),
            count: 3,
        },
        // Engine and gearbox, behind the front axle line.
        engine_block: Part {
            at: DVec3::new(0.0, 0.50, -1.0),
            mass: 220.0,
            inertia: DVec3::new(19.4, 21.5, 11.2),
            half: Some(DVec3::new(0.3, 0.25, 0.45)),
            brackets: mirrored(&[
                DVec3::new(0.3, 0.35, -1.4),
                DVec3::new(0.3, 0.35, -0.65),
                DVec3::new(0.3, 0.65, -1.4),
                DVec3::new(0.3, 0.65, -0.65),
            ]),
            count: 2,
        },
        seat: Some(Seat {
            cushion: (DVec3::new(-0.36, 0.30, 0.28), DVec3::new(0.19, 0.03, 0.2)),
            pelvis: DVec3::new(-0.36, 0.42, 0.30),
            recline: 0.3,
            pedals: [
                DVec3::new(-0.46, 0.43, -0.52),
                DVec3::new(-0.26, 0.43, -0.52),
            ],
            hoop: BELT_REAR,
            shoulders: [DVec3::new(-0.5, 0.86, 0.38), DVec3::new(-0.22, 0.86, 0.38)],
            lap: [DVec3::new(-0.55, 0.30, 0.36), DVec3::new(-0.17, 0.30, 0.36)],
            harness: HARNESS,
            grips: (3000.0, 6000.0),
        }),
        steering: Steering {
            rack: DVec3::new(0.0, 0.237, FRONT_Z + 0.14),
            travel: RACK_TRAVEL,
            lock: 0.515,
            wheelbase: WHEELBASE,
            share: 0.7,
            more: 0.01,
            speed: 0.45,
            // Stiff enough that the tyres' pull on the tie rods moves the rack a millimetre, not
            // half the lock asked for.
            drive: Drive {
                stiffness: 1_500_000.0,
                damping: 20_000.0,
                max_force: 8000.0,
            },
            wheel_at: DVec3::new(-0.36, 0.89, -0.16),
            wheel_rim: 0.165,
            column: DVec3::new(0.0, 0.36, 1.0).normalize(),
            wheel_lock: 2.6 * std::f64::consts::TAU,
        },
        front: corner(FRONT_Z, FRONT_Z + 0.14, FRONT, FRONT_TYRE, BRAKES.0),
        rear: Rear::Wishbones {
            // The rear subframe, with the final drive in it.
            subframe: Part {
                at: DVec3::new(0.0, 0.32, REAR_Z),
                mass: 70.0,
                inertia: DVec3::new(5.0, 6.0, 3.5),
                half: None,
                brackets: mirrored(&[
                    DVec3::new(0.42, 0.26, 1.1),
                    DVec3::new(0.42, 0.26, 1.5),
                    DVec3::new(0.45, 0.6, 1.15),
                    DVec3::new(0.45, 0.6, 1.45),
                ]),
                count: 3,
            },
            corner: corner(REAR_Z, REAR_Z + 0.16, REAR, REAR_TYRE, BRAKES.1),
        },
        links: LINKS,
        bars: BARS,
        engine: &ENGINE,
        differential: Differential {
            preload: 60.0,
            lock: 0.25,
            bite: 120.0,
        },
        drive_in_subframe: true,
        wheelspin: 0.12,
        drag: 0.5 * 1.2 * 0.66,
        downforce: 0.5 * 1.2 * 0.5,
        squeeze: (7.0, 15.0),
        // The rears are let go sooner than the fronts, so braking in a turn the tail keeps
        // its grip sideways.
        release: [Some((0.75, 0.93)), Some((0.86, 0.97))],
        handbrake: 3200.0,
        keys: Pace {
            throttle: (5.0, 9.0),
            brake: (7.0, 11.0),
            steer: (5.5, 8.0),
        },
        loose: vec![
            panel(
                "bonnet",
                &[
                    node(NOSE_TOP),
                    across(node(NOSE_TOP)),
                    node(SCUTTLE),
                    across(node(SCUTTLE)),
                ],
                14.0,
                0.03,
                LATCHES,
            ),
            panel(
                "boot lid",
                &[
                    node(BELT_REAR),
                    across(node(BELT_REAR)),
                    node(TAIL_TOP),
                    across(node(TAIL_TOP)),
                ],
                12.0,
                0.03,
                LATCHES,
            ),
            door("left door", -1.0),
            door("right door", 1.0),
            panel(
                "front bumper",
                &[
                    node(NOSE_LOW) + DVec3::new(0.3, 0.0, -0.1),
                    across(node(NOSE_LOW)) + DVec3::new(-0.3, 0.0, -0.1),
                    node(NOSE_LOW) + DVec3::new(0.3, 0.25, -0.1),
                    across(node(NOSE_LOW)) + DVec3::new(-0.3, 0.25, -0.1),
                ],
                7.0,
                0.08,
                LATCHES,
            ),
            panel(
                "rear bumper",
                &[
                    node(TAIL_LOW) + DVec3::new(0.3, 0.0, 0.1),
                    across(node(TAIL_LOW)) + DVec3::new(-0.3, 0.0, 0.1),
                    node(TAIL_LOW) + DVec3::new(0.3, 0.25, 0.1),
                    across(node(TAIL_LOW)) + DVec3::new(-0.3, 0.25, 0.1),
                ],
                7.0,
                0.08,
                LATCHES,
            ),
            panel(
                "windscreen",
                &[
                    node(SCUTTLE),
                    across(node(SCUTTLE)),
                    node(ROOF_FRONT),
                    across(node(ROOF_FRONT)),
                ],
                12.0,
                0.01,
                GLAZING,
            ),
        ],
        steady_wheel_speeds: true,
        dress: None,
    };
    balance(&mut plan);
    plan
}

/// The coupé with nobody in it: it answers its controls by itself. For a game that looks out
/// from the driver's seat and has no use for his body.
pub fn unmanned() -> Plan {
    let mut plan = plan();
    plan.seat = None;
    // The driver's 80 kg stay aboard, in the floor pan.
    plan.floor.mass += 80.0;
    balance(&mut plan);
    plan
}

/// The same coupé set up for sliding, as a driver sets one up for a mountain road: the
/// traction control's easing let go until the rears spin at twice the road's speed, so the
/// throttle can hold the tail out (held sideways at 30 degrees they spin at 1.6 to 1.9 times
/// it), but a rear thrown off the road over a kerb at full throttle is not let spin on up (at
/// three times it, it came down sliding: past its peak a sliding tyre holds less, and the tail
/// stepped out on the far side of the kerb), and a tighter limited-slip differential (a clutch
/// pack with more preload and lock), so both rears spin together and the slide does not die on
/// the unloaded inner wheel.
pub fn for_drifting(plan: &mut Plan) {
    plan.wheelspin = DRIFT_WHEELSPIN;
    plan.differential = DRIFT_DIFFERENTIAL;
    // More lock, as a drift car is given, to catch a slide well past 30 degrees: the rack
    // travels further and the wheels turn further for it.
    plan.steering.travel = RACK_TRAVEL * DRIFT_LOCK / plan.steering.lock;
    plan.steering.lock = DRIFT_LOCK;
    // Tyres as stiff along as across, so a sliding patch pulls straight against its slide, as
    // sliding rubber does: a tail spun round keeps sliding instead of driving the car on.
    let even = |tyre: &mut TyreSpec| tyre.driving = tyre.cornering;
    even(&mut plan.front.wheel.tyre);
    if let Rear::Wishbones { corner, .. } = &mut plan.rear {
        even(&mut corner.wheel.tyre);
    }
}
const DRIFT_LOCK: f64 = 0.68;
const DRIFT_WHEELSPIN: f64 = 1.0;
const DRIFT_DIFFERENTIAL: Differential = Differential {
    preload: 150.0,
    lock: 0.6,
    bite: 120.0,
};

/// Sets what each spring holds at rest from the plan's own masses, so it stands at its sag.
fn balance(plan: &mut Plan) {
    let (front, rear) = plan.sprung_loads();
    plan.front.curves.load = front;
    if let Rear::Wishbones { corner, .. } = &mut plan.rear {
        corner.curves.load = rear;
    }
}
