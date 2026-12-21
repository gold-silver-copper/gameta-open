//! The trap etude: 112 bpm, F minor, twenty-one bars, written by hand,
//! after the one generated beat that was liked (slow, Houston, a long 808,
//! a choir's hook, a big room).
//!
//! - **Intro** (4 bars): the choir alone, its pads and the hook's first
//!   phrase, a bell on the fifths.
//! - **Verse** (8 bars): the beat comes in: one kick and one long 808 a
//!   bar and a second late in it, the clap on three, hats in eighths that
//!   roll at the ends of bars; the hook and its answer, a viola in the
//!   gaps.
//! - **Break** (2 bars): the drums out but the clap; one 808 falling an
//!   octave over both bars; a roll of hats back in.
//! - **Verse again** (6 bars): the hook in fifths, the 808 moving more.
//! - **End** (1 bar): the tonic, left to ring.
//!
//! Harmony, a bar each: F minor, B flat minor, D flat, C (its third, E, the
//! one note outside the key).

use crate::etudes::{Etude, Refused, map};
use dsp::MasterSettings;
use fx::desk::{Desk, Space, Track};
use instruments::node::band::{self, Band};
use instruments::node::kit::{self, Drum, Kit, Stroke};
use instruments::node::{Bars, Bow, Choirs, Strings, Struck, Sung, Tone, bowed, struck, sung};
use instruments::storm::Group;
use song::{Beat, Curve, NodeRef, Note, Song, SongBuilder};

/// 112 bpm.
const MBPM: u32 = 112_000;
const BARS: usize = 21;
/// Ticks in a beat (a sixteenth 6, a thirty-second 3, a triplet sixteenth
/// 4, a triplet thirty-second 2) and in a bar.
const BEAT: usize = 24;
const BAR: usize = 4 * BEAT;
/// The bars the verse, the break, the second verse and the end begin on.
const VERSE: usize = 4;
const BREAK: usize = 12;
const AGAIN: usize = 14;
const END: usize = 20;

pub const ETUDE: Etude = Etude {
    name: "trap",
    says: "slow Houston trap: a choir's hook in a big room over one long \
           808 a bar, the clap on three, hats that roll at the ends of bars",
    length: BARS,
    from: 0,
    bars: BARS,
    make: song,
    measure: None,
};

const fn ticks(n: usize) -> Beat {
    Beat::parts::<24>(n as i64)
}

const fn pos(bar: usize, tick: usize) -> Beat {
    ticks(bar * BAR + tick)
}

// ---- The score ---------------------------------------------------------------

/// Each bar's chord, by its place in a four-bar turn: the pads' notes and
/// the 808's root.
const TURN: [(&[f32], f32); 4] = [
    (&[53.0, 56.0, 60.0, 67.0], 29.0),
    (&[53.0, 58.0, 61.0, 65.0], 34.0),
    (&[56.0, 60.0, 61.0, 65.0], 25.0),
    (&[55.0, 58.0, 60.0, 64.0], 24.0),
];

/// Which of the turn's chords each bar has: the turn three times over,
/// the break held on the first, then D flat, C, and the tonic.
const CHORD_OF: [usize; BARS] = [
    0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 0, 0, 1, 2, 3, 2, 3, 0,
];

/// A sung note: where in the phrase (bar, tick), how long (ticks), its pitch.
type Sings = (usize, usize, usize, f32);

/// The hook: four bars, mostly long notes, falling from the fifth.
const HOOK: &[Sings] = &[
    (0, 0, 60, 72.0),
    (0, 72, 24, 68.0),
    (1, 0, 48, 70.0),
    (1, 48, 24, 73.0),
    (1, 72, 24, 72.0),
    (2, 0, 72, 68.0),
    (2, 72, 24, 65.0),
    (3, 0, 72, 67.0),
    (3, 72, 24, 64.0),
];
/// The hook is written an octave over where the men sing it.
const DOWN: f32 = -12.0;
/// Its answer: the same start, then up and over, and down onto the fifth
/// of the last chord.
const ANSWER: &[Sings] = &[
    (0, 0, 60, 72.0),
    (0, 72, 24, 75.0),
    (1, 0, 48, 73.0),
    (1, 48, 48, 70.0),
    (2, 0, 48, 68.0),
    (2, 48, 24, 72.0),
    (2, 72, 24, 73.0),
    (3, 0, 96, 67.0),
];

