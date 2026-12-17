//! Scene 07 (zerreissung): a tidal disruption. A star of 49152 particles
//! (a self-gravitating Plummer sphere of 1 % of the hole's mass, on the
//! GPU in s07_tde.wgsl) falls in on a parabolic orbit with its pericentre (11 M Newtonian, about 8.5 M
//! with the Schwarzschild term) inside its tidal radius (about 15 M). Its
//! angular momentum (sqrt 22 M) is above the 4 M a parabolic orbit needs to
//! miss the hole; at 7 M (sqrt 14) the star itself plunged. Tides beat its
//! own gravity: it stretches into a stream, the bound half swings out and
//! back (its orbit precessing, so the returning stream crosses itself) and
//! the unbound half flies off. The star is gas, held up by pressure, not
//! by its particles' orbits: they start at rest in it (a star of N-body
//! orbits would carry its velocity dispersion, v_p sigma, into the debris's
//! energies, about as much as the tides give, and spread the stream into a
//! broad cloud), just outside the tidal radius, where tides take over
//! before it has time to fall in on itself. Debris back at pericentre a second time
//! shocks into a ring: it is dragged towards the circular orbit there, and
//! the orbital energy that drag takes away (and the binding energy of what
//! the ring then feeds into the hole) is the flare's luminosity.
//!
//! The shot's clock speeds up ([`clock`]): the disruption plays slowly, the
//! debris's first return (about 250 M after pericentre) and the flare
//! come in its second half.
//!
//! This CPU Sim is the score's stand-in: the star's centre on the same
//! orbit until pericentre, then the debris (energies spread evenly over
//! the tidal spread, each on its Kepler orbit from pericentre, at rest in
//! the ring once back) and the classic fallback law (dM/dt ~ t^-5/3 after
//! the most bound debris returns, a full period of its orbit after
//! pericentre). The centre itself is no measure after the disruption: it
//! is a test mass on a parabola and runs off.
//!
//! metrics: loss the star's distance, then the bound debris's mean distance, accuracy the bound fraction, step
//! the time in M, event the flare, extra [fallback rate, accreted fraction,
//! unbound fraction, 0].

use super::s06::{unreachable_state, Kit};
use crate::sets::ki::compute::Compute;
use seed::Rng;

/// Coordinate time (M) the shot covers.
pub const SPAN: f32 = 1300.0;
const RP: f32 = 11.0;
const D0: f32 = -0.75;
const MS: f32 = 0.01;
const B: f32 = 1.8;

/// Coordinate time (M) at `t` seconds of a shot `len` long: slow through
/// the disruption, faster while the debris comes back (as h07_time).
pub fn clock(t: f32, len: f32) -> f32 {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    SPAN * s * (0.06 + s * (0.3 + 0.64 * s))
}
const GN: usize = 49152;
const CELLS: usize = 192 * 24 * 192;
const CC: usize = 24 * 3 * 24;
const STATE: usize = 96 + 2 * CELLS + CC;
const ACC: usize = 2 * CELLS + CC + 64 + 8;

/// The star's centre on its parabola, D = tan(nu / 2): position, velocity.
fn start() -> ([f32; 3], [f32; 3]) {
    let nu = 2.0 * D0.atan();
    let r = RP * (1.0 + D0 * D0);
    let h = (2.0 * RP).sqrt();
    let (s, c) = (nu.sin(), nu.cos());
    let vr = s / h;
    let vt = h / r;
    ([r * c, 0.0, -r * s], [vr * c - vt * s, 0.0, -vr * s - vt * c])
}

fn hole(x: [f32; 3], v: [f32; 3]) -> [f32; 3] {
    let r2 = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).max(1.0);
    let r = r2.sqrt();
    let h = [x[1] * v[2] - x[2] * v[1], x[2] * v[0] - x[0] * v[2], x[0] * v[1] - x[1] * v[0]];
    let k = -(1.0 + 3.0 * (h[0] * h[0] + h[1] * h[1] + h[2] * h[2]) / r2) / (r2 * r);
    [x[0] * k, x[1] * k, x[2] * k]
}

