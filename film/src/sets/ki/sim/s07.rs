//! Scene 07 (evolution): soft-bodied walkers evolve to walk (after Karl
//! Sims), on the GPU. A walker is sixteen masses in a plane, joined by 39
//! springs: a body of two rows of five (its top, its belly, braced across
//! every cell), four legs, a head and a tail. Every spring is a muscle:
//! its rest length swings with a sine of its own amplitude and phase, all
//! at one frequency. The body's shape (cell widths, column heights, leg,
//! head and tail lengths), the muscles and a hue, the mark of its lineage,
//! are its 96 genes.
//!
//! Physics: Verlet at 60 Hz, gravity, damping, eight Jacobi passes over
//! the springs a step, a ground that grips (what touches it keeps a fifth
//! of its sliding). Fitness: how far the body's centre travels in a four
//! second trial. Each generation the best quarter survive unchanged and
//! the rest are mutated children of survivors (the better a survivor, the
//! more children): a (64 + 192) evolution strategy, asexual, so every
//! individual has one parent and the lineage is a true family tree.
//!
//! On the GPU (s07_walk.wgsl) 256 walkers are tried at once, one
//! workgroup per four walkers, a thread per mass; a generation takes four
//! chunks of 60 steps, spread over frames on the shot's clock (no frame
//! does more than two chunks). 64 more bodies are the ones the film
//! shows, walking at real speed (one step per 1/60 s of the shot): first
//! the founders, 64 random walkers, while their descendants evolve; then
//! the champion of each of the 64 generations in its own lane, and in
//! front of them the best of generation 1 beside the best of generation 30.
//!
//! The CPU [`Evolution`] runs the same algorithm (four walkers, the same
//! genes, physics and selection) on the same clock: the score's stand-in
//! and the tests'.
//!
//! metrics: loss 1 / (1 + best distance), accuracy best distance / 4 m,
//! step the generation, event a pulse at each generation, extra [mean
//! distance, best distance, generation, act (0 evolving, 1 the parade, 2
//! the champion)].

use crate::sets::ki::compute::{self, Compute};

pub const NM: usize = 16;
pub const NS: usize = 39;
pub const GENES: usize = 96;
const DT: f32 = 1.0 / 60.0;
/// Steps of a trial (four seconds).
pub const STEPS: u32 = 240;
pub const ITER: u32 = 8;
/// Generations evolved.
pub const GMAX: u32 = 64;
/// Walkers on the GPU, and in the CPU stand-in.
pub const P: u32 = 256;
const CPU_P: usize = 4;
/// Steps one GPU dispatch runs.
pub const CHUNK: u32 = 60;
const DAMP: f32 = 0.996;
const RELAX: f32 = 1.5;
/// What a mass touching the ground keeps of its sliding.
const GRIP: f32 = 0.2;

/// The springs: top 0..4, belly 5..9, feet 10..13 (under columns 0, 1, 3,
/// 4), head 14, tail 15.
pub const SPRINGS: [(usize, usize); NS] = [
    (0, 1), (1, 2), (2, 3), (3, 4),
    (5, 6), (6, 7), (7, 8), (8, 9),
    (0, 5), (1, 6), (2, 7), (3, 8), (4, 9),
    (0, 6), (1, 5), (1, 7), (2, 6), (2, 8), (3, 7), (3, 9), (4, 8),
    (5, 10), (6, 10), (0, 10),
    (6, 11), (7, 11), (1, 11),
    (8, 12), (7, 12), (3, 12),
    (9, 13), (8, 13), (4, 13),
    (4, 14), (9, 14), (3, 14),
    (0, 15), (5, 15), (1, 15),
];

type Genome = [f32; GENES];
type V2 = [f32; 2];

