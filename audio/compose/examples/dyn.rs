//! Scratch: how far the loud lies over the quiet in songs of a world, as rendered. `dyn WORLD FROM TO`
use compose::pattern::{lower::RATE, measure};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for n in a[1].parse::<u64>().unwrap()..a[2].parse().unwrap() {
        let p = compose::vau::styled("breakcore", &a[0], n).unwrap();
        let audio = measure::render(&p.score, 0.0).unwrap();
        let half = RATE as usize;
        let db: Vec<f64> = audio.chunks(half).map(|c| 10.0 * (c.iter().map(|x| f64::from(x * x)).sum::<f64>() / c.len() as f64).max(1e-9).log10()).collect();
        let secs = 2.0 * 240.0 / p.score.chart.bpm.get();
        let of = |names: &[&str]| { let v: Vec<f64> = p.score.chart.sections.iter().filter(|s| names.iter().any(|w| s.name.starts_with(w))).flat_map(|s| { let (f, t) = ((s.span.from().to_f64() * secs).round() as usize, (s.span.to().to_f64() * secs).round() as usize); db[f.min(db.len())..t.min(db.len())].to_vec() }).collect(); v.iter().sum::<f64>() / v.len().max(1) as f64 };
        let mut s = db.clone(); s.sort_by(f64::total_cmp); let at = |q: f64| s[(q * (s.len() - 1) as f64) as usize];
        println!("DYN {} {n} p95-p10 {:.1} drop-still {:.1} drop-quiet {:.1} holes {}", a[0], at(0.95) - at(0.10), of(&["full"]) - of(&["still"]), of(&["full"]) - of(&["quiet"]), db[4..db.len() - 16].iter().filter(|x| **x < -45.0).count());
    }
}
