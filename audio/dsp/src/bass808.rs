//! The 808 as a bass: the drum machine's bass drum circuit
//! ([`crate::machine`]) tuned to every note, rung for as long as asked,
//! slid from note to note while it rings, and driven until a small speaker
//! plays it. One model; every 808 bass there is, is a [`Tone808`] of it.
//!
//! The way of the sound:
//! - **the circuit**: struck by its pulse, knocked up for a moment
//!   (`punch`), kicked again and sighing onto its note (`sigh`); over that a
//!   fall from above it (`drop`, `drop_time`), as records add;
//! - **the clip**: its ring into a curve ([`AdaaTanh`], [`AdaaSoftClip`]:
//!   neither aliases) by `drive`, round or hard (`knee`), more one way than
//!   the other (`bias`: even harmonics). What fades leaves the curve, so a
//!   note cleans up as it dies; `hold` keeps it in for as long as it rings;
//! - **the octave**: the circuit gives its ring and the same ring a quarter
//!   turn on, and twice their product is exactly the octave above, with no
//!   overtone of its own;
//! - **the top** off (`tone`, 12 dB an octave), weight under 90 Hz added.
//!
//! One note at a time. Struck again it starts afresh, as a sampler does,
//! and what still rang is let down in a millisecond or two; slid, only its
//! pitch moves, in `slide` seconds, and it is neither struck nor louder.

use crate::drum::{LONGEST, sane, within};
use crate::filter::{Biquad, OnePole};
use crate::machine::{Bridged, volts};
use crate::noise::White;
use crate::part::Part as _;
use crate::rest::fallen;
use crate::shape::{AdaaSoftClip, AdaaTanh};
use crate::smooth::{Smoother, coef, lerp};

/// How an 808 bass is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone808 {
    /// Seconds a note rings, to -60 dB; seconds it is stopped in, let go.
    pub ring: f32,
    pub stop: f32,
    /// Seconds a joined note takes to slide there (to a twentieth of the
    /// way).
    pub slide: f32,
    /// Semitones over its note a stroke starts at, and the seconds it falls
    /// from there (to a twentieth).
    pub drop: f32,
    pub drop_time: f32,
    /// How far the attack knocks it up, how far it sighs, and how much of
    /// the pulse is heard: each 1 as the machine's.
    pub punch: f32,
    pub sigh: f32,
    pub click: f32,
    /// The blow heard past the clip, which swallows the pulse: 1 a knock as
    /// loud as the note.
    pub knock: f32,
    /// dB into the clip; 0 a round one, 1 a hard one; how much further it
    /// goes one way (0..1); how long the dirt lasts (0 it dies before the
    /// note, 1 with it).
    pub drive: f32,
    pub knee: f32,
    pub bias: f32,
    pub hold: f32,
    /// The octave above, against the note.
    pub octave: f32,
    /// Hz the top is cut from, and dB added under 90 Hz.
    pub tone: f32,
    pub weight: f32,
    /// Cents one note is off the next, at most.
    pub unsteady: f32,
    /// What makes it as loud as the next one.
    pub level: f32,
}

impl Tone808 {
    /// The one all the others are told from: the machine's own drum, long.
    pub const PLAIN: Tone808 = Tone808 {
        ring: 8.0,
        slide: 0.12,
        drop: 0.0,
        drop_time: 0.03,
        punch: 1.0,
        sigh: 1.0,
        click: 0.3,
        knock: 0.0,
        drive: 8.0,
        knee: 0.0,
        bias: 0.1,
        hold: 0.0,
        octave: 0.0,
        tone: 2_500.0,
        weight: 0.0,
        unsteady: 3.0,
        stop: 0.06,
        level: 1.0,
    };

    /// Every number within what it can be.
    fn held(self) -> Tone808 {
        Tone808 {
            ring: within(self.ring, 0.05, LONGEST),
            stop: within(self.stop, 0.005, 10.0),
            slide: within(self.slide, 0.0, 10.0),
            drop: within(self.drop, 0.0, 48.0),
            drop_time: within(self.drop_time, 0.002, 4.0),
            punch: within(self.punch, 0.0, 1.0),
            sigh: within(self.sigh, 0.0, 2.0),
            click: within(self.click, 0.0, 2.0),
            knock: within(self.knock, 0.0, 1.0),
            drive: within(self.drive, 0.0, 40.0),
            knee: within(self.knee, 0.0, 1.0),
            bias: within(self.bias, 0.0, 1.0),
            hold: within(self.hold, 0.0, 1.0),
            octave: within(self.octave, 0.0, 1.0),
            tone: within(self.tone, 80.0, 16_000.0),
            weight: within(self.weight, -18.0, 18.0),
            unsteady: within(self.unsteady, 0.0, 100.0),
            level: within(self.level, 0.0, 16.0),
        }
    }
}

