//! The score's own voices: a pool of a few dozen, each one sound for one
//! note, played from a list of timed events. The orchestra is not here (it
//! plays through gameta's instruments, see `orchestra`).

use dsp::{
    Cymbal, Drum, DrumTone, FmPair, Formant, Harpsichord, HarpsichordPluck, Kick, KsString, Modal, Osc, Reverb, SR,
    Svf, Wave, White, hz,
};

/// The most voices sounding at once; past it the oldest is let go.
pub const VOICES: usize = 40;

/// What a note sounds on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A music-box tine: a sine with a bright inharmonic overtone, short.
    MusicBox,
    /// A celesta-like FM bell.
    Celesta,
    /// A big distant FM bell, long and inharmonic.
    Bell,
    Harpsi,
    /// A plucked string.
    Pluck,
    /// A clock's tick or a relay's click: a struck tiny bar; the pitch sets its colour.
    Tick,
    /// Hammered metal: an inharmonic struck plate.
    Metal,
    Kick,
    Snare,
    Hat,
    /// Steam: noise in a band that falls.
    Hiss,
    /// Wind: noise in a slow-moving band.
    Wind,
    /// A rising noise sweep into a change.
    Riser,
    /// A filtered saw bass.
    Bass,
    /// A brass-like synth: two saws, the filter opening with the breath.
    Brass,
    /// A soaring lead with vibrato.
    Lead,
    /// A short square-wave sequencer note.
    Arp,
    /// A pure sine blip.
    Bleep,
    /// Three detuned saws, slow and soft.
    Pad,
    /// A voice: a buzz through vowel formants, the vowel moving.
    Vox,
    /// A sustained, nearly pure tone.
    Tone,
}

/// One note.
#[derive(Clone, Copy, Debug)]
pub struct Ev {
    /// When it starts, in beats from the top.
    pub beat: f64,
    /// How long it is held, in beats.
    pub len: f32,
    pub kind: Kind,
    /// MIDI pitch.
    pub pitch: f32,
    pub vel: f32,
    /// -1 (left) .. 1 (right).
    pub pan: f32,
    /// How much goes to the hall.
    pub verb: f32,
}

enum Gen {
    Fm {
        op: FmPair,
        op2: FmPair,
        index: f32,
        idecay: f32,
        dec: f32,
        ratio2: f32,
    },
    Harp(Box<Harpsichord>),
    Ks(Box<KsString>),
    Modal(Box<Modal<6>>),
    Kick(Box<Kick>),
    Snare(Box<Drum>),
    Hat(Box<Cymbal>),
    Noise {
        n: White,
        f: Svf,
        fc: f32,
        f1: f32,
        step: f32,
        q: f32,
    },
    Saws {
        o: [Osc; 3],
        f: Svf,
        cut0: f32,
        cut1: f32,
        open: f32,
        q: f32,
        vib: f32,
        lfo: f32,
        mix: [f32; 3],
    },
    Vox {
        o: Osc,
        f: Formant,
        v0: f32,
        v1: f32,
        lfo: f32,
    },
    Sine {
        o: Osc,
        o2: Osc,
    },
}

struct Voice {
    sound: Gen,
    kind: Kind,
    freq: f32,
    age: u32,
    /// Held this many samples, then released.
    hold: u32,
    attack: f32,
    release: f32,
    vel: f32,
    gl: f32,
    gr: f32,
    verb: f32,
    /// The sweep's length (risers, hisses), in samples.
    span: f32,
}

fn rel_of(kind: Kind) -> f32 {
    match kind {
        Kind::Pad | Kind::Vox => 1.6,
        Kind::Wind | Kind::Tone => 2.0,
        Kind::Lead | Kind::Brass => 0.25,
        Kind::Bass => 0.05,
        Kind::Arp | Kind::Bleep => 0.03,
        Kind::Hiss | Kind::Riser => 0.08,
        _ => 0.0,
    }
}

fn attack_of(kind: Kind) -> f32 {
    match kind {
        Kind::Pad | Kind::Vox => 0.9,
        Kind::Wind | Kind::Tone => 1.5,
        Kind::Lead => 0.06,
        Kind::Brass => 0.04,
        Kind::Bass | Kind::Arp | Kind::Bleep => 0.003,
        Kind::Hiss => 0.01,
        _ => 0.0,
    }
}

