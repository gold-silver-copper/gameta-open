//! The war's things: tanks and trucks built from boxes and cylinders, set on the ground, and the
//! smoke, dust and fire they make, all worked out from the time alone so any frame can be drawn.

use crate::sets::borrego::look::{Carried, Mesh, Placed};
use crate::sets::borrego::mesh;
use crate::sets::borrego::render::FxVertex;
use crate::borrego_world::World;
use glam::{Mat3, Quat, Vec2, Vec3};
use std::sync::Arc;

pub const TAN: [u8; 4] = [196, 168, 118, 255];
const TAN_DARK: [u8; 4] = [150, 126, 86, 255];
const TRACK: [u8; 4] = [52, 46, 40, 255];
const RUBBER: [u8; 4] = [30, 28, 26, 255];
const CANVAS: [u8; 4] = [170, 150, 108, 255];
const GLASS: [u8; 4] = [40, 46, 50, 255];
const CHAR: [u8; 4] = [34, 30, 28, 255];
const RUST: [u8; 4] = [92, 58, 38, 255];
const ASH: [u8; 4] = [70, 62, 56, 255];

/// A small hash: the same dice for the same numbers.
pub fn dice(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// Appends `m` turned by `a` and moved to `at`.
fn put(out: &mut Mesh, m: &Mesh, a: Mat3, at: Vec3) {
    let base = out.positions.len() as u32;
    for ((p, n), c) in m.positions.iter().zip(&m.normals).zip(&m.colours) {
        out.positions.push(a * *p + at);
        out.normals.push(a * *n);
        out.colours.push(*c);
    }
    out.tris.extend(m.tris.iter().map(|t| t.map(|i| i + base)));
}

fn cube(m: &mut Mesh, c: Vec3, h: Vec3, colour: [u8; 4]) {
    mesh::cuboid(m, c, h, Mat3::IDENTITY, colour);
}

/// A cylinder along local x (an axle's way), radius `r`, `half` either side of `c`.
fn drum(m: &mut Mesh, c: Vec3, r: f32, half: f32, sides: usize, tread: [u8; 4], hub: [u8; 4]) {
    put(m, &Mesh::wheel(r, half, sides, tread, hub), Mat3::IDENTITY, c);
}

/// A round barrel from `a` to `b`.
fn barrel(m: &mut Mesh, a: Vec3, b: Vec3, r: f32, colour: [u8; 4]) {
    for q in ::mesh::cylinder(a, b - a, (r, r), 10) {
        mesh::face(m, q.map(|c| c.p), colour);
    }
}

/// A cruiser tank, local -z forward, x right, its belly 0.45 m over the ground at y = 0.
pub fn tank(paint: [u8; 4], shade: [u8; 4], burnt: bool) -> Mesh {
    let (paint, shade, track) = if burnt { (CHAR, RUST, CHAR) } else { (paint, shade, TRACK) };
    let mut m = Mesh::default();
    // Tracks: a long run each side with the wheels inside its guards.
    for s in [-1.0f32, 1.0] {
        let x = s * 1.32;
        cube(&mut m, Vec3::new(x, 0.55, 0.0), Vec3::new(0.3, 0.5, 3.05), track);
        // Sloped ends of the track runs.
        mesh::face(
            &mut m,
            [
                Vec3::new(x + 0.3 * s, 0.1, -3.05),
                Vec3::new(x + 0.3 * s, 1.05, -3.05),
                Vec3::new(x + 0.3 * s, 0.75, -3.45),
            ],
            track,
        );
        for k in 0..6 {
            let z = -2.35 + k as f32 * 0.94;
            drum(&mut m, Vec3::new(x + s * 0.31, 0.42, z), 0.36, 0.06, 12, shade, RUBBER);
        }
        // Track guards over them.
        cube(&mut m, Vec3::new(x, 1.12, 0.0), Vec3::new(0.36, 0.05, 3.25), paint);
        // Stowage boxes.
        cube(&mut m, Vec3::new(x, 1.33, 1.2), Vec3::new(0.3, 0.17, 0.6), shade);
    }
    // Hull, a sloped glacis at the front.
    cube(&mut m, Vec3::new(0.0, 1.05, 0.2), Vec3::new(1.05, 0.55, 2.75), paint);
    mesh::face(
        &mut m,
        [
            Vec3::new(-1.05, 1.6, -2.55),
            Vec3::new(1.05, 1.6, -2.55),
            Vec3::new(1.05, 0.55, -3.3),
            Vec3::new(-1.05, 0.55, -3.3),
        ],
        paint,
    );
    // Engine deck louvres.
    for k in 0..4 {
        cube(&mut m, Vec3::new(0.0, 1.62, 1.4 + k as f32 * 0.3), Vec3::new(0.8, 0.03, 0.08), shade);
    }
    // Turret, mantlet, gun, cupola.
    let turret = Vec3::new(0.0, 1.6, -0.35);
    mesh::prism(&mut m, turret, (0.0, 0.75), (1.05, 0.85), 8, paint);
    cube(&mut m, turret + Vec3::new(0.0, 0.38, -1.0), Vec3::new(0.45, 0.28, 0.2), shade);
    barrel(&mut m, turret + Vec3::new(0.0, 0.4, -1.1), turret + Vec3::new(0.0, 0.45, -4.0), 0.07, shade);
    barrel(&mut m, turret + Vec3::new(0.0, 0.45, -3.9), turret + Vec3::new(0.0, 0.46, -4.15), 0.1, shade);
    mesh::prism(&mut m, turret + Vec3::new(0.35, 0.75, 0.2), (0.0, 0.3), (0.32, 0.3), 8, shade);
    // Bustle and an aerial.
    cube(&mut m, turret + Vec3::new(0.0, 0.35, 1.05), Vec3::new(0.7, 0.28, 0.35), paint);
    if !burnt {
        mesh::rod(&mut m, turret + Vec3::new(-0.5, 0.75, 0.9), turret + Vec3::new(-0.5, 3.0, 1.1), 0.012, RUBBER);
    }
    m
}

/// A three-ton lorry under a canvas tilt, local -z forward, wheels apart (see `truck_wheels`).
pub fn truck(burnt: bool) -> Mesh {
    let (paint, shade, canvas) = if burnt { (CHAR, RUST, ASH) } else { (TAN, TAN_DARK, CANVAS) };
    let mut m = Mesh::default();
    // Chassis rails.
    for s in [-1.0f32, 1.0] {
        cube(&mut m, Vec3::new(s * 0.5, 0.75, 0.2), Vec3::new(0.08, 0.12, 3.0), RUBBER);
        // Mudguards.
        cube(&mut m, Vec3::new(s * 0.95, 1.15, -2.0), Vec3::new(0.28, 0.04, 0.55), paint);
    }
    // Bonnet, grille, cab.
    cube(&mut m, Vec3::new(0.0, 1.2, -2.3), Vec3::new(0.7, 0.4, 0.75), paint);
    cube(&mut m, Vec3::new(0.0, 1.15, -3.06), Vec3::new(0.62, 0.35, 0.02), shade);
    cube(&mut m, Vec3::new(0.0, 1.55, -0.95), Vec3::new(1.05, 0.75, 0.6), paint);
    if !burnt {
        cube(&mut m, Vec3::new(0.0, 1.85, -1.56), Vec3::new(0.85, 0.25, 0.02), GLASS);
    }
    // The bed and its tilt.
    cube(&mut m, Vec3::new(0.0, 1.12, 1.4), Vec3::new(1.15, 0.25, 1.8), shade);
    if burnt {
        // Bare hoops where the canvas burnt away.
        for k in 0..4 {
            let z = -0.3 + k as f32 * 1.15;
            for s in [-1.0f32, 1.0] {
                mesh::rod(&mut m, Vec3::new(s * 1.1, 1.35, z), Vec3::new(s * 1.1, 2.4, z), 0.03, RUST);
            }
            mesh::rod(&mut m, Vec3::new(-1.1, 2.4, z), Vec3::new(1.1, 2.4, z), 0.03, RUST);
        }
    } else {
        cube(&mut m, Vec3::new(0.0, 2.0, 1.4), Vec3::new(1.12, 0.65, 1.75), canvas);
        cube(&mut m, Vec3::new(0.0, 2.7, 1.4), Vec3::new(0.95, 0.12, 1.72), canvas);
        // Jerrycans on the running board.
        for k in 0..3 {
            cube(&mut m, Vec3::new(-1.15, 1.0, 0.3 + k as f32 * 0.4), Vec3::new(0.08, 0.22, 0.16), TAN_DARK);
        }
    }
    m
}

/// Where a truck's wheels turn, in its frame.
pub const TRUCK_WHEELS: [Vec3; 6] = [
    Vec3::new(-0.95, 0.5, -2.0),
    Vec3::new(0.95, 0.5, -2.0),
    Vec3::new(-0.95, 0.5, 1.0),
    Vec3::new(0.95, 0.5, 1.0),
    Vec3::new(-0.95, 0.5, 2.1),
    Vec3::new(0.95, 0.5, 2.1),
];

pub fn wheel(burnt: bool) -> Mesh {
    let tyre = if burnt { RUST } else { RUBBER };
    Mesh::wheel(0.5, 0.17, 16, tyre, if burnt { CHAR } else { TAN_DARK })
}


/// The turn of something `long` by `wide` standing at `p` facing `dir` (along the ground),
/// tilted to the ground under it, and the height it stands at.
pub fn on_ground(world: &World, p: Vec2, dir: Vec2, long: f32, wide: f32) -> (Quat, f32) {
    let d = dir.normalize_or(Vec2::NEG_Y);
    let r = Vec2::new(-d.y, d.x);
    let h = |q: Vec2| world.height(q.x, q.y);
    let (hf, hb) = (h(p + d * long), h(p - d * long));
    let (hr, hl) = (h(p + r * wide), h(p - r * wide));
    let fwd = Vec3::new(d.x * 2.0 * long, hf - hb, d.y * 2.0 * long).normalize_or(Vec3::NEG_Z);
    let side = Vec3::new(r.x * 2.0 * wide, hr - hl, r.y * 2.0 * wide).normalize_or(Vec3::X);
    let up = side.cross(fwd).normalize_or(Vec3::Y);
    let right = fwd.cross(up).normalize_or(Vec3::X);
    let turn = Quat::from_mat3(&Mat3::from_cols(right, up, -fwd));
    (turn, (hf + hb + hr + hl + 2.0 * h(p)) / 6.0)
}

/// One vehicle's meshes on the GPU: its body and its turning wheels, each its own (the renderer
/// keeps one placing per mesh).
pub struct Vehicle {
    body: Arc<Carried>,
    wheels: Vec<Arc<Carried>>,
}

impl Vehicle {
    pub fn tank(burnt: bool) -> Vehicle {
        Vehicle { body: Carried::new(tank(TAN, TAN_DARK, burnt)), wheels: Vec::new() }
    }

    pub fn truck(burnt: bool) -> Vehicle {
        Vehicle {
            body: Carried::new(truck(burnt)),
            wheels: TRUCK_WHEELS.iter().map(|_| Carried::new(wheel(burnt))).collect(),
        }
    }

    /// Placed turned by `turn` at `at`, its wheels rolled `roll` radians.
    pub fn place(&self, out: &mut Vec<Placed>, turn: Quat, at: Vec3, roll: f32) {
        out.push(Placed { mesh: Arc::clone(&self.body), turn, at });
        let spin = Quat::from_rotation_x(-roll);
        for (w, mesh) in TRUCK_WHEELS.iter().zip(&self.wheels) {
            out.push(Placed { mesh: Arc::clone(mesh), turn: turn * spin, at: at + turn * *w });
        }
    }
}

/// A soft round sprite of the blended effects, drawn later farthest first.
#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub at: Vec3,
    pub size: f32,
    /// sRGB colour, opacity in alpha.
    pub colour: [u8; 4],
    pub glow: bool,
}

