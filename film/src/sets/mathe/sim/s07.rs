//! Scene 07 (knoten): knots as glowing tubes, drawn by scene 06's splatter.
//! The unknot first, put through Reidemeister's moves (a curl, R1, and two
//! strands pushed across each other, R2), then spanned by its disc; then
//! the trefoil, the figure-eight knot and the (2,5) torus knot. The torus
//! knots are the links of z^p = w^2 on the 3-sphere, seen by stereographic
//! projection, and their Seifert surfaces are Milnor's fibres, the points
//! where arg(z^p - w^2) is one angle: turning the angle, the fibres sweep
//! round the knot like the pages of a book.
//!
//! The crossings are counted for real: the knot's diagram as the camera
//! sees it (segments of the projected curve that cross), and the crossing
//! number as the fewest crossings over many directions.
//! data: [0] crossings in view, then [x, y, z] of each crossing's upper
//! strand from 4 (at most 40).
//! metrics: loss the crossings in view beyond the knot's crossing number
//! (what a Reidemeister move could still undo), accuracy how far through
//! the four knots, step the crossings in view, event a pulse when that
//! count changes or a knot begins, extra [crossing number, stage, stage
//! progress, fibre angle].

use crate::sets::ki::compute::Compute;
use std::f32::consts::{PI, TAU};

/// Where the four knots start, as fractions of the shot.
const STAGES: [f32; 4] = [0.0, 0.3, 0.53, 0.76];
/// Points along a knot for counting crossings.
const SAMPLES: usize = 192;
const MAX_X: usize = 40;

type V3 = [f32; 3];

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn bump(a: f32, b: f32, x: f32) -> f32 {
    let m = (a + b) * 0.5;
    ss(a, a + (m - a) * 0.6, x) * (1.0 - ss(b - (b - m) * 0.6, b, x))
}

/// The stage, its progress 0..1 and the shot's.
pub fn stage(t: f32, len: f32) -> (usize, f32, f32) {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let k = STAGES.iter().rposition(|a| s >= *a).unwrap_or(0);
    let a = STAGES.get(k).copied().unwrap_or(0.0);
    let b = STAGES.get(k + 1).copied().unwrap_or(1.0);
    (k, (s - a) / (b - a), s)
}

/// The knot's parameters at a moment: kind, R1 and R2 amounts or (p, q,
/// eta0), and the fibre's angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knot {
    pub kind: u32,
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub theta: f32,
}

/// The torus knot z^p = w^q on the 3-sphere lies where cos^p = sin^q.
pub fn eta0(p: f32, q: f32) -> f32 {
    let (mut lo, mut hi) = (0.0f32, PI * 0.5);
    for _ in 0..40 {
        let m = (lo + hi) * 0.5;
        if m.cos().powf(p) > m.sin().powf(q) {
            lo = m;
        } else {
            hi = m;
        }
    }
    (lo + hi) * 0.5
}

pub fn knot(t: f32, len: f32) -> Knot {
    let (k, p, _) = stage(t, len);
    match k {
        0 => Knot { kind: 0, a: bump(0.05, 0.42, p), b: bump(0.45, 0.82, p), c: 0.0, theta: 0.0 },
        1 => Knot { kind: 1, a: 3.0, b: 2.0, c: eta0(3.0, 2.0), theta: PI + 1.1 * (p * TAU * 0.75).sin() },
        2 => Knot { kind: 2, a: 0.0, b: 0.0, c: 0.0, theta: 0.0 },
        _ => Knot { kind: 1, a: 5.0, b: 2.0, c: eta0(5.0, 2.0), theta: PI + 1.0 * (p * TAU * 0.6).sin() },
    }
}

