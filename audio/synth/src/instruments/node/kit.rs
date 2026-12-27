//! The drum kits as a node: the stage kit, the tight kit, an 808 and a 909
//! ([`crate::instruments::storm::Kit`]), each a few of every piece taken in turn.
//!
//! **Hit:** a [`Stroke`]: a [`Drum`] (named words resolve to one before the
//! song sees them: [`Drum::named`]), tuned by semitones, and either one
//! stroke or a roll.
//!
//! **Ownership:** a stroke's sound is all in its start: its `Off` ends
//! nothing but a roll. Each drum is a few pieces struck in turn; one struck
//! again while it rings is struck as a drum is, its ring carried on from (no
//! note is lost: not a steal). Rolls are the pool: as many at once as the
//! song holds; a roll past that stops the oldest (a steal, counted). Choke
//! group: a closed hat chokes the open hat, and nothing else; a kick damps
//! the kick before it (the beater back on the head).
//!
//! **Order:** one-shots and roll strokes are struck by one path, in one
//! order a frame: the frame's `Off`s first (a roll's stroke due on the frame
//! its note ends is not struck), then the strokes due of the rolls already
//! under way (in the order they started), then the frame's notes in the order
//! the engine gives them, which is written order: by start, then by note id
//! (not the order the song was built in). A new roll strikes its first
//! stroke at its own note, in that order: an open-hat roll written before a
//! closed hat on one frame is choked by it.
//!
//! **Rolls:** stroke `k` of a roll falls `k / roll` seconds after its note's
//! start, rounded to a frame, each on its own frame wherever a slice ends,
//! until its `Off`; every second stroke is a little softer. A roll joined
//! late (a seek, a swap) is timed from its note's start, before the engine's
//! first frame if need be: its first stroke is the first whose rounded
//! deadline is at or after where it lands, struck on that frame. A roll is
//! 0.1 to 60 strokes a second (slower is refused, not raised), and never
//! more than one a frame: at a rate under 60 frames a second its strokes are
//! a frame apart.
//!
//! **Ports:** for the node, each group's level (dB) and tuning (semitones):
//! the kick, the snare (and its ghosts), the hats, the toms, the cymbals (the
//! ride, crashes and chinas) and the hands (claps, a timpani).
//!
//! **Outputs:** six stereo pairs, one a group in that order: route the kick
//! and the snare to buses of their own, the hats wide, the cymbals into a
//! room.

use crate::fx::desk::{Desk, Pump, Strip, Track};
use crate::instruments::storm::{self, Articulation, GROUPS, Group, Hit, Trims};
use crate::instruments::storm::{KETTLE, TOMS};
use crate::song::{
    Activity, Class, Db, Node, NodeRef, Occurrence, Prepare, Ratio, Run, Semitones, Shape,
    SongBuilder, What,
};

use super::trims::PieceTrims;
use super::{Outs, gain};

/// One drum of a kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drum {
    Kick,
    Snare,
    /// A soft snare stroke, a ghost note.
    Ghost,
    Clap,
    Hat,
    OpenHat,
    Ride,
    Crash,
    China,
    /// A cowbell, at its mouth.
    Cowbell,
    /// An agogo's high bell.
    Agogo,
    HighTom,
    MidTom,
    FloorTom,
    Timpani,
}

/// Each drum's words: the name a writer may give it (the first its own).
const WORDS: &[(Drum, &[&str])] = &[
    (Drum::Kick, &["k", "kick", "ak", "boom"]),
    (Drum::Snare, &["s", "snare", "as"]),
    (Drum::Ghost, &["g", "ghost", "ag"]),
    (Drum::Clap, &["cl", "clap"]),
    (Drum::Hat, &["h", "hat", "sh"]),
    (Drum::OpenHat, &["o", "open"]),
    (Drum::Ride, &["rd", "ride", "ar"]),
    (Drum::Crash, &["cr", "crash"]),
    (Drum::China, &["ch", "china"]),
    (Drum::Cowbell, &["c", "cowbell"]),
    (Drum::Agogo, &["agogo"]),
    (Drum::HighTom, &["t1"]),
    (Drum::MidTom, &["t2"]),
    (Drum::FloorTom, &["t3", "war"]),
    (Drum::Timpani, &["timp"]),
];

