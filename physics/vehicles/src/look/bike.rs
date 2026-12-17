//! What the dirt bike looks like: a 450 cc four-stroke enduro, built in code (ported from
//! vectorcraft's bike model). Every part is written where it sits on the bike as built, in the
//! bike's own frame (x right, y up, forward -z), and says what carries it: a rigid part (engine,
//! seat, steering head, fork crown, stanchions, slider, swingarm, hubs and rims), or the frame's
//! skin over its nodes, so a crash dents the tank, bends the spars and kinks the exhaust where
//! the frame's beams yield, and tears them where beams snap. The rear shock is placed each frame
//! between its real mounts, so its spring squeezes as the arm rises; the chain is rebuilt each
//! frame round both sprockets.

use crate::bike::{self, HEAD_TOP, axis};
use crate::chain::{Belt, Chain};
use crate::look::forms::{Kit, Piece, lengthwise, strut_mesh};
use crate::look::{Finish, Look};
use crate::rig::Rig;
use ::mesh::build::{Build, catmull, pod};
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};
use xpbd::BodyId;

/// What carries each part of the bike.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum On {
    /// The frame's skin over its nodes.
    Frame,
    Head,
    Engine,
    Seat,
    Crown,
    Stanchions,
    Slider,
    Swingarm,
    FrontHub,
    FrontRim,
    RearHub,
    RearRim,
    /// The rear shock, between its mounts on the swingarm and the frame.
    Shock(Piece),
    /// Parts that can be knocked off: the number plate and headlight, the rear fender and
    /// tail light, the exhaust.
    Plate,
    Fender,
    Exhaust,
}

/// The bodies and nodes the bike's parts hang on.
pub struct Carriers {
    pub frame: Vec<BodyId>,
    pub head: BodyId,
    pub engine: BodyId,
    pub seat: BodyId,
    pub crown: BodyId,
    pub stanchions: BodyId,
    pub slider: BodyId,
    pub swingarm: BodyId,
    /// Each wheel's hub and rim.
    pub front: (BodyId, BodyId),
    pub rear: (BodyId, BodyId),
    pub plate: BodyId,
    pub fender: BodyId,
    pub exhaust: BodyId,
}

/// Puts every part on its carrier.
pub fn dress(rig: &mut Rig, c: &Carriers) {
    let mut meshes = all_parts().meshes();
    // The shock on its real mounts: the arm's eye first (a rigid part, whose turning says how
    // the shock twists), the top on the engine, the rigid part nearest the frame's mount.
    let pieces = [Piece::First, Piece::Second, Piece::Span].map(|p| meshes.remove(&On::Shock(p)));
    let down = (SHOCK_BOTTOM - SHOCK_TOP).normalize_or(Vec3::NEG_Y);
    let (mesh, shares) = strut_mesh(
        pieces,
        SHOCK_BOTTOM - down * SHOCK_BOTTOM_SEAT,
        SHOCK_TOP + down * SHOCK_TOP_SEAT,
    );
    rig.strut(
        [
            (c.swingarm, SHOCK_BOTTOM.as_dvec3()),
            (c.engine, SHOCK_TOP.as_dvec3()),
        ],
        mesh,
        shares,
    );
    let front = COUNTERSHAFT.as_dvec3() - bike::ENGINE_AT;
    let radii = (FRONT_SPROCKET, REAR_SPROCKET);
    let gap = chain_point(COUNTERSHAFT).distance(chain_point(REAR_AXLE));
    rig.looks.push(Look::Chain(Chain {
        engine: c.engine,
        front,
        hub: c.rear.0,
        arm: c.swingarm,
        x: -CHAIN_X,
        radii,
        pitch: CHAIN_PITCH,
        links: Chain::links_for(gap, radii, CHAIN_PITCH),
        gap,
    }));
    for (on, mesh) in meshes {
        match on {
            On::Frame => {
                let mut nodes = c.frame.clone();
                nodes.extend([c.head, c.engine]);
                rig.skinned(nodes, mesh);
            }
            On::Shock(_) => {}
            On::Head => rig.rigid(c.head, mesh),
            On::Engine => rig.rigid(c.engine, mesh),
            On::Seat => rig.rigid(c.seat, mesh),
            On::Crown => rig.rigid(c.crown, mesh),
            On::Stanchions => rig.rigid(c.stanchions, mesh),
            On::Slider => rig.rigid(c.slider, mesh),
            On::Swingarm => rig.rigid(c.swingarm, mesh),
            On::FrontHub => rig.rigid(c.front.0, mesh),
            On::FrontRim => rig.rigid(c.front.1, mesh),
            On::RearHub => rig.rigid(c.rear.0, mesh),
            On::RearRim => rig.rigid(c.rear.1, mesh),
            On::Plate => rig.rigid(c.plate, mesh),
            On::Fender => rig.rigid(c.fender, mesh),
            On::Exhaust => rig.rigid(c.exhaust, mesh),
        }
    }
}

/// The steering head's top and the steering axis up it.
fn head() -> Vec3 {
    HEAD_TOP.as_vec3()
}

fn steering_axis() -> Vec3 {
    axis().as_vec3()
}

const fn f(p: xpbd::DVec3) -> Vec3 {
    Vec3::new(p.x as f32, p.y as f32, p.z as f32)
}
const FRONT_AXLE: Vec3 = f(bike::FRONT_AXLE);
const REAR_AXLE: Vec3 = f(bike::REAR_AXLE);
const PIVOT: Vec3 = f(bike::PIVOT);
const COUNTERSHAFT: Vec3 = Vec3::new(
    0.0,
    bike::COUNTERSHAFT.y as f32,
    bike::COUNTERSHAFT.z as f32,
);
const FRONT_SPROCKET: f32 = bike::SPROCKETS.0 as f32;
const REAR_SPROCKET: f32 = bike::SPROCKETS.1 as f32;
const REAR_TEETH: usize = 50;
/// The middle of the right footpeg (the left one mirrors it).
const PEG: Vec3 = {
    let [_, right] = bike::PEGS;
    f(right)
};
/// The seat's top, where the rider's pelvis rests.
const SEAT_TOP: f32 = (bike::SEAT.0.y + bike::SEAT.1.y) as f32;
const FRONT_RADIUS: f32 = bike::FRONT_WHEEL.0 as f32;
const REAR_RADIUS: f32 = bike::REAR_WHEEL.0 as f32;
const FRONT_CROWN: f32 = bike::FRONT_WHEEL.1 as f32;
const REAR_CROWN: f32 = bike::REAR_WHEEL.1 as f32;
/// How far the fork compresses from its static pose to bottomed out (m).
const FORK_BUMP: f32 = (bike::FORK.travel - bike::FORK.sag) as f32;
/// The chain's pitch (5/8 inch).
const CHAIN_PITCH: f32 = 0.015875;

/// The rear shock's mounts: on the frame under the seat, and on the swingarm's
/// brace, as a link-less enduro has it.
const SHOCK_TOP: Vec3 = Vec3::new(0.0, 0.82, 0.10);
const SHOCK_BOTTOM: Vec3 = Vec3::new(0.0, 0.47, 0.34);
/// How far the spring's seats sit from the top and bottom mounts (m).
const SHOCK_TOP_SEAT: f32 = 0.055;
const SHOCK_BOTTOM_SEAT: f32 = 0.05;
/// How far left of the middle the chain runs (its x is minus this).
const CHAIN_X: f32 = 0.085;
/// How far the pivot plates sit from the middle, just inside the chain.
const PLATE_X: f32 = 0.068;
/// The fork legs' distance from the middle, and the outer tube's reach along
/// the fork from the steering head.
const FORK_X: f32 = 0.1;
const OUTER_TOP: f32 = 0.115;
/// How much chrome is left showing above the axle with the fork bottomed out (m).
const CHROME_LEFT: f32 = 0.105;
/// How long the inner tube is, from the axle.
const INNER_TUBE: f32 = 0.6;
/// The fork's triple clamps, along the fork from the steering head.
const TOP_CLAMP: f32 = 0.085;
const BOTTOM_CLAMP: f32 = -0.105;
/// Clearance over the tyre with the fork bottomed out (m), and how finely the
/// front fender is cut.
const FENDER_GAP: f32 = 0.018;
const FENDER_ROWS: usize = 19;
const FENDER_COLS: usize = 9;
const GRIP_LENGTH: f32 = 0.125;

