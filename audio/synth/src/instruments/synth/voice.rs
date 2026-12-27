//! One sounding note, from a [`Patch`]: a plain description of a struck,
//! plucked or blown sound. A patch can layer three bodies:
//! - modes: up to [`MODES`] resonators struck by a mallet pulse and a noise
//!   burst, with a pitch glide (a tabla's bayan, a kick, a cuica) and a
//!   rattle (a balafon's gourd buzzers);
//! - a noise layer: filtered noise in bursts and grains (claps, shakers,
//!   guiro scrapes, snare wires);
//! - a string or a tone: a plucked waveguide, or oscillators through an
//!   enveloped filter (acid bass, stabs, a reed drone);
//! - a cymbal: dsp's plate, which no ten modes make, struck as hard as the
//!   note is loud (a soft stroke is a duller plate, not only a quieter one);
//! - a drum: dsp's struck head (a kit's kick, snare and toms), whose pitch
//!   follows how far the head is stretched and whose wires follow the head.
//!
//! A drum or a cymbal has a place in front of the listener
//! ([`Patch::pan`]): [`Voice::render_stereo`] hears a drum through its
//! close microphone and the pair over the kit ([`Drum::run_stereo`]), and
//! a cymbal through that pair alone, as a crossed pair has it (louder on
//! its side, at the same moment on both). Everything else is in the
//! middle.

use super::blocks::Pluck;
use dsp::Part as _;
use dsp::{Drum, DrumTone, Metal, MetalTone, Modal, OnePole, Svf, White};
use std::f32::consts::TAU;

/// Which output of a state-variable filter a layer takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pass {
    #[default]
    Low,
    Band,
    High,
}

fn tap(f: &mut Svf, x: f32, pass: Pass) -> f32 {
    let o = f.outputs(x);
    match pass {
        Pass::Low => o.low,
        Pass::Band => o.band,
        Pass::High => o.high,
    }
}

pub const MODES: usize = 10;

/// How loud a sound in the middle is on each side.
pub const CENTRE: f32 = 0.7;

/// What a drum's three microphones together are turned to, so that they
/// are about as loud as its one was.
const MICS: f32 = 0.85;

/// How much of a full stroke's top the softest stroke on a cymbal has.
/// (A drum's is in the drum: a soft stroke is a soft stick, and it
/// throws the wires as far as it moves the head.)
const DULL: f32 = 0.2;

/// One mode of a struck body: frequency ratio to the fundamental, level,
/// and decay in seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mode {
    pub ratio: f32,
    pub amp: f32,
    pub t60: f32,
}

