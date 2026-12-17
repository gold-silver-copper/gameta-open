//! Scene 02 (gradient): a real loss landscape. A 2-24-24-1 tanh MLP (697
//! weights) learns an XOR of four blobs (64 points), with weight decay. Two
//! solutions are trained (Adam, full batch) from two random starts, one
//! long, one briefly; the landscape is the plane through a small random
//! start θ0 (where training usually begins: the flat plateau near zero) and
//! both of them: the loss at θ(a, b) = θ0 + a (θA - θ0) + b (θB - θ0). Past
//! the plateau stand the mirror images -θ of the solutions, the peaks
//! where every answer is wrong (loss 4).
//!
//! On the GPU (s02_land.wgsl) the loss is surveyed on a 512 x 512 grid of
//! the plane, row by row; then 12,288 optimisers are released, 4,096 each
//! of SGD, momentum and Adam from the same 4,096 starts: half on the
//! plateau round θ0, half on the high ground anywhere in the range. Each step every
//! one computes its real gradient in the plane (forward-mode derivatives
//! along dA and dB, on a minibatch of 16, plus the decay's) and takes its
//! optimiser's step; their paths are splatted into rivers of light on the
//! ground and their heads into the picture. The compute also flies the
//! camera (a drone that keeps clear of the ground) and finds the deepest
//! valley, so the picture and the learning agree on every number.
//!
//! The CPU Sim runs the same algorithm with 24 optimisers, for tests and as
//! the score's stand-in.

use crate::sets::ki::compute::{self, Compute};
use gpu::Gpu;
use seed::Rng;

pub const H: usize = 24;
const OW1: usize = 0;
const OB1: usize = 2 * H;
const OW2: usize = 3 * H;
const OB2: usize = 3 * H + H * H;
const OW3: usize = 4 * H + H * H;
const OB3: usize = 5 * H + H * H;
pub const NP: usize = 5 * H + H * H + 1;
pub const NDATA: usize = 64;
pub const BATCH: usize = 16;
/// Weight decay: the loss is the error plus DECAY |θ|², so each valley has
/// a floor (a solution scaled up is not better without end).
pub const DECAY: f32 = 1e-4;
/// The plane's extent in a and b (the GPU's grid, s02_land.wgsl).
pub const LO: f32 = -1.75;
pub const SPAN: f32 = 4.5;
/// The start's scale, and how long each solution trains.
const GAIN0: f32 = 0.05;
const TRAIN_A: i32 = 1500;
const TRAIN_B: i32 = 120;
/// The survey (s), the release (s), steps a second after it.
pub const SURVEY: f32 = 2.4;
pub const RELEASE: f32 = 2.8;
pub const RATE: f32 = 60.0;
/// The plateau's starts lie in this radius round θ0.
pub const SEED_R: f32 = 0.18;
/// A loss under this is "found a valley" (the accuracy).
pub const FOUND: f32 = 0.05;

/// The three optimisers (the same on the GPU): each with the rate it is
/// usually given (momentum's the same as SGD's would overshoot out of the
/// range), and every step clipped alike.
pub const LR_SGD: f32 = 0.05;
pub const LR_MOM: f32 = 0.02;
pub const MOM: f32 = 0.9;
pub const LR_ADAM: f32 = 0.02;
pub const CLIP: f32 = 0.25;

fn dataset() -> Vec<[f32; 3]> {
    let mut rng = Rng::new(2002);
    (0..NDATA)
        .map(|i| {
            let q = i % 4;
            let cx = if q % 2 == 0 { -0.6 } else { 0.6 };
            let cy = if q / 2 == 0 { -0.6 } else { 0.6 };
            let t = if (q % 2) == (q / 2) { 1.0 } else { -1.0 };
            [cx + rng.bipolar() * 0.35, cy + rng.bipolar() * 0.35, t]
        })
        .collect()
}

fn random_net(seed: u64, gain: f32) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    (0..NP)
        .map(|i| {
            let fan = if i < OB1 { 2.0 } else { H as f32 };
            let bias = (OB1..OW2).contains(&i) || (OB2..OW3).contains(&i) || i == OB3;
            if bias { rng.bipolar() * 0.1 * gain } else { rng.bipolar() * (3.0f32 / fan).sqrt() * gain }
        })
        .collect()
}

fn w(n: &[f32], i: usize) -> f32 {
    n.get(i).copied().unwrap_or(0.0)
}