/// The middle of the bar, between its mounts.
fn bar_centre(f: &ForkLine) -> Vec3 {
    f.at(0.0, TOP_CLAMP + 0.05, 0.02)
}

/// Positions on the fork, from its steering axis: `x` to the side, `along` up
/// the fork from the steering head, `out` ahead of the steering axis.
struct ForkLine {
    head: Vec3,
    axis: Vec3,
    fore: Vec3,
    /// How far ahead of the steering axis the legs run, and where the axle is
    /// along the fork at rest.
    offset: f32,
    axle: f32,
}

impl ForkLine {
    fn new() -> Self {
        let (head, axis) = (head(), steering_axis());
        let fore = Vec3::new(0.0, axis.z, -axis.y);
        Self {
            head,
            axis,
            fore,
            offset: (FRONT_AXLE - head).dot(fore),
            axle: (FRONT_AXLE - head).dot(axis),
        }
    }

    fn at(&self, x: f32, along: f32, out: f32) -> Vec3 {
        self.head + Vec3::X * x + self.axis * along + self.fore * out
    }

    /// On a fork leg, or the line it would run down at `x`.
    fn leg(&self, x: f32, along: f32) -> Vec3 {
        self.at(x, along, self.offset)
    }

    /// Where the outer tube ends.
    fn outer_bottom(&self) -> f32 {
        self.axle + FORK_BUMP + CHROME_LEFT
    }
}

/// How a tyre's knobs are set out, in columns across the tread.
struct Tread {
    /// Rows of knobs around the wheel.
    rows: usize,
    /// How tall they stand (m).
    height: f32,
    /// Each column: its angle across the crown, half-sizes of the knob across
    /// (rad of crown) and along the tread (m), and whether it sits in the
    /// gaps of the rows.
    columns: &'static [(f32, f32, f32, bool)],
}

struct Wheel {
    /// What carries the hub and disc, and the rim, tyre and spokes.
    hub_on: On,
    rim_on: On,
    axle: Vec3,
    radius: f32,
    crown: f32,
    tread: Tread,
    /// The rim's bead seat radius and half-width (m).
    rim: f32,
    rim_half: f32,
    /// The hub's half-width, and its spoke flanges' radius and position.
    hub_half: f32,
    flange: f32,
    flange_x: f32,
    /// Brake disc's side position and radius (m).
    disc_x: f32,
    disc: f32,
}

fn front_wheel() -> Wheel {
    Wheel {
        hub_on: On::FrontHub,
        rim_on: On::FrontRim,
        axle: FRONT_AXLE,
        radius: FRONT_RADIUS,
        crown: FRONT_CROWN,
        tread: Tread {
            rows: 28,
            height: 0.013,
            columns: &[
                (0.0, 0.17, 0.016, false),
                (0.62, 0.19, 0.014, true),
                (-0.62, 0.19, 0.014, true),
                (1.2, 0.2, 0.015, false),
                (-1.2, 0.2, 0.015, false),
            ],
        },
        rim: bike::FRONT_WHEEL.3 as f32,
        rim_half: 0.021,
        hub_half: 0.075,
        flange: 0.042,
        flange_x: 0.04,
        disc_x: -0.062,
        disc: 0.13,
    }
}

fn rear_wheel() -> Wheel {
    Wheel {
        hub_on: On::RearHub,
        rim_on: On::RearRim,
        axle: REAR_AXLE,
        radius: REAR_RADIUS,
        crown: REAR_CROWN,
        tread: Tread {
            rows: 26,
            height: 0.017,
            columns: &[
                (0.0, 0.19, 0.022, false),
                (0.5, 0.16, 0.02, true),
                (-0.5, 0.16, 0.02, true),
                (0.98, 0.16, 0.02, false),
                (-0.98, 0.16, 0.02, false),
                (1.42, 0.14, 0.018, true),
                (-1.42, 0.14, 0.018, true),
            ],
        },
        rim: bike::REAR_WHEEL.3 as f32,
        rim_half: 0.0275,
        hub_half: 0.09,
        flange: 0.055,
        flange_x: 0.05,
        disc_x: 0.067,
        disc: 0.11,
    }
}

/// Tyre, rim, 36 spokes, hub and disc, all on the wheel's body.
fn wheel(kit: &mut Kit<On>, w: &Wheel) {
    let axle = w.axle;
    // The carcass is the physics' tread circle less the knobs: the knobs' tops
    // are where the tyre model says the ground is.
    let ring = w.radius - w.crown;
    let shell = w.crown - w.tread.height;
    let across = |psi: f32, height: f32, phi: f32| {
        let reach = shell + height;
        let radial = ring + reach * psi.cos();
        axle + Vec3::new(reach * psi.sin(), radial * phi.sin(), radial * phi.cos())
    };
    let shoulder = 2.0_f32;
    let mut profile = vec![(-w.rim_half + 0.004, w.rim + 0.002)];
    profile.extend((0..=12).map(|k| {
        let psi = -shoulder + shoulder * 2.0 * k as f32 / 12.0;
        (shell * psi.sin(), ring + shell * psi.cos())
    }));
    profile.push((w.rim_half - 0.004, w.rim + 0.002));
    let tyre = kit.on(w.rim_on, Finish::Rubber);
    tyre.lathe(axle, Vec3::X, &profile, 40, false);
    let rows = w.tread.rows;
    for row in 0..rows {
        let centre = (row as f32 + 0.25) / rows as f32 * TAU;
        for &(psi, half_psi, half_along, stagger) in w.tread.columns {
            let phi = centre + if stagger { PI / rows as f32 } else { 0.0 };
            let half_phi = half_along / w.radius;
            // Knobs taper towards their tops, as moulded knobs do, and start
            // a little under the carcass so no gap shows at their feet.
            let taper = 0.82;
            let corner = |sign_psi: f32, sign_phi: f32, top: bool| {
                let shrink = if top { taper } else { 1.0 };
                across(
                    psi + sign_psi * half_psi * shrink,
                    if top { w.tread.height } else { -0.004 },
                    phi + sign_phi * half_phi * shrink,
                )
            };
            tyre.hexa([
                corner(-1.0, -1.0, false),
                corner(1.0, -1.0, false),
                corner(1.0, 1.0, false),
                corner(-1.0, 1.0, false),
                corner(-1.0, -1.0, true),
                corner(1.0, -1.0, true),
                corner(1.0, 1.0, true),
                corner(-1.0, 1.0, true),
            ]);
        }
    }

    // A deep rim, closed by its outer wall.
    let (r, half) = (w.rim, w.rim_half);
    kit.on(w.rim_on, Finish::Anodised).lathe(
        axle,
        Vec3::X,
        &[
            (-half, r - 0.016),
            (-half, r + 0.011),
            (-half + 0.0045, r + 0.011),
            (-half + 0.0045, r - 0.001),
            (-0.009, r - 0.007),
            (0.009, r - 0.007),
            (half - 0.0045, r - 0.001),
            (half - 0.0045, r + 0.011),
            (half, r + 0.011),
            (half, r - 0.016),
            (0.0, r - 0.024),
            (-half, r - 0.016),
        ],
        40,
        true,
    );

    // The hub: a barrel between two drilled spoke flanges.
    let (fx, fr, hw) = (w.flange_x, w.flange, w.hub_half);
    kit.on(w.hub_on, Finish::Aluminium).lathe(
        axle,
        Vec3::X,
        &[
            (-hw, 0.008),
            (-hw, 0.02),
            (-fx - 0.003, 0.028),
            (-fx - 0.003, fr),
            (-fx + 0.003, fr),
            (-fx + 0.003, 0.03),
            (fx - 0.003, 0.03),
            (fx - 0.003, fr),
            (fx + 0.003, fr),
            (fx + 0.003, 0.028),
            (hw, 0.02),
            (hw, 0.008),
        ],
        24,
        true,
    );

    // 36 spokes laced three-cross: each pulls off its flange at 60 degrees
    // from where it meets the rim, half of each flange's spokes leading and
    // half trailing.
    let spokes = kit.on(w.rim_on, Finish::Steel);
    let spoke_end = |x: f32, radial: f32, angle: f32| {
        axle + Vec3::new(x, radial * angle.sin(), radial * angle.cos())
    };
    for k in 0..36_u32 {
        let side = if k.is_multiple_of(2) { -1.0 } else { 1.0 };
        let lead = if (k / 2).is_multiple_of(2) { 1.0 } else { -1.0 };
        let rim_angle = k as f32 / 36.0 * TAU;
        let hub = spoke_end(side * fx, fr - 0.006, rim_angle + lead * TAU * 3.0 / 18.0);
        let rim = spoke_end(side * 0.009, r - 0.024, rim_angle);
        let direction = (rim - hub).normalize_or(Vec3::Y);
        spokes.tube(&[hub, rim], 4, |_| 0.0019);
        spokes.tube(
            &[rim - direction * 0.014, rim + direction * 0.002],
            4,
            |_| 0.0034,
        );
    }

    // The disc: a wavy outer edge around a drilled track, on a carrier of six
    // arms bolted to the hub.
    let disc = w.disc;
    kit.on(w.hub_on, Finish::Steel).disc(
        axle + Vec3::X * w.disc_x,
        0.002,
        &[0.034, disc * 0.68, disc * 0.76, disc * 0.86, disc],
        32,
        |row, sector| match row {
            0 => sector % 8 < 2,
            1 => true,
            2 => sector % 4 != 1,
            _ => true,
        },
        |angle| 0.004 * (angle * 8.0).sin(),
    );
}

