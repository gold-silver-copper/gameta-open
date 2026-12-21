//! The second breakcore etude: 26 bars in D minor, written by hand, with
//! its own break, its own theme and five parts that differ.
//!
//! The take, a song of its own: two bars at 136 bpm: a drummer on the
//! tight kit plays a break (the kick on one, the "and" of one and late in
//! the bar, snares on two and four with a displaced one in the second bar,
//! ghosts, hats with a ride at the end) through the first etude's way to
//! tape, and a Rhodes plays an arpeggio of D minor nine then B flat major
//! seven. Both are captured off the audio thread ([`tape::capture`]).
//!
//! The song, the take then 24 bars at 174 (the break up the fit, 174 over
//! 136: a little over four semitones):
//!
//! - **Intro** (2 bars at 136): the take as it was played, drums and Rhodes.
//! - **First cut** (8 bars): the break cut a sixteenth at a time (snares
//!   doubled into bar lines, a half bar repeated, a reversed snare, kicks in
//!   threes, a drill, and a tape stop over the last two beats); an acid
//!   bass line on each bar's root; Rhodes stabs in three, three and two;
//!   from the fifth bar the theme on a pulse wave. D minor nine, B flat
//!   major seven, G minor nine, A seven.
//! - **Breakdown** (6 bars): no drums. A pad and a sub hold B flat, C, G
//!   minor, D minor; a music box plays the theme at half speed; the take's
//!   Rhodes is smeared in a grain cloud; then two bars on A: the take's
//!   snare alone, in quarters, eighths, then drilled rising, under a riser.
//! - **Second cut** (8 bars): a gabber kick under the break (the break
//!   high-passed), on every beat then in three, three and two; the break
//!   cut another way (a bar at half speed an octave down, gated cells,
//!   snares in threes rising, a blast of kick and snare by turns, drills);
//!   a growl bass in long wubs; the Rhodes on the off-beats; the theme an
//!   octave up, the second time in sixteenths leaping the octave. D minor,
//!   F, C, A.
//! - **End** (2 bars): the break's first beat braked to a stop over a bar
//!   under a D minor nine, which rings.

use crate::breakcore::recording_chain;
use crate::etudes::{Etude, GRID, Lane, Mark, RATE, Refused, TICK, sixteenths};
use dsp::MasterSettings;
use dsp::wobble::Mouth;
use fx::Utility;
use fx::desk::{Desk, Pump, Space, Track};
use instruments::node::chip::{self, Bleep, Chip};
use instruments::node::kit::{self, Drum, Kit, Stroke};
use instruments::node::pad::{self, Pad, Swell};
use instruments::node::wobble::{self, Wobble, Wub};
use instruments::node::{AcidSynth, Bars, Boom, Gabber, Riser, Struck, Sweep, Tone, WaveSynth};
use instruments::node::{gabber, riser, struck, synth};
use instruments::storm::Group;
use song::{Beat, Curve, NodeRef, Note, Song, SongBuilder, SongFrame, Tempo, TempoMap};
use tape::{Bends, Brake, Capture, Captured, Cloud, Gate, Material, Phrase, Reach, Slice};
use tape::{Strokes, Tap, TapeBeat, TapeError};

/// The take's tempo, and the song's cut.
const SLOW: u32 = 136_000;
const FAST: u32 = 174_000;
/// Bars of take; the bars the first cut, the breakdown, its build, the
/// second cut and the end begin on; bars in all.
const TAKE: usize = 2;
const FIRST: usize = TAKE;
const DOWN: usize = 10;
const BUILD: usize = 14;
const SECOND: usize = 16;
const END: usize = 24;
const BARS: usize = 26;

pub const ETUDE: Etude = Etude {
    name: "breakcore-two",
    says: "a second break (136, cut at 174) in D minor: the take, a first cut with \
           an acid line and a pulse theme, a breakdown with no drums, a second cut \
           over a gabber kick, a tape stop",
    length: BARS,
    from: FIRST,
    bars: DOWN - FIRST,
    make: song,
    measure: None,
};

/// What is struck on a slice of the break, weakest first: a slice is named
/// by the strongest thing struck on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Drummed {
    Hat,
    Ghost,
    Open,
    Ride,
    Crash,
    Snare,
    Kick,
}

// ---- The break, as the drummer plays it (two bars at 136) --------------------

