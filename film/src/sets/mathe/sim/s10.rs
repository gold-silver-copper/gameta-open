//! Scene 10 (chaos): Lorenz's attractor (1963), sigma 10, rho 28, beta 8/3.
//! On the GPU 131072 trajectories start in a ball 0.05 across and are
//! integrated by RK4; the ball stretches and folds until it is the
//! butterfly. Then two points that start 1e-9 apart (the CPU, f64 RK4) fly
//! together for a while and then apart, exponentially; the Lyapunov
//! exponent is measured the way Benettin did (a shadow 1e-9 away, its
//! separation's growth logged and renormalised each step), towards 0.906.
//! Last, Rössler's attractor (a 0.2, b 0.2, c 5.7): a new cloud wound
//! round its band, its fold.
//!
//! data: [phase mix: cloud, twins, rossler; twin brightness, separation
//! (display units), 0...] at 0; the twins' trails [x, y, z] x TRAIL from 16
//! and from 16 + 3 TRAIL (display coordinates, newest first).
//! gstate: camera [eye xyz, fov, at xyz, cloud brightness] at 0; the
//! cloud's picture RGB u32 (1/65536) at IMG, PW x PH.
//! metrics: loss log10 of the twins' separation (-9 at the start; the cloud's
//! missing spread before), accuracy the Lyapunov exponent measured so far,
//! step the integration steps, event a pulse each time the twin changes
//! wings, extra [lyapunov, separation, model time, phase].

use crate::sets::ki::compute::{self, Compute};

pub const TRAIL: usize = 120;
const N: u32 = 131072;
const IMG: u32 = 256;
const PW: u32 = 960;
const PH: u32 = 540;
/// The phases' starts as shares of the shot.
const TWINS: f32 = 0.36;
const ROSS: f32 = 0.72;
const LAMBDA: f64 = 0.9056;
const D0: f64 = 1e-9;
const DT: f64 = 0.002;

type V = [f64; 3];

fn lorenz(p: V) -> V {
    [10.0 * (p[1] - p[0]), p[0] * (28.0 - p[2]) - p[1], p[0] * p[1] - 8.0 / 3.0 * p[2]]
}

fn rossler(p: V) -> V {
    [-p[1] - p[2], p[0] + 0.2 * p[1], 0.2 + p[2] * (p[0] - 5.7)]
}

fn rk4(f: fn(V) -> V, p: V, h: f64) -> V {
    let add = |a: V, b: V, s: f64| [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s];
    let k1 = f(p);
    let k2 = f(add(p, k1, h / 2.0));
    let k3 = f(add(p, k2, h / 2.0));
    let k4 = f(add(p, k3, h));
    [
        p[0] + h / 6.0 * (k1[0] + 2.0 * k2[0] + 2.0 * k3[0] + k4[0]),
        p[1] + h / 6.0 * (k1[1] + 2.0 * k2[1] + 2.0 * k3[1] + k4[1]),
        p[2] + h / 6.0 * (k1[2] + 2.0 * k2[2] + 2.0 * k3[2] + k4[2]),
    ]
}

fn dist(a: V, b: V) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Lorenz coordinates to the picture's (y up, about unit size).
pub fn show(p: V) -> [f32; 3] {
    [(p[0] / 18.0) as f32, ((p[2] - 24.0) / 18.0) as f32, (p[1] / 18.0) as f32]
}

/// Model time the cloud has run at shot time t, and the twins'.
fn cloud_time(t: f32, len: f32) -> f64 {
    (t / (len * TWINS)) as f64 * 9.0
}
fn twin_time(t: f32, len: f32) -> f64 {
    ((t - len * TWINS) / (len * (ROSS - TWINS))).max(0.0) as f64 * 30.0
}
fn ross_time(t: f32, len: f32) -> f64 {
    ((t - len * ROSS) / (len * (1.0 - ROSS))).max(0.0) as f64 * 40.0
}

/// The twins and Benettin's shadow.
pub struct Chaos {
    a: V,
    b: V,
    shadow: V,
    log_sum: f64,
    tau: f64,
    trail: Vec<(V, V)>,
    wing: f64,
    switches: u32,
    switched_at: f64,
    steps: u64,
    t: f32,
    len: f32,
}

impl Chaos {
    fn fresh() -> Chaos {
        // a point on the attractor: 30 time units from (1, 1, 1)
        let mut a = [1.0, 1.0, 1.0];
        for _ in 0..(30.0 / DT) as usize {
            a = rk4(lorenz, a, DT);
        }
        let b = [a[0] + D0, a[1], a[2]];
        Chaos { a, b, shadow: b, log_sum: 0.0, tau: 0.0, trail: vec![(a, b)], wing: a[0].signum(), switches: 0, switched_at: -9.0, steps: 0, t: 0.0, len: 24.0 }
    }

