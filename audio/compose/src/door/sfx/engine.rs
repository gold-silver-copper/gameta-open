//! A piston engine as a physical model. A four-stroke cylinder fires once
//! every two turns of the crank. Each firing ends with the exhaust valve
//! opening on hot gas, a pressure pulse that runs up and down the header (a
//! delay line with the open end's negative reflection), through the muffler
//! (resonance and roll-off); what is heard is the rate of change of the
//! flow leaving the tail pipe. The rest of the cycle draws air through the
//! airbox, which honks at full throttle. So the bark, the idle rhythm and
//! how they change with revs come from the engine's phase, not from a
//! table. Shut off and holding back, unburnt mixture now and then pops in
//! the pipe.

use crate::door::sfx::BLOCK;
use dsp::filter::Svf;
use synth::play::{Knob, SR, Source};
use seed::Rng;
use std::f32::consts::PI;

/// Share of a cycle the blowdown takes to peak, and when the valves move.
const BLOWDOWN: f32 = 0.035;
const EXHAUST_SHUTS: f32 = 0.26;
const INTAKE_OPENS: f32 = 0.27;
const INTAKE_SHUTS: f32 = 0.57;
/// The speed of sound in the exhaust gas, cool to hot (m/s).
const GAS_SOUND: (f32, f32) = (470.0, 560.0);
const PIPE_REFLECTION: f32 = -0.72;
/// Room for the longest round trip in the pipe (a power of two, in samples).
const PIPE_SAMPLES: usize = 2048;
/// Under these revs the engine does not fire (it is stalling or stopped).
const FIRES_ABOVE: f32 = 700.0;
/// The header the body's resonance is tuned for (m): a shorter pipe rings
/// higher.
const BODY_PIPE: f32 = 1.15;

/// What an engine is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EngineNote {
    pub revs: f32,
    /// The limiter, rpm.
    pub limit: f32,
    pub cylinders: f32,
    /// Share of peak torque, negative when holding back.
    pub load: f32,
    pub throttle: f32,
    /// The ignition is cut (at the limiter, or for a shift).
    pub cut: bool,
}

/// One engine's knobs, shared with the sound card's thread.
#[derive(Clone, Debug, Default)]
pub struct EngineKnobs {
    running: Knob,
    revs: Knob,
    limit: Knob,
    cylinders: Knob,
    load: Knob,
    throttle: Knob,
    cut: Knob,
    /// How loud it is heard (its distance, the game's volume), 0 to 1.
    level: Knob,
}

impl EngineKnobs {
    /// The engine is `note`, heard at `level` (0 to 1); None is stopped.
    pub fn set(&self, note: Option<EngineNote>, level: f32) {
        let e = note.unwrap_or_default();
        self.running.set(if note.is_some() { 1.0 } else { 0.0 });
        self.revs.set(e.revs);
        self.limit.set(e.limit);
        self.cylinders.set(e.cylinders);
        self.load.set(e.load);
        self.throttle.set(e.throttle);
        self.cut.set(if e.cut { 1.0 } else { 0.0 });
        self.level.set(level);
    }
}

/// An engine as a source (the same in both ears): [`EngineKnobs`] steer it.
pub struct Engine {
    knobs: EngineKnobs,
    dice: Rng,
    at: usize,
    pipe_length: f32,
    revs: f32,
    target_revs: f32,
    limit: f32,
    cylinders: f32,
    running: bool,
    load: f32,
    target_load: f32,
    throttle: f32,
    target_throttle: f32,
    cut: bool,
    level: f32,
    cycle: f32,
    burn: f32,
    pipe: Vec<f32>,
    write: usize,
    pipe_loss: f32,
    muffler: Svf,
    body: Svf,
    was_flow: f32,
    dc: f32,
    airbox: Svf,
}

/// Brings `value` toward `target` as one pole of `seconds` would over `dt`.
fn glide(value: &mut f32, target: f32, seconds: f32, dt: f32) {
    *value += (target - *value) * (dt / seconds).min(1.0);
}

/// The body's and the airbox's resonance: the band at a peak gain of one.
fn ring(f: &mut Svf, q: f32, x: f32) -> f32 {
    f.outputs(x).band / q
}

const BODY_Q: f32 = 1.6;
const AIRBOX_Q: f32 = 4.0;

impl Engine {
    /// An engine whose header and pipe is `pipe_length` metres, its dice
    /// seeded `seed`.
    pub fn new(knobs: EngineKnobs, pipe_length: f32, seed: u64) -> Engine {
        let pipe_length = pipe_length.clamp(0.1, 4.0);
        Engine {
            knobs,
            dice: Rng::new(seed),
            at: 0,
            pipe_length,
            revs: 0.0,
            target_revs: 0.0,
            limit: 1.0,
            cylinders: 1.0,
            running: false,
            load: 0.0,
            target_load: 0.0,
            throttle: 0.0,
            target_throttle: 0.0,
            cut: false,
            level: 1.0,
            cycle: 0.0,
            burn: 0.0,
            pipe: vec![0.0; PIPE_SAMPLES],
            write: 0,
            pipe_loss: 0.0,
            muffler: Svf::new(SR, 3_400.0, 0.7),
            body: Svf::new(SR, 210.0 * BODY_PIPE / pipe_length, BODY_Q),
            was_flow: 0.0,
            dc: 0.0,
            airbox: Svf::new(SR, 135.0, AIRBOX_Q),
        }
    }

