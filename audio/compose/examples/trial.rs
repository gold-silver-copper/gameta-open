//! For blind judges: `trial GENRE[/STYLE] N..`: what every player plays, bar
//! by bar, and nothing of how the song was written.
use compose::vau::{self, Sound};
use std::collections::BTreeMap;

const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut asked = String::new();
    for a in &args {
        let Ok(n) = a.parse::<u64>() else {
            asked = a.clone();
            println!("#### {asked}");
            continue;
        };
        let (g, s) = asked.split_once('/').ok_or("GENRE/STYLE N..")?;
        let began = std::time::Instant::now();
        let p = vau::styled(&g.replace('-', " "), s, n)?;
        println!("#### {n} took {:.0} ms", began.elapsed().as_secs_f64() * 1000.0);
        println!("==== SONG {n}");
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
    Ok(())
}
