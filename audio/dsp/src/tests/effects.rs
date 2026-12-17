//! The reverb, the tape and the vibrato.

use super::*;
use crate::*;

/// A short burst of noise, then silence, `n` samples in all.
fn burst(n: usize, seed: u32) -> Vec<f32> {
    let mut noise = White::new(seed);
    (0..n)
        .map(|i| if i < 480 { noise.sample() } else { 0.0 })
        .collect()
}

/// How alike two signals are, -1..1.
fn alike(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    dot / (rms(a) * rms(b) * a.len() as f32)
}

fn db(ratio: f32) -> f32 {
    20.0 * ratio.log10()
}

/// A reverb's settings by name.
#[derive(Clone, Copy)]
struct Room {
    decay: f32,
    damp: f32,
    bass: f32,
    predelay: f32,
    early: f32,
    low_cut: f32,
    freeze: f32,
    size: f32,
}

impl Room {
    const DEFAULT: Room = Room {
        decay: 2.0,
        damp: 0.3,
        bass: 0.8,
        predelay: 0.0,
        early: 0.5,
        low_cut: 200.0,
        freeze: 0.0,
        size: 1.0,
    };

    fn values(&self) -> [f32; 8] {
        [
            self.decay,
            self.damp,
            self.bass,
            self.predelay,
            self.early,
            self.low_cut,
            self.freeze,
            self.size,
        ]
    }

    /// A reverb of `size` at `rate` set to these.
    fn sized(&self, rate: f32, size: f32) -> Reverb {
        Room { size, ..*self }.at(rate)
    }

    fn at(&self, rate: f32) -> Reverb {
        let mut r = Reverb::new(rate);
        r.set(&self.values());
        r
    }
}

/// `x` (mono, both sides) through `reverb`, both sides out.
fn wet(reverb: &mut Reverb, x: &[f32]) -> (Vec<f32>, Vec<f32>) {
    x.iter()
        .map(|v| {
            let [l, r] = reverb.run([*v, *v]);
            (l, r)
        })
        .unzip()
}

#[test]
fn a_reverb_tail_falls_60_db_in_the_time_set_at_every_rate() {
    for (rate, size, times) in [
        (44_100.0, 1.0, &[0.8][..]),
        (RATE, 1.0, &[0.8, 2.5][..]),
        (RATE, 0.3, &[0.8][..]),
        (RATE, 2.0, &[0.8][..]),
        (96_000.0, 1.0, &[0.8][..]),
    ] {
        for &seconds in times {
            let mut reverb = Room {
                decay: seconds,
                damp: 0.0,
                ..Room::DEFAULT
            }
            .sized(rate, size);
            let n = (rate * (seconds + 0.5)) as usize;
            let (l, r) = wet(&mut reverb, &burst(n, 1));
            assert_finite(&l);
            // Between a quarter of a second in and `seconds` later.
            let (from, window) = ((0.25 * rate) as usize, (0.2 * rate) as usize);
            let to = from + (seconds * rate) as usize;
            for side in [&l, &r] {
                let fell = db(rms(&side[to..to + window]) / rms(&side[from..from + window]));
                assert!(
                    (fell + 60.0).abs() < 8.0,
                    "{seconds} s at {rate}, size {size}: fell {fell} dB"
                );
            }
            // Dense, and the two sides unrelated.
            assert!(alike(&l[from..to], &r[from..to]).abs() < 0.2);
        }
    }
}