/// The puffs as quads facing `eye`, farthest first.
pub fn draw_puffs(puffs: &mut [Puff], eye: Vec3, out: &mut Vec<FxVertex>) {
    puffs.sort_by(|a, b| b.at.distance_squared(eye).total_cmp(&a.at.distance_squared(eye)));
    for p in puffs.iter() {
        if p.colour[3] == 0 {
            continue;
        }
        let to_eye = (eye - p.at).normalize_or(Vec3::Z);
        let right = Vec3::Y.cross(to_eye).normalize_or(Vec3::X) * p.size;
        let up = to_eye.cross(right).normalize_or(Vec3::Y) * p.size;
        let c = [p.at - right - up, p.at + right - up, p.at + right + up, p.at - right + up];
        let uv = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        let kind = if p.glow { 2 } else { FxVertex::PUFF };
        for i in [0usize, 1, 2, 0, 2, 3] {
            if let (Some(&q), Some(&t)) = (c.get(i), uv.get(i)) {
                out.push(FxVertex::new(q, t, to_eye, kind, p.colour));
            }
        }
    }
}

fn alpha(colour: [u8; 3], a: f32) -> [u8; 4] {
    [colour[0], colour[1], colour[2], (a.clamp(0.0, 1.0) * 255.0) as u8]
}