    /// The knobs, read once a block.
    fn block(&mut self) {
        let k = &self.knobs;
        let dt = BLOCK as f32 / SR;
        self.running = k.running.get() != 0.0;
        self.limit = k.limit.get().max(1.0);
        self.cylinders = k.cylinders.get().clamp(1.0, 12.0);
        self.target_revs = k.revs.get().clamp(0.0, 2.0 * self.limit);
        self.target_load = k.load.get().clamp(-1.0, 1.0);
        self.target_throttle = k.throttle.get().clamp(0.0, 1.0);
        self.cut = k.cut.get() != 0.0;
        glide(&mut self.level, k.level.get().clamp(0.0, 1.0), 0.05, dt);
    }

    fn next_burn(&mut self, turning: f32) {
        if !self.running || self.revs < FIRES_ABOVE || self.cut {
            self.burn = 0.0;
            return;
        }
        if self.load < -0.01 {
            // Shut off and holding back: now and then unburnt mixture pops in the pipe.
            self.burn = if self.dice.unit() < 0.07 { 0.6 } else { 0.05 };
            return;
        }
        let rough = 0.34 * (1.0 - turning) + 0.05;
        self.burn =
            (0.24 + 0.76 * self.load.max(0.0).powf(0.8)) * (1.0 + rough * self.dice.bipolar());
    }

    /// The next sample.
    pub fn sample(&mut self) -> f32 {
        if self.at == 0 {
            self.block();
        }
        self.at = (self.at + 1) % BLOCK;
        let dt = 1.0 / SR;
        let target = if self.running { self.target_revs } else { 0.0 };
        let settle = if self.running && self.revs > target * 0.6 {
            0.03
        } else {
            0.22
        };
        glide(&mut self.revs, target, settle, dt);
        glide(&mut self.load, self.target_load, 0.02, dt);
        glide(&mut self.throttle, self.target_throttle, 0.03, dt);
        if !self.running && self.revs < 1.0 {
            self.revs = 0.0;
            return 0.0;
        }
        let turning = (self.revs / self.limit).clamp(0.0, 1.0);
        self.cycle += self.revs / 120.0 * self.cylinders * dt;
        if self.cycle >= 1.0 {
            // Whole cycles passed within one sample only at absurd revs; keep the phase.
            self.cycle = self.cycle.fract();
            self.next_burn(turning);
        }
        let c = self.cycle;
        let exhaust = if c < EXHAUST_SHUTS {
            let x = c / BLOWDOWN;
            self.burn * (x * (1.0 - x).exp() + 0.12 * (c / EXHAUST_SHUTS * PI).sin())
        } else {
            0.0
        };
        let heat = self.load.max(0.0);
        let sound = GAS_SOUND.0 + (GAS_SOUND.1 - GAS_SOUND.0) * heat;
        let delay = (2.0 * self.pipe_length / sound / dt).clamp(1.0, PIPE_SAMPLES as f32 - 2.0);
        let whole = delay as usize;
        let part = delay - whole as f32;
        let mask = PIPE_SAMPLES - 1;
        let back = |pipe: &[f32], by: usize| {
            pipe.get(self.write.wrapping_sub(by) & mask)
                .copied()
                .unwrap_or(0.0)
        };
        let returned = back(&self.pipe, whole) * (1.0 - part) + back(&self.pipe, whole + 1) * part;
        glide(&mut self.pipe_loss, returned, 0.00006, dt);
        let flow = exhaust + PIPE_REFLECTION * self.pipe_loss;
        if let Some(slot) = self.pipe.get_mut(self.write) {
            *slot = flow;
        }
        self.write = (self.write + 1) & mask;
        let muffled = self.muffler.outputs(flow).low;
        let tail = muffled + 0.8 * ring(&mut self.body, BODY_Q, muffled);
        glide(&mut self.dc, tail, 0.03, dt);
        let moving = tail - self.dc;
        // The air hears the flow's rate of change; scaled for the rate so it
        // sounds the same at any output rate.
        let radiated = (moving - self.was_flow) * 19.0 * (dt * 48_000.0).recip() + moving * 0.4;
        self.was_flow = moving;
        let open = (c - INTAKE_OPENS) / (INTAKE_SHUTS - INTAKE_OPENS);
        let flow_in = if (0.0..1.0).contains(&open) {
            (open * PI).sin().powi(2)
        } else {
            0.0
        };
        let intake = 0.35
            * ring(
                &mut self.airbox,
                AIRBOX_Q,
                flow_in * self.throttle * (0.25 + 0.75 * turning),
            );
        let out = (radiated + intake) * self.level;
        if out.is_finite() { out } else { 0.0 }
    }
}

impl Source for Engine {
    fn add(&mut self, out: &mut [f32]) {
        for [l, r] in out.as_chunks_mut::<2>().0 {
            let s = self.sample();
            *l += s;
            *r += s;
        }
    }
}
