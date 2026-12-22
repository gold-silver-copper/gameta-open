//! Who writes and plays a game's songs, and the songs they write.
//!
//! A [`Band`] is a composer and a player for each of the five chairs. The
//! composers ([`DUNGEON_SYNTH`], [`BLACK_METAL`], [`BAROQUE`]) delegate
//! planning and arrangement to [`crate::pattern::tower`], and the band's
//! chairs perform the arrangement via [`crate::pattern::tower::Band::perform`].
//! Any player plays any composer's songs, so a game may sit one genre's
//! player in another's band.
//!
//! Every song is written as a `pattern` score and lowered by its one
//! lowering to a mixed song, each part's level on a live word: the door
//! moves those as the game's intensity says. A song is a function of its
//! band, its seed and what the game had said when it was written (the
//! speed, a tempo to keep): written again, it is the same song.

use crate::door::{CHAIRS, chair};
use crate::pattern::form::Line;
use crate::pattern::line::Line as MusicLine;
use crate::pattern::lower::{Tapes, lower_for_door};
use crate::pattern::score::{Desk, Harmonized, Part, Score, Strip};
use crate::pattern::time::Refused;
use crate::pattern::tower::genre::{FormSpec, GenreSpec, HarmonySpec, Modulation};
use crate::pattern::tower::{
    Arrangement, Band as TowerBand, GuitarPlayer, KitPlayer, ListedPlayer, PadPlayer, Report,
    Scale as TowerScale, catalog, compose,
};
use std::collections::HashSet;
use synth::fx::desk::{Space, Track};
use synth::instruments::Kind as RoleKind;
use synth::instruments::node::{
    Band as Keys, Drum, Guitar, Listed, ModelKit, PipePads, PipePedal, Strings, band, bowed,
    guitar, kit, levels, pad,
};
use synth::song::{Port, Semitones};

/// How far the tempo goes from the song's own with [`crate::door::Param::Speed`],
/// as a share of it, either way.
pub const SWING: f32 = 0.15;

/// A seven-note scale: its name and its steps above the key, in semitones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scale {
    pub name: &'static str,
    pub steps: [i32; 7],
}

impl Scale {
    pub const AEOLIAN: Scale = Scale::of("aeolian", [0, 2, 3, 5, 7, 8, 10]);
    pub const DORIAN: Scale = Scale::of("dorian", [0, 2, 3, 5, 7, 9, 10]);
    pub const PHRYGIAN: Scale = Scale::of("phrygian", [0, 1, 3, 5, 7, 8, 10]);
    pub const HARMONIC_MINOR: Scale = Scale::of("harmonic minor", [0, 2, 3, 5, 7, 8, 11]);
    pub const MAJOR: Scale = Scale::of("major", [0, 2, 4, 5, 7, 9, 11]);

    pub const fn of(name: &'static str, steps: [i32; 7]) -> Scale {
        Scale { name, steps }
    }
}

/// The little a game settles about every song of a band. The door's own
/// composers keep all of it; breakcore keeps the tempi as nearly as the
/// songs it draws come (its key and scale are its world's).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Setting {
    /// The tempi its songs are written between, quarter notes a minute.
    pub tempo: Option<(f32, f32)>,
    /// The key, as a pitch class (0 is C).
    pub key: Option<i32>,
    pub scale: Option<Scale>,
}

/// The instrument a chair's hits sound on ([`crate::door::Music::hit`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    /// A kit of drums, by its name in the instruments' catalogue.
    Kit(&'static str),
    /// A pitched instrument of the band's keys, basses and leads, by name.
    Keys(&'static str),
}

impl Voice {
    pub fn name(&self) -> &'static str {
        match self {
            Voice::Kit(name) | Voice::Keys(name) => name,
        }
    }

    /// The drums a kit has, by what a player calls them ("kick", "crash",
    /// "kettle drum"): a drum's number ([`crate::door::Hit::drum`]) is its place
    /// here. None for a pitched voice.
    pub fn drums(&self) -> Vec<&'static str> {
        match self {
            Voice::Kit(name) => ModelKit::named(name).map_or(Vec::new(), |k| k.pieces()),
            Voice::Keys(_) => Vec::new(),
        }
    }

    /// The number of the drum called `name`, if the kit has one.
    pub fn drum(&self, name: &str) -> Option<u8> {
        let at = self.drums().iter().position(|d| *d == name)?;
        u8::try_from(at).ok()
    }
}

