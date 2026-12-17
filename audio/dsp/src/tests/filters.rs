//! Filters and delay lines.

use super::*;
use crate::*;

type Make = fn(f32, f32, f32, f32) -> Biquad;
const KINDS: [(&str, Make); 8] = [
    ("lowpass", |r, f, q, _| Biquad::lowpass(r, f, q)),
    ("highpass", |r, f, q, _| Biquad::highpass(r, f, q)),
    ("bandpass", |r, f, q, _| Biquad::bandpass(r, f, q)),
    ("notch", |r, f, q, _| Biquad::notch(r, f, q)),
    ("allpass", |r, f, q, _| Biquad::allpass(r, f, q)),
    ("peak", Biquad::peak),
    ("lowshelf", Biquad::lowshelf),
    ("highshelf", Biquad::highshelf),
];

/// How much of a sine at `freq` (a multiple of 10 Hz) comes out of `f`,
/// once it has settled.
fn passes(rate: f32, freq: f32, mut f: impl FnMut(f32) -> f32) -> f32 {
    let n = (rate / 10.0) as usize;
    let y: Vec<f32> = sine(rate, freq, 3 * n).into_iter().map(&mut f).collect();
    tone(&y[2 * n..], rate, freq)
}

/// `gain_at` is "computed, not measured": here it is measured, for every
/// mode at every rate.
#[test]
fn a_biquad_passes_what_gain_at_says() {
    let mut rand = Rand::new(6);
    for rate in RATES {
        for (name, make) in KINDS {
            for _ in 0..3 {
                let centre = (rand.in_(20.0, 600.0)).round() * 10.0;
                let (q, db) = (rand.in_(0.4, 4.0), rand.in_(-12.0, 12.0));
                let filter = make(rate, centre, q, db);
                for probe in [centre / 2.0, centre, centre * 2.0] {
                    let probe = (probe / 10.0).round() * 10.0;
                    let mut f = filter;
                    let (measured, computed) =
                        (passes(rate, probe, |x| f.run(x)), filter.gain_at(probe));
                    assert!(
                        (measured - computed).abs() < 0.01 + 0.01 * computed,
                        "{name} at {centre} Hz, q {q}, {db} dB, rate {rate}: {probe} Hz passes {measured}, not {computed}"
                    );
                }
            }
        }
    }
}

#[test]
fn each_biquad_mode_does_what_its_name_says() {
    let db = |x: f32| 10f32.powf(x / 20.0);
    for rate in RATES {
        let gain = |f: Biquad, freq: f32| f.gain_at(freq);
        let (low, mid, high) = (20.0, 1000.0, 20_000.0);
        let lowpass = Biquad::lowpass(rate, mid, 2.0);
        assert_near(gain(lowpass, low), 1.0, 1.01);
        assert_near(gain(lowpass, mid), 2.0, 1.01);
        assert!(gain(lowpass, high) < 0.01);
        let highpass = Biquad::highpass(rate, mid, 2.0);
        assert!(gain(highpass, low) < 0.01);
        assert_near(gain(highpass, mid), 2.0, 1.01);
        assert_near(gain(highpass, high), 1.0, 1.01);
        let bandpass = Biquad::bandpass(rate, mid, 3.0);
        assert_near(gain(bandpass, mid), 1.0, 1.001);
        assert!(gain(bandpass, mid / 2.0) < 0.5 && gain(bandpass, mid * 2.0) < 0.5);
        let notch = Biquad::notch(rate, mid, 3.0);
        assert!(gain(notch, mid) < 1e-3);
        assert_near(gain(notch, low), 1.0, 1.01);
        assert_near(gain(notch, high), 1.0, 1.01);
        let allpass = Biquad::allpass(rate, mid, 3.0);
        let identity = Biquad::default();
        for freq in [low, 300.0, mid, 5000.0, high] {
            assert_near(gain(allpass, freq), 1.0, 1.0001);
            assert_eq!(gain(identity, freq), 1.0);
        }
        for boost in [-12.0, -3.0, 6.0] {
            let peak = Biquad::peak(rate, mid, 1.0, boost);
            assert_near(gain(peak, mid), db(boost), 1.001);
            assert_near(gain(peak, low), 1.0, 1.02);
            assert_near(gain(peak, high), 1.0, 1.02);
            let shelf = Biquad::lowshelf(rate, mid, 0.7, boost);
            assert_near(gain(shelf, low), db(boost), 1.02);
            assert_near(gain(shelf, high), 1.0, 1.02);
            let shelf = Biquad::highshelf(rate, mid, 0.7, boost);
            assert_near(gain(shelf, low), 1.0, 1.02);
            assert_near(gain(shelf, high), db(boost), 1.02);
        }
    }
    // The default passes sound through unchanged.
    let mut f = Biquad::identity();
    let mut noise = White::new(1);
    assert!((0..1000).all(|_| {
        let x = noise.sample();
        f.run(x) == x
    }));
}

