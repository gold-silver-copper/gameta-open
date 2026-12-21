//! The barrage: sixteenths of the gabber kick at 240 bpm, each written half
//! a step, the hard kick then the distorted punch: two bars of
//! each as they ring (their driven bodies running into the next hit: a
//! buzz), then two cut (`Gabber::CUT` at 1: each kick let go at its
//! note's end: a row of kicks). Through a strip and the dark world's
//! breakcore master.

use crate::etudes::{Etude, GRID, Refused, map, sixteenths};
use dsp::MasterSettings;
use synth::fx::desk::{Desk, Space, Track};
use synth::instruments::node::{Gabber, gabber};
use synth::song::{Beat, Curve, Note, Song, SongBuilder};

pub const ETUDE: Etude = Etude {
    name: "barrage",
    says: "sixteenths of the hard and distorted-punch kicks at 240 bpm, as they ring, then cut",
    length: BARS,
    from: 0,
    bars: BARS,
    make: song,
    measure: None,
};

const BARS: usize = 8;

const fn pos(bar: usize, s: usize) -> Beat {
    sixteenths(bar * GRID + s)
}

fn song() -> Result<Song, Refused> {
    let mut s = SongBuilder::new(map(240_000)?);
    let desk = Desk::with_master(&mut s, Space::PLAIN, MasterSettings::BREAKCORE_DARK);
    let kicks = [gabber::HARDKICK, gabber::DISTORTED_PUNCH].map(|p| s.add(Gabber::new(p)));
    for (i, k) in kicks.iter().enumerate() {
        let low = Track {
            level: -4.0,
            ..Track::LOW
        };
        desk.track(&mut s, k.pair(), low);
        // (Cut from the third bar of its four.)
        let from = 4 * i + 2;
        s.bind(
            *k,
            Gabber::CUT,
            Curve::new([(pos(from - 1, 15), 0.0), (pos(from, 0), 1.0)]),
        );
        for b in 4 * i..4 * i + 4 {
            for st in 0..GRID {
                let hit = gabber::Boom { pitch: 31.0 };
                let n = Note::new(pos(b, st), Beat::parts::<8>(1), hit);
                s.note(*k, n.velocity(0.9));
            }
        }
    }
    s.build().map_err(|e| format!("barrage: {e:?}"))
}
