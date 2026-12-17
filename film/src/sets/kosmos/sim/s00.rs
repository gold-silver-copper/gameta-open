//! Scene 00 (titel): one point of light, seen through a segmented mirror.
//! The picture is the real optics: the point spread function of an
//! 18-segment hexagonal telescope (JWST's layout, six spider spikes and
//! all), the squared magnitude of the 2D Fourier transform of the pupil,
//! computed every frame on the GPU (a 512x512 FFT, three wavelengths).
//! The segments start misaligned (tilts throw 18 separate images of the
//! one star, pistons scramble their phases); the shot aligns them, the 18
//! spots walk together and, when the phases lock, interfere into one
//! sharp star: the one point everything that follows comes from.
//!
//! Also the kit every KOSMOS GPU scene shares: explicit bind layouts,
//! passes, a line FFT of any power-of-two length, the camera header and
//! the accumulation picture particles are splatted into.
//!
//! gstate: [0..16) camera (eye, fov, at, -) and the alignment; from IMG the
//! PSF picture, 3 floats a pixel (r, g, b), PW x PW.
//! metrics: loss the wavefront error (rad rms), accuracy the Strehl ratio,
//! step frames computed, event a pulse when the phases lock, extra
//! [tilt spread, piston spread, peak, phase].

use crate::sets::ki::compute::Compute;
use wgpu::util::DeviceExt;

// ---------------- the kit ----------------

/// The floats of camera and scene numbers at the front of every gstate.
pub const HEAD: u32 = 16;
/// The accumulation picture particles are splatted into (u32 fixed point,
/// three a pixel), after HEAD in gstate.
pub const AW: u32 = 960;
pub const AH: u32 = 540;

pub struct Pass {
    pipe: wgpu::ComputePipeline,
    bind: wgpu::BindGroup,
}

/// Makes one pass per entry of `src`, all bound to `bufs` (binding i is
/// bufs[i], storage read-write).
pub fn passes(gpu: &gpu::Gpu, label: &str, src: &str, entries: &[&str], bufs: &[&wgpu::Buffer]) -> Vec<Pass> {
    let le: Vec<wgpu::BindGroupLayoutEntry> = (0..bufs.len() as u32)
        .map(|i| wgpu::BindGroupLayoutEntry {
            binding: i,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        })
        .collect();
    let bgl = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &le });
    let pl = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
    let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(src.into()) });
    let ge: Vec<wgpu::BindGroupEntry> = bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
    entries
        .iter()
        .map(|e| {
            let pipe = gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                module: &module,
                entry_point: Some(e),
                compilation_options: Default::default(),
                cache: None,
            });
            let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(label), layout: &bgl, entries: &ge });
            Pass { pipe, bind }
        })
        .collect()
}

/// Records `p` over x by y workgroups.
pub fn run(enc: &mut wgpu::CommandEncoder, p: Option<&Pass>, x: u32, y: u32) {
    if let Some(p) = p {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: None });
        pass.set_pipeline(&p.pipe);
        pass.set_bind_group(0, &p.bind, &[]);
        pass.dispatch_workgroups(x.max(1), y.max(1), 1);
    }
}

/// A buffer of `floats` floats starting as `init` (zero past it).
pub fn buffer(gpu: &gpu::Gpu, label: &str, floats: usize, init: &[f32]) -> wgpu::Buffer {
    let mut v = vec![0.0f32; floats.max(4)];
    for (a, b) in v.iter_mut().zip(init) {
        *a = *b;
    }
    gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(&v),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
    })
}

/// WGSL every compute shader here starts with: hashes, Gaussians, smoothstep.
pub const COMMON: &str = r#"
const PI: f32 = 3.14159265;
fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return (f32(pcg(pcg(a) ^ (b * 0x9e3779b9u)) >> 8u) + 0.5) / 16777216.0; }
fn gau(a: u32, b: u32) -> f32 {
    return sqrt(-2.0 * log(rnd(a, b))) * cos(6.2831853 * rnd(a, b + 7919u));
}
fn cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x); }
"#;

