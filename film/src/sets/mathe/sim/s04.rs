//! Scene 04 (riemann): the zeta function. The GPU evaluates zeta(s) on a
//! 256 x 1024 grid of the complex plane (sigma -1.5 ..= 2.5, t 0 ..= 52)
//! by Euler-Maclaurin summation, and the scene raymarches log|zeta| as a
//! landscape, unrolled by a front sweeping up the critical line: the pole
//! at s = 1 a spire, the zeros wells on the line sigma = 1/2.
//!
//! Then Riemann's explicit formula: the CPU finds the zeros (sign changes
//! of Hardy's Z(t) = e^(i theta(t)) zeta(1/2 + it), zeta by Euler-Maclaurin
//! in double precision, refined by bisection) and sums their waves,
//!   pi(x) ~ R(x) - sum over rho of 2 Re li(x^rho) - 1/ln x + arctan(pi/ln x)/pi,
//! one zero more at a time, until the waves draw the staircase of the
//! primes up to 100.
//!
//! data: [0] zeros found by the front, [1] zeros in the formula (real:
//! the fraction glides the newest in), [2] the front's t; from 8 the zeros'
//! t (ZEROS_SHOWN of them); from 256 the formula's curve at X_SAMPLES x in
//! 0..=X_MAX; from 1024 the primes below X_MAX, their count at [3].
//! metrics: loss while sweeping the share of the strip still unseen, then
//! the mean distance between the waves' sum and the staircase; accuracy the
//! share of zeros found, then the share of x where the sum rounds to
//! pi(x); step the zeros found, then the zeros summed; event a pulse on
//! each; extra [phase, front t, zeros summed, mean error].

use crate::sets::ki::compute::{self, Compute};
use std::sync::OnceLock;

pub const GW: u32 = 256;
pub const GH: u32 = 1024;
pub const T_MAX: f32 = 52.0;
pub const X_MAX: f64 = 100.0;
pub const X_SAMPLES: usize = 512;
const ZEROS_SHOWN: usize = 240;
/// How high up the critical line the CPU looks for zeros.
const Z_T: f64 = 330.0;

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C(pub f64, pub f64);

