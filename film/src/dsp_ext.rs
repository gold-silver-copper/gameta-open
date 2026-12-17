//! Extra DSP building blocks used by film's procedural scores and voices
//! (brown noise, FM operator pair, formant filter, bitcrusher, rotary speaker,
//! snare synthesizer, and Dattorro plate reverb), built on gameta's `dsp`.

use dsp::osc::sin_turns;
use dsp::{Biquad, OnePole, Part, Svf, White, lerp, soft};
use std::f32::consts::TAU;

/// Convenience methods for `dsp::Svf` matching film's per-sample filter style.
pub trait SvfExt {
    fn tick(&mut self, rate: f32, freq: f32, q: f32, x: f32) -> dsp::SvfOut;
    fn tune_fq(&mut self, freq: f32, q: f32);
}

impl SvfExt for Svf {
    fn tick(&mut self, _rate: f32, freq: f32, q: f32, x: f32) -> dsp::SvfOut {
        self.set(&[freq, q]);
        self.outputs(x)
    }

    fn tune_fq(&mut self, freq: f32, q: f32) {
        self.set(&[freq, q]);
    }
}

/// Convenience helpers for `dsp::Reverb` (mono-in stereo-out send).
pub trait ReverbExt {
    fn with_room(rate: f32, decay: f32, size: f32) -> dsp::Reverb;
    fn run_mono(&mut self, x: f32) -> (f32, f32);
}

impl ReverbExt for dsp::Reverb {
    fn with_room(rate: f32, decay: f32, size: f32) -> dsp::Reverb {
        let mut r = dsp::Reverb::new(rate);
        r.set(&[decay, 0.3, 0.8, 0.0, 0.5, 200.0, 0.0, size]);
        r
    }

    fn run_mono(&mut self, x: f32) -> (f32, f32) {
        let [l, r] = Part::run(self, [x, x]);
        (l, r)
    }
}

fn fall(rate: f32, seconds: f32) -> f32 {
    (-1.0 / (seconds.max(1e-4) * rate)).exp()
}

/// A circular delay line read at fractional delays.
#[derive(Clone, Debug)]
struct Line {
    buf: Vec<f32>,
    at: usize,
}

impl Line {
    fn new(len: usize) -> Line {
        Line {
            buf: vec![0.0; len.max(6)],
            at: 0,
        }
    }

    fn push(&mut self, x: f32) {
        if let Some(slot) = self.buf.get_mut(self.at) {
            *slot = x;
        }
        self.at = (self.at + 1) % self.buf.len();
    }

    fn back(&self, ago: usize) -> f32 {
        let n = self.buf.len();
        self.buf
            .get((self.at + n - ago % n) % n)
            .copied()
            .unwrap_or(0.0)
    }

    fn tap(&self, ago: f32) -> f32 {
        let ago = if ago.is_nan() { 1.0 } else { ago };
        let ago = ago.clamp(1.0, (self.buf.len() - 2) as f32);
        let whole = ago as usize;
        let frac = ago - whole as f32;
        let (a, b) = (self.back(whole), self.back(whole + 1));
        a + (b - a) * frac
    }

    fn tap_cubic(&self, ago: f32) -> f32 {
        let ago = if ago.is_nan() { 2.0 } else { ago };
        let ago = ago.clamp(2.0, (self.buf.len() - 3) as f32);
        let whole = ago as usize;
        let t = ago - whole as f32;
        let (y0, y1, y2, y3) = (
            self.back(whole - 1),
            self.back(whole),
            self.back(whole + 1),
            self.back(whole + 2),
        );
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * t + c2) * t + c1) * t + y1
    }
}

/// A Schroeder allpass filter for reverberation tanks.
#[derive(Clone, Debug)]
struct Allpass {
    line: Line,
    delay: f32,
    gain: f32,
}

impl Allpass {
    fn new(max: usize, delay: f32, gain: f32) -> Allpass {
        Allpass {
            line: Line::new(max + 4),
            delay,
            gain,
        }
    }

    fn tap(&self, ago: f32) -> f32 {
        self.line.tap(ago)
    }

    fn run(&mut self, x: f32) -> f32 {
        let held = self.line.tap(self.delay);
        let w = x + self.gain * held;
        self.line.push(w);
        held - self.gain * w
    }
}

/// Brown (red) noise: white noise through a 10 Hz leaky integrator.
#[derive(Clone, Copy, Debug)]
pub struct Brown {
    white: White,
    leak: f32,
    gain: f32,
    y: f32,
}