/// The 3-sphere point (cos e cos a, cos e sin a, sin e cos b, sin e sin b)
/// projected stereographically, the torus's axis made vertical.
pub fn stereo(e: f32, a: f32, b: f32) -> V3 {
    let (x1, x2) = (e.cos() * a.cos(), e.cos() * a.sin());
    let (x3, x4) = (e.sin() * b.cos(), e.sin() * b.sin());
    let k = 0.75 / (1.0 - x4).max(1e-4);
    [x1 * k, x3 * k, x2 * k]
}

/// The knot's curve at phi in 0..2pi.
pub fn curve(k: &Knot, phi: f32) -> V3 {
    match k.kind {
        0 => {
            // the unknot: a circle, with a curl (R1) near phi = 0 and two
            // strands pushed across each other (R2) at x = 0
            let (s, c) = phi.sin_cos();
            let mut p = [c * 1.1, 0.0, s * 1.1];
            let w = 0.95;
            let d = (phi + PI).rem_euclid(TAU) - PI;
            if d.abs() < w {
                let sg = (d / w + 1.0) * 0.5;
                let r = k.a * 0.5;
                let tan = r * (TAU * sg).sin();
                let out = r * (1.0 - (TAU * sg).cos());
                // along the circle's tangent and outward where the curl is
                p[0] += out;
                p[2] += tan;
                p[1] += 0.22 * k.a * (TAU * sg).sin();
            }
            let g = (-(c * c) / 0.09).exp();
            p[2] -= s.signum() * k.b * 1.7 * g;
            p[1] += s * k.b * 0.25 * g;
            p
        }
        1 => {
            let (pp, qq, e) = (k.a, k.b, k.c);
            stereo(e, qq * phi, pp * phi)
        }
        _ => {
            // the figure-eight knot
            let r = 2.0 + (2.0 * phi).cos();
            [0.42 * r * (3.0 * phi).cos(), 0.42 * (4.0 * phi).sin(), 0.42 * r * (3.0 * phi).sin()]
        }
    }
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-9);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// The crossings of the knot's diagram seen from `eye` looking at `at`
/// (perspective, or along `at - eye` if `eye` is None): each crossing's
/// upper strand in 3D.
pub fn crossings(k: &Knot, eye: Option<V3>, at: V3, dir: V3) -> Vec<V3> {
    let fw = match eye {
        Some(e) => norm(sub(at, e)),
        None => norm(dir),
    };
    let helper = if fw[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let rt = norm(cross(fw, helper));
    let up = cross(rt, fw);
    let pts: Vec<V3> = (0..SAMPLES).map(|i| curve(k, i as f32 / SAMPLES as f32 * TAU)).collect();
    let flat: Vec<([f32; 2], f32)> = pts
        .iter()
        .map(|p| match eye {
            Some(e) => {
                let q = sub(*p, e);
                let z = dot(q, fw).max(1e-3);
                ([dot(q, rt) / z, dot(q, up) / z], z)
            }
            None => ([dot(*p, rt), dot(*p, up)], -dot(*p, fw)),
        })
        .collect();
    let n = flat.len();
    let mut out = Vec::new();
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (Some(a0), Some(a1), Some(b0), Some(b1)) = (flat.get(i), flat.get((i + 1) % n), flat.get(j), flat.get((j + 1) % n)) else { continue };
            let r = [a1.0[0] - a0.0[0], a1.0[1] - a0.0[1]];
            let s = [b1.0[0] - b0.0[0], b1.0[1] - b0.0[1]];
            let den = r[0] * s[1] - r[1] * s[0];
            if den.abs() < 1e-12 {
                continue;
            }
            let q = [b0.0[0] - a0.0[0], b0.0[1] - a0.0[1]];
            let ta = (q[0] * s[1] - q[1] * s[0]) / den;
            let tb = (q[0] * r[1] - q[1] * r[0]) / den;
            if (0.0..1.0).contains(&ta) && (0.0..1.0).contains(&tb) {
                let za = a0.1 + (a1.1 - a0.1) * ta;
                let zb = b0.1 + (b1.1 - b0.1) * tb;
                let (p0, p1, f) = if za < zb { (i, (i + 1) % n, ta) } else { (j, (j + 1) % n, tb) };
                if let (Some(x), Some(y)) = (pts.get(p0), pts.get(p1)) {
                    out.push([x[0] + (y[0] - x[0]) * f, x[1] + (y[1] - x[1]) * f, x[2] + (y[2] - x[2]) * f]);
                }
            }
        }
    }
    out
}

