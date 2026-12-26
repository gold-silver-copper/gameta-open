//! The ready voices: "each plays one note at a time and says when it is
//! done".

use super::*;
use crate::measure::spectra;
use crate::*;

fn share_above(x: &[f32], freq: f32) -> f32 {
    super::share_above_at(x, RATE, freq)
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
fn a_pad_takes_what_is_not_a_number_and_any_rate() {
    // A pad at a rate too low for its highest note still plays.
    let mut pad = Pad::new(1.0, 1);
    pad.set_envelope(0.01, 0.1, f32::NAN, 0.1);
    pad.note_on(60.0);
    assert!(take(64, || pad.run().0).iter().all(|v| v.is_finite()));
}
