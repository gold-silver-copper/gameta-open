//! The plucked lutes and the struck bars and bells as single-instance
//! physical nodes.
//!
//! **Lutes** ([`dsp::Plucked`]: oud, kanun, tres, tambura, a nylon guitar):
//! one persistent body and set of physical courses under one hand. **Hit:** a
//! [`Plucked`]: a pitch and its [`Pluck`] (a note, a tremolo, muted, over the
//! fingerboard, by the bridge, a rest stroke, an upstroke, a rasgueado; on a
//! neck a slide or a hammer-on; on the guitar a golpe, the hand struck flat on
//! its top: no string plucked, its pitch nothing).
//! Notes on the same course replace what was sounding there; chords struck on
//! one frame strum across courses; a slide or hammer-on hands the nearest
//! ringing course within a hand's reach to the new note with no new stroke.
//! A lute with no neck refuses slides and hammer-ons when the song is built.
//! A note rings until its `Off`, then the hand stops its course.
//!
//! **Bars and bells** ([`dsp::Struck`]: marimba, vibes, glockenspiel,
//! balafon, the gamelan's bars and gongs, gong, tam-tam, bells, a bowl, a
//! music box's comb): one persistent bank of bars/bells sharing one
//! vibraphone motor shaft. **Hit:** a [`Struck`]: a pitch and its [`Stroke`]
//! (a note, soft, hard, damped, let ring, dead, a roll). Re-striking a
//! ringing bar adds mallet energy to that bar. A note rings until its
//! `Off`; then a bar with dampers is damped, and a bell rings out as it
//! would.
//!
//! Pitches outside what a row's courses or bars sound are refused when the
//! song is built.
//!
//! **Ports (bars and bells):** what a page turns ([`StruckPreset::turns`] says
//! which of them an instrument has). The stroke's: `HAMMER` (how hard the
//! mallet's head is), `WEIGHT` (how heavy), `PLACE` (how far from the usual
//! place it lands) and `RING` (how long it rings). While it rings: `DAMP`, a
//! hand laid on it (1 as firm as its damper), `BOW`, a bow drawn over it, and `WATER` in a bowl. The whole
//! instrument's: `MOTOR`, how fast a vibraphone's discs turn (0: they stand
//! open).
//!
//! **Ports (lutes):** of a stroke: `ATTACK` (what plucks: a fingertip to a hard
//! point), `BRIGHT` (its strings, dull to new), `RING` and `SPREAD` (how far apart
//! a course is tuned). The whole instrument's: `BODY`, how big its body is.
//!
//! **Ports (both):** per note `PITCH` (semitones: a lute's finger slides; a
//! bar's ring is turned, every mode as one), `GAIN` (dB) and `TIMBRE` (-1
//! dark .. 1 bright).
//!
//! **Outputs:** one stereo pair.

use super::Listed;
use super::sounds::Draw::{self, Of, Word};
use super::whole::{Instrument, On, Whole, shade};
use crate::instruments::{Family as Group, Kind as Role};
use crate::song::{Class, Db, Occurrence, Port, Ratio, Run, Semitones, Shape};
use dsp::{Idiophone, Lute, Neck, Picking, Pluck, Stick, Stroke};

/// What a note held until its `Off` is played as: longer than any song.
const HELD: u64 = u64::MAX / 4;

// ---- The lutes -------------------------------------------------------------

/// A lute's row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LutePreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub lute: Lute,
}

pub const OUD: LutePreset = LutePreset {
    name: "oud",
    kind: Role::Lead,
    says: "a fretless Arabic lute in paired strings: dark, dry, short",
    lute: Lute::OUD,
};
pub const KANUN: LutePreset = LutePreset {
    name: "kanun",
    kind: Role::Lead,
    says: "a lap harp, three strings a note: bright and shimmering",
    lute: Lute::KANUN,
};
pub const TRES: LutePreset = LutePreset {
    name: "tres",
    kind: Role::Lead,
    says: "a Cuban guitar in pairs, two of them octaves: bright",
    lute: Lute::TRES,
};
pub const TAMBURA: LutePreset = LutePreset {
    name: "tambura",
    kind: Role::Lead,
    says: "a bright Balkan long-necked lute in pairs of steel",
    lute: Lute::TAMBURA,
};