/// What the ring peaks at (V) goes into the clip at this with no drive: far
/// enough under the bend to be clean.
const INTO: f32 = 0.35;
/// The bias at its most, in the clip's own measure.
const UNEVEN: f32 = 0.6;
/// The quietest the ring is held up from.
const HELD_FROM: f32 = 0.03;
/// Seconds a pitch pushed from outside takes to be there, and an old note's
/// ring to be let down under a new one's attack.
const PUSHED: f32 = 0.000_7;
const LET_DOWN: f32 = 0.001_2;
/// Seconds a note let go and joined at once takes back what it lost.
const REOPENED: f32 = 0.004;
/// Where the knock is cut (Hz), and what makes the pulse, a fifteenth of a
/// millisecond long, as loud under it as the note.
const KNOCK_HZ: f32 = 300.0;
const KNOCK: f32 = 8.7;
/// How far the ring is a sixtieth of a second in, against its peak: where a
/// note come in on late starts from.
const SETTLED: f32 = 0.93;

/// The bass.
#[derive(Clone, Copy, Debug)]
pub struct Bass808 {
    rate: f32,
    tone: Tone808,
    drum: Bridged,
    noise: White,
    /// A stroke asked for: how hard, and how long ago (samples). It is
    /// struck by the next sample, as the knobs stand then.
    asked: Option<(f32, u64)>,
    /// The note it stands on or slides to (MIDI), how far it is from there
    /// still (semitones: the way left, which falls to nothing, where a place
    /// moved a little a sample would stop short), and what is left of that a
    /// sample on.
    to: f32,
    way: f32,
    slide: f32,
    /// What is pushed on it from outside (semitones).
    push: f32,
    pushed: Smoother,
    /// How far it is above its note still, and this note's own mistuning.
    drop: f32,
    drop_by: f32,
    off: f32,
    /// What the circuit's volts are turned by to be the stroke.
    gain: f32,
    amp: f32,
    amp_to: f32,
    /// How hard it was last struck, and a sample's part of the way back up
    /// to that for a note let go and joined at once.
    struck: f32,
    rise: f32,
    stop: f32,
    /// The pitch (MIDI) and the ring the circuit is tuned to now: worked out
    /// again only where one of them has moved.
    tuned: (f32, f32),
    /// The ring as it last was, and one struck over: what is left of it.
    last: [f32; 2],
    left: [f32; 2],
    left_by: f32,
    round: AdaaTanh,
    hard: AdaaSoftClip,
    /// The gain into the clip, its bias, what the bias alone gives, and what
    /// makes a full stroke full again.
    into: f32,
    bias: f32,
    rest: f32,
    out: f32,
    top: [OnePole; 2],
    /// The knock's own low-pass.
    thump: OnePole,
    warm: Biquad,
    floor: Biquad,
}

/// The clip's curve, standing still.
fn curve(x: f32, knee: f32) -> f32 {
    let a = x.abs().min(1.5);
    let hard = if a <= 0.5 {
        a
    } else {
        a - 0.5 * (a - 0.5) * (a - 0.5)
    };
    lerp(x.tanh(), hard.copysign(x), knee)
}

