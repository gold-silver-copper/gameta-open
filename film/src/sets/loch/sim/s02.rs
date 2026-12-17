//! Scene 02 (photonensphaere): light at the photon sphere, r = 3 M = 1.5 Rs.
//! Photons come in parallel from the left at impact parameters crowding the
//! critical b_c = 3 sqrt(3) M: below it they fall in, above it they are
//! bent away, and at it they orbit. Two hero photons start a hair either
//! side of b_c (1 part in 10^8): they ride the photon sphere together for
//! about three turns, then one escapes and the other falls.
//!
//! The paths obey x'' = -3/2 h^2 x / r^5 with h = |x x v| (M = 1), exactly
//! the photon orbit u'' = -u + 3 u^2 in its plane. The heroes are
//! integrated here in f64 (RK4, tiny steps); the 8192 fan photons on the
//! GPU (s02_photons.wgsl), which also splats everything into the picture.
//!
//! metrics: loss the escaping hero's distance from the photon sphere,
//! accuracy the fraction of the fan's photons fired so far that escape,
//! step the hero's whole turns round the hole, event a pulse on each turn,
//! extra [turns so far, the falling hero's r, b_c, turns in all before they part].

use crate::sets::ki::compute::{self, Compute};

const BC: f64 = super::s00::B_CRIT;
/// The heroes' impact parameters: 1e-8 either side of critical.
const EPS: f64 = 1e-8;
const DS: f64 = 0.05;
const X0: f64 = -36.0;

/// A photon's path from x = X0 moving +x at offset z = b in the plane y =
/// 0, as points every DS of path length: [x, y, z, s], and its turns
/// round the hole. RK4 in angle on u'' = -u + 3u^2 (f64, tiny steps), so
/// b is held to 1 part in 10^8 and better.
pub fn path(b: f64) -> (Vec<[f32; 4]>, f64) {
    let f = |u: f64, w: f64| (w, -u + 3.0 * u * u);
    let phi0 = b.atan2(X0);
    let mut u = 1.0 / (X0 * X0 + b * b).sqrt();
    let mut w = (1.0 / (b * b) - u * u * (1.0 - 2.0 * u)).max(0.0).sqrt();
    let h = 2e-4;
    let mut psi = 0.0f64;
    let pos = |u: f64, psi: f64| [(phi0 - psi).cos() / u, 0.0, (phi0 - psi).sin() / u];
    let mut out = Vec::new();
    let mut p = pos(u, psi);
    let mut s = 0.0f64;
    let mut next = 0.0;
    for _ in 0..2_000_000 {
        let (a1, b1) = f(u, w);
        let (a2, b2) = f(u + 0.5 * h * a1, w + 0.5 * h * b1);
        let (a3, b3) = f(u + 0.5 * h * a2, w + 0.5 * h * b2);
        let (a4, b4) = f(u + h * a3, w + h * b3);
        u += h / 6.0 * (a1 + 2.0 * a2 + 2.0 * a3 + a4);
        w += h / 6.0 * (b1 + 2.0 * b2 + 2.0 * b3 + b4);
        psi += h;
        let q = pos(u.max(1e-9), psi);
        s += ((q[0] - p[0]).powi(2) + (q[2] - p[2]).powi(2)).sqrt();
        p = q;
        if s >= next {
            out.push([p[0] as f32, 0.0, p[2] as f32, s as f32]);
            next += DS;
        }
        if u >= 0.5 || u < 1.0 / 40.0 && w < 0.0 || out.len() >= 6000 {
            out.push([p[0] as f32, 0.0, p[2] as f32, s as f32]);
            break;
        }
    }
    (out, psi / std::f64::consts::TAU)
}

/// The guides: the photon sphere and the two critical lines, [x, y, z, w].
fn guides() -> Vec<[f32; 4]> {
    let mut g = Vec::new();
    for i in 0..720 {
        let a = i as f32 / 720.0 * std::f32::consts::TAU;
        g.push([3.0 * a.cos(), 0.0, 3.0 * a.sin(), if i % 12 < 7 { 2.0 } else { 0.0 }]);
    }
    for side in [-1.0f32, 1.0] {
        for i in 0..500 {
            let x = X0 as f32 + i as f32 * 0.072;
            g.push([x, 0.0, side * BC as f32, if i % 10 < 6 { 1.0 } else { 0.0 }]);
        }
    }
    g
}

/// The camera: above the main plane, turning slowly, closing in.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let a = -0.5 + 0.9 * s;
    let el: f32 = 0.95 - 0.45 * s;
    let r = 34.0 - 8.0 * s;
    let at = [-4.0 * (1.0 - s), 0.0, 0.0];
    [r * el.cos() * a.sin() + at[0], r * el.sin(), r * el.cos() * a.cos(), 0.95, at[0], at[1], at[2], 0.0]
}

/// When the heroes leave, and how fast light is shown (M a second).
fn schedule(len: f32) -> (f32, f32) {
    (2.0, 150.0 / (0.78 * len - 2.0).max(4.0))
}

pub struct Photons {
    a: Vec<[f32; 4]>,
    b: Vec<[f32; 4]>,
    turns: f64,
    t: f32,
    len: f32,
}

