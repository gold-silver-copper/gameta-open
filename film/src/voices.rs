//! Voices of the films' own, played beside the catalogue's instruments: a chip pulse
//! lead, a dubstep wub, basses, a snare, a supersaw, and a noise sweep for risers and
//! impacts. Each is a [`Voice`], and sits on a sheet as an [`Own`].

use dsp::{Crush, FmPair, Formant, Osc, Part, Reverb, SR, Svf, Wave, White};
use std::sync::Arc;
use synth::instruments::node::catalogue::write;
use synth::sheet::{Note, Plays, Sound, Who};
use synth::song::{Activity, Kind, Node, Pair, PortSpec, Prepare, Q, Run, Shape, SongBuilder, What};

/// One player, one note at a time or as many as it keeps itself.
pub trait Voice: Send {
    /// Starts `sound` at `loud` (0..1), lasting `frames` samples.
    fn strike(&mut self, sound: Sound, loud: f32, frames: u64);
    /// Adds its next interleaved stereo samples into `out`.
    fn render(&mut self, out: &mut [f32]);
    /// Silences it at once.
    fn hush(&mut self);
    /// Whether its notes are there for as long as they are written: one that is jumped
    /// into goes on, where a struck one is left out.
    fn holds(&self) -> bool {
        false
    }
}

type Make = dyn Fn() -> Box<dyn Voice> + Send + Sync;

/// A [`Voice`] as a player on a sheet. Two are the same player if they are called the
/// same: `name` says all that makes one of them another.
#[derive(Clone)]
pub struct Own {
    name: String,
    make: Arc<Make>,
}

impl Own {
    /// Who sits in a seat: the voice `make` makes, called `name`.
    pub fn seat<V: Voice + 'static>(name: String, make: impl Fn() -> V + Send + Sync + 'static) -> Who {
        Who::Own(Arc::new(Own { name, make: Arc::new(move || Box::new(make())) }))
    }
}

impl PartialEq for Own {
    fn eq(&self, other: &Own) -> bool {
        self.name == other.name
    }
}

impl std::fmt::Debug for Own {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

impl Plays for Own {
    fn play(&self, s: &mut SongBuilder, notes: &[Note]) -> Result<Vec<Pair>, String> {
        let n = s.add(self.clone());
        write(s, n, (&self.name, (self.make)().holds()), notes, Some)?;
        Ok(vec![n.pair()])
    }
}

impl Kind for Own {
    type Hit = Sound;
    const PORTS: &'static [PortSpec] = &[];
    const MODS: &'static [synth::song::ModSpec] = &[];

    fn shape(&self) -> Shape {
        Shape { audio_out: 2, tail: 6 * 96_000, fixed_pool: 1, ..Shape::default() }
    }

    fn make(&self, _: Prepare) -> Box<dyn Node> {
        Box::new(Playing { voice: (self.make)(), buf: [0.0; 2 * Q] })
    }

    fn playable(hit: &Sound) -> bool {
        !matches!(hit, Sound::Pitch(p) if !p.is_finite())
    }
}

struct Playing {
    voice: Box<dyn Voice>,
    buf: [f32; 2 * Q],
}

impl Node for Playing {
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames().min(Q);
        let Some(buf) = self.buf.get_mut(..2 * n) else { return Activity::Advance };
        buf.fill(0.0);
        // (Each note on its own frame. A voice counts its notes' lengths itself.)
        let mut rest = buf;
        let mut at = 0;
        for e in cx.events() {
            if let What::On { hit, velocity, elapsed, span } = e.what
                && let Some(sound) = cx.hit::<Sound>(hit)
            {
                let to = (e.at as usize).clamp(at, n);
                let (now, after) = std::mem::take(&mut rest).split_at_mut(2 * (to - at));
                self.voice.render(now);
                (rest, at) = (after, to);
                self.voice.strike(*sound, velocity, span.saturating_sub(elapsed).max(1));
            }
        }
        self.voice.render(rest);
        for side in 0..2 {
            let buf = self.buf.iter().skip(side).step_by(2);
            for (o, x) in cx.output(side).iter_mut().zip(buf) {
                *o = *x;
            }
        }
        Activity::Advance
    }

