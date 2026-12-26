//! The plucked lutes and the struck bars and bells as single-instance
//! physical nodes.
//!
//! **Lutes** ([`dsp::Plucked`]: oud, kanun, tres, tambura): one persistent
//! body and set of physical courses under one hand (matching
//! [`super::nylon`]). **Hit:** a [`Plucked`]: a pitch and its [`Pluck`] (a
//! note, a tremolo, muted, over the fingerboard, by the bridge, a rest
//! stroke, an upstroke, a rasgueado; on a neck a slide or a hammer-on).
//! Notes on the same course replace what was sounding there; chords struck
//! on one frame strum across courses; a slide or hammer-on hands the nearest
//! ringing course within a hand's reach to the new note with no new stroke.
//! A lute with no neck refuses slides and hammer-ons when the song is built.
//! A note rings until its `Off`, then the hand stops its course.
//!
//! **Bars and bells** ([`dsp::Struck`]: marimba, vibes, glockenspiel,
//! balafon, the gamelan's bars and gongs, gong, tam-tam, bells, a bowl; a
//! Rhodes's tines through one shared tremolo, a music box's comb): one
//! persistent bank of bars/bells sharing one vibraphone motor shaft and one
//! Rhodes stereo tremolo. **Hit:** a [`Struck`]: a pitch and its [`Stroke`]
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
//! **Ports (both):** per note `PITCH` (semitones: a lute's finger slides; a
//! bar's ring is turned, every mode as one), `GAIN` (dB) and `TIMBRE` (-1
//! dark .. 1 bright).
//!
//! **Outputs:** one stereo pair (a Rhodes swung across it by its shared
//! tremolo).

use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL};
use super::{Listed, Outs, gain};
use crate::instruments::{Family as Group, Kind as Role};
use crate::song::{
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Semitones, Shape, What,
};
use dsp::{Idiophone, Lute, Neck, Pluck, Restore, Stick, Stroke, Tremolo};

/// What a note held until its `Off` is played as: longer than any song.
const HELD: u64 = u64::MAX / 4;

// ---- The lutes -------------------------------------------------------------

/// A lute's row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LutePreset {
    pub name: &'static str,
    pub says: &'static str,
    pub lute: Lute,
}

pub const OUD: LutePreset = LutePreset {
    name: "oud",
    says: "a fretless Arabic lute in paired strings: dark, dry, short",
    lute: Lute::OUD,
};
pub const KANUN: LutePreset = LutePreset {
    name: "kanun",
    says: "a lap harp, three strings a note: bright and shimmering",
    lute: Lute::KANUN,
};
pub const TRES: LutePreset = LutePreset {
    name: "tres",
    says: "a Cuban guitar in pairs, two of them octaves: bright",
    lute: Lute::TRES,
};
pub const TAMBURA: LutePreset = LutePreset {
    name: "tambura",
    says: "a bright Balkan long-necked lute in pairs of steel",
    lute: Lute::TAMBURA,
};

pub const LUTE_PRESETS: &[LutePreset] = &[OUD, KANUN, TRES, TAMBURA];

impl LutePreset {
    pub fn named(name: &str) -> Option<&'static LutePreset> {
        LUTE_PRESETS.iter().find(|p| p.name == name)
    }

    pub fn family(&self) -> Group {
        Group::Plucked
    }

    pub fn kind(&self) -> Role {
        Role::Lead
    }

    /// Whether it has a neck: a string to slide or hammer on.
    fn necked(&self) -> bool {
        !matches!(self.lute.neck(), Neck::Open(_))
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

    pub fn named(name: &str) -> Option<Lutes> {
        LutePreset::named(name).map(|p| Lutes::new(*p))
    }
}