pub const NYLON: LutePreset = LutePreset {
    name: "nylon guitar",
    kind: Role::Chords,
    says: "a Spanish guitar under the fingers: plucked, strummed, rasgueado, golpe",
    lute: Lute::CLASSICAL,
};

pub const LUTE_PRESETS: &[LutePreset] = &[OUD, KANUN, TRES, TAMBURA, NYLON];

impl LutePreset {
    pub fn family(&self) -> Group {
        Group::Plucked
    }

    /// Whether it can be played so: a slide and a hammer-on want a neck, and
    /// a golpe the guitar's top.
    fn takes(&self, pluck: Pluck) -> bool {
        match pluck {
            Pluck::Slide | Pluck::Hammer => !matches!(self.lute.neck(), Neck::Open(_)),
            Pluck::Golpe => self.name == NYLON.name,
            _ => true,
        }
    }
}

/// A note of a lute: a pitch (MIDI) and how it is plucked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plucked {
    pub pitch: f32,
    pub pluck: Pluck,
}

/// A lute node: a row, its strings' noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lutes {
    pub preset: LutePreset,
    pub seed: u32,
}

impl Lutes {
    pub fn new(preset: LutePreset) -> Lutes {
        Lutes {
            preset,
            seed: 0x1_07E,
        }
    }
}

/// How a lute is plucked, strung and built.
#[rustfmt::skip]
const PLUCKED: Draw = Of(&[
    ("a fingertip over the neck", &[("attack", -0.95, -0.75), ("bridge", -0.35, -0.15), ("ring", 0.8, 0.6)]),
    ("a fingertip by the bridge", &[("attack", -0.8, -0.65), ("bridge", 0.5, 0.75), ("ring", 1.4, 1.9)]),
    ("a small tight body, picked hard", &[("attack", 0.4, 0.9), ("bridge", -0.25, -0.1), ("body-size", 0.72, 0.6), ("ring", 0.5, 0.38)]),
    ("a big body that rings", &[("attack", -0.15, 0.1), ("body-size", 1.6, 1.95), ("ring", 1.5, 1.9)]),
    ("old strings", &[("bright", -0.8, -1.0), ("attack", -0.4, -0.3), ("body-size", 1.2, 1.35), ("bridge", -0.2, 0.0)]),
    ("a hard point at the bridge", &[("attack", 0.5, 1.0), ("bridge", 0.5, 0.7), ("body-size", 0.8, 0.9), ("ring", 1.7, 2.1)]),
]);
/// What strikes a church bell, and where. (What is soft is heavier, or it would
/// be the quieter.)
#[rustfmt::skip]
const TOLLED: Draw = Of(&[
    ("a clapper in leather", &[("hammer", 0.5, 0.6), ("mallet-weight", 1.65, 1.45)]),
    ("a muffled clapper, short", &[("hammer", 0.72, 0.82), ("mallet-weight", 1.4, 1.3), ("ring", 0.42, 0.55)]),
    ("its own, long", &[("hammer", 0.95, 1.05), ("mallet-weight", 0.92, 0.85), ("ring", 1.6, 2.0)]),
    ("a bare clapper", &[("hammer", 1.25, 1.45), ("mallet-weight", 0.92, 0.85)]),
    ("a hand laid on it", &[("hammer", 0.8, 0.9), ("mallet-weight", 2.0, 2.05), ("damp", 0.07, 0.11)]),
    ("struck on its shoulder", &[("hammer", 1.1, 1.2), ("mallet-weight", 1.7, 1.9), ("strike-place", 0.42, 0.52)]),
]);
/// What strikes a gong or a pot of the gamelan, and where. (They go from dark to
/// bright, one line: those next to each other in the list, which songs side by side
/// draw, are far from each other on it.)
#[rustfmt::skip]
const BEATEN: Draw = Of(&[
    ("a soft beater at its edge", &[("hammer", 0.58, 0.66), ("mallet-weight", 2.45, 2.25), ("strike-place", 0.68, 0.78)]),
    ("a firm one", &[("hammer", 1.5, 1.75), ("mallet-weight", 0.92, 0.88)]),
    ("a soft beater", &[("hammer", 0.75, 0.85), ("mallet-weight", 1.3, 1.15)]),
    ("a hard one, long", &[("hammer", 2.5, 2.9), ("mallet-weight", 0.82, 0.78), ("ring", 1.4, 1.8)]),
    ("its own, short", &[("hammer", 1.02, 1.15), ("mallet-weight", 1.35, 1.15), ("ring", 0.3, 0.5)]),
    ("bare wood and a hand on it", &[("hammer", 3.5, 4.0), ("mallet-weight", 1.2, 1.35), ("damp", 0.1, 0.2)]),
]);
/// The mallets of a marimba or a vibraphone.
#[rustfmt::skip]
const MALLETS: Draw = Of(&[
    ("soft yarn", &[("hammer", 0.36, 0.43), ("mallet-weight", 1.15, 1.1)]),
    ("yarn, long", &[("hammer", 0.58, 0.68), ("ring", 1.5, 1.9)]),
    ("their own, short", &[("hammer", 0.95, 1.1), ("mallet-weight", 1.4, 1.3), ("ring", 0.3, 0.4)]),
    ("hard cord", &[("hammer", 1.4, 1.65)]),
    ("beside the cord", &[("hammer", 0.8, 0.9), ("mallet-weight", 1.1, 1.2), ("strike-place", 0.18, 0.26)]),
    ("yarn at the bar's end", &[("hammer", 0.6, 0.7), ("mallet-weight", 0.9, 0.85), ("strike-place", 0.95, 1.0)]),
]);
/// The hammers and sticks of small bars.
#[rustfmt::skip]
const HAMMERS: Draw = Of(&[
    ("in thick cloth", &[("hammer", 0.45, 0.54), ("mallet-weight", 1.35, 1.2)]),
    ("in cloth, long", &[("hammer", 0.68, 0.76), ("mallet-weight", 1.05, 1.0), ("ring", 1.4, 1.7)]),
    ("their own, short", &[("hammer", 0.95, 1.1), ("mallet-weight", 1.5, 1.4), ("ring", 0.35, 0.45)]),
    ("bare", &[("hammer", 1.6, 1.95)]),
    ("beside the cord", &[("hammer", 0.8, 0.9), ("mallet-weight", 1.2, 1.35), ("strike-place", 0.12, 0.2)]),
    ("in cloth at the bar's end", &[("hammer", 0.6, 0.7), ("mallet-weight", 0.9, 0.85), ("strike-place", 0.95, 1.0)]),
]);

