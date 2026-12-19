//! The kick and the sub together: their laws. The kick is a sine swept
//! onto its note, held and then falling; the sub a sine on that note.
//! Every law is a bound on a level, a phase or a tuning measured here,
//! over a sweep of the phase between the two.

use super::*;
use crate::lowend::{
    Crossover, Cure, Duck, Listener, Lock, LowEnd, Split, Sweep, Tuner, Yield, start_delay,
    start_phase,
};
use crate::{Biquad, Part};
use std::f32::consts::FRAC_1_SQRT_2;

const CURES: [Cure; 5] = [
    Cure::Off,
    Cure::Start,
    Cure::Duck,
    Cure::Split,
    Cure::Yield,
];

/// A ratio of levels in dB.
fn db(ratio: f32) -> f32 {
    20.0 * ratio.max(1e-9).log10()
}

/// The samples of `x` from `from` to `to` seconds.
fn span(x: &[f32], rate: f32, from: f32, to: f32) -> &[f32] {
    &x[(from * rate) as usize..(to * rate) as usize]
}

/// How far apart two phases are (turns, 0..0.5).
fn turns_apart(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(1.0);
    d.min(1.0 - d)
}

/// A kick's stand-in struck `at` seconds in: `sweep` at full level for
/// `hold` seconds (in over a millisecond), then falling with time constant
/// `fall`.
fn kick(rate: f32, sweep: &Sweep, at: f32, (hold, fall): (f32, f32), n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(rate) - f64::from(at);
            if t < 0.0 {
                return 0.0;
            }
            let env = if t < f64::from(hold) {
                1.0
            } else {
                (-(t - f64::from(hold)) / f64::from(fall)).exp()
            };
            sweep.sample(t) * (env * (t / 0.001).min(1.0)) as f32
        })
        .collect()
}

/// A sub's stand-in struck `at` seconds in: `sweep` at full level (in over
/// a millisecond), held.
fn sub(rate: f32, sweep: &Sweep, at: f64, n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(rate) - at;
            if t < 0.0 {
                0.0
            } else {
                sweep.sample(t) * (t / 0.001).min(1.0) as f32
            }
        })
        .collect()
}

/// The sweep of a kick onto `note` from `turn`: from 200 Hz, landed within
/// a twentieth of a second.
fn kick_onto(note: f32, turn: f32) -> Sweep {
    Sweep {
        high: 200.0,
        land: note,
        tau: 0.01,
        turn,
    }
}

/// The sweep of an 808 onto `note` from `turn`.
fn hum_onto(note: f32, turn: f32) -> Sweep {
    Sweep {
        high: 2.2 * note,
        land: note,
        tau: 1.0 / 30.0,
        turn,
    }
}

/// `a` and `b` summed.
fn sum(a: &[f32], b: &[f32]) -> Vec<f32> {
    a.iter().zip(b).map(|(x, y)| x + y).collect()
}

/// What the pair loses against the two in step over a span (dB, 0 in
/// step).
fn under_step(a: &[f32], b: &[f32]) -> f32 {
    db(rms(&sum(a, b)) / (rms(a) + rms(b)))
}

/// A kick and a sub through a low end: what leaves, and the duck's gain a
/// sample.
fn through(low: &mut LowEnd, kick: &[f32], sub: &[f32]) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let mut out = (Vec::new(), Vec::new(), Vec::new());
    for (k, s) in kick.iter().zip(sub) {
        let [k, s] = low.run([*k, *s]);
        out.0.push(k);
        out.1.push(s);
        out.2.push(low.ducked());
    }
    out
}

