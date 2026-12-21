//! The growl bass as a node: dsp's growl ([`dsp::growl`]), a talking tone
//! over a sub that nothing moves.
//!
//! **Hit:** a [`Growled`]: a pitch.
//!
//! **Ownership:** one player, one note at a time. A note struck while
//! another sounds takes over: the pitch moves there at once and the level
//! carries on. A note is held until its `Off`.
//!
//! **Ports:** per note `MOUTH` (0 shut .. 1 open: where its two resonances
//! and the notch between them stand), `PITCH` (semitones) and `GAIN` (dB).
//! A source bound to one of them drives it for every note with no curve of
//! its own on it; a note let go follows what is bound.
//!
//! **Outputs:** one stereo pair, the same on both sides.

use dsp::growl::Patch;
use song::{Activity, Class, Db, Node, Occurrence, Prepare, Ratio, Run, Semitones, Shape, What};

use super::{Outs, Step, gain, steps};

/// A growl's preset: its name and the model's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrowlPreset {
    pub name: &'static str,
    pub says: &'static str,
    pub patch: Patch,
}

/// (Not in a catalogue yet: it is for the dubstep etude until that is
/// approved.)
pub const YOI: GrowlPreset = GrowlPreset {
    name: "yoi bass",
    says: "a driven tone through a mouth that moves from oo to ah, over a clean sub",
    patch: dsp::growl::YOI,
};

/// The same growl with no sub under it: for a bus the sub must not go
/// through (a compressor), beside [`YOI_SUB`] on the same notes.
pub const YOI_TOP: GrowlPreset = GrowlPreset {
    name: "yoi bass, no sub",
    says: "the yoi bass's talking tone alone, cut off under 130 Hz",
    patch: Patch {
        sub: 0.0,
        ..dsp::growl::YOI
    },
};

/// The yoi bass's sub alone: a sine on the note.
pub const YOI_SUB: GrowlPreset = GrowlPreset {
    name: "yoi bass, sub",
    says: "the yoi bass's sub alone: a clean sine on the note",
    patch: Patch {
        level: 0.0,
        ..dsp::growl::YOI
    },
};

/// The rasp ([`dsp::growl::RASP`]) with no sub under it.
pub const RASP_TOP: GrowlPreset = GrowlPreset {
    name: "rasp bass, no sub",
    says: "a harsher talking tone, hollow, its mouth from eh to ee; cut off under 130 Hz",
    patch: Patch {
        sub: 0.0,
        ..dsp::growl::RASP
    },
};

/// A note of a growl: a pitch (MIDI).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Growled {
    pub pitch: f32,
}

impl Growled {
    pub const fn at(pitch: f32) -> Growled {
        Growled { pitch }
    }
}

/// A growl node: a preset of the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Growl {
    pub preset: GrowlPreset,
}

impl Growl {
    pub fn new(preset: GrowlPreset) -> Growl {
        Growl { preset }
    }
}

/// Frames a let-go note takes to fall silent, at the highest rate a song
/// is made at.
const TAIL: u32 = 12_000;

song::kind!(Growl {
    hit: Growled,
    ports: {
        MOUTH: Ratio = Release(0.0, 1.0, 0.0) [Timbre],
        PITCH: Semitones = Release(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Release(-60.0, 12.0, 0.0) [Gain],
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: TAIL,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |g, prep| GrowlNode::new(g, prep),
    playable: |g| g.pitch.is_finite() && (12.0..=72.0).contains(&g.pitch),
});

struct GrowlNode {
    growl: dsp::growl::Growl,
    /// The note it plays, until its `Off` or a note takes over, and its
    /// written pitch.
    owner: Option<Occurrence>,
    pitch: f32,
    out: Outs<2>,
}

impl GrowlNode {
    fn new(g: &Growl, prep: Prepare) -> GrowlNode {
        GrowlNode {
            growl: dsp::growl::Growl::new(prep.rate as f32, g.preset.patch),
            owner: None,
            pitch: 36.0,
            out: Outs::new(),
        }
    }
}

impl Node for GrowlNode {
    fn reset(&mut self) {
        self.growl.reset();
        self.owner = None;
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let GrowlNode {
            growl,
            owner,
            pitch,
            out,
        } = self;
        steps(cx, |step| match step {
            Step::Frames(a, b) => {
                for i in a..b {
                    let [mouth, bend, db] = match *owner {
                        Some(occ) => [
                            cx.note_value(occ, Growl::MOUTH).at(i),
                            cx.note_value(occ, Growl::PITCH).at(i),
                            cx.note_value(occ, Growl::GAIN).at(i),
                        ],
                        None => [
                            cx.value(Growl::MOUTH).at(i),
                            cx.value(Growl::PITCH).at(i),
                            cx.value(Growl::GAIN).at(i),
                        ],
                    };
                    growl.mouth(mouth);
                    growl.tune(dsp::hz(*pitch + bend));
                    growl.level(gain(db));
                    let y = growl.run();
                    out.put(0, i, y);
                    out.put(1, i, y);
                }
            }
            Step::Event(e) => match e.what {
                What::On { hit, velocity, .. } => {
                    if let Some(g) = cx.hit::<Growled>(hit) {
                        *pitch = g.pitch;
                        growl.note(dsp::hz(g.pitch), velocity);
                        *owner = Some(e.occ);
                    }
                }
                What::Off => {
                    if *owner == Some(e.occ) {
                        growl.off();
                        *owner = None;
                    }
                }
                What::Onset { .. } => {}
            },
        });
        self.out.send(cx);
        if self.owner.is_none() && self.growl.done() {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
