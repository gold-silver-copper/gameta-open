//! The wobble bass: what the module's words promise of a voice whose
//! mouth a note moves, measured on what it puts out.

use super::*;
use crate::*;

const R: f32 = 44_100.0;
const BOTH: [(&str, WobblePatch); 2] = [
    ("wobble", WobblePatch::WOBBLE),
    ("growl", WobblePatch::GROWL),
];
const MOUTHS: [Wobbling; 9] = [
    Wobbling::Wub,
    Wobbling::Opening,
    Wobbling::Closing,
    Wobbling::Open,
    Wobbling::Shut,
    Wobbling::Swell,
    Wobbling::TwoWubs,
    Wobbling::SlowToFast,
    Wobbling::FastToSlow,
];
/// The mouths that move over a long note, shut at both its ends.
const LONG: [Wobbling; 5] = [
    Wobbling::Wub,
    Wobbling::Swell,
    Wobbling::TwoWubs,
    Wobbling::SlowToFast,
    Wobbling::FastToSlow,
];
/// A bar at 140 beats a minute, seconds.
const BAR: f32 = 4.0 * 60.0 / 140.0;

/// A note of MIDI `note`, `held` seconds long, and nothing after it.
fn note(patch: WobblePatch, mouth: Wobbling, note: f32, vel: f32, held: f32) -> Vec<f32> {
    let mut w = Wobble::new(R, patch);
    w.play(mouth, hz(note), vel, (held * R) as u64);
    take((held * R) as usize, || w.run())
}

/// How much of `x` is over a kilohertz, against all of it.
fn bright(x: &[f32]) -> f32 {
    let mut hp = Biquad::highpass(R, 1000.0, 0.7);
    rms(&x.iter().map(|v| hp.run(*v)).collect::<Vec<_>>()) / rms(x).max(1e-9)
}

/// The sub is a sine on the note itself, whatever the mouth does: the
/// loudest thing under 200 Hz is within a few cents of the note asked.
#[test]
fn the_sub_is_on_the_note_asked() {
    for (name, patch) in BOTH {
        for midi in [28.0, 33.0, 40.0, 45.0] {
            for mouth in MOUTHS {
                let x = note(patch, mouth, midi, 0.9, 1.0);
                assert_finite(&x);
                let want = hz(midi);
                let cents = 1200.0 * (loudest(&x[4410..], R, want * 0.7, want * 1.4) / want).log2();
                assert!(
                    cents.abs() < 8.0,
                    "{name} {mouth:?} at {midi}: {cents} cents off"
                );
            }
        }
    }
}

/// A stroke moves the mouth the way it says: a note that opens is
/// brighter at its end than at its start, one that closes the other way
/// round, one that opens and shuts is brightest in its middle, one held
/// open is brighter all through than one held shut. And how hard a note
/// is played is how far it opens.
#[test]
fn each_stroke_moves_the_brightness_the_way_it_says() {
    for (name, patch) in BOTH {
        let thirds = |mouth: Wobbling| {
            let x = note(patch, mouth, 36.0, 1.0, 0.9);
            let n = x.len() / 3;
            [bright(&x[..n]), bright(&x[n..2 * n]), bright(&x[2 * n..])]
        };
        let [a, _, c] = thirds(Wobbling::Opening);
        assert!(c > 2.0 * a, "{name} opening: {a} then {c}");
        let [a, _, c] = thirds(Wobbling::Closing);
        assert!(a > 2.0 * c, "{name} closing: {a} then {c}");
        let [a, b, c] = thirds(Wobbling::Wub);
        assert!(b > 1.2 * a && b > 1.2 * c, "{name} wub: {a} {b} {c}");
        let (open, shut) = (thirds(Wobbling::Open), thirds(Wobbling::Shut));
        for (o, s) in open.iter().zip(shut) {
            assert!(*o > 3.0 * s, "{name}: open {o}, shut {s}");
        }
        let soft = bright(&note(patch, Wobbling::Open, 36.0, 0.3, 0.5));
        let hard = bright(&note(patch, Wobbling::Open, 36.0, 1.0, 0.5));
        assert!(hard > 1.5 * soft, "{name}: soft {soft}, hard {hard}");
    }
}

