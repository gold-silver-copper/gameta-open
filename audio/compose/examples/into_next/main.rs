//! A drummer who hears what comes, beside the same drummer deaf, and beside
//! one with a fill written every fourth bar: one page, with and without its
//! `(into-next 4 (their guitar))`, equally loud.
//!
//! ```text
//! cargo run --release -p compose --example into_next                 ; all three, to WAV
//! cargo run --release -p compose --example into_next -- all 1 12     ; what every genre's songs come to
//! ```

use compose::pattern::measure;
use compose::vau::{self, music::What, play::Song};
use std::collections::BTreeSet;
use std::process::ExitCode;

const PAGE: &str = include_str!("listens.vau");
const HEARS: &str = "(par (loop stomp) (into-next 4 (their guitar)))";
/// The most ordinary fill there is: eighths down the kit, whatever the riff
/// does, at the end of every fourth bar.
const WRITTEN: &str = "(par (loop stomp) (loop (seq (rest 12) (grid (tom1 \"--------X-------\") (tom2 \"----------X-----\") (tom3 \"------------X---\") (snare \"--------------X-\")))))";
const RATE: f32 = compose::pattern::lower::RATE as f32;

/// A text's number: another for another text.
fn number(text: &str) -> u64 {
    (text.bytes()).fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn all(from: &str, to: &str) -> Result<(), String> {
    let whole = |s: &str| s.parse::<u64>().map_err(|e| format!("{s}: {e}"));
    for genre in vau::GENRES {
        for n in whole(from)?..=whole(to)? {
            let page = vau::page(genre, n)?;
            let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
            let said = format!("{:?}{:?}", song.music, song.versions);
            println!("{genre} {n}: {:016x} {}", number(&said), said.len());
        }
    }
    Ok(())
}

/// Its strokes and notes, a line each: who, bar, step, what, how hard.
fn noted(song: &Song) -> BTreeSet<String> {
    let line = |e: &vau::music::Event| {
        let (what, hard) = match &e.what {
            What::Note { pitch, vel, .. } => (pitch.to_string(), vel),
            What::Hit { drum, vel, .. } => (format!("{drum:?}"), vel),
            _ => return None,
        };
        let step = e.at.to_f64() * 16.0;
        let (bar, step) = (step.div_euclid(16.0) + 1.0, step.rem_euclid(16.0) + 1.0);
        let who = e.part.as_deref().unwrap_or("-");
        Some(format!(
            "{who} bar {bar:>2} step {step:>4} {what} {hard:.2}"
        ))
    };
    song.music.events.iter().filter_map(line).collect()
}

fn three() -> Result<(), String> {
    let deaf = PAGE.replace(HEARS, "(loop stomp)");
    if deaf == PAGE || deaf.contains("(into-next") {
        return Err("the page does not say the word where it should".into());
    }
    let read = |t: &str| vau::song("holes", t, vau::shelf).map_err(|e| e.to_string());
    let written = PAGE.replace(HEARS, WRITTEN);
    let songs = [
        ("3-deaf", read(&deaf)?),
        ("4-hears", read(PAGE)?),
        ("5-written", read(&written)?),
    ];
    let [(_, first), ..] = &songs;
    let was = noted(first);
    for (name, song) in &songs {
        let is = noted(song);
        println!("{name}: {} strokes and notes", is.len());
        for l in was.difference(&is) {
            println!("  gone: {l}");
        }
        for l in is.difference(&was) {
            println!("  new:  {l}");
        }
    }
    let mut takes = Vec::new();
    for (name, song) in &songs {
        let (score, said) = vau::play::score(song).map_err(|e| e.0)?;
        for s in said {
            println!("  {name}: {s}");
        }
        let audio = measure::render(&score, 5.0).map_err(|e| e.0)?;
        let loud = dsp::measure::loudness(&audio, RATE);
        let peak = 20.0 * dsp::measure::true_peak(&audio).max(1e-9).log10();
        println!("{name}: {loud:.2} LUFS, {peak:.1} dBTP");
        takes.push((name, audio, loud, peak));
    }
    // (The first two as they were given out; the third is as loud as they are.)
    let target = takes.iter().take(2).map(|t| t.2 - 1.0 - t.3);
    let target = target.fold(f32::INFINITY, f32::min);
    for (name, audio, loud, _) in takes {
        let gain = 10f32.powf((target - loud) / 20.0);
        let audio: Vec<f32> = audio.iter().map(|x| x * gain).collect();
        println!(
            "{name}.wav: {:.2} LUFS, {:.1} dBTP",
            dsp::measure::loudness(&audio, RATE),
            20.0 * dsp::measure::true_peak(&audio).max(1e-9).log10()
        );
        let path = format!("{name}.wav");
        let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&path))
            .map_err(|e| e.to_string())?;
        w.push(&audio)
            .and_then(|()| w.finish())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => three(),
        ["all", from, to] => all(from, to),
        _ => Err("into_next | into_next all FROM TO".into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
