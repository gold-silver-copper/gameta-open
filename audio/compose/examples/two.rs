//! Bench only (never merged): two notes that were wrong throughout, over many
//! hands: how often, and what the string does.
use dsp::cello::{Ask, Cellist, Size, Turns};
const RATE: f32 = 88_200.0;
fn main() {
    let notes = [("viola C5 light near", Size::VIOLA, 3usize, 3.0f32, -5.0f32, 0.5f32, 0.7f32), ("cello Bb2 heavy", Size::CELLO, 1, 3.0, 0.0, 0.0, 1.8)];
    std::thread::scope(|s| for (name, size, string, up, loud, place, force) in notes { for part in 0..2 { s.spawn(move || { for seed in (1..41u32).map(|k| 2 * k).filter(|k| k / 2 % 2 == part) {
        let note = size.midi(string) + up; let hz = dsp::hz(note);
        let one = |at: f64, len: f64, pitch: f32| Ask { loud, vibrato: 0.46, string: Some(string as u8), ..Ask::new(at, len, pitch) };
        let asks = [one(0.1, 1.0, note + 2.0), one(1.1, 1.9, note)];
        let turns = Turns { force: vec![(0.0, force)], place: vec![(0.0, place)], ..Turns::default() };
        let (mut p, _) = Cellist::rehearsed_turned(&size, RATE, seed, &asks, 0, &turns);
        let every = (8.0 * RATE / hz) as usize / 2 * 2;
        let (mut n, mut slides, mut held, mut goes) = (0u32, false, 1.0f32, Vec::new());
        for f in (0..(2.9 * RATE) as usize).step_by(2) {
            p.run_pair();
            let now = p.cello().felt(string).1 != 0.0;
            if now && !slides && held > 0.05 { n += 1; }
            held = if now { 0.0 } else { held + 2.0 * hz / RATE };
            slides = now;
            if f % every < 2 { if f as f32 > 1.15 * RATE { goes.push(n as f32 / 8.0); } n = 0; }
        }
        let wrong = goes.iter().filter(|g| **g > 1.4 || **g < 0.7).count() as f32 / goes.len() as f32;
        let b = p.bow();
        println!("TWO {name} seed {seed} wrong {wrong:.2} v {:.3} F {:.2} place {:.4} goes {}", b.speed.abs(), b.force, b.place, goes.iter().step_by(goes.len() / 14 + 1).map(|g| format!("{g:.1}")).collect::<Vec<_>>().join(" "));
    } }); } });
}