impl Drum {
    pub const ALL: [Drum; 15] = [
        Drum::Kick,
        Drum::Snare,
        Drum::Ghost,
        Drum::Clap,
        Drum::Hat,
        Drum::OpenHat,
        Drum::Ride,
        Drum::Crash,
        Drum::China,
        Drum::Cowbell,
        Drum::Agogo,
        Drum::HighTom,
        Drum::MidTom,
        Drum::FloorTom,
        Drum::Timpani,
    ];

    /// The drum a word names, if any.
    pub fn named(word: &str) -> Option<Drum> {
        WORDS
            .iter()
            .find(|(_, words)| words.contains(&word))
            .map(|(d, _)| *d)
    }

    /// Its own word.
    pub fn word(self) -> &'static str {
        WORDS
            .iter()
            .find(|(d, _)| *d == self)
            .and_then(|(_, w)| w.first().copied())
            .unwrap_or("")
    }

    /// The group whose output and trims it sounds in.
    pub fn group(self) -> Group {
        Group::of(self.hit())
    }

    /// The kit's stroke for it.
    fn hit(self) -> Hit {
        let [high, middle, floor] = TOMS;
        match self {
            Drum::Kick => Hit::Kick,
            Drum::Snare => Hit::Snare,
            Drum::Ghost => Hit::Ghost,
            Drum::Clap => Hit::Clap,
            Drum::Hat => Hit::Hat,
            Drum::OpenHat => Hit::OpenHat,
            Drum::Ride => Hit::Ride,
            Drum::Crash => Hit::Crash,
            Drum::China => Hit::China,
            Drum::Cowbell => Hit::Cowbell,
            Drum::Agogo => Hit::Agogo,
            Drum::HighTom => Hit::Tom(high),
            Drum::MidTom => Hit::Tom(middle),
            Drum::FloorTom => Hit::Tom(floor),
            Drum::Timpani => Hit::Timpani(KETTLE),
        }
    }
}

/// What a kit is asked to play: a drum, tuned by `tune` semitones, struck
/// once (`roll` 0) or rolled at `roll` strokes a second until the note ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub drum: Drum,
    pub tune: f32,
    pub roll: f32,
}

impl Stroke {
    /// One stroke of `drum`, at its own tuning.
    pub fn of(drum: Drum) -> Stroke {
        Stroke {
            drum,
            tune: 0.0,
            roll: 0.0,
        }
    }

    /// The drum a word names, struck once.
    pub fn named(word: &str) -> Option<Stroke> {
        Drum::named(word).map(Stroke::of)
    }

    pub fn tuned(self, tune: f32) -> Stroke {
        Stroke { tune, ..self }
    }

    /// Rolled at `per_second` strokes a second for as long as it is held.
    pub fn roll(self, per_second: f32) -> Stroke {
        Stroke {
            roll: per_second,
            ..self
        }
    }
}

/// The most strokes a second a roll takes (a buzz roll's).
pub const MOST_ROLL: f32 = 60.0;
/// The fewest strokes a second a roll takes: slower is refused, not raised.
pub const LEAST_ROLL: f32 = 0.1;
/// The most strokes of one roll struck on one frame, and the most steps the
/// search for a late roll's first stroke takes each way.
const MOST_DUE: usize = 64;
const MOST_SEARCH: usize = 4_096;

/// Which kit a preset is made as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitSound {
    Stage,
    Tight,
    Metal,
    Garage,
    Studio,
    Tr808,
    Tr909,
    LowClap,
    DullHat,
}

