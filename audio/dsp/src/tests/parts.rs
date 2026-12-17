//! The laws every part keeps, run over every part and combinator; then the
//! laws of each part of its own.

use super::*;
use crate::filter::Mode;
use crate::part::Io;
use crate::*;

/// A part's parameter values as a vector, from its table's defaults with
/// `change` applied.
fn values<P: Part>(change: impl FnOnce(&mut Vec<f32>)) -> Vec<f32> {
    let mut v: Vec<f32> = P::PARAMS.slice().iter().map(|p| p.default).collect();
    change(&mut v);
    v
}

/// Constant controls for `v`.
fn constants(v: &[f32]) -> Vec<Control<'static>> {
    v.iter().map(|x| Control::Constant(*x)).collect()
}

/// A loud, broadband frame of `F` at frame `t` (noise and a tone, a little
/// different on each side).
fn sound<F: Frame>(noise: &mut White, t: u64) -> F {
    let tone = (t as f32 * 0.031).sin();
    F::from_fn(|c| 0.6 * noise.sample() + 0.4 * tone * if c == 0 { 1.0 } else { -0.8 })
}

/// `n` frames of sound from seed `seed`.
fn signal<F: Frame>(seed: u32, n: usize) -> Vec<F> {
    let mut noise = White::new(seed);
    (0..n as u64).map(|t| sound(&mut noise, t)).collect()
}

/// Runs `d` over `x` in slices of the given lengths (cycled), the controls
/// built by `controls` for each slice (its first frame and length).
fn sliced<'c, P: Part>(
    d: &mut Driven<P>,
    x: &[P::Frame],
    lengths: &[usize],
    controls: &dyn Fn(usize, usize) -> Vec<Control<'c>>,
) -> Vec<P::Frame> {
    let mut out = x.to_vec();
    let mut at = 0;
    let mut k = 0;
    while at < out.len() {
        // (Cut at every thousandth frame too: a block-rate value is one a
        // slice, and the laws change some there.)
        let n = lengths[k % lengths.len()]
            .min(out.len() - at)
            .min(1_000 - at % 1_000);
        let c = controls(at, n);
        d.process(at as u64, Io::new(&mut out[at..at + n]), &c);
        at += n;
        k += 1;
    }
    out
}

/// The laws every part keeps, for the part `make` builds, at the values `v`
/// (in range): a constant parameter is bit-identical to the bare loop; any
/// way of slicing is bit-identical to one pass, with constants and with every
/// audio-rate parameter moving a frame at a time; reset-then-process equals a
/// fresh part; finite output for every corner of the parameter ranges; no
/// allocation or free in process or reset; once quiet, fed silence it gives
/// exact silence and stays quiet, and it then sounds as a fresh part does. A
/// part with a history ([`Part::HISTORY`]) is never quiet, and fed silence it
/// comes to exact silence within a minute.
fn laws<P: Part>(name: &str, make: impl Fn() -> P, v: &[f32]) {
    let n = 3_000;
    let x: Vec<P::Frame> = signal(7, n);
    let params = P::PARAMS;
    let table = params.slice();
    assert!(params.whole(), "{name}: its table lost parameters");
    for p in table {
        assert!(
            p.lo <= p.default && p.default <= p.hi && p.lo.is_finite() && p.hi.is_finite(),
            "{name}: {} has no legal default",
            p.name
        );
    }
    // A constant: through `Driven`, and as the bare loop.
    let mut d = Driven::new(make());
    let mut through = x.clone();
    d.process(0, Io::new(&mut through), &constants(v));
    let mut bare = make();
    bare.clock(0);
    bare.set(v);
    let looped: Vec<P::Frame> = x.iter().map(|f| bare.run(*f)).collect();
    assert_eq!(through, looped, "{name}: a constant is not the bare loop");
    // Slices of 1, 7, 64 and mixed lengths: one pass.
    for lengths in [&[1usize][..], &[7], &[64], &[3, 64, 1, 17, 40, 2]] {
        let mut d = Driven::new(make());
        let c = constants(v);
        let got = sliced(&mut d, &x, lengths, &|_, _| c.clone());
        assert_eq!(got, through, "{name}: slices of {lengths:?}");
    }
    // Every audio-rate parameter moving each frame across its range, and
    // every block-rate one moved to the other end of its range at frame 1000
    // and back at 2000.
    let moving: Vec<Vec<f32>> = table
        .iter()
        .zip(v)
        .enumerate()
        .map(|(i, (p, value))| {
            let other = if *value != p.hi { p.hi } else { p.lo };
            (0..n)
                .map(|t| match p.rate {
                    Rate::Audio => {
                        let s = 0.5 + 0.5 * ((t as f32) * 0.0021 + i as f32).sin();
                        p.lo + (p.hi - p.lo) * s
                    }
                    Rate::Block if (1_000..2_000).contains(&t) => other,
                    Rate::Block => *value,
                })
                .collect()
        })
        .collect();
    let controls = |at: usize, len: usize| -> Vec<Control<'_>> {
        moving
            .iter()
            .zip(table)
            .map(|(m, p)| match p.rate {
                Rate::Audio => Control::Signal(&m[at..at + len]),
                Rate::Block => Control::Constant(m[at]),
            })
            .collect()
    };
    let whole = sliced(&mut Driven::new(make()), &x, &[n], &controls);
    for f in &whole {
        for c in 0..P::Frame::CHANNELS {
            assert!(f.channel(c).is_finite(), "{name}: moving, not a number");
        }
    }
    for lengths in [&[1usize][..], &[7], &[64], &[3, 64, 1, 17, 40, 2]] {
        let got = sliced(&mut Driven::new(make()), &x, lengths, &controls);
        assert_eq!(got, whole, "{name}: moving, slices of {lengths:?}");
    }
    // Each audio-rate parameter given by a signal that holds one value is
    // that value given as a constant, bit for bit; and a step of it on frame
    // 1000 of one slice is the bare loop set anew on that frame.
    for (i, p) in table
        .iter()
        .enumerate()
        .filter(|(_, p)| p.rate == Rate::Audio)
    {
        let to = p.lo + 0.37 * (p.hi - p.lo);
        let held = vec![to; n];
        let mut by_constant = constants(v);
        by_constant[i] = Control::Constant(to);
        let mut by_signal = constants(v);
        by_signal[i] = Control::Signal(&held);
        let (mut a, mut b) = (x.clone(), x.clone());
        Driven::new(make()).process(0, Io::new(&mut a), &by_constant);
        Driven::new(make()).process(0, Io::new(&mut b), &by_signal);
        assert_eq!(
            a, b,
            "{name}: {} held in a signal is not the constant",
            p.name
        );
        let step: Vec<f32> = (0..n).map(|t| if t < 1_000 { v[i] } else { to }).collect();
        let mut stepped = constants(v);
        stepped[i] = Control::Signal(&step);
        let mut a = x.clone();
        Driven::new(make()).process(0, Io::new(&mut a), &stepped);
        let mut bare = make();
        bare.clock(0);
        bare.set(v);
        let mut after = v.to_vec();
        after[i] = to;
        let b: Vec<P::Frame> = x
            .iter()
            .enumerate()
            .map(|(t, f)| {
                if t == 1_000 {
                    bare.set(&after);
                }
                bare.run(*f)
            })
            .collect();
        assert_eq!(
            a, b,
            "{name}: {} stepped is not the bare loop set anew",
            p.name
        );
    }
    // Reset, then process: a fresh part.
    let mut used = Driven::new(make());
    let mut first = x.clone();
    used.process(0, Io::new(&mut first), &constants(v));
    used.reset();
    let mut again = x.clone();
    used.process(0, Io::new(&mut again), &constants(v));
    assert_eq!(again, through, "{name}: reset is not fresh");
    // The corners of the ranges, under loud sound: numbers. Every parameter
    // takes both ends of its range; the first eight in every combination,
    // each one past the eighth with the bit of one of them (turned over every
    // eighth), so a table of more than eight is not tried in every
    // combination.
    let corners = 1usize << table.len().min(8);
    for k in 0..corners {
        let c: Vec<f32> = table
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if ((k >> (i % 8)) & 1) ^ ((i / 8) & 1) == 1 {
                    p.hi
                } else {
                    p.lo
                }
            })
            .collect();
        let mut d = Driven::new(make());
        let mut y: Vec<P::Frame> = x.iter().map(|f| f.map(|s| 4.0 * s)).collect();
        d.process(0, Io::new(&mut y), &constants(&c));
        for f in &y {
            for ch in 0..P::Frame::CHANNELS {
                assert!(f.channel(ch).is_finite(), "{name}: not a number at {c:?}");
            }
        }
    }
    // No allocation or free in process or reset.
    let mut d = Driven::new(make());
    let mut buf = x.clone();
    let c = constants(v);
    let moved = controls(0, 64);
    let before = assert_no_alloc::violation_count();
    assert_no_alloc::assert_no_alloc(|| {
        for (k, chunk) in buf.chunks_mut(64).enumerate() {
            d.process(64 * k as u64, Io::new(chunk), &c);
        }
        d.reset();
        let mut more = [P::Frame::default(); 64];
        d.process(0, Io::new(&mut more), &moved);
    });
    assert_eq!(
        assert_no_alloc::violation_count(),
        before,
        "{name}: allocated or freed"
    );
    // Quiet: fed silence after sound, it becomes quiet within a minute, and
    // then gives exact silence and stays quiet.
    let mut d = Driven::new(make());
    let mut y = x.clone();
    d.process(0, Io::new(&mut y), &constants(v));
    let mut t = n as u64;
    let most = 60 * RATE as u64;
    if P::HISTORY {
        let mut silent = false;
        while !silent && t < most {
            let mut silence = [P::Frame::default(); 64];
            d.process(t, Io::new(&mut silence), &constants(v));
            t += 64;
            assert!(!d.quiet(), "{name}: a history, yet quiet");
            silent = silence.iter().all(|f| f.silent());
        }
        assert!(silent, "{name}: never silent");
        return;
    }
    while !d.quiet() && t < most {
        let mut silence = [P::Frame::default(); 64];
        d.process(t, Io::new(&mut silence), &constants(v));
        t += 64;
    }
    assert!(d.quiet(), "{name}: never quiet");
    for _ in 0..40 {
        let mut silence = [P::Frame::default(); 64];
        d.process(t, Io::new(&mut silence), &constants(v));
        t += 64;
        assert!(
            silence.iter().all(|f| f.silent()),
            "{name}: quiet, yet not silent"
        );
        assert!(d.quiet(), "{name}: quiet, then not");
    }
    // Quiet is fresh: from here on it sounds as a new part set alike does
    // (what an engine that skipped it, then woke it, relies on).
    let mut fresh = Driven::new(make());
    let (mut woken, mut new) = (x.clone(), x.clone());
    d.process(t, Io::new(&mut woken), &constants(v));
    fresh.process(t, Io::new(&mut new), &constants(v));
    assert_eq!(woken, new, "{name}: quiet, yet not as fresh");
}

