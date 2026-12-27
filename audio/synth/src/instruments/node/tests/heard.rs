//! What a listener hears, as laws and bounds over the rows they concern:
//! where the low end sits, what makes a drum a drum, and what a pitched row
//! promises its listener (a dive with one attack, a wide reese with one
//! bass, a console's duty and triangle, a guitarist's fingers). Never a
//! frozen value: every bound is a range a listener would draw.

use super::laws::{SECOND, side};
use super::*;
use crate::instruments::node::{Listed, Tone};

/// The power (dB) of mono `x` in each band.
fn bands(x: &[f32], of: &[(f32, f32)]) -> Vec<f32> {
    dsp::measure::band_power(x, RATE as f32, 4_096, 1_024, of)
        .into_iter()
        .map(|p| 10.0 * p.max(1e-20).log10())
        .collect()
}

/// Of interleaved stereo `x`, frames `from..to`: its mid and its side.
fn mid_side(x: &[f32], from: usize, to: usize) -> (Vec<f32>, Vec<f32>) {
    let frames = x.as_chunks::<2>().0.iter().skip(from).take(to - from);
    frames.map(|[l, r]| (0.5 * (l + r), 0.5 * (l - r))).unzip()
}

/// The left side of `row` playing each `(at, len, hit, velocity)` (frames),
/// `frames` long.
fn heard<F: Listed>(row: &F, notes: &[(i64, i64, F::Hit, f32)], frames: usize) -> Vec<f32> {
    let song = solo(row.clone(), |s, n| {
        for (k, (at, len, hit, v)) in notes.iter().enumerate() {
            s.note(n, note(k as u32 + 1, *at, *len, *hit).velocity(*v));
        }
    });
    side(&play(&song, frames), 0, frames)
}

/// The level (dB) of `x` at `hz`: one bin of a Fourier transform.
fn harmonic(x: &[f32], hz: f32) -> f32 {
    let (mut re, mut im) = (0.0f32, 0.0f32);
    for (i, v) in x.iter().enumerate() {
        let a = std::f32::consts::TAU * hz * i as f32 / RATE as f32;
        (re, im) = (re + v * a.cos(), im + v * a.sin());
    }
    let n = x.len().max(1) as f32;
    20.0 * ((re * re + im * im).sqrt() / n).max(1e-9).log10()
}

/// A kit played: strokes (frame, piece, velocity) of the piece named first
/// (none: the kit has none of them), heard on its left side.
type Strike<'a> = dyn Fn(&str, &[(i64, &str, f32)]) -> Option<Vec<f32>> + 'a;

/// The hit of `row` called `name` (a kit's piece by its name or its word),
/// if it has one.
pub(super) fn hit_named<F: Listed>(row: &F, name: &str) -> Option<F::Hit> {
    let pitch = super::laws::pitch_of(row, 0.5);
    let word = crate::instruments::model::KIT_PIECES
        .iter()
        .find(|(_, n)| *n == name);
    let is = |n: &str| n == name || word.is_some_and(|(w, _)| *w == n);
    row.hits(pitch)
        .into_iter()
        .find(|(n, _)| is(n))
        .map(|h| h.1)
}

/// The left side of a guitar playing each `(at, len, pitch,
/// velocity)` (frames), `frames` long.
fn guitar_playing(
    guitar: crate::instruments::node::Guitar,
    picks: &[(i64, i64, f32, f32)],
    frames: usize,
) -> Vec<f32> {
    let mut s = SongBuilder::new(map());
    let g = s.add(guitar);
    s.output_pair(g.pair(), [0, 1]);
    for (k, (at, len, pitch, v)) in picks.iter().enumerate() {
        let pick = crate::instruments::node::Pick::at(*pitch);
        s.note(g, note(k as u32 + 1, *at, *len, pick).velocity(*v));
    }
    side(&play(&s.build().unwrap(), frames), 0, frames)
}

/// What a listener said of 29 guitars, eight seconds each, as two numbers of a
/// riff's or a lead's left side: how far its mud (140 to 340 Hz) is over its
/// body (340 to 800), which he called wool from 8 dB on and wanted at 5.7 and
/// under; and how much of it is bite (2.2 to 3.6 kHz), a squeak at -5 to -6 dB
/// of the whole, the best lead of all at -12.
fn wool_and_squeak(patch: dsp::GuitarPatch, lead: bool, words: &[(&str, f32)]) -> (f32, f32) {
    let riff: &[(i64, i64, &[f32])] = if lead {
        &[
            (0, 4, &[64.0]),
            (4, 4, &[67.0]),
            (8, 8, &[71.0]),
            (16, 2, &[69.0]),
            (18, 2, &[67.0]),
            (20, 4, &[66.0]),
            (24, 6, &[59.0]),
            (32, 12, &[76.0]),
            (46, 2, &[74.0]),
            (48, 4, &[71.0]),
            (52, 12, &[67.0]),
        ]
    } else {
        &[
            (0, 1, &[30.0]),
            (2, 1, &[30.0]),
            (3, 1, &[30.0]),
            (4, 4, &[30.0, 37.0]),
            (8, 1, &[31.0]),
            (10, 1, &[30.0]),
            (12, 4, &[33.0, 40.0, 45.0]),
            (16, 1, &[30.0]),
            (17, 1, &[30.0]),
            (18, 1, &[30.0]),
            (20, 10, &[36.0, 43.0, 48.0]),
            (32, 1, &[30.0]),
            (34, 1, &[30.0]),
            (36, 1, &[42.0]),
            (38, 8, &[30.0, 37.0]),
            (48, 1, &[30.0]),
            (50, 1, &[30.0]),
            (51, 1, &[30.0]),
            (52, 12, &[30.0, 37.0, 42.0]),
        ]
    };
    let patch = dsp::GuitarPatch {
        double: 0.0,
        ..patch
    };
    let song = solo(Guitar::with(patch).tuned(26.0), |s, g| {
        for (word, x) in words {
            assert!(s.turn(g, word, vec![(at(0), *x)]), "{word}");
        }
        for (k, (from, long, pitches)) in riff.iter().enumerate() {
            for (n, pitch) in pitches.iter().enumerate() {
                let id = (4 * k + n + 1) as u32;
                s.note(
                    g,
                    note(id, 6_000 * from, 5_400 * long, Pick::at(*pitch)).velocity(0.9),
                );
            }
        }
    });
    let x = side(&play(&song, 8 * SECOND), 0, 8 * SECOND);
    let b = bands(
        &x,
        &[
            (140.0, 340.0),
            (340.0, 800.0),
            (2_200.0, 3_600.0),
            (20.0, 20_000.0),
        ],
    );
    (b[0] - b[1], b[2] - b[3])
}