fn pcg(v: u32) -> u32 {
    let s = v.wrapping_mul(747796405).wrapping_add(2891336453);
    let w = ((s >> ((s >> 28) + 4)) ^ s).wrapping_mul(277803737);
    (w >> 22) ^ w
}
fn rnd(a: u32, b: u32) -> f32 {
    (pcg(pcg(a) ^ b.wrapping_mul(0x9e3779b9)) >> 8) as f32 / 16777216.0
}
fn gau(a: u32, b: u32) -> f32 {
    let u1 = rnd(a, b).max(1e-6);
    let u2 = rnd(a, b.wrapping_add(7919));
    (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos()
}

fn gene(g: &Genome, i: usize) -> f32 {
    g.get(i).copied().unwrap_or(0.0)
}

/// Founder `i`: every gene uniform at random.
fn founder(i: u32) -> Genome {
    let mut g = [0.0; GENES];
    for (j, x) in g.iter_mut().enumerate() {
        *x = rnd(i * GENES as u32 + j as u32, 0x4b53);
    }
    g
}

/// The child in slot `i` of generation `gen` + 1, of `parent`.
fn mutate(parent: &Genome, gn: u32, i: u32) -> Genome {
    let mut c = *parent;
    let key = (gn * P + i) * GENES as u32;
    for (j, x) in c.iter_mut().enumerate() {
        let k = key + j as u32;
        if j == GENES - 1 {
            *x = (*x + gau(k, 3) * 0.02).rem_euclid(1.0);
        } else if rnd(k, 1) < 0.15 {
            *x = (*x + gau(k, 2) * 0.1).clamp(0.0, 1.0);
        }
    }
    c
}

/// Which survivor (by rank, 0 the best) slot `i` of generation `gen` + 1
/// descends from: itself for a survivor, else drawn by rank (u squared).
fn parent_rank(gn: u32, i: u32, p: u32) -> u32 {
    let e = p / 4;
    if i < e {
        i
    } else {
        let u = rnd(gn * P + i, 5);
        ((u * u * e as f32) as u32).min(e - 1)
    }
}

/// Where the masses start, from the shape genes.
fn layout(g: &Genome) -> [V2; NM] {
    let mut x = [0.0f32; 5];
    for c in 1..5 {
        let w = 0.16 + gene(g, c - 1) * 0.2;
        let prev = x.get(c - 1).copied().unwrap_or(0.0);
        if let Some(v) = x.get_mut(c) {
            *v = prev + w;
        }
    }
    let mid = x.get(4).copied().unwrap_or(0.0) * 0.5;
    let leg = |f: usize| 0.04 + gene(g, 9 + f) * 0.36;
    let base = (0..4).map(leg).fold(0.0f32, f32::max) + 0.03;
    let mut p = [[0.0f32; 2]; NM];
    for (c, xc) in x.iter().enumerate() {
        let h = 0.12 + gene(g, 4 + c) * 0.26;
        if let Some(m) = p.get_mut(c) {
            *m = [xc - mid, base + h];
        }
        if let Some(m) = p.get_mut(5 + c) {
            *m = [xc - mid, base];
        }
    }
    for (f, c) in [0usize, 1, 3, 4].iter().enumerate() {
        let xc = x.get(*c).copied().unwrap_or(0.0) - mid + if f < 2 { -0.04 } else { 0.04 };
        if let Some(m) = p.get_mut(10 + f) {
            *m = [xc, base - leg(f)];
        }
    }
    let top4 = p.get(4).copied().unwrap_or_default();
    let top0 = p.get(0).copied().unwrap_or_default();
    if let Some(m) = p.get_mut(14) {
        *m = [top4[0] + 0.14 + 0.1 * gene(g, 13), top4[1] + 0.06];
    }
    if let Some(m) = p.get_mut(15) {
        *m = [top0[0] - 0.08 - gene(g, 14) * 0.4, (top0[1] + base) * 0.5];
    }
    p
}

fn dist(a: V2, b: V2) -> f32 {
    ((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])).sqrt()
}

