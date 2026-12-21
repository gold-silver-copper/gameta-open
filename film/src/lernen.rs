//! LERNEN's score: the learning, heard. A LERNEN shot that trains on the
//! GPU publishes its live metrics (sets::ki::compute::live), and the score
//! hears those; otherwise (and for the other films' shots) it runs its own
//! copy of the shot's Sim (sets::sim_for) on the film's clock, stepped
//! once a block. It plays the Metrics:
//!
//! - the loss is tension: high, the chord's voices crowd into a cluster
//!   (a minor second, a tritone), detuned and breathy with noise; as it
//!   falls they glide into tune on an open chord (root, fifth, octaves);
//! - the accuracy is fullness: the chord's voices enter as it rises;
//! - each update is a sound: a pluck, a tick, a note of an arpeggio that
//!   climbs as the loss falls and bends off its note while it is high;
//! - each scene has its own instrument, after its algorithm;
//! - LERNEN's scenes play a leitmotif (theme.rs) that grows through the
//!   film as the network does, each scene its own idea of it on its own
//!   instruments (ensemble.rs), knowing more of it as its accuracy rises;
//! - QUANTEN has its own leitmotif on pure sines and bells, its arpeggios
//!   measurements that become certain as the accuracy rises (quanten.rs);
//!   SCHWARZES LOCH its drones, chirp, horizon and disc (loch.rs); KOSMOS
//!   its blooming pads, pulsar, supernova and a theme of its own (kosmos.rs).
//!
//! Any shot that runs on the GPU is heard from its live metrics.
//! Under everything a quiet pulse on the beat, one room, and a bar's
//! cross-fade at every cut.

mod ensemble;
mod kosmos;
mod loch;
mod quanten;
mod theme;

use cratesynth::score::Mood;
use crate::sets::ki::sim::Metrics;
use dsp::osc::{saw, sin_turns, triangle};
use dsp::{FmPair, Reverb, Smoother, Svf, White, hz};
use ensemble::{Hear, Kit};
use theme::{Idea, Player};

/// A shot as the score sees it: its bars, its set name ("ki.backprop"), its mood.
pub struct Shot {
    pub bars: u32,
    pub set: String,
    pub mood: Mood,
}

pub fn play(out: &synth::play::Out, bpm: f32, shots: Vec<Shot>) -> Box<dyn std::any::Any> {
    Box::new(out.music(Score::new(bpm, &shots)))
}

const SR: f32 = synth::play::SR;
/// Samples between two steps of a Sim (and two readings of its metrics).
const BLOCK: usize = 256;
/// The whole mix's level into the output curve.
const MASTER: f32 = 0.75;
/// The open chord the learning resolves to (semitones over the root) and
/// the cluster it starts in, voice by voice.
const OPEN: [f32; 5] = [0.0, 7.0, 12.0, 19.0, 24.0];
const CLUSTER: [f32; 5] = [0.0, 1.0, 6.0, 11.0, 13.0];
/// How far each voice is detuned at full tension (cents).
const DETUNE: [f32; 5] = [0.0, 38.0, -31.0, 44.0, -52.0];

/// The other films that use this score, each with one instrument palette
/// for all its scenes: their instrument numbers follow LERNEN's twelve.
const KERN: usize = 12;
const BIO: usize = 13;
const CHEMIE: usize = 14;
const BIOCHEM: usize = 15;
const QUANTEN: usize = 16;
const LOCH: usize = 17;
const KOSMOS: usize = 18;
const MATHE: usize = 19;

/// The instrument of a set name and the scene's number in its film:
/// LERNEN's scenes ("ki.backprop") each their own, another film's scenes
/// ("kern.spaltung") their film's palette.
fn place(set: &str) -> Option<(usize, usize)> {
    let (film, name) = set.split_once('.')?;
    let find = |names: &[&str]| names.iter().position(|n| *n == name);
    use crate::sets::{bio, biochem, chemie, kern, ki, kosmos, loch, mathe, quanten};
    match film {
        "ki" => find(&ki::NAMES).map(|i| (i, i)),
        "kern" => find(&kern::NAMES).map(|i| (KERN, i)),
        "bio" => find(&bio::NAMES).map(|i| (BIO, i)),
        "chemie" => find(&chemie::NAMES).map(|i| (CHEMIE, i)),
        "biochem" => find(&biochem::NAMES).map(|i| (BIOCHEM, i)),
        "quanten" => find(&quanten::NAMES).map(|i| (QUANTEN, i)),
        "loch" => find(&loch::NAMES).map(|i| (LOCH, i)),
        "kosmos" => find(&kosmos::NAMES).map(|i| (KOSMOS, i)),
        "mathe" => find(&mathe::NAMES).map(|i| (MATHE, i)),
        _ => None,
    }
}

/// The root (MIDI) of instrument `scene` in its film's scene `index`.
fn root(scene: usize, index: usize) -> f32 {
    let walk = [0.0, 5.0, -2.0, 3.0, -4.0, 2.0, -5.0, 0.0, 4.0, -3.0, 1.0, 0.0];
    let turn = walk.get(index % walk.len()).copied().unwrap_or(0.0);
    match scene {
        KERN => 33.0 + turn,
        BIO => 43.0 + turn,
        CHEMIE => 50.0 + turn,
        BIOCHEM => 47.0 + turn,
        QUANTEN => 52.0 + turn,
        LOCH => 38.0 + 0.5 * turn,
        KOSMOS => 45.0 + turn,
        // Mathematics: clear and bright, D.
        MATHE => 50.0 + turn,
        _ => [45.0, 45.0, 40.0, 43.0, 38.0, 45.0, 41.0, 40.0, 43.0, 45.0, 38.0, 45.0].get(scene).copied().unwrap_or(45.0),
    }
}

