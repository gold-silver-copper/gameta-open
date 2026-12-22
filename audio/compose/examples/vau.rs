//! Plays a song written as text.
//!
//! ```text
//! cargo run --release -p compose --example vau -- SONG.vau OUT.wav
//! cargo run --release -p compose --example vau -- --page SONG.vau    ; laid out
//! cargo run --release -p compose --example vau -- --who              ; the instruments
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
        [page, file] if page == "--page" => {
            let trees = vau::read::read(file, &read(file)?).map_err(|e| e.to_string())?;
            print!("{}", vau::read::page(&trees));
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
        [file, out] => {
            let (score, said) = vau::score(file, &read(file)?, shelf(file))?;
            for s in said {
                println!("  {s}");
            }
            let audio = measure::render(&score, 5.0).map_err(|e| e.0)?;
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
                .map_err(|e| e.to_string())?;
        }
        _ => return Err("vau SONG.vau OUT.wav | --mix SONG.vau | --write GENRE N OUT.vau | --page SONG.vau | --who".into()),
    }
    Ok(())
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
