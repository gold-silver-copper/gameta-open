//! Bench only (never merged): the new bow and the live one in one program, by turns.
use std::hint::black_box;
use std::time::Instant;
macro_rules! player { ($m:ident, $p:path) => { mod $m {
    use $p::{Ask, Cellist, Size, Turns};
    pub struct One { size: Size, rate: f32, asks: Vec<Ask>, made: Cellist }
    pub fn all() -> Vec<One> {
        [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS, Size::LOW].into_iter().map(|size| {
            let rate = 44_100.0 * size.over as f32; let mut at = 0.0;
            let asks: Vec<Ask> = (0..600u32).map(|k| { let len = [0.4, 0.25, 1.2, 0.6][(k % 4) as usize]; at += len; Ask { vibrato: 0.3, slur: k % 3 == 1, ..Ask::new(at - len, len, size.midi((k % 4) as usize) + (k * 7 % 12) as f32) } }).collect();
            let (made, _) = Cellist::rehearsed_turned(&size, rate, 1, &asks, 0, &Turns::default());
            One { size, rate, asks, made }
        }).collect()
    }
    impl One {
        pub fn name(&self) -> &'static str { self.size.name }
        pub fn plan(&self) { super::black_box(Cellist::rehearsed_turned(&self.size, self.rate, 1, &self.asks, 0, &Turns::default())); }
        pub fn play(&self) { let mut p = self.made.clone(); for _ in 0..(2.0 * self.rate) as usize / 2 { super::black_box(p.run_pair()); } }
    }
} } }
player!(new, dsp::cello);
player!(old, dsp::cello_old);
fn t(f: impl Fn()) -> f64 { let t = Instant::now(); f(); t.elapsed().as_secs_f64() }
fn main() {
    let (a, b) = (new::all(), old::all());
    for (a, b) in a.iter().zip(&b) {
        let (mut plan, mut play, mut own) = (Vec::new(), Vec::new(), Vec::new());
        for r in 0..25 {
            let (x, y) = if r % 2 == 0 { let x = t(|| a.play()); (x, t(|| b.play())) } else { let y = t(|| b.play()); (t(|| a.play()), y) };
            play.push(x / y); own.push(t(|| b.play()) / y);
            for _ in 0..4 { let (x, y) = (t(|| a.plan()), t(|| b.plan())); plan.push(x / y); }
        }
        let mid = |v: &mut Vec<f64>| { v.sort_by(f64::total_cmp); (v[v.len() / 10], v[v.len() / 2], v[v.len() * 9 / 10]) };
        println!("AB {} play {:.3?} live against itself {:.3?} plan {:.3?}", a.name(), mid(&mut play), mid(&mut own), mid(&mut plan));
    }
}