/// A number in 0..1 from two integers, the same every time.
fn hash(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B).rotate_left(13);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    x as f32 / u32::MAX as f32
}

fn finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

/// The chord's pitches (semitones over the root) at `tension` 0..1.
fn chord(tension: f32) -> [f32; 5] {
    let mut out = OPEN;
    for ((o, c), d) in out.iter_mut().zip(CLUSTER).zip(DETUNE) {
        *o += (c - *o) * tension + d * 0.01 * tension;
    }
    out
}

/// An oscillator's phase in turns.
#[derive(Clone, Copy, Debug, Default)]
struct Osc(f32);

impl Osc {
    fn step(&mut self, freq: f32) -> f32 {
        self.0 = (self.0 + finite(freq) / SR).rem_euclid(1.0);
        self.0
    }
    fn sine(&mut self, freq: f32) -> f32 {
        sin_turns(self.step(freq))
    }
    fn saw(&mut self, freq: f32) -> f32 {
        let t = self.step(freq);
        saw(t, (freq / SR).clamp(0.0, 0.5))
    }
    fn tri(&mut self, freq: f32) -> f32 {
        let t = self.step(freq);
        triangle(t, (freq / SR).clamp(0.0, 0.5))
    }
}

/// The score the music thread renders.
pub(crate) struct Score {
    shots: Vec<Part>,
    sample: u64,
    beat_len: f32,
    fade: f32,
    room: Reverb,
    pulse: Osc,
    thump: f32,
    tick: f32,
    last_beat: i64,
    hiss: White,
    air: Svf,
}

/// One shot: where it lies, and its instruments once it plays.
struct Part {
    start: f32,
    len: f32,
    first: bool,
    set: String,
    scene: usize,
    index: usize,
    /// How strongly the beat pulses under it, by its mood.
    drive: f32,
    voice: Option<Voice>,
}

impl Score {
    pub(crate) fn new(bpm: f32, shots: &[Shot]) -> Score {
        let bar = 240.0 / bpm.max(1.0);
        let mut start = 0.0;
        let mut list = Vec::new();
        for (i, shot) in shots.iter().enumerate() {
            let len = shot.bars as f32 * bar;
            if let Some((scene, index)) = place(&shot.set) {
                list.push(Part { start, len, first: i == 0, set: shot.set.clone(), scene, index, drive: drive(shot.mood), voice: None });
            }
            start += len;
        }
        let room = Reverb::with_room(SR, 2.4, 1.0);
        Score {
            shots: list,
            sample: 0,
            beat_len: 60.0 / bpm.max(1.0),
            fade: bar,
            room,
            pulse: Osc::default(),
            thump: 0.0,
            tick: 0.0,
            last_beat: -1,
            hiss: White::new(77),
            air: Svf::new(SR, 7000.0, 0.7),
        }
    }
}

impl synth::play::Render for Score {
    fn render(&mut self, out: &mut [f32]) {
        for block in out.chunks_mut(2 * BLOCK) {
            let t0 = self.sample as f32 / SR;
            // Step every playing shot's Sim to now, once a block.
            for part in &mut self.shots {
                let local = t0 - part.start;
                if local < 0.0 || local >= part.len + self.fade {
                    part.voice = None;
                    continue;
                }
                if part.voice.is_none() {
                    part.voice = crate::sets::sim_for(&part.set).map(|sim| Voice::new(part.scene, part.index, sim, self.beat_len));
                }
                if let Some(voice) = part.voice.as_mut() {
                    // A shot on the GPU is heard as it runs there.
                    let live = crate::sets::ki::compute::live(&part.set);
                    voice.block(local.min(part.len), part.len, live);
                }
            }
            for frame in block.as_chunks_mut::<2>().0 {
                let t = self.sample as f32 / SR;
                self.sample += 1;
                let (mut l, mut r, mut send, mut drive) = (0.0, 0.0, 0.0, 0.0f32);
                for part in &mut self.shots {
                    let Some(voice) = part.voice.as_mut() else { continue };
                    let local = t - part.start;
                    let fade_in = if part.first { 1.0 } else { (local / self.fade).clamp(0.0, 1.0) };
                    let fade_out = 1.0 - ((local - part.len) / self.fade).clamp(0.0, 1.0);
                    let gain = (fade_in * fade_out * std::f32::consts::FRAC_PI_2).sin();
                    let (a, b, s) = voice.run(local);
                    l += a * gain;
                    r += b * gain;
                    send += s * gain;
                    drive = drive.max(part.drive * gain);
                }
                // The pulse: a soft low thump on every beat, a breath of air
                // between.
                let beat = (t / self.beat_len).floor() as i64;
                if beat != self.last_beat {
                    self.last_beat = beat;
                    self.thump = if beat % 4 == 0 { 1.0 } else { 0.65 };
                    self.tick = 1.0;
                }
                self.thump *= 0.9998;
                self.tick *= 0.9992;
                let e = self.thump;
                let thump = 0.07 * drive * e * self.pulse.sine(48.0 + 60.0 * e.powi(12));
                let air = 0.006 * drive * self.tick * self.air.outputs(self.hiss.sample()).high;
                let (wl, wr) = self.room.run_mono(send);
                let [a, b] = frame;
                *a = synth::play::soft(MASTER * (l + wl + thump + air));
                *b = synth::play::soft(MASTER * (r + wr + thump + air));
            }
        }
    }
}

/// How strongly the beat pulses under a shot of `mood`.
fn drive(mood: Mood) -> f32 {
    match mood {
        Mood::March | Mood::Battle => 1.0,
        Mood::Lament | Mood::Elegy => 0.55,
        _ => 0.75,
    }
}