    fn reset(&mut self) {
        self.voice.hush();
    }
}

/// A chip voice: a pulse wave with its width swept, a glide between
/// notes, vibrato that comes in on a held note; crushed to 6 bits at 11
/// kHz when `crush` (the PET's).
pub struct Pulse {
    osc: Osc,
    pitch: f32,
    glide: f32,
    left: u64,
    age: u64,
    env: f32,
    loud: f32,
    width: f32,
    vibrato: f32,
    crush: bool,
    hold: f32,
    held: f32,
}

impl Pulse {
    pub fn new(width: f32, vibrato: f32, crush: bool) -> Pulse {
        Pulse { osc: Osc::new(SR, Wave::Pulse(width)), pitch: 69.0, glide: 69.0, left: 0, age: 0, env: 0.0, loud: 0.0, width, vibrato, crush, hold: 0.0, held: 0.0 }
    }
}

impl Voice for Pulse {
    fn strike(&mut self, sound: Sound, loud: f32, frames: u64) {
        if let Sound::Pitch(p) = sound {
            if self.env < 0.01 {
                self.glide = p;
            }
            self.pitch = p;
            self.left = frames;
            self.age = 0;
            self.loud = loud;
        }
    }

    fn render(&mut self, out: &mut [f32]) {
        let attack = 1.0 - (-1.0 / (0.003 * SR)).exp();
        let release = 1.0 - (-1.0 / (0.05 * SR)).exp();
        let slide = 1.0 - (-1.0 / (0.015 * SR)).exp();
        for [l, r] in out.as_chunks_mut::<2>().0 {
            let on = self.left > 0;
            self.left = self.left.saturating_sub(1);
            let target = if on { self.loud } else { 0.0 };
            self.env += (target - self.env) * if on { attack } else { release };
            self.glide += (self.pitch - self.glide) * slide;
            let sec = self.age as f32 / SR;
            self.age += 1;
            let vib = ((sec - 0.18) / 0.3).clamp(0.0, 1.0) * self.vibrato * (sec * 5.5 * std::f32::consts::TAU).sin();
            self.osc.wave = Wave::Pulse(self.width + 0.12 * (sec * 0.8 + self.glide * 0.1).sin());
            let mut x = self.osc.next(dsp::hz(self.glide + vib)) * self.env * 0.22;
            if self.crush {
                self.hold += 11_025.0 / SR;
                if self.hold >= 1.0 {
                    self.hold -= 1.0;
                    self.held = (x * 32.0).round() / 32.0;
                }
                x = self.held;
            }
            *l += x;
            *r += x;
        }
    }

    fn hush(&mut self) {
        self.left = 0;
        self.env = 0.0;
    }

    fn holds(&self) -> bool {
        true
    }
}

/// How a wub sounds: where its filter rests and how far it opens, its
/// resonance and drive, how far apart its saws are, and how many octaves
/// over the note they sit (the sine sub stays on the note).
#[derive(Clone, Copy, Debug)]
pub struct Timbre {
    pub low: f32,
    pub open: f32,
    pub resonance: f32,
    pub drive: f32,
    pub detune: f32,
    pub octave: f32,
    pub sub: f32,
}

impl Timbre {
    /// TERMINAL COLLECTIVE's: deep and round.
    pub const FILM: Timbre = Timbre { low: 90.0, open: 1100.0, resonance: 1.6, drive: 1.6, detune: 0.003, octave: 2.0, sub: 0.5 };
}

/// The wub: two saws a few cents apart, an octave or two over the note,
/// through a low-pass whose cutoff an LFO opens and shuts `rate` times a
/// beat (shut at the note's start, so each one says "wub"), driven; a
/// clean sine on the note itself holds the floor. Mono, centred.
pub struct Wub {
    rate: f32,
    bpm: f32,
    timbre: Timbre,
    saws: [Osc; 2],
    sub: Osc,
    filter: Svf,
    pitch: f32,
    left: u64,
    age: u64,
    env: f32,
    loud: f32,
}

