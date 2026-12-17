//! The game's sound, made sample by sample as it plays; no recordings. Ported from vectorcraft's
//! sound.rs.
//!
//! The engine: a four-stroke cylinder fires once every two turns of the crank. Each firing ends
//! with the exhaust valve opening on hot gas, a pressure pulse that runs up and down the header
//! (a delay line with the open end's negative reflection), through the muffler (resonance and
//! roll-off); what is heard is the rate of change of the flow leaving the tail pipe. The rest of
//! the cycle draws air through the airbox, which honks at full throttle. So the bark, the idle
//! rhythm and how they change with revs come from the engine's phase, not from a table.
//!
//! Everything else comes from the physics: scrapes from the friction power of sliding contacts
//! (gritty on dirt, bright on rock), thumps and clanks from the impulses of blows, a metal ping
//! for each beam that snaps, brush rustling by the work of twigs dragged through and stems
//! cracking as they break, wind with speed.
//!
//! The synth is a `play::Source` on gameta's one output (`play::Out`), made at play's rate. The
//! game sets `Knobs`, one atomic number each, and the audio thread reads them without ever
//! waiting. With no audio device play runs silent; nothing else changes.

use play::{Knob, SR};
use seed::Rng;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// The knobs are read and slow filters retuned this often (samples).
const BLOCK: u32 = 32;
/// Share of a cycle the blowdown takes to peak, and when the valves move.
const BLOWDOWN: f32 = 0.035;
const EXHAUST_SHUTS: f32 = 0.26;
const INTAKE_OPENS: f32 = 0.27;
const INTAKE_SHUTS: f32 = 0.57;
/// Engines heard at once: one voice each (the bike's, the buggy's).
pub const ENGINES: usize = 2;
/// Each voice's header and pipe (m): the buggy's runs back past its cage. And the speed of
/// sound in the gas, cool to hot (m/s).
const PIPES: [f32; ENGINES] = [1.15, 1.7];
const GAS_SOUND: (f32, f32) = (470.0, 560.0);
const PIPE_REFLECTION: f32 = -0.72;
/// Room for the longest round trip in the pipe (a power of two, in samples, up to 192 kHz).
const PIPE_SAMPLES: usize = 2048;
const FIRES_ABOVE: f32 = 700.0;

/// What an engine is doing, for the synthesiser.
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

/// One engine's knobs.
#[derive(Default, Debug)]
struct EngineKnobs {
    running: Knob,
    revs: Knob,
    limit: Knob,
    cylinders: Knob,
    load: Knob,
    throttle: Knob,
    cut: Knob,
    /// Its level, for its distance.
    level: Knob,
}

/// What the game tells the synthesiser.
#[derive(Default, Debug)]
pub struct Knobs {
    engines: [EngineKnobs; ENGINES],
    /// The player's volume, 0 to 1 (unset: full).
    volume: Knob,
    /// How fast the listener moves through the air (m/s).
    air: Knob,
    /// Friction power of what scrapes, in shares of a loud scrape, and how hard the ground is.
    scrub: Knob,
    hard: Knob,
    /// Speed of things rolling on the ground near the listener (m/s).
    roll: Knob,
    /// Events: blows (in shares of a full thump) and snapped beams.
    hit: Knob,
    snap: Knob,
    /// Twigs dragged through, in shares of loud brushing, and stems cracking (events).
    brush: Knob,
    twig: Knob,
}

/// What was heard over some steps, for the knobs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    pub scrub: f32,
    pub hard: f32,
    pub roll: f32,
    pub hit: f32,
    pub snap: f32,
    pub brush: f32,
    pub twig: f32,
}

impl Knobs {
    /// Sets voice `slot` (0 to `ENGINES` - 1) to `engine`, heard at `level`; None is silent.
    pub fn set_engine(&self, slot: usize, engine: Option<EngineNote>, level: f32) {
        let Some(k) = self.engines.get(slot) else {
            return;
        };
        let e = engine.unwrap_or_default();
        k.running.set(if engine.is_some() { 1.0 } else { 0.0 });
        k.revs.set(e.revs);
        k.limit.set(e.limit);
        k.cylinders.set(e.cylinders);
        k.load.set(e.load);
        k.throttle.set(e.throttle);
        k.cut.set(if e.cut { 1.0 } else { 0.0 });
        k.level.set(level);
    }

