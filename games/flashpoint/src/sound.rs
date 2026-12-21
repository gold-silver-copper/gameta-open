//! Zero-allocation real-time procedural combat audio on `play::Out`.
//!
//! Synthesizes layered rifle reports with valley echo, supersonic ballistic
//! cracks, incoming mortar whistle, seismic HE blasts, mechanical bolt clicks,
//! footsteps, ridge wind and low heartbeat under trauma/suppression.

use play::{Knob, Out, SR, Source};
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

const MAX_VOICES: usize = 12;
const ECHO_LEN: usize = 16_384; // ~370 ms valley slapback buffer

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SfxKind {
    None = 0,
    Rifle = 1,
    HeavyMg = 2,
    Snap = 3,
    Blast = 4,
    Whistle = 5,
    Click = 6,
    Step = 7,
}

impl SfxKind {
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Rifle,
            2 => Self::HeavyMg,
            3 => Self::Snap,
            4 => Self::Blast,
            5 => Self::Whistle,
            6 => Self::Click,
            7 => Self::Step,
            _ => Self::None,
        }
    }
}

/// Lock-free single-producer / single-consumer ring of packed audio triggers.
/// Each slot packs: `[kind: 4b | gain_u8: 8b | pan_u8: 8b | seq: 12b]`.
struct TriggerBus {
    slots: [AtomicU32; 16],
    write: AtomicU32,
    read: AtomicU32,
}

impl TriggerBus {
    fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| AtomicU32::new(0)),
            write: AtomicU32::new(0),
            read: AtomicU32::new(0),
        }
    }

    fn push(&self, kind: SfxKind, gain: f32, pan: f32) {
        let g = (gain.clamp(0.0, 1.0) * 255.0) as u32;
        let p = ((pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0) as u32;
        let packed = ((kind as u32) & 0xf) | ((g & 0xff) << 4) | ((p & 0xff) << 12) | (1 << 20);
        let idx = (self.write.fetch_add(1, Ordering::Relaxed) as usize) & 15;
        if let Some(slot) = self.slots.get(idx) {
            slot.store(packed, Ordering::Release);
        }
    }

    fn pop(&self) -> Option<(SfxKind, f32, f32)> {
        let r = self.read.load(Ordering::Relaxed);
        let w = self.write.load(Ordering::Acquire);
        if r == w {
            return None;
        }
        let idx = (r as usize) & 15;
        self.read.store(r.wrapping_add(1), Ordering::Relaxed);
        let packed = self.slots.get(idx)?.load(Ordering::Acquire);
        if packed == 0 {
            return None;
        }
        let kind = SfxKind::from_u8((packed & 0xf) as u8);
        let gain = ((packed >> 4) & 0xff) as f32 / 255.0;
        let pan = ((packed >> 12) & 0xff) as f32 / 255.0 * 2.0 - 1.0;
        Some((kind, gain, pan))
    }
}

#[derive(Clone, Copy)]
struct Voice {
    kind: SfxKind,
    age: f32,
    gain: f32,
    pan: f32,
    phase: f32,
    lp: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            kind: SfxKind::None,
            age: 0.0,
            gain: 0.0,
            pan: 0.0,
            phase: 0.0,
            lp: 0.0,
        }
    }
}

struct CombatSynth {
    bus: Arc<TriggerBus>,
    wind_level: Knob,
    stress: Knob,
    voices: [Voice; MAX_VOICES],
    echo: Box<[f32; ECHO_LEN]>,
    echo_pos: usize,
    rng: u32,
    wind_lp: f32,
    wind_lp2: f32,
    heart_t: f32,
}

impl CombatSynth {
    fn noise(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.rng >> 9) as f32 / 4_194_304.0) - 1.0
    }

    fn spawn(&mut self, kind: SfxKind, gain: f32, pan: f32) {
        // Find free slot or oldest voice
        let mut target = 0usize;
        let mut oldest = -1.0f32;
        for (i, v) in self.voices.iter().enumerate() {
            if v.kind == SfxKind::None {
                target = i;
                break;
            }
            if v.age > oldest {
                oldest = v.age;
                target = i;
            }
        }
        if let Some(slot) = self.voices.get_mut(target) {
            *slot = Voice {
                kind,
                age: 0.0,
                gain,
                pan,
                phase: 0.0,
                lp: 0.0,
            };
        }
    }
}

