//! Scene 05 (primzahlen): the integers 1 ..= 409,600 on the GPU, laid on
//! Ulam's square spiral, while the sieve of Eratosthenes runs over them:
//! each prime p up to 640 in turn sends a wave out from the centre that
//! crosses off its multiples (the numbers whose least prime factor is p),
//! until only the primes are lit and the diagonals stand out. Then every
//! number glides to its place on Sacks's spiral (n at radius sqrt n, angle
//! 2 pi sqrt n), where the primes fall on curves.
//!
//! The GPU finds each number's least prime factor by trial division, then
//! splats every number each frame into a 1280 x 720 picture (additive,
//! fixed point), which the fragment shader shows.
//! gstate: [0..64) the header (zoom, morph, turn, t, ...); [64..705) when
//! the sieve's wave for each p (by p) sets out, [705..1346) how long it takes; from IMG the picture, three
//! u32 a pixel (1/4096).
//! The CPU Sim runs the same sieve and schedule for the score.
//! metrics: loss the share of composites not yet crossed off, accuracy
//! the share crossed, step the prime sieving now, event a pulse as each
//! prime's wave sets out, extra [primes so far, morph 0..1, zoom, primes
//! below N].

use crate::sets::ki::compute::{self, Compute};

pub const SIDE: u32 = 640;
pub const N: u32 = SIDE * SIDE;
pub const PW: u32 = 1280;
pub const PH: u32 = 720;
pub const IMG: u32 = 2048;
const STATE: usize = (IMG + PW * PH * 3) as usize;

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// The least prime factor of every n < limit (0 and 1 get 0).
pub fn least_factors(limit: usize) -> Vec<u32> {
    let mut spf = vec![0u32; limit];
    for i in 2..limit {
        if spf.get(i).copied() == Some(0) {
            let mut j = i;
            while j < limit {
                if let Some(s) = spf.get_mut(j)
                    && *s == 0
                {
                    *s = i as u32;
                }
                j += i;
            }
        }
    }
    spf
}

/// The primes up to SIDE, the sieve's.
fn sieving_primes() -> Vec<u32> {
    least_factors(SIDE as usize + 1).iter().enumerate().filter(|(i, s)| *i >= 2 && **s == *i as u32).map(|(i, _)| i as u32).collect()
}

/// When each sieving prime's wave sets out, and how long the wave takes to
/// reach the edge.
pub fn schedule(len: f32) -> Vec<(u32, f32, f32)> {
    let primes = sieving_primes();
    let t0 = 0.07 * len;
    let slow = 0.065 * len;
    let end = 0.56 * len;
    let rest = primes.len().saturating_sub(4).max(1) as f32;
    primes
        .iter()
        .enumerate()
        .map(|(j, p)| {
            if j < 4 {
                (*p, t0 + j as f32 * slow, 0.09 * len)
            } else {
                let x = (j - 4) as f32 / rest;
                let at = t0 + 4.0 * slow + (end - t0 - 4.0 * slow) * x.powf(0.7);
                (*p, at, 0.045 * len)
            }
        })
        .collect()
}

/// The crossing time of composite n whose least factor's wave sets out at
/// `at` and takes `w`: the wave runs out with sqrt n (the spiral's radius).
pub fn crossed_at(n: u32, at: f32, w: f32) -> f32 {
    at + w * (n as f32).sqrt() / SIDE as f32
}

/// The view: zoom (pixels a unit), morph Ulam to Sacks, turn.
pub fn view(t: f32, len: f32) -> (f32, f32, f32) {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let out = ss(0.2, 0.56, s);
    let zoom = (34.0f32.ln() * (1.0 - out) + 1.08f32.ln() * out).exp() * (1.0 + 0.55 * ss(0.8, 1.0, s));
    let morph = ss(0.6, 0.82, s);
    let turn = 0.25 * ss(0.78, 1.0, s);
    (zoom, morph, turn)
}

