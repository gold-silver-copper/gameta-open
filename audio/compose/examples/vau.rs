//! Plays a song written as text.
//!
//! ```text
//! cargo run --release -p compose --example vau -- SONG.vau OUT.wav
//! cargo run --release -p compose --example vau -- --render GENRE N.. [GENRE N..].. ; GENRE-N.wav each
//! cargo run --release -p compose --example vau -- --render-old GENRE N.. ; the writer before vau's
//! cargo run --release -p compose --example vau -- --page SONG.vau    ; laid out
//! cargo run --release -p compose --example vau -- --facts SONG.vau   ; what happens in it
//! cargo run --release -p compose --example vau -- --notes SONG.vau.. ; every note: who, bar, bars, pitch
//! cargo run --release -p compose --example vau -- --judge GENRE 1 20 ; what is claimed of it
//! cargo run --release -p compose --example vau -- --same GENRE 1 60 ; how much of one the last 20 told
//! cargo run --release -p compose --example vau -- --idle GENRE 1 5   ; what does nothing in it
//! cargo run --release -p compose --example vau -- --who              ; the instruments
//! cargo run --release -p compose --example vau -- --turns [cello..]  ; what is turned on them
//! ```

use compose::pattern::measure;
use compose::vau;
use std::path::Path;
use std::process::ExitCode;

