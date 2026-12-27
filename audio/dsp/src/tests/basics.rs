//! Oscillators, noise, shapers, panning, smoothing, the clock and `hz`.

use super::*;
use crate::osc::{blamp, blep, pulse, saw, sin_turns, square, triangle};
use crate::*;

/// Read a tone while slowing from twice speed to rest. Its phase should
/// follow the integral of the speed even between frames, without allocating.
#[test]
fn the_cubic_reader_follows_a_changing_speed() {
    for rate in RATES {
        let n = rate as usize;
        let reel = sine(rate, 1_000.0, n + 8);
        let before = assert_no_alloc::violation_count();
        assert_no_alloc::assert_no_alloc(|| {
            for i in 0..=n {
                let t = i as f64 / f64::from(rate);
                let pos = 3.0 + f64::from(rate) * t * (2.0 - t);
                let want = (TAU * 1_000.0 * pos / f64::from(rate)).sin() as f32;
                let heard = read::cubic(&reel, pos);
                assert!((heard - want).abs() < 5e-5, "at {rate} Hz, frame {pos}");
            }
        });
        assert_eq!(assert_no_alloc::violation_count(), before);
    }
}

#[test]
fn a_note_number_is_a_frequency() {
    assert!((hz(69.0) - 440.0).abs() < 1e-3);
    assert!((hz(60.0) - 261.626).abs() < 1e-2);
    let mut rand = Rand::new(1);
    for _ in 0..200 {
        let note = rand.in_(0.0, 127.0);
        // An octave doubles, a fraction bends upward.
        assert_near(hz(note + 12.0), 2.0 * hz(note), 1.0001);
        assert!(hz(note + 0.01) > hz(note));
    }
}

#[test]
fn the_cheap_sine_is_within_4e_6_of_the_real_one() {
    for i in -40_000..=40_000 {
        let t = i as f32 / 10_000.0;
        let real = (f64::from(t) * TAU).sin() as f32;
        assert!((sin_turns(t) - real).abs() < 4e-6, "at {t} turns");
    }
}

/// "The next sample at `freq` Hz, in -1..1", and a frequency that isn't a
/// number counts as 0: nothing a caller passes takes a wave out of range.
#[test]
fn every_wave_stays_in_range_whatever_the_frequency() {
    let mut rand = Rand::new(2);
    for wave in [
        Wave::Sine,
        Wave::Saw,
        Wave::Square,
        Wave::Triangle,
        Wave::Pulse(0.1),
        Wave::Pulse(0.9),
        Wave::Pulse(-3.0),
        Wave::Pulse(f32::NAN),
    ] {
        let mut osc = Osc::new(RATE, wave).at(rand.in_(-5.0, 5.0));
        let mut phase = Phase::default();
        for _ in 0..20_000 {
            let freq = rand.wild(-30_000.0, 30_000.0);
            let y = osc.next(freq);
            assert!(y.abs() <= 1.0 + 1e-4, "{wave:?} at {freq} Hz gave {y}");
            assert!((0.0..1.0).contains(&osc.phase()));
            phase.advance(RATE, freq);
            assert!((0.0..1.0).contains(&phase.turns()));
            for y in [
                phase.sine(),
                phase.saw(),
                phase.square(),
                phase.triangle(),
                phase.pulse(0.3),
            ] {
                assert!(y.abs() <= 1.0 + 1e-4, "a phase at {freq} Hz gave {y}");
            }
            assert!(phase.pulse_centred(rand.in_(0.0, 1.0)).abs() <= 2.0 + 1e-4);
        }
    }
}

/// The README's first promise: a block sounds the same at any rate. An
/// oscillator asked for a frequency plays that frequency.
#[test]
fn an_oscillator_plays_the_frequency_asked_at_every_rate() {
    for rate in RATES {
        for wave in [
            Wave::Sine,
            Wave::Saw,
            Wave::Square,
            Wave::Triangle,
            Wave::Pulse(0.3),
        ] {
            let mut osc = Osc::new(rate, wave);
            let x = take(rate as usize / 10, || osc.next(441.0));
            let found = loudest(&x, rate, 400.0, 480.0);
            assert!(
                (found - 441.0).abs() < 0.5,
                "{wave:?} at {rate}: {found} Hz"
            );
            assert!(tone(&x, rate, 441.0) > 0.3);
        }
    }
}

