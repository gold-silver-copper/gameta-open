//! Ready voices built from the blocks: a harpsichord, a pad, a supersaw,
//! and the ensemble that thickens a pad. Each plays one note at a time
//! and says when it is done.

use crate::env::Adsr;
use crate::filter::{Biquad, Ladder};
use crate::hz;
use crate::modal::Modal;
use crate::noise::White;
use crate::osc::{Unison, Wave, sin_turns};
use crate::part::Part as _;
use crate::string::KsString;

/// The harpsichord's two choirs: the 8' at the note and the 4' an octave
/// over it, a little sharp of it (two strings never tune as one). Each is
/// steel or brass wire, stiff enough that its partials run sharp: the
/// inharmonicity `B` of each ([`KsString::stiffen`]), the 4' being the
/// shorter, thinner and so the stiffer for its length.
pub const HARPSICHORD_STIFF: [f32; 2] = [1.6e-4, 3.2e-4];
/// Where along each choir's string its quill plucks it, from the nut end:
/// near the end, a ninth and an eighth, which is what makes a harpsichord
/// nasal and bright (every ninth or eighth harmonic is the only one it
/// leaves out).
const HARPSICHORD_PLUCK: [f32; 2] = [1.0 / 9.0, 1.0 / 8.0];
/// The quill bends until its force passes what holds the string, then
/// slips off it: the string is let go from one and the same place however
/// fast the key went down. A key struck hard lets go a little sooner and
/// sharper (a hair more level, a hair more top), and that is all touch
/// does: this much of the level is the quill's and the rest the key's.
const QUILL: f32 = 0.9;
/// The soundboard's modes: a thin board of spruce, its low modes spread
/// over the octaves the strings drive (Hz, seconds to ring 60 dB, gain at
/// its peak against the string). Shared by both choirs, as the board is
/// under both. (Of the kind measured on Flemish and French instruments,
/// fitted by ear: no one board's.)
const BOARD: [(f32, f32, f32); 8] = [
    (128.0, 0.09, 0.35),
    (215.0, 0.08, 0.32),
    (340.0, 0.07, 0.3),
    (520.0, 0.06, 0.26),
    (790.0, 0.05, 0.22),
    (1180.0, 0.04, 0.2),
    (1760.0, 0.03, 0.18),
    (2650.0, 0.025, 0.15),
];
/// The jack falling back when a key is let go: its felt dampers meet the
/// strings and the quill's tongue knocks past them, a short dull thock
/// (Hz where it centres, seconds to fall 60 dB, level against a note).
const THOCK: (f32, f32, f32) = (520.0, 0.035, 0.3);

/// A harpsichord voice: two strings per key (an 8' and a 4', [`HARPSICHORD_STIFF`])
/// plucked near their end by quills that let go at one force, however
/// hard the key is played, into a soundboard of eight modes that both
/// share. Let go, the dampers fall: the strings stop in a tenth of a
/// second and the jack knocks back down.
#[derive(Clone)]
pub struct Harpsichord {
    strings: [KsString; 2],
    board: Modal<8>,
    thock: Biquad,
    noise: White,
    knock: f32,
    knock_fall: f32,
    note: f32,
    level: f32,
    held: bool,
    /// The 4' (octave) string's level, 0..1.
    pub octave: f32,
}

impl Harpsichord {
    pub fn new(rate: f32, seed: u32) -> Harpsichord {
        let rate = crate::rate(rate);
        // (A mode's peak, for any input, is its gain: an impulse of one
        // rings it to `amp`, and a held tone at its pitch to `amp` over
        // what it loses a sample.)
        let board = BOARD.map(|(f, t60, gain)| (f, t60, gain * 6.91 / (t60 * rate)));
        let mut strings = [
            KsString::new(rate, 30.0, 220.0, 4.0, 0.8, seed),
            KsString::new(rate, 60.0, 440.0, 3.0, 0.84, seed.wrapping_add(7)),
        ];
        for (s, b) in strings.iter_mut().zip(HARPSICHORD_STIFF) {
            s.stiffen(b);
        }
        Harpsichord {
            strings,
            board: Modal::new(rate, board),
            thock: Biquad::bandpass(rate, THOCK.0, 1.1),
            noise: White::new(seed ^ 0x7A11),
            knock: 0.0,
            knock_fall: 0.001f32.powf(1.0 / (THOCK.1 * rate)),
            note: 0.0,
            level: 0.0,
            held: false,
            octave: 0.5,
        }
    }