/// The books beside a song, or a shelf up.
fn shelf(file: &str) -> impl Fn(&str) -> Option<String> + 'static {
    let shelf = Path::new(file).parent().unwrap_or(Path::new("")).to_owned();
    move |name| {
        let book = format!("{name}.vau");
        let beside = std::fs::read_to_string(shelf.join(&book));
        beside
            .or_else(|_| std::fs::read_to_string(shelf.join("..").join(&book)))
            .ok()
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let read = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"));
    match args {
        [who] if who == "--who" => println!("{}", vau::play::instruments().join("\n")),
        [turns, on @ ..] if turns == "--turns" => {
            let all = vau::play::instruments();
            for name in if on.is_empty() { &all[..] } else { on } {
                let (i, _) = (vau::play::instrument(name))
                    .ok_or_else(|| format!("no instrument `{name}`"))?;
                println!("{name}\n  {}", vau::turned::listed(i).join("\n  "));
            }
        }
        [page, file] if page == "--page" => {
            let trees = vau::read::read(file, &read(file)?).map_err(|e| e.to_string())?;
            print!("{}", vau::read::page(&trees));
        }
        [facts, file] if facts == "--facts" => {
            let facts = vau::facts::facts(file, &read(file)?, shelf(file))?;
            print!("{facts}");
            for c in vau::facts::judge(vau::CLAIMS, facts)? {
                println!("{}  {}", if c.holds { "holds" } else { "FAILS" }, c.said);
            }
        }
        [notes, files @ ..] if notes == "--notes" && !files.is_empty() => {
            use std::io::Write;
            let mut out = std::io::BufWriter::new(std::io::stdout().lock());
            for file in files {
                // (One that is refused says why, and the others go on.)
                let said = match read(file) {
                    Ok(text) => vau::song(file, &text, shelf(file)).map_err(|e| e.to_string()),
                    Err(e) => Err(e),
                };
                let mut lines = vec![format!("= {file}")];
                match said {
                    Ok(song) => lines.extend(song.music.events.iter().filter_map(|e| {
                        let vau::music::What::Note { pitch, .. } = e.what else {
                            return None;
                        };
                        let who = e.part.as_deref().unwrap_or("-");
                        let (at, len) = (e.at, e.len);
                        Some(format!(
                            "{who} {}/{} {}/{} {pitch}",
                            at.num(),
                            at.den(),
                            len.num(),
                            len.den()
                        ))
                    })),
                    Err(e) => lines.push(format!("! {e}")),
                }
                writeln!(out, "{}", lines.join("\n")).map_err(|e| e.to_string())?;
            }
        }
        [judge, genre, from, to] if judge == "--judge" => {
            let whole = |s: &String| s.parse::<u64>().map_err(|e| format!("{s}: {e}"));
            let mut all: Vec<(String, Vec<u64>, u64)> = Vec::new();
            for n in whole(from)?..=whole(to)? {
                let page = vau::page(genre, n)?;
                let facts = vau::facts::facts("page", &page, vau::shelf)?;
                for c in vau::facts::judge(vau::CLAIMS, facts)? {
                    let at = all.iter().position(|a| a.0 == c.said);
                    let at = at.unwrap_or_else(|| {
                        all.push((c.said.clone(), Vec::new(), 0));
                        all.len() - 1
                    });
                    if let Some(a) = all.get_mut(at) {
                        a.2 += 1;
                        if !c.holds {
                            a.1.push(n);
                        }
                    }
                }
            }
            println!("{genre}");
            for (said, broken, of) in all {
                let held = of - broken.len() as u64;
                println!("  {held:>3} of {of}  {said}  {broken:?}");
            }
        }
        [same, genre, from, to] if same == "--same" => {
            let whole = |s: &String| s.parse::<u64>().map_err(|e| format!("{s}: {e}"));
            let mut before: Vec<String> = Vec::new();
            let mut lines: std::collections::BTreeMap<String, usize> = Default::default();
            let mut each = Vec::new();
            for n in whole(from)?..=whole(to)? {
                let page = vau::page(genre, n)?;
                let last = before.get(before.len().saturating_sub(20)..);
                if before.len() >= 20 {
                    each.push(vau::weigh::known(&page, last.unwrap_or_default()));
                }
                let facts = vau::facts::facts("page", &page, vau::shelf)?;
                let own: std::collections::BTreeSet<String> = (facts.sections.into_iter())
                    .flat_map(|s| s.lines)
                    .map(|l| l.said)
                    .collect();
                for l in own {
                    *lines.entry(l).or_default() += 1;
                }
                before.push(page);
            }
            let mean = each.iter().sum::<f64>() / each.len().max(1) as f64;
            let most = each.iter().copied().fold(0.0, f64::max);
            println!("{genre}: {mean:.2} known from the last 20, at most {most:.2}");
            let mut lines: Vec<_> = lines.into_iter().collect();
            lines.sort_by_key(|l| std::cmp::Reverse(l.1));
            for (said, n) in lines.iter().take(8) {
                println!("  in {n:>3} of {}  {said}", before.len());
            }
        }
        [idle, genre, from, to] if idle == "--idle" => {
            let whole = |s: &String| s.parse::<u64>().map_err(|e| format!("{s}: {e}"));
            // (By operator: how often, how often nothing is other without it,
            // how often only the touch, and one that does nothing.)
            let mut all: std::collections::BTreeMap<String, (u32, u32, u32, String)> =
                Default::default();
            for n in whole(from)?..=whole(to)? {
                for w in vau::weigh::worth(&vau::page(genre, n)?, vau::shelf)? {
                    let a = all.entry(w.head).or_default();
                    a.0 += 1;
                    if w.touch == 0.0 {
                        a.1 += 1;
                        a.3 = format!("{n}: {}", w.said);
                    } else if w.notes == 0.0 {
                        a.2 += 1;
                    }
                }
            }
            println!("{genre}: said, nothing without it, only the touch");
            for (head, (said, nothing, touch, one)) in all {
                println!("  {head:<12} {said:>4} {nothing:>4} {touch:>4}  {one}");
            }
        }
        [write, genre, number, out] if write == "--write" => {
            let number = number.parse().map_err(|e| format!("{number}: {e}"))?;
            let piece = vau::piece(genre, number)?;
            std::fs::write(out, piece.page).map_err(|e| e.to_string())?;
            println!("{genre} {number}: {}", piece.name);
            for s in piece.steps {
                println!("  bar {:>5.1}  {}\n          -> {}", s.from + 1.0, s.said, s.wrote);
            }
        }
        [mix, file] if mix == "--mix" => {
            let song = vau::song(file, &read(file)?, shelf(file)).map_err(|e| e.to_string())?;
            let rate = compose::pattern::lower::RATE as f32;
            for p in &song.players {
                let mut alone = song.clone();
                let own =
                    |e: &vau::music::Event| e.part.is_none() || e.part.as_ref() == Some(&p.name);
                alone.music.events.retain(own);
                alone.press = (0.0, 0.0);
                let score = vau::play::score(&alone).map_err(|e| e.0)?.0;
                let audio = measure::render(&score, 1.0).map_err(|e| e.0)?;
                let bpm = score.chart.bpm.get();
                let each: Vec<String> = (score.chart.sections.iter())
                    .map(|s| {
                        let bars = (s.span.from().to_f64(), s.span.to().to_f64());
                        format!("{:>6.1}", measure::loudness(&audio, rate, bpm, bars))
                    })
                    .collect();
                println!("{:<8}{}", p.name, each.join(""));
            }
        }
        [render, genre, numbers @ ..]
            if (render == "--render" || render == "--render-old") && !numbers.is_empty() =>
        {
            // (`--render-old`: the same songs by the writer before vau.)
            let old = render == "--render-old";
            let (mut refused, mut genre) = (0, genre);
            for number in numbers {
                // (A word that is no number is the next genre.)
                let Ok(n) = number.parse::<u64>() else {
                    genre = number;
                    continue;
                };
                let made = made(old, genre, n);
                let side = if old { "a-" } else { "" };
                let out = format!("{side}{}-{number}.wav", genre.replace(' ', "-"));
                println!("{out}");
                if let Err(e) = made.and_then(|score| sounded(&score, &[], &out)) {
                    refused += 1;
                    println!("  refused: {e}");
                }
            }
            if refused > 0 {
                return Err(format!("{refused} songs refused"));
            }
        }
        [file, out] => {
            let (score, said) = vau::score(file, &read(file)?, shelf(file))?;
            sounded(&score, &said, out)?;
        }
        _ => return Err("vau SONG.vau OUT.wav | --render GENRE N.. [GENRE N..].. | --render-old GENRE N.. | --mix SONG.vau | --write GENRE N OUT.vau | --page SONG.vau | --facts SONG.vau | --notes SONG.vau.. | --judge GENRE FROM TO | --same GENRE FROM TO | --idle GENRE FROM TO | --who".into()),
    }
    Ok(())
}

