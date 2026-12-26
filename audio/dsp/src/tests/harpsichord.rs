//! The harpsichord: what is measured on four real ones, held with room, and
//! what its player draws.

use super::*;
use crate::harpsichord::{Harpsichord, KEYS, Pluck, RANGE, Stand, Stops};

/// From `from` to `to` seconds of `x` at [`RATE`].
fn part(x: &[f32], from: f32, to: f32) -> &[f32] {
    &x[(from * RATE) as usize..((to * RATE) as usize).min(x.len())]
}

/// One key held `held` seconds of `seconds`.
fn plucked(how: Pluck, note: f32, vel: f32, (held, seconds): (f32, f32)) -> Vec<f32> {
    let mut it = Harpsichord::new(RATE, 7);
    assert!(it.play(note, vel, false, Some(1), how));
    let up = (held * RATE) as usize;
    (0..(seconds * RATE) as usize)
        .map(|i| {
            if i == up {
                assert!(it.let_go(1));
            }
            it.run()
        })
        .collect()
}

fn with(stops: Stops) -> Pluck {
    Pluck {
        stops,
        ..Pluck::PLAIN
    }
}

const NONE: Stops = Stops {
    eight: 0.0,
    second: 0.0,
    four: 0.0,
    buff: 0.0,
};

/// Bright in its pluck and not after: measured at middle C on four, 0.9 to
/// 2.6 kHz in the first 40 ms and 450 to 710 Hz at 0.2 to 0.4 s.
#[test]
fn a_harpsichord_is_bright_in_its_pluck_and_not_after() {
    let x = plucked(Pluck::PLAIN, 60.0, 0.8, (1.0, 1.0));
    let first = x.iter().position(|v| v.abs() > 0.1 * peak(&x)).unwrap() as f32 / RATE;
    let (early, _) = spectrum(part(&x, first, first + 0.09), RATE, 4_000.0);
    let (late, _) = spectrum(part(&x, 0.2, 0.5), RATE, 4_000.0);
    println!("middle C: {early} Hz, then {late} Hz");
    assert!((600.0..3_000.0).contains(&early), "{early}");
    assert!((350.0..1_000.0).contains(&late), "{late}");
    assert!(late < early);
}

/// Each register is its own string: the second at the note, the 4' an octave
/// over it, and one that is in is not heard.
#[test]
fn the_registers_are_drawn_one_by_one() {
    let hz = crate::hz(57.0);
    let at = |stops: Stops, k: f32| {
        let x = plucked(with(stops), 57.0, 0.8, (1.0, 1.0));
        db_floor(tone(part(&x, 0.1, 0.9), RATE, hz * k))
    };
    let eight = Stops { eight: 1.0, ..NONE };
    let second = Stops {
        second: 1.0,
        ..NONE
    };
    let four = Stops { four: 1.0, ..NONE };
    for stops in [eight, second] {
        assert!(at(stops, 1.0) > at(four, 1.0) + 25.0);
    }
    assert!(at(four, 2.0) > at(four, 1.0) + 25.0);
    // (The second, plucked a fifth of the way along, has little of its fifth.)
    assert!(at(second, 5.0) - at(second, 1.0) < at(eight, 5.0) - at(eight, 1.0) - 10.0);
    // (With all of them in a key is no more than its wood: 16 to 20 dB under
    // the note, as under the real ones' notes.)
    let none = plucked(with(NONE), 57.0, 0.8, (0.5, 1.0));
    let one = plucked(with(eight), 57.0, 0.8, (0.5, 1.0));
    assert!(rms(part(&none, 0.1, 0.5)) < 0.16 * rms(part(&one, 0.1, 0.5)));
}

/// A quill lets go at one force: soft and hard differ by little (a decibel or
/// two), unless it is asked to feel the finger.
#[test]
fn touch_is_heard_as_much_as_it_is_asked() {
    let loud = |touch: f32, vel: f32| {
        let how = Pluck {
            touch,
            ..Pluck::PLAIN
        };
        db_floor(rms(&plucked(how, 60.0, vel, (0.5, 0.5))))
    };
    let quill = loud(0.15, 1.0) - loud(0.15, 0.2);
    let leather = loud(1.0, 1.0) - loud(1.0, 0.2);
    assert!((0.3..3.0).contains(&quill), "{quill}");
    assert!(leather > 8.0, "{leather}");
}

