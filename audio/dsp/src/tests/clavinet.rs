//! The clavinet: a string that rings while its key is down and is still in a
//! moment after, what two pickups hear of it, and what its player turns.

use super::*;
use crate::clavinet::{Blow, Clavinet, KEYS, Panel, RANGE};

/// From `from` to `to` seconds of `x` at [`RATE`].
fn part(x: &[f32], from: f32, to: f32) -> &[f32] {
    &x[(from * RATE) as usize..((to * RATE) as usize).min(x.len())]
}

fn loud(x: &[f32], from: f32, to: f32) -> f32 {
    crate::measure::amp_db(rms(part(x, from, to)))
}

/// One key held `held` seconds of `seconds`.
fn struck(panel: Panel, how: Blow, (note, vel): (f32, f32), (held, all): (f32, f32)) -> Vec<f32> {
    let mut it = Clavinet::new(RATE, 7);
    it.set(panel);
    assert!(it.play(note, vel, 1, how));
    let up = (held * RATE) as usize;
    (0..(all * RATE) as usize)
        .map(|i| {
            if i == up {
                assert!(it.let_go(1));
            }
            it.run()
        })
        .collect()
}

/// No key noise and nothing out of tune.
const CLEAN: Panel = Panel {
    knock: 0.0,
    ..Panel::PLAIN
};
const TRUE: Blow = Blow {
    age: -1.0,
    ..Blow::PLAIN
};

#[test]
fn every_fifth_key_is_in_tune_and_rings_while_it_is_held() {
    for k in (0..KEYS).step_by(5) {
        let note = RANGE.0 + k as f32;
        let x = struck(CLEAN, TRUE, (note, 0.8), (1.0, 1.0));
        let hz = crate::hz(note);
        let at = middle(part(&x, 0.1, 1.0), RATE, hz, 0.02);
        let off = 1200.0 * (at / hz).log2();
        assert!(off.abs() < 4.0, "key {note} is {off} cents off");
        let fell = loud(&x, 0.05, 0.1) - loud(&x, 0.9, 1.0);
        assert!((3.0..45.0).contains(&fell), "key {note} fell {fell} dB");
    }
}

/// The yarn: let go, it is gone in a tenth of a second or two.
#[test]
fn the_yarn_stops_it_as_its_key_comes_up() {
    for note in [36.0, 60.0, 80.0] {
        let x = struck(CLEAN, TRUE, (note, 0.8), (0.3, 0.8));
        let (was, now) = (loud(&x, 0.2, 0.3), loud(&x, 0.45, 0.5));
        assert!(now < was - 30.0, "key {note}: {was} dB, then {now}");
        let long = Panel {
            release: 16.0,
            ..CLEAN
        };
        let x = struck(long, TRUE, (note, 0.8), (0.3, 0.8));
        assert!(loud(&x, 0.45, 0.5) > now + 15.0, "key {note}");
    }
}

#[test]
fn struck_harder_it_is_louder_and_brighter() {
    for note in [40.0, 60.0, 76.0] {
        let of = |vel| {
            let x = struck(CLEAN, TRUE, (note, vel), (0.4, 0.4));
            (
                loud(&x, 0.0, 0.3),
                spectrum(part(&x, 0.0, 0.2), RATE, 3000.0).0,
            )
        };
        let (soft, hard) = (of(0.25), of(1.0));
        assert!(hard.0 > soft.0 + 8.0, "{note}: {soft:?} {hard:?}");
        assert!(hard.1 > 1.15 * soft.1, "{note}: {soft:?} {hard:?}");
    }
}

/// The two pickups against each other lose what both hear alike, the lowest
/// partials: thin. The one further in alone is the roundest.
#[test]
fn the_pickups_are_round_or_thin() {
    let of = |thin, round| {
        let panel = Panel {
            thin,
            round,
            ..CLEAN
        };
        let x = struck(panel, TRUE, (48.0, 0.8), (0.5, 0.5));
        let part = part(&x, 0.05, 0.5);
        let hz = crate::hz(48.0);
        let low = db_floor(tone(part, RATE, hz)) - crate::measure::amp_db(rms(part));
        (low, spectrum(part, RATE, 3000.0).0)
    };
    let (bridge, further, against) = (of(1.0, 0.0), of(0.0, 1.0), of(1.0, -1.0));
    assert!(further.0 > bridge.0 + 2.0, "{further:?} {bridge:?}");
    assert!(against.0 < further.0 - 1.0, "{against:?} {further:?}");
    assert!(bridge.1 > further.1, "{bridge:?} {further:?}");
}

