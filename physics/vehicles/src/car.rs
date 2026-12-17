//! A four-wheeled vehicle built from a `Plan`: the dune buggy (`buggy.rs`) and the road coupé
//! (`coupe.rs`) are two plans for this one builder. Vehicle-local axes: x right, y up, forward
//! -z; the origin is on the ground midway between the axles, laden at sag.
//!
//! The structure is heavy nodes joined by plastic beams (a cage's tubes, or a body shell's sills,
//! rails, pillars and roof), mirrored left and right. Rigid parts are beamed into it on brackets:
//! the floor pan, the front bulkhead or subframe (lower wishbone pivots, upper wishbone bushes,
//! steering rack), the engine, and for a car with wishbones at the rear a rear subframe. Each
//! wishbone corner is an upright held by a lower wishbone (a sprung hinge that bends for good),
//! an upper wishbone of two beams and a tie rod (front: from the rack; rear: a toe link from the
//! subframe): bend a beam and the wheel's camber or toe changes for good. A rear may instead ride
//! on sprung trailing arms. Anti-roll bars tie the two wheels of an axle, the differential may
//! be open or limited in slip, and panels, lights and glass hang on clips or welds that bend and
//! then snap.

use xpbd::{BodyId, Collider, DQuat, DVec3, Drive, Error, JointId, JointKind, Shape, Sim};

use crate::engine::{Engine, Spec};
use crate::keys::Pace;
use crate::look::Finish;
use crate::rider::{Holds, Pose, Rider, Stance, seat_collider};
use crate::rig::{Member, Rig, STEEL, VEHICLE};
use crate::suspension::{Curves, Strut};
use crate::wheel::{Wheel, WheelSpec};
use crate::{Controls, Ground, smooth};

/// How far past the rack's lock a steered upright may turn before its stop (rad). The tie rod
/// gives a little under load, so the wheel runs a few degrees past the lock the rack sets
/// before the knuckle meets its stop; without one, a wheel struck on its leading edge (a rail's
/// end or a post at 5 m/s) was turned past where the steering arm and tie rod line up, and
/// stayed turned 47 degrees on the far side of that, the rack centred and nothing bent.
const STOP_PAST_LOCK: f64 = 0.1;

/// A rigid part beamed into the structure: where its centre of mass is, its mass and principal
/// inertia, the box it collides as (if it does), and the bracket points on it, each beamed to
/// the `count` nearest nodes.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub at: DVec3,
    pub mass: f64,
    pub inertia: DVec3,
    pub half: Option<DVec3>,
    pub brackets: Vec<DVec3>,
    pub count: usize,
}

/// One wishbone corner, given for the right side (the left mirrors it).
#[derive(Debug, Clone, PartialEq)]
pub struct Corner {
    /// The wheel's centre.
    pub centre: DVec3,
    /// The lower wishbone: its pivot on the carrier (the hinge runs fore and aft through it), the
    /// ball joint under the upright, and its mass and principal inertia.
    pub lower_pivot: DVec3,
    pub lower_ball: DVec3,
    pub lower: (f64, DVec3),
    /// The upper wishbone: its two bushes on the carrier and the ball joint on the upright.
    pub upper_bushes: [DVec3; 2],
    pub upper_ball: DVec3,
    /// The tie rod or toe link: its inner end (on the rack, or on the carrier) and its outer end
    /// on the upright's steering arm.
    pub link: [DVec3; 2],
    /// The upright: centre, mass, principal inertia.
    pub upright: (DVec3, f64, DVec3),
    pub curves: Curves,
    /// The lower wishbone on its pivots bends for good (N·m) and snaps (rad).
    pub yields: (f64, f64),
    pub wheel: WheelSpec,
}

/// The rear suspension.
#[derive(Debug, Clone, PartialEq)]
// A plan is built once a vehicle; nothing is gained by boxing its parts.
#[allow(clippy::large_enum_variant)]
pub enum Rear {
    /// Trailing arms pivoted on the floor pan, whose `brackets` beside the pivots are beamed to
    /// the `count` nearest nodes.
    Trailing {
        centre: DVec3,
        pivot: DVec3,
        /// The arm's mass and principal inertia.
        arm: (f64, DVec3),
        curves: Curves,
        yields: (f64, f64),
        wheel: WheelSpec,
        brackets: Vec<DVec3>,
        count: usize,
    },
    /// Double wishbones on a rear subframe, a toe link in place of the tie rod.
    Wishbones { subframe: Part, corner: Corner },
}

/// The steering: a rack sliding across the bulkhead, and the hands that move it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Steering {
    /// The rack's centre and how far it slides each way (m); the front wheels' angle at full
    /// travel (rad).
    pub rack: DVec3,
    pub travel: f64,
    pub lock: f64,
    /// A full key asks for the angle of the circle that takes `share` of the front tyres' grip at
    /// this speed, plus `more` radians: never more than the tyres can use.
    pub wheelbase: f64,
    pub share: f64,
    pub more: f64,
    /// How fast the hands move the rack (m/s), and the rack's drive.
    pub speed: f64,
    pub drive: Drive,
    /// The steering wheel's centre, its rim radius, the column's axis (up and back towards the
    /// driver) and how far the wheel turns for the rack's full travel (rad).
    pub wheel_at: DVec3,
    pub wheel_rim: f64,
    pub column: DVec3,
    pub wheel_lock: f64,
}

