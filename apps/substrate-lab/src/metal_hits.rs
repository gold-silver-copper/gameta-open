//! The metal hits: the rhythmic-noise groove the old app wrote, its metal
//! line on the kit's own cowbell. 135 bpm, eight bars: four on the stage
//! kit (kick on the beats, a crash figure on 3, 6, 11 and 14, the snare's
//! burst on 12, a cowbell line of five spread over the bar), then four on
//! the 808 (its own circuit's cowbell), the last two with an agogo
//! answering the cowbell. Through the dark world's master.

use crate::etudes::{Etude, GRID, Refused, map, sixteenths};
use dsp::MasterSettings;
use synth::fx::desk::{Desk, Space, Track};
use synth::instruments::node::kit::{self, Drum, Kit, Stroke};
use synth::instruments::storm::Group;
use synth::song::{Beat, NodeRef, Note, Song, SongBuilder};

pub const ETUDE: Etude = Etude {
    name: "metal-hits",
    says: "the rhythmic-noise groove with its cowbell line: the stage kit, then the 808's cowbell and an agogo",
    length: BARS,
    from: 0,
    bars: BARS,
    make: song,
    measure: None,
};

const BARS: usize = 8;
/// The cowbell's line: five strokes spread over the bar.
const LINE: [usize; 5] = [0, 3, 6, 10, 13];
const AGOGO: [usize; 3] = [8, 11, 15];

const fn pos(bar: usize, s: usize) -> Beat {
    sixteenths(bar * GRID + s)
}

fn song() -> Result<Song, Refused> {
    let mut s = SongBuilder::new(map(135_000)?);
    let desk = Desk::with_master(&mut s, Space::default(), MasterSettings::DARK);
    let kits = [s.add(Kit::new(kit::STAGE)), s.add(Kit::new(kit::TR808))];
    for k in kits {
        kit::mixed(&desk, &mut s, k, |group| match group {
            Group::Kick => Track {
                level: -2.0,
                ..Track::LOW
            },
            Group::Cymbals => Track {
                level: -4.0,
                room: Some(-14.0),
                ..Track::PLAIN
            },
            _ => Track {
                level: -3.0,
                room: Some(-16.0),
                ..Track::PLAIN
            },
        });
    }
    for bar in 0..BARS {
        let Some(k) = kits.get(bar / 4).copied() else {
            continue;
        };
        groove(&mut s, k, bar);
        if bar >= 6 {
            for at in AGOGO {
                hit(&mut s, k, pos(bar, at), Drum::Agogo, 0.7);
            }
        }
    }
    s.build().map_err(|e| format!("metal-hits: {e:?}"))
}

fn hit(s: &mut SongBuilder, k: NodeRef<Kit>, at: Beat, drum: Drum, vel: f32) {
    s.note(
        k,
        Note::new(at, sixteenths(1), Stroke::of(drum)).velocity(vel),
    );
}

fn groove(s: &mut SongBuilder, k: NodeRef<Kit>, bar: usize) {
    for at in [0, 4, 8, 12] {
        hit(s, k, pos(bar, at), Drum::Kick, 1.0);
    }
    for (n, at) in [3, 6, 11, 14].into_iter().enumerate() {
        hit(
            s,
            k,
            pos(bar, at),
            Drum::Crash,
            if n == 0 { 0.9 } else { 0.6 },
        );
    }
    hit(s, k, pos(bar, 12), Drum::Snare, 1.0);
    for at in LINE {
        hit(s, k, pos(bar, at), Drum::Cowbell, 0.8);
    }
}
