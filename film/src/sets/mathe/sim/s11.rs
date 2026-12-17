//! Scene 11 (symmetrie): Noether's theorem ties each symmetry to what it
//! keeps. A tesseract turns in two planes of 4D at once (its edges keep
//! their length: the rotation is a symmetry of space), seen in perspective
//! from the fourth dimension; then the eight vertices of its dual, the
//! 16-cell, rise from the centre, and with 64 new edges the two are the
//! 24-cell. Last, Penrose's tiling as de Bruijn found it (1981): five grids
//! of parallel lines, each crossing of two lines a rhombus; while the grids'
//! offsets move (sum fixed) tiles flip, and as they come to rest at 1/5
//! each the tiling settles into perfect fivefold symmetry, still on the
//! final downbeat.
//!
//! data: [polytope 0..1, tiling 0..1, reveal radius (grid units), tiles a
//! screen height, turn, gamma x 5, edges, vertices, pulse] at 0; vertices
//! [screen x, y, depth, w, size] x 24 from 16; edges [i, j, shown] x 96
//! from 200.
//! metrics: loss what is unbuilt (the polytopes) or the grids' asymmetry
//! (the tiling), accuracy the construction's progress, step the vertices
//! and edges built, then the tiles shown, event a pulse at each new part,
//! extra [phase, tiles, thick / thin, asymmetry].

const PHI: f64 = 0.5 * (1.0 + 2.236_067_977_499_79);
pub const VERTS: usize = 16;
pub const EDGES: usize = 200;

type V4 = [f64; 4];

/// The 24-cell: the tesseract's 16 vertices (+-1)^4, then the 16-cell's
/// eight (+-2 on one axis); edges join vertices 2 apart (96 of them: the
/// tesseract's own 32 first).
pub fn polytope() -> (Vec<V4>, Vec<(usize, usize)>) {
    let mut v = Vec::new();
    for i in 0..16 {
        v.push([0, 1, 2, 3].map(|k| if i >> k & 1 == 1 { 1.0 } else { -1.0 }));
    }
    for k in 0..4 {
        for s in [-2.0, 2.0] {
            let mut p = [0.0; 4];
            if let Some(slot) = p.get_mut(k) {
                *slot = s;
            }
            v.push(p);
        }
    }
    let mut e = Vec::new();
    for i in 0..v.len() {
        for j in i + 1..v.len() {
            let (Some(vi), Some(vj)) = (v.get(i), v.get(j)) else { continue };
            let d: f64 = vi.iter().zip(vj).map(|(a, b)| (a - b) * (a - b)).sum();
            if (d - 4.0).abs() < 1e-9 {
                e.push((i, j));
            }
        }
    }
    // the tesseract's edges first (both ends below 16)
    e.sort_by_key(|&(i, j)| (j >= 16, i, j));
    (v, e)
}

/// The pentagrid's unit vectors.
fn e(k: usize) -> [f64; 2] {
    let a = std::f64::consts::TAU * k as f64 / 5.0;
    [a.cos(), a.sin()]
}

/// Crossings of the pentagrid within `radius` of the origin, counted as
/// thick and thin rhombi (one rhombus a crossing).
pub fn tiles(gamma: [f64; 5], radius: f64) -> (u32, u32) {
    let (mut thick, mut thin) = (0, 0);
    let m = radius.ceil() as i64 + 2;
    for r in 0..5 {
        for s in r + 1..5 {
            let (a, b) = (e(r), e(s));
            let det = a[0] * b[1] - a[1] * b[0];
            for kr in -m..=m {
                for ks in -m..=m {
                    let (Some(&gr), Some(&gs)) = (gamma.get(r), gamma.get(s)) else { continue };
                    let (u, v) = (kr as f64 - gr, ks as f64 - gs);
                    let p = [(u * b[1] - v * a[1]) / det, (v * a[0] - u * b[0]) / det];
                    if p[0].hypot(p[1]) < radius {
                        if s - r == 1 || s - r == 4 {
                            thick += 1;
                        } else {
                            thin += 1;
                        }
                    }
                }
            }
        }
    }
    (thick, thin)
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Everything about the shot at t: built fractions, turns, the tiling.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    edges: f32,
    dual: f32,
    poly: f32,
    tiling: f32,
    reveal: f32,
    zoom: f32,
    turn: f32,
    amp: f32,
    phase: f32,
    a4: [f32; 3],
}