/// The star's particles: a Plummer sphere (Aarseth's sampling) put on the
/// orbit. [x, y, z, alive, vx, vy, vz, past pericentre] each.
pub fn star() -> Vec<f32> {
    let mut rng = Rng::new(0x5444_4531);
    let (c, cv) = start();
    let mut out = Vec::with_capacity(GN * 8);
    let dir = |rng: &mut Rng| {
        let z = rng.range(-1.0, 1.0);
        let a = rng.range(0.0, std::f32::consts::TAU);
        let s = (1.0 - z * z).max(0.0).sqrt();
        [s * a.cos(), z, s * a.sin()]
    };
    while out.len() < GN * 8 {
        let x = rng.unit().max(1e-4);
        let r = B / (x.powf(-2.0 / 3.0) - 1.0).max(1e-6).sqrt();
        if r > 3.0 * B {
            continue;
        }
        let p = dir(&mut rng);
        out.extend_from_slice(&[c[0] + p[0] * r, c[1] + p[1] * r, c[2] + p[2] * r, 1.0]);
        out.extend_from_slice(&[cv[0], cv[1], cv[2], 0.0]);
    }
    out
}

pub struct Tde {
    x: [f32; 3],
    v: [f32; 3],
    tm: f32,
    peri: Option<f32>,
    t: f32,
}

impl Tde {
    fn fresh() -> Tde {
        let (x, v) = start();
        Tde { x, v, tm: 0.0, peri: None, t: 0.0 }
    }
    /// The fallback rate, normalised to 1 at its peak: nothing until the
    /// most bound debris (a = M / 2 de, de = M R / rp^2) is back, then t^-5/3.
    fn fallback(&self) -> f32 {
        let Some(tp) = self.peri else { return 0.0 };
        let de = 3.0 * B / (RP * RP);
        let a = 1.0 / (2.0 * de);
        let tmin = std::f32::consts::TAU * a.powf(1.5);
        let s = (self.tm - tp) / tmin;
        if s < 1.0 { (s.max(0.0)).powi(4) } else { s.powf(-5.0 / 3.0) }
    }
    /// The bound debris's mean distance: energies spread evenly over the
    /// tidal spread, each on its Kepler orbit out from pericentre and, once
    /// back, at rest in the ring there.
    fn debris(&self, tp: f32) -> f32 {
        const K: usize = 32;
        let de = 3.0 * B / (RP * RP);
        let sum: f32 = (0..K)
            .map(|k| {
                let a = 1.0 / (2.0 * de * (k as f32 + 0.5) / K as f32);
                let e = (1.0 - RP / a).max(0.0);
                let period = std::f32::consts::TAU * a.powf(1.5);
                let m = std::f32::consts::TAU * (self.tm - tp) / period;
                if m >= std::f32::consts::TAU {
                    return RP;
                }
                let mut ea = m;
                for _ in 0..24 {
                    ea -= (ea - e * ea.sin() - m) / (1.0 - e * ea.cos()).max(1e-3);
                }
                a * (1.0 - e * ea.cos())
            })
            .sum();
        sum / K as f32
    }
}