    /// The overall volume, 0 to 1.
    pub fn set_volume(&self, volume: f32) {
        // Stored as how much quieter than full, so a fresh knob (zero) plays at full.
        self.volume.set(1.0 - volume.clamp(0.0, 1.0));
    }

    pub fn set_heard(&self, heard: &Heard, air: f32) {
        self.scrub.set(heard.scrub);
        self.hard.set(heard.hard);
        self.roll.set(heard.roll);
        self.hit.add(heard.hit);
        self.snap.add(heard.snap);
        self.brush.set(heard.brush);
        self.twig.add(heard.twig);
        self.air.set(air);
    }
}

/// The game's sound on `out`. Dropping it stops the sound.
pub struct Sound {
    pub knobs: Arc<Knobs>,
    _synth: play::Sound,
}

impl Sound {
    /// Starts the synth on `out` (silent when `out` has no device).
    pub fn start(out: &play::Out) -> Sound {
        let knobs = Arc::new(Knobs::default());
        let synth = out.add(Synth::new(Arc::clone(&knobs)));
        Sound {
            knobs,
            _synth: synth,
        }
    }
}

/// A state-variable filter (Simper's): low and band outputs.
#[derive(Clone, Copy, Debug, Default)]
struct Filter {
    g: f32,
    k: f32,
    low: f32,
    band: f32,
}

impl Filter {
    fn new(frequency: f32, q: f32, dt: f32) -> Self {
        let mut f = Self::default();
        f.tune(frequency, q, dt);
        f
    }

    fn tune(&mut self, frequency: f32, q: f32, dt: f32) {
        self.g = (PI * frequency.clamp(10.0, 0.45 / dt) * dt).tan();
        self.k = 1.0 / q;
    }

    fn run(&mut self, input: f32) -> (f32, f32) {
        let a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
        let a2 = self.g * a1;
        let a3 = self.g * a2;
        let v3 = input - self.low;
        let band = a1 * self.band + a2 * v3;
        let low = self.low + a2 * self.band + a3 * v3;
        self.band = quiet(2.0 * band - self.band);
        self.low = quiet(2.0 * low - self.low);
        (low, band)
    }

    /// The resonance, at a peak gain of one.
    fn ring(&mut self, input: f32) -> f32 {
        self.run(input).1 * self.k
    }
}

/// Numbers too small to hear would slow the processor down.
fn quiet(x: f32) -> f32 {
    if x.abs() < 1e-18 { 0.0 } else { x }
}

fn glide(value: &mut f32, target: f32, seconds: f32, dt: f32) {
    *value = quiet(*value + (target - *value) * (dt / seconds).min(1.0));
}

/// Keeps a sample within -1 to 1 without the crack of clipping.
fn limit(x: f32) -> f32 {
    let x = if x.is_finite() { x } else { 0.0 };
    x / (1.0 + x * x).sqrt()
}

/// One engine's voice.
struct Voice {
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
    muffler: Filter,
    body: Filter,
    was_flow: f32,
    dc: f32,
    airbox: Filter,
}

/// The sound itself. Every sample of it is one call of `frame`.
pub struct Synth {
    knobs: Arc<Knobs>,
    dt: f32,
    dice: Rng,
    until_block: u32,
    voices: [Voice; ENGINES],
    volume: f32,
    scrub: f32,
    hard: f32,
    roll: f32,
    air: f32,
    hit: f32,
    snap: f32,
    brush: f32,
    twig: f32,
    /// Leaves hissing past, the ticks of twigs flicking off, a stem's crack and its wood.
    rustle: Filter,
    tick: f32,
    crack: [Filter; 2],
    thump_low: Filter,
    thump_high: Filter,
    clank: Filter,
    ping: [Filter; 2],
    scrub_bite: Filter,
    scrub_grit: Filter,
    chatter: f32,
    knob: f32,
    wind: [Filter; 2],
    buffet: f32,
}

impl Voice {
    fn new(pipe_length: f32, dt: f32) -> Voice {
        Voice {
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
            muffler: Filter::new(3_400.0, 0.7, dt),
            body: Filter::new(210.0 * PIPES[0] / pipe_length, 1.6, dt),
            was_flow: 0.0,
            dc: 0.0,
            airbox: Filter::new(135.0, 4.0, dt),
        }
    }

