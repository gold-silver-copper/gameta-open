//! Bench only (never merged): one held note, the bow put at every place along
//! the string, its pace and weight the same: when a high partial takes over.
use dsp::cello::{Ask, Cellist, Size, Turns, player::KNOBS};

const RATE: f32 = 88_200.0;

fn main() {
    let notes: [(Size, usize, f32); 12] = [
        (Size::CELLO, 3, 0.0), (Size::CELLO, 3, 2.0), (Size::CELLO, 3, 5.0), (Size::CELLO, 3, 10.0),
        (Size::CELLO, 2, 0.0), (Size::CELLO, 2, 5.0), (Size::CELLO, 1, 0.0), (Size::VIOLA, 2, 0.0),
        (Size::VIOLA, 1, 3.0), (Size::VIOLIN, 2, 0.0), (Size::BASS, 3, 0.0), (Size::BASS, 1, 3.0),
    ];
    for step in 0..34 {
        let share = 0.068 * 1.0225f32.powi(step);
        for &(size, _, _) in &notes[..0] { let _ = size; }
        for which in 0..4 {
            // (The knob is one for all: those of one size's own place together.)
            let own = [0.105f32, 0.085][usize::from(which == 3)];
            *KNOBS.write().unwrap() = [1.0, share / own, 1.0];
            let some: Vec<_> = notes.iter().enumerate().filter(|(k, n)| if which == 3 { n.0.name == "bass" } else { n.0.name != "bass" && k % 3 == which }).collect();
            std::thread::scope(|scope| {
                for (k, (size, string, up)) in some {
                    for seed in [1u32, 2, 4] {
                        scope.spawn(move || {
                            let note = size.midi(*string) + up;
                            let hz = dsp::hz(note);
                            let asks = [Ask { loud: 0.0, vibrato: 0.46, string: Some(*string as u8), ..Ask::new(0.1, 2.0, note) }];
                            let (mut p, _) = Cellist::rehearsed_turned(size, RATE, seed, &asks, 0, &Turns::default());
                            let mut air = Vec::new();
                            let mut pull = Vec::new();
                            for f in (0..(2.0 * RATE) as usize).step_by(2) {
                                for x in p.run_pair() { air.push(x[0] + x[1]); }
                                let q = p.cello().felt(*string).2;
                                pull.extend([q, q]);
                                let _ = f;
                            }
                            let tone = |x: &[f32]| -> Vec<f32> {
                                let x = &x[(0.6 * RATE) as usize..];
                                let slice = ((0.1 * RATE) as usize).max((12.0 * RATE / hz) as usize);
                                (1..11).map(|k| x.chunks_exact(slice).map(|c| [0.993f32, 1.0, 1.007].map(|d| {
                                    let w = std::f32::consts::TAU * hz * k as f32 * d / RATE;
                                    let (mut a, mut b) = (0.0f32, 0.0f32);
                                    for (i, v) in c.iter().enumerate() { let h = v * (std::f32::consts::PI * i as f32 / c.len() as f32).sin().powi(2); a += h * (w * i as f32).cos(); b += h * (w * i as f32).sin(); }
                                    a * a + b * b
                                }).into_iter().fold(1e-20f32, f32::max)).sum::<f32>()).map(|p| 10.0 * p.log10()).collect()
                            };
                            let (a, b) = (tone(&air), tone(&pull));
                            let low = a[..3].iter().copied().fold(f32::MIN, f32::max);
                            let (n, top) = a[3..].iter().copied().enumerate().max_by(|x, y| x.1.total_cmp(&y.1)).unwrap();
                            println!("SCAN {k} {} {string} {up} seed {seed} share {share:.4} leads {:+.1} by {} pulls {}", size.name, top - low, n + 4, b.iter().map(|x| format!("{:.0}", x - b[0])).collect::<Vec<_>>().join(","));
                        });
                    }
                }
            });
        }
    }
}
