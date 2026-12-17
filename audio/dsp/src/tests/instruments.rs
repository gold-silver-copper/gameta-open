//! The ready voices: "each plays one note at a time and says when it is
//! done".

use super::*;
use crate::measure::spectra;
use crate::*;

/// How much of `x` is above `freq`.
fn share_above(x: &[f32], freq: f32) -> f32 {
    let mut hp = Biquad::highpass(RATE, freq, 0.7);
    rms(&x.iter().map(|v| hp.run(*v)).collect::<Vec<_>>()) / rms(x)
}

/// How much of `x` sits on the harmonics of `freq` rather than between them.
fn on_pitch(x: &[f32], rate: f32, freq: f32) -> f32 {
    let on: f32 = (1..=5).map(|k| tone(x, rate, freq * k as f32)).sum();
    let off: f32 = (1..=5)
        .map(|k| tone(x, rate, freq * (k as f32 + 0.5)))
        .sum();
    on / off
}

/// The middle of the power of the 2048 samples of `x` from `from` (Hz).
fn spectral_centroid(x: &[f32], rate: f32, from: usize) -> f32 {
    let (mut all, mut at) = (0.0f64, 0.0f64);
    spectra(&x[from..from + 2048], 2048, 2048, |bins| {
        for (k, p) in bins.iter().enumerate() {
            all += f64::from(*p);
            at += f64::from(*p) * k as f64 * f64::from(rate) / 2048.0;
        }
    });
    (at / all.max(1e-30)) as f32
}

/// The side against the middle (dB) of what is above `above` Hz, or under
/// it with `under`.
fn side_db(l: &[f32], r: &[f32], cut: f32, under: bool) -> f32 {
    let pass = |x: Vec<f32>| {
        let mut f = [0.7, 0.7].map(|q| {
            if under {
                Biquad::lowpass(RATE, cut, q)
            } else {
                Biquad::highpass(RATE, cut, q)
            }
        });
        x.into_iter()
            .map(|v| f.iter_mut().fold(v, |v, f| f.run(v)))
            .collect::<Vec<_>>()
    };
    let mid = pass(l.iter().zip(r).map(|(a, b)| 0.5 * (a + b)).collect());
    let side = pass(l.iter().zip(r).map(|(a, b)| 0.5 * (a - b)).collect());
    20.0 * (rms(&side) / rms(&mid)).log10()
}

#[test]
fn a_harpsichord_plucks_two_strings_and_its_damper_stops_them() {
    for rate in RATES {
        let mut harp = Harpsichord::new(rate, 1);
        assert!(harp.done() && take(100, || harp.run()).iter().all(|v| *v == 0.0));
        harp.note_on(57.0, 1.0);
        assert!(!harp.done());
        let x = take(rate as usize / 2, || harp.run());
        assert_finite(&x);
        assert!(peak(&x) > 0.05 && peak(&x) < 2.0, "{}", peak(&x));
        // The 8' string at the note and the 4' an octave up.
        assert!((loudest(&x, rate, 205.0, 235.0) - 220.0).abs() < 1.5);
        assert!((loudest(&x, rate, 420.0, 460.0) - 440.0).abs() < 3.0);
        // Held, it is not done however long; released, the damper falls
        // and it is done within a couple of seconds, silent.
        assert!(!harp.done());
        harp.note_off();
        let mut tail = Vec::new();
        while !harp.done() {
            tail.push(harp.run());
            assert!(tail.len() < 3 * rate as usize);
        }
        assert_finite(&tail);
        assert!(peak(&tail[tail.len() - 100..]) < 1e-3 * peak(&x));
    }
}

