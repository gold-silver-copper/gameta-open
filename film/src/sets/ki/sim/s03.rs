//! Scene 03 (backprop): a neural field learns to paint a face. A
//! coordinate MLP with Fourier features (128 -> 128 -> 128 -> 128 -> 3,
//! 49 923 weights) trains on the GPU by backpropagation and Adam
//! (s03_field.wgsl, its matrix products tiled here): 240 steps a second of
//! 1024 points, about 5 000 over a film shot. A coarse-to-fine curriculum
//! keeps the encoding's high frequencies shut until the soft likeness is
//! good enough, then opens them: the picture snaps into focus. Each frame a
//! thirty-second of a 256 x 256 grid is passed forward, so the picture the
//! scene shows is the network's own output.
//!
//! The CPU Sim is a stand-in for the score when no GPU runs: a loss curve
//! of the same shape, on the same clock.

use crate::sets::ki::compute::{self, Compute};
use gpu::Gpu;

/// Steps a second, and when the learning starts and stops (s from the
/// shot's start, and before its end).
pub const RATE: f32 = 240.0;
pub const START: f32 = 1.0;
pub const STOP: f32 = 1.0;
/// At most this many steps a frame (a frame late catches up slowly).
const BURST: u32 = 6;

/// The steps due `t` s into a shot `len` long.
pub fn due(t: f32, len: f32) -> u32 {
    ((t - START).clamp(0.0, (len - START - STOP).max(1.0)) * RATE) as u32
}

/// A set of compute kernels from one WGSL module sharing one bind group of
/// read-write storage buffers (binding i is buffers[i]).
pub struct Kernels {
    bind: wgpu::BindGroup,
    pipes: Vec<wgpu::ComputePipeline>,
}

impl Kernels {
    pub fn new(gpu: &Gpu, label: &str, src: &str, entries: &[&str], buffers: &[&wgpu::Buffer]) -> Kernels {
        let layout_entries: Vec<wgpu::BindGroupLayoutEntry> = (0..buffers.len() as u32)
            .map(|binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            })
            .collect();
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &layout_entries });
        let pl = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(src.into()) });
        let pipes = entries
            .iter()
            .map(|e| {
                gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(e),
                    layout: Some(&pl),
                    module: &module,
                    entry_point: Some(e),
                    compilation_options: Default::default(),
                    cache: None,
                })
            })
            .collect();
        let bind_entries: Vec<wgpu::BindGroupEntry> =
            buffers.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(label), layout: &layout, entries: &bind_entries });
        Kernels { bind, pipes }
    }

    /// Records one compute pass: kernel `k` over `threads` threads (in
    /// workgroups of `wg`), each in turn.
    pub fn run(&self, encoder: &mut wgpu::CommandEncoder, list: &[(usize, u32)], wg: u32) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: None });
        pass.set_bind_group(0, &self.bind, &[]);
        for &(k, threads) in list {
            if let Some(p) = self.pipes.get(k) {
                pass.set_pipeline(p);
                pass.dispatch_workgroups(threads.div_ceil(wg).max(1), 1, 1);
            }
        }
    }

    /// Records one compute pass: kernel `k` over a grid of workgroups, each in turn.
    pub fn grid(&self, encoder: &mut wgpu::CommandEncoder, list: &[(usize, [u32; 3])]) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: None });
        pass.set_bind_group(0, &self.bind, &[]);
        for &(k, [x, y, z]) in list {
            if let Some(p) = self.pipes.get(k) {
                pass.set_pipeline(p);
                pass.dispatch_workgroups(x.max(1), y.max(1), z.max(1));
            }
        }
    }
}