/// A column of smoke from `base`, puffs let go every `every` seconds since long before the
/// shot, rising at `rise`, carried by `wind`, swelling from `size`. `heat` sets the fire under
/// it (0 for none).
pub struct Plume {
    pub base: Vec3,
    pub spread: f32,
    pub every: f32,
    pub life: f32,
    pub rise: f32,
    pub size: f32,
    pub grow: f32,
    pub colour: [u8; 3],
    pub thick: f32,
    pub heat: f32,
    pub seed: u32,
}

impl Plume {
    pub fn puffs(&self, t: f32, wind: Vec3, out: &mut Vec<Puff>) {
        self.window(t, f32::MIN, f32::MAX, wind, out);
    }

    /// Only the puffs let go between `from` and `to` (s).
    pub fn window(&self, t: f32, from: f32, to: f32, wind: Vec3, out: &mut Vec<Puff>) {
        let n = (self.life / self.every) as i32;
        let now = (t / self.every).floor() as i32;
        for k in 0..=n {
            let i = now - k;
            let born = i as f32 * self.every;
            let age = t - born;
            if age < 0.0 || age > self.life || born < from || born > to {
                continue;
            }
            let u = i as u32;
            let jitter = Vec3::new(dice(u, self.seed) - 0.5, 0.0, dice(u, self.seed + 1) - 0.5) * self.spread;
            let swirl = Vec3::new(
                (age * 0.4 + dice(u, self.seed + 2) * 6.0).sin(),
                0.0,
                (age * 0.33 + dice(u, self.seed + 3) * 6.0).cos(),
            ) * age.sqrt()
                * self.grow
                * 0.6;
            // Rises fast, then slows and leans over with the wind as it cools.
            let lift = self.rise * age / (1.0 + age * 0.04);
            let at = self.base + jitter + Vec3::Y * lift + wind * age * (0.3 + age * 0.03) + swirl;
            let left = 1.0 - age / self.life;
            let fade_in = (age / 1.5).min(1.0);
            let shade = 0.85 + 0.3 * dice(u, self.seed + 4);
            let c = self.colour.map(|v| (v as f32 * shade).min(255.0) as u8);
            out.push(Puff {
                at,
                size: self.size + self.grow * age.powf(0.8),
                colour: alpha(c, self.thick * left.powf(1.3) * fade_in),
                glow: false,
            });
            // Fire under the first seconds of smoke.
            if self.heat > 0.0 && age < 1.6 {
                let flick = 0.6 + 0.4 * (t * 17.0 + u as f32).sin();
                let hot = 1.0 - age / 1.6;
                out.push(Puff {
                    at: self.base + jitter * 0.6 + Vec3::Y * (age * 2.5),
                    size: self.size * (0.7 + 0.5 * hot),
                    colour: alpha([255, 120 + (60.0 * hot) as u8, 30], self.heat * hot * flick),
                    glow: true,
                });
            }
        }
    }
}

