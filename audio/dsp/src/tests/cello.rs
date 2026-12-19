//! The physical cello: what its words promise of strings, a bridge, a
//! body, a bow and a hand, measured.

use super::*;
use crate::cello::{Ask, Bow, Cellist, Cello, Hand, LENGTH, STRINGS, Stop, one_slip, player};

/// The cello's own rate: twice what is listened to.
const R: f32 = 88_200.0;
/// The strings' wave impedances, lowest first.
const Z: [f32; STRINGS] = [1.44, 1.0, 0.67, 0.56];

fn bow(string: f32, force: f32, speed: f32, place: f32) -> Bow {
    Bow {
        speed,
        force,
        place: place * LENGTH,
        angle: Bow::on(string),
        ..Bow::UP
    }
}

/// The weight a string wants of a bow at `speed`, a share `place` of the
/// open string from the bridge, the string stopped `up` semitones.
fn wanted(string: usize, up: f32, speed: f32, place: f32) -> f32 {
    1.1 * Z[string] * speed * 2f32.powf(-up / 12.0) / place
}

fn stopped(cello: &Cello, string: usize, hz: f32) -> Hand {
    let mut hand = Hand::OFF;
    if hz > Cello::open(string) * 1.001 {
        hand.stops[string][0] = Stop {
            at: cello.stop(string, hz),
            firm: 1.0,
        };
    }
    hand
}

/// A steady stroke: the string's pull on the bridge, whether it slid
/// under the hair, and what one microphone heard, a sample each.
fn stroke(
    cello: &mut Cello,
    string: usize,
    hz: f32,
    bow: Bow,
    seconds: f32,
) -> (Vec<f32>, Vec<bool>, Vec<f32>) {
    let hand = stopped(cello, string, hz);
    let n = (seconds * R) as usize;
    let (mut pull, mut slid, mut heard) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..n {
        let up = (i as f32 / (0.03 * R)).min(1.0);
        let now = Bow {
            speed: bow.speed * up,
            ..bow
        };
        heard.push(cello.run(&now, &hand)[0]);
        let (_, slip, at_bridge) = cello.felt(string);
        pull.push(at_bridge);
        slid.push(slip != 0.0);
    }
    (pull, slid, heard)
}

/// `seconds` with the bow off the strings.
fn left(cello: &mut Cello, hand: &Hand, seconds: f32) -> Vec<f32> {
    take((seconds * R) as usize, || cello.run(&Bow::UP, hand)[0])
}

fn last<T>(x: &[T], seconds: f32) -> &[T] {
    &x[x.len() - (seconds * R) as usize..]
}

/// The pitch of `x` near `hz`, by the lag at which it is most like itself.
fn pitch(x: &[f32], hz: f32) -> f32 {
    let like = |lag: usize| -> f32 { x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum() };
    let (lo, hi) = ((R / (hz * 1.25)) as usize, (R / (hz / 1.25)) as usize);
    let best = (lo..=hi)
        .max_by(|a, b| like(*a).total_cmp(&like(*b)))
        .unwrap();
    let (a, b, c) = (like(best - 1), like(best), like(best + 1));
    R / (best as f32 + 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-12))
}

fn cents(got: f32, of: f32) -> f32 {
    1200.0 * (got / of).log2()
}

/// A string under a well-drawn bow sounds its note and lets go of the hair
/// once a period (Helmholtz's motion): every string, open and stopped a
/// third up, at the weight its impedance, the bow's speed and its place
/// ask for. (Its note within 40 cents: a bowed string does not sound quite
/// what its length says, which is what a player's ear is for.)
#[test]
fn a_string_under_a_well_drawn_bow_sounds_its_note_and_slips_once_a_period() {
    for string in 0..STRINGS {
        for up in [0.0f32, 4.0] {
            let hz = Cello::open(string) * 2f32.powf(up / 12.0);
            let mut cello = Cello::new(R, 1);
            let weight = wanted(string, up, 0.25, 0.105);
            let (pull, slid, _) = stroke(
                &mut cello,
                string,
                hz,
                bow(string as f32, weight, 0.25, 0.105),
                1.2,
            );
            let got = pitch(last(&pull, 0.3), hz);
            assert!(
                cents(got, hz).abs() < 40.0,
                "string {string} +{up}: {got} Hz for {hz}"
            );
            assert!(
                one_slip(last(&slid, 0.3), R / got),
                "string {string} +{up}: not one slip a period"
            );
        }
    }
}

/// The weights a string takes are bounded both ways (Schelleng): under a
/// bow far too light the string lets go more than once a period, and
/// under one far too heavy the note is dragged off its pitch by a
/// semitone or more.
#[test]
fn a_bow_too_light_or_too_heavy_loses_the_note() {
    let hz = Cello::open(2);
    for weight in [0.03f32, 0.06] {
        let mut cello = Cello::new(R, 1);
        let (_, slid, _) = stroke(&mut cello, 2, hz, bow(2.0, weight, 0.2, 0.11), 1.0);
        assert!(
            !one_slip(last(&slid, 0.3), R / hz),
            "{weight} N: one slip a period"
        );
    }
    for weight in [9.0f32, 14.0] {
        let mut cello = Cello::new(R, 1);
        let (pull, ..) = stroke(&mut cello, 2, hz, bow(2.0, weight, 0.2, 0.11), 1.0);
        let off = cents(pitch(last(&pull, 0.3), hz), hz);
        assert!(off.abs() > 100.0, "{weight} N: {off} cents off");
    }
}

