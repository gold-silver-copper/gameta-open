//! Scene 06 (ergosphaere): test particles on Kerr geodesics (M = 1, spin
//! 0.95) in Boyer-Lindquist coordinates, each integrated (RK4 of the
//! Hamiltonian H = 1/2 g^{mu nu} p_mu p_nu) to the same coordinate time.
//! Four in five start counter-rotating; frame dragging turns every one of
//! them round before the horizon. On the GPU 65536 of them
//! (s06_kerr.wgsl) are binned into a density grid the renderer's curved rays
//! march; this CPU Sim runs 192 of them, the same physics, for the score.
//!
//! metrics: loss the counter-rotating fraction, accuracy the co-rotating
//! fraction, step the time in M, event a beat pulse, extra [mean radius,
//! frozen at the horizon, spin, the horizon's angular velocity].
//!
//! It also holds SCHWARZES LOCH's compute kit (`Kit`), which s07 uses.

use crate::sets::ki::compute::{self, Compute};
use seed::Rng;

pub const A: f64 = 0.95;
const N: usize = 192;
/// Coordinate time (units of M) the shot covers.
pub const SPAN: f32 = 130.0;

/// Boyer-Lindquist inverse metric at (r, th): g^tt, g^tphi, g^phiphi, g^rr, g^thth.
fn met(r: f64, th: f64) -> [f64; 5] {
    let s = th.sin().abs().max(1e-3);
    let c = th.cos();
    let a2 = A * A;
    let sig = r * r + a2 * c * c;
    let del = (r * r - 2.0 * r + a2).max(1e-5);
    let big = (r * r + a2).powi(2) - a2 * del * s * s;
    let sd = sig * del;
    [-big / sd, -2.0 * A * r / sd, (del - a2 * s * s) / (sd * s * s), del / sig, 1.0 / sig]
}

fn ham(r: f64, th: f64, pr: f64, ph: f64, e: f64, l: f64) -> f64 {
    let m = met(r, th);
    0.5 * (m[0] * e * e - 2.0 * m[1] * e * l + m[2] * l * l + m[3] * pr * pr + m[4] * ph * ph)
}

/// d/dtau of [r, th, phi, t, p_r, p_th].
fn deriv(s: [f64; 6], e: f64, l: f64) -> [f64; 6] {
    let [r, th, _, _, pr, ph] = s;
    let m = met(r, th);
    let er = 1e-5 * r;
    let eh = 1e-5;
    let dhr = (ham(r + er, th, pr, ph, e, l) - ham(r - er, th, pr, ph, e, l)) / (2.0 * er);
    let dhh = (ham(r, th + eh, pr, ph, e, l) - ham(r, th - eh, pr, ph, e, l)) / (2.0 * eh);
    [m[3] * pr, m[4] * ph, -m[1] * e + m[2] * l, -m[0] * e + m[1] * l, -dhr, -dhh]
}

pub fn horizon() -> f64 {
    1.0 + (1.0 - A * A).sqrt()
}

#[derive(Clone)]
struct Particle {
    s: [f64; 6],
    e: f64,
    l: f64,
    frozen: bool,
    dphidt: f64,
}

pub struct Ergo {
    ps: Vec<Particle>,
    tm: f64,
    t: f32,
    len: f32,
}

impl Ergo {
    fn fresh() -> Ergo {
        let mut rng = Rng::new(0x4b45_5252);
        let ps = (0..N)
            .map(|_| {
                let r = 6.2 + 20.0 * f64::from(rng.unit()).powf(0.7);
                let th = std::f64::consts::FRAC_PI_2 + (f64::from(rng.unit()) - 0.5) * 0.8;
                let phi = f64::from(rng.unit()) * std::f64::consts::TAU;
                let sg = if rng.unit() < 0.22 { 1.0 } else { -1.0 };
                let l = sg * r.sqrt() * (0.25 + 0.55 * f64::from(rng.unit())) * th.sin();
                let pth = (f64::from(rng.unit()) - 0.5) * 0.9 * (r / 8.0).sqrt();
                let m = met(r, th);
                let c = m[2] * l * l + m[4] * pth * pth + 1.0;
                let e = (m[1] * l - (m[1] * m[1] * l * l - m[0] * c).max(0.0).sqrt()) / m[0];
                Particle { s: [r, th, phi, 0.0, 0.0, pth], e, l, frozen: false, dphidt: -m[1] * e + m[2] * l }
            })
            .collect();
        Ergo { ps, tm: 0.0, t: 0.0, len: 20.0 }
    }

    fn advance(&mut self, target: f64) {
        let rh = horizon();
        for p in &mut self.ps {
            if p.frozen {
                p.s[3] = target;
                continue;
            }
            for _ in 0..4000 {
                let left = target - p.s[3];
                if left <= 1e-6 {
                    break;
                }
                let d0 = deriv(p.s, p.e, p.l);
                let r = p.s[0];
                let h = (0.012 * r.powf(1.5) * ((r - rh) / r * 4.0).clamp(0.02, 1.0)).min(left / d0[3].max(1.0));
                let add = |s: [f64; 6], d: [f64; 6], k: f64| -> [f64; 6] {
                    let mut o = s;
                    for (o, d) in o.iter_mut().zip(d) {
                        *o += d * k;
                    }
                    o
                };
                let d1 = deriv(add(p.s, d0, h * 0.5), p.e, p.l);
                let d2 = deriv(add(p.s, d1, h * 0.5), p.e, p.l);
                let d3 = deriv(add(p.s, d2, h), p.e, p.l);
                for (((o, a), (b, c)), d) in p.s.iter_mut().zip(d0).zip(d1.iter().zip(d2)).zip(d3) {
                    *o += (a + 2.0 * b + 2.0 * c + d) * h / 6.0;
                }
                p.dphidt = d3[2] / d3[3].max(1e-3);
                if p.s[0] < rh + 0.03 || d3[3] > 400.0 || !p.s[0].is_finite() {
                    p.frozen = true;
                    p.dphidt = A / (2.0 * rh);
                    if !p.s.iter().all(|v| v.is_finite()) {
                        p.s = [rh + 0.02, std::f64::consts::FRAC_PI_2, 0.0, target, 0.0, 0.0];
                    }
                    break;
                }
            }
        }
        self.tm = target;
    }
}