/// The rear sprocket: teeth, and a body with lightening holes, on the wheel.
fn sprocket(b: &mut Build, centre: Vec3, radius: f32, teeth: usize, holes: bool) {
    let root = radius - 0.006;
    let inner = radius * 0.42;
    let mid = radius * 0.72;
    b.disc(
        centre,
        0.003,
        &[inner, mid, root],
        teeth / 2,
        |row, sector| !holes || row != 0 || sector % 4 < 2,
        |_| 0.0,
    );
    // Teeth, standing off the root circle at the chain's pitch.
    let half_tooth = PI / teeth as f32 * 0.42;
    for tooth in 0..teeth {
        let angle = tooth as f32 / teeth as f32 * TAU;
        let place = |x: f32, radial: f32, off: f32| {
            let a = angle + off;
            centre + Vec3::new(x, radial * a.sin(), radial * a.cos())
        };
        let tip = radius + 0.006;
        b.hexa([
            place(-0.003, root, -half_tooth),
            place(-0.003, root, half_tooth),
            place(0.003, root, half_tooth),
            place(0.003, root, -half_tooth),
            place(-0.002, tip, -half_tooth * 0.45),
            place(-0.002, tip, half_tooth * 0.45),
            place(0.002, tip, half_tooth * 0.45),
            place(0.002, tip, -half_tooth * 0.45),
        ]);
    }
}

/// The fork's upper half: everything that steers and doesn't slide.
fn fork(kit: &mut Kit<On>) {
    let f = ForkLine::new();
    let bottom = f.outer_bottom();

    // The outer tubes, in the clamps, ending at a machined collar.
    let tubes = kit.on(On::Stanchions, Finish::Anodised);
    for side in [-FORK_X, FORK_X] {
        let foot = f.leg(side, bottom);
        tubes.lathe(
            foot,
            f.axis,
            &[
                (0.0, 0.0265),
                (0.0, 0.031),
                (0.03, 0.031),
                (0.033, 0.0285),
                (OUTER_TOP - bottom - 0.006, 0.0285),
                (OUTER_TOP - bottom - 0.006, 0.024),
                (OUTER_TOP - bottom, 0.024),
                (OUTER_TOP - bottom, 0.002),
            ],
            20,
            true,
        );
    }

    // The steering stem between the clamps, and its nut on top.
    kit.on(On::Crown, Finish::Anodised).rod(
        f.at(0.0, BOTTOM_CLAMP, 0.0),
        f.at(0.0, TOP_CLAMP + 0.018, 0.0),
        0.016,
    );

    // Triple clamps: machined plates carrying the stem and both legs.
    let clamps = kit.on(On::Crown, Finish::Aluminium);
    for (along, thick) in [(TOP_CLAMP, 0.017), (BOTTOM_CLAMP, 0.02)] {
        let columns = 13;
        let half_width = FORK_X + 0.034;
        clamps.panel(columns, 2, thick * 2.0, |i, j| {
            let x = -half_width + half_width * 2.0 * i as f32 / (columns - 1) as f32;
            let across = (x / half_width).abs();
            // Narrow at the outside, deep around the stem at the back.
            let front = f.offset + 0.03 - across * 0.006;
            let back = -0.032 + across * across * (f.offset - 0.01);
            f.at(x, along + thick, if j == 0 { front } else { back })
        });
        for side in [-FORK_X, FORK_X] {
            clamps.lathe(
                f.leg(side, along),
                f.axis,
                &[
                    (-thick - 0.003, 0.001),
                    (-thick - 0.003, 0.036),
                    (thick + 0.003, 0.036),
                    (thick + 0.003, 0.001),
                ],
                20,
                true,
            );
        }
        // The clamp's pinch bolts.
        for side in [-FORK_X - 0.024, FORK_X + 0.024] {
            clamps.block(f.leg(side, along), Vec3::new(0.012, 0.011, 0.017));
        }
    }

    // The bar mounts, and the bar: narrow in the middle, rising to the grips
    // and swept back at the ends.
    let bar_at = bar_centre(&f);
    for side in [-0.04, 0.04] {
        clamps.rod(
            f.at(side, TOP_CLAMP + 0.015, 0.02),
            bar_at + Vec3::X * side,
            0.016,
        );
        clamps.block(bar_at + Vec3::X * side, Vec3::new(0.016, 0.017, 0.019));
    }
    let bar = |x: f32, rise: f32, back: f32| bar_at + Vec3::new(x, rise, back);
    // Each grip's outer end from the bar's centre: its middle is where the rider's hand is.
    let [_, right_grip] = bike::GRIPS;
    let grip_end = right_grip.as_vec3() - bar_at + Vec3::X * (GRIP_LENGTH / 2.0);
    let bar_path: Vec<Vec3> = [
        (-grip_end.x, grip_end.y, grip_end.z),
        (-0.30, 0.105, 0.05),
        (-0.215, 0.09, 0.02),
        (-0.13, 0.02, 0.005),
        (-0.08, 0.0, 0.0),
        (0.08, 0.0, 0.0),
        (0.13, 0.02, 0.005),
        (0.215, 0.09, 0.02),
        (0.30, 0.105, 0.05),
        (grip_end.x, grip_end.y, grip_end.z),
    ]
    .iter()
    .map(|&(x, y, z)| bar(x, y, z))
    .collect();
    clamps.hose(&bar_path, 0.0125);

    // The crossbar between the bar's uprights, in its pad.
    let cross = |x: f32| bar(x, 0.09, 0.02);
    clamps.rod(cross(-0.205), cross(0.205), 0.008);
    kit.on(On::Crown, Finish::Paint)
        .rod(cross(-0.09), cross(0.09), 0.021);

    // Grips, with a ribbed flange at the inner end, where the rider's hands are.
    let rubber = kit.on(On::Crown, Finish::Rubber);
    let grip = |side: f32, along: f32| bar(side * (grip_end.x - along), grip_end.y, grip_end.z);
    for side in [-1.0_f32, 1.0] {
        rubber.rod(grip(side, 0.0), grip(side, GRIP_LENGTH), 0.0165);
        rubber.rod(
            grip(side, GRIP_LENGTH - 0.005),
            grip(side, GRIP_LENGTH + 0.003),
            0.024,
        );
        rubber.rod(grip(side, -0.002), grip(side, 0.002), 0.019);
    }

    // Levers, reached forward from their perches: the clutch on the left, the
    // brake and its master cylinder on the right.
    let finish = kit.on(On::Crown, Finish::Aluminium);
    for side in [-1.0_f32, 1.0] {
        let perch = grip(side, 0.145);
        finish.block(perch, Vec3::new(0.016, 0.018, 0.018));
        let lever = [
            perch + Vec3::new(0.0, -0.008, -0.024),
            perch + Vec3::new(side * 0.03, -0.012, -0.06),
            perch + Vec3::new(side * 0.085, -0.016, -0.072),
            perch + Vec3::new(side * 0.135, -0.016, -0.06),
        ];
        finish.tube(&catmull(&lever, 5), 6, |t| 0.0065 - 0.002 * t);
    }
    let right_perch = grip(1.0, 0.145);
    let master = kit.on(On::Crown, Finish::Black);
    master.rod(
        right_perch + Vec3::new(-0.05, 0.014, -0.012),
        right_perch + Vec3::new(0.018, 0.014, -0.012),
        0.013,
    );
    master.block(
        right_perch + Vec3::new(-0.018, 0.03, -0.012),
        Vec3::new(0.022, 0.01, 0.017),
    );
    // A small instrument on the top clamp.
    master.block(
        f.at(0.0, TOP_CLAMP + 0.042, -0.03),
        Vec3::new(0.045, 0.017, 0.022),
    );

    // Hoses and cables off the bars, running down to the head.
    let hoses = kit.on(On::Crown, Finish::Rubber);
    hoses.hose(
        &[
            right_perch + Vec3::new(-0.05, 0.014, -0.012),
            bar(0.1, 0.03, -0.09),
            f.at(-0.04, TOP_CLAMP - 0.012, f.offset + 0.03),
            f.at(-0.078, BOTTOM_CLAMP - 0.02, f.offset + 0.032),
            f.leg(-FORK_X + 0.012, bottom + 0.03) + f.fore * 0.04,
        ],
        0.0042,
    );
    hoses.hose(
        &[
            grip(-1.0, 0.15) + Vec3::new(0.0, 0.0, -0.014),
            bar(-0.14, 0.04, -0.08),
            f.at(-0.06, TOP_CLAMP - 0.04, -0.07),
            f.at(-0.1, -0.1, -0.13),
        ],
        0.0032,
    );
    hoses.hose(
        &[
            grip(1.0, 0.13) + Vec3::new(0.0, 0.0, 0.016),
            bar(0.14, 0.02, 0.07),
            f.at(0.06, TOP_CLAMP - 0.04, -0.07),
            f.at(0.1, -0.1, -0.13),
        ],
        0.0032,
    );

    // The high front fender, off the bottom clamp, its curve centred where
    // the axle comes to with the fork bottomed out, so the tyre just misses it.
    let centre = f.leg(0.0, f.axle + FORK_BUMP);
    let fender = |i: usize, j: usize| {
        let (rows, cols) = (FENDER_ROWS, FENDER_COLS);
        let along = i as f32 / (rows - 1) as f32;
        let angle = -0.6 + along * 1.62;
        // Ahead of the fork it runs out almost straight, as a beak.
        let beak = ((angle - 0.35) / 0.67).max(0.0);
        let radius = FRONT_RADIUS + FENDER_GAP + 0.06 * beak * beak;
        let across = -1.0 + 2.0 * j as f32 / (cols - 1) as f32;
        let width = 0.052 + 0.016 * (along * PI).sin();
        let drop = 0.028 * across * across;
        let (s, c) = angle.sin_cos();
        centre + (f.axis * c + f.fore * s) * (radius - drop) + Vec3::X * across * width
    };
    kit.on(On::Crown, Finish::White)
        .panel(FENDER_ROWS, FENDER_COLS, 0.003, fender);
    // Its neck, up to the clamp.
    for side in [-0.042, 0.042] {
        kit.on(On::Crown, Finish::Black).beam(
            f.at(side, BOTTOM_CLAMP - 0.02, f.offset),
            centre + f.axis * (FRONT_RADIUS + FENDER_GAP - 0.002) + f.fore * 0.02 + Vec3::X * side,
            Vec3::X * 0.009,
            f.fore * 0.03,
        );
    }

    // The number plate and its headlight, tied to the fork legs.
    let plate = |i: usize, j: usize| {
        let (rows, cols) = (11_usize, 9_usize);
        let up = i as f32 / (rows - 1) as f32;
        let across = -1.0 + 2.0 * j as f32 / (cols - 1) as f32;
        let along = BOTTOM_CLAMP - 0.055 + up * 0.27;
        let width = 0.052 + 0.075 * (up * 1.25 * PI * 0.5).sin().max(0.0) - 0.022 * up * up;
        let out = f.offset + 0.056 + 0.012 * (1.0 - across * across) + 0.018 * (0.5 - up);
        f.at(across * width, along, out)
    };
    kit.on(On::Plate, Finish::White).panel(11, 9, 0.004, plate);
    let lamp_at = f.at(0.0, BOTTOM_CLAMP + 0.018, f.offset + 0.078);
    kit.on(On::Plate, Finish::Black).lathe(
        lamp_at,
        f.fore,
        &[
            (-0.075, 0.002),
            (-0.075, 0.042),
            (-0.008, 0.058),
            (0.012, 0.058),
            (0.012, 0.048),
            (0.0, 0.002),
        ],
        20,
        true,
    );
    kit.on(On::Plate, Finish::Lamp).lathe(
        lamp_at,
        f.fore,
        &[
            (0.002, 0.0015),
            (0.002, 0.05),
            (0.011, 0.046),
            (0.018, 0.025),
            (0.02, 0.0015),
        ],
        20,
        false,
    );
    // The plate's number, painted above the lamp.
    // Looking at the bike from ahead, its left is on the viewer's right.
    let right = Vec3::NEG_X;
    let number_at = f.at(0.0, BOTTOM_CLAMP + 0.146, f.offset + 0.066);
    seven(
        kit.on(On::Plate, Finish::Black),
        number_at,
        right,
        f.axis,
        f.fore * 0.0012,
        0.038,
    );
}