    /// Plucks MIDI `note` at `vel` 0..1: the quill lets go at its force,
    /// so touch barely changes it ([`QUILL`]).
    pub fn note_on(&mut self, note: f32, vel: f32) {
        if !note.is_finite() {
            return;
        }
        let note = note.clamp(0.0, 127.0);
        let vel = crate::unit(vel);
        self.note = note;
        self.held = true;
        self.level = QUILL + (1.0 - QUILL) * vel;
        // Low notes ring longer than high ones, like real strings.
        let ring = (9.0 - 0.07 * note).clamp(1.2, 7.0);
        let hard = 0.94 + 0.06 * vel;
        let [eight, four] = &mut self.strings;
        let [at8, at4] = HARPSICHORD_PLUCK;
        eight.tune(hz(note), ring);
        eight.pick(1.0, at8, hard);
        four.tune(hz(note + 12.0) * 1.0015, ring * 0.7);
        four.pick(1.0, at4, hard);
    }

    /// Its strings bent to `ratio` times the note's pitch, ringing on.
    pub fn bend(&mut self, ratio: f32) {
        let ratio = if ratio.is_finite() {
            ratio.clamp(0.25, 4.0)
        } else {
            1.0
        };
        let [eight, four] = &mut self.strings;
        eight.retune(hz(self.note) * ratio);
        four.retune(hz(self.note + 12.0) * 1.0015 * ratio);
    }

    /// The dampers fall on the strings, and the jack knocks back.
    pub fn note_off(&mut self) {
        if !self.held {
            return;
        }
        self.held = false;
        let f = hz(self.note);
        for (s, k) in self.strings.iter_mut().zip([1.0, 2.0015]) {
            s.tune(f * k, 0.1);
        }
        self.knock = THOCK.2;
    }

    /// Stopped at once (a stop or a seek, not a key let go): the strings
    /// are damped within a few milliseconds and no jack knocks back. The
    /// soundboard's modes ring for under a tenth of a second by themselves.
    pub fn choke(&mut self) {
        self.held = false;
        for s in &mut self.strings {
            s.damp(0.01);
        }
    }

    pub fn done(&self) -> bool {
        !self.held
            && self.knock < 1e-5
            && self.strings.iter().all(|s| s.level() < 1e-4)
            && self.board.level() < 1e-4
    }

    pub fn run(&mut self) -> f32 {
        let [eight, four] = &mut self.strings;
        let s = eight.run(0.0) + crate::unit(self.octave) * four.run(0.0);
        let thock = if self.knock > 1e-5 {
            let y = self.thock.run(self.noise.sample()) * self.knock;
            self.knock *= self.knock_fall;
            y
        } else {
            0.0
        };
        (s + self.board.run(s)) * self.level * 0.4 + thock
    }
}

/// Samples between two moves of a pad's or a supersaw's filter.
const FILTER_STRIDE: u32 = 16;

/// What a ladder at resonance `res` is turned up by after it: some of
/// what its passband loses (`1 + 4.25 res` would be all of it; the rest
/// is left as the body a resonant ladder thins).
fn makeup(res: f32) -> f32 {
    1.0 + 4.25 * res.clamp(0.0, 1.0) * 0.6
}

/// A dark pad: seven drifting saws (a stereo [`Unison`]) through a pair
/// of transistor ladders that breathe slowly, with a slow swell. `bright`
/// 0..1 opens the filters; `spread` is the detune in cents. Its stereo is
/// the unison's own; put it through an [`Ensemble`] for a string
/// machine's.
#[derive(Clone, Copy, Debug)]
pub struct Pad {
    rate: f32,
    saws: Unison,
    filters: [Ladder; 2],
    env: Adsr,
    freq: f32,
    lfo: f32,
    tick: u32,
    pub bright: f32,
    pub spread: f32,
    /// Its note's own expression: a pitch ratio and a level (1, 1: as
    /// struck).
    pub push: f32,
    pub gain: f32,
}

/// The pad's ladders' resonance.
const PAD_RES: f32 = 0.2;

