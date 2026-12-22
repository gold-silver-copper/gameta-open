//! The thall etude: 125 bpm, an eight-string tuned to F#, nine bars. A
//! dissonant chord dived on the bar, a pickup of chugs; four bars of a
//! riff in sevens (a cell of seven sixteenths, chugs on the open string and
//! a semitone over it, the rests between them the riff) against a half-time
//! kit, the cells coming round to the bar every two bars on an open chord;
//! three bars of held chords cut by a gate into a written stutter, a high
//! lead bent into its notes over them, swelling into a long room; then a
//! hard cut: one stab, and what is left is the lead's last note and the
//! room's tail.
//!
//! **Wet:** each guitar a mono take through its rig, placed hard left and
//! hard right (a balance a dry song drops: `drop_bound_dry`), summed onto a bus that runs through a parallel
//! grit drive over 600 Hz and a gate playing the written stutter, onto a
//! strip mono under 120 Hz; the lead into a long room and a dotted-eighth
//! echo; a clean voice of high clusters and a dark pad far off in the room.
//!
//! **Dry** ([`synth::song::Song::dry`] by rule): the same notes; the two takes in
//! the middle (a placement is an effect), through their rigs only: no grit,
//! no gate, no room, no echo.

use crate::etudes::{
    Etude, GRID, Hit, Lane, Mark, Measure, RATE, Refused, Struck, TICK, map, sixteenths,
};
use synth::fx::desk::{Bus, Desk, DriveBus, Space, Track};
use synth::fx::{Gate, Utility};
use synth::instruments::node::guitar::{self, Guitar};
use synth::instruments::node::Tone;
use synth::instruments::node::kit::{self, Drum, Kit, Stroke};
use synth::instruments::node::pad::{self, Pad, Swell};
use synth::instruments::storm::Group;
use synth::song::{Beat, Curve, Edge, NodeRef, Note, Song, SongBuilder};

/// 125 bpm.
const MBPM: u32 = 125_000;
/// Bars in all.
const BARS: usize = 9;

pub const ETUDE: Etude = Etude {
    name: "thall",
    says: "chugs in sevens on mono takes, then the takes hard apart, a grit \
           bus, a gated stutter, a bent lead into a long room, a hard cut",
    length: BARS,
    // (The second turn of the riff, the stutter and the lead, the cut.)
    from: 3,
    bars: BARS - 3,
    make: song,
    measure: Some(Measure {
        name: "side over middle above 120 Hz",
        of: wide,
        by: 2.0,
    }),
};

/// The etude's measure: how wide it is above the low-mono corner
/// ([`dsp::measure::side_over_mid`]).
fn wide(stereo: &[f32]) -> Option<f32> {
    dsp::measure::side_over_mid(stereo, RATE as f32, synth::fx::desk::LOW_MONO)
}

// ---- The score ---------------------------------------------------------------

/// The low string, F#1 (MIDI).
const ROOT: f32 = 30.0;
/// The open chord: the root, its fifth and octave, and the minor ninth
/// grinding over them.
const OPEN: [f32; 4] = [30.0, 37.0, 42.0, 43.0];

/// What the rhythm guitars play.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Riff {
    /// A palm-muted chug on the open string, or a semitone over it.
    Chug(f32),
    /// The open chord, let ring as long as it is held.
    Open,
    /// The open chord, dived on the bar as it rings (semitones).
    Dive(f32),
}

const RIFF: Lane<Riff> = Lane {
    name: "riff",
    marks: &[
        Mark::short('x', Riff::Chug(ROOT)),
        Mark::short('y', Riff::Chug(ROOT + 1.0)),
        Mark::held('O', Riff::Open),
        Mark::held('d', Riff::Dive(-4.0)),
    ],
    bars: &[
        "d=======x-x-xxyy",
        "x-xx--yx-xx--yx-",
        "xx--yx-xx--yO===",
        "x-xx--yx-xx--yx-",
        "xx--yx-xx--yd===",
        "O=======x-xx-x--",
        "O=======xx-x-yy-",
        "x-x-xx-xO=======",
        "O---------------",
    ],
};

/// How the gate cuts a sixteenth of the guitars: its second half shut, or
/// all of it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cut {
    Half,
    Whole,
}

