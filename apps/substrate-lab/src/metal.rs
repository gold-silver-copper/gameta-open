//! The metal etude: 176 bpm, E minor, twenty-five bars, written by hand.
//! Four parts, each its own riff and its own drums:
//!
//! - **A, the theme** (8 bars): two guitars tremolo-picking one line a
//!   third apart over a blast; a four-bar phrase, said again with a rising
//!   end that stops on the dominant.
//! - **B, the riff** (4 bars): both guitars in unison on the low E, a
//!   palm-muted gallop answered by power chords, the kick under every
//!   chug, the snare on two and four, a china on the beats.
//! - **C, the half time** (8 bars): chords let ring a bar each, a lead
//!   singing over them, the ride, a cold pad.
//! - **A', the return** (4 bars): the theme's second half over a double
//!   kick with the snare on two and four; then the tonic let ring.

use crate::etudes::{Etude, GRID, Hit, Lane, Mark, Refused, Struck, map, sixteenths};
use dsp::Touch;
use fx::desk::{Desk, Space, Track};
use instruments::node::guitar::{self, Guitar, Pick};
use instruments::node::kit::{self, Drum, Kit, Stroke};
use instruments::node::pad::{self, Pad, Swell};
use instruments::storm::Group;
use song::{Beat, Curve, NodeRef, Note, Song, SongBuilder};

/// 176 bpm.
const MBPM: u32 = 176_000;
const BARS: usize = 25;
/// The bars the riff, the half time, the return and the end begin on.
const RIFF: usize = 8;
const HALF: usize = 12;
const BACK: usize = 20;
const END: usize = 24;

pub const ETUDE: Etude = Etude {
    name: "metal",
    says: "a tremolo theme in thirds over a blast, a palm-muted gallop riff, \
           a half time with a lead, the theme back over a double kick",
    length: BARS,
    from: 0,
    bars: BARS,
    make: song,
    measure: None,
};

// ---- The score ---------------------------------------------------------------

/// A line: notes in order, each so many beats long, at a pitch (MIDI).
type Line = &'static [(usize, f32)];

/// The theme's first phrase (bars 1 to 4) and its answer (5 to 8): the
/// upper guitar, and the lower a third under it in the scale.
const THEME: Line = &[
    (2, 76.0),
    (1, 79.0),
    (1, 78.0),
    (2, 71.0),
    (1, 74.0),
    (1, 76.0),
    (2, 72.0),
    (1, 76.0),
    (1, 74.0),
    (3, 71.0),
    (1, 75.0),
];
const THEME_LOW: Line = &[
    (2, 72.0),
    (1, 76.0),
    (1, 74.0),
    (2, 67.0),
    (1, 71.0),
    (1, 72.0),
    (2, 69.0),
    (1, 72.0),
    (1, 71.0),
    (3, 67.0),
    (1, 71.0),
];
const ANSWER: Line = &[
    (2, 76.0),
    (1, 79.0),
    (1, 78.0),
    (2, 71.0),
    (1, 74.0),
    (1, 76.0),
    (1, 72.0),
    (1, 74.0),
    (1, 76.0),
    (1, 79.0),
    (2, 78.0),
    (2, 83.0),
];
const ANSWER_LOW: Line = &[
    (2, 72.0),
    (1, 76.0),
    (1, 74.0),
    (2, 67.0),
    (1, 71.0),
    (1, 72.0),
    (1, 69.0),
    (1, 71.0),
    (1, 72.0),
    (1, 76.0),
    (2, 75.0),
    (2, 78.0),
];
/// The bass under the theme, a root a bar: E, G, C, B; E, G, A, B.
const THEME_ROOTS: Line = &[
    (4, 28.0),
    (4, 31.0),
    (4, 36.0),
    (4, 35.0),
    (4, 28.0),
    (4, 31.0),
    (4, 33.0),
    (4, 35.0),
];

/// What the riff's guitars play in a cell: a palm-muted chug on the low
/// E, or a power chord on a root (held).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Chug {
    Mute,
    Power(f32),
}

const LOW_E: f32 = 40.0;

const GALLOP: Lane<Chug> = Lane {
    name: "riff",
    marks: &[
        Mark::short('x', Chug::Mute),
        Mark::held('G', Chug::Power(43.0)),
        Mark::held('F', Chug::Power(42.0)),
        Mark::held('A', Chug::Power(45.0)),
        Mark::held('B', Chug::Power(47.0)),
        Mark::held('C', Chug::Power(48.0)),
    ],
    bars: &[
        "x-xxx-xxG===F===",
        "x-xxx-xxA===B===",
        "x-xxx-xxG===F===",
        "C=======B===----",
    ],
};