impl Bass808 {
    pub fn new(rate: f32, tone: Tone808, seed: u32) -> Bass808 {
        let rate = sane(rate);
        let mut bass = Bass808 {
            rate,
            tone,
            drum: Bridged::new(rate),
            noise: White::new(seed),
            asked: None,
            to: 33.0,
            way: 0.0,
            slide: 0.0,
            push: 0.0,
            pushed: Smoother::new(rate, PUSHED, 0.0),
            drop: 0.0,
            drop_by: 0.0,
            off: 0.0,
            gain: 0.0,
            amp: 0.0,
            amp_to: 0.0,
            struck: 0.0,
            rise: coef(rate, REOPENED),
            stop: 1.0,
            tuned: (f32::NAN, f32::NAN),
            last: [0.0; 2],
            left: [0.0; 2],
            left_by: (-1.0 / (LET_DOWN * rate)).exp(),
            round: AdaaTanh::default(),
            hard: AdaaSoftClip::default(),
            into: INTO,
            bias: 0.0,
            rest: 0.0,
            out: 1.0,
            top: [OnePole::new(rate, tone.tone); 2],
            thump: OnePole::new(rate, KNOCK_HZ),
            warm: Biquad::lowshelf(rate, 90.0, 0.707, tone.weight),
            floor: Biquad::highpass(rate, 18.0, 0.707),
        };
        bass.set(tone);
        bass
    }

    pub fn tone(&self) -> &Tone808 {
        &self.tone
    }

    /// Its knobs turned, from the next sample: `ring`, `slide`, the clip and
    /// the filters at once, the rest from the next stroke.
    pub fn set(&mut self, tone: Tone808) {
        let t = tone.held();
        self.tone = t;
        self.slide = 1.0 - coef(self.rate, t.slide / 3.0);
        self.stop = coef(self.rate, t.stop / 6.9);
        self.drop_by = (-3.0 / (t.drop_time * self.rate)).exp();
        self.into = INTO * 10f32.powf(t.drive / 20.0);
        self.bias = UNEVEN * t.bias;
        self.rest = curve(self.bias, t.knee);
        let span = |x: f32| curve(x + self.bias, t.knee) - self.rest;
        self.out = 1.0 / (0.5 * (span(self.into) - span(-self.into))).max(0.05);
        for f in &mut self.top {
            f.set(&[t.tone]);
        }
        self.warm.set(&[90.0, 0.707, t.weight]);
    }

    /// Struck at `midi` as hard as `vel` (0..1), `age` samples ago (a note
    /// come in on late rings, its attack long past).
    pub fn note(&mut self, midi: f32, vel: f32, age: u64) {
        if midi.is_finite() {
            (self.to, self.way) = (midi.clamp(0.0, 127.0), 0.0);
            self.asked = Some((crate::unit(vel), age));
        }
    }

    fn strike(&mut self, vel: f32, age: u64) {
        // What rang is let down from where it was, going as it went.
        let [now, before] = self.last;
        let [left, going] = self.left;
        let turn = (2.0 * now - before) / self.left_by - now;
        self.left = [left + now, going + turn];
        self.last = [0.0; 2];
        self.off = self.tone.unsteady * 0.01 * self.noise.sample();
        self.drop = self.tone.drop * (0.5 + 0.5 * vel);
        // (A harder stroke drives the circuit harder: it is that much
        // louder, and brighter.)
        let (height, _) = volts(vel);
        self.gain = 1.0 / (Bridged::RINGS * height);
        (self.amp, self.amp_to, self.struck) = (vel, vel, vel);
        self.drum.still();
        if age == 0 {
            self.tune();
            self.drum.fire(height, self.tone.punch, self.tone.sigh);
        } else {
            let seconds = age as f32 / self.rate;
            self.drop *= (-3.0 * seconds / self.tone.drop_time).exp();
            let rung = (-6.908 * seconds / self.tone.ring).exp();
            self.drum.ringing(SETTLED * rung / self.gain);
        }
    }

    /// Slid to `midi` as it rings, neither struck nor louder. One let go
    /// just now (the last note ended where this begins) rings on; one that
    /// has half died away since is struck, as hard as `vel`.
    pub fn slide(&mut self, midi: f32, vel: f32) {
        if self.asked.is_none() && self.amp_to < self.struck {
            if self.amp < 0.5 * self.struck {
                self.note(midi, vel, 0);
                return;
            }
            self.amp_to = self.struck;
        }
        if midi.is_finite() {
            let to = midi.clamp(0.0, 127.0);
            self.way += self.to - to;
            self.to = to;
        }
    }

    /// Pushed `semitones` from its note, wherever it slides.
    pub fn push(&mut self, semitones: f32) {
        self.push = if semitones.is_finite() {
            semitones.clamp(-48.0, 48.0)
        } else {
            0.0
        };
    }

