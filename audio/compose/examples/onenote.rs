//! Scratch: each 808 alone on one stroke, of several lengths and pitches, and on strokes in a row.
use compose::pattern::{lower::RATE, measure};
use compose::vau;
const ALL: [&str; 7] = ["808-bass", "long-808", "808-spinz", "808-glide", "808-zay", "808-blown", "808-screw"];
fn main() {
    // (A bar at 130 is 1.85 s; each window is that bar, whatever sounds in it.)
    let cases = [("half a beat", "(1 1/2) (- 7/2)"), ("a beat", "(1 1) (- 3)"), ("two beats", "(1 2) (- 2)"), ("three beats", "(1 3) (- 1)"), ("a bar", "(1 4)"), ("two bars", "(1 8)"), ("a beat, four times", "(1 1) (1 1) (1 1) (1 1)"), ("two beats, twice", "(1 2) (1 2)")];
    let power = |x: &[f32]| -> f64 { let c = 2 * (RATE as usize * 4 / 10); let v: Vec<f64> = x.chunks_exact(c).map(|b| 10f64.powf((f64::from(dsp::measure::loudness(b, RATE as f32)).max(-90.0) + 0.691) / 10.0)).collect(); v.iter().sum::<f64>() / v.len().max(1) as f64 };
    let lufs = |p: f64| -0.691 + 10.0 * p.max(1e-12).log10();
    for key in ["c#", "f"] { for (what, notes) in cases {
        let mut all = Vec::new();
        for row in ALL {
            let bars = if what == "two bars" { 2 } else { 1 };
            let page = format!("(song t (bpm 130) (key {key} minor) (players (low808 {row} (level 0))) (section {bars} full (low808 (low (low (low (tune {notes})))))) (section 2 still (low808 (tune (- 8)))))");
            let (score, _) = match vau::score("t", &page, vau::shelf) { Ok(s) => s, Err(e) => { println!("ONE {key} {what} {row} REFUSED {e:?}"); continue } };
            let fr = |b: f64| measure::frame(b, 130.0, RATE as f32); let end = fr(f64::from(bars));
            let x = measure::first(&score, fr(f64::from(bars) + 1.0)).unwrap();
            let start = power(&x[..2 * (RATE as usize * 4 / 10)]); let whole = power(&x[..2 * end]); let after = power(&x[2 * end..]);
            // (The 7 dB of `own_level` taken off: the row by itself.)
            let off = if row == "808-bass" { 0.0 } else { 7.0 };
            all.push((row, lufs(start) - off, lufs(whole) - off, lufs(after) - off));
        }
        let mid = |f: &dyn Fn(&(&str, f64, f64, f64)) -> f64| { let mut v: Vec<f64> = all.iter().filter(|a| a.0 != "808-bass").map(f).collect(); v.sort_by(f64::total_cmp); (v[2] + v[3]) / 2.0 };
        let (a, b) = (mid(&|x| x.1), mid(&|x| x.2));
        for (row, s, w, l) in &all { println!("ONE {key} | {what} | {row} | first 0.4 s {s:.1} ({:+.1}) | the bar {w:.1} ({:+.1}) | the bar after {l:.1}", s - a, w - b); }
    } }
}
