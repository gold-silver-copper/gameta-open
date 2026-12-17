//! Scene 08 (hilbert): Hilbert's curve (1891), a line that fills a square.
//! The square's curve iterates from order 1 to 9, each order drawn along
//! its own length over the last (its 4^n cells visited in turn); then the
//! three-dimensional curve fills a cube, orders 1 to 4 (8^n cells), by
//! Skilling's transpose of the index into axes.
//!
//! data: [order (2D), progress of its drawing 0..1, 3D mix 0..1, 3D order,
//! previous 3D order (0 none), progress of the 3D drawing, event, 0] at 0;
//! the 3D order's cells in curve order (x + y n + z n n) from 16 and each
//! cell's index along the curve from 16 + 4096; the previous 3D order's
//! the same at 8208 and 8720.
//! metrics: loss the farthest any point of the square (cube) lies from the
//! curve (half a cell's diagonal), accuracy how far the construction has
//! come, step the cells visited, event a pulse at each new order, extra
//! [order, dimension, the curve's length, progress].

/// Order 1..=9 of the square's curve, and the 3D curve's orders 1..=4.
const MAX2: u32 = 9;
const MAX3: u32 = 4;
/// The 2D part takes this share of the shot, the cube the rest.
const SPLIT: f32 = 0.6;
pub const CUR: usize = 16;
pub const PREV: usize = 8208;

/// Cell `d` of the order-`n` Hilbert curve on the 2^n square.
pub fn d2xy(n: u32, d: u32) -> (u32, u32) {
    let (mut x, mut y, mut t) = (0u32, 0u32, d);
    let mut s = 1u32;
    while s < (1 << n) {
        let rx = 1 & (t / 2);
        let ry = 1 & (t ^ rx);
        if ry == 0 {
            if rx == 1 {
                x = s - 1 - x;
                y = s - 1 - y;
            }
            std::mem::swap(&mut x, &mut y);
        }
        x += s * rx;
        y += s * ry;
        t /= 4;
        s *= 2;
    }
    (x, y)
}

/// Cell `d` of the order-`b` 3D Hilbert curve (Skilling 2004: the index's
/// bits dealt into three transposed words, then Gray-decoded into axes).
pub fn d2xyz(b: u32, d: u32) -> [u32; 3] {
    let mut x = [0u32; 3];
    for k in 0..b {
        for (i, xi) in x.iter_mut().enumerate() {
            let bit = (d >> (3 * b - 1 - (3 * k + i as u32))) & 1;
            *xi |= bit << (b - 1 - k);
        }
    }
    let top = 1u32 << b;
    let t = x[2] >> 1;
    x[2] ^= x[1];
    x[1] ^= x[0];
    x[0] ^= t;
    let mut q = 2;
    while q != top {
        let p = q - 1;
        for i in (0..3).rev() {
            let xi = x.get(i).copied().unwrap_or(0);
            if xi & q != 0 {
                x[0] ^= p;
            } else {
                let t = (x[0] ^ xi) & p;
                x[0] ^= t;
                if let Some(slot) = x.get_mut(i) {
                    *slot ^= t;
                }
            }
        }
        q <<= 1;
    }
    x
}

/// The order-`n` 3D curve: its cells in order (packed) and each cell's index.
fn tables(n: u32) -> (Vec<f32>, Vec<f32>) {
    let m = 1u32 << n;
    let cells = m * m * m;
    let mut order = vec![0.0; cells as usize];
    let mut index = vec![0.0; cells as usize];
    for d in 0..cells {
        let [x, y, z] = d2xyz(n, d);
        let c = (x + y * m + z * m * m) as usize;
        if let Some(o) = order.get_mut(d as usize) {
            *o = c as f32;
        }
        if let Some(i) = index.get_mut(c) {
            *i = d as f32;
        }
    }
    (order, index)
}

/// Where the shot is: the 2D order and its drawing's progress, the 3D
/// order and its progress, and the mix between them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stage {
    o2: u32,
    p2: f32,
    o3: u32,
    p3: f32,
    mix: f32,
}

fn stage(t: f32, len: f32) -> Stage {
    let len = len.max(4.0);
    let a = (t / (len * SPLIT)).clamp(0.0, 1.0);
    // Orders 1..9 in equal parts of the 2D share; each draws itself in
    // its first 70%.
    let f = a * MAX2 as f32;
    let o2 = (f.floor() as u32 + 1).min(MAX2);
    let p2 = ((f - (o2 - 1) as f32) / 0.7).clamp(0.0, 1.0);
    let b = ((t - len * SPLIT) / (len * (1.0 - SPLIT) - 1.0)).clamp(0.0, 1.0);
    // The cube's orders take longer the finer they are: 1, 1, 2, 3 parts.
    let parts = [1.0, 1.0, 2.0, 3.0];
    let total: f32 = parts.iter().sum();
    let mut acc = 0.0;
    let (mut o3, mut p3) = (1, 0.0);
    for (i, w) in parts.iter().enumerate() {
        let s0 = acc / total;
        let s1 = (acc + w) / total;
        if b >= s0 {
            o3 = i as u32 + 1;
            p3 = ((b - s0) / (s1 - s0) / 0.85).clamp(0.0, 1.0);
        }
        acc += w;
    }
    let mix = ((t - len * SPLIT) / 1.0).clamp(0.0, 1.0);
    Stage { o2, p2, o3: o3.min(MAX3), p3, mix }
}

