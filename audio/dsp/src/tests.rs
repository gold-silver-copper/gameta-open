//! What the blocks promise, checked: the README's three promises for every
//! block (any sample rate, no allocation while processing, the same sound
//! for the same seed) and each block's own (its doc comment). Sounds are
//! measured (level, pitch, ring time, what a filter passes), never compared
//! with a recording.

mod basics;
mod bass808;
mod brass;
mod cello;
mod clavinet;
mod drums;
mod dynamics;
mod effects;
mod env;
mod filters;
mod guitar;
mod harpsichord;
mod instruments;
mod kitbody;
mod lowend;
mod measure;
mod organ;
mod parts;
mod piano;
mod plucked;
mod resonators;
mod rest;
mod space;
mod struck;
mod sung;
mod tines;
mod tonewheels;
mod wind;
mod wobble;

use crate::Tag;
use crate::White;
pub use crate::measure::{peak, rms};
use std::f64::consts::TAU;

/// The name `n` of a note (never 0).
fn named(n: u32) -> Tag {
    Tag::new(n).unwrap()
}

pub const RATE: f32 = 48_000.0;
/// The rates the README names.
pub const RATES: [f32; 3] = [44_100.0, 48_000.0, 96_000.0];

/// CD sample rate used by the acoustic instrument test modules (`const R`).
pub const CD_RATE: f32 = 44_100.0;

/// Slice of `x` from `from` to `to` seconds at [`CD_RATE`], clamped to `x.len()`.
pub fn span(x: &[f32], from: f32, to: f32) -> &[f32] {
    &x[(from * CD_RATE) as usize..((to * CD_RATE) as usize).min(x.len())]
}

/// From `from` to `to` seconds of `x` at [`RATE`].
pub fn part(x: &[f32], from: f32, to: f32) -> &[f32] {
    &x[(from * RATE) as usize..((to * RATE) as usize).min(x.len())]
}

/// How `loud` (dB) each of `keys` is, none `most` dB louder or softer than the
/// next.
pub fn assert_even(
    keys: std::ops::RangeInclusive<u8>,
    most: f32,
    loud: impl Fn(f32) -> f32,
) -> Vec<f32> {
    let all: Vec<f32> = keys.clone().map(|n| loud(f32::from(n))).collect();
    for (key, w) in keys.zip(all.windows(2)) {
        let step = w[1] - w[0];
        assert!(step.abs() < most, "{step} dB after key {key}");
    }
    all
}

/// RMS level in dBFS of `span(x, from, to)`.
pub fn span_level(x: &[f32], from: f32, to: f32) -> f32 {
    crate::measure::amp_db(rms(span(x, from, to)))
}

/// Amplitude ratio in dB, floored at `1e-12` (`-240 dB`).
pub fn db_floor(x: f32) -> f32 {
    20.0 * x.max(1e-12).log10()
}

/// Share of RMS energy in `x` passing a 2nd-order high-pass at `freq` Hz (at `rate`).
pub fn share_above_at(x: &[f32], rate: f32, freq: f32) -> f32 {
    use crate::Part as _;
    let mut hp = crate::Biquad::highpass(rate, freq, 0.7);
    rms(&x.iter().map(|v| hp.run(*v)).collect::<Vec<_>>()) / rms(x)
}

/// Amplitude in dBFS of harmonic `k` of `f` Hz in `x` (at [`CD_RATE`]).
pub fn harmonic_db(x: &[f32], f: f32, k: f32) -> f32 {
    crate::measure::amp_db(tone(x, CD_RATE, f * k))
}

/// Pitch error in cents of `loudest(x, CD_RATE, near * lo, near * hi)` relative to `near`.
pub fn cents_within(x: &[f32], near: f32, lo: f32, hi: f32) -> f32 {
    1200.0 * (loudest(x, CD_RATE, near * lo, near * hi) / near).log2()
}

