//! Woodwinds: what the module's words promise of a reed or a jet on a
//! tube with holes.

use super::*;
use crate::measure::amp_db;
use crate::*;

const R: f32 = 44_100.0;
const CLARINET: WindPatch = WindPatch::CLARINET;
const OBOE: WindPatch = WindPatch::OBOE;
const CHANTER: WindPatch = WindPatch::CHANTER;
const FLUTE: WindPatch = WindPatch::FLUTE;
const BANSURI: WindPatch = WindPatch::BANSURI;
const NEY: WindPatch = WindPatch::NEY;
/// Every woodwind, and the ones whose breath is the player's own.
const FAMILY: [WindPatch; 6] = [CLARINET, OBOE, CHANTER, FLUTE, BANSURI, NEY];
const BLOWN: [WindPatch; 5] = [CLARINET, OBOE, FLUTE, BANSURI, NEY];

/// `seconds` of a note of MIDI `note` held `held` seconds.
fn note(patch: WindPatch, how: Blowing, note: f32, vel: f32, held: f32, seconds: f32) -> Vec<f32> {
    let mut wind = Wind::new(R, patch, 7);
    wind.play(how, hz(note), vel, (held * R) as u64);
    take((seconds * R) as usize, || wind.run())
}

use super::span;

use super::span_level as level;

fn cents(x: &[f32], f: f32) -> f32 {
    super::cents_within(x, f, 0.8, 1.25)
}

/// The notes of a patch's range, every `step`th.
fn notes(patch: &WindPatch, step: usize) -> impl Iterator<Item = f32> {
    let (low, top) = patch.range();
    (low as i32..=top as i32).step_by(step).map(|n| n as f32)
}

/// The note in the middle of a patch's range.
fn middle(patch: &WindPatch) -> f32 {
    let (low, top) = patch.range();
    ((low + top) / 2.0).round()
}

use super::harmonic_bright as bright;

use super::harmonic_db as harmonic;

/// What of `x` is at `f` and nowhere else: read through a window that
/// falls to nothing at both ends, so that a strong harmonic near by
/// does not spill into it.
fn at(x: &[f32], f: f32) -> f32 {
    let n = x.len() as f64;
    let (mut re, mut im, mut all) = (0.0f64, 0.0f64, 0.0f64);
    for (i, y) in x.iter().enumerate() {
        let i = i as f64;
        let window = 0.5 - 0.5 * (std::f64::consts::TAU * i / n).cos();
        let turn = std::f64::consts::TAU * f64::from(f) * i / f64::from(R);
        re += f64::from(*y) * window * turn.cos();
        im += f64::from(*y) * window * turn.sin();
        all += window;
    }
    (2.0 * re.hypot(im) / all) as f32
}

/// The seconds a note takes to come within 6 dB of the level it is held
/// at (hundredths).
fn spoken(x: &[f32], held: f32) -> f32 {
    let at = |k: usize| level(x, k as f32 * 0.01, k as f32 * 0.01 + 0.01);
    (0..200).find(|k| at(*k) > held - 6.0).unwrap_or(200) as f32 * 0.01
}

/// The loudest and the softest of the windows of `each` seconds from
/// `from` to `to`, in dB.
fn swing(x: &[f32], from: f32, to: f32, each: f32) -> (f32, f32) {
    let count = ((to - from) / each) as usize;
    let levels = (0..count).map(|k| level(x, from + k as f32 * each, from + (k + 1) as f32 * each));
    levels.fold((f32::MIN, f32::MAX), |(most, least), l| {
        (most.max(l), least.min(l))
    })
}

#[test]
fn the_six_have_their_ranges_and_their_registers() {
    // Sounding: a clarinet in B flat D3 to B flat 5, an oboe B flat 3 to D6, a
    // chanter G4 to A5, a flute C4 to G6, a bansuri B3 to A5, a ney A3
    // to D6.
    let ranges = [
        (50.0, 82.0),
        (58.0, 86.0),
        (67.0, 81.0),
        (60.0, 91.0),
        (59.0, 81.0),
        (57.0, 86.0),
    ];
    for (patch, range) in FAMILY.iter().zip(ranges) {
        assert_eq!(patch.range(), range);
        // A note it does not reach is not played.
        for out in [range.0 - 1.0, range.1 + 1.0] {
            let x = note(*patch, Blowing::Long, out, 0.7, 0.4, 0.4);
            assert_eq!(rms(&x), 0.0, "{range:?}: {out}");
        }
    }
    // The registers: a clarinet's second, an oboe's second, a flute's
    // second and third; a chanter has one.
    let registers = |patch: &WindPatch, notes: [f32; 3]| notes.map(|n| patch.resonance(n));
    assert_eq!(registers(&CLARINET, [60.0, 71.0, 82.0]), [1, 2, 2]);
    assert_eq!(registers(&OBOE, [60.0, 72.0, 80.0]), [1, 1, 2]);
    assert_eq!(registers(&FLUTE, [62.0, 78.0, 88.0]), [1, 2, 3]);
    assert_eq!(registers(&CHANTER, [67.0, 74.0, 81.0]), [1, 1, 1]);
}

