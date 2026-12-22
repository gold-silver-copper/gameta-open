//! Physics-driven stereo avian aeroacoustics and species syrinx synthesis.
//!
//! Main-thread code pushes smoothed telemetry into [`Bus`] via lock-free knobs;
//! [`Synth`] runs exclusively on the audio callback with fixed state and zero
//! heap allocations, locks, or panics.

use crate::flight::{Bird, Kind, TUCK};
use crate::range::CLOUD_BASE;
use glam::Vec3;
use synth::play::Knob;
use std::f32::consts::TAU;

/// Per-species aeroacoustic parameters.
#[derive(Clone, Copy)]
struct Profile {
    band: f32,       // feather rush frequency scale
    velvet: f32,     // trailing-edge high-frequency damping (Barn Owl fringe)
    stiffness: f32,  // primary stiffness (banked-turn whirr & edge cut)
    whistle: f32,    // aeolian stoop / dive whistle prominence
    weight: f32,     // downstroke low-mid air-displacement weight
    chatter_hz: f32, // pre-stall vortex-shedding cadence (Hz)
}

impl Profile {
    const fn new(
        band: f32,
        velvet: f32,
        stiffness: f32,
        whistle: f32,
        weight: f32,
        chatter_hz: f32,
    ) -> Self {
        Self {
            band,
            velvet,
            stiffness,
            whistle,
            weight,
            chatter_hz,
        }
    }

    fn of(kind: Kind) -> Self {
        match kind {
            Kind::Hawk => Self::new(1.00, 0.00, 0.58, 0.22, 0.92, 19.0),
            Kind::Jay => Self::new(1.46, 0.00, 0.80, 0.06, 0.54, 28.0),
            Kind::Kite => Self::new(0.92, 0.08, 0.46, 0.16, 0.78, 16.5),
            Kind::Eagle => Self::new(0.72, 0.04, 0.74, 0.24, 1.32, 13.5),
            Kind::Falcon => Self::new(1.22, 0.00, 0.96, 0.98, 0.84, 24.0),
            Kind::Owl => Self::new(0.78, 0.88, 0.14, 0.00, 0.46, 15.0),
            Kind::Albatross => Self::new(0.58, 0.14, 0.66, 0.36, 1.35, 11.0),
        }
    }
}

fn kind_index(kind: Kind) -> u8 {
    match kind {
        Kind::Hawk => 0,
        Kind::Jay => 1,
        Kind::Kite => 2,
        Kind::Eagle => 3,
        Kind::Falcon => 4,
        Kind::Owl => 5,
        Kind::Albatross => 6,
    }
}

fn kind_from_u8(code: u8) -> Kind {
    match code {
        1 => Kind::Jay,
        2 => Kind::Kite,
        3 => Kind::Eagle,
        4 => Kind::Falcon,
        5 => Kind::Owl,
        6 => Kind::Albatross,
        _ => Kind::Hawk,
    }
}

/// Lock-free telemetry bus owned by `Mix`, read once per audio callback.
#[derive(Clone, Default)]
pub(super) struct Bus {
    species: Knob,
    wing_gust: [Knob; 2],   // [left, right] spanwise gust & flex-rate transients
    wing_stroke: [Knob; 2], // [downstroke displacement, upstroke feather parting]
    wing_stall: [Knob; 2],  // [left, right] per-wing pre-stall & separation chatter
    wing_load: [Knob; 2],   // [left, right] sustained load tension for tip whirr
    tuck_dive: Knob,        // tucked high-speed streamline & stoop whistle drive
    brake: Knob,            // airbrake / flare turbulent drag roar
    slip: Knob,             // signed sideslip crossflow shear (-left .. +right)
    ground: Knob,           // ground-effect air cushion proximity
    thermal: Knob,          // vertical air shear (+updraft / -sink)
    altitude: Knob,         // normalized elevation toward cloud base (0..1)
    touchdown: Knob,        // packed onset: surface_code (1..3) + impact (0..0.95)
}

