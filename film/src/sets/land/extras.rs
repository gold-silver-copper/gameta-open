//! More props for the later shots (scenes.rs): a battleship, a U-boat, a
//! parachute and its man, a long-range rocket on its flame, a steel arch
//! bridge whole and broken, a bunker's concrete round the eye, an
//! aurora's curtain, a tank's dimmed lamps. Each is a [`Kind::Extra`]
//! numbered by its place in [`all`]. Plain paint only: no markings.

use crate::sets::land::props::{Mesh, lin};
use glam::{Mat3, Vec3};
use std::f32::consts::TAU;

pub const BATTLESHIP: u8 = 0;
pub const UBOAT: u8 = 1;
pub const CHUTE: u8 = 2;
pub const ROCKET: u8 = 3;
pub const BRIDGE: u8 = 4;
pub const BROKEN: u8 = 5;
pub const BUNKER: u8 = 6;
pub const AURORA: u8 = 7;
pub const LAMPS: u8 = 8;
pub const DAM: u8 = 9;

/// The meshes, in the order of their numbers.
pub fn all() -> Vec<Mesh> {
    vec![battleship(), uboat(), chute(), rocket(), bridge(false), bridge(true), bunker(), aurora(), lamps(), dam()]
}

/// A hull along z from `aft` to `bow`, `beam` wide, `freeboard` over the water, `draft` under.
fn hull(m: &mut Mesh, aft: f32, bow: f32, beam: f32, freeboard: f32, draft: f32, col: Vec3, deck: Vec3) {
    let n = 16;
    let half = |f: f32| {
        let b = if f > 0.62 { 1.0 - ((f - 0.62) / 0.38).powf(1.7) } else if f < 0.1 { 0.7 + 0.3 * (f / 0.1) } else { 1.0 };
        beam * 0.5 * b.max(0.0)
    };
    let sheer = |f: f32| freeboard + 2.0 * ((f - 0.6).max(0.0) / 0.4).powi(2);
    let pt = |f: f32, s: f32, top: bool| Vec3::new(s * half(f), if top { sheer(f) } else { -draft }, aft + (bow - aft) * f);
    for k in 0..n {
        let (f0, f1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
        for s in [-1.0f32, 1.0] {
            m.face(&[pt(f0, s, false), pt(f1, s, false), pt(f1, s, true), pt(f0, s, true)], col);
        }
        m.face(&[pt(f0, -1.0, true), pt(f0, 1.0, true), pt(f1, 1.0, true), pt(f1, -1.0, true)], deck);
    }
    m.face(&[pt(0.0, 1.0, false), pt(0.0, -1.0, false), pt(0.0, -1.0, true), pt(0.0, 1.0, true)], col);
}

/// A battleship, 250 m: a broad grey hull, four twin turrets, a tall
/// tower bridge, one great funnel; dim lights on her decks at anchor.
pub fn battleship() -> Mesh {
    let (grey, dark, deck) = (lin(0x5c6266), lin(0x34393c), lin(0x4a4a44));
    let mut m = Mesh::default();
    hull(&mut m, -125.0, 125.0, 36.0, 9.0, 9.0, grey, deck);
    // the superstructure: a stepped block, the tower, the funnel
    m.cube(Vec3::new(0.0, 13.0, 10.0), Vec3::new(10.0, 4.0, 34.0), grey);
    m.cube(Vec3::new(0.0, 20.0, 22.0), Vec3::new(7.0, 3.0, 12.0), grey);
    m.tube(Vec3::new(0.0, 22.0, 26.0), Vec3::new(0.0, 44.0, 26.0), 4.0, 3.0, 8, grey);
    m.cube(Vec3::new(0.0, 46.0, 26.0), Vec3::new(5.0, 2.0, 3.5), grey);
    m.tube(Vec3::new(0.0, 48.0, 26.0), Vec3::new(0.0, 62.0, 25.0), 0.4, 0.2, 5, dark);
    m.tube(Vec3::new(0.0, 16.0, -6.0), Vec3::new(0.0, 33.0, -8.0), 5.5, 5.0, 10, grey);
    m.tube(Vec3::new(0.0, 32.0, -7.9), Vec3::new(0.0, 33.0, -8.0), 5.0, 5.0, 10, lin(0x1c1c1e));
    m.cube(Vec3::new(0.0, 17.0, -30.0), Vec3::new(6.0, 3.0, 8.0), grey);
    m.tube(Vec3::new(0.0, 20.0, -32.0), Vec3::new(0.0, 40.0, -33.0), 0.5, 0.25, 5, dark);
    for (z, y, dir) in [(80.0f32, 12.0f32, 1.0f32), (58.0, 16.5, 1.0), (-62.0, 16.5, -1.0), (-84.0, 12.0, -1.0)] {
        m.cube(Vec3::new(0.0, y, z), Vec3::new(7.0, 2.6, 8.0), grey);
        for s in [-1.0f32, 1.0] {
            m.tube(Vec3::new(s * 2.2, y + 0.6, z + dir * 7.0), Vec3::new(s * 2.2, y + 1.6, z + dir * 26.0), 0.6, 0.5, 6, dark);
        }
    }
    for s in [-1.0f32, 1.0] {
        for k in 0..5 {
            m.cube(Vec3::new(s * 13.0, 12.0, -20.0 + k as f32 * 12.0), Vec3::new(1.6, 1.4, 2.4), grey);
        }
    }
    // a few lights showing at anchor
    let at = m.v.len();
    for (x, y, z) in [(10.1f32, 13.0f32, 0.0f32), (-10.1, 13.0, 14.0), (7.1, 20.0, 18.0), (0.0, 46.5, 29.6), (18.2, 7.5, -40.0), (-18.0, 7.0, 50.0)] {
        m.cube(Vec3::new(x, y, z), Vec3::new(0.5, 0.4, 0.5), lin(0xffd890));
    }
    m.glow(at, 18.0);
    m
}

/// A U-boat, 67 m: a low cigar hull awash, the conning tower, the deck gun; men on the tower.
pub fn uboat() -> Mesh {
    let (grey, dark) = (lin(0x5a6064), lin(0x2e3234));
    let mut m = Mesh::default();
    m.tube(Vec3::new(0.0, 0.3, -33.0), Vec3::new(0.0, 0.6, -18.0), 0.6, 2.6, 10, grey);
    m.tube(Vec3::new(0.0, 0.6, -18.0), Vec3::new(0.0, 0.6, 18.0), 2.6, 2.6, 10, grey);
    m.tube(Vec3::new(0.0, 0.6, 18.0), Vec3::new(0.0, 1.0, 34.0), 2.6, 0.5, 10, grey);
    m.cube(Vec3::new(0.0, 2.7, 0.0), Vec3::new(1.8, 0.2, 26.0), lin(0x4a4842));
    m.cuboid(Vec3::new(0.0, 4.8, 1.0), Vec3::new(1.4, 2.2, 4.0), Mat3::IDENTITY, grey);
    m.cube(Vec3::new(0.0, 6.2, 4.6), Vec3::new(1.2, 0.8, 1.0), grey);
    m.tube(Vec3::new(0.0, 7.0, -1.5), Vec3::new(0.0, 11.0, -1.7), 0.18, 0.12, 5, dark);
    m.tube(Vec3::new(0.0, 7.0, 0.5), Vec3::new(0.0, 10.0, 0.4), 0.14, 0.1, 5, dark);
    m.cube(Vec3::new(0.0, 3.6, 10.0), Vec3::new(0.4, 0.8, 0.5), dark);
    m.tube(Vec3::new(0.0, 4.2, 10.0), Vec3::new(0.0, 4.4, 14.5), 0.12, 0.1, 6, dark);
    for (x, z) in [(-0.6f32, 1.5f32), (0.6, 2.4), (0.0, -0.8)] {
        m.tube(Vec3::new(x, 7.0, z), Vec3::new(x, 7.9, z), 0.22, 0.2, 5, lin(0x2a2826));
        m.blob(Vec3::new(x, 8.1, z), Vec3::splat(0.14), Mat3::IDENTITY, lin(0x3a3634));
    }
    m
}

/// A parachute open over its man: a pale canopy 7 m across, the lines, the man hanging under it.
pub fn chute() -> Mesh {
    let (silk, line, coat) = (lin(0xeae6d8), lin(0x8a8678), lin(0x4e4c3e));
    let mut m = Mesh::default();
    let top = Vec3::new(0.0, 8.2, 0.0);
    let n = 12;
    let rim = |k: usize, r: f32, y: f32| {
        let a = k as f32 / n as f32 * TAU;
        Vec3::new(a.cos() * r, y, a.sin() * r)
    };
    for k in 0..n {
        let c = if k % 2 == 0 { silk } else { silk * 0.82 };
        let (a0, a1, b0, b1) = (rim(k, 3.4, 7.4), rim(k + 1, 3.4, 7.4), rim(k, 5.2, 5.6), rim(k + 1, 5.2, 5.6));
        m.tri(top, a1, a0, c);
        m.tri(top, a0, a1, c);
        m.face(&[a0, a1, b1, b0], c);
        m.face(&[b0, b1, a1, a0], c * 0.7);
    }
    for k in (0..n).step_by(3) {
        m.tube(rim(k, 5.2, 5.6), Vec3::new(0.0, 1.9, 0.0), 0.02, 0.02, 3, line);
    }
    m.tube(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 1.5, 0.0), 0.2, 0.24, 6, coat);
    m.blob(Vec3::new(0.0, 1.75, 0.0), Vec3::new(0.15, 0.16, 0.15), Mat3::IDENTITY, lin(0x3a3e34));
    for s in [-1.0f32, 1.0] {
        m.tube(Vec3::new(s * 0.1, 0.0, 0.0), Vec3::new(s * 0.14, -0.9, 0.1), 0.08, 0.07, 5, coat);
    }
    m
}

