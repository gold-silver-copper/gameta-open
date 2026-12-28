//! Bench only (never merged): what a page's weight does, by how it is taken.
use compose::{pattern::measure, vau};
use dsp::cello::{Cellist, player::EXACT, size::TRY};
fn page(who: &str, note: u32, force: &str) -> String {
    format!("(song t (bpm 120) (key d minor) (players (it {who})) (section 2 full (it (shaped bow-force (shape {force}) (tune ({note} 8))))))")
}
fn law(who: &str, note: u32, force: &str) -> Vec<f64> {
    let (score, _) = vau::score("song", &page(who, note, force), vau::shelf).unwrap();
    let x = measure::render(&score, 0.5).unwrap();
    let loud = |x: &[f32]| (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
    let beat = x.len() / 8;
    (0..8).map(|b| { let own = &x[b * beat..(b + 1) * beat]; let high: Vec<f32> = own.windows(3).map(|w| w[2] - w[0]).collect(); loud(&high) / loud(own).max(1e-9) }).collect()
}
fn slips(who: &str, note: u32, force: &str) -> f32 {
    EXACT.with_borrow_mut(Vec::clear);
    let (score, _) = vau::score("song", &page(who, note, force), vau::shelf).unwrap();
    compose::pattern::lower::lower(&score).unwrap();
    let (size, seed, asks, turns) = EXACT.with_borrow_mut(std::mem::take).into_iter().next().unwrap();
    let rate = 44_100.0 * size.over as f32;
    let mut worst = 0.0f32; let mut said = 1.0;
    for extra in 0..3u32 {
        let (mut p, _) = Cellist::rehearsed_turned(&size, rate, seed.wrapping_add(1000 * extra), &asks, 0, &turns);
        let (s, hz) = (usize::from(p.lies()[0].string), dsp::hz(asks[0].pitch));
        let (mut goes, mut was, mut held, mut n) = (0u32, false, 1.0f32, 0u32);
        for f in 0..(3.5 * rate) as usize / 2 {
            p.run_pair();
            let now = p.cello().felt(s).1 != 0.0;
            if f as f32 > 0.25 * rate { n += 2; if now && !was && held > 0.05 { goes += 1; } }
            held = if now { 0.0 } else { held + 2.0 * hz / rate }; was = now;
        }
        let g = goes as f32 / (n as f32 / rate * hz);
        if (g - 1.0).abs() > worst { worst = (g - 1.0).abs(); said = g; }
    }
    said
}
fn main() {
    let sets: Vec<[f32; 4]> = [[1.0f32, 1.0, 0.0, 0.0]].into_iter().chain([0.5f32, 0.25].into_iter().flat_map(|a| [0.0f32, 0.25, 0.5].into_iter().flat_map(move |p| [0.0f32, 0.5, 1.0].map(|q| [a, 1.0, p, q])))).collect();
    let of = |x: &[f64]| x.iter().sum::<f64>() / x.len() as f64;
    for set in sets {
        for (t, v) in TRY.iter().zip(set) { t.store(v.to_bits(), std::sync::atomic::Ordering::Relaxed); }
        std::thread::scope(|all| for who in ["cello", "violin", "viola", "double-bass"] { for note in [1u32, 5] { std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(all, move || {
            let (light, plain, hard, grown) = (law(who, note, "0.5"), law(who, note, "1"), law(who, note, "2"), law(who, note, "0.5 0.5 0.5 0.5 2 2 2 2"));
            let (a, m, b) = (of(&light[1..7]), of(&plain[1..7]), of(&hard[1..7]));
            let along = |x: f64| (x - a) / (b - a);
            let goes = ["0.4", "0.5", "1", "1.4", "2", "2.2"].map(|f| slips(who, note, f));
            println!("PRS a{} p{} q{} {who} {note}: light {a:.3} plain {m:.3} hard {b:.3} ratio {:.2} before {:.2} after {:.2} slips {goes:.2?}", set[0], set[2], set[3], b / a, along(of(&grown[1..4])), along(of(&grown[5..7])));
        }).unwrap(); } });
    }
}
