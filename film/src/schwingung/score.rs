//! SCHWINGUNG's score: every shot's voices played with their own timbre,
//! a quiet accompaniment (a pad on the scene's chord, a soft pulse in the
//! marching scenes) under them, one room for all, and a cross-fade of a
//! second at every cut.

use super::{BAR, FORK, JUMP_AT, JUMP_TAKES, RYDBERG, VOICES, Voice, atom_jump, chladni, chladni_note, scene_of, voices};
use dsp::osc::{saw, sin_turns};
use crate::dsp_ext::{Brown, ReverbExt, SvfExt};
use dsp::{Biquad, Modal, Part, Reverb, Smoother, Svf, White, equal_power};

const SR: f32 = play::SR;
/// How long a cut's cross-fade takes (s).
const FADE: f64 = 1.0;
/// The whole mix's level into the output curve.
const MASTER: f32 = 0.8;

/// One oscillator's phase in turns, stepped at `freq`.
#[derive(Clone, Copy, Debug, Default)]
struct Osc(f32);

impl Osc {
    fn step(&mut self, freq: f32) -> f32 {
        self.0 = (self.0 + freq / SR).rem_euclid(1.0);
        self.0
    }
    fn sine(&mut self, freq: f32) -> f32 {
        sin_turns(self.step(freq))
    }
    fn saw(&mut self, freq: f32) -> f32 {
        let t = self.step(freq);
        saw(t, (freq / SR).clamp(0.0, 0.5))
    }
}

/// The score the music thread renders.
pub(super) struct Score {
    shots: Vec<Shot>,
    sample: u64,
    room: Reverb,
}

struct Shot {
    start: f64,
    len: f64,
    first: bool,
    synth: Synth,
}

impl Score {
    pub(super) fn new(bpm: f32, shots: &[(u32, String)]) -> Score {
        let bar = 240.0 / f64::from(bpm.max(1.0));
        let mut start = 0.0;
        let mut list = Vec::new();
        for (i, (bars, set)) in shots.iter().enumerate() {
            let len = f64::from(*bars) * bar;
            if let Some(scene) = scene_of(set) {
                list.push(Shot { start, len, first: i == 0, synth: Synth::new(scene, i as u32) });
            }
            start += len;
        }
        let room = Reverb::with_room(SR, 2.6, 1.0);
        Score { shots: list, sample: 0, room }
    }
}

impl play::Render for Score {
    fn render(&mut self, out: &mut [f32]) {
        for frame in out.chunks_exact_mut(2) {
            let t = self.sample as f64 / f64::from(SR);
            self.sample += 1;
            let (mut l, mut r, mut send) = (0.0, 0.0, 0.0);
            for shot in &mut self.shots {
                let local = t - shot.start;
                if local < 0.0 || local >= shot.len + FADE {
                    continue;
                }
                let fade_in = if shot.first { 1.0 } else { (local / FADE).min(1.0) };
                let fade_out = 1.0 - ((local - shot.len) / FADE).clamp(0.0, 1.0);
                // Equal power across the cut.
                let gain = ((fade_in * fade_out) * std::f64::consts::FRAC_PI_2).sin() as f32;
                let (a, b, s) = shot.synth.run(local as f32, shot.len as f32);
                l += a * gain;
                r += b * gain;
                send += s * gain;
            }
            let (wl, wr) = self.room.run_mono(send);
            if let [a, b] = frame {
                *a = play::soft(MASTER * (l + wl));
                *b = play::soft(MASTER * (r + wr));
            }
        }
    }
}