/// Harmonic brightness of `x` at `f`: power-weighted mean harmonic number (`1` for a sine).
pub fn harmonic_bright(x: &[f32], f: f32) -> f32 {
    let power = |k: usize| tone(x, CD_RATE, f * k as f32).powi(2);
    let top = ((0.45 * CD_RATE / f) as usize).clamp(2, 20);
    let all: f32 = (1..=top).map(power).sum();
    (1..=top).map(|k| k as f32 * power(k)).sum::<f32>() / all
}

pub fn mean(x: &[f32]) -> f32 {
    (x.iter().map(|v| f64::from(*v)).sum::<f64>() / x.len().max(1) as f64) as f32
}

/// The amplitude of the sine at `freq` Hz in `x` (Goertzel's sum: one
/// multiply a sample).
pub fn tone(x: &[f32], rate: f32, freq: f32) -> f32 {
    let turn = 2.0 * (TAU * f64::from(freq) / f64::from(rate)).cos();
    let (mut a, mut b) = (0.0, 0.0);
    for v in x {
        (a, b) = (f64::from(*v) + turn * a - b, a);
    }
    (2.0 * (a * a + b * b - turn * a * b).max(0.0).sqrt() / x.len().max(1) as f64) as f32
}

/// The frequency between `low` and `high` Hz at which `x` is loudest: a
/// sweep fine enough not to step over the peak, then twice closer.
pub fn loudest(x: &[f32], rate: f32, low: f32, high: f32) -> f32 {
    let seconds = x.len() as f32 / rate;
    let steps = (((high - low) * seconds * 3.0) as usize).clamp(8, 300);
    let (mut low, mut high, mut steps) = (low, high, steps);
    let mut best = low;
    for _ in 0..3 {
        let step = (high - low) / steps as f32;
        best = (0..=steps)
            .map(|i| low + step * i as f32)
            .map(|f| (f, tone(x, rate, f)))
            .fold(
                (low, 0.0),
                |best, now| if now.1 > best.1 { now } else { best },
            )
            .0;
        (low, high, steps) = (best - step, best + step, 10);
    }
    best
}

pub fn sine(rate: f32, freq: f32, n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| (TAU * f64::from(freq) * i as f64 / f64::from(rate)).sin() as f32)
        .collect()
}

/// Where a note near `f` is (Hz): the middle of the power within
/// `wide` of `f` either way, as a share of it. (Strings a few cents
/// apart, or a vibrato's side lines, lie evenly about the note.)
pub fn middle(x: &[f32], rate: f32, f: f32, wide: f32) -> f32 {
    let lines = (-40..=40).map(|k| f * (1.0 + wide * k as f32 / 40.0));
    let (mut all, mut at) = (0.0f64, 0.0f64);
    for line in lines {
        let power = f64::from(tone(x, rate, line)).powi(2);
        all += power;
        at += power * f64::from(line);
    }
    (at / all.max(1e-30)) as f32
}

/// Where the middle of a note's power lies (Hz), over its harmonics up
/// to 8 kHz: how bright it is.
pub fn centroid(x: &[f32], rate: f32, f: f32) -> f32 {
    let top = ((8000.0 / f) as usize).min(60);
    let power = |k: usize| tone(x, rate, f * k as f32).powi(2);
    let all: f32 = (1..=top).map(power).sum();
    (1..=top).map(|k| k as f32 * f * power(k)).sum::<f32>() / all
}

/// Where the middle of the power of `x` lies over its whole spectrum
/// (Hz), and the share of its power over `hz`: read over frames of 4096
/// samples, so a vibrato's spread lines are read where they are.
pub fn spectrum(x: &[f32], rate: f32, hz: f32) -> (f32, f32) {
    let (mut all, mut at, mut over) = (0.0f64, 0.0f64, 0.0f64);
    let frame = 4096;
    crate::measure::spectra(x, frame, frame / 2, |bins| {
        for (k, p) in bins.iter().enumerate().skip(1) {
            let (f, p) = (k as f64 * f64::from(rate) / frame as f64, f64::from(*p));
            all += p;
            at += f * p;
            if f > f64::from(hz) {
                over += p;
            }
        }
    });
    ((at / all.max(1e-30)) as f32, (over / all.max(1e-30)) as f32)
}

