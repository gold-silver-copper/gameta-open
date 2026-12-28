//! Scratch: a bell as two filters (today) and as a row of sections, in turn.
use std::{hint::black_box, time::Instant};
const N: usize = 44_100;
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let ((a8, _), (b8, _)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    let mut lanes = [0.0f32; 8];
    for (x, y) in a8.iter().zip(b8) {
        for ((lane, x), y) in lanes.iter_mut().zip(x).zip(y) {
            *lane += x * y;
        }
    }
    lanes.iter().sum()
}
struct Row {
    k: Vec<f32>,
    rub: Vec<f32>,
    out: Vec<f32>,
    back: Vec<f32>,
    w: Vec<f32>,
    hollow: Vec<f32>,
    slot: usize,
    open: f32,
}
impl Row {
    fn new(n: usize, body: usize) -> Row {
        let k = (0..n).map(|j| -0.02 - 0.1 * (j as f32 / n as f32).powi(4));
        Row {
            k: k.collect(),
            rub: vec![0.9995; n],
            out: vec![0.0; n],
            back: vec![0.0; n],
            w: vec![0.0; n],
            hollow: vec![0.0; body],
            slot: 0,
            open: 0.0,
        }
    }
    #[inline(never)]
    fn run(&mut self, x: f32) -> (f32, f32) {
        let n = self.out.len();
        self.out[0] = x;
        for (((w, k), f), b) in self
            .w
            .iter_mut()
            .zip(&self.k)
            .zip(&self.out)
            .zip(&self.back)
        {
            *w = k * (f - b);
        }
        if let Some(h) = self.hollow.get_mut(self.slot) {
            let (f, b, from) = (self.out[n / 2], self.back[n / 2], 0.6 * *h);
            let shared = 0.8 * f + 0.8 * b + 0.4 * from;
            self.w[n / 2] = shared - f - b;
            *h = shared - from;
            self.slot = (self.slot + 1) % self.hollow.len();
        }
        let sent = self.back[0] + self.w[0];
        let last = (self.out[n - 1] + self.w[n - 1]) * self.rub[n - 1];
        self.out.copy_within(0..n - 1, 1);
        self.back.copy_within(1..n, 0);
        for ((f, w), r) in self.out[1..].iter_mut().zip(&self.w).zip(&self.rub) {
            *f = (*f + w) * r;
        }
        for ((b, w), r) in self.back[..n - 1]
            .iter_mut()
            .zip(&self.w[1..])
            .zip(&self.rub)
        {
            *b = (*b + w) * r;
        }
        self.open += 0.6 * (last - self.open);
        self.back[n - 1] = -self.open;
        (sent, last - self.open)
    }
}
#[inline(never)]
fn filters(h: &[Vec<f32>; 2], x: &[f32], rings: &mut [Vec<f32>; 2], at: usize, n: usize) -> f32 {
    let len = rings[0].len() / 2;
    let mut y = 0.0;
    for (h, r) in h.iter().zip(rings) {
        let i = at % len;
        (r[i], r[i + len]) = (x[at], x[at]);
        y += dot(&r[i + len + 1 - n..=i + len], h);
    }
    y
}
fn main() {
    let x: Vec<f32> = (0..N)
        .map(|i| ((i * 7919) % 1013) as f32 / 1013.0 - 0.5)
        .collect();
    for (name, n, open, shut, body) in [
        ("trumpet", 71, 332, 699, 26),
        ("trombone", 90, 390, 776, 47),
        ("horn", 109, 448, 853, 66),
        ("tuba", 109, 448, 853, 83),
    ] {
        for (how, taps, body) in [("open", open, 0), ("muted", shut, body)] {
            let h = [vec![0.001; taps], vec![0.002; taps]];
            let mut both = Vec::new();
            for _ in 0..61 {
                let mut rings = [vec![0.0; 2 * shut], vec![0.0; 2 * shut]];
                let t = Instant::now();
                for at in 0..N {
                    black_box(filters(&h, &x, &mut rings, at, taps));
                }
                let a = t.elapsed().as_secs_f64();
                let mut row = Row::new(n, body);
                let t = Instant::now();
                for x in &x {
                    black_box(row.run(*x));
                }
                both.push((a, t.elapsed().as_secs_f64()));
            }
            let mid = |f: fn(&(f64, f64)) -> f64| {
                let mut v: Vec<f64> = both.iter().map(f).collect();
                v.sort_by(f64::total_cmp);
                100.0 * v[v.len() / 2]
            };
            println!(
                "BELL {name:<9}{how:<6} two filters {:.3} % of a core, a row {:.3} %",
                mid(|b| b.0),
                mid(|b| b.1)
            );
        }
    }
    for (name, patch, n) in [
        ("trumpet", dsp::BrassPatch::TRUMPET, 66.0f32),
        ("horn", dsp::BrassPatch::HORN, 60.0),
    ] {
        for mute in [0.0, 1.0] {
            let mut b = dsp::Brass::new(44_100.0, patch, 7);
            b.turn(dsp::BrassTurns {
                mute,
                ..Default::default()
            });
            (0..9000).for_each(|_| {
                black_box(b.run());
            });
            b.play(
                dsp::Breath::Long,
                440.0 * 2f32.powf((n - 69.0) / 12.0),
                0.7,
                100_000_000,
            );
            (0..9000).for_each(|_| {
                black_box(b.run());
            });
            let mut v: Vec<f64> = (0..31)
                .map(|_| {
                    let t = Instant::now();
                    (0..N).for_each(|_| {
                        black_box(b.run());
                    });
                    t.elapsed().as_secs_f64()
                })
                .collect();
            v.sort_by(f64::total_cmp);
            println!(
                "BELL whole {name} mute {mute}: {:.3} % of a core",
                100.0 * v[15]
            );
        }
    }
}
