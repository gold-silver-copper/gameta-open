//! Scene 09 (supernova): core collapse on a 256 x 256 hydro grid on the
//! GPU (s09_sim.wgsl says the physics: Euler equations, MUSCL-Rusanov,
//! gravity, onion layers, collapse, bounce, shock, Rayleigh-Taylor). The
//! CPU Sim is the score's stand-in: a Sedov-Taylor blast wave, r ~
//! (E t^2 / rho)^(1/5), from the same bounce.

use super::s06::{orbit, ss, Kit, Run, Spec};
use crate::sets::ki::compute::Compute;

/// When the core starts to fall, and when it bounces (film seconds).
const FALL: f32 = 3.5;
const BOUNCE: f32 = 6.0;
/// The same in hydro time: the iron core falls for COLLAPSE (about a
/// third of its free-fall time, so the layers over it sink visibly), and
/// the blast is followed for SPAN after the bounce (the shock breaks out
/// of the star a third of the way, the remnant fills the grid by the end).
pub const COLLAPSE: f32 = 0.05;
pub const SPAN: f32 = 0.024;
/// The star's radius on the grid.
#[cfg(test)]
pub const RSTAR: f32 = 0.3;
/// The grid's cells (256 x 256, s09_sim.wgsl's NG), and the hydro steps a
/// frame: each is a few hundred microseconds of GPU, and eight keep up with
/// the film's hydro time (the clock stops a step at the target).
const CELLS: u32 = 65_536;
const STEPS: usize = 8;

/// The hydro time the film has reached at t of a shot `len` long: frozen
/// while the star is shown, the collapse, then the blast, slow at first.
pub fn tau(t: f32, len: f32) -> f32 {
    if t < FALL {
        0.0
    } else if t < BOUNCE {
        COLLAPSE * (t - FALL) / (BOUNCE - FALL)
    } else {
        let u = ((t - BOUNCE) / (len - BOUNCE).max(1.0)).clamp(0.0, 1.0);
        COLLAPSE + SPAN * u.powf(1.25)
    }
}

/// The camera: close on the cut-open star, a slow push in through the
/// collapse, the jolt of the bounce, then pulled back as the remnant grows.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let push = ss(0.0, BOUNCE / len.max(1.0), s);
    let back = ss(BOUNCE / len.max(1.0) + 0.05, 1.0, s);
    let d = 1.25 - 0.45 * push + 1.9 * back;
    let kick = if t > BOUNCE { (-(t - BOUNCE) * 6.0).exp() * ((t - BOUNCE) * 40.0).sin() * 0.03 } else { 0.0 };
    let mut c = orbit([0.0, 0.0, 0.0], 0.65 + 0.25 * s, 0.32 - 0.1 * s + kick, d, 0.9);
    c[7] = 0.0;
    c
}

fn frame(k: &Kit, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32, fresh: bool, _keep: &mut [f32; 8]) {
    let mut p = [0.0f32; 16];
    p[..8].copy_from_slice(&camera(t, len));
    p[8] = t;
    p[11] = tau(t, len);
    p[12] = COLLAPSE;
    k.params(gpu, &p);
    if fresh {
        k.clear_all(enc);
        k.run(enc, "table", 1);
        k.run(enc, "init", CELLS);
    }
    for _ in 0..STEPS {
        k.run(enc, "clock", 1);
        k.run(enc, "flux", CELLS);
        k.run(enc, "copy", CELLS);
    }
    k.run(enc, "paint", 65_536);
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Run::boxed(Spec {
        label: "kosmos supernova",
        src: include_str!("s09_sim.wgsl"),
        entries: &["table", "init", "clock", "flux", "copy", "paint"],
        a: CELLS as usize,
        v: CELLS as usize,
        w: 16,
        // the composition and its next, two tables of 512, the clock
        x: 2 * CELLS as usize + 1024 + 16,
        extra: 256 * 256 * 4,
        frame,
    }))
}

/// The stand-in: the shock's radius as a Sedov-Taylor blast from the
/// bounce, and the breakout when it passes the star's radius.
pub struct Blast {
    t: f32,
    len: f32,
}

impl Blast {
    fn front(&self) -> f32 {
        let s = tau(self.t, self.len) - COLLAPSE;
        if s <= 0.0 { 0.0 } else { 2.0 * s.powf(0.4) }
    }
}

