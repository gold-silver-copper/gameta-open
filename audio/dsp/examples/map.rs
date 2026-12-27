//! Bench only (never merged): how every string of every size sounds under a
//! steady bow at every place near the player's own: which partials grow.
use dsp::cello::{Bow, Cello, Hand, Size, Stop};
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
fn main() {
    let mut jobs = Vec::new();
    for size in [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS, Size::LOW] { for st in 0..4usize { for up in [0.0f32, 2.0, 4.0, 6.0, 8.0, 11.0] { for weight in [0.8f32, 1.0, 1.4] { jobs.push((size, st, up, weight)); } } } }
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) { s.spawn(|| while let Some(&(size, st, up, weight)) = jobs.get(next.fetch_add(1, Relaxed)) {
        let rate = 44_100.0 * size.over as f32; let how = size.player;
        let hz = dsp::hz(size.midi(st) + up);
        let made = Cello::of(&size, rate, 1);
        let sounding = made.sounding(st, hz); let long = size.length * sounding; let z = made.z(st);
        let flat = how.tilted(0.63, sounding);
        let nodes: Vec<String> = (2..14).map(|k| format!("{:.4}", made.node(st, hz, k as f32) / long)).collect();
        println!("MAP {} {st} {up} {weight} hz {hz:.1} long {long:.4} flat {flat:.3} nodes {}", size.name, nodes.join(" "));
        for part in 0..26 {
            let near = how.place * (0.72 + 0.02 * part as f32);
            let speed = 0.63 * 0.85 * how.plain * (how.even / z).sqrt() * sounding.sqrt() * near;
            let force = weight * how.weight * z * speed / near;
            let mut c = made.clone(); let mut hand = Hand::OFF;
            if up > 0.0 { hand.stops[st][0] = Stop { at: c.stop(st, hz), firm: 1.0 }; }
            let bow = Bow { speed, force, place: near * long, angle: size.on(st as f32), flat, ..Bow::UP };
            let (mut y, mut goes, mut held, mut was) = (Vec::new(), 0u32, 1.0f32, false);
            let secs = 2.2f32;
            for i in 0..(secs * rate) as usize {
                let up = (i as f32 / (0.08 * rate)).min(1.0);
                c.run(&Bow { speed: speed * up, ..bow }, &hand);
                if i as f32 >= (secs - 0.4) * rate {
                    let (_, slip, pull) = c.felt(st); y.push(pull);
                    let now = slip != 0.0; if now && !was && held > 0.05 { goes += 1; } held = if now { 0.0 } else { held + hz / rate }; was = now;
                }
            }
            // (The string's pull on the bridge: the box left out.)
            let l: Vec<f32> = (1..15).map(|k| {
                let near = [0.99f32, 0.995, 1.0, 1.005, 1.01].map(|c| {
                    let w = TAU * hz * k as f32 * c / rate; let (mut a, mut b) = (0.0f32, 0.0f32);
                    for (j, v) in y.iter().enumerate() { let h = v * (PI * j as f32 / y.len() as f32).sin().powi(2); a += h * (w * j as f32).cos(); b += h * (w * j as f32).sin(); }
                    a * a + b * b
                });
                10.0 * near.into_iter().fold(1e-20f32, f32::max).log10()
            }).collect();
            println!("AT {} {st} {up} {weight} {near:.4} goes {:.2} first {:.1} | {}", size.name, goes as f32 / 0.4 / hz, l[0], l.iter().map(|x| format!("{:.0}", x - l[0])).collect::<Vec<_>>().join(" "));
        }
    }); });
}
