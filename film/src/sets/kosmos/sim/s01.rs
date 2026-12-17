//! Scene 01 (inflation): quantum fluctuations frozen into a growing field.
//! A massless scalar field in de Sitter space (the inflaton's
//! fluctuations), each Fourier mode in the Bunch-Davies vacuum state with
//! its exact solution phi_k ~ k^-1 (1 + i x) e^(-i x), x = k / aH (the
//! scale-invariant amplitude for a 2D slice): inside the horizon (x >> 1)
//! the modes oscillate, the vacuum jitter; as space expands
//! exponentially x falls through 1 and each mode freezes, keeping the
//! random amplitude it had. Every frame the 512x512 Fourier field is
//! built for the current a and inverse-FFT'd on the GPU. The view zooms
//! with the expansion: a fixed physical patch, the Hubble length's size,
//! so the frozen pattern and the comoving grid stretch past while new
//! jitter keeps freezing in at the horizon. At the end inflation stops:
//! the field's energy reheats into hot plasma.
//!
//! gstate: [0..16) camera, gain, k_exit (grid units), e-folds, reheating;
//! from 16 the field, 512x512.
//! metrics: loss the variance still oscillating (sub-horizon), accuracy
//! the frozen fraction, step e-folds x 10, event reheating, extra
//! [e-folds, k_exit, frozen variance, oscillating variance].

use super::s00::{self, Pass, buffer, passes, run, ss};
use crate::sets::ki::compute::Compute;

pub const N: u32 = 512;
pub const K0: f32 = 5.0;
pub const EFOLDS: f32 = 2.6;

/// e-folds of expansion done at t of len (inflation ends at 0.86 of it).
pub fn efolds(t: f32, len: f32) -> f32 {
    let s = (t / len.max(1.0)).clamp(0.0, 0.86);
    EFOLDS * s / 0.86
}

pub fn reheat(t: f32, len: f32) -> f32 {
    ss(0.84, 0.95, (t / len.max(1.0)).clamp(0.0, 1.0))
}

/// The variance a mode of wavenumber k carries at x = k / aH (2D slice,
/// scale invariant, sub-horizon jitter windowed): |phi_k|^2.
pub fn mode_var(k: f32, x: f32) -> f32 {
    (1.0 + x * x) * (-x * x / 15.0).exp() / (k * k)
}

const FIELD: &str = r#"
@group(0) @binding(0) var<storage, read_write> cx: array<vec2<f32>>;
@group(0) @binding(1) var<storage, read_write> st: array<f32>;
const N: u32 = 512u;
// The Fourier field now: alpha_k phi_k(x), alpha_k a complex Gaussian
// (Hermitian-paired so the field is real), phi_k = (1 + i x) e^(-i x) / k.
@compute @workgroup_size(256)
fn build(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= N * N) { return; }
    let c = vec2<u32>(i % N, i / N);
    let s = vec2<f32>(c) - select(vec2<f32>(0.0), vec2<f32>(512.0), c >= vec2<u32>(256u));
    let k = length(s);
    if (k < 0.5 || k > 250.0) { cx[i] = vec2<f32>(0.0); return; }
    // the pair (k, -k) shares one draw: a key from the canonical half
    let neg = s.y < 0.0 || (s.y == 0.0 && s.x < 0.0);
    let q = select(s, -s, neg);
    let key = u32(q.x + 256.0) + 512u * u32(q.y + 256.0);
    var a = vec2<f32>(gau(key, 3u), gau(key, 4u)) * 0.7071;
    let x = k / st[9];
    let ph = cmul(vec2<f32>(1.0, x), vec2<f32>(cos(x), -sin(x))) * exp(-x * x / 30.0) / k;
    // conjugate on the other half (the field's own phase evolution
    // keeps the sum real: Re of the pair is taken below)
    if (neg) { a = vec2<f32>(a.x, -a.y); }
    cx[i] = cmul(a, select(ph, vec2<f32>(ph.x, -ph.y), neg));
}
@compute @workgroup_size(256)
fn keep(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < N * N) { st[16u + id.x] = cx[id.x].x * 12000.0; }
}
"#;

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    passes: Vec<Pass>,
}