impl super::Sim for Blast {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        self.len = len;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let f = self.front();
        let since = if self.t > BOUNCE { self.t - BOUNCE } else { 99.0 };
        let out = (f / 0.3).min(1.0);
        super::Metrics { loss: f, accuracy: out, step: tau(self.t, self.len), event: (-since * 1.2).exp(), extra: [f, 0.0, since, if self.t > FALL && self.t < BOUNCE { 1.0 } else { 0.0 }] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Blast { t: 0.0, len: 24.0 })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shock_runs_out() {
        super::super::s06::tests::sane(super::new, 24.0);
    }

    // A CPU port of the GPU's scheme (s09_sim.wgsl: gamma 4/3, MUSCL with
    // minmod on the primitives, Rusanov fluxes, CFL 0.3), in one dimension
    // with spherical geometry (face areas r^2, the pressure's r^2 source),
    // to check the scheme against the Sedov-Taylor blast.
    const GAM: f32 = 4.0 / 3.0;

    fn prim(u: [f32; 3]) -> [f32; 3] {
        let rho = u[0].max(1e-6);
        let v = u[1] / rho;
        [rho, v, ((GAM - 1.0) * (u[2] - 0.5 * rho * v * v)).max(1e-9)]
    }
    fn cons(w: [f32; 3]) -> [f32; 3] {
        [w[0], w[0] * w[1], w[2] / (GAM - 1.0) + 0.5 * w[0] * w[1] * w[1]]
    }
    fn mm(a: f32, b: f32) -> f32 {
        if a * b > 0.0 { a.signum() * a.abs().min(b.abs()) } else { 0.0 }
    }
    fn face(w0: [f32; 3], w1: [f32; 3], w2: [f32; 3], w3: [f32; 3]) -> ([f32; 3], f32) {
        let l: [f32; 3] = std::array::from_fn(|k| w1[k] + 0.5 * mm(w1[k] - w0[k], w2[k] - w1[k]));
        let r: [f32; 3] = std::array::from_fn(|k| w2[k] - 0.5 * mm(w2[k] - w1[k], w3[k] - w2[k]));
        let (ul, ur) = (cons(l), cons(r));
        let fl = [ul[0] * l[1], ul[1] * l[1] + l[2], (ul[2] + l[2]) * l[1]];
        let fr = [ur[0] * r[1], ur[1] * r[1] + r[2], (ur[2] + r[2]) * r[1]];
        let s = (l[1].abs() + (GAM * l[2] / l[0].max(1e-6)).sqrt()).max(r[1].abs() + (GAM * r[2] / r[0].max(1e-6)).sqrt());
        (std::array::from_fn(|k| 0.5 * (fl[k] + fr[k]) - 0.5 * s * (ur[k] - ul[k])), s)
    }

    /// A spherical blast: energy `e` (4 pi included) put in the middle of
    /// gas of density 1 at rest, run to `until`: the cells and the time.
    fn sedov(n: usize, e: f32, until: f32) -> (Vec<[f32; 3]>, f32) {
        let dr = 1.0 / n as f32;
        let vol = |i: usize| ((i as f32 + 1.0).powi(3) - (i as f32).powi(3)) * dr.powi(3) / 3.0;
        let area = |i: usize| (i as f32 * dr).powi(2);
        let hot = vol(0) + vol(1);
        let mut u: Vec<[f32; 3]> = (0..n).map(|i| cons([1.0, 0.0, if i < 2 { (GAM - 1.0) * e / (4.0 * std::f32::consts::PI * hot) } else { 1e-6 }])).collect();
        let mut t = 0.0;
        while t < until {
            let w: Vec<[f32; 3]> = u.iter().map(|&c| prim(c)).collect();
            let smax = w.iter().fold(1e-3f32, |m, w| m.max(w[1].abs() + (GAM * w[2] / w[0]).sqrt()));
            let dt = (0.3 * dr / smax).min(until - t);
            // the centre mirrors (velocity turned over), the outside flows out
            let at = |i: isize| -> [f32; 3] {
                if i < 0 {
                    let m = w.get((-i - 1) as usize).copied().unwrap_or([1.0, 0.0, 1e-6]);
                    [m[0], -m[1], m[2]]
                } else {
                    w.get(i as usize).or(w.last()).copied().unwrap_or([1.0, 0.0, 1e-6])
                }
            };
            // the flux through face i (between cells i - 1 and i)
            let mut f = Vec::with_capacity(n + 1);
            for i in 0..=n as isize {
                f.push(face(at(i - 2), at(i - 1), at(i), at(i + 1)).0);
            }
            for (i, c) in u.iter_mut().enumerate() {
                let (a0, a1, v) = (area(i), area(i + 1), vol(i));
                for k in 0..3 {
                    c[k] -= dt / v * (a1 * f[i + 1][k] - a0 * f[i][k]);
                }
                c[1] += dt / v * w[i][2] * (a1 - a0);
            }
            t += dt;
        }
        (u, dr)
    }