impl Wub {
    pub fn new(rate: f32, bpm: f32, timbre: Timbre) -> Wub {
        Wub {
            rate,
            bpm,
            timbre,
            saws: [Osc::new(SR, Wave::Saw), Osc::new(SR, Wave::Saw).at(0.37)],
            sub: Osc::new(SR, Wave::Sine),
            filter: Svf::new(SR, 100.0, 1.6),
            pitch: 33.0,
            left: 0,
            age: 0,
            env: 0.0,
            loud: 0.0,
        }
    }
}

impl Voice for Wub {
    fn strike(&mut self, sound: Sound, loud: f32, frames: u64) {
        if let Sound::Pitch(p) = sound {
            self.pitch = p;
            self.left = frames;
            self.age = 0;
            self.loud = loud;
        }
    }

    fn render(&mut self, out: &mut [f32]) {
        if self.env < 1e-5 && self.left == 0 {
            return;
        }
        let attack = 1.0 - (-1.0 / (0.004 * SR)).exp();
        let release = 1.0 - (-1.0 / (0.03 * SR)).exp();
        let t = self.timbre;
        let f = dsp::hz(self.pitch);
        for [l, r] in out.as_chunks_mut::<2>().0 {
            let on = self.left > 0;
            self.left = self.left.saturating_sub(1);
            let target = if on { self.loud } else { 0.0 };
            self.env += (target - self.env) * if on { attack } else { release };
            if self.env < 1e-5 && !on {
                continue;
            }
            let beats = self.age as f32 / SR * self.bpm / 60.0;
            self.age += 1;
            let lfo = 0.5 - 0.5 * (beats * self.rate * std::f32::consts::TAU).cos();
            let cutoff = t.low + t.open * lfo * lfo * self.loud;
            let raw = self.saws[0].next(f * t.octave * (1.0 + t.detune)) + self.saws[1].next(f * t.octave * (1.0 - t.detune));
            let low = self.filter.tick(cutoff, t.resonance, raw).low;
            let wub = (low * t.drive).tanh() * 0.42;
            let floor = self.sub.next(f) * t.sub;
            let x = (wub + floor) * self.env;
            *l += x;
            *r += x;
        }
    }

    fn hush(&mut self) {
        self.left = 0;
        self.env = 0.0;
    }

    fn holds(&self) -> bool {
        true
    }
}

/// A noise sweep over the note's length: rising (a riser before a drop,
/// its band-pass climbing and swelling) or falling (an impact's tail, a
/// thump and a downward hiss).
pub struct Sweep {
    up: bool,
    noise: White,
    filter: Svf,
    thump: Osc,
    left: u64,
    len: u64,
    loud: f32,
}

impl Sweep {
    pub fn new(up: bool, seed: u32) -> Sweep {
        Sweep { up, noise: White::new(seed), filter: Svf::new(SR, 400.0, 2.0), thump: Osc::new(SR, Wave::Sine), left: 0, len: 1, loud: 0.0 }
    }
}

impl Voice for Sweep {
    fn strike(&mut self, _sound: Sound, loud: f32, frames: u64) {
        self.left = frames;
        self.len = frames.max(1);
        self.loud = loud;
    }

    fn render(&mut self, out: &mut [f32]) {
        for [l, r] in out.as_chunks_mut::<2>().0 {
            if self.left == 0 {
                continue;
            }
            self.left -= 1;
            let k = 1.0 - self.left as f32 / self.len as f32;
            let (freq, gain) = if self.up { (300.0 + 9000.0 * k * k, k * k) } else { (6000.0 * (1.0 - k) + 200.0, (1.0 - k).powi(2)) };
            let n = self.filter.tick(freq, 2.0, self.noise.sample()).band;
            let mut x = n * gain * self.loud * 0.35;
            if !self.up {
                let s = k * self.len as f32 / SR;
                x += self.thump.next(55.0 * (-s * 6.0).exp() + 35.0) * (-s * 5.0).exp() * self.loud * 0.6;
            }
            *l += x;
            *r += x;
        }
    }

