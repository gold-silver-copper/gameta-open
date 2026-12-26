//! Envelopes: "times are in seconds and exact to the sample at the rate
//! they were built for".

use super::*;
use crate::env::Stage;
use crate::*;

#[test]
fn an_adsr_reaches_each_stage_on_its_sample_at_every_rate() {
    for rate in RATES {
        let n = |seconds: f32| (seconds * rate).round() as usize;
        let mut env = Adsr::new(rate, 0.01, 0.02, 0.4, 0.05);
        assert!(env.done() && env.stage() == Stage::Idle && env.sample() == 0.0);
        env.gate(true);
        assert_eq!(env.stage(), Stage::Attack);
        // A straight line up to 1, there on the attack's last sample.
        let attack = take(n(0.01), || env.sample());
        assert!(attack.windows(2).all(|w| w[1] > w[0]));
        assert_near(attack[attack.len() / 2 - 1], 0.5, 1.01);
        assert!(attack[attack.len() - 2] < 1.0 && attack[attack.len() - 1] == 1.0);
        assert_eq!(env.stage(), Stage::Decay);
        let decay = take(n(0.02), || env.sample());
        assert!(decay.windows(2).all(|w| w[1] < w[0]));
        assert!(decay[decay.len() - 2] > 0.4 && decay[decay.len() - 1] == 0.4);
        // It holds while the gate is on.
        assert_eq!(env.stage(), Stage::Sustain);
        assert!(take(n(0.5), || env.sample()).iter().all(|v| *v == 0.4));
        assert!(!env.done());
        env.gate(false);
        assert_eq!(env.stage(), Stage::Release);
        let release = take(n(0.05), || env.sample());
        assert!(release[release.len() - 2] > 0.0 && release[release.len() - 1] == 0.0);
        assert!(env.done() && env.level() == 0.0 && env.sample() == 0.0);
        // The gate going off again does nothing to an idle envelope.
        env.gate(false);
        assert!(env.done());
    }
}

#[test]
fn a_retrigger_rises_from_where_the_level_is() {
    let mut env = Adsr::new(RATE, 0.01, 0.01, 0.5, 0.1);
    env.gate(true);
    take(960, || env.sample());
    env.gate(false);
    take(960, || env.sample());
    let from = env.level();
    assert!(from > 0.3 && from < 0.5);
    env.gate(true);
    // The whole way up takes the attack, so the rest takes its share: no
    // jump down to 0, no faster than the attack's slope.
    let rise = take((0.01 * (1.0 - from) * RATE).round() as usize, || {
        env.sample()
    });
    assert!(rise[0] > from && rise[0] - from < 1.5 / 480.0);
    assert!(
        rise.windows(2)
            .all(|w| w[1] > w[0] && w[1] - w[0] < 1.5 / 480.0)
    );
    assert_eq!(rise[rise.len() - 1], 1.0);
    // Released during the attack, it falls from where it had got to.
    let mut env = Adsr::new(RATE, 0.01, 0.01, 0.5, 0.01);
    env.gate(true);
    take(240, || env.sample());
    let from = env.level();
    env.gate(false);
    let fall = take(480, || env.sample());
    assert!(fall[0] < from && fall[0] > from - 1.5 / 480.0);
    assert!(env.done());
}

#[test]
fn a_percussive_adsr_is_done_after_its_decay() {
    let mut env = Adsr::new(RATE, 0.001, 0.01, 0.0, 1.0);
    env.gate(true);
    take(48 + 479, || env.sample());
    assert!(!env.done());
    assert_eq!(env.sample(), 0.0);
    assert!(env.done());
}

