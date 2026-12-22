//! Real-time, zero-allocation stereo acoustic engine (`synth::play::Source`) for Gunfight.
//!
//! All sound effects, frequency-dependent propagation filters (ISO 9613-1 air
//! absorption + mass-law wall transmission low-pass), geometry-driven 8-tap
//! stereo early reflections, 16-line Hadamard FDN late room reverb (`dsp::Reverb`),
//! procedural environmental ambience (with point-blank gunfire ducking), and
//! anti-aliased peak limiting (`dsp::AdaaSoftClip`) execute lock-free on the
//! audio thread without ever allocating or dropping memory.

use std::sync::Arc;

use dsp::{AdaaSoftClip, Part, Reverb, Svf, White, equal_power};
use synth::play::{Knob, Source};
use rtrb::Consumer;

use crate::bank::{Bank, ClipId};

/// Maximum simultaneous real-time filtered effect voices.
const VOICES: usize = 48;
/// Early-reflection mono ring buffer size (power of two; 8192 samples ≈ 186 ms at 44.1 kHz).
const EARLY_RING: usize = 8192;
const EARLY_MASK: usize = EARLY_RING - 1;
/// Outdoor distant terrain slapback delay ring size (16384 samples ≈ 371 ms at 44.1 kHz).
const OUTDOOR_RING: usize = 16_384;
const OUTDOOR_MASK: usize = OUTDOOR_RING - 1;
/// Speed of sound in dry air (m/s).
const SOUND_MPS: f32 = 343.0;
/// Interaural Time Difference (ITD) circular delay ring per voice (32 samples ≈ 0.73 ms at 44.1 kHz).
const ITD_RING: usize = 32;
const ITD_MASK: usize = ITD_RING - 1;
/// Maximum physical Woodworth interaural arrival delay across human head width (~0.62 ms).
const MAX_ITD_S: f32 = 0.000_62;

/// Copy-only voice trigger command sent from the game thread over `rtrb`.
#[derive(Debug, Clone, Copy)]
pub struct VoiceSpec {
    pub clip: ClipId,
    pub gain: f32,
    /// Stereo pan (-1.0 left .. +1.0 right).
    pub pan: f32,
    pub pitch: f32,
    pub delay_frames: u32,
    /// Combined ISO 9613-1 distance + mass-law wall transmission low-pass cutoff (Hz).
    pub lp_hz: f32,
    /// Send share into the 8-tap geometry-driven early-reflection engine.
    pub early_send: f32,
    /// Send share into the 16-line Hadamard FDN late reverb tank.
    pub reverb_send: f32,
    /// Point-blank dynamic ducking impulse on ambient beds (0..1).
    pub duck: f32,
}

/// Copy-only acoustic room geometry update from the 8-ray `hearing::acoustic_room` probe.
#[derive(Debug, Clone, Copy)]
pub struct RoomState {
    pub enclosed: f32,
    pub mean_dist_m: f32,
    pub reflectivity: f32,
    pub open_sky: bool,
    /// 8 horizontal rays: `(dist_m, pan, reflect)` where `dist_m == 0.0` means open air.
    pub rays: [(f32, f32, f32); 8],
}

impl Default for RoomState {
    fn default() -> Self {
        Self {
            enclosed: 0.0,
            mean_dist_m: 14.0,
            reflectivity: 0.30,
            open_sky: true,
            rays: [(0.0, 0.0, 0.0); 8],
        }
    }
}

/// Lock-free commands from the game thread to [`AcousticEngine`].
#[derive(Debug, Clone, Copy)]
pub enum EngineCmd {
    Play(VoiceSpec),
    Room(RoomState),
    Clear,
}

/// Shared atomic ambient bed parameters steered by the game thread.
#[derive(Clone)]
pub struct AmbienceKnobs {
    pub rain: Knob,
    pub wind: Knob,
    pub room: Knob,
    /// Blood loss and lung trauma, respectively (zero when healthy).
    pub strain: Knob,
    pub breath: Knob,
    pub hum: Knob,
    pub ring: Knob,
}

impl AmbienceKnobs {
    pub fn new() -> Self {
        Self {
            rain: Knob::new(0.0),
            wind: Knob::new(0.0),
            room: Knob::new(0.0),
            strain: Knob::new(0.0),
            breath: Knob::new(0.0),
            hum: Knob::new(0.0),
            ring: Knob::new(0.0),
        }
    }