/// A big number 7, as stuck on a plate: `size` its half-height.
fn seven(b: &mut Build, centre: Vec3, right: Vec3, up: Vec3, normal: Vec3, size: f32) {
    let stroke = size * 0.34;
    let width = size * 0.72;
    let top = centre + up * (size - stroke * 0.5);
    b.beam(
        top - right * width,
        top + right * width,
        up * stroke * 0.5,
        normal,
    );
    b.beam(
        top + right * (width - stroke * 0.55),
        centre - up * size - right * width * 0.3,
        right * stroke * 0.55,
        normal,
    );
}

/// The fork's lower half: what slides, carrying the front axle.
fn slider(kit: &mut Kit<On>) {
    let f = ForkLine::new();
    let axle = FRONT_AXLE;
    let on = |x: f32, along: f32| Vec3::new(x, axle.y, axle.z) + f.axis * along;
    for side in [-FORK_X, FORK_X] {
        // Hard chrome from the axle lug up into the outer tube.
        kit.on(On::Slider, Finish::Chrome)
            .rod(on(side, 0.04), on(side, INNER_TUBE), 0.0245);
        // The lug clamping the axle.
        let lug = kit.on(On::Slider, Finish::Anodised);
        let half = |along: f32, r: f32| (on(side, along), Vec3::new(r, r, 2.6));
        pod(
            lug,
            &[
                half(-0.028, 0.012),
                half(-0.012, 0.024),
                half(0.03, 0.028),
                half(0.075, 0.028),
            ],
            (Vec3::X, f.fore),
            16,
        );
        // A plastic guard over the front of the chrome, leaving its sides and
        // the top of it bare.
        let guard = |i: usize, j: usize| {
            let along = 0.03 + 0.2 * i as f32 / 8.0;
            let angle = -1.25 + 2.5 * j as f32 / 8.0;
            let (s, c) = angle.sin_cos();
            on(side, along) + (f.fore * c + Vec3::X * s) * 0.033
        };
        kit.on(On::Slider, Finish::Black).panel(9, 9, 0.003, guard);
    }

    // The axle, its nut, and the caliper gripping the disc on the left,
    // carried behind the fork leg.
    let hardware = kit.on(On::Slider, Finish::Anodised);
    hardware.rod(
        axle - Vec3::X * (FORK_X + 0.02),
        axle + Vec3::X * (FORK_X + 0.016),
        0.011,
    );
    let disc = front_wheel();
    let bite = disc.disc * 0.88;
    let (s, c) = 0.55_f32.sin_cos();
    let caliper_at = axle + Vec3::new(disc.disc_x, bite * s, bite * c);
    hardware.beam(
        on(-FORK_X, 0.03),
        caliper_at + Vec3::new(-0.018, 0.005, -0.01),
        Vec3::X * 0.006,
        f.axis * 0.017,
    );
    let caliper = kit.on(On::Slider, Finish::Black);
    caliper.block(
        caliper_at + Vec3::new(-0.003, 0.0, 0.0),
        Vec3::new(0.018, 0.028, 0.02),
    );
    kit.on(On::Slider, Finish::Rubber).hose(
        &[
            caliper_at + Vec3::new(-0.02, 0.02, 0.0),
            on(-FORK_X + 0.012, 0.17) + f.fore * -0.03,
            on(-FORK_X + 0.012, 0.26) + f.fore * 0.036,
        ],
        0.0042,
    );
}

