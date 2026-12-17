//! What the dune buggy looks like: a two-seat rear-engine sand rail, built in code (ported from
//! vectorcraft's buggy model). Every part is written where it sits on the buggy as built, in the
//! buggy's own frame (x right, y up, forward -z), and says what carries it: the cage's skin over
//! its nodes (tubes with welded joints, hood and panels, dash, lights, radiator), so a crash bends
//! and tears them where the cage's beams yield and snap; or a rigid part (floor pan with the
//! seats and the arms' pivot brackets, bulkhead, rack, engine, wishbones, uprights, trailing arms, hubs and rims,
//! the steering wheel). Coilovers and half shafts are placed each frame between the real mount
//! points of the bodies they join, so springs squeeze and shafts follow the arms.

use crate::buggy::{
    self, ARM_PIVOT, CAGE_SIDE, FRONT_X, FRONT_Z, LOWER_BALL, LOWER_PIVOT, NODE_FRONT_TOWER,
    NODE_REAR_TOWER, RACK, RACK_END, REAR_X, REAR_Z, STEERING_ARM, UPPER_BALL, WHEEL_AT,
};
use crate::car::Carriers;
use crate::look::forms::{Kit, Piece, strut_mesh};
use crate::look::{Finish, Mesh};
use crate::rig::Rig;
use ::mesh::build::{Build, pod};
use glam::Vec3;
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use xpbd::DVec3;

const fn f(p: DVec3) -> Vec3 {
    Vec3::new(p.x as f32, p.y as f32, p.z as f32)
}

/// The cage's corners on the right, from buggy.rs.
const NOSE_LOW: Vec3 = f(buggy::NOSE_LOW);
const NOSE_TOP: Vec3 = f(buggy::NOSE_TOP);
const FLOOR_FRONT: Vec3 = f(buggy::FLOOR_FRONT);
const FLOOR_TOE: Vec3 = f(buggy::FLOOR_TOE);
const FLOOR_SEAT: Vec3 = f(buggy::FLOOR_SEAT);
const FLOOR_REAR: Vec3 = f(buggy::FLOOR_REAR);
const TAIL_LOW: Vec3 = f(buggy::TAIL_LOW);
const TAIL_TOP: Vec3 = f(buggy::TAIL_TOP);
const DASH: Vec3 = f(buggy::DASH);
const ROOF_FRONT: Vec3 = f(buggy::ROOF_FRONT);
const HOOP_LOW: Vec3 = f(buggy::HOOP_LOW);
const HOOP_MID: Vec3 = f(buggy::HOOP_MID);
const HOOP_TOP: Vec3 = f(buggy::HOOP_TOP);
const FRONT_TOWER: Vec3 = f(buggy::FRONT_TOWER);
const REAR_TOWER: Vec3 = f(buggy::REAR_TOWER);
/// The coilovers' mounts: top exactly on the frame's tower node, bottom on the wishbone or arm.
const FRONT_SHOCK: (Vec3, Vec3) = (FRONT_TOWER, Vec3::new(0.66, 0.26, -1.35));
const REAR_SHOCK: (Vec3, Vec3) = (REAR_TOWER, Vec3::new(0.6, 0.43, 1.08));
/// The coilover's body length, and the spring's seats from each eye (m).
const SHOCK_BODY: f32 = 0.34;
const SPRING_TOP: f32 = 0.07;
const SPRING_BOTTOM: f32 = 0.12;
/// Tyres: tread radius and width, and how tall the knobs stand (m).
const FRONT_RADIUS: f32 = buggy::FRONT_TYRE.0 as f32;
const REAR_RADIUS: f32 = buggy::REAR_TYRE.0 as f32;
const FRONT_WIDTH: f32 = buggy::FRONT_TYRE.1 as f32;
const REAR_WIDTH: f32 = buggy::REAR_TYRE.1 as f32;
const KNOB: f32 = 0.018;
/// A 15-inch rim's bead seat radius, and the rims' half widths.
const RIM: f32 = 0.1905;
const FRONT_RIM_HALF: f32 = 0.1;
const REAR_RIM_HALF: f32 = 0.125;
/// The driver's seat: its cushion's top, middle, and side.
const SEAT_TOP: f32 = (buggy::SEAT.0.y + buggy::SEAT.1.y) as f32;
const SEAT_AT: f32 = buggy::SEAT.0.z as f32;
const DRIVER_X: f32 = buggy::SEAT.0.x as f32;
/// Where the gearbox turns each half shaft (right side).
const DIFF_OUTPUT: Vec3 = Vec3::new(0.16, 0.43, 1.3);
const WHEEL_RIM: f32 = buggy::WHEEL_RIM as f32;

/// What carries each part. Corners are indexed left then right.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum On {
    Cage,
    LightBar,
    Headlights,
    TailLights,
    Floor,
    Bulkhead,
    Rack,
    Engine,
    Steering,
    Lower(usize),
    Upright(usize),
    Trailing(usize),
    FrontHub(usize),
    FrontRim(usize),
    RearHub(usize),
    RearRim(usize),
    /// Between an arm and the frame, placed each frame from their real mounts; the half shafts
    /// between the gearbox and the hub.
    FrontShock(usize, Piece),
    RearShock(usize, Piece),
    HalfShaft(usize, Piece),
}

