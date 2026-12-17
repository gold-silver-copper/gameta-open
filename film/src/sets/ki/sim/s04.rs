//! Scene 04 (kmeans): k-means on a million stars from 24 hidden
//! galaxies (spirals and ellipticals), k = 24, on the GPU. k-means++ picks
//! the seeds (each a star drawn in proportion to its squared distance from
//! the seeds before it, greedily as scikit-learn does: the best of five
//! such draws); the seeds light one by one in a white field; the
//! first assignment floods it with colour, a front from every seed meeting
//! its neighbours' on the borders between the clusters; then Lloyd's
//! iterations move each centroid to the mean of its stars until they sit
//! in the galaxies' cores. The camera flies from the whole field down past
//! three galaxies and out again.
//!
//! The CPU [`KMeans`] runs the same algorithm on the same galaxies with
//! fewer stars on the same clock: the score's stand-in and the tests'.
//!
//! metrics: loss the mean squared distance of a star to its nearest
//! centroid (while the seeds light: to its nearest seed lit so far),
//! accuracy the purity against the hidden galaxies, step the iteration,
//! event a pulse on it, extra [fraction that changed cluster, centroid
//! travel, iteration, glide].

use std::sync::OnceLock;

use seed::Rng;

use crate::sets::ki::compute::{self, Compute};

pub const K: usize = 24;
pub const GALAXIES: usize = 24;
/// Stars on the GPU.
pub const GPU_N: u32 = 4096 * 256;
/// Stars in the CPU stand-in.
pub const CPU_N: usize = 6000;
/// Candidates for each k-means++ seed after the first (scikit-learn's 2 + ln K).
const CAND: usize = 5;