    fn hush(&mut self) {
        self.left = 0;
    }
}

/// The rates a bass note's wobble can run at, wobbles a beat: [`bass_sound`]
/// encodes a pitch and rate index `i` into a [`Sound::Pitch`]; 0 holds the
/// sound still (open as far as the note is loud).
pub const RATES: [f32; 10] = [0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0];

/// Packs a bass MIDI `pitch` and wobble-rate index `rate` into a [`Sound`].
pub fn bass_sound(pitch: i32, rate: u8) -> Sound {
    Sound::Pitch(pitch as f32 + f32::from(rate) * 256.0)
}

/// The kinds of bass sound a song's bank is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BassKind {
    /// Two saws through a low-pass the wobble opens and shuts: "wub".
    Wub,
    /// FM: a sine modulator bending a sine carrier, the wobble sweeping
    /// how hard (the index) and the ratio drifting: a metallic growl.
    Growl,
    /// A buzz through three vowel resonances, the wobble moving the
    /// vowel: a bass that talks ("yoy", "wow", "ow").
    Talk,
    /// Three detuned saws beating slowly against each other, a notch
    /// drifting through them: the dark reese of drum and bass.
    Reese,
    /// A saw stack whose pitch falls onto the note from above (or rises
    /// off it), the filter following.
    Dive,
    /// A square and saw crushed to a few bits: a short gritty stab.
    Crush,
    /// The clean sine alone.
    Sub,
}

#[cfg(test)]
impl BassKind {
    pub fn name(self) -> &'static str {
        match self {
            BassKind::Wub => "wub",
            BassKind::Growl => "growl",
            BassKind::Talk => "talker",
            BassKind::Reese => "reese",
            BassKind::Dive => "dive",
            BassKind::Crush => "crush",
            BassKind::Sub => "sub",
        }
    }
}

/// How one bass sound of a bank sounds. Each kind reads the fields it
/// needs; the sine sub under every kind sits on the note itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BassTone {
    pub kind: BassKind,
    /// How many octaves over the note the tone sits (1 on it, 2 an octave up).
    pub octave: f32,
    /// Where its filter rests and how far the wobble opens it (Hz).
    pub low: f32,
    pub open: f32,
    pub resonance: f32,
    /// How hard it is driven into a soft clip.
    pub drive: f32,
    /// How far apart its saws are (a fraction of the pitch).
    pub detune: f32,
    /// Growl: the modulator's ratio to the carrier, the modulation index
    /// shut and open (turns), and how far the ratio drifts with the wobble.
    pub ratio: f32,
    pub index: (f32, f32),
    pub drift: f32,
    /// Talk: the vowels it moves between (0 a, 1 e, 2 i, 3 o, 4 u) and how
    /// far its formants are shifted (1 a voice, below 1 bigger).
    pub vowels: (f32, f32),
    pub shift: f32,
    /// Dive: semitones it starts above the note (below 0: it rises that
    /// far off the note instead).
    pub dive: f32,
    /// Crush: bits and the rate it is held at (Hz), and the seconds a
    /// stab dies over.
    pub bits: f32,
    pub hold: f32,
    pub decay: f32,
    /// The sine sub's level.
    pub sub: f32,
}

impl BassTone {
    /// A plain tone of `kind`, every field in the middle of its range.
    pub fn plain(kind: BassKind) -> BassTone {
        BassTone {
            kind,
            octave: 2.0,
            low: 90.0,
            open: 1400.0,
            resonance: 1.8,
            drive: 2.0,
            detune: 0.005,
            ratio: 1.0,
            index: (0.1, 1.2),
            drift: 0.0,
            vowels: (3.0, 2.0),
            shift: 0.8,
            dive: 12.0,
            bits: 5.0,
            hold: 6000.0,
            decay: 0.2,
            sub: 0.5,
        }
    }
}