/// "The frequency is clamped to 10 Hz..0.45 × `rate` and `q` to at least
/// 0.05": whatever is asked, the filter is one of those, and stable.
#[test]
fn a_biquad_asked_for_anything_is_a_stable_filter() {
    let same = |a: Biquad, b: Biquad| {
        [50.0, 700.0, 9000.0]
            .iter()
            .all(|f| a.gain_at(*f) == b.gain_at(*f))
    };
    for (name, make) in KINDS {
        for low in [0.0, -500.0, 3.0, f32::NAN, f32::NEG_INFINITY] {
            assert!(
                same(make(RATE, low, 1.0, 6.0), make(RATE, 10.0, 1.0, 6.0)),
                "{name} at {low} Hz"
            );
        }
        for high in [23_000.0, 1e9, f32::INFINITY] {
            assert!(
                same(
                    make(RATE, high, 1.0, 6.0),
                    make(RATE, 0.45 * RATE, 1.0, 6.0)
                ),
                "{name} at {high} Hz"
            );
        }
        for q in [0.0, -2.0, 0.01, f32::NAN] {
            assert!(
                same(make(RATE, 500.0, q, 6.0), make(RATE, 500.0, 0.05, 6.0)),
                "{name} with q {q}"
            );
        }
    }
    let mut rand = Rand::new(7);
    for (name, make) in KINDS {
        for _ in 0..12 {
            let (freq, q, db) = (
                rand.wild(10.0, 20_000.0),
                rand.wild(0.05, 8.0).min(8.0),
                rand.in_(-18.0, 18.0),
            );
            let mut f = make(RATE, freq, q, db);
            let mut noise = White::new(3);
            let loud = take(4000, || f.run(noise.sample()));
            // Bounded while fed, and what rings afterwards dies away.
            assert_finite(&loud);
            assert!(
                peak(&loud) < 100.0,
                "{name} at {freq} Hz, q {q}, {db} dB: {}",
                peak(&loud)
            );
            let ring = take(120_000, || f.run(0.0));
            assert!(
                peak(&ring[119_000..]) < 1e-3,
                "{name} at {freq} Hz, q {q}, {db} dB rings on"
            );
        }
    }
}

#[test]
fn retuning_a_filter_keeps_what_it_rings_with() {
    let x = sine(RATE, 300.0, 4000);
    let to = Biquad::lowpass(RATE, 2000.0, 0.7);
    let mut swept = Biquad::lowpass(RATE, 400.0, 0.7);
    let mut pole = OnePole::new(RATE, 400.0);
    // Retuned while its output is far from zero,
    let mut at = 0;
    let mut last = (0.0, 0.0);
    while at < 1000 || last.0 < 0.5 {
        last = (swept.run(x[at]), pole.run(x[at]));
        at += 1;
    }
    swept.set(&[2000.0, 0.7, 0.0]);
    pole.set(&[2000.0]);
    // it is the new filter from here on,
    assert_eq!(swept.gain_at(3000.0), to.gain_at(3000.0));
    // and its next sample goes on from the last: no click, where the new
    // filter started from nothing would jump.
    let next = (swept.run(x[at]), pole.run(x[at]));
    assert!((next.0 - last.0).abs() < 0.1 && (next.1 - last.1).abs() < 0.1);
    let (mut fresh, mut fresh_pole) = (to, OnePole::new(RATE, 2000.0));
    assert!(
        (fresh.run(x[at]) - last.0).abs() > 0.3 && (fresh_pole.run(x[at]) - last.1).abs() > 0.2
    );
    let after: Vec<f32> = x[at + 1..].iter().map(|v| swept.run(*v)).collect();
    assert!(tone(&after[400..2000], RATE, 300.0) > 0.95);
}