/// A wheel's place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Corner {
    front: bool,
    /// 0 left, 1 right.
    side: usize,
}

impl Corner {
    const ALL: [Corner; 4] = [
        Corner {
            front: true,
            side: 0,
        },
        Corner {
            front: true,
            side: 1,
        },
        Corner {
            front: false,
            side: 0,
        },
        Corner {
            front: false,
            side: 1,
        },
    ];

    fn sign(self) -> f32 {
        if self.side == 0 { -1.0 } else { 1.0 }
    }

    fn mirror(self, p: Vec3) -> Vec3 {
        Vec3::new(p.x * self.sign(), p.y, p.z)
    }

    fn axle(self) -> Vec3 {
        if self.front {
            self.mirror(Vec3::new(FRONT_X as f32, FRONT_RADIUS, FRONT_Z as f32))
        } else {
            self.mirror(Vec3::new(REAR_X as f32, REAR_RADIUS, REAR_Z as f32))
        }
    }

    fn radius(self) -> f32 {
        if self.front {
            FRONT_RADIUS
        } else {
            REAR_RADIUS
        }
    }

    fn pivot(self) -> Vec3 {
        self.mirror(if self.front {
            f(LOWER_PIVOT)
        } else {
            f(ARM_PIVOT)
        })
    }

    /// The arm's hinge axis.
    fn hinge(self) -> Vec3 {
        if self.front {
            Vec3::NEG_Z * self.sign()
        } else {
            Vec3::X
        }
    }

    fn shock(self) -> (Vec3, Vec3) {
        let (top, bottom) = if self.front { FRONT_SHOCK } else { REAR_SHOCK };
        (self.mirror(top), self.mirror(bottom))
    }

    fn hub(self) -> On {
        if self.front {
            On::FrontHub(self.side)
        } else {
            On::RearHub(self.side)
        }
    }

    fn rim(self) -> On {
        if self.front {
            On::FrontRim(self.side)
        } else {
            On::RearRim(self.side)
        }
    }

    /// A rear half shaft's two ends: at the gearbox's output and inside the hub.
    fn shaft(self) -> (Vec3, Vec3) {
        (
            self.mirror(DIFF_OUTPUT),
            self.axle() - Vec3::X * self.sign() * 0.18,
        )
    }

    /// The brake disc's distance from the wheel's middle, inboard.
    fn disc_x(self) -> f32 {
        -self.sign() * 0.06
    }
}

/// The steering column's axis, and up and right across the wheel's face.
fn wheel_axes() -> (Vec3, Vec3, Vec3) {
    let facing = buggy::column().as_vec3();
    let up = (Vec3::Y - facing * facing.dot(Vec3::Y)).normalize_or(Vec3::Y);
    (facing, up, up.cross(facing))
}

/// Puts every part on its carrier.
pub fn dress(rig: &mut Rig, c: Carriers) {
    let mut meshes = all_parts().meshes();
    for corner in Corner::ALL {
        struts(rig, &c, &mut meshes, corner);
    }
    for (on, mesh) in meshes {
        let front = |i: usize| c.fronts.get(i);
        let rear = |i: usize| c.rears.get(i);
        let body = match on {
            On::Cage => {
                rig.skinned(c.nodes.clone(), mesh);
                continue;
            }
            On::FrontShock(..) | On::RearShock(..) | On::HalfShaft(..) => None,
            On::LightBar => c.loose.first().copied(),
            On::Headlights => c.loose.get(1).copied(),
            On::TailLights => c.loose.get(2).copied(),
            On::Floor => Some(c.floor),
            On::Bulkhead => Some(c.bulkhead),
            On::Rack => Some(c.rack),
            On::Engine => Some(c.engine),
            On::Steering => Some(c.steering),
            On::Lower(i) => front(i).map(|x| x.arm),
            On::Upright(i) => front(i).and_then(|x| x.upright),
            On::FrontHub(i) => front(i).map(|x| x.hub),
            On::FrontRim(i) => front(i).map(|x| x.rim),
            On::Trailing(i) => rear(i).map(|x| x.arm),
            On::RearHub(i) => rear(i).map(|x| x.hub),
            On::RearRim(i) => rear(i).map(|x| x.rim),
        };
        if let Some(body) = body {
            rig.rigid(body, mesh);
        }
    }
    // The upper wishbones' arms and the tie rods are beams: drawn along them while they hold.
    for fr in &c.fronts {
        let (arms, tie) = fr.links.split_at(fr.links.len().min(2));
        rig.rods(arms.to_vec(), 0.017, Finish::Cage.colour());
        rig.rods(tie.to_vec(), 0.012, Finish::Chrome.colour());
    }
}

