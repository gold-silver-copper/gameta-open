//! The synth pads as a node: dsp's pad ([`dsp::Pad`]), drifting saws
//! through ladders that breathe, in the rack's settings.
//!
//! **Hit:** a [`Swell`]: a pitch.
//!
//! **Ownership:** a voice a note, from the song's pool (all of it: the
//! written notes never steal). A new note takes a voice that is let go and
//! silent, else the one let go longest ago, else the oldest held (a steal,
//! counted). A note's pitch, gain and brightness on the frame of its `Off`
//! are its release's. A note sounds until its `Off`, then dies away by its
//! release. Two notes of one pitch are two voices, each its own note to the
//! end, unless the pad's [`Restrike`] says it [`Restrike::Continues`] (the
//! cloud pads): then a note at the pitch of a voice still sounding (held or
//! dying away) takes that voice over, its swell going on where it is and its
//! level gliding to the new note's over 20 ms (not a steal: the note before
//! is no longer the voice's, and its `Off` and values reach nothing).
//!
//! **Ports:** per note `PITCH` (semitones), `GAIN` (dB) and `BRIGHT` (added
//! to the preset's brightness); for the node `SPREAD` (times the preset's
//! detune, on every voice at once), `ATTACK` and `RELEASE` (times the
//! preset's times, from the next note struck or let go: a release under way
//! keeps the time it began with), and what a page turns it by
//! ([`super::shade`]).
//!
//! **Outputs:** one stereo pair, the saws' own spread. A rack pad was heard
//! through an ensemble: [`ensembled`] wires one after it.

use crate::fx::Ensemble;
pub use crate::instruments::rack::adsr;
/// A pad's sound: its envelope, brightness, detune and level.
pub use crate::instruments::rack::patch::Pad as Setting;
use crate::instruments::{Family, Kind};
use crate::song::{
    Activity, Class, Db, Node, NodeRef, Occurrence, Pair, Prepare, Q, Ratio, Run, Semitones, Shape,
    SongBuilder, What,
};

use super::shade::{Shade, Turned};
use super::sounds::Draw;
use super::{Outs, Step, gain, steps};

/// A pad's preset: its name, family, band role, description and setting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadPreset {
    pub name: &'static str,
    pub family: Family,
    pub kind: Kind,
    pub says: &'static str,
    pub pad: Setting,
    pub restrike: Restrike,
}

/// What a note does at the pitch of a voice still sounding: starts a voice
/// of its own, or continues the one sounding (a cloud: a chord moved under
/// a held tone keeps the tone's swell).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restrike {
    Fresh,
    Continues,
}

pub const DARK: PadPreset = PadPreset {
    name: "darkpad",
    family: Family::Synth,
    kind: Kind::Pad,
    says: "a dark wide pad with a slow attack that shifts as it holds",
    pad: Setting {
        amp: adsr(1.0, 1.5, 0.85, 3.0),
        bright: 0.22,
        spread: 16.0,
        gain: 0.5,
    },
    restrike: Restrike::Fresh,
};

pub const WARM: PadPreset = PadPreset {
    name: "pad",
    family: Family::Synth,
    kind: Kind::Pad,
    says: "a warm wide synth wash: slow attack, long release",
    pad: Setting {
        amp: adsr(1.4, 1.0, 0.8, 2.8),
        bright: 0.4,
        spread: 14.0,
        gain: 0.42,
    },
    restrike: Restrike::Fresh,
};

/// The storm cloud's pad: dark, wide, slow to swell and slow to go, behind
/// a break without masking it; a tone the next chord shares goes on.
pub const DARK_PADS: PadPreset = PadPreset {
    name: "dark pads",
    family: Family::Synth,
    kind: Kind::Pad,
    says: "a dark slow cloud behind the break: wide, its ladders low, a shared tone held on",
    pad: Setting {
        amp: adsr(2.2, 2.0, 0.9, 3.5),
        bright: 0.16,
        spread: 22.0,
        gain: 0.5,
    },
    restrike: Restrike::Continues,
};

