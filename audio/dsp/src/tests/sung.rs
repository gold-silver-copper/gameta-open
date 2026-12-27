//! Sung voices: what the module's words promise of folds, a tract and a
//! choir.

use super::*;
use crate::measure::amp_db;
use crate::sung::{Led, Manner, Shade};
use crate::*;

const R: f32 = 44_100.0;
const CHOIRS: [Choir; 3] = [Choir::CHOIR, Choir::PADS, Choir::CHANT];
const VOWELS: [Vowel; 4] = [Vowel::Aah, Vowel::Ooh, Vowel::Eeh, Vowel::Oh];

/// One singer of `choir`'s: what a choir is made of, heard alone.
fn alone(choir: Choir) -> Choir {
    Choir {
        singers: 1,
        ..choir
    }
}

fn note(choir: Choir, sing: Sing, note: f32, vel: f32, held: f32, seconds: f32) -> Vec<f32> {
    let mut singers = Singers::new(R, choir, 7);
    singers.play(sing, hz(note), vel, (held * R) as u64);
    take((seconds * R) as usize, || singers.run())
}

/// The same choir on `vowel`.
fn vowelled(vowel: Vowel, choir: Choir) -> Choir {
    Choir { vowel, ..choir }
}

/// `seconds` of a note begun on "aah" and turned to "ooh" half way
/// through, as a page's `vowel` asks it.
fn turned(choir: Choir, note: f32, seconds: f32) -> Vec<f32> {
    let mut singers = Singers::new(R, choir, 1);
    let to = |vowel: f32| Shade {
        vowel,
        ..Shade::OWN
    };
    singers.play_owned(
        Sing::Note,
        (hz(note), 0.7),
        ((seconds * R) as u64, 0),
        Some(1),
        to(0.0),
        Led::OWN,
    );
    let half = (0.5 * seconds * R) as usize;
    let mut x = take(half, || singers.run());
    x.extend(take(half, || {
        singers.express_owner(1, to(2.0));
        singers.run()
    }));
    x
}

use super::span;

use super::span_level as level;

/// The formants of a ringing tract: the peaks of its spectrum from 150
/// Hz to 4 kHz, lowest first.
fn formants(rate: f32, ring: &[f32]) -> Vec<f32> {
    let amps: Vec<f32> = (7..200)
        .map(|k| tone(ring, rate, k as f32 * 20.0))
        .collect();
    let mut peaks = Vec::new();
    for k in 1..amps.len() - 1 {
        if amps[k] > amps[k - 1] && amps[k] >= amps[k + 1] {
            peaks.push((k + 7) as f32 * 20.0);
        }
    }
    peaks
}

/// Where the middle of a note's power lies (Hz), over its harmonics up
/// to 8 kHz.
fn bright(x: &[f32], f: f32) -> f32 {
    centroid(x, R, f)
}

/// How far under a note's harmonics what lies between them is (dB):
/// the breath in it.
fn clean(x: &[f32], f: f32) -> f32 {
    let top = ((6000.0 / f) as usize).min(40);
    let tones: f32 = (1..=top).map(|k| tone(x, R, f * k as f32).powi(2)).sum();
    let between: f32 = (1..=top)
        .map(|k| tone(x, R, f * (k as f32 + 0.5)).powi(2))
        .sum();
    10.0 * (tones / between.max(1e-20)).log10()
}

/// Where a note near `f` is (Hz): the middle of the power within
/// `wide` of `f` either way, as a share of it. (A sung note's vibrato
/// puts lines beside the note as strong as the note's own, evenly on
/// both sides: their middle is the note.)
fn sits(x: &[f32], f: f32, wide: f32) -> f32 {
    sits_at(x, R, f, wide)
}

fn sits_at(x: &[f32], rate: f32, f: f32, wide: f32) -> f32 {
    middle(x, rate, f, wide)
}

/// The breath in a note, against the note (dB): the same note sung
/// twice with another seed differs by its breath's hiss and nothing
/// else.
fn breath(choir: Choir, n: f32, vel: f32) -> f32 {
    let sung = |seed: u32| {
        let mut singers = Singers::new(R, choir, 7);
        singers.breathes(seed);
        singers.play(Sing::Note, hz(n), vel, (3.0 * R) as u64);
        take((3.0 * R) as usize, || singers.run())
    };
    let (a, b) = (sung(7), sung(8));
    let hiss: Vec<f32> = a.iter().zip(&b).map(|(a, b)| (a - b) * 0.707).collect();
    amp_db(rms(span(&hiss, 1.0, 3.0))) - amp_db(rms(span(&a, 1.0, 3.0)))
}

/// The first two formants a vowel has in a man's tract of 19.5 cm
/// (after Peterson and Barney; "eeh" between their "heed" and "head").
fn textbook(vowel: Vowel) -> (f32, f32) {
    match vowel {
        Vowel::Aah => (730.0, 1090.0),
        Vowel::Ooh => (300.0, 870.0),
        Vowel::Eeh => (300.0, 1900.0),
        Vowel::Oh => (570.0, 840.0),
    }
}

/// Every singer of every part, on every vowel: its tract's first two
/// formants are the vowel's, as high again as its tract is shorter than
/// a man's, within a fifth (a singer's tract is its own); and no two
/// vowels are alike.
#[test]
fn a_vowel_is_its_formants_in_every_part() {
    for (name, choir) in [("choir", Choir::CHOIR), ("chant", Choir::CHANT)] {
        the_formants_of(name, choir);
    }
}

/// (Printed too: `cargo test -p dsp --release a_vowel_is -- --nocapture`
/// lists every singer's formants beside the textbook's.)
fn the_formants_of(name: &str, choir: Choir) {
    let singers = Singers::new(R, choir, 1);
    let parts = choir.parts();
    for (p, part) in parts.iter().enumerate() {
        for singer in 0..3 {
            let mut all = Vec::new();
            for vowel in VOWELS {
                let (rate, ring) = singers.rings(p, singer, vowel, 4096);
                let found = formants(rate, &ring);
                let (f1, f2) = (found[0], found[1]);
                let scale = 0.195 / part.long;
                let (want1, want2) = textbook(vowel);
                println!(
                    "formants: {name} part {p} singer {singer} {vowel:?}: {f1:.0} and {f2:.0} Hz (textbook for its tract {:.0} and {:.0})",
                    want1 * scale,
                    want2 * scale
                );
                let off = |got: f32, want: f32| (got / (want * scale) - 1.0).abs();
                assert!(
                    off(f1, want1) < 0.2 && off(f2, want2) < 0.2,
                    "part {p}, singer {singer}, {vowel:?}: {f1} and {f2} Hz for {} and {}",
                    want1 * scale,
                    want2 * scale
                );
                all.push((f1, f2));
            }
            for (k, a) in all.iter().enumerate() {
                for b in &all[k + 1..] {
                    let apart = (a.0 / b.0).ln().abs().max((a.1 / b.1).ln().abs());
                    assert!(apart > 0.15, "part {p}, singer {singer}: {a:?} and {b:?}");
                }
            }
        }
    }
    // No two singers of a part have the same tract: of any two of the
    // three, some formant differs by a fiftieth or more; and a singer
    // is always the same singer.
    for p in 0..parts.len() {
        let of = |singer: usize| {
            let (rate, ring) = singers.rings(p, singer, Vowel::Aah, 4096);
            formants(rate, &ring)
        };
        let (a, b, c) = (of(0), of(1), of(2));
        let differ =
            |x: &[f32], y: &[f32]| x.iter().zip(y).any(|(x, y)| (x / y - 1.0).abs() > 0.02);
        assert!(
            differ(&a, &b) && differ(&b, &c) && differ(&a, &c),
            "part {p}: {a:?} {b:?} {c:?}"
        );
        assert_eq!(a, of(0));
    }
}

