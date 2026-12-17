//! Scene 02 (fourier): every closed drawing is a sum of circles. The drawing
//! is a machine: three meshing gears and a crank handle, the outline of the
//! union of their shapes, traced as a level set and sampled by arc length at
//! M points z_j. Its discrete Fourier transform gives c_k = (1/M) sum z_j
//! e^(-2 pi i k j / M), and z(phi) = sum c_k e^(i k phi): a chain of circles,
//! each of radius |c_k| turning k times a loop, largest first. Terms are
//! added one by one, then faster; the pen at the chain's end traces the
//! partial sum, which closes on the outline.
//!
//! Parseval: the mean square distance between the partial sum and the
//! drawing is the sum of |c_k|^2 over the terms left out. That is the loss.
//!
//! data: [0..301) |c_k| / max for k = -150..=150; [301..602) each k's rank
//! (the order it is added in; k = 0, the centre, is -1).
//! metrics: loss the RMS distance of the partial sum from the drawing
//! (relative to the drawing's RMS radius), accuracy the share of the energy
//! captured, step the terms, event a pulse on each new term, extra [terms,
//! pen phase, 0, 0].

use std::f64::consts::TAU;
use std::sync::OnceLock;

/// Samples of the outline, the frequencies kept (-K..=K) and the terms.
pub const M: usize = 2048;
pub const K: i32 = 150;
pub const TERMS: usize = 300;
/// Seconds a loop of the pen.
const LOOP: f32 = 4.0;

type C = (f64, f64);

fn gear(p: C, c: C, r: f64, n: f64, amp: f64, phase: f64) -> f64 {
    let q = (p.0 - c.0, p.1 - c.1);
    let th = q.1.atan2(q.0);
    let tooth = (3.0 * (n * th + phase).sin()).tanh() / 3f64.tanh();
    (q.0 * q.0 + q.1 * q.1).sqrt() - (r + amp * tooth)
}

fn smin(a: f64, b: f64, k: f64) -> f64 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

fn capsule(p: C, a: C, b: C, r: f64) -> f64 {
    let pa = (p.0 - a.0, p.1 - a.1);
    let ba = (b.0 - a.0, b.1 - a.1);
    let h = ((pa.0 * ba.0 + pa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1)).clamp(0.0, 1.0);
    let d = (pa.0 - ba.0 * h, pa.1 - ba.1 * h);
    (d.0 * d.0 + d.1 * d.1).sqrt() - r
}

/// The machine: gear A (14 teeth), B (8) meshing with it, C (6) with B, and
/// a crank handle on A. Negative inside.
pub fn machine(p: C) -> f64 {
    let pitch = 0.62 * TAU / 14.0;
    let (ra, na) = (0.62, 14.0);
    let (rb, nb) = (pitch * 8.0 / TAU, 8.0);
    let (rc, nc) = (pitch * 6.0 / TAU, 6.0);
    let amp = 0.055;
    let ca = (-0.55, -0.05);
    let al = 25f64.to_radians();
    let cb = (ca.0 + (ra + rb) * al.cos(), ca.1 + (ra + rb) * al.sin());
    let pa = std::f64::consts::FRAC_PI_2 - na * al;
    let pb = -std::f64::consts::FRAC_PI_2 - nb * (al + std::f64::consts::PI);
    // C where B has a tooth, near -40 degrees from B
    let m = ((nb * (-40f64).to_radians() + pb - std::f64::consts::FRAC_PI_2) / TAU).round();
    let be = (std::f64::consts::FRAC_PI_2 - pb + TAU * m) / nb;
    let cc = (cb.0 + (rb + rc) * be.cos(), cb.1 + (rb + rc) * be.sin());
    let pc = -std::f64::consts::FRAC_PI_2 - nc * (be + std::f64::consts::PI);
    let g = smin(gear(p, ca, ra, na, amp, pa), gear(p, cb, rb, nb, amp, pb), 0.02);
    let g = smin(g, gear(p, cc, rc, nc, amp, pc), 0.02);
    let h = (ca.0 + 1.05 * 215f64.to_radians().cos(), ca.1 + 1.05 * 215f64.to_radians().sin());
    let arm = capsule(p, ca, h, 0.06).min((((p.0 - h.0).powi(2) + (p.1 - h.1).powi(2)).sqrt()) - 0.13);
    smin(g, arm, 0.05)
}

fn grad(p: C) -> C {
    let e = 1e-5;
    ((machine((p.0 + e, p.1)) - machine((p.0 - e, p.1))) / (2.0 * e), (machine((p.0, p.1 + e)) - machine((p.0, p.1 - e))) / (2.0 * e))
}