/// The Afrika Korps' sand-yellow, plain, and its shade.
pub const SAND: [u8; 4] = [200, 168, 106, 255];
const SAND_DARK: [u8; 4] = [146, 120, 76, 255];
const CLOTH: [u8; 4] = [128, 112, 80, 255];
const SKIN: [u8; 4] = [150, 112, 86, 255];

/// A plate `h` (half sizes) at `c`, tipped `pitch` radians about local x.
fn slab(m: &mut Mesh, c: Vec3, h: Vec3, pitch: f32, colour: [u8; 4]) {
    mesh::cuboid(m, c, h, Mat3::from_rotation_x(pitch), colour);
}

/// An armoured half-track: steered wheels at the front, tracks behind, an open troop
/// compartment with an armoured shield at its front. Local -z forward, the ground at y = 0.
pub fn halftrack(burnt: bool) -> Mesh {
    let (paint, shade, track) = if burnt { (CHAR, RUST, CHAR) } else { (SAND, SAND_DARK, TRACK) };
    let mut m = Mesh::default();
    for s in [-1.0f32, 1.0] {
        let x = s * 0.92;
        // The track run and its road wheels.
        cube(&mut m, Vec3::new(x, 0.5, 1.0), Vec3::new(0.2, 0.42, 1.75), track);
        for k in 0..5 {
            drum(&mut m, Vec3::new(x + s * 0.21, 0.42, -0.35 + k as f32 * 0.68), 0.33, 0.05, 12, shade, RUBBER);
        }
        // The steered front wheel under its guard.
        drum(&mut m, Vec3::new(s * 0.85, 0.45, -2.45), 0.45, 0.12, 16, RUBBER, shade);
        cube(&mut m, Vec3::new(s * 0.85, 0.98, -2.45), Vec3::new(0.2, 0.04, 0.5), paint);
        // Stowage lockers along the sides.
        cube(&mut m, Vec3::new(s * 1.08, 1.05, 1.0), Vec3::new(0.08, 0.12, 1.5), shade);
    }
    // Lower hull and the long armoured bonnet, its plates angled.
    cube(&mut m, Vec3::new(0.0, 0.95, 0.9), Vec3::new(0.95, 0.4, 1.9), paint);
    slab(&mut m, Vec3::new(0.0, 1.05, -1.75), Vec3::new(0.6, 0.06, 0.95), 0.12, paint);
    cube(&mut m, Vec3::new(0.0, 0.85, -1.75), Vec3::new(0.55, 0.22, 0.95), paint);
    slab(&mut m, Vec3::new(0.0, 0.85, -2.75), Vec3::new(0.5, 0.22, 0.06), -0.5, shade);
    // The compartment's walls, leaning in, open at the top.
    for s in [-1.0f32, 1.0] {
        mesh::cuboid(
            &mut m,
            Vec3::new(s * 0.9, 1.65, 0.95),
            Vec3::new(0.04, 0.32, 1.85),
            Mat3::from_rotation_z(-s * 0.18),
            paint,
        );
    }
    slab(&mut m, Vec3::new(0.0, 1.65, 2.78), Vec3::new(0.85, 0.32, 0.04), -0.15, paint);
    slab(&mut m, Vec3::new(0.0, 1.55, -0.9), Vec3::new(0.75, 0.25, 0.04), 0.35, paint);
    // The machine-gun shield and its gun.
    cube(&mut m, Vec3::new(0.0, 2.05, -0.75), Vec3::new(0.3, 0.17, 0.02), shade);
    if !burnt {
        barrel(&mut m, Vec3::new(0.0, 2.1, -0.7), Vec3::new(0.0, 2.15, -1.55), 0.025, RUBBER);
        // A man's head and shoulders over the wall, and a rolled tarpaulin on the back.
        cube(&mut m, Vec3::new(0.35, 1.95, 0.6), Vec3::new(0.2, 0.12, 0.13), CLOTH);
        cube(&mut m, Vec3::new(0.35, 2.17, 0.6), Vec3::new(0.1, 0.11, 0.1), SKIN);
        cube(&mut m, Vec3::new(0.35, 2.3, 0.58), Vec3::new(0.12, 0.03, 0.14), CLOTH);
        barrel(&mut m, Vec3::new(-0.8, 2.0, 2.6), Vec3::new(0.8, 2.0, 2.6), 0.14, CANVAS);
        for k in 0..3 {
            cube(&mut m, Vec3::new(1.03, 1.5, 0.2 + k as f32 * 0.45), Vec3::new(0.08, 0.22, 0.17), SAND_DARK);
        }
    }
    m
}

