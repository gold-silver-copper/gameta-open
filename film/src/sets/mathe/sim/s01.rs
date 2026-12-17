//! Scene 01 (gauss): Galton's board. 4096 balls fall through sixteen rows
//! of pegs; at each peg a ball goes left or right with even odds, so the
//! bin it lands in counts its rights: Binomial(16, 1/2), mean 8 and
//! variance 16/4 = 4. The pile grows into de Moivre's and Gauss's bell, the
//! normal density with that mean and variance drawn over it, and the
//! variance measured from the pile converges to 4.
//!
//! The balls fall on the GPU (Galton below): each one's path is its own
//! hash, its flight computed where it is now, and it stops on the pile's top
//! as the last frame left it; the bins are counted with atomics. This Sim
//! is the score's stand-in and draws the variance's history: the same balls
//! in the same order, the variance of the first n for n on a log scale.
//!
//! data: [0..256) the variance of the first n balls, n = N^(k/255);
//! [256..273) the binomial's probabilities.
//! metrics: loss how far the measured variance is from 4 (relative),
//! accuracy 1 - the total variation distance between the pile and the
//! binomial, step the balls landed, event a pulse as balls land, extra
//! [variance, mean, landed fraction, distance].

/// Balls, rows of pegs, bins.
pub const N: u32 = 4096;
pub const ROWS: u32 = 16;
pub const BINS: usize = ROWS as usize + 1;
/// The ball's fall to the first peg, and one row's hop, seconds.
const DROP: f32 = 0.22;
const HOP: f32 = 0.075;
/// The fall in the bin: from the bin's mouth to about the pile's top.
const BIN_FALL: f32 = 0.42;

pub fn pcg(v: u32) -> u32 {
    let s = v.wrapping_mul(747796405).wrapping_add(2891336453);
    let w = ((s >> ((s >> 28) + 4)) ^ s).wrapping_mul(277803737);
    (w >> 22) ^ w
}

/// Ball `i`'s sixteen choices (bit k set: right at row k).
pub fn path(i: u32) -> u32 {
    pcg(i.wrapping_mul(2654435761).wrapping_add(0x1234567)) & 0xffff
}

/// When ball `i` is let go, in a shot `len` long: the first dozen one by
/// one, then more and more, all gone by 62% of the shot.
pub fn release(i: u32, len: f32) -> f32 {
    if i < 12 {
        return 0.5 + i as f32 * 0.2;
    }
    let w = (0.62 * len - 2.7).max(1.0);
    2.7 + w * ((i - 12) as f32 / (N - 12) as f32).sqrt()
}

fn landed_at(i: u32, len: f32) -> f32 {
    release(i, len) + DROP + ROWS as f32 * HOP + BIN_FALL
}

/// The binomial's probabilities.
pub fn binomial() -> [f64; BINS] {
    let mut p = [0.0; BINS];
    let mut c = 1.0f64;
    for (k, o) in p.iter_mut().enumerate() {
        *o = c / 65536.0;
        c = c * (16 - k) as f64 / (k + 1) as f64;
    }
    p
}

pub struct Board {
    t: f32,
    len: f32,
    /// The variance of the first n balls at n = N^(k/255).
    history: Vec<f32>,
    counts: [u32; BINS],
    landed: u32,
    last_land: f32,
}

fn stats(counts: &[u32; BINS]) -> (f32, f32, u32) {
    let n: u32 = counts.iter().sum();
    if n == 0 {
        return (0.0, 0.0, 0);
    }
    let mean = counts.iter().enumerate().map(|(k, c)| k as f64 * *c as f64).sum::<f64>() / n as f64;
    let var = counts.iter().enumerate().map(|(k, c)| (k as f64 - mean).powi(2) * *c as f64).sum::<f64>() / n as f64;
    (var as f32, mean as f32, n)
}

impl Board {
    fn fresh(len: f32) -> Board {
        let mut history = vec![0.0; 256];
        let mut counts = [0u32; BINS];
        let mut k = 0usize;
        for i in 0..N {
            if let Some(c) = counts.get_mut(path(i).count_ones() as usize) {
                *c += 1;
            }
            while k < 256 && (N as f32).powf(k as f32 / 255.0) <= (i + 1) as f32 + 0.5 {
                if let Some(h) = history.get_mut(k) {
                    *h = stats(&counts).0;
                }
                k += 1;
            }
        }
        Board { t: 0.0, len, history, counts: [0; BINS], landed: 0, last_land: -1.0 }
    }
}