/// Whether the sound rings on by itself once struck (its length is a hint).
fn struck(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::MusicBox
            | Kind::Celesta
            | Kind::Bell
            | Kind::Harpsi
            | Kind::Pluck
            | Kind::Tick
            | Kind::Metal
            | Kind::Kick
            | Kind::Snare
            | Kind::Hat
    )
}

fn ring_of(kind: Kind) -> f32 {
    match kind {
        Kind::MusicBox => 1.2,
        Kind::Celesta => 1.8,
        Kind::Bell => 7.0,
        Kind::Harpsi => 3.0,
        Kind::Pluck => 2.0,
        Kind::Tick => 0.08,
        Kind::Metal => 2.2,
        Kind::Kick | Kind::Snare => 0.6,
        Kind::Hat => 0.3,
        _ => 0.0,
    }
}

impl Voice {
    fn new(e: &Ev, beat_s: f32, seed: u32) -> Voice {
        let f = hz(e.pitch);
        let span = (e.len * beat_s * SR).max(1.0);
        let noise = |init: f32, f0: f32, f1: f32, q: f32| Gen::Noise {
            n: White::new(seed),
            f: Svf::new(SR, init, q),
            fc: f0,
            f1,
            step: (f1 / f0).powf(1.0 / span),
            q,
        };
        let sound = match e.kind {
            Kind::MusicBox => Gen::Fm {
                op: FmPair::new(SR, 5.04),
                op2: FmPair::new(SR, 1.0),
                index: 0.25,
                idecay: 0.05,
                dec: 0.5,
                ratio2: 2.0,
            },
            Kind::Celesta => Gen::Fm {
                op: FmPair::new(SR, 3.5),
                op2: FmPair::new(SR, 1.0),
                index: 0.6,
                idecay: 0.15,
                dec: 0.7,
                ratio2: 4.0,
            },
            Kind::Bell => Gen::Fm {
                op: FmPair::new(SR, 1.4),
                op2: FmPair::new(SR, 1.0),
                index: 1.1,
                idecay: 1.5,
                dec: 2.6,
                ratio2: 2.76,
            },
            Kind::Bleep => Gen::Fm {
                op: FmPair::new(SR, 2.0),
                op2: FmPair::new(SR, 1.0),
                index: 0.3,
                idecay: 0.03,
                dec: 0.12,
                ratio2: 0.0,
            },
            Kind::Harpsi => {
                let mut h = Box::new(Harpsichord::spanning(SR, seed, (e.pitch, e.pitch)));
                h.play(e.pitch, e.vel, false, None, HarpsichordPluck::PLAIN);
                Gen::Harp(h)
            }
            Kind::Pluck => {
                let mut s = Box::new(KsString::new(SR, 50.0, f, 1.6, 0.6, seed));
                s.pulse(0.62, 0.2, 0.7);
                Gen::Ks(s)
            }
            Kind::Tick => {
                let mut m = Box::new(Modal::new(
                    SR,
                    [
                        (f, 0.03, 0.6),
                        (f * 2.31, 0.02, 0.4),
                        (f * 3.9, 0.015, 0.3),
                        (f * 5.7, 0.01, 0.2),
                        (f * 0.5, 0.04, 0.1),
                        (f * 7.1, 0.006, 0.15),
                    ],
                ));
                m.strike(1.0);
                Gen::Modal(m)
            }
            Kind::Metal => {
                let mut m = Box::new(Modal::new(
                    SR,
                    [
                        (f, 1.8, 0.5),
                        (f * 1.47, 1.3, 0.35),
                        (f * 2.09, 1.0, 0.3),
                        (f * 2.56, 0.8, 0.25),
                        (f * 3.39, 0.5, 0.2),
                        (f * 4.17, 0.3, 0.15),
                    ],
                ));
                m.strike(1.0);
                Gen::Modal(m)
            }
            Kind::Kick => {
                let mut k = Box::new(Kick::new(SR, seed));
                k.hit(e.vel);
                Gen::Kick(k)
            }
            Kind::Snare => {
                let mut s = Box::new(Drum::new(SR, seed, DrumTone::SNARE));
                s.hit(e.vel);
                Gen::Snare(s)
            }
            Kind::Hat => {
                let mut c = Box::new(Cymbal::hat(SR, seed));
                c.hit(e.vel);
                Gen::Hat(c)
            }
            Kind::Hiss => noise(6000.0, 7000.0, 2500.0, 0.9),
            Kind::Wind => noise(f, f, f * 2.5, 3.0),
            Kind::Riser => noise(300.0, 300.0, 9000.0, 4.0),
            Kind::Bass => saws([1.0, 0.0, 0.5], f * 6.0, f * 1.5, 0.12, 2.0, 0.0),
            Kind::Brass => saws([1.0, 1.0, 0.0], f * 1.2, f * 6.0, 0.15, 1.2, 0.004),
            Kind::Lead => saws([1.0, 0.6, 0.3], f * 5.0, f * 4.0, 0.3, 1.5, 0.012),
            Kind::Arp => Gen::Saws {
                o: [
                    Osc::new(SR, Wave::Pulse(0.3)),
                    Osc::new(SR, Wave::Square),
                    Osc::new(SR, Wave::Sine),
                ],
                f: Svf::new(SR, f * 8.0, 3.0),
                cut0: f * 10.0,
                cut1: f * 2.0,
                open: 0.06,
                q: 3.0,
                vib: 0.0,
                lfo: 0.0,
                mix: [1.0, 0.0, 0.4],
            },
            Kind::Pad => saws([1.0, 1.0, 1.0], f * 2.0, f * 3.5, 2.0, 0.8, 0.0),
            Kind::Vox => Gen::Vox {
                o: Osc::new(SR, Wave::Saw),
                f: Formant::new(SR, 0.0),
                v0: (seed % 5) as f32 * 0.8,
                v1: ((seed / 5) % 5) as f32 * 0.8,
                lfo: 0.0,
            },
            Kind::Tone => Gen::Sine {
                o: Osc::new(SR, Wave::Sine),
                o2: Osc::new(SR, Wave::Sine),
            },
        };
        let (l, r) = dsp::equal_power(e.pan.clamp(-1.0, 1.0));
        let hold = if struck(e.kind) {
            ring_of(e.kind).max(e.len * beat_s)
        } else {
            e.len * beat_s
        };
        Voice {
            sound,
            kind: e.kind,
            freq: f,
            age: 0,
            hold: (hold * SR) as u32,
            attack: attack_of(e.kind) * SR,
            release: rel_of(e.kind) * SR,
            vel: e.vel,
            gl: l,
            gr: r,
            verb: e.verb,
            span,
        }
    }

