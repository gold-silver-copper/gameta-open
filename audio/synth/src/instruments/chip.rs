//! 8-bit console voices built from `audio/dsp`: a pulse channel with
//! selectable duty (25%, 50%, 12.5%), console decay envelope, audible
//! delayed vibrato, held-note duty step, and built-in 60 Hz chord
//! arpeggio strokes; a 4-bit stepped triangle bass, its steps
//! band-limited, with an authentic triangle kick-drop stroke; and a
//! single-voice drum channel clocking the console's 15-bit shift
//! register (its long white sequence and its short metallic one), where
//! every hit chokes the previous. Zero allocation after construction.
//!
//! The stepped triangle (`StepTriangle`) follows the design of
//! `NESTriangleOscillator` in Mutable Instruments' Plaits
//! (`plaits/dsp/oscillator/nes_triangle_oscillator.h`) and the polynomial
//! step corrections of its `stmlib/dsp/polyblep.h`, written anew here in
//! Rust. Both are under the MIT licence:
//!
//! Copyright 2016 Emilie Gillet.
//!
//! Permission is hereby granted, free of charge, to any person obtaining a
//! copy of this software and associated documentation files (the
//! "Software"), to deal in the Software without restriction, including
//! without limitation the rights to use, copy, modify, merge, publish,
//! distribute, sublicense, and/or sell copies of the Software, and to
//! permit persons to whom the Software is furnished to do so, subject to
//! the following conditions:
//!
//! The above copyright notice and this permission notice shall be included
//! in all copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
//! OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
//! MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
//! IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
//! CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
//! TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
//! SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

use crate::instruments::storm::Hit;
use dsp::{Phase, SR, Svf, Tag, equal_power, hz, soft};
use std::f32::consts::TAU;

/// The pulse channel's selectable strokes: three plain duties (25%
/// default, 50% square, 12.5% thin) plus three built-in 60 Hz console
/// chord arpeggio strokes (major, minor, fifth/octave) that cycle a
/// chord's pitches on one voice independent of tempo.
pub const PULSE_STROKES: [&str; 6] = [
    "pulse 25", "pulse 50", "pulse 12", "arp maj", "arp min", "arp 5th",
];

/// The triangle bass channel's selectable strokes: plain 4-bit stepped
/// triangle (`0`) and kick-drop (`1`, which executes the classic console
/// rapid pitch drop on the triangle oscillator before holding the bass
/// note).
pub const BASS_STROKES: [&str; 2] = ["triangle", "kick drop"];

/// Console frame-rate arpeggio step length: 60 Hz (~16.67 ms per note,
/// 735 samples at 44.1 kHz), independent of song tempo.
const ARP_STEP: f32 = 1.0 / 60.0;

/// Built-in 60 Hz chord arpeggio intervals (semitones over the written
/// root) for strokes 3, 4 and 5.
const ARP_CHORDS: [[f32; 3]; 3] = [
    [0.0, 4.0, 7.0],  // stroke 3: major triad
    [0.0, 3.0, 7.0],  // stroke 4: minor triad
    [0.0, 7.0, 12.0], // stroke 5: fifth + octave
];

fn duty_for(stroke: u8) -> f32 {
    match stroke {
        1 => 0.50,
        2 => 0.125,
        _ => 0.25,
    }
}

/// Secondary duty stepped into on held plain pulse notes (> 260 ms),
/// giving classic NES/C64 timbre movement without changing loudness.
fn held_duty_for(duty: f32) -> f32 {
    if (duty - 0.50).abs() < 0.05 || duty < 0.20 {
        0.25
    } else {
        0.50
    }
}

/// RMS normalisation for a DC-centred pulse of `duty` so switching
/// duties between sections or within a held note holds steady loudness.
fn duty_gain(duty: f32) -> f32 {
    let rms = 2.0 * (duty * (1.0 - duty)).max(1e-4).sqrt();
    1.0 / rms
}

/// Exponential decay `exp(-t * rate)`.
fn fall(t: f32, rate: f32) -> f32 {
    (-t * rate).exp()
}

/// One-pole coefficient for time constant `tau` seconds at `SR`.
fn coeff(rate: f32, tau: f32) -> f32 {
    1.0 - (-1.0 / (tau.max(1e-5) * rate)).exp()
}

/// What a step up of 1 that fell `t` of a sample ago (0..1) adds to this
/// sample and to the next, over the step as it would be sampled raw: the
/// two halves of a step with nothing in it above half the rate (a
/// polynomial band-limited step, after stmlib's `polyblep.h`, MIT).
fn step_now(t: f32) -> f32 {
    0.5 * t * t
}

fn step_next(t: f32) -> f32 {
    let t = 1.0 - t;
    -0.5 * t * t
}