    pub fn silence(&self) {
        self.rain.set(0.0);
        self.wind.set(0.0);
        self.room.set(0.0);
        self.strain.set(0.0);
        self.breath.set(0.0);
        self.hum.set(0.0);
        self.ring.set(0.0);
    }
}

#[derive(Clone, Copy)]
struct Voice {
    active: bool,
    clip: ClipId,
    at: f64,
    step: f64,
    wait: u32,
    gain_l: f32,
    gain_r: f32,
    mono_gain: f32,
    importance: f32,
    early_send: f32,
    reverb_send: f32,
    filter_active: bool,
    lp: Svf,
    itd_buf: [f32; ITD_RING],
    itd_w: usize,
    itd_l: usize,
    itd_r: usize,
    tail: u16,
}

impl Voice {
    fn idle(rate: f32) -> Self {
        Self {
            active: false,
            clip: ClipId(0),
            at: 0.0,
            step: 1.0,
            wait: 0,
            gain_l: 0.0,
            gain_r: 0.0,
            mono_gain: 0.0,
            importance: 0.0,
            early_send: 0.0,
            reverb_send: 0.0,
            filter_active: false,
            lp: Svf::new(rate, 18_000.0, 0.707),
            itd_buf: [0.0; ITD_RING],
            itd_w: 0,
            itd_l: 0,
            itd_r: 0,
            tail: 0,
        }
    }

    fn start(&mut self, spec: VoiceSpec, rate: f32) {
        self.active = true;
        self.clip = spec.clip;
        self.at = 0.0;
        self.step = f64::from(spec.pitch.clamp(0.4, 2.5));
        self.wait = spec.delay_frames;
        let pan = spec.pan.clamp(-1.0, 1.0);
        // Keep ~20 dB natural acoustic head-shadow presence in the far ear even at full ±1 pan
        // so headphone ITD remains physically audible rather than dropping one ear to dead silence.
        let (gl, gr) = equal_power(pan * 0.88);
        self.gain_l = spec.gain * gl;
        self.gain_r = spec.gain * gr;
        self.mono_gain = spec.gain;
        self.importance = spec.gain * (1.0 + 1.5 * spec.duck.clamp(0.0, 1.0) + 0.5 * spec.reverb_send.clamp(0.0, 1.5));
        self.early_send = spec.early_send.clamp(0.0, 1.5);
        self.reverb_send = spec.reverb_send.clamp(0.0, 1.5);
        self.lp.reset();
        self.filter_active = spec.lp_hz < 17_500.0;
        if self.filter_active {
            self.lp.set(&[spec.lp_hz.clamp(180.0, 18_000.0), 0.72]);
        }
        // Woodworth Interaural Time Difference: sound to the right delays the left ear (and vice versa).
        self.itd_buf = [0.0; ITD_RING];
        self.itd_w = 0;
        let itd = ((pan.abs() * MAX_ITD_S * rate).round() as usize).min(ITD_RING - 2);
        self.itd_l = if pan > 0.0 { itd } else { 0 };
        self.itd_r = if pan < 0.0 { itd } else { 0 };
        self.tail = (itd as u16) + if self.filter_active { 24 } else { 0 };
    }
}

/// Pre-allocated geometry-driven 8-tap stereo early reflection engine.
/// Uses click-free SVF state updates (`Svf::set`) and per-sample gain smoothing
/// so 10 Hz `RoomState` probes never introduce zipper noise or clicks.
struct EarlyReflections {
    ring: Box<[f32; EARLY_RING]>,
    write: usize,
    taps: [(usize, f32, f32); 8],        // target (delay_samples, gain_l, gain_r)
    cur: [(usize, f32, f32); 8],         // active (delay_samples, smoothed gain_l, gain_r)
    damp_l: Svf,
    damp_r: Svf,
    rate: f32,
    active_energy: f32,
}

impl EarlyReflections {
    fn new(rate: f32) -> Self {
        Self {
            ring: Box::new([0.0; EARLY_RING]),
            write: 0,
            taps: [(0, 0.0, 0.0); 8],
            cur: [(0, 0.0, 0.0); 8],
            damp_l: Svf::new(rate, 4800.0, 0.707),
            damp_r: Svf::new(rate, 4800.0, 0.707),
            rate,
            active_energy: 0.0,
        }
    }