/// What is drawn of a row here that is hired ([`super::sounds`]): kinds that differ
/// by ear on a bar of a tune, each within some 2 dB of the row's own level.
#[rustfmt::skip]
pub const SOUNDS: super::sounds::Sounds = &[
    ("oud", &[PLUCKED, Word("spread", 0.0, 3.0)]),
    ("kanun", &[PLUCKED, Word("spread", 0.0, 2.5)]),
    ("tres", &[PLUCKED, Word("spread", 0.0, 3.0)]),
    ("tambura", &[PLUCKED, Word("spread", 0.0, 3.0)]),
    ("nylon guitar", &[PLUCKED]),
    ("bell", &[TOLLED]),
    ("dark bell", &[TOLLED]),
    ("temple bell", &[Of(&[
        ("a beam in cloth on its shoulder", &[("hammer", 0.52, 0.62), ("mallet-weight", 2.3, 2.1), ("strike-place", 0.42, 0.52)]),
        ("a bare beam", &[("hammer", 1.5, 1.75), ("mallet-weight", 1.0, 0.95)]),
        ("a beam in cloth", &[("hammer", 0.64, 0.74), ("mallet-weight", 1.2, 1.1)]),
        ("a hard beam, long", &[("hammer", 2.4, 2.8), ("mallet-weight", 0.95, 0.85), ("ring", 1.4, 1.8)]),
        ("its own, short", &[("hammer", 0.98, 1.12), ("mallet-weight", 1.25, 1.1), ("ring", 0.35, 0.5)]),
        ("a hard beam and a hand on it", &[("hammer", 3.5, 4.0), ("mallet-weight", 1.25, 1.4), ("damp", 0.08, 0.15)]),
    ])]),
    ("bowl", &[Of(&[
        ("a stick in thick felt", &[("hammer", 0.55, 0.62), ("mallet-weight", 1.7, 1.5)]),
        ("a stick in felt, long", &[("hammer", 0.75, 0.85), ("mallet-weight", 1.05, 0.95), ("ring", 1.4, 1.7)]),
        ("its own, short", &[("hammer", 0.95, 1.05), ("mallet-weight", 1.5, 1.4), ("ring", 0.35, 0.45)]),
        ("a bare stick", &[("hammer", 1.35, 1.55), ("mallet-weight", 0.85, 0.75)]),
        ("a finger on its rim", &[("hammer", 0.9, 1.0), ("mallet-weight", 2.0, 2.3), ("damp", 0.03, 0.05)]),
        ("struck on its wall", &[("hammer", 1.0, 1.1), ("mallet-weight", 1.75, 1.95), ("strike-place", 0.48, 0.56)]),
    ])]),
    ("music box", &[Of(&[
        ("teeth in felt", &[("hammer", 0.25, 0.29)]),
        ("softer teeth, long", &[("hammer", 0.38, 0.46), ("ring", 1.4, 1.8)]),
        ("its own, short", &[("hammer", 0.9, 1.0), ("mallet-weight", 1.4, 1.25), ("ring", 0.25, 0.36)]),
        ("its own, long", &[("hammer", 1.0, 1.1), ("mallet-weight", 0.9, 0.85), ("ring", 1.7, 2.0)]),
        ("a hand on the comb", &[("hammer", 0.7, 0.8), ("mallet-weight", 2.1, 2.35), ("damp", 0.14, 0.2)]),
        ("felt and a hand on the comb", &[("hammer", 0.3, 0.34), ("mallet-weight", 2.4, 2.7), ("damp", 0.1, 0.15)]),
    ])]),
    ("marimba", &[MALLETS]),
    ("vibes", &[MALLETS, Word("tremolo-speed", 0.4, 1.8)]),
    ("glockenspiel", &[HAMMERS]),
    // (It has no more: its gourds buzz over what else a stick does.)
    ("balafon", &[Of(&[
        ("sticks in thick rubber", &[("hammer", 0.34, 0.55), ("mallet-weight", 1.65, 1.3)]),
        ("its own, short", &[("hammer", 0.9, 1.3), ("mallet-weight", 1.9, 1.35), ("ring", 0.24, 0.5)]),
        ("bare sticks", &[("hammer", 2.0, 4.0)]),
        ("its own at the bar's end, long", &[("hammer", 0.7, 1.2), ("mallet-weight", 0.7, 0.55), ("strike-place", 0.95, 1.0), ("ring", 1.3, 2.0)]),
    ])]),
    ("saron", &[HAMMERS]),
    ("bonang", &[BEATEN]),
    ("kenong", &[BEATEN]),
    ("kempul", &[BEATEN]),
    ("gong", &[BEATEN]),
    ("tam-tam", &[Of(&[
        ("a great soft beater", &[("hammer", 0.47, 0.54), ("mallet-weight", 1.6, 1.45)]),
        ("a hand laid on it", &[("hammer", 1.25, 1.35), ("mallet-weight", 1.2, 1.25), ("damp", 0.05, 0.08)]),
        ("its own, short", &[("hammer", 1.12, 1.22), ("ring", 0.33, 0.43), ("mallet-weight", 1.15, 1.1)]),
        ("a firm one", &[("hammer", 1.8, 2.1), ("mallet-weight", 0.85, 0.8)]),
        ("a soft one, long", &[("hammer", 0.84, 0.86), ("ring", 1.22, 1.28)]),
        ("bare wood", &[("hammer", 2.8, 3.6), ("mallet-weight", 0.85, 0.8)]),
    ])]),
];

