//! Scene 00 (titel): a free wave function whose state at s = 0 is the word
//! QUANTEN. It starts at s = -S, a spread cloud (the title run backwards in
//! time under the free Schrodinger equation), and the exact free evolution
//! psi_k(s) = psi_k(0) exp(-i k^2 s / 2) (hbar = m = dx = 1) focuses it into
//! the letters. On the GPU at 512 x 256 (the engine's title mode, below);
//! the CPU Titel here, 128 x 64, is the score's stand-in on the same clock.
//!
//! Also the set's shared numerics: complex numbers, an FFT, safe slice
//! access, ramps and pulses.
//!
//! data: |psi|^2 128x64 at 0 (row major, y down), the phase at 8192.
//! metrics: loss 1 - fidelity, accuracy the fidelity |<title|psi>|^2,
//! step tenths of fidelity crossed, event a pulse on each crossing;
//! extra [s / S, peak density, 0, 0].

use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct C {
    pub re: f32,
    pub im: f32,
}

impl C {
    pub const fn new(re: f32, im: f32) -> C {
        C { re, im }
    }
    pub fn expi(a: f32) -> C {
        C::new(a.cos(), a.sin())
    }
    pub fn norm2(self) -> f32 {
        self.re * self.re + self.im * self.im
    }
    pub fn conj(self) -> C {
        C::new(self.re, -self.im)
    }
    pub fn scale(self, s: f32) -> C {
        C::new(self.re * s, self.im * s)
    }
    pub fn arg(self) -> f32 {
        self.im.atan2(self.re)
    }
}
impl Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
}
impl Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
}
impl Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        C::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}
impl std::ops::Div for C {
    type Output = C;
    fn div(self, o: C) -> C {
        let d = o.norm2().max(1e-30);
        (self * o.conj()).scale(1.0 / d)
    }
}

/// v[i], or zero past the end.
pub fn at<T: Copy + Default>(v: &[T], i: usize) -> T {
    v.get(i).copied().unwrap_or_default()
}
/// v[i] = x when i is in range.
pub fn set<T>(v: &mut [T], i: usize, x: T) {
    if let Some(o) = v.get_mut(i) {
        *o = x;
    }
}
/// v[i] += x when i is in range.
pub fn bump(v: &mut [f32], i: usize, x: f32) {
    if let Some(o) = v.get_mut(i) {
        *o += x;
    }
}
/// out[at..] = v, as far as out reaches.
pub fn put(out: &mut [f32], at: usize, v: &[f32]) {
    for (o, x) in out.iter_mut().skip(at).zip(v) {
        *o = *x;
    }
}
pub fn ramp(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}
pub fn smooth(t: f32, a: f32, b: f32) -> f32 {
    let x = ramp(t, a, b);
    x * x * (3.0 - 2.0 * x)
}
/// A pulse falling from 1 after the event at `when` (none before it).
pub fn pulse(t: f32, when: f32) -> f32 {
    if when < 0.0 || t < when {
        0.0
    } else {
        (-(t - when) * 5.0).exp()
    }
}

/// An in-place radix-2 FFT (length a power of two); the inverse divides by n.
pub fn fft(a: &mut [C], inverse: bool) {
    let n = a.len();
    if n < 2 {
        return;
    }
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            a.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = if inverse { 1.0 } else { -1.0 } * std::f32::consts::TAU / len as f32;
        let w0 = C::expi(ang);
        for chunk in a.chunks_mut(len) {
            let (lo, hi) = chunk.split_at_mut(len / 2);
            let mut w = C::new(1.0, 0.0);
            for (x, y) in lo.iter_mut().zip(hi.iter_mut()) {
                let u = *x;
                let v = *y * w;
                *x = u + v;
                *y = u - v;
                w = w * w0;
            }
        }
        len <<= 1;
    }
    if inverse {
        let s = 1.0 / n as f32;
        for x in a.iter_mut() {
            *x = x.scale(s);
        }
    }
}

/// The wave number of FFT bin m of n (spacing dx).
pub fn kbin(m: usize, n: usize, dx: f32) -> f32 {
    let mm = if m < n / 2 { m as f32 } else { m as f32 - n as f32 };
    std::f32::consts::TAU * mm / (n as f32 * dx)
}

const W: usize = 128;
const H: usize = 64;
/// How far back in time the film starts from the title.
const S: f32 = 70.0;

/// 5x7 letters, a row a byte (bit 4 the left column).
const FONT: [(char, [u8; 7]); 6] = [
    ('Q', [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D]),
    ('U', [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E]),
    ('A', [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11]),
    ('N', [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11]),
    ('T', [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04]),
    ('E', [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F]),
];