    fn clear(&mut self) {
        self.ring.fill(0.0);
        self.cur = [(0, 0.0, 0.0); 8];
        self.damp_l.reset();
        self.damp_r.reset();
        self.active_energy = 0.0;
    }

    fn update_room(&mut self, room: &RoomState) {
        for (idx, &(dist_m, pan, reflect)) in room.rays.iter().enumerate() {
            let Some(tap) = self.taps.get_mut(idx) else {
                continue;
            };
            if dist_m <= 0.15 || reflect <= 0.02 {
                *tap = (0, 0.0, 0.0);
                continue;
            }
            // Round-trip acoustic delay 2*d / c from nearby wall back to ears.
            let delay_s = (2.0 * dist_m / SOUND_MPS).clamp(0.002, 0.17);
            let delay = ((delay_s * self.rate) as usize).clamp(1, EARLY_RING - 2);
            let atten = reflect * 0.20 / (1.0 + 0.18 * dist_m);
            let (gl, gr) = equal_power(pan.clamp(-1.0, 1.0));
            *tap = (delay, atten * gl, atten * gr);
        }
        // Brighter early reflections on tile/concrete/steel, warmer on wood/plaster.
        // Update SVF coefficients in-place without resetting filter memory (click-free!).
        let damp_hz = (1800.0 + 6200.0 * room.reflectivity.clamp(0.0, 1.0)).clamp(900.0, 9500.0);
        self.damp_l.set(&[damp_hz, 0.707]);
        self.damp_r.set(&[damp_hz, 0.707]);
    }

    #[inline]
    fn process(&mut self, input: f32) -> [f32; 2] {
        self.active_energy = self.active_energy * 0.9994 + input.abs();
        if self.active_energy < 1e-6 && input == 0.0 {
            return [0.0, 0.0];
        }
        if let Some(slot) = self.ring.get_mut(self.write) {
            *slot = input;
        }
        let mut l = 0.0f32;
        let mut r = 0.0f32;
        const GAIN_SMOOTH: f32 = 0.015;
        for (idx, &(tgt_delay, tgt_gl, tgt_gr)) in self.taps.iter().enumerate() {
            let Some(cur) = self.cur.get_mut(idx) else {
                continue;
            };
            // On large tap-delay jumps (e.g. walking past a doorway), fade the old tap to silence
            // before swapping the read index so there are zero step clicks and zero Doppler warble.
            if cur.0 != tgt_delay && cur.0.abs_diff(tgt_delay) > 4 {
                if cur.1.abs() < 1e-4 && cur.2.abs() < 1e-4 {
                    cur.0 = tgt_delay;
                } else {
                    cur.1 *= 0.96;
                    cur.2 *= 0.96;
                }
            } else {
                cur.0 = tgt_delay;
                cur.1 += (tgt_gl - cur.1) * GAIN_SMOOTH;
                cur.2 += (tgt_gr - cur.2) * GAIN_SMOOTH;
            }
            if cur.0 == 0 || (cur.1.abs() < 1e-5 && cur.2.abs() < 1e-5) {
                continue;
            }
            let ridx = self.write.wrapping_sub(cur.0) & EARLY_MASK;
            let sample = self.ring.get(ridx).copied().unwrap_or(0.0);
            l += sample * cur.1;
            r += sample * cur.2;
        }
        self.write = (self.write + 1) & EARLY_MASK;
        [self.damp_l.run(l), self.damp_r.run(r)]
    }
}

/// Pre-allocated zero-alloc distant outdoor terrain/building slapback echo.
/// Under open sky, high-SPL gunfire and blasts produce a characteristic
/// 165–240 ms low-passed stereo rolling reflection off distant facades/hills.
struct OutdoorSlapback {
    ring_l: Box<[f32; OUTDOOR_RING]>,
    ring_r: Box<[f32; OUTDOOR_RING]>,
    write: usize,
    delay_l: usize,
    delay_r: usize,
    lp_l: Svf,
    lp_r: Svf,
    active_energy: f32,
}