/// The frame at which the response to a click first sounds.
fn first_sound<P: Part<Frame = f32>>(make: impl Fn() -> P, v: &[f32]) -> Option<usize> {
    let mut p = make();
    p.clock(0);
    p.set(v);
    (0..4_000).position(|t| p.run(if t == 0 { 1.0 } else { 0.0 }) != 0.0)
}

/// The delay at which `make`'s response to a smooth pulse (a raised cosine
/// 12 frames wide, all its sound under a quarter of the rate) lines up best
/// with the pulse.
fn pulse_delay<F: Frame, P: Part<Frame = F>>(make: impl Fn() -> P, v: &[f32]) -> usize {
    let pulse = |t: usize| {
        let at = t as f32 - 100.0;
        if at.abs() < 6.0 {
            0.5 + 0.5 * (std::f32::consts::PI * at / 6.0).cos()
        } else {
            0.0
        }
    };
    let mut p = make();
    p.clock(0);
    p.set(v);
    let y: Vec<f32> = (0..1_000)
        .map(|t| {
            let f = F::from_fn(|_| pulse(t));
            p.run(f).channel(0)
        })
        .collect();
    (0..600)
        .max_by(|a, b| {
            let corr = |d: usize| (0..400).map(|t| pulse(t) * y[t + d]).sum::<f32>();
            corr(*a).total_cmp(&corr(*b))
        })
        .unwrap_or(0)
}

#[test]
fn every_part_keeps_the_laws_of_a_part() {
    let r = RATE;
    laws(
        "lowpass",
        || Biquad::new(Mode::Lowpass, r),
        &values::<Biquad>(|_| {}),
    );
    laws(
        "bell",
        || Biquad::new(Mode::Peak, r),
        &values::<Biquad>(|v| v[2] = 9.0),
    );
    laws("k-weighting", || Biquad::k_weighting(r), &[]);
    laws("one-pole", || OnePole::new(r, 300.0), &[300.0]);
    laws("svf", || Svf::new(r, 500.0, 1.0), &[500.0, 4.0]);
    laws(
        "svf band",
        || Svf::new(r, 500.0, 1.0).mode(SvfMode::Band),
        &[900.0, 2.0],
    );
    laws("ladder", || Ladder::new(r, 800.0, 0.5), &[800.0, 0.9, 4.0]);
    laws(
        "diode",
        || DiodeLadder::new(r, 800.0, 0.5),
        &[800.0, 0.6, 4.0],
    );
    laws("tanh", AdaaTanh::default, &[]);
    laws("soft clip", AdaaSoftClip::default, &[]);
    laws("echo", || Echo::new(r), &values::<Echo>(|v| v[0] = 0.03));
    laws(
        "reverb",
        || Reverb::new(r),
        &values::<Reverb>(|v| {
            v[0] = 0.5;
            v[7] = 0.4;
        }),
    );
    laws(
        "compressor",
        || Compressor::new(r),
        &values::<Compressor>(|v| v[0] = -30.0),
    );
    laws(
        "limiter",
        || Limiter::new(r),
        &values::<Limiter>(|v| v[0] = -12.0),
    );
    laws("tape", || Tape::new(r), &[0.8]);
    laws("dust", || Dust::new(r), &[40.0, -20.0, -50.0]);
    laws("amp", || Amp::new(r), &values::<Amp>(|_| {}));
    laws("cab", || Cab::new(r), &values::<Cab>(|_| {}));
    laws(
        "master",
        || crate::master(r),
        &MasterSettings {
            drive: 0.7,
            ..MasterSettings::BAND
        }
        .values(),
    );
    // (A slow release and an attack: closed, it still fades for longer than
    // the quiet laws listen, and opening again starts from where it was, so
    // a gate that said it was quiet while fading is heard.)
    laws(
        "gate",
        || Gate::new(r),
        &values::<Gate>(|v| {
            v[0] = -20.0;
            v[3] = 0.005;
            v[4] = 0.5;
        }),
    );
    laws("follower", || Follower::new(r), &values::<Follower>(|_| {}));
    laws("ducker", || Ducker::new(r), &values::<Ducker>(|_| {}));
    laws("drive", || Drive::new(r), &values::<Drive>(|v| v[0] = 0.8));
    laws("width", || Width::new(r), &[1.7, 200.0, 0.5, 0.6]);
    laws("crush", || Crush::new(r), &[6_000.0, 6.0]);
    laws("utility", Utility::default, &[-3.0, 0.3, 0.2]);
    laws("ensemble", || Ensemble::new(r), &values::<Ensemble>(|_| {}));
    laws(
        "chorus",
        || Chorus::new(r),
        &values::<Chorus>(|v| v[3] = 0.6),
    );
    laws("phaser", || Phaser::new(r), &values::<Phaser>(|_| {}));
    laws(
        "stereo",
        || Stereo::new(|| Svf::new(r, 500.0, 1.0)),
        &[700.0, 3.0],
    );
    laws(
        "series",
        || Series(Biquad::new(Mode::Highpass, r), OnePole::new(r, 2_000.0)),
        &[200.0, 0.7, 0.0, 2_000.0],
    );
    laws("wet/dry", || WetDry::new(Late::<5>::default()), &[0.5]);
    laws(
        "oversampled",
        || Oversampled::<4, AdaaTanh>::new(AdaaTanh::default()),
        &[],
    );
    laws("late", Late::<9>::default, &[]);
    laws("identity", Identity::<[f32; 2]>::default, &[]);
}

/// "`LATENCY` in whole frames, true by measurement": where a part has a path
/// straight through, its first sound after a click is at `LATENCY`; an
/// oversampled part lines up with a smooth pulse at `LATENCY`.
#[test]
fn every_parts_latency_is_what_it_measures() {
    let r = RATE;
    assert_eq!(
        first_sound(|| Biquad::new(Mode::Lowpass, r), &values::<Biquad>(|_| {})),
        Some(0)
    );
    assert_eq!(
        first_sound(|| Svf::new(r, 500.0, 1.0), &[500.0, 1.0]),
        Some(0)
    );
    assert_eq!(
        first_sound(|| Ladder::new(r, 800.0, 0.0), &[800.0, 0.0, 1.0]),
        Some(0)
    );
    assert_eq!(
        first_sound(|| DiodeLadder::new(r, 800.0, 0.0), &[800.0, 0.0, 1.0]),
        Some(0)
    );
    assert_eq!(first_sound(AdaaTanh::default, &[]), Some(0));
    assert_eq!(first_sound(|| Tape::new(r), &[0.5]), Some(0));
    assert_eq!(first_sound(|| Cab::new(r), &values::<Cab>(|_| {})), Some(0));
    assert_eq!(first_sound(|| Crush::new(r), &[48_000.0, 24.0]), Some(0));
    assert_eq!(first_sound(Late::<9>::default, &[]), Some(9));
    assert_eq!(
        first_sound(|| Series(Late::<9>::default(), Late::<4>::default()), &[]),
        Some(<Series<Late<9>, Late<4>> as Part>::LATENCY)
    );
    assert_eq!(<Series<Late<9>, Late<4>> as Part>::LATENCY, 13);
    // A limiter under its ceiling is its latency's delay exactly.
    let mut limiter = Limiter::new(r);
    limiter.set(&[0.0, 0.1]);
    let y: Vec<f32> = (0..400)
        .map(|t| limiter.run([if t == 0 { 0.5 } else { 0.0 }; 2])[0])
        .collect();
    assert_eq!(y.iter().position(|v| *v != 0.0), Some(Limiter::LATENCY));
    assert_eq!(y[Limiter::LATENCY], 0.5);
    // Oversampled: a smooth pulse lines up at the resampler's delay plus the part's.
    assert_eq!(
        pulse_delay(
            || Oversampled::<4, Identity<f32>>::new(Identity::default()),
            &[]
        ),
        <Oversampled<4, Identity<f32>> as Part>::LATENCY
    );
    assert_eq!(
        pulse_delay(
            || Oversampled::<2, Identity<f32>>::new(Identity::default()),
            &[]
        ),
        crate::resample::DELAY
    );
    // (The drive's bands sum to an all-pass, which delays what lies under its
    // crossover more: at its lowest crossover the pulse lies over it.)
    assert_eq!(
        pulse_delay(|| Drive::new(r), &[0.0, 20.0, 0.0]),
        Drive::LATENCY
    );
    assert_eq!(
        pulse_delay(|| Drive::new(r), &[0.6, 20.0, 0.0]),
        Drive::LATENCY
    );
    let quiet_master = MasterSettings {
        low_cut: 10.0,
        ratio: 1.0,
        ..MasterSettings::BAND
    };
    assert_eq!(
        pulse_delay(|| crate::master(r), &quiet_master.values()),
        Master::LATENCY
    );
    // The amp, measured: a quiet pulse (its triodes all but linear), and a
    // latent part inside an oversampler (a whole number of low-rate frames).
    let quiet_amp = values::<Amp>(|v| v[0] = 0.0);
    assert_eq!(
        pulse_delay(|| Scaled(Amp::new(r), 0.01), &quiet_amp),
        Amp::LATENCY
    );
    assert_eq!(
        pulse_delay(|| Oversampled::<2, Late<2>>::new(Late::default()), &[]),
        <Oversampled<2, Late<2>> as Part>::LATENCY
    );
    assert_eq!(<Oversampled<2, Late<2>> as Part>::LATENCY, 49);
}