/// How a chair is played: what its player writes over a composer's song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hand {
    Silent,
    Kettle,
    Blast,
    Pedal,
    Picked,
    Continuo,
    Harpsichord,
    Tremolo,
    DarkPad,
    AirPad,
    OrganPad,
    Consort,
    Violin,
    LeadGuitar,
}

/// Who sits in a chair: what they are called, the instrument their hits
/// sound on, and (theirs alone) how they play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Player {
    pub name: &'static str,
    pub strikes: Voice,
    hand: Hand,
}

impl Player {
    const fn new(name: &'static str, strikes: Voice, hand: Hand) -> Player {
        Player {
            name,
            strikes,
            hand,
        }
    }

    /// Nobody: the chair has no note in any song, and a hit on it still
    /// sounds on `strikes`.
    pub const fn silent(name: &'static str, strikes: Voice) -> Player {
        Player::new(name, strikes, Hand::Silent)
    }
}

/// Who writes a band's songs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Composer {
    DungeonSynth,
    BlackMetal,
    Baroque,
}

/// A genre's own band: its composer and its five players, each in the
/// chair of its place ([`chair`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Genre {
    pub name: &'static str,
    pub composer: Composer,
    pub players: [Player; CHAIRS],
}

const KETTLES: Voice = Voice::Kit("kettle drums");

/// Slow modal marches: kettle drums, an organ's pedal, a harpsichord, dark
/// pads and a consort of viols with the theme.
pub const DUNGEON_SYNTH: Genre = Genre {
    name: "dungeon synth",
    composer: Composer::DungeonSynth,
    players: [
        Player::new("kettle drummer", KETTLES, Hand::Kettle),
        Player::new("organ pedal", Voice::Keys("picked bass"), Hand::Pedal),
        Player::new("harpsichord", Voice::Keys("harpsichord"), Hand::Harpsichord),
        Player::new("dark pad", Voice::Keys("clean keys"), Hand::DarkPad),
        Player::new("consort", Voice::Keys("square lead"), Hand::Consort),
    ],
};

/// Fast minor tremolo: a blasting kit, a picked bass, tremolo guitars, a
/// cold pad and a lead guitar with the theme.
pub const BLACK_METAL: Genre = Genre {
    name: "black metal",
    composer: Composer::BlackMetal,
    players: [
        Player::new("blast drummer", Voice::Kit("drum kit"), Hand::Blast),
        Player::new("bass", Voice::Keys("picked bass"), Hand::Picked),
        Player::new("tremolo guitars", Voice::Keys("saw pluck"), Hand::Tremolo),
        Player::new("cold pad", Voice::Keys("clean keys"), Hand::AirPad),
        Player::new("lead guitar", Voice::Keys("saw lead"), Hand::LeadGuitar),
    ],
};

/// A ritornello and its episodes: timpani, a cello's continuo, a
/// harpsichord, an organ and a violin.
pub const BAROQUE: Genre = Genre {
    name: "baroque",
    composer: Composer::Baroque,
    players: [
        Player::new("timpanist", KETTLES, Hand::Kettle),
        Player::new("continuo", Voice::Keys("picked bass"), Hand::Continuo),
        Player::new("harpsichord", Voice::Keys("harpsichord"), Hand::Harpsichord),
        Player::new("organ", Voice::Keys("clean keys"), Hand::OrganPad),
        Player::new("violin", Voice::Keys("square lead"), Hand::Violin),
    ],
};

/// Who writes and plays a game's songs, and the little a game settles
/// about them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub composer: Composer,
    /// Who sits in each chair, by the chair's number ([`chair`]).
    pub players: [Player; CHAIRS],
    /// What every song is held to: tempi, a key, a scale.
    pub setting: Setting,
    /// The intensity each chair comes in at, 0 to 1: below it the chair is
    /// out, fading in over the tenth under it. 0: it plays whatever the
    /// intensity; above 1: it never comes in. A section whose chairs are
    /// all out is still played by the one of them that joins first.
    pub joins: [f32; CHAIRS],
}