impl OutdoorSlapback {
    fn new(rate: f32) -> Self {
        let delay_l = ((0.168 * rate) as usize).clamp(64, OUTDOOR_RING - 2);
        let delay_r = ((0.236 * rate) as usize).clamp(64, OUTDOOR_RING - 2);
        Self {
            ring_l: Box::new([0.0; OUTDOOR_RING]),
            ring_r: Box::new([0.0; OUTDOOR_RING]),
            write: 0,
            delay_l,
            delay_r,
            lp_l: Svf::new(rate, 960.0, 0.707),
            lp_r: Svf::new(rate, 880.0, 0.707),
            active_energy: 0.0,
        }
    }

    fn clear(&mut self) {
        self.ring_l.fill(0.0);
        self.ring_r.fill(0.0);
        self.lp_l.reset();
        self.lp_r.reset();
        self.active_energy = 0.0;
    }

    #[inline]
    fn process(&mut self, in_l: f32, in_r: f32, open_amount: f32) -> [f32; 2] {
        let feed_l = in_l * open_amount;
        let feed_r = in_r * open_amount;
        self.active_energy = self.active_energy * 0.9997 + feed_l.abs() + feed_r.abs();
        if self.active_energy < 1e-6 && feed_l == 0.0 && feed_r == 0.0 {
            return [0.0, 0.0];
        }
        let tap_l = self
            .ring_l
            .get(self.write.wrapping_sub(self.delay_l) & OUTDOOR_MASK)
            .copied()
            .unwrap_or(0.0);
        let tap_r = self
            .ring_r
            .get(self.write.wrapping_sub(self.delay_r) & OUTDOOR_MASK)
            .copied()
            .unwrap_or(0.0);
        let filt_l = self.lp_l.run(tap_l);
        let filt_r = self.lp_r.run(tap_r);
        // Subtle cross-coupled feedback creates natural wide stereo terrain decay.
        if let Some(s) = self.ring_l.get_mut(self.write) {
            *s = feed_l + filt_r * 0.14;
        }
        if let Some(s) = self.ring_r.get_mut(self.write) {
            *s = feed_r + filt_l * 0.14;
        }
        self.write = (self.write + 1) & OUTDOOR_MASK;
        [filt_l * 0.15, filt_r * 0.15]
    }
}

/// Lock-free ambient DSP state owned by [`AcousticEngine`].
struct AmbienceDsp {
    knobs: AmbienceKnobs,
    noise_l: White,
    noise_r: White,
    lp_wind_l: f32,
    lp_wind_r: f32,
    lp_rain_l: f32,
    lp_rain_r: f32,
    drop_l: f32,
    drop_r: f32,
    drop_rng: White,
    lp_room: f32,
    cur_rain: f32,
    cur_wind: f32,
    cur_room: f32,
    cur_strain: f32,
    cur_breath: f32,
    breath_cycle: f32,
    airway: f32,
    cur_hum: f32,
    cur_ring: f32,
    pulse_t: f32,
    env_t: f32,
    hum_phase: f32,
    ring_phase: f32,
}

impl AmbienceDsp {
    fn new(knobs: AmbienceKnobs) -> Self {
        Self {
            knobs,
            noise_l: White::from_state(0x51a7_3101),
            noise_r: White::from_state(0x9b2c_4203),
            lp_wind_l: 0.0,
            lp_wind_r: 0.0,
            lp_rain_l: 0.0,
            lp_rain_r: 0.0,
            drop_l: 0.0,
            drop_r: 0.0,
            drop_rng: White::from_state(0xd00b_1e75),
            lp_room: 0.0,
            cur_rain: 0.0,
            cur_wind: 0.0,
            cur_room: 0.0,
            cur_strain: 0.0,
            cur_breath: 0.0,
            breath_cycle: 0.0,
            airway: 0.0,
            cur_hum: 0.0,
            cur_ring: 0.0,
            pulse_t: 0.0,
            env_t: 0.0,
            hum_phase: 0.0,
            ring_phase: 0.0,
        }
    }