/// A corner's coilover and (at the rear) half shaft, on the real mount points of the bodies
/// they join: the arm's eye first (a rigid part, whose turning says how the part twists).
fn struts(rig: &mut Rig, c: &Carriers, meshes: &mut BTreeMap<On, Mesh>, corner: Corner) {
    let i = corner.side;
    let on: fn(usize, Piece) -> On = if corner.front {
        On::FrontShock
    } else {
        On::RearShock
    };
    let tower = if corner.front {
        NODE_FRONT_TOWER
    } else {
        NODE_REAR_TOWER
    };
    let arm = if corner.front {
        c.fronts.get(i).map(|x| x.arm)
    } else {
        c.rears.get(i).map(|x| x.arm)
    };
    let mut pieces = |make: fn(usize, Piece) -> On| {
        [Piece::First, Piece::Second, Piece::Span].map(|p| meshes.remove(&make(i, p)))
    };
    let (top, bottom) = corner.shock();
    let shock = pieces(on);
    if let (Some(arm), Some(&node)) = (arm, c.nodes.get(i * CAGE_SIDE + tower)) {
        // The spring's share runs between its seats, which ride the two ends.
        let down = (bottom - top).normalize_or(Vec3::NEG_Y);
        let (mesh, shares) = strut_mesh(
            shock,
            bottom - down * SPRING_BOTTOM,
            top + down * SPRING_TOP,
        );
        rig.strut(
            [(arm, bottom.as_dvec3()), (node, top.as_dvec3())],
            mesh,
            shares,
        );
    }
    if !corner.front {
        let shaft = pieces(On::HalfShaft);
        if let Some(r) = c.rears.get(i) {
            let (from, to) = corner.shaft();
            let (mesh, shares) = strut_mesh(shaft, from, to);
            rig.strut(
                [(c.engine, from.as_dvec3()), (r.hub, to.as_dvec3())],
                mesh,
                shares,
            );
        }
    }
}

/// The cage's tubes, each a path through its corners: both sides, then the cross members.
fn frame_tubes() -> Vec<Vec<Vec3>> {
    let mut tubes = Vec::new();
    for side in [-1.0, 1.0] {
        let m = |p: Vec3| Vec3::new(p.x * side, p.y, p.z);
        let path = |points: &[Vec3]| points.iter().map(|p| m(*p)).collect::<Vec<_>>();
        tubes.extend([
            path(&[FLOOR_FRONT, FLOOR_TOE, FLOOR_SEAT, FLOOR_REAR, TAIL_LOW]),
            path(&[FLOOR_SEAT, HOOP_LOW, HOOP_MID, HOOP_TOP]),
            path(&[HOOP_TOP, ROOF_FRONT]),
            path(&[FLOOR_TOE, DASH, ROOF_FRONT]),
            path(&[HOOP_LOW, DASH]),
            path(&[DASH, NOSE_TOP, NOSE_LOW, FLOOR_FRONT]),
            path(&[FLOOR_FRONT, FRONT_TOWER, DASH]),
            path(&[HOOP_TOP, TAIL_TOP, TAIL_LOW]),
            path(&[HOOP_MID, TAIL_TOP]),
            path(&[FLOOR_REAR, REAR_TOWER, HOOP_MID]),
            path(&[REAR_TOWER, TAIL_TOP]),
        ]);
    }
    let across = |p: Vec3| vec![Vec3::new(-p.x, p.y, p.z), p];
    tubes.extend([
        across(NOSE_LOW),
        across(NOSE_TOP),
        across(DASH),
        across(ROOF_FRONT),
        across(HOOP_TOP),
        across(HOOP_MID),
        across(HOOP_LOW),
        across(FLOOR_TOE),
        across(FLOOR_SEAT),
        across(FLOOR_REAR),
        across(TAIL_LOW),
        across(TAIL_TOP),
        across(FRONT_TOWER),
        across(REAR_TOWER),
        across(FLOOR_FRONT),
        // The roof's diagonal.
        vec![
            Vec3::new(-ROOF_FRONT.x, ROOF_FRONT.y, ROOF_FRONT.z),
            HOOP_TOP,
        ],
    ]);
    tubes
}

/// A path cut into pieces no longer than `step`, so a skinned tube bends between its nodes.
fn finely(path: &[Vec3], step: f32) -> Vec<Vec3> {
    let mut out = Vec::new();
    for w in path.windows(2) {
        if let &[a, b] = w {
            let n = (a.distance(b) / step).ceil().max(1.0) as usize;
            out.extend((0..n).map(|k| a.lerp(b, k as f32 / n as f32)));
        }
    }
    out.extend(path.last());
    out
}

