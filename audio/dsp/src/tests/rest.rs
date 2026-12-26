//! What has died away is nothing, not a number next to nothing (under a float's
//! smallest whole one, 1.2e-38), which some machines reckon with a hundred times
//! as slowly: looked for in everything the organ, the bowed and the plucked strings keep,
//! while they play and long after.

use super::*;
use crate::cello::{Bow, Cello, Hand, Size};
use crate::{Lute, Organ, Pluck, Plucked, Press, Registration, hz};
use std::collections::BTreeMap;

/// The numbers in what a thing shows of itself that are next to nothing, by the
/// name last said before each.
fn next_to_nothing(thing: &dyn std::fmt::Debug) -> BTreeMap<String, usize> {
    let text = format!("{thing:?}");
    let mut found = BTreeMap::new();
    let mut name = "";
    for word in text.split(|c: char| " ,()[]{}".contains(c)) {
        if let Some(said) = word.strip_suffix(':') {
            name = said;
        } else if word.contains("e-")
            && word
                .parse::<f64>()
                .is_ok_and(|x| x != 0.0 && x.abs() < f64::from(f32::MIN_POSITIVE))
        {
            *found.entry(name.to_owned()).or_default() += 1;
        }
    }
    found
}

/// A chord held long, then four short ones, then silence: no pipe is reckoned
/// on after its sound, and no key held keeps what is gone.
#[test]
fn nothing_in_an_organ_is_next_to_nothing() {
    for registration in [Registration::ORGAN, Registration::PADS, Registration::PEDAL] {
        let mut organ = Organ::new(RATE, registration);
        let second = RATE as usize;
        for k in 0..9 * second {
            let (chord, hold) = match k {
                0 => (true, 5 * second),
                _ if k >= 6 * second && k < 8 * second && k % (second / 2) == 0 => {
                    (true, second / 8)
                }
                _ => (false, 0),
            };
            if chord {
                for note in [38.0, 50.0, 57.0, 62.0] {
                    organ.play(Press::Note, hz(note), hold as u64);
                }
            }
            organ.run();
            if k % (second / 20) == 0 {
                let found = next_to_nothing(&organ);
                let at = k as f32 / RATE;
                assert!(found.is_empty(), "{at} s: {found:?}");
            }
        }
    }
}

/// Bowed on one string, the bow lifted, and left to die away.
#[test]
fn nothing_in_a_bowed_string_is_next_to_nothing() {
    const R: f32 = 88_200.0;
    for size in Size::ALL.into_iter().chain([Size::LOW]) {
        let mut cello = Cello::of(&size, R, 1);
        let second = R as usize;
        for k in 0..14 * second {
            let bow = if k < 2 * second {
                Bow {
                    speed: 0.2,
                    force: 0.4,
                    place: 0.105 * size.length,
                    angle: size.on(1.0),
                    along: 0.1 + 0.2 * k as f32 / R,
                    flat: 1.0,
                    ..Bow::UP
                }
            } else {
                Bow::UP
            };
            cello.run(&bow, &Hand::OFF);
            if k % (second / 4) == 0 {
                let found = next_to_nothing(&cello);
                let at = k as f32 / R;
                assert!(found.is_empty(), "{at} s: {found:?}");
            }
        }
        assert!(!cello.sounds());
    }
}

/// One note held far longer than it rings, and the rest after: low and high.
#[test]
fn nothing_in_a_plucked_string_is_next_to_nothing() {
    for lute in [Lute::OUD, Lute::KANUN, Lute::TRES, Lute::TAMBURA] {
        for along in [0.0, 0.5, 1.0] {
            let (lo, hi) = lute.range();
            let mut strings = Plucked::new(RATE, lute, 4);
            let second = RATE as usize;
            strings.play(
                Pluck::Note,
                hz(lo + along * (hi - lo)),
                0.9,
                14 * second as u64,
                None,
            );
            for k in 0..18 * second {
                strings.run();
                if k % (second / 4) == 0 {
                    let found = next_to_nothing(&strings);
                    let at = k as f32 / RATE;
                    assert!(found.is_empty(), "{along} along, {at} s: {found:?}");
                }
            }
        }
    }
}

/// A level left to fall on its own is found.
#[test]
fn a_planted_leak_is_found() {
    #[derive(Debug)]
    #[allow(dead_code)]
    struct Left {
        level: f32,
        whole: f64,
    }
    let mut left = Left {
        level: 1.0,
        whole: 1.0e-9,
    };
    assert!(next_to_nothing(&left).is_empty());
    for _ in 0..500_000 {
        left.level *= 0.9998;
    }
    let found = next_to_nothing(&left);
    assert_eq!(found.get("level"), Some(&1), "{found:?}, {left:?}");
    assert_eq!(found.len(), 1);
}