    #[inline]
    fn sample(&mut self, rate: f32, duck_gain: f32) -> [f32; 2] {
        let tgt_rain = self.knobs.rain.get().clamp(0.0, 1.0);
        let tgt_wind = self.knobs.wind.get().clamp(0.0, 1.0);
        let tgt_room = self.knobs.room.get().clamp(0.0, 1.0);
        let tgt_strain = self.knobs.strain.get().clamp(0.0, 1.0);
        let tgt_breath = self.knobs.breath.get().clamp(0.0, 1.0);
        let tgt_hum = self.knobs.hum.get().clamp(0.0, 1.0);
        let tgt_ring = self.knobs.ring.get().clamp(0.0, 1.0);
        if tgt_rain < 1e-4
            && tgt_wind < 1e-4
            && tgt_room < 1e-4
            && tgt_strain < 1e-4
            && tgt_breath < 1e-4
            && self.cur_breath < 1e-4
            && tgt_hum < 1e-4
            && tgt_ring < 1e-4
            && self.cur_rain < 1e-4
            && self.cur_wind < 1e-4
            && self.cur_room < 1e-4
            && self.cur_strain < 1e-4
            && self.cur_hum < 1e-4
            && self.cur_ring < 1e-4
        {
            return [0.0, 0.0];
        }
        let dt = 1.0 / rate;
        let smooth = 0.0015;
        self.cur_rain += (tgt_rain - self.cur_rain) * smooth;
        self.cur_wind += (tgt_wind - self.cur_wind) * smooth;
        self.cur_room += (tgt_room - self.cur_room) * smooth;
        self.cur_strain += (tgt_strain - self.cur_strain) * smooth;
        self.cur_breath += (tgt_breath - self.cur_breath) * smooth;
        self.cur_hum += (tgt_hum - self.cur_hum) * smooth;
        self.cur_ring += (tgt_ring - self.cur_ring) * smooth;
        self.env_t = (self.env_t + dt) % 1024.0;

        let k_rain = 0.26 - 0.19 * self.cur_room;
        let nl = self.noise_l.sample();
        let nr = self.noise_r.sample();
        self.lp_wind_l += (nl - self.lp_wind_l) * 0.018;
        self.lp_wind_r += (nr - self.lp_wind_r) * 0.018;
        self.lp_rain_l += (nl - self.lp_rain_l) * k_rain;
        self.lp_rain_r += (nr - self.lp_rain_r) * k_rain;
        self.lp_room += (0.5 * (nl + nr) - self.lp_room) * 0.008;

        let gust = 0.68 + 0.32 * (self.env_t * 0.29).sin() * (self.env_t * 0.13 + 0.7).sin();
        // Sparse organic raindrop patter (crisp puddle drops outdoors, softer roof patter indoors).
        let mut patter_l = 0.0f32;
        let mut patter_r = 0.0f32;
        if self.cur_rain > 0.12 {
            let dr = self.drop_rng.sample();
            let thresh = 0.9992 - 0.0008 * self.cur_rain;
            if dr > thresh {
                self.drop_l += 0.38 * self.cur_rain;
            } else if dr < -thresh {
                self.drop_r += 0.38 * self.cur_rain;
            }
            let drop_decay = 0.94 + 0.045 * self.cur_room;
            self.drop_l *= drop_decay;
            self.drop_r *= drop_decay;
            let drop_scale = 0.022 * (1.0 - 0.35 * self.cur_room);
            patter_l = self.drop_l * nl * drop_scale;
            patter_r = self.drop_r * nr * drop_scale;
        }
        let rain_l = (self.lp_rain_l - self.lp_wind_l) * self.cur_rain * 0.045 + patter_l;
        let rain_r = (self.lp_rain_r - self.lp_wind_r) * self.cur_rain * 0.045 + patter_r;
        let wind_l = self.lp_wind_l * self.cur_wind * gust * 0.036;
        let wind_r = self.lp_wind_r * self.cur_wind * gust * 0.036;
        let room = self.lp_room * self.cur_room * 0.018;

        let mut buzz = 0.0f32;
        if self.cur_hum > 1e-4 {
            let hum_step = std::f32::consts::TAU * 120.0 * dt;
            self.hum_phase = (self.hum_phase + hum_step) % std::f32::consts::TAU;
            let wave = 0.65 * self.hum_phase.sin()
                + 0.25 * (2.0 * self.hum_phase).sin()
                + 0.10 * (3.0 * self.hum_phase).sin();
            buzz = wave * self.cur_hum * 0.014;
        }
        let mut body = 0.0f32;
        if self.cur_strain > 1e-4 {
            let period = 0.92 - 0.28 * self.cur_strain;
            self.pulse_t = (self.pulse_t + dt) % period;
            let t1 = self.pulse_t;
            let t2 = (self.pulse_t - 0.19).max(0.0);
            let lub = (std::f32::consts::TAU * 52.0 * t1).sin() * (-t1 * 28.0).exp();
            let dub = if self.pulse_t >= 0.19 {
                0.7 * (std::f32::consts::TAU * 42.0 * t2).sin() * (-t2 * 32.0).exp()
            } else {
                0.0
            };
            body = (lub + dub) * self.cur_strain * 0.055;
        }
        if self.cur_breath > 1e-4 {
            // Short, bright gasp; longer, softer exhale; pause. Keep the
            // cycle continuous as the patient's breathing accelerates.
            self.breath_cycle = (self.breath_cycle + dt * (0.32 + 0.35 * self.cur_breath)).fract();
            let t = self.breath_cycle;
            let (phase, brightness, gain) = if t < 0.32 {
                (t / 0.32, 0.24, 1.0)
            } else {
                (((t - 0.37) / 0.5).clamp(0.0, 1.0), 0.11, 0.72)
            };
            self.airway += brightness * (nl - self.airway);
            let env = (std::f32::consts::PI * phase).sin().powi(2);
            body += (self.airway - self.lp_wind_l) * gain * env * self.cur_breath * 0.075;
        }
        let mut tinnitus = 0.0f32;
        if self.cur_ring > 1e-4 {
            let ring_step = std::f32::consts::TAU * 3880.0 * dt;
            self.ring_phase = (self.ring_phase + ring_step) % std::f32::consts::TAU;
            tinnitus = self.ring_phase.sin() * self.cur_ring * 0.0065;
        }
        let env_l = (rain_l + wind_l + room + buzz) * duck_gain;
        let env_r = (rain_r + wind_r + room + buzz) * duck_gain;
        [env_l + body + tinnitus, env_r + body + tinnitus]
    }
}

