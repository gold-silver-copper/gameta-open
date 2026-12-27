//! The wobble basses as a node: dsp's one model of a synthesiser whose sound
//! a note moves ([`dsp::Wobble`]), in its settings.
//!
//! **Hit:** a [`Wub`]: a pitch and how its mouth moves over the note
//! ([`Mouth`]: once, opening, closing, open, shut, a swell, two wubs,
//! speeding up, slowing down).
//!
//! **Ownership:** one player, one note at a time. A note struck while another
//! sounds (held, or still dying away) takes over: its level carries on with
//! no new attack and its pitch glides there: legato, always. The note it took
//! over from is no longer this instrument's: its `Off` and values reach
//! nothing. From silence a note starts on its pitch. A note is held until its
//! `Off`, and only its `Off` ends it: its written span is a hint, the length
//! its mouth moves over (a note joined late starts its gesture where it
//! lands; one held past its span holds the gesture's end). A note let go
//! before its attack has spoken still sounds it: a note of one frame is
//! heard. Pitches the model cannot play (outside [`Patch::RANGE`]) are
//! refused when the song is built.
//!
//! **Ports:** per note `MOUTH` (-1 .. 1, added to the note's own gesture
//! and held between shut and open: sample-true, so a source on it means what
//! it says; 0, its default, the gesture alone), `PITCH` (semitones) and
//! `GAIN` (dB). A source bound to one of them ([`crate::song::SongBuilder::bind`])
//! drives it for every note that has no curve of its own on it: a beat
//! oscillator on `MOUTH` wubs whatever note sounds. A note let go keeps
//! moving as its values did: one that followed what is bound follows it
//! through its release, one that followed its own curve holds the curve's
//! value at its `Off`; where what drives the mouth changes (a note takes
//! over), the change is crossfaded ([`dsp::wobble::HANDOFF`]). For the node,
//! `DRIVE` (dB on the preset's drive), `FOLD` and `THROAT` (added to the
//! preset's).
//!
//! **Outputs:** one stereo pair (mono under its width corner).

use crate::song::{
    Activity, Class, Db, Node, Occurrence, Prepare, Ratio, Run, Semitones, Shape, What,
};
use dsp::wobble::{Mouth, Patch};

use super::{Outs, Step, gain, steps};

/// A wobble's preset: its name and the model's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WobblePreset {
    pub name: &'static str,
    pub says: &'static str,
    pub patch: Patch,
}

/// Sawtooths through a low-pass that the note opens and shuts.
pub const WOBBLE: WobblePreset = WobblePreset {
    name: "wobble bass",
    says: "sawtooths through a resonant low-pass a note opens and shuts",
    patch: Patch::WOBBLE,
};

/// A modulated sine through a throat, folded.
pub const GROWL: WobblePreset = WobblePreset {
    name: "growl bass",
    says: "a modulated sine through a throat that talks, folded",
    patch: Patch::GROWL,
};

pub const PRESETS: &[WobblePreset] = &[WOBBLE, GROWL];

impl WobblePreset {
    pub fn named(name: &str) -> Option<&'static WobblePreset> {
        PRESETS.iter().find(|p| p.name == name)
    }
}

/// A vowel's two resonances (Hz), by its place from the back of the mouth to
/// the front: 0 oo, 1 oh, 2 ah, 3 eh, 4 ee.
fn vowel(place: f32) -> (f32, f32) {
    const SAID: [(f32, f32); 5] = [
        (310.0, 720.0),
        (460.0, 860.0),
        (760.0, 1_240.0),
        (520.0, 1_800.0),
        (300.0, 2_250.0),
    ];
    let x = place.clamp(0.0, 4.0);
    let (i, along) = (x.floor() as usize, x.fract());
    let near = SAID.get(i).copied().unwrap_or(SAID[4]);
    let next = SAID.get(i + 1).copied().unwrap_or(near);
    let mid = |a: f32, b: f32| a * (b / a).powf(along);
    (mid(near.0, next.0), mid(near.1, next.1))
}

/// A number of the model a player brings to a song: its word, how it is set,
/// and what it does.
pub struct Number {
    pub word: &'static str,
    set: fn(&mut Patch, f32),
    pub says: &'static str,
}

