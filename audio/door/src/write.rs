//! Who writes and plays a game's songs, and the songs they write.
//!
//! A [`Band`] is a composer and a player for each of the five chairs. Three
//! composers are the door's own ([`DUNGEON_SYNTH`], [`BLACK_METAL`],
//! [`BAROQUE`]): each settles what a song is (its tempo, key and scale, its
//! form, every bar's chord, a two-bar theme), and each chair's player writes
//! its notes over that, on an instrument of the new engine. Any player plays
//! any of these composers' songs, so a game may sit one genre's player in
//! another's band. The fourth ([`BREAKCORE`]) is the pattern generator's
//! breakcore: it writes the whole song, and its parts are the chairs'.
//!
//! Every song is written as a `pattern` score and lowered by its one
//! lowering to a mixed song, each part's level on a live word: the door
//! moves those as the game's intensity says. A song is a function of its
//! band, its seed and what the game had said when it was written (the
//! speed, a tempo to keep): written again, it is the same song.

use crate::{CHAIRS, chair};
use fx::desk::{Space, Track};
use instruments::node::{
    Band as Keys, Bow, Guitar, Key, ModelKit, Pick, Piece, PipePads, PipePedal, Strings, Tone,
    band, bowed, levels, pad,
};
use pattern::breakcore::{BcGroup, BcSettings};
use pattern::draw::{Group, Takes};
use pattern::form::{Line, Placed};
use pattern::lower::{Tapes, lower_seen};
use pattern::score::{
    Bpm, Chart, Desk, Fretted, Guitars, Harmonized, Out, Pads, Part, Pitch, Score, Sounding, Strip,
    Swelled, Vel, Voiced,
};
use pattern::time::{Q, Refused, Span};
use seed::Rng;

pub use pattern::breakcore::World;

/// How far the tempo goes from the song's own with [`crate::Param::Speed`],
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

/// The instrument a chair's hits sound on ([`crate::Music::hit`]).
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
    /// "kettle drum"): a drum's number ([`crate::Hit::drum`]) is its place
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
    /// One of breakcore's own: it plays what the pattern generator writes
    /// for its chair, and nothing in another composer's song.
    Breakcore,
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
    /// The pattern generator's breakcore, in this world (none: as each
    /// song draws it).
    Breakcore(Option<World>),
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