/// A man in shirt and trousers, local -z the way he faces, his feet at y = 0: standing, or
/// sitting on the ground with his knees up (`sitting`).
pub fn man(sitting: bool, k: u32) -> Mesh {
    let mut m = Mesh::default();
    let cloth = if k.is_multiple_of(2) { CLOTH } else { [112, 100, 74, 255] };
    let (hip, lean) = if sitting { (0.2, 0.15) } else { (0.92, 0.0) };
    if sitting {
        for s in [-1.0f32, 1.0] {
            mesh::rod(&mut m, Vec3::new(s * 0.12, hip, 0.0), Vec3::new(s * 0.14, 0.5, -0.4), 0.075, cloth);
            mesh::rod(&mut m, Vec3::new(s * 0.14, 0.5, -0.4), Vec3::new(s * 0.14, 0.05, -0.55), 0.06, cloth);
        }
    } else {
        for s in [-1.0f32, 1.0] {
            mesh::rod(&mut m, Vec3::new(s * 0.11, hip, 0.0), Vec3::new(s * 0.13, 0.04, 0.02 * s), 0.07, cloth);
        }
    }
    let neck = Vec3::new(0.0, hip + 0.6, -lean);
    mesh::rod(&mut m, Vec3::new(0.0, hip, 0.0), neck, 0.17, cloth);
    // Arms hanging, or on the knees.
    for s in [-1.0f32, 1.0] {
        let hand = if sitting { Vec3::new(s * 0.16, 0.52, -0.38) } else { Vec3::new(s * 0.24, hip - 0.05, 0.03) };
        mesh::rod(&mut m, neck + Vec3::new(s * 0.2, -0.05, 0.0), hand, 0.045, cloth);
    }
    cube(&mut m, neck + Vec3::Y * 0.14, Vec3::new(0.1, 0.12, 0.11), SKIN);
    // A field cap with its peak.
    cube(&mut m, neck + Vec3::Y * 0.28, Vec3::new(0.11, 0.05, 0.12), cloth);
    cube(&mut m, neck + Vec3::new(0.0, 0.25, -0.16), Vec3::new(0.1, 0.012, 0.06), cloth);
    m
}

impl Vehicle {
    /// A tank in the sand-yellow, burnt out or not.
    pub fn panzer(burnt: bool) -> Vehicle {
        Vehicle { body: Carried::new(tank(SAND, SAND_DARK, burnt)), wheels: Vec::new() }
    }

    pub fn halftrack(burnt: bool) -> Vehicle {
        Vehicle { body: Carried::new(halftrack(burnt)), wheels: Vec::new() }
    }

    /// Anything else standing still: a man, a crate.
    pub fn still(mesh: Mesh) -> Vehicle {
        Vehicle { body: Carried::new(mesh), wheels: Vec::new() }
    }
}