fn project(mut p: C) -> C {
    for _ in 0..3 {
        let f = machine(p);
        let g = grad(p);
        let gg = (g.0 * g.0 + g.1 * g.1).max(1e-9);
        p = (p.0 - f * g.0 / gg, p.1 - f * g.1 / gg);
    }
    p
}

/// The outline, traced counterclockwise along the level set and sampled
/// at M points by arc length, centred and scaled to 2.6 tall.
pub fn outline() -> Vec<C> {
    // the first crossing straight up from gear A's centre
    let ca = (-0.55, -0.05);
    let (mut lo, mut hi) = (0.2, 0.2);
    while machine((ca.0, ca.1 + hi)) < 0.0 && hi < 3.0 {
        lo = hi;
        hi += 0.05;
    }
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if machine((ca.0, ca.1 + mid)) < 0.0 { lo = mid } else { hi = mid }
    }
    let start = project((ca.0, ca.1 + lo));
    let h = 0.0025;
    let mut pts = vec![start];
    let mut p = start;
    for i in 0..40000 {
        let g = grad(p);
        let gl = (g.0 * g.0 + g.1 * g.1).sqrt().max(1e-9);
        p = project((p.0 - g.1 / gl * h, p.1 + g.0 / gl * h));
        if i > 100 && ((p.0 - start.0).powi(2) + (p.1 - start.1).powi(2)).sqrt() < h * 1.1 {
            break;
        }
        pts.push(p);
    }
    pts.push(start);
    // by arc length
    let mut acc = vec![0.0];
    for w in pts.windows(2) {
        if let [a, b] = w {
            let last = acc.last().copied().unwrap_or(0.0);
            acc.push(last + ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt());
        }
    }
    let total = acc.last().copied().unwrap_or(1.0);
    let mut out = Vec::with_capacity(M);
    let mut j = 0;
    for s in 0..M {
        let want = total * s as f64 / M as f64;
        while j + 2 < acc.len() && acc.get(j + 1).copied().unwrap_or(total) < want {
            j += 1;
        }
        let (a0, a1) = (acc.get(j).copied().unwrap_or(0.0), acc.get(j + 1).copied().unwrap_or(total));
        let (p0, p1) = (pts.get(j).copied().unwrap_or(start), pts.get(j + 1).copied().unwrap_or(start));
        let f = if a1 > a0 { (want - a0) / (a1 - a0) } else { 0.0 };
        out.push((p0.0 + (p1.0 - p0.0) * f, p0.1 + (p1.1 - p0.1) * f));
    }
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in &out {
        x0 = x0.min(p.0);
        x1 = x1.max(p.0);
        y0 = y0.min(p.1);
        y1 = y1.max(p.1);
    }
    let s = 2.6 / (y1 - y0);
    let c = (0.5 * (x0 + x1), 0.5 * (y0 + y1));
    out.iter().map(|p| ((p.0 - c.0) * s, (p.1 - c.1) * s)).collect()
}

/// One term: frequency and coefficient.
#[derive(Clone, Copy, Debug)]
pub struct Term {
    pub k: i32,
    pub c: C,
}

pub struct Spectrum {
    pub outline: Vec<C>,
    /// c_0, the centre.
    pub centre: C,
    /// The other terms, largest first.
    pub terms: Vec<Term>,
    /// Sum of |c_k|^2 over all k != 0 (Parseval: the drawing's energy about
    /// its centre).
    pub energy: f64,
}

fn dft(z: &[C], k: i32) -> C {
    let (mut re, mut im) = (0.0, 0.0);
    let n = z.len() as f64;
    for (j, p) in z.iter().enumerate() {
        let a = -TAU * k as f64 * j as f64 / n;
        let (s, c) = a.sin_cos();
        re += p.0 * c - p.1 * s;
        im += p.0 * s + p.1 * c;
    }
    (re / n, im / n)
}

/// The machine's spectrum, computed once.
pub fn spectrum() -> &'static Spectrum {
    static S: OnceLock<Spectrum> = OnceLock::new();
    S.get_or_init(|| {
        let outline = outline();
        let centre = dft(&outline, 0);
        let mut terms: Vec<Term> = (-K..=K).filter(|k| *k != 0).map(|k| Term { k, c: dft(&outline, k) }).collect();
        terms.sort_by(|a, b| (b.c.0.hypot(b.c.1)).total_cmp(&a.c.0.hypot(a.c.1)));
        let energy = outline.iter().map(|p| (p.0 - centre.0).powi(2) + (p.1 - centre.1).powi(2)).sum::<f64>() / outline.len() as f64;
        Spectrum { outline, centre, terms, energy }
    })
}

