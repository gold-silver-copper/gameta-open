//! Scene 05 (faltung): a convolutional network, and its deep dream.
//!
//! The network: four convolutions, each 2x2-strided with a ReLU: conv1 12
//! filters 5x5 over RGB (Gabor edges in four orientations, for light/dark,
//! red/green and blue/yellow), conv2 24 3x3, conv3 48, conv4 64 (random,
//! He-scaled, from one seed): 148 channels. On the GPU it looks at a 256x256
//! painting every frame (128, 64, 32 and 16 pixel maps). From DREAM of the
//! shot on it dreams: the gradient of the sum of conv4's squared activations
//! (plus LAM times conv3's) is backpropagated through all four layers to the
//! picture, and the picture climbs it, a normalised step at a time, in
//! octaves (the network first sees it at 64, then 128, then 256 pixels),
//! jittered each step, and late on drawn again a little nearer and turned
//! each step, the feedback of dream films.
//!
//! The CPU Sim is the score's stand-in: the same weights, the same picture
//! at 32x32, the same dream through conv1 and conv2 only.
//! metrics: loss 1 / (1 + the objective's mean), accuracy the dream's
//! progress, step the dream steps, event a pulse every 16 steps, extra
//! [dream 0..1, the objective's mean, mean |gradient|, the octave's size].

use seed::Rng;

use crate::sets::ki::compute::{self, Compute};

/// Each layer: channels in, channels out, kernel size (all stride 2).
const LAYERS: [(usize, usize, usize); 4] = [(3, 12, 5), (12, 24, 3), (24, 48, 3), (48, 64, 3)];
/// The dream begins this far through the shot.
const DREAM: f32 = 0.36;
/// Dream steps a second of the shot.
const RATE: f32 = 40.0;
/// How much conv3 counts in what the dream climbs.
const LAM: f32 = 0.3;
/// The painting's size.
const N: usize = 256;

/// Where layer `l`'s weights start, and where its biases start.
fn offsets(l: usize) -> (usize, usize) {
    let w: usize = LAYERS.iter().take(l).map(|(ci, co, k)| ci * co * k * k).sum();
    let all: usize = LAYERS.iter().map(|(ci, co, k)| ci * co * k * k).sum();
    let b: usize = LAYERS.iter().take(l).map(|(_, co, _)| co).sum();
    (w, all + b)
}

/// The network's weights and biases, the same every run.
fn weights() -> Vec<f32> {
    let (_, end) = offsets(4);
    let mut w = vec![0.0f32; end];
    let mut r = Rng::new(0x4641_4c54);
    for (l, &(ci, co, k)) in LAYERS.iter().enumerate() {
        let (wo, bo) = offsets(l);
        let he = (6.0 / (ci * k * k) as f32).sqrt();
        for o in 0..co {
            for c in 0..ci {
                for ky in 0..k {
                    for kx in 0..k {
                        let v = if l == 0 {
                            // Gabor: orientation o % 4, colour o / 4
                            let a = (o % 4) as f32 * std::f32::consts::FRAC_PI_4;
                            let (x, y) = (kx as f32 - 2.0, ky as f32 - 2.0);
                            let u = x * a.cos() + y * a.sin();
                            let vv = -x * a.sin() + y * a.cos();
                            let cw = [[0.33, 0.33, 0.33], [0.7, -0.7, 0.0], [-0.35, -0.35, 0.7]];
                            let g = (-(u * u + vv * vv) / 4.5).exp() * (u * 1.3 + 0.4).sin();
                            g * cw.get(o / 4).and_then(|cw| cw.get(c)).copied().unwrap_or(0.0) * 1.2
                        } else {
                            r.range(-he, he)
                        };
                        if let Some(e) = w.get_mut(wo + ((o * ci + c) * k + ky) * k + kx) {
                            *e = v;
                        }
                    }
                }
            }
            if let Some(e) = w.get_mut(bo + o) {
                *e = -0.02;
            }
        }
    }
    w
}

// ---------- the painting: dusk over a lake ----------

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xff_ffff) as f32 / 16_777_216.0
}