/// The pattern generator's breakcore: its breaks and kicks, its sub, its
/// hook, its pads and its lead.
pub const BREAKCORE: Genre = Genre {
    name: "breakcore",
    composer: Composer::Breakcore(None),
    players: [
        Player::new("break chopper", Voice::Kit("break kit"), Hand::Breakcore),
        Player::new("sub", Voice::Keys("picked bass"), Hand::Breakcore),
        Player::new("keys", Voice::Keys("saw pluck"), Hand::Breakcore),
        Player::new("bed", Voice::Keys("clean keys"), Hand::Breakcore),
        Player::new("lead", Voice::Keys("saw lead"), Hand::Breakcore),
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

    /// Whether `other` writes the same songs: the same composer, players
    /// and setting (the joins are how a song is played, not what it is).
    pub fn writes_as(&self, other: &Band) -> bool {
        (self.composer, self.players, self.setting)
            == (other.composer, other.players, other.setting)
    }

    /// What song `seed` of this band is, at the song's own tempo: written
    /// and not made ready to play.
    pub fn write(&self, seed: u64) -> Result<Sheet, String> {
        let asked = Asked::default();
        let sheet = match self.composer {
            Composer::Breakcore(world) => {
                let score = breakcore(world, seed, self.wanted(&asked)).map_err(said)?;
                sheet_of(&score, "breakcore")
            }
            _ => self.own(seed, &asked).map_err(said)?.1,
        };
        Ok(sheet)
    }

    /// Song `seed` of this band as the door plays it: written, lowered and
    /// mixed (a worker's job).
    pub(crate) fn song(
        &self,
        seed: u64,
        asked: &Asked,
        tapes: &mut Tapes,
    ) -> Result<Written, String> {
        let silent = |c: usize| self.players.get(c).is_none_or(|p| p.hand == Hand::Silent);
        match self.composer {
            Composer::Breakcore(world) => {
                let score = breakcore(world, seed, self.wanted(asked)).map_err(said)?;
                let sheet = sheet_of(&score, "breakcore");
                finish(&score, sheet, None, &breakcore_chair, &silent, tapes)
            }
            _ => {
                let (score, sheet, strikes) = self.own(seed, asked).map_err(said)?;
                let chair = |name: &str| PARTS.iter().position(|p| *p == name);
                finish(&score, sheet, Some(strikes), &chair, &silent, tapes)
            }
        }
        .map_err(said)
    }

    /// The tempo a song is wanted at, if any is: the game's own, or the
    /// middle of the setting's.
    fn wanted(&self, asked: &Asked) -> Option<f32> {
        let set = self.setting.tempo.map(|(lo, hi)| 0.5 * (lo + hi));
        asked.tempo.or(set)
    }

    /// A song of one of the door's own composers: its score, its sheet and
    /// every note of it.
    fn own(&self, seed: u64, asked: &Asked) -> Result<(Score<Lock>, Sheet, Vec<Strike>), Refused> {
        let style = Style::of(self.composer);
        let ground = Ground::drawn(&style, &self.setting, seed, asked);
        let mut plays = [[false; CHAIRS]; 16];
        let total: i64 = ground.sects.iter().map(|s| s.bars).sum();
        let sections = ground
            .sects
            .iter()
            .map(|s| {
                Ok(pattern::score::Section {
                    name: s.name,
                    role: if s.energy >= 0.7 {
                        pattern::score::Role::Hard
                    } else {
                        pattern::score::Role::Quiet
                    },
                    span: Span::new(Q::bars(s.from), Q::bars(s.from + s.bars))?,
                })
            })
            .collect::<Result<Vec<_>, Refused>>()?;
        let chart = Chart {
            bpm: Bpm::whole(ground.bpm)?,
            end: Q::bars(total),
            key: 36 + ground.key,
            sections,
            desk: Desk {
                master: dsp::MasterSettings::BAND,
                space: Space {
                    decay: style.room,
                    ..Space::PLAIN
                },
                stage: None,
                room_low_cut: None,
                echo_return: Line::new(),
                room_return: Line::new(),
                room_decay: Line::new(),
                level: Line::new(),
            },
        };
        let mut score = Score::new(chart, &[Lock::All]);
        let mut names: [Vec<&'static str>; CHAIRS] = Default::default();
        let mut strikes = Vec::new();
        for (c, (player, name)) in self.players.iter().zip(PARTS).enumerate() {
            let mut rng = Rng::stream(seed, 0xD00D, c as u64);
            let notes = play(player.hand, &ground, c, &mut rng);
            if notes.is_empty() {
                continue;
            }
            for (s, sect) in ground.sects.iter().enumerate() {
                let (from, to) = (sect.from * 16, (sect.from + sect.bars) * 16);
                let sounds = notes.iter().any(|n| (from..to).contains(&n.at));
                if let Some(p) = plays.get_mut(s).and_then(|p| p.get_mut(c)) {
                    *p = sounds;
                }
            }
            if let Some(row) = part(&mut score, name, c, player.hand, &notes)?
                && let Some(names) = names.get_mut(c)
            {
                names.push(row);
                let drummer = matches!(player.hand, Hand::Kettle | Hand::Blast);
                strikes.extend(notes.iter().map(|n| Strike {
                    chair: c,
                    pitch: (!drummer).then_some(n.pitch),
                    stroke: (drums(player.hand).get(n.pitch as usize).copied()).filter(|_| drummer),
                    loud: n.vel,
                    beat: n.at as f64 / 4.0,
                }));
            }
        }
        let bars: Vec<u16> = ground
            .sects
            .iter()
            .flat_map(|s| s.chords.iter().map(|d| ground.tones(*d)))
            .collect();
        score.harmonized(Harmonized {
            scale: (0..7).fold(0, |m, d| m | pc(ground.pitch(d, 0))),
            bars: bars.clone(),
            ..Harmonized::default()
        });
        let sheet = Sheet {
            genre: style.name,
            bpm: ground.bpm as f32,
            key: ground.key,
            scale: ground.scale.name,
            sections: ground
                .sects
                .iter()
                .enumerate()
                .map(|(s, sect)| Section {
                    name: sect.name,
                    bars: sect.bars as u32,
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
    /// [`crate::Param::Speed`], 0 to 1 (a half: the song's own tempo).
    pub speed: f32,
    /// The game's own tempo, when the music keeps it ([`crate::Music::follow`]).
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

/// A note a band started ([`crate::Music::struck`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// The chair that played it.
    pub chair: usize,
    /// Its pitch (MIDI), where its part says one.
    pub pitch: Option<i32>,
    /// For a drum of the door's own players, what a player calls it.
    pub stroke: Option<&'static str>,
    pub loud: f32,
    /// The beat of the song it starts on (compare [`crate::Music::beat`]).
    pub beat: f64,
}

/// A song made ready to play.
pub(crate) struct Written {
    pub song: song::Song,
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
        let beat = song::Beat::whole(4 * i64::from(bar));
        let exact = self.song.map().frame(beat).map(|f| f.0);
        exact.unwrap_or_else(|_| (f64::from(bar) * self.bar_frames()) as u64)
    }

    /// Frames a bar lasts.
    pub fn bar_frames(&self) -> f64 {
        240.0 * f64::from(play::SR) / f64::from(self.sheet.bpm.max(1.0))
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

/// The parts of the door's own songs, by their chair.
const PARTS: [&str; CHAIRS] = ["drums", "bass", "riff", "pad", "lead"];

/// The chair a part of a breakcore song is of.
fn breakcore_chair(name: &str) -> Option<usize> {
    Some(match name {
        "kick" | "barrage" | "lead break" | "other break" | "third break" => chair::DRUMS,
        "sub" => chair::BASS,
        "hook" | "theme band" | "theme octave" => chair::RIFF,
        "pad" | "theme pad" | "riser" => chair::PAD,
        "theme lead" => chair::LEAD,
        _ => return None,
    })
}

/// A breakcore song: song `seed` as drawn, or (a tempo wanted) the one of
/// the four songs from `seed` on whose tempo is nearest it.
fn breakcore(
    world: Option<World>,
    seed: u64,
    want: Option<f32>,
) -> Result<Score<BcGroup>, Refused> {
    let set = BcSettings {
        world,
        ..BcSettings::default()
    };
    let write = |k: u64| pattern::breakcore::breakcore(&Takes::of(seed::mix(seed, k)), &set);
    let Some(want) = want else {
        return write(0);
    };
    let mut best = write(0)?;
    for k in 1..4 {
        let off = |s: &Score<BcGroup>| {
            let own = s.chart.bpm.get() as f32;
            (fold(want, own) / own).ln().abs()
        };
        if off(&best) < 0.02 {
            break;
        }
        let other = write(k)?;
        if off(&other) < off(&best) {
            best = other;
        }
    }
    Ok(best)
}

/// The sheet of a score whose writer the door is not: what its chart and
/// its harmony say.
fn sheet_of<G: Group>(score: &Score<G>, genre: &'static str) -> Sheet {
    let chart = &score.chart;
    let mut chairs: [Vec<&'static str>; CHAIRS] = Default::default();
    for (name, _, _) in score.parts() {
        if let Some(names) = breakcore_chair(name).and_then(|c| chairs.get_mut(c)) {
            names.push(name);
        }
    }
    Sheet {
        genre,
        bpm: chart.bpm.get() as f32,
        key: chart.key.rem_euclid(12),
        scale: "its world's",
        sections: chart
            .sections
            .iter()
            .map(|s| Section {
                name: s.name,
                bars: s.span.len().map_or(0.0, |l| l.to_f64()).round().max(0.0) as u32,
                energy: 0.5,
                plays: [true; CHAIRS],
            })
            .collect(),
        chords: score.harmony().map_or(Vec::new(), |h| h.bars.clone()),
        chairs,
    }
}

/// `score` lowered, each part's level on its live word; the parts of the
/// chairs `silent` left out. Its notes are `written`, or (none said) what
/// the score's parts show of theirs: a pitch where a part's notes are
/// pitches, and nothing of a tape's cuts.
fn finish<G: Group>(
    score: &Score<G>,
    sheet: Sheet,
    written: Option<Vec<Strike>>,
    chair_of: &dyn Fn(&str) -> Option<usize>,
    silent: &dyn Fn(usize) -> bool,
    tapes: &mut Tapes,
) -> Result<Written, Refused> {
    let mut parts = Vec::new();
    let mut muted = Vec::new();
    let mut strikes = Vec::new();
    for (i, (name, _, p)) in score.parts().iter().enumerate() {
        let c = chair_of(name).unwrap_or(chair::PAD);
        // (A kit's groups fall 60 dB over their word, every other part 90.)
        parts.push((
            c,
            if matches!(p, Part::Kit(_)) {
                60.0
            } else {
                90.0
            },
        ));
        if silent(c) {
            muted.push(i);
            continue;
        }
        let mut say = |at: Q, pitch: Option<i32>, loud: f32| {
            strikes.push(Strike {
                chair: c,
                pitch,
                stroke: None,
                loud,
                beat: at.to_f64() * 4.0,
            });
        };
        match p {
            Part::Guitars(g) => {
                (g.notes.iter()).for_each(|n| say(n.at, Some(n.v.pitch.get()), n.v.vel.get()))
            }
            Part::Pads(p) => {
                (p.notes.iter()).for_each(|n| say(n.at, Some(n.v.pitch.get()), n.v.vel.get()))
            }
            Part::Wobble(w) => {
                (w.notes.iter()).for_each(|n| say(n.at, Some(n.v.pitch.get()), n.v.vel.get()))
            }
            Part::Kit(k) => k.notes.iter().for_each(|n| say(n.at, None, n.v.vel.get())),
            Part::Voiced { voice, .. } => {
                (voice.placed().iter()).for_each(|(at, _, vel)| say(*at, None, *vel))
            }
            Part::Tape { .. } => {}
        }
    }
    // (The door's own songs say their notes themselves: which drum, which
    // pitch.)
    let mut strikes = written.unwrap_or(strikes);
    strikes.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    let (song, _) = lower_seen(score, &muted, true, None, tapes)?;
    Ok(Written {
        song,
        sheet,
        parts,
        strikes,
    })
}

/// The one lock group of the door's own songs: a song is its seed's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lock {
    All,
}

impl Group for Lock {
    const ALL: &'static [Lock] = &[Lock::All];

    fn name(self) -> &'static str {
        "all"
    }
}

/// A section as a composer plans it: its name, its bars, how hard it is
/// played, and which chairs play in it ([`chair`]'s order).
type Plan = (&'static str, i64, f32, [bool; CHAIRS]);

const ALL: [bool; CHAIRS] = [true; CHAIRS];

/// What a composer writes by.
struct Style {
    name: &'static str,
    tempo: (f32, f32),
    scales: &'static [Scale],
    form: &'static [Plan],
    /// The chords of four bars, as degrees of the scale: the main riffs.
    rows: &'static [[i32; 4]],
    /// The lengths a theme's notes may have, in sixteenths.
    lengths: &'static [i64],
    /// Seconds its room rings.
    room: f32,
}

impl Style {
    fn of(composer: Composer) -> Style {
        match composer {
            Composer::BlackMetal => Style {
                name: "black metal",
                tempo: (140.0, 172.0),
                scales: &[Scale::AEOLIAN, Scale::PHRYGIAN, Scale::HARMONIC_MINOR],
                form: &[
                    ("intro", 4, 0.45, [false, false, true, true, false]),
                    ("verse", 16, 0.8, [true, true, true, true, false]),
                    ("chorus", 16, 1.0, ALL),
                    ("open", 8, 0.35, [false, true, false, true, true]),
                    ("verse", 16, 0.85, [true, true, true, true, false]),
                    ("chorus", 16, 1.0, ALL),
                    ("outro", 4, 0.5, [false, true, true, true, false]),
                ],
                rows: &[[0, 5, 6, 4], [0, 2, 5, 4], [0, 6, 5, 6], [0, 3, 5, 4]],
                lengths: &[4, 4, 8, 8, 6],
                room: 2.6,
            },
            Composer::Baroque => Style {
                name: "baroque",
                tempo: (88.0, 116.0),
                scales: &[Scale::MAJOR, Scale::HARMONIC_MINOR],
                form: &[
                    ("ritornello", 8, 0.8, ALL),
                    ("episode", 8, 0.5, [false, true, true, false, true]),
                    ("ritornello", 8, 0.85, ALL),
                    ("episode", 8, 0.55, [false, true, true, true, true]),
                    ("ritornello", 8, 1.0, ALL),
                    ("cadence", 2, 0.7, ALL),
                ],
                rows: &[[0, 3, 4, 0], [0, 5, 1, 4], [0, 4, 5, 3], [0, 1, 4, 0]],
                lengths: &[2, 2, 2, 4, 4],
                room: 1.8,
            },
            // (Breakcore is not written here: its style is never asked for.)
            Composer::DungeonSynth | Composer::Breakcore(_) => Style {
                name: "dungeon synth",
                tempo: (70.0, 98.0),
                scales: &[
                    Scale::AEOLIAN,
                    Scale::DORIAN,
                    Scale::PHRYGIAN,
                    Scale::HARMONIC_MINOR,
                ],
                form: &[
                    ("intro", 4, 0.3, [false, true, false, true, true]),
                    ("theme", 8, 0.55, [false, true, true, true, true]),
                    ("march", 8, 0.8, ALL),
                    ("interlude", 4, 0.35, [false, false, true, true, false]),
                    ("theme", 8, 0.65, [true, true, false, true, true]),
                    ("march", 8, 0.9, ALL),
                    ("outro", 4, 0.3, [false, true, false, true, true]),
                ],
                rows: &[[0, 5, 2, 6], [0, 3, 4, 0], [0, 6, 5, 4], [0, 2, 3, 4]],
                lengths: &[4, 4, 8, 8, 6, 12],
                room: 3.4,
            },
        }
    }
}

/// A section of a song being written.
struct Sect {
    name: &'static str,
    /// The bar it starts on, and how many it lasts.
    from: i64,
    bars: i64,
    energy: f32,
    /// Each bar's chord, as a degree of the scale.
    chords: Vec<i32>,
    plays: [bool; CHAIRS],
}

/// What a song is, before any chair is written: what every player reads.
struct Ground {
    bpm: u32,
    /// The key, as a pitch class.
    key: i32,
    scale: Scale,
    sects: Vec<Sect>,
    /// The theme, two bars long: each note's sixteenth, its length in
    /// sixteenths, and its degree over the bar's chord.
    theme: Vec<(i64, i64, i32)>,
    /// Which of its shapes the song's arpeggios take.
    shape: usize,
}

impl Ground {
    fn drawn(style: &Style, setting: &Setting, seed: u64, asked: &Asked) -> Ground {
        let mut rng = Rng::stream(seed, 0x50_4E_47, 0);
        let (lo, hi) = setting.tempo.unwrap_or(style.tempo);
        let own = lo + (hi - lo) * rng.unit();
        let speed = if asked.speed.is_finite() {
            asked.speed.clamp(0.0, 1.0)
        } else {
            0.5
        };
        // (The game's tempo is kept at the half or the double of it that
        // is nearest the song's own.)
        let bpm = asked
            .tempo
            .filter(|t| t.is_finite() && *t > 0.0)
            .map_or(own * (1.0 + SWING * (2.0 * speed - 1.0)), |t| {
                fold(t, 0.5 * (lo + hi))
            });
        let key = rng.below(12) as i32;
        let scale = rng.pick(style.scales).copied().unwrap_or(Scale::AEOLIAN);
        let main = rng.pick(style.rows).copied().unwrap_or([0, 5, 2, 6]);
        let other = rng.pick(style.rows).copied().unwrap_or([0, 3, 4, 0]);
        let mut sects = Vec::new();
        let mut from = 0;
        for (k, (name, bars, energy, plays)) in style.form.iter().enumerate() {
            // (Every other kind of section has the song's other riff.)
            let row = if k % 3 == 2 { other } else { main };
            let mut chords: Vec<i32> = row.iter().copied().cycle().take(*bars as usize).collect();
            // (A section ends on its fifth, and the song on its key.)
            if let Some(last) = chords.last_mut() {
                *last = if k + 1 == style.form.len() { 0 } else { 4 };
            }
            sects.push(Sect {
                name,
                from,
                bars: *bars,
                energy: *energy,
                chords,
                plays: *plays,
            });
            from += bars;
        }
        let mut theme = Vec::new();
        let (mut at, mut degree) = (0, *rng.pick(&[0, 2, 4]).unwrap_or(&0));
        while at < 32 {
            let len = (*rng.pick(style.lengths).unwrap_or(&4)).min(32 - at);
            theme.push((at, len, degree));
            at += len;
            let step = *rng.pick(&[-2, -1, -1, 1, 1, 2]).unwrap_or(&1);
            degree = (degree + step).clamp(-2, 7);
        }
        Ground {
            bpm: (bpm.round() as u32).clamp(40, 300),
            key: setting.key.map_or(key, |k| k.rem_euclid(12)),
            scale: setting.scale.unwrap_or(scale),
            sects,
            theme,
            shape: rng.below(SHAPES.len()),
        }
    }

    /// The pitch (MIDI) of scale degree `degree`, `octave` octaves over the
    /// key's lowest (C2 to B2).
    fn pitch(&self, degree: i32, octave: i32) -> i32 {
        let step = self.scale.steps.get(degree.rem_euclid(7) as usize);
        36 + self.key + 12 * (octave + degree.div_euclid(7)) + step.copied().unwrap_or(0)
    }

    /// The pitch classes of the triad on `degree`.
    fn tones(&self, degree: i32) -> u16 {
        [0, 2, 4]
            .iter()
            .fold(0, |m, k| m | pc(self.pitch(degree + k, 0)))
    }

    /// The theme's degree at sixteenth `at` of its two bars.
    fn theme_at(&self, at: i64) -> i32 {
        let at = at.rem_euclid(32);
        let sounding = self.theme.iter().rfind(|(from, _, _)| *from <= at);
        sounding.map_or(0, |(_, _, degree)| *degree)
    }
}

/// A pitch's class, as a bit.
fn pc(pitch: i32) -> u16 {
    1 << pitch.rem_euclid(12)
}

/// A note a player writes: its sixteenth from the song's start, its length
/// in sixteenths, its pitch (a drummer's: the drum's place among its
/// hand's drums) and how hard.
struct N {
    at: i64,
    len: i64,
    pitch: i32,
    vel: f32,
}

/// The shapes an arpeggio takes over a bar's eighths, as the chord's tones
/// (root, third, fifth, octave).
const SHAPES: [[i32; 8]; 3] = [
    [0, 2, 4, 2, 7, 2, 4, 2],
    [0, 4, 7, 4, 2, 4, 7, 4],
    [7, 4, 2, 0, 2, 4, 7, 4],
];

/// The drums a drummer's hand plays, by the numbers its notes carry.
fn drums(hand: Hand) -> &'static [&'static str] {
    match hand {
        Hand::Blast => &["kick", "snare", "hat", "ride", "crash"],
        _ => &["war drum", "kettle drum"],
    }
}

/// What `hand` writes in chair `chair` of the song `g`.
fn play(hand: Hand, g: &Ground, chair: usize, rng: &mut Rng) -> Vec<N> {
    let mut out = Vec::new();
    for s in &g.sects {
        if !s.plays.get(chair).copied().unwrap_or(false) {
            continue;
        }
        for (b, degree) in s.chords.iter().enumerate() {
            let bar = Bar {
                at: (s.from + b as i64) * 16,
                degree: *degree,
                energy: s.energy,
                first: b == 0,
                last: b + 1 == s.chords.len(),
            };
            write_bar(hand, g, &bar, rng, &mut out);
        }
    }
    out
}

/// A bar a player writes: its first sixteenth, its chord, how hard its
/// section is played, and whether it is its section's first or last.
struct Bar {
    at: i64,
    degree: i32,
    energy: f32,
    first: bool,
    last: bool,
}

fn write_bar(hand: Hand, g: &Ground, bar: &Bar, rng: &mut Rng, out: &mut Vec<N>) {
    let (e, d) = (bar.energy, bar.degree);
    let hard = 0.6 + 0.4 * e;
    let mut put = |at: i64, len: i64, pitch: i32, vel: f32| {
        out.push(N {
            at: bar.at + at,
            len,
            pitch,
            vel: (vel * hard).clamp(0.05, 1.0),
        });
    };
    match hand {
        Hand::Silent | Hand::Breakcore => {}
        Hand::Kettle => {
            put(0, 2, 0, 0.9);
            if e >= 0.5 {
                put(8, 2, 1, 0.6);
            }
            if e >= 0.75 {
                put(6, 1, 1, 0.45);
                put(14, 1, 1, 0.5);
            }
            if bar.last {
                (12..16).for_each(|k| put(k, 1, 1, 0.4 + 0.12 * (k - 12) as f32));
            }
        }
        Hand::Blast => {
            if bar.first && e >= 0.5 {
                put(0, 4, 4, 0.8);
            }
            if e < 0.5 {
                // Half time: the kick on one, the snare on three.
                put(0, 2, 0, 0.9);
                put(8, 2, 1, 0.85);
                put(10, 2, 0, 0.6);
                (0..4).for_each(|k| put(4 * k, 1, 2, 0.5));
            } else if e < 0.9 {
                // A skank: the kick on the beats, the snare between them.
                for k in 0..4 {
                    put(4 * k, 1, 0, 0.9);
                    put(4 * k + 2, 1, 1, 0.8);
                    put(4 * k, 1, 3, 0.55);
                    put(4 * k + 2, 1, 3, 0.4);
                }
            } else {
                // A blast: kick and snare in turn on every sixteenth.
                for k in 0..16 {
                    put(k, 1, k as i32 % 2, if k % 2 == 0 { 0.85 } else { 0.7 });
                }
                (0..4).for_each(|k| put(4 * k, 1, 3, 0.6));
            }
            if bar.last && e >= 0.5 {
                (12..16).for_each(|k| put(k, 1, 1, 0.6 + 0.1 * (k - 12) as f32));
            }
        }
        Hand::Pedal => put(0, 16, g.pitch(d, 0), 0.75),
        Hand::Picked => {
            let step = if e >= 0.9 { 1 } else { 2 };
            for k in (0..16).step_by(step) {
                put(
                    k as i64,
                    step as i64,
                    g.pitch(d, 0),
                    if k % 4 == 0 { 0.85 } else { 0.65 },
                );
            }
        }
        Hand::Continuo => {
            // A walking bass: the chord's tones, then a step to the next bar.
            let walk = [0, 2, 4, if rng.chance(0.5) { 5 } else { 3 }];
            for (k, over) in walk.iter().enumerate() {
                put(
                    4 * k as i64,
                    3,
                    g.pitch(d + over, 0),
                    if k == 0 { 0.8 } else { 0.65 },
                );
            }
        }
        Hand::Harpsichord => {
            let shape = SHAPES.get(g.shape).copied().unwrap_or([0; 8]);
            for (k, over) in shape.iter().enumerate() {
                let at = 2 * k as i64;
                put(
                    at,
                    2,
                    g.pitch(d + over, 2),
                    if k % 2 == 0 { 0.75 } else { 0.6 },
                );
                if e >= 0.75 {
                    // (Harder: the chord's fifth between every two.)
                    put(at + 1, 1, g.pitch(d + 4, 1), 0.45);
                }
            }
        }
        Hand::Tremolo => {
            // The theme a beat at a time, tremolo-picked in sixteenths, over
            // the chord's root an octave under on the beat.
            for k in 0..16 {
                let over = g.theme_at((bar.at % 32) + k - k % 4);
                put(
                    k,
                    1,
                    g.pitch(d + over, 2),
                    if k % 4 == 0 { 0.85 } else { 0.7 },
                );
            }
        }
        Hand::DarkPad | Hand::AirPad | Hand::OrganPad => {
            [0, 2, 4]
                .iter()
                .for_each(|over| put(0, 16, g.pitch(d + over, 1), 0.6));
        }
        Hand::Consort | Hand::Violin | Hand::LeadGuitar => {
            let octave = if hand == Hand::Consort { 2 } else { 3 };
            let half = bar.at % 32;
            for (at, len, over) in &g.theme {
                if (half..half + 16).contains(at) {
                    let len = (*len).min(half + 16 - at);
                    put(at - half, len, g.pitch(d + over, octave), 0.75);
                }
            }
        }
    }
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
    Track {
        level: levels::of(row).unwrap_or(0.0) + trim,
        pan,
        low_mono: low,
        room: Some(room),
        ..Track::PLAIN
    }
}

/// A part of any instrument, its notes `notes` as `hit` makes them.
fn voiced<K: song::Kind + Clone>(
    score: &mut Score<Lock>,
    (name, row, chair): (&'static str, &'static str, usize),
    recipe: K,
    notes: &[N],
    hit: impl Fn(&N) -> Option<K::Hit>,
) -> Result<Option<&'static str>, Refused>
where
    K::Hit: Clone,
{
    let mut placed = Vec::with_capacity(notes.len());
    for n in notes {
        let Some(hit) = hit(n) else { continue };
        placed.push(Placed {
            at: Q::sixteenths(n.at),
            len: Q::sixteenths(n.len),
            v: Sounding {
                hit,
                vel: Vel::new(f64::from(n.vel))?,
                glide: None,
            },
        });
    }
    let v = Voiced {
        recipe,
        notes: placed,
        pitch: None,
        levels: Vec::new(),
    };
    let out = Out::Strip(Strip::plain(track(row, chair)));
    score.voiced(name, &[Lock::All], v, out)?;
    Ok(Some(row))
}

/// The part `hand` plays in chair `chair`, added to `score`; the row of the
/// instruments' catalogue it plays on (none: it plays nothing).
fn part(
    score: &mut Score<Lock>,
    name: &'static str,
    chair: usize,
    hand: Hand,
    notes: &[N],
) -> Result<Option<&'static str>, Refused> {
    let at = |row: &'static str| (name, row, chair);
    let tone = |n: &N| Some(Tone::at(n.pitch as f32));
    let key = |n: &N| Some(Key::at(n.pitch as f32));
    let bow = |n: &N| Some(Bow::at(n.pitch as f32));
    let strip = |row: &str| Out::Strip(Strip::plain(track(row, chair)));
    let vel = |n: &N| Vel::new(f64::from(n.vel));
    let span = |n: &N| (Q::sixteenths(n.at), Q::sixteenths(n.len));
    match hand {
        Hand::Silent | Hand::Breakcore => Ok(None),
        Hand::Kettle | Hand::Blast => {
            let row = if hand == Hand::Blast {
                "drum kit"
            } else {
                "kettle drums"
            };
            let Some(kit) = ModelKit::named(row) else {
                return Ok(None);
            };
            let pieces: Vec<Option<Piece>> = drums(hand).iter().map(|d| kit.piece(d)).collect();
            let hit = |n: &N| pieces.get(n.pitch as usize).copied().flatten();
            voiced(score, at(row), kit, notes, hit)
        }
        Hand::Pedal => voiced(score, at("organ pedal"), PipePedal::new(), notes, key),
        Hand::OrganPad => voiced(score, at("organ pads"), PipePads::new(), notes, key),
        Hand::Picked => voiced(
            score,
            at("picked bass"),
            Keys::new(band::PICKED_BASS),
            notes,
            tone,
        ),
        Hand::Harpsichord => voiced(
            score,
            at("harpsichord"),
            Keys::new(band::HARPSICHORD),
            notes,
            tone,
        ),
        Hand::Continuo => voiced(score, at("cello"), Strings::new(bowed::CELLO), notes, bow),
        Hand::Consort => voiced(score, at("viola"), Strings::new(bowed::VIOLA), notes, bow),
        Hand::Violin => voiced(score, at("violin"), Strings::new(bowed::VIOLIN), notes, bow),
        Hand::LeadGuitar => {
            let Some(guitar) = Guitar::named("lead guitar") else {
                return Ok(None);
            };
            let pick = |n: &N| Some(Pick::at(n.pitch as f32));
            voiced(score, at("lead guitar"), guitar, notes, pick)
        }
        Hand::Tremolo => {
            let Some(guitar) = Guitar::named("guitar") else {
                return Ok(None);
            };
            let mut placed = Vec::with_capacity(notes.len());
            for n in notes {
                let (at, len) = span(n);
                let v = Fretted {
                    pitch: Pitch::new(n.pitch)?,
                    vel: vel(n)?,
                    touch: dsp::Touch::Picked,
                    glide: None,
                };
                placed.push(Placed { at, len, v });
            }
            let guitars = Guitars {
                guitar,
                takes: 2,
                notes: placed,
                out: strip("guitar"),
            };
            score.guitars(name, &[Lock::All], guitars)?;
            Ok(Some("guitar"))
        }
        Hand::DarkPad | Hand::AirPad => {
            let (row, preset) = if hand == Hand::DarkPad {
                ("dark pads", pad::DARK_PADS)
            } else {
                ("air pads", pad::AIR_PADS)
            };
            let mut placed = Vec::with_capacity(notes.len());
            for n in notes {
                let (at, len) = span(n);
                let v = Swelled {
                    pitch: Pitch::new(n.pitch)?,
                    vel: vel(n)?,
                };
                placed.push(Placed { at, len, v });
            }
            let pads = Pads {
                setting: preset.pad,
                notes: placed,
                out: strip(row),
            };
            score.pads(name, &[Lock::All], pads)?;
            Ok(Some(row))
        }
    }
}