/// How many terms at second t of a shot len long: none for a moment, one a
/// beat to fifteen, then faster to all of them by 70%.
pub fn terms_at(t: f32, len: f32) -> f32 {
    let k = t / len.max(1.0);
    let t0 = 0.05 * len;
    if t < t0 {
        return 0.0;
    }
    let slow = ((t - t0) / 0.5 + 1.0).min(15.0);
    let k1 = t0 / len + 14.0 * 0.5 / len;
    if k < k1 {
        return slow.floor();
    }
    let f = ((k - k1) / (0.7 - k1)).clamp(0.0, 1.0);
    (15.0 * (TERMS as f32 / 15.0).powf(f)).floor().min(TERMS as f32)
}

pub fn phase(t: f32) -> f64 {
    TAU * (t / LOOP) as f64
}

/// The partial sum of the first n terms at phase phi, and every circle's
/// centre on the way (n + 1 points from the centre).
pub fn chain(n: usize, phi: f64) -> Vec<C> {
    let s = spectrum();
    let mut p = s.centre;
    let mut out = vec![p];
    for t in s.terms.iter().take(n) {
        let (sn, cs) = (t.k as f64 * phi).sin_cos();
        p = (p.0 + t.c.0 * cs - t.c.1 * sn, p.1 + t.c.0 * sn + t.c.1 * cs);
        out.push(p);
    }
    out
}

/// Parseval: the energy left out by the first n terms, relative.
pub fn residual(n: usize) -> f64 {
    let s = spectrum();
    let kept: f64 = s.terms.iter().take(n).map(|t| t.c.0 * t.c.0 + t.c.1 * t.c.1).sum();
    ((s.energy - kept).max(0.0) / s.energy).sqrt()
}

pub struct Fourier {
    t: f32,
    len: f32,
}

impl super::Sim for Fourier {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        self.len = len;
    }

    fn data(&self, out: &mut [f32]) {
        let s = spectrum();
        let top = s.terms.first().map_or(1.0, |t| t.c.0.hypot(t.c.1));
        for (rank, t) in s.terms.iter().enumerate() {
            let i = (t.k + K) as usize;
            if let Some(o) = out.get_mut(i) {
                *o = (t.c.0.hypot(t.c.1) / top) as f32;
            }
            if let Some(o) = out.get_mut(301 + i) {
                *o = rank as f32;
            }
        }
        if let Some(o) = out.get_mut(301 + K as usize) {
            *o = -1.0;
        }
    }

    fn metrics(&self) -> super::Metrics {
        metrics(self.t, self.len)
    }
}

pub fn metrics(t: f32, len: f32) -> super::Metrics {
    let n = terms_at(t, len);
    let r = residual(n as usize) as f32;
    // the pulse: since the last term came
    let mut back = 0.0;
    while back < 0.5 && terms_at(t - back, len) == n {
        back += 0.02;
    }
    super::Metrics {
        loss: r,
        accuracy: 1.0 - r * r,
        step: n,
        event: if n > 0.0 { (1.0 - back * 4.0).max(0.0) } else { 0.0 },
        extra: [n, (phase(t) % TAU) as f32, 0.0, 0.0],
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Fourier { t: 0.0, len: 20.0 })
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    use super::*;

    #[test]
    fn the_circles_converge_on_the_machine() {
        let s = spectrum();
        assert_eq!(s.outline.len(), M);
        assert_eq!(s.terms.len(), 2 * K as usize);
        // the outline is a closed curve: no jump between neighbours
        let step = s.outline.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).fold(0.0, f64::max);
        let close = (s.outline[0].0 - s.outline[M - 1].0).hypot(s.outline[0].1 - s.outline[M - 1].1);
        assert!(step < 0.01 && close < 0.01, "{step} {close}");
        // Parseval: the sum of the partial sum's squared error over the
        // samples equals the energy left out, and it only falls
        let n = 40;
        let mut err = 0.0;
        for (j, z) in s.outline.iter().enumerate() {
            let p = *chain(n, TAU * j as f64 / M as f64).last().unwrap_or(&(0.0, 0.0));
            err += (p.0 - z.0).powi(2) + (p.1 - z.1).powi(2);
        }
        let rel = (err / M as f64 / s.energy).sqrt();
        assert!((rel - residual(n)).abs() < 1e-6, "{rel} {}", residual(n));
        let mut last = 1.0;
        for n in [1, 5, 20, 80, 300] {
            let r = residual(n);
            assert!(r <= last);
            last = r;
        }
        assert!(residual(300) < 0.02, "{}", residual(300));
        // the sim: terms grow and the loss falls; deterministic
        let mut a = Fourier { t: 0.0, len: 20.0 };
        a.step_to(3.0, 20.0);
        let early = a.metrics();
        a.step_to(18.0, 20.0);
        let late = a.metrics();
        assert!(late.step == TERMS as f32 && early.step >= 1.0 && early.step < 10.0, "{} {}", early.step, late.step);
        assert!(late.loss < early.loss);
        let mut b = Fourier { t: 0.0, len: 20.0 };
        b.step_to(18.0, 20.0);
        assert_eq!(b.metrics(), late);
    }
}