/// What "band-limited" buys: above half the rate a naive saw's harmonics
/// fold back down between the notes; the corrected one's mostly don't.
#[test]
fn the_corrected_waves_alias_less_than_naive_ones() {
    let freq = 5000.0;
    let n = 9600;
    // The 7th harmonic (35 kHz) folds to 13 kHz, the 11th (55 kHz) to 7 kHz.
    let folded = |x: &[f32]| tone(x, RATE, 13_000.0) + tone(x, RATE, 7000.0);
    let naive_saw: Vec<f32> = (0..n)
        .map(|i| 2.0 * (i as f32 * freq / RATE).fract() - 1.0)
        .collect();
    let mut osc = Osc::new(RATE, Wave::Saw);
    let clean = take(n, || osc.next(freq));
    assert!(folded(&clean) < 0.25 * folded(&naive_saw));
    let naive_square: Vec<f32> = naive_saw
        .iter()
        .map(|v| if *v < 0.0 { 1.0 } else { -1.0 })
        .collect();
    osc.wave = Wave::Square;
    let clean = take(n, || osc.next(freq));
    assert!(folded(&clean) < 0.25 * folded(&naive_square));
}

#[test]
fn the_waves_have_their_shapes() {
    let dt = 0.001;
    // Away from its corners each wave is the textbook one.
    for i in 1..20 {
        let t = i as f32 / 20.0;
        if (t - 0.5).abs() > 0.01 {
            assert!((saw(t, dt) - (2.0 * t - 1.0)).abs() < 1e-6);
            assert_eq!(square(t, dt), if t < 0.5 { 1.0 } else { -1.0 });
            assert_eq!(pulse(t, dt, 0.5), square(t, dt));
            assert!((triangle(t, dt) - (4.0 * (t - 0.5).abs() - 1.0)).abs() < 1e-6);
        }
        // The corrections are nothing away from the wrap.
        assert_eq!(blep(t, dt), 0.0);
        assert_eq!(blamp(t, dt), 0.0);
    }
    // A pulse is high for its width of the turn.
    let high = (0..1000)
        .filter(|i| pulse(*i as f32 / 1000.0, dt, 0.2) > 0.0)
        .count();
    assert!((199..=201).contains(&high), "{high}");
    // The corrections are continuous: they meet zero where they end.
    assert!(blep(dt * 0.999, dt).abs() < 1e-2 && blep(1.0 - dt * 0.999, dt).abs() < 1e-2);
    assert!(blamp(dt * 0.999, dt).abs() < 1e-6 && blamp(1.0 - dt * 0.999, dt).abs() < 1e-6);
}

#[test]
fn one_phase_reads_as_every_wave_and_runs_both_ways() {
    let mut phase = Phase::default();
    assert_eq!(phase.turns(), 0.0);
    let mut osc = Osc::new(RATE, Wave::Saw);
    for _ in 0..500 {
        // The oscillator gives the phase before the step: one behind.
        let (t, dt) = osc.advance(1234.0);
        assert!((phase.turns() - t).abs() < 1e-6);
        phase.advance(RATE, 1234.0);
        assert_eq!(phase.saw(), saw(phase.turns(), dt));
        assert_eq!(phase.sine(), sin_turns(phase.turns()));
        assert_eq!(phase.square(), square(phase.turns(), dt));
        assert_eq!(phase.triangle(), triangle(phase.turns(), dt));
        assert_eq!(phase.pulse(0.25), pulse(phase.turns(), dt, 0.25));
    }
    // Forwards then backwards by as much comes home.
    let (mut phase, mut osc) = (Phase::default(), Osc::new(RATE, Wave::Sine).at(0.25));
    assert_eq!(osc.phase(), 0.25);
    assert_eq!(Osc::new(RATE, Wave::Sine).at(-0.75).phase(), 0.25);
    for freq in [700.0, -700.0] {
        for _ in 0..100 {
            phase.advance(RATE, freq);
            osc.advance(freq);
        }
    }
    assert!(phase.turns().min(1.0 - phase.turns()) < 1e-4);
    assert!((osc.phase() - 0.25).abs() < 1e-4);
    // A width change doesn't move a centred pulse off centre.
    for width in [0.1, 0.5, 0.8] {
        let mut phase = Phase::default();
        let x = take(4800, || {
            phase.advance(RATE, 100.0);
            phase.pulse_centred(width)
        });
        assert!(mean(&x).abs() < 0.01, "width {width}: mean {}", mean(&x));
    }
}