/// `n` samples of whatever `f` gives.
pub fn take(n: usize, f: impl FnMut() -> f32) -> Vec<f32> {
    std::iter::repeat_with(f).take(n).collect()
}

/// `n` stereo samples of whatever `f` gives, as (left, right).
pub fn take2(n: usize, f: impl FnMut() -> (f32, f32)) -> (Vec<f32>, Vec<f32>) {
    std::iter::repeat_with(f).take(n).unzip()
}

#[track_caller]
pub fn assert_finite(x: &[f32]) {
    if let Some(i) = x.iter().position(|v| !v.is_finite()) {
        panic!("sample {i} is {}", x[i]);
    }
}

/// The true peak of `x` by a meter that shares nothing with the crate's
/// own ([`crate::Between`]): sixteen points a sample, each worked out in
/// double precision from 64 samples either side through a far steeper
/// window, with silence before and after `x`, as a file is played. It
/// reads a tone's crest within 0.05 dB up to 0.45 of the rate. Slow: for
/// short sounds.
pub fn reference_peak(x: &[f32]) -> f32 {
    const POINTS: usize = 16;
    const REACH: usize = 64;
    let bessel = |x: f64| {
        let (mut sum, mut term) = (1.0f64, 1.0f64);
        for k in 1..60 {
            term *= (x / (2.0 * k as f64)).powi(2);
            sum += term;
        }
        sum
    };
    let rows: Vec<Vec<f64>> = (1..POINTS)
        .map(|point| {
            let at = (REACH - 1) as f64 + point as f64 / POINTS as f64;
            let row: Vec<f64> = (0..2 * REACH)
                .map(|i| {
                    let away = i as f64 - at;
                    let x = std::f64::consts::PI * away;
                    let edge = (1.0 - (away / REACH as f64).powi(2)).max(0.0).sqrt();
                    x.sin() / x * bessel(12.0 * edge)
                })
                .collect();
            let sum: f64 = row.iter().sum();
            row.iter().map(|w| w / sum).collect()
        })
        .collect();
    let padded: Vec<f64> = std::iter::repeat_n(0.0, REACH)
        .chain(x.iter().map(|v| f64::from(*v)))
        .chain(std::iter::repeat_n(0.0, REACH))
        .collect();
    let mut most = f64::from(peak(x));
    for span in padded.windows(2 * REACH) {
        for row in &rows {
            let point: f64 = row.iter().zip(span).map(|(w, s)| w * s).sum();
            most = most.max(point.abs());
        }
    }
    most as f32
}

/// `a` is within `by` times of `b`, either way.
#[track_caller]
pub fn assert_near(a: f32, b: f32, by: f32) {
    assert!(
        a.is_finite() && a <= b * by && a >= b / by,
        "{a} is not within {by} times of {b}"
    );
}

/// The numbers a property is tried on: the crate's own seeded noise.
pub struct Rand(White);

impl Rand {
    pub fn new(seed: u32) -> Rand {
        Rand(White::new(seed))
    }

    /// Uniform in `low..high`.
    pub fn in_(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * 0.5 * (self.0.sample() + 1.0)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.in_(0.0, n as f32) as usize).min(n.saturating_sub(1))
    }

    /// A number a careless caller might pass: mostly in `low..high`, now
    /// and then far outside it, zero, infinite or not a number.
    pub fn wild(&mut self, low: f32, high: f32) -> f32 {
        match self.below(12) {
            0 => f32::NAN,
            1 => f32::INFINITY,
            2 => f32::NEG_INFINITY,
            3 => 0.0,
            4 => -self.in_(low, high).abs() * 1e6,
            5 => self.in_(low, high).abs() * 1e6,
            _ => self.in_(low, high),
        }
    }
}