impl Band {
    /// `genre`'s own band: nothing settled, every chair in whatever the
    /// intensity.
    pub fn of(genre: &Genre) -> Band {
        Band {
            composer: genre.composer,
            players: genre.players,
            setting: Setting::default(),
            joins: [0.0; CHAIRS],
        }
    }

    /// The player of chair `chair` is `player` (a chair no band has:
    /// nothing).
    pub fn with(mut self, chair: usize, player: Player) -> Band {
        if let Some(seat) = self.players.get_mut(chair) {
            *seat = player;
        }
        self
    }

    /// Chair `chair` comes in at intensity `at`.
    pub fn joining(mut self, chair: usize, at: f32) -> Band {
        if let Some(joins) = self.joins.get_mut(chair) {
            *joins = at;
        }
        self
    }

    /// Borrow players for `chairs` from `genre`.
    pub fn borrow(mut self, genre: &Genre, chairs: &[usize]) -> Band {
        for &chair in chairs {
            if let Some(player) = genre.players.get(chair) {
                self = self.with(chair, *player);
            }
        }
        self
    }

    /// Silence every chair not listed in `chairs`.
    pub fn only_chairs(mut self, chairs: &[usize]) -> Band {
        for (chair, seat) in self.players.iter_mut().enumerate() {
            if !chairs.contains(&chair) {
                *seat = Player::silent("nobody", seat.strikes);
            }
        }
        self
    }

    /// Whether `other` writes the same songs: the same composer, players
    /// and setting (the joins are how a song is played, not what it is).
    pub fn writes_as(&self, other: &Band) -> bool {
        (self.composer, self.players, self.setting)
            == (other.composer, other.players, other.setting)
    }

    /// What song `seed` of this band is, at the song's own tempo: written
    /// and not made ready to play.
    pub fn write(&self, seed: u64) -> Result<Sheet, String> {
        self.own(seed, &Asked::default()).map(|x| x.1).map_err(said)
    }

    /// Song `seed` of this band as the door plays it: written, lowered and
    /// mixed (a worker's job).
    pub(crate) fn song(
        &self,
        seed: u64,
        asked: &Asked,
        tapes: &mut Tapes,
    ) -> Result<Written, String> {
        let (score, sheet, strikes) = self.own(seed, asked).map_err(said)?;
        let parts = score
            .parts()
            .iter()
            .map(|(name, p)| {
                let c = track_chair(name).unwrap_or(chair::PAD);
                (
                    c,
                    if matches!(p, Part::Kit(_)) {
                        60.0
                    } else {
                        90.0
                    },
                )
            })
            .collect();
        let song = lower_for_door(&score, &[], tapes).map_err(said)?;
        Ok(Written {
            song,
            sheet,
            parts,
            strikes,
        })
    }