/// A long-range rocket standing up along y, 14 m, its flame below it (it glows).
pub fn rocket() -> Mesh {
    let (body, dark) = (lin(0x6a6c5e), lin(0x2e302a));
    let mut m = Mesh::default();
    m.tube(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 9.0, 0.0), 0.7, 0.82, 10, body);
    m.tube(Vec3::new(0.0, 9.0, 0.0), Vec3::new(0.0, 14.0, 0.0), 0.82, 0.05, 10, body);
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + 0.4;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.face(&[d * 0.7, d * 0.75 + Vec3::Y * 3.0, d * 1.8 + Vec3::Y * 0.6, d * 1.8 - Vec3::Y * 0.3], dark);
        m.face(&[d * 1.8 - Vec3::Y * 0.3, d * 1.8 + Vec3::Y * 0.6, d * 0.75 + Vec3::Y * 3.0, d * 0.7], dark);
    }
    let at = m.v.len();
    m.tube(Vec3::new(0.0, -0.1, 0.0), Vec3::new(0.0, -7.0, 0.0), 0.6, 0.15, 8, lin(0xfff0c0));
    m.glow(at, 40.0);
    let at = m.v.len();
    m.tube(Vec3::new(0.0, -2.0, 0.0), Vec3::new(0.0, -16.0, 0.0), 1.1, 0.05, 8, lin(0xff9040));
    m.glow(at, 14.0);
    m
}

