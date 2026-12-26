//! A band whose players are programs that listen, beside the same tune as
//! sections of loops: `song.grift` played by [`band`], and `loops.vau`. Both
//! are given to the same players (those of the page) and leave as loud.
//!
//! ```text
//! cargo run --release -p compose --example musicians        ; both, to WAV
//! cargo run --release -p compose --example musicians -- mix ; and each player's own level
//! ```

mod band;

use band::What as Played;
use compose::pattern::measure;
use compose::pattern::time::{Q, Refused};
use compose::vau::music::{Air, Event, Length, Music, Pull, What};
use compose::vau::play::Song;
use compose::vau::read::At;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Instant;
use synth::instruments::node::Drum;

const SONG: &str = include_str!("song.grift");
const LOOPS: &str = include_str!("loops.vau");
const RATE: f32 = compose::pattern::lower::RATE as f32;

fn bars(ticks: i64) -> Result<Q, Refused> {
    Q::bars(ticks).over(Q::bars(band::BAR))
}

fn drum(name: &str) -> Option<Drum> {
    Some(match name {
        "kick" => Drum::Kick,
        "snare" => Drum::Snare,
        "ghost" => Drum::Ghost,
        "hats" => Drum::Hat,
        "open-hat" => Drum::OpenHat,
        "ride" => Drum::Ride,
        "crash" => Drum::Crash,
        "china" => Drum::China,
        "tom1" => Drum::HighTom,
        "tom2" => Drum::MidTom,
        "tom3" => Drum::FloorTom,
        _ => return None,
    })
}

/// What the band played, as the engine takes a page's music. (The engine
/// wants to be told of a section: it is one, from the first bar to the last.)
fn music(played: &band::Played) -> Result<Music, Refused> {
    let len = bars(played.end)?;
    let mut out = Music::rest(len);
    out.len = Length(len);
    let event = |at, len, part: Option<Rc<str>>, what| Event {
        at,
        len,
        part,
        what,
        by: At {
            file: "song.grift".into(),
            line: 1,
            col: 1,
        },
        light: None,
        line: None,
        pull: Pull::Free,
    };
    let whole = What::Section {
        role: "full".into(),
        heat: 0.9,
    };
    out.events.push(event(Q::ZERO, len, None, whole));
    for n in &played.notes {
        let vel = n.force as f32 / 100.0;
        let what = match n.what {
            Played::Drum(d) => match drum(d) {
                Some(drum) => What::Hit {
                    drum,
                    vel,
                    tune: 0.0,
                    air: Air::default(),
                },
                None => continue,
            },
            Played::Pitch(from, to) => What::Note {
                pitch: from as f32,
                vel,
                joined: false,
                short: n.length <= band::STEP,
                accent: n.force >= 90,
                bend: (to - from) as f32,
                air: Air::default(),
            },
        };
        let long = if matches!(n.what, Played::Drum(_)) {
            band::STEP
        } else {
            n.length
        };
        let who = Some(n.who.as_str().into());
        out.events
            .push(event(bars(n.at)?, bars(long.max(1))?, who, what));
    }
    out.events.sort_by_key(|e| e.at);
    Ok(out)
}

fn rendered(song: &Song) -> Result<Vec<f32>, Refused> {
    let (score, said) = compose::vau::play::score(song)?;
    for s in said.iter().filter(|s| !s.contains("never plays")) {
        println!("  {s}");
    }
    measure::render(&score, 5.0)
}