fn pose(t: f32, len: f32) -> Pose {
    let len = len.max(8.0);
    let s = t / len;
    // the motion's own clock: it runs evenly and comes to rest on the
    // final downbeat (a bar before the end at 120 bpm)
    let stop = len - 2.0;
    let k = (t / stop).clamp(0.0, 1.0);
    let clock = stop * (k - k.powi(4) / 4.0);
    let edges = smooth(s / 0.12);
    let dual = smooth((s - 0.24) / 0.14);
    let poly = 1.0 - smooth((s - 0.43) / 0.07);
    let tiling = smooth((s - 0.49) / 0.04);
    let reveal = 0.4 + 26.0 * smooth((s - 0.49) / 0.3);
    let zoom = 9.0 + 12.0 * smooth((s - 0.5) / 0.4);
    let amp = 0.42 * (1.0 - smooth((s - 0.55) / 0.32));
    Pose { edges, dual, poly, tiling, reveal, zoom, turn: clock * 0.05, amp, phase: clock * 0.9, a4: [clock * 0.55, clock * 0.31, clock * 0.17] }
}

fn gammas(p: &Pose) -> [f64; 5] {
    // the offsets move but their sum stays 1: a genuine Penrose tiling
    // throughout (a phason drift), then all 1/5: fivefold symmetry
    [0, 1, 2, 3, 4].map(|k| 0.2 + p.amp as f64 * (p.phase as f64 + 4.0 * std::f64::consts::PI * k as f64 / 5.0).cos())
}

pub struct Symmetry {
    v: Vec<V4>,
    e: Vec<(usize, usize)>,
    p: Pose,
    t: f32,
    len: f32,
    pulse_at: f32,
    count: u32,
}

impl Symmetry {
    fn fresh() -> Symmetry {
        let (v, e) = polytope();
        Symmetry { v, e, p: pose(0.0, 24.0), t: 0.0, len: 24.0, pulse_at: -9.0, count: 0 }
    }

    /// A vertex turned in 4D (planes xw and yz, then zw), seen from w = 4.5.
    fn place(&self, q: V4) -> ([f64; 3], f64) {
        let [a, b, c] = self.p.a4.map(|x| x as f64);
        let rot = |p: &mut V4, i: usize, j: usize, ang: f64| {
            let (s, co) = ang.sin_cos();
            let (x, y) = (p.get(i).copied().unwrap_or(0.0), p.get(j).copied().unwrap_or(0.0));
            if let Some(pi) = p.get_mut(i) {
                *pi = co * x - s * y;
            }
            if let Some(pj) = p.get_mut(j) {
                *pj = s * x + co * y;
            }
        };
        let mut p = q;
        rot(&mut p, 0, 3, a);
        rot(&mut p, 1, 2, b);
        rot(&mut p, 2, 3, c);
        let k = 1.25 / (4.5 - p[3]);
        ([p[0] * k, p[1] * k, p[2] * k], p[3])
    }

    fn built(&self) -> u32 {
        let (p, ne) = (&self.p, self.e.len() as f32);
        (32.0 * p.edges + (ne - 32.0) * p.dual + 16.0 + 8.0 * p.dual) as u32
    }
}