/// The cage, with welded joints, its panels, seats and steering.
fn chassis(kit: &mut Kit<On>) {
    let cage = kit.on(On::Cage, Finish::Cage);
    let mut joints: Vec<Vec3> = Vec::new();
    for path in frame_tubes() {
        cage.tube(&finely(&path, 0.25), 8, |_| 0.024);
        for p in path {
            if !joints.iter().any(|j| j.distance(p) < 0.01) {
                joints.push(p);
            }
        }
    }
    // A weld's bead round every joint.
    for j in joints {
        cage.ball(j, 0.03);
    }
    // Hinge brackets for the arms, and the coilovers' top mounts.
    for corner in Corner::ALL {
        let on = if corner.front {
            On::Bulkhead
        } else {
            On::Floor
        };
        let bracket = kit.on(on, Finish::Cage);
        for end in [-1.0, 1.0] {
            let at = corner.pivot() + corner.hinge() * end * if corner.front { 0.2 } else { 0.06 };
            bracket.block(at + Vec3::Y * 0.03, Vec3::new(0.02, 0.04, 0.02));
        }
        let (top, _) = corner.shock();
        kit.on(On::Cage, Finish::Cage)
            .block(top + Vec3::Y * 0.02, Vec3::new(0.03, 0.02, 0.03));
    }
    // The trailing arms' pivot tube.
    kit.on(On::Floor, Finish::Cage).rod(
        f(ARM_PIVOT) * Vec3::new(-1.0, 1.0, 1.0),
        f(ARM_PIVOT),
        0.03,
    );

    // Floor pan and firewall on the floor; the roof skin and nose plate on the cage.
    let panel = kit.on(On::Floor, Finish::Aluminium);
    panel.block(Vec3::new(0.0, 0.375, -0.3), Vec3::new(0.56, 0.006, 0.7));
    kit.on(On::Cage, Finish::Aluminium)
        .block(Vec3::new(0.0, 0.48, -1.95), Vec3::new(0.3, 0.006, 0.12));
    kit.on(On::Floor, Finish::Black)
        .block(Vec3::new(0.0, 0.78, 0.41), Vec3::new(0.6, 0.36, 0.006));
    let black = kit.on(On::Cage, Finish::Black);
    black.panel(6, 6, 0.006, |i, j| {
        let t = i as f32 / 5.0;
        let side = j as f32 / 5.0 * 2.0 - 1.0;
        let front = ROOF_FRONT.lerp(HOOP_TOP, t);
        Vec3::new(
            side * front.x * 0.98,
            front.y + 0.03 - 0.02 * side * side,
            front.z,
        )
    });
    // The dash.
    black.beam(
        Vec3::new(-0.55, 0.86, -0.86),
        Vec3::new(0.55, 0.86, -0.86),
        Vec3::new(0.0, 0.09, 0.03),
        Vec3::new(0.0, 0.01, 0.03),
    );
    // The fuel cell behind the seats.
    kit.on(On::Floor, Finish::Black)
        .block(Vec3::new(0.0, 0.62, 0.56), Vec3::new(0.32, 0.17, 0.12));

    // The hood over the nose, curving down to the bumper.
    kit.on(On::Cage, Finish::Paint).panel(9, 9, 0.006, |i, j| {
        let t = i as f32 / 8.0;
        let side = j as f32 / 8.0 * 2.0 - 1.0;
        let z = DASH.z + (NOSE_TOP.z + 0.02 - DASH.z) * t;
        let half = DASH.x + (NOSE_TOP.x - DASH.x) * t;
        let y =
            DASH.y + 0.05 + (NOSE_TOP.y - DASH.y) * t + 0.06 * (1.0 - side * side) * (1.0 - t * t);
        Vec3::new(side * half, y, z)
    });
    // Side panels between the floor rail and the door bar.
    let paint = kit.on(On::Cage, Finish::Paint);
    for side in [-1.0, 1.0] {
        paint.panel(2, 6, 0.005, |i, j| {
            let t = j as f32 / 5.0;
            let low = Vec3::new(FLOOR_TOE.x, 0.46, FLOOR_TOE.z)
                .lerp(Vec3::new(FLOOR_SEAT.x, 0.46, FLOOR_SEAT.z), t);
            let high = DASH.lerp(HOOP_LOW, t);
            let p = if i == 0 { low } else { low.lerp(high, 0.75) };
            Vec3::new((p.x + 0.03) * side, p.y, p.z)
        });
    }

    // Seats: bucket shells with their cushions (the driver's harness is the rider's straps).
    for x in [DRIVER_X, -DRIVER_X] {
        seat(kit.on(On::Floor, Finish::Seat), x);
    }

    // The steering column, from the wheel's hub down to the rack's pinion, and the wheel.
    let (facing, up, right) = wheel_axes();
    let wheel = f(WHEEL_AT);
    kit.on(On::Floor, Finish::Steel).tube(
        &[
            wheel - facing * 0.05,
            wheel - facing * 0.45,
            Vec3::new(DRIVER_X * 0.6, f(RACK).y + 0.04, f(RACK).z + 0.06),
        ],
        10,
        |_| 0.016,
    );
    let rim = |angle: f32| wheel + (up * angle.cos() + right * angle.sin()) * WHEEL_RIM;
    let steer = kit.on(On::Steering, Finish::Rubber);
    let rim_path: Vec<Vec3> = (0..=40).map(|k| rim(k as f32 / 40.0 * TAU)).collect();
    steer.tube(&rim_path, 8, |_| 0.016);
    let hub = wheel - facing * 0.03;
    let spokes = kit.on(On::Steering, Finish::Aluminium);
    for angle in [-FRAC_PI_2, FRAC_PI_2, PI] {
        spokes.tube(&[hub, rim(angle)], 6, |_| 0.011);
    }
    spokes.lathe(
        hub,
        facing,
        &[(-0.04, 0.035), (0.02, 0.035), (0.03, 0.0)],
        16,
        false,
    );
    // Pedals on the floor ahead of the driver's feet.
    let pedals = kit.on(On::Floor, Finish::Aluminium);
    for x in [-0.46, -0.26] {
        let pivot = Vec3::new(x, 0.39, -0.86);
        let pad = Vec3::new(x, 0.52, -0.8);
        pedals.rod(pivot, pad, 0.01);
        pedals.block(pad, Vec3::new(0.04, 0.05, 0.006));
    }
    // The rack's housing on the bulkhead, with rubber boots at its ends, and its bar.
    let rack = f(RACK);
    kit.on(On::Bulkhead, Finish::Aluminium).rod(
        rack - Vec3::X * 0.24,
        rack + Vec3::X * 0.24,
        0.028,
    );
    for side in [-1.0, 1.0] {
        kit.on(On::Bulkhead, Finish::Rubber).cone(
            rack + Vec3::X * side * 0.24,
            rack + Vec3::X * side * 0.3,
            0.025,
            0.012,
        );
    }
    let end = RACK_END as f32;
    kit.on(On::Rack, Finish::Chrome)
        .rod(rack - Vec3::X * end, rack + Vec3::X * end, 0.012);
}

