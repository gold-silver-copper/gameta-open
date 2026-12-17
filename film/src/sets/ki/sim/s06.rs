//! Scene 06 (kohonen): self-organising maps. On the GPU a 128x128 net is
//! two maps at once. Its positions learn points on a marble bust's face,
//! neck and shoulders: the net starts as a flat square of silk hung in
//! front of the bust, and as its neighbourhood shrinks it settles over the
//! face until nose, lips and brow stand out in it. Its colours learn
//! colours of every hue: the silk's grey noise smooths to one grey, then
//! orders itself into a rainbow.
//!
//! Each iteration [`SAMPLES`] samples find their best matching node in each
//! map (a workgroup of 256 searches the 16384 nodes for each), then every
//! node moves towards the samples whose best node is near it on the net (a
//! Gaussian over net distance, sigma falling from 16 to 0.8 nodes for
//! positions and from 96 to 1.5 for colours, the same exponential clock),
//! by a rate that warms up over the first 90 iterations and then decays.
//!
//! The CPU [`Kohonen`] runs the colour map on a 24x24 net with the same
//! clock: the score's stand-in and the tests'.
//!
//! GPU metrics: loss the mean distance from a sample to its best node
//! (metres), accuracy 1 - the topographic error (samples whose two best
//! nodes aren't neighbours on the net), step the iteration, event a pulse
//! each half second of learning, extra [sigma for positions, sigma for
//! colours, rate, colour error]. CPU metrics: the same of its colour map.

use seed::Rng;

use crate::sets::ki::compute::{self, Compute};

/// The GPU net's side.
pub const N: u32 = 128;
const NN: u32 = N * N;
const QUADS: u32 = (N - 1) * (N - 1);
/// Samples an iteration on the GPU.
pub const SAMPLES: u32 = 256;
/// Learning starts this many seconds in, then runs this many iterations a second.
pub const START: f32 = 1.2;
pub const RATE: f32 = 60.0;
const SIGMA_POS: [f32; 2] = [16.0, 0.8];
const SIGMA_COL: [f32; 2] = [96.0, 1.5];
const RATES: [f32; 2] = [0.1, 0.025];
const WARM: f32 = 90.0;
/// The colour map waits this part of the decay while the veil settles.
const WAIT: f32 = 0.35;

/// Iterations by `t` seconds into the shot.
pub fn iterations(t: f32) -> u32 {
    ((t - START).max(0.0) * RATE) as u32
}