crate::song::kind!(Lutes {
    hit: Plucked,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre]
            as "bridge": "how near the bridge it is plucked: -1 over the neck, round, 0 its own, 1 by it, thin",
        ATTACK: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "attack",
        BRIGHT: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "bright",
        RING: Ratio = Strike(0.1, 4.0, 1.0) [Decay] as "ring",
        SPREAD: Ratio = Strike(0.0, 8.0, 1.0) [Pitch] as "spread",
        BODY: Ratio = Block(0.5, 2.0, 1.0) [Timbre]
            as "body-size": "how big its body is, times its own: small is tight and high, big is deep",
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A course stopped, a body ringing down: a low course longest.)
        tail: 8 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |l, prep| Whole::new(dsp::Plucked::new(prep.rate as f32, l.preset.lute, l.seed), prep.pool),
    playable: |p| p.pitch.is_finite() && (0.0..=127.0).contains(&p.pitch),
    plays: |l, p| {
        let (lo, hi) = l.preset.lute.range();
        (lo..=hi).contains(&p.pitch) && l.preset.takes(p.pluck)
    },
});

impl Listed for Lutes {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Plucked)> {
        let at = |pluck| Plucked { pitch, pluck };
        let mut hits = vec![
            ("note", at(Pluck::Note)),
            ("tremolo", at(Pluck::Tremolo)),
            ("muted", at(Pluck::Muted)),
            ("tasto", at(Pluck::Tasto)),
            ("ponticello", at(Pluck::Ponticello)),
            ("rest stroke", at(Pluck::Rest)),
            ("upstroke", at(Pluck::Up)),
            ("rasgueado", at(Pluck::Rasgueado)),
            ("slide", at(Pluck::Slide)),
            ("hammer", at(Pluck::Hammer)),
            ("golpe", at(Pluck::Golpe)),
        ];
        hits.retain(|(_, h)| self.preset.takes(h.pluck));
        hits
    }

    fn range(&self) -> (f32, f32) {
        self.preset.lute.range()
    }

    fn lasts(&self) -> bool {
        false
    }

    fn mono(&self) -> bool {
        false
    }

    fn legato(&self, hit: &Plucked) -> bool {
        matches!(hit.pluck, Pluck::Slide | Pluck::Hammer)
    }

    /// (One string a course has none beside it; the nylon's two are the ways
    /// one string swings.)
    fn turns(&self, word: &str) -> bool {
        word != "spread" || self.preset.lute.courses().iter().any(|c| c.cents > 0.0)
    }

    /// Physical course for `hit`: on a necked lute, the highest course
    /// whose open pitch lies at or under `hit.pitch`; on an open-string
    /// instrument (kanun), one course per pitch.
    fn string(&self, hit: &Plucked) -> Option<i32> {
        if hit.pluck == Pluck::Golpe {
            return None;
        }
        if let Neck::Open(_) = self.preset.lute.neck() {
            return Some((hit.pitch * 100.0).round() as i32);
        }
        self.preset
            .lute
            .courses()
            .iter()
            .rposition(|c| c.open <= hit.pitch + 0.01)
            .map(|k| k as i32)
    }

    fn shape_name(&self) -> &'static str {
        "lute: courses on one body under one hand"
    }
}

