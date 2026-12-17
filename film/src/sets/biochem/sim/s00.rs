//! Scene 00 (titel): free nucleotides diffuse (Brownian motion, the
//! Einstein-Smoluchowski step sqrt(2 D dt)) until one meets the growing
//! strand's free 3' end within the capture radius: then a phosphodiester
//! bond joins it and the strand is one longer (diffusion-limited
//! polymerisation). Also the set's shared pieces: the fixed-step runner,
//! the data writer, the real sequence and the genetic code.

use super::{Metrics, Sim};
use seed::Rng;

// ---------- shared by the set ----------

/// The coding sequence of human preproinsulin (INS, 333 nt with the stop).
pub const SEQ: &[u8] = b"ATGGCCCTGTGGATGCGCCTCCTGCCCCTGCTGGCGCTGCTGGCCCTCTGGGGACCTGACCCAGCCGCAGCCTTTGTGAACCAACACCTGTGCGGCTCACACCTGGTGGAAGCTCTCTACCTAGTGTGCGGGGAACGAGGCTTCTTCTACACACCCAAGACCCGCCGGGAGGCAGAGGACCTGCAGGTGGGGCAGGTGGAGCTGGGCGGGGGCCCTGGTGCAGGCAGCCTGCAGCCCTTGGCCCTGGAGGGGTCCCTGCAGAAGCGTGGCATTGTGGAACAATGCTGTACCAGCATCTGCTCCCTCTACCAGCTGGAGAACTACTGCAACTAG";

/// A base as a number: A 0, C 1, G 2, T (or U) 3.
pub fn base(c: u8) -> u8 {
    match c {
        b'A' => 0,
        b'C' => 1,
        b'G' => 2,
        _ => 3,
    }
}
/// The base of the sequence at `i` (wrapping), as a number.
pub fn seq(i: usize) -> u8 {
    SEQ.get(i % SEQ.len()).map_or(0, |&c| base(c))
}
/// Watson-Crick: A-T, C-G.
pub fn comp(b: u8) -> u8 {
    3 - (b & 3)
}
/// The standard genetic code, codons in TCAG order.
const CODE: &[u8; 64] = b"FFLLSSSSYY**CC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG";
/// The amino acid (one letter, '*' for stop) of a codon of base numbers.
pub fn codon(a: u8, b: u8, c: u8) -> u8 {
    let t = |x: u8| [2usize, 1, 3, 0].get(x as usize & 3).copied().unwrap_or(0);
    CODE.get(16 * t(a) + 4 * t(b) + t(c)).copied().unwrap_or(b'*')
}
/// An amino acid's class for colour: 0 hydrophobic, 1 polar, 2 basic, 3 acidic, 4 G/P.
pub fn class(aa: u8) -> f32 {
    match aa {
        b'A' | b'V' | b'I' | b'L' | b'M' | b'F' | b'W' | b'C' => 0.0,
        b'K' | b'R' | b'H' => 2.0,
        b'D' | b'E' => 3.0,
        b'G' | b'P' => 4.0,
        _ => 1.0,
    }
}

/// A standard normal number (Box-Muller).
pub fn gauss(r: &mut Rng) -> f32 {
    let a = r.unit().max(1e-7);
    let b = r.unit();
    (-2.0 * a.ln()).sqrt() * (std::f32::consts::TAU * b).cos()
}

pub type V3 = [f32; 3];
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn mul(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}

/// Writes floats in order into the shader's data, dropping what overflows.
pub struct Out<'a> {
    buf: &'a mut [f32],
    pub n: usize,
}
impl Out<'_> {
    pub fn push(&mut self, v: f32) {
        if let Some(s) = self.buf.get_mut(self.n) {
            *s = if v.is_finite() { v } else { 0.0 };
        }
        self.n += 1;
    }
    pub fn v3(&mut self, v: V3) {
        v.iter().for_each(|&x| self.push(x));
    }
    /// Jumps to slot `i`.
    pub fn at(&mut self, i: usize) {
        self.n = i;
    }
}

/// A simulation advanced in fixed steps of DT seconds of film time.
pub trait Tick: Send + 'static {
    const DT: f32;
    fn fresh() -> Self;
    fn tick(&mut self, now: f32, len: f32);
    fn draw(&self, o: &mut Out);
    fn metrics(&self, now: f32) -> Metrics;
}