impl Source for CombatSynth {
    fn fill(&mut self, out: &mut [f32]) {
        while let Some((kind, gain, pan)) = self.bus.pop() {
            self.spawn(kind, gain, pan);
        }
        let dt = 1.0 / SR as f32;
        let wind_amt = self.wind_level.get().clamp(0.0, 1.0);
        let stress_amt = self.stress.get().clamp(0.0, 1.0);

        for [left, right] in out.as_chunks_mut::<2>().0 {
            let n = self.noise();

            // Ambient ridge wind (two-pole low-passed gust)
            self.wind_lp += (n - self.wind_lp) * 0.018;
            self.wind_lp2 += (self.wind_lp - self.wind_lp2) * 0.009;
            let wind_s = self.wind_lp2 * (0.14 + 0.16 * wind_amt);

            // Heartbeat under heavy suppression or blood loss
            let mut heart_s = 0.0f32;
            if stress_amt > 0.15 {
                let rate = 1.2 + stress_amt * 1.15;
                self.heart_t = (self.heart_t + dt * rate) % 1.0;
                let beat1 = (-((self.heart_t - 0.06) * 28.0).powi(2)).exp();
                let beat2 = 0.65 * (-((self.heart_t - 0.24) * 32.0).powi(2)).exp();
                let thump = (self.heart_t * 58.0 * std::f32::consts::TAU).sin();
                heart_s = (beat1 + beat2) * thump * stress_amt * 0.34;
            }

            let mut l = wind_s + heart_s;
            let mut r = wind_s * 0.94 + heart_s;
            let mut echo_send = 0.0f32;

            for v in &mut self.voices {
                if v.kind == SfxKind::None {
                    continue;
                }
                let t = v.age;
                v.age += dt;
                let wn = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
                self.rng = wn;
                let rn = ((wn >> 9) as f32 / 4_194_304.0) - 1.0;

                let (sample, done, send) = match v.kind {
                    SfxKind::Rifle | SfxKind::HeavyMg => {
                        let heavy = matches!(v.kind, SfxKind::HeavyMg);
                        let crack = rn * (-t * if heavy { 52.0 } else { 78.0 }).exp();
                        let freq = if heavy { 98.0 } else { 138.0 } * (-t * 14.0).exp() + 42.0;
                        v.phase += freq * dt * std::f32::consts::TAU;
                        let punch = v.phase.sin() * (-t * 22.0).exp() * 0.68;
                        let tail_lp = 0.12 + 0.18 * v.gain;
                        v.lp += (rn - v.lp) * tail_lp;
                        let body = v.lp * (-t * 8.5).exp() * 0.6;
                        let s = (crack * 1.15 + punch + body) * v.gain * 0.85;
                        (s, t > 0.65, s * 0.42)
                    }
                    SfxKind::Snap => {
                        // Sharp supersonic N-wave whip-crack
                        let n_wave = if t < 0.0022 {
                            1.0 - (t / 0.0022) * 2.0
                        } else {
                            0.0
                        };
                        let whip = rn * (-t * 145.0).exp() * 0.85;
                        let s = (n_wave * 1.15 + whip) * v.gain * 0.92;
                        (s, t > 0.11, s * 0.18)
                    }
                    SfxKind::Blast => {
                        // Seismic 81mm / M67 explosion
                        let freq = 48.0 * (-t * 1.8).exp() + 22.0;
                        v.phase += freq * dt * std::f32::consts::TAU;
                        let sub = v.phase.sin() * (-t * 1.9).exp() * 1.05;
                        v.lp += (rn - v.lp) * 0.045;
                        let shock = rn * (-t * 24.0).exp() * 0.75;
                        let rumble = v.lp * (-t * 1.35).exp() * 1.4;
                        let s = (sub + shock + rumble) * v.gain;
                        (s, t > 2.6, s * 0.55)
                    }
                    SfxKind::Whistle => {
                        // Descending Doppler mortar incoming whistle
                        let freq = (1380.0 - t * 520.0).max(380.0);
                        v.phase += freq * dt * std::f32::consts::TAU;
                        let env = (t * 3.0).min(1.0) * (-((t - 1.35).max(0.0) * 6.0)).exp();
                        let s = (v.phase.sin() * 0.65 + (v.phase * 2.01).sin() * 0.25)
                            * env
                            * v.gain
                            * 0.24;
                        (s, t > 1.75, 0.0)
                    }
                    SfxKind::Click => {
                        v.phase += 2150.0 * dt * std::f32::consts::TAU;
                        let s = (v.phase.sin() * 0.6 + rn * 0.4) * (-t * 95.0).exp() * v.gain * 0.4;
                        (s, t > 0.08, 0.0)
                    }
                    SfxKind::Step => {
                        v.lp += (rn - v.lp) * 0.14;
                        let s = v.lp * (-t * 42.0).exp() * v.gain * 0.32;
                        (s, t > 0.12, 0.0)
                    }
                    SfxKind::None => (0.0, true, 0.0),
                };

                if done {
                    v.kind = SfxKind::None;
                }
                let left_g = ((1.0 - v.pan) * 0.5).clamp(0.15, 1.0);
                let right_g = ((1.0 + v.pan) * 0.5).clamp(0.15, 1.0);
                l += sample * left_g;
                r += sample * right_g;
                echo_send += send;
            }

            // Valley slapback echoes at ~135 ms and ~290 ms
            let tap1 = self
                .echo
                .get((self.echo_pos + ECHO_LEN - 5950) & (ECHO_LEN - 1))
                .copied()
                .unwrap_or(0.0);
            let tap2 = self
                .echo
                .get((self.echo_pos + ECHO_LEN - 12800) & (ECHO_LEN - 1))
                .copied()
                .unwrap_or(0.0);
            let wet = tap1 * 0.26 + tap2 * 0.16;
            if let Some(cell) = self.echo.get_mut(self.echo_pos) {
                *cell = (echo_send + tap1 * 0.22).clamp(-1.5, 1.5);
            }
            self.echo_pos = (self.echo_pos + 1) & (ECHO_LEN - 1);

            l = (l + wet * 0.92).tanh() * 0.78;
            r = (r + wet * 1.04).tanh() * 0.78;
            *left = l;
            *right = r;
        }
    }
}