/// One walker in motion.
#[derive(Clone)]
struct Body {
    p: [V2; NM],
    q: [V2; NM],
    rest: [f32; NS],
    n: u32,
    x0: f32,
}

impl Body {
    fn new(g: &Genome) -> Body {
        let p = layout(g);
        let mut rest = [0.0; NS];
        for (r, (a, b)) in rest.iter_mut().zip(SPRINGS) {
            *r = dist(p.get(a).copied().unwrap_or_default(), p.get(b).copied().unwrap_or_default()).max(0.05);
        }
        let mut b = Body { p, q: p, rest, n: 0, x0: 0.0 };
        b.x0 = b.centre();
        b
    }

    /// The mean x of the body's ten masses.
    fn centre(&self) -> f32 {
        self.p.iter().take(10).map(|m| m[0]).sum::<f32>() / 10.0
    }

    /// One step of Verlet, the muscles, the ground (as s07_walk.wgsl).
    fn step(&mut self, g: &Genome) {
        let t = self.n as f32 * DT;
        let f = 0.6 + gene(g, 16) * 1.8;
        for (p, q) in self.p.iter_mut().zip(self.q.iter_mut()) {
            let v = [(p[0] - q[0]) * DAMP, (p[1] - q[1]) * DAMP];
            *q = *p;
            p[0] += v[0];
            p[1] += v[1] - 9.8 * DT * DT;
        }
        let mut len = [0.0f32; NS];
        for (s, (l, r)) in len.iter_mut().zip(self.rest).enumerate() {
            let amp = (gene(g, 17 + s) - 0.35).max(0.0) * 0.55;
            let ph = gene(g, 56 + s);
            *l = r * (1.0 + amp * (std::f32::consts::TAU * (f * t + ph)).sin());
        }
        for _ in 0..ITER {
            let cur = self.p;
            for (m, out) in self.p.iter_mut().enumerate() {
                let me = cur.get(m).copied().unwrap_or_default();
                let (mut acc, mut k) = ([0.0f32; 2], 0.0f32);
                for ((a, b), l0) in SPRINGS.iter().zip(len) {
                    let o = if *a == m {
                        *b
                    } else if *b == m {
                        *a
                    } else {
                        continue;
                    };
                    let po = cur.get(o).copied().unwrap_or_default();
                    let d = [po[0] - me[0], po[1] - me[1]];
                    let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-5);
                    let c = (l - l0) / l * 0.5;
                    acc[0] += d[0] * c;
                    acc[1] += d[1] * c;
                    k += 1.0;
                }
                let w = RELAX / k.max(1.0);
                *out = [me[0] + acc[0] * w, (me[1] + acc[1] * w).max(0.0)];
            }
        }
        for (p, q) in self.p.iter_mut().zip(&self.q) {
            if p[1] <= 1e-4 {
                p[0] = q[0] + (p[0] - q[0]) * GRIP;
            }
        }
        self.n += 1;
    }

    fn fitness(&self) -> f32 {
        let d = self.centre() - self.x0;
        if d.is_finite() && self.p.iter().all(|m| m[0].abs() < 1e3 && m[1].abs() < 1e3) { d } else { -10.0 }
    }
}

/// The shot's clock: evolution runs from `evo.0` to `evo.1` seconds, the
/// parade of champions starts at `parade`, the camera finds the champion
/// at `champ`.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub evo: (f32, f32),
    pub parade: f32,
    pub champ: f32,
}

pub fn plan(len: f32) -> Plan {
    let len = len.max(4.0);
    Plan { evo: (0.02 * len, 0.32 * len), parade: 0.345 * len, champ: 0.74 * len }
}

impl Plan {
    /// Trial steps (of every walker) wanted by `t`: the work of evolution.
    pub fn work(&self, t: f32) -> u32 {
        let u = ((t - self.evo.0) / (self.evo.1 - self.evo.0)).clamp(0.0, 1.0);
        (u * (GMAX * STEPS) as f32) as u32
    }