impl Bus {
    pub(super) fn landing(&self, before: Bird, after: Bird, wet: bool) {
        let surface = if after.perch.is_some() {
            1.
        } else if wet {
            2.
        } else {
            3.
        };
        let energy = before.v.length() / before.kind.trim();
        self.touchdown
            .raise(surface + 0.35 + 0.55 * energy.clamp(0., 1.));
    }
    /// Update flight aeroacoustic telemetry from the current `Bird` state.
    pub(super) fn set(&self, b: Bird, running: bool) {
        self.species.set(f32::from(kind_index(b.kind)));
        self.altitude
            .set(((b.pos.y - 120.) / (CLOUD_BASE - 120.)).clamp(0., 1.));

        if !running || b.walking {
            for pair in [
                &self.wing_gust,
                &self.wing_stroke,
                &self.wing_stall,
                &self.wing_load,
            ] {
                for k in pair {
                    k.set(0.);
                }
            }
            for k in [&self.tuck_dive, &self.brake, &self.slip, &self.ground] {
                k.set(0.);
            }
            return;
        }

        let ratio = (b.speed / b.kind.trim()).clamp(0., 6.);
        let open = (1. - b.fold).clamp(0., 1.);
        let flow = (ratio / 0.45).clamp(0., 1.) * open;
        let quiet = b.kind.quiet();

        // Spanwise gusts (`span_gust > 0` lifts right wing, driving `flex.y` negative)
        // plus wing flex acceleration (`flex_rate.x ± flex_rate.y`).
        let span_gust = if b.span_gust.is_finite() {
            b.span_gust.clamp(-0.4, 0.4)
        } else {
            0.
        };
        let rate_l = (b.flex_rate.x + b.flex_rate.y).max(0.);
        let rate_r = (b.flex_rate.x - b.flex_rate.y).max(0.);
        let [gl, gr] = &self.wing_gust;
        gl.set(((((-span_gust).max(0.) * 2.1 + rate_l * 0.42) * flow) * quiet).clamp(0., 1.2));
        gr.set((((span_gust.max(0.) * 2.1 + rate_r * 0.42) * flow) * quiet).clamp(0., 1.2));

        // Asymmetric flapping biomechanics: heavy downstroke vs crisp upstroke recovery.
        let stroke_open = 0.35 + 0.65 * open;
        let [down_k, up_k] = &self.wing_stroke;
        down_k.set((b.effort * (-b.phase.cos()).max(0.).powf(1.6) * stroke_open).clamp(0., 1.));
        up_k.set((b.effort * b.phase.cos().max(0.).powi(2) * stroke_open * quiet).clamp(0., 1.));

        // Per-wing pre-stall vortex chatter: the more loaded wing speaks first.
        let margin = ((1.14 - ratio) / 0.48).clamp(0., 1.);
        let bend_l = (b.flex.x + b.flex.y).max(0.);
        let bend_r = (b.flex.x - b.flex.y).max(0.);
        let stall_for = |bend: f32| {
            let load = (bend / 0.11).clamp(0., 1.25);
            let pre = 0.78 * margin * load * (1. - b.effort);
            flow * if b.stalled {
                (0.72 + 0.28 * load).min(1.1)
            } else {
                pre.min(0.9)
            }
        };
        let [sl, sr] = &self.wing_stall;
        sl.set(stall_for(bend_l));
        sr.set(stall_for(bend_r));

        // Sustained high-G pull / steep bank tension per wing.
        let load_for = |bend: f32| {
            let excess = ((bend - 0.11) / 0.18).clamp(0., 1.);
            (excess * (ratio / 1.1).clamp(0., 1.4) * open * quiet).clamp(0., 1.)
        };
        let [ll, lr] = &self.wing_load;
        ll.set(load_for(bend_l));
        lr.set(load_for(bend_r));

        let tuck_norm = (b.fold / TUCK).clamp(0., 1.);
        let fast = ((ratio - 1.05) / 1.9).clamp(0., 1.35);
        self.tuck_dive
            .set((tuck_norm * fast + 0.22 * ((ratio - 1.65) / 1.8).clamp(0., 1.)).clamp(0., 1.4));
        self.brake
            .set((b.brake * (ratio / 0.55).clamp(0., 1.35) * quiet).clamp(0., 1.3));
        self.slip
            .set((b.slip / 0.50).clamp(-1., 1.) * (ratio / 0.65).clamp(0., 1.2));

        let gnd = if b.ground.is_finite() {
            b.ground.clamp(0., 1.)
        } else {
            0.
        };
        self.ground
            .set((gnd * (ratio / 0.50).clamp(0., 1.15) * stroke_open).clamp(0., 1.));
    }

