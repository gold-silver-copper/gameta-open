//! What stands and moves on the land, as plain meshes made in code: tanks,
//! lorries and half-tracks (after borrego's), aircraft (after eyrie's),
//! ships, men in greatcoats, horse carts. Every prop is built once, in its
//! own frame (x right, y up, +z forward, the ground at y = 0), and drawn as
//! instances. Plain paint only: no markings of any kind.

use glam::{Mat3, Vec3};
use std::f32::consts::{PI, TAU};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PropVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// Linear albedo.
    pub color: [f32; 3],
    /// Light of its own (a lit window, a flame), times the colour.
    pub glow: f32,
}

#[derive(Default, Clone)]
pub struct Mesh {
    pub v: Vec<PropVertex>,
    pub i: Vec<u32>,
}

/// An sRGB colour as linear albedo.
pub fn lin(c: u32) -> Vec3 {
    let f = |v: u32| {
        let s = (v & 255) as f32 / 255.0;
        if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    Vec3::new(f(c >> 16), f(c >> 8), f(c))
}

impl Mesh {
    pub fn vertex(&mut self, p: Vec3, n: Vec3, c: Vec3, glow: f32) -> u32 {
        self.v.push(PropVertex { pos: p.to_array(), normal: n.to_array(), color: c.to_array(), glow });
        self.v.len() as u32 - 1
    }

    /// A flat triangle.
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Vec3) {
        let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
        let k = self.vertex(a, n, col, 0.0);
        self.vertex(b, n, col, 0.0);
        self.vertex(c, n, col, 0.0);
        self.i.extend([k, k + 1, k + 2]);
    }

    /// A flat polygon, as a fan.
    pub fn face(&mut self, p: &[Vec3], col: Vec3) {
        let Some(&a) = p.first() else { return };
        for w in p.get(1..).unwrap_or(&[]).windows(2) {
            if let [b, c] = w {
                self.tri(a, *b, *c, col);
            }
        }
    }

    /// A box centred at `c`, half sizes `h` along `a`'s columns.
    pub fn cuboid(&mut self, c: Vec3, h: Vec3, a: Mat3, col: Vec3) {
        let p = |x: f32, y: f32, z: f32| c + a * Vec3::new(x * h.x, y * h.y, z * h.z);
        let q = |m: &mut Mesh, v: [Vec3; 4]| m.face(&v, col);
        q(self, [p(-1., -1., 1.), p(1., -1., 1.), p(1., 1., 1.), p(-1., 1., 1.)]);
        q(self, [p(1., -1., -1.), p(-1., -1., -1.), p(-1., 1., -1.), p(1., 1., -1.)]);
        q(self, [p(1., -1., 1.), p(1., -1., -1.), p(1., 1., -1.), p(1., 1., 1.)]);
        q(self, [p(-1., -1., -1.), p(-1., -1., 1.), p(-1., 1., 1.), p(-1., 1., -1.)]);
        q(self, [p(-1., 1., 1.), p(1., 1., 1.), p(1., 1., -1.), p(-1., 1., -1.)]);
        q(self, [p(-1., -1., -1.), p(1., -1., -1.), p(1., -1., 1.), p(-1., -1., 1.)]);
    }

    pub fn cube(&mut self, c: Vec3, h: Vec3, col: Vec3) {
        self.cuboid(c, h, Mat3::IDENTITY, col);
    }

    /// A tube from `a` to `b`, radius `r0` to `r1`, capped.
    pub fn tube(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, sides: usize, col: Vec3) {
        let axis = (b - a).normalize_or(Vec3::Y);
        let u = axis.any_orthonormal_vector();
        let w = axis.cross(u);
        let ring = |k: usize, r: f32, o: Vec3| {
            let t = k as f32 / sides as f32 * TAU;
            o + (u * t.cos() + w * t.sin()) * r
        };
        for k in 0..sides {
            let (p0, p1, q0, q1) = (ring(k, r0, a), ring(k + 1, r0, a), ring(k, r1, b), ring(k + 1, r1, b));
            self.face(&[p0, p1, q1, q0], col);
            self.tri(a, p1, p0, col);
            self.tri(b, q0, q1, col);
        }
    }

    /// A smooth ellipsoid at `c`, radii `r` along `a`'s columns.
    pub fn blob(&mut self, c: Vec3, r: Vec3, a: Mat3, col: Vec3) {
        let (nu, nv) = (10usize, 7usize);
        let base = self.v.len() as u32;
        for j in 0..=nv {
            for i in 0..=nu {
                let lat = (j as f32 / nv as f32 - 0.5) * PI;
                let lon = i as f32 / nu as f32 * TAU;
                let s = Vec3::new(lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin());
                let n = (a * (s / r)).normalize_or(Vec3::Y);
                self.vertex(c + a * (s * r), n, col, 0.0);
            }
        }
        let row = nu as u32 + 1;
        for j in 0..nv as u32 {
            for i in 0..nu as u32 {
                let k = base + j * row + i;
                self.i.extend([k, k + row, k + 1, k + 1, k + row, k + row + 1]);
            }
        }
    }

    /// Everything after `from` given light of its own.
    pub fn glow(&mut self, from: usize, g: f32) {
        for v in self.v.iter_mut().skip(from) {
            v.glow = g;
        }
    }

    /// Turned half round (for borrego's props, built facing -z).
    fn about(mut self) -> Mesh {
        for v in &mut self.v {
            v.pos = [-v.pos[0], v.pos[1], -v.pos[2]];
            v.normal = [-v.normal[0], v.normal[1], -v.normal[2]];
        }
        self
    }

}

