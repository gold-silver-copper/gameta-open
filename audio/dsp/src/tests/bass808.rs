//! The 808 as a bass, held to what recorded machines do (three at their own
//! pitch, their notes 0.9 to 4.3 s long) and to what is asked of it.

use super::{RATE, assert_finite};
use crate::Part as _;
use crate::measure::{band_power, db, peak, rms};
use crate::{Bass808, Tone808};

const STILL: Tone808 = Tone808 {
    unsteady: 0.0,
    ..Tone808::PLAIN
};
/// Nothing between the circuit and the ear but its top.
const CLEAN: Tone808 = Tone808 {
    drive: 0.0,
    bias: 0.0,
    ..STILL
};

fn frames(seconds: f32) -> usize {
    (seconds * RATE) as usize
}

fn played(tone: Tone808, midi: f32, seconds: f32) -> Vec<f32> {
    let mut bass = Bass808::new(RATE, tone, 1);
    bass.note(midi, 1.0, 0);
    (0..frames(seconds)).map(|_| bass.run()).collect()
}

/// Its pitch around `at` seconds, in cents from `midi`: by its upward
/// crossings of nothing, over some 60 ms, its overtones taken off.
fn cents(x: &[f32], at: f32, midi: f32) -> f32 {
    let mut low = [crate::Biquad::lowpass(RATE, 90.0, 0.7); 2];
    let x: Vec<f32> = (x.iter())
        .map(|v| low.iter_mut().fold(*v, |y, f| f.run(y)))
        .collect();
    let ups: Vec<f32> = (1..x.len())
        .filter(|&i| x[i - 1] < 0.0 && x[i] >= 0.0)
        .map(|i| (i as f32 - x[i] / (x[i] - x[i - 1])) / RATE)
        .filter(|t| (t - at).abs() < 0.035)
        .collect();
    let (first, last) = (ups[0], ups[ups.len() - 1]);
    let hz = (ups.len() - 1) as f32 / (last - first);
    1200.0 * (hz / crate::hz(midi)).log2()
}

#[test]
fn it_sighs_onto_its_note_in_a_tenth_of_a_second_however_long_it_rings() {
    for ring in [2.0, 8.0, 30.0] {
        for midi in [28.0, 31.4, 38.0, 45.0] {
            let x = played(Tone808 { ring, ..CLEAN }, midi, 1.5);
            let early = cents(&x, 0.045, midi);
            assert!(
                (40.0..260.0).contains(&early),
                "{midi} ringing {ring} s: {early} cents up at 45 ms"
            );
            let (soon, on) = (cents(&x, 0.25, midi), cents(&x, 1.2, midi));
            assert!(
                soon.abs() < 12.0 && on.abs() < 3.0,
                "{midi} ringing {ring} s: {soon} cents off at 0.25 s, {on} at 1.2"
            );
        }
    }
}

#[test]
fn it_rings_as_long_as_asked_at_any_note() {
    for ring in [1.0, 4.0, 20.0] {
        for midi in [26.0, 38.0, 57.0] {
            let x = played(Tone808 { ring, ..CLEAN }, midi, 1.4);
            let at = |t: f32| db(rms(&x[frames(t)..frames(t + 0.2)]).powi(2));
            let (fell, asked) = (at(0.3) - at(1.1), 60.0 * 0.8 / ring);
            assert!(
                (fell - asked).abs() < 0.4 + 0.06 * asked,
                "{midi} asked to ring {ring} s falls {fell} dB in 0.8 s, not {asked}"
            );
        }
    }
}