/// A struck voice: an FM pair with a decaying envelope.
#[derive(Clone, Copy)]
struct Strike {
    fm: FmPair,
    freq: f32,
    env: f32,
    fall: f32,
    index: f32,
    pan: f32,
}

impl Strike {
    fn new() -> Strike {
        Strike { fm: FmPair::new(SR, 1.0), freq: 220.0, env: 0.0, fall: 0.999, index: 0.0, pan: 0.5 }
    }
}

/// How a scene's updates sound: the modulator's ratio, the index, the
/// ring (s), the level, and the octave over the root.
struct Pluck {
    ratio: f32,
    index: f32,
    ring: f32,
    level: f32,
    octave: f32,
}

fn pluck(scene: usize, index: usize) -> Pluck {
    let p = |ratio, index, ring, level, octave| Pluck { ratio, index, ring, level, octave };
    // The quantum computer: its register (quanten.rs) voices every gate
    // and iteration, no chime (else one a step, 16 a second in the search).
    if (scene, index) == (QUANTEN, quanten::GROVER) {
        return p(1.0, 0.0, 0.1, 0.0, 0.0);
    }
    match scene {
        // LERNEN's: the octave is over the scene's idea (theme.rs).
        // The neuron's one note, a soft bell.
        0 => p(3.5, 0.5, 1.8, 0.07, 1.0),
        // The Mark I: a relay contact's tick (its clack is the kit's).
        1 => p(7.1, 1.4, 0.03, 0.05, 1.0),
        // The landscape: drops into the rivers.
        2 => p(1.0, 0.2, 0.6, 0.06, 1.0),
        // The field: glints as each stroke lands.
        3 => p(4.0, 0.3, 0.15, 0.04, 1.0),
        // The galaxies: stars.
        4 => p(3.5, 0.4, 1.5, 0.06, 0.0),
        // The cathedral: a chime in the vault.
        5 => p(2.0, 0.3, 0.6, 0.03, 1.0),
        // The cloth: the harp itself (the kit's), no chime.
        6 => p(1.0, 0.0, 0.1, 0.0, 0.0),
        // The creatures: a wooden knock.
        7 => p(4.0, 0.3, 0.25, 0.08, 0.0),
        // The race: a gear's click.
        8 => p(1.41, 1.5, 0.05, 0.04, 1.0),
        // The transformer: a token's tick.
        9 => p(5.0, 0.8, 0.05, 0.04, 1.0),
        // Diffusion: a soft denoising step.
        10 => p(1.0, 0.1, 1.2, 0.04, 1.0),
        // Lenia: a bright, round chime.
        11 => p(2.0, 0.4, 0.9, 0.05, 1.0),
        // Geiger clicks (their crack is added in scene_voice), a metal ring.
        KERN => p(3.73, 2.5, 0.9, 0.06, 1.0),
        // A soft, breathy marimba.
        BIO => p(4.0, 0.25, 0.45, 0.12, 1.0),
        // Glass.
        CHEMIE => p(5.43, 0.6, 1.4, 0.09, 2.0),
        // A short, dry pluck.
        BIOCHEM => p(2.0, 1.2, 0.12, 0.11, 2.0),
        // A bell, over the theme (its octave is over the idea's).
        QUANTEN => p(3.5, 0.45, 2.0, 0.07, 1.0),
        // A soft, long sine ping in the dark.
        LOCH => p(1.0, 0.15, 2.5, 0.035, 1.0),
        // A star's glint over the theme.
        KOSMOS => p(3.5, 0.3, 1.6, 0.04, 1.0),
        // A celesta: a pure, glassy strike, every note exact.
        MATHE => p(4.0, 0.5, 1.8, 0.08, 2.0),
        _ => p(3.5, 0.7, 2.2, 0.11, 2.0),
    }
}

/// A shot's instruments, its own Sim and what it has heard so far.
struct Voice {
    scene: usize,
    sim: Box<dyn crate::sets::ki::sim::Sim>,
    root: f32,
    pluck: Pluck,
    // What the learning measures, as the score hears it.
    peak: f32,
    floor: f32,
    tension: f32,
    accuracy: f32,
    step: f32,
    event: f32,
    since: f32,
    t: f32,
    smooth_tension: Smoother,
    smooth_accuracy: Smoother,
    // The chord.
    pitch: [Smoother; 5],
    gain: [Smoother; 5],
    osc: [[Osc; 3]; 5],
    breath: [Svf; 5],
    tone: Svf,
    // The updates.
    strikes: [Strike; 8],
    next: usize,
    // The scene's own instrument.
    extra: [Osc; 6],
    glide: [Smoother; 4],
    white: White,
    low: Svf,
    sweep: Svf,
    rings: [Svf; 4],
    last_note: i64,
    crack: f32,
    next_bubble: u32,
    // LERNEN's: its idea of the leitmotif, its player, its instruments.
    idea: Option<Idea>,
    player: Player,
    kit: Option<Kit>,
    beat: f32,
    len: f32,
    /// Whether the metrics heard last came from the GPU.
    gpu: Option<bool>,
}