#[test]
fn a_one_pole_splits_a_sound_into_lows_and_the_rest() {
    for rate in RATES {
        let (mut a, mut b) = (OnePole::new(rate, 300.0), OnePole::new(rate, 300.0));
        let mut noise = White::new(2);
        for _ in 0..1000 {
            let x = noise.sample();
            assert!((a.run(x) + b.high(x) - x).abs() < 1e-6);
        }
        // A steady level passes the low side whole; the corner is 3 dB down.
        let mut f = OnePole::new(rate, 300.0);
        assert!((take(rate as usize, || f.run(0.5))[rate as usize - 1] - 0.5).abs() < 1e-4);
        let mut f = OnePole::new(rate, 300.0);
        assert_near(passes(rate, 300.0, |x| f.run(x)), 0.5f32.sqrt(), 1.03);
        let mut f = OnePole::new(rate, 300.0);
        assert!(passes(rate, 30.0, |x| f.run(x)) > 0.98);
        let mut f = OnePole::new(rate, 300.0);
        assert!(passes(rate, 30.0, |x| f.high(x)) < 0.12);
        let mut f = OnePole::new(rate, 300.0);
        assert!(passes(rate, 6000.0, |x| f.high(x)) > 0.9);
    }
}

#[test]
fn a_state_variable_filter_gives_every_mode_at_once() {
    for rate in RATES {
        for (freq, q) in [(200.0, 0.7), (1000.0, 4.0), (15_000.0, 2.0)] {
            // At the cutoff the band, the low and the high all ring `q`
            // times; in tune up to near the top of the band.
            for mode in 0..6 {
                let mut f = Svf::new(rate, freq, q);
                let at = |probe: f32, f: &mut Svf| {
                    passes(rate, probe, |x| {
                        let out = f.outputs(x);
                        [out.low, out.band, out.high, out.notch, out.peak, out.all][mode]
                    })
                };
                let (below, on, above) = (
                    at(freq / 10.0, &mut f),
                    at(freq, &mut f),
                    at((freq * 10.0).min(0.45 * rate).max(freq), &mut f),
                );
                // (well below the cutoff, at it): what should pass, or at most.
                let (far, here) = match mode {
                    0 => (Ok(1.0), Ok(q)),
                    1 => (Err(0.2 * q.max(1.0)), Ok(q)),
                    2 => (Err(0.02), Ok(q)),
                    3 => (Ok(1.0), Err(0.02)),
                    4 => (Ok(1.0), Ok(2.0 * q)),
                    _ => (Ok(1.0), Ok(1.0)),
                };
                for (got, want) in [(below, far), (on, here)] {
                    match want {
                        Ok(gain) => assert_near(got, gain, 1.03),
                        Err(most) => assert!(got < most, "mode {mode} at {freq} Hz, q {q}: {got}"),
                    }
                }
                if mode == 5 {
                    assert_near(above, 1.0, 1.03);
                }
            }
        }
    }
    // The six outputs are sums of three, sample by sample; setting it as it
    // runs is setting it first.
    let (mut a, mut b) = (Svf::new(RATE, 500.0, 1.0), Svf::new(RATE, 500.0, 1.0));
    let (mut noise, mut rand) = (White::new(4), Rand::new(8));
    for _ in 0..2000 {
        let (x, freq, q) = (noise.sample(), rand.in_(50.0, 5000.0), rand.in_(0.5, 5.0));
        a.set(&[freq, q]);
        let out = a.outputs(x);
        b.set(&[freq, q]);
        let same = b.outputs(x);
        assert_eq!(
            (out.low, out.band, out.high),
            (same.low, same.band, same.high)
        );
        assert_eq!(out.notch, out.low + out.high);
        assert_eq!(out.peak, out.low - out.high);
        assert!((out.low + out.high + out.band / q - x).abs() < 1e-3);
    }
}

/// "Its cutoff and resonance can change every sample": moved anywhere a
/// caller might, every sample, under full-scale noise, it stays bounded.
#[test]
fn a_state_variable_filter_swept_every_sample_stays_bounded() {
    let (mut noise, mut rand) = (White::new(5), Rand::new(9));
    let mut f = Svf::default();
    for i in 0..200_000 {
        let (freq, q) = (rand.wild(20.0, 20_000.0), rand.wild(0.3, 10.0).min(10.0));
        f.track(&[freq, q]);
        let out = f.outputs(noise.sample());
        for y in [out.low, out.band, out.high, out.notch, out.peak, out.all] {
            assert!(y.abs() < 1000.0, "sample {i}: {y} at {freq} Hz, q {q}");
        }
    }
}