/// One note at a time and no click: a note that takes over from one
/// that sounds makes no bigger a step from one sample to the next than the two notes do under way, and
/// a note let go is silent a tenth of a second on and stays so; each of
/// its channels stays under full scale however hard it is played.
#[test]
fn a_note_takes_over_without_a_click_and_a_note_let_go_falls_silent() {
    for (name, patch) in BOTH {
        let mut w = Wobble::new(R, patch);
        assert!(!w.sounds() && take(100, || w.run()).iter().all(|v| *v == 0.0));
        w.play(Wobbling::Open, hz(33.0), 1.0, 20_000);
        let first = take(10_000, || w.run());
        let step = |x: &[f32]| {
            x.windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f32::max)
        };
        w.play(Wobbling::Open, hz(40.0), 1.0, 4000);
        let second = take(4000, || w.run());
        // (Against the steps each note makes once it is under way.)
        let usual = step(&first[2000..]).max(step(&second[2000..]));
        let joined = [&first[first.len() - 2..], &second[..400]].concat();
        assert!(
            step(&joined) <= 1.5 * usual,
            "{name}: a step of {} against {usual}",
            step(&joined)
        );
        let tail = take(8820, || w.run());
        assert!(
            peak(&tail[4410..]) < 1e-4,
            "{name}: still {}",
            peak(&tail[4410..])
        );
        assert!(!w.sounds());
        // What drives the mouth changing as a note takes over (wide open from
        // outside, then shut by the new note's own) is crossfaded: the mouth
        // never moves more than a few hundredths a sample across it.
        w.play(Wobbling::Shut, hz(33.0), 1.0, 20_000);
        w.express(1.0, 0.0, 1.0);
        let _ = take(2_000, || w.run());
        let mut was = w.mouth();
        w.handoff();
        w.express(0.0, 0.0, 1.0);
        let steps: Vec<f32> = (0..2_000)
            .map(|_| {
                w.run();
                let step = (w.mouth() - was).abs();
                was = w.mouth();
                step
            })
            .collect();
        let most = steps.iter().fold(0.0f32, |a, b| a.max(*b));
        assert!(
            most < 0.02,
            "{name}: the mouth jumped {most} at a change of driver"
        );
        assert!(w.mouth() < 0.01, "{name}: it ends where the new driver is");
        // Each channel under full scale (it is stereo first: the mean of
        // its two hides a side over), as patched and boosted as far as is
        // legal (+12 dB, driven its hardest, wide open, at either end of its
        // fold), which reaches the ceiling's knee.
        let mut loudest = 0.0f32;
        let boosted = 10f32.powf(12.0 / 20.0);
        let cases = [
            (1.0, patch.drive, patch.fold),
            (boosted, 16.0, 0.0),
            (boosted, 16.0, 1.0),
        ];
        for (gain, drive, fold) in cases {
            let mut w = Wobble::new(R, patch);
            w.set(WobblePatch { drive, fold, ..patch });
            w.play(Wobbling::Open, hz(33.0), 1.0, 20_000);
            w.express(1.0, 0.0, gain);
            let (l, r) = take2(20_000, || w.run_stereo());
            assert!(
                peak(&l) < 1.0 && peak(&r) < 1.0,
                "{name} at {gain}, drive {drive}, fold {fold}: {} and {}",
                peak(&l),
                peak(&r)
            );
            loudest = loudest.max(peak(&l)).max(peak(&r));
        }
        assert!(loudest > 0.8, "{name}: boosted, {loudest}, under the knee");
    }
}

/// The same notes are the same samples, at every rate it is run at, and
/// nothing it is given makes it say something that is not a number.
#[test]
fn it_is_the_same_every_time_and_finite_whatever_it_is_given() {
    for rate in RATES {
        let run = || {
            let mut w = Wobble::new(rate, WobblePatch::GROWL);
            let mut out = Vec::new();
            for (k, mouth) in MOUTHS.into_iter().enumerate() {
                w.play(mouth, hz(30.0 + 5.0 * k as f32), 0.8, 3000);
                out.extend(take(2500, || w.run()));
            }
            out
        };
        assert_eq!(run(), run());
        assert!(peak(&run()) > 0.05);
    }
    let mut w = Wobble::new(R, WobblePatch::WOBBLE);
    for hz in [f32::NAN, f32::INFINITY, -1.0, 0.0, 1e9] {
        for vel in [f32::NAN, -3.0, 40.0] {
            w.play(Wobbling::Wub, hz, vel, 0);
            w.play(Wobbling::Opening, hz, vel, u64::MAX);
            assert_finite(&take(2000, || w.run()));
        }
    }
}

/// What the model says it plays it plays in tune: at the top of its
/// range the sub is on the note, as at the bottom.
#[test]
fn the_top_and_the_bottom_of_its_range_are_in_tune() {
    for (name, patch) in BOTH {
        let (low, top) = WobblePatch::RANGE;
        for midi in [low, top] {
            let x = note(patch, Wobbling::Shut, midi, 0.9, 1.0);
            let want = hz(midi);
            let cents = 1200.0 * (loudest(&x[4410..], R, want * 0.7, want * 1.4) / want).log2();
            assert!(cents.abs() < 8.0, "{name} at {midi}: {cents} cents off");
        }
    }
}