/// Kicks on slices 0, 3, 6, 10, 13 and 16, 19, 22, 25.
const KICKS: Lane<Drummed> = Lane {
    name: "kicks",
    marks: &[Mark::short('k', Drummed::Kick)],
    bars: &["k--k--k---k--k--", "k--k--k--k------"],
};
/// Snares on slices 4, 12 and 20, 23, 28, 30, 31.
const SNARES: Lane<Drummed> = Lane {
    name: "snares",
    marks: &[
        Mark::short('s', Drummed::Snare),
        Mark::short('g', Drummed::Ghost),
    ],
    bars: &["----s--g-g--s-g-", "-g--s--s-g--s-ss"],
};
const METAL: Lane<Drummed> = Lane {
    name: "metal",
    marks: &[
        Mark::short('h', Drummed::Hat),
        Mark::short('o', Drummed::Open),
        Mark::short('r', Drummed::Ride),
        Mark::short('C', Drummed::Crash),
    ],
    bars: &["C-h-hhh-h-h-hho-", "h-h-hhh-o-h-r-r-"],
};

/// The slices a kick and the snares are on, by name.
const KICK: usize = 0;
const SNARE: usize = 4;
const BACK: usize = 12;
const LATE: usize = 28;

/// How late the drummer plays an odd sixteenth: a 64th of a beat (7 ms).
const SWING: i64 = 3;

/// Sixteenth `n` of the break, swung, in beats of the break (192 a beat).
fn played(n: usize) -> TapeBeat {
    let late = if n % 2 == 1 { SWING } else { 0 };
    TapeBeat::new(Beat::parts::<192>(48 * n as i64 + late))
}

/// The drum and velocity a stroke is played with.
fn stroke(d: Drummed, n: usize) -> (Drum, f32) {
    let beat = n.is_multiple_of(4);
    match d {
        Drummed::Kick => (Drum::Kick, if beat { 1.0 } else { 0.88 }),
        Drummed::Snare => (Drum::Snare, 0.95),
        Drummed::Ghost => (Drum::Ghost, 0.4),
        Drummed::Hat => (Drum::Hat, if n.is_multiple_of(2) { 0.6 } else { 0.4 }),
        Drummed::Open => (Drum::OpenHat, 0.55),
        Drummed::Ride => (Drum::Ride, 0.55),
        Drummed::Crash => (Drum::Crash, 0.8),
    }
}

// ---- The harmony and the theme -----------------------------------------------