/// A frame from a heading (on the level) and an up.
pub fn frame(ahead: Vec3, up: Vec3) -> Mat3 {
    let up = up.normalize_or(Vec3::Y);
    let z = (ahead - up * ahead.dot(up)).normalize_or(Vec3::Z);
    let x = up.cross(z).normalize_or(Vec3::X);
    Mat3::from_cols(x, up, z)
}

// ---------------------------------------------------------------- armour

const TRACK: u32 = 0x2e2a26;
const RUBBER: u32 = 0x1c1a19;

/// A wheel along x at `c`: a tyre or road wheel of radius `r`.
fn wheel(m: &mut Mesh, c: Vec3, r: f32, half: f32, tread: u32, hub: u32) {
    m.tube(c - Vec3::X * half, c + Vec3::X * half, r, r, 10, lin(tread));
    m.tube(c + Vec3::X * half, c + Vec3::X * (half + 0.01), r * 0.55, r * 0.55, 8, lin(hub));
}

fn prism(m: &mut Mesh, c: Vec3, [y0, y1]: [f32; 2], [r0, r1]: [f32; 2], sides: usize, col: u32) {
    m.tube(c + Vec3::Y * y0, c + Vec3::Y * y1, r0, r1, sides, lin(col));
}

/// A medium tank, borrego's cruiser re-proportioned: long hull, sloped
/// glacis, an eight-sided turret and a long gun. `paint`, `shade`: sRGB.
pub fn tank(paint: u32, shade: u32) -> Mesh {
    let (p, s, tr) = (lin(paint), lin(shade), lin(TRACK));
    let mut m = Mesh::default();
    for side in [-1.0f32, 1.0] {
        let x = side * 1.32;
        m.cube(Vec3::new(x, 0.55, 0.0), Vec3::new(0.3, 0.5, 3.05), tr);
        m.face(&[Vec3::new(x + 0.3 * side, 0.1, -3.05), Vec3::new(x + 0.3 * side, 1.05, -3.05), Vec3::new(x + 0.3 * side, 0.75, -3.45)], tr);
        for k in 0..6 {
            wheel(&mut m, Vec3::new(x + side * 0.31, 0.42, -2.35 + k as f32 * 0.94), 0.36, 0.06, shade, RUBBER);
        }
        m.cube(Vec3::new(x, 1.12, 0.0), Vec3::new(0.36, 0.05, 3.25), p);
        m.cube(Vec3::new(x, 1.33, 1.2), Vec3::new(0.3, 0.17, 0.6), s);
    }
    m.cube(Vec3::new(0.0, 1.05, 0.2), Vec3::new(1.05, 0.55, 2.75), p);
    m.face(&[Vec3::new(-1.05, 1.6, -2.55), Vec3::new(1.05, 1.6, -2.55), Vec3::new(1.05, 0.55, -3.3), Vec3::new(-1.05, 0.55, -3.3)], p);
    for k in 0..4 {
        m.cube(Vec3::new(0.0, 1.62, 1.4 + k as f32 * 0.3), Vec3::new(0.8, 0.03, 0.08), s);
    }
    let t = Vec3::new(0.0, 1.6, -0.35);
    prism(&mut m, t, [0.0, 0.75], [1.05, 0.85], 8, paint);
    m.cube(t + Vec3::new(0.0, 0.38, -1.0), Vec3::new(0.45, 0.28, 0.2), s);
    m.tube(t + Vec3::new(0.0, 0.4, -1.1), t + Vec3::new(0.0, 0.45, -4.4), 0.08, 0.07, 8, s);
    m.tube(t + Vec3::new(0.0, 0.45, -4.3), t + Vec3::new(0.0, 0.46, -4.6), 0.11, 0.11, 8, s);
    prism(&mut m, t + Vec3::new(0.35, 0.75, 0.2), [0.0, 0.3], [0.32, 0.3], 8, shade);
    m.cube(t + Vec3::new(0.0, 0.35, 1.05), Vec3::new(0.7, 0.28, 0.35), p);
    m.tube(t + Vec3::new(-0.5, 0.75, 0.9), t + Vec3::new(-0.5, 3.0, 1.1), 0.015, 0.01, 3, lin(RUBBER));
    m.about()
}

