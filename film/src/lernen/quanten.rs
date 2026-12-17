//! QUANTEN's instruments: pure sines and bells. Under each scene the
//! wave function's levels as sines, their weights spreading over the chord
//! while it is uncertain; the scene's idea of QUANTEN's theme (theme.rs)
//! on a bell over a pure tone; and an arpeggio of the idea's notes, each
//! a measurement: drawn at random while uncertain (the true note sounding
//! faintly beside it, a superposition), certain once the accuracy is high.
//! The quantum computer's arpeggio follows its program (sim/s10.rs): while
//! the Hadamard gates run, the register is a held chord of pure sines,
//! a voice entering as each gate turns and every voice as loud as its
//! share of the superposition, a swell with no strike in it; then Grover's
//! search, each beat an iteration, the whole register rolled out as a chord
//! of glassy bells with every note as loud as its amplitude, held through
//! the diffusion; the marked note grows out of the others as the search goes.

use super::ensemble::{Hear, Line};
use super::{OPEN, Osc, SR, hash, theme};
use dsp::osc::sin_turns;
use crate::sets::quanten::sim::s10;
use crate::dsp_ext::FmPair;
use dsp::{Smoother, hz};

/// A bank of struck tones: FM bells (or, at index 0, pure sines).
pub(super) struct Bells {
    fm: [FmPair; 8],
    freq: [f32; 8],
    env: [f32; 8],
    fall: [f32; 8],
    index: [f32; 8],
    pan: [f32; 8],
    next: usize,
}

impl Bells {
    pub fn new(ratio: f32) -> Bells {
        Bells { fm: [FmPair::new(SR, ratio); 8], freq: [440.0; 8], env: [0.0; 8], fall: [0.999; 8], index: [0.0; 8], pan: [0.5; 8], next: 0 }
    }

    /// Strikes MIDI `note` at `level`, ringing `ring` s, FM `index`, at `pan` 0..1.
    pub fn strike(&mut self, note: f32, level: f32, ring: f32, index: f32, pan: f32) {
        let k = self.next % 8;
        self.next += 1;
        if let (Some(f), Some(e), Some(d), Some(i), Some(p)) = (self.freq.get_mut(k), self.env.get_mut(k), self.fall.get_mut(k), self.index.get_mut(k), self.pan.get_mut(k)) {
            *f = hz(note);
            *e = level;
            *d = (-6.9 / (ring.max(0.005) * SR)).exp();
            *i = index;
            *p = pan.clamp(0.0, 1.0);
        }
    }

    /// One sample: left, right.
    pub fn run(&mut self) -> (f32, f32) {
        let (mut l, mut r) = (0.0, 0.0);
        for ((((fm, f), e), (d, i)), p) in self.fm.iter_mut().zip(&self.freq).zip(self.env.iter_mut()).zip(self.fall.iter().zip(&self.index)).zip(&self.pan) {
            if *e < 1e-5 {
                continue;
            }
            *e *= d;
            let x = *e * fm.next(*f, i * e.sqrt().min(1.0));
            l += x * (1.0 - p);
            r += x * p;
        }
        (l, r)
    }
}

/// The quantum computer's scene, whose arpeggio is a Grover search.
pub(super) const GROVER: usize = 10;
/// Notes of the register rolled out each Grover iteration, in eighths of
/// a beat: the first half of the beat; the second holds them.
const REGISTER: usize = 4;

/// One scene's instrument.
pub(super) struct Kit {
    levels: [Osc; 4],
    /// The quantum computer's register while the gates run: held sines.
    register: [Osc; 8],
    swell: [Smoother; 8],
    bell: Bells,
    arp: Bells,
    line: Line,
    /// The idea whose notes the arpeggio measures.
    idea: Option<theme::Idea>,
    /// Arpeggio steps a beat, the bell's FM index and ring (s).
    rate: f32,
    shine: f32,
    ring: f32,
    last: i64,
    index: usize,
}

