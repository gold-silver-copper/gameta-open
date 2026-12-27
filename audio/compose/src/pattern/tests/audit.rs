//! Assertions at the forward performance boundary. An event key contains
//! only the observations under test; it cannot be played or lifted.

use super::super::form::Placed;
use super::super::line::Line;
use super::super::score::{Part, Score, Voice, Voiced};
use super::super::time::Q;
use super::super::tower::{Arrangement, Report};
use super::super::{Genre, tower_style};
use std::collections::BTreeSet;
use synth::instruments::node;
use synth::song::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::pattern) enum Heard {
    Pitch(u32),
    Drum(&'static str),
    Sweep(u32, u32),
}

pub(in crate::pattern) type Event = (Q, Q, Heard);

fn stamp<T>(notes: &[Placed<T>], what: impl Fn(&T) -> Heard) -> Vec<Event> {
    notes.iter().map(|n| (n.at, n.len, what(&n.v))).collect()
}

fn pitch(p: f32) -> Heard {
    Heard::Pitch(p.to_bits())
}

fn pitched<K: Kind>(voice: &dyn Voice, value: impl Fn(&K::Hit) -> f32) -> Option<Vec<Event>> {
    let v = voice.any().downcast_ref::<Voiced<K>>()?;
    Some(stamp(&v.notes, |n| pitch(value(&n.hit))))
}

fn drum_reel(voice: &dyn Voice) -> Vec<Event> {
    let kit = voice
        .any()
        .downcast_ref::<Voiced<node::Kit>>()
        .expect("a drum recording");
    stamp(&kit.notes, |n| Heard::Drum(n.hit.drum.word()))
}

fn voice_events(voice: &dyn Voice) -> Vec<Event> {
    if let Some(cello) = voice
        .any()
        .downcast_ref::<super::super::tower::cello::PerformedCello>()
    {
        return stamp(cello.notes(), |n| pitch(n.pitch));
    }
    if let Some(riser) = voice.any().downcast_ref::<Voiced<node::Riser>>() {
        return stamp(&riser.notes, |n| {
            let (lo, hi) = (n.hit.low.to_bits(), n.hit.high.to_bits());
            match n.hit.way {
                node::Way::Up => Heard::Sweep(lo, hi),
                node::Way::Down => Heard::Sweep(hi, lo),
            }
        });
    }
    if let Some(events) = pitched::<node::Nylon>(voice, |hit| match hit {
        node::Fingered::Note { pitch, .. } => *pitch,
        node::Fingered::Golpe => panic!("a golpe is not a pitched note"),
    }) {
        return events;
    }
    macro_rules! pitch_field {
        ($($instrument:ident),+ $(,)?) => {
            $(if let Some(events) = pitched::<node::$instrument>(voice, |h| h.pitch) {
                return events;
            })+
        };
    }
    pitch_field!(
        Band,
        Eights,
        Supersaws,
        Cello,
        Bars,
        Tines,
        Harpsichord,
        Clavinet,
        PipePads,
        PipePedal,
        Pipes,
        Brass,
        Woodwind,
        FmSynth,
        WaveSynth,
        AcidSynth,
        Chip,
        Grand,
        Lutes,
        Hands,
        Tonewheels,
        Modelled,
        Choirs,
        Wobble,
    );
    let description = format!("{voice:?}");
    panic!(
        "unexpected voice in performance audit: {}",
        description.split(", notes:").next().unwrap()
    );
}

pub(in crate::pattern) fn events(part: &Part) -> Vec<Event> {
    match part {
        Part::Kit(kit) => stamp(&kit.notes, |n| Heard::Drum(n.drum.word())),
        Part::Guitars(guitar) => stamp(&guitar.notes, |n| pitch(n.pitch.get() as f32)),
        Part::Pads(pad) => stamp(&pad.notes, |n| pitch(n.pitch.get() as f32)),
        Part::Wobble(wobble) => stamp(&wobble.notes, |n| pitch(n.pitch.get() as f32)),
        Part::Voiced { voice, .. } => voice_events(voice.as_ref()),
        Part::Tape { tape, .. } => {
            // Compare the recording, not how often its edited slices play.
            let slices = tape.take.length.over(tape.grid).unwrap().floor() as usize;
            assert!(tape.phrases.iter().any(|phrase| !phrase.plays.is_empty()));
            assert!(
                tape.phrases
                    .iter()
                    .all(|phrase| phrase.ground.iter().all(|i| *i < slices))
            );
            tape.take
                .players
                .iter()
                .flat_map(|player| drum_reel(player.as_ref()))
                .collect()
        }
    }
}

/// A duplicate of one hit cannot make up for a lost hit at another pitch,
/// time or chair. The report's indices and whole-voice shifts are checked
/// against the original page and the score, independently of one another.
pub(in crate::pattern) fn account(
    arr: &Arrangement,
    score: &Score,
    reports: &[Report],
) -> (usize, usize) {
    let mut expected = Vec::new();
    let mut missed = 0;
    assert_eq!(score.chart, arr.plan.chart(score.chart.desk.clone()));
    assert_eq!(arr.tracks.len(), reports.len());
    for (track, report) in arr.tracks.iter().zip(reports) {
        assert_eq!(
            (report.name, report.role, report.given),
            (track.name, track.role, track.music.count())
        );
        let lost: BTreeSet<_> = report.missed.iter().map(|m| m.0).collect();
        assert_eq!(report.missed.len(), lost.len());
        assert!(lost.iter().all(|i| *i < report.given));
        missed += lost.len();
        match &track.music {
            Line::Notes(_, voices) => {
                assert_eq!(voices.len(), report.voices.len());
                let mut i = 0;
                for (voice, seat) in voices.iter().zip(&report.voices) {
                    for n in voice {
                        if !lost.contains(&i) {
                            let seat = seat.as_ref().expect("a played note must have a seat");
                            let p = n.v.pitch + (12 * seat.octaves) as f32;
                            expected.push((seat.part, (n.at, n.len, pitch(p))));
                        }
                        i += 1;
                    }
                }
            }
            Line::Drums(notes) => {
                expected.extend(
                    notes
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| !lost.contains(i))
                        .map(|(_, n)| (track.name, (n.at, n.len, Heard::Drum(n.v.drum.word())))),
                );
            }
            Line::Sweeps(notes) => {
                expected.extend(
                    notes
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| !lost.contains(i))
                        .map(|(_, n)| {
                            (
                                track.name,
                                (
                                    n.at,
                                    n.len,
                                    Heard::Sweep(n.v.from_hz.to_bits(), n.v.to_hz.to_bits()),
                                ),
                            )
                        }),
                );
            }
        }
    }
    let mut actual: Vec<_> = score
        .parts()
        .iter()
        .flat_map(|(name, part)| events(part).into_iter().map(|event| (*name, event)))
        .collect();
    expected.sort_unstable();
    actual.sort_unstable();
    assert_eq!(actual.len(), expected.len());
    for (a, b) in actual.iter().zip(&expected) {
        assert_eq!(a, b);
    }
    (actual.len(), missed)
}

fn catalog_page(genre: Genre, seed: u64) -> Arrangement {
    let (entry, index) = tower_style(genre, seed).unwrap();
    let spec = entry
        .styles
        .get(index)
        .map_or(*entry.base, |style| entry.base.apply(style));
    spec.arrangement(seed).unwrap().1
}

pub(in crate::pattern) fn thall_page(seed: u64) -> Arrangement {
    catalog_page(Genre::Thall, seed)
}

pub(in crate::pattern) fn dubstep_page(seed: u64) -> Arrangement {
    catalog_page(Genre::Dubstep, seed)
}

pub(in crate::pattern) fn trap_page(seed: u64) -> Arrangement {
    catalog_page(Genre::Trap, seed)
}