/// The formants are the tract's, not the note's: sung on three pitches
/// a fourth and an octave apart, an "aah" has its strongest harmonic
/// from 450 Hz to 1 kHz within a harmonic of the tract's first formant
/// each time.
#[test]
fn the_formants_stay_where_they_are_as_the_pitch_changes() {
    let choir = alone(Choir::CHANT);
    let singers = Singers::new(R, choir, 1);
    let (rate, ring) = singers.rings(0, 0, Vowel::Aah, 4096);
    let f1 = formants(rate, &ring)[0];
    for n in [45.0, 50.0, 57.0] {
        let x = note(vowelled(Vowel::Aah, choir), Sing::Note, n, 0.8, 4.0, 4.0);
        let s = span(&x, 1.0, 4.0);
        let f = hz(n);
        let top = (1000.0 / f) as usize;
        // (A harmonic's strength: its power within a quarter tone of
        // it, where its vibrato spreads it; at one line alone a
        // vibrato may leave next to nothing.)
        let around = |h: f32| {
            let lines = (-8..=8).map(|m| h * (1.0 + 0.03 * m as f32 / 8.0));
            lines.map(|line| tone(s, R, line).powi(2)).sum::<f32>()
        };
        let strongest = ((450.0 / f).ceil() as usize..=top)
            .map(|k| (k as f32 * f, around(k as f32 * f)))
            .fold(
                (0.0, 0.0),
                |best, now| if now.1 > best.1 { now } else { best },
            );
        assert!(
            (strongest.0 - f1).abs() <= f,
            "note {n}: strongest at {} Hz, the formant at {f1}",
            strongest.0
        );
    }
}

/// A vowel changed within a note is the tract moving: from "aah" to
/// "ooh" the note's brightness falls from the one's to the other's
/// through what lies between, with no jump (read every 20 ms: no step
/// is more than half of the whole way).
#[test]
fn a_vowel_change_moves_the_formants_through_what_lies_between() {
    let choir = alone(Choir::CHANT);
    let (n, f) = (50.0, hz(50.0));
    let x = turned(choir, n, 2.0);
    let at = |t: f32| bright(span(&x, t, t + 0.04), f);
    let (aah, ooh) = (at(0.6), at(1.6));
    assert!(aah > 1.5 * ooh, "aah at {aah} Hz, ooh at {ooh}");
    let steps: Vec<f32> = (0..30).map(|k| at(0.9 + k as f32 * 0.02)).collect();
    let between = steps
        .iter()
        .filter(|b| **b < aah - 0.2 * (aah - ooh) && **b > ooh + 0.2 * (aah - ooh));
    assert!(between.count() >= 2, "{steps:?}");
    for pair in steps.windows(2) {
        assert!((pair[0] - pair[1]).abs() < (aah - ooh) / 2.0, "{steps:?}");
    }
    // The first formant itself goes down through what lies between: on
    // a low note (harmonics 98 Hz apart) the strongest harmonic from
    // 200 Hz to 1 kHz is "aah"'s, then lower ones in turn, then
    // "ooh"'s, never back up by more than one and with two and more on
    // the way. (Two fixed sounds faded across have the one's strongest
    // or the other's and nothing between.)
    let low = hz(43.0);
    let x = turned(choir, 43.0, 2.0);
    let peak = |t: f32| {
        let s = span(&x, t, t + 0.04);
        let harmonics = (200.0 / low).ceil() as usize..=(1000.0 / low) as usize;
        let strongest = harmonics.map(|k| (k, tone(s, R, k as f32 * low)));
        strongest
            .fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a })
            .0
    };
    let (from, to) = (peak(0.6), peak(1.6));
    let way: Vec<usize> = (0..30).map(|k| peak(0.9 + k as f32 * 0.02)).collect();
    assert!(from >= to + 3, "the formant from harmonic {from} to {to}");
    let mut between: Vec<usize> = way
        .iter()
        .copied()
        .filter(|k| *k < from && *k > to)
        .collect();
    between.dedup();
    assert!(!between.is_empty(), "from {from} to {to} by {way:?}");
    for pair in way.windows(2) {
        assert!(pair[1] <= pair[0] + 1, "from {from} to {to} by {way:?}");
    }
    // And the vowels a choir is asked for are heard: an "aah" is
    // brighter than an "oh", an "oh" than an "ooh"; an "eeh" has more
    // around 2 kHz than an "ooh".
    let sung = |vowel: Vowel| note(vowelled(vowel, choir), Sing::Note, n, 0.7, 2.0, 2.0);
    let (a, o, u, e) = (
        sung(Vowel::Aah),
        sung(Vowel::Oh),
        sung(Vowel::Ooh),
        sung(Vowel::Eeh),
    );
    let b = |x: &[f32]| bright(span(x, 0.8, 2.0), f);
    assert!(
        b(&a) > b(&o) && b(&o) > b(&u),
        "{} {} {}",
        b(&a),
        b(&o),
        b(&u)
    );
    let high = |x: &[f32]| {
        (12..=16)
            .map(|k| tone(span(x, 0.8, 2.0), R, f * k as f32).powi(2))
            .sum::<f32>()
    };
    assert!(
        high(&e) > 10.0 * high(&u),
        "{} against {}",
        high(&e),
        high(&u)
    );
}

/// Louder is more pressed: louder, and brighter, strictly at each of
/// six steps; and softer is breathier: at the softest there is more
/// between the harmonics, against them, than at the hardest by 6 dB.
#[test]
fn louder_is_brighter_and_softer_is_breathier() {
    for (which, choir) in CHOIRS.iter().enumerate() {
        let one = alone(*choir);
        let (low, top) = one.range();
        for n in [low + 4.0, low + 12.0, top - 16.0, top - 6.0] {
            let f = hz(n);
            let steps = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0].map(|vel| {
                let x = note(one, Sing::Note, n, vel, 4.0, 4.0);
                let s = span(&x, 1.0, 4.0);
                (amp_db(rms(s)), bright(s, f))
            });
            for pair in steps.windows(2) {
                assert!(
                    pair[1].0 > pair[0].0 && pair[1].1 > pair[0].1,
                    "{which}: note {n}: (dB, brightness) {steps:?}"
                );
            }
            // (The breath against the note: 6 dB more of it sung at
            // the softest than at the hardest.)
            let (soft, hard) = (breath(one, n, 0.0), breath(one, n, 1.0));
            assert!(
                soft > hard + 6.0,
                "{which}: note {n}: breath {soft} dB soft, {hard} hard"
            );
        }
    }
}

/// Every note of every choir, sung by the part that has it: in tune
/// within 10 cents (read over three seconds, so that the vibrato's own
/// swing is beside the note and not on it; a singer is a few cents off
/// by its own make), and heard.
#[test]
fn every_note_is_in_tune_and_a_note_no_part_has_is_not_sung() {
    for (which, choir) in CHOIRS.iter().enumerate() {
        let (low, top) = choir.range();
        for n in (low as i32..=top as i32).step_by(3).map(|n| n as f32) {
            let x = note(*choir, Sing::Note, n, 0.6, 4.0, 4.0);
            let s = span(&x, 1.0, 4.0);
            let f = hz(n);
            let off = 1200.0 * (sits(s, f, 0.03) / f).log2();
            assert!(off.abs() < 10.0, "{which}: note {n} is {off} cents off");
            assert!(
                amp_db(rms(s)) > -60.0,
                "{which}: note {n} at {} dB",
                amp_db(rms(s))
            );
            let mean = s.iter().sum::<f32>() / s.len() as f32;
            assert!(mean.abs() < 1e-4, "{which}: note {n}: a mean of {mean}");
        }
        for out in [low - 1.0, top + 1.0] {
            assert!(
                note(*choir, Sing::Note, out, 0.6, 0.3, 0.3)
                    .iter()
                    .all(|y| *y == 0.0)
            );
        }
    }
    // The parts by range: a low note is the basses', a high one the
    // sopranos', and where two parts have a note it is the one it lies
    // nearer the middle of.
    let parts = |n: f32| Choir::CHOIR.part(n);
    assert_eq!(
        (
            parts(36.0),
            parts(45.0),
            parts(60.0),
            parts(66.0),
            parts(81.0)
        ),
        (Some(0), Some(0), Some(1), Some(2), Some(3))
    );
    assert_eq!(
        (parts(35.0), parts(82.0), Choir::CHANT.part(42.0)),
        (None, None, None)
    );
}

