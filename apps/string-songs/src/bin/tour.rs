//! A tour of every stringed instrument there is a model of: each plays two
//! bars of one tune alone over the same quiet backing, then all of them
//! play together.
//!
//! ```text
//! tour [OUT.wav] [--play]
//! ```
//!
//! At 84 bpm over Dm Bb F C Gm Dm Bb A, in the order it prints:
//!
//! - bowed: violin, viola, cello, double bass, fiddle, erhu;
//! - plucked: oud, kanun, tres, tambura, nylon guitar, kora, koto, tanpura,
//!   sitar, upright bass;
//! - keyed: grand piano, harpsichord, clavinet;
//! - electric: clean guitar, lead guitar, bass guitar.
//!
//! The backing under the solos is a plucked double bass and a violin and a
//! viola bowed over the fingerboard. The finale is twelve bars of everyone
//! and a D major chord built up from the bottom.

use std::cell::{Cell, RefCell};
use std::process::ExitCode;

use dsp::cello::{Ask, Bowing};
use dsp::{Keystroke, MasterSettings, Pluck};
use ::synth::fx::desk::{Desk, Track};
use ::synth::instruments::Played;
use ::synth::instruments::node::{
    Clavinet, Fingered, FmSynth, Grand, Guitar, Hands, Harpsichord, Keyed, Lutes, Nylon,
    Pick, Plucked, Tone, cello, guitar, levels, struck, synth,
};
use ::synth::song::{Beat, Kind, NodeRef, Note, Pair, Song, SongBuilder};
use string_songs::{
    ANSWER, Chord, GRID, HALL, ROUND, Step, TUNE, asked, broken, finish, seconds, sixteenths,
    swell, tempo,
};

/// Thousandths of a beat a minute.
const MBPM: u32 = 84_000;
/// Bars a solo lasts: one phrase of the tune.
const SPOT: usize = 2;
/// Bars of everyone together, and of the last chord.
const FINALE: usize = 12;
const CLOSE: usize = 2;

/// What each instrument's strip is moved by (dB) so the solos on this tune,
/// in these registers, are about as loud as each other: measured on the
/// rendered tour.
const TRIMS: &[(&str, f32)] = &[
    ("viola", -1.5),
    ("cello", -1.0),
    ("double bass", 1.5),
    ("fiddle", -1.0),
    ("oud", 0.5),
    ("kanun", -5.5),
    ("tres", 2.5),
    ("tambura", -3.0),
    // (The guitar is at the top of what a fader gives: 24 dB.)
    ("nylon guitar", 2.5),
    ("kora", 2.0),
    ("koto", 2.5),
    ("tanpura", -2.0),
    ("sitar", -0.5),
    ("upright", 1.0),
    ("grand piano", 2.5),
    ("harpsichord", -1.5),
    ("clean", 3.5),
    ("lead guitar", -0.5),
    ("bassgtr", 1.5),
];

/// Everything in the finale is played this much softer than written: twenty
/// two instruments together are loud.
const TOGETHER: f32 = 0.5;

/// A bowed instrument: who plays it, over the fingerboard or not, where on the
/// stage (its trim and its pan), and its line as it is written.
struct Bowed {
    preset: cello::CelloPreset,
    seed: u32,
    soft: bool,
    at: Cell<(f32, f32)>,
    line: RefCell<Vec<(Beat, Beat, Ask)>>,
}

impl Bowed {
    fn new(preset: cello::CelloPreset, seed: u32, soft: bool, at: (f32, f32)) -> Bowed {
        let (at, line) = (Cell::new(at), RefCell::default());
        Bowed { preset, seed, soft, at, line }
    }
}

/// An instrument in the song, by the kind of node it is.
#[derive(Clone, Copy)]
enum Voice<'a> {
    Bow(&'a Bowed),
    Hand(NodeRef<Hands>),
    Lute(NodeRef<Lutes>),
    Nylon(NodeRef<Nylon>),
    Grand(NodeRef<Grand>),
    Harpsichord(NodeRef<Harpsichord>),
    Clavinet(NodeRef<Clavinet>),
    Fm(NodeRef<FmSynth>),
    Guitar(NodeRef<Guitar>),
}

/// How a note is played, where its instrument can.
#[derive(Clone, Copy, PartialEq)]
enum Touch {
    /// A drawn bow, a pluck, a key.
    Plain,
    /// Slurred on from the note before (the erhu).
    Slurred,
    /// A tremolo: the bow or the plectrum back and forth while it lasts.
    Shaken,
    /// A bowed string plucked.
    Pizzicato,
}

