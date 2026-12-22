//! The dubstep etude: 140 bpm in half time, F minor. Two bars in (a dark pad,
//! the bass held shut, a kick and hats), two of build (a snare roll that
//! speeds up to a rush of 32nds rising in pitch, the bass's mouth stepping
//! 1/2, 1/4, 1/8T, 1/16 as fold, throat and drive climb, the pad swelling
//! into the room, a dive into a half bar's rest with the last snare thrown
//! into the echo and the hall cut dead before the downbeat), then six bars
//! of drop: a growl answering itself bar by bar, its mouth on a beat
//! oscillator whose rate steps through each bar as written, under a
//! half-time kit that pumps it on every kick.
//!
//! **Dry** ([`synth::song::Song::dry`] by rule): the same notes (their pitch dives,
//! their levels and the kit's tunings are writing, and stay), the bass's
//! mouth shut and still (nothing bound to its `MOUTH`, `FOLD`, `THROAT` and
//! `DRIVE`: the growl preset as it is, a dark held tone over its sub), no
//! room, no echo; the strips, the ducking, the width and the master as they
//! are.

use crate::etudes::{Etude, GRID, Hit, Lane, Mark, Measure, RATE, Refused, map, sixteenths};
use dsp::MasterSettings;
use synth::fx::desk::{Bus, Desk, Pump, Space, Strip, Track};
use synth::instruments::node::kit::{self, Drum, Kit, Stroke};
use synth::instruments::node::pad::{self, Pad, Swell};
use synth::instruments::node::wobble::{self, Wobble};
use synth::instruments::node::Tone;
use synth::instruments::storm::Group;
use synth::song::{Beat, Curve, Lfo, Map, NodeRef, Note, Ratio, Song, SongBuilder, Source, Wave};

/// 140 bpm.
const MBPM: u32 = 140_000;

pub const ETUDE: Etude = Etude {
    name: "dubstep",
    says: "a growl on a stepped beat oscillator, fold and throat climbing into \
           the drop, kick-pumped, an echo throw, a room swell cut dead",
    length: BARS,
    // (The last bar of the build, its rest, and all six of the drop.)
    from: BUILD + 1,
    bars: BARS - (BUILD + 1),
    make: song,
    measure: Some(Measure {
        name: "timbre movement at a wub's speed (octaves)",
        of: wub,
        by: 1.6,
    }),
};

/// The etude's measure: how much its bass wubs ([`dsp::measure::wub`]).
fn wub(stereo: &[f32]) -> Option<f32> {
    dsp::measure::wub(stereo, RATE as f32)
}

// ---- The score ---------------------------------------------------------------

/// Bars in all: two in, two of build, six of drop.
const BARS: usize = 10;
const BUILD: usize = 2;
const DROP: usize = 4;
/// The sixteenth of the build's last bar where everything stops: the rest.
const REST: usize = 8;

/// F minor's notes for the bass (MIDI).
const EB1: f32 = 27.0;
const F1: f32 = 29.0;
const GB1: f32 = 30.0;
const AB1: f32 = 32.0;
const C2: f32 = 36.0;
const F2: f32 = 41.0;

/// A bass note: from a sixteenth of its bar, so many sixteenths long, its
/// pitch, a dive (semitones over its length, 0: none) and its level (dB).
#[derive(Clone, Copy)]
struct Growl {
    from: usize,
    len: usize,
    pitch: f32,
    dive: f32,
    db: f32,
}

const fn n(from: usize, len: usize, pitch: f32) -> Growl {
    Growl {
        from,
        len,
        pitch,
        dive: 0.0,
        db: 0.0,
    }
}

/// A short note a little under the line's level: a chop.
const fn chop(from: usize, len: usize, pitch: f32) -> Growl {
    Growl {
        db: -2.0,
        ..n(from, len, pitch)
    }
}

const fn dive(from: usize, len: usize, pitch: f32, dive: f32) -> Growl {
    Growl {
        dive,
        ..n(from, len, pitch)
    }
}

/// How fast the mouth moves, from a sixteenth of the bar: its period in
/// beats. The oscillator starts again, shut, at every change.
type Rates = &'static [(usize, Beat)];