/// The same for a corner (a slope that turns by 1 a sample), which is a
/// step's integral.
fn corner_next(t: f32) -> f32 {
    let half = 0.5 * t;
    let (t2, t4) = (half * half, half * half * half * half);
    0.1875 - half + 1.5 * t2 - t4
}

fn corner_now(t: f32) -> f32 {
    corner_next(1.0 - t)
}

/// The steps in a turn of the console's triangle (it counts 0 to 15 and
/// back: sixteen levels, a 4-bit converter), and the highest it counts.
const STEPS: i32 = 32;
const TOP: i32 = STEPS - 1;

/// The console's triangle: sixteen levels up and sixteen down, each step
/// band-limited where it falls between two samples, so that the buzz of
/// its staircase (harmonics 31, 33, 63, 65 ... of the note) is there and
/// what would fold back from over half the rate is not. A note so high
/// that its steps come faster than every other sample fades to a plain
/// band-limited triangle (a console's own output could not hold the
/// steps apart there either). After Plaits' `NESTriangleOscillator`
/// (MIT; see the top of this file).
#[derive(Clone, Copy, Debug)]
struct StepTriangle {
    phase: f32,
    /// What the steps of the sample before left for this one.
    next: f32,
    step: i32,
    rising: bool,
    rate: f32,
}

impl StepTriangle {
    fn new(rate: f32) -> StepTriangle {
        StepTriangle {
            rate,
            phase: 0.0,
            next: 0.0,
            step: 0,
            rising: true,
        }
    }

    /// The next sample at `freq` Hz, -1..1.
    fn run(&mut self, freq: f32) -> f32 {
        let steps = STEPS as f32;
        let scale = 4.0 / (TOP - 1) as f32;
        let f = if freq.is_finite() {
            (freq / self.rate).clamp(1e-6, 0.25)
        } else {
            1e-6
        };
        self.phase += f;
        // From steps half a sample long to steps a sample long, the
        // staircase gives way to the plain triangle.
        let plain = ((f - 0.5 / steps) * 2.0 * steps).clamp(0.0, 1.0);
        let stepped = 1.0 - plain;
        let plain = plain * 2.0 / scale;
        let ago = |t: f32| t.clamp(0.0, 1.0);
        let mut this = self.next;
        let mut next = 0.0;
        // The plain triangle's corner at its top.
        if self.rising && self.phase >= 0.5 {
            let turn = 4.0 * f * plain;
            let t = ago((self.phase - 0.5) / f);
            this -= corner_now(t) * turn;
            next -= corner_next(t) * turn;
            self.rising = false;
        }
        let mut step = (self.phase * steps) as i32;
        if step != self.step {
            let wrap = step >= STEPS;
            if wrap {
                self.phase -= 1.0;
                step -= STEPS;
            }
            // (The count holds for two steps at its bottom and its top.)
            let jump = if step == 0 || step == STEPS / 2 {
                0.0
            } else if step < STEPS / 2 {
                stepped
            } else {
                -stepped
            };
            let t = ago((self.phase * steps - step as f32) / (f * steps));
            this += step_now(t) * jump;
            next += step_next(t) * jump;
            // The plain triangle's corner at its bottom.
            if wrap {
                let turn = 4.0 * f * plain;
                let t = ago(self.phase / f);
                this += corner_now(t) * turn;
                next += corner_next(t) * turn;
                self.rising = true;
            }
        }
        self.step = step;
        let count = if step < STEPS / 2 { step } else { TOP - step };
        next += stepped * count as f32;
        next += plain
            * if self.phase < 0.5 {
                2.0 * self.phase
            } else {
                2.0 - 2.0 * self.phase
            };
        self.next = next;
        this * scale - 1.0
    }
}

/// How far the register's one bit swings: as loud as noise spread evenly
/// over -1..1.
const BIT: f32 = 0.58;

/// The console's noise: a 15-bit shift register, its lowest bit the
/// sound. Each clock the register moves down one and its top bit is
/// filled with the lowest bit XOR bit 1 (the long sequence: 32,767 steps
/// before it repeats, white to the ear) or XOR bit 6 (the short one: 93
/// steps, so a clock of some kHz repeats it tens to hundreds of times a
/// second and it buzzes at a pitch, metallic).
#[derive(Clone, Copy, Debug)]
struct Lfsr {
    bits: u16,
}

impl Lfsr {
    /// A register started on `seed` (never on all zeros, where it stays).
    fn new(seed: u32) -> Lfsr {
        let bits = (seed ^ (seed >> 15) ^ (seed >> 30)) as u16 & 0x7fff;
        Lfsr { bits: bits.max(1) }
    }