const SRC: &str = include_str!("s03_field.wgsl");
/// The hand-written kernels, then the tiled products `products` makes.
const ENTRIES: [&str; 9] = ["init", "feat_t", "out_t", "update", "tick", "feat_s", "out_s", "frame", "sums"];
const NP: u32 = 49923;
const BT: u32 = 1024;
const SHOW: u32 = 2048;
const IMG: u32 = 256;
const H: u32 = 128;
/// The split of the batch the weight gradients are summed in.
const SPLIT: u32 = 8;
const STATE: usize = 297368;
/// Where each layer's activations (A0 the features) and deltas start, and
/// its weights and biases.
const LA: u32 = 524288;
const LG: u32 = 131072;
const OW: [u32; 3] = [0, 16512, 33024];
const OB: [u32; 3] = [16384, 32896, 49408];

/// One tiled product C[i][j] = sum over k of A(i, k) B(k, j), 64 x 64 a
/// workgroup of 16 x 16 threads (4 x 4 each), k in tiles of 16: A(i, k) is
/// `a`[off + i ai + k ak], B(k, j) `b`[off + k bk + j bj]; workgroup z sums
/// its own `k` of the range; `epi` stores `v` at (i, j).
struct Product {
    name: String,
    a: (&'static str, u32, u32, u32),
    b: (&'static str, u32, u32, u32),
    k: u32,
    epi: String,
}

fn product(p: &Product) -> String {
    let (an, ao, ai, ak) = p.a;
    let (bn, bo, bk, bj) = p.b;
    // load so neighbouring threads read neighbouring floats
    let la = if ai == 1 { "let ii = e % 64u; let kk = e / 64u;" } else { "let ii = e / 16u; let kk = e % 16u;" };
    let lb = if bj == 1 { "let jj = e % 64u; let kb = e / 64u;" } else { "let jj = e / 16u; let kb = e % 16u;" };
    format!(
        r#"
@compute @workgroup_size(16, 16)
fn {name}(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_id) li: vec3<u32>) {{
    let i0 = wg.y * 64u;
    let j0 = wg.x * 64u;
    let tid = li.y * 16u + li.x;
    var acc = array<vec4<f32>, 4>(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
    let kz = wg.z * {k}u;
    for (var k0 = kz; k0 < kz + {k}u; k0 += 16u) {{
        for (var r = 0u; r < 4u; r++) {{
            let e = tid + r * 256u;
            {la}
            ta[kk * 64u + ii] = {an}[{ao}u + (i0 + ii) * {ai}u + (k0 + kk) * {ak}u];
            {lb}
            tb[kb * 64u + jj] = {bn}[{bo}u + (k0 + kb) * {bk}u + (j0 + jj) * {bj}u];
        }}
        workgroupBarrier();
        for (var kk = 0u; kk < 16u; kk++) {{
            let b = vec4<f32>(tb[kk * 64u + li.x * 4u], tb[kk * 64u + li.x * 4u + 1u], tb[kk * 64u + li.x * 4u + 2u], tb[kk * 64u + li.x * 4u + 3u]);
            acc[0] += ta[kk * 64u + li.y * 4u] * b;
            acc[1] += ta[kk * 64u + li.y * 4u + 1u] * b;
            acc[2] += ta[kk * 64u + li.y * 4u + 2u] * b;
            acc[3] += ta[kk * 64u + li.y * 4u + 3u] * b;
        }}
        workgroupBarrier();
    }}
    for (var r = 0u; r < 4u; r++) {{
        for (var c = 0u; c < 4u; c++) {{
            let i = i0 + li.y * 4u + r;
            let j = j0 + li.x * 4u + c;
            let v = acc[r][c];
            let z = wg.z;
            {epi}
        }}
    }}
}}
"#,
        name = p.name,
        k = p.k,
        epi = p.epi,
    )
}

/// The products of a step: forward through the three hidden layers (rows
/// are points), back through two (the deltas), and the three weight
/// gradients (rows are neurons, summed over the batch in SPLIT parts).
fn products() -> Vec<Product> {
    let mut v = Vec::new();
    for (l, (&ow, &ob)) in OW.iter().zip(&OB).enumerate().take(3) {
        let l = l as u32;
        v.push(Product {
            name: format!("fwd{l}"),
            a: ("act", l * LA, H, 1),
            b: ("net", ow, 1, H),
            k: H,
            epi: format!("act[{}u + i * 128u + j] = max(v + net[{}u + j], 0.0);", (l + 1) * LA, ob),
        });
    }
    for (l, ow) in [(2u32, OW[2]), (1u32, OW[1])] {
        v.push(Product {
            name: format!("bwd{l}"),
            a: ("del", l * LG, H, 1),
            b: ("net", ow, H, 1),
            k: H,
            epi: format!("del[{}u + i * 128u + j] = select(0.0, v, act[{}u + i * 128u + j] > 0.0);", (l - 1) * LG, l * LA),
        });
    }
    for l in 0..3u32 {
        v.push(Product {
            name: format!("dw{l}"),
            a: ("del", l * LG, 1, H),
            b: ("act", l * LA, H, 1),
            k: BT / SPLIT,
            epi: format!("part[(z * 3u + {l}u) * 16384u + i * 128u + j] = v;"),
        });
    }
    v
}

struct Gpus {
    k: Kernels,
    cfg: wgpu::Buffer,
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
}

#[derive(Default)]
pub struct Field {
    g: Option<Gpus>,
    done: u32,
    last: f32,
    fresh: bool,
}

impl Compute for Field {
    fn open(&mut self, gpu: &Gpu) -> Result<(), String> {
        let cfg = compute::storage(gpu, "k03 cfg", 4);
        let ctl = compute::storage(gpu, "k03 ctl", 8);
        let net = compute::storage(gpu, "k03 net", 3 * NP as usize);
        let act = compute::storage(gpu, "k03 act", (4 * LA + 3 * SHOW) as usize);
        let del = compute::storage(gpu, "k03 del", (3 * LG + 4 * BT) as usize);
        let part = compute::storage(gpu, "k03 part", (SPLIT * 3 * H * H + 772) as usize);
        let state = compute::storage(gpu, "k03 state", STATE);
        let metrics = compute::storage(gpu, "k03 metrics", 8);
        let prods = products();
        let mut src = String::from(SRC);
        src.push_str("\nvar<workgroup> ta: array<f32, 1024>;\nvar<workgroup> tb: array<f32, 1024>;\n");
        for p in &prods {
            src.push_str(&product(p));
        }
        let mut entries: Vec<&str> = ENTRIES.to_vec();
        entries.extend(prods.iter().map(|p| p.name.as_str()));
        let k = Kernels::new(gpu, "k03 field", &src, &entries, &[&cfg, &ctl, &net, &act, &del, &part, &state, &metrics]);
        self.g = Some(Gpus { k, cfg, state, metrics });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(g) = &self.g else { return };
        let restart = self.fresh || t < self.last;
        self.fresh = false;
        self.last = t;
        if restart {
            self.done = 0;
        }
        let n = due(t, len).saturating_sub(self.done).min(BURST);
        gpu.queue.write_buffer(&g.cfg, 0, bytemuck::cast_slice(&[t, len, n as f32, due(len, len) as f32]));
        // kernels: 0 init 1 feat_t 2 out_t 3 update 4 tick 5 feat_s 6 out_s
        // 7 frame, 8 sums, 9..11 fwd0..2, 12 bwd2, 13 bwd1, 14..16 dw0..2
        let lin = |n: u32| [n.div_ceil(64), 1, 1];
        let mut list: Vec<(usize, [u32; 3])> = Vec::new();
        if restart {
            list.push((0, lin(IMG * IMG * 3)));
        }
        for _ in 0..n {
            list.push((1, lin(BT * H)));
            list.extend((9..12).map(|k| (k, [2, BT / 64, 1])));
            list.push((2, lin(BT)));
            list.extend([(12, [2, BT / 64, 1]), (13, [2, BT / 64, 1])]);
            list.extend((14..17).map(|k| (k, [2, 2, SPLIT])));
            list.extend([(8, [772, 1, 1]), (3, lin(NP)), (4, [1, 1, 1])]);
        }
        list.push((5, lin(SHOW * H)));
        list.extend((9..12).map(|k| (k, [2, SHOW / 64, 1])));
        list.extend([(6, lin(SHOW)), (7, [1, 1, 1])]);
        g.k.grid(encoder, &list);
        self.done += n;
    }

    fn state(&self) -> &wgpu::Buffer {
        match &self.g {
            Some(g) => &g.state,
            None => missing(),
        }
    }

    fn metrics(&self) -> &wgpu::Buffer {
        match &self.g {
            Some(g) => &g.metrics,
            None => missing(),
        }
    }
}

/// The scene asks for the buffers only after `open` made them; there is
/// no device here to make one with, so asking earlier is a bug that stops.
pub fn missing() -> &'static wgpu::Buffer {
    std::process::abort()
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Field::default()))
}

