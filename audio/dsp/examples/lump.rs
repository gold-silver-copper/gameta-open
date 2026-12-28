//! Bench only (never merged): strings that feel all of the body, or its low modes and the
//! mean of the rest: how partials die away, and how loud each is under a bow.
use dsp::cello::{Ask, Bow, Cello, Cellist, Hand, Pull, Size, Stop, body::WAY};
use std::sync::atomic::Ordering;
fn level(x: &[f32], hz: f32, rate: f32) -> f32 {
    [0.994f64, 0.997, 1.0, 1.003, 1.006, 1.01].map(|c| { let w = std::f64::consts::TAU * f64::from(hz) * c / f64::from(rate); let (mut a, mut b) = (0.0f64, 0.0f64); let (mut re, mut im) = (1.0f64, 0.0f64); let (cw, sw) = (w.cos(), w.sin()); let n = x.len() as f64; for (i, v) in x.iter().enumerate() { let h = f64::from(*v) * (std::f64::consts::PI * i as f64 / n).sin().powi(2); a += h * re; b += h * im; let t = re * cw - im * sw; im = re * sw + im * cw; re = t; } (10.0 * ((a * a + b * b) / (n * n) + 1e-20).log10()) as f32 }).into_iter().fold(f32::MIN, f32::max)
}
const PARTIALS: usize = 20;
fn plucked(size: &Size, st: usize, up: f32) -> Vec<(f32, f32)> {
    let rate = 88_200.0; let mut c = Cello::of(size, rate, 1); let hz = dsp::hz(size.midi(st) + up);
    let mut hand = Hand::OFF; if up > 0.0 { hand.stops[st][0] = Stop { at: c.stop(st, hz), firm: 1.0 }; }
    let mut out = Vec::new();
    for i in 0..(1.0 * rate) as usize { hand.pulls[st] = if i < 440 { Pull { place: 0.17 * size.length, force: 2.0 * i as f32 / 440.0 } } else { Pull::NONE }; let x = c.run(&Bow::UP, &hand); out.push(x[0] + x[1]); }
    let at = |t: f32| (t * rate) as usize;
    (1..=PARTIALS).map(|k| { let f = hz * k as f32; let (a, b) = (level(&out[at(0.08)..at(0.28)], f, rate), level(&out[at(0.38)..at(0.58)], f, rate)); (a, (a - b) / 0.3) }).collect()
}
fn bowed(size: &Size, st: usize, up: f32, late: f64) -> Vec<f32> {
    let rate = 88_200.0; let pitch = size.midi(st) + up;
    let ask = Ask { string: Some(st as u8), vibrato: 0.0, ..Ask::new(0.1 + late, 2.0, pitch) };
    let mut p = Cellist::of(size, rate, 1, &[ask]); let mut out = Vec::new();
    for _ in 0..(1.95 * rate) as usize / 2 { for x in p.run_pair() { out.push(x[0] + x[1]); } }
    (1..=PARTIALS).map(|k| level(&out[(0.7 * rate) as usize..(1.9 * rate) as usize], dsp::hz(pitch) * k as f32, rate)).collect()
}
fn main() {
    let places: Vec<(Size, usize, f32)> = [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS].into_iter().flat_map(|z| (0..4usize).flat_map(move |s| [0.0f32, 3.0, 8.0].map(move |u| (z, s, u)))).collect();
    let all = |way: u32, late: f64| -> Vec<(Vec<(f32, f32)>, Vec<f32>)> {
        WAY.store(way, Ordering::Relaxed);
        std::thread::scope(|s| { let mut out = Vec::new(); for some in places.chunks(12) { let hs: Vec<_> = some.iter().map(|(z, st, u)| s.spawn(move || (plucked(z, *st, *u), bowed(z, *st, *u, late)))).collect(); out.extend(hs.into_iter().map(|h| h.join().unwrap())); } out })
    };
    let own = all(0, 0.0);
    for (what, way, late) in [("chance (today, begun 3 ms later)", 0u32, 0.003f64), ("rigid over 800", 1, 0.0), ("lumped over 800", 2, 0.0), ("lumped over 400", 3, 0.0), ("lumped over 250", 4, 0.0)] {
        let now = all(way, late);
        for z in ["violin", "viola", "cello", "bass"] { for (from, to) in [(0usize, 5usize), (5, 12), (12, 20)] {
            let (mut lv, mut dec, mut plk) = (Vec::new(), Vec::new(), Vec::new());
            for ((p, a), b) in places.iter().zip(&own).zip(&now) { if p.0.name != z { continue; } for k in from..to {
                if a.1[k] > -110.0 { lv.push(b.1[k] - a.1[k]); }
                if a.0[k].0 > -120.0 && a.0[k].1 > 3.0 { dec.push(b.0[k].1 / a.0[k].1); plk.push(b.0[k].0 - a.0[k].0); }
            } }
            let q = |v: &mut Vec<f32>, p: f32| { v.sort_by(f32::total_cmp); v.get(((v.len().max(1) - 1) as f32 * p) as usize).copied().unwrap_or(f32::NAN) };
            let mean = lv.iter().sum::<f32>() / lv.len().max(1) as f32; let mut off: Vec<f32> = lv.iter().map(|v| v.abs()).collect();
            println!("LUMP {what} | {z} partials {}-{} | bowed: mean {mean:+.1}, half within {:.1}, nine tenths {:.1} dB | plucked: {:+.1} dB, dies {:.2} times as fast ({:.2}..{:.2}) n{}", from + 1, to, q(&mut off.clone(), 0.5), q(&mut off, 0.9), q(&mut plk, 0.5), q(&mut dec.clone(), 0.5), q(&mut dec.clone(), 0.1), q(&mut dec, 0.9), dec.len());
        } }
    }
}
