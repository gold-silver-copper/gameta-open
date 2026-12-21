//! What a hand and a bow do to the physical strings beside drawing a long
//! note, each as a short phrase on the four sizes in turn (violin, viola,
//! cello, double bass), played through the node
//! (`instruments::node::Cello`) into a small room: for listening, beside
//! the numbers `cello-lab` prints.
//!
//! ```text
//! gestures pizzicato|tremolo|staccato|place [OUT.wav] [--play]
//! ```
//!
//! `pizzicato`: three bars a size at 90 bpm. The four open strings, low
//! to high; eight stopped notes up the three upper strings; then a
//! stopped note soft and hard, and the lowest open string soft and hard.
//!
//! `tremolo`: six bars a size at 170 bpm. The bow shaken on a note of
//! the third string, a bar soft and a bar loud; on the lowest string
//! open, a bar; on the top string a fourth up, a bar; then a bar of
//! written strokes (sixteenths, each bowed the other way) up and down
//! the third string; and the first note again, drawn plain, to compare.
//!
//! `staccato`: three bars a size at 90 bpm, the notes of `pizzicato`
//! with the bow: the four open strings, a short stroke each; eight
//! stopped notes up the three upper strings, short; then one note
//! written an eighth and the same written a quarter, both short; the
//! same drawn for a quarter, to compare; and short again, accented.
//!
//! `place`: three bars a size at 90 bpm, eight notes of 0.8 s. A note of
//! the third string drawn plain, near the bridge (sul ponticello), over
//! the fingerboard (sul tasto); the same note plain with the `TIMBRE`
//! port at 1, and at -1 (the port moves the bow less far and tilts the
//! sound as well); then the lowest string open, plain, sul ponticello,
//! sul tasto.

use std::process::ExitCode;

use dsp::MasterSettings;
use fx::desk::{Desk, Space, Track};
use instruments::node::{Cello, Drawn, cello};
use song::{Curve, Note, Song, SongBuilder};
use string_songs::{GRID, finish, seconds, sixteenths, tempo};

/// A small room: a second of tail.
const ROOM: Space = Space {
    decay: 1.0,
    size: 0.6,
    damp: 0.5,
    ..Space::PLAIN
};
/// The sizes in turn.
const SEATS: [cello::CelloPreset; 4] = [cello::VIOLIN, cello::VIOLA, cello::CELLO, cello::BASS];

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

/// Three bars of long notes, the bow in other places.
const PLACE: &[Step] = &[
    (0, 5, 2, 2.0, 0.7),
    (6, 5, 2, 2.0, 0.7),
    (12, 5, 2, 2.0, 0.7),
    (18, 5, 2, 2.0, 0.7),
    (24, 5, 2, 2.0, 0.7),
    (30, 5, 0, 0.0, 0.7),
    (36, 5, 0, 0.0, 0.7),
    (42, 5, 0, 0.0, 0.7),
];

/// Three bars of short strokes, and one drawn note.
const STACCATO: &[Step] = &[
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
    (32, 2, 2, 2.0, 0.7),
    (36, 4, 2, 2.0, 0.7),
    (40, 4, 2, 2.0, 0.7),
    (44, 4, 2, 2.0, 1.0),
];

/// Six bars of the bow shaken, of written strokes, and a plain note.
const TREMOLO: &[Step] = &[
    (0, 16, 2, 2.0, 0.4),
    (16, 16, 2, 2.0, 0.9),
    (32, 16, 0, 0.0, 0.7),
    (48, 16, 3, 5.0, 0.7),
    (64, 1, 2, 0.0, 0.7),
    (65, 1, 2, 2.0, 0.7),
    (66, 1, 2, 4.0, 0.7),
    (67, 1, 2, 5.0, 0.7),
    (68, 1, 2, 7.0, 0.7),
    (69, 1, 2, 5.0, 0.7),
    (70, 1, 2, 4.0, 0.7),
    (71, 1, 2, 2.0, 0.7),
    (72, 1, 2, 0.0, 0.7),
    (73, 1, 2, 2.0, 0.7),
    (74, 1, 2, 4.0, 0.7),
    (75, 1, 2, 5.0, 0.7),
    (76, 1, 2, 7.0, 0.7),
    (77, 1, 2, 5.0, 0.7),
    (78, 1, 2, 4.0, 0.7),
    (79, 1, 2, 2.0, 0.7),
    (80, 12, 2, 2.0, 0.7),
];