/// A bend that extends the note's hold does not rewind its mouth: over
/// the original note length, a zero-semitone bend extending the hold
/// leaves the mouth trajectory unchanged, while keeping the note held
/// through the bend.
#[test]
fn bend_extending_hold_keeps_mouth_clock() {
    let hold = (0.2 * R) as usize;
    let half = hold / 2;
    for (name, patch) in BOTH {
        let mut plain = Wobble::new(R, patch);
        let mut bent = Wobble::new(R, patch);
        plain.play(Wobbling::Opening, hz(45.0), 0.9, hold as u64);
        bent.play(Wobbling::Opening, hz(45.0), 0.9, hold as u64);

        let a1 = take(half, || plain.run());
        let b1 = take(half, || bent.run());
        assert_eq!(a1, b1, "{name}: first half diverged");

        // Zero-semitone bend lasting 2x original hold extends hold past `hold`.
        // Over all remaining held frames of the original note (`hold - half - 1`),
        // the mouth trajectory and output are bit-for-bit identical.
        bent.bend(0.0, (hold * 2) as u64);
        let a2 = take(hold - half - 1, || plain.run());
        let b2 = take(hold - half - 1, || bent.run());
        let max_diff = a2
            .iter()
            .zip(&b2)
            .fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
        assert!(
            max_diff < 1e-6,
            "{name}: mouth rewound on hold-extending bend (max_diff={max_diff:.5})"
        );

        // Past the original hold, plain releases while bent stays held.
        let tail_plain = take(hold, || plain.run());
        let tail_bent = take(hold, || bent.run());
        assert!(
            rms(&tail_bent[half..]) > rms(&tail_plain[half..]) * 5.0,
            "{name}: extended hold did not keep note sounding"
        );
    }
}

/// Every mouth stays between shut and open and moves without a jump;
/// the long ones are shut at both ends of the note and open as often as
/// they say: a swell once, late (it opens slowly and shuts quickly),
/// two wubs twice, evenly, and the five that speed up closer and closer
/// together (those that slow down the other way round), but on a short
/// note, where they move once.
#[test]
fn the_mouths_move_smoothly_and_as_often_as_they_say() {
    let n = 10_000;
    let curve = |m: Wobbling| {
        (0..=n)
            .map(|k| m.at(k as f32 / n as f32))
            .collect::<Vec<_>>()
    };
    for m in MOUTHS {
        let c = curve(m);
        assert!(c.iter().all(|v| (0.0..=1.0).contains(v)), "{m:?}");
        let jump = c
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(jump < 0.01, "{m:?} jumps {jump}");
    }
    let tops = |m: Wobbling| {
        let c = curve(m);
        let top = |k: usize| c[k] > 0.99 && c[k] >= c[k - 1] && c[k] > c[k + 1];
        (1..n)
            .filter(|k| top(*k))
            .map(|k| k as f32 / n as f32)
            .collect::<Vec<_>>()
    };
    for m in LONG {
        let c = curve(m);
        assert!(c[0] < 1e-3 && c[n] < 1e-3, "{m:?}: {} .. {}", c[0], c[n]);
    }
    let swell = tops(Wobbling::Swell);
    assert!(
        swell.len() == 1 && (swell[0] - 0.72).abs() < 0.01,
        "{swell:?}"
    );
    let two = tops(Wobbling::TwoWubs);
    assert!(
        two.len() == 2 && (two[1] - two[0] - 0.5).abs() < 0.01,
        "{two:?}"
    );
    let gaps = |t: &[f32]| t.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>();
    let up = gaps(&tops(Wobbling::SlowToFast));
    assert!(
        up.len() == 4 && up.windows(2).all(|g| g[1] < g[0]),
        "{up:?}"
    );
    assert!(up[3] < 0.6 * up[0], "{up:?}");
    let down = gaps(&tops(Wobbling::FastToSlow));
    assert!(
        down.len() == 4 && down.windows(2).all(|g| g[1] > g[0]),
        "{down:?}"
    );
    // (On a short note, a sixteenth of a bar, those that move more than
    // once fall back to a single wub: matching RMS and brightness, no buzz.)
    let short = BAR / 16.0;
    let wub = note(WobblePatch::WOBBLE, Wobbling::Wub, 36.0, 0.9, short);
    let (wub_rms, wub_bright) = (rms(&wub), centroid(&wub, R, hz(36.0)));
    for m in [
        Wobbling::TwoWubs,
        Wobbling::SlowToFast,
        Wobbling::FastToSlow,
    ] {
        let got = note(WobblePatch::WOBBLE, m, 36.0, 0.9, short);
        assert!((rms(&got) - wub_rms).abs() < 1e-4, "{m:?}");
        assert!(
            (centroid(&got, R, hz(36.0)) - wub_bright).abs() < 1.0,
            "{m:?}"
        );
    }
}