#[test]
fn an_exponential_adsr_falls_60_db_in_its_time() {
    let mut env = Adsr::new(RATE, 0.001, 0.1, 0.0, 0.2).exponential();
    env.gate(true);
    let attack = take(48, || env.sample());
    // The attack stays a straight line.
    assert_near(attack[23], 0.5, 1.01);
    let decay = take(4800, || env.sample());
    // Half the time is half the decibels: 30 dB down.
    assert_near(decay[2399], 0.001f32.sqrt(), 1.02);
    assert_near(decay[4798], 0.001, 1.02);
    assert!(env.done() && decay[4799] == 0.0);
    // The release falls the same way, toward silence from the sustain.
    let mut env = Adsr::new(RATE, 0.001, 0.001, 0.5, 0.2).exponential();
    env.gate(true);
    take(200, || env.sample());
    env.gate(false);
    let release = take(9600, || env.sample());
    assert_near(release[4799], 0.5 * 0.001f32.sqrt(), 1.02);
    assert!(release.windows(2).all(|w| w[1] < w[0]));
}

#[test]
fn an_adsr_stays_between_0_and_1_whatever_it_is_asked() {
    let mut rand = Rand::new(5);
    for exponential in [false, true] {
        let mut env = Adsr::new(RATE, 0.0, 0.0, 7.0, 0.0);
        if exponential {
            env = env.exponential();
        }
        // No time at all is one sample a stage, and a sustain past 1 is 1.
        env.gate(true);
        assert_eq!([env.sample(), env.sample(), env.sample()], [1.0; 3]);
        env.gate(false);
        assert_eq!(env.sample(), 0.0);
        for i in 0..100_000 {
            match rand.below(400) {
                0 => env.gate(true),
                1 => env.gate(false),
                2 => env.set(
                    rand.in_(-0.01, 0.05),
                    rand.in_(-0.01, 0.05),
                    rand.in_(-1.0, 2.0),
                    rand.in_(-0.01, 0.05),
                ),
                _ => {}
            }
            let y = env.sample();
            assert!((0.0..=1.0).contains(&y), "sample {i}: {y}");
            assert_eq!(y, env.level());
            assert_eq!(env.done(), env.stage() == Stage::Idle);
        }
    }
}

#[test]
fn new_times_are_used_from_the_next_stage() {
    let mut env = Adsr::new(RATE, 0.01, 0.01, 0.5, 0.01);
    env.gate(true);
    take(100, || env.sample());
    env.set(0.01, 0.1, 0.25, 0.02);
    // The attack under way keeps its time; the decay is the new one.
    take(380, || env.sample());
    assert_eq!(env.stage(), Stage::Decay);
    take(4799, || env.sample());
    assert_eq!(env.stage(), Stage::Decay);
    assert_eq!(env.sample(), 0.25);
    env.gate(false);
    take(959, || env.sample());
    assert!(!env.done());
    env.sample();
    assert!(env.done());
}

/// A gate that goes off and on again within a sample is as one that stayed
/// on, wherever it was: no new attack.
#[test]
fn a_gate_resumed_is_one_that_never_went_off() {
    for exp in [false, true] {
        // (In its attack, in its decay, on its sustain.)
        for at in [200, 900, 3_000] {
            let play = |blink: bool| -> Vec<f32> {
                let mut env = Adsr::new(RATE, 0.01, 0.02, 0.6, 0.1);
                if exp {
                    env = env.exponential();
                }
                env.gate(true);
                take(at, || env.sample());
                if blink {
                    env.gate(false);
                    env.resume();
                }
                take(4_000, || env.sample())
            };
            let (held, blinked) = (play(false), play(true));
            for (i, (a, b)) in held.iter().zip(&blinked).enumerate() {
                assert!((a - b).abs() < 0.12, "gone at {at}, {i} on: {b} for {a}");
                assert!(at > 200 || !exp || (a - b).abs() < 1e-3);
            }
            assert!((held[3_999] - blinked[3_999]).abs() < 1e-5);
        }
    }
    // One not let go is left as it is.
    let mut env = Adsr::new(RATE, 0.01, 0.02, 0.6, 0.1);
    env.resume();
    assert!(env.done());
}