type V3 = [f32; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: V3) -> V3 {
    mul(a, 1.0 / dot(a, a).sqrt().max(1e-6))
}
fn d2(a: V3, b: V3) -> f32 {
    let d = sub(a, b);
    dot(d, d)
}
fn mix(a: V3, b: V3, t: f32) -> V3 {
    add(a, mul(sub(b, a), t))
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn gauss(r: &mut Rng) -> f32 {
    let u1 = r.unit().max(1e-6);
    let u2 = r.unit();
    (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos()
}

/// One hidden galaxy: a spiral (arms logarithmic, `twist` how tightly
/// wound) or an elliptical (`flat` its squash along the normal).
#[derive(Clone, Copy, Debug)]
pub struct Galaxy {
    pub c: V3,
    pub r: f32,
    pub n: V3,
    pub spiral: bool,
    pub ax: V3,
    pub arms: f32,
    pub twist: f32,
    pub phase: f32,
    pub flat: f32,
    /// The share of the stars that are this galaxy's.
    pub weight: f32,
}

impl Galaxy {
    /// Its 16 floats for the GPU; the last is the first star that is its.
    fn pack(&self, start: f32) -> [f32; 16] {
        let (c, n, a) = (self.c, self.n, self.ax);
        [c[0], c[1], c[2], self.r, n[0], n[1], n[2], if self.spiral { 0.0 } else { 1.0 }, a[0], a[1], a[2], self.arms, self.twist, self.phase, self.flat, start]
    }

    /// A star of this galaxy and which part of it (0 core, 1 arm, 2 disk, 3 halo),
    /// drawn as the GPU's init draws them.
    fn star(&self, rng: &mut Rng) -> (V3, u32) {
        let r = self.r;
        let az = cross(self.n, self.ax);
        let u = rng.unit();
        let halo = |rng: &mut Rng| {
            let d = norm([gauss(rng), gauss(rng) * 0.75, gauss(rng)]);
            (mul(d, r * (0.4 + 4.6 * rng.unit().powf(1.7))), 3)
        };
        let (p, part) = if self.spiral {
            if u < 0.12 {
                ([gauss(rng) * r * 0.2, gauss(rng) * r * 0.11, gauss(rng) * r * 0.2], 0)
            } else if u < 0.84 {
                let rr = r * (0.12 + (-(rng.unit().max(1e-4)).ln() * 0.6).min(3.2));
                let (th, part) = if rng.unit() < 0.74 {
                    let arm = (rng.unit() * self.arms).floor();
                    (self.phase + arm * std::f32::consts::TAU / self.arms + (rr / r + 0.15).ln() * self.twist + gauss(rng) * (0.1 + 0.07 * rr / r), 1)
                } else {
                    (rng.unit() * std::f32::consts::TAU, 2)
                };
                ([th.cos() * rr, gauss(rng) * r * 0.045 * (1.0 + rr / r), th.sin() * rr], part)
            } else {
                halo(rng)
            }
        } else if u < 0.86 {
            let s = r * 0.38 * (0.3 + 1.4 * rng.unit() * rng.unit());
            ([gauss(rng) * s, gauss(rng) * s * self.flat, gauss(rng) * s], 0)
        } else {
            halo(rng)
        };
        (add(self.c, add(add(mul(self.ax, p[0]), mul(self.n, p[1])), mul(az, p[2]))), part)
    }
}

/// The 24 hidden galaxies: two thirds spirals, the rest ellipticals,
/// scattered through a flattened field 150 across, none crowding another.
pub fn galaxies() -> &'static [Galaxy] {
    static G: OnceLock<Vec<Galaxy>> = OnceLock::new();
    G.get_or_init(|| {
        let mut rng = Rng::new(0x6b6d_6561_6e73_2b2b);
        let mut out: Vec<Galaxy> = Vec::with_capacity(GALAXIES);
        for k in 0..GALAXIES {
            let spiral = k % 3 != 2;
            // the first three are the group the camera passes through: a
            // grand spiral, a second spiral and an elliptical
            let r = match k {
                0 => 9.5,
                1 => 7.0,
                2 => 5.5,
                _ if spiral => rng.range(4.0, 7.5),
                _ => rng.range(3.5, 6.0),
            };
            let mut c = [0.0; 3];
            for tries in 0..400 {
                c = match k {
                    0 => [4.0, 0.0, -6.0],
                    1 => [34.0, 7.0, 14.0],
                    2 => [28.0, 2.0, 41.0],
                    _ => [rng.range(-72.0, 72.0), rng.range(-16.0, 16.0), rng.range(-60.0, 60.0)],
                };
                let room = if tries < 300 { 1.0 } else { 0.7 };
                let ok = out.iter().all(|g| d2(g.c, c).sqrt() > (g.r + r) * 2.1 * room) && (c[0] / 72.0).powi(2) + (c[2] / 60.0).powi(2) < 1.0;
                if ok {
                    break;
                }
            }
            let n = norm([rng.range(-0.6, 0.6), 1.0, rng.range(-0.6, 0.6)]);
            let ax = norm(cross(n, [0.3, 0.1, 1.0]));
            out.push(Galaxy {
                c,
                r,
                n,
                spiral,
                ax,
                arms: if k == 0 { 2.0 } else { 2.0 + (rng.unit() * 2.0).floor() },
                twist: rng.range(2.2, 3.6),
                phase: rng.range(0.0, std::f32::consts::TAU),
                flat: rng.range(0.45, 0.9),
                weight: r.powf(1.4),
            });
        }
        let sum: f32 = out.iter().map(|g| g.weight).sum();
        for g in &mut out {
            g.weight /= sum;
        }
        out
    })
}

/// The shot's clock, from its length: when the seeds light, when the
/// first assignment floods the field and how long its front runs, the
/// time between Lloyd iterations and when they stop.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub seeds: (f32, f32),
    pub flood: f32,
    pub flood_len: f32,
    pub gap: f32,
    pub end: f32,
}

/// How far the flood's front runs: past the farthest star of any cluster.
const FLOOD_R: f32 = 70.0;

pub fn plan(len: f32) -> Plan {
    let len = len.max(4.0);
    Plan { seeds: (0.05 * len, 0.17 * len), flood: 0.2 * len, flood_len: 0.15 * len, gap: (len / 30.0).max(0.3), end: 0.84 * len }
}

impl Plan {
    /// When iteration `i` (1 based) assigns and updates.
    fn at(&self, i: u32) -> f32 {
        if i <= 1 { self.flood } else { self.flood + 0.75 * self.flood_len + (i - 1) as f32 * self.gap }
    }

    /// The iterations done by `t`.
    pub fn iterations(&self, t: f32) -> u32 {
        if t < self.flood {
            return 0;
        }
        let mut i = 1;
        while self.at(i + 1) <= t && self.at(i + 1) <= self.end {
            i += 1;
        }
        i
    }