impl Instrument for dsp::Plucked {
    type Hit = Plucked;

    fn most(&self) -> usize {
        self.courses_total()
    }

    const TOGETHER: bool = true;

    fn lost(&mut self) -> u32 {
        self.lost()
    }

    fn holds(&self, occ: Occurrence) -> bool {
        self.holds(occ.0)
    }

    fn turn(&mut self, cx: &Run<'_>) {
        self.sized(cx.value(Lutes::BODY).at(0));
    }

    fn strike(&mut self, cx: &Run<'_>, hit: &Plucked, on: On) {
        let at = |port: Port<Lutes, Ratio>| cx.note_value(on.occ, port).at(on.at);
        let (bend, level, timbre) = shade::<Lutes>(cx, on.occ, on.at);
        let (hz, owner) = (dsp::hz(hit.pitch), Some(on.occ.0));
        self.play_at(
            hit.pluck,
            hz,
            on.velocity,
            HELD,
            owner,
            (level, timbre, bend),
            Picking {
                hard: at(Lutes::ATTACK),
                bright: at(Lutes::BRIGHT),
                ring: at(Lutes::RING),
                spread: at(Lutes::SPREAD),
            },
        );
    }

    fn release(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize) {
        self.hold(cx, at);
        self.release_note(occ.0);
    }