/// A phrase: its notes; how many bars a size takes of it, at how many
/// thousandths of a beat a minute; what its note of each place in it is
/// played as; and each size's level on the desk (dB: what brings the
/// four about level with one another); and where its note of each place
/// has the node's `TIMBRE` port (0: where it is).
struct Phrase {
    steps: &'static [Step],
    bars: usize,
    mbpm: u32,
    how: fn(usize, Drawn) -> Drawn,
    levels: [f32; 4],
    timbre: fn(usize) -> f32,
}

/// The phrase called `name`.
fn phrase(name: &str) -> Option<Phrase> {
    match name {
        "pizzicato" => Some(Phrase {
            steps: PIZZICATO,
            bars: 3,
            mbpm: 90_000,
            how: |_, hit| hit.pizzicato(),
            levels: [-9.0, 4.0, -5.0, -4.0],
            timbre: |_| 0.0,
        }),
        "tremolo" => Some(Phrase {
            steps: TREMOLO,
            bars: 6,
            mbpm: 170_000,
            how: |place, hit| if place < 4 { hit.tremolo() } else { hit },
            levels: [2.0, 10.0, -2.5, 0.0],
            timbre: |_| 0.0,
        }),
        "staccato" => Some(Phrase {
            steps: STACCATO,
            bars: 3,
            mbpm: 90_000,
            how: |place, hit| if place == 14 { hit } else { hit.staccato() },
            levels: [2.0, 10.0, -2.5, 0.0],
            timbre: |_| 0.0,
        }),
        "place" => Some(Phrase {
            steps: PLACE,
            bars: 3,
            mbpm: 90_000,
            how: |place, hit| match place {
                1 | 6 => hit.ponticello(),
                2 | 7 => hit.tasto(),
                _ => hit,
            },
            levels: [2.0, 10.0, -2.5, 0.0],
            timbre: |place| match place {
                3 => 1.0,
                4 => -1.0,
                _ => 0.0,
            },
        }),
        _ => None,
    }
}

/// The phrase on each size in turn, and how long that is (seconds).
fn song(name: &str) -> Result<(Song, f64), String> {
    let Phrase {
        steps,
        bars,
        mbpm,
        how,
        levels,
        timbre,
    } = phrase(name).ok_or_else(|| format!("{name}: pizzicato, tremolo, staccato or place"))?;
    let mut s = SongBuilder::new(tempo(mbpm)?);
    // (A master that presses nothing: what is soft stays soft.)
    let plain = MasterSettings {
        ratio: 1.0,
        ..MasterSettings::BAND
    };
    let desk = Desk::with_master(&mut s, ROOM, plain);
    for (k, (preset, level)) in SEATS.into_iter().zip(levels).enumerate() {
        let player = s.add(Cello::new(preset).seed(11 + 12 * k as u32));
        let track = Track {
            level,
            room: Some(-14.0),
            ..Track::PLAIN
        };
        desk.track(&mut s, player.pair(), track);
        for (place, &(step, len, string, up, loud)) in steps.iter().enumerate() {
            let at = sixteenths(k * bars * GRID + step);
            let accent = if loud >= 1.0 { 1.0 } else { 0.0 };
            let pitch = preset.size.midi(usize::from(string)) + up;
            let hit = how(place, Drawn::at(pitch).on(string).accent(accent));
            let note = Note::new(at, sixteenths(len), hit).velocity(loud);
            let port = timbre(place);
            s.note(
                player,
                if port == 0.0 {
                    note
                } else {
                    note.curve(Cello::TIMBRE, Curve::constant(port))
                },
            );
        }
    }
    let song = s.build().map_err(|e| format!("{e:?}"))?;
    Ok((song, seconds(SEATS.len() * bars, mbpm)))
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
    let done = song(name).and_then(|(song, length)| finish(&song, length, out.as_ref(), listen));
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("gestures: {e}");
            ExitCode::FAILURE
        }
    }
}