/// A bass sound of a song's bank: one [`BassTone`], monophonic, centred,
/// the wobble rate each note's stroke ([`RATES`]), counted in beats from
/// the note's start so it locks to the tempo. Under every kind a clean
/// sine on the note holds the floor (an octave up if the note is under
/// 30 Hz), and a high-pass at 30 Hz keeps anything below out.
pub struct Bass {
    tone: BassTone,
    bpm: f32,
    rate: f32,
    saws: [Osc; 3],
    square: Osc,
    sub: Osc,
    fm: FmPair,
    filter: Svf,
    notch: Svf,
    formant: Formant,
    crusher: Crush,
    floor: [dsp::Biquad; 2],
    pitch: f32,
    left: u64,
    len: u64,
    age: u64,
    env: f32,
    loud: f32,
}

impl Bass {
    pub fn new(tone: BassTone, bpm: f32) -> Bass {
        let mut fm = FmPair::new(SR, tone.ratio);
        fm.feedback = 0.3;
        let mut crusher = Crush::new(SR);
        crusher.set(&[tone.hold, tone.bits]);
        Bass {
            tone,
            bpm,
            rate: 0.0,
            saws: [Osc::new(SR, Wave::Saw), Osc::new(SR, Wave::Saw).at(0.37), Osc::new(SR, Wave::Saw).at(0.71)],
            square: Osc::new(SR, Wave::Pulse(0.5)),
            sub: Osc::new(SR, Wave::Sine),
            fm,
            filter: Svf::new(SR, 200.0, 1.0),
            notch: Svf::new(SR, 600.0, 1.0),
            formant: Formant::new(SR, tone.vowels.0),
            crusher,
            floor: [dsp::Biquad::highpass(SR, 30.0, 0.7); 2],
            pitch: 33.0,
            left: 0,
            len: 1,
            age: 0,
            env: 0.0,
            loud: 0.0,
        }
    }

    /// One sample of the tone (not the sub) at `f` Hz, the wobble at `lfo`
    /// (0 shut .. 1 open), `k` of the way through the note, `sec` into it.
    fn tone(&mut self, f: f32, lfo: f32, k: f32, sec: f32) -> f32 {
        let t = self.tone;
        let ft = f * t.octave;
        match t.kind {
            BassKind::Wub => {
                let raw = self.saws[0].next(ft * (1.0 + t.detune)) + self.saws[1].next(ft * (1.0 - t.detune));
                let cutoff = t.low + t.open * lfo * lfo * self.loud;
                let low = self.filter.tick(cutoff, t.resonance, raw).low;
                (low * t.drive).tanh() * 0.42
            }
            BassKind::Growl => {
                self.fm.ratio = t.ratio * (1.0 + t.drift * lfo);
                let index = t.index.0 + (t.index.1 - t.index.0) * lfo * self.loud;
                let x = self.fm.next(ft, index);
                let cutoff = t.low + t.open * (0.25 + 0.75 * lfo);
                let low = self.filter.tick(cutoff, t.resonance, (x * t.drive).tanh()).low;
                (low * 1.6).tanh() * 0.4
            }
            BassKind::Talk => {
                let buzz = self.saws[0].next(ft) + 0.6 * self.square.next(ft * 1.003);
                let buzz = (buzz * t.drive).tanh();
                if self.age.is_multiple_of(32) {
                    let v = t.vowels.0 + (t.vowels.1 - t.vowels.0) * lfo;
                    self.formant.set(v, t.shift);
                }
                let voice = self.formant.run(buzz);
                let body = self.filter.tick(t.low * 2.0, 0.8, buzz).low;
                ((voice * 1.4 + body * 0.35) * 1.5).tanh() * 0.42
            }
            BassKind::Reese => {
                let d = t.detune * (1.0 + 0.4 * (sec * 0.35 * std::f32::consts::TAU).sin());
                let raw = self.saws[0].next(ft * (1.0 + d)) + self.saws[1].next(ft * (1.0 - d)) + 0.7 * self.saws[2].next(ft * (1.0 + 0.37 * d));
                let at = 350.0 * (1.0 + 2.5 * (0.5 - 0.5 * (sec * 0.21 * std::f32::consts::TAU).cos()));
                let phased = self.notch.tick(at, 0.9, raw).notch;
                let cutoff = t.low + t.open * (0.35 + 0.65 * lfo) * self.loud;
                let low = self.filter.tick(cutoff, t.resonance, phased).low;
                (low * t.drive).tanh() * 0.36
            }
            BassKind::Dive => {
                let fall = if t.dive >= 0.0 { t.dive * (1.0 - k).powi(3) } else { -t.dive * k * k };
                let fd = ft * (fall / 12.0).exp2();
                let raw = self.saws[0].next(fd * (1.0 + t.detune)) + self.saws[1].next(fd * (1.0 - t.detune));
                let open = if t.dive >= 0.0 { 1.0 - k } else { k };
                let cutoff = t.low + t.open * (0.3 + 0.7 * open) * (0.6 + 0.4 * lfo);
                let low = self.filter.tick(cutoff, t.resonance, raw).low;
                (low * t.drive).tanh() * 0.42
            }
            BassKind::Crush => {
                let raw = self.square.next(ft) * 0.7 + self.saws[0].next(ft * 1.5 * (1.0 + t.detune)) * 0.5;
                self.crusher.set(&[t.hold, t.bits + 3.0 * (1.0 - lfo)]);
                let crushed = self.crusher.run((raw * t.drive).tanh() * 0.9);
                let stab = 0.3 + 0.7 * (-sec / t.decay.max(0.02)).exp();
                let smooth = self.filter.tick(6500.0, 0.7, crushed).low;
                smooth * stab * 0.4
            }
            BassKind::Sub => 0.0,
        }
    }
}