const fn number(word: &'static str, set: fn(&mut Patch, f32), says: &'static str) -> Number {
    Number { word, set, says }
}

/// Every number a player may bring.
pub const NUMBERS: &[Number] = &[
    number(
        "octave",
        |p, x| p.octave = x,
        "octaves its voice is over the note",
    ),
    number("detune", |p, x| p.detune = x, "cents its saws are apart"),
    number(
        "unison",
        |p, x| p.unison = x,
        "cents its two sides are apart",
    ),
    number(
        "blend",
        |p, x| p.blend = x,
        "0 saws, 1 a sine pushed by another",
    ),
    number(
        "ratio",
        |p, x| p.ratio = x,
        "the pushing sine's pitch over the other's",
    ),
    number(
        "feedback",
        |p, x| p.feedback = x,
        "how rough the pushing sine is",
    ),
    number(
        "index",
        |p, x| p.index.1 = x,
        "how far it is pushed, mouth open",
    ),
    number("breath", |p, x| p.noise = x, "the hiss in it"),
    number(
        "bright",
        |p, x| p.cutoff.1 = x,
        "where it is cut, mouth open (Hz)",
    ),
    number(
        "ring",
        |p, x| p.resonance = x,
        "how it rings where it is cut",
    ),
    number(
        "vowel",
        |p, x| p.formants.0 = vowel(x),
        "said shut: 0 oo 1 oh 2 ah 3 eh 4 ee",
    ),
    number(
        "into",
        |p, x| p.formants.1 = vowel(x),
        "said open: 0 oo 1 oh 2 ah 3 eh 4 ee",
    ),
    number("talk", |p, x| p.talk = x, "how loud the open mouth says it"),
    number("grit", |p, x| p.drive = x, "how hard it is driven"),
    number("torn", |p, x| p.fold = x, "0 pressed, 1 folded over"),
    number(
        "chest",
        |p, x| p.body = x,
        "what is left clean under the drive",
    ),
    number(
        "top",
        |p, x| p.after.1 = x,
        "where all of it is cut, mouth open (Hz)",
    ),
    number("nose", |p, x| p.after_q = x, "how it rings there"),
    number(
        "swell",
        |p, x| p.open = x,
        "how much louder an open mouth is",
    ),
    number("sub", |p, x| p.sub = x, "the sine under it"),
    number(
        "warmth",
        |p, x| p.warmth = x,
        "how far the sub is heard on small speakers",
    ),
];

/// A player of the model, far from the others: its patch, and what it brings of
/// its own to a song, each number drawn from here to there.
pub struct Character {
    pub preset: WobblePreset,
    pub brings: &'static [(&'static str, f32, f32)],
}

impl WobblePreset {
    /// It with its number called `word` at `x` (no such number: none).
    pub fn with(mut self, word: &str, x: f32) -> Option<WobblePreset> {
        let number = NUMBERS.iter().find(|n| n.word == word)?;
        (number.set)(&mut self.patch, x);
        Some(self)
    }
}