impl Pad {
    /// A pad whose saws start at phases drawn from `seed`.
    pub fn new(rate: f32, seed: u32) -> Pad {
        let rate = crate::rate(rate);
        let mut saws = Unison::new(rate, Wave::Saw, 7, seed);
        saws.width = 0.6;
        saws.drift_cents = 4.0;
        Pad {
            rate,
            saws,
            filters: [Ladder::new(rate, 800.0, PAD_RES); 2],
            env: Adsr::new(rate, 1.2, 0.5, 0.8, 2.0).exponential(),
            freq: 110.0,
            lfo: 0.0,
            tick: 0,
            bright: 0.3,
            spread: 18.0,
            push: 1.0,
            gain: 1.0,
        }
    }

    /// Its swell and fade: attack, decay and release in seconds, the
    /// level it holds 0..1. From the next note on.
    pub fn set_envelope(&mut self, attack: f32, decay: f32, sustain: f32, release: f32) {
        self.env.set(attack, decay, sustain, release);
    }

    pub fn note_on(&mut self, note: f32) {
        let f = hz(note);
        self.freq = if f.is_finite() {
            f.clamp(8.0, (0.4 * self.rate).max(8.0))
        } else {
            110.0
        };
        self.tick = 0;
        self.env.gate(true);
    }

    pub fn note_off(&mut self) {
        self.env.gate(false);
    }

    /// The gate opened again on the note it sounds, nothing else changed: a
    /// swell that goes on (from where its envelope is, with no click).
    pub fn regate(&mut self) {
        self.env.gate(true);
    }

    pub fn done(&self) -> bool {
        self.env.done()
    }

    /// One stereo sample: (left, right).
    pub fn run(&mut self) -> (f32, f32) {
        if self.env.done() {
            return (0.0, 0.0);
        }
        self.saws.detune = self.spread;
        let (l, r) = self.saws.next(self.freq * self.push);
        if self.tick.is_multiple_of(FILTER_STRIDE) {
            self.lfo = (self.lfo + 0.11 * FILTER_STRIDE as f32 / self.rate).fract();
            let bright = crate::unit(self.bright);
            let cutoff =
                self.freq * self.push * (1.5 + 10.0 * bright) * (1.0 + 0.3 * sin_turns(self.lfo));
            for f in &mut self.filters {
                f.track(&[cutoff, PAD_RES]);
            }
        }
        self.tick = self.tick.wrapping_add(1);
        let a = self.env.sample() * makeup(PAD_RES) * self.gain;
        let [fl, fr] = &mut self.filters;
        (fl.run(l) * a, fr.run(r) * a)
    }
}

/// A wide stereo supersaw voice: seven detuned, drifting saws (a stereo
/// [`Unison`]) through a pair of transistor ladders, with optional
/// filter attack snap and gentle breathing.
#[derive(Clone, Copy, Debug)]
pub struct Supersaw {
    rate: f32,
    saws: Unison,
    filters: [Ladder; 2],
    env: Adsr,
    freq: f32,
    vel: f32,
    lfo: f32,
    /// The filter's envelope now, and what it falls by a stride.
    snap: f32,
    tick: u32,
    /// Detune width in cents across the outer saws.
    pub spread: f32,
    /// Stereo spread, 0 (mono) .. 1 (wide).
    pub width: f32,
    /// Base cutoff brightness, 0..1.
    pub bright: f32,
    /// Filter cutoff boost at attack, decaying over `filter_decay` seconds.
    pub filter_env: f32,
    pub filter_decay: f32,
    /// Subtle slow cutoff LFO depth (0 for none).
    pub lfo_depth: f32,
    /// The ladders' resonance, 0..1.
    pub res: f32,
    /// Its note's own pitch, as a ratio (1: as struck).
    pub push: f32,
}

/// A supersaw's side against its middle at full width.
const SUPERSAW_SIDE: f32 = 0.62;

/// `v` if it is a number, held in `lo..=hi`; `lo` if it is none.
fn held(v: f32, lo: f32, hi: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi.max(lo))
    } else {
        lo
    }
}

