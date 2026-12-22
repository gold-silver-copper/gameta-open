//! The war band: the players of breakcore's war metal world together.
//! 210 bpm, eight bars: a blast on the stage kit (kick and snare
//! alternating sixteenths, a crash on every beat), two rhythm guitars half
//! apart (hard apart, the mix is far wider than breakcore's) tremolo-picking power chords on chromatic roots (E, F, B flat:
//! the flat second and the tritone leaning on the tonic), the bass on the
//! roots, choir pads over it. Through the melodic master (a blast is a
//! stroke every sixteenth: the dark one's make-up crushes it to 5 dB of
//! crest).

use crate::etudes::{Etude, GRID, Refused, map, sixteenths};
use dsp::{MasterSettings, Touch};
use synth::fx::Utility;
use synth::fx::desk::{Desk, Space, Track};
use synth::instruments::node::guitar::{self, Guitar, Pick};
use synth::instruments::node::kit::{self, Drum, Kit, Stroke};
use synth::instruments::node::{Choirs, Sung, sung};
use synth::instruments::storm::Group;
use synth::song::{Beat, Curve, Note, Song, SongBuilder};

pub const ETUDE: Etude = Etude {
    name: "war-band",
    says: "war metal: a blast, twin tremolo-picked power chords on chromatic roots, bass, choir pads",
    length: BARS,
    from: 0,
    bars: BARS,
    make: song,
    measure: None,
};

const BARS: usize = 8;
/// Each bar's root (E2 and its leaning neighbours).
const ROOTS: [f32; 8] = [40.0, 40.0, 41.0, 40.0, 40.0, 41.0, 46.0, 40.0];

const fn pos(bar: usize, s: usize) -> Beat {
    sixteenths(bar * GRID + s)
}

fn song() -> Result<Song, Refused> {
    let mut s = SongBuilder::new(map(210_000)?);
    let space = Space {
        decay: 2.4,
        size: 1.6,
        ..Space::default()
    };
    let desk = Desk::with_master(&mut s, space, MasterSettings::MELODIC);
    let k = s.add(Kit::new(kit::STAGE));
    let takes = [(5, -0.5), (17, 0.5)].map(|(seed, side)| {
        let g = Guitar::with(guitar::GUITAR.patch).seed(seed);
        (guitar::rigged(&mut s, g), side)
    });
    let bass = guitar::rigged(&mut s, Guitar::with(guitar::BASSGTR.patch));
    let choir = s.add(Choirs::new(sung::CHOIR_PADS));
    kit::mixed(&desk, &mut s, k, |group| match group {
        Group::Kick => Track {
            level: -4.0,
            ..Track::LOW
        },
        Group::Snare => Track {
            level: -3.0,
            room: Some(-12.0),
            ..Track::PLAIN
        },
        _ => Track {
            level: -10.0,
            room: Some(-12.0),
            ..Track::PLAIN
        },
    });
    for ((_, sound), side) in takes {
        let place = s.add(Utility::new());
        s.bind(place, Utility::BALANCE, Curve::constant(side));
        let placed = s.chain(sound, place);
        let t = Track {
            level: -8.0,
            low_mono: true,
            room: Some(-14.0),
            ..Track::PLAIN
        };
        desk.track(&mut s, placed, t);
    }
    let low = Track {
        level: -8.0,
        ..Track::LOW
    };
    desk.track(&mut s, bass.1, low);
    let far = Track {
        level: -10.0,
        room: Some(-4.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, choir.pair(), far);
    let bar = sixteenths(GRID);
    for (b, root) in ROOTS.iter().enumerate() {
        for st in 0..GRID {
            for ((g, _), _) in takes {
                for p in [root, &(root + 7.0), &(root + 12.0)] {
                    let stroke = Pick::at(*p).touch(Touch::Tremolo);
                    s.note(
                        g,
                        Note::new(pos(b, st), sixteenths(1), stroke).velocity(0.85),
                    );
                }
            }
            let bow = Pick::at(root - 12.0).touch(Touch::Tremolo);
            s.note(
                bass.0,
                Note::new(pos(b, st), sixteenths(1), bow).velocity(0.8),
            );
            let drum = if st % 2 == 0 { Drum::Kick } else { Drum::Snare };
            s.note(
                k,
                Note::new(pos(b, st), sixteenths(1), Stroke::of(drum)).velocity(0.85),
            );
            if st % 4 == 0 {
                s.note(
                    k,
                    Note::new(pos(b, st), sixteenths(1), Stroke::of(Drum::Crash)).velocity(0.7),
                );
            }
        }
        for p in [root + 19.0, root + 24.0, root + 31.0] {
            s.note(choir, Note::new(pos(b, 0), bar, Sung::at(p)).velocity(0.6));
        }
    }
    s.build().map_err(|e| format!("war-band: {e:?}"))
}
