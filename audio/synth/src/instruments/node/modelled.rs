//! The modelled instruments ([`crate::instruments::modelled`]) as nodes, on the parts
//! shape: a stroke is one or more parts (a patch each: a membrane's modes,
//! a string, a filtered noise, a tone, a plate), each started on a voice
//! of the node's pool after its own delay. A drum's strokes damp what they
//! should (a closed hat the open one, a kick the kick before it, a tom the
//! same tom), a cymbal is one plate however often it is struck, and a kit
//! is printed through its glue (room, compressor, tape).
//!
//! - [`Modelled`]: the pitched ones (the tumbao bass, the sitar, the
//!   tanpura, the synths, the timpani), hit by a [`Sounded`]: a pitch and
//!   one of the instrument's strokes.
//! - [`ModelKit`]: the drums and kits (the hand drums, the Ewe and samba
//!   drums, the machine's pieces, "drum kit" and its other kits, the
//!   kettles), hit by a [`Piece`]: one of its pieces, tuned.
//!
//! **Ownership:** each part's voice is the note's (its occurrence): its
//! `Off` lets its voices go (a held instrument's die away; a struck one's
//! ring on) and ends its roll. A new stroke takes the quietest voice; one
//! still held by a note is a steal, counted. A one-at-a-time instrument
//! (the basses, the leads, the sitar) takes every voice over (the rule).
//!
//! **One order a frame:** its `Off`s, then a roll's stroke that is due,
//! then its `On`s.
//!
//! **Ports:** per note `GAIN` (dB) and `TIMBRE` (a tilt); a pitched one's
//! `PITCH` (semitones, as the note is struck: these are struck and plucked
//! bodies, a note's pitch is set as it starts); a kit's per group level
//! (dB) and tuning (semitones, from the next stroke).
//! A struck synth (the acid, the stab, the reese...) is turned besides, from its
//! next note: what it is made of, its filter, how that opens and shuts, its
//! spread, vibrato, attack and release.
//!
//! **Outputs:** one stereo pair (a kit's drums and cymbals where they
//! stand).

use super::trims::PieceTrims;
use super::voices::Tilt;
use super::{Listed, Outs};
use crate::instruments::Model;
use crate::instruments::modelled::{self, Choke, Drums, Glued, Strike as _};
use crate::instruments::synth::{Tone, Voice as Sounding, Wave};
use crate::song::{
    Activity, Class, Db, HitRef, Node, Occurrence, Port, Prepare, Ratio, Run, Semitones, Shape,
    What,
};
use dsp::Restore as _;
use seed::Rng;

/// A note of a pitched modelled instrument: a MIDI pitch, played with one
/// of its strokes ([`Model::stroke_word`]: 0 is its plain note).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sounded {
    pub pitch: f32,
    pub stroke: u8,
}

/// A stroke of a modelled drum or kit: one of its pieces
/// ([`ModelKit::pieces`]), tuned by `tune` semitones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub piece: u8,
    pub tune: f32,
}

/// The pitched modelled instruments that are rows of [`Modelled`].
pub const PITCHED: [Model; 10] = [
    Model::Bass,
    Model::Tanpura,
    Model::Sitar,
    Model::Acid,
    Model::Stab,
    Model::Sub,
    Model::Pad,
    Model::Reese,
    Model::Lead,
    Model::Timpani,
];

/// A pitched modelled instrument, its noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Modelled {
    pub model: Model,
    pub seed: u32,
}

impl Modelled {
    pub fn new(model: Model) -> Modelled {
        Modelled {
            model,
            seed: 0x30DE,
        }
    }

    /// Its row's name (the list's: "tumbao bass", "struck sitar"...).
    pub fn name(&self) -> &'static str {
        name_of(self.model)
    }
}

/// A modelled row's name: the list's, where a rack voice once had the
/// model's own.
pub fn name_of(model: Model) -> &'static str {
    match model {
        Model::Bass => "tumbao bass",
        Model::Sitar => "struck sitar",
        Model::Tabla => "struck tabla",
        Model::Darbuka => "struck darbuka",
        Model::Tanpura => "struck tanpura",
        Model::Sub => "struck sub",
        Model::Reese => "struck reese",
        Model::Acid => "struck acid",
        Model::Pad => "struck pad",
        m => m.name(),
    }
}

/// How a struck synth is turned from its own sound, from its next note on: what
/// its ports say, in their order from `CORE`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Dials([f32; 10]);

impl Dials {
    const OWN: Dials = Dials([0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 1.0, 0.0]);

    /// `t` so turned (a sound with no tone in it: as it is).
    fn turn(self, mut t: Tone) -> Tone {
        if t.amp <= 0.0 || self == Dials::OWN {
            return t;
        }
        let Dials(
            [
                core,
                top,
                bite,
                opens,
                shuts,
                spread,
                vibrato,
                onset,
                release,
                _,
            ],
        ) = self;
        let own = t.wave;
        t.wave = match core.round() {
            // (A sub is a sine, and stays one.)
            _ if own == Wave::Sine => own,
            x if x >= 3.0 => Wave::Sine,
            x if x >= 2.0 => Wave::Square,
            x if x >= 1.0 => Wave::Saw,
            _ => own,
        };
        // (Each wave about as loud as the one it stands for.)
        let loud = |w: Wave| match w {
            Wave::Saw => 1.0,
            Wave::Square => 1.7,
            Wave::Sine => 1.2,
        };
        t.amp *= loud(own) / loud(t.wave);
        if t.wave == Wave::Sine && own != Wave::Sine {
            // (A filter that rings lifts what has overtones, and a sine not.)
            t.amp *= (t.q / 1.4).max(1.0).powf(0.25);
        }
        t.cut *= (1.5 * top).exp2();
        t.q = (t.q * (1.5 * bite).exp2()).clamp(0.5, 12.0);
        t.fenv = match opens {
            // (Shut by so many octaves at the stroke, however far it opens by itself; a
            // filter that stands still has no stroke to be shut at.)
            x if x < 0.0 && t.fenv != 1.0 => (3.5 * x).exp2(),
            x => 1.0 + (t.fenv - 1.0) * x,
        };
        t.fdecay *= shuts;
        t.detune *= spread;
        t.vib *= vibrato;
        t.attack *= if onset < 0.0 {
            -4.0 * onset
        } else {
            -2.0 * onset
        }
        .exp2();
        t.release *= release;
        t
    }
}