/// A three-ton lorry under a canvas tilt (borrego's, simplified).
pub fn truck(paint: u32, canvas: u32) -> Mesh {
    let (p, c) = (lin(paint), lin(canvas));
    let mut m = Mesh::default();
    m.cube(Vec3::new(0.0, 0.8, 0.3), Vec3::new(0.5, 0.12, 2.9), lin(0x302a24));
    m.cube(Vec3::new(0.0, 1.25, -2.45), Vec3::new(0.85, 0.45, 0.55), p);
    m.cube(Vec3::new(0.0, 1.45, -1.55), Vec3::new(1.0, 0.75, 0.4), p);
    m.cube(Vec3::new(0.0, 1.75, -1.98), Vec3::new(0.9, 0.25, 0.03), lin(0x283038));
    m.cube(Vec3::new(0.0, 1.2, 1.1), Vec3::new(1.1, 0.25, 1.9), p);
    m.cube(Vec3::new(0.0, 2.0, 1.1), Vec3::new(1.08, 0.6, 1.85), c);
    m.tube(Vec3::new(0.0, 2.6, -0.75), Vec3::new(0.0, 2.6, 2.95), 1.08, 1.08, 8, c);
    for z in [-2.4f32, 0.7, 2.0] {
        for s in [-1.0f32, 1.0] {
            wheel(&mut m, Vec3::new(s * 0.95, 0.5, z), 0.5, 0.14, RUBBER, 0x3a3630);
        }
    }
    m.about()
}

/// An armoured half-track (borrego's).
pub fn halftrack(paint: u32, shade: u32) -> Mesh {
    let (p, s, tr) = (lin(paint), lin(shade), lin(TRACK));
    let mut m = Mesh::default();
    for side in [-1.0f32, 1.0] {
        let x = side * 0.92;
        m.cube(Vec3::new(x, 0.5, 1.0), Vec3::new(0.2, 0.42, 1.75), tr);
        for k in 0..5 {
            wheel(&mut m, Vec3::new(x + side * 0.21, 0.42, -0.35 + k as f32 * 0.68), 0.33, 0.05, shade, RUBBER);
        }
        wheel(&mut m, Vec3::new(side * 0.85, 0.45, -2.45), 0.45, 0.12, RUBBER, shade);
        m.cube(Vec3::new(side * 0.85, 0.98, -2.45), Vec3::new(0.2, 0.04, 0.5), p);
        m.cuboid(Vec3::new(side * 0.9, 1.65, 0.95), Vec3::new(0.04, 0.32, 1.85), Mat3::from_rotation_z(-side * 0.18), p);
    }
    m.cube(Vec3::new(0.0, 0.95, 0.9), Vec3::new(0.95, 0.4, 1.9), p);
    m.cuboid(Vec3::new(0.0, 1.05, -1.75), Vec3::new(0.6, 0.06, 0.95), Mat3::from_rotation_x(0.12), p);
    m.cube(Vec3::new(0.0, 0.85, -1.75), Vec3::new(0.55, 0.22, 0.95), p);
    m.cuboid(Vec3::new(0.0, 1.65, 2.78), Vec3::new(0.85, 0.32, 0.04), Mat3::from_rotation_x(-0.15), p);
    m.cuboid(Vec3::new(0.0, 1.55, -0.9), Vec3::new(0.75, 0.25, 0.04), Mat3::from_rotation_x(0.35), p);
    m.cube(Vec3::new(0.35, 1.95, 0.6), Vec3::new(0.2, 0.12, 0.13), s);
    m.cube(Vec3::new(0.35, 2.2, 0.58), Vec3::new(0.13, 0.08, 0.14), s);
    m.about()
}

// ---------------------------------------------------------------- aircraft

/// An airframe's paint.
#[derive(Clone, Copy)]
pub struct Paint {
    pub top: u32,
    pub top2: u32,
    pub under: u32,
    pub glass: u32,
}

pub const RAF: Paint = Paint { top: 0x3a4430, top2: 0x5a4a34, under: 0xb8c4a8, glass: 0x9cb4c8 };
pub const NIGHT: Paint = Paint { top: 0x2e3226, top2: 0x3a3226, under: 0x1c1c1e, glass: 0x506070 };
pub const GREY: Paint = Paint { top: 0x50585c, top2: 0x464e50, under: 0x9aa4ac, glass: 0xa0b8c8 };

fn camo(p: Paint, c: Vec3) -> Vec3 {
    let n = (c.x * 0.31 + (c.z * 0.23).sin() * 2.0).sin() + (c.z * 0.37 + c.x * 0.11).cos();
    lin(if n > 0.2 { p.top2 } else { p.top })
}

