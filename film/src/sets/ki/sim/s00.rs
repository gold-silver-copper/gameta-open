//! Scene 00 (titel): from a living neuron to an artificial one.
//!
//! First a biological neuron. Its dendrites grow by space colonisation
//! (Runions et al. 2007): thousands of attraction points (where synapses
//! wait) fill the space beside the soma; each iteration every point pulls
//! the dendrite node nearest it, every pulled node grows one step toward
//! the mean of its pulls, and points a branch has reached are used up. The
//! branches' radii follow the pipe model (a parent's r^2.5 is its children's
//! sum). The grown tree is the cable: one FitzHugh-Nagumo compartment per
//! node, coupled to its parent and children by the conductance of the
//! segment between them (weighted by its radius), so a thick trunk fires
//! only when its twigs drive it together. Volleys of synapses strike the
//! tips; the potentials run in and meet, the two small volleys die out on
//! the way, and when the full one arrives the soma fires an action
//! potential down the axon. Then the neuron becomes the
//! artificial one: five inputs (four features and a bias), weighted,
//! summed, squashed by the sigmoid, learning a logistic regression one
//! point a quarter second.
//!
//! The GPU draws the tree: every segment and attraction point is splatted
//! into a 1280x720 picture from the camera (`camera`), which the scene's
//! vol_00 shows (gstate: the camera at 0, the picture from IMG).

use std::sync::OnceLock;

use seed::Rng;

type V3 = [f32; 3];

/// Primary dendrites (the artificial neuron's inputs).
pub const BRANCHES: usize = 5;
/// Space colonisation: attraction points, their reach and kill distance,
/// the growth step, the most iterations and nodes.
const ATT: usize = 6000;
const REACH: f32 = 0.55;
const KILL: f32 = 0.075;
const STEP: f32 = 0.055;
const ITERS: u32 = 140;
const MAX_NODES: usize = 12000;
/// The thinnest twig's radius and the pipe model's exponent.
const TWIG: f32 = 0.0045;
const PIPE: f32 = 2.5;
/// The axon's compartments (a node of Ranvier every four).
const AXON: usize = 48;
/// Cable time units a second of film, and substeps per unit.
const SPEED: f32 = 40.0;
const SUB: usize = 10;
/// The shot, as fractions: the growth ends, the morph (the shader's too:
/// scene_00.wgsl k00_m), the learning starts.
pub const GROW_END: f32 = 0.3;
pub const MORPH: (f32, f32) = (0.6, 0.72);
const LEARN: f32 = 0.72;
/// The volleys: when (a fraction of the shot), and what share of the tips
/// their synapses strike.
const VOLLEYS: [(f32, f32); 3] = [(0.31, 0.12), (0.355, 0.3), (0.395, 1.0)];
/// Learning updates a second, the rate, the points.
const RATE: f32 = 4.0;
const LR: f32 = 0.6;
const N: usize = 16;
const FEAT: usize = 4;

fn sigmoid(z: f32) -> f32 {
    1.0 / (1.0 + (-z).exp())
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-9);
    a.map(|v| v / l)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// A dendrite node: where it is, its parent (None: it leaves the soma),
/// its primary branch, the iteration it grew in, its radius, its path from
/// the soma (0..1 of its branch's longest).
#[derive(Clone, Copy, Debug)]
struct Node {
    p: V3,
    parent: Option<usize>,
    k: usize,
    birth: u32,
    r: f32,
    s: f32,
    tip: bool,
}

pub struct Tree {
    nodes: Vec<Node>,
    /// Attraction points and the iteration a branch reached them (-1: never).
    att: Vec<(V3, f32)>,
    /// Iterations the growth took.
    iters: u32,
    /// The cable: each compartment's neighbours and their coupling weights.
    adj: Vec<Vec<(usize, f32)>>,
}

/// The five primary dendrites leave the soma over its left side.
fn root_dir(k: usize) -> V3 {
    let a = std::f32::consts::PI * (0.6 + 0.8 * k as f32 / (BRANCHES - 1) as f32);
    let z = [0.35, -0.5, 0.15, 0.55, -0.3].get(k).copied().unwrap_or(0.0);
    norm([a.cos(), a.sin(), z])
}

