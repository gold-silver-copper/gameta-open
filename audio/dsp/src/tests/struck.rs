//! Bars, bells and gongs ([`crate::struck`]), measured on what they
//! sound.

use super::*;
use crate::struck::{Idiophone, Modes, Stick, Stroke, Struck, Tremolo, beam};

const ALL: [(&str, Idiophone); 16] = [
    ("marimba", Idiophone::MARIMBA),
    ("vibes", Idiophone::VIBES),
    ("glockenspiel", Idiophone::GLOCKENSPIEL),
    ("balafon", Idiophone::BALAFON),
    ("saron", Idiophone::SARON),
    ("bonang", Idiophone::BONANG),
    ("kenong", Idiophone::KENONG),
    ("kempul", Idiophone::KEMPUL),
    ("gong", Idiophone::GONG),
    ("tam-tam", Idiophone::TAM_TAM),
    ("bell", Idiophone::BELL),
    ("temple bell", Idiophone::TEMPLE_BELL),
    ("bowl", Idiophone::BOWL),
    ("tine", Idiophone::TINE),
    ("tooth", Idiophone::TOOTH),
    ("timpani", Idiophone::TIMPANI),
];

/// `seconds` of one stroke of `body` at MIDI `note`.
fn stroke(body: Idiophone, how: Stroke, note: f32, vel: f32, seconds: f32) -> Vec<f32> {
    let mut s = Struck::new(RATE, body, 7);
    s.play(how, crate::hz(note), vel, (RATE * seconds) as u64, None);
    take((RATE * seconds) as usize, || s.run())
}

use super::db_floor as db;

/// How bright `x` is: how fast it changes against how big it is (the
/// higher its power lies, the more).
fn bright(x: &[f32]) -> f32 {
    let steps: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
    rms(&steps) / rms(x).max(1e-12)
}

/// The partial of `x` nearest `f` Hz (within 3%), and how loud it is
/// (dB).
fn partial(x: &[f32], f: f32) -> (f32, f32) {
    let at = loudest(x, RATE, f * 0.97, f * 1.03);
    (at, db(tone(x, RATE, at)))
}

/// The pitch (Hz) of the partial of `x` near `f` (within a semitone),
/// at `rate`: where it is loudest over three tenths of a second from
/// `from` seconds on, then closer by how far it turns against that
/// between two stretches of a fifth of a second, a tenth apart (their
/// ends faded). (The turning alone cannot tell a pitch from one 10 Hz
/// off it: the loudest place is found first.)
fn pitch(x: &[f32], rate: f32, f: f32, from: f32) -> f32 {
    use std::f64::consts::TAU;
    let wide = (0.2 * rate) as usize;
    let first = (from * rate) as usize;
    let near = loudest(
        &x[first..first + wide + wide / 2],
        rate,
        f * 0.944,
        f * 1.06,
    );
    let phase = |start: f32| {
        let start = (start * rate) as usize;
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (k, v) in x[start..start + wide].iter().enumerate() {
            let fade = 0.5 - 0.5 * (TAU * k as f64 / (wide - 1) as f64).cos();
            let turn = TAU * f64::from(near) * (start + k) as f64 / f64::from(rate);
            re += fade * f64::from(*v) * turn.cos();
            im -= fade * f64::from(*v) * turn.sin();
        }
        im.atan2(re)
    };
    let mut turned = phase(from + 0.1) - phase(from);
    turned -= TAU * (turned / TAU).round();
    near + (turned / (TAU * 0.1)) as f32
}

fn part(x: &[f32], from: f32, to: f32) -> &[f32] {
    &x[(from * RATE) as usize..(to * RATE) as usize]
}

/// A bar rings in a free beam's modes, and an arch cut under it moves
/// them: a glockenspiel's plain bar has partials at 2.756 and 5.404
/// times its note, a marimba's and a vibraphone's at 4 and 10. A bell
/// has its hum an octave under the note, its tierce a minor third over
/// it (a ratio between 1.18 and 1.21: neither a major third nor a
/// second), its quint and its nominal; a bowl 2.82 and 5.26; and each
/// of the others its own (a temple bell's second partial at 2.32, a
/// kempul's at 2, a tam-tam's at 1.52). Each is
/// there (within 45 dB of the note, and 10 dB over what lies beside
/// it) and in its place within half a percent (a gong's and a
/// tam-tam's note itself, two that beat, within a hundredth).
#[test]
fn each_rings_in_its_own_modes() {
    let rows: [(Idiophone, f32, &[f32]); 13] = [
        (Idiophone::GLOCKENSPIEL, 84.0, &[1.0, 2.756, 5.404]),
        (Idiophone::MARIMBA, 48.0, &[1.0, 4.0, 10.0]),
        (Idiophone::VIBES, 60.0, &[1.0, 4.0, 10.0]),
        (Idiophone::BALAFON, 53.0, &[1.0, 3.9]),
        // (A pair, read high up, where its two are a small share apart.)
        (Idiophone::SARON, 96.0, &[1.0, 2.71]),
        (Idiophone::BONANG, 72.0, &[1.0, 2.42]),
        (Idiophone::KENONG, 67.0, &[1.0, 2.75]),
        (Idiophone::KEMPUL, 55.0, &[1.0, 2.0]),
        (Idiophone::GONG, 40.0, &[1.0, 1.98]),
        (Idiophone::TAM_TAM, 30.0, &[1.0, 1.52]),
        (
            Idiophone::BELL,
            60.0,
            &[0.5, 1.0, 1.19, 1.5, 2.0, 3.0, 4.16, 5.42],
        ),
        (Idiophone::TEMPLE_BELL, 52.0, &[1.0, 2.32]),
        (Idiophone::BOWL, 60.0, &[1.0, 2.82, 5.26]),
    ];
    for (body, note, ratios) in rows {
        let f = crate::hz(note);
        // (A plate struck softly: struck hard it starts sharp, which is
        // another test's.)
        let plate = body == Idiophone::GONG || body == Idiophone::TAM_TAM;
        let vel = if plate { 0.3 } else { 0.9 };
        let x = stroke(body, Stroke::Hard, note, vel, 1.2);
        // (A low plate is read for a second: its partials are a few Hz
        // apart.)
        let x = part(&x, 0.0, if plate { 1.0 } else { 0.25 });
        let (_, first) = partial(x, f);
        for ratio in ratios {
            let (at, loud) = partial(x, f * ratio);
            let off = (at / (f * ratio) - 1.0).abs();
            // (A plate's low note is two that beat, read on a quarter of
            // a second: within a hundredth.)
            let near = if plate && *ratio == 1.0 { 0.012 } else { 0.005 };
            assert!(
                off < near,
                "{note}: the partial at {ratio} is at {}",
                at / f
            );
            // (It is a partial: it stands over what lies beside it.)
            let beside = [0.93, 1.07].map(|by| db(tone(x, RATE, f * ratio * by)));
            let stands = loud > beside[0].max(beside[1]) + 10.0;
            assert!(
                stands && loud > first - 45.0,
                "{note}: {ratio} is {loud} dB, the note {first}"
            );
        }
    }
    // The tierce is a minor third over the prime.
    let x = stroke(Idiophone::BELL, Stroke::Note, 60.0, 0.9, 1.0);
    let f = crate::hz(60.0);
    let tierce = loudest(&x, RATE, f * 1.1, f * 1.3) / loudest(&x, RATE, f * 0.95, f * 1.05);
    assert!(
        (1.18..1.21).contains(&tierce),
        "a bell's tierce is at {tierce}"
    );
    // (And nothing of a bar's is where a harmonic series would have it.)
    let x = stroke(Idiophone::GLOCKENSPIEL, Stroke::Hard, 84.0, 0.9, 0.3);
    let f = crate::hz(84.0);
    assert!(db(tone(&x, RATE, 2.0 * f)) < partial(&x, 2.756 * f).1 - 20.0);
}