/// The cloud brought forward to be the whole of an atmosphere: brighter,
/// wider, sooner.
pub const AIR_PADS: PadPreset = PadPreset {
    name: "air pads",
    family: Family::Synth,
    kind: Kind::Pad,
    says: "the cloud brought forward: a brighter, wider, sooner pad that is the atmosphere",
    pad: Setting {
        amp: adsr(1.2, 1.5, 0.9, 3.0),
        bright: 0.34,
        spread: 28.0,
        gain: 0.5,
    },
    restrike: Restrike::Continues,
};

pub const PRESETS: &[PadPreset] = &[DARK, WARM, DARK_PADS, AIR_PADS];

impl PadPreset {
    pub fn named(name: &str) -> Option<&'static PadPreset> {
        PRESETS.iter().find(|p| p.name == name)
    }
}

/// A note of a pad: a pitch (MIDI).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swell {
    pub pitch: f32,
}

/// A pad node: its setting (a catalogue row's, [`PadPreset::pad`], or one
/// written for a song).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pad {
    pub setting: Setting,
    pub restrike: Restrike,
    pub seed: u32,
}

impl Pad {
    /// A pad of `setting` whose every note is its own voice.
    pub fn with(setting: Setting) -> Pad {
        Pad {
            setting,
            restrike: Restrike::Fresh,
            seed: 0x9AD,
        }
    }

    /// A catalogue row's pad: its setting and its restrike.
    pub fn of(preset: PadPreset) -> Pad {
        Pad {
            restrike: preset.restrike,
            ..Pad::with(preset.pad)
        }
    }

    pub fn named(name: &str) -> Option<Pad> {
        PadPreset::named(name).map(|p| Pad::of(*p))
    }

    pub fn seed(self, seed: u32) -> Pad {
        Pad { seed, ..self }
    }
}

/// Seconds a continued note's level glides to its own over.
const CONTINUE: f32 = 0.02;

/// The longest a note dies away against the preset's release.
const LONGEST: f32 = 2.0;

/// What each cloud may be, all round its own height: another wave, another
/// mouth, another breath.
const CLOUD: &[Draw] = &[
    Draw::Of(&[
        (
            "its own",
            &[("bright", -0.20, 0.20), ("chest", -0.20, 0.30)],
        ),
        (
            "hollow",
            &[
                ("wave", 2.0, 2.0),
                ("bright", -0.1, 0.4),
                ("chest", 0.0, 0.3),
            ],
        ),
        (
            "glass",
            &[
                ("wave", 1.0, 1.0),
                ("octave", 0.6, 1.0),
                ("bright", 0.4, 0.9),
            ],
        ),
        (
            "reeds",
            &[
                ("wave", 3.00, 3.00),
                ("bright", 0.00, 0.40),
                ("chest", -0.30, 0.10),
            ],
        ),
        (
            "singing on ah",
            &[
                ("vowel", 0.7, 1.0),
                ("bright", 0.4, 0.8),
                ("chest", -0.4, 0.0),
            ],
        ),
        ("humming", &[("vowel", -1.0, -0.7), ("bright", -0.3, 0.1)]),
        ("wind in it", &[("air", 0.80, 1.00), ("bright", 0.60, 1.00)]),
        (
            "opening and shutting",
            &[
                ("breath", 0.60, 1.00),
                ("bite", 0.60, 0.90),
                ("bright", -0.10, 0.40),
            ],
        ),
        (
            "deep and dark",
            &[("bright", -1.0, -0.6), ("chest", 0.4, 0.9)],
        ),
        (
            "high strings",
            &[
                ("octave", 0.70, 1.00),
                ("chest", -1.00, -0.70),
                ("bright", 0.70, 1.00),
            ],
        ),
    ]),
    Draw::Word("spread", 0.6, 1.4),
    Draw::Word("attack", -0.1, 0.4),
];

/// What is drawn of a row here that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[
    ("darkpad", CLOUD),
    ("pad", CLOUD),
    ("dark pads", CLOUD),
    ("air pads", CLOUD),
];