pub struct Hilbert {
    st: Stage,
    cur: (u32, Vec<f32>, Vec<f32>),
    prev: (u32, Vec<f32>, Vec<f32>),
    since: f32,
    t: f32,
}

impl Hilbert {
    fn fresh() -> Hilbert {
        let (o, i) = tables(1);
        Hilbert { st: stage(0.0, 20.0), cur: (1, o, i), prev: (0, Vec::new(), Vec::new()), since: 0.0, t: 0.0 }
    }

    fn order(&self) -> u32 {
        if self.st.mix > 0.5 { self.st.o3 } else { self.st.o2 }
    }

    fn dim(&self) -> u32 {
        if self.st.mix > 0.5 { 3 } else { 2 }
    }
}

impl super::Sim for Hilbert {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Hilbert::fresh();
        }
        let before = (self.order(), self.dim());
        self.st = stage(t, len);
        if self.st.o3 != self.cur.0 {
            let (o, i) = tables(self.st.o3);
            let old = std::mem::replace(&mut self.cur, (self.st.o3, o, i));
            self.prev = if old.0 <= 3 { old } else { (0, Vec::new(), Vec::new()) };
        }
        if (self.order(), self.dim()) != before {
            self.since = t;
        }
        self.t = t;
    }

    fn data(&self, out: &mut [f32]) {
        let ev = self.metrics().event;
        let head = [self.st.o2 as f32, self.st.p2, self.st.mix, self.cur.0 as f32, self.prev.0 as f32, self.st.p3, ev, 0.0];
        let put = |out: &mut [f32], at: usize, v: &[f32]| {
            if let Some(s) = out.get_mut(at..at + v.len()) {
                s.copy_from_slice(v);
            }
        };
        put(out, 0, &head);
        put(out, CUR, &self.cur.1);
        put(out, CUR + 4096, &self.cur.2);
        put(out, PREV, &self.prev.1);
        put(out, PREV + 512, &self.prev.2);
    }

    fn metrics(&self) -> super::Metrics {
        let (n, dim) = (self.order(), self.dim());
        let side = (1u32 << n) as f32;
        let cells = side.powi(dim as i32);
        let p = if dim == 2 { self.st.p2 } else { self.st.p3 };
        // The farthest point from the curve: half a cell's diagonal.
        let gap = (dim as f32).sqrt() * 0.5 / side;
        let total = (MAX2 + MAX3) as f32;
        let done = if dim == 2 { (n - 1) as f32 + p } else { MAX2 as f32 + (n - 1) as f32 + p };
        super::Metrics {
            loss: gap,
            accuracy: (done / total).clamp(0.0, 1.0),
            step: (cells * p).floor(),
            event: (1.0 - (self.t - self.since) * 2.0).max(0.0),
            extra: [n as f32, dim as f32, (cells - 1.0) / side, p],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Hilbert::fresh())
}

/// This scene runs on the CPU only (no GPU Compute).
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_curves_visit_every_cell_by_unit_steps() {
        // 2D, order 5: a bijection onto the square, each step one cell.
        let n = 5;
        let mut seen = vec![false; 1 << (2 * n)];
        let mut last = super::d2xy(n, 0);
        for d in 0..1u32 << (2 * n) {
            let (x, y) = super::d2xy(n, d);
            seen[(x + (y << n)) as usize] = true;
            if d > 0 {
                assert_eq!(x.abs_diff(last.0) + y.abs_diff(last.1), 1, "2D step {d}");
            }
            last = (x, y);
        }
        assert!(seen.iter().all(|s| *s));
        // 3D, order 3: the same in the cube, starting and ending on one face.
        let b = 3;
        let mut seen = vec![false; 1 << (3 * b)];
        let mut last = super::d2xyz(b, 0);
        for d in 0..1u32 << (3 * b) {
            let p = super::d2xyz(b, d);
            seen[(p[0] + (p[1] << b) + (p[2] << (2 * b))) as usize] = true;
            if d > 0 {
                let s: u32 = p.iter().zip(last).map(|(a, b)| a.abs_diff(b)).sum();
                assert_eq!(s, 1, "3D step {d}");
            }
            last = p;
        }
        assert!(seen.iter().all(|s| *s));
    }

    #[test]
    fn the_construction_advances_deterministically() {
        let mut a = super::Hilbert::fresh();
        a.step_to(0.5, 20.0);
        let early = a.metrics();
        a.step_to(19.5, 20.0);
        let late = a.metrics();
        assert!(late.accuracy > early.accuracy && late.loss < early.loss, "{early:?} {late:?}");
        assert_eq!(late.extra[1], 3.0);
        let mut b = super::Hilbert::fresh();
        b.step_to(7.0, 20.0);
        b.step_to(19.5, 20.0);
        assert_eq!(b.metrics(), late);
        let mut out = vec![0.0; 16384];
        b.data(&mut out);
        assert_eq!(out[3], 4.0);
    }
}