/// `WetDry` at a half of an identity part with latency L is the input
/// delayed by L exactly (no comb); `Oversampled` of identity is a pure delay
/// of its latency within 0.01 dB up to 0.4 of the rate; `Stereo` of a mono part
/// is two runs of it.
#[test]
fn the_combinators_keep_time_and_sides() {
    let x: Vec<f32> = signal::<f32>(3, 4_000);
    let mut wd = WetDry::new(Late::<17>::default());
    wd.set(&[0.5]);
    let y: Vec<f32> = x.iter().map(|v| wd.run(*v)).collect();
    for t in 17..4_000 {
        assert_eq!(y[t], x[t - 17], "frame {t}");
    }
    for freq in [100.0, 1_000.0, 8_000.0, 15_000.0, 19_200.0] {
        let mut o = Oversampled::<4, Identity<f32>>::new(Identity::default());
        let s = sine(RATE, freq, 9_600);
        let y: Vec<f32> = s.iter().map(|v| o.run(*v)).collect();
        let late = <Oversampled<4, Identity<f32>> as Part>::LATENCY;
        let err: f32 = y[late + 4_800..]
            .iter()
            .zip(&s[4_800..])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        let gain = tone(&y[4_800..], RATE, freq);
        assert!((20.0 * gain.log10()).abs() < 0.01, "{freq} Hz: {gain}");
        assert!(err < 2e-3, "{freq} Hz: off the delayed input by {err}");
    }
    let stereo: Vec<[f32; 2]> = signal(5, 2_000);
    let mut both = Stereo::new(|| Ladder::new(RATE, 600.0, 0.7));
    both.set(&[600.0, 0.7, 3.0]);
    let (mut a, mut b) = (Ladder::new(RATE, 600.0, 0.7), Ladder::new(RATE, 600.0, 0.7));
    a.set(&[600.0, 0.7, 3.0]);
    b.set(&[600.0, 0.7, 3.0]);
    for f in &stereo {
        assert_eq!(both.run(*f), [a.run(f[0]), b.run(f[1])]);
    }
    // A table joined is both tables, in order, and a key moved to its place.
    type Chain = Series<Ladder, Drive>;
    assert_eq!(
        Chain::PARAMS.len(),
        Ladder::PARAMS.len() + Drive::PARAMS.len()
    );
    assert_eq!(
        Chain::second(Drive::DRIVE).index() as usize,
        Ladder::PARAMS.len()
    );
    assert_eq!(
        Chain::PARAMS.slice()[Chain::second(Drive::TONE).index() as usize],
        Drive::PARAMS.slice()[Drive::TONE.index() as usize]
    );
    assert_eq!(WetDry::<Reverb>::MIX.index() as usize, Reverb::PARAMS.len());
}

/// The state-variable filter and the ladders stay finite and bounded while
/// their cutoff moves every frame from one end of its range to the other.
#[test]
fn the_svf_and_the_ladders_stay_stable_under_audio_rate_cutoff() {
    fn swept<P: Part<Frame = f32>>(name: &str, mut d: Driven<P>, res: f32) {
        let n = 48_000;
        let p = P::PARAMS.slice()[0];
        let cutoff: Vec<f32> = (0..n)
            .map(|t| {
                // A sweep across the whole range, every 37 frames end to end.
                let s = (t % 37) as f32 / 36.0;
                p.lo * (p.hi / p.lo).powf(if (t / 37) % 2 == 0 { s } else { 1.0 - s })
            })
            .collect();
        let res = vec![res; n];
        let mut x: Vec<f32> = signal(9, n);
        let more: Vec<Control<'_>> = P::PARAMS.slice()[2..]
            .iter()
            .map(|p| Control::Constant(p.default))
            .collect();
        for (k, chunk) in x.chunks_mut(64).enumerate() {
            let at = 64 * k;
            let mut c = vec![
                Control::Signal(&cutoff[at..at + chunk.len()]),
                Control::Signal(&res[at..at + chunk.len()]),
            ];
            c.extend(more.iter().copied());
            d.process(at as u64, Io::new(chunk), &c);
        }
        assert_finite(&x);
        assert!(peak(&x) < 50.0, "{name}: {}", peak(&x));
    }
    swept("svf", Driven::new(Svf::new(RATE, 500.0, 1.0)), 30.0);
    swept("ladder", Driven::new(Ladder::new(RATE, 500.0, 0.5)), 1.0);
    swept(
        "diode",
        Driven::new(DiodeLadder::new(RATE, 500.0, 0.5)),
        1.0,
    );
}

/// The gate shut is exact silence; it opens on the frame its key reaches the
/// threshold and closes `HOLD` after the last frame the key stood within its
/// hysteresis (here frame 299).
#[test]
fn a_gate_opens_and_closes_on_the_exact_frame() {
    let mut gate = Gate::new(RATE);
    let hold = 0.001;
    gate.set(&[-20.0, 6.0, hold, 0.0, 0.0]);
    let open_at = 10f32.powf(-1.0);
    let close_at = 10f32.powf(-26.0 / 20.0);
    // A key that steps up at 100, down under the closing level at 300.
    let key = |t: usize| {
        if (100..300).contains(&t) {
            1.01 * open_at
        } else if t < 100 {
            0.99 * open_at
        } else {
            0.99 * close_at
        }
    };
    let y: Vec<f32> = (0..600)
        .map(|t| gate.run_keyed([0.5, -0.5], [key(t), 0.0])[0])
        .collect();
    assert!(y[..100].iter().all(|v| *v == 0.0), "shut is exact silence");
    assert_eq!(y[100], 0.5, "open on the frame");
    let held = (hold * RATE) as usize;
    assert!(y[100..300 + held].iter().all(|v| *v == 0.5));
    assert!(
        y[300 + held..].iter().all(|v| *v == 0.0),
        "shut after the hold"
    );
    // At its defaults it never clicks: a 220 Hz tone chopped by its
    // threshold (shut and open every 60 ms) moves no more from one sample to
    // the next than the tone does, give or take a ramp's share.
    let mut gate = Gate::new(RATE);
    let mut v = Gate::TABLE.defaults();
    v[2] = 0.0;
    let period = (0.06 * RATE) as usize;
    let mut last = 0.0f32;
    let mut most = 0.0f32;
    for t in 0..10 * period {
        v[0] = if (t / period).is_multiple_of(2) {
            -96.0
        } else {
            6.0
        };
        gate.track(&v);
        let x = 0.5 * (std::f32::consts::TAU * 220.0 * t as f32 / RATE).sin();
        let y = gate.run([x, x])[0];
        most = most.max((y - last).abs());
        last = y;
    }
    let slope = 0.5 * std::f32::consts::TAU * 220.0 / RATE;
    assert!(
        most < 3.0 * slope,
        "a step of {most} against the tone's {slope}"
    );
}

/// The follower's level for a step is the one-pole's envelope, `1 - (1 -
/// a)^(t + 1)`, within a hundred-thousandth.
#[test]
fn a_followers_level_follows_a_step_as_its_time_constant_says() {
    let mut f = Follower::new(RATE);
    f.set(&[0.005, 0.1, 0.0]);
    let a = crate::smooth::coef(RATE, 0.005);
    for t in 0..4_800 {
        let x = f.run([1.0, 0.5]);
        assert_eq!(x, [1.0, 0.5], "it passes its input");
        let want = 1.0 - (1.0 - a).powi(t + 1);
        assert!(
            (f.signal() - want).abs() < 1e-5,
            "frame {t}: {} {want}",
            f.signal()
        );
    }
}

/// The gain at `freq` Hz (a sine of `amp`) of a mono part set to `v`: the
/// tone's amplitude out over in, over one second after one second of it (a
/// whole number of periods for a whole number of Hz).
fn gain_of<P: Part<Frame = f32>>(make: impl Fn() -> P, v: &[f32], freq: f32, amp: f32) -> f32 {
    let mut p = make();
    p.set(v);
    let x: Vec<f32> = sine(RATE, freq, 96_000).iter().map(|s| amp * s).collect();
    let y: Vec<f32> = x.iter().map(|s| p.run(*s)).collect();
    tone(&y[48_000..], RATE, freq) / tone(&x[48_000..], RATE, freq)
}

fn db(g: f32) -> f32 {
    20.0 * g.log10()
}

/// The drive's two bands reconstruct: at drive 0 every tone from 20 Hz to
/// 16 kHz, the crossover's own included, comes out within 0.02 dB of its
/// level; at any drive a quiet tone at the crossover is no quieter than the
/// band either side of it less half a dB (no notch); at full drive a quiet
/// tone at a quarter of the crossover keeps its level within half a dB, a
/// loud one is driven over it (its harmonics), and what is left clean of a
/// very loud tone over the crossover falls 24 dB an octave.
#[test]
fn the_drives_bands_reconstruct_and_its_sub_stays_clean() {
    let drive = || Drive::new(RATE);
    for freq in [
        20.0, 75.0, 140.0, 150.0, 160.0, 300.0, 1_000.0, 5_000.0, 16_000.0,
    ] {
        let g = gain_of(drive, &[0.0, 150.0, 0.0], freq, 0.5);
        assert!(db(g).abs() < 0.02, "at none, {freq} Hz: {} dB", db(g));
    }
    for amount in [0.25, 0.5, 0.558, 0.75, 1.0] {
        let v = [amount, 150.0, 0.0];
        let at = gain_of(drive, &v, 150.0, 0.001);
        let below = gain_of(drive, &v, 75.0, 0.001);
        let above = gain_of(drive, &v, 300.0, 0.001);
        assert!(
            db(at) > db(below.min(above)) - 0.5,
            "drive {amount}: {} dB at the crossover, {} under, {} over",
            db(at),
            db(below),
            db(above)
        );
    }
    let full = [1.0, 150.0, 0.0];
    let sub = gain_of(drive, &full, 37.0, 0.001);
    assert!(db(sub).abs() < 0.5, "the sub at full drive: {} dB", db(sub));
    let mut d = Drive::new(RATE);
    d.set(&full);
    let x = sine(RATE, 3_000.0, 96_000);
    let y: Vec<f32> = x.iter().map(|s| d.run(0.3 * s)).collect();
    assert!(tone(&y[48_000..], RATE, 9_000.0) > 0.01, "not driven");
    // So loud that the driven band (under the tanh's ceiling) is some 100 dB
    // under it: what is left is the clean low band's leak, 24 dB down an
    // octave further up.
    let (two, four) = (
        gain_of(drive, &full, 600.0, 10_000.0),
        gain_of(drive, &full, 1_200.0, 10_000.0),
    );
    let slope = db(two) - db(four);
    assert!(
        (slope - 24.0).abs() < 3.0 && db(two) < -20.0,
        "the clean leak: {} dB at 4x, {} dB at 8x the crossover",
        db(two),
        db(four)
    );
}