impl super::Sim for Ergo {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Ergo::fresh();
        }
        self.t = t;
        self.len = len.max(1.0);
        // in fixed quanta of time, so any way of stepping to t agrees
        let target = (f64::from(t * SPAN / self.len) / 0.5).floor() * 0.5;
        while self.tm + 0.25 < target {
            let next = self.tm + 0.5;
            self.advance(next);
        }
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let n = self.ps.len().max(1) as f32;
        let pro = self.ps.iter().filter(|p| p.dphidt > 0.0).count() as f32 / n;
        let frz = self.ps.iter().filter(|p| p.frozen).count() as f32 / n;
        let mr = self.ps.iter().map(|p| p.s[0] as f32).sum::<f32>() / n;
        let beat = self.t * 2.0;
        super::Metrics {
            loss: 1.0 - pro,
            accuracy: pro,
            step: self.tm as f32,
            event: 1.0 - beat.fract(),
            extra: [mr, frz, A as f32, (A / (2.0 * horizon())) as f32],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Ergo::fresh())
}

// ---------- the compute kit ----------

/// A scene's GPU buffers (binding order; [2] the state the shader reads,
/// [3] the metrics, [4] the parameters the CPU writes) and its passes, one
/// a WGSL entry point, all bound to every buffer.
pub struct Kit {
    pub bufs: Vec<wgpu::Buffer>,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

impl Kit {
    pub fn open(gpu: &gpu::Gpu, label: &str, src: &str, entries: &[&str], floats: &[usize]) -> Kit {
        let bufs: Vec<wgpu::Buffer> = floats.iter().map(|n| compute::storage(gpu, label, *n)).collect();
        let pipes = entries
            .iter()
            .map(|e| {
                let p = compute::pipeline(gpu, label, src, e);
                let entries: Vec<wgpu::BindGroupEntry> =
                    bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
                let g = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(label), layout: &p.get_bind_group_layout(0), entries: &entries });
                (p, g)
            })
            .collect();
        Kit { bufs, pipes }
    }

    /// Records pass `i` over `n` workgroups.
    pub fn run(&self, enc: &mut wgpu::CommandEncoder, i: usize, n: u32) {
        if let Some((p, g)) = self.pipes.get(i) {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("loch"), timestamp_writes: None });
            pass.set_pipeline(p);
            pass.set_bind_group(0, g, &[]);
            pass.dispatch_workgroups(n, 1, 1);
        }
    }

    pub fn state(&self) -> &wgpu::Buffer {
        self.bufs.get(2).unwrap_or_else(|| unreachable_state())
    }
    pub fn metrics(&self) -> &wgpu::Buffer {
        self.bufs.get(3).unwrap_or_else(|| unreachable_state())
    }
    pub fn params(&self, gpu: &gpu::Gpu, p: &[f32]) {
        if let Some(b) = self.bufs.get(4) {
            gpu.queue.write_buffer(b, 0, bytemuck::cast_slice(p));
        }
    }
}

/// state() and metrics() are only asked for after open() made them.
pub fn unreachable_state() -> ! {
    std::process::abort()
}

const GN: u32 = 65536;
const CELLS: usize = 128 * 48 * 128;

#[derive(Default)]
struct Gpu06 {
    kit: Option<Kit>,
    last: f32,
    fresh: bool,
}

impl Compute for Gpu06 {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let src = include_str!("s06_kerr.wgsl");
        self.kit = Some(Kit::open(gpu, "loch ergo", src, &["init", "adv", "resolve"], &[GN as usize * 12, 2 * CELLS + 16, 16 + 2 * CELLS, 8, 4]));
        self.fresh = true;
        Ok(())
    }
    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(k) = &self.kit else { return };
        if self.fresh || t < self.last {
            k.run(enc, 0, GN / 256);
            self.fresh = false;
        }
        self.last = t;
        let tm = t * SPAN / len.max(1.0);
        k.params(gpu, &[tm, 0.0, 0.0, 0.0]);
        let beat = t * 2.0;
        gpu.queue.write_buffer(k.metrics(), 8, bytemuck::cast_slice(&[tm, 1.0 - beat.fract()]));
        k.run(enc, 1, GN / 256);
        k.run(enc, 2, (2 * CELLS as u32).div_ceil(256));
    }
    fn state(&self) -> &wgpu::Buffer {
        self.kit.as_ref().map_or_else(|| unreachable_state(), Kit::state)
    }
    fn metrics(&self) -> &wgpu::Buffer {
        self.kit.as_ref().map_or_else(|| unreachable_state(), Kit::metrics)
    }
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Gpu06::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn frame_dragging_turns_the_counter_rotating_round() {
        let mut a = super::new();
        let mut b = super::new();
        a.step_to(2.0, 20.0);
        let early = a.metrics();
        a.step_to(18.0, 20.0);
        b.step_to(18.0, 20.0);
        let late = a.metrics();
        assert_eq!(late, b.metrics(), "deterministic");
        assert!(late.extra.iter().all(|v| v.is_finite()) && late.loss.is_finite());
        assert!(late.step > early.step, "time advances");
        assert!(late.accuracy > early.accuracy + 0.3, "dragged round: {} -> {}", early.accuracy, late.accuracy);
    }
}