/// A bucket seat at `x`.
fn seat(shell: &mut Build, x: f32) {
    let base: Vec<(Vec3, Vec3)> = (0..5)
        .map(|k| {
            let t = k as f32 / 4.0;
            let z = SEAT_AT - 0.22 + 0.44 * t;
            (
                Vec3::new(x, SEAT_TOP - 0.035 - 0.02 * t, z),
                Vec3::new(0.21, 0.035, 3.0),
            )
        })
        .collect();
    pod(shell, &base, (Vec3::X, Vec3::Y), 14);
    let recline = Vec3::new(0.0, 1.0, 0.28).normalize();
    let back_axis = Vec3::X.cross(recline).normalize();
    let back: Vec<(Vec3, Vec3)> = (0..6)
        .map(|k| {
            let t = k as f32 / 5.0;
            let centre = Vec3::new(x, SEAT_TOP, SEAT_AT + 0.24) + recline * (0.05 + 0.72 * t);
            (centre, Vec3::new(0.2 - 0.03 * t, 0.04, 3.0))
        })
        .collect();
    pod(shell, &back, (Vec3::X, back_axis), 14);
    // Side bolsters along the base and the back.
    for side in [-1.0, 1.0] {
        let edge = Vec3::X * side * 0.2;
        shell.hose(
            &[
                Vec3::new(x, SEAT_TOP + 0.02, SEAT_AT - 0.18) + edge,
                Vec3::new(x, SEAT_TOP + 0.05, SEAT_AT + 0.15) + edge,
                Vec3::new(x, SEAT_TOP + 0.12, SEAT_AT + 0.28) + edge,
                Vec3::new(x, SEAT_TOP, SEAT_AT + 0.24) + recline * 0.6 + edge * 0.85,
            ],
            0.035,
        );
    }
}

/// The twin behind the gearbox, its intake and exhaust; the radiator and fan above it on the
/// cage.
fn engine(kit: &mut Kit<On>) {
    let cases = kit.on(On::Engine, Finish::Cases);
    // Gearbox and bell housing, then the block, its sump and the head.
    cases.block(
        Vec3::new(0.0, DIFF_OUTPUT.y, DIFF_OUTPUT.z),
        Vec3::new(0.16, 0.13, 0.13),
    );
    cases.lathe(
        Vec3::new(0.0, 0.5, DIFF_OUTPUT.z + 0.1),
        Vec3::Z,
        &[(0.0, 0.12), (0.18, 0.17), (0.26, 0.17)],
        20,
        false,
    );
    cases.block(Vec3::new(0.0, 0.54, 1.72), Vec3::new(0.19, 0.16, 0.25));
    cases.block(Vec3::new(0.0, 0.36, 1.72), Vec3::new(0.15, 0.05, 0.2));
    let alu = kit.on(On::Engine, Finish::Aluminium);
    alu.block(Vec3::new(0.0, 0.77, 1.72), Vec3::new(0.16, 0.07, 0.22));
    for k in 0..7 {
        // Cooling fins round the cylinders.
        let z = 1.54 + k as f32 * 0.06;
        alu.block(Vec3::new(0.0, 0.69, z), Vec3::new(0.18, 0.004, 0.02));
    }
    kit.on(On::Engine, Finish::Black)
        .block(Vec3::new(0.0, 0.87, 1.72), Vec3::new(0.13, 0.03, 0.19));
    // Intake on the left: throttle bodies into a round filter.
    let rubber = kit.on(On::Engine, Finish::Rubber);
    for z in [1.62, 1.82] {
        rubber.hose(
            &[
                Vec3::new(-0.15, 0.8, z),
                Vec3::new(-0.24, 0.86, z),
                Vec3::new(-0.27, 0.95, 1.72),
            ],
            0.025,
        );
    }
    kit.on(On::Engine, Finish::Paint).lathe(
        Vec3::new(-0.28, 1.0, 1.72),
        Vec3::Y,
        &[(0.0, 0.0), (0.0, 0.09), (0.16, 0.09), (0.16, 0.0)],
        20,
        true,
    );
    // Exhaust: two headers from the head's right side into a silencer past the tail.
    let header = kit.on(On::Engine, Finish::Header);
    for z in [1.62, 1.82] {
        header.hose(
            &[
                Vec3::new(0.15, 0.74, z),
                Vec3::new(0.27, 0.72, z),
                Vec3::new(0.3, 0.8, z + 0.12),
                Vec3::new(0.3, 0.86, 1.92),
            ],
            0.022,
        );
    }
    kit.on(On::Engine, Finish::Steel).lathe(
        Vec3::new(0.3, 0.88, 1.9),
        Vec3::Z,
        &[
            (0.0, 0.03),
            (0.04, 0.075),
            (0.36, 0.075),
            (0.4, 0.035),
            (0.46, 0.03),
        ],
        20,
        false,
    );
    // The radiator above the engine, leaning back, with its fan.
    kit.on(On::Cage, Finish::Cases).beam(
        Vec3::new(-0.3, 1.04, 1.48),
        Vec3::new(0.3, 1.04, 1.48),
        Vec3::new(0.0, 0.16, -0.05),
        Vec3::new(0.0, 0.02, 0.03),
    );
    kit.on(On::Cage, Finish::Black).lathe(
        Vec3::new(0.0, 1.02, 1.52),
        Vec3::new(0.0, -0.3, 1.0).normalize(),
        &[(0.0, 0.0), (0.0, 0.15), (0.05, 0.15), (0.05, 0.0)],
        24,
        true,
    );
}