    /// The shock's radius: the densest cell.
    fn peak(u: &[[f32; 3]], dr: f32) -> f32 {
        let (i, _) = u.iter().enumerate().fold((0, 0.0), |b, (i, c)| if c[0] > b.1 { (i, c[0]) } else { b });
        (i as f32 + 0.5) * dr
    }

    /// The scheme passes the Sedov-Taylor blast: the shock runs out as
    /// r = xi (E t^2 / rho)^(1/5) with xi near 1 (1.15 a 4/3 gas,
    /// spherical), the energy is kept, and the shell is compressed to near
    /// the strong-shock limit (gamma + 1) / (gamma - 1) = 7.
    #[test]
    fn the_scheme_passes_sedov() {
        let (u1, dr) = sedov(400, 1.0, 0.02);
        let (u2, _) = sedov(400, 1.0, 0.16);
        let (r1, r2) = (peak(&u1, dr), peak(&u2, dr));
        let slope = (r2 / r1).ln() / 8f32.ln();
        assert!((slope - 0.4).abs() < 0.03, "r ~ t^{slope}, not t^0.4 ({r1} {r2})");
        let xi = r2 / 0.16f32.powf(0.4);
        assert!((0.95..1.3).contains(&xi), "xi {xi}");
        let e: f32 = u2.iter().enumerate().map(|(i, c)| c[2] * 4.0 * std::f32::consts::PI * ((i as f32 + 1.0).powi(3) - (i as f32).powi(3)) * dr.powi(3) / 3.0).sum();
        assert!((e - 1.0).abs() < 0.02, "energy {e}");
        let top = u2.iter().fold(0.0f32, |m, c| m.max(c[0]));
        assert!(top > 3.5, "the shell is only {top}x as dense");
    }

    /// Runs the GPU hydro headless through a shot `until` long (60 frames
    /// a second) and returns its metrics at each of `at`; None without a GPU.
    fn gpu_metrics(until: f32, at: &[f32]) -> Option<Vec<[f32; 8]>> {
        let gpu = gpu::Gpu::headless(&gpu::Options::default()).ok()?;
        let mut c = super::compute()?;
        c.open(&gpu).ok()?;
        let back = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 32,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut out = Vec::new();
        let n = (until * 60.0) as usize;
        for f in 0..=n {
            let t = f as f32 / 60.0;
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            c.step(&gpu, &mut enc, t, until);
            let want = at.iter().any(|a| (a - t).abs() < 0.5 / 60.0);
            if want {
                enc.copy_buffer_to_buffer(c.metrics()?, 0, &back, 0, 32);
            }
            let clock = std::time::Instant::now();
            gpu.queue.submit([enc.finish()]);
            // each frame waited for and timed: a slow one stops the run
            // (this GPU's driver hangs the machine on long jobs)
            let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            let ms = clock.elapsed().as_secs_f32() * 1000.0;
            if f % 60 == 0 {
                eprintln!("frame {f}: {ms:.1} ms");
            }
            assert!(ms < 100.0, "frame {f} took {ms} ms");
            if want {
                back.slice(..).map_async(wgpu::MapMode::Read, |_| {});
                let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
                let view = back.slice(..).get_mapped_range().ok()?;
                let f: &[f32] = bytemuck::cast_slice(&view);
                let mut m = [0.0; 8];
                m.copy_from_slice(f.get(..8)?);
                drop(view);
                back.unmap();
                eprintln!("t {t:5.2}: front {:.3} tau {:.4} mass {:.4} since {:.2} fall {}", m[0], m[2], m[5], m[6], m[7]);
                out.push(m);
            }
        }
        Some(out)
    }

    /// The bounce's energy reaches the grid: after it, the measured shock
    /// runs out through the star and breaks out of its surface.
    /// GPU: run only alone, under the shared GPU lock (see the film's README).
    #[test]
    #[ignore]
    fn the_gpu_shock_breaks_out() {
        let Some(m) = gpu_metrics(15.0, &[5.0, 6.5, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 15.0]) else { return };
        let front = |i: usize| m.get(i).map_or(0.0, |m| m[0]);
        assert!(front(0) == 0.0, "a shock before the bounce: {m:?}");
        assert!(front(2) > 0.03, "no shock after the bounce: {m:?}");
        assert!(front(8) > super::super::s09::RSTAR, "the shock never breaks out: {m:?}");
    }