/// WGSL for splatting into the accumulation picture: `st` (gstate, as
/// atomics) must be declared by the including shader; the camera is its
/// header (eye 0..3, fov 3, at 4..7).
pub const SPLAT: &str = r#"
const AW: u32 = 960u;
const AH: u32 = 540u;
const HEAD: u32 = 16u;
fn sf(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&st[i])); }
struct Cam { eye: vec3<f32>, fw: vec3<f32>, rt: vec3<f32>, up: vec3<f32>, f: f32 };
fn cam() -> Cam {
    let eye = vec3<f32>(sf(0u), sf(1u), sf(2u));
    let at = vec3<f32>(sf(4u), sf(5u), sf(6u));
    let fw = normalize(at - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    return Cam(eye, fw, rt, cross(rt, fw), 0.5 / tan(sf(3u) * 0.5));
}
fn put(x: i32, y: i32, c: vec3<f32>) {
    if (x < 0 || y < 0 || x >= i32(AW) || y >= i32(AH)) { return; }
    let at = HEAD + (u32(y) * AW + u32(x)) * 3u;
    let q = vec3<u32>(clamp(c * 4096.0, vec3<f32>(0.0), vec3<f32>(1e7)));
    if (q.x + q.y + q.z == 0u) { return; }
    atomicAdd(&st[at], q.x);
    atomicAdd(&st[at + 1u], q.y);
    atomicAdd(&st[at + 2u], q.z);
}
// A point of light `col` at world p (relative to nothing: p - eye taken
// here), drawn as a bilinear point or, near, a small Gaussian disc of world
// radius `size`. Returns the depth (0 when behind).
fn splat(p: vec3<f32>, col: vec3<f32>, size: f32, c: Cam) -> f32 {
    let d = p - c.eye;
    let z = dot(d, c.fw);
    if (z < 0.05) { return 0.0; }
    let uv = vec2<f32>(dot(d, c.rt), dot(d, c.up)) * c.f / z;
    let px = vec2<f32>(uv.x * f32(AH) + 0.5 * f32(AW), -uv.y * f32(AH) + 0.5 * f32(AH));
    if (px.x < -6.0 || px.y < -6.0 || px.x > f32(AW) + 6.0 || px.y > f32(AH) + 6.0) { return 0.0; }
    let rad = size * f32(AH) * c.f / z;
    if (rad < 0.9) {
        let fl = floor(px - 0.5);
        let fr = px - 0.5 - fl;
        let x = i32(fl.x);
        let y = i32(fl.y);
        put(x, y, col * (1.0 - fr.x) * (1.0 - fr.y));
        put(x + 1, y, col * fr.x * (1.0 - fr.y));
        put(x, y + 1, col * (1.0 - fr.x) * fr.y);
        put(x + 1, y + 1, col * fr.x * fr.y);
    } else {
        let r = min(rad, 3.0);
        let ri = i32(ceil(r));
        let cx = i32(floor(px.x));
        let cy = i32(floor(px.y));
        let k = col / (1.5708 * r * r + 0.5);
        for (var dy = -ri; dy <= ri; dy++) {
            for (var dx = -ri; dx <= ri; dx++) {
                let o = vec2<f32>(f32(cx + dx) + 0.5, f32(cy + dy) + 0.5) - px;
                put(cx + dx, cy + dy, k * exp(-dot(o, o) / (r * r * 0.5)));
            }
        }
    }
    return z;
}
@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i < AW * AH * 3u) { atomicStore(&st[HEAD + i], 0u); }
}
"#;

/// Workgroups to clear the accumulation picture.
pub const CLEAR_GROUPS: u32 = AW * AH * 3 / 256 + 1;