/// Complete real-time stereo acoustic engine running inside `synth::play::Out`.
pub struct AcousticEngine {
    rate: f32,
    bank: Arc<Bank>,
    rx: Consumer<EngineCmd>,
    voices: [Voice; VOICES],
    early: EarlyReflections,
    outdoor: OutdoorSlapback,
    reverb: Reverb,
    room: RoomState,
    room_seen: bool,
    cur_rev_wet: f32,
    cur_open_sky: f32,
    ambience: AmbienceDsp,
    duck_env: f32,
    muffled: [f32; 2],
    dc_x_l: f32,
    dc_y_l: f32,
    dc_x_r: f32,
    dc_y_r: f32,
    clip_l: AdaaSoftClip,
    clip_r: AdaaSoftClip,
}

impl AcousticEngine {
    pub fn new(
        rate: f32,
        bank: Arc<Bank>,
        rx: Consumer<EngineCmd>,
        knobs: AmbienceKnobs,
    ) -> Self {
        let mut reverb = Reverb::new(rate);
        // [DECAY, DAMP, BASS, PREDELAY, EARLY, LOW_CUT, FREEZE, SIZE]
        reverb.set(&[0.55, 0.65, 0.85, 0.012, 0.0, 140.0, 0.0, 1.1]);
        Self {
            rate,
            bank,
            rx,
            voices: [Voice::idle(rate); VOICES],
            early: EarlyReflections::new(rate),
            outdoor: OutdoorSlapback::new(rate),
            reverb,
            room: RoomState::default(),
            room_seen: false,
            cur_rev_wet: 0.22,
            cur_open_sky: 1.0,
            ambience: AmbienceDsp::new(knobs),
            duck_env: 0.0,
            muffled: [0.0; 2],
            dc_x_l: 0.0,
            dc_y_l: 0.0,
            dc_x_r: 0.0,
            dc_y_r: 0.0,
            clip_l: AdaaSoftClip::default(),
            clip_r: AdaaSoftClip::default(),
        }
    }

    fn target_mix(room: &RoomState) -> (f32, f32) {
        let rev_wet = if room.open_sky {
            0.18 + 0.22 * room.enclosed
        } else {
            0.42 + 0.52 * room.enclosed * (0.5 + 0.5 * room.reflectivity)
        };
        let open_sky = if room.open_sky {
            (1.0 - 0.55 * room.enclosed).clamp(0.25, 1.0)
        } else {
            0.0
        };
        (rev_wet, open_sky)
    }