#[test]
fn lowend_silence_in_is_silence_out_and_a_pair_that_ends_leaves_it_quiet() {
    for rate in RATES {
        for cure in CURES {
            let mut low = LowEnd::with(rate, cure);
            assert!(low.quiet());
            for _ in 0..1000 {
                assert_eq!(low.run([0.0, 0.0]), [0.0, 0.0]);
            }
            assert!(low.quiet(), "{cure:?} at {rate}: woken by silence");
            let n = (0.3 * rate) as usize;
            let k = kick(rate, &kick_onto(55.0, 0.0), 0.0, (0.15, 0.03), n);
            let s = sub(rate, &Sweep::held(55.0), 0.0, n);
            let (k, s, _) = through(&mut low, &k, &s);
            assert!(rms(&k) > 0.1 && rms(&s) > 0.01 && !low.quiet());
            let mut last = [1.0, 1.0];
            for _ in 0..(8.0 * rate) as usize {
                last = low.run([0.0, 0.0]);
            }
            assert_eq!(last, [0.0, 0.0], "{cure:?} at {rate}");
            assert!(low.quiet(), "{cure:?} at {rate}: never quiet again");
        }
    }
}

#[test]
fn lowend_the_same_input_gives_the_same_output() {
    for rate in RATES {
        for cure in CURES {
            let n = (0.5 * rate) as usize;
            let mut noise = Rand::new(7);
            let k: Vec<f32> = kick(rate, &kick_onto(49.0, 0.3), 0.05, (0.2, 0.03), n)
                .into_iter()
                .map(|v| v + 0.05 * noise.in_(-1.0, 1.0))
                .collect();
            let s = sub(rate, &hum_onto(49.0, 0.1), 0.0, n);
            let (mut a, mut b) = (LowEnd::with(rate, cure), LowEnd::with(rate, cure));
            let first = through(&mut a, &k, &s);
            assert_eq!(first, through(&mut b, &k, &s), "{cure:?} at {rate}");
            // (Reset, it is as it was made.)
            a.reset();
            assert_eq!(first, through(&mut a, &k, &s), "{cure:?} at {rate}, reset");
        }
    }
}

#[test]
fn lowend_nothing_allocates_once_it_is_made() {
    let mut lows = CURES.map(|cure| LowEnd::with(RATE, cure));
    let (mut lock, mut tuner) = (Lock::new(RATE, 55.0), Tuner::new(RATE));
    let mut ear = Listener::new(RATE);
    let (mut duck, mut split) = (Duck::new(RATE), Split::new(RATE, 110.0));
    let mut give = Yield::new(RATE, 110.0);
    let (kick, hum) = (kick_onto(55.0, 0.2), hum_onto(55.0, 0.0));
    let mut sum = 0.0;
    let before = assert_no_alloc::violation_count();
    assert_no_alloc::assert_no_alloc(|| {
        for i in 0..20_000u32 {
            let t = f64::from(i) / f64::from(RATE);
            let (k, s) = (kick.sample(t), hum.sample(t));
            for low in &mut lows {
                if i.is_multiple_of(5000) {
                    let cure = low.cure().value();
                    low.set(&[cure, 90.0 + i as f32 / 500.0, 0.002, 0.08, 20.0]);
                }
                let [a, b] = low.run([k, s]);
                sum += a + b + low.heard().over_powers() + low.ducked();
            }
            lock.hear(k);
            tuner.hear(k);
            ear.hear(k, s);
            sum += duck.run(k, s) + split.run(k, s).0 + give.run(k, -s).1 + give.gains().0;
            if i.is_multiple_of(1000) {
                sum += tuner.cents(55.0) + lock.phase() + lock.level() + lock.start(&hum);
                sum += start_phase(&kick, t, &hum) + start_delay(&kick, t, &hum) as f32;
                sum += ear.reading().apart() + ear.reading().under_step();
            }
        }
    });
    assert_eq!(
        assert_no_alloc::violation_count(),
        before,
        "the low end allocated while it ran"
    );
    assert!(sum.is_finite());
}