    fn advance(&mut self, to: f64) {
        while self.tau + DT <= to {
            self.a = rk4(lorenz, self.a, DT);
            self.b = rk4(lorenz, self.b, DT);
            self.shadow = rk4(lorenz, self.shadow, DT);
            let d = dist(self.a, self.shadow);
            self.log_sum += (d / D0).ln();
            self.shadow = [
                self.a[0] + (self.shadow[0] - self.a[0]) * D0 / d,
                self.a[1] + (self.shadow[1] - self.a[1]) * D0 / d,
                self.a[2] + (self.shadow[2] - self.a[2]) * D0 / d,
            ];
            self.tau += DT;
            self.steps += 1;
            if self.a[0].signum() != self.wing && self.a[0].abs() > 1.0 {
                self.wing = self.a[0].signum();
                self.switches += 1;
                self.switched_at = self.tau;
            }
            if self.steps % 6 == 0 {
                self.trail.insert(0, (self.a, self.b));
                self.trail.truncate(TRAIL);
            }
        }
    }

    /// The Lyapunov exponent measured so far.
    pub fn lyapunov(&self) -> f64 {
        if self.tau > 0.0 { self.log_sum / self.tau } else { 0.0 }
    }

    fn phase(&self) -> (f32, f32, f32) {
        let (t, len) = (self.t, self.len);
        let twins = ((t - len * TWINS) / 0.8).clamp(0.0, 1.0) * (1.0 - ((t - len * ROSS) / 0.6).clamp(0.0, 1.0));
        let ross = ((t - len * ROSS) / 0.6).clamp(0.0, 1.0);
        (1.0 - ross, twins, ross)
    }
}

impl super::Sim for Chaos {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Chaos::fresh();
        }
        self.t = t;
        self.len = len.max(6.0);
        self.advance(twin_time(t, self.len));
    }

    fn data(&self, out: &mut [f32]) {
        let (cloud, twins, ross) = self.phase();
        let sep = dist(self.a, self.b) / 18.0;
        if let Some(s) = out.get_mut(0..6) {
            s.copy_from_slice(&[cloud, twins, ross, twins, sep as f32, self.trail.len() as f32]);
        }
        for (i, (a, b)) in self.trail.iter().enumerate() {
            if let Some(s) = out.get_mut(16 + i * 3..19 + i * 3) {
                s.copy_from_slice(&show(*a));
            }
            if let Some(s) = out.get_mut(16 + (TRAIL + i) * 3..19 + (TRAIL + i) * 3) {
                s.copy_from_slice(&show(*b));
            }
        }
    }

    fn metrics(&self) -> super::Metrics {
        let sep = dist(self.a, self.b);
        let (_, twins, ross) = self.phase();
        let spread = (cloud_time(self.t, self.len) / 7.0).min(1.0) as f32;
        let loss = if twins > 0.0 || ross > 0.0 { sep.log10() as f32 } else { 1.0 - spread };
        super::Metrics {
            loss,
            accuracy: if self.tau > 0.0 { self.lyapunov() as f32 } else { spread },
            step: self.steps as f32,
            event: (1.0 - (self.tau - self.switched_at) as f32 * 2.0).max(0.0),
            extra: [self.lyapunov() as f32, sep as f32, self.tau as f32, if ross > 0.0 { 2.0 } else if twins > 0.0 { 1.0 } else { 0.0 }],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Chaos::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_twins_part_and_the_lyapunov_exponent_is_lorenzs() {
        let mut a = super::Chaos::fresh();
        a.step_to(9.0, 24.0);
        assert!(super::dist(a.a, a.b) < 1e-6);
        a.step_to(17.0, 24.0);
        let m = a.metrics();
        // 29 model time units: 1e-9 grows to the attractor's size.
        assert!(m.extra[1] > 1.0, "separation {}", m.extra[1]);
        let mut b = super::Chaos::fresh();
        b.step_to(12.0, 24.0);
        b.step_to(17.0, 24.0);
        assert_eq!(b.metrics(), m);
        // A long run measures the exponent: 0.906 for sigma 10, rho 28, beta 8/3.
        let mut c = super::Chaos::fresh();
        c.advance(300.0);
        assert!((c.lyapunov() - super::LAMBDA).abs() < 0.05, "lambda {}", c.lyapunov());
        // Rossler's flow stays on its band.
        let mut p = [1.0, 1.0, 0.0];
        for _ in 0..50000 {
            p = super::rk4(super::rossler, p, 0.005);
        }
        assert!(p[0].abs() < 15.0 && p[1].abs() < 15.0 && p[2] < 30.0, "{p:?}");
    }
}

// ---------- the GPU: the cloud ----------

const CLOUD: &str = r#"
@group(0) @binding(0) var<storage, read_write> pts: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> st: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> par: array<f32>;
fn touch() { _ = pts[0]; _ = atomicLoad(&st[0]); _ = par[0]; }
const N: u32 = 131072u;
const IMG: u32 = 256u;
const PW: u32 = 960u;
const PH: u32 = 540u;
fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return f32(pcg(pcg(a) ^ (b * 0x9e3779b9u)) >> 8u) / 16777216.0; }
fn sf(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&st[i])); }