/// The pitch of a note of `f` as it goes, in cents from `f`: read over
/// 40 ms every 10 ms from `from` to `to`.
fn pitches(x: &[f32], f: f32, from: f32, to: f32) -> Vec<f32> {
    let count = ((to - from - 0.04) / 0.01) as usize;
    let at = |k: usize| span(x, from + k as f32 * 0.01, from + k as f32 * 0.01 + 0.04);
    (0..count)
        .map(|k| 1200.0 * (sits(at(k), f, 0.05) / f).log2())
        .collect()
}

/// Vibrato is the singer's: in a note's first fifth of a second its pitch
/// moves by less than half of what it will; then 4.3 to 6.6 times a second,
/// 15 to 130 cents either way (nineteen singers measured on a strong note,
/// VocalSet: 21 to 133, and 4.6 to 6.1 a second), as read over 40 ms at a
/// time, which reads a swing a few cents small. Singers of a part have each
/// their own rate.
#[test]
fn vibrato_is_the_singers_and_comes_once_a_note_is_held() {
    for (choir, n) in [
        (Choir::CHANT, 52.0),
        (Choir::CHOIR, 60.0),
        (Choir::CHOIR, 72.0),
    ] {
        // (All of his own vibrato, and none of his habit of coming to a
        // note from under it, which moves the pitch too.)
        let one = Choir {
            manner: Manner {
                scoop: 0.0,
                ..Manner::SOLO
            },
            ..alone(choir)
        };
        let x = note(one, Sing::Note, n, 0.7, 4.0, 4.0);
        let f = hz(n);
        let early = pitches(&x, f, 0.1, 0.22);
        let swing = |p: &[f32]| {
            p.iter().fold(f32::MIN, |a, b| a.max(*b)) - p.iter().fold(f32::MAX, |a, b| a.min(*b))
        };
        let held = pitches(&x, f, 1.5, 3.5);
        let depth = 0.5 * swing(&held);
        // (Under half the swing it will have.)
        assert!(
            swing(&early) < depth,
            "note {n}: {} cents in its first fifth of a second, {depth} either way later",
            swing(&early)
        );
        assert!(
            (15.0..130.0).contains(&depth),
            "note {n}: a vibrato of {depth} cents"
        );
        let mid = held.iter().sum::<f32>() / held.len() as f32;
        // (How often: the strongest turn of its pitch, which is read
        // a hundred times a second.)
        let swings: Vec<f32> = held.iter().map(|c| c - mid).collect();
        let rate = loudest(&swings, 100.0, 3.0, 9.0);
        assert!((4.3..6.6).contains(&rate), "note {n}: {rate} a second");
    }
    // The three singers of a part, each heard alone in the choir: no
    // two have the same rate (a thirtieth of a turn a second apart and
    // more, read over eight seconds), and they do not begin together (each
    // comes to within 20 dB of its level at its own moment, the first
    // and the last 4 ms apart and more).
    for (choir, n) in [
        (Choir::CHANT, 52.0),
        (Choir::CHOIR, 60.0),
        (Choir::CHOIR, 43.0),
    ] {
        let f = hz(n);
        let of = |j: usize| {
            let mut singers = Singers::new(R, choir, 7);
            singers.play(Sing::Note, f, 0.7, (10.0 * R) as u64);
            let _ = singers.run();
            singers.only(j);
            let x = take((10.0 * R) as usize, || singers.run());
            let held = pitches(&x, f, 1.5, 9.5);
            let mid = held.iter().sum::<f32>() / held.len() as f32;
            let swings: Vec<f32> = held.iter().map(|c| c - mid).collect();
            let level = level(&x, 1.0, 3.0);
            let begun = (0..400u32).find(|k| {
                let at = *k as f32 * 0.0005;
                self::level(&x, at, at + 0.005) > level - 20.0
            });
            (loudest(&swings, 100.0, 3.0, 9.0), begun.unwrap_or(0))
        };
        let (a, b, c) = (of(0), of(1), of(2));
        for (x, y) in [(a, b), (b, c), (a, c)] {
            assert!(
                (x.0 - y.0).abs() > 0.03,
                "note {n}: rates {a:?} {b:?} {c:?}"
            );
        }
        // (Two may come in as one; all three do not.)
        let begun = [a.1, b.1, c.1];
        let apart = begun.iter().max().unwrap() - begun.iter().min().unwrap();
        assert!(apart >= 8, "note {n}: begun {a:?} {b:?} {c:?}");
    }
}

/// A note begins with breath: its first 30 ms are under its held level
/// by 10 dB and more, and more noise than tone; then the folds catch
/// and a singer is within 6 dB of its level 0.2 s in. It ends with the breath running
/// out: 0.4 s after, it is 40 dB down. No two singers begin together.
#[test]
fn a_note_begins_with_breath_and_ends_with_it() {
    for (which, choir) in CHOIRS.iter().enumerate() {
        let (low, top) = choir.range();
        for n in [low + 5.0, top - 8.0] {
            let x = note(*choir, Sing::Note, n, 0.6, 1.5, 2.0);
            let held = level(&x, 0.6, 1.4);
            // (One singer: three so near one pitch may be against
            // each other for a moment as they begin.)
            let one = note(alone(*choir), Sing::Note, n, 0.6, 1.5, 2.0);
            let early = level(&one, 0.15, 0.25) - level(&one, 0.6, 1.4);
            assert!(early > -6.0, "{which}: {n}: {early} dB at 0.2 s");
            assert!(
                level(&x, 0.0, 0.03) < held - 10.0,
                "{which}: {n}: begins at {} of {held}",
                level(&x, 0.0, 0.03)
            );

            assert!(
                level(&x, 1.9, 2.0) < held - 40.0,
                "{which}: {n}: {} dB after",
                level(&x, 1.9, 2.0)
            );
        }
    }
    let one = alone(Choir::CHANT);
    let x = note(one, Sing::Note, 50.0, 0.4, 1.0, 1.0);
    let (breath, sung) = (
        clean(span(&x, 0.0, 0.04), hz(50.0)),
        clean(span(&x, 0.5, 1.0), hz(50.0)),
    );
    assert!(
        breath < sung - 10.0,
        "the first 40 ms {breath} dB clean, the note {sung}"
    );
}

/// A note sung legato is glided to: across the join the sound does not
/// dip (3 dB at the most, where a new note dips 6 and more), and the
/// pitch goes from the one note to the other through what lies between.
/// A chant glides of itself; with nobody singing, legato is a note.
#[test]
fn a_glide_has_no_second_attack() {
    let join = |choir: Choir, sing: Sing| {
        let mut singers = Singers::new(R, choir, 7);
        singers.play(Sing::Note, hz(50.0), 0.6, (0.8 * R) as u64);
        let mut x = take((0.8 * R) as usize, || singers.run());
        singers.play(sing, hz(55.0), 0.6, (0.8 * R) as u64);
        x.extend(take((0.8 * R) as usize, || singers.run()));
        x
    };
    let dip = |x: &[f32]| {
        let before = level(x, 0.5, 0.75);
        let least = (0..30)
            .map(|k| level(x, 0.75 + k as f32 * 0.01, 0.78 + k as f32 * 0.01))
            .fold(f32::MAX, f32::min);
        least - before
    };
    let one = alone(Choir {
        glides: false,
        ..Choir::CHANT
    });
    let (glided, anew) = (join(one, Sing::Legato), join(one, Sing::Note));
    assert!(dip(&glided) > -3.0, "a glide dips {} dB", dip(&glided));
    assert!(dip(&anew) < -6.0, "a new note dips {} dB", dip(&anew));
    let f = hz(50.0);
    let way: Vec<f32> = (0..12)
        .map(|k| {
            let s = span(&glided, 0.78 + k as f32 * 0.01, 0.82 + k as f32 * 0.01);
            1200.0 * (loudest(s, R, f * 0.9, f * 1.5) / f).log2()
        })
        .collect();
    assert!(way.iter().any(|c| (150.0..350.0).contains(c)), "{way:?}");
    let after = span(&glided, 1.0, 1.6);
    assert!((1200.0 * (sits(after, hz(55.0), 0.03) / hz(55.0)).log2()).abs() < 12.0);
    // A chant's notes that touch are glided of themselves.
    assert!(dip(&join(alone(Choir::CHANT), Sing::Note)) > -3.0);
    let lone = note(one, Sing::Legato, 50.0, 0.6, 0.5, 0.5);
    assert_eq!(lone, note(one, Sing::Note, 50.0, 0.6, 0.5, 0.5));
}