/// Every second note of every instrument (every note of a chanter),
/// soft, middling and hard: in
/// tune within 5 cents, spoken a quarter of a second in and held at one
/// level.
#[test]
fn a_note_speaks_is_in_tune_and_holds_its_level() {
    for (which, patch) in FAMILY.iter().enumerate() {
        // (Every note of a chanter: it has few.)
        for n in notes(patch, if patch.bag { 1 } else { 2 }) {
            for vel in [0.0, 0.5, 1.0] {
                let x = note(*patch, Blowing::Long, n, vel, 1.0, 1.0);
                let off = cents(span(&x, 0.6, 1.0), hz(n));
                assert!(
                    off.abs() < 5.0,
                    "{which}: note {n} at {vel} is {off} cents off"
                );
                let held = level(&x, 0.6, 1.0);
                assert!(held > -40.0, "{which}: note {n} at {vel} is at {held} dB");
                let took = spoken(&x, held);
                assert!(took <= 0.25, "{which}: note {n} at {vel} took {took} s");
                let drift = level(&x, 0.5, 0.7) - level(&x, 0.8, 1.0);
                // (A clarinet's softest grow into themselves: of Iowa's
                // recorded pp the middle one moves 0.6 dB here, one in ten
                // 1.9 and more.)
                let most = if *patch == CLARINET && vel == 0.0 {
                    2.0
                } else {
                    1.0
                };
                assert!(
                    drift.abs() < most,
                    "{which}: note {n} at {vel} drifts {drift} dB"
                );
            }
        }
    }
}

/// A clarinet's low register is hollow: a cylinder shut at the reed has
/// no resonance at its even harmonics. A cone has them all.
#[test]
fn a_cylinders_reed_gives_the_odd_harmonics_and_a_cones_all() {
    for n in (50..=62).step_by(2).map(|n| n as f32) {
        for vel in [0.0, 0.3, 0.6, 1.0] {
            let x = note(CLARINET, Blowing::Long, n, vel, 1.0, 1.0);
            let s = span(&x, 0.6, 1.0);
            let h = [1.0, 2.0, 3.0, 4.0, 5.0].map(|k| harmonic(s, hz(n), k));
            // The even ones 14 dB under the note however it is blown;
            // and, blown enough to have its harmonics, the second 8 dB
            // under the third.
            assert!(
                h[1] < h[0] - 14.0 && h[3] < h[0] - 14.0 && (vel < 0.5 || h[1] < h[2] - 8.0),
                "clarinet {n} at {vel}: harmonics 1 to 5 at {h:.0?} dB"
            );
        }
    }
    for patch in [OBOE, CHANTER] {
        let (low, _) = patch.range();
        for n in [low, low + 4.0, low + 8.0] {
            let x = note(patch, Blowing::Long, n, 0.5, 1.0, 1.0);
            let s = span(&x, 0.6, 1.0);
            let (first, second) = (harmonic(s, hz(n), 1.0), harmonic(s, hz(n), 2.0));
            let third = harmonic(s, hz(n), 3.0);
            assert!(
                second > first - 6.0 && second > third - 6.0,
                "cone {n}: harmonics 1 to 3 at {first:.0} {second:.0} {third:.0} dB"
            );
        }
    }
}

/// Overblowing. A clarinet's second register is fingered on the tube
/// of the note a twelfth under and a vent opened: shut the vent, begin
/// the note gently, and the tube speaks that note (within a semitone:
/// the tube is trimmed for the upper one).
#[test]
fn a_clarinet_overblows_a_twelfth() {
    for (patch, n, under) in [(CLARINET, 76.0, 19.0), (CLARINET, 80.0, 19.0)] {
        assert_eq!(patch.resonance(n), 2);
        let shut = WindPatch { vent: 1.0, ..patch };
        let x = note(shut, Blowing::Swell, n, 0.3, 1.5, 1.5);
        let s = span(&x, 1.0, 1.5);
        let lower = hz(n - under);
        let heard = loudest(s, R, lower * 0.7, hz(n) * 1.3);
        let off = 1200.0 * (heard / lower).log2();
        assert!(
            off.abs() < 100.0,
            "note {n} with its vent shut: {heard} Hz, {off} cents from {lower}"
        );
        // With the vent open it is the note.
        let open = note(patch, Blowing::Long, n, 0.3, 1.5, 1.5);
        let heard = loudest(span(&open, 1.0, 1.5), R, lower * 0.7, hz(n) * 1.3);
        assert!((heard / hz(n)).log2().abs() < 0.01, "note {n}: {heard} Hz");
    }
}

/// A flute and a cone overblow an octave: a note of the second register
/// is on the tube of the note an octave under (as long, within a
/// fortieth), the jet or the lips on the reed choosing the upper (which
/// is why shutting an oboe's vent alone does not bring it down); a
/// clarinet's is the tube of the note a twelfth under (within a
/// twentieth: its reed and its holes hold a high note back more).
#[test]
fn a_flute_and_a_cone_overblow_an_octave() {
    for patch in [FLUTE, BANSURI, NEY, OBOE] {
        let first = notes(&patch, 1).find(|n| patch.resonance(*n) == 2).unwrap();
        for n in [first + 1.0, first + 5.0] {
            assert_eq!(patch.resonance(n), 2, "{n}");
            let wind = Wind::new(R, patch, 1);
            let (upper, lower) = (wind.length(n), wind.length(n - 12.0));
            assert!(
                (upper / lower - 1.0).abs() < 0.025,
                "{n}: {upper} against {lower} samples"
            );
            let fifth = wind.length(n) / wind.length(n - 7.0);
            assert!(fifth > 1.3, "{n}: {fifth}");
        }
    }
    let wind = Wind::new(R, CLARINET, 1);
    let ratio = wind.length(76.0) / wind.length(57.0);
    assert!((ratio - 1.0).abs() < 0.05, "{ratio}");
}

/// Louder is louder and brighter, strictly, at every step of six, on
/// every third note; a soft note is still heard, 2 dB under a hard one
/// at the least (a clarinet's upper registers) and 16 at the most.
#[test]
fn louder_is_louder_and_brighter_at_every_step() {
    for (which, patch) in BLOWN.iter().enumerate() {
        for n in notes(patch, 3) {
            let steps = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0].map(|vel| {
                let x = note(*patch, Blowing::Long, n, vel, 1.0, 1.0);
                (level(&x, 0.6, 1.0), bright(span(&x, 0.6, 1.0), hz(n)))
            });
            for pair in steps.windows(2) {
                assert!(
                    pair[1].0 > pair[0].0 && pair[1].1 > pair[0].1,
                    "{which}: note {n}: (dB, brightness) {steps:?}"
                );
            }
            let over = steps[5].0 - steps[0].0;
            assert!(
                (2.0..16.0).contains(&over),
                "{which}: note {n}: {over} dB from soft to hard"
            );
        }
    }
}

