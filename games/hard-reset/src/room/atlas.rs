//! Two districts in metres. North is -Z. Keep prop numbering local to a
//! building so adding a chair doesn't renumber the other buildings on disk.
use super::furnish::{bed, car, chair, crate_box, plant, shelf, sofa, table};
use super::*;

mod casting;
mod flight;
#[cfg(test)]
mod tests;

pub use casting::foundry;
pub use flight::terminal;

const GOLD: Skin = Skin(Mat::Metal, 0xffb83a);
const INK: Skin = Skin(Mat::Metal, 0x22344b);
const ROAD: Skin = Skin(Mat::Asphalt, 0x434956);
const ICE: Skin = Skin(Mat::Light, 0xc7f5ff);
const EMBER: Skin = Skin(Mat::Light, 0xff943d);
const TWIN: f32 = 2.0 * H;

fn across(z: f32, a: f32, b: f32, y: f32, h: f32) -> Run {
    Run {
        along_x: true,
        at: z,
        a,
        b,
        y,
        h,
        t: 0.18,
    }
}

fn along(x: f32, a: f32, b: f32, y: f32, h: f32) -> Run {
    Run {
        along_x: false,
        ..across(x, a, b, y, h)
    }
}

fn finish(mut s: Site, places: &[(&str, Vec3)]) -> Room {
    s.room.places = places.iter().map(|&(name, p)| (name.into(), p)).collect();
    s.room
}

/// Run and drop are horizontal and vertical distances, not slant lengths.
fn bank(s: &mut Site, top: Vec3, down: Vec3, width: f32, run: f32, drop: f32, skin: Skin) {
    s.slope(
        top,
        down,
        drop.atan2(run),
        vec3(width, 0.17, drop.hypot(run)),
        skin,
    );
}

/// A walk-on platform. Keep its underside just clear of the floor; an
/// embedded deck would be rejected by the mechanism sweep even on ascent.
fn hoist(s: &mut Site, name: &str, at: Spot, travel: f32, paint: Skin) {
    let mut parts = vec![
        part(vec3(-1.18, 0.01, -1.18), vec3(1.18, 0.16, 1.18), IRON),
        ghost(vec3(-1.19, 0.07, -1.19), vec3(1.19, 0.14, 1.19), paint),
    ];
    for x in [-1.06, 1.06] {
        parts.push(ghost(
            vec3(x - 0.07, 0.16, -1.17),
            vec3(x + 0.07, 0.17, 1.17),
            paint,
        ));
    }
    // The back stanchion doubles as a reachable control while riding.
    parts.push(part(vec3(-0.15, 0.16, 0.99), vec3(0.15, 1.31, 1.16), paint));
    parts.push(ghost(vec3(-0.08, 1.08, 0.97), vec3(0.08, 1.22, 0.99), ICE));
    s.prop(
        name,
        at,
        Kind::Lift(Vec3::Y * (travel - 0.16)),
        520.0,
        parts,
    );
}

/// A face-mounted sliding panel. Leave a pocket one panel wide to local +X.
fn slider(s: &mut Site, name: &str, at: Spot, w: f32, h: f32, skin: Skin, stripe: Skin) {
    let x = w * 0.5;
    let parts = vec![
        part(vec3(-x, 0.012, -0.035), vec3(x, h, 0.035), skin),
        ghost(vec3(-x, 1.03, -0.04), vec3(x, 1.17, 0.04), stripe),
        ghost(
            vec3(-x + 0.1, 0.82, -0.07),
            vec3(-x + 0.17, 1.38, 0.07),
            IRON,
        ),
        ghost(vec3(-x, 0.01, -0.04), vec3(x, 0.12, 0.04), STEEL),
    ];
    s.prop(
        name,
        at,
        Kind::Slide(at.turn() * Vec3::X * (w + 0.03)),
        40.0,
        parts,
    );
}

fn workstation(s: &mut Site, at: Spot, finish: Skin) {
    s.fixed(at, table(1.86, 0.84, 0.78, finish));
    s.fixed(
        at,
        vec![
            part(vec3(-0.04, 0.78, 0.18), vec3(0.04, 1.04, 0.24), IRON),
            part(vec3(-0.36, 0.94, 0.15), vec3(0.36, 1.36, 0.21), INK),
            ghost(vec3(-0.34, 0.96, 0.14), vec3(0.34, 1.34, 0.15), TEAL),
            ghost(vec3(-0.31, 1.24, 0.13), vec3(0.03, 1.26, 0.14), ICE),
        ],
    );
    s.item(
        "Keypad",
        at.at(vec3(0.0, 0.78, -0.17)),
        vec3(0.34, 0.034, 0.15),
        IRON,
    );
    s.fragile(
        "Coffee cup",
        at.at(vec3(0.62, 0.78, -0.1)),
        vec3(0.09, 0.12, 0.09),
        WHITE,
    );
    s.loose(
        "Desk chair",
        at.sub(vec3(0.0, 0.0, -0.94), PI + 0.22),
        6.0,
        chair(finish),
    );
}

fn perimeter(s: &mut Site, x: f32, z: f32, finish: Skin) {
    for sign in [-1.0, 1.0] {
        s.wall(across(sign * z, -x, x, 0.0, 2.6), finish, &[]);
        s.wall(along(sign * x, -z, z, 0.0, 2.6), finish, &[]);
        s.solid(
            vec3(-x, 2.6, sign * z - 0.13),
            vec3(x, 2.72, sign * z + 0.13),
            IRON,
        );
        s.solid(
            vec3(sign * x - 0.13, 2.6, -z),
            vec3(sign * x + 0.13, 2.72, z),
            IRON,
        );
    }
}
