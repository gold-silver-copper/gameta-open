//! Plucked strings in courses: what the module's words promise.

use super::*;
use crate::measure::amp_db;
use crate::*;

const R: f32 = 44_100.0;
const LUTES: [(&str, Lute); 4] = [
    ("oud", Lute::OUD),
    ("kanun", Lute::KANUN),
    ("tres", Lute::TRES),
    ("tambura", Lute::TAMBURA),
];

fn note(lute: Lute, pluck: Pluck, n: f32, vel: f32, held: f32, seconds: f32) -> Vec<f32> {
    let mut p = Plucked::new(R, lute, 7);
    p.play(pluck, hz(n), vel, (held * R) as u64, None);
    take((seconds * R) as usize, || p.run())
}

fn span(x: &[f32], from: f32, to: f32) -> &[f32] {
    &x[(from * R) as usize..((to * R) as usize).min(x.len())]
}

fn level(x: &[f32], from: f32, to: f32) -> f32 {
    amp_db(rms(span(x, from, to)))
}

/// `x` under a window that rises and falls (a raised cosine), so that
/// what is read at one pitch is not what a strong partial nearby
/// spills.
fn windowed(x: &[f32]) -> Vec<f32> {
    let n = x.len().max(2) as f32 - 1.0;
    let lift = |k: usize| 0.5 - 0.5 * (std::f32::consts::TAU * k as f32 / n).cos();
    x.iter().enumerate().map(|(k, y)| y * lift(k)).collect()
}

/// A harmonic's strength (dB) over `x`: its power within a few cents
/// of it either way (the note's strings are a few cents apart).
fn harmonic(x: &[f32], f: f32, k: usize) -> f32 {
    let (h, x) = (f * k as f32, windowed(x));
    let lines = (-6..=6).map(|m| h * (1.0 + 0.004 * m as f32 / 6.0));
    let power = lines.map(|l| tone(&x, R, l).powi(2)).sum::<f32>();
    10.0 * power.max(1e-20).log10()
}

/// The strokes in `x`: the times (s) its level, read over 20 ms every
/// 5 ms, rises `by` dB and more over what it was 25 ms before.
pub(super) fn strokes(x: &[f32], by: f32) -> Vec<f32> {
    let (step, wide) = ((0.005 * R) as usize, (0.02 * R) as usize);
    // (Silence before it: a note that begins at once begins.)
    let mut all = vec![0.0f32; 5 * step + wide];
    all.extend(x);
    let count = (all.len() - wide) / step;
    let levels: Vec<f32> = (0..count)
        .map(|k| amp_db(rms(&all[k * step..k * step + wide])).max(-90.0))
        .collect();
    let mut found: Vec<f32> = Vec::new();
    for k in 5..levels.len() {
        let at = (k - 5) as f32 * 0.005;
        let rose = levels[k] > levels[k - 5] + by && levels[k] > -70.0;
        if rose && found.last().is_none_or(|last| at - last > 0.04) {
            found.push(at);
        }
    }
    found
}

/// The notes that begin in `x`: strokes that lift it 6 dB.
fn attacks(x: &[f32]) -> Vec<f32> {
    strokes(x, 6.0)
}

/// An instrument with these courses and the rest of `lute`.
fn strung(lute: Lute, courses: &'static [Course]) -> Lute {
    Lute { courses, ..lute }
}

const fn pair(open: f32, cents: f32) -> Course {
    Course {
        open,
        strings: 2,
        cents,
        octave: false,
    }
}

/// The plectrum's place: the partials that stand still there are not
/// set going. An oud's quill at an eighth of the string: its eighth
/// and sixteenth harmonics lie 12 dB and more under the seventh and
/// the ninth (the fifteenth and the seventeenth); a kanun's picks at a
/// sixth leave out the sixth and the twelfth (the second of them 9 dB
/// and more); a tambura's at a tenth the tenth.
#[test]
fn the_partials_at_the_plectrums_place_are_missing() {
    for (name, lute, n) in [
        ("oud", Lute::OUD, 36.0),
        ("oud", Lute::OUD, 50.0),
        ("kanun", Lute::KANUN, 45.0),
        ("kanun", Lute::KANUN, 57.0),
        ("tambura", Lute::TAMBURA, 50.0),
    ] {
        let gone = (1.0 / lute.plucked_at()).round() as usize;
        let x = note(lute, Pluck::Note, n, 0.8, 2.0, 0.5);
        let s = span(&x, 0.02, 0.4);
        let f = hz(n);
        // (The second such partial a little less: the place is a whole
        // number of samples along the string.)
        for (k, under) in [(gone, 12.0), (2 * gone, 9.0)] {
            let beside = 0.5 * (harmonic(s, f, k - 1) + harmonic(s, f, k + 1));
            let here = harmonic(s, f, k);
            assert!(
                here < beside - under,
                "{name} {n}: harmonic {k} at {here} dB, those beside it {beside}"
            );
        }
    }
}

/// A course is strings on one bridge. Two strings apart in pitch beat
/// as often a second as they are apart in Hz (twice as often twice as
/// far apart); two nearly together fall fast at first (what they do
/// together is given to the bridge) and then ring on slowly (what they
/// do against each other stays): the first third of a second falls
/// half as fast again and more, in dB a second, as the third second
/// (the plectrum meets the two a moment apart, so they never begin
/// quite together). One string alone has one decay.
#[test]
fn a_course_beats_as_its_strings_are_apart_and_decays_in_two_stages() {
    const WIDE: [&[Course]; 2] = [&[pair(57.0, 14.0)], &[pair(57.0, 28.0)]];
    let f = hz(57.0);
    let mut rates = Vec::new();
    for (courses, cents) in WIDE.into_iter().zip([14.0f32, 28.0]) {
        let x = note(
            strung(Lute::KANUN, courses),
            Pluck::Note,
            57.0,
            0.7,
            4.0,
            4.0,
        );
        // (The fundamental's level, a hundred times a second.)
        let step = (0.01 * R) as usize;
        let levels: Vec<f32> = x[(0.2 * R) as usize..]
            .chunks(step)
            .map(|c| harmonic(c, f, 1))
            .collect();
        let mean = levels.iter().sum::<f32>() / levels.len() as f32;
        // (Its fall taken out: what is left is the beat.)
        let n = levels.len() as f32;
        let slope = levels
            .iter()
            .enumerate()
            .map(|(k, l)| (k as f32 - n / 2.0) * (l - mean))
            .sum::<f32>()
            / (n * n * n / 12.0);
        let beat: Vec<f32> = levels
            .iter()
            .enumerate()
            .map(|(k, l)| l - mean - slope * (k as f32 - n / 2.0))
            .collect();
        let rate = loudest(&beat, 100.0, 0.5, 12.0);
        let apart = f * ((cents / 1200.0).exp2() - 1.0);
        assert!(
            (rate / apart - 1.0).abs() < 0.25,
            "{cents} cents apart ({apart} Hz): beats {rate} a second"
        );
        rates.push(rate);
    }
    assert!(rates[1] > 1.6 * rates[0], "{rates:?}");
    const NEAR: &[Course] = &[pair(57.0, 2.0)];
    const ONE: &[Course] = &[Course {
        strings: 1,
        ..pair(57.0, 0.0)
    }];
    let falls = |courses: &'static [Course]| {
        let x = note(
            strung(Lute::KANUN, courses),
            Pluck::Note,
            57.0,
            0.7,
            4.0,
            4.0,
        );
        // (The note's fundamental: what one partial of the pair does.)
        let at = |from: f32, to: f32| harmonic(span(&x, from, to), f, 1);
        let early = (at(0.05, 0.15) - at(0.3, 0.4)) / 0.25;
        let late = (at(2.0, 2.2) - at(2.8, 3.0)) / 0.8;
        (early, late)
    };
    let (early, late) = falls(NEAR);
    assert!(
        early > 1.5 * late && late > 1.0,
        "a pair falls {early} then {late} dB a second"
    );
    let (early, late) = falls(ONE);
    assert!(
        early < 1.5 * late,
        "one string falls {early} then {late} dB a second"
    );
}

