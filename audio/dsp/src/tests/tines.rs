//! The electric piano: what is measured on a real one (a 1977 Mark I,
//! recorded from its harp), held with room, and what its player turns.

use super::*;
use crate::tines::{KEYS, PLACES, Press, RANGE, Setup, Tines, Tremolo};

/// From `from` to `to` seconds of `x` at [`RATE`].
fn part(x: &[f32], from: f32, to: f32) -> &[f32] {
    &x[(from * RATE) as usize..((to * RATE) as usize).min(x.len())]
}

/// A setup whose keys are all voiced and tuned alike, with no tremolo.
const EVEN: Setup = Setup {
    age: 0.0,
    depth: 0.0,
    knock: 0.0,
    ..Setup::STAGE
};

/// One key held `held` seconds of `seconds`, on the left.
fn struck(setup: Setup, note: f32, vel: f32, (held, seconds): (f32, f32)) -> Vec<f32> {
    let mut piano = Tines::new(RATE, setup, 7);
    assert!(piano.play(Press::Note, note, vel, Some(1)));
    let up = (held * RATE) as usize;
    let mut out = Vec::new();
    for i in 0..(seconds * RATE) as usize {
        if i == up {
            assert!(piano.let_go(1));
        }
        out.push(piano.run().0);
    }
    out
}

/// Harmonic `k` over the note itself (dB), from 50 to 350 ms.
fn over_note(x: &[f32], note: f32, k: f32) -> f32 {
    let early = part(x, 0.05, 0.35);
    let at = |k: f32| db_floor(tone(early, RATE, crate::hz(note) * k));
    at(k) - at(1.0)
}

#[test]
fn a_low_tine_struck_hard_barks_and_a_high_one_is_nearly_a_sine() {
    // (Measured: +13 dB at E2, -6 at F4, -18 at E5, -26 at D6; and struck
    // softly -23 at E2 and -31 at F4.)
    let hard = |note| over_note(&struck(EVEN, note, 1.0, (0.5, 0.5)), note, 2.0);
    let soft = |note| over_note(&struck(EVEN, note, 0.2, (0.5, 0.5)), note, 2.0);
    let (e2, f4, e5, d6) = (hard(40.0), hard(65.0), hard(76.0), hard(86.0));
    println!("second harmonic: E2 {e2:.1} F4 {f4:.1} E5 {e5:.1} D6 {d6:.1}");
    assert!(e2 > 3.0, "{e2}");
    assert!((-16.0..0.0).contains(&f4), "{f4}");
    assert!(e5 < -10.0 && d6 < -20.0, "{e5} {d6}");
    let (low, middle) = (soft(40.0), soft(65.0));
    println!("softly: E2 {low:.1} F4 {middle:.1}");
    assert!(low < e2 - 15.0 && middle < f4 - 9.0, "{low} {middle}");
}

#[test]
fn a_low_note_struck_hard_blooms_as_its_tine_comes_back_into_the_field() {
    // (Measured at F1: the note itself 7 dB louder at 2.5 s than at 0.1.)
    let x = struck(EVEN, 29.0, 1.0, (4.0, 4.0));
    let at = |from: f32| db_floor(tone(part(&x, from, from + 0.4), RATE, crate::hz(29.0)));
    let (early, late) = (at(0.05), at(2.5));
    assert!(late > early + 2.0, "{early} {late}");
}

#[test]
fn tines_ring_for_seconds_and_the_high_ones_less() {
    // (Measured to 60 dB under: 19 s at F4, 2 at C7.)
    let falls = |note: f32| {
        let x = struck(EVEN, note, 0.2, (3.0, 3.0));
        let at = |from: f32| db_floor(tone(part(&x, from, from + 0.2), RATE, crate::hz(note)));
        (at(0.5) - at(2.5)) / 2.0
    };
    let (middle, top) = (falls(65.0), falls(96.0));
    assert!((1.5..6.0).contains(&middle), "{middle} dB a second at F4");
    assert!((15.0..45.0).contains(&top), "{top} dB a second at C7");
}

#[test]
fn a_tine_chimes_where_its_tuning_spring_puts_the_second_mode() {
    // (7.35 times the note at F4, not a bare rod's 6.27.)
    let x = struck(EVEN, 65.0, 0.5, (0.3, 0.3));
    let early = part(&x, 0.004, 0.08);
    let hz = crate::hz(65.0);
    // (Between the harmonics, wherever this key's own lies.)
    let loudest = |lo: usize, hi: usize| {
        let all = (lo..=hi).map(|k| tone(early, RATE, hz * k as f32 / 100.0));
        all.fold(0.0, f32::max)
    };
    let (its, rod) = (loudest(720, 750), loudest(620, 634));
    assert!(its > 2.0 * rod, "{its} {rod}");
}

#[test]
fn a_damper_stops_a_tine_a_half_pedal_lets_it_die_and_a_whole_one_ring() {
    let left = |pedal: f32| {
        let mut piano = Tines::new(RATE, EVEN, 7);
        piano.pedal(pedal);
        piano.play(Press::Note, 60.0, 0.7, Some(1));
        let mut x = Vec::new();
        for i in 0..RATE as usize {
            if i == (0.3 * RATE) as usize {
                piano.let_go(1);
            }
            x.push(piano.run().0);
        }
        db_floor(rms(part(&x, 0.7, 1.0))) - db_floor(rms(part(&x, 0.1, 0.3)))
    };
    let (up, half, down) = (left(0.0), left(0.5), left(1.0));
    println!("0.4 s after the key came up: {up:.1}, half {half:.1}, down {down:.1} dB");
    assert!(up < -50.0, "{up}");
    assert!((-40.0..-4.0).contains(&half), "{half}");
    assert!(down > -4.0, "{down}");
}