fn colonise() -> Tree {
    let mut rng = Rng::new(1891);
    // The attraction points: a lopsided cloud beside the soma, denser near it.
    let mut att: Vec<(V3, f32)> = Vec::with_capacity(ATT);
    while att.len() < ATT {
        let p = [rng.range(-4.4, 0.9), rng.range(-2.6, 2.6), rng.range(-2.2, 2.2)];
        let e = ((p[0] + 1.6) / 2.6).powi(2) + (p[1] / 2.2).powi(2) + (p[2] / 1.9).powi(2);
        let r = dot(p, p).sqrt();
        if e < 1.0 && r > 0.6 && rng.unit() < 1.15 - 0.55 * e {
            att.push((p, -1.0));
        }
    }
    let mut nodes: Vec<Node> = (0..BRANCHES)
        .map(|k| Node { p: root_dir(k).map(|v| v * 0.4), parent: None, k, birth: 0, r: 0.0, s: 0.0, tip: false })
        .collect();
    let dist = |a: V3, b: V3| dot(sub(a, b), sub(a, b)).sqrt();
    // each point's nearest node and its distance
    let mut near: Vec<(usize, f32)> = att
        .iter()
        .map(|(a, _)| nodes.iter().enumerate().map(|(i, n)| (i, dist(*a, n.p))).fold((0, f32::MAX), |b, c| if c.1 < b.1 { c } else { b }))
        .collect();
    let mut iters = 0;
    for it in 1..=ITERS {
        for ((_, kill), (_, d)) in att.iter_mut().zip(&near) {
            if *kill < 0.0 && *d < KILL {
                *kill = it as f32 - 1.0;
            }
        }
        let mut pull = vec![([0.0f32; 3], 0u32); nodes.len()];
        for ((a, kill), (n, d)) in att.iter().zip(&near) {
            if *kill < 0.0 && *d < REACH {
                let (Some(node), Some(slot)) = (nodes.get(*n), pull.get_mut(*n)) else { continue };
                let dir = norm(sub(*a, node.p));
                for (s, v) in slot.0.iter_mut().zip(dir) {
                    *s += v;
                }
                slot.1 += 1;
            }
        }
        let first = nodes.len();
        for (i, (sum, count)) in pull.iter().enumerate() {
            if *count == 0 || dot(*sum, *sum).sqrt() < 0.2 * *count as f32 {
                continue;
            }
            let Some(parent) = nodes.get(i).copied() else { continue };
            // a little wander, as a growth cone does
            let d = norm([sum[0] / *count as f32 + rng.bipolar() * 0.18, sum[1] / *count as f32 + rng.bipolar() * 0.18, sum[2] / *count as f32 + rng.bipolar() * 0.18]);
            let p = [parent.p[0] + d[0] * STEP, parent.p[1] + d[1] * STEP, parent.p[2] + d[2] * STEP];
            nodes.push(Node { p, parent: Some(i), k: parent.k, birth: it, r: 0.0, s: 0.0, tip: false });
        }
        if nodes.len() == first {
            break;
        }
        iters = it;
        for ((a, kill), nd) in att.iter().zip(near.iter_mut()) {
            if *kill >= 0.0 {
                continue;
            }
            for (j, n) in nodes.iter().enumerate().skip(first) {
                let d = dist(*a, n.p);
                if d < nd.1 {
                    *nd = (j, d);
                }
            }
        }
        if nodes.len() >= MAX_NODES {
            break;
        }
    }
    // the pipe model, from the tips in; the path from the soma, out
    let mut acc = vec![0.0f32; nodes.len()];
    let mut kids = vec![0u32; nodes.len()];
    for i in (0..nodes.len()).rev() {
        let Some(n) = nodes.get(i).copied() else { continue };
        let a = acc.get(i).copied().unwrap_or(0.0);
        let r = if a > 0.0 { a.powf(1.0 / PIPE).max(TWIG).min(0.075) } else { TWIG };
        if let Some(p) = n.parent {
            if let Some(s) = acc.get_mut(p) {
                *s += r.powf(PIPE);
            }
            if let Some(c) = kids.get_mut(p) {
                *c += 1;
            }
        }
        if let Some(m) = nodes.get_mut(i) {
            m.r = r;
        }
    }
    let mut path = vec![0.0f32; nodes.len()];
    let mut far = [1e-6f32; BRANCHES];
    for i in 0..nodes.len() {
        let Some(n) = nodes.get(i).copied() else { continue };
        let pp = n.parent.map_or(0.4, |p| path.get(p).copied().unwrap_or(0.0) + STEP);
        if let Some(s) = path.get_mut(i) {
            *s = pp;
        }
        if let Some(f) = far.get_mut(n.k) {
            *f = f.max(pp);
        }
    }
    for ((n, pp), c) in nodes.iter_mut().zip(&path).zip(&kids) {
        n.s = pp / far.get(n.k).copied().unwrap_or(1.0);
        n.tip = *c == 0;
    }
    // The cable's links, by the radius of the segment between two
    // compartments (`couplings` makes them weights).
    let soma = nodes.len();
    let total = soma + 1 + AXON;
    let mut adj: Vec<Vec<(usize, f32)>> = vec![Vec::new(); total];
    let mut link = |a: usize, b: usize, g: f32, adj: &mut Vec<Vec<(usize, f32)>>| {
        if let Some(l) = adj.get_mut(a) {
            l.push((b, g));
        }
        if let Some(l) = adj.get_mut(b) {
            l.push((a, g));
        }
    };
    for (i, n) in nodes.iter().enumerate() {
        link(i, n.parent.unwrap_or(soma), n.r, &mut adj);
    }
    for i in soma..total - 1 {
        link(i, i + 1, 1.0, &mut adj);
    }
    Tree { nodes, att, iters, adj }
}