    fn hold(&mut self, cx: &Run<'_>, at: usize) {
        for k in 0..self.courses_total() {
            if let Some(held) = self.held_by(k) {
                let (bend, level, timbre) = shade::<Lutes>(cx, Occurrence(held), at);
                self.express_course(k, bend, level, timbre);
            }
        }
    }

    fn frame(&mut self) -> (f32, f32) {
        let y = self.run();
        (y, y)
    }

    fn silent(&self) -> bool {
        self.quiet()
    }
}

// ---- The bars and bells ------------------------------------------------------

/// A struck row: its name, family, band role, description, body, and the
/// stroke its plain note is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StruckPreset {
    pub name: &'static str,
    pub family: Group,
    pub kind: Role,
    pub says: &'static str,
    pub body: Idiophone,
    pub plain: Stroke,
}

const fn bars(
    name: &'static str,
    family: Group,
    says: &'static str,
    body: Idiophone,
) -> StruckPreset {
    StruckPreset {
        name,
        family,
        kind: Role::Colour,
        says,
        body,
        plain: Stroke::Note,
    }
}

pub const MARIMBA: StruckPreset = bars(
    "marimba",
    Group::Bar,
    "rosewood bars over tubes, yarn mallets: warm and short",
    Idiophone::MARIMBA,
);
pub const VIBES: StruckPreset = bars(
    "vibes",
    Group::Bar,
    "metal bars over tubes with a motor: a long slow tremolo",
    Idiophone::VIBES,
);
pub const GLOCKENSPIEL: StruckPreset = bars(
    "glockenspiel",
    Group::Bar,
    "small steel bars, hard mallets: a high bright ring",
    Idiophone::GLOCKENSPIEL,
);
pub const BALAFON: StruckPreset = bars(
    "balafon",
    Group::Bar,
    "West African wooden bars with gourds that buzz when hit",
    Idiophone::BALAFON,
);
pub const SARON: StruckPreset = bars(
    "saron",
    Group::Bar,
    "bronze gamelan bars, a pair tuned apart, so notes pulse",
    Idiophone::SARON,
);
pub const BONANG: StruckPreset = bars(
    "bonang",
    Group::Gong,
    "small bronze pot gongs of a gamelan, round and short",
    Idiophone::BONANG,
);
pub const KENONG: StruckPreset = bars(
    "kenong",
    Group::Gong,
    "a bronze pot gong of the gamelan, tuned, rings a while",
    Idiophone::KENONG,
);
pub const KEMPUL: StruckPreset = bars(
    "kempul",
    Group::Gong,
    "a hanging bronze gong of the gamelan, soft and round",
    Idiophone::KEMPUL,
);
pub const GONG: StruckPreset = bars(
    "gong",
    Group::Gong,
    "a great bossed bronze disc: a deep slow-beating boom",
    Idiophone::GONG,
);
pub const TAM_TAM: StruckPreset = bars(
    "tam-tam",
    Group::Gong,
    "a huge flat gong: struck hard it swells into a roar",
    Idiophone::TAM_TAM,
);
pub const BELL: StruckPreset = bars(
    "bell",
    Group::Gong,
    "cast bronze, one a note: a minor-third clang, a long hum",
    Idiophone::BELL,
);
pub const DARK_BELL: StruckPreset = bars(
    "dark bell",
    Group::Gong,
    "a dark heavy cast bell: deep hum and minor third without upper clang",
    Idiophone::DARK_BELL,
);
pub const TEMPLE_BELL: StruckPreset = bars(
    "temple bell",
    Group::Gong,
    "a great hung bronze struck with a beam: a deep slow hum",
    Idiophone::TEMPLE_BELL,
);
pub const BOWL: StruckPreset = bars(
    "bowl",
    Group::Gong,
    "a bronze cup struck on its rim: a long ring that beats",
    Idiophone::BOWL,
);
/// A music box's comb, each tooth stopped by its damper when its note is
/// over.
pub const MUSIC_BOX: StruckPreset = StruckPreset {
    name: "music box",
    family: Group::Keys,
    kind: Role::Colour,
    says: "tiny metal teeth plucked: a high, sweet chime",
    body: Idiophone::TOOTH,
    plain: Stroke::Damped,
};