    fn apply_room(&mut self, room: RoomState) {
        self.room = room;
        self.early.update_room(&room);
        if !self.room_seen {
            self.room_seen = true;
            let (rw, os) = Self::target_mix(&room);
            self.cur_rev_wet = rw;
            self.cur_open_sky = os;
        }
        // Tune 16-line Hadamard FDN to match the physical enclosure & materials:
        // - Enclosed reflective concrete/tile corridor: lush 1.0..1.85s tail, low damping.
        // - Enclosed warm wood/carpet house: tighter 0.55..0.90s tail, medium damping.
        // - Open outdoor field/street: brief atmospheric diffusion (0.45s, high damp).
        let decay = if room.open_sky {
            0.40 + 0.28 * room.enclosed
        } else {
            0.55 + 1.25 * room.reflectivity * (0.55 + 0.45 * room.enclosed)
        }
        .clamp(0.30, 1.95);
        let damp = if room.open_sky {
            0.80 - 0.16 * room.reflectivity
        } else {
            0.66 - 0.52 * room.reflectivity
        }
        .clamp(0.12, 0.90);
        let size = (room.mean_dist_m / 6.5).clamp(0.32, 1.85);
        let predelay = (room.mean_dist_m / SOUND_MPS).clamp(0.004, 0.055);
        // Keep Reverb's internal early reflections off (0.0) because our own
        // 8-ray geometry-driven EarlyReflections handles directional wall slap.
        self.reverb.set(&[decay, damp, 0.92, predelay, 0.0, 100.0, 0.0, size]);
    }