/// Whether `model` is a synth that is struck: a tone of an oscillator or two
/// through a filter, which [`Dials`] turn.
fn toned(model: Model) -> bool {
    use Model::{Acid, Lead, Pad, Reese, Stab, Sub};
    matches!(model, Acid | Lead | Pad | Reese | Stab | Sub)
}

/// Timpani: D2 to D4 (four kettles); every other pitched model plays any
/// pitch.
fn range(model: Model) -> (f32, f32) {
    match model {
        Model::Timpani => (38.0, 62.0),
        _ => (0.0, 127.0),
    }
}

/// What is drawn of a struck synth that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[
    (
        "struck reese",
        &[
            super::sounds::Draw::Of(&[
                ("its own", &[("bright", -0.40, 0.00), ("opens", 0.70, 1.20)]),
                (
                    "hollow",
                    &[
                        ("core", 2.00, 2.00),
                        ("bright", -0.40, -0.10),
                        ("spread", 0.30, 0.70),
                    ],
                ),
                (
                    "a pair of sines",
                    &[("core", 3.00, 3.00), ("spread", 0.50, 1.20)],
                ),
                (
                    "biting",
                    &[
                        ("bite", 0.90, 1.00),
                        ("bright", -0.40, -0.10),
                        ("opens", 2.40, 3.00),
                        ("shuts", 0.50, 0.80),
                    ],
                ),
                (
                    "opening slowly",
                    &[
                        ("opens", -0.80, -0.70),
                        ("shuts", 0.30, 0.45),
                        ("bright", 0.60, 0.80),
                        ("bite", 0.10, 0.40),
                    ],
                ),
                (
                    "shut in",
                    &[
                        ("bright", -1.00, -0.80),
                        ("opens", 0.20, 0.60),
                        ("bite", -0.40, 0.00),
                    ],
                ),
                (
                    "wide apart",
                    &[
                        ("spread", 1.60, 2.00),
                        ("bright", 0.30, 0.60),
                        ("bite", -0.60, -0.20),
                    ],
                ),
            ]),
            super::sounds::Draw::Word("attack", -0.30, 0.40),
        ],
    ),
    (
        "struck acid",
        &[
            super::sounds::Draw::Of(&[
                ("its own", &[("opens", 0.80, 1.10), ("bite", -0.20, 0.10)]),
                (
                    "hollow",
                    &[
                        ("core", 2.00, 2.00),
                        ("opens", 0.60, 1.00),
                        ("bite", -0.30, 0.10),
                    ],
                ),
                (
                    "wide open",
                    &[
                        ("opens", 1.40, 1.80),
                        ("shuts", 3.00, 5.00),
                        ("bite", -0.90, -0.60),
                        ("bright", -0.45, -0.25),
                    ],
                ),
                (
                    "hardly opening",
                    &[("opens", 0.10, 0.40), ("bright", -0.20, 0.20)],
                ),
                (
                    "snapping",
                    &[
                        ("opens", 1.40, 2.00),
                        ("shuts", 0.30, 0.60),
                        ("bite", 0.10, 0.35),
                    ],
                ),
                (
                    "soft",
                    &[
                        ("core", 3.00, 3.00),
                        ("opens", 0.60, 1.00),
                        ("bright", 0.60, 0.90),
                    ],
                ),
            ]),
            super::sounds::Draw::Word("release", 1.00, 3.00),
        ],
    ),
    (
        "stab",
        &[
            super::sounds::Draw::Of(&[
                (
                    "its own",
                    &[("bright", -0.30, 0.10), ("release", 1.30, 2.00)],
                ),
                (
                    "hollow",
                    &[
                        ("core", 2.00, 2.00),
                        ("bright", -0.40, 0.00),
                        ("release", 1.20, 2.00),
                    ],
                ),
                (
                    "wide",
                    &[
                        ("spread", 1.60, 2.00),
                        ("bright", 0.60, 1.00),
                        ("bite", -1.00, -0.70),
                        ("release", 1.30, 2.00),
                    ],
                ),
                (
                    "behind a door",
                    &[("bright", -0.90, -0.70), ("release", 1.50, 2.50)],
                ),
                (
                    "sharp",
                    &[
                        ("bite", 0.80, 1.00),
                        ("opens", 1.40, 1.90),
                        ("shuts", 0.50, 0.80),
                        ("bright", -0.30, 0.00),
                        ("release", 1.20, 1.80),
                    ],
                ),
                (
                    "a long one",
                    &[
                        ("release", 3.00, 5.00),
                        ("shuts", 5.00, 8.00),
                        ("opens", 2.00, 3.00),
                        ("bite", 0.40, 0.70),
                        ("bright", -0.90, -0.60),
                    ],
                ),
            ]),
            super::sounds::Draw::Word("attack", -0.50, -0.20),
            super::sounds::Draw::Word("pressed", 0.50, 0.80),
        ],
    ),
    (
        "synth lead",
        &[
            super::sounds::Draw::Of(&[
                (
                    "its own",
                    &[("bright", -0.40, 0.00), ("vibrato", 0.60, 1.10)],
                ),
                (
                    "of saws",
                    &[
                        ("core", 1.00, 1.00),
                        ("bright", -0.60, -0.20),
                        ("vibrato", 0.50, 1.00),
                    ],
                ),
                (
                    "a whistled one",
                    &[("core", 3.00, 3.00), ("vibrato", 0.50, 1.20)],
                ),
                (
                    "still",
                    &[
                        ("vibrato", 0.00, 0.20),
                        ("bright", -0.70, -0.50),
                        ("bite", -1.00, -0.70),
                    ],
                ),
                (
                    "nasal",
                    &[
                        ("bite", 0.60, 0.80),
                        ("bright", -1.00, -0.85),
                        ("opens", 1.00, 1.30),
                        ("vibrato", 0.40, 1.00),
                    ],
                ),
                (
                    "sobbing",
                    &[
                        ("vibrato", 1.40, 2.00),
                        ("bright", -0.30, 0.00),
                        ("opens", 0.10, 0.40),
                    ],
                ),
                (
                    "far off",
                    &[
                        ("bright", -1.00, -0.85),
                        ("vibrato", 0.60, 1.20),
                        ("opens", 0.00, 0.30),
                    ],
                ),
            ]),
            super::sounds::Draw::Word("attack", -0.50, 0.20),
            super::sounds::Draw::Word("release", 1.00, 3.00),
        ],
    ),
];