/// Runs a Tick as a Sim: deterministic, and a step back starts again.
pub struct Run<S> {
    pub s: S,
    pub now: f32,
    steps: u64,
}
impl<S: Tick> Run<S> {
    pub fn new() -> Run<S> {
        Run { s: S::fresh(), now: 0.0, steps: 0 }
    }
}
impl<S: Tick> Default for Run<S> {
    fn default() -> Self {
        Run::new()
    }
}
impl<S: Tick> Sim for Run<S> {
    fn step_to(&mut self, t: f32, len: f32) {
        if t + 1e-6 < self.now {
            *self = Run::new();
        }
        while (self.steps as f32 + 1.0) * S::DT <= t {
            self.steps += 1;
            self.now = self.steps as f32 * S::DT;
            self.s.tick(self.now, len);
        }
        self.now = self.now.max(t);
    }
    fn data(&self, out: &mut [f32]) {
        self.s.draw(&mut Out { buf: out, n: 0 });
    }
    fn metrics(&self) -> Metrics {
        self.s.metrics(self.now)
    }
}

/// A pulse falling from 1 after an event at `last` (negative: none yet).
pub fn pulse(now: f32, last: f32) -> f32 {
    if last < 0.0 { 0.0 } else { (-(now - last) * 5.0).exp() }
}

/// A bead chain (overdamped Langevin): bonds as stiff springs, a bending
/// stiffness, soft excluded volume, thermal kicks; bead 0 held at an anchor
/// and pushed out along `dir` (an exit tunnel). Used for RNA and protein.
#[derive(Clone)]
pub struct Chain {
    pub p: Vec<V3>,
    pub tag: Vec<f32>,
}
impl Chain {
    pub fn step(&mut self, r: &mut Rng, dt: f32, anchor: V3, dir: V3, bond: f32, kt: f32) {
        let n = self.p.len();
        let mut f = vec![[0.0f32; 3]; n];
        for i in 0..n {
            let Some(&pi) = self.p.get(i) else { continue };
            // the bond to the next
            if let Some(&pj) = self.p.get(i + 1) {
                let d = sub(pj, pi);
                let l = len(d).max(1e-4);
                let k = 60.0 * (l - bond) / l;
                if let Some(x) = f.get_mut(i) { *x = add(*x, mul(d, k)); }
                if let Some(x) = f.get_mut(i + 1) { *x = sub(*x, mul(d, k)); }
            }
            // bending: i+2 pulled straight from i
            if let Some(&pk) = self.p.get(i + 2) {
                let d = sub(pk, pi);
                let l = len(d).max(1e-4);
                let k = 4.0 * (l - 1.8 * bond).min(0.0) / l;
                if let Some(x) = f.get_mut(i) { *x = add(*x, mul(d, k)); }
                if let Some(x) = f.get_mut(i + 2) { *x = sub(*x, mul(d, k)); }
            }
            for j in i + 3..n {
                let Some(&pj) = self.p.get(j) else { continue };
                let d = sub(pj, pi);
                let l = len(d);
                let r0 = 1.1 * bond;
                if l < r0 && l > 1e-4 {
                    let k = -30.0 * (r0 - l) / l;
                    if let Some(x) = f.get_mut(i) { *x = add(*x, mul(d, k)); }
                    if let Some(x) = f.get_mut(j) { *x = sub(*x, mul(d, k)); }
                }
            }
        }
        let s = (2.0 * kt * dt).sqrt();
        for (i, (p, f)) in self.p.iter_mut().zip(&f).enumerate() {
            if i == 0 {
                *p = anchor;
                continue;
            }
            let push = if i < 3 { mul(dir, 8.0) } else { [0.0; 3] };
            let kick = [gauss(r) * s, gauss(r) * s, gauss(r) * s];
            *p = add(*p, add(mul(add(*f, push), dt), kick));
        }
    }
    /// A new bead at the anchor; the others move one bond out along `dir`.
    pub fn grow(&mut self, anchor: V3, dir: V3, bond: f32, tag: f32) {
        for p in self.p.iter_mut() {
            *p = add(*p, mul(dir, bond));
        }
        self.p.insert(0, anchor);
        self.tag.insert(0, tag);
    }
}

// ---------- scene 00 ----------

const N: usize = 56;
const D: f32 = 1.6;
const CAPTURE: f32 = 0.55;
const R: f32 = 4.2;

pub struct Assembly {
    rng: Rng,
    /// Position, base, and the strand slot (-1 free).
    pos: Vec<V3>,
    shown: Vec<V3>,
    base: Vec<f32>,
    slot: Vec<i32>,
    joined: usize,
    last: f32,
}

/// Where strand slot k sits: a single strand coiling as a right-handed helix.
fn slot_pos(k: usize) -> V3 {
    let a = k as f32 * 0.598;
    let y = (k as f32 - N as f32 * 0.5) * 0.16;
    [1.0 * a.cos(), y, 1.0 * a.sin()]
}