pub struct Sound {
    _out: Out,
    _handle: play::Sound,
    bus: Arc<TriggerBus>,
    pub wind: Knob,
    pub stress: Knob,
}

impl Sound {
    pub fn open() -> Result<Self, String> {
        let out = Out::open()?;
        Ok(Self::on(out))
    }

    pub fn on(out: Out) -> Self {
        let bus = Arc::new(TriggerBus::new());
        let wind = Knob::new(0.45);
        let stress = Knob::new(0.0);
        let synth = CombatSynth {
            bus: Arc::clone(&bus),
            wind_level: wind.clone(),
            stress: stress.clone(),
            voices: [Voice::default(); MAX_VOICES],
            echo: Box::new([0.0; ECHO_LEN]),
            echo_pos: 0,
            rng: 0x51a7_993b,
            wind_lp: 0.0,
            wind_lp2: 0.0,
            heart_t: 0.0,
        };
        let handle = out.add(synth);
        Self {
            _out: out,
            _handle: handle,
            bus,
            wind,
            stress,
        }
    }

    pub fn trigger(&self, kind: SfxKind, gain: f32, pan: f32) {
        self.bus.push(kind, gain, pan);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combat_synth_produces_finite_energy_and_decays_after_blast() {
        let mut synth = CombatSynth {
            bus: Arc::new(TriggerBus::new()),
            wind_level: Knob::new(0.0),
            stress: Knob::new(0.0),
            voices: [Voice::default(); MAX_VOICES],
            echo: Box::new([0.0; ECHO_LEN]),
            echo_pos: 0,
            rng: 1337,
            wind_lp: 0.0,
            wind_lp2: 0.0,
            heart_t: 0.0,
        };
        synth.bus.push(SfxKind::Blast, 1.0, 0.0);
        let mut early = vec![0.0f32; 4096];
        synth.fill(&mut early);
        let peak_early = early.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
        assert!(
            peak_early.is_finite() && peak_early > 0.25,
            "blast peak too quiet: {peak_early}"
        );

        // Advance 3 seconds so blast decays toward ambient silence
        let mut scratch = vec![0.0f32; 8192];
        for _ in 0..34 {
            synth.fill(&mut scratch);
        }
        let peak_late = scratch.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
        assert!(
            peak_late < peak_early * 0.25,
            "blast should decay significantly: early={peak_early}, late={peak_late}"
        );
    }

    #[test]
    fn sound_on_manual_out_advances_cleanly() {
        let out = Out::manual();
        let snd = Sound::on(out);
        snd.trigger(SfxKind::Snap, 0.9, -0.4);
        snd.trigger(SfxKind::Rifle, 0.8, 0.3);
        snd._out.advance(2048);
    }
}
