//! CONCRETE, the structure: everything under one roof slab at y 4.
//!
//! Three levels 4 m apart: U (0), M (-4) and S (-8). The mall fills
//! x -40..8, z -19..19: halls at both ends, and between them a canyon cut
//! through the upper floor (x -28..-4, z -7..7) whose long sides are 54
//! degree steel flanks to surf. North of the mall the loading dock and its
//! catwalk (z -30..-19); south the metro hall, open from platform to roof
//! (z 19..30); east, past a strip that holds the lift and the passages
//! (x 8..12), three parking decks joined by ramps (x 12..40).
use super::*;
use crate::room::furnish::*;

pub(super) const U: f32 = 0.0;
pub(super) const M: f32 = -4.0;
pub(super) const S: f32 = -8.0;
pub(super) const TILE: Skin = Skin(Mat::Tile, 0xcfc8ba);
const DECK: Skin = Skin(Mat::Concrete, 0x8f8d88);
const HAZARD: Skin = Skin(Mat::Plastic, 0xe0b23a);

fn shell(s: &mut Site) {
    s.solid(vec3(-41.0, -9.5, -31.0), vec3(41.0, -9.0, 31.0), CONCRETE);
    let walls = [
        (vec3(-41.0, -9.5, -31.0), vec3(41.0, 4.3, -30.0)),
        (vec3(-41.0, -9.5, 30.0), vec3(41.0, 4.3, 31.0)),
        (vec3(-41.0, -9.5, -30.0), vec3(-40.0, 4.3, 30.0)),
        (vec3(40.0, -9.5, -30.0), vec3(41.0, 4.3, 30.0)),
    ];
    for (a, b) in walls {
        s.solid(a, b, SHADOW);
    }
    // The roof, and the glass lantern that lets daylight into the canyon.
    s.ring(
        vec3(-41.0, 4.0, -31.0),
        vec3(41.0, 4.3, 31.0),
        vec3(-26.0, 0.0, -5.0),
        vec3(-6.0, 0.0, 5.0),
        CONCRETE,
    );
    let curbs = [
        (vec3(-26.3, 4.3, -5.3), vec3(-5.7, 6.0, -5.0)),
        (vec3(-26.3, 4.3, 5.0), vec3(-5.7, 6.0, 5.3)),
        (vec3(-26.3, 4.3, -5.0), vec3(-26.0, 6.0, 5.0)),
        (vec3(-6.0, 4.3, -5.0), vec3(-5.7, 6.0, 5.0)),
    ];
    for (a, b) in curbs {
        s.solid(a, b, CONCRETE);
    }
    s.solid(vec3(-26.3, 6.0, -5.3), vec3(-5.7, 6.06, 5.3), GLASS);
    for i in 1..5 {
        let x = -26.0 + i as f32 * 4.0;
        s.trim(vec3(x - 0.05, 5.9, -5.0), vec3(x + 0.05, 6.0, 5.0), IRON);
    }
}

/// Level comb plates and chevrons are trim. Only the original continuous
/// slab and the two floors contact the rider, even at the transitions.
fn escalator(s: &mut Site, top: Vec3, down: Vec3, speed: f32) {
    let belt = crate::api::Escalator {
        ramp: s.room.blocks.len(),
        speed,
        landing: 0.8,
    };
    let tread = Skin(Mat::Metal, 0x4a4f55);
    s.slope(top, down, PI / 6.0, vec3(1.6, 0.35, 8.0), tread);
    s.room.escalators.push(belt);
    let Some(ramp) = s.room.blocks.get(belt.ramp).copied() else {
        return;
    };
    let fall = ramp.rot * Vec3::Z;
    let bottom = top + fall * (2.0 * ramp.half.z);
    let arrow = |s: &mut Site, at: Vec3, axis: Vec3| {
        let forward = axis * speed.signum() * 0.17;
        for side in [-0.32, 0.32] {
            beam(
                s,
                at - forward + Vec3::Z * side,
                at + forward,
                0.055,
                HAZARD,
            );
        }
    };
    for (edge, out) in [(top, -down), (bottom, down)] {
        let end = edge + out * belt.landing;
        s.trim(edge - Vec3::Z * 0.78, end + vec3(0.0, 0.009, 0.78), tread);
        arrow(s, (edge + end) * 0.5 + Vec3::Y * 0.013, down);
    }
    for along in [0.2, 0.8] {
        arrow(s, top.lerp(bottom, along) + ramp.rot * Vec3::Y * 0.01, fall);
    }
}

