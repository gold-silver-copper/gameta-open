//! The breakcore etude: a break performed once at its own tempo, captured,
//! and cut up at a faster one.
//!
//! The take, a song of its own: two bars at 120 bpm, F minor: a drummer plays
//! a break (kick and snare syncopated, ghost notes, hats a little swung, an
//! open hat, a crash) through a room, a hard compressor, a little drive and
//! a cassette's colour, and a grand plays two chords. Both are captured off
//! the audio thread ([`synth::tape::capture`]): the material is part of the song
//! value, so a seek anywhere finds it.
//!
//! The song: the take played straight for its two bars at 120, then eight
//! bars at 170: the break sped up as a record is (its pitch up the fit, 170
//! over 120: six semitones), cut a sixteenth at a time: slices swapped and
//! borrowed, a snare stuttered falling, a snare reversed into the bar line,
//! a kick struck six times falling, slices pitched down, a snare drilled
//! faster and faster, a tape stop over two beats into a beat of silence
//! filled by the take's piano smeared in a grain cloud, a slam back, threes,
//! a last drill. The grand plays on live; a growl bass plays on every kick
//! the cut sounds (it reads what each play sounds: it answers the cut, not
//! the tape); the bass dives with the tape stop, and bass and grand stop with
//! it and come back with the slam. A last bar: the crash, a chord, the bass.

use crate::etudes::{Etude, GRID, Lane, Mark, RATE, Refused, sixteenths};
use dsp::MasterSettings;
use dsp::piano::Touch;
use dsp::wobble::Mouth;
use synth::fx::desk::{Desk, Space, Track};
use synth::fx::{Compressor, Room, Send, StereoDrive, Utility};
use synth::instruments::node::kit::{self, Drum, Kit, Stroke};
use synth::instruments::node::piano::{Grand, Keyed};
use synth::instruments::node::wobble::{self, Wobble};
use synth::instruments::node::Tone;
use synth::instruments::storm::Group;
use synth::song::{Beat, Curve, NodeRef, Note, Pair, Song, SongBuilder, SongFrame, Tempo, TempoMap};
use synth::tape::{Brake, Capture, Captured, Cloud, Gate, Heard, Material, Phrase, Slice, Strokes};
use synth::tape::{Reach, Tap, TapeBeat, TapeError};

/// The take's tempo, and the song's cut.
const SLOW: u32 = 120_000;
const FAST: u32 = 170_000;
/// Bars of take, of cut, and the last.
pub(crate) const TAKE: usize = 2;
pub(crate) const CUT: usize = 8;
pub(crate) const BARS: usize = TAKE + CUT + 1;

pub const ETUDE: Etude = Etude {
    name: "breakcore",
    says: "a break played at 120 and captured, then cut up at 170: swaps, a reversed \
           snare, a falling stutter, a drill, a tape stop into a grain-cloud smear of \
           the captured piano, the bass on the kicks the cut sounds",
    length: BARS,
    from: TAKE,
    bars: CUT,
    make: song,
    measure: None,
};

/// What is struck on a slice, weakest first: a slice is named by the
/// strongest thing struck on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Struck {
    Hat,
    Ghost,
    Open,
    Crash,
    Snare,
    Kick,
}

// ---- The break, as the drummer plays it (two bars at 120) --------------------

const KICKS: Lane<Struck> = Lane {
    name: "kicks",
    marks: &[Mark::short('k', Struck::Kick)],
    bars: &["k-k-------kk----", "k-k-------k--k--"],
};
const SNARES: Lane<Struck> = Lane {
    name: "snares",
    marks: &[
        Mark::short('s', Struck::Snare),
        Mark::short('g', Struck::Ghost),
    ],
    bars: &["----s--g-g--s--g", "-g--s--g-g-ss--g"],
};
const METAL: Lane<Struck> = Lane {
    name: "metal",
    marks: &[
        Mark::short('h', Struck::Hat),
        Mark::short('o', Struck::Open),
        Mark::short('C', Struck::Crash),
    ],
    bars: &["C-h-h-h-h-h-h-o-", "h-h-h-h-h-hhh-o-"],
};