/// A driver's place: without one in the plan the car answers its controls with nobody aboard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seat {
    /// The seat cushion: centre and half size.
    pub cushion: (DVec3, DVec3),
    /// Where the driver's pelvis sits and how far the trunk leans back (rad).
    pub pelvis: DVec3,
    pub recline: f64,
    /// Where the feet rest, on the pedals.
    pub pedals: [DVec3; 2],
    /// The harness: the two nodes (right-side numbering; the first is the left side's, the
    /// second the right's) the shoulder straps hang from, where they meet the torso, and where
    /// the lap straps leave the floor.
    pub hoop: usize,
    pub shoulders: [DVec3; 2],
    pub lap: [DVec3; 2],
    pub harness: Member,
    /// What tears a hand off the wheel and a foot off its pedal (N).
    pub grips: (f64, f64),
}

/// How a part that can come off is held.
#[derive(Debug, Clone, PartialEq)]
pub enum Hold {
    /// Tabs on the part, each beamed to the `count` nearest nodes: they bend, then snap.
    Clips {
        tabs: Vec<DVec3>,
        count: usize,
        member: Member,
    },
    /// Welded to a rigid part at a point: bending for good (N·m) and snapping (rad).
    Weld {
        to: Carrier,
        at: DVec3,
        yields: (f64, f64),
    },
}

/// A rigid part of the car something can be welded to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carrier {
    Floor,
    Bulkhead,
    Engine,
}

/// A part that can be knocked off and keeps colliding: a light, a panel, a pane of glass. A
/// solid box.
#[derive(Debug, Clone, PartialEq)]
pub struct Loose {
    pub name: &'static str,
    pub at: DVec3,
    pub mass: f64,
    pub half: DVec3,
    pub hold: Hold,
}

/// The differential between the driven wheels. Open: each gets half the torque. Limited: its
/// plates also carry up to `preload` plus `lock` times the torque going through (N·m) from the
/// faster wheel to the slower, building at `bite` N·m per rad/s the two differ by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Differential {
    pub preload: f64,
    pub lock: f64,
    pub bite: f64,
}

impl Differential {
    pub const OPEN: Differential = Differential {
        preload: 0.0,
        lock: 0.0,
        bite: 0.0,
    };
}

/// The bodies a plan's look hangs on. Fronts and rears are left, then right; the nodes are the
/// right side's (in the plan's order) mirrored, left first.
pub struct Carriers {
    pub nodes: Vec<BodyId>,
    /// Parts that can be knocked off, in the plan's order.
    pub loose: Vec<BodyId>,
    pub floor: BodyId,
    pub bulkhead: BodyId,
    pub rack: BodyId,
    pub engine: BodyId,
    pub steering: BodyId,
    pub fronts: Vec<Hung>,
    pub rears: Vec<Hung>,
}

/// A corner's bodies: the arm (lower wishbone or trailing arm), the upright (a wishbone corner
/// has one), the wheel's hub and rim, and the beams standing for the upper wishbone's two arms
/// and the tie rod or toe link, in that order.
#[derive(Debug, Clone)]
pub struct Hung {
    pub arm: BodyId,
    pub upright: Option<BodyId>,
    pub hub: BodyId,
    pub rim: BodyId,
    pub links: Vec<xpbd::BeamId>,
}

/// Everything a four-wheeled vehicle is.
#[derive(Debug, Clone)]
pub struct Plan {
    /// The structure's nodes on the right (the left mirrors them): point and mass.
    pub nodes: Vec<(DVec3, f64)>,
    /// Its members on each side, by right-side node number; every node is also joined to its
    /// mirror image. Then every other pair of nodes closer than `web` is joined, and the
    /// `braces` (numbered over both sides, left first) longer than that.
    pub tubes: Vec<(usize, usize)>,
    /// Crumple zones: right-side nodes whose members flow at this share of the frame's yield
    /// force (a member between two of them at the lesser share).
    pub soft: Vec<(usize, f64)>,
    pub web: f64,
    pub braces: Vec<(usize, usize)>,
    pub frame: Member,
    /// What holds the rigid parts in the structure.
    pub mounts: Member,
    pub floor: Part,
    pub bulkhead: Part,
    pub engine_block: Part,
    pub seat: Option<Seat>,
    pub steering: Steering,
    pub front: Corner,
    pub rear: Rear,
    /// Upper wishbone arms, tie rods and toe links: they bend before the structure does.
    pub links: Member,
    /// Anti-roll bars, front and rear: N at each wheel per metre the two wheels' travel differs.
    pub bars: (f64, f64),
    pub engine: &'static Spec,
    pub differential: Differential,
    /// Whether the final drive sits in the rear subframe (its reaction goes there) rather than
    /// in a transaxle on the engine.
    pub drive_in_subframe: bool,
    /// The driven wheels spinning this much faster than the road (as a share of its speed) ease
    /// the throttle.
    pub wheelspin: f64,
    /// Drag and downforce: N per (m/s)².
    pub drag: f64,
    pub downforce: f64,
    /// How fast the brakes go on and come off (share a second), and for each axle the share
    /// of road speed a wheel must keep: the brake lets go from the second number down to the
    /// first. None: that axle's brakes are never eased.
    pub squeeze: (f64, f64),
    pub release: [Option<(f64, f64)>; 2],
    /// The handbrake's torque on each rear wheel (N·m).
    pub handbrake: f64,
    pub loose: Vec<Loose>,
    /// How a game should ease held keys for this vehicle (`keys::Eased`).
    pub keys: Pace,
    /// Wheel speeds (for the brakes' easing, the traction control, the differential and the
    /// clutch) are read against the floor pan rather than each wheel's own carrier: an upright
    /// shivers under a road car's brake torque, and read against it a braked wheel seems to
    /// turn slower than it does.
    pub steady_wheel_speeds: bool,
    /// Draws the vehicle: adds its looks to the rig, on the bodies given.
    pub dress: Option<fn(&mut Rig, Carriers)>,
}