/// The chord under scene `scene` at `t` (Hz, 0 for none) and its level.
fn chord(scene: usize, t: f32) -> ([f32; 4], f32) {
    const AM: [f32; 4] = [110.0, 130.81, 164.81, 220.0];
    const F: [f32; 4] = [87.31, 130.81, 174.61, 220.0];
    const DM: [f32; 4] = [73.42, 146.83, 174.61, 220.0];
    const E: [f32; 4] = [82.41, 123.47, 164.81, 207.65];
    const C: [f32; 4] = [65.41, 130.81, 164.81, 196.0];
    const G: [f32; 4] = [98.0, 123.47, 146.83, 196.0];
    let step = (t / 4.0).max(0.0) as usize;
    let pick = |list: &[[f32; 4]]| list.get(step.min(list.len().saturating_sub(1))).copied().unwrap_or(AM);
    let balmer = |n: u32| (RYDBERG * (0.25 - 1.0 / f64::from(n * n))) as f32;
    match scene {
        0 => ([55.0, 82.41, 0.0, 0.0], 0.8),
        1 => (pick(&[AM, F, DM, E, AM]), 0.8),
        2 => ([55.0, 110.0, 0.0, 0.0], 0.5),
        3 => ([41.2, 82.41, 123.6, 0.0], 0.6),
        4 => ([55.0, 82.41, 0.0, 0.0], 0.6),
        5 => {
            let root = [110.0, 87.31, 130.81, 98.0, 110.0];
            let r = root.get(step.min(4)).copied().unwrap_or(110.0) * 0.5;
            ([r, r * 1.5, r * 2.0, 0.0], 0.6)
        }
        6 => ([55.0, 82.41, 110.0, 0.0], 0.7),
        7 | 8 => (pick(&[AM, F, C, G, AM]), 0.6),
        9 => ([55.0, 82.41, 110.0, 0.0], 0.6),
        10 if t >= 8.0 * BAR as f32 => ([balmer(3), balmer(4), balmer(5), balmer(6)], 0.9),
        10 => ([55.0, 110.0, 146.83, 0.0], 0.5),
        11 if t >= 20.0 => ([110.0, 138.59, 164.81, 220.0], 1.2),
        11 => ([27.5, 55.0, 0.0, 0.0], 0.8),
        _ => ([0.0; 4], 0.0),
    }
}

/// Whether scene `scene` marches: a soft pulse on the beat.
fn pulses(scene: usize) -> bool {
    matches!(scene, 3 | 5 | 6 | 7 | 8 | 9)
}

/// A dark pad of two detuned saws a note, gliding between chords.
struct Pad {
    osc: [(Osc, Osc); 4],
    freq: [Smoother; 4],
    gain: [Smoother; 4],
    filter: Svf,
}

impl Pad {
    fn new() -> Pad {
        Pad {
            osc: [(Osc(0.0), Osc(0.37)); 4],
            freq: [Smoother::new(SR, 0.08, 110.0); 4],
            gain: [Smoother::new(SR, 0.6, 0.0); 4],
            filter: Svf::new(SR, 650.0, 0.6),
        }
    }

    fn run(&mut self, notes: [f32; 4], level: f32, breath: f32) -> f32 {
        let mut s = 0.0;
        for (((osc, f), g), note) in self.osc.iter_mut().zip(&mut self.freq).zip(&mut self.gain).zip(notes) {
            let on = note > 0.0;
            let gain = g.next(if on { level } else { 0.0 });
            let freq = if on { f.next(note) } else { f.value() };
            s += gain * (osc.0.saw(freq * 0.9965) + osc.1.saw(freq * 1.0035));
        }
        self.filter.outputs(s * 0.018 * breath).low
    }
}

/// One shot's instruments and their state.
struct Synth {
    scene: usize,
    osc: [Osc; 8],
    amp: [Smoother; VOICES],
    prev: Voice,
    modes: Modal<4>,
    body: Modal<8>,
    bells: [Modal<3>; 4],
    bell: usize,
    white: White,
    brown: Brown,
    band: Svf,
    band2: Svf,
    low: Svf,
    radio: Biquad,
    crack: Biquad,
    burst: f32,
    swell: f32,
    pad: Pad,
    beat: Osc,
    thump: f32,
    last_beat: i64,
    last_jump: f32,
}