/// A bar's chord on the Rhodes (MIDI), and the bass's root under it.
type Chord = (&'static [f32], f32);
const DM9: Chord = (&[50.0, 57.0, 60.0, 64.0, 65.0], 38.0);
const BBMAJ7: Chord = (&[46.0, 53.0, 57.0, 62.0, 65.0], 34.0);
const GM9: Chord = (&[43.0, 53.0, 58.0, 62.0, 69.0], 31.0);
const A7: Chord = (&[45.0, 52.0, 55.0, 61.0, 64.0], 33.0);
const C: Chord = (&[48.0, 55.0, 60.0, 62.0, 64.0], 36.0);
const GM7: Chord = (&[43.0, 50.0, 53.0, 58.0, 62.0], 31.0);
const F: Chord = (&[41.0, 53.0, 57.0, 60.0, 65.0], 29.0);

/// The chords, a bar each: the first cut's, the breakdown's with its build,
/// the second cut's.
const CUT_ONE: [Chord; 4] = [DM9, BBMAJ7, GM9, A7];
const BREAKDOWN: [Chord; 6] = [BBMAJ7, C, GM7, DM9, A7, A7];
const CUT_TWO: [Chord; 4] = [DM9, F, C, A7];

/// A note of a tune: sixteenth of its bar, sixteenths long, pitch (MIDI).
type Sung = (usize, usize, f32);

/// The theme, a bar a chord of the first cut: three, three and two.
const THEME: [&[Sung]; 4] = [
    &[
        (0, 3, 69.0),
        (3, 3, 74.0),
        (6, 2, 77.0),
        (8, 2, 76.0),
        (10, 2, 74.0),
        (12, 4, 69.0),
    ],
    &[
        (0, 3, 70.0),
        (3, 3, 74.0),
        (6, 2, 77.0),
        (8, 2, 81.0),
        (10, 2, 79.0),
        (12, 4, 77.0),
    ],
    &[
        (0, 3, 79.0),
        (3, 3, 82.0),
        (6, 2, 81.0),
        (8, 2, 79.0),
        (10, 2, 77.0),
        (12, 4, 74.0),
    ],
    &[
        (0, 3, 76.0),
        (3, 3, 73.0),
        (6, 2, 76.0),
        (8, 4, 81.0),
        (12, 2, 79.0),
        (14, 2, 76.0),
    ],
];

/// The theme over the second cut's chords (its second and third bars
/// turned to F and to C), an octave up there.
const THEME_TWO: [&[Sung]; 4] = [
    &[
        (0, 3, 69.0),
        (3, 3, 74.0),
        (6, 2, 77.0),
        (8, 2, 76.0),
        (10, 2, 74.0),
        (12, 4, 69.0),
    ],
    &[
        (0, 3, 65.0),
        (3, 3, 69.0),
        (6, 2, 72.0),
        (8, 2, 74.0),
        (10, 2, 72.0),
        (12, 4, 69.0),
    ],
    &[
        (0, 3, 67.0),
        (3, 3, 64.0),
        (6, 2, 67.0),
        (8, 2, 72.0),
        (10, 2, 70.0),
        (12, 4, 67.0),
    ],
    &[
        (0, 3, 64.0),
        (3, 3, 61.0),
        (6, 2, 64.0),
        (8, 4, 69.0),
        (12, 2, 67.0),
        (14, 2, 64.0),
    ],
];

/// The acid line over a bar: sixteenth, sixteenths long, semitones over
/// the bar's root, whether it is accented.
const ACID_LINE: [(usize, usize, f32, bool); 9] = [
    (0, 2, 0.0, true),
    (3, 1, 12.0, false),
    (4, 2, 0.0, false),
    (6, 1, 0.0, true),
    (8, 2, 0.0, false),
    (10, 1, 7.0, false),
    (11, 1, 12.0, true),
    (12, 2, 0.0, false),
    (14, 2, 10.0, false),
];

/// The growl's bar in the second cut: sixteenth, sixteenths long, mouth.
const WUBS: [(usize, usize, Mouth); 5] = [
    (0, 6, Mouth::Wub),
    (6, 2, Mouth::Open),
    (8, 4, Mouth::Wub),
    (12, 2, Mouth::Open),
    (14, 2, Mouth::Closing),
];

/// The gabber kick's sixteenths: on the beat, and in three, three and two.
const FLOOR: [usize; 4] = [0, 4, 8, 12];
const THREES: [usize; 6] = [0, 3, 6, 8, 11, 14];

/// The Rhodes's stabs: the first cut's, the second's (the off-beats).
const STABS_ONE: [usize; 3] = [0, 6, 12];
const STABS_TWO: [usize; 4] = [2, 6, 10, 14];

/// The take's arpeggio on the Rhodes, in eighths, a bar a chord.
const ARPEGGIO: [[f32; 8]; TAKE] = [
    [50.0, 57.0, 65.0, 64.0, 69.0, 65.0, 64.0, 57.0],
    [46.0, 53.0, 62.0, 69.0, 65.0, 62.0, 57.0, 53.0],
];

// ---- The take -----------------------------------------------------------------

/// Song beat of sixteenth `s` of bar `bar`.
const fn pos(bar: usize, s: usize) -> Beat {
    sixteenths(bar * GRID + s)
}

fn refused(e: impl std::fmt::Debug) -> Refused {
    format!("breakcore-two: {e:?}")
}

fn tempo(mbpm: u32) -> Result<Tempo, Refused> {
    Tempo::hold(mbpm).map_err(refused)
}

/// The take's strokes: where each is in the break, and what it is.
fn strokes() -> Result<Vec<(TapeBeat, Drummed, usize)>, Refused> {
    let mut out = Vec::new();
    for lane in [KICKS, SNARES, METAL] {
        for h in lane.hits(TAKE)? {
            out.push((played(h.at), h.is, h.at));
        }
    }
    Ok(out)
}

fn key(pitch: f32) -> Struck {
    Struck {
        pitch,
        stroke: dsp::Stroke::Note,
    }
}

/// The take, captured: the drummer as it went to tape, and the Rhodes.
fn take() -> Result<(Captured, Captured), Refused> {
    let map = TempoMap::anchored(
        RATE,
        (Beat::ZERO, SongFrame(0)),
        &[(Beat::ZERO, tempo(SLOW)?)],
    )
    .map_err(refused)?;
    let mut s = SongBuilder::new(map);
    let k = s.add(Kit::new(kit::TIGHT));
    let rhodes = s.add(Bars::new(struck::EPIANO));
    for (at, is, n) in strokes()? {
        let (drum, v) = stroke(is, n);
        s.note(
            k,
            Note::new(at.beat(), sixteenths(1), Stroke::of(drum)).velocity(v),
        );
    }
    for (bar, notes) in ARPEGGIO.iter().enumerate() {
        for (i, pitch) in notes.iter().enumerate() {
            let v = if i == 0 { 0.7 } else { 0.55 };
            let n = Note::new(pos(bar, 2 * i), sixteenths(3), key(*pitch));
            s.note(rhodes, n.velocity(v));
        }
    }
    let take = s.add(Utility::new());
    for g in Group::ALL {
        let o = Kit::output(g);
        s.wire(k.channels(o, o + 1), take.pair());
    }
    let drums = recording_chain(&mut s, take.pair());
    let song = s.build().map_err(refused)?;
    let at = |tap| Capture {
        from: Beat::ZERO,
        to: pos(TAKE, 0),
        tail: Beat::whole(1),
        tap,
    };
    let drums = tape::capture(&song, at(Tap::Node(drums))).map_err(refused)?;
    let keys = tape::capture(&song, at(Tap::Node(rhodes.pair()))).map_err(refused)?;
    Ok((drums, keys))
}

// ---- The cuts -----------------------------------------------------------------

/// The first cut: four phrases of two bars over the break's 32 slices.
fn first_cut(
    drums: &Material<Drummed>,
    grid: &[Slice<Drummed>],
) -> Result<[Phrase<Drummed>; 4], TapeError> {
    let ground = drums.straight(grid, Reach::Onward)?;
    // As played but for two snares into the bar line; in its second bar two
    // kicks borrowed and the late snare struck six times, falling.
    let one = (ground.clone())
        .take(14, BACK)?
        .take(15, BACK)?
        .take(24, KICK)?
        .take(26, KICK)?
        .take(28, LATE)?
        .hold(28, 4)?
        .strike(28, Strokes::even(6)?, -0.5)?;
    // A snare twice on weak sixteenths; the first half bar again in place
    // of the second bar's; a snare reversed over a beat; a kick in three
    // and a snare in four, rising.
    let mut two = ground.clone().take(6, 20)?.take(7, 20)?;
    for step in 0..8 {
        two = two.take(16 + step, step as usize)?;
    }
    let two = two
        .take(24, BACK)?
        .hold(24, 4)?
        .reverse(24)?
        .take(28, KICK)?
        .hold(28, 2)?
        .strike(28, Strokes::even(3)?, 0.0)?
        .take(30, SNARE)?
        .hold(30, 2)?
        .strike(30, Strokes::even(4)?, 1.0)?;
    // Kicks in threes across the first bar, the snare struck three times
    // over its last beat; the second bar's last two beats a snare drilled.
    let mut three = ground.clone();
    for (step, slice) in [(0, 0), (3, 3), (6, 6), (9, 0)] {
        three = three.take(step, slice)?;
    }
    let three = three
        .hold(12, 4)?
        .strike(12, Strokes::even(3)?, 0.0)?
        .take(24, SNARE)?
        .hold(24, 8)?
        .strike(24, Strokes::drill(12, 0.88)?, -0.5)?;
    // The snare first: each beat of the first bar swapped with its
    // neighbour; then the tape braked to a stop over the last two beats.
    let four = ground
        .swap(0, 4)?
        .swap(8, 12)?
        .take(22, 20)?
        .hold(24, 8)?
        .brake(24, Brake::new(1.6)?)?;
    Ok([one, two, three, four])
}

/// The second cut: four phrases cut another way.
fn second_cut(
    drums: &Material<Drummed>,
    grid: &[Slice<Drummed>],
) -> Result<[Phrase<Drummed>; 4], TapeError> {
    let ground = drums.straight(grid, Reach::Onward)?;
    // A snare a fifth down; a beat gated in twelve cells; a snare struck
    // eight times falling; a kick three times, a snare reversed, the late
    // snare drilled over two beats, rising.
    let one = (ground.clone())
        .take(4, BACK)?
        .pitch(4, -7.0)?
        .hold(8, 4)?
        .gate(8, Gate::cells(12, 0b1101_1011_0110)?)?
        .take(12, SNARE)?
        .hold(12, 4)?
        .strike(12, Strokes::even(8)?, -1.5)?
        .take(18, KICK)?
        .take(19, KICK)?
        .take(20, BACK)?
        .hold(20, 4)?
        .reverse(20)?
        .take(24, LATE)?
        .hold(24, 8)?
        .strike(24, Strokes::drill(32, 0.92)?, 0.25)?;
    // The first half bar at half speed, an octave down, over a whole bar;
    // then a snare doubled, a kick struck six times falling, a snare
    // drilled rising.
    let mut two = ground.clone();
    for i in 0..8u32 {
        let half = Bends::new(&[(0.0, 0.5)])?;
        two = two
            .take(2 * i, i as usize)?
            .hold(2 * i, 2)?
            .bend(2 * i, half)?;
    }
    let two = two
        .take(22, 20)?
        .take(23, 20)?
        .take(24, KICK)?
        .hold(24, 4)?
        .strike(24, Strokes::even(6)?, -2.0)?
        .take(28, BACK)?
        .hold(28, 4)?
        .strike(28, Strokes::drill(12, 0.85)?, 1.0)?;
    // Snares in threes, each a tone over the last; half a bar gated in
    // sixteen cells; a kick reversed, a snare in four, a kick falling.
    let mut three = ground.clone();
    for (k, step) in [0u32, 3, 6, 9, 12].into_iter().enumerate() {
        three = three.take(step, SNARE)?.pitch(step, 2.0 * k as f32)?;
    }
    let three = three
        .hold(16, 8)?
        .gate(16, Gate::cells(16, 0b1011_0110_1101_1011)?)?
        .take(24, KICK)?
        .hold(24, 2)?
        .reverse(24)?
        .take(26, BACK)?
        .hold(26, 2)?
        .strike(26, Strokes::even(4)?, 0.0)?
        .take(28, 16)?
        .hold(28, 4)?
        .strike(28, Strokes::even(3)?, -3.0)?;
    // A blast: kick and snare by turns for two beats, then a snare drilled
    // for two; the second bar with two borrowed strokes, its last two
    // beats a snare in sixteen falling into the end.
    let mut four = ground;
    for step in 0..8u32 {
        let slice = if step % 2 == 0 { KICK } else { BACK };
        four = four.take(step, slice)?;
    }
    let four = four
        .take(8, LATE)?
        .hold(8, 8)?
        .strike(8, Strokes::drill(20, 0.9)?, 0.4)?
        .take(18, 16)?
        .take(21, 20)?
        .take(24, 20)?
        .hold(24, 8)?
        .strike(24, Strokes::even(16)?, -0.75)?;
    Ok([one, two, three, four])
}

/// The breakdown's build, two bars of the take's snare alone, each stroke
/// its own slice and no more: in quarters a fourth down, then eighths
/// rising, then drilled.
fn build(
    drums: &Material<Drummed>,
    grid: &[Slice<Drummed>],
) -> Result<[Phrase<Drummed>; 2], TapeError> {
    let bar = drums.straight(grid.get(..GRID).unwrap_or(&[]), Reach::Span)?;
    let quarters = (bar.clone())
        .take(0, SNARE)?
        .hold(0, 16)?
        .strike(0, Strokes::even(4)?, 0.0)?
        .pitch(0, -5.0)?
        .velocity(0, 0.7)?;
    let roll = bar
        .take(0, BACK)?
        .hold(0, 8)?
        .strike(0, Strokes::even(8)?, 0.5)?
        .pitch(0, -4.0)?
        .take(8, BACK)?
        .hold(8, 8)?
        .strike(8, Strokes::drill(24, 0.93)?, 0.3)?;
    Ok([quarters, roll])
}

// ---- The song -----------------------------------------------------------------

fn map() -> Result<TempoMap, Refused> {
    TempoMap::anchored(
        RATE,
        (Beat::ZERO, SongFrame(0)),
        &[(Beat::ZERO, tempo(SLOW)?), (pos(TAKE, 0), tempo(FAST)?)],
    )
    .map_err(refused)
}

const MASTER: MasterSettings = MasterSettings::MELODIC;

/// The breakdown's pad: sooner than the catalogue's, so a bar's chord is
/// there within its bar.
const HELD: pad::Setting = pad::Setting {
    amp: pad::adsr(0.35, 1.0, 0.9, 1.2),
    bright: 0.4,
    spread: 18.0,
    gain: 0.5,
};

/// The players of the song that are written after the tape.
struct Players {
    rhodes: NodeRef<Bars>,
    lead: NodeRef<Chip>,
    acid: NodeRef<AcidSynth>,
    growl: NodeRef<Wobble>,
    kick: NodeRef<Gabber>,
    pad: NodeRef<Pad>,
    sub: NodeRef<WaveSynth>,
    box_: NodeRef<Bars>,
    riser: NodeRef<Riser>,
}

fn song() -> Result<Song, Refused> {
    let (drums_taken, keys_taken) = take()?;
    let mut s = SongBuilder::new(map()?);
    let space = Space {
        decay: 2.4,
        damp: 0.5,
        echo: 0.75 * 60_000.0 / FAST as f32,
        feedback: 0.35,
        ..Space::default()
    };
    let desk = Desk::with_master(&mut s, space, MASTER);
    s.bind(desk.room(), fx::Room::LOW_CUT, Curve::constant(250.0));
    let named = strokes()?.into_iter().map(|(b, l, _)| (b, l));
    let mut drums = Material::captured(&mut s, &drums_taken, named).map_err(refused)?;
    let chords = (0..TAKE).map(|b| (TapeBeat::new(pos(b, 0)), ()));
    let mut keys = Material::captured(&mut s, &keys_taken, chords).map_err(refused)?;

    // The break: straight, the first cut, the build, the second cut, and
    // its first beat braked over the end's first bar.
    let grid = drums.grid(TapeBeat::sixteenths(1)).map_err(refused)?;
    let step = sixteenths(1);
    let straight = drums.straight(&grid, Reach::Onward).map_err(refused)?;
    drums
        .write(&mut s, Beat::ZERO, step, &straight)
        .map_err(refused)?;
    for (p, phrase) in first_cut(&drums, &grid)
        .map_err(refused)?
        .iter()
        .enumerate()
    {
        let at = pos(FIRST + 2 * p, 0);
        drums.write(&mut s, at, step, phrase).map_err(refused)?;
    }
    for (p, phrase) in build(&drums, &grid).map_err(refused)?.iter().enumerate() {
        let at = pos(BUILD + p, 0);
        drums.write(&mut s, at, step, phrase).map_err(refused)?;
    }
    for (p, phrase) in second_cut(&drums, &grid)
        .map_err(refused)?
        .iter()
        .enumerate()
    {
        let at = pos(SECOND + 2 * p, 0);
        drums.write(&mut s, at, step, phrase).map_err(refused)?;
    }
    let last = (drums.straight(grid.get(..GRID).unwrap_or(&[]), Reach::Onward))
        .and_then(|p| p.hold(0, 16)?.brake(0, Brake::new(1.3)?))
        .map_err(refused)?;
    drums
        .write(&mut s, pos(END, 0), step, &last)
        .map_err(refused)?;

    // The take's Rhodes: straight under the intro; in the breakdown its
    // second bar (B flat) and then its first (D minor) crossed at a quarter
    // of the tape's speed in a cloud, two bars each.
    let bars = keys.grid(TapeBeat::new(Beat::whole(4))).map_err(refused)?;
    let intro = keys.straight(&bars, Reach::Onward).map_err(refused)?;
    keys.write(&mut s, Beat::ZERO, Beat::whole(4), &intro)
        .map_err(refused)?;
    for (i, bar) in [1usize, 0].into_iter().enumerate() {
        let Some(slice) = bars.get(bar) else {
            continue;
        };
        let quarter = Bends::new(&[(0.0, 0.25)]).map_err(refused)?;
        let smear = (keys.straight(std::slice::from_ref(slice), Reach::Span))
            .and_then(|p| p.grains(0, Cloud::SMEAR)?.bend(0, quarter))
            .map_err(refused)?;
        keys.write(&mut s, pos(DOWN + 2 * i, 0), Beat::whole(8), &smear)
            .map_err(refused)?;
    }

    // The break into the mix, its lows taken out under the gabber kick.
    let hp = s.add(fx::HighPass::new());
    let (in_, out) = (pos(SECOND, 0), pos(END, 0));
    let before = |b: Beat| b.checked_sub(TICK).unwrap_or(b);
    s.bind(
        hp,
        fx::HighPass::CUTOFF,
        Curve::new([
            (before(in_), 30.0),
            (in_, 180.0),
            (before(out), 180.0),
            (out, 30.0),
        ]),
    );
    let thin = s.chain(drums.deck().pair(), hp);
    let cut = Track {
        level: 1.0,
        room: Some(-20.0),
        ..Track::LOW
    };
    desk.track(&mut s, thin, cut);
    let cloud = Track {
        level: -16.0,
        room: Some(-6.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, keys.deck().pair(), cloud);

    let players = players(&mut s, &desk);
    write_rhodes(&mut s, players.rhodes);
    write_lead(&mut s, players.lead);
    write_low(&mut s, &players);
    write_breakdown(&mut s, &players);
    s.build().map_err(refused)
}

/// The players, each on its strip.
fn players(s: &mut SongBuilder, desk: &Desk) -> Players {
    let rhodes = s.add(Bars::new(struck::EPIANO));
    let lead = s.add(Chip::new(chip::CHIP_PULSE));
    let acid = s.add(AcidSynth::new(synth::ACID));
    let growl = s.add(Wobble::new(wobble::GROWL));
    let kick = s.add(Gabber::new(gabber::GABBER));
    let (pad, chorus) = pad::ensembled(s, Pad::with(HELD));
    let sub = s.add(WaveSynth::new(synth::SUB));
    let box_ = s.add(Bars::new(struck::MUSIC_BOX));
    let riser = s.add(Riser::new(riser::NOISE));

    let sent = |level: f32, pan: f32, room: f32, echo: Option<f32>| Track {
        level,
        pan,
        room: Some(room),
        echo,
        ..Track::PLAIN
    };
    let low = |level: f32| Track {
        level,
        ..Track::LOW
    };
    desk.track(s, rhodes.pair(), sent(-8.0, -0.15, -10.0, None));
    desk.track(s, lead.pair(), sent(-6.0, 0.15, -12.0, Some(-14.0)));
    desk.track(s, acid.pair(), low(-5.0));
    let pump = Pump {
        by: kick,
        when: |_: &Boom| true,
        depth: 0.6,
        release: 0.1,
    };
    desk.pumped(s, growl.pair(), low(-9.0), pump);
    desk.track(s, kick.pair(), low(-6.0));
    desk.track(s, chorus, sent(-21.0, 0.0, -6.0, None));
    desk.track(s, sub.pair(), low(-20.0));
    desk.track(s, box_.pair(), sent(-13.0, 0.1, -6.0, Some(-10.0)));
    desk.track(s, riser.pair(), sent(-12.0, 0.0, -8.0, None));
    Players {
        rhodes,
        lead,
        acid,
        growl,
        kick,
        pad,
        sub,
        box_,
        riser,
    }
}

/// The chord of bar `i` of a part whose chords turn every `chords.len()`.
fn turn(chords: &[Chord], i: usize) -> Chord {
    chords.get(i % chords.len().max(1)).copied().unwrap_or(DM9)
}

/// The Rhodes: stabs in three, three and two through the first cut (it
/// stops with the tape in the last bar), on the off-beats through the
/// second, and the end's chord.
fn write_rhodes(s: &mut SongBuilder, r: NodeRef<Bars>) {
    for bar in FIRST..DOWN {
        let (chord, _) = turn(&CUT_ONE, bar - FIRST);
        let stopped = bar + 1 == DOWN;
        for at in STABS_ONE.into_iter().filter(|at| !stopped || *at < 8) {
            for pitch in chord {
                let n = Note::new(pos(bar, at), sixteenths(2), key(*pitch));
                s.note(r, n.velocity(if at == 0 { 0.8 } else { 0.65 }));
            }
        }
    }
    for bar in SECOND..END {
        let (chord, _) = turn(&CUT_TWO, bar - SECOND);
        for at in STABS_TWO {
            for pitch in chord {
                let n = Note::new(pos(bar, at), sixteenths(1), key(*pitch));
                s.note(r, n.velocity(0.7));
            }
        }
    }
    for pitch in DM9.0 {
        let n = Note::new(pos(END, 0), sixteenths(2 * GRID), key(*pitch));
        s.note(r, n.velocity(0.8));
    }
}

/// The theme on the pulse: in the first cut's second half as written (a
/// half-width pulse); in the second cut an octave up on a thin one, the
/// second time each note in sixteenths, every other one an octave over.
fn write_lead(s: &mut SongBuilder, l: NodeRef<Chip>) {
    let bleep = |pitch: f32, stroke: chip::Stroke| Bleep { pitch, stroke };
    for (i, bar) in THEME.iter().enumerate() {
        for (at, len, pitch) in *bar {
            let hit = bleep(*pitch, chip::Stroke::Pulse50);
            let n = Note::new(pos(FIRST + 4 + i, *at), sixteenths(*len), hit);
            s.note(l, n.velocity(0.8));
        }
    }
    for (i, bar) in THEME_TWO.iter().enumerate() {
        for (at, len, pitch) in *bar {
            let high = *pitch + 12.0;
            let hit = bleep(high, chip::Stroke::Pulse12);
            let n = Note::new(pos(SECOND + i, *at), sixteenths(*len), hit);
            s.note(l, n.velocity(0.8));
            for k in 0..*len {
                let leap = if k % 2 == 1 { 12.0 } else { 0.0 };
                let hit = bleep(high + leap, chip::Stroke::Pulse25);
                let n = Note::new(pos(SECOND + 4 + i, at + k), sixteenths(1), hit);
                s.note(l, n.velocity(if k == 0 { 0.85 } else { 0.7 }));
            }
        }
    }
    let last = bleep(74.0, chip::Stroke::Pulse50);
    s.note(l, Note::new(pos(END, 0), sixteenths(8), last).velocity(0.7));
}

/// The low end: the acid line under the first cut (stopping with the
/// tape); under the second the gabber kick and the growl's wubs; the end's
/// root.
fn write_low(s: &mut SongBuilder, p: &Players) {
    for bar in FIRST..DOWN {
        let (_, root) = turn(&CUT_ONE, bar - FIRST);
        let stopped = bar + 1 == DOWN;
        for (at, len, over, accent) in ACID_LINE {
            if stopped && at >= 8 {
                continue;
            }
            let n = Note::new(pos(bar, at), sixteenths(len), Tone::at(root + over));
            s.note(p.acid, n.velocity(if accent { 1.0 } else { 0.7 }));
        }
    }
    for bar in SECOND..END {
        let i = bar - SECOND;
        let (_, root) = turn(&CUT_TWO, i);
        let kicks: &[usize] = if i < 4 { &FLOOR } else { &THREES };
        for at in kicks {
            let boom = Boom { pitch: 38.0 };
            s.note(
                p.kick,
                Note::new(pos(bar, *at), sixteenths(1), boom).velocity(1.0),
            );
        }
        // (The growl an octave under the Rhodes's root, inside its range.)
        let low = if root - 12.0 < 24.0 {
            root
        } else {
            root - 12.0
        };
        for (at, len, mouth) in WUBS {
            let wub = Wub::at(low).mouth(mouth);
            s.note(
                p.growl,
                Note::new(pos(bar, at), sixteenths(len), wub).velocity(0.9),
            );
        }
    }
    let wub = Wub::at(26.0).mouth(Mouth::Closing);
    s.note(
        p.growl,
        Note::new(pos(END, 0), sixteenths(GRID), wub).velocity(0.9),
    );
}

/// The breakdown: the pad and the sub on each bar's chord, the music box
/// with the theme's first two bars at half speed, and a riser under the
/// build.
fn write_breakdown(s: &mut SongBuilder, p: &Players) {
    for (i, (chord, root)) in BREAKDOWN.into_iter().enumerate() {
        let bar = DOWN + i;
        for pitch in chord {
            let n = Note::new(pos(bar, 0), sixteenths(GRID), Swell { pitch: *pitch });
            s.note(p.pad, n.velocity(0.7));
        }
        let n = Note::new(pos(bar, 0), sixteenths(GRID), Tone::at(root));
        s.note(p.sub, n.velocity(0.7));
    }
    for (i, bar) in THEME.iter().take(2).enumerate() {
        for (at, len, pitch) in *bar {
            let n = Note::new(pos(DOWN + 2 * i, 2 * at), sixteenths(2 * len), key(*pitch));
            s.note(p.box_, n.velocity(0.75));
        }
    }
    s.note(
        p.riser,
        Note::new(pos(BUILD, 0), sixteenths(2 * GRID), Sweep::RISE),
    );
}