#[test]
fn a_reverb_fed_nothing_is_silent_and_a_rested_one_is_a_new_one() {
    let mut reverb = Reverb::new(RATE);
    assert!((0..1000).all(|_| reverb.run([0.0, 0.0]) == [0.0, 0.0]));
    // After a sound its tail falls under the flush level, and then it is
    // silence exactly, and quiet, not a tail that never ends.
    let room = Room {
        decay: 0.3,
        ..Room::DEFAULT
    };
    let mut reverb = room.at(RATE);
    let x = burst(96_000, 2);
    let (l, _) = wet(&mut reverb, &x);
    assert!(rms(&l[..4800]) > 1e-3);
    assert!(l[72_000..].iter().all(|v| *v == 0.0));
    assert!(reverb.quiet());
    // From there it answers like one that was never fed, at the same frame.
    let mut fresh = room.at(RATE);
    fresh.clock(96_000);
    for v in &x[..20_000] {
        assert_eq!(reverb.run([*v, *v]), fresh.run([*v, *v]));
    }
}

/// "Two reverbs given the same frames wander alike whatever each was fed:
/// stems add up to the mix."
#[test]
fn reverbs_of_two_stems_add_up_to_the_reverb_of_the_mix() {
    let n = 60_000;
    let (first, second) = (burst(n, 3), burst(n - 20_000, 4));
    let stem = |i: usize| (first[i], if i < 20_000 { 0.0 } else { second[i - 20_000] });
    let (mut a, mut b, mut mix) = (Reverb::new(RATE), Reverb::new(RATE), Reverb::new(RATE));
    for i in 0..n {
        let (x, y) = stem(i);
        let t = i as u64;
        a.clock(t);
        let wet_a = a.run([x, x]);
        // The second stem's reverb is skipped while its stem is silent.
        let wet_b = if i < 20_000 {
            [0.0, 0.0]
        } else {
            b.clock(t);
            b.run([y, y])
        };
        mix.clock(t);
        let wet = mix.run([x + y, x + y]);
        assert!(
            (wet_a[0] + wet_b[0] - wet[0]).abs() < 1e-4
                && (wet_a[1] + wet_b[1] - wet[1]).abs() < 1e-4,
            "sample {i}"
        );
    }
}

#[test]
fn a_reverb_has_a_size_a_low_cut_and_damping_and_never_runs_away() {
    let tail = |mut reverb: Reverb, x: &[f32]| -> Vec<f32> { wet(&mut reverb, x).0 };
    let x = burst(48_000, 5);
    let onset = |y: &[f32]| y.iter().position(|v| v.abs() > 1e-6).unwrap();
    // A smaller room answers sooner; sizes past 0.1..2 are the ends.
    let (small, normal, large) = (
        tail(Room::DEFAULT.sized(RATE, 0.3), &x),
        tail(Reverb::new(RATE), &x),
        tail(Room::DEFAULT.sized(RATE, 2.0), &x),
    );
    assert!(onset(&small) < onset(&normal) && onset(&normal) < onset(&large));
    assert_eq!(tail(Room::DEFAULT.sized(RATE, 1.0), &x), normal);
    assert_eq!(tail(Room::DEFAULT.sized(RATE, 50.0), &x), large);
    assert_eq!(
        tail(Room::DEFAULT.sized(RATE, -1.0), &x),
        tail(Room::DEFAULT.sized(RATE, 0.1), &x)
    );
    // The tail hears little below 200 Hz unless the cut is lowered.
    let bass: Vec<f32> = sine(RATE, 60.0, 48_000)
        .iter()
        .enumerate()
        .map(|(i, v)| if i < 24_000 { *v } else { 0.0 })
        .collect();
    let full = Room {
        low_cut: 20.0,
        ..Room::DEFAULT
    };
    assert!(rms(&tail(full.at(RATE), &bass)) > 2.0 * rms(&tail(Reverb::new(RATE), &bass)));
    // Damped, the highs die faster than the lows.
    let top = |damp: f32| {
        let y = tail(
            Room {
                damp,
                ..Room::DEFAULT
            }
            .at(RATE),
            &x,
        );
        let mut hp = Biquad::highpass(RATE, 4000.0, 0.7);
        rms(&y[24_000..].iter().map(|v| hp.run(*v)).collect::<Vec<_>>()) / rms(&y[24_000..])
    };
    assert!(top(0.8) < 0.5 * top(0.0));
    // The longest decay, no damping and the longest lows, under loud noise:
    // bounded, and it still dies away afterwards.
    let mut reverb = Reverb::new(RATE);
    let mut noise = White::new(6);
    for (decay, damp, bass) in [(30.0, 0.0, 2.0), (0.1, 1.0, 0.2), (30.0, 1.0, 2.0)] {
        reverb.set(
            &Room {
                decay,
                damp,
                bass,
                ..Room::DEFAULT
            }
            .values(),
        );
        let (l, r) = take2(48_000, || {
            let n = noise.sample();
            let [l, r] = reverb.run([n, n]);
            (l, r)
        });
        assert_finite(&l);
        assert!(peak(&l) < 20.0 && peak(&r) < 20.0, "{}", peak(&l));
    }
    reverb.set(
        &Room {
            decay: 0.1,
            ..Room::DEFAULT
        }
        .values(),
    );
    let (l, _) = wet(&mut reverb, &[0.0; 96_000]);
    assert!(l[72_000..].iter().all(|v| *v == 0.0));
}

