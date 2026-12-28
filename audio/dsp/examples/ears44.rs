//! Bench only (never merged): how notes begin, how short ones speak and how well
//! in tune they are, at the double rate and at the normal one.
use dsp::cello::{Ask, Cellist, STRINGS, Size};
fn main() {
    let sizes = [Size::VIOLA, Size::CELLO, Size::BASS];
    for size in &sizes { for rate in [88_200.0f32, 44_100.0] { println!("EAR {} {rate}", size.name); ear(size, rate, &[1, 5]); } }
    std::thread::scope(|s| for size in sizes { for rate in [88_200.0f32, 44_100.0] { s.spawn(move || {
        for (what, len, slur) in [("held", 1.2f64, false), ("short", 0.22, false), ("slurred", 0.3, true)] {
            for high in [false, true] {
                let (mut settles, mut wrong, mut cents, mut n) = (Vec::new(), 0, Vec::new(), 0);
                for seed in 1..5u32 { for st in 0..4usize {
                    let ups: Vec<f32> = if high { vec![10.0, 14.0, 12.0, 17.0, 13.0] } else { vec![0.0, 3.0, 5.0, 2.0, 7.0] };
                    let asks: Vec<Ask> = ups.iter().enumerate().map(|(k, up)| Ask { string: Some(st as u8), slur: slur && k > 0, vibrato: 0.0, loud: -(k as f32), ..Ask::new(0.2 + k as f64 * len, len, size.midi(st) + up) }).collect();
                    let mut p = Cellist::of(&size, rate, seed, &asks);
                    let mut all = Vec::new();
                    for _ in 0..((0.3 + 5.0 * len) * f64::from(rate)) as usize / 2 { p.run_pair(); let (_, slip, pull) = p.cello().felt(st); all.push((slip != 0.0, pull)); }
                    let r = rate / 2.0;
                    for a in &asks {
                        let hz = dsp::hz(a.pitch); let period = r / hz; let from = (a.at * f64::from(r)) as usize; let x = &all[from..(from + (len * f64::from(r)) as usize).min(all.len())];
                        // The first stretch of four periods from which on it lets go once a period.
                        let w = (4.0 * period) as usize; if x.len() < 2 * w { continue; }
                        let goes: Vec<bool> = x[..(x.len() * 4 / 5).max(w + 1)].windows(w).step_by((period as usize).max(1)).map(|c| { let (mut g, mut was, mut held) = (0u32, false, period); for v in c { if v.0 && !was && held > 0.05 * period { g += 1; } held = if v.0 { 0.0 } else { held + 1.0 }; was = v.0; } (3..=5).contains(&g) }).collect();
                        let good = goes.iter().rposition(|g| !g).map_or(0, |i| i + 1);
                        n += 1; if good as f32 > 0.75 * goes.len() as f32 { wrong += 1; } else { settles.push(good as f32 / hz * 1e3); }
                        let y: Vec<f32> = x[x.len() / 2..x.len() * 19 / 20].iter().map(|v| v.1).collect();
                        let like = |lag: f32| { let k = lag as usize; let f = lag - k as f32; y.iter().zip(y.iter().skip(k).zip(y.iter().skip(k + 1))).map(|(a, (b, c))| a * (b + f * (c - b))).sum::<f32>() / (y.len() - k - 1) as f32 };
                        if y.len() as f32 > 3.0 * period { let m = 2.0 * period; let best = (-60..=60).map(|c| (c, like(m * 2f32.powf(-(c as f32) / 1200.0)))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0; cents.push(best as f32); }
                    }
                } }
                settles.sort_by(f32::total_cmp); cents.sort_by(f32::total_cmp);
                let at = |v: &Vec<f32>, p: f32| v.get(((v.len().max(1) - 1) as f32 * p) as usize).copied().unwrap_or(f32::NAN);
                println!("START {} {rate} {what} {}: settles in {:.0} ms, nine tenths in {:.0}; never {wrong} of {n}; cents {:+.0} from {:+.0} to {:+.0}", size.name, if high { "high" } else { "low" }, at(&settles, 0.5), at(&settles, 0.9), at(&cents, 0.5), at(&cents, 0.1), at(&cents, 0.9));
            }
        }
    }); } });
}

fn ear(size: &Size, rate: f32, seeds: &[u32]) {
    let mut asks = Vec::new();
    for string in 0..STRINGS {
        for up in 0..=usize::from(size.player.up.unsigned_abs()) {
            asks.push(Ask {
                string: Some(string as u8),
                ..Ask::new(0.2 + 0.55 * asks.len() as f64, 0.5, size.midi(string) + up as f32)
            });
        }
    }
    let ears: Vec<_> = (seeds.iter())
        .map(|seed| Cellist::rehearsed_of(size, rate, *seed, &asks, 3).1)
        .collect();
    println!("    ear: &Ear {{ off: [");
    for string in 0..STRINGS {
        let row: Vec<String> = (0..dsp::cello::Ear::PLACES)
            .map(|k| {
                let heard: Vec<f32> = ears.iter().filter_map(|e| e.off.get(string)?.get(k).copied()).collect();
                format!("{:.0}.0", heard.iter().sum::<f32>() / heard.len().max(1) as f32)
            })
            .collect();
        println!("        [{}],", row.join(", "));
    }
    println!("    ] }},");
    for (seed, e) in seeds.iter().zip(&ears) {
        println!("   seed {seed}: {:?}", e.off.iter().map(|s| s.iter().step_by(4).map(|c| c.round() as i32).collect::<Vec<_>>()).collect::<Vec<_>>());
    }
}