/// On a fretless neck a stopped string ends at flesh: the same pitch
/// stopped (D3 on the A string) is over sooner than the open D string
/// (10 dB and more under it a second in) and duller from the start;
/// when its note is over the finger lifts and it is still, while an
/// open string rings on. On frets a stopped string is nearly an open
/// one (within 6 dB a second in).
#[test]
fn a_stopped_string_is_duller_and_shorter_than_an_open_one() {
    const NO_D: &[Course] = &[pair(45.0, 3.0)];
    const ONLY_D: &[Course] = &[pair(50.0, 3.0)];
    for (lute, less) in [(Lute::OUD, true), (Lute::TAMBURA, false)] {
        let open = note(strung(lute, ONLY_D), Pluck::Note, 50.0, 0.7, 3.0, 3.0);
        let stopped = note(strung(lute, NO_D), Pluck::Note, 50.0, 0.7, 3.0, 3.0);
        let (o, s) = (level(&open, 1.0, 1.3), level(&stopped, 1.0, 1.3));
        let f = hz(50.0);
        let bright = |x: &[f32]| centroid(span(x, 0.02, 0.3), R, f);
        if less {
            assert!(s < o - 10.0, "stopped {s} dB, open {o} a second in");
            assert!(
                bright(&stopped) < 0.9 * bright(&open),
                "stopped at {} Hz, open at {}",
                bright(&stopped),
                bright(&open)
            );
        } else {
            assert!((s - o).abs() < 6.0, "on frets: stopped {s} dB, open {o}");
        }
    }
    let after = |n: f32| {
        let x = note(Lute::OUD, Pluck::Note, n, 0.7, 0.5, 1.2);
        level(&x, 0.9, 1.1) - level(&x, 0.3, 0.45)
    };
    assert!(
        after(50.0) > -14.0,
        "an open string let go falls {} dB",
        after(50.0)
    );
    assert!(
        after(52.0) < -30.0,
        "a stopped one falls {} dB",
        after(52.0)
    );
}

/// The body is the instrument's and not the note's: whatever is
/// played, the start of the note rings the box at its own resonances
/// (in the first 0.15 s there is 6 dB and more at each of the first
/// three than half way to the next, where no partial of the note is
/// near either).
#[test]
fn the_body_rings_at_its_own_resonances_whatever_the_note() {
    for (name, lute) in LUTES {
        let body = lute.body();
        let (low, top) = lute.range();
        // (How often each of the three was read: every note of the
        // range that has no partial near it or near what it is read
        // against.)
        let mut read = [0; 3];
        for n in (low as i32..=top as i32).map(|n| n as f32) {
            let x = note(lute, Pluck::Note, n, 0.8, 1.0, 0.15);
            let f = hz(n);
            // (A course in octaves sounds the octave under its note too.)
            let octaves = lute.courses().iter().any(|c| c.octave);
            let f = if octaves { 0.5 * f } else { f };
            let near = |at: f32| ((at / f).round() * f - at).abs() < 0.12 * at;
            let x = windowed(&x);
            for (k, pair) in body.windows(2).take(3).enumerate() {
                let (here, between) = (pair[0], (pair[0] * pair[1]).sqrt());
                if near(here) || near(between) {
                    continue;
                }
                read[k] += 1;
                let (a, b) = (amp_db(tone(&x, R, here)), amp_db(tone(&x, R, between)));
                assert!(
                    a > b + 6.0,
                    "{name} {n}: {a} dB at {here} Hz, {b} at {between}"
                );
            }
        }
        assert!(read.iter().all(|r| *r >= 5), "{name}: read {read:?} times");
    }
}

/// Every note is in tune: every third note of each instrument within 5
/// cents (read over a second, the middle of what its strings sound),
/// and on the oud, whose neck has no frets, the quarter tones between
/// as well. No steady part, nothing over full scale.
#[test]
fn every_note_is_in_tune_and_a_quarter_tone_is_a_place_on_the_neck() {
    for (name, lute) in LUTES {
        let (low, top) = lute.range();
        let mut notes: Vec<f32> = (low as i32..=top as i32)
            .step_by(3)
            .map(|n| n as f32)
            .collect();
        if name == "oud" {
            notes.extend([40.5, 46.5, 51.5, 56.5, 62.5, 70.5]);
        }
        for n in notes {
            let x = note(lute, Pluck::Note, n, 0.7, 2.0, 1.2);
            let s = span(&x, 0.05, 1.05);
            let f = hz(n);
            // (It is a note: its strongest partial of the first three
            // stands 20 dB and more over what lies a semitone to either
            // side of it. A click has no such peak, and reads
            // in tune wherever it is asked.)
            let partial = (1..=3)
                .map(|k| (harmonic(s, f, k), k))
                .fold((f32::MIN, 1), |a, b| if b.0 > a.0 { b } else { a });
            let beside = [-1.0f32, 1.0].map(|by| harmonic(s, f * (by / 12.0).exp2(), partial.1));
            assert!(
                partial.0 > beside[0].max(beside[1]) + 20.0,
                "{name} {n}: no note: {partial:?} against {beside:?}"
            );
            let off = 1200.0 * (middle(s, R, f, 0.02) / f).log2();
            assert!(off.abs() < 5.0, "{name} {n}: {off} cents off");
            let mean = s.iter().sum::<f32>() / s.len() as f32;
            assert!(
                mean.abs() < 1e-3 && x.iter().all(|y| y.abs() < 1.0),
                "{name} {n}"
            );
            assert!(
                level(&x, 0.0, 0.2) > -40.0,
                "{name} {n}: {} dB",
                level(&x, 0.0, 0.2)
            );
        }
        for out in [low - 1.0, top + 1.0] {
            let x = note(lute, Pluck::Note, out, 0.7, 0.3, 0.3);
            assert!(x.iter().all(|y| *y == 0.0), "{name} plays {out}");
        }
    }
}

/// Played harder a note is louder and brighter, strictly at each of
/// five steps.
#[test]
fn louder_is_brighter() {
    for (name, lute) in LUTES {
        let (low, top) = lute.range();
        for n in [low + 2.0, low + 14.0, top - 9.0] {
            let f = hz(n);
            let steps = [0.1, 0.3, 0.5, 0.75, 1.0].map(|vel| {
                let x = note(lute, Pluck::Note, n, vel, 1.0, 0.5);
                (level(&x, 0.0, 0.4), centroid(span(&x, 0.02, 0.4), R, f))
            });
            for pair in steps.windows(2) {
                assert!(
                    pair[1].0 > pair[0].0 && pair[1].1 > pair[0].1,
                    "{name} {n}: (dB, brightness) {steps:?}"
                );
            }
        }
    }
}

/// A tremolo is the plectrum going down and up: a note held a second
/// has ten to fourteen strokes in it, each a new attack, and stops with
/// the note; a plain note has one.
#[test]
fn a_tremolo_is_separate_strokes_for_as_long_as_the_note_is_held() {
    for (name, lute) in LUTES {
        let n = lute.range().0 + 12.0;
        let x = note(lute, Pluck::Tremolo, n, 0.7, 1.0, 1.6);
        // (A stroke is heard as a lift of the sound, 2 dB and more, or
        // on strings that ring still as a lift of its top, which dies
        // between strokes and is new with each: of the sound's change
        // from sample to sample, twice over, 3 dB and more.)
        let change = |x: &[f32]| -> Vec<f32> { x.windows(2).map(|w| w[1] - w[0]).collect() };
        let mut all = strokes(&x, 2.0);
        all.extend(strokes(&change(&change(&x)), 3.0));
        all.sort_by(f32::total_cmp);
        let mut strokes: Vec<f32> = Vec::new();
        for at in all {
            if strokes.last().is_none_or(|last| at - last > 0.045) {
                strokes.push(at);
            }
        }
        assert!(
            (10..=14).contains(&strokes.len()),
            "{name}: strokes at {strokes:?}"
        );
        assert!(strokes.iter().all(|at| *at < 1.02), "{name}: {strokes:?}");
        // (A hand: no two gaps the same.)
        let gaps: Vec<f32> = strokes.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(
            gaps.iter().all(|g| (0.05..0.12).contains(g)),
            "{name}: {gaps:?}"
        );
        let plain = attacks(&note(lute, Pluck::Note, n, 0.7, 1.0, 1.6));
        assert_eq!(plain.len(), 1, "{name}: a note's attacks at {plain:?}");
    }
}