/// The hidden layers and the output at x.
fn forward(n: &[f32], x: [f32; 2]) -> ([f32; H], [f32; H], f32) {
    let mut h1 = [0.0; H];
    for (j, h) in h1.iter_mut().enumerate() {
        *h = (w(n, OW1 + 2 * j) * x[0] + w(n, OW1 + 2 * j + 1) * x[1] + w(n, OB1 + j)).tanh();
    }
    let mut h2 = [0.0; H];
    for (j, h) in h2.iter_mut().enumerate() {
        *h = (h1.iter().enumerate().map(|(i, a)| w(n, OW2 + H * j + i) * a).sum::<f32>() + w(n, OB2 + j)).tanh();
    }
    let y = (h2.iter().enumerate().map(|(j, a)| w(n, OW3 + j) * a).sum::<f32>() + w(n, OB3)).tanh();
    (h1, h2, y)
}

/// The loss (mean squared error plus decay) over `data`, and its gradient
/// (backprop).
fn loss_grad(n: &[f32], data: &[[f32; 3]]) -> (f32, Vec<f32>) {
    let mut g = vec![0.0; NP];
    let mut loss = 0.0;
    let mut add = |i: usize, v: f32| {
        if let Some(x) = g.get_mut(i) {
            *x += v;
        }
    };
    for p in data {
        let x = [p[0], p[1]];
        let (h1, h2, y) = forward(n, x);
        loss += (y - p[2]) * (y - p[2]);
        let dy = 2.0 * (y - p[2]) * (1.0 - y * y);
        add(OB3, dy);
        let mut d2 = [0.0; H];
        for (j, (d, h)) in d2.iter_mut().zip(h2).enumerate() {
            add(OW3 + j, dy * h);
            *d = dy * w(n, OW3 + j) * (1.0 - h * h);
        }
        let mut d1 = [0.0; H];
        for (j, dj) in d2.iter().enumerate() {
            add(OB2 + j, *dj);
            for (i, (di, h)) in d1.iter_mut().zip(h1).enumerate() {
                add(OW2 + H * j + i, dj * h);
                *di += dj * w(n, OW2 + H * j + i);
            }
        }
        for (j, (dj, h)) in d1.iter().zip(h1).enumerate() {
            let dz = dj * (1.0 - h * h);
            add(OB1 + j, dz);
            add(OW1 + 2 * j, dz * x[0]);
            add(OW1 + 2 * j + 1, dz * x[1]);
        }
    }
    let k = 1.0 / data.len().max(1) as f32;
    g.iter_mut().zip(n).for_each(|(v, w)| *v = *v * k + 2.0 * DECAY * w);
    (loss * k + DECAY * dot(n, n), g)
}

fn train(seed: u64, steps: i32, data: &[[f32; 3]]) -> Vec<f32> {
    let mut n = random_net(seed, 1.0);
    let mut m = vec![0.0; NP];
    let mut v = vec![0.0; NP];
    for k in 1..=steps {
        let (_, g) = loss_grad(&n, data);
        let c1 = 1.0 - 0.9f32.powi(k);
        let c2 = 1.0 - 0.999f32.powi(k);
        for (((w, g), m), v) in n.iter_mut().zip(&g).zip(m.iter_mut()).zip(v.iter_mut()) {
            *m = 0.9 * *m + 0.1 * g;
            *v = 0.999 * *v + 0.001 * g * g;
            *w -= 0.01 * (*m / c1) / ((*v / c2).sqrt() + 1e-8);
        }
    }
    n
}

/// The landscape's plane: θ0, dA = θA - θ0, dB = θB - θ0; and the data.
pub struct Plane {
    pub theta: Vec<f32>,
    pub da: Vec<f32>,
    pub db: Vec<f32>,
    pub data: Vec<[f32; 3]>,
}

pub fn plane() -> Plane {
    let data = dataset();
    let theta = random_net(7, GAIN0);
    let a = train(11, TRAIN_A, &data);
    let b = train(23, TRAIN_B, &data);
    let da = a.iter().zip(&theta).map(|(a, t)| a - t).collect();
    let db = b.iter().zip(&theta).map(|(b, t)| b - t).collect();
    Plane { theta, da, db, data }
}

fn dot(x: &[f32], y: &[f32]) -> f32 {
    x.iter().zip(y).map(|(a, b)| a * b).sum()
}

