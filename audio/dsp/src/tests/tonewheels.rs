//! The tonewheel organ: its gears, its drawbars, its one percussion, its
//! clicks, what its keys take from each other, and the speaker's weight.

use super::*;
use crate::tonewheels::{BARS, Drawn, KEYS, RANGE, Tonewheels, wheel, wired};

const SEED: u32 = 7;

/// One drawbar out, no percussion and no click.
fn only(bar: usize) -> Drawn {
    let mut bars = [0.0; BARS];
    bars[bar] = 1.0;
    Drawn {
        bars,
        ping: 0.0,
        knock: 0.0,
        ..Drawn::JAZZ
    }
}

fn organ(drawn: Drawn) -> Tonewheels {
    let mut o = Tonewheels::new(CD_RATE, SEED);
    o.draw(drawn);
    o
}

fn heard(o: &mut Tonewheels, seconds: f32) -> Vec<f32> {
    take((seconds * CD_RATE) as usize, || o.run().0)
}

/// `notes` held together `seconds` long.
fn held(drawn: Drawn, notes: &[f32], seconds: f32) -> Vec<f32> {
    let mut o = organ(drawn);
    for (k, n) in notes.iter().enumerate() {
        assert!(o.play(*n, 0.8, k as u64, false));
    }
    heard(&mut o, seconds)
}

#[test]
fn whole_teeth_come_within_a_cent_or_two_of_the_scale() {
    assert_eq!(wheel(46), 440.0);
    for n in 1..=91 {
        let even = 440.0 * (f64::from(n - 46) / 12.0).exp2();
        let off = 1200.0 * (wheel(n) / even).log2();
        assert!(off.abs() < 2.0, "wheel {n} is {off:.2} cents off");
    }
}

#[test]
fn a_drawbar_with_no_wheel_folds_back_an_octave() {
    assert_eq!((wired(36, 0), wired(36, 2)), (13, 13));
    assert_eq!((wired(48, 0), wired(96, 2)), (13, 73));
    assert_eq!(wired(96, 8), wired(96, 5));
    for key in RANGE.0 as i32..=RANGE.1 as i32 {
        for bar in 0..BARS {
            assert!((13..=91).contains(&wired(key, bar)), "{key} {bar}");
        }
    }
}

/// Samples in a moment: a twentieth of a second.
const MOMENT: usize = 2205;

/// How loud `hz` is in `x`, as its power over moments too short for the
/// speaker to turn far in: what turns moves a tone's phase and its level.
fn passing(x: &[f32], hz: f32) -> f32 {
    let moments = x.as_chunks::<MOMENT>().0.iter();
    let n = moments.len().max(1) as f32;
    let powers = moments.map(|m| tone(m, CD_RATE, hz).powi(2));
    (powers.sum::<f32>() / n).sqrt()
}

#[test]
fn each_drawbar_is_its_own_harmonic_in_steps_of_three_decibels() {
    for bar in 0..BARS {
        let hz = wheel(wired(60, bar)) as f32;
        let x = held(only(bar), &[60.0], 1.5);
        let part = |x: &[f32]| db_floor(passing(span(x, 0.2, 1.45), hz));
        let all = db_floor((2.0 * crate::measure::power(span(&x, 0.2, 1.45))).sqrt());
        assert!(part(&x) > all - 1.5, "bar {bar}: {} of {all}", part(&x));
        let mut less = only(bar);
        less.bars[bar] = 7.0 / 8.0;
        let step = part(&x) - part(&held(less, &[60.0], 1.5));
        assert!(
            (2.4..=3.4).contains(&step),
            "bar {bar}: a step of {step} dB"
        );
    }
}

/// The percussion is one condenser: a key struck alone has it, one struck
/// while another is down has not, and it is back once all are up.
#[test]
fn the_percussion_waits_for_every_key_to_come_up() {
    let drawn = Drawn {
        ping: 1.0,
        ..only(2)
    };
    let hz = wheel(wired(72, 4)) as f32;
    // (Always struck a second and a half in, the speaker where it then is;
    // the low key goes down first and comes up at `up`, if it is played.)
    let struck = |up: Option<f32>| {
        let mut o = organ(drawn);
        assert!(o.play(60.0, 0.8, 9, false));
        heard(&mut o, 0.1);
        o.let_go(9);
        heard(&mut o, 0.4);
        if let Some(up) = up {
            assert!(o.play(48.0, 0.8, 2, false));
            heard(&mut o, up);
            o.let_go(2);
            heard(&mut o, 1.0 - up);
        } else {
            heard(&mut o, 1.0);
        }
        assert!(o.play(72.0, 0.8, 3, false));
        passing(&heard(&mut o, 0.15), hz)
    };
    let (alone, again) = (struck(None), struck(Some(0.7)));
    let under = {
        let mut o = organ(drawn);
        assert!(o.play(60.0, 0.8, 9, false));
        heard(&mut o, 0.1);
        o.let_go(9);
        heard(&mut o, 0.4);
        assert!(o.play(48.0, 0.8, 2, false));
        heard(&mut o, 1.0);
        assert!(o.play(72.0, 0.8, 3, false));
        passing(&heard(&mut o, 0.15), hz)
    };
    assert!(
        alone > 5.0 * under,
        "{alone} alone, {under} under a held key"
    );
    assert!(
        (0.9..1.1).contains(&(again / alone)),
        "{again} after {alone}"
    );
}