impl C {
    fn add(self, o: C) -> C {
        C(self.0 + o.0, self.1 + o.1)
    }
    fn mul(self, o: C) -> C {
        C(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    fn div(self, o: C) -> C {
        let d = o.0 * o.0 + o.1 * o.1;
        C((self.0 * o.0 + self.1 * o.1) / d, (self.1 * o.0 - self.0 * o.1) / d)
    }
    fn scale(self, k: f64) -> C {
        C(self.0 * k, self.1 * k)
    }
    /// n^(-s) for real n > 0.
    fn pow_neg(n: f64, s: C) -> C {
        let l = n.ln();
        let m = (-s.0 * l).exp();
        C(m * (s.1 * l).cos(), -m * (s.1 * l).sin())
    }
    fn exp(self) -> C {
        let m = self.0.exp();
        C(m * self.1.cos(), m * self.1.sin())
    }
}

/// B_2k / (2k)! for k = 1..=8.
const BERN: [f64; 8] = [
    1.0 / 12.0,
    -1.0 / 720.0,
    1.0 / 30240.0,
    -1.0 / 1209600.0,
    1.0 / 47900160.0,
    -691.0 / 1307674368000.0,
    1.0 / 74724249600.0,
    -3617.0 / 10670622842880000.0,
];

/// zeta(s) by Euler-Maclaurin: the first n-1 terms, the integral of the
/// rest and eight Bernoulli corrections.
pub fn zeta(s: C, n: usize) -> C {
    let mut sum = C(0.0, 0.0);
    for k in 1..n {
        sum = sum.add(C::pow_neg(k as f64, s));
    }
    let nf = n as f64;
    let ns = C::pow_neg(nf, s);
    sum = sum.add(ns.scale(0.5));
    // N^(1-s) / (s - 1)
    sum = sum.add(ns.scale(nf).div(C(s.0 - 1.0, s.1)));
    // the corrections: B2k/(2k)! s(s+1)..(s+2k-2) N^(-s-2k+1)
    let mut rise = s;
    let mut np = ns.scale(1.0 / nf);
    for (k, b) in BERN.iter().enumerate() {
        sum = sum.add(rise.mul(np).scale(*b));
        let j = 2.0 * k as f64 + 1.0;
        rise = rise.mul(C(s.0 + j, s.1)).mul(C(s.0 + j + 1.0, s.1));
        np = np.scale(1.0 / (nf * nf));
    }
    sum
}

/// Riemann-Siegel theta(t), by Stirling's series.
pub fn theta(t: f64) -> f64 {
    t / 2.0 * (t / std::f64::consts::TAU).ln() - t / 2.0 - std::f64::consts::PI / 8.0 + 1.0 / (48.0 * t) + 7.0 / (5760.0 * t * t * t)
}

/// Hardy's Z(t): real on the critical line, its sign changes the zeros.
pub fn hardy(t: f64) -> f64 {
    let n = (t / 3.0) as usize + 24;
    let z = zeta(C(0.5, t), n);
    z.mul(C(0.0, theta(t)).exp()).0
}

/// The zeros' t up to Z_T, found once.
pub fn zeros() -> &'static [f64] {
    static Z: OnceLock<Vec<f64>> = OnceLock::new();
    Z.get_or_init(|| {
        let mut out = Vec::new();
        let step = 0.07;
        let mut a = 10.0;
        let mut za = hardy(a);
        while a < Z_T {
            let b = a + step;
            let zb = hardy(b);
            if za * zb < 0.0 {
                let (mut lo, mut hi, mut zlo) = (a, b, za);
                for _ in 0..34 {
                    let m = (lo + hi) * 0.5;
                    let zm = hardy(m);
                    if zm * zlo < 0.0 {
                        hi = m;
                    } else {
                        lo = m;
                        zlo = zm;
                    }
                }
                out.push((lo + hi) * 0.5);
            }
            a = b;
            za = zb;
        }
        out
    })
}

/// Riemann's R(x) = 1 + sum ln(x)^k / (k k! zeta(k+1)) (Gram's series).
pub fn riemann_r(x: f64) -> f64 {
    let l = x.ln();
    static ZK: OnceLock<Vec<f64>> = OnceLock::new();
    let zk = ZK.get_or_init(|| (0..80).map(|k| zeta(C(k as f64 + 1.0, 0.0), 24).0).collect());
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..80 {
        term *= l / k as f64;
        let z = zk.get(k).copied().unwrap_or(1.0);
        sum += term / (k as f64 * z);
        if term < 1e-17 {
            break;
        }
    }
    sum
}

/// One zero's wave, 2 Re li(x^rho), by li's asymptotic series.
pub fn wave(x: f64, g: f64) -> f64 {
    let lx = x.ln();
    let z = C(0.5 * lx, g * lx);
    let ez = z.exp();
    let mut series = C(1.0, 0.0);
    let mut zk = C(1.0, 0.0);
    let mut fact = 1.0;
    for k in 1..4 {
        zk = zk.mul(z);
        fact *= k as f64;
        series = series.add(C(fact, 0.0).div(zk));
    }
    2.0 * ez.div(z).mul(series).0
}

/// The formula's terms that don't come from the zeros.
pub fn smooth(x: f64) -> f64 {
    if x < 1.5 {
        return 0.0;
    }
    let lx = x.ln();
    riemann_r(x) - 1.0 / lx + (std::f64::consts::PI / lx).atan() / std::f64::consts::PI
}

/// The explicit formula with the first k zeros at x (and a share f of the next).
pub fn explicit(x: f64, k: usize, f: f64) -> f64 {
    if x < 1.5 {
        return 0.0;
    }
    let mut s = smooth(x);
    let zs = zeros();
    for g in zs.iter().take(k) {
        s -= wave(x, *g);
    }
    if let Some(g) = zs.get(k) {
        s -= f * wave(x, *g);
    }
    s
}

fn primes_below(n: usize) -> Vec<usize> {
    (2..n).filter(|p| (2..*p).take_while(|d| d * d <= *p).all(|d| p % d != 0)).collect()
}

/// The schedule: the front's t, and how many zeros the formula has (real).
pub fn schedule(t: f32, len: f32) -> (f32, f32, f32) {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let front = ss(0.04, 0.44, s) * T_MAX;
    let phase = ss(0.44, 0.54, s);
    // the zeros join slowly, then faster and faster
    let k = ss(0.52, 0.97, s);
    let total = zeros().len() as f32;
    (front, total * k.powf(2.4), phase)
}

pub struct Riemann {
    /// The smooth part at each x, and the sum of the first cum_k zeros' waves.
    base: Vec<f64>,
    cum: Vec<f64>,
    cum_k: usize,
    t: f32,
    len: f32,
    curve: Vec<f32>,
    primes: Vec<usize>,
    found: usize,
    used: f32,
    front: f32,
    phase: f32,
    err: f32,
    right: f32,
    /// When the last zero was found or joined the formula.
    last: f32,
}

impl Riemann {
    fn fresh() -> Riemann {
        let _ = zeros();
        let xs = (0..X_SAMPLES).map(|i| i as f64 / (X_SAMPLES - 1) as f64 * X_MAX);
        Riemann { base: xs.map(smooth).collect(), cum: vec![0.0; X_SAMPLES], cum_k: 0, t: 0.0, len: 24.0, curve: vec![0.0; X_SAMPLES], primes: primes_below(X_MAX as usize), found: 0, used: 0.0, front: 0.0, phase: 0.0, err: 0.0, right: 0.0, last: -9.0 }
    }