/// A flute played low and soft is nearly a sine; hard, it has its
/// second and third harmonics. And the breath is heard in it: the noise
/// between its harmonics is the jet's own, more of it in a bansuri and
/// most in a ney.
#[test]
fn a_flute_is_nearly_a_sine_played_softly_and_has_its_breath_in_it() {
    let f = hz(62.0);
    let soft = note(FLUTE, Blowing::Long, 62.0, 0.0, 1.0, 1.0);
    let s = span(&soft, 0.6, 1.0);
    let others: f32 = (2..=12).map(|k| tone(s, R, f * k as f32).powi(2)).sum();
    let share = tone(s, R, f).powi(2) / (tone(s, R, f).powi(2) + others);
    assert!(share > 0.75, "the note is {share} of a soft low flute");
    let hard = note(FLUTE, Blowing::Long, 62.0, 1.0, 1.0, 1.0);
    let h = span(&hard, 0.6, 1.0);
    assert!(
        bright(h, f) > bright(s, f) + 0.15,
        "{} against {}",
        bright(h, f),
        bright(s, f)
    );
    assert!(harmonic(h, f, 2.0) > harmonic(h, f, 1.0) - 12.0);
    // The noise between the harmonics, against the note's own level.
    let between = |patch: WindPatch, n: f32| {
        let x = note(patch, Blowing::Long, n, 0.5, 1.0, 1.0);
        let s = span(&x, 0.5, 1.0);
        let noise: f32 = (1..=12)
            .map(|k| at(s, hz(n) * (k as f32 + 0.5)).powi(2))
            .sum();
        amp_db(noise.sqrt()) - amp_db(at(s, hz(n)))
    };
    // (A tenth of the noise: with none at all nothing starts a jet.)
    let quiet = |patch: WindPatch| match patch.mouth {
        Mouth::Jet {
            thrown,
            aimed,
            noise,
        } => WindPatch {
            mouth: Mouth::Jet {
                thrown,
                aimed,
                noise: 0.1 * noise,
            },
            ..patch
        },
        Mouth::Reed { .. } => patch,
    };
    for patch in [FLUTE, BANSURI, NEY] {
        let n = middle(&patch) - 6.0;
        let (with, without) = (between(patch, n), between(quiet(patch), n));
        assert!(
            with > without + 10.0,
            "{n}: {with} dB with its breath, {without} with a tenth of it"
        );
    }
    let (flute, bansuri, ney) = (
        between(FLUTE, 66.0),
        between(BANSURI, 66.0),
        between(NEY, 66.0),
    );
    assert!(
        bansuri > flute + 3.0 && ney > bansuri + 3.0,
        "{flute} {bansuri} {ney}"
    );
}

/// A line is even: at one velocity every note is within 3 dB of the
/// middle one of its instrument's.
#[test]
fn a_line_is_even_from_note_to_note() {
    for (which, patch) in FAMILY.iter().enumerate() {
        let mut levels: Vec<(f32, f32)> = notes(patch, 1)
            .map(|n| {
                (
                    level(&note(*patch, Blowing::Long, n, 0.6, 0.8, 0.8), 0.5, 0.8),
                    n,
                )
            })
            .collect();
        levels.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mid = levels[levels.len() / 2].0;
        let (least, most) = (levels[0], levels[levels.len() - 1]);
        assert!(
            least.0 > mid - 3.0 && most.0 < mid + 3.0,
            "{which}: middle {mid} dB, least {least:?}, most {most:?}"
        );
    }
}

#[test]
fn a_short_note_is_over_while_a_long_one_is_blown() {
    for (which, patch) in BLOWN.iter().enumerate() {
        for n in [patch.range().0, middle(patch)] {
            let long = note(*patch, Blowing::Long, n, 0.6, 1.0, 1.0);
            let short = note(*patch, Blowing::Staccato, n, 0.6, 1.0, 1.0);
            let held = level(&long, 0.6, 1.0);
            // It has spoken (the lowest note too) and it is over.
            let (most, _) = swing(&short, 0.0, 0.2, 0.01);
            assert!(
                most > held - 9.0,
                "{which}: {n}: a short note reaches {most} dB of {held}"
            );
            let after = level(&short, 0.4, 0.5);
            assert!(
                after < held - 40.0,
                "{which}: {n}: {after} dB after a short note"
            );
            assert!(level(&long, 0.4, 0.5) > held - 2.0);
        }
    }
}

#[test]
fn a_swell_grows_and_arrives_at_the_note() {
    for (which, patch) in BLOWN.iter().enumerate() {
        let n = middle(patch);
        let long = note(*patch, Blowing::Long, n, 0.7, 2.0, 2.0);
        let swell = note(*patch, Blowing::Swell, n, 0.7, 2.0, 2.0);
        let at = [
            level(&swell, 0.2, 0.4),
            level(&swell, 0.6, 0.8),
            level(&swell, 1.0, 1.2),
            level(&swell, 1.6, 1.9),
        ];
        assert!(
            at[0] < at[1] && at[1] < at[2] && at[2] <= at[3] + 0.2 && at[0] < at[3] - 2.5,
            "{which}: a swell at {at:?} dB"
        );
        let arrived = level(&long, 1.6, 1.9);
        assert!(
            (at[3] - arrived).abs() < 1.0,
            "{which}: {} against {arrived}",
            at[3]
        );
    }
}