crate::song::kind!(Modelled {
    hit: Sounded,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
        CORE: Ratio = Block(0.0, 3.0, 0.0) [Timbre]
            as "core": "what it is made of: 0 its own, 1 saws, 2 hollow squares, 3 sines",
        TOP: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bright",
        BITE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bite",
        // (Under 0 the other way: a stroke begins shut, and opens.)
        OPENS: Ratio = Block(-0.8, 4.0, 1.0) [Timbre] as "opens",
        SHUTS: Ratio = Block(0.25, 8.0, 1.0) [Timbre]
            as "shuts": "how long its top takes to shut again, times its own",
        SPREAD: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "spread",
        VIBRATO: Ratio = Block(0.0, 4.0, 1.0) [Vibrato] as "vibrato",
        ONSET: Ratio = Block(-1.0, 1.0, 0.0) [Attack] as "attack",
        RELEASE: Ratio = Block(0.25, 8.0, 1.0) [Decay] as "release",
        PRESSED: Ratio = Block(0.0, 1.0, 0.0) [Drive]
            as "pressed": "how far its peaks are held down, all its notes together: 0 not at all, 1 nearly flat",
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A tanpura's string, a timpani's boom.)
        tail: 12 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |m, prep| Parts::new(m.model, None, (m.seed, PieceTrims::NONE), prep),
    playable: |h| h.pitch.is_finite() && (0.0..=127.0).contains(&h.pitch),
    plays: |m, h| {
        let (lo, hi) = range(m.model);
        usize::from(h.stroke) < m.model.stroke_count().max(1) && (lo..=hi).contains(&h.pitch)
    },
});

/// A modelled drum or kit: its model and, for a kit, the drums it has
/// (none: "drum kit"'s own), by the name the list gives it; its noise from
/// `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelKit {
    pub model: Model,
    pub drums: Option<Drums>,
    pub name: &'static str,
    pub says: &'static str,
    pub seed: u32,
    /// Each piece's own level and tuning ([`ModelKit::trim`]).
    pub trims: PieceTrims,
}

/// The kits that are "drum kit" with other drums: their names, their
/// drums and what they are.
pub const KITS: [(&str, &str); 3] = [
    (
        "deep kit",
        "bigger drums tuned down: a booming kick, dark long cymbals",
    ),
    (
        "snap kit",
        "small tight drums: clicky kick, cracking snare, fast cymbals",
    ),
    (
        "break kit",
        "tight dry funk break: bright snare crack, short kick, ride",
    ),
];

impl ModelKit {
    /// The modelled drum `model` (unpitched) as it is listed.
    pub fn new(model: Model) -> ModelKit {
        ModelKit {
            model,
            drums: None,
            name: name_of(model),
            says: model.says(),
            seed: 0xD7_0E,
            trims: PieceTrims::NONE,
        }
    }

    /// The same kit with its piece `piece` at `db` and tuned `semitones`;
    /// refused for a piece it has not.
    pub fn trim(self, piece: &str, db: f32, semitones: f32) -> Result<ModelKit, String> {
        let at = (self.pieces().iter().position(|p| *p == piece))
            .ok_or_else(|| format!("the {} has no \"{piece}\"", self.name))?;
        Ok(ModelKit {
            trims: self.trims.set(at, piece, db, semitones)?,
            ..self
        })
    }

    /// Every row: each unpitched model, then "drum kit"'s other kits.
    pub fn all() -> Vec<ModelKit> {
        let models = Model::ALL
            .iter()
            .filter(|m| !m.pitched())
            .map(|m| ModelKit::new(*m));
        let kits = KITS
            .iter()
            .zip(Drums::KITS)
            .map(|((name, says), (_, drums))| ModelKit {
                drums: Some(drums),
                name,
                says,
                ..ModelKit::new(Model::Kit)
            });
        models.chain(kits).collect()
    }

    pub fn named(name: &str) -> Option<ModelKit> {
        ModelKit::all().into_iter().find(|k| k.name == name)
    }

    /// Its pieces' names, by [`Piece::piece`]: the model's strokes, and a
    /// kit's marching drums, named toms and brushes after them.
    pub fn pieces(&self) -> Vec<&'static str> {
        let strokes = (0..self.model.stroke_count()).map(|k| self.model.stroke_word(k as u8));
        let extra = (self.model == Model::Kit).then_some(Drums::EXTRA.iter().copied());
        strokes.chain(extra.into_iter().flatten()).collect()
    }

    /// The piece called `name`, untuned.
    pub fn piece(&self, name: &str) -> Option<Piece> {
        let k = self.pieces().iter().position(|p| *p == name)?;
        Some(Piece {
            piece: u8::try_from(k).ok()?,
            tune: 0.0,
        })
    }

    fn count(&self) -> usize {
        self.model.stroke_count()
            + if self.model == Model::Kit {
                Drums::EXTRA.len()
            } else {
                0
            }
    }
}

crate::song::kind!(ModelKit {
    hit: Piece,
    ports: {
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        KICK_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "kick-level",
        SNARE_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "snare-level",
        HATS_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "hats-level",
        TOMS_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "toms-level",
        CYMBALS_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "cymbals-level",
        HANDS_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "clap-level",
        KICK_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "kick-tune",
        SNARE_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "snare-tune",
        HATS_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "hats-tune",
        TOMS_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "toms-tune",
        CYMBALS_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "cymbals-tune",
        HANDS_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "clap-tune",
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A crash, a gong-like kettle, the kit's room.)
        tail: 10 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |k, prep| Parts::new(k.model, k.drums, (k.seed, k.trims), prep),
    playable: |p| p.tune.is_finite() && p.tune.abs() <= 24.0,
    plays: |k, p| usize::from(p.piece) < k.count(),
});

impl Listed for Modelled {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Sounded)> {
        (0..self.model.stroke_count().max(1))
            .map(|k| {
                let stroke = k as u8;
                (self.model.stroke_word(stroke), Sounded { pitch, stroke })
            })
            .collect()
    }

    fn range(&self) -> (f32, f32) {
        range(self.model)
    }

    fn mono(&self) -> bool {
        self.model.choke(0) == Choke::Mono
    }

    fn shape_name(&self) -> &'static str {
        "parts: a stroke's parts on the pool's quietest voices"
    }

    /// What a struck synth has: two oscillators to spread, a filter that opens at
    /// the stroke, a vibrato.
    fn turns(&self, word: &str) -> bool {
        use Model::{Acid, Lead, Pad, Sub};
        match word {
            "" => true,
            "spread" => toned(self.model) && !matches!(self.model, Acid | Sub),
            "vibrato" => matches!(self.model, Lead | Pad),
            // (A chord's saws begin together, and pile up there.)
            "pressed" => self.model == Model::Stab,
            "core" | "opens" | "shuts" => toned(self.model) && self.model != Sub,
            _ => toned(self.model),
        }
    }
}