/// A short "ha" is over while a note is held.
#[test]
fn a_short_note_is_short() {
    for choir in CHOIRS {
        let n = choir.range().0 + 12.0;
        let long = note(choir, Sing::Note, n, 0.6, 1.5, 1.5);
        let short = note(choir, Sing::Staccato, n, 0.6, 1.5, 1.5);
        let held = level(&long, 0.6, 1.4);
        assert!(level(&short, 0.6, 1.4) < held - 40.0);
        assert!(
            level(&short, 0.03, 0.2) > held - 12.0,
            "{}",
            level(&short, 0.03, 0.2)
        );
    }
}

/// Eight notes are sung at once; a choke stops every singer; the same
/// seed is the same choir to the sample.
#[test]
fn eight_notes_at_once_a_choke_and_the_same_choir_again() {
    let chord = [40.0, 47.0, 52.0, 55.0, 59.0, 64.0, 67.0, 72.0];
    let sung = |seed: u32| {
        let mut singers = Singers::new(R, Choir::CHOIR, seed);
        for n in chord {
            singers.play(Sing::Note, hz(n), 0.6, (5.0 * R) as u64);
        }
        let x = take((4.0 * R) as usize, || singers.run());
        singers.choke();
        (x, take(R as usize, || singers.run()))
    };
    let (x, tail) = sung(3);
    let s = span(&x, 1.0, 4.0);
    for n in chord {
        let here = amp_db(tone(s, R, loudest(s, R, hz(n) * 0.98, hz(n) * 1.02)));
        assert!(here > -70.0, "note {n} at {here} dB in the chord");
    }
    assert!(amp_db(rms(&tail[(0.5 * R) as usize..])) < -80.0);
    assert_eq!(sung(3).0, x);
    assert!(x.iter().all(|y| y.abs() < 1.0));
}

#[test]
fn any_rate_and_nonsense_stay_finite_in_tune_and_without_a_steady_part() {
    for rate in [8000.0, 22_050.0, 48_000.0, 96_000.0, 384_000.0] {
        for (choir, n) in [
            (Choir::CHOIR, 48.0),
            (Choir::CHOIR, 76.0),
            (Choir::CHANT, 55.0),
        ] {
            let mut singers = Singers::new(rate, choir, 1);
            singers.play(Sing::Note, hz(n), 0.6, 3 * rate as u64);
            let x = take(3 * rate as usize, || singers.run());
            let s = &x[rate as usize..];
            // (The middle of the power near the note, as the tuning test
            // reads it: a vibrato's side lines are as strong as the note.)
            let off = 1200.0 * (sits_at(s, rate, hz(n), 0.03) / hz(n)).log2();
            assert!(off.abs() < 12.0, "{n} at {rate}: {off} cents");
            assert!(
                amp_db(rms(s)) > -60.0 && s.iter().all(|y| y.abs() < 2.0),
                "{n} at {rate}: {} dB",
                amp_db(rms(s))
            );
            let mean = s.iter().sum::<f32>() / s.len() as f32;
            assert!(mean.abs() < 1e-3, "{n} at {rate}: a mean of {mean}");
        }
    }
    for rate in [f32::NAN, -1.0, 0.0, 1.0, f32::INFINITY] {
        for choir in CHOIRS {
            let mut singers = Singers::new(rate, choir, 1);
            let low = choir.range().0;
            singers.play(Sing::Legato, hz(low + 3.0), f32::NAN, u64::MAX);
            singers.play(Sing::Note, f32::NAN, 0.5, 100);
            singers.play(Sing::Note, f32::INFINITY, 0.5, 100);
            singers.play(Sing::Note, -440.0, 2.0, 0);
            singers.play(Sing::Staccato, hz(low + 5.0), -3.0, 0);
            singers.play(Sing::Note, hz(low + 7.0), 9.0, u64::MAX);
            singers.play(Sing::Note, hz(low + 9.0), 1.0, 1);
            assert!(
                take(3000, || singers.run())
                    .iter()
                    .all(|y| y.is_finite() && y.abs() < 10.0)
            );
            singers.choke();
            assert!(take(3000, || singers.run()).iter().all(|y| y.is_finite()));
        }
    }
    // A choir of nobody is silent; one of more singers than any part
    // has is a part's eight, and as loud as it ever is.
    let of = |singers: usize| {
        let choir = Choir {
            singers,
            ..Choir::CHOIR
        };
        assert_eq!(choir.singers(), singers.min(8));
        note(choir, Sing::Note, 57.0, 0.6, 0.5, 0.5)
    };
    assert!(of(0).iter().all(|y| *y == 0.0));
    assert_eq!(of(usize::MAX), of(8));
    assert_eq!(of(usize::MAX / 8 + 1), of(8));
    assert!(level(&of(8), 0.2, 0.5) > -60.0);
    // No singers, no parts: nothing is sung and nothing breaks.
    let mut none = Singers::new(
        R,
        Choir {
            parts: &[],
            singers: 0,
            ..Choir::CHOIR
        },
        1,
    );
    none.play(Sing::Note, 220.0, 0.5, 1000);
    assert!(take(1000, || none.run()).iter().all(|y| *y == 0.0));
    let _ = VoicePart::BASS;
}

/// Notes played one after another, each begun as the last ends (`gap`
/// seconds after its end; before it, if negative): the sound, and who
/// sang what 0.3 s into each note.
type Sung = Vec<Vec<(f32, f32)>>;
fn line(choir: Choir, notes: &[(Sing, f32)], long: f32, gap: f32) -> (Vec<f32>, Vec<Sung>) {
    let mut singers = Singers::new(R, choir, 7);
    let (mut x, mut who) = (Vec::new(), Vec::new());
    for (sing, n) in notes {
        singers.play(*sing, hz(*n), 0.6, (long * R) as u64);
        x.extend(take((0.3 * R) as usize, || singers.run()));
        who.push(singers.sung());
        x.extend(take(((long + gap - 0.3) * R) as usize, || singers.run()));
    }
    (x, who)
}

/// Those who sing in `sung`, desk by desk (desks nobody sings at left
/// out): how many, and whether every one is on `note`.
fn desks(sung: &Sung) -> Vec<&Vec<(f32, f32)>> {
    sung.iter().filter(|d| !d.is_empty()).collect()
}

fn on(desk: &[(f32, f32)], note: f32) -> bool {
    desk.iter()
        .all(|(n, level)| (n - note).abs() < 0.02 && *level > 0.0)
}

/// A glided line keeps its singers: a chant of three on four notes that
/// touch, and a choir's legato line, are one desk of three all the way,
/// every one of them on every note in turn, each singing it as hard as
/// it would the same note begun.
#[test]
fn a_glided_line_keeps_all_its_singers() {
    let pitches = [48.0, 50.0, 52.0, 53.0, 50.0];
    for (choir, sing) in [
        (Choir::CHANT, Sing::Note),
        (Choir::CHOIR, Sing::Legato),
        (Choir::PADS, Sing::Legato),
    ] {
        let notes = pitches.map(|n| (sing, n));
        let (_, who) = line(choir, &notes, 0.6, 0.0);
        for (k, (sung, n)) in who.iter().zip(pitches).enumerate() {
            let desks = desks(sung);
            assert_eq!(desks.len(), 1, "note {k}: {sung:?}");
            assert!(
                desks[0].len() == 3 && on(desks[0], n),
                "note {k} ({n}): {sung:?}"
            );
        }
        // (Each singer sings it as hard as it would the same note
        // begun: nobody is missing and nobody sings under its breath.)
        for (sung, n) in who.iter().zip(pitches).skip(1) {
            let (_, begun) = line(choir, &[(Sing::Note, n)], 0.6, 0.0);
            for (here, there) in desks(sung)[0].iter().zip(desks(&begun[0])[0]) {
                assert!(
                    (here.1 / there.1 - 1.0).abs() < 0.13,
                    "note {n}: {sung:?}, begun {begun:?}"
                );
            }
        }
    }
}

