//! Bench only (never merged): what a bowed player costs, to plan and to play.
use dsp::cello::{Ask, Cellist, Size, Turns};
use std::hint::black_box;
fn main() {
    for turn in 0..3 { for size in [Size { over: 2, ..Size::BASS }, Size { over: 1, ..Size::BASS }] {
        let _ = turn;
        let rate = 44_100.0 * size.over as f32;
        let mut at = 0.0;
        let asks: Vec<Ask> = (0..600u32).map(|k| { let len = [0.4, 0.25, 1.2, 0.6][(k % 4) as usize]; at += len; Ask { vibrato: 0.3, slur: k % 3 == 1, ..Ask::new(at - len, len, size.midi((k % 4) as usize) + (k * 7 % 12) as f32) } }).collect();
        let moved = Turns { place: vec![(0.0, 0.0), (100.0, 0.6), (200.0, -0.4)], force: vec![(0.0, 1.0), (150.0, 1.5)], ..Turns::default() };
        let best = |f: &mut dyn FnMut()| (0..9).map(|_| { let t = std::time::Instant::now(); f(); t.elapsed().as_secs_f64() }).fold(f64::INFINITY, f64::min);
        let plan = best(&mut || { black_box(Cellist::rehearsed_turned(&size, rate, 1, &asks, 0, &Turns::default())); });
        let turned = best(&mut || { black_box(Cellist::rehearsed_turned(&size, rate, 1, &asks, 0, &moved)); });
        let (made, _) = Cellist::rehearsed_turned(&size, rate, 1, &asks, 0, &Turns::default());
        let play = best(&mut || { let mut p = made.clone(); let mut down = [dsp::Resampler::<2>::new(), dsp::Resampler::<2>::new()];
            for _ in 0..(6.0 * 44_100.0) as usize { if size.over == 2 { for x in p.run_pair() { down[0].push(x[0]); down[1].push(x[1]); } black_box([down[0].down(), down[1].down()]); } else { black_box(p.run()); } } });
        println!("FAST {} over {}: plan 600 notes {:.2} ms, with a moving bow {:.2} ms, a second played {:.2} ms", size.name, size.over, plan * 1e3, turned * 1e3, play * 1e3 / 6.0);
    } }
}
