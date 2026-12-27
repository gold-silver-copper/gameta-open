//! The bowed strings as a node: four strings over a bridge on a wood body
//! ([`dsp::cello::Cello`]) in every size, under a player who has read the whole
//! line before the first note ([`dsp::cello::Cellist`]): which finger on which
//! string, how fast each stroke is drawn, where the arm leans ahead. All of
//! that is planned when the node is made; playing and [`Node::reset`] allocate
//! nothing.
//!
//! So a line is written ([`CellistPart`]), not struck note by note: the node's
//! one note only says how far into the line the song is ([`play`]).
//!
//! **Outputs:** one stereo pair (the body's two microphones).

use super::sounds::Draw;
use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL, Tilt};
use super::{Outs, gain};
use crate::instruments::Kind as Role;
use crate::song::{
    Activity, Beat, Class, Db, Node, NodeRef, Note, Ratio, Run, Seconds, Shape, SongBuilder, What,
};
use dsp::cello::{Ask, Cellist as DspCellist, Lies, STRINGS, Size, Turns};
use dsp::{Resampler, Restore};
use std::sync::Arc;

/// Internal oversampling factor for sharp Helmholtz string corners.
const OVER: usize = 2;

/// A bowed-string row: name, role, description, and physical [`Size`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CelloPreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub size: &'static Size,
    /// Nominal microphone gain bringing physical body output to line level.
    pub gain: f32,
}

pub const VIOLIN: CelloPreset = CelloPreset {
    name: "violin",
    kind: Role::Lead,
    says: "the highest bowed string: it sings, vibrato on held notes",
    size: &Size::VIOLIN,
    gain: 85.0,
};
pub const VIOLA: CelloPreset = CelloPreset {
    name: "viola",
    kind: Role::Lead,
    says: "a bigger violin a fifth lower: warm, dark, a little nasal",
    size: &Size::VIOLA,
    gain: 37.0,
};
pub const CELLO: CelloPreset = CelloPreset {
    name: "cello",
    kind: Role::Lead,
    says: "a big bowed string held between the knees: warm and low",
    size: &Size::CELLO,
    gain: 23.8,
};
pub const BASS: CelloPreset = CelloPreset {
    name: "double bass",
    kind: Role::Bass,
    says: "the largest bowed string: deep, and slow to speak",
    size: &Size::BASS,
    gain: 24.0,
};

/// The violin as a fiddler plays it ([`Size::FIDDLE`]).
pub const FIDDLE: CelloPreset = CelloPreset {
    name: "fiddle",
    says: "a folk violin: bright, no vibrato, scooping up into notes",
    size: &Size::FIDDLE,
    ..VIOLIN
};
/// Low cellos and basses bowed together over the fingerboard, for chords: a
/// player a line ([`CellistPart`]).
pub const BOWED_LOW: CelloPreset = CelloPreset {
    name: "bowed low",
    kind: Role::Pad,
    says: "dark sul-tasto low cellos and basses: deep, warm, no rosin bite",
    size: &Size::LOW,
    gain: 73.0,
};

pub const PRESETS: &[CelloPreset] = &[VIOLIN, VIOLA, CELLO, BASS, FIDDLE];

impl CelloPreset {
    /// Playable MIDI compass derived from the size's open strings and
    /// fingerboard reach.
    pub fn range(&self) -> (f32, f32) {
        let lo = self.size.midi(0);
        let hi = self.size.midi(STRINGS - 1) + f32::from(self.size.player.up);
        (lo, hi)
    }

    /// Where a song's part is put: its lowest and highest note (MIDI). It is
    /// played an octave lower rather than over it, though the instrument
    /// reaches further ([`CelloPreset::range`]).
    pub fn sings(&self) -> (f32, f32) {
        let lo = self.size.midi(0);
        (
            lo,
            self.size.midi(STRINGS - 1) + f32::from(self.size.player.sings),
        )
    }
}