    fn block(&mut self, k: &EngineKnobs, dt: f32) {
        self.running = k.running.get() != 0.0;
        self.limit = k.limit.get().max(1.0);
        self.cylinders = k.cylinders.get().clamp(1.0, 12.0);
        self.target_revs = k.revs.get().clamp(0.0, 2.0 * self.limit);
        self.target_load = k.load.get().clamp(-1.0, 1.0);
        self.target_throttle = k.throttle.get().clamp(0.0, 1.0);
        self.cut = k.cut.get() != 0.0;
        glide(&mut self.level, k.level.get().clamp(0.0, 1.0), 0.05, dt);
    }

    fn next_burn(&mut self, turning: f32, dice: &mut Rng) {
        if !self.running || self.revs < FIRES_ABOVE || self.cut {
            self.burn = 0.0;
            return;
        }
        if self.load < -0.01 {
            // Shut off and holding back: now and then unburnt mixture pops in the pipe.
            self.burn = if dice.unit() < 0.07 { 0.6 } else { 0.05 };
            return;
        }
        let rough = 0.34 * (1.0 - turning) + 0.05;
        self.burn = (0.24 + 0.76 * self.load.max(0.0).powf(0.8)) * (1.0 + rough * dice.bipolar());
    }

    fn sound(&mut self, dt: f32, dice: &mut Rng) -> f32 {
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
            self.next_burn(turning, dice);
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
        let flow = quiet(exhaust + PIPE_REFLECTION * self.pipe_loss);
        if let Some(slot) = self.pipe.get_mut(self.write) {
            *slot = flow;
        }
        self.write = (self.write + 1) & mask;
        let muffled = self.muffler.run(flow).0;
        let tail = muffled + 0.8 * self.body.ring(muffled);
        glide(&mut self.dc, tail, 0.03, dt);
        let moving = tail - self.dc;
        // The air hears the flow's rate of change; scaled for the rate so it sounds the same
        // at any output rate.
        let radiated = (moving - self.was_flow) * 19.0 * (dt * 48_000.0).recip() + moving * 0.4;
        self.was_flow = moving;
        let open = (c - INTAKE_OPENS) / (INTAKE_SHUTS - INTAKE_OPENS);
        let flow_in = if (0.0..1.0).contains(&open) {
            (open * PI).sin().powi(2)
        } else {
            0.0
        };
        let intake = 0.35
            * self
                .airbox
                .ring(flow_in * self.throttle * (0.25 + 0.75 * turning));
        (radiated + intake) * self.level
    }
}

impl Synth {
    /// A synth at play's rate, reading `knobs`.
    pub fn new(knobs: Arc<Knobs>) -> Self {
        let dt = 1.0 / SR;
        Self {
            knobs,
            dt,
            dice: Rng::new(0x9E37_79B9),
            until_block: 0,
            voices: PIPES.map(|p| Voice::new(p, dt)),
            volume: 1.0,
            scrub: 0.0,
            hard: 0.0,
            roll: 0.0,
            air: 0.0,
            hit: 0.0,
            snap: 0.0,
            brush: 0.0,
            twig: 0.0,
            rustle: Filter::new(3_200.0, 0.6, dt),
            tick: 0.0,
            crack: [Filter::new(1_900.0, 2.5, dt), Filter::new(620.0, 7.0, dt)],
            thump_low: Filter::new(58.0, 3.5, dt),
            thump_high: Filter::new(135.0, 2.5, dt),
            clank: Filter::new(1_150.0, 14.0, dt),
            ping: [
                Filter::new(2_300.0, 60.0, dt),
                Filter::new(3_850.0, 45.0, dt),
            ],
            scrub_bite: Filter::new(1_200.0, 1.0, dt),
            scrub_grit: Filter::new(4_800.0, 0.7, dt),
            chatter: 0.0,
            knob: 0.0,
            wind: [Filter::new(300.0, 0.7, dt); 2],
            buffet: 0.0,
        }
    }

