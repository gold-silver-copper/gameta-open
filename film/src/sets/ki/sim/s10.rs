//! Scene 10 (diffusion): a denoising network learns machines, live, then
//! draws new ones out of static.
//!
//! The data: a pool of 4096 pictures of machines, 32×32 RGB, drawn on the
//! GPU (gears with 6 to 12 teeth and 3 to 6 spokes, clock faces at any
//! time, propellers of 2 to 5 blades, spanners; each its own size, place,
//! turn and colours). The model: an MLP, 3104 → 512 → 512 → 3072 with SiLU
//! (3.4 million weights), told the noise level as waves of its log
//! signal-to-noise, on a cosine schedule. It predicts the clean picture
//! itself from the noisy one (scaled to unit variance): through a middle
//! that narrow no static can pass, so what it draws is clean, if soft.
//! Training: Adam on batches of 64 pictures of the pool at random noise
//! levels, 1024 steps, warmed up and cosine-decayed, with plain squared
//! error; all on the GPU from fresh random weights each time the shot
//! plays, a few steps a frame in one compute pass (the products split along
//! k so a small output still fills the GPU). While it trains, 64 probes
//! (pictures of the pool at fixed noise) show its guess at the clean
//! picture, sharpening as the loss falls.
//!
//! Then it samples: 64 pictures from pure static by DDIM (64 steps, the
//! clean guess clipped to the pictures' range), a grid of LED panels
//! clearing. Each sample is measured against all 4096 pictures it learned
//! from; of the half farthest from their nearest, the crispest is chosen.
//! The sampler is deterministic, so a second run from the same static
//! draws the same pictures again: the camera watches the chosen one form,
//! huge, and then its nearest picture in the pool beside it, which is not
//! it.
//!
//! The CPU Sim is the score's stand-in: the same method at toy size (8×8
//! grey gears, one hidden layer of 48, 600 steps, 16 samples) on the same
//! clock.
//!
//! metrics: loss the training loss (a running mean), accuracy one minus it
//! over 0.25 (the share of the data's variance explained), step training steps
//! plus sampling steps, event a pulse as each run of samples completes and
//! at the reveal, extra [phase 0 training 1 the grid 2 the close-up,
//! progress in it, the chosen sample, its distance to its nearest].

use seed::Rng;

