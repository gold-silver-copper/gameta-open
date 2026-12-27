//! Plays a song written as text.
//!
//! ```text
//! cargo run --release -p compose --example vau -- SONG.vau OUT.wav
//! cargo run --release -p compose --example vau -- --render GENRE N.. [GENRE N..].. ; GENRE-N.wav each
//! cargo run --release -p compose --example vau -- --page SONG.vau    ; laid out
//! cargo run --release -p compose --example vau -- --facts SONG.vau   ; what happens in it
//! cargo run --release -p compose --example vau -- --notes SONG.vau.. ; every note: who, bar, bars, pitch
//! cargo run --release -p compose --example vau -- --judge GENRE 1 20 ; what is claimed of it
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
        [render, genre, numbers @ ..] if render == "--render" && !numbers.is_empty() => {
            let (mut refused, mut genre) = (0, genre);
            for number in numbers {
                // (A word that is no number is the next genre.)
                let Ok(n) = number.parse::<u64>() else {
                    genre = number;
                    continue;
                };
                // (A genre may be written `-` for a space.)
                let made = vau::piece(&genre.replace('-', " "), n);
                let out = format!("{}-{number}.wav", genre.replace(' ', "-"));
                println!("{out}");
                if let Err(e) = made.and_then(|p| sounded(&p.score, &[], &out)) {
                    refused += 1;
                    println!("  refused: {e}");
                }
            }
            if refused > 0 {
                return Err(format!("{refused} songs refused"));
            }
        }
        [tapes, who @ ..] if tapes == "--tapes" => {
            for who in who {
                let page = format!(
                    "(phrase hook (tune (1 2) (3 2) (5 2) (4 2)))
                     (phrase print (reel 120 0.6 (lead hook)))
                     (song t (bpm 120) (key d minor) (players (lead {who}) (deck tape-deck (level 0)))
                       (section 4 full (deck (loop print))))"
                );
                let (score, said) = vau::score("t", &page, |_| None)?;
                sounded(&score, &said, &format!("{who}.wav"))?;
            }
        }
        [pages, genre, style, from, to] if pages == "--pages" => {
            let at = |s: &str| s.parse::<u64>().map_err(|e| e.to_string());
            for n in at(from)?..at(to)? {
                match vau::page_as(&genre.replace('-', " "), style, n) {
                    Ok(p) => std::fs::write(format!("{style}-{n}.vau"), p).map_err(|e| e.to_string())?,
                    Err(e) => println!("REFUSED {style} {n}: {e}"),
                }
            }
        }
        [floor, what, who @ ..] if floor == "--floor" => {
            // Whole-bar notes of a crypt, each row alone, in two octaves.
            for who in who {
                for (name, line) in [("asis", "(low (low X))"), ("low", "(low (low (low X)))")] {
                    let line = match what.as_str() {
                        "bass" => line.replace('X', "ground"),
                        _ => line.replacen("(low ", "", 1).replacen(")", "", 1).replace('X', "way"),
                    };
                    let page = format!(
                        "(phrase way (chords (1 1) (6 1) (4 1) (5 1)))
                         (phrase ground (tune (^1 4) (^3 4) (^1 4) (^5 4)))
                         (song t (bpm 57) (key f harmonic) (seed 7) (hall 5.5 2) (press 0 0) (slows 0)
                           (players (v {who} {} (room -11))) (section 4 full (over way) (v (loop {line}))))",
                        if what == "bass" { "(level 4)" } else { "(hands four) (level -4)" }
                    );
                    match vau::score("t", &page, |_| None) {
                        Ok((score, said)) => sounded(&score, &said, &format!("{what}-{who}-{name}.wav"))?,
                        Err(e) => println!("NO {what} {who} {name}: {e}"),
                    }
                }
            }
        }
        // `--static-leads FROM COUNT`: who is on static's tape, song by song.
        [leads, from, count] if leads == "--static-leads" => {
            let at = |s: &str| s.parse::<u64>().map_err(|e| e.to_string());
            for n in at(from)?..at(from)? + at(count)? {
                let Ok(p) = vau::styled("witch house", "static", n) else { continue };
                let band = p.page.split("(players").nth(1).unwrap_or("");
                let word = band.split("(lead ").nth(1).unwrap_or("").trim_start_matches('(');
                let word = word.split([' ', ')', '\n']).next().unwrap_or("?");
                let who = p.page.split(&format!("(phrase {word}")).nth(1).map_or(word, |s| {
                    s.trim_start().trim_start_matches('(').split([' ', ')', '\n']).next().unwrap_or(word)
                });
                println!("LEAD {n} {who}");
            }
        }
        // `--static OVER N..`: each song whole, and its deck alone, the deck OVER dB up.
        [stat, over, numbers @ ..] if stat == "--static" => {
            let over: f32 = over.parse().map_err(|_| "OVER is a number")?;
            for number in numbers {
                let n = number.parse::<u64>().map_err(|e| e.to_string())?;
                let p = vau::styled("witch house", "static", n)?;
                std::fs::write(format!("static-{n}.vau"), &p.page).map_err(|e| e.to_string())?;
                for alone in [false, true] {
                    let mut song = vau::song("page", &p.page, vau::shelf).map_err(|e| e.to_string())?;
                    for q in &mut song.players {
                        if &*q.name == "deck" { q.channel.level += over; }
                    }
                    if alone {
                        song.music.events.retain(|e| e.part.as_deref().is_none_or(|w| w == "deck"));
                        song.press = (0.0, 0.0);
                        // (Whoever is silent now has nothing that moves on their strip.)
                        for q in song.players.iter_mut().filter(|q| &*q.name != "deck") {
                            q.strip_goes.clear();
                            q.echoes.clear();
                        }
                    }
                    let (score, said) = vau::play::score(&song).map_err(|e| e.0)?;
                    sounded(&score, &said, &format!("static-{n}{}.wav", if alone { "-deck" } else { "" }))?;
                }
            }
        }
        [mash, from, count, most] if mash == "--mash" => {
            // Songs whose last deck reads a break that was slowed; the first `most` rendered.
            let at = |s: &str| s.parse::<u64>().map_err(|e| e.to_string());
            let (mut asked, mut found) = (0, 0);
            for n in at(from)?..at(from)? + at(count)? {
                let Ok(p) = vau::styled("breakcore", "mashcore", n) else { continue };
                asked += 1;
                if p.page.contains("(slowed 0.55)") && p.page.contains("only-cut break") {
                    found += 1;
                    println!("MASH {n}");
                    if found <= at(most)? {
                        std::fs::write(format!("mash-{n}.vau"), &p.page).map_err(|e| e.to_string())?;
                        sounded(&p.score, &[], &format!("mash-{n}.wav"))?;
                    }
                }
            }
            println!("MASH {found} of {asked}");
        }
        [solo, who @ ..] if solo == "--solo" => {
            let page = include_str!("solo.vau");
            for who in who {
                let mut song = vau::song("page", page, vau::shelf).map_err(|e| e.to_string())?;
                song.music.events.retain(|e| e.part.as_deref().is_none_or(|p| p == who.as_str()));
                let (score, said) = vau::play::score(&song).map_err(|e| e.0)?;
                sounded(&score, &said, &format!("solo-{who}.wav"))?;
            }
        }
        [pair, genre, style, numbers @ ..] if pair == "--pair" => {
            // Who is hired over 200 songs: their first word on each player's line.
            for n in 0..200 {
                let page = vau::page_as(&genre.replace('-', " "), style, n)?;
                let band = page.split("(players").nth(1).unwrap_or("").split("(section").next().unwrap_or("");
                println!("WHO {n} {}", band.split_whitespace().collect::<Vec<_>>().join(" "));
                for l in page.lines().filter(|l| l.contains("(phrase sound-of-")) {
                    println!("SOUND {n} {}", l.trim());
                }
            }
            for number in numbers {
                let n = number.parse::<u64>().map_err(|e| e.to_string())?;
                match vau::styled(&genre.replace('-', " "), style, n) {
                    Ok(p) => {
                        let out = format!("{style}-{n}");
                        std::fs::write(format!("{out}.vau"), &p.page).map_err(|e| e.to_string())?;
                        sounded(&p.score, &[], &format!("{out}.wav"))?;
                    }
                    Err(e) => println!("{style} {n} refused: {e}"),
                }
            }
        }
        [file, out] => {
            let (score, said) = vau::score(file, &read(file)?, shelf(file))?;
            sounded(&score, &said, out)?;
        }
        _ => return Err("vau SONG.vau OUT.wav | --render GENRE N.. [GENRE N..].. | --mix SONG.vau | --write GENRE N OUT.vau | --page SONG.vau | --facts SONG.vau | --notes SONG.vau.. | --judge GENRE FROM TO | --who".into()),
    }
    Ok(())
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