impl Voice for Bass {
    fn strike(&mut self, sound: Sound, loud: f32, frames: u64) {
        if let Sound::Pitch(raw) = sound {
            let idx = (raw / 256.0).floor().max(0.0) as usize;
            self.rate = RATES.get(idx).copied().unwrap_or(0.0);
            self.pitch = raw - (idx as f32) * 256.0;
            self.left = frames;
            self.len = frames.max(1);
            self.age = 0;
            self.loud = loud;
        }
    }

    fn render(&mut self, out: &mut [f32]) {
        if self.env < 1e-5 && self.left == 0 {
            return;
        }
        let attack = 1.0 - (-1.0 / (0.003 * SR)).exp();
        let release = 1.0 - (-1.0 / (0.025 * SR)).exp();
        let f = dsp::hz(self.pitch);
        let floor = if f < 30.0 { f * 2.0 } else { f };
        for [l, r] in out.as_chunks_mut::<2>().0 {
            let on = self.left > 0;
            self.left = self.left.saturating_sub(1);
            let target = if on { self.loud } else { 0.0 };
            self.env += (target - self.env) * if on { attack } else { release };
            if self.env < 1e-5 && !on {
                continue;
            }
            let sec = self.age as f32 / SR;
            let k = (self.age as f32 / self.len as f32).min(1.0);
            self.age += 1;
            let beats = sec * self.bpm / 60.0;
            let lfo = if self.rate > 0.0 { 0.5 - 0.5 * (beats * self.rate * std::f32::consts::TAU).cos() } else { 0.55 + 0.45 * self.loud };
            let tone = self.tone(f, lfo, k, sec) * 1.4;
            let s = self.sub.next(floor);
            // (the sub alone gets a touch of its octave, heard on small speakers)
            let octave = if self.tone.kind == BassKind::Sub { 0.15 * s * s.abs() } else { 0.0 };
            let sub = (s + octave) * self.tone.sub + tone;
            let [a, b] = &mut self.floor;
            let x = b.run(a.run(sub)) * self.env;
            *l += x;
            *r += x;
        }
    }

    fn hush(&mut self) {
        self.left = 0;
        self.env = 0.0;
    }

    fn holds(&self) -> bool {
        true
    }
}

/// How a song's big snare is tuned: its body's pitch, how long its noise
/// rings, how much clap is in it, and how much its plate keeps each time round (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnareTone {
    pub body: f32,
    pub ring: f32,
    pub clap: f32,
    pub plate: f32,
}