/// The swingarm, its brace and shock mount, chain slider and guide, and the
/// rear caliper.
fn swingarm(kit: &mut Kit<On>) {
    let along = |t: f32| PIVOT + (REAR_AXLE - PIVOT) * t;
    let out = (REAR_AXLE - PIVOT).normalize_or(Vec3::Z);
    let up = out.cross(Vec3::X);
    let arm = kit.on(On::Swingarm, Finish::Aluminium);
    for side in [-1.0_f32, 1.0] {
        // Box-section arms: narrow at the pivot, inside the plates and with
        // the chain running past outside, then spreading round the tyre where
        // they are low enough for the chain to pass over.
        let station = |t: f32, x: f32, half_high: f32, half_wide: f32| {
            (
                along(t) + Vec3::X * side * x,
                Vec3::new(half_wide, half_high, 3.0),
            )
        };
        pod(
            arm,
            &[
                station(0.0, 0.05, 0.03, 0.012),
                station(0.12, 0.052, 0.036, 0.013),
                station(0.3, 0.058, 0.032, 0.013),
                station(0.46, 0.092, 0.032, 0.014),
                station(0.62, 0.106, 0.031, 0.013),
                station(0.95, 0.107, 0.024, 0.012),
                station(1.08, 0.107, 0.02, 0.012),
            ],
            (Vec3::X, up),
            16,
        );
        // The chain adjuster at the axle.
        arm.block(
            along(1.0) + Vec3::X * side * 0.107,
            Vec3::new(0.0145, 0.026, 0.038),
        );
        arm.block(
            along(1.03) + Vec3::X * side * 0.124,
            Vec3::new(0.004, 0.016, 0.024),
        );
    }
    // The pivot tube, the brace ahead of the tyre, and the shock's clevis.
    arm.rod(PIVOT - Vec3::X * 0.062, PIVOT + Vec3::X * 0.062, 0.024);
    let brace = along(0.3);
    let lift = brace + up * 0.004;
    arm.beam(
        lift - Vec3::X * 0.058,
        lift + Vec3::X * 0.058,
        out * 0.03,
        up * 0.028,
    );
    let mount = SHOCK_BOTTOM;
    for side in [-0.016, 0.016] {
        arm.beam(
            brace + Vec3::X * side,
            mount + Vec3::X * side + up * 0.006,
            Vec3::X * 0.005,
            out * 0.02,
        );
    }
    // The axle through the arms' ends.
    arm.rod(
        REAR_AXLE - Vec3::X * 0.135,
        REAR_AXLE + Vec3::X * 0.13,
        0.011,
    );

    // The chain's rubbing strip on top of the arm where the top run passes
    // over it, and its guide around the bottom run, near the sprocket where
    // the run moves with the arm.
    let black = kit.on(On::Swingarm, Finish::Black);
    let strip = |t: f32, height: f32, x: f32| along(t) + up * height + Vec3::X * x;
    black.beam(
        strip(0.42, 0.033, -0.08),
        strip(0.58, 0.033, -0.092),
        Vec3::X * 0.014,
        up * 0.003,
    );
    let belt = Belt::new(
        chain_point(COUNTERSHAFT),
        chain_point(REAR_AXLE),
        (FRONT_SPROCKET, REAR_SPROCKET),
    );
    let (front_arc, _) = belt.arcs();
    let guide_at = |run: f32| {
        let p = belt.at(belt.run * (1.0 + run) + front_arc);
        Vec3::new(-CHAIN_X, p.y, p.x)
    };
    // Two cheeks either side of the plates and a floor under them, open at the
    // ends and the top: the run rides up to 11 mm above and 6 mm below its
    // resting line in here as the arm swings.
    for side in [-1.0_f32, 1.0] {
        let cheek = |run: f32| guide_at(run) + Vec3::X * side * 0.0145 + up * 0.0015;
        black.beam(cheek(0.68), cheek(0.88), Vec3::X * 0.0015, up * 0.0165);
    }
    let floor = |run: f32| guide_at(run) - up * 0.015;
    black.beam(floor(0.68), floor(0.88), Vec3::X * 0.016, up * 0.0015);
    black.beam(
        strip(0.72, -0.024, -0.101),
        guide_at(0.78) - Vec3::X * 0.016,
        Vec3::X * 0.004,
        out * 0.03,
    );

    // The rear caliper, hanging under the arm to bite the disc on the right,
    // and its torque arm.
    let wheel = rear_wheel();
    let bite = wheel.disc * 0.88;
    let (s, c) = (-1.2_f32).sin_cos();
    let caliper_at = REAR_AXLE + Vec3::new(wheel.disc_x, bite * s, -bite * c);
    black.block(caliper_at, Vec3::new(0.018, 0.027, 0.02));
    let brackets = kit.on(On::Swingarm, Finish::Anodised);
    brackets.beam(
        caliper_at + Vec3::new(0.015, 0.0, 0.0),
        along(0.97) + Vec3::X * 0.098,
        Vec3::X * 0.004,
        Vec3::Z * 0.017,
    );
    kit.on(On::Swingarm, Finish::Rubber).hose(
        &[
            caliper_at + Vec3::new(0.012, 0.022, 0.0),
            along(0.6) - up * 0.05 + Vec3::X * 0.098,
            along(0.25) - up * 0.05 + Vec3::X * 0.06,
        ],
        0.0036,
    );
}

/// The frame itself, and everything bolted to it: engine, tank, seat, plastic
/// and exhaust.
fn chassis(kit: &mut Kit<On>) {
    let (h, axis) = (head(), steering_axis());
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);

    // The steering head, around the stem.
    kit.on(On::Head, Finish::FrameCoat).lathe(
        h,
        axis,
        &[
            (BOTTOM_CLAMP + 0.03, 0.002),
            (BOTTOM_CLAMP + 0.03, 0.031),
            (TOP_CLAMP - 0.03, 0.031),
            (TOP_CLAMP - 0.03, 0.002),
        ],
        16,
        true,
    );
    // Two spars from the head back over the engine, down to the swingarm's
    // pivot plates.
    let coat = kit.on(On::Frame, Finish::FrameCoat);
    let top_of_head = h + axis * 0.03;
    let foot_of_head = h - axis * 0.06;
    for side in [-1.0_f32, 1.0] {
        coat.tube(
            &catmull(
                &[
                    top_of_head - Vec3::Z * 0.012,
                    at(side * 0.052, 0.965, -0.2),
                    at(side * 0.07, 0.9, -0.03),
                    at(side * 0.08, 0.78, 0.075),
                    at(side * PLATE_X, 0.6, 0.12),
                ],
                6,
            ),
            8,
            |t| 0.021 - 0.003 * t,
        );
        // A cradle under the engine, from the head round to the plates.
        coat.tube(
            &catmull(
                &[
                    foot_of_head + Vec3::Z * 0.004,
                    at(side * 0.028, 0.78, -0.355),
                    at(side * 0.06, 0.52, -0.285),
                    at(side * 0.068, 0.335, -0.215),
                    at(side * 0.07, 0.3, -0.09),
                    at(side * 0.07, 0.315, 0.05),
                    at(side * 0.05, 0.40, 0.12),
                ],
                6,
            ),
            8,
            |_| 0.0145,
        );
        // A brace from the spar across to the down tube.
        coat.rod(
            at(side * 0.058, 0.945, -0.17),
            at(side * 0.036, 0.75, -0.348),
            0.0105,
        );
        // The pivot plates, around the swingarm's pivot.
        let plate = |z: f32, y: f32| at(side * PLATE_X, y, z);
        coat.panel(7, 2, 0.004, |i, j| {
            let t = i as f32 / 6.0;
            let z = PIVOT.z - 0.062 + 0.105 * t;
            let bulge = (t * PI).sin();
            let y = if j == 0 {
                PIVOT.y + 0.05 + 0.075 * bulge * (1.15 - t)
            } else {
                PIVOT.y - 0.03 - 0.045 * bulge
            };
            plate(z, y)
        });
    }
    // The shock's top mount, across the frame and gusseted back up to the
    // spars.
    for side in [-1.0_f32, 1.0] {
        coat.beam(
            SHOCK_TOP + Vec3::new(side * 0.072, 0.018, -0.005),
            at(side * 0.075, 0.85, 0.02),
            Vec3::X * 0.004,
            Vec3::Y * 0.014,
        );
    }
    coat.rod(
        SHOCK_TOP + Vec3::new(-0.08, 0.018, -0.005),
        SHOCK_TOP + Vec3::new(0.08, 0.018, -0.005),
        0.014,
    );
    coat.beam(
        SHOCK_TOP + Vec3::new(-0.016, 0.02, 0.0),
        SHOCK_TOP + Vec3::new(-0.016, -0.018, 0.0),
        Vec3::X * 0.004,
        Vec3::Z * 0.018,
    );
    coat.beam(
        SHOCK_TOP + Vec3::new(0.016, 0.02, 0.0),
        SHOCK_TOP + Vec3::new(0.016, -0.018, 0.0),
        Vec3::X * 0.004,
        Vec3::Z * 0.018,
    );
    // The pivot's bolt.
    let bolt = kit.on(On::Engine, Finish::Steel);
    bolt.rod(PIVOT - Vec3::X * 0.072, PIVOT + Vec3::X * 0.072, 0.009);

    // The bolt-on subframe that carries the seat and fender.
    let sub = kit.on(On::Frame, Finish::Aluminium);
    for side in [-1.0_f32, 1.0] {
        sub.tube(
            &catmull(
                &[
                    at(side * 0.074, 0.84, 0.03),
                    at(side * 0.094, 0.825, 0.26),
                    at(side * 0.09, 0.835, 0.5),
                    at(side * 0.06, 0.925, 0.68),
                ],
                5,
            ),
            8,
            |_| 0.0125,
        );
        sub.rod(
            at(side * PLATE_X, 0.57, 0.14),
            at(side * 0.094, 0.825, 0.34),
            0.0105,
        );
    }
    sub.rod(at(-0.09, 0.835, 0.48), at(0.09, 0.835, 0.48), 0.009);
    // The rear cross rod stays this far forward: any further back the tyre
    // reaches it at full bump.
    sub.rod(at(-0.084, 0.86, 0.55), at(0.084, 0.86, 0.55), 0.009);

    engine(kit);
    bodywork(kit);
    exhaust(kit);
    controls(kit);
}

