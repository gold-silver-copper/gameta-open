//! The title as a city: METROPOLIS in the 5x7 dot-matrix font, each dot a
//! chrome tower that rises out of a mirror floor.

use crate::metropolis::osm::{CityVertex, Mesh};
use engine::font;

pub const TITLE: &str = "METROPOLIS";
/// Metres between dot centres.
pub const PITCH: f32 = 10.0;

fn hash(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x as f32 / u32::MAX as f32
}

/// Width of the title in metres (it is ASCII: a byte a character).
pub const WIDTH: f32 = (TITLE.len() * 6 - 1) as f32 * PITCH;

pub fn mesh() -> Mesh {
    let mut m = Mesh::default();
    let cols = TITLE.chars().count() * 6 - 1;
    let x0 = -WIDTH * 0.5;
    for (li, ch) in TITLE.chars().enumerate() {
        let bits = font::glyph(ch);
        for row in 0..7u32 {
            for c in 0..5u32 {
                if bits >> (row * 5 + c) & 1 == 0 {
                    continue;
                }
                let col = li as u32 * 6 + c;
                let x = x0 + col as f32 * PITCH;
                let z = (row as f32 - 3.0) * PITCH;
                let h = 9.0 + 14.0 * hash(col, row) + (6 - row) as f32 * 1.5;
                let seed = col as f32 / cols as f32 * 0.75 + hash(row, col + 99) * 0.25;
                tower(&mut m, x, z, PITCH * 0.4, h, seed);
            }
        }
    }
    m
}

fn tower(m: &mut Mesh, x: f32, z: f32, r: f32, h: f32, seed: f32) {
    let v = |p: [f32; 3], n: [f32; 3], u: f32| CityVertex {
        pos: [p[0], p[1], p[2], 5.0],
        normal: [n[0], n[1], n[2], seed],
        uv: [u, p[1], h, 3.5],
        extra: [-1.0, 0.0, 1.0, 0.0],
    };
    let corners = [
        (x - r, z + r),
        (x + r, z + r),
        (x + r, z - r),
        (x - r, z - r),
    ];
    for i in 0..4 {
        let (Some(&a), Some(&b)) = (corners.get(i), corners.get((i + 1) % 4)) else {
            continue;
        };
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dz * dz).sqrt();
        let n = [-dz / len, 0.0, dx / len];
        let base = m.verts.len() as u32;
        m.verts.extend_from_slice(&[
            v([a.0, 0.0, a.1], n, 0.0),
            v([b.0, 0.0, b.1], n, len),
            v([a.0, h, a.1], n, 0.0),
            v([b.0, h, b.1], n, len),
        ]);
        m.idx
            .extend_from_slice(&[base, base + 1, base + 3, base, base + 3, base + 2]);
    }
    let base = m.verts.len() as u32;
    for (cx, cz) in corners {
        m.verts.push(v([cx, h, cz], [0.0, 1.0, 0.0], cx));
    }
    m.idx
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}