    /// The seeds lit by `t`, 0..=K (a fraction: the next igniting).
    pub fn lit(&self, t: f32) -> f32 {
        ((t - self.seeds.0) / (self.seeds.1 - self.seeds.0) * (K as f32 - 1.0) + 1.0).clamp(0.0, K as f32)
    }

    /// The flood's front: how far it has run from each seed.
    fn front(&self, t: f32) -> f32 {
        let u = (t - self.flood) / self.flood_len;
        if u >= 1.0 {
            1e6
        } else {
            FLOOD_R * u.clamp(0.0, 1.0).powf(1.6)
        }
    }

    /// How far into iteration `i`: the colours' change and the centroids' glide, 0..1.
    fn phase(&self, i: u32, t: f32) -> (f32, f32) {
        if i == 0 {
            return (1.0, 0.0);
        }
        let start = if i == 1 { self.flood + 0.75 * self.flood_len } else { self.at(i) };
        let fade = ((t - self.at(i)) / (0.4 * self.gap)).clamp(0.0, 1.0);
        let g = ((t - start) / (0.85 * self.gap)).clamp(0.0, 1.0);
        (fade, g * g * (3.0 - 2.0 * g))
    }
}

/// Catmull-Rom through keys (time, point) at time `s`.
fn spline(keys: &[(f32, V3)], s: f32) -> V3 {
    let n = keys.len();
    let i = keys.iter().rposition(|k| k.0 <= s).unwrap_or(0).min(n.saturating_sub(2));
    let at = |j: isize| keys.get(j.clamp(0, n as isize - 1) as usize).map_or([0.0; 3], |k| k.1);
    let (t0, t1) = (keys.get(i).map_or(0.0, |k| k.0), keys.get(i + 1).map_or(1.0, |k| k.0));
    let u = ((s - t0) / (t1 - t0).max(1e-6)).clamp(0.0, 1.0);
    let i = i as isize;
    let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
    let (u2, u3) = (u * u, u * u * u);
    let w = [-0.5 * u3 + u2 - 0.5 * u, 1.5 * u3 - 2.5 * u2 + 1.0, -1.5 * u3 + 2.0 * u2 + 0.5 * u, 0.5 * u3 - 0.5 * u2];
    let mut o = [0.0; 3];
    for (p, w) in [p0, p1, p2, p3].iter().zip(w) {
        o = add(o, mul(*p, w));
    }
    o
}

/// The camera's eye and where it looks, each keyed by the shot's fraction.
type Keys = (Vec<(f32, V3)>, Vec<(f32, V3)>);

/// The camera's keys (eye, at): high over the white field for the
/// seeding, closer for the flood, down over the arms of the grand spiral,
/// past a second spiral and an elliptical, and back out over the whole.
fn keys() -> &'static Keys {
    static KEYS: OnceLock<Keys> = OnceLock::new();
    KEYS.get_or_init(|| {
        let gs = galaxies();
        let f = mul(gs.iter().fold([0.0; 3], |a, g| add(a, g.c)), 1.0 / gs.len().max(1) as f32);
        // galaxies() always makes the group first; without it the camera holds over the field
        let [a, b, c, ..] = gs else { return (vec![(0.0, [0.0, 60.0, 150.0])], vec![(0.0, f)]) };
        let up = |g: &Galaxy| if g.n[1] < 0.0 { mul(g.n, -1.0) } else { g.n };
        let side = |g: &Galaxy, toward: V3| {
            let d = sub(toward, g.c);
            norm(sub(d, mul(up(g), dot(d, up(g)))))
        };
        let ring = |a: f32, r: f32, y: f32| add(f, [a.sin() * r, y, a.cos() * r]);
        let e0 = ring(0.9, 170.0, 78.0);
        let e1 = ring(1.25, 118.0, 46.0);
        let sa = side(a, e1);
        let sb = side(b, a.c);
        let sc = side(c, b.c);
        let e2 = add(a.c, add(mul(up(a), a.r * 2.4), mul(sa, a.r * 3.6)));
        let e3 = add(a.c, add(mul(up(a), a.r * 0.75), mul(norm(cross(up(a), sa)), a.r * 1.1)));
        let e4 = add(b.c, add(mul(up(b), b.r * 1.6), mul(sb, b.r * 2.4)));
        let e5 = add(c.c, add(mul(up(c), c.r * 0.9), mul(sc, c.r * 2.1)));
        let e6 = ring(2.3, 112.0, 40.0);
        let e7 = ring(2.6, 140.0, 58.0);
        // the flood is watched from a slow push in, the grand spiral ahead
        let ef = mix(e1, e2, 0.3);
        let eye = vec![(0.0, e0), (0.17, e1), (0.27, ef), (0.36, e2), (0.46, e3), (0.565, e4), (0.665, e5), (0.82, e6), (1.0, e7)];
        let lift = add(f, [0.0, 8.0, 0.0]);
        let at = vec![(0.0, lift), (0.17, lift), (0.27, mix(f, a.c, 0.5)), (0.36, a.c), (0.46, mix(a.c, b.c, 0.35)), (0.565, b.c), (0.665, c.c), (0.82, f), (1.0, f)];
        (eye, at)
    })
}