/// The README's second promise: a block allocates when it is built, never
/// while it processes. Every block is built here, then run with the
/// allocator refusing.
#[test]
fn no_block_allocates_while_it_processes() {
    use crate::*;
    let r = RATE;
    let mut noise = White::new(1);
    let mut osc = Osc::new(r, Wave::Saw);
    let mut pink = Pink::new(2);
    let mut adsr = Adsr::new(r, 0.001, 0.01, 0.5, 0.01).exponential();
    let vibrato = Vibrato {
        rate: 5.0,
        depth: 0.3,
        delay: 0.01,
    };
    let (mut biquad, mut pole, mut svf) = (
        Biquad::lowpass(r, 900.0, 1.0),
        OnePole::new(r, 500.0),
        Svf::new(r, 700.0, 2.0),
    );
    let mut echo = Echo::new(r);
    let mut reverb = Reverb::new(r);
    let mut cassette = Tape::new(r);
    let (mut amp, mut cab) = (Amp::new(r), Cab::new(r));
    let mut guitar = Guitar::for_node(
        r,
        GuitarPatch {
            octave: 0.5,
            vibrato: (5.0, 0.3),
            glide: 0.05,
            ..GuitarPatch::RHYTHM
        },
        40.0,
        5,
        8,
    );
    let mut master = crate::master(r);
    master.set(&MasterSettings::BAND.values());
    let (mut kick, mut snare, mut hat) = (
        Kick::new(r, 6),
        Drum::new(r, 7, DrumTone::SNARE),
        Cymbal::hat(r, 8),
    );
    let mut harpsichord = Harpsichord::new(r, 9);
    let mut organ = Organ::new(r, Registration::ORGAN);
    let mut wheels = Tonewheels::new(r, 9);
    let mut clavinet = Clavinet::new(r, 9);
    let mut pad = Pad::new(r, 10);
    let mut ensemble = Ensemble::new(r);
    let mut supersaw = Supersaw::pad(r, 10);
    let mut choir = Singers::new(r, Choir::CHOIR, 11);
    let (mut oud, mut kanun, mut nylon) = (
        Plucked::new(r, Lute::OUD, 5),
        Plucked::new(r, Lute::KANUN, 5),
        Plucked::new(r, Lute::CLASSICAL, 5),
    );
    let (mut vibes, mut tam_tam) = (
        Struck::new(r, Idiophone::VIBES, 5),
        Struck::new(r, Idiophone::TAM_TAM, 5),
    );
    let mut piano = Piano::new(r, 5);
    let mut string = KsString::new(r, 40.0, 110.0, 2.0, 0.7, 12);
    let mut modal = Modal::new(r, [(440.0, 2.0, 1.0), (880.0, 1.0, 0.5)]);
    let mut over = Oversampled::<4, AdaaTanh>::new(AdaaTanh::default());
    let mut smoother = Smoother::new(r, 0.01, 0.0);
    let mut cello = crate::cello::Cello::new(2.0 * r, 3);
    let (mut bow, mut hand) = (crate::cello::Bow::UP, crate::cello::Hand::OFF);
    let mut pluck = crate::cello::Pluck::NONE;
    let mut brass = Brass::new(r, BrassPatch::HORN, 4);
    let (mut reed, mut jet) = (
        Wind::new(r, WindPatch::OBOE, 5),
        Wind::new(r, WindPatch::FLUTE, 6),
    );
    let mut wobble = Wobble::new(r, WobblePatch::GROWL);
    let mut sum = 0.0;
    // The guard here only counts (the workspace builds it to warn, not to
    // abort), so the count is what is asserted. First that it does count
    // (in this one test, so nothing else moves the count meanwhile).
    let before = assert_no_alloc::violation_count();
    // (Kept from the optimiser, which may else do without a box nobody
    // looks into: then nothing is allocated and nothing counted.)
    let boxed = assert_no_alloc::assert_no_alloc(|| std::hint::black_box(Box::new(1.0f32)));
    assert!(assert_no_alloc::violation_count() > before && *boxed == 1.0);
    let before = assert_no_alloc::violation_count();
    assert_no_alloc::assert_no_alloc(|| {
        adsr.gate(true);
        cassette.set(&[0.7]);
        kick.hit(1.0);
        snare.hit(0.8);
        hat.hit(0.9);
        harpsichord.play(60.0, 0.8, true, None, HarpsichordPluck::PLAIN);
        organ.play(Press::Note, 130.8, 3000);
        clavinet.play(48.0, 0.8, 1, ClavinetBlow::PLAIN);
        wheels.play(48.0, 0.8, 1, false);
        wheels.draw(Drawbars {
            chorus: 1.0,
            spin: 1.0,
            ..Drawbars::JAZZ
        });
        choir.play(Sing::Note, 196.0, 0.7, 3000);
        choir.play(Sing::Legato, 220.0, 0.7, 3000);
        for (k, pluck) in [Pluck::Note, Pluck::Slide, Pluck::Tremolo, Pluck::Muted]
            .into_iter()
            .enumerate()
        {
            oud.play(pluck, 147.0 + 20.0 * k as f32, 0.7, 2000, None);
            kanun.play(pluck, 220.0 + 30.0 * k as f32, 0.7, 2000, None);
        }
        for (k, pluck) in [
            Pluck::Note,
            Pluck::Tasto,
            Pluck::Ponticello,
            Pluck::Rest,
            Pluck::Up,
            Pluck::Rasgueado,
        ]
        .into_iter()
        .enumerate()
        {
            nylon.play(
                pluck,
                82.4 + 40.0 * k as f32,
                0.2 + 0.15 * k as f32,
                4000,
                None,
            );
        }
        nylon.knock(0.8, 1.0);
        for (k, how) in [Stroke::Note, Stroke::Roll, Stroke::Dead, Stroke::Still]
            .into_iter()
            .enumerate()
        {
            vibes.play(how, 220.0 + 60.0 * k as f32, 0.7, 2000, None);
            tam_tam.play(how, 65.0, 0.9, 2000, None);
        }
        pad.note_on(43.0);
        supersaw.note_on(55.0, 0.8);
        string.pick(1.0, 0.2, 0.8);
        modal.strike(1.0);
        for i in 0..6000u32 {
            if i % 1500 == 0 {
                let key = i / 1500;
                // (Each key's notes its own; the last key's let go.)
                let owner = 3 * u64::from(key);
                guitar.release(owner.wrapping_sub(3));
                let picked = 82.4 * (1.0 + key as f32);
                guitar.start(owner, Touch::Picked, (picked, 0.9), 4000, key % 2 == 1, 0);
                for (k, (touch, hz)) in [(Touch::Tremolo, 110.0), (Touch::Up, 146.8)]
                    .into_iter()
                    .enumerate()
                {
                    guitar.start(owner + 1 + k as u64, touch, (hz, 0.9), 9000, false, 0);
                }
                // (More notes than the piano has keys to sound: some
                // are taken.)
                piano.pedal(if key % 2 == 0 { 1.0 } else { 0.0 });
                for (j, touch) in [
                    Keystroke::Note,
                    Keystroke::Pedalled,
                    Keystroke::UnaCorda,
                    Keystroke::Staccato,
                ]
                .into_iter()
                .enumerate()
                {
                    for n in 0..10u32 {
                        let note = 21 + (key * 13 + j as u32 * 23 + n * 7) % 88;
                        let vel = 0.2 + 0.2 * j as f32;
                        let _ =
                            piano.play(touch, hz(note as f32), vel, 3000, Some(u64::from(n + 1)));
                    }
                }
                piano.let_go(3);
                // (A bow on each string in turn, a finger under it, and
                // another string plucked.)
                let on = key as usize % 4;
                bow = crate::cello::Bow {
                    speed: 0.25,
                    force: 1.0,
                    angle: crate::cello::Bow::on(on as f32),
                    ..crate::cello::Bow::UP
                };
                hand.stops[on][0] = crate::cello::Stop {
                    at: cello.stop(on, 330.0),
                    firm: 1.0,
                };
                pluck = crate::cello::Pluck::new(2.0);
                let breath = [Breath::Long, Breath::Slur, Breath::Rip, Breath::Fall];
                brass.play(
                    breath[key as usize % 4],
                    110.0 * (1.0 + key as f32),
                    0.7,
                    2500,
                );
                let blowing = [Blowing::Long, Blowing::Slur, Blowing::Cut, Blowing::Flutter];
                reed.play(
                    blowing[key as usize % 4],
                    262.0 * (1.0 + 0.2 * key as f32),
                    0.7,
                    2500,
                );
                jet.play(
                    blowing[key as usize % 4],
                    440.0 * (1.0 + 0.3 * key as f32),
                    0.7,
                    2500,
                );
                let wobbling = [
                    Wobbling::Wub,
                    Wobbling::Opening,
                    Wobbling::Closing,
                    Wobbling::Open,
                    Wobbling::Swell,
                    Wobbling::SlowToFast,
                ];
                wobble.play(wobbling[key as usize % 6], 41.2, 0.9, 1200);
                let mut knobs = Amp::TABLE.defaults();
                knobs[0] = 0.2 * key as f32;
                amp.set(&knobs);
                cab.set(&[0.2 * key as f32, 1.0, 90.0]);
                master.set(
                    &MasterSettings {
                        shelf_db: key as f32,
                        ..MasterSettings::BAND
                    }
                    .values(),
                );
                reverb.set(&[1.0 + key as f32, 0.3, 0.8, 0.0, 0.5, 200.0, 0.0]);
                string.tune(110.0 + key as f32, 1.0);
                string.damp(0.5);
                modal.bend(1.01);
                modal.damp(1.0);
            }
            let x = osc.next(220.0) * 0.5;
            let (t, dt) = osc.advance(1.0);
            sum += vibrato.ratio(t, dt) + noise.sample() + pink.sample();
            sum += adsr.sample();
            svf.set(&[700.0 + i as f32, 2.0]);
            sum += biquad.run(x) + pole.run(x) + svf.outputs(x).band;
            sum += echo.run([x, -x])[0];
            sum += reverb.run([x, -x])[0];
            sum += cassette.run(x);
            sum += cab.run(amp.run(x)) + guitar.run_takes()[0] + master.run([x, x])[1];
            sum += kick.run() + snare.run() + hat.run();
            let (pl, pr) = pad.run();
            let (sl, sr) = supersaw.run_stereo();
            let [el, er] = ensemble.run([pl + sl, pr + sr]);
            let (wl, wr) = wheels.run();
            sum +=
                harpsichord.run() + organ.run() + choir.run() + el + er + wl + wr + clavinet.run();
            sum += oud.run() + kanun.run() + nylon.run();
            sum += vibes.run() + tam_tam.run();
            let (pl, pr) = piano.run();
            sum += pl + pr;
            sum += string.run(0.0)
                + modal.run(0.0)
                + cello.run(&bow, &hand)[0]
                + brass.run()
                + reed.run()
                + jet.run()
                + wobble.run();
            hand.pulls[3].force = pluck.step(0.5 / r);
            let (left, right) = wobble.run_stereo();
            sum += left - right;
            sum += over.run(x) + smoother.next(x);
        }
    });
    assert_eq!(
        assert_no_alloc::violation_count(),
        before,
        "a block allocated while it processed"
    );
    assert!(sum.is_finite());
}
