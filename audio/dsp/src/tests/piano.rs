//! The concert grand: what the module's words promise, measured.

use super::*;
use crate::measure::amp_db;
use crate::piano::{NOTES, RANGE, stiffness, stretched};
use crate::*;

const R: f32 = 44_100.0;

/// `seconds` of a piano (left, right) after `touch` on `note` at `vel`,
/// its key down `held` seconds.
fn key(touch: Keystroke, note: f32, vel: f32, held: f32, seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let mut p = Piano::new(R, 7);
    let _ = p.play(touch, hz(note), vel, (held * R) as u64, None);
    take2((seconds * R) as usize, || p.run())
}

fn mono(stereo: &(Vec<f32>, Vec<f32>)) -> Vec<f32> {
    stereo
        .0
        .iter()
        .zip(&stereo.1)
        .map(|(l, r)| 0.5 * (l + r))
        .collect()
}

use super::span;

use super::span_level as level;

/// The inharmonicity B that fits partials (k, Hz): f_k² = a k² + c k⁴,
/// B = c / a.
fn fit(partials: &[(f32, f32)]) -> f32 {
    let (mut k4, mut k6, mut k8, mut fk2, mut fk4) = (0.0f64, 0.0, 0.0, 0.0, 0.0);
    for (k, f) in partials {
        let (k2, f2) = (f64::from(*k).powi(2), f64::from(*f).powi(2));
        (k4, k6, k8) = (k4 + k2 * k2, k6 + k2 * k2 * k2, k8 + k2 * k2 * k2 * k2);
        (fk2, fk4) = (fk2 + f2 * k2, fk4 + f2 * k2 * k2);
    }
    let det = k4 * k8 - k6 * k6;
    let a = (fk2 * k8 - fk4 * k6) / det;
    let c = (k4 * fk4 - k6 * fk2) / det;
    (c / a) as f32
}

/// "Its upper partials run far sharp", more so up the keys: the B its
/// partials measure is the B its strings are given, within a factor of
/// two, and it rises from the tenor to the treble.
#[test]
fn a_pianos_partials_run_sharper_up_the_keys() {
    let mut measured = Vec::new();
    for note in [36.0f32, 60.0, 84.0] {
        let x = mono(&key(Keystroke::Note, note, 0.8, 2.0, 1.5));
        let x = span(&x, 0.1, 1.5);
        let f = hz(stretched(note));
        let b = stiffness(note);
        let count = ((5000.0 / f) as usize).clamp(3, 8);
        let partials: Vec<(f32, f32)> = (1..=count)
            .map(|k| {
                let k = k as f32;
                let want = k * f * ((1.0 + b * k * k) / (1.0 + b)).sqrt();
                (k, loudest(x, R, want - 0.2 * f, want + 0.2 * f))
            })
            .collect();
        let got = fit(&partials);
        assert!(
            got > 0.5 * b && got < 2.0 * b,
            "note {note}: B {b}, measured {got}"
        );
        measured.push(got);
    }
    assert!(measured.windows(2).all(|w| w[1] > w[0]), "{measured:?}");
    // The model's own: 1.5e-4 in the tenor, 5e-3 or more at the top.
    assert!((1e-4..=2.5e-4).contains(&stiffness(40.0)));
    assert!(stiffness(RANGE.1) >= 5e-3 && stiffness(RANGE.1) <= 1.5e-2);
}

/// Stretched as a tuner stretches it: the lowest note flat, the
/// highest sharp, middle C as it is, and every note higher than the one
/// under it.
#[test]
fn a_piano_is_tuned_stretched() {
    let cents = |n: f32| 100.0 * (stretched(n) - n);
    assert!(
        (-20.0..=-15.0).contains(&cents(RANGE.0)),
        "{}",
        cents(RANGE.0)
    );
    assert!(
        (15.0..=25.0).contains(&cents(RANGE.1)),
        "{}",
        cents(RANGE.1)
    );
    assert!(cents(60.0).abs() < 0.5);
    for n in 21..108 {
        assert!(stretched(n as f32 + 1.0) > stretched(n as f32));
    }
    // And it sounds where it is tuned: A4 within 3 cents of its stretch.
    let x = mono(&key(Keystroke::Note, 69.0, 0.7, 2.0, 1.0));
    let f = loudest(span(&x, 0.1, 1.0), R, 430.0, 450.0);
    let off = 1200.0 * (f / hz(stretched(69.0))).log2();
    assert!(off.abs() < 3.0, "A4 is {off} cents off");
}