impl Plane {
    fn at(&self, a: f32, b: f32) -> Vec<f32> {
        self.theta.iter().zip(&self.da).zip(&self.db).map(|((t, x), y)| t + a * x + b * y).collect()
    }
    /// The loss at (a, b) over the whole data.
    pub fn loss(&self, a: f32, b: f32) -> f32 {
        let n = self.at(a, b);
        self.data.iter().map(|p| (forward(&n, [p[0], p[1]]).2 - p[2]).powi(2)).sum::<f32>() / self.data.len().max(1) as f32
            + DECAY * dot(&n, &n)
    }
    /// The gradient in the plane on a minibatch (the full gradient
    /// projected on both directions: what forward mode finds on the GPU).
    fn grad(&self, a: f32, b: f32, batch: &[usize]) -> [f32; 2] {
        let n = self.at(a, b);
        let pick: Vec<[f32; 3]> = batch.iter().filter_map(|&i| self.data.get(i).copied()).collect();
        let (_, g) = loss_grad(&n, &pick);
        [dot(&g, &self.da), dot(&g, &self.db)]
    }
    /// What the GPU needs of the decay: θ0·θ0, θ0·dA, θ0·dB, dA·dA, dB·dB, dA·dB.
    fn gram(&self) -> [f32; 6] {
        [
            dot(&self.theta, &self.theta),
            dot(&self.theta, &self.da),
            dot(&self.theta, &self.db),
            dot(&self.da, &self.da),
            dot(&self.db, &self.db),
            dot(&self.da, &self.db),
        ]
    }
}

#[derive(Clone, Copy, Default)]
struct Walker {
    p: [f32; 2],
    m: [f32; 2],
    v: [f32; 2],
}

fn hash(a: u32, b: u32) -> u32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B).rotate_left(13);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x
}

/// The k-th step of an optimiser of `kind` (0 SGD, 1 momentum, 2 Adam).
fn step(kind: usize, k: u32, wk: &mut Walker, g: [f32; 2]) {
    for (((p, m), v), g) in wk.p.iter_mut().zip(wk.m.iter_mut()).zip(wk.v.iter_mut()).zip(g) {
        let s = match kind {
            0 => -LR_SGD * g,
            1 => {
                *m = MOM * *m - LR_MOM * g;
                *m
            }
            _ => {
                *m = 0.9 * *m + 0.1 * g;
                *v = 0.999 * *v + 0.001 * g * g;
                let mh = *m / (1.0 - 0.9f32.powi(k as i32));
                let vh = *v / (1.0 - 0.999f32.powi(k as i32));
                -LR_ADAM * mh / (vh.sqrt() + 1e-8)
            }
        };
        *p = (*p + s.clamp(-CLIP, CLIP)).clamp(LO - 1.0, LO + SPAN + 1.0);
    }
}

/// A batch of a walker's step: its own draw of the data.
fn batch(k: u32, i: usize) -> Vec<usize> {
    (0..BATCH).map(|s| hash(k, (i * BATCH + s) as u32) as usize % NDATA).collect()
}

// ---------- the CPU stand-in ----------

pub struct Descent {
    plane: Plane,
    walkers: Vec<Walker>,
    done: u32,
    t: f32,
}

/// Starts (8): half on the plateau round θ0, half on the high ground;
/// each start is shared by all three optimisers.
const STARTS: usize = 8;
const WALKERS: usize = 3 * STARTS;

fn seed_start(rng: &mut Rng) -> [f32; 2] {
    let (r, a) = (SEED_R * rng.unit().sqrt(), rng.unit() * std::f32::consts::TAU);
    [r * a.cos(), r * a.sin()]
}

/// A start on the high ground: the higher of two random spots of the range.
fn rain_start(plane: &Plane, rng: &mut Rng) -> [f32; 2] {
    let mut spot = || [LO + 0.1 + rng.unit() * (SPAN - 0.2), LO + 0.1 + rng.unit() * (SPAN - 0.2)];
    let (p, q) = (spot(), spot());
    if plane.loss(p[0], p[1]) >= plane.loss(q[0], q[1]) { p } else { q }
}

impl Descent {
    fn fresh(plane: Plane) -> Descent {
        let mut rng = Rng::new(1847);
        let starts: Vec<[f32; 2]> = (0..STARTS)
            .map(|s| {
                if s < STARTS / 2 {
                    seed_start(&mut rng)
                } else {
                    rain_start(&plane, &mut rng)
                }
            })
            .collect();
        let walkers = (0..WALKERS).map(|i| Walker { p: starts.get(i / 3).copied().unwrap_or_default(), ..Walker::default() }).collect();
        Descent { plane, walkers, done: 0, t: 0.0 }
    }