/// A railway bridge of three steel arches on stone piers, 320 m along z,
/// the deck 18 m over y = 0, a stone tower at each end. `broken`: the
/// middle span down in the water, its ends hanging.
pub fn bridge(broken: bool) -> Mesh {
    let (steel, stone, dark) = (lin(0x3e403e), lin(0x6e665a), lin(0x26282a));
    let mut m = Mesh::default();
    let deck = 18.0;
    let spans = [(-160.0f32, -60.0f32), (-60.0, 60.0), (60.0, 160.0)];
    for (i, (a, b)) in spans.into_iter().enumerate() {
        let mid = i == 1;
        if broken && mid {
            // the fallen span: two broken halves dipping into the river
            for (z0, z1) in [(a, a + 40.0), (b, b - 40.0)] {
                let pitch = (z1 - z0).signum();
                m.cuboid(Vec3::new(0.0, deck - 9.0, (z0 + z1) * 0.5), Vec3::new(4.0, 0.8, 21.0), Mat3::from_rotation_x(pitch * 0.42), steel);
            }
            continue;
        }
        m.cube(Vec3::new(0.0, deck, (a + b) * 0.5), Vec3::new(4.2, 0.6, (b - a) * 0.5), steel);
        let rise = if mid { 22.0 } else { 16.0 };
        let n = 10;
        for s in [-1.0f32, 1.0] {
            let arch = |k: usize| {
                let f = k as f32 / n as f32;
                Vec3::new(s * 4.0, deck + rise * 4.0 * f * (1.0 - f), a + (b - a) * f)
            };
            for k in 0..n {
                let (p, q) = (arch(k), arch(k + 1));
                m.tube(p, q, 0.6, 0.6, 4, steel);
                m.tube(q, Vec3::new(q.x, deck, q.z), 0.2, 0.2, 4, steel);
                if k % 2 == 0 {
                    m.tube(p, Vec3::new(q.x, deck, q.z), 0.15, 0.15, 4, steel);
                }
            }
        }
        for k in 1..n {
            let f = k as f32 / n as f32;
            let y = deck + rise * 4.0 * f * (1.0 - f);
            if y > deck + 5.0 {
                m.tube(Vec3::new(-4.0, y, a + (b - a) * f), Vec3::new(4.0, y, a + (b - a) * f), 0.15, 0.15, 4, steel);
            }
        }
    }
    for z in [-60.0f32, 60.0] {
        m.cube(Vec3::new(0.0, deck * 0.5 - 6.0, z), Vec3::new(6.0, deck * 0.5 + 6.0, 4.0), stone);
    }
    for z in [-170.0f32, 170.0] {
        m.cube(Vec3::new(0.0, deck * 0.5 - 6.0, z), Vec3::new(8.0, deck * 0.5 + 6.0, 10.0), stone);
        for s in [-1.0f32, 1.0] {
            let c = Vec3::new(s * 7.0, deck + 10.0, z);
            m.cube(c, Vec3::new(3.0, 10.0, 4.0), stone);
            m.tube(c + Vec3::Y * 10.0, c + Vec3::Y * 16.0, 2.6, 0.2, 4, dark);
        }
    }
    m
}