#[test]
fn lowend_wild_input_and_settings_give_finite_output() {
    for rate in RATES {
        let mut rand = Rand::new(11);
        let mut low = LowEnd::new(rate);
        let mut lock = Lock::new(rate, rand.wild(30.0, 120.0));
        let (mut duck, mut split) = (Duck::new(rate), Split::new(rate, rand.wild(40.0, 400.0)));
        let mut cross = Crossover::new(rate, rand.wild(40.0, 400.0));
        let (mut ear, mut tuner) = (Listener::new(rate), Tuner::new(rate));
        for i in 0..40_000u32 {
            if i.is_multiple_of(400) {
                let mut wild = || rand.wild(0.0, 3.0);
                low.set(&[wild(), wild() * 100.0, wild(), wild(), wild() * 10.0]);
                duck.times(wild(), wild());
                duck.depth(wild() * 10.0);
                split.tune(wild() * 100.0);
                cross.tune(wild() * 100.0);
                ear.window(wild());
                if i.is_multiple_of(4000) {
                    lock.tune(wild() * 40.0);
                }
            }
            let (k, s) = (rand.wild(-1.0, 1.0), rand.wild(-1.0, 1.0));
            let [a, b] = low.run([k, s]);
            let (c, d) = split.run(k, s);
            let (e, f) = cross.run(k);
            lock.hear(k);
            tuner.hear(s);
            ear.hear(k, s);
            let (heard, read) = (low.heard(), ear.reading());
            assert_finite(&[a, b, c, d, e, f, duck.run(k, s), duck.gain(), low.ducked()]);
            assert_finite(&[lock.off() as f32, lock.phase(), lock.level(), split.apart()]);
            assert_finite(&[tuner.cents(k), tuner.hz() as f32]);
            for r in [heard, read] {
                assert_finite(&[r.over_powers(), r.under_step(), r.over_louder(), r.apart()]);
            }
        }
    }
}

#[test]
fn lowend_with_the_cure_off_the_pair_passes_sample_for_sample() {
    for rate in RATES {
        for cure in [Cure::Off, Cure::Start] {
            let n = (0.4 * rate) as usize;
            let k = kick(rate, &kick_onto(55.0, 0.4), 0.02, (0.2, 0.03), n);
            let s = sub(rate, &hum_onto(55.0, 0.7), 0.0, n);
            let mut low = LowEnd::with(rate, cure);
            let (ko, so, _) = through(&mut low, &k, &s);
            let bits = |x: &[f32]| x.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&k), bits(&ko), "{cure:?} at {rate}: the kick");
            assert_eq!(bits(&s), bits(&so), "{cure:?} at {rate}: the sub");
            // (And its ear heard them: the pair was read.)
            assert!(low.heard().paired());
        }
    }
}

/// Two equal tones in step read nothing lost against their sum in step and
/// 3 dB over their powers; a quarter turn apart, their powers; against
/// each other, everything lost: under -60 dB (the reading's floor is
/// -120).
#[test]
fn lowend_the_listener_reads_what_the_phase_between_two_tones_loses() {
    for rate in RATES {
        let read = |apart: f32, level: f32| {
            let mut ear = Listener::new(rate);
            let (a, b) = (Sweep::held(55.0), Sweep {
                turn: apart,
                ..Sweep::held(55.0)
            });
            for i in 0..rate as usize {
                let t = i as f64 / f64::from(rate);
                ear.hear(a.sample(t), level * b.sample(t));
            }
            ear.reading()
        };
        let step = read(0.0, 1.0);
        assert!(step.under_step().abs() < 0.05, "{step:?}");
        assert!((step.over_powers() - 3.01).abs() < 0.05, "{step:?}");
        assert!((step.over_louder() - 6.02).abs() < 0.05, "{step:?}");
        assert!(step.apart() < 0.01, "{}", step.apart());
        let quarter = read(0.25, 1.0);
        assert!(quarter.over_powers().abs() < 0.3, "{quarter:?}");
        assert!((quarter.apart() - 0.25).abs() < 0.02, "{}", quarter.apart());
        let against = read(0.5, 1.0);
        assert!(against.over_powers() < -60.0, "{against:?}");
        assert!(against.apart() > 0.49, "{}", against.apart());
        // (Unequal tones in step still lose nothing against in step; one
        // against a tone twice its height leaves half of the louder.)
        let half = read(0.0, 0.5);
        assert!(half.under_step().abs() < 0.05, "{half:?}");
        let under = read(0.5, 0.5);
        assert!((under.over_louder() + 6.02).abs() < 0.1, "{under:?}");
        // (One alone: nothing is lost.)
        let alone = read(0.0, 0.0);
        assert!(!alone.paired() && alone.over_powers() == 0.0 && alone.apart() == 0.0);
    }
}

