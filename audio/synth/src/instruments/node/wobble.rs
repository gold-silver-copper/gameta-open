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
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Semitones, Shape, Value, What,
};
use dsp::wobble::{Mouth, Patch};
use dsp::{Anew, Restore as _};
use std::f32::consts::FRAC_PI_2;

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
    level: 0.5,
    ..Patch::WOBBLE
};
const SINES: Patch = Patch {
    blend: 1.0,
    noise: 0.0,
    resonance: 0.8,
    after_q: 0.8,
    ..SAWS
};

/// Fourteen players of the one model, far from each other: each a preset of its
/// own, and what [`Wobble::VOICE`] makes of any other. All are smooth as they
/// are; `fold`, `rough` and `throat` bring the edge.
pub static CHARACTERS: [WobblePreset; 14] = [
    WobblePreset {
        name: "yoi bass",
        says: "a thin throat that says yoi as it opens",
        patch: Patch {
            blend: 0.2,
            index: (0.2, 1.5),
            cutoff: (300.0, 4_500.0),
            throat: 0.5,
            talk: 0.8,
            formants: ((460.0, 860.0), (290.0, 2_250.0)),
            drive: 2.0,
            body: 0.0,
            after: (500.0, 4_400.0),
            after_q: 0.9,
            open: 0.6,
            floor: 220.0,
            makeup: 5.19,
            ..SAWS
        },
    },
    WobblePreset {
        name: "talking bass",
        says: "a deep chest and a soft mouth that says wah",
        patch: Patch {
            detune: 9.0,
            cutoff: (220.0, 3_800.0),
            resonance: 1.2,
            throat: 0.6,
            talk: 0.9,
            formants: ((310.0, 700.0), (780.0, 1_240.0)),
            drive: 2.2,
            body: 0.3,
            after: (280.0, 4_200.0),
            after_q: 1.0,
            open: 0.6,
            makeup: 4.52,
            ..SAWS
        },
    },
    WobblePreset {
        name: "metallic bass",
        says: "sheet metal far off: partials wide apart, no warmth",
        patch: Patch {
            ratio: 3.5,
            feedback: 0.25,
            index: (0.6, 3.2),
            cutoff: (700.0, 6_000.0),
            drive: 1.6,
            body: 0.0,
            after: (900.0, 5_600.0),
            unison: 8.0,
            open: 0.6,
            sub: 0.9,
            floor: 160.0,
            makeup: 3.42,
            ..SINES
        },
    },
    WobblePreset {
        name: "hollow bass",
        says: "a hollow square of wood and air that rings as it opens",
        patch: Patch {
            ratio: 2.0,
            feedback: 0.0,
            index: (0.4, 1.3),
            cutoff: (320.0, 3_400.0),
            resonance: 4.0,
            drive: 1.3,
            body: 0.0,
            after: (360.0, 3_600.0),
            after_q: 2.2,
            unison: 2.0,
            open: 0.8,
            sub: 0.95,
            makeup: 3.50,
            ..SINES
        },
    },
    WobblePreset {
        name: "wide reese",
        says: "low saws far out of tune with each other, slow and wide",
        patch: Patch {
            octave: 0.0,
            detune: 38.0,
            unison: 48.0,
            cutoff: (600.0, 3_600.0),
            resonance: 0.9,
            drive: 2.6,
            body: 0.15,
            after: (800.0, 4_800.0),
            after_q: 0.7,
            open: 0.3,
            sub: 0.7,
            floor: 140.0,
            makeup: 9.12,
            ..SAWS
        },
    },
    WobblePreset {
        name: "torn bass",
        says: "torn cloth behind a door: driven hard, then shut in",
        patch: Patch {
            blend: 0.5,
            detune: 34.0,
            unison: 40.0,
            feedback: 1.8,
            index: (2.2, 5.0),
            noise: 0.06,
            cutoff: (650.0, 5_000.0),
            resonance: 1.0,
            drive: 10.0,
            body: 0.0,
            after: (460.0, 2_900.0),
            after_q: 1.4,
            open: 0.5,
            sub: 1.1,
            floor: 220.0,
            makeup: 3.63,
            ..SAWS
        },
    },
    WobblePreset {
        name: "bell bass",
        says: "a low bell over a clear sine, round and clean",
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
            makeup: 5.44,
            ..SINES
        },
    },
    WobblePreset {
        name: "pluck bass",
        says: "one dry saw snapped shut by a filter that rings low",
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
            sub: 1.15,
            makeup: 3.73,
            ..SAWS
        },
    },
    WobblePreset {
        name: "underwater bass",
        says: "heard through deep water: dark, slow, round",
        patch: Patch {
            detune: 20.0,
            unison: 30.0,
            cutoff: (80.0, 700.0),
            resonance: 2.6,
            drive: 1.8,
            body: 0.2,
            after: (80.0, 420.0),
            after_q: 2.2,
            open: 0.8,
            sub: 1.3,
            octave: 0.0,
            warmth: 0.3,
            makeup: 3.80,
            ..SAWS
        },
    },
    WobblePreset {
        name: "broken radio",
        says: "a small broken speaker, and a sub that never went through it",
        patch: Patch {
            blend: 0.5,
            ratio: 1.5,
            feedback: 1.0,
            index: (1.0, 3.0),
            noise: 0.16,
            cutoff: (900.0, 3_000.0),
            resonance: 1.4,
            throat: 0.2,
            talk: 0.3,
            formants: ((780.0, 1_240.0), (520.0, 1_800.0)),
            drive: 5.0,
            body: 0.0,
            after: (1_000.0, 1_900.0),
            after_q: 1.6,
            unison: 3.0,
            open: 0.4,
            sub: 1.0,
            floor: 450.0,
            makeup: 3.67,
            ..SAWS
        },
    },
    WobblePreset {
        name: "grinder bass",
        says: "a gearbox turning over: a voice below the note in it",
        patch: Patch {
            octave: 0.0,
            ratio: 0.5,
            feedback: 1.1,
            index: (3.0, 9.0),
            cutoff: (500.0, 5_000.0),
            drive: 7.0,
            body: 0.25,
            after: (700.0, 4_400.0),
            after_q: 0.8,
            open: 0.4,
            sub: 0.9,
            makeup: 6.84,
            ..SINES
        },
    },
    WobblePreset {
        name: "horn bass",
        says: "a low brass section blowing one note, opening to ah",
        patch: Patch {
            detune: 9.0,
            unison: 12.0,
            cutoff: (420.0, 4_600.0),
            resonance: 0.7,
            throat: 0.5,
            talk: 0.5,
            formants: ((460.0, 860.0), (780.0, 1_240.0)),
            drive: 1.6,
            body: 0.2,
            after: (460.0, 5_000.0),
            after_q: 0.7,
            open: 0.5,
            floor: 170.0,
            makeup: 6.84,
            ..SAWS
        },
    },
    WobblePreset {
        name: "plain bass",
        says: "a sine and a little of what lies over it",
        patch: Patch {
            ratio: 1.0,
            feedback: 0.0,
            index: (0.1, 1.1),
            cutoff: (400.0, 2_600.0),
            drive: 1.0,
            body: 1.0,
            after: (500.0, 2_400.0),
            unison: 4.0,
            open: 0.3,
            sub: 1.0,
            warmth: 0.45,
            makeup: 3.75,
            ..SINES
        },
    },
    WobblePreset {
        name: "bright bass",
        says: "open saws two octaves up over a clean sine",
        patch: Patch {
            octave: 2.0,
            detune: 10.0,
            unison: 22.0,
            cutoff: (900.0, 6_500.0),
            resonance: 1.0,
            drive: 1.2,
            body: 0.0,
            after: (1_300.0, 6_500.0),
            after_q: 0.8,
            open: 0.5,
            sub: 0.5,
            floor: 200.0,
            makeup: 7.59,
            ..SAWS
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
        VOICE: Ratio = Block(0.0, 14.0, 0.0) [Timbre, Choice]
            as "voice": "whose sound it has: 0 its own, 1 to 14 yoi, talking, metallic, hollow, reese, torn, bell, pluck, underwater, radio, grinder, horn, plain, bright",
        ROUGH: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "rough": "how far its sine is pushed about: -1 smooth, 0 its own, 1 rough",
        VOWEL: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "mouth-size": "how big the mouth is that says it: -1 large and dark, 0 its own, 1 small",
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

/// Which of them says whose voice it is, and how long one takes to be another (s).
const WHOSE: usize = 2;
const CHANGES: f32 = 0.02;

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
    // (Saws alone have no sine to push about: some of one comes in with it.)
    let (blend, index) = match p.blend {
        0.0 => (0.45 * rough.max(0.0), (0.6, 3.0)),
        own => (own, p.index),
    };
    Patch {
        blend,
        drive: (p.drive * gain(db)).clamp(0.0, 16.0),
        fold: (p.fold + fold).clamp(0.0, 1.0),
        throat: (p.throat + throat).clamp(0.0, 1.0),
        index: (index.0 * rough.exp2(), index.1 * rough.exp2()),
        feedback: p.feedback * rough.exp2(),
        formants: ((a * said, b * said), (c * said, d * said)),
        resonance: (p.resonance * ring).clamp(0.5, 9.0),
        after_q: (p.after_q * ring).clamp(0.5, 4.0),
        cutoff: (p.cutoff.0, p.cutoff.1 * top),
        after: (p.after.0, (p.after.1 * top).min(p.after.1.max(6_500.0))),
        detune: p.detune * spread,
        unison: p.unison * spread,
        body: (p.body + chest).max(0.0),
        noise: (p.noise + 0.6 * breath).max(0.0),
        // (As loud whatever is turned, near enough.)
        makeup: p.makeup * gain(-3.0 * bite - 0.28 * db - chest),
        ..p
    }
}

struct WobbleNode {
    wobble: dsp::Wobble,
    made: Patch,
    /// What it was before its `VOICE` was another, for so many frames of `over` still:
    /// there is nothing between two voices, so one goes as the other comes.
    before: dsp::Wobble,
    left: u32,
    over: u32,
    /// The note it plays, until its `Off` or a note takes over; and the note
    /// let go that still sounds.
    owner: Option<Occurrence>,
    released: Option<Released>,
    /// Its ports as last read ([`UNTURNED`]).
    said: (f32, [f32; 10]),
    /// What its gain comes to.
    level: Anew,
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

/// Note `occ`'s mouth, pitch and gain.
fn own<'a>(cx: &Run<'a>, occ: Occurrence) -> [Value<'a>; 3] {
    [
        cx.note_value(occ, Wobble::MOUTH),
        cx.note_value(occ, Wobble::PITCH),
        cx.note_value(occ, Wobble::GAIN),
    ]
}

/// What is bound to the per-note ports for every note.
fn bound<'a>(cx: &Run<'a>) -> [Value<'a>; 3] {
    [
        cx.value(Wobble::MOUTH),
        cx.value(Wobble::PITCH),
        cx.value(Wobble::GAIN),
    ]
}