/// No guitar a book may draw is wool, and no lead squeaks: every kind of every
/// row with an amp, at both ends of all its words. And the two that he turned
/// down are caught: thall out of a big old box, dark and loose; the lead as it
/// was, out of another.
#[test]
fn no_drawn_guitar_is_wool_and_no_lead_squeaks() {
    use crate::instruments::Kind::{Chords, Lead};
    use crate::instruments::node::sounds::{Draw, of};
    let turned = |x: [f32; 6]| -> Vec<(&str, f32)> {
        ["cab", "mic", "pickup", "age", "hollow", "firm"]
            .into_iter()
            .zip(x)
            .collect()
    };
    // (Frozen as he heard it: thall as it was on 26 December 2026, straight into
    // its amp.)
    let boomy = dsp::GuitarPatch {
        touch: 87.0,
        bright: 0.9,
        ring: 9.0,
        palm: 0.22,
        mute: 1_500.0,
        place: 0.065,
        slip: 1.0,
        wear: 0.0,
        stiff: 1e-4,
        gain: 1.0,
        choke: false,
        stays: false,
        voicing: Some(dsp::Voicing {
            gain: 0.75,
            tight: 0.48,
            boost: 12.0,
            bass: 0.0,
            mid: 0.37,
            treble: 0.29,
            presence: 0.23,
            mic: 0.85,
            cone: 0.93,
            size: 0.0,
            body: 0.0,
            master: 0.5,
            level: 0.92,
        }),
        ..guitar::THALL.patch
    };
    let (wool, _) = wool_and_squeak(boomy, false, &turned([-0.8, -0.8, 0.7, 0.6, 0.7, -0.8]));
    assert!(wool > 7.0, "the thall he called boomy: {wool}");
    let shrill = dsp::GuitarPatch {
        voicing: Some(dsp::Voicing {
            tight: 0.3,
            bass: 0.32,
            mid: 0.72,
            treble: 0.62,
            presence: 0.1,
            mic: 0.55,
            cone: 0.1,
            size: 0.0,
            level: 1.28,
            ..dsp::Voicing::LEAD
        }),
        place: 0.065,
        wear: 0.0,
        stays: false,
        gain: 0.8,
        ..guitar::LEAD_GUITAR.patch
    };
    let (_, squeak) = wool_and_squeak(shrill, true, &turned([-0.9, -0.9, -0.3, 0.4, 0.9, -0.9]));
    assert!(squeak > -8.0, "the lead he called squeaky: {squeak}");
    let faults: Vec<String> = std::thread::scope(|all| {
        let rows = guitar::PRESETS
            .iter()
            .filter(|p| p.patch.voicing.is_some() && matches!(p.kind, Chords | Lead));
        let asked: Vec<_> = rows
            .map(|p| {
                all.spawn(move || {
                    let draws = of(&p.name.replace(' ', "-"));
                    assert!(!draws.is_empty(), "nothing is drawn of {}", p.name);
                    let alone = |end: usize| {
                        draws.iter().filter_map(move |d| match d {
                            Draw::Word(w, a, b) => Some((*w, [*a, *b][end])),
                            Draw::Of(_) => None,
                        })
                    };
                    let kinds = draws.iter().flat_map(|d| match d {
                        Draw::Of(kinds) => *kinds,
                        Draw::Word(..) => &[],
                    });
                    let mut faults = Vec::new();
                    for (kind, line) in kinds {
                        for end in 0..2 {
                            let its = line.iter().map(|(w, a, b)| (*w, [*a, *b][end]));
                            let words: Vec<(&str, f32)> = its.chain(alone(end)).collect();
                            let (wool, squeak) = wool_and_squeak(p.patch, p.kind == Lead, &words);
                            println!("{} - {kind}: wool {wool:.1}, bite {squeak:.1}", p.name);
                            if (p.kind == Chords && wool > 6.0)
                                || (p.kind == Lead && squeak > -10.0)
                            {
                                faults.push(format!(
                                    "{} - {kind}: wool {wool:.1}, bite {squeak:.1}",
                                    p.name
                                ));
                            }
                        }
                    }
                    faults
                })
            })
            .collect();
        asked
            .into_iter()
            .flat_map(|row| row.join().unwrap())
            .collect()
    });
    assert!(faults.is_empty(), "{faults:#?}");
}

