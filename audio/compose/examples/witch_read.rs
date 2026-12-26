//! Scratch: reads songs: `witch_read STYLE FULL FROM TO`.
//! by bar, and nothing of how the song was written.
use compose::vau::{self, Sound};
use std::collections::BTreeMap;

const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let num = |k: usize| args.get(k).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
    let (style, full, from, to) = (args[0].clone(), num(1), num(2), num(3));
    for (k, n) in (from..to).enumerate() {
        let began = std::time::Instant::now();
        let p = match vau::styled("witch house", &style, n) {
            Ok(p) => p,
            Err(e) => {
                println!("REFUSED {e}");
                continue;
            }
        };
        let took = began.elapsed().as_secs_f64();
        let secs = p.score.chart.end.to_f64() * 240.0 / p.score.chart.bpm.get();
        println!(
            "==== SONG {n} {} took {took:.3} s, {secs:.0} s long, page {} lines, {} versions",
            p.name,
            p.page.lines().count(),
            p.versions.len()
        );
        let form: Vec<String> = p
            .score
            .chart
            .sections
            .iter()
            .map(|s| {
                format!(
                    "{}{}",
                    s.name,
                    (s.span.to().to_f64() - s.span.from().to_f64())
                )
            })
            .collect();
        println!("FORM {}", form.join(" "));
        if k as u64 >= full {
            continue;
        }
        println!("{}", p.page);
        for v in &p.versions {
            println!(
                "VERSION bar {} {} <- {}",
                v.from + 1.0,
                v.text.replace('\n', " "),
                v.said
            );
        }
        read_out(&p);
    }
}
fn read_out(p: &vau::Piece) {
    for s in &p.score.chart.sections {
        let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
        println!("-- {} bars {:.0} to {:.0}", s.name, a + 1.0, b);
        let mut who: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let bars = (b - a).ceil().max(1.0) as usize;
        for x in p
            .beats
            .iter()
            .filter(|x| x.at >= a - 1e-6 && x.at < b - 1e-6)
        {
            let line = who
                .entry(&x.who)
                .or_insert_with(|| vec![String::new(); bars]);
            // (To the nearest sixteenth first: a stroke a hair early is on the next.)
            let near = (x.at * 16.0).round() / 16.0;
            let k = ((near - a).max(0.0) as usize).min(bars - 1);
            let at = ((near.fract() * 16.0).round() as usize) % 16;
            let said = match x.what {
                Sound::Kick => format!("K{at} "),
                Sound::Snare => format!("S{at} "),
                Sound::Drum => String::from("."),
                Sound::Note(m) => {
                    let m = m.round() as i32;
                    let name = NAMES.get(m.rem_euclid(12) as usize).unwrap_or(&"?");
                    format!("{name}{}@{at} ", m.div_euclid(12) - 1)
                }
            };
            if let Some(bar) = line.get_mut(k) {
                bar.push_str(&said);
            }
        }
        for (w, line) in who {
            println!("   {w}: {}", line.join("| "));
        }
    }
}