/// Where a bar is struck picks its modes: at the very middle the
/// second mode does not move, and is not rung (30 dB under what it is
/// struck a little off the middle); the first is.
#[test]
fn a_bar_struck_in_the_middle_has_no_second_mode() {
    let f = crate::hz(84.0);
    let second = |at: f32| {
        let x = stroke(
            Idiophone::GLOCKENSPIEL.struck_at(at),
            Stroke::Note,
            84.0,
            0.8,
            0.3,
        );
        (db(tone(&x, RATE, f)), db(tone(&x, RATE, 2.756 * f)))
    };
    let (middle, off) = (second(0.5), second(0.4));
    assert!(
        middle.1 < off.1 - 30.0,
        "second mode: {} at the middle, {} off it",
        middle.1,
        off.1
    );
    assert!(
        (middle.0 - off.0).abs() < 6.0,
        "the first mode: {} and {}",
        middle.0,
        off.0
    );
}

/// Harder is louder and brighter, strictly, at each of five steps (a
/// mallet that comes faster is on the bar a shorter time); and at one
/// loudness a soft mallet's sound is duller than the usual one's, a
/// hard one's brighter.
#[test]
fn harder_is_brighter_and_a_soft_mallet_is_duller() {
    for (name, body) in ALL {
        let (low, top) = body.range();
        for note in [low + 2.0, ((low + top) / 2.0).round()] {
            let read = |how: Stroke, vel: f32| {
                let x = stroke(body, how, note, vel, 0.25);
                (rms(&x), bright(part(&x, 0.0, 0.12)))
            };
            let steps = [0.2, 0.4, 0.6, 0.8, 1.0].map(|v| read(Stroke::Note, v));
            for pair in steps.windows(2) {
                assert!(
                    pair[1].0 > pair[0].0,
                    "{name} at {note}: not louder: {steps:?}"
                );
                assert!(
                    pair[1].1 > pair[0].1,
                    "{name} at {note}: not brighter: {steps:?}"
                );
            }
            let (soft, plain, hard) = (
                read(Stroke::Soft, 0.7).1,
                read(Stroke::Note, 0.7).1,
                read(Stroke::Hard, 0.7).1,
            );
            assert!(
                soft < plain && plain < hard,
                "{name} at {note}: {soft} {plain} {hard}"
            );
        }
    }
}

/// A bar struck again is the same bar: what rang rings on and the new
/// stroke is added to it. Two strokes on one bar sound as the first
/// alone and the second alone, summed (within a fifth: the bar moves
/// under the second mallet, which so gives it a little more or less);
/// nothing of the first is cut, and
/// forty strokes on one bar leave no more ringing than one bar can
/// (a voice for every stroke would).
#[test]
fn a_bar_struck_again_rings_on_and_the_stroke_is_added() {
    for body in [
        Idiophone::VIBES,
        Idiophone::BELL,
        Idiophone::MARIMBA,
        Idiophone::BOWL,
    ] {
        let note = ((body.range().0 + body.range().1) / 2.0).round();
        let f = crate::hz(note);
        let gap = (0.2 * RATE) as usize;
        let play = |first: bool, second: bool| {
            let mut s = Struck::new(RATE, body, 7);
            let mut x = Vec::new();
            if first {
                s.play(Stroke::Ring, f, 0.7, 400_000, None);
            }
            x.extend(take(gap, || s.run()));
            if second {
                s.play(Stroke::Ring, f, 0.6, 400_000, None);
            }
            x.extend(take(gap * 2, || s.run()));
            x
        };
        let (both, first, second) = (play(true, true), play(true, false), play(false, true));
        let rest: Vec<f32> = (0..both.len())
            .map(|k| both[k] - first[k] - second[k])
            .collect();
        let off = rms(&rest[gap..]) / rms(&second[gap..]);
        assert!(
            off < 0.2,
            "{note}: two strokes are not the two summed: {off}"
        );
    }
    // (As many bars ring as were struck, whatever the strokes.)
    let mut s = Struck::new(RATE, Idiophone::VIBES, 7);
    for _ in 0..40 {
        s.play(Stroke::Ring, 440.0, 0.5, 400_000, None);
        let _ = take(2000, || s.run());
    }
    let modes = s.ringing().len();
    s.play(Stroke::Ring, 660.0, 0.5, 400_000, None);
    let _ = take(2000, || s.run());
    assert_eq!(
        s.ringing().len(),
        2 * modes,
        "forty strokes on a bar are one bar"
    );
}

