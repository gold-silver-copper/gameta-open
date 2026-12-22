//! The black metal etude: 200 bpm, E minor (its seventh raised), thirteen
//! bars. Two guitars tremolo-picking one line a third apart over a blast
//! (kick and snare alternating sixteenths, a crash on every beat) and a
//! cold pad; the blast gives way to four bars in half time, the lines
//! slowing to whole bars, a lead scooping up into its notes over them; then
//! the blast and the first lines again, and the last chord let ring.
//!
//! **Wet:** through the half time the room swells (its return rising, its
//! tail lengthening) until the band is drowned in it; at the blast's
//! return the whole mix collapses: folded toward mono, crushed (its rate
//! and depth held down) and closed down to a lo-fi band, the drowned room
//! with it, sinking further through the last bars.
//!
//! **Dry** ([`synth::song::Song::dry`] by rule): the same notes, the strips and the
//! master: no room, no echo, no collapse.

use crate::etudes::{
    Etude, GRID, Hit, Lane, Mark, Measure, RATE, Refused, Struck, map, sixteenths,
};
use synth::fx::desk::{Bus, Desk, Space, Track};
use synth::fx::{Both, Crush, Filter, Utility};
use synth::instruments::node::guitar::{self, Guitar};
use synth::instruments::node::{Art, Tone};
use synth::instruments::node::kit::{self, Drum, Kit, Stroke};
use synth::instruments::node::pad::{self, Pad, Swell};
use synth::instruments::storm::Group;
use synth::song::{Beat, Curve, NodeRef, Note, Song, SongBuilder};

/// 200 bpm.
const MBPM: u32 = 200_000;
/// Bars in all: four of blast, four in half time, four of blast, the end.
const BARS: usize = 13;
const HALF: usize = 4;
const BLAST: usize = 8;
const END: usize = 12;

pub const ETUDE: Etude = Etude {
    name: "black-metal",
    says: "tremolo lines a third apart over blasts and a cold pad, a half-time \
           lead, the room swelling until the band drowns, a crushed lo-fi collapse",
    length: BARS,
    // (The half time and the collapse: the measure's two halves.)
    from: HALF,
    bars: 2 * HALF,
    make: song,
    measure: Some(Measure {
        name: "its top closing down against its bottom, first half to second",
        of: closing,
        by: 1.5,
    }),
};

/// The etude's measure: how far its top closes down
/// ([`dsp::measure::closing`]).
fn closing(stereo: &[f32]) -> Option<f32> {
    dsp::measure::closing(stereo, RATE as f32)
}

// ---- The score ---------------------------------------------------------------

/// A tremolo line: notes in order, each so many beats long (a stroke every
/// sixteenth), at a pitch (MIDI).
type Line = &'static [(usize, f32)];

/// The first lines, a bar each of an E minor turn: the upper line, and the
/// lower a third under it in the scale.
const UPPER: Line = &[
    (2, 71.0),
    (1, 69.0),
    (1, 67.0),
    (2, 66.0),
    (1, 67.0),
    (1, 64.0),
    (2, 72.0),
    (1, 71.0),
    (1, 69.0),
    (2, 69.0),
    (1, 71.0),
    (1, 75.0),
];
const LOWER: Line = &[
    (2, 67.0),
    (1, 66.0),
    (1, 64.0),
    (2, 63.0),
    (1, 64.0),
    (1, 60.0),
    (2, 69.0),
    (1, 67.0),
    (1, 66.0),
    (2, 66.0),
    (1, 67.0),
    (1, 71.0),
];
/// The half time: the lines slowed to bars.
const UPPER_HALF: Line = &[(4, 67.0), (4, 66.0), (2, 64.0), (2, 66.0), (4, 63.0)];
const LOWER_HALF: Line = &[(4, 64.0), (4, 63.0), (2, 60.0), (2, 63.0), (4, 59.0)];
/// The bass's roots, a bar each, from the start, from the half time, and
/// the last.
const ROOTS: [f32; 4] = [28.0, 35.0, 33.0, 35.0];
const ROOTS_HALF: [f32; 4] = [28.0, 35.0, 36.0, 35.0];
const LAST: f32 = 28.0;

/// The lead over the half time: a beat count, a pitch, and how hard (over
/// 0.75 scooped up from two semitones under, over 0.55 from one).
const LEAD: &[(usize, f32, f32)] = &[
    (2, 83.0, 0.9),
    (1, 81.0, 0.6),
    (1, 79.0, 0.6),
    (3, 78.0, 0.9),
    (1, 79.0, 0.6),
    (2, 76.0, 0.9),
    (1, 78.0, 0.6),
    (1, 79.0, 0.65),
    (4, 87.0, 0.95),
    (3, 88.0, 0.95),
];