    fn trigger(&mut self, spec: VoiceSpec) {
        if !(spec.gain.is_finite() && spec.gain > 1e-5) {
            return;
        }
        if spec.duck > self.duck_env {
            self.duck_env = spec.duck.clamp(0.0, 1.0);
        }
        // Pick first idle voice; when full, only steal if incoming importance beats the
        // weakest active voice so quiet shrapnel/foley never cuts off an active blast or gunshot.
        let incoming_imp = spec.gain
            * (1.0 + 1.5 * spec.duck.clamp(0.0, 1.0) + 0.5 * spec.reverb_send.clamp(0.0, 1.5));
        let slot = if let Some(i) = self.voices.iter().position(|v| !v.active) {
            i
        } else {
            let rem = |v: &Voice| -> f32 {
                let len = self.bank.samples(v.clip).len().max(1) as f64;
                let frac = (1.0 - v.at / len).clamp(0.05, 1.0) as f32;
                v.importance * frac
            };
            let Some((best_i, best_rem)) = self
                .voices
                .iter()
                .enumerate()
                .map(|(i, v)| (i, rem(v)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
            else {
                return;
            };
            if incoming_imp < best_rem {
                return;
            }
            best_i
        };
        let rate = self.rate;
        if let Some(v) = self.voices.get_mut(slot) {
            v.start(spec, rate);
        }
    }

    fn drain_commands(&mut self) {
        let mut count = 0usize;
        while count < 128 {
            let Ok(cmd) = self.rx.pop() else {
                break;
            };
            count += 1;
            match cmd {
                EngineCmd::Play(spec) => self.trigger(spec),
                EngineCmd::Room(room) => self.apply_room(room),
                EngineCmd::Clear => {
                    for v in &mut self.voices {
                        v.active = false;
                    }
                    self.early.clear();
                    self.outdoor.clear();
                    self.reverb.reset();
                    self.duck_env = 0.0;
                    self.muffled = [0.0; 2];
                    self.dc_x_l = 0.0;
                    self.dc_y_l = 0.0;
                    self.dc_x_r = 0.0;
                    self.dc_y_r = 0.0;
                }
            }
        }
    }
}

impl Source for AcousticEngine {
    fn add(&mut self, out: &mut [f32]) {
        self.drain_commands();
        let duck_release = (-1.0 / (0.14 * self.rate)).exp();
        // Wet scale adapts to enclosure + surface reflectivity so outdoors stays clean
        // while hard indoor corridors bloom realistically.
        let (tgt_rev_wet, tgt_open_sky) = Self::target_mix(&self.room);

        for frame in out.as_chunks_mut::<2>().0 {
            self.cur_rev_wet += (tgt_rev_wet - self.cur_rev_wet) * 0.002;
            self.cur_open_sky += (tgt_open_sky - self.cur_open_sky) * 0.002;
            let mut dir_l = 0.0f32;
            let mut dir_r = 0.0f32;
            let mut early_in = 0.0f32;
            let mut rev_l = 0.0f32;
            let mut rev_r = 0.0f32;
            let mut out_l = 0.0f32;
            let mut out_r = 0.0f32;

            for v in &mut self.voices {
                if !v.active {
                    continue;
                }
                if v.wait > 0 {
                    v.wait -= 1;
                    continue;
                }
                let samples = self.bank.samples(v.clip);
                let idx = v.at as usize;
                let raw = if let Some(&s0) = samples.get(idx) {
                    let frac = (v.at - idx as f64) as f32;
                    let s1 = samples.get(idx + 1).copied().unwrap_or(0.0);
                    v.at += v.step;
                    s0 + (s1 - s0) * frac
                } else if v.tail > 0 {
                    v.tail -= 1;
                    0.0
                } else {
                    v.active = false;
                    continue;
                };
                if v.at >= samples.len() as f64 && v.tail == 0 {
                    v.active = false;
                }
                let shaped = if v.filter_active { v.lp.run(raw) } else { raw };
                let (dl, dr) = if v.itd_l == 0 && v.itd_r == 0 {
                    (shaped, shaped)
                } else {
                    if let Some(slot) = v.itd_buf.get_mut(v.itd_w) {
                        *slot = shaped;
                    }
                    let l = v
                        .itd_buf
                        .get(v.itd_w.wrapping_sub(v.itd_l) & ITD_MASK)
                        .copied()
                        .unwrap_or(shaped);
                    let r = v
                        .itd_buf
                        .get(v.itd_w.wrapping_sub(v.itd_r) & ITD_MASK)
                        .copied()
                        .unwrap_or(shaped);
                    v.itd_w = (v.itd_w + 1) & ITD_MASK;
                    (l, r)
                };
                let sl = dl * v.gain_l;
                let sr = dr * v.gain_r;
                dir_l += sl;
                dir_r += sr;
                if v.early_send > 0.0 {
                    early_in += shaped * v.mono_gain * v.early_send;
                }
                if v.reverb_send > 0.0 {
                    rev_l += sl * v.reverb_send;
                    rev_r += sr * v.reverb_send;
                    // Only high-SPL gunfire and blasts carry into distant outdoor slapback.
                    if v.reverb_send >= 0.70 {
                        out_l += sl;
                        out_r += sr;
                    }
                }
            }

            let [er_l, er_r] = self.early.process(early_in);
            let [slap_l, slap_r] = self.outdoor.process(out_l, out_r, self.cur_open_sky);
            let [fdn_l, fdn_r] = self.reverb.run([rev_l, rev_r]);

            self.duck_env *= duck_release;
            let duck_gain = 1.0 - 0.55 * self.duck_env;
            let [amb_l, amb_r] = self.ambience.sample(self.rate, duck_gain);

            // One low shelf for both causes, never cascaded. Keep at least
            // 28% of the dry path even at full loss so calls and mechanical
            // cues stay intelligible; pulse and ringing bypass this filter.
            let depth = 0.72 * self.ambience.cur_ring.max(self.ambience.cur_strain);
            let [wet_l, wet_r] = &mut self.muffled;
            let filter = |x: f32, wet: &mut f32| {
                *wet += 0.10 * (x - *wet);
                x + depth * (*wet - x)
            };
            let raw_l = filter(dir_l + er_l + slap_l + fdn_l * self.cur_rev_wet, wet_l) + amb_l;
            let raw_r = filter(dir_r + er_r + slap_r + fdn_r * self.cur_rev_wet, wet_r) + amb_r;
            // Zero-alloc master DC blocker (~7 Hz) prevents asymmetric Friedlander impulses
            // from biasing the soft limiter during dense firefights.
            let mix_l = raw_l - self.dc_x_l + 0.999 * self.dc_y_l;
            self.dc_x_l = raw_l;
            self.dc_y_l = mix_l;
            let mix_r = raw_r - self.dc_x_r + 0.999 * self.dc_y_r;
            self.dc_x_r = raw_r;
            self.dc_y_r = mix_r;

            // Anti-aliased soft peak limiter keeps point-blank firefights huge without digital clip.
            frame[0] += self.clip_l.run(mix_l);
            frame[1] += self.clip_r.run(mix_r);
        }
    }
}
