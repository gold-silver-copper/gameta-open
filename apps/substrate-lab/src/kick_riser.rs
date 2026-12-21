//! The gabber kick and the riser, alone: a check that they play. Five bars
//! at 170 bpm in F minor: the kick on a bass line (it plays the bar's note
//! on the beats and a pickup), a barrage of sixteenths then 32nds stepping
//! up a semitone a hit, a noise riser over the last three bars into one
//! hard hit. Through a strip each and the master.

use crate::etudes::{Etude, GRID, Refused, map, sixteenths};
use synth::fx::desk::{Desk, Space, Track};
use synth::instruments::node::{Boom, Gabber, Riser, Sweep, gabber, riser};
use synth::song::{Beat, Note, Song, SongBuilder};

pub const ETUDE: Etude = Etude {
    name: "kick-riser",
    says: "the gabber kick on a bass line, a barrage stepping up, a riser into a hit",
    length: BARS,
    from: 0,
    bars: BARS,
    make: song,
    measure: None,
};

const BARS: usize = 5;

/// Sixteenth `s` of bar `bar`.
const fn pos(bar: usize, s: usize) -> Beat {
    sixteenths(bar * GRID + s)
}

fn song() -> Result<Song, Refused> {
    let mut s = SongBuilder::new(map(170_000)?);
    let desk = Desk::new(&mut s, Space::default());
    let k = s.add(Gabber::new(gabber::GABBER));
    let r = s.add(Riser::new(riser::NOISE));
    let kick = Track {
        level: -10.0,
        ..Track::LOW
    };
    desk.track(&mut s, k.pair(), kick);
    let rise = Track {
        level: -9.0,
        room: Some(-14.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, r.pair(), rise);
    let hit = |s: &mut SongBuilder, at: Beat, len: usize, pitch: f32, v: f32| {
        let n = Note::new(at, sixteenths(len), Boom { pitch });
        s.note(k, n.velocity(v));
    };
    // The bass line: F, F, Ab, Eb a bar, on the beats, a pickup before the
    // third.
    for bar in 0..2 {
        for (beat, pitch) in [(0, 29.0), (4, 29.0), (8, 32.0), (12, 27.0)] {
            hit(&mut s, pos(bar, beat), 2, pitch, 1.0);
        }
        hit(&mut s, pos(bar, 7), 1, 29.0, 0.8);
    }
    // The barrage: eight sixteenths, then sixteen 32nds, a semitone up a hit.
    for i in 0..8 {
        hit(&mut s, pos(2, i), 1, 29.0 + i as f32, 0.9);
    }
    for i in 0..16i64 {
        let at = Beat::parts::<8>((2 * GRID + 8) as i64 * 2 + i);
        let n = Note::new(
            at,
            Beat::parts::<8>(1),
            Boom {
                pitch: 37.0 + i as f32 / 2.0,
            },
        );
        s.note(k, n.velocity(0.95));
    }
    // The riser over bars 2 to 4, into one hard hit on bar 5's downbeat.
    s.note(r, Note::new(pos(1, 0), sixteenths(3 * GRID), Sweep::RISE));
    hit(&mut s, pos(4, 0), 8, 29.0, 1.0);
    s.build().map_err(|e| format!("kick-riser: {e:?}"))
}
