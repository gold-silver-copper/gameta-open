//! Measuring sound: each measure read on a sound whose answer is known
//! from its making (a sine's level from its amplitude, its spectrum from
//! its frequency, a step's onset from where it was put).

use super::*;
use crate::TruePeak;
use crate::measure::*;

/// A sine of amplitude `amp` at `freq` Hz, as interleaved stereo.
fn stereo(freq: f32, amp: f32, n: usize) -> Vec<f32> {
    sine(RATE, freq, n)
        .iter()
        .flat_map(|s| [amp * s, amp * s])
        .collect()
}

#[test]
fn a_sine_measures_its_amplitude() {
    // 1 kHz at 48 kHz: 48 samples a cycle, whole cycles, a sample on each crest.
    let x: Vec<f32> = sine(RATE, 1000.0, 4800).iter().map(|s| 0.5 * s).collect();
    assert!((peak(&x) - 0.5).abs() < 1e-6, "peak {}", peak(&x));
    assert!((power(&x) - 0.125).abs() < 1e-6, "power {}", power(&x));
    assert!((rms(&x) - 0.5 / 2f32.sqrt()).abs() < 1e-6);
    // 0.5 / sqrt 2 is 20 log10(0.5) - 3.0103 dB.
    assert!(
        (level(&x) - (-6.0206 - 3.0103)).abs() < 1e-3,
        "{}",
        level(&x)
    );
    // A full-scale square wave has the power of one.
    let square: Vec<f32> = (0..100)
        .map(|i| if i % 2 == 0 { 1.0 } else { -1.0 })
        .collect();
    assert!(level(&square).abs() < 1e-6);
}