/// The side's gain and the two sides' levels of a width set to `v`, for a
/// tone at `freq` on `[l, r]`.
fn width_of(v: &[f32], freq: f32, sides: [f32; 2]) -> (f32, [f32; 2]) {
    let mut w = Width::new(RATE);
    w.set(v);
    let x = sine(RATE, freq, 96_000);
    let (l, r): (Vec<f32>, Vec<f32>) = x
        .iter()
        .map(|s| w.run([sides[0] * s, sides[1] * s]))
        .map(|[l, r]| (l, r))
        .unzip();
    let side: Vec<f32> = l.iter().zip(&r).map(|(l, r)| 0.5 * (l - r)).collect();
    let side_in = 0.5 * (sides[0] - sides[1]).abs();
    (
        tone(&side[48_000..], RATE, freq) / side_in.max(1e-30),
        [
            tone(&l[48_000..], RATE, freq),
            tone(&r[48_000..], RATE, freq),
        ],
    )
}

/// Width splits where it says and keeps the image: at 1 every tone on
/// either side comes out at its level within 0.02 dB and a tone on one side
/// stays on it alone; at 0 the side two octaves over the crossover is 40 dB
/// down and a hard-left tone at the crossover stays left; at 2 the side an
/// octave under the crossover rises by at most the high band's leak there
/// (0.6 dB) and two octaves under by under 0.05 dB; at a half, the side at
/// the crossover is not notched (within 3 dB).
#[test]
fn width_splits_where_it_says_and_keeps_the_image() {
    for freq in [20.0, 75.0, 150.0, 300.0, 2_000.0, 16_000.0] {
        let (_, [l, r]) = width_of(&[1.0, 150.0, 0.0, 1.0], freq, [0.5, 0.0]);
        assert!(
            db(l / 0.5).abs() < 0.02,
            "at 1, {freq} Hz: {} dB",
            db(l / 0.5)
        );
        assert!(r < 1e-6, "at 1, {freq} Hz crossed over: {r}");
        let (g, _) = width_of(&[1.0, 150.0, 0.0, 1.0], freq, [0.5, -0.5]);
        assert!(
            db(g).abs() < 0.02,
            "at 1, the side at {freq} Hz: {} dB",
            db(g)
        );
    }
    let (g, _) = width_of(&[0.0, 150.0, 0.0, 1.0], 600.0, [0.5, -0.5]);
    assert!(db(g) < -40.0, "at 0, the side at 600 Hz: {} dB", db(g));
    let (_, [l, r]) = width_of(&[0.0, 150.0, 0.0, 1.0], 150.0, [1.0, 0.0]);
    assert!(l > r, "hard left came out right: {l} left, {r} right");
    let (g, _) = width_of(&[2.0, 150.0, 0.0, 1.0], 75.0, [0.5, -0.5]);
    assert!(db(g) < 0.6, "at 2, the side an octave under: {} dB", db(g));
    let (g, _) = width_of(&[2.0, 150.0, 0.0, 1.0], 37.0, [0.5, -0.5]);
    assert!(
        db(g) < 0.05,
        "at 2, the side two octaves under: {} dB",
        db(g)
    );
    let (g, _) = width_of(&[0.5, 150.0, 0.0, 1.0], 150.0, [0.5, -0.5]);
    assert!(
        db(g) > -3.0,
        "at a half, the side at the crossover: {} dB",
        db(g)
    );
}

/// Each pass round the echo's feedback path takes away what lies under its
/// high-pass corner: a low tone's repeats fall much faster than a middle
/// one's.
#[test]
fn an_echoes_feedback_loses_its_lows_every_pass() {
    let time = 0.1;
    let repeats = |freq: f32| {
        let mut e = Echo::new(RATE);
        e.set(&[time, 0.9, 300.0, 18_000.0, 0.0]);
        // A tone under a Hann window: no click to pass any filter.
        let burst: Vec<f32> = sine(RATE, freq, 2_400)
            .iter()
            .enumerate()
            .map(|(t, v)| v * (std::f32::consts::PI * t as f32 / 2_400.0).sin().powi(2))
            .collect();
        let y: Vec<f32> = (0..48_000)
            .map(|t| {
                let x = burst.get(t).copied().unwrap_or(0.0);
                e.run([x, x])[0]
            })
            .collect();
        let step = (time * RATE) as usize;
        (1..5)
            .map(|k| tone(&y[k * step..k * step + 2_400], RATE, freq))
            .collect::<Vec<f32>>()
    };
    let (low, mid) = (repeats(60.0), repeats(1_500.0));
    for k in 1..4 {
        assert!(low[k] < 0.5 * low[k - 1], "pass {k}: {:?}", low);
        assert!(mid[k] > 0.8 * mid[k - 1], "pass {k}: {:?}", mid);
    }
}

/// A reverb's decay set mid-tail takes hold within the call (the tail falls at
/// the new rate from there) with no step larger than the sound's own, and its
/// tail ends in exact silence; frozen, it neither grows nor falls by more than
/// 1 dB over two seconds, in every band: a 10 kHz tone, and noise heard
/// through bands about 200 Hz, 2 kHz, 8 kHz and 14 kHz; what it is fed while
/// frozen is not heard (its reflections on, fed clicks it is bit for bit
/// what it is fed silence); and a click not yet through to its lines when
/// the freeze begins is never heard.
#[test]
fn a_reverb_changes_decay_at_once_without_a_click_and_freezes() {
    let room = |decay: f32, freeze: f32| [decay, 0.0, 1.0, 0.0, 0.0, 20.0, freeze, 1.0];
    let mut r = Reverb::new(RATE);
    r.set(&room(8.0, 0.0));
    let x = signal::<[f32; 2]>(11, 4_800);
    let mut out = Vec::new();
    for f in &x {
        out.push(r.run(*f)[0]);
    }
    for _ in 0..24_000 {
        out.push(r.run([0.0; 2])[0]);
    }
    let before = rms(&out[out.len() - 4_800..]);
    r.set(&room(0.3, 0.0));
    let mut after = Vec::new();
    for _ in 0..96_000 {
        after.push(r.run([0.0; 2])[0]);
    }
    // Within the call: the next tenth of a second already falls fast.
    let fell = 20.0 * (rms(&after[4_800..9_600]) / before).log10();
    assert!(fell < -12.0, "{fell} dB");
    let step = |y: &[f32]| {
        y.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max)
    };
    assert!(
        step(&after[..480]) <= 1.2 * step(&out[out.len() - 480..]),
        "a click at the change"
    );
    assert!(after[72_000..].iter().all(|v| *v == 0.0) && r.quiet());
    // Frozen: fed a 10 kHz tone, or noise, then frozen (and fed clicks,
    // which it shuts out) for two seconds.
    let reflecting = |decay: f32, freeze: f32| {
        let mut v = room(decay, freeze);
        v[4] = 0.5;
        v
    };
    let frozen = |x: &[f32]| {
        let mut r = Reverb::new(RATE);
        r.set(&reflecting(2.0, 0.0));
        for v in x {
            r.run([*v, *v]);
        }
        r.set(&reflecting(2.0, 1.0));
        (0..2 * 48_000 + 4_800)
            .map(|t| r.run(if t % 7 == 0 { [1.0; 2] } else { [0.0; 2] })[0])
            .collect::<Vec<f32>>()
    };
    // (Over half a second at each end: a band's power over a short window
    // beats as its many modes drift in phase, though each keeps its energy.)
    let moved = |y: &[f32]| 20.0 * (rms(&y[76_800..]) / rms(&y[4_800..28_800])).log10();
    let tone = frozen(&sine(RATE, 10_000.0, 4_800));
    assert!(
        moved(&tone).abs() < 1.0,
        "frozen, 10 kHz moved {} dB",
        moved(&tone)
    );
    let noise: Vec<f32> = signal::<f32>(12, 4_800);
    let held = frozen(&noise);
    let mut moves = Vec::new();
    for centre in [200.0, 2_000.0, 8_000.0, 14_000.0] {
        let mut band = Biquad::new(Mode::Bandpass, RATE);
        band.set(&[centre, 1.0, 0.0]);
        let y: Vec<f32> = held.iter().map(|v| band.run(*v)).collect();
        moves.push((centre, moved(&y)));
    }
    assert!(
        moves.iter().all(|(_, m)| m.abs() < 1.0),
        "frozen, the bands moved {moves:?} dB"
    );
    // Fed clicks or silence while frozen: the same, bit for bit.
    let shut = |clicks: bool| {
        let mut r = Reverb::new(RATE);
        r.set(&reflecting(2.0, 0.0));
        for v in &noise {
            r.run([*v, *v]);
        }
        r.set(&reflecting(2.0, 1.0));
        (0..9_600)
            .map(|t| {
                r.run(if clicks && t % 7 == 0 {
                    [1.0; 2]
                } else {
                    [0.0; 2]
                })
            })
            .collect::<Vec<[f32; 2]>>()
    };
    assert_eq!(shut(true), shut(false), "frozen, it heard what it was fed");
    // A click, frozen the frame after: still on its way through the
    // pre-delay and diffusers (reflections off, so only the lines are heard).
    let mut r = Reverb::new(RATE);
    r.set(&room(2.0, 0.0));
    r.run([1.0, 1.0]);
    r.set(&room(2.0, 1.0));
    assert!(
        (0..96_000).all(|_| r.run([0.0; 2]) == [0.0; 2]),
        "a click on its way in when frozen was heard"
    );
}

/// A compressor keyed by a steady tone on its sidechain turns what it
/// compresses down as its curve says for that tone's peak level (within 1 dB:
/// the level it follows ripples under the tone's peak).
#[test]
fn a_sidechained_compressor_presses_by_its_curve() {
    for (amp, ratio) in [(0.5, 4.0), (0.9, 8.0), (0.25, 2.0)] {
        let mut c = Compressor::new(RATE);
        c.set(&[-20.0, ratio, 0.01, 0.2, 0.0, 0.0]);
        let key = sine(RATE, 200.0, 48_000);
        let mut d = Driven::new(c);
        let mut frames: Vec<[f32; 2]> = vec![[0.1, 0.1]; 48_000];
        let keys: Vec<[f32; 2]> = key.iter().map(|k| [amp * k, 0.0]).collect();
        d.process(
            0,
            Io {
                frames: &mut frames,
                key: Some(&keys),
                signal: None,
                onsets: std::iter::empty(),
            },
            &constants(&[-20.0, ratio, 0.01, 0.2, 0.0, 0.0]),
        );
        let gains: Vec<f32> = frames[24_000..].iter().map(|f| f[0] / 0.1).collect();
        let mean = gains.iter().sum::<f32>() / gains.len() as f32;
        let over = 20.0 * amp.log10() + 20.0;
        let want = 20.0 * d.part().curve(over).log10();
        let got = 20.0 * mean.log10();
        assert!(
            (got - want).abs() < 1.0,
            "{amp} at {ratio}: {got} dB, the curve {want}"
        );
    }
}