    /// Clocks it once: the new output, [`BIT`] or under zero by as much.
    fn step(&mut self, short: bool) -> f32 {
        let tap = if short { 6 } else { 1 };
        let feedback = (self.bits ^ (self.bits >> tap)) & 1;
        self.bits = (self.bits >> 1) | (feedback << 14);
        if self.bits & 1 == 0 { BIT } else { -BIT }
    }
}

// ---------------------------------------------------------------- pulse

/// The one note a pulse or a triangle channel sounds: gated for its
/// length, its level ramped so it does not click, its pitch bent by
/// the note's tag.
#[derive(Debug)]
struct Gate {
    note: f32,
    base: f32,
    bend_to: f32,
    bend_step: f32,
    bend_left: u32,
    amp: f32,
    target: f32,
    left: u64,
    tag: Option<Tag>,
    rate: f32,
}

impl Gate {
    /// Shut, at `note`.
    fn at(rate: f32, note: f32) -> Gate {
        Gate {
            rate,
            note,
            base: note,
            bend_to: note,
            bend_step: 0.0,
            bend_left: 0,
            amp: 0.0,
            target: 0.0,
            left: 0,
            tag: None,
        }
    }

    /// Opens on `midi` to the level `target` for `frames` (from the
    /// level it is at: no click).
    fn strike(&mut self, midi: f32, target: f32, frames: u64, tag: Option<Tag>) {
        *self = Gate {
            amp: self.amp,
            target,
            left: frames.max(1),
            tag,
            ..Gate::at(self.rate, midi.clamp(0.0, 127.0))
        };
    }

    fn bend(&mut self, tag: Tag, to: f32, frames: u64) {
        if self.tag != Some(tag) || self.left == 0 || !to.is_finite() {
            return;
        }
        let target = (self.base + to.clamp(-24.0, 24.0)).clamp(0.0, 127.0);
        let over = u32::try_from(frames).unwrap_or(u32::MAX).max(1);
        self.bend_to = target;
        self.bend_step = (target - self.note) / over as f32;
        self.bend_left = over;
        self.left = self.left.max(frames.saturating_add(1));
    }

    /// The note let go: from the next sample it falls away.
    fn let_go(&mut self) {
        self.left = self.left.min(1);
    }

    /// Whether it has fallen to exact silence and stays there.
    fn quiet(&self) -> bool {
        self.target == 0.0 && self.amp == 0.0
    }

    fn hush(&mut self) {
        self.target = 0.0;
        self.left = 0;
        self.bend_left = 0;
        self.tag = None;
    }

    /// One sample on: the note (bent) and its level, the gate opening
    /// in `attack` seconds and shutting in 4 ms (under 1e-5 within 50
    /// ms, with no click); none once it is shut and silent.
    fn run(&mut self, attack: f32) -> Option<(f32, f32)> {
        if self.left > 0 {
            self.left -= 1;
            if self.left == 0 {
                self.target = 0.0;
                self.bend_left = 0;
            }
        }
        let c = coeff(self.rate, if self.target > 0.0 { attack } else { 0.004 });
        self.amp += (self.target - self.amp) * c;
        if self.target == 0.0 && self.amp < 1e-6 {
            self.amp = 0.0;
            return None;
        }
        if self.bend_left > 0 {
            self.bend_left -= 1;
            if self.bend_left == 0 {
                self.note = self.bend_to;
            } else {
                self.note += self.bend_step;
            }
        }
        Some((self.note, self.amp))
    }
}

/// How hard a note is struck, 0 to 1.2 (not a number: silent).
fn vel(loud: f32) -> f32 {
    if loud.is_finite() {
        loud.clamp(0.0, 1.2)
    } else {
        0.0
    }
}

/// Monophonic 8-bit console pulse oscillator with selectable duty
/// (12.5%, 25%, 50%), console decay envelope to ~60% over ~200 ms,
/// audible delayed vibrato (±32 cents after 180 ms), held-note duty
/// shift, continuous pitch bend, and built-in 60 Hz frame-rate chord
/// arpeggio strokes.
#[derive(Debug)]
pub struct ChipPulse {
    gate: Gate,
    phase: Phase,
    duty: f32,
    base_duty: f32,
    arp: Option<usize>,
    arp_step: usize,
    arp_timer: u32,
    age: u32,
    level: f32,
    rate: f32,
}

impl ChipPulse {
    pub fn new(rate: f32) -> ChipPulse {
        let rate = dsp::rate(rate);
        ChipPulse {
            rate,
            gate: Gate::at(rate, 60.0),
            phase: Phase::default(),
            duty: 0.25,
            base_duty: 0.25,
            arp: None,
            arp_step: 0,
            arp_timer: 0,
            age: 0,
            level: 0.24,
        }
    }