/// A sweep's phase is the integral of its frequency; it lands on its note
/// ahead of a held tone by `settled`; and it is within some cents of the
/// note from when it says.
#[test]
fn lowend_a_sweep_is_where_its_frequency_puts_it() {
    let mut rand = Rand::new(3);
    for _ in 0..20 {
        let sweep = Sweep {
            high: rand.in_(100.0, 900.0),
            land: rand.in_(30.0, 90.0),
            tau: rand.in_(0.005, 0.03),
            turn: rand.in_(0.0, 1.0),
        };
        let (end, steps) = (0.4f64, 200_000);
        let dt = end / f64::from(steps);
        let area: f64 = (0..steps)
            .map(|i| sweep.hz((f64::from(i) + 0.5) * dt) * dt)
            .sum();
        let turned = sweep.turns(end) - f64::from(sweep.turn);
        assert!((turned - area).abs() < 1e-6, "{turned} against {area}");
        let landed = sweep.turns(end) - f64::from(sweep.land) * end;
        assert!((landed - sweep.settled()).abs() < 1e-3, "{landed}");
        assert!((sweep.phase(end) - sweep.turns(end).rem_euclid(1.0)).abs() < 1e-12);
        let near = sweep.within(5.0);
        assert!((sweep.cents(near) - 5.0).abs() < 1e-6, "{}", sweep.cents(near));
        assert!(sweep.cents(near + 0.01) < 5.0 && sweep.cents(0.0) > 5.0);
    }
    assert_eq!(Sweep::held(55.0).within(5.0), 0.0);
    assert_eq!(Sweep::held(55.0).cents(0.1), 0.0);
}

/// The law of the start: whatever phase the kick's tail has and however
/// long after the kick the sub is struck, a sub started by the rule lands
/// in step with it (within 1 dB of the two in step), where a sub started
/// at zero ranges over more than 10 dB as the kick's phase is swept. The
/// same holds for a sub held back by the rule's delay instead.
#[test]
fn lowend_a_sub_started_by_the_rule_adds_to_the_kick_whatever_its_phase() {
    for (rate, note) in RATES.into_iter().zip([41.2, 55.0, 87.3]) {
        for age in [0.0f64, 0.037, 0.1] {
            let n = ((age + 0.36) * f64::from(rate)) as usize;
            let tail = (age as f32 + 0.25, age as f32 + 0.35);
            let mut zero = (f32::INFINITY, f32::NEG_INFINITY);
            for step in 0..16 {
                let sweep = Sweep {
                    high: 600.0,
                    land: note,
                    tau: 0.015,
                    turn: step as f32 / 16.0,
                };
                let k = kick(rate, &sweep, 0.0, (1.0, 0.03), n);
                let k = span(&k, rate, tail.0, tail.1);
                let lost = |hum: &Sweep, late: f64| {
                    let s = sub(rate, hum, age + late, n);
                    under_step(k, span(&s, rate, tail.0, tail.1))
                };
                let free = hum_onto(note, 0.0);
                let ruled = lost(&hum_onto(note, start_phase(&sweep, age, &free)), 0.0);
                assert!(ruled > -1.0, "{note} Hz, {age} s, from {step}: {ruled} dB");
                let delay = start_delay(&sweep, age, &free);
                assert!((0.0..1.0 / f64::from(note)).contains(&delay), "{delay}");
                let held = lost(&free, delay);
                assert!(held > -1.0, "{note} Hz, {age} s, from {step}: held {held} dB");
                let free = lost(&free, 0.0);
                zero = (zero.0.min(free), zero.1.max(free));
            }
            assert!(
                zero.1 - zero.0 > 10.0 && zero.1 > -1.0,
                "{note} Hz, {age} s: a sub from zero ranged {zero:?}"
            );
        }
    }
}

