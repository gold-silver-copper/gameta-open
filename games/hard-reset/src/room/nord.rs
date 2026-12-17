//! RESORT and CONCRETE, the two maps built after BLOCK from the same
//! oriented boxes and props.
//!
//! RESORT is a Norwegian mountainside, open to the sky: a summit plateau at
//! 30 m, one long ski slope falling south to a village terrace at 8 m, a
//! short slope below that to the railway and a frozen lake at 0. CONCRETE is
//! the opposite, sealed under a roof slab: a two-level mall round a canyon
//! with surfable flanks, a loading dock north of it, a metro hall south and
//! three parking decks east. Metres, Y up, north is -Z, as in BLOCK.
use super::*;

mod depths;
mod lodges;
mod shops;
mod slopes;
#[cfg(test)]
mod tests;

pub fn resort() -> Room {
    slopes::build()
}

pub fn concrete() -> Room {
    depths::build()
}

const SNOW: Skin = Skin(Mat::Plaster, 0xf2f5f8);
const ROCK: Skin = Skin(Mat::Stone, 0x6d7278);
const TAR: Skin = Skin(Mat::Asphalt, 0x3f4144);
const DARK: Skin = Skin(Mat::Plastic, 0x0d0f12);

fn lit(color: u32) -> Skin {
    Skin(Mat::Light, color)
}

/// An empty site whose prop ids count up from `first`, so the ids of a map
/// stay the same from build to build and do not meet another map's.
fn site(first: u32) -> Site {
    Site {
        room: Room::default(),
        next: first,
    }
}

/// Repeatable scatter in 0..1.
fn scatter(i: u32) -> f32 {
    ((i.wrapping_mul(2_246_822_519) >> 9) & 0x3ff) as f32 / 1023.0
}

/// `Site::slope` sized by the ground it covers: `fall` is (run, drop),
/// `size` is (width along the upper edge, thickness).
fn ramp(s: &mut Site, top: Vec3, down: Vec3, fall: (f32, f32), size: (f32, f32), skin: Skin) {
    let (run, drop) = fall;
    s.slope(
        top,
        down,
        drop.atan2(run),
        vec3(size.0, size.1, run.hypot(drop)),
        skin,
    );
}

/// Square bar from `a` to `b`, drawn but never collided with: cables,
/// handrails, struts.
fn beam(s: &mut Site, a: Vec3, b: Vec3, t: f32, skin: Skin) {
    let z = (b - a).normalize_or_zero();
    let x = Vec3::Y.cross(z).normalize_or(Vec3::X);
    let rot = Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z)).normalize();
    let half = vec3(t * 0.5, t * 0.5, a.distance(b) * 0.5);
    s.room.blocks.push(Block {
        center: (a + b) * 0.5,
        half,
        rot,
        mat: skin.0,
        color: skin.1,
        solid: false,
    });
}

/// Surf face whose upper edge runs from `a` to `b`, level or not, and
/// which falls toward the horizontal `side` at `pitch` across the edge.
/// `size` is (length down the face, thickness).
fn chute(s: &mut Site, a: Vec3, b: Vec3, side: Vec3, pitch: f32, size: (f32, f32), skin: Skin) {
    let (len, thick) = size;
    let edge = Vec3::Y.cross(side);
    let x = ((b - a) * (b - a).dot(edge).signum()).normalize_or_zero();
    let (sin, cos) = pitch.sin_cos();
    let fall = side * cos - Vec3::Y * sin;
    let z = (fall - x * fall.dot(x)).normalize_or_zero();
    let y = z.cross(x);
    let rot = Quat::from_mat3(&Mat3::from_cols(x, y, z)).normalize();
    let center = (a + b) * 0.5 + z * (len * 0.5) - y * (thick * 0.5);
    let half = vec3(a.distance(b) * 0.5, thick * 0.5, len * 0.5);
    s.room.blocks.push(Block {
        center,
        half,
        rot,
        mat: skin.0,
        color: skin.1,
        solid: true,
    });
}

/// Stepped triangle of wall under a pitched roof: `mid` is the middle of
/// its base, `axis` runs along the base, `size` is (half width, rise).
fn gable(s: &mut Site, mid: Vec3, axis: Vec3, size: (f32, f32), steps: u32, skin: Skin) {
    let (half, rise) = size;
    let across = axis.cross(Vec3::Y) * 0.12;
    for i in 0..steps {
        let (lo, hi) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
        let w = half * (1.0 - hi);
        if w > 0.1 {
            s.solid(
                mid + Vec3::Y * (rise * lo) - axis * w - across,
                mid + Vec3::Y * (rise * hi) + axis * w + across,
                skin,
            );
        }
    }
}

/// Post with a lit head: street lamps and floodlights.
fn mast(s: &mut Site, foot: Vec3, h: f32, color: u32, reach: f32) {
    s.solid(
        foot - vec3(0.07, 0.6, 0.07),
        foot + vec3(0.07, h, 0.07),
        IRON,
    );
    s.trim(
        foot + vec3(-0.22, h, -0.22),
        foot + vec3(0.22, h + 0.14, 0.22),
        lit(color),
    );
    s.light(foot + Vec3::Y * (h - 0.25), color, reach, 1.3, 0);
}

/// Stool: a small top on one leg and a foot plate.
fn stool(h: f32, skin: Skin) -> Vec<Block> {
    vec![
        part(vec3(-0.17, h - 0.05, -0.17), vec3(0.17, h, 0.17), skin),
        part(vec3(-0.03, 0.02, -0.03), vec3(0.03, h - 0.05, 0.03), STEEL),
        part(vec3(-0.15, 0.0, -0.15), vec3(0.15, 0.02, 0.15), STEEL),
    ]
}

/// Plain bench: a plank on two slabs, 0.45 m high.
fn bench(w: f32, skin: Skin) -> Vec<Block> {
    let x = w * 0.5;
    vec![
        part(vec3(-x, 0.4, -0.2), vec3(x, 0.45, 0.2), skin),
        part(
            vec3(-x + 0.1, 0.0, -0.17),
            vec3(-x + 0.16, 0.4, 0.17),
            shade(skin, 0.7),
        ),
        part(
            vec3(x - 0.16, 0.0, -0.17),
            vec3(x - 0.1, 0.4, 0.17),
            shade(skin, 0.7),
        ),
    ]
}

/// Panel that rides in its own plane: a shutter rising, or a leaf sliding
/// sideways, by `travel`. `at` is the foot of its left edge, the panel
/// runs along local +X; `size` is (width, height).
fn panel(s: &mut Site, name: &str, at: Spot, size: (f32, f32), travel: Vec3, skin: Skin) {
    let (w, h) = size;
    let parts = vec![
        part(vec3(0.0, 0.0, -0.025), vec3(w, h, 0.025), skin),
        ghost(
            vec3(0.0, h * 0.42, -0.04),
            vec3(w, h * 0.42 + 0.08, 0.04),
            shade(skin, 0.6),
        ),
    ];
    s.prop(name, at, Kind::Slide(travel), 40.0, parts);
}

/// Where play starts, where robots stand and where the menu can send you.
fn posts(s: &mut Site, spawn: Vec3, yaw: f32, bots: &[Vec3], places: &[(&str, Vec3)]) {
    s.room.spawn = spawn;
    s.room.yaw = yaw;
    s.room.bots = bots.to_vec();
    s.room.places = places
        .iter()
        .map(|(name, p)| (name.to_string(), *p))
        .collect();
}
