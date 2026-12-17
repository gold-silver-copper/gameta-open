//! Scene 03 (euler): e^(i pi) + 1 = 0. Compound interest at an imaginary
//! rate: the point (1 + i pi / n)^n, reached in n equal multiplications,
//! each turning by atan(pi / n) and stretching by |1 + i pi / n|. Its
//! polygon of n steps hugs the unit circle closer and closer and its end
//! lands on -1: (1 + i pi / n)^n = exp(n log(1 + i pi / n)) = exp(i pi +
//! pi^2 / 2n + ...), so the end misses -1 by about pi^2 / 2n. Then the
//! picture unfolds into 3D: each vertex lifted by its share of the way, k/n,
//! the polygon becomes a spiral stair round the helix e^(i theta), whose
//! shadows are the cosine and the sine.
//!
//! n runs through 1, 2, 3 ... 12, then 16, 24, 32, 48, 64, 128, 256, 1024,
//! one a beat, sliding continuously (n real: the vertices are z^k for k up
//! to n and the last z^n) so every vertex glides to its next place.
//!
//! data: [0] n (real), [1] vertices drawn, [2] the unfolding into 3D (0..1),
//! [3] the "+1" (0..1), [4..8) the frame (centre x y, half height, 0);
//! [16..) the vertices x, y, s (s = k / n, 0..1) x up to 65; [256..) the
//! end's trail x, y x 128 (n from 1 to now).
//! metrics: loss |(1 + i pi/n)^n + 1|, accuracy how much of the first
//! miss is gone, step n, event a pulse on each new n, extra [n, end re, end
//! im, the unfolding].

use std::f64::consts::PI;

const STEPS: [f64; 20] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0, 128.0, 256.0, 1024.0];
/// Vertices drawn at most (beyond, the polygon is sampled evenly).
const DRAWN: usize = 64;

type C = (f64, f64);