/// How late the drummer plays an odd sixteenth: a 48th of a beat (10 ms).
const SWING: i64 = 4;

/// Sixteenth `n` of the break, swung, in beats of the break (192 a beat).
fn played(n: usize) -> TapeBeat {
    let late = if n % 2 == 1 { SWING } else { 0 };
    TapeBeat::new(Beat::parts::<192>(48 * n as i64 + late))
}

/// The drum and velocity a stroke is played with.
fn stroke(s: Struck, n: usize) -> (Drum, f32) {
    let beat = n.is_multiple_of(4);
    match s {
        Struck::Kick => (Drum::Kick, 1.0),
        Struck::Snare => (Drum::Snare, 0.95),
        Struck::Ghost => (Drum::Ghost, 0.42),
        Struck::Hat => (Drum::Hat, if beat { 0.62 } else { 0.42 }),
        Struck::Open => (Drum::OpenHat, 0.55),
        Struck::Crash => (Drum::Crash, 0.8),
    }
}

// ---- The harmony --------------------------------------------------------------

/// A bar's chord on the grand (MIDI), and the bass's root under it.
type Chord = (&'static [f32], f32);
const FM9: Chord = (&[53.0, 56.0, 60.0, 63.0, 67.0], 29.0);
const DB: Chord = (&[49.0, 53.0, 56.0, 60.0, 65.0], 25.0);

/// The chords of the cut, a bar each, then the last bar's.
const CHORDS: [Chord; CUT + 1] = [FM9, DB, FM9, DB, FM9, DB, FM9, DB, FM9];

// ---- The take -----------------------------------------------------------------

/// Song beat of sixteenth `s` of bar `bar`.
pub(crate) const fn pos(bar: usize, s: usize) -> Beat {
    sixteenths(bar * GRID + s)
}

pub(crate) fn refused(e: impl std::fmt::Debug) -> Refused {
    format!("breakcore: {e:?}")
}

fn tempo(mbpm: u32) -> Result<Tempo, Refused> {
    Tempo::hold(mbpm).map_err(refused)
}

/// The take's strokes: where each is in the break, what it is, its sixteenth.
pub(crate) fn strokes() -> Result<Vec<(TapeBeat, Struck, usize)>, Refused> {
    let mut out = Vec::new();
    for lane in [KICKS, SNARES, METAL] {
        for h in lane.hits(TAKE)? {
            out.push((played(h.at), h.is, h.at));
        }
    }
    Ok(out)
}

/// The take, captured: the drummer as it went to tape, and the grand.
pub(crate) fn take() -> Result<(Captured, Captured), Refused> {
    let map = TempoMap::anchored(
        RATE,
        (Beat::ZERO, SongFrame(0)),
        &[(Beat::ZERO, tempo(SLOW)?)],
    )
    .map_err(refused)?;
    let mut s = SongBuilder::new(map);
    let k = s.add(Kit::new(kit::STAGE));
    let grand = s.add(Grand::new());
    for (at, is, n) in strokes()? {
        let (drum, v) = stroke(is, n);
        s.note(
            k,
            Note::new(at.beat(), sixteenths(1), Stroke::of(drum)).velocity(v),
        );
    }
    for (bar, (chord, _)) in [FM9, DB].iter().enumerate() {
        for p in *chord {
            let key = Keyed {
                pitch: *p,
                touch: Touch::Pedalled,
            };
            s.note(
                grand,
                Note::new(pos(bar, 0), sixteenths(GRID), key).velocity(0.5),
            );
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
    let drums = synth::tape::capture(&song, at(Tap::Node(drums))).map_err(refused)?;
    let keys = synth::tape::capture(&song, at(Tap::Node(grand.pair()))).map_err(refused)?;
    Ok((drums, keys))
}

/// The take's way to tape: a send into a short room beside it, both
/// squashed hard by a compressor, driven a little, and coloured a side at a
/// time by a cassette.
fn recording_chain(s: &mut SongBuilder, take: Pair) -> Pair {
    let send = s.add(Send::new());
    s.bind(send, Send::GAIN, Curve::constant(-6.0));
    let room = s.add(Room::new());
    s.bind(room, Room::DECAY, Curve::constant(0.8));
    s.bind(room, Room::SIZE, Curve::constant(0.45));
    s.bind(room, Room::DAMP, Curve::constant(0.4));
    s.bind(room, Room::LOW_CUT, Curve::constant(250.0));
    let comp = s.add(Compressor::new());
    s.bind(comp, Compressor::THRESHOLD, Curve::constant(-28.0));
    s.bind(comp, Compressor::RATIO, Curve::constant(7.0));
    s.bind(comp, Compressor::ATTACK, Curve::constant(0.003));
    s.bind(comp, Compressor::RELEASE, Curve::constant(0.08));
    s.bind(comp, Compressor::MAKEUP, Curve::constant(10.0));
    s.wire(take, comp.pair());
    let wet = s.chain(take, send);
    let wet = s.chain(wet, room);
    s.wire(wet, comp.pair());
    let drive = s.add(StereoDrive::new());
    s.bind(drive, StereoDrive::DRIVE, Curve::constant(0.3));
    s.wire(comp.pair(), drive.pair());
    let out = s.add(Utility::new());
    for c in 0..2u16 {
        let worn = s.add(synth::fx::Tape::new());
        s.bind(worn, synth::fx::Tape::AMOUNT, Curve::constant(0.2));
        s.audio(drive, c, worn, 0);
        s.audio(worn, 0, out, c);
    }
    out.pair()
}

// ---- The song -----------------------------------------------------------------

pub(crate) fn map() -> Result<TempoMap, Refused> {
    TempoMap::anchored(
        RATE,
        (Beat::ZERO, SongFrame(0)),
        &[(Beat::ZERO, tempo(SLOW)?), (pos(TAKE, 0), tempo(FAST)?)],
    )
    .map_err(refused)
}

/// Breakcore over a melodic world.
const MASTER: MasterSettings = MasterSettings::MELODIC;

fn song() -> Result<Song, Refused> {
    let (drums_taken, keys_taken) = take()?;
    let mut s = SongBuilder::new(map()?);
    let space = Space {
        decay: 2.6,
        damp: 0.5,
        ..Space::default()
    };
    let desk = Desk::with_master(&mut s, space, MASTER);
    let grand = s.add(Grand::new());
    let bass = s.add(Wobble::new(wobble::GROWL));
    let named = strokes()?.into_iter().map(|(b, l, _)| (b, l));
    let mut drums = Material::captured(&mut s, &drums_taken, named).map_err(refused)?;
    let chords = (0..TAKE).map(|b| (TapeBeat::new(pos(b, 0)), ()));
    let mut keys = Material::captured(&mut s, &keys_taken, chords).map_err(refused)?;

    // The take played straight, then the cut, a phrase of two bars at a
    // time, and the last bar.
    let grid = drums.grid(TapeBeat::sixteenths(1)).map_err(refused)?;
    let step = sixteenths(1);
    let straight = drums.straight(&grid, Reach::Onward).map_err(refused)?;
    drums
        .write(&mut s, Beat::ZERO, step, &straight)
        .map_err(refused)?;
    for (p, phrase) in phrases(&drums, &grid).map_err(refused)?.iter().enumerate() {
        let at = pos(TAKE + 2 * p, 0);
        drums.write(&mut s, at, step, phrase).map_err(refused)?;
    }
    let last = (drums.straight(grid.get(..GRID).unwrap_or(&[]), Reach::Onward))
        .and_then(|p| p.hold(0, 2)?.hold(2, 14)?.rest(2))
        .map_err(refused)?;
    drums
        .write(&mut s, pos(TAKE + CUT, 0), step, &last)
        .map_err(refused)?;
    let heard = drums.heard();

    // The take's piano, then the smear: its first chord crossed at a
    // quarter of the tape's speed in a cloud, through the tape stop's
    // silence (one play of one slice: nothing else of the piano plays).
    let beats = keys.grid(TapeBeat::new(Beat::whole(1))).map_err(refused)?;
    let intro = keys.straight(&beats, Reach::Onward).map_err(refused)?;
    keys.write(&mut s, Beat::ZERO, Beat::whole(1), &intro)
        .map_err(refused)?;
    let first = keys
        .slice(TapeBeat::ZERO, TapeBeat::new(Beat::whole(5)))
        .map_err(refused)?;
    let quarter = synth::tape::Bends::new(&[(0.0, 0.25)]).map_err(refused)?;
    let smear = (keys.straight(&[first], Reach::Span))
        .and_then(|p| p.grains(0, Cloud::SMEAR)?.bend(0, quarter))
        .map_err(refused)?;
    keys.write(&mut s, pos(TAKE + 4, 8), Beat::whole(5), &smear)
        .map_err(refused)?;

    // The decks into the mix.
    let cut = Track {
        level: 1.0,
        room: Some(-20.0),
        ..Track::LOW
    };
    desk.track(&mut s, drums.deck().pair(), cut);
    let cloud = Track {
        level: -2.0,
        room: Some(-6.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, keys.deck().pair(), cloud);
    let piano = Track {
        level: -10.0,
        room: Some(-8.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, grand.pair(), piano);
    let low = Track {
        level: -8.0,
        ..Track::LOW
    };
    desk.track(&mut s, bass.pair(), low);

    write_grand(&mut s, grand);
    write_bass(&mut s, bass, &heard);
    s.build().map_err(refused)
}

/// The four phrases of the cut, two bars each, over the break's 32 slices,
/// each play found by the step it starts on.
pub(crate) fn phrases(
    drums: &Material<Struck>,
    grid: &[Slice<Struck>],
) -> Result<[Phrase<Struck>; 4], TapeError> {
    let ground = drums.straight(grid, Reach::Onward)?;
    // Its first half as played; then the kick struck twice, the snare
    // stuttered falling; in the answer a snare borrowed onto a weak
    // sixteenth, two beats swapped, the snare reversed into the bar line.
    let first = (ground.clone())
        .take(10, 0)?
        .take(11, 0)?
        .take(14, 12)?
        .hold(14, 2)?
        .strike(14, Strokes::even(4)?, -1.0)?
        .take(19, 12)?
        .swap(24, 28)?
        .take(30, 12)?
        .hold(30, 2)?
        .reverse(30)?;
    // A kick struck six times over a beat, falling a semitone a stroke; a
    // slice pitched down a fifth, another a fourth; two beats swapped; a
    // snare drilled faster and faster for two beats, rising.
    let second = (ground.clone())
        .take(8, 0)?
        .hold(8, 4)?
        .strike(8, Strokes::even(6)?, -1.0)?
        .take(13, 4)?
        .pitch(13, -7.0)?
        .take(18, 4)?
        .pitch(18, -5.0)?
        .swap(20, 22)?
        .take(24, 12)?
        .hold(24, 8)?
        .strike(24, Strokes::drill(16, 0.86)?, 0.35)?;
    // Cells gated on the hats; two beats braked to a stop; a beat of
    // silence; a kick slammed back in a drill; a snare reversed, and a
    // roll of eight rising.
    let third = (ground.clone())
        .hold(4, 4)?
        .gate(4, Gate::cells(8, 0b1011_0110)?)?
        .hold(8, 8)?
        .brake(8, Brake::new(1.6)?)?
        .hold(16, 4)?
        .rest(16)?
        .take(20, 0)?
        .hold(20, 4)?
        .strike(20, Strokes::drill(10, 0.8)?, 0.0)?
        .take(26, 4)?
        .hold(26, 2)?
        .reverse(26)?
        .take(28, 12)?
        .hold(28, 4)?
        .strike(28, Strokes::even(8)?, 0.5)?;
    // Threes: the kick every three sixteenths across the beat; a snare
    // pitched up a fifth and a kick down one; a kick and crash reversed;
    // the last two beats a snare drilled into the end.
    let mut fourth = ground;
    for step in [3, 6, 9, 12, 14] {
        fourth = fourth.take(step, 0)?;
    }
    let fourth = fourth
        .take(17, 12)?
        .pitch(17, 7.0)?
        .take(19, 0)?
        .pitch(19, -7.0)?
        .take(22, 0)?
        .reverse(22)?
        .take(24, 12)?
        .hold(24, 8)?
        .strike(24, Strokes::drill(24, 0.9)?, 0.5)?;
    Ok([first, second, third, fourth])
}

/// The grand: a chord a bar through the cut and the last bar (the sustain
/// pedal down); it stops where the tape stops, and comes back with the
/// slam a beat later.
fn write_grand(s: &mut SongBuilder, g: NodeRef<Grand>) {
    for (b, (chord, _)) in CHORDS.iter().enumerate() {
        let bar = TAKE + b;
        let (from, len) = match bar {
            b if b == TAKE + 4 => (0, 8),
            b if b == TAKE + 5 => (4, GRID - 4),
            _ => (0, GRID),
        };
        for p in *chord {
            let key = Keyed {
                pitch: *p,
                touch: Touch::Pedalled,
            };
            let v = if b == CUT { 0.6 } else { 0.42 };
            s.note(
                g,
                Note::new(pos(bar, from), sixteenths(len), key).velocity(v),
            );
        }
    }
}

/// The bass: a note on every kick the cut sounds (each play's own account
/// of the kicks its head passes, loud enough to be heard), held to the next
/// or for a beat at most, on its bar's root; through the tape stop it dives
/// an octave with the tape and stops with it.
fn write_bass(s: &mut SongBuilder, b: NodeRef<Wobble>, heard: &[Heard<Struck>]) {
    let first = pos(TAKE, 0);
    let mut kicks: Vec<Beat> = (heard.iter())
        .flat_map(|h| h.sounds.iter())
        .filter(|k| k.label == Struck::Kick && k.level > 0.3 && k.at >= first)
        .map(|k| k.at)
        .collect();
    kicks.sort();
    kicks.dedup();
    let stop = pos(TAKE + 4, 8);
    let back = pos(TAKE + 5, 4);
    for (i, at) in kicks.iter().enumerate() {
        if *at >= stop && *at < back {
            continue;
        }
        let Ok(since) = at.checked_sub(first) else {
            continue;
        };
        let bar = (since.to_f64() / 4.0).floor() as usize;
        let Some((_, root)) = CHORDS.get(bar) else {
            continue;
        };
        let next = kicks.get(i + 1).copied().unwrap_or(pos(BARS, 0));
        let most = at.checked_add(Beat::whole(1)).unwrap_or(*at);
        let mut end = next.min(most);
        if *at < stop {
            end = end.min(stop);
        }
        let Ok(len) = end.checked_sub(*at) else {
            continue;
        };
        if len <= Beat::ZERO {
            continue;
        }
        let mouth = if len >= Beat::whole(1) {
            Mouth::Wub
        } else {
            Mouth::Open
        };
        let v = if bar == CUT { 1.0 } else { 0.85 };
        s.note(
            b,
            Note::new(*at, len, Tone::at(*root)).velocity(v).mouth(wobble::gesture(mouth, len, v)),
        );
    }
    // The tape stop: the root held under it, diving an octave and fading.
    let (_, root) = CHORDS.get(4).copied().unwrap_or(FM9);
    let brake = Beat::whole(2);
    let dive = Note::new(stop, brake, Tone::at(root))
        .mouth(wobble::gesture(Mouth::Closing, brake, 0.9))
        .curve(
            Wobble::PITCH,
            Curve::new([(Beat::ZERO, 0.0), (brake, -12.0)]),
        )
        .curve(
            Wobble::GAIN,
            Curve::new([(Beat::ZERO, 0.0), (brake, -40.0)]),
        );
    s.note(b, dive.velocity(0.9));
}