/// The half time's chords, a bar each (the guitars let them ring): E
/// minor, C, G, D; E minor, C, A minor, B.
const CHORDS: [&[f32]; 8] = [
    &[40.0, 47.0, 52.0, 55.0],
    &[48.0, 55.0, 60.0, 64.0],
    &[43.0, 50.0, 55.0, 59.0],
    &[50.0, 57.0, 62.0, 66.0],
    &[40.0, 47.0, 52.0, 55.0],
    &[48.0, 55.0, 60.0, 64.0],
    &[45.0, 52.0, 57.0, 60.0],
    &[47.0, 54.0, 59.0, 63.0],
];
const CHORD_ROOTS: [f32; 8] = [28.0, 36.0, 31.0, 38.0, 28.0, 36.0, 33.0, 35.0];

/// The lead over the half time: beats, a pitch, and how hard.
const LEAD: &[(usize, f32, f32)] = &[
    (3, 83.0, 0.9),
    (1, 81.0, 0.6),
    (2, 79.0, 0.7),
    (2, 76.0, 0.6),
    (2, 74.0, 0.7),
    (1, 79.0, 0.6),
    (1, 83.0, 0.8),
    (3, 81.0, 0.9),
    (1, 78.0, 0.6),
    (2, 83.0, 0.9),
    (1, 84.0, 0.7),
    (1, 83.0, 0.6),
    (2, 79.0, 0.7),
    (2, 88.0, 0.95),
    (1, 88.0, 0.8),
    (1, 86.0, 0.65),
    (1, 84.0, 0.65),
    (1, 81.0, 0.65),
    (4, 83.0, 0.95),
];

/// The pad under the half time: open fifths and a ninth on E, then on C.
const PAD: [(usize, usize, &[f32]); 4] = [
    (HALF, 2, &[64.0, 71.0, 78.0]),
    (HALF + 2, 2, &[62.0, 67.0, 74.0]),
    (HALF + 4, 2, &[64.0, 71.0, 76.0]),
    (HALF + 6, 2, &[60.0, 66.0, 71.0]),
];
const COLD: pad::Setting = pad::Setting {
    amp: pad::adsr(0.8, 1.0, 0.85, 1.5),
    bright: 0.45,
    spread: 18.0,
    gain: 0.5,
};

const KICKS: Lane<f32> = Lane {
    name: "kicks",
    marks: &[Mark::short('k', 0.85), Mark::short('K', 1.0)],
    bars: &[
        "K-k-k-k-K-k-k-k-",
        "K-k-k-k-K-k-k-k-",
        "K-k-k-k-K-k-k-k-",
        "K-k-k-k-K-k-k-kk",
        "K-k-k-k-K-k-k-k-",
        "K-k-k-k-K-k-k-k-",
        "K-k-k-k-K-k-k-k-",
        "K-k-k-k-K---kkkk",
        "K-kkk-kkK---k---",
        "K-kkk-kkK---k---",
        "K-kkk-kkK---k---",
        "K-----k-K---kkkk",
        "K---------K-----",
        "K---------K---k-",
        "K---------K-----",
        "K-----k---K-----",
        "K---------K-----",
        "K---------K---k-",
        "K---------K-----",
        "K-----k-K-k-kkkk",
        "KkkkkkkkKkkkkkkk",
        "KkkkkkkkKkkkkkkk",
        "KkkkkkkkKkkkkkkk",
        "KkkkkkkkK-k-kkkk",
        "K---------------",
    ],
};

const SNARES: Lane<Struck> = Lane {
    name: "snares",
    marks: &[
        Mark::short('s', (Drum::Snare, 0.92)),
        Mark::short('S', (Drum::Snare, 1.0)),
        Mark::short('g', (Drum::Ghost, 0.5)),
    ],
    bars: &[
        "-s-s-s-s-s-s-s-s",
        "-s-s-s-s-s-s-s-s",
        "-s-s-s-s-s-s-s-s",
        "-s-s-s-s-s-s-s--",
        "-s-s-s-s-s-s-s-s",
        "-s-s-s-s-s-s-s-s",
        "-s-s-s-s-s-s-s-s",
        "-s-s-s-sS-S-ssSS",
        "----S-------S---",
        "----S-------S---",
        "----S-------S-g-",
        "----S---S-S-ssSS",
        "--------S-------",
        "--------S-----g-",
        "--------S-------",
        "--------S-------",
        "--------S-------",
        "--------S-----g-",
        "--------S-------",
        "--------S-S-ssSS",
        "----S-------S---",
        "----S-------S---",
        "----S-------S---",
        "----S---S-S-ssSS",
        "S---------------",
    ],
};