impl Voice {
    fn new(scene: usize, index: usize, sim: Box<dyn crate::sets::ki::sim::Sim>, beat: f32) -> Voice {
        let root = root(scene, index);
        let seed = scene as u32 * 31 + index as u32 * 1009 + 7;
        let mut osc = [[Osc::default(); 3]; 5];
        for (k, voice) in osc.iter_mut().enumerate() {
            for (j, o) in voice.iter_mut().enumerate() {
                o.0 = hash(seed + k as u32, j as u32);
            }
        }
        Voice {
            scene,
            sim,
            root,
            pluck: pluck(scene, index),
            peak: 0.0,
            floor: 0.0,
            tension: 1.0,
            accuracy: 0.0,
            step: 0.0,
            event: 0.0,
            since: 1.0,
            t: 0.0,
            smooth_tension: Smoother::new(SR, 0.35, 1.0),
            smooth_accuracy: Smoother::new(SR, 0.5, 0.0),
            pitch: std::array::from_fn(|k| Smoother::new(SR, 0.25, CLUSTER.get(k).copied().unwrap_or(0.0))),
            gain: [Smoother::new(SR, 0.6, 0.0); 5],
            osc,
            breath: std::array::from_fn(|_| Svf::new(SR, 220.0, 6.0)),
            tone: Svf::new(SR, 1200.0, 0.7),
            strikes: [Strike::new(); 8],
            next: 0,
            extra: std::array::from_fn(|k| Osc(hash(seed, 100 + k as u32))),
            glide: std::array::from_fn(|k| Smoother::new(SR, 0.9, 12.0 * (hash(seed, 200 + k as u32) - 0.5))),
            white: White::new(seed * 7 + 3),
            low: Svf::new(SR, 200.0, 0.7),
            sweep: Svf::new(SR, 400.0, 2.0),
            rings: [Svf::new(SR, 200.0, 1.0); 4],
            last_note: -1,
            crack: 0.0,
            next_bubble: 0,
            idea: theme::idea(scene, index),
            player: Player::default(),
            kit: Kit::new(scene, index, seed),
            beat,
            len: 1.0,
            gpu: None,
        }
    }

    /// Hears the metrics at `t` s into a shot `len` long: the `live` ones
    /// from the GPU when there are, else its own Sim's, stepped to `t`.
    fn block(&mut self, t: f32, len: f32, live: Option<Metrics>) {
        let dt = (t - self.t).max(0.0);
        self.t = t;
        self.len = len;
        let gpu = live.is_some();
        let m = live.unwrap_or_else(|| {
            self.sim.step_to(t, len);
            self.sim.metrics()
        });
        let loss = finite(m.loss);
        // Changing source (the GPU's run is not the Sim's): hear the new
        // one from where it is, not as a leap of loss or a burst of updates.
        if self.gpu.is_some_and(|was| was != gpu) {
            self.peak = loss.max(0.0);
            self.floor = loss.min(0.0);
            self.step = finite(m.step).max(0.0);
        }
        self.gpu = Some(gpu);
        // The loss heard against the highest it has been and the lowest
        // (zero, or below it for a loss that goes negative, an energy).
        self.peak = self.peak.max(loss);
        self.floor = self.floor.min(loss);
        let span = self.peak - self.floor;
        let ratio = if span > 1e-9 { ((loss - self.floor) / span).clamp(0.0, 1.0) } else { 0.0 };
        self.tension = ratio.powf(1.5);
        self.accuracy = finite(m.accuracy).clamp(0.0, 1.0);
        self.event = finite(m.event).clamp(0.0, 1.0);
        let step = finite(m.step).max(0.0);
        self.since += dt;
        // An update: one struck note, at most every 60 ms however fast the
        // learning runs; the evolution's are phrases, played on the beat.
        if step > self.step && self.since >= 0.06 {
            self.since = 0.0;
            self.update(step);
        }
        self.step = self.step.max(step);
        // The chord's voices: in tune as the loss falls, in as the accuracy rises.
        let tension = self.tension;
        for (s, p) in self.breath.iter_mut().zip(chord(tension)) {
            let q = 2.0 + 30.0 * (1.0 - tension);
            s.tune(hz(self.root + p), q);
        }
        self.tone.tune(500.0 + 2500.0 * (1.0 - tension) + 1500.0 * self.accuracy, 0.7);
    }

    /// An update's note: a step up the arpeggio, higher as the loss falls,
    /// bent off its note while it is high.
    fn update(&mut self, step: f32) {
        let n = step as u32;
        let arp = [0.0, 7.0, 12.0, 19.0, 16.0, 24.0];
        // The quantum films' arpeggio is drawn, not walked: each note a
        // measurement of where it might be.
        let at = if self.scene == QUANTEN { theme::measure(n as usize % arp.len(), arp.len(), self.accuracy, hash(n, 4241), hash(n, 4242)) } else { n as usize };
        let degree = arp.get(at % arp.len()).copied().unwrap_or(0.0);
        self.crack = 1.0;
        let climb = 12.0 * ((1.0 - self.tension) * 1.99).floor();
        let wrong = self.tension * (2.0 * hash(n, self.scene as u32) - 1.0) * 1.5;
        // LERNEN's updates walk the notes of the theme the scene knows.
        let note = match &self.idea {
            Some(idea) => {
                let known = idea.known(self.accuracy).max(1);
                let at = n as usize % known;
                // QUANTEN's: a measurement, drawn while unsure.
                let at = if self.scene == QUANTEN { theme::measure(at, known, self.accuracy, hash(n, 4243), hash(n, 4244)) } else { at };
                let pitch = idea.notes.get(at).map_or(0.0, |p| p.0);
                self.root + idea.octave + 12.0 * self.pluck.octave + pitch + wrong
            }
            None => self.root + 12.0 * self.pluck.octave + degree + climb + wrong,
        };
        let level = self.pluck.level * (0.6 + 0.4 * self.event.max(0.5));
        let pan = 0.2 + 0.6 * hash(n, 99);
        if level > 0.0 {
            self.strike(hz(note), level, self.pluck.ring, self.pluck.ratio, self.pluck.index * (0.5 + self.tension), pan);
        }
        if let Some(kit) = self.kit.as_mut() {
            let hear = Hear { t: self.t, len: self.len, beat: self.beat, tension: self.tension, acc: self.accuracy, event: self.event, root: self.root, noise: 0.0 };
            kit.update(note - 12.0 * self.pluck.octave, 1.0, &hear);
        }
    }