crate::song::kind!(Pad {
    hit: Swell,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        BRIGHT: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
        SPREAD: Ratio = Block(0.0, 4.0, 1.0) [Timbre]
            as "spread": "how far out of tune with each other they are, times its own",
        ATTACK: Ratio = Block(0.05, 4.0, 1.0) [Attack],
        RELEASE: Ratio = Block(0.05, LONGEST, 1.0) [Decay],
        OPEN: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "bright": "how far its filter opens: -1 shut and dark, 0 its own, 1 open",
        WAVE: Ratio = Block(0.0, 3.0, 0.0) [Timbre]
            as "wave": "what it plays: 0 saws, 1 round and glassy, 2 hollow as a clarinet, 3 thin as a reed",
        OCTAVE: Ratio = Block(0.0, 1.0, 0.0) [Timbre]
            as "octave": "how much of it is an octave up: 0 none, 1 nearly half",
        AIR: Ratio = Block(0.0, 1.0, 0.0) [Timbre]
            as "air": "how much breath is blown through it",
        BITE: Ratio = Block(0.0, 1.0, 0.0) [Timbre]
            as "bite": "how much its filter rings, from its own up",
        BREATH: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "breath": "how far it opens and shuts by itself: -1 not at all, 0 its own, 1 wide",
        CHEST: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "chest": "how much of it is low: -1 thin, 0 its own, 1 full",
        VOWEL: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "vowel": "how much it sings: -1 on oo, 0 not at all, 1 on ah",
        ONSET: Ratio = Block(-1.0, 1.0, 0.0) [Attack]
            as "attack": "how a note begins: -1 let in softly, 0 its own way, 1 as hard as it goes",
    },
    shape: |p| Shape {
        audio_out: 2,
        // (Its longest release, at the highest rate a song is made at.)
        tail: (p.setting.amp.r * LONGEST * 96_000.0) as u32,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |p, prep| PadNode::new(p, prep),
    playable: |s| s.pitch.is_finite() && (0.0..=127.0).contains(&s.pitch),
});

/// One voice: its pad, the note that has it (none: free or let go), whether
/// that note is held, and when it was struck or let go.
struct Voice {
    pad: dsp::Pad,
    /// The level its note's velocity gave it, and (a note continuing it)
    /// the level it glides from and how far it has come (1: arrived).
    vel: f32,
    was: f32,
    glide: f32,
    /// The pitch it was struck at (bits: a cloud continues an equal one).
    pitch: u32,
    owner: Option<Occurrence>,
    held: bool,
    since: u64,
}

/// Nobody shaping it.
const OWN: [f32; 4] = [1.0, 1.0, 1.0, 0.0];

struct PadNode {
    voices: Vec<Voice>,
    setting: Setting,
    restrike: Restrike,
    rate: f32,
    seed: u32,
    clock: u64,
    /// `SPREAD`, `ATTACK`, `RELEASE`, `ONSET`; and the words of its sound.
    shaped: [f32; 4],
    turned: Turned,
    shade: Shade,
    out: Outs<2>,
}

impl PadNode {
    fn new(p: &Pad, prep: Prepare) -> PadNode {
        let rate = prep.rate as f32;
        // (The song's pool, all of it: the written notes never steal.)
        let n = prep.pool.max(1);
        let mut node = PadNode {
            voices: Vec::with_capacity(n),
            setting: p.setting,
            restrike: p.restrike,
            rate,
            seed: p.seed,
            clock: 0,
            shaped: OWN,
            turned: Turned::default(),
            shade: Shade::new(rate),
            out: Outs::new(),
        };
        for i in 0..n {
            let pad = node.fresh(i);
            node.voices.push(Voice {
                pad,
                vel: 1.0,
                was: 1.0,
                glide: 1.0,
                pitch: 0,
                owner: None,
                held: false,
                since: 0,
            });
        }
        node
    }

    /// Voice `i`'s pad as made, set as the node's ports say.
    fn fresh(&self, i: usize) -> dsp::Pad {
        let mut pad = dsp::Pad::new(self.rate, self.seed.wrapping_add(i as u32 * 7919));
        self.shape(&mut pad);
        pad
    }

    fn shape(&self, pad: &mut dsp::Pad) {
        let a = self.setting.amp;
        let [spread, attack, release, onset] = self.shaped;
        // (Softly: twice as long. Hard: a thirtieth.)
        let by = if onset < 0.0 { -onset } else { -5.0 * onset };
        let attack = attack * by.exp2();
        pad.set_envelope(a.a * attack, a.d, a.s, a.r * release);
        pad.spread = self.setting.spread * spread;
        pad.wash(self.turned.wash());
    }
}

