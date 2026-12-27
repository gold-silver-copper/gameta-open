//! The melodic band: the players of breakcore's melodic (IDM) world
//! together under the breakcore etude's break (taken at 120, played at
//! 170: six semitones up, through its four cut phrases). Eight bars in F
//! minor, Fm9 and Dbmaj7 a bar each: an electric piano's chords, a string
//! machine's pad, a vibraphone in 32nds over the chord's tones, a music
//! box's line, and a soft kit under the break (the kick on 1 and 3, ghost
//! snares, light hats). Through the melodic master.

use crate::breakcore::{self, CUT, TAKE, pos, refused};
use crate::etudes::{Etude, GRID, Refused, sixteenths};
use ::synth::fx::desk::{Desk, Space, Track};
use ::synth::instruments::node::kit::{self, Drum, Kit, Stroke};
use ::synth::instruments::node::{
    Bars, Keyed, Struck, Tines, Tone, WaveSynth, struck, synth, tines,
};
use ::synth::instruments::storm::Group;
use ::synth::song::{Beat, NodeRef, Note, Song, SongBuilder};
use ::synth::tape::{Material, TapeBeat};
use dsp::MasterSettings;

pub const ETUDE: Etude = Etude {
    name: "melodic-band",
    says: "the melodic world's players under the pitched-up break: epiano, strings, vibes in 32nds, music box, a soft kit",
    length: breakcore::BARS,
    from: TAKE,
    bars: CUT,
    make: song,
    measure: None,
};

/// Each bar's chord: the epiano's and the pad's tones, the vibes' cycle.
const CHORDS: [[f32; 5]; 2] = [
    [53.0, 56.0, 60.0, 63.0, 67.0],
    [49.0, 53.0, 56.0, 60.0, 65.0],
];
/// The music box over two bars: (sixteenth, length, pitch).
const LINE: [(usize, usize, f32); 7] = [
    (0, 6, 84.0),
    (6, 2, 82.0),
    (8, 8, 79.0),
    (16, 3, 80.0),
    (19, 3, 79.0),
    (22, 2, 77.0),
    (24, 8, 75.0),
];

fn song() -> Result<Song, Refused> {
    let (drums_taken, _) = breakcore::take()?;
    let mut s = SongBuilder::new(breakcore::map()?);
    let space = Space {
        decay: 2.2,
        ..Space::default()
    };
    let desk = Desk::with_master(&mut s, space, MasterSettings::MELODIC);
    let named = breakcore::strokes()?.into_iter().map(|(b, l, _)| (b, l));
    let mut drums = Material::captured(&mut s, &drums_taken, named).map_err(refused)?;
    let grid = drums.grid(TapeBeat::sixteenths(1)).map_err(refused)?;
    let step = sixteenths(1);
    for (p, phrase) in breakcore::phrases(&drums, &grid)
        .map_err(refused)?
        .iter()
        .enumerate()
    {
        drums
            .write(&mut s, pos(TAKE + 2 * p, 0), step, phrase)
            .map_err(refused)?;
    }
    let cut = Track {
        level: 0.0,
        room: Some(-20.0),
        ..Track::LOW
    };
    desk.track(&mut s, drums.deck().pair(), cut);

    let k = s.add(Kit::new(kit::TIGHT));
    kit::mixed(&desk, &mut s, k, |group| match group {
        Group::Kick => Track {
            level: -8.0,
            ..Track::LOW
        },
        _ => Track {
            level: -10.0,
            room: Some(-14.0),
            ..Track::PLAIN
        },
    });
    let ep = s.add(Tines::new(tines::EPIANO));
    let vibes = s.add(Bars::new(struck::VIBES));
    let music = s.add(Bars::new(struck::MUSIC_BOX));
    let pad = s.add(WaveSynth::new(synth::STRINGS));
    let place = |level: f32, pan: f32, room: f32| Track {
        level,
        pan,
        room: Some(room),
        ..Track::PLAIN
    };
    desk.track(&mut s, ep.pair(), place(-6.0, -0.2, -12.0));
    desk.track(&mut s, vibes.pair(), place(-2.0, 0.25, -10.0));
    desk.track(&mut s, music.pair(), place(-8.0, 0.1, -8.0));
    desk.track(&mut s, pad.pair(), place(-4.0, 0.0, -8.0));

    let bar = sixteenths(GRID);
    for b in TAKE..TAKE + CUT {
        let Some(chord) = CHORDS.get((b - TAKE) % 2) else {
            continue;
        };
        arpeggio(&mut s, vibes, b, chord);
        hits(&mut s, k, b);
        for p in chord.iter().take(4) {
            let n = Note::new(
                pos(b, 0),
                bar,
                Keyed {
                    pitch: *p,
                    touch: dsp::Keystroke::Note,
                },
            );
            s.note(ep, n.velocity(0.6));
            let t = Tone {
                pitch: p - 12.0,
                legato: false,
            };
            s.note(pad, Note::new(pos(b, 0), bar, t).velocity(0.6));
        }
        if (b - TAKE).is_multiple_of(2) {
            for (at, len, pitch) in LINE {
                let note = Struck {
                    pitch,
                    stroke: dsp::Stroke::Damped,
                };
                let n = Note::new(sixteenths(b * GRID + at), sixteenths(len), note);
                s.note(music, n.velocity(0.6));
            }
        }
    }
    s.build().map_err(refused)
}

/// The vibes: 32nds up and down the chord's tones an octave up, each held
/// four 32nds.
fn arpeggio(s: &mut SongBuilder, vibes: NodeRef<Bars>, b: usize, chord: &[f32; 5]) {
    let order = [0, 1, 2, 3, 4, 3, 2, 1];
    for k in 0..32usize {
        let Some(i) = order.get(k % 8).copied() else {
            continue;
        };
        let Some(p) = chord.get(i) else {
            continue;
        };
        let at = Beat::parts::<8>((b * 2 * GRID + k) as i64);
        let n = Note::new(
            at,
            Beat::parts::<8>(4),
            Struck {
                pitch: p + 12.0,
                stroke: dsp::Stroke::Note,
            },
        );
        s.note(vibes, n.velocity(if k % 4 == 0 { 0.7 } else { 0.5 }));
    }
}

/// The soft kit: the kick on 1 and 3, ghost snares on 2 and 4, hats in
/// sixteenths, all softly.
fn hits(s: &mut SongBuilder, k: NodeRef<Kit>, b: usize) {
    let mut hit = |at: usize, d: Drum, v: f32| {
        s.note(
            k,
            Note::new(pos(b, at), sixteenths(1), Stroke::of(d)).velocity(v),
        );
    };
    for at in [0, 8] {
        hit(at, Drum::Kick, 0.55);
    }
    for at in [4, 12] {
        hit(at, Drum::Ghost, 0.6);
    }
    for at in 0..16 {
        hit(at, Drum::Hat, if at % 2 == 0 { 0.35 } else { 0.22 });
    }
}