/// Two notes, the second a major second up half a second in, `how`:
/// the least a hundredth of a second gets across the join against the
/// level before it, and how far off the second note is.
fn joined(patch: WindPatch, n: f32, how: Blowing) -> (f32, f32) {
    let mut wind = Wind::new(R, patch, 7);
    wind.play(Blowing::Long, hz(n), 0.6, (0.5 * R) as u64);
    let mut x = take((0.5 * R) as usize, || wind.run());
    wind.play(how, hz(n + 2.0), 0.6, (0.6 * R) as u64);
    x.extend(take((0.6 * R) as usize, || wind.run()));
    let (_, least) = swing(&x, 0.46, 0.64, 0.01);
    (
        least - level(&x, 0.3, 0.45),
        cents(span(&x, 0.8, 1.1), hz(n + 2.0)),
    )
}

/// A slur is one breath: the fingers move and the sound goes on (two
/// notes of one register); a tongued note stops the breath first.
#[test]
fn a_slur_is_one_breath_and_a_tongued_note_a_new_one() {
    for (which, patch) in BLOWN.iter().enumerate() {
        let n = patch.range().0 + 3.0;
        let (slurred, off) = joined(*patch, n, Blowing::Slur);
        let (tongued, _) = joined(*patch, n, Blowing::Long);
        assert!(off.abs() < 5.0, "{which}: {off} cents after a slur");
        assert!(slurred > -9.0, "{which}: a slur dips {slurred} dB");
        assert!(
            tongued < slurred - 2.0,
            "{which}: tongued {tongued} dB, slurred {slurred}"
        );
    }
    // A slur with nobody sounding is a tongued note.
    let alone = note(FLUTE, Blowing::Slur, 72.0, 0.6, 0.6, 0.6);
    let plain = note(FLUTE, Blowing::Long, 72.0, 0.6, 0.6, 0.6);
    assert_eq!(alone, plain);
}

/// A note sung (cantabile) is begun gently and held with vibrato, the
/// breath rocking five times a second, once it has been held a quarter
/// of a second; a plain note is straight.
#[test]
fn a_sung_note_is_begun_gently_and_has_vibrato_once_held() {
    for (which, patch) in BLOWN.iter().enumerate() {
        // (Vibrato is asked of a player who does not drift.)
        let patch = &WindPatch {
            habits: Habits {
                wanders: 0.0,
                ..patch.habits
            },
            ..*patch
        };
        let n = middle(patch);
        let plain = note(*patch, Blowing::Long, n, 0.7, 2.0, 2.0);
        let sung = note(*patch, Blowing::Sung, n, 0.7, 2.0, 2.0);
        let (early, held) = (level(&sung, 0.04, 0.12), level(&sung, 1.0, 2.0));
        assert!(
            early < level(&plain, 0.04, 0.12) - 1.0,
            "{which}: sung begins at {early}, plain at {}",
            level(&plain, 0.04, 0.12)
        );
        assert!(
            (held - level(&plain, 1.0, 2.0)).abs() < 1.0,
            "{which}: {held}"
        );
        let rocks = |x: &[f32]| {
            let (most, least) = swing(x, 1.0, 2.0, 0.02);
            most - least
        };
        assert!(
            rocks(&sung) > 1.5,
            "{which}: a sung note rocks {} dB",
            rocks(&sung)
        );
        assert!(
            rocks(&plain) < 0.7,
            "{which}: a plain note rocks {} dB",
            rocks(&plain)
        );
        // (Five times a second: the level crosses its middle ten times.)
        let levels: Vec<f32> = (0..50)
            .map(|k| level(&sung, 1.0 + k as f32 * 0.02, 1.02 + k as f32 * 0.02))
            .collect();
        let mid = levels.iter().sum::<f32>() / 50.0;
        let crossings = levels
            .windows(2)
            .filter(|w| (w[0] - mid) * (w[1] - mid) < 0.0)
            .count();
        assert!(
            (8..=12).contains(&crossings),
            "{which}: {crossings} crossings a second"
        );
    }
}

/// A rolling tongue breaks the breath some 26 times a second.
#[test]
fn a_flutter_breaks_the_breath() {
    for (which, patch) in BLOWN.iter().enumerate() {
        let n = middle(patch);
        let x = note(*patch, Blowing::Flutter, n, 0.7, 1.5, 1.5);
        let plain = note(*patch, Blowing::Long, n, 0.7, 1.5, 1.5);
        // (The level in windows of 12 ms, a step of 6 ms.)
        let levels: Vec<f32> = (0..125)
            .map(|k| level(&x, 0.6 + k as f32 * 0.006, 0.612 + k as f32 * 0.006))
            .collect();
        let mid = levels.iter().sum::<f32>() / levels.len() as f32;
        let ups = levels
            .windows(2)
            .filter(|w| w[0] < mid && w[1] >= mid)
            .count();
        // (0.75 s: 19 or 20 rolls.)
        assert!((16..=23).contains(&ups), "{which}: {ups} rolls in 0.75 s");
        let (most, least) = levels
            .iter()
            .fold((f32::MIN, f32::MAX), |(a, b), l| (a.max(*l), b.min(*l)));
        assert!(
            most - least > 2.0,
            "{which}: a flutter of {} dB",
            most - least
        );
        assert!(level(&x, 0.6, 1.4) < level(&plain, 0.6, 1.4), "{which}");
    }
}