/// Floors, the canyon and its flanks, escalators, and every wall of the mall.
fn mall(s: &mut Site) {
    s.solid(vec3(-40.0, -4.3, -22.0), vec3(8.0, M, 19.0), TILE);
    s.ring(
        vec3(-40.0, -0.3, -22.0),
        vec3(8.0, U, 19.0),
        vec3(-28.0, 0.0, -7.0),
        vec3(-4.0, 0.0, 7.0),
        TILE,
    );
    for (z, down, back) in [(-7.0, Vec3::Z, -7.3), (7.0, Vec3::NEG_Z, 7.0)] {
        s.slope(vec3(-16.0, U, z), down, 0.9425, vec3(24.0, 0.3, 5.15), TEAL);
        s.solid(vec3(-28.0, M, back), vec3(-4.0, -0.3, back + 0.3), CONCRETE);
        // Balustrade along the gallery, open in two places where the flank is entered.
        let rail = z + down.z * -0.06;
        for (x0, x1) in [(-28.0, -22.0), (-19.0, -13.0), (-10.0, -4.0)] {
            s.solid(vec3(x0, U, rail), vec3(x1, 1.05, z), GLASS);
        }
    }
    // At both ends of the canyon the north lane descends, the south climbs.
    for (x, down) in [(-28.0, Vec3::X), (-4.0, Vec3::NEG_X)] {
        for (z, speed) in [(-1.2, 1.0), (1.2, -1.0)] {
            escalator(s, vec3(x, U, z), down, speed);
            for side in [-0.8, 0.8] {
                s.slope(
                    vec3(x, 0.95, z + side),
                    down,
                    PI / 6.0,
                    vec3(0.05, 0.9, 8.0),
                    GLASS,
                );
                beam(
                    s,
                    vec3(x, 1.0, z + side),
                    vec3(x, -3.0, z + side) + down * 6.93,
                    0.08,
                    Skin(Mat::Rubber, 0x1c1d1f),
                );
            }
        }
        let edge = x - down.x * 0.06;
        for (z0, z1) in [(-7.0, -2.0), (-0.4, 0.4), (2.0, 7.0)] {
            s.solid(vec3(edge, U, z0), vec3(x, 1.05, z1), GLASS);
        }
        // The halls below meet the canyon through a full-width opening.
        let hall = Run {
            along_x: false,
            at: x - down.x * 0.12,
            a: -19.0,
            b: 19.0,
            y: M,
            h: 3.7,
            t: 0.24,
        };
        s.wall(
            hall,
            CONCRETE,
            &[door(-13.0), open(-4.1, 4.1, 0.0, 3.7), door(12.5)],
        );
        s.swing(
            "Door",
            spot(hall.at, M, -13.0, EAST),
            down.x * 1.5,
            vec3(1.0, 2.13, 0.05),
            STEEL,
        );
        s.swing(
            "Door",
            spot(hall.at, M, 12.5, EAST),
            down.x * 1.5,
            vec3(1.0, 2.13, 0.05),
            STEEL,
        );
    }
    s.basin(
        vec3(-17.5, M, -1.2),
        vec3(-14.5, M + 0.5, 1.2),
        0.2,
        Skin(Mat::Stone, 0x8f8b86),
    );
    s.light(vec3(-16.0, -1.0, 0.0), COOL, 14.0, 1.2, 8);
    // Lower level: the walls to the dock and to the metro hall.
    let run = |at, y, h| Run {
        along_x: true,
        at,
        a: -40.0,
        b: 8.0,
        y,
        h,
        t: 0.24,
    };
    s.wall(
        run(-19.0, M, 3.7),
        CONCRETE,
        &[
            open(-35.0, -32.0, 0.0, 3.0),
            open(-25.5, -22.5, 0.0, 2.8),
            open(-17.5, -14.5, 0.0, 2.8),
            door(-8.5),
            door(1.0),
        ],
    );
    s.wall(
        run(19.0, M, 4.0),
        CONCRETE,
        &[open(-36.0, -32.0, 0.0, 3.2), open(0.0, 4.0, 0.0, 3.2)],
    );
    s.solid(vec3(-40.0, -9.0, 18.7), vec3(8.0, M, 19.0), SHADOW);
    for (x, a, b, at) in [
        (-20.0, -19.0, -7.3, -10.5),
        (-12.0, -19.0, -7.3, -10.5),
        (-16.0, 7.3, 19.0, 10.0),
    ] {
        s.wall(
            Run {
                along_x: false,
                at: x,
                a,
                b,
                y: M,
                h: 3.7,
                t: 0.2,
            },
            CONCRETE,
            &[door(at)],
        );
        s.swing(
            "Door",
            spot(x, M, at, EAST),
            1.5,
            vec3(1.0, 2.13, 0.05),
            STEEL,
        );
    }
    // Upper level: back walls, then shopfronts and the walls between units.
    s.wall(
        run(-19.0, U, 4.0),
        CONCRETE,
        &[door(-38.0), door(-18.5), door(5.5)],
    );
    s.wall(
        run(19.0, U, 4.0),
        CONCRETE,
        &[glass(-39.0, -29.0, 0.9, 2.6), glass(-15.0, -5.0, 0.9, 2.6)],
    );
    s.wall(
        run(-11.0, U, 4.0),
        PLASTER,
        &[
            open(-36.0, -32.0, 0.0, 2.8),
            glass(-31.4, -28.6, 0.2, 2.8),
            glass(-27.4, -23.6, 0.9, 2.8),
            open(-23.0, -21.0, 0.0, 2.5),
            glass(-20.4, -16.6, 0.9, 2.8),
            glass(-15.4, -11.0, 0.2, 2.8),
            open(-10.4, -8.8, 0.0, 2.4),
            glass(-8.2, -4.6, 0.2, 2.8),
            open(0.0, 4.0, 0.0, 2.8),
        ],
    );
    s.wall(
        run(11.0, U, 4.0),
        PLASTER,
        &[
            glass(-39.4, -35.6, 0.2, 2.8),
            open(-35.0, -33.0, 0.0, 2.5),
            glass(-32.4, -28.6, 0.2, 2.8),
            glass(-27.4, -24.6, 0.2, 2.8),
            open(-24.0, -20.0, 0.0, 2.8),
            glass(-19.4, -16.6, 0.2, 2.8),
            glass(-15.4, -12.6, 0.2, 2.8),
            open(-12.0, -10.0, 0.0, 2.5),
            glass(-9.4, -4.6, 0.2, 2.8),
            door(1.0),
            glass(2.6, 6.6, 0.9, 2.4),
        ],
    );
    for x in [-28.0, -16.0, -4.0] {
        for (a, b) in [(-19.0, -11.0), (11.0, 19.0)] {
            s.wall(
                Run {
                    along_x: false,
                    at: x,
                    a,
                    b,
                    y: U,
                    h: 4.0,
                    t: 0.2,
                },
                PLASTER,
                &[],
            );
        }
    }
    for (x, arc) in [(-38.0, 1.5), (-18.5, 1.5), (5.5, 1.5)] {
        s.swing(
            "Back door",
            spot(x, U, -19.0, NORTH),
            arc,
            vec3(1.0, 2.13, 0.05),
            STEEL,
        );
    }
    s.swing(
        "Door",
        spot(1.0, U, 11.0, NORTH),
        1.5,
        vec3(1.0, 2.13, 0.05),
        WALNUT,
    );
}

