//! The witch band: the players of breakcore's witch house world together,
//! a check that they play and sit. Eight bars at 168 bpm in Eb minor,
//! felt at half time: the cloud pads on Ebm, Cb, Gb and Bbm (two bars
//! each), a music box twice over 14 cents apart (the detuned lead) through
//! a chorus, a sub on the roots, and a slow, heavy 808: the kick on the one
//! and late in the bar, the clap on the three, the hats in eighths rolled
//! at the bar's end. Through a strip each and the melodic master (the
//! dark one's make-up drives a held sub into its limiter: 5 dB of crest).

use crate::etudes::{Etude, GRID, Refused, map, sixteenths};
use dsp::MasterSettings;
use ::synth::fx::desk::{Desk, Space, Track};
use ::synth::instruments::node::kit::{self, Drum, Kit, Stroke};
use ::synth::instruments::node::{Bars, Pad, Struck, Swell, Tone, WaveSynth, pad, struck, synth};
use ::synth::instruments::storm::Group;
use ::synth::song::{Beat, Curve, Note, Song, SongBuilder};

pub const ETUDE: Etude = Etude {
    name: "witch-band",
    says: "the witch house world's players: cloud pads, detuned music box, sub, slow 808",
    length: BARS,
    from: 0,
    bars: BARS,
    make: song,
    measure: None,
};

const BARS: usize = 8;

/// Each two bars' chord (the pad's three tones) and root (the sub's).
const CHORDS: [([f32; 3], f32); 4] = [
    ([51.0, 54.0, 58.0], 27.0),
    ([51.0, 54.0, 59.0], 35.0),
    ([49.0, 54.0, 58.0], 30.0),
    ([49.0, 53.0, 58.0], 34.0),
];

/// The lead over two bars: (sixteenth, length in sixteenths, pitch).
const LEAD: [(usize, usize, f32); 6] = [
    (0, 6, 75.0),
    (6, 2, 73.0),
    (8, 8, 70.0),
    (16, 4, 78.0),
    (20, 4, 75.0),
    (24, 8, 73.0),
];

/// How far the second music box is from the first (semitones).
const DETUNE: f32 = 0.14;

/// Sixteenth `s` of bar `bar`.
const fn pos(bar: usize, s: usize) -> Beat {
    sixteenths(bar * GRID + s)
}

fn song() -> Result<Song, Refused> {
    let mut s = SongBuilder::new(map(168_000)?);
    let space = Space {
        size: 0.8,
        decay: 2.6,
        ..Space::default()
    };
    let desk = Desk::with_master(&mut s, space, MasterSettings::MELODIC);
    let (pads, cloud) = pad::ensembled(&mut s, Pad::of(pad::DARK_PADS));
    let boxes = [
        s.add(Bars::new(struck::MUSIC_BOX)),
        s.add(Bars::new(struck::MUSIC_BOX)),
    ];
    let sub = s.add(WaveSynth::new(synth::SUB));
    let k = s.add(Kit::new(kit::TR808));
    let place = |level: f32, pan: f32, room: f32| Track {
        level,
        pan,
        room: Some(room),
        ..Track::PLAIN
    };
    desk.track(&mut s, cloud, place(-5.0, 0.0, -8.0));
    for (b, pan) in boxes.iter().zip([-0.3, 0.3]) {
        let chorus = s.add(::synth::fx::Chorus::new());
        s.bind(chorus, ::synth::fx::Chorus::RATE, Curve::constant(0.35));
        s.bind(chorus, ::synth::fx::Chorus::DEPTH, Curve::constant(0.5));
        s.bind(chorus, ::synth::fx::Chorus::MIX, Curve::constant(0.4));
        let wet = s.chain(b.pair(), chorus);
        desk.track(&mut s, wet, place(-9.0, pan, -4.0));
    }
    let low = Track {
        level: -12.0,
        ..Track::LOW
    };
    desk.track(&mut s, sub.pair(), low);
    let _strips = kit::mixed(&desk, &mut s, k, |group| match group {
        Group::Kick => Track {
            level: -2.0,
            ..Track::LOW
        },
        Group::Snare | Group::Hands => place(-4.0, 0.0, -6.0),
        Group::Hats => place(-12.0, 0.1, -14.0),
        Group::Toms | Group::Cymbals => place(-10.0, 0.0, -8.0),
    });
    let two = sixteenths(2 * GRID);
    for b in (0..BARS).step_by(2) {
        let Some((chord, root)) = CHORDS.get((b / 2) % 4).copied() else {
            continue;
        };
        for p in chord {
            s.note(
                pads,
                Note::new(pos(b, 0), two, Swell { pitch: p }).velocity(0.7),
            );
        }
        let held = Tone {
            pitch: root,
            legato: false,
        };
        s.note(
            sub,
            Note::new(pos(b, 0), sixteenths(2 * GRID - 2), held).velocity(0.8),
        );
        for (at, len, pitch) in LEAD {
            for (n, by) in boxes.iter().zip([0.0, DETUNE]) {
                let ring = Struck {
                    pitch: pitch + by,
                    stroke: dsp::Stroke::Note,
                };
                let note = Note::new(pos(b, at), sixteenths(len), ring);
                s.note(*n, note.velocity(0.6));
            }
        }
    }
    let hit = |s: &mut SongBuilder, at: Beat, stroke: Stroke, vel: f32| {
        s.note(k, Note::new(at, sixteenths(2), stroke).velocity(vel));
    };
    for b in 0..BARS {
        hit(&mut s, pos(b, 0), Stroke::of(Drum::Kick), 1.0);
        hit(&mut s, pos(b, 11), Stroke::of(Drum::Kick), 0.8);
        hit(&mut s, pos(b, 8), Stroke::of(Drum::Clap), 0.9);
        for e in (0..12).step_by(2) {
            hit(&mut s, pos(b, e), Stroke::of(Drum::Hat), 0.5);
        }
        let roll = Note::new(pos(b, 12), sixteenths(4), Stroke::of(Drum::Hat).roll(18.0));
        s.note(k, roll.velocity(0.45));
    }
    s.build().map_err(|e| format!("witch-band: {e:?}"))
}