    fn pi(&self, x: f64) -> f64 {
        self.primes.iter().take_while(|p| **p as f64 <= x).count() as f64
    }
}

impl super::Sim for Riemann {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Riemann::fresh();
        }
        self.t = t;
        self.len = len;
        let (front, used, phase) = schedule(t, len);
        let found = zeros().iter().take_while(|g| **g < front as f64).count();
        let whole = used.floor() as usize;
        if found != self.found || whole != self.used.floor() as usize {
            self.last = t;
        }
        self.found = found;
        self.front = front;
        self.phase = phase;
        if used != self.used || self.curve.iter().all(|c| *c == 0.0) {
            self.used = used;
            let f = (used - used.floor()) as f64;
            let xs: Vec<f64> = (0..X_SAMPLES).map(|i| i as f64 / (X_SAMPLES - 1) as f64 * X_MAX).collect();
            while self.cum_k < whole {
                if let Some(g) = zeros().get(self.cum_k) {
                    for (c, x) in self.cum.iter_mut().zip(&xs) {
                        if *x >= 1.5 {
                            *c += wave(*x, *g);
                        }
                    }
                }
                self.cum_k += 1;
            }
            let next = zeros().get(whole).copied();
            let (mut err, mut right) = (0.0, 0);
            for (i, x) in xs.iter().enumerate() {
                let x = *x;
                let w = match next {
                    Some(g) if x >= 1.5 => f * wave(x, g),
                    _ => 0.0,
                };
                let y = if x < 1.5 { 0.0 } else { self.base.get(i).copied().unwrap_or(0.0) - self.cum.get(i).copied().unwrap_or(0.0) - w };
                if let Some(c) = self.curve.get_mut(i) {
                    *c = y as f32;
                }
                if x >= 2.0 {
                    let d = (y - self.pi(x)).abs();
                    err += d;
                    if d < 0.5 {
                        right += 1;
                    }
                }
            }
            let n = (X_SAMPLES as f64 * 0.98).max(1.0);
            self.err = (err / n) as f32;
            self.right = (right as f64 / n).min(1.0) as f32;
        }
    }

    fn data(&self, out: &mut [f32]) {
        let head = [self.found as f32, self.used, self.front, self.primes.len() as f32];
        for (o, v) in out.iter_mut().zip(head) {
            *o = v;
        }
        for (o, g) in out.iter_mut().skip(8).take(ZEROS_SHOWN).zip(zeros()) {
            *o = *g as f32;
        }
        for (o, c) in out.iter_mut().skip(256).zip(&self.curve) {
            *o = *c;
        }
        for (o, p) in out.iter_mut().skip(1024).zip(&self.primes) {
            *o = *p as f32;
        }
    }

    fn metrics(&self) -> super::Metrics {
        let in_strip = zeros().iter().take_while(|g| **g < T_MAX as f64).count().max(1);
        let event = (1.0 - (self.t - self.last) * 2.5).max(0.0);
        if self.phase < 0.5 {
            super::Metrics {
                loss: 1.0 - self.front / T_MAX,
                accuracy: self.found as f32 / in_strip as f32,
                step: self.found as f32,
                event,
                extra: [self.phase, self.front, self.used, self.err],
            }
        } else {
            super::Metrics { loss: self.err, accuracy: self.right, step: self.used.floor(), event, extra: [self.phase, self.front, self.used, self.err] }
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Riemann::fresh())
}

// ---------- the GPU: zeta over the strip ----------

const WGSL: &str = r#"
const GW: u32 = 256u;
const GH: u32 = 1024u;
const OFF: u32 = 16u;
@group(0) @binding(0) var<storage, read_write> st: array<f32>;

