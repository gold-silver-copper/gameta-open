//! Scene 02 (zerfall): radioactive decay, Monte Carlo. A grid of 1000
//! nuclei (40 x 25); in every step of 1/100 s each one still there decays
//! with the probability 1 - exp(-λ dt), λ = ln 2 / T½, T½ = 3 s, drawn
//! from a seeded generator. The count left is recorded every 1/8 s: it
//! halves every half-life, give or take the statistics.

use super::s00::{pulse, put, steps};
use seed::Rng;

pub const COLS: usize = 40;
pub const ROWS: usize = 25;
const N: usize = COLS * ROWS;
const DT: f32 = 0.01;
pub const HALF: f32 = 3.0;
const EVERY: u32 = 12; // record every 12 steps... 0.12 s
pub const HIST: usize = 200;

pub struct Zerfall {
    /// When each decayed (seconds), or None.
    at: Vec<Option<f32>>,
    rng: Rng,
    done: u32,
    left: usize,
    hist: Vec<f32>,
    last: f32,
}

impl Zerfall {
    fn fresh() -> Zerfall {
        Zerfall { at: vec![None; N], rng: Rng::new(1896), done: 0, left: N, hist: vec![1.0], last: -10.0 }
    }

    fn time(&self) -> f32 {
        self.done as f32 * DT
    }

    fn update(&mut self) {
        let p = 1.0 - (-std::f32::consts::LN_2 / HALF * DT).exp();
        let t = self.time() + DT;
        for a in self.at.iter_mut() {
            if a.is_none() && self.rng.unit() < p {
                *a = Some(t);
                self.left -= 1;
                self.last = t;
            }
        }
        self.done += 1;
        if self.done % EVERY == 0 && self.hist.len() < HIST {
            self.hist.push(self.left as f32 / N as f32);
        }
    }
}

impl super::Sim for Zerfall {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = steps(t, DT);
        if want < self.done {
            *self = Zerfall::fresh();
        }
        while self.done < want {
            self.update();
        }
    }
    /// 0..1000 each nucleus's decay time (1e6 while it is there), row by
    /// row; 1024..1224 the fraction left, every 0.12 s (HIST samples).
    fn data(&self, out: &mut [f32]) {
        for (i, a) in self.at.iter().enumerate() {
            put(out, i, a.unwrap_or(1e6));
        }
        for (i, h) in self.hist.iter().enumerate() {
            put(out, 1024 + i, *h);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let f = self.left as f32 / N as f32;
        super::Metrics {
            loss: f,
            accuracy: 1.0 - f,
            step: (N - self.left) as f32,
            event: pulse(self.time(), self.last, 9.0),
            extra: [self.time() / HALF, self.hist.len() as f32, self.left as f32, 0.5f32.powf(self.time() / HALF)],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Zerfall::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn half_are_gone_each_half_life() {
        let mut a = super::Zerfall::fresh();
        let mut b = super::Zerfall::fresh();
        for k in 1..=4 {
            a.step_to(k as f32 * super::HALF, 20.0);
            let want = 1000.0 * 0.5f32.powi(k);
            eprintln!("zerfall {k} half-lives: {} left, {want} expected", a.left);
            assert!((a.left as f32 - want).abs() < 4.0 * want.sqrt() + 2.0);
        }
        b.step_to(5.0, 20.0);
        b.step_to(12.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
