//! Things that ring: the modal bank and the string.

use super::*;
use crate::*;

#[test]
fn a_mode_rings_at_its_pitch_and_level_for_its_time_at_every_rate() {
    for rate in RATES {
        // A low mode too: in tune far below the rate.
        for (freq, t60, amp) in [(31.0, 4.0, 0.7), (440.0, 0.5, 1.0), (9000.0, 0.25, 0.3)] {
            let mut bank = Modal::new(rate, [(freq, t60, amp)]);
            assert_eq!(bank.level(), 0.0);
            assert!(take(100, || bank.run(0.0)).iter().all(|v| *v == 0.0));
            bank.strike(1.0);
            assert_near(bank.level(), amp, 1.001);
            let x = take((t60 * rate) as usize, || bank.run(0.0));
            let early = &x[..x.len() / 4];
            assert_near(peak(early), amp, 1.1);
            let found = loudest(early, rate, freq * 0.9, freq * 1.1);
            assert!(
                (found - freq).abs() < freq * 0.004,
                "{freq} Hz rang at {found} at {rate}"
            );
            // 60 dB down after its ring time.
            assert_near(bank.level(), amp * 0.001, 1.05);
            // A second strike adds to what rings; silence stops it.
            bank.strike(2.0);
            assert!(bank.level() > 1.9 * amp);
            bank.silence();
            assert!(bank.level() == 0.0 && bank.run(0.0) == 0.0);
        }
    }
}

#[test]
fn a_bank_can_be_bent_damped_and_driven() {
    // Bent, it rings on at the new pitch, as loud, for as long.
    let mut bank = Modal::new(RATE, [(500.0, 2.0, 1.0), (800.0, 2.0, 0.5)]);
    bank.strike(1.0);
    take(1000, || bank.run(0.0));
    let before = bank.level();
    bank.bend(1.5);
    assert_eq!(bank.level(), before);
    let x = take(9600, || bank.run(0.0));
    assert!((loudest(&x, RATE, 600.0, 900.0) - 750.0).abs() < 2.0);
    assert!(tone(&x, RATE, 1200.0) > 0.2 && tone(&x, RATE, 500.0) < 0.02);
    assert_near(bank.level(), before * 0.001f32.powf(0.1), 1.02);
    // Damped, every mode is cut to the damper's time; a damper longer than
    // a mode's own ring leaves that mode alone.
    let mut bank = Modal::new(RATE, [(500.0, 2.0, 1.0), (800.0, 0.05, 1.0)]);
    bank.strike(1.0);
    bank.damp(0.1);
    take(4800, || bank.run(0.0));
    assert_near(bank.level(), 0.001, 1.1);
    // A mode changed while it rings keeps what it rings with.
    let mut bank = Modal::new(RATE, [(500.0, 2.0, 1.0)]);
    bank.strike(1.0);
    bank.set(0, 700.0, 2.0, 0.1);
    assert_near(bank.level(), 1.0, 1.001);
    bank.set(5, 100.0, 1.0, 1.0);
    assert_near(bank.level(), 1.0, 1.001);
    // Driven by a sound, it answers at its own pitch far more than off it.
    let answer = |freq: f32| {
        let mut bank = Modal::new(RATE, [(1000.0, 0.3, 1.0)]);
        let y: Vec<f32> = sine(RATE, freq, 9600)
            .iter()
            .map(|v| bank.run(*v))
            .collect();
        rms(&y)
    };
    assert!(answer(1000.0) > 20.0 * answer(1300.0));
}

#[test]
fn modes_that_cannot_sound_are_silent() {
    // At or over half the rate, at zero, below it, not a number.
    for freq in [
        24_000.0,
        30_000.0,
        1e9,
        0.0,
        -440.0,
        f32::NAN,
        f32::INFINITY,
    ] {
        let mut bank = Modal::new(RATE, [(freq, 1.0, 1.0)]);
        let mut noise = White::new(1);
        bank.strike(1.0);
        let x = take(4800, || bank.run(noise.sample()));
        assert_finite(&x);
        assert!(peak(&x[2..]) == 0.0, "a mode at {freq} Hz sounded");
    }
    // A ring time of nothing, less or not a number is a click, not a crash;
    // a bend out of the band silences rather than aliases.
    for t60 in [0.0, -1.0, f32::NAN] {
        let mut bank = Modal::new(RATE, [(440.0, t60, 1.0)]);
        bank.strike(1.0);
        let x = take(4800, || bank.run(0.0));
        assert_finite(&x);
        assert!(peak(&x[100..]) < 1e-6);
    }
    let mut bank = Modal::new(RATE, [(8000.0, 1.0, 1.0)]);
    bank.strike(1.0);
    bank.bend(4.0);
    assert!(peak(&take(100, || bank.run(0.0))[2..]) == 0.0);
}