fn cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x); }
fn cdiv(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return vec2<f32>(a.x * b.x + a.y * b.y, a.y * b.x - a.x * b.y) / dot(b, b); }
// n^(-s)
fn cpow(n: f32, s: vec2<f32>) -> vec2<f32> {
    let l = log(n);
    let m = exp(-s.x * l);
    let a = s.y * l;
    return vec2<f32>(m * cos(a), -m * sin(a));
}

// zeta(s) by Euler-Maclaurin, N = 20, six Bernoulli corrections.
fn zeta(s: vec2<f32>) -> vec2<f32> {
    let n = 20.0;
    var sum = vec2<f32>(0.0);
    for (var k = 1; k < 20; k++) { sum += cpow(f32(k), s); }
    let ns = cpow(n, s);
    sum += ns * 0.5;
    sum += cdiv(ns * n, vec2<f32>(s.x - 1.0, s.y));
    var b = array<f32, 6>(1.0 / 12.0, -1.0 / 720.0, 1.0 / 30240.0, -1.0 / 1209600.0, 1.0 / 47900160.0, -691.0 / 1307674368000.0);
    var rise = s;
    var np = ns / n;
    for (var k = 0; k < 6; k++) {
        sum += cmul(rise, np) * b[k];
        let j = 2.0 * f32(k) + 1.0;
        rise = cmul(cmul(rise, vec2<f32>(s.x + j, s.y)), vec2<f32>(s.x + j + 1.0, s.y));
        np = np / (n * n);
    }
    return sum;
}

@compute @workgroup_size(256)
fn grid(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= GW * GH) { return; }
    let gx = f32(i % GW) / f32(GW - 1u);
    let gy = f32(i / GW) / f32(GH - 1u);
    let s = vec2<f32>(-1.5 + 4.0 * gx, 52.0 * gy);
    let z = zeta(s);
    st[OFF + i * 2u] = 0.5 * log(max(dot(z, z), 1e-30));
    st[OFF + i * 2u + 1u] = atan2(z.y, z.x);
}
"#;

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    grid: (wgpu::ComputePipeline, wgpu::BindGroup),
}

pub struct Strip {
    res: Option<Res>,
    sim: Riemann,
    done: bool,
}

impl Compute for Strip {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let state = compute::storage(gpu, "zeta strip", 16 + (GW * GH * 2) as usize);
        let metrics = compute::storage(gpu, "zeta metrics", 8);
        let p = compute::pipeline(gpu, "mathe zeta", WGSL, "grid");
        let g = super::s06::bind(gpu, &p, &[&state]);
        self.res = Some(Res { state, metrics, grid: (p, g) });
        self.done = false;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        use super::Sim;
        self.sim.step_to(t, len);
        super::s06::put_metrics(gpu, &r.metrics, self.sim.metrics());
        if !self.done {
            super::s06::run(encoder, &r.grid, GW * GH);
            self.done = true;
        }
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

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Strip { res: None, sim: Riemann::fresh(), done: false }))
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_zeros_are_where_riemann_said() {
        let z = super::zeros();
        let first = z.first().copied().unwrap_or(0.0);
        assert!((first - 14.134725).abs() < 1e-5, "{first}");
        assert!((z.get(1).copied().unwrap_or(0.0) - 21.022040).abs() < 1e-5);
        assert!((z.get(2).copied().unwrap_or(0.0) - 25.010858).abs() < 1e-5);
        assert_eq!(z.iter().filter(|g| **g < 100.0).count(), 29, "N(100)");
        // zeta(2) = pi^2 / 6
        let z2 = super::zeta(super::C(2.0, 0.0), 20).0;
        assert!((z2 - std::f64::consts::PI.powi(2) / 6.0).abs() < 1e-12);
    }

    #[test]
    fn the_waves_draw_the_staircase() {
        let mut s = super::new();
        s.step_to(6.0, 24.0);
        let sweep = s.metrics();
        assert!(sweep.step > 0.0 && sweep.loss < 1.0);
        s.step_to(14.0, 24.0);
        let few = s.metrics();
        s.step_to(23.8, 24.0);
        let all = s.metrics();
        assert!(all.loss < few.loss, "{few:?} {all:?}");
        assert!(all.accuracy > 0.8, "{all:?}");
        // pi(50) = 15 from the zeros
        let y = super::explicit(50.5, super::zeros().len(), 0.0);
        assert!((y - 15.0).abs() < 0.5, "{y}");
        let mut b = super::new();
        b.step_to(23.8, 24.0);
        assert_eq!(b.metrics(), all);
    }

    #[test]
    fn the_shader_compiles() {
        if let Err(e) = gpu::wgsl::check(super::WGSL) {
            panic!("{e}");
        }
    }
}