impl Character {
    /// What it brings to one song, each number `draw`n 0..1 along its range.
    pub fn drawn(&self, mut draw: impl FnMut() -> f32) -> Vec<(&'static str, f32)> {
        let along =
            |&(word, from, to): &(&'static str, f32, f32)| (word, from + (to - from) * draw());
        self.brings.iter().map(along).collect()
    }
}

const SAWS: Patch = Patch {
    throat: 0.0,
    talk: 0.0,
    ..Patch::WOBBLE
};
const SINES: Patch = Patch {
    blend: 1.0,
    throat: 0.0,
    talk: 0.0,
    fold: 0.0,
    noise: 0.0,
    after_q: 0.8,
    ..Patch::GROWL
};

/// Twelve players of the one model.
pub const CHARACTERS: &[Character] = &[
    Character {
        preset: WobblePreset {
            name: "yoi bass",
            says: "a throat that says yoi: from oh to ee as it opens",
            patch: Patch {
                blend: 0.5,
                index: (0.4, 3.2),
                cutoff: (220.0, 5_000.0),
                throat: 0.8,
                talk: 1.0,
                formants: ((460.0, 860.0), (300.0, 2_250.0)),
                drive: 3.0,
                fold: 0.2,
                body: 0.3,
                after: (320.0, 5_200.0),
                after_q: 1.0,
                open: 0.8,
                ..Patch::GROWL
            },
        },
        brings: &[
            ("vowel", 0.4, 1.4),
            ("into", 3.3, 4.0),
            ("blend", 0.2, 0.7),
            ("index", 2.2, 4.0),
            ("torn", 0.0, 0.4),
        ],
    },
    Character {
        preset: WobblePreset {
            name: "yai bass",
            says: "a nasal throat that says yai: from ee to ah",
            patch: Patch {
                blend: 0.9,
                ratio: 2.0,
                feedback: 0.5,
                index: (1.2, 3.0),
                cutoff: (1_400.0, 4_600.0),
                throat: 1.0,
                talk: 1.0,
                formants: ((300.0, 2_250.0), (760.0, 1_240.0)),
                drive: 2.4,
                fold: 0.1,
                body: 0.1,
                after: (2_400.0, 4_200.0),
                after_q: 0.9,
                open: 0.5,
                ..Patch::GROWL
            },
        },
        brings: &[
            ("vowel", 3.2, 4.0),
            ("into", 1.6, 2.4),
            ("index", 2.0, 4.0),
            ("feedback", 0.2, 0.9),
            ("grit", 1.8, 3.6),
        ],
    },
    Character {
        preset: WobblePreset {
            name: "metal bass",
            says: "struck sheet metal: partials far apart, clanging as it opens",
            patch: Patch {
                ratio: 3.5,
                feedback: 0.15,
                index: (0.5, 3.6),
                cutoff: (400.0, 5_600.0),
                drive: 2.0,
                fold: 0.1,
                body: 0.15,
                after: (420.0, 5_400.0),
                unison: 8.0,
                open: 0.7,
                ..SINES
            },
        },
        brings: &[
            ("index", 2.4, 4.6),
            ("feedback", 0.0, 0.5),
            ("unison", 4.0, 14.0),
            ("torn", 0.0, 0.3),
            ("nose", 0.7, 1.6),
        ],
    },
    Character {
        preset: WobblePreset {
            name: "hollow bass",
            says: "a hollow square, wood and air, ringing where it is cut",
            patch: Patch {
                ratio: 2.0,
                feedback: 0.0,
                index: (0.3, 1.5),
                cutoff: (200.0, 3_000.0),
                resonance: 2.4,
                drive: 1.4,
                body: 0.1,
                after: (220.0, 2_800.0),
                after_q: 1.6,
                unison: 5.0,
                open: 0.9,
                ..SINES
            },
        },
        brings: &[
            ("index", 1.1, 2.0),
            ("ring", 1.2, 4.0),
            ("nose", 0.9, 2.4),
            ("top", 1_800.0, 3_600.0),
            ("unison", 2.0, 10.0),
        ],
    },
    Character {
        preset: WobblePreset {
            name: "wide reese",
            says: "low saws far out of tune with each other, slow and wide",
            patch: Patch {
                octave: 0.0,
                detune: 30.0,
                unison: 36.0,
                cutoff: (320.0, 1_500.0),
                resonance: 0.9,
                drive: 2.6,
                body: 0.6,
                after: (380.0, 2_400.0),
                after_q: 0.7,
                open: 0.3,
                sub: 0.45,
                ..SAWS
            },
        },
        brings: &[
            ("detune", 18.0, 42.0),
            ("unison", 20.0, 46.0),
            ("bright", 900.0, 2_200.0),
            ("grit", 1.8, 4.0),
            ("chest", 0.4, 0.9),
        ],
    },
    Character {
        preset: WobblePreset {
            name: "torn bass",
            says: "torn cloth: noise and folds, hardly a note left over the sub",
            patch: Patch {
                blend: 0.9,
                feedback: 2.0,
                index: (2.0, 6.0),
                noise: 0.08,
                cutoff: (300.0, 5_000.0),
                throat: 0.1,
                talk: 0.1,
                drive: 7.0,
                fold: 1.0,
                body: 0.25,
                after: (300.0, 4_600.0),
                after_q: 1.0,
                open: 0.6,
                ..Patch::GROWL
            },
        },
        brings: &[
            ("feedback", 1.6, 2.4),
            ("index", 4.0, 7.0),
            ("grit", 5.0, 10.0),
            ("breath", 0.02, 0.15),
            ("top", 3_400.0, 5_400.0),
        ],
    },
    Character {
        preset: WobblePreset {
            name: "bell bass",
            says: "a low bell under water-clear tines, round and clean",
            patch: Patch {
                ratio: 7.0,
                feedback: 0.0,
                index: (0.15, 1.1),
                cutoff: (900.0, 5_000.0),
                drive: 1.1,
                body: 0.8,
                after: (900.0, 4_800.0),
                after_q: 0.7,
                unison: 9.0,
                open: 0.3,
                sub: 0.85,
                ..SINES
            },
        },
        brings: &[
            ("index", 0.7, 1.6),
            ("unison", 4.0, 16.0),
            ("chest", 0.5, 1.1),
            ("top", 3_200.0, 5_600.0),
        ],
    },
    Character {
        preset: WobblePreset {
            name: "pluck bass",
            says: "one dry saw, snapped shut by a filter that whistles low",
            patch: Patch {
                detune: 3.0,
                unison: 3.0,
                noise: 0.0,
                cutoff: (90.0, 2_400.0),
                resonance: 5.0,
                drive: 1.5,
                body: 0.9,
                after: (110.0, 2_800.0),
                after_q: 0.9,
                open: 1.4,
                ..SAWS
            },
        },
        brings: &[
            ("ring", 3.0, 7.0),
            ("bright", 1_500.0, 3_200.0),
            ("chest", 0.6, 1.2),
            ("grit", 1.2, 2.6),
            ("detune", 0.0, 7.0),
        ],
    },
    Character {
        preset: WobblePreset {
            name: "drowned bass",
            says: "heard through deep water: dark, slow, bubbling",
            patch: Patch {
                blend: 0.25,
                detune: 20.0,
                unison: 30.0,
                index: (0.0, 2.0),
                cutoff: (120.0, 900.0),
                resonance: 3.6,
                throat: 0.4,
                talk: 0.4,
                formants: ((310.0, 720.0), (460.0, 860.0)),
                drive: 2.0,
                body: 0.5,
                after: (130.0, 800.0),
                after_q: 2.4,
                open: 0.8,
                ..Patch::WOBBLE
            },
        },
        brings: &[
            ("ring", 2.0, 5.0),
            ("nose", 1.6, 3.2),
            ("top", 550.0, 1_100.0),
            ("detune", 10.0, 30.0),
            ("into", 0.6, 1.8),
        ],
    },
    Character {
        preset: WobblePreset {
            name: "radio bass",
            says: "a broken radio: no chest, all crackle and voice, a sub beside it",
            patch: Patch {
                blend: 0.7,
                ratio: 1.5,
                feedback: 1.3,
                index: (1.0, 4.0),
                noise: 0.25,
                cutoff: (900.0, 3_200.0),
                resonance: 2.2,
                throat: 0.4,
                talk: 0.7,
                formants: ((760.0, 1_240.0), (520.0, 1_800.0)),
                drive: 6.0,
                fold: 0.7,
                body: 0.0,
                after: (1_100.0, 3_000.0),
                after_q: 1.5,
                unison: 3.0,
                open: 0.5,
                sub: 0.8,
                floor: 450.0,
                ..Patch::GROWL
            },
        },
        brings: &[
            ("breath", 0.1, 0.4),
            ("feedback", 0.9, 1.7),
            ("index", 2.5, 5.0),
            ("nose", 1.0, 2.2),
            ("into", 1.6, 3.4),
        ],
    },
    Character {
        preset: WobblePreset {
            name: "grinder bass",
            says: "a gearbox: a voice an octave down grinding inside it",
            patch: Patch {
                blend: 1.0,
                ratio: 0.5,
                feedback: 0.8,
                index: (1.0, 4.4),
                cutoff: (240.0, 3_600.0),
                throat: 0.0,
                talk: 0.0,
                drive: 4.0,
                fold: 0.55,
                body: 0.6,
                after: (260.0, 3_200.0),
                after_q: 1.3,
                open: 0.7,
                ..Patch::GROWL
            },
        },
        brings: &[
            ("index", 3.0, 6.0),
            ("feedback", 0.4, 1.2),
            ("torn", 0.3, 0.8),
            ("top", 2_200.0, 4_200.0),
            ("chest", 0.3, 0.9),
        ],
    },
    Character {
        preset: WobblePreset {
            name: "horn bass",
            says: "a low brass section blowing one note, opening to ah",
            patch: Patch {
                blend: 0.0,
                detune: 9.0,
                unison: 12.0,
                cutoff: (380.0, 3_400.0),
                resonance: 0.7,
                throat: 0.5,
                talk: 0.5,
                formants: ((460.0, 860.0), (760.0, 1_240.0)),
                drive: 1.6,
                body: 0.4,
                after: (420.0, 3_400.0),
                after_q: 0.7,
                open: 0.6,
                ..Patch::WOBBLE
            },
        },
        brings: &[
            ("detune", 5.0, 16.0),
            ("into", 1.4, 2.4),
            ("bright", 2_200.0, 4_200.0),
            ("talk", 0.2, 0.9),
            ("grit", 1.2, 2.6),
        ],
    },
];

/// A note of a wobble: a pitch (MIDI) and how its mouth moves over it (its
/// gesture). The gesture is writing, as the note is: a dry song keeps it.
/// A mouth a dry song is to hold shut is a shut gesture with its movement
/// bound to `MOUTH`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wub {
    pub pitch: f32,
    pub mouth: Mouth,
}