/// The score's stand-in: the loss curve of a neural field learning, by
/// the same clock: a soft likeness that levels off near 0.006, then the
/// snap when the high bands open (half way, as the GPU's gate at the
/// latest), down to about 0.002.
pub struct Stand {
    done: u32,
    total: u32,
    t: f32,
    len: f32,
}

impl Stand {
    /// How open the high bands are (0..1).
    fn open(&self) -> f32 {
        (self.t - self.len * 0.5).clamp(0.0, 1.0)
    }
    fn mse(&self) -> f32 {
        let k = self.done as f32 / self.total.max(1) as f32;
        let coarse = 0.006 + 0.08 * (-k * 14.0).exp();
        let since = (self.t - self.len * 0.5).max(0.0);
        coarse * (1.0 - 0.65 * self.open().min(1.0) * (1.0 - (-since * 0.8).exp()))
    }
}

impl super::Sim for Stand {
    fn step_to(&mut self, t: f32, len: f32) {
        self.done = due(t, len);
        self.total = due(len, len);
        self.t = t;
        self.len = len;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let mse = self.mse();
        let psnr = -10.0 * mse.log10();
        super::Metrics {
            loss: mse,
            accuracy: ((psnr - 10.0) / 20.0).clamp(0.0, 1.0),
            step: self.done as f32,
            event: if self.done == 0 { 0.0 } else { (-(self.t * 2.0).fract() * 6.0).exp() },
            extra: [psnr, self.done as f32 / self.total.max(1) as f32, 0.0, self.open()],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Stand { done: 0, total: 1, t: 0.0, len: 1.0 })
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    fn stand() -> super::Stand {
        super::Stand { done: 0, total: 1, t: 0.0, len: 1.0 }
    }

    #[test]
    fn it_learns_snaps_and_is_deterministic() {
        let mut a = stand();
        a.step_to(2.0, 24.0);
        let start = a.metrics().loss;
        a.step_to(11.5, 24.0);
        let coarse = a.metrics();
        assert_eq!(coarse.extra[3], 0.0, "the high bands are shut before the snap");
        a.step_to(24.0, 24.0);
        let end = a.metrics();
        assert_eq!(end.extra[3], 1.0, "and open after it");
        assert!(end.loss < coarse.loss * 0.5 && coarse.loss < start * 0.5, "{start} -> {} -> {}", coarse.loss, end.loss);
        let mut b = stand();
        b.step_to(11.3, 24.0);
        b.step_to(24.0, 24.0);
        assert_eq!(a.metrics(), b.metrics());
    }

    #[test]
    fn the_steps_run_at_one_rate_to_the_end() {
        assert_eq!(super::due(0.5, 24.0), 0);
        assert_eq!(super::due(2.0, 24.0), 240);
        assert_eq!(super::due(30.0, 24.0), super::due(23.0, 24.0));
    }
}