/// One note picked tremolo for three seconds on a guitar's left side, out of its
/// amp: the strongest line (six hertz each way) at 2.1 to 3.4 kHz against all it
/// has from 150 to 1200 (dB). Up high such a line was as loud as the guitar: "a
/// dentist's drill".
fn drill(patch: dsp::GuitarPatch, pitch: f32) -> f32 {
    let patch = dsp::GuitarPatch {
        double: 0.0,
        contact: 0.003,
        ..patch
    };
    let song = solo(Guitar::with(patch).tuned(26.0), |s, g| {
        for k in 0..40 {
            let pick = Pick::at(pitch).touch(dsp::Touch::Tremolo);
            s.note(g, note(k as u32 + 1, 3_600 * k, 3_600, pick).velocity(0.8));
        }
    });
    let x = side(&play(&song, 3 * SECOND), SECOND / 2, 3 * SECOND);
    let lines: Vec<(f32, f32)> = (0..108)
        .map(|k| 2_103.0 + 12.0 * k as f32)
        .map(|f| (f - 6.0, f + 6.0))
        .collect();
    let of = |over: &[(f32, f32)]| dsp::measure::band_power(&x, RATE as f32, 32_768, 8_192, over);
    let line = of(&lines).into_iter().fold(0.0f32, f32::max);
    10.0 * (line / of(&[(150.0, 1_200.0)])[0].max(1e-20)).log10()
}

/// The patch with a pickup and a pick that go along with the fretting finger, and
/// a cab that has nothing to give back: every guitar as it was until 27 December
/// 2026.
fn as_it_was(patch: dsp::GuitarPatch) -> dsp::GuitarPatch {
    let voicing = patch.voicing.map(|v| dsp::Voicing { body: 0.0, ..v });
    dsp::GuitarPatch {
        stays: false,
        voicing,
        ..patch
    }
}