/// The cable's couplings from the links' radii: by the segment's
/// conductance (r^`exp`), each compartment's summing to one. The soma takes
/// each primary dendrite and the axon alike (it is big: one branch alone
/// barely moves it).
fn couplings(exp: f32) -> Vec<Vec<(usize, f32)>> {
    let soma = tree().nodes.len();
    let mut adj = tree().adj.clone();
    for (i, l) in adj.iter_mut().enumerate() {
        for (_, w) in l.iter_mut() {
            *w = if i == soma { 1.0 } else { w.powf(exp) };
        }
        let g: f32 = l.iter().map(|(_, g)| g).sum::<f32>().max(1e-12);
        for (_, w) in l.iter_mut() {
            *w /= g;
        }
    }
    adj
}

/// The couplings, made once.
fn wts() -> &'static Vec<Vec<(usize, f32)>> {
    static W: OnceLock<Vec<Vec<(usize, f32)>>> = OnceLock::new();
    W.get_or_init(|| couplings(EXP))
}

/// The tree, grown once (it is the same every time).
pub fn tree() -> &'static Tree {
    static TREE: OnceLock<Tree> = OnceLock::new();
    TREE.get_or_init(colonise)
}

/// How far the growth has come at `u` (iterations, fractional).
pub fn grown(u: f32) -> f32 {
    smooth(0.0, GROW_END, u).powf(0.85) * tree().iters as f32
}

fn hash(i: usize, salt: u64) -> f32 {
    seed::unit(seed::mix(i as u64, salt))
}

pub struct Neuron {
    /// The cable: voltage and recovery per compartment (the tree's nodes,
    /// the soma, the axon).
    v: Vec<f32>,
    w: Vec<f32>,
    /// Cable time simulated (units), the axon's far end's last voltage.
    tau: f32,
    peak_end: f32,
    fired: u32,
    /// The artificial neuron: data, weights (four and the bias).
    pts: [[f32; FEAT + 1]; N],
    wt: [f32; FEAT + 1],
    done: u32,
    shown: usize,
    t: f32,
    len: f32,
    /// The last substep's voltages.
    prev: Vec<f32>,
}