fn field(p: vec3<f32>, mode: f32) -> vec3<f32> {
    if (mode < 0.5) {
        return vec3<f32>(10.0 * (p.y - p.x), p.x * (28.0 - p.z) - p.y, p.x * p.y - 8.0 / 3.0 * p.z);
    }
    return vec3<f32>(-p.y - p.z, p.x + 0.2 * p.y, 0.2 + p.z * (p.x - 5.7));
}

// A ball of starts: 0.05 across round a point of the Lorenz attractor, or a
// short arc of Rossler's orbit.
@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let mode = par[0];
    let u = vec3<f32>(rnd(i, 1u), rnd(i, 2u), rnd(i, 3u)) * 2.0 - 1.0;
    let r = pow(rnd(i, 4u), 0.333);
    let o = normalize(u + vec3<f32>(1e-4)) * r;
    if (mode < 0.5) {
        pts[i] = vec4<f32>(vec3<f32>(-6.2, -9.4, 18.6) + o * 0.025, 0.5 + 0.5 * o.x);
    } else {
        pts[i] = vec4<f32>(vec3<f32>(0.0, -7.6, 0.03) + o * 0.6, 0.5 + 0.5 * o.y);
    }
}

@compute @workgroup_size(256)
fn advance(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let mode = par[0];
    let h = par[1];
    let n = i32(par[2]);
    var p = pts[i].xyz;
    for (var k = 0; k < n; k++) {
        let k1 = field(p, mode);
        let k2 = field(p + k1 * h * 0.5, mode);
        let k3 = field(p + k2 * h * 0.5, mode);
        let k4 = field(p + k3 * h, mode);
        p += (k1 + 2.0 * k2 + 2.0 * k3 + k4) * h / 6.0;
    }
    pts[i] = vec4<f32>(p, pts[i].w);
}

// The picture fades (the trails), then every point is added in.
@compute @workgroup_size(256)
fn fade(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < PW * PH * 3u) {
        let v = atomicLoad(&st[IMG + i]);
        atomicStore(&st[IMG + i], u32(f32(v) * par[3]));
    }
}

fn put(x: i32, y: i32, c: vec3<f32>) {
    if (x < 0 || y < 0 || x >= i32(PW) || y >= i32(PH)) { return; }
    let at = IMG + (u32(y) * PW + u32(x)) * 3u;
    let q = vec3<u32>(min(c * 65536.0, vec3<f32>(1e8)));
    atomicAdd(&st[at], q.x);
    atomicAdd(&st[at + 1u], q.y);
    atomicAdd(&st[at + 2u], q.z);
}

fn hue(h: f32) -> vec3<f32> {
    // ember, gold, ivory, ice, violet blue
    let a = vec3<f32>(1.0, 0.35, 0.12);
    let b = vec3<f32>(1.0, 0.78, 0.4);
    let c = vec3<f32>(0.55, 0.85, 1.0);
    let d = vec3<f32>(0.35, 0.4, 1.0);
    let k = clamp(h, 0.0, 1.0) * 3.0;
    if (k < 1.0) { return mix(a, b, k); }
    if (k < 2.0) { return mix(b, c, k - 1.0); }
    return mix(c, d, k - 2.0);
}