/// Two notes one after another on `lute`, the second plucked as
/// `pluck`, each 0.5 s: the sound.
fn two(lute: Lute, pluck: Pluck, from: f32, to: f32) -> Vec<f32> {
    let mut p = Plucked::new(R, lute, 7);
    p.play(Pluck::Note, hz(from), 0.7, (0.5 * R) as u64, None);
    let mut x = take((0.5 * R) as usize, || p.run());
    p.play(pluck, hz(to), 0.7, (0.5 * R) as u64, None);
    x.extend(take((0.7 * R) as usize, || p.run()));
    x
}

/// A slide is the finger moved along the ringing string, a hammered
/// note a finger come down on it: no second attack either way, and the
/// string is at the new note after (within 6 cents); a slide goes
/// through the pitches between, a hammered note is there at once. A
/// plain second note is a second attack. A kanun has no neck: a slide
/// on it is a note. (With nothing to go on from: the tests below.)
#[test]
fn a_slide_and_a_hammered_note_have_no_second_attack() {
    for lute in [Lute::OUD, Lute::TAMBURA] {
        let (from, to) = (lute.courses()[1].open + 3.0, lute.courses()[1].open + 5.0);
        let f = hz(to);
        for pluck in [Pluck::Slide, Pluck::Hammer] {
            let x = two(lute, pluck, from, to);
            let found = attacks(&x);
            assert_eq!(found.len(), 1, "{pluck:?}: attacks at {found:?}");
            let after = span(&x, 0.7, 1.0);
            let off = 1200.0 * (middle(after, R, f, 0.02) / f).log2();
            assert!(off.abs() < 6.0, "{pluck:?}: {off} cents off after");
            // (40 ms in: a slide is on its way, a hammered note there.)
            let early = span(&x, 0.52, 0.56);
            let at = 1200.0 * (loudest(early, R, hz(from) * 0.97, f * 1.03) / f).log2();
            match pluck {
                Pluck::Slide => assert!((-190.0..-20.0).contains(&at), "a slide at {at} cents"),
                _ => assert!(at.abs() < 40.0, "a hammered note at {at} cents"),
            }
        }
        assert_eq!(attacks(&two(lute, Pluck::Note, from, to)).len(), 2);
    }
    let x = two(Lute::KANUN, Pluck::Slide, 60.0, 62.0);
    assert_eq!(attacks(&x).len(), 2, "a kanun slides");
}

/// A muted stroke is short and dull; notes struck together are
/// strummed across the courses from the lowest (each begins after the
/// one under it, some thousandths of a second apart); a second note on
/// a course takes the string from the first.
#[test]
fn a_muted_stroke_a_strum_and_one_note_a_course() {
    for (name, lute) in LUTES {
        let n = lute.range().0 + 10.0;
        let (plain, muted) = (
            note(lute, Pluck::Note, n, 0.7, 1.0, 1.0),
            note(lute, Pluck::Muted, n, 0.7, 1.0, 1.0),
        );
        assert!(
            level(&muted, 0.4, 0.6) < level(&plain, 0.4, 0.6) - 15.0,
            "{name}"
        );
        let bright = |x: &[f32]| centroid(span(x, 0.02, 0.2), R, hz(n));
        assert!(bright(&muted) < 0.8 * bright(&plain), "{name}");
    }
    // The oud's open courses struck at once: each its own, in order.
    let opens = [41.0, 45.0, 50.0, 55.0, 60.0];
    let begun = |only: f32| {
        let mut p = Plucked::new(R, Lute::OUD, 7);
        for n in opens.iter().rev().filter(|n| **n == only) {
            p.play(Pluck::Note, hz(*n), 0.7, R as u64, None);
        }
        take(R as usize / 2, || p.run())
    };
    let mut p = Plucked::new(R, Lute::OUD, 7);
    for n in opens.iter().rev() {
        p.play(Pluck::Note, hz(*n), 0.7, R as u64, None);
    }
    let chord = take(R as usize / 2, || p.run());
    let first = |x: &[f32]| x.iter().position(|y| y.abs() > 1e-5).unwrap();
    assert_eq!(
        first(&chord),
        first(&begun(41.0)),
        "the lowest course first"
    );
    let s = span(&chord, 0.1, 0.5);
    for n in opens {
        // (Any of its first three partials: a low string's first is
        // little, plucked near the bridge.)
        let here = (1..=3)
            .map(|k| harmonic(s, hz(n), k))
            .fold(f32::MIN, f32::max);
        assert!(here > -50.0, "note {n} at {here} dB in the chord");
    }
    // (The top course is the last: four courses' time after the first.)
    let mut p = Plucked::new(R, Lute::OUD, 7);
    p.play(Pluck::Note, hz(60.0), 0.7, R as u64, None);
    p.play(Pluck::Note, hz(41.0), 0.7, R as u64, None);
    let both = take(R as usize / 10, || p.run());
    let late = (0..both.len())
        .find(|k| (both[*k] - begun(41.0)[*k]).abs() > 1e-6)
        .unwrap();
    assert!(
        (0.008..0.02).contains(&(late as f32 / R)),
        "the top course {late} samples late"
    );
    // E3 then F3: both on the D course; the E is gone when the F sounds.
    let x = two(Lute::OUD, Pluck::Note, 52.0, 53.0);
    let s = span(&x, 0.7, 1.0);
    let of = |n: f32| {
        (1..=3)
            .map(|k| harmonic(s, hz(n), k))
            .fold(f32::MIN, f32::max)
    };
    let (e, f) = (of(52.0), of(53.0));
    assert!(e < f - 25.0, "E at {e} dB under an F at {f}");
}

/// The instruments are told apart, and from a guitar, on one note (C4
/// at one velocity): the oud is the darkest (its brightness under 0.8
/// of the kanun's, the tres's and the tambura's) and the shortest (a
/// second in, 6 dB and more under the kanun and 3 under the tres: gut
/// stopped by a finger against open nylon and fretted steel); and a guitar's string with no amp is brighter than an
/// oud by a quarter and more and has no pair's beat.
#[test]
fn the_instruments_differ_from_each_other_and_from_a_guitar() {
    let f = hz(62.0);
    let heard = |lute: Lute| note(lute, Pluck::Note, 62.0, 0.7, 2.0, 2.0);
    let read = |x: &[f32]| {
        (
            centroid(span(x, 0.02, 0.4), R, f),
            level(x, 1.0, 1.2) - level(x, 0.0, 0.2),
        )
    };
    let [oud, kanun, tres, tambura] =
        [Lute::OUD, Lute::KANUN, Lute::TRES, Lute::TAMBURA].map(|l| read(&heard(l)));
    println!(
        "differ: (brightness Hz, dB a second in) oud {oud:?} kanun {kanun:?} tres {tres:?} tambura {tambura:?}"
    );
    for (name, other) in [("kanun", kanun), ("tres", tres), ("tambura", tambura)] {
        assert!(
            oud.0 < 0.8 * other.0,
            "the oud at {} Hz, the {name} at {}",
            oud.0,
            other.0
        );
    }
    assert!(
        oud.1 < kanun.1 - 6.0 && oud.1 < tres.1 - 3.0,
        "{oud:?} {kanun:?} {tres:?}"
    );
    assert!(
        tambura.0 > 1.1 * tres.0 || tambura.1 < tres.1 - 3.0,
        "{tambura:?} {tres:?}"
    );
    let clean = GuitarPatch {
        voicing: None,
        double: 0.0,
        ..GuitarPatch::RHYTHM
    };
    let mut guitar = Guitar::for_node(R, clean, 40.0, 7, 8);
    guitar.start(1, Touch::Picked, (f, 0.7), 2 * R as u64, false, 0);
    let g = take(2 * R as usize, || guitar.run_takes()[0]);
    let guitar = read(&g);
    println!("differ: guitar {guitar:?}");
    assert!(
        guitar.0 > 1.25 * oud.0,
        "a guitar at {} Hz, the oud at {}",
        guitar.0,
        oud.0
    );
}