    fn strike(&mut self, freq: f32, level: f32, ring: f32, ratio: f32, index: f32, pan: f32) {
        if let Some(s) = self.strikes.get_mut(self.next % 8) {
            s.fm = FmPair::new(SR, ratio);
            s.freq = freq;
            s.env = level;
            s.fall = (-6.9 / (ring.max(0.005) * SR)).exp();
            s.index = index;
            s.pan = pan;
        }
        self.next += 1;
    }

    /// One sample at `t` s into the shot: left, right, room send.
    fn run(&mut self, t: f32) -> (f32, f32, f32) {
        let tension = self.smooth_tension.next(self.tension);
        let acc = self.smooth_accuracy.next(self.accuracy);
        let noise = self.white.sample();
        let scene = self.scene;
        let pitches = chord(self.tension);

        // The chord: (wave from sine to saw, unison spread in cents, level).
        let (sawish, unison, level) = match scene {
            0 => (0.0, 4.0, 0.08),
            1 => (0.0, 0.0, 0.05),
            2 => (0.5, 6.0, 0.04),
            3 => (0.8, 1.0 + 6.0 * tension, 0.05),
            4 => (0.0, 8.0, 0.03),
            5 => (0.0, 0.0, 0.02),
            6 => (0.4, 1.0 + 30.0 * tension, 0.05),
            7 | 8 => (0.6, 5.0, 0.03),
            9 => (0.4, 4.0, 0.04),
            10 => (0.0, 2.0, 0.07 * (1.0 - tension)),
            11 => (0.7, 7.0, 0.05),
            KERN => (0.7, 6.0, 0.05),
            BIO => (0.3, 9.0, 0.06),
            CHEMIE => (0.1, 3.0, 0.05),
            BIOCHEM => (0.5, 4.0, 0.04),
            QUANTEN => (0.0, 0.0, 0.045),
            LOCH => (0.2, 3.0 + 10.0 * tension, 0.03),
            KOSMOS => (0.15, 6.0, 0.04),
            MATHE => (0.2, 5.0, 0.045),
            _ => (0.7, 7.0, 0.10),
        };
        let mut chord = 0.0;
        let mut breath = 0.0;
        let detune = if unison != 0.0 { (unison / 1200.0).exp2() } else { 1.0 };
        let detunes = [1.0 / detune, 1.0, detune];
        for (k, ((((osc, p), g), b), target)) in self.osc.iter_mut().zip(&mut self.pitch).zip(&mut self.gain).zip(&mut self.breath).zip(pitches).enumerate() {
            // Fullness: voice k enters once the accuracy passes k/5.
            let enter = ((acc * 5.0 - k as f32 + 1.0).clamp(0.0, 1.0)).max(if k == 0 { 0.5 } else { 0.0 });
            let gain = g.next(enter);
            let f = hz(self.root + p.next(target));
            let mut v = 0.0;
            for (o, &d) in osc.iter_mut().zip(&detunes) {
                let fj = f * d;
                let phase = o.step(fj);
                v += if sawish > 0.0 {
                    sawish * saw(phase, (fj / SR).clamp(0.0, 0.5)) + (1.0 - sawish) * sin_turns(phase)
                } else {
                    sin_turns(phase)
                };
            }
            v /= 3.0;
            chord += gain * v;
            breath += gain * b.outputs(noise).band;
        }
        let chord = self.tone.outputs(chord).low * level + breath * level * 0.8 * tension;

        // The updates.
        let (mut sl, mut sr) = (0.0, 0.0);
        for s in &mut self.strikes {
            if s.env < 1e-5 {
                continue;
            }
            s.env *= s.fall;
            let x = s.env * s.fm.next(s.freq, s.index * s.env.sqrt().min(1.0));
            sl += x * (1.0 - s.pan);
            sr += x * s.pan;
        }

        // The scene's own instrument.
        let (el, er) = self.scene_voice(t, tension, acc, noise);
        let hush = self.kit.as_ref().map_or(1.0, Kit::hush);
        let l = hush * (chord + sl) + el;
        let r = hush * (chord + sr) + er;
        (l, r, 0.35 * (l + r))
    }

