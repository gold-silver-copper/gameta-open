//! Throwaway: thall songs, bar by bar.
use compose::vau::{self, Sound, music::What};
use std::collections::BTreeSet;

fn name(p: f32) -> String {
    let n = p.round() as i32;
    let c = [
        "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    format!("{}{}", c[n.rem_euclid(12) as usize], n.div_euclid(12) - 1)
}

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|x| x.parse().ok())
        .collect();
    let (from, to, full) = (a[0], a[1], a.get(2).copied().unwrap_or(u64::MAX));
    for n in from..=to {
        let page = match vau::page("thall", n) {
            Ok(p) => p,
            Err(e) => {
                println!("REFUSED {n}: {e}");
                continue;
            }
        };
        let piece = match vau::piece("thall", n) {
            Ok(p) => p,
            Err(e) => {
                println!("REFUSED {n}: {e}");
                continue;
            }
        };
        let song = vau::song("page", &page, vau::shelf).unwrap();
        let meter = song.meter.to_f64();
        let slots = (16.0 * meter).round() as usize;
        let bars = (song.music.len.0.to_f64() / meter).round() as usize;
        let style = vau::style("thall", n).unwrap_or_default();
        println!(
            "\n===== {n} {style} \"{}\" bpm {} key {} meter {meter} bars {bars}",
            piece.name,
            song.bpm,
            name(song.key as f32)
        );
        let (_, said) = vau::play::score(&song).unwrap();
        for s in said {
            println!("SAID {s}");
        }
        let verbose = n - from < full;
        if verbose {
            println!("{}", page.split("(song ").next().unwrap());
        }
        let mut heads = Vec::new();
        for t in vau::read::read("page", &page).unwrap() {
            if t.head() != Some("song") {
                continue;
            }
            for s in t
                .list()
                .unwrap()
                .iter()
                .filter(|s| s.head() == Some("section"))
            {
                heads.push(
                    s.list().unwrap()[1..]
                        .iter()
                        .map(|x| x.to_string())
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
        }
        // The onsets of each bar.
        let line = |b: usize, who: &str, what: Option<Sound>| -> String {
            let mut row = vec!['-'; slots];
            for x in piece
                .beats
                .iter()
                .filter(|x| x.who == who && what.is_none_or(|w| w == x.what))
            {
                let t = (x.at / meter * slots as f64 + 0.25).floor() as i64 - (b * slots) as i64;
                if (0..slots as i64).contains(&t) {
                    row[t as usize] = 'x';
                }
            }
            row.into_iter().collect()
        };
        // Guitars: the lowest pitch over the key at each stroke; ' where it bends.
        let guitar = |b: usize| -> String {
            let mut low: Vec<Option<(f32, f32)>> = vec![None; slots];
            for e in &song.music.events {
                if e.part.as_deref() != Some("guitars") {
                    continue;
                }
                let What::Note { pitch, bend, .. } = e.what else {
                    continue;
                };
                let t = (e.at.to_f64() * 16.0 + 0.25).floor() as i64 - (b * slots) as i64;
                if (0..slots as i64).contains(&t) {
                    let l = &mut low[t as usize];
                    if l.is_none_or(|x| pitch < x.0) {
                        *l = Some((pitch, bend));
                    }
                }
            }
            low.iter()
                .map(|x| match x {
                    None => "-".to_owned(),
                    Some((p, bend)) => {
                        let d = (p.round() as i32 - song.key).rem_euclid(12);
                        format!(
                            "{}{}",
                            char::from_digit(d as u32, 12).unwrap(),
                            if *bend == 0.0 { "" } else { "~" }
                        )
                    }
                })
                .collect()
        };
        let mut k = 0;
        let mut riffs = BTreeSet::new();
        let (mut played, mut empty) = (0, Vec::new());
        let starts: Vec<(usize, String)> = song
            .music
            .events
            .iter()
            .filter_map(|e| match &e.what {
                What::Section { role, heat } => Some((
                    (e.at.to_f64() / meter).round() as usize,
                    format!("{role} {heat:.2}"),
                )),
                _ => None,
            })
            .collect();
        for b in 0..bars {
            if let Some((_, r)) = starts.get(k).filter(|s| s.0 == b) {
                println!(
                    "-- bar {} {r}: {}",
                    b + 1,
                    heads.get(k).cloned().unwrap_or_default()
                );
                k += 1;
            }
            let g = guitar(b);
            let shape = line(b, "guitars", None);
            if shape.contains('x') {
                played += 1;
                riffs.insert(shape);
            }
            let news = piece
                .beats
                .iter()
                .any(|x| (x.at / meter + 0.01).floor() as usize == b);
            if !news {
                empty.push(b + 1);
            }
            if verbose {
                let lead: Vec<String> = song
                    .music
                    .events
                    .iter()
                    .filter(|e| {
                        e.part.as_deref() == Some("lead")
                            && (e.at.to_f64() / meter + 1e-6).floor() as usize == b
                    })
                    .filter_map(|e| match e.what {
                        What::Note { pitch, .. } => {
                            Some(format!("{}:{:.2}", name(pitch), e.len.to_f64() * 4.0))
                        }
                        _ => None,
                    })
                    .collect();
                println!(
                    "{:>3} g {g} k {} s {} b {} l {}",
                    b + 1,
                    line(b, "drums", Some(Sound::Kick)),
                    line(b, "drums", Some(Sound::Snare)),
                    line(b, "bass", None),
                    lead.join(" ")
                );
            }
        }
        println!(
            "SUM {n} {style}: {} different guitar bars in {played}; nothing struck in {empty:?}",
            riffs.len()
        );
        // Bars where drums and guitars both play and the snare does not blast.
        let (mut kicks, mut locked, mut strokes, mut metal, mut late) = (0, 0, 0, 0, 0);
        let mut seen = BTreeSet::new();
        let mut leads = BTreeSet::new();
        for b in 0..bars {
            let (g, k, s) = (
                line(b, "guitars", None),
                line(b, "drums", Some(Sound::Kick)),
                line(b, "drums", Some(Sound::Snare)),
            );
            if !g.contains('x') {
                continue;
            }
            if seen.insert(g.clone()) && 2 * b >= bars {
                late += 1;
            }
            if g.contains('-') {
                metal += 1;
                strokes += g.matches('x').count();
            }
            if s.matches('x').count() > 3 {
                continue;
            }
            for (x, y) in g.chars().zip(k.chars()).filter(|p| p.1 == 'x') {
                let _ = y;
                kicks += 1;
                locked += usize::from(x == 'x');
            }
        }
        // How much of a full section, bar for bar, is what was just played.
        let rows = |k: usize| -> BTreeSet<(i64, String, i64)> {
            let a = starts[k].0 as f64 * meter;
            let b = starts.get(k + 1).map_or(bars as f64, |s| s.0 as f64) * meter;
            let before = |x: &&vau::Beat| x.at >= a - 1e-3 && x.at < b - 1e-3;
            (piece.beats.iter().filter(before))
                .map(|x| {
                    let what = match x.what {
                        Sound::Kick => -1,
                        Sound::Snare => -2,
                        Sound::Drum => -3,
                        Sound::Note(p) => p.round() as i64,
                    };
                    (
                        ((x.at - a) * 48.0 + 0.3).floor() as i64,
                        x.who.clone(),
                        what,
                    )
                })
                .collect()
        };
        for k in 1..starts.len() {
            if !starts[k].1.starts_with("full") {
                continue;
            }
            let end = |k: usize| starts.get(k + 1).map_or(bars, |s| s.0) - starts[k].0;
            let most = (end(k).min(end(k - 1)) as f64 * meter * 48.0) as i64;
            let cut = |s: BTreeSet<(i64, String, i64)>| {
                s.into_iter()
                    .filter(|x| x.0 < most)
                    .collect::<BTreeSet<_>>()
            };
            let (x, y) = (cut(rows(k)), cut(rows(k - 1)));
            let same = 200 * x.intersection(&y).count() / (x.len() + y.len()).max(1);
            println!("DROP {n} {style} bar {} {same}", starts[k].0 + 1);
        }
        for e in &song.music.events {
            if let (Some("lead"), What::Note { pitch, .. }) = (e.part.as_deref(), &e.what) {
                leads.insert(pitch.round() as i32);
            }
        }
        println!(
            "MET {n} {style}: {:.2} different of guitar bars, {late} first heard in the second half, {:.1} strokes a riff bar, {:.2} of kicks on a guitar stroke, {} lead pitches",
            riffs.len() as f64 / played.max(1) as f64,
            strokes as f64 / metal.max(1) as f64,
            locked as f64 / kicks.max(1) as f64,
            leads.len()
        );
    }
}