#[test]
fn a_harpsichords_strings_are_stiff_wire_plucked_bright_by_a_quill() {
    for b in HARPSICHORD_STIFF {
        assert!((1e-4..=4e-4).contains(&b), "{b}");
    }
    let pluck = |note: f32, vel: f32, octave: f32| {
        let mut harp = Harpsichord::new(RATE, 2);
        harp.octave = octave;
        harp.note_on(note, vel);
        take(96_000, || harp.run())
    };
    // The 8' string's tenth partial is sharp by its stiffness: at
    // 10 f sqrt((1 + 100 B) / (1 + B)), not at 10 f.
    let eight = pluck(45.0, 1.0, 0.0);
    let b = HARPSICHORD_STIFF[0];
    let want = 1100.0 * ((1.0 + 100.0 * b) / (1.0 + b)).sqrt();
    let got = loudest(&eight[..24_000], RATE, 1090.0, 1125.0);
    assert!((got - want).abs() < 2.5, "{got} for {want}");
    // Bright: the middle of its power is over 1.5 kHz at 50 ms.
    let a3 = pluck(57.0, 0.7, 0.5);
    let c = spectral_centroid(&a3, RATE, (0.05 * RATE) as usize);
    assert!(c > 1500.0, "{c} Hz");
    // A quill lets go at one force: soft and hard are within 1.5 dB and
    // as bright as each other to a tenth.
    let (soft, hard) = (pluck(48.0, 0.0, 0.5), pluck(48.0, 1.0, 0.5));
    let louder = 20.0 * (rms(&hard) / rms(&soft)).log10();
    assert!((0.0..1.5).contains(&louder), "{louder} dB");
    let (cs, ch) = (
        spectral_centroid(&soft, RATE, 2400),
        spectral_centroid(&hard, RATE, 2400),
    );
    assert!(ch >= cs && ch < 1.1 * cs, "{cs} {ch}");
    assert_eq!(pluck(48.0, 9.0, 0.5), hard);
    assert_eq!(pluck(48.0, -9.0, 0.5), soft);
    // The octave string's level is a knob: what it adds at half is half
    // of what it adds at full.
    let (none, half, full) = (
        pluck(48.0, 1.0, 0.0),
        pluck(48.0, 1.0, 0.5),
        pluck(48.0, 1.0, 1.0),
    );
    let added: Vec<f32> = full.iter().zip(&none).map(|(f, n)| f - n).collect();
    assert!(rms(&added) > 0.1 * rms(&none));
    assert!((0..96_000).all(|i| (2.0 * (half[i] - none[i]) - added[i]).abs() < 1e-4));
    // Like real strings, a low note is still ringing when a high one,
    // struck as hard, has gone.
    let left = |x: &[f32]| rms(&x[86_400..]) / rms(&x[..9600]);
    assert!(left(&pluck(36.0, 1.0, 0.5)) > 5.0 * left(&pluck(96.0, 1.0, 0.5)));
}

#[test]
fn a_harpsichords_jack_knocks_back_when_its_key_is_let_go() {
    // A high note, so the thock (some 500 Hz) lies under all its partials.
    let mut harp = Harpsichord::new(RATE, 3);
    harp.note_on(88.0, 0.8);
    let held = take(24_000, || harp.run());
    harp.note_off();
    let tail = take(2400, || harp.run());
    let low = |x: &[f32]| {
        let mut f = [
            Biquad::lowpass(RATE, 800.0, 0.7),
            Biquad::lowpass(RATE, 800.0, 0.7),
        ];
        let y: Vec<f32> = x
            .iter()
            .map(|v| f.iter_mut().fold(*v, |v, f| f.run(v)))
            .collect();
        rms(&y[240..])
    };
    assert!(
        low(&tail) > 4.0 * low(&held[21_600..]),
        "{} {}",
        low(&tail),
        low(&held[21_600..])
    );
}