/// Who plays which note. A note that is damped at its end stops there
/// (40 dB down a third of a second on) and one that is not rings on: a
/// damped stroke on a marimba, a vibraphone's note under its pedal
/// against one with the pedal down, a saron's pinch. A dead stroke is a
/// thud (30 dB under a note a quarter second in). The end of a note
/// whose bar a later note has taken does nothing, by its length or by
/// its name; the later note's own end stops the bar. A roll is strokes
/// for as long as its note is held and none after.
#[test]
fn a_note_is_damped_at_its_end_only_if_it_has_its_bar_still() {
    let n = (0.3 * RATE) as u64;
    let after = |body: Idiophone, how: Stroke| {
        let x = stroke_held(body, how, 0.3, 1.0);
        db(rms(part(&x, 0.6, 0.8)))
    };
    let rows = [
        (Idiophone::MARIMBA.bare(), Stroke::Damped, Stroke::Note),
        (Idiophone::VIBES, Stroke::Note, Stroke::Ring),
        (Idiophone::SARON, Stroke::Note, Stroke::Ring),
        (Idiophone::BELL, Stroke::Damped, Stroke::Note),
    ];
    for (body, stops, rings) in rows {
        let (stopped, rang) = (after(body, stops), after(body, rings));
        assert!(
            stopped < rang - 40.0,
            "{stops:?}: damped {stopped} dB, left {rang} dB"
        );
    }
    let x = stroke_held(Idiophone::VIBES, Stroke::Dead, 1.0, 1.0);
    let y = stroke_held(Idiophone::VIBES, Stroke::Ring, 1.0, 1.0);
    let (dead, rang) = (db(rms(part(&x, 0.25, 0.35))), db(rms(part(&y, 0.25, 0.35))));
    assert!(
        dead < rang - 30.0,
        "a dead stroke {dead} dB, a note {rang} dB"
    );
    // A later note has the bar: the earlier one's end is nothing.
    let f = 440.0;
    let level = |s: &mut Struck| db(rms(&take((0.1 * RATE) as usize, || s.run())));
    let mut s = Struck::new(RATE, Idiophone::VIBES, 7);
    s.play(Stroke::Note, f, 0.7, n, Tag::new(1));
    let _ = take((0.1 * RATE) as usize, || s.run());
    s.play(Stroke::Note, f, 0.7, 4 * n, Tag::new(2));
    let _ = take((0.3 * RATE) as usize, || s.run());
    let rings = level(&mut s);
    assert!(
        !s.release_note(named(1)),
        "the first note has no bar to let go of"
    );
    let still = level(&mut s);
    assert!(
        still > rings - 3.0,
        "the first note's end stopped the second: {rings} to {still}"
    );
    assert!(s.release_note(named(2)));
    let _ = take((0.3 * RATE) as usize, || s.run());
    let stopped = level(&mut s);
    assert!(
        stopped < still - 40.0,
        "the second note's end left it ringing: {stopped}"
    );
    // A roll: strokes while it is held (a marimba's C4: nine to twelve
    // a second), none after.
    let mut s = Struck::new(RATE, Idiophone::MARIMBA, 7);
    s.play(Stroke::Roll, crate::hz(60.0), 0.7, RATE as u64, Tag::new(2));
    let x = take((1.6 * RATE) as usize, || s.run());
    // (Read on its second partial, which is gone between two strokes.)
    let second: Vec<f32> = x
        .windows((0.02 * RATE) as usize)
        .step_by((0.005 * RATE) as usize)
        .map(|w| {
            // (Its ends faded: the note itself is not read into it.)
            let n = w.len() as f32 - 1.0;
            let fade = |k: usize| 0.5 - 0.5 * (std::f32::consts::TAU * k as f32 / n).cos();
            let w: Vec<f32> = w.iter().enumerate().map(|(k, v)| v * fade(k)).collect();
            db(tone(&w, RATE, 4.0 * crate::hz(60.0))).max(-90.0)
        })
        .collect();
    let mut strokes: Vec<f32> = Vec::new();
    for k in 4..second.len() {
        let at = (k - 4) as f32 * 0.005;
        if second[k] > second[k - 4] + 6.0 && strokes.last().is_none_or(|l| at - l > 0.04) {
            strokes.push(at);
        }
    }
    let held = strokes.iter().filter(|t| **t < 1.0).count();
    assert!((8..=13).contains(&held), "a roll's strokes: {strokes:?}");
    assert!(
        strokes.iter().all(|t| *t < 1.02),
        "strokes after its end: {strokes:?}"
    );
}

/// One stroke of `how` on `body`'s middle bar held `held` seconds,
/// `seconds` of it.
fn stroke_held(body: Idiophone, how: Stroke, held: f32, seconds: f32) -> Vec<f32> {
    let note = ((body.range().0 + body.range().1) / 2.0).round();
    let mut s = Struck::new(RATE, body, 7);
    s.play(how, crate::hz(note), 0.7, (held * RATE) as u64, None);
    take((seconds * RATE) as usize, || s.run())
}

/// `l` less its own straight fall (the line through its two halves'
/// means): what is left goes up and down about nothing.
fn level_of(l: &[f32]) -> Vec<f32> {
    let half = l.len() / 2;
    let (a, b) = (mean(&l[..half]), mean(&l[half..]));
    let slope = (b - a) / half as f32;
    let start = a - slope * half as f32 / 2.0;
    l.iter()
        .enumerate()
        .map(|(k, v)| v - start - slope * k as f32)
        .collect()
}

/// How loud `x` is every hundredth of a second.
fn levels(x: &[f32]) -> Vec<f32> {
    x.chunks((0.01 * RATE) as usize).map(rms).collect()
}

/// What is under the bars. A marimba's tube makes its note louder and
/// shorter than the bar alone (3 dB and more over it at the start, and
/// further down a second later). A vibraphone's motor opens and shuts
/// the tubes twice a turn: the note's level goes up and down five
/// times a second (that line of its level stands 12 dB over the lines
/// beside it), and with the motor off it does not. A pair of sarons
/// tuned 5 Hz apart pulse five times a second.
#[test]
fn a_tube_takes_the_bars_sound_and_a_motor_opens_and_shuts_it() {
    let with = stroke(Idiophone::MARIMBA, Stroke::Note, 60.0, 0.7, 1.2);
    let bare = stroke(Idiophone::MARIMBA.bare(), Stroke::Note, 60.0, 0.7, 1.2);
    let early = |x: &[f32]| db(rms(part(x, 0.0, 0.1)));
    let falls = |x: &[f32]| early(x) - db(rms(part(x, 1.0, 1.1)));
    assert!(
        early(&with) > early(&bare) + 3.0,
        "{} and {}",
        early(&with),
        early(&bare)
    );
    assert!(
        falls(&with) > falls(&bare) + 6.0,
        "{} and {}",
        falls(&with),
        falls(&bare)
    );
    // The motor, and a pair tuned apart: the level's own line at 5 Hz.
    let pulse = |body: Idiophone, how: Stroke, note: f32| {
        let x = stroke(body, how, note, 0.7, 2.2);
        let l: Vec<f32> = levels(part(&x, 0.2, 2.2)).iter().map(|v| db(*v)).collect();
        let l = level_of(&l);
        let line = |hz: f32| tone(&l, 100.0, hz);
        (line(5.0), line(3.4).max(line(7.1)))
    };
    let (motor, beside) = pulse(Idiophone::VIBES, Stroke::Ring, 60.0);
    assert!(
        motor > 4.0 * beside && motor > 1.0,
        "the motor: {motor} dB at 5 Hz, {beside} beside"
    );
    let (still, _) = pulse(Idiophone::VIBES, Stroke::Still, 60.0);
    assert!(
        still < motor / 5.0,
        "with the motor off: {still} dB at 5 Hz"
    );
    let (pair, beside) = pulse(Idiophone::SARON, Stroke::Ring, 72.0);
    assert!(
        pair > 4.0 * beside && pair > 1.0,
        "a pair: {pair} dB at 5 Hz, {beside} beside"
    );
}

