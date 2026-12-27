//! Scratch: which songs hear a trim, and those that shift most, with it and without.
use compose::pattern::{lower::RATE, measure};
use compose::vau::{self, music::What, play::Song};

const ALL: &[(&str, &[&str])] = &[
    ("black metal", &["depressive", "atmospheric"]),
    ("thall", &["void", "melodeath"]),
    ("dungeon synth", &["procession", "crypt"]),
    ("baroque", &["fugue", "concerto"]),
    ("witch house", &["drag", "chapel", "static", "hex"]),
    ("trap", &["atlanta", "phonk", "pluggnb", "ukdrill"]),
    ("breakcore", &["dark", "lolicore", "melodic", "gaze"]),
];

fn made(genre: &str, style: &str, n: u64) -> Option<Song> {
    let page = vau::page_as(genre, style, n).ok()?;
    vau::song("page", &page, vau::shelf).ok()
}

/// Its players' trims, and how much of the song each sounds.
fn trims(s: &Song) -> Vec<(String, f64, f64)> {
    let end = s.music.len.0.to_f64();
    (s.players.iter())
        .filter_map(|p| {
            let t = p.turned.iter().find(|w| w.0 == "trim")?.1.still()?;
            let own = s.music.events.iter().filter(|e| e.part.as_ref() == Some(&p.name));
            let sounds: f64 = own.filter(|e| matches!(e.what, What::Note { .. })).map(|e| e.len.to_f64()).sum();
            (sounds > 0.0).then(|| (p.name.to_string(), t, sounds / end))
        })
        .collect()
}

fn heard(s: &Song) -> Vec<f32> {
    let score = vau::play::score(s).map_err(|e| e.0).unwrap().0;
    measure::render(&score, 3.0).map_err(|e| e.0).unwrap()
}

fn main() {
    let mut all = Vec::new();
    for (genre, styles) in ALL {
        for style in *styles {
            for n in 0..12 {
                let Some(s) = made(genre, style, n) else { continue };
                let t = trims(&s);
                let weight = t.iter().map(|t| t.1.abs() * t.2.min(2.0)).fold(0.0, f64::max);
                if weight > 0.0 {
                    println!("TRIM {genre}/{style} {n}: {t:.2?}");
                    all.push((weight, *genre, *style, n));
                }
            }
        }
    }
    println!("TRIMMED {} songs of {}", all.len(), 12 * ALL.iter().map(|a| a.1.len()).sum::<usize>());
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, genre, style, n) in all.iter().take(8) {
        let s = made(genre, style, *n).unwrap();
        let who = trims(&s).into_iter().max_by(|a, b| (a.1.abs() * a.2).total_cmp(&(b.1.abs() * b.2))).unwrap();
        let mut plain = s.clone();
        for p in &mut plain.players {
            p.turned.retain(|w| w.0 != "trim");
            p.sounds.retain(|w| w.0 != "trim");
        }
        let (before, after) = (heard(&plain), heard(&s));
        let loud = |x: &[f32]| dsp::measure::loudness(x, RATE as f32);
        // The most any second of the song shifts by.
        let second = 2 * RATE as usize;
        let level = |c: &[f32]| 10.0 * (c.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / c.len() as f64).max(1e-9).log10();
        let most = (before.chunks(second).zip(after.chunks(second)))
            .filter(|(a, _)| level(a) > -40.0)
            .map(|(a, b)| level(b) - level(a))
            .fold(0.0, |m: f64, d| if d.abs() > m.abs() { d } else { m });
        println!("SHIFT {genre}/{style} {n} {who:.2?}: song {:.1} to {:.1} LUFS, its most shifted second {most:+.1} dB", loud(&before), loud(&after));
        for (x, what) in [(&before, "1 before"), (&after, "2 after")] {
            let name = format!("{}-{style}-{n} - {what}.wav", genre.replace(' ', "-"));
            let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&name)).unwrap();
            w.push(x).and_then(|()| w.finish()).unwrap();
        }
    }
}