/// Every note as the engine is given it: who, when, for how long (ticks), what.
fn noted(song: &Song) -> String {
    let ticks = |q: Q| (q.to_f64() * band::BAR as f64).round() as i64;
    let mut out = String::new();
    for e in &song.music.events {
        let what = match &e.what {
            What::Note { pitch, .. } => pitch.to_string(),
            What::Hit { drum, .. } => format!("{drum:?}"),
            _ => continue,
        };
        let who = e.part.as_deref().unwrap_or("-");
        out += &format!("{who} {} {} {what}\n", ticks(e.at), ticks(e.len));
    }
    out
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// Each player's own loudness, alone and unpressed, eight bars at a time.
fn mixed(song: &Song) -> Result<(), Refused> {
    let end = song.music.len.0.floor();
    for p in &song.players {
        let mut alone = song.clone();
        let own = |e: &Event| e.part.is_none() || e.part.as_ref() == Some(&p.name);
        alone.music.events.retain(own);
        alone.press = (0.0, 0.0);
        let audio = rendered(&alone)?;
        let each: Vec<String> = (0..end)
            .step_by(8)
            .map(|b| {
                let span = (b as f64, (b + 8).min(end) as f64);
                let loud = measure::loudness(&audio, RATE, f64::from(song.bpm), span);
                format!("{loud:>6.1}")
            })
            .collect();
        println!("  {:<8}{}", p.name, each.join(" "));
    }
    Ok(())
}

fn written(path: &str, audio: &[f32]) -> Result<(), String> {
    let path = std::path::Path::new(path);
    let mut w = synth::play::wav::Writer::create_new(path).map_err(|e| e.to_string())?;
    w.push(audio)
        .and_then(|()| w.finish())
        .map_err(|e| e.to_string())
}

fn run() -> Result<(), String> {
    let mix = std::env::args().nth(1).is_some_and(|a| a == "mix");
    let mut took = Vec::new();
    let mut played = band::Played::default();
    for _ in 0..30 {
        let from = Instant::now();
        played = band::played("song.grift", SONG)?;
        took.push(from.elapsed().as_secs_f64() * 1e3);
    }
    took.sort_by(f64::total_cmp);
    println!(
        "grift: {} notes, {} turns, {} bytes at most; {:.2?} ms at least, {:.2?} in the middle, {:.2} to start grift",
        played.notes.len(),
        played.turns,
        played.bytes,
        took.first(),
        took.get(took.len() / 2),
        played.start,
    );
    std::fs::write("band.txt", band::lines(&played)).map_err(|e| e.to_string())?;
    for w in &played.rewritings {
        let bar = w.at as f64 / band::BAR as f64 + 1.0;
        println!("  bar {bar:>5.2} {} rewrites {}: {}", w.who, w.part, w.text);
    }
    let said: Vec<String> = (played.said.iter())
        .map(|s| {
            let line = s.line.map_or("new".to_owned(), |l| l.to_string());
            format!("{}:{line}", s.at / band::BAR + 1)
        })
        .collect();
    println!("  bars said, and their lines: {}", said.join(" "));

    let from = Instant::now();
    let loops = compose::vau::song("loops.vau", LOOPS, compose::vau::shelf);
    let loops = loops.map_err(|e| e.to_string())?;
    println!("vau: {:.2} ms", from.elapsed().as_secs_f64() * 1e3);
    let mut band = loops.clone();
    band.name = "last word".into();
    band.music = music(&played).map_err(|e| e.0)?;

    let mut takes = Vec::new();
    for (name, song) in [("1-loops", &loops), ("2-band", &band)] {
        let end = song.music.len.0.to_f64();
        println!(
            "{name}: {end} bars, {:.1} s",
            end * 240.0 / f64::from(song.bpm)
        );
        if mix {
            mixed(song).map_err(|e| e.0)?;
        }
        std::fs::write(format!("{name}.txt"), noted(song)).map_err(|e| e.to_string())?;
        let audio = rendered(song).map_err(|e| e.0)?;
        let loud = dsp::measure::loudness(&audio, RATE);
        let peak = db(dsp::measure::true_peak(&audio));
        println!("  {loud:.1} LUFS, {peak:.1} dBTP");
        let each: Vec<String> = (0..end as i64)
            .step_by(4)
            .map(|b| {
                let span = (b as f64, b as f64 + 4.0);
                let loud = measure::loudness(&audio, RATE, f64::from(song.bpm), span);
                format!("{loud:.0}")
            })
            .collect();
        println!("  every four bars: {}", each.join(" "));
        takes.push((name, audio, loud, peak));
    }
    // (As loud as both can be with their peaks under -1 dB.)
    let target = takes.iter().map(|t| t.2 - 1.0 - t.3);
    let target = target.fold(f32::INFINITY, f32::min);
    for (name, audio, loud, _) in takes {
        let gain = 10f32.powf((target - loud) / 20.0);
        let audio: Vec<f32> = audio.iter().map(|x| x * gain).collect();
        println!(
            "{name}.wav: {:.2} LUFS, {:.1} dBTP",
            dsp::measure::loudness(&audio, RATE),
            db(dsp::measure::true_peak(&audio))
        );
        written(&format!("{name}.wav"), &audio)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