impl Listed for ModelKit {
    fn hits(&self, _pitch: f32) -> Vec<(&'static str, Piece)> {
        self.pieces()
            .into_iter()
            .enumerate()
            .filter_map(|(k, name)| {
                let piece = u8::try_from(k).ok()?;
                Some((name, Piece { piece, tune: 0.0 }))
            })
            .collect()
    }

    fn range(&self) -> (f32, f32) {
        (60.0, 60.0)
    }

    fn mono(&self) -> bool {
        false
    }

    fn shape_name(&self) -> &'static str {
        match glue(self.model, self.drums) {
            Some(_) => "parts: a stroke's parts on the pool's quietest voices, a kit's glue after",
            None => "parts: a stroke's parts on the pool's quietest voices",
        }
    }
}

/// The groups a kit's levels and tunings move, in port order.
pub const GROUPS: [&str; 6] = ["kick", "snare", "hats", "toms", "cymbals", "hands"];

/// The group of a piece, by its name.
pub fn group(piece: &str) -> usize {
    let has = |w: &str| piece.contains(w);
    if has("kick") || has("boom") || piece == "bass" {
        0
    } else if has("snare")
        || has("ghost")
        || has("clap")
        || has("brush")
        || has("sweep")
        || has("rim")
    {
        1
    } else if has("hat") || has("shake") || has("rattle") {
        2
    } else if has("tom") || has("kettle") || has("war") {
        3
    } else if has("ride") || has("crash") || has("china") || has("bell") {
        4
    } else {
        5
    }
}

/// Frames a chunk is rendered in at most (between events and due roll
/// strokes). Nothing a listener hears depends on where a chunk ends: every
/// note's values are read and applied a frame at a time.
const CHUNK: usize = 128;

/// How far apart a roll's strokes are (s), and how much softer they are
/// struck than the roll's own velocity.
const ROLL_GAP: f32 = 0.060;
const ROLL_SOFT: f32 = 0.45;

/// Voices a roll keeps for its own strokes, taken in turn by the parts each
/// stroke uses: as many as its strokes' damped rings overlap, so a stroke
/// rings out before its voice comes round again (one still sounding when
/// it does is a steal, counted); no other note's voice is ever taken by a
/// roll.
const ROLL_VOICES: usize = 48;

/// How long a held model's tone is written to hold before its `Off`: the
/// gate is the `Off`, so longer than any song.
const HELD_SECONDS: f32 = 1.0e6;

/// A roll under way: its note's, its pitch as written (unbent), how hard,
/// frames until its next stroke, how many it has struck, its group and
/// when it began (for the one taken when every roll is under way).
#[derive(Clone, Copy, Debug)]
struct Roll {
    owner: Occurrence,
    hz: f32,
    vel: f32,
    wait: u32,
    step: u32,
    group: usize,
    since: u64,
    /// Its piece's level (a gain: the kit's trim), and its next voice.
    trim: f32,
    next: usize,
}

/// One voice of a pool: what it sounds, as made, whose it is, and its
/// note's level, tilt, bend (a ratio) and group (kept from its `Off`).
struct Slot {
    voice: Sounding,
    made: Sounding,
    owner: Option<Occurrence>,
    held: bool,
    gain: f32,
    tilt: Tilt,
    push: f32,
    group: usize,
    /// When its note was struck (a count of the node's strikes), and its
    /// piece's own level (a gain: the kit's trim).
    since: u64,
    trim: f32,
}

impl Slot {
    fn new(rate: f32, seed: u32, plates: u32) -> Slot {
        let v = Sounding::new(rate, seed).plates(plates);
        Slot {
            made: v.clone(),
            voice: v,
            owner: None,
            held: false,
            gain: 1.0,
            tilt: Tilt::new(rate, 1_500.0),
            push: 1.0,
            group: 5,
            since: 0,
            trim: 1.0,
        }
    }

    fn reset(&mut self) {
        self.voice.restore(&self.made);
        (self.owner, self.held, self.gain, self.push, self.group) = (None, false, 1.0, 1.0, 5);
        self.trim = 1.0;
        self.tilt = self.tilt.fresh();
    }

    fn take(
        &mut self,
        part: modelled::Part,
        (wait, since): (u32, u64),
        owner: Occurrence,
        choke: u8,
        group: usize,
    ) {
        self.since = since;
        self.trim = 1.0;
        self.voice.start(part.patch, wait, part.gain, choke);
        (self.owner, self.held, self.group) = (Some(owner), true, group);
        (self.gain, self.push) = (1.0, 1.0);
        self.tilt = self.tilt.fresh();
    }
}

/// Where a kind's own per-note ports are: its pitch (a pitched model's),
/// its gain and its timbre.
#[derive(Clone, Copy, Debug)]
struct Own {
    pitch: Option<u16>,
    gain: u16,
    timbre: u16,
}

/// A note's value of port `i` at frame `at`: a port of the parts node, which
/// both its kinds ([`Modelled`], [`ModelKit`]) make, read by its index (its
/// unit does not matter for reading it).
fn note_value(cx: &Run<'_>, occ: Occurrence, i: u16, at: usize) -> f32 {
    cx.note_value(occ, Port::<Parts, Ratio>::new(i)).at(at)
}

/// The node of the parts shape.
pub struct Parts {
    model: Model,
    drums: Option<Drums>,
    /// Whether its notes hold (a pad, a drone, a held synth: gated by their
    /// `Off`), and where its per-note ports are.
    holds: bool,
    own: Own,
    pitched: bool,
    /// The notes the song holds at most (its compiled pool), and the pool:
    /// as many voices as those notes need parts.
    notes: usize,
    slots: Vec<Slot>,
    /// The rolls under way (as many as the song holds notes), and each
    /// one's voices.
    rolls: Vec<Option<Roll>>,
    roll_slots: Vec<Slot>,
    glue: Option<(Glued, Glued)>,
    /// Frames the glue has heard exact silence for (it is hushed at
    /// [`HUSH_AFTER`]).
    unheard: u32,
    rng: Rng,
    rng_made: Rng,
    clock: u64,
    rate: f32,
    levels: [f32; 6],
    tunes: [f32; 6],
    dials: Dials,
    /// How far it is pressed now: on its way to what it is turned to.
    pressed: f32,
    trims: PieceTrims,
    /// The level of the piece being struck (its trim, a gain).
    piece: f32,
    scratch: [f32; 2 * CHUNK],
    pushes: [f32; CHUNK],
    out: Outs<2>,
}

