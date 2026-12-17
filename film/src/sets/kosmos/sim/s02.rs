//! Scene 02 (hintergrund): the cosmic microwave background, the sky round
//! the camera. It starts inside the hot plasma: the ionised fraction from
//! the Saha equation as the universe cools from z = 1700 to 900, the fog's
//! opacity following it; at recombination the fog clears and the first
//! light is seen. The sky is a real spherical-harmonic synthesis on the
//! GPU: Gaussian a_lm with an acoustic-peak C_l (Sachs-Wolfe plateau, the
//! peaks at l = 220, 540, 810, Silk damping) up to l = 700, summed with
//! the Legendre recursion row by row onto a 1024x512 map, three times,
//! through three beams (7 degrees as COBE saw it, 0.9 degrees, 0.1
//! degrees): the sky sharpens as the telescopes did.
//!
//! gstate: [0..16) camera, gain, z, x_e, beam blend; from 16 three maps of
//! MW x MH temperature contrasts (micro-kelvin).
//! metrics: loss x_e, accuracy 1 - x_e, step rows done, event the moment
//! of last scattering, extra [z, temperature K, beam (deg), rows].

use super::s00::{self, Pass, buffer, passes, run, ss};
use crate::sets::ki::compute::Compute;

pub const LMAX: u32 = 700;
pub const MW: u32 = 1024;
pub const MH: u32 = 512;
const ROWS: u32 = 16;

/// D_l = l(l+1) C_l / 2 pi in micro-K^2: the shape of the measured spectrum.
pub fn dl(l: f32) -> f32 {
    let g = |c: f32, w: f32, a: f32| a * (-((l - c) / w).powi(2)).exp();
    let damp = (-(l / 1400.0).powf(1.5)).exp();
    (1000.0 + g(220.0, 85.0, 4700.0) + g(540.0, 95.0, 1500.0) + g(810.0, 100.0, 1500.0)) * damp
}

/// The ionised fraction x_e at redshift z (hydrogen only, Saha).
pub fn saha(z: f32) -> f32 {
    let t = 2.725 * (1.0 + z) as f64; // K
    let kt = 8.617e-5 * t; // eV
    // n_b = eta n_gamma, n_gamma = 2 zeta(3)/pi^2 (kT/hbar c)^3
    let ng = 20.29 * t * t * t * 1e6; // photons per m^3 (411 /cm^3 today)
    let nb = 6.1e-10 * ng;
    // (m_e k T / 2 pi hbar^2)^1.5 in m^-3
    let s = 2.415e21 * t.powf(1.5) * (-13.6 / kt).exp() / nb;
    // x^2 / (1 - x) = s
    let x = (-s + (s * s + 4.0 * s).sqrt()) / 2.0;
    x.clamp(0.0, 1.0) as f32
}

/// The redshift at t of len: the plasma cools through recombination in
/// the first quarter.
pub fn redshift(t: f32, len: f32) -> f32 {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    1700.0 - 800.0 * ss(0.0, 0.3, s)
}

/// The blend of the three beams (0 COBE .. 2 the finest).
pub fn beam(t: f32, len: f32) -> f32 {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    ss(0.38, 0.55, s) + ss(0.62, 0.8, s)
}