impl Brown {
    pub fn new(rate: f32, seed: u32) -> Brown {
        let leak = (-TAU * 10.0 / rate).exp();
        Brown {
            white: White::new(seed),
            leak,
            gain: (1.0 - leak * leak).sqrt(),
            y: 0.0,
        }
    }

    pub fn sample(&mut self) -> f32 {
        self.y = self.leak * self.y + self.gain * self.white.sample();
        self.y
    }
}

/// Two-operator FM synthesis: a modulator at `ratio` times the carrier's
/// frequency bends the carrier's phase by `index` (turns).
#[derive(Clone, Copy, Debug)]
pub struct FmPair {
    rate: f32,
    carrier: f32,
    modulator: f32,
    last: f32,
    pub ratio: f32,
    pub feedback: f32,
}

impl FmPair {
    pub fn new(rate: f32, ratio: f32) -> FmPair {
        FmPair {
            rate,
            carrier: 0.0,
            modulator: 0.0,
            last: 0.0,
            ratio,
            feedback: 0.0,
        }
    }

    pub fn next(&mut self, freq: f32, index: f32) -> f32 {
        let m = sin_turns(self.modulator + self.feedback * self.last);
        self.last = 0.5 * (self.last + m);
        let y = sin_turns(self.carrier + index * m);
        let dt = freq / self.rate;
        let dt = if dt.is_finite() { dt } else { 0.0 };
        let wrap = |p: f32| {
            if p.is_finite() {
                p.rem_euclid(1.0)
            } else {
                0.0
            }
        };
        self.carrier = wrap(self.carrier + dt);
        self.modulator = wrap(self.modulator + dt * self.ratio);
        if !self.last.is_finite() {
            self.last = 0.0;
        }
        y
    }
}

/// A bitcrusher and sample-rate reducer.
#[derive(Clone, Copy, Debug)]
pub struct Crusher {
    rate: f32,
    phase: f32,
    held: f32,
    pub bits: f32,
    pub hold: f32,
}

impl Crusher {
    pub fn new(rate: f32, bits: f32, hold: f32) -> Crusher {
        Crusher {
            rate,
            phase: 1.0,
            held: 0.0,
            bits,
            hold,
        }
    }

    pub fn run(&mut self, x: f32) -> f32 {
        let rate = self.rate.max(1.0);
        self.phase += self.hold.max(1.0).min(rate) / rate;
        if !self.phase.is_finite() {
            self.phase = 1.0;
        }
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
            let steps = 2f32.powf(self.bits.clamp(1.0, 24.0) - 1.0);
            self.held = (x * steps).round() / steps;
        }
        self.held
    }
}

const VOWELS: [[(f32, f32, f32); 3]; 5] = [
    [
        (730.0, 90.0, 1.0),
        (1090.0, 110.0, 0.5),
        (2440.0, 160.0, 0.25),
    ],
    [
        (530.0, 60.0, 1.0),
        (1840.0, 100.0, 0.5),
        (2480.0, 120.0, 0.35),
    ],
    [
        (270.0, 60.0, 1.0),
        (2290.0, 100.0, 0.3),
        (3010.0, 120.0, 0.3),
    ],
    [(570.0, 70.0, 1.0), (840.0, 80.0, 0.6), (2410.0, 150.0, 0.2)],
    [
        (300.0, 50.0, 1.0),
        (870.0, 80.0, 0.4),
        (2240.0, 150.0, 0.15),
    ],
];

/// Three parallel band-pass resonances morphed across a, e, i, o, u (0..4).
#[derive(Clone, Copy, Debug)]
pub struct Formant {
    bands: [Svf; 3],
    gains: [f32; 3],
    ks: [f32; 3],
}

impl Formant {
    pub fn new(rate: f32, vowel: f32) -> Formant {
        let mut f = Formant {
            bands: [Svf::new(rate, 1000.0, 1.0); 3],
            gains: [0.0; 3],
            ks: [1.0; 3],
        };
        f.set(vowel, 1.0);
        f
    }

    pub fn set(&mut self, vowel: f32, shift: f32) {
        let v = vowel.clamp(0.0, 4.0);
        let i = (v as usize).min(3);
        let t = v - i as f32;
        let (Some(a), Some(b)) = (VOWELS.get(i), VOWELS.get(i + 1)) else {
            return;
        };
        for (k, ((fa, fb), band)) in a.iter().zip(b).zip(&mut self.bands).enumerate() {
            let freq = lerp(fa.0, fb.0, t) * shift;
            let q = freq / lerp(fa.1, fb.1, t).max(1.0);
            band.set(&[freq, q]);
            if let (Some(g), Some(kk)) = (self.gains.get_mut(k), self.ks.get_mut(k)) {
                *g = lerp(fa.2, fb.2, t);
                *kk = 1.0 / q.max(0.05);
            }
        }
    }