/// The strip between mall and parking: passages on two levels, the lift,
/// the service tunnel from the dock and the link to the platform.
fn strip(s: &mut Site) {
    let w = |at, a, b, y, h| Run {
        along_x: false,
        at,
        a,
        b,
        y,
        h,
        t: 0.3,
    };
    for (at, lift) in [(8.15, true), (11.85, false)] {
        let rise = if lift { 0.3 } else { 1.3 };
        s.wall(
            w(at, -30.0, -19.0, -5.3, 9.3),
            CONCRETE,
            &[open(-29.0, -25.0, rise, rise + 3.5)],
        );
        s.wall(
            w(at, 19.0, 30.0, -9.0, 13.0),
            CONCRETE,
            &[open(20.0, 23.0, 1.0, 3.6)],
        );
        for y in [M, U] {
            if lift {
                s.wall(
                    w(at, -19.0, 19.0, y, 4.0),
                    CONCRETE,
                    &[open(-3.0, 3.0, 0.0, 3.0), open(5.0, 6.0, 0.0, 2.2)],
                );
            } else {
                s.wall(
                    w(at, -19.0, 19.0, y, 4.0),
                    CONCRETE,
                    &[open(-3.0, 3.0, 0.0, 3.0)],
                );
            }
        }
    }
    for y in [M, U] {
        s.solid(vec3(8.0, y - 0.3, -3.0), vec3(12.0, y, 3.0), TILE);
    }
    for z in [-3.2, 3.0, 4.3, 6.5] {
        s.solid(vec3(8.3, -4.3, z), vec3(11.7, 4.0, z + 0.2), CONCRETE);
    }
    s.solid(vec3(8.0, -4.3, 4.5), vec3(11.7, M, 6.5), CONCRETE);
    s.solid(vec3(8.0, -0.3, 4.5), vec3(9.0, U, 6.5), CONCRETE);
    // The orange call post rides with the car and shows in both doorways.
    let skin = Skin(Mat::Metal, 0xc9c2b4);
    let car = vec![
        part(vec3(-0.94, -0.12, -0.98), vec3(0.94, 0.0, 0.98), STEEL),
        part(vec3(-0.94, 0.0, 0.9), vec3(0.94, 2.3, 0.98), skin),
        part(vec3(-0.94, 0.0, -0.98), vec3(-0.88, 2.3, 0.98), skin),
        part(vec3(0.88, 0.0, -0.98), vec3(0.94, 2.3, 0.98), skin),
        part(vec3(-0.94, 2.3, -0.98), vec3(0.94, 2.36, 0.98), skin),
        part(vec3(0.3, -4.0, -0.98), vec3(0.42, 6.3, -0.9), SIGNAL),
        ghost(vec3(-0.5, 2.27, -0.3), vec3(0.5, 2.3, 0.3), lit(COOL)),
    ];
    s.prop(
        "Lift",
        spot(10.0, M, 5.5, WEST),
        Kind::Lift(Vec3::Y * 4.0),
        400.0,
        car,
    );
    s.ajar();
    // Service tunnel: a metre of ramp from the truck apron up to the middle deck.
    ramp(
        s,
        vec3(11.7, M, -27.0),
        Vec3::NEG_X,
        (3.4, 1.0),
        (4.0, 0.4),
        TAR,
    );
    for z in [-29.3, -25.0] {
        s.solid(vec3(8.3, -5.3, z), vec3(11.7, -0.5, z + 0.3), CONCRETE);
    }
    s.solid(vec3(8.3, -0.5, -29.3), vec3(11.7, -0.2, -24.7), CONCRETE);
    s.solid(vec3(8.0, -8.3, 20.0), vec3(12.0, S, 23.0), TILE);
    for z in [19.7, 23.0] {
        s.solid(vec3(8.3, -8.3, z), vec3(11.7, -5.4, z + 0.3), CONCRETE);
    }
    s.solid(vec3(8.3, -5.4, 19.7), vec3(11.7, -5.1, 23.3), CONCRETE);
    for (y, z) in [(3.99, 0.0), (-0.31, 0.0), (-5.41, 21.5)] {
        s.lamp(vec3(10.0, y, z), COOL, 1.1, 0);
    }
}