impl super::Sim for Symmetry {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Symmetry::fresh();
        }
        self.t = t;
        self.len = len.max(8.0);
        self.p = pose(t, self.len);
        let n = if self.p.tiling > 0.5 {
            let (a, b) = tiles(gammas(&self.p), self.p.reveal as f64);
            a + b
        } else {
            self.built()
        };
        // a pulse at each new part: every 4 edges, every 25 tiles
        let step = if self.p.tiling > 0.5 { 25 } else { 4 };
        if n / step != self.count / step {
            self.pulse_at = t;
        }
        self.count = n;
    }

    fn data(&self, out: &mut [f32]) {
        let p = &self.p;
        let g = gammas(p);
        let head = [p.poly, p.tiling, p.reveal, p.zoom, p.turn, g[0] as f32, g[1] as f32, g[2] as f32, g[3] as f32, g[4] as f32, self.e.len() as f32, self.v.len() as f32, self.metrics().event];
        if let Some(s) = out.get_mut(0..head.len()) {
            s.copy_from_slice(&head);
        }
        // the camera: a slow turn round the polytope
        let ang = 0.6 + p.turn as f64 * 4.0;
        let eye = [3.2 * ang.sin(), 0.9, 3.2 * ang.cos()];
        let n = (eye[0] * eye[0] + eye[1] * eye[1] + eye[2] * eye[2]).sqrt();
        let fw = eye.map(|x| -x / n);
        let rl = (fw[2] * fw[2] + fw[0] * fw[0]).sqrt();
        let rt = [-fw[2] / rl, 0.0, fw[0] / rl];
        let up = [rt[1] * fw[2] - rt[2] * fw[1], rt[2] * fw[0] - rt[0] * fw[2], rt[0] * fw[1] - rt[1] * fw[0]];
        let f = 0.5 / (0.75f64 / 2.0).tan();
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        for (i, q) in self.v.iter().enumerate() {
            let (p3, w) = self.place(*q);
            let size = if i < 16 { 1.0 } else { self.p.dual as f64 };
            let p3 = if i < 16 { p3 } else { p3.map(|x| x * self.p.dual as f64) };
            let v = [p3[0] - eye[0], p3[1] - eye[1], p3[2] - eye[2]];
            let z = dot(v, fw).max(0.1);
            let rec = [dot(v, rt) * f / z, dot(v, up) * f / z, z, w, size];
            if let Some(s) = out.get_mut(VERTS + i * 5..VERTS + i * 5 + 5) {
                s.copy_from_slice(&rec.map(|x| x as f32));
            }
        }
        for (k, &(i, j)) in self.e.iter().enumerate() {
            let shown = if k < 32 { smooth(self.p.edges * 32.0 - k as f32 * 0.9) } else { smooth(self.p.dual * 1.6 - (k - 32) as f32 / 64.0 * 0.6) };
            if let Some(s) = out.get_mut(EDGES + k * 3..EDGES + k * 3 + 3) {
                s.copy_from_slice(&[i as f32, j as f32, shown]);
            }
        }
    }

    fn metrics(&self) -> super::Metrics {
        let p = &self.p;
        let tiling = p.tiling > 0.5;
        let total = self.e.len() as f32 + self.v.len() as f32;
        let loss = if tiling { p.amp } else { 1.0 - self.built() as f32 / total };
        let acc = if tiling { 0.5 + 0.5 * (p.reveal / 26.4).min(1.0) * (1.0 - p.amp / 0.42) } else { 0.5 * self.built() as f32 / total };
        super::Metrics {
            loss,
            accuracy: acc.clamp(0.0, 1.0),
            step: self.count as f32,
            event: (1.0 - (self.t - self.pulse_at) * 3.0).max(0.0),
            extra: [if tiling { 1.0 } else { 0.0 }, self.count as f32, PHI as f32, p.amp],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Symmetry::fresh())
}

/// This scene runs on the CPU only (no GPU Compute).
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_24_cell_and_penroses_golden_ratio() {
        let (v, e) = super::polytope();
        assert_eq!((v.len(), e.len()), (24, 96));
        assert!(e.iter().take(32).all(|&(i, j)| i < 16 && j < 16));
        // A 4D rotation keeps every edge's length (the symmetry and what it keeps).
        let mut s = super::Symmetry::fresh();
        s.step_to(7.3, 24.0);
        for &(i, j) in &e {
            let rot = |q: [f64; 4]| {
                let mut p = q;
                let [a, b, c] = s.p.a4.map(|x| x as f64);
                for (i, j, ang) in [(0, 3, a), (1, 2, b), (2, 3, c)] {
                    let (sn, co) = f64::sin_cos(ang);
                    let (x, y) = (p[i], p[j]);
                    p[i] = co * x - sn * y;
                    p[j] = sn * x + co * y;
                }
                p
            };
            let (a, b) = (rot(v[i]), rot(v[j]));
            let d: f64 = (0..4).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum::<f64>();
            assert!((d.sqrt() - 2.0).abs() < 1e-9);
        }
        // Thick over thin rhombi: the golden ratio, in a wide enough patch.
        let (thick, thin) = super::tiles([0.2; 5], 60.0);
        let r = thick as f64 / thin as f64;
        assert!((r - super::PHI).abs() < 0.01, "{thick} / {thin} = {r}");
        // The story runs and repeats itself, and ends still and symmetric.
        let mut a = super::Symmetry::fresh();
        a.step_to(3.0, 24.0);
        let early = a.metrics();
        a.step_to(23.5, 24.0);
        let late = a.metrics();
        assert!(late.accuracy > early.accuracy && late.loss < 1e-6, "{early:?} {late:?}");
        let mut b = super::Symmetry::fresh();
        b.step_to(23.5, 24.0);
        assert_eq!(b.metrics().step, late.step);
        let mut x = super::Symmetry::fresh();
        x.step_to(22.2, 24.0);
        let still = x.p;
        x.step_to(23.9, 24.0);
        assert_eq!(x.p.turn, still.turn);
    }
}