const HALF: Beat = Beat::parts::<1>(2);
const DOTTED: Beat = Beat::parts::<2>(3);
const QUARTER: Beat = Beat::parts::<1>(1);
const TRIPLET: Beat = Beat::parts::<3>(1);
const SIXTEENTH: Beat = Beat::parts::<4>(1);

/// The call: a stutter on the downbeat, one long yawning wub, its mouth
/// quickening through the rest of the bar.
const CALL: &[Growl] = &[n(0, 8, F1), n(8, 4, F1), n(12, 4, AB1)];
const CALL_RATES: Rates = &[(0, SIXTEENTH), (2, DOTTED), (8, TRIPLET), (12, SIXTEENTH)];
/// The answer: quick chops, the octave between them, then a slow yawn
/// diving down.
const ANSWER: &[Growl] = &[
    n(0, 4, F1),
    chop(4, 2, F2),
    chop(6, 2, GB1),
    dive(8, 8, C2, -7.0),
];
const ANSWER_RATES: Rates = &[(0, TRIPLET), (4, SIXTEENTH), (8, HALF)];
/// The call again, lower and rougher at its end.
const CALL_LOW: &[Growl] = &[n(0, 8, F1), n(8, 4, EB1), n(12, 4, GB1)];
const CALL_LOW_RATES: Rates = &[(0, SIXTEENTH), (2, DOTTED), (8, SIXTEENTH), (12, TRIPLET)];
/// The last answer: the chops, then a dive an octave down.
const LAST: &[Growl] = &[
    n(0, 4, F1),
    chop(4, 2, F2),
    chop(6, 2, AB1),
    dive(8, 8, F1, -12.0),
];

/// The build: held, the mouth stepping 1/2, 1/4, then 1/8T, 1/16, the last
/// note diving into the rest.
const BUILD_ONE: &[Growl] = &[n(0, 8, F1), n(8, 8, F1)];
const BUILD_ONE_RATES: Rates = &[(0, HALF), (8, QUARTER)];
const BUILD_TWO: &[Growl] = &[n(0, 4, F1), dive(4, 4, F1, -12.0)];
const BUILD_TWO_RATES: Rates = &[(0, TRIPLET), (4, SIXTEENTH)];

/// Each bar's bass and its mouth's rates, from the build on.
const BASS: [(&[Growl], Rates); BARS - BUILD] = [
    (BUILD_ONE, BUILD_ONE_RATES),
    (BUILD_TWO, BUILD_TWO_RATES),
    (CALL, CALL_RATES),
    (ANSWER, ANSWER_RATES),
    (CALL_LOW, CALL_LOW_RATES),
    (ANSWER, ANSWER_RATES),
    (CALL, CALL_RATES),
    (LAST, ANSWER_RATES),
];

/// The snares: the backbeat with a clap on it, a stroke of the roll, and a
/// roll of 32nds for as long as it is held.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Snare {
    Back,
    Roll,
    Rush,
}

/// The metal: a closed hat, an open hat, a crash.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Metal {
    Hat,
    Open,
    Crash,
}

/// The kit a bar at a time, a mark a sixteenth.
const KICKS: Lane<()> = Lane {
    name: "kicks",
    marks: &[Mark::short('k', ())],
    bars: &[
        "k---------------",
        "k---------------",
        "k-------k-------",
        "k-------k-------",
        "k---------k-----",
        "k---------k---k-",
        "k---------k-----",
        "k-----k---k-----",
        "k---------k-----",
        "k---------k-----",
    ],
};
const SNARES: Lane<Snare> = Lane {
    name: "snares",
    marks: &[
        Mark::short('s', Snare::Back),
        Mark::short('r', Snare::Roll),
        Mark::held('R', Snare::Rush),
    ],
    bars: &[
        "----------------",
        "--------s-------",
        "r-r-r-r-r-r-r-r-",
        "rrrrR===s-------",
        "--------s-------",
        "--------s-------",
        "--------s-------",
        "--------s-----r-",
        "--------s-------",
        "--------s-------",
    ],
};
const METAL: Lane<Metal> = Lane {
    name: "metal",
    marks: &[
        Mark::short('h', Metal::Hat),
        Mark::short('o', Metal::Open),
        Mark::short('C', Metal::Crash),
    ],
    bars: &[
        "--h---h---h---h-",
        "--h---h---h---h-",
        "h-h-h-h-h-h-h-h-",
        "hhhhhhhh--------",
        "C-h-h-h-h-h-h-o-",
        "h-h-h-h-h-h-h-o-",
        "h-hhh-h-h-hhh-o-",
        "h-h-h-h-h-h-hho-",
        "C-h-h-h-h-h-h-o-",
        "h-h-h-h-h-hhh-o-",
    ],
};