impl Plan {
    /// The plan's mass (kg) and centre of mass, the driver (80 kg at the seat) included.
    pub fn balance(&self) -> (f64, DVec3) {
        let mut all: Vec<(f64, DVec3)> = Vec::new();
        for &(p, m) in &self.nodes {
            all.push((2.0 * m, DVec3::new(0.0, p.y, p.z)));
        }
        for part in [&self.floor, &self.bulkhead, &self.engine_block] {
            all.push((part.mass, part.at));
        }
        let corner = |c: &Corner| {
            let wheel = c.wheel.rim_mass + c.wheel.hub_mass;
            let mid = (c.lower_pivot + c.lower_ball) / 2.0;
            [
                (c.lower.0, mid),
                (c.upright.1, c.upright.0),
                (wheel, c.centre),
            ]
            .map(|(m, p)| (2.0 * m, DVec3::new(0.0, p.y, p.z)))
        };
        all.extend(corner(&self.front));
        match &self.rear {
            Rear::Trailing {
                centre,
                pivot,
                arm,
                wheel,
                ..
            } => {
                let mid = (*pivot + *centre) / 2.0;
                let wheel = wheel.rim_mass + wheel.hub_mass;
                all.push((2.0 * arm.0, DVec3::new(0.0, mid.y, mid.z)));
                all.push((2.0 * wheel, DVec3::new(0.0, centre.y, centre.z)));
            }
            Rear::Wishbones {
                subframe,
                corner: c,
            } => {
                all.push((subframe.mass, subframe.at));
                all.extend(corner(c));
            }
        }
        all.extend(self.loose.iter().map(|l| (l.mass, l.at)));
        if let Some(seat) = &self.seat {
            all.push((80.0, seat.pelvis + DVec3::new(0.0, 0.15, -0.15)));
        }
        let mass: f64 = all.iter().map(|x| x.0).sum();
        let at = all.iter().map(|&(m, p)| p * m).sum::<DVec3>() / mass.max(1.0);
        (mass, at)
    }

    /// The rear wheel's spec and centre.
    fn rear_wheel(&self) -> (&WheelSpec, DVec3) {
        match &self.rear {
            Rear::Trailing { wheel, centre, .. } => (wheel, *centre),
            Rear::Wishbones { corner, .. } => (&corner.wheel, corner.centre),
        }
    }

    /// What each front and each rear spring holds at rest (N): the weight on that wheel less the
    /// wheel's own and half its arm's and upright's.
    pub fn sprung_loads(&self) -> (f64, f64) {
        let (mass, at) = self.balance();
        let (front, rear) = (self.front.centre.z, self.rear_wheel().1.z);
        let on_front = (rear - at.z) / (rear - front);
        let hung = |c: &Corner| c.wheel.rim_mass + c.wheel.hub_mass + c.upright.1 + c.lower.0 / 2.0;
        let hung_rear = match &self.rear {
            Rear::Trailing { arm, wheel, .. } => wheel.rim_mass + wheel.hub_mass + arm.0 / 2.0,
            Rear::Wishbones { corner, .. } => hung(corner),
        };
        (
            (mass * on_front / 2.0 - hung(&self.front)) * 9.81,
            (mass * (1.0 - on_front) / 2.0 - hung_rear) * 9.81,
        )
    }
}

