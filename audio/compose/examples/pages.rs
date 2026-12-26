//! Scratch: songs of a style bar by bar: pages STYLE FIRST COUNT FULL
use compose::vau::{self, Sound, music::What};
use std::collections::BTreeMap;
fn name(p: f32) -> String { vau::ground::name(p.round() as i32) }
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for w in a.chunks(4) {
        let (style, first, count, full): (&str, u64, u64, u64) = (&w[0], w[1].parse().unwrap(), w[2].parse().unwrap(), w[3].parse().unwrap());
        for n in first..first + count {
            let t0 = std::time::Instant::now();
            let p = match if style == "living" { vau::living(n) } else { vau::styled("trap", style, n) } { Ok(p) => p, Err(e) => { println!("==== {n} [{style}] REFUSED {}", e.chars().take(600).collect::<String>()); continue; } };
            let took = t0.elapsed().as_millis();
            let song = vau::song("page", &p.page, vau::shelf).unwrap();
            let bpm = f64::from(song.bpm);
            let shape: Vec<String> = song.music.events.iter().filter_map(|e| match &e.what { What::Section { role, heat } => Some(format!("{role}{}@{heat}", e.len.to_f64())), _ => None }).collect();
            println!("==== {n} [{style}] {} {bpm} bpm {:.0} s page {} lines {took} ms\n  {}", p.name, song.music.len.0.to_f64() * 240.0 / bpm, p.page.lines().count(), shape.join(" "));
            let at = |who: &str, kick: bool| -> Vec<f64> { p.beats.iter().filter(|b| b.who == who && (b.what == Sound::Kick) == kick).map(|b| b.at).collect() };
            let (k, l) = (at("kick", true), at("low808", false));
            let near = |x: f64, v: &[f64]| v.iter().any(|y| (x - y).abs() < 0.02);
            println!("  KICK {} of {} with the 808, {} of {} 808 notes with a kick", k.iter().filter(|x| near(**x, &l)).count(), k.len(), l.iter().filter(|x| near(**x, &k)).count(), l.len());
            if n >= first + full { continue; }
            println!("{}", p.page);
            for v in &p.versions { println!("  bar {:>3} {}\n        {}", v.from + 1.0, v.said.replace('\n', " "), v.text.replace('\n', "\n        ")); }
            let mut rows: BTreeMap<&str, BTreeMap<i64, Vec<String>>> = BTreeMap::new();
            for b in &p.beats { let bar = (b.at + 1e-3).floor(); let s = ((b.at - bar) * 16.0 * 10.0).round() / 10.0;
                let t = match b.what { Sound::Kick => format!("K{s}"), Sound::Snare => format!("S{s}"), Sound::Drum => format!("h{s}"), Sound::Note(q) => format!("{}@{s}", name(q)) };
                rows.entry(&b.who).or_default().entry(bar as i64).or_default().push(t); }
            for e in &song.music.events { if let What::Section { role, heat } = &e.what { let (from, len) = (e.at.to_f64() as i64, e.len.to_f64() as i64);
                println!("-- bars {}..{} {role} {heat}", from + 1, from + len);
                for (who, bars) in &rows { let l: Vec<String> = (from..from + len.min(8)).map(|b| bars.get(&b).map_or("-".into(), |v| v.join(" "))).collect();
                    if l.iter().any(|x| x != "-") { println!("{who:>8}: {}", l.join(" | ")); } } } }
        }
    }
}