impl Photons {
    fn fresh() -> Photons {
        let (a, ta) = path(BC * (1.0 + EPS));
        let (b, tb) = path(BC * (1.0 - EPS));
        Photons { a, b, turns: ta.min(tb), t: 0.0, len: 20.0 }
    }
    /// How far the escaping hero has got along its path, and where it is.
    fn hero(&self, list: &[[f32; 4]]) -> [f32; 4] {
        let (t0, speed) = schedule(self.len);
        let head = (self.t - t0) * speed;
        let i = ((head / DS as f32).max(0.0) as usize).min(list.len().saturating_sub(1));
        list.get(i).copied().unwrap_or_default()
    }
    /// Whole turns the escaping hero has made so far (angle swept round the hole).
    fn turns_now(&self) -> f32 {
        let (t0, speed) = schedule(self.len);
        let head = (self.t - t0) * speed;
        let mut ang = 0.0f32;
        let mut prev: Option<f32> = None;
        for p in self.a.iter().take_while(|p| p[3] <= head).step_by(4) {
            let now = p[2].atan2(p[0]);
            if let Some(q) = prev {
                let mut d = now - q;
                if d > std::f32::consts::PI {
                    d -= std::f32::consts::TAU;
                }
                if d < -std::f32::consts::PI {
                    d += std::f32::consts::TAU;
                }
                ang += d;
            }
            prev = Some(now);
        }
        ang.abs() / std::f32::consts::TAU
    }
}

impl super::Sim for Photons {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        self.len = len;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let a = self.hero(&self.a);
        let b = self.hero(&self.b);
        let ra = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        let rb = (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).sqrt();
        let turns = self.turns_now();
        // the fan's impact parameters: b = b_c + sign(v) 4.6 |v|^2.4, v uniform
        let fired = ((self.t - 1.0) / 3.4 + 1.0).clamp(0.0, 4.0).floor();
        let esc = if fired > 0.0 { 0.5 } else { 0.0 };
        super::Metrics {
            loss: (ra - 3.0).abs(),
            accuracy: esc,
            step: turns.floor(),
            event: 1.0 - turns.fract(),
            extra: [turns, rb, BC as f32, self.turns as f32],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Photons::fresh())
}

// ---------- the GPU ----------

const NPH: u32 = 8192;
const IMG: usize = 16;
const PW: usize = 960;
const PH: usize = 540;

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
    lines: u32,
}

#[derive(Default)]
pub struct Gpu {
    res: Option<Res>,
    sim: Option<Photons>,
}

impl Compute for Gpu {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let sim = Photons::fresh();
        let g = guides();
        let mut pts: Vec<[f32; 4]> = Vec::new();
        pts.extend_from_slice(&sim.a);
        pts.extend_from_slice(&sim.b);
        pts.extend_from_slice(&g);
        let hero = compute::storage(gpu, "loch photons heroes", pts.len() * 4);
        gpu.queue.write_buffer(&hero, 0, bytemuck::cast_slice(&pts));
        let state = compute::storage(gpu, "loch photons state", IMG + PW * PH * 3);
        let metrics = compute::storage(gpu, "loch photons metrics", 8);
        let src = include_str!("s02_photons.wgsl");
        let mut pipes = Vec::new();
        for e in ["clear", "fans", "lines"] {
            let p = compute::pipeline(gpu, "loch photons", src, e);
            let entries = [
                wgpu::BindGroupEntry { binding: 0, resource: state.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: hero.as_entire_binding() },
            ];
            let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("loch photons"), layout: &p.get_bind_group_layout(0), entries: &entries });
            pipes.push((p, bg));
        }
        let header = [sim.a.len() as f32, sim.b.len() as f32, g.len() as f32];
        gpu.queue.write_buffer(&state, 44, bytemuck::cast_slice(&header));
        self.res = Some(Res { state, metrics, pipes, lines: pts.len() as u32 });
        self.sim = Some(sim);
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let (Some(r), Some(sim)) = (&self.res, &mut self.sim) else { return };
        use super::Sim;
        sim.step_to(t, len);
        let (t0, speed) = schedule(len);
        let cam = camera(t, len);
        let mut head = [0.0f32; 11];
        head[..7].copy_from_slice(&cam[..7]);
        head[7] = t;
        head[8] = len;
        head[9] = speed;
        head[10] = 45.0;
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&head));
        gpu.queue.write_buffer(&r.state, 56, bytemuck::cast_slice(&[t0]));
        let m = sim.metrics();
        let mf = [m.loss, m.accuracy, m.step, m.event, m.extra[0], m.extra[1], m.extra[2], m.extra[3]];
        gpu.queue.write_buffer(&r.metrics, 0, bytemuck::cast_slice(&mf));
        let groups = [((PW * PH * 3) as u32).div_ceil(256), NPH / 64, r.lines.div_ceil(64)];
        for (i, n) in groups.iter().enumerate() {
            if let Some((p, g)) = r.pipes.get(i) {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("loch photons"), timestamp_writes: None });
                pass.set_pipeline(p);
                pass.set_bind_group(0, g, &[]);
                pass.dispatch_workgroups(*n, 1, 1);
            }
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
    Some(Box::new(Gpu::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_heroes_orbit_together_then_part() {
        let (a, ta) = super::path(super::BC * (1.0 + super::EPS));
        let (b, tb) = super::path(super::BC * (1.0 - super::EPS));
        let end = |p: &[[f32; 4]]| p.last().map_or(0.0, |q| (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt());
        assert!(end(&a) > 30.0, "the outer hero escapes: {}", end(&a));
        assert!(end(&b) < 2.1, "the inner hero falls: {}", end(&b));
        // about ln(1e8) / 2 pi ~ 3 turns on the sphere
        assert!(ta > 2.0 && tb > 2.0 && ta < 5.0, "{ta} {tb}");
        let mut s = super::new();
        s.step_to(12.0, 20.0);
        let m = s.metrics();
        assert!(m.extra.iter().all(|v| v.is_finite()) && m.loss.is_finite());
        let mut s2 = super::new();
        s2.step_to(3.0, 20.0);
        s2.step_to(12.0, 20.0);
        assert_eq!(s2.metrics(), m);
        assert!(m.extra[0] > 0.5);
    }
}