// ---------- the GPU: the trace, the circles and the arms, splatted ----------
//
// gstate: [0..8) camera (eye xyz, fov, at xyz, 0); [8..16) terms, fade of
// the chain, phase, the pen (x, y), 0...; [16..16+2*(TERMS+1)) the chain's centres; from IMG
// a PWxPH picture, three u32 channels a pixel (1/4096): the circles, the
// pen's trace, the ghost of the drawing.

use crate::sets::ki::compute::{self, Compute};

pub const IMG: u32 = 1024;
pub const PW: u32 = 1280;
pub const PH: u32 = 720;
pub const TRACE: u32 = 16384;

const SPLAT: &str = r#"
const IMG: u32 = 1024u;
const PW: u32 = 1280u;
const PH: u32 = 720u;
const TRACE: u32 = 16384u;
const M: u32 = 2048u;

@group(0) @binding(0) var<storage, read_write> st: array<atomic<u32>>;
// the terms: k, re, im, 0 each (largest first); then the outline, x y each
@group(0) @binding(1) var<storage, read_write> co: array<vec4<f32>>;
fn touch() { _ = atomicLoad(&st[0]); _ = co[0]; }
fn sf(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&st[i])); }

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < PW * PH * 3u) { atomicStore(&st[IMG + i], 0u); }
}