/// A high tune is less of a drill on every amp, from B3 to G5, than when the
/// pickup went along with the finger ([`as_it_was`]), over the notes together.
/// Each note's line is printed.
#[test]
fn a_high_tune_is_no_drill_on_any_amp() {
    let rows: Vec<_> = guitar::PRESETS
        .iter()
        .filter(|p| {
            p.patch.voicing.is_some() && p.kind != crate::instruments::Kind::Bass && !p.patch.single
        })
        .collect();
    let said: Vec<(String, f32)> = std::thread::scope(|all| {
        let asked: Vec<_> = rows
            .iter()
            .map(|p| {
                all.spawn(move || {
                    let notes = [59.0, 62.0, 64.0, 67.0, 71.0, 74.0, 79.0];
                    let each = notes.map(|n| (drill(p.patch, n), drill(as_it_was(p.patch), n)));
                    let mean = |of: fn(&(f32, f32)) -> f32| each.iter().map(of).sum::<f32>() / 7.0;
                    let worst = each.iter().map(|e| e.0).fold(f32::MIN, f32::max);
                    let less = mean(|e| e.1) - mean(|e| e.0);
                    (
                        format!(
                            "{}: {each:.1?}, at the worst {worst:.1}, {less:.1} dB less",
                            p.name
                        ),
                        less,
                    )
                })
            })
            .collect();
        asked.into_iter().map(|row| row.join().unwrap()).collect()
    });
    said.iter().for_each(|(row, _)| println!("{row}"));
    // (How far under is far enough is a listener's to say, of whole songs: here
    // each only has to be under what it was.)
    let wrong: Vec<&String> = said
        .iter()
        .filter(|(_, less)| *less <= 0.0)
        .map(|s| &s.0)
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// How evenly a hand goes: eighths around A2, down and up by turns, on a guitar's
/// left side out of its amp: how far (dB, a standard deviation) the notes' levels
/// are from each other. `before`: what is done to the strings' sound on its way
/// into the amp.
fn limp(patch: dsp::GuitarPatch, before: &mut dyn FnMut(f32) -> f32) -> f32 {
    const NOTES: [f32; 29] = [
        45.0, 45.0, 45.0, 45.0, 48.0, 45.0, 43.0, 45.0, 45.0, 45.0, 47.0, 45.0, 45.0, 43.0, 45.0,
        45.0, 45.0, 45.0, 45.0, 45.0, 50.0, 48.0, 47.0, 45.0, 45.0, 45.0, 43.0, 43.0, 45.0,
    ];
    let patch = dsp::GuitarPatch {
        double: 0.0,
        ..patch
    };
    let mut guitar = dsp::Guitar::for_node(RATE as f32, patch, dsp::hz(26.0), 11, 8);
    let mut amp = dsp::guitar::rig(RATE as f32, patch.voicing.unwrap());
    let eighth = RATE as usize / 4;
    let levels = NOTES.iter().enumerate().map(|(k, note)| {
        let touch = if k % 2 == 1 {
            dsp::Touch::Up
        } else {
            dsp::Touch::Picked
        };
        guitar.release(k as u64);
        guitar.start(
            k as u64 + 1,
            touch,
            (dsp::hz(*note), 0.85),
            eighth as u64,
            false,
            0,
        );
        let x: Vec<f32> = (0..eighth)
            .map(|_| dsp::Part::run(&mut amp, before(guitar.run_takes()[0])))
            .collect();
        20.0 * rms(&x[RATE as usize * 3 / 100..RATE as usize * 24 / 100]).log10()
    });
    let levels: Vec<f32> = levels.collect();
    let mean = levels.iter().sum::<f32>() / levels.len() as f32;
    (levels.iter().map(|l| (l - mean).powi(2)).sum::<f32>() / levels.len() as f32).sqrt()
}

/// No hand limps: on the two amps with the least gain, where it did, a riff
/// picked down and up goes as evenly as it went before the pickup stood still (a
/// tenth of a dB is nobody's to hear). What limped, and he heard it at once, is
/// caught: the same strings with 240 Hz cut and 700 pushed on the way into the
/// amp.
#[test]
fn no_hand_limps() {
    for preset in [guitar::GUITAR, guitar::EIGHT_STRING] {
        let plain = &mut |x: f32| x;
        let (now, was) = (
            limp(preset.patch, plain),
            limp(as_it_was(preset.patch), plain),
        );
        let rate = RATE as f32;
        let mut bells = [(240.0, 0.7, -3.0), (700.0, 0.8, 6.0)].map(|(hz, q, db)| {
            let mut bell = dsp::Biquad::new(dsp::Mode::Peak, rate);
            dsp::Part::set(&mut bell, &[hz, q, db]);
            bell
        });
        let straight = as_it_was(preset.patch).voicing;
        let heard = dsp::GuitarPatch {
            voicing: straight,
            ..preset.patch
        };
        let limps = limp(heard, &mut |x| {
            0.631 * bells.iter_mut().fold(x, |x, bell| dsp::Part::run(bell, x))
        });
        println!(
            "{}: {now:.2} dB from note to note, was {was:.2}, limping {limps:.2}",
            preset.name
        );
        assert!(now <= was + 0.1, "{}: {now} dB, was {was}", preset.name);
        assert!(
            limps > was + 0.1,
            "{}: the limp is not caught: {limps}, {was}",
            preset.name
        );
    }
}

/// A bass that says it is heard on small speakers (speakers that play
/// nothing under 200 Hz) is, where it is written: on every note from a low
/// D (MIDI 26, 37 Hz; the bass guitar from its low E) up to 40, the subs
/// and the bass guitar keep at least a thirtieth of their power (-15 dB)
/// above 200 Hz. And heavy is the weight low with the pick on top: thall's
/// chugs on a low string have more in 60 to 250 Hz than in any band above,
/// the pick's band (1 to 5 kHz) within 6 dB of that, and next to nothing
/// under 60 Hz (the bass's).
#[test]
fn the_low_end_is_heard_where_it_is_written() {
    let above = |name: &str, note: i32, x: &[f32]| {
        let p = bands(x, &[(200.0, 4_000.0), (20.0, 20_000.0)]);
        assert!(
            p[0] > p[1] - 15.0,
            "{name} on {note}: {} dB of it above 200 Hz",
            p[0] - p[1]
        );
    };
    for name in ["sub", "subbass"] {
        let row = crate::instruments::node::WaveSynth::named(name).unwrap();
        for n in 26..=40 {
            let hit = row.hits(n as f32)[0].1;
            above(name, n, &heard(&row, &[(0, 24_000, hit, 0.9)], SECOND / 2));
        }
    }
    let bassgtr = Guitar::with(guitar::BASSGTR.patch);
    for n in 28..=40 {
        above(
            "bassgtr",
            n,
            &guitar_playing(bassgtr, &[(0, 24_000, n as f32, 0.9)], SECOND / 2),
        );
    }

    let thall = Guitar::with(guitar::THALL.patch);
    for low in [28.0, 30.0, 32.0] {
        let chugs: Vec<_> = (0..12).map(|k| (k * 7_200, 4_320, low, 0.9)).collect();
        let x = guitar_playing(thall, &chugs, 2 * SECOND);
        let db = bands(
            &x,
            &[
                (20.0, 60.0),
                (60.0, 250.0),
                (250.0, 1_000.0),
                (1_000.0, 5_000.0),
            ],
        );
        let said = format!("thall on {low}: {db:?}");
        assert!(db[1] > db[2] && db[1] > db[3], "{said}");
        assert!(db[3] > db[1] - 6.0, "{said}");
        assert!(db[0] < db[1] - 12.0, "{said}");
    }
}

/// A drum heard as a drum, on every kit that has it: a kick's weight is its
/// lowest band (30 to 150 Hz) over its first 0.3 s, and its beater is heard
/// (over 2.5 kHz, its first 15 ms hold at least a thousandth (-30 dB) of
/// what its weight does then); a snare is a body (150 to 400 Hz) and wires
/// (2.5 to 10 kHz), neither 20 dB under the other; a closed hat is its top
/// (5 to 16 kHz over any band under it). And on the modelled kits a closed
/// hat struck softly damps an open one ringing, and a kick the kick before
/// it: under half what it rings with nothing struck.
#[test]
fn the_drums_are_heard_as_drums() {
    const WEIGHT: [(f32, f32); 4] = [
        (30.0, 150.0),
        (150.0, 600.0),
        (600.0, 2_500.0),
        (2_500.0, 10_000.0),
    ];
    let kick = |name: &str, x: &[f32]| {
        let db = bands(span(x, 0, SECOND * 3 / 10), &WEIGHT);
        assert!(
            db[0] > db[1] && db[0] > db[2] && db[0] > db[3],
            "{name}'s kick: {db:?}"
        );
        let first = span(x, 0, SECOND * 15 / 1000);
        let click = bands(first, &[(30.0, 150.0), (2_500.0, 16_000.0)]);
        assert!(click[1] > click[0] - 30.0, "{name}'s beater: {click:?}");
    };
    let snare = |name: &str, x: &[f32]| {
        let db = bands(
            span(x, 0, SECOND / 4),
            &[(150.0, 400.0), (2_500.0, 10_000.0)],
        );
        assert!((db[0] - db[1]).abs() < 20.0, "{name}'s snare: {db:?}");
    };
    let hat = |name: &str, x: &[f32]| {
        let db = bands(
            span(x, 0, SECOND / 10),
            &[
                (30.0, 600.0),
                (600.0, 2_500.0),
                (2_500.0, 5_000.0),
                (5_000.0, 16_000.0),
            ],
        );
        assert!(
            db[3] > db[0] && db[3] > db[1] && db[3] > db[2],
            "{name}'s hat: {db:?}"
        );
    };
    let mut heard_kicks = 0;
    // The storm kits.
    for p in crate::instruments::node::kit::PRESETS {
        let k = crate::instruments::node::Kit::new(*p);
        let one = |d: Drum| {
            let song = solo(k, |s, n| {
                s.note(n, note(1, 0, 4_800, Stroke::of(d)).velocity(0.9))
            });
            side(&play(&song, SECOND / 2), 0, SECOND / 2)
        };
        kick(p.name, &one(Drum::Kick));
        snare(p.name, &one(Drum::Snare));
        hat(p.name, &one(Drum::Hat));
        heard_kicks += 1;
    }
    // The modelled kits and drums, and the drum machine: each piece it has.
    let mut choked = 0;
    let mut each = |name: &str, chokes: bool, strike: &Strike<'_>| {
        let one = |w: &str| strike(w, &[(0, w, 0.9)]);
        if let Some(x) = one("kick") {
            kick(name, &x);
            heard_kicks += 1;
        }
        if let Some(x) = one("snare") {
            snare(name, &x);
        }
        if let Some(x) = one("hat") {
            hat(name, &x);
        }
        // A ringing piece damped by a soft stroke after it: what it rings
        // from 40 to 140 ms after, struck and not.
        let damped: &[(&str, &str)] = match chokes {
            true => &[("open hat", "hat"), ("kick", "kick")],
            false => &[],
        };
        for (ring, damp) in damped {
            let rung = |choke: bool| {
                let strokes: &[(i64, &str, f32)] = match choke {
                    true => &[(0, ring, 1.0), (1_920, damp, 0.05)],
                    false => &[(0, ring, 1.0)],
                };
                let x = strike(ring, strokes)?;
                let from = 1_920 + SECOND * 4 / 100;
                Some(rms(span(&x, from, from + SECOND / 10)))
            };
            if let (Some(open), Some(shut)) = (rung(false), rung(true)) {
                assert!(open > 1e-4, "{name}'s {ring} does not ring ({open})");
                assert!(
                    shut < 0.5 * open,
                    "{name}: {ring} {shut} after a {damp}, {open} without"
                );
                choked += 1;
            }
        }
    };
    let kits: Vec<_> = crate::instruments::node::ModelKit::all();
    for k in &kits {
        each(k.name, true, &|_, strokes| {
            let hits: Option<Vec<_>> = strokes
                .iter()
                .map(|(at, w, v)| hit_named(k, w).map(|h| (*at, 4_800, h, *v)))
                .collect();
            hits.map(|h| heard(k, &h, SECOND / 2))
        });
    }
    let m = crate::instruments::node::Machine::named("drum machine").unwrap();
    each("drum machine", false, &|_, strokes| {
        let hits: Option<Vec<_>> = strokes
            .iter()
            .map(|(at, w, v)| hit_named(&m, w).map(|h| (*at, 4_800, h, *v)))
            .collect();
        hits.map(|h| heard(&m, &h, SECOND / 2))
    });
    // (The storm kits, the drum machine and the modelled kits that have a
    // kick; the chokes of every modelled kit with an open hat or a kick.)
    assert!(heard_kicks >= 8, "{heard_kicks} kicks heard");
    assert!(choked >= 8, "{choked} chokes heard");
}