/// The pad: cold open fifths and a ninth, high; then a B over D#.
const PAD: [(usize, usize, &[f32]); 3] = [
    (0, HALF, &[64.0, 71.0, 78.0]),
    (HALF, HALF, &[63.0, 66.0, 71.0]),
    (BLAST, BARS - BLAST, &[64.0, 71.0, 78.0]),
];

/// A pad written for this song: slow to come, thin and bright, cold.
const COLD: pad::Setting = pad::Setting {
    amp: pad::adsr(1.2, 1.0, 0.85, 2.5),
    bright: 0.5,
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
        "K-k-k-k-K-k-k-k-",
        "K-------K-K-----",
        "K-------K-K-----",
        "K-------K-K-----",
        "K-------K-K--kkk",
        "K-k-k-k-K-k-k-k-",
        "K-k-k-k-K-k-k-k-",
        "K-k-k-k-K-k-k-k-",
        "K-k-k-k-K-k-k-k-",
        "K---------------",
    ],
};

const SNARES: Lane<Struck> = Lane {
    name: "snares",
    marks: &[
        Mark::short('s', (Drum::Snare, 0.95)),
        Mark::short('S', (Drum::Snare, 1.0)),
    ],
    bars: &[
        "-s-s-s-s-s-s-s-s",
        "-s-s-s-s-s-s-s-s",
        "-s-s-s-s-s-s-s-s",
        "-s-s-s-s-s-s-s-s",
        "--------S-------",
        "--------S-------",
        "--------S-------",
        "--------S---ssSS",
        "-s-s-s-s-s-s-s-s",
        "-s-s-s-s-s-s-s-s",
        "-s-s-s-s-s-s-s-s",
        "-s-s-s-s-s-s-s-s",
        "S---------------",
    ],
};

const METAL: Lane<Struck> = Lane {
    name: "metal",
    marks: &[
        Mark::short('C', (Drum::Crash, 0.9)),
        Mark::short('c', (Drum::Crash, 0.7)),
        Mark::short('r', (Drum::Ride, 0.75)),
        Mark::short('1', (Drum::HighTom, 0.85)),
        Mark::short('2', (Drum::MidTom, 0.9)),
    ],
    bars: &[
        "C---c---c---c---",
        "c---c---c---c---",
        "c---c---c---c---",
        "c---c---c---c---",
        "C---r---r---r---",
        "r---r---r---r---",
        "r---r---r---r---",
        "r---r---1-12----",
        "C---c---c---c---",
        "c---c---c---c---",
        "c---c---c---c---",
        "c---c---c---c---",
        "C---------------",
    ],
};

/// The room: a big cold hall, the echo a dotted eighth.
fn space() -> Space {
    Space {
        decay: 3.0,
        size: 1.8,
        damp: 0.35,
        predelay: 0.02,
        echo: 0.75 * 60_000.0 / MBPM as f32,
        feedback: 0.4,
        echo_low: 400.0,
    }
}

// ---- The song ----------------------------------------------------------------

/// Sixteenth `s` of bar `bar`.
const fn pos(bar: usize, s: usize) -> Beat {
    sixteenths(bar * GRID + s)
}