/// Ten notes on a kanun, a choke, the same seed the same instrument;
/// any rate and nonsense.
#[test]
fn many_notes_a_choke_the_same_again_and_nonsense() {
    let played = |seed: u32| {
        let mut p = Plucked::new(R, Lute::KANUN, seed);
        for k in 0..10 {
            p.play(
                Pluck::Note,
                hz(48.0 + 3.0 * k as f32),
                0.7,
                2 * R as u64,
                None,
            );
        }
        let x = take(R as usize, || p.run());
        p.choke();
        (x, take(R as usize, || p.run()))
    };
    let (x, tail) = played(3);
    for k in 0..10 {
        let f = hz(48.0 + 3.0 * k as f32);
        let here = amp_db(tone(
            span(&x, 0.1, 1.0),
            R,
            loudest(span(&x, 0.1, 1.0), R, f * 0.99, f * 1.01),
        ));
        assert!(here > -60.0, "note {k} at {here} dB");
    }
    assert!(amp_db(rms(&tail[(0.5 * R) as usize..])) < -70.0);
    assert_eq!(played(3).0, x);
    assert!(x.iter().all(|y| y.abs() < 1.0));
    for rate in [8000.0, 22_050.0, 48_000.0, 96_000.0, 192_000.0] {
        for (name, lute) in LUTES {
            let n = lute.range().0 + 12.0;
            let mut p = Plucked::new(rate, lute, 1);
            p.play(Pluck::Note, hz(n), 0.7, 2 * rate as u64, None);
            let x = take(rate as usize, || p.run());
            let s = &x[(0.05 * rate) as usize..];
            // (A note, before its tuning is read: its strongest partial
            // of the first three 20 dB over what lies a semitone either
            // side. A click reads in tune anywhere.)
            let part = |f: f32| {
                let w = windowed(s);
                let lines = (-6..=6).map(|m| f * (1.0 + 0.004 * m as f32 / 6.0));
                10.0 * lines
                    .map(|l| tone(&w, rate, l).powi(2))
                    .sum::<f32>()
                    .max(1e-20)
                    .log10()
            };
            let k = (1..=3).fold(1, |best, k| {
                if part(hz(n) * k as f32) > part(hz(n) * best as f32) {
                    k
                } else {
                    best
                }
            });
            let f = hz(n) * k as f32;
            let beside = part(f * (1.0f32 / 12.0).exp2()).max(part(f * (-1.0f32 / 12.0).exp2()));
            assert!(part(f) > beside + 20.0, "{name} at {rate}: no note");
            let off = 1200.0 * (middle(s, rate, hz(n), 0.02) / hz(n)).log2();
            assert!(off.abs() < 8.0, "{name} at {rate}: {off} cents");
            assert!(
                x.iter().all(|y| y.is_finite() && y.abs() < 2.0),
                "{name} at {rate}"
            );
        }
    }
    for rate in [f32::NAN, -1.0, 0.0, 1.0, f32::INFINITY] {
        for (_, lute) in LUTES {
            let mut p = Plucked::new(rate, lute, 1);
            let low = lute.range().0;
            p.play(Pluck::Slide, hz(low + 3.0), f32::NAN, u64::MAX, None);
            p.play(Pluck::Note, f32::NAN, 0.5, 100, None);
            p.play(Pluck::Tremolo, f32::INFINITY, 0.5, 100, None);
            p.play(Pluck::Hammer, -440.0, 2.0, 0, None);
            p.play(Pluck::Muted, hz(low + 5.0), -3.0, 0, None);
            p.play(Pluck::Tremolo, hz(low + 7.0), 9.0, u64::MAX, None);
            for k in 0..40 {
                p.play(Pluck::Note, hz(low + k as f32), 1.0, 1, None);
            }
            assert!(
                take(3000, || p.run())
                    .iter()
                    .all(|y| y.is_finite() && y.abs() < 10.0)
            );
            p.choke();
            assert!(take(3000, || p.run()).iter().all(|y| y.is_finite()));
        }
    }
    let _ = Neck::Fretless;
}

/// A box gives the air no steady push: chords struck again and again
/// for ten seconds leave the sound's mean at nothing (under a ten
/// thousandth of full scale).
#[test]
fn chords_struck_again_and_again_leave_no_steady_part() {
    for (name, lute) in LUTES {
        let low = lute.range().0;
        let mut p = Plucked::new(R, lute, 1);
        let mut x = Vec::new();
        for _ in 0..20 {
            for up in [7.0, 14.0, 19.0, 24.0] {
                p.play(Pluck::Note, hz(low + up), 0.7, R as u64 / 2, None);
            }
            x.extend(take(R as usize / 2, || p.run()));
        }
        let mean = x.iter().sum::<f32>() / x.len() as f32;
        assert!(mean.abs() < 1e-4, "{name}: a mean of {mean}");
    }
}

// ---- who plays which note (the first review) ----

fn ran(p: &mut Plucked, seconds: f32) -> Vec<f32> {
    take((seconds * R) as usize, || p.run())
}

/// The notes the courses that sound are on, lowest first.
fn on(p: &Plucked) -> Vec<f32> {
    let mut notes: Vec<f32> = p.courses().into_iter().map(|(n, _)| n).collect();
    notes.sort_by(f32::total_cmp);
    notes
}

/// A kanun has one course for a pitch: a note played again while it
/// rings is plucked on the course that has it (one course sounds, not
/// two), a muted repeat mutes it, and ten repeats take no other note's
/// course.
#[test]
fn a_kanun_plays_a_pitch_again_on_the_course_tuned_to_it() {
    let mut p = Plucked::new(R, Lute::KANUN, 7);
    p.play(Pluck::Note, hz(55.0), 0.7, 4 * R as u64, None);
    let _ = ran(&mut p, 0.1);
    for _ in 0..10 {
        p.play(Pluck::Note, hz(60.0), 0.7, R as u64, None);
        let _ = ran(&mut p, 0.2);
        assert_eq!(on(&p), [55.0, 60.0]);
    }
    p.play(Pluck::Tremolo, hz(60.0), 0.7, R as u64, None);
    let _ = ran(&mut p, 0.02);
    p.play(Pluck::Note, hz(60.0), 0.7, R as u64, None);
    let _ = ran(&mut p, 0.3);
    assert_eq!(on(&p), [55.0, 60.0]);
    // A muted repeat: the bright one does not ring on under it.
    let repeat = |pluck: Pluck| {
        let mut p = Plucked::new(R, Lute::KANUN, 7);
        p.play(Pluck::Note, hz(60.0), 0.7, R as u64, None);
        let _ = ran(&mut p, 0.3);
        p.play(pluck, hz(60.0), 0.7, R as u64, None);
        let x = ran(&mut p, 1.0);
        level(&x, 0.5, 0.8)
    };
    let (muted, plain) = (repeat(Pluck::Muted), repeat(Pluck::Note));
    assert!(
        muted < plain - 15.0,
        "muted again {muted} dB, plucked again {plain}"
    );
}

/// A strum goes up by pitch on every instrument: of notes struck
/// together the lowest is met first and each higher one later, also on
/// a kanun (whose courses are in no order) and with other courses
/// ringing.
#[test]
fn a_strum_goes_from_the_lowest_note_up_on_every_instrument() {
    for (name, lute) in LUTES {
        let low = lute.range().0;
        let chord = [low + 19.0, low + 7.0, low + 14.0, low + 24.0];
        for ringing in [false, true] {
            let mut p = Plucked::new(R, lute, 7);
            if ringing {
                p.play(Pluck::Note, hz(low + 16.0), 0.7, R as u64, None);
                p.play(Pluck::Note, hz(low + 9.0), 0.7, R as u64, None);
                let _ = ran(&mut p, 0.2);
            }
            for n in chord {
                p.play(Pluck::Note, hz(n), 0.7, R as u64, None);
            }
            let _ = p.run();
            let mut waits: Vec<(f32, u32)> = p
                .courses()
                .into_iter()
                .filter_map(|(n, wait)| Some((n, wait?)))
                .collect();
            waits.sort_by(|a, b| a.0.total_cmp(&b.0));
            // (A tres has three courses: three of the four are played.)
            assert!(waits.len() >= 3, "{name}: {waits:?}");
            for pair in waits.windows(2) {
                assert!(
                    pair[0].1 < pair[1].1,
                    "{name} (ringing {ringing}): {waits:?}"
                );
            }
        }
    }
}