    fn block(&mut self) {
        let k = Arc::clone(&self.knobs);
        let dt = self.dt * BLOCK as f32;
        for (v, ek) in self.voices.iter_mut().zip(&k.engines) {
            v.block(ek, dt);
        }
        glide(
            &mut self.volume,
            1.0 - k.volume.get().clamp(0.0, 1.0),
            0.05,
            dt,
        );
        glide(&mut self.scrub, k.scrub.get().clamp(0.0, 2.0), 0.02, dt);
        glide(&mut self.hard, k.hard.get().clamp(0.0, 1.0), 0.05, dt);
        glide(&mut self.roll, k.roll.get().clamp(0.0, 100.0), 0.02, dt);
        glide(&mut self.air, k.air.get().clamp(0.0, 200.0), 0.05, dt);
        // Blows ring the resonators at once; many in a row are a rumble.
        self.hit = (self.hit + k.hit.take()).min(8.0);
        self.snap = (self.snap + k.snap.take()).min(4.0);
        glide(&mut self.brush, k.brush.get().clamp(0.0, 2.0), 0.03, dt);
        self.twig = (self.twig + k.twig.take()).min(4.0);
        let air = self.air;
        for f in &mut self.wind {
            f.tune(170.0 + 11.0 * air, 0.7, self.dt);
        }
        let hard = self.hard;
        self.scrub_bite
            .tune(900.0 + 1_700.0 * hard, 0.9 + 1.6 * hard, self.dt);
    }

    /// Everything the physics makes heard: blows, snaps, scrapes and rolling.
    fn contact(&mut self) -> f32 {
        let dt = self.dt;
        let hit = self.hit;
        self.hit = quiet(self.hit * (1.0 - dt / 0.004));
        let thump = 0.9 * self.thump_low.ring(hit) + 0.5 * self.thump_high.ring(hit);
        let clank = 0.25 * self.clank.ring((hit - 2.0).max(0.0) * self.dice.bipolar());
        let snap = self.snap;
        self.snap = quiet(self.snap * (1.0 - dt / 0.002));
        let [p1, p2] = &mut self.ping;
        let ping = 0.5 * (p1.ring(snap) + 0.7 * p2.ring(snap));
        // Grit tearing loose under a slide comes and goes in small bursts.
        let burst = self.dice.bipolar();
        glide(&mut self.chatter, burst, 0.004, dt);
        let grain = 0.55 + (self.chatter * 5.0).abs().min(1.0);
        let noise = self.dice.bipolar();
        let bite = self.scrub_bite.ring(noise * grain);
        let grit = self.scrub_grit.ring(self.dice.bipolar() * grain);
        let scrub = self.scrub.powf(0.7) * (0.5 * bite + 0.3 * (1.0 - self.hard) * grit);
        // Rolling: each knob slapping down in turn.
        self.knob = (self.knob + self.roll / 0.045 * dt).fract();
        let slap = (self.knob * TAU).sin() * (0.6 + 0.4 * self.dice.bipolar());
        let rolling = (self.roll / 20.0).min(1.0).powi(2) * (0.03 + 0.04 * self.hard) * slap;
        thump + clank + ping + scrub + rolling + self.plants()
    }

    /// Brushing through plants: a hiss of leaves broken by the ticks of twigs flicking off
    /// what pushes through, louder the harder; and each stem that breaks cracks, sharp with a
    /// short woody knock under it.
    fn plants(&mut self) -> f32 {
        let dt = self.dt;
        let brush = self.brush.powf(0.6);
        // Ticks come faster the harder the brushing: a random spike now and then.
        if self.dice.unit() < brush * 900.0 * dt {
            self.tick = 0.4 + 0.6 * self.dice.unit();
        }
        self.tick = quiet(self.tick * (1.0 - dt / 0.0015));
        let hiss = self
            .rustle
            .ring((0.35 * brush + self.tick) * self.dice.bipolar());
        let twig = self.twig;
        self.twig = quiet(self.twig * (1.0 - dt / 0.003));
        let snap = twig * self.dice.bipolar();
        let [sharp, wood] = &mut self.crack;
        let crack = 0.6 * sharp.ring(snap) + 0.4 * wood.ring(twig);
        0.5 * hiss + crack
    }

    fn wind(&mut self) -> [f32; 2] {
        let gust = self.dice.bipolar();
        glide(&mut self.buffet, gust, 0.08, self.dt);
        let strength =
            (self.air / 35.0).powi(2).min(1.6) * (1.0 + 2.0 * self.buffet).clamp(0.3, 1.7);
        let mut ears = [0.0; 2];
        for (ear, f) in ears.iter_mut().zip(&mut self.wind) {
            *ear = strength * f.run(self.dice.bipolar()).0;
        }
        ears
    }