/// A long wub is heard to open: over a bar's note the brightness of
/// what it says (where the middle of its power lies over the note's
/// harmonics) goes at least an octave and a half from its darkest to
/// its brightest.
#[test]
fn a_bar_long_wub_moves_its_brightness_an_octave_and_a_half() {
    let midi = 31.0;
    for (name, patch) in BOTH {
        for mouth in LONG {
            let mut w = Wobble::new(R, patch);
            let held = (BAR * R) as u64;
            w.play(mouth, hz(midi), 1.0, held);
            let x = take(held as usize, || w.run());
            assert_finite(&x);
            let frame = 2048;
            let lit: Vec<f32> = (x.chunks_exact(frame))
                .map(|f| centroid(f, R, hz(midi)))
                .collect();
            let (dark, bright) =
                (lit.iter()).fold((f32::MAX, 0.0f32), |(d, b), c| (d.min(*c), b.max(*c)));
            let octaves = (bright / dark).log2();
            assert!(octaves >= 1.5, "{name} {mouth:?}: {dark} to {bright} Hz");
        }
    }
}

/// How alike two signals are, -1 to 1.
fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let dot = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(p, q)| f64::from(p * q)).sum::<f64>();
    (dot(a, b) / (dot(a, a) * dot(b, b)).sqrt().max(1e-30)) as f32
}

/// `x` through `filter` twice over, built afresh each time.
fn twice(x: &[f32], filter: impl Fn() -> Biquad) -> Vec<f32> {
    let (mut a, mut b) = (filter(), filter());
    x.iter().map(|v| b.run(a.run(*v))).collect()
}

/// In stereo the sub and the voice's bottom are the same in both
/// channels (under 120 Hz they are as one), what speaks over them is
/// wide (the channels differ, the sides heard), and the two channels
/// together are what the voice says in mono, at a peak little higher: on every note from C1 to
/// B1, held a bar, whatever the mouth does.
#[test]
fn it_is_wide_over_a_sub_that_is_one() {
    for (name, patch) in BOTH {
        for midi in [24.0, 29.0, 35.0] {
            for mouth in LONG {
                let held = (BAR * R) as u64;
                let (mut st, mut mono) = (Wobble::new(R, patch), Wobble::new(R, patch));
                st.play(mouth, hz(midi), 1.0, held);
                mono.play(mouth, hz(midi), 1.0, held);
                let (l, r) = take2(held as usize, || st.run_stereo());
                let m = take(held as usize, || mono.run());
                assert_finite(&l);
                assert_finite(&r);
                // (The width makes it little hotter than in mono.)
                let (most, one) = (peak(&l).max(peak(&r)), peak(&m));
                assert!(most < 1.25 * one, "{name} {mouth:?}: {most} against {one}");
                let apart = (l.iter().zip(&r).zip(&m))
                    .map(|((a, b), c)| (0.5 * (a + b) - c).abs())
                    .fold(0.0, f32::max);
                assert!(apart < 1e-5, "{name} {mouth:?}: mono differs by {apart}");
                let low = |x: &[f32]| twice(x, || Biquad::lowpass(R, 120.0, 0.7));
                let (ll, lr) = (low(&l), low(&r));
                let sub = correlation(&ll, &lr);
                let low_side: Vec<f32> = ll.iter().zip(&lr).map(|(a, b)| a - b).collect();
                let low_mid: Vec<f32> = ll.iter().zip(&lr).map(|(a, b)| a + b).collect();
                let leak = rms(&low_side) / rms(&low_mid).max(1e-9);
                assert!(
                    sub >= 0.98 && leak < 0.15,
                    "{name} {mouth:?} at {midi}: sub corr {sub}, low side/mid {leak}"
                );
                let high = |x: &[f32]| twice(x, || Biquad::highpass(R, 300.0, 0.7));
                let (hl, hr) = (high(&l), high(&r));
                let top = correlation(&hl, &hr);
                let side: Vec<f32> = hl.iter().zip(&hr).map(|(a, b)| a - b).collect();
                let mid: Vec<f32> = hl.iter().zip(&hr).map(|(a, b)| a + b).collect();
                let wide = rms(&side) / rms(&mid).max(1e-9);
                assert!(
                    top < 0.95 && wide > 0.15,
                    "{name} {mouth:?} at {midi}: over 300 Hz {top} alike, sides {wide}"
                );
            }
        }
    }
}