/// Notes struck together are a chord, never a glide: a chant's power
/// chord is its three men, one on each note from the first sample; a
/// chord struck as another ends is glided to voice by voice, each to
/// the nearest note; a note begun in the middle of a held one is sung
/// beside it, by one who leaves the held note.
#[test]
fn notes_struck_together_are_a_chord_and_never_a_glide() {
    let mut singers = Singers::new(R, Choir::CHANT, 7);
    let chord = [48.0, 55.0, 60.0];
    for n in chord {
        singers.play(Sing::Note, hz(n), 0.6, R as u64);
    }
    let _ = singers.run();
    let now = singers.sung();
    assert_eq!(desks(&now).len(), 3, "{now:?}");
    for n in chord {
        assert_eq!(on_note(&singers, n).len(), 1, "{now:?}");
    }
    let x = take(R as usize - 1, || singers.run());
    for n in chord {
        let s = span(&x, 0.4, 1.0);
        let here = amp_db(tone(s, R, loudest(s, R, hz(n) * 0.98, hz(n) * 1.02)));
        assert!(here > -60.0, "note {n} at {here} dB in the chord");
    }
    // The next chord, struck as this one ends (in another order): the
    // same three men, each gone to the note nearest his own.
    let before = chord.map(|n| on_note_at_end(&singers, n));
    for n in [62.0, 50.0, 57.0] {
        singers.play(Sing::Note, hz(n), 0.6, R as u64);
    }
    let _ = take((0.3 * R) as usize, || singers.run());
    assert_eq!(before, [50.0, 57.0, 62.0].map(|n| on_note(&singers, n)));
    // A note begun half way through a held one is sung beside it.
    let (_, who) = line(
        Choir::CHANT,
        &[(Sing::Note, 48.0), (Sing::Note, 55.0)],
        2.0,
        -1.0,
    );
    let both = desks(&who[1]);
    assert!(
        both.len() == 2 && both[0].len() == 2 && on(both[0], 48.0) && on(both[1], 55.0),
        "{who:?}"
    );
}

/// A legato line stays with those who sing it while their part has its
/// notes: tenors on C4 glide to E4 and F sharp 4 (which, begun, the
/// altos would sing) and back, one desk and no new breath; a note over
/// their range is begun by the part that has it.
#[test]
fn a_legato_line_stays_with_its_singers_across_the_parts() {
    let notes = [60.0, 64.0, 66.0, 62.0, 74.0].map(|n| (Sing::Legato, n));
    let (_, who) = line(Choir::CHOIR, &notes, 0.8, 0.0);
    for (k, n) in [60.0, 64.0, 66.0, 62.0].into_iter().enumerate() {
        let desks = desks(&who[k]);
        assert!(
            desks.len() == 1 && desks[0].len() == 3 && on(desks[0], n),
            "note {k}: {who:?}"
        );
    }
    // (The join, heard on one singer: three so near one pitch beat.)
    let (x, _) = line(alone(Choir::CHOIR), &notes, 0.8, 0.0);
    let dip = |k: usize| {
        let join = k as f32 * 0.8;
        let least = (0..30)
            .map(|j| {
                level(
                    &x,
                    join - 0.05 + j as f32 * 0.01,
                    join - 0.02 + j as f32 * 0.01,
                )
            })
            .fold(f32::MAX, f32::min);
        least - level(&x, join - 0.3, join - 0.05)
    };
    // (A harmonic of one singer that a glide takes off its formant is
    // heard softer a moment; a breath between is much more.)
    for k in 1..4 {
        assert!(dip(k) > -9.0, "join {k} dips {} dB", dip(k));
    }
    // (D5 is over the tenors' A4: the sopranos begin it.)
    assert!(
        dip(4) < -12.0,
        "the join to another part dips {} dB",
        dip(4)
    );
    let mut singers = Singers::new(R, Choir::CHOIR, 7);
    singers.play(Sing::Note, hz(60.0), 0.6, R as u64);
    let _ = take(R as usize, || singers.run());
    singers.play(Sing::Legato, hz(74.0), 0.6, R as u64);
    let _ = singers.run();
    assert_eq!(on_note(&singers, 74.0), [9, 10, 11], "the sopranos");
}

/// Whether a note of `n`, played after `before` (which says how the
/// choir got there), is begun: a moment later some desk's singers are
/// all on `n` exactly, where singers glided to it are still on the way
/// from the note before.
fn begun(choir: Choir, sing: Sing, n: f32, before: impl Fn(&mut Singers)) -> bool {
    let mut singers = Singers::new(R, choir, 7);
    before(&mut singers);
    singers.play(sing, hz(n), 0.6, R as u64);
    let _ = take(64, || singers.run());
    let now = singers.sung();
    assert!(!desks(&now).is_empty());
    let here = |desk: &&Vec<(f32, f32)>| desk.iter().all(|(at, _)| (at - n).abs() < 1e-3);
    desks(&now).iter().any(here)
}

/// A hush ends the line: a note played after one (at once or seconds
/// later, also after a note hushed before it sounded, or one let go by
/// itself) is begun, with breath, not glided to from what was hushed.
/// And a written rest is a breath: a chant glides to a note begun on
/// the end of another or in its last moments, and begins one that comes
/// a twentieth of a second after it; the same pitch again is sung
/// again by the same singers, the sound dipping between.
#[test]
fn a_hush_or_a_rest_ends_the_line() {
    let secs = |s: f32| (s * R) as usize;
    let held = |run: f32, then: fn(&mut Singers), wait: f32| {
        move |singers: &mut Singers| {
            singers.play(Sing::Note, hz(50.0), 0.6, (4.0 * R) as u64);
            let _ = take(secs(run), || singers.run());
            then(singers);
            let _ = take(secs(wait), || singers.run());
        }
    };
    for choir in [Choir::CHANT, Choir::CHOIR] {
        for sing in [Sing::Note, Sing::Legato] {
            for (run, wait) in [(0.5, 5.0), (0.5, 0.0), (0.0, 1.0), (0.0, 0.0), (3.99, 0.0)] {
                let hushed = held(run, |s| s.choke(), wait);
                assert!(
                    begun(choir, sing, 55.0, hushed),
                    "hushed after {run} s, {wait} s on"
                );
                let released = held(run, |s| s.let_go(), wait);
                assert!(
                    begun(choir, sing, 55.0, released),
                    "let go after {run} s, {wait} s on"
                );
            }
        }
    }
    // (Not hushed, it is glided to.)
    assert!(!begun(
        Choir::CHANT,
        Sing::Legato,
        55.0,
        held(0.5, |_| {}, 0.0)
    ));
    let after = |long: f32, wait: f32| {
        move |singers: &mut Singers| {
            singers.play(Sing::Note, hz(50.0), 0.6, (long * R) as u64);
            let _ = take(secs(wait), || singers.run());
        }
    };
    let chant = |wait: f32| begun(Choir::CHANT, Sing::Note, 55.0, after(0.5, wait));
    assert!(!chant(0.5) && !chant(0.45), "touching notes are glided");
    assert!(chant(0.505), "a rest of 5 ms is a rest");
    assert!(
        chant(0.55) && chant(0.62) && chant(2.0),
        "a rest is a breath"
    );
    assert!(chant(0.25), "a note in the middle of another is a chord");
    // (A choir not asked for legato begins every note.)
    assert!(begun(Choir::CHOIR, Sing::Note, 55.0, after(0.5, 0.5)));
    assert!(!begun(Choir::CHOIR, Sing::Legato, 55.0, after(0.5, 0.25)));
    assert!(begun(Choir::CHOIR, Sing::Legato, 55.0, after(0.5, 0.55)));
    assert!(begun(Choir::CHANT, Sing::Staccato, 55.0, after(0.5, 0.5)));
    // The same pitch again: one desk, its three singers, and a dip.
    let (x, who) = line(Choir::CHANT, &[(Sing::Note, 50.0); 3], 0.6, 0.0);
    for sung in &who {
        let desks = desks(sung);
        assert!(
            desks.len() == 1 && desks[0].len() == 3 && on(desks[0], 50.0),
            "{who:?}"
        );
    }
    for join in [0.6, 1.2] {
        let least = (0..20)
            .map(|j| level(&x, join + j as f32 * 0.01, join + 0.03 + j as f32 * 0.01))
            .fold(f32::MAX, f32::min);
        let dip = least - level(&x, join - 0.3, join - 0.05);
        assert!((-20.0..-3.0).contains(&dip), "the note again dips {dip} dB");
    }
}