struct Cam { eye: vec3<f32>, fw: vec3<f32>, rt: vec3<f32>, up: vec3<f32>, f: f32 };
fn cam() -> Cam {
    let eye = vec3<f32>(sf(0u), sf(1u), sf(2u));
    let at = vec3<f32>(sf(4u), sf(5u), sf(6u));
    let fw = normalize(at - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    return Cam(eye, fw, rt, up, 0.5 / tan(sf(3u) * 0.5));
}
// a point of the plane z = 0 in picture pixels (x, y), and its scale (px a unit)
fn proj(c: Cam, q: vec2<f32>) -> vec3<f32> {
    let p = vec3<f32>(q, 0.0) - c.eye;
    let z = max(dot(p, c.fw), 1e-3);
    let uv = vec2<f32>(dot(p, c.rt), dot(p, c.up)) * c.f / z;
    return vec3<f32>(uv.x * f32(PH) + 0.5 * f32(PW), -uv.y * f32(PH) + 0.5 * f32(PH), c.f * f32(PH) / z);
}
fn put(x: i32, y: i32, ch: u32, v: f32) {
    if (x < 0 || y < 0 || x >= i32(PW) || y >= i32(PH) || v <= 0.0) { return; }
    atomicAdd(&st[IMG + (u32(y) * PW + u32(x)) * 3u + ch], u32(min(v, 64.0) * 4096.0));
}
// a point spread over the four pixels round it
fn dot4(px: vec2<f32>, ch: u32, v: f32) {
    if (px.x < -2.0 || px.y < -2.0 || px.x > f32(PW) + 2.0 || px.y > f32(PH) + 2.0) { return; }
    let q = px - 0.5;
    let fl = floor(q);
    let fr = q - fl;
    let x = i32(fl.x);
    let y = i32(fl.y);
    put(x, y, ch, v * (1.0 - fr.x) * (1.0 - fr.y));
    put(x + 1, y, ch, v * fr.x * (1.0 - fr.y));
    put(x, y + 1, ch, v * (1.0 - fr.x) * fr.y);
    put(x + 1, y + 1, ch, v * fr.x * fr.y);
}

// The partial sum of the first n terms at phi, and its derivative in phi.
fn partial(n: u32, phi: f32) -> vec4<f32> {
    var p = vec2<f32>(sf(16u), sf(17u));
    var d = vec2<f32>(0.0);
    for (var m = 0u; m < n; m++) {
        let t = co[m];
        let a = t.x * phi;
        let cs = cos(a);
        let sn = sin(a);
        let z = vec2<f32>(t.y * cs - t.z * sn, t.y * sn + t.z * cs);
        p += z;
        d += t.x * vec2<f32>(-z.y, z.x);
    }
    return vec4<f32>(p, d);
}

// The pen's trace: the partial sum over the whole loop, brightest just
// behind the pen; and the drawing's ghost.
@compute @workgroup_size(256)
fn trace(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let j = id.x;
    if (j >= TRACE) { return; }
    let c = cam();
    let n = u32(sf(8u));
    let now = sf(10u);
    let dphi = 6.2831853 / f32(TRACE);
    let phi = dphi * f32(j);
    let z = partial(n, phi);
    // this sample's piece of the curve: from half a step before to half after
    let pa = proj(c, z.xy - z.zw * dphi * 0.5);
    let pb = proj(c, z.xy + z.zw * dphi * 0.5);
    let len = length(pb.xy - pa.xy);
    // how far behind the pen, 0..1 of a loop
    let behind = fract((now - phi) / 6.2831853);
    let w = select(0.0, 1.0, n > 0u) * (0.3 + 1.7 * pow(1.0 - behind, 3.0));
    // pieces longer than a pixel are drawn as several points
    let k = clamp(u32(ceil(len)), 1u, 32u);
    for (var i = 0u; i < k; i++) {
        let f = (f32(i) + 0.5) / f32(k);
        dot4(mix(pa.xy, pb.xy, f), 1u, w * len / f32(k));
    }
    if (j < M) {
        let a = proj(c, co[512u + j].xy);
        let b = proj(c, co[512u + (j + 1u) % M].xy);
        let l2 = length(b.xy - a.xy);
        let k2 = min(u32(ceil(l2)), 32u);
        for (var i = 0u; i < k2; i++) {
            dot4(mix(a.xy, b.xy, (f32(i) + 0.5) / f32(k2)), 2u, l2 / f32(k2));
        }
    }
}

// The circles and the arms between their centres: 512 threads a term.
@compute @workgroup_size(256)
fn circles(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let m = id.x / 512u;
    let s = id.x % 512u;
    let n = u32(sf(8u));
    if (m >= n) { return; }
    let fade = sf(9u);
    let c = cam();
    let a = vec2<f32>(sf(16u + m * 2u), sf(17u + m * 2u));
    let b = vec2<f32>(sf(18u + m * 2u), sf(19u + m * 2u));
    let r = length(co[m].yz);
    let pc = proj(c, a);
    let rpx = r * pc.z;
    // dimmer down the chain, and when there are hundreds
    let w = fade * (0.55 / (1.0 + f32(m) * 0.02));
    if (s < 448u) {
        // the circle: up to 448 arcs, each drawn as points a pixel apart
        let arcs = clamp(u32(6.2831853 * rpx / 4.0), 1u, 448u);
        if (s >= arcs) { return; }
        let th0 = 6.2831853 * f32(s) / f32(arcs);
        let th1 = 6.2831853 * f32(s + 1u) / f32(arcs);
        let q0 = proj(c, a + r * vec2<f32>(cos(th0), sin(th0))).xy;
        let q1 = proj(c, a + r * vec2<f32>(cos(th1), sin(th1))).xy;
        let l = length(q1 - q0);
        let k = clamp(u32(ceil(l)), 1u, 48u);
        for (var i = 0u; i < k; i++) {
            dot4(mix(q0, q1, (f32(i) + 0.5) / f32(k)), 0u, w * 0.8 * l / f32(k));
        }
    } else {
        // the arm: the radius from centre to centre, in 64 pieces
        let pb = proj(c, b).xy;
        let i = s - 448u;
        let q0 = mix(pc.xy, pb, f32(i) / 64.0);
        let q1 = mix(pc.xy, pb, f32(i + 1u) / 64.0);
        let l = length(q1 - q0);
        let k = clamp(u32(ceil(l)), 1u, 64u);
        for (var j = 0u; j < k; j++) {
            dot4(mix(q0, q1, (f32(j) + 0.5) / f32(k)), 0u, w * 1.4 * l / f32(k));
        }
    }
}
"#;

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

#[derive(Default)]
pub struct Epicycles {
    res: Option<Res>,
}

fn bind(gpu: &gpu::Gpu, p: &wgpu::ComputePipeline, bufs: &[&wgpu::Buffer]) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> =
        bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("mathe fourier"), layout: &p.get_bind_group_layout(0), entries: &entries })
}