#[test]
fn noise_repeats_for_a_seed_and_has_its_colour() {
    let n = 1 << 16;
    // The same seed is the same noise; another seed is other noise; seed 0 works.
    for seed in [0, 1, 76, 77, u32::MAX] {
        let (mut a, mut b, mut other) =
            (White::new(seed), White::new(seed), White::new(seed ^ 0x55));
        let (xa, xb, xo) = (
            take(n, || a.sample()),
            take(n, || b.sample()),
            take(n, || other.sample()),
        );
        assert!(xa == xb && xa != xo);
        // The state is the seed with its lowest bit set (never zero), so an
        // even seed is the odd one after it; the odd seed after that is
        // other noise.
        let (mut odd, mut next) = (White::new(seed | 1), White::new((seed | 1).wrapping_add(2)));
        assert!(xa == take(n, || odd.sample()) && xa != take(n, || next.sample()));
        assert!(peak(&xa) <= 1.0);
        // Uniform in -1..1: no offset, a third of full power.
        assert!(mean(&xa).abs() < 0.02, "seed {seed}: mean {}", mean(&xa));
        assert_near(rms(&xa), 1.0 / 3f32.sqrt(), 1.03);
    }
    let (mut a, mut b) = (Pink::new(5), Pink::new(5));
    assert_eq!(take(1000, || a.sample()), take(1000, || b.sample()));
    // The colour: the power in a band as wide as its pitch (a constant-Q
    // band), four octaves apart. White gains 3 dB an octave, pink is level.
    let tilt = |x: &[f32]| {
        let band = |freq: f32| {
            let mut f = Biquad::bandpass(RATE, freq, 2.0);
            let y: Vec<f32> = x.iter().map(|v| f.run(*v)).collect();
            rms(&y)
        };
        20.0 * (band(4000.0) / band(250.0)).log10()
    };
    let (mut white, mut pink) = (White::new(9), Pink::new(9));
    let (white, pink) = (
        take(4 * n, || white.sample()),
        take(4 * n, || pink.sample()),
    );
    assert!(
        (tilt(&white) - 12.0).abs() < 1.5,
        "white tilts {} dB",
        tilt(&white)
    );
    assert!(tilt(&pink).abs() < 1.5, "pink tilts {} dB", tilt(&pink));
    // Pink is roughly -1..1.
    assert!(peak(&pink) < 1.5 && rms(&pink) > 0.05);
}

#[test]
fn the_shapers_keep_their_curves() {
    let mut last = (-10.0, soft(-10.0));
    for i in -1000..=1000 {
        let x = i as f32 / 100.0;
        // soft: odd, within ±1, never falling, flat past ±3.
        assert_eq!(soft(-x), -soft(x));
        assert!(soft(x).abs() <= 1.000_001);
        assert_eq!(soft(x.abs().max(3.0)), 1.0);
        assert!(soft(x) >= last.1 - 1e-6, "at {x} after {}", last.0);
        last = (x, soft(x));
        // fold: the input itself in -1..1, within ±1 beyond, repeating every 4.
        if x.abs() <= 1.0 {
            assert!((fold(x) - x).abs() < 1e-6);
        }
        assert!(fold(x).abs() <= 1.0);
        assert!((fold(x) - fold(x + 4.0)).abs() < 1e-4);
    }
    // Near unity for small inputs.
    assert_near(soft(0.01), 0.01, 1.001);
    // What isn't a number is silence.
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(fold(bad), 0.0);
    }
    assert_eq!(soft(f32::INFINITY), 1.0);
    assert_eq!(soft(f32::NEG_INFINITY), -1.0);
}

#[test]
fn panning_keeps_the_loudness() {
    assert_eq!(equal_power(-1.0).0, 1.0);
    assert!(equal_power(-1.0).1.abs() < 1e-6 && equal_power(1.0).0.abs() < 1e-6);
    assert!((equal_power(0.0).0 - equal_power(0.0).1).abs() < 1e-6);
    assert_eq!(equal_power(-7.0), equal_power(-1.0));
    assert_eq!(equal_power(7.0), equal_power(1.0));
    let mut last = equal_power(-1.0);
    for i in -99..=100 {
        let (l, r) = equal_power(i as f32 / 100.0);
        assert!((l * l + r * r - 1.0).abs() < 1e-5);
        assert!(l <= last.0 && r >= last.1);
        last = (l, r);
    }
}

#[test]
fn a_smoother_glides_and_never_passes_its_target() {
    assert_eq!(lerp(2.0, 6.0, 0.0), 2.0);
    assert_eq!(lerp(2.0, 6.0, 1.0), 6.0);
    assert_eq!(lerp(2.0, 6.0, 0.25), 3.0);
    for rate in RATES {
        // About 63% of the way in its time, at any rate.
        let mut s = Smoother::new(rate, 0.05, 0.0);
        assert_eq!(s.value(), 0.0);
        let x = take((0.05 * rate) as usize, || s.next(1.0));
        assert!(x.windows(2).all(|w| w[1] > w[0] && w[1] < 1.0));
        assert!((s.value() - 0.632).abs() < 0.005, "{} at {rate}", s.value());
        assert_eq!(s.value(), x[x.len() - 1]);
        s.set(-3.0);
        assert_eq!(s.value(), -3.0);
        // A time of nothing, less, or not a number is a fast glide, not a
        // division by zero.
        for seconds in [0.0, -1.0, f32::NAN] {
            assert!(coef(rate, seconds) > 0.5 && coef(rate, seconds) <= 1.0);
        }
        assert!(coef(rate, 0.1) > 0.0 && coef(rate, 0.1) < coef(rate, 0.01));
    }
}