#[test]
fn a_pad_swells_breathes_and_fades_in_stereo() {
    {
        let rate = RATE;
        let mut pad = Pad::new(rate, 1);
        assert!(pad.done() && take2(100, || pad.run()).0.iter().all(|v| *v == 0.0));
        pad.note_on(45.0);
        let (l, r) = take2(2 * rate as usize, || pad.run());
        let x: Vec<f32> = l.iter().zip(&r).map(|(a, b)| a + b).collect();
        assert_finite(&x);
        let tenth = rate as usize / 10;
        // A slow swell: 1.2 s up.
        assert!(rms(&x[..tenth]) < 0.2 * rms(&x[12 * tenth..]));
        assert!(peak(&x) > 0.05 && peak(&x) < 3.0, "{}", peak(&x));
        assert!(on_pitch(&x[12 * tenth..], rate, 110.0) > 4.0);
        // Its stereo is its own: wide above 150 Hz, one below.
        let (l, r) = (&l[12 * tenth..], &r[12 * tenth..]);
        let wide = side_db(l, r, 200.0, false);
        assert!((-8.0..-2.0).contains(&wide), "{wide} dB");
        let low = side_db(l, r, 100.0, true);
        assert!(low < -18.0, "{low} dB");
        assert!(!pad.done());
        // Released: two seconds down, to the sample, then silence.
        pad.note_off();
        take2((2.0 * rate) as usize - 1, || pad.run());
        assert!(!pad.done());
        pad.run();
        assert!(pad.done() && take2(100, || pad.run()).0.iter().all(|v| *v == 0.0));
    }
    // `bright` opens the filter; `spread` detunes the seven saws, which
    // makes them beat.
    let hear = |bright: f32, spread: f32| {
        let mut pad = Pad::new(RATE, 2);
        (pad.bright, pad.spread) = (bright, spread);
        pad.note_on(45.0);
        let (l, r) = take2(105_600, || pad.run());
        l.iter().zip(&r).map(|(a, b)| a + b).collect::<Vec<_>>()[57_600..].to_vec()
    };
    let (dark, open) = (hear(0.0, 18.0), hear(1.0, 18.0));
    assert!(share_above(&open, 1500.0) > 3.0 * share_above(&dark, 1500.0));
    assert_eq!(hear(-5.0, 18.0), dark);
    assert_eq!(hear(5.0, 18.0), open);
    let beats = |x: &[f32]| {
        let levels: Vec<f32> = x.chunks(2400).map(rms).collect();
        levels.iter().fold(0.0f32, |m, v| m.max(*v))
            / levels.iter().fold(f32::MAX, |m, v| m.min(*v))
    };
    assert!(beats(&hear(0.3, 30.0)) > 1.3 * beats(&hear(0.3, 0.0)));
}

#[test]
fn an_ensemble_widens_a_pad_and_keeps_it_whole() {
    let mut pad = Pad::new(RATE, 4);
    pad.bright = 0.4;
    let mut ensemble = Ensemble::new(RATE);
    pad.note_on(57.0);
    let (l, r) = take2(3 * RATE as usize, || {
        let (l, r) = pad.run();
        let [l, r] = ensemble.run([l, r]);
        (l, r)
    });
    assert_finite(&l);
    assert_finite(&r);
    let (l, r) = (&l[RATE as usize..], &r[RATE as usize..]);
    // As correlated as a string machine's, which is neither one sound
    // twice nor two unrelated.
    let mut f = [0.7, 0.7].map(|q| Biquad::highpass(RATE, 150.0, q));
    let mut g = f;
    let hl: Vec<f32> = l
        .iter()
        .map(|v| f.iter_mut().fold(*v, |v, f| f.run(v)))
        .collect();
    let hr: Vec<f32> = r
        .iter()
        .map(|v| g.iter_mut().fold(*v, |v, f| f.run(v)))
        .collect();
    let dot: f32 = hl.iter().zip(&hr).map(|(a, b)| a * b).sum();
    let corr = dot
        / (hl.iter().map(|a| a * a).sum::<f32>() * hr.iter().map(|b| b * b).sum::<f32>()).sqrt();
    assert!((0.2..0.6).contains(&corr), "{corr}");
    // Any rate, any knob in range: numbers.
    for rate in [1.0, 0.0, f32::NAN, 768_000.0] {
        let mut e = Ensemble::new(rate);
        e.set(&[1.0, 1.0]);
        let (a, b) = take2(4096, || {
            let [a, b] = e.run([1.0, -1.0]);
            (a, b)
        });
        assert_finite(&a);
        assert_finite(&b);
    }
}