const STUTTER: Lane<Cut> = Lane {
    name: "stutter",
    marks: &[Mark::short('c', Cut::Half), Mark::short('s', Cut::Whole)],
    bars: &[
        "----------------",
        "----------------",
        "----------------",
        "----------------",
        "----------------",
        "cc-cs-cs--------",
        "c-ccs-c---------",
        "--------c-c-cccc",
        "----------------",
    ],
};

const SNARE: Lane<Struck> = Lane {
    name: "snare",
    marks: &[
        Mark::short('s', (Drum::Snare, 1.0)),
        Mark::short('g', (Drum::Ghost, 0.5)),
    ],
    bars: &[
        "----------------",
        "--------s-------",
        "--------s-----g-",
        "--------s-------",
        "--------s---g-g-",
        "--------s-------",
        "--------s-----g-",
        "--------s---ssss",
        "s---------------",
    ],
};

const METAL: Lane<Struck> = Lane {
    name: "metal",
    marks: &[
        Mark::short('c', (Drum::China, 0.85)),
        Mark::short('C', (Drum::Crash, 0.95)),
        Mark::short('r', (Drum::Ride, 0.75)),
        Mark::short('1', (Drum::HighTom, 0.85)),
        Mark::short('2', (Drum::MidTom, 0.9)),
        Mark::short('3', (Drum::FloorTom, 0.95)),
    ],
    bars: &[
        "C-----------3322",
        "C---c---c---c---",
        "c---c---c---c---",
        "c---c---c---c---",
        "c---c---c---c-1-",
        "C-r-r-r-r-r-r-r-",
        "c-r-r-r-r-r-r-r-",
        "c-r-r-r-C-------",
        "----------------",
    ],
};

/// A note of a voice over the riff: from a sixteenth of a bar, so many
/// sixteenths long, its pitch, and a bend (semitones, reached from a
/// sixteenth into it to another; none: 0).
#[derive(Clone, Copy)]
struct Sung {
    bar: usize,
    at: usize,
    len: usize,
    pitch: f32,
    bend: (f32, usize, usize),
}

const fn sung(bar: usize, at: usize, len: usize, pitch: f32) -> Sung {
    Sung {
        bar,
        at,
        len,
        pitch,
        bend: (0.0, 0, 0),
    }
}

const fn bent(bar: usize, at: usize, len: usize, pitch: f32, bend: (f32, usize, usize)) -> Sung {
    Sung {
        bend,
        ..sung(bar, at, len, pitch)
    }
}

/// The lead: high, answering the stutter (silent where the gate cuts, in
/// the chugs between), bent up into its notes; its last, a scream bent
/// down, let ring through the cut.
const LEAD: &[Sung] = &[
    bent(5, 8, 6, 85.0, (1.0, 3, 5)),
    sung(5, 14, 2, 83.0),
    bent(6, 8, 4, 79.0, (2.0, 1, 3)),
    sung(6, 12, 4, 78.0),
    bent(7, 0, 4, 85.0, (1.0, 1, 3)),
    bent(7, 4, 4, 86.0, (-1.0, 2, 4)),
    bent(8, 0, 12, 90.0, (-2.0, 8, 12)),
];

/// The clean voice: clusters a semitone apart, high, a bar or so each.
const UPPER: &[Sung] = &[
    sung(1, 0, 6, 73.0),
    sung(1, 6, 10, 74.0),
    sung(2, 0, 12, 77.0),
    sung(2, 0, 12, 78.0),
    sung(3, 0, 6, 73.0),
    sung(3, 6, 10, 72.0),
    sung(4, 0, 12, 70.0),
    sung(4, 0, 12, 71.0),
];

/// The bass under the guitars (dB).
const BASS_DB: f32 = 1.9;

/// The pad under the lead: F#, C# and the minor ninth.
const PAD: [f32; 3] = [54.0, 61.0, 67.0];