/// The big snare: a body (two sines falling onto their pitch), a burst of
/// band-passed noise, a clap (three quick bursts and a tail), driven
/// together and sent into a plate of its own, wet. The kit's own snare is
/// played with it on another track.
pub struct Snare {
    tone: SnareTone,
    noise: White,
    bands: [Svf; 2],
    body: [Osc; 2],
    plate: Reverb,
    age: u64,
    loud: f32,
    /// Frames since the last hit: the plate rings for a while, then rests.
    quiet: u64,
}

impl Snare {
    pub fn new(tone: SnareTone, seed: u32) -> Snare {
        // (As long as a plate that keeps so much four times in each round of 0.73 s; no
        // walls in it, and all of its lows.)
        let seconds = -0.544 / tone.plate.clamp(0.3, 0.92).log10();
        let mut plate = Reverb::new(SR);
        plate.set(&[seconds, 0.3, 1.0, 0.012, 0.0, 20.0, 0.0, 1.0]);
        Snare {
            tone,
            noise: White::new(seed),
            bands: [Svf::new(SR, 4200.0, 0.8), Svf::new(SR, 1300.0, 1.6)],
            body: [Osc::new(SR, Wave::Sine), Osc::new(SR, Wave::Sine)],
            plate,
            age: u64::MAX / 2,
            loud: 0.0,
            quiet: u64::MAX / 2,
        }
    }
}

impl Voice for Snare {
    fn strike(&mut self, _sound: Sound, loud: f32, _frames: u64) {
        self.age = 0;
        self.loud = loud;
        self.quiet = 0;
    }

    fn render(&mut self, out: &mut [f32]) {
        let t = self.tone;
        for [l, r] in out.as_chunks_mut::<2>().0 {
            if self.quiet > (6.0 * SR) as u64 {
                continue;
            }
            self.quiet += 1;
            let s = self.age as f32 / SR;
            self.age = self.age.saturating_add(1);
            let mut dry = 0.0;
            if s < 0.6 {
                let fall = 1.0 + 0.8 * (-s / 0.012).exp();
                let body = self.body[0].next(t.body * fall) + 0.5 * self.body[1].next(t.body * 1.62 * fall);
                let n = self.noise.sample();
                let hiss = self.bands[0].outputs(n).band * (-s / t.ring.max(0.03)).exp();
                // the clap: bursts at 0, 9 and 18 ms, then its tail
                let burst = |at: f32| if s >= at { (-(s - at) / 0.004).exp() } else { 0.0 };
                let clap_env = burst(0.0) * 0.8 + burst(0.009) * 0.9 + burst(0.018) + 0.5 * (-s / 0.07).exp() * (s >= 0.018) as u8 as f32;
                let clap = self.bands[1].outputs(n).band * clap_env;
                dry = body * (-s / 0.09).exp() * 0.8 + hiss * 1.3 + clap * t.clap * 1.5;
                dry = (dry * 1.4 * self.loud).tanh() * 0.55;
            }
            let (a, b) = self.plate.run_mono(dry * 0.7);
            *l += dry + a * 0.63;
            *r += dry + b * 0.63;
        }
    }

    fn hush(&mut self) {
        self.age = u64::MAX / 2;
    }
}

/// A supersaw: up to four notes at once, each six saws spread a little in
/// pitch and across the sides, through a low-pass that opens as the note
/// starts and settles: the big lead and chords of melodic dubstep.
pub struct Supersaw {
    notes: [SawNote; 4],
    spread: f32,
    bright: f32,
    next: usize,
}

struct SawNote {
    saws: [Osc; 6],
    filter: [Svf; 2],
    pitch: f32,
    left: u64,
    age: u64,
    env: f32,
    loud: f32,
}

impl Supersaw {
    pub fn new(spread: f32, bright: f32) -> Supersaw {
        let note = |k: usize| SawNote {
            saws: std::array::from_fn(|i| Osc::new(SR, Wave::Saw).at((i * 7 + k * 3) as f32 * 0.137)),
            filter: [Svf::new(SR, 2000.0, 0.7); 2],
            pitch: 69.0,
            left: 0,
            age: 0,
            env: 0.0,
            loud: 0.0,
        };
        Supersaw { notes: std::array::from_fn(note), spread, bright, next: 0 }
    }
}