    fn scene_voice(&mut self, t: f32, tension: f32, acc: f32, noise: f32) -> (f32, f32) {
        let root = self.root;
        if let Some(kit) = self.kit.as_mut() {
            let hear = Hear { t, len: self.len, beat: self.beat, tension, acc, event: self.event, root, noise };
            // The scene's idea of the theme, in time: notes wrong by a
            // semitone or two while the loss is high (QUANTEN's measured,
            // another of its notes). A finale's is set so its last note
            // falls on the final downbeat, and then holds.
            if let Some(idea) = &self.idea {
                let beats = t / self.beat.max(1e-3);
                let (offset, done) = if idea.finale {
                    let last = idea.notes.last().map_or(0.0, |n| n.1);
                    (hear.downbeat() / self.beat.max(1e-3) - (idea.cycle() - last), t > hear.downbeat() + 0.05)
                } else {
                    (0.0, false)
                };
                if let Some(n) = (!done).then(|| self.player.next(idea, idea.known(acc), beats, offset)).flatten() {
                    let c = n.cycle as u32;
                    let i = n.index as u32;
                    let pitch = if self.scene == QUANTEN {
                        let found = theme::measure(n.index, idea.notes.len(), acc, hash(c, 610 + i), hash(c, 620 + i));
                        idea.notes.get(found).map_or(n.pitch, |p| p.0 + idea.octave)
                    } else {
                        let wrong = if hash(c, 600 + i) < 0.7 * tension { [1.0, -1.0, 2.0, -2.0].get((hash(c, 700 + i) * 4.0) as usize).copied().unwrap_or(1.0) } else { 0.0 };
                        n.pitch + wrong
                    };
                    kit.note(root + pitch, n.beats * self.beat, &hear);
                }
            }
            return kit.run(&hear);
        }
        let [o0, o1, ..] = &mut self.extra;
        match self.scene {
            // KERN: a sub-bass under everything, the Geiger counter's
            // crack on every decay counted, and metal ringing in sympathy.
            KERN => {
                let sub = 0.13 * o0.sine(hz(root - 12.0)) * (1.0 + 0.3 * tension * o1.sine(5.5));
                self.crack *= 0.993;
                let click = self.sweep.tick(3200.0, 1.2, noise).band * self.crack;
                let q = 4.0 + 30.0 * (1.0 - tension);
                let metal: f32 = self.rings.iter_mut().zip([2.76, 5.40, 8.93, 13.34]).map(|(r, k)| r.tick(hz(root + 12.0) * k, q, click).band).sum();
                let pan = 0.3 + 0.4 * hash(self.step as u32, 3);
                let s = 0.35 * click + 0.04 * metal;
                (sub + s * (1.0 - pan), sub + s * pan)
            }
            // LEBEN: breath through a filter that opens as it learns, over a
            // heartbeat (lub-dub) on the beat.
            BIO => {
                let beat = t / 1.0;
                let tau = beat.fract();
                let lub = (-tau / 0.06).exp() + 0.7 * (-(tau - 0.28).max(0.0) / 0.05).exp() * f32::from(u8::from(tau >= 0.28));
                let heart = 0.16 * lub * o0.sine(hz(root - 24.0) + 30.0 * lub);
                let breathe = 0.5 + 0.5 * o1.sine(0.2);
                let air = self.low.tick(300.0 + 1500.0 * (1.0 - tension) * breathe, 0.8 + 2.0 * acc, noise).band;
                let s = heart + 0.05 * breathe * air;
                (s, s * 0.95 + 0.02 * air)
            }
            // CHEMIE: crystalline glass ringing in tune once the reaction is
            // right, and bubbles rising, many while it is far from it.
            CHEMIE => {
                if noise.abs() > 1.0 - 0.0004 * (0.3 + tension) {
                    self.crack = 1.0;
                    self.next_bubble = self.next_bubble.wrapping_add(1);
                    let f = hz(root + 24.0 + 12.0 * hash(self.next_bubble, 5));
                    if let Some(g) = self.glide.first_mut() {
                        g.set(f);
                    }
                }
                self.crack *= 0.9985;
                let f = self.glide.first().map_or(440.0, Smoother::value) * (1.0 + 2.0 * (1.0 - self.crack));
                let bubble = 0.06 * self.crack * o0.sine(f);
                let q = 40.0 + 200.0 * (1.0 - tension);
                let glass: f32 = self.rings.iter_mut().zip([24.0, 31.0, 36.0, 43.0]).map(|(r, k)| r.tick(hz(root + k), q, 0.02 * noise).band).sum();
                (bubble + 0.4 * glass, 0.8 * bubble + 0.4 * glass)
            }
            // BIOCHEMIE: a busy, precise sixteenth-note texture of plucks
            // on the chord, tighter in time and tune as it learns.
            BIOCHEM => {
                let n = (t / 0.125).floor() as i64;
                if n != self.last_note {
                    self.last_note = n;
                    let k = n as u32;
                    let tone = OPEN.get((hash(k, 11) * 5.0) as usize).copied().unwrap_or(0.0);
                    let off = tension * (2.0 * hash(k, 12) - 1.0) * 1.2;
                    if hash(k, 13) < 0.4 + 0.6 * acc {
                        self.strike(hz(root + 12.0 + tone + off), 0.06, 0.08, 3.0, 0.8, hash(k, 14));
                    }
                }
                (0.0, 0.0)
            }
            _ => (0.0, 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use synth::play::Render;

    /// Each scene's length in the film (bars of 2 s), from movies/lernen.film.
    const BARS: [u32; 12] = [8, 10, 10, 12, 10, 10, 12, 12, 12, 10, 12, 12];

    fn shot(scene: usize, bars: u32) -> Shot {
        Shot { bars, set: format!("ki.{}", crate::sets::ki::NAMES.get(scene).copied().unwrap_or("titel")), mood: Mood::Elegy }
    }

    fn render(score: &mut Score, seconds: f32) -> Vec<f32> {
        let mut out = vec![0.0f32; 2 * (seconds * SR) as usize];
        // In odd-sized pieces, as the music thread asks.
        for piece in out.chunks_mut(2 * 1000) {
            score.render(piece);
        }
        out
    }

    /// The first 4 s of every scene alone: sound, finite, within full scale.
    #[test]
    fn lernen_every_scene_sounds_within_full_scale() {
        for (scene, bars) in BARS.iter().enumerate() {
            let mut score = Score::new(120.0, &[shot(scene, *bars)]);
            let out = render(&mut score, 4.0);
            assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "scene {scene}: a sample past full scale");
            let rms = (out.iter().map(|x| x * x).sum::<f32>() / out.len() as f32).sqrt();
            assert!(rms > 0.005, "scene {scene}: silent (rms {rms})");
        }
    }

    /// The first 4 s of every scene of the other films that use this score
    /// (their own palettes): sound, finite, within full scale.
    #[test]
    fn lernen_every_other_film_sounds_within_full_scale() {
        use crate::sets::{bio, biochem, chemie, kern, kosmos, loch, mathe, quanten};
        let films: [(&str, &[&str]); 8] = [
            ("kern", &kern::NAMES),
            ("bio", &bio::NAMES),
            ("chemie", &chemie::NAMES),
            ("biochem", &biochem::NAMES),
            ("quanten", &quanten::NAMES),
            ("loch", &loch::NAMES),
            ("kosmos", &kosmos::NAMES),
            ("mathe", &mathe::NAMES),
        ];
        for (film, names) in films {
            for name in names {
                let set = format!("{film}.{name}");
                assert!(place(&set).is_some() && crate::sets::sim_for(&set).is_some(), "{set}: no instrument or no Sim");
                let mut score = Score::new(120.0, &[Shot { bars: 10, set: set.clone(), mood: Mood::March }]);
                let out = render(&mut score, 4.0);
                assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{set}: a sample past full scale");
                let rms = (out.iter().map(|x| x * x).sum::<f32>() / out.len() as f32).sqrt();
                assert!(rms > 0.005, "{set}: silent (rms {rms})");
            }
        }
    }

    /// The chord is a cluster with a minor second at full tension, the open
    /// chord exactly at none.
    #[test]
    fn lernen_the_chord_resolves_as_the_loss_falls() {
        let tense = chord(1.0);
        let seconds = tense.iter().zip(tense.iter().skip(1)).filter(|(a, b)| (*b - *a).abs() < 1.6).count();
        assert!(seconds >= 1, "no minor second at full tension: {tense:?}");
        assert_eq!(chord(0.0), OPEN);
    }

    /// Of a second's sound, the share of its energy (80..2000 Hz) within
    /// 1.5 Hz of a harmonic of the scene's open chord or of a note of the
    /// leitmotif's scale (its melody is in tune too; the cluster's minor
    /// seconds and tritone are not in it).
    fn in_tune(sound: &[f32], scene: usize) -> f32 {
        let mono: Vec<f32> = sound.as_chunks::<2>().0.iter().map(|[a, b]| a + b).collect();
        let n = mono.len();
        let mut tones = Vec::new();
        let scale = theme::THEME.iter().flat_map(|(p, _)| [p - 12.0, *p, p + 12.0, p + 24.0, p + 36.0]);
        for o in OPEN.into_iter().chain(scale) {
            for h in 1..40 {
                tones.push(hz(root(scene, scene) + o) * h as f32);
            }
        }
        let windowed: Vec<f64> = mono.iter().enumerate().map(|(i, x)| f64::from(*x) * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos())).collect();
        let (mut on, mut all) = (0.0f64, 0.0f64);
        for bin in 80..2000 {
            let w = std::f64::consts::TAU * bin as f64 / f64::from(SR);
            let (c, s) = (w.cos(), w.sin());
            let (mut pr, mut pi) = (1.0f64, 0.0f64);
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for x in &windowed {
                re += x * pr;
                im += x * pi;
                (pr, pi) = (pr * c - pi * s, pr * s + pi * c);
            }
            let p = re * re + im * im;
            all += p;
            if tones.iter().any(|f| (f - bin as f32).abs() <= 1.5) {
                on += p;
            }
        }
        (on / all.max(1e-12)) as f32
    }

    /// While the loss is high the sound lies off the chord's harmonics
    /// (detuned, clustered, noisy); once it has fallen it lies on them.
    #[test]
    fn lernen_the_sound_tunes_as_the_loss_falls() {
        // The Mark I, whose stand-in Sim's loss falls from the first second
        // and whose sound is held tones; a second in, and near the end.
        // (The other scenes' stand-ins hold their loss at first while only
        // the root sounds, or cycle it, or sing syllables whose short
        // notes no 1.5 Hz bin can hold.)
        let scene = 1;
        let mut score = Score::new(120.0, &[shot(scene, 12)]);
        let out = render(&mut score, 20.0);
        let second = 2 * SR as usize;
        let early = in_tune(out.get(second..2 * second).unwrap_or(&[]), scene);
        let late = in_tune(out.get(18 * second..19 * second).unwrap_or(&[]), scene);
        println!("scene {scene}: in tune early {early:.3}, late {late:.3}");
        assert!(late > early + 0.15, "scene {scene}: early {early}, late {late}");
    }

    /// A LERNEN shot hears the GPU's live metrics when there are, its own
    /// Sim's when not, and changing source plays no burst of updates.
    #[test]
    fn lernen_prefers_the_live_metrics() {
        let Some(sim) = crate::sets::sim_for("ki.perzeptron") else { return };
        let mut voice = Voice::new(1, 1, sim, 0.5);
        voice.block(0.1, 20.0, None);
        let own = voice.accuracy;
        let live = Metrics { loss: 0.5, accuracy: 0.9, step: 5000.0, event: 1.0, extra: [0.0; 4] };
        voice.block(0.2, 20.0, Some(live));
        assert!((voice.accuracy - 0.9).abs() < 1e-6 && (own - 0.9).abs() > 1e-3, "heard {} (own {own})", voice.accuracy);
        assert_eq!(voice.step, 5000.0, "the switch to the GPU is no leap of 5000 updates");
        assert!(voice.strikes.iter().all(|s| s.env < 1e-5), "a burst of notes at the switch");
        voice.block(0.3, 20.0, None);
        assert!((voice.accuracy - 0.9).abs() > 1e-3, "back on its own Sim");
    }

    /// The finale holds its chord from the final downbeat, and not before.
    #[test]
    fn lernen_the_finale_holds_its_last_chord() {
        let mut score = Score::new(120.0, &[shot(11, 12)]);
        let held = |score: &Score| score.shots.first().and_then(|p| p.voice.as_ref()).is_some_and(|v| matches!(v.kit, Some(Kit::Lenia { held: true, .. })));
        let before = render(&mut score, 21.9);
        assert!(!held(&score), "held before the final downbeat");
        let after = render(&mut score, 1.5);
        assert!(held(&score), "no chord held on the final downbeat");
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt();
        assert!(rms(&after) > 0.5 * rms(before.get(before.len() - after.len()..).unwrap_or(&[])), "the held chord is quiet");
    }

    /// A sound's share of energy below 150 Hz, above 2 kHz, and its
    /// steadiness (how little its level changes from 50 ms to 50 ms).
    fn palette(sound: &[f32]) -> [f32; 3] {
        let mono: Vec<f32> = sound.as_chunks::<2>().0.iter().map(|[a, b]| 0.5 * (a + b)).collect();
        let (mut low, mut high) = (dsp::OnePole::new(SR, 150.0), dsp::OnePole::new(SR, 2000.0));
        let (mut el, mut eh, mut all) = (0.0f64, 0.0f64, 0.0f64);
        for x in &mono {
            let (a, b) = (dsp::Part::run(&mut low, *x), high.high(*x));
            el += f64::from(a * a);
            eh += f64::from(b * b);
            all += f64::from(x * x);
        }
        let windows: Vec<f32> = mono.chunks(2400).map(|w| (w.iter().map(|x| x * x).sum::<f32>() / w.len().max(1) as f32).sqrt()).collect();
        let mean = windows.iter().sum::<f32>() / windows.len().max(1) as f32;
        let change = windows.iter().zip(windows.iter().skip(1)).map(|(a, b)| (a - b).abs()).sum::<f32>() / windows.len().max(1) as f32;
        [(el / all.max(1e-12)) as f32, (eh / all.max(1e-12)) as f32, 1.0 - (change / mean.max(1e-9)).min(1.0)]
    }

    /// QUANTEN, SCHWARZES LOCH and KOSMOS sound measurably different, scene
    /// for scene: the black hole the deepest by far.
    #[test]
    fn lernen_the_new_palettes_differ() {
        for name in [("titel", "titel", "titel"), ("doppelspalt", "scheibe", "netz"), ("quantencomputer", "verschmelzung", "pulsar")] {
            let sound = |set: String| {
                let mut score = Score::new(120.0, &[Shot { bars: 10, set, mood: Mood::Elegy }]);
                palette(&render(&mut score, 6.0))
            };
            let q = sound(format!("quanten.{}", name.0));
            let l = sound(format!("loch.{}", name.1));
            let k = sound(format!("kosmos.{}", name.2));
            println!("{name:?}: quanten {q:?} loch {l:?} kosmos {k:?}");
            let apart = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max);
            assert!(l[0] > q[0] + 0.2 && l[0] > k[0] + 0.2, "{name:?}: the black hole is not the deepest: {l:?} {q:?} {k:?}");
            assert!(apart(q, k) > 0.045, "{name:?}: QUANTEN and KOSMOS sound alike: {q:?} {k:?}");
        }
    }

