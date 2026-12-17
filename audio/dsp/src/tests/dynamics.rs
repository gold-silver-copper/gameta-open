//! The compressor, the limiter and the master they make.

use super::*;
use crate::*;

/// A linear level in dB, as the parts take their thresholds and ceilings.
fn db_of(x: f32) -> f32 {
    20.0 * x.log10()
}

/// The ceiling a part set to `db` holds: the same sum it works out.
fn ceiling_of(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// A compressor set to a linear `threshold`, `ratio`, `attack`, `release`
/// and a soft knee `knee` dB wide.
fn comp(threshold: f32, ratio: f32, attack: f32, release: f32, knee: f32) -> Compressor {
    let mut c = Compressor::new(RATE);
    c.set(&[db_of(threshold), ratio, attack, release, knee, 0.0]);
    c
}

/// The gain `comp` applies with its key at `level`: what it makes of full scale.
fn gain(comp: &mut Compressor, level: f32) -> f32 {
    comp.run_keyed([1.0, 1.0], [level, level])[0]
}

/// A limiter at `rate` holding `db`.
fn limiter_at(rate: f32, db: f32) -> Limiter {
    let mut l = Limiter::new(rate);
    l.set(&[db, 0.05]);
    l
}

/// A master at `rate` set to `s`.
fn master_at(rate: f32, s: MasterSettings) -> Master {
    let mut m = crate::master(rate);
    m.set(&s.values());
    m
}

/// One stereo frame through a master.
fn run(m: &mut Master, l: f32, r: f32) -> (f32, f32) {
    let [l, r] = m.run([l, r]);
    (l, r)
}

#[test]
fn a_compressor_turns_down_what_is_over_its_threshold_by_its_ratio() {
    let mut rand = Rand::new(10);
    for _ in 0..50 {
        let (threshold, ratio) = (rand.in_(0.05, 0.8), rand.in_(1.0, 20.0));
        let mut comp = comp(threshold, ratio, 0.002, 0.05, 0.0);
        // Under the threshold nothing happens.
        let quiet = rand.in_(0.0, 0.99 * threshold);
        assert!((0..2000).all(|_| gain(&mut comp, quiet) == 1.0));
        // Over it, the level comes out `ratio` times nearer the threshold
        // (in dB), once the attack has passed.
        let loud = threshold * rand.in_(1.1, 10.0);
        let gains = take(4800, || gain(&mut comp, loud));
        assert!(gains.windows(2).all(|w| w[1] <= w[0] && w[1] > 0.0));
        let out_db = 20.0 * (loud * gains[4799] / threshold).log10();
        let in_db = 20.0 * (loud / threshold).log10();
        assert!(
            (out_db - in_db / ratio).abs() < 0.05,
            "ratio {ratio}: {in_db} dB over came out {out_db} dB over"
        );
        // Let go, it comes back.
        let back = take(48_000, || gain(&mut comp, 0.0));
        assert!(back.windows(2).all(|w| w[1] >= w[0]) && back[47_999] == 1.0);
    }
}

/// "No sample leaves louder than `CEILING`", whatever comes in.
#[test]
fn nothing_leaves_a_limiter_over_its_ceiling() {
    let mut rand = Rand::new(11);
    for (rate, db) in [
        (RATE, -1.0),
        (RATE, -6.0),
        (RATE, -20.0),
        (RATE, 0.0),
        (96_000.0, -10.0),
    ] {
        let ceiling = ceiling_of(db);
        let mut limiter = limiter_at(rate, db);
        let mut size = 0.1;
        for i in 0..300_000 {
            // Quiet stretches, loud stretches, single spikes.
            if i % 1500 == 0 {
                size = [0.01, 0.3, 1.0, 5.0, 300.0][rand.below(5)];
            }
            let spike = if rand.below(4000) == 0 {
                rand.wild(-1e4, 1e4)
            } else {
                0.0
            };
            let [l, r] = limiter.run([
                size * rand.in_(-1.0, 1.0) + spike,
                size * rand.in_(-1.0, 1.0),
            ]);
            assert!(
                l.abs() <= ceiling && r.abs() <= ceiling,
                "sample {i}: ({l}, {r}) over {ceiling}"
            );
        }
    }
}

/// The look-ahead is the latency: a limiter has turned the whole of a loud
/// wave down before its first peak leaves, not only its tops, so from that
/// peak on every sample is the input of `LATENCY` frames before at most
/// `ceiling / peak` times as loud (the clamp at the end shapes nothing).
#[test]
fn a_limiter_turns_a_loud_wave_down_before_its_first_peak_leaves() {
    let (start, n, peak) = (2_000, 9_600, 4.0);
    let ceiling = ceiling_of(-1.0);
    let mut limiter = limiter_at(RATE, -1.0);
    let late = Limiter::LATENCY;
    let x: Vec<f32> = (0..start + n + late)
        .map(|t| match t.checked_sub(start) {
            Some(k) if k < n => peak * (std::f32::consts::TAU * 1_000.0 * k as f32 / RATE).sin(),
            _ => 0.0,
        })
        .collect();
    let y: Vec<f32> = x.iter().map(|v| limiter.run([*v; 2])[0]).collect();
    // (A quarter of a 1 kHz period at 48 kHz: the first peak.)
    for t in start + 12..start + n {
        let most = x[t].abs() * ceiling / peak;
        assert!(
            y[t + late].abs() <= most * 1.001 + 1e-6,
            "frame {t}: {} over {most}",
            y[t + late]
        );
    }
}

/// A band of distorted guitars at its worst: a chord driven flat against
/// full scale (`drive` times over it), which reaches well over its
/// samples between them. `n` samples at `rate`, the last 200 silent.
fn clipped_chord(rate: f32, drive: f32, n: usize) -> Vec<f32> {
    let notes = [82.41, 123.47, 164.81, 207.65, 1318.5, 3520.0, 6271.9];
    (0..n)
        .map(|i| {
            let t = i as f32 / rate;
            let sum: f32 = notes
                .iter()
                .map(|f| (std::f32::consts::TAU * f * t).sin())
                .sum();
            if i + 200 < n {
                (drive * sum).clamp(-1.0, 1.0)
            } else {
                0.0
            }
        })
        .collect()
}

/// Tones all through the band a true peak is read in (up to 0.45 of the
/// rate), each at its own level and start, coming in and going out over a
/// hundredth of a second: `n` samples that reach about `size`.
fn tones(rand: &mut Rand, rate: f32, size: f32, n: usize) -> Vec<f32> {
    let parts: Vec<(f32, f32, f32)> = (0..6)
        .map(|k| {
            let top = [0.02, 0.1, 0.25, 0.4, 0.45, 0.45][k];
            (
                rand.in_(0.5 * top, top),
                rand.in_(0.3, 1.0),
                rand.in_(0.0, std::f32::consts::TAU),
            )
        })
        .collect();
    let fade = 0.01 * rate;
    (0..n)
        .map(|i| {
            let sum: f32 = parts
                .iter()
                .map(|(f, amp, start)| amp * (start + std::f32::consts::TAU * f * i as f32).sin())
                .sum();
            size / 3.0 * sum * (i.min(n - 1 - i) as f32 / fade).min(1.0)
        })
        .collect()
}

/// What leaves `limiter` given `l` and `r`, and then silence until it is
/// empty.
fn limited(limiter: &mut Limiter, l: &[f32], r: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let late = Limiter::LATENCY + 100;
    let silence = std::iter::repeat_n((0.0, 0.0), late);
    let frames = l.iter().copied().zip(r.iter().copied());
    frames
        .chain(silence)
        .map(|(l, r)| {
            let [l, r] = limiter.run([l, r]);
            (l, r)
        })
        .unzip()
}

/// "Sound up to 0.45 of the rate leaves at or under `CEILING` between its
/// samples too", read by a meter that is not the limiter's own
/// ([`reference_peak`]).
#[test]
fn nothing_leaves_a_limiter_over_its_ceiling_between_samples() {
    let mut rand = Rand::new(14);
    for (rate, db) in [
        (44_100.0, -1.0),
        (RATE, -1.0),
        (RATE, -12.0),
        (RATE, -6.0),
        (96_000.0, -3.0),
    ] {
        let ceiling = ceiling_of(db);
        let held = |name: &str, l: &[f32], r: &[f32]| {
            let mut limiter = limiter_at(rate, db);
            let (l, r) = limited(&mut limiter, l, r);
            let leaves = reference_peak(&l).max(reference_peak(&r));
            assert!(
                leaves <= ceiling,
                "{name} at {rate} Hz: a true peak of {leaves} left a ceiling of {ceiling}"
            );
            leaves
        };
        // A tone at the top of the band whose every crest lies midway
        // between two samples, just over the ceiling and far over it.
        for amp in [1.012 * ceiling, 4.0 * ceiling] {
            let tone: Vec<f32> = (0..3000)
                .map(|i: usize| {
                    let fade = (i.min(2999 - i) as f32 / 480.0).min(1.0);
                    fade * amp * (0.9 * std::f32::consts::PI * (i as f32 - 0.5)).cos()
                })
                .collect();
            held("a tone at 0.45 of the rate", &tone, &tone);
        }
        // Tones all through the band, soft, at the ceiling and far over, a
        // different sound each side.
        for size in [0.5 * ceiling, ceiling, 2.0 * ceiling, 8.0 * ceiling] {
            let (l, r) = (
                tones(&mut rand, rate, size, 6000),
                tones(&mut rand, rate, size, 6000),
            );
            let leaves = held("tones", &l, &r);
            // (It is a limiter still: what is over leaves near the ceiling.)
            assert!(size < 2.0 * ceiling || leaves > 0.9 * ceiling, "{leaves}");
        }
        // The clipped chord, which is 2.5 to 4 dB over its own samples
        // between them, the level changing at once now and then.
        let chord = clipped_chord(rate, 4.0, 12_000);
        let over = reference_peak(&chord) / peak(&chord);
        assert!(
            over > 1.25,
            "the chord is only {over} times over its samples"
        );
        let stepped: Vec<f32> = chord
            .iter()
            .enumerate()
            .map(|(i, v)| [0.5, 6.0, 1.0, 1.2][i / 3000 % 4] * v)
            .collect();
        let leaves = held("a clipped chord", &stepped, &chord);
        assert!(leaves > 0.9 * ceiling, "{leaves}");
        // A peak on one side while the other holds one of its own: the gain
        // they share, falling for the first, lifts nothing of the second.
        let mut left = vec![0.0; 400];
        left.splice(100..104, [0.2, 1.0, 1.0, 0.2].map(|v| v * ceiling / 0.89));
        for at in (96..112).chain([248]) {
            let mut right = vec![0.0; 400];
            right[at] = 2.0;
            held("a peak on the other side", &left, &right);
        }
    }
}

/// "White noise leaves up to 0.25 dB over": what the limiter does not
/// promise (what lies above the band is read low), held to what it says.
#[test]
fn what_a_limiter_does_not_hold_between_samples_is_as_far_over_as_it_says() {
    let mut rand = Rand::new(15);
    let noise = take(12_000, || 3.0 * rand.in_(-1.0, 1.0));
    let mut limiter = limiter_at(RATE, -1.0);
    let (heard, _) = limited(&mut limiter, &noise, &noise);
    let over = reference_peak(&heard);
    assert!(over <= ceiling_of(-1.0) * 1.03, "white noise: {over}");
}

#[test]
fn a_limiter_leaves_quiet_sound_alone_and_bends_loud_sound_smoothly() {
    let db = db_of(0.8);
    let mut limiter = limiter_at(RATE, db);
    let late = Limiter::LATENCY;
    // Under the ceiling the sound comes out as it went in, `LATENCY` late.
    let x = sine(RATE, 440.0, 10_000);
    let (l, r) = take2(10_000, {
        let mut i = 0;
        let x = x.clone();
        move || {
            i += 1;
            let [l, r] = limiter.run([0.7 * x[i - 1], -0.35 * x[i - 1]]);
            (l, r)
        }
    });
    assert!(peak(&l[..late]) == 0.0);
    for i in late..10_000 {
        assert_eq!((l[i], r[i]), (0.7 * x[i - late], -0.35 * x[i - late]));
    }
    // One loud peak: the gain is already down when the peak arrives, both
    // sides share it (the image doesn't move), it never jumps, and it
    // comes back afterwards.
    let mut limiter = limiter_at(RATE, db);
    let input = |i: usize| if i == 5000 { 4.0 } else { 0.4 };
    let (l, r) = take2(40_000, {
        let mut i = 0;
        move || {
            i += 1;
            let [l, r] = limiter.run([input(i - 1), 0.2]);
            (l, r)
        }
    });
    let ceiling = ceiling_of(db);
    // (The peak leaves at the ceiling or the little under it that the
    // sound between its samples is allowed for.)
    assert!(l[5000 + late] <= ceiling && l[5000 + late] > 0.96 * ceiling);
    assert_near(r[5000 + late], 0.2 * l[5000 + late] / 4.0, 1.001);
    // (It starts down once the peak is read, which is some frames after it
    // came in, and has the whole look-ahead to fall in.)
    let starts = late + r[late..].iter().position(|v| *v < 0.2).unwrap_or(0);
    assert!((5000..=5000 + late - 128).contains(&starts), "{starts}");
    assert!(r[5000 + late - 10] < 0.1, "the gain falls before the peak");
    assert!(
        r[late..]
            .windows(2)
            .all(|w| (w[1] - w[0]).abs() < 0.2 / 60.0)
    );
    assert!(r[5000 + late..].windows(2).all(|w| w[1] >= w[0]));
    assert_near(r[39_999], 0.2, 1.001);
}

/// "It bends from no compression to its ratio over that many dB about the
/// threshold": under the knee it does nothing, over it it presses by its
/// ratio as a hard knee does, and at the threshold it is part way there: a
/// quarter of the knee's width times what the ratio takes, halved (the
/// quadratic's middle).
#[test]
fn a_soft_knee_bends_from_nothing_to_the_ratio() {
    let settle = |comp: &mut Compressor, level: f32| {
        for _ in 0..20_000 {
            gain(comp, level);
        }
        crate::measure::amp_db(gain(comp, level))
    };
    let hard = || comp(0.25, 4.0, 0.001, 0.01, 0.0);
    let soft = || comp(0.25, 4.0, 0.001, 0.01, 12.0);
    let db = |x: f32| 10f32.powf(x / 20.0);
    // Well under the knee: nothing; well over it: what the ratio says.
    assert!(settle(&mut soft(), 0.25 * db(-7.0)).abs() < 1e-4);
    let (h, s) = (
        settle(&mut hard(), 0.25 * db(12.0)),
        settle(&mut soft(), 0.25 * db(12.0)),
    );
    assert!((s - h).abs() < 0.01 && (h + 9.0).abs() < 0.01, "{s} {h}");
    // At the threshold: (1/4 - 1) * 6^2 / 24 = -1.125 dB, where a hard knee
    // has not started.
    let at = settle(&mut soft(), 0.25);
    assert!((at + 1.125).abs() < 0.01, "{at}");
    assert!(settle(&mut hard(), 0.25).abs() < 1e-4);
    // Smooth across it: no step between neighbouring levels.
    let mut last = 0.0;
    for k in 0..=40 {
        let g = settle(&mut soft(), 0.25 * db(-8.0 + 0.4 * k as f32));
        assert!(
            g <= last + 1e-4 && last - g < 0.35,
            "at {k}: {last} then {g}"
        );
        last = g;
    }
}

/// The master's clip: at no drive the master passes quiet sound exactly as a
/// straight line does (twice the input, twice the output, its shape
/// untouched); driven, a loud mix's peaks are rounded into its body (its
/// crest falls) and nothing leaves over the ceiling, between samples too.
#[test]
fn the_masters_clip_is_nothing_undriven_and_rounds_peaks_driven() {
    let open = MasterSettings {
        ratio: 1.0,
        ..MasterSettings::BAND
    };
    let n = 48_000;
    let hits: Vec<f32> = {
        // A tone with a hit four times louder every tenth of a second.
        let x = sine(RATE, 220.0, n);
        x.iter()
            .enumerate()
            .map(|(i, v)| v * if i % 4800 < 300 { 0.9 } else { 0.2 })
            .collect()
    };
    let through = |s: MasterSettings, gain: f32| {
        let mut master = master_at(RATE, s);
        let late = Master::LATENCY;
        let mut out: Vec<f32> = hits
            .iter()
            .map(|x| run(&mut master, gain * x, gain * x).0)
            .collect();
        out.extend((0..late).map(|_| run(&mut master, 0.0, 0.0).0));
        out.split_off(late)
    };
    let quiet = through(open, 0.25);
    let twice = through(open, 0.5);
    for (a, b) in quiet.iter().zip(&twice).skip(4800) {
        assert!((2.0 * a - b).abs() < 1e-5, "{a} and {b}");
    }
    let crest = |x: &[f32]| crate::measure::amp_db(peak(x) / rms(x));
    let (plain, driven) = (
        through(open, 3.0),
        through(MasterSettings { drive: 1.0, ..open }, 3.0),
    );
    assert!(
        crest(&driven) < crest(&plain) - 1.5,
        "crest {} driven, {} not",
        crest(&driven),
        crest(&plain)
    );
    assert!(reference_peak(&driven) <= ceiling_of(open.ceiling_db));
}

#[test]
fn the_master_keeps_any_mix_under_the_ceiling_and_takes_its_offset() {
    let s = MasterSettings::BAND;
    let ceiling = ceiling_of(s.ceiling_db);
    let rate = RATE;
    assert_eq!(Master::LATENCY, crate::resample::DELAY + Limiter::LATENCY);
    for level in [0.12, 0.9] {
        let mut master = master_at(rate, s);
        let n = 6 * rate as usize;
        let x = sine(rate, 110.0, n);
        let mut noise = White::new(3);
        // A tone and some hiss, the right side a little quieter, with an
        // offset no speaker should be sent.
        let (l, r) = take2(n, {
            let mut i = 0;
            move || {
                i += 1;
                let v = level * (0.8 * x[i - 1] + 0.2 * noise.sample());
                run(&mut master, v + 0.05, 0.7 * v + 0.05)
            }
        });
        assert!(peak(&l) <= ceiling && peak(&r) <= ceiling);
        let end = &l[n - rate as usize..];
        assert!(
            mean(end).abs() < 0.002,
            "the offset is still there: {}",
            mean(end)
        );
        // The sides keep their balance.
        assert_near(rms(&r[n - rate as usize..]) / rms(end), 0.7, 1.02);
    }
}

/// The band's master, whatever is sent into it, leaves no true peak over its
/// ceiling (-1 dB), read by a meter that is not its own.
#[test]
fn nothing_leaves_the_master_over_its_ceiling_between_samples() {
    let s = MasterSettings {
        drive: 0.6,
        ..MasterSettings::BAND
    };
    let ceiling = ceiling_of(s.ceiling_db);
    for rate in [44_100.0, RATE] {
        let n = 16_000;
        // Guitars either side, each driven flat, the band well over the
        // ceiling: soft, then loud, then far too loud.
        let (left, right) = (clipped_chord(rate, 4.0, n), clipped_chord(rate, 9.0, n));
        let mut master = master_at(rate, s);
        let late = Master::LATENCY + 100;
        let (l, r) = take2(n + late, {
            let mut i = 0;
            move || {
                i += 1;
                let level = [0.3, 1.0, 1.0, 3.0][(4 * (i - 1) / n).min(3)];
                let at = |x: &[f32]| x.get(i - 1).copied().unwrap_or(0.0);
                run(&mut master, level * at(&left), -level * at(&right))
            }
        });
        let leaves = reference_peak(&l).max(reference_peak(&r));
        assert!(
            leaves <= ceiling,
            "at {rate} Hz a true peak of {leaves} left the master: {:.2} dB over its ceiling",
            crate::measure::amp_db(leaves / ceiling)
        );
        assert!(leaves > 0.9 * ceiling);
    }
}

#[test]
fn the_master_takes_new_settings_without_a_click() {
    // Loud enough that the glue is working. The same settings set again
    // change nothing: no state is thrown away, so nothing jumps.
    let (mut a, mut b) = (
        master_at(RATE, MasterSettings::BAND),
        master_at(RATE, MasterSettings::BAND),
    );
    for i in 0..48_000 {
        let x = 0.8 * (i as f32 * 0.02).sin();
        if i % 1000 == 77 {
            b.set(&MasterSettings::BAND.values());
        }
        assert_eq!(run(&mut a, x, -x), run(&mut b, x, -x), "sample {i}");
    }
    // Any settings at any time: its ceiling holds from that sample on.
    let mut rand = Rand::new(13);
    let mut master = master_at(RATE, MasterSettings::BAND);
    let mut ceiling = ceiling_of(MasterSettings::BAND.ceiling_db);
    for i in 0..200_000 {
        if i % 10_000 == 9_999 {
            let s = MasterSettings {
                low_cut: rand.wild(10.0, 80.0),
                shelf_hz: rand.wild(40.0, 300.0),
                shelf_db: rand.in_(-6.0, 6.0),
                glue_db: rand.in_(-20.0, 0.0),
                ratio: rand.in_(1.0, 8.0),
                makeup_db: rand.in_(-6.0, 12.0),
                knee: rand.in_(0.0, 12.0),
                drive: rand.in_(0.0, 1.0),
                ceiling_db: rand.in_(-10.0, 0.0),
            };
            master.set(&s.values());
            ceiling = ceiling_of(s.ceiling_db);
        }
        let x = 2.0 * (i as f32 * 0.02).sin();
        let (l, r) = run(&mut master, x, 0.5 * x);
        assert!(
            l.abs() <= ceiling && r.abs() <= ceiling,
            "sample {i}: ({l}, {r}) over {ceiling}"
        );
    }
}

#[test]
fn the_masters_low_cut_and_shelf_shape_the_bottom() {
    // 50 Hz and 1 kHz at one level in; how much more 50 Hz than 1 kHz comes
    // out (the glue moves both alike).
    let lows = |s: MasterSettings| {
        let mut master = master_at(RATE, s);
        let (low, high) = (sine(RATE, 50.0, 48_000), sine(RATE, 1000.0, 48_000));
        let y: Vec<f32> = low
            .iter()
            .zip(&high)
            .map(|(l, h)| run(&mut master, 0.1 * l + 0.1 * h, 0.0).0)
            .collect();
        tone(&y[24_000..], RATE, 50.0) / tone(&y[24_000..], RATE, 1000.0)
    };
    let band = MasterSettings::BAND;
    // The band setting cuts rumble under 28 Hz and has no shelf: 50 Hz
    // passes nearly whole.
    assert_near(lows(band), 0.95, 1.06);
    // A cut at 200 Hz takes 50 Hz down 12 dB an octave: two octaves.
    assert_near(
        lows(MasterSettings {
            low_cut: 200.0,
            ..band
        }),
        1.0 / 16.0,
        1.25,
    );
    // A shelf of +6 dB (twice) and of -6 dB (half) below 400 Hz.
    assert_near(
        lows(MasterSettings {
            shelf_hz: 400.0,
            shelf_db: 6.0,
            ..band
        }) / lows(band),
        2.0,
        1.08,
    );
    assert_near(
        lows(MasterSettings {
            shelf_hz: 400.0,
            shelf_db: -6.0,
            ..band
        }) / lows(band),
        0.5,
        1.08,
    );
}

#[test]
fn the_masters_glue_gives_back_its_make_up_and_presses_only_over_its_point() {
    // A tone of `hz` at `level` through a master whose glue starts at 0.2:
    // its level once the glue has settled.
    let at = |hz: f32, ratio: f32, makeup: f32, level: f32| {
        let mut master = master_at(
            RATE,
            MasterSettings {
                glue_db: db_of(0.2),
                ratio,
                makeup_db: db_of(makeup),
                ..MasterSettings::BAND
            },
        );
        let x = sine(RATE, hz, 48_000);
        let y: Vec<f32> = x
            .iter()
            .map(|x| run(&mut master, level * x, level * x).0)
            .collect();
        rms(&y[24_000..])
    };
    let through = |ratio: f32, makeup: f32, level: f32| at(440.0, ratio, makeup, level);
    // Under the point the glue does nothing: the make-up is all there is.
    assert_near(
        through(4.0, 2.0, 0.05) / through(4.0, 1.0, 0.05),
        2.0,
        1.001,
    );
    assert_near(through(4.0, 1.0, 0.05), through(1.0, 1.0, 0.05), 1.001);
    assert_near(through(4.0, 1.0, 0.1) / through(4.0, 1.0, 0.05), 2.0, 1.001);
    // Over it, a level twice as high leaves less than twice as loud, and at
    // one to one as it came.
    let over = through(4.0, 1.0, 0.8) / through(4.0, 1.0, 0.4);
    assert!(over < 1.4, "{over}");
    assert_near(through(1.0, 1.0, 0.8) / through(1.0, 1.0, 0.4), 2.0, 1.001);
    // The glue listens to the band without its lows: a low note as far over
    // the point is pressed far less than a tone in the middle is.
    let (low, mid) = (
        at(35.0, 4.0, 1.0, 0.8) / at(35.0, 1.0, 1.0, 0.8),
        at(440.0, 4.0, 1.0, 0.8) / at(440.0, 1.0, 1.0, 0.8),
    );
    assert!(mid < 0.5, "440 Hz over the point: {mid} of its level left");
    assert!(low > 0.9, "35 Hz as far over it: {low} of its level left");
}

#[test]
fn a_masters_new_make_up_arrives_without_a_jump() {
    let quiet = MasterSettings::BAND;
    let mut master = master_at(RATE, quiet);
    let mut last = 0.0f32;
    let mut most = 0.0f32;
    let mut out = Vec::new();
    for i in 0..48_000 {
        if i == 24_000 {
            master.set(
                &MasterSettings {
                    makeup_db: db_of(2.0),
                    ..quiet
                }
                .values(),
            );
        }
        // (A tone far under the glue's point, so the make-up is all that moves.)
        let x = 0.05 * (i as f32 * std::f32::consts::TAU * 440.0 / RATE).sin();
        let y = run(&mut master, x, x).0;
        if i > 12_000 {
            most = most.max((y - last).abs());
        }
        last = y;
        out.push(y);
    }
    // No step between two samples is bigger than the tone's own at its new
    // level, and it arrives: twice as loud.
    let own = 2.0 * 0.05 * std::f32::consts::TAU * 440.0 / RATE;
    assert!(
        most <= 1.05 * own,
        "a step of {most}, the tone's own is {own}"
    );
    assert_near(rms(&out[40_000..]) / rms(&out[16_000..24_000]), 2.0, 1.01);
}

#[test]
fn the_master_comes_back_from_a_silence_at_the_level_it_had() {
    let mut master = master_at(RATE, MasterSettings::BAND);
    let mut noise = White::new(5);
    // Six seconds of a quiet mix, two of silence, then the mix again.
    let mut music =
        |master: &mut Master, n: usize| take(n, || run(master, 0.05 * noise.sample(), 0.0).0);
    let before = music(&mut master, 6 * 48_000);
    let rest = take(2 * 48_000, || run(&mut master, 0.0, 0.0).0);
    assert!(peak(&rest[4800..]) < 0.001);
    let after = music(&mut master, 24_000);
    // (The first tenth of a second is the low cut settling.)
    assert_near(rms(&after[4800..]), rms(&before[5 * 48_000..]), 1.25);
}

/// A compressor, a limiter and a master made at a rate that is no rate (a
/// limiter's delay never sized past memory) give numbers; at one to one
/// nothing is pressed, however far over its threshold.
#[test]
fn dynamics_at_any_rate_give_numbers_and_one_to_one_presses_nothing() {
    let x = sine(RATE, 440.0, 9_600);
    for rate in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let mut comp = Compressor::new(rate);
        comp.set(&[-10.0, 4.0, 0.01, 0.1, 6.0, 0.0]);
        let mut limiter = Limiter::new(rate);
        limiter.set(&[-6.02, 0.1]);
        let mut master = master_at(rate, MasterSettings::BAND);
        for v in &x {
            let g = gain(&mut comp, v.abs());
            assert!(g.is_finite() && (0.0..=1.0).contains(&g), "{rate}: {g}");
            let [a, b] = limiter.run([*v, -v]);
            assert!(a.abs() <= 0.5 && b.abs() <= 0.5, "{rate}");
            let (a, b) = run(&mut master, *v, *v);
            assert!(a.is_finite() && b.is_finite(), "{rate}");
        }
    }
    let mut unity = comp(1e-3, 1.0, 0.000_1, 0.1, 6.0);
    assert_eq!(gain(&mut unity, 3e38), 1.0);
}