/// The etude's song.
fn song() -> Result<Song, Refused> {
    let kicks = KICKS.hits(BARS)?;
    let snares = SNARES.hits(BARS)?;
    let metal = METAL.hits(BARS)?;
    let mut s = SongBuilder::new(map(MBPM)?);
    let mut desk = Desk::new(&mut s, space());
    // (The room's tail stays out of the lows as it swells.)
    s.bind(desk.room(), synth::fx::Room::LOW_CUT, Curve::constant(250.0));
    let k = s.add(Kit::new(kit::STAGE));
    // (Single takes, bright: each tremolo stroke heard, each line on its
    // side.)
    let upper = guitar::rigged(&mut s, Guitar::with(guitar::GUITAR.patch).seed(5));
    let lower = guitar::rigged(&mut s, Guitar::with(guitar::GUITAR.patch).seed(17));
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
    for (take, pan) in [(upper, -0.55), (lower, 0.55)] {
        let t = Track {
            level: -6.0,
            pan,
            room: Some(-6.0),
            ..Track::LOW
        };
        desk.track(&mut s, take.1, t);
    }
    let low = Track {
        level: -11.1,
        ..Track::LOW
    };
    desk.track(&mut s, bass.1, low);
    let lone = Track {
        level: -3.1,
        room: Some(-4.0),
        echo: Some(-16.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, lead.1, lone);
    let pads = Track {
        level: -8.0,
        room: Some(-4.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, chorus, pads);
    drown(&mut s, &mut desk)?;
    fall(&mut s, &mut desk);

    write_kit(&mut s, k, &kicks, &snares, &metal);
    for (g, (first, half)) in [
        (upper.0, (UPPER, UPPER_HALF)),
        (lower.0, (LOWER, LOWER_HALF)),
    ] {
        let last = tremolo(&mut s, g, 0, first);
        let last = tremolo(&mut s, g, last, half);
        let last = tremolo(&mut s, g, last, first);
        let end = first.first().ok_or("black metal: an empty line")?.1;
        tremolo(&mut s, g, last, &[(4, end)]);
    }
    let roots = ROOTS.iter().chain(&ROOTS_HALF).chain(&ROOTS).chain([&LAST]);
    let bars: Vec<(usize, f32)> = roots.map(|r| (4, *r)).collect();
    tremolo(&mut s, bass.0, 0, &bars);
    let mut at = HALF * GRID;
    for (beats, pitch, v) in LEAD {
        let len = 4 * beats;
        let note = Note::new(sixteenths(at), sixteenths(len), Tone::at(*pitch));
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
    s.build().map_err(|e| format!("black metal: {e:?}"))
}

/// The room drowning the band through the half time: its return rising
/// 20 dB (from far under the band to over it) and its tail lengthening
/// from three seconds to twelve, held there.
fn drown(s: &mut SongBuilder, desk: &mut Desk) -> Result<(), Refused> {
    let (from, to) = (pos(HALF, 0), pos(BLAST, 0));
    let up = Curve::new([(from, -12.0), (to, 8.0)]);
    desk.ride_return(s, Bus::Room, up)
        .map_err(|e| e.to_string())?;
    let longer = Curve::new([(from, 3.0), (to, 12.0)]);
    desk.ride_decay(s, longer).map_err(|e| e.to_string())
}

/// The collapse at the blast's return, on the whole mix: folded toward the
/// middle, crushed and closed down over its first two beats, then sinking
/// further through the last bars: three stages inserted in series.
fn fall(s: &mut SongBuilder, desk: &mut Desk) {
    let (on, down) = (pos(BLAST, 0), pos(BLAST, 8));
    let (deeper, last) = (pos(BLAST + 2, 0), pos(END, 0));
    let fold = s.add(Utility::new());
    s.bind(fold, Utility::MONO, Curve::new([(on, 0.0), (down, 0.9)]));
    // (The fold is the wet's: a dry song keeps the band as wide as it is.)
    s.drop_bound_dry(fold, Utility::MONO);
    let crush = s.add(Both::<Crush>::new());
    let rate = Curve::new([
        (on, RATE as f32),
        (down, 7_000.0),
        (deeper, 7_000.0),
        (last, 3_200.0),
    ]);
    s.bind(crush, Both::port(Crush::RATE), rate);
    let bits = Curve::new([(on, 24.0), (down, 7.0), (deeper, 7.0), (last, 4.5)]);
    s.bind(crush, Both::port(Crush::BITS), bits);
    let shut = s.add(Both::<Filter>::new());
    let cutoff = Curve::new([
        (on, 20_000.0),
        (down, 2_600.0),
        (deeper, 2_600.0),
        (last, 1_400.0),
    ]);
    s.bind(shut, Both::port(Filter::CUTOFF), cutoff);
    s.bind(shut, Both::port(Filter::Q), Curve::constant(0.9));
    desk.insert(s, fold);
    desk.insert(s, crush);
    desk.insert(s, shut);
}

/// `line`'s notes from sixteenth `from`, tremolo-picked a stroke a
/// sixteenth; where it ends.
fn tremolo(s: &mut SongBuilder, g: NodeRef<Guitar>, from: usize, line: &[(usize, f32)]) -> usize {
    let mut at = from;
    for (beats, pitch) in line {
        for _ in 0..4 * beats {
            let stroke = Tone::at(*pitch).art(Art::Tremolo);
            s.note(
                g,
                Note::new(sixteenths(at), sixteenths(1), stroke).velocity(0.85),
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