    fn spec(&self, base: &GenreSpec, asked: &Asked) -> GenreSpec {
        let (lo, hi) = self.setting.tempo.unwrap_or(base.form.tempo);
        let speed = if asked.speed.is_finite() {
            asked.speed.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let tempo = match asked.tempo.filter(|t| t.is_finite() && *t > 0.0) {
            Some(t) => {
                let b = fold(t, 0.5 * (lo + hi)).round().clamp(40.0, 300.0);
                (b, b)
            }
            None => {
                let k = 1.0 + SWING * (2.0 * speed - 1.0);
                let a = (lo * k).clamp(40.0, 300.0);
                let b = (hi * k).clamp(40.0, 300.0);
                if a <= b { (a, b) } else { (b, a) }
            }
        };
        let key = self.setting.key.map_or(base.form.key, |k| {
            let pc = k.rem_euclid(12);
            (pc, pc)
        });
        let scales: &[TowerScale] = match self.setting.scale.and_then(tower_scale) {
            Some(TowerScale::Aeolian) => &[TowerScale::Aeolian],
            Some(TowerScale::Dorian) => &[TowerScale::Dorian],
            Some(TowerScale::Phrygian) => &[TowerScale::Phrygian],
            Some(TowerScale::HarmonicMinor) => &[TowerScale::HarmonicMinor],
            Some(TowerScale::Major) => &[TowerScale::Major],
            _ => base.harmony.scales,
        };
        let modulation = if self.setting.key.is_some() || self.setting.scale.is_some() {
            Modulation::None
        } else {
            base.harmony.modulation
        };
        GenreSpec {
            form: FormSpec {
                tempo,
                key,
                ..base.form
            },
            harmony: HarmonySpec {
                scales,
                modulation,
                ..base.harmony
            },
            ..*base
        }
    }

    /// A song planned and arranged by `crate::pattern::tower` and performed
    /// by the band's seated chairs.
    fn own(&self, seed: u64, asked: &Asked) -> Result<(Score, Sheet, Vec<Strike>), Refused> {
        let base = catalog_spec(self.composer);
        let spec = self.spec(base, asked);
        let natural_bars: u32 = base.form.sections.iter().map(|s| u32::from(s.bars)).sum();
        let prelim = compose::plan(&spec, seed, Some(60.0))?;
        let natural_secs = natural_bars as f32 * 240.0 / prelim.bpm.get() as f32;
        let plan = compose::plan(&spec, seed, Some(natural_secs))?;
        let arr = compose::arrange(&spec, &plan, seed)?;

        let desk = Desk {
            master: dsp::MasterSettings::BAND,
            space: Space {
                decay: base.band.decay,
                ..Space::PLAIN
            },
            stage: None,
            room_low_cut: None,
            echo_return: Line::new(),
            room_return: Line::new(),
            room_decay: Line::new(),
            level: Line::new(),
        };
        let mut band = TowerBand::with_desk(base.name, desk);
        for (c, player) in self.players.iter().enumerate() {
            band = seat_hand(band, player.hand, c, seed);
        }
        let (mut score, reports) = band.perform(&arr)?;

        let scale = self.setting.scale.unwrap_or_else(|| door_scale(plan.scale));
        let bars: Vec<u16> = plan.chords.iter().map(|c| c.pitch_classes).collect();
        let scale_mask = scale
            .steps
            .iter()
            .fold(0u16, |m, s| m | (1 << (plan.key + s).rem_euclid(12)));
        score.harmonized(Harmonized {
            scale: scale_mask,
            bars: bars.clone(),
            ..Harmonized::default()
        });

        let strikes = collect_strikes(&arr, &score, &reports, &self.players);
        let mut plays = vec![[false; CHAIRS]; plan.sections.len()];
        for st in &strikes {
            let bar = (st.beat / 4.0).floor().max(0.0) as i64;
            if let Some(s) = plan
                .sections
                .iter()
                .position(|sec| (sec.span.from().floor()..sec.span.to().floor()).contains(&bar))
                && let Some(p) = plays.get_mut(s).and_then(|p| p.get_mut(st.chair))
            {
                *p = true;
            }
        }
        let mut names: [Vec<&'static str>; CHAIRS] = Default::default();
        for (name, _) in score.parts() {
            if let Some(c) = track_chair(name)
                && let Some(row) = self.players.get(c).and_then(|p| hand_row(p.hand))
                && let Some(list) = names.get_mut(c)
            {
                list.push(row);
            }
        }
        let sheet = Sheet {
            genre: base.name,
            bpm: plan.bpm.get() as f32,
            key: plan.key,
            scale: scale.name,
            sections: plan
                .sections
                .iter()
                .enumerate()
                .map(|(s, sect)| Section {
                    name: sect.name,
                    bars: sect.span.len().map_or(0, |l| l.floor()) as u32,
                    energy: sect.energy,
                    plays: plays.get(s).copied().unwrap_or([true; CHAIRS]),
                })
                .collect(),
            chords: bars,
            chairs: names,
        };
        Ok((score, sheet, strikes))
    }
}

/// What the game had said when a song was asked for, that the song is
/// written to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Asked {
    /// [`crate::door::Param::Speed`], 0 to 1 (a half: the song's own tempo).
    pub speed: f32,
    /// The game's own tempo, when the music keeps it ([`crate::door::Music::follow`]).
    pub tempo: Option<f32>,
}

impl Default for Asked {
    fn default() -> Asked {
        Asked {
            speed: 0.5,
            tempo: None,
        }
    }
}

/// A section of a song's form.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub name: &'static str,
    pub bars: u32,
    /// How hard it is played, 0 to 1 (a half where its writer does not say).
    pub energy: f32,
    /// Which chairs have a note in it.
    pub plays: [bool; CHAIRS],
}