    pub fn strike(&mut self, midi: f32, stroke: u8, loud: f32, frames: u64, tag: Option<Tag>) {
        if !midi.is_finite() {
            return;
        }
        let stroke = stroke % PULSE_STROKES.len() as u8;
        self.arp = match stroke {
            3 => Some(0),
            4 => Some(1),
            5 => Some(2),
            _ => None,
        };
        self.arp_step = 0;
        self.arp_timer = 0;
        self.base_duty = duty_for(stroke);
        self.duty = self.base_duty;
        self.age = 0;
        self.gate.strike(midi, vel(loud), frames, tag);
    }

    pub fn bend(&mut self, tag: Tag, to: f32, frames: u64) {
        self.gate.bend(tag, to, frames);
    }

    /// The note let go: it falls away in a few ms.
    pub fn let_go(&mut self) {
        self.gate.let_go();
    }

    /// Whether it is silent and stays so until struck.
    pub fn quiet(&self) -> bool {
        self.gate.quiet()
    }

    pub fn hush(&mut self) {
        self.gate.hush();
    }

    pub fn run(&mut self) -> f32 {
        // (A crisp 2 ms attack.)
        let Some((note, amp)) = self.gate.run(0.002) else {
            return 0.0;
        };
        let t = self.age as f32 / self.rate;
        self.age = self.age.saturating_add(1);

        // Console volume envelope: fast exponential decay to 60% over
        // ~150-300 ms, then held steady.
        let env = 0.60 + 0.40 * fall(t, 12.0);

        let freq = if let Some(chord_idx) = self.arp {
            // Built-in 60 Hz frame-rate chord arpeggio (16.67 ms/step),
            // tempo-independent and strictly one pulse voice.
            self.arp_timer = self.arp_timer.saturating_add(1);
            if self.arp_timer >= (ARP_STEP * self.rate) as u32 {
                self.arp_timer = 0;
                self.arp_step = (self.arp_step + 1) % 3;
            }
            let semis = ARP_CHORDS
                .get(chord_idx)
                .and_then(|c| c.get(self.arp_step))
                .copied()
                .unwrap_or(0.0);
            hz((note + semis).clamp(0.0, 127.0))
        } else {
            // Delayed vibrato blooms on held lead notes (>180 ms) to ±32 cents
            // while leaving crisp short notes steady.
            let depth = ((t - 0.18) / 0.14).clamp(0.0, 1.0);
            let vib_cents = 32.0 * depth * (t * 5.8 * TAU).sin();
            let vib = 2f32.powf(vib_cents / 1200.0);
            hz(note) * vib
        };

        let prev_turns = self.phase.turns();
        self.phase.advance(self.rate, freq);
        // Classic console held-note duty step (>260 ms), applied on phase
        // wrap to stay click-free while keeping the early spectrum pure.
        if self.arp.is_none() && t >= 0.26 && self.phase.turns() < prev_turns {
            self.duty = held_duty_for(self.base_duty);
        }

        let wave = self.phase.pulse_centred(self.duty) * duty_gain(self.duty);
        wave * env * amp * self.level
    }
}

impl Default for ChipPulse {
    fn default() -> Self {
        Self::new(SR)
    }
}

// ---------------------------------------------------------------- triangle bass

/// Monophonic 8-bit 4-bit stepped triangle bass (`StepTriangle`): soft,
/// weak upper harmonics under the buzz of its sixteen levels,
/// almost flat console on/off gate with anti-click ramps,
/// plus an authentic triangle kick-drop stroke (`1`) that executes a
/// fast pitch drop before settling into the bass note.
#[derive(Debug)]
pub struct ChipBass {
    gate: Gate,
    wave: StepTriangle,
    filter: Svf,
    kick_age: u32,
    kick_len: u32,
    level: f32,
    rate: f32,
}

impl ChipBass {
    pub fn new(rate: f32) -> ChipBass {
        let rate = dsp::rate(rate);
        ChipBass {
            rate,
            gate: Gate::at(rate, 40.0),
            wave: StepTriangle::new(rate),
            filter: Svf::new(rate, 4500.0, 0.707),
            kick_age: 0,
            kick_len: 0,
            level: 0.19,
        }
    }

    pub fn strike(&mut self, midi: f32, stroke: u8, loud: f32, frames: u64, tag: Option<Tag>) {
        if !midi.is_finite() {
            return;
        }
        let vel = vel(loud);
        let stroke = stroke % BASS_STROKES.len() as u8;
        self.kick_age = 0;
        self.kick_len = if stroke == 1 {
            (0.055 * self.rate) as u32
        } else {
            0
        };
        // Hardware triangle channels had no real volume envelope (on/off);
        // keep a narrow dynamic slope so velocity stays almost flat while
        // louder hits remain slightly stronger.
        let target = if vel > 0.0 { 0.72 + 0.28 * vel } else { 0.0 };
        self.gate.strike(midi, target, frames, tag);
    }

