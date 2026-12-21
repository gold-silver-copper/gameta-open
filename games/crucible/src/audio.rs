//! Unified real-time audio hub sharing ONE `play::Out`:
//! 1. `gunfight-sound`: Friedlander muzzle blasts, supersonic N-waves, Woodworth
//!    ITD, 343 m/s propagation delay, mass-law wall low-pass, 8-ray room early
//!    reflections, 16-line Hadamard FDN reverb, ear-pro, tinnitus & heartbeat.
//! 2. `door::sfx::Engine`: physical 4-stroke waveguide piston engine driven live
//!    by `vehicles::Telemetry` (RPM, load, throttle, limiter cut, backfire pops).
//! 3. `RadioAndCrash`: zero-alloc procedural nocturnal car/shortwave radio (`dsp::filter::Svf`)
//!    + heavy masonry/steel wall-breach crash transient.

use door::sfx::{Engine, EngineKnobs, EngineNote};
use dsp::filter::Svf;
use gunfight_sim::World as CombatWorld;
use gunfight_sound::Sound as GunfightSound;
use play::{Knob, Out, SR, Sound as SoundHandle, Source};
use vehicles::Telemetry;

struct RadioAndCrash {
    radio_level: Knob,
    radio_muffle: Knob,
    crash_trigger: Knob,
    band: Svf,
    muffle_lp: Svf,
    phase: f32,
    bass_phase: f32,
    step_t: f32,
    crash_env: f32,
    crash_lp: f32,
    rng: u32,
}

impl RadioAndCrash {
    fn new(radio_level: Knob, radio_muffle: Knob, crash_trigger: Knob) -> Self {
        Self {
            radio_level,
            radio_muffle,
            crash_trigger,
            band: Svf::new(SR, 1_350.0, 1.4),
            muffle_lp: Svf::new(SR, 380.0, 0.7),
            phase: 0.0,
            bass_phase: 0.0,
            step_t: 0.0,
            crash_env: 0.0,
            crash_lp: 0.0,
            rng: 0x9182_7364,
        }
    }

    fn noise(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.rng >> 9) as f32 / 4_194_304.0) - 1.0
    }
}

impl Source for RadioAndCrash {
    fn add(&mut self, out: &mut [f32]) {
        let dt = 1.0 / SR;
        let r_lvl = self.radio_level.get().clamp(0.0, 1.0);
        let muffle = self.radio_muffle.get().clamp(0.0, 1.0);
        let trig = self.crash_trigger.take();
        if trig > 0.01 {
            self.crash_env = (self.crash_env + trig).min(1.5);
        }

        // Dark nocturnal minor-key synthwave/numbers-station car radio progression
        const NOTES: [f32; 8] = [110.0, 110.0, 130.81, 146.83, 164.81, 146.83, 130.81, 98.0];
        for [l, r] in out.as_chunks_mut::<2>().0 {
            let n = self.noise();
            let mut mix = 0.0f32;

            if r_lvl > 0.005 {
                self.step_t += dt * 2.15;
                let idx = (self.step_t as usize) & 7;
                let f0 = NOTES.get(idx).copied().unwrap_or(110.0);
                let frac = self.step_t.fract();
                let env = (-frac * 3.8).exp();
                self.bass_phase = (self.bass_phase + f0 * dt) % 1.0;
                self.phase = (self.phase + f0 * 2.003 * dt) % 1.0;
                let saw = (self.bass_phase * 2.0 - 1.0) * 0.45 * env;
                let chime = (self.phase * std::f32::consts::TAU).sin() * 0.25 * (-frac * 6.0).exp();
                let crackle = if n > 0.985 { n * 0.35 } else { n * 0.025 };
                let radio_bp = self.band.outputs(saw + chime + crackle).band;
                let muffled = self.muffle_lp.outputs(radio_bp).low;
                mix += (radio_bp * (1.0 - muffle) + muffled * muffle) * r_lvl * 0.22;
            }

            if self.crash_env > 0.002 {
                self.crash_env *= (-dt * 4.2).exp();
                self.crash_lp += (n - self.crash_lp) * 0.06;
                let crunch = (n * 0.5 + self.crash_lp * 1.4) * self.crash_env;
                mix += crunch.tanh() * 0.65;
            }

            *l += mix;
            *r += mix;
        }
    }
}

pub struct AudioHub {
    _out: Out,
    pub gunfight: GunfightSound,
    engine_knobs: EngineKnobs,
    radio_level: Knob,
    radio_muffle: Knob,
    crash_trigger: Knob,
    _engine_handle: SoundHandle,
    _radio_handle: SoundHandle,
}

impl AudioHub {
    pub fn start() -> Self {
        Self::on(Out::start())
    }

    pub fn on(out: Out) -> Self {
        let gunfight = GunfightSound::with_output(out.clone());
        let engine_knobs = EngineKnobs::default();
        let engine = Engine::new(engine_knobs.clone(), 1.25, 0x0c40_c1b1);
        let engine_handle = out.add(engine);

        let radio_level = Knob::new(0.45);
        let radio_muffle = Knob::new(0.0);
        let crash_trigger = Knob::new(0.0);
        let radio = RadioAndCrash::new(
            radio_level.clone(),
            radio_muffle.clone(),
            crash_trigger.clone(),
        );
        let radio_handle = out.add(radio);

        Self {
            _out: out,
            gunfight,
            engine_knobs,
            radio_level,
            radio_muffle,
            crash_trigger,
            _engine_handle: engine_handle,
            _radio_handle: radio_handle,
        }
    }

    pub fn step(
        &self,
        combat: &CombatWorld,
        tel: &Telemetry,
        dist_to_vehicle: f32,
        inside_vehicle: bool,
        radio_on: bool,
    ) {
        self.gunfight.hear(combat);

        let dist_gain = if inside_vehicle {
            0.55
        } else {
            (0.65 / (1.0 + dist_to_vehicle * 0.085)).clamp(0.0, 0.65)
        };
        let note = tel.running.then_some(EngineNote {
            revs: tel.rpm as f32,
            limit: tel.limit as f32,
            cylinders: tel.cylinders as f32,
            load: tel.load as f32,
            throttle: tel.opening as f32,
            cut: tel.cut,
        });
        self.engine_knobs.set(note, dist_gain);

        let r_gain = if !radio_on {
            0.0
        } else if inside_vehicle {
            0.75
        } else {
            (0.55 / (1.0 + dist_to_vehicle * 0.14)).clamp(0.0, 0.55)
        };
        self.radio_level.set(r_gain);
        self.radio_muffle
            .set(if inside_vehicle { 0.08 } else { 0.88 });
    }

    pub fn crash(&self, strength: f32) {
        self.crash_trigger.raise(strength.clamp(0.1, 1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_out_mixes_gunfight_engine_and_radio_without_panic() {
        let out = Out::manual();
        let hub = AudioHub::on(out.clone());
        hub.engine_knobs.set(
            Some(EngineNote {
                revs: 3200.0,
                limit: 6500.0,
                cylinders: 4.0,
                load: 0.6,
                throttle: 0.7,
                cut: false,
            }),
            0.5,
        );
        hub.crash(0.8);
        out.advance(4096);
    }
}
