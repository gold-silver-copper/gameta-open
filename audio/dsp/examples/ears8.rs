//! Bench only (never merged): a player's ear on eight instruments of a size at
//! two rates, each its own; and the double bass's open strings, held.
use dsp::cello::{Ask, Cellist, STRINGS, Size};
fn main() {
    std::thread::scope(|s| {
        for size in [Size::VIOLA, Size::CELLO, Size::BASS] {
            for rate in [88_200.0f32, 44_100.0] {
                for seed in 1..9u32 {
                    s.spawn(move || {
                        let mut asks = Vec::new();
                        for string in 0..STRINGS {
                            for up in 0..=usize::from(size.player.up.unsigned_abs()) {
                                asks.push(Ask { string: Some(string as u8), ..Ask::new(0.2 + 0.55 * asks.len() as f64, 0.5, size.midi(string) + up as f32) });
                            }
                        }
                        let ear = Cellist::rehearsed_of(&size, rate, seed, &asks, 3).1;
                        for (string, row) in ear.off.iter().enumerate() {
                            println!("EAR8 {} {rate} {seed} {string} {}", size.name, row.map(|c| format!("{c:.1}")).join(" "));
                        }
                    });
                }
            }
        }
    });
    std::thread::scope(|s| {
        let size = Size::BASS;
        for rate in [88_200.0f32, 44_100.0] {
            for st in 0..STRINGS {
                s.spawn(move || {
                    for (len, up) in [(1.0f64, 0.0f32), (2.5, 0.0), (2.5, 2.0)] {
                        let (mut bad, mut n) = ([0u32; 4], 0u32);
                        for seed in 21..45u32 {
                            let asks: Vec<Ask> = (0..4).map(|k| Ask { string: Some(st as u8), vibrato: 0.0, loud: -3.0 * k as f32, ..Ask::new(0.2 + f64::from(k) * (len + 0.3), len, size.midi(st) + up) }).collect();
                            let mut p = Cellist::of(&size, rate, seed, &asks);
                            let mut slips = Vec::new();
                            for _ in 0..((0.4 + 4.0 * (len + 0.3)) * f64::from(rate)) as usize / 2 { p.run_pair(); slips.push(p.cello().felt(st).1 != 0.0); }
                            let r = rate / 2.0;
                            n += 1;
                            for (k, a) in asks.iter().enumerate() {
                                let period = r / dsp::hz(a.pitch);
                                let from = ((a.at + 0.2) * f64::from(r)) as usize;
                                let x = &slips[from..from + ((len - 0.3) * f64::from(r)) as usize];
                                let w = (4.0 * period) as usize;
                                let (mut off, mut all) = (0u32, 0u32);
                                for c in x.windows(w).step_by(period as usize) {
                                    let (mut goes, mut was, mut held) = (0u32, false, period);
                                    for v in c { if *v && !was && held > 0.05 * period { goes += 1; } held = if *v { 0.0 } else { held + 1.0 }; was = *v; }
                                    all += 1; off += u32::from(!(3..=5).contains(&goes));
                                }
                                if off as f32 > 0.2 * all as f32 { bad[k] += 1; }
                            }
                        }
                        println!("OPEN {rate} string {st} up {up} len {len}: wrong of {n} by loudness {bad:?}");
                    }
                });
            }
        }
    });
}