impl super::Sim for Board {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t || len != self.len {
            *self = Board::fresh(len);
        }
        self.t = t;
        // balls land in order of release
        while self.landed < N && landed_at(self.landed, len) <= t {
            if let Some(c) = self.counts.get_mut(path(self.landed).count_ones() as usize) {
                *c += 1;
            }
            self.last_land = landed_at(self.landed, len);
            self.landed += 1;
        }
    }

    fn data(&self, out: &mut [f32]) {
        for (o, h) in out.iter_mut().zip(&self.history) {
            *o = *h;
        }
        for (o, p) in out.iter_mut().skip(256).zip(binomial()) {
            *o = p as f32;
        }
    }

    fn metrics(&self) -> super::Metrics {
        let (var, mean, n) = stats(&self.counts);
        let tv = if n == 0 {
            1.0
        } else {
            0.5 * self.counts.iter().zip(binomial()).map(|(c, p)| (*c as f64 / n as f64 - p).abs()).sum::<f64>() as f32
        };
        super::Metrics {
            loss: if n < 2 { 1.0 } else { (var - 4.0).abs() / 4.0 },
            accuracy: 1.0 - tv,
            step: n as f32,
            event: if self.last_land < 0.0 { 0.0 } else { (1.0 - (self.t - self.last_land) * 8.0).max(0.0) },
            extra: [var, mean, n as f32 / N as f32, tv],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Board::fresh(16.0))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    use super::*;

    #[test]
    fn the_pile_is_binomial_and_its_variance_converges_to_four() {
        let mut a = Board::fresh(20.0);
        a.step_to(3.0, 20.0);
        let early = a.metrics();
        assert!(early.step >= 1.0 && early.step < 20.0, "{}", early.step);
        a.step_to(19.9, 20.0);
        let end = a.metrics();
        assert_eq!(end.step, N as f32, "every ball has landed");
        // Binomial(16, 1/2): variance n p (1 - p) = 4, mean 8.
        let [var, mean, ..] = end.extra;
        assert!((var - 4.0).abs() < 0.3, "variance {var}");
        assert!((mean - 8.0).abs() < 0.15, "mean {mean}");
        assert!(end.accuracy > 0.95, "TV distance {}", 1.0 - end.accuracy);
        // the history ends where the pile does
        assert!((a.history[255] - var).abs() < 1e-4);
        // the probabilities sum to one, and the middle is C(16,8)/2^16
        let p = binomial();
        assert!((p.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert!((p[8] - 12870.0 / 65536.0).abs() < 1e-12);
        // deterministic, and stepping back starts over
        let mut b = Board::fresh(20.0);
        b.step_to(9.0, 20.0);
        b.step_to(19.9, 20.0);
        assert_eq!(b.metrics(), end);
        b.step_to(3.0, 20.0);
        assert_eq!(b.metrics(), early);
    }
}

// ---------- the GPU: every ball's flight, the pile, the bins ----------
//
// gstate: [0..8) the camera (eye xyz, fov, at xyz, 0); [8..25) the bins'
// counts as u32 (last frame's: the pile's top); [32..36) t, len; from IMG
// the falling balls splatted into a PWxPH picture (u32, 1/4096).

use crate::sets::ki::compute::{self, Compute};

pub const IMG: u32 = 64;
pub const PW: u32 = 1280;
pub const PH: u32 = 720;

const GALTON: &str = r#"
const N: u32 = 4096u;
const R: u32 = 16u;
const IMG: u32 = 64u;
const PW: u32 = 1280u;
const PH: u32 = 720u;
const DROP: f32 = 0.22;
const HOP: f32 = 0.075;
// the board: pegs 0.3 apart, rows 0.2 apart from y = 2.4; the bins' mouth
// and floor; the pile packs ten balls a layer, layers PH_L apart
const DX: f32 = 0.3;
const DY: f32 = 0.2;
const TOP: f32 = 2.4;
const LIFT: f32 = 0.044;
const MOUTH: f32 = -0.756;
const FLOOR: f32 = -3.1;
const PER: f32 = 10.0;
const LAYER: f32 = 0.02425;
const BALL: f32 = 0.014;
const EV: u32 = 20u;

@group(0) @binding(0) var<storage, read_write> st: array<atomic<u32>>;
@group(0) @binding(1) var<storage, read_write> cur: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> mt: array<f32>;
fn touch() { _ = atomicLoad(&st[0]); _ = atomicLoad(&cur[0]); _ = mt[0]; }
fn sf(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&st[i])); }

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return f32(pcg(pcg(a) ^ (b * 0x9e3779b9u)) >> 8u) / 16777216.0; }