    /// Update ambient vertical-air / thermal shear from the world wind vector.
    pub(super) fn air(&self, wind: Vec3) {
        let up = if wind.y.is_finite() {
            (wind.y / 4.2).clamp(-1., 1.)
        } else {
            0.
        };
        self.thermal.set(up);
    }

    fn snapshot(&self) -> Frame {
        Frame {
            kind: self.species.get().round().clamp(0., 6.) as u8,
            wing_gust: self.wing_gust.each_ref().map(Knob::get),
            wing_stroke: self.wing_stroke.each_ref().map(Knob::get),
            wing_stall: self.wing_stall.each_ref().map(Knob::get),
            wing_load: self.wing_load.each_ref().map(Knob::get),
            tuck_dive: self.tuck_dive.get(),
            brake: self.brake.get(),
            slip: self.slip.get(),
            ground: self.ground.get(),
            thermal: self.thermal.get(),
            altitude: self.altitude.get(),
            touchdown: self.touchdown.take(),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Frame {
    kind: u8,
    wing_gust: [f32; 2],
    wing_stroke: [f32; 2],
    wing_stall: [f32; 2],
    wing_load: [f32; 2],
    tuck_dive: f32,
    brake: f32,
    slip: f32,
    ground: f32,
    thermal: f32,
    altitude: f32,
    touchdown: f32,
}

/// Damped 2-pole state-variable bandpass filter with unity resonant peak.
#[derive(Default, Clone, Copy)]
struct Svf {
    lp: f32,
    bp: f32,
}

impl Svf {
    fn band(&mut self, x: f32, hz: f32, damp: f32) -> f32 {
        let f = (TAU * hz / synth::play::SR).clamp(0.002, 0.72);
        let q = damp.clamp(0.18, 2.0);
        let hp = x - self.lp - q * self.bp;
        self.bp = (self.bp + f * hp).clamp(-4., 4.);
        self.lp = (self.lp + f * self.bp).clamp(-4., 4.);
        self.bp * q
    }
}

/// First-order all-pass filter: unity magnitude at every frequency, phase-shifted
/// above ~300 Hz for natural head-scale stereo decorrelation without energy drift.
#[derive(Default, Clone, Copy)]
struct Allpass {
    z: f32,
}

impl Allpass {
    fn tick(&mut self, x: f32, a: f32) -> f32 {
        let y = -a * x + self.z;
        self.z = x + a * y;
        y
    }
}

/// Stereo-decorrelated slipstream, dive whistle, ground cushion, and thermal air.
#[derive(Default)]
struct Slipstream {
    wind: f32,
    tuck: f32,
    ground: f32,
    thermal: f32,
    altitude: f32,
    slip: f32,
    lo: f32,
    mid: f32,
    hi: f32,
    eddy_phase: f32,
    whistle_a: Svf,
    whistle_b: Svf,
    ap_l: Allpass,
    ap_r: Allpass,
}

impl Slipstream {
    fn sample(
        &mut self,
        noise: f32,
        speed: f32,
        w_pan: f32,
        prof: Profile,
        frame: Frame,
    ) -> (f32, f32, f32) {
        self.wind += 0.001 * (speed - self.wind);
        self.tuck += 0.002 * (frame.tuck_dive - self.tuck);
        self.ground += 0.002 * (frame.ground - self.ground);
        self.thermal += 0.0008 * (frame.thermal - self.thermal);
        self.altitude += 0.0005 * (frame.altitude - self.altitude);
        self.slip += 0.002 * (frame.slip - self.slip);

        if self.wind < 0.00001 && self.tuck < 0.00001 {
            (self.lo, self.mid, self.hi) = (0., 0., 0.);
            return (0., 0., 0.);
        }

        // 3-band Strouhal-scaled slipstream: warm sub-buffet, rising mid rush, crisp shear.
        self.lo += (0.024 + 0.036 * self.wind).clamp(0.01, 0.14) * (noise - self.lo);
        self.mid +=
            (0.085 + 0.24 * self.wind + 0.09 * self.tuck).clamp(0.05, 0.55) * (noise - self.mid);
        self.hi += (0.38 + 0.34 * self.wind).clamp(0.25, 0.85) * (noise - self.hi);
        let (low_band, mid_band, high_band) = (self.lo, self.mid - self.lo, self.hi - self.mid);

        let air_density = 1. - 0.26 * self.altitude;
        let cushion = 1. + 0.42 * self.ground;
        let velvet_cut = 1. - 0.65 * prof.velvet;
        let shear = (0.14
            + 0.34 * self.wind
            + 0.48 * self.tuck
            + 0.14 * self.altitude
            + 0.24 * self.slip.abs())
            * velvet_cut;
        let mut mono = self.wind
            * (0.58 * air_density * cushion * low_band
                + (0.20 + 0.24 * self.wind + 0.14 * self.ground) * mid_band
                + shear * 0.28 * high_band);

        // Thermal updraft shimmer: buoyant slow eddy modulation in rising air.
        let lift = self.thermal.max(0.);
        if lift > 0.02 {
            self.eddy_phase = (self.eddy_phase + (2.3 + 1.8 * lift) / synth::play::SR).fract();
            let swell = 0.65 + 0.35 * (TAU * self.eddy_phase).sin();
            mono += 0.085 * self.wind * lift * swell * (0.65 * mid_band + 0.35 * high_band);
        }

        // Aeolian stoop / dive whistle (prominent on tucked Falcon dives).
        let whistle_drive =
            (self.tuck * prof.whistle + 0.18 * self.slip.abs() * prof.stiffness) * self.wind;
        let mut whistle_out = 0.;
        if whistle_drive > 0.004 {
            let base_hz = (510. + 1320. * self.wind * self.wind) * (0.75 + 0.25 * prof.band);
            let primary = self.whistle_a.band(noise, base_hz, 0.22);
            let harmonic = if self.tuck > 0.35 && self.wind > 0.55 {
                let over = ((self.tuck - 0.35) / 0.65).clamp(0., 1.);
                self.whistle_b
                    .band(noise, (base_hz * 1.97).min(5600.), 0.26)
                    * 0.55
                    * over
            } else {
                0.
            };
            whistle_out = whistle_drive * (0.34 * primary + 0.24 * harmonic);
            mono += whistle_out;
        }

        // Unity-magnitude phase decorrelation preserves exact equal-power pan laws.
        let u_l = self.ap_l.tick(mono, 0.52);
        let u_r = self.ap_r.tick(mono, -0.34);
        let pan = w_pan.clamp(-1., 1.);
        let side = 0.4 * pan;
        (
            u_l * (1. - side).sqrt(),
            u_r * (1. + side).sqrt(),
            whistle_out,
        )
    }
}

#[derive(Clone, Copy)]
struct WingDrive {
    gust: f32,
    stall: f32,
    load: f32,
    down: f32,
    up: f32,
    brake: f32,
    detune: f32,
}

/// Independent physical model for one wing (left or right).
#[derive(Default)]
struct WingVoice {
    gain: f32,
    gust: f32,
    stall: f32,
    load: f32,
    down: f32,
    up: f32,
    brake: f32,
    thump: f32,
    broad: f32,
    low: f32,
    edge: f32,
    chatter_phase: f32,
    whirr: Svf,
}

impl WingVoice {
    fn sample(
        &mut self,
        noise: f32,
        base_gain: f32,
        size: f32,
        shared_flutter: f32,
        prof: Profile,
        drive: WingDrive,
    ) -> f32 {
        self.gain += 0.003 * (base_gain - self.gain);
        self.gust += 0.008 * (drive.gust - self.gust);
        self.stall += 0.002 * (drive.stall - self.stall);
        self.load += 0.002 * (drive.load - self.load);
        self.down += 0.005 * (drive.down - self.down);
        self.up += 0.005 * (drive.up - self.up);
        self.brake += 0.003 * (drive.brake - self.brake);

        if self.gain + self.gust + self.stall + self.down + self.up + self.brake + shared_flutter
            < 0.00001
        {
            return 0.;
        }

        let band_scale = (size * prof.band).clamp(0.55, 1.85);
        let velvet_damp = 1. - 0.82 * prof.velvet;
        self.thump += (0.016 * size).clamp(0.008, 0.04) * (noise - self.thump);
        self.broad += (0.20 * band_scale * (0.55 + 0.45 * velvet_damp)).clamp(0.06, 0.48)
            * (noise - self.broad);
        self.low += (0.042 * band_scale).clamp(0.02, 0.14) * (self.broad - self.low);
        self.edge += (0.52 * (0.40 + 0.60 * velvet_damp)).clamp(0.15, 0.72) * (noise - self.edge);
        let body_band = self.broad - self.low;
        let crisp_band = (self.edge - self.broad) * velvet_damp;

        let mut out = body_band * self.gain;
        if self.down > 0.001 || self.up > 0.001 {
            out += self.down
                * (0.68 * prof.weight * self.thump + 0.32 * body_band * (1. - 0.55 * prof.velvet))
                + self.up * (0.22 * body_band + 0.18 * crisp_band);
        }
        if self.gust > 0.002 {
            out += self.gust * (0.34 * self.thump + 0.58 * body_band + 0.16 * crisp_band);
        }
        if self.brake > 0.002 {
            out += self.brake * (0.28 * self.thump + 0.44 * body_band + 0.22 * crisp_band);
        }

        let flutter = shared_flutter.max(self.stall);
        if flutter > 0.001 {
            let rate = prof.chatter_hz * drive.detune * (0.78 + 0.42 * flutter + 0.15 * body_band);
            self.chatter_phase = (self.chatter_phase + rate / synth::play::SR).fract();
            let pulse = 0.48 + 0.52 * (TAU * self.chatter_phase).sin().max(0.).powf(0.75);
            out += flutter
                * (0.44 * self.low * (0.65 + 0.55 * pulse) + (0.055 + 0.085 * pulse) * crisp_band);
        }
        if self.load > 0.01 && prof.stiffness > 0.25 {
            let whirr = self
                .whirr
                .band(noise, (440. + 520. * self.load) * band_scale, 0.34);
            out += self.load * prof.stiffness * 0.19 * whirr;
        }
        out
    }
}

/// Tactile landing wing-fold rustle and surface-aware touchdown catch.
#[derive(Default)]
struct Touchdown {
    env: f32,
    surface: u8, // 1 = perch bough, 2 = water pat, 3 = earth/rock
    impact: f32,
    phase: f32,
    lp: f32,
    res: Svf,
}

impl Touchdown {
    fn trigger(&mut self, packed: f32) {
        if packed < 1.0 {
            return;
        }
        self.surface = (packed.floor() as u8).clamp(1, 3);
        self.impact = (packed - packed.floor()).clamp(0.15, 0.95);
        (self.env, self.phase) = (1.0, 0.0);
    }

    fn sample(&mut self, a_noise: f32, b_noise: f32, prof: Profile) -> (f32, f32) {
        if self.env <= 0.0001 {
            self.env = 0.;
            return (0., 0.);
        }
        self.env = (self.env - 6.2 / synth::play::SR).max(0.);
        let t = 1. - self.env;
        let hit = (1. - (t * 6.5).min(1.)).powi(2);
        let fold = (t * 14.).min(1.) * self.env * self.env * (1. - 0.65 * prof.velvet);
        self.lp += 0.14 * (a_noise - self.lp);

        let catch = match self.surface {
            1 => hit * (0.58 * self.res.band(a_noise, 275. + 90. * hit, 0.28) + 0.14 * a_noise),
            2 => {
                hit * (0.45 * self.res.band(a_noise, 680. + 740. * t, 0.42)
                    + 0.24 * (a_noise - self.lp))
            }
            _ => {
                self.phase = (self.phase + (92. + 68. * hit) / synth::play::SR).fract();
                hit * (0.42 * (TAU * self.phase).sin() + 0.22 * self.lp)
            }
        };
        let gain = 0.088 * self.impact;
        let rl = fold * 0.24 * (a_noise - self.lp);
        let rr = fold * 0.24 * (b_noise - self.lp);
        (gain * (catch + rl), gain * (catch + rr))
    }
}

/// Seven-species physical syrinx synthesizer (FM dual-membrane + formant tract).
#[derive(Default)]
struct Syrinx {
    pending: Option<(u8, f32)>,
    gain: f32,
    kind: u8,
    voice: f32,
    pitch: f32,
    phase: f32,
    mod_phase: f32,
    formant: Svf,
    formant_hi: Svf,
}

impl Syrinx {
    fn trigger(&mut self, kind: Kind, call_level: f32, size: f32) {
        let actual = if call_level < 0.75 { Kind::Owl } else { kind };
        let kind = kind_index(actual);
        let pitch = size.sqrt().clamp(0.75, 1.35);
        if self.voice > 0. {
            self.pending = Some((kind, pitch));
        } else {
            self.start(kind, pitch);
        }
    }

    fn start(&mut self, kind: u8, pitch: f32) {
        // Clear both resonators and oscillator phases only at silence.
        *self = Self {
            kind,
            pitch,
            voice: 1.,
            gain: 1.,
            ..Self::default()
        };
    }

    fn envelope(&self) -> f32 {
        self.gain * self.voice * (1. - self.voice)
    }

    fn step(&mut self, hz: f32) -> f32 {
        self.phase = (self.phase + hz / synth::play::SR).fract();
        TAU * self.phase
    }

    fn sample(&mut self, noise: f32, breath: f32) -> f32 {
        if self.voice <= 0. {
            return 0.;
        }
        let (v, u) = (self.voice, 1. - self.voice);
        let (raw, decay) = match kind_from_u8(self.kind) {
            Kind::Owl => {
                let p = self.step(1040. + 520. * v + 150. * noise);
                let f1 = self.formant.band(breath, 1520. + 240. * v, 0.36);
                let f2 = self.formant_hi.band(breath, 2860. + 320. * v, 0.42);
                let rasp = 0.76 + 0.24 * (TAU * 36. * u).sin();
                (0.46 * rasp * (f1 + 0.55 * f2) + 0.13 * p.sin(), 1.20)
            }
            Kind::Hawk => {
                let p = self.step((1120. + 780. * v * v + 52. * (v * 68.).sin()) * self.pitch);
                self.mod_phase = (self.mod_phase + 54. / synth::play::SR).fract();
                let src = 0.58 * (p + 0.42 * (TAU * self.mod_phase).sin()).sin()
                    + 0.28 * (2. * p).sin()
                    + 0.14 * (3. * p).sin()
                    + 0.16 * breath;
                let bp = self.formant.band(src, 1680. + 420. * v, 0.55);
                (0.28 * src + 0.42 * bp, 1.45)
            }
            Kind::Eagle => {
                let syl = (3. * u).fract();
                let env = (syl * 11.).min(1.) * (1. - syl * syl);
                let p = self.step((1950. + 640. * (1. - syl) - 210. * u) * self.pitch);
                let src = 0.74 * p.sin() + 0.22 * (2. * p).sin() + 0.06 * breath;
                let bp = self.formant.band(src, 2400., 0.60);
                (0.42 * env * (0.60 * src + 0.40 * bp), 1.55)
            }
            Kind::Falcon => {
                let syl = (3.4 * u).fract();
                let env = (syl * 16.).min(1.) * (1. - syl).powi(2);
                let p = self.step((960. + 620. * (1. - syl).powi(2) + 45. * noise) * self.pitch);
                let src = 0.46 * p.sin() + 0.34 * (2. * p).sin() + 0.20 * (3. * p).sin();
                let bp = self.formant.band(src + 0.18 * breath, 1850., 0.44);
                (0.54 * env * (0.48 * src + 0.52 * bp), 1.85)
            }
            Kind::Kite => {
                let contour = if u < 0.38 {
                    2180. - 360. * (u / 0.38)
                } else {
                    1960. - 640. * ((u - 0.38) / 0.62)
                };
                let p = self.step((contour + 58. * (TAU * 13.5 * u).sin()) * self.pitch);
                (
                    0.36 * (0.78 * p.sin() + 0.18 * (2. * p).sin() + 0.05 * breath),
                    1.35,
                )
            }
            Kind::Jay => {
                let p = self.step((430. + 175. * v + 32. * (v * 95.).sin()) * self.pitch);
                let grit = 0.62 + 0.38 * (TAU * 72. * u).sin();
                let src = 0.34 * p.sin()
                    + 0.30 * (2. * p).sin()
                    + 0.22 * (3. * p).sin()
                    + 0.14 * (5. * p).sin()
                    + 0.22 * breath;
                let bp = self.formant.band(src, 1180. + 240. * v, 0.42);
                (0.48 * grit * (0.32 * src + 0.68 * bp), 2.15)
            }
            Kind::Albatross => {
                let clack = if u < 0.09 {
                    let c = 1. - u / 0.09;
                    0.75 * c * c * self.formant_hi.band(noise, 1480., 0.24)
                } else {
                    0.
                };
                let p = self.step((195. + 92. * v + 11. * (TAU * 9. * u).sin()) * self.pitch);
                let src = 0.50 * p.sin() + 0.34 * (2. * p).sin() + 0.16 * (3. * p).sin();
                let bp = self
                    .formant
                    .band(src + 0.12 * breath, 460. + 120. * v, 0.48);
                (clack + 0.46 * (0.42 * src + 0.58 * bp), 1.15)
            }
        };
        let env = self.envelope();
        self.voice = (self.voice - decay / synth::play::SR).max(0.);
        if let Some((kind, pitch)) = self.pending {
            self.gain = (self.gain - 280. / synth::play::SR).max(0.);
            if self.gain == 0. || self.voice == 0. {
                self.start(kind, pitch);
            }
        }
        raw * env
    }
}

#[cfg(test)]
#[test]
fn interrupted_call_releases_before_a_clean_species_change() {
    let mut call = Syrinx::default();
    call.trigger(Kind::Owl, 1., 1.);
    call.voice = 0.5;
    call.sample(0., 1.);
    call.trigger(Kind::Hawk, 1., 1.);
    assert!(call.envelope() > 0.24);
    for _ in 0..(0.004 * synth::play::SR) as usize {
        call.sample(0., 1.);
        if call.pending.is_none() {
            break;
        }
    }
    assert_eq!(call.kind, kind_index(Kind::Hawk));
    assert!(call.envelope() < 0.001);
    for filter in [call.formant, call.formant_hi] {
        assert!(filter.lp.abs() + filter.bp.abs() < 1e-6);
    }
}

/// Per-sample output of the player's body aeroacoustics and syrinx.
pub(super) struct BodyOut {
    pub(super) wind: (f32, f32),
    pub(super) left_wing: f32,
    pub(super) right_wing: f32,
    pub(super) call: f32,
    pub(super) touch: (f32, f32),
    pub(super) echo_send: f32,
}

/// Complete real-time body aeroacoustics & syrinx synth owned by `Air`.
#[derive(Default)]
pub(super) struct Synth {
    frame: Frame,
    slipstream: Slipstream,
    wings: [WingVoice; 2],
    syrinx: Syrinx,
    touchdown: Touchdown,
    flutter: f32,
}

impl Synth {
    /// Refresh control snapshot once per audio buffer.
    pub(super) fn begin_buffer(&mut self, bus: &Bus, call: f32, size: f32, paused: bool) {
        let frame = bus.snapshot();
        self.frame = frame;
        if !paused {
            if call > 0. {
                self.syrinx.trigger(kind_from_u8(frame.kind), call, size);
            }
            if frame.touchdown >= 1.0 {
                self.touchdown.trigger(frame.touchdown);
            }
        }
    }

    /// Current syrinx envelope in [0, 0.25], including retrigger release.
    pub(super) fn voice_env(&self) -> f32 {
        self.syrinx.envelope()
    }

    /// Synthesize one sample of slipstream, separated wings, call, and touchdown.
    pub(super) fn sample(
        &mut self,
        noise: [f32; 3],
        base: [f32; 4], // [wind_speed, left_feather, right_feather, shared_flutter]
        size: f32,
        w_pan: f32,
    ) -> BodyOut {
        let [x, a_noise, b_noise] = noise;
        let [speed, left, right, flutter] = base;
        let frame = self.frame;
        let prof = Profile::of(kind_from_u8(frame.kind));

        self.flutter += 0.001 * (flutter - self.flutter);
        let (wl, wr, whistle) = self.slipstream.sample(x, speed, w_pan, prof, frame);
        let call = self.syrinx.sample(a_noise, x - self.slipstream.lo);

        let [wing_l, wing_r] = &mut self.wings;
        let [gust_l, gust_r] = frame.wing_gust;
        let [down, up] = frame.wing_stroke;
        let [stall_l, stall_r] = frame.wing_stall;
        let [load_l, load_r] = frame.wing_load;
        let a = wing_l.sample(
            a_noise,
            left,
            size,
            self.flutter,
            prof,
            WingDrive {
                gust: gust_l,
                stall: stall_l,
                load: load_l,
                down,
                up,
                brake: frame.brake,
                detune: 1.0,
            },
        );
        let b = wing_r.sample(
            b_noise,
            right,
            size,
            self.flutter,
            prof,
            WingDrive {
                gust: gust_r,
                stall: stall_r,
                load: load_r,
                down,
                up,
                brake: frame.brake,
                detune: 1.13,
            },
        );
        let touch = self.touchdown.sample(a_noise, b_noise, prof);
        BodyOut {
            wind: (wl, wr),
            left_wing: a,
            right_wing: b,
            call,
            touch,
            echo_send: call + 0.55 * (a + b) + 0.45 * whistle,
        }
    }
}