    pub fn run(&mut self, x: f32) -> f32 {
        let mut out = 0.0;
        for ((band, g), k) in self.bands.iter_mut().zip(self.gains).zip(self.ks) {
            out += band.outputs(x).band * k * g;
        }
        out
    }
}

/// Snare drum synthesizer: pitched dual-mode head, wire noise, and stick crack.
#[derive(Clone)]
pub struct Snare {
    rate: f32,
    phases: [f32; 2],
    head: f32,
    head_fall: f32,
    wires: f32,
    wires_fall: f32,
    crack: f32,
    crack_fall: f32,
    bend: f32,
    bend_fall: f32,
    wire_tone: [Biquad; 2],
    crack_tone: Biquad,
    noise: White,
    vel: f32,
    pub tune: f32,
    pub snap: f32,
    pub decay: f32,
}

impl Snare {
    pub fn new(rate: f32, seed: u32) -> Snare {
        Snare {
            rate,
            phases: [0.0; 2],
            head: 0.0,
            head_fall: fall(rate, 0.06),
            wires: 0.0,
            wires_fall: 1.0,
            crack: 0.0,
            crack_fall: fall(rate, 0.004),
            bend: 0.0,
            bend_fall: fall(rate, 0.02),
            wire_tone: [
                Biquad::highpass(rate, 1800.0, 0.7),
                Biquad::peak(rate, 5500.0, 1.0, 5.0),
            ],
            crack_tone: Biquad::bandpass(rate, 2200.0, 1.2),
            noise: White::new(seed),
            vel: 0.0,
            tune: 190.0,
            snap: 0.6,
            decay: 0.18,
        }
    }

    pub fn hit(&mut self, vel: f32) {
        self.vel = vel.clamp(0.0, 1.0);
        self.phases = [0.0, 0.25];
        self.head = 1.0;
        self.bend = 1.0;
        self.wires = 1.0;
        self.wires_fall = fall(self.rate, self.decay * (0.5 + 0.5 * self.vel) / 6.9);
        self.crack = 0.5 + 0.5 * self.vel;
    }

    pub fn done(&self) -> bool {
        self.head < 1e-4 && self.wires < 1e-4 && self.crack < 1e-4
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let f = self.tune * (1.0 + 0.25 * self.bend);
        let [p0, p1] = &mut self.phases;
        let head = (sin_turns(*p0) + 0.6 * sin_turns(*p1)) * self.head;
        *p0 = (*p0 + f / self.rate).fract();
        *p1 = (*p1 + f * 1.71 / self.rate).fract();
        let white = self.noise.sample();
        let mut wires = white;
        for t in &mut self.wire_tone {
            wires = t.run(wires);
        }
        let crack = self.crack_tone.run(white) * self.crack;
        let snap = self.snap.clamp(0.0, 1.0);
        let out = head * (1.0 - 0.6 * snap) + wires * self.wires * (0.3 + snap) + crack * 1.5;
        self.head *= self.head_fall;
        self.bend *= self.bend_fall;
        self.wires *= self.wires_fall;
        self.crack *= self.crack_fall;
        soft(out * 1.2) * self.vel
    }
}

/// Rotary speaker (Leslie): split horn and drum spinning past stereo mics.
#[derive(Clone)]
pub struct Rotary {
    rate: f32,
    split: OnePole,
    horn: Line,
    drum: Line,
    angles: [f32; 2],
    speeds: [f32; 2],
    pub fast: bool,
}

impl Rotary {
    pub fn new(rate: f32) -> Rotary {
        Rotary {
            rate,
            split: OnePole::new(rate, 800.0),
            horn: Line::new((rate * 0.004) as usize),
            drum: Line::new((rate * 0.006) as usize),
            angles: [0.0, 0.3],
            speeds: [0.8, 0.7],
            fast: false,
        }
    }

    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let low = self.split.run(x);
        let high = x - low;
        self.horn.push(high);
        self.drum.push(low);
        let targets = if self.fast { [6.8, 5.9] } else { [0.8, 0.7] };
        let glide = [1.0 / self.rate, 0.25 / self.rate];
        let (mut l, mut r) = (0.0, 0.0);
        for k in 0..2 {
            let (Some(a), Some(s), Some(t), Some(g)) = (
                self.angles.get_mut(k),
                self.speeds.get_mut(k),
                targets.get(k),
                glide.get(k),
            ) else {
                continue;
            };
            *s += (t - *s) * g * 3.0;
            *a = (*a + *s / self.rate).fract();
            let (line, depth, swing) = if k == 0 {
                (&self.horn, self.rate * 0.0012, 0.4)
            } else {
                (&self.drum, self.rate * 0.0018, 0.2)
            };
            for (side, offset) in [(0, 0.0f32), (1, 0.25)] {
                let turn = sin_turns(*a + offset);
                let y = line.tap_cubic(depth * (1.2 + turn)) * (1.0 - swing * 0.5 * (1.0 + turn));
                if side == 0 {
                    l += y;
                } else {
                    r += y;
                }
            }
        }
        (l, r)
    }
}