/// The same start from the ear: a lock hears the kick for a fifth of a
/// second and a sub started where it says lands in step with the tail
/// (within 1 dB of the two in step).
#[test]
fn lowend_a_sub_started_by_what_a_lock_hears_adds_to_the_kick() {
    for (rate, note) in RATES.into_iter().zip([55.0, 43.7, 82.4]) {
        for step in 0..8 {
            let sweep = Sweep {
                high: 600.0,
                land: note,
                tau: 0.015,
                turn: step as f32 / 8.0,
            };
            let heard = (0.2 * rate) as usize;
            let age = heard as f64 / f64::from(rate);
            let n = heard + (0.36 * rate) as usize;
            let k = kick(rate, &sweep, 0.0, (1.0, 0.03), n);
            let mut lock = Lock::new(rate, note);
            for x in &k[..heard] {
                lock.hear(*x);
            }
            let s = sub(rate, &hum_onto(note, lock.start(&hum_onto(note, 0.0))), age, n);
            let tail = (age as f32 + 0.25, age as f32 + 0.35);
            let lost = under_step(span(&k, rate, tail.0, tail.1), span(&s, rate, tail.0, tail.1));
            assert!(lost > -1.0, "{note} Hz from {step}: {lost} dB");
        }
    }
}

/// A lock reads a held tone's level within a fiftieth, its phase within a
/// hundredth of a turn and its distance from the note within a tenth of a
/// hertz, on the note or a few hertz off it.
#[test]
fn lowend_a_lock_reads_a_tones_level_and_phase() {
    for rate in RATES {
        for (note, off, turn) in [(55.0, 0.0, 0.3), (55.0, 2.0, 0.8), (41.2, -1.5, 0.05)] {
            let tone = Sweep {
                turn,
                ..Sweep::held(note + off)
            };
            let mut lock = Lock::new(rate, note);
            let n = rate as usize;
            for i in 0..n {
                lock.hear(0.5 * tone.sample(i as f64 / f64::from(rate)));
            }
            assert_near(lock.level(), 0.5, 1.02);
            let next = tone.phase(n as f64 / f64::from(rate)) as f32;
            let apart = turns_apart(lock.phase(), next);
            assert!(apart < 0.01, "{note} + {off} Hz: {apart} turns out");
            assert!((lock.off() as f32 - off).abs() < 0.1, "{}", lock.off());
        }
    }
}

/// The tuning reading: a kick whose tail settles on the note reads 0
/// cents, one a semitone over it 100, one under it -100, each within 4,
/// read after the kick has gone, however fast it fell; and a tone that
/// holds reads the same.
#[test]
fn lowend_the_tuning_reading_is_the_tails_distance_from_the_note_in_cents() {
    for rate in RATES {
        for note in [41.2f32, 55.0, 82.4] {
            for cents in [0.0f32, 100.0, -100.0, 35.0] {
                let sweep = Sweep {
                    high: 4.0 * note,
                    land: note * (cents / 1200.0).exp2(),
                    tau: 0.015,
                    turn: 0.1,
                };
                for fall in [0.02f32, 0.05, 0.3] {
                    let mut tuner = Tuner::new(rate);
                    assert_eq!(tuner.cents(note), 0.0);
                    for x in kick(rate, &sweep, 0.0, (0.3, fall), rate as usize) {
                        tuner.hear(x);
                    }
                    let read = tuner.cents(note);
                    assert!(
                        (read - cents).abs() < 4.0,
                        "{note} Hz at {rate}, falling over {fall}: {read} cents for {cents}"
                    );
                }
            }
        }
    }
}