/// What a song is: who wrote it, its tempo, key and scale, its form, every
/// bar's chord, and the instruments in each chair.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub genre: &'static str,
    pub bpm: f32,
    /// The key, as a pitch class (0 is C).
    pub key: i32,
    pub scale: &'static str,
    pub sections: Vec<Section>,
    /// Each bar's chord, as the pitch classes in it (bit `k`: pitch class
    /// `k`, C is 0); empty where its writer does not say.
    pub chords: Vec<u16>,
    /// The parts each chair plays, by the chair's number.
    pub chairs: [Vec<&'static str>; CHAIRS],
}

impl Sheet {
    pub fn bars(&self) -> u32 {
        self.sections.iter().map(|s| s.bars).sum()
    }

    pub fn seconds(&self) -> f32 {
        self.bars() as f32 * 240.0 / self.bpm.max(1.0)
    }

    /// The section bar `bar` is in (the last, past the end) and the bar
    /// that section ends on.
    pub fn section_at(&self, bar: u32) -> (usize, u32) {
        let mut end = 0;
        for (k, s) in self.sections.iter().enumerate() {
            end += s.bars;
            if bar < end {
                return (k, end);
            }
        }
        (self.sections.len().saturating_sub(1), end)
    }
}

/// A note a band started ([`crate::door::Music::struck`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// The chair that played it.
    pub chair: usize,
    /// Its pitch (MIDI), where its part says one.
    pub pitch: Option<i32>,
    /// For a drum of the door's own players, what a player calls it.
    pub stroke: Option<&'static str>,
    pub loud: f32,
    /// The beat of the song it starts on (compare [`crate::door::Music::beat`]).
    pub beat: f64,
}

/// A song made ready to play.
pub(crate) struct Written {
    pub song: synth::song::Song,
    pub sheet: Sheet,
    /// Each part of the song, in the order of its live words: the chair it
    /// is of, and the decibels its word spans (0: silent by that much).
    pub parts: Vec<(usize, f32)>,
    /// Every note, in the order they start.
    pub strikes: Vec<Strike>,
}

impl Written {
    /// The song frame bar `bar` starts on.
    pub fn bar_frame(&self, bar: u32) -> u64 {
        let beat = synth::song::Beat::whole(4 * i64::from(bar));
        let exact = self.song.map().frame(beat).map(|f| f.0);
        exact.unwrap_or_else(|_| (f64::from(bar) * self.bar_frames()) as u64)
    }

    /// Frames a bar lasts.
    pub fn bar_frames(&self) -> f64 {
        240.0 * f64::from(synth::play::SR) / f64::from(self.sheet.bpm.max(1.0))
    }
}

/// `tempo`, or the half, double (and so on) of it that is nearest `around`.
pub(crate) fn fold(tempo: f32, around: f32) -> f32 {
    if !(tempo.is_finite() && around.is_finite() && tempo > 0.0 && around > 0.0) {
        return around;
    }
    let mut t = tempo;
    while t > around * std::f32::consts::SQRT_2 {
        t *= 0.5;
    }
    while t < around * std::f32::consts::FRAC_1_SQRT_2 {
        t *= 2.0;
    }
    t
}

fn said(r: Refused) -> String {
    r.to_string()
}

fn catalog_spec(composer: Composer) -> &'static GenreSpec {
    match composer {
        Composer::BlackMetal => &catalog::BLACK_METAL,
        Composer::Baroque => &catalog::BAROQUE,
        Composer::DungeonSynth => &catalog::DUNGEON_SYNTH,
    }
}

fn tower_scale(s: Scale) -> Option<TowerScale> {
    match s.steps {
        [0, 2, 3, 5, 7, 8, 10] => Some(TowerScale::Aeolian),
        [0, 2, 3, 5, 7, 9, 10] => Some(TowerScale::Dorian),
        [0, 1, 3, 5, 7, 8, 10] => Some(TowerScale::Phrygian),
        [0, 2, 3, 5, 7, 8, 11] => Some(TowerScale::HarmonicMinor),
        [0, 2, 4, 5, 7, 9, 11] => Some(TowerScale::Major),
        _ => None,
    }
}