    pub fn bend(&mut self, tag: Tag, to: f32, frames: u64) {
        self.gate.bend(tag, to, frames);
    }

    /// The note let go: it falls away in a few ms.
    pub fn let_go(&mut self) {
        self.gate.let_go();
    }

    /// Whether it is silent and stays so until struck.
    pub fn quiet(&self) -> bool {
        self.gate.quiet()
    }

    pub fn hush(&mut self) {
        self.gate.hush();
        self.kick_len = 0;
    }

    pub fn run(&mut self) -> f32 {
        let Some((note, amp)) = self.gate.run(0.0025) else {
            return 0.0;
        };
        let base_hz = hz(note);
        let freq = if self.kick_age < self.kick_len {
            let kt = self.kick_age as f32 / self.rate;
            self.kick_age = self.kick_age.saturating_add(1);
            // Rapid NES-style triangle kick drop (~195 Hz down to bass pitch
            // within ~55 ms) on the same single triangle oscillator.
            let start_hz = base_hz.max(195.0);
            base_hz + (start_hz - base_hz) * fall(kt, 62.0)
        } else {
            base_hz
        };
        let stepped = self.wave.run(freq);
        self.filter.outputs(stepped).low * amp * self.level
    }
}

impl Default for ChipBass {
    fn default() -> Self {
        Self::new(SR)
    }
}

// ---------------------------------------------------------------- noise kit

#[derive(Clone, Copy, Debug)]
enum NoiseShape {
    Band,
    High,
    Low,
}

/// One clocked burst of the console's shift register ([`Lfsr`]; strictly
/// monophonic console noise channel: every new hit immediately replaces
/// and chokes the previous). Each change of the register's output is
/// band-limited where it falls between two samples, so the short
/// sequence's pitch has no false partials folded under it.
#[derive(Debug)]
struct NoiseVoice {
    rate: f32,
    on: bool,
    lfsr: Lfsr,
    /// Whether this burst clocks the short (93-step, metallic) sequence.
    short: bool,
    held: f32,
    /// What the step of the sample before left for this one.
    next: f32,
    clock: f32,
    period: f32,
    filter: Svf,
    shape: NoiseShape,
    age: u32,
    len: u32,
    decay: f32,
    vel: f32,
    pan: f32,
    gain: f32,
    fade: f32,
    fade_step: f32,
}