/// Six instruments each of them could be. (Which way a box turns the sound is
/// each size's own: what makes one dark is its strings and its bridge.)
const KINDS: &[Draw] = &[Draw::Of(&[
    (
        "old and dark",
        &[
            ("box", 0.35, 0.5),
            ("age", 0.5, 0.9),
            ("bridge", -0.6, -0.3),
        ],
    ),
    (
        "small and bright",
        &[
            ("box", -0.5, -0.35),
            ("age", -0.3, 0.0),
            ("bridge", 0.4, 0.8),
        ],
    ),
    (
        "big and open",
        &[("box", 0.25, 0.4), ("age", -0.3, 0.0), ("bridge", 0.5, 0.8)],
    ),
    (
        "small and worn",
        &[
            ("box", -0.4, -0.25),
            ("age", 0.6, 1.0),
            ("bridge", -0.3, 0.0),
        ],
    ),
    (
        "glassy",
        &[
            ("box", -0.12, 0.0),
            ("bow-place", 0.3, 0.6),
            ("bridge", 0.3, 0.6),
            ("wood", 0.6, 1.2),
        ],
    ),
    (
        "veiled",
        &[
            ("box", 0.05, 0.18),
            ("bow-place", -0.5, -0.3),
            ("bridge", -1.0, -0.7),
            ("wood", -1.2, -0.6),
        ],
    ),
])];
/// The same of the low ones: under a low bow, new strings let go twice a period.
const LOW_KINDS: &[Draw] = &[Draw::Of(&[
    (
        "old and dark",
        &[
            ("box", 0.35, 0.5),
            ("age", 0.5, 0.9),
            ("bridge", -0.6, -0.3),
        ],
    ),
    (
        "small and bright",
        &[
            ("box", -0.5, -0.35),
            ("age", -0.1, 0.0),
            ("bridge", 0.4, 0.8),
        ],
    ),
    (
        "big and open",
        &[("box", 0.25, 0.4), ("age", -0.1, 0.0), ("bridge", 0.5, 0.8)],
    ),
    (
        "small and worn",
        &[
            ("box", -0.4, -0.25),
            ("age", 0.6, 1.0),
            ("bridge", -0.3, 0.0),
        ],
    ),
    (
        "glassy",
        &[
            ("box", -0.12, 0.0),
            ("bow-place", 0.3, 0.6),
            ("bridge", 0.3, 0.6),
            ("wood", 0.6, 1.2),
        ],
    ),
    (
        "veiled",
        &[
            ("box", 0.05, 0.18),
            ("bow-place", -0.5, -0.3),
            ("bridge", -1.0, -0.7),
            ("wood", -1.2, -0.6),
        ],
    ),
])];

pub const SOUNDS: super::sounds::Sounds = &[
    ("violin", KINDS),
    ("viola", KINDS),
    ("cello", KINDS),
    ("fiddle", KINDS),
    ("double bass", LOW_KINDS),
    ("bowed low", LOW_KINDS),
];

/// A line for one bowed instrument, planned when its node is made.
#[derive(Clone, Debug, PartialEq)]
pub struct CellistPart {
    pub preset: CelloPreset,
    pub asks: Arc<[Ask]>,
    pub seed: u32,
    /// What is turned while it is played, known before it is planned.
    pub turns: Turns,
}

impl CellistPart {
    pub fn new(preset: CelloPreset, asks: impl Into<Arc<[Ask]>>) -> CellistPart {
        CellistPart {
            preset,
            asks: asks.into(),
            seed: 0xCE11_0001,
            turns: Turns::default(),
        }
    }

    pub fn seed(mut self, seed: u32) -> CellistPart {
        self.seed = seed;
        self
    }
}

/// `line` played by one player of `preset`: each note where it starts, how long
/// it is (beats) and what is asked of it (its own times are filled in, by the
/// song's tempo there); and where the bow is drawn from when on ("bow-place").
pub fn play(
    s: &mut SongBuilder,
    preset: CelloPreset,
    seed: u32,
    mut line: Vec<(Beat, Beat, Ask)>,
    places: &[(Beat, f32)],
) -> NodeRef<CellistPart> {
    line.sort_by_key(|n| n.0);
    let rate = f64::from(s.map().rate());
    let secs = |b: Beat| s.map().frame(b).map_or(0.0, |f| f.0 as f64 / rate);
    let ends: Vec<Beat> = line
        .iter()
        .map(|n| n.0.checked_add(n.1).unwrap_or(n.0))
        .collect();
    let asks: Vec<Ask> = (line.iter().zip(&ends))
        .map(|((at, _, ask), end)| Ask {
            at: secs(*at),
            len: secs(*end) - secs(*at),
            ..*ask
        })
        .collect();
    let mut part = CellistPart::new(preset, asks).seed(seed);
    // (Held from each to the next, and moved within a tenth of a second.)
    for (at, place) in places {
        let was = part.turns.place.last().map_or(*place, |p| p.1);
        part.turns
            .place
            .extend([(secs(*at) - 0.1, was), (secs(*at), *place)]);
    }
    let node = s.add(part);
    if let Some(end) = ends.into_iter().max() {
        s.note(node, Note::new(Beat::ZERO, end, ()));
    }
    node
}

/// How loud a note struck at `velocity` (0..1) is asked for ([`Ask::loud`]).
pub fn loud(velocity: f32) -> f32 {
    20.0 * (0.25 + 0.75 * velocity.clamp(0.05, 1.0)).log10()
}