/// A tape at `amount`.
fn tape(amount: f32) -> Tape {
    let mut t = Tape::new(RATE);
    t.set(&[amount]);
    t
}

#[test]
fn a_tape_colours_from_none_to_all() {
    let x = sine(RATE, 300.0, 4800);
    // None: the sound itself.
    let mut none = tape(0.0);
    assert!(x.iter().all(|v| none.run(*v) == *v));
    // An old cassette: the top falls, loud parts squash, quiet parts warm.
    let through = |amount: f32, freq: f32, level: f32| {
        let mut t = tape(amount);
        let y: Vec<f32> = sine(RATE, freq, 9600)
            .iter()
            .map(|v| t.run(level * v))
            .collect();
        tone(&y[4800..], RATE, freq) / level
    };
    assert!(through(1.0, 10_000.0, 0.01) < 0.4 * through(1.0, 300.0, 0.01));
    assert!(through(0.3, 10_000.0, 0.01) > through(1.0, 10_000.0, 0.01));
    assert!(through(1.0, 300.0, 1.0) < 0.5 * through(1.0, 300.0, 0.01));
    assert!(through(1.0, 300.0, 0.01) > 1.0);
}

#[test]
fn a_vibrato_comes_in_over_its_delay_and_never_bends_past_its_depth() {
    let still = Vibrato {
        rate: 5.0,
        depth: 0.0,
        delay: 0.2,
    };
    assert_eq!(still.ratio(3.0, 0.25), 1.0);
    let wide = Vibrato {
        rate: 5.0,
        depth: 0.5,
        delay: 0.2,
    };
    assert_eq!(wide.ratio(0.0, 0.25), 1.0, "none at the note's start");
    // A quarter turn is the top of the swing, three quarters the bottom.
    let deepest = 2f32.powf(0.5 / 12.0);
    assert!((wide.ratio(0.2, 0.25) - deepest).abs() < 1e-5);
    assert!((wide.ratio(9.0, 0.75) - 1.0 / deepest).abs() < 1e-5);
    assert!(wide.ratio(0.1, 0.25) > 1.0 && wide.ratio(0.1, 0.25) < deepest);
    let sudden = Vibrato {
        rate: 5.0,
        depth: 0.5,
        delay: 0.0,
    };
    assert!(sudden.ratio(0.0, 0.25).is_finite() && sudden.ratio(1.0, 0.25) <= deepest + 1e-5);
}

/// A tape set again as it plays is tuned, not made anew: set to what it
/// was, what comes out is what would have; set to another amount, there is
/// no click (no sample further from the last than the sound itself goes).
#[test]
fn a_tape_set_as_it_plays_does_not_click() {
    let x = sine(RATE, 300.0, 9600);
    let through = |again: Option<f32>| {
        let mut t = tape(0.6);
        let mut out = Vec::new();
        for (k, v) in x.iter().enumerate() {
            if let Some(amount) = again.filter(|_| k == 4801) {
                t.set(&[amount]);
            }
            out.push(t.run(0.5 * v));
        }
        out
    };
    let plain = through(None);
    assert_eq!(through(Some(0.6)), plain);
    let step = |y: &[f32]| {
        y.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    };
    assert!(step(&through(Some(0.7))) < 1.2 * step(&plain));
}

