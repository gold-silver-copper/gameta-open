//! Bench only (never merged): what is heard of the strings nobody plays, and
//! what they cost.
use dsp::cello::{Ask, Cellist, IDLE, Size, Turns};
use std::sync::atomic::Ordering::Relaxed;
fn main() {
    let lufs = |x: &[f32], rate: f32| f64::from(dsp::measure::loudness(x, rate));
    for size in [Size::VIOLA, Size::CELLO, Size::BASS, Size::LOW] {
        let rate = 44_100.0 * if size.over > 1 { 2.0 } else { 1.0 };
        // (Held notes of a chord on every string and height, and a line that moves on one string and stops short.)
        let mut all = Vec::new();
        for string in 0..4usize { for up in [2.0f32, 5.0, 7.0, 9.0, 12.0] { all.push((format!("held {string}+{up}"), string, vec![(0.1, 3.0, up)])); } }
        for string in 1..4usize { all.push((format!("line {string}"), string, vec![(0.1, 0.3, 2.0), (0.4, 0.3, 5.0), (0.7, 0.15, 7.0), (1.2, 0.3, 9.0), (1.5, 0.15, 5.0), (2.4, 0.2, 2.0)])); }
        let (mut worst, mut sum, mut n, mut t0, mut t1) = ((-99.0f64, String::new()), 0.0, 0.0, 0.0, 0.0);
        for (name, string, notes) in all {
            let asks: Vec<Ask> = notes.iter().map(|(at, len, up)| Ask { vibrato: 0.4, string: Some(string as u8), ..Ask::new(*at, *len, size.midi(string) + up) }).collect();
            let (made, _) = Cellist::rehearsed_turned(&size, rate, 1, &asks, 0, &Turns::default());
            let play = |skip: u8| { IDLE.store(skip, Relaxed); let mut p = made.clone(); let mut o = Vec::new(); let t = std::time::Instant::now(); for _ in 0..(3.6 * rate / 2.0) as usize { for x in p.run_pair() { o.extend(x); } } (o, t.elapsed().as_secs_f64()) };
            let (a, ta) = play(0);
            let (b, tb) = play(0b1111 & !(1u8 << string));
            (t0, t1) = (t0 + ta, t1 + tb);
            let d: Vec<f32> = a.iter().zip(&b).map(|(x, y)| x - y).collect();
            // (A bowed string is not the same twice when anything is changed: what is told is the loudness and the colour, and the ringing by itself after the bow has left.)
            let tail = (2.0 * 3.15 * rate) as usize..a.len();
            let (la, lb, ta_, tb_) = (lufs(&a, rate), lufs(&b, rate), lufs(&a[tail.clone()], rate), lufs(&b[tail], rate));
            println!("IDLE {} {name}: louder with them {:+.2} dB, after the bow {:.1} under the note with them, {:.1} without; whole difference {:.1}", size.name, la - lb, la - ta_, lb - tb_, la - lufs(&d, rate));
            sum += (la - lb).abs(); n += 1.0;
            if la - lb > worst.0 { worst = (la - lb, name); }
        }
        println!("IDLESUM {}: mean change {:.2} dB, most {:+.2} at {}; time {:.0} % of before", size.name, sum / n, worst.0, worst.1, 100.0 * t1 / t0);
    }
}