/// The largest step from a sample to the next from `from` to `to` (s).
fn step(x: &[f32], from: f32, to: f32) -> f32 {
    let pairs = span(x, from, to).windows(2);
    pairs.map(|p| (p[1] - p[0]).abs()).fold(0.0, f32::max)
}

/// Eight notes one after another eight notes, the choir's singers going
/// straight from the one chord to the other: no step in the sound
/// (none larger than the held chord's own from sample to sample), the
/// first chord still heard just after, and all of the second sung. A
/// note for which no part has a singer left (a fourth at once on a
/// chant of three) is not sung and takes nothing from the others.
#[test]
fn singers_go_from_a_chord_to_the_next_without_a_step() {
    let first = [40.0, 47.0, 52.0, 55.0, 59.0, 64.0, 67.0, 72.0];
    let second = [41.0, 45.0, 53.0, 57.0, 60.0, 65.0, 69.0, 74.0];
    let sung = || {
        let mut singers = Singers::new(R, Choir::CHOIR, 3);
        for n in first {
            singers.play(Sing::Note, hz(n), 0.8, R as u64);
        }
        let mut x = take(R as usize, || singers.run());
        for n in second {
            singers.play(Sing::Note, hz(n), 0.8, R as u64);
        }
        x.extend(take(R as usize, || singers.run()));
        x
    };
    let x = sung();
    let (held, join) = (step(&x, 0.5, 1.0), step(&x, 0.999, 1.05));
    assert!(
        join <= held,
        "a step of {join} at the join, {held} in the chord"
    );
    // (The first chord is still heard just after: not cut.)
    assert!(level(&x, 1.0, 1.004) > level(&x, 0.9, 1.0) - 12.0);
    let s = span(&x, 1.4, 2.0);
    for n in second {
        let here = amp_db(tone(s, R, loudest(s, R, hz(n) * 0.98, hz(n) * 1.02)));
        assert!(here > -70.0, "note {n} at {here} dB in the second chord");
    }
    let chant = |fourth: bool| {
        let mut singers = Singers::new(R, Choir::CHANT, 3);
        for n in [48.0, 55.0, 60.0] {
            singers.play(Sing::Note, hz(n), 0.8, R as u64);
        }
        let mut x = take((0.5 * R) as usize, || singers.run());
        if fourth {
            singers.play(Sing::Note, hz(52.0), 0.8, R as u64);
        }
        x.extend(take((0.5 * R) as usize, || singers.run()));
        x
    };
    assert_eq!(chant(true), chant(false));
}

/// A choir sings its vowels as loud as each other: over its range (a
/// note every fourth) the four are within 2 dB of each other. (On one
/// note a vowel is louder where a harmonic lies on its first formant
/// and softer where none does; printed.)
/// (Of mouths that stay on their vowel: drifting, an "ooh" is some 3 dB
/// louder than the others.)
#[test]
fn the_vowels_are_as_loud_as_each_other() {
    let mut sums = [0.0f32; 4];
    for n in [38.0, 43.0, 48.0, 53.0, 57.0, 62.0, 67.0, 72.0, 79.0] {
        let levels = VOWELS.map(|v| {
            let mut singers = Singers::new(R, vowelled(v, Choir::CHOIR), 7);
            singers.stays();
            singers.play(Sing::Note, hz(n), 0.7, (3.0 * R) as u64);
            level(&ran(&mut singers, 3.0), 1.0, 3.0)
        });
        println!("vowels: note {n}: aah, ooh, eeh, oh at {levels:?} dB");
        sums = [0, 1, 2, 3].map(|k| sums[k] + levels[k] / 9.0);
    }
    let (least, most) = sums
        .iter()
        .fold((f32::MAX, f32::MIN), |a, l| (a.0.min(*l), a.1.max(*l)));
    println!("vowels: over the range: aah, ooh, eeh, oh at {sums:?} dB");
    assert!(most - least < 2.0, "{sums:?}");
}

// ---- round 2 ----

/// The pitch each singer is on (none: it sings nothing), singer by
/// singer in the choir's order.
fn each(singers: &Singers) -> Vec<Option<f32>> {
    singers.each()
}

/// The singers that are on `note`.
fn on_note(singers: &Singers, note: f32) -> Vec<usize> {
    let all = each(singers).into_iter().enumerate();
    all.filter(|(_, at)| at.is_some_and(|at| (at - note).abs() < 0.02))
        .map(|(k, _)| k)
        .collect()
}

fn ran(singers: &mut Singers, seconds: f32) -> Vec<f32> {
    take((seconds * R) as usize, || singers.run())
}

/// A note follows the nearest of the notes that end as it begins,
/// whichever was begun last: a chord whose top voice has moved (55, 56,
/// 55 while 48 and 51 are held) goes to the next chord (50, 53, 56)
/// voice by voice, nobody crossing; the same chord again is sung again
/// by those who sang each note.
#[test]
fn a_note_follows_the_nearest_note_that_ends() {
    let mut singers = Singers::new(R, Choir::CHANT, 7);
    let secs = |s: f32| (s * R) as u64;
    for n in [48.0, 51.0] {
        singers.play(Sing::Note, hz(n), 0.6, secs(3.0));
    }
    for top in [55.0, 56.0, 55.0] {
        singers.play(Sing::Note, hz(top), 0.6, secs(1.0));
        let _ = ran(&mut singers, 1.0);
    }
    let _ = ran(&mut singers, -0.3 + 0.3);
    let before = [48.0, 51.0, 55.0].map(|n| on_note_at_end(&singers, n));
    for n in [50.0, 53.0, 56.0] {
        singers.play(Sing::Note, hz(n), 0.6, secs(1.0));
    }
    let _ = ran(&mut singers, 0.3);
    let after = [50.0, 53.0, 56.0].map(|n| on_note(&singers, n));
    assert!(before.iter().all(|who| !who.is_empty()), "{before:?}");
    assert_eq!(before, after, "the voices crossed");
    // The same chord again, as it ends: each note by its own singers.
    let _ = ran(&mut singers, 0.7);
    for n in [50.0, 53.0, 56.0] {
        singers.play(Sing::Note, hz(n), 0.6, secs(1.0));
    }
    let _ = ran(&mut singers, 0.3);
    assert_eq!(after, [50.0, 53.0, 56.0].map(|n| on_note(&singers, n)));
}

/// Who was on `note` a moment ago (its note has just ended: read from
/// where each singer's pitch is).
fn on_note_at_end(singers: &Singers, note: f32) -> Vec<usize> {
    let all = singers.pitches().into_iter().enumerate();
    all.filter(|(_, at)| (at - note).abs() < 0.02)
        .map(|(k, _)| k)
        .collect()
}

/// Two legato lines that sound together stay two: a low line (C3, then
/// D3) and a high one (C4, then D4) begun half a note apart; each note
/// glided to takes the singers of the note that ends, not of the one
/// begun last, and no note is cut off.
#[test]
fn two_legato_lines_at_once_stay_two() {
    let mut singers = Singers::new(R, Choir::CHOIR, 7);
    let long = R as u64;
    singers.play(Sing::Note, hz(48.0), 0.6, long);
    let _ = ran(&mut singers, 0.5);
    singers.play(Sing::Note, hz(60.0), 0.6, long);
    let _ = ran(&mut singers, 0.4);
    let (low, high) = (on_note(&singers, 48.0), on_note(&singers, 60.0));
    assert!(!low.is_empty() && !high.is_empty());
    let _ = ran(&mut singers, 0.1);
    singers.play(Sing::Legato, hz(50.0), 0.6, long);
    let _ = ran(&mut singers, 0.3);
    assert_eq!(on_note(&singers, 50.0), low, "the low line's singers go on");
    assert_eq!(on_note(&singers, 60.0), high, "the high note is cut off");
    let _ = ran(&mut singers, 0.2);
    singers.play(Sing::Legato, hz(62.0), 0.6, long);
    let _ = ran(&mut singers, 0.3);
    assert_eq!(
        on_note(&singers, 62.0),
        high,
        "the high line's singers go on"
    );
    assert_eq!(on_note(&singers, 50.0), low, "the low note is cut off");
}