fn door_scale(s: TowerScale) -> Scale {
    match s {
        TowerScale::Dorian => Scale::DORIAN,
        TowerScale::Phrygian => Scale::PHRYGIAN,
        TowerScale::HarmonicMinor => Scale::HARMONIC_MINOR,
        TowerScale::Major => Scale::MAJOR,
        TowerScale::Lydian => Scale::of("lydian", [0, 2, 4, 6, 7, 9, 11]),
        TowerScale::Locrian => Scale::of("locrian", [0, 1, 3, 5, 6, 8, 10]),
        _ => Scale::AEOLIAN,
    }
}

fn chair_role(chair: usize) -> RoleKind {
    match chair {
        chair::DRUMS => RoleKind::Drums,
        chair::BASS => RoleKind::Bass,
        chair::RIFF => RoleKind::Chords,
        chair::PAD => RoleKind::Pad,
        _ => RoleKind::Lead,
    }
}

fn track_chair(name: &str) -> Option<usize> {
    Some(match name {
        "kit" => chair::DRUMS,
        "bass" => chair::BASS,
        "chords" => chair::RIFF,
        "pad" => chair::PAD,
        "lead" => chair::LEAD,
        _ => return None,
    })
}

const fn hand_row(hand: Hand) -> Option<&'static str> {
    Some(match hand {
        Hand::Silent => return None,
        Hand::Kettle => "kit",
        Hand::Blast => "tight kit",
        Hand::Pedal => "organ pedal",
        Hand::Picked => "picked bass",
        Hand::Continuo => "cello",
        Hand::Harpsichord => "harpsichord",
        Hand::Tremolo => "guitar",
        Hand::DarkPad => "dark pads",
        Hand::AirPad => "air pads",
        Hand::OrganPad => "organ pads",
        Hand::Consort => "viola",
        Hand::Violin => "violin",
        Hand::LeadGuitar => "lead guitar",
    })
}

fn drum_stroke(hand: Hand, drum: Drum) -> &'static str {
    if hand == Hand::Blast {
        match drum {
            Drum::Kick => "kick",
            Drum::Snare | Drum::Clap => "snare",
            Drum::Ghost => "ghost",
            Drum::Hat => "hat",
            Drum::OpenHat => "open hat",
            Drum::Ride | Drum::Cowbell | Drum::Agogo => "ride",
            Drum::Crash => "crash",
            Drum::China => "china",
            Drum::HighTom | Drum::MidTom | Drum::FloorTom | Drum::Timpani => "tom",
        }
    } else if drum == Drum::Timpani {
        "kettle drum"
    } else {
        "war drum"
    }
}

fn collect_strikes(
    arr: &Arrangement,
    score: &Score,
    reports: &[Report],
    players: &[Player; CHAIRS],
) -> Vec<Strike> {
    let mut strikes = Vec::new();
    for (name, p) in score.parts() {
        if track_chair(name) == Some(chair::DRUMS)
            && let Part::Kit(k) = p
        {
            let hand = players.get(chair::DRUMS).map_or(Hand::Silent, |p| p.hand);
            strikes.extend(k.notes.iter().map(|n| Strike {
                chair: chair::DRUMS,
                pitch: None,
                stroke: Some(drum_stroke(hand, n.v.drum)),
                loud: n.v.vel.get(),
                beat: n.at.to_f64() * 4.0,
            }));
        }
    }
    for (tr, rep) in arr.tracks.iter().zip(reports) {
        let Some(c) = track_chair(tr.name) else {
            continue;
        };
        if c == chair::DRUMS || players.get(c).is_none_or(|p| p.hand == Hand::Silent) {
            continue;
        }
        let MusicLine::Notes(_, voices) = &tr.music else {
            continue;
        };
        let missed: HashSet<usize> = rep.missed.iter().map(|(i, _)| *i).collect();
        let mut idx = 0usize;
        for (vi, voice) in voices.iter().enumerate() {
            let Some(oct) = rep
                .voices
                .get(vi)
                .and_then(|v| v.as_ref())
                .map(|s| s.octaves)
            else {
                idx += voice.len();
                continue;
            };
            for n in voice {
                if !missed.contains(&idx) {
                    strikes.push(Strike {
                        chair: c,
                        pitch: Some((n.v.pitch.round() as i32 + 12 * oct).clamp(24, 108)),
                        stroke: None,
                        loud: n.v.vel.get(),
                        beat: n.at.to_f64() * 4.0,
                    });
                }
                idx += 1;
            }
        }
    }
    strikes.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    strikes
}