crate::song::kind!(Lutes {
    hit: Plucked,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A course stopped, a body ringing down: a low course longest.)
        tail: 8 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |l, prep| LutesNode::new(l, prep),
    playable: |p| p.pitch.is_finite() && (0.0..=127.0).contains(&p.pitch),
    plays: |l, p| {
        let (lo, hi) = l.preset.lute.range();
        let slides = matches!(p.pluck, Pluck::Slide | Pluck::Hammer);
        (lo..=hi).contains(&p.pitch) && (l.preset.necked() || !slides)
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
        ];
        if self.preset.necked() {
            hits.push(("slide", at(Pluck::Slide)));
            hits.push(("hammer", at(Pluck::Hammer)));
        }
        hits
    }

    fn range(&self) -> (f32, f32) {
        self.preset.lute.range()
    }

    fn mono(&self) -> bool {
        false
    }

    fn legato(&self, hit: &Plucked) -> bool {
        matches!(hit.pluck, Pluck::Slide | Pluck::Hammer)
    }

    /// Physical course for `hit`: on a necked lute, the highest course
    /// whose open pitch lies at or under `hit.pitch`; on an open-string
    /// instrument (kanun), one course per pitch.
    fn string(&self, hit: &Plucked) -> Option<i32> {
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

/// One persistent lute node backed by a single [`dsp::Plucked`].
pub struct LutesNode {
    lute: dsp::Plucked,
    made: dsp::Plucked,
    silent: u32,
    settled: bool,
    out: Outs<2>,
}

impl LutesNode {
    fn new(l: &Lutes, prep: Prepare) -> LutesNode {
        let mut lute = dsp::Plucked::new(prep.rate as f32, l.preset.lute, l.seed);
        lute.hand(prep.pool);
        LutesNode {
            made: lute.clone(),
            lute,
            silent: 0,
            settled: true,
            out: Outs::new(),
        }
    }
}

/// A lute note's own bend, linear gain, and timbre at frame `at`.
fn lute_shade(cx: &Run<'_>, occ: Occurrence, at: usize) -> (f32, f32, f32) {
    let pitch = cx.note_value(occ, Lutes::PITCH).at(at);
    let level = gain(cx.note_value(occ, Lutes::GAIN).at(at));
    let timbre = cx.note_value(occ, Port::<Lutes, Ratio>::new(2)).at(at);
    (pitch, level, timbre)
}

/// Applies per-note expression to every course held by `owner` (or all held courses).
fn express_lute(lute: &mut dsp::Plucked, cx: &Run<'_>, owner: Option<u64>, at: usize) {
    for k in 0..lute.courses_total() {
        let Some(held) = lute.held_by(k) else {
            continue;
        };
        if owner.is_none_or(|o| o == held) {
            let (pitch, level, timbre) = lute_shade(cx, Occurrence(held), at);
            lute.express_course(k, pitch, level, timbre);
        }
    }
}

impl Node for LutesNode {
    fn reset(&mut self) {
        self.lute.restore(&self.made);
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        let mut steals = 0u32;
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                match e.what {
                    What::On { hit, velocity, .. } => {
                        let Some(p) = cx.hit::<Plucked>(hit) else {
                            continue;
                        };
                        self.settled = false;
                        let (bend, level, timbre) = lute_shade(cx, e.occ, i);
                        let hz = dsp::hz(p.pitch);
                        let owner = Some(e.occ.0);
                        let shade = (level, timbre, bend);
                        self.lute.play_at(p.pluck, hz, velocity, HELD, owner, shade);
                    }
                    What::Off => {
                        express_lute(&mut self.lute, cx, Some(e.occ.0), i);
                        self.lute.release_note(e.occ.0);
                    }
                    What::Onset { .. } => {}
                }
            }
            express_lute(&mut self.lute, cx, None, i);
            let y = if self.settled { 0.0 } else { self.lute.run() };
            if !self.settled {
                let quiet = y.abs() < SETTLE_LEVEL && self.lute.quiet();
                self.silent = if quiet {
                    self.silent.saturating_add(1)
                } else {
                    0
                };
                if self.silent >= SETTLE_FRAMES {
                    self.lute.restore(&self.made);
                    (self.silent, self.settled) = (0, true);
                }
            }
            self.out.put(0, i, y);
            self.out.put(1, i, y);
        }
        steals = steals.saturating_add(self.lute.steals());
        for _ in 0..steals {
            cx.steal();
        }
        self.out.send(cx);
        if self.settled {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}

// ---- The bars and bells ------------------------------------------------------

/// A struck row: its name, family, band role, description, body, the
/// stroke its plain note is, and the tremolo it is heard through if any
/// (rate in Hz, depth).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StruckPreset {
    pub name: &'static str,
    pub family: Group,
    pub kind: Role,
    pub says: &'static str,
    pub body: Idiophone,
    pub plain: Stroke,
    pub tremolo: Option<(f32, f32)>,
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
        tremolo: None,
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
/// A Suitcase Rhodes: its tines and pickups, its stereo tremolo a little
/// under five times a second, half way.
pub const EPIANO: StruckPreset = StruckPreset {
    name: "epiano",
    family: Group::Keys,
    kind: Role::Chords,
    says: "electric piano: struck tines that bark played hard, tremolo",
    body: Idiophone::TINE,
    plain: Stroke::Note,
    tremolo: Some((4.6, 0.5)),
};
pub const WORN_KEYS: StruckPreset = StruckPreset {
    name: "worn keys",
    family: Group::Keys,
    kind: Role::Chords,
    says: "worn dark electric piano: soft felt hammer, warm pickup, slow tremolo",
    body: Idiophone::WORN_KEYS,
    plain: Stroke::Note,
    tremolo: Some((2.8, 0.35)),
};
/// A music box's comb, each tooth stopped by its damper when its note is
/// over.
pub const MUSIC_BOX: StruckPreset = StruckPreset {
    name: "music box",
    family: Group::Keys,
    kind: Role::Colour,
    says: "tiny metal teeth plucked: a high, sweet chime",
    body: Idiophone::TOOTH,
    plain: Stroke::Damped,
    tremolo: None,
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
    EPIANO,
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

    pub fn named(name: &str) -> Option<&'static StruckPreset> {
        STRUCK_PRESETS.iter().find(|p| p.name == name)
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

    pub fn named(name: &str) -> Option<Bars> {
        StruckPreset::named(name).map(|p| Bars::new(*p))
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
    make: |b, prep| BarsNode::new(b, prep),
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

/// One persistent bars-and-bells node backed by a single [`dsp::Struck`]
/// and optional shared stereo [`Tremolo`].
pub struct BarsNode {
    /// Which of the words that not all have this one has: it holds water, it
    /// has a motor, a bow is drawn on it.
    holds: bool,
    motor: bool,
    bowed: bool,
    struck: dsp::Struck,
    made: dsp::Struck,
    tremolo: Option<Tremolo>,
    tremolo_made: Option<Tremolo>,
    silent: u32,
    settled: bool,
    out: Outs<2>,
}

impl BarsNode {
    fn new(b: &Bars, prep: Prepare) -> BarsNode {
        let rate = prep.rate as f32;
        let mut struck = dsp::Struck::new(rate, b.preset.body, b.seed);
        struck.hand(prep.pool);
        let tremolo = b
            .preset
            .tremolo
            .map(|(hz, depth)| Tremolo::new(rate, hz, depth));
        BarsNode {
            holds: b.preset.turns("water"),
            motor: b.preset.turns("tremolo-speed"),
            bowed: b.preset.turns("bow"),
            made: struck.clone(),
            struck,
            tremolo_made: tremolo,
            tremolo,
            silent: 0,
            settled: true,
            out: Outs::new(),
        }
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

/// A bar note's own bend, linear gain, and timbre at frame `at`.
fn bar_shade(cx: &Run<'_>, occ: Occurrence, at: usize, holds: bool) -> (f32, f32, f32) {
    let water = match holds {
        true => sunk(cx.note_value(occ, Bars::WATER).at(at)),
        false => 0.0,
    };
    let pitch = cx.note_value(occ, Bars::PITCH).at(at) + water;
    let level = gain(cx.note_value(occ, Bars::GAIN).at(at));
    let timbre = cx.note_value(occ, Port::<Bars, Ratio>::new(2)).at(at);
    (pitch, level, timbre)
}

/// Applies per-note expression to every bar held by `owner` (or all held
/// bars); `holds` water and is `bowed` if it can be.
fn express_bars(
    struck: &mut dsp::Struck,
    cx: &Run<'_>,
    owner: Option<u64>,
    at: usize,
    (holds, bowed): (bool, bool),
) {
    for k in 0..struck.bars_total() {
        let Some(held) = struck.held_by(k) else {
            continue;
        };
        if owner.is_none_or(|o| o == held) {
            let (pitch, level, timbre) = bar_shade(cx, Occurrence(held), at, holds);
            struck.express_bar(k, pitch, level, timbre);
            struck.lay_hand(k, cx.note_value(Occurrence(held), Bars::DAMP).at(at));
            if bowed {
                struck.bow(k, cx.note_value(Occurrence(held), Bars::BOW).at(at));
            }
        }
    }
}

impl Node for BarsNode {
    fn reset(&mut self) {
        self.struck.restore(&self.made);
        self.tremolo.restore(&self.tremolo_made);
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        let mut steals = 0u32;
        let has = (self.holds, self.bowed);
        if self.motor {
            self.struck.motor(cx.value(Bars::MOTOR).at(0));
        }
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                match e.what {
                    What::On { hit, velocity, .. } => {
                        let Some(s) = cx.hit::<Struck>(hit) else {
                            continue;
                        };
                        self.settled = false;
                        let (pitch, level, timbre) = bar_shade(cx, e.occ, i, has.0);
                        let stick = Stick {
                            hard: cx.note_value(e.occ, Bars::HAMMER).at(i),
                            weight: cx.note_value(e.occ, Bars::WEIGHT).at(i),
                            place: cx.note_value(e.occ, Bars::PLACE).at(i),
                            ring: cx.note_value(e.occ, Bars::RING).at(i),
                            bow: match self.bowed {
                                true => cx.note_value(e.occ, Bars::BOW).at(i),
                                false => 0.0,
                            },
                        };
                        self.struck.play_at(
                            s.stroke,
                            dsp::hz(s.pitch),
                            velocity,
                            HELD,
                            Some(e.occ.0),
                            (level, timbre, pitch),
                            stick,
                        );
                    }
                    What::Off => {
                        express_bars(&mut self.struck, cx, Some(e.occ.0), i, has);
                        self.struck.release_owner(e.occ.0);
                    }
                    What::Onset { .. } => {}
                }
            }
            express_bars(&mut self.struck, cx, None, i, has);
            let (l, r) = if self.settled {
                (0.0, 0.0)
            } else {
                let y = self.struck.run();
                match &mut self.tremolo {
                    Some(t) => t.run(y),
                    None => (y, y),
                }
            };
            if !self.settled {
                let quiet = l.abs() < SETTLE_LEVEL && r.abs() < SETTLE_LEVEL && self.struck.quiet();
                self.silent = if quiet {
                    self.silent.saturating_add(1)
                } else {
                    0
                };
                if self.silent >= SETTLE_FRAMES {
                    self.struck.restore(&self.made);
                    self.tremolo.restore(&self.tremolo_made);
                    (self.silent, self.settled) = (0, true);
                }
            }
            self.out.put(0, i, l);
            self.out.put(1, i, r);
        }
        steals = steals.saturating_add(self.struck.steals());
        for _ in 0..steals {
            cx.steal();
        }
        self.out.send(cx);
        if self.settled {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