pub const STRUCK_PRESETS: &[StruckPreset] = &[
    MARIMBA,
    VIBES,
    GLOCKENSPIEL,
    BALAFON,
    SARON,
    BONANG,
    KENONG,
    KEMPUL,
    GONG,
    TAM_TAM,
    BELL,
    TEMPLE_BELL,
    BOWL,
    MUSIC_BOX,
];

impl StruckPreset {
    /// Whether a page's word turns anything on it: only a bowl holds water,
    /// only a vibraphone has a motor, and a tine or a tooth is struck in one
    /// place and never bowed. (The other words are for all.)
    pub fn turns(&self, word: &str) -> bool {
        match word {
            "water" => self.body == Idiophone::BOWL,
            "tremolo-speed" => self.body.motor(),
            "strike-place" | "bow" => self.body.moves(),
            _ => true,
        }
    }
}

/// A note of a struck row: a pitch (MIDI) and its stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub pitch: f32,
    pub stroke: Stroke,
}

/// A bars-and-bells node: a row, its strokes' noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bars {
    pub preset: StruckPreset,
    pub seed: u32,
}

impl Bars {
    pub fn new(preset: StruckPreset) -> Bars {
        Bars {
            preset,
            seed: 0xBA25,
        }
    }
}

crate::song::kind!(Bars {
    hit: Struck,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
        HAMMER: Ratio = Strike(Stick::HARD.0, Stick::HARD.1, 1.0) [Timbre] as "hammer",
        WEIGHT: Ratio = Strike(Stick::WEIGHT.0, Stick::WEIGHT.1, 1.0) [Drive]
            as "mallet-weight": "how heavy the head of the mallet is, times its own",
        PLACE: Ratio = Strike(0.0, 1.0, 0.0) [Timbre]
            as "strike-place": "how far from its usual place it is struck: 1 is a bar's end, a gong's edge, half way up a bell",
        RING: Ratio = Strike(Stick::RING.0, Stick::RING.1, 1.0) as "ring",
        DAMP: Ratio = Held(0.0, 1.0, 0.0) as "damp",
        BOW: Ratio = Held(0.0, 1.0, 0.0) [Drive]
            as "bow": "how hard a bow leans on its edge, a stick round a bowl's rim: over 0 nothing strikes it",
        WATER: Ratio = Held(0.0, 1.0, 0.0) [Pitch]
            as "water": "how full of water a bowl is: the fuller the lower, a third at the brim",
        MOTOR: Ratio = Block(0.0, 3.0, 1.0) [Vibrato] as "tremolo-speed",
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A great gong's or a bell's hum, rung out.)
        tail: 40 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |b, prep| {
        let bank = Bank {
            holds: b.preset.turns("water"),
            motor: b.preset.turns("tremolo-speed"),
            bowed: b.preset.turns("bow"),
            bars: dsp::Struck::new(prep.rate as f32, b.preset.body, b.seed),
        };
        Whole::new(bank, prep.pool)
    },
    playable: |s| s.pitch.is_finite() && (0.0..=127.0).contains(&s.pitch),
    plays: |b, s| {
        let (lo, hi) = b.preset.body.range();
        (lo..=hi).contains(&s.pitch)
    },
});

impl Listed for Bars {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Struck)> {
        let at = |stroke| Struck { pitch, stroke };
        let plain = self.preset.plain;
        vec![
            ("note", at(plain)),
            ("soft", at(Stroke::Soft)),
            ("hard", at(Stroke::Hard)),
            ("damped", at(Stroke::Damped)),
            ("ring", at(Stroke::Ring)),
            ("dead", at(Stroke::Dead)),
            ("roll", at(Stroke::Roll)),
        ]
    }

    fn range(&self) -> (f32, f32) {
        self.preset.body.range()
    }

    fn lasts(&self) -> bool {
        false
    }

    fn rings(&self) -> bool {
        [BELL, DARK_BELL, TEMPLE_BELL, BOWL, GLOCKENSPIEL].contains(&self.preset)
    }

    fn mono(&self) -> bool {
        false
    }

    /// A bar (a bell, a gong) is its physical bar index: struck again, the
    /// same bar receives the mallet additively.
    fn string(&self, hit: &Struck) -> Option<i32> {
        self.preset.body.bar(hit.pitch).map(|k| k as i32)
    }

    fn turns(&self, word: &str) -> bool {
        self.preset.turns(word)
    }

    fn shape_name(&self) -> &'static str {
        "bars: one bank of bars on one motor shaft"
    }
}