pub struct Sieve {
    spf: Vec<u32>,
    sched: Vec<(u32, f32, f32)>,
    len: f32,
    t: f32,
    composites: usize,
    primes_below: usize,
}

impl Sieve {
    fn fresh(len: f32) -> Sieve {
        let spf = least_factors(N as usize + 1);
        let primes_below = spf.iter().enumerate().filter(|(i, s)| *i >= 2 && **s == *i as u32).count();
        let composites = N as usize - 1 - primes_below;
        Sieve { spf, sched: schedule(len), len, t: 0.0, composites, primes_below }
    }

    fn crossed(&self) -> usize {
        let mut when = [None; SIDE as usize + 1];
        for (p, at, w) in &self.sched {
            if let Some(s) = when.get_mut(*p as usize) {
                *s = Some((*at, *w));
            }
        }
        let mut c = 0;
        for (n, p) in self.spf.iter().enumerate().skip(4) {
            if *p as usize != n
                && let Some(Some((at, w))) = when.get(*p as usize)
                && crossed_at(n as u32, *at, *w) <= self.t
            {
                c += 1;
            }
        }
        c
    }
}

impl super::Sim for Sieve {
    fn step_to(&mut self, t: f32, len: f32) {
        if (len - self.len).abs() > 1e-3 {
            self.sched = schedule(len);
            self.len = len;
        }
        self.t = t;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let done = self.crossed() as f32 / self.composites.max(1) as f32;
        let started: Vec<&(u32, f32, f32)> = self.sched.iter().filter(|s| s.1 <= self.t).collect();
        let (p, since) = started.last().map_or((0.0, 9.0), |s| (s.0 as f32, self.t - s.1));
        let (zoom, morph, _) = view(self.t, self.len);
        super::Metrics {
            loss: 1.0 - done,
            accuracy: done,
            step: p,
            event: (1.0 - since * 3.0).max(0.0),
            extra: [started.len() as f32, morph, zoom, self.primes_below as f32],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Sieve::fresh(20.0))
}

const WGSL: &str = r#"
const SIDE: u32 = 640u;
const N: u32 = 409600u;
const PW: u32 = 1280u;
const PH: u32 = 720u;
const IMG: u32 = 2048u;
@group(0) @binding(0) var<storage, read_write> st: array<atomic<u32>>;
@group(0) @binding(1) var<storage, read_write> spf: array<u32>;
fn P(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&st[i])); }
fn touch() { _ = atomicLoad(&st[0]); _ = spf[0]; }

// Each number's least prime factor, by trial division.
@compute @workgroup_size(256)
fn factor(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let n = id.x + 1u;
    if (n > N) { return; }
    var f = n;
    if (n < 2u) { f = 0u; }
    else if (n % 2u == 0u) { f = 2u; }
    else {
        for (var d = 3u; d * d <= n; d += 2u) {
            if (n % d == 0u) { f = d; break; }
        }
    }
    spf[n] = f;
}

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < PW * PH * 3u) { atomicStore(&st[IMG + i], 0u); }
}

// n's place on Ulam's spiral (1 at the centre, going right then up).
fn ulam(n: u32) -> vec2<f32> {
    if (n <= 1u) { return vec2<f32>(0.0); }
    let k = u32(ceil((sqrt(f32(n)) - 1.0) * 0.5));
    let kf = f32(k);
    let t = 2.0 * kf + 1.0;
    var m = t * t;
    let tt = t - 1.0;
    let nf = f32(n);
    if (nf >= m - tt) { return vec2<f32>(kf - (m - nf), -kf); }
    m -= tt;
    if (nf >= m - tt) { return vec2<f32>(-kf, -kf + (m - nf)); }
    m -= tt;
    if (nf >= m - tt) { return vec2<f32>(-kf + (m - nf), kf); }
    return vec2<f32>(kf, kf - (m - nf - tt));
}