    fn update(&mut self) {
        let k = self.done + 1;
        for (i, wk) in self.walkers.iter_mut().enumerate() {
            let g = self.plane.grad(wk.p[0], wk.p[1], &batch(k, i));
            step(i % 3, k, wk, g);
        }
        self.done += 1;
    }

    fn losses(&self) -> Vec<f32> {
        self.walkers.iter().map(|w| self.plane.loss(w.p[0], w.p[1])).collect()
    }
}

impl super::Sim for Descent {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = ((t - RELEASE).max(0.0) * RATE) as u32;
        if want < self.done {
            let plane = std::mem::replace(&mut self.plane, Plane { theta: Vec::new(), da: Vec::new(), db: Vec::new(), data: Vec::new() });
            *self = Descent::fresh(plane);
        }
        while self.done < want {
            self.update();
        }
        self.t = t;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let losses = self.losses();
        let mean = losses.iter().sum::<f32>() / WALKERS as f32;
        let kind = |k: usize| losses.iter().skip(k).step_by(3).sum::<f32>() / STARTS as f32;
        let live = self.t >= RELEASE;
        super::Metrics {
            loss: if live { mean } else { 1.0 },
            accuracy: if live { losses.iter().filter(|l| **l < FOUND).count() as f32 / WALKERS as f32 } else { 0.0 },
            step: self.done as f32,
            event: if live { (-(self.t * 2.0).fract() * 6.0).exp() } else { 0.0 },
            extra: [(self.t / SURVEY).min(1.0), kind(0), kind(1), kind(2)],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Descent::fresh(plane()))
}

// ---------- the GPU ----------

const SRC: &str = include_str!("s02_land.wgsl");
const ENTRIES: [&str; 11] = ["clear", "land", "stats", "pinit", "pstep", "resolve", "glow", "cam", "proj", "present", "frame"];
const GRID: u32 = 512;
const CELLS: usize = 512 * 512;
const PARTICLES: u32 = 12288;
const PF: usize = 12;
/// The picture's buffer for the heads (s02_land.wgsl's SW x SH).
const SCREEN: usize = 640 * 360;
/// The state: heights, three trails, the glow (128² rgb), the heads'
/// picture (rgb), the info block (camera, valley, waterlines).
const STATE: usize = 4 * CELLS + 3 * 16384 + 3 * SCREEN + 64;
const ACC: usize = 3 * CELLS + 3 * SCREEN;
/// Most steps and survey rows in one frame (a slow frame catches up over
/// the next few).
const BURST: u32 = 6;
const ROWS: u32 = 48;

struct Gpus {
    k: super::s03::Kernels,
    cfg: wgpu::Buffer,
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
}

#[derive(Default)]
pub struct Land {
    g: Option<Gpus>,
    rows: u32,
    released: bool,
    done: u32,
    last: f32,
    fresh: bool,
}