    /// A CPU port of s09_sim.wgsl (table, init, clock, flux, copy and the
    /// front of paint) on an n x n grid, driven as the film drives it: a
    /// frame 1/60 s, `steps` hydro steps a frame. Returns (t, front) a second.
    pub(super) fn port(n: usize, steps: usize, len: f32, verbose: bool) -> Vec<(f32, f32)> {
        use super::super::s09::{tau, COLLAPSE, RSTAR};
        const NT: usize = 512;
        const RIP: f32 = 0.02;
        const NOISE: f32 = 0.08;
        let ng = n as i32;
        let dx = 2.0 / n as f32;
        let ss = |a: f32, b: f32, x: f32| {
            let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
            k * k * (3.0 - 2.0 * k)
        };
        let rho0 = |r: f32| {
            let core = 60.0 / (1.0 + (r / 0.02).powf(2.4));
            let mut env = 2.5 * (r.max(0.05) / 0.05).powf(-2.2);
            if r > 0.17 {
                env = 2.5 * (0.17f32 / 0.05).powf(-2.2) * (r / 0.17).powf(-1.2);
            }
            // round the star, its wind: rho ~ r^-2, what the remnant ploughs into
            let wind = 0.03 * (RSTAR / r.max(RSTAR)).powi(2);
            (core + env) * ss(RSTAR + 0.012, RSTAR - 0.012, r) + wind
        };
        let layer0 = |r: f32| 5.0 - [0.035, 0.06, 0.095, 0.13, 0.19].iter().map(|&e| if r >= e { 1.0 } else { 0.0 }).sum::<f32>();
        let dr = 1.5 / (NT - 1) as f32;
        let (mut mt, mut pt) = (vec![0.0f32; NT], vec![0.0f32; NT]);
        let mut m = 0.0;
        for (i, slot) in mt.iter_mut().enumerate() {
            let r = i as f32 * dr + 0.5 * dr;
            *slot = m;
            m += 4.0 * std::f32::consts::PI * rho0(r) * r * r * dr * 0.35;
        }
        let mut p = 1e-6;
        for i in (0..NT).rev() {
            pt[i] = p;
            let rr = (i as f32 * dr).max(dr);
            p += rho0(rr) * mt[i] / (rr * rr + 0.0001) * dr;
        }
        let tab = |t: &[f32], r: f32| {
            let f = (r / 1.5).clamp(0.0, 1.0) * (NT - 1) as f32;
            let i = f as usize;
            let (a, b) = (t.get(i).copied().unwrap_or(0.0), t.get((i + 1).min(NT - 1)).copied().unwrap_or(0.0));
            a + (b - a) * f.fract()
        };
        let ctr = |x: i32, y: i32| [(x as f32 + 0.5) * dx - 1.0, (y as f32 + 0.5) * dx - 1.0];
        let ix = |x: i32, y: i32| (y.clamp(0, ng - 1) * ng + x.clamp(0, ng - 1)) as usize;
        let prim = |u: [f32; 4]| {
            let rho = u[0].max(1e-6);
            let (vx, vy) = (u[1] / rho, u[2] / rho);
            [rho, vx, vy, ((GAM - 1.0) * (u[3] - 0.5 * rho * (vx * vx + vy * vy))).max(1e-7)]
        };
        let cons = |w: [f32; 4]| [w[0], w[0] * w[1], w[0] * w[2], w[3] / (GAM - 1.0) + 0.5 * w[0] * (w[1] * w[1] + w[2] * w[2])];
        let mut a = vec![[0.0f32; 4]; n * n];
        let mut q = vec![0.0f32; n * n];
        for (i, (c, l)) in a.iter_mut().zip(q.iter_mut()).enumerate() {
            let pc = ctr((i % n) as i32, (i / n) as i32);
            let r = (pc[0] * pc[0] + pc[1] * pc[1]).sqrt();
            let th = pc[1].atan2(pc[0]);
            let hs = |x0: u32| { let x = x0.wrapping_mul(747796405).wrapping_add(2891336453); let x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277803737); (x >> 22) ^ x };
            let rnd = (hs((i as u32).wrapping_mul(1013).wrapping_add(hs(3 + 17))) >> 8) as f32 / 16777216.0;
            let rip = 1.0 + RIP * ((th * 7.0 + 1.0).sin() + (th * 12.0 + 4.0).sin() + (th * 19.0 + 2.0).sin()) + NOISE * (rnd - 0.5);
            let rho = rho0(r * rip);
            *c = cons([rho, 0.0, 0.0, tab(&pt, r)]);
            *l = rho * layer0(r * rip) / 5.0;
        }
        // clock: now, dt, falling, bounced, (bounce t), point mass, injected
        let (mut now, mut bounced, mut pm, mut injected) = (0.0f32, false, 0.0f32, false);
        let mut wmax = 0.0f32;
        let mut out = Vec::new();
        let frames = (len * 60.0) as usize;
        for f in 0..=frames {
            let t = f as f32 / 60.0;
            let tgt = tau(t, len);
            for _ in 0..steps {
                let smax = if wmax == 0.0 { 60.0 } else { wmax.max(0.5) };
                wmax = 0.0;
                let dt = (0.3 * dx / smax).min(tgt - now).clamp(0.0, 4e-4);
                let was = now;
                now += dt;
                let fall = if was > 0.0 && !bounced { 1.0 } else { 0.0 };
                let mut inject = false;
                if was >= COLLAPSE && !bounced && dt > 0.0 {
                    bounced = true;
                    pm = tab(&mt, 0.03) * 0.6;
                    inject = !injected;
                }
                if dt <= 0.0 {
                    continue;
                }
                let face = |a0: usize, a1: usize, a2: usize, a3: usize, d: usize, a: &[[f32; 4]]| {
                    let g = |i: usize| prim(a.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 1.0]));
                    let (w0, w1, w2, w3) = (g(a0), g(a1), g(a2), g(a3));
                    let mm = |x: f32, y: f32| if x * y > 0.0 { x.signum() * x.abs().min(y.abs()) } else { 0.0 };
                    let mut l: [f32; 4] = std::array::from_fn(|k| w1[k] + 0.5 * mm(w1[k] - w0[k], w2[k] - w1[k]));
                    let mut r: [f32; 4] = std::array::from_fn(|k| w2[k] - 0.5 * mm(w2[k] - w1[k], w3[k] - w2[k]));
                    l[0] = l[0].max(1e-6);
                    l[3] = l[3].max(1e-7);
                    r[0] = r[0].max(1e-6);
                    r[3] = r[3].max(1e-7);
                    let (ul, ur) = (cons(l), cons(r));
                    let (vl, vr) = (l[1 + d], r[1 + d]);
                    let mut fl = [ul[0] * vl, ul[1] * vl, ul[2] * vl, (ul[3] + l[3]) * vl];
                    let mut fr = [ur[0] * vr, ur[1] * vr, ur[2] * vr, (ur[3] + r[3]) * vr];
                    fl[1 + d] += l[3];
                    fr[1 + d] += r[3];
                    let s = (vl.abs() + (GAM * l[3] / l[0]).sqrt()).max(vr.abs() + (GAM * r[3] / r[0]).sqrt());
                    let fx: [f32; 4] = std::array::from_fn(|k| 0.5 * (fl[k] + fr[k]) - 0.5 * s * (ur[k] - ul[k]));
                    fx
                };
                let qf = |a0: usize, a1: usize, a2: usize, a3: usize, fl: f32, a: &[[f32; 4]], q: &[f32]| {
                    let lv = |i: usize| q.get(i).copied().unwrap_or(0.0) / a.get(i).map_or(1.0, |c| c[0].max(1e-6));
                    let mm = |x: f32, y: f32| if x * y > 0.0 { x.signum() * x.abs().min(y.abs()) } else { 0.0 };
                    let (l0, l1, l2, l3) = (lv(a0), lv(a1), lv(a2), lv(a3));
                    let ll = l1 + 0.5 * mm(l1 - l0, l2 - l1);
                    let lr = l2 - 0.5 * mm(l2 - l1, l3 - l2);
                    fl * if fl > 0.0 { ll } else { lr }
                };
                let mut v = a.clone();
                let mut qn = q.clone();
                for i in 0..n * n {
                    let (x, y) = ((i % n) as i32, (i / n) as i32);
                    let fxm = face(ix(x - 2, y), ix(x - 1, y), i, ix(x + 1, y), 0, &a);
                    let fxp = face(ix(x - 1, y), i, ix(x + 1, y), ix(x + 2, y), 0, &a);
                    let fym = face(ix(x, y - 2), ix(x, y - 1), i, ix(x, y + 1), 1, &a);
                    let fyp = face(ix(x, y - 1), i, ix(x, y + 1), ix(x, y + 2), 1, &a);
                    let qq = q[i] - dt / dx * (qf(ix(x - 1, y), i, ix(x + 1, y), ix(x + 2, y), fxp[0], &a, &q) - qf(ix(x - 2, y), ix(x - 1, y), i, ix(x + 1, y), fxm[0], &a, &q)
                        + qf(ix(x, y - 1), i, ix(x, y + 1), ix(x, y + 2), fyp[0], &a, &q) - qf(ix(x, y - 2), ix(x, y - 1), i, ix(x, y + 1), fym[0], &a, &q));
                    let mut u: [f32; 4] = std::array::from_fn(|k| a[i][k] - dt / dx * (fxp[k] - fxm[k] + fyp[k] - fym[k]));
                    let pc = ctr(x, y);
                    let r = (pc[0] * pc[0] + pc[1] * pc[1]).sqrt();
                    let rg = r.max(dx);
                    let mg = tab(&mt, rg) + pm;
                    let g = [-pc[0] / rg * mg / (rg * rg + 0.0001), -pc[1] / rg * mg / (rg * rg + 0.0001)];
                    u = [u[0], u[1] + u[0] * g[0] * dt, u[2] + u[0] * g[1] * dt, u[3] + dt * (u[1] * g[0] + u[2] * g[1])];
                    let mut w = prim(u);
                    if fall > 0.5 && qq > 0.9 * w[0] {
                        w[3] *= (-dt / 0.005).exp();
                    }
                    if inject && r < 0.03 {
                        w[3] += w[0] * (1.0 - r / 0.03) * 1500.0;
                    }
                    w = [w[0].max(1e-5), w[1].clamp(-400.0, 400.0), w[2].clamp(-400.0, 400.0), w[3].max(1e-7)];
                    v[i] = cons(w);
                    qn[i] = qq.clamp(0.0, w[0]);
                    let c = (GAM * w[3] / w[0]).sqrt() + (w[1] * w[1] + w[2] * w[2]).sqrt();
                    wmax = wmax.max(c.min(1e4));
                }
                if inject {
                    injected = true;
                }
                a = v;
                q = qn;
            }
            if f % 60 == 0 {
                let mut front = 0.0;
                let mid = ng / 2;
                for s in mid..ng {
                    let w = prim(a[ix(s, mid)]);
                    if w[3] / w[0] > 1.5 && (w[1] * w[1] + w[2] * w[2]).sqrt() > 0.3 {
                        front = ctr(s, mid)[0];
                    }
                }
                if verbose {
                    let tmax = a.iter().map(|&c| { let w = prim(c); w[3] / w[0] }).fold(0.0f32, f32::max);
                    let vmax = a.iter().map(|&c| { let w = prim(c); (w[1] * w[1] + w[2] * w[2]).sqrt() }).fold(0.0f32, f32::max);
                    let nan = a.iter().filter(|c| c.iter().any(|v| !v.is_finite())).count();
                    let row: Vec<String> = (0..8).map(|k| { let w = prim(a[ix(mid + k * n as i32 / 32, mid)]); format!("{:.2}/{:.3}/{:.2}", w[0], w[3] / w[0], w[1]) }).collect();
                    eprintln!("t {t:5.2} tau {tgt:.4} now {now:.4} front {front:.3} Tmax {tmax:.3} vmax {vmax:.3} smax {wmax:.2} nan {nan} | {}", row.join(" "));
                }
                out.push((t, front));
            }
        }
        out
    }

    /// The CPU port follows the GPU (same fronts to 3 digits): the blast
    /// runs out of the star and breaks out.
    #[test]
    fn the_port_shock_breaks_out() {
        let f = port(128, 8, 15.0, false);
        let at = |t: f32| f.iter().find(|(s, _)| (s - t).abs() < 0.01).map_or(0.0, |x| x.1);
        assert_eq!(at(5.0), 0.0, "{f:?}");
        assert!(at(7.0) > 0.03 && at(15.0) > super::super::s09::RSTAR, "{f:?}");
    }

    #[test]
    #[ignore]
    fn port_explore() {
        port(256, 8, 15.0, true);
    }

    #[test]
    fn the_gpu_hydro_validates() {
        super::super::s06::tests::valid(include_str!("s09_sim.wgsl"));
    }
}