impl Supersaw {
    /// A supersaw voice with its own ADSR (seconds, sustain 0..1), its
    /// saws' phases drawn from `seed`.
    pub fn new(
        rate: f32,
        seed: u32,
        attack: f32,
        decay: f32,
        sustain: f32,
        release: f32,
    ) -> Supersaw {
        let rate = crate::rate(rate);
        Supersaw {
            rate,
            saws: Unison::new(rate, Wave::Saw, 7, seed),
            filters: [Ladder::new(rate, 4000.0, 0.1); 2],
            env: Adsr::new(rate, attack, decay, sustain, release),
            freq: 220.0,
            vel: 0.0,
            lfo: 0.0,
            snap: 0.0,
            tick: 0,
            spread: 24.0,
            width: 0.9,
            bright: 0.78,
            filter_env: 0.0,
            filter_decay: 0.16,
            lfo_depth: 0.0,
            res: 0.1,
            push: 1.0,
        }
    }

    /// Bright wide seven-saw lead with fast attack and filter snap.
    pub fn lead(rate: f32, seed: u32) -> Supersaw {
        Supersaw {
            spread: 22.0,
            width: 0.85,
            bright: 0.82,
            filter_env: 0.75,
            filter_decay: 0.14,
            res: 0.12,
            ..Supersaw::new(rate, seed, 0.008, 0.22, 0.80, 0.18)
        }
    }

    /// Wide lush seven-saw chord pad with slow attack and gentle breathing.
    pub fn pad(rate: f32, seed: u32) -> Supersaw {
        Supersaw {
            spread: 28.0,
            width: 0.95,
            bright: 0.65,
            filter_env: 0.20,
            filter_decay: 0.50,
            lfo_depth: 0.18,
            res: 0.08,
            ..Supersaw::new(rate, seed, 0.26, 0.50, 0.84, 1.10)
        }
    }

    /// Starts MIDI `note` at `vel` 0..1.
    /// The note just struck, as it is `age` samples in (a note entered
    /// late): its envelope there, its filter's snap fallen as far.
    pub fn enter(&mut self, age: u64) {
        self.env.advance(age);
        let decay = held(self.filter_decay, 0.01, 30.0);
        self.snap *= (-(age as f32) / (decay * self.rate)).exp();
    }

    pub fn note_on(&mut self, note: f32, vel: f32) {
        let f = hz(note);
        self.freq = held(f, 16.0, (self.rate * 0.4).max(16.0));
        self.vel = crate::unit(vel);
        self.snap = held(self.filter_env, 0.0, 8.0);
        self.tick = 0;
        self.env.gate(true);
    }

    pub fn note_off(&mut self) {
        self.env.gate(false);
    }

    pub fn done(&self) -> bool {
        self.env.done()
    }

    /// One stereo sample. Returns `(0.0, 0.0)` once finished without
    /// stepping filters, so quiet voices cannot drift into denormals.
    pub fn run_stereo(&mut self) -> (f32, f32) {
        if self.env.done() {
            return (0.0, 0.0);
        }
        let freq = self.freq * self.push;
        let a = self.env.sample();
        if self.env.done() {
            return (0.0, 0.0);
        }
        self.saws.detune = held(self.spread, 0.0, 80.0);
        self.saws.width = SUPERSAW_SIDE * crate::unit(self.width);
        let res = held(self.res, 0.0, 0.9);
        if self.tick.is_multiple_of(FILTER_STRIDE) {
            let stride = FILTER_STRIDE as f32 / self.rate;
            let depth = held(self.lfo_depth, 0.0, 0.5);
            self.lfo = (self.lfo + 0.14 * stride).fract();
            let decay = held(self.filter_decay, 0.01, 30.0);
            let bright = crate::unit(self.bright);
            let base = (900.0 + 7500.0 * bright * bright) * (0.55 + 0.45 * self.vel)
                + freq * (2.5 + 8.0 * bright);
            let cutoff = base * (1.0 + self.snap) * (1.0 + depth * sin_turns(self.lfo));
            self.snap *= (-stride / decay).exp();
            let cutoff = held(cutoff, 80.0, 0.45 * self.rate);
            for f in &mut self.filters {
                f.track(&[cutoff, res]);
            }
        }
        self.tick = self.tick.wrapping_add(1);
        let (l, r) = self.saws.next(freq);
        let [fl, fr] = &mut self.filters;
        let scale = a * self.vel * 0.42 * makeup(res);
        (fl.run(l) * scale, fr.run(r) * scale)
    }
}
crate::restore_fields!(Harpsichord {
    strings,
    board,
    thock,
    noise,
    knock,
    knock_fall,
    note,
    level,
    held,
    octave
});
crate::restore_copy!(Supersaw);