/// The law of the duck, on a kick struck over a held sub as loud as it,
/// the phase between them swept. Before the kick the sub passes as it
/// came. Under the kick's body it is 18 dB down (within 1). It is back
/// within 1 dB three releases after the body ends. And over the body the
/// pair is within 1.5 dB of the kick alone whatever the phase, where
/// untreated it falls more than 10 dB under it at the worst phase.
#[test]
fn lowend_a_duck_keeps_the_pair_within_a_decibel_and_a_half_of_the_kick() {
    for rate in RATES {
        let n = (1.4 * rate) as usize;
        let at = 0.5;
        let k = kick(rate, &kick_onto(55.0, 0.0), at, (0.3, 0.02), n);
        let body = (at + 0.08, at + 0.3);
        let alone = rms(span(&k, rate, body.0, body.1));
        let mut worst = f32::INFINITY;
        for step in 0..16 {
            let hum = Sweep {
                turn: step as f32 / 16.0,
                ..Sweep::held(55.0)
            };
            let s = sub(rate, &hum, 0.0, n);
            let mut low = LowEnd::with(rate, Cure::Duck);
            let (ko, so, gain) = through(&mut low, &k, &s);
            let before = (at * rate) as usize - 1;
            assert_eq!(&k, &ko);
            assert_eq!(&s[..before], &so[..before], "ducked before the kick");
            let down = db(gain[((at + 0.15) * rate) as usize]);
            assert!((down + 18.0).abs() < 1.0, "from {step}: down {down} dB");
            let back = db(gain[((at + 0.3 + 3.0 * Duck::RELEASE) * rate) as usize]);
            assert!(back > -1.0, "from {step}: back to {back} dB");
            let pair = rms(span(&sum(&ko, &so), rate, body.0, body.1));
            let over = db(pair / alone);
            assert!(over.abs() < 1.5, "from {step}: the pair {over} dB over the kick");
            let raw = rms(span(&sum(&k, &s), rate, body.0, body.1));
            worst = worst.min(db(raw / alone));
        }
        assert!(worst < -10.0, "untreated, the worst phase lost {worst} dB");
    }
}

/// The crossover's two halves sum flat: at every frequency tried their sum
/// is as loud as the input within 0.02 dB; at the crossover each half is
/// 6 dB down (within 0.1); and sample for sample the sum is the input
/// through a second-order all-pass of a Butterworth's Q, within a
/// thousandth.
#[test]
fn lowend_a_crossovers_halves_sum_to_the_input() {
    for rate in RATES {
        for hz in [80.0f32, 120.0, 200.0] {
            for freq in [20.0, 40.0, 0.5 * hz, hz, 2.0 * hz, 500.0, 2000.0, 8000.0] {
                let mut cross = Crossover::new(rate, hz);
                let x = sine(rate, freq, (0.5 * rate) as usize);
                let (low, high): (Vec<f32>, Vec<f32>) = x.iter().map(|v| cross.run(*v)).unzip();
                let late = |x: &[f32]| rms(span(x, rate, 0.25, 0.5));
                let flat = db(late(&sum(&low, &high)) / late(&x));
                assert!(flat.abs() < 0.02, "{freq} Hz across {hz}: {flat} dB");
                if freq == hz {
                    let (l, h) = (db(late(&low) / late(&x)), db(late(&high) / late(&x)));
                    assert!((l + 6.02).abs() < 0.1 && (h + 6.02).abs() < 0.1, "{l} {h}");
                }
            }
            let mut cross = Crossover::new(rate, hz);
            let mut turned = Biquad::allpass(rate, hz, FRAC_1_SQRT_2);
            let mut noise = Rand::new(5);
            let mut out = 0.0f32;
            for _ in 0..(0.5 * rate) as usize {
                let x = noise.in_(-1.0, 1.0);
                let (low, high) = cross.run(x);
                out = out.max((low + high - turned.run(x)).abs());
            }
            assert!(out < 1e-3, "across {hz} at {rate}: {out} from its all-pass");
        }
    }
}