#[test]
fn a_joined_note_slides_there_and_is_not_struck() {
    let tone = Tone808 {
        slide: 0.8,
        ..CLEAN
    };
    let slid = |slides: bool| -> Vec<f32> {
        let mut bass = Bass808::new(RATE, tone, 1);
        bass.note(33.0, 1.0, 0);
        (0..frames(2.5))
            .map(|k| {
                if slides && k == frames(0.5) {
                    bass.slide(45.0, 1.0);
                }
                bass.run()
            })
            .collect()
    };
    let (held, slid) = (slid(false), slid(true));
    for t in [0.6, 0.8, 1.1, 1.6, 2.2] {
        let at = |x: &[f32]| db(rms(&x[frames(t)..frames(t + 0.2)]).powi(2));
        let louder = at(&slid) - at(&held);
        assert!(louder.abs() < 1.0, "{louder} dB louder {t} s in");
    }
    // Slowly: still on its way after half its time, there soon after it.
    let on_its_way = cents(&slid, 0.7, 33.0);
    assert!(
        (400.0..900.0).contains(&on_its_way),
        "0.2 s into a slide of 0.8 it is {on_its_way} cents up"
    );
    assert!(cents(&slid, 1.9, 45.0).abs() < 12.0);
    // The slowest there is arrives too.
    let mut bass = Bass808::new(
        RATE,
        Tone808 {
            slide: 10.0,
            ..CLEAN
        },
        1,
    );
    bass.note(33.0, 1.0, 0);
    bass.run();
    bass.slide(45.0, 1.0);
    let x: Vec<f32> = (0..frames(20.5)).map(|_| bass.run()).collect();
    let off = cents(&x[frames(19.0)..], 1.0, 45.0);
    assert!(
        off.abs() < 6.0,
        "after 20 s of a slide of 10 it is {off} cents off"
    );
}

/// A line written end to end lets each note go where the next begins: it
/// rings on. After a rest it is struck again, and is louder than one that rang
/// on by what a ring of 8 s falls until then.
#[test]
fn a_joined_note_rings_on_where_the_last_was_let_go() {
    let joined = |gap: Option<f32>| {
        let mut bass = Bass808::new(RATE, CLEAN, 1);
        bass.note(33.0, 1.0, 0);
        let (end, next) = (0.5, 0.5 + gap.unwrap_or(0.0));
        let x: Vec<f32> = (0..frames(1.5))
            .map(|k| {
                if k == frames(end) && gap.is_some() {
                    bass.release();
                }
                if k == frames(next) {
                    bass.slide(38.0, 1.0);
                }
                bass.run()
            })
            .collect();
        db(rms(&x[frames(0.9)..frames(1.3)]).powi(2))
    };
    let held = joined(None);
    for gap in [0.0, 0.002, 0.05, 0.3] {
        let off = joined(Some(gap)) - held;
        let want = if gap < 0.01 {
            0.0
        } else {
            60.0 / 8.0 * (0.5 + gap)
        };
        assert!(
            (off - want).abs() < 0.8,
            "{gap} s after the last was let go: {off} dB against one held over, not {want}"
        );
    }
}

#[test]
fn a_note_over_a_ringing_one_does_not_click() {
    let tone = Tone808 {
        click: 0.0,
        ..STILL
    };
    let steepest = |x: &[f32]| {
        x.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    };
    let alone = steepest(&played(tone, 40.0, 0.1));
    // (At every place of its swing.)
    for k in 0..12 {
        let mut bass = Bass808::new(RATE, tone, 1);
        bass.note(33.0, 1.0, 0);
        for _ in 0..frames(0.5) + 73 * k {
            bass.run();
        }
        bass.note(40.0, 1.0, 0);
        let x: Vec<f32> = (0..frames(0.1)).map(|_| bass.run()).collect();
        let step = steepest(&x);
        assert!(step < 1.8 * alone, "{step} over a ring, {alone} alone");
    }
}

#[test]
fn blown_out_at_the_top_of_its_range_it_does_not_alias() {
    let blown = Tone808 {
        ring: 30.0,
        sigh: 0.0,
        drive: 36.0,
        knee: 1.0,
        bias: 0.4,
        hold: 1.0,
        octave: 0.5,
        tone: 16_000.0,
        ..STILL
    };
    let f = crate::hz(60.0);
    let x = played(blown, 60.0, 2.0);
    let x = &x[frames(0.7)..];
    // Between its partials there is nothing.
    let between: Vec<(f32, f32)> = (1..70)
        .map(|k| ((k as f32 + 0.35) * f, (k as f32 + 0.65) * f))
        .collect();
    let power: f32 = band_power(x, RATE, 8_192, 4_096, &between).iter().sum();
    let all: f32 = band_power(x, RATE, 8_192, 4_096, &[(20.0, 20_000.0)])
        .iter()
        .sum();
    let under = db(power / all);
    assert!(under < -60.0, "between its partials: {under} dB");
}