pub const fn m(ratio: f32, amp: f32, t60: f32) -> Mode {
    Mode { ratio, amp, t60 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoiseLayer {
    pub amp: f32,
    pub attack: f32,
    pub decay: f32,
    pub pass: Pass,
    pub cut: f32,
    pub q: f32,
    /// Repeated attacks (a clap's several hands), `gap` seconds apart.
    pub bursts: u8,
    pub gap: f32,
    /// Amplitude grains a second (a guiro's ridges); 0 for none.
    pub grain: f32,
    /// Circles a second a brush's wires go round the head; 0 for none.
    /// Over 0 the noise swells and fades as one raised cosine over
    /// `attack + decay` (the stroke drawn in and lifted off, no strike),
    /// and its band swings half an octave either way with the circle
    /// (brighter where the wires cross the snares).
    pub circle: f32,
}

impl NoiseLayer {
    pub const NONE: NoiseLayer = NoiseLayer {
        amp: 0.0,
        attack: 0.0,
        decay: 0.0,
        pass: Pass::Low,
        cut: 1000.0,
        q: 0.7,
        bursts: 1,
        gap: 0.0,
        grain: 0.0,
        circle: 0.0,
    };
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wave {
    #[default]
    Saw,
    Square,
    Sine,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub amp: f32,
    pub wave: Wave,
    /// Second oscillator detune in cents (0 for one oscillator).
    pub detune: f32,
    pub cut: f32,
    pub q: f32,
    /// Filter envelope: cutoff multiplier at the attack, falling over `fdecay`.
    pub fenv: f32,
    pub fdecay: f32,
    pub attack: f32,
    /// Held this long, then released over `release`.
    pub hold: f32,
    pub release: f32,
    /// Vibrato depth in cents and rate in Hz.
    pub vib: f32,
    pub vib_rate: f32,
}

impl Tone {
    pub const NONE: Tone = Tone {
        amp: 0.0,
        wave: Wave::Saw,
        detune: 0.0,
        cut: 2000.0,
        q: 0.7,
        fenv: 1.0,
        fdecay: 0.2,
        attack: 0.005,
        hold: 0.1,
        release: 0.1,
        vib: 0.0,
        vib_rate: 5.0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StringLayer {
    pub amp: f32,
    pub t60: f32,
    pub bright: f32,
    pub buzz: f32,
    /// Where the pick hits, 0..0.5 of the length (sets which harmonics sound).
    pub pos: f32,
}

impl StringLayer {
    pub const NONE: StringLayer = StringLayer {
        amp: 0.0,
        t60: 1.0,
        bright: 0.5,
        buzz: 0.0,
        pos: 0.2,
    };
}

/// A sound, described.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub freq: f32,
    pub modes: [Mode; MODES],
    /// Mallet contact time in seconds: short is hard and bright. Never
    /// longer than half a swing of the body's lowest mode, when the body
    /// throws the mallet off (a push as long as the swing itself pushes
    /// it back as much as forth and sounds nothing): a soft mallet on a
    /// high note is on it as long as the note lets it.
    pub mallet: f32,
    /// Noise mixed into the strike (a slap's crack).
    pub strike_noise: f32,
    /// The pitch starts at `glide` x and falls (or rises) to 1 over `glide_time`.
    pub glide: f32,
    pub glide_time: f32,
    pub rattle: f32,
    pub noise: NoiseLayer,
    pub string: StringLayer,
    pub tone: Tone,
    /// A cymbal or hats, struck with the note as hard as the note is loud
    /// (`gain` is how loud the plate is against the others, at any stroke).
    pub cymbal: Option<MetalTone>,
    /// A drum of a kit, struck with the note as hard as the note is loud:
    /// with a `gain` under 1 that much softer (a ghost note is a soft
    /// stroke, not a far one), over 1 the drum is that much louder.
    pub drum: Option<DrumTone>,
    /// Where a drum or a cymbal stands, -1 left to 1 right
    /// ([`Voice::render_stereo`]); nothing else is placed.
    pub pan: f32,
    pub gain: f32,
}

impl Patch {
    pub const SILENT: Patch = Patch {
        freq: 220.0,
        modes: [Mode {
            ratio: 0.0,
            amp: 0.0,
            t60: 0.0,
        }; MODES],
        mallet: 0.002,
        strike_noise: 0.0,
        glide: 1.0,
        glide_time: 0.05,
        rattle: 0.0,
        noise: NoiseLayer::NONE,
        string: StringLayer::NONE,
        tone: Tone::NONE,
        cymbal: None,
        drum: None,
        pan: 0.0,
        gain: 1.0,
    };

    /// With these modes (extra ones dropped).
    pub fn with_modes(mut self, modes: &[Mode]) -> Patch {
        for (slot, mode) in self.modes.iter_mut().zip(modes) {
            *slot = *mode;
        }
        self
    }

    /// Tuned by `ratio`: its body, a drum's head, a plate's low modes and
    /// its shimmer, and its noise's band (a number that is no ratio leaves
    /// it as it is).
    pub fn tuned(mut self, ratio: f32) -> Patch {
        if !(ratio.is_finite() && ratio > 0.0) || ratio == 1.0 {
            return self;
        }
        self.freq *= ratio;
        if let Some(d) = &mut self.drum {
            d.hz *= ratio;
        }
        if let Some(c) = &mut self.cymbal {
            c.low *= ratio;
            c.shimmer = (c.shimmer * ratio).min(18_000.0);
        }
        if self.noise.amp > 0.0 {
            self.noise.cut *= ratio;
        }
        self
    }

    /// Scales every mode's decay (a hand muting the head).
    pub fn damped(mut self, by: f32) -> Patch {
        for mode in &mut self.modes {
            mode.t60 *= by;
        }
        self
    }

    /// Struck with what is `hammer` times as hard, at `place` (-1 its edge,
    /// thin, 0 its own, 1 further in, round), ringing `ring` times as long.
    pub fn struck(mut self, (hammer, place, ring): (f32, f32, f32)) -> Patch {
        self.mallet /= hammer.max(0.1);
        for (k, mode) in self.modes.iter_mut().enumerate() {
            mode.amp *= (-0.5 * place * k as f32).exp2();
        }
        self.damped(ring)
    }

    /// The longest it can ring, in seconds.
    fn life(&self) -> f32 {
        let modes = self
            .modes
            .iter()
            .filter(|m| m.amp > 0.0)
            .fold(0.0f32, |a, m| a.max(m.t60));
        let noise = if self.noise.amp > 0.0 {
            self.noise.attack
                + self.noise.decay * 1.5
                + self.noise.gap * f32::from(self.noise.bursts)
        } else {
            0.0
        };
        let string = if self.string.amp > 0.0 {
            self.string.t60
        } else {
            0.0
        };
        let tone = if self.tone.amp > 0.0 {
            self.tone.attack + self.tone.hold + self.tone.release * 2.0
        } else {
            0.0
        };
        // (A plate is 60 dB down after its ring: what is left is not heard.)
        let cymbal = self.cymbal.map_or(0.0, |c| c.ring);
        let drum = self.drum.map_or(0.0, |d| d.ring.max(d.rattle));
        modes.max(noise).max(string).max(tone).max(cymbal).max(drum) + 0.05
    }
}

/// A sounding patch.
#[derive(Clone, Debug)]
pub struct Voice {
    pub patch: Patch,
    pub live: bool,
    /// Samples to wait before it starts (microtiming, strums).
    pub wait: u32,
    pub gain: f32,
    /// How loud it was struck (with its patch's own level): what
    /// [`Voice::weight`] reads. A drum's `gain` is its patch's alone: how
    /// hard it was struck is in the drum.
    loud: f32,
    /// Seconds the mallet is on the body ([`Patch::mallet`]).
    contact: f32,
    /// A group: a new note in a choking group damps the old ones.
    pub group: u8,
    /// The output level while fading out, and how much it falls a sample (0 = not fading).
    fade: f32,
    fade_step: f32,
    t: u32,
    end: u32,
    modes: Modal<MODES>,
    sounding: bool,
    noise: White,
    nf: Svf,
    rattle_f: Svf,
    string: Pluck,
    cymbal: Metal,
    drum: Drum,
    phase: [f32; 2],
    tf: Svf,
    /// The last smoothing of what is heard: in the middle (or on the
    /// left), and on the right.
    lp: OnePole,
    lp_right: OnePole,
    sr: f32,
    choked: bool,
    /// The kit this voice strikes cymbals of: each plate's modes are the
    /// kit's own, the same on every stroke ([`Voice::plates`]).
    plates: u32,
    /// How far its pitch is bent now (a ratio: 1 as struck), and the ratio
    /// its body, string and tone are tuned to.
    push: f32,
    tuned: f32,
    /// When its held tone was let go (s) and its level then: its release
    /// falls from there.
    off: Option<(f32, f32)>,
}

/// A held tone's level `t` seconds in, by its patch alone: its attack, its
/// hold, its release after the hold.
fn tone_level(tn: &Tone, t: f32) -> f32 {
    if t < tn.attack {
        t / tn.attack.max(1e-5)
    } else if t < tn.attack + tn.hold {
        1.0
    } else {
        (-(t - tn.attack - tn.hold) / tn.release.max(1e-4) * 4.0).exp()
    }
}

impl Voice {
    pub fn new(sr: f32, seed: u32) -> Voice {
        Voice {
            patch: Patch::SILENT,
            live: false,
            wait: 0,
            gain: 0.0,
            loud: 0.0,
            contact: 0.002,
            group: 0,
            fade: 1.0,
            fade_step: 0.0,
            t: 0,
            end: 0,
            modes: Modal::new(sr, [(0.0, 0.1, 0.0); MODES]),
            sounding: false,
            noise: White::new(seed.wrapping_mul(2_654_435_761).wrapping_add(7)),
            nf: Svf::new(sr, 1000.0, 0.7),
            rattle_f: Svf::new(sr, 1000.0, 2.0),
            string: Pluck::new(sr),
            cymbal: Metal::new(sr, seed, MetalTone::HAT),
            drum: Drum::new(sr, seed, DrumTone::TOM),
            phase: [0.0; 2],
            tf: Svf::new(sr, 1000.0, 0.7),
            lp: OnePole::new(sr, sr * 0.4),
            lp_right: OnePole::new(sr, sr * 0.4),
            sr,
            choked: false,
            plates: seed,
            push: 1.0,
            tuned: 1.0,
            off: None,
        }
    }

    /// The same voice, striking the plates of the kit `seed`: a cymbal
    /// struck on any voice of the kit is the same plate (its modes where
    /// they were), rung anew.
    pub fn plates(self, seed: u32) -> Voice {
        Voice {
            plates: seed,
            ..self
        }
    }

    /// The note entered `age` samples in (a held tone sought into): its
    /// tone where it would be by then, its wait spent first; none of it
    /// rendered. A struck one-shot is struck from its start: not entered.
    pub fn enter(&mut self, age: u64) {
        if age == 0 || !self.live {
            return;
        }
        let waited = u64::from(self.wait).min(age);
        self.wait -= waited as u32;
        let into = u32::try_from(age - waited).unwrap_or(u32::MAX);
        self.t = into.min(self.end.saturating_sub(1));
    }

    /// How loud it may still be: for stealing the least audible voice.
    pub fn weight(&self) -> f32 {
        if !self.live {
            return -1.0;
        }
        let left = self.end.saturating_sub(self.t) as f32 / self.end.max(1) as f32;
        // A voice already fading out is the cheapest to take.
        let fading = if self.fade_step > 0.0 {
            0.05 * self.fade
        } else {
            1.0
        };
        self.loud * left * fading
    }

    pub fn start(&mut self, patch: Patch, wait: u32, gain: f32, group: u8) {
        let sr = self.sr;
        // (A place or a level that is no number is the middle, and
        // silence: neither reaches a sample.)
        let number = |x: f32| if x.is_finite() { x } else { 0.0 };
        let patch = Patch {
            pan: number(patch.pan),
            gain: number(patch.gain),
            ..patch
        };
        let gain = number(gain);
        self.patch = patch;
        self.live = true;
        self.wait = wait;
        self.gain = gain * patch.gain;
        self.loud = self.gain;
        let modes = patch.modes.iter().filter(|m| m.amp > 0.0 && m.ratio > 0.0);
        let lowest = patch.freq * modes.map(|m| m.ratio).fold(f32::MAX, f32::min);
        self.contact = patch.mallet.min(0.5 / lowest.max(1.0));
        self.group = group;
        self.t = 0;
        self.off = None;
        self.choked = false;
        (self.push, self.tuned) = (1.0, 1.0);
        self.fade = 1.0;
        self.fade_step = 0.0;
        self.end = (patch.life() * sr) as u32;
        let f0 = patch.freq * patch.glide;
        self.modes = Modal::new(sr, patch.modes.map(|m| (f0 * m.ratio, m.t60, m.amp)));
        self.sounding = patch.modes.iter().any(|m| m.amp > 0.0 && m.ratio > 0.0);
        self.nf = Svf::new(sr, patch.noise.cut, patch.noise.q);
        self.rattle_f = Svf::new(sr, (patch.freq * 6.0).min(sr * 0.4), 2.0);
        self.tf = Svf::new(sr, patch.tone.cut, patch.tone.q);
        self.phase = [0.0; 2];
        self.lp = OnePole::new(sr, sr * 0.4);
        self.lp_right = self.lp;
        if let Some(tone) = patch.cymbal {
            // The kit's plate, struck again: its modes where they were,
            // its turbulence new each stroke (no two ring alike). How hard
            // it was struck is in the plate (its brightness and its wash),
            // as a drum's is in the drum.
            let seed = (self.noise.sample() * 1e6) as i32 as u32;
            let plate = self.plates
                ^ tone.low.to_bits().wrapping_mul(0x9E37_79B9)
                ^ tone.shimmer.to_bits().wrapping_mul(0x85EB_CA6B);
            self.cymbal = Metal::plate(sr, plate, seed, tone);
            self.cymbal.hit(gain);
            self.gain = patch.gain;
        }
        if let Some(tone) = patch.drum {
            // (No two strokes alike: the stroke's noise is new each time.)
            let seed = (self.noise.sample() * 1e6) as i32 as u32;
            let vel = (gain * patch.gain.min(1.0)).clamp(0.0, 1.0);
            self.drum.renew(seed, tone);
            self.drum.hit(vel);
            self.gain = patch.gain.max(1.0);
        }
        if patch.cymbal.is_some() && patch.drum.is_none() {
            // A soft stick is on the plate longer, and leaves less of the
            // top: what is heard of a cymbal is that much duller, down to
            // [`DULL`] of its top for the softest.
            let top = DULL + (1.0 - DULL) * gain.clamp(0.0, 1.0);
            self.lp = OnePole::new(sr, sr * 0.4 * top);
            self.lp_right = self.lp;
        }
        if patch.string.amp > 0.0 {
            let s = patch.string;
            let mut n = self.noise;
            self.string
                .pluck(patch.freq, s.t60, s.bright, s.buzz, |i, len| {
                    // A pick's triangle shaped by where it plucks, plus a little noise.
                    let x = i as f32 / len as f32;
                    let p = s.pos.clamp(0.05, 0.5);
                    let tri = if x < p { x / p } else { (1.0 - x) / (1.0 - p) };
                    tri * 0.8 + n.sample() * 0.25 * s.bright
                });
            self.noise = n;
        }
    }

    /// Damps it quickly (a new stroke on the same drum).
    /// Fades it out over `seconds` (a new stroke on the same drum, a new
    /// piece). One that hasn't started yet never will.
    pub fn choke(&mut self, seconds: f32) {
        if !self.live || self.choked {
            return;
        }
        if self.wait > 0 {
            self.live = false;
            return;
        }
        self.choked = true;
        let f = self.patch.freq;
        for (i, m) in self.patch.modes.iter().enumerate() {
            self.modes.set(i, f * m.ratio, seconds, m.amp);
        }
        self.fade_step = 1.0 / (seconds.max(0.002) * self.sr);
    }

    /// Its note let go: a held tone (its patch's hold long) begins its
    /// release now, from the level it has reached (in its attack, never
    /// rising further), a string is damped, a struck body dies in a tenth
    /// of a second. (A struck one-shot is let go by not being touched.)
    pub fn let_go(&mut self) {
        if !self.live {
            return;
        }
        let sr = self.sr;
        let t = self.t as f32 / sr;
        let tone = self.patch.tone;
        if tone.amp > 0.0 && self.off.is_none() && t < tone.attack + tone.hold {
            self.off = Some((t, tone_level(&tone, t)));
            let end = t + tone.release * 2.0 + 0.05;
            self.end = self.end.min((end * sr) as u32).max(self.t + 1);
        }
        if self.patch.string.amp > 0.0 {
            self.string.tune(self.patch.freq * self.tuned, 0.3);
            self.end = self.end.min(self.t + (0.4 * sr) as u32);
        }
    }

    /// Adds its sound into `out` as [`Voice::render_stereo`] does, its pitch
    /// bent by `pushes` (a ratio a frame: 1 as struck).
    pub fn render_stereo_bent(&mut self, out: &mut [f32], pushes: &[f32]) {
        let (pairs, _) = out.as_chunks_mut::<2>();
        let frames = pairs.len();
        self.run(frames, true, pushes, |k, [left, right]| {
            if let Some([l, r]) = pairs.get_mut(k) {
                *l += left;
                *r += right;
            }
        });
    }

    /// The body, string and tone retuned to `push` where it has moved.
    fn retune(&mut self) {
        if self.push.to_bits() == self.tuned.to_bits() {
            return;
        }
        self.tuned = self.push;
        let p = self.patch;
        for (i, mode) in p.modes.iter().enumerate() {
            if mode.amp > 0.0 && mode.ratio > 0.0 {
                self.modes
                    .set(i, p.freq * self.tuned * mode.ratio, mode.t60, mode.amp);
            }
        }
        if p.string.amp > 0.0 {
            self.string.tune(p.freq * self.tuned, p.string.t60);
        }
    }

    /// Adds its sound into `out`, left and right in turn: a drum and a
    /// cymbal where they stand ([`Patch::pan`]), through the microphones
    /// on and over the kit; the rest in the middle, [`CENTRE`] on each
    /// side.
    pub fn render_stereo(&mut self, out: &mut [f32]) {
        let (pairs, _) = out.as_chunks_mut::<2>();
        let frames = pairs.len();
        self.run(frames, true, &[], |k, [left, right]| {
            if let Some([l, r]) = pairs.get_mut(k) {
                *l += left;
                *r += right;
            }
        });
    }

    /// Runs `frames` samples, handing each one to `emit` with its frame:
    /// its two sides if `stereo`, or the one sound twice.
    fn run(
        &mut self,
        frames: usize,
        stereo: bool,
        pushes: &[f32],
        mut emit: impl FnMut(usize, [f32; 2]),
    ) {
        let sr = self.sr;
        let p = self.patch;
        let cymbal_pan = if stereo && p.cymbal.is_some() {
            dsp::equal_power(p.pan)
        } else {
            (1.0, 1.0)
        };
        let tone_half = if p.tone.amp > 0.0 && p.tone.detune != 0.0 {
            (p.tone.detune / 2400.0).exp2()
        } else {
            1.0
        };
        for k in 0..frames {
            if let Some(push) = pushes.get(k) {
                self.push = if push.is_finite() {
                    push.clamp(0.25, 4.0)
                } else {
                    1.0
                };
            }
            self.retune();
            if self.wait > 0 {
                self.wait -= 1;
                continue;
            }
            if self.t >= self.end || self.fade <= 0.0 {
                self.live = false;
                return;
            }
            let t = self.t as f32 / sr;
            let mut s = 0.0;

            // The struck body.
            if self.sounding {
                let pulse = if t < self.contact {
                    let x = t / self.contact;
                    (1.0 - (TAU * x).cos()) / self.contact * (1.0 / sr)
                } else {
                    0.0
                };
                let crack = if t < 0.012 && p.strike_noise > 0.0 {
                    self.noise.sample() * p.strike_noise * (1.0 - t / 0.012) * 0.25
                } else {
                    0.0
                };
                let exc = pulse + crack;
                if p.glide != 1.0 && self.t.is_multiple_of(16) && t < p.glide_time * 4.0 {
                    let g = 1.0 + (p.glide - 1.0) * (-t / p.glide_time.max(1e-4)).exp();
                    for (i, mode) in p.modes.iter().enumerate() {
                        self.modes
                            .set(i, p.freq * self.tuned * g * mode.ratio, mode.t60, mode.amp);
                    }
                }
                let mut body = self.modes.run(exc);
                if p.rattle > 0.0 {
                    let buzz = tap(&mut self.rattle_f, self.noise.sample(), Pass::Band);
                    body += buzz * body.abs() * p.rattle * 3.0;
                }
                s += body;
            }

            // Noise in bursts and grains.
            let nl = p.noise;
            if nl.amp > 0.0 {
                let mut env = 0.0f32;
                for b in 0..nl.bursts {
                    let tb = t - f32::from(b) * nl.gap;
                    if tb >= 0.0 {
                        let last = b + 1 == nl.bursts;
                        let decay = if last {
                            nl.decay
                        } else {
                            nl.decay.min(nl.gap * 0.6)
                        };
                        let e = if tb < nl.attack {
                            tb / nl.attack.max(1e-5)
                        } else {
                            (-(tb - nl.attack) / decay.max(1e-4) * 3.0).exp()
                        };
                        env = env.max(e);
                    }
                }
                if nl.grain > 0.0 {
                    let g = (t * nl.grain).fract();
                    env *= (1.0 - g).powi(3);
                }
                let x = self.noise.sample();
                let heard = if nl.circle > 0.0 {
                    let span = (nl.attack + nl.decay).max(1e-3);
                    let along = (t / span).min(1.0);
                    env = 0.5 - 0.5 * (std::f32::consts::TAU * along).cos();
                    let swing = (std::f32::consts::TAU * nl.circle * t).sin();
                    let cut = (nl.cut * (0.5 * swing).exp2()).min(sr * 0.45);
                    self.nf.set(&[cut, nl.q]);
                    let o = self.nf.outputs(x);
                    match nl.pass {
                        Pass::Low => o.low,
                        Pass::Band => o.band,
                        Pass::High => o.high,
                    }
                } else {
                    tap(&mut self.nf, x, nl.pass)
                };
                s += heard * env * nl.amp;
            }

            // What stands somewhere: heard on each side as its
            // microphones have it.
            let mut placed = [0.0f32; 2];
            if p.cymbal.is_some() {
                let plate = self.cymbal.run();
                if stereo {
                    let (l, r) = cymbal_pan;
                    placed = [placed[0] + plate * l, placed[1] + plate * r];
                } else {
                    s += plate;
                }
            }
            if p.drum.is_some() {
                if stereo {
                    let (l, r) = self.drum.run_stereo(p.pan);
                    placed = [placed[0] + l * MICS, placed[1] + r * MICS];
                } else {
                    s += self.drum.run();
                }
            }

            // A plucked string.
            if p.string.amp > 0.0 {
                s += self.string.run() * p.string.amp;
            }

            // Oscillators through an enveloped filter.
            let tn = p.tone;
            if tn.amp > 0.0 {
                let vib = if tn.vib > 0.0 {
                    (tn.vib / 1200.0 * (TAU * tn.vib_rate * t).sin()).exp2()
                } else {
                    1.0
                };
                let mut osc = 0.0;
                let n = if tn.detune != 0.0 { 2 } else { 1 };
                // (Two oscillators sit either side of the note, half the
                // detune each: the pair is in tune.)
                let half = tone_half;
                for (k, ph) in self.phase.iter_mut().enumerate().take(n) {
                    let det = if k == 1 { half } else { 1.0 / half };
                    let inc = p.freq * self.tuned * vib * det / sr;
                    *ph = (*ph + inc).fract();
                    osc += match tn.wave {
                        Wave::Saw => dsp::osc::saw(*ph, inc),
                        Wave::Square => dsp::osc::square(*ph, inc),
                        Wave::Sine => dsp::osc::sin_turns(*ph),
                    };
                }
                osc /= n as f32;
                if self.t.is_multiple_of(8) {
                    let fe = 1.0 + (tn.fenv - 1.0) * (-t / tn.fdecay.max(1e-4)).exp();
                    self.tf.set(&[(tn.cut * fe).min(sr * 0.45), tn.q]);
                }
                let f = self.tf.outputs(osc).low;
                let amp = match self.off {
                    Some((at, from)) if t >= at => {
                        from * (-(t - at) / tn.release.max(1e-4) * 4.0).exp()
                    }
                    _ => tone_level(&tn, t),
                };
                s += f * amp * tn.amp;
            }

            let level = self.gain * self.fade;
            let heard = if stereo {
                let [l, r] = placed;
                [
                    self.lp.run(s * CENTRE + l) * level,
                    self.lp_right.run(s * CENTRE + r) * level,
                ]
            } else {
                [self.lp.run(s) * level; 2]
            };
            self.fade = (self.fade - self.fade_step).max(0.0);
            emit(k, heard);
            self.t += 1;
        }
    }
}
dsp::restore_fields!(Voice {
    patch,
    live,
    wait,
    gain,
    loud,
    contact,
    group,
    fade,
    fade_step,
    t,
    end,
    modes,
    sounding,
    noise,
    nf,
    rattle_f,
    string,
    cymbal,
    drum,
    phase,
    tf,
    lp,
    lp_right,
    sr,
    choked,
    plates,
    push,
    tuned,
    off
});
dsp::restore_copy!(Patch);