impl Voice<'_> {
    /// One note, `len` sixteenths from sixteenth `at` of the song.
    fn sound(
        self,
        s: &mut SongBuilder,
        (at, len): (usize, usize),
        (pitch, touch): (f32, Touch),
        loud: f32,
    ) {
        let (at, len) = (sixteenths(at), sixteenths(len));
        let pluck = if touch == Touch::Shaken {
            Pluck::Tremolo
        } else {
            Pluck::Note
        };
        match self {
            Voice::Bow(b) => {
                let ask = Ask {
                    bowing: match touch {
                        Touch::Shaken => Bowing::Tremolo,
                        Touch::Pizzicato => Bowing::Plucked,
                        Touch::Plain | Touch::Slurred => Bowing::Long,
                    },
                    slur: touch == Touch::Slurred,
                    loud: cello::loud(loud),
                    vibrato: 0.6,
                    ..Ask::new(0.0, 0.0, pitch)
                };
                b.line.borrow_mut().push((at, len, ask));
            }
            Voice::Hand(n) => {
                let tone = if touch == Touch::Slurred {
                    Tone::at(pitch).legato()
                } else {
                    Tone::at(pitch)
                };
                s.note(n, Note::new(at, len, tone).velocity(loud));
            }
            Voice::Lute(n) => {
                let hit = Plucked { pitch, pluck };
                s.note(n, Note::new(at, len, hit).velocity(loud));
            }
            Voice::Nylon(n) => {
                let hit = Fingered::Note { pitch, pluck };
                s.note(n, Note::new(at, len, hit).velocity(loud));
            }
            Voice::Grand(n) => {
                let hit = Keyed {
                    pitch,
                    touch: Keystroke::Note,
                };
                s.note(n, Note::new(at, len, hit).velocity(loud));
            }
            Voice::Harpsichord(n) => {
                let hit = Keyed {
                    pitch,
                    touch: Keystroke::Note,
                };
                s.note(n, Note::new(at, len, hit).velocity(loud));
            }
            Voice::Fm(n) => s.note(n, Note::new(at, len, Tone::at(pitch)).velocity(loud)),
            Voice::Clavinet(n) => s.note(n, Note::new(at, len, Tone::at(pitch)).velocity(loud)),
            Voice::Guitar(n) => s.note(n, Note::new(at, len, Pick::at(pitch)).velocity(loud)),
        }
    }
}

/// How an instrument takes its solo.
#[derive(Clone, Copy, PartialEq)]
enum Solo {
    /// The tune as written.
    Tune,
    /// Each note after a bar's first slurred on.
    Slurred,
    /// The tune's long notes as tremolos.
    Shaken,
    /// The tune over a broken chord in the left hand.
    TwoHands,
}

/// One of the tour's instruments: its family and name, where the tune sits
/// on it (semitones from where it is written) and how it plays it.
#[derive(Clone, Copy)]
struct Player<'a> {
    family: &'static str,
    name: &'static str,
    voice: Voice<'a>,
    shift: f32,
    solo: Solo,
}

/// Everyone, in the order they are heard, and the backing under them.
struct Players<'a> {
    all: Vec<Player<'a>>,
    /// The backing: a plucked bass and two held inner voices.
    under: [Voice<'a>; 3],
}

impl<'a> Players<'a> {
    fn named(&self, name: &str) -> Result<Voice<'a>, String> {
        let found = self.all.iter().find(|p| p.name == name);
        found
            .map(|p| p.voice)
            .ok_or_else(|| format!("nobody is called {name}"))
    }
}

/// The sound `from` on a strip of `desk` at `name`'s catalogue level (the
/// level that makes the instruments about as loud as each other), its trim
/// here ([`TRIMS`]) and `trim` dB more, at `pan`.
fn strip(s: &mut SongBuilder, desk: &Desk, from: Pair, name: &str, (trim, pan): (f32, f32)) {
    let here = TRIMS.iter().find(|(n, _)| *n == name).map_or(0.0, |t| t.1);
    let track = Track {
        level: levels::of(name).unwrap_or(0.0) + here + trim,
        pan,
        room: Some(-12.0),
        ..Track::PLAIN
    };
    desk.track(s, from, track);
}

/// `recipe` added, on a strip of its own ([`strip`]).
fn seat<K: Kind + 'static>(
    s: &mut SongBuilder,
    desk: &Desk,
    recipe: K,
    name: &str,
    place: (f32, f32),
) -> NodeRef<K> {
    let node = s.add(recipe);
    strip(s, desk, node.pair(), name, place);
    node
}