impl Kit {
    pub fn new(index: usize, seed: u32) -> Kit {
        // (bell ratio, FM index, ring, arpeggio steps a beat), scene by scene.
        let (ratio, shine, ring, rate) = match index {
            0 => (3.5, 0.3, 3.0, 1.0),
            1 => (2.0, 0.6, 1.6, 4.0),
            2 => (3.5, 0.4, 2.2, 2.0),
            3 => (1.0, 0.8, 1.2, 4.0),
            4 => (2.0, 0.3, 1.8, 2.0),
            5 => (4.1, 0.5, 2.6, 3.0),
            6 => (1.41, 0.9, 1.0, 4.0),
            7 => (2.76, 0.6, 1.4, 3.0),
            8 => (3.0, 0.5, 2.0, 4.0),
            9 => (3.5, 0.45, 2.0, 2.0),
            10 => (5.0, 0.7, 1.5, 4.0),
            _ => (3.5, 0.4, 3.5, 2.0),
        };
        Kit {
            levels: std::array::from_fn(|k| Osc(hash(seed, 400 + k as u32))),
            register: std::array::from_fn(|k| Osc(hash(seed, 420 + k as u32))),
            swell: std::array::from_fn(|_| Smoother::new(SR, 0.4, 0.0)),
            bell: Bells::new(ratio),
            // Grover's register rings as glass, inharmonic, apart from the
            // pure sines of the other scenes' measurements.
            arp: Bells::new(if index == GROVER { 1.41 } else { 1.0 }),
            line: Line::new(0.02, 0.15, 1.2),
            idea: theme::idea(super::QUANTEN, index),
            rate,
            shine,
            ring,
            last: -1,
            index,
        }
    }

    /// A note of the scene's idea: a bell, over a pure tone held under it.
    pub fn note(&mut self, note: f32, seconds: f32, h: &Hear) {
        let pan = 0.3 + 0.4 * hash(note as u32, self.index as u32);
        self.bell.strike(note + 12.0, 0.07, self.ring, self.shine * (0.5 + h.tension), pan);
        self.line.play(note, h.t, seconds * 0.9);
    }

    /// An update: a faint high bell (none in the quantum computer, whose
    /// register voices each of its gates and iterations itself).
    pub fn update(&mut self, note: f32, level: f32, h: &Hear) {
        if self.index == GROVER {
            return;
        }
        self.bell.strike(note + 24.0, 0.02 * level, 0.4, self.shine * h.tension, hash(note as u32, 77));
    }

    /// Grover's search: an iteration a beat, its register rolled out over
    /// the first half of the beat as a chord of the idea's notes, the
    /// marked note (where the theme is) at amplitude sin((2k+1)θ) and the
    /// others sharing what is left, θ = asin(1/√N): equal while the
    /// gates run, the marked note alone once the accuracy is high.
    fn search(&mut self, h: &Hear) -> (f32, f32) {
        let Some(idea) = &self.idea else {
            return (0.0, 0.0);
        };
        // The gates: no iteration yet. The superposition spreads a qubit a
        // gate; the register's voices enter in turn as the gates go, each
        // as loud as its share (1/sqrt of the voices in), and hold.
        let gates = match s10::stage(h.t, h.len) {
            s10::Stage::Gates(done, f) => Some((done as f32 + f) / s10::QUBITS as f32),
            _ => None,
        };
        let (mut l, mut r) = (0.0, 0.0);
        let count = idea.notes.len().max(1);
        let voices = self.register.len() as f32;
        let entered = gates.map_or(0.0, |g| g * voices);
        let share = 1.0 / entered.max(1.0).sqrt();
        for (j, (o, g)) in self.register.iter_mut().zip(self.swell.iter_mut()).enumerate() {
            let on = if gates.is_some() { (entered - j as f32).clamp(0.0, 1.0) * share } else { 0.0 };
            let a = g.next(on);
            if a < 1e-5 {
                continue;
            }
            let pitch = h.root + idea.octave + 12.0 * (j / count) as f32 + idea.notes.get(j % count).map_or(0.0, |p| p.0);
            // normalised as the search's register is: all of it together
            // as loud as one sure note (0.06)
            let x = 0.06 * a * o.sine(hz(pitch));
            let pan = 0.2 + 0.6 * j as f32 / (voices - 1.0);
            l += x * (1.0 - pan);
            r += x * pan;
        }
        if gates.is_some() {
            return (l, r);
        }
        let count = idea.notes.len();
        let step = (h.t * 8.0 / h.beat.max(1e-3)).floor() as i64;
        if step == self.last || count == 0 {
            return (l, r);
        }
        self.last = step;
        let (iteration, slot) = (step.div_euclid(8), step.rem_euclid(8) as usize);
        if slot >= REGISTER {
            return (l, r);
        }
        let k = iteration.max(0) as u32;
        let marked = k as usize % idea.known(h.acc).max(1).min(count);
        let theta = (1.0 / (count as f32).sqrt()).asin();
        let turn = theta + h.acc.clamp(0.0, 1.0) * (std::f32::consts::FRAC_PI_2 - theta);
        // The register: the marked note first, then others drawn from the
        // rest of the theme, the same for each iteration's slot.
        let note = if slot == 0 { marked } else { (marked + 1 + (hash(k, 811 + slot as u32) * (count - 1) as f32) as usize) % count };
        // Each note as loud as its amplitude, the struck notes together
        // (normalised, as a state is) as loud as one sure note: uncertain,
        // the register is a shimmer of equals; found, a single clear bell.
        let (sure, other) = (turn.sin(), turn.cos() / ((count - 1) as f32).sqrt());
        let norm = (sure * sure + (REGISTER - 1) as f32 * other * other).sqrt().max(1e-6);
        let amplitude = if note == marked { sure } else { other };
        let pitch = h.root + idea.octave + 24.0 + idea.notes.get(note).map_or(0.0, |p| p.0);
        let level = 0.06 * amplitude.abs() / norm;
        // Held through the diffusion and into the next iteration: each
        // note rings two beats, so the register sounds as one sustained
        // chord whose weights shift, not a run of clicks.
        self.arp.strike(pitch, level, 2.0 * h.beat, 1.2 + 0.8 * h.tension, 0.2 + 0.6 * slot as f32 / REGISTER as f32);
        (l, r)
    }