/// A slide and a hammered note go on with the note they continue: the
/// nearest note that rings, on its own course. After a strum of a low
/// open string and a melody note, a slide moves the melody and leaves
/// the drone; asked in the same sample as another note, it is still
/// heard; with nothing it can follow it is a plucked note.
#[test]
fn a_slide_follows_the_nearest_note_that_rings() {
    for (name, lute) in [
        ("oud", Lute::OUD),
        ("tres", Lute::TRES),
        ("tambura", Lute::TAMBURA),
    ] {
        let low = lute.courses()[0].open;
        let top = lute.courses()[lute.courses().len() - 1].open;
        for pluck in [Pluck::Slide, Pluck::Hammer] {
            let mut p = Plucked::new(R, lute, 7);
            p.play(Pluck::Note, hz(low), 0.7, 2 * R as u64, None);
            p.play(Pluck::Note, hz(top + 4.0), 0.7, 2 * R as u64, None);
            let mut x = ran(&mut p, 0.3);
            p.play(pluck, hz(top + 5.0), 0.7, R as u64, None);
            x.extend(ran(&mut p, 0.3));
            assert_eq!(on(&p), [low, top + 5.0], "{name} {pluck:?}");
            // (No attack after the strum's own.)
            let late: Vec<f32> = attacks(&x).into_iter().filter(|at| *at > 0.25).collect();
            assert!(late.is_empty(), "{name} {pluck:?}: {late:?}");
        }
        // The same sample as another note: both are heard.
        let mut p = Plucked::new(R, lute, 7);
        p.play(Pluck::Note, hz(top), 0.7, 2 * R as u64, None);
        let _ = ran(&mut p, 0.3);
        p.play(Pluck::Note, hz(top + 4.0), 0.7, R as u64, None);
        p.play(Pluck::Slide, hz(top + 1.0), 0.7, R as u64, None);
        let x = ran(&mut p, 0.4);
        let s = span(&x, 0.15, 0.4);
        for n in [top + 4.0, top + 1.0] {
            let here = (1..=3)
                .map(|k| harmonic(s, hz(n), k))
                .fold(f32::MIN, f32::max);
            assert!(here > -55.0, "{name}: note {n} at {here} dB");
        }
        // Nothing rings: a slide is a plucked note, at its pitch at once.
        let x = note(lute, Pluck::Slide, top + 3.0, 0.7, 0.5, 0.5);
        assert_eq!(attacks(&x).len(), 1, "{name}");
        let f = hz(top + 3.0);
        let early = 1200.0 * (middle(span(&x, 0.0, 0.06), R, f, 0.05) / f).log2();
        assert!(
            early.abs() < 25.0,
            "{name}: a slide from nothing begins {early} cents off"
        );
    }
}

/// A note's end and a hush end a slide: a note let go 10 ms into its
/// slide is still half a second on (40 dB down), so is one hushed, and
/// after a hush a slide is a plucked note (nothing is followed).
#[test]
fn a_notes_end_and_a_hush_end_a_slide() {
    for (name, lute) in NECKED {
        let open = lute.courses()[2].open;
        for hushed in [false, true] {
            let mut p = Plucked::new(R, lute, 7);
            p.play(Pluck::Note, hz(open + 2.0), 0.7, R as u64 / 2, None);
            let before = ran(&mut p, 0.3);
            let hold = if hushed { R as u64 } else { (0.01 * R) as u64 };
            p.play(Pluck::Slide, hz(open + 4.0), 0.7, hold, None);
            let _ = ran(&mut p, 0.01);
            if hushed {
                p.choke();
            }
            let after = ran(&mut p, 0.8);
            let fell = level(&after, 0.5, 0.8) - level(&before, 0.2, 0.3);
            assert!(
                fell < -40.0,
                "{name} (hushed {hushed}): {fell} dB half a second on"
            );
            if hushed {
                p.play(Pluck::Slide, hz(open + 7.0), 0.7, R as u64, None);
                let x = ran(&mut p, 0.3);
                assert_eq!(
                    attacks(&x).len(),
                    1,
                    "{name}: after a hush a slide is plucked"
                );
                assert_eq!(on(&p), [open + 7.0], "{name}");
            }
        }
    }
}

/// The flesh on a string is laid for each note: a stopped note is as
/// bright after another stopped note on its course as from silence
/// (within a twentieth), on the oud and muted on the tambura and the
/// kanun.
#[test]
fn a_stopped_or_muted_note_is_as_dull_whatever_was_played_before() {
    for (name, lute, pluck, first, then) in [
        ("oud", Lute::OUD, Pluck::Note, 61.0, 79.0),
        ("oud", Lute::OUD, Pluck::Note, 79.0, 61.0),
        ("tambura", Lute::TAMBURA, Pluck::Muted, 64.0, 83.0),
        ("kanun", Lute::KANUN, Pluck::Muted, 50.0, 80.0),
    ] {
        let f = hz(then);
        let heard = |before: Option<f32>| {
            // (A kanun's one course: so that the second note has the
            // first one's strings.)
            let lute = match lute.neck() {
                Neck::Open(_) => Lute {
                    neck: Neck::Open(1),
                    ..lute
                },
                _ => lute,
            };
            let mut p = Plucked::new(R, lute, 7);
            if let Some(n) = before {
                p.play(pluck, hz(n), 0.7, R as u64 / 4, None);
                let _ = ran(&mut p, 4.0);
            }
            p.play(pluck, f, 0.7, R as u64, None);
            let x = ran(&mut p, 0.3);
            (centroid(span(&x, 0.01, 0.2), R, f), level(&x, 0.05, 0.25))
        };
        let (after, alone) = (heard(Some(first)), heard(None));
        assert!(
            (after.0 / alone.0 - 1.0).abs() < 0.05 && (after.1 - alone.1).abs() < 1.0,
            "{name} {then} after {first}: {after:?}, from silence {alone:?}"
        );
    }
}

/// Played with no force, nothing sounds.
#[test]
fn a_note_of_no_velocity_is_silence() {
    for (name, lute) in LUTES {
        let n = lute.range().0 + 12.0;
        for pluck in [Pluck::Note, Pluck::Tremolo, Pluck::Muted] {
            let x = note(lute, pluck, n, 0.0, 0.5, 0.5);
            assert!(x.iter().all(|y| *y == 0.0), "{name} {pluck:?}");
        }
    }
}

/// One note let go is that note: an oud's low C drones, E3 and then F3
/// are played on the D course while the E is still written; the E let
/// go (its note taken away) stops nothing, for the F has its string.
/// Of two tremolos at once the one let go stops and the other is
/// picked on; of a note and a muted note on a kanun's two pitches a
/// quarter tone apart, the one asked.
#[test]
fn one_note_let_go_is_that_note_and_no_other() {
    let mut p = Plucked::new(R, Lute::OUD, 7);
    p.play(Pluck::Note, hz(36.0), 0.7, 4 * R as u64, None);
    p.play(Pluck::Note, hz(52.0), 0.7, 2 * R as u64, Some(52));
    let _ = ran(&mut p, 0.3);
    p.play(Pluck::Note, hz(53.0), 0.7, 2 * R as u64, None);
    let _ = ran(&mut p, 0.2);
    // (53 took 52's course: 52 has no string to let go.)
    assert!(!p.release_note(52));
    let x = ran(&mut p, 0.5);
    assert_eq!(on(&p), [36.0, 53.0]);
    let untouched = {
        let mut p = Plucked::new(R, Lute::OUD, 7);
        p.play(Pluck::Note, hz(36.0), 0.7, 4 * R as u64, None);
        p.play(Pluck::Note, hz(52.0), 0.7, 2 * R as u64, None);
        let _ = ran(&mut p, 0.3);
        p.play(Pluck::Note, hz(53.0), 0.7, 2 * R as u64, None);
        let _ = ran(&mut p, 0.2);
        ran(&mut p, 0.5)
    };
    assert!(
        x == untouched,
        "letting go of a note that is gone changed the sound"
    );
    // Two tremolos: the one let go has no more strokes.
    let mut p = Plucked::new(R, Lute::OUD, 7);
    p.play(Pluck::Tremolo, hz(50.0), 0.7, 3 * R as u64, Some(50));
    p.play(Pluck::Tremolo, hz(55.0), 0.7, 3 * R as u64, None);
    let both = ran(&mut p, 0.5);
    assert!(p.release_note(50));
    let x = ran(&mut p, 1.0);
    let s = span(&x, 0.5, 1.0);
    let of = |s: &[f32], n: f32| {
        (1..=3)
            .map(|k| harmonic(s, hz(n), k))
            .fold(f32::MIN, f32::max)
    };
    // (The D is gone: 25 dB and more under what it was while both
    // were picked, and under the G.)
    let was = of(span(&both, 0.2, 0.5), 50.0);
    assert!(
        of(s, 50.0) < was - 25.0 && of(s, 50.0) < of(s, 55.0) - 10.0,
        "D at {} dB (it was {was}), G at {}",
        of(s, 50.0),
        of(s, 55.0)
    );
    let change = |x: &[f32]| -> Vec<f32> { x.windows(2).map(|w| w[1] - w[0]).collect() };
    assert!(
        strokes(&change(&change(s)), 3.0).len() >= 4,
        "the G is picked on"
    );
    // A quarter tone apart: the one asked.
    let mut p = Plucked::new(R, Lute::KANUN, 7);
    p.play(Pluck::Note, hz(60.0), 0.7, 3 * R as u64, None);
    p.play(Pluck::Note, hz(60.5), 0.7, 3 * R as u64, Some(605));
    let _ = ran(&mut p, 0.3);
    assert!(p.release_note(605));
    let _ = ran(&mut p, 0.5);
    assert_eq!(on(&p), [60.0]);
}