use crate::sets::ki::compute::{self, Compute};

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn gauss(r: &mut Rng) -> f32 {
    let u = r.unit().max(1e-7);
    let v = r.unit();
    (-2.0 * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos()
}

// ---------- the clock both share (fractions of the shot) ----------

/// Training runs from here to TRAIN_END, at a steady rate.
pub const TRAIN_START: f32 = 0.02;
pub const TRAIN_END: f32 = 0.38;
/// The grid's sampling, and the close-up's (the same static, again).
pub const RUNS: [(f32, f32); 2] = [(0.41, 0.62), (0.68, 0.86)];
/// The nearest training picture comes out beside the chosen sample.
pub const REVEAL: f32 = 0.875;

fn train_due(f: f32, total: usize) -> usize {
    (((f - TRAIN_START) / (TRAIN_END - TRAIN_START)).clamp(0.0, 1.0) * total as f32) as usize
}
fn sample_due(f: f32, run: usize, steps: usize) -> usize {
    let (a, b) = RUNS.get(run).copied().unwrap_or((2.0, 3.0));
    (smooth(a, b, f) * steps as f32).round() as usize
}

/// The cosine schedule's ᾱ at level t (0 clean, 1 static).
fn abar(t: f32) -> f32 {
    let c = ((t.clamp(0.0, 1.0) + 0.008) / 1.008 * std::f32::consts::FRAC_PI_2).cos();
    (c * c).clamp(1e-5, 0.99999)
}
/// c_in, c_skip, c_out: it predicts the clean picture (see s10_net.wgsl).
fn pre(a: f32) -> [f32; 3] {
    let s2 = a * 0.25 + 1.0 - a;
    [1.0 / s2.sqrt(), 0.0, 1.0]
}
/// Sampling step k's level, from 0.998 (k = 0) to 0 (k = steps).
fn tlevel(k: usize, steps: usize) -> f32 {
    (1.0 - k as f32 / steps as f32) * 0.998
}
fn lr_at(k: usize, total: usize, peak: f32) -> f32 {
    let warm = ((k + 1) as f32 / 40.0).min(1.0);
    let c = 0.5 * (1.0 + (std::f32::consts::PI * k as f32 / total as f32).cos());
    peak * warm * (0.05 + 0.95 * c)
}
fn event_at(t: f32, at: f32) -> f32 {
    (1.0 - (t - at) * 1.5).clamp(0.0, 1.0)
}

// ---------- the CPU stand-in: the same method, toy-sized ----------

const CS: usize = 8;
const CD: usize = CS * CS;
const CE: usize = 8;
const CIN: usize = CD + CE;
const CH: usize = 48;
const CB: usize = 16;
const CTRAIN: usize = 600;
const CNS: usize = 32;
const CPOOL: u64 = 512;
// weights: w1 (CH × CIN), b1, w2 (CD × CH), b2
const CW2: usize = CH * CIN + CH;
const CP: usize = CW2 + CD * CH + CD;

/// Toy picture n: an 8×8 grey gear, −1..1.
fn toy(n: u64) -> Vec<f32> {
    let mut r = Rng::new(0x5d1f_0000 + n);
    let teeth = 4.0 + (r.unit() * 5.0).floor();
    let rr = r.range(0.45, 0.7);
    let turn = r.range(0.0, std::f32::consts::TAU);
    let (cx, cy) = (r.range(-0.15, 0.15), r.range(-0.15, 0.15));
    (0..CD)
        .map(|i| {
            let x = ((i % CS) as f32 + 0.5) / CS as f32 * 2.0 - 1.0 - cx;
            let y = ((i / CS) as f32 + 0.5) / CS as f32 * 2.0 - 1.0 - cy;
            let rad = (x * x + y * y).sqrt();
            let outer = rr + if (y.atan2(x) * teeth + turn).cos() > 0.0 { 0.18 } else { 0.0 };
            if rad < outer && rad > 0.15 { 0.9 } else { -0.7 }
        })
        .collect()
}

fn temb_cpu(a: f32) -> [f32; CE] {
    let l = (a / (1.0 - a)).ln();
    let mut e = [0.0; CE];
    for (j, o) in e.iter_mut().enumerate() {
        let f = (2.0f32).powf((j / 2) as f32 * 0.8 - 3.0);
        *o = match j {
            0 => l / 8.0,
            _ if j % 2 == 0 => (l * f).sin(),
            _ => (l * f).cos(),
        };
    }
    e
}

fn silu(z: f32) -> f32 {
    z / (1.0 + (-z).exp())
}
fn dsilu(z: f32) -> f32 {
    let s = 1.0 / (1.0 + (-z).exp());
    s * (1.0 + z * (1.0 - s))
}

struct Toy {
    w: Vec<f32>,
    m: Vec<f32>,
    v: Vec<f32>,
}

impl Toy {
    fn new() -> Toy {
        let mut r = Rng::new(1010);
        let w = (0..CP)
            .map(|i| match i {
                _ if i < CH * CIN => r.bipolar() * (3.0 / CIN as f32).sqrt(),
                _ if i >= CW2 && i < CW2 + CD * CH => r.bipolar() * (3.0 / CH as f32).sqrt() * 0.5,
                _ => 0.0,
            })
            .collect();
        Toy { w, m: vec![0.0; CP], v: vec![0.0; CP] }
    }
    /// The hidden layer's pre-activations and the output, for input x.
    fn forward(&self, x: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let (w1, rest) = self.w.split_at(CH * CIN);
        let (b1, rest) = rest.split_at(CH);
        let (w2, b2) = rest.split_at(CD * CH);
        let z: Vec<f32> = w1.chunks(CIN).zip(b1).map(|(row, b)| row.iter().zip(x).map(|(w, x)| w * x).sum::<f32>() + b).collect();
        let y = w2.chunks(CH).zip(b2).map(|(row, b)| row.iter().zip(&z).map(|(w, z)| w * silu(*z)).sum::<f32>() + b).collect();
        (z, y)
    }
    /// One Adam step on a batch; returns the batch's loss.
    fn train(&mut self, k: usize, rng: &mut Rng) -> f32 {
        let mut grad = vec![0.0f32; CP];
        let mut loss = 0.0;
        for _ in 0..CB {
            let x0 = toy(rng.next_u64() % CPOOL);
            let a = abar(rng.range(0.002, 0.998));
            let [ci, cs, co] = pre(a);
            let xt: Vec<f32> = x0.iter().map(|x| a.sqrt() * x + (1.0 - a).sqrt() * gauss(rng)).collect();
            let input: Vec<f32> = xt.iter().map(|x| x * ci).chain(temb_cpu(a)).collect();
            let (z, y) = self.forward(&input);
            let dy: Vec<f32> = y.iter().zip(&x0).zip(&xt).map(|((y, x0), xt)| y - (x0 - cs * xt) / co).collect();
            loss += dy.iter().map(|d| d * d).sum::<f32>() / (CD * CB) as f32;
            let (g1, rest) = grad.split_at_mut(CH * CIN);
            let (gb1, rest) = rest.split_at_mut(CH);
            let (g2, gb2) = rest.split_at_mut(CD * CH);
            let w2 = self.w.get(CW2..CW2 + CD * CH).unwrap_or(&[]);
            let mut dz = vec![0.0f32; CH];
            for ((row, wrow), (d, gb)) in g2.chunks_mut(CH).zip(w2.chunks(CH)).zip(dy.iter().zip(gb2.iter_mut())) {
                let d = d * 2.0 / (CD * CB) as f32;
                *gb += d;
                for (((g, w), z), dzj) in row.iter_mut().zip(wrow).zip(&z).zip(dz.iter_mut()) {
                    *g += d * silu(*z);
                    *dzj += d * w;
                }
            }
            for ((row, gb), (dzj, z)) in g1.chunks_mut(CIN).zip(gb1.iter_mut()).zip(dz.iter().zip(&z)) {
                let d = dzj * dsilu(*z);
                *gb += d;
                for (g, x) in row.iter_mut().zip(&input) {
                    *g += d * x;
                }
            }
        }
        let lr = lr_at(k, CTRAIN, 4e-3);
        let (bc1, bc2) = (1.0 - 0.9f32.powi(k as i32 + 1), 1.0 - 0.99f32.powi(k as i32 + 1));
        for (((w, m), v), g) in self.w.iter_mut().zip(self.m.iter_mut()).zip(self.v.iter_mut()).zip(&grad) {
            *m = 0.9 * *m + 0.1 * g;
            *v = 0.99 * *v + 0.01 * g * g;
            *w -= lr * (*m / bc1) / ((*v / bc2).sqrt() + 1e-8);
        }
        loss
    }
    /// One DDIM step of a sample from level t to tn.
    fn ddim(&self, x: &mut [f32], t: f32, tn: f32) {
        let a = abar(t);
        let [ci, cs, co] = pre(a);
        let input: Vec<f32> = x.iter().map(|x| x * ci).chain(temb_cpu(a)).collect();
        let (_, f) = self.forward(&input);
        let an = abar(tn);
        for (x, f) in x.iter_mut().zip(f) {
            let x0 = (cs * *x + co * f).clamp(-1.0, 1.0);
            *x = if tn <= 0.0 { x0 } else { an.sqrt() * x0 + (1.0 - an).sqrt() * (*x - a.sqrt() * x0) / (1.0 - a).sqrt() };
        }
    }
}

pub struct Diffusion {
    net: Toy,
    rng: Rng,
    t: f32,
    trained: usize,
    loss: f32,
    run: usize,
    sdone: usize,
    xs: Vec<Vec<f32>>,
    sampled: usize,
    event_t: f32,
    revealed: bool,
}

impl Diffusion {
    fn fresh() -> Diffusion {
        Diffusion { net: Toy::new(), rng: Rng::new(0xd1ff), t: 0.0, trained: 0, loss: 1.0, run: 0, sdone: 0, xs: Vec::new(), sampled: 0, event_t: -10.0, revealed: false }
    }
    fn phase(&self) -> (f32, f32) {
        match self.run {
            0 => (0.0, self.trained as f32 / CTRAIN as f32),
            r => (r as f32, self.sdone as f32 / CNS as f32),
        }
    }
}

impl super::Sim for Diffusion {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Diffusion::fresh();
        }
        self.t = t;
        let f = t / len.max(1e-3);
        while self.trained < train_due(f, CTRAIN) {
            let l = self.net.train(self.trained, &mut self.rng);
            self.loss = if self.trained == 0 { l } else { self.loss + (l - self.loss) * 0.04 };
            self.trained += 1;
        }
        // the runs in turn, each finished before the next begins
        for (r, &(start, _)) in RUNS.iter().enumerate() {
            if f >= start && self.run == r && self.trained >= CTRAIN && (r == 0 || self.sdone == CNS) {
                self.run = r + 1;
                self.sdone = 0;
                let mut seeds = Rng::new(7);
                self.xs = (0..CB).map(|_| (0..CD).map(|_| gauss(&mut seeds)).collect()).collect();
            }
            if self.run == r + 1 {
                let due = sample_due(f, r, CNS);
                while self.sdone < due {
                    let (tc, tn) = (tlevel(self.sdone, CNS), if self.sdone + 1 == CNS { 0.0 } else { tlevel(self.sdone + 1, CNS) });
                    for x in &mut self.xs {
                        self.net.ddim(x, tc, tn);
                    }
                    self.sdone += 1;
                    if self.sdone == CNS {
                        self.sampled += 1;
                        self.event_t = t;
                    }
                }
            }
        }
        if f >= REVEAL && !self.revealed {
            self.revealed = true;
            self.event_t = t;
        }
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let (phase, progress) = self.phase();
        super::Metrics {
            loss: self.loss,
            accuracy: (1.0 - self.loss / 0.25).clamp(0.0, 1.0),
            step: (self.trained + self.sampled * CNS + if self.run > 0 { self.sdone } else { 0 }) as f32,
            event: event_at(self.t, self.event_t),
            extra: [phase, progress, 0.0, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Diffusion::fresh())
}

// ---------- the GPU: the real size ----------

pub const D: usize = 32 * 32 * 3;
const E: usize = 32;
const DIN: usize = D + E;
pub const H: usize = 512;
/// The batch, and the samples: one LED panel each.
pub const B: usize = 64;
pub const POOL: usize = 4096;
pub const TRAIN: usize = 1024;
/// The loss's history: one in LSTRIDE steps, 256 in all.
const LSTRIDE: usize = TRAIN / 256;
pub const NS: usize = 64;
const LR: f32 = 1.2e-3;

// net: the weights, their gradients, Adam's two moments, a batch's activations
const W1: usize = 0;
const B1: usize = W1 + H * DIN;
const W2: usize = B1 + H;
const B2: usize = W2 + H * H;
const W3: usize = B2 + H;
const B3: usize = W3 + D * H;
pub const P: usize = B3 + D;
const GR: usize = P;
const AM: usize = 2 * P;
const AV: usize = 3 * P;
const X: usize = 4 * P;
const Z1: usize = X + DIN * B;
const A1: usize = Z1 + H * B;
const Z2: usize = A1 + H * B;
const A2: usize = Z2 + H * B;
const Y: usize = A2 + H * B;
const T: usize = Y + D * B;
const DY: usize = T + D * B;
const DZ2: usize = DY + D * B;
const DZ1: usize = DZ2 + H * B;
/// The parts of a product split along k, before k_fin adds them.
const SK: usize = DZ1 + H * B;
const SPLIT: usize = 8;
pub const NET: usize = SK + SPLIT * D * B;

// gstate: the 64 panels (x_t, or the probes' guesses), the nearest
// training picture, the loss's history, a few numbers, every sample's
// nearest distance and picture
pub const NNIMG: usize = B * D;
pub const HIST: usize = NNIMG + D;
pub const MISC: usize = HIST + 512;
pub const NNALL: usize = MISC + 32;
pub const ST: usize = NNALL + 128;

fn header() -> String {
    let c = [
        ("D", D),
        ("DIN", DIN),
        ("H", H),
        ("B", B),
        ("POOL", POOL),
        ("P", P),
        ("B1", B1),
        ("W2", W2),
        ("B2", B2),
        ("W3", W3),
        ("B3", B3),
        ("GR", GR),
        ("AM", AM),
        ("AV", AV),
        ("X", X),
        ("Y", Y),
        ("T", T),
        ("DY", DY),
        ("HIST", HIST),
        ("SK", SK),
        ("MISC", MISC),
        ("NNALL", NNALL),
        ("NNIMG", NNIMG),
    ];
    c.iter().map(|(n, v)| format!("const {n}: u32 = {v}u;\n")).collect()
}

/// A matrix product's numbers for k_mm (or a row sum's for k_rowsum).
#[allow(clippy::too_many_arguments)]
fn mm(m: usize, n: usize, k: usize, a: (usize, usize, usize), b: (usize, usize, usize), c: (usize, usize, usize), mode: usize, o1: usize, o2: usize) -> [u32; 16] {
    [m, n, k, a.0, a.1, a.2, b.0, b.1, b.2, c.0, c.1, c.2, mode, o1, o2, 0].map(|v| v as u32)
}

/// The network's eleven products, forward and back.
#[derive(Clone, Copy)]
enum Op {
    F1,
    F2,
    F3,
    G3w,
    G3b,
    G2a,
    G2w,
    G2b,
    G1a,
    G1w,
    G1b,
}

const OPS: [Op; 11] = [Op::F1, Op::F2, Op::F3, Op::G3w, Op::G3b, Op::G2a, Op::G2w, Op::G2b, Op::G1a, Op::G1w, Op::G1b];

impl Op {
    fn desc(self) -> [u32; 16] {
        match self {
            Op::F1 => mm(H, B, DIN, (W1, DIN, 1), (X, 1, DIN), (Z1, 1, H), 1, B1, A1),
            Op::F2 => mm(H, B, H, (W2, H, 1), (A1, 1, H), (Z2, 1, H), 1, B2, A2),
            Op::F3 => mm(D, B, H, (W3, H, 1), (A2, 1, H), (Y, 1, D), 3, B3, 0),
            Op::G3w => mm(D, H, B, (DY, 1, D), (A2, H, 1), (GR + W3, H, 1), 0, 0, 0),
            Op::G3b => mm(D, B, 0, (DY, 1, D), (0, 0, 0), (GR + B3, 0, 0), 0, 0, 0),
            Op::G2a => mm(H, B, D, (W3, 1, H), (DY, 1, D), (DZ2, 1, H), 2, Z2, 0),
            Op::G2w => mm(H, H, B, (DZ2, 1, H), (A1, H, 1), (GR + W2, H, 1), 0, 0, 0),
            Op::G2b => mm(H, B, 0, (DZ2, 1, H), (0, 0, 0), (GR + B2, 0, 0), 0, 0, 0),
            Op::G1a => mm(H, B, H, (W2, 1, H), (DZ2, 1, H), (DZ1, 1, H), 2, Z1, 0),
            Op::G1w => mm(H, DIN, B, (DZ1, 1, H), (X, DIN, 1), (GR + W1, DIN, 1), 0, 0, 0),
            Op::G1b => mm(H, B, 0, (DZ1, 1, H), (0, 0, 0), (GR + B1, 0, 0), 0, 0, 0),
        }
    }
    /// The parts its k is split into: the products with a long k and a
    /// small output would leave most of the GPU idle.
    fn parts(self) -> u32 {
        match self {
            Op::F1 | Op::G2a => 8,
            Op::F2 | Op::G1a => 4,
            Op::F3 => 2,
            _ => 1,
        }
    }
    fn rowsum(self) -> bool {
        matches!(self, Op::G3b | Op::G2b | Op::G1b)
    }
    fn groups(self) -> [u32; 3] {
        let d = self.desc();
        let (m, n) = (d.first().copied().unwrap_or(0), d.get(1).copied().unwrap_or(0));
        if self.rowsum() { [m.div_ceil(256), 1, 1] } else { [m.div_ceil(64), n.div_ceil(64), self.parts()] }
    }
}

#[derive(Clone, Copy)]
enum K {
    Init,
    Pool,
    In,
    Dy,
    Lsum,
    Adam,
    Out,
    Sinit,
    Nn,
    Sel,
    Met,
}

enum Act {
    Clk(usize),
    Op(Op),
    Run(K, [u32; 3]),
}

type Kernel = (wgpu::ComputePipeline, Vec<wgpu::BindGroup>);

struct Gpu10 {
    st: wgpu::Buffer,
    plan: wgpu::Buffer,
    met: wgpu::Buffer,
    mm: Kernel,
    rowsum: Kernel,
    fin: Kernel,
    k: Vec<Kernel>,
}

pub struct DiffusionGpu {
    g: Option<Gpu10>,
    t: f32,
    fresh: bool,
    pooled: usize,
    nn: usize,
    frame: usize,
    trained: usize,
    run: usize,
    sdone: usize,
    sampled: usize,
    chosen: bool,
    revealed: bool,
    event_t: f32,
}

const CLK: usize = 16;
/// The most work one frame may queue: a long GPU job stalls the machine.
const FRAME_TRAIN: usize = 4;
const FRAME_SAMPLE: usize = 8;
const POOL_SLICES: usize = 8;
const NN_SLICES: usize = 4;
/// A slot of the plan or of the products' numbers (256 bytes, the binding
/// alignment), and the plan's slots: more than one frame's blocks.
const SLOT: usize = 64;
const SLOTS: usize = 32;

/// A bind group of whole buffers, and slot i of one more.
fn bind(gpu: &gpu::Gpu, p: &wgpu::ComputePipeline, bufs: &[(u32, &wgpu::Buffer)], slot: Option<(u32, &wgpu::Buffer, usize)>) -> wgpu::BindGroup {
    let mut entries: Vec<wgpu::BindGroupEntry> = bufs.iter().map(|(b, buf)| wgpu::BindGroupEntry { binding: *b, resource: buf.as_entire_binding() }).collect();
    if let Some((at, buf, i)) = slot {
        let resource = wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: buf, offset: (i * SLOT * 4) as u64, size: wgpu::BufferSize::new((SLOT * 4) as u64) });
        entries.push(wgpu::BindGroupEntry { binding: at, resource });
    }
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &p.get_bind_group_layout(0), entries: &entries })
}