    /// Let go: stopped, unless it is not struck yet (a note of no length is
    /// heard as one of a sample).
    pub fn release(&mut self) {
        if let Some((vel, age)) = self.asked.take() {
            self.strike(vel, age);
        }
        self.amp_to = 0.0;
    }

    /// Whether a sample of it is silence and changes nothing that is heard.
    pub fn quiet(&self) -> bool {
        self.asked.is_none() && self.amp_to == 0.0 && self.amp < 1e-6
    }

    /// The circuit tuned to where the note is now.
    fn tune(&mut self) {
        let midi = self.to + self.way + self.pushed.value() + self.drop + self.off;
        let to = (midi, self.tone.ring);
        // (Bit for bit: a still note is tuned once, a moving one every sample.)
        if to.0.to_bits() != self.tuned.0.to_bits() || to.1.to_bits() != self.tuned.1.to_bits() {
            self.tuned = to;
            self.drum.tune(crate::hz(midi), to.1);
        }
    }

    pub fn run(&mut self) -> f32 {
        if let Some((vel, age)) = self.asked.take() {
            self.strike(vel, age);
        }
        let t = self.tone;
        self.way = fallen(self.way, self.slide);
        self.pushed.next(self.push);
        self.drop = fallen(self.drop, self.drop_by);
        self.tune();
        if self.amp_to < self.amp {
            self.amp += self.stop * (self.amp_to - self.amp);
        } else {
            self.amp += self.rise * (self.amp_to - self.amp);
        }

        // The ring, and it a quarter turn on; an old one going under it.
        let rung = self.drum.run();
        let level = self.gain * self.amp;
        let x = (rung.out - (1.0 - t.click) * rung.pulse) * level;
        let quarter = rung.quarter * level;
        let [left, going] = self.left;
        self.left = [
            fallen(left + going, self.left_by),
            fallen(going, self.left_by),
        ];
        self.last = [x, self.last[0]];
        let x = x + self.left[0];

        // The clip.
        let high = if t.hold > 0.0 || t.octave > 0.0 {
            x.hypot(quarter)
        } else {
            0.0
        };
        let up = if t.hold > 0.0 {
            high.max(HELD_FROM).powf(-t.hold)
        } else {
            1.0
        };
        let into = x * up * self.into + self.bias;
        let clipped = lerp(self.round.run(into), self.hard.run(into), t.knee);
        let mut y = (clipped - self.rest) * self.out / up;

        // The octave: sin a cos a is half the sine of twice a.
        if t.octave > 0.0 {
            y += t.octave * 2.0 * x * quarter / high.max(1e-6);
        }
        // (Run at none too, so that turning it up does not click.)
        y += KNOCK * t.knock * self.thump.run(rung.pulse * level);
        for f in &mut self.top {
            y = f.run(y);
        }
        self.floor.run(self.warm.run(y)) * t.level
    }
}
crate::restore_copy!(Bass808);

#[cfg(test)]
mod still_tests {
    use super::*;

    /// Tuned only where its pitch moves, it is the same to the last bit as one
    /// tuned anew every sample: held, slid, bent, struck over and let go.
    #[test]
    fn tuning_only_what_moves_changes_no_sample() {
        for (ring, drop, hold) in [(8.0, 0.0, 0.0), (22.0, 9.0, 0.35), (2.0, 12.0, 1.0)] {
            let tone = Tone808 {
                ring,
                drop,
                hold,
                drive: 20.0,
                ..Tone808::PLAIN
            };
            let mut a = Bass808::new(48_000.0, tone, 3);
            let mut b = a;
            let mut spared = 0;
            for k in 0..240_000u32 {
                for bass in [&mut a, &mut b] {
                    match k {
                        0 | 150_000 => bass.note(31.0, 0.9, 0),
                        96_000 => bass.slide(43.0, 0.9),
                        170_000..=175_000 => bass.push((k - 170_000) as f32 * -0.001),
                        180_000 => bass.set(Tone808 { ring: 5.0, ..tone }),
                        220_000 => bass.release(),
                        _ => {}
                    }
                }
                b.tuned = (f32::NAN, f32::NAN);
                let was = a.tuned;
                let (x, y) = (a.run(), b.run());
                assert_eq!(x.to_bits(), y.to_bits(), "sample {k}: {x} for {y}");
                spared += u32::from(was == a.tuned);
            }
            assert!(spared > 100_000, "tuned anew but for {spared} samples");
        }
    }
}