/// Struck once and bent down an octave ([`pitched_rows_are_heard_as_said`]).
fn dives<F: Listed>(row: F, name: &str) {
    let pitch = F::PORTS.iter().position(|p| p.name == "PITCH").unwrap() as u16;
    let tone = row.hits(45.0)[0].1;
    let mut b = Bench::new(row.clone(), 1, vec![tone]).at(0, Ev::On(1, 0, 0.9, 48_000));
    let (half, slide) = (SECOND / 2, SECOND / 8);
    for k in 0..=slide / Q {
        let at = (half + k * Q) as u64;
        b.notes
            .push((1, pitch, -12.0 * (k * Q) as f32 / slide as f32, at));
    }
    let x = side(&b.hear(SECOND, false).out, 0, SECOND);
    let window = SECOND / 50;
    let before = rms(&x[half - window..half]);
    for w in 0..4 {
        let at = half + w * window;
        let now = rms(&x[at..at + window]);
        assert!(
            now <= 1.1 * before,
            "{name}: {now} after the bend, {before} before"
        );
    }
    // (Its octave and its note in the last third: the note's
    // fundamental, an octave down, is where its power is.)
    let f = dsp::hz(45.0);
    let octaves = |x: &[f32]| {
        let near = |h: f32| (h - 8.0, h + 8.0);
        let db = bands(&x[SECOND * 2 / 3..], &[near(0.5 * f), near(f)]);
        db[0] - db[1]
    };
    let held = Bench::new(row, 1, vec![tone]).at(0, Ev::On(1, 0, 0.9, 48_000));
    let held = side(&held.hear(SECOND, false).out, 0, SECOND);
    let (was, now) = (octaves(&held), octaves(&x));
    assert!(
        was < -12.0 && now > 0.0,
        "{name}: an octave under, {was} dB held, {now} dived"
    );
}