/// Iterations over which sigma and the rate fall to their floor: until
/// 80% of the shot, the rest is the fine settling.
fn decay(len: f32) -> f32 {
    iterations(len * 0.8).max(1) as f32
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Sigma for positions, sigma for colours (in nodes of the GPU net), the
/// rate for positions and for colours at iteration `it` of a shot `len`
/// long (the GPU's `sched`). The colour map waits [`WAIT`] of the decay
/// (the veil stays grey noise as it settles), then runs its own clock over
/// the rest.
pub fn schedule(it: u32, len: f32) -> [f32; 4] {
    let d = decay(len);
    let it = it as f32;
    let f = (it / d).clamp(0.0, 1.0);
    let ic = it - WAIT * d;
    let g = (ic / ((1.0 - WAIT) * d)).clamp(0.0, 1.0);
    let ex = |a: [f32; 2], f: f32| a[0] * (a[1] / a[0]).powf(f);
    [ex(SIGMA_POS, f), ex(SIGMA_COL, g), ex(RATES, f) * smooth(0.0, WARM, it), ex(RATES, g) * smooth(0.0, WARM, ic)]
}

// ---------- the CPU stand-in: the colour map ----------

const G: usize = 24;
const BATCH: usize = 16;
const TEST: usize = 300;

type V3 = [f32; 3];

fn d2(a: V3, b: V3) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// A colour of any hue, fairly saturated (the GPU's samples).
fn colour(r: &mut Rng) -> V3 {
    let (h, s, v) = (r.unit(), 0.7 + 0.3 * r.unit(), 0.62 + 0.38 * r.unit());
    let mut c = [0.0; 3];
    for (o, k) in c.iter_mut().zip([0.0, 2.0 / 3.0, 1.0 / 3.0]) {
        let hue = (((h + k).fract() * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0);
        *o = v * (1.0 + s * (hue - 1.0));
    }
    c
}

pub struct Kohonen {
    nodes: Vec<V3>,
    test: Vec<V3>,
    rng: Rng,
    iter: u32,
    moved: f32,
    len: f32,
    t: f32,
}

impl Kohonen {
    fn fresh() -> Kohonen {
        let mut r = Rng::new(0x534f_4d36);
        let nodes = (0..G * G)
            .map(|_| {
                let g = 0.3 + 0.22 * r.unit();
                [g + 0.08 * (r.unit() - 0.5), g + 0.08 * (r.unit() - 0.5), g + 0.08 * (r.unit() - 0.5)]
            })
            .collect();
        let test = (0..TEST).map(|_| colour(&mut r)).collect();
        Kohonen { nodes, test, rng: r.fork(), iter: 0, moved: 0.0, len: 20.0, t: 0.0 }
    }

    /// The best and second best node for c.
    fn best(&self, c: V3) -> (usize, usize) {
        let (mut b1, mut b2) = (0, 0);
        let (mut e1, mut e2) = (f32::MAX, f32::MAX);
        for (i, n) in self.nodes.iter().enumerate() {
            let d = d2(*n, c);
            if d < e1 {
                (b2, e2) = (b1, e1);
                (b1, e1) = (i, d);
            } else if d < e2 {
                (b2, e2) = (i, d);
            }
        }
        (b1, b2)
    }

    /// One iteration, as the GPU's: the batch's best nodes, then every node
    /// towards the samples near it on the net (sigma scaled to this net).
    fn iterate(&mut self) {
        let [_, sigma, _, lr] = schedule(self.iter, self.len);
        let s = sigma * G as f32 / N as f32;
        let k = -0.5 / (s * s);
        let batch: Vec<(V3, usize)> = (0..BATCH)
            .map(|_| {
                let c = colour(&mut self.rng);
                (c, self.best(c).0)
            })
            .collect();
        let mut moved = 0.0;
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let (gx, gy) = ((i % G) as f32, (i / G) as f32);
            let (mut pull, mut hs) = ([0.0; 3], 0.0);
            for (c, b) in &batch {
                let h = (((b % G) as f32 - gx).powi(2) + ((b / G) as f32 - gy).powi(2)) * k;
                let h = h.exp();
                for (p, (x, w)) in pull.iter_mut().zip(c.iter().zip(n.iter())) {
                    *p += h * (x - w);
                }
                hs += h;
            }
            for (w, p) in n.iter_mut().zip(pull) {
                let d = lr * p / f32::max(hs, 1.0);
                *w += d;
                moved += d.abs();
            }
        }
        self.moved = moved / (G * G) as f32;
        self.iter += 1;
    }

    /// The quantisation and topographic errors over the test colours.
    fn errors(&self) -> (f32, f32) {
        let (mut qe, mut te) = (0.0, 0);
        for c in &self.test {
            let (a, b) = self.best(*c);
            qe += self.nodes.get(a).map_or(0.0, |n| d2(*n, *c).sqrt());
            let (ax, ay, bx, by) = ((a % G) as i32, (a / G) as i32, (b % G) as i32, (b / G) as i32);
            if (ax - bx).abs().max((ay - by).abs()) > 1 {
                te += 1;
            }
        }
        (qe / TEST as f32, te as f32 / TEST as f32)
    }
}

/// A pulse each half second of learning, falling from 1.
fn event(iter: u32) -> f32 {
    if iter == 0 { 0.0 } else { 1.0 - (iter % 30) as f32 / 30.0 }
}

impl super::Sim for Kohonen {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Kohonen::fresh();
        }
        self.len = len;
        self.t = t;
        let want = iterations(t);
        while self.iter < want {
            self.iterate();
        }
    }

    fn data(&self, _out: &mut [f32]) {}

    fn metrics(&self) -> super::Metrics {
        let (qe, te) = self.errors();
        let [sp, sc, _, lr] = schedule(self.iter, self.len);
        super::Metrics { loss: qe, accuracy: 1.0 - te, step: self.iter as f32, event: event(self.iter), extra: [sp, sc, lr, self.moved] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Kohonen::fresh())
}

// ---------- the camera and the key light ----------

type Key = (f32, V3, V3, f32);