    pub fn act(&self, t: f32) -> f32 {
        if t < self.parade {
            0.0
        } else if t < self.champ {
            1.0
        } else {
            2.0
        }
    }
}

/// The pulse after the generation that ended at work `w`, seen at `t`.
fn pulse(p: &Plan, t: f32, gens: u32) -> f32 {
    if gens == 0 {
        return 0.0;
    }
    let per = (p.evo.1 - p.evo.0) / GMAX as f32;
    let at = p.evo.0 + gens as f32 * per;
    (1.0 - (t - at) / 0.35).clamp(0.0, 1.0)
}

// ---------- the CPU stand-in ----------

pub struct Evolution {
    pop: Vec<Genome>,
    bodies: Vec<Body>,
    best: Vec<f32>,
    mean: Vec<f32>,
    work: u32,
    gens: u32,
    t: f32,
    len: f32,
}

impl Evolution {
    fn fresh() -> Evolution {
        let pop: Vec<Genome> = (0..CPU_P as u32).map(founder).collect();
        let bodies = pop.iter().map(Body::new).collect();
        Evolution { pop, bodies, best: Vec::new(), mean: Vec::new(), work: 0, gens: 0, t: 0.0, len: 15.0 }
    }

    /// The trial is over: rank, record, breed the next generation.
    fn generation(&mut self) {
        let fit: Vec<f32> = self.bodies.iter().map(Body::fitness).collect();
        let mut order: Vec<usize> = (0..fit.len()).collect();
        order.sort_by(|a, b| fit.get(*b).copied().unwrap_or(0.0).total_cmp(&fit.get(*a).copied().unwrap_or(0.0)).then(a.cmp(b)));
        let best = order.first().and_then(|i| fit.get(*i)).copied().unwrap_or(0.0);
        self.best.push(best);
        self.mean.push(fit.iter().sum::<f32>() / fit.len().max(1) as f32);
        let p = self.pop.len() as u32;
        let next: Vec<Genome> = (0..p)
            .map(|i| {
                let r = parent_rank(self.gens, i, p);
                let parent = order.get(r as usize).and_then(|k| self.pop.get(*k)).copied().unwrap_or([0.5; GENES]);
                if i < p / 4 { parent } else { mutate(&parent, self.gens, i) }
            })
            .collect();
        self.gens += 1;
        self.pop = next;
        self.bodies = self.pop.iter().map(Body::new).collect();
    }
}

impl super::Sim for Evolution {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t || len != self.len {
            *self = Evolution::fresh();
            self.len = len;
        }
        self.t = t;
        let want = plan(len).work(t);
        while self.work < want && self.gens < GMAX {
            for (b, g) in self.bodies.iter_mut().zip(&self.pop) {
                b.step(g);
            }
            self.work += 1;
            if self.work % STEPS == 0 {
                self.generation();
            }
        }
    }

    fn data(&self, _out: &mut [f32]) {}

    fn metrics(&self) -> super::Metrics {
        let p = plan(self.len);
        let b = self.best.last().copied().unwrap_or(0.0);
        let m = self.mean.last().copied().unwrap_or(0.0);
        super::Metrics {
            loss: 1.0 / (1.0 + b.max(0.0)),
            accuracy: (b / 4.0).clamp(0.0, 1.0),
            step: self.gens as f32,
            event: pulse(&p, self.t, self.gens),
            extra: [m, b, self.gens as f32, p.act(self.t)],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Evolution::fresh())
}