crate::song::kind!(CellistPart {
    hit: (),
    ports: {
        GAIN: Db = Block(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bright",
    },
    planned: {
        "bow-force": Ratio = (0.4, 2.2, 1.0): "how hard the bow leans on the string once the stroke has begun, which is always firm: 1 is the player's own",
        "bow-place": Ratio = (-1.0, 1.0, 0.0): "where it is drawn: -1 over the fingerboard, 1 by the bridge",
        "vibrato": Ratio = (0.0, 4.0, 1.0),
        "mute": Ratio = (0.0, 1.0, 0.0),
        "vibrato-speed": Ratio = (0.5, 1.6, 1.0),
        "unsteady": Ratio = (0.0, 4.0, 1.0),
        "attack": Ratio = (-1.0, 1.0, 0.0),
        "age": Ratio = (-1.0, 1.0, 0.0): "the strings: -1 new and bright, 1 old and dull",
        "box": Ratio = (-0.5, 0.5, 0.0): "the body: -0.5 half an octave smaller, 0.5 as much larger",
        "bridge": Ratio = (-1.0, 1.0, 0.0): "-1 soft and veiled, 1 hard and bright",
        "wood": Ratio = (-1.3, 1.3, 0.0): "-1.3 dry, 1.3 ringing long",
        "slide": Seconds = (0.0, 2.0, 0.0),
        "string": Ratio = (-1.0, 3.0, -1.0) own 0.0 "the player chooses":
            "the string a note is fingered on, 0 the lowest",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: 8 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |p, prep| CellistNode::new(p, prep.rate as f32),
    playable: |_| true,
});

/// Runtime audio node stepping a pre-planned [`dsp::cello::Cellist`] at its
/// size's oversampling ([`Size::over`]: 2× or none) with zero audio-thread
/// allocations.
pub struct CellistNode {
    preset_gain: f32,
    /// Whether it is run at twice the rate.
    over: bool,
    rate: f64,
    cellist: DspCellist,
    made: DspCellist,
    down: [Resampler<OVER>; 2],
    tilt: Tilt,
    tilt_made: Tilt,
    silent: u32,
    settled: bool,
    out: Outs<2>,
}

impl CellistNode {
    /// The player who has read `part`.
    pub fn new(part: &CellistPart, rate: f32) -> CellistNode {
        let CellistPart {
            preset,
            asks,
            seed,
            turns,
        } = part;
        let over_rate = rate * if preset.size.over > 1 { OVER } else { 1 } as f32;
        let Size { ear, .. } = preset.size;
        let cellist = DspCellist::planned(preset.size, over_rate, *seed, asks, ear, turns);
        let tilt = Tilt::new(rate, 1_500.0);
        CellistNode {
            preset_gain: preset.gain,
            over: preset.size.over > 1,
            rate: f64::from(rate),
            made: cellist.clone(),
            cellist,
            down: [Resampler::new(), Resampler::new()],
            tilt_made: tilt,
            tilt,
            silent: 0,
            settled: true,
            out: Outs::new(),
        }
    }

    /// Planned string/finger/position choices for each note in `asks`.
    pub fn lies(&self) -> &[Lies] {
        self.cellist.lies()
    }

    /// End time of the last planned note in seconds.
    pub fn ends(&self) -> f64 {
        self.cellist.ends()
    }
}

/// A part is one note over all of it: its `On` says how far into the piece
/// it is taken up (a song begun, a seek, a loop's turn).
impl Node for CellistNode {
    fn reset(&mut self) {
        self.cellist.restore(&self.made);
        for d in &mut self.down {
            d.clear();
        }
        self.tilt = self.tilt_made;
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let level = gain(cx.value(CellistPart::GAIN).at(0));
        let timbre = cx.value(CellistPart::TIMBRE).at(0);
        self.tilt.set(timbre);

        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                if let What::On { elapsed, .. } = e.what {
                    self.reset();
                    self.cellist.take_up(elapsed as f64 / self.rate);
                    self.settled = self.cellist.lies().is_empty();
                }
            }
            let [l, r] = if self.settled {
                [0.0, 0.0]
            } else {
                let heard = if self.over {
                    for heard in self.cellist.run_pair() {
                        self.down[0].push(heard[0]);
                        self.down[1].push(heard[1]);
                    }
                    [self.down[0].down(), self.down[1].down()]
                } else {
                    self.cellist.run()
                };
                let g = self.preset_gain * level;
                self.tilt.run(heard.map(|x| x * g))
            };
            if !self.settled {
                let quiet =
                    l.abs() < SETTLE_LEVEL && r.abs() < SETTLE_LEVEL && self.cellist.quiet();
                self.silent = if quiet {
                    self.silent.saturating_add(1)
                } else {
                    0
                };
                if self.silent >= SETTLE_FRAMES {
                    self.settled = true;
                }
            }
            self.out.put(0, i, l);
            self.out.put(1, i, r);
        }
        self.out.send(cx);
        if self.settled {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