/// A tone's gain through `f` at `freq` Hz, small enough that nothing in it
/// saturates: steady-state amplitude out over in.
fn small_gain(mut f: impl FnMut(f32) -> f32, freq: f32) -> f32 {
    let x = sine(RATE, freq, 48_000);
    let y: Vec<f32> = x.iter().map(|v| f(0.01 * v)).collect();
    tone(&y[24_000..], RATE, freq) / 0.01
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-12).log10()
}

/// Both ladders resonate at their cutoff (at a resonance of 0.8, 6 dB and
/// more over their passband an octave and more under it), are low-passes
/// (two octaves over the cutoff far under it), saturate instead of
/// clipping (driven ten times harder, the sound is far less than ten
/// times louder, and at full resonance bounded), and ring by themselves from
/// a resonance of 0.95 up while at 0.5 they fall silent.
#[test]
fn the_ladders_resonate_saturate_and_ring_by_themselves() {
    let ladder = |res: f32| {
        let mut f = Ladder::new(RATE, 1000.0, res);
        move |x| f.run(x)
    };
    let diode = |res: f32| {
        let mut f = DiodeLadder::new(RATE, 1000.0, res);
        move |x| f.run(x)
    };
    for (name, peak_db, pass, over) in [
        (
            "ladder",
            db(small_gain(ladder(0.8), 1000.0) / small_gain(ladder(0.8), 100.0)),
            small_gain(ladder(0.0), 100.0),
            small_gain(ladder(0.0), 4000.0),
        ),
        (
            "diode",
            db(small_gain(diode(0.8), 1000.0) / small_gain(diode(0.8), 50.0)),
            small_gain(diode(0.0), 50.0),
            small_gain(diode(0.0), 4000.0),
        ),
    ] {
        assert!(peak_db >= 6.0, "{name}: its peak is {peak_db} dB");
        assert!((pass - 1.0).abs() < 0.1, "{name}: passes {pass}");
        assert!(db(over / pass) < -20.0, "{name}: {over} two octaves over");
    }
    // Driven: ten times the drive is far less than ten times the sound,
    // at full resonance, and nothing runs away.
    let x = sine(RATE, 220.0, 48_000);
    let driven = |drive: f32, res: f32, diode_ladder: bool| {
        let (mut l, mut d) = (
            Ladder::new(RATE, 800.0, res),
            DiodeLadder::new(RATE, 800.0, res),
        );
        l.set(&[800.0, res, drive]);
        d.set(&[800.0, res, drive]);
        let y: Vec<f32> = x
            .iter()
            .map(|v| {
                if diode_ladder {
                    d.run(0.5 * v)
                } else {
                    l.run(0.5 * v)
                }
            })
            .collect();
        assert_finite(&y);
        assert!(peak(&y) < 4.0, "{drive}: peak {}", peak(&y));
        rms(&y[24_000..])
    };
    for diode_ladder in [false, true] {
        // (Bounded at full resonance; squeezed at half of it, where the
        // ringing does not stand in for the sound.)
        driven(10.0, 1.0, diode_ladder);
        let squeezed = driven(10.0, 0.5, diode_ladder) / driven(1.0, 0.5, diode_ladder);
        assert!(
            squeezed < 8.0,
            "{diode_ladder}: ten times the drive is {squeezed} times"
        );
    }
    // An impulse, then silence: at 0.95 and over it rings on a second
    // later; at 0.5 it has died away.
    for diode_ladder in [false, true] {
        let ring = |res: f32| {
            let (mut l, mut d) = (
                Ladder::new(RATE, 600.0, res),
                DiodeLadder::new(RATE, 600.0, res),
            );
            let y: Vec<f32> = (0..48_000)
                .map(|i| {
                    let x = if i == 0 { 1.0 } else { 0.0 };
                    if diode_ladder { d.run(x) } else { l.run(x) }
                })
                .collect();
            rms(&y[43_200..])
        };
        assert!(ring(0.97) > 0.02, "{diode_ladder}: {}", ring(0.97));
        assert!(ring(0.5) < 1e-5, "{diode_ladder}: {}", ring(0.5));
    }
}