/// "Tuned to a fraction of a sample, so high notes are in tune", and
/// "ringing as long as asked at any pitch".
#[test]
fn a_string_is_in_tune_and_rings_as_long_as_asked_at_every_rate() {
    for rate in RATES {
        for (freq, bright) in [
            (41.2, 1.0),
            (110.0, 0.2),
            (440.0, 0.6),
            (1318.5, 0.0),
            (2637.0, 1.0),
            (4186.0, 0.5),
        ] {
            let t60 = 0.8;
            let mut string = KsString::new(rate, 30.0, freq, t60, bright, 7);
            string.pulse(0.9, 0.13, 1.0);
            let n = (rate * t60) as usize;
            let x = take(n + n / 4, || string.run(0.0));
            assert_near(peak(&x[..(rate / freq) as usize + 1]), 0.9, 1.01);
            let window = n / 4;
            let found = loudest(&x[..n], rate, freq * 0.97, freq * 1.03);
            // Within 5 cents from 80 Hz to 2 kHz, 9 below and above.
            assert!(
                (found - freq).abs()
                    < freq
                        * if (80.0..2000.0).contains(&freq) {
                            0.0029
                        } else {
                            0.005
                        },
                "{freq} Hz sounded at {found} at {rate}"
            );
            // The note itself is 60 dB down a ring time later: within 6 dB.
            let (start, end) = (tone(&x[..window], rate, found), tone(&x[n..], rate, found));
            let fell = 20.0 * (end / start).log10();
            assert!(
                (fell + 60.0).abs() < 6.0,
                "{freq} Hz, bright {bright}, at {rate}: fell {fell} dB in its ring time"
            );
        }
    }
}

#[test]
fn a_string_can_be_picked_damped_retuned_and_driven() {
    let mut string = KsString::new(RATE, 40.0, 220.0, 3.0, 0.8, 3);
    assert!(string.level() == 0.0 && string.run(0.0) == 0.0);
    // Picked: its level reads at once, the pulse has no offset, and where
    // it is picked takes out the harmonics with a node there.
    string.pulse(0.8, 0.5, 1.0);
    assert_eq!(string.level(), 0.8);
    let x = take(9600, || string.run(0.0));
    assert!(mean(&x[..218]).abs() < 0.01);
    let middle = tone(&x, RATE, 440.0) / tone(&x, RATE, 220.0);
    string.pulse(0.8, 0.12, 1.0);
    let x = take(9600, || string.run(0.0));
    let bridge = tone(&x, RATE, 440.0) / tone(&x, RATE, 220.0);
    assert!(
        middle < 0.15 && bridge > 3.0 * middle,
        "picked at the middle {middle}, near the bridge {bridge}"
    );
    // A soft pick is rounder than a hard one.
    let top = |hardness: f32| {
        let mut s = KsString::new(RATE, 40.0, 220.0, 3.0, 1.0, 3);
        s.pulse(1.0, 0.13, hardness);
        let x = take(2400, || s.run(0.0));
        let mut hp = Biquad::highpass(RATE, 5000.0, 0.7);
        rms(&x.iter().map(|v| hp.run(*v)).collect::<Vec<_>>()) / rms(&x)
    };
    assert!(top(1.0) > 3.0 * top(0.0));
    // A finger on it: it dies in the damper's time, and the damper can be
    // pressed every sample.
    let level = string.level();
    assert!(level > 0.1);
    take(24_000, || {
        string.damp(0.05);
        string.run(0.0)
    });
    assert!(string.level() < level * 0.01);
    // Retuned while it rings (a slide), it rings on at the new pitch.
    let mut string = KsString::new(RATE, 40.0, 220.0, 3.0, 0.8, 3);
    string.pulse(1.0, 0.13, 1.0);
    take(2400, || string.run(0.0));
    string.tune(330.0, 3.0);
    let x = take(9600, || string.run(0.0));
    assert!((loudest(&x[2400..], RATE, 200.0, 400.0) - 330.0).abs() < 2.0);
    assert!(string.level() > 0.05);
    // Driven, it answers its own note far more than another.
    let answer = |freq: f32| {
        let mut s = KsString::new(RATE, 40.0, 220.0, 1.0, 0.8, 3);
        rms(&sine(RATE, freq, 24_000)
            .iter()
            .map(|v| s.run(0.01 * v))
            .collect::<Vec<_>>())
    };
    assert!(answer(220.0) > 10.0 * answer(275.0));
    // The same seed plucks the same string; another seed another.
    let pluck = |seed: u32| {
        let mut s = KsString::new(RATE, 40.0, 220.0, 1.0, 0.8, seed);
        s.pulse(1.0, 0.13, 1.0);
        take(1000, || s.run(0.0))
    };
    assert_eq!(pluck(5), pluck(5));
    assert_ne!(pluck(5), pluck(6));
}