/// A tres's melody is in octaves: a single note on its G and E courses
/// (from E4 up, but the notes its C course has) sounds with the octave
/// under it, 20 dB and more over where a unison pair has nothing.
#[test]
fn a_tres_sounds_its_octave_strings_under_a_melody() {
    for (n, octaves) in [(62.0, false), (65.0, true), (69.0, true), (76.0, true)] {
        let x = note(Lute::TRES, Pluck::Note, n, 0.7, 1.0, 0.6);
        let s = span(&x, 0.05, 0.5);
        let (under, at) = (harmonic(s, hz(n - 12.0), 1), harmonic(s, hz(n), 1));
        assert_eq!(
            under > at - 25.0,
            octaves,
            "{n}: {under} dB an octave under, {at} at it"
        );
    }
}

/// An oud's open string is short too against a kanun's string of the
/// same pitch: half a second in it has fallen further.
#[test]
fn an_ouds_open_string_falls_faster_than_a_kanuns() {
    for n in [50.0, 55.0, 60.0] {
        let fall = |lute: Lute| {
            let x = note(lute, Pluck::Note, n, 0.7, 2.0, 1.0);
            level(&x, 0.5, 0.7) - level(&x, 0.0, 0.1)
        };
        let (oud, kanun) = (fall(Lute::OUD), fall(Lute::KANUN));
        assert!(
            oud < kanun - 2.0,
            "{n}: the oud falls {oud} dB, the kanun {kanun}"
        );
    }
}

// ---- edges (the second review) ----

const NECKED: [(&str, Lute); 3] = [
    ("oud", Lute::OUD),
    ("tres", Lute::TRES),
    ("tambura", Lute::TAMBURA),
];

/// What a slide or a hammered note goes on with is the nearest note
/// that rings, where it sounds now, and nothing else: if that note's
/// course has not the new pitch (it is under its open string) the note
/// is plucked, and the low string that drones under the melody is
/// never bent to it; an open string that still rings is gone on from
/// after any rest; while one slide is on its way a second goes on from
/// where the first is, not from where it is going.
#[test]
fn a_slide_never_takes_the_drone_for_the_melody() {
    for (name, lute) in NECKED {
        let courses = lute.courses();
        let (low, top) = (courses[0].open, courses[courses.len() - 1].open);
        for pluck in [Pluck::Slide, Pluck::Hammer] {
            // A drone, a melody note on the top course, then a note
            // under that course's open string: plucked, on another
            // course, the drone where it was.
            let mut p = Plucked::new(R, lute, 7);
            p.play(Pluck::Note, hz(low), 0.7, 4 * R as u64, None);
            p.play(Pluck::Note, hz(top + 1.0), 0.7, R as u64, None);
            let _ = ran(&mut p, 0.3);
            p.play(pluck, hz(top - 1.0), 0.7, R as u64, None);
            let _ = p.run();
            // (The plectrum is on its way to it, or has met its first
            // string: it is plucked.)
            let struck = p.courses().into_iter().find(|(n, _)| *n == top - 1.0);
            let _ = ran(&mut p, 0.3);
            let now = on(&p);
            assert!(
                now.contains(&low) && now.contains(&(top - 1.0)) && struck.is_some(),
                "{name} {pluck:?}: {now:?}"
            );
            // A short open note, a rest, then a slide up from it: the
            // open string rings still and is gone on from.
            let mut p = Plucked::new(R, lute, 7);
            p.play(Pluck::Note, hz(low), 0.7, 4 * R as u64, None);
            p.play(Pluck::Note, hz(top), 0.7, (0.1 * R) as u64, None);
            let _ = ran(&mut p, 0.4);
            p.play(pluck, hz(top + 2.0), 0.7, R as u64, None);
            let _ = p.run();
            // (No plectrum is on its way to any course.)
            let struck = p
                .courses()
                .into_iter()
                .filter(|(_, wait)| wait.is_some())
                .count();
            assert_eq!(struck, 0, "{name} {pluck:?}: no stroke");
            let _ = ran(&mut p, 0.3);
            assert_eq!(on(&p), [low, top + 2.0], "{name} {pluck:?}: after a rest");
        }
        // A second slide while the first is on its way.
        let mid = courses[courses.len() - 2].open;
        let mut p = Plucked::new(R, lute, 7);
        p.play(Pluck::Note, hz(mid), 0.7, 4 * R as u64, None);
        p.play(Pluck::Note, hz(top + 2.0), 0.7, 4 * R as u64, None);
        let _ = ran(&mut p, 0.3);
        p.play(Pluck::Slide, hz(top + 12.0), 0.7, R as u64, None);
        let _ = ran(&mut p, 0.01);
        p.play(Pluck::Slide, hz(top + 3.0), 0.7, R as u64, None);
        let _ = ran(&mut p, 0.3);
        assert_eq!(on(&p), [mid, top + 3.0], "{name}: the second slide");
        // A note too far from anything that rings is plucked: the
        // drone is not slid an octave and more.
        let mut p = Plucked::new(R, lute, 7);
        p.play(Pluck::Note, hz(low), 0.7, 4 * R as u64, None);
        let _ = ran(&mut p, 0.3);
        p.play(Pluck::Slide, hz(low + 14.0), 0.7, R as u64, None);
        let _ = ran(&mut p, 0.3);
        assert_eq!(on(&p), [low, low + 14.0], "{name}: too far to slide");
    }
}

/// A kanun has one course for a pitch within a moment too: a note and
/// a muted note of one pitch struck together are one course, the one
/// struck last (muted: no bright note rings under it).
#[test]
fn two_kanun_notes_of_one_pitch_struck_together_are_one_course() {
    let mut p = Plucked::new(R, Lute::KANUN, 7);
    p.play(Pluck::Note, hz(60.0), 0.7, R as u64, None);
    p.play(Pluck::Muted, hz(60.0), 0.7, R as u64, None);
    p.play(Pluck::Note, hz(64.0), 0.7, R as u64, None);
    let mut x = ran(&mut p, 0.05);
    let now = on(&p);
    assert_eq!(now.iter().filter(|n| **n == 60.0).count(), 1, "{now:?}");
    x.extend(ran(&mut p, 0.75));
    let s = span(&x, 0.5, 0.8);
    let of = |n: f32| {
        (1..=3)
            .map(|k| harmonic(s, hz(n), k))
            .fold(f32::MIN, f32::max)
    };
    assert!(
        of(60.0) < of(64.0) - 15.0,
        "the muted C at {} dB, the E at {}",
        of(60.0),
        of(64.0)
    );
}

/// A string is stopped until the finger has left it: a slide down to
/// the open string let go a hundredth of a second in, with the finger
/// still on its way, is still (40 dB down half a second on); slid all
/// the way, the open string rings on.
#[test]
fn a_slide_to_an_open_string_let_go_on_the_way_is_stopped() {
    for (name, lute) in NECKED {
        let top = lute.courses()[lute.courses().len() - 1].open;
        let fell = |held: f32| {
            let mut p = Plucked::new(R, lute, 7);
            p.play(Pluck::Note, hz(top + 2.0), 0.7, R as u64 / 2, None);
            let before = ran(&mut p, 0.3);
            p.play(Pluck::Slide, hz(top), 0.7, (held * R) as u64, None);
            let after = ran(&mut p, 0.9);
            level(&after, 0.6, 0.9) - level(&before, 0.2, 0.3)
        };
        assert!(
            fell(0.01) < -40.0,
            "{name}: let go on the way, {} dB",
            fell(0.01)
        );
        assert!(
            fell(0.5) > -25.0,
            "{name}: slid to the open string, {} dB",
            fell(0.5)
        );
    }
}