/// An onset ducks on its own frame: the frame it arrives is already down by
/// its depth times the onset's velocity.
#[test]
fn an_onset_ducks_on_its_own_frame() {
    let mut d = Ducker::new(RATE);
    d.set(&[0.8, 0.2]);
    for _ in 0..100 {
        assert_eq!(d.run([0.5, 0.5]), [0.5, 0.5]);
    }
    d.onset(1.0);
    let y = d.run([0.5, 0.5]);
    assert!((y[0] - 0.5 * (1.0 - 0.8)).abs() < 1e-7, "{y:?}");
    // Back over its release: after five time constants, all but e^-5 of the depth.
    let back: Vec<f32> = (0..48_000).map(|_| d.run([0.5, 0.5])[0]).collect();
    assert!(back.windows(2).all(|w| w[1] >= w[0]));
    let left = 0.5 * 0.8 * (-5.0f32).exp();
    assert!(
        (back[47_999] - (0.5 - left)).abs() < 1e-3,
        "{}",
        back[47_999]
    );
}

/// A part that counts how often it is set and tracked.
struct Counting<P> {
    inner: P,
    sets: usize,
    tracks: usize,
}

impl<P> Counting<P> {
    fn new(inner: P) -> Counting<P> {
        Counting {
            inner,
            sets: 0,
            tracks: 0,
        }
    }
}

impl<P: Part> Dry for Counting<P> {
    type Twin = Delayed<Counting<P>>;
    fn twin(&self) -> Delayed<Counting<P>> {
        Delayed::default()
    }
}

impl<P: Part> Part for Counting<P> {
    type Frame = P::Frame;
    const PARAMS: Table = P::PARAMS;
    fn set(&mut self, p: &[f32]) {
        self.sets += 1;
        self.inner.set(p);
    }
    fn track(&mut self, p: &[f32]) {
        self.tracks += 1;
        self.inner.track(p);
    }
    fn run(&mut self, x: P::Frame) -> P::Frame {
        self.inner.run(x)
    }
    fn reset(&mut self) {
        self.inner.reset();
    }
    fn quiet(&self) -> bool {
        self.inner.quiet()
    }
}

/// The driver tells each part of a combined part of its own changes alone:
/// sweeping the one-pole's cutoff (A to B and back to A) never retunes the
/// block-only biquad before it, nor the wet part of a wet/dry when only its
/// mix moves; a block change reaches the part it belongs to once.
#[test]
fn a_part_hears_of_its_own_changes_alone() {
    let mut d = Driven::new(Series(
        Counting::new(Biquad::new(Mode::Lowpass, RATE)),
        Counting::new(OnePole::new(RATE, 1_000.0)),
    ));
    let sweep: Vec<f32> = (0..64)
        .map(|t| {
            if t < 32 {
                500.0 + 10.0 * t as f32
            } else {
                500.0
            }
        })
        .collect();
    let mut c = vec![
        Control::Constant(2_000.0),
        Control::Constant(0.7),
        Control::Constant(0.0),
        Control::Signal(&sweep),
    ];
    let mut x = vec![0.1f32; 64];
    d.process(0, Io::new(&mut x), &c);
    let (biquad, pole) = (&d.part().0, &d.part().1);
    assert_eq!(
        (biquad.sets, biquad.tracks),
        (1, 0),
        "retuned by its sibling"
    );
    assert_eq!(pole.sets, 1);
    assert!(
        pole.tracks >= 32,
        "the swept part was tracked {} times",
        pole.tracks
    );
    // A block change of the biquad sets it once, and the one-pole not at all.
    c[0] = Control::Constant(3_000.0);
    c[3] = Control::Constant(500.0);
    let mut x = vec![0.1f32; 64];
    d.process(64, Io::new(&mut x), &c);
    let (biquad, pole) = (&d.part().0, &d.part().1);
    assert_eq!((biquad.sets, biquad.tracks), (2, 0));
    assert_eq!(pole.sets, 1);
    // Only a wet/dry's mix moving: the part inside hears nothing.
    let mut d = Driven::new(WetDry::new(Counting::new(Biquad::new(Mode::Lowpass, RATE))));
    let mix: Vec<f32> = (0..64).map(|t| t as f32 / 64.0).collect();
    let c = [
        Control::Constant(2_000.0),
        Control::Constant(0.7),
        Control::Constant(0.0),
        Control::Signal(&mix),
    ];
    let mut x = vec![0.1f32; 64];
    d.process(0, Io::new(&mut x), &c);
    assert_eq!(d.part().wet().sets + d.part().wet().tracks, 1);
}

/// With no key given, every part of a chain listens to its own input: a
/// compressor after a -24 dB utility hears the turned-down signal, as it does
/// alone. A key given from outside reaches every keyed part in the chain.
#[test]
fn with_no_key_each_part_listens_to_its_own_input() {
    let loud: Vec<[f32; 2]> = sine(RATE, 220.0, 9_600)
        .iter()
        .map(|s| [0.9 * s, 0.9 * s])
        .collect();
    let mut v = vec![-24.0, 0.0, 0.0];
    v.extend(Compressor::TABLE.slice().iter().map(|p| p.default));
    v[3] = -12.0;
    let mut chain = Driven::new(Series(Utility::default(), Compressor::new(RATE)));
    let mut a = loud.clone();
    chain.process(0, Io::new(&mut a), &constants(&v));
    let mut u = Utility::default();
    u.set(&v[..3]);
    let mut comp = Compressor::new(RATE);
    comp.set(&v[3..]);
    let b: Vec<[f32; 2]> = loud.iter().map(|f| comp.run(u.run(*f))).collect();
    assert_eq!(a, b, "the compressor heard the chain's input");
    // Keyed from outside by the loud signal, it presses the quiet one.
    let mut chain = Driven::new(Series(Utility::default(), Compressor::new(RATE)));
    let mut a = loud.clone();
    let io = Io {
        frames: &mut a,
        key: Some(&loud),
        signal: None,
        onsets: std::iter::empty(),
    };
    chain.process(0, io, &constants(&v));
    let mut u = Utility::default();
    u.set(&v[..3]);
    let mut comp = Compressor::new(RATE);
    comp.set(&v[3..]);
    let b: Vec<[f32; 2]> = loud.iter().map(|f| comp.run_keyed(u.run(*f), *f)).collect();
    assert_eq!(a, b, "the sidechain did not reach the compressor");
}

/// A part that sounds the audio-rate value it was given on each frame.
struct Probe {
    v: f32,
}

crate::params!(Probe {
    V: Ratio = Audio(-1.0, 2.0, 0.25),
});

impl Part for Probe {
    type Frame = f32;
    const PARAMS: Table = Probe::TABLE;
    fn set(&mut self, p: &[f32]) {
        self.v = p.first().copied().unwrap_or(f32::NAN);
    }
    fn run(&mut self, _: f32) -> f32 {
        self.v
    }
    fn reset(&mut self) {}
    fn quiet(&self) -> bool {
        true
    }
}

/// The driver's rule for every value it gives a part: a finite value held to
/// its parameter's range, anything else (no number, either infinity) the
/// default. Checked frame by frame on a probe that sounds the value it was
/// given: each hostile value as a constant, and all of them moving a frame at
/// a time; and an echo told to feed back twice what it hears stays bounded.
#[test]
fn the_driver_gives_a_part_only_legal_values() {
    let p = Probe::TABLE.slice()[usize::from(Probe::V.index())];
    let rule = |v: f32| {
        if v.is_finite() {
            v.clamp(p.lo, p.hi)
        } else {
            p.default
        }
    };
    // (Each hostile value after a legal one, so each is a change.)
    let hostile = [
        0.5,
        f32::NAN,
        -1.0,
        f32::INFINITY,
        2.0,
        f32::NEG_INFINITY,
        -0.0,
        5.0,
        1e-40,
        f32::MAX,
        0.75,
        f32::MIN,
        0.25,
        -3.0,
    ];
    for v in hostile {
        let mut d = Driven::new(Probe { v: 0.0 });
        let mut y = [0.0f32; 8];
        d.process(0, Io::new(&mut y), &[Control::Constant(v)]);
        assert!(
            y.iter().all(|y| y.to_bits() == rule(v).to_bits()),
            "{v} as a constant came as {y:?}, not {}",
            rule(v)
        );
    }
    let moving: Vec<f32> = (0..96).map(|t| hostile[(t * 7) % hostile.len()]).collect();
    let mut d = Driven::new(Probe { v: 0.0 });
    let mut y = vec![0.0f32; 96];
    d.process(0, Io::new(&mut y), &[Control::Signal(&moving)]);
    for (t, (got, given)) in y.iter().zip(&moving).enumerate() {
        assert_eq!(
            got.to_bits(),
            rule(*given).to_bits(),
            "frame {t}: {given} came as {got}, not {}",
            rule(*given)
        );
    }
    let mut c: Vec<Control<'_>> = Echo::TABLE
        .slice()
        .iter()
        .map(|p| Control::Constant(p.default))
        .collect();
    c[0] = Control::Constant(0.05);
    c[1] = Control::Constant(2.0);
    let mut d = Driven::new(Echo::new(RATE));
    let mut x: Vec<[f32; 2]> = signal(3, 96_000);
    for (k, chunk) in x.chunks_mut(64).enumerate() {
        d.process(64 * k as u64, Io::new(chunk), &c);
    }
    assert!(x.iter().flatten().all(|v| v.is_finite() && v.abs() < 20.0));
}

/// A part that turns what it hears down to 2^-30.
#[derive(Default)]
struct Tiny;

impl Dry for Tiny {
    type Twin = Delayed<Tiny>;
    fn twin(&self) -> Delayed<Tiny> {
        Delayed::default()
    }
}

impl Part for Tiny {
    type Frame = f32;
    const PARAMS: Table = Table::EMPTY;
    fn set(&mut self, _: &[f32]) {}
    fn run(&mut self, x: f32) -> f32 {
        x * 2f32.powi(-30)
    }
    fn reset(&mut self) {}
    fn quiet(&self) -> bool {
        true
    }
}