/// A tape set to none and then to some again, over silence, has nothing
/// left of what it played before to say.
#[test]
fn a_tape_set_to_none_keeps_nothing_for_when_it_is_set_again() {
    let mut t = tape(1.0);
    for _ in 0..4800 {
        t.run(1.0);
    }
    t.set(&[0.0]);
    t.run(0.0);
    t.set(&[1.0]);
    assert_eq!(t.run(0.0), 0.0);
    assert!(t.quiet());
}

/// The room's answer to a click: its early reflections first, a cluster of
/// distinct echoes 5 to 35 ms after the pre-delay with the room silent
/// before the first, then the diffuse tail. Every echo of the cluster
/// stands well clear of what lies between them.
#[test]
fn a_reverb_answers_with_early_reflections_before_its_tail() {
    let mut reverb = Room {
        predelay: 0.01,
        early: 1.0,
        ..Room::DEFAULT
    }
    .at(RATE);
    let n = (0.3 * RATE) as usize;
    let click: Vec<f32> = (0..n).map(|i| if i == 0 { 1.0 } else { 0.0 }).collect();
    let (l, r) = wet(&mut reverb, &click);
    let ms = |t: f32| (t * RATE / 1000.0) as usize;
    let both: Vec<f32> = l
        .iter()
        .zip(&r)
        .map(|(a, b)| a.abs().max(b.abs()))
        .collect();
    // Nothing before the pre-delay and the first wall.
    assert!(
        peak(&both[..ms(14.0)]) < 1e-6,
        "{}",
        peak(&both[..ms(14.0)])
    );
    // The eight echoes, each a peak over the 0.8 ms either side of it,
    // before anything of the tail.
    let loudest = peak(&both[ms(14.0)..ms(46.0)]);
    let echoes = (ms(14.0)..ms(46.0))
        .filter(|&i| {
            let around = &both[i - ms(0.8)..i + ms(0.8)];
            both[i] >= peak(around) && both[i] > 0.2 * loudest
        })
        .count();
    assert_eq!(echoes, 8, "{echoes} early reflections");
    let first_of_tail = both[ms(46.0)..].iter().position(|v| *v > 0.01 * loudest);
    assert!(
        first_of_tail.is_some_and(|at| at > ms(2.0)),
        "{first_of_tail:?}"
    );
}

/// The tail's lows and highs fall at rates of their own: lows set to ring
/// half as long as the middle fall faster than it, and the highs are not
/// moved by that; damped, the highs fall faster and the lows are not moved.
#[test]
fn a_reverbs_lows_and_highs_ring_as_long_as_they_are_set() {
    let decay = |bass: f32, damp: f32, band: (f32, f32)| {
        let mut reverb = Room {
            decay: 2.0,
            bass,
            damp,
            early: 0.0,
            low_cut: 20.0,
            ..Room::DEFAULT
        }
        .at(RATE);
        let (y, _) = wet(&mut reverb, &burst(2 * 48_000, 7));
        let mut f = [
            Biquad::highpass(RATE, band.0, 0.7),
            Biquad::lowpass(RATE, band.1, 0.7),
            Biquad::highpass(RATE, band.0, 0.7),
            Biquad::lowpass(RATE, band.1, 0.7),
        ];
        let y: Vec<f32> = y
            .iter()
            .map(|v| f.iter_mut().fold(*v, |v, f| f.run(v)))
            .collect();
        // dB it falls from 0.2 s to 0.7 s in.
        db(rms(&y[33_600..38_400]) / rms(&y[9_600..14_400]))
    };
    let (low, mid, high) = ((60.0, 150.0), (600.0, 1500.0), (6000.0, 12_000.0));
    let plain = (
        decay(1.0, 0.0, low),
        decay(1.0, 0.0, mid),
        decay(1.0, 0.0, high),
    );
    // As set: 60 dB in 2 s, so 15 dB over half a second, in the lows and
    // the middle.
    for fell in [plain.0, plain.1] {
        assert!((fell + 15.0).abs() < 4.0, "{plain:?}");
    }
    let short_lows = (decay(0.5, 0.0, low), decay(0.5, 0.0, high));
    assert!(
        short_lows.0 < plain.0 - 8.0,
        "{short_lows:?} against {plain:?}"
    );
    assert!(
        (short_lows.1 - plain.2).abs() < 2.0,
        "{short_lows:?} against {plain:?}"
    );
    let damped = (decay(1.0, 0.8, high), decay(1.0, 0.8, low));
    assert!(damped.0 < plain.2 - 8.0, "{damped:?} against {plain:?}");
    assert!(
        (damped.1 - plain.0).abs() < 2.0,
        "{damped:?} against {plain:?}"
    );
}

