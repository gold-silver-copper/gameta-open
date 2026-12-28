//! Bench only (never merged): who whistles in two songs, and whether it is the
//! bow's place or the box.
use compose::vau;
use dsp::cello::{Bow, Cellist, Cello, Hand, Stop, player::EXACT};
use std::f32::consts::{PI, TAU};
fn parts(x: &[f32], rate: f32, hz: f32) -> Vec<f32> {
    (1..17).map(|k| {
        let near = [0.988f32, 0.994, 1.0, 1.006, 1.012].map(|c| {
            let w = TAU * hz * k as f32 * c / rate;
            let (mut a, mut b) = (0.0f32, 0.0f32);
            for (j, v) in x.iter().enumerate() { let h = v * (PI * j as f32 / x.len() as f32).sin().powi(2); a += h * (w * j as f32).cos(); b += h * (w * j as f32).sin(); }
            a * a + b * b
        });
        10.0 * near.into_iter().fold(1e-20f32, f32::max).log10()
    }).collect()
}
fn line(p: &[f32]) -> String { p.iter().map(|x| format!("{:+.0}", x - p[0])).collect::<Vec<_>>().join(" ") }
fn main() {
    let songs: [(&str, u64, &[(f64, f64)]); 2] = [("black metal", 36, &[(97.0, 126.5)]), ("dubstep", 4, &[(0.0, 6.0)])];
    std::thread::scope(|s| for (genre, n, spans) in songs { std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || {
        let (score, _) = vau::score("song", &vau::page(genre, n).unwrap(), vau::shelf).unwrap();
        EXACT.with_borrow_mut(Vec::clear);
        compose::pattern::lower::lower(&score).unwrap();
        let given = EXACT.with_borrow_mut(std::mem::take);
        std::thread::scope(|s| for (k, (size, seed, asks, turns)) in given.into_iter().enumerate() { s.spawn(move || {
            let rate = 44_100.0 * size.over as f32;
            let (mut p, _) = Cellist::rehearsed_turned(&size, rate, seed, &asks, 0, &turns);
            let lies: Vec<usize> = p.lies().iter().map(|l| usize::from(l.string)).collect();
            let built = *p.cello().size();
            println!("WHO {n} {k} {} seed {seed} body {:?} notes {}", size.name, turns.body, asks.len());
            let (mut i, mut x, mut bows) = (0usize, Vec::new(), Vec::new());
            let last = spans.iter().fold(0.0f64, |m, s| m.max(s.1)) + 8.0;
            while (x.len() as f64) < last * f64::from(rate) {
                let t = x.len() as f64 / f64::from(rate);
                while asks.get(i + 1).is_some_and(|a| a.at <= t) { i += 1; }
                x.extend(p.run_pair().map(|v| v[0] + v[1]));
                if x.len() % 4410 < 2 { bows.push((t, p.bow())); if spans.iter().any(|s| t > s.0 && t < s.1) && x.len() % 17640 < 2 { let b = p.bow(); println!("DRAW {n} {k} {t:.2} {:.3} {:.3} {:.4}", b.speed, b.force, b.place); } }
            }
            for (j, a) in asks.iter().enumerate().filter(|(_, a)| a.len >= 0.3 && spans.iter().any(|s| a.at < s.1 && a.at + a.len > s.0)) {
                let hz = dsp::hz(a.pitch); let st = lies[j];
                println!("NOTE {n} {k} {} at {:.2} len {:.2} pitch {:.0} string {st} loud {:.1} tone {:.2}", size.name, a.at, a.len, a.pitch, a.loud, a.tone);
                let mine: Vec<Bow> = bows.iter().filter(|b| b.0 > a.at + 0.3 * a.len.min(2.0) && b.0 < a.at + 0.9 * a.len).map(|b| b.1).collect();
                if mine.is_empty() { continue; }
                let mid = |f: fn(&Bow) -> f32| { let mut v: Vec<f32> = mine.iter().map(f).collect(); v.sort_by(f32::total_cmp); v[v.len() / 2] };
                let (speed, force, place, flat) = (mid(|b| b.speed), mid(|b| b.force), mid(|b| b.place), mid(|b| b.flat));
                let c = Cello::of(&built, rate, seed);
                let long = size.length * c.sounding(st, hz);
                println!("BOW {n} {k} {j} speed {speed:.3} force {force:.3} place {place:.4} m = {:.4} of what sounds, flat {flat:.2}", place / long);
                println!("NODES {n} {k} {j} {}", c.nodes(st, hz).iter().enumerate().map(|(q, x)| format!("{}:{:.4}", q + 2, x / long)).collect::<Vec<_>>().join(" "));
                println!("READY {n} {k} {j} {}", (1..17).map(|q| format!("{:.0}", 20.0 * c.ready(hz * q as f32, st).max(1e-9).log10())).collect::<Vec<_>>().join(" "));
                let step = (0.25 * rate) as usize;
                for q in 0..((a.len / 0.25) as usize).min(24) { let from = ((a.at + 0.25 * q as f64) * f64::from(rate)) as usize; if let Some(w) = x.get(from..from + step) { let l = parts(w, rate, hz); println!("SLICE {n} {k} {j} {:.2} first {:.0} | {}", a.at + 0.25 * q as f64, l[0], line(&l)); } }
                for body in [seed; 0] {
                    for part in 0..15 {
                        let by = 0.78 + 0.035 * part as f32;
                        let mut c = Cello::of(&built, rate, body);
                        let mut hand = Hand::OFF;
                        if a.pitch - size.midi(st) > 0.02 { hand.stops[st][0] = Stop { at: c.stop(st, hz), firm: 1.0 }; }
                        let bow = Bow { speed, force: force / by, place: place * by, angle: size.on(st as f32), flat, ..Bow::UP };
                        let (mut y, mut goes, mut held, mut was) = (Vec::new(), 0u32, 1.0f32, false);
                        for z in 0..(3.0 * rate) as usize {
                            let up = (z as f32 / (0.08 * rate)).min(1.0);
                            let h = c.run(&Bow { speed: speed * up, ..bow }, &hand);
                            if z as f32 >= 2.4 * rate { y.push(h[0] + h[1]); let now = c.felt(st).1 != 0.0; if now && !was && held > 0.05 { goes += 1; } held = if now { 0.0 } else { held + hz / rate }; was = now; }
                        }
                        let l = parts(&y, rate, hz);
                        println!("SWEEP {n} {k} {j} body {} by {by:.3} = {:.4} goes {:.2} first {:.0} | {}", body - seed, place * by / long, goes as f32 / 0.6 / hz, l[0], line(&l));
                    }
                }
            }
        }); });
    }).unwrap(); });
}
