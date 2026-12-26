//! Who writes and plays a game's songs, and the songs they write.
//!
//! A [`Band`] is a composer and a player for each of the five chairs. Three
//! composers are the door's own ([`DUNGEON_SYNTH`], [`BLACK_METAL`],
//! [`BAROQUE`]): each is planned and arranged by [`crate::pattern::tower`],
//! and performed by the band's seated chairs on instruments of the new engine.
//! Any player plays any of these composers' songs, so a game may sit one
//! genre's player in another's band.
//!
//! Every song is written as a `pattern` score and lowered by its one
//! lowering to a mixed song, each part's level on a live word: the door
//! moves those as the game's intensity says. A song is a function of its
//! band, its seed and what the game had said when it was written (the
//! speed, a tempo to keep): written again, it is the same song.

use crate::door::{CHAIRS, chair};
use crate::pattern::form::{Line, Placed};
use crate::pattern::line::Line as MusicLine;
use crate::pattern::lower::{Tapes, lower_for_door};
use crate::pattern::score::{
    Desk, Harmonized, Out, Part, Score, Sounding, Strip, Struck, Vel, Voiced,
};
use crate::pattern::time::{Q, Refused};
use crate::pattern::tower::genre::{FormSpec, GenreSpec, HarmonySpec, Modulation};
use crate::pattern::tower::{
    Arrangement, Band as TowerBand, GuitarPlayer, ListedPlayer, PadPlayer, Plan as TowerPlan,
    Player as TowerPlayer, Report, Scale as TowerScale, catalog, compose,
};
use synth::fx::desk::{Space, Track};
use synth::instruments::Kind as RoleKind;
use synth::instruments::node::{
    Band as Keys, Drum, Guitar, Harpsichord, ModelKit, PipePads, PipePedal, Strings, band, bowed, guitar,
    levels, pad,
};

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