/// The law of the split, on a kick struck over a held sub as loud as it,
/// the crossover an octave over their note, the phase swept. The two come
/// apart under the kick and back together after it. Over the kick's body
/// the pair is within 1.5 dB of the sub alone whatever the phase, where
/// untreated it ranges over more than 10 dB. And a kick with no sub under
/// it keeps its level within 0.1 dB.
#[test]
fn lowend_a_split_leaves_the_bottom_to_the_sub_whatever_the_phase() {
    for rate in RATES {
        let n = (2.0 * rate) as usize;
        let at = 0.5;
        let k = kick(rate, &kick_onto(55.0, 0.0), at, (0.4, 0.02), n);
        let body = (at + 0.1, at + 0.4);
        let set = [Cure::Split.value(), 110.0, 0.003, 0.1, 18.0];
        let mut raw = (f32::INFINITY, f32::NEG_INFINITY);
        for step in 0..16 {
            let hum = Sweep {
                turn: step as f32 / 16.0,
                ..Sweep::held(55.0)
            };
            let s = sub(rate, &hum, 0.0, n);
            let mut low = LowEnd::new(rate);
            low.set(&set);
            let (ko, so, _) = through(&mut low, &k, &s);
            let alone = rms(span(&s, rate, body.0, body.1));
            let pair = db(rms(span(&sum(&ko, &so), rate, body.0, body.1)) / alone);
            assert!(pair.abs() < 1.5, "from {step}: the pair {pair} dB over the sub");
            let untreated = db(rms(span(&sum(&k, &s), rate, body.0, body.1)) / alone);
            raw = (raw.0.min(untreated), raw.1.max(untreated));
        }
        assert!(raw.1 - raw.0 > 10.0, "untreated, the pair ranged {raw:?}");
        // (How far apart, on the block alone.)
        let mut split = Split::new(rate, 110.0);
        let s = sub(rate, &Sweep::held(55.0), 0.0, n);
        let apart: Vec<f32> = (k.iter().zip(&s))
            .map(|(k, s)| {
                split.run(*k, *s);
                split.apart()
            })
            .collect();
        let read = |t: f32| apart[(t * rate) as usize];
        assert_eq!(read(at - 0.01), 0.0);
        assert!(read(at + 0.1) > 0.99 && read(at + 0.4 + 1.0) < 0.01);
        // (A kick alone keeps all of itself.)
        let mut split = Split::new(rate, 110.0);
        let whole: Vec<f32> = k.iter().map(|k| split.run(*k, 0.0).0).collect();
        let held = |x: &[f32]| rms(span(x, rate, body.0, body.1));
        let kept = db(held(&whole) / held(&k));
        assert!(kept.abs() < 0.1 && split.apart() == 0.0, "a kick alone: {kept} dB");
    }
}