/// A cut: the note begins on the hole two semitones up, for a twentieth
/// of a second, and is then the note. At the top of the range, where
/// there is no hole above, it is a plain note.
#[test]
fn a_cut_begins_a_step_above() {
    for (which, patch) in FAMILY.iter().enumerate() {
        let n = middle(patch) + 3.0;
        // (A piper's cut is on a pipe that sounds already: a chanter's
        // is heard after the note under it; the others' from silence.)
        let mut wind = Wind::new(R, *patch, 7);
        if patch.bag {
            wind.play(Blowing::Long, hz(n - 2.0), 0.7, (0.5 * R) as u64);
            take((0.5 * R) as usize, || wind.run());
        }
        wind.play(Blowing::Cut, hz(n), 0.7, R as u64);
        let x = take(R as usize, || wind.run());
        let early = loudest(span(&x, 0.01, 0.045), R, hz(n) * 0.8, hz(n) * 1.4);
        let up = 1200.0 * (early / hz(n)).log2();
        assert!(
            (100.0..300.0).contains(&up),
            "{which}: a cut begins {up} cents over the note"
        );
        let off = cents(span(&x, 0.3, 1.0), hz(n));
        assert!(off.abs() < 5.0, "{which}: {off} cents after a cut");
        let top = patch.range().1;
        let cut = note(*patch, Blowing::Cut, top, 0.7, 0.5, 0.5);
        assert_eq!(
            cut,
            note(*patch, Blowing::Long, top, 0.7, 0.5, 0.5),
            "{which}"
        );
    }
}

/// A chanter's breath is the bag's: no note is softer than another, a
/// new note does not stop the sound, and a note that is over sounds on
/// for the next to take it up (0.3 s; then the piper stops the bag).
#[test]
fn a_chanter_is_blown_from_its_bag() {
    let soft = note(CHANTER, Blowing::Long, 72.0, 0.0, 1.0, 1.0);
    let hard = note(CHANTER, Blowing::Long, 72.0, 1.0, 1.0, 1.0);
    assert_eq!(soft, hard);
    for how in [Blowing::Long, Blowing::Staccato, Blowing::Slur] {
        let (dip, off) = joined(CHANTER, 72.0, how);
        assert!(
            dip > -3.0 && off.abs() < 5.0,
            "{how:?}: a dip of {dip} dB, {off} cents"
        );
    }
    let held = level(&soft, 0.6, 1.0);
    let x = note(CHANTER, Blowing::Long, 72.0, 0.7, 0.5, 1.5);
    let after = level(&x, 0.6, 0.7);
    assert!(
        after > held - 1.0,
        "{after} dB a tenth of a second after, of {held}"
    );
    assert!(level(&x, 1.0, 1.5) < held - 50.0);
    let reed = note(OBOE, Blowing::Long, 72.0, 0.7, 0.5, 1.5);
    assert!(level(&reed, 0.6, 0.7) < level(&reed, 0.2, 0.5) - 50.0);
    // A chanter is one voice: of two notes asked at once, on a pipe
    // that does not sound yet, the second is the one that sounds.
    let mut pipe = Wind::new(R, CHANTER, 7);
    pipe.play(Blowing::Long, hz(69.0), 0.7, R as u64);
    pipe.play(Blowing::Long, hz(74.0), 0.7, R as u64);
    let both = take(R as usize, || pipe.run());
    let s = span(&both, 0.5, 1.0);
    assert!(
        at(s, hz(69.0)) < 0.02 * at(s, hz(74.0)),
        "two notes on one chanter"
    );
    assert_eq!(both, note(CHANTER, Blowing::Long, 74.0, 0.7, 1.0, 1.0));
    // Its breath is the bag's whatever the player asks: a short note, a
    // sung one, a swell, a rolling tongue are the note; a cut is a cut.
    let plain = note(CHANTER, Blowing::Long, 72.0, 0.7, 0.8, 1.0);
    for how in [
        Blowing::Staccato,
        Blowing::Sung,
        Blowing::Swell,
        Blowing::Flutter,
        Blowing::Slur,
    ] {
        assert_eq!(note(CHANTER, how, 72.0, 0.7, 0.8, 1.0), plain, "{how:?}");
    }
    assert_ne!(note(CHANTER, Blowing::Cut, 72.0, 0.7, 0.8, 1.0), plain);
}

#[test]
fn eight_notes_sound_at_once_and_a_choke_stops_them() {
    // (No two of them an octave apart: a harmonic of the lower would
    // lie on the upper.)
    let chord = [60.0, 62.0, 64.0, 65.0, 67.0, 69.0, 70.0, 71.0];
    for patch in [CLARINET, FLUTE] {
        let mut wind = Wind::new(R, patch, 3);
        for n in chord {
            wind.play(Blowing::Long, hz(n), 0.6, (2.0 * R) as u64);
        }
        let x = take(R as usize, || wind.run());
        for n in chord {
            let alone = note(patch, Blowing::Long, n, 0.6, 1.0, 1.0);
            let (here, there) = (
                harmonic(span(&x, 0.5, 1.0), hz(n), 1.0),
                harmonic(span(&alone, 0.5, 1.0), hz(n), 1.0),
            );
            assert!(
                (here - there).abs() < 3.0,
                "note {n}: {here} dB in the chord, {there} alone"
            );
        }
        assert!(wind.breath() > 0.1);
        wind.choke();
        let tail = take(R as usize, || wind.run());
        assert!(amp_db(rms(&tail[(0.5 * R) as usize..])) < -80.0);
        assert!(wind.breath() < 1e-6);
    }
}

/// The same note again is the same player, and is tongued again: the
/// note stops and starts.
#[test]
fn a_note_played_again_is_tongued_again() {
    for patch in [CLARINET, OBOE, FLUTE] {
        let n = middle(&patch);
        let mut wind = Wind::new(R, patch, 7);
        wind.play(Blowing::Long, hz(n), 0.6, R as u64);
        let mut x = take((0.5 * R) as usize, || wind.run());
        wind.play(Blowing::Long, hz(n), 0.6, R as u64);
        x.extend(take((0.6 * R) as usize, || wind.run()));
        let (_, least) = swing(&x, 0.48, 0.62, 0.01);
        let before = level(&x, 0.3, 0.45);
        assert!(
            least < before - 3.0,
            "{n}: {least} dB at the least, {before} before"
        );
        // (One player: it is no louder than one note.)
        assert!(level(&x, 0.8, 1.1) < before + 1.0);
    }
}