/// A strum takes no longer than its shortest note: every note of a
/// chord is plucked while it is written, however short (a chord of 64
/// samples is struck within them, plain and tremolo alike, and nothing
/// is plucked after); a chord held longer is strummed at its pace.
#[test]
fn a_strum_is_over_within_its_shortest_note() {
    for (name, lute) in LUTES {
        let low = lute.range().0;
        let chord = [low + 7.0, low + 14.0, low + 19.0];
        for pluck in [Pluck::Note, Pluck::Tremolo] {
            // (The second string of a pair is met a moment after the
            // first: two thousandths of a second at the most.)
            let pair = R as u32 / 500;
            for (held, most) in [(64u64, 64 + pair), (R as u64, R as u32 / 8)] {
                let mut p = Plucked::new(R, lute, 7);
                for n in chord {
                    p.play(pluck, hz(n), 0.7, held, None);
                }
                let _ = p.run();
                let waits: Vec<u32> = p.courses().into_iter().filter_map(|(_, w)| w).collect();
                assert_eq!(waits.len(), 3, "{name} {pluck:?}");
                let last = waits.iter().copied().max().unwrap();
                assert!(
                    last < most,
                    "{name} {pluck:?} held {held}: the last stroke in {last}"
                );
                if held > 64 {
                    assert!(last > R as u32 / 200, "{name} {pluck:?}: strummed, {last}");
                }
            }
        }
    }
    // (And all of a short chord is heard.)
    let mut p = Plucked::new(R, Lute::OUD, 7);
    for n in [36.0, 52.0, 64.0] {
        p.play(Pluck::Note, hz(n), 0.7, 64, None);
    }
    let x = ran(&mut p, 0.3);
    let s = span(&x, 0.0, 0.2);
    let here = (1..=3)
        .map(|k| harmonic(s, hz(64.0), k))
        .fold(f32::MIN, f32::max);
    assert!(here > -60.0, "the top note at {here} dB");
}

// ---- a note by its name ----

/// A note's bend and its letting go are asked by the note's name, and
/// reach that note alone: a bend moves the course that plays the note
/// (also one whose plectrum is still on its way) and never the drone
/// under it, comes back, and does nothing once another note has the
/// string or on a kanun; a note let go by name stops its course if it
/// plays it still, and nothing if a later note has it (a plain E3,
/// then a tremolo on E3: the first let go, the tremolo is picked on).
#[test]
fn a_bend_and_a_release_reach_the_note_they_name() {
    for (name, lute) in NECKED {
        let courses = lute.courses();
        let (low, top) = (courses[0].open, courses[courses.len() - 1].open);
        let mut p = Plucked::new(R, lute, 7);
        p.play(Pluck::Note, hz(low), 0.7, 2 * R as u64, Some(11));
        p.play(Pluck::Note, hz(top + 3.0), 0.7, 2 * R as u64, Some(12));
        // (Asked in the sample the notes are struck: the pick is on its
        // way still.)
        assert!(p.bend_note(12, 2.0, (0.1 * R) as u64), "{name}");
        let _ = ran(&mut p, 0.2);
        assert_eq!(on(&p), [low, top + 5.0], "{name}: bent");
        assert!(p.bend_note(12, 0.0, (0.1 * R) as u64), "{name}");
        let _ = ran(&mut p, 0.2);
        assert_eq!(on(&p), [low, top + 3.0], "{name}: let back");
        // Never under the string's open pitch.
        assert!(p.bend_note(12, -7.0, 64));
        let _ = ran(&mut p, 0.1);
        assert_eq!(
            on(&p),
            [low, top],
            "{name}: to the open string and no further"
        );
        // Another note takes the string: the old name moves nothing.
        p.play(Pluck::Note, hz(top + 1.0), 0.7, R as u64, Some(13));
        let _ = ran(&mut p, 0.05);
        assert!(!p.bend_note(12, 2.0, 64) && !p.release_note(12), "{name}");
        assert!(!p.bend_note(99, 2.0, 64), "{name}");
        let _ = ran(&mut p, 0.1);
        assert_eq!(on(&p), [low, top + 1.0], "{name}");
        assert!(p.release_note(13), "{name}");
        let _ = ran(&mut p, 0.5);
        assert_eq!(on(&p), [low], "{name}: let go by name");
    }
    // A kanun has no neck: its player presses a string behind the bridge
    // with a thumbnail, up from its open pitch and never under it.
    let mut p = Plucked::new(R, Lute::KANUN, 7);
    p.play(Pluck::Note, hz(60.0), 0.7, R as u64, Some(5));
    assert!(p.bend_note(5, 2.0, 64), "a kanun pressed up");
    let _ = ran(&mut p, 0.2);
    assert_eq!(on(&p), [62.0], "a kanun pressed a tone up");
    assert!(p.bend_note(5, -3.0, 64));
    let _ = ran(&mut p, 0.2);
    assert_eq!(on(&p), [60.0], "a kanun is never under its open pitch");
    // An older note let go after a tremolo took its course.
    for lute in [Lute::OUD, Lute::KANUN] {
        let mut p = Plucked::new(R, lute, 7);
        p.play(Pluck::Note, hz(52.0), 0.7, 4 * R as u64, Some(1));
        let _ = ran(&mut p, 0.3);
        p.play(Pluck::Tremolo, hz(52.0), 0.7, 4 * R as u64, Some(2));
        let before = ran(&mut p, 0.5);
        assert!(!p.release_note(1));
        let after = ran(&mut p, 0.5);
        assert!(
            level(&after, 0.2, 0.5) > level(&before, 0.2, 0.5) - 3.0,
            "the tremolo stopped"
        );
        // (A strummed note let go before the plectrum reaches it is
        // not plucked.)
        let mut p = Plucked::new(R, lute, 7);
        p.play(Pluck::Note, hz(48.0), 0.7, R as u64, Some(1));
        p.play(Pluck::Note, hz(59.0), 0.7, R as u64, Some(2));
        let _ = ran(&mut p, 0.002);
        assert!(p.release_note(2));
        let x = ran(&mut p, 0.4);
        assert_eq!(on(&p), [48.0]);
        let s = span(&x, 0.05, 0.4);
        let of = |n: f32| harmonic(s, hz(n), 1).max(harmonic(s, hz(n), 3));
        assert!(
            of(59.0) < of(48.0) - 25.0,
            "{} dB at C4, {} at C3",
            of(60.0),
            of(48.0)
        );
    }
}

// ---- the classical guitar ----

/// A classical guitar with no answer from its open strings: what it
/// would be without sympathetic ringing.
const DEAF: Lute = Lute {
    sympathy: 0.0,
    ..Lute::CLASSICAL
};

/// It is a classical guitar as built: six single strings E2 A2 D3 G3
/// B3 E4, nineteen frets over the high E, its body's modes in the bands
/// a classical guitar has them (the air by 100 Hz, the top's main mode
/// by 200 Hz and its others above it).
#[test]
fn a_classical_guitar_is_strung_and_built_as_one() {
    let g = Lute::CLASSICAL;
    let opens: Vec<f32> = g.courses().iter().map(|c| c.open).collect();
    assert_eq!(opens, [40.0, 45.0, 50.0, 55.0, 59.0, 64.0]);
    assert_eq!(g.range(), (40.0, 83.0));
    assert_eq!(g.neck(), Neck::Fretted);
    let [air, top, third, two] = g.body();
    assert!((90.0..=110.0).contains(&air), "{air}");
    assert!((190.0..=220.0).contains(&top) && top < third && third < two);
}