/// Everyone seated on `desk`.
fn players<'a>(s: &mut SongBuilder, desk: &Desk, bows: &'a [Bowed; 8]) -> Players<'a> {
    let mut all = Vec::new();
    let mut add = |family, name, voice, shift, solo| {
        all.push(Player {
            family,
            name,
            voice,
            shift,
            solo,
        });
    };
    // Each across the stage in turn; the basses in the middle.
    let mut place = 0usize;
    let mut pan = |low: bool| {
        place += 1;
        if low {
            0.0
        } else {
            [-0.25, 0.15, -0.1, 0.25, -0.15, 0.1]
                .get(place % 6)
                .copied()
                .unwrap_or(0.0)
        }
    };
    let [violin, viola, cello, bass, fiddle, under @ ..] = bows;
    for (b, shift) in [(violin, 0.0), (viola, -12.0), (cello, -24.0), (bass, -24.0), (fiddle, 0.0)] {
        b.at.set((0.0, pan(shift < -12.0 && b.preset.name != "cello")));
        add("bowed", b.preset.name, Voice::Bow(b), shift, Solo::Tune);
    }
    let erhu = seat(s, desk, Hands::new(Played::Erhu), "erhu", (0.0, pan(false)));
    add("bowed", "erhu", Voice::Hand(erhu), 12.0, Solo::Slurred);
    for (preset, shift, solo) in [
        (struck::OUD, -12.0, Solo::Tune),
        (struck::KANUN, 12.0, Solo::Shaken),
        (struck::TRES, 0.0, Solo::Tune),
        (struck::TAMBURA, 0.0, Solo::Shaken),
    ] {
        let node = seat(s, desk, Lutes::new(preset), preset.name, (0.0, pan(false)));
        add("plucked", preset.name, Voice::Lute(node), shift, solo);
    }
    let nylon = seat(s, desk, Nylon::new(), "nylon guitar", (0.0, pan(false)));
    add("plucked", "nylon guitar", Voice::Nylon(nylon), 0.0, Solo::Tune);
    for played in [Played::Kora, Played::Koto] {
        let node = seat(s, desk, Hands::new(played), played.name(), (0.0, pan(false)));
        add("plucked", played.name(), Voice::Hand(node), 0.0, Solo::Tune);
    }
    for (preset, name, shift) in [
        (synth::TANPURA, "tanpura", -12.0),
        (synth::SITAR, "sitar", 0.0),
        (synth::UPRIGHT, "upright", -24.0),
    ] {
        let at = (0.0, pan(name == "upright"));
        let node = seat(s, desk, FmSynth::new(preset), name, at);
        add("plucked", name, Voice::Fm(node), shift, Solo::Tune);
    }
    let grand = seat(s, desk, Grand::new(), "grand piano", (0.0, pan(false)));
    add("keyed", "grand piano", Voice::Grand(grand), 0.0, Solo::TwoHands);
    let harpsichord = Harpsichord::new();
    let node = seat(s, desk, harpsichord, "harpsichord", (0.0, pan(false)));
    add("keyed", "harpsichord", Voice::Harpsichord(node), 0.0, Solo::TwoHands);
    let node = seat(s, desk, Clavinet::new(), "clavinet", (0.0, pan(false)));
    add("keyed", "clavinet", Voice::Clavinet(node), 0.0, Solo::TwoHands);
    for (preset, name, shift) in [
        (guitar::CLEAN, "clean guitar", 0.0),
        (guitar::LEAD_GUITAR, "lead guitar", 12.0),
        (guitar::BASSGTR, "bass guitar", -24.0),
    ] {
        let at = (0.0, pan(shift < -12.0));
        // (A guitar's sound is its amp's: the rig its preset is heard through.)
        let (node, sound) = guitar::rigged(s, Guitar::with(preset.patch));
        strip(s, desk, sound, preset.name, at);
        add("electric", name, Voice::Guitar(node), shift, Solo::Tune);
    }
    Players {
        all,
        under: under.each_ref().map(Voice::Bow),
    }
}

/// The round's bar that bar `bar` of the song is on: its chord, its bar of
/// the tune and of the answer.
fn on(bar: usize) -> Option<(Chord, &'static [Step], &'static [Step])> {
    let at = bar % ROUND.len();
    Some((
        ROUND.get(at).copied()?,
        TUNE.get(at).copied()?,
        ANSWER.get(at).copied()?,
    ))
}