/// Whether `model`'s notes are held until their `Off` (a pad, a drone, the
/// held synths), not let ring.
fn holds(model: Model) -> bool {
    matches!(
        model,
        Model::Pad | Model::Tanpura | Model::Reese | Model::Lead | Model::Sub | Model::Acid
    )
}

/// The most parts a stroke of `model` makes (a strum, a flam, a chord), by
/// striking each of its strokes once, as long as a note can be.
fn most_parts(model: Model, drums: bool) -> usize {
    if drums {
        return 1;
    }
    let mut most = 1;
    let mut rng = Rng::new(1);
    for stroke in 0..model.stroke_count().max(1) {
        let hit = modelled::Hit {
            stroke: stroke as u8,
            vel: 1.0,
            hz: model.base_hz(),
            dur: 10.0,
        };
        let mut count = 0usize;
        model.strike(hit, &[model.base_hz()], &mut rng, &mut |_| count += 1);
        most = most.max(count);
    }
    most.min(MOST_PARTS)
}

/// The glue a kit of `model` with `drums` is heard through, if any (a "drum
/// kit" with none said is the studio's).
fn glue(model: Model, drums: Option<Drums>) -> Option<modelled::Glue> {
    drums
        .or((model == Model::Kit).then_some(Drums::STUDIO))
        .and_then(|d| d.glue)
}

impl Parts {
    pub fn new(
        model: Model,
        drums: Option<Drums>,
        (seed, trims): (u32, PieceTrims),
        prep: Prepare,
    ) -> Parts {
        let rate = dsp::rate(prep.rate as f32);
        let notes = prep.pool.max(1);
        let pitched = model.pitched();
        let kit = drums.is_some() || model == Model::Kit;
        let n = notes * most_parts(model, kit);
        let slots = (0..n as u32)
            .map(|i| Slot::new(rate, seed ^ (i * 977 + 1), seed))
            .collect();
        let rolling = matches!(model, Model::Timpani | Model::Kettles);
        let rolls = if rolling { notes } else { 0 };
        // (A roll's voices are seeded by their place among the rolls': the
        // same roll sounds the same whatever the pool.)
        let roll_slots = (0..(rolls * ROLL_VOICES) as u32)
            .map(|i| Slot::new(rate, seed ^ (0x5EED_0000 + i * 977 + 1), seed))
            .collect();
        let glue = glue(model, drums).map(|g| (Glued::new(rate, g), Glued::new(rate, g)));
        let rng = Rng::new(u64::from(seed));
        let own = if pitched {
            Own {
                pitch: Some(0),
                gain: 1,
                timbre: 2,
            }
        } else {
            Own {
                pitch: None,
                gain: 0,
                timbre: 1,
            }
        };
        Parts {
            model,
            drums,
            holds: holds(model),
            own,
            notes,
            pitched,
            slots,
            rolls: vec![None; rolls],
            roll_slots,
            glue,
            unheard: 0,
            rng,
            rng_made: rng,
            clock: 0,
            rate,
            levels: [1.0; 6],
            tunes: [1.0; 6],
            dials: Dials::OWN,
            pressed: 0.0,
            trims,
            piece: 1.0,
            scratch: [0.0; 2 * CHUNK],
            pushes: [1.0; CHUNK],
            out: Outs::new(),
        }
    }

    /// The quietest voice of the pool, and whether taking it is a steal (a
    /// note holds it, sounding: the pool holds every note's parts, so that
    /// is never a stroke's own).
    fn quietest(&self) -> Option<(usize, bool)> {
        let i = (self.slots.iter().enumerate())
            .min_by(|(_, a), (_, b)| a.voice.weight().total_cmp(&b.voice.weight()))
            .map(|(i, _)| i)?;
        let s = self.slots.get(i)?;
        Some((i, s.voice.live && s.held))
    }

    /// Starts `part` on the quietest voice of the pool for `owner`, in
    /// `group` (its choke group `choke`), `age` samples into it (a held
    /// part sought into; a struck one is 0); true if that was a steal.
    fn start(
        &mut self,
        part: modelled::Part,
        owner: Occurrence,
        (choke, group): (u8, usize),
        age: u64,
    ) -> bool {
        self.plate(&part);
        let Some((i, stole)) = self.quietest() else {
            return false;
        };
        let wait = (part.delay * self.rate).max(0.0) as u32;
        let trim = self.piece;
        if let Some(s) = self.slots.get_mut(i) {
            s.take(part, (wait, self.clock), owner, choke, group);
            s.voice.enter(age);
            s.trim = trim;
        }
        stole
    }

    /// A cymbal is one plate: struck again it rings on with the stroke
    /// before, and what rang before that is let go.
    fn plate(&mut self, part: &modelled::Part) {
        let Some(plate) = part.patch.cymbal else {
            return;
        };
        let same = |v: &Sounding| v.live && v.patch.cymbal == Some(plate);
        let last = (self.slots.iter().map(|s| &s.voice))
            .filter(|v| same(v))
            .map(Sounding::weight)
            .fold(f32::MIN, f32::max);
        for s in self.slots.iter_mut() {
            if same(&s.voice) && s.voice.weight() < last {
                s.voice.choke(0.05);
            }
        }
    }