const DATTORRO: f32 = 29_761.0;

/// Dattorro figure-of-eight plate reverb tank.
#[derive(Clone)]
pub struct Plate {
    scale: f32,
    pre: Line,
    band: f32,
    diffusers: [Allpass; 4],
    ap1: [Allpass; 2],
    d1: [Line; 2],
    lp: [f32; 2],
    ap2: [Allpass; 2],
    d2: [Line; 2],
    lfo: f32,
    lfo_step: f32,
    pub decay: f32,
    pub damp: f32,
    pub predelay: f32,
}

impl Plate {
    pub fn new(rate: f32) -> Plate {
        let k = rate / DATTORRO;
        let ap = |len: f32, g: f32| {
            Allpass::new((len * k) as usize + (16.0 * k) as usize + 8, len * k, g)
        };
        let line = |len: f32| Line::new((len * k) as usize + 8);
        Plate {
            scale: k,
            pre: Line::new((rate * 0.2) as usize),
            band: 0.0,
            diffusers: [
                ap(142.0, 0.75),
                ap(107.0, 0.75),
                ap(379.0, 0.625),
                ap(277.0, 0.625),
            ],
            ap1: [ap(672.0, -0.7), ap(908.0, -0.7)],
            d1: [line(4453.0), line(4217.0)],
            lp: [0.0; 2],
            ap2: [ap(1800.0, 0.5), ap(2656.0, 0.5)],
            d2: [line(3720.0), line(3163.0)],
            lfo: 0.0,
            lfo_step: 1.0 / rate,
            decay: 0.7,
            damp: 0.3,
            predelay: 0.0,
        }
    }

    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let k = self.scale;
        self.pre.push(x);
        let x = self.pre.tap(1.0 + self.predelay.max(0.0));
        self.band += 0.9995 * (x - self.band);
        let mut d = self.band * 0.5;
        for ap in &mut self.diffusers {
            d = ap.run(d);
        }
        let decay = self.decay.clamp(0.0, 0.99);
        let damp = self.damp.clamp(0.0, 0.99);
        let [d2l, d2r] = &self.d2;
        let fed = [d + decay * d2r.tap(3163.0 * k), d + decay * d2l.tap(3720.0 * k)];
        self.lfo = (self.lfo + self.lfo_step).fract();
        let wobble = [sin_turns(self.lfo), sin_turns(self.lfo + 0.25)];
        let base = [672.0 * k, 908.0 * k];
        for side in 0..2 {
            let (Some(ap1), Some(d1), Some(lp), Some(ap2), Some(d2)) = (
                self.ap1.get_mut(side),
                self.d1.get_mut(side),
                self.lp.get_mut(side),
                self.ap2.get_mut(side),
                self.d2.get_mut(side),
            ) else {
                continue;
            };
            ap1.delay = base.get(side).copied().unwrap_or(672.0)
                + 16.0 * k * wobble.get(side).copied().unwrap_or(0.0);
            d1.push(ap1.run(fed.get(side).copied().unwrap_or(0.0)));
            let len = if side == 0 { 4453.0 } else { 4217.0 };
            let held = d1.tap(len * k);
            *lp = held + (*lp - held) * damp;
            d2.push(ap2.run(*lp * decay));
        }
        let [d1l, d1r] = &self.d1;
        let [ap2l, ap2r] = &self.ap2;
        let [d2l, d2r] = &self.d2;
        let t = |line: &Line, n: f32| line.tap(n * k);
        let a = |ap: &Allpass, n: f32| ap.tap(n * k);
        let l = t(d1r, 266.0) + t(d1r, 2974.0) - a(ap2r, 1913.0) + t(d2r, 1996.0)
            - t(d1l, 1990.0)
            - a(ap2l, 187.0)
            - t(d2l, 1066.0);
        let r = t(d1l, 353.0) + t(d1l, 3627.0) - a(ap2l, 1228.0) + t(d2l, 2673.0)
            - t(d1r, 2111.0)
            - a(ap2r, 335.0)
            - t(d2r, 121.0);
        (0.6 * l, 0.6 * r)
    }
}
