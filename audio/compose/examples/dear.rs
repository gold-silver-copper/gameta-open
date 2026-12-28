//! Scratch: what each player of a song costs (us a block), and what a kit's air adds to a stroke.
use ::synth::instruments::node::{Drum, Kit, KitAir, Stroke, kit};
use ::synth::mixer::{Config, Host, Render, render};
use ::synth::song::{Beat, EngineFrame, Note, NoteId, Q, Song, SongBuilder, SongFrame, Tempo, TempoMap};
use compose::pattern::{lower, measure, score::Score};
use compose::vau;
use std::time::Instant;
fn cost(s: &Song, end: usize) -> [f64; 3] {
    let r = lower::RATE as usize; let mut block = [0f32; 2 * Q];
    [1usize, 2, 3].map(|k| {
        let (mut h, e) = Host::new(&Config { rate: lower::RATE, channels: 2, plans: 16, garbage: 4096, live: 0, ..Config::default() }).unwrap();
        h.seek_at(s, EngineFrame(0), SongFrame((end * k / 4).saturating_sub(2 * r) as u64)).unwrap();
        let mut render = Render::new(e);
        for _ in 0..r / Q { render.pull(&mut block, 2); }
        let (mut sum, n) = (0f64, 3 * r / Q);
        for _ in 0..n { let t = Instant::now(); render.pull(&mut block, 2); sum += t.elapsed().as_nanos() as f64 / 1000.0; }
        sum / n as f64
    })
}
fn kept(score: &Score, keep: impl Fn(&str) -> bool) -> Score {
    let mut out = Score::new(score.chart.clone());
    for (k, (name, p)) in score.parts().iter().enumerate() { if keep(name) { out.push(name, p.clone()).unwrap(); out.turn(&score.turned(k)); } }
    out
}
fn songs() {
    for n in [3u64, 28, 73, 99, 78] {
        let page = vau::page("trap", n).unwrap(); let style = page.split_once("(style ").unwrap().1.split_once(')').unwrap().0.to_owned();
        let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string()).unwrap(); let score = vau::play::score(&song).map_err(|e| e.0).unwrap().0;
        let end = measure::frame(score.chart.end.to_f64(), score.chart.bpm.get(), lower::RATE as f32);
        let names: Vec<&str> = score.parts().iter().map(|p| p.0).collect(); println!("COST {n} {style} parts {names:?}");
        for w in ["low808", "growl", "rasp", "kick", "clap", "hats", "tape", "lead", "other", "held", "keys", "toll"] { if let Some(i) = page.find(&format!("(phrase sound-of-{w} ")) { println!("COST {n} hired {}", page[i + 8..].split_whitespace().take(2).collect::<Vec<_>>().join(" ")); } }
        for w in page.lines().filter(|l| ["(low808 ", "(growl ", "(rasp ", "(kick ", "(clap ", "(hats ", "(held ", "(other ", "(lead ", "(keys ", "(toll ", "(tape "].iter().any(|p| l.trim_start().trim_start_matches("(players ").starts_with(p)) && l.contains("(level ")) { println!("COST {n} line {}", w.trim().chars().take(90).collect::<String>()); }
        let mut who: Vec<&str> = names.iter().map(|n| n.split(' ').next().unwrap()).collect(); who.dedup();
        let mut all: Vec<(String, Song)> = Vec::new();
        let make = |s: &Score| lower::lower(s).map_err(|e| e.0);
        lower::AIR_ALWAYS.store(true, std::sync::atomic::Ordering::Relaxed);
        all.push(("ALL".into(), make(&score).unwrap()));
        for w in &who { match make(&kept(&score, |p| p.split(' ').next() != Some(*w))) { Ok(s) => all.push((format!("without {w}"), s)), Err(e) => println!("COST {n} without {w} REFUSED {e}") } }
        if names.iter().filter(|p| p.starts_with("held")).count() > 2 { let two: Vec<&str> = names.iter().filter(|p| p.starts_with("held")).skip(2).copied().collect(); all.push(("held by two".into(), make(&kept(&score, |p| !two.contains(&p))).unwrap())); }
        lower::AIR_ALWAYS.store(false, std::sync::atomic::Ordering::Relaxed);
        all.push(("no air without a head".into(), make(&score).unwrap()));
        let mut got: Vec<Vec<[f64; 3]>> = vec![Vec::new(); all.len()];
        for _ in 0..5 { for ((_, s), g) in all.iter().zip(&mut got) { g.push(cost(s, end)); } }
        let mid = |g: &Vec<[f64; 3]>, f: &dyn Fn(&[f64; 3]) -> f64| { let mut v: Vec<f64> = g.iter().map(f).collect(); v.sort_by(f64::total_cmp); v[v.len() / 2] };
        let whole = |x: &[f64; 3]| (x[0] + x[1] + x[2]) / 3.0; let base = mid(&got[0], &whole);
        for ((name, _), g) in all.iter().zip(&got) { let m = mid(g, &whole); let mut v: Vec<f64> = g.iter().map(whole).collect(); v.sort_by(f64::total_cmp);
            println!("COST {n} {name}: {m:.1} us ({:+.1}), five times {:.0}..{:.0}; at a quarter, half, three quarters {:.0} {:.0} {:.0}", m - base, v[0], v[4], mid(g, &|x| x[0]), mid(g, &|x| x[1]), mid(g, &|x| x[2])); }
    }
}
fn air() {
    let rate = 48_000u32;
    let heard = |preset, drum: Drum, db: f32, air: bool| -> Vec<f32> {
        let map = TempoMap::anchored(rate, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
        let mut s = SongBuilder::new(map); let plain = Kit::new(preset);
        let piece = match drum { Drum::Hat => "hat", Drum::OpenHat => "open hat", Drum::Ride => "ride", Drum::Crash => "crash", Drum::China => "china", Drum::Clap => "clap", Drum::Cowbell => "cowbell", Drum::Timpani => "timpani", Drum::Snare => "snare", _ => "kick" };
        let kit = if db == 0.0 { plain } else { match plain.trim(piece, db, 0.0) { Ok(k) => k, Err(e) => { println!("AIR {e}"); plain } } };
        let k = s.add(kit);
        for i in 0..16 { s.note(k, Note::new(Beat::parts::<4>(i), Beat::parts::<4>(1), Stroke::of(drum)).velocity(1.0).id(NoteId(i as u32 + 1))); }
        if air { let a = KitAir::around(&mut s, k, KitAir::of(&kit)); for o in 0..12 { s.output(a, o, o % 2); } } else { for o in 0..12 { s.output(k, o, o % 2); } }
        render(&s.build().unwrap(), 4 * rate as usize, 2).unwrap()
    };
    let db = |x: f64| 10.0 * x.max(1e-16).log10();
    let low = |x: &[f32]| -> Vec<f32> { let k = 1.0 - (-2.0 * std::f32::consts::PI * 400.0 / rate as f32).exp(); let mut a = [[0f32; 2]; 3]; x.chunks(2).flat_map(|f| { let mut v = [f[0], f[1]]; for s in &mut a { for c in 0..2 { s[c] += k * (v[c] - s[c]); v[c] = s[c]; } } v }).collect() };
    let pow = |x: &[f32]| x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64;
    let peak = |x: &[f32]| f64::from(x.iter().fold(0f32, |m, v| m.max(v.abs()))).powi(2);
    for preset in [kit::STAGE, kit::TIGHT, kit::METAL, kit::GARAGE, kit::STUDIO] {
        for drum in [Drum::Hat, Drum::OpenHat, Drum::Ride, Drum::Crash, Drum::China, Drum::Clap, Drum::Cowbell, Drum::Timpani, Drum::Kick, Drum::Snare] { for up in [0.0f32, 9.0] {
            let (a, b) = (heard(preset, drum, up, false), heard(preset, drum, up, true)); let d: Vec<f32> = b.iter().zip(&a).map(|(b, a)| b - a).collect();
            println!("AIR {} {drum:?} {up:+.0} dB: added {:.1} dB against the stroke, its peak {:.1} against the peak; under 400 Hz the stroke {:.1}, added {:.1}", preset.name, db(pow(&d)) - db(pow(&a)), db(peak(&d)) - db(peak(&a)), db(pow(&low(&a))) - db(pow(&a)), db(pow(&low(&d))) - db(pow(&a)));
        } }
    }
}
fn main() { air(); std::thread::Builder::new().stack_size(64 << 20).spawn(songs).unwrap().join().unwrap(); }