/// A liquid-cooled single: cases, cylinder, head, covers, and its plumbing.
fn engine(kit: &mut Kit<On>) {
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    // The cases, narrowing behind the clutch where the chain goes past.
    let cases = kit.on(On::Engine, Finish::Cases);
    lengthwise(
        cases,
        0.0,
        &[
            (-0.25, 0.47, 0.045, 0.045, 3.0),
            (-0.21, 0.455, 0.078, 0.105, 3.5),
            (-0.1, 0.46, 0.086, 0.135, 3.5),
            (-0.015, 0.455, 0.086, 0.128, 3.5),
            (0.03, 0.457, 0.071, 0.11, 3.5),
            (0.07, 0.46, 0.071, 0.095, 3.5),
            (0.115, 0.47, 0.05, 0.05, 3.0),
        ],
    );
    // The cylinder leans back a little from the crank, and carries the head
    // and its cam cover.
    let lean = |y: f32| at(0.0, y, -0.105 + (y - 0.46) * 0.12);
    let section = |y: f32, hx: f32, hz: f32, power: f32| (lean(y), Vec3::new(hx, hz, power));
    pod(
        cases,
        &[
            section(0.56, 0.06, 0.066, 4.0),
            section(0.60, 0.057, 0.063, 4.0),
            section(0.70, 0.056, 0.062, 4.0),
            section(0.725, 0.062, 0.072, 4.0),
        ],
        (Vec3::X, Vec3::Z),
        20,
    );
    let shiny = kit.on(On::Engine, Finish::Aluminium);
    pod(
        shiny,
        &[
            section(0.725, 0.064, 0.075, 5.0),
            section(0.74, 0.066, 0.08, 5.0),
            section(0.795, 0.066, 0.078, 5.0),
            section(0.805, 0.058, 0.07, 4.0),
        ],
        (Vec3::X, Vec3::Z),
        20,
    );
    pod(
        kit.on(On::Engine, Finish::Anodised),
        &[
            section(0.805, 0.054, 0.066, 4.0),
            section(0.815, 0.054, 0.066, 4.0),
            section(0.838, 0.044, 0.056, 4.0),
            section(0.843, 0.034, 0.044, 3.0),
        ],
        (Vec3::X, Vec3::Z),
        20,
    );

    // The cylinder's base flange, a band round its water jacket, head bolts,
    // and the starter motor lying on top of the gearbox.
    let cases = kit.on(On::Engine, Finish::Cases);
    for (y, half) in [(0.575, 0.0055), (0.645, 0.0035), (0.71, 0.0045)] {
        cases.block(lean(y), Vec3::new(0.063, half, 0.07));
    }
    cases.rod(at(-0.065, 0.585, 0.035), at(0.065, 0.585, 0.035), 0.03);
    let bolts = kit.on(On::Engine, Finish::Steel);
    for (x, z) in [
        (-0.066, -0.05),
        (0.066, -0.05),
        (-0.066, 0.05),
        (0.066, 0.05),
    ] {
        let bolt = lean(0.77) + at(x, 0.0, z);
        bolts.rod(bolt - Vec3::Y * 0.04, bolt + Vec3::Y * 0.022, 0.0045);
    }

    // The big round clutch cover on the right, the stator's on the left.
    let shiny = kit.on(On::Engine, Finish::Aluminium);
    shiny.lathe(
        at(0.086, 0.45, -0.055),
        Vec3::X,
        &[
            (-0.002, 0.002),
            (-0.002, 0.097),
            (0.016, 0.094),
            (0.022, 0.082),
            (0.024, 0.056),
            (0.032, 0.05),
            (0.036, 0.034),
            (0.036, 0.002),
        ],
        24,
        true,
    );
    shiny.lathe(
        at(-0.086, 0.45, -0.135),
        Vec3::NEG_X,
        &[
            (-0.002, 0.002),
            (-0.002, 0.086),
            (0.018, 0.082),
            (0.024, 0.07),
            (0.027, 0.034),
            (0.027, 0.002),
        ],
        24,
        true,
    );
    // The water pump below the clutch, and bolts round the covers.
    shiny.lathe(
        at(0.086, 0.38, -0.205),
        Vec3::X,
        &[
            (-0.002, 0.002),
            (-0.002, 0.041),
            (0.018, 0.039),
            (0.022, 0.03),
            (0.022, 0.002),
        ],
        20,
        true,
    );
    let hardware = kit.on(On::Engine, Finish::Steel);
    for bolt in 0..8 {
        let (s, c) = (bolt as f32 / 8.0 * TAU).sin_cos();
        let right = at(0.107, 0.45 + s * 0.089, -0.055 + c * 0.089);
        hardware.rod(right, right + Vec3::X * 0.006, 0.0045);
        let left = at(-0.107, 0.45 + s * 0.078, -0.135 + c * 0.078);
        hardware.rod(left, left - Vec3::X * 0.006, 0.0045);
    }

    // Skid plate under it all.
    kit.on(On::Engine, Finish::Aluminium)
        .panel(9, 7, 0.004, |i, j| {
            let t = i as f32 / 8.0;
            let across = -1.0 + 2.0 * j as f32 / 6.0;
            let z = -0.275 + 0.385 * t;
            let nose = ((0.28 - t) / 0.28).max(0.0);
            let y = 0.276 + 0.1 * nose * nose + 0.032 * across * across * across * across;
            at(across * (0.083 - 0.02 * nose), y, z)
        });

    // The front sprocket's shaft and the case around it.
    kit.on(On::Engine, Finish::Cases).rod(
        COUNTERSHAFT - Vec3::X * 0.082,
        COUNTERSHAFT - Vec3::X * 0.03,
        0.022,
    );

    // Plumbing: spark plug lead, intake up over the shock's top mount to the
    // air box, radiator hoses.
    let hoses = kit.on(On::Engine, Finish::Rubber);
    let plug = lean(0.81) + Vec3::Z * 0.02;
    hoses.hose(
        &[
            plug + at(0.03, 0.0, 0.0),
            plug + at(0.066, 0.02, 0.03),
            at(0.1, 0.84, 0.05),
        ],
        0.006,
    );
    // The intake and radiator hoses run to parts on the frame, so they go with its skin.
    let hoses = kit.on(On::Frame, Finish::Rubber);
    hoses.tube(
        &catmull(
            &[
                lean(0.76) + Vec3::Z * 0.07,
                at(0.0, 0.85, 0.03),
                at(0.0, 0.895, 0.11),
                at(0.0, 0.85, 0.225),
            ],
            6,
        ),
        12,
        |t| 0.024 + 0.012 * t,
    );
    for side in [-1.0_f32, 1.0] {
        hoses.hose(
            &[
                at(side * 0.1, 0.725, -0.255),
                at(side * 0.085, 0.65, -0.22),
                at(side * 0.09, 0.45, -0.205),
            ],
            0.0115,
        );
    }
    hoses.hose(
        &[
            at(-0.1, 0.92, -0.24),
            at(-0.05, 0.86, -0.19),
            lean(0.77) + at(-0.03, 0.0, -0.06),
        ],
        0.0105,
    );
}