impl Wub {
    /// A note at `pitch` whose mouth is shut but for what drives it.
    pub fn at(pitch: f32) -> Wub {
        Wub {
            pitch,
            mouth: Mouth::Shut,
        }
    }

    /// The same note, its mouth moving as `mouth` says.
    pub fn mouth(self, mouth: Mouth) -> Wub {
        Wub { mouth, ..self }
    }
}

/// A wobble node: a preset of the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wobble {
    pub preset: WobblePreset,
}

impl Wobble {
    pub fn new(preset: WobblePreset) -> Wobble {
        Wobble { preset }
    }

    pub fn named(name: &str) -> Option<Wobble> {
        WobblePreset::named(name).map(|p| Wobble::new(*p))
    }
}

/// Frames a let-go note takes to fall silent, at the highest rate a song is
/// made at.
const TAIL: u32 = 12_000;

crate::song::kind!(Wobble {
    hit: Wub,
    ports: {
        MOUTH: Ratio = Release(-1.0, 1.0, 0.0) [Timbre],
        PITCH: Semitones = Release(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Release(-60.0, 12.0, 0.0) [Gain],
        DRIVE: Db = Block(-24.0, 24.0, 0.0) [Drive],
        FOLD: Ratio = Block(-1.0, 1.0, 0.0) [Drive],
        THROAT: Ratio = Block(-1.0, 1.0, 0.0) [Timbre],
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: TAIL,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |w, prep| WobbleNode::new(w, prep),
    // (The pitches the model plays: one it cannot is refused, never played
    // at another.)
    playable: |w| w.pitch.is_finite() && (Patch::RANGE.0..=Patch::RANGE.1).contains(&w.pitch),
});

struct WobbleNode {
    wobble: dsp::Wobble,
    made: Patch,
    /// The note it plays, until its `Off` or a note takes over; and the note
    /// let go that still sounds.
    owner: Option<Occurrence>,
    released: Option<Released>,
    shaped: [f32; 3],
    out: Outs<2>,
}

/// A note let go that still sounds: for each of its values (mouth, pitch,
/// gain), whether it follows what is bound to the port, else the value it
/// held at its `Off`.
#[derive(Clone, Copy)]
struct Released {
    follows: [bool; 3],
    held: [f32; 3],
}

/// Note `occ`'s mouth, pitch and gain at frame `i`.
fn own(cx: &Run<'_>, occ: Occurrence, i: usize) -> [f32; 3] {
    [
        cx.note_value(occ, Wobble::MOUTH).at(i),
        cx.note_value(occ, Wobble::PITCH).at(i),
        cx.note_value(occ, Wobble::GAIN).at(i),
    ]
}

/// What is bound to the per-note ports for every note, at frame `i`.
fn bound(cx: &Run<'_>, i: usize) -> [f32; 3] {
    [
        cx.value(Wobble::MOUTH).at(i),
        cx.value(Wobble::PITCH).at(i),
        cx.value(Wobble::GAIN).at(i),
    ]
}

/// The voice played with a note's mouth, pitch and gain (dB).
fn play(wobble: &mut dsp::Wobble, [mouth, pitch, db]: [f32; 3]) {
    wobble.express(mouth, pitch, gain(db));
}

impl WobbleNode {
    fn new(w: &Wobble, prep: Prepare) -> WobbleNode {
        WobbleNode {
            wobble: dsp::Wobble::new(prep.rate as f32, w.preset.patch),
            made: w.preset.patch,
            owner: None,
            released: None,
            shaped: [0.0; 3],
            out: Outs::new(),
        }
    }
}

impl Node for WobbleNode {
    fn reset(&mut self) {
        self.wobble.reset();
        (self.owner, self.released) = (None, None);
        self.shaped = [0.0; 3];
        let m = self.made;
        self.wobble.shape(m.drive, m.fold, m.throat);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let shaped = [
            cx.value(Wobble::DRIVE).at(0),
            cx.value(Wobble::FOLD).at(0),
            cx.value(Wobble::THROAT).at(0),
        ];
        if shaped.map(f32::to_bits) != self.shaped.map(f32::to_bits) {
            self.shaped = shaped;
            let [drive, fold, throat] = shaped;
            let m = self.made;
            self.wobble
                .shape(m.drive * gain(drive), m.fold + fold, m.throat + throat);
        }
        let WobbleNode {
            wobble,
            owner,
            released,
            out,
            ..
        } = self;
        steps(cx, |step| match step {
            Step::Frames(a, b) => {
                for i in a..b {
                    // (The note held, else the note let go while it sounds:
                    // each value as it follows.)
                    match (*owner, *released) {
                        (Some(occ), _) => play(wobble, own(cx, occ, i)),
                        (None, Some(r)) if wobble.sounds() => {
                            let now = bound(cx, i);
                            let mut v = r.held;
                            for ((v, f), n) in v.iter_mut().zip(r.follows).zip(now) {
                                if f {
                                    *v = n;
                                }
                            }
                            play(wobble, v);
                        }
                        _ => {}
                    }
                    let (l, r) = wobble.run_stereo();
                    out.put(0, i, l);
                    out.put(1, i, r);
                }
            }
            Step::Event(e) => match e.what {
                What::On {
                    hit,
                    velocity,
                    span,
                    elapsed,
                } => {
                    if let Some(w) = cx.hit::<Wub>(hit) {
                        // (Taking over a sounding voice: what drives the
                        // mouth changes, crossfaded.)
                        if wobble.sounds() {
                            wobble.handoff();
                        }
                        let span = if span == 0 { u64::MAX / 4 } else { span };
                        wobble.start(w.mouth, dsp::hz(w.pitch), velocity, span, elapsed);
                        *owner = Some(e.occ);
                        *released = None;
                    }
                }
                What::Off => {
                    if *owner == Some(e.occ) {
                        // (Its values on this frame, and which of them came
                        // from what is bound, not from the note itself:
                        // those it keeps following.)
                        let held = own(cx, e.occ, e.at as usize);
                        let follows = [
                            !cx.note_overrides(e.occ, Wobble::MOUTH),
                            !cx.note_overrides(e.occ, Wobble::PITCH),
                            !cx.note_overrides(e.occ, Wobble::GAIN),
                        ];
                        play(wobble, held);
                        wobble.let_go();
                        *owner = None;
                        *released = Some(Released { follows, held });
                    }
                }
                What::Onset { .. } => {}
            },
        });
        self.out.send(cx);
        if self.owner.is_none() && self.wobble.quiet() {
            self.released = None;
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