const SYNTH: &str = r#"
@group(0) @binding(0) var<storage, read_write> fm: array<vec2<f32>>;
@group(0) @binding(1) var<storage, read_write> st: array<f32>;
@group(0) @binding(2) var<storage, read_write> cl: array<f32>;
@group(0) @binding(3) var<storage, read_write> job: array<u32>;
const LMAX: u32 = 700u;
const MW: u32 = 1024u;
const MH: u32 = 512u;
const NM: u32 = 701u;
// The sum over l of a_lm lambda_lm(cos theta) for one row and one m,
// through the three beams. a_lm: Gaussian, variance C_l (cl), from a hash.
@compute @workgroup_size(64)
fn legendre(@builtin(global_invocation_id) id: vec3<u32>) {
    let m = id.x;
    let row = job[0] + id.y;
    if (m > LMAX || row >= MH) { return; }
    let th = (f32(row) + 0.5) / f32(MH) * PI;
    let x = cos(th);
    let sx = sin(th);
    // lambda_mm in logs: (2m+1)/(4pi) prod (2k-1)/(2k) sin^2m
    var lg = 0.0;
    for (var k = 1u; k <= m; k++) { lg += log(f32(2u * k - 1u) / f32(2u * k)); }
    lg = 0.5 * (lg + log(f32(2u * m + 1u) / (4.0 * PI))) + f32(m) * log(max(sx, 1e-30));
    var s0 = vec2<f32>(0.0);
    var s1 = vec2<f32>(0.0);
    var s2 = vec2<f32>(0.0);
    let o = (id.y * NM + m) * 3u;
    if (lg < -80.0) { fm[o] = s0; fm[o + 1u] = s1; fm[o + 2u] = s2; return; }
    var pm2 = 0.0;
    var pm1 = exp(lg) * select(1.0, -1.0, (m & 1u) == 1u);
    for (var l = m; l <= LMAX; l++) {
        var p: f32;
        if (l == m) {
            p = pm1;
        } else if (l == m + 1u) {
            p = x * sqrt(f32(2u * m + 3u)) * pm1;
            pm2 = pm1;
            pm1 = p;
        } else {
            let fl = f32(l);
            let fm2 = f32(m * m);
            let a = sqrt((4.0 * fl * fl - 1.0) / (fl * fl - fm2));
            let b = sqrt(((fl - 1.0) * (fl - 1.0) - fm2) / (4.0 * (fl - 1.0) * (fl - 1.0) - 1.0));
            p = a * (x * pm1 - b * pm2);
            pm2 = pm1;
            pm1 = p;
        }
        // the recursion runs up from l = m; the sky starts at l = 2
        if (l < 2u) { continue; }
        let key = l * 1024u + m;
        var a = vec2<f32>(gau(key, 1u), gau(key, 2u)) * sqrt(cl[l] * 0.5);
        if (m == 0u) { a = vec2<f32>(gau(key, 1u) * sqrt(cl[l]), 0.0); }
        s0 += a * p * cl[1024u + l];
        s1 += a * p * cl[2048u + l];
        s2 += a * p * cl[3072u + l];
    }
    fm[o] = s0; fm[o + 1u] = s1; fm[o + 2u] = s2;
}
// T(theta, phi) = sum_m (2 - delta_m0) Re[F_m e^(i m phi)], three beams.
@compute @workgroup_size(256)
fn sum_row(@builtin(global_invocation_id) id: vec3<u32>) {
    let j = id.x;
    let row = job[0] + id.y;
    if (j >= MW || row >= MH) { return; }
    let ph = (f32(j) + 0.5) / f32(MW) * 2.0 * PI;
    let w = vec2<f32>(cos(ph), sin(ph));
    var e = vec2<f32>(1.0, 0.0);
    var t = vec3<f32>(0.0);
    for (var m = 0u; m <= LMAX; m++) {
        let o = (id.y * NM + m) * 3u;
        let k = select(2.0, 1.0, m == 0u);
        t += k * vec3<f32>(dot(fm[o], vec2<f32>(e.x, -e.y)), dot(fm[o + 1u], vec2<f32>(e.x, -e.y)), dot(fm[o + 2u], vec2<f32>(e.x, -e.y)));
        e = cmul(e, w);
        if ((m & 63u) == 63u) { e = vec2<f32>(cos(f32(m + 1u) * ph), sin(f32(m + 1u) * ph)); }
    }
    let at = 16u + row * MW + j;
    st[at] = t.x;
    st[at + MW * MH] = t.y;
    st[at + 2u * MW * MH] = t.z;
}
"#;

struct Res {
    state: wgpu::Buffer,
    job: wgpu::Buffer,
    passes: Vec<Pass>,
    metrics: wgpu::Buffer,
}

#[derive(Default)]
pub struct Hintergrund {
    r: Option<Res>,
    rows: u32,
}

/// C_l and the three beams b_l, as the GPU reads them (cl[l], then b_l
/// for 7, 0.9 and 0.1 degrees at 1024 + l, 2048 + l, 3072 + l).
pub fn spectrum() -> Vec<f32> {
    let mut v = vec![0.0f32; 4096];
    for l in 2..=LMAX as usize {
        let lf = l as f32;
        if let Some(slot) = v.get_mut(l) {
            *slot = dl(lf) * std::f32::consts::TAU / (lf * (lf + 1.0));
        }
        for (k, fwhm) in [7.0f32, 0.9, 0.1].iter().enumerate() {
            let sigma = fwhm.to_radians() / 2.3548;
            if let Some(slot) = v.get_mut(1024 * (k + 1) + l) {
                *slot = (-lf * (lf + 1.0) * sigma * sigma * 0.5).exp();
            }
        }
    }
    v
}

pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let a = 0.4 + 1.3 * s;
    let el = 0.25 * (s * 3.0).sin();
    let fov = 1.5 - 0.75 * ss(0.5, 1.0, s);
    [0.0, 0.0, 0.0, fov, a.cos() * el.cos(), el.sin(), a.sin() * el.cos(), 0.0]
}

impl Compute for Hintergrund {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let fm = buffer(gpu, "kosmos cmb fm", (ROWS * 701 * 3 * 2) as usize, &[]);
        let state = buffer(gpu, "kosmos cmb state", (16 + 3 * MW * MH) as usize, &[]);
        let cl = buffer(gpu, "kosmos cmb cl", 4096, &spectrum());
        let job = buffer(gpu, "kosmos cmb job", 4, &[]);
        let metrics = buffer(gpu, "kosmos cmb metrics", 8, &[]);
        let src = format!("{}{SYNTH}", s00::COMMON);
        let passes = passes(gpu, "kosmos cmb", &src, &["legendre", "sum_row"], &[&fm, &state, &cl, &job]);
        self.r = Some(Res { state, job, passes, metrics });
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.r else { return };
        // the map is the same every time: built once, a band of rows a frame
        if self.rows < MH {
            gpu.queue.write_buffer(&r.job, 0, bytemuck::cast_slice(&[self.rows]));
            run(enc, r.passes.first(), 701 / 64 + 1, ROWS);
            run(enc, r.passes.get(1), MW / 256, ROWS);
            self.rows += ROWS;
        }
        let z = redshift(t, len);
        let xe = saha(z);
        let cam = camera(t, len);
        let b = beam(t, len);
        let head = [cam[0], cam[1], cam[2], cam[3], cam[4], cam[5], cam[6], 0.0, 1.0, z, xe, b, self.rows as f32 / MH as f32];
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&head));
        let last = (-((xe - 0.5) * 6.0).powi(2)).exp();
        let fwhm = [7.0f32, 0.9, 0.1];
        let bi = b.floor().clamp(0.0, 1.0) as usize;
        let bf = (b - bi as f32).clamp(0.0, 1.0);
        let f0 = fwhm.get(bi).copied().unwrap_or(fwhm[0]);
        let f1 = fwhm.get(bi + 1).copied().unwrap_or(f0);
        let deg = f0 + (f1 - f0) * bf;
        let m = [xe, 1.0 - xe, self.rows as f32, last, z, 2.725 * (1.0 + z), deg, self.rows as f32];
        gpu.queue.write_buffer(&r.metrics, 0, bytemuck::cast_slice(&m));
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

/// The score's stand-in: the same recombination on the same clock.
pub struct Recombination {
    t: f32,
    len: f32,
}

impl super::Sim for Recombination {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        self.len = len;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let z = redshift(self.t, self.len);
        let xe = saha(z);
        super::Metrics { loss: xe, accuracy: 1.0 - xe, step: (self.t * 60.0).floor(), event: (-((xe - 0.5) * 6.0).powi(2)).exp(), extra: [z, 2.725 * (1.0 + z), beam(self.t, self.len), 0.0] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Recombination { t: 0.0, len: 20.0 })
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Hintergrund::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_plasma_recombines_and_the_spectrum_has_its_peaks() {
        // Saha: ionised at z = 1700, mostly neutral by z = 1100
        assert!(super::saha(1700.0) > 0.9, "{}", super::saha(1700.0));
        assert!(super::saha(1000.0) < 0.05, "{}", super::saha(1000.0));
        let mut s = super::new();
        s.step_to(0.0, 20.0);
        let a = s.metrics();
        s.step_to(19.0, 20.0);
        let b = s.metrics();
        assert!(a.loss > 0.9 && b.loss < 0.05 && b.loss.is_finite());
        let mut c = super::new();
        c.step_to(19.0, 20.0);
        assert_eq!(c.metrics(), b);
        assert!(super::dl(220.0) > super::dl(400.0) && super::dl(540.0) > super::dl(420.0));
    }
}
