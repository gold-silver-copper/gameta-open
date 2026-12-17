//! Building meshes in code from shapes/mesh's faces: boxes, prisms, plates and block letters,
//! appended to a `Mesh` in whatever frame the caller works in. The town's buildings and street
//! furniture are made of these.

use crate::sets::borrego::look::Mesh;
use ::mesh::{Corner, flat, lift};
use glam::{Mat3, Vec2, Vec3};

/// Appends a face of one colour, as a fan from its first corner.
pub fn add<const N: usize>(m: &mut Mesh, face: [Corner; N], colour: [u8; 4]) {
    let base = m.positions.len() as u32;
    for c in face {
        m.vertex(c.p, c.n, colour);
    }
    m.tris
        .extend((2..N as u32).map(|k| [base, base + k - 1, base + k]));
}

/// A flat face, corners counter-clockwise seen from outside.
pub fn face<const N: usize>(m: &mut Mesh, c: [Vec3; N], colour: [u8; 4]) {
    add(m, flat(c), colour);
}

/// Upright axes (the columns), x along `right` on the ground.
pub fn upright(right: Vec2) -> Mat3 {
    let x = Vec3::new(right.x, 0.0, right.y).normalize_or(Vec3::X);
    Mat3::from_cols(x, Vec3::Y, x.cross(Vec3::Y))
}

/// A box centred at `c` with half extents `h` along `a`'s columns, each face its own colour
/// from `face` (given the face's outward axis index 0..3 and sign).
pub fn cuboid_faces(m: &mut Mesh, c: Vec3, h: Vec3, a: Mat3, face: impl Fn(usize, f32) -> [u8; 4]) {
    for (k, q) in ::mesh::cuboid(c, h, a).into_iter().enumerate() {
        let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
        add(m, q, face(k / 2, sign));
    }
}

/// A box of one colour.
pub fn cuboid(m: &mut Mesh, c: Vec3, h: Vec3, a: Mat3, colour: [u8; 4]) {
    cuboid_faces(m, c, h, a, |_, _| colour);
}

/// An upright prism of `sides` flat sides round `c` from `y0` to `y1` above it, radius `r0` at
/// the bottom and `r1` at the top, capped at the top.
pub fn prism(
    m: &mut Mesh,
    c: Vec3,
    (y0, y1): (f32, f32),
    (r0, r1): (f32, f32),
    sides: usize,
    colour: [u8; 4],
) {
    let (base, axis) = (c + Vec3::Y * y0, Vec3::Y * (y1 - y0));
    for q in ::mesh::cylinder(base, axis, (r0, r1), sides) {
        face(m, q.map(|c| c.p), colour);
    }
    for t in ::mesh::disc(base + axis, Vec3::Y, r1, sides) {
        add(m, t, colour);
    }
}

/// A rod of square section `r` from `a` to `b`.
pub fn rod(m: &mut Mesh, a: Vec3, b: Vec3, r: f32, colour: [u8; 4]) {
    if a != b {
        for q in ::mesh::cylinder(a, b - a, (r, r), 4) {
            face(m, q.map(|c| c.p), colour);
        }
    }
}

/// A flat regular polygon of `sides` facing along `normal`, radius `r` round `c`, turned so a
/// flat edge lies at the bottom.
pub fn plate(m: &mut Mesh, c: Vec3, normal: Vec3, r: f32, sides: u32, colour: [u8; 4]) {
    let right = Vec3::Y.cross(normal).normalize_or(Vec3::X);
    let up = normal.cross(right);
    let half = std::f32::consts::PI / sides as f32;
    let at = |k: u32| {
        let a = k as f32 * 2.0 * half + half - std::f32::consts::FRAC_PI_2;
        c + (right * a.cos() + up * a.sin()) * r
    };
    for k in 0..sides {
        face(m, [c, at(k), at(k + 1)], colour);
    }
}

/// Block letters of `text` on a face: centred at `c`, reading along `right`, letters `size`
/// high, lifted off the face along `normal` so they never fight it for depth.
pub fn letters(
    m: &mut Mesh,
    text: &str,
    c: Vec3,
    right: Vec3,
    normal: Vec3,
    size: f32,
    colour: [u8; 4],
) {
    let up = normal.cross(right).normalize_or(Vec3::Y);
    let pixel = size / 7.0;
    let count = text.chars().count() as f32;
    let width = count * 6.0 - 1.0;
    for (i, ch) in text.chars().enumerate() {
        // Capitals only: block letters stand on the line, with nothing below it.
        for (row, col, len) in window::font::runs(ch.to_ascii_uppercase()) {
            let x = (i as f32 * 6.0 + col as f32 - width * 0.5) * pixel;
            let y = (3.5 - row as f32) * pixel;
            let o = c + right * x + up * y;
            let long = right * pixel * len as f32;
            let corners = [o - up * pixel, o + long - up * pixel, o + long, o];
            face(m, corners.map(|p| lift(p, normal)), colour);
        }
    }
}