/// The fewest crossings over many directions of view: the crossing
/// number, for the knots shown here (whose least diagrams are projections).
pub fn crossing_number(k: &Knot) -> usize {
    let mut best = usize::MAX;
    for i in 0..60 {
        // a Fibonacci half-sphere of directions
        let y = 1.0 - (i as f32 + 0.5) / 60.0;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let a = i as f32 * 2.39996;
        let d = [r * a.cos(), -y, r * a.sin()];
        best = best.min(crossings(k, None, [0.0; 3], d).len());
    }
    best
}

/// The camera: eye, fov, at.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let (k, p, _) = stage(t, len);
    let a = 0.4 + p * 1.3 + k as f32 * 1.7;
    // high above at the start of each knot (its least diagram), lower later
    let el = match k {
        0 => 1.15 - 0.15 * ss(0.85, 1.0, p),
        _ => 1.2 - 0.75 * ss(0.15, 0.8, p),
    };
    let r = match k {
        0 => 3.6,
        1 => 4.4,
        2 => 3.8,
        _ => 4.8,
    };
    let eye = [r * el.cos() * a.cos(), r * el.sin(), r * el.cos() * a.sin()];
    let at_y = if k == 0 { 0.0 } else { 0.1 };
    [eye[0], eye[1], eye[2], 0.9, 0.0, at_y, 0.0, 0.0]
}

pub struct Knots {
    t: f32,
    len: f32,
    seen: Vec<V3>,
    number: usize,
    number_of: Option<Knot>,
    /// When the crossings in view last changed, and how many.
    changed: f32,
    count: usize,
}

impl Knots {
    fn fresh() -> Knots {
        Knots { t: 0.0, len: 20.0, seen: Vec::new(), number: 0, number_of: None, changed: 0.0, count: 0 }
    }
}

impl super::Sim for Knots {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Knots::fresh();
        }
        self.t = t;
        self.len = len;
        let k = knot(t, len);
        let cam = camera(t, len);
        self.seen = crossings(&k, Some([cam[0], cam[1], cam[2]]), [cam[4], cam[5], cam[6]], [0.0; 3]);
        if self.seen.len() != self.count {
            self.count = self.seen.len();
            self.changed = t;
        }
        // the crossing number: of each torus knot and the figure-eight once,
        // of the unknot's moving diagram live
        let again = match self.number_of {
            Some(o) => o.kind == 0 || o.kind != k.kind || o.a != k.a,
            None => true,
        };
        if again {
            self.number = if k.kind == 0 { 0 } else { crossing_number(&k) };
            self.number_of = Some(k);
        }
    }

    fn data(&self, out: &mut [f32]) {
        if let Some(c) = out.first_mut() {
            *c = self.seen.len().min(MAX_X) as f32;
        }
        for (i, p) in self.seen.iter().take(MAX_X).enumerate() {
            if let Some(s) = out.get_mut(4 + i * 3..7 + i * 3) {
                s.copy_from_slice(p);
            }
        }
    }

    fn metrics(&self) -> super::Metrics {
        let (k, p, s) = stage(self.t, self.len);
        let kn = knot(self.t, self.len);
        let start = STAGES.get(k).copied().unwrap_or(0.0) * self.len;
        let since = (self.t - self.changed.max(start)).max(0.0);
        let extra = self.seen.len().saturating_sub(self.number);
        super::Metrics {
            loss: extra as f32,
            accuracy: s,
            step: self.seen.len() as f32,
            event: (1.0 - since * 2.0).max(0.0),
            extra: [self.number as f32, k as f32, p, kn.theta],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Knots::fresh())
}

