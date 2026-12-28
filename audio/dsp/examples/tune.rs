//! Bench only (never merged): how notes begin, how short ones speak and how well
//! in tune they are, at the double rate and at the normal one.
use dsp::cello::{Ask, Cellist, Ear, Size};
fn main() {
    let sizes = [Size::LOW];
    let own = learned(&Size::LOW, 44_100.0);
    let was = Ear { off: WAS };
    std::thread::scope(|s| for size in sizes { for (rate, new) in [(44_100.0f32, "was"), (44_100.0, "cello"), (44_100.0, "own")] { s.spawn(move || {
        let ear = match new { "was" => was, "own" => own, _ => *size.ear };
        for (what, len, slur) in [("held", 1.2f64, false), ("short", 0.22, false), ("slurred", 0.3, true)] {
            for high in [false, true] {
                for st in 0..4usize { let (mut settles, mut wrong, mut cents, mut n) = (Vec::new(), 0, Vec::new(), 0);
                for seed in 11..19u32 { {
                    let ups: Vec<f32> = if high { vec![10.0, 14.0, 12.0, 17.0, 13.0] } else { vec![0.0, 3.0, 5.0, 2.0, 7.0] };
                    let asks: Vec<Ask> = ups.iter().enumerate().map(|(k, up)| Ask { string: Some(st as u8), slur: slur && k > 0, vibrato: 0.0, loud: -(k as f32), ..Ask::new(0.2 + k as f64 * len, len, size.midi(st) + up) }).collect();
                    let mut p = Cellist::with_ear_of(&size, rate, seed, &asks, &ear);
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
                let far = cents.iter().filter(|c| c.abs() > 15.0).count();
                println!("CENTS {} {rate} {} {what} {} {st} {:.0} {:.0} {:.0} {far} {} {wrong} {n} {:.0}", size.name, new, if high { "high" } else { "low" }, at(&cents, 0.5), at(&cents, 0.1), at(&cents, 0.9), cents.len(), at(&settles, 0.5)); }
            }
        }
    }); } });
}

const WAS: [[f32; 25]; 4] = [
        [18.0, 18.0, 18.0, 18.0, 19.0, 18.0, 18.0, 16.0, 12.0, 12.0, 14.0, 14.0, 15.0, 17.0, 19.0, 21.0, 23.0, 23.0, 33.0, 33.0, 33.0, 33.0, 33.0, 33.0, 33.0],
        [11.0, 12.0, 12.0, 12.0, 13.0, 13.0, 13.0, 14.0, 15.0, 16.0, 16.0, 16.0, 16.0, 12.0, 12.0, 12.0, 12.0, 13.0, 17.0, 17.0, 17.0, 17.0, 17.0, 17.0, 17.0],
        [8.0, 9.0, 9.0, 10.0, 11.0, 11.0, 11.0, 11.0, 10.0, 10.0, 8.0, 8.0, 6.0, 6.0, 6.0, 6.0, 6.0, 6.0, 7.0, 7.0, 7.0, 7.0, 7.0, 7.0, 7.0],
        [1.0, 4.0, 4.0, 4.0, 4.0, 4.0, 4.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 7.0, 7.0, 7.0, 7.0, 7.0, 8.0, 8.0, 8.0, 8.0, 8.0, 8.0, 8.0],
    ];
fn learned(size: &Size, rate: f32) -> Ear {
    let up = usize::from(size.player.up.unsigned_abs());
    let ears: Vec<Ear> = std::thread::scope(|s| { let all: Vec<_> = (1..9u32).map(|seed| s.spawn(move || {
        let mut asks = Vec::new();
        for string in 0..4usize { for k in 0..=up { asks.push(Ask { string: Some(string as u8), ..Ask::new(0.2 + 0.55 * asks.len() as f64, 0.5, size.midi(string) + k as f32) }); } }
        Cellist::rehearsed_of(size, rate, seed, &asks, 3).1
    })).collect(); all.into_iter().map(|h| h.join().unwrap()).collect() });
    let mid = |mut v: Vec<f32>| { v.sort_by(f32::total_cmp); if v.len() % 2 == 1 { v[v.len() / 2] } else { 0.5 * (v[v.len() / 2 - 1] + v[v.len() / 2]) } };
    let off = std::array::from_fn(|st| {
        let m: Vec<f32> = (0..=up).map(|k| mid(ears.iter().map(|e| e.off[st][k]).collect())).collect();
        std::array::from_fn(|k| { let k = k.min(up); if k == 0 { m[0].round() } else { mid(m[(k - 1).max(1)..=(k + 1).min(up)].to_vec()).round() } })
    });
    let e = Ear { off };
    for row in &e.off { println!("TABLE {row:?}"); }
    e
}
