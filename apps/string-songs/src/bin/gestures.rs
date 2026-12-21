//! What a hand and a bow do to the physical strings beside drawing a long
//! note, each as a short phrase on the four sizes in turn (violin, viola,
//! cello, double bass), played through the node
//! (`instruments::node::Cello`) into a small room: for listening, beside
//! the numbers `cello-lab` prints.
//!
//! ```text
//! gestures pizzicato [OUT.wav] [--play]
//! ```
//!
//! `pizzicato`: three bars a size at 90 bpm. The four open strings, low
//! to high; eight stopped notes up the three upper strings; then a
//! stopped note soft and hard, and the lowest open string soft and hard.

use std::process::ExitCode;

use dsp::MasterSettings;
use fx::desk::{Desk, Space, Track};
use instruments::node::{Cello, Drawn, cello};
use song::{Note, Song, SongBuilder};
use string_songs::{GRID, finish, seconds, sixteenths, tempo};

/// Thousandths of a beat a minute.
const MBPM: u32 = 90_000;
/// A small room: a second of tail.
const ROOM: Space = Space {
    decay: 1.0,
    size: 0.6,
    damp: 0.5,
    ..Space::PLAIN
};
/// The sizes in turn, each with its level on the desk (dB): what brings
/// the four about level with one another.
const SEATS: [(cello::CelloPreset, f32); 4] = [
    (cello::VIOLIN, -9.0),
    (cello::VIOLA, 4.0),
    (cello::CELLO, -5.0),
    (cello::BASS, -4.0),
];

/// A note of a phrase: the sixteenth it starts on, its length in
/// sixteenths, its string (lowest 0), how many semitones up that string,
/// and how loud (a velocity; at 1 it is accented too).
type Step = (usize, usize, u8, f32, f32);

/// Three bars of plucked notes.
const PIZZICATO: &[Step] = &[
    (0, 4, 0, 0.0, 0.7),
    (4, 4, 1, 0.0, 0.7),
    (8, 4, 2, 0.0, 0.7),
    (12, 4, 3, 0.0, 0.7),
    (16, 2, 1, 2.0, 0.7),
    (18, 2, 1, 4.0, 0.7),
    (20, 2, 1, 5.0, 0.7),
    (22, 2, 2, 2.0, 0.7),
    (24, 2, 2, 4.0, 0.7),
    (26, 2, 2, 5.0, 0.7),
    (28, 2, 3, 2.0, 0.7),
    (30, 2, 3, 4.0, 0.7),
    (32, 4, 2, 2.0, 0.3),
    (36, 4, 2, 2.0, 1.0),
    (40, 4, 0, 0.0, 0.3),
    (44, 4, 0, 0.0, 1.0),
];

/// A phrase: its notes, how many bars a size takes of it, and what each
/// of its notes is played as.
type Phrase = (&'static [Step], usize, fn(Drawn) -> Drawn);

/// The phrase called `name`.
fn phrase(name: &str) -> Option<Phrase> {
    match name {
        "pizzicato" => Some((PIZZICATO, 3, Drawn::pizzicato)),
        _ => None,
    }
}

/// The phrase on each size in turn, and how many bars that is.
fn song(name: &str) -> Result<(Song, usize), String> {
    let (steps, bars, how) = phrase(name).ok_or_else(|| format!("{name}: pizzicato"))?;
    let mut s = SongBuilder::new(tempo(MBPM)?);
    // (A master that presses nothing: what is soft stays soft.)
    let plain = MasterSettings {
        ratio: 1.0,
        ..MasterSettings::BAND
    };
    let desk = Desk::with_master(&mut s, ROOM, plain);
    for (k, (preset, level)) in SEATS.into_iter().enumerate() {
        let player = s.add(Cello::new(preset).seed(11 + 12 * k as u32));
        let track = Track {
            level,
            room: Some(-14.0),
            ..Track::PLAIN
        };
        desk.track(&mut s, player.pair(), track);
        for &(step, len, string, up, loud) in steps {
            let at = sixteenths(k * bars * GRID + step);
            let accent = if loud >= 1.0 { 1.0 } else { 0.0 };
            let pitch = preset.size.midi(usize::from(string)) + up;
            let hit = how(Drawn::at(pitch).on(string).accent(accent));
            s.note(player, Note::new(at, sixteenths(len), hit).velocity(loud));
        }
    }
    let song = s.build().map_err(|e| format!("{e:?}"))?;
    Ok((song, SEATS.len() * bars))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with("--"))
        .collect();
    let listen = std::env::args().any(|a| a == "--play");
    let name = args.first().map_or("pizzicato", String::as_str);
    let out = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| format!("{name}.wav"));
    let done = song(name)
        .and_then(|(song, bars)| finish(&song, seconds(bars, MBPM), out.as_ref(), listen));
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("gestures: {e}");
            ExitCode::FAILURE
        }
    }
}