/// The little a game settles about every song of a band.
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
            .map(|(n, _)| (track_chair(n).unwrap_or(chair::PAD), 90.0))
            .collect();
        let song = lower_for_door(&score, &[], tapes).map_err(said)?;
        Ok(Written {
            song,
            sheet,
            parts,
            strikes,
        })
    }

    /// A song planned and arranged by `crate::pattern::tower` and performed
    /// by the band's seated chairs.
    fn own(&self, seed: u64, asked: &Asked) -> Result<(Score, Sheet, Vec<Strike>), Refused> {
        let base = catalog_spec(self.composer);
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
        let scales = match self.setting.scale {
            None => base.harmony.scales,
            Some(s) => {
                tower_scale(s).ok_or_else(|| Refused(format!("unsupported scale: {}", s.name)))?
            }
        };
        let mut voices = base.voices;
        if self
            .players
            .get(chair::BASS)
            .is_some_and(|p| p.hand == Hand::Pedal)
        {
            voices.bass.masks = [0x0001, 0x0001];
            voices.lock_bass = true;
        }
        let spec = GenreSpec {
            form: FormSpec {
                tempo,
                key,
                ..base.form
            },
            harmony: HarmonySpec {
                scales,
                // (A setting's scale is kept through the whole piece: no
                // section moves to another key or mode.)
                modulation: Modulation::None,
                ..base.harmony
            },
            voices,
            ..*base
        };
        let natural_bars: u32 = base.form.sections.iter().map(|s| u32::from(s.bars)).sum();
        let prelim = compose::plan(&spec, seed, Some(60.0))?;
        let natural_secs = natural_bars as f32 * 240.0 / prelim.bpm.get() as f32;
        let plan = compose::plan(&spec, seed, Some(natural_secs))?;
        let mut arr = compose::arrange(&spec, &plan, seed)?;
        shape_arrangement(&mut arr, &self.players)?;
        let scale = self.setting.scale.unwrap_or_else(|| door_scale(plan.scale));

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
        let mut names: [Vec<&'static str>; CHAIRS] = Default::default();
        for (c, (p, list)) in self.players.iter().zip(&mut names).enumerate() {
            band = seat_hand(band, list, p.hand, c, seed);
        }
        let (mut score, _) = band.perform(&arr)?;
        let strikes = collect_strikes(&arr, &self.players);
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
        let sheet = Sheet {
            genre: base.name,
            bpm: plan.bpm.get() as f32,
            key: plan.key,
            scale: scale.name,
            sections: plan
                .sections
                .iter()
                .map(|s| {
                    let span = s.span.from().to_f64() * 4.0..s.span.to().to_f64() * 4.0;
                    let plays = std::array::from_fn(|c| {
                        strikes
                            .iter()
                            .any(|st| st.chair == c && span.contains(&st.beat))
                    });
                    Section {
                        name: s.name,
                        bars: s.span.len().map_or(0, |l| l.floor()) as u32,
                        energy: s.energy,
                        plays,
                    }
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

fn tower_scale(s: Scale) -> Option<&'static [TowerScale]> {
    Some(match s.steps {
        [0, 2, 3, 5, 7, 8, 10] => &[TowerScale::Aeolian],
        [0, 2, 3, 5, 7, 9, 10] => &[TowerScale::Dorian],
        [0, 1, 3, 5, 7, 8, 10] => &[TowerScale::Phrygian],
        [0, 2, 3, 5, 7, 8, 11] => &[TowerScale::HarmonicMinor],
        [0, 2, 4, 5, 7, 9, 11] => &[TowerScale::Major],
        _ => return None,
    })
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
    ["kit", "bass", "chords", "pad", "lead"]
        .iter()
        .position(|t| *t == name)
}

fn drum_stroke(hand: Hand, drum: Drum) -> Option<&'static str> {
    Some(match (hand, drum) {
        (Hand::Blast, Drum::Kick) => "kick",
        (Hand::Blast, Drum::Snare | Drum::Clap) => "snare",
        (Hand::Blast, Drum::Ghost) => "ghost",
        (Hand::Blast, Drum::Hat) => "hat",
        (Hand::Blast, Drum::OpenHat) => "open hat",
        (Hand::Blast, Drum::Ride | Drum::Cowbell | Drum::Agogo) => "ride",
        (Hand::Blast, Drum::Crash) => "crash",
        (Hand::Blast, Drum::China) => "china",
        (Hand::Blast, _) => "tom",
        (Hand::Kettle, Drum::Timpani) => "kettle drum",
        (Hand::Kettle, Drum::Kick | Drum::HighTom | Drum::MidTom | Drum::FloorTom) => "war drum",
        _ => return None,
    })
}

fn shape_arrangement(arr: &mut Arrangement, players: &[Player; CHAIRS]) -> Result<(), Refused> {
    let secs = &arr.plan.sections;
    let (e8, e16) = (Q::ratio::<1, 8>(), Q::ratio::<1, 16>());
    let drum_hand = players.get(chair::DRUMS).map_or(Hand::Silent, |p| p.hand);
    let bass_hand = players.get(chair::BASS).map_or(Hand::Silent, |p| p.hand);
    for tr in &mut arr.tracks {
        if let MusicLine::Drums(notes) = &mut tr.music {
            notes.retain(|n| {
                if drum_stroke(drum_hand, n.v.drum).is_none() {
                    return false;
                }
                let Some(s) = secs.iter().find(|s| s.span.holds(n.at)) else {
                    return true;
                };
                let step = (n.at.to_f64().fract() * 16.0).round() as i32;
                let closing = Q::bars(n.at.floor() + 1) >= s.span.to();
                match drum_hand {
                    Hand::Blast => {
                        closing
                            || s.energy >= 0.9
                            || (s.energy >= 0.5 && step % 2 == 0)
                            || step % 4 == 0
                    }
                    Hand::Kettle => !closing || step < 12,
                    _ => false,
                }
            });
            if drum_hand == Hand::Kettle {
                for s in secs.iter().filter(|s| s.active.contains(RoleKind::Drums)) {
                    let base = Q::bars((s.span.to().floor() - 1).max(0));
                    let hard = 0.6 + 0.4 * s.energy;
                    for k in 0..4i64 {
                        let at = base.plus(Q::sixteenths(12 + k))?;
                        let vel =
                            Vel::new(f64::from(((0.4 + 0.12 * k as f32) * hard).clamp(0.05, 1.0)))?;
                        let v = Struck {
                            drum: Drum::Timpani,
                            vel,
                            tune: 0.0,
                            roll: None,
                        };
                        notes.push(Placed { at, len: e16, v });
                    }
                }
                notes.sort_by_key(|n| n.at);
            }
        }
        if let MusicLine::Notes(RoleKind::Bass, voices) = &mut tr.music
            && bass_hand == Hand::Picked
        {
            for v in voices {
                let mut out = Vec::with_capacity(v.len() * 2);
                for mut n in v.drain(..) {
                    if n.len == e8 && secs.iter().any(|s| s.energy >= 0.9 && s.span.holds(n.at)) {
                        n.len = e16;
                        out.push(n.clone());
                        n.at = n.at.plus(e16)?;
                        n.v.vel = Vel::new((f64::from(n.v.vel.get()) * 0.85).max(0.05))?;
                    }
                    out.push(n);
                }
                *v = out;
            }
        }
    }
    Ok(())
}

fn collect_strikes(arr: &Arrangement, players: &[Player; CHAIRS]) -> Vec<Strike> {
    let mut out = Vec::new();
    let mut push = |chair, pitch, stroke, loud, at: Q| {
        out.push(Strike {
            chair,
            pitch,
            stroke,
            loud,
            beat: at.to_f64() * 4.0,
        });
    };
    for tr in &arr.tracks {
        let Some(c) = track_chair(tr.name) else {
            continue;
        };
        let hand = players.get(c).map_or(Hand::Silent, |p| p.hand);
        if hand == Hand::Silent {
            continue;
        }
        match &tr.music {
            MusicLine::Drums(ns) => {
                for n in ns {
                    if let Some(s) = drum_stroke(hand, n.v.drum) {
                        push(c, None, Some(s), n.v.vel.get(), n.at);
                    }
                }
            }
            MusicLine::Notes(_, vs) => {
                for n in vs.iter().flatten() {
                    push(c, Some(n.v.pitch.round() as i32), None, n.v.vel.get(), n.at);
                }
            }
            _ => {}
        }
    }
    out.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    out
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
        "guitar" => -4.0,
        "drum kit" => -2.0,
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

struct KitSeat(Hand, &'static str);

impl TowerPlayer for KitSeat {
    fn name(&self) -> &'static str {
        self.1
    }
    fn role(&self) -> RoleKind {
        RoleKind::Drums
    }
    fn polyphony(&self) -> Option<usize> {
        None
    }
    fn perform(&self, m: &MusicLine, _: &TowerPlan, out: Out) -> Result<(Part, Report), Refused> {
        let MusicLine::Drums(strokes) = m else {
            return Err(Refused("kit needs strokes".into()));
        };
        let kit =
            ModelKit::named(self.1).ok_or_else(|| Refused(format!("unknown kit {}", self.1)))?;
        let notes = strokes
            .iter()
            .filter_map(|n| {
                let mut hit = drum_stroke(self.0, n.v.drum).and_then(|s| kit.piece(s))?;
                hit.tune = n.v.tune;
                let v = Sounding {
                    hit,
                    vel: n.v.vel,
                    glide: None,
                };
                Some(Placed {
                    at: n.at,
                    len: n.len,
                    v,
                })
            })
            .collect();
        let voice = Box::new(Voiced {
            recipe: kit,
            notes,
            pitch: None,
            levels: Vec::new(),
        });
        let mut rep = Report::new(self.1, RoleKind::Drums);
        rep.given = strokes.len();
        Ok((Part::Voiced { voice, out }, rep))
    }
}

fn seat_hand(
    b: TowerBand,
    ns: &mut Vec<&'static str>,
    hand: Hand,
    c: usize,
    seed: u64,
) -> TowerBand {
    let role = chair_role(c);
    let (kp, sp) = (Some(Keys::PITCH), Some(Strings::PITCH));
    macro_rules! put {
        ($p:expr) => {{
            let p = $p;
            let row = p.name();
            ns.push(row);
            b.seat(p, Strip::plain(track(row, c)))
        }};
        ($n:expr, $k:expr, $p:expr) => {
            put!(ListedPlayer {
                name: $n,
                role,
                recipe: $k,
                pitch: $p
            })
        };
    }
    let pad = |name, setting| PadPlayer {
        name,
        role,
        setting,
    };
    match hand {
        Hand::Silent => b,
        Hand::Kettle => put!(KitSeat(hand, "kettle drums")),
        Hand::Blast => put!(KitSeat(hand, "drum kit")),
        Hand::Pedal => put!("organ pedal", PipePedal::new(), None),
        Hand::OrganPad => put!("organ pads", PipePads::new(), None),
        Hand::Picked => put!("picked bass", Keys::new(band::PICKED_BASS), kp),
        Hand::Harpsichord => put!(
            "harpsichord",
            Harpsichord::new(),
            Some(Harpsichord::PITCH)
        ),
        Hand::Continuo => put!("cello", Strings::new(bowed::CELLO), sp),
        Hand::Consort => put!("viola", Strings::new(bowed::VIOLA), sp),
        Hand::Violin => put!("violin", Strings::new(bowed::VIOLIN), sp),
        Hand::Tremolo | Hand::LeadGuitar => {
            let (name, patch, takes) = if hand == Hand::Tremolo {
                ("guitar", guitar::GUITAR.patch, 2)
            } else {
                ("lead guitar", guitar::LEAD_GUITAR.patch, 1)
            };
            let guitar = Guitar::with(patch).seed(seed as u32);
            put!(GuitarPlayer {
                name,
                role,
                guitar,
                takes
            })
        }
        Hand::DarkPad => put!(pad("dark pads", pad::DARK_PADS.pad)),
        Hand::AirPad => put!(pad("air pads", pad::AIR_PADS.pad)),
    }
}