    fn done(&self) -> bool {
        self.age > self.hold + (5.0 * self.release) as u32 + 32
    }

    fn run(&mut self) -> f32 {
        let t = self.age as f32;
        self.age = self.age.saturating_add(1);
        let mut env = if self.attack > 0.0 {
            (t / self.attack).min(1.0)
        } else {
            1.0
        };
        let held = self.hold as f32;
        if t > held {
            env *= if self.release > 0.0 {
                (-(t - held) / self.release).exp()
            } else {
                0.0
            };
        }
        let secs = t / SR;
        let f = self.freq;
        let x = match &mut self.sound {
            Gen::Fm {
                op,
                op2,
                index,
                idecay,
                dec,
                ratio2,
            } => {
                let i = *index * (-secs / *idecay).exp();
                let a = op.next(f, i);
                let b = if *ratio2 > 0.0 {
                    0.3 * op2.next(f * *ratio2, 0.0) * (-secs / (0.4 * *dec)).exp()
                } else {
                    0.0
                };
                (a + b) * (-secs / *dec).exp()
            }
            Gen::Harp(h) => h.run() * 1.6,
            Gen::Ks(s) => s.run(0.0),
            Gen::Modal(m) => m.run(0.0),
            Gen::Kick(k) => k.run(),
            Gen::Snare(s) => s.run(),
            Gen::Hat(c) => c.run(),
            Gen::Noise {
                n,
                f: filt,
                fc,
                f1,
                step,
                q,
            } => {
                let p = (t / self.span).min(1.0);
                let cur = if t < self.span {
                    let c = *fc;
                    *fc *= *step;
                    c
                } else {
                    *f1
                };
                let y = filt.tick(cur, *q, n.sample()).band;
                if self.kind == Kind::Riser {
                    y * (0.2 + 0.8 * p)
                } else {
                    y
                }
            }
            Gen::Saws {
                o,
                f: filt,
                cut0,
                cut1,
                open,
                q,
                vib,
                lfo,
                mix,
            } => {
                *lfo = (*lfo + 5.2 / SR).fract();
                let v = 1.0 + *vib * (secs * 2.0).min(1.0) * (std::f32::consts::TAU * *lfo).sin();
                let fr = f * v;
                let [a, b, c] = o;
                let s = mix[0] * a.next(fr)
                    + mix[1] * b.next(fr * 1.006)
                    + mix[2] * c.next(fr * if self.kind == Kind::Pad { 0.996 } else { 0.5 });
                let k = (secs / *open).min(1.0);
                let fc = *cut0 + (*cut1 - *cut0) * k;
                filt.tick(fc.min(16_000.0), *q, s).low * 0.6
            }
            Gen::Vox {
                o,
                f: form,
                v0,
                v1,
                lfo,
            } => {
                *lfo = (*lfo + 4.7 / SR).fract();
                let vib = 1.0 + 0.006 * (std::f32::consts::TAU * *lfo).sin();
                let p = (t / self.span).min(1.0);
                if self.age.is_multiple_of(64) {
                    form.set(*v0 + (*v1 - *v0) * p, if f > 300.0 { 1.15 } else { 1.0 });
                }
                form.run(o.next(f * vib)) * 1.4
            }
            Gen::Sine { o, o2 } => o.next(f) + 0.15 * o2.next(f * 2.001),
        };
        x * env * self.vel
    }
}