/// Three chords of eight notes, each begun as the last ends: all of
/// each is sung, the third too.
#[test]
fn three_full_chords_one_after_another_are_all_sung() {
    let chords = [
        [40.0, 47.0, 52.0, 55.0, 59.0, 64.0, 67.0, 72.0],
        [41.0, 45.0, 53.0, 57.0, 60.0, 65.0, 69.0, 74.0],
        [40.0, 47.0, 52.0, 55.0, 59.0, 64.0, 67.0, 72.0],
    ];
    let mut singers = Singers::new(R, Choir::CHOIR, 3);
    for (k, chord) in chords.iter().enumerate() {
        for n in chord {
            singers.play(Sing::Note, hz(*n), 0.8, R as u64);
        }
        let x = ran(&mut singers, 1.0);
        let s = span(&x, 0.4, 1.0);
        for n in chord {
            let here = amp_db(tone(s, R, loudest(s, R, hz(*n) * 0.98, hz(*n) * 1.02)));
            assert!(here > -70.0, "chord {k}: note {n} at {here} dB");
        }
    }
}

/// A rest is a rest in the score's own terms: at any tempo, a chant's
/// note begun on the tick the last one ends on is glided to, and one
/// begun a tick later (a 960th of a beat) is a new breath.
#[test]
fn a_rest_of_one_tick_is_a_breath_at_any_tempo() {
    for bpm in [60.0, 120.0, 200.0, 300.0f64] {
        let per_tick = 60.0 / bpm * f64::from(R) / 960.0;
        for (rest, breath) in [(0u32, false), (1, true), (12, true), (15, true)] {
            let after = move |singers: &mut Singers| {
                singers.play(Sing::Note, hz(50.0), 0.6, (960.0 * per_tick) as u64);
                let frames = (f64::from(960 + rest) * per_tick).round() as usize;
                let _ = take(frames, || singers.run());
            };
            assert_eq!(
                begun(Choir::CHANT, Sing::Note, 55.0, after),
                breath,
                "{bpm} a minute, a rest of {rest} ticks"
            );
        }
    }
}

/// A note that has not been heard is not glided from: a note of one
/// sample, then another, and the second is begun on its own pitch.
#[test]
fn a_note_nobody_heard_is_not_glided_from() {
    for frames in [1usize, 2, 30] {
        let after = move |singers: &mut Singers| {
            singers.play(Sing::Note, hz(50.0), 0.6, frames as u64);
            let _ = take(frames, || singers.run());
        };
        for (choir, sing) in [(Choir::CHANT, Sing::Note), (Choir::CHOIR, Sing::Legato)] {
            assert!(
                begun(choir, sing, 55.0, after),
                "after a note of {frames} samples"
            );
        }
    }
}

/// A part is its singers, and they divide: a chant is three men, one
/// each on a chord of three notes, two and one on two, all three on
/// one; a fourth note at once has nobody. And a choir's part the same:
/// two notes of the basses are sung by two of them and one.
#[test]
fn a_part_divides_over_the_notes_it_sings_at_once() {
    let sung = |choir: Choir, notes: &[f32]| {
        let mut singers = Singers::new(R, choir, 7);
        for n in notes {
            singers.play(Sing::Note, hz(*n), 0.6, R as u64);
        }
        let _ = ran(&mut singers, 0.3);
        let on: Vec<usize> = notes.iter().map(|n| on_note(&singers, *n).len()).collect();
        on
    };
    assert_eq!(sung(Choir::CHANT, &[48.0]), [3]);
    assert_eq!(sung(Choir::CHANT, &[48.0, 55.0]), [2, 1]);
    assert_eq!(sung(Choir::CHANT, &[48.0, 55.0, 60.0]), [1, 1, 1]);
    assert_eq!(sung(Choir::CHANT, &[48.0, 55.0, 60.0, 64.0]), [1, 1, 1, 0]);
    // (Under the tenors' low C: the basses alone have these.)
    assert_eq!(sung(Choir::CHOIR, &[38.0, 45.0]), [2, 1]);
}

/// "Aah" turned to "ooh" ends as loud as an "ooh": once the tract has
/// settled, within 2 dB of the same note sung on "ooh" from its start.
#[test]
fn a_turned_vowel_ends_as_loud_as_the_vowel_it_turns_to() {
    for (choir, n) in [
        (Choir::CHOIR, 52.0),
        (Choir::CHOIR, 64.0),
        (Choir::CHANT, 50.0),
    ] {
        let turned = turned(choir, n, 6.0);
        let ooh = note(vowelled(Vowel::Ooh, choir), Sing::Note, n, 0.7, 6.0, 6.0);
        let (a, b) = (level(&turned, 4.0, 6.0), level(&ooh, 4.0, 6.0));
        assert!(
            (a - b).abs() < 2.0,
            "note {n}: turned to ooh {a} dB, an ooh {b}"
        );
    }
}

/// A held vowel moves: one singer's "aah" held four seconds has the
/// middle of its power (where its formants are, read over 0.6 s at a
/// time: a few turns of its vibrato) moved from where it was a second
/// in by a twentieth and more.
#[test]
fn a_held_vowel_drifts() {
    let one = alone(Choir::CHOIR);
    let x = note(one, Sing::Note, 55.0, 0.7, 4.0, 4.0);
    let at = |from: f32| spectrum(span(&x, from, from + 0.6), R, 0.0).0;
    let first = at(1.0);
    let later = [1.6, 2.2, 2.8, 3.4].map(|t| (at(t) / first).ln().abs());
    let drifts = later.into_iter().fold(0.0, f32::max);
    assert!(drifts > 0.05, "held, its brightness moves {drifts} (a log)");
}

/// A choir comes in together, not as one: the singers of a part each
/// begin a moment late, their own moment, and the first and the last
/// of three are 8 to 45 ms apart.
#[test]
fn the_singers_of_a_part_come_in_one_by_one() {
    for (choir, n) in [
        (Choir::CHOIR, 48.0),
        (Choir::CHOIR, 67.0),
        (Choir::CHANT, 50.0),
    ] {
        let entries: Vec<f32> = (0..3)
            .map(|j| {
                let mut singers = Singers::new(R, choir, 7);
                singers.play(Sing::Note, hz(n), 0.7, R as u64);
                let mut x = vec![singers.run()];
                singers.only(j);
                x.extend(take((0.3 * R) as usize, || singers.run()));
                let top = peak(&x);
                x.iter().position(|v| v.abs() > 0.05 * top).unwrap_or(0) as f32 / R
            })
            .collect();
        let first = entries.iter().fold(f32::MAX, |a, b| a.min(*b));
        let last = entries.iter().fold(f32::MIN, |a, b| a.max(*b));
        assert!(
            (0.008..0.045).contains(&(last - first)),
            "note {n}: the singers come in at {entries:?} s"
        );
    }
}