/// "The loss can't be above 1, or the lows would grow without end":
/// whatever a string is asked for, it rings down, never up.
#[test]
fn a_string_asked_for_anything_rings_down() {
    let mut rand = Rand::new(16);
    for round in 0..150 {
        let rate = RATES[rand.below(3)];
        let lowest = rand.wild(20.0, 200.0);
        let mut string = KsString::new(
            rate,
            lowest,
            rand.wild(20.0, 5000.0),
            rand.wild(0.01, 20.0),
            rand.wild(0.0, 1.0),
            round,
        );
        string.pulse(1.0, rand.in_(-0.5, 1.0), rand.in_(-1.0, 2.0));
        assert!(string.level() <= 1.0);
        let mut loudest = 0.0f32;
        for i in 0..30_000 {
            match rand.below(3000) {
                0 => string.tune(rand.wild(20.0, 5000.0), rand.wild(0.01, 20.0)),
                1 => string.set_bright(rand.wild(0.0, 1.0)),
                2 => string.damp(rand.wild(0.01, 20.0)),
                _ => {}
            }
            let y = string.run(0.0);
            assert!(
                y.is_finite() && string.level().is_finite(),
                "round {round}, sample {i}"
            );
            loudest = loudest.max(y.abs());
        }
        // A retune moves the loop's length, which can stack what rings a
        // little; it never runs away.
        assert!(loudest < 4.0, "round {round}: {loudest}");
        // A pluck of nothing is nothing.
        string.pulse(0.0, 0.2, 0.5);
    }
}

#[test]
fn a_bright_string_keeps_its_top_and_a_dull_one_loses_it() {
    // How fast its fortieth partial falls, in dB a second: the string's own loss,
    // whatever it was plucked with.
    let falls = |bright: f32| {
        let mut string = KsString::new(RATE, 40.0, 110.0, 3.0, bright, 9);
        string.pulse(1.0, 0.13, 1.0);
        let x = take(9600, || string.run(0.0));
        // (Faded in and out: heard from edge to edge, its neighbours are in it.)
        let part = |x: &[f32]| {
            let faded: Vec<f32> = x
                .iter()
                .zip(crate::measure::hann(x.len()))
                .map(|(x, w)| x * w)
                .collect();
            20.0 * tone(&faded, RATE, 4400.0).log10()
        };
        (part(&x[..4800]) - part(&x[4800..])) / 0.1
    };
    // What it is asked for: 60 dB in its 3 s at the note, and what a pass through
    // the two taps takes of the partial beside the note, 110 times a second.
    let asked = |bright: f32| {
        let dark = 0.5 * (1.0 - bright);
        let taps = |hz: f32| {
            let across =
                2.0 * dark * (1.0 - dark) * (1.0 - (std::f32::consts::TAU * hz / RATE).cos());
            10.0 * (1.0 - across).log10()
        };
        20.0 + 110.0 * (taps(110.0) - taps(4400.0))
    };
    for bright in [0.0, 0.5, 1.0] {
        let (falls, asked) = (falls(bright), asked(bright));
        assert!(
            (falls - asked).abs() < 1.0,
            "{bright}: {falls} dB a second for {asked}"
        );
    }
    // (A string a tenth duller than it should be is caught.)
    let wrong = falls(0.4) - asked(0.5);
    assert!(wrong > 1.0, "only {wrong} dB a second off");
    // Past 0..1 is the end of it.
    assert!(falls(7.0) == falls(1.0) && falls(-7.0) == falls(0.0));
}