#[allow(clippy::too_many_arguments)]
fn saws(mix: [f32; 3], cut0: f32, cut1: f32, open: f32, q: f32, vib: f32) -> Gen {
    Gen::Saws {
        o: [
            Osc::new(SR, Wave::Saw).at(0.0),
            Osc::new(SR, Wave::Saw).at(0.37),
            Osc::new(SR, Wave::Saw).at(0.71),
        ],
        f: Svf::new(SR, cut0.max(20.0), q),
        cut0,
        cut1,
        open,
        q,
        vib,
        lfo: 0.0,
        mix,
    }
}

/// Plays a sorted list of events.
pub struct Synth {
    events: Vec<Ev>,
    next: usize,
    voices: Vec<Voice>,
    beat_s: f64,
    sample: u64,
    hall: Reverb,
    seed: u32,
}

impl Synth {
    pub fn new(bpm: f32, mut events: Vec<Ev>) -> Synth {
        events.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        let hall = Reverb::with_room(SR, 3.5, 1.3);
        Synth {
            events,
            next: 0,
            voices: Vec::with_capacity(VOICES),
            beat_s: 60.0 / f64::from(bpm.max(1.0)),
            sample: 0,
            hall,
            seed: 1,
        }
    }

    /// Adds this synth's sound to `out` (interleaved stereo).
    pub fn add(&mut self, out: &mut [f32]) {
        for frame in out.as_chunks_mut::<2>().0 {
            let now = self.sample as f64 / f64::from(SR) / self.beat_s;
            while let Some(e) = self.events.get(self.next) {
                if e.beat > now {
                    break;
                }
                self.next += 1;
                if e.vel <= 0.001 {
                    continue;
                }
                if self.voices.len() >= VOICES {
                    // Let go of the oldest.
                    if let Some((i, _)) = self.voices.iter().enumerate().max_by_key(|(_, v)| v.age)
                    {
                        self.voices.swap_remove(i);
                    }
                }
                self.seed = self
                    .seed
                    .wrapping_mul(1_664_525)
                    .wrapping_add(1_013_904_223);
                self.voices
                    .push(Voice::new(e, self.beat_s as f32, self.seed >> 8));
            }
            let (mut l, mut r, mut send) = (0.0, 0.0, 0.0);
            for v in &mut self.voices {
                let x = v.run();
                l += x * v.gl;
                r += x * v.gr;
                send += x * v.verb;
            }
            self.voices.retain(|v| !v.done());
            let (hl, hr) = self.hall.run_mono(send * 0.5);
            let [a, b] = frame;
            *a += l + hl;
            *b += r + hr;
            self.sample += 1;
        }
    }
}