/// The vehicle and its driver.
#[derive(Debug, Clone)]
pub struct Car {
    pub plan: Plan,
    pub nodes: Vec<BodyId>,
    /// Where each node was built, vehicle-local: the shape it is bent from.
    pub rest: Vec<DVec3>,
    pub floor: BodyId,
    pub bulkhead: BodyId,
    pub engine_body: BodyId,
    /// The rear subframe, on a car that has one.
    pub subframe: Option<BodyId>,
    pub rack: BodyId,
    /// The steering wheel, set where the column holds it each step, and where that is from the
    /// floor's centre in the floor's frame.
    pub steering: BodyId,
    wheel_home: DVec3,
    /// Front left, front right, rear left, rear right.
    pub wheels: Vec<Wheel>,
    /// Each wheel's arm and upright, in the wheels' order.
    pub hung: Vec<Hung>,
    struts: Vec<(JointId, Strut)>,
    rack_joint: JointId,
    /// The parts that can come off, in the plan's order.
    pub loose: Vec<BodyId>,
    pub engine: Engine,
    pub driver: Option<Rider>,
    /// The nodes the shoulder straps hang from, at their vehicle-local points.
    pub(crate) hoop: Vec<(BodyId, DVec3)>,
    squeeze: f64,
    rack_goal: f64,
    /// How long the brake has been held at a stop, for selecting reverse.
    held: f64,
    /// The handbrake lever, 0 to 1.
    pub handbrake: f64,
    /// The front wheels' angle asked for outright (rad, right positive), in place of
    /// `Controls::steer`'s share of what the tyres can use: a game with hands of its own.
    pub wheel: Option<f64>,
    right_local: DVec3,
    /// The body that takes the final drive's reaction.
    diff_body: BodyId,
}

/// Points and their mirror images, each followed by its own.
pub fn mirrored(points: &[DVec3]) -> Vec<DVec3> {
    points
        .iter()
        .flat_map(|p| [*p, DVec3::new(-p.x, p.y, p.z)])
        .collect()
}