impl super::Sim for Tde {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Tde::fresh();
        }
        self.t = t;
        let target = clock(t, len);
        // fixed steps, so any way of stepping to t agrees
        let dt = 0.1;
        while self.tm + dt <= target {
            let r0 = self.x[0] * self.x[0] + self.x[1] * self.x[1] + self.x[2] * self.x[2];
            let a = hole(self.x, self.v);
            for k in 0..3 {
                if let (Some(v), Some(x), Some(a)) = (self.v.get_mut(k), self.x.get_mut(k), a.get(k)) {
                    *v += dt * a;
                    *x += dt * *v;
                }
            }
            let r1 = self.x[0] * self.x[0] + self.x[1] * self.x[1] + self.x[2] * self.x[2];
            if self.peri.is_none() && r1 > r0 {
                self.peri = Some(self.tm);
            }
            self.tm += dt;
        }
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let r = match self.peri {
            Some(tp) => self.debris(tp),
            None => (self.x[0] * self.x[0] + self.x[1] * self.x[1] + self.x[2] * self.x[2]).sqrt(),
        };
        let f = self.fallback();
        let bound = if self.peri.is_some() { 0.5 } else { 0.0 };
        super::Metrics { loss: r, accuracy: bound, step: self.tm, event: f.min(1.0), extra: [f, 0.0, bound, 0.0] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Tde::fresh())
}

#[derive(Default)]
struct Gpu07 {
    kit: Option<Kit>,
    last: f32,
    tm: f32,
    fresh: bool,
    star: Vec<f32>,
}

impl Compute for Gpu07 {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let src = include_str!("s07_tde.wgsl");
        self.kit = Some(Kit::open(gpu, "loch tde", src, &["hist", "prefix", "kick", "deposit", "resolve"], &[GN * 8, ACC, STATE, 8, 4]));
        self.star = star();
        self.fresh = true;
        Ok(())
    }
    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(k) = &self.kit else { return };
        if self.fresh || t < self.last {
            if let Some(b) = k.bufs.first() {
                gpu.queue.write_buffer(b, 0, bytemuck::cast_slice(&self.star));
            }
            let (c, v) = start();
            let mut head = [0.0f32; 16];
            for (h, x) in head.iter_mut().zip(c.iter().chain(v.iter())) {
                *h = *x;
            }
            gpu.queue.write_buffer(k.state(), 0, bytemuck::cast_slice(&head));
            self.tm = 0.0;
            self.last = 0.0;
            self.fresh = false;
        }
        let target = clock(t, len);
        let ahead = (target - self.tm).max(0.0);
        let n = ((ahead / 0.12).ceil() as u32).clamp(1, 48);
        let dt = (ahead / n as f32).min(0.12);
        self.tm += dt * n as f32;
        self.last = t;
        k.params(gpu, &[dt, dt * n as f32, 0.0, 0.0]);
        gpu.queue.write_buffer(k.metrics(), 8, bytemuck::cast_slice(&[self.tm]));
        let groups = (GN as u32).div_ceil(256);
        if dt > 0.0 {
            for _ in 0..n {
                k.run(enc, 0, groups);
                k.run(enc, 1, 1);
                k.run(enc, 2, groups);
            }
        }
        k.run(enc, 3, groups);
        k.run(enc, 4, ((2 * CELLS + CC) as u32).div_ceil(256));
    }
    fn state(&self) -> &wgpu::Buffer {
        self.kit.as_ref().map_or_else(|| unreachable_state(), Kit::state)
    }
    fn metrics(&self) -> &wgpu::Buffer {
        self.kit.as_ref().map_or_else(|| unreachable_state(), Kit::metrics)
    }
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Gpu07::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_star_passes_pericentre_and_the_debris_falls_back() {
        let mut a = super::new();
        let mut b = super::new();
        a.step_to(3.0, 20.0);
        let early = a.metrics();
        a.step_to(19.0, 20.0);
        b.step_to(19.0, 20.0);
        let late = a.metrics();
        assert_eq!(late, b.metrics());
        assert!(late.loss.is_finite() && late.event.is_finite());
        assert!(late.step > early.step);
        assert!(late.extra[0] > 0.0, "fallback has begun");
        // the debris stays round the hole (the star's centre, a test mass on
        // a parabola, would be far off by now)
        assert!(late.loss > 5.0 && late.loss < 80.0, "debris at {}", late.loss);
        let s = super::star();
        assert_eq!(s.len(), super::GN * 8);
        assert!(s.iter().all(|v| v.is_finite()));
    }
}