/// The light bar on the roof, the headlights in the nose and the tail lights.
fn lights(kit: &mut Kit<On>) {
    let front = ROOF_FRONT + Vec3::new(0.0, 0.06, -0.02);
    kit.on(On::LightBar, Finish::Black).block(
        Vec3::new(0.0, front.y, front.z),
        Vec3::new(0.42, 0.035, 0.03),
    );
    kit.on(On::LightBar, Finish::Lamp).block(
        Vec3::new(0.0, front.y, front.z - 0.031),
        Vec3::new(0.4, 0.025, 0.002),
    );
    let lamp = kit.on(On::Headlights, Finish::Lamp);
    for side in [-1.0, 1.0] {
        lamp.lathe(
            Vec3::new(side * 0.2, 0.62, -1.97),
            Vec3::NEG_Z,
            &[(0.0, 0.0), (0.0, 0.045), (0.02, 0.04), (0.03, 0.0)],
            20,
            true,
        );
    }
    let tail = kit.on(On::TailLights, Finish::Tail);
    for side in [-1.0, 1.0] {
        tail.block(
            Vec3::new(side * 0.36, 0.95, TAIL_TOP.z + 0.03),
            Vec3::new(0.05, 0.025, 0.01),
        );
    }
}

/// Each corner's arm: the front lower wishbone, or the rear trailing arm.
fn arm(kit: &mut Kit<On>, corner: Corner) {
    let (_, bottom) = corner.shock();
    if corner.front {
        let b = kit.on(On::Lower(corner.side), Finish::Cage);
        let ball = corner.mirror(f(LOWER_BALL));
        for end in [-1.0, 1.0] {
            let bush = corner.pivot() + corner.hinge() * end * 0.2;
            b.tube(&[bush, ball], 10, |_| 0.02);
            b.lathe(bush, Vec3::Z, &[(-0.03, 0.026), (0.03, 0.026)], 12, false);
        }
        // A gusset plate across the arm, which carries the shock's mount.
        b.beam(
            corner.pivot().lerp(ball, 0.45),
            bottom,
            Vec3::Y * 0.008,
            Vec3::Z * 0.05,
        );
        b.lathe(ball, Vec3::Y, &[(-0.025, 0.03), (0.025, 0.03)], 12, false);
    } else {
        // A boxed arm from its hinge, inside the tyre, to the hub's carrier.
        let on = On::Trailing(corner.side);
        let b = kit.on(on, Finish::Cage);
        let pivot = corner.pivot();
        let carrier = corner.mirror(Vec3::new(0.66, 0.405, 1.35));
        let path = [pivot, corner.mirror(Vec3::new(0.55, 0.43, 1.0)), carrier];
        for w in path.windows(2) {
            if let &[from, to] = w {
                b.beam(from, to, Vec3::X * 0.025, Vec3::Y * 0.06);
            }
        }
        b.lathe(pivot, Vec3::X, &[(-0.07, 0.035), (0.07, 0.035)], 14, false);
        b.block(bottom, Vec3::new(0.03, 0.03, 0.03));
        kit.on(on, Finish::Aluminium).lathe(
            carrier,
            Vec3::X * corner.sign(),
            &[(0.0, 0.09), (0.12, 0.06), (0.16, 0.05)],
            16,
            false,
        );
        caliper(kit.on(on, Finish::Paint), corner);
    }
}

/// A front upright: from ball joint to ball joint, with its spindle, steering arm and caliper.
fn upright(kit: &mut Kit<On>, corner: Corner) {
    let on = On::Upright(corner.side);
    let lower = corner.mirror(f(LOWER_BALL));
    let upper = corner.mirror(f(UPPER_BALL));
    let axle = corner.axle();
    let b = kit.on(on, Finish::Aluminium);
    let middle = (lower + upper) * 0.5;
    b.tube(
        &[lower, middle + Vec3::X * corner.sign() * -0.02, upper],
        10,
        |t| 0.035 - 0.01 * (t - 0.5).abs(),
    );
    b.beam(
        middle,
        axle - Vec3::X * corner.sign() * 0.06,
        Vec3::Y * 0.05,
        Vec3::Z * 0.035,
    );
    b.lathe(
        axle - Vec3::X * corner.sign() * 0.08,
        Vec3::X * corner.sign(),
        &[(0.0, 0.05), (0.1, 0.045)],
        14,
        false,
    );
    b.beam(
        middle - Vec3::Y * 0.02,
        corner.mirror(f(STEERING_ARM)),
        Vec3::Y * 0.018,
        Vec3::X * 0.012,
    );
    caliper(kit.on(on, Finish::Paint), corner);
}