/// At its ends a wet/dry is the path it selects exactly, however quiet the
/// path and however loud the other; between them it never leaves the two.
#[test]
fn wet_dry_at_its_ends_is_the_path_it_selects() {
    let mut wd = WetDry::new(Tiny);
    wd.set(&[1.0]);
    assert_eq!(wd.run(1.0), 2f32.powi(-30));
    wd.set(&[0.0]);
    assert_eq!(wd.run(0.25), 0.25);
    for m in [0.1, 0.5, 0.9] {
        let mut wd = WetDry::new(Late::<3>::default());
        wd.set(&[m]);
        let x: Vec<f32> = signal::<f32>(4, 500);
        for (t, v) in x.iter().enumerate() {
            let y = wd.run(*v);
            let d = if t >= 3 { x[t - 3] } else { 0.0 };
            assert!(
                (y - d).abs() <= 1e-6 * d.abs().max(1e-30),
                "{m} at {t}: {y} not {d}"
            );
        }
    }
}

/// A part whose onset captures its audio-rate value and its clock, and which
/// sounds the value it captured.
struct Capture {
    value: f32,
    now: u64,
    held: f32,
    at: u64,
}

crate::params!(Capture {
    LEVEL: Ratio = Audio(0.0, 1.0, 0.0),
});

impl Part for Capture {
    type Frame = f32;
    const PARAMS: Table = Capture::TABLE;
    fn set(&mut self, p: &[f32]) {
        if let [v, ..] = *p {
            self.value = v;
        }
    }
    fn clock(&mut self, frame: u64) {
        self.now = frame;
    }
    fn onset(&mut self, _: f32) {
        (self.held, self.at) = (self.value, self.now);
    }
    fn run(&mut self, _: f32) -> f32 {
        self.now += 1;
        self.held
    }
    fn reset(&mut self) {
        self.held = 0.0;
    }
    fn quiet(&self) -> bool {
        false
    }
}

/// Each frame is entered the same way: its clock, its values, its onsets,
/// then the frame. An onset on frame 17 of a slice whose audio-rate value
/// steps to 1 on that frame captures 1 and frame 17's clock; one on the
/// first frame of a slice after a jump in time captures that slice's first
/// value and frame; one past the slice's end is not heard.
#[test]
fn an_onset_reaches_a_part_after_its_frames_clock_and_values() {
    let mut d = Driven::new(Capture {
        value: 0.0,
        now: 0,
        held: 0.0,
        at: u64::MAX,
    });
    let level: Vec<f32> = (0..64).map(|t| if t < 17 { 0.0 } else { 1.0 }).collect();
    let mut x = vec![0.0f32; 64];
    let io = Io {
        frames: &mut x,
        key: None,
        signal: None,
        onsets: [Onset {
            at: 17,
            velocity: 1.0,
        }],
    };
    let mut c = [Control::Constant(0.0)];
    if let Some(slot) = c.get_mut(usize::from(Capture::LEVEL.index())) {
        *slot = Control::Signal(&level);
    }
    d.process(640, io, &c);
    assert_eq!(d.part().at, 640 + 17);
    assert_eq!(x[17], 1.0);
    assert_eq!(x[16], 0.0);
    // A seek: the next slice starts elsewhere, its first value 0.5.
    let mut x = vec![0.0f32; 64];
    let io = Io {
        frames: &mut x,
        key: None,
        signal: None,
        onsets: [
            Onset {
                at: 0,
                velocity: 1.0,
            },
            Onset {
                at: 64,
                velocity: 1.0,
            },
        ],
    };
    d.process(90_000, io, &[Control::Constant(0.5)]);
    assert_eq!(d.part().at, 90_000);
    assert!(x.iter().all(|v| *v == 0.5));
}

/// A chorus or a phaser whose rate changed while it sounded, once quiet,
/// sounds as a fresh one at that rate on the same frames; reset, likewise.
#[test]
fn a_swept_part_once_quiet_or_reset_is_fresh_after_a_rate_change() {
    fn check<P: Part<Frame = [f32; 2]>>(name: &str, make: impl Fn() -> P) {
        let mut v: Vec<f32> = P::PARAMS.slice().iter().map(|p| p.default).collect();
        let mut d = Driven::new(make());
        let mut x: Vec<[f32; 2]> = signal(5, 1_000);
        d.process(0, Io::new(&mut x), &constants(&v));
        v[0] = 2.0;
        let mut x: Vec<[f32; 2]> = signal(6, 1_000);
        d.process(1_000, Io::new(&mut x), &constants(&v));
        let mut t = 2_000u64;
        while !d.quiet() && t < 10 * RATE as u64 {
            let mut s = [[0.0f32; 2]; 64];
            d.process(t, Io::new(&mut s), &constants(&v));
            t += 64;
        }
        let mut fresh = Driven::new(make());
        let (mut a, mut b): (Vec<[f32; 2]>, Vec<[f32; 2]>) = (signal(7, 4_000), signal(7, 4_000));
        d.process(t, Io::new(&mut a), &constants(&v));
        fresh.process(t, Io::new(&mut b), &constants(&v));
        assert_eq!(a, b, "{name}: woken is not fresh");
        let mut used = Driven::new(make());
        let mut x: Vec<[f32; 2]> = signal(5, 1_000);
        used.process(0, Io::new(&mut x), &constants(&v));
        v[0] = 3.0;
        let mut x: Vec<[f32; 2]> = signal(5, 1_000);
        used.process(1_000, Io::new(&mut x), &constants(&v));
        used.reset();
        let mut fresh = Driven::new(make());
        let (mut a, mut b): (Vec<[f32; 2]>, Vec<[f32; 2]>) = (signal(8, 4_000), signal(8, 4_000));
        used.process(5_000, Io::new(&mut a), &constants(&v));
        fresh.process(5_000, Io::new(&mut b), &constants(&v));
        assert_eq!(a, b, "{name}: reset is not fresh");
    }
    check("chorus", || Chorus::new(RATE));
    check("phaser", || Phaser::new(RATE));
}

/// A chorus at its longest delay and deepest sweep reaches the whole sweep
/// (0.04 s times 1.9), read off a ramp it delays (the reader is exact on
/// lines, so the delay is the ramp's lag).
#[test]
fn a_chorus_reaches_its_whole_sweep() {
    let mut c = Chorus::new(RATE);
    c.set(&[1.0, 1.0, 0.04, 0.0, 1.0]);
    let slope = 1e-5;
    let (mut most, mut least) = (0.0f32, f32::MAX);
    for t in 0..96_000usize {
        let x = slope * t as f32;
        let [y, _] = c.run([x, x]);
        if t > 8_000 {
            let lag = t as f32 - y / slope;
            most = most.max(lag);
            least = least.min(lag);
        }
    }
    let (deepest, shallowest) = (0.04 * 1.9 * RATE, 0.04 * 0.1 * RATE);
    assert!(
        (most - deepest).abs() < 4.0,
        "the tap reaches {most}, not {deepest}"
    );
    assert!(
        (least - shallowest).abs() < 4.0,
        "the tap reaches {least}, not {shallowest}"
    );
}

/// The reader takes any delay: no number, infinite, negative, past the ring;
/// each reads a sample the ring holds.
#[test]
fn the_reader_takes_any_delay() {
    let mut ring = Ring::<f32>::new(8);
    for v in 1..=8 {
        ring.push(v as f32);
    }
    for ago in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -3.0, 1e9] {
        let y = ring.read(ago);
        assert!((1.0..=8.0).contains(&y), "read({ago}) gave {y}");
    }
    assert_eq!(ring.read(f32::NAN), ring.read(1.0));
}

/// A new make-up gain glides in while a sound comes through with the key
/// silent (no step over 0.05 of full scale), and arrives within a tenth of a
/// second; with nothing coming through it has arrived at once.
#[test]
fn make_up_glides_while_a_sound_comes_through() {
    let mut c = Compressor::new(RATE);
    let mut v: Vec<f32> = Compressor::TABLE
        .slice()
        .iter()
        .map(|p| p.default)
        .collect();
    c.set(&v);
    let mut last = 0.5;
    let mut out = Vec::new();
    for t in 0..96_000 {
        if t == 1_000 {
            v[5] = 12.0;
            c.track(&v);
        }
        let [y, _] = c.run_keyed([0.5, 0.5], [0.0, 0.0]);
        assert!((y - last).abs() < 0.05, "frame {t}: from {last} to {y}");
        last = y;
        out.push(y);
    }
    // (A glide lands on its target once its step rounds to nothing.)
    assert!((out[95_999] - 0.5 * 10f32.powf(12.0 / 20.0)).abs() < 1e-6);
    let mut c = Compressor::new(RATE);
    v[5] = 0.0;
    c.set(&v);
    c.run([0.0, 0.0]);
    v[5] = 12.0;
    c.track(&v);
    let [y, _] = c.run_keyed([0.5, 0.5], [0.0, 0.0]);
    assert!((y - 0.5 * 10f32.powf(12.0 / 20.0)).abs() < 1e-6);
}

/// An echo of `TIME` comes back `TIME` later (its centroid: the reader is
/// exact on lines), at any time.
#[test]
fn an_echo_comes_back_after_its_time() {
    for time in [0.001, 0.01, 0.0125, 0.25] {
        let mut e = Echo::new(RATE);
        e.set(&[time, 0.0, 10.0, 20_000.0, 0.0]);
        let n = (time * RATE) as usize + 200;
        let y: Vec<f32> = (0..n)
            .map(|t| e.run(if t == 0 { [1.0, 1.0] } else { [0.0; 2] })[0])
            .collect();
        let (m, s) = y
            .iter()
            .enumerate()
            .fold((0.0f64, 0.0f64), |(m, s), (k, v)| {
                (m + k as f64 * f64::from(*v), s + f64::from(*v))
            });
        let at = m / s;
        assert!(
            (at - f64::from(time * RATE)).abs() < 1e-2,
            "{time} s came back at {at} frames"
        );
    }
}