    pub fn run(&mut self, h: &Hear) -> (f32, f32) {
        let (t, tension, acc, root) = (h.t, h.tension, h.acc, h.root);
        // The levels: pure sines whose weights drift over the chord while
        // uncertain, and settle on the root and fifth once measured.
        let mut pad = 0.0;
        for (k, o) in self.levels.iter_mut().enumerate() {
            let drift = 0.5 + 0.5 * sin_turns(t * (0.11 + 0.07 * k as f32) + k as f32 * 0.25);
            let settled = if k < 2 { 1.0 } else { 0.25 };
            let w = tension * drift + (1.0 - tension) * settled;
            let tone = OPEN.get(k).copied().unwrap_or(0.0);
            pad += 0.025 * w * o.sine(hz(root + tone + tension * (k as f32 - 1.5) * 0.4));
        }
        let (gl, gr) = if self.index == GROVER { self.search(h) } else { (0.0, 0.0) };
        // The arpeggio: each step a measurement of the idea's known notes.
        let n = (t * self.rate / h.beat.max(1e-3)).floor() as i64;
        if self.index != GROVER && n != self.last {
            self.last = n;
            if let Some(idea) = &self.idea {
                let known = idea.known(acc).max(1).min(idea.notes.len());
                let k = n.max(0) as u32;
                let at = k as usize % known;
                let found = theme::measure(at, idea.notes.len(), acc, hash(k, 801 + self.index as u32), hash(k, 802));
                let pitch = |i: usize| root + idea.octave + 12.0 + idea.notes.get(i).map_or(0.0, |p| p.0);
                let pan = 0.15 + 0.7 * hash(k, 803);
                let level = 0.035 * (0.4 + 0.6 * acc);
                // Sure: the note. Unsure: where it was found, the true
                // note beside it, fainter as it is less likely.
                self.arp.strike(pitch(found), level, 0.25 + 0.4 * acc, 0.0, pan);
                if found != at {
                    self.arp.strike(pitch(at), level * theme::certainty(acc).max(0.25), 0.2, 0.0, 1.0 - pan);
                }
            }
        }
        let (bl, br) = self.bell.run();
        let (al, ar) = self.arp.run();
        let (f, e) = self.line.tick(t);
        let [a, _, _] = &mut self.line.osc;
        let tone = 0.04 * e * a.sine(f);
        (pad + bl + al + gl + tone, pad + br + ar + gr + tone)
    }
}