#[test]
fn leather_is_round_the_buff_is_short_and_low_strings_ring_longest() {
    let bright = |quill: f32| {
        let how = Pluck {
            quill,
            ..Pluck::PLAIN
        };
        centroid(
            part(&plucked(how, 60.0, 0.8, (0.3, 0.3)), 0.0, 0.2),
            RATE,
            crate::hz(60.0),
        )
    };
    let (leather, own) = (bright(0.25), bright(1.0));
    assert!(leather < 0.8 * own, "{leather} {own}");
    let falls = |how: Pluck, note: f32| {
        let x = plucked(how, note, 0.8, (2.0, 2.0));
        db_floor(rms(part(&x, 0.05, 0.25))) - db_floor(rms(part(&x, 1.5, 1.9)))
    };
    let buff = with(Stops {
        eight: 1.0,
        buff: 1.0,
        ..NONE
    });
    assert!(falls(buff, 60.0) > falls(Pluck::PLAIN, 60.0) + 8.0);
    assert!(falls(Pluck::PLAIN, 84.0) > falls(Pluck::PLAIN, 36.0) + 4.0);
}

#[test]
fn a_damper_stops_the_strings_and_the_jack_is_heard() {
    let x = plucked(Pluck::PLAIN, 60.0, 0.8, (0.5, 1.5));
    let left = db_floor(rms(part(&x, 1.0, 1.4))) - db_floor(rms(part(&x, 0.1, 0.4)));
    assert!(left < -40.0, "{left}");
    // (A high key, whose damped string leaves the wood alone to be heard.)
    let mut it = Harpsichord::new(RATE, 7);
    let mut quiet = Harpsichord::new(RATE, 7);
    quiet.stand(Stand {
        knock: 0.0,
        ..Stand::PLAIN
    });
    let fall = |it: &mut Harpsichord| {
        it.play(88.0, 0.8, false, Some(1), Pluck::PLAIN);
        let _ = take((3.0 * RATE) as usize, || it.run());
        it.let_go(1);
        rms(&take((0.05 * RATE) as usize, || it.run()))
    };
    assert!(fall(&mut it) > 3.0 * fall(&mut quiet));
}

#[test]
fn every_knob_and_every_key_is_sound() {
    for rate in RATES {
        let mut it = Harpsichord::new(rate, 3);
        for k in 0..KEYS {
            let end = k % 2 == 0;
            let to = |lo: f32, hi: f32| if end { lo } else { hi };
            let how = Pluck {
                stops: Stops {
                    eight: 1.0,
                    second: to(1.0, 0.0),
                    four: to(1.0, 0.3),
                    buff: to(0.0, 1.0),
                },
                quill: to(0.25, 4.0),
                touch: to(0.0, 1.0),
                age: to(-1.0, 1.0),
            };
            it.stand(Stand {
                ring: to(0.05, 2.0),
                release: to(32.0, 0.25),
                knock: to(4.0, 0.0),
            });
            assert!(it.play(RANGE.0 + k as f32, 0.9, false, Some(k as u64), how));
            it.express_one(k as u64, (to(-12.0, 12.0), 1.0, to(-1.0, 1.0)));
            let x = take((0.02 * rate) as usize, || it.run());
            assert_finite(&x);
            assert!(peak(&x) < 8.0 && peak(&x) > 1e-4, "key {k}: {}", peak(&x));
        }
        it.stand(Stand::PLAIN);
        for k in 0..KEYS {
            it.let_go(k as u64);
        }
        let _ = take((6.0 * rate) as usize, || it.run());
        assert!(it.quiet());
    }
    let mut it = Harpsichord::new(RATE, 3);
    let wrong = Pluck {
        quill: f32::NAN,
        touch: f32::INFINITY,
        ..Pluck::PLAIN
    };
    assert!(!it.play(f32::NAN, 1.0, false, None, wrong));
    assert!(!it.play(RANGE.0 - 1.0, 1.0, false, None, wrong));
    assert!(!it.play(60.0, 0.0, false, None, wrong));
    assert!(it.play(60.0, 1.0, true, None, wrong));
    assert_finite(&take(4_800, || it.run()));
}

/// Many keys at once, again and again, stay in bounds: the bridge they share
/// gives nothing it was not brought.
#[test]
fn full_chords_stay_bounded() {
    let mut it = Harpsichord::new(RATE, 5);
    let all = with(Stops {
        eight: 1.0,
        second: 1.0,
        four: 1.0,
        buff: 0.0,
    });
    let mut most = 0.0f32;
    for turn in 0..40u64 {
        for (k, note) in [41.0, 48.0, 53.0, 57.0, 60.0, 65.0, 69.0, 72.0]
            .into_iter()
            .enumerate()
        {
            it.play(note, 1.0, false, Some(turn * 8 + k as u64), all);
        }
        let x = take((0.1 * RATE) as usize, || it.run());
        assert_finite(&x);
        most = most.max(peak(&x));
    }
    assert!(most < 12.0, "{most}");
}