const METAL: Lane<Struck> = Lane {
    name: "metal",
    marks: &[
        Mark::short('C', (Drum::Crash, 0.9)),
        Mark::short('c', (Drum::Crash, 0.7)),
        Mark::short('h', (Drum::China, 0.8)),
        Mark::short('r', (Drum::Ride, 0.75)),
        Mark::short('1', (Drum::HighTom, 0.85)),
        Mark::short('2', (Drum::MidTom, 0.9)),
        Mark::short('3', (Drum::FloorTom, 0.95)),
    ],
    bars: &[
        "C---c---c---c---",
        "c---c---c---c---",
        "c---c---c---c---",
        "c---c---c---c---",
        "C---c---c---c---",
        "c---c---c---c---",
        "c---c---c---c---",
        "c---c---1-1-2-33",
        "C---h---h---h---",
        "h---h---h---h---",
        "h---h---h---h---",
        "C-------1-2-2-33",
        "C---r---r---r---",
        "r---r---r---r---",
        "r---r---r---r---",
        "r---r---r---r---",
        "C---r---r---r---",
        "r---r---r---r---",
        "r---r---r---r---",
        "r---r---1-2-2-33",
        "C-r-r-r-r-r-r-r-",
        "r-r-r-r-r-r-r-r-",
        "C-r-r-r-r-r-r-r-",
        "r-r-r-r-1-2-2-33",
        "C---------------",
    ],
};

/// The room: a hall, not a cathedral; the echo a dotted eighth.
fn space() -> Space {
    Space {
        decay: 2.2,
        size: 1.4,
        damp: 0.4,
        predelay: 0.02,
        echo: 0.75 * 60_000.0 / MBPM as f32,
        feedback: 0.35,
        echo_low: 400.0,
    }
}

// ---- The song ----------------------------------------------------------------

/// Sixteenth `s` of bar `bar`.
const fn pos(bar: usize, s: usize) -> Beat {
    sixteenths(bar * GRID + s)
}