impl Car {
    pub fn build(rig: &mut Rig, plan: Plan) -> Result<Car, Error> {
        let n = plan.nodes.len();
        // The frame's member between nodes i and j (numbered over both sides).
        let member = |i: usize, j: usize| {
            let share = |k: usize| {
                plan.soft
                    .iter()
                    .find(|x| x.0 == k % n.max(1))
                    .map_or(1.0, |x| x.1)
            };
            if plan.soft.is_empty() {
                plan.frame
            } else {
                Member {
                    yield_force: plan.frame.yield_force * share(i).min(share(j)),
                    ..plan.frame
                }
            }
        };
        let mut nodes = Vec::new();
        for s in [-1.0, 1.0] {
            for &(p, m) in &plan.nodes {
                let p = DVec3::new(s * p.x, p.y, p.z);
                nodes.push((rig.node(p, m)?, p));
            }
        }
        // The members, each side, then the cross members; then a web to triangulate the bays.
        let mut tubes: Vec<(usize, usize)> = (0..2)
            .flat_map(|s| plan.tubes.iter().map(move |&(a, b)| (s * n + a, s * n + b)))
            .collect();
        tubes.extend((0..n).map(|i| (i, n + i)));
        for &(a, b) in &tubes {
            if let (Some(&(ia, pa)), Some(&(ib, pb))) = (nodes.get(a), nodes.get(b)) {
                rig.beam(ia, pa, ib, pb, member(a, b))?;
            }
        }
        for (i, &(a, pa)) in nodes.iter().enumerate() {
            for (j, &(b, pb)) in nodes.iter().enumerate().skip(i + 1) {
                let tube = tubes.contains(&(i, j)) || tubes.contains(&(j, i));
                if !tube && pa.distance(pb) < plan.web {
                    rig.beam(a, pa, b, pb, member(i, j))?;
                }
            }
        }
        // Braces across the bays the web leaves open. Only the plan's: a longer web gave each
        // node so many beams at the substep's limit that the coarse substep gained energy in a
        // crash.
        for &(i, j) in &plan.braces {
            let tube = tubes.contains(&(i, j)) || tubes.contains(&(j, i));
            if let (false, Some(&(ia, pa)), Some(&(ib, pb))) = (tube, nodes.get(i), nodes.get(j))
                && pa.distance(pb) >= plan.web
            {
                rig.beam(ia, pa, ib, pb, member(i, j))?;
            }
        }

        // The floor pan, with the driver's seat on it.
        let seat_c = match &plan.seat {
            Some(seat) => {
                let mut c = seat_collider(seat.cushion.1)?;
                c.offset = seat.cushion.0 - plan.floor.at;
                Some(c)
            }
            None => None,
        };
        let floor = Car::part(rig, &plan.floor, seat_c, &nodes, plan.mounts)?;
        // The steering wheel: a body without mass in the solver's eyes (fixed, no collider),
        // set each step where the column holds it, turned as far as the rack has gone.
        let st = plan.steering;
        let steering = rig.fixed_part(st.wheel_at, DQuat::IDENTITY)?;

        // The front bulkhead: wishbone pivots, bushes and the rack.
        let bulkhead = Car::part(rig, &plan.bulkhead, None, &nodes, plan.mounts)?;
        let rack = rig.part(
            st.rack,
            DQuat::IDENTITY,
            3.0,
            DVec3::new(0.05, 0.05, 0.05),
            None,
        )?;
        let rack_joint = rig.joint(bulkhead, rack, st.rack, DVec3::X, JointKind::prismatic())?;

        // What carries the rear suspension: brackets on the floor pan beside the trailing arms'
        // pivots, or a subframe of its own.
        let subframe = match &plan.rear {
            Rear::Trailing {
                brackets, count, ..
            } => {
                rig.mount(floor, brackets, &nodes, *count, plan.mounts)?;
                None
            }
            Rear::Wishbones { subframe, .. } => {
                Some(Car::part(rig, subframe, None, &nodes, plan.mounts)?)
            }
        };

        // Engine and gearbox.
        let block = match plan.engine_block.half {
            Some(half) => Some(
                Collider::new(Shape::cuboid(half)?, STEEL)
                    .with_filter(rig.filter(VEHICLE, u32::MAX)),
            ),
            None => None,
        };
        let engine_body = Car::part(rig, &plan.engine_block, block, &nodes, plan.mounts)?;

        let mut wheels = Vec::new();
        let mut struts = Vec::new();
        let mut fronts = Vec::new();
        let mut rears = Vec::new();
        // The front uprights' steering stops: a little past the lock the rack gives.
        let stop = Some(plan.steering.lock + STOP_PAST_LOCK);
        for s in [-1.0, 1.0] {
            let inner = (rack, plan.front.link[0]);
            let (w, strut, hung) =
                Car::corner(rig, &plan.front, plan.links, bulkhead, inner, stop, s)?;
            struts.push(strut);
            fronts.push(hung);
            wheels.push(w);
        }
        for s in [-1.0, 1.0] {
            let (w, strut, hung) = match (&plan.rear, subframe) {
                (Rear::Wishbones { corner, .. }, Some(carrier)) => Car::corner(
                    rig,
                    corner,
                    plan.links,
                    carrier,
                    (carrier, corner.link[0]),
                    None,
                    s,
                )?,
                (
                    Rear::Trailing {
                        centre,
                        pivot,
                        arm: (mass, inertia),
                        curves,
                        yields,
                        wheel,
                        ..
                    },
                    _,
                ) => {
                    let centre = DVec3::new(s * centre.x, centre.y, centre.z);
                    let pivot = DVec3::new(s * pivot.x, pivot.y, pivot.z);
                    let arm = rig.part(
                        (pivot + centre) / 2.0,
                        DQuat::IDENTITY,
                        *mass,
                        *inertia,
                        None,
                    )?;
                    let reach = centre - pivot;
                    let strut = Strut {
                        curves: *curves,
                        arm: DVec3::new(0.0, reach.y, reach.z).length(),
                        sign: DVec3::X.cross(reach).y.signum(),
                        slider: false,
                    };
                    // Pivoted on the floor pan: a damper works on the part it is jointed to, and
                    // on a light crossmember of its own (0.3 kg·m² about this axis) its push only
                    // spun the crossmember, which the frame's beams undid, so a 1 m drop set the
                    // rear hopping for seconds.
                    let hinge = rig.joint(floor, arm, pivot, DVec3::X, strut.kind(0.0, 0.0))?;
                    rig.plastic(hinge, yields.0, yields.1)?;
                    let w = Wheel::build(rig, arm, centre, *wheel)?;
                    let hung = Hung {
                        arm,
                        upright: None,
                        hub: w.hub,
                        rim: w.rim,
                        links: Vec::new(),
                    };
                    (w, (hinge, strut), hung)
                }
                (Rear::Wishbones { .. }, None) => return Err(Error::UnknownId),
            };
            struts.push(strut);
            rears.push(hung);
            wheels.push(w);
        }

        // The shoulder straps' anchors.
        let hoop: Vec<(BodyId, DVec3)> = match &plan.seat {
            Some(seat) => [seat.hoop, n + seat.hoop]
                .iter()
                .filter_map(|&i| nodes.get(i).copied())
                .collect(),
            None => Vec::new(),
        };
        // Parts on clips and brackets that bend and snap: knocked off, they fall away and keep
        // colliding.
        let mut loose = Vec::new();
        for l in &plan.loose {
            let block = rig.block(l.at, DQuat::IDENTITY, l.mass, l.half)?;
            match &l.hold {
                Hold::Clips {
                    tabs,
                    count,
                    member,
                } => {
                    rig.mount(block, tabs, &nodes, *count, *member)?;
                }
                Hold::Weld { to, at, yields } => {
                    let to = match to {
                        Carrier::Floor => floor,
                        Carrier::Bulkhead => bulkhead,
                        Carrier::Engine => engine_body,
                    };
                    let weld = rig.joint(to, block, *at, DVec3::X, JointKind::Fixed)?;
                    rig.plastic(weld, yields.0, yields.1)?;
                }
            }
            loose.push(block);
        }
        let hung: Vec<Hung> = fronts.iter().chain(&rears).cloned().collect();
        if let Some(dress) = plan.dress {
            dress(
                rig,
                Carriers {
                    nodes: nodes.iter().map(|x| x.0).collect(),
                    loose: loose.clone(),
                    floor,
                    bulkhead,
                    rack,
                    engine: engine_body,
                    steering,
                    fronts,
                    rears,
                },
            );
        }
        let driver = match &plan.seat {
            Some(seat) => Some(Car::seat(rig, floor, &hoop, seat, &st)?),
            None => None,
        };

        let right_local = rig
            .sim
            .body(floor)
            .map_or(DVec3::X, |b| b.rotation.inverse() * rig.dir(DVec3::X));
        let diff_body = match (plan.drive_in_subframe, subframe) {
            (true, Some(s)) => s,
            _ => engine_body,
        };
        Ok(Car {
            nodes: nodes.iter().map(|x| x.0).collect(),
            rest: nodes.iter().map(|x| x.1).collect(),
            floor,
            bulkhead,
            engine_body,
            subframe,
            rack,
            steering,
            wheel_home: st.wheel_at - plan.floor.at,
            wheels,
            hung,
            struts,
            rack_joint,
            loose,
            engine: Engine::new(plan.engine),
            driver,
            hoop,
            squeeze: 0.0,
            rack_goal: 0.0,
            held: 0.0,
            handbrake: 0.0,
            wheel: None,
            right_local,
            diff_body,
            plan,
        })
    }

