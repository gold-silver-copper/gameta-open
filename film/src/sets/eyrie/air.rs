//! Aircraft as plain triangle meshes: a lofted fuselage, tapered wings with
//! dihedral, tailplane, fin, engine nacelles and turning propellers, each
//! face carrying its paint. Built in the aircraft's own frame (x right,
//! y up, z forward), lit on the CPU and pushed into a [`Shot`].

use eyrie::gfx::{Shot, Vert};
use glam::{Vec3 as V3, vec3 as v3};

/// One face and its paint (sRGB 0xRRGGBB).
pub type Face = ([V3; 3], u32);

/// Paint of an airframe.
#[derive(Clone, Copy)]
pub struct Paint {
    pub top: u32,
    pub top2: u32,
    pub under: u32,
    pub glass: u32,
    pub prop: u32,
    pub spinner: u32,
}

pub const RAF: Paint = Paint {
    top: 0x3A4430,
    top2: 0x5A4A34,
    under: 0xB8C4A8,
    glass: 0x9CB4C8,
    prop: 0x141414,
    spinner: 0x1A1A1A,
};
pub const LUFTWAFFE: Paint = Paint {
    top: 0x3C4634,
    top2: 0x2E3A2C,
    under: 0x8AA6C0,
    glass: 0xA8C0D0,
    prop: 0x1A1A16,
    spinner: 0x2E3A2C,
};
pub const USAAF: Paint = Paint {
    top: 0x5A5A3A,
    top2: 0x545636,
    under: 0x8A8C88,
    glass: 0xA0B8C8,
    prop: 0x101010,
    spinner: 0x202020,
};
pub const SILVER: Paint = Paint {
    top: 0xB8BCC0,
    top2: 0xA8ACB2,
    under: 0xC0C4C8,
    glass: 0xA0B8C8,
    prop: 0x101010,
    spinner: 0x303030,
};

/// A kind of aircraft: its mesh, and where its propellers and engines are.
pub struct Kind {
    pub faces: Vec<Face>,
    /// Propeller hubs (local), their radius and blade count.
    pub props: Vec<V3>,
    pub prop_r: f32,
    pub blades: usize,
    pub paint: Paint,
    /// Gun muzzles (local).
    pub guns: Vec<V3>,
    pub span: f32,
}

fn camo(p: Paint, c: V3) -> u32 {
    let n = (c.x * 0.31 + (c.z * 0.23).sin() * 2.0).sin() + (c.z * 0.37 + c.x * 0.11).cos();
    if n > 0.2 { p.top2 } else { p.top }
}

/// A tube along z through `sections` (z, centre y, half width, half height),
/// closed at both ends.
fn loft(out: &mut Vec<Face>, x0: f32, sections: &[(f32, f32, f32, f32)], sides: usize, paint: Paint, glass: Option<(f32, f32)>) {
    let ring = |s: &(f32, f32, f32, f32), k: usize| {
        let a = k as f32 / sides as f32 * std::f32::consts::TAU;
        v3(x0 + s.2 * a.cos(), s.1 + s.3 * a.sin(), s.0)
    };
    for w in sections.windows(2) {
        let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
        for k in 0..sides {
            let (p0, p1, q0, q1) = (ring(a, k), ring(a, k + 1), ring(b, k), ring(b, k + 1));
            let c = (p0 + q1) * 0.5;
            let up = (k as f32 + 0.5) / sides as f32 * std::f32::consts::TAU;
            let top = up.sin() > -0.15;
            let mut col = if top { camo(paint, c) } else { paint.under };
            if let Some((z0, z1)) = glass
                && c.z > z0
                && c.z < z1
                && (top || z1 > 5.0)
            {
                col = paint.glass;
            }
            out.push(([p0, q0, q1], col));
            out.push(([p0, q1, p1], col));
        }
    }
    for s in [sections.first(), sections.last()].into_iter().flatten() {
        let c = v3(x0, s.1, s.0);
        for k in 0..sides {
            out.push(([c, ring(s, k), ring(s, k + 1)], paint.under));
        }
    }
}