/// WGSL of an in-place FFT of length `n` (a power of two, at most 512)
/// over lines of the complex buffer `buf` (binding `binding`). Workgroup
/// (a, b) does one line; element j is at `addr` (an expression in j, a, b
/// and the constant N). Entry point `name`; `inverse` flips the sign and
/// divides by n.
pub fn fft(name: &str, buf: &str, n: u32, addr: &str, inverse: bool) -> String {
    let half = n / 2;
    let log = n.trailing_zeros();
    let sign = if inverse { "1.0" } else { "-1.0" };
    let scale = if inverse { format!("{:.10}", 1.0 / n as f64) } else { "1.0".into() };
    format!(
        r#"
var<workgroup> sh_{name}: array<vec2<f32>, {n}>;
@compute @workgroup_size({half})
fn {name}(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) t: u32) {{
    let N = {n}u;
    let a = w.x;
    let b = w.y;
    for (var q = t; q < N; q += {half}u) {{
        let j = q;
        sh_{name}[reverseBits(q) >> {shift}u] = {buf}[{addr}];
    }}
    workgroupBarrier();
    var m = 1u;
    for (var s = 0u; s < {log}u; s++) {{
        let j = t % m;
        let k = (t / m) * 2u * m + j;
        let ang = {sign} * 3.14159265 * f32(j) / f32(m);
        let wv = vec2<f32>(cos(ang), sin(ang));
        let x = sh_{name}[k];
        let y = sh_{name}[k + m];
        let yw = vec2<f32>(y.x * wv.x - y.y * wv.y, y.x * wv.y + y.y * wv.x);
        sh_{name}[k] = x + yw;
        sh_{name}[k + m] = x - yw;
        m = m * 2u;
        workgroupBarrier();
    }}
    for (var q = t; q < N; q += {half}u) {{
        let j = q;
        {buf}[{addr}] = sh_{name}[q] * {scale};
    }}
}}
"#,
        shift = 32 - log,
    )
}

/// state() and metrics() are only asked for after open() made them.
pub fn unopened() -> ! {
    std::process::abort()
}

pub fn ss(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

// ---------------- the telescope ----------------

/// The pupil and PSF grid.
pub const PW: u32 = 512;

/// The alignment at shot time t of len: tilt spread (in PSF pixels at the
/// middle wavelength), piston spread (radians), and how phased (0..1).
pub fn align(t: f32, len: f32) -> [f32; 3] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    // the 18 spots walk in (tilts out), then the pistons phase up
    let tilt = 150.0 * (1.0 - ss(0.1, 0.48, s)).powi(2);
    let piston = 3.0 * (1.0 - ss(0.5, 0.68, s));
    [tilt, piston, ss(0.5, 0.68, s)]
}

/// The 18 segments' hexagonal-lattice centres (in units of the segment
/// flat-to-flat pitch): two rings round the empty middle.
pub fn segments() -> Vec<[f32; 2]> {
    let mut v = Vec::new();
    for q in -2i32..=2 {
        for r in -2i32..=2 {
            let ring = q.abs().max(r.abs()).max((q + r).abs());
            if ring == 1 || ring == 2 {
                v.push([0.866 * q as f32, 0.5 * q as f32 + r as f32]);
            }
        }
    }
    v
}

const OPTICS: &str = r#"
@group(0) @binding(0) var<storage, read_write> pupil: array<vec2<f32>>;
@group(0) @binding(1) var<storage, read_write> st: array<f32>;
@group(0) @binding(2) var<storage, read_write> seg: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> mt: array<f32>;
const PW: u32 = 512u;
const IMG: u32 = 16u;

