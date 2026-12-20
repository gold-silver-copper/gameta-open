//! Synthetic probes for the electric guitar, independent of a score.
//! `cargo run --release -p dsp --example guitar-lab`

use dsp::measure::{band_power, rms};
use dsp::{Guitar, GuitarPatch, KsString, Part, Touch, Voicing, guitar::rig};
use std::f64::consts::TAU;

const RATE: f32 = 48_000.0;
const PATCH: GuitarPatch = GuitarPatch {
    pickup: true,
    double: 0.0,
    choke: false,
    voicing: Some(Voicing::HEAVY),
    ..GuitarPatch::RHYTHM
};

fn hear(g: &mut Guitar, n: usize) -> Vec<f32> {
    (0..n)
        .map(|_| {
            let [left, _] = g.run_takes();
            left
        })
        .collect()
}

// A paired intervention: give two strings opposite histories and the same
// second stroke, so even the scrape cancels. Compare their difference to
// that of their unpicked twins over the next (almost) complete period.
fn strike_again(pulse: bool, hardness: f32) {
    let stroke = |s: &mut KsString, a| {
        if pulse {
            s.pulse(a, 0.12, hardness);
        } else {
            s.pick(a, 0.12, hardness);
        }
    };
    let wave = |amp, again| {
        let mut s = KsString::new(RATE, 40.0, 100.0, 4.0, 0.8, 3);
        stroke(&mut s, amp);
        for _ in 0..4000 {
            s.run(0.0);
        }
        if again {
            stroke(&mut s, 1.0);
        }
        (0..475).map(|_| s.run(0.0)).collect::<Vec<_>>()
    };
    let residual = |again| {
        wave(1.0, again)
            .iter()
            .zip(wave(-1.0, again))
            .map(|(x, y)| 0.5 * (x - y))
            .collect::<Vec<_>>()
    };
    let (before, after) = (residual(false), residual(true));
    println!(
        "pulse={pulse} hardness={hardness} history RMS {:.5} -> {:.5}, retained energy {:.3}%",
        rms(&before),
        rms(&after),
        100.0 * (rms(&after) / rms(&before)).powi(2)
    );
}

// Magnitude against a known phase trajectory, Hann weighted.
fn amplitude(x: &[f32], cycles: impl Fn(f64) -> f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, y) in x.iter().enumerate() {
        let w = 1.0 - (TAU * i as f64 / x.len() as f64).cos();
        let (s, c) = (TAU * cycles(i as f64 / f64::from(RATE))).sin_cos();
        re += w * c * f64::from(*y);
        im += w * s * f64::from(*y);
    }
    re.hypot(im)
}

fn stiffness(hz: f32) -> f64 {
    // Force the same string, open and at fret twelve.
    let mut g = Guitar::for_node(RATE, PATCH, 110.0, 5, 1);
    g.start(1, Touch::Picked, (hz, 0.9), 96_000, false, 0);
    let x = hear(&mut g, 48_000);
    let peak = |n: f64| {
        let mut center = n * f64::from(hz);
        for step in [1.0, 0.1, 0.01] {
            let mut best = 0.0;
            let start = center;
            for i in -10..=12 {
                let f = start + step * f64::from(i);
                let a = amplitude(&x, |t| f * t);
                if a > best {
                    best = a;
                    center = f;
                }
            }
        }
        center
    };
    let (one, five) = (peak(1.0), peak(5.0));
    let q = (five / (5.0 * one)).powi(2);
    let b = (q - 1.0) / (25.0 - q);
    println!("{hz} Hz: partials 1,5 = {one:.2}, {five:.2} Hz, B = {b:.3e}");
    b
}

fn bend() {
    // A dark string, no stiffness: reduce unrelated upper partials. Follow
    // the carrier through a one-semitone bend, and its two shifted copies.
    let patch = GuitarPatch { stiff: 0.0, bright: 0.0, ..PATCH };
    let mut g = Guitar::for_node(RATE, patch, 82.4, 7, 6);
    g.start(1, Touch::Bend(1), (430.0, 0.8), 48_000, false, 0);
    let mut amp = rig(RATE, Voicing::HEAVY);
    let dry = hear(&mut g, 48_000);
    let driven: Vec<_> = dry.iter().map(|y| amp.run(*y)).collect();
    for (name, x) in [("coil", dry), ("rig", driven)] {
        let k = 2f64.ln() / 12.0;
        let at = |shift: f64| amplitude(&x, |t| 430.0 * (k * t).exp_m1() / k + shift * t);
        let carrier = at(0.0);
        for shift in [-1510.0, -1500.0, -1490.0, 1490.0, 1500.0, 1510.0] {
            println!("bend {name} {shift:+} Hz {:.1} dBc", 20.0 * (at(shift) / carrier).log10());
        }
    }
}