/// "Played harder ... rings the upper partials, a soft one ... little but
/// the lowest": middle C played hard is half again as bright as played
/// softly, and louder. (C3 less so: on a Steinway B, measured, 1.2 times
/// between its middle strength and its hardest, where C4 and C5 have twice.)
#[test]
fn a_piano_is_brighter_and_louder_played_harder() {
    for (note, times) in [(48.0f32, 1.3), (60.0, 1.5), (72.0, 1.5)] {
        let soft = mono(&key(Keystroke::Note, note, 0.25, 2.0, 0.4));
        let hard = mono(&key(Keystroke::Note, note, 0.95, 2.0, 0.4));
        let (soft_c, _) = spectrum(&soft, R, 2000.0);
        let (hard_c, _) = spectrum(&hard, R, 2000.0);
        let (soft_db, hard_db) = (level(&soft, 0.0, 0.4), level(&hard, 0.0, 0.4));
        assert!(
            hard_c >= times * soft_c,
            "note {note}: {soft_c} soft, {hard_c} hard"
        );
        assert!(
            hard_db > soft_db + 6.0,
            "note {note}: {soft_db} soft, {hard_db} hard"
        );
    }
}

/// The two-stage decay: middle C held falls faster over its first half
/// second (the prompt sound) than over the second after it (the
/// aftersound).
#[test]
fn a_held_note_falls_fast_then_rings_on() {
    for note in [33.0f32, 48.0, 60.0, 72.0] {
        let x = mono(&key(Keystroke::Note, note, 0.8, 4.0, 3.0));
        let early = level(&x, 0.02, 0.07) - level(&x, 0.47, 0.52);
        let later = level(&x, 0.47, 0.52) - level(&x, 1.47, 1.52);
        let (early, later) = (early / 0.45, later / 1.0);
        assert!(
            early > 1.5 * later,
            "note {note}: {early} dB/s then {later} dB/s"
        );
        assert!(later > 0.0, "note {note} grows");
    }
}

/// Dampers: a note let go is soon gone where one held rings on; from F6
/// up there are none, and a note let go rings as one held.
#[test]
fn a_damper_stops_a_note_but_the_top_rings_on() {
    for note in [33.0f32, 60.0, 80.0] {
        let held = mono(&key(Keystroke::Note, note, 0.8, 3.0, 1.2));
        let let_go = mono(&key(Keystroke::Note, note, 0.8, 0.2, 1.2));
        let (h, l) = (level(&held, 1.0, 1.2), level(&let_go, 1.0, 1.2));
        assert!(l < h - 20.0, "note {note}: held {h}, let go {l}");
    }
    for note in [90.0f32, 100.0] {
        let held = mono(&key(Keystroke::Note, note, 0.8, 3.0, 1.0));
        let let_go = mono(&key(Keystroke::Note, note, 0.8, 0.1, 1.0));
        let (h, l) = (level(&held, 0.8, 1.0), level(&let_go, 0.8, 1.0));
        assert!((h - l).abs() < 1.0, "note {note}: held {h}, let go {l}");
    }
    // A staccato note is let go at once, whatever it was written.
    let staccato = mono(&key(Keystroke::Staccato, 60.0, 0.8, 3.0, 1.0));
    let held = mono(&key(Keystroke::Note, 60.0, 0.8, 3.0, 1.0));
    assert!(level(&staccato, 0.8, 1.0) < level(&held, 0.8, 1.0) - 20.0);
}

