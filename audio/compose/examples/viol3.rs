//! Bench only (never merged): a violin's and a viola's kinds, held high.
use dsp::cello::{Ask, Cellist, Size, Turns};
const RATE: f32 = 88_200.0;
type Kind = (&'static str, [f32; 2], [f32; 2], [f32; 2], [f32; 2], [f32; 2]);
// box, age, bright, ring, place
const KINDS: &[Kind] = &[
    ("plain", [0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]),
    ("old-dark", [0.35, 0.5], [0.5, 0.9], [-0.6, -0.3], [0.0; 2], [0.0; 2]),
    ("small-bright", [-0.5, -0.35], [-0.1, 0.0], [0.4, 0.8], [0.0; 2], [0.0; 2]),
    ("big-open", [0.25, 0.4], [-0.1, 0.0], [0.5, 0.8], [0.0; 2], [0.0; 2]),
    ("small-worn", [-0.4, -0.25], [0.6, 1.0], [-0.3, 0.0], [0.0; 2], [0.0; 2]),
    ("glassy", [-0.12, 0.0], [0.0; 2], [0.3, 0.6], [0.6, 1.2], [0.3, 0.6]),
    ("veiled", [0.05, 0.18], [0.0; 2], [-1.0, -0.7], [-1.2, -0.6], [0.0; 2]),
    ("G-less-ring", [-0.12, 0.0], [0.0; 2], [0.3, 0.6], [0.2, 0.5], [0.3, 0.6]),
    ("G-no-ring", [-0.12, 0.0], [0.0; 2], [0.3, 0.6], [0.0; 2], [0.3, 0.6]),
    ("G-dark-ring", [-0.12, 0.0], [0.0; 2], [-0.4, -0.1], [0.6, 1.2], [0.3, 0.6]),
    ("G-near", [-0.12, 0.0], [0.0; 2], [0.3, 0.6], [0.6, 1.2], [0.7, 1.0]),
    ("G-near-less", [-0.12, 0.0], [0.0; 2], [0.2, 0.5], [0.2, 0.5], [0.7, 1.0]),
    ("G-near-dry", [-0.12, 0.0], [0.0; 2], [0.3, 0.6], [-0.8, -0.4], [0.7, 1.0]),
    ("G-near-dark", [-0.12, 0.0], [0.0; 2], [-0.4, -0.1], [0.3, 0.7], [0.7, 1.0]),
    ("O-less-bright", [0.25, 0.4], [-0.1, 0.0], [0.1, 0.4], [0.0; 2], [0.0; 2]),
    ("O-dry", [0.25, 0.4], [-0.1, 0.0], [0.3, 0.6], [-0.8, -0.4], [0.0; 2]),
];
fn main() {
    let mut jobs = Vec::new();
    for (z, size) in [Size::VIOLIN, Size::VIOLA].into_iter().enumerate() {
        for k in 0..KINDS.len() { for end in 0..3 { for note in (72..=88 - 4 * z as i32).step_by(1) { jobs.push((z, size, k, end, note)); } } }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) { s.spawn(|| {
        while let Some(&(z, size, k, end, note)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let (name, b, a, br, ri, pl) = KINDS[k];
            let v = |r: [f32; 2]| r[0] + (r[1] - r[0]) * 0.5 * end as f32;
            let turns = Turns { body: [v(b), v(br), v(ri)], age: vec![(0.0, v(a))], place: if pl == [0.0; 2] { Vec::new() } else { vec![(0.0, v(pl))] }, ..Turns::default() };
            let asks = [Ask { vibrato: 0.6, ..Ask::new(0.05, 1.4, note as f32) }];
            let (mut p, _) = Cellist::rehearsed_turned(&size, RATE, 7, &asks, 0, &turns);
            let (string, hz) = (p.lies()[0].string, dsp::hz(note as f32));
            let mut air = Vec::new();
            for _ in 0..(1.4 * RATE / 2.0) as usize { for x in p.run_pair() { air.push(x[0] + x[1]); } }
            let x = &air[(0.4 * RATE) as usize..];
            let slice = (0.08 * RATE) as usize;
            let part = |n: f32| x.chunks_exact(slice).map(|c| [0.985f32, 0.993, 1.0, 1.007, 1.015].map(|d| {
                let w = std::f32::consts::TAU * hz * n * d / RATE; let (mut a, mut b) = (0.0f32, 0.0f32);
                for (i, v) in c.iter().enumerate() { let h = v * (std::f32::consts::PI * i as f32 / slice as f32).sin().powi(2); a += h * (w * i as f32).cos(); b += h * (w * i as f32).sin(); }
                a * a + b * b }).into_iter().fold(1e-20f32, f32::max)).sum::<f32>();
            let q: Vec<f32> = (1..11).map(|n| 10.0 * part(n as f32).log10()).collect();
            let both: Vec<f32> = x.iter().flat_map(|v| [*v, *v]).collect();
            println!("VIOL {z} {name} {end} {note} string {string} level {:.1} parts {}", dsp::measure::loudness(&both, RATE), q.iter().map(|v| format!("{:.1}", v - q[0])).collect::<Vec<_>>().join(","));
        }
    }); });
}