/// How a part of the door's own sits in the mix: its row's own level in
/// the catalogue and the chair's trim, its place and its send to the room.
fn track(row: &str, chair: usize) -> Track {
    let (trim, pan, room, low) = match chair {
        chair::DRUMS => (-3.0, 0.0, -18.0, true),
        chair::BASS => (-4.0, 0.0, -30.0, true),
        chair::RIFF => (-6.0, -0.25, -14.0, false),
        chair::PAD => (-9.0, 0.0, -10.0, false),
        _ => (-6.0, 0.2, -12.0, false),
    };
    let adjust = match row {
        "guitar" => -2.5,
        "tight kit" => -1.5,
        _ => 0.0,
    };
    Track {
        level: levels::of(row).unwrap_or(0.0) + trim + adjust,
        pan,
        low_mono: low,
        room: Some(room),
        ..Track::PLAIN
    }
}

fn seat_listed<K: Listed>(
    band: TowerBand,
    row: &'static str,
    chair: usize,
    recipe: K,
    pitch: Option<Port<K, Semitones>>,
) -> TowerBand {
    let role = chair_role(chair);
    band.seat(
        ListedPlayer {
            name: row,
            role,
            recipe,
            pitch,
        },
        Strip::plain(track(row, chair)),
    )
}

fn seat_hand(band: TowerBand, hand: Hand, chair: usize, seed: u64) -> TowerBand {
    let Some(row) = hand_row(hand) else {
        return band;
    };
    let role = chair_role(chair);
    let strip = Strip::plain(track(row, chair));
    match hand {
        Hand::Silent => band,
        Hand::Kettle => band.seat(KitPlayer::new(kit::STAGE, seed), strip),
        Hand::Blast => band.seat(KitPlayer::new(kit::TIGHT, seed), strip),
        Hand::Pedal => seat_listed(band, row, chair, PipePedal::new(), None),
        Hand::OrganPad => seat_listed(band, row, chair, PipePads::new(), None),
        Hand::Picked => seat_listed(
            band,
            row,
            chair,
            Keys::new(band::PICKED_BASS),
            Some(Keys::PITCH),
        ),
        Hand::Harpsichord => seat_listed(
            band,
            row,
            chair,
            Keys::new(band::HARPSICHORD),
            Some(Keys::PITCH),
        ),
        Hand::Continuo => seat_listed(
            band,
            row,
            chair,
            Strings::new(bowed::CELLO),
            Some(Strings::PITCH),
        ),
        Hand::Consort => seat_listed(
            band,
            row,
            chair,
            Strings::new(bowed::VIOLA),
            Some(Strings::PITCH),
        ),
        Hand::Violin => seat_listed(
            band,
            row,
            chair,
            Strings::new(bowed::VIOLIN),
            Some(Strings::PITCH),
        ),
        Hand::Tremolo => band.seat(
            GuitarPlayer {
                name: row,
                role,
                guitar: Guitar::with(guitar::GUITAR.patch).seed(seed as u32),
                takes: 2,
            },
            strip,
        ),
        Hand::LeadGuitar => band.seat(
            GuitarPlayer {
                name: row,
                role,
                guitar: Guitar::with(guitar::LEAD_GUITAR.patch).seed(seed as u32),
                takes: 1,
            },
            strip,
        ),
        Hand::DarkPad | Hand::AirPad => band.seat(
            PadPlayer {
                name: row,
                role,
                setting: if hand == Hand::DarkPad {
                    pad::DARK_PADS.pad
                } else {
                    pad::AIR_PADS.pad
                },
            },
            strip,
        ),
    }
}