/// The viola's replies in the verse: (bar of the song, tick, ticks, pitch).
const REPLY: &[Sings] = &[
    (7, 48, 12, 67.0),
    (7, 60, 12, 72.0),
    (7, 72, 24, 76.0),
    (11, 24, 12, 72.0),
    (11, 36, 12, 70.0),
    (11, 48, 12, 67.0),
    (11, 60, 36, 64.0),
    (17, 48, 12, 67.0),
    (17, 60, 12, 72.0),
    (17, 72, 24, 79.0),
];

/// An 808's note: bar of the song, tick, ticks, pitch, and how far it
/// falls or rises over its second half (semitones).
type Low = (usize, usize, usize, f32, f32);

const LOWS: &[Low] = &[
    // The verse: one a bar and one late in it; the fourth bar's falls.
    (4, 0, 60, 29.0, 0.0),
    (4, 60, 36, 29.0, 0.0),
    (5, 0, 60, 34.0, 0.0),
    (5, 60, 36, 34.0, 0.0),
    (6, 0, 66, 25.0, 0.0),
    (6, 66, 30, 32.0, 0.0),
    (7, 0, 60, 24.0, 0.0),
    (7, 60, 36, 36.0, -12.0),
    (8, 0, 60, 29.0, 0.0),
    (8, 60, 36, 29.0, 0.0),
    (9, 0, 42, 34.0, 0.0),
    (9, 42, 54, 34.0, 0.0),
    (10, 0, 66, 25.0, 0.0),
    (10, 66, 30, 32.0, 0.0),
    (11, 0, 96, 24.0, 0.0),
    // The break: one note, falling an octave over two bars.
    (12, 0, 192, 41.0, -12.0),
    // The verse again: more of them, and higher ones answering.
    (14, 0, 60, 29.0, 0.0),
    (14, 60, 18, 29.0, 0.0),
    (14, 78, 18, 41.0, 0.0),
    (15, 0, 60, 34.0, 0.0),
    (15, 60, 36, 34.0, 5.0),
    (16, 0, 42, 25.0, 0.0),
    (16, 42, 24, 25.0, 0.0),
    (16, 66, 30, 32.0, 0.0),
    (17, 0, 60, 24.0, 0.0),
    (17, 60, 36, 36.0, -12.0),
    (18, 0, 66, 25.0, 0.0),
    (18, 66, 30, 37.0, 0.0),
    (19, 0, 48, 24.0, 0.0),
    (19, 48, 48, 36.0, -7.0),
    (20, 0, 96, 29.0, 0.0),
];

/// The hats of a bar, by kind: each a tick and how hard.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hats {
    None,
    /// Eighths.
    Plain,
    /// Eighths, the fourth beat in thirty-seconds, rising.
    Roll,
    /// Eighths, three triplet sixteenths before the third beat.
    Trip,
    /// Eighths, the last eighth in triplet thirty-seconds, rising.
    Flutter,
    /// Nothing, then two beats of sixteenths into thirty-seconds, rising.
    Rise,
}

const HATS: [Hats; BARS] = [
    Hats::None,
    Hats::None,
    Hats::None,
    Hats::None,
    Hats::Plain,
    Hats::Trip,
    Hats::Plain,
    Hats::Roll,
    Hats::Plain,
    Hats::Flutter,
    Hats::Trip,
    Hats::Roll,
    Hats::None,
    Hats::Rise,
    Hats::Plain,
    Hats::Flutter,
    Hats::Trip,
    Hats::Roll,
    Hats::Plain,
    Hats::Roll,
    Hats::None,
];