/// The camera at `t` of a shot `len` long: eye, fov, at, and a free slot
/// (the frame count goes there).
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let (eye, at) = keys();
    let e = spline(eye, s);
    let a = spline(at, s);
    let close = smooth(0.3, 0.42, s) * (1.0 - smooth(0.68, 0.8, s));
    [e[0], e[1], e[2], 0.95 + 0.25 * close, a[0], a[1], a[2], 0.0]
}

// ---------- the CPU stand-in ----------

pub struct KMeans {
    pts: Vec<V3>,
    truth: Vec<usize>,
    label: Vec<usize>,
    cent: Vec<V3>,
    /// The loss k-means++ reached with 1..=K seeds.
    seed_loss: Vec<f32>,
    iter: u32,
    changed: f32,
    moved: f32,
    loss: f32,
    purity: f32,
    t: f32,
    len: f32,
}

impl KMeans {
    fn fresh() -> KMeans {
        let gs = galaxies();
        let mut rng = Rng::new(0x04);
        let mut pts = Vec::with_capacity(CPU_N);
        let mut truth = Vec::with_capacity(CPU_N);
        for i in 0..CPU_N {
            // galaxies in proportion to their weight, in order
            let u = (i as f32 + 0.5) / CPU_N as f32;
            let mut acc = 0.0;
            let mut g = gs.len().saturating_sub(1);
            for (j, gal) in gs.iter().enumerate() {
                acc += gal.weight;
                if u < acc {
                    g = j;
                    break;
                }
            }
            if let Some(gal) = gs.get(g) {
                pts.push(gal.star(&mut rng).0);
                truth.push(g);
            }
        }
        // k-means++: the first seed at random, each next drawn by d^2
        let mut cent = Vec::with_capacity(K);
        let mut best = vec![f32::MAX; pts.len()];
        let mut seed_loss = Vec::with_capacity(K);
        let mut pick = rng.below(pts.len());
        for _ in 0..K {
            let c = pts.get(pick).copied().unwrap_or_default();
            cent.push(c);
            for (b, p) in best.iter_mut().zip(&pts) {
                *b = b.min(d2(*p, c));
            }
            let total: f32 = best.iter().sum();
            seed_loss.push(total / pts.len().max(1) as f32);
            // greedy: of CAND draws by d^2, the one that leaves the least loss
            let mut low = f32::MAX;
            for _ in 0..CAND {
                let cand = rng.weighted(&best).unwrap_or(0);
                let q = pts.get(cand).copied().unwrap_or_default();
                let loss: f32 = best.iter().zip(&pts).map(|(b, p)| b.min(d2(*p, q))).sum();
                if loss < low {
                    low = loss;
                    pick = cand;
                }
            }
        }
        let n = pts.len();
        let loss = seed_loss.first().copied().unwrap_or(0.0);
        KMeans { pts, truth, label: vec![usize::MAX; n], cent, seed_loss, iter: 0, changed: 1.0, moved: 0.0, loss, purity: 0.0, t: 0.0, len: 15.0 }
    }