    /// Strikes `aim` as hard as `vel` for `owner`, its note written `span`
    /// frames long and landing `elapsed` frames into it. Returns the
    /// steals.
    fn strike(
        &mut self,
        owner: Occurrence,
        aim: Aim,
        vel: f32,
        (span, elapsed): (u64, u64),
    ) -> u32 {
        let Aim {
            stroke,
            extra,
            hz,
            group,
            piece,
        } = aim;
        let model = self.model;
        if let Some((glue, _)) = &mut self.glue {
            glue.wake();
        }
        let vel = if vel.is_finite() {
            vel.clamp(0.0, 1.2)
        } else {
            0.0
        };
        let tune = self.tunes.get(group).copied().unwrap_or(1.0);
        let hz = hz * tune * (self.trims.semitones(piece) / 12.0).exp2();
        self.piece = self.trims.gain(piece);
        self.clock += 1;
        if self.slots.iter().all(|s| !s.voice.live) {
            // (Out of silence it is pressed already.)
            self.pressed = self.asked();
        }
        // (A one-at-a-time model takes every voice over: the rule, no
        // room to make.)
        let takes_over = extra.is_none() && model.choke(stroke) == Choke::Mono;
        let made_room = if takes_over { 0 } else { self.make_room() };
        if let Some(which) = extra {
            let drums = self.drums.unwrap_or(Drums::STUDIO);
            let ratio = hz / model.base_hz().max(1.0);
            let (patch, choke) = if which < Drums::MARCH.len() {
                (Some(drums.march(which, ratio)), 0u8)
            } else if which >= Drums::BRUSHES && which < Drums::EXTRA.len() {
                (Some(drums.brush(which > Drums::BRUSHES, ratio)), 0u8)
            } else if which < Drums::EXTRA.len() {
                let tom = which - Drums::MARCH.len();
                (Some(drums.tom(tom, ratio)), 10 + tom as u8)
            } else {
                (None, 0u8)
            };
            let Some(patch) = patch else { return 0 };
            // (A tom is one head: struck again, its earlier ring is damped.)
            if choke != 0 {
                for s in self.slots.iter_mut() {
                    if s.voice.live && s.voice.group == choke {
                        s.voice.choke(0.008);
                    }
                }
            }
            let part = modelled::Part {
                patch,
                delay: 0.0,
                gain: vel,
            };
            return made_room + u32::from(self.start(part, owner, (choke, group), 0));
        }
        // A timpani's roll: struck now and every [`ROLL_GAP`] until its
        // note is let go; each note's roll its own.
        if matches!(model, Model::Timpani | Model::Kettles) && stroke == 1 {
            return made_room + self.roll(owner, hz, vel, group);
        }
        // A closed hat damps the open one, a kick the kick before it; a
        // one-at-a-time instrument takes over every voice.
        let choke = model.choke(stroke);
        let choke_group = choke.group();
        match choke {
            Choke::None => {}
            Choke::Hat | Choke::Kick => {
                let fade = if choke == Choke::Hat {
                    0.012
                } else {
                    modelled::KICK_CHOKE
                };
                for s in self
                    .slots
                    .iter_mut()
                    .filter(|s| s.voice.group == choke_group)
                {
                    s.voice.choke(fade);
                }
            }
            Choke::Mono => {
                for s in self.slots.iter_mut() {
                    s.voice.choke(0.012);
                    (s.owner, s.held) = (None, false);
                }
            }
        }
        let hit = modelled::Hit {
            stroke,
            vel,
            hz,
            dur: span as f32 / self.rate,
        };
        let mut steals = made_room;
        let mut parts = [None; MOST_PARTS];
        let mut count = 0usize;
        let mut keep = |part: modelled::Part| {
            if let Some(p) = parts.get_mut(count) {
                *p = Some(part);
                count += 1;
            }
        };
        // (A kit strikes its drums, "drum kit" the studio's, tuned by the
        // stroke's and its group's tuning together; any other model makes
        // its own parts at `hz`.)
        let drums = self
            .drums
            .or((model == Model::Kit).then_some(Drums::STUDIO));
        match drums {
            Some(drums) => keep(modelled::Part {
                patch: drums
                    .stroke(model.stroke_name(stroke), model.base_hz())
                    .tuned(hz / model.base_hz().max(1.0)),
                delay: 0.0,
                gain: vel,
            }),
            None => {
                let mut rng = self.rng;
                model.strike(hit, &[hz], &mut rng, &mut keep);
                self.rng = rng;
            }
        }
        let held = self.holds;
        for mut part in parts.into_iter().flatten() {
            if toned(model) {
                part.patch.tone = self.dials.turn(part.patch.tone);
            }
            // (Held until its `Off`, whatever was written; sought into, it
            // is where it would be by then.)
            let age = match held && part.patch.tone.amp > 0.0 {
                true => {
                    part.patch.tone.hold = HELD_SECONDS;
                    elapsed
                }
                false => 0,
            };
            steals += u32::from(self.start(part, owner, (choke_group, group), age));
        }
        steals
    }

    /// How far it is turned to be pressed (a stab: the others are not).
    fn asked(&self) -> f32 {
        let Dials([.., pressed]) = self.dials;
        if self.model == Model::Stab {
            pressed
        } else {
            0.0
        }
    }

    /// Room for one more note: where the pool's notes are all held, the
    /// note struck longest ago is taken (its voices let go at once, its
    /// roll ended): a steal, counted. The compiled pool is the pool, in
    /// notes; the voices are as many as those notes' parts.
    fn make_room(&mut self) -> u32 {
        let mut held = 0usize;
        let mut oldest: Option<(u64, Occurrence)> = None;
        for (i, s) in self.slots.iter().chain(self.roll_slots.iter()).enumerate() {
            let Some(owner) = s.owner.filter(|_| s.held && s.voice.live) else {
                continue;
            };
            let first = !(self.slots.iter().chain(self.roll_slots.iter()))
                .take(i)
                .any(|t| t.held && t.voice.live && t.owner == Some(owner));
            if first {
                held += 1;
                if oldest.is_none_or(|(since, _)| s.since < since) {
                    oldest = Some((s.since, owner));
                }
            }
        }
        let Some((_, owner)) = oldest.filter(|_| held >= self.notes) else {
            return 0;
        };
        for r in self.rolls.iter_mut() {
            if r.is_some_and(|r| r.owner == owner) {
                *r = None;
            }
        }
        for s in self.slots.iter_mut().chain(self.roll_slots.iter_mut()) {
            if s.owner == Some(owner) {
                s.voice.choke(0.012);
                (s.owner, s.held) = (None, false);
            }
        }
        1
    }

    /// A roll for `owner` begins: in a free place among the rolls, else in
    /// the place of the roll begun longest ago (a steal, counted).
    fn roll(&mut self, owner: Occurrence, hz: f32, vel: f32, group: usize) -> u32 {
        let free = self.rolls.iter().position(Option::is_none);
        let oldest = || {
            (self.rolls.iter().enumerate())
                .min_by_key(|(_, r)| r.map_or(0, |r| r.since))
                .map(|(k, _)| k)
        };
        let (k, stole) = match free {
            Some(k) => (k, 0),
            None => match oldest() {
                Some(k) => (k, 1),
                None => return 0,
            },
        };
        let gap = ((ROLL_GAP * self.rate) as u32).max(1);
        if let Some(place) = self.rolls.get_mut(k) {
            *place = Some(Roll {
                owner,
                hz,
                vel,
                wait: gap,
                step: 1,
                group,
                since: self.clock,
                trim: self.piece,
                next: 0,
            });
        }
        stole + self.roll_stroke(k, owner, hz, vel, 0, group)
    }