/// The cable's couplings: the dendrites', the soma's, the axon's, and the
/// exponent of the radius their conductance goes by (r^2 for a uniform
/// cable; 0.5 here, so the thin twigs' spikes are not all lost where they
/// meet a trunk).
const GAIN: f32 = 2.0;
const SOMA_GAIN: f32 = 1.5;
const AXON_GAIN: f32 = 2.6;
const EXP: f32 = 0.5;

impl Neuron {
    fn fresh() -> Neuron {
        let mut rng = Rng::new(1700);
        let mut pts = [[0.0; FEAT + 1]; N];
        let truth = [1.2, -0.8, 0.6, -1.0];
        for p in pts.iter_mut() {
            let mut z = 0.0;
            for (f, t) in truth.iter().enumerate() {
                let x = rng.bipolar();
                if let Some(slot) = p.get_mut(f) {
                    *slot = x;
                }
                z += t * x;
            }
            p[FEAT] = if z + rng.bipolar() * 0.3 > 0.0 { 1.0 } else { 0.0 };
        }
        let n = tree().adj.len();
        Neuron {
            v: vec![-1.2; n],
            w: vec![-0.62; n],
            tau: 0.0,
            peak_end: -2.0,
            prev: vec![-1.2; n],
            fired: 0,
            pts,
            wt: [-0.9, 0.7, -0.5, 0.8, 0.3],
            done: 0,
            shown: 0,
            t: 0.0,
            len: 20.0,
        }
    }

    fn soma() -> usize {
        tree().nodes.len()
    }

    /// The cable on by `dt` units; `share` of the tips (0: none) take a
    /// synapse's current.
    fn cable(&mut self, dt: f32, share: f32) {
        let tr = tree();
        let soma = Self::soma();
        self.prev.copy_from_slice(&self.v);
        let v0 = &self.prev;
        for (i, ((v, w), adj)) in self.v.iter_mut().zip(self.w.iter_mut()).zip(wts()).enumerate() {
            let vi = *v;
            let lap: f32 = adj.iter().map(|&(j, g)| g * (v0.get(j).copied().unwrap_or(vi) - vi)).sum();
            // the soma is big: it takes many branches together to move it
            let couple = if i == soma { SOMA_GAIN } else if i > soma { AXON_GAIN } else { GAIN };
            let tip = tr.nodes.get(i).is_some_and(|n| n.tip) && hash(i, 77) < share;
            let input = if tip { 1.4 } else { 0.0 };
            let wi = *w;
            *v = vi + dt * (vi - vi * vi * vi / 3.0 - wi + input + couple * lap);
            *w = wi + dt * 0.08 * (vi + 0.7 - 0.8 * wi);
        }
        let end = self.v.last().copied().unwrap_or(-1.2);
        if end > 1.0 && self.peak_end <= 1.0 {
            self.fired += 1;
        }
        self.peak_end = end;
    }

    fn point(&self, i: usize) -> [f32; FEAT + 1] {
        self.pts.get(i).copied().unwrap_or([0.0; FEAT + 1])
    }

    fn z(&self, p: &[f32; FEAT + 1]) -> f32 {
        self.wt.iter().take(FEAT).zip(p).map(|(w, x)| w * x).sum::<f32>() + self.wt[FEAT]
    }

    fn update(&mut self) {
        let i = (self.done as usize * 5) % N;
        let p = self.point(i);
        let g = sigmoid(self.z(&p)) - p[FEAT];
        for (w, x) in self.wt.iter_mut().zip(p.iter().take(FEAT).chain(std::iter::once(&1.0))) {
            *w -= LR * g * x;
        }
        self.shown = i;
        self.done += 1;
    }

    fn loss(&self) -> f32 {
        self.pts
            .iter()
            .map(|p| {
                let y = sigmoid(self.z(p)).clamp(1e-5, 1.0 - 1e-5);
                -(p[FEAT] * y.ln() + (1.0 - p[FEAT]) * (1.0 - y).ln())
            })
            .sum::<f32>()
            / N as f32
    }