/// Song `n` of a genre (written `-` for a space), by vau or (`old`) by the
/// writer before it.
fn made(old: bool, genre: &str, n: u64) -> Result<compose::pattern::score::Score, String> {
    if old {
        let g = compose::pattern::Genre::named(genre).ok_or_else(|| format!("no genre {genre}"))?;
        compose::pattern::write(g, n).map_err(|e| e.0)
    } else {
        vau::piece(&genre.replace('-', " "), n).map(|p| p.score)
    }
}

/// A song rendered to `out`, with what it measures and what its players
/// said: its length, loudness and true peak, and each section's loudness.
fn sounded(
    score: &compose::pattern::score::Score,
    said: &[String],
    out: &str,
) -> Result<(), String> {
    for s in said {
        println!("  {s}");
    }
    let audio = measure::render(score, 5.0).map_err(|e| e.0)?;
    let rate = compose::pattern::lower::RATE as f32;
    let bpm = score.chart.bpm.get();
    let peak = 20.0 * dsp::measure::true_peak(&audio).max(1e-9).log10();
    println!(
        "{:.1} s, {:.1} LUFS, {peak:.1} dBTP",
        audio.len() as f32 / 2.0 / rate,
        dsp::measure::loudness(&audio, rate)
    );
    for s in &score.chart.sections {
        let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
        let loud = measure::loudness(&audio, rate, bpm, (a, b));
        println!("  {:<9} {a:>4}..{b:<4} {loud:>6.1}", s.name);
    }
    let path = Path::new(out);
    let mut w = synth::play::wav::Writer::create_new(path).map_err(|e| e.to_string())?;
    w.push(&audio)
        .and_then(|()| w.finish())
        .map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
