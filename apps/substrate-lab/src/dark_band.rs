//! The dark band: the players of breakcore's dark contrast world together,
//! a check that they play and sit. Eight bars at 170 bpm in F minor, the
//! chords Fm, Db, Bbm, Cm twice: the cloud pads (their shared tones held
//! on), a viola's tremolo high over them, the organ pedal on the roots, a
//! cello line, a bell on the ones and threes. Through a strip each and the
//! dark world's master.

use crate::etudes::{Etude, GRID, Refused, map, sixteenths};
use dsp::{Bowing, MasterSettings};
use synth::fx::desk::{Desk, Space, Track};
use synth::instruments::node::{
    Bars, CelloPreset, Key, Pad, PipePedal, Struck, Swell, cello, pad, struck,
};
use synth::song::{Beat, Note, Song, SongBuilder};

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
    let (mut viola, mut cello) = (Vec::new(), Vec::new());
    let pedal = s.add(PipePedal::new());
    let bell = s.add(Bars::new(struck::BELL));
    let place = |level: f32, room: f32| Track {
        level,
        room: Some(room),
        ..Track::PLAIN
    };
    desk.track(&mut s, cloud, place(-4.0, -10.0));
    let low = Track {
        level: -3.0,
        ..Track::LOW
    };
    desk.track(&mut s, pedal.pair(), low);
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
        let tremolo = CelloPreset::drawn(high, Bowing::Tremolo, 0.55);
        viola.push((pos(b, 0), bar, tremolo));
        s.note(pedal, Note::new(pos(b, 0), bar, Key::at(root)));
        for (q, p) in line.iter().enumerate() {
            let drawn = CelloPreset::drawn(*p, Bowing::Long, 0.75);
            cello.push((pos(b, 4 * q), sixteenths(4), drawn));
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
    let viola = cello::VIOLA.plays(&mut s, cello::SEED, viola)?;
    desk.track(&mut s, viola.pair(), place(-6.0, -12.0));
    let cello = cello::CELLO.plays(&mut s, cello::SEED, cello)?;
    desk.track(&mut s, cello.pair(), place(-2.0, -16.0));
    s.build().map_err(|e| format!("dark-band: {e:?}"))
}