/// "The largest magnitude either side reaches on or between its samples."
#[test]
fn a_true_peak_is_read_between_the_samples() {
    // (Sounds here come in and go out over a hundredth of a second: one
    // that starts at once has a step in it, which is another sound.)
    let faded = |i: usize, n: usize| (i.min(n - 1 - i) as f32 / 480.0).min(1.0);
    // A quarter of the rate, begun an eighth of a cycle in: every sample
    // is at 0.707 of the crest, which lies midway between two of them.
    let n = 4800;
    let wave = |amp: f32| -> Vec<f32> {
        (0..n)
            .flat_map(|i| {
                let v = amp * (std::f32::consts::PI * (0.5 * i as f32 + 0.25)).sin();
                [faded(i, n) * v, 0.0]
            })
            .collect()
    };
    let x = wave(0.8);
    assert!(
        (peak(&x) - 0.8 * std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3,
        "peak {}",
        peak(&x)
    );
    assert_near(true_peak(&x), 0.8, 1.006);
    // Either side is read, and a sound twice as large reads twice as high.
    let swapped: Vec<f32> = x.iter().rev().copied().collect();
    assert_near(true_peak(&swapped), true_peak(&x), 1.0001);
    assert_near(true_peak(&wave(1.6)), 2.0 * true_peak(&x), 1.0001);
    // Sines at any pitch a band plays and any start read their amplitude,
    // wherever their samples fall.
    let mut rand = Rand::new(31);
    for _ in 0..40 {
        let (freq, amp, start) = (
            rand.in_(30.0, 12_000.0),
            rand.in_(0.05, 2.0),
            rand.in_(0.0, std::f32::consts::TAU),
        );
        let n = 9600;
        let x: Vec<f32> = (0..n)
            .flat_map(|i| {
                let v = amp * (start + std::f32::consts::TAU * freq * i as f32 / RATE).sin();
                [faded(i, n) * v, -faded(i, n) * v]
            })
            .collect();
        let read = true_peak(&x);
        assert!(read >= peak(&x), "{freq} Hz: under its largest sample");
        assert_near(read, amp, 1.006);
    }
    // Never under the largest sample, whatever the sound, and silence and
    // nothing read 0.
    // A sound is read as a file is played, from and to silence: one that
    // ends at once, on two frames at 0.85, passes well over them between
    // the two and after (the end is a step), as the meter that is not the
    // crate's own reads it too.
    let mut ends = vec![0.0; 200];
    ends.extend([0.85, 0.85, 0.85, 0.85]);
    let read = true_peak(&ends);
    let side: Vec<f32> = ends.as_chunks::<2>().0.iter().map(|f| f[0]).collect();
    assert!(read > 0.95, "{read}");
    assert_near(read, reference_peak(&side), 1.03);
    assert_eq!(true_peak(&[0.0; 64]), 0.0);
    assert_eq!(true_peak(&[]), 0.0);
}

#[test]
fn decibels_count_tenfold_power_as_ten_and_silence_as_the_floor() {
    assert!(db(1.0).abs() < 1e-6);
    assert!((db(0.1) + 10.0).abs() < 1e-5);
    assert!((db(100.0) - 20.0).abs() < 1e-5);
    assert!((amp_db(0.1) + 20.0).abs() < 1e-5);
    assert!((amp_db(2.0) - 6.0206).abs() < 1e-3);
    for silent in [0.0, -1.0, 1e-30, f32::NAN] {
        assert_eq!(db(silent), -120.0, "{silent}");
    }
    assert_eq!(amp_db(0.0), -120.0);
    let quiet = vec![0.0f32; 1000];
    assert_eq!(level(&quiet), -120.0);
    assert_eq!((power(&[]), rms(&[]), peak(&[])), (0.0, 0.0, 0.0));
}

#[test]
fn the_transform_puts_a_sine_in_its_bin_and_an_impulse_in_every_bin() {
    const N: usize = 64;
    // Five cycles in the frame: bin 5 and its mirror, N/2 each per unit amplitude.
    let mut re: Vec<f32> = (0..N)
        .map(|i| 0.8 * (TAU * 5.0 * i as f64 / N as f64).cos() as f32)
        .collect();
    let mut im = vec![0.0f32; N];
    fft(&mut re, &mut im);
    for k in 0..N {
        let magnitude = re[k].hypot(im[k]);
        let expected = if k == 5 || k == N - 5 {
            0.8 * N as f32 / 2.0
        } else {
            0.0
        };
        assert!((magnitude - expected).abs() < 1e-3, "bin {k}: {magnitude}");
    }
    // A sine (not a cosine) is all imaginary: -N/2 at its bin.
    let mut re: Vec<f32> = sine(N as f32, 3.0, N);
    let mut im = vec![0.0f32; N];
    fft(&mut re, &mut im);
    assert!(re[3].abs() < 1e-3 && (im[3] + N as f32 / 2.0).abs() < 1e-3);
    // An impulse has every frequency at once, at its own height.
    let mut re = vec![0.0f32; N];
    re[0] = 2.0;
    let mut im = vec![0.0f32; N];
    fft(&mut re, &mut im);
    assert!(re.iter().all(|x| (x - 2.0).abs() < 1e-6) && im.iter().all(|y| y.abs() < 1e-6));
}

#[test]
fn the_transform_takes_any_length_and_leaves_what_follows_the_power_of_two() {
    let (mut re, mut im) = (vec![1.0f32; 100], vec![0.0f32; 100]);
    fft(&mut re, &mut im);
    // The first 64 of a constant: all of it at 0 Hz.
    assert!((re[0] - 64.0).abs() < 1e-4 && re[1..64].iter().all(|x| x.abs() < 1e-4));
    assert!(re[64..].iter().all(|x| *x == 1.0));
    fft(&mut [], &mut []);
    let (mut one, mut none) = ([3.0f32], [0.0f32]);
    fft(&mut one, &mut none);
    assert_eq!(one, [3.0]);
}

#[test]
fn a_window_is_zero_at_its_start_and_one_at_its_middle() {
    let w = hann(8);
    assert_eq!(w.len(), 8);
    assert!(w[0].abs() < 1e-7 && (w[4] - 1.0).abs() < 1e-6 && (w[2] - 0.5).abs() < 1e-6);
    assert!(hann(0).is_empty());
}

#[test]
fn spectra_are_read_a_whole_frame_at_a_time_a_hop_apart() {
    let x = sine(RATE, 3000.0, 10_000);
    let mut frames = 0;
    let mut loudest = Vec::new();
    // 1000 is rounded up to 1024; frames start at 0, 512, ... while a whole one fits.
    spectra(&x, 1000, 512, |bins| {
        frames += 1;
        assert_eq!(bins.len(), 512);
        let top = (0..bins.len()).fold(0, |b, k| if bins[k] > bins[b] { k } else { b });
        loudest.push(top);
    });
    assert_eq!(frames, (10_000 - 1024) / 512 + 1);
    // 3 kHz is bin 64 of 1024 at 48 kHz.
    assert!(loudest.iter().all(|k| *k == 64), "{loudest:?}");
}

#[test]
fn a_band_reads_the_power_of_the_sine_inside_it() {
    let bands = [(500.0, 2000.0), (4000.0, 8000.0), (0.0, 20_000.0)];
    // Neither frequency falls on a bin.
    for (freq, amp) in [(1000.0, 0.5), (1234.5, 0.1)] {
        let x: Vec<f32> = sine(RATE, freq, RATE as usize)
            .iter()
            .map(|s| amp * s)
            .collect();
        let p = band_power(&x, RATE, 2048, 1024, &bands);
        let sine_power = amp * amp / 2.0;
        assert_near(p[0], sine_power, 1.02);
        assert_near(p[2], sine_power, 1.02);
        assert!(db(p[1] / sine_power) < -60.0, "{freq} Hz leaks {}", p[1]);
    }
    let quiet = band_power(&[0.0; 10_000], RATE, 2048, 1024, &bands);
    assert!(quiet.iter().all(|p| *p == 0.0));
    // Too short for a frame: nothing read.
    assert_eq!(band_power(&[1.0; 100], RATE, 2048, 1024, &bands), [0.0; 3]);
}

/// `frames` stereo frames of a square wave of height `a`.
fn square(a: f32, frames: usize) -> Vec<f32> {
    let side = |i: usize| if i.is_multiple_of(2) { a } else { -a };
    (0..frames).flat_map(|i| [side(i), side(i)]).collect()
}

#[test]
fn levels_are_decibels_over_windows_and_silence_has_a_floor() {
    let full = levels(&square(1.0, 1000), 100, 100);
    assert_eq!(full.len(), 10);
    assert!(full.iter().all(|l| l.abs() < 1e-4), "full scale is 0 dB");
    let tenth = levels(&square(0.1, 1000), 100, 100);
    assert!(
        tenth.iter().all(|l| (l + 20.0).abs() < 1e-3),
        "a tenth is -20 dB"
    );
    assert_eq!(
        levels(&[0.0; 2000], 100, 50),
        [SILENCE; 19],
        "silence is -70"
    );

    // Windows that do not fit are not taken; a hop of none is a hop of one.
    assert!(levels(&square(1.0, 99), 100, 10).is_empty());
    assert!(levels(&[], 100, 10).is_empty());
    assert_eq!(levels(&square(1.0, 5), 3, 0).len(), 3);
    assert_eq!(
        levels(&square(1.0, 5), 0, 1).len(),
        6,
        "an empty window is silence"
    );

    assert_eq!(steepest(&[]), 0.0);
    assert_eq!(steepest(&[-12.0]), 0.0);
    assert_eq!(steepest(&[-12.0, -10.0, -30.0, -29.0]), 20.0);
}

#[test]
fn the_onset_hears_a_level_not_a_hit() {
    // A quiet noise; in `a` alone, from two seconds in, a louder one is
    // added: at once, or ramped in over four seconds, or ramped in with
    // one 30 ms hit as loud as the whole change early in the ramp.
    let sr = RATE;
    let (frames, from) = ((8.0 * sr) as usize, (2.0 * sr) as usize);
    let noise = |seed: u32, gain: f32| -> Vec<f32> {
        let mut white = White::new(seed);
        take(frames * 2, || gain * white.sample())
    };
    let (base, other) = (noise(7, 0.05), noise(8, 0.3));
    let with = |gain: &dyn Fn(usize) -> f32| -> Vec<f32> {
        let mixed = base.iter().zip(&other).enumerate();
        mixed.map(|(i, (b, o))| b + o * gain(i / 2)).collect()
    };
    let ramp = |f: usize| (f.saturating_sub(from) as f32 / (4.0 * sr)).min(1.0);
    let hit = from + (0.6 * sr) as usize..from + (0.63 * sr) as usize;
    let stepped = onset(
        &with(&|f| if f >= from { 1.0 } else { 0.0 }),
        &base,
        from,
        sr,
    );
    let ramped = onset(&with(&ramp), &base, from, sr);
    let hit_in = onset(
        &with(&|f| if hit.contains(&f) { 1.0 } else { ramp(f) }),
        &base,
        from,
        sr,
    );
    assert!(stepped < 0.15, "a step heard after {stepped} s");
    // Half the loudest (-6 dB) is half the amplitude: two seconds in.
    assert!(
        (1.5..2.6).contains(&ramped),
        "a four-second ramp half heard after {ramped} s"
    );
    assert!(
        (hit_in - ramped).abs() < 0.1,
        "with a hit {hit_in} s, without {ramped} s"
    );
    assert_eq!(
        onset(&base, &base, from, sr),
        0.0,
        "nothing differs: nothing to wait for"
    );
}

#[test]
fn a_step_is_heard_at_once_and_a_glide_halfway_up() {
    let from = 2 * RATE as usize;
    let n = 6 * RATE as usize;
    let same = vec![0.0f32; 2 * n];
    let tone = stereo(440.0, 0.5, n);
    // Nothing differs until `from`, then the tone, at once or rising over two seconds.
    let step: Vec<f32> = tone
        .iter()
        .enumerate()
        .map(|(i, s)| if i / 2 >= from { *s } else { 0.0 })
        .collect();
    let rise = 2.0 * RATE;
    let glide: Vec<f32> = tone
        .iter()
        .enumerate()
        .map(|(i, s)| s * ((i / 2) as f32 - from as f32).clamp(0.0, rise) / rise)
        .collect();
    assert_eq!(onset(&step, &same, from, RATE), 0.0);
    // Half the loudest (-6 dB) is half the amplitude: one second in.
    let heard = onset(&glide, &same, from, RATE);
    assert!((heard - 1.0).abs() < 0.05, "heard after {heard} s");
    assert_eq!(onset(&same, &same, from, RATE), 0.0);
    // A step is there at once though the music it changed swells louder
    // (three times, for half a second) long after.
    let swell = (from + 3 * RATE as usize)..(from + 3 * RATE as usize + RATE as usize / 2);
    let swells: Vec<f32> = step
        .iter()
        .enumerate()
        .map(|(i, s)| {
            if swell.contains(&(i / 2)) {
                3.0 * s
            } else {
                *s
            }
        })
        .collect();
    assert_eq!(onset(&swells, &same, from, RATE), 0.0);
}

#[test]
fn sizes_past_any_buffer_read_nothing_and_never_overflow() {
    // A wub's measure is undefined for silence, for no number, and for a
    // sound too short to move; a tone whose brightness moves at 4 Hz moves,
    // the same tone held at its middle brightness does not.
    let tone = |moving: bool| -> Vec<f32> {
        (0..2 * RATE as usize)
            .flat_map(|i| {
                let t = i as f32 / RATE;
                let bright = if moving {
                    0.5 + 0.5 * (std::f32::consts::TAU * 4.0 * t).sin()
                } else {
                    0.5
                };
                let x = (std::f32::consts::TAU * 110.0 * t).sin()
                    + bright * (std::f32::consts::TAU * 1_760.0 * t).sin();
                [x, x]
            })
            .collect()
    };
    let (moving, still) = (
        wub(&tone(true), RATE).unwrap_or(0.0),
        wub(&tone(false), RATE).unwrap_or(f32::INFINITY),
    );
    assert!(
        moving > 10.0 * still.max(1e-6) && moving > 0.1,
        "{moving} against {still}"
    );
    // Not blind to a static boost, though, and bounded by it: a tone with
    // a quiet partial whose level moves at 4 Hz, the partial boosted 12 dB
    // (four times) and left so, reads more, by at most the boost's power
    // (16 times; about 15 here, the partial still quiet), and the same
    // partial boosted held still reads nothing.
    let partial = |level: f32, depth: f32| -> Vec<f32> {
        (0..2 * RATE as usize)
            .flat_map(|i| {
                let t = i as f32 / RATE;
                let swing = 0.5 + 0.5 * depth * (std::f32::consts::TAU * 4.0 * t).sin();
                let x = (std::f32::consts::TAU * 110.0 * t).sin()
                    + level * swing * (std::f32::consts::TAU * 1_760.0 * t).sin();
                [x, x]
            })
            .collect()
    };
    let read = |level: f32, depth: f32| wub(&partial(level, depth), RATE).unwrap_or(f32::NAN);
    let (plain, boosted) = (read(0.05, 1.0), read(0.2, 1.0));
    assert!(
        boosted > 4.0 * plain && boosted <= 16.0 * plain,
        "a moving partial boosted 12 dB: {plain} then {boosted}"
    );
    assert!(read(0.2, 0.0) < 1e-4, "boosted still: {}", read(0.2, 0.0));
    // The side over the middle above a corner: a sound the same in both
    // channels reads nothing, two unrelated noises about 1, whatever one
    // side holds under the corner; silence and no number read none. A band
    // that closes down from its first half to its second reads its fall;
    // one that stays as it is, about 1.
    let mut white = crate::White::new(0x2545);
    let n = 2 * RATE as usize;
    let (a, b): (Vec<f32>, Vec<f32>) = (0..n).map(|_| (white.sample(), white.sample())).unzip();
    let low = |i: usize| (std::f32::consts::TAU * 50.0 * i as f32 / RATE).sin();
    let mono: Vec<f32> = a.iter().flat_map(|x| [*x, *x]).collect();
    let apart: Vec<f32> = (a.iter().zip(&b).enumerate())
        .flat_map(|(i, (x, y))| [*x + low(i), *y])
        .collect();
    assert_eq!(side_over_mid(&mono, RATE, 120.0), Some(0.0));
    let wide = side_over_mid(&apart, RATE, 120.0).unwrap_or(0.0);
    assert!((0.8..1.25).contains(&wide), "unrelated: {wide}");
    // A static tilt on both channels alike (the sheet's: the treble up
    // some 12 dB, a first-order boost) moves it a fifth at most, on a sound
    // wide only where it is bright (the left the noise, the right the same
    // noise low-passed).
    let mut held = 0.0;
    let bright_side: Vec<f32> = a
        .iter()
        .flat_map(|x| {
            held += 0.15 * (x - held);
            [*x, held]
        })
        .collect();
    let mut last = [0.0f32; 2];
    let tilted: Vec<f32> = (bright_side.iter().enumerate())
        .map(|(i, x)| {
            let c = &mut last[i % 2];
            let y = x + 3.0 * (x - 0.9 * *c);
            *c = *x;
            y
        })
        .collect();
    let plain = side_over_mid(&bright_side, RATE, 120.0).unwrap_or(0.0);
    let moved = side_over_mid(&tilted, RATE, 120.0).unwrap_or(0.0) / plain;
    assert!(
        plain > 0.05 && (0.8..1.25).contains(&moved),
        "tilted: {moved} of {plain}"
    );
    assert_eq!(side_over_mid(&vec![0.0; n], RATE, 120.0), None);
    assert_eq!(side_over_mid(&[f32::NAN; 8192], RATE, 120.0), None);
    // An inaudible octave does not vote: a mono 200 Hz tone with unrelated
    // hiss 80 dB under it, only in the top octave, reads (all but) nothing.
    let hissing: Vec<f32> = (a.iter().zip(&b).enumerate())
        .flat_map(|(i, (x, y))| {
            let tone = 0.5 * (std::f32::consts::TAU * 200.0 * i as f32 / RATE).sin();
            let hiss = 5e-5 * (x - y);
            [tone + hiss, tone]
        })
        .collect();
    let hiss = side_over_mid(&hissing, RATE, 120.0).unwrap_or(1.0);
    assert!(hiss < 0.05, "hiss: {hiss}");
    // How far a top closes down against its bottom: a steady noise, or one
    // twice as loud in its second half, reads about 1; one low-passed in its
    // second half many times; a static bell (24 dB down at 1 kHz) on both
    // halves moves it a fifth at most.
    let steady = closing(&mono, RATE).unwrap_or(0.0);
    assert!((0.8..1.25).contains(&steady), "steady: {steady}");
    let louder: Vec<f32> = mono
        .iter()
        .enumerate()
        .map(|(i, x)| if i < n { *x } else { 2.0 * x })
        .collect();
    let louder = closing(&louder, RATE).unwrap_or(0.0);
    assert!((0.8..1.25).contains(&louder), "louder: {louder}");
    let mut last = 0.0;
    let shut: Vec<f32> = (a.iter().enumerate())
        .flat_map(|(i, x)| {
            last += 0.12 * (x - last);
            let y = if i < n / 2 { *x } else { last };
            [y, y]
        })
        .collect();
    let fell = closing(&shut, RATE).unwrap_or(0.0);
    assert!(fell > 3.0, "closed down: {fell}");
    let mut bell = [
        crate::Biquad::peak(RATE, 1_000.0, 0.7, -24.0),
        crate::Biquad::peak(RATE, 1_000.0, 0.7, -24.0),
    ];
    let belled: Vec<f32> = (shut.iter().enumerate())
        .map(|(i, x)| crate::Part::run(&mut bell[i % 2], *x))
        .collect();
    let moved = closing(&belled, RATE).unwrap_or(0.0) / fell;
    assert!((0.8..1.25).contains(&moved), "belled: {moved} of {fell}");
    // (And two narrow bells, 24 dB up at 450 Hz and at 14 kHz, Q 6: each
    // turns bins of one octave apart from its others; the halves are
    // compared bin by bin, so it cancels there too.)
    let mut bells = [0, 1].map(|_| {
        [
            crate::Biquad::peak(RATE, 450.0, 6.0, 24.0),
            crate::Biquad::peak(RATE, 14_000.0, 6.0, 24.0),
        ]
    });
    let narrow: Vec<f32> = (shut.iter().enumerate())
        .map(|(i, x)| {
            let [a, b] = &mut bells[i % 2];
            crate::Part::run(b, crate::Part::run(a, *x))
        })
        .collect();
    let moved = closing(&narrow, RATE).unwrap_or(0.0) / fell;
    assert!(
        (0.8..1.25).contains(&moved),
        "two narrow bells: {moved} of {fell}"
    );
    assert_eq!(closing(&vec![0.0; n], RATE), None);
    assert_eq!(wub(&vec![0.0; 2 * RATE as usize], RATE), None);
    assert_eq!(wub(&[f32::NAN; 8192], RATE), None);
    assert_eq!(wub(&[0.5; 64], RATE), None);
    let x = sine(RATE, 440.0, 4096);
    // Past the largest power of two, or longer than the sound: no frame.
    for frame in [usize::MAX, usize::MAX / 2 + 2, 8192] {
        let mut frames = 0;
        spectra(&x, frame, 512, |_| frames += 1);
        assert_eq!(frames, 0, "a frame of {frame}");
        assert_eq!(band_power(&x, RATE, frame, 512, &[(100.0, 1000.0)]), [0.0]);
    }
    // A window as long as anything: none; a hop as long: the first only.
    let two = square(1.0, 10);
    assert!(levels(&two, usize::MAX, 1).is_empty());
    assert_eq!(levels(&two, 4, usize::MAX).len(), 1);
}

/// Integrated loudness as BS.1770 reads it: a 1 kHz sine in both channels
/// at amplitude A reads 20 log10 A LUFS (the K-weighting's +0.69 dB there
/// is what the -0.691 offset takes back), at every sample rate; quiet
/// windows under the gates add nothing, and loudness follows gain.
#[test]
fn a_sine_reads_its_loudness_and_silence_is_gated_out() {
    for rate in RATES {
        let n = (rate * 4.0) as usize;
        let tone: Vec<f32> = sine(rate, 1000.0, n)
            .iter()
            .flat_map(|s| [0.1 * s, 0.1 * s])
            .collect();
        let l = loudness(&tone, rate);
        assert!((l - -20.0).abs() < 0.2, "{rate} Hz: {l} LUFS");
        let mut gapped = tone.clone();
        gapped.extend(std::iter::repeat_n(0.0, n * 2));
        // (A mean over the whole would be 4.8 dB down; only the few blocks
        // over the tone's end, part tone, are counted with it.)
        let g = loudness(&gapped, rate);
        assert!((g - l).abs() < 0.3, "{rate} Hz: {g} against {l}");
        let louder: Vec<f32> = tone.iter().map(|s| s * 2.0).collect();
        let up = loudness(&louder, rate) - l;
        assert!((up - 6.02).abs() < 0.05, "{rate} Hz: {up} dB");
    }
    assert_eq!(loudness(&vec![0.0; 96_000], RATE), f32::NEG_INFINITY);
}

/// "The least share of its height a crest between samples reads at, for
/// sound up to 0.45 of the rate": one crest of a tone, wherever it lies
/// between two samples, read by [`TruePeak`] against its known height;
/// and the tests' own meter against the same.
#[test]
fn a_crest_between_samples_reads_no_lower_than_is_said() {
    use crate::truepeak::{LOW, REACH};
    // The top of the band a true peak is read in, as a share of the rate.
    const BAND: f32 = 0.45;
    let (mut lowest, mut highest) = (f32::MAX, 0.0f32);
    for k in 0..=200 {
        let freq = 0.01 + (f64::from(BAND) - 0.01) * f64::from(k) / 200.0;
        for step in 0..32 {
            // The crest lies this far after sample 200.
            let at = 200.0 + f64::from(step) / 32.0;
            let tone: Vec<f32> = (0..400)
                .map(|i| (std::f64::consts::TAU * freq * (f64::from(i) - at)).cos() as f32)
                .collect();
            let mut between = TruePeak::default();
            let read = tone
                .iter()
                .map(|x| between.read(*x))
                .skip(200 + REACH - 1)
                .take(4)
                .fold(0.0, f32::max);
            lowest = lowest.min(read);
            highest = highest.max(read);
        }
    }
    assert!(lowest >= LOW, "a crest read {lowest} of its height");
    assert!(lowest < LOW * 1.005, "LOW says too little: {lowest}");
    assert!(highest <= 1.015, "a crest read {highest} of its height");
    // The tests' meter: within 0.05 dB (0.6%) at the band's top.
    for step in 0..8 {
        let at = 300.0 + f64::from(step) / 8.0;
        let tone: Vec<f32> = (0..600)
            .map(|i: u32| {
                let fade = (i.min(599 - i) as f32 / 100.0).min(1.0);
                fade * (std::f64::consts::TAU * f64::from(BAND) * (f64::from(i) - at)).cos() as f32
            })
            .collect();
        assert_near(reference_peak(&tone), 1.0, 1.006);
    }
}

/// "The highest the true peak may be": for sound in the band it is never
/// under the height the sound has, where [`true_peak`] alone may be. Two
/// tones whose crests meet midway between two samples, where the largest
/// sample is 0.97 of the height and the reading 0.99 of it.
#[test]
fn the_highest_a_true_peak_may_be_is_never_under_what_it_is() {
    use std::f32::consts::PI;
    let n = 2000;
    let sound: Vec<f32> = (0..n)
        .flat_map(|i: usize| {
            let t = i as f32 - 1000.5;
            let fade = (i.min(n - 1 - i) as f32 / 480.0).min(1.0);
            let v = fade * ((0.9 * PI * t).cos() + 0.02 * (0.7 * PI * t).cos());
            [v, v]
        })
        .collect();
    let height = 1.02;
    assert!(peak(&sound) < 0.98 * height, "{}", peak(&sound));
    assert!(true_peak(&sound) < height, "{}", true_peak(&sound));
    let most = true_peak_at_most(&sound);
    assert!(most >= height, "{most} for a height of {height}");
    // Not far over it: 0.3 dB and what a reading may be high by (0.12 dB).
    assert!(most <= height * 1.05, "{most}");
    // Never under what is read, and silence is none.
    assert!(most >= true_peak(&sound));
    assert_eq!(true_peak_at_most(&[0.0; 64]), 0.0);
}

/// Noise of `amp` on two sides, from `seed`, `n` frames.
fn hiss(amp: f32, n: usize, seed: u32) -> Vec<f32> {
    let mut w = crate::White::new(seed);
    (0..2 * n).map(|_| amp * w.sample()).collect()
}

/// A pair of clips, a soft sine and loud noise, comes out equally loud at the
/// target (within 0.1 LU), each given what it lacked, neither lowered.
#[test]
fn a_matched_pair_is_equally_loud_at_the_target() {
    let rate = 48_000.0;
    let mut a = stereo(220.0, 0.05, 96_000);
    let mut b = hiss(0.3, 96_000, 7);
    let pair = match_pair([&mut a, &mut b], rate, -20.0, -1.0);
    for clip in [&a, &b] {
        let l = loudness(clip, rate);
        assert!((l + 20.0).abs() < 0.1, "{l} LUFS");
    }
    assert_eq!(pair.lowered, 0.0);
    assert!(pair.gain[0] > pair.gain[1], "{:?}", pair.gain);
    assert!(pair.peak.iter().all(|p| *p <= -1.0), "{:?}", pair.peak);
}

/// A pair one of whose clips would pass the ceiling once matched (sparse
/// clicks: quiet, all crest) is lowered together: both by the same amount,
/// so still equally loud (within 0.1 LU), the louder of them at the ceiling
/// and under it.
#[test]
fn a_pair_that_would_clip_is_lowered_together() {
    let rate = 48_000.0;
    let mut a = stereo(220.0, 0.05, 96_000);
    let mut b = vec![0.0f32; 2 * 96_000];
    for f in (0..96_000).step_by(4_800) {
        for x in b.iter_mut().skip(2 * f).take(8) {
            *x = 0.5;
        }
    }
    let before = [loudness(&a, rate), loudness(&b, rate)];
    let pair = match_pair([&mut a, &mut b], rate, -20.0, -1.0);
    assert!(pair.lowered > 1.0, "lowered {}", pair.lowered);
    for (g, l) in pair.gain.iter().zip(before) {
        assert!((g - (-20.0 - l - pair.lowered)).abs() < 1e-3, "{g}");
    }
    let (la, lb) = (loudness(&a, rate), loudness(&b, rate));
    assert!((la - lb).abs() < 0.1, "{la} against {lb}");
    let most = amp_db(true_peak_at_most(&a).max(true_peak_at_most(&b)));
    assert!(most <= -1.0 + 1e-3 && most > -1.1, "{most} dBTP");
}