fn put(x: i32, y: i32, c: vec3<f32>) {
    if (x < 0 || y < 0 || x >= i32(PW) || y >= i32(PH)) { return; }
    let q = vec3<u32>(min(c * 4096.0, vec3<f32>(1e8)));
    if (q.x + q.y + q.z == 0u) { return; }
    let at = IMG + (u32(y) * PW + u32(x)) * 3u;
    atomicAdd(&st[at], q.x);
    atomicAdd(&st[at + 1u], q.y);
    atomicAdd(&st[at + 2u], q.z);
}

@compute @workgroup_size(256)
fn splat(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = id.x + 1u;
    if (n > N) { return; }
    let zoom = P(0u);
    let morph = P(1u);
    let turn = P(2u);
    let t = P(3u);
    let f = spf[n];
    let rs = sqrt(f32(n));
    let sacks = vec2<f32>(cos(6.2831853 * rs), sin(6.2831853 * rs)) * rs * 0.6;
    // glide between the spirals along a gentle arc
    var q = mix(ulam(n) * vec2<f32>(1.0, -1.0), sacks, morph);
    q += vec2<f32>(-q.y, q.x) * sin(3.14159 * morph) * 0.25;
    let cs = vec2<f32>(cos(turn), sin(turn));
    q = vec2<f32>(q.x * cs.x - q.y * cs.y, q.x * cs.y + q.y * cs.x);
    let px = q * zoom + vec2<f32>(0.5 * f32(PW), 0.5 * f32(PH));
    let rad = clamp(zoom * 0.36, 0.0, 14.0);
    if (px.x < -rad - 2.0 || px.y < -rad - 2.0 || px.x > f32(PW) + rad + 2.0 || px.y > f32(PH) + rad + 2.0) { return; }
    // its colour: a prime gold; a composite cool until the wave of its
    // least factor crosses it off: a flash, then embers
    var col = vec3<f32>(0.0);
    let prime = f == n;
    if (n == 1u) { col = vec3<f32>(0.5, 0.55, 0.7); }
    else if (prime) {
        col = vec3<f32>(1.0, 0.78, 0.42) * select(1.25, 1.5, zoom < 3.0);
        // a sieving prime glows as its own wave sets out
        if (n <= SIDE) {
            let at = P(64u + n);
            let since = t - at;
            if (since >= 0.0) { col += vec3<f32>(1.0, 0.95, 0.8) * 3.0 * exp(-since * 2.5); }
        }
    } else {
        let at = P(64u + f);
        let w = P(64u + 641u + f);
        let tc = at + w * rs / f32(SIDE);
        let since = t - tc;
        if (at < 0.0 || since < 0.0) {
            col = vec3<f32>(0.28, 0.38, 0.7) * select(0.3, 0.12, zoom < 3.0);
        } else {
            col = vec3<f32>(1.0, 0.28, 0.12) * 1.4 * exp(-since * 4.0) + vec3<f32>(0.012, 0.008, 0.014);
        }
    }
    // near, the spiral's path from n to n + 1, a faint thread
    if (zoom > 3.0 && morph < 0.01) {
        let q1 = ulam(n + 1u) * vec2<f32>(1.0, -1.0);
        let p1 = vec2<f32>(q1.x * cs.x - q1.y * cs.y, q1.x * cs.y + q1.y * cs.x) * zoom + vec2<f32>(0.5 * f32(PW), 0.5 * f32(PH));
        let steps = i32(min(length(p1 - px), 80.0));
        for (var k = 0; k < steps; k++) {
            let pp = mix(px, p1, (f32(k) + 0.5) / f32(steps));
            put(i32(pp.x), i32(pp.y), vec3<f32>(0.22, 0.3, 0.55) * 0.35 * min(1.0, (zoom - 3.0) * 0.2));
        }
    }
    // far out, a point is a bilinear dot; near, a disc
    if (rad < 0.9) {
        let fl = floor(px - 0.5);
        let fr = px - 0.5 - fl;
        let x = i32(fl.x);
        let y = i32(fl.y);
        let c = col * 0.55;
        put(x, y, c * (1.0 - fr.x) * (1.0 - fr.y));
        put(x + 1, y, c * fr.x * (1.0 - fr.y));
        put(x, y + 1, c * (1.0 - fr.x) * fr.y);
        put(x + 1, y + 1, c * fr.x * fr.y);
    } else {
        let ri = i32(ceil(rad + 1.0));
        let cx = i32(floor(px.x));
        let cy = i32(floor(px.y));
        for (var dy = -ri; dy <= ri; dy++) {
            for (var dx = -ri; dx <= ri; dx++) {
                let d = length(vec2<f32>(f32(cx + dx) + 0.5, f32(cy + dy) + 0.5) - px);
                let a = clamp(rad - d + 0.5, 0.0, 1.0);
                let halo = exp(-d * d / (rad * rad * 1.5)) * 0.15;
                put(cx + dx, cy + dy, col * (a + halo));
            }
        }
    }
}
"#;

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