    /// One stroke of roll `k` (step `step`: every other a little softer),
    /// each ringing shorter so the strokes stay clear, on the roll's own
    /// voices in turn, each as made. Returns the steals: voices still
    /// sounding a stroke when it took them.
    fn roll_stroke(
        &mut self,
        k: usize,
        owner: Occurrence,
        hz: f32,
        vel: f32,
        step: u32,
        group: usize,
    ) -> u32 {
        let alt = if step.is_multiple_of(2) { 1.0 } else { 0.90 };
        let hit = modelled::Hit {
            stroke: 0,
            vel: (vel * ROLL_SOFT * alt).clamp(0.0, 1.2),
            hz,
            dur: 0.15,
        };
        let mut parts = [None; MOST_PARTS];
        let mut count = 0usize;
        let mut rng = self.rng;
        self.model
            .strike(hit, &[hz], &mut rng, &mut |mut part: modelled::Part| {
                part.patch = part.patch.damped(0.32);
                if let Some(p) = parts.get_mut(count) {
                    *p = Some(part);
                    count += 1;
                }
            });
        self.rng = rng;
        let Some(roll) = self.rolls.get(k).copied().flatten() else {
            return 0;
        };
        let (trim, mut j) = (roll.trim, roll.next);
        let mut steals = 0;
        for part in parts.into_iter().flatten() {
            let wait = (part.delay * self.rate).max(0.0) as u32;
            if let Some(s) = self.roll_slots.get_mut(k * ROLL_VOICES + j) {
                steals += u32::from(s.voice.live);
                s.voice.restore(&s.made);
                s.take(part, (wait, self.clock), owner, 0, group);
                s.trim = trim;
            }
            j = (j + 1) % ROLL_VOICES;
        }
        if let Some(Some(r)) = self.rolls.get_mut(k) {
            r.next = j;
        }
        steals
    }

    /// `occ`'s `Off` on frame `at`: its voices take that frame's values and
    /// are no one's; a held model's die away; its roll ends.
    fn let_go(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize) {
        for r in self.rolls.iter_mut() {
            if r.is_some_and(|r| r.owner == occ) {
                *r = None;
            }
        }
        let (own, holds) = (self.own, self.holds);
        for s in self.slots.iter_mut().chain(self.roll_slots.iter_mut()) {
            if s.owner != Some(occ) || !s.held {
                continue;
            }
            latch(s, cx, occ, own, at);
            if holds {
                s.voice.let_go();
            }
            (s.owner, s.held) = (None, false);
        }
    }

    /// The pitch (Hz, as written: a bend is the voices' own), stroke, piece
    /// past the strokes and group of the note `on` (a `Sounded` or a
    /// `Piece`).
    fn resolve(&self, cx: &Run<'_>, hit: HitRef) -> Option<Aim> {
        if self.pitched {
            let h = *cx.hit::<Sounded>(hit)?;
            let stroke = h.stroke % self.model.stroke_count().max(1) as u8;
            Some(Aim {
                stroke,
                extra: None,
                hz: dsp::hz(h.pitch),
                group: 5,
                piece: 0,
            })
        } else {
            let p = *cx.hit::<Piece>(hit)?;
            let strokes = self.model.stroke_count();
            let name = if usize::from(p.piece) < strokes {
                self.model.stroke_word(p.piece)
            } else {
                Drums::EXTRA
                    .get(usize::from(p.piece) - strokes)
                    .copied()
                    .unwrap_or("")
            };
            let extra = usize::from(p.piece).checked_sub(strokes);
            let stroke = if extra.is_some() { 0 } else { p.piece };
            let hz = self.model.base_hz() * (p.tune.clamp(-24.0, 24.0) / 12.0).exp2();
            Some(Aim {
                stroke,
                extra,
                hz,
                group: group(name),
                piece: usize::from(p.piece),
            })
        }
    }

    /// Renders frames `from..to` of every live voice into the outputs, each
    /// held note's gain, timbre and bend read a frame at a time.
    fn render(&mut self, cx: &Run<'_>, from: usize, to: usize) {
        let len = to.saturating_sub(from).min(CHUNK);
        let mut acc = [[0.0f32; 2]; CHUNK];
        let (own, levels) = (self.own, self.levels);
        let pressed = self.asked();
        let ease = dsp::coef(self.rate, 0.01);
        for s in self.slots.iter_mut().chain(self.roll_slots.iter_mut()) {
            render(
                s,
                cx,
                own,
                levels,
                (from, len),
                &mut self.scratch,
                &mut self.pushes,
                &mut acc,
            );
        }
        for (k, [l, r]) in acc.iter().take(len).enumerate() {
            let (l, r) = match &mut self.glue {
                Some((glue, _)) => {
                    // (Hushed once nothing has come in for a while: on the
                    // frame it is so, however the block is cut.)
                    let silent = *l == 0.0 && *r == 0.0;
                    self.unheard = if silent {
                        self.unheard.saturating_add(1)
                    } else {
                        0
                    };
                    if self.unheard == (HUSH_AFTER * self.rate) as u32 {
                        glue.hush();
                    }
                    glue.run(*l, *r)
                }
                None => {
                    dsp::glide(&mut self.pressed, pressed, ease);
                    (press(*l, self.pressed), press(*r, self.pressed))
                }
            };
            self.out.put(0, from + k, l);
            self.out.put(1, from + k, r);
        }
    }
}

/// `x` with its peaks held down as far as `by` says (0: as it is), and about as
/// loud for it.
fn press(x: f32, by: f32) -> f32 {
    if by <= 0.0 {
        return x;
    }
    let ceiling = 0.3 * (-3.5 * by).exp2();
    let held = ceiling * (x / ceiling).tanh() * (1.6 * by).exp2();
    x + (4.0 * by).min(1.0) * (held - x)
}