/// A tube along z through `sections` (z, centre y, half width, half height) (eyrie's loft).
fn loft(m: &mut Mesh, x0: f32, sections: &[(f32, f32, f32, f32)], sides: usize, paint: Paint, glass: Option<(f32, f32)>) {
    let ring = |s: &(f32, f32, f32, f32), k: usize| {
        let a = k as f32 / sides as f32 * TAU;
        Vec3::new(x0 + s.2 * a.cos(), s.1 + s.3 * a.sin(), s.0)
    };
    for w in sections.windows(2) {
        let [a, b] = w else { continue };
        for k in 0..sides {
            let (p0, p1, q0, q1) = (ring(a, k), ring(a, k + 1), ring(b, k), ring(b, k + 1));
            let c = (p0 + q1) * 0.5;
            let up = (k as f32 + 0.5) / sides as f32 * TAU;
            let top = up.sin() > -0.15;
            let mut col = if top { camo(paint, c) } else { lin(paint.under) };
            if let Some((z0, z1)) = glass
                && c.z > z0
                && c.z < z1
                && (top || z1 > 5.0)
            {
                col = lin(paint.glass);
            }
            m.tri(p0, q1, q0, col);
            m.tri(p0, p1, q1, col);
        }
    }
    for s in [sections.first(), sections.last()].into_iter().flatten() {
        let c = Vec3::new(x0, s.1, s.0);
        for k in 0..sides {
            m.tri(c, ring(s, k + 1), ring(s, k), lin(paint.under));
        }
    }
}