/// A plate. A tam-tam struck hard swells: its highs (over 1 kHz) are
/// 12 dB and more louder half a second on than in the stroke (its
/// first twentieth of a second), and a
/// soft stroke's are not (they only fall). The great gong struck hard
/// starts sharp and falls to its pitch; struck
/// softly it does not: the hard stroke is 4 cents and more over the
/// soft one at first and where it is (within 1.5) two and a half seconds on. A bowl's two lowest modes beat as far
/// apart as they are: its level pulses at eight thousandths of its note.
#[test]
fn a_tam_tam_swells_a_gong_falls_to_its_pitch_and_a_bowl_beats() {
    let highs_of = |vel: f32| {
        let x = stroke(Idiophone::TAM_TAM, Stroke::Note, 36.0, vel, 1.0);
        let over = |x: &[f32]| {
            let lines = (0..60).map(|k| 1000.0 + 97.3 * k as f32);
            db(lines.map(|f| tone(x, RATE, f).powi(2)).sum::<f32>().sqrt())
        };
        (over(part(&x, 0.0, 0.05)), over(part(&x, 0.45, 0.55)))
    };
    let (stroke_hard, later_hard) = highs_of(1.0);
    assert!(
        later_hard > stroke_hard + 12.0,
        "hard: {stroke_hard} then {later_hard} dB"
    );
    let (stroke_soft, later_soft) = highs_of(0.3);
    assert!(
        later_soft < stroke_soft,
        "soft: {stroke_soft} then {later_soft} dB"
    );
    assert!(
        later_hard > later_soft + 20.0,
        "{later_hard} and {later_soft}"
    );
    // (Read on its second partial, which is one and not a pair.)
    let f = 1.98 * crate::hz(36.0);
    let at = |vel: f32, from: f32| {
        let x = stroke(Idiophone::GONG, Stroke::Note, 36.0, vel, 3.0);
        pitch(&x, RATE, f, from)
    };
    let cents = |a: f32, b: f32| 1200.0 * (a / b).log2();
    let (sharp, later) = (
        cents(at(1.0, 0.05), at(0.2, 0.05)),
        cents(at(1.0, 2.5), at(0.2, 2.5)),
    );
    assert!(
        sharp > 4.0 && later.abs() < 1.5,
        "a gong struck hard is {sharp} cents over one struck softly, then {later}"
    );
    let note = 60.0;
    let f = crate::hz(note);
    let x = stroke(Idiophone::BOWL, Stroke::Soft, note, 0.6, 3.2);
    let l: Vec<f32> = levels(part(&x, 0.2, 3.2)).iter().map(|v| db(*v)).collect();
    let l = level_of(&l);
    let beat = loudest(&l, 100.0, 0.4, 6.0);
    assert_near(beat, 0.008 * f, 1.2);
}

/// One note of `body` at `rate`: it is finite and bounded, has no
/// steady part, and (where the note is under the rate's top, and the
/// thing has a pitch) is in tune: within 3 cents; within 6 at 8 kHz
/// and where the note is two that beat.
fn in_tune(name: &str, body: Idiophone, rate: f32, note: f32) {
    let f = crate::hz(note);
    let mut s = Struck::new(rate, body, 3);
    // (A vibraphone with its motor off: with it on, what is heard turns
    // between the bar and the tube as the discs do.)
    s.play(Stroke::Still, f, 0.3, rate as u64, None);
    let x = take(rate as usize, || s.run());
    assert_finite(&x);
    assert!(
        peak(&x) < 2.0,
        "{name} at {note}, {rate}: peak {}",
        peak(&x)
    );
    // (What is steady in it: its mean with its ends faded, so that a
    // low note cut mid-swing is not read as one.)
    let n = x.len() as f32 - 1.0;
    let fade = |k: usize| 0.5 - 0.5 * (std::f32::consts::TAU * k as f32 / n).cos();
    let faded: Vec<f32> = x.iter().enumerate().map(|(k, v)| v * fade(k)).collect();
    let steady = 2.0 * mean(&faded);
    assert!(steady.abs() < 1e-4, "{name}: a steady part {steady}");
    // (A tam-tam has no one pitch to be in tune at: its note is its
    // size.)
    if f < 0.4 * rate && name != "tam-tam" {
        assert!(rms(&x) > 1e-5, "{name} at {note}, {rate}: silent");
        // (Read once a tube under the bar has filled: while it fills,
        // what is heard turns from the bar's swing to the tube's, a
        // quarter turn behind.)
        let from = 0.03 + 60.0 / (std::f32::consts::PI * f);
        // (Two that beat lie about the note: where the middle of their
        // power is.)
        let two = !matches!(name, "marimba" | "vibes" | "glockenspiel" | "balafon");
        let at = match two {
            true => super::middle(&x, rate, f, 0.02),
            false => pitch(&x, rate, f, from),
        };
        let cents = 1200.0 * (at / f).log2();
        let wide = if two || rate < 40_000.0 { 6.0 } else { 3.0 };
        assert!(
            cents.abs() < wide,
            "{name} at {note}, {rate}: {cents} cents"
        );
    }
}

/// Each is in tune at its lowest and its highest bar (at 48 kHz), has
/// no steady part there and does not blow up.
#[test]
fn every_one_is_in_tune_at_its_end_bars() {
    for (name, body) in ALL {
        let (low, top) = body.range();
        in_tune(name, body, 48_000.0, low);
        in_tune(name, body, 48_000.0, top);
    }
}

/// The review's faults, each as it was found.
///
/// The vibraphone's motor opens and shuts the tie between bar and
/// tube and nothing else: what the tube gives the air goes with how
/// open its mouth is, so the note's power goes up and down as the
/// mouth's opening squared, whose line at twice the motor's rate is a
/// quarter of its line at the rate. (With the tube's sound turned down
/// by the disc as well, a volume wobble on top, it is a half.)
#[test]
fn the_motor_is_the_tubes_tie_and_no_wobble_of_its_loudness() {
    let x = stroke(Idiophone::VIBES, Stroke::Ring, 60.0, 0.7, 2.2);
    let l: Vec<f32> = levels(part(&x, 0.2, 2.2)).iter().map(|v| db(*v)).collect();
    let power: Vec<f32> = level_of(&l).iter().map(|d| 10f32.powf(d / 10.0)).collect();
    let m = mean(&power);
    let power: Vec<f32> = power.iter().map(|p| p - m).collect();
    let (once, twice) = (tone(&power, 100.0, 5.0), tone(&power, 100.0, 10.0));
    assert!(twice < 0.35 * once, "at 5 Hz {once}, at 10 Hz {twice}");
}