/// The camera's keys (fraction of the shot, eye, at, fov): close on the
/// marble's profile as the veil comes in, round to a wide three-quarter
/// view, in to the face as the neighbourhood shrinks, out low for the end.
const KEYS: [Key; 7] = [
    (0.0, [-1.75, 0.74, 0.7], [0.0, 0.62, 0.28], 0.5),
    (0.14, [-1.65, 0.86, 1.3], [0.0, 0.55, 0.25], 0.56),
    (0.32, [-1.0, 0.72, 2.6], [0.0, 0.3, 0.1], 0.72),
    (0.5, [0.3, 0.8, 2.3], [0.0, 0.48, 0.2], 0.62),
    (0.68, [0.78, 0.72, 1.5], [0.02, 0.6, 0.3], 0.5),
    (0.84, [1.05, 0.5, 2.1], [0.0, 0.5, 0.2], 0.6),
    (1.0, [1.75, 0.0, 3.5], [0.0, 0.32, 0.0], 0.76),
];

/// Where the key light comes from: high on the left, a little in front.
pub const LIGHT: V3 = [-0.62, 0.72, 0.45];

fn cr(p0: f32, p1: f32, p2: f32, p3: f32, u: f32) -> f32 {
    let (u2, u3) = (u * u, u * u * u);
    0.5 * (2.0 * p1 + (p2 - p0) * u + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * u2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * u3)
}

/// The camera at `t` of a shot `len` long: eye, fov, at, sigma, the
/// light's direction, the focus blur.
pub fn camera(t: f32, len: f32) -> [f32; 12] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let n = KEYS.len();
    let i = KEYS.iter().rposition(|k| k.0 <= s).unwrap_or(0).min(n - 2);
    let at = |j: isize| KEYS.get(j.clamp(0, n as isize - 1) as usize).copied().unwrap_or((0.0, [0.0, 0.6, 3.0], [0.0, 0.5, 0.0], 0.6));
    let ii = i as isize;
    let (k0, k1, k2, k3) = (at(ii - 1), at(ii), at(ii + 1), at(ii + 2));
    let u = smooth(0.0, 1.0, ((s - k1.0) / (k2.0 - k1.0).max(1e-6)).clamp(0.0, 1.0));
    let v = |f: fn(&Key) -> V3| {
        let (a, b, c, d) = (f(&k0), f(&k1), f(&k2), f(&k3));
        [cr(a[0], b[0], c[0], d[0], u), cr(a[1], b[1], c[1], d[1], u), cr(a[2], b[2], c[2], d[2], u)]
    };
    let eye = v(|k| k.1);
    let look = v(|k| k.2);
    let fov = k1.3 + (k2.3 - k1.3) * u;
    let close = smooth(0.58, 0.68, s) * (1.0 - smooth(0.78, 0.88, s)) + (1.0 - smooth(0.06, 0.16, s));
    let sigma = schedule(iterations(t), len)[0];
    [eye[0], eye[1], eye[2], fov, look[0], look[1], look[2], sigma, LIGHT[0], LIGHT[1], LIGHT[2], 0.05 + 0.12 * close]
}

// ---------- the GPU ----------

// gstate: [0..12) the camera (above), [12] the marble's shadow chunk being
// baked; the nodes at NODE, eight floats each (position, colour as 4x8
// unorm, normal and occlusion as 4x8 snorm); which quad each pixel of a 1280x720 picture sees nearest at VIS
// (its depth over its id); the veil's shadow map at SHC and the marble's at
// SHB (1024 square, depth from the light as f32). scene_06.wgsl agrees.
const NODE: u32 = 64;
const VIS: u32 = NODE + NN * 8;
const VW: u32 = 1280;
const VH: u32 = 720;
const SHC: u32 = VIS + VW * VH;
const SW: u32 = 1024;
const SHB: u32 = SHC + SW * SW;
const STATE: u32 = SHB + SW * SW;

const SCENE: &str = include_str!("../scene_06.wgsl");

/// The bust's part of scene_06.wgsl, which the compute shaders sample too.
pub fn bust() -> &'static str {
    let from = SCENE.find("// ---- k06 bust").unwrap_or(0);
    let to = SCENE.find("// ---- end k06 bust").unwrap_or(SCENE.len());
    SCENE.get(from..to).unwrap_or("")
}