/// The strings share a bridge: a note that has a partial of an open string
/// leaves that string ringing when the bow and the finger have gone. G3 on
/// the D string (the open G's octave) leaves 6 dB more, from 0.2 s to 0.6 s
/// after, than F sharp a semitone under it, which no open string shares;
/// and so D4 on the A string against the C sharp under it.
#[test]
fn an_open_string_rings_with_a_note_that_shares_its_partial() {
    let rung = |string: usize, hz: f32| {
        let mut cello = Cello::new(R, 1);
        let up = 12.0 * (hz / Cello::open(string)).log2();
        let weight = wanted(string, up, 0.25, 0.105);
        let (.., heard) = stroke(
            &mut cello,
            string,
            hz,
            bow(string as f32, weight, 0.25, 0.105),
            1.0,
        );
        let level = rms(last(&heard, 0.3));
        // (The bow lifts; the finger rests on its string a moment, which
        // stills it, and lifts.)
        let mut hand = stopped(&cello, string, hz);
        hand.stops[string][0].firm = 0.3;
        left(&mut cello, &hand, 0.05);
        let rest = left(&mut cello, &Hand::OFF, 0.6);
        rms(&rest[(0.15 * R) as usize..]) / level
    };
    let (shared, alone) = (rung(2, 196.0), rung(2, 185.0));
    assert!(shared > 2.0 * alone, "G3 leaves {shared}, F#3 {alone}");
    let (shared, alone) = (rung(3, 293.66), rung(3, 277.18));
    assert!(shared > 2.0 * alone, "D4 leaves {shared}, C#4 {alone}");
}

/// Nothing in it makes energy: with the bow off the strings, what is heard
/// only dies away (each fifth of a second no louder than the one before),
/// and the instrument comes to rest.
#[test]
fn left_alone_it_only_dies_away() {
    let mut cello = Cello::new(R, 1);
    let hz = Cello::open(1);
    stroke(
        &mut cello,
        1,
        hz,
        bow(1.0, wanted(1, 0.0, 0.25, 0.105), 0.25, 0.105),
        0.8,
    );
    let rest = left(&mut cello, &Hand::OFF, 3.0);
    let levels: Vec<f32> = rest.chunks((0.2 * R) as usize).map(rms).collect();
    for pair in levels[1..].windows(2) {
        assert!(pair[1] <= 1.02 * pair[0], "it grew: {levels:?}");
    }
    assert!(levels[levels.len() - 1] < 0.5 * levels[1], "{levels:?}");
    assert!(cello.sounds());
    cello.still();
    assert!(!cello.sounds());
    assert!(left(&mut cello, &Hand::OFF, 0.01).iter().all(|v| *v == 0.0));
}

/// The bow's weight falls on the strings it reaches: all of it on the
/// string it is level on, shared alike by the two it leans between when it
/// is pressed down to both, none on a string it is not on; and leaning
/// between two strings it sounds both.
#[test]
fn the_bow_presses_the_strings_it_leans_on() {
    for string in 0..STRINGS {
        let w = Cello::weight(Bow::on(string as f32), 1.0);
        assert!((w[string] - 1.0).abs() < 1e-4, "string {string}: {w:?}");
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-4, "{w:?}");
    }
    let w = Cello::weight(Bow::on(1.5), 3.0);
    assert!((w[1] - 1.5).abs() < 1e-3 && (w[2] - 1.5).abs() < 1e-3, "{w:?}");
    assert_eq!((w[0], w[3]), (0.0, 0.0));
    // (Pressed lightly between two strings, the hair reaches neither
    // deeply: still both, and still all its weight.)
    let w = Cello::weight(Bow::on(1.5), 0.2);
    assert!((w.iter().sum::<f32>() - 0.2).abs() < 1e-4, "{w:?}");
    assert_eq!(Cello::weight(0.0, 0.0), [0.0; STRINGS]);

    let mut cello = Cello::new(R, 1);
    let both = bow(1.5, 4.0, 0.25, 0.105);
    let mut pulls = [0.0f32; 2];
    for i in 0..(0.8 * R) as usize {
        cello.run(&both, &Hand::OFF);
        if i > (0.5 * R) as usize {
            pulls[0] += cello.felt(1).2.abs();
            pulls[1] += cello.felt(2).2.abs();
        }
    }
    assert!(pulls[0] > 0.0 && pulls[1] > 0.3 * pulls[0], "{pulls:?}");
    assert_eq!(cello.felt(0).0, 0.0, "the bow is not on the lowest string");
}

