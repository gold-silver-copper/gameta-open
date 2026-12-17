//! The dark band: the players of breakcore's dark contrast world together,
//! a check that they play and sit. Eight bars at 170 bpm in F minor, the
//! chords Fm, Db, Bbm, Cm twice: the cloud pads (their shared tones held
//! on), a viola's tremolo high over them, the organ pedal on the roots, a
//! cello line, a bell on the ones and threes. Through a strip each and the
//! dark world's master.

use crate::etudes::{Etude, GRID, Refused, map, sixteenths};
use dsp::MasterSettings;
use fx::desk::{Desk, Space, Track};
use instruments::node::{
    Bars, Bow, Key, Pad, PipePedal, Strings, Struck, Swell, bowed, pad, struck,
};
use song::{Beat, Note, Song, SongBuilder};

pub const ETUDE: Etude = Etude {
    name: "dark-band",
    says: "the dark world's players: cloud pads, high tremolo, organ pedal, cello, bells",
    length: BARS,
    from: 0,
    bars: BARS,
    make: song,
    measure: None,
};

const BARS: usize = 8;

/// Each bar's chord (the pad's three tones), root (the pedal's), tremolo
/// tone and the cello's four quarters.
type Bar = ([f32; 3], f32, f32, [f32; 4]);
const BARS_OF: [Bar; 4] = [
    ([53.0, 56.0, 60.0], 29.0, 72.0, [53.0, 51.0, 48.0, 51.0]),
    ([53.0, 56.0, 61.0], 25.0, 73.0, [49.0, 48.0, 49.0, 53.0]),
    ([53.0, 58.0, 61.0], 34.0, 70.0, [46.0, 49.0, 53.0, 51.0]),
    ([55.0, 60.0, 63.0], 36.0, 72.0, [48.0, 51.0, 55.0, 56.0]),
];

/// Sixteenth `s` of bar `bar`.
const fn pos(bar: usize, s: usize) -> Beat {
    sixteenths(bar * GRID + s)
}

fn song() -> Result<Song, Refused> {
    let mut s = SongBuilder::new(map(170_000)?);
    let desk = Desk::with_master(&mut s, Space::default(), MasterSettings::DARK);
    let (pads, cloud) = pad::ensembled(&mut s, Pad::of(pad::DARK_PADS));
    let viola = s.add(Strings::new(bowed::VIOLA));
    let pedal = s.add(PipePedal::new());
    let cello = s.add(Strings::new(bowed::CELLO));
    let bell = s.add(Bars::new(struck::BELL));
    let place = |level: f32, room: f32| Track {
        level,
        room: Some(room),
        ..Track::PLAIN
    };
    desk.track(&mut s, cloud, place(-4.0, -10.0));
    desk.track(&mut s, viola.pair(), place(-6.0, -12.0));
    let low = Track {
        level: -3.0,
        ..Track::LOW
    };
    desk.track(&mut s, pedal.pair(), low);
    desk.track(&mut s, cello.pair(), place(-2.0, -16.0));
    desk.track(&mut s, bell.pair(), place(-8.0, -8.0));
    let bar = sixteenths(GRID);
    for b in 0..BARS {
        let Some((chord, root, high, line)) = BARS_OF.get(b % 4).copied() else {
            continue;
        };
        for p in chord {
            s.note(
                pads,
                Note::new(pos(b, 0), bar, Swell { pitch: p }).velocity(0.7),
            );
        }
        let tremolo = Bow {
            pitch: high,
            bowing: dsp::Bowing::Tremolo,
        };
        s.note(viola, Note::new(pos(b, 0), bar, tremolo).velocity(0.55));
        s.note(pedal, Note::new(pos(b, 0), bar, Key::at(root)));
        for (q, p) in line.iter().enumerate() {
            let n = Note::new(pos(b, 4 * q), sixteenths(4), Bow::at(*p));
            s.note(cello, n.velocity(0.75));
        }
        for at in [0, 8] {
            let ring = Struck {
                pitch: chord[2] + 12.0,
                stroke: dsp::Stroke::Note,
            };
            s.note(
                bell,
                Note::new(pos(b, at), sixteenths(8), ring).velocity(0.5),
            );
        }
    }
    s.build().map_err(|e| format!("dark-band: {e:?}"))
}