/// A quick note of a tune (an ornament: 0.14 s at the fastest a dungeon
/// synth song goes, a little softer than its note) speaks and is its
/// pitch before it is over, on the instruments that play that theme.
#[test]
fn a_quick_note_speaks_and_is_its_pitch() {
    for (which, patch) in [FLUTE, OBOE, NEY, CLARINET].iter().enumerate() {
        // (From the oboe's lowest notes, where its breath gathers
        // longest.)
        let low = patch.range().0.max(58.0) as i32;
        let top = patch.range().1.min(84.0) as i32;
        for n in (low..low + 4)
            .chain((62..=top).step_by(2))
            .map(|n| n as f32)
        {
            let x = note(*patch, Blowing::Long, n, 0.4, 0.14, 0.3);
            let held = level(&note(*patch, Blowing::Long, n, 0.4, 1.0, 1.0), 0.6, 1.0);
            let (most, _) = swing(&x, 0.04, 0.16, 0.01);
            assert!(
                most > held - 6.0,
                "{which}: {n}: a quick note reaches {most} dB of {held}"
            );
            let off = cents(span(&x, 0.06, 0.15), hz(n));
            assert!(
                off.abs() < 35.0,
                "{which}: {n}: a quick note is {off} cents off"
            );
        }
    }
}

#[test]
fn the_same_seed_is_the_same_sound_at_any_rate_and_nonsense_stays_finite() {
    let sound = |seed: u32| {
        let mut wind = Wind::new(R, NEY, seed);
        wind.play(Blowing::Long, hz(69.0), 0.7, 20_000);
        take(20_000, || wind.run())
    };
    assert_eq!(sound(5), sound(5));
    assert_ne!(sound(5), sound(6));
    for rate in [22_050.0, 48_000.0, 96_000.0] {
        for (patch, n) in [
            (CLARINET, 57.0),
            (CLARINET, 77.0),
            (OBOE, 70.0),
            (FLUTE, 70.0),
            (FLUTE, 80.0),
        ] {
            let mut wind = Wind::new(rate, patch, 1);
            wind.play(Blowing::Long, hz(n), 0.6, rate as u64);
            let x = take(rate as usize, || wind.run());
            let s = &x[(0.6 * rate) as usize..];
            let off = 1200.0 * (loudest(s, rate, hz(n) * 0.8, hz(n) * 1.25) / hz(n)).log2();
            assert!(off.abs() < 8.0, "{n} at {rate}: {off} cents");
            assert!(
                amp_db(rms(s)) > -35.0,
                "{n} at {rate}: {} dB",
                amp_db(rms(s))
            );
        }
    }
    for rate in [f32::NAN, -1.0, 0.0, 1.0, f32::INFINITY] {
        for patch in FAMILY {
            let mut wind = Wind::new(rate, patch, 1);
            let (low, _) = patch.range();
            wind.play(Blowing::Slur, hz(low + 3.0), f32::NAN, u64::MAX);
            wind.play(Blowing::Long, f32::NAN, 0.5, 100);
            wind.play(Blowing::Cut, f32::INFINITY, 0.5, 100);
            wind.play(Blowing::Flutter, -440.0, 2.0, 0);
            wind.play(Blowing::Sung, hz(low + 5.0), -3.0, 0);
            wind.choke();
            wind.play(Blowing::Slur, hz(low + 7.0), 9.0, u64::MAX);
            wind.play(Blowing::Swell, hz(low + 8.0), 1.0, u64::MAX);
            assert!(
                take(3000, || wind.run())
                    .iter()
                    .all(|y| y.is_finite() && y.abs() < 10.0)
            );
        }
    }
}

/// Walls out of reason (not a number, or endless) are a plain bore's:
/// the tube still speaks its note, its feedback never stopped for good.
#[test]
fn walls_out_of_reason_still_let_the_tube_speak() {
    for walls in [f32::NAN, f32::NEG_INFINITY, f32::INFINITY] {
        for patch in [CLARINET, FLUTE] {
            let n = middle(&patch);
            let x = note(
                WindPatch { walls, ..patch },
                Blowing::Long,
                n,
                0.6,
                1.0,
                1.0,
            );
            assert!(x.iter().all(|y| y.is_finite()), "{walls}: not finite");
            let db = level(&x, 0.5, 1.0);
            assert!(db > -35.0, "{walls}: {db} dB");
            assert!(
                cents(span(&x, 0.5, 1.0), hz(n)).abs() < 35.0,
                "{walls}: off"
            );
        }
    }
}

/// The notes on each side of a register's edge, where the tube is at
/// its longest and its shortest for the register and the wrong
/// resonance is nearest: in tune and spoken, blown as hard as can be
/// and as softly.
#[test]
fn the_notes_at_a_registers_edge_speak_their_own_resonance() {
    for (which, patch) in BLOWN.iter().enumerate() {
        let edges = notes(patch, 1).filter(|n| patch.resonance(*n) != patch.resonance(n + 1.0));
        for edge in edges.collect::<Vec<f32>>() {
            for n in [edge - 1.0, edge, edge + 1.0, edge + 2.0] {
                for vel in [0.0, 1.0] {
                    let x = note(*patch, Blowing::Long, n, vel, 1.0, 1.0);
                    let off = cents(span(&x, 0.6, 1.0), hz(n));
                    assert!(
                        off.abs() < 5.0,
                        "{which}: note {n} at {vel} is {off} cents off"
                    );
                    // (Nothing louder an octave, a twelfth or a fifth
                    // away: it is the note that speaks.)
                    let s = span(&x, 0.6, 1.0);
                    let own = at(s, hz(n));
                    for other in [0.5, 2.0 / 3.0, 1.0 / 3.0, 1.5] {
                        let there = at(s, hz(n) * other);
                        assert!(
                            there < 0.1 * own,
                            "{which}: note {n} at {vel}: {there} at {other} of it, {own} at it"
                        );
                    }
                }
            }
        }
    }
}