pub struct Primes {
    res: Option<Res>,
    sim: Sieve,
    last: f32,
    fresh: bool,
}

impl Compute for Primes {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let state = compute::storage(gpu, "primes state", STATE);
        let spf = compute::storage(gpu, "primes factors", N as usize + 1);
        let metrics = compute::storage(gpu, "primes metrics", 8);
        let mut pipes = Vec::new();
        for e in ["factor", "clear", "splat"] {
            let p = compute::pipeline(gpu, "mathe primes", WGSL, e);
            let g = super::s06::bind(gpu, &p, &[&state, &spf]);
            pipes.push((p, g));
        }
        self.res = Some(Res { state, metrics, pipes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        use super::Sim;
        self.sim.step_to(t, len);
        super::s06::put_metrics(gpu, &r.metrics, self.sim.metrics());
        let Some([factor, clear, splat]) = r.pipes.get(0..3).and_then(|s| <&[_; 3]>::try_from(s).ok()) else { return };
        if self.fresh || t < self.last {
            super::s06::run(encoder, factor, N);
            self.fresh = false;
        }
        self.last = t;
        let (zoom, morph, turn) = view(t, len);
        let mut head = vec![0.0f32; (64 + 641 * 2) as usize];
        if let Some(s) = head.get_mut(..4) {
            s.copy_from_slice(&[zoom, morph, turn, t]);
        }
        for s in head.iter_mut().skip(64) {
            *s = -1.0;
        }
        for (p, at, w) in &self.sim.sched {
            if let Some(s) = head.get_mut(64 + *p as usize) {
                *s = *at;
            }
            if let Some(s) = head.get_mut(64 + 641 + *p as usize) {
                *s = *w;
            }
        }
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&head));
        super::s06::run(encoder, clear, PW * PH * 3);
        super::s06::run(encoder, splat, N);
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
    Some(Box::new(Primes { res: None, sim: Sieve::fresh(20.0), last: 0.0, fresh: true }))
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_sieve_finds_the_primes_and_crosses_off_every_composite() {
        let spf = super::least_factors(100_001);
        let primes = spf.iter().enumerate().filter(|(i, s)| *i >= 2 && **s == *i as u32).count();
        assert_eq!(primes, 9592, "pi(100000)");
        let mut s = super::new();
        s.step_to(1.0, 20.0);
        let early = s.metrics();
        s.step_to(8.0, 20.0);
        let mid = s.metrics();
        s.step_to(19.0, 20.0);
        let late = s.metrics();
        assert!(early.loss > mid.loss && mid.loss > late.loss, "{early:?} {mid:?} {late:?}");
        assert_eq!(late.loss, 0.0, "every composite up to 640^2 has a factor up to 640");
        let below = super::least_factors(400_001);
        assert_eq!(below.iter().enumerate().filter(|(i, s)| *i >= 2 && **s == *i as u32).count(), 33_860, "pi(400000)");
        let mut t = super::new();
        t.step_to(8.0, 20.0);
        assert_eq!(t.metrics(), mid);
    }

    #[test]
    fn the_shader_compiles() {
        if let Err(e) = gpu::wgsl::check(super::WGSL) {
            panic!("{e}");
        }
    }
}