#[test]
fn harder_hammers_and_nearer_pickups_are_brighter() {
    let bright = |setup: Setup| {
        let x = struck(setup, 60.0, 0.6, (0.3, 0.3));
        centroid(part(&x, 0.0, 0.1), RATE, crate::hz(60.0))
    };
    let soft = bright(Setup {
        hammer: 0.3,
        ..EVEN
    });
    let hard = bright(Setup {
        hammer: 4.0,
        ..EVEN
    });
    assert!(hard > 1.02 * soft, "{soft} {hard}");
    let far = bright(Setup { close: 0.3, ..EVEN });
    let near = bright(Setup { close: 2.5, ..EVEN });
    assert!(near > 1.3 * far, "{far} {near}");
}

#[test]
fn an_aged_piano_is_out_of_tune_and_a_new_one_is_not() {
    let worst = |age: f32| {
        let setup = Setup { age, ..EVEN };
        (40..=80)
            .step_by(5)
            .map(|n| {
                let hz = crate::hz(n as f32);
                let x = struck(setup, n as f32, 0.4, (0.6, 0.6));
                (1200.0 * (loudest(part(&x, 0.1, 0.6), RATE, 0.97 * hz, 1.03 * hz) / hz).log2())
                    .abs()
            })
            .fold(0.0, f32::max)
    };
    let (new, old) = (worst(0.0), worst(1.0));
    assert!(new < 3.0 && (8.0..40.0).contains(&old), "{new} {old}");
}

#[test]
fn every_knob_from_end_to_end_is_sound() {
    type Knob = (f32, f32, fn(&mut Setup, f32));
    let ends: [Knob; 13] = [
        (0.25, 4.0, |s, v| s.hammer = v),
        (PLACES.0, PLACES.1, |s, v| s.strike = v),
        (0.2, 3.0, |s, v| s.close = v),
        (0.0, 3.0, |s, v| s.voicing = v),
        (0.05, 2.0, |s, v| s.ring = v),
        (0.03, 2.0, |s, v| s.damper = v),
        (0.0, 4.0, |s, v| s.knock = v),
        (0.0, 1.0, |s, v| s.age = v),
        (0.0, 36.0, |s, v| s.drive = v),
        (-18.0, 18.0, |s, v| s.bass = v),
        (-18.0, 18.0, |s, v| s.treble = v),
        (0.1, 12.0, |s, v| s.rate = v),
        (0.0, 1.0, |s, v| s.depth = v),
    ];
    for (which, (lo, hi, turn)) in ends.into_iter().enumerate() {
        for rate in RATES {
            let mut piano = Tines::new(rate, Setup::STAGE, 3);
            let mut x = Vec::new();
            for i in 0..(0.6 * rate) as usize {
                if i % 64 == 0 {
                    let mut setup = Setup::STAGE;
                    let way = i as f32 / (0.6 * rate);
                    turn(&mut setup, lo + (hi - lo) * way);
                    piano.set(setup);
                }
                if i % (0.1 * rate) as usize == 0 {
                    for (k, note) in [36.0, 60.0, 67.0, 88.0].into_iter().enumerate() {
                        piano.play(Press::Note, note, 0.8, Some(k as u64));
                    }
                }
                x.push(piano.run().0);
            }
            assert_finite(&x);
            assert!(crate::measure::peak(&x) < 16.0, "knob {which} at {rate}");
        }
    }
    let mut wrong = Tines::new(
        RATE,
        Setup {
            hammer: f32::NAN,
            close: f32::INFINITY,
            drive: f32::NAN,
            ..Setup::STAGE
        },
        3,
    );
    assert!(!wrong.play(Press::Note, f32::NAN, 1.0, None));
    assert!(!wrong.play(Press::Note, RANGE.1 + 1.0, 1.0, None));
    assert!(!wrong.play(Press::Note, 60.0, 0.0, None));
    assert!(wrong.play(Press::Note, 60.0, 1.0, None));
    assert_finite(&take(4_800, || wrong.run().1));
}

#[test]
fn a_piano_let_go_falls_silent_and_every_key_sounds() {
    let mut piano = Tines::new(RATE, EVEN, 7);
    for k in 0..KEYS {
        assert!(piano.play(Press::Staccato, RANGE.0 + k as f32, 0.8, Some(k as u64)));
        let x = take(960, || piano.run().0);
        assert!(crate::measure::peak(&x) > 1e-3, "key {k}");
    }
    let _ = take((8.0 * RATE) as usize, || piano.run().0);
    assert!(piano.quiet());
}

/// A tremolo moves the sound from side to side and back, keeping what the
/// two sides add up to: the sound itself, as deep as it is set, never
/// louder.
#[test]
fn a_tremolo_swings_side_to_side_and_keeps_the_sum() {
    let mut t = Tremolo::new(RATE, 5.0, 0.8);
    let (l, r) = take2(48_000, || t.run(1.0));
    for (a, b) in l.iter().zip(&r) {
        assert_near(a + b, 1.2, 1.0001);
    }
    assert!(peak(&l) <= 1.0 + 1e-5 && l.iter().copied().fold(1.0, f32::min) < 0.25);
    // (Five times a second: the left side at its least five times.)
    let lows = l.windows(3).filter(|w| w[1] < w[0] && w[1] <= w[2]).count();
    assert_eq!(lows, 5);
    let mut t = Tremolo::new(RATE, f32::NAN, f32::NAN);
    let (a, b) = t.run(f32::INFINITY);
    assert!(a.is_finite() && b.is_finite());
}