/// One metro carriage whose west end is at `x`.
fn carriage(s: &mut Site, x: f32) {
    let paint = Skin(Mat::Metal, 0xd8d4c8);
    let floor = S + 0.05;
    s.solid(vec3(x, -9.0, 26.7), vec3(x + 13.8, floor, 29.5), IRON);
    let side = |at| Run {
        along_x: true,
        at,
        a: x,
        b: x + 13.8,
        y: floor,
        h: 2.2,
        t: 0.12,
    };
    s.wall(
        side(26.76),
        paint,
        &[
            open(x + 2.0, x + 3.6, 0.0, 2.0),
            glass(x + 4.4, x + 9.4, 0.8, 1.8),
            open(x + 10.2, x + 11.8, 0.0, 2.0),
        ],
    );
    s.wall(
        side(29.44),
        paint,
        &[
            glass(x + 1.0, x + 6.0, 0.8, 1.8),
            glass(x + 7.8, x + 12.8, 0.8, 1.8),
        ],
    );
    for at in [x + 0.06, x + 13.74] {
        s.wall(
            Run {
                along_x: false,
                at,
                a: 26.7,
                b: 29.5,
                y: floor,
                h: 2.2,
                t: 0.12,
            },
            paint,
            &[glass(27.3, 28.9, 0.8, 1.8)],
        );
    }
    s.solid(
        vec3(x - 0.05, floor + 2.2, 26.65),
        vec3(x + 13.85, floor + 2.4, 29.55),
        STEEL,
    );
    s.trim(
        vec3(x, floor + 0.35, 26.69),
        vec3(x + 13.8, floor + 0.6, 26.7),
        SIGNAL,
    );
    s.solid(
        vec3(x + 0.6, floor, 28.95),
        vec3(x + 13.2, floor + 0.45, 29.38),
        Skin(Mat::Fabric, 0x2f5d8a),
    );
    panel(
        s,
        "Train door",
        spot(x + 2.0, floor, 26.67, NORTH),
        (1.6, 2.0),
        Vec3::X * 1.5,
        STEEL,
    );
    panel(
        s,
        "Train door",
        spot(x + 10.2, floor, 26.67, NORTH),
        (1.6, 2.0),
        Vec3::NEG_X * 1.5,
        STEEL,
    );
    s.ajar();
    s.lamp(vec3(x + 6.9, floor + 2.19, 28.1), COOL, 1.2, 0);
}

