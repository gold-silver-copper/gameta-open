//! The gaze band: blackgaze, breakcore's fifth contrast world. 170 bpm,
//! E major, eight bars of E, C#m, A and B a bar each, twice: a wall of four
//! distorted guitars tremolo-picking four-note chords in the upper register
//! (two hard apart, two at half), a bass under them on the roots and a sub
//! under that, a blast (kick and snare alternating sixteenths, a ride on the
//! eighths, a crash on each bar) and a slow line on top, in a long room fed
//! little. Mixed against his blackgaze export (seed 963585, its loudest 16
//! s): within 2 dB of it in every band, the blast's transients as deep, the
//! wall wide only over 1.2 kHz (the recipe: s5/gaze-recipe.md).

use crate::etudes::{Etude, GRID, Refused, map, sixteenths};
use dsp::{MasterSettings, Touch};
use ::synth::fx::desk::{Desk, Space, Track};
use ::synth::instruments::node::guitar::{self, Guitar, Pick};
use ::synth::instruments::node::kit::{self, Drum, Kit, Stroke};
use ::synth::instruments::storm::Group;
use ::synth::song::{Beat, Curve, NodeRef, Note, Song, SongBuilder};

pub const ETUDE: Etude = Etude {
    name: "gaze-band",
    says: "blackgaze: a wall of tremolo-picked chords high up, a blast, a slow line on top, a long room",
    length: BARS,
    from: 0,
    bars: BARS,
    make: song,
    measure: None,
};

const BARS: usize = 8;
const MBPM: u32 = 170_000;

/// The chords, high: E(add9), C#m(add9), Amaj7, B(add4).
const CHORDS: [[f32; 4]; 4] = [
    [64.0, 68.0, 71.0, 76.0],
    [61.0, 64.0, 68.0, 75.0],
    [64.0, 69.0, 73.0, 76.0],
    [63.0, 66.0, 71.0, 76.0],
];
const ROOTS: [f32; 4] = [40.0, 37.0, 45.0, 47.0];
/// The line on top, two half notes a bar.
const LINE: [f32; 8] = [80.0, 78.0, 76.0, 75.0, 76.0, 73.0, 75.0, 71.0];

const fn pos(bar: usize, s: usize) -> Beat {
    sixteenths(bar * GRID + s)
}

fn song() -> Result<Song, Refused> {
    let mut s = SongBuilder::new(map(MBPM)?);
    let desk = Desk::with_master(&mut s, Space::LONG, MasterSettings::MELODIC);
    s.bind(desk.room(), ::synth::fx::Room::LOW_CUT, Curve::constant(400.0));
    let k = s.add(Kit::new(kit::STAGE));
    let takes = [(5, -1.0), (17, 1.0), (29, -0.5), (41, 0.5)].map(|(seed, pan)| {
        let g = Guitar::with(guitar::GUITAR.patch).seed(seed);
        (guitar::rigged(&mut s, g), pan)
    });
    let bass = guitar::rigged(&mut s, Guitar::with(guitar::BASSGTR.patch));
    let lead = guitar::rigged(&mut s, Guitar::with(guitar::LEAD_GUITAR.patch).seed(2));

    kit::mixed(&desk, &mut s, k, |group| match group {
        Group::Kick => Track {
            level: -2.0,
            ..Track::LOW
        },
        Group::Snare => Track {
            level: -3.0,
            room: Some(-28.0),
            ..Track::PLAIN
        },
        _ => Track {
            level: -12.0,
            room: Some(-28.0),
            ..Track::PLAIN
        },
    });
    // (Each take 17 dB under the kick, the four of them a wall 11 dB under
    // it, sent little into the room: louder or wetter, the wall is a bright
    // wash over 1.2 kHz and the blast does not punch through.)
    for ((_, sound), pan) in takes {
        let t = Track {
            level: -19.0,
            pan,
            room: Some(-24.0),
            ..Track::LOW
        };
        desk.track(&mut s, sound, t);
    }
    desk.track(
        &mut s,
        bass.1,
        Track {
            level: -11.0,
            ..Track::LOW
        },
    );
    // (A sub an octave under the bass, as his blackgaze carries 20 to
    // 120 Hz.)
    let sub = s.add(::synth::instruments::node::WaveSynth::new(
        ::synth::instruments::node::synth::SUB,
    ));
    desk.track(
        &mut s,
        sub.pair(),
        Track {
            level: -2.0,
            ..Track::LOW
        },
    );
    for (b, root) in ROOTS.iter().cycle().take(BARS).enumerate() {
        let t = ::synth::instruments::node::Tone {
            pitch: root - 12.0,
            legato: false,
        };
        s.note(sub, Note::new(pos(b, 0), sixteenths(GRID), t).velocity(0.8));
    }
    desk.track(
        &mut s,
        lead.1,
        Track {
            level: -12.0,
            room: Some(-18.0),
            echo: Some(-14.0),
            ..Track::PLAIN
        },
    );

    for bar in 0..BARS {
        let Some(chord) = CHORDS.get(bar % 4) else {
            continue;
        };
        for st in 0..GRID {
            for ((g, _), _) in takes {
                for p in chord {
                    let stroke = Pick::at(*p).touch(Touch::Tremolo);
                    s.note(
                        g,
                        Note::new(pos(bar, st), sixteenths(1), stroke).velocity(0.8),
                    );
                }
            }
            if let Some(r) = ROOTS.get(bar % 4) {
                let stroke = Pick::at(*r).touch(Touch::Tremolo);
                s.note(
                    bass.0,
                    Note::new(pos(bar, st), sixteenths(1), stroke).velocity(0.8),
                );
            }
            let drum = if st % 2 == 0 { Drum::Kick } else { Drum::Snare };
            hit(
                &mut s,
                k,
                pos(bar, st),
                drum,
                if st % 2 == 0 { 0.9 } else { 0.8 },
            );
            if st % 2 == 0 {
                hit(&mut s, k, pos(bar, st), Drum::Ride, 0.6);
            }
        }
        hit(&mut s, k, pos(bar, 0), Drum::Crash, 0.8);
        for half in 0..2 {
            if let Some(p) = LINE.get(2 * bar + half) {
                let n = Note::new(pos(bar, 8 * half), sixteenths(8), Pick::at(*p));
                s.note(lead.0, n.velocity(0.8));
            }
        }
    }
    s.build().map_err(|e| format!("gaze-band: {e:?}"))
}

fn hit(s: &mut SongBuilder, k: NodeRef<Kit>, at: Beat, drum: Drum, vel: f32) {
    s.note(
        k,
        Note::new(at, sixteenths(1), Stroke::of(drum)).velocity(vel),
    );
}