impl Hats {
    fn hits(self) -> Vec<(usize, f32)> {
        let eighths =
            |upto: usize| (0..upto / 12).map(|i| (12 * i, if i % 2 == 0 { 0.7 } else { 0.5 }));
        let run = |from: usize, to: usize, step: usize| {
            let n = (to - from) / step;
            (0..n).map(move |i| (from + i * step, 0.4 + 0.45 * i as f32 / n.max(1) as f32))
        };
        match self {
            Hats::None => Vec::new(),
            Hats::Plain => eighths(BAR).collect(),
            Hats::Roll => eighths(72).chain(run(72, BAR, 3)).collect(),
            Hats::Trip => eighths(BAR).chain([(40, 0.45), (44, 0.55)]).collect(),
            Hats::Flutter => eighths(84).chain(run(84, BAR, 2)).collect(),
            Hats::Rise => run(48, 72, 6).chain(run(72, BAR, 3)).collect(),
        }
    }
}

/// The kicks of each bar (ticks): with every 808 that starts on or after a
/// beat's half, and on the bar.
fn kicks() -> impl Iterator<Item = (usize, usize)> {
    LOWS.iter()
        .filter(|l| !(BREAK..AGAIN).contains(&l.0))
        .map(|l| (l.0, l.1))
}

/// The master the generated beats go through.
const MASTER: MasterSettings = MasterSettings {
    shelf_db: 1.5,
    glue_db: -16.0,
    ratio: 3.0,
    makeup_db: 7.0,
    drive: 0.6,
    ..MasterSettings::BAND
};

/// The room: long and large, the choir heard through it; the echo a
/// dotted eighth.
fn space() -> Space {
    Space {
        decay: 5.5,
        size: 1.8,
        damp: 0.35,
        predelay: 0.03,
        echo: 0.75 * 60_000.0 / MBPM as f32,
        feedback: 0.32,
        echo_low: 350.0,
    }
}

// ---- The song ----------------------------------------------------------------