/// The same seed is the same cello, sample for sample; another seed is
/// another body. Nothing allocates while it plays, and hands that ask for
/// what is no number, or no arm's, break nothing.
#[test]
fn a_cello_is_its_seed_allocates_nothing_and_takes_any_hands() {
    let play = |seed: u32| {
        let mut cello = Cello::new(R, seed);
        stroke(&mut cello, 2, 196.0, bow(2.0, 1.2, 0.25, 0.105), 0.2).2
    };
    assert_eq!(play(3), play(3));
    assert_ne!(play(3), play(4));

    let mut cello = Cello::new(R, 1);
    let hand = stopped(&cello, 2, 196.0);
    let mut runs = Vec::new();
    let mut sum = 0.0f32;
    for _ in 0..2 {
        let before = assert_no_alloc::violation_count();
        assert_no_alloc::assert_no_alloc(|| {
            for _ in 0..4000 {
                sum += cello.run(&bow(2.0, 1.2, 0.25, 0.105), &hand)[0];
            }
        });
        runs.push(assert_no_alloc::violation_count() - before);
    }
    assert!(runs.contains(&0), "it allocated while it ran: {runs:?}");
    assert!(sum.is_finite());

    let wild = [f32::NAN, f32::INFINITY, -f32::INFINITY, 1e30, -1e30, 0.0];
    let mut cello = Cello::new(R, 1);
    for (i, a) in wild.iter().enumerate() {
        for b in wild {
            let bow = Bow {
                speed: *a,
                force: b,
                place: wild[(i + 1) % wild.len()],
                angle: wild[(i + 2) % wild.len()],
                along: b,
                flat: *a,
            };
            let mut hand = Hand::OFF;
            hand.stops[1][0] = Stop { at: *a, firm: b };
            hand.stops[2][1] = Stop { at: b, firm: 1.0 };
            for _ in 0..200 {
                let heard = cello.run(&bow, &hand);
                assert!(heard.iter().all(|v| v.is_finite()), "{bow:?}");
            }
        }
    }
}

/// A cellist puts each note where a hand would: an open string's pitch on
/// its open string, a run of notes within a hand's reach without moving
/// the hand, a string that is asked for on that string; and plays a scale
/// through with every note at its pitch (within 30 cents, having played it
/// through once to hear where the notes are) and half its notes or more
/// cleanly bowed.
#[test]
fn a_cellist_puts_the_notes_where_a_hand_would_and_plays_them_in_tune() {
    let line = |pitches: &[f32]| -> Vec<Ask> {
        (pitches.iter().enumerate())
            .map(|(i, p)| Ask::new(0.3 * i as f64 + 0.1, 0.3, *p))
            .collect()
    };
    // The four open strings, then D major up the A string from B.
    let asks = line(&[36.0, 43.0, 50.0, 57.0, 59.0, 61.0, 62.0]);
    let lies = player::fingering(&asks);
    for (s, l) in lies.iter().take(4).enumerate() {
        assert_eq!((l.string, l.finger), (s as u8, 0), "{lies:?}");
    }
    let run = &lies[4..];
    assert!(run.iter().all(|l| l.string == 3 && l.finger > 0), "{lies:?}");
    assert!(run.iter().all(|l| l.hand == run[0].hand), "{lies:?}");
    let asked = Ask {
        string: Some(2),
        ..Ask::new(0.0, 0.3, 59.0)
    };
    assert_eq!(player::fingering(&[asked])[0].string, 2);

    let scale = line(&[50.0, 52.0, 54.0, 55.0, 57.0, 59.0, 61.0, 62.0]);
    let (mut cellist, _) = Cellist::rehearsed(R, 1, &scale, 1);
    let lies = cellist.lies().to_vec();
    let frames = (cellist.ends() * f64::from(R)) as usize;
    let mut felt = vec![Vec::new(); STRINGS];
    for _ in 0..frames {
        let heard = cellist.run();
        assert!(heard.iter().all(|v| v.is_finite()));
        for (s, f) in felt.iter_mut().enumerate() {
            let (_, slip, pull) = cellist.cello().felt(s);
            f.push((pull, slip != 0.0));
        }
    }
    let mut clean = 0;
    for (a, l) in scale.iter().zip(&lies) {
        let (from, to) = ((a.at + 0.5 * a.len) as f32, (a.at + a.len - 0.01) as f32);
        let part = &felt[usize::from(l.string)][(from * R) as usize..(to * R) as usize];
        let pull: Vec<f32> = part.iter().map(|f| f.0).collect();
        let slid: Vec<bool> = part.iter().map(|f| f.1).collect();
        let want = crate::hz(a.pitch);
        let got = pitch(&pull, want);
        assert!(cents(got, want).abs() < 30.0, "{}: {got} Hz", a.pitch);
        clean += usize::from(one_slip(&slid, R / got));
    }
    assert!(clean >= 4, "{clean} of 8 notes cleanly bowed");
}