/// An 808 is struck, not blown up: each of them is within 10 ms as loud as
/// half of what it is 50 ms on (recorded machines peak in 1 to 20 ms), and
/// its attack has a knock over the note: what of it is over 1 kHz is loudest
/// in its first 10 ms.
#[test]
fn an_808_is_struck() {
    use crate::instruments::node::{Eights, eight};
    for row in eight::PRESETS {
        let tone = Eights::new(*row).hits(36.0)[0].1;
        let x = Bench::new(Eights::new(*row), 1, vec![tone])
            .at(0, Ev::On(1, 0, 1.0, 48_000))
            .hear(SECOND / 2, false)
            .out;
        let x = side(&x, 0, SECOND / 2);
        let top = |x: &[f32]| x.iter().fold(0.0f32, |t, v| t.max(v.abs()));
        let (soon, on) = (top(&x[..480]), top(&x[2_400..4_800]));
        assert!(soon >= 0.5 * on, "{}: {soon} in 10 ms, then {on}", row.name);
        let mut over = [dsp::Biquad::highpass(RATE as f32, 1_000.0, 0.7); 2];
        let knock: Vec<f32> = (x.iter())
            .map(|v| over.iter_mut().fold(*v, |y, f| dsp::Part::run(f, y)))
            .collect();
        let (first, after) = (top(&knock[..480]), top(&knock[2_400..]));
        assert!(
            first > after,
            "{}: a knock of {first}, {after} after",
            row.name
        );
    }
}