#[test]
fn it_is_driven_until_a_small_speaker_plays_it() {
    let over = |tone: Tone808, from: f32| {
        let x = played(tone, 31.0, from + 0.5);
        let p = band_power(
            &x[frames(from)..],
            RATE,
            8_192,
            2_048,
            &[(20.0, 80.0), (80.0, 500.0)],
        );
        db(p[1] / p[0])
    };
    let driven = |drive: f32| over(Tone808 { drive, ..STILL }, 0.3);
    let (none, some, more) = (driven(0.0), driven(15.0), driven(30.0));
    assert!(
        none + 10.0 < some && some + 4.0 < more,
        "over 80 Hz: {none}, {some}, {more} dB"
    );
    // As it fades its dirt goes first; held, it stays (until the ring is 30
    // dB down, from where it is let go: here at 1.5 s).
    let faded = |hold: f32| {
        let tone = Tone808 {
            ring: 3.0,
            drive: 18.0,
            hold,
            ..STILL
        };
        over(tone, 0.2) - over(tone, 0.9)
    };
    let (dies, stays) = (faded(0.0), faded(1.0));
    assert!(dies > stays + 6.0 && stays.abs() < 4.0, "{dies}, {stays}");
    // The octave above is one partial, and leaves the note alone.
    let octave = |octave: f32| {
        let x = played(Tone808 { octave, ..CLEAN }, 45.0, 1.5);
        let near = |h: f32| (110.0 * h - 12.0, 110.0 * h + 12.0);
        band_power(
            &x[frames(0.5)..],
            RATE,
            8_192,
            2_048,
            &[1.0, 2.0, 3.0].map(near),
        )
    };
    let (without, with) = (octave(0.0), octave(1.0));
    assert!((db(with[0] / without[0])).abs() < 0.5);
    assert!(db(with[1] / with[0]) > -6.0 && db(with[2] / with[0]) < -30.0);
}

/// Every number at both its ends, alone, a note struck, slid, struck over
/// and let go: finite, no louder than twice a full stroke, and silent soon.
#[test]
fn every_number_at_both_its_ends_is_sound() {
    type Turn = fn(&mut Tone808) -> &mut f32;
    let turns: [(Turn, f32, f32); 17] = [
        (|t| &mut t.ring, 0.05, 30.0),
        (|t| &mut t.stop, 0.005, 1.0),
        (|t| &mut t.slide, 0.0, 10.0),
        (|t| &mut t.drop, 0.0, 48.0),
        (|t| &mut t.drop_time, 0.002, 4.0),
        (|t| &mut t.punch, 0.0, 1.0),
        (|t| &mut t.sigh, 0.0, 2.0),
        (|t| &mut t.click, 0.0, 2.0),
        (|t| &mut t.knock, 0.0, 1.0),
        (|t| &mut t.drive, 0.0, 40.0),
        (|t| &mut t.knee, 0.0, 1.0),
        (|t| &mut t.bias, 0.0, 1.0),
        (|t| &mut t.hold, 0.0, 1.0),
        (|t| &mut t.octave, 0.0, 1.0),
        (|t| &mut t.tone, 80.0, 16_000.0),
        (|t| &mut t.weight, -18.0, 18.0),
        (|t| &mut t.unsteady, 0.0, 100.0),
    ];
    for (which, (turn, least, most)) in turns.into_iter().enumerate() {
        for x in [least, most, f32::NAN, f32::INFINITY, -1.0e9] {
            for midi in [0.0, 36.0, 127.0] {
                let mut tone = Tone808::PLAIN;
                *turn(&mut tone) = x;
                let mut bass = Bass808::new(RATE, tone, 1);
                let mut y = Vec::new();
                for k in 0..frames(2.6) {
                    match k {
                        0 | 9_000 => bass.note(midi, 1.0, 0),
                        4_000 => bass.slide(midi + 5.0, 1.0),
                        24_000 => bass.release(),
                        _ => {}
                    }
                    y.push(bass.run());
                }
                assert_finite(&y);
                let loud = peak(&y);
                assert!(loud < 8.5, "number {which} at {x}, note {midi}: {loud}");
                let end = peak(&y[frames(2.4)..]);
                assert!(end < 0.05, "number {which} at {x}, note {midi}: {end} left");
            }
        }
    }
}