fn run(c: &mut wgpu::ComputePass, p: &Kernel, slot: usize, n: [u32; 3]) {
    if let Some(b) = p.1.get(slot).or(p.1.first()) {
        c.set_pipeline(&p.0);
        c.set_bind_group(0, b, &[]);
        c.dispatch_workgroups(n[0], n[1], n[2]);
    }
}

fn groups(n: usize) -> [u32; 3] {
    [(n as u32).div_ceil(256), 1, 1]
}

impl DiffusionGpu {
    /// One training step's work, on clock block j.
    fn train_step(acts: &mut Vec<Act>, j: usize, k: usize) {
        acts.push(Act::Clk(j));
        acts.push(Act::Run(K::In, groups(DIN * B)));
        acts.extend([Op::F1, Op::F2, Op::F3].map(Act::Op));
        acts.push(Act::Run(K::Dy, groups(D * B)));
        // the loss is summed (one slow workgroup) every LSTRIDE steps
        if k % LSTRIDE == 0 {
            acts.push(Act::Run(K::Lsum, [1, 1, 1]));
        }
        acts.extend([Op::G3w, Op::G3b, Op::G2a, Op::G2w, Op::G2b, Op::G1a, Op::G1w, Op::G1b].map(Act::Op));
        acts.push(Act::Run(K::Adam, groups(P)));
    }
    /// The forward pass and what is made of its answer, on clock block j.
    fn answer(acts: &mut Vec<Act>, j: usize) {
        acts.push(Act::Clk(j));
        acts.push(Act::Run(K::In, groups(DIN * B)));
        acts.extend([Op::F1, Op::F2, Op::F3].map(Act::Op));
        acts.push(Act::Run(K::Out, groups(D * B)));
    }
}