fn song() -> Result<Song, Refused> {
    let mut s = SongBuilder::new(map(MBPM)?);
    let desk = Desk::with_master(&mut s, space(), MASTER);
    s.bind(desk.room(), fx::Room::LOW_CUT, Curve::constant(300.0));
    let k = s.add(Kit::new(kit::TR808));
    let low = s.add(Band::new(band::EIGHT_SCREW));
    let lead = s.add(Choirs::new(sung::DARK_CHOIR));
    let second = s.add(Choirs::new(sung::DARK_CHOIR).seed(41));
    let pads = s.add(Choirs::new(sung::CHOIR_PADS));
    let bell = s.add(Bars::new(struck::BELL));
    let viola = s.add(Strings::new(bowed::VIOLA));

    kit::mixed(&desk, &mut s, k, |group| match group {
        Group::Kick => Track {
            level: -6.0,
            ..Track::LOW
        },
        Group::Hats => Track {
            level: -6.0,
            pan: 0.15,
            room: Some(-20.0),
            ..Track::PLAIN
        },
        _ => Track {
            level: -7.0,
            room: Some(-10.0),
            ..Track::PLAIN
        },
    });
    let sub = Track {
        level: -11.0,
        ..Track::LOW
    };
    desk.track(&mut s, low.pair(), sub);
    let place = |level: f32, pan: f32, room: f32, echo: Option<f32>| Track {
        level,
        pan,
        room: Some(room),
        echo,
        ..Track::PLAIN
    };
    desk.track(&mut s, lead.pair(), place(3.0, 0.0, -6.0, Some(-14.0)));
    desk.track(&mut s, second.pair(), place(-1.0, 0.0, -5.0, Some(-14.0)));
    desk.track(&mut s, pads.pair(), place(-5.0, 0.0, -3.0, None));
    desk.track(&mut s, bell.pair(), place(-6.0, -0.3, -6.0, Some(-8.0)));
    desk.track(&mut s, viola.pair(), place(-4.0, 0.35, -7.0, Some(-12.0)));

    // The pads: each bar's chord.
    for (bar, turn) in CHORD_OF.into_iter().enumerate() {
        let Some((chord, _)) = TURN.get(turn) else {
            continue;
        };
        for pitch in *chord {
            let n = Note::new(pos(bar, 0), ticks(BAR), Sung::at(*pitch));
            s.note(pads, n.velocity(0.55));
        }
    }

    // The hook: alone, then with its answer, then in fifths.
    sing(&mut s, lead, 0, HOOK, DOWN, 0.7);
    sing(&mut s, lead, VERSE, HOOK, DOWN, 0.8);
    sing(&mut s, lead, VERSE + 4, ANSWER, DOWN, 0.8);
    sing(&mut s, lead, AGAIN, HOOK, DOWN, 0.85);
    sing(&mut s, second, AGAIN, HOOK, DOWN - 5.0, 0.7);
    for (voice, pitch) in [(lead, 56.0), (second, 53.0)] {
        let held = Note::new(pos(AGAIN + 4, 0), ticks(BAR), Sung::at(pitch));
        s.note(voice, held.velocity(0.8));
        let leading = Note::new(pos(AGAIN + 5, 0), ticks(BAR), Sung::at(pitch - 1.0));
        s.note(voice, leading.velocity(0.8));
    }
    for (voice, pitch) in [(lead, 53.0), (second, 48.0)] {
        let last = Note::new(pos(END, 0), ticks(BAR), Sung::at(pitch));
        s.note(voice, last.velocity(0.75));
    }

    // The bell: the root's fifth on the bar and again late, in the intro
    // and the break.
    for bar in (0..VERSE).chain(BREAK..AGAIN) {
        let fifth = TURN.get(bar % 4).map_or(60.0, |t| t.1 + 43.0);
        for (tick, pitch, v) in [(0, fifth, 0.5), (36, fifth + 5.0, 0.35), (60, fifth, 0.3)] {
            let ring = Struck {
                pitch,
                stroke: dsp::Stroke::Note,
            };
            s.note(bell, Note::new(pos(bar, tick), ticks(24), ring).velocity(v));
        }
    }

    for (bar, tick, len, pitch) in REPLY {
        let n = Note::new(pos(*bar, *tick), ticks(*len), Bow::at(*pitch));
        s.note(viola, n.velocity(0.7));
    }

    // The 808, and a kick with each (but in the break).
    for (bar, tick, len, pitch, by) in LOWS {
        let mut n = Note::new(pos(*bar, *tick), ticks(*len), Tone::at(*pitch)).velocity(0.95);
        if *by != 0.0 {
            let bend = Curve::new([(ticks(len / 2), 0.0), (ticks(*len), *by)]);
            n = n.curve(Band::PITCH, bend);
        }
        s.note(low, n);
    }
    let short = ticks(6);
    for (bar, tick) in kicks() {
        let v = if tick == 0 { 1.0 } else { 0.85 };
        s.note(
            k,
            Note::new(pos(bar, tick), short, Stroke::of(Drum::Kick)).velocity(v),
        );
    }
    // The clap on three (with a snare under it), from the verse on.
    for bar in VERSE..END {
        s.note(
            k,
            Note::new(pos(bar, 48), short, Stroke::of(Drum::Clap)).velocity(0.95),
        );
        if !(BREAK..AGAIN).contains(&bar) {
            s.note(
                k,
                Note::new(pos(bar, 48), short, Stroke::of(Drum::Snare)).velocity(0.6),
            );
        }
    }
    for (bar, hats) in HATS.iter().enumerate() {
        for (tick, v) in hats.hits() {
            s.note(
                k,
                Note::new(pos(bar, tick), ticks(2), Stroke::of(Drum::Hat)).velocity(v),
            );
        }
        // (An open hat before the bar that follows a roll.)
        if matches!(hats, Hats::Trip) {
            let open = Note::new(pos(bar, 84), ticks(10), Stroke::of(Drum::OpenHat));
            s.note(k, open.velocity(0.5));
        }
    }
    s.note(
        k,
        Note::new(pos(END, 0), short, Stroke::of(Drum::Kick)).velocity(1.0),
    );
    s.build().map_err(|e| format!("trap: {e:?}"))
}

/// `phrase` from bar `from`, moved by `by` semitones.
fn sing(
    s: &mut SongBuilder,
    voice: NodeRef<Choirs>,
    from: usize,
    phrase: &[Sings],
    by: f32,
    v: f32,
) {
    for (bar, tick, len, pitch) in phrase {
        let n = Note::new(pos(from + bar, *tick), ticks(*len), Sung::at(pitch + by));
        s.note(voice, n.velocity(v));
    }
}