fn release(i: u32, len: f32) -> f32 {
    if (i < 12u) { return 0.5 + f32(i) * 0.2; }
    let w = max(0.62 * len - 2.7, 1.0);
    return 2.7 + w * sqrt(f32(i - 12u) / f32(N - 12u));
}

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < PW * PH) { atomicStore(&st[IMG + i], 0u); }
    if (i < 32u) { atomicStore(&cur[i], 0u); }
}

fn put(x: i32, y: i32, v: f32) {
    if (x < 0 || y < 0 || x >= i32(PW) || y >= i32(PH) || v <= 0.0) { return; }
    atomicAdd(&st[IMG + u32(y) * PW + u32(x)], u32(min(v, 64.0) * 4096.0));
}

// Every ball: where it is now, or the bin it has landed in.
@compute @workgroup_size(256)
fn balls(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let t = sf(32u);
    let len = sf(33u);
    let tau = t - release(i, len);
    if (tau < 0.0) { return; }
    let bits = pcg(i * 2654435761u + 0x1234567u) & 0xffffu;
    var pos: vec2<f32>;
    let hop = 0.06 + 0.08 * rnd(i, 4u);
    if (tau < DROP) {
        let f = tau / DROP;
        pos = vec2<f32>((rnd(i, 3u) - 0.5) * 0.04 * (1.0 - f), 3.0 - (3.0 - TOP - LIFT) * f * f);
    } else if (tau < DROP + f32(R) * HOP) {
        let s = (tau - DROP) / HOP;
        let k = u32(floor(s));
        let f = fract(s);
        let j = f32(countOneBits(bits & ((1u << k) - 1u)));
        let right = f32((bits >> k) & 1u);
        let x = (j - f32(k) * 0.5) * DX;
        let y = TOP - f32(k) * DY + LIFT;
        // a hop off the peg: sideways, a little up, then down onto the next
        let fx = f * (2.0 - f);
        pos = vec2<f32>(x + (right - 0.5) * DX * fx, y - DY * f * f + hop * 4.0 * f * (1.0 - f) * 0.5);
    } else {
        let b = countOneBits(bits);
        let tb = tau - DROP - f32(R) * HOP;
        let y = MOUTH - 1.0 * tb - 4.5 * tb * tb;
        let top = FLOOR + ceil(f32(atomicLoad(&st[8u + b])) / PER) * LAYER + BALL;
        if (y <= top) {
            atomicAdd(&cur[b], 1u);
            // when it met the pile, for the landing pulse
            let tl = (-1.0 + sqrt(1.0 + 18.0 * max(MOUTH - top, 0.0))) / 9.0;
            let since = tb - tl;
            if (since < 0.12) { atomicMax(&cur[EV], u32(1000.0 * (1.0 - since / 0.12))); }
            return;
        }
        let side = (rnd(i, 5u) - 0.5) * 0.22 * min(tb * 5.0, 1.0);
        pos = vec2<f32>((f32(b) - 8.0) * DX + side, y);
    }
    // into the picture the camera sees
    let eye = vec3<f32>(sf(0u), sf(1u), sf(2u));
    let at = vec3<f32>(sf(4u), sf(5u), sf(6u));
    let fw = normalize(at - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(sf(3u) * 0.5);
    let p = vec3<f32>(pos, 0.0) - eye;
    let z = dot(p, fw);
    if (z < 0.05) { return; }
    let uv = vec2<f32>(dot(p, rt), dot(p, up)) * f / z;
    let px = vec2<f32>(uv.x * f32(PH) + 0.5 * f32(PW), -uv.y * f32(PH) + 0.5 * f32(PH));
    let r = max(BALL * f32(PH) * f / z, 0.7);
    if (px.x < -8.0 || px.y < -8.0 || px.x > f32(PW) + 8.0 || px.y > f32(PH) + 8.0) { return; }
    let ri = i32(ceil(r + 1.0));
    let cx = i32(floor(px.x));
    let cy = i32(floor(px.y));
    let rr = min(ri, 9);
    for (var dy = -rr; dy <= rr; dy++) {
        for (var dx = -rr; dx <= rr; dx++) {
            let d = length(vec2<f32>(f32(cx + dx) + 0.5, f32(cy + dy) + 0.5) - px);
            put(cx + dx, cy + dy, clamp(r + 0.5 - d, 0.0, 1.0));
        }
    }
}

// The bins: kept for the pile's top and the drawing; the measures.
@compute @workgroup_size(32)
fn finish(@builtin(local_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x != 0u) { return; }
    var n = 0.0;
    var s1 = 0.0;
    var c = array<f32, 17>();
    for (var k = 0u; k < 17u; k++) {
        let v = atomicLoad(&cur[k]);
        atomicStore(&st[8u + k], v);
        c[k] = f32(v);
        n += f32(v);
        s1 += f32(k) * f32(v);
    }
    let mean = s1 / max(n, 1.0);
    var var_ = 0.0;
    var tv = 0.0;
    var binom = 1.0;
    for (var k = 0u; k < 17u; k++) {
        var_ += (f32(k) - mean) * (f32(k) - mean) * c[k];
        tv += abs(c[k] / max(n, 1.0) - binom / 65536.0);
        binom = binom * f32(16u - k) / f32(k + 1u);
    }
    var_ = var_ / max(n, 1.0);
    mt[0] = select(1.0, abs(var_ - 4.0) / 4.0, n >= 2.0);
    mt[1] = select(0.0, 1.0 - 0.5 * tv, n >= 1.0);
    mt[2] = n;
    mt[3] = f32(atomicLoad(&cur[EV])) / 1000.0;
    mt[4] = var_;
    mt[5] = mean;
    mt[6] = n / f32(N);
    mt[7] = 0.5 * tv;
}
"#;

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

#[derive(Default)]
pub struct Galton {
    res: Option<Res>,
    last: f32,
}

fn bind(gpu: &gpu::Gpu, p: &wgpu::ComputePipeline, bufs: &[&wgpu::Buffer]) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> =
        bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("mathe galton"), layout: &p.get_bind_group_layout(0), entries: &entries })
}