    /// A rigid part on its brackets.
    fn part(
        rig: &mut Rig,
        part: &Part,
        collider: Option<Collider>,
        nodes: &[(BodyId, DVec3)],
        mounts: Member,
    ) -> Result<BodyId, Error> {
        let id = rig.part(part.at, DQuat::IDENTITY, part.mass, part.inertia, collider)?;
        rig.mount(id, &part.brackets, nodes, part.count, mounts)?;
        Ok(id)
    }

    /// One wishbone corner on `carrier`, on the side `s` (-1 left, 1 right): the lower wishbone
    /// on its sprung hinge, the upright on its ball joint, the upper wishbone's two beams, the
    /// tie rod or toe link from `inner` (a body and the point on it, given for the right side),
    /// and the wheel.
    fn corner(
        rig: &mut Rig,
        c: &Corner,
        links: Member,
        carrier: BodyId,
        inner: (BodyId, DVec3),
        stop: Option<f64>,
        s: f64,
    ) -> Result<(Wheel, (JointId, Strut), Hung), Error> {
        let m = |p: DVec3| DVec3::new(s * p.x, p.y, p.z);
        let lower = rig.part(
            (m(c.lower_pivot) + m(c.lower_ball)) / 2.0,
            DQuat::IDENTITY,
            c.lower.0,
            c.lower.1,
            None,
        )?;
        let reach = m(c.lower_ball) - m(c.lower_pivot);
        let strut = Strut {
            curves: c.curves,
            arm: DVec3::new(reach.x, reach.y, 0.0).length(),
            sign: DVec3::Z.cross(reach).y.signum(),
            slider: false,
        };
        let hinge = rig.joint(
            carrier,
            lower,
            m(c.lower_pivot),
            DVec3::Z,
            strut.kind(0.0, 0.0),
        )?;
        rig.plastic(hinge, c.yields.0, c.yields.1)?;
        let upright = rig.part(
            m(c.upright.0),
            DQuat::IDENTITY,
            c.upright.1,
            c.upright.2,
            None,
        )?;
        // The ball joint turns about the kingpin, through both ball joints; a steering upright
        // turns no further about it than its stops, which the knuckle meets on the wishbone.
        let kingpin = m(c.upper_ball) - m(c.lower_ball);
        let ball = JointKind::Ball {
            swing: None,
            twist: stop.map(|a| (-a, a)),
            drive: None,
            target: DQuat::IDENTITY,
        };
        rig.joint(lower, upright, m(c.lower_ball), kingpin, ball)?;
        let mut beams = Vec::new();
        for bush in c.upper_bushes {
            beams.push(rig.beam(carrier, m(bush), upright, m(c.upper_ball), links)?);
        }
        beams.push(rig.beam(inner.0, m(inner.1), upright, m(c.link[1]), links)?);
        let w = Wheel::build(rig, upright, m(c.centre), c.wheel)?;
        let hung = Hung {
            arm: lower,
            upright: Some(upright),
            hub: w.hub,
            rim: w.rim,
            links: beams,
        };
        Ok((w, (hinge, strut), hung))
    }

    /// Seats a driver: reclined in the seat, hands at quarter to three, feet on the pedals,
    /// strapped in by lap straps from the `floor` and shoulder straps from the `hoop`.
    pub fn seat(
        rig: &mut Rig,
        floor: BodyId,
        hoop: &[(BodyId, DVec3)],
        seat: &Seat,
        steering: &Steering,
    ) -> Result<Rider, Error> {
        let pose = Pose {
            pelvis: seat.pelvis,
            trunk: DVec3::new(0.0, seat.recline.cos(), seat.recline.sin()),
            right: DVec3::X,
            forward: DVec3::NEG_Z,
            hands: [
                steering.wheel_at - DVec3::X * steering.wheel_rim,
                steering.wheel_at + DVec3::X * steering.wheel_rim,
            ],
            feet: seat.pedals,
        };
        let holds = Holds {
            hands: floor,
            feet: floor,
            hand_grip: seat.grips.0,
            foot_grip: seat.grips.1,
        };
        let mut driver = Rider::build(rig, pose, holds)?;
        let mut straps = Vec::new();
        for (&(id, p), on_torso) in hoop.iter().zip(seat.shoulders) {
            straps.push(rig.beam(id, p, driver.torso, on_torso, seat.harness)?);
        }
        for from in seat.lap {
            straps.push(rig.beam(floor, from, driver.pelvis, seat.pelvis, seat.harness)?);
        }
        rig.rods(straps.clone(), 0.022, Finish::Webbing.colour());
        driver.harness = straps;
        Ok(driver)
    }