    /// One Lloyd iteration: assign, then every centroid to its mean.
    fn iterate(&mut self) {
        let mut changed = 0;
        let mut loss = 0.0;
        for (p, l) in self.pts.iter().zip(self.label.iter_mut()) {
            let (k, d) = self.cent.iter().enumerate().map(|(k, c)| (k, d2(*p, *c))).fold((0, f32::MAX), |a, b| if b.1 < a.1 { b } else { a });
            if *l != k {
                changed += 1;
            }
            *l = k;
            loss += d;
        }
        let mut sum = vec![[0.0f32; 3]; K];
        let mut cnt = vec![0usize; K];
        let mut votes = vec![[0usize; GALAXIES]; K];
        for ((p, l), t) in self.pts.iter().zip(&self.label).zip(&self.truth) {
            if let (Some(s), Some(c), Some(v)) = (sum.get_mut(*l), cnt.get_mut(*l), votes.get_mut(*l)) {
                *s = add(*s, *p);
                *c += 1;
                if let Some(v) = v.get_mut(*t) {
                    *v += 1;
                }
            }
        }
        let mut moved = 0.0;
        for ((c, s), n) in self.cent.iter_mut().zip(sum).zip(cnt) {
            if n > 0 {
                let m = mul(s, 1.0 / n as f32);
                moved += d2(*c, m).sqrt();
                *c = m;
            }
        }
        let n = self.pts.len().max(1) as f32;
        self.purity = votes.iter().map(|v| v.iter().max().copied().unwrap_or(0)).sum::<usize>() as f32 / n;
        self.loss = loss / n;
        self.changed = changed as f32 / n;
        self.moved = moved;
        self.iter += 1;
    }
}

impl super::Sim for KMeans {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t || len != self.len {
            *self = KMeans::fresh();
            self.len = len;
        }
        self.t = t;
        let want = plan(len).iterations(t);
        while self.iter < want {
            self.iterate();
        }
        if self.iter == 0 {
            let lit = plan(len).lit(t);
            self.loss = self.seed_loss.get((lit - 1.0).clamp(0.0, K as f32 - 1.0) as usize).copied().unwrap_or(0.0);
        }
    }

    fn data(&self, _out: &mut [f32]) {}

    fn metrics(&self) -> super::Metrics {
        let p = plan(self.len);
        let (fade, glide) = p.phase(self.iter, self.t);
        super::Metrics {
            loss: self.loss,
            accuracy: self.purity,
            step: self.iter as f32,
            event: if self.iter == 0 { 0.0 } else { 1.0 - fade },
            extra: [self.changed, self.moved, self.iter as f32, glide],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(KMeans::fresh())
}

// ---------- the GPU: a million stars ----------
//
// gstate: [0..8) the camera (eye xyz, fov, at xyz, frame); [8..16) the clock
// (the flood's front, its width, the colours' change 0..1, the centroids'
// glide 0..1, seeds lit, iteration, event, assigned yet); from CEN the
// centroids, 8 floats each (now xyz, count, before xyz, moved); from
// SEEDLOSS the loss with 1..=K seeds; from TR each centroid's last TRAIL
// positions (4 floats each); from IMG the picture, PW x PH x 3 u32 (fixed
// point, 1/262144), then the glow, GW x GH x 3 (its 8 x 8 blocks' mean).

pub const PW: u32 = 1536;
pub const PH: u32 = 720;
pub const GW: u32 = 192;
pub const GH: u32 = 90;
pub const CEN: u32 = 16;
pub const SEEDLOSS: u32 = 208;
pub const TRAIL: u32 = 16;
pub const TR: u32 = 240;
pub const IMG: u32 = 2048;

/// The constants and hashes both compute shaders share (scene_04.wgsl has its own copy of `pal`).
fn common() -> String {
    format!(
        "const N: u32 = {GPU_N}u;\nconst K: u32 = {K}u;\nconst GAL: u32 = {GALAXIES}u;\nconst NWG: u32 = {}u;\nconst PW: u32 = {PW}u;\nconst PH: u32 = {PH}u;\nconst GW: u32 = {GW}u;\nconst GH: u32 = {GH}u;\nconst CEN: u32 = {CEN}u;\nconst SEEDLOSS: u32 = {SEEDLOSS}u;\nconst TRAIL: u32 = {TRAIL}u;\nconst TR: u32 = {TR}u;\nconst IMG: u32 = {IMG}u;\n{}",
        GPU_N / 256,
        r#"
fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return f32(pcg(pcg(a) ^ (b * 0x9e3779b9u)) >> 8u) / 16777216.0; }
fn gau(a: u32, b: u32) -> f32 {
    let u1 = max(rnd(a, b), 1e-6);
    let u2 = rnd(a, b + 7919u);
    return sqrt(-2.0 * log(u1)) * cos(6.2831853 * u2);
}
fn pal(k: u32) -> vec3<f32> {
    let h = fract(f32(k) * 0.61803 + 0.05);
    let c = clamp(abs(fract(h + vec3<f32>(0.0, 0.6667, 0.3333)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
    return mix(vec3<f32>(1.0), c, select(0.72, 0.95, k % 2u == 0u));
}
"#
    )
}

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

#[derive(Default)]
pub struct Galaxies {
    res: Option<Res>,
    iter: u32,
    last: f32,
    fresh: bool,
    frame: u32,
}

fn bind(gpu: &gpu::Gpu, p: &wgpu::ComputePipeline, bufs: &[&wgpu::Buffer]) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> =
        bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("ki kmeans"), layout: &p.get_bind_group_layout(0), entries: &entries })
}