/// The metro hall: platform, a mezzanine along its north side, a train.
fn station(s: &mut Site) {
    s.solid(
        vec3(-40.0, -9.0, 19.0),
        vec3(8.0, S, 26.5),
        Skin(Mat::Tile, 0x9a9790),
    );
    s.trim(vec3(-40.0, S, 26.0), vec3(8.0, S + 0.01, 26.3), HAZARD);
    s.solid(vec3(-40.0, -4.3, 19.0), vec3(8.0, M, 22.5), CONCRETE);
    for (x0, x1) in [(-40.0, -22.0), (-20.0, -4.0), (-2.0, 8.0)] {
        s.solid(vec3(x0, M, 22.44), vec3(x1, M + 1.05, 22.5), GLASS);
    }
    // Two flights down from the mezzanine, back to back.
    for (foot, dir, x0) in [(-14.0, Vec3::NEG_X, -22.0), (-10.0, Vec3::X, -4.0)] {
        s.stairs(vec3(foot, S, 23.4), dir, 1.8, 20, CONCRETE);
        s.solid(vec3(x0, -4.3, 22.5), vec3(x0 + 2.0, M, 24.3), CONCRETE);
        s.solid(vec3(x0, M, 24.24), vec3(x0 + 2.0, M + 1.05, 24.3), GLASS);
        let end = x0 + 1.0 + dir.x;
        s.solid(
            vec3(end - 0.03, M, 22.5),
            vec3(end + 0.03, M + 1.05, 24.3),
            GLASS,
        );
    }
    for x in [-36.0, -27.0, -17.0, -7.0, 3.0] {
        s.solid(
            vec3(x - 0.25, S, 21.9),
            vec3(x + 0.25, -4.3, 22.4),
            CONCRETE,
        );
    }
    carriage(s, -32.0);
    carriage(s, -17.8);
    for z in [27.3, 28.8] {
        s.trim(vec3(-40.0, -9.0, z), vec3(8.0, -8.9, z + 0.1), STEEL);
    }
    for x in [-40.0, 7.9] {
        s.trim(vec3(x, -9.0, 26.6), vec3(x + 0.1, -5.2, 29.9), DARK);
    }
    // Long fittings hung from the roof over the platform edge.
    for x in [-34.0, -22.0, -10.0, 2.0] {
        s.trim(
            vec3(x - 0.6, -4.6, 24.9),
            vec3(x + 0.6, -4.5, 25.1),
            lit(COOL),
        );
        beam(s, vec3(x, -4.5, 25.0), vec3(x, 4.0, 25.0), 0.03, IRON);
        s.light(vec3(x, -4.9, 25.0), COOL, 9.0, 1.3, 0);
    }
    for x in [-30.0, -6.0] {
        s.lamp(vec3(x, -4.31, 20.6), WARM, 1.1, 0);
    }
    s.light(vec3(-16.0, -1.0, 20.7), WARM, 10.0, 1.1, 0);
}