    /// How far the steering wheel is turned (rad, positive to the left as the column sees it):
    /// as far as the driver is taking the rack.
    pub fn wheel_turn(&self) -> f64 {
        let st = &self.plan.steering;
        self.rack_goal / st.travel * st.wheel_lock / 2.0
    }

    /// Puts the steering wheel where the column holds it on the floor, turned as far as the
    /// driver is taking the rack (the rack's goal, which the rack follows).
    fn turn_wheel(&self, sim: &mut Sim) {
        let angle = self.wheel_turn();
        let Some(floor) = sim.body(self.floor) else {
            return;
        };
        let at = floor.world_point(self.wheel_home);
        let turn = floor.rotation * DQuat::from_axis_angle(self.plan.steering.column, angle);
        let (velocity, spin) = (floor.point_velocity(at), floor.angular_velocity);
        if let Some(b) = sim.body_mut(self.steering) {
            b.position = at;
            b.rotation = turn;
            b.velocity = velocity;
            b.angular_velocity = spin;
        }
    }

    /// Speed along the vehicle's forward (m/s).
    pub fn speed(&self, sim: &Sim) -> f64 {
        sim.body(self.floor).map_or(0.0, |b| {
            let right = b.rotation * self.right_local;
            let forward = DVec3::Y.cross(right).normalize_or_zero();
            b.velocity.dot(forward)
        })
    }

    /// Each wheel's place in its travel (m from full droop), in the wheels' order.
    pub fn travel(&self, sim: &Sim) -> Vec<f64> {
        self.struts
            .iter()
            .map(|&(joint, strut)| {
                sim.joint_coordinate(joint)
                    .map_or(strut.curves.sag, |(q, _)| strut.travel(q))
            })
            .collect()
    }

    /// Whether anyone is driving: the driver with both hands on the wheel, or, in a car built
    /// without a driver's seat, always.
    fn driven(&self) -> bool {
        match (&self.plan.seat, &self.driver) {
            (None, _) => true,
            (Some(_), driver) => driver.as_ref().is_some_and(|d| d.steering()),
        }
    }