// The pipelines, in order.
const INIT: usize = 0;
const SEED: usize = 1;
const PP_DIST: usize = 2;
const PP_PICK: usize = 3;
const PP_EVAL: usize = 4;
const PP_NEXT: usize = 5;
const ASSIGN: usize = 6;
const UPDATE: usize = 7;
const METER: usize = 8;
const CLEAR: usize = 9;
const SPLAT: usize = 10;
const TRAILS: usize = 11;
const SHRINK: usize = 12;

impl Compute for Galaxies {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let pts = compute::storage(gpu, "kmeans stars", GPU_N as usize * 4);
        let lab = compute::storage(gpu, "kmeans labels", GPU_N as usize);
        let aux = compute::storage(gpu, "kmeans seeding", GPU_N as usize);
        let sums = compute::storage(gpu, "kmeans sums", 688);
        let wsum = compute::storage(gpu, "kmeans partial", (GPU_N / 256 * 8) as usize);
        let state = compute::storage(gpu, "kmeans state", (IMG + (PW * PH + GW * GH) * 3) as usize);
        let metrics = compute::storage(gpu, "kmeans metrics", 8);
        let gal = compute::storage(gpu, "kmeans galaxies", GALAXIES * 16);
        let mut table = Vec::with_capacity(GALAXIES * 16);
        let mut start = 0.0;
        for g in galaxies() {
            table.extend_from_slice(&g.pack((start * GPU_N as f32).round()));
            start += g.weight;
        }
        gpu.queue.write_buffer(&gal, 0, bytemuck::cast_slice(&table));
        let a = format!("{}{}", common(), include_str!("s04_kmeans.wgsl"));
        let b = format!("{}{}", common(), include_str!("s04_splat.wgsl"));
        let mut pipes = Vec::new();
        for e in ["init", "seed", "pp_dist", "pp_pick", "pp_eval", "pp_next", "assign", "update", "meter"] {
            let p = compute::pipeline(gpu, "ki kmeans", &a, e);
            let g = bind(gpu, &p, &[&pts, &lab, &aux, &sums, &wsum, &state, &metrics, &gal]);
            pipes.push((p, g));
        }
        for e in ["clear", "splat", "trails", "shrink"] {
            let p = compute::pipeline(gpu, "ki kmeans splat", &b, e);
            let g = bind(gpu, &p, &[&pts, &lab, &state]);
            pipes.push((p, g));
        }
        self.res = Some(Res { state, metrics, pipes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        let run = |enc: &mut wgpu::CommandEncoder, i: usize, n: u32| {
            if let Some((p, g)) = r.pipes.get(i) {
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("ki kmeans"), timestamp_writes: None });
                pass.set_pipeline(p);
                pass.set_bind_group(0, g, &[]);
                pass.dispatch_workgroups(n, 1, 1);
            }
        };
        let groups = GPU_N / 256;
        if self.fresh || t < self.last {
            run(encoder, INIT, groups);
            run(encoder, SEED, 1);
            for j in 0..K {
                run(encoder, PP_DIST, groups);
                if j + 1 < K {
                    run(encoder, PP_PICK, groups);
                    run(encoder, PP_EVAL, groups);
                }
                run(encoder, PP_NEXT, 1);
            }
            self.iter = 0;
            self.fresh = false;
        }
        self.last = t;
        let p = plan(len);
        let want = p.iterations(t);
        let mut budget = 6;
        while self.iter < want && budget > 0 {
            run(encoder, ASSIGN, groups);
            run(encoder, UPDATE, 1);
            self.iter += 1;
            budget -= 1;
        }
        let (fade, glide) = p.phase(self.iter, t);
        let event = if self.iter == 0 { 0.0 } else { 1.0 - fade };
        let mut cam = camera(t, len);
        self.frame = (self.frame + 1) % 4096;
        cam[7] = self.frame as f32;
        let clock = [p.front(t), 6.0, fade, glide, p.lit(t), self.iter as f32, event, if self.iter > 0 { 1.0 } else { 0.0 }];
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&cam));
        gpu.queue.write_buffer(&r.state, 32, bytemuck::cast_slice(&clock));
        gpu.queue.write_buffer(&r.metrics, 8, bytemuck::cast_slice(&[self.iter as f32, event]));
        gpu.queue.write_buffer(&r.metrics, 24, bytemuck::cast_slice(&[self.iter as f32, glide]));
        run(encoder, METER, 1);
        run(encoder, CLEAR, (PW * PH * 3).div_ceil(256));
        run(encoder, SPLAT, groups);
        run(encoder, TRAILS, (K as u32 * TRAIL).div_ceil(64));
        run(encoder, SHRINK, (GW * GH).div_ceil(64));
    }

    fn state(&self) -> &wgpu::Buffer {
        // open() always runs before the frame binds this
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

/// The stars cluster on the GPU; the CPU KMeans above is the score's stand-in.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Galaxies::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    use super::*;

    #[test]
    fn kmeans_lowers_the_loss_finds_the_galaxies_and_is_deterministic() {
        let len = 20.0;
        let mut a = KMeans::fresh();
        a.step_to(0.0, len);
        let start = a.metrics().loss;
        a.step_to(0.5 * plan(len).flood, len);
        let seeded = a.metrics().loss;
        assert!(seeded < start * 0.5, "the seeds lower the loss: {start} -> {seeded}");
        a.step_to(len, len);
        let end = a.metrics();
        assert!(end.loss < seeded, "{seeded} -> {}", end.loss);
        assert!(end.step >= 12.0, "iterations {}", end.step);
        assert!(end.accuracy > 0.9, "purity {}", end.accuracy);
        assert!(end.extra[0] < 0.01, "still changing: {}", end.extra[0]);
        let mut b = KMeans::fresh();
        b.step_to(7.3, len);
        b.step_to(len, len);
        assert_eq!(b.metrics(), end);
        // and stepping back starts again
        b.step_to(1.0, len);
        let mut c = KMeans::fresh();
        c.step_to(1.0, len);
        assert_eq!(b.metrics(), c.metrics());
    }

    #[test]
    fn the_compute_shaders_are_valid() {
        for src in [include_str!("s04_kmeans.wgsl"), include_str!("s04_splat.wgsl")] {
            if let Err(e) = gpu::wgsl::check(&format!("{}{src}", common())) {
                panic!("{e}");
            }
        }
    }

    /// The dive never goes dark: from the flood to the pull out the stars
    /// the camera sees give at least half the light they give over the
    /// whole shot at the median (the light as the splat weighs it).
    #[test]
    fn the_camera_dives_among_the_stars() {
        let s = KMeans::fresh();
        for len in [15.0, 20.0, 28.0] {
            let light: Vec<(f32, f32)> = (0..=60)
                .map(|i| {
                    let at = i as f32 / 60.0;
                    let c = camera(at * len, len);
                    let eye = [c[0], c[1], c[2]];
                    let fw = norm(sub([c[4], c[5], c[6]], eye));
                    let rt = norm(cross(fw, [0.0, 1.0, 0.0]));
                    let up = cross(rt, fw);
                    let f = 0.5 / (c[3] * 0.5).tan();
                    let sum = s
                        .pts
                        .iter()
                        .map(|p| {
                            let q = sub(*p, eye);
                            let z = dot(q, fw);
                            let (x, y) = (dot(q, rt) * f / z, dot(q, up) * f / z);
                            if z > 0.15 && x.abs() < 0.89 && y.abs() < 0.5 { 1.0 / (1.0 + z * z * 0.0016) } else { 0.0 }
                        })
                        .sum();
                    (at, sum)
                })
                .collect();
            let mut sorted: Vec<f32> = light.iter().map(|l| l.1).collect();
            sorted.sort_by(f32::total_cmp);
            let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
            for (at, l) in &light {
                if (0.3..=0.8).contains(at) {
                    assert!(*l > median * 0.5, "len {len}: at {at} light {l}, median {median}");
                }
            }
        }
    }
}