fn song() -> Result<Song, Refused> {
    let kicks = KICKS.hits(BARS)?;
    let snares = SNARES.hits(BARS)?;
    let metal = METAL.hits(BARS)?;
    let gallop = GALLOP.hits(HALF - RIFF)?;
    let mut s = SongBuilder::new(map(MBPM)?);
    let desk = Desk::new(&mut s, space());
    s.bind(desk.room(), fx::Room::LOW_CUT, Curve::constant(250.0));
    let k = s.add(Kit::new(kit::STAGE));
    let left = guitar::rigged(&mut s, Guitar::with(guitar::SCOOPED.patch).seed(5));
    let right = guitar::rigged(&mut s, Guitar::with(guitar::SCOOPED.patch).seed(17));
    let bass = guitar::rigged(&mut s, Guitar::with(guitar::BASSGTR.patch));
    let lead = guitar::rigged(&mut s, Guitar::with(guitar::LEAD_GUITAR.patch).seed(2));
    let (p, chorus) = pad::ensembled(&mut s, Pad::with(COLD));

    kit::mixed(&desk, &mut s, k, |group| match group {
        Group::Kick => Track {
            level: -3.0,
            ..Track::LOW
        },
        Group::Snare => Track {
            level: 0.0,
            room: Some(-14.0),
            ..Track::PLAIN
        },
        Group::Cymbals => Track {
            level: -9.0,
            room: Some(-16.0),
            ..Track::PLAIN
        },
        Group::Hats | Group::Toms | Group::Hands => Track {
            level: -4.0,
            room: Some(-14.0),
            ..Track::PLAIN
        },
    });
    for (take, pan) in [(left, -0.6), (right, 0.6)] {
        let t = Track {
            level: -6.0,
            pan,
            room: Some(-12.0),
            ..Track::LOW
        };
        desk.track(&mut s, take.1, t);
    }
    let low = Track {
        level: -11.0,
        ..Track::LOW
    };
    desk.track(&mut s, bass.1, low);
    let lone = Track {
        level: -3.0,
        room: Some(-8.0),
        echo: Some(-16.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, lead.1, lone);
    let pads = Track {
        level: -10.0,
        room: Some(-6.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, chorus, pads);

    write_kit(&mut s, k, &kicks, &snares, &metal);

    // A: the theme and its answer.
    for (g, first, second) in [
        (left.0, THEME, ANSWER),
        (right.0, THEME_LOW, ANSWER_LOW),
    ] {
        let at = tremolo(&mut s, g, 0, first, 0.85);
        tremolo(&mut s, g, at, second, 0.88);
    }
    tremolo(&mut s, bass.0, 0, THEME_ROOTS, 0.85);

    // B: the riff, both guitars as one, the bass under every stroke.
    for h in &gallop {
        let at = sixteenths(RIFF * GRID + h.at);
        match h.is {
            Chug::Mute => {
                for g in [left.0, right.0] {
                    let stroke = Pick::at(LOW_E).touch(Touch::Muted);
                    s.note(g, Note::new(at, sixteenths(1), stroke).velocity(0.92));
                }
                let stroke = Pick::at(LOW_E - 12.0);
                s.note(bass.0, Note::new(at, sixteenths(1), stroke).velocity(0.9));
            }
            Chug::Power(root) => {
                let len = sixteenths(h.len);
                for g in [left.0, right.0] {
                    for over in [0.0, 7.0, 12.0] {
                        let n = Note::new(at, len, Pick::at(root + over));
                        s.note(g, n.velocity(1.0));
                    }
                }
                s.note(
                    bass.0,
                    Note::new(at, len, Pick::at(root - 12.0)).velocity(0.95),
                );
            }
        }
    }

    // C: chords let ring, the lead over them, the pad.
    for (bar, (chord, root)) in CHORDS.iter().zip(CHORD_ROOTS).enumerate() {
        let at = pos(HALF + bar, 0);
        for g in [left.0, right.0] {
            for pitch in *chord {
                let n = Note::new(at, sixteenths(GRID), Pick::at(*pitch));
                s.note(g, n.velocity(0.95));
            }
        }
        // (The bass on the bar and again with the kick.)
        for (step, len) in [(0, 10), (10, 6)] {
            let n = Note::new(pos(HALF + bar, step), sixteenths(len), Pick::at(root));
            s.note(bass.0, n.velocity(0.9));
        }
    }
    let mut at = HALF * GRID;
    for (beats, pitch, v) in LEAD {
        let len = 4 * beats;
        let note = Note::new(sixteenths(at), sixteenths(len), Pick::at(*pitch));
        s.note(lead.0, note.velocity(*v));
        at += len;
    }
    for (bar, bars, chord) in PAD {
        for pitch in chord {
            let note = Note::new(
                pos(bar, 0),
                sixteenths(bars * GRID),
                Swell { pitch: *pitch },
            );
            s.note(p, note.velocity(0.6));
        }
    }

    // A': the answer again, and the tonic let ring.
    tremolo(&mut s, left.0, BACK * GRID, ANSWER, 0.9);
    tremolo(&mut s, right.0, BACK * GRID, ANSWER_LOW, 0.9);
    let back: Line = &[(4, 28.0), (4, 31.0), (4, 33.0), (4, 35.0)];
    tremolo(&mut s, bass.0, BACK * GRID, back, 0.88);
    let end = pos(END, 0);
    for g in [left.0, right.0] {
        for pitch in [40.0, 47.0, 52.0, 55.0, 59.0] {
            let n = Note::new(end, sixteenths(GRID), Pick::at(pitch));
            s.note(g, n.velocity(1.0));
        }
    }
    s.note(
        bass.0,
        Note::new(end, sixteenths(GRID), Pick::at(28.0)).velocity(0.95),
    );
    s.build().map_err(|e| format!("metal: {e:?}"))
}

/// `line`'s notes from sixteenth `from`, tremolo-picked a stroke a
/// sixteenth, the first of each beat a little harder; where it ends.
fn tremolo(
    s: &mut SongBuilder,
    g: NodeRef<Guitar>,
    from: usize,
    line: &[(usize, f32)],
    vel: f32,
) -> usize {
    let mut at = from;
    for (beats, pitch) in line {
        for k in 0..4 * beats {
            let stroke = Pick::at(*pitch).touch(Touch::Tremolo);
            let v = if k % 4 == 0 { vel } else { vel - 0.08 };
            s.note(
                g,
                Note::new(sixteenths(at), sixteenths(1), stroke).velocity(v),
            );
            at += 1;
        }
    }
    at
}

/// The kit as written.
fn write_kit(
    s: &mut SongBuilder,
    k: NodeRef<Kit>,
    kicks: &[Hit<f32>],
    snares: &[Hit<Struck>],
    metal: &[Hit<Struck>],
) {
    let short = sixteenths(1);
    for h in kicks {
        s.note(
            k,
            Note::new(sixteenths(h.at), short, Stroke::of(Drum::Kick)).velocity(h.is),
        );
    }
    for h in snares.iter().chain(metal) {
        let (drum, v) = h.is;
        s.note(
            k,
            Note::new(sixteenths(h.at), short, Stroke::of(drum)).velocity(v),
        );
    }
}