#[test]
fn the_mute_bar_shortens_and_dulls_even_what_rings() {
    let muted = Panel { mute: 0.8, ..CLEAN };
    let of = |panel| struck(panel, TRUE, (48.0, 0.8), (0.8, 0.8));
    let (open, shut) = (of(CLEAN), of(muted));
    assert!(loud(&shut, 0.5, 0.7) < loud(&open, 0.5, 0.7) - 15.0);
    let bright = |x: &[f32]| spectrum(part(x, 0.0, 0.2), RATE, 3000.0).0;
    assert!(bright(&shut) < 0.8 * bright(&open));
    // Laid on a note that sounds.
    let mut it = Clavinet::new(RATE, 7);
    it.set(CLEAN);
    assert!(it.play(48.0, 0.8, 1, TRUE));
    let before = take((0.3 * RATE) as usize, || it.run());
    it.set(muted);
    let after = take((0.5 * RATE) as usize, || it.run());
    assert!(loud(&after, 0.3, 0.5) < loud(&before, 0.2, 0.3) - 15.0);
    let step = |x: &[f32]| {
        x.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    };
    assert!(step(&after) <= step(&before), "the bar clicks");
}

/// Bent, a note is where it is bent to, and the mute bar still lies on it.
#[test]
fn a_bent_note_stays_muted() {
    let of = |bend: f32| {
        let mut it = Clavinet::new(RATE, 7);
        it.set(Panel { mute: 0.7, ..CLEAN });
        assert!(it.play(48.0, 0.8, 1, TRUE));
        take((0.8 * RATE) as usize, || {
            it.express(|_| (bend, 1.0, 0.0));
            it.run()
        })
    };
    let (own, bent) = (of(0.0), of(2.0));
    let hz = crate::hz(50.0);
    let at = middle(part(&bent, 0.05, 0.4), RATE, hz, 0.03);
    assert!((1200.0 * (at / hz).log2()).abs() < 8.0, "{at} Hz");
    let fell = |x: &[f32]| loud(x, 0.05, 0.1) - loud(x, 0.6, 0.8);
    assert!(
        (fell(&own) - fell(&bent)).abs() < 6.0,
        "{} {}",
        fell(&own),
        fell(&bent)
    );
}

/// A voicer has evened it: no key 3 dB louder or softer than the next.
#[test]
fn it_is_even_from_key_to_key() {
    let of = |k: usize| {
        let x = struck(CLEAN, TRUE, (RANGE.0 + k as f32, 0.8), (0.5, 0.5));
        loud(&x, 0.0, 0.5)
    };
    let all: Vec<f32> = (0..KEYS).map(of).collect();
    for (k, w) in all.windows(2).enumerate() {
        assert!((w[1] - w[0]).abs() < 3.0, "{} dB after {k}", w[1] - w[0]);
    }
    let (low, high) = all
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), l| (a.min(*l), b.max(*l)));
    println!("{all:.1?}");
    assert!(high - low < 12.0, "{low} to {high}");
}

/// As many keys as there are hands for: one more lets the oldest go.
#[test]
fn it_has_so_many_hands() {
    let mut it = Clavinet::handed(RATE, 7, 2);
    for (k, note) in [48.0, 52.0, 55.0].into_iter().enumerate() {
        assert!(it.play(note, 0.8, k as u64, TRUE));
    }
    assert_eq!(it.steals(), 1);
    assert!(!it.let_go(0) && it.let_go(1) && it.let_go(2));
}

#[test]
fn driven_it_is_louder_a_little() {
    let of = |drive: f32| {
        let x = struck(Panel { drive, ..CLEAN }, TRUE, (48.0, 0.8), (0.5, 0.5));
        loud(&x, 0.0, 0.5)
    };
    let (own, full) = (of(0.0), of(36.0));
    assert!(
        (0.0..14.0).contains(&(full - own)),
        "{own}, driven {full} dB"
    );
}

#[test]
fn all_its_keys_driven_hard_stay_bounded_and_go_out() {
    let mut it = Clavinet::new(RATE, 7);
    it.set(Panel {
        drive: 36.0,
        bass: 18.0,
        treble: 18.0,
        round: 1.0,
        knock: 4.0,
        ring: 2.0,
        ..Panel::PLAIN
    });
    let mut x = Vec::new();
    for k in 0..KEYS {
        let how = Blow {
            hammer: 4.0,
            age: 1.0,
        };
        assert!(it.play(RANGE.0 + k as f32, 1.0, k as u64, how));
        x.extend(take(600, || it.run()));
    }
    x.extend(take(RATE as usize, || it.run()));
    assert_finite(&x);
    assert!(peak(&x) > 0.05 && peak(&x) < 2.0, "{}", peak(&x));
    for k in 0..KEYS {
        assert!(it.let_go(k as u64));
    }
    take((1.5 * RATE) as usize, || it.run());
    assert!(it.quiet());
    assert!(!it.play(RANGE.0 - 1.0, 1.0, 1, Blow::PLAIN));
}
