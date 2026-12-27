//! Bench only (never merged): is the difference between a changed body and the
//! own one the same in one ear and in both, on many instruments of a size?
use dsp::cello::{Ask, Cellist, Size, Turns};
const RATE: f32 = 88_200.0;
fn main() {
    let bodies = [[-0.5f32, 0.0, 0.0], [-0.2, 0.0, 0.0], [0.2, 0.0, 0.0], [0.5, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.3], [0.0, 0.0, 1.3]];
    let mut jobs = Vec::new();
    for size in [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS] { for seed in [1u32, 2, 4, 456_182_813, 77, 1234] { for which in 0..3 { jobs.push((size, seed, which)); } } }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) { s.spawn(|| {
        while let Some(&(size, seed, which)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            // (A scale; the riff of a lead in four keys; the same, vibrato and a singing loudness.)
            let notes: Vec<f32> = if which == 0 { (0..20).map(|k| size.midi(1) + k as f32).collect() } else {
                let home = (size.midi(2) / 12.0).round() * 12.0;
                [2.0f32, 5.0, 8.0, 11.0].iter().flat_map(|k| [0.0f32, 3.0, 7.0, 12.0, 7.0].map(|d| home + k + d)).collect()
            };
            let play = |body: [f32; 3]| {
                let asks: Vec<Ask> = notes.iter().enumerate().map(|(k, n)| Ask { vibrato: if which == 2 { 0.7 } else { 0.0 }, loud: if which == 2 { -3.0 } else { 0.0 }, ..Ask::new(0.1 + 0.4 * k as f64, 0.38, *n) }).collect();
                let (mut p, _) = Cellist::rehearsed_turned(&size, RATE, seed, &asks, 0, &Turns { body, ..Turns::default() });
                let mut out = [Vec::new(), Vec::new()];
                for _ in 0..(8.1 * RATE / 2.0) as usize { for x in p.run_pair() { out[0].push(x[0]); out[1].push(x[1]); } }
                let lufs = |l: &[f32], r: &[f32]| dsp::measure::loudness(&l.iter().zip(r).flat_map(|(a, b)| [*a, *b]).collect::<Vec<_>>(), RATE);
                [lufs(&out[0], &out[0]), lufs(&out[1], &out[1]), lufs(&out[0], &out[1])]
            };
            let own = play([0.0; 3]);
            let mean = |k: usize, all: &[[f32; 3]]| all.iter().map(|a| a[k] - own[k]).sum::<f32>() / all.len() as f32;
            let all: Vec<[f32; 3]> = bodies.iter().map(|b| play(*b)).collect();
            println!("EARS {} seed {seed} {} left {:+.1} right {:+.1} both {:+.1}", size.name, ["scale", "riff", "riff+vibrato"][which], mean(0, &all), mean(1, &all), mean(2, &all));
        }
    }); });
}
