//! Scratch: how a hand stands under the others by the estimate and by what sounds, band by
//! band, in the first drop it plays in. `sheet FIRST COUNT`
use compose::pattern::{lower::RATE, measure};
use compose::vau::{self, music::What};
use std::f64::consts::PI;
use std::sync::atomic::{AtomicUsize, Ordering};
const BANDS: [(f64, f64); 3] = [(100.0, 6000.0), (250.0, 2000.0), (700.0, 6000.0)];
fn pass(x: &mut [f64], hz: f64, high: bool) {
    let w = 2.0 * PI * hz / f64::from(RATE);
    let (c, a) = (w.cos(), w.sin() / 2f64.sqrt());
    let b1 = if high { -1.0 - c } else { 1.0 - c };
    let (b0, a0) = (b1.abs() / 2.0, 1.0 + a);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    for v in x {
        let y = (b0 * *v + b1 * x1 + b0 * x2 + 2.0 * c * y1 - (1.0 - a) * y2) / a0;
        (x2, x1, y2, y1) = (x1, *v, y1, y);
        *v = y;
    }
}
/// The power of one band in the 60 ms after each of `at` (s).
fn after(audio: &[f32], at: &[f64], (lo, hi): (f64, f64)) -> Vec<f64> {
    let mut x: Vec<f64> = audio
        .chunks(2)
        .map(|f| f64::from(f[0] + f[1]) / 2.0)
        .collect();
    for _ in 0..2 {
        pass(&mut x, lo, true);
        pass(&mut x, hi, false);
    }
    let long = (0.06 * f64::from(RATE)) as usize;
    let one = |s: &f64| {
        let i = (s * f64::from(RATE)) as usize;
        x[i..i + long].iter().map(|v| v * v).sum::<f64>() / long as f64
    };
    at.iter().map(one).collect()
}
fn main() {
    let args: Vec<u64> = std::env::args()
        .skip(1)
        .map(|a| a.parse().unwrap())
        .collect();
    let mut songs = vec![];
    for n in args[0]..args[0] + args[1] {
        let p = vau::styled("dubstep", "deep", n).unwrap();
        let song = vau::song("page", &p.page, vau::shelf).unwrap();
        if !song
            .music
            .events
            .iter()
            .any(|e| matches!(e.what, What::Palm { .. }))
        {
            continue;
        }
        println!("SONG {n}");
        vau::play::score(&song).unwrap();
        for q in &song.players {
            println!("WHO {n} {} {}", q.name, q.row.word);
        }
        songs.push((n, p.page.clone(), p.score.chart.bpm.get()));
    }
    println!("MEASURED");
    let next = AtomicUsize::new(0);
    std::thread::scope(|all| {
        for _ in 0..4 {
            all.spawn(|| {
                while let Some((n, page, bpm)) = songs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let mut song = vau::song("page", page, vau::shelf).unwrap();
                    song.press = (0.0, 0.0);
                    let strokes: Vec<(f64, String)> = (song.music.events.iter())
                        .filter_map(|e| match &e.what {
                            What::Palm { stroke, vel, .. } => {
                                Some((e.at.to_f64() * 240.0 / bpm, format!("{stroke:?}:{vel:.2}")))
                            }
                            _ => None,
                        })
                        .collect();
                    let at: Vec<f64> = strokes.iter().map(|s| s.0).collect();
                    let sound = [true, false].map(|hand| {
                        let mut some = song.clone();
                        (some.music.events)
                            .retain(|e| e.part.as_deref().is_none_or(|p| (p == "skin") == hand));
                        measure::render(&vau::play::score(&some).unwrap().0, 1.0).unwrap()
                    });
                    for band in BANDS {
                        let [h, r] = [&sound[0], &sound[1]].map(|a| after(a, &at, band));
                        let all: Vec<String> = (strokes.iter().zip(h.iter().zip(&r)))
                            .map(|(s, (h, r))| {
                                format!(
                                    "{}:{:.1}:{:.1}",
                                    s.1,
                                    10.0 * (h + 1e-12).log10(),
                                    10.0 * (r + 1e-12).log10()
                                )
                            })
                            .collect();
                        println!("STROKES {n} {} {}", band.0, all.join(" "));
                    }
                }
            });
        }
    });
}