fn title() -> Vec<C> {
    let mut img = vec![0.0f32; W * H];
    let x0 = 3usize;
    let y0 = 21usize;
    for (li, ch) in "QUANTEN".chars().enumerate() {
        let rows = FONT.iter().find(|f| f.0 == ch).map(|f| f.1).unwrap_or([0; 7]);
        for (ry, row) in rows.iter().enumerate() {
            for cx in 0..5 {
                if row & (0x10 >> cx) != 0 {
                    for sy in 0..3 {
                        for sx in 0..3 {
                            set(&mut img, (y0 + ry * 3 + sy) * W + x0 + li * 18 + cx * 3 + sx, 1.0);
                        }
                    }
                }
            }
        }
    }
    // a soft edge: one blur, so the grid holds the letters' wave numbers
    let mut psi = vec![C::default(); W * H];
    for y in 0..H {
        for x in 0..W {
            let mut s = 0.0;
            for (dy, dx, w) in [(0i32, 0i32, 4.0f32), (1, 0, 1.0), (-1, 0, 1.0), (0, 1, 1.0), (0, -1, 1.0)] {
                let yy = (y as i32 + dy).rem_euclid(H as i32) as usize;
                let xx = (x as i32 + dx).rem_euclid(W as i32) as usize;
                s += w * at(&img, yy * W + xx);
            }
            set(&mut psi, y * W + x, C::new(s / 8.0, 0.0));
        }
    }
    let n: f32 = psi.iter().map(|c| c.norm2()).sum::<f32>().sqrt().max(1e-9);
    for c in psi.iter_mut() {
        *c = c.scale(1.0 / n);
    }
    psi
}

/// The 2D FFT of a W x H grid: rows then columns.
fn fft2(a: &mut [C], inverse: bool) {
    for row in a.chunks_mut(W) {
        fft(row, inverse);
    }
    let mut col = vec![C::default(); H];
    for x in 0..W {
        for (y, c) in col.iter_mut().enumerate() {
            *c = at(a, y * W + x);
        }
        fft(&mut col, inverse);
        for (y, c) in col.iter().enumerate() {
            set(a, y * W + x, *c);
        }
    }
}

pub struct Titel {
    title: Vec<C>,
    spec: Vec<C>,
    psi: Vec<C>,
    t: f32,
    s: f32,
    fid: f32,
    crossed: f32,
    last: f32,
}

/// How far from the title the wave is at film time t of a scene `len` s
/// long, in units of the run back: -1 at the start, 0 (the word) from
/// 0.6 len, slowing as it focuses, held, then on a little at the end.
pub fn focus(t: f32, len: f32) -> f32 {
    let len = len.max(4.0);
    let x = smooth(t, 0.3, 0.6 * len);
    -(1.0 - x) * (1.0 - x) + 0.05 * smooth(t, 0.84 * len, len)
}

/// When the word stands whole.
fn focused(len: f32) -> f32 {
    0.6 * len.max(4.0)
}

impl Titel {
    fn fresh() -> Titel {
        let title = title();
        let mut spec = title.clone();
        fft2(&mut spec, false);
        let mut me = Titel { title, spec, psi: vec![], t: -1.0, s: 0.0, fid: 0.0, crossed: 0.0, last: -1.0 };
        me.evolve(S * focus(0.0, 16.0));
        me.crossed = (me.fid * 10.0).floor();
        me
    }
    fn evolve(&mut self, s: f32) {
        self.s = s;
        let mut psi = self.spec.clone();
        for y in 0..H {
            let ky = kbin(y, H, 1.0);
            for x in 0..W {
                let kx = kbin(x, W, 1.0);
                let i = y * W + x;
                if let Some(c) = psi.get_mut(i) {
                    *c = *c * C::expi(-(kx * kx + ky * ky) * s * 0.5);
                }
            }
        }
        fft2(&mut psi, true);
        let ov = self.title.iter().zip(&psi).fold(C::default(), |a, (t, p)| a + t.conj() * *p);
        self.fid = ov.norm2();
        self.psi = psi;
    }
}