// ---------- the GPU: 256 walkers evolving, 66 shown ----------
//
// One storage buffer, read by the scene as gstate (scene_07.wgsl keeps a
// copy of these offsets; the test below holds them together):
//   HDR: [0] generations done, [1] the trial's step; written by the CPU
//     each frame: [16] the shown bodies' step target, [17] which act, [18]
//     the generations the CPU expects, [19] event; [20..24] the box round
//     the 64 lanes' walkers.
//   BODY: per body BS floats: p (16 x 2), q (16 x 2), step, start centre,
//     smoothed centre, muscle activity, box (min x, min y, max x, max y).
//     Bodies 0..P are the trial; P.. are shown: 0..64 the lanes, 64 the
//     best of generation 1, 65 the best of generation 30.
//   REST: per body 40 rest lengths. GEN: per body its genome (96).
//   NEXT: the next population's genomes. FIT, ORDER: per walker.
//   FITH, HUEH, PARH: per generation and walker, its fitness, hue and
//     parent's slot in the generation before.
//   CHAMP: each generation's best genome. BEST, MEAN: its fitness.
//   TREE: per generation 16 nodes (y, parent's y, hue (+2 on the
//     champion's line), fitness); TCOUNT: nodes per generation.

pub const ND: u32 = 68;
pub const NB: u32 = P + ND;
pub const BS: u32 = 72;
pub const HDR: u32 = 0;
pub const BODY: u32 = 64;
pub const REST: u32 = BODY + NB * BS;
pub const GEN: u32 = REST + NB * 40;
pub const NEXT: u32 = GEN + NB * GENES as u32;
pub const FIT: u32 = NEXT + P * GENES as u32;
pub const ORDER: u32 = FIT + P;
pub const FITH: u32 = ORDER + P;
pub const HUEH: u32 = FITH + GMAX * P;
pub const PARH: u32 = HUEH + GMAX * P;
pub const CHAMP: u32 = PARH + GMAX * P;
pub const BEST: u32 = CHAMP + GMAX * GENES as u32;
pub const MEAN: u32 = BEST + GMAX;
pub const TREE: u32 = MEAN + GMAX;
pub const TCOUNT: u32 = TREE + GMAX * 64;
pub const END: u32 = TCOUNT + GMAX;

fn common() -> String {
    let mut s = String::new();
    for (k, v) in [
        ("NM", NM as u32), ("NS", NS as u32), ("GENES", GENES as u32), ("STEPS", STEPS), ("ITER", ITER), ("GMAX", GMAX), ("P", P), ("CHUNK", CHUNK),
        ("ND", ND), ("NB", NB), ("BS", BS), ("HDR", HDR), ("BODY", BODY), ("REST", REST), ("GEN", GEN), ("NEXT", NEXT), ("FIT", FIT), ("ORDER", ORDER),
        ("FITH", FITH), ("HUEH", HUEH), ("PARH", PARH), ("CHAMP", CHAMP), ("BEST", BEST), ("MEAN", MEAN), ("TREE", TREE), ("TCOUNT", TCOUNT),
    ] {
        s += &format!("const {k}: u32 = {v}u;\n");
    }
    s += &format!("const DT: f32 = {DT:?};\nconst DAMP: f32 = {DAMP:?};\nconst RELAX: f32 = {RELAX:?};\nconst GRIP: f32 = {GRIP:?};\n");
    let (a, b): (Vec<String>, Vec<String>) = SPRINGS.iter().map(|(a, b)| (format!("{a}u"), format!("{b}u"))).unzip();
    s += &format!("const SA = array<u32, {NS}>({});\nconst SB = array<u32, {NS}>({});\n", a.join(", "), b.join(", "));
    // each mass's springs, in the springs' order (as the CPU sums them):
    // spring | other mass << 8, 0xffff where a mass has fewer
    let mut adj = Vec::new();
    for m in 0..NM {
        let mut row: Vec<String> = SPRINGS
            .iter()
            .enumerate()
            .filter_map(|(i, (a, b))| if *a == m { Some((i, *b)) } else if *b == m { Some((i, *a)) } else { None })
            .map(|(i, o)| format!("{}u", i | (o << 8)))
            .collect();
        row.resize(DEG, "65535u".into());
        adj.extend(row);
    }
    s += &format!("const DEG: u32 = {DEG}u;\nconst ADJ = array<u32, {}>({});\n", NM * DEG, adj.join(", "));
    s
}