/// A bunker's inside round the eye at the origin: dark concrete, a long
/// slit forward (+z) at eye height.
pub fn bunker() -> Mesh {
    let (con, dim) = (lin(0x4a4844), lin(0x2a2826));
    let mut m = Mesh::default();
    m.cube(Vec3::new(0.0, 3.4, 1.0), Vec3::new(9.0, 1.4, 6.0), dim);
    m.cube(Vec3::new(0.0, -2.2, 1.0), Vec3::new(9.0, 1.4, 6.0), con);
    for s in [-1.0f32, 1.0] {
        m.cube(Vec3::new(s * 8.0, 0.6, 1.0), Vec3::new(1.0, 3.0, 6.0), dim);
    }
    m.cube(Vec3::new(0.0, -0.9, 4.6), Vec3::new(9.0, 0.9, 0.8), con);
    m.cube(Vec3::new(0.0, 2.9, 4.6), Vec3::new(9.0, 1.1, 0.8), dim);
    // the slit's sills, chamfered outward
    m.cuboid(Vec3::new(0.0, 0.02, 5.6), Vec3::new(9.0, 0.08, 0.8), Mat3::from_rotation_x(0.25), con);
    m.cube(Vec3::new(-6.5, 0.6, 4.6), Vec3::new(1.2, 1.2, 0.8), dim);
    m.cube(Vec3::new(6.5, 0.6, 4.6), Vec3::new(1.2, 1.2, 0.8), dim);
    m.cube(Vec3::new(0.0, -0.1, -4.8), Vec3::new(9.0, 4.0, 0.4), dim);
    m
}