impl KitSound {
    /// The kit, at `rate`, its noise from `seed`.
    fn make(self, rate: f32, seed: u32) -> storm::Kit {
        match self {
            KitSound::Stage => storm::Kit::new(rate, seed),
            KitSound::Tight => storm::Kit::tight(rate, seed),
            KitSound::Metal => storm::Kit::metal(rate, seed),
            KitSound::Garage => storm::Kit::garage(rate, seed),
            KitSound::Studio => storm::Kit::studio(rate, seed),
            KitSound::Tr808 => storm::Kit::tr808(rate, seed),
            KitSound::Tr909 => storm::Kit::tr909(rate, seed),
            KitSound::LowClap => storm::Kit::low_clap(rate, seed),
            KitSound::DullHat => storm::Kit::dull_hat(rate, seed),
        }
    }
}

/// A kit's preset: its name, its description, and the kit it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KitPreset {
    pub name: &'static str,
    pub says: &'static str,
    pub sound: KitSound,
}

pub const STAGE: KitPreset = KitPreset {
    name: "kit",
    says: "a big acoustic kit: a deep 22-inch kick, a warm maple snare, singing toms and B20 cymbals",
    sound: KitSound::Stage,
};

pub const TIGHT: KitPreset = KitPreset {
    name: "tight kit",
    says: "a dry acoustic kit for a dense mix: a damped 20-inch kick, crisp 13-inch snare and fast cymbals",
    sound: KitSound::Tight,
};

pub const METAL: KitPreset = KitPreset {
    name: "metal kit",
    says: "a modern metal kit: a fast double-kick cannon, cracking brass snare, pitch-gliding toms and bright cutting cymbals",
    sound: KitSound::Metal,
};

pub const GARAGE: KitPreset = KitPreset {
    name: "garage kit",
    says: "a raw garage kit: an un-pillowed booming kick, deep loose-wire snare, open toms and dark sloshy cymbals",
    sound: KitSound::Garage,
};

pub const STUDIO: KitPreset = KitPreset {
    name: "studio kit",
    says: "a warm studio jazz-funk kit: a round felt kick, woody silky snare, melodic toms and dark complex cymbals",
    sound: KitSound::Studio,
};

pub const TR808: KitPreset = KitPreset {
    name: "808",
    says: "the 808's circuits: a booming kick, six squares for its metal",
    sound: KitSound::Tr808,
};

pub const TR909: KitPreset = KitPreset {
    name: "909",
    says: "the 909's circuits: a swept punchy kick, a dry snare",
    sound: KitSound::Tr909,
};

pub const LOW_CLAP: KitPreset = KitPreset {
    name: "low clap",
    says: "a dark low-pitched 808 clap and snare: thick mid body, no harsh fizz",
    sound: KitSound::LowClap,
};

pub const DULL_HAT: KitPreset = KitPreset {
    name: "dull hat",
    says: "a muted dark hi-hat plate: low shimmer, short tight decay, no sizzle",
    sound: KitSound::DullHat,
};

pub const PRESETS: &[KitPreset] = &[STAGE, TIGHT, METAL, GARAGE, STUDIO, TR808, TR909];

impl KitPreset {
    pub fn named(name: &str) -> Option<&'static KitPreset> {
        PRESETS.iter().find(|p| p.name == name)
    }

    /// Whether its kick is heard by its beater's click (a law measures it).
    pub fn clicks(self) -> bool {
        self.sound == KitSound::Metal
    }

    /// Whether this preset is an acoustic kit (with skins, cymbals and overhead mics)
    /// rather than a drum machine.
    pub fn is_acoustic(self) -> bool {
        matches!(
            self.sound,
            KitSound::Stage
                | KitSound::Tight
                | KitSound::Metal
                | KitSound::Garage
                | KitSound::Studio
        )
    }
}

/// A kit node: a preset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kit {
    pub preset: KitPreset,
    pub seed: u32,
    /// Each drum's own level and tuning ([`Kit::trim`]), by its place in
    /// [`Drum::ALL`].
    pub trims: PieceTrims,
}

impl Kit {
    pub fn new(preset: KitPreset) -> Kit {
        Kit {
            preset,
            seed: 0x0D_EAD,
            trims: PieceTrims::NONE,
        }
    }