/// A pitched row is what it promises its listener:
/// - the 808 and the reese dive an octave with one attack: struck once and
///   bent down 12 semitones, no 20 ms of it after the bend is louder than a
///   tenth over the 20 ms before, and it ends an octave down (its power at
///   the octave under over its power at the note, where held it is 12 dB
///   under);
/// - the reese is wide above and one below: under 120 Hz its side is 20 dB
///   under its mid, over 400 Hz within 12 dB of it;
/// - the supersaw pad is wide: its ensemble swings its sides apart;
/// - a console's pulse is its duty: a square (50%) has no second harmonic
///   (25 dB under its first) and a third 6.5 to 12.5 dB under; a quarter
///   pulse a strong second (0.5 to 6 dB under) and no fourth; an eighth a
///   second and a fourth near its first (3 and 6.5 dB); its triangle no
///   second and a third 15 dB under;
/// - a guitarist's fingers: plucked by the bridge a nylon string is
///   brighter (over 2 kHz, against the whole) than over the fingerboard, and
///   struck harder, brighter (more of the nail).
#[test]
fn pitched_rows_are_heard_as_said() {
    // The dive.
    use crate::instruments::node::{Band, Eights, Lutes, struck::NYLON};
    dives(Eights::named("808 bass").unwrap(), "808 bass");
    dives(Band::named("reese bass").unwrap(), "reese bass");
    // The reese's width.
    let reese = crate::instruments::node::Band::named("reese bass").unwrap();
    let tone = reese.hits(33.0)[0].1;
    let song = solo(reese, |s, n| s.note(n, note(1, 0, 48_000, tone)));
    let (mid, wide) = mid_side(&play(&song, SECOND), SECOND / 4, SECOND);
    let low = [(20.0, 120.0)];
    let high = [(400.0, 4_000.0)];
    let (m, s) = (bands(&mid, &low)[0], bands(&wide, &low)[0]);
    assert!(s < m - 20.0, "the reese under 120 Hz: mid {m}, side {s}");
    let (m, s) = (bands(&mid, &high)[0], bands(&wide, &high)[0]);
    assert!(s > m - 12.0, "the reese over 400 Hz: mid {m}, side {s}");
    // The supersaw pad through its string machine's ensemble: its sides
    // swung apart (their correlation under 0.3).
    let pad =
        crate::instruments::node::Supersaws::new(crate::instruments::node::band::SUPERSAW_PAD);
    let tone = pad.hits(57.0)[0].1;
    let x = play(
        &solo(pad, |s, n| s.note(n, note(1, 0, 96_000, tone))),
        2 * SECOND,
    );
    let (l, r): (Vec<f32>, Vec<f32>) = (x.as_chunks::<2>().0.iter())
        .skip(SECOND / 2)
        .map(|[l, r]| (*l, *r))
        .unzip();
    let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
    let together = dot(&l, &r) / (dot(&l, &l) * dot(&r, &r)).sqrt().max(1e-12);
    assert!(
        together < 0.3,
        "the supersaw pad's sides correlate {together}"
    );
    // The console: its pulses at A4 and its triangle at A2, held steady
    // (before the vibrato), each harmonic against the fundamental.
    let console = |row: &str, stroke: &str, pitch: f32, (from, to): (f32, f32)| {
        let chip = crate::instruments::node::Chip::named(row).unwrap();
        let hit = (chip.hits(pitch).into_iter().find(|(n, _)| *n == stroke))
            .unwrap_or_else(|| panic!("{row}: no {stroke}"))
            .1;
        let x = heard(&chip, &[(0, 24_000, hit, 0.75)], SECOND / 2);
        let x = &x[(from * RATE as f32) as usize..(to * RATE as f32) as usize];
        let f = dsp::hz(pitch);
        let at = |n: f32| harmonic(x, n * f);
        [2.0, 3.0, 4.0].map(|n| at(n) - at(1.0))
    };
    let [second, third, _] = console("chip pulse", "pulse 50", 69.0, (0.02, 0.14));
    assert!(
        second < -25.0 && (-12.5..=-6.5).contains(&third),
        "a square: second {second}, third {third}"
    );
    let [second, _, fourth] = console("chip pulse", "pulse 25", 69.0, (0.02, 0.14));
    assert!(
        (-6.0..=-0.5).contains(&second) && fourth < -25.0,
        "a quarter pulse: second {second}, fourth {fourth}"
    );
    let [second, _, fourth] = console("chip pulse", "pulse 12", 69.0, (0.02, 0.14));
    assert!(
        second > -3.0 && fourth > -6.5,
        "an eighth pulse: second {second}, fourth {fourth}"
    );
    let [second, third, _] = console("triangle bass", "triangle", 45.0, (0.05, 0.30));
    assert!(
        second < -25.0 && third < -15.0,
        "a triangle: second {second}, third {third}"
    );
    // The fingers.
    let nylon = Lutes::new(NYLON);
    let bright = |hit: &str, v: f32| {
        let hit = hit_named(&nylon, hit).unwrap();
        let x = heard(&nylon, &[(0, 24_000, hit, v)], SECOND / 2);
        let db = bands(&x, &[(2_000.0, 10_000.0), (20.0, 20_000.0)]);
        db[0] - db[1]
    };
    let (tasto, ponticello) = (bright("tasto", 0.7), bright("ponticello", 0.7));
    assert!(
        ponticello > tasto + 3.0,
        "by the bridge {ponticello}, over the board {tasto}"
    );
    let (soft, hard) = (bright("note", 0.2), bright("note", 1.0));
    assert!(hard > soft + 1.0, "struck hard {hard}, soft {soft}");
}

/// The sharpest corner in it: how far a sample is from the line through its
/// neighbours.
fn corner(x: &[f32]) -> f32 {
    let of = |w: &[f32]| match w {
        [a, b, c] => (a - 2.0 * b + c).abs(),
        _ => 0.0,
    };
    x.windows(3).map(of).fold(0.0, f32::max)
}

/// How sharp a corner a note makes that takes the voice of one still sounding,
/// against the sharpest either has by itself there; and how sharp where the old
/// one is cut off instead, as all of these did it once.
fn taken<K: Kind<Hit = Tone> + Clone>(recipe: K, pitch: f32) -> (f32, f32) {
    let sung = |notes: &[(i64, i64, f32)]| {
        let song = solo(recipe.clone(), |s, n| {
            for (id, (from, len, pitch)) in (1..).zip(notes) {
                s.note(n, note(id, *from, *len, Tone::at(*pitch)));
            }
        });
        side(&play(&song, 24_000), 0, 24_000)
    };
    let (mut by, mut cut) = (0.0f32, 0.0f32);
    // (Where a wave is when it is cut is chance: it is asked at many places.)
    for k in 0..8 {
        let at = 12_000 + 157 * k;
        let first = sung(&[(0, 20_000, pitch)]);
        let second = sung(&[(at, 6_000, pitch + 7.0)]);
        let both = sung(&[(0, at, pitch), (at, 6_000, pitch + 7.0)]);
        let at = at as usize;
        let near = |x: &[f32]| corner(x.get(at - 480..at + 480).unwrap());
        let spliced = [first.get(..at).unwrap(), second.get(at..).unwrap()].concat();
        let own = near(&first).max(near(&second)).max(1e-6);
        by = by.max(near(&both) / own);
        cut = cut.max(near(&spliced) / own);
    }
    (by, cut)
}