/// The backing's bar: the bass plucked on one and three, the inner voices
/// held over the fingerboard.
fn backing(s: &mut SongBuilder, [bass, high, mid]: [Voice<'_>; 3], bar: usize, c: Chord) {
    let at = bar * GRID;
    for step in [0, 8] {
        bass.sound(s, (at + step, 8), (c.bass, Touch::Pizzicato), 0.75);
    }
    high.sound(s, (at, GRID), (c.second, Touch::Plain), 0.5);
    mid.sound(s, (at, GRID), (c.viola, Touch::Plain), 0.5);
}

/// Solo `index`: two bars of the tune on `p`, where the tune sits on it.
fn spot(s: &mut SongBuilder, p: Player<'_>, index: usize, under: [Voice<'_>; 3]) {
    for bar in index * SPOT..(index + 1) * SPOT {
        let Some((c, tune, _)) = on(bar) else {
            continue;
        };
        backing(s, under, bar, c);
        let at = bar * GRID;
        for (i, &(step, len, pitch)) in tune.iter().enumerate() {
            let touch = match p.solo {
                Solo::Slurred if i > 0 => Touch::Slurred,
                Solo::Shaken if len >= 8 => Touch::Shaken,
                _ => Touch::Plain,
            };
            let loud = 0.85 * swell(bar % 8, step);
            p.voice
                .sound(s, (at + step, len), (pitch + p.shift, touch), loud);
        }
        if p.solo == Solo::TwoHands {
            for (i, pitch) in broken(c).into_iter().enumerate() {
                p.voice
                    .sound(s, (at + 2 * i, 2), (pitch, Touch::Plain), 0.45);
            }
        }
    }
}

/// A bar of everyone: `k` bars into the finale.
fn together(s: &mut SongBuilder, who: &Players<'_>, bar: usize, k: usize) -> Result<(), String> {
    let Some((c, tune, answer)) = on(bar) else {
        return Ok(());
    };
    let at = bar * GRID;
    let plain = Touch::Plain;
    // A line of the round's on an instrument, `up` semitones from written.
    let mut line = |name: &str, steps: &[Step], up: f32, loud: f32| -> Result<(), String> {
        let voice = who.named(name)?;
        for &(step, len, pitch) in steps {
            voice.sound(s, (at + step, len), (pitch + up, plain), loud * TOGETHER);
        }
        Ok(())
    };
    // The tune, and from the fifth bar its answer over it.
    let high = k >= 4;
    line("violin", if high { answer } else { tune }, 0.0, 0.7)?;
    line("fiddle", tune, 0.0, 0.55)?;
    line("kanun", tune, 12.0, 0.5)?;
    line("tres", tune, 0.0, 0.45)?;
    line("koto", tune, 0.0, 0.4)?;
    line("sitar", tune, 0.0, 0.35)?;
    if high {
        line("erhu", answer, 0.0, 0.5)?;
    }
    if k >= 8 {
        line("lead guitar", tune, 12.0, 0.5)?;
    }
    // Held, shaken and plucked chord tones under it.
    let mut one = |name: &str, (step, len): (usize, usize), pitch: f32, touch, loud| {
        who.named(name)
            .map(|v| v.sound(s, (at + step, len), (pitch, touch), loud * TOGETHER))
    };
    one("viola", (0, GRID), c.viola, plain, 0.45)?;
    one("cello", (0, GRID), c.cello, plain, 0.55)?;
    one("double bass", (0, GRID), c.bass, plain, 0.55)?;
    one("oud", (0, GRID), c.viola, Touch::Shaken, 0.45)?;
    one("tambura", (0, GRID), c.second, Touch::Shaken, 0.45)?;
    one("tanpura", (0, GRID), c.cello + 12.0, plain, 0.4)?;
    for (i, pitch) in broken(c).into_iter().enumerate() {
        one("nylon guitar", (2 * i, 2), pitch + 12.0, plain, 0.5)?;
        one("kora", (2 * i + 1, 2), pitch + 12.0, plain, 0.45)?;
        one("harpsichord", (2 * i, 2), pitch + 24.0, plain, 0.4)?;
    }
    for step in [0, 8] {
        for over in [12.0, 12.0 + c.third, 19.0] {
            one("grand piano", (step, 8), c.cello + over, plain, 0.5)?;
        }
        one("upright", (step, 8), c.cello, plain, 0.6)?;
    }
    for step in [2, 6, 10, 14] {
        one("clavinet", (step, 1), c.cello + 12.0, plain, 0.4)?;
    }
    for (i, over) in [12.0, 19.0, 24.0, 19.0].into_iter().enumerate() {
        one("clean guitar", (4 * i, 4), c.cello + over, plain, 0.5)?;
    }
    for step in [0, 6, 8] {
        one("bass guitar", (step, 2), c.bass + 12.0, plain, 0.6)?;
    }
    Ok(())
}