#[test]
fn a_key_clicks_as_much_as_it_is_let() {
    let top = |knock: f32| {
        let x = held(Drawn { knock, ..only(2) }, &[48.0], 0.2);
        let x = span(&x, 0.0, 0.03);
        let steps: Vec<f32> = x.windows(3).map(|w| w[2] - 2.0 * w[1] + w[0]).collect();
        crate::measure::power(&steps).sqrt()
    };
    let (none, own, much) = (top(0.0), top(1.0), top(4.0));
    assert!(own > 2.0 * none && much > 2.0 * own, "{none} {own} {much}");
}

/// Two keys on one wheel are not twice as loud: they share what it gives.
#[test]
fn keys_that_share_a_wheel_rob_each_other() {
    let mut drawn = only(2);
    drawn.bars[3] = 1.0;
    assert_eq!(wired(60, 2), wired(48, 3));
    let hz = wheel(wired(60, 2)) as f32;
    let of = |notes: &[f32]| passing(span(&held(drawn, notes, 1.2), 0.2, 1.2), hz);
    let (high, low, both) = (of(&[60.0]), of(&[48.0]), of(&[48.0, 60.0]));
    let most = high + low;
    assert!((0.6..0.93).contains(&(both / most)), "{both} of {most}");
}

/// The horn is light and the drum is heavy.
#[test]
fn the_horn_is_up_to_speed_long_before_the_drum() {
    let mut o = organ(only(2));
    assert!(o.play(60.0, 0.8, 1, false));
    heard(&mut o, 0.5);
    let slow = o.speeds();
    assert!(
        (0.7..0.9).contains(&slow.0) && (0.6..0.75).contains(&slow.1),
        "{slow:?}"
    );
    o.draw(Drawn {
        spin: 1.0,
        ..only(2)
    });
    heard(&mut o, 1.0);
    let (horn, drum) = o.speeds();
    assert!(horn > 5.5 && drum < 4.0, "{horn} {drum} after a second");
    heard(&mut o, 8.0);
    let (horn, drum) = o.speeds();
    assert!(horn > 6.6 && drum > 5.5, "{horn} {drum} after nine");
}

/// As it turns a note swells and fades, and is never put out.
#[test]
fn the_speaker_swells_and_does_not_silence() {
    for (bar, least, most) in [(2, 1.5, 14.0), (5, 3.0, 24.0)] {
        let x = held(only(bar), &[60.0], 3.0);
        let of = |m: &[f32; 882]| span_level(m, 0.0, 1.0);
        let all: Vec<f32> = span(&x, 0.3, 3.0)
            .as_chunks::<882>()
            .0
            .iter()
            .map(of)
            .collect();
        let (low, high) =
            (all.iter()).fold((f32::MAX, f32::MIN), |(a, b), l| (a.min(*l), b.max(*l)));
        assert!(
            (least..=most).contains(&(high - low)),
            "bar {bar}: {}",
            high - low
        );
    }
}

/// A drawbar drawn while a key is down finds its wheel where it would have
/// been.
#[test]
fn a_wheel_turns_unheard() {
    let mut late = organ(only(2));
    let mut both = only(2);
    both.bars[3] = 1.0;
    let mut soon = organ(both);
    assert!(late.play(60.0, 0.8, 1, false) && soon.play(60.0, 0.8, 1, false));
    heard(&mut late, 0.5);
    heard(&mut soon, 0.5);
    late.draw(both);
    heard(&mut late, 0.5);
    heard(&mut soon, 0.5);
    let (a, b) = (heard(&mut late, 0.2), heard(&mut soon, 0.2));
    let off: Vec<f32> = a.iter().zip(&b).map(|(a, b)| a - b).collect();
    assert!(rms(&off) < 0.02 * rms(&b), "{} of {}", rms(&off), rms(&b));
}