/// Loading dock: truck apron a metre below the dock edge, a catwalk above.
fn dock(s: &mut Site) {
    s.solid(vec3(-40.0, -5.3, -30.0), vec3(8.3, -5.0, -22.3), TAR);
    s.solid(vec3(-40.0, -5.3, -22.3), vec3(8.0, M, -22.0), SHADOW);
    for i in 0..12 {
        let x = -38.0 + i as f32 * 4.0;
        s.trim(vec3(x, -4.5, -22.34), vec3(x + 0.6, -4.1, -22.3), HAZARD);
    }
    s.stairs(vec3(-38.5, -5.0, -23.8), Vec3::Z, 1.4, 5, CONCRETE);
    // Steel stair from the apron to the catwalk.
    s.stairs(vec3(-27.5, -5.0, -23.1), Vec3::NEG_X, 1.4, 25, STEEL);
    s.solid(vec3(-36.5, -0.3, -23.8), vec3(-35.0, U, -22.0), STEEL);
    let rails = [
        (vec3(-40.0, U, -22.0), vec3(-36.5, 1.0, -21.94)),
        (vec3(-35.0, U, -22.0), vec3(8.0, 1.0, -21.94)),
        (vec3(-36.5, U, -23.86), vec3(-35.0, 1.0, -23.8)),
        (vec3(-36.56, U, -23.86), vec3(-36.5, 1.0, -22.0)),
    ];
    for (a, b) in rails {
        s.solid(a, b, STEEL);
    }
    // A box truck backed onto the dock, its body open to walk into.
    let white = Skin(Mat::Metal, 0xe4e2dc);
    s.solid(vec3(-19.1, -5.0, -28.2), vec3(-16.9, -4.6, -22.5), IRON);
    s.solid(vec3(-19.3, -4.6, -28.3), vec3(-16.7, M, -22.35), STEEL);
    for x in [-19.3, -16.78] {
        s.solid(vec3(x, M, -28.3), vec3(x + 0.08, -1.6, -22.35), white);
    }
    s.solid(vec3(-19.3, M, -28.3), vec3(-16.7, -1.6, -28.22), white);
    s.solid(vec3(-19.3, -1.6, -28.3), vec3(-16.7, -1.52, -22.35), white);
    s.solid(vec3(-19.2, -4.6, -29.9), vec3(-16.8, -2.3, -28.3), TEAL);
    s.trim(
        vec3(-19.1, -3.3, -29.92),
        vec3(-16.9, -2.5, -29.9),
        Skin(Mat::Glass, 0x2c3a40),
    );
    let crate_skin = Skin(Mat::Wood, 0xa98455);
    s.loose(
        "Crate",
        spot(-18.5, M, -27.4, NORTH),
        16.0,
        crate_box(0.7, crate_skin),
    );
    s.loose(
        "Crate",
        spot(-17.6, M, -27.3, NORTH),
        16.0,
        crate_box(0.7, crate_skin),
    );
    s.loose(
        "Crate",
        spot(-18.5, M + 0.7, -27.4, NORTH),
        12.0,
        crate_box(0.6, crate_skin),
    );
    // Forklift on the apron; loose freight on the dock.
    s.solid(vec3(-8.0, -5.0, -27.0), vec3(-6.6, -4.2, -25.0), HAZARD);
    s.solid(vec3(-7.9, -4.2, -26.9), vec3(-6.7, -3.0, -26.8), IRON);
    s.solid(vec3(-7.8, -5.0, -24.9), vec3(-7.7, -2.6, -24.8), IRON);
    s.solid(vec3(-6.9, -5.0, -24.9), vec3(-6.8, -2.6, -24.8), IRON);
    s.trim(vec3(-7.7, -4.9, -24.8), vec3(-7.5, -4.85, -23.7), STEEL);
    s.trim(vec3(-7.1, -4.9, -24.8), vec3(-6.9, -4.85, -23.7), STEEL);
    for (x, z) in [(-30.0, -20.4), (-29.2, -20.3), (-3.0, -20.0)] {
        s.loose(
            "Crate",
            spot(x, M, z, NORTH),
            16.0,
            crate_box(0.7, crate_skin),
        );
    }
    s.loose(
        "Pallet",
        spot(-13.0, M, -20.6, NORTH),
        18.0,
        vec![part(vec3(-0.6, 0.0, -0.5), vec3(0.6, 0.14, 0.5), PLY)],
    );
    s.item(
        "Parcel",
        vec3(-13.2, M + 0.14, -20.6),
        vec3(0.5, 0.4, 0.4),
        Skin(Mat::Paper, 0xb8a888),
    );
    s.item(
        "Parcel",
        vec3(-12.7, M + 0.14, -20.6),
        vec3(0.4, 0.3, 0.3),
        Skin(Mat::Paper, 0xa98455),
    );
    for (x, z) in [(-22.0, -24.5), (-21.2, -24.6)] {
        s.item(
            "Drum",
            vec3(x, -5.0, z),
            vec3(0.5, 0.8, 0.5),
            Skin(Mat::Metal, 0x2f5d8a),
        );
    }
    for z in [-24.0, -26.0] {
        s.item(
            "Cone",
            vec3(4.0, -5.0, z),
            vec3(0.25, 0.45, 0.25),
            Skin(Mat::Plastic, 0xf06a2c),
        );
    }
    // Doors that slide along the dock wall.
    panel(
        s,
        "Dock door",
        spot(-35.0, M, -19.15, NORTH),
        (3.0, 3.0),
        Vec3::NEG_X * 3.0,
        STEEL,
    );
    s.ajar();
    panel(
        s,
        "Dock door",
        spot(-25.5, M, -19.15, NORTH),
        (3.0, 2.8),
        Vec3::NEG_X * 3.0,
        STEEL,
    );
    panel(
        s,
        "Dock door",
        spot(-17.5, M, -19.15, NORTH),
        (3.0, 2.8),
        Vec3::X * 3.0,
        STEEL,
    );
    s.ajar();
    s.swing(
        "Door",
        spot(-8.5, M, -19.0, NORTH),
        1.5,
        vec3(1.0, 2.13, 0.05),
        STEEL,
    );
    s.swing(
        "Door",
        spot(1.0, M, -19.0, NORTH),
        1.5,
        vec3(1.0, 2.13, 0.05),
        STEEL,
    );
    for x in [-30.0, -12.0, 2.0] {
        s.trim(
            vec3(x - 0.6, -0.9, -26.1),
            vec3(x + 0.6, -0.8, -25.9),
            lit(COOL),
        );
        beam(s, vec3(x, -0.8, -26.0), vec3(x, 4.0, -26.0), 0.03, IRON);
        s.light(vec3(x, -1.2, -26.0), COOL, 12.0, 1.3, 0);
    }
}