/// A seed is a cast: of twenty soloists no two have the same tract, and any
/// two are as a rule 2 dB apart over their whole spectrum; their vibratos
/// differ twofold,
/// and the same seed is the same singer. (Every preset once drew the same man, whatever its name.)
#[test]
fn another_seed_is_another_singer() {
    let solo = Choir {
        manner: Manner::SOLO,
        ..alone(Choir::CHANT)
    };
    // (What his tract lets out of a tap, every 50 Hz to 5 kHz, in dB; his
    // first formant; how far he shakes.)
    let who = |seed: u32| {
        let singers = Singers::new(R, solo, seed);
        let (rate, ring) = singers.rings(0, 0, Vowel::Aah, 4096);
        let heard: Vec<f32> = (4..100)
            .map(|k| amp_db(tone(&ring, rate, k as f32 * 50.0)))
            .collect();
        (heard, formants(rate, &ring)[0], singers.shakes(0).0)
    };
    let all: Vec<_> = (1..=20).map(|k| who(2 * k + 1)).collect();
    let mut pairs = Vec::new();
    for (k, a) in all.iter().enumerate() {
        for b in &all[k + 1..] {
            let mean = |x: &[f32]| x.iter().sum::<f32>() / x.len() as f32;
            let off = mean(&a.0) - mean(&b.0);
            let apart: Vec<f32> = a.0.iter().zip(&b.0).map(|(a, b)| a - b - off).collect();
            pairs.push(rms(&apart));
        }
    }
    pairs.sort_by(f32::total_cmp);
    let (nearest, middle) = (pairs[0], pairs[pairs.len() / 2]);
    assert!(
        nearest > 0.5 && middle > 2.0,
        "the nearest two {nearest} dB apart, the middle pair {middle}"
    );
    assert_eq!(who(9), who(9));
    let spread = |of: fn(&(Vec<f32>, f32, f32)) -> f32| {
        let of = all.iter().map(of);
        of.clone().fold(f32::MIN, f32::max) / of.fold(f32::MAX, f32::min)
    };
    let (vowel, shakes) = (spread(|a| a.1), spread(|a| a.2));
    assert!(vowel > 1.1 && shakes > 2.0, "{vowel} {shakes}");
}

/// Nobody sings a note twice the same: four short notes of one singer, each
/// from silence, begin at their own moment and come to their own level.
#[test]
fn a_note_sung_again_is_not_the_same_note() {
    let mut singers = Singers::new(R, alone(Choir::CHANT), 7);
    let takes: Vec<Vec<f32>> = (0..4)
        .map(|_| {
            singers.play(Sing::Note, hz(50.0), 0.7, (0.4 * R) as u64);
            ran(&mut singers, 1.5)
        })
        .collect();
    for (k, a) in takes.iter().enumerate() {
        for b in &takes[k + 1..] {
            let apart: Vec<f32> = a.iter().zip(b).map(|(a, b)| a - b).collect();
            let (apart, whole) = (rms(span(&apart, 0.0, 0.4)), rms(span(a, 0.0, 0.4)));
            assert!(apart > 0.2 * whole, "{apart} of {whole}");
            let level = level(a, 0.1, 0.4) - level(b, 0.1, 0.4);
            assert!(level.abs() < 3.0, "{level} dB apart");
        }
    }
}

/// The false folds close over every other pulse: a growled note has the
/// octave under it, and all that octave's harmonics, as strong as its own
/// within 6 dB, and is as loud as it was. A plain one has none of them.
#[test]
fn a_growl_is_an_octave_under_and_no_louder() {
    let sung = |growl: f32| {
        let choir = Choir {
            manner: Manner {
                growl,
                swing: 0.0,
                ..Manner::CHOIR
            },
            ..alone(Choir::CHANT)
        };
        note(vowelled(Vowel::Aah, choir), Sing::Note, 46.0, 0.7, 3.0, 3.0)
    };
    let under = |x: &[f32]| {
        let (s, f) = (span(x, 1.0, 3.0), hz(46.0));
        let around = |h: f32| -> f32 {
            let lines = (-6..=6).map(|m| h * (1.0 + 0.002 * m as f32));
            lines.map(|l| tone(s, R, l).powi(2)).sum()
        };
        let own: f32 = (1..=10).map(|k| around(k as f32 * f)).sum();
        let between: f32 = (0..10).map(|k| around((k as f32 + 0.5) * f)).sum();
        10.0 * (between / own).log10()
    };
    let (plain, growled) = (sung(0.0), sung(1.0));
    assert!(under(&plain) < -15.0, "plain: {} dB", under(&plain));
    assert!(
        under(&growled).abs() < 6.0,
        "growled: {} dB",
        under(&growled)
    );
    let louder = level(&growled, 1.0, 3.0) - level(&plain, 1.0, 3.0);
    assert!(louder.abs() < 3.0, "a growl is {louder} dB louder");
}

/// A man's strong "aah" rings: his collar's own resonance stands, at 2.4 to
/// 3.6 kHz, over the hollow under it (1.6 to 2.4), and within 20 dB of the
/// whole. (Seven men measured, VocalSet: 13 dB over the hollow, 10 under the
/// whole, as medians. Ours once had it 6 dB under the hollow and 24 under
/// the whole, sung a little less hard.)
#[test]
fn a_mans_strong_note_rings() {
    let solo = Choir {
        manner: Manner::SOLO,
        ..alone(Choir::CHANT)
    };
    let men: Vec<(f32, f32)> = (0..9)
        .map(|k| {
            let mut singers = Singers::new(R, vowelled(Vowel::Aah, solo), 2 * k + 1);
            singers.play(Sing::Note, hz(57.0), 1.0, (2.0 * R) as u64);
            let x = ran(&mut singers, 1.5);
            let s = span(&x, 0.7, 1.5);
            let power = |from: usize, to: usize| -> f32 {
                (from / 5..to / 5)
                    .map(|k| tone(s, R, k as f32 * 5.0).powi(2))
                    .sum()
            };
            let (whole, hollow, ring) = (power(100, 8000), power(1600, 2400), power(2400, 3600));
            (
                10.0 * (ring / whole).log10(),
                10.0 * (ring / hollow).log10(),
            )
        })
        .collect();
    let middle = |of: fn(&(f32, f32)) -> f32| {
        let mut all: Vec<f32> = men.iter().map(of).collect();
        all.sort_by(f32::total_cmp);
        all[all.len() / 2]
    };
    let (whole, hollow) = (middle(|m| m.0), middle(|m| m.1));
    assert!(
        whole > -20.0 && hollow > 3.0,
        "the ring is {whole} dB of the whole, {hollow} over the hollow: {men:?}"
    );
}

fn led(choir: Choir, sing: Sing, notes: &[f32], long: f32, led: Led) -> Vec<f32> {
    let mut singers = Singers::new(R, choir, 7);
    let hold = (long * R) as u64;
    let own = Shade::OWN;
    (notes.iter())
        .flat_map(|n| {
            singers.play_owned(sing, (hz(*n), 0.7), (hold, 0), Some(1), own, led);
            take(hold as usize, || singers.run())
        })
        .collect()
}

/// A slide that is asked for joins the notes of a choir that begins each of
/// itself, and takes as long as is asked.
#[test]
fn a_slide_is_as_long_as_is_asked() {
    let choir = alone(Choir::CHOIR);
    let far = |slide: f32| {
        let x = led(
            choir,
            Sing::Note,
            &[48.0, 55.0],
            1.0,
            Led { slide, ..Led::OWN },
        );
        let (from, to) = (hz(48.0), hz(55.0));
        // (How long the pitch lies between, a tenth of the way from either.)
        let between = |at: f32| {
            let here = loudest(span(&x, at, at + 0.04), R, from * 0.94, to * 1.06);
            let way = (here / from).log2() / (to / from).log2();
            (0.15..0.85).contains(&way)
        };
        (0..90).filter(|k| between(0.99 + 0.01 * *k as f32)).count()
    };
    let (quick, slow) = (far(0.05), far(0.8));
    assert!(quick <= 6 && slow >= 15, "{quick} and {slow} hundredths");
}

/// More air is more breath and less voice, to a whisper that has no pitch.
#[test]
fn all_air_is_a_whisper() {
    let tones = |air: f32| {
        let x = led(
            alone(Choir::CHOIR),
            Sing::Note,
            &[50.0],
            2.0,
            Led { air, ..Led::OWN },
        );
        clean(span(&x, 0.8, 2.0), hz(50.0))
    };
    let (own, more, all) = (tones(1.0), tones(2.5), tones(4.0));
    assert!(own > more + 3.0 && more > all + 3.0, "{own} {more} {all}");
    assert!(all < 6.0, "a whisper is {all} dB clean");
}
