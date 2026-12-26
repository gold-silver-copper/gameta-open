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
            let time = |page: &str| { let mut best = f64::MAX; for _ in 0..3 { let t = std::time::Instant::now(); let ok = vau::song("page", page, vau::shelf).is_ok(); if !ok { return -1.0 } best = best.min(t.elapsed().as_secs_f64() * 1e3); } best };
            let still = page.replace("(rewrite weave (woven cast ground))", "").replace("(rewrite weave (woven strings ground))", "").replace("(violas (sung-by violas weave))", "").replace("(cellos (high (sung-by bass weave)))", "");
            let still = still.lines().filter(|l| !l.contains("(sung-by bass weave)")).collect::<Vec<_>>().join("\n");
            let t = std::time::Instant::now(); let s = vau::song("page", &page, vau::shelf).unwrap(); let _ = vau::play::score(&s); let sc = t.elapsed().as_secs_f64() * 1e3;
            println!("PART song {:.0} ms, unwoven {:.0} ms, song and score {sc:.0} ms", time(&page), time(&still));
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
