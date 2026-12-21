//! What a hand and a bow do to the physical strings beside drawing a long
//! note, each as a short phrase on the four sizes in turn (violin, viola,
//! cello, double bass), played through the node
//! (`instruments::node::Cello`) into a small room: for listening, beside
//! the numbers `cello-lab` prints.
//!
//! ```text
//! gestures pizzicato|tremolo|staccato|place|fiddle [OUT.wav] [--play]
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
//! port at 1, and at -1 (the port moves the bow and tilts the
//! sound as well); then the lowest string open, plain, sul ponticello,
//! sul tasto.
//!
//! `fiddle`: the plucking exercise bowed twice on the same violin, plain
//! then scooping into stopped notes without vibrato.

use std::process::ExitCode;

use dsp::MasterSettings;
use fx::desk::{Desk, Space, Track};
use instruments::node::{Cello, Drawn, cello};
use song::{Beat, Curve, Note, Song, SongBuilder};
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

/// The phrase on each size in turn, and how long that is (seconds).
fn song(name: &str) -> Result<(Song, f64), String> {
    let drawn = [2.0, 10.0, -2.5, 0.0];
    let (steps, bars, mbpm, levels) = match name {
        "pizzicato" => (PIZZICATO, 3, 90_000, [-9.0, 4.0, -5.0, -4.0]),
        "tremolo" => (TREMOLO, 6, 170_000, drawn),
        "staccato" => (STACCATO, 3, 90_000, drawn),
        "place" => (PLACE, 3, 90_000, drawn),
        "fiddle" => (PIZZICATO, 3, 90_000, [2.0; 4]),
        _ => {
            return Err(format!(
                "{name}: pizzicato, tremolo, staccato, place or fiddle"
            ));
        }
    };
    let mut s = SongBuilder::new(tempo(mbpm)?);
    // (A master that presses nothing: what is soft stays soft.)
    let plain = MasterSettings {
        ratio: 1.0,
        ..MasterSettings::BAND
    };
    let desk = Desk::with_master(&mut s, ROOM, plain);
    let fiddle = [cello::VIOLIN; 2];
    let seats = if name == "fiddle" {
        &fiddle[..]
    } else {
        &SEATS[..]
    };
    for (k, (&preset, level)) in seats.iter().zip(levels).enumerate() {
        let seed = if name == "fiddle" {
            11
        } else {
            11 + 12 * k as u32
        };
        let player = s.add(Cello::new(preset).seed(seed));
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
            let plain = Drawn::at(pitch).on(string).accent(accent);
            let hit = match (name, place) {
                ("pizzicato", _) => plain.pizzicato(),
                ("tremolo", 0..=3) => plain.tremolo(),
                ("staccato", i) if i != 14 => plain.staccato(),
                ("place", 1 | 6) => plain.ponticello(),
                ("place", 2 | 7) => plain.tasto(),
                _ => plain,
            };
            let note = Note::new(at, sixteenths(len), hit).velocity(loud);
            let note = match (name, place) {
                ("place", 3) => note.curve(Cello::TIMBRE, Curve::constant(1.0)),
                ("place", 4) => note.curve(Cello::TIMBRE, Curve::constant(-1.0)),
                ("fiddle", _) if k == 1 && up > 0.0 => {
                    // 70 ms at 90 bpm. The finger cannot start below the nut.
                    let scoop =
                        Curve::new([(Beat::ZERO, -up.min(0.7)), (Beat::parts::<200>(21), 0.0)]);
                    note.curve(Cello::PITCH, scoop)
                }
                _ => note,
            };
            s.note(player, note);
        }
    }
    let song = s.build().map_err(|e| format!("{e:?}"))?;
    Ok((song, seconds(seats.len() * bars, mbpm)))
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