impl Compute for DiffusionGpu {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let net = compute::storage(gpu, "diff net", NET);
        let pool = compute::storage(gpu, "diff pool", POOL * D);
        let st = compute::storage(gpu, "diff state", ST);
        // each product's numbers, and each clock block, in a 256-byte slot
        // of its own, bound by a bind group of its own: the whole frame is
        // one compute pass (a pass or a copy apiece cost more than the work)
        let ops = compute::storage(gpu, "diff ops", SLOT * OPS.len());
        let mut descs = vec![0u32; SLOT * OPS.len()];
        for (o, d) in OPS.iter().zip(descs.chunks_mut(SLOT)) {
            let mut v = o.desc();
            if let Some(p) = v.last_mut() {
                *p = o.parts();
            }
            for (x, y) in d.iter_mut().zip(v) {
                *x = y;
            }
        }
        gpu.queue.write_buffer(&ops, 0, bytemuck::cast_slice(&descs));
        let plan = compute::storage(gpu, "diff plan", SLOT * SLOTS);
        let met = compute::storage(gpu, "diff met", 8);
        let aux = compute::storage(gpu, "diff aux", B * POOL);
        let src = format!("{}{}", header(), include_str!("s10_net.wgsl"));
        // a pipeline, and its bind groups: one per slot of `sliced` at binding 3 or 4
        let make = |entry: &str, bufs: &[(u32, &wgpu::Buffer)], sliced: Option<(u32, &wgpu::Buffer, usize)>| {
            let p = compute::pipeline(gpu, entry, &src, entry);
            let b = match sliced {
                Some((at, buf, n)) => (0..n).map(|i| bind(gpu, &p, bufs, Some((at, buf, i)))).collect(),
                None => vec![bind(gpu, &p, bufs, None)],
            };
            (p, b)
        };
        let by_op = Some((3, &ops, OPS.len()));
        let mm = make("k_mm", &[(0, &net)], by_op);
        let rowsum = make("k_rowsum", &[(0, &net)], by_op);
        let fin = make("k_fin", &[(0, &net)], by_op);
        let by_clk = Some((4, &plan, SLOTS));
        // in K's order
        let k = vec![
            make("k_init", &[(0, &net)], None),
            make("k_pool", &[(1, &pool)], by_clk),
            make("k_in", &[(0, &net), (1, &pool), (2, &st)], by_clk),
            make("k_dy", &[(0, &net)], None),
            make("k_lsum", &[(0, &net), (2, &st)], by_clk),
            make("k_adam", &[(0, &net)], by_clk),
            make("k_out", &[(0, &net), (2, &st)], by_clk),
            make("k_sinit", &[(2, &st)], by_clk),
            make("k_nn", &[(1, &pool), (2, &st), (6, &aux)], by_clk),
            make("k_sel", &[(1, &pool), (2, &st), (6, &aux)], None),
            make("k_met", &[(2, &st), (5, &met)], by_clk),
        ];
        self.g = Some(Gpu10 { st, plan, met, mm, rowsum, fin, k });
        Ok(())
    }
    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(g) = &self.g else { return };
        let f = t / len.max(1e-3);
        let mut blocks: Vec<[f32; CLK]> = Vec::new();
        let mut acts: Vec<Act> = Vec::new();
        if self.fresh || t < self.t {
            self.fresh = false;
            self.trained = 0;
            self.run = 0;
            self.sdone = 0;
            self.sampled = 0;
            self.chosen = false;
            self.revealed = false;
            self.event_t = -10.0;
            self.nn = 0;
            acts.push(Act::Run(K::Init, groups(P)));
        }
        self.t = t;
        // training: on its clock, catching up at once if it fell behind
        // the pool, an eighth a frame
        if self.pooled < POOL_SLICES {
            let mut b = [0.0; CLK];
            b[13] = self.pooled as f32;
            blocks.push(b);
            acts.push(Act::Clk(blocks.len() - 1));
            acts.push(Act::Run(K::Pool, groups(POOL * 1024 / POOL_SLICES)));
            self.pooled += 1;
        }
        // training: on its clock, never more than a few steps a frame
        // (a long GPU job stalls the whole machine)
        let due = if self.pooled < POOL_SLICES { 0 } else { train_due(f, TRAIN) };
        let n = due.min(self.trained + FRAME_TRAIN);
        while self.trained < n {
            let k = self.trained;
            let (bc1, bc2) = (1.0 - 0.9f32.powi(k as i32 + 1), 1.0 - 0.99f32.powi(k as i32 + 1));
            let hist = (k / LSTRIDE) as f32;
            blocks.push([0.0, k as f32, lr_at(k, TRAIN, LR), bc1, bc2, 0.0, 0.0, 0.0, hist, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
            Self::train_step(&mut acts, blocks.len() - 1, k);
            self.trained += 1;
            if self.trained % (TRAIN / 6) == 0 {
                self.event_t = t;
            }
        }
        self.frame += 1;
        if self.run == 0 && self.frame % 3 == 0 {
            // the probes: its guesses at 64 pictures through the noise
            let mut b = [0.0; CLK];
            b[0] = 1.0;
            blocks.push(b);
            Self::answer(&mut acts, blocks.len() - 1);
        }
        for (r, &(start, _)) in RUNS.iter().enumerate() {
            if f >= start && self.run == r && self.trained >= TRAIN && (r == 0 || self.chosen) {
                self.run = r + 1;
                self.sdone = 0;
                let mut b = [0.0; CLK];
                b[7] = 7.0;
                blocks.push(b);
                acts.push(Act::Clk(blocks.len() - 1));
                acts.push(Act::Run(K::Sinit, groups(D * B)));
            }
        }
        if self.run > 0 {
            let due = sample_due(f, self.run - 1, NS).min(self.sdone + FRAME_SAMPLE);
            while self.sdone < due {
                let tn = if self.sdone + 1 == NS { 0.0 } else { tlevel(self.sdone + 1, NS) };
                let mut b = [0.0; CLK];
                b[0] = 2.0;
                b[5] = tlevel(self.sdone, NS);
                b[6] = tn;
                blocks.push(b);
                Self::answer(&mut acts, blocks.len() - 1);
                self.sdone += 1;
                if self.sdone == NS {
                    self.sampled += 1;
                    self.event_t = t;
                }
            }
            // every sample against the whole pool, a quarter a frame
            if self.run == 1 && self.sdone == NS && !self.chosen {
                let mut b = [0.0; CLK];
                b[13] = self.nn as f32;
                blocks.push(b);
                acts.push(Act::Clk(blocks.len() - 1));
                acts.push(Act::Run(K::Nn, [(POOL / NN_SLICES / 64) as u32, 1, 1]));
                self.nn += 1;
                if self.nn == NN_SLICES {
                    self.chosen = true;
                    acts.push(Act::Run(K::Sel, [1, 1, 1]));
                }
            }
        }
        if f >= REVEAL && !self.revealed {
            self.revealed = true;
            self.event_t = t;
        }
        let (phase, progress) = match self.run {
            0 => (0.0, self.trained as f32 / TRAIN as f32),
            r => (r as f32, self.sdone as f32 / NS as f32),
        };
        let steps = self.trained + self.sampled * NS + if self.run > 0 && self.sdone < NS { self.sdone } else { 0 };
        let mut b = [0.0; CLK];
        b[9] = phase;
        b[10] = progress;
        b[11] = event_at(t, self.event_t);
        b[12] = steps as f32;
        blocks.push(b);
        acts.push(Act::Clk(blocks.len() - 1));
        acts.push(Act::Run(K::Met, [1, 1, 1]));

        let mut flat = vec![0.0f32; SLOT * SLOTS];
        for (d, b) in flat.chunks_mut(SLOT).zip(&blocks) {
            for (x, y) in d.iter_mut().zip(b) {
                *x = *y;
            }
        }
        gpu.queue.write_buffer(&g.plan, 0, bytemuck::cast_slice(&flat));
        let mut c = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("diffusion"), timestamp_writes: None });
        // the clock block the next kernels read; past the plan, nothing runs
        let mut slot = Some(0);
        for a in acts {
            match a {
                Act::Clk(j) => slot = (j < SLOTS).then_some(j),
                Act::Op(o) => {
                    let i = OPS.iter().position(|x| std::mem::discriminant(x) == std::mem::discriminant(&o)).unwrap_or(0);
                    run(&mut c, if o.rowsum() { &g.rowsum } else { &g.mm }, i, o.groups());
                    if o.parts() > 1 {
                        let d = o.desc();
                        let mn = d.first().copied().unwrap_or(0) as usize * d.get(1).copied().unwrap_or(0) as usize;
                        run(&mut c, &g.fin, i, groups(mn));
                    }
                }
                Act::Run(k, n) => {
                    if let (Some(p), Some(j)) = (g.k.get(k as usize), slot) {
                        run(&mut c, p, j, n);
                    }
                }
            }
        }
    }
    fn state(&self) -> &wgpu::Buffer {
        match &self.g {
            Some(g) => &g.st,
            None => std::process::abort(),
        }
    }
    fn metrics(&self) -> &wgpu::Buffer {
        match &self.g {
            Some(g) => &g.met,
            None => std::process::abort(),
        }
    }
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(DiffusionGpu { g: None, t: 0.0, fresh: true, pooled: 0, nn: 0, frame: 0, trained: 0, run: 0, sdone: 0, sampled: 0, chosen: false, revealed: false, event_t: -10.0 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_learns_then_draws_deterministically() {
        let mut a = new();
        a.step_to(0.05 * 24.0, 24.0);
        let early = a.metrics();
        a.step_to(0.4 * 24.0, 24.0);
        let trained = a.metrics();
        assert!(trained.loss < early.loss * 0.7, "the loss falls: {early:?} {trained:?}");
        assert_eq!(trained.step, CTRAIN as f32);
        a.step_to(0.63 * 24.0, 24.0);
        let grid = a.metrics();
        assert!(grid.extra[0] == 1.0 && grid.extra[1] == 1.0 && grid.step > trained.step, "{grid:?}");
        a.step_to(24.0, 24.0);
        let end = a.metrics();
        assert!(end.extra[0] == 2.0 && end.extra[1] == 1.0, "{end:?}");
        let mut b = new();
        b.step_to(24.0, 24.0);
        assert_eq!(end, b.metrics());
    }

    #[test]
    fn the_network_shader_compiles() {
        let src = format!("{}{}", header(), include_str!("s10_net.wgsl"));
        if let Err(e) = gpu::wgsl::check(&src) {
            panic!("{e}");
        }
    }

    #[test]
    fn the_gpu_layout_fits() {
        // each buffer within wgpu's default binding size, and the clock's
        // plan holds a whole catch-up
        assert!(NET * 4 <= 128 << 20 && POOL * D * 4 <= 128 << 20, "{NET}");
        // the plan holds the most one frame queues
        assert!(SLOTS >= 1 + FRAME_TRAIN + 1 + 2 + FRAME_SAMPLE + 1 + 1);
        assert_eq!(sample_due(1.0, 1, NS), NS);
        assert_eq!(train_due(TRAIN_END, TRAIN), TRAIN);
    }
}