fn cmul(a: C, b: C) -> C {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

/// z^x for real x: exp(x log z).
fn cpow(z: C, x: f64) -> C {
    let r = z.0.hypot(z.1).ln() * x;
    let a = z.1.atan2(z.0) * x;
    (r.exp() * a.cos(), r.exp() * a.sin())
}

/// (1 + i pi / n)^n, for real n.
pub fn end(n: f64) -> C {
    cpow((1.0, PI / n), n)
}

/// The vertex at k (real, 0..=n) of the polygon of n steps.
pub fn vertex(n: f64, k: f64) -> C {
    cpow((1.0, PI / n), k)
}

/// n at second u of the film's 16 s: a beat a step from 1 s, each step a
/// quick glide.
pub fn n_at(u: f64) -> (f64, usize) {
    let s = (u - 1.0) / 0.5;
    if s < 0.0 {
        return (1.0, 0);
    }
    let i = s.floor() as usize;
    let f = ((s - s.floor()) / 0.6).clamp(0.0, 1.0);
    let f = f * f * (3.0 - 2.0 * f);
    let a = STEPS.get(i).copied().unwrap_or(1024.0);
    let b = STEPS.get(i + 1).copied().unwrap_or(1024.0);
    // glide in log n: each step the same kind of move
    ((a.ln() + (b.ln() - a.ln()) * f).exp(), i)
}

fn ease(a: f64, b: f64, x: f64) -> f64 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

pub struct Euler {
    u: f64,
}

impl Euler {
    fn n(&self) -> (f64, usize) {
        n_at(self.u)
    }

    /// The polygon's vertices drawn: (x, y, s).
    fn vertices(&self) -> Vec<[f64; 3]> {
        let (n, _) = self.n();
        let mut out = Vec::new();
        if n <= DRAWN as f64 {
            let whole = n.floor() as usize;
            for k in 0..=whole {
                let z = vertex(n, k as f64);
                out.push([z.0, z.1, k as f64 / n]);
            }
            if n - whole as f64 > 1e-9 {
                let z = end(n);
                out.push([z.0, z.1, 1.0]);
            }
        } else {
            for j in 0..=DRAWN {
                let s = j as f64 / DRAWN as f64;
                let z = vertex(n, n * s);
                out.push([z.0, z.1, s]);
            }
        }
        out
    }
}

impl super::Sim for Euler {
    fn step_to(&mut self, t: f32, len: f32) {
        self.u = t as f64 * 16.0 / len.max(1.0) as f64;
    }

    fn data(&self, out: &mut [f32]) {
        let (n, _) = self.n();
        let v = self.vertices();
        // the frame: the polygon and the unit circle, generously
        let (mut x0, mut x1, mut y0, mut y1) = (-1.0f64, 1.0f64, -1.0f64, 1.0f64);
        for p in &v {
            x0 = x0.min(p[0]);
            x1 = x1.max(p[0]);
            y0 = y0.min(p[1]);
            y1 = y1.max(p[1]);
        }
        let half = (0.5 * (y1 - y0)).max(0.5 * (x1 - x0) / 1.6) * 1.25;
        let head = [n, v.len() as f64, ease(8.7, 11.2, self.u), ease(13.2, 14.2, self.u), 0.5 * (x0 + x1), 0.5 * (y0 + y1), half, 0.0];
        for (o, h) in out.iter_mut().zip(head) {
            *o = h as f32;
        }
        for (i, p) in v.iter().enumerate() {
            if let Some(o) = out.get_mut(16 + i * 3..19 + i * 3) {
                o.copy_from_slice(&[p[0] as f32, p[1] as f32, p[2] as f32]);
            }
        }
        // the end's trail: n from 1 to now, on a log scale
        for j in 0..128 {
            let m = (n.ln() * j as f64 / 127.0).exp();
            let z = end(m);
            if let Some(o) = out.get_mut(256 + j * 2..258 + j * 2) {
                o.copy_from_slice(&[z.0 as f32, z.1 as f32]);
            }
        }
    }

    fn metrics(&self) -> super::Metrics {
        let (n, i) = self.n();
        let z = end(n);
        let miss = (z.0 + 1.0).hypot(z.1);
        let first = (2.0f64).hypot(PI);
        let since = (self.u - 1.0) / 0.5 - i as f64;
        super::Metrics {
            loss: miss as f32,
            accuracy: (1.0 - miss / first) as f32,
            step: n.round() as f32,
            event: if self.u < 1.0 || i >= STEPS.len() - 1 { 0.0 } else { (1.0 - since * 2.5).max(0.0) as f32 },
            extra: [n as f32, z.0 as f32, z.1 as f32, ease(8.7, 11.2, self.u) as f32],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Euler { u: 0.0 })
}

/// This scene runs on the CPU only (no GPU Compute).
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    use super::*;

    #[test]
    fn the_polygon_lands_on_minus_one() {
        // n multiplications by (1 + i pi/n), checked against the power
        let mut z = (1.0, 0.0);
        for _ in 0..7 {
            z = cmul(z, (1.0, PI / 7.0));
        }
        let e = end(7.0);
        assert!((z.0 - e.0).abs() < 1e-12 && (z.1 - e.1).abs() < 1e-12);
        // the miss shrinks like pi^2 / 2n
        let n = 1000.0;
        let w = end(n);
        let miss = (w.0 + 1.0).hypot(w.1);
        let want = PI * PI / (2.0 * n);
        assert!((miss - want).abs() / want < 0.02, "{miss} {want}");
        let w = end(1e7);
        assert!((w.0 + 1.0).abs() < 1e-5 && w.1.abs() < 1e-5, "e^(i pi) = -1: {w:?}");
        // the sim: n grows, the loss falls, deterministic
        let mut a = Euler { u: 0.0 };
        a.step_to(2.0, 16.0);
        let early = a.metrics();
        a.step_to(15.0, 16.0);
        let late = a.metrics();
        assert_eq!(late.step, 1024.0);
        assert!(early.step < 4.0 && late.loss < 0.01 && late.loss < early.loss);
        let mut b = Euler { u: 0.0 };
        b.step_to(15.0, 16.0);
        assert_eq!(b.metrics(), late);
        let mut out = vec![0.0; 600];
        b.data(&mut out);
        assert_eq!(out[1], 65.0);
        // the first vertex is 1, the last the end
        assert!((out[16] - 1.0).abs() < 1e-6 && out[17].abs() < 1e-6);
    }
}
