//! Blackout: a title cue, not a combat loop. A bell leaves the last note
//! of its call unanswered until the viola takes it down an octave.
use crate::etudes::{Etude, Refused, map, sixteenths as at};
use fx::desk::{Desk, Space, Track};
use instruments::node::band::{self, Band};
use instruments::node::kit::{self, Drum, Kit, Stroke};
use instruments::node::{Bars, Bow, Choirs, Strings, Struck, Sung, Tone, bowed, struck, sung};
use instruments::storm::Group;
use song::{Note, Song, SongBuilder};

pub const ETUDE: Etude = Etude {
    name: "blackout",
    says: "a night crossing: a broken bell call, viola answer and an accelerating pulse",
    length: 18,
    from: 0,
    bars: 18,
    make: song,
    measure: None,
};

fn song() -> Result<Song, Refused> {
    let mut s = SongBuilder::new(map(96_000)?);
    let room = Space {
        decay: 3.8,
        size: 1.6,
        damp: 0.46,
        predelay: 0.04,
        echo: 0.46875,
        feedback: 0.24,
        echo_low: 430.0,
    };
    let desk = Desk::with_master(&mut s, room, dsp::MasterSettings::BAND);
    let bell = s.add(Bars::new(struck::BELL));
    let strings = s.add(Strings::new(bowed::VIOLA));
    let choir = s.add(Choirs::new(sung::CHOIR_PADS));
    let bass = s.add(Band::new(band::EIGHT_SCREW));
    let kit = s.add(Kit::new(kit::TR808));
    let space = |level, pan, send| Track {
        level,
        pan,
        room: Some(send),
        ..Track::PLAIN
    };
    desk.track(
        &mut s,
        bell.pair(),
        Track {
            echo: Some(-12.0),
            ..space(-8.0, -0.32, -5.0)
        },
    );
    desk.track(&mut s, strings.pair(), space(-3.0, 0.2, -8.0));
    desk.track(&mut s, choir.pair(), space(-7.0, 0.0, -4.0));
    desk.track(
        &mut s,
        bass.pair(),
        Track {
            level: -12.0,
            ..Track::LOW
        },
    );
    kit::mixed(&desk, &mut s, kit, |group| match group {
        Group::Kick => Track {
            level: -8.0,
            ..Track::LOW
        },
        Group::Hats => space(-8.0, 0.25, -20.0),
        _ => space(-12.0, -0.1, -9.0),
    });

    // D minor. The second pass turns the pedal into a descending bass;
    // the E-flat at the crest resolves inward against the A in the call.
    for (bar, root, chord) in [
        (0, 38., [50., 57., 64.]),
        (2, 38., [53., 57., 62.]),
        (4, 34., [53., 58., 62.]),
        (6, 33., [52., 57., 61.]),
        (8, 38., [53., 57., 64.]),
        (10, 36., [52., 55., 62.]),
        (12, 34., [51., 55., 62.]),
        (14, 33., [52., 57., 61.]),
        (16, 38., [50., 57., 62.]),
    ] {
        let start = bar * 16;
        for pitch in chord {
            s.note(
                choir,
                Note::new(
                    at(start),
                    at(if bar == 16 { 12 } else { 30 }),
                    Sung::at(pitch),
                )
                .velocity(0.56),
            );
        }
        if bar >= 4 {
            s.note(
                bass,
                Note::new(at(start), at(14), Tone::at(root)).velocity(0.82),
            );
        }
        if (8..16).contains(&bar) {
            s.note(
                bass,
                Note::new(at(start + 19), at(8), Tone::at(root)).velocity(0.65),
            );
        }
    }
    for (bar, high, last) in [(0, 76., 74.), (4, 77., 74.), (8, 76., 72.), (12, 75., 74.)] {
        for (off, pitch, force) in [
            (0, 69., 0.53),
            (6, high, 0.43),
            (11, last, 0.35),
            (26, 69., 0.22),
        ] {
            let ring = Struck {
                pitch,
                stroke: dsp::Stroke::Note,
            };
            s.note(
                bell,
                Note::new(at(bar * 16 + off), at(4), ring).velocity(force),
            );
        }
    }
    for (bar, notes) in [
        (2, [62., 60., 57.]),
        (6, [61., 64., 65.]),
        (9, [69., 67., 64.]),
        (11, [62., 64., 65.]),
        (13, [67., 63., 62.]),
        (15, [64., 61., 62.]),
    ] {
        for ((off, len), pitch) in [(0, 5), (6, 3), (10, 12)].into_iter().zip(notes) {
            s.note(
                strings,
                Note::new(at(bar * 16 + off), at(len), Bow::at(pitch)).velocity(0.68),
            );
        }
    }
    for bar in 4_usize..16 {
        if bar == 7 {
            continue;
        }
        let mut hit = |off: usize, drum, force| {
            s.note(
                kit,
                Note::new(at(bar * 16 + off), at(1), Stroke::of(drum)).velocity(force),
            );
        };
        hit(0, Drum::Kick, 0.92);
        if bar >= 8 {
            hit(8, Drum::Snare, 0.66);
            hit(if bar % 2 == 0 { 11 } else { 3 }, Drum::Kick, 0.74);
        }
        let step = if bar < 8 {
            4
        } else if bar < 12 {
            2
        } else {
            1
        };
        for off in (0..16).step_by(step) {
            if bar == 15 && off >= 8 {
                break;
            }
            hit(off, Drum::Hat, if off % 3 == 0 { 0.43 } else { 0.21 });
        }
    }
    s.build().map_err(|e| format!("blackout: {e:?}"))
}
