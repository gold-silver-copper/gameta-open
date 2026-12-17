//! Scene 04 (oszillator): eight squeezed wave packets in one 2D harmonic
//! trap, V = w^2 r^2 / 2 (w = 0.005 per unit time, lattice units, hbar =
//! m = 1), solved live on the GPU: the time-dependent Schrodinger equation
//! on 512 x 512 cells (s04_wave.wgsl, Visscher's explicit scheme). The
//! packets start at rest on a ring of radius 150, each narrower than the
//! trap's ground state (sigma 4.5 against 10): in a harmonic trap they
//! slide in, widening as they speed up, all meet at the centre at a quarter
//! period and their eight plane waves interfere into an eight-fold mandala;
//! they pass through each other, narrow again on the far side at half a
//! period, and come back to meet once more: the trap refocuses exactly.
//!
//! The CPU Sim is the exact solution of the same problem (a Gaussian in a
//! harmonic trap stays Gaussian: centre x0 cos wt, width parameter
//! a(t) = w (a0 cos wt + i w sin wt) / (w cos wt + i a0 sin wt)), sampled on
//! 128 x 128 points: the score's stand-in, and the check of the GPU.
//!
//! metrics: loss <V> (the potential energy), accuracy the shot's progress,
//! step the meetings so far, event a pulse at each; extra [started, the
//! probability within 40 cells of the centre, rms radius / 150, tau / T].

use super::s00::{pulse, C};
use crate::sets::ki::compute::{self, Compute};

pub const W: f32 = 0.005;
pub const RING: f32 = 150.0;
pub const SIG: f32 = 4.5;
pub const NP: usize = 8;
const DT: f32 = 0.25;
const PERIOD: f32 = std::f32::consts::TAU / W;

/// Simulated time at t of a shot len: still until the first meeting is
/// due at 35% of the shot, the second at 85%.
pub fn tau(t: f32, len: f32) -> f32 {
    let rate = (0.5 * PERIOD) / (0.5 * len.max(4.0));
    let t1 = 0.35 * len - 0.25 * PERIOD / rate;
    (rate * (t - t1)).max(0.0)
}

/// The exact state at r (cells from the trap's centre) at time s.
fn exact(x: f32, y: f32, s: f32) -> C {
    let a0 = 1.0 / (2.0 * SIG * SIG);
    let (sn, cs) = (W * s).sin_cos();
    // a = w (a0 c + i w s) / (w c + i a0 s)
    let a = C::new(W, 0.0) * C::new(a0 * cs, W * sn) / C::new(W * cs, a0 * sn);
    let amp = (a.re.max(0.0) / (std::f32::consts::PI * NP as f32)).sqrt();
    let mut out = C::default();
    for j in 0..NP {
        let th = std::f32::consts::TAU * j as f32 / NP as f32;
        let (u, v) = (th.cos(), th.sin());
        // along the packet's own axis: centre RING cos ws, momentum -w RING sin ws
        let xr = x * u + y * v;
        let yr = -x * v + y * u;
        let xc = RING * cs;
        let p = -W * RING * sn;
        let d2 = (xr - xc) * (xr - xc) + yr * yr;
        let e = (C::default() - a).scale(0.5 * d2);
        let m = e.re.max(-80.0).exp();
        out = out + C::expi(e.im + p * xr).scale(m * amp);
    }
    out
}

pub struct Oszi {
    t: f32,
    len: f32,
    centre: f32,
    rms: f32,
    pot: f32,
    meets: f32,
    last: f32,
}

impl Oszi {
    fn fresh() -> Oszi {
        let mut me = Oszi { t: -1.0, len: 20.0, centre: 0.0, rms: 1.0, pot: 0.0, meets: 0.0, last: -1.0 };
        me.eval();
        me
    }
    fn eval(&mut self) {
        let s = tau(self.t.max(0.0), self.len);
        let (mut tot, mut c, mut r2, mut v) = (0.0, 0.0, 0.0, 0.0);
        let h = 8.0;
        for i in 0..64 {
            for j in 0..64 {
                let x = (i as f32 - 31.5) * h;
                let y = (j as f32 - 31.5) * h;
                let p = exact(x, y, s).norm2();
                let rr = x * x + y * y;
                tot += p;
                r2 += p * rr;
                v += p * 0.5 * W * W * rr;
                if rr < 1600.0 {
                    c += p;
                }
            }
        }
        let tot = f32::max(tot, 1e-12);
        self.centre = c / tot;
        self.rms = (r2 / tot).sqrt() / RING;
        self.pot = v / tot;
        // the meetings: at a quarter period, then every half; the last one's
        // shot time, from the clock (so a skip lands on the same pulse)
        let m = (((s / PERIOD - 0.25) * 2.0).floor() + 1.0).max(0.0);
        self.meets = m;
        self.last = if m > 0.0 {
            let rate = (0.5 * PERIOD) / (0.5 * self.len.max(4.0));
            let t1 = 0.35 * self.len - 0.25 * PERIOD / rate;
            t1 + PERIOD * (0.25 + 0.5 * (m - 1.0)) / rate
        } else {
            -1.0
        };
    }
}