/// Whatever their cutoff, resonance and drive in their ranges (the ends
/// too, a cutoff moved every sample) and whatever finite input, the ladders
/// give numbers, and bounded ones.
#[test]
fn the_ladders_never_give_what_is_no_number() {
    let cutoffs = [5.0, 20.0, 1_000.0, 20_000.0, 24_000.0];
    let resonances = [0.0, 0.5, 1.0];
    let drives = [0.1, 1.0, 10.0, 20.0];
    let inputs = [0.0, 1.0, -1.0, 1e6, -1e30];
    let mut noise = White::new(9);
    let mut l = Ladder::new(RATE, 1000.0, 0.5);
    let mut d = DiodeLadder::new(RATE, 1000.0, 0.5);
    for (i, ((c, r), dr)) in cutoffs
        .iter()
        .cycle()
        .zip(resonances.iter().cycle())
        .zip(drives.iter().cycle())
        .take(300)
        .enumerate()
    {
        l.set(&[*c, *r, *dr]);
        d.set(&[*c, *r, *dr]);
        for k in 0..200 {
            let x = match k % 9 {
                0..=6 => inputs[(k + i) % inputs.len()],
                _ => 100.0 * noise.sample(),
            };
            // (A cutoff swept every sample too.)
            l.track(&[20.0 + 18_000.0 * (k as f32 / 200.0), *r]);
            let (a, b) = (l.run(x), d.run(x));
            assert!(a.is_finite() && b.is_finite(), "{c} {r} {dr} {x}: {a} {b}");
            assert!(
                a.abs() < 50.0 && b.abs() < 50.0,
                "{c} {r} {dr} {x}: {a} {b}"
            );
        }
    }
}

/// An acid accent: the same note through the same diode ladder, played
/// with an accent, lifts what lies between 1 and 4 kHz by 8 to 14 dB over
/// its first fifth of a second; a slid note glides there instead of
/// jumping, and does not start the envelope again.
#[test]
fn an_acid_accent_lifts_the_upper_middle_and_a_slide_glides() {
    let band = |accent: bool| {
        let mut acid = Acid::new(RATE);
        let mut filter = DiodeLadder::new(RATE, 300.0, 0.6);
        let mut osc = Osc::new(RATE, Wave::Saw);
        acid.note(110.0, accent, false);
        let y: Vec<f32> = (0..(0.2 * RATE) as usize)
            .map(|_| {
                let step = acid.next(300.0, 0.5);
                filter.track(&[step.cutoff, 0.6]);
                step.gain * filter.run(0.5 * osc.next(step.hz))
            })
            .collect();
        crate::measure::band_power(&y, RATE, 1024, 256, &[(1000.0, 4000.0)])[0]
    };
    let lift = 10.0 * (band(true) / band(false)).log10();
    assert!(
        (8.0..=14.0).contains(&lift),
        "an accent lifts 1-4 kHz {lift} dB"
    );
    let mut acid = Acid::new(RATE);
    acid.note(110.0, false, false);
    let start = acid.next(300.0, 0.5);
    for _ in 0..2400 {
        acid.next(300.0, 0.5);
    }
    let before = acid.next(300.0, 0.5);
    acid.note(220.0, false, true);
    let glide = acid.next(300.0, 0.5);
    assert!(glide.hz > 110.0 && glide.hz < 115.0, "{}", glide.hz);
    assert!(glide.cutoff <= before.cutoff && before.cutoff < start.cutoff);
    for _ in 0..24_000 {
        acid.next(300.0, 0.5);
    }
    assert_near(acid.next(300.0, 0.5).hz, 220.0, 1.001);
}