@compute @workgroup_size(256)
fn splat(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let q = pts[i];
    var w = q.xyz;
    if (par[0] < 0.5) {
        w = vec3<f32>(q.x / 18.0, (q.z - 24.0) / 18.0, q.y / 18.0);
    } else {
        w = vec3<f32>(q.x / 9.5, q.z / 9.5 - 0.45, q.y / 9.5);
    }
    let eye = vec3<f32>(sf(0u), sf(1u), sf(2u));
    let at = vec3<f32>(sf(4u), sf(5u), sf(6u));
    let fw = normalize(at - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let fl = 0.5 / tan(sf(3u) * 0.5);
    let v = w - eye;
    let z = dot(v, fw);
    if (z < 0.1) { return; }
    let uv = vec2<f32>(dot(v, rt), dot(v, up)) * fl / z;
    let pp = vec2<f32>(uv.x * f32(PH) + 0.5 * f32(PW), -uv.y * f32(PH) + 0.5 * f32(PH));
    let cl = hue(q.w) * par[4] / (z * z);
    let fl0 = floor(pp - 0.5);
    let fr = pp - 0.5 - fl0;
    let x = i32(fl0.x);
    let y = i32(fl0.y);
    put(x, y, cl * (1.0 - fr.x) * (1.0 - fr.y));
    put(x + 1, y, cl * fr.x * (1.0 - fr.y));
    put(x, y + 1, cl * (1.0 - fr.x) * fr.y);
    put(x + 1, y + 1, cl * fr.x * fr.y);
}
"#;

struct Res {
    state: wgpu::Buffer,
    par: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

pub struct Cloud {
    res: Option<Res>,
    sim: Chaos,
    /// RK4 steps the cloud has taken, and in which flow (0 Lorenz, 1 Rossler).
    done: u64,
    mode: u32,
    last: f32,
    fresh: bool,
}

/// The camera: a slow turn round the attractor.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let a = 0.35 + 1.4 * s;
    let r = 3.3 - 0.4 * (s * 3.0).sin().abs();
    [r * a.sin(), 0.55 - 0.2 * s, r * a.cos(), 0.82, 0.0, 0.0, 0.0, 1.0]
}

const H: f32 = 0.0025;

impl Compute for Cloud {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let pts = compute::storage(gpu, "chaos points", N as usize * 4);
        let par = compute::storage(gpu, "chaos par", 8);
        let metrics = compute::storage(gpu, "chaos metrics", 8);
        let state = compute::storage(gpu, "chaos state", (IMG + PW * PH * 3) as usize);
        let mut pipes = Vec::new();
        for e in ["init", "advance", "fade", "splat"] {
            let p = compute::pipeline(gpu, "mathe chaos", CLOUD, e);
            let entries = [&pts, &state, &par].iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect::<Vec<_>>();
            let g = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("mathe chaos"), layout: &p.get_bind_group_layout(0), entries: &entries });
            pipes.push((p, g));
        }
        self.res = Some(Res { state, par, metrics, pipes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        use super::Sim;
        let Some(r) = &self.res else { return };
        let run = |enc: &mut wgpu::CommandEncoder, i: usize, n: u32| {
            if let Some((p, g)) = r.pipes.get(i) {
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("mathe chaos"), timestamp_writes: None });
                pass.set_pipeline(p);
                pass.set_bind_group(0, g, &[]);
                pass.dispatch_workgroups(n, 1, 1);
            }
        };
        let len = len.max(6.0);
        let mode = u32::from(t >= len * ROSS);
        let want_time = if mode == 0 { cloud_time(t, len) } else { ross_time(t, len) };
        let want = (want_time / H as f64) as u64;
        let restart = self.fresh || t < self.last || mode != self.mode;
        if restart {
            gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&[mode as f32, H, 0.0, 0.0, 0.0]));
            run(encoder, 0, N / 256);
            self.done = 0;
            self.mode = mode;
            self.fresh = false;
        }
        if t < self.last {
            self.sim = Chaos::fresh();
        }
        self.last = t;
        let n = want.saturating_sub(self.done).min(96);
        self.done += n;
        let (cloud, _, ross) = self.sim.phase();
        let bright = 0.07 * (if mode == 0 { 0.35 + 0.65 * cloud.max(1.0 - self.sim.phase().1 * 0.7) } else { ross.max(0.05) });
        gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&[mode as f32, H, n as f32, 0.8, bright]));
        if n > 0 {
            run(encoder, 1, N / 256);
        }
        run(encoder, 2, PW * PH * 3 / 256 + 1);
        run(encoder, 3, N / 256);
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&camera(t, len)));
        self.sim.step_to(t, len);
        let m = self.sim.metrics();
        let mut out = [m.loss, m.accuracy, m.step, m.event, m.extra[0], m.extra[1], m.extra[2], m.extra[3]];
        if mode == 1 {
            out[2] = self.done as f32;
        }
        gpu.queue.write_buffer(&r.metrics, 0, bytemuck::cast_slice(&out));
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

/// The cloud runs on the GPU; the twins and the exponent on the CPU.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Cloud { res: None, sim: Chaos::fresh(), done: 0, mode: 0, last: 0.0, fresh: true }))
}