/// The tank, seat, radiators and shrouds, side panels, rear fender and tail.
fn bodywork(kit: &mut Kit<On>) {
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let paint = kit.on(On::Frame, Finish::Paint);
    lengthwise(
        paint,
        0.0,
        &[
            (-0.3, 0.985, 0.052, 0.07, 2.2),
            (-0.27, 0.97, 0.1, 0.095, 2.4),
            (-0.18, 0.96, 0.13, 0.105, 2.6),
            (-0.08, 0.945, 0.125, 0.095, 2.6),
            (-0.02, 0.94, 0.098, 0.068, 2.4),
            (0.03, 0.95, 0.07, 0.04, 2.3),
            (0.075, 0.955, 0.03, 0.012, 2.1),
        ],
    );
    let black = kit.on(On::Frame, Finish::Black);
    black.lathe(
        at(0.0, 1.0645, -0.185),
        Vec3::Y,
        &[
            (-0.003, 0.002),
            (-0.003, 0.03),
            (0.008, 0.03),
            (0.012, 0.024),
            (0.012, 0.002),
        ],
        18,
        true,
    );

    // A seat from up on the tank, down to the flat a rider sits on, at the
    // height the rider's pelvis rests, and up over the rear fender.
    let flat = SEAT_TOP - 0.05;
    lengthwise(
        kit.on(On::Seat, Finish::Seat),
        0.0,
        &[
            (-0.085, 1.04, 0.035, 0.012, 2.5),
            (-0.04, 1.0, 0.07, 0.03, 3.0),
            (0.08, 0.9, 0.098, 0.044, 3.2),
            (0.17, flat + 0.03, 0.115, 0.035, 3.5),
            (0.25, flat, 0.122, 0.05, 3.5),
            (0.45, flat, 0.128, 0.05, 3.5),
            (0.55, 0.855, 0.118, 0.048, 3.5),
            (0.62, 0.9, 0.1, 0.04, 3.2),
            (0.705, 0.94, 0.058, 0.028, 2.6),
            (0.73, 0.95, 0.028, 0.012, 2.4),
        ],
    );
    // The air box, under the seat behind the shock, its tail drawn up over the
    // tyre's top at full bump.
    lengthwise(
        kit.on(On::Frame, Finish::Black),
        0.0,
        &[
            (0.205, 0.805, 0.05, 0.035, 3.0),
            (0.24, 0.79, 0.082, 0.058, 3.5),
            (0.34, 0.781, 0.087, 0.069, 3.5),
            (0.4, 0.81, 0.082, 0.04, 3.5),
            (0.44, 0.83, 0.06, 0.025, 3.5),
            (0.47, 0.84, 0.04, 0.012, 3.0),
        ],
    );

    // Radiators behind the shrouds' scoops, with black louvres over the fins.
    for side in [-1.0_f32, 1.0] {
        let core_x = side * 0.125;
        let (back, front, low, high) = (-0.245, -0.285, 0.70, 0.915);
        let tilt = 0.08;
        kit.on(On::Frame, Finish::Aluminium).hexa([
            at(core_x - 0.045, low, back - tilt),
            at(core_x + 0.045, low, back - tilt),
            at(core_x + 0.045, low, front - tilt),
            at(core_x - 0.045, low, front - tilt),
            at(core_x - 0.045, high, back),
            at(core_x + 0.045, high, back),
            at(core_x + 0.045, high, front),
            at(core_x - 0.045, high, front),
        ]);
        let louvres = kit.on(On::Frame, Finish::Black);
        for slat in 0..11 {
            let t = (slat as f32 + 0.5) / 11.0;
            let y = low + (high - low) * t;
            let z = front - tilt * (1.0 - t) - 0.012;
            louvres.beam(
                at(core_x - 0.048, y, z),
                at(core_x + 0.048, y, z),
                Vec3::Y * 0.0028,
                Vec3::Z * 0.012,
            );
        }
        // The shroud, curving out round the radiator and running back over
        // the tank's flank, with a white stripe that tapers along it.
        let (rows, cols) = (17_usize, 9_usize);
        let shroud = move |t: f32, down: f32, proud: f32| {
            let z = -0.36 + 0.33 * t;
            let top = 1.0 + 0.03 * (t * PI).sin() - 0.05 * t * t;
            let bottom = 0.69 + 0.27 * t.powf(1.15);
            let y = top + (bottom - top) * down;
            // Wide at the scoop, drawn in to the tank at its tail, and bowed
            // out across its height.
            let flare = (1.0 - t).powf(1.5);
            let x = 0.104 + 0.09 * flare + 0.026 * (down * PI).sin() * (1.0 - 0.4 * t) + proud;
            at(side * x, y, z)
        };
        kit.on(On::Frame, Finish::Paint)
            .panel(rows, cols, 0.004, |i, j| {
                shroud(
                    i as f32 / (rows - 1) as f32,
                    j as f32 / (cols - 1) as f32,
                    0.0,
                )
            });
        kit.on(On::Frame, Finish::White)
            .panel(rows, 3, 0.0015, |i, j| {
                let t = i as f32 / (rows - 1) as f32;
                let down = 0.48 + 0.24 * (1.0 - 0.94 * t) * j as f32 / 2.0;
                shroud(t, down, 0.0052)
            });

        // The side number panel, over the subframe.
        let panel = |i: usize, j: usize| {
            let t = i as f32 / 12.0;
            let down = j as f32 / 7.0;
            let z = 0.1 + 0.5 * t + 0.07 * down * (1.0 - t);
            let top = 0.845 - 0.012 * t;
            let bottom = 0.815 - 0.2 * (1.0 - t).powf(1.5) * (1.0 - 0.45 * (1.0 - t).powi(8));
            let y = top + (bottom - top) * down;
            let x = 0.106 + 0.016 * (t * PI).sin() - 0.012 * down * down;
            at(side * x, y, z)
        };
        kit.on(On::Frame, Finish::White).panel(13, 8, 0.004, panel);
        seven(
            kit.on(On::Frame, Finish::Black),
            at(side * 0.126, 0.772, 0.24),
            Vec3::NEG_Z * side,
            Vec3::Y,
            Vec3::X * 0.0015,
            0.046,
        );
    }

    // The rear fender, long and rising to its tip, high enough over the axle
    // for the tyre to come up under it.
    kit.on(On::Fender, Finish::White)
        .panel(15, 9, 0.004, |i, j| {
            let t = i as f32 / 14.0;
            let across = -1.0 + 2.0 * j as f32 / 8.0;
            let z = 0.42 + 0.57 * t;
            let y = 0.83 + 0.12 * t.sqrt() + 0.02 * t * t;
            let width = 0.112 - 0.06 * t * t;
            at(across * width, y - 0.055 * across * across, z)
        });
    // The tail light, on the fender behind the seat's end.
    kit.on(On::Fender, Finish::Tail)
        .block(at(0.0, 0.957, 0.752), Vec3::new(0.038, 0.016, 0.012));
}