/// Set fast before a note of it has been heard, it has long been turning.
#[test]
fn a_speaker_set_fast_from_the_start_is_fast() {
    let mut o = organ(Drawn {
        spin: 1.0,
        ..only(2)
    });
    assert!(o.play(60.0, 0.8, 1, false));
    heard(&mut o, 0.1);
    assert!(o.speeds().0 > 6.5 && o.speeds().1 > 5.4, "{:?}", o.speeds());
}

/// What is heard with every drawbar in: the other wheels, more of them the
/// older it is.
#[test]
fn an_old_one_leaks() {
    let leaks = |age: f32| {
        let drawn = Drawn {
            bars: [0.0; BARS],
            age,
            ..only(0)
        };
        span_level(&held(drawn, &[60.0], 1.0), 0.2, 1.0)
    };
    let (new, own, old) = (leaks(-1.0), leaks(0.0), leaks(1.0));
    let full = span_level(&held(only(2), &[60.0], 1.0), 0.2, 1.0);
    assert!(own > new + 6.0 && old > own + 6.0, "{new} {own} {old}");
    assert!((-60.0..-25.0).contains(&(own - full)), "{own} under {full}");
}

/// More keys than there are, every drawbar out and the valve driven as hard
/// as can be: bounded, and silent soon after.
#[test]
fn a_full_manual_driven_hard_stays_bounded_and_goes_out() {
    let mut o = organ(Drawn {
        bars: [1.0; BARS],
        drive: 36.0,
        knock: 4.0,
        chorus: 1.0,
        age: 1.0,
        spin: 1.0,
        ..Drawn::JAZZ
    });
    for k in 0..KEYS as u64 + 4 {
        assert!(o.play(RANGE.0 + 3.0 * k as f32, 1.0, k, false));
    }
    let x = heard(&mut o, 2.0);
    assert_finite(&x);
    let peak = x.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(peak > 0.01 && peak < 2.0, "{peak}");
    for k in 0..KEYS as u64 + 4 {
        o.let_go(k);
    }
    let x = heard(&mut o, 1.0);
    assert!(o.quiet());
    assert!(span_level(&x, 0.8, 1.0) < -80.0);
}

/// Driven, a chord breaks up and is about as loud.
#[test]
fn driven_it_is_about_as_loud() {
    let of = |drive: f32| {
        let x = held(
            Drawn {
                drive,
                ..Drawn::JAZZ
            },
            &[48.0, 55.0, 60.0, 64.0],
            1.5,
        );
        span_level(&x, 0.3, 1.5)
    };
    let (own, half, full) = (of(0.0), of(18.0), of(36.0));
    for driven in [half, full] {
        assert!(
            (driven - own).abs() < 6.0,
            "{own}, then {half} and {full} dB"
        );
    }
}

/// Its stroke's length, its swirl's and its speaker's speeds and how far off it
/// is heard, from end to end while it plays: sound, and about as loud.
#[test]
fn what_turns_and_rings_goes_from_end_to_end() {
    type Knob = (f32, f32, fn(&mut Drawn, f32));
    let ends: [Knob; 4] = [
        (0.2, 4.0, |d, v| d.rings = v),
        (0.25, 3.0, |d, v| d.swirls = v),
        (0.4, 2.0, |d, v| d.turns = v),
        (0.0, 1.0, |d, v| d.far = v),
    ];
    for (which, (from, to, turn)) in ends.into_iter().enumerate() {
        let mut drawn = Drawn {
            chorus: 1.0,
            spin: 1.0,
            ..Drawn::JAZZ
        };
        let mut o = organ(drawn);
        assert!(o.play(60.0, 0.8, 1, false));
        let mut x = Vec::new();
        for way in 0..100 {
            turn(&mut drawn, from + (to - from) * way as f32 / 99.0);
            o.draw(drawn);
            x.extend(heard(&mut o, 0.02));
        }
        assert_finite(&x);
        let (early, late) = (span_level(&x, 0.3, 0.8), span_level(&x, 1.4, 1.9));
        assert!(
            (early - late).abs() < 9.0,
            "{which}: {early} then {late} dB"
        );
    }
}

/// A key bent by its note is where it is bent to.
#[test]
fn a_note_bends() {
    let mut o = organ(only(2));
    assert!(o.play(60.0, 0.8, 1, false));
    let x = take(CD_RATE as usize, || {
        o.express(|_| (2.0, 1.0, 0.0));
        o.run().0
    });
    let to = wheel(wired(60, 2)) as f32 * (2.0f32 / 12.0).exp2();
    let off = cents_within(span(&x, 0.2, 1.0), to, 0.9, 1.1);
    assert!(off.abs() < 12.0, "{off} cents");
}