/// The last chord, D major: the bows hold it, the rest climb it an eighth
/// apart from the bottom and let it ring.
fn close(s: &mut SongBuilder, who: &Players<'_>, bar: usize) -> Result<(), String> {
    let at = bar * GRID;
    let whole = CLOSE * GRID;
    for (name, pitch) in [
        ("double bass", 38.0),
        ("cello", 50.0),
        ("viola", 57.0),
        ("fiddle", 66.0),
        ("violin", 74.0),
        ("erhu", 81.0),
        ("lead guitar", 74.0),
        ("tanpura", 50.0),
    ] {
        let held = (pitch, Touch::Plain);
        who.named(name)?.sound(s, (at, whole), held, 0.55);
    }
    for (step, name, pitches) in [
        (0, "upright", &[38.0][..]),
        (0, "bass guitar", &[38.0]),
        (0, "grand piano", &[38.0, 50.0, 57.0, 62.0]),
        (2, "oud", &[50.0]),
        (4, "clean guitar", &[57.0]),
        (6, "nylon guitar", &[62.0]),
        (8, "tambura", &[66.0]),
        (8, "harpsichord", &[62.0, 66.0, 69.0]),
        (10, "tres", &[69.0]),
        (10, "clavinet", &[62.0]),
        (12, "kora", &[74.0]),
        (14, "koto", &[78.0]),
        (16, "kanun", &[81.0]),
        (18, "sitar", &[74.0]),
    ] {
        let voice = who.named(name)?;
        for &pitch in pitches {
            let rung = (pitch, Touch::Plain);
            voice.sound(s, (at + step, whole - step), rung, 0.6);
        }
    }
    Ok(())
}

/// The whole tour as a song, and who is heard from when (bars).
fn song() -> Result<(Song, Vec<(usize, String)>), String> {
    let mut s = SongBuilder::new(tempo(MBPM)?);
    let desk = Desk::with_master(&mut s, HALL, MasterSettings::BAND);
    let bows = [
        Bowed::new(cello::VIOLIN, 1, false, (0.0, 0.0)),
        Bowed::new(cello::VIOLA, 1, false, (0.0, 0.0)),
        Bowed::new(cello::CELLO, 1, false, (0.0, 0.0)),
        Bowed::new(cello::BASS, 1, false, (0.0, 0.0)),
        Bowed::new(cello::FIDDLE, 1, false, (0.0, 0.0)),
        // The backing is its own three players, quieter and further back.
        Bowed::new(cello::BASS, 7, false, (-5.0, 0.0)),
        Bowed::new(cello::VIOLIN, 13, true, (-5.0, -0.3)),
        Bowed::new(cello::VIOLA, 17, true, (-5.0, 0.3)),
    ];
    let who = players(&mut s, &desk, &bows);
    let mut heard = Vec::new();
    for (index, p) in who.all.iter().enumerate() {
        spot(&mut s, *p, index, who.under);
        heard.push((index * SPOT, format!("{:<9} {}", p.family, p.name)));
    }
    let finale = who.all.len() * SPOT;
    for k in 0..FINALE {
        together(&mut s, &who, finale + k, k)?;
    }
    heard.push((finale, "everyone".to_string()));
    close(&mut s, &who, finale + FINALE)?;
    heard.push((finale + FINALE, "the last chord".to_string()));
    for b in &bows {
        let soft = [(Beat::ZERO, -0.8)];
        let places = if b.soft { &soft[..] } else { &[] };
        let node = cello::play(&mut s, b.preset, b.seed, b.line.take(), places);
        strip(&mut s, &desk, node.pair(), b.preset.name, b.at.get());
    }
    let song = s.build().map_err(|e| format!("{e:?}"))?;
    Ok((song, heard))
}

fn run() -> Result<(), String> {
    let (out, listen) = asked("string-tour.wav");
    let (song, heard) = song()?;
    let mut bars = 0;
    for (bar, what) in &heard {
        let at = seconds(*bar, MBPM) as u64;
        println!("{}:{:02}  {what}", at / 60, at % 60);
        bars = *bar + CLOSE;
    }
    finish(&song, seconds(bars, MBPM), &out, listen)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tour: {e}");
            ExitCode::FAILURE
        }
    }
}