/// The sustain pedal lifts every damper while it is down: a note let go
/// under it rings as one held, and stops when the pedal comes up; a
/// pedalled note holds the pedal while its key is down.
#[test]
fn the_pedal_holds_what_is_let_go_until_it_comes_up() {
    let mut p = Piano::new(R, 3);
    p.pedal(1.0);
    let _ = p.play(Keystroke::Note, hz(55.0), 0.8, (0.2 * R) as u64, None);
    let under = mono(&take2((1.2 * R) as usize, || p.run()));
    p.pedal(0.0);
    let after = mono(&take2((1.0 * R) as usize, || p.run()));
    let mut p = Piano::new(R, 3);
    p.pedal(1.0);
    let _ = p.play(Keystroke::Note, hz(55.0), 0.8, (3.0 * R) as u64, None);
    let held = mono(&take2((1.2 * R) as usize, || p.run()));
    let (u, h) = (level(&under, 1.0, 1.2), level(&held, 1.0, 1.2));
    assert!((u - h).abs() < 1.0, "let go under the pedal {u}, held {h}");
    assert!(level(&after, 0.8, 1.0) < u - 20.0);
    // Played pedalled, the key holds the pedal: a plain note struck
    // under it and let go rings on until the pedalled key comes up.
    let mut p = Piano::new(R, 3);
    let _ = p.play(Keystroke::Pedalled, hz(43.0), 0.6, (1.5 * R) as u64, None);
    let _ = p.play(Keystroke::Note, hz(67.0), 0.8, (0.1 * R) as u64, None);
    let x = take2((2.5 * R) as usize, || p.run());
    let top = |from: f32, to: f32| amp_db(tone(span(&mono(&x), from, to), R, hz(stretched(67.0))));
    assert!(
        top(1.2, 1.4) > top(2.3, 2.5) + 20.0,
        "{} {}",
        top(1.2, 1.4),
        top(2.3, 2.5)
    );
}

/// Under the pedal the twelve free strings answer the board: a note
/// held (its own damper up either way) rings fuller with the pedal down,
/// its partials ringing the free strings that share them, and most
/// where one of them is its own pitch.
#[test]
fn under_the_pedal_free_strings_answer() {
    let tail = |pedal: f32, note: f32| {
        let mut p = Piano::new(R, 5);
        p.pedal(pedal);
        let _ = p.play(Keystroke::Note, hz(note), 0.9, (3.0 * R) as u64, None);
        let x = mono(&take2((2.0 * R) as usize, || p.run()));
        level(&x, 0.5, 2.0)
    };
    for (note, least) in [(55.0, 2.0), (60.0, 0.5)] {
        let (down, up) = (tail(1.0, note), tail(0.0, note));
        assert!(
            down > up + least && down < up + 10.0,
            "{note}: pedal down {down}, up {up}"
        );
    }
}

/// How loud they answer is the page's: not at all, as made, and four times.
#[test]
fn the_free_strings_answer_as_loud_as_they_are_set() {
    let tail = |sympathy: f32| {
        let mut p = Piano::new(R, 5);
        p.stand(PianoStand {
            pedal: 1.0,
            sympathy,
            ..PianoStand::PLAIN
        });
        let _ = p.play(Keystroke::Note, hz(55.0), 0.9, (3.0 * R) as u64, None);
        let x = mono(&take2((2.0 * R) as usize, || p.run()));
        assert_finite(&x);
        level(&x, 0.5, 2.0)
    };
    let (none, own, most) = (tail(0.0), tail(1.0), tail(4.0));
    assert!(own > none + 0.5 && most > own + 3.0, "{none} {own} {most}");
    assert!(most < own + 14.0, "{own} {most}");
}

/// A voicer has evened it: from C1 to C6 no key is 2 dB louder or softer than
/// the next, where one string a note becomes two, and two three, either.
#[test]
fn a_piano_is_even_from_key_to_key() {
    assert_even(24..=84, 2.0, |n| {
        let x = mono(&key(Keystroke::Note, n, 0.8, 2.0, 1.5));
        level(&x, 0.0, 1.5)
    });
}