impl super::Sim for Oszi {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Oszi::fresh();
        }
        self.t = t;
        self.len = len;
        self.eval();
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let s = tau(self.t.max(0.0), self.len);
        super::Metrics {
            loss: self.pot,
            accuracy: (self.t / self.len.max(1.0)).clamp(0.0, 1.0),
            step: self.meets,
            event: pulse(self.t, self.last),
            extra: [if s > 0.0 { 1.0 } else { 0.0 }, self.centre, self.rms, s / PERIOD],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Oszi::fresh())
}

// ---------- the GPU wave engine, shared with scene 05 ----------

/// A scene on the wave engine: its WGSL piece and its clock and camera.
pub struct Spec {
    pub label: &'static str,
    /// N, DT, SPONGE and the z_* functions (see s04_wave.wgsl).
    pub src: &'static str,
    pub n: u32,
    pub dt: f32,
    /// The world's width the grid spans (the header's 10).
    pub size: f32,
    /// Simulated time at t of a shot len.
    pub tau: fn(f32, f32) -> f32,
    /// eye, fov, at, 0.
    pub camera: fn(f32, f32) -> [f32; 8],
    /// At most this many steps a frame.
    pub cap: u64,
    /// Four numbers for the scene's WGSL (par[4..8]).
    pub extra: [f32; 4],
}

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    par: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

pub struct Wave {
    spec: Spec,
    res: Option<Res>,
    done: u64,
    last: f32,
    fresh: bool,
}

pub fn bind(gpu: &gpu::Gpu, p: &wgpu::ComputePipeline, bufs: &[&wgpu::Buffer]) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> =
        bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("quanten wave"), layout: &p.get_bind_group_layout(0), entries: &entries })
}

/// The camera: eye at `a` radians round the centre, `r` out and `y` up,
/// looking at `at`.
pub fn orbit(a: f32, r: f32, y: f32, at: [f32; 3], fov: f32) -> [f32; 8] {
    [r * a.sin() + at[0], y, r * a.cos() + at[2], fov, at[0], at[1], at[2], 0.0]
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    super::s00::smooth(x, a, b)
}

impl Wave {
    pub fn new(spec: Spec) -> Wave {
        Wave { spec, res: None, done: 0, last: -1.0, fresh: true }
    }
}

impl Compute for Wave {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let n = self.spec.n as usize;
        let m = n / 8;
        let state = compute::storage(gpu, self.spec.label, 64 + 5 * n * n + m * m);
        let acc = compute::storage(gpu, "quanten wave acc", 16);
        let metrics = compute::storage(gpu, "quanten wave metrics", 8);
        let par = compute::storage(gpu, "quanten wave par", 8);
        let src = format!("{}\n{}", self.spec.src, include_str!("s04_wave.wgsl"));
        let mut pipes = Vec::new();
        for e in ["init", "half", "stepr", "stepi", "measure", "mip", "finish"] {
            let p = compute::pipeline(gpu, self.spec.label, &src, e);
            let g = bind(gpu, &p, &[&state, &acc, &metrics, &par]);
            pipes.push((p, g));
        }
        self.res = Some(Res { state, metrics, par, pipes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        let n = self.spec.n.div_ceil(16);
        let m = (self.spec.n / 8).div_ceil(8);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some(self.spec.label), timestamp_writes: None });
        let run = |pass: &mut wgpu::ComputePass, i: usize, x: u32| {
            if let Some((p, g)) = r.pipes.get(i) {
                pass.set_pipeline(p);
                pass.set_bind_group(0, g, &[]);
                pass.dispatch_workgroups(x, x, 1);
            }
        };
        if self.fresh || t < self.last {
            run(&mut pass, 0, n);
            run(&mut pass, 1, n);
            self.done = 0;
            self.fresh = false;
        }
        self.last = t;
        let want = ((self.spec.tau)(t, len) / self.spec.dt) as u64;
        let todo = want.saturating_sub(self.done).min(self.spec.cap);
        for _ in 0..todo {
            run(&mut pass, 2, n);
            run(&mut pass, 3, n);
        }
        self.done += todo;
        run(&mut pass, 4, n);
        run(&mut pass, 5, m);
        run(&mut pass, 6, 1);
        drop(pass);
        let cam = (self.spec.camera)(t, len);
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&cam));
        gpu.queue.write_buffer(&r.state, 40, bytemuck::cast_slice(&[self.spec.size, self.spec.n as f32]));
        let tau = self.done as f32 * self.spec.dt;
        let [e0, e1, e2, e3] = self.spec.extra;
        gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&[t, len, self.done as f32, tau, e0, e1, e2, e3]));
    }

    fn state(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.state,
            None => unopened(),
        }
    }

    fn metrics(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.metrics,
            None => unopened(),
        }
    }
}

/// state() and metrics() are only asked for after open() made them.
pub fn unopened() -> ! {
    std::process::abort()
}