/// A flying surface from `root` to `tip` (both sides when `mirror`):
/// `chord(f)` gives (leading z, trailing z) at 0..1 of the span, `y(f)` its
/// height, `th` its thickness. `vertical`: a fin (span up y).
#[allow(clippy::too_many_arguments)]
fn surface(
    out: &mut Vec<Face>,
    root: f32,
    tip: f32,
    chord: &dyn Fn(f32) -> (f32, f32),
    y: &dyn Fn(f32) -> f32,
    th: f32,
    paint: Paint,
    mirror: bool,
    vertical: bool,
) {
    let n = 8;
    for side in [1.0f32, -1.0] {
        if side < 0.0 && !mirror {
            break;
        }
        let at = |f: f32, part: usize| -> V3 {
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
            if vertical { v3(h, s, z) } else { v3(s * side, y(f) + h, z) }
        };
        for i in 0..n {
            let (f0, f1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            for (a, b, top) in [(0, 1, true), (1, 2, true), (2, 3, false), (3, 0, false)] {
                let (p0, p1, q0, q1) = (at(f0, a), at(f0, b), at(f1, a), at(f1, b));
                let c = (p0 + q1) * 0.5;
                let col = if top || vertical { camo(paint, c) } else { paint.under };
                out.push(([p0, p1, q1], col));
                out.push(([p0, q1, q0], col));
            }
        }
        let (a, b, c, d) = (at(1.0, 0), at(1.0, 1), at(1.0, 2), at(1.0, 3));
        out.push(([a, b, c], paint.under));
        out.push(([a, c, d], paint.under));
    }
}

fn ellip(root_le: f32, root_te: f32, f: f32) -> (f32, f32) {
    let k = (1.0 - f * f).max(0.0).sqrt().max(0.12);
    let mid = root_le * 0.25 + root_te * 0.75;
    (mid + (root_le - mid) * k, mid + (root_te - mid) * k)
}

fn taper(root: (f32, f32), tip: (f32, f32), f: f32) -> (f32, f32) {
    let k = if f > 0.93 { 1.0 - (f - 0.93) * 6.0 } else { 1.0 };
    let le = root.0 + (tip.0 - root.0) * f;
    let te = root.1 + (tip.1 - root.1) * f;
    let mid = (le + te) * 0.5;
    (mid + (le - mid) * k, mid + (te - mid) * k)
}

pub fn spitfire() -> Kind {
    let p = RAF;
    let mut f = Vec::new();
    loft(
        &mut f,
        0.0,
        &[
            (-5.3, 0.25, 0.06, 0.12),
            (-4.2, 0.2, 0.22, 0.38),
            (-2.0, 0.1, 0.42, 0.62),
            (0.0, 0.05, 0.5, 0.72),
            (2.0, 0.0, 0.48, 0.62),
            (3.4, 0.05, 0.36, 0.42),
            (3.95, 0.05, 0.12, 0.12),
        ],
        8,
        p,
        None,
    );
    loft(&mut f, 0.0, &[(-1.6, 0.55, 0.05, 0.05), (-0.9, 0.62, 0.26, 0.3), (0.2, 0.6, 0.28, 0.32), (0.7, 0.5, 0.2, 0.1)], 6, p, Some((-2.0, 5.5)));
    surface(&mut f, 0.4, 5.6, &|t| ellip(1.6, -0.9, t), &|t| -0.45 + t * 0.55, 0.14, p, true, false);
    surface(&mut f, 0.1, 1.65, &|t| ellip(-4.2, -5.25, t), &|_| 0.2, 0.05, p, true, false);
    surface(&mut f, 0.2, 1.7, &|t| ellip(-4.0, -5.35, t), &|_| 0.0, 0.06, p, false, true);
    Kind { faces: f, props: vec![v3(0.0, 0.05, 4.0)], prop_r: 1.6, blades: 3, paint: p, guns: vec![v3(-2.6, -0.3, 1.4), v3(2.6, -0.3, 1.4)], span: 11.2 }
}

pub fn hurricane() -> Kind {
    let p = RAF;
    let mut f = Vec::new();
    loft(
        &mut f,
        0.0,
        &[
            (-5.8, 0.4, 0.06, 0.15),
            (-4.6, 0.3, 0.25, 0.5),
            (-2.0, 0.15, 0.5, 0.8),
            (0.0, 0.05, 0.56, 0.85),
            (2.2, 0.0, 0.5, 0.65),
            (3.6, 0.05, 0.38, 0.42),
            (4.1, 0.05, 0.12, 0.12),
        ],
        8,
        p,
        None,
    );
    loft(&mut f, 0.0, &[(-1.4, 0.75, 0.05, 0.05), (-0.6, 0.78, 0.28, 0.3), (0.4, 0.75, 0.3, 0.3), (0.9, 0.6, 0.2, 0.1)], 6, p, Some((-2.0, 5.5)));
    surface(&mut f, 0.4, 6.1, &|t| taper((1.6, -1.1), (0.6, -0.5), t), &|t| -0.55 + t * 0.6, 0.18, p, true, false);
    surface(&mut f, 0.1, 1.8, &|t| taper((-4.4, -5.6), (-4.9, -5.5), t), &|_| 0.35, 0.05, p, true, false);
    surface(&mut f, 0.3, 1.9, &|t| taper((-4.2, -5.85), (-5.0, -5.7), t), &|_| 0.0, 0.06, p, false, true);
    Kind { faces: f, props: vec![v3(0.0, 0.05, 4.15)], prop_r: 1.7, blades: 3, paint: p, guns: vec![v3(-2.4, -0.4, 1.2), v3(2.4, -0.4, 1.2)], span: 12.2 }
}

pub fn heinkel() -> Kind {
    let p = LUFTWAFFE;
    let mut f = Vec::new();
    loft(
        &mut f,
        0.0,
        &[
            (-8.6, 0.4, 0.08, 0.2),
            (-7.0, 0.3, 0.35, 0.55),
            (-2.0, 0.0, 0.85, 1.05),
            (3.0, 0.0, 0.9, 1.05),
            (6.5, -0.1, 0.8, 0.85),
            (7.6, -0.15, 0.45, 0.5),
            (8.0, -0.15, 0.1, 0.1),
        ],
        10,
        p,
        Some((6.0, 9.0)),
    );
    surface(&mut f, 0.7, 11.3, &|t| taper((4.0, -0.8), (1.4, -0.3), t), &|t| -0.35 + t * 0.7, 0.32, p, true, false);
    surface(&mut f, 0.2, 3.9, &|t| ellip(-6.6, -8.3, t), &|_| 0.35, 0.08, p, true, false);
    surface(&mut f, 0.6, 3.1, &|t| ellip(-6.4, -8.6, t), &|_| 0.0, 0.1, p, false, true);
    let mut props = Vec::new();
    for x in [-3.9f32, 3.9] {
        loft(&mut f, x, &[(-1.8, -0.15, 0.1, 0.1), (-0.5, -0.1, 0.45, 0.5), (2.6, -0.05, 0.55, 0.6), (3.6, -0.05, 0.3, 0.3), (3.9, -0.05, 0.08, 0.08)], 8, p, None);
        props.push(v3(x, -0.05, 3.95));
    }
    Kind { faces: f, props, prop_r: 1.65, blades: 3, paint: p, guns: vec![v3(0.0, 0.9, -1.0), v3(0.0, -0.1, 7.9)], span: 22.6 }
}

/// A night bomber's paint: dark upper surfaces, black undersides.
pub const NIGHT: Paint = Paint {
    top: 0x2E3226,
    top2: 0x3A3226,
    under: 0x4A4A4A,
    glass: 0x506070,
    prop: 0x101010,
    spinner: 0x181818,
};

pub fn fortress(silver: bool) -> Kind {
    heavy(if silver { SILVER } else { USAAF })
}

/// A four-engined heavy bomber in `p`.
pub fn heavy(p: Paint) -> Kind {
    let mut f = Vec::new();
    loft(
        &mut f,
        0.0,
        &[
            (-11.0, 0.7, 0.15, 0.3),
            (-8.0, 0.4, 0.6, 0.8),
            (-3.0, 0.1, 1.1, 1.3),
            (4.0, 0.0, 1.2, 1.35),
            (8.5, -0.1, 1.0, 1.05),
            (10.8, -0.2, 0.65, 0.65),
            (11.5, -0.2, 0.15, 0.15),
        ],
        10,
        p,
        Some((9.8, 12.0)),
    );
    loft(&mut f, 0.0, &[(5.2, 1.0, 0.1, 0.1), (5.8, 1.25, 0.6, 0.35), (7.2, 1.1, 0.6, 0.3), (7.8, 0.9, 0.2, 0.1)], 6, p, Some((5.0, 5.5)));
    surface(&mut f, 1.0, 15.8, &|t| taper((5.4, -0.6), (2.4, 0.4), t), &|t| -0.5 + t * 0.9, 0.42, p, true, false);
    surface(&mut f, 0.3, 6.7, &|t| taper((-7.6, -10.6), (-9.8, -10.9), t), &|_| 0.4, 0.12, p, true, false);
    surface(&mut f, 0.9, 5.6, &|t| taper((-4.0, -11.2), (-9.2, -11.0), t), &|_| 0.0, 0.14, p, false, true);
    let mut props = Vec::new();
    for x in [-7.4f32, -3.3, 3.3, 7.4] {
        let y = -0.5 + (x.abs() - 1.0) / 14.8 * 0.9 - 0.1;
        loft(&mut f, x, &[(-1.2, y, 0.1, 0.1), (0.5, y, 0.55, 0.55), (4.6, y, 0.65, 0.65), (5.5, y, 0.4, 0.4), (5.9, y, 0.08, 0.08)], 8, p, None);
        props.push(v3(x, y, 5.95));
    }
    Kind { faces: f, props, prop_r: 1.75, blades: 3, paint: p, guns: vec![v3(0.0, 1.3, 6.5), v3(0.0, -1.3, 1.0), v3(0.6, 0.0, -11.0)], span: 31.6 }
}

/// Where an aircraft is and how it sits.
#[derive(Clone, Copy)]
pub struct Pose {
    pub pos: V3,
    pub right: V3,
    pub up: V3,
    pub fwd: V3,
    pub vel: V3,
    /// Lift over weight.
    pub load: f32,
}

impl Pose {
    pub fn at(&self, l: V3) -> V3 {
        self.pos + self.right * l.x + self.up * l.y + self.fwd * l.z
    }
    pub fn dir(&self, l: V3) -> V3 {
        self.right * l.x + self.up * l.y + self.fwd * l.z
    }
}

/// The pose along a path at `t`: facing along the path, its wings banked
/// so the lift carries the turn (and gravity), as a real aircraft does.
pub fn pose(path: &dyn Fn(f32) -> V3, t: f32) -> Pose {
    let h = 0.08;
    let (a, b, c) = (path(t - h), path(t), path(t + h));
    let vel = (c - a) * (0.5 / h);
    let acc = (c - b * 2.0 + a) * (1.0 / (h * h));
    let fwd = vel.normalize_or_zero();
    let lift = acc + v3(0.0, 9.81, 0.0);
    // Banked so the lift carries the turn: the sideways pull over gravity
    // (never rolled over by a push into a dive).
    let flat = v3(0.0, 1.0, 0.0) - fwd * fwd.y;
    let level = if flat.length() < 1e-3 { v3(1.0, 0.0, 0.0) } else { flat.normalize_or_zero() };
    let side = level.cross(fwd).normalize_or_zero();
    let pull = acc.dot(side);
    let up = (level * (9.81 + acc.dot(level)).max(4.0) + side * pull).normalize_or_zero();
    let right = up.cross(fwd).normalize_or_zero();
    Pose { pos: b, right, up, fwd, vel, load: lift.length() / 9.81 }
}

/// Catmull-Rom through `pts`, one knot every `step` seconds from `t0`.
pub fn spline(pts: &[V3], t0: f32, step: f32, t: f32) -> V3 {
    let n = pts.len();
    if n < 2 {
        return pts.first().copied().unwrap_or(v3(0.0, 0.0, 0.0));
    }
    let u = ((t - t0) / step).clamp(0.0, (n - 1) as f32 - 1e-4);
    let i = u.floor() as usize;
    let f = u - i as f32;
    let g = |k: isize| -> V3 {
        let k = (i as isize + k).clamp(0, n as isize - 1) as usize;
        pts.get(k).copied().unwrap_or(v3(0.0, 0.0, 0.0))
    };
    let (p0, p1, p2, p3) = (g(-1), g(0), g(1), g(2));
    let (f2, f3) = (f * f, f * f * f);
    (p1 * 2.0 + (p2 - p0) * f + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * f2 + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * f3) * 0.5
}

/// The light the CPU lights faces with (linear).
#[derive(Clone, Copy)]
pub struct Sun {
    pub dir: V3,
    pub col: [f32; 3],
    pub sky: [f32; 3],
    pub ground: [f32; 3],
}

fn lin(c: u32) -> [f32; 3] {
    let f = |v: u32| ((v & 255) as f32 / 255.0).powf(2.2);
    [f(c >> 16), f(c >> 8), f(c)]
}

fn enc(c: [f32; 3]) -> (f32, f32, f32) {
    let f = |v: f32| v.max(0.0).powf(1.0 / 2.2) * 255.0;
    (f(c[0]), f(c[1]), f(c[2]))
}

fn lit(shot: &mut Shot, p: [V3; 3], col: u32, sun: &Sun, eye: V3) {
    let [a, b, c] = p;
    let mut n = (b - a).cross(c - a);
    if n.length() < 1e-9 {
        return;
    }
    n = n.normalize_or_zero();
    if n.dot(eye - a) < 0.0 {
        n = -n;
    }
    let d = n.dot(sun.dir).max(0.0);
    let s = n.y * 0.5 + 0.5;
    let base = lin(col);
    let l = |i: usize| {
        let sc = sun.col.get(i).copied().unwrap_or(1.0);
        let sk = sun.sky.get(i).copied().unwrap_or(0.3) * s + sun.ground.get(i).copied().unwrap_or(0.1) * (1.0 - s);
        base.get(i).copied().unwrap_or(0.5) * (sc * d + sk)
    };
    let c3 = enc([l(0), l(1), l(2)]);
    for q in p {
        shot.tris.push(Vert::new(q, c3, 1.0));
    }
}

/// Pushes `kind` at `pose` into `shot`, propellers turned for `t`.
pub fn draw(shot: &mut Shot, kind: &Kind, pose: &Pose, sun: &Sun, eye: V3, t: f32, spin: f32) {
    let far = (pose.pos - eye).length();
    // Beyond a few kilometres an aircraft is a few pixels: skip the props.
    for (p, col) in &kind.faces {
        lit(shot, [pose.at(p[0]), pose.at(p[1]), pose.at(p[2])], *col, sun, eye);
    }
    if far > 2500.0 {
        return;
    }
    for (k, hub) in kind.props.iter().enumerate() {
        let a0 = t * 47.0 * spin + k as f32 * 1.3;
        let c = pose.at(*hub);
        lit(shot, [c + pose.dir(v3(0.15, 0.0, 0.0)), c + pose.dir(v3(-0.15, 0.0, 0.0)), c + pose.dir(v3(0.0, 0.0, 0.6))], kind.paint.spinner, sun, eye);
        for b in 0..kind.blades {
            let a = a0 + b as f32 * std::f32::consts::TAU / kind.blades as f32;
            let (s, co) = a.sin_cos();
            let out = pose.dir(v3(co, s, 0.0));
            let side = pose.dir(v3(-s, co, 0.0));
            let tip = c + out * kind.prop_r;
            let w = kind.prop_r * 0.09;
            lit(shot, [c + side * w, c - side * w, tip + side * w * 0.6], kind.paint.prop, sun, eye);
            lit(shot, [c - side * w, tip - side * w * 0.6, tip + side * w * 0.6], kind.paint.prop, sun, eye);
        }
    }
}