/// A flute's octave, heard: a note of the second register with its vent
/// shut is no longer the note: the tube speaks near the octave under
/// (untuned: the jet is set for the upper note), which is the tube it
/// is fingered on.
#[test]
fn a_flute_with_its_vent_shut_falls_towards_the_octave_under() {
    for n in [76.0, 80.0] {
        let shut = WindPatch { vent: 1.0, ..FLUTE };
        let x = note(shut, Blowing::Long, n, 0.4, 1.5, 1.5);
        let heard = loudest(span(&x, 1.0, 1.5), R, hz(n) * 0.4, hz(n) * 1.3);
        let off = 1200.0 * (heard / hz(n)).log2();
        assert!(
            (-1400.0..-1000.0).contains(&off),
            "note {n} with its vent shut: {off} cents from it"
        );
    }
}

/// A slur needs somebody blowing. After a choke (and before a sample
/// has been made) nobody is: the slur is a tongued note, with its push.
#[test]
fn a_slur_after_a_choke_is_a_tongued_note() {
    for patch in [FLUTE, CLARINET, OBOE] {
        let n = middle(&patch);
        let mut wind = Wind::new(R, patch, 7);
        wind.play(Blowing::Long, hz(n), 0.0, u64::MAX);
        wind.choke();
        wind.play(Blowing::Slur, hz(n), 0.6, (0.5 * R) as u64);
        let slurred = take((0.5 * R) as usize, || wind.run());
        assert_eq!(slurred, note(patch, Blowing::Long, n, 0.6, 0.5, 0.5));
        // Two notes asked at once, the second a slur: nobody is
        // blowing yet, so both are tongued.
        let mut wind = Wind::new(R, patch, 7);
        wind.play(Blowing::Long, hz(n), 0.6, (0.5 * R) as u64);
        wind.play(Blowing::Slur, hz(n + 4.0), 0.6, (0.5 * R) as u64);
        let both = take((0.5 * R) as usize, || wind.run());
        let s = span(&both, 0.3, 0.5);
        assert!(at(s, hz(n)) > 0.01 && at(s, hz(n + 4.0)) > 0.01, "{n}");
    }
}

/// A short note is short, not accented: no louder than the same note
/// held; and written long it is over all the same: its player is done
/// once the tube has rung out (nothing at all comes out after).
#[test]
fn a_short_note_is_no_louder_and_its_player_is_done_when_it_is_over() {
    for (which, patch) in BLOWN.iter().enumerate() {
        let n = middle(patch);
        let long = note(*patch, Blowing::Long, n, 0.6, 1.0, 1.0);
        let short = note(*patch, Blowing::Staccato, n, 0.6, 10.0, 2.0);
        let (most, _) = swing(&short, 0.0, 0.3, 0.01);
        let (held, _) = swing(&long, 0.0, 1.0, 0.01);
        assert!(
            most < held + 1.0,
            "{which}: a short note at {most} dB, held {held}"
        );
        assert!(
            span(&short, 1.0, 2.0).iter().all(|y| *y == 0.0),
            "{which}: still running"
        );
    }
}

/// How much of `x` is its fast part: the level of the change from one
/// sample to the next against its own level.
fn edge(x: &[f32]) -> f32 {
    let steps: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
    rms(&steps) / rms(x).max(1e-9)
}

/// How a note starts. A tongued flute chiffs: for its first fiftieth
/// of a second there is the jet's noise and no tone yet (as fast as
/// noise is, three times the steady note or more; heard, within 30 dB
/// of the note), and a note sung, begun gently, has less of it. A
/// tongued clarinet's breath is heard before its reed speaks, and the note
/// opens from under its level: Iowa's recorded ones begin 0.1 dB under it
/// played mf and 0.8 dB played ff.
#[test]
fn a_tongued_note_starts_with_a_chiff_or_a_chirp() {
    for (which, patch) in [FLUTE, BANSURI, NEY].iter().enumerate() {
        for n in [patch.range().0 + 5.0, middle(patch)] {
            let tongued = note(*patch, Blowing::Long, n, 0.3, 1.0, 1.0);
            let sung = note(*patch, Blowing::Sung, n, 0.3, 1.0, 1.0);
            let (start, steady) = (
                edge(span(&tongued, 0.0, 0.02)),
                edge(span(&tongued, 0.6, 1.0)),
            );
            assert!(
                start > 3.0 * steady,
                "{which}: {n}: starts at {start}, steady {steady}"
            );
            let (chiff, held) = (level(&tongued, 0.0, 0.02), level(&tongued, 0.6, 1.0));
            assert!(
                chiff > held - 30.0,
                "{which}: {n}: a chiff at {chiff} dB, the note at {held}"
            );
            let gentle = level(&sung, 0.0, 0.02);
            assert!(
                gentle < chiff - 3.0,
                "{which}: {n}: sung starts at {gentle} dB, tongued {chiff}"
            );
        }
    }
    for n in [52.0, 57.0, 62.0, 66.0] {
        for vel in [0.3, 0.5, 0.9] {
            let x = note(CLARINET, Blowing::Long, n, vel, 1.0, 1.0);
            let held = level(&x, 0.6, 1.0);
            let (most, _) = swing(&x, 0.0, 0.3, 0.02);
            assert!(
                most < held + 1.0,
                "clarinet {n} at {vel}: begins at {most} dB, held {held}"
            );
            // In its first 15 ms there is breath, and little of the note.
            let early = span(&x, 0.0, 0.015);
            let near = |x: &[f32]| rms(&edges(x));
            assert!(
                near(early) > 0.1 * near(span(&x, 0.6, 1.0)) && level(&x, 0.0, 0.015) < held - 12.0,
                "clarinet {n} at {vel}: {} of its breath, {} dB of {held}",
                near(early) / near(span(&x, 0.6, 1.0)),
                level(&x, 0.0, 0.015)
            );
        }
    }
}