impl super::Sim for Titel {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Titel::fresh();
        }
        self.t = t;
        self.evolve(S * focus(t, len));
        let c = (self.fid * 10.0).floor();
        if c != self.crossed {
            self.crossed = c;
            self.last = t;
        }
    }
    fn data(&self, out: &mut [f32]) {
        let peak = self.psi.iter().fold(1e-12f32, |m, c| m.max(c.norm2()));
        for (i, c) in self.psi.iter().enumerate() {
            set(out, i, c.norm2() / peak);
            set(out, W * H + i, c.arg());
        }
    }
    fn metrics(&self) -> super::Metrics {
        let peak = self.psi.iter().fold(0.0f32, |m, c| m.max(c.norm2()));
        super::Metrics {
            loss: 1.0 - self.fid,
            accuracy: self.fid,
            step: self.crossed,
            event: pulse(self.t, self.last),
            extra: [self.s / S, peak * (W * H) as f32 / 300.0, 0.0, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Titel::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_cloud_focuses_into_the_title() {
        let mut a = super::Titel::fresh();
        a.step_to(0.0, 16.0);
        let start = a.metrics();
        a.step_to(11.0, 16.0);
        let end = a.metrics();
        assert!(start.loss.is_finite() && end.loss.is_finite());
        assert!(start.accuracy < 0.3 && end.accuracy > 0.99, "{start:?} {end:?}");
        let mut b = super::Titel::fresh();
        b.step_to(11.0, 16.0);
        assert_eq!(b.metrics(), end);
    }

    #[test]
    fn the_fft_inverts() {
        let mut v: Vec<super::C> = (0..64).map(|i| super::C::new((i as f32 * 0.3).sin(), (i % 5) as f32)).collect();
        let w = v.clone();
        super::fft(&mut v, false);
        super::fft(&mut v, true);
        for (a, b) in v.iter().zip(&w) {
            assert!((*a - *b).norm2() < 1e-8);
        }
    }
}

// ---------- the GPU engine: split-step Schrodinger (s00_wave.wgsl) ----------
//
// Scenes 00..03 run psi on the GPU at 512 wide: a scene gives its grid, its
// WGSL (the start, the potential, what a cell does, what is shown, the
// metrics, extra passes) and a plan (how many steps by film time t).
// gstate: [0..8) the sums of all rows (norm, sum x n, sum y n, sum x^2 n,
// sum y^2 n, overlap re, im, shown density), [8..64) the scene's; from 64
// the picture, (density, phase) a cell, row major; then the scene's extra.

use crate::sets::ki::compute::{self, Compute};

pub const HDR: usize = 64;

/// What a frame runs: steps wanted by now (all told), the kinetic h of a
/// step (or the title's whole free time), ten numbers for the scene.
pub struct Plan {
    pub steps: u32,
    pub h: f32,
    pub p: [f32; 10],
}

pub struct WaveCfg {
    pub label: &'static str,
    pub lx: u32,
    pub ly: u32,
    /// The scene's WGSL: zpsi0, zvm, zref, zcell, zshow, zmeasure, entries.
    pub wgsl: &'static str,
    /// gstate floats after the picture.
    pub extra: usize,
    /// u32 atomics of the scene's own (aux).
    pub aux: usize,
    /// The title: no stepping; psi = the start evolved freely for h.
    pub title: bool,
    pub plan: fn(f32, f32) -> Plan,
    /// Passes after each step and after each frame's steps: (entry, workgroups).
    pub per_step: &'static [(&'static str, u32)],
    pub post: &'static [(&'static str, u32)],
    pub budget: u32,
}

struct WaveRes {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    prm: wgpu::Buffer,
    aux: wgpu::Buffer,
    pipes: std::collections::HashMap<&'static str, (wgpu::ComputePipeline, wgpu::BindGroup)>,
}

pub struct Wave {
    cfg: WaveCfg,
    res: Option<WaveRes>,
    done: u32,
    last: f32,
    fresh: bool,
}

impl Wave {
    pub fn boxed(cfg: WaveCfg) -> Option<Box<dyn Compute>> {
        Some(Box::new(Wave { cfg, res: None, done: 0, last: 0.0, fresh: true }))
    }
}