impl Synth {
    fn new(scene: usize, seed: u32) -> Synth {
        let mut body = Modal::new(SR, [(0.0, 1.0, 0.0); 8]);
        if scene == 3 {
            // The plate rings in every mode the table names, inharmonic.
            for k in 0..8 {
                body.set(k, chladni(k) as f32, 2.0, 0.12);
            }
        }
        Synth {
            scene,
            osc: [Osc::default(); 8],
            amp: [Smoother::new(SR, 0.01, 0.0); VOICES],
            prev: Voice::default(),
            modes: Modal::new(SR, [(0.0, 1.0, 0.0); 4]),
            body,
            bells: [Modal::new(SR, [(0.0, 1.0, 0.0); 3]); 4],
            bell: 0,
            white: White::new(seed * 7 + 11),
            brown: Brown::new(SR, seed * 13 + 5),
            band: Svf::new(SR, 440.0, 4.0),
            band2: Svf::new(SR, 880.0, 1.0),
            low: Svf::new(SR, 80.0, 0.7),
            radio: Biquad::bandpass(SR, 1100.0, 0.6),
            crack: Biquad::highpass(SR, 2500.0, 0.7),
            burst: 0.0,
            swell: 0.0,
            pad: Pad::new(),
            beat: Osc::default(),
            thump: 0.0,
            last_beat: -1,
            last_jump: 0.0,
        }
    }