    /// The chirp climbs from 35 Hz toward the merger, faster at the end.
    #[test]
    fn lernen_the_chirp_climbs_to_the_merger() {
        let f: Vec<f32> = (0..=10).map(|k| loch::chirp(k as f32 / 10.0)).collect();
        assert!(f.windows(2).all(|w| w[1] > w[0]), "{f:?}");
        assert!((f[0] - 35.0).abs() < 1e-3 && f[10] > 200.0 && f[10] < 300.0, "{f:?}");
        assert!(f[10] - f[9] > 4.0 * (f[1] - f[0]), "no sweep up at the end: {f:?}");
    }

    fn hear(t: f32, acc: f32, event: f32) -> Hear {
        Hear { t, len: 24.0, beat: 0.5, tension: 1.0 - acc, acc, event, root: 40.0, noise: 0.0 }
    }

    /// Past the event horizon the plunge holds a silence: only the deepest
    /// drone, and none of the voice's chord.
    #[test]
    fn lernen_the_horizon_is_a_held_silence() {
        let mut kit = loch::Kit::new(9, 3);
        let level = |kit: &mut loch::Kit, from: f32, acc: f32| {
            let n = SR as usize;
            let mut e = 0.0;
            for i in 0..n {
                let (l, r) = kit.run(&hear(from + i as f32 / SR, acc, 0.5));
                e += l * l + r * r;
            }
            (e / n as f32).sqrt()
        };
        let before = level(&mut kit, 0.0, 0.5);
        assert!(kit.hush() > 0.99, "hushed before the horizon");
        let _ = level(&mut kit, 1.0, 0.9);
        let after = level(&mut kit, 2.0, 0.6);
        assert!(kit.hush() < 0.01, "the voice still sounds past the horizon ({})", kit.hush());
        assert!(after < 0.6 * before && after > 0.0, "no held silence: {before} then {after}");
    }

    /// The pulsar clicks exactly periodically: four a beat, every beat.
    #[test]
    fn lernen_the_pulsar_keeps_exact_time() {
        let mut kit = kosmos::Kit::new(10, 5);
        let mut onsets = Vec::new();
        let mut last = 0;
        for i in 0..(4.0 * SR) as usize {
            let _ = kit.run(&hear(i as f32 / SR, 0.5, 1.0));
            if kit.clicks() != last {
                last = kit.clicks();
                onsets.push(i);
            }
        }
        let gaps: Vec<usize> = onsets.windows(2).map(|w| w[1] - w[0]).collect();
        let want = (kit.period(0.5) * SR) as usize;
        assert!(gaps.len() > 20 && gaps.iter().all(|g| g.abs_diff(want) <= 1), "{gaps:?} (want {want})");
    }
}