// The pupil at wavelength band `c` (0 red, 1 green, 2 blue): the mirror is
// sampled finer for longer waves (the PSF scales with lambda), each point
// carries the phase of its segment's piston and tilt.
fn pupil_at(i: u32, c: u32) -> vec2<f32> {
    let x = f32(i % PW) - f32(PW / 2u);
    let y = f32(i / PW) - f32(PW / 2u);
    let lam = array<f32, 3>(1.25, 1.0, 0.8)[c];
    // the aperture is 6.5 "pitch" units across; PW/D sets the PSF sampling
    let scale = 30.0 / lam;
    let p = vec2<f32>(x, y) / scale;
    // the spider: three struts, one vertical and two at +-30 degrees from the secondary
    let sp = 0.035;
    if (abs(p.x) < sp && p.y > 0.0) { return vec2<f32>(0.0); }
    let s1 = abs(dot(p, vec2<f32>(0.866, 0.5)));
    let s2 = abs(dot(p, vec2<f32>(-0.866, 0.5)));
    if ((s1 < sp && dot(p, vec2<f32>(-0.5, 0.866)) < 0.0) || (s2 < sp && dot(p, vec2<f32>(0.5, 0.866)) < 0.0)) {
        return vec2<f32>(0.0);
    }
    // which segment: nearest centre, inside its hexagon (flat-to-flat 0.97)
    var best = 99u;
    var bd = 1e9;
    for (var k = 0u; k < 18u; k++) {
        let o = p - seg[k].xy;
        let d = dot(o, o);
        if (d < bd) { bd = d; best = k; }
    }
    let o = abs(p - seg[best].xy);
    let hex = max(o.y, dot(o, vec2<f32>(0.866, 0.5)));
    if (hex > 0.485) { return vec2<f32>(0.0); }
    // phase: the piston (a length, so a phase that falls with lambda) and
    // the tilt (an angle: the same shift of the image at every lambda)
    let ph = seg[best].z / lam + dot(vec2<f32>(x, y), st_tilt(best));
    return vec2<f32>(cos(ph), sin(ph));
}
fn st_tilt(k: u32) -> vec2<f32> {
    // the tilt of segment k as a phase ramp in grid pixels: a shift of the
    // segment's image by (tx, ty) PSF pixels is a ramp of 2 pi t / PW
    let a = f32(k) * 2.39996 + 0.7;
    let r = st[8u] * (0.55 + 0.45 * fract(f32(k) * 0.618));
    return vec2<f32>(cos(a), sin(a)) * r * 6.2831853 / f32(PW);
}
@compute @workgroup_size(256)
fn fill_r(@builtin(global_invocation_id) id: vec3<u32>) { if (id.x < PW * PW) { pupil[id.x] = pupil_at(id.x, 0u); } }
@compute @workgroup_size(256)
fn fill_g(@builtin(global_invocation_id) id: vec3<u32>) { if (id.x < PW * PW) { pupil[id.x] = pupil_at(id.x, 1u); } }
@compute @workgroup_size(256)
fn fill_b(@builtin(global_invocation_id) id: vec3<u32>) { if (id.x < PW * PW) { pupil[id.x] = pupil_at(id.x, 2u); } }
fn keep(id: u32, c: u32) {
    if (id >= PW * PW) { return; }
    // fftshift: the PSF's centre to the picture's centre
    let x = (id % PW + PW / 2u) % PW;
    let y = (id / PW + PW / 2u) % PW;
    let v = pupil[id];
    st[IMG + (y * PW + x) * 3u + c] = dot(v, v);
}
@compute @workgroup_size(256)
fn keep_r(@builtin(global_invocation_id) id: vec3<u32>) { keep(id.x, 0u); }
@compute @workgroup_size(256)
fn keep_g(@builtin(global_invocation_id) id: vec3<u32>) { keep(id.x, 1u); }
@compute @workgroup_size(256)
fn keep_b(@builtin(global_invocation_id) id: vec3<u32>) { keep(id.x, 2u); }
// The peak against the perfect mirror's peak: the Strehl ratio.
@compute @workgroup_size(1)
fn measure() {
    let c = IMG + ((PW / 2u) * PW + PW / 2u) * 3u + 1u;
    let peak = st[c];
    mt[6] = peak;
    if (st[12] <= 0.0 && st[10] > 0.99) { st[12] = peak; }
    mt[1] = select(0.0, min(peak / max(st[12], 1.0), 1.0), st[12] > 0.0);
}
"#;

struct Tel {
    pupil: wgpu::Buffer,
    state: wgpu::Buffer,
    seg: wgpu::Buffer,
    metrics: wgpu::Buffer,
    passes: Vec<Pass>,
    /// The perfect mirror's peak, measured once at open.
    perfect: bool,
}

#[derive(Default)]
pub struct Titel {
    r: Option<Tel>,
    frames: f32,
}

impl Titel {
    fn seg_data(piston: f32) -> Vec<f32> {
        let mut v = Vec::new();
        for (k, c) in segments().iter().enumerate() {
            let h = |s: u32| seed::unit(k as u64 * 31 + s as u64) * 2.0 - 1.0;
            v.extend_from_slice(&[c[0], c[1], piston * h(1) * 1.4, 0.0]);
        }
        v
    }
}