/// The header for the splatter: camera, the knot, its surfaces.
fn head(t: f32, len: f32) -> [f32; 64] {
    let mut h = [0.0f32; 64];
    h[..8].copy_from_slice(&camera(t, len));
    let (k, p, _) = stage(t, len);
    let kn = knot(t, len);
    h[8] = kn.kind as f32;
    h[9] = kn.a;
    h[10] = kn.b;
    h[11] = kn.c;
    h[12] = kn.theta;
    h[13] = t;
    h[14] = k as f32;
    let fade = ss(0.0, 0.1, p) * if k == 3 { 1.0 } else { 1.0 - ss(0.9, 1.0, p) };
    // the surface: the unknot's disc after its moves, the fibres from a third in
    let sheet = match k {
        0 => ss(0.84, 0.92, p),
        2 => 0.0,
        _ => ss(0.25, 0.45, p),
    } * fade;
    let bands = if kn.kind == 1 { 2.0 * kn.a } else { 1.0 };
    let surfs = [[0.0, 2048.0, 40.0, 2.0], [1.0, 512.0, 1024.0 * bands.min(6.0) / 2.0, 0.0], [0.0; 4], [0.0; 4]];
    let vis = [fade, sheet, 0.0, 0.0];
    for (j, (s, v)) in surfs.iter().zip(vis).enumerate() {
        let on = if v > 0.0 { *s } else { [0.0; 4] };
        if let Some(dst) = h.get_mut(48 + j * 4..52 + j * 4) {
            dst.copy_from_slice(&on);
        }
        if let Some(dst) = h.get_mut(40 + j) {
            *dst = v;
        }
    }
    // the fibre as a net of its lines: eta every 1/14, the angle every 1/10 of a band
    h[34] = 14.0;
    h[35] = bands * 10.0;
    h
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(super::s06::Splat::new(include_str!("s07_surf.wgsl"), head, new())))
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_crossing_numbers_come_out_right() {
        let knot = |kind: u32, p: f32| super::Knot { kind, a: p, b: 2.0, c: super::eta0(p, 2.0), theta: 0.0 };
        assert_eq!(super::crossing_number(&knot(1, 3.0)), 3, "trefoil");
        assert_eq!(super::crossing_number(&knot(1, 5.0)), 5, "cinquefoil");
        assert_eq!(super::crossing_number(&knot(2, 0.0)), 4, "figure-eight");
        let plain = super::Knot { kind: 0, a: 0.0, b: 0.0, c: 0.0, theta: 0.0 };
        assert_eq!(super::crossing_number(&plain), 0, "unknot");
        // a curl adds a crossing to the diagram from above
        let curl = super::Knot { a: 1.0, ..plain };
        assert_eq!(super::crossings(&curl, None, [0.0; 3], [0.0, -1.0, 0.0]).len(), 1, "R1");
        let pushed = super::Knot { b: 1.0, ..plain };
        assert_eq!(super::crossings(&pushed, None, [0.0; 3], [0.0, -1.0, 0.0]).len(), 2, "R2");
    }

    #[test]
    fn the_sim_is_deterministic_and_runs_through_the_knots() {
        let mut a = super::new();
        a.step_to(3.0, 20.0);
        a.step_to(18.0, 20.0);
        let m = a.metrics();
        assert_eq!(m.extra[0], 5.0);
        assert!(m.accuracy > 0.85);
        let mut b = super::new();
        b.step_to(18.0, 20.0);
        assert_eq!(b.metrics().extra, m.extra);
    }

    #[test]
    fn the_surfaces_compile() {
        if let Err(e) = gpu::wgsl::check(&super::super::s06::splat_src(include_str!("s07_surf.wgsl"))) {
            panic!("{e}");
        }
    }
}