/// The antiderivative shapers pass quiet sound as it is, keep loud sound
/// inside their range, give numbers for what is none, and alias far less
/// than the same curves read sample by sample: a 5 kHz tone driven hard
/// folds its 9th harmonic (45 kHz) back to 3 kHz at 48 kHz, which is
/// at least 10 dB lower through them.
#[test]
fn the_antiderivative_shapers_pass_quiet_sound_and_alias_less() {
    let quiet = sine(RATE, 440.0, 4800);
    let (mut t, mut c) = (AdaaTanh::default(), AdaaSoftClip::default());
    let (yt, yc): (Vec<f32>, Vec<f32>) = quiet
        .iter()
        .map(|v| (t.run(0.01 * v), c.run(0.01 * v)))
        .unzip();
    assert_near(tone(&yt, RATE, 440.0), 0.01, 1.01);
    assert_near(tone(&yc, RATE, 440.0), 0.01, 1.01);
    let loud = sine(RATE, 5000.0, 48_000);
    let (mut t, mut c) = (AdaaTanh::default(), AdaaSoftClip::default());
    let (yt, yc): (Vec<f32>, Vec<f32>) = loud
        .iter()
        .map(|v| (t.run(8.0 * v), c.run(8.0 * v)))
        .unzip();
    assert!(peak(&yt) <= 1.0 && peak(&yc) <= 1.0);
    let naive_t: Vec<f32> = loud.iter().map(|v| (8.0 * v).tanh()).collect();
    let alias = |y: &[f32]| tone(y, RATE, 3000.0) / tone(y, RATE, 5000.0);
    assert!(
        db(alias(&yt) / alias(&naive_t)) < -10.0,
        "{} {}",
        alias(&yt),
        alias(&naive_t)
    );
    let naive_c: Vec<f32> = loud
        .iter()
        .map(|v| {
            let a = (8.0 * v).abs().min(1.5);
            let bent = if a <= 0.5 {
                a
            } else {
                a - 0.5 * (a - 0.5) * (a - 0.5)
            };
            bent.copysign(*v)
        })
        .collect();
    assert!(
        db(alias(&yc) / alias(&naive_c)) < -10.0,
        "{} {}",
        alias(&yc),
        alias(&naive_c)
    );
    // A held input (the curve read at its middle), and one far past the
    // ends of the curve.
    for x in [0.3, 0.3, 0.3, 1e30, -1e30] {
        let (a, b) = (t.run(x), c.run(x));
        assert!(a.is_finite() && b.is_finite() && a.abs() <= 1.0 && b.abs() <= 1.0);
    }
    t.run(0.3);
    assert_near(t.run(0.3), 0.3f32.tanh(), 1.0001);
}

/// The side of `l` and `r` against their middle in a band, dB: both
/// through four `make`s (an eighth-order filter at `freq`).
fn side_to_mid(l: &[f32], r: &[f32], make: fn(f32, f32, f32) -> Biquad, freq: f32) -> f32 {
    let band = |x: Vec<f32>| {
        let mut fs =
            [0.509_795_6, 0.601_344_9, 0.899_976_2, 2.562_915_5].map(|q| make(RATE, freq, q));
        let y: Vec<f32> = x
            .iter()
            .map(|v| fs.iter_mut().fold(*v, |v, f| f.run(v)))
            .collect();
        rms(&y[12_000..])
    };
    let mid: Vec<f32> = l.iter().zip(r).map(|(a, b)| 0.5 * (a + b)).collect();
    let side: Vec<f32> = l.iter().zip(r).map(|(a, b)| 0.5 * (a - b)).collect();
    db(band(side) / band(mid))
}

/// A unison of seven saws on a low note is wide above 150 Hz (its side
/// 3 to 8 dB under its middle there) and mono under 120 Hz (its side more
/// than 25 dB under); its voices start at phases of their own drawn from
/// the seed, so no seed's attack cancels (its first 30 ms within 6 dB of
/// how loud it then is); the same seed is the same sound, another seed
/// another.
#[test]
fn a_unison_is_wide_above_mono_below_and_never_cancels_at_its_start() {
    let run = |seed: u32, voices: usize, n: usize| {
        let mut u = Unison::new(RATE, Wave::Saw, voices, seed);
        take2(n, || u.next(55.0))
    };
    for voices in [3, 7] {
        let (l, r) = run(1, voices, 3 * 48_000);
        assert_finite(&l);
        assert!(peak(&l) < 2.5 && peak(&r) < 2.5);
        let high = side_to_mid(&l, &r, Biquad::highpass, 150.0);
        let low = side_to_mid(&l, &r, Biquad::lowpass, 120.0);
        assert!(
            (-8.0..=-3.0).contains(&high),
            "{voices}: side/mid over 150 Hz {high} dB"
        );
        assert!(low < -25.0, "{voices}: side/mid under 120 Hz {low} dB");
    }
    for seed in 1..=20 {
        let (l, r) = run(seed, 7, 2 * 48_000);
        let mid: Vec<f32> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
        let start = rms(&mid[..1440]);
        let later = rms(&mid[48_000..]);
        assert!(
            start > 0.5 * later,
            "seed {seed}: starts at {start}, then {later}"
        );
    }
    assert_eq!(run(4, 5, 4800), run(4, 5, 4800));
    assert_ne!(run(4, 5, 4800), run(5, 5, 4800));
    // A unison given what is no number gives numbers.
    let mut u = Unison::new(f32::NAN, Wave::Pulse(0.3), 99, 3);
    (u.detune, u.width, u.drift_cents) = (f32::NAN, f32::INFINITY, -4.0);
    for f in [f32::NAN, 1e9, -200.0, 0.0, 440.0] {
        let (a, b) = u.next(f);
        assert!(a.is_finite() && b.is_finite());
    }
    assert_eq!(u.voices(), 7);
}

