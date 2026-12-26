use compose::vau::{self, Sound};
use std::collections::BTreeMap;
const NAMES: [&str; 12] = ["C","C#","D","D#","E","F","F#","G","G#","A","A#","B"];
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (style, full) = (args[0].clone(), args[1] == "full");
    for n in args[2].parse::<u64>().unwrap()..=args[3].parse::<u64>().unwrap() {
        let t0 = std::time::Instant::now();
        let page = match vau::page_as("baroque", &style, n) { Ok(p) => p, Err(e) => { println!("==== SONG {n}\nREFUSED {e}"); continue } };
        let wrote = t0.elapsed().as_secs_f64() * 1e3;
        let p = match vau::styled("baroque", &style, n) { Ok(p) => p, Err(e) => { println!("==== SONG {n}\nREFUSED {e}\n{page}"); continue } };
        let whole = t0.elapsed().as_secs_f64() * 1e3 - wrote;
        println!("==== SONG {n}");
        {
            let old = |name: &str| match name { "baroque-fugue" => Some(include_str!("bq-old-fugue.vau").to_owned()), "baroque-concerto" => Some(include_str!("bq-old-concerto.vau").to_owned()), _ => vau::shelf(name) };
            let was = { let mut best = f64::MAX; for _ in 0..5 { let t = std::time::Instant::now(); let _ = vau::song("page", &page, old).unwrap(); best = best.min(t.elapsed().as_secs_f64() * 1e3); } best };
            println!("WAS {was:.0}");
            let time = |page: &str| { let mut best = f64::MAX; for _ in 0..5 { let t = std::time::Instant::now(); let ok = vau::song("page", page, vau::shelf).is_ok(); if !ok { return -1.0 } best = best.min(t.elapsed().as_secs_f64() * 1e3); } best };
            let no_weave = |p: &str| p.replace("(woven strings ground)", "(then)").replace("(woven cast ground)", "(then)");
            let no_solo = |p: &str| p.replace("(spun-from ritornello ways courses flourish compass 2)", "(back-to ritornello)").replace("(spun-from ritornello ways courses flourish compass 1)", "(back-to ritornello)");
            let no_along = |p: &str| p.replace("(along ground courses)", "(then)").replace("(knocks ritornello courses)", "(rest 4)");
            let bare = |p: &str| p.split("(song ").next().unwrap_or("").to_owned() + "(song t (bpm 100) (key c major) (players (solo flute)) (section 1 full (solo (tune (1 4)))))";
            println!("PART all {:.0}, weave off {:.0}, solos off {:.0}, both off {:.0}, and knocks {:.0}, books alone {:.0}", time(&page), time(&no_weave(&page)), time(&no_solo(&page)), time(&no_solo(&no_weave(&page))), time(&no_along(&no_solo(&no_weave(&page)))), time(&bare(&page)));
        }
        println!("TIME write {wrote:.0} ms, whole {whole:.0} ms, {:.0} s, {} lines", p.score.chart.end.to_f64() * 240.0 / p.score.chart.bpm.get(), page.lines().count());
        if !full { continue; }
        println!("{page}");
        let mut vs = p.versions.iter().peekable();
        for s in &p.score.chart.sections {
            let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
            while let Some(v) = vs.next_if(|v| v.from <= a + 1e-6) {
                println!("  ~ {:.1} {} <- {}\n      {}", v.from + 1.0, v.phrase, v.said, v.text.split_whitespace().collect::<Vec<_>>().join(" "));
            }
            println!("-- {} bars {:.0} to {:.0}", s.name, a + 1.0, b);
            let mut who: BTreeMap<&str, Vec<String>> = BTreeMap::new();
            let bars = (b - a).ceil().max(1.0) as usize;
            for x in p.beats.iter().filter(|x| x.at >= a - 1e-6 && x.at < b - 1e-6) {
                let line = who.entry(&x.who).or_insert_with(|| vec![String::new(); bars]);
                let near = (x.at * 32.0).round() / 32.0;
                let k = ((near - a).max(0.0) as usize).min(bars - 1);
                let at = near.fract() * 16.0;
                let said = match x.what {
                    Sound::Kick => format!("K{at} "), Sound::Snare => format!("S{at} "), Sound::Drum => String::from("."),
                    Sound::Note(m) => { let m = m.round() as i32; format!("{}{}@{at} ", NAMES[m.rem_euclid(12) as usize], m.div_euclid(12) - 1) }
                };
                line[k].push_str(&said);
            }
            for (w, line) in who { println!("   {w}: {}", line.join("| ")); }
        }
    }
}