fn noise(x: f32, y: f32, s: u32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash(ix, iy, s) + (hash(ix + 1, iy, s) - hash(ix, iy, s)) * ux;
    let b = hash(ix, iy + 1, s) + (hash(ix + 1, iy + 1, s) - hash(ix, iy + 1, s)) * ux;
    a + (b - a) * uy
}

fn fbm(x: f32, y: f32, s: u32) -> f32 {
    let (mut v, mut a, mut f) = (0.0, 0.5, 1.0);
    for i in 0..5 {
        v += a * noise(x * f, y * f, s + i);
        a *= 0.5;
        f *= 2.03;
    }
    v
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn sky(u: f32, v: f32) -> [f32; 3] {
    let t = v / 0.6;
    let mut c = mix3([0.04, 0.06, 0.24], [0.5, 0.22, 0.45], sstep(0.05, 0.7, t));
    c = mix3(c, [1.0, 0.58, 0.22], sstep(0.62, 1.0, t));
    let d = ((u - 0.66).powi(2) + (v - 0.47).powi(2)).sqrt();
    c = mix3(c, [1.0, 0.85, 0.5], (-d * 9.0).exp() * 0.8);
    c = mix3(c, [1.0, 0.95, 0.75], 1.0 - sstep(0.05, 0.058, d));
    let cl = sstep(0.5, 0.75, fbm(u * 5.0, v * 16.0, 7)) * sstep(0.1, 0.25, v) * (1.0 - sstep(0.38, 0.5, v));
    c = mix3(c, [0.95, 0.42, 0.38], cl * 0.75);
    if v < 0.32 && hash((u * 256.0) as i32, (v * 256.0) as i32, 3) > 0.988 {
        c = [0.95, 0.95, 1.0];
    }
    c
}

fn paint(u: f32, v: f32) -> [f32; 3] {
    let far = 0.47 + 0.09 * fbm(u * 3.0, 1.0, 11) - 0.05 * (1.0 - ((u - 0.3) * 4.0).cos().abs());
    let near = 0.57 + 0.05 * fbm(u * 6.0 + 3.0, 2.0, 21) - 0.06 * sstep(0.55, 0.95, u) * (1.0 - sstep(0.88, 0.98, u));
    let shore = 0.64;
    let mut c;
    if v < shore {
        c = sky(u, v);
        if v > far {
            c = mix3([0.32, 0.2, 0.42], c, 0.35 * (1.0 - sstep(far, far + 0.1, v)));
            c = mix3(c, [0.15, 0.1, 0.3], sstep(far, far + 0.1, v) * 0.5);
        }
        if v > near {
            c = [0.06, 0.08, 0.17];
            c = mix3(c, [0.12, 0.2, 0.12], fbm(u * 20.0, v * 20.0, 5) * 0.6);
        }
        // a tower on the hill with a lit window
        let tx = (u - 0.82).abs();
        let top = near - 0.2;
        if tx < 0.025 && v > top && v < near + 0.01 {
            c = [0.1, 0.08, 0.12];
            if tx < 0.006 && (v - top - 0.05).abs() < 0.012 {
                c = [1.0, 0.8, 0.3];
            }
        }
        if v > top - 0.08 && v <= top && tx < 0.032 * (v - (top - 0.08)) / 0.08 {
            c = [0.25, 0.08, 0.1];
        }
    } else if v < 0.8 + 0.04 * (u * 6.0).sin() {
        // the lake: the sky mirrored, rippled
        let rip = (fbm(u * 3.0, v * 60.0, 9) - 0.5) * 0.04;
        let m = (2.0 * shore - v).max(0.0);
        c = sky(u + rip, m.min(0.6));
        c = mix3(c, [0.02, 0.04, 0.1], 0.35 + 0.4 * sstep(shore, 0.8, v));
        let glint = (-((u + rip * 3.0 - 0.66).abs()) * 40.0).exp() * (1.0 - sstep(shore, 0.78, v)) * sstep(0.45, 0.6, noise(u * 40.0, v * 150.0, 4));
        c = mix3(c, [1.0, 0.8, 0.5], glint);
    } else {
        // the meadow, and its flowers
        c = mix3([0.04, 0.12, 0.05], [0.12, 0.3, 0.1], fbm(u * 30.0, v * 8.0, 13));
        let (fx, fy) = (u * 40.0, v * 40.0);
        let h = hash(fx.floor() as i32, fy.floor() as i32, 17);
        if h > 0.55 {
            let (cx, cy) = (fx.floor() + 0.3 + 0.4 * hash(fx as i32, fy as i32, 19), fy.floor() + 0.5);
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let pal = [[0.95, 0.15, 0.2], [1.0, 0.85, 0.2], [0.95, 0.95, 0.9], [0.4, 0.4, 1.0], [0.95, 0.4, 0.8]];
            let k = ((h - 0.55) / 0.45 * 5.0) as usize;
            c = mix3(c, pal.get(k).copied().unwrap_or([1.0; 3]), 1.0 - sstep(0.18, 0.3, d));
        }
    }
    // the tree: a trunk, branches and a wind-torn crown
    let trunk = (u - 0.17 - (v - 0.95) * 0.08).abs() < 0.012 * (1.0 + (v - 0.45) * 1.5) && v > 0.4 && v < 0.95;
    let br = [(0.17, 0.55, 0.06, 0.4), (0.17, 0.5, 0.29, 0.36), (0.17, 0.62, 0.3, 0.5), (0.17, 0.6, 0.07, 0.48)];
    let mut branch = false;
    for (ax, ay, bx, by) in br {
        let (px, py, dx, dy) = (u - ax, v - ay, bx - ax, by - ay);
        let h = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        branch |= ((px - dx * h).powi(2) + (py - dy * h).powi(2)).sqrt() < 0.006 * (1.4 - h);
    }
    let crown = ((u - 0.17) / 1.2).powi(2) + (v - 0.33).powi(2);
    let leaf = fbm(u * 14.0, v * 14.0, 31);
    if crown.sqrt() < 0.13 + 0.1 * (leaf - 0.5) * 2.0 {
        c = mix3([0.03, 0.08, 0.04], [0.5, 0.35, 0.1], sstep(0.55, 0.8, leaf) * sstep(0.0, 0.15, u - 0.12));
    }
    if trunk || branch {
        c = [0.05, 0.03, 0.03];
    }
    c
}

/// The painting, RGB planes of N x N, rows from the top.
fn painting() -> Vec<f32> {
    let mut img = vec![0.0f32; 3 * N * N];
    for y in 0..N {
        for x in 0..N {
            let c = paint((x as f32 + 0.5) / N as f32, (y as f32 + 0.5) / N as f32);
            for (ch, v) in c.iter().enumerate() {
                if let Some(e) = img.get_mut(ch * N * N + y * N + x) {
                    *e = v.clamp(0.0, 1.0);
                }
            }
        }
    }
    img
}

// ---------- the CPU stand-in: the same convolutions, small ----------

/// Layer `l` on `inp` (ci planes of n x n): co planes of n/2, after ReLU.
fn fwd(w: &[f32], l: usize, inp: &[f32], n: usize) -> Vec<f32> {
    let (ci, co, k) = LAYERS.get(l).copied().unwrap_or((1, 1, 1));
    let (wo, bo) = offsets(l);
    let (no, p) = (n / 2, (k / 2) as isize);
    let mut out = vec![0.0f32; co * no * no];
    for o in 0..co {
        for oy in 0..no {
            for ox in 0..no {
                let mut s = w.get(bo + o).copied().unwrap_or(0.0);
                for c in 0..ci {
                    for ky in 0..k {
                        for kx in 0..k {
                            let (y, x) = ((oy * 2 + ky) as isize - p, (ox * 2 + kx) as isize - p);
                            if y < 0 || x < 0 || y >= n as isize || x >= n as isize {
                                continue;
                            }
                            s += w.get(wo + ((o * ci + c) * k + ky) * k + kx).copied().unwrap_or(0.0) * inp.get(c * n * n + y as usize * n + x as usize).copied().unwrap_or(0.0);
                        }
                    }
                }
                if let Some(e) = out.get_mut(o * no * no + oy * no + ox) {
                    *e = s.max(0.0);
                }
            }
        }
    }
    out
}

/// The gradient by layer `l`'s input from `g` (by its pre-activation),
/// masked by the input's ReLU when `mask`: the transposed convolution, as
/// s05_layer.wgsl's bkN computes it.
fn back(w: &[f32], l: usize, inp: &[f32], n: usize, g: &[f32], mask: bool) -> Vec<f32> {
    let (ci, co, k) = LAYERS.get(l).copied().unwrap_or((1, 1, 1));
    let (wo, _) = offsets(l);
    let (no, p) = (n / 2, (k / 2) as isize);
    let mut out = vec![0.0f32; ci * n * n];
    for c in 0..ci {
        for y in 0..n {
            for x in 0..n {
                let i = c * n * n + y * n + x;
                if mask && inp.get(i).copied().unwrap_or(0.0) <= 0.0 {
                    continue;
                }
                let mut s = 0.0;
                for ky in 0..k {
                    let ty = y as isize + p - ky as isize;
                    if ty < 0 || ty % 2 != 0 || ty as usize / 2 >= no {
                        continue;
                    }
                    for kx in 0..k {
                        let tx = x as isize + p - kx as isize;
                        if tx < 0 || tx % 2 != 0 || tx as usize / 2 >= no {
                            continue;
                        }
                        let (oy, ox) = (ty as usize / 2, tx as usize / 2);
                        for o in 0..co {
                            s += g.get(o * no * no + oy * no + ox).copied().unwrap_or(0.0) * w.get(wo + ((o * ci + c) * k + ky) * k + kx).copied().unwrap_or(0.0);
                        }
                    }
                }
                if let Some(e) = out.get_mut(i) {
                    *e = s;
                }
            }
        }
    }
    out
}

const SMALL: usize = 32;

pub struct Faltung {
    w: Vec<f32>,
    img: Vec<f32>,
    steps: usize,
    obj: f32,
    grad: f32,
    t: f32,
    len: f32,
}

impl Faltung {
    fn fresh() -> Faltung {
        let big = painting();
        let s = N / SMALL;
        let mut img = vec![0.0f32; 3 * SMALL * SMALL];
        for (i, e) in img.iter_mut().enumerate() {
            let (c, y, x) = (i / (SMALL * SMALL), i / SMALL % SMALL, i % SMALL);
            let mut v = 0.0;
            for dy in 0..s {
                for dx in 0..s {
                    v += big.get(c * N * N + (y * s + dy) * N + x * s + dx).copied().unwrap_or(0.0);
                }
            }
            *e = v / (s * s) as f32;
        }
        let mut f = Faltung { w: weights(), img, steps: 0, obj: 0.0, grad: 0.0, t: 0.0, len: 20.0 };
        f.obj = f.look().0;
        f
    }

    /// The objective (the mean of conv2's squares) and its gradient by the picture.
    fn look(&self) -> (f32, Vec<f32>) {
        let a1 = fwd(&self.w, 0, &self.img, SMALL);
        let a2 = fwd(&self.w, 1, &a1, SMALL / 2);
        let obj = a2.iter().map(|v| v * v).sum::<f32>() / a2.len().max(1) as f32;
        let g2: Vec<f32> = a2.iter().map(|v| 2.0 * v).collect();
        let g1 = back(&self.w, 1, &a1, SMALL / 2, &g2, true);
        (obj, back(&self.w, 0, &self.img, SMALL, &g1, false))
    }

    /// One dream step: a normalised step up the gradient, kept in 0..1.
    fn step(&mut self) {
        let (_, g) = self.look();
        let mean = (g.iter().map(|v| v.abs()).sum::<f32>() / g.len().max(1) as f32).max(1e-12);
        for (p, gi) in self.img.iter_mut().zip(&g) {
            *p = (*p + 0.01 * gi / mean).clamp(0.0, 1.0);
        }
        self.grad = mean;
        self.steps += 1;
        self.obj = self.look().0;
    }
}

/// Dream steps the time asks for, 0..1 of the dream.
fn dream_at(t: f32, len: f32) -> f32 {
    ((t / len.max(1.0) - DREAM) / (1.0 - DREAM)).clamp(0.0, 1.0)
}

impl super::Sim for Faltung {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Faltung::fresh();
        }
        self.t = t;
        self.len = len.max(1.0);
        // the stand-in dreams a step a beat
        let want = ((t - DREAM * self.len).max(0.0) * 2.0) as usize;
        while self.steps < want {
            self.step();
        }
    }

    fn data(&self, _out: &mut [f32]) {}

    fn metrics(&self) -> super::Metrics {
        let dream = dream_at(self.t, self.len);
        super::Metrics {
            loss: 1.0 / (1.0 + self.obj),
            accuracy: dream,
            step: self.steps as f32,
            event: if dream > 0.0 { 1.0 - (self.t * 2.0).fract() } else { 0.0 },
            extra: [dream, self.obj, self.grad, 32.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Faltung::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_dream_climbs_deterministically() {
        let mut a = super::Faltung::fresh();
        let start = a.metrics().loss;
        a.step_to(7.0, 20.0);
        assert_eq!(a.metrics().loss, start, "no dream before DREAM");
        a.step_to(20.0, 20.0);
        let end = a.metrics();
        assert!(end.loss < start * 0.7, "{start} -> {}", end.loss);
        let mut b = super::Faltung::fresh();
        b.step_to(9.3, 20.0);
        b.step_to(20.0, 20.0);
        assert_eq!(b.metrics(), end);
        b.step_to(1.0, 20.0);
        let mut c = super::Faltung::fresh();
        c.step_to(1.0, 20.0);
        assert_eq!(b.metrics(), c.metrics());
    }

    /// The backward pass (the GPU's bkN, in Rust) is the objective's true
    /// gradient: a finite difference agrees at pixels it moves.
    #[test]
    fn the_gradient_is_the_objectives() {
        let mut f = super::Faltung::fresh();
        let (o, g) = f.look();
        assert!(o > 0.0);
        let (mut checked, mut agree) = (0, 0);
        for i in (0..g.len()).step_by(97) {
            let gi = g.get(i).copied().unwrap_or(0.0);
            if gi.abs() < 1e-3 {
                continue;
            }
            let e = 3e-3;
            let was = f.img.get(i).copied().unwrap_or(0.0);
            if let Some(p) = f.img.get_mut(i) {
                *p = was + e;
            }
            let up = f.look().0;
            if let Some(p) = f.img.get_mut(i) {
                *p = was - e;
            }
            let down = f.look().0;
            if let Some(p) = f.img.get_mut(i) {
                *p = was;
            }
            // the objective is a mean: its gradient is the sum's over its count
            let count = (64 * 24) as f32;
            let num = (up - down) / (2.0 * e) * count;
            // a ReLU's kink inside the difference may spoil a few
            agree += usize::from((num - gi).abs() < 0.1 * gi.abs() + 1e-3);
            checked += 1;
        }
        assert!(checked > 10 && agree * 10 >= checked * 9, "{agree} of {checked} pixels agree");
    }
}

// ---------- the GPU ----------

const HDR: usize = 256;
const PIC: usize = HDR;
const A1: usize = PIC + 3 * N * N;
const A2: usize = A1 + 12 * 128 * 128;
const A3: usize = A2 + 24 * 64 * 64;
const A4: usize = A3 + 48 * 32 * 32;
const X: usize = A4 + 64 * 16 * 16;
const END: usize = X + 3 * N * N;
const G1: usize = 0;
const G2: usize = G1 + 12 * 128 * 128;
const G3: usize = G2 + 24 * 64 * 64;
const G4: usize = G3 + 48 * 32 * 32;
const GX: usize = G4 + 64 * 16 * 16;
const TMP: usize = GX + 3 * N * N;
const GEND: usize = TMP + 3 * N * N;

/// The compute module: the shared kernels and one fwdN/bkN pair a layer.
fn source() -> String {
    let mut s = format!(
        "const PIC: u32 = {PIC}u;\nconst A1: u32 = {A1}u;\nconst A2: u32 = {A2}u;\nconst A3: u32 = {A3}u;\nconst A4: u32 = {A4}u;\nconst X: u32 = {X}u;\nconst G1: u32 = {G1}u;\nconst G2: u32 = {G2}u;\nconst G3: u32 = {G3}u;\nconst G4: u32 = {G4}u;\nconst GX: u32 = {GX}u;\nconst TMP: u32 = {TMP}u;\n"
    );
    s.push_str(include_str!("s05_cnn.wgsl"));
    let ins = [X, A1, A2, A3];
    let outs = [A1, A2, A3, A4];
    let gins = [GX, G1, G2, G3];
    let gouts = [G1, G2, G3, G4];
    let chs = [0, 12, 36, 84];
    for (l, &(ci, co, k)) in LAYERS.iter().enumerate() {
        let (wo, bo) = offsets(l);
        let at = |a: &[usize; 4]| a.get(l).copied().unwrap_or(0).to_string();
        let obj = if l == 3 { "atomicAdd(&acc[150], u32(min(v * v, 1e4) * 64.0));" } else { "" };
        let extra = if l == 3 { format!("{LAM:?} * 2.0 * iv") } else { "0.0".into() };
        let reps: [(&str, String); 18] = [
            ("$GOUT", at(&gouts)),
            ("$GIN", at(&gins)),
            ("$OUT", at(&outs)),
            ("$IN", at(&ins)),
            ("$KK", (k * k).to_string()),
            ("$K", k.to_string()),
            ("$CI", ci.to_string()),
            ("$CO", co.to_string()),
            ("$CH", at(&chs)),
            ("$SI", l.to_string()),
            ("$SO", (l + 1).to_string()),
            ("$W", wo.to_string()),
            ("$B", bo.to_string()),
            ("$P", (k / 2).to_string()),
            ("$MASK", if l == 0 { "0".into() } else { "1".into() }),
            ("$OBJ", obj.into()),
            ("$EXTRA", extra),
            ("$L", (l + 1).to_string()),
        ];
        let mut t = include_str!("s05_layer.wgsl").to_string();
        for (a, b) in reps {
            t = t.replace(a, &b);
        }
        s.push_str(&t);
    }
    s
}

const ENTRIES: [&str; 14] = ["prep", "seed", "reduce", "climb", "warp", "means", "fwd1", "fwd2", "fwd3", "fwd4", "bk1", "bk2", "bk3", "bk4"];
const PREP: usize = 0;
const SEED: usize = 1;
const REDUCE: usize = 2;
const CLIMB: usize = 3;
const WARP: usize = 4;
const MEANS: usize = 5;
const FWD: usize = 6;
const BK: usize = 10;
/// Config slots a frame: the display pass and up to two dream steps.
const SLOTS: usize = 3;

struct Res {
    state: wgpu::Buffer,
    grad: wgpu::Buffer,
    cfg: wgpu::Buffer,
    cfgs: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

#[derive(Default)]
pub struct Dream {
    res: Option<Res>,
    steps: u32,
    last: f32,
    fresh: bool,
}

/// Dream step `k` of `total`: [octave size, jitter x, jitter y, stats, lr,
/// swirl, zoom, 0].
fn plan(k: u32, total: f32) -> [f32; 8] {
    let p = k as f32 / total.max(1.0);
    let (r, lr) = if p < 0.12 {
        (64.0, 0.009)
    } else if p < 0.3 {
        (128.0, 0.006)
    } else {
        (256.0, 0.0045)
    };
    let h = (k.wrapping_mul(2_654_435_761) >> 7) as usize;
    let jx = (h % 33) as f32;
    let jy = (h / 33 % 33) as f32;
    let swirl = sstep(0.4, 0.75, p);
    [r, jx, jy, 0.0, lr, 0.004 * swirl, 1.0 + 0.0012 * swirl, 0.0]
}

impl Compute for Dream {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let state = compute::storage(gpu, "faltung state", END);
        let wts = compute::storage(gpu, "faltung weights", offsets(4).1);
        gpu.queue.write_buffer(&wts, 0, bytemuck::cast_slice(&weights()));
        let grad = compute::storage(gpu, "faltung grad", GEND);
        let acc = compute::storage(gpu, "faltung acc", 160);
        let metrics = compute::storage(gpu, "faltung metrics", 8);
        let cfg = compute::storage(gpu, "faltung cfg", 8);
        let cfgs = compute::storage(gpu, "faltung cfgs", 8 * SLOTS);
        let src = source();
        let mut pipes = Vec::new();
        for e in ENTRIES {
            let p = compute::pipeline(gpu, "ki faltung", &src, e);
            let entries: Vec<wgpu::BindGroupEntry> = [&state, &wts, &grad, &acc, &metrics, &cfg]
                .iter()
                .enumerate()
                .map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() })
                .collect();
            let g = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("ki faltung"), layout: &p.get_bind_group_layout(0), entries: &entries });
            pipes.push((p, g));
        }
        self.res = Some(Res { state, grad, cfg, cfgs, metrics, pipes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        let run = |enc: &mut wgpu::CommandEncoder, i: usize, n: [u32; 3]| {
            if let Some((p, g)) = r.pipes.get(i) {
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("ki faltung"), timestamp_writes: None });
                pass.set_pipeline(p);
                pass.set_bind_group(0, g, &[]);
                pass.dispatch_workgroups(n[0], n[1], n[2]);
            }
        };
        let groups = |n: usize| (n as u32).div_ceil(8).max(1);
        // the network on the picture at size `size`: fwd1..fwd4
        let forward = |enc: &mut wgpu::CommandEncoder, size: usize| {
            for (l, &(_, co, _)) in LAYERS.iter().enumerate() {
                let n = size >> (l + 1);
                run(enc, FWD + l, [groups(n), groups(n), co as u32]);
            }
        };
        if self.fresh || t < self.last {
            gpu.queue.write_buffer(&r.state, (PIC * 4) as u64, bytemuck::cast_slice(&painting()));
            self.steps = 0;
            self.fresh = false;
        }
        self.last = t;
        let dream = dream_at(t, len);
        let total = (1.0 - DREAM) * len * RATE;
        let want = ((t - DREAM * len).max(0.0) * RATE) as u32;
        let mut cfgs = vec![256.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0];
        let mut slot = 1;
        let mut octave = 256.0;
        while self.steps < want && slot < SLOTS {
            let c = plan(self.steps, total);
            octave = c[0];
            cfgs.extend_from_slice(&c);
            let size = c[0] as usize;
            encoder.copy_buffer_to_buffer(&r.cfgs, (slot * 32) as u64, &r.cfg, 0, 32);
            if c[5] > 0.0 {
                run(encoder, WARP, [32, 32, 1]);
                encoder.copy_buffer_to_buffer(&r.grad, (TMP * 4) as u64, &r.state, (PIC * 4) as u64, (3 * N * N * 4) as u64);
            }
            run(encoder, PREP, [groups(size), groups(size), 3]);
            forward(encoder, size);
            run(encoder, SEED, [groups(size >> 4), groups(size >> 4), 64]);
            for (l, &(ci, _, _)) in LAYERS.iter().enumerate().rev() {
                let n = size >> l;
                run(encoder, BK + l, [groups(n), groups(n), ci as u32]);
            }
            run(encoder, REDUCE, [1, 1, 1]);
            run(encoder, CLIMB, [32, 32, 1]);
            self.steps += 1;
            slot += 1;
        }
        gpu.queue.write_buffer(&r.cfgs, 0, bytemuck::cast_slice(&cfgs));
        // the network looks at the picture as it is now, at full size
        encoder.copy_buffer_to_buffer(&r.cfgs, 0, &r.cfg, 0, 32);
        run(encoder, PREP, [32, 32, 3]);
        forward(encoder, N);
        run(encoder, MEANS, [1, 1, 1]);
        let event = if dream > 0.0 { 1.0 - (self.steps % 16) as f32 / 16.0 } else { 0.0 };
        gpu.queue.write_buffer(&r.metrics, 4, bytemuck::cast_slice(&[dream, self.steps as f32, event, dream]));
        gpu.queue.write_buffer(&r.metrics, 28, bytemuck::cast_slice(&[octave]));
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&[dream, 0.0, self.steps as f32, octave]));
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

/// The network looks and dreams on the GPU; the CPU Sim above is the
/// score's stand-in.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Dream::default()))
}

#[cfg(test)]
mod gpu_tests {
    /// The compute module the GPU builds is valid WGSL.
    #[test]
    fn the_network_compiles() {
        if let Err(e) = gpu::wgsl::check(&super::source()) {
            panic!("{e}");
        }
    }
}
