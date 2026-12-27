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
//! `VOICE` (whose sound it has: its preset's, or one of [`CHARACTERS`]), and
//! what is turned on that: `DRIVE` (dB), `FOLD` and `THROAT` (added), `ROUGH`,
//! `VOWEL`, `BITE`, `BRIGHT`, `SPREAD`, `CHEST` and `BREATH`. They may change
//! while it sounds: it sounds on.
//!
//! **Outputs:** one stereo pair (mono under its width corner).

use crate::song::{
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Semitones, Shape, What,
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

/// Twelve players of the one model, far from each other: each a preset of its
/// own, and what [`Wobble::VOICE`] makes of any other.
pub static CHARACTERS: [WobblePreset; 12] = [
    WobblePreset {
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
    WobblePreset {
        name: "talking bass",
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
    WobblePreset {
        name: "metallic bass",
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
    WobblePreset {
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
    WobblePreset {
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
    WobblePreset {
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
    WobblePreset {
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
    WobblePreset {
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
    WobblePreset {
        name: "underwater bass",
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
    WobblePreset {
        name: "broken radio",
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
    WobblePreset {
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
    WobblePreset {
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
        DRIVE: Db = Block(-24.0, 24.0, 0.0) [Drive] as "drive",
        FOLD: Ratio = Block(-1.0, 1.0, 0.0) [Drive]
            as "fold": "how far it is torn: -1 only pressed, 0 its own, 1 folded over itself",
        THROAT: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "throat": "how loud its throat speaks: -1 not at all, 0 its own, 1 most",
        VOICE: Ratio = Block(0.0, 12.0, 0.0) [Timbre]
            as "voice": "whose sound it has: 0 its own, 1 to 12 yoi, talking, metallic, hollow, reese, torn, bell, pluck, underwater, radio, grinder, horn",
        ROUGH: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "rough": "how far its sine is pushed about: -1 smooth, 0 its own, 1 rough",
        VOWEL: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "vowel": "how big the mouth is that says it: -1 large and dark, 0 its own, 1 small",
        BITE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bite",
        BRIGHT: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bright",
        SPREAD: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "spread",
        CHEST: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "chest": "how much of it is left clean under what breaks it: -1 none, 0 its own, 1 most",
        BREATH: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "hiss": "the hiss in it: -1 none, 0 its own, 1 as much as a radio's",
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

/// What the node's ports turn, the drive aside.
const TURNS: [Port<Wobble, Ratio>; 10] = [
    Wobble::FOLD,
    Wobble::THROAT,
    Wobble::VOICE,
    Wobble::ROUGH,
    Wobble::VOWEL,
    Wobble::BITE,
    Wobble::BRIGHT,
    Wobble::SPREAD,
    Wobble::CHEST,
    Wobble::BREATH,
];

/// The drive's port and [`TURNS`]', untouched.
const UNTURNED: (f32, [f32; 10]) = (0.0, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

/// `own` (or the character asked for) turned as the ports say.
fn turned(own: Patch, (db, turns): (f32, [f32; 10])) -> Patch {
    let [
        fold,
        throat,
        voice,
        rough,
        vowel,
        bite,
        bright,
        spread,
        chest,
        breath,
    ] = turns;
    let who = (voice.round() as usize).checked_sub(1);
    let p = who.and_then(|k| CHARACTERS.get(k)).map_or(own, |c| c.patch);
    let said = (0.5 * vowel).exp2();
    let (top, ring) = ((1.2 * bright).exp2(), (1.2 * bite).exp2());
    let ((a, b), (c, d)) = p.formants;
    Patch {
        drive: (p.drive * gain(db)).clamp(0.0, 16.0),
        fold: (p.fold + fold).clamp(0.0, 1.0),
        throat: (p.throat + throat).clamp(0.0, 1.0),
        index: (p.index.0 * rough.exp2(), p.index.1 * rough.exp2()),
        feedback: p.feedback * rough.exp2(),
        formants: ((a * said, b * said), (c * said, d * said)),
        resonance: (p.resonance * ring).clamp(0.5, 9.0),
        after_q: (p.after_q * ring).clamp(0.5, 4.0),
        cutoff: (p.cutoff.0, p.cutoff.1 * top),
        after: (p.after.0, (p.after.1 * top).min(p.after.1.max(6_500.0))),
        detune: p.detune * spread,
        unison: p.unison * spread,
        body: (p.body + chest).max(0.0),
        noise: (p.noise + 0.3 * breath).max(0.0),
        ..p
    }
}

struct WobbleNode {
    wobble: dsp::Wobble,
    made: Patch,
    /// The note it plays, until its `Off` or a note takes over; and the note
    /// let go that still sounds.
    owner: Option<Occurrence>,
    released: Option<Released>,
    /// Its ports as last read ([`UNTURNED`]).
    said: (f32, [f32; 10]),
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
            said: UNTURNED,
            out: Outs::new(),
        }
    }
}

impl Node for WobbleNode {
    fn reset(&mut self) {
        self.wobble.reset();
        (self.owner, self.released) = (None, None);
        self.said = UNTURNED;
        self.wobble.set(self.made);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let said = (
            cx.value(Wobble::DRIVE).at(0),
            TURNS.map(|port| cx.value(port).at(0)),
        );
        if said != self.said {
            self.said = said;
            self.wobble.set(turned(self.made, said));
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
