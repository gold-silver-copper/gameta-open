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

use super::sounds::Draw;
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

/// What is drawn of a wobble that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[
    (
        "smooth growl",
        &[
            Draw::Word("drive", -5.0, 6.0),
            Draw::Word("fold", 0.0, 0.45),
            Draw::Word("throat", 0.0, 0.7),
        ],
    ),
    (
        "smooth wobble",
        &[
            Draw::Word("drive", -5.0, 5.0),
            Draw::Word("fold", 0.0, 0.3),
            Draw::Word("throat", 0.0, 0.5),
        ],
    ),
    (
        "deep bass",
        &[
            Draw::Word("drive", -4.0, 4.0),
            Draw::Word("throat", 0.0, 0.35),
        ],
    ),
];

crate::song::kind!(Wobble {
    hit: Wub,
    ports: {
        MOUTH: Ratio = Release(-1.0, 1.0, 0.0) [Timbre],
        PITCH: Semitones = Release(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Release(-60.0, 12.0, 0.0) [Gain],
        DRIVE: Db = Block(-24.0, 24.0, 0.0) [Drive] as "drive",
        FOLD: Ratio = Block(-1.0, 1.0, 0.0) [Drive]
            as "fold": "how far its loudest is folded back on itself, from its own: metal the more of it",
        THROAT: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "throat": "how much of a vowel is in it, from its own",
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