/// The roll's rush: 32nds, eight strokes a beat (strokes a second).
const RUSH: f32 = 8.0 * MBPM as f32 / 60_000.0;
/// The backbeat snare tuned down for its chest (semitones), and the roll
/// rising from under it to over it through the build.
const CHEST: f32 = -2.5;
const ROLL: (f32, f32) = (-3.0, 5.0);

/// The pad under the intro and the build: a minor ninth on F, then on Db.
const PAD: [(usize, usize, &[f32]); 2] = [
    (0, 2, &[53.0, 56.0, 60.0, 63.0]),
    (2, 2, &[49.0, 56.0, 60.0, 65.0]),
];

/// A pad for the build, written here (no row has one this slow and dark):
/// a long swell, a low ladder, wide.
const BUILD_PAD: pad::Setting = pad::Setting {
    amp: pad::adsr(2.4, 1.0, 0.9, 0.08),
    bright: 0.16,
    spread: 22.0,
    gain: 0.5,
};

/// The master: the band's, its soft clip driven for the drop's weight.
const MASTER: MasterSettings = MasterSettings {
    drive: 0.35,
    makeup_db: 0.0,
    ..MasterSettings::BAND
};

// ---- The song ----------------------------------------------------------------

/// Sixteenth `s` of bar `bar`.
const fn pos(bar: usize, s: usize) -> Beat {
    sixteenths(bar * GRID + s)
}

/// Sixteenth `s` of bar `bar` moved by `ticks` 512ths of a beat (a
/// sixteenth is 128).
const fn nudged(bar: usize, s: usize, ticks: i64) -> Beat {
    Beat::parts::<512>(128 * (bar * GRID + s) as i64 + ticks)
}

/// The etude's song.
fn song() -> Result<Song, Refused> {
    let kicks = KICKS.hits(BARS)?;
    let snares = SNARES.hits(BARS)?;
    let metal = METAL.hits(BARS)?;
    let mut s = SongBuilder::new(map(MBPM)?);
    let beat = 60_000.0 / MBPM as f32;
    let space = Space {
        // (A dotted eighth, and a long dark hall.)
        echo: 0.75 * beat,
        feedback: 0.5,
        decay: 3.5,
        damp: 0.55,
        ..Space::default()
    };
    let mut desk = Desk::with_master(&mut s, space, MASTER);
    let k = s.add(Kit::new(kit::TR909));
    let bass = s.add(Wobble::new(wobble::GROWL));
    let (p, chorus) = pad::ensembled(&mut s, Pad::with(BUILD_PAD));

    // The kit: the kick low-mono, the snare into the room and thrown into
    // the echo, the claps a whisper into it.
    let mut strips = kit::mixed(&desk, &mut s, k, |group| match group {
        Group::Kick => Track {
            level: -2.0,
            ..Track::LOW
        },
        Group::Snare => Track {
            level: -3.0,
            room: Some(-9.0),
            ..Track::PLAIN
        },
        Group::Hands => Track {
            level: -3.0,
            room: Some(-9.0),
            echo: Some(-60.0),
            ..Track::PLAIN
        },
        Group::Hats => Track {
            level: -8.0,
            pan: 0.15,
            ..Track::PLAIN
        },
        Group::Toms | Group::Cymbals => Track {
            level: -6.0,
            room: Some(-8.0),
            ..Track::PLAIN
        },
    });
    throw(&mut s, &desk, &mut strips.snare)?;

    // The bass straight to its strip (its drive is its own), wide above
    // 120 Hz and mono under it, pumped by the kick, let go in 70 ms: it
    // lets go of the bass before the offbeat's wub opens, a tight pump.
    let pump = |depth: f32| Pump {
        depth,
        release: 0.07,
        ..kit::kick_pump(k)
    };
    let low = Track {
        level: -2.0,
        width: 1.4,
        ..Track::LOW
    };
    desk.pumped(&mut s, bass.pair(), low, pump(0.8));
    wubs(&mut s, bass);

    // The pad, pumped too, swelling into the room and cut at the rest.
    let pads = Track {
        level: -7.0,
        ..Track::PLAIN
    };
    let mut pads = desk.pumped(&mut s, chorus, pads, pump(0.4));
    swell(&mut s, &desk, &mut pads)?;
    cut(&mut s, &mut desk)?;

    write_kit(&mut s, k, &kicks, &snares, &metal);
    write_bass(&mut s, bass);
    for (bar, bars, chord) in PAD {
        for pitch in chord {
            let len = if bar == BUILD {
                // (Cut at the rest.)
                sixteenths(bars * GRID - GRID + REST)
            } else {
                sixteenths(bars * GRID)
            };
            let note = Note::new(pos(bar, 0), len, Swell { pitch: *pitch });
            s.note(p, note.velocity(0.75));
        }
    }
    s.build().map_err(|e| format!("dubstep: {e:?}"))
}