dsp::restored! {
    /// A bank of bars and which of the words that not all have it has: it
    /// holds water, it has a motor, a bow is drawn on it.
    #[derive(Clone)]
    struct Bank {
        bars: dsp::Struck,
        holds: bool,
        motor: bool,
        bowed: bool,
    }
}

/// How far water lowers a bowl filled to `full` of its height (semitones):
/// the wall has the water before it to move as well, and that goes with the
/// fill's fourth power (French's wine glass; Terwagne and Bush, 2011, eq. 4,
/// their bowls' wall and width: the pitch squared is 1.62 times less at the
/// brim).
fn sunk(full: f32) -> f32 {
    if full > 0.0 {
        -6.0 * (1.0 + 0.62 * full.min(1.0).powi(4)).log2()
    } else {
        0.0
    }
}

impl Bank {
    /// A note's own bend (its water in it), level and timbre at frame `at`.
    fn shade(&self, cx: &Run<'_>, occ: Occurrence, at: usize) -> (f32, f32, f32) {
        let (bend, level, timbre) = shade::<Bars>(cx, occ, at);
        let water = match self.holds {
            true => sunk(cx.note_value(occ, Bars::WATER).at(at)),
            false => 0.0,
        };
        (bend + water, level, timbre)
    }

    /// How hard a bow leans on a note's bar at frame `at`.
    fn leans(&self, cx: &Run<'_>, occ: Occurrence, at: usize) -> f32 {
        match self.bowed {
            true => cx.note_value(occ, Bars::BOW).at(at),
            false => 0.0,
        }
    }
}

impl Instrument for Bank {
    type Hit = Struck;

    fn most(&self) -> usize {
        self.bars.bars_total()
    }

    fn turn(&mut self, cx: &Run<'_>) {
        if self.motor {
            self.bars.motor(cx.value(Bars::MOTOR).at(0));
        }
    }

    /// (Its bar: struck again, the same bar takes the mallet.)
    fn key(&self, hit: &Struck) -> Option<i32> {
        Some(hit.pitch.round() as i32)
    }

    fn strike(&mut self, cx: &Run<'_>, hit: &Struck, on: On) {
        let (bend, level, timbre) = self.shade(cx, on.occ, on.at);
        let at = |port: Port<Bars, Ratio>| cx.note_value(on.occ, port).at(on.at);
        let stick = Stick {
            hard: at(Bars::HAMMER),
            weight: at(Bars::WEIGHT),
            place: at(Bars::PLACE),
            ring: at(Bars::RING),
            bow: self.leans(cx, on.occ, on.at),
        };
        self.bars.play_at(
            hit.stroke,
            dsp::hz(hit.pitch),
            on.velocity,
            HELD,
            Some(on.occ.0),
            (level, timbre, bend),
            stick,
        );
    }

    fn release(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize) {
        self.hold(cx, at);
        self.bars.release_owner(occ.0);
    }

    fn hold(&mut self, cx: &Run<'_>, at: usize) {
        for k in 0..self.bars.bars_total() {
            if let Some(held) = self.bars.held_by(k).map(Occurrence) {
                let (bend, level, timbre) = self.shade(cx, held, at);
                self.bars.express_bar(k, bend, level, timbre);
                self.bars
                    .lay_hand(k, cx.note_value(held, Bars::DAMP).at(at));
                self.bars.bow(k, self.leans(cx, held, at));
            }
        }
    }

    fn frame(&mut self) -> (f32, f32) {
        let y = self.bars.run();
        (y, y)
    }

    fn silent(&self) -> bool {
        self.bars.quiet()
    }
}