/// A chanter is not an oboe: over the notes they share (G4 to A5) its
/// wider cone and larger holes give a brighter, harder tone, the middle
/// of its power a fifth of a harmonic higher or more on every note.
#[test]
fn a_chanter_is_brighter_than_an_oboe() {
    for n in (67..=81).step_by(2).map(|n| n as f32) {
        let chanter = note(CHANTER, Blowing::Long, n, 0.5, 1.0, 1.0);
        let oboe = note(OBOE, Blowing::Long, n, 0.5, 1.0, 1.0);
        let (c, o) = (
            bright(span(&chanter, 0.6, 1.0), hz(n)),
            bright(span(&oboe, 0.6, 1.0), hz(n)),
        );
        println!("note {n}: chanter {c}, oboe {o}");
        assert!(c > o + 0.2, "note {n}: chanter {c}, oboe {o}");
    }
}

/// A consort's voices are heard: a middle note of a flute and an oboe (and a
/// horn, [`crate::brass`]) played at a middling velocity has a fifth and more
/// of its power over 1 kHz. (A clarinet has a band for each register.)
#[test]
fn a_consort_voice_has_its_upper_mids() {
    let horn = |n: f32| {
        let mut b = Brass::new(R, BrassPatch::HORN, 7);
        b.play(Breath::Long, hz(n), 0.6, (1.5 * R) as u64);
        take((1.5 * R) as usize, || b.run())
    };
    for (name, x) in [
        ("flute", note(FLUTE, Blowing::Long, 72.0, 0.6, 1.5, 1.5)),
        ("oboe", note(OBOE, Blowing::Long, 72.0, 0.6, 1.5, 1.5)),
        ("horn", horn(58.0)),
    ] {
        let (_, over) = spectrum(span(&x, 0.5, 1.25), R, 1000.0);
        assert!(over > 0.2, "{name}: {over} of it over 1 kHz");
    }
}

/// An unchanged controller need not be sent again after every fingering.
#[test]
fn held_vibrato_survives_a_change_of_note() {
    for patch in [CLARINET, FLUTE] {
        let mut wind = Wind::new(R, patch, 7);
        let pitch = middle(&patch);
        wind.play(Blowing::Long, hz(pitch - 2.0), 0.7, R as u64);
        wind.express(1.0, 0.0, 4.0, 1.0);
        for _ in 0..R as usize {
            wind.run();
        }
        wind.play(Blowing::Long, hz(pitch), 0.7, 2 * R as u64);
        let next = take(2 * R as usize, || wind.run());
        let (most, least) = swing(&next, 1.0, 2.0, 0.02);
        assert!(most - least > 1.5, "held vibrato rocks {} dB", most - least);
    }
}

/// What of `x` changes from sample to sample twice over: its top.
fn edges(x: &[f32]) -> Vec<f32> {
    x.windows(3).map(|w| w[2] - 2.0 * w[1] + w[0]).collect()
}

/// How much of a clarinet's power lies over 1 kHz, by register, played mf: of
/// Iowa's recorded notes the middle one has 0.10 in the low chalumeau (0.01 to
/// 0.27), 0.04 over it (0.01 to 0.13), 0.18 in the throat (0.03 to 0.45), 0.03
/// in the low clarion (0.01 to 0.10) and 0.05 over that (0.01 to 0.29).
fn colours(patch: WindPatch) -> Result<(), String> {
    for (name, notes, most) in [
        ("low chalumeau", [50.0, 53.0, 56.0], 0.2),
        ("chalumeau", [59.0, 62.0, 65.0], 0.15),
        ("throat", [67.0, 69.0, 70.0], 0.35),
        ("low clarion", [71.0, 73.0, 76.0], 0.13),
        ("clarion", [77.0, 79.0, 82.0], 0.15),
    ] {
        let mut over = notes.map(|n| {
            let x = note(patch, Blowing::Long, n, 0.5, 1.5, 1.5);
            spectrum(span(&x, 0.5, 1.25), R, 1000.0).1
        });
        over.sort_by(f32::total_cmp);
        if !(0.005..most).contains(&over[1]) {
            return Err(format!("{name}: {over:?} of it over 1 kHz"));
        }
    }
    Ok(())
}

#[test]
fn a_clarinet_has_the_colours_of_its_registers() {
    colours(CLARINET).unwrap();
    // (One whose holes let everything out is as shrill as this law forbids.)
    let shrill = WindPatch {
        holes: 6000.0,
        walls: 40.0,
        ..CLARINET
    };
    let said = colours(shrill);
    assert!(said.is_err(), "a shrill clarinet passes");
}

/// Nobody is still: a held note of a clarinet wanders by some tenths of a
/// cent to two (Iowa's 0.5 to 1.9), one played by nobody does not.
#[test]
fn a_clarinets_player_is_never_quite_still() {
    let wanders = |patch: WindPatch, n: f32| {
        let x = note(patch, Blowing::Long, n, 0.5, 3.0, 3.0);
        let f = hz(n);
        let p: Vec<f32> = (0..20)
            .map(|k| {
                let at = 0.8 + 0.1 * k as f32;
                let s = span(&x, at, at + 0.2);
                1200.0 * (loudest(s, R, f * 0.99, f * 1.01) / f).log2()
            })
            .collect();
        let middle = mean(&p);
        (p.iter().map(|c| (c - middle).powi(2)).sum::<f32>() / p.len() as f32).sqrt()
    };
    for n in [52.0, 62.0, 74.0] {
        let nobody = WindPatch {
            habits: Habits {
                wanders: 0.0,
                ..CLARINET.habits
            },
            ..CLARINET
        };
        let (somebody, nobody) = (wanders(CLARINET, n), wanders(nobody, n));
        assert!(
            somebody > 0.15 && somebody < 4.0 && nobody < 0.5 * somebody,
            "note {n}: {somebody} cents, {nobody} with nobody there"
        );
    }
}