/// "In double precision, so a low mode is in tune": 30 Hz to a cent,
/// counted in whole cycles over two seconds.
#[test]
fn a_low_mode_is_in_tune_to_a_cent() {
    for rate in RATES {
        let mut bank = Modal::new(rate, [(30.0, 8.0, 1.0)]);
        bank.strike(1.0);
        let x = take(2 * rate as usize, || bank.run(0.0));
        // Where it crosses zero going up, to a fraction of a sample.
        let ups: Vec<f64> = x
            .windows(2)
            .enumerate()
            .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
            .map(|(i, w)| i as f64 + f64::from(w[0] / (w[0] - w[1])))
            .collect();
        let cycles = (ups.len() - 1) as f64;
        let freq = cycles * f64::from(rate) / (ups[ups.len() - 1] - ups[0]);
        let cents = 1200.0 * (freq / 30.0).log2();
        assert!(
            cents.abs() < 1.0,
            "30 Hz rang at {freq} Hz at {rate}: {cents} cents"
        );
    }
}

/// A damped bank stays damped while it is bent: the bend keeps the ring
/// the damper left.
#[test]
fn a_damped_bank_stays_damped_while_it_is_bent() {
    let ring = |bend: bool| {
        let mut bank = Modal::new(RATE, [(220.0, 2.0, 1.0), (440.0, 2.0, 0.5)]);
        bank.strike(1.0);
        bank.damp(0.05);
        if bend {
            bank.bend(1.01);
        }
        for _ in 0..(0.2 * RATE) as usize {
            bank.run(0.0);
        }
        bank.level()
    };
    assert!(ring(true) < 2.0 * ring(false) + 1e-6, "{} bent", ring(true));
}

/// [`Modal::lean`]: a mode leaned sounds that part higher or lower, rings
/// as long as it did, and is back where it was set when leaned by nothing;
/// leaned past a twentieth it is a twentieth, and by no number not at
/// all.
#[test]
fn a_leaned_mode_is_that_much_off_and_rings_as_long() {
    for freq in [150.0, 2000.0, 9000.0] {
        let rung = |part: f32| {
            let mut bank = Modal::new(RATE, [(freq, 1.0, 1.0)]);
            bank.lean(0, part);
            bank.strike(1.0);
            let x = take(RATE as usize / 2, || bank.run(0.0));
            let found = loudest(&x, RATE, freq * 0.9, freq * 1.1);
            (found / freq, bank.level())
        };
        let (plain, level) = rung(0.0);
        assert!((plain - 1.0).abs() < 0.002);
        for part in [-0.03, -0.004, 0.01, 0.05] {
            let (ratio, left) = rung(part);
            assert!(
                (ratio - (1.0 + part)).abs() < 0.002,
                "{freq} Hz leaned {part} is at {ratio}"
            );
            assert_near(left, level, 1.01);
        }
        assert!((rung(0.5).0 - 1.05).abs() < 0.002);
        assert!((rung(f32::NAN).0 - 1.0).abs() < 0.002);
        // Leaned again, it leans from where it was set, not from where
        // it leaned to; and setting it puts it back.
        let mut bank = Modal::new(RATE, [(freq, 1.0, 1.0)]);
        for _ in 0..100 {
            bank.lean(0, 0.02);
        }
        bank.lean(0, 0.0);
        bank.strike(1.0);
        let x = take(RATE as usize / 2, || bank.run(0.0));
        assert!((loudest(&x, RATE, freq * 0.9, freq * 1.1) / freq - 1.0).abs() < 0.002);
    }
    // A mode that is not there is not leaned.
    let mut bank = Modal::new(RATE, [(440.0, 1.0, 1.0)]);
    bank.lean(7, 0.01);
    assert_eq!(bank.level(), 0.0);
}