/// A flying surface (eyrie's): `chord(f)` gives (leading z, trailing z).
#[allow(clippy::too_many_arguments)]
fn wing(m: &mut Mesh, root: f32, tip: f32, chord: &dyn Fn(f32) -> (f32, f32), y: &dyn Fn(f32) -> f32, th: f32, paint: Paint, mirror: bool, vertical: bool) {
    let n = 8;
    for side in [1.0f32, -1.0] {
        if side < 0.0 && !mirror {
            break;
        }
        let at = |f: f32, part: usize| -> Vec3 {
            let (le, te) = chord(f);
            let s = root + (tip - root) * f;
            let mid = le * 0.7 + te * 0.3;
            let t = th * (1.0 - 0.6 * f);
            let (z, h) = match part {
                0 => (le, 0.0),
                1 => (mid, t),
                2 => (te, 0.0),
                _ => (mid, -t),
            };
            if vertical { Vec3::new(h, s, z) } else { Vec3::new(s * side, y(f) + h, z) }
        };
        for i in 0..n {
            let (f0, f1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            for (a, b, top) in [(0, 1, true), (1, 2, true), (2, 3, false), (3, 0, false)] {
                let (p0, p1, q0, q1) = (at(f0, a), at(f0, b), at(f1, a), at(f1, b));
                let c = (p0 + q1) * 0.5;
                let col = if top || vertical { camo(paint, c) } else { lin(paint.under) };
                m.tri(p0, p1, q1, col);
                m.tri(p0, q1, q0, col);
            }
        }
    }
}

fn taper(root: (f32, f32), tip: (f32, f32), f: f32) -> (f32, f32) {
    let k = if f > 0.93 { 1.0 - (f - 0.93) * 6.0 } else { 1.0 };
    let le = root.0 + (tip.0 - root.0) * f;
    let te = root.1 + (tip.1 - root.1) * f;
    let mid = (le + te) * 0.5;
    (mid + (le - mid) * k, mid + (te - mid) * k)
}

/// An elliptical surface: its quarter chord (the spar) runs straight out,
/// both edges curving in to the tip.
fn ellip(root_le: f32, root_te: f32, f: f32) -> (f32, f32) {
    let k = (1.0 - f * f).max(0.0).sqrt().max(0.12);
    let mid = root_le * 0.75 + root_te * 0.25;
    (mid + (root_le - mid) * k, mid + (root_te - mid) * k)
}

/// A propeller's disc: a dark blur in front of a hub.
fn prop_disc(m: &mut Mesh, c: Vec3, r: f32) {
    let col = lin(0x18181a);
    for k in 0..12 {
        let (a, b) = (k as f32 / 12.0 * TAU, (k + 1) as f32 / 12.0 * TAU);
        if k % 4 == 0 {
            m.tri(c, c + Vec3::new(a.cos(), a.sin(), 0.0) * r, c + Vec3::new(b.cos(), b.sin(), 0.0) * r, col);
        }
    }
    m.blob(c, Vec3::splat(0.2), Mat3::IDENTITY, col);
}

/// A four-engined heavy bomber (eyrie's), 23 m long, 31.6 m across.
pub fn bomber(p: Paint) -> Mesh {
    let mut m = Mesh::default();
    loft(&mut m, 0.0, &[(-11.0, 0.7, 0.15, 0.3), (-8.0, 0.4, 0.6, 0.8), (-3.0, 0.1, 1.1, 1.3), (4.0, 0.0, 1.2, 1.35), (8.5, -0.1, 1.0, 1.05), (10.8, -0.2, 0.65, 0.65), (11.5, -0.2, 0.15, 0.15)], 10, p, Some((9.8, 12.0)));
    loft(&mut m, 0.0, &[(5.2, 1.0, 0.1, 0.1), (5.8, 1.25, 0.6, 0.35), (7.2, 1.1, 0.6, 0.3), (7.8, 0.9, 0.2, 0.1)], 6, p, Some((5.0, 5.5)));
    wing(&mut m, 1.0, 15.8, &|t| taper((5.4, -0.6), (2.4, 0.4), t), &|t| -0.5 + t * 0.9, 0.42, p, true, false);
    wing(&mut m, 0.3, 6.7, &|t| taper((-7.6, -10.6), (-9.8, -10.9), t), &|_| 0.4, 0.12, p, true, false);
    wing(&mut m, 0.9, 5.6, &|t| taper((-4.0, -11.2), (-9.2, -11.0), t), &|_| 0.0, 0.14, p, false, true);
    for x in [-7.4f32, -3.3, 3.3, 7.4] {
        let y = -0.5 + (x.abs() - 1.0) / 14.8 * 0.9 - 0.1;
        loft(&mut m, x, &[(-1.2, y, 0.1, 0.1), (0.5, y, 0.55, 0.55), (4.6, y, 0.65, 0.65), (5.5, y, 0.4, 0.4), (5.9, y, 0.08, 0.08)], 8, p, None);
        prop_disc(&mut m, Vec3::new(x, y, 6.0), 1.75);
    }
    m
}

/// A twin-engined medium bomber (eyrie's Heinkel shape), plain paint.
pub fn twin(p: Paint) -> Mesh {
    let mut m = Mesh::default();
    loft(&mut m, 0.0, &[(-8.6, 0.4, 0.08, 0.2), (-7.0, 0.3, 0.35, 0.55), (-2.0, 0.0, 0.85, 1.05), (3.0, 0.0, 0.9, 1.05), (6.5, -0.1, 0.8, 0.85), (7.6, -0.15, 0.45, 0.5), (8.0, -0.15, 0.1, 0.1)], 10, p, Some((6.0, 9.0)));
    wing(&mut m, 0.7, 11.3, &|t| taper((4.0, -0.8), (1.4, -0.3), t), &|t| -0.35 + t * 0.7, 0.32, p, true, false);
    wing(&mut m, 0.2, 3.9, &|t| ellip(-6.6, -8.3, t), &|_| 0.35, 0.08, p, true, false);
    wing(&mut m, 0.6, 3.1, &|t| ellip(-6.4, -8.6, t), &|_| 0.0, 0.1, p, false, true);
    for x in [-3.9f32, 3.9] {
        loft(&mut m, x, &[(-1.8, -0.15, 0.1, 0.1), (-0.5, -0.1, 0.45, 0.5), (2.6, -0.05, 0.55, 0.6), (3.6, -0.05, 0.3, 0.3), (3.9, -0.05, 0.08, 0.08)], 8, p, None);
        prop_disc(&mut m, Vec3::new(x, -0.05, 4.0), 1.65);
    }
    m
}

/// A single-engined fighter (eyrie's Spitfire shape).
pub fn fighter(p: Paint) -> Mesh {
    let mut m = hull_of(p);
    loft(&mut m, 0.0, &[(-1.6, 0.55, 0.05, 0.05), (-0.9, 0.62, 0.26, 0.3), (0.2, 0.6, 0.28, 0.32), (0.7, 0.5, 0.2, 0.1)], 6, p, Some((-2.0, 5.5)));
    prop_disc(&mut m, Vec3::new(0.0, 0.05, 4.05), 1.6);
    m
}

/// The fighter as its pilot sees it from the seat: no hood round the eye,
/// and no airscrew (a game turns [`airscrew`] on its nose itself).
pub fn airframe(p: Paint) -> Mesh {
    hull_of(p)
}

fn hull_of(p: Paint) -> Mesh {
    let mut m = Mesh::default();
    loft(&mut m, 0.0, &[(-5.3, 0.25, 0.06, 0.12), (-4.2, 0.2, 0.22, 0.38), (-2.0, 0.1, 0.42, 0.62), (0.0, 0.05, 0.5, 0.72), (2.0, 0.0, 0.48, 0.62), (3.4, 0.05, 0.36, 0.42), (3.95, 0.05, 0.12, 0.12)], 8, p, None);
    wing(&mut m, 0.4, 5.6, &|t| ellip(1.6, -0.9, t), &|t| -0.45 + t * 0.55, 0.14, p, true, false);
    wing(&mut m, 0.1, 1.65, &|t| ellip(-4.2, -5.25, t), &|_| 0.2, 0.05, p, true, false);
    wing(&mut m, 0.2, 1.7, &|t| ellip(-4.0, -5.35, t), &|_| 0.0, 0.06, p, false, true);
    m.blob(Vec3::new(0.0, 0.05, 4.05), Vec3::new(0.2, 0.2, 0.3), Mat3::IDENTITY, lin(0x2a2826));
    m
}

/// Three blades round a hub at the origin, in the xy plane (the axis along z), 1.6 m long.
pub fn airscrew() -> Mesh {
    let (blade, tip) = (lin(0x2c2a26), lin(0xb8a040));
    let mut m = Mesh::default();
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        let (d, n) = (Vec3::new(a.cos(), a.sin(), 0.0), Vec3::new(-a.sin(), a.cos(), 0.0));
        let q = |r: f32, w: f32| d * r + n * w;
        let (r0, r1, r2, w) = (0.15, 1.35, 1.6, 0.11);
        for (lo, hi, col) in [(r0, r1, blade), (r1, r2, tip)] {
            let quad = [q(lo, -w), q(hi, -w * 0.8), q(hi, w * 0.8), q(lo, w)];
            m.face(&quad, col);
            m.face(&[quad[3], quad[2], quad[1], quad[0]], col);
        }
    }
    m.blob(Vec3::ZERO, Vec3::new(0.2, 0.2, 0.3), Mat3::IDENTITY, lin(0x2a2826));
    m
}