// Drive with a pure sine, force just one pass with very high loss. This
// isolates the pickup taps from the string's other partials and from the
// rig. A one-semitone tension change in one second moves the taps.
fn moving_taps() {
    let mut s = KsString::new(RATE, 80.0, 430.0, 0.001, 1.0, 1);
    let mut amp = rig(RATE, Voicing::HEAVY);
    let x: Vec<_> = (0..48_000).map(|i| {
        let t = i as f32 / RATE;
        if i % 32 == 0 {
            s.retune(430.0 * 2f32.powf(t / 12.0));
        }
        s.run(0.1 * (std::f32::consts::TAU * 430.0 * t).sin());
        s.pickup(0.14)
    }).collect();
    let y: Vec<_> = x.iter().map(|y| amp.run(*y)).collect();
    for (name, wave) in [("pickup", x), ("rig", y)] {
        let at = |hz| amplitude(&wave, |t| t * hz);
        let carrier = at(430.0);
        for shift in [1490.0, 1500.0, 1510.0] {
            let side = at(430.0 + shift).max(at(430.0 - shift));
            println!("sine {name} ±{shift} Hz {:.1} dBc", 20.0 * (side / carrier).log10());
        }
    }
}

fn transition(from: f32, to: f32, legato: bool) {
    let mut g = Guitar::for_node(RATE, PATCH, 46.25, 7, 8);
    g.start(1, Touch::Picked, (from, 0.9), 48_000, false, 0);
    hear(&mut g, 4800);
    g.start(2, Touch::Picked, (to, 0.9), 48_000, legato, 0);
    let x = hear(&mut g, 1440);
    let strings = (0..g.strings_total()).filter(|i| g.held_by(*i).is_some()).count();
    let top = band_power(&x, RATE, 512, 128, &[(3000.0, 8000.0)]);
    println!(
        "{from}->{to} legato={legato}: {strings} strings, 30 ms RMS {:.4}, attack 3-8 kHz {:.1} dB",
        rms(&x),
        10.0 * top.iter().sum::<f32>().log10()
    );
}

// The same two notes in either order, approached from fret four.
fn chord() {
    for order in [[34.0, 35.0], [35.0, 34.0]] {
        let mut g = Guitar::for_node(RATE, PATCH, dsp::hz(30.0), 7, 8);
        g.start(1, Touch::Picked, (dsp::hz(34.0), 0.9), 48_000, false, 0);
        hear(&mut g, 4800);
        g.release(1);
        for (i, pitch) in order.into_iter().enumerate() {
            g.start(2 + i as u64, Touch::Picked, (dsp::hz(pitch), 0.9), 48_000, false, 0);
        }
        hear(&mut g, 1440);
        println!("adjacent dyad {order:?} steals {}", g.steals());
    }
}

// Does a strum's peak follower reflect the three successive onsets?
fn strum() {
    let patch = GuitarPatch {
        double: 0.0,
        voicing: None,
        strum: 0.01,
        ..GuitarPatch::RHYTHM
    };
    let mut g = Guitar::for_node(RATE, patch, 40.0, 3, 8);
    for (i, hz) in [110.0, 164.8, 220.0].into_iter().enumerate() {
        g.start(i as u64 + 1, Touch::Picked, (hz, 0.9), 48_000, false, 0);
    }
    for i in 0..1000 {
        if matches!(i, 1 | 470 | 490 | 950 | 970) {
            println!("strum level at {i}: {:.3}", g.level());
        }
        g.run_takes();
    }
}

fn main() {
    for pulse in [true, false] {
        for hardness in [0.2, 0.9] {
            strike_again(pulse, hardness);
        }
    }
    let open = stiffness(110.0);
    let stopped = stiffness(220.0);
    println!("B ratio octave/open {:.2}", stopped / open);
    for legato in [false, true] {
        transition(46.25, 49.0, legato);
        transition(49.0, 46.25, legato);
    }
    bend();
    moving_taps();
    chord();
    strum();
}