    /// The same kit with its drum `piece` (its word, "k", or its name,
    /// "kick") at `db` and tuned `semitones`; refused for a drum it has
    /// not.
    pub fn trim(self, piece: &str, db: f32, semitones: f32) -> Result<Kit, String> {
        let word = crate::instruments::KIT_PIECES
            .iter()
            .find(|(w, n)| *w == piece || *n == piece)
            .map_or(piece, |(w, _)| *w);
        let at = (Drum::named(word))
            .and_then(|d| Drum::ALL.iter().position(|x| *x == d))
            .ok_or_else(|| format!("the {} has no \"{piece}\"", self.preset.name))?;
        Ok(Kit {
            trims: self.trims.set(at, piece, db, semitones)?,
            ..self
        })
    }

    pub fn named(name: &str) -> Option<Kit> {
        KitPreset::named(name).map(|p| Kit::new(*p))
    }

    pub fn seed(self, seed: u32) -> Kit {
        Kit { seed, ..self }
    }

    /// The first of the output pair `group` sounds on.
    pub fn output(group: Group) -> u16 {
        2 * group as u16
    }
}

/// Whether a stroke is a kick's: what a kick presses ([`crate::fx::desk::Pump`]).
pub fn kicks(stroke: &Stroke) -> bool {
    stroke.drum == Drum::Kick
}

/// A bass's pump by `k`'s kicks: pressed by each kick by 0.6 of its
/// velocity, let go over 0.2 s (a ducker's own release).
pub fn kick_pump(k: NodeRef<Kit>) -> Pump<Kit> {
    Pump {
        by: k,
        when: kicks,
        depth: 0.6,
        release: 0.2,
    }
}

/// A kit's strips, one a group (each with one owner).
pub struct Strips {
    pub kick: Strip,
    pub snare: Strip,
    pub hats: Strip,
    pub toms: Strip,
    pub cymbals: Strip,
    pub hands: Strip,
}

/// Kit `k` through `desk`: a strip a group, as `track` says for it, made in
/// the order of [`Group::ALL`].
pub fn mixed(
    desk: &Desk,
    s: &mut SongBuilder,
    k: NodeRef<Kit>,
    track: impl Fn(Group) -> Track,
) -> Strips {
    let mut strip = |group: Group| {
        let o = Kit::output(group);
        desk.track(s, k.channels(o, o + 1), track(group))
    };
    Strips {
        kick: strip(Group::Kick),
        snare: strip(Group::Snare),
        hats: strip(Group::Hats),
        toms: strip(Group::Toms),
        cymbals: strip(Group::Cymbals),
        hands: strip(Group::Hands),
    }
}

/// Frames a stroke rings after its note ends, at the highest rate a song is
/// made at: a crash's tail.
const TAIL: u32 = 4 * 96_000;

impl Kit {
    /// Each group's level port, in [`Group`] order.
    pub const LEVELS: [crate::song::Port<Kit, crate::song::Db>; GROUPS] = [
        Kit::KICK_LEVEL,
        Kit::SNARE_LEVEL,
        Kit::HATS_LEVEL,
        Kit::TOMS_LEVEL,
        Kit::CYMBALS_LEVEL,
        Kit::HANDS_LEVEL,
    ];
}