/// The bass's sound, moving: its mouth on a beat oscillator (a sine a
/// quarter cycle back, so shut where it starts) that starts again at every
/// rate a bar says, opening further through the build; and its fold, throat
/// and drive climbing through the build to where the drop holds them.
fn wubs(s: &mut SongBuilder, bass: NodeRef<Wobble>) {
    let mut periods = vec![(Beat::ZERO, HALF)];
    for (k, (_, rates)) in BASS.iter().enumerate() {
        for (from, period) in *rates {
            periods.push((pos(BUILD + k, *from), *period));
        }
    }
    let lfo = Lfo::new(Wave::Sine, periods).phase(0.75).restart();
    let lfo = Source::lfo(lfo, Map::onto(0.0, 1.0));
    let (build, rest, drop) = (pos(BUILD, 0), pos(BUILD + 1, REST), pos(DROP, 0));
    let depth = Curve::<Ratio>::new([(build, 0.0), (rest, 1.0)]);
    s.bind(bass, Wobble::MOUTH, lfo * Source::from(depth));
    s.bind(bass, Wobble::FOLD, Curve::new([(build, 0.0), (drop, 0.15)]));
    s.bind(
        bass,
        Wobble::THROAT,
        Curve::new([(build, -0.2), (drop, 0.25)]),
    );
    s.bind(bass, Wobble::DRIVE, Curve::new([(build, 0.0), (drop, 6.0)]));
}

/// The snare's echo send opened just before the last snare before the drop
/// (so its crack goes in whole) and shut a beat on: a throw that rings
/// through the rest.
fn throw(s: &mut SongBuilder, desk: &Desk, snare: &mut Strip) -> Result<(), Refused> {
    let (at, shut) = (BUILD + 1, REST + 4);
    let open = Curve::new([
        (nudged(at, REST, -4), -60.0),
        (pos(at, REST), 0.0),
        (pos(at, shut), 0.0),
        (nudged(at, shut, 1), -60.0),
    ]);
    desk.ride_send(s, snare, Bus::Echo, open)
        .map_err(|e| e.to_string())
}

/// The pad's room send swelling from far off to full through the build,
/// cut at the rest.
fn swell(s: &mut SongBuilder, desk: &Desk, pads: &mut Strip) -> Result<(), Refused> {
    let rise = Curve::new([
        (pos(BUILD, 0), -30.0),
        (pos(BUILD + 1, REST), 4.0),
        (pos(BUILD + 1, REST + 1), -60.0),
    ]);
    desk.ride_send(s, pads, Bus::Room, rise)
        .map_err(|e| e.to_string())
}