/// A brake caliper over the top-rear of the disc.
fn caliper(b: &mut Build, corner: Corner) {
    let at = corner.axle() + Vec3::new(corner.disc_x(), 0.12, 0.06);
    b.block(at, Vec3::new(0.03, 0.04, 0.05));
}

/// A coilover between its mounts as built: body and reservoir from the top eye (riding the
/// frame), rod from the bottom eye (riding the arm), the spring between its seats.
fn coilover(kit: &mut Kit<On>, corner: Corner) {
    let on = |p: Piece| {
        if corner.front {
            On::FrontShock(corner.side, p)
        } else {
            On::RearShock(corner.side, p)
        }
    };
    let (top, bottom) = corner.shock();
    let down = (bottom - top).normalize_or(Vec3::NEG_Y);
    let length = top.distance(bottom);
    let body = kit.on(on(Piece::Second), Finish::Anodised);
    body.lathe(
        top,
        down,
        &[
            (-0.02, 0.0),
            (-0.02, 0.022),
            (0.02, 0.022),
            (0.03, 0.03),
            (SHOCK_BODY, 0.03),
            (SHOCK_BODY + 0.01, 0.0),
        ],
        16,
        false,
    );
    let side = down.any_orthonormal_vector();
    body.lathe(
        top + side * 0.05 + down * 0.02,
        down,
        &[(0.0, 0.0), (0.0, 0.022), (0.2, 0.022), (0.2, 0.0)],
        12,
        false,
    );
    body.lathe(
        top + down * SPRING_TOP,
        down,
        &[(-0.008, 0.05), (0.008, 0.05)],
        20,
        false,
    );
    let rod = kit.on(on(Piece::First), Finish::Chrome);
    rod.rod(bottom, bottom - down * (length - SHOCK_BODY * 0.6), 0.011);
    rod.lathe(
        bottom - down * SPRING_BOTTOM,
        down,
        &[(-0.008, 0.05), (0.008, 0.05)],
        20,
        false,
    );
    let across = down.cross(side);
    let (from, to) = (SPRING_TOP, length - SPRING_BOTTOM);
    let path: Vec<Vec3> = (0..=72)
        .map(|k| {
            let t = k as f32 / 72.0;
            let (s, c) = (t * 9.0 * TAU).sin_cos();
            top + down * (from + (to - from) * t) + (side * c + across * s) * 0.042
        })
        .collect();
    kit.on(on(Piece::Span), Finish::Spring)
        .tube(&path, 5, |_| 0.008);
}

/// A rear half shaft from the gearbox to the hub, with rubber boots at its joints.
fn half_shaft(kit: &mut Kit<On>, corner: Corner) {
    let on = |p: Piece| On::HalfShaft(corner.side, p);
    let (from, to) = corner.shaft();
    kit.on(on(Piece::Span), Finish::Steel).rod(from, to, 0.016);
    let along = (to - from).normalize_or(Vec3::X);
    kit.on(on(Piece::First), Finish::Rubber)
        .cone(from, from + along * 0.09, 0.04, 0.018);
    kit.on(on(Piece::Second), Finish::Rubber)
        .cone(to, to - along * 0.09, 0.04, 0.018);
}