/// The most springs any mass has.
const DEG: usize = 8;

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

#[derive(Default)]
pub struct Walkers {
    res: Option<Res>,
    work: u32,
    gens: u32,
    /// When the shown bodies started walking, and which act they are in.
    shown: Option<(f32, u32)>,
    last: f32,
    fresh: bool,
}

const ENTRIES: [&str; 11] = ["init", "build_trial", "build_show", "sim_trial", "sim_show", "rank", "breed", "copy", "tree", "pick", "bounds"];
const INIT: usize = 0;
const BUILD_TRIAL: usize = 1;
const BUILD_SHOW: usize = 2;
const SIM_TRIAL: usize = 3;
const SIM_SHOW: usize = 4;
const RANK: usize = 5;
const BREED: usize = 6;
const COPY: usize = 7;
const TREE_E: usize = 8;
const PICK: usize = 9;
const BOUNDS: usize = 10;
/// Chunks of trial one frame may run at most.
const BUDGET: u32 = 2;

impl Compute for Walkers {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let state = compute::storage(gpu, "evolution state", END as usize);
        let metrics = compute::storage(gpu, "evolution metrics", 8);
        let src = format!("{}{}", common(), include_str!("s07_walk.wgsl"));
        let mut pipes = Vec::new();
        for e in ENTRIES {
            let p = compute::pipeline(gpu, "ki evolution", &src, e);
            let g = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ki evolution"),
                layout: &p.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: state.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: metrics.as_entire_binding() },
                ],
            });
            pipes.push((p, g));
        }
        self.res = Some(Res { state, metrics, pipes });
        self.fresh = true;
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        let run = |enc: &mut wgpu::CommandEncoder, i: usize, n: u32| {
            if let Some((p, g)) = r.pipes.get(i) {
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("ki evolution"), timestamp_writes: None });
                pass.set_pipeline(p);
                pass.set_bind_group(0, g, &[]);
                pass.dispatch_workgroups(n, 1, 1);
            }
        };
        let pl = plan(len);
        if self.fresh || t < self.last {
            gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&[0.0f32; 64]));
            // the founders, tried and shown
            run(encoder, INIT, P.div_ceil(64));
            run(encoder, BUILD_TRIAL, P.div_ceil(64));
            self.work = 0;
            self.gens = 0;
            self.shown = None;
            self.fresh = false;
        }
        self.last = t;
        // the act shown: the founders, then (once evolution is done) the champions
        let act = if pl.act(t) >= 1.0 && self.gens >= GMAX { 1 } else { 0 };
        if self.shown.is_none_or(|s| s.1 != act) {
            // pick: act 0 the founders, act 1 the champions
            gpu.queue.write_buffer(&r.state, 4 * (HDR + 17) as u64, bytemuck::cast_slice(&[act as f32]));
            run(encoder, PICK, ND * GENES as u32 / 64);
            run(encoder, BUILD_SHOW, ND.div_ceil(64));
            self.shown = Some((if act == 0 { 0.0 } else { t.max(pl.parade) }, act));
        }
        // evolution: trial chunks on the clock, a generation each four
        let want = pl.work(t).div_ceil(CHUNK) * CHUNK;
        let mut budget = BUDGET;
        while self.work < want && self.gens < GMAX && budget > 0 {
            run(encoder, SIM_TRIAL, P / 4);
            self.work += CHUNK;
            budget -= 1;
            if self.work % STEPS == 0 {
                run(encoder, RANK, 1);
                run(encoder, BREED, P / 64);
                run(encoder, COPY, P * GENES as u32 / 64);
                run(encoder, TREE_E, 1);
                run(encoder, BUILD_TRIAL, P.div_ceil(64));
                self.gens += 1;
            }
        }
        // the shown bodies walk at real speed
        let since = self.shown.map_or(0.0, |s| s.0);
        let target = ((t - since).max(0.0) / DT) as u32;
        let event = pulse(&pl, t, self.gens);
        let hdr = [target as f32, act as f32, self.gens as f32, event];
        gpu.queue.write_buffer(&r.state, 4 * (HDR + 16) as u64, bytemuck::cast_slice(&hdr));
        run(encoder, SIM_SHOW, ND / 4);
        run(encoder, BOUNDS, 1);
        let g = self.gens as usize;
        gpu.queue.write_buffer(&r.metrics, 8, bytemuck::cast_slice(&[g as f32, event]));
        gpu.queue.write_buffer(&r.metrics, 24, bytemuck::cast_slice(&[g as f32, pl.act(t)]));
    }

    fn state(&self) -> &wgpu::Buffer {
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

/// The walkers evolve on the GPU; the CPU Evolution above is the score's stand-in.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Walkers::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    use super::*;

    #[test]
    fn they_learn_to_walk_deterministically() {
        let len = 15.0;
        let mut a = Evolution::fresh();
        a.step_to(0.0, len);
        a.step_to(len, len);
        let end = a.metrics();
        assert_eq!(end.step, GMAX as f32);
        let first = a.best[0];
        assert!(end.extra[1] > first + 0.5, "the best walks {first} m in generation 1, {} m in {GMAX}", end.extra[1]);
        assert!(end.extra[1] > 1.0, "best walks {} m", end.extra[1]);
        // the survivors are kept, so the best never gets worse
        assert!(a.best.windows(2).all(|w| w[1] >= w[0] - 1e-4), "{:?}", a.best);
        let mut b = Evolution::fresh();
        b.step_to(0.0, len);
        b.step_to(6.3, len);
        b.step_to(len, len);
        assert_eq!(b.metrics(), end);
        b.step_to(1.0, len);
        let mut c = Evolution::fresh();
        c.step_to(0.0, len);
        c.step_to(1.0, len);
        assert_eq!(b.metrics(), c.metrics());
    }

    /// A body whose muscles are still holds its shape: the springs are stiff enough.
    #[test]
    fn a_still_body_stands() {
        let mut g = founder(3);
        for s in 0..NS {
            g[17 + s] = 0.0;
        }
        let mut b = Body::new(&g);
        let top = b.p[2][1];
        for _ in 0..STEPS {
            b.step(&g);
        }
        assert!(b.fitness().abs() < 0.15, "it slid {}", b.fitness());
        assert!(b.p[2][1] > top * 0.7 && b.p[2][1] > b.p[7][1], "it sagged {} -> {}", top, b.p[2][1]);
    }

    #[test]
    fn no_mass_has_more_springs_than_deg() {
        for m in 0..NM {
            let n = SPRINGS.iter().filter(|(a, b)| *a == m || *b == m).count();
            assert!(n <= DEG, "mass {m} has {n} springs");
        }
    }

    #[test]
    fn the_compute_shader_is_valid() {
        if let Err(e) = gpu::wgsl::check(&format!("{}{}", common(), include_str!("s07_walk.wgsl"))) {
            panic!("{e}");
        }
    }

    /// scene_07.wgsl reads the state at the offsets laid out here.
    #[test]
    fn the_scene_reads_the_layout() {
        let scene = include_str!("../scene_07.wgsl");
        for (k, v) in [("BODY", BODY), ("BS", BS), ("GEN", GEN), ("P", P), ("BEST", BEST), ("MEAN", MEAN), ("TREE", TREE), ("TCOUNT", TCOUNT), ("HDR", HDR)] {
            let line = format!("const K07_{k}: i32 = {v};");
            assert!(scene.contains(&line), "scene_07.wgsl lacks `{line}`");
        }
    }
}