/// Three decks, two ramps: down the west one, back up the east.
fn parking(s: &mut Site) {
    s.solid(vec3(12.0, -8.3, -30.0), vec3(40.0, S, 30.0), DECK);
    s.ring(
        vec3(12.0, -4.3, -30.0),
        vec3(40.0, M, 30.0),
        vec3(27.0, 0.0, -8.0),
        vec3(32.0, 0.0, 8.0),
        DECK,
    );
    s.ring(
        vec3(12.0, -0.3, -30.0),
        vec3(40.0, U, 30.0),
        vec3(20.0, 0.0, -8.0),
        vec3(25.0, 0.0, 8.0),
        DECK,
    );
    ramp(
        s,
        vec3(22.5, U, -8.0),
        Vec3::Z,
        (16.0, 4.0),
        (5.0, 0.35),
        DECK,
    );
    ramp(
        s,
        vec3(29.5, M, 8.0),
        Vec3::NEG_Z,
        (16.0, 4.0),
        (5.0, 0.35),
        DECK,
    );
    // Upstands round the ramp wells, open at the end where the ramp starts.
    for (x, y, end) in [(20.0, U, 8.0), (27.0, M, -8.2)] {
        s.solid(vec3(x - 0.2, y, -8.2), vec3(x, y + 1.0, 8.2), CONCRETE);
        s.solid(
            vec3(x + 5.0, y, -8.2),
            vec3(x + 5.2, y + 1.0, 8.2),
            CONCRETE,
        );
        s.solid(
            vec3(x - 0.2, y, end),
            vec3(x + 5.2, y + 1.0, end + 0.2),
            CONCRETE,
        );
    }
    let columns = [
        (16.0, -24.0),
        (16.0, -12.0),
        (16.0, 0.0),
        (16.0, 12.0),
        (16.0, 24.0),
        (36.0, -24.0),
        (36.0, -12.0),
        (36.0, 0.0),
        (36.0, 12.0),
        (36.0, 24.0),
        (26.0, -9.0),
        (26.0, 0.0),
        (26.0, 9.0),
    ];
    for (x, z) in columns {
        s.solid(
            vec3(x - 0.25, S, z - 0.25),
            vec3(x + 0.25, 4.0, z + 0.25),
            CONCRETE,
        );
        for y in [S, M, U] {
            s.trim(
                vec3(x - 0.26, y, z - 0.26),
                vec3(x + 0.26, y + 1.0, z + 0.26),
                HAZARD,
            );
        }
    }
    let cars = [
        (14.8, U, -22.0, WEST, 0xa8322a),
        (14.8, U, -16.0, WEST, 0x39506b),
        (37.2, U, -18.0, EAST, 0xd9d2bf),
        (37.2, U, 18.0, EAST, 0x2f8f8c),
        (14.8, M, 14.0, WEST, 0x4a4f55),
        (14.8, M, 20.0, WEST, 0xd8b83a),
        (37.2, M, -6.0, EAST, 0xa8322a),
        (37.2, S, 6.0, EAST, 0x39506b),
        (14.8, S, -16.0, WEST, 0xd9d2bf),
        (37.2, S, -18.0, EAST, 0x6b7f4e),
    ];
    for (x, y, z, yaw, color) in cars {
        s.fixed(spot(x, y, z, yaw), car(Skin(Mat::Metal, color)));
    }
    for (y, ceiling, group) in [(S, -4.31, 13), (M, -0.31, 0), (U, 3.99, 0)] {
        for i in 0..8 {
            let z = -25.0 + i as f32 * 3.0;
            s.trim(
                vec3(12.4, y, z - 0.05),
                vec3(17.0, y + 0.008, z + 0.05),
                WHITE,
            );
            s.trim(
                vec3(35.0, y, z - 0.05),
                vec3(39.6, y + 0.008, z + 0.05),
                WHITE,
            );
        }
        for (x, z) in [(18.0, -18.0), (34.0, 0.0), (18.0, 18.0)] {
            s.lamp(vec3(x, ceiling, z), COOL, 1.3, group);
        }
    }
    // Pay station by the mall passage, a barrier at the head of the ramp.
    s.solid(vec3(12.4, U, 3.6), vec3(12.9, 1.7, 4.4), SIGNAL);
    s.trim(vec3(12.9, 0.9, 3.75), vec3(12.91, 1.4, 4.25), lit(COOL));
    s.solid(vec3(19.6, U, -8.8), vec3(19.9, 1.1, -8.5), IRON);
    s.swing(
        "Parking barrier",
        spot(19.9, 0.95, -8.65, NORTH),
        -1.5,
        vec3(5.2, 0.12, 0.08),
        HAZARD,
    );
    for (x, y, z) in [
        (22.0, U, -12.0),
        (23.0, U, -12.0),
        (30.0, M, 11.5),
        (29.0, S, -11.0),
    ] {
        s.item(
            "Cone",
            vec3(x, y, z),
            vec3(0.25, 0.45, 0.25),
            Skin(Mat::Plastic, 0xf06a2c),
        );
    }
    for (x, y, z) in [(13.6, U, -4.6), (14.3, U, -4.9), (13.6, M, -4.6)] {
        let cart = vec![
            part(vec3(-0.25, 0.3, -0.45), vec3(0.25, 0.36, 0.45), STEEL),
            part(vec3(-0.25, 0.36, -0.45), vec3(-0.22, 0.8, 0.45), STEEL),
            part(vec3(0.22, 0.36, -0.45), vec3(0.25, 0.8, 0.45), STEEL),
            part(vec3(-0.25, 0.36, -0.45), vec3(0.25, 0.8, -0.42), STEEL),
            part(vec3(-0.25, 0.0, -0.4), vec3(0.25, 0.3, -0.34), IRON),
            part(vec3(-0.25, 0.0, 0.34), vec3(0.25, 0.3, 0.4), IRON),
            ghost(vec3(-0.27, 0.92, 0.45), vec3(0.27, 0.96, 0.5), SIGNAL),
        ];
        s.loose("Shopping trolley", spot(x, y, z, EAST), 12.0, cart);
    }
    for (x, z) in [(38.6, 27.5), (38.6, 28.3)] {
        s.item(
            "Drum",
            vec3(x, S, z),
            vec3(0.5, 0.8, 0.5),
            Skin(Mat::Metal, 0x2f5d8a),
        );
    }
    s.item(
        "Tyre",
        vec3(38.4, M, 28.0),
        vec3(0.6, 0.2, 0.6),
        Skin(Mat::Rubber, 0x1c1d1f),
    );
    s.item(
        "Tyre",
        vec3(38.4, M + 0.2, 28.0),
        vec3(0.6, 0.2, 0.6),
        Skin(Mat::Rubber, 0x1c1d1f),
    );
}