/// A room's size is a block-rate parameter: set mid-tail it takes hold on
/// the next frame, every line read anew at its new length, and in a tail this
/// dense that is no click: around a step from 1 to 0.3 (64 frames either
/// side) the sound over 8 kHz is within 1 dB of the room left at 1, and no
/// step in it is larger than the tail's own. A smaller room answers a click
/// sooner.
#[test]
fn a_rooms_size_moves_at_block_rate_without_a_click() {
    let room = |size: f32| [2.0, 0.0, 0.8, 0.0, 0.5, 200.0, 0.0, size];
    let mut r = Reverb::new(RATE);
    r.set(&room(1.0));
    let mut noise = White::new(13);
    for _ in 0..4_800 {
        r.run([0.4 * noise.sample(), 0.4 * noise.sample()]);
    }
    for _ in 0..9_600 {
        r.run([0.0; 2]);
    }
    let pre: Vec<f32> = (0..64).map(|_| r.run([0.0; 2])[0]).collect();
    let mut held = r.clone();
    r.set(&room(0.3));
    let post: Vec<f32> = (0..64).map(|_| r.run([0.0; 2])[0]).collect();
    let kept: Vec<f32> = (0..64).map(|_| held.run([0.0; 2])[0]).collect();
    let top = |x: &[f32]| {
        let mut f = [Biquad::new(Mode::Highpass, RATE); 2];
        for g in &mut f {
            g.set(&[8_000.0, std::f32::consts::FRAC_1_SQRT_2, 0.0]);
        }
        let y: Vec<f32> = x
            .iter()
            .map(|v| f.iter_mut().fold(*v, |v, g| g.run(v)))
            .collect();
        rms(&y)
    };
    let around: Vec<f32> = pre.iter().chain(&post).copied().collect();
    let around_held: Vec<f32> = pre.iter().chain(&kept).copied().collect();
    let click = 20.0 * (top(&around) / top(&around_held)).log10();
    assert!(
        click < 1.0,
        "a click at the size change: {click} dB over 8 kHz"
    );
    let step = |y: &[f32]| {
        y.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max)
    };
    assert!(
        step(&around) <= 1.5 * step(&around_held),
        "a step at the size change: {} against {}",
        step(&around),
        step(&around_held)
    );
    let onset = |size: f32| {
        let mut r = Reverb::new(RATE);
        r.set(&room(size));
        (0..9_600)
            .position(|t| r.run(if t == 0 { [1.0; 2] } else { [0.0; 2] })[0].abs() > 1e-6)
            .unwrap_or(9_600)
    };
    assert!(onset(0.3) < onset(1.0) && onset(1.0) < onset(2.0));
}

/// A mono part heard at a scale: its input turned down by the factor, its
/// output up again (a nonlinear part measured in its quiet, linear range).
struct Scaled<P>(P, f32);

impl<P: Part<Frame = f32>> Part for Scaled<P> {
    type Frame = f32;
    const PARAMS: Table = P::PARAMS;
    const LATENCY: usize = P::LATENCY;
    fn set(&mut self, p: &[f32]) {
        self.0.set(p);
    }
    fn run(&mut self, x: f32) -> f32 {
        self.0.run(x * self.1) / self.1
    }
    fn reset(&mut self) {
        self.0.reset();
    }
    fn quiet(&self) -> bool {
        self.0.quiet()
    }
}

/// A crusher holds every sample to a multiple of its step (`2^(1 - BITS)`
/// of full scale, the nearest one) and changes it at most `RATE` times a
/// second, on frames the rate lays out from frame 0; at the full rate and 24
/// bits it is the input to within half a step.
#[test]
fn a_crusher_holds_to_its_steps_and_its_rate() {
    let x = signal::<f32>(14, 48_000);
    for (rate, bits) in [(8_000.0, 8.0), (3_000.0, 4.0), (441.0, 12.0)] {
        let mut c = Crush::new(RATE);
        c.set(&[rate, bits]);
        c.clock(0);
        let y: Vec<f32> = x.iter().map(|v| c.run(*v)).collect();
        let step = 2f32.powf(1.0 - bits);
        assert!(
            y.iter()
                .all(|v| ((v / step).round() * step - v).abs() <= 1e-6),
            "{rate} Hz, {bits} bits: off its steps"
        );
        let changes = y.windows(2).filter(|w| w[0] != w[1]).count();
        assert!(changes as f32 <= rate, "{changes} changes at {rate} Hz");
        for (t, v) in y.iter().enumerate() {
            let held = ((t as f64 * f64::from(rate) / f64::from(RATE)).floor() * f64::from(RATE)
                / f64::from(rate))
            .ceil() as usize;
            let from = (held..=t)
                .find(|f| {
                    let count = |g: usize| (g as f64 * f64::from(rate) / f64::from(RATE)).floor();
                    *f == 0 || count(*f) != count(*f - 1)
                })
                .unwrap_or(t);
            let want = (x[from] / step).round() * step;
            assert_eq!(*v, want, "{rate} Hz, {bits} bits, frame {t}");
        }
    }
    let mut c = Crush::new(RATE);
    c.set(&[RATE, 24.0]);
    let half = 2f32.powf(-24.0);
    assert!(x.iter().all(|v| (c.run(*v) - v).abs() <= half));
    // A rate swept down (mid-song, from the full rate to 3.2 kHz over two
    // seconds) never holds a sample longer than its slowest period lets it:
    // the holds follow the rate as it moves.
    let mut c = Crush::new(RATE);
    let n = 2 * RATE as usize;
    c.clock(400_000);
    let mut run = 0usize;
    let mut longest = 0usize;
    let mut last = f32::NAN;
    for t in 0..n {
        let along = t as f32 / n as f32;
        c.set(&[RATE + (3_200.0 - RATE) * along, 24.0]);
        let y = c.run(0.5 * (t as f32 * 0.37).sin());
        run = if y == last { run + 1 } else { 1 };
        longest = longest.max(run);
        last = y;
    }
    let most = (RATE / 3_200.0).ceil() as usize + 1;
    assert!(longest <= most, "held {longest} frames, at most {most}");
}

/// A phaser of no depth and no feedback, half mixed, is the input and its six
/// all-passes summed: it notches its centre (six quarter turns there are a
/// half turn) by over 30 dB, and leaves a tone five octaves under it within
/// 1 dB.
#[test]
fn a_phaser_notches_its_centre() {
    let gain = |freq: f32| {
        let mut p = Phaser::new(RATE);
        p.set(&[0.4, 0.0, 800.0, 0.0, 0.5]);
        let x = sine(RATE, freq, 96_000);
        let y: Vec<f32> = x.iter().map(|v| p.run([*v, *v])[0]).collect();
        tone(&y[48_000..], RATE, freq) / tone(&x[48_000..], RATE, freq)
    };
    let (centre, far) = (gain(800.0), gain(25.0));
    assert!(
        20.0 * centre.log10() < -30.0,
        "the centre: {} dB",
        20.0 * centre.log10()
    );
    assert!(
        (20.0 * far.log10()).abs() < 1.0,
        "far under: {} dB",
        20.0 * far.log10()
    );
}

/// An ensemble of no amount is its input exactly; at full amount it makes a
/// mono pad wide (the sides differ by more than a tenth of its level) and
/// keeps each side within 3 dB of the input's level.
#[test]
fn an_ensemble_makes_a_mono_pad_wide() {
    let x = signal::<f32>(15, 48_000);
    let mut none = Ensemble::new(RATE);
    none.set(&[0.0, 0.5]);
    assert!(x.iter().all(|v| none.run([*v, *v]) == [*v, *v]));
    let mut full = Ensemble::new(RATE);
    full.set(&[1.0, 1.0]);
    let (l, r): (Vec<f32>, Vec<f32>) = x
        .iter()
        .map(|v| full.run([*v, *v]))
        .map(|[l, r]| (l, r))
        .unzip();
    let side: Vec<f32> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a - b)).collect();
    let level = rms(&x[4_800..]);
    assert!(rms(&side[4_800..]) > 0.1 * level, "not wide");
    for out in [&l, &r] {
        let db = 20.0 * (rms(&out[4_800..]) / level).log10();
        assert!(db.abs() < 3.0, "a side at {db} dB");
    }
}

/// A follower in its RMS mode (its attack and release alike) settles on a
/// sine's RMS, its amplitude over root two, within 5 %; in its peak mode
/// (a fast attack, a slow release) on its amplitude.
#[test]
fn a_follower_follows_rms_or_peak_as_its_mode_says() {
    for (mode, times, want) in [
        (1.0, [0.2, 0.2], 0.5 / 2f32.sqrt()),
        (0.0, [0.000_2, 2.0], 0.5),
    ] {
        let mut f = Follower::new(RATE);
        f.set(&[times[0], times[1], mode]);
        let x = sine(RATE, 1_000.0, 96_000);
        let mut levels = Vec::new();
        for v in &x {
            f.run([0.5 * v, 0.5 * v]);
            levels.push(f.signal());
        }
        let settled = mean(&levels[48_000..]);
        assert!(
            (settled / want - 1.0).abs() < 0.05,
            "mode {mode}: {settled} not {want}"
        );
    }
}

/// The side's gain at `freq` (a side tone of 0.5) of a stereo part set to `v`.
fn side_gain_of<P: Part<Frame = [f32; 2]>>(make: impl Fn() -> P, v: &[f32], freq: f32) -> f32 {
    let mut p = make();
    p.set(v);
    let x = sine(RATE, freq, 96_000);
    let side: Vec<f32> = x
        .iter()
        .map(|s| p.run([0.5 * s, -0.5 * s]))
        .map(|[l, r]| 0.5 * (l - r))
        .collect();
    tone(&side[48_000..], RATE, freq) / 0.5
}

/// A drive and a width sum coherently with their dry twins. A neutral drive
/// (drive 0) is its twin bit for bit, and so is a neutral width (width 1, no
/// widening), so a twin beside either is twice the twin, at the crossover as
/// everywhere. Half mixed with its twin (`WetDry`), a neutral drive or width
/// is flat from 20 Hz to 16 kHz within 0.02 dB, the crossover included; at
/// full drive, and at width 0 and 2, the half mix has no notch at the
/// crossover (it is no quieter there than either side of it, less half a dB).
#[test]
fn a_drive_and_a_width_sum_coherently_with_their_dry_twins() {
    let x: Vec<f32> = signal(21, 9_600);
    let mut drive = Drive::new(RATE);
    let mut twin = drive.twin();
    drive.set(&[0.0, 150.0, 0.0]);
    twin.set(&[0.0, 150.0, 0.0]);
    for v in &x {
        assert_eq!(
            drive.run(*v),
            twin.run(*v),
            "a neutral drive is not its twin"
        );
    }
    let xs: Vec<[f32; 2]> = signal(22, 9_600);
    let mut width = Width::new(RATE);
    let mut twin = width.twin();
    width.set(&[1.0, 150.0, 0.0, 1.0]);
    twin.set(&[1.0, 150.0, 0.0, 1.0]);
    for v in &xs {
        assert_eq!(
            width.run(*v),
            twin.run(*v),
            "a neutral width is not its twin"
        );
    }
    let wet_drive = || WetDry::new(Drive::new(RATE));
    let wet_width = || WetDry::new(Width::new(RATE));
    for freq in [
        20.0, 75.0, 140.0, 150.0, 160.0, 300.0, 1_000.0, 5_000.0, 16_000.0,
    ] {
        let g = gain_of(wet_drive, &[0.0, 150.0, 0.0, 0.5], freq, 0.5);
        assert!(
            db(g).abs() < 0.02,
            "drive, half mixed, at {freq} Hz: {} dB",
            db(g)
        );
        let g = side_gain_of(wet_width, &[1.0, 150.0, 0.0, 1.0, 0.5], freq);
        assert!(
            db(g).abs() < 0.02,
            "width, half mixed, at {freq} Hz: {} dB",
            db(g)
        );
    }
    let no_notch = |name: &str, g: &dyn Fn(f32) -> f32| {
        let (at, below, above) = (g(150.0), g(75.0), g(300.0));
        assert!(
            db(at) > db(below.min(above)) - 0.5,
            "{name}: {} dB at the crossover, {} under, {} over",
            db(at),
            db(below),
            db(above)
        );
    };
    no_notch("full drive, half mixed", &|f| {
        gain_of(wet_drive, &[1.0, 150.0, 0.0, 0.5], f, 0.001)
    });
    no_notch("width 0, half mixed", &|f| {
        side_gain_of(wet_width, &[0.0, 150.0, 0.0, 1.0, 0.5], f)
    });
    no_notch("width 2, half mixed", &|f| {
        side_gain_of(wet_width, &[2.0, 150.0, 0.0, 1.0, 0.5], f)
    });
}

