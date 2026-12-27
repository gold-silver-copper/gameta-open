//! Bench only (never merged): is the difference between a changed body and the
//! own one the same in one ear and in both, on many instruments of a size?
use dsp::cello::{Ask, Cellist, Size, Turns};
const RATE: f32 = 88_200.0;
fn main() {
    let bodies = [[-0.5f32, 0.0, 0.0], [-0.2, 0.0, 0.0], [0.2, 0.0, 0.0], [0.5, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.3], [0.0, 0.0, 1.3]];
    let mut jobs = Vec::new();
    for size in [Size::VIOLIN, Size::VIOLA, Size::CELLO] { for seed in [3_264_040_910u32, 1, 2, 4, 77, 1234, 5150, 90, 31_337, 8, 16, 23] { for key in 0..4 { jobs.push((size, seed, key)); } } }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) { s.spawn(|| {
        while let Some(&(size, seed, which)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            // (The page's own riff and lengths, where its lead sits.)
            let home = match size.name { "cello" => [62.0f32, 65.0, 56.0, 59.0], "viola" => [62.0, 65.0, 68.0, 71.0], _ => [62.0, 65.0, 68.0, 71.0] }[which];
            let notes: Vec<(f64, f64, f32)> = vec![(0.0, 0.5, home), (0.5, 0.25, home + 3.0), (0.75, 0.25, home + 7.0), (1.0, 0.5, home + 12.0), (1.5, 0.5, home + 7.0)];
            let play = |body: [f32; 3]| {
                let asks: Vec<Ask> = notes.iter().map(|(at, len, n)| Ask { vibrato: if *len > 0.3 { 0.75 } else { 0.0 }, loud: -0.2, tone: 1.16, ..Ask::new(*at, *len, *n) }).collect();
                let (mut p, _) = Cellist::rehearsed_turned(&size, RATE, seed, &asks, 0, &Turns { body, ..Turns::default() });
                let mut out = [Vec::new(), Vec::new()];
                for _ in 0..(2.5 * RATE / 2.0) as usize { for x in p.run_pair() { out[0].push(x[0]); out[1].push(x[1]); } }
                let lufs = |l: &[f32], r: &[f32]| dsp::measure::loudness(&l.iter().zip(r).flat_map(|(a, b)| [*a, *b]).collect::<Vec<_>>(), RATE);
                [lufs(&out[0], &out[0]), lufs(&out[1], &out[1]), lufs(&out[0], &out[1])]
            };
            let own = play([0.0; 3]);
            let mean = |k: usize, all: &[[f32; 3]]| all.iter().map(|a| a[k] - own[k]).sum::<f32>() / all.len() as f32;
            let all: Vec<[f32; 3]> = bodies.iter().map(|b| play(*b)).collect();
            println!("EARS {} seed {seed} {} left {:+.1} right {:+.1} both {:+.1}", size.name, ["d", "f", "g#", "b"][which], mean(0, &all), mean(1, &all), mean(2, &all));
        }
    }); });
}