/// A reverb made at a rate that is no rate, or of a size that is none, is
/// made (no delay line sized past memory) and gives numbers.
#[test]
fn a_reverb_at_any_rate_or_size_at_all_rings_with_numbers() {
    let x = burst(4_800, 3);
    for rate in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut reverb = Reverb::new(rate);
        assert_finite(&wet(&mut reverb, &x).0);
    }
    for size in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let mut reverb = Room::DEFAULT.sized(RATE, size);
        assert_finite(&wet(&mut reverb, &x).1);
    }
}

#[test]
fn reverb_with_room_and_run_mono_match_part_api() {
    let x = burst(2_400, 11);
    let mut a = Reverb::with_room(RATE, 2.4, 1.3);
    let mut b = Reverb::new(RATE);
    b.set(&[2.4, 0.3, 0.8, 0.0, 0.5, 200.0, 0.0, 1.3]);
    for &s in &x {
        let (al, ar) = a.run_mono(s);
        let [bl, br] = b.run([s, s]);
        assert_eq!(al.to_bits(), bl.to_bits());
        assert_eq!(ar.to_bits(), br.to_bits());
    }
}

#[test]
fn plate_reverb_rings_stereo_and_handles_bad_rates() {
    for rate in RATES {
        let x = burst((rate as usize) / 2, 13);
        let mut plate = Plate::new(rate);
        plate.decay = 0.8;
        plate.damp = 0.3;
        plate.predelay = 0.01 * rate;
        let (mut l, mut r) = (Vec::with_capacity(x.len()), Vec::with_capacity(x.len()));
        for &s in &x {
            let (a, b) = plate.run(s);
            l.push(a);
            r.push(b);
        }
        assert_finite(&l);
        assert_finite(&r);
        assert!(rms(&l) > 0.01 && rms(&r) > 0.01);
        assert!(alike(&l, &r).abs() < 0.7, "plate stereo should decorrelate");
    }
    for rate in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let mut plate = Plate::new(rate);
        for _ in 0..200 {
            let (l, r) = plate.run(0.5);
            assert!(l.is_finite() && r.is_finite());
        }
    }
}

#[test]
fn rotary_spins_stereo_without_allocating() {
    for rate in RATES {
        let x = sine(rate, 440.0, (rate as usize) / 4);
        let mut rotary = Rotary::new(rate);
        rotary.fast = true;
        let (mut l, mut r) = (Vec::with_capacity(x.len()), Vec::with_capacity(x.len()));
        for &s in &x {
            let (a, b) = rotary.run(s);
            l.push(a);
            r.push(b);
        }
        assert_finite(&l);
        assert_finite(&r);
        assert!(rms(&l) > 0.1 && rms(&r) > 0.1);
    }
}