/// A part with a block-rate value that sounds it.
struct BlockProbe {
    v: f32,
}

crate::params!(BlockProbe {
    V: Ratio = Block(0.0, 1.0, 0.0),
});

impl Part for BlockProbe {
    type Frame = f32;
    const PARAMS: Table = BlockProbe::TABLE;
    fn set(&mut self, p: &[f32]) {
        self.v = p.first().copied().unwrap_or(f32::NAN);
    }
    fn run(&mut self, _: f32) -> f32 {
        self.v
    }
    fn reset(&mut self) {}
    fn quiet(&self) -> bool {
        true
    }
}

/// An onset is no control boundary: a block-rate value given as a signal is
/// its first frame's for the whole call, with onsets in it or not.
#[test]
fn an_onset_is_no_control_boundary() {
    let step: Vec<f32> = (0..16).map(|t| if t == 0 { 0.0 } else { 1.0 }).collect();
    let mut c = [Control::Constant(0.0)];
    if let Some(slot) = c.get_mut(usize::from(BlockProbe::V.index())) {
        *slot = Control::Signal(&step);
    }
    for onsets in [&[][..], &[1usize][..], &[0, 1, 5, 15][..]] {
        let mut d = Driven::new(BlockProbe { v: f32::NAN });
        let mut x = vec![0.0f32; 16];
        let io = Io {
            frames: &mut x,
            key: None,
            signal: None,
            onsets: onsets.iter().map(|at| Onset {
                at: *at,
                velocity: 1.0,
            }),
        };
        d.process(0, io, &c);
        assert!(
            x.iter().all(|v| *v == 0.0),
            "onsets at {onsets:?} cut the block value: {x:?}"
        );
    }
}

/// A compressor is quiet only when nothing comes through it either: with a
/// sound coming through and its key silent it is not quiet, and once quiet
/// (after silence) a new make-up is there at once, as in a fresh one.
#[test]
fn a_compressor_with_sound_coming_through_is_not_quiet() {
    let mut d = Driven::new(Compressor::new(RATE));
    let silent_key = [[0.0f32; 2]; 64];
    let mut sounding = [[0.5f32, 0.5]; 64];
    let mut io = Io::new(&mut sounding);
    io.key = Some(&silent_key);
    d.process(0, io, &[]);
    assert!(!d.quiet(), "quiet with sound coming through");
    let mut x = vec![[0.0f32; 2]; 64];
    d.process(64, Io::new(&mut x), &[]);
    assert!(d.quiet(), "not quiet after silence");
}

/// A room that says it is quiet has been emptied: resized (shrunk, then grown)
/// with nothing fed, it stays quiet and silent; one still sounding below the
/// stillness threshold is not quiet until it is emptied.
#[test]
fn a_quiet_room_is_an_empty_one_whatever_its_size() {
    let room = |size: f32| [0.1, 0.3, 0.8, 0.0, 0.5, 200.0, 0.0, size];
    let mut r = Reverb::new(RATE);
    r.set(&room(2.0));
    let mut noise = White::new(3);
    for _ in 0..4_800 {
        r.run([0.5 * noise.sample(), 0.5 * noise.sample()]);
    }
    let mut tried = 0;
    for t in 0..200_000 {
        r.run([0.0; 2]);
        if t % 512 == 0 {
            let mut small = r.clone();
            small.set(&room(0.1));
            if small.quiet() {
                small.set(&room(2.0));
                assert!(
                    (0..48_000).all(|_| small.run([0.0; 2]) == [0.0; 2]) && small.quiet(),
                    "quiet when shrunk, then sounded old rings when grown"
                );
                tried += 1;
            }
        }
    }
    assert!(tried > 0 && r.quiet(), "never quiet");
    // An empty room frozen and fed sound stays empty.
    let mut v = room(1.0);
    v[6] = 1.0;
    let mut frozen = Reverb::new(RATE);
    frozen.set(&v);
    assert!((0..4_800).all(|_| frozen.run([0.5, -0.5]) == [0.0; 2]) && frozen.quiet());
}

/// A size changed while frozen leaves the frozen tail as it was (bit for bit
/// a frozen room left alone), and takes hold on unfreezing with no click: the
/// band over 8 kHz around the unfreeze within 1 dB of unfreezing at the old
/// size.
#[test]
fn a_size_changed_while_frozen_takes_hold_on_unfreezing() {
    let room = |size: f32, freeze: f32| [2.0, 0.0, 0.8, 0.0, 0.0, 200.0, freeze, size];
    let mut r = Reverb::new(RATE);
    r.set(&room(1.0, 0.0));
    let mut noise = White::new(4);
    for _ in 0..4_800 {
        r.run([0.4 * noise.sample(), 0.4 * noise.sample()]);
    }
    r.set(&room(1.0, 1.0));
    for _ in 0..4_800 {
        r.run([0.0; 2]);
    }
    let (mut moved, mut kept) = (r.clone(), r.clone());
    moved.set(&room(0.5, 1.0));
    for _ in 0..9_600 {
        assert_eq!(
            moved.run([0.0; 2]),
            kept.run([0.0; 2]),
            "frozen, the size was heard"
        );
    }
    let pre: Vec<f32> = (0..64).map(|_| moved.run([0.0; 2])[0]).collect();
    for _ in 0..64 {
        kept.run([0.0; 2]);
    }
    moved.set(&room(0.5, 0.0));
    kept.set(&room(1.0, 0.0));
    let post: Vec<f32> = (0..64).map(|_| moved.run([0.0; 2])[0]).collect();
    let still: Vec<f32> = (0..64).map(|_| kept.run([0.0; 2])[0]).collect();
    let top = |x: &[f32]| {
        let mut f = [Biquad::new(Mode::Highpass, RATE); 2];
        for g in &mut f {
            g.set(&[8_000.0, std::f32::consts::FRAC_1_SQRT_2, 0.0]);
        }
        let y: Vec<f32> = x
            .iter()
            .map(|v| f.iter_mut().fold(*v, |v, g| g.run(v)))
            .collect();
        rms(&y)
    };
    let a: Vec<f32> = pre.iter().chain(&post).copied().collect();
    let b: Vec<f32> = pre.iter().chain(&still).copied().collect();
    let click = 20.0 * (top(&a) / top(&b)).log10();
    assert!(
        click < 1.0,
        "a click on unfreezing at a new size: {click} dB over 8 kHz"
    );
}

/// A phaser's depth and feedback moved every frame (at half the rate, a
/// quarter, an eighth, and at random), its centre high and its sweep fast,
/// on noise for a second: every sample a number, none over 100.
#[test]
fn a_phaser_under_hostile_modulation_stays_bounded() {
    let mut random = White::new(23);
    let wild: Vec<f32> = (0..48_001)
        .map(|_| (0.5 + random.sample()).clamp(0.0, 1.0))
        .collect();
    let rates: [Box<dyn Fn(usize) -> f32>; 4] = [
        Box::new(|t| (t % 2) as f32),
        Box::new(|t| ((t / 2) % 2) as f32),
        Box::new(|t| ((t / 4) % 2) as f32),
        Box::new(|t| wild.get(t).copied().unwrap_or(0.5)),
    ];
    for (k, at) in rates.iter().enumerate() {
        let depth: Vec<f32> = (0..48_000).map(at).collect();
        let feedback: Vec<f32> = (0..48_000).map(|t| -0.9 + 1.8 * at(t + 1)).collect();
        let mut d = Driven::new(Phaser::new(RATE));
        let mut x: Vec<[f32; 2]> = signal(24, 48_000);
        for (q, chunk) in x.chunks_mut(64).enumerate() {
            let s = q * 64..q * 64 + chunk.len();
            let c = [
                Control::Constant(10.0),
                Control::Signal(&depth[s.clone()]),
                Control::Constant(4_000.0),
                Control::Signal(&feedback[s]),
                Control::Constant(1.0),
            ];
            d.process((q * 64) as u64, Io::new(chunk), &c);
        }
        let peak = x.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(
            x.iter().flatten().all(|v| v.is_finite()) && peak < 100.0,
            "modulation {k}: peak {peak}"
        );
    }
}

/// `Part::reset` alone (no driver, no new setting after it) makes a swept
/// part fresh: a chorus and a phaser whose rate changed while they sounded,
/// reset, are a fresh one set alike, on the same frames.
#[test]
fn a_reset_alone_makes_a_swept_part_fresh() {
    fn check<P: Part<Frame = [f32; 2]>>(name: &str, make: impl Fn() -> P) {
        let mut v: Vec<f32> = P::PARAMS.slice().iter().map(|p| p.default).collect();
        let mut used = make();
        used.set(&v);
        used.clock(0);
        let x: Vec<[f32; 2]> = signal(25, 2_000);
        for f in &x[..1_000] {
            used.run(*f);
        }
        v[0] = 3.0;
        used.set(&v);
        for f in &x[1_000..] {
            used.run(*f);
        }
        used.reset();
        let mut fresh = make();
        fresh.set(&v);
        used.clock(10_000);
        fresh.clock(10_000);
        for f in &x {
            assert_eq!(
                used.run(*f),
                fresh.run(*f),
                "{name}: reset alone is not fresh"
            );
        }
    }
    check("chorus", || Chorus::new(RATE));
    check("phaser", || Phaser::new(RATE));
}