impl Compute for Wave {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let c = &self.cfg;
        let (nx, ny) = (1usize << c.lx, 1usize << c.ly);
        let cells = nx * ny;
        let psi = compute::storage(gpu, c.label, cells * 2);
        let vm = compute::storage(gpu, c.label, cells * 2);
        let rf = compute::storage(gpu, c.label, cells * 2);
        let state = compute::storage(gpu, c.label, HDR + cells * 2 + c.extra);
        let metrics = compute::storage(gpu, c.label, 8);
        let prm = compute::storage(gpu, c.label, 16);
        let aux = compute::storage(gpu, c.label, c.aux.max(4));
        let rows = compute::storage(gpu, c.label, ny * 8);
        let src = format!(
            "const NX: u32 = {nx}u;\nconst NY: u32 = {ny}u;\nconst LX: u32 = {}u;\nconst LY: u32 = {}u;\nconst CELLS: u32 = {cells}u;\nconst EXTRA: u32 = {}u;\n{}\n{}",
            c.lx,
            c.ly,
            HDR + cells * 2,
            include_str!("s00_wave.wgsl"),
            c.wgsl
        );
        let bufs = [&psi, &vm, &rf, &state, &metrics, &prm, &aux, &rows];
        let mut pipes = std::collections::HashMap::new();
        let names = ["init", "rowfwd", "keep", "row", "rowshow", "col", "colref", "measure"];
        for e in names.iter().copied().chain(c.per_step.iter().map(|p| p.0)).chain(c.post.iter().map(|p| p.0)) {
            let p = compute::pipeline(gpu, c.label, &src, e);
            let entries: Vec<wgpu::BindGroupEntry> =
                bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
            let g = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(c.label), layout: &p.get_bind_group_layout(0), entries: &entries });
            pipes.insert(e, (p, g));
        }
        self.res = Some(WaveRes { state, metrics, prm, aux, pipes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        let c = &self.cfg;
        let (nx, ny) = (1u32 << c.lx, 1u32 << c.ly);
        let run = |enc: &mut wgpu::CommandEncoder, e: &str, n: u32| {
            if let Some((p, g)) = r.pipes.get(e) {
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some(c.label), timestamp_writes: None });
                pass.set_pipeline(p);
                pass.set_bind_group(0, g, &[]);
                pass.dispatch_workgroups(n.max(1), 1, 1);
            }
        };
        let restart = self.fresh || t < self.last;
        let plan = (c.plan)(t, len);
        let mut prm = [0.0f32; 16];
        prm[0] = t;
        prm[1] = len;
        prm[2] = plan.h;
        prm[3] = if restart { 0.0 } else { self.done as f32 };
        prm[4] = if restart { 1.0 } else { 0.0 };
        prm[6..16].copy_from_slice(&plan.p);
        gpu.queue.write_buffer(&r.prm, 0, bytemuck::cast_slice(&prm));
        if restart {
            encoder.clear_buffer(&r.state, 0, None);
            encoder.clear_buffer(&r.aux, 0, None);
            run(encoder, "init", nx * ny / 256);
            run(encoder, "rowfwd", ny);
            if c.title {
                run(encoder, "keep", nx * ny / 256);
            }
            self.done = 0;
            self.fresh = false;
        }
        self.last = t;
        if c.title {
            run(encoder, "colref", nx);
            run(encoder, "rowshow", ny);
        } else {
            let n = plan.steps.saturating_sub(self.done).min(c.budget);
            for _ in 0..n {
                run(encoder, "col", nx);
                run(encoder, "row", ny);
                for (e, g) in c.per_step {
                    run(encoder, e, *g);
                }
            }
            self.done += n;
        }
        for (e, g) in c.post {
            run(encoder, e, *g);
        }
        run(encoder, "measure", 1);
    }

    fn state(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.state,
            None => std::process::abort(),
        }
    }

    fn metrics(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.metrics,
            None => std::process::abort(),
        }
    }
}

// ---------- the title on the GPU (s00_title.wgsl) ----------
//
// The word on 512 x 256 cells (a letter pixel 11 cells), in the engine's
// title mode: each frame psi is the word evolved freely, exactly, for
// h = S_GPU focus(t). The CPU Titel above is the score's stand-in, on the
// same clock.
// metrics: loss 1 - fidelity, accuracy the fidelity |<title|psi>|^2, step
// its tenths, event a pulse as the word stands whole; extra [h / S, mean
// shown density, norm, 0].

/// How far back the GPU's word is run: it spreads over the whole grid.
const S_GPU: f32 = 900.0;

fn plan(t: f32, len: f32) -> Plan {
    let f = focus(t, len);
    // the picture's gain: the letters stand at about 1.3 when whole
    let ev = pulse(t, focused(len));
    Plan { steps: 0, h: S_GPU * f, p: [0.0, 1.3, ev, f, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }
}

pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    Wave::boxed(WaveCfg {
        label: "quanten titel",
        lx: 9,
        ly: 8,
        wgsl: include_str!("s00_title.wgsl"),
        extra: 0,
        aux: 4,
        title: true,
        plan,
        per_step: &[],
        post: &[],
        budget: 0,
    })
}

#[cfg(test)]
mod gpu_tests {
    #[test]
    fn the_word_focuses_on_time() {
        let len = 16.0;
        let (start, whole, end) = (super::plan(0.0, len), super::plan(10.0, len), super::plan(len, len));
        assert!(start.h < -800.0 && whole.h == 0.0 && end.h > 0.0 && end.h < 0.1 * -start.h, "{} {} {}", start.h, whole.h, end.h);
        assert!(super::focus(5.0, len) < super::focus(7.0, len));
    }
}