/// Scratch, never merged: the string as it was and as it is, its join where it was,
/// through the same hands: every sample the same to the bit.
#[test]
fn scratch_the_string_is_the_one_it_was() {
    use crate::string_old::KsString as Old;
    let (mut looked, mut told, mut strokes) = (0u64, 0u32, 0u32);
    for round in 0..400u32 {
        let mut rand = Rand::new(round + 1);
        let hz = 28.0 * 2f32.powf(rand.in_(0.0, 5.5));
        let bright = rand.in_(0.0, 1.0);
        let t60 = rand.in_(0.2, 9.0);
        let mut a = Old::new(44_100.0, 20.0, hz, t60, bright, round);
        let mut b = KsString::new(44_100.0, 20.0, hz, t60, bright, round);
        let coils = rand.in_(0.0, 1.0) < 0.6;
        // (Planted: one round in ten the new one is another string.)
        let planted = round % 10 == 9;
        if planted {
            b.wear(0.5);
        }
        let mut same = true;
        for i in 0..12_000u32 {
            if i % 300 == 0 {
                let what = rand.in_(0.0, 14.0) as u32;
                let (x, y, z) = (rand.in_(0.0, 1.0), rand.in_(0.0, 1.0), rand.in_(0.0, 1.0));
                let what = if i == 0 { 1 } else { what };
                macro_rules! both { ($($t:tt)*) => {{ a.$($t)*; b.$($t)*; }} }
                match what {
                    0 => both!(pulse(x, 0.5 * y, z)),
                    1 | 2 => both!(plectrum(x, 0.5 * y, z, 1.4 * y, x > 0.5)),
                    3 => both!(retune(hz * (0.6 + x))),
                    4 => both!(tune(hz * (0.6 + x), 0.1 + 5.0 * y)),
                    5 => both!(stiffen(1e-3 * x * x)),
                    6 if !planted => both!(wear(12.0 * x)),
                    7 => both!(palm(if x > 0.3 {
                        Some(200.0 + 3000.0 * y)
                    } else {
                        None
                    })),
                    8 => both!(palm_on(if x > 0.3 {
                        Some(200.0 + 3000.0 * y)
                    } else {
                        None
                    })),
                    9 => both!(damp(0.05 + 3.0 * x)),
                    10 => both!(set_bright(x)),
                    11 => both!(touch(1 + (6.0 * x) as u32)),
                    12 => both!(fingertip(x - 0.5, 0.001 + 0.002 * y)),
                    13 if x > 0.8 => both!(silence()),
                    _ => {}
                }
                strokes += u32::from(what < 3);
                if coils && (i == 0 || what == 6) {
                    both!(listen([0.05 + 0.2 * x, 0.06 + 0.2 * y], hz));
                }
            }
            if i % 300 < 100 && i > 3000 {
                a.brush(0.1, 0.4);
                b.brush(0.1, 0.4);
            }
            let input = if i % 7 == 0 {
                rand.in_(-0.01, 0.01)
            } else {
                0.0
            };
            // (In one step, and in two as on a bridge.)
            let (x, y) = if round % 2 == 0 {
                (a.run(input), b.run(input))
            } else {
                let (p, q) = (a.arrive(), b.arrive());
                same &= p.to_bits() == q.to_bits();
                (a.leave(input - 0.01 * p), b.leave(input - 0.01 * q))
            };
            same &= x.to_bits() == y.to_bits() && a.level().to_bits() == b.level().to_bits();
            same &= a.sent(37).to_bits() == b.sent(37).to_bits();
            if coils {
                same &= a.heard().to_bits() == b.heard().to_bits();
            }
            looked += 1;
        }
        assert!(
            planted || same,
            "round {round} at {hz} Hz is another string"
        );
        told += u32::from(planted && !same);
    }
    println!("{looked} samples of {strokes} strokes the same; {told} of 40 planted told");
    assert_eq!(told, 40);
}