/// The law of the yield, on two held tones of one note, the kick from
/// 12 dB under the sub to 12 dB over it, the phase between them swept.
/// The pair never falls more than 2 dB under the louder of the two alone,
/// whichever is the louder and whatever the phase, where untreated it
/// loses more than 10 dB at the worst. Where the two together are no less
/// than the louder alone (in step, and a quarter turn apart) nothing is
/// pressed: both pass sample for sample. And it is the quieter that gives
/// way: the louder passes sample for sample.
#[test]
fn lowend_the_quieter_yields_and_only_where_the_pair_is_less_than_the_louder() {
    let bits = |x: &[f32]| x.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
    for rate in RATES {
        let n = (4.0 * rate) as usize;
        let k = sub(rate, &Sweep::held(55.0), 0.0, n);
        let mut worst = f32::INFINITY;
        for over in [-12.0f32, -6.0, 0.0, 6.0, 12.0] {
            // (The louder at a half, the other under it.)
            let (kick_level, sub_level) = (
                0.5 * 10f32.powf(over.min(0.0) / 20.0),
                0.5 * 10f32.powf(-over.max(0.0) / 20.0),
            );
            let k: Vec<f32> = k.iter().map(|v| kick_level * v).collect();
            for step in 0..16 {
                let hum = Sweep {
                    turn: step as f32 / 16.0,
                    ..Sweep::held(55.0)
                };
                let s: Vec<f32> = (sub(rate, &hum, 0.0, n).iter())
                    .map(|v| sub_level * v)
                    .collect();
                let mut low = LowEnd::with(rate, Cure::Yield);
                let (ko, so, _) = through(&mut low, &k, &s);
                let late = |x: &[f32]| rms(span(x, rate, 3.0, 4.0));
                let louder = late(&k).max(late(&s));
                let raw = db(late(&sum(&k, &s)) / louder);
                let pair = db(late(&sum(&ko, &so)) / louder);
                let said = format!("kick {over} dB over the sub, {step} sixteenths apart");
                assert!(pair > -2.0, "{said}: the pair {pair} dB under the louder");
                worst = worst.min(raw);
                let same = |a: &[f32], b: &[f32]| {
                    bits(span(a, rate, 3.0, 4.0)) == bits(span(b, rate, 3.0, 4.0))
                };
                if raw >= 0.0 {
                    assert!(same(&k, &ko) && same(&s, &so), "{said}: pressed");
                    assert_eq!(low.yielded(), (1.0, 1.0));
                }
                // (Against each other and one clearly the louder: the
                // louder is not touched, the other is down.)
                if step == 8 && over != 0.0 {
                    let (kick_gain, sub_gain) = low.yielded();
                    if over > 0.0 {
                        assert!(same(&k, &ko) && db(sub_gain) < -15.0, "{said}: {sub_gain}");
                    } else {
                        assert!(same(&s, &so) && db(kick_gain) < -15.0, "{said}: {kick_gain}");
                    }
                }
            }
        }
        assert!(worst < -10.0, "untreated, the worst lost {worst} dB");
    }
}

/// A kick struck over a held sub as loud as it and against it: before the
/// kick the sub passes as it came; over the kick's body the pair is within
/// 2 dB of the kick alone; and four releases after the body both pass
/// again within 1 dB.
#[test]
fn lowend_a_yield_lets_go_when_the_kick_has_gone() {
    for rate in RATES {
        let n = (1.4 * rate) as usize;
        let at = 0.5;
        let k = kick(rate, &kick_onto(55.0, 0.0), at, (0.3, 0.02), n);
        let hum = Sweep {
            turn: 7.0 / 16.0,
            ..Sweep::held(55.0)
        };
        let s = sub(rate, &hum, 0.0, n);
        let mut give = Yield::new(rate, 120.0);
        let mut gains = Vec::new();
        let (ko, so): (Vec<f32>, Vec<f32>) = (k.iter().zip(&s))
            .map(|(k, s)| {
                let out = give.run(*k, *s);
                gains.push(give.gains());
                out
            })
            .unzip();
        let before = (at * rate) as usize - 1;
        assert_eq!(&s[..before], &so[..before], "pressed before the kick");
        let body = |x: &[f32]| rms(span(x, rate, at + 0.08, at + 0.3));
        let raw = db(body(&sum(&k, &s)) / body(&k));
        let pair = db(body(&sum(&ko, &so)) / body(&k));
        assert!(raw < -10.0 && pair.abs() < 2.0, "untreated {raw} dB, yielding {pair} dB");
        let (kick_gain, sub_gain) = gains[((at + 0.3 + 4.0 * Duck::RELEASE) * rate) as usize];
        assert!(
            db(kick_gain) > -1.0 && db(sub_gain) > -1.0,
            "after the kick: {kick_gain} and {sub_gain}"
        );
    }
}