/// The voice played with a note's mouth, pitch and gain (dB).
fn play(wobble: &mut dsp::Wobble, level: &mut Anew, [mouth, pitch, db]: [f32; 3]) {
    wobble.express(mouth, pitch, level.of(db, gain));
}

impl WobbleNode {
    fn new(w: &Wobble, prep: Prepare) -> WobbleNode {
        WobbleNode {
            wobble: dsp::Wobble::new(prep.rate as f32, w.preset.patch),
            made: w.preset.patch,
            before: dsp::Wobble::new(prep.rate as f32, w.preset.patch),
            left: 0,
            over: ((CHANGES * prep.rate as f32) as u32).max(1),
            owner: None,
            released: None,
            said: UNTURNED,
            level: Anew::default(),
            out: Outs::new(),
        }
    }
}

impl Node for WobbleNode {
    fn reset(&mut self) {
        self.wobble.reset();
        (self.owner, self.released) = (None, None);
        self.left = 0;
        self.said = UNTURNED;
        self.wobble.set(self.made);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let said = (
            cx.value(Wobble::DRIVE).at(0),
            TURNS.map(|port| cx.value(port).at(0)),
        );
        if said != self.said {
            // (What plays is another at once, as every voice brushed past on the way there,
            // or its oscillators would run on otherwise than they do: only what it was
            // before the first of them goes slowly.)
            let another = said.1[WHOSE].round() != self.said.1[WHOSE].round();
            if another && self.left == 0 && self.wobble.sounds() {
                self.before.restore(&self.wobble);
                self.left = self.over;
            }
            self.said = said;
            self.wobble.set(turned(self.made, said));
        }
        let over = self.over as f32;
        let WobbleNode {
            wobble,
            before,
            left,
            owner,
            released,
            level,
            out,
            ..
        } = self;
        steps(cx, |step| match step {
            Step::Frames(a, b) => {
                // (No note comes or goes between two events: what drives it is
                // looked up once for these frames.)
                let drives = match *owner {
                    Some(occ) => own(cx, occ),
                    None => bound(cx),
                };
                for i in a..b {
                    let now = drives.map(|v| v.at(i));
                    // (The note held, else the note let go while it sounds:
                    // each value as it follows.)
                    let values = match (*owner, *released) {
                        (Some(_), _) => Some(now),
                        (None, Some(r)) if wobble.sounds() => {
                            let mut v = r.held;
                            for ((v, f), n) in v.iter_mut().zip(r.follows).zip(now) {
                                if f {
                                    *v = n;
                                }
                            }
                            Some(v)
                        }
                        _ => None,
                    };
                    if let Some(v) = values {
                        play(wobble, level, v);
                    }
                    let (l, r) = if *left == 0 {
                        wobble.run_stereo()
                    } else {
                        // (As loud all the way: the two are as unlike as two players,
                        // but for their sub, of which they play one together.)
                        let (goes, comes) = (FRAC_PI_2 * *left as f32 / over).sin_cos();
                        if let Some(v) = values {
                            play(before, level, v);
                        }
                        before.share(goes);
                        wobble.share(comes);
                        *left -= 1;
                        let (was, is) = (before.run_stereo(), wobble.run_stereo());
                        if *left == 0 {
                            wobble.share(1.0);
                        }
                        (goes * was.0 + comes * is.0, goes * was.1 + comes * is.1)
                    };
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
                        before.let_go();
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
                        let held = own(cx, e.occ).map(|v| v.at(e.at as usize));
                        let follows = [
                            !cx.note_overrides(e.occ, Wobble::MOUTH),
                            !cx.note_overrides(e.occ, Wobble::PITCH),
                            !cx.note_overrides(e.occ, Wobble::GAIN),
                        ];
                        play(wobble, level, held);
                        before.let_go();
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
            (self.released, self.left) = (None, 0);
            self.wobble.share(1.0);
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