/// A held voice's note values at frame `at`, taken: its bend, gain and
/// timbre (kept from its `Off` on).
fn latch(s: &mut Slot, cx: &Run<'_>, occ: Occurrence, own: Own, at: usize) {
    if let Some(p) = own.pitch {
        let bend = note_value(cx, occ, p, at);
        let bend = if bend.is_finite() {
            bend.clamp(-24.0, 24.0)
        } else {
            0.0
        };
        s.push = (bend / 12.0).exp2();
    }
    s.gain = super::gain(note_value(cx, occ, own.gain, at));
    s.tilt.set(note_value(cx, occ, own.timbre, at));
}

/// One voice's frames `from..from + len` added into `acc`: a held voice's
/// note values read every frame, a released one's as kept.
#[allow(clippy::too_many_arguments)]
fn render(
    s: &mut Slot,
    cx: &Run<'_>,
    own: Own,
    levels: [f32; 6],
    (from, len): (usize, usize),
    scratch: &mut [f32; 2 * CHUNK],
    pushes: &mut [f32; CHUNK],
    acc: &mut [[f32; 2]; CHUNK],
) {
    if !s.voice.live {
        return;
    }
    let held = s.owner.filter(|_| s.held);
    for (k, push) in pushes.iter_mut().take(len).enumerate() {
        if let Some(occ) = held {
            latch(s, cx, occ, own, from + k);
        }
        *push = s.push;
    }
    let Some(buf) = scratch.get_mut(..2 * len) else {
        return;
    };
    buf.fill(0.0);
    s.voice
        .render_stereo_bent(buf, pushes.get(..len).unwrap_or(&[]));
    let level = levels.get(s.group).copied().unwrap_or(1.0) * s.trim;
    for (k, (a, [l, r])) in acc.iter_mut().zip(buf.as_chunks::<2>().0).enumerate() {
        if let Some(occ) = held {
            s.gain = super::gain(note_value(cx, occ, own.gain, from + k));
            s.tilt.set(note_value(cx, occ, own.timbre, from + k));
        }
        let [x, y] = s.tilt.run([*l, *r]);
        a[0] += x * level * s.gain;
        a[1] += y * level * s.gain;
    }
}

/// What a note asks of the pool: one of its model's strokes (or a kit's
/// piece past them: `extra`), at `hz`, in a kit's `group`.
#[derive(Clone, Copy, Debug)]
struct Aim {
    stroke: u8,
    extra: Option<usize>,
    hz: f32,
    group: usize,
    /// Its piece's place (a kit's), for its trim.
    piece: usize,
}

/// Seconds of exact silence into a kit's glue before it is hushed (more
/// than the longest wait between a stroke's parts).
const HUSH_AFTER: f32 = 0.25;

/// The most parts one stroke makes (a strum, a chord, a flam).
const MOST_PARTS: usize = 8;

impl Node for Parts {
    fn reset(&mut self) {
        for s in self.slots.iter_mut().chain(self.roll_slots.iter_mut()) {
            s.reset();
        }
        if let Some((glue, made)) = &mut self.glue {
            glue.restore(made);
        }
        self.rng = self.rng_made;
        (self.unheard, self.clock) = (0, 0);
        for r in self.rolls.iter_mut() {
            *r = None;
        }
        (self.levels, self.tunes) = ([1.0; 6], [1.0; 6]);
        (self.dials, self.pressed) = (Dials::OWN, 0.0);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        if !self.pitched {
            // (A kit's groups: levels then tunings, block rate.)
            let db: [f32; 6] =
                std::array::from_fn(|g| cx.value(Port::<ModelKit, Db>::new(2 + g as u16)).at(0));
            let st: [f32; 6] = std::array::from_fn(|g| {
                cx.value(Port::<ModelKit, Semitones>::new(8 + g as u16))
                    .at(0)
            });
            let into = (&mut self.levels[..], &mut self.tunes[..]);
            super::trims::groups((&db, &st), into, super::trims::ratio);
        } else {
            // (A struck synth's: from its next note.)
            self.dials = Dials(std::array::from_fn(|k| {
                cx.value(Port::<Modelled, Ratio>::new(3 + k as u16)).at(0)
            }));
        }
        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        let mut steals = 0u32;
        let mut i = 0;
        let gap = ((ROLL_GAP * self.rate) as u32).max(1);
        while i < n {
            // This frame's `Off`s, the roll strokes that are due, its `On`s.
            let mut end = next;
            while events.get(end).is_some_and(|e| e.at as usize <= i) {
                end += 1;
            }
            for e in events.get(next..end).unwrap_or(&[]) {
                if matches!(e.what, What::Off) {
                    self.let_go(cx, e.occ, i);
                }
            }
            for k in 0..self.rolls.len() {
                let Some(Some(r)) = self.rolls.get(k).copied() else {
                    continue;
                };
                if r.wait == 0 {
                    steals += self.roll_stroke(k, r.owner, r.hz, r.vel, r.step, r.group);
                    if let Some(Some(r)) = self.rolls.get_mut(k) {
                        (r.wait, r.step) = (gap, r.step.wrapping_add(1));
                    }
                }
            }
            for e in events.get(next..end).unwrap_or(&[]) {
                if let What::On {
                    hit,
                    velocity,
                    span,
                    elapsed,
                } = e.what
                    && let Some(aim) = self.resolve(cx, hit)
                {
                    steals += self.strike(e.occ, aim, velocity, (span, elapsed));
                }
            }
            next = end;
            // Frames until the next thing happens.
            let mut to = (i + CHUNK).min(n);
            if let Some(e) = events.get(next) {
                to = to.min((e.at as usize).max(i + 1));
            }
            for r in self.rolls.iter().flatten() {
                to = to.min(i + (r.wait as usize).max(1));
            }
            self.render(cx, i, to);
            for r in self.rolls.iter_mut().flatten() {
                r.wait = r.wait.saturating_sub((to - i) as u32);
            }
            i = to;
        }
        for _ in 0..steals {
            cx.steal();
        }
        self.out.send(cx);
        let silent = self
            .slots
            .iter()
            .chain(self.roll_slots.iter())
            .all(|s| !s.voice.live)
            && self.rolls.iter().all(Option::is_none);
        // (Shut, the glue is put back as made, its room's wander with it,
        // and stays shut: woken, it is as it would be however long it
        // slept.)
        let shut = match &mut self.glue {
            Some((glue, made)) if glue.shut() => {
                glue.restore(made);
                glue.close();
                true
            }
            Some(_) => false,
            None => true,
        };
        if silent && shut {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