/// A wheel: knobbly tyre, beadlock rim with its bolts, spokes, hub and disc.
fn wheel(kit: &mut Kit<On>, corner: Corner) {
    let axle = corner.axle();
    let radius = corner.radius();
    let (width, rim_half) = if corner.front {
        (FRONT_WIDTH, FRONT_RIM_HALF)
    } else {
        (REAR_WIDTH, REAR_RIM_HALF)
    };
    let half = width * 0.5;
    let carcass = radius - KNOB;
    let at = |x: f32, r: f32, phi: f32| axle + Vec3::new(x, r * phi.sin(), r * phi.cos());
    // The carcass: square-shouldered, its tread under the knobs' tops, which are where the
    // tyre model has the ground.
    let profile = [
        (-rim_half, RIM + 0.012),
        (-half * 0.98, RIM + 0.05),
        (-half, carcass - 0.07),
        (-half * 0.93, carcass - 0.02),
        (-half * 0.75, carcass),
        (0.0, carcass + 0.003),
        (half * 0.75, carcass),
        (half * 0.93, carcass - 0.02),
        (half, carcass - 0.07),
        (half * 0.98, RIM + 0.05),
        (rim_half, RIM + 0.012),
    ];
    let tyre = kit.on(corner.rim(), Finish::Rubber);
    tyre.lathe(axle, Vec3::X, &profile, 40, false);
    // Knobs: staggered blocks across the tread, and shoulder blocks down the sidewall.
    let rows = 24;
    let columns: [(f32, f32, bool); 4] = [
        (-0.62, 0.17, false),
        (-0.2, 0.17, true),
        (0.2, 0.17, false),
        (0.62, 0.17, true),
    ];
    for row in 0..rows {
        let phi = row as f32 / rows as f32 * TAU;
        for &(centre, size, stagger) in &columns {
            let phi = phi
                + if stagger {
                    TAU / rows as f32 * 0.5
                } else {
                    0.0
                };
            let along = 0.04 / radius;
            let x = centre * half;
            let w = size * half;
            let corner_at = |sx: f32, sp: f32, top: bool| {
                let r = if top { radius } else { carcass - 0.004 };
                let shrink = if top { 0.85 } else { 1.0 };
                at(x + sx * w * shrink, r, phi + sp * along * shrink)
            };
            tyre.hexa([
                corner_at(-1.0, -1.0, false),
                corner_at(1.0, -1.0, false),
                corner_at(1.0, 1.0, false),
                corner_at(-1.0, 1.0, false),
                corner_at(-1.0, -1.0, true),
                corner_at(1.0, -1.0, true),
                corner_at(1.0, 1.0, true),
                corner_at(-1.0, 1.0, true),
            ]);
        }
        for side in [-1.0, 1.0] {
            if (row % 2 == 0) == (side > 0.0) {
                let p = |r: f32, sp: f32, x: f32| at(side * x, r, phi + sp * 0.03 / radius);
                tyre.hexa([
                    p(carcass - 0.075, -1.0, half - 0.004),
                    p(carcass - 0.075, 1.0, half - 0.004),
                    p(carcass - 0.01, 1.0, half * 0.9 - 0.004),
                    p(carcass - 0.01, -1.0, half * 0.9 - 0.004),
                    p(carcass - 0.075, -1.0, half + 0.012),
                    p(carcass - 0.075, 1.0, half + 0.012),
                    p(carcass - 0.005, 1.0, half * 0.92 + 0.012),
                    p(carcass - 0.005, -1.0, half * 0.92 + 0.012),
                ]);
            }
        }
    }
    // The rim: a barrel, dished so the hub sits outboard.
    let out = corner.sign();
    kit.on(corner.rim(), Finish::Anodised).lathe(
        axle,
        Vec3::X,
        &[
            (-rim_half, RIM - 0.012),
            (-rim_half, RIM + 0.016),
            (-rim_half + 0.008, RIM + 0.016),
            (-rim_half + 0.012, RIM - 0.004),
            (rim_half - 0.012, RIM - 0.004),
            (rim_half - 0.008, RIM + 0.016),
            (rim_half, RIM + 0.016),
            (rim_half, RIM - 0.012),
            (0.0, RIM - 0.02),
            (-rim_half, RIM - 0.012),
        ],
        32,
        true,
    );
    // The beadlock ring on the outer face, with its bolts.
    let face = axle + Vec3::X * out * (rim_half + 0.006);
    kit.on(corner.rim(), Finish::Aluminium).lathe(
        face,
        Vec3::X,
        &[
            (-0.006, RIM - 0.01),
            (-0.006, RIM + 0.03),
            (0.006, RIM + 0.03),
            (0.006, RIM - 0.01),
        ],
        32,
        true,
    );
    let bolts = kit.on(corner.rim(), Finish::Chrome);
    for k in 0..16 {
        let phi = k as f32 / 16.0 * TAU;
        let centre = face
            + Vec3::new(
                out * 0.008,
                (RIM + 0.012) * phi.sin(),
                (RIM + 0.012) * phi.cos(),
            );
        bolts.lathe(centre, Vec3::X, &[(0.0, 0.007), (0.006, 0.006)], 6, false);
    }
    // Eight spokes from the rim to the hub, set outboard.
    let spokes_at = axle + Vec3::X * out * (rim_half - 0.03);
    kit.on(corner.rim(), Finish::Anodised).disc(
        spokes_at,
        0.012,
        &[0.06, 0.09, RIM - 0.03, RIM - 0.008],
        16,
        |row, sector| row != 1 || sector % 2 == 0,
        |_| 0.0,
    );
    // The hub: lug nuts, its cap, and the drilled disc inboard.
    let nuts = kit.on(corner.hub(), Finish::Chrome);
    for k in 0..5 {
        let phi = k as f32 / 5.0 * TAU;
        let centre = spokes_at + Vec3::new(out * 0.014, 0.05 * phi.sin(), 0.05 * phi.cos());
        nuts.lathe(
            centre,
            Vec3::X * out,
            &[(0.0, 0.011), (0.018, 0.009)],
            6,
            true,
        );
    }
    kit.on(corner.hub(), Finish::Black).lathe(
        spokes_at + Vec3::X * out * 0.012,
        Vec3::X * out,
        &[(0.0, 0.0), (0.0, 0.035), (0.03, 0.03), (0.035, 0.0)],
        16,
        true,
    );
    kit.on(corner.hub(), Finish::Steel).disc(
        axle + Vec3::X * corner.disc_x(),
        0.006,
        &[0.06, 0.1, 0.12, 0.145],
        24,
        |row, sector| row != 1 || sector % 3 != 0,
        |_| 0.0,
    );
}

/// Every part of the buggy, on what carries it.
fn all_parts() -> Kit<On> {
    let mut kit = Kit::default();
    chassis(&mut kit);
    engine(&mut kit);
    lights(&mut kit);
    for corner in Corner::ALL {
        arm(&mut kit, corner);
        wheel(&mut kit, corner);
        coilover(&mut kit, corner);
        if corner.front {
            upright(&mut kit, corner);
        } else {
            half_shaft(&mut kit, corner);
        }
    }
    kit
}
