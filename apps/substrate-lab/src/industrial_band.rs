//! The industrial band: the players of breakcore's dark industrial world
//! together. 200 bpm, D minor, eight bars: a 909 galloping (the kick on
//! the gallop, the snare on the backbeat, hats in sixteenths, a cowbell
//! line), a growl bass galloping on the roots, dark pads, a violin's
//! tremolo as the lead, a tam-tam on each phrase's first bar, a siren (the
//! rave siren, whooping twice a second between 300 and 900 Hz) in bars
//! 3-4 and 7-8,
//! and a noise bed under it all (the noise riser held in a narrow band).
//! Through the melodic master (the dark one's make-up crushes a galloping
//! 909 to 6 dB of crest).

use crate::etudes::{Etude, GRID, Refused, map, sixteenths};
use dsp::MasterSettings;
use dsp::cello::{Ask, Bowing};
use synth::fx::desk::{Desk, Space, Track};
use synth::instruments::node::kit::{self, Drum, Kit, Stroke};
use synth::instruments::node::{
    Bars, Pad, Riser, Struck, Sweep, Swell, Way, Wobble, Wub, cello, pad, riser,
    struck, wobble,
};
use synth::instruments::storm::Group;
use synth::song::{Beat, NodeRef, Note, Song, SongBuilder};

pub const ETUDE: Etude = Etude {
    name: "industrial-band",
    says: "the industrial world: a galloping 909, growl bass, dark pads, a tremolo violin lead, tam-tam, a rave siren, a noise bed",
    length: BARS,
    from: 0,
    bars: BARS,
    make: song,
    measure: None,
};

const BARS: usize = 8;
/// Each bar's root (the bass's, an octave down) and the lead's note.
const BARS_OF: [(f32, f32); 4] = [(38.0, 74.0), (38.0, 77.0), (34.0, 76.0), (36.0, 72.0)];
const CHORDS: [[f32; 3]; 4] = [
    [50.0, 53.0, 57.0],
    [50.0, 53.0, 57.0],
    [46.0, 50.0, 53.0],
    [48.0, 52.0, 55.0],
];

const fn pos(bar: usize, s: usize) -> Beat {
    sixteenths(bar * GRID + s)
}

fn song() -> Result<Song, Refused> {
    let mut s = SongBuilder::new(map(200_000)?);
    let desk = Desk::with_master(&mut s, Space::default(), MasterSettings::MELODIC);
    let k = s.add(Kit::new(kit::TR909));
    let bass = s.add(Wobble::new(wobble::GROWL));
    let (pads, cloud) = pad::ensembled(&mut s, Pad::of(pad::DARK_PADS));
    let mut lead = Vec::new();
    let tam = s.add(Bars::new(struck::TAM_TAM));
    let siren = s.add(Riser::new(riser::RAVE));
    let bed = s.add(Riser::new(riser::NOISE));
    kit::mixed(&desk, &mut s, k, |group| match group {
        Group::Kick => Track {
            level: -3.0,
            ..Track::LOW
        },
        _ => Track {
            level: -6.0,
            room: Some(-14.0),
            ..Track::PLAIN
        },
    });
    let place = |level: f32, room: f32| Track {
        level,
        room: Some(room),
        ..Track::PLAIN
    };
    let low = Track {
        level: -6.0,
        ..Track::LOW
    };
    desk.track(&mut s, bass.pair(), low);
    desk.track(&mut s, cloud, place(-10.0, -8.0));
    desk.track(&mut s, tam.pair(), place(-8.0, -6.0));
    desk.track(&mut s, siren.pair(), place(-14.0, -10.0));
    desk.track(&mut s, bed.pair(), place(-22.0, -14.0));
    let bar = sixteenths(GRID);
    for b in 0..BARS {
        let Some((root, high)) = BARS_OF.get(b % 4).copied() else {
            continue;
        };
        let Some(chord) = CHORDS.get(b % 4) else {
            continue;
        };
        {
            hits(&mut s, k, b);
            for at in (0..GRID).filter(|at| at % 4 != 1) {
                let wub = Wub {
                    pitch: root,
                    mouth: dsp::wobble::Mouth::Open,
                };
                s.note(
                    bass,
                    Note::new(pos(b, at), sixteenths(1), wub).velocity(0.8),
                );
            }
            for p in chord {
                s.note(
                    pads,
                    Note::new(pos(b, 0), bar, Swell { pitch: *p }).velocity(0.6),
                );
            }
            if b % 4 == 0 {
                let hit = Struck {
                    pitch: 31.0,
                    stroke: dsp::Stroke::Note,
                };
                s.note(
                    tam,
                    Note::new(pos(b, 0), sixteenths(2 * GRID), hit).velocity(0.8),
                );
            }
            if b % 4 == 2 {
                let wail = Note::new(pos(b, 0), sixteenths(2 * GRID), Sweep::WAIL);
                s.note(siren, wail.velocity(0.7));
            }
            if b == 0 {
                let held = Sweep {
                    way: Way::Up,
                    low: 1_500.0,
                    high: 2_500.0,
                };
                s.note(
                    bed,
                    Note::new(pos(0, 0), sixteenths(BARS * GRID), held).velocity(0.6),
                );
            }
        }
        {
            let tremolo = Ask {
                bowing: Bowing::Tremolo,
                loud: cello::loud(0.8),
                ..Ask::new(0.0, 0.0, high)
            };
            lead.push((pos(b, 0), bar, tremolo));
        }
    }
    let lead = cello::play(&mut s, cello::VIOLIN, 1, lead, &[]);
    desk.track(&mut s, lead.pair(), place(4.0, -10.0));
    s.build().map_err(|e| format!("industrial-band: {e:?}"))
}

/// The 909: the kick galloping (x.xx), the snare on 2 and 4, sixteenth
/// hats, a cowbell on the offbeats of 1 and 3.
fn hits(s: &mut SongBuilder, k: NodeRef<Kit>, b: usize) {
    let mut hit = |at: usize, d: Drum, v: f32| {
        s.note(
            k,
            Note::new(pos(b, at), sixteenths(1), Stroke::of(d)).velocity(v),
        );
    };
    for at in [0, 2, 3, 8, 10, 11] {
        hit(at, Drum::Kick, 1.0);
    }
    for at in [4, 12] {
        hit(at, Drum::Snare, 0.9);
    }
    for at in 0..GRID {
        hit(at, Drum::Hat, if at % 2 == 0 { 0.5 } else { 0.3 });
    }
    for at in [6, 14] {
        hit(at, Drum::Cowbell, 0.6);
    }
}