impl Compute for Land {
    fn open(&mut self, gpu: &Gpu) -> Result<(), String> {
        let p = plane();
        let mut net: Vec<f32> = Vec::with_capacity(3 * NP + 3 * NDATA + 8);
        net.extend(&p.theta);
        net.extend(&p.da);
        net.extend(&p.db);
        net.extend(p.data.iter().flatten());
        net.extend(p.gram());
        let cfg = compute::storage(gpu, "k02 cfg", 8);
        let plane = compute::storage(gpu, "k02 plane", net.len());
        gpu.queue.write_buffer(&plane, 0, bytemuck::cast_slice(&net));
        let parts = compute::storage(gpu, "k02 particles", PF * PARTICLES as usize);
        let acc = compute::storage(gpu, "k02 acc", ACC);
        let state = compute::storage(gpu, "k02 state", STATE);
        let metrics = compute::storage(gpu, "k02 metrics", 8);
        let k = super::s03::Kernels::new(gpu, "k02 land", SRC, &ENTRIES, &[&cfg, &plane, &parts, &acc, &state, &metrics]);
        self.g = Some(Gpus { k, cfg, state, metrics });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(g) = &self.g else { return };
        let mut list: Vec<(usize, u32)> = Vec::new();
        if self.fresh || t < self.last {
            self.rows = 0;
            self.released = false;
            self.done = 0;
            list.push((0, STATE.max(ACC) as u32));
        }
        self.fresh = false;
        self.last = t;
        // the survey: the rows due by now, a few dozen a frame at most
        let due = ((t / SURVEY).clamp(0.0, 1.0) * GRID as f32).ceil() as u32;
        let r0 = self.rows;
        let r1 = due.min(r0 + ROWS).min(GRID);
        let release = !self.released && t >= RELEASE && r1 >= GRID;
        let want = ((t - RELEASE).max(0.0) * RATE) as u32;
        let n = if self.released || release { want.saturating_sub(self.done).min(BURST) } else { 0 };
        let cfg = [t, r0 as f32, r1 as f32, self.done as f32, n as f32, len.max(1.0), 0.0, 0.0];
        gpu.queue.write_buffer(&g.cfg, 0, bytemuck::cast_slice(&cfg));
        if r1 > r0 {
            list.push((1, (r1 - r0) * GRID));
            if r1 >= GRID {
                list.push((2, 256));
            }
        }
        self.rows = r1;
        if release {
            list.push((3, PARTICLES));
            self.released = true;
        }
        // each step reads its number from its particle; the trails gather
        // every step's path
        for _ in 0..n {
            list.push((4, PARTICLES));
        }
        self.done += n;
        list.extend([(5, CELLS as u32), (6, 16384), (7, 1), (8, PARTICLES), (9, SCREEN as u32), (10, 256)]);
        g.k.run(encoder, &list, 64);
    }

    fn state(&self) -> &wgpu::Buffer {
        match &self.g {
            Some(g) => &g.state,
            None => super::s03::missing(),
        }
    }

    fn metrics(&self) -> &wgpu::Buffer {
        match &self.g {
            Some(g) => &g.metrics,
            None => super::s03::missing(),
        }
    }
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Land::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_landscape_has_two_valleys_and_a_plateau() {
        let p = super::plane();
        let (start, a, b) = (p.loss(0.0, 0.0), p.loss(1.0, 0.0), p.loss(0.0, 1.0));
        let mirror = p.loss(-1.0, 0.0);
        eprintln!("plane: start {start} A {a} B {b} mirror {mirror}");
        assert!(a < super::FOUND && b < super::FOUND && a < b);
        assert!((start - 1.0).abs() < 0.1, "the start is the plateau (the output near zero)");
        assert!(mirror > 3.0, "the mirror of a solution answers everything wrong");
    }

    #[test]
    fn it_learns_and_is_deterministic() {
        let mut a = super::new();
        a.step_to(super::RELEASE, 22.0);
        let start = a.metrics();
        for t in [4.0, 6.0, 8.0, 12.0, 16.0, 22.0] {
            a.step_to(t, 22.0);
            eprintln!("t {t}: {:?}", a.metrics());
        }
        let end = a.metrics();
        assert!(end.loss < start.loss * 0.5, "{start:?} -> {end:?}");
        assert!(end.accuracy > start.accuracy);
        let mut b = super::new();
        b.step_to(9.3, 22.0);
        b.step_to(22.0, 22.0);
        assert_eq!(a.metrics(), b.metrics());
    }

    #[test]
    fn momentum_and_adam_leave_the_plateau_before_sgd() {
        // 24 starts on the plateau, each tried by all three optimisers
        let p = super::plane();
        let mut rng = seed::Rng::new(5);
        let starts: Vec<[f32; 2]> = (0..24).map(|_| super::seed_start(&mut rng)).collect();
        let mut ws: Vec<super::Walker> = (0..72).map(|i| super::Walker { p: starts[i / 3], ..Default::default() }).collect();
        let mut left = [0usize; 3];
        for k in 1..=60u32 {
            for (i, wk) in ws.iter_mut().enumerate() {
                let g = p.grad(wk.p[0], wk.p[1], &super::batch(k, i));
                super::step(i % 3, k, wk, g);
            }
            if k % 30 == 0 {
                left = [0, 1, 2].map(|kind| ws.iter().skip(kind).step_by(3).filter(|w| p.loss(w.p[0], w.p[1]) < 0.6).count());
                eprintln!("left the plateau after {k} steps (of 24): sgd {} momentum {} adam {}", left[0], left[1], left[2]);
            }
        }
        // after 60 steps (a second of the film) SGD is still stuck on the plateau
        assert!(left[1] >= 3 * left[0] && left[2] >= 3 * left[0] && left[1].min(left[2]) > left[0] + 4, "{left:?}");
    }
}