#[test]
fn a_supersaw_is_wide_above_and_one_below() {
    let mut s = Supersaw::pad(RATE, 3);
    s.note_on(45.0, 0.9);
    let (l, r) = take2(2 * RATE as usize, || s.run_stereo());
    let (l, r) = (&l[RATE as usize..], &r[RATE as usize..]);
    let wide = side_db(l, r, 200.0, false);
    assert!((-8.0..-2.0).contains(&wide), "{wide} dB");
    let low = side_db(l, r, 100.0, true);
    assert!(low < -15.0, "{low} dB");
    // The same seed starts alike; another starts its saws elsewhere.
    let start = |seed: u32| {
        let mut s = Supersaw::lead(RATE, seed);
        s.note_on(60.0, 0.8);
        take2(512, || s.run_stereo()).0
    };
    assert_eq!(start(5), start(5));
    assert_ne!(start(5), start(6));
}

#[test]
fn supersaw_does_not_panic_at_any_sample_rate() {
    for rate in [100.0, 20.0, 1.0, 0.0, -44_100.0, f32::NAN, 44_100.0] {
        let mut s = Supersaw::new(rate, 1, 0.01, 0.1, 0.8, 0.1);
        s.note_on(60.0, 0.8);
        for _ in 0..64 {
            let (l, r) = s.run_stereo();
            assert!(
                l.is_finite() && r.is_finite(),
                "non-finite output at rate {rate}"
            );
        }
        s.note_off();
        for _ in 0..64 {
            let (l, r) = s.run_stereo();
            assert!(
                l.is_finite() && r.is_finite(),
                "non-finite release at rate {rate}"
            );
        }
    }
}

#[test]
#[ignore]
fn supersaw_eight_voice_ten_second_timing() {
    let mut voices: Vec<Supersaw> = (0..8)
        .map(|i| {
            let mut s = Supersaw::lead(44_100.0, i);
            s.lfo_depth = 0.15;
            s.note_on(48.0 + (i as f32) * 3.0, 0.8);
            s
        })
        .collect();
    let total_samples = 44_100 * 10;
    let start = std::time::Instant::now();
    let mut acc = 0.0f32;
    for _ in 0..total_samples {
        for v in &mut voices {
            let (l, r) = v.run_stereo();
            acc += l + r;
        }
    }
    let elapsed = start.elapsed();
    println!(
        "supersaw 8 voices x 10s: {:.2} ms (acc={acc:.3})",
        elapsed.as_secs_f64() * 1000.0
    );
}

#[test]
fn a_harpsichord_and_a_pad_take_what_is_not_a_number_and_any_rate() {
    // A pad at a rate too low for its highest note still plays.
    let mut pad = Pad::new(1.0, 1);
    pad.set_envelope(0.01, 0.1, f32::NAN, 0.1);
    pad.note_on(60.0);
    assert!(take(64, || pad.run().0).iter().all(|v| v.is_finite()));
    // A knob or a note that is not a number leaves the next note whole.
    let mut harp = Harpsichord::new(RATE, 4);
    harp.octave = f32::NAN;
    harp.note_on(f32::NAN, 1.0);
    harp.note_on(60.0, f32::INFINITY);
    assert!(take(4800, || harp.run()).iter().all(|v| v.is_finite()));
    harp.octave = 0.5;
    harp.note_on(60.0, 1.0);
    let after = take(4800, || harp.run());
    assert!(after.iter().all(|v| v.is_finite()) && rms(&after) > 1e-3);
}

#[test]
fn a_choked_harpsichord_stops_without_its_jacks_knock() {
    let mut harp = Harpsichord::new(RATE, 5);
    harp.note_on(88.0, 0.8);
    let held = take(24_000, || harp.run());
    harp.choke();
    let tail = take(4800, || harp.run());
    let peak = |x: &[f32]| x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    // Nothing louder than the note was, and quiet within 50 ms.
    assert!(peak(&tail) <= peak(&held[21_600..]));
    assert!(peak(&tail[2400..]) < 0.05 * peak(&held[21_600..]));
    assert!(
        take(RATE as usize, || harp.run())
            .iter()
            .all(|v| v.abs() < 1e-3)
    );
}