/// The body sounds its modes: a hand struck on the top (a golpe) rings
/// at the air's and the top's main resonance 6 dB and more over the
/// frequencies between and around them.
#[test]
fn a_golpe_rings_the_guitars_body_modes() {
    let mut p = Plucked::new(R, Lute::CLASSICAL, 7);
    p.knock(0.9, 1.0);
    let x = take((0.4 * R) as usize, || p.run());
    let at = |f: f32| amp_db(tone(&windowed(&x), R, f));
    let [air, top, ..] = Lute::CLASSICAL.body();
    let between = [70.0, 150.0, 320.0].map(at);
    println!(
        "classical body: air {:.1} dB, top {:.1} dB, between {between:?}",
        at(air),
        at(top)
    );
    for b in between {
        assert!(at(air) > b + 6.0 && at(top) > b + 6.0, "{between:?}");
    }
    assert!(x.iter().all(|y| y.is_finite()));
}

/// Played hard, the nail: brighter as it speaks (its first 80 ms an
/// eighth of its brightness higher and more) than the flesh of a soft
/// note on the same string; and by the bridge (sul ponticello) brighter
/// than over the fingerboard (sul tasto) by half again, at one velocity.
#[test]
fn nail_and_the_bridge_are_bright_flesh_and_the_fingerboard_warm() {
    let read = |pluck: Pluck, vel: f32| {
        let x = note(Lute::CLASSICAL, pluck, 64.0, vel, 1.0, 0.3);
        centroid(span(&x, 0.0, 0.08), R, hz(64.0))
    };
    let (flesh, nail) = (read(Pluck::Note, 0.25), read(Pluck::Note, 0.95));
    let (tasto, ponticello) = (read(Pluck::Tasto, 0.6), read(Pluck::Ponticello, 0.6));
    println!(
        "classical brightness (Hz): flesh {flesh:.0}, nail {nail:.0}, tasto {tasto:.0}, ponticello {ponticello:.0}"
    );
    assert!(nail > 1.12 * flesh, "nail {nail} Hz, flesh {flesh}");
    assert!(
        ponticello > 1.5 * tasto,
        "ponticello {ponticello} Hz, tasto {tasto}"
    );
    // (The nail clicks: more of a hard note's first millisecond is high.)
    let high = |vel: f32| {
        let x = note(Lute::CLASSICAL, Pluck::Note, 64.0, vel, 1.0, 0.01);
        let mut hp = Biquad::highpass(R, 3000.0, 0.7);
        let y: Vec<f32> = x.iter().map(|v| hp.run(*v)).collect();
        rms(&y) / rms(&x).max(1e-9)
    };
    assert!(
        high(0.95) > 1.5 * high(0.25),
        "{} {}",
        high(0.95),
        high(0.25)
    );
}

/// A string decays in two stages, as its two ways of swinging do: its
/// first half second falls 1.5 times and more as fast (dB a second) as
/// its third and fourth seconds. A rest stroke is louder than a free
/// stroke of the same velocity.
#[test]
fn a_nylon_string_decays_in_two_stages_and_a_rest_stroke_is_louder() {
    let x = note(Lute::CLASSICAL, Pluck::Note, 55.0, 0.7, 5.0, 4.5);
    let early = level(&x, 0.05, 0.15) - level(&x, 0.45, 0.55);
    let late = (level(&x, 2.0, 2.2) - level(&x, 3.8, 4.0)) / 1.8 * 0.4;
    println!("classical decay: {early:.1} dB in its first 0.4 s, {late:.1} dB a 0.4 s late");
    assert!(early > 1.5 * late && late > 0.0, "{early} {late}");
    let free = level(
        &note(Lute::CLASSICAL, Pluck::Note, 55.0, 0.6, 1.0, 0.3),
        0.0,
        0.3,
    );
    let rest = level(
        &note(Lute::CLASSICAL, Pluck::Rest, 55.0, 0.6, 1.0, 0.3),
        0.0,
        0.3,
    );
    assert!(rest > free + 1.0, "rest {rest} dB, free {free}");
}

/// The open strings answer what is played: an E4 stopped after 0.4 s
/// leaves the open strings whose partials it shares (E2's fourth, A2's
/// third) ringing on after it, 30 dB and more over the same guitar
/// whose strings do not answer, and louder than an F4 (which no open
/// string shares) leaves them. They fall silent in the end: ten seconds
/// of chords leave the guitar 40 dB under them.
#[test]
fn the_open_strings_answer_the_notes_they_share() {
    let left = |lute: Lute, n: f32| {
        let mut p = Plucked::new(R, lute, 7);
        p.play(Pluck::Note, hz(n), 0.8, R as u64, Some(1));
        let _ = ran(&mut p, 0.4);
        assert!(p.release_note(1));
        let x = ran(&mut p, 0.8);
        level(&x, 0.2, 0.8)
    };
    let (shared, deaf, other) = (
        left(Lute::CLASSICAL, 64.0),
        left(DEAF, 64.0),
        left(Lute::CLASSICAL, 65.0),
    );
    let played = level(
        &note(Lute::CLASSICAL, Pluck::Note, 64.0, 0.8, 1.0, 0.4),
        0.0,
        0.4,
    );
    println!(
        "classical sympathy: E4 at {played:.1} dB leaves {shared:.1} dB, F4 {other:.1}, no answer {deaf:.1}"
    );
    assert!(shared > deaf + 30.0, "{shared} {deaf}");
    assert!(shared > other + 3.0, "E4 {shared}, F4 {other}");
    let mut p = Plucked::new(R, Lute::CLASSICAL, 3);
    let mut x = Vec::new();
    for _ in 0..4 {
        for n in [40.0, 47.0, 52.0, 56.0, 59.0, 64.0] {
            p.play(Pluck::Note, hz(n), 0.9, R as u64 / 2, None);
        }
        x.extend(ran(&mut p, 0.5));
    }
    x.extend(ran(&mut p, 10.0));
    assert!(x.iter().all(|y| y.is_finite()));
    let (loud, end) = (level(&x, 0.0, 2.0), level(&x, 11.0, 12.0));
    assert!(end < loud - 40.0, "{loud} dB, then {end}");
}

/// A stroke up meets the highest string first; a rasgueado's four
/// fingers give a chord more than a single strum does (each finger a
/// strum of its own).
#[test]
fn a_stroke_up_starts_high_and_a_rasgueado_strums_four_times() {
    let chord = [40.0, 47.0, 52.0, 56.0, 59.0, 64.0];
    let mut p = Plucked::new(R, Lute::CLASSICAL, 7);
    for n in chord {
        p.play(Pluck::Up, hz(n), 0.7, R as u64, None);
    }
    let _ = p.run();
    let mut waits: Vec<(f32, u32)> = p
        .courses()
        .into_iter()
        .filter_map(|(n, wait)| Some((n, wait?)))
        .collect();
    waits.sort_by(|a, b| b.0.total_cmp(&a.0));
    // (The first, met at once, is under way.)
    assert!(waits.len() >= 5, "{waits:?}");
    assert!(waits.windows(2).all(|w| w[0].1 < w[1].1), "{waits:?}");
    let energy = |pluck: Pluck| {
        let mut p = Plucked::new(R, Lute::CLASSICAL, 7);
        for n in chord {
            p.play(pluck, hz(n), 0.7, R as u64, None);
        }
        let x = ran(&mut p, 0.3);
        x.iter().map(|y| y * y).sum::<f32>()
    };
    let (once, four) = (energy(Pluck::Note), energy(Pluck::Rasgueado));
    assert!(four > 1.6 * once, "rasgueado {four}, a strum {once}");
}

/// The classical guitar plays the same for its seed, and every stroke
/// of it is a finite sound.
#[test]
fn a_classical_guitar_repeats_for_its_seed() {
    let played = || {
        let mut p = Plucked::new(R, Lute::CLASSICAL, 11);
        let mut x = Vec::new();
        for (k, pluck) in [
            Pluck::Note,
            Pluck::Tasto,
            Pluck::Ponticello,
            Pluck::Rest,
            Pluck::Muted,
            Pluck::Rasgueado,
            Pluck::Slide,
        ]
        .into_iter()
        .enumerate()
        {
            p.play(
                pluck,
                hz(48.0 + 3.0 * k as f32),
                0.3 + 0.1 * k as f32,
                R as u64 / 4,
                None,
            );
            x.extend(ran(&mut p, 0.2));
        }
        x
    };
    let x = played();
    assert!(x.iter().all(|y| y.is_finite()) && rms(&x) > 1e-4);
    assert_eq!(x, played());
}
