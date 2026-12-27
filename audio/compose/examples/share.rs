//! Bench only (never merged): what a bowed player costs, and what of it is the
//! body, the bowed string, and the strings that only ring with it.
use dsp::cello::{Ask, Body, Cellist, Size, Turns};
use std::hint::black_box;
fn main() {
    let secs = 6.0f32;
    let best = |f: &mut dyn FnMut()| (0..7).map(|_| { let t = std::time::Instant::now(); f(); t.elapsed().as_secs_f64() }).fold(f64::INFINITY, f64::min);
    for size in [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS, Size::LOW] {
        let rate = 44_100.0 * if size.over > 1 { 2.0 } else { 1.0 };
        let n = (secs * rate) as usize;
        let asks = [Ask { vibrato: 0.3, ..Ask::new(0.0, f64::from(secs), size.midi(2) + 3.0) }];
        let (made, _) = Cellist::rehearsed_turned(&size, rate, 1, &asks, 0, &Turns::default());
        let whole = best(&mut || { let mut p = made.clone(); for _ in 0..n / 2 { black_box(p.run_pair()); } });
        let mut body = Body::of(&size.body, rate, size.strings.map(|s| s.z), 1);
        let step = dsp::hz(size.midi(2) + 3.0) / rate;
        let on = best(&mut || { let mut ph = 0.0f32; for _ in 0..n { ph = (ph + step).fract(); black_box(body.run(black_box([0.01 * ph, 0.001 * ph, 0.3 - 0.3 * ph, 0.002]))); } });
        let mut cello = dsp::cello::Cello::of(&size, rate, 1);
        // (Struck once and left: four strings that ring, no bow.)
        let hand = dsp::cello::Hand::OFF;
        let free = best(&mut || { let mut pulls = hand; pulls.pulls[2].place = 0.1; pulls.pulls[2].force = 2.0; for _ in 0..200 { cello.run(&dsp::cello::Bow::UP, &pulls); } for _ in 0..n / 4 { black_box(cello.run(&dsp::cello::Bow::UP, &hand)); } }) * 4.0;
        let us = |t: f64| t / f64::from(secs) / 44_100.0 * 64.0 * 1e6;
        println!("SHARE {} rate {rate}: whole {:.2} us a block of 64, body {:.2} ({:.0} %), body and four ringing strings {:.2}, so a ringing string {:.2}, the bowed one and its player {:.2}", size.name, us(whole), us(on), 100.0 * on / whole, us(free), us(free - on) / 4.0, us(whole - free) + us(free - on) / 4.0);
    }
}