/// A note that takes the one voice of a bass or a lead does not click: the note
/// before goes in a few milliseconds, and is not cut off.
#[test]
fn a_note_that_takes_a_voice_does_not_click() {
    use crate::instruments::node::{AcidSynth, FmSynth, Hands, WaveSynth, synth};
    use crate::instruments::played::Played;
    let mut all: Vec<(&str, (f32, f32))> = Vec::new();
    for p in synth::FM_PRESETS.iter().filter(|p| p.mono) {
        let pitch = if p.kind == crate::instruments::Kind::Bass {
            38.0
        } else {
            62.0
        };
        all.push((p.name, taken(FmSynth::new(*p), pitch)));
    }
    for p in synth::WAVE_PRESETS.iter().filter(|p| p.mono) {
        all.push((p.name, taken(WaveSynth::new(*p), 38.0)));
    }
    for p in synth::ACID_PRESETS {
        all.push((p.name, taken(AcidSynth::new(*p), 38.0)));
    }
    all.push(("fm bass", taken(Hands::new(Played::FmBass), 38.0)));
    for (name, (by, cut)) in &all {
        println!("{name}: {by:.2} times its own sharpest corner; cut off, {cut:.2}");
    }
    let clicks: Vec<_> = all.iter().filter(|(_, (by, _))| *by > 1.3).collect();
    assert!(clicks.is_empty(), "{clicks:?}");
    for name in ["bass", "upright", "sub", "subbass", "harmonica", "fm bass"] {
        let (_, (_, cut)) = all.iter().find(|(n, _)| *n == name).unwrap();
        assert!(*cut > 2.0, "{name}: cut off, it is not found: {cut:.2}");
    }
}

/// Every word a struck synth has is heard, from one end or the other, is a sound
/// at both, no more than twice as loud as its own and no less than a third of it;
/// and one it has not changes nothing.
#[test]
fn a_struck_synth_is_what_it_is_turned_to() {
    use crate::instruments::Model;
    use crate::instruments::node::{Modelled, Sounded};
    let mut wrong = Vec::new();
    for model in [
        Model::Reese,
        Model::Acid,
        Model::Stab,
        Model::Lead,
        Model::Sub,
        Model::Sitar,
    ] {
        let row = Modelled::new(model);
        let pitch = if model == Model::Lead || model == Model::Stab {
            62.0
        } else {
            38.0
        };
        let sung = |port: Option<(u16, f32)>| {
            let song = solo(row, |s, n| {
                if let Some((i, x)) = port {
                    s.bind(
                        n,
                        crate::song::Port::<Modelled, crate::song::Ratio>::new(i),
                        Curve::constant(x),
                    );
                }
                s.note(n, note(1, 0, 24_000, Sounded { pitch, stroke: 0 }));
            });
            side(&play(&song, 40_000), 0, 40_000)
        };
        let own = sung(None);
        let loud = |x: &[f32]| (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt();
        for (i, p) in Modelled::PORTS.iter().enumerate().skip(3) {
            let ends = [p.least, p.hi].map(|x| sung(Some((i as u16, x))));
            let by = (ends.iter())
                .map(|e| loud(&diff(e, &own)) / loud(&own))
                .fold(0.0f32, f32::max);
            let name = format!("{} {}", row.model.name(), p.word);
            println!(
                "{name}: {by:.3} of itself, {:.2} and {:.2} as loud",
                loud(&ends[0]) / loud(&own),
                loud(&ends[1]) / loud(&own)
            );
            if (by > 0.01) != row.turns(p.word) {
                wrong.push(format!("{name}: changed by {by:.4}"));
            }
            for e in &ends {
                let l = loud(e) / loud(&own);
                if !(0.33..=2.0).contains(&l) {
                    wrong.push(format!("{name}: {l:.2} times as loud"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A kit whose kick is a beater's click says so: from 1.5 to 8 kHz it is less than
/// 18 dB under its weight.
#[test]
fn a_kick_that_clicks_says_so() {
    let mut wrong = Vec::new();
    for p in crate::instruments::node::kit::PRESETS {
        let song = solo(crate::instruments::node::Kit::new(*p), |s, n| {
            s.note(n, note(1, 0, 4_800, Stroke::of(Drum::Kick)).velocity(0.9))
        });
        let x = side(&play(&song, SECOND / 2), 0, SECOND / 2);
        let db = bands(&x, &[(30.0, 120.0), (1_500.0, 8_000.0)]);
        let under = db[0] - db[1];
        println!("{}: {under:.1} dB under, says {}", p.name, p.clicks());
        if (under < 18.0) != p.clicks() {
            wrong.push(format!("{}: {under:.1} dB under its weight", p.name));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A filter that follows its note all the way is where the note takes it, to the bit,
/// and every wavetable row's own does; one that follows a quarter of the way goes up
/// half an octave where the note goes up two.
#[test]
fn a_filter_follows_as_far_as_it_says() {
    use crate::instruments::rack::wavetable::{ANCHOR, lean};
    for pitch in 0..=127 {
        let all_the_way = lean(dsp::hz(pitch as f32), 1.0);
        assert_eq!(all_the_way.to_bits(), 1f32.to_bits(), "at {pitch}");
    }
    for row in crate::instruments::node::synth::WAVE_PRESETS {
        assert_eq!(row.sound.follow, 1.0, "{}", row.name);
    }
    let up = |follow: f32| (4.0 * lean(4.0 * ANCHOR, follow) / lean(ANCHOR, follow)).log2();
    assert!((up(1.0) - 2.0).abs() < 1e-4, "{}", up(1.0));
    assert!((up(0.25) - 0.5).abs() < 1e-4, "{}", up(0.25));
    assert!(up(0.0).abs() < 1e-4, "{}", up(0.0));
}