/// The header out of the cylinder's front, round the right side and back to a
/// silencer up beside the rear fender.
fn exhaust(kit: &mut Kit<On>) {
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    kit.on(On::Exhaust, Finish::Steel).tube(
        &catmull(
            &[
                at(0.0, 0.765, -0.17),
                at(0.05, 0.74, -0.225),
                at(0.115, 0.66, -0.235),
                at(0.15, 0.585, -0.15),
                at(0.158, 0.57, -0.03),
                at(0.16, 0.605, 0.12),
                at(0.163, 0.68, 0.27),
                at(0.168, 0.74, 0.39),
            ],
            5,
        ),
        10,
        |t| 0.0175 + 0.008 * (((t - 0.35) / 0.3).clamp(0.0, 1.0) * PI).sin() + 0.009 * t,
    );
    let start = at(0.168, 0.735, 0.38);
    let end = at(0.178, 0.84, 0.86);
    let line = (end - start).normalize_or(Vec3::Z);
    let length = start.distance(end);
    kit.on(On::Exhaust, Finish::Aluminium).lathe(
        start,
        line,
        &[
            (0.0, 0.03),
            (0.06, 0.05),
            (length - 0.075, 0.05),
            (length - 0.075, 0.03),
        ],
        20,
        true,
    );
    kit.on(On::Exhaust, Finish::Anodised).lathe(
        start,
        line,
        &[
            (length - 0.08, 0.002),
            (length - 0.08, 0.052),
            (length - 0.03, 0.052),
            (length, 0.038),
            (length, 0.018),
            (length - 0.04, 0.016),
            (length - 0.04, 0.002),
        ],
        20,
        true,
    );
    // The strap holding it to the subframe.
    let strap = start + line * length * 0.48;
    kit.on(On::Exhaust, Finish::Black).lathe(
        strap,
        line,
        &[
            (-0.012, 0.002),
            (-0.012, 0.0525),
            (0.012, 0.0525),
            (0.012, 0.002),
        ],
        20,
        true,
    );
    kit.on(On::Exhaust, Finish::Aluminium).beam(
        strap + Vec3::new(-0.045, 0.012, 0.0),
        at(0.09, 0.885, 0.6),
        Vec3::Y * 0.012,
        Vec3::X * 0.004,
    );
}

/// Footpegs, brake pedal, gear lever.
fn controls(kit: &mut Kit<On>) {
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    for side in [-1.0_f32, 1.0] {
        let peg = at(side * PEG.x, PEG.y, PEG.z);
        let pegs = kit.on(On::Engine, Finish::Steel);
        // Serrated cross-bars, to keep a boot on.
        for row in 0..5 {
            let z = peg.z - 0.036 + 0.018 * row as f32;
            let tall = if row % 2 == 0 { 0.011 } else { 0.008 };
            pegs.beam(
                at(side * (PEG.x - 0.055), peg.y, z),
                at(side * (PEG.x + 0.05), peg.y, z),
                Vec3::Y * tall,
                Vec3::Z * 0.0055,
            );
        }
        pegs.rod(
            at(side * (PEG.x - 0.06), peg.y, peg.z),
            at(side * (PEG.x + 0.052), peg.y, peg.z),
            0.008,
        );
        // Its bracket off the cradle, passing under the chain.
        kit.on(On::Engine, Finish::FrameCoat).beam(
            at(side * 0.058, 0.42, 0.15),
            at(side * (PEG.x - 0.055), peg.y, peg.z),
            Vec3::Y * 0.012,
            Vec3::Z * 0.022,
        );
    }
    // The brake pedal on the right, forward from under the peg.
    let brake = kit.on(On::Engine, Finish::Anodised);
    brake.hose(
        &[
            at(0.108, PEG.y - 0.005, PEG.z - 0.035),
            at(0.118, PEG.y, PEG.z - 0.1),
            at(0.128, PEG.y + 0.02, PEG.z - 0.16),
            at(0.175, PEG.y + 0.05, PEG.z - 0.19),
        ],
        0.0075,
    );
    brake.block(
        at(0.178, PEG.y + 0.052, PEG.z - 0.19),
        Vec3::new(0.02, 0.006, 0.015),
    );
    // The gear lever on the left, off its shaft behind the sprocket cover.
    let shift = at(-0.085, 0.385, 0.045);
    brake.rod(shift + Vec3::X * 0.025, shift - Vec3::X * 0.035, 0.009);
    let tip = at(-0.135, PEG.y + 0.02, PEG.z - 0.17);
    brake.hose(
        &[shift - Vec3::X * 0.032, at(-0.128, 0.42, 0.06), tip],
        0.0065,
    );
    kit.on(On::Engine, Finish::Rubber)
        .rod(tip - Vec3::X * 0.008, tip - Vec3::X * 0.062, 0.0085);
    // The sprocket cover over the front sprocket's top half.
    kit.on(On::Engine, Finish::Black)
        .panel(5, 3, 0.003, |i, j| {
            let t = i as f32 / 4.0;
            let down = j as f32 / 2.0;
            let z = COUNTERSHAFT.z - 0.055 + 0.11 * t;
            let y = COUNTERSHAFT.y + 0.058 - 0.05 * down;
            at(-CHAIN_X - 0.014, y, z)
        });
}

/// The rear shock between its mounts as built: body and reservoir from the top, the spring
/// between its seats, the chrome shaft and lower seat from the bottom. It is placed each frame
/// between its two mounts, so the spring squeezes as the arm rises.
fn shock(kit: &mut Kit<On>) {
    let down = (SHOCK_BOTTOM - SHOCK_TOP).normalize_or(Vec3::NEG_Y);
    let length = SHOCK_TOP.distance(SHOCK_BOTTOM);
    let side = Vec3::X;
    let at = |along: f32| SHOCK_TOP + down * along;
    let body = kit.on(On::Shock(Piece::Second), Finish::Anodised);
    body.lathe(
        SHOCK_TOP,
        down,
        &[
            (-0.012, 0.002),
            (-0.012, 0.014),
            (0.012, 0.014),
            (0.022, 0.024),
            (0.04, 0.024),
            (SHOCK_TOP_SEAT - 0.006, 0.024),
            (SHOCK_TOP_SEAT - 0.006, 0.043),
            (SHOCK_TOP_SEAT, 0.043),
            (SHOCK_TOP_SEAT, 0.024),
            (0.235, 0.024),
            (0.24, 0.016),
            (0.24, 0.002),
        ],
        20,
        true,
    );
    // The gas reservoir beside the body, on a short hose.
    let reservoir = at(0.09) + side * 0.052 + Vec3::Z * 0.012;
    body.rod(reservoir - down * 0.06, reservoir + down * 0.06, 0.021);
    body.hose(
        &[
            at(0.018) + side * 0.02,
            at(0.012) + side * 0.05,
            reservoir - down * 0.058,
        ],
        0.005,
    );
    kit.on(On::Shock(Piece::First), Finish::Chrome).lathe(
        SHOCK_BOTTOM,
        -down,
        &[
            (-0.012, 0.002),
            (-0.012, 0.014),
            (SHOCK_BOTTOM_SEAT - 0.002, 0.016),
            (SHOCK_BOTTOM_SEAT - 0.002, 0.04),
            (SHOCK_BOTTOM_SEAT + 0.004, 0.04),
            (SHOCK_BOTTOM_SEAT + 0.004, 0.0088),
            (0.3, 0.0088),
            (0.3, 0.002),
        ],
        18,
        true,
    );
    // The coil, between the seats.
    let rest = length - SHOCK_TOP_SEAT - SHOCK_BOTTOM_SEAT;
    let across = down.cross(side).normalize_or(Vec3::Z);
    let (turns, samples, radius) = (8.0, 128, 0.034);
    let path: Vec<Vec3> = (0..=samples)
        .map(|k| {
            let t = k as f32 / samples as f32;
            let (s, c) = (t * turns * TAU).sin_cos();
            at(SHOCK_TOP_SEAT + t * rest) + side * (c * radius) + across * (s * radius)
        })
        .collect();
    kit.on(On::Shock(Piece::Span), Finish::Spring)
        .tube(&path, 8, |_| 0.0062);
}

/// A bike-frame point in the chain's side plane.
fn chain_point(p: Vec3) -> Vec2 {
    Vec2::new(p.z, p.y)
}

/// Every part of the bike, on what carries it.
fn all_parts() -> Kit<On> {
    let mut kit = Kit::default();
    let (front, rear) = (front_wheel(), rear_wheel());
    wheel(&mut kit, &front);
    wheel(&mut kit, &rear);
    sprocket(
        kit.on(On::RearHub, Finish::Anodised),
        REAR_AXLE - Vec3::X * CHAIN_X,
        REAR_SPROCKET,
        REAR_TEETH,
        true,
    );
    sprocket(
        kit.on(On::Engine, Finish::Steel),
        COUNTERSHAFT - Vec3::X * CHAIN_X,
        FRONT_SPROCKET,
        13,
        false,
    );
    fork(&mut kit);
    slider(&mut kit);
    swingarm(&mut kit);
    chassis(&mut kit);
    shock(&mut kit);
    kit
}