/// An aurora's curtain: a wavy band of light 5 km long, green below fading to dark above.
pub fn aurora() -> Mesh {
    let mut m = Mesh::default();
    let n = 60;
    let pt = |k: usize, y: f32| {
        let f = k as f32 / n as f32;
        let x = (f - 0.5) * 6000.0;
        Vec3::new(x, y, (f * 9.0).sin() * 260.0 + (f * 23.0).cos() * 90.0)
    };
    for k in 0..n {
        let h0 = 500.0 + ((k as f32) * 0.7).sin() * 200.0;
        let h1 = 500.0 + ((k as f32 + 1.0) * 0.7).sin() * 200.0;
        let rows: [(f32, Vec3, f32); 3] = [(0.0, lin(0x2a8a5a), 0.5), (0.25, lin(0x40c080), 0.9), (1.0, lin(0x141c2a), 0.0)];
        for w in rows.windows(2) {
            let [(f0, c0, g0), (f1, c1, g1)] = w else { continue };
            let y = |f: f32, h: f32| 1700.0 + f * h;
            let (a, b, c, d) = (pt(k, y(*f0, h0)), pt(k + 1, y(*f0, h1)), pt(k + 1, y(*f1, h1)), pt(k, y(*f1, h0)));
            let nrm = Vec3::Z;
            for (p, q, r, cc, gg) in [(a, b, c, (*c0, *c0, *c1), (*g0, *g0, *g1)), (a, c, d, (*c0, *c1, *c1), (*g0, *g1, *g1))] {
                let i = m.vertex(p, nrm, cc.0, gg.0);
                m.vertex(q, nrm, cc.1, gg.1);
                m.vertex(r, nrm, cc.2, gg.2);
                m.i.extend([i, i + 1, i + 2, i, i + 2, i + 1]);
            }
        }
    }
    m
}

/// A tank's lamps, dimmed to slits under their hoods (drawn on the tank's own way).
pub fn lamps() -> Mesh {
    let mut m = Mesh::default();
    let at = m.v.len();
    for s in [-1.0f32, 1.0] {
        m.cube(Vec3::new(s * 1.2, 1.3, 3.0), Vec3::new(0.14, 0.04, 0.04), lin(0xffe0a0));
    }
    m.glow(at, 25.0);
    m
}

/// A gravity dam 900 m across x, bowed toward -z (the water), its crown
/// 14 m over y = 0 and its foot 40 m under; two towers on the crown.
pub fn dam() -> Mesh {
    let (stone, dark, roof) = (lin(0x8e887a), lin(0x5a564c), lin(0x4a3a34));
    let mut m = Mesh::default();
    let n = 30;
    let at = |k: usize, y: f32, back: f32| {
        let x = -450.0 + k as f32 / n as f32 * 900.0;
        let f = x / 450.0;
        Vec3::new(x, y, -70.0 * (1.0 - f * f) + back)
    };
    for k in 0..n {
        let both = |m: &mut Mesh, q: [Vec3; 4], c: Vec3| {
            m.face(&q, c);
            m.face(&[q[3], q[2], q[1], q[0]], c);
        };
        let shade = if k % 2 == 0 { stone } else { stone * 0.94 };
        both(&mut m, [at(k, -40.0, 0.0), at(k + 1, -40.0, 0.0), at(k + 1, 14.0, 0.0), at(k, 14.0, 0.0)], shade);
        both(&mut m, [at(k, 14.0, 0.0), at(k + 1, 14.0, 0.0), at(k + 1, 14.0, 9.0), at(k, 14.0, 9.0)], dark);
        both(&mut m, [at(k, 14.0, 9.0), at(k + 1, 14.0, 9.0), at(k + 1, -40.0, 60.0), at(k, -40.0, 60.0)], shade * 0.8);
        // the parapet
        both(&mut m, [at(k, 14.0, -0.3), at(k + 1, 14.0, -0.3), at(k + 1, 15.4, -0.3), at(k, 15.4, -0.3)], stone * 1.08);
    }
    for k in [11usize, 19] {
        let c = at(k, 14.0, 4.5);
        m.cube(c + Vec3::Y * 9.0, Vec3::new(5.5, 9.0, 6.5), stone * 1.05);
        m.tube(c + Vec3::Y * 18.0, c + Vec3::Y * 25.0, 6.0, 0.3, 4, roof);
    }
    m
}