    /// One sample for each ear.
    pub fn frame(&mut self) -> [f32; 2] {
        if self.until_block == 0 {
            self.block();
            self.until_block = BLOCK;
        }
        self.until_block -= 1;
        let (dt, dice) = (self.dt, &mut self.dice);
        let engines: f32 = self.voices.iter_mut().map(|v| v.sound(dt, dice)).sum();
        let near = engines + self.contact();
        let [wl, wr] = self.wind();
        let v = self.volume;
        [limit(v * (0.5 * near + wl)), limit(v * (0.5 * near + wr))]
    }
}

impl play::Source for Synth {
    /// Adds a frame to each interleaved stereo pair; no locks, no allocation.
    fn add(&mut self, out: &mut [f32]) {
        for [a, b] in out.as_chunks_mut::<2>().0 {
            let [l, r] = self.frame();
            *a += l;
            *b += r;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(synth: &mut Synth, seconds: f32) -> Vec<f32> {
        (0..(seconds * SR) as usize)
            .map(|_| synth.frame()[0])
            .collect()
    }

    fn rms(s: &[f32]) -> f32 {
        (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt()
    }

    #[test]
    fn silent_until_something_happens_then_heard() {
        let knobs = Arc::new(Knobs::default());
        let mut synth = Synth::new(Arc::clone(&knobs));
        assert!(rms(&play(&mut synth, 0.2)) < 1e-6, "noise from nothing");
        knobs.set_heard(
            &Heard {
                hit: 3.0,
                ..Heard::default()
            },
            0.0,
        );
        let blow = rms(&play(&mut synth, 0.1));
        assert!(blow > 1e-3, "a blow was not heard: {blow}");
        knobs.set_engine(
            0,
            Some(EngineNote {
                revs: 4000.0,
                limit: 10_000.0,
                cylinders: 1.0,
                load: 0.8,
                throttle: 1.0,
                cut: false,
            }),
            1.0,
        );
        let engine = rms(&play(&mut synth, 0.5));
        assert!(engine > 1e-2, "the engine is silent: {engine}");
    }

    /// On play's audio callback the synth takes no lock and allocates or frees nothing, with
    /// every engine running and every event arriving.
    #[test]
    fn the_callback_path_never_allocates() {
        use assert_no_alloc::{assert_no_alloc, reset_violation_count, violation_count};
        use play::Source;
        let knobs = Arc::new(Knobs::default());
        let mut synth = Synth::new(Arc::clone(&knobs));
        let mut out = vec![0.0f32; 1024];
        reset_violation_count();
        for i in 0..40 {
            let note = EngineNote {
                revs: 1000.0 + 200.0 * i as f32,
                limit: 10_000.0,
                cylinders: 1.0,
                load: 0.7,
                throttle: 1.0,
                cut: i % 7 == 0,
            };
            knobs.set_engine(0, Some(note), 1.0);
            knobs.set_engine(1, Some(note), 0.5);
            knobs.set_heard(
                &Heard {
                    scrub: 0.5,
                    hard: 0.5,
                    roll: 10.0,
                    hit: 1.0,
                    snap: 1.0,
                    brush: 0.5,
                    twig: 1.0,
                },
                20.0,
            );
            assert_no_alloc(|| synth.add(&mut out));
        }
        assert_eq!(violation_count(), 0, "the synth allocated or freed");
        assert!(out.iter().any(|s| *s != 0.0), "nothing was heard");
    }

    #[test]
    fn it_stays_finite_and_in_range_whatever_it_is_told() {
        let knobs = Arc::new(Knobs::default());
        let mut synth = Synth::new(Arc::clone(&knobs));
        for v in [f32::NAN, f32::INFINITY, -1e9, 1e9, 0.0] {
            knobs.set_engine(
                1,
                Some(EngineNote {
                    revs: v,
                    limit: v,
                    cylinders: v,
                    load: v,
                    throttle: v,
                    cut: false,
                }),
                v,
            );
            knobs.set_volume(v);
            knobs.set_heard(
                &Heard {
                    scrub: v,
                    hard: v,
                    roll: v,
                    hit: v,
                    snap: v,
                    brush: v,
                    twig: v,
                },
                v,
            );
            for s in play(&mut synth, 0.05) {
                assert!(s.is_finite() && s.abs() <= 1.0, "{v}: {s}");
            }
        }
    }
}