/// Ten seconds of dense chords as hard as can be, under the pedal (more
/// notes than there are keys to sound them): never a number that is
/// none, never past a bound, and silent soon after it all is let go.
#[test]
fn dense_pedalled_chords_stay_bounded_and_die_away() {
    let mut p = Piano::new(R, 11);
    let mut noise = White::new(4);
    let mut most = 0.0f32;
    for chord in 0..20 {
        for _ in 0..8 {
            let n = (RANGE.0 + (0.5 + 0.5 * noise.sample()) * (RANGE.1 - RANGE.0)).round();
            let touch = if chord % 3 == 0 {
                Keystroke::UnaCorda
            } else {
                Keystroke::Pedalled
            };
            let _ = p.play(touch, hz(n), 1.0, (0.5 * R) as u64, None);
        }
        let (l, r) = take2((0.5 * R) as usize, || p.run());
        assert_finite(&l);
        assert_finite(&r);
        most = most.max(peak(&l)).max(peak(&r));
    }
    assert!(most > 0.05 && most < 4.0, "peak {most}");
    let (l, r) = take2((10.0 * R) as usize, || p.run());
    assert_finite(&l);
    let end = level(&l, 9.0, 10.0).max(level(&r, 9.0, 10.0));
    assert!(end < -70.0, "{end} dB after ten seconds");
    assert!(p.level() < 1e-3);
}

/// Heard from the bench: the bass a little left of the treble, and the
/// two sides one sound (their sum far over their difference).
#[test]
fn the_bass_is_left_of_the_treble_and_the_sides_agree() {
    let side = |note: f32| {
        let (l, r) = key(Keystroke::Note, note, 0.8, 1.0, 1.0);
        let (pl, pr) = (crate::measure::power(&l), crate::measure::power(&r));
        let sum: Vec<f32> = l.iter().zip(&r).map(|(a, b)| a + b).collect();
        let diff: Vec<f32> = l.iter().zip(&r).map(|(a, b)| a - b).collect();
        let (s, d) = (crate::measure::power(&sum), crate::measure::power(&diff));
        (amp_db(pr.sqrt()) - amp_db(pl.sqrt()), s / d.max(1e-30))
    };
    let (bass, bass_mono) = side(33.0);
    let (treble, treble_mono) = side(96.0);
    assert!(
        bass < -0.5 && treble > 0.5,
        "bass {bass} dB, treble {treble} dB"
    );
    assert!(
        bass_mono > 8.0 && treble_mono > 8.0,
        "{bass_mono} {treble_mono}"
    );
}

/// The soft pedal: quieter and darker than the same stroke without.
#[test]
fn una_corda_is_quieter_and_darker() {
    let plain = mono(&key(Keystroke::Note, 64.0, 0.8, 2.0, 0.5));
    let soft = mono(&key(Keystroke::UnaCorda, 64.0, 0.8, 2.0, 0.5));
    let (pc, _) = spectrum(&plain, R, 2000.0);
    let (sc, _) = spectrum(&soft, R, 2000.0);
    assert!(level(&soft, 0.0, 0.5) < level(&plain, 0.0, 0.5) - 1.5);
    assert!(sc < pc, "una corda {sc} Hz, plain {pc} Hz");
}

/// Its keys and no others; the same seed the same sound; struck again
/// while it rings, the same strings (no second note of that pitch).
#[test]
fn a_piano_plays_its_keys_the_same_for_a_seed() {
    for note in [RANGE.0 - 1.0, RANGE.1 + 1.0] {
        let x = mono(&key(Keystroke::Note, note, 0.9, 1.0, 0.3));
        assert!(peak(&x) == 0.0, "note {note} sounds");
    }
    // (Its strings, not only the key's knock: still heard after it.)
    for note in [RANGE.0, 33.0, 60.0, RANGE.1] {
        for vel in [0.25, 0.9] {
            let x = mono(&key(Keystroke::Note, note, vel, 1.0, 0.3));
            let heard = level(&x, 0.1, 0.3);
            assert!(heard > -60.0, "note {note} at {vel}: {heard} dB");
        }
    }
    let a = key(Keystroke::Pedalled, 50.0, 0.7, 1.0, 0.5);
    let b = key(Keystroke::Pedalled, 50.0, 0.7, 1.0, 0.5);
    assert_eq!(a, b);
    // Struck twice, one key: as many keys sounding as one.
    let mut p = Piano::new(R, 1);
    for _ in 0..NOTES + 4 {
        let _ = p.play(Keystroke::Note, hz(60.0), 0.5, 1000, None);
        take2(100, || p.run());
    }
    let x = mono(&take2((0.5 * R) as usize, || p.run()));
    assert_finite(&x);
    assert!(peak(&x) < 2.0);
}