impl Voice for Supersaw {
    fn strike(&mut self, sound: Sound, loud: f32, frames: u64) {
        if let Sound::Pitch(p) = sound {
            self.next = (self.next + 1) % self.notes.len();
            if let Some(n) = self.notes.get_mut(self.next) {
                n.pitch = p;
                n.left = frames;
                n.age = 0;
                n.loud = loud;
            }
        }
    }

    fn render(&mut self, out: &mut [f32]) {
        let attack = 1.0 - (-1.0 / (0.008 * SR)).exp();
        let release = 1.0 - (-1.0 / (0.18 * SR)).exp();
        let cut_step = (-1.0 / (0.35 * SR)).exp();
        const SPREAD: [f32; 6] = [-1.0, -0.6, -0.2, 0.2, 0.6, 1.0];
        for n in &mut self.notes {
            if n.env < 1e-5 && n.left == 0 {
                continue;
            }
            let f = dsp::hz(n.pitch);
            let mut cut_env = (-(n.age as f32) / (0.35 * SR)).exp();
            for [l, r] in out.as_chunks_mut::<2>().0 {
                let on = n.left > 0;
                n.left = n.left.saturating_sub(1);
                let target = if on { n.loud } else { 0.0 };
                n.env += (target - n.env) * if on { attack } else { release };
                n.age += 1;
                let mut side = [0.0f32; 2];
                for (i, (o, w)) in n.saws.iter_mut().zip(SPREAD).enumerate() {
                    let x = o.next(f * (1.0 + w * self.spread));
                    if let Some(v) = side.get_mut(i % 2) {
                        *v += x;
                    }
                }
                let cutoff = 600.0 + self.bright * (0.45 + 0.55 * cut_env);
                cut_env *= cut_step;
                let [fl, fr] = &mut n.filter;
                let a = fl.tick(cutoff, 0.8, side[0]).low;
                let b = fr.tick(cutoff, 0.8, side[1]).low;
                *l += a * n.env * 0.11;
                *r += b * n.env * 0.11;
            }
        }
    }

    fn hush(&mut self) {
        for n in &mut self.notes {
            n.left = 0;
            n.env = 0.0;
        }
    }

    fn holds(&self) -> bool {
        true
    }
}

/// The riser a held build plays: saws climbing an octave and a half as
/// the build rises, a filter opening with them and a breath of noise on
/// top. Not a note: the player sets how far the build has risen.
pub struct Riser {
    saws: [Osc; 3],
    noise: White,
    filter: [Svf; 2],
    root: f32,
    level: f32,
}

impl Riser {
    pub fn new(root: f32, seed: u32) -> Riser {
        Riser {
            saws: [Osc::new(SR, Wave::Saw), Osc::new(SR, Wave::Saw).at(0.3), Osc::new(SR, Wave::Saw).at(0.6)],
            noise: White::new(seed),
            filter: [Svf::new(SR, 300.0, 1.2), Svf::new(SR, 300.0, 1.2)],
            root,
            level: 0.0,
        }
    }

    /// Silent at once (the drop).
    pub fn cut(&mut self) {
        self.level = 0.0;
    }

    /// The next frame with the build at `rise` (0..1; 0 silent).
    pub fn run(&mut self, rise: f32) -> (f32, f32) {
        self.level += (rise - self.level) * 0.0005;
        let k = self.level;
        if k < 1e-4 {
            return (0.0, 0.0);
        }
        let f = dsp::hz(self.root + 18.0 * k);
        let top = self.saws[2].next(f * 2.0) * 0.6;
        let a = self.saws[0].next(f * 0.996) + top;
        let b = self.saws[1].next(f * 1.004) + top;
        let n = self.noise.sample() * 0.5 * k;
        let cutoff = 400.0 + 7000.0 * k * k;
        let [fl, fr] = &mut self.filter;
        let l = fl.tick(cutoff, 1.5, a + n).low;
        let r = fr.tick(cutoff, 1.5, b + n).low;
        let g = k * k * 0.09;
        (l * g, r * g)
    }
}