/// The hall cut dead before the drop: its return pulled down over the
/// rest's last two sixteenths and its tail flushed while it is (its decay
/// at its shortest), then open again on the downbeat, the room fresh for
/// the drop.
fn cut(s: &mut SongBuilder, desk: &mut Desk) -> Result<(), Refused> {
    let (fall, gone) = (pos(BUILD + 1, 14), pos(BUILD + 1, 15));
    let (flushed, drop) = (nudged(BUILD + 1, 15, 1), pos(DROP, 0));
    let before = nudged(DROP, 0, -1);
    let shut = Curve::new([(fall, 0.0), (gone, -96.0), (before, -96.0), (drop, 0.0)]);
    desk.ride_return(s, Bus::Room, shut)
        .map_err(|e| e.to_string())?;
    let flush = Curve::new([(gone, 3.5), (flushed, 0.1), (before, 0.1), (drop, 1.6)]);
    desk.ride_decay(s, flush).map_err(|e| e.to_string())
}

/// The kit, lane by lane: the backbeat snare tuned down with a clap on it,
/// the roll rising through the build into its rush of 32nds.
fn write_kit(
    s: &mut SongBuilder,
    k: NodeRef<Kit>,
    kicks: &[Hit<()>],
    snares: &[Hit<Snare>],
    metal: &[Hit<Metal>],
) {
    let short = sixteenths(1);
    let hit = |s: &mut SongBuilder, i: usize, len: Beat, stroke: Stroke, v: f32| {
        s.note(k, Note::new(sixteenths(i), len, stroke).velocity(v));
    };
    for h in kicks {
        hit(s, h.at, short, Stroke::of(Drum::Kick), 1.0);
    }
    // (The roll rises from the build's first sixteenth to the rest.)
    let (from, to) = (BUILD * GRID, (BUILD + 1) * GRID + REST);
    let rising = |i: usize| {
        let along = (i.saturating_sub(from) as f32 / (to - from) as f32).min(1.0);
        (along, ROLL.0 + (ROLL.1 - ROLL.0) * along)
    };
    for h in snares {
        let i = h.at;
        match h.is {
            Snare::Back => {
                hit(s, i, short, Stroke::of(Drum::Snare).tuned(CHEST), 1.0);
                hit(s, i, short, Stroke::of(Drum::Clap), 0.85);
            }
            Snare::Roll => {
                let (up, tune) = rising(i);
                let stroke = Stroke::of(Drum::Snare).tuned(tune);
                hit(s, i, short, stroke, 0.45 + 0.5 * up);
            }
            Snare::Rush => {
                let (_, tune) = rising(i);
                let rush = Stroke::of(Drum::Snare).tuned(tune).roll(RUSH);
                hit(s, i, sixteenths(h.len), rush, 0.9);
            }
        }
    }
    for h in metal {
        let (drum, v) = match h.is {
            Metal::Hat if h.at % 4 == 2 => (Drum::Hat, 0.7),
            Metal::Hat => (Drum::Hat, 0.5),
            Metal::Open => (Drum::OpenHat, 0.6),
            Metal::Crash => (Drum::Crash, 0.95),
        };
        hit(s, h.at, short, Stroke::of(drum), v);
    }
}

/// The bass: held shut through the intro, then each bar's notes, the mouth
/// shut by their own gesture (what is bound to `MOUTH` opens it).
fn write_bass(s: &mut SongBuilder, b: NodeRef<Wobble>) {
    let held = Note::new(pos(0, 0), sixteenths(BUILD * GRID), Tone::at(F1));
    s.note(b, held.velocity(0.8));
    for (k, (notes, _)) in BASS.iter().enumerate() {
        for g in *notes {
            let len = sixteenths(g.len);
            let hit = Tone::at(g.pitch);
            let mut note = Note::new(pos(BUILD + k, g.from), len, hit).velocity(0.95);
            if g.dive != 0.0 {
                let fall = Curve::new([(Beat::ZERO, 0.0), (len, g.dive)]);
                note = note.curve(Wobble::PITCH, fall);
            }
            if g.db != 0.0 {
                note = note.curve(Wobble::GAIN, Curve::constant(g.db));
            }
            s.note(b, note);
        }
    }
}