    /// One sample of the shot at `t` s into it: left, right, room send.
    fn run(&mut self, t: f32, len: f32) -> (f32, f32, f32) {
        let v = voices(self.scene, t, len);
        let mut a = [0.0; VOICES];
        for ((x, s), voice) in a.iter_mut().zip(&mut self.amp).zip(&v) {
            *x = s.next(voice.amp);
        }
        let [v0, v1, ..] = v;
        let [a0, a1, ..] = a;
        let noise = self.white.sample();
        let (l, r, send) = match self.scene {
            // Two pure tones, one each side, like the scope's X and Y.
            0 => {
                let (x, y) = (self.osc[0].sine(v0.freq) * a0, self.osc[1].sine(v1.freq) * a1);
                let (l, r) = (0.3 * (0.85 * x + 0.3 * y), 0.3 * (0.3 * x + 0.85 * y));
                (l, r, 0.25 * (l + r))
            }
            // The escapement: a tick and a tock each half swing, heard
            // where the bob is.
            1 => {
                if (2.0 * v0.phase).floor() != (2.0 * self.prev.phase).floor() {
                    let tock = if (2.0 * v0.phase).floor() as i64 % 2 == 0 { 1.0 } else { 0.8 };
                    for (i, (f, t60, amp)) in [(2400.0, 0.07, 0.5), (3730.0, 0.05, 0.35), (5170.0, 0.035, 0.25), (7900.0, 0.02, 0.15)].into_iter().enumerate() {
                        self.modes.set(i, f * tock, t60, amp);
                    }
                    self.body.set(0, 190.0 * tock, 0.12, 0.6);
                    self.body.set(1, 430.0 * tock, 0.08, 0.3);
                    self.modes.strike(1.0);
                    self.body.strike(1.0);
                    self.burst = 1.0;
                }
                self.burst *= 0.995;
                let click = self.modes.run(noise * self.burst * 0.02) + 0.5 * self.body.run(0.0) + 0.05 * noise * self.burst;
                let (l, r) = equal_power(0.6 * (std::f32::consts::TAU * v0.phase).sin());
                let s = 0.7 * click;
                (s * l, s * r, 0.3 * s)
            }
            // The fork: a pure A, and the brief clang of its strike.
            2 => {
                if v0.amp > self.prev.amp + 0.1 || (t < 0.01 && self.burst == 0.0) {
                    self.modes.set(0, (FORK * 6.27) as f32, 0.4, 0.08);
                    self.modes.set(1, (FORK * 17.6) as f32, 0.15, 0.03);
                    self.modes.strike(1.0);
                    self.burst = 1.0;
                }
                let s = 0.4 * a0 * self.osc[0].sine(v0.freq) + self.modes.run(0.0);
                (s, s, 0.4 * s)
            }
            // The bowed plate: stick-slip at the mode, the plate's other
            // modes ringing in sympathy.
            3 => {
                let (_, tau) = chladni_note(f64::from(t));
                let tau = tau as f32;
                let last = f64::from(t) >= 11.0 * BAR;
                let release = if last { 1.0 } else { 1.0 - ((tau - (BAR as f32 - 0.2)) / 0.2).clamp(0.0, 1.0) };
                let bow = (tau / 0.15).clamp(0.0, 1.0) * release;
                let f = v0.freq;
                let rasp = self.band.tick(SR, f, 6.0, noise).band;
                let x = bow * (0.55 * self.osc[0].sine(f) + 0.3 * self.osc[1].saw(f) + 0.25 * rasp);
                let ring = self.body.run(x * 0.0004);
                let s = 0.28 * (x + ring);
                (s, s, 0.35 * s)
            }
            // An open flue pipe on harmonic h of its fundamental: its own
            // harmonics, wind noise at its pitch, a chiff when it overblows.
            4 => {
                let f = v1.freq;
                if (v1.param - self.prev.param).abs() > 0.5 {
                    self.burst = 1.0;
                }
                self.burst *= 0.9997;
                let p = self.osc[0].step(f);
                let tone: f32 = [1.0, 0.45, 0.25, 0.14, 0.08].iter().enumerate().map(|(k, g)| g * sin_turns(p * (k + 1) as f32)).sum();
                let wind = self.band.tick(SR, f, 8.0, noise).band;
                let chiff = self.band2.tick(SR, 3.0 * f, 2.0, noise).band * self.burst;
                let tremble = 1.0 + 0.015 * self.osc[1].sine(4.8);
                let s = 0.2 * a1 * (tone * tremble + 0.35 * wind + 0.5 * chiff) / (1.0 + 0.1 * v1.param);
                (s, s, 0.4 * s)
            }
            // Additive: the partials summed, their phases locked.
            5 => {
                let mut s = 0.0;
                for (osc, (x, g)) in self.osc.iter_mut().zip(v.iter().zip(a)) {
                    s += osc.sine(x.freq) * g;
                }
                let s = 0.32 * s;
                (s, s, 0.25 * s)
            }
            // The drive (a buzz) and the structure it pushes, which rings
            // at its own frequency and swings as the curve says.
            6 => {
                let drive = self.osc[1].saw(v0.freq);
                let structure = self.band.tick(SR, super::RESONANCE as f32, super::QUALITY as f32, drive).band / super::QUALITY as f32;
                let strain = (a0 - 0.6).max(0.0);
                let rattle = self.band2.tick(SR, 3.0 * super::RESONANCE as f32, 3.0, noise).band * strain;
                let swing = self.osc[0].sine(v0.freq) * a0;
                let s = 0.5 * swing + 0.03 * drive + 0.25 * structure + 0.4 * rattle;
                let (l, r) = (s * (1.0 - 0.3 * a0), s * (1.0 + 0.3 * a0) * 0.85);
                (l, r, 0.3 * s)
            }
            // The LC circuit's electric hum, over the mains.
            7 => {
                let p = self.osc[0].step(v0.freq);
                let hum = sin_turns(p) + 0.06 * sin_turns(2.0 * p) + 0.18 * sin_turns(3.0 * p) + 0.05 * sin_turns(5.0 * p);
                let m = self.osc[1].step(50.0);
                let mains = sin_turns(m) + 0.5 * sin_turns(2.0 * m) + 0.3 * sin_turns(3.0 * m);
                let s = 0.28 * a0 * hum + 0.012 * mains;
                (s, s * 0.95, 0.3 * s)
            }
            // Hertz's sparks: a crack, and the damped wave each one rings,
            // heard through a radio.
            8 => {
                if v0.phase.floor() != self.prev.phase.floor() {
                    self.modes.set(0, v1.freq, 0.6, 0.5);
                    self.modes.set(1, 3.0 * v1.freq, 0.2, 0.12);
                    self.modes.strike(1.0);
                    self.burst = 1.0;
                }
                self.burst *= 0.994;
                let crack = self.crack.run(noise * self.burst);
                let wave = self.modes.run(0.0);
                let radio = self.radio.run(wave + 0.004 * noise);
                let s = 0.3 * crack + 0.35 * (radio * 1.8).tanh() + 0.12 * wave;
                let (l, r) = (s * (0.9 + 0.1 * noise), s * (0.9 - 0.1 * noise));
                (l, r, 0.3 * s)
            }
            // The laser: a pure tone, shimmering with its neighbouring
            // modes' faint beat.
            9 => {
                let f = v0.freq;
                let core = self.osc[0].sine(f) * (1.0 + 0.03 * self.osc[3].sine(5.3));
                let up = 0.08 * self.osc[4].sine(2.0 * f);
                let (sl, sr) = (0.15 * self.osc[1].sine(f * 1.003), 0.15 * self.osc[2].sine(f * 0.997));
                let (l, r) = (0.2 * a0 * (core + up + sl), 0.2 * a0 * (core + up + sr));
                (l, r, 0.45 * (l + r))
            }
            // The atom: an emitted photon rings like glass; an absorbed
            // one swells into the jump and is gone.
            10 => {
                let (from, to, tau) = atom_jump(f64::from(t));
                let f = v1.freq;
                let at = (JUMP_AT + JUMP_TAKES / 2.0) as f32;
                let tau = tau as f32;
                let jumped = self.last_jump < at && tau >= at;
                self.last_jump = tau;
                if jumped {
                    let force = if to.0 < from.0 { 1.0 } else { 0.25 };
                    if let Some(bell) = self.bells.get_mut(self.bell % 4) {
                        bell.set(0, f, 7.0, 0.5);
                        bell.set(1, f * 2.756, 2.5, 0.1);
                        bell.set(2, f * 5.404, 1.0, 0.04);
                        bell.strike(force);
                    }
                    self.bell += 1;
                }
                let absorbing = to.0 > from.0;
                let target = if absorbing && tau < at { (tau / at).powi(2) } else { 0.0 };
                self.swell += (target - self.swell) * if target > self.swell { 0.01 } else { 0.003 };
                let glass: f32 = self.bells.iter_mut().map(|b| b.run(0.0)).sum();
                let s = 0.5 * glass + 0.25 * self.swell * self.osc[0].sine(f);
                (s, s, 0.5 * s)
            }
            // The chirp: a deep tone rising to the merger, a rumble, and
            // the ring-down.
            11 => {
                let p = self.osc[0].step(v0.freq);
                let tone = (1.4 * (sin_turns(p) + 0.35 * sin_turns(2.0 * p) + 0.12 * sin_turns(3.0 * p))).tanh();
                let rumble = self.low.outputs(self.brown.sample()).low;
                let s = 0.36 * a0 * tone + 0.5 * a0 * rumble;
                (s, s, 0.4 * s)
            }
            _ => (0.0, 0.0, 0.0),
        };
        self.prev = match self.scene {
            4 => v1,
            _ => v0,
        };
        // The accompaniment, under the voices.
        let (notes, level) = chord(self.scene, t);
        let breath = 1.0 + 0.15 * self.osc[7].sine(0.13);
        let pad = self.pad.run(notes, level, breath);
        let mut pulse = 0.0;
        if pulses(self.scene) {
            let beat = (t / 0.5).floor() as i64;
            if beat != self.last_beat {
                self.last_beat = beat;
                self.thump = if beat % 4 == 0 { 1.0 } else { 0.6 };
            }
            self.thump *= 0.99985;
            let e = self.thump;
            pulse = 0.08 * e * self.beat.sine(45.0 + 70.0 * e.powi(8));
        }
        let under = pad + pulse;
        (l + under, r + under, send + 0.5 * pad)
    }
}
