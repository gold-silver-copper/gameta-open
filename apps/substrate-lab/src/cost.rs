//! What playing costs (`--cost`): each instrument node alone, and each etude
//! wet and dry, rendered through the engine, as microseconds of work a
//! second of sound and how many times faster than it plays. Reported, never
//! held to anything.

use crate::etudes::{self, ETUDES, RATE, sixteenths};
use synth::instruments::node::guitar::{Guitar, Pick};
use synth::instruments::node::kit::{Drum, Kit, Stroke};
use synth::instruments::node::pad::{Pad, Swell};
use synth::instruments::node::wobble::{Wobble, Wub};
use synth::instruments::node::{guitar, kit, pad, wobble};
use synth::song::{Beat, Kind, NodeRef, Note, Song, SongBuilder};
use std::time::Instant;

/// Seconds of sound each is rendered for, and how many times (the best kept).
const SECONDS: usize = 8;
const ROUNDS: usize = 3;

/// The best of [`ROUNDS`] renders of `song`: microseconds of work a second of
/// sound.
fn time(song: &Song) -> Result<f64, String> {
    let frames = SECONDS * RATE as usize;
    let mut best = f64::INFINITY;
    for _ in 0..ROUNDS {
        let t = Instant::now();
        let out = synth::mixer::render(song, frames, 2).map_err(|e| format!("{e:?}"))?;
        let took = t.elapsed().as_secs_f64();
        std::hint::black_box(out);
        best = best.min(took);
    }
    Ok(best * 1e6 / SECONDS as f64)
}

/// A song of one node, its outputs summed onto two channels, its notes
/// written by `write` on sixteenths at 130 bpm.
fn solo<K: Kind + Clone>(
    recipe: K,
    write: impl Fn(&mut SongBuilder, NodeRef<K>) -> Result<(), String>,
) -> Result<Song, String> {
    let map = etudes::map(etudes::THALL.mbpm)?;
    let mut s = SongBuilder::new(map);
    let outs = recipe.shape().audio_out;
    let n = s.add(recipe);
    for o in 0..outs {
        s.output(n, o, o % 2);
    }
    write(&mut s, n)?;
    s.build().map_err(|e| format!("{e:?}"))
}

/// The cost table, a line a song.
pub fn report() -> Result<Vec<String>, String> {
    let all = (SECONDS * 130 * 4) / 60;
    let mut lines = vec![format!(
        "what\tus_per_second\ttimes_realtime\t({SECONDS} s at {RATE} Hz, best of {ROUNDS})"
    )];
    let mut row = |name: &str, song: &Song| -> Result<(), String> {
        let us = time(song)?;
        lines.push(format!("{name}\t{us:.0}\t{:.0}", 1e6 / us.max(1e-9)));
        Ok(())
    };
    let chugs = solo(Guitar::with(guitar::THALL.patch), |s, g| {
        for n in (0..all).step_by(2) {
            let chug = Note::new(sixteenths(n), Beat::parts::<16>(3), Pick::at(30.0));
            s.note(g, chug);
        }
        Ok(())
    })?;
    row("guitar (thall, a chug an eighth)", &chugs)?;
    let chords = solo(Guitar::with(guitar::THALL.patch), |s, g| {
        for n in (0..all).step_by(8) {
            for p in [30.0, 37.0, 43.0, 49.0, 54.0, 58.0] {
                s.note(g, Note::new(sixteenths(n), sixteenths(8), Pick::at(p)));
            }
        }
        Ok(())
    })?;
    row("guitar (thall, six-string chords a half bar)", &chords)?;
    let kit16 = solo(Kit::new(kit::STAGE), |s, k| {
        for n in 0..all {
            let drum = match n % 8 {
                0 | 3 | 6 => Drum::Kick,
                4 => Drum::Snare,
                _ => Drum::Hat,
            };
            s.note(k, Note::new(sixteenths(n), sixteenths(1), Stroke::of(drum)));
        }
        Ok(())
    })?;
    row("kit (a stroke a sixteenth)", &kit16)?;
    let wubs = solo(Wobble::new(wobble::GROWL), |s, w| {
        for n in (0..all).step_by(8) {
            let hit = Wub {
                pitch: 30.0,
                mouth: dsp::wobble::Mouth::TwoWubs,
            };
            s.note(w, Note::new(sixteenths(n), sixteenths(8), hit));
        }
        Ok(())
    })?;
    row("wobble (growl, a wub note a half bar)", &wubs)?;
    let pads = solo(Pad::with(pad::DARK.pad), |s, p| {
        for pitch in [54.0, 61.0, 66.0, 70.0] {
            s.note(
                p,
                Note::new(sixteenths(0), sixteenths(all), Swell { pitch }),
            );
        }
        Ok(())
    })?;
    row("pad (dark, four voices held)", &pads)?;
    // Each kind of the catalogue: its first row's tour phrase (two bars and
    // a bar's rest) through a strip of the desk and its master.
    let mut kinds: Vec<&str> = Vec::new();
    for e in synth::instruments::node::catalogue() {
        if kinds.contains(&e.kind()) {
            continue;
        }
        kinds.push(e.kind());
        let what = format!("{} ({}: its tour phrase, desk)", e.name(), e.kind());
        let (song, _, _) = crate::tour::song(&[e])?;
        row(&what, &song)?;
    }
    let (tour, played, _) = crate::tour::song(&crate::tour::rows())?;
    let what = format!(
        "the tour ({} rows, desk; its first {SECONDS} s)",
        played.len()
    );
    row(&what, &tour)?;
    for e in ETUDES {
        let wet = etudes::song(e)?;
        let dry = wet.dry().map_err(|err| format!("{err:?}"))?;
        row(
            &format!("etude {} wet (whole band, desk, master)", e.name),
            &wet,
        )?;
        row(&format!("etude {} dry", e.name), &dry)?;
    }
    Ok(lines)
}