// ---------------------------------------------------------------- ships

/// Longitudinal fairing profile for [`hull`].
#[derive(Clone, Copy)]
pub(crate) struct HullShape {
    pub sections: usize,
    pub bow_at: f32,
    pub bow_pow: f32,
    pub stern_at: f32,
    pub stern_min: f32,
    pub sheer_at: f32,
    pub sheer_rise: f32,
}

pub(crate) const ESCORT_HULL: HullShape = HullShape {
    sections: 14,
    bow_at: 0.6,
    bow_pow: 1.6,
    stern_at: 0.08,
    stern_min: 0.8,
    sheer_at: 0.55,
    sheer_rise: 1.2,
};

pub(crate) const CAPITAL_HULL: HullShape = HullShape {
    sections: 16,
    bow_at: 0.62,
    bow_pow: 1.7,
    stern_at: 0.1,
    stern_min: 0.7,
    sheer_at: 0.6,
    sheer_rise: 2.0,
};

/// A hull along z from `z[0]` (aft) to `z[1]` (bow), `beam` wide, `freeboard` over y = 0, `draft` under.
pub(crate) struct Hull {
    pub z: [f32; 2],
    pub beam: f32,
    pub freeboard: f32,
    pub draft: f32,
    pub col: Vec3,
    pub deck: Vec3,
    pub shape: HullShape,
}