/// The README's promise for the blocks this file adds: they allocate
/// nothing while they run. (The count is global and one other test bumps
/// it on purpose once; a block that allocates does so every time, so of
/// two runs one is clean only if none of these allocates.)
#[test]
fn the_new_blocks_allocate_nothing_while_they_run() {
    let r = RATE;
    let mut ladder = Ladder::new(r, 800.0, 0.7);
    let mut diode = DiodeLadder::new(r, 800.0, 0.7);
    let mut acid = Acid::new(r);
    let mut unison = Unison::new(r, Wave::Saw, 7, 1);
    let (mut tanh, mut clip) = (AdaaTanh::default(), AdaaSoftClip::default());
    let mut tines = Struck::new(r, Idiophone::TINE, 1);
    let mut teeth = Struck::new(r, Idiophone::TOOTH, 2);
    let mut kettles = Struck::new(r, Idiophone::TIMPANI, 3);
    let mut tremolo = Tremolo::new(r, 5.0, 0.6);
    let mut reverb = Reverb::new(r);
    reverb.set(&[2.0, 0.3, 0.8, 0.02, 0.5, 200.0, 0.0, 1.0]);
    let mut master = crate::master(r);
    master.set(
        &MasterSettings {
            drive: 0.7,
            ..MasterSettings::BAND
        }
        .values(),
    );
    let mut comp = Compressor::new(r);
    comp.set(&[-14.0, 4.0, 0.01, 0.1, 6.0, 0.0]);
    let mut sum = 0.0f32;
    let mut runs = Vec::new();
    for _ in 0..2 {
        let before = assert_no_alloc::violation_count();
        assert_no_alloc::assert_no_alloc(|| {
            for i in 0..9600u32 {
                if i % 2400 == 0 {
                    let hz = 110.0 * (1.0 + (i / 2400) as f32);
                    acid.note(hz, i % 4800 == 0, i % 7200 == 0);
                    tines.play(Stroke::Note, 2.0 * hz, 0.9, 2000, None);
                    teeth.play(Stroke::Note, 4.0 * hz, 0.9, 2000, None);
                    kettles.play(Stroke::Note, hz, 0.9, 2000, None);
                    let bass = 0.5 + 0.1 * (i / 2400) as f32;
                    reverb.set(&[2.0, 0.3, bass, 0.02, 0.5, 200.0, 0.0, 1.0]);
                }
                let step = acid.next(400.0, 0.5);
                ladder.track(&[step.cutoff, 0.7]);
                diode.track(&[step.cutoff, 0.7]);
                let (a, b) = unison.next(step.hz);
                let x = ladder.run(a) + diode.run(b) + tanh.run(a) + clip.run(b);
                let (tl, tr) = tremolo.run(tines.run());
                let w = x + teeth.run() + kettles.run();
                let [rl, rr] = reverb.run([w, w]);
                let [ml, mr] = master.run([x + tl + rl, x + tr + rr]);
                sum += ml + mr + comp.run_keyed([1.0, 1.0], [x, x])[0];
            }
        });
        runs.push(assert_no_alloc::violation_count() - before);
    }
    assert!(
        runs.contains(&0),
        "a block allocated while it ran: {runs:?}"
    );
    assert!(sum.is_finite());
}