impl Tick for Assembly {
    const DT: f32 = 1.0 / 120.0;
    fn fresh() -> Self {
        let mut rng = Rng::new(0xB10_00);
        let mut pos = Vec::new();
        let mut base = Vec::new();
        while pos.len() < N {
            let p = [rng.bipolar() * R, rng.bipolar() * R, rng.bipolar() * R];
            if len(p) < R && len(p) > 1.6 {
                pos.push(p);
                base.push(rng.below(4) as f32);
            }
        }
        let mut slot = vec![-1; N];
        // the primer: one nucleotide already in place
        if let Some(s) = slot.get_mut(0) { *s = 0; }
        if let Some(p) = pos.get_mut(0) { *p = slot_pos(0); }
        let shown = pos.clone();
        Assembly { rng, pos, shown, base, slot, joined: 1, last: -1.0 }
    }
    fn tick(&mut self, now: f32, _len: f32) {
        let s = (2.0 * D * Self::DT).sqrt();
        let end = slot_pos(self.joined.saturating_sub(1));
        let next = slot_pos(self.joined);
        let mut bond = None;
        for (i, (p, sl)) in self.pos.iter_mut().zip(&self.slot).enumerate() {
            if *sl >= 0 {
                continue;
            }
            let q = add(*p, [gauss(&mut self.rng) * s, gauss(&mut self.rng) * s, gauss(&mut self.rng) * s]);
            // reflecting wall
            *p = if len(q) < R { q } else { *p };
            if bond.is_none() && (len(sub(*p, end)) < CAPTURE || len(sub(*p, next)) < CAPTURE) {
                bond = Some(i);
            }
        }
        if let Some(i) = bond.filter(|_| self.joined < N) {
            if let Some(sl) = self.slot.get_mut(i) { *sl = self.joined as i32; }
            if let Some(p) = self.pos.get_mut(i) { *p = next; }
            self.joined += 1;
            self.last = now;
        }
        // what is shown relaxes onto the true positions (a bound one swings in)
        for (sh, p) in self.shown.iter_mut().zip(&self.pos) {
            *sh = add(*sh, mul(sub(*p, *sh), 0.12));
        }
    }
    fn draw(&self, o: &mut Out) {
        for i in 0..N {
            o.v3(self.shown.get(i).copied().unwrap_or([0.0; 3]));
            o.push(self.base.get(i).copied().unwrap_or(0.0));
            o.push(self.slot.get(i).copied().unwrap_or(-1) as f32);
        }
        // the strand in order, for its backbone
        o.at(400);
        o.push(self.joined as f32);
        let mut order = vec![[0.0f32; 3]; self.joined];
        for (sh, sl) in self.shown.iter().zip(&self.slot) {
            if let Some(x) = usize::try_from(*sl).ok().and_then(|k| order.get_mut(k)) {
                *x = *sh;
            }
        }
        order.iter().for_each(|&p| o.v3(p));
    }
    fn metrics(&self, now: f32) -> Metrics {
        let f = self.joined as f32 / N as f32;
        Metrics { loss: 1.0 - f, accuracy: f, step: self.joined as f32, event: pulse(now, self.last), extra: [self.joined as f32, N as f32, 0.0, 0.0] }
    }
}

pub fn new() -> Box<dyn Sim> {
    Box::new(Run::<Assembly>::new())
}

/// For the set's tests: runs a Tick twice (straight and with a stop on
/// the way), checks they agree and the data is finite; returns the
/// metrics at the start and the end.
#[cfg(test)]
pub fn check<S: Tick>(len: f32) -> (Metrics, Metrics) {
    let mut a = Run::<S>::new();
    a.step_to(0.05, len);
    let first = a.metrics();
    a.step_to(len, len);
    let mut b = Run::<S>::new();
    b.step_to(len * 0.37, len);
    b.step_to(len, len);
    assert_eq!(a.metrics(), b.metrics());
    let mut d = vec![0.0; 16384];
    a.data(&mut d);
    assert!(d.iter().all(|x| x.is_finite()));
    let m = a.metrics();
    assert!(m.loss.is_finite() && m.accuracy.is_finite());
    eprintln!("start {first:?}\nend   {m:?}");
    (first, m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_translates_insulin() {
        let p: Vec<u8> = SEQ.chunks(3).map(|c| codon(base(c[0]), base(c[1]), base(c[2]))).collect();
        assert_eq!(&p[..], &b"MALWMRLLPLLALLALWGPDPAAAFVNQHLCGSHLVEALYLVCGERGFFYTPKTRREAEDLQVGQVELGGGPGAGSLQPLALEGSLQKRGIVEQCCTSICSLYQLENYCN*"[..]);
    }

    #[test]
    fn the_strand_grows_and_is_deterministic() {
        let mut a = Run::<Assembly>::new();
        let mut b = Run::<Assembly>::new();
        a.step_to(16.0, 16.0);
        b.step_to(3.0, 16.0);
        b.step_to(16.0, 16.0);
        eprintln!("joined {}", a.s.joined);
        assert!(a.s.joined > N / 3);
        assert_eq!(a.metrics(), b.metrics());
        let mut d = vec![0.0; 1024];
        a.data(&mut d);
        assert!(d.iter().all(|x| x.is_finite()));
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