fn ease(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// The camera: close on the top pegs as the first balls fall, back to the
/// whole board and the variance's plot beside it. eye, fov, at.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let k = (t / len.max(1.0)).clamp(0.0, 1.0);
    let s = ease(0.08, 0.5, k);
    let l = |a: f32, b: f32| a + (b - a) * s;
    let drift = 0.08 * (t * 0.27).sin();
    [l(0.25, 1.45) + drift, l(1.45, 0.1), l(2.6, 7.7), 1.0, l(0.0, 1.45), l(1.75, 0.1), 0.0, 0.0]
}

impl Compute for Galton {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let state = compute::storage(gpu, "galton state", (IMG + PW * PH) as usize);
        let cur = compute::storage(gpu, "galton bins", 32);
        let metrics = compute::storage(gpu, "galton metrics", 8);
        let mut pipes = Vec::new();
        for e in ["clear", "balls", "finish"] {
            let p = compute::pipeline(gpu, "mathe galton", GALTON, e);
            let g = bind(gpu, &p, &[&state, &cur, &metrics]);
            pipes.push((p, g));
        }
        self.res = Some(Res { state, metrics, pipes });
        self.last = f32::MAX;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        if t < self.last {
            // start over: an empty board
            gpu.queue.write_buffer(&r.state, 32, bytemuck::cast_slice(&[0u32; 17]));
        }
        self.last = t;
        let mut head = [0.0f32; 36];
        head[..8].copy_from_slice(&camera(t, len));
        if let Some(h) = head.get_mut(32..34) {
            h.copy_from_slice(&[t, len]);
        }
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&head[..8]));
        gpu.queue.write_buffer(&r.state, 128, bytemuck::cast_slice(&head[32..36]));
        let groups = [PW * PH / 256 + 1, N / 256, 1];
        for ((p, g), n) in r.pipes.iter().zip(groups) {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("mathe galton"), timestamp_writes: None });
            pass.set_pipeline(p);
            pass.set_bind_group(0, g, &[]);
            pass.dispatch_workgroups(n, 1, 1);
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

/// The balls fall on the GPU; the CPU Sim above is the score's stand-in.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Galton::default()))
}