    pub fn drive(
        &mut self,
        sim: &mut Sim,
        ground: &dyn Ground,
        c: &Controls,
        dt: f64,
    ) -> Result<(), Error> {
        let Some((at, rot, v)) = sim
            .body(self.floor)
            .map(|b| (b.position, b.rotation, b.velocity))
        else {
            return Ok(());
        };
        let plan = &self.plan;
        let right = rot * self.right_local;
        let speed = self.speed(sim);
        for wheel in &mut self.wheels {
            wheel.grip(sim, ground, dt)?;
        }
        if plan.bars == (0.0, 0.0) {
            for &(joint, strut) in &self.struts {
                if let Some((q, rate)) = sim.joint_coordinate(joint) {
                    sim.set_joint_kind(joint, strut.kind(q, rate))?;
                }
            }
        } else {
            // An anti-roll bar pushes the wheel that is further up its travel back down, and
            // the other up, by how far they differ.
            let at: Vec<Option<(f64, f64)>> = self
                .struts
                .iter()
                .map(|&(joint, _)| sim.joint_coordinate(joint))
                .collect();
            for (i, &(joint, strut)) in self.struts.iter().enumerate() {
                let bar = if i < 2 { plan.bars.0 } else { plan.bars.1 };
                let other = self
                    .struts
                    .get(i ^ 1)
                    .zip(at.get(i ^ 1).copied().flatten())
                    .map(|(s, (q, _))| s.1.travel(q));
                if let Some((q, rate)) = at.get(i).copied().flatten() {
                    let push = other.map_or(0.0, |o| bar * (strut.travel(q) - o));
                    sim.set_joint_kind(joint, strut.kind_with(q, rate, push, bar))?;
                }
            }
        }
        if let Some(d) = &mut self.driver {
            d.update(sim, Stance::default(), dt)?;
        }
        let driven = self.driven();

        // Reverse: stopped with the brake held for 0.4 s; the pedals then swap. A driver
        // changing gear by hand takes reverse with the lever instead.
        if !self.engine.manual {
            self.held = if speed.abs() < 0.5 && c.brake > 0.5 {
                self.held + dt
            } else {
                0.0
            };
            if self.held > 0.4 && !self.engine.reversing() {
                self.engine.select_reverse(true);
                self.held = 0.0;
            } else if self.engine.reversing()
                && c.throttle > 0.1
                && speed.abs() < 0.5
                && self.held == 0.0
                && c.brake == 0.0
            {
                // Throttle at a standstill in reverse selects first again.
                self.engine.select_reverse(false);
            }
        }
        let (throttle, brake) = if self.engine.reversing() && !self.engine.manual {
            (c.brake, c.throttle)
        } else {
            (c.throttle, c.brake)
        };

        // Steering: the driver's hands move the rack towards the asked lock, no faster than
        // hands turn a wheel, within what the front tyres can use at this speed.
        let st = plan.steering;
        let grip = self
            .wheels
            .iter()
            .take(2)
            .filter_map(|w| w.tyre.contact.map(|k| k.grip.grip))
            .sum::<f64>()
            / 2.0;
        let useful = ((st.wheelbase * 9.81 * grip.max(0.3) * st.share / (speed * speed + 1.0))
            .atan()
            + st.more)
            .min(st.lock);
        let goal = if let (true, Some(angle)) = (driven, self.wheel) {
            -(angle / st.lock).clamp(-1.0, 1.0) * st.travel
        } else if driven {
            -c.steer * st.travel * useful / st.lock
        } else {
            self.rack_goal
        };
        self.rack_goal += (goal - self.rack_goal).clamp(-st.speed * dt, st.speed * dt);
        sim.set_joint_kind(
            self.rack_joint,
            JointKind::Prismatic {
                limits: Some((-st.travel, st.travel)),
                drive: Some(st.drive),
                target: self.rack_goal,
                target_speed: 0.0,
            },
        )?;
        self.turn_wheel(sim);

        // Engine through the differential: each rear wheel gets half; the final drive's case
        // takes the reaction.
        let rear: Vec<&Wheel> = self.wheels.iter().skip(2).collect();
        // How fast a wheel turns, as the car's own sensors read it.
        let (steady, floor) = (plan.steady_wheel_speeds, self.floor);
        let spin = |w: &Wheel, sim: &Sim| {
            if steady {
                w.spin_against(sim, floor)
            } else {
                w.spin(sim)
            }
        };
        let carrier = rear.iter().map(|w| spin(w, sim)).sum::<f64>() / rear.len().max(1) as f64;
        let radius = plan.rear_wheel().0.tyre.radius;
        let torque = if driven {
            let spun = rear.iter().map(|w| spin(w, sim).abs()).fold(0.0, f64::max) * radius
                / speed.abs().max(2.0)
                - 1.0;
            let ease = (1.0 - 2.0 * (spun - plan.wheelspin).max(0.0)).clamp(0.25, 1.0);
            self.engine.drive(throttle, ease, carrier, c.start, dt)
        } else {
            self.engine.coast(carrier, dt);
            0.0
        };
        for w in self.wheels.iter().skip(2) {
            if w.attached(sim) {
                // The hub turns forwards (about -right); the final drive feels the opposite.
                w.drive(sim, torque / 2.0)?;
                sim.apply_torque(self.diff_body, right * (torque / 2.0))?;
            }
        }
        let diff = plan.differential;
        if diff.bite > 0.0
            && let [left, right] = rear.as_slice()
            && left.attached(sim)
            && right.attached(sim)
        {
            // The plates drag the faster wheel back and the slower on, by the same torque.
            let most = diff.preload + diff.lock * torque.abs();
            let across = (diff.bite * (spin(left, sim) - spin(right, sim))).clamp(-most, most);
            left.drive(sim, -across)?;
            right.drive(sim, across)?;
        }
        // The crank lies along the vehicle; its reaction and gyro go to the engine.
        let along = rot * DVec3::Z;
        let crank = along * self.engine.spin();
        let w = sim
            .body(self.floor)
            .map_or(DVec3::ZERO, |b| b.angular_velocity);
        sim.apply_torque(
            self.engine_body,
            -along * self.engine.spinning_up + crank.cross(w),
        )?;
        sim.apply_force(self.floor, -v * v.length() * plan.drag, at)?;
        if plan.downforce > 0.0 {
            sim.apply_force(
                self.floor,
                rot * DVec3::NEG_Y * (speed * speed * plan.downforce),
                at,
            )?;
        }

        // Brakes: held at a stop, always on with no driver (the parking brake), eased off
        // before a wheel locks.
        let want = if !driven || (speed.abs() < 1.0 && throttle == 0.0) {
            1.0
        } else {
            brake
        };
        self.squeeze = if want > self.squeeze {
            (self.squeeze + plan.squeeze.0 * dt).min(want)
        } else {
            (self.squeeze - plan.squeeze.1 * dt).max(want)
        };
        for (i, w) in self.wheels.iter_mut().enumerate() {
            let mut share = self.squeeze;
            let release = if i < 2 {
                plan.release[0]
            } else {
                plan.release[1]
            };
            if let Some((lo, hi)) = release
                && speed.abs() > 3.0
            {
                // Signed, so it brakes rolling backwards too.
                share *= smooth(lo, hi, spin(w, sim) * w.spec.tyre.radius / speed);
            }
            let mut torque = w.spec.brake * share.clamp(0.0, 1.0);
            if i >= 2 {
                torque = torque.max(plan.handbrake * self.handbrake.clamp(0.0, 1.0));
            }
            w.hold(sim, torque, dt)?;
        }
        Ok(())
    }
}