/// A ladder made at a rate that is no rate, or one too low for its lowest
/// corner (under 11.1 Hz, where 5 Hz is past 0.45 of it), at any cutoff in
/// its range, gives numbers and never panics.
#[test]
fn a_ladder_at_any_rate_at_all_gives_numbers() {
    let rates = [10.0, 1.0, 11.0, 0.0, -1.0, f32::NAN, f32::INFINITY];
    let cutoffs = [5.0, 1_000.0, 24_000.0];
    let x = sine(RATE, 220.0, 2_000);
    for rate in rates {
        for cutoff in cutoffs {
            let mut ladder = Ladder::new(rate, cutoff, 0.9);
            let mut diode = DiodeLadder::new(rate, cutoff, 0.9);
            ladder.track(&[cutoff, 0.5]);
            diode.track(&[cutoff, 0.5]);
            let out: Vec<f32> = x.iter().map(|v| ladder.run(*v) + diode.run(*v)).collect();
            assert_finite(&out);
        }
    }
}

/// A unison of an odd number of voices is as loud on either side as an
/// even one is: its middle voice in the middle, each other on the other
/// side from its mirror in pitch (within half a dB, every seed).
#[test]
fn a_unison_of_any_count_is_as_loud_left_as_right() {
    for voices in 2..=7 {
        for seed in 1..=3 {
            let mut u = Unison::new(RATE, Wave::Saw, voices, seed);
            let (l, r) = take2(4 * 48_000, || u.next(440.0));
            let tilt = 20.0 * (rms(&l) / rms(&r)).log10();
            assert!(tilt.abs() < 0.5, "{voices} voices, seed {seed}: {tilt} dB");
        }
    }
}

/// A low-pass far under the rate is still one: 10 Hz at 384 kHz passes DC
/// (its coefficients are worked out in double precision).
#[test]
fn a_low_pass_far_under_the_rate_passes_its_lows() {
    let mut b = Biquad::new(Mode::Lowpass, 384_000.0);
    b.set(&[10.0, 0.707, 0.0]);
    let mut y = 0.0;
    for _ in 0..400_000 {
        y = b.run(1.0);
    }
    assert!((y - 1.0).abs() < 0.01, "DC came out {y}");
}

#[test]
fn svf_tune_and_tick_match_set_and_outputs() {
    let x = sine(RATE, 440.0, 256);
    let mut a = Svf::new(RATE, 500.0, 0.7);
    let mut b = Svf::new(RATE, 500.0, 0.7);
    a.tune(1200.0, 2.0);
    b.set(&[1200.0, 2.0]);
    for &s in &x {
        let oa = a.outputs(s);
        let ob = b.outputs(s);
        assert_eq!(oa.low.to_bits(), ob.low.to_bits());
        assert_eq!(oa.band.to_bits(), ob.band.to_bits());
        assert_eq!(oa.high.to_bits(), ob.high.to_bits());
    }
    for (i, &s) in x.iter().enumerate() {
        let freq = 400.0 + i as f32 * 4.0;
        let oa = a.tick(freq, 1.5, s);
        b.set(&[freq, 1.5]);
        let ob = b.outputs(s);
        assert_eq!(oa.low.to_bits(), ob.low.to_bits());
        assert_eq!(oa.band.to_bits(), ob.band.to_bits());
    }
}

#[test]
fn formant_shapes_vowels_and_stays_finite() {
    for rate in RATES {
        let mut a = Formant::new(rate, 0.0);
        let mut u = Formant::new(rate, 4.0);
        let mut w1 = White::new(7);
        let mut w2 = White::new(7);
        let ya = take(rate as usize / 2, || a.run(w1.sample()));
        let yu = take(rate as usize / 2, || u.run(w2.sample()));
        assert_finite(&ya);
        assert_finite(&yu);
        // 'a' (730/1090 Hz) is brighter than 'u' (300/870 Hz).
        let (ca, _) = spectrum(&ya, rate, 1_000.0);
        let (cu, _) = spectrum(&yu, rate, 1_000.0);
        assert!(ca > cu + 100.0, "rate {rate}: 'a' {ca} Hz vs 'u' {cu} Hz");
        a.set(f32::NAN, f32::NAN);
        assert!(a.run(0.5).is_finite());
    }
}