    fn accuracy(&self) -> f32 {
        self.pts.iter().filter(|p| (self.z(p) > 0.0) == (p[FEAT] > 0.5)).count() as f32 / N as f32
    }

    /// A compartment's voltage, 0 at rest to 1 at a spike's top.
    fn lit(v: f32) -> f32 {
        ((v + 1.2) / 3.2).clamp(0.0, 1.0)
    }

    fn soma_lit(&self) -> f32 {
        Self::lit(self.v.get(Self::soma()).copied().unwrap_or(-1.2))
    }
}

impl super::Sim for Neuron {
    fn step_to(&mut self, t: f32, len: f32) {
        let len = len.max(1.0);
        let learn_at = LEARN * len;
        let want_tau = t.max(0.0) * SPEED;
        let want = if t < learn_at { 0 } else { ((t - learn_at) * RATE) as u32 + 1 };
        if want_tau < self.tau || want < self.done || len != self.len {
            *self = Neuron::fresh();
            self.len = len;
        }
        let dt = 1.0 / SUB as f32;
        while self.tau + dt <= want_tau {
            let u = self.tau / SPEED / len;
            let share = VOLLEYS.iter().filter(|(at, _)| u >= *at && u < at + 0.25 / len).map(|(_, s)| *s).fold(0.0, f32::max);
            self.cable(dt, share);
            self.tau += dt;
        }
        while self.done < want {
            self.update();
        }
        self.t = t;
    }
    /// 0..5 the weights (four, bias); 5..9 the shown point's inputs; 9 its
    /// sum z; 10 σ(z); 11 its class; 12 the loss; 13 spikes down the axon;
    /// 14 updates made; 32 the soma, 33..81 the axon, each 0..1.
    fn data(&self, out: &mut [f32]) {
        let p = self.point(self.shown);
        let z = self.z(&p);
        let head = self.wt.iter().chain(p.iter().take(FEAT)).copied().chain([z, sigmoid(z), p[FEAT], self.loss(), self.fired as f32, self.done as f32]);
        for (o, v) in out.iter_mut().zip(head) {
            *o = v;
        }
        for (o, v) in out.iter_mut().skip(32).zip(self.v.iter().skip(Self::soma())) {
            *o = Self::lit(*v);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let learning = self.done > 0;
        let since = self.t - LEARN * self.len - (self.done.max(1) - 1) as f32 / RATE;
        let soma = self.soma_lit();
        let p = self.point(self.shown);
        super::Metrics {
            // before it learns, the "loss" is how far the soma is from firing
            loss: if learning { self.loss() } else { self.loss() * (1.0 - 0.5 * soma) },
            accuracy: self.accuracy(),
            step: self.done as f32 + self.fired as f32,
            event: if learning { (-since * 8.0).exp() } else { soma },
            extra: [self.wt[0], self.wt[1], soma, sigmoid(self.z(&p))],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Neuron::fresh())
}

/// The camera through the shot: eye, fov, at, and the focus's blur.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let u = (t / len.max(1.0)).clamp(0.0, 1.0);
    let mix3 = |a: V3, b: V3, k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
    // close on the soma as the first twigs leave it, pulling back round the
    // growing arbor
    let g = smooth(0.0, 0.32, u);
    let az = -0.25 - 1.15 * g;
    let rad = 1.9 + 4.0 * g.powf(0.8);
    let at0 = mix3([-0.05, 0.0, 0.0], [-1.25, 0.0, 0.0], g);
    let mut eye = [at0[0] + rad * az.sin() * -1.0, 0.18 + 1.6 * g - 0.6 * g * g, at0[2] + rad * az.cos()];
    let mut at = at0;
    // the volleys: low and close, the arbor converging on the soma
    let v = smooth(0.3, 0.4, u);
    eye = mix3(eye, [0.95, -0.35, 3.1], v);
    at = mix3(at, [-0.75, 0.05, 0.0], v);
    // the soma fires: along the axon with the spike
    let f = smooth(0.43, 0.5, u) * (1.0 - smooth(0.55, 0.62, u));
    let run = smooth(0.44, 0.56, u);
    eye = mix3(eye, [0.3 + 2.6 * run, 0.8, 2.7], f);
    at = mix3(at, [0.9 + 2.9 * run, 0.0, 0.0], f);
    // back for the morph, and a slow turn while it learns, closing on the title
    let b = smooth(0.54, 0.66, u);
    let a = (u - 0.8) * 0.7;
    let r = 5.6 - 0.7 * smooth(0.7, 1.0, u);
    eye = mix3(eye, [r * a.sin() - 0.3, 0.55 + 0.25 * smooth(0.75, 1.0, u), r * a.cos()], b);
    at = mix3(at, [-0.3, 0.12, 0.0], b);
    // a macro's shallow focus on the soma at first; the title's at the end
    let blur = (0.6 * (1.0 - smooth(0.03, 0.14, u))).max(0.35 * smooth(0.84, 0.95, u));
    [eye[0], eye[1], eye[2], 1.0, at[0], at[1], at[2], blur]
}

// ---------- the GPU: the tree splatted into the picture ----------

use crate::sets::ki::compute::{self, Compute};

/// gstate: the camera (8 floats), then the picture, 3 u32 a pixel.
pub const IMG: u32 = 64;
pub const PW: u32 = 1280;
pub const PH: u32 = 720;
/// Threads a segment.
const PARTS: u32 = 4;
const SPLAT: &str = include_str!("s00_splat.wgsl");

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    volt: wgpu::Buffer,
    par: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

#[derive(Default)]
pub struct Arbor {
    res: Option<Res>,
    sim: Option<Neuron>,
}

impl Compute for Arbor {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let tr = tree();
        // the segments: (node, r), (parent's point, birth), (branch, s, parent's s, tip)
        let mut segs: Vec<f32> = Vec::with_capacity(tr.nodes.len() * 12);
        for n in &tr.nodes {
            let (pp, ps) = n.parent.and_then(|p| tr.nodes.get(p)).map_or(([n.p[0] * 0.9, n.p[1] * 0.9, n.p[2] * 0.9], 0.0), |p| (p.p, p.s));
            segs.extend_from_slice(&[n.p[0], n.p[1], n.p[2], n.r, pp[0], pp[1], pp[2], n.birth as f32, n.k as f32, n.s, ps, if n.tip { 1.0 } else { 0.0 }]);
        }
        let att: Vec<f32> = tr.att.iter().flat_map(|(p, k)| [p[0], p[1], p[2], *k]).collect();
        let sb = compute::storage(gpu, "titel segments", segs.len());
        gpu.queue.write_buffer(&sb, 0, bytemuck::cast_slice(&segs));
        let ab = compute::storage(gpu, "titel attraction", att.len());
        gpu.queue.write_buffer(&ab, 0, bytemuck::cast_slice(&att));
        let volt = compute::storage(gpu, "titel voltage", tr.nodes.len());
        let par = compute::storage(gpu, "titel params", 32);
        let state = compute::storage(gpu, "titel state", (IMG + PW * PH * 3) as usize);
        let metrics = compute::storage(gpu, "titel metrics", 8);
        let src = format!("const NODES: u32 = {}u;\nconst ATTS: u32 = {}u;\nconst PARTS: u32 = {PARTS}u;\n{SPLAT}", tr.nodes.len(), tr.att.len());
        let mut pipes = Vec::new();
        for e in ["clear", "splat_seg", "splat_att"] {
            let p = compute::pipeline(gpu, "ki titel", &src, e);
            let bufs = [&sb, &volt, &state, &par, &ab];
            let entries: Vec<wgpu::BindGroupEntry> =
                bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
            let g = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("ki titel"), layout: &p.get_bind_group_layout(0), entries: &entries });
            pipes.push((p, g));
        }
        self.res = Some(Res { state, metrics, volt, par, pipes });
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(r) = &self.res else { return };
        let sim = self.sim.get_or_insert_with(Neuron::fresh);
        super::Sim::step_to(sim, t, len);
        let tr = tree();
        let volt: Vec<f32> = sim.v.iter().take(tr.nodes.len()).map(|v| Neuron::lit(*v)).collect();
        gpu.queue.write_buffer(&r.volt, 0, bytemuck::cast_slice(&volt));
        let u = (t / len.max(1.0)).clamp(0.0, 1.0);
        let cam = camera(t, len);
        let mut par = [0.0f32; 32];
        for (o, v) in par.iter_mut().zip(cam) {
            *o = v;
        }
        par[8] = grown(u);
        par[9] = smooth(MORPH.0, MORPH.1, u);
        par[10] = u;
        par[11] = t;
        for (o, w) in par.iter_mut().skip(12).zip(sim.wt) {
            *o = w;
        }
        par[17] = 1.0 - smooth(GROW_END - 0.02, GROW_END + 0.04, u);
        gpu.queue.write_buffer(&r.par, 0, bytemuck::cast_slice(&par));
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&cam));
        let m = super::Sim::metrics(sim);
        gpu.queue.write_buffer(&r.metrics, 0, bytemuck::cast_slice(&[m.loss, m.accuracy, m.step, m.event, m.extra[0], m.extra[1], m.extra[2], m.extra[3]]));
        let run = |enc: &mut wgpu::CommandEncoder, i: usize, n: u32| {
            if let Some((p, g)) = r.pipes.get(i) {
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("ki titel"), timestamp_writes: None });
                pass.set_pipeline(p);
                pass.set_bind_group(0, g, &[]);
                pass.dispatch_workgroups(n, 1, 1);
            }
        };
        run(encoder, 0, (PW * PH * 3).div_ceil(256));
        run(encoder, 1, (tr.nodes.len() as u32 * PARTS).div_ceil(64));
        run(encoder, 2, (tr.att.len() as u32).div_ceil(64));
    }

    fn state(&self) -> &wgpu::Buffer {
        // open() always runs before the frame binds this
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

/// The arbor is drawn on the GPU; the cable and the learning run on the CPU
/// (the same Neuron the score hears).
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Arbor::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn it_grows_fires_learns_and_is_deterministic() {
        let tr = super::tree();
        let tips = tr.nodes.iter().filter(|n| n.tip).count();
        let used = tr.att.iter().filter(|a| a.1 >= 0.0).count();
        eprintln!("titel: {} segments, {tips} tips, {used} of {} points reached in {} iterations", tr.nodes.len(), tr.att.len(), tr.iters);
        assert!(tr.nodes.len() >= 3000, "only {} segments", tr.nodes.len());
        let len = 16.0;
        let mut a = super::Neuron::fresh();
        let mut peak_soma = 0.0f32;
        let mut first = None;
        let mut t = 0.0;
        while t < 0.6 * len {
            a.step_to(t, len);
            let s = a.soma_lit();
            if s > 0.8 && first.is_none() {
                first = Some(t / len);
            }
            peak_soma = peak_soma.max(s);
            t += 0.02;
        }
        eprintln!("titel: soma peak {peak_soma} first at u {first:?}, spikes down the axon {}", a.fired);
        assert!(a.fired >= 1, "no action potential reached the axon's end");
        let start = a.loss();
        a.step_to(len, len);
        eprintln!("titel: loss {start} -> {} acc {}", a.loss(), a.accuracy());
        assert!(a.loss() < start * 0.7, "{start} -> {}", a.loss());
        assert!(a.accuracy() >= 0.8);
        assert!(used * 2 > tr.att.len());
        let mut b = super::Neuron::fresh();
        b.step_to(7.3, len);
        b.step_to(len, len);
        assert_eq!(a.metrics(), b.metrics());
        b.step_to(1.0, len);
        let mut c = super::Neuron::fresh();
        c.step_to(1.0, len);
        assert_eq!(b.metrics(), c.metrics());
    }
}
