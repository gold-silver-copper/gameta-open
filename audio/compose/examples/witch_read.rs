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
    let (mut songs, mut table, mut took_all) = (
        0usize,
        BTreeMap::<String, (usize, f64, f64)>::new(),
        Vec::new(),
    );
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
        songs += 1;
        took_all.push(took);
        let end = p.score.chart.end.to_f64().ceil() as i64;
        let who: std::collections::BTreeSet<&str> =
            p.beats.iter().map(|b| b.who.as_str()).collect();
        for w in who {
            let bars: std::collections::BTreeSet<i64> = p
                .beats
                .iter()
                .filter(|b| b.who == w)
                .map(|b| b.at.floor() as i64)
                .collect();
            let first =
                bars.iter().next().copied().unwrap_or(0) as f64 * 240.0 / p.score.chart.bpm.get();
            let t = table.entry(w.to_owned()).or_default();
            t.0 += 1;
            t.1 += bars.len() as f64 / end as f64;
            t.2 = t.2.max(first);
        }
        let first_kick = p
            .beats
            .iter()
            .find(|b| b.what == Sound::Kick)
            .map_or(-1.0, |b| b.at * 240.0 / p.score.chart.bpm.get());
        if let Some(m) = p
            .page
            .split("(phrase motif")
            .nth(1)
            .and_then(|m| m.split("(phrase ").next())
        {
            println!(
                "MOTIF {}",
                m.split_whitespace().collect::<Vec<_>>().join(" ")
            );
        }
        println!("FIRSTKICK {first_kick:.1}");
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
    took_all.sort_by(f64::total_cmp);
    println!(
        "TIMES of {songs}: middle {:.3} s, longest {:.3} s",
        took_all[took_all.len() / 2],
        took_all[took_all.len() - 1]
    );
    for (w, (n, share, first)) in table {
        println!(
            "TABLE {style} {w}: in {n} of {songs} songs, in {:.0} % of their bars, first heard by {first:.0} s at the latest",
            100.0 * share / n as f64
        );
    }
}
fn read_out(p: &vau::Piece) {
    // Every slide of the 808: where it sets out, from what, to what, how long.
    let song = vau::song("page", &p.page, vau::shelf).unwrap();
    let mut low: Vec<(f64, f64, f32, bool)> = song
        .music
        .events
        .iter()
        .filter(|e| e.part.as_deref() == Some("low808"))
        .filter_map(|e| match e.what {
            vau::music::What::Note { pitch, joined, .. } => {
                Some((e.at.to_f64(), e.len.to_f64(), pitch, joined))
            }
            _ => None,
        })
        .collect();
    low.sort_by(|a, b| a.0.total_cmp(&b.0));
    let sec = 240.0 / p.score.chart.bpm.get();
    for w in low.windows(2) {
        if w[1].3 {
            let kick = p
                .beats
                .iter()
                .find(|b| b.what == Sound::Kick && b.at > w[1].0 + 0.1)
                .map_or(-1.0, |b| (b.at - w[1].0) * sec);
            let hits = p
                .beats
                .iter()
                .filter(|b| {
                    b.at > w[1].0 + 1e-3
                        && (b.at - w[1].0) * sec < 0.45
                        && matches!(b.what, Sound::Kick) | (b.who == "low808" || b.who == "growl")
                        && b.at > w[1].0 + 1e-3
                        && (b.at - w[1].0) * sec < 0.45
                })
                .count();
            println!(
                "SLIDE bar {:.2} {:+.0} from {:.0} to {:.0}, {:.2} s long, off the note before by {:.3}, kick after {:.2} s, {:+.0} ms off its arrival, {} low strokes in its way",
                w[1].0 + 1.0,
                w[1].2 - w[0].2,
                w[0].2,
                w[1].2,
                w[1].1 * sec,
                w[1].0 - w[0].0 - w[0].1,
                kick,
                1000.0
                    * (kick - 0.9 / 20f64.ln() * (2.0 * f64::from((w[1].2 - w[0].2).abs())).ln()),
                hits
            );
        }
    }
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