crate::song::kind!(Kit {
    hit: Stroke,
    ports: {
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
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        // Expressive per-strike ports (read where each stroke lands):
        PLACE: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "strike",
        DAMP: Ratio = Strike(0.0, 1.0, 0.0) [Timbre] as "damp",
        HAMMER: Ratio = Strike(0.25, 2.5, 1.0) [Timbre] as "hammer",
        RING: Ratio = Strike(0.25, 2.5, 1.0) [Timbre] as "ring",
        ATTACK: Ratio = Strike(-1.0, 1.0, 0.0) [Attack] as "attack",
        TUNE: Semitones = Strike(-12.0, 12.0, 0.0) [Pitch] as "tune",
        // Expressive moving ports (cymbal/drum choke, hi-hat pedal, snare wires, overhead mics, patina age, preamp drive):
        CHOKE: Ratio = Held(0.0, 1.0, 0.0) [Timbre] as "choke": "a hand grabbing the cymbal or head: 0 rings on, 1 stops it",
        PEDAL: Ratio = Block(-1.0, 1.0, -1.0) [Timbre] as "hat-open" own 0.0 "closed on a hat, open on an open hat": "how open the hi-hat is: 0 tight shut, 1 wide open",
        WIRES: Ratio = Block(0.0, 2.0, 1.0) [Timbre] as "wires": "how hard the snare wires rattle: 0 off, 1 its own, 2 loose and heavy",
        OVERHEAD: Ratio = Block(0.0, 2.0, 1.0) [Space] as "overhead": "how much of the microphones over the kit is heard: 0 close alone, 1 its own, 2 far",
        AGE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "age",
        DRIVE: Db = Block(0.0, 18.0, 0.0) [Drive] as "drive",
    },
    shape: |_| Shape {
        audio_out: 2 * GROUPS as u16,
        tail: TAIL,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |k, prep| KitNode::new(k, prep),
    playable: |s| {
        s.tune.is_finite()
            && (-24.0..=24.0).contains(&s.tune)
            && s.roll.is_finite()
            && (s.roll == 0.0 || (LEAST_ROLL..=MOST_ROLL).contains(&s.roll))
    },
});

/// A roll under way: its note, its stroke, where its stroke 0 is (the
/// engine frame the note started on, before the engine's first frame where
/// it was joined late: signed), the frames between strokes, and which stroke
/// comes next.
#[derive(Clone, Copy)]
struct Roll {
    occ: Occurrence,
    hit: Hit,
    pitch: f32,
    vel: f32,
    /// Its drum's own level (a gain: the kit's trim).
    trim: f32,
    art: Articulation,
    origin: i128,
    every: f64,
    k: u64,
}

impl Roll {
    /// Frames from the note's start to stroke `k`: `k` intervals, rounded.
    fn offset(&self, k: u64) -> i128 {
        (k as f64 * self.every).round() as i128
    }

    /// The engine frame its next stroke is due on.
    fn due(&self) -> i128 {
        self.origin + self.offset(self.k)
    }

    /// Its next stroke, if it is due by frame `t`: struck (every second
    /// one a little softer), and the one after made next.
    fn strike_due(&mut self, kit: &mut storm::Kit, t: i128, level: f32) {
        // (Strokes are at least a frame apart, so one is due a frame once a
        // roll has landed; the bound only keeps a frame's work bounded
        // whatever its numbers.)
        for _ in 0..MOST_DUE {
            if self.due() > t {
                break;
            }
            let soft = if self.k % 2 == 1 { 0.88 } else { 1.0 };
            kit.hit_styled(
                self.hit,
                self.vel * soft,
                0,
                self.pitch,
                level * self.trim,
                self.art,
            );
            self.k = self.k.saturating_add(1);
        }
    }

    /// The first stroke whose rounded frame from the note's start is at or
    /// after `late` frames into it (where a roll joined late lands). Found
    /// from the quotient and stepped at most [`MOST_SEARCH`] each way: in
    /// `f64` far into a song the product steps in coarse grains, never
    /// round for ever.
    fn first_at_or_after(&mut self, late: u64) {
        let late_frames = i128::from(late);
        self.k = (late as f64 / self.every).floor() as u64;
        for _ in 0..MOST_SEARCH {
            if self.k == 0 || self.offset(self.k - 1) < late_frames {
                break;
            }
            self.k -= 1;
        }
        for _ in 0..MOST_SEARCH {
            if self.offset(self.k) >= late_frames {
                break;
            }
            self.k = self.k.saturating_add(1);
        }
    }
}

const MOST_HELD: usize = 16;

struct KitNode {
    kit: storm::Kit,
    template: storm::Kit,
    rate: f32,
    rolls: Vec<Roll>,
    /// Currently held notes tracked for the `CHOKE` Held port (fixed-size, zero alloc).
    held: [Option<(Occurrence, Group, bool)>; MOST_HELD],
    /// The most rolls it holds at once: the song's pool.
    pool: usize,
    trims: [f32; 2 * GROUPS],
    pedal: f32,
    wires: f32,
    overhead: f32,
    age: f32,
    drive: f32,
    /// Each drum's own trim.
    pieces: PieceTrims,
    out: Outs<{ 2 * GROUPS }>,
}

impl KitNode {
    fn new(k: &Kit, prep: Prepare) -> KitNode {
        let kit = k.preset.sound.make(prep.rate as f32, k.seed);
        let template = kit.template();
        KitNode {
            kit,
            template,
            rate: prep.rate as f32,
            rolls: Vec::with_capacity(prep.pool.max(1)),
            held: [None; MOST_HELD],
            pool: prep.pool.max(1),
            trims: [0.0; 2 * GROUPS],
            pedal: -1.0,
            wires: 1.0,
            overhead: 1.0,
            age: 0.0,
            drive: 0.0,
            pieces: k.trims,
            out: Outs::new(),
        }
    }
}

/// A tuning in semitones as a ratio.
fn ratio(semitones: f32) -> f32 {
    if semitones.is_finite() {
        2f32.powf(semitones / 12.0)
    } else {
        1.0
    }
}

impl Node for KitNode {
    fn reset(&mut self) {
        self.kit.restore(&self.template);
        self.rolls.clear();
        self.held = [None; MOST_HELD];
        self.trims = [0.0; 2 * GROUPS];
        self.pedal = -1.0;
        self.wires = 1.0;
        self.overhead = 1.0;
        self.age = 0.0;
        self.drive = 0.0;
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let ports = Kit::LEVELS;
        let tunes = [
            Kit::KICK_TUNE,
            Kit::SNARE_TUNE,
            Kit::HATS_TUNE,
            Kit::TOMS_TUNE,
            Kit::CYMBALS_TUNE,
            Kit::HANDS_TUNE,
        ];
        let mut trims = [0.0f32; 2 * GROUPS];
        for (t, p) in trims.iter_mut().zip(ports) {
            *t = cx.value(p).at(0);
        }
        for (t, p) in trims.iter_mut().skip(GROUPS).zip(tunes) {
            *t = cx.value(p).at(0);
        }
        if trims.map(f32::to_bits) != self.trims.map(f32::to_bits) {
            self.trims = trims;
            let (levels, tunings) = trims.split_at(GROUPS);
            let mut t = Trims::NONE;
            for (x, db) in t.level.iter_mut().zip(levels) {
                *x = gain(*db);
            }
            for (x, st) in t.tune.iter_mut().zip(tunings) {
                *x = ratio(*st);
            }
            self.kit.trim(t);
        }
        let pedal = cx.value(Kit::PEDAL).at(0);
        if pedal.to_bits() != self.pedal.to_bits() {
            self.pedal = pedal;
            self.kit.set_pedal(pedal);
        }
        let wires = cx.value(Kit::WIRES).at(0);
        if wires.to_bits() != self.wires.to_bits() {
            self.wires = wires;
            self.kit.set_wires(wires);
        }
        let overhead = cx.value(Kit::OVERHEAD).at(0);
        if overhead.to_bits() != self.overhead.to_bits() {
            self.overhead = overhead;
            self.kit.set_overhead(overhead);
        }
        let age = cx.value(Kit::AGE).at(0);
        if age.to_bits() != self.age.to_bits() {
            self.age = age;
            self.kit.set_age(age);
        }
        let drive = cx.value(Kit::DRIVE).at(0);
        if drive.to_bits() != self.drive.to_bits() {
            self.drive = drive;
            self.kit.set_drive(drive);
        }
        let now = i128::from(cx.now().0);
        let rate = self.rate;
        let mut steals = 0u32;
        let KitNode {
            kit,
            rolls,
            held,
            pool,
            pieces,
            out,
            ..
        } = self;
        let events = cx.events();
        let mut next = 0;
        for i in 0..cx.frames() {
            let t = now + i as i128;
            // This frame's events: a slice of the engine's, in its order.
            let from = next;
            while events.get(next).is_some_and(|e| e.at as usize <= i) {
                next += 1;
            }
            let here = events.get(from..next).unwrap_or(&[]);
            // The one order of a frame: its `Off`s (a roll's stroke due on
            // the frame its note ends is not struck), then the strokes due
            // of the rolls already under way (in the order they started),
            // then its notes as the engine gives them (written order: by
            // start, then by note id), a roll striking its first stroke at
            // its own note.
            for e in here {
                if e.what == What::Off {
                    rolls.retain(|r| r.occ != e.occ);
                    for slot in held.iter_mut() {
                        if slot.is_some_and(|(o, _, _)| o == e.occ) {
                            *slot = None;
                        }
                    }
                }
            }
            for r in rolls.iter_mut() {
                let level = gain(cx.note_value(r.occ, Kit::GAIN).at(i));
                r.strike_due(kit, t, level);
            }
            for e in here {
                let What::On {
                    hit,
                    velocity,
                    elapsed,
                    ..
                } = e.what
                else {
                    continue;
                };
                let Some(s) = cx.hit::<Stroke>(hit) else {
                    continue;
                };
                let at = Drum::ALL.iter().position(|d| *d == s.drum).unwrap_or(0);
                let tune_port = cx.note_value(e.occ, Kit::TUNE).at(i);
                let (h, pitch) = (
                    s.drum.hit(),
                    ratio(s.tune + tune_port + pieces.semitones(at)),
                );
                let trim = pieces.gain(at);
                let level = gain(cx.note_value(e.occ, Kit::GAIN).at(i));
                let hammer = cx.note_value(e.occ, Kit::HAMMER).at(i);
                let bright = if hammer.is_finite() {
                    hammer.clamp(0.25, 2.5).log2().clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let strike = cx.note_value(e.occ, Kit::PLACE).at(i);
                let place = if !strike.is_finite() || strike.abs() < 1e-4 {
                    -1.0
                } else {
                    (0.5 - 0.5 * strike).clamp(0.0, 1.0)
                };
                let art = Articulation {
                    place,
                    damp: cx.note_value(e.occ, Kit::DAMP).at(i),
                    bright,
                    ring: cx.note_value(e.occ, Kit::RING).at(i),
                    attack: cx.note_value(e.occ, Kit::ATTACK).at(i),
                };
                if s.roll <= 0.0 {
                    kit.hit_styled(h, velocity, 0, pitch, level * trim, art);
                    if let Some(slot) = held.iter_mut().find(|x| x.is_none()) {
                        *slot = Some((e.occ, s.drum.group(), false));
                    }
                    continue;
                }
                // (At least a frame between strokes: a roll is never
                // faster than the frames it is played in.)
                let every = (f64::from(rate) / f64::from(s.roll.max(LEAST_ROLL))).max(1.0);
                let mut roll = Roll {
                    occ: e.occ,
                    hit: h,
                    pitch,
                    vel: velocity,
                    trim,
                    art,
                    origin: t - i128::from(elapsed),
                    every,
                    k: 0,
                };
                // (Joined late: the first stroke whose rounded frame is at
                // or after where it lands; those it missed are not struck.)
                roll.first_at_or_after(elapsed);
                if rolls.len() >= *pool && !rolls.is_empty() {
                    // (A full pool: the oldest roll stops, a steal.)
                    rolls.remove(0);
                    steals += 1;
                }
                roll.strike_due(kit, t, level);
                rolls.push(roll);
            }
            for slot in held.iter_mut() {
                if let Some((occ, group, choked)) = slot
                    && !*choked
                    && cx.note_value(*occ, Kit::CHOKE).at(i) > 0.5
                {
                    kit.choke_group(*group);
                    *choked = true;
                }
            }
            let groups = kit.run_groups();
            for (g, (l, r)) in groups.iter().enumerate() {
                out.put(2 * g, i, *l);
                out.put(2 * g + 1, i, *r);
            }
        }
        for _ in 0..steals {
            cx.steal();
        }
        self.out.send(cx);
        if self.rolls.is_empty() && self.kit.quiet() {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