impl Voice {
    /// Its level now: its note's, or on its way there from the note before.
    fn level(&self) -> f32 {
        let t = 0.5 - 0.5 * (std::f32::consts::PI * self.glide.clamp(0.0, 1.0)).cos();
        self.was + (self.vel - self.was) * t
    }
}

/// The voice for a new note: a silent one (let go and finished, whoever it
/// was last: so where a slice ends never decides), else the one let go
/// longest ago, else the oldest held (a steal: true).
fn take(voices: &[Voice]) -> (usize, bool) {
    let free = voices.iter().position(|v| !v.held && v.pad.done());
    if let Some(i) = free {
        return (i, false);
    }
    let by = |held: bool| {
        voices
            .iter()
            .enumerate()
            .filter(|(_, v)| v.held == held)
            .min_by_key(|(_, v)| v.since)
            .map(|(i, _)| i)
    };
    match by(false) {
        Some(i) => (i, false),
        None => (by(true).unwrap_or(0), true),
    }
}

impl Node for PadNode {
    fn reset(&mut self) {
        self.shaped = OWN;
        self.turned = Turned::default();
        self.shade = Shade::new(self.rate);
        self.clock = 0;
        for i in 0..self.voices.len() {
            let pad = self.fresh(i);
            if let Some(v) = self.voices.get_mut(i) {
                *v = Voice {
                    pad,
                    vel: 1.0,
                    was: 1.0,
                    glide: 1.0,
                    pitch: 0,
                    owner: None,
                    held: false,
                    since: 0,
                };
            }
        }
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let shaped = [
            cx.value(Pad::SPREAD).at(0),
            cx.value(Pad::ATTACK).at(0),
            cx.value(Pad::RELEASE).at(0),
            cx.value(Pad::ONSET).at(0),
        ];
        let turned = Turned::of(&[
            cx.value(Pad::OPEN).at(0),
            cx.value(Pad::WAVE).at(0),
            cx.value(Pad::OCTAVE).at(0),
            cx.value(Pad::AIR).at(0),
            cx.value(Pad::BITE).at(0),
            cx.value(Pad::BREATH).at(0),
            cx.value(Pad::CHEST).at(0),
            cx.value(Pad::VOWEL).at(0),
        ]);
        if turned != self.turned {
            self.shade.set(turned);
        }
        if turned != self.turned || shaped.map(f32::to_bits) != self.shaped.map(f32::to_bits) {
            (self.shaped, self.turned) = (shaped, turned);
            for i in 0..self.voices.len() {
                let mut pad = self.voices.get(i).map(|v| v.pad);
                if let Some(p) = pad.as_mut() {
                    self.shape(p);
                }
                if let (Some(v), Some(p)) = (self.voices.get_mut(i), pad) {
                    v.pad = p;
                }
            }
        }
        let base = self.setting.bright;
        let level = self.setting.gain;
        let continues = self.restrike == Restrike::Continues;
        let glide = 1.0 / (CONTINUE * self.rate).max(1.0);
        let mut steals = 0u32;
        let PadNode {
            voices,
            clock,
            out,
            shade,
            ..
        } = self;
        steps(cx, |step| match step {
            Step::Frames(a, b) => {
                // (No voice changes hands between two events: each held
                // note's values are looked up once for these frames, each
                // voice is run through them and added in at each frame in
                // the voices' order; a value's power is taken again only
                // where the value moved.)
                let mut sum = [[0.0f32; Q]; 2];
                let mut sounds = [false; Q];
                for v in voices.iter_mut() {
                    let values = match (v.owner, v.held) {
                        (Some(occ), true) => Some([
                            cx.note_value(occ, Pad::PITCH),
                            cx.note_value(occ, Pad::GAIN),
                            cx.note_value(occ, Pad::BRIGHT),
                        ]),
                        _ => None,
                    };
                    let (mut pitch, mut loud) = (None::<(u32, f32)>, None::<(u32, f32)>);
                    for i in a..b {
                        if let Some([p, g, br]) = &values {
                            let push = p.at(i);
                            v.pad.push = match pitch {
                                Some((bits, ratio)) if bits == push.to_bits() => ratio,
                                _ => {
                                    let ratio = 2f32.powf(push.clamp(-24.0, 24.0) / 12.0);
                                    pitch = Some((push.to_bits(), ratio));
                                    ratio
                                }
                            };
                            if v.glide < 1.0 {
                                v.glide = (v.glide + glide).min(1.0);
                            }
                            let vel = v.level();
                            let db = g.at(i);
                            let times = match loud {
                                Some((bits, times)) if bits == db.to_bits() => times,
                                _ => {
                                    let times = gain(db);
                                    loud = Some((db.to_bits(), times));
                                    times
                                }
                            };
                            v.pad.gain = vel * times;
                            v.pad.bright = (base + br.at(i)).clamp(0.0, 1.0);
                        }
                        let (x, y) = v.pad.run();
                        if let Some(s) = sounds.get_mut(i - a) {
                            *s |= !v.pad.done();
                        }
                        let [sl, sr] = &mut sum;
                        if let (Some(l), Some(r)) = (sl.get_mut(i - a), sr.get_mut(i - a)) {
                            (*l, *r) = (*l + x, *r + y);
                        }
                    }
                }
                let [sl, sr] = sum;
                let shaded = shade.on();
                for ((i, (mut l, mut r)), sounds) in (a..b).zip(sl.into_iter().zip(sr)).zip(sounds)
                {
                    if shaded && sounds {
                        [l, r] = shade.run([l, r]);
                    } else if shaded {
                        // (All of them done: nothing rings on in it.)
                        shade.still(turned);
                    }
                    out.put(0, i, l * level);
                    out.put(1, i, r * level);
                }
            }
            Step::Event(e) => match e.what {
                What::On { hit, velocity, .. } => {
                    let Some(s) = cx.hit::<Swell>(hit) else {
                        return;
                    };
                    let vel = 0.4 + 0.6 * velocity.clamp(0.0, 1.0);
                    // (A cloud: a voice at its pitch still sounding goes on.)
                    let same = |v: &Voice| v.pitch == s.pitch.to_bits() && !v.pad.done();
                    if let Some(v) = voices.iter_mut().filter(|_| continues).find(|v| same(v)) {
                        *clock += 1;
                        (v.was, v.glide) = (v.level(), 0.0);
                        v.vel = vel;
                        v.pad.regate();
                        (v.owner, v.held, v.since) = (Some(e.occ), true, *clock);
                        return;
                    }
                    let (i, stole) = take(voices);
                    steals += u32::from(stole);
                    *clock += 1;
                    if let Some(v) = voices.get_mut(i) {
                        // (A note's level: its velocity's, times its GAIN.)
                        (v.vel, v.was, v.glide) = (vel, vel, 1.0);
                        v.pitch = s.pitch.to_bits();
                        (v.pad.push, v.pad.gain) = (1.0, v.vel);
                        v.pad.bright = base;
                        v.pad.note_on(s.pitch);
                        (v.owner, v.held, v.since) = (Some(e.occ), true, *clock);
                    }
                }
                What::Off => {
                    let its = |v: &&mut Voice| v.owner == Some(e.occ) && v.held;
                    if let Some(v) = voices.iter_mut().find(its) {
                        // (Its values on the frame it ends are its release's.)
                        let i = e.at as usize;
                        let push = cx.note_value(e.occ, Pad::PITCH).at(i);
                        v.pad.push = 2f32.powf(push.clamp(-24.0, 24.0) / 12.0);
                        v.pad.gain = v.vel * gain(cx.note_value(e.occ, Pad::GAIN).at(i));
                        let bright = cx.note_value(e.occ, Pad::BRIGHT).at(i);
                        v.pad.bright = (base + bright).clamp(0.0, 1.0);
                        *clock += 1;
                        v.pad.note_off();
                        (v.held, v.since) = (false, *clock);
                    }
                }
                What::Onset { .. } => {}
            },
        });
        for _ in 0..steals {
            cx.steal();
        }
        self.out.send(cx);
        if self.voices.iter().all(|v| !v.held && v.pad.done()) {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}

/// Adds a pad with an ensemble after it (a string machine's chorus, as the
/// rack heard its pads), and gives back both: the ensemble's output is the
/// pad as the rack sounded it.
pub fn ensembled(s: &mut SongBuilder, pad: Pad) -> (NodeRef<Pad>, Pair) {
    let p = s.add(pad);
    let e = s.add(Ensemble::new());
    // (The string machine's chorus is the pad's sound: kept in a dry song.)
    s.keep_dry(e);
    (p, s.chain(p.pair(), e))
}