#[derive(Default)]
pub struct Inflation {
    r: Option<Res>,
}

pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let a = 0.2 + 0.5 * s;
    let h = 2.6 - 0.5 * ss(0.0, 0.8, s);
    [h * 0.9 * a.sin(), h, h * 0.9 * a.cos(), 1.0, 0.0, -0.3, 0.0, 0.0]
}

/// The frozen and oscillating variances at k_exit (summed over the grid's
/// rings, the same modes as the GPU's).
pub fn variances(kexit: f32) -> (f32, f32) {
    let mut frozen = 0.0;
    let mut osc = 0.0;
    for k in 1..250 {
        let kf = k as f32;
        let v = mode_var(kf, kf / kexit) * std::f32::consts::TAU * kf;
        if kf < kexit { frozen += v } else { osc += v }
    }
    (frozen, osc)
}

impl Compute for Inflation {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let cx = buffer(gpu, "kosmos inflation field", (N * N * 2) as usize, &[]);
        let state = buffer(gpu, "kosmos inflation state", (16 + N * N) as usize, &[]);
        let metrics = buffer(gpu, "kosmos inflation metrics", 8, &[]);
        let src = format!(
            "{}{FIELD}{}{}",
            s00::COMMON,
            s00::fft("fx", "cx", N, "j + N * a", true),
            s00::fft("fy", "cx", N, "a + N * j", true)
        );
        let passes = passes(gpu, "kosmos inflation", &src, &["build", "fx", "fy", "keep"], &[&cx, &state]);
        self.r = Some(Res { state, metrics, passes });
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.r else { return };
        let e = efolds(t, len);
        let kexit = K0 * e.exp();
        let cam = camera(t, len);
        let rh = reheat(t, len);
        let head = [cam[0], cam[1], cam[2], cam[3], cam[4], cam[5], cam[6], 0.0, 1.0, kexit, e, rh];
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&head));
        run(enc, r.passes.first(), N * N / 256, 1);
        run(enc, r.passes.get(1), N, 1);
        run(enc, r.passes.get(2), N, 1);
        run(enc, r.passes.get(3), N * N / 256, 1);
        let (f, o) = variances(kexit);
        gpu.queue.write_buffer(&r.metrics, 0, bytemuck::cast_slice(&[o / (f + o), f / (f + o), (e * 10.0).floor(), rh, e, kexit, f, o]));
    }

    fn state(&self) -> &wgpu::Buffer {
        match &self.r {
            Some(r) => &r.state,
            None => s00::unopened(),
        }
    }

    fn metrics(&self) -> &wgpu::Buffer {
        match &self.r {
            Some(r) => &r.metrics,
            None => s00::unopened(),
        }
    }
}

/// The score's stand-in: the same mode spectrum on the same clock.
pub struct Modes {
    t: f32,
    len: f32,
}

impl super::Sim for Modes {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        self.len = len;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let e = efolds(self.t, self.len);
        let kexit = K0 * e.exp();
        let (f, o) = variances(kexit);
        super::Metrics { loss: o / (f + o), accuracy: f / (f + o), step: (e * 10.0).floor(), event: reheat(self.t, self.len), extra: [e, kexit, f, o] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Modes { t: 0.0, len: 20.0 })
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Inflation::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn modes_freeze_as_space_expands() {
        let mut s = super::new();
        s.step_to(1.0, 20.0);
        let a = s.metrics();
        s.step_to(18.0, 20.0);
        let b = s.metrics();
        assert!(b.accuracy > a.accuracy && b.extra[1] > a.extra[1] * 5.0, "{a:?} {b:?}");
        assert!(b.loss.is_finite() && b.accuracy.is_finite());
        let mut c = super::new();
        c.step_to(18.0, 20.0);
        assert_eq!(c.metrics(), b);
        // a frozen mode keeps its amplitude; a jittering one is the vacuum's
        assert!((super::mode_var(2.0, 0.0) - 0.25).abs() < 1e-6);
    }
}