/// The room: long and dark, the echo a dotted eighth.
fn space() -> Space {
    Space {
        decay: 5.0,
        size: 1.6,
        damp: 0.5,
        predelay: 0.03,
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

/// The etude's song.
fn song() -> Result<Song, Refused> {
    let riff = RIFF.hits(BARS)?;
    let stutter = STUTTER.hits(BARS)?;
    let snare = SNARE.hits(BARS)?;
    let metal = METAL.hits(BARS)?;
    let mut s = SongBuilder::new(map(MBPM)?);
    let desk = Desk::new(&mut s, space());
    // (The room's tail hears nothing of the lows: they stay in the middle.)
    s.bind(desk.room(), synth::fx::Room::LOW_CUT, Curve::constant(300.0));
    let k = s.add(Kit::new(kit::TIGHT));
    let takes =
        [11, 29].map(|seed| guitar::rigged(&mut s, Guitar::with(guitar::THALL.patch).seed(seed)));
    let (bass, bass_sound) = guitar::rigged(&mut s, Guitar::with(guitar::BASSGTR.patch));
    let (lead, lead_sound) = guitar::rigged(&mut s, Guitar::with(guitar::LEAD.patch).seed(7));
    let upper = s.add(Guitar::with(guitar::CLEAN.patch).seed(3));
    let (p, chorus) = pad::ensembled(&mut s, Pad::with(pad::DARK.pad));

    // The kit, tight and close; the cymbals a little into the room.
    kit::mixed(&desk, &mut s, k, |group| match group {
        Group::Kick => Track::LOW,
        Group::Snare => Track {
            level: -2.0,
            room: Some(-18.0),
            ..Track::PLAIN
        },
        Group::Cymbals => Track {
            level: -6.0,
            room: Some(-20.0),
            ..Track::PLAIN
        },
        Group::Hats | Group::Toms | Group::Hands => Track {
            level: -4.0,
            ..Track::PLAIN
        },
    });
    // The takes hard apart, the grit beside them; the bass under them (a
    // kick on each of its notes: no pump, they are one stroke); the
    // stutter cutting the band, one strip mono under 120 Hz.
    let bus = s.add(Utility::new());
    for ((_, sound), side) in takes.into_iter().zip([-1.0, 1.0]) {
        let place = s.add(Utility::new());
        // (Hard to one side, and up by the half of its power the silent
        // side took, 10 log10 2 dB: a dry sum of two takes is as loud as
        // the two apart.)
        s.bind(place, Utility::BALANCE, Curve::constant(side));
        s.bind(place, Utility::GAIN, Curve::constant(10.0 * 2f32.log10()));
        // (The placement is the wet's: dry, both takes in the middle.)
        s.drop_bound_dry(place, Utility::BALANCE);
        s.drop_bound_dry(place, Utility::GAIN);
        let placed = s.chain(sound, place);
        s.wire(placed, bus.pair());
    }
    let grit = DriveBus {
        drive: 0.7,
        crossover: 600.0,
    };
    let gritty = desk.drive_bus(&mut s, bus.pair(), grit);
    let under = s.add(Utility::new());
    s.bind(under, Utility::GAIN, Curve::constant(BASS_DB));
    let gate = s.add(Gate::new());
    s.bind(gate, Gate::THRESHOLD, cuts(&stutter));
    s.bind(gate, Gate::HOLD, Curve::constant(0.0));
    let bass_under = s.chain(bass_sound, under);
    s.wire(bass_under, gate.pair());
    s.wire(gritty, gate.pair());
    let guitars = Track {
        level: -4.0,
        low_mono: true,
        room: Some(-20.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, gate.pair(), guitars);
    // The lead: into the echo, and into the room swelling as it climbs.
    let lone = Track {
        level: -1.1,
        echo: Some(-16.0),
        ..Track::PLAIN
    };
    let mut leads = desk.track(&mut s, lead_sound, lone);
    let swell = Curve::new([(pos(5, 0), -18.0), (pos(8, 0), 0.0)]);
    desk.ride_send(&mut s, &mut leads, Bus::Room, swell)
        .map_err(|e| e.to_string())?;
    // The clean clusters and the pad, far off.
    desk.track(
        &mut s,
        upper.pair(),
        Track {
            level: -27.0,
            pan: 0.2,
            room: Some(-6.0),
            ..Track::PLAIN
        },
    );
    desk.track(
        &mut s,
        chorus,
        Track {
            level: -17.0,
            room: Some(-8.0),
            ..Track::PLAIN
        },
    );

    write_riff(&mut s, takes.map(|(g, _)| g), bass, &riff);
    write_kit(&mut s, k, &riff, &snare, &metal);
    write_sung(&mut s, lead, LEAD, 0.85);
    write_sung(&mut s, upper, UPPER, 0.55);
    for pitch in PAD {
        let note = Note::new(pos(5, 8), sixteenths(3 * GRID - 8), Swell { pitch });
        s.note(p, note.velocity(0.6));
    }
    s.build().map_err(|e| format!("thall: {e:?}"))
}

/// The gate's threshold: open (under everything) but where the stutter cuts
/// a sixteenth, shut (over full scale) for its second half or all of it,
/// each change a tick's ramp.
fn cuts(stutter: &[Hit<Cut>]) -> Curve<synth::song::Db> {
    let (open, shut) = (-96.0, 6.0);
    // (Shut or open, a 32nd at a time.)
    let mut cut = vec![false; 2 * BARS * GRID + 1];
    for h in stutter {
        let halves = match h.is {
            Cut::Half => 2 * h.at + 1..2 * h.at + 2,
            Cut::Whole => 2 * h.at..2 * h.at + 2,
        };
        for c in cut.iter_mut().take(halves.end).skip(halves.start) {
            *c = true;
        }
    }
    let states = cut.iter().map(|c| if *c { shut } else { open });
    Curve::grid(Beat::parts::<8>(1), Edge::After(TICK), states)
}

/// The riff on both takes, and the bass under it: a chug a sixteenth's most
/// (palm-muted), a chord its length, a dive the chord pushed down on the bar
/// as it rings; the bass the low string under each.
fn write_riff(
    s: &mut SongBuilder,
    takes: [NodeRef<Guitar>; 2],
    bass: NodeRef<Guitar>,
    riff: &[Hit<Riff>],
) {
    let short = Beat::parts::<16>(3);
    for h in riff {
        let (at, len) = (sixteenths(h.at), sixteenths(h.len));
        let dive = |by: f32| Curve::new([(Beat::ZERO, 0.0), (len, by)]);
        for g in takes {
            match h.is {
                Riff::Chug(pitch) => {
                    s.note(g, Note::new(at, short, Tone::at(pitch)).velocity(0.92))
                }
                Riff::Open | Riff::Dive(_) => {
                    for pitch in OPEN {
                        let mut n = Note::new(at, len, Tone::at(pitch)).velocity(1.0);
                        if let Riff::Dive(by) = h.is {
                            n = n.curve(Guitar::PITCH, dive(by));
                        }
                        s.note(g, n);
                    }
                }
            }
        }
        let low = match h.is {
            Riff::Chug(pitch) => Note::new(at, short, Tone::at(pitch)).velocity(0.9),
            Riff::Open => Note::new(at, len, Tone::at(ROOT)).velocity(0.95),
            Riff::Dive(by) => {
                let n = Note::new(at, len, Tone::at(ROOT)).velocity(0.95);
                n.curve(Guitar::PITCH, dive(by))
            }
        };
        s.note(bass, low);
    }
}

/// The kit: a kick on every stroke of the riff, the snare and the metal as
/// written.
fn write_kit(
    s: &mut SongBuilder,
    k: NodeRef<Kit>,
    riff: &[Hit<Riff>],
    snare: &[Hit<Struck>],
    metal: &[Hit<Struck>],
) {
    let short = sixteenths(1);
    for h in riff {
        let v = match h.is {
            Riff::Chug(_) => 0.9,
            Riff::Open | Riff::Dive(_) => 1.0,
        };
        s.note(
            k,
            Note::new(sixteenths(h.at), short, Stroke::of(Drum::Kick)).velocity(v),
        );
    }
    for h in snare.iter().chain(metal) {
        let (drum, v) = h.is;
        s.note(
            k,
            Note::new(sixteenths(h.at), short, Stroke::of(drum)).velocity(v),
        );
    }
}

/// A voice's notes, each bent as written.
fn write_sung(s: &mut SongBuilder, g: NodeRef<Guitar>, notes: &[Sung], velocity: f32) {
    for n in notes {
        let len = sixteenths(n.len);
        let mut note = Note::new(pos(n.bar, n.at), len, Tone::at(n.pitch)).velocity(velocity);
        let (by, from, to) = n.bend;
        if by != 0.0 {
            let bend = Curve::new([(sixteenths(from), 0.0), (sixteenths(to), by)]);
            note = note.curve(Guitar::PITCH, bend);
        }
        s.note(g, note);
    }
}