/// A pair tuned apart is two instruments: the second one's bar is a
/// bar of another note, with its own modes in their own ratios. So a
/// saron's second mode (2.71 times the note) beats 2.71 times as often
/// as its first: 13.6 times a second for a pair 5 Hz apart, not 5.
#[test]
fn a_pairs_second_instrument_has_its_own_ratios() {
    let f = crate::hz(72.0);
    let x = stroke(Idiophone::SARON, Stroke::Ring, 72.0, 0.7, 1.4);
    let x = part(&x, 0.1, 1.3);
    let second: Vec<f32> = x
        .windows((0.02 * RATE) as usize)
        .step_by((0.005 * RATE) as usize)
        .map(|w| {
            let n = w.len() as f32 - 1.0;
            let fade = |k: usize| 0.5 - 0.5 * (std::f32::consts::TAU * k as f32 / n).cos();
            let w: Vec<f32> = w.iter().enumerate().map(|(k, v)| v * fade(k)).collect();
            db(tone(&w, RATE, 2.71 * f))
        })
        .collect();
    let beat = loudest(&level_of(&second), 200.0, 3.0, 40.0);
    assert_near(beat, 2.71 * 5.0, 1.15);
}

/// No part of a stroke is lost. One stroke on a pair (a saron) rings
/// every mode of both instruments, the second's too, whose mallet
/// lands a moment after the first look at what rings; and a bonang
/// struck hard and then softly a thousandth of a second later has
/// the hard stroke on its second kettle too (half and more of what the
/// hard stroke alone leaves there: the soft one took its mallet back).
#[test]
fn every_mallet_of_a_stroke_lands_and_rings_its_modes() {
    for seed in 0..6 {
        let mut s = Struck::new(RATE, Idiophone::SARON, seed);
        s.play(Stroke::Ring, 440.0, 0.7, 400_000, None);
        let _ = take(700, || s.run());
        let silent = s
            .ringing()
            .iter()
            .filter(|m| m.0 > 1.0 && m.1 == 0.0)
            .count();
        assert_eq!(silent, 0, "seed {seed}: modes one stroke left silent");
    }
    // (A hard stroke, then a soft one a thousandth of a second later:
    // the hard one's mallet on the upper kettle is still on its way.)
    let f = crate::hz(84.0);
    let upper = |second: bool| {
        let mut s = Struck::new(RATE, Idiophone::BONANG, 0);
        s.play(Stroke::Note, f, 1.0, 400_000, None);
        let _ = take(48, || s.run());
        if second {
            s.play(Stroke::Note, f, 0.1, 400_000, None);
        }
        let _ = take(1200, || s.run());
        let modes = s.ringing();
        let near = |m: &&(f64, f64)| (m.0 - f64::from(f + 2.0)).abs() < 1.0;
        modes.iter().filter(near).map(|m| m.1).sum::<f64>()
    };
    let (both, hard) = (upper(true), upper(false));
    assert!(
        both > 0.5 * hard,
        "after both {both}, after the hard one alone {hard}"
    );
}

/// Nothing counts up for as long as a note rings: what a plate counts
/// towards its next feed is counted on plates only, and starts again
/// each time. (A vibraphone's roll counted every sample, and a day of
/// it was more than the count holds.)
#[test]
fn nothing_counts_up_while_a_bar_rings() {
    for (name, body) in ALL {
        let mut s = Struck::new(RATE, body, 3);
        let note = (body.range().0 + body.range().1) / 2.0;
        s.play(Stroke::Roll, crate::hz(note.round()), 0.7, 400_000, None);
        let _ = take(10_000, || s.run());
        assert!(s.fed() <= 16, "{name} has counted to {}", s.fed());
    }
}

/// One rule says which notes an instrument has: from its lowest bar to
/// its highest, and a pitch between two bars is played on the nearer.
/// A quarter tone under the lowest bar or over the highest is not
/// played (it was, on the end bar, while the list said it was not
/// reached).
#[test]
fn a_pitch_outside_the_bars_is_not_played_on_the_end_bar() {
    for (name, body) in ALL {
        let (low, top) = body.range();
        for (note, sounds) in [
            (low - 0.25, false),
            (top + 0.25, false),
            (low, true),
            (low + 0.25, true),
            (top - 0.25, true),
        ] {
            let mut s = Struck::new(RATE, body, 3);
            s.play(Stroke::Note, crate::hz(note), 0.8, 1000, None);
            let heard = peak(&take(3000, || s.run())) > 0.0;
            assert_eq!(heard, sounds, "{name} at {note}");
        }
    }
}

/// No mallet on its way is ever lost: a bonang struck hard and then
/// twice softly, a thousandth of a second apart each, has the hard
/// stroke on its second kettle (the third stroke took the mallet of
/// the first). And two notes of one pitch asked in one sample are one
/// stroke, the last asked: what sounds is what the last alone sounds.
#[test]
fn a_third_stroke_loses_no_mallet_and_two_in_a_sample_are_one() {
    let f = crate::hz(84.0);
    let upper = |more: usize| {
        let mut s = Struck::new(RATE, Idiophone::BONANG, 0);
        s.play(Stroke::Note, f, 1.0, 400_000, None);
        for _ in 0..more {
            let _ = take(48, || s.run());
            s.play(Stroke::Note, f, 0.05, 400_000, None);
        }
        let _ = take(1200, || s.run());
        let modes = s.ringing();
        let near = |m: &&(f64, f64)| (m.0 - f64::from(f + 2.0)).abs() < 1.0;
        modes.iter().filter(near).map(|m| m.1).sum::<f64>()
    };
    let (three, hard) = (upper(2), upper(0));
    assert!(
        three > 0.5 * hard,
        "after three {three}, after the hard one alone {hard}"
    );
    for body in [Idiophone::MARIMBA, Idiophone::BELL] {
        let heard = |first: Option<f32>| {
            let mut s = Struck::new(RATE, body, 7);
            if let Some(vel) = first {
                s.play(Stroke::Note, 440.0, vel, 400_000, None);
            }
            s.play(Stroke::Note, 440.0, 0.4, 400_000, None);
            take(4000, || s.run())
        };
        let (both, last) = (heard(Some(0.9)), heard(None));
        let off: Vec<f32> = both.iter().zip(&last).map(|(a, b)| a - b).collect();
        assert!(
            rms(&off) < 1e-3 * rms(&last),
            "two in a sample: {} of {}",
            rms(&off),
            rms(&last)
        );
    }
}