pub(crate) fn hull(m: &mut Mesh, spec: Hull) {
    let Hull { z: [aft, bow], beam, freeboard, draft, col, deck, shape: s } = spec;
    let n = s.sections;
    let half = |f: f32| {
        // a fine bow, a rounded stern
        let b = if f > s.bow_at {
            1.0 - ((f - s.bow_at) / (1.0 - s.bow_at)).powf(s.bow_pow)
        } else if f < s.stern_at {
            s.stern_min + (1.0 - s.stern_min) * (f / s.stern_at)
        } else {
            1.0
        };
        beam * 0.5 * b.max(0.0)
    };
    let sheer = |f: f32| freeboard + s.sheer_rise * ((f - s.sheer_at).max(0.0) / (1.0 - s.sheer_at)).powi(2);
    let pt = |f: f32, side: f32, top: bool| Vec3::new(side * half(f), if top { sheer(f) } else { -draft }, aft + (bow - aft) * f);
    for k in 0..n {
        let (f0, f1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
        for side in [-1.0f32, 1.0] {
            m.face(&[pt(f0, side, false), pt(f1, side, false), pt(f1, side, true), pt(f0, side, true)], col);
        }
        m.face(&[pt(f0, -1.0, true), pt(f0, 1.0, true), pt(f1, 1.0, true), pt(f1, -1.0, true)], deck);
    }
    m.face(&[pt(0.0, 1.0, false), pt(0.0, -1.0, false), pt(0.0, -1.0, true), pt(0.0, 1.0, true)], col);
}

/// A destroyer, 110 m: a long low grey hull, two funnels, gun houses fore and aft.
pub fn destroyer() -> Mesh {
    let (grey, dark, deck) = (lin(0x6a7276), lin(0x3c4246), lin(0x50504a));
    let mut m = Mesh::default();
    hull(&mut m, Hull { z: [-55.0, 55.0], beam: 11.0, freeboard: 4.5, draft: 3.5, col: grey, deck, shape: ESCORT_HULL });
    m.cube(Vec3::new(0.0, 7.5, 18.0), Vec3::new(3.5, 3.0, 6.0), grey);
    m.cube(Vec3::new(0.0, 11.5, 20.0), Vec3::new(2.5, 1.2, 3.0), grey);
    m.cube(Vec3::new(0.0, 12.0, 22.6), Vec3::new(2.3, 0.6, 0.2), lin(0x283038));
    m.tube(Vec3::new(0.0, 12.0, 16.0), Vec3::new(0.0, 30.0, 15.0), 0.3, 0.15, 5, dark);
    m.cube(Vec3::new(0.0, 25.0, 15.2), Vec3::new(2.2, 0.12, 0.12), dark);
    for (z, h) in [(4.0f32, 9.0), (-8.0, 8.0)] {
        m.tube(Vec3::new(0.0, 5.0, z), Vec3::new(0.0, 5.0 + h, z - 0.8), 1.6, 1.5, 8, grey);
        m.tube(Vec3::new(0.0, 5.0 + h - 0.6, z - 0.75), Vec3::new(0.0, 5.0 + h, z - 0.8), 1.62, 1.62, 8, lin(0x1c1c1e));
    }
    for (z, dir) in [(32.0f32, 1.0f32), (40.0, 1.0), (-32.0, -1.0), (-40.0, -1.0)] {
        let y = if (z.abs() - 32.0).abs() < 1.0 { 6.4 } else { 5.6 };
        m.cube(Vec3::new(0.0, y, z), Vec3::new(1.8, 1.0, 2.2), grey);
        m.tube(Vec3::new(0.0, y + 0.2, z + dir * 2.0), Vec3::new(0.0, y + 0.5, z + dir * 7.5), 0.14, 0.12, 6, dark);
    }
    m.cube(Vec3::new(0.0, 5.6, -20.0), Vec3::new(1.2, 0.8, 4.0), dark);
    m
}

/// A cargo steamer, 125 m: black hull, a bridge house amidships, one tall funnel, masts and derricks.
pub fn freighter() -> Mesh {
    let (hullc, house, deck) = (lin(0x24262a), lin(0xb0a890), lin(0x5a4a3a));
    let mut m = Mesh::default();
    hull(&mut m, Hull { z: [-62.0, 62.0], beam: 17.0, freeboard: 7.0, draft: 6.0, col: hullc, deck, shape: ESCORT_HULL });
    m.cube(Vec3::new(0.0, 11.0, -4.0), Vec3::new(7.0, 4.0, 9.0), house);
    m.cube(Vec3::new(0.0, 16.5, 0.0), Vec3::new(6.0, 1.5, 3.5), house);
    m.cube(Vec3::new(0.0, 16.8, 3.55), Vec3::new(5.5, 0.5, 0.1), lin(0x283038));
    m.tube(Vec3::new(0.0, 15.0, -8.0), Vec3::new(0.0, 28.0, -9.0), 2.2, 2.2, 10, lin(0x2a2420));
    for (z, h) in [(32.0f32, 26.0f32), (-34.0, 24.0)] {
        m.tube(Vec3::new(0.0, 7.0, z), Vec3::new(0.0, 7.0 + h, z), 0.45, 0.25, 6, lin(0x3a3430));
        m.cube(Vec3::new(0.0, 7.0 + h * 0.55, z), Vec3::new(4.0, 0.2, 0.2), lin(0x3a3430));
        for s in [-1.0f32, 1.0] {
            m.tube(Vec3::new(s * 0.6, 8.0, z), Vec3::new(s * 3.5, 14.0, z - 9.0 * z.signum()), 0.15, 0.1, 4, lin(0x3a3430));
        }
        m.cube(Vec3::new(0.0, 7.8, z + if z > 0.0 { 9.0 } else { -9.0 }), Vec3::new(5.0, 0.8, 5.0), lin(0x3a3026));
    }
    m
}

// ---------------------------------------------------------------- people and carts

/// Frames of a walk, for those who walk: one mesh each.
pub const STEPS: usize = 8;

/// A man in a greatcoat to the calf, a pack, a helmet or a cap, a rifle
/// slung: frame `k` of `STEPS` of his walk, bent `bend` into the wind.
pub fn man(k: usize, coat: u32, bend: f32, helmet: bool) -> Mesh {
    let mut m = Mesh::default();
    let (c, dark, skin) = (lin(coat), lin(0x2a2622), lin(0x8a6a58));
    let ph = k as f32 / STEPS as f32 * TAU;
    let swing = ph.sin() * 0.32;
    let lift = |s: f32| (ph + s * PI).cos().max(0.0) * 0.1;
    let hip = Vec3::new(0.0, 0.92 - ph.cos().abs() * 0.03, 0.0);
    for s in [-1.0f32, 1.0] {
        let foot = Vec3::new(s * 0.13, 0.06 + lift(s), swing * s * 0.9);
        let knee = (hip + foot) * 0.5 + Vec3::new(0.0, 0.0, 0.08 + lift(s));
        m.tube(hip + Vec3::X * s * 0.1, knee, 0.085, 0.075, 5, c);
        m.tube(knee, foot, 0.07, 0.06, 5, dark);
        m.cube(foot + Vec3::new(0.0, -0.02, 0.06), Vec3::new(0.06, 0.05, 0.13), dark);
    }
    let lean = Mat3::from_rotation_x(bend);
    let up = lean * Vec3::Y;
    let neck = hip + up * 0.62;
    // the coat: a skirt flaring to the calf, and the body
    m.tube(hip + up * 0.05, hip - Vec3::Y * 0.42, 0.2, 0.27, 7, c);
    m.tube(hip, neck, 0.22, 0.24, 7, c);
    m.cuboid(neck - up * 0.25 - lean * Vec3::Z * 0.24, Vec3::new(0.2, 0.22, 0.1), lean, lin(0x4a4232));
    for s in [-1.0f32, 1.0] {
        let hand = hip + Vec3::new(s * 0.27, 0.05, swing * -s * 0.5 + 0.1);
        m.tube(neck + Vec3::X * s * 0.22 - up * 0.04, hand, 0.075, 0.065, 5, c);
    }
    m.tube(neck - lean * Vec3::Z * 0.15 + Vec3::X * 0.12, hip + Vec3::new(0.2, -0.3, -0.25), 0.025, 0.025, 4, dark);
    let head = neck + up * 0.15;
    m.blob(head, Vec3::new(0.1, 0.12, 0.11), lean, skin);
    if helmet {
        m.blob(head + up * 0.07, Vec3::new(0.15, 0.09, 0.16), lean, lin(0x3a3e34));
    } else {
        m.blob(head + up * 0.05, Vec3::new(0.14, 0.1, 0.14), lean, lin(0x4a4038));
    }
    m
}

/// A horse in step `k` of `STEPS`, its head forward along +z.
fn horse(m: &mut Mesh, at: Vec3, k: usize, col: Vec3) {
    let ph = k as f32 / STEPS as f32 * TAU;
    let body = at + Vec3::new(0.0, 1.3, 0.0);
    m.blob(body, Vec3::new(0.32, 0.38, 0.95), Mat3::IDENTITY, col);
    for (dz, s, o) in [(0.65f32, -1.0f32, 0.0f32), (0.65, 1.0, PI), (-0.65, -1.0, PI), (-0.65, 1.0, 0.0)] {
        let top = body + Vec3::new(s * 0.18, -0.15, dz);
        let sw = (ph + o).sin() * 0.25;
        let foot = at + Vec3::new(s * 0.18, 0.05 + (ph + o).cos().max(0.0) * 0.12, dz + sw);
        m.tube(top, foot, 0.08, 0.05, 5, col);
    }
    let neck = body + Vec3::new(0.0, 0.25, 0.85);
    let head = neck + Vec3::new(0.0, 0.35 - 0.1 * (ph * 2.0).sin().abs(), 0.35);
    m.tube(neck, head, 0.2, 0.13, 6, col);
    m.cuboid(head + Vec3::new(0.0, -0.1, 0.2), Vec3::new(0.09, 0.1, 0.24), Mat3::from_rotation_x(0.6), col);
}

/// A horse drawing a two-wheeled cart under a canvas, step `k`.
pub fn cart(k: usize) -> Mesh {
    let mut m = Mesh::default();
    horse(&mut m, Vec3::new(0.0, 0.0, 2.2), k, lin(0x3a2a20));
    let wood = lin(0x5e4a36);
    m.cube(Vec3::new(0.0, 1.0, -0.6), Vec3::new(0.8, 0.12, 1.3), wood);
    for s in [-1.0f32, 1.0] {
        m.cube(Vec3::new(s * 0.78, 1.3, -0.6), Vec3::new(0.03, 0.25, 1.3), wood);
        m.tube(Vec3::new(s * 0.5, 1.0, 0.6), Vec3::new(s * 0.32, 1.2, 2.0), 0.035, 0.03, 4, wood);
        m.tube(Vec3::new(s * 0.86, 0.6, -0.5), Vec3::new(s * 0.94, 0.6, -0.5), 0.6, 0.6, 10, lin(0x3a2e24));
    }
    m.tube(Vec3::new(0.0, 1.5, -1.9), Vec3::new(0.0, 1.5, 0.7), 0.78, 0.78, 8, lin(0xa89c84));
    m
}

/// A searchlight on its mount, a drum the beam leaves.
pub fn searchlight() -> Mesh {
    let mut m = Mesh::default();
    m.cube(Vec3::new(0.0, 0.4, 0.0), Vec3::new(0.6, 0.4, 0.6), lin(0x3a3e34));
    m.tube(Vec3::new(0.0, 1.2, -0.3), Vec3::new(0.0, 1.5, 0.6), 0.75, 0.75, 10, lin(0x3a3e34));
    let at = m.v.len();
    m.tube(Vec3::new(0.0, 1.5, 0.62), Vec3::new(0.0, 1.52, 0.64), 0.7, 0.7, 10, lin(0xfff2d0));
    m.glow(at, 30.0);
    m
}

/// Where along a list of points `s` metres falls (clamped), and the way it heads there.
pub fn along(points: &[Vec3], s: f32) -> (Vec3, Vec3) {
    let mut left = s.max(0.0);
    for w in points.windows(2) {
        let [a, b] = w else { continue };
        let l = a.distance(*b);
        if left <= l || l <= 0.0 {
            let f = if l > 0.0 { left / l } else { 0.0 };
            return (a.lerp(*b, f), (*b - *a).normalize_or(Vec3::Z));
        }
        left -= l;
    }
    match points {
        [.., a, b] => (*b + (*b - *a).normalize_or(Vec3::Z) * left, (*b - *a).normalize_or(Vec3::Z)),
        [a] => (*a, Vec3::Z),
        [] => (Vec3::ZERO, Vec3::Z),
    }
}

/// A heading on the ground as a level vector.
pub fn level(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z).normalize_or(Vec3::Z)
}