fn ease(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// The camera: the whole drawing; into the pen as the terms run to the
/// hundreds; back out to the finished drawing. And how much the chain shows.
pub fn camera(t: f32, len: f32, pen: (f64, f64)) -> ([f32; 8], f32) {
    let k = (t / len.max(1.0)).clamp(0.0, 1.0);
    let dive = ease(0.5, 0.64, k) * (1.0 - ease(0.8, 0.92, k));
    let wide = [0.0f32, -0.25, 4.6];
    let near = [pen.0 as f32, pen.1 as f32, 0.55];
    let l = |a: f32, b: f32| a + (b - a) * dive;
    let drift = 0.05 * (t * 0.3).sin() * (1.0 - dive);
    let eye = [l(wide[0], near[0]) + drift, l(wide[1], near[1]), l(wide[2], near[2])];
    let fade = 1.0 - 0.85 * ease(0.86, 0.97, k);
    ([eye[0], eye[1], eye[2], 1.0, eye[0] - drift, eye[1], 0.0, 0.0], fade)
}

impl Compute for Epicycles {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let s = spectrum();
        let state = compute::storage(gpu, "fourier state", (IMG + PW * PH * 3) as usize);
        let co = compute::storage(gpu, "fourier terms", (512 + M) * 4);
        let mut buf = vec![0.0f32; (512 + M) * 4];
        for (i, t) in s.terms.iter().enumerate() {
            if let Some(o) = buf.get_mut(i * 4..i * 4 + 3) {
                o.copy_from_slice(&[t.k as f32, t.c.0 as f32, t.c.1 as f32]);
            }
        }
        for (j, p) in s.outline.iter().enumerate() {
            if let Some(o) = buf.get_mut((512 + j) * 4..(512 + j) * 4 + 2) {
                o.copy_from_slice(&[p.0 as f32, p.1 as f32]);
            }
        }
        gpu.queue.write_buffer(&co, 0, bytemuck::cast_slice(&buf));
        let metrics = compute::storage(gpu, "fourier metrics", 8);
        let mut pipes = Vec::new();
        for e in ["clear", "trace", "circles"] {
            let p = compute::pipeline(gpu, "mathe fourier", SPLAT, e);
            let g = bind(gpu, &p, &[&state, &co]);
            pipes.push((p, g));
        }
        self.res = Some(Res { state, metrics, pipes });
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        let n = terms_at(t, len) as usize;
        let phi = phase(t);
        let ch = chain(n, phi);
        let pen = ch.last().copied().unwrap_or((0.0, 0.0));
        let (cam, fade) = camera(t, len, pen);
        let mut head = vec![0.0f32; 16 + 2 * (TERMS + 1)];
        if let Some(s) = head.get_mut(..8) {
            s.copy_from_slice(&cam);
        }
        if let Some(s) = head.get_mut(8..13) {
            s.copy_from_slice(&[n as f32, fade, (phi % std::f64::consts::TAU) as f32, pen.0 as f32, pen.1 as f32]);
        }
        for (i, p) in ch.iter().enumerate() {
            if let Some(o) = head.get_mut(16 + i * 2..18 + i * 2) {
                o.copy_from_slice(&[p.0 as f32, p.1 as f32]);
            }
        }
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&head));
        let m = metrics(t, len);
        gpu.queue.write_buffer(&r.metrics, 0, bytemuck::cast_slice(&[m.loss, m.accuracy, m.step, m.event, m.extra[0], m.extra[1], pen.0 as f32, pen.1 as f32]));
        let groups = [PW * PH * 3 / 256 + 1, TRACE / 256, (n as u32 * 512).div_ceil(256).max(1)];
        for ((p, g), k) in r.pipes.iter().zip(groups) {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("mathe fourier"), timestamp_writes: None });
            pass.set_pipeline(p);
            pass.set_bind_group(0, g, &[]);
            pass.dispatch_workgroups(k, 1, 1);
        }
    }

    fn state(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.state,
            None => unreachable_state(),
        }
    }

    fn metrics(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.metrics,
            None => unreachable_state(),
        }
    }
}

/// state() and metrics() are only asked for after open() made them.
fn unreachable_state() -> ! {
    std::process::abort()
}

/// The circles turn on the GPU; the Sim above is the score's stand-in.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Epicycles::default()))
}