impl NoiseVoice {
    fn new(rate: f32, seed: u32) -> NoiseVoice {
        let rate = dsp::rate(rate);
        NoiseVoice {
            rate,
            on: false,
            lfsr: Lfsr::new(seed ^ 0x51a7_3301),
            short: false,
            held: 0.0,
            next: 0.0,
            clock: 0.0,
            period: 4.0,
            filter: Svf::new(rate, 2400.0, 0.9),
            shape: NoiseShape::Band,
            age: 0,
            len: 0,
            decay: 40.0,
            vel: 0.0,
            pan: 0.0,
            gain: 1.0,
            fade: 1.0,
            fade_step: 0.0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger(
        &mut self,
        period: f32,
        short: bool,
        cutoff: f32,
        q: f32,
        shape: NoiseShape,
        seconds: f32,
        decay: f32,
        vel: f32,
        pan: f32,
        gain: f32,
    ) {
        self.on = true;
        self.clock = 0.0;
        // (The short sequence from the register's first state is the one
        // of 93 steps: from some others it is one of 31. The long one goes
        // on from wherever the register is.)
        if short {
            self.lfsr = Lfsr { bits: 1 };
        }
        self.short = short;
        self.held = self.lfsr.step(short);
        self.next = self.held;
        self.period = period.clamp(1.0, 64.0);
        self.filter = Svf::new(self.rate, cutoff.clamp(120.0, 14_000.0), q);
        self.shape = shape;
        self.age = 0;
        // Every noise burst stays strictly under 150 ms.
        self.len = (seconds.clamp(0.012, 0.140) * self.rate) as u32;
        self.decay = decay.max(15.0);
        self.vel = vel;
        self.pan = pan;
        self.gain = gain;
        self.fade = 1.0;
        self.fade_step = 0.0;
    }

    fn hush(&mut self) {
        if self.on {
            self.fade_step = self.fade_step.max(1.0 / (0.004 * self.rate));
        }
    }

    fn run(&mut self) -> (f32, f32) {
        if !self.on {
            return (0.0, 0.0);
        }
        let t = self.age as f32 / self.rate;
        self.age = self.age.saturating_add(1);
        if self.age >= self.len {
            self.on = false;
            return (0.0, 0.0);
        }
        let mut this = self.next;
        self.next = 0.0;
        self.clock += 1.0;
        if self.clock >= self.period {
            self.clock -= self.period;
            let to = self.lfsr.step(self.short);
            // (The clock is now how much of a sample ago it ticked.)
            let (t, jump) = (self.clock.clamp(0.0, 1.0), to - self.held);
            this += step_now(t) * jump;
            self.next += step_next(t) * jump;
            self.held = to;
        }
        self.next += self.held;
        let f = self.filter.outputs(this);
        let raw = match self.shape {
            NoiseShape::Band => f.band,
            NoiseShape::High => f.high,
            NoiseShape::Low => f.low,
        };
        let env = fall(t, self.decay);
        let tail = if self.len.saturating_sub(self.age) < 128 {
            self.len.saturating_sub(self.age) as f32 / 128.0
        } else {
            1.0
        };
        let mut y = soft(raw * 1.4) * env * tail * self.vel * self.gain;
        if self.fade_step > 0.0 {
            y *= self.fade;
            self.fade = (self.fade - self.fade_step).max(0.0);
            if self.fade <= 0.0 {
                self.on = false;
            }
        }
        let (gl, gr) = equal_power(self.pan);
        (y * gl, y * gr)
    }
}

/// Strictly single-voice 8-bit console noise percussion channel: short
/// shaped bursts (< 150 ms) of the console's shift register, the long
/// sequence for drums, hats and the crash and the short metallic one for
/// the ride and the china, with no hidden pitched oscillator. Every hit immediately replaces the previous burst.
#[derive(Debug)]
pub struct ChipKit {
    noise: NoiseVoice,
    level: f32,
}

impl ChipKit {
    pub fn new(rate: f32, seed: u32) -> ChipKit {
        ChipKit {
            noise: NoiseVoice::new(rate, seed),
            level: 1.25,
        }
    }

    pub fn hit(&mut self, hit: Hit, vel: f32, pitch: f32) {
        let pitch = if pitch.is_finite() && pitch > 0.0 {
            pitch.clamp(0.25, 4.0)
        } else {
            1.0
        };
        let vel = self::vel(vel);
        match hit {
            Hit::Kick => {
                // Low-clocked console noise kick thump (pairs with the
                // triangle bass's kick-drop stroke without adding a fifth voice).
                self.noise.trigger(
                    22.0 / pitch,
                    false,
                    290.0 * pitch,
                    1.15,
                    NoiseShape::Low,
                    0.095,
                    26.0,
                    vel,
                    0.0,
                    1.75,
                );
            }
            Hit::Snare => {
                // Crisp mid stepped-noise burst.
                self.noise.trigger(
                    5.5 / pitch,
                    false,
                    2050.0 * pitch,
                    0.75,
                    NoiseShape::Band,
                    0.108,
                    28.0,
                    vel,
                    0.0,
                    1.35,
                );
            }
            Hit::Ghost => {
                self.noise.trigger(
                    5.0 / pitch,
                    false,
                    2400.0 * pitch,
                    0.85,
                    NoiseShape::Band,
                    0.055,
                    55.0,
                    vel * 0.62,
                    0.0,
                    1.0,
                );
            }
            Hit::Clap => {
                self.noise.trigger(
                    4.0 / pitch,
                    false,
                    1850.0 * pitch,
                    1.0,
                    NoiseShape::Band,
                    0.110,
                    28.0,
                    vel,
                    0.0,
                    1.20,
                );
            }
            Hit::Hat => {
                // Ultra-short high-rate metallic console noise tick (chokes
                // snare or open hat on the single noise channel).
                self.noise.trigger(
                    1.8 / pitch,
                    false,
                    6500.0 * pitch,
                    0.8,
                    NoiseShape::High,
                    0.036,
                    95.0,
                    vel,
                    0.22,
                    0.85,
                );
            }
            Hit::OpenHat => {
                self.noise.trigger(
                    2.2 / pitch,
                    false,
                    5600.0 * pitch,
                    0.75,
                    NoiseShape::High,
                    0.120,
                    26.0,
                    vel,
                    0.22,
                    0.90,
                );
            }
            Hit::Cowbell | Hit::Agogo => {
                // The short sequence lower: a clank (an agogo's a little
                // higher, ringing a little longer).
                let (hz, decay) = match hit {
                    Hit::Agogo => (2500.0, 0.12),
                    _ => (1700.0, 0.08),
                };
                self.noise.trigger(
                    2.8 / pitch,
                    true,
                    hz * pitch,
                    1.6,
                    NoiseShape::Band,
                    decay,
                    36.0,
                    vel,
                    0.1,
                    0.85,
                );
            }
            Hit::Ride => {
                // The short sequence: a pitched metallic ping (the china's
                // too, under the crash's long wash).
                self.noise.trigger(
                    2.8 / pitch,
                    true,
                    4800.0 * pitch,
                    1.1,
                    NoiseShape::High,
                    0.085,
                    36.0,
                    vel,
                    -0.25,
                    0.80,
                );
            }
            Hit::Crash | Hit::China => {
                self.noise.trigger(
                    3.2 / pitch,
                    matches!(hit, Hit::China),
                    3800.0 * pitch,
                    0.65,
                    NoiseShape::High,
                    0.138,
                    22.0,
                    vel,
                    if matches!(hit, Hit::Crash) {
                        -0.30
                    } else {
                        0.30
                    },
                    1.05,
                );
            }
            Hit::Tom(f) => {
                // Clocked stepped-noise tom burst pitched by clock period
                // and bandpass centre, strictly on the single noise voice.
                let ratio = (f / 120.0).clamp(0.55, 2.2) * pitch;
                let pan = if f > 140.0 {
                    0.30
                } else if f > 100.0 {
                    0.0
                } else {
                    -0.30
                };
                self.noise.trigger(
                    (12.0 / ratio).clamp(3.0, 28.0),
                    false,
                    (950.0 * ratio).clamp(400.0, 3200.0),
                    1.35,
                    NoiseShape::Band,
                    0.095,
                    30.0,
                    vel,
                    pan,
                    1.30,
                );
            }
            Hit::Timpani(f) => {
                let ratio = (f / 90.0).clamp(0.5, 2.0) * pitch;
                self.noise.trigger(
                    (18.0 / ratio).clamp(5.0, 36.0),
                    false,
                    (420.0 * ratio).clamp(220.0, 1200.0),
                    1.2,
                    NoiseShape::Low,
                    0.125,
                    22.0,
                    vel,
                    -0.15,
                    1.40,
                );
            }
        }
    }

    pub fn hush(&mut self) {
        self.noise.hush();
    }

    /// Whether a burst sounds.
    pub fn sounding(&self) -> bool {
        self.noise.on
    }

    pub fn run(&mut self) -> (f32, f32) {
        let (nl, nr) = self.noise.run();
        (nl * self.level, nr * self.level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The power spectrum of the first 4096 samples of `x`.
    fn spectrum(x: &[f32]) -> Vec<f32> {
        let mut bins = Vec::new();
        dsp::measure::spectra(&x[..4096], 4096, 4096, |b| bins = b.to_vec());
        bins
    }

    /// The register is the console's: the long sequence comes round after
    /// 32,767 clocks (every state but all zeros), the short one after 93.
    #[test]
    fn the_shift_register_repeats_after_32767_steps_long_and_93_short() {
        for (short, period) in [(false, 32_767), (true, 93)] {
            let mut register = Lfsr { bits: 1 };
            let mut steps = 0;
            loop {
                register.step(short);
                steps += 1;
                if register.bits == 1 {
                    break;
                }
                assert!(
                    steps <= 40_000 && register.bits != 0,
                    "it never comes round"
                );
            }
            assert_eq!(steps, period);
        }
        // (Whatever it is seeded with, it is never stuck on zero.)
        assert!((0..2000u32).all(|seed| Lfsr::new(seed.wrapping_mul(0x9E37_79B9)).bits != 0));
    }

    /// The short sequence is a pitch and its harmonics (a comb: the clock
    /// over 93 apart), the long one is noise: of the same burst, the short
    /// one's strongest line stands far further over its mean than the
    /// long one's, and lies on a multiple of the clock over 93.
    #[test]
    fn the_short_sequence_is_a_comb_and_the_long_one_noise() {
        let period = 4.0;
        let burst = |short: bool| {
            let mut voice = NoiseVoice::new(SR, 7);
            let shape = NoiseShape::High;
            voice.trigger(period, short, 900.0, 0.7, shape, 0.14, 15.0, 1.0, 0.0, 1.0);
            let heard: Vec<f32> = (0..4096).map(|_| voice.run().0).collect();
            assert!(heard.iter().all(|s| s.is_finite()));
            spectrum(&heard)
        };
        let stands = |bins: &[f32]| {
            let mean = bins.iter().sum::<f32>() / bins.len() as f32;
            let top = bins.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1));
            let (at, most) = top.map_or((0, 0.0), |(k, p)| (k, *p));
            (most / mean.max(1e-30), at as f32 * SR / 4096.0)
        };
        let ((comb, at), (noise, _)) = (stands(&burst(true)), stands(&burst(false)));
        assert!(
            comb > 60.0 && comb > 5.0 * noise,
            "the short sequence's strongest line is {comb} times its mean, the long one's {noise}"
        );
        let apart = SR / period / 93.0;
        let off = (at / apart - (at / apart).round()).abs() * apart;
        assert!(off < 8.0, "a line at {at} Hz, {off} Hz off the comb");
    }

    /// What of a held note of the bass, well into it, is in no harmonic of
    /// it, against its loudest harmonic, in dB: what has folded back from
    /// over half the rate.
    fn folded(heard: &[f32], hz: f32) -> f32 {
        let size = 32_768;
        let mut bins = Vec::new();
        dsp::measure::spectra(&heard[8192..], size, size, |b| bins = b.to_vec());
        let bin = SR / size as f32;
        let (mut on, mut off) = (0.0f32, 0.0f32);
        for (k, p) in bins.iter().enumerate().skip(8) {
            let harmonics = k as f32 * bin / hz;
            if (harmonics - harmonics.round()).abs() * hz < 8.0 * bin {
                on = on.max(*p);
            } else {
                off = off.max(*p);
            }
        }
        10.0 * (off / on.max(1e-30)).max(1e-20).log10()
    }

    /// The triangle's steps fold nothing back: at notes whose steps come
    /// slower than the samples, about as fast, and faster, nothing off
    /// the note's harmonics is within 55 dB of it (the same sixteen
    /// levels read off a plain triangle, as it was, fold back 20 dB and
    /// more over that). The staircase is still there: a low note's 31st
    /// harmonic, 60 dB under the note for a true triangle, is 25 dB and
    /// more over that.
    #[test]
    fn the_stepped_triangle_keeps_its_steps_and_folds_nothing_back() {
        for midi in [71.37, 79.61, 86.23, 97.3] {
            let mut bass = ChipBass::new(SR);
            bass.strike(midi, 0, 1.0, 100_000, Tag::new(1));
            let heard: Vec<f32> = (0..41_000).map(|_| bass.run()).collect();
            assert!(heard.iter().all(|s| s.is_finite()));
            let alias = folded(&heard, hz(midi));
            assert!(alias < -55.0, "note {midi}: {alias:.1} dB folded back");
        }
        let hz_raw = hz(79.61);
        let mut phase = Phase::default();
        let raw: Vec<f32> = (0..41_000)
            .map(|_| {
                phase.advance(SR, hz_raw);
                ((phase.triangle() + 1.0) * 7.5).round() / 7.5 - 1.0
            })
            .collect();
        assert!(folded(&raw, hz_raw) > -35.0, "{}", folded(&raw, hz_raw));
        // A low A: its 31st harmonic against its first.
        let mut bass = ChipBass::new(SR);
        bass.strike(45.0, 0, 1.0, 100_000, Tag::new(1));
        let heard: Vec<f32> = (0..41_000).map(|_| bass.run()).collect();
        let size = 32_768;
        let mut bins = Vec::new();
        dsp::measure::spectra(&heard[8192..], size, size, |b| bins = b.to_vec());
        let near = |harmonic: f32| {
            let at = (harmonic * 110.0 * size as f32 / SR).round() as usize;
            bins[at - 3..at + 4].iter().fold(0.0f32, |a, b| a.max(*b))
        };
        let steps = 10.0 * (near(31.0) / near(1.0)).log10();
        assert!(
            (-40.0..-20.0).contains(&steps),
            "its 31st harmonic: {steps:.1} dB"
        );
    }

    /// The kick-drop stroke still falls to its note: from 195 Hz or so at
    /// the stroke to the note itself 60 ms on.
    #[test]
    fn the_kick_drop_falls_to_its_note() {
        let mut bass = ChipBass::new(SR);
        bass.strike(33.0, 1, 1.0, 100_000, Tag::new(1));
        let heard: Vec<f32> = (0..22_050).map(|_| bass.run()).collect();
        let rises = |x: &[f32]| x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        let (early, late) = (rises(&heard[..882]), rises(&heard[8820..17_640]));
        // (20 ms at 150 Hz and more is 3 periods; 200 ms at 55 Hz is 11.)
        assert!(
            early >= 2 && (10..=12).contains(&late),
            "{early} then {late}"
        );
    }
}
dsp::restore_fields!(ChipPulse {
    gate,
    phase,
    duty,
    base_duty,
    arp,
    arp_step,
    arp_timer,
    age,
    level,
    rate
});
dsp::restore_fields!(ChipBass {
    gate,
    wave,
    filter,
    kick_age,
    kick_len,
    level,
    rate
});
dsp::restore_fields!(Gate {
    note,
    base,
    bend_to,
    bend_step,
    bend_left,
    amp,
    target,
    left,
    tag,
    rate
});
dsp::restore_copy!(StepTriangle);
dsp::restore_fields!(ChipKit { noise, level });
dsp::restore_fields!(NoiseVoice {
    rate,
    on,
    lfsr,
    short,
    held,
    next,
    clock,
    period,
    filter,
    shape,
    age,
    len,
    decay,
    vel,
    pan,
    gain,
    fade,
    fade_step
});
dsp::restore_copy!(Lfsr);
dsp::restore_copy!(NoiseShape);