pub(super) fn build() -> Room {
    let mut s = site(5_000_000);
    shell(&mut s);
    mall(&mut s);
    strip(&mut s);
    station(&mut s);
    dock(&mut s);
    parking(&mut s);
    shops::upper(&mut s);
    shops::lower(&mut s);
    shops::concourse(&mut s);
    // The first four stand in the west hall, ahead of the spawn.
    let bots = [
        vec3(-32.0, U, 0.0),
        vec3(-30.5, U, -5.0),
        vec3(-30.5, U, 5.0),
        vec3(-29.5, U, 9.5),
        vec3(-16.0, U, -9.0),
        vec3(-16.0, U, 9.0),
        vec3(2.0, U, 0.0),
        vec3(-16.0, M, 2.7),
        vec3(-34.0, M, 0.0),
        vec3(2.0, M, -8.0),
        vec3(-8.0, S, 21.0),
        vec3(-30.0, S, 24.5),
        vec3(30.0, U, -20.0),
        vec3(20.0, M, 20.0),
        vec3(-12.0, -5.0, -26.0),
    ];
    let places = [
        ("West hall", vec3(-37.0, U, 0.0)),
        ("Canyon", vec3(-12.5, M, -2.5)),
        ("North gallery", vec3(-8.0, U, -9.0)),
        ("Arcade", vec3(-34.0, U, -15.0)),
        ("Food court", vec3(-34.0, M, 6.0)),
        ("Storage", vec3(-16.0, M, -13.0)),
        ("Loading dock", vec3(-10.0, M, -20.6)),
        ("Catwalk", vec3(-10.0, U, -20.5)),
        ("Mezzanine", vec3(-16.0, M, 20.7)),
        ("Platform", vec3(-30.0, S, 24.5)),
        ("Parking top", vec3(30.0, U, 20.0)),
        ("Parking bottom", vec3(30.0, S, 20.0)),
    ];
    posts(&mut s, vec3(-37.0, U, 0.0), EAST, &bots, &places);
    s.room
}