/// "Never a panic on the audio thread": blocks built at rates and sizes
/// that make no sense still run.
#[test]
fn blocks_built_from_nonsense_still_run() {
    for rate in [0.0, 0.5, 10.0, -48_000.0, f32::NAN] {
        let mut osc = Osc::new(rate, Wave::Square);
        let mut string = KsString::new(rate, 100.0, 220.0, 1.0, 0.5, 1);
        string.tune(f32::NAN, 1.0);
        string.pulse(1.0, 0.13, 1.0);
        let mut limiter = Limiter::new(rate);
        limiter.set(&[-6.02, 0.1]);
        let mut guitar = Guitar::for_node(rate, GuitarPatch::RHYTHM, 40.0, 1, 8);
        guitar.start(1, Touch::Picked, (110.0, 1.0), 100, false, 0);
        for _ in 0..200 {
            osc.next(220.0);
            string.run(0.0);
            assert!(Biquad::lowpass(rate, 1000.0, 0.7).run(1.0).is_finite());
            assert!(Biquad::k_weighting(rate).run(1.0).is_finite());
            assert!(Svf::new(rate, 1000.0, 0.7).outputs(1.0).low.is_finite());
            assert!(OnePole::new(rate, 1000.0).run(1.0).is_finite());
            assert!(limiter.run([2.0, -2.0])[0].abs() <= 0.5);
            guitar.run_takes();
        }
    }
    // An oscillator recovers once its frequency is a number again.
    let mut osc = Osc::new(RATE, Wave::Square);
    osc.next(f32::NAN);
    osc.next(f32::INFINITY);
    let x = take(480, || osc.next(220.0));
    assert!(peak(&x) == 1.0 && x.iter().filter(|v| v.abs() == 1.0).count() > 400);
}

#[test]
fn one_pole_finite_on_invalid_rate_and_any_corner_in_range() {
    for rate in [0.0, -44_100.0, f32::NAN, f32::INFINITY, 44_100.0] {
        for freq in [0.0, 10.0, 1_000.0, 24_000.0] {
            let mut f = OnePole::new(rate, freq);
            for _ in 0..200 {
                let y = f.run(1.0);
                assert!(
                    y.is_finite() && y.abs() <= 2.0,
                    "rate={rate} freq={freq} y={y}"
                );
            }
        }
    }
}

#[test]
fn white_from_state_preserves_even_seeds_and_avoids_zero() {
    let mut zero = White::from_state(0);
    let mut one = White::from_state(1);
    for _ in 0..8 {
        assert_eq!(zero.sample().to_bits(), one.sample().to_bits());
    }
    let mut even = White::from_state(0x1234_5678);
    let mut odd = White::new(0x1234_5678);
    let got = [
        even.sample().to_bits(),
        even.sample().to_bits(),
        even.sample().to_bits(),
        even.sample().to_bits(),
    ];
    assert_eq!(got, [0x3d73_0b60, 0xbf55_49b7, 0xbedf_7c2c, 0x3c59_d680]);
    assert_ne!(got[0], odd.sample().to_bits());
}

#[test]
fn brown_noise_is_deterministic_finite_and_bass_heavy() {
    for rate in RATES {
        let mut a = Brown::new(rate, 42);
        let mut b = Brown::new(rate, 42);
        let xa = take(rate as usize / 2, || a.sample());
        let xb = take(rate as usize / 2, || b.sample());
        assert_finite(&xa);
        assert_eq!(xa, xb);
        assert!(rms(&xa) > 0.1);
        // Brown noise rolls off faster than white: centroid stays well below 1 kHz.
        let (cent, _) = spectrum(&xa, rate, 2_000.0);
        assert!(cent < 1_000.0, "rate {rate}: centroid {cent} Hz");
    }
}

#[test]
fn fm_pair_produces_carrier_and_sidebands_at_every_rate() {
    for rate in RATES {
        let mut pure = FmPair::new(rate, 2.0);
        let x = take(rate as usize / 10, || pure.next(440.0, 0.0));
        assert_finite(&x);
        assert!((loudest(&x, rate, 400.0, 480.0) - 440.0).abs() < 1.0);
        assert!(tone(&x, rate, 1320.0) < 0.02);

        let mut fm = FmPair::new(rate, 2.0);
        fm.feedback = 0.2;
        let y = take(rate as usize / 10, || fm.next(440.0, 0.5));
        assert_finite(&y);
        // Carrier 440 Hz modulated by 880 Hz creates sideband at 1320 Hz.
        assert!(tone(&y, rate, 1320.0) > 0.05);
    }
}