/// Where the middle of `x`'s power lies (Hz), read over spectra of 4096
/// samples: how bright it is, whatever its partials.
fn centroid_of(x: &[f32]) -> f32 {
    let (mut all, mut at) = (0.0f64, 0.0f64);
    crate::measure::spectra(x, 4096, 1024, |bins| {
        for (k, p) in bins.iter().enumerate().skip(1) {
            all += f64::from(*p);
            at += f64::from(*p) * k as f64;
        }
    });
    (at / all.max(1e-30)) as f32 * RATE / 4096.0
}

/// How fast the partial of `x` at `f` Hz falls between `from` and `to`
/// seconds: the seconds it takes to fall 60 dB at that pace (read on
/// windows of `wide` seconds).
fn t60(x: &[f32], f: f32, (from, to): (f32, f32), wide: f32) -> f32 {
    let at = |t: f32| db(tone(part(x, t, t + wide), RATE, f));
    60.0 * (to - from) / (at(from) - at(to)).max(1e-6)
}

/// A Rhodes tine barks when played hard: its spectrum's middle at least
/// 30% higher at full loudness than at a quarter (the hammer is shorter on
/// the tine, and the tine swings past the pickup's field). Its clang (the
/// tine's second mode, 6.27 times the note) is gone within 0.3 s, and its
/// note rings 2 to 4 s (60 dB down).
#[test]
fn a_tine_barks_when_hard_its_clang_dies_and_its_note_rings() {
    let note = 60.0;
    let f = crate::hz(note);
    let soft = stroke(Idiophone::TINE, Stroke::Note, note, 0.25, 0.5);
    let hard = stroke(Idiophone::TINE, Stroke::Note, note, 1.0, 0.5);
    let (cs, ch) = (centroid_of(&soft), centroid_of(&hard));
    assert!(ch >= 1.3 * cs, "centroid {cs} Hz soft, {ch} Hz hard");
    // (The clang read on the tine's own modes: what the pickup adds at
    // the note's harmonics lies a few percent from it.)
    let mut s = Struck::new(RATE, Idiophone::TINE, 7);
    s.play(Stroke::Ring, f, 0.6, 3 * RATE as u64, None);
    let clang = |s: &Struck| {
        let modes = s.ringing();
        let near = modes
            .iter()
            .filter(|(hz, _)| (hz / f64::from(6.267 * f) - 1.0).abs() < 0.01);
        near.map(|(_, e)| *e).sum::<f64>()
    };
    let _ = take((0.05 * RATE) as usize, || s.run());
    let early = clang(&s);
    let _ = take((0.3 * RATE) as usize, || s.run());
    let fell = 10.0 * (early / clang(&s).max(1e-300)).log10();
    assert!(
        early > 0.0 && fell >= 60.0,
        "the clang fell {fell} dB in 0.3 s"
    );
    let x = stroke(Idiophone::TINE, Stroke::Ring, note, 0.6, 3.0);
    assert_finite(&x);
    let ring = t60(&x, f, (0.5, 2.5), 0.2);
    assert!((2.0..=4.0).contains(&ring), "the note rings {ring} s");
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

/// A music box's tooth rings in a cantilever's modes (6.27 and 17.55
/// times its note), its note long and glassy (more than 3 s to fall 60 dB).
#[test]
fn a_music_box_tooth_rings_as_a_cantilever() {
    let note = 72.0;
    let f = crate::hz(note);
    let x = stroke(Idiophone::TOOTH, Stroke::Note, note, 0.9, 3.0);
    let (_, first) = partial(part(&x, 0.0, 0.1), f);
    for ratio in [6.267, 17.547] {
        let (at, loud) = partial(part(&x, 0.0, 0.1), f * ratio);
        assert!(
            (at / (f * ratio) - 1.0).abs() < 0.005,
            "{ratio}: at {}",
            at / f
        );
        assert!(loud > first - 30.0, "{ratio}: {loud} dB, the note {first}");
    }
    let ring = t60(&x, f, (0.5, 2.5), 0.2);
    assert!(ring > 3.0, "the tooth rings {ring} s");
}

/// A bell struck by its clapper shimmers: of all it gives over its first
/// second, what lies between 1 and 4 kHz is 10 to 18 dB under the whole. (Less
/// than on two church bells, where it is 7 and 4, their band moved to this
/// pitch: a bell among other players is not to pierce.) A harder hammer
/// brings it nearer; under a padded beam there is at least 15 dB less.
#[test]
fn a_bell_has_its_shimmer() {
    let share = |body: Idiophone, hard: f32| {
        let mut s = Struck::new(RATE, body, 7);
        let (hz, shade) = (crate::hz(69.0), (1.0, 0.0, 0.0));
        let stick = Stick { hard, ..Stick::OWN };
        s.play_at(Stroke::Ring, hz, 0.9, 400_000, Some(1), shade, stick);
        let x = take(RATE as usize, || s.run());
        let all = [(1000.0, 4000.0), (20.0, 20_000.0)];
        let bands = crate::measure::band_power(&x, RATE, 4096, 1024, &all);
        10.0 * (bands[0] / bands[1]).log10()
    };
    let bell = share(Idiophone::BELL, 1.0);
    assert!(
        (-18.0..=-10.0).contains(&bell),
        "1-4 kHz is {bell} dB of the bell"
    );
    let hard = share(Idiophone::BELL, 4.0);
    assert!(hard > bell + 3.0, "{hard} dB with a hard hammer");
    let dark = share(Idiophone::DARK_BELL, 1.0);
    assert!(dark < bell - 15.0, "{dark} dB under a padded beam");
}

/// A bell answers to how hard it is struck: a soft stroke is dark, its hum
/// over its nominal; a hard one is brighter by a quarter and more, its nominal
/// over its hum.
#[test]
fn a_bell_is_dark_softly_and_bright_hard() {
    for note in [48.0, 55.0, 62.0] {
        let read = |vel: f32| {
            let x = stroke(Idiophone::BELL, Stroke::Note, note, vel, 1.0);
            let (mut sum, mut all) = (0.0f64, 0.0f64);
            crate::measure::spectra(&x, 8192, 4096, |bins| {
                for (k, p) in bins.iter().enumerate() {
                    sum += k as f64 * f64::from(*p);
                    all += f64::from(*p);
                }
            });
            let f = crate::hz(note);
            let lead = partial(&x, 2.0 * f).1 - partial(&x, 0.5 * f).1;
            (sum / all * f64::from(RATE) / 8192.0, lead)
        };
        let ((soft, under), (hard, over)) = (read(0.4), read(0.9));
        println!(
            "{note}: centre {soft:.0} then {hard:.0} Hz, nominal {under:.1} then {over:.1} dB"
        );
        assert!(hard > 1.25 * soft, "{note}: {soft} then {hard} Hz");
        assert!(under < -1.0 && over > 0.0, "{note}: {under} then {over} dB");
    }
}

/// Timpani: the head's partials over its note at 1.50, 1.98, 2.44 and 2.91
/// of it (the air in the kettle puts them there), and a hard stroke at
/// least 30% brighter than a soft one (the felt stiffens as it is
/// squeezed: a hard stroke is a short one).
#[test]
fn timpani_ring_in_their_air_loaded_modes_and_brighten_when_hard() {
    let note = 45.0;
    let f = crate::hz(note);
    let x = stroke(Idiophone::TIMPANI, Stroke::Hard, note, 0.9, 1.0);
    let x = part(&x, 0.0, 0.6);
    for ratio in [1.0, 1.5, 1.98, 2.44, 2.91] {
        let (at, _) = partial(x, f * ratio);
        assert!(
            (at / (f * ratio) - 1.0).abs() < 0.005,
            "{ratio}: at {}",
            at / f
        );
    }
    // (Over the stroke and the first of its ring: after it, the note.)
    let soft = stroke(Idiophone::TIMPANI, Stroke::Note, note, 0.25, 0.25);
    let hard = stroke(Idiophone::TIMPANI, Stroke::Note, note, 1.0, 0.25);
    let (cs, ch) = (centroid_of(&soft), centroid_of(&hard));
    assert!(ch >= 1.3 * cs, "centroid {cs} Hz soft, {ch} Hz hard");
}

/// What a player picks up and what a hand does. A harder head is brighter
/// and a softer one duller, a heavier one louder, on everything here; the
/// instrument's own mallet is the stroke without a word of it, to the last
/// bit; both ends of both, and what is no number, sound and stay in bounds.
#[test]
fn a_mallet_is_picked_and_a_hand_is_laid() {
    let hit = |body: Idiophone, hard: f32, weight: f32| {
        let mut s = Struck::new(RATE, body, 7);
        let hz = crate::hz(((body.range().0 + body.range().1) / 2.0).round());
        let shade = (1.0, 0.0, 0.0);
        s.play_at(
            Stroke::Ring,
            hz,
            0.6,
            400_000,
            Some(1),
            shade,
            Stick {
                hard,
                weight,
                ..Stick::OWN
            },
        );
        take((0.25 * RATE) as usize, || s.run())
    };
    for (name, body) in ALL {
        let own = hit(body, 1.0, 1.0);
        let note = ((body.range().0 + body.range().1) / 2.0).round();
        assert_eq!(own, stroke(body, Stroke::Ring, note, 0.6, 0.25), "{name}");
        let heads = [0.25, 1.0, 6.0].map(|h| bright(&hit(body, h, 1.0)));
        assert!(
            heads[0] < heads[1] && heads[1] < heads[2],
            "{name}: {heads:?}"
        );
        assert!(rms(&hit(body, 1.0, 2.0)) > rms(&own), "{name}: no heavier");
        for (hard, weight) in [
            (0.25, 4.0),
            (6.0, 4.0),
            (6.0, 0.25),
            (f32::NAN, f32::INFINITY),
        ] {
            let x = hit(body, hard, weight);
            assert_finite(&x);
            assert!(peak(&x) < 4.0 && rms(&x) > 1e-6, "{name}: {hard} {weight}");
        }
    }
    // A hand laid on a ringing bell takes it away, the firmer the sooner,
    // with no click as it comes down; lifted, what is left rings on.
    let rung = |firm: f32, lifted: bool| {
        let mut s = Struck::new(RATE, Idiophone::BELL, 7);
        s.play(Stroke::Ring, crate::hz(60.0), 0.6, 400_000, None);
        let k = Idiophone::BELL.bar(60.0).unwrap();
        let mut x = take((0.5 * RATE) as usize, || s.run());
        s.lay_hand(k, firm);
        x.extend(take((0.1 * RATE) as usize, || s.run()));
        s.lay_hand(k, if lifted { 0.0 } else { firm });
        x.extend(take((0.5 * RATE) as usize, || s.run()));
        x
    };
    let left = |x: &[f32]| db(rms(part(x, 0.9, 1.0)));
    let (none, light, firm) = (rung(0.0, false), rung(0.3, false), rung(1.0, false));
    assert!(left(&light) < left(&none) - 10.0 && left(&firm) < left(&light) - 20.0);
    assert!(left(&rung(1.0, true)) > left(&firm) + 20.0);
    let step = |x: &[f32]| {
        x.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    };
    let (before, after) = (step(part(&firm, 0.4, 0.5)), step(part(&firm, 0.495, 0.6)));
    assert!(after < 1.1 * before, "a hand clicks: {before} then {after}");
}

/// A plate has no more than its beater brought: once a stroke is over, its
/// energy (its modes' and what its stiffening holds) only ever falls, at the
/// usual stroke and with a beater four times as heavy, on the lowest and the
/// highest.
#[test]
fn a_plate_makes_no_energy() {
    for (name, body) in [("gong", Idiophone::GONG), ("tam-tam", Idiophone::TAM_TAM)] {
        for note in [body.range().0, body.range().1] {
            for weight in [1.0, 4.0] {
                let mut s = Struck::new(RATE, body, 7);
                let (hz, shade) = (crate::hz(note), (1.0, 0.0, 0.0));
                let stick = Stick {
                    weight,
                    ..Stick::OWN
                };
                s.play_at(Stroke::Ring, hz, 1.0, 400_000, Some(1), shade, stick);
                let mut held = Vec::new();
                for _ in 0..75 {
                    let _ = take((0.02 * RATE) as usize, || s.run());
                    held.push(s.energy());
                }
                let after = &held[5..];
                assert!(
                    after.windows(2).all(|w| w[1] < w[0]) && after[69] < 0.9 * after[0],
                    "{name} at {note}, {weight}: {after:?}"
                );
            }
        }
    }
}

/// Where it is struck and how long it rings. Up a bell's wall and towards a
/// gong's edge the note itself gives way: less of it is rung; near a bar's
/// end its higher modes ring more against it than in the middle. A shorter
/// ring is shorter, and the longest of anything lasts no more than a minute.
#[test]
fn a_stroke_is_moved_and_its_ring_is_chosen() {
    let hit = |body: Idiophone, note: f32, stick: Stick, seconds: f32| {
        let mut s = Struck::new(RATE, body, 7);
        let shade = (1.0, 0.0, 0.0);
        s.play_at(
            Stroke::Ring,
            crate::hz(note),
            0.6,
            4_000_000,
            Some(1),
            shade,
            stick,
        );
        take((seconds * RATE) as usize, || s.run())
    };
    let at = |place: f32| Stick {
        place,
        ..Stick::OWN
    };
    for (body, note) in [
        (Idiophone::BELL, 60.0),
        (Idiophone::BOWL, 60.0),
        (Idiophone::GONG, 40.0),
    ] {
        let low = |place: f32| tone(&hit(body, note, at(place), 1.0), RATE, crate::hz(note));
        let (own, half, far) = (low(0.0), low(0.5), low(1.0));
        assert!(
            own > 1.1 * half && half > 1.1 * far && far > 0.0,
            "{note}: {own} {half} {far}"
        );
    }
    // (As much more as the beam's second mode moves there, against its first.)
    let over = |place: f32| {
        let x = hit(Idiophone::VIBES, 60.0, at(place), 0.3);
        tone(&x, RATE, 4.0 * crate::hz(60.0)) / tone(&x, RATE, crate::hz(60.0))
    };
    let Modes::Bar { at: own, .. } = Idiophone::VIBES.modes() else {
        panic!("a vibraphone has bars");
    };
    let shape = |x: f64| (beam(1, x) / beam(0, x)).abs() as f32;
    let (more, beams) = (over(1.0) / over(0.0), shape(0.03) / shape(f64::from(own)));
    assert!(beams > 1.2);
    assert_near(more, beams, 1.15);
    let left = |ring: f32| {
        let x = hit(Idiophone::BELL, 60.0, Stick { ring, ..Stick::OWN }, 3.0);
        rms(part(&x, 2.5, 3.0)) / rms(part(&x, 0.0, 0.5))
    };
    assert!(left(0.2) < 0.3 * left(1.0) && left(1.0) < left(2.0));
    let mut s = Struck::new(RATE, Idiophone::BELL, 7);
    let stick = Stick {
        ring: 2.0,
        ..Stick::OWN
    };
    s.play_at(
        Stroke::Ring,
        crate::hz(36.0),
        1.0,
        9,
        None,
        (1.0, 0.0, 0.0),
        stick,
    );
    let first = s.energy();
    let _ = take(5 * RATE as usize, || s.run());
    let from = s.energy();
    let _ = take(6 * RATE as usize, || s.run());
    assert!(
        first == 0.0 && s.energy() < 0.25 * from,
        "it rings over a minute"
    );
}

/// Bowed, a thing swings itself up and stays: a vibraphone's bar, a bowl and
/// a bell come in later than struck, are as loud a second later as two
/// seconds later (within 2 dB; two halves of a pair that beat, 6), near the
/// loudness of their stroke, at their own lowest pitch or one of their modes,
/// and ring on when the bow is lifted. Leaning harder is sooner.
#[test]
fn a_bow_makes_it_swing_and_stay() {
    for (name, body, note) in [
        ("vibes", Idiophone::VIBES, 60.0),
        ("bowl", Idiophone::BOWL, 60.0),
        ("bell", Idiophone::BELL, 60.0),
        ("gong", Idiophone::GONG, 40.0),
    ] {
        let play = |bow: f32| {
            let mut s = Struck::new(RATE, body, 7);
            let shade = (1.0, 0.0, 0.0);
            let stick = Stick { bow, ..Stick::OWN };
            s.play_at(
                Stroke::Ring,
                crate::hz(note),
                0.7,
                4_000_000,
                Some(1),
                shade,
                stick,
            );
            let mut x = take(4 * RATE as usize, || s.run());
            s.release_owner(1);
            x.extend(take((0.2 * RATE) as usize, || s.run()));
            x
        };
        let (hard, light, struck) = (play(1.0), play(0.5), play(0.0));
        assert_finite(&hard);
        let l = |x: &[f32], a: f32, b: f32| db(rms(part(x, a, b)));
        let (early, there, later) = (l(&hard, 0.0, 0.03), l(&hard, 2.0, 3.0), l(&hard, 3.0, 4.0));
        println!(
            "{name}: {early:.1} {there:.1} {later:.1}, struck {:.1}",
            l(&struck, 0.0, 0.5)
        );
        assert!(early < there - 10.0, "{name}: it is there at once");
        assert!((there - later).abs() < 6.0, "{name}: it does not stay");
        assert!(
            (there - l(&struck, 0.0, 0.5)).abs() < 10.0,
            "{name}: {there}"
        );
        assert!(
            l(&hard, 0.1, 0.4) > l(&light, 0.1, 0.4),
            "{name}: no sooner"
        );
        assert!(
            l(&hard, 4.05, 4.2) > later - 12.0 || body.stops(),
            "{name}: cut off"
        );
    }
}

/// Bars ring as long as recorded ones (Iowa's, struck hard; within a third):
/// a marimba's from C2 to C5, a vibraphone's under its pedal, a
/// glockenspiel's. What lies over 3 kHz on a low vibraphone bar is gone
/// (30 dB down) in a second: no mode of it is left to whistle.
#[test]
fn bars_ring_as_long_as_recorded_ones() {
    for (name, body, note, real) in [
        ("marimba", Idiophone::MARIMBA, 36.0, 4.8),
        ("marimba", Idiophone::MARIMBA, 48.0, 3.1),
        ("marimba", Idiophone::MARIMBA, 60.0, 1.4),
        ("marimba", Idiophone::MARIMBA, 72.0, 1.0),
        ("vibes", Idiophone::VIBES, 60.0, 19.0),
        ("vibes", Idiophone::VIBES, 72.0, 15.0),
        ("glockenspiel", Idiophone::GLOCKENSPIEL, 84.0, 10.0),
    ] {
        let mut s = Struck::new(RATE, body, 7);
        s.play(Stroke::Still, crate::hz(note), 0.9, 4_000_000, None);
        let long = f32::min(0.5 * real, 3.0);
        let x = take((long * RATE) as usize, || s.run());
        let ring = t60(&x, crate::hz(note), (0.1 * long, 0.9 * long), 0.1 * long);
        println!("{name} {note}: {ring:.1} s, {real} recorded");
        assert_near(ring, real, 1.34);
    }
    let x = stroke(Idiophone::VIBES, Stroke::Ring, 53.0, 1.0, 1.3);
    let over = |from: f32| {
        let bins = part(&x, from, from + 0.2);
        crate::measure::band_power(bins, RATE, 4096, 1024, &[(3000.0, 12_000.0)])[0]
    };
    let fell = 10.0 * (over(0.0) / over(1.0)).log10();
    assert!(fell > 30.0, "its top falls {fell} dB in a second");
}
