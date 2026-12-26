//! living_read KIND,KIND COUNT FROM: pages, and what is played bar by bar in the song's own metre.
use compose::vau::{self, Sound};
use std::collections::BTreeMap;
const NAMES: [&str; 12] = ["C","C#","D","D#","E","F","F#","G","G#","A","A#","B"];
fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (kinds, many, from): (Vec<&str>, usize, u64) = (a[0].split(',').collect(), a[1].parse().unwrap(), a[2].parse().unwrap());
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for n in from..from + 2000 {
        if kinds.iter().all(|k| seen.get(*k).is_some_and(|c| *c >= many)) { break; }
        let page = match vau::page("living", n) { Ok(p) => p, Err(e) => { println!("==== {n} NO PAGE {e}"); continue } };
        let kind = page.trim_start_matches([';', ' ']).split(':').next().unwrap().to_owned();
        if !kinds.contains(&&*kind) { continue; }
        let c = seen.entry(kind.clone()).or_default();
        if *c >= many { continue; }
        *c += 1;
        let t = std::time::Instant::now();
        let p = match vau::living(n) { Ok(p) => p, Err(e) => { println!("==== {n} {kind} REFUSED {e}\n{page}"); continue } };
        let took = t.elapsed().as_secs_f64();
        let m = if p.page.contains("(meter 3/4)") { 0.75 } else { 1.0 };
        let end = p.score.chart.end.to_f64();
        println!("==== SONG {n} {kind} {} {:.0} s, metre {m}, written in {took:.3} s\n{}", p.name, end * 240.0 / p.score.chart.bpm.get(), p.page);
        for v in &p.versions { println!("VERSION bar {:.0} {} := {}", v.from / m + 1.0, v.phrase, v.text.split_whitespace().collect::<Vec<_>>().join(" ")); }
        for s in &p.score.chart.sections {
            let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
            println!("-- {} bars {:.0} to {:.0} (at {:.0} s)", s.name, a / m + 1.0, b / m, a * 240.0 / p.score.chart.bpm.get());
            let bars = ((b - a) / m).round().max(1.0) as usize;
            let mut who: BTreeMap<&str, Vec<String>> = BTreeMap::new();
            for x in p.beats.iter().filter(|x| x.at >= a - 1e-6 && x.at < b - 1e-6) {
                let line = who.entry(&x.who).or_insert_with(|| vec![String::new(); bars]);
                let near = ((x.at - a) * 16.0).round().max(0.0) as usize;
                let per = (m * 16.0) as usize;
                let (k, at) = ((near / per).min(bars - 1), near % per);
                let said = match x.what {
                    Sound::Kick => format!("K{at} "), Sound::Snare => format!("S{at} "), Sound::Drum => format!("d{at} "),
                    Sound::Note(m) => { let m = m.round() as i32; format!("{}{}@{at} ", NAMES[m.rem_euclid(12) as usize], m.div_euclid(12) - 1) }
                };
                line[k].push_str(&said);
            }
            for (w, line) in who { println!("   {w}: {}", line.join("| ")); }
        }
    }
    Ok(())
}
