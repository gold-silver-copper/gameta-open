//! Scene 05 (faltung): the HP model of protein folding on the cubic
//! lattice: the 48-mer benchmark sequence 1 of Yue et al. (1995, ground
//! state -32), each non-bonded H-H contact worth -1. Metropolis Monte
//! Carlo with end, corner, crankshaft and pivot moves, annealed from a hot
//! random coil: the hydrophobic core collapses and the energy falls.

use super::s00::{pulse, Out, Run, Tick};
use super::{Metrics, Sim};
use seed::Rng;

const HP: &[u8] = b"HPHHPPHHHHPHHHPPHHPPHPHHHPHPHHPPHHPPPHPPPPPPPPHH";
const MOVES: usize = 180;
const T0: f32 = 2.0;
const T1: f32 = 0.12;

type P = [i32; 3];
const DIRS: [P; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

fn padd(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn psub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn d2(a: P, b: P) -> i32 {
    let d = psub(a, b);
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}
fn h(i: usize) -> bool {
    HP.get(i) == Some(&b'H')
}
/// The 24 rotations of the cube, as signed permutations of determinant 1.
fn rotations() -> Vec<([usize; 3], [i32; 3])> {
    let perms = [([0, 1, 2], 1), ([1, 2, 0], 1), ([2, 0, 1], 1), ([0, 2, 1], -1), ([2, 1, 0], -1), ([1, 0, 2], -1)];
    let mut out = Vec::new();
    for (p, sp) in perms {
        for s in 0..8 {
            let sg = [if s & 1 == 0 { 1 } else { -1 }, if s & 2 == 0 { 1 } else { -1 }, if s & 4 == 0 { 1 } else { -1 }];
            if sp * sg[0] * sg[1] * sg[2] == 1 && !(p == [0, 1, 2] && sg == [1, 1, 1]) {
                out.push((p, sg));
            }
        }
    }
    out
}

pub struct Fold {
    rng: Rng,
    p: Vec<P>,
    shown: Vec<[f32; 3]>,
    e: i32,
    best: i32,
    rot: Vec<([usize; 3], [i32; 3])>,
    temp: f32,
    accepted: u32,
    last: f32,
}

impl Fold {
    fn energy(p: &[P]) -> i32 {
        let mut e = 0;
        for (i, a) in p.iter().enumerate() {
            if !h(i) { continue; }
            for (j, b) in p.iter().enumerate().skip(i + 2) {
                if h(j) && d2(*a, *b) == 1 { e -= 1; }
            }
        }
        e
    }
    fn free(p: &[P], q: P, skip: &[usize]) -> bool {
        p.iter().enumerate().all(|(i, a)| skip.contains(&i) || *a != q)
    }
    fn get(&self, i: usize) -> P {
        self.p.get(i).copied().unwrap_or([0; 3])
    }
    /// A trial conformation, or None if the move is impossible here.
    fn trial(&mut self) -> Option<Vec<P>> {
        let n = self.p.len();
        let i = self.rng.below(n);
        let mut q = self.p.clone();
        let kind = self.rng.below(10);
        if kind == 0 && i > 0 && i + 1 < n {
            // pivot the tail after i round bead i
            let (perm, sg) = *self.rng.pick(&self.rot)?;
            let c = self.get(i);
            for x in q.iter_mut().skip(i + 1) {
                let d = psub(*x, c);
                let r = [
                    d.get(perm[0]).copied().unwrap_or(0) * sg[0],
                    d.get(perm[1]).copied().unwrap_or(0) * sg[1],
                    d.get(perm[2]).copied().unwrap_or(0) * sg[2],
                ];
                *x = padd(c, r);
            }
            let ok = q.iter().enumerate().all(|(a, x)| q.iter().skip(a + 1).all(|y| x != y));
            return ok.then_some(q);
        }
        if i == 0 || i + 1 == n {
            let nb = if i == 0 { self.get(1) } else { self.get(n - 2) };
            let to = padd(nb, *self.rng.pick(&DIRS)?);
            if !Fold::free(&self.p, to, &[i]) { return None; }
            if let Some(x) = q.get_mut(i) { *x = to; }
            return Some(q);
        }
        let (a, c) = (self.get(i - 1), self.get(i + 1));
        if d2(a, c) == 2 {
            // corner flip
            let to = psub(padd(a, c), self.get(i));
            if !Fold::free(&self.p, to, &[i]) { return None; }
            if let Some(x) = q.get_mut(i) { *x = to; }
            return Some(q);
        }
        if i + 2 < n && d2(a, self.get(i + 2)) == 1 {
            // crankshaft of i, i+1 round the axis a - p[i+2]
            let v = *self.rng.pick(&DIRS)?;
            let axis = psub(self.get(i + 2), a);
            if v[0] * axis[0] + v[1] * axis[1] + v[2] * axis[2] != 0 { return None; }
            let (u, w) = (padd(a, v), padd(self.get(i + 2), v));
            if !Fold::free(&self.p, u, &[i, i + 1]) || !Fold::free(&self.p, w, &[i, i + 1]) { return None; }
            if let Some(x) = q.get_mut(i) { *x = u; }
            if let Some(x) = q.get_mut(i + 1) { *x = w; }
            return Some(q);
        }
        None
    }
    fn contacts(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (i, a) in self.p.iter().enumerate() {
            for (j, b) in self.p.iter().enumerate().skip(i + 2) {
                if h(i) && h(j) && d2(*a, *b) == 1 { out.push((i, j)); }
            }
        }
        out
    }
}

impl Tick for Fold {
    const DT: f32 = 1.0 / 60.0;
    fn fresh() -> Self {
        let mut rng = Rng::new(0xB10_05);
        // a random self-avoiding walk, regrown until it fits
        let mut p = vec![[0; 3]];
        while p.len() < HP.len() {
            let last = p.last().copied().unwrap_or([0; 3]);
            let opts: Vec<P> = DIRS.iter().map(|d| padd(last, *d)).filter(|q| !p.contains(q)).collect();
            match rng.pick(&opts) {
                Some(q) => p.push(*q),
                None => p.truncate(1),
            }
        }
        let e = Fold::energy(&p);
        let shown = p.iter().map(|x| x.map(|v| v as f32)).collect();
        Fold { rng, p, shown, e, best: e, rot: rotations(), temp: T0, accepted: 0, last: -1.0 }
    }
    fn tick(&mut self, now: f32, len: f32) {
        let f = (now / (0.85 * len.max(1.0))).min(1.0);
        self.temp = T0 * (T1 / T0).powf(f);
        for _ in 0..MOVES {
            let Some(q) = self.trial() else { continue };
            let e = Fold::energy(&q);
            if e <= self.e || self.rng.unit() < (-((e - self.e) as f32) / self.temp).exp() {
                self.p = q;
                self.e = e;
                self.accepted += 1;
                if e < self.best {
                    self.best = e;
                    self.last = now;
                }
            }
        }
        // what is shown: centred, and easing toward the lattice
        let n = self.p.len() as f32;
        let c = self.p.iter().fold([0.0f32; 3], |s, x| [s[0] + x[0] as f32 / n, s[1] + x[1] as f32 / n, s[2] + x[2] as f32 / n]);
        for (s, x) in self.shown.iter_mut().zip(&self.p) {
            for k in 0..3 {
                if let (Some(sv), Some(xv), Some(cv)) = (s.get_mut(k), x.get(k), c.get(k)) {
                    *sv += (*xv as f32 - cv - *sv) * 0.25;
                }
            }
        }
    }
    fn draw(&self, o: &mut Out) {
        o.push(self.p.len() as f32);
        let cs = self.contacts();
        o.push(cs.len() as f32);
        o.at(4);
        for (i, s) in self.shown.iter().enumerate() {
            o.v3(*s);
            o.push(if h(i) { 1.0 } else { 0.0 });
        }
        o.at(400);
        for (a, b) in cs.iter().take(60) {
            o.push(*a as f32);
            o.push(*b as f32);
        }
    }
    fn metrics(&self, now: f32) -> Metrics {
        Metrics { loss: (self.e + 32) as f32 / 32.0, accuracy: -self.e as f32 / 32.0, step: -self.best as f32, event: pulse(now, self.last), extra: [self.temp, self.e as f32, self.best as f32, self.accepted as f32] }
    }
}

pub fn new() -> Box<dyn Sim> {
    Box::new(Run::<Fold>::new())
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_folds_downhill() {
        assert_eq!(super::HP.len(), 48);
        let (a, b) = super::super::s00::check::<super::Fold>(20.0);
        assert!(b.extra[1] <= -18.0, "energy {}", b.extra[1]);
        assert!(b.loss < a.loss);
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