fn som_src() -> String {
    format!("{}\n{}", include_str!("s06_som.wgsl").replace("SAMPLESu", &format!("{SAMPLES}u")), bust())
}

fn draw_src() -> String {
    format!("{}\n{}", include_str!("s06_draw.wgsl"), bust())
}

const INIT: usize = 0;
const SAMPLE: usize = 1;
const BMU: usize = 2;
const UPDATE: usize = 3;
const TICK: usize = 4;
const PUBLISH: usize = 5;
const CLEAR: usize = 6;
const RASTER_EYE: usize = 7;
const RASTER_LIGHT: usize = 8;
const BAKE: usize = 9;

struct Res {
    state: wgpu::Buffer,
    par: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

#[derive(Default)]
pub struct Veil {
    res: Option<Res>,
    iter: u32,
    last: f32,
    fresh: bool,
    /// Chunks of the marble's shadow map baked so far.
    baked: u32,
}

/// Texels of the marble's shadow map baked a frame (s06_draw.wgsl's CHUNK).
const CHUNK: u32 = 65536;

/// Iterations a frame at most: a slow frame lets the learning fall behind
/// rather than stall the picture.
const PER_FRAME: u32 = 4;

impl Compute for Veil {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let pos = compute::storage(gpu, "kohonen pos", NN as usize * 4);
        let col = compute::storage(gpu, "kohonen col", NN as usize * 4);
        let smp = compute::storage(gpu, "kohonen samples", SAMPLES as usize * 16);
        let par = compute::storage(gpu, "kohonen par", 12);
        let metrics = compute::storage(gpu, "kohonen metrics", 8);
        let state = compute::storage(gpu, "kohonen state", STATE as usize);
        let (som, draw) = (som_src(), draw_src());
        let mk = |src: &str, e: &str, bufs: &[&wgpu::Buffer]| {
            let p = compute::pipeline(gpu, "ki kohonen", src, e);
            let entries: Vec<wgpu::BindGroupEntry> =
                bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
            let g = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("ki kohonen"), layout: &p.get_bind_group_layout(0), entries: &entries });
            (p, g)
        };
        let mut pipes = Vec::new();
        for e in ["init", "sample", "bmu", "update", "tick"] {
            pipes.push(mk(&som, e, &[&pos, &col, &smp, &par, &metrics]));
        }
        for e in ["publish", "clear", "raster_eye", "raster_light", "bake"] {
            pipes.push(mk(&draw, e, &[&pos, &col, &state]));
        }
        self.res = Some(Res { state, par, metrics, pipes });
        self.fresh = true;
        self.baked = 0;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        let run = |enc: &mut wgpu::CommandEncoder, i: usize, n: u32| {
            if let Some((p, g)) = r.pipes.get(i) {
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("ki kohonen"), timestamp_writes: None });
                pass.set_pipeline(p);
                pass.set_bind_group(0, g, &[]);
                pass.dispatch_workgroups(n, 1, 1);
            }
        };
        let cam = camera(t, len);
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&cam));
        let plan = [decay(len), SIGMA_POS[0], SIGMA_POS[1], SIGMA_COL[0], SIGMA_COL[1], RATES[0], RATES[1], WARM, WAIT];
        gpu.queue.write_buffer(&r.par, 4, bytemuck::cast_slice(&plan));
        if self.fresh || t < self.last {
            gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&[0.0f32]));
            run(encoder, INIT, NN / 64);
            self.iter = 0;
            self.fresh = false;
        }
        if self.baked < SW * SW / CHUNK {
            gpu.queue.write_buffer(&r.state, 48, bytemuck::cast_slice(&[self.baked]));
            run(encoder, BAKE, CHUNK / 64);
            self.baked += 1;
        }
        self.last = t;
        // Each iteration counts itself on (tick), so iterations recorded in
        // one frame each draw their own samples and their own sigma.
        let n = iterations(t).saturating_sub(self.iter).min(PER_FRAME);
        for _ in 0..n {
            run(encoder, SAMPLE, SAMPLES / 64);
            run(encoder, BMU, SAMPLES);
            run(encoder, UPDATE, NN / 64);
            run(encoder, TICK, 1);
        }
        self.iter += n;
        let [sp, sc, lr, _] = schedule(self.iter, len);
        gpu.queue.write_buffer(&r.metrics, 8, bytemuck::cast_slice(&[self.iter as f32, event(self.iter), sp, sc, lr]));
        run(encoder, PUBLISH, NN / 64);
        run(encoder, CLEAR, (VW * VH + SW * SW).div_ceil(256));
        run(encoder, RASTER_EYE, QUADS.div_ceil(64));
        run(encoder, RASTER_LIGHT, QUADS.div_ceil(64));
    }

    fn state(&self) -> &wgpu::Buffer {
        // open() always runs before the frame binds this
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

/// The veil learns on the GPU; the CPU Kohonen above is the score's stand-in.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Veil::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    use super::*;

    #[test]
    fn the_colour_map_orders_itself_deterministically() {
        let len = 20.0;
        let mut a = Kohonen::fresh();
        a.step_to(0.0, len);
        let start = a.metrics();
        a.step_to(len, len);
        let end = a.metrics();
        assert!(end.step as u32 == iterations(len), "iterations {}", end.step);
        assert!(end.loss < start.loss * 0.5, "{} -> {}", start.loss, end.loss);
        assert!(end.accuracy > 0.8, "topographic {}", end.accuracy);
        let mut b = Kohonen::fresh();
        b.step_to(9.1, len);
        b.step_to(len, len);
        assert_eq!(b.metrics(), end);
        // and stepping back starts again
        b.step_to(2.0, len);
        let mut c = Kohonen::fresh();
        c.step_to(2.0, len);
        assert_eq!(b.metrics(), c.metrics());
    }

    #[test]
    fn the_neighbourhood_shrinks_after_a_warm_up() {
        let len = 20.0;
        let [p0, c0, r0, q0] = schedule(0, len);
        assert_eq!((p0, c0, r0, q0), (SIGMA_POS[0], SIGMA_COL[0], 0.0, 0.0));
        let [_, _, warm, _] = schedule(WARM as u32, len);
        assert!((warm - RATES[0]).abs() < 0.02, "rate after the warm-up {warm}");
        // the colours wait while the veil settles, then learn
        let quarter = (decay(len) * WAIT) as u32;
        assert_eq!(schedule(quarter, len)[3], 0.0);
        assert!(schedule(quarter + WARM as u32, len)[3] > RATES[0] * 0.5);
        let [p1, c1, r1, q1] = schedule(iterations(len), len);
        assert!((p1 - SIGMA_POS[1]).abs() < 1e-4 && (c1 - SIGMA_COL[1]).abs() < 1e-4);
        assert!((r1 - RATES[1]).abs() < 1e-4 && (q1 - RATES[1]).abs() < 1e-4);
        for k in [0, 1] {
            let sig: Vec<f32> = (0..iterations(len)).step_by(10).map(|i| schedule(i, len)[k]).collect();
            assert!(sig.windows(2).all(|w| w[1] <= w[0]), "sigma never grows");
        }
    }

    #[test]
    fn the_compute_shaders_are_valid() {
        assert!(bust().contains("fn k06_bust") && bust().contains("fn k06_set"), "the bust's part of the scene");
        for src in [som_src(), draw_src()] {
            if let Err(e) = gpu::wgsl::check(&src) {
                panic!("{e}");
            }
        }
    }

    /// The state the scene reads is where the compute writes it.
    #[test]
    fn the_scene_agrees_on_the_state() {
        for (name, v) in [("K06_NODE", NODE), ("K06_VIS", VIS), ("K06_SHC", SHC), ("K06_SHB", SHB), ("K06_VW", VW), ("K06_VH", VH), ("K06_SW", SW), ("K06_N", N)] {
            assert!(SCENE.contains(&format!("const {name}: i32 = {v};")), "{name} = {v}");
        }
    }

    /// The camera never enters the bust's block, and looks at it.
    #[test]
    fn the_camera_keeps_its_distance() {
        for len in [16.0, 20.0, 28.0] {
            for i in 0..=100 {
                let c = camera(i as f32 / 100.0 * len, len);
                let r = (c[0] * c[0] + (c[1] - 0.5).powi(2) + c[2] * c[2]).sqrt();
                assert!(r > 1.4, "len {len} at {i}%: eye {:?}", &c[..3]);
                assert!(c[3] > 0.3 && c[3] < 1.0, "fov {}", c[3]);
            }
        }
    }
}