impl Compute for Titel {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let n = (PW * PW) as usize;
        let pupil = buffer(gpu, "kosmos psf pupil", n * 2, &[]);
        let state = buffer(gpu, "kosmos psf state", 16 + n * 3, &[]);
        let seg = buffer(gpu, "kosmos psf segments", 18 * 4, &Self::seg_data(0.0));
        let metrics = buffer(gpu, "kosmos psf metrics", 8, &[]);
        let src = format!(
            "{OPTICS}{}{}",
            fft("fx", "pupil", PW, "j + N * a", false),
            fft("fy", "pupil", PW, "a + N * j", false)
        );
        let passes = passes(
            gpu,
            "kosmos psf",
            &src,
            &["fill_r", "fill_g", "fill_b", "fx", "fy", "keep_r", "keep_g", "keep_b", "measure"],
            &[&pupil, &state, &seg, &metrics],
        );
        self.r = Some(Tel { pupil, state, seg, metrics, passes, perfect: false });
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &mut self.r else { return };
        let [tilt, piston, phased] = align(t, len);
        // the first frame measures the perfect mirror (for the Strehl ratio)
        let (tilt, piston, phased) = if r.perfect { (tilt, piston, phased) } else { (0.0, 0.0, 1.0) };
        let cam = [0.0f32, 0.0, -3.0, 0.8, 0.0, 0.0, 0.0, 0.0, tilt, piston, phased, t, if r.perfect { -1.0 } else { 0.0 }];
        // a header without the measured peak (12) once it is known: write 0..12 only
        let head = if r.perfect { &cam[..12] } else { &cam[..13] };
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(head));
        gpu.queue.write_buffer(&r.seg, 0, bytemuck::cast_slice(&Self::seg_data(piston)));
        let g = PW * PW / 256;
        for c in 0..3 {
            run(enc, r.passes.get(c), g, 1);
            run(enc, r.passes.get(3), PW, 1);
            run(enc, r.passes.get(4), PW, 1);
            run(enc, r.passes.get(5 + c), g, 1);
        }
        run(enc, r.passes.get(8), 1, 1);
        r.perfect = true;
        self.frames += 1.0;
        let lock = (1.0 - (t / len.max(1.0) - 0.62).abs() * 12.0).max(0.0);
        let err = (piston * piston + (tilt / 150.0 * 2.0).powi(2)).sqrt();
        gpu.queue.write_buffer(&r.metrics, 0, bytemuck::cast_slice(&[err]));
        gpu.queue.write_buffer(&r.metrics, 8, bytemuck::cast_slice(&[self.frames, lock, tilt, piston]));
        gpu.queue.write_buffer(&r.metrics, 28, bytemuck::cast_slice(&[phased]));
    }

    fn state(&self) -> &wgpu::Buffer {
        match &self.r {
            Some(r) => &r.state,
            None => unopened(),
        }
    }

    fn metrics(&self) -> &wgpu::Buffer {
        match &self.r {
            Some(r) => &r.metrics,
            None => unopened(),
        }
    }
}

/// The CPU stand-in for the score: the same alignment schedule and the
/// wavefront error it leaves, and the Strehl ratio that error predicts
/// (Marechal: exp(-sigma^2)).
pub struct Align {
    t: f32,
    len: f32,
}

impl super::Sim for Align {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        self.len = len;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let [tilt, piston, phased] = align(self.t, self.len);
        let err = (piston * piston + (tilt / 150.0 * 2.0).powi(2)).sqrt();
        let lock = (1.0 - (self.t / self.len.max(1.0) - 0.62).abs() * 12.0).max(0.0);
        super::Metrics { loss: err, accuracy: (-err * err).exp(), step: (self.t * 60.0).floor(), event: lock, extra: [tilt, piston, 0.0, phased] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Align { t: 0.0, len: 16.0 })
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Titel::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_mirror_aligns_and_is_deterministic() {
        let mut a = super::new();
        a.step_to(0.5, 16.0);
        let early = a.metrics();
        a.step_to(15.0, 16.0);
        let late = a.metrics();
        assert!(early.loss > 1.0 && late.loss < 0.01, "{} -> {}", early.loss, late.loss);
        assert!(late.accuracy > 0.99 && late.accuracy.is_finite());
        let mut b = super::new();
        b.step_to(15.0, 16.0);
        assert_eq!(b.metrics(), late);
        assert_eq!(super::segments().len(), 18);
    }
}
