//! Bench only (never merged): held notes over the pace, weight and place that
//! songs use: how often the string goes some other way than once a period.
use dsp::cello::{Ask, Cellist, Size, Turns, player::KNOBS};

const RATE: f32 = 88_200.0;

fn main() {
    let ways: Vec<[f32; 4]> = std::env::args().skip(1).map(|a| {
        let v: Vec<f32> = a.split(',').map(|x| x.parse().unwrap()).collect();
        [v[0], v[1], v[2], v[3]]
    }).collect();
    let mut asked = Vec::new();
    for (z, size) in [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS].into_iter().enumerate() {
        for (string, up) in [(1usize, 3.0f32), (2, 5.0), (3, 3.0), (3, 9.0)] {
            for loud in [-5.0f32, 0.0] {
                for place in [-0.6f32, 0.0, 0.5] {
                    for force in [0.7f32, 1.0, 1.4, 1.8] {
                        for slid in [true, false] {
                            asked.push((z, size, string, up, loud, place, force, slid));
                        }
                    }
                }
            }
        }
    }
    for way in ways {
        *KNOBS.write().unwrap() = [way[0], way[1], way[2]];
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
                scope.spawn(|| {
                    while let Some(&(z, size, string, up, loud, place, force, slid)) = asked.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let note = size.midi(string) + up;
                        let one = |at: f64, len: f64, pitch: f32| Ask { loud, vibrato: way[3], string: Some(string as u8), ..Ask::new(at, len, pitch) };
                        let asks = [one(0.1, 1.0, note + 2.0), Ask { slur: slid, slide: if slid { 0.3 } else { 0.0 }, ..one(1.1, 1.9, note) }];
                        let turns = Turns { force: vec![(0.0, force)], place: vec![(0.0, place)], ..Turns::default() };
                        let (mut p, _) = Cellist::rehearsed_turned(&size, RATE, 7, &asks, 0, &turns);
                        let hz = dsp::hz(note);
                        let (mut heard, mut pulls, mut goes, mut slides, mut held) = (Vec::new(), Vec::new(), Vec::new(), false, 1.0f32);
                        let mut n = 0u32;
                        let every = (8.0 * RATE / hz) as usize / 2 * 2;
                        let (from, to) = ((1.5 * RATE) as usize, (2.9 * RATE) as usize);
                        for f in (0..to).step_by(2) {
                            for x in p.run_pair() {
                                heard.push(x[0] + x[1]);
                            }
                            if f < from { continue; }
                            pulls.push(p.cello().felt(string).2);
                            let now = p.cello().felt(string).1 != 0.0;
                            if now && !slides && held > 0.05 { n += 1; }
                            held = if now { 0.0 } else { held + 2.0 * hz / RATE };
                            slides = now;
                            if (f - from) % every < 2 && f > from {
                                goes.push(n as f32 / 8.0);
                                n = 0;
                            }
                        }
                        let wrong = goes.iter().filter(|g| **g > 1.4 || **g < 0.7).count() as f32 / goes.len() as f32;
                        let x = &heard[from..to];
                        let slice = (0.08 * RATE) as usize;
                        let mut levels: Vec<f32> = x.chunks_exact(slice).map(|c| 20.0 * dsp::measure::rms(c).log10()).collect();
                        levels.sort_by(f32::total_cmp);
                        let (low, mid) = (levels[0], levels[levels.len() / 2]);
                        let mut pulled: Vec<f32> = pulls.chunks_exact(slice / 2).map(|c| {
                            let still = c.iter().sum::<f32>() / c.len() as f32;
                            let c: Vec<f32> = c.iter().map(|x| x - still).collect();
                            20.0 * dsp::measure::rms(&c).log10()
                        }).collect();
                        pulled.sort_by(f32::total_cmp);
                        let string_dips = pulled[pulled.len() / 2] - pulled[0];
                        let part = |k: f32| {
                            let w = std::f32::consts::TAU * hz * k / RATE;
                            x.chunks_exact(slice).map(|c| {
                                let (mut a, mut b) = (0.0f32, 0.0f32);
                                for (i, v) in c.iter().enumerate() { let h = v * (std::f32::consts::PI * i as f32 / slice as f32).sin().powi(2); a += h * (w * i as f32).cos(); b += h * (w * i as f32).sin(); }
                                a * a + b * b
                            }).sum::<f32>()
                        };
                        let odd = 10.0 * ((part(1.0) + part(3.0) + part(5.0)) / (part(2.0) + part(4.0) + part(6.0))).log10();
                        let b = p.bow();
                        println!("HELD {:.2},{:.2},{:.2},{:.2} {z} {string} {up} {loud} {place} {force} {slid} wrong {wrong:.2} dip {:.1} level {mid:.1} odd {odd:.1} v {:.3} F {:.3} at {:.4} pulls {string_dips:.1}", way[0], way[1], way[2], way[3], mid - low, b.speed.abs(), b.force, b.place);
                    }
                });
            }
        });
    }
}