const SRC: &str = r#"
const N: u32 = 512u;
const DT: f32 = 0.25;
const SPONGE: f32 = 12.0;
const W: f32 = 0.005;
const RING: f32 = 150.0;
const SIG: f32 = 4.5;
const C0: f32 = 255.5;
const PERIOD: f32 = 1256.637;
fn z_v(x: f32, y: f32) -> f32 {
    let r2 = (x - C0) * (x - C0) + (y - C0) * (y - C0);
    return 0.5 * W * W * r2;
}
fn z_psi0(x: f32, y: f32) -> vec2<f32> {
    let a0 = 1.0 / (2.0 * SIG * SIG);
    let amp = sqrt(a0 / 3.14159265 / 8.0);
    var s = 0.0;
    for (var j = 0; j < 8; j++) {
        let th = 6.2831853 * f32(j) / 8.0;
        let d = vec2<f32>(x - C0 - RING * cos(th), y - C0 - RING * sin(th));
        s += amp * exp(-0.5 * a0 * dot(d, d));
    }
    return vec2<f32>(s, 0.0);
}
fn z_zone(x: f32, y: f32) -> u32 {
    let r2 = (x - C0) * (x - C0) + (y - C0) * (y - C0);
    return select(1u, 0u, r2 < 1600.0);
}
fn z_height(v: f32, rho: f32) -> f32 { return min(v, 1.1) * 1.15 + rho * 800.0; }
fn z_col(re: f32, im: f32, v: f32, rho: f32) -> vec4<f32> {
    let h0 = 0.5 + 0.5 * cos(atan2(im, re) + vec3<f32>(0.0, -2.1, -4.2));
    let hue = h0 * h0 * 1.3;
    return vec4<f32>(hue, sqrt(rho / 1.6e-3));
}
fn z_finish(a: array<f32, 9>) {
    let tau = par[3];
    let tot = max(a[0] + a[1], 1e-9);
    // the meetings come at a quarter and three quarters of the period
    let ph = tau / PERIOD;
    let k = floor((ph - 0.25) * 2.0) + 1.0;
    let since = (ph - 0.25 - 0.5 * max(k - 1.0, 0.0)) * PERIOD;
    mt[0] = a[8] / tot;
    mt[1] = clamp(par[0] / max(par[1], 1.0), 0.0, 1.0);
    mt[2] = max(k, 0.0);
    mt[3] = select(0.0, exp(-max(since, 0.0) / 40.0), tau > 0.25 * PERIOD);
    mt[4] = select(0.0, 1.0, tau > 0.0);
    mt[5] = a[0] / tot;
    mt[6] = sqrt(a[6] / tot) * f32(N) / RING;
    mt[7] = ph;
    st[12] = a[0] / tot;
    st[13] = tot;
    st[14] = ph;
    st[15] = mt[3];
}
"#;

fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    // a low pass round the ring, rising high over the first meeting, down
    // and round, then up over the second
    // close in over each meeting (35% and 85% of the shot)
    let lift = smooth(0.2, 0.34, s) * (1.0 - smooth(0.42, 0.6, s)) + smooth(0.68, 0.82, s);
    let a = 0.6 + 1.5 * s;
    let r = 6.4 - 4.6 * lift;
    let y = 2.8 + 0.4 * lift;
    orbit(a, r, y, [0.0, 0.3 + 0.2 * lift, 0.0], 1.0 - 0.15 * lift)
}

/// The eight packets swing in the trap on the GPU; the CPU Sim above is the
/// exact solution, the score's stand-in.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Wave::new(Spec { label: "quanten oszillator", src: SRC, n: 512, dt: DT, size: 8.0, tau, camera, cap: 24, extra: [0.0; 4] })))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_packets_meet_at_the_centre_and_part_again() {
        let mut a = super::Oszi::fresh();
        let mut most = 0.0f32;
        let mut t = 0.0;
        while t <= 20.0 {
            a.step_to(t, 20.0);
            let m = a.metrics();
            assert!(m.loss.is_finite() && m.extra.iter().all(|v| v.is_finite()), "{t} {m:?}");
            if t < 1.0 {
                assert!(m.extra[1] < 1e-3 && (m.extra[2] - 1.0).abs() < 0.05, "{t} {m:?}");
            }
            most = most.max(m.extra[1]);
            t += 0.25;
        }
        // all of it at the centre at the first meeting (7 s), and two meetings
        assert!(most > 0.5, "{most}");
        assert!(a.metrics().step >= 2.0, "{:?}", a.metrics());
        let mut b = super::Oszi::fresh();
        b.step_to(a.t, 20.0);
        assert_eq!(b.metrics(), a.metrics());
    }

    #[test]
    fn the_wave_engine_compiles() {
        let src = format!("{}\n{}", super::SRC, include_str!("s04_wave.wgsl"));
        if let Err(e) = gpu::wgsl::check(&src) {
            panic!("{e}");
        }
    }

    #[test]
    fn the_exact_state_stays_normalised() {
        for s in [0.0, 200.0, 314.0, 700.0] {
            let mut tot = 0.0f32;
            for i in 0..256 {
                for j in 0..256 {
                    tot += super::exact((i as f32 - 127.5) * 2.0, (j as f32 - 127.5) * 2.0, s).norm2() * 4.0;
                }
            }
            assert!((tot - 1.0).abs() < 0.03, "{s} {tot}");
        }
    }
}
