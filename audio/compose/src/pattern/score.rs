//! The chart every part plays against, and the parts, each an instrument of
//! the engine, its notes in sounding pitches and exact time, and how it sits
//! in the mix, all as typed declarations. The lowering reads these and
//! decides nothing musical.

use crate::pattern::form::{Line, Placed};
use crate::pattern::time::{Q, Refused, Span, refuse};
use dsp::{MasterSettings, Touch};
use std::any::Any;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use synth::fx::desk::{Bus as Send, DriveBus, Space, Staged, Track};
use synth::instruments::node::guitar::Guitar;
use synth::instruments::node::kit::Drum;
use synth::instruments::node::pad;
use synth::instruments::node::wobble::WobblePreset;
use synth::song::{Kind, Pair, Port, Semitones, SongBuilder};
use synth::tape::{Bends, Cloud, Glide as Slide};

/// How hard, `0..=1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vel(f32);

impl Vel {
    /// Refused outside `0..=1`.
    pub fn new(v: f64) -> Result<Vel, Refused> {
        if (0.0..=1.0).contains(&v) {
            Ok(Vel(v as f32))
        } else {
            refuse(format!("a velocity of {v}"))
        }
    }

    /// `P` percent; over 100 does not compile.
    pub const fn pct<const P: u8>() -> Vel {
        const { assert!(P <= 100, "a velocity is at most 100%") };
        Vel(P as f32 / 100.0)
    }

    pub fn get(self) -> f32 {
        self.0
    }
}

/// A note's pitch moving over it: `from` semitones off at the fraction
/// `start` of the note, to `to` at the fraction `end` (exact fractions,
/// `0 <= start < end <= 1`; a glide that is not one is refused).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    from: f32,
    to: f32,
    start: Q,
    end: Q,
}

impl Glide {
    pub fn new(from: f32, to: f32, start: Q, end: Q) -> Result<Glide, Refused> {
        if !from.is_finite() || !to.is_finite() {
            return refuse(format!("a glide from {from} to {to}"));
        }
        if start < Q::ZERO || end > Q::BAR || start >= end {
            return refuse(format!("a glide over {start:?}..{end:?} of its note"));
        }
        Ok(Glide {
            from,
            to,
            start,
            end,
        })
    }

    pub fn from(self) -> f32 {
        self.from
    }

    pub fn to(self) -> f32 {
        self.to
    }

    pub fn start(self) -> Q {
        self.start
    }

    pub fn end(self) -> Q {
        self.end
    }
}

/// A MIDI pitch; refused outside 0..=127.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pitch(i32);

impl Pitch {
    pub fn new(p: i32) -> Result<Pitch, Refused> {
        if (0..=127).contains(&p) {
            Ok(Pitch(p))
        } else {
            refuse(format!("a pitch of {p}"))
        }
    }

    pub fn get(self) -> i32 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fretted {
    pub pitch: Pitch,
    pub vel: Vel,
    pub touch: Touch,
    pub glide: Option<Glide>,
    /// Written as slurred: picked on the way up, or slurred where a page says
    /// how long the `slide` is.
    pub joined: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Struck {
    pub drum: Drum,
    pub vel: Vel,
    /// Semitones.
    pub tune: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Growled {
    pub pitch: Pitch,
    pub vel: Vel,
    pub glide: Option<Glide>,
    /// dB on the line's level (a chop a little under it).
    pub gain: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Swelled {
    pub pitch: Pitch,
    pub vel: Vel,
}

/// Where a part goes: its own strip, or into a shared bus.
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Out {
    Strip(Strip),
    Bus {
        bus: BusId,
        /// dB into the bus.
        gain: f32,
        /// Through the bus's drive (else beside it, clean).
        driven: bool,
    },
}

/// A strip: its track, its send rides.
#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    pub track: Track,
    /// A send's level (dB) ridden over the song.
    pub rides: Vec<(Send, Line)>,
    /// Spans the strip is silent through, its fader closed by each span's
    /// start (what a part's notes release into a cut is cut with them).
    pub silent: Vec<Span>,
    /// A low-pass before it, its corner (Hz) ridden (none: no filter).
    pub lowpass: Line,
    /// A high-pass before it, its corner (Hz) ridden (none: no filter).
    pub highpass: Line,
    /// A post-instrument gain ride in dB before the desk fader (none: unity).
    pub gain: Option<Box<Line>>,
    /// The desk fader itself (dB) ridden in place of its track's level, after
    /// all else in the strip and before its sends (none: held there).
    pub fader: Line,
    /// Where it stands (-1 left .. 1 right) and how wide it is (0..2), ridden in
    /// place of its track's (none: held there).
    pub pan: Option<Box<Line>>,
    pub wide: Option<Box<Line>>,
    /// Which of the desk's own echoes it sends into (none: the one all share).
    pub own_echo: Option<usize>,
    /// A bit-crusher before it, its bits and its rate (Hz) ridden (none:
    /// no crusher).
    pub crush: Option<Box<(Line, Line)>>,
    /// Live room-mic chain `[room_db, tail_s, top_hz, press]` before the fader.
    pub mics: Option<Box<[f32; 4]>>,
}

impl Strip {
    pub fn plain(track: Track) -> Strip {
        Strip {
            track,
            rides: Vec::new(),
            silent: Vec::new(),
            lowpass: Line::new(),
            highpass: Line::new(),
            gain: None,
            fader: Line::new(),
            pan: None,
            wide: None,
            own_echo: None,
            crush: None,
            mics: None,
        }
    }
}

/// A shared bus: what goes in driven passes a parallel drive; then a gate
/// whose threshold (dB) steps as written (none: no gate); then a strip.
#[derive(Clone, Debug, PartialEq)]
pub struct BusDecl {
    pub drive: Option<DriveBus>,
    pub gate: Vec<(Q, f32)>,
    pub strip: Strip,
}

/// Several takes of one guitar playing the same notes, spread hard apart.
#[derive(Clone, Debug, PartialEq)]
pub struct Guitars {
    pub guitar: Guitar,
    pub takes: u8,
    pub notes: Vec<Placed<Fretted>>,
    pub out: Out,
}

/// The wobble's mouth: its oscillator's period (in bars) from each time
/// on, started again shut at each change, times a depth (0..1).
#[derive(Clone, Debug, PartialEq)]
pub struct Mouth {
    pub periods: Vec<(Q, Q)>,
    pub depth: Line,
    /// How far it is held open besides, 0..1 (nothing: not at all).
    pub open: Line,
    /// When it starts again shut besides (a stroke, a beat of the page's).
    pub struck: Vec<Q>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wobble {
    pub preset: WobblePreset,
    pub notes: Vec<Placed<Growled>>,
    pub mouth: Option<Mouth>,
    pub fold: Line,
    pub throat: Line,
    /// dB.
    pub drive: Line,
    pub out: Out,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pads {
    pub setting: pad::Setting,
    pub notes: Vec<Placed<Swelled>>,
    pub out: Out,
}

/// A note of an instrument of the engine: its own hit (what the instrument
/// is asked to play, typed by the engine), how hard, and its pitch moved over
/// it on the voice's pitch port.
#[derive(Clone, Debug, PartialEq)]
pub struct Sounding<H> {
    pub hit: H,
    pub vel: Vel,
    pub glide: Option<Glide>,
}

/// A part of any instrument the engine has (`K`, its recipe), its notes in
/// that instrument's own hits: one type for every instrument, so adding one
/// to a genre adds no code here or in the lowering.
pub struct Voiced<K: Kind> {
    pub recipe: K,
    pub notes: Vec<Placed<Sounding<K::Hit>>>,
    /// The port a glide moves (none: a note's glide is refused where it is
    /// lowered).
    pub pitch: Option<Port<K, Semitones>>,
}

impl<K: Kind + Clone> Clone for Voiced<K>
where
    K::Hit: Clone,
{
    fn clone(&self) -> Voiced<K> {
        Voiced {
            recipe: self.recipe.clone(),
            notes: self.notes.clone(),
            pitch: self.pitch,
        }
    }
}

impl<K: Kind> fmt::Debug for Voiced<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Voiced")
            .field("recipe", &self.recipe)
            .field("notes", &self.notes)
            .field("pitch", &self.pitch.map(|p| p.index()))
            .finish()
    }
}

impl<K: Kind> PartialEq for Voiced<K> {
    fn eq(&self, o: &Voiced<K>) -> bool {
        self.recipe == o.recipe
            && self.notes == o.notes
            && self.pitch.map(|p| p.index()) == o.pitch.map(|p| p.index())
    }
}

/// What a player turns while playing, by its word on the instrument, as a line
/// over the song (bars).
#[derive(Clone, Debug, PartialEq)]
pub struct Turned {
    pub word: &'static str,
    pub line: Line,
}

impl Turned {
    /// Where it is at `t`.
    pub fn at(&self, t: Q) -> Option<f32> {
        self.line.at(t)
    }
}

/// A voiced part with its instrument's type left behind: what a score and a
/// take hold: a [`Voiced`] part, or a guitar with its rig ([`Rigged`]).
pub trait Voice: fmt::Debug + std::marker::Send + Sync + 'static {
    /// Its node and notes put into a song; its sound (every output pair of
    /// the node summed).
    fn sound(&self, s: &mut SongBuilder) -> Result<Pair, Refused>;
    /// The same, with what its player turns while playing.
    fn sound_turned(&self, s: &mut SongBuilder, turned: &[Turned]) -> Result<Pair, Refused> {
        match turned.first() {
            None => self.sound(s),
            Some(t) => refuse(format!("`{}` cannot be turned on this", t.word)),
        }
    }
    fn cloned(&self) -> Box<dyn Voice>;
    fn any(&self) -> &dyn Any;
    /// Whether `o` is of the same instrument and holds the same.
    fn same(&self, o: &dyn Voice) -> bool;
    /// Its notes as a view draws them: where each starts and how long it
    /// is (bars), and how hard it is played.
    fn placed(&self) -> Vec<(Q, Q, f32)>;
}

impl<K: Kind + Clone> Voice for Voiced<K>
where
    K::Hit: Clone,
{
    fn sound(&self, s: &mut SongBuilder) -> Result<Pair, Refused> {
        crate::pattern::lower::voiced(s, self, &[])
    }

    fn sound_turned(&self, s: &mut SongBuilder, turned: &[Turned]) -> Result<Pair, Refused> {
        crate::pattern::lower::voiced(s, self, turned)
    }

    fn cloned(&self) -> Box<dyn Voice> {
        Box::new(self.clone())
    }

    fn any(&self) -> &dyn Any {
        self
    }

    fn same(&self, o: &dyn Voice) -> bool {
        o.any().downcast_ref::<Voiced<K>>() == Some(self)
    }

    fn placed(&self) -> Vec<(Q, Q, f32)> {
        self.notes
            .iter()
            .map(|n| (n.at, n.len, n.v.vel.get()))
            .collect()
    }
}

/// A cut tape played onto another: its deck, and what is struck under the
/// head when (bars, a sixteenth each), and how hard. Cut again, it carries
/// the wear of both.
#[derive(Clone, Debug, PartialEq)]
pub struct Dubbed {
    pub tape: Tape,
    /// The tempo it is played at onto the other reel.
    pub bpm: Bpm,
    /// The crusher it goes through, its bits and its rate (Hz) ridden.
    pub crush: Option<Box<(Line, Line)>>,
    pub struck: Vec<(Q, Drum, f32)>,
}

impl Voice for Dubbed {
    fn sound(&self, s: &mut SongBuilder) -> Result<Pair, Refused> {
        crate::pattern::lower::dubbed(s, self)
    }

    fn cloned(&self) -> Box<dyn Voice> {
        Box::new(self.clone())
    }

    fn any(&self) -> &dyn Any {
        self
    }

    fn same(&self, o: &dyn Voice) -> bool {
        o.any().downcast_ref::<Dubbed>() == Some(self)
    }

    fn placed(&self) -> Vec<(Q, Q, f32)> {
        (self.struck.iter())
            .map(|(at, _, vel)| (*at, Q::sixteenths(1), *vel))
            .collect()
    }
}

/// A pad and a wobble bass as another writer's tape takes them. (Where they go is
/// the tape's business.)
macro_rules! taped {
    ($kind:ident, $sound:ident) => {
        impl Voice for $kind {
            fn sound(&self, s: &mut SongBuilder) -> Result<Pair, Refused> {
                crate::pattern::lower::$sound(s, self, &[])
            }

            fn sound_turned(
                &self,
                s: &mut SongBuilder,
                turned: &[Turned],
            ) -> Result<Pair, Refused> {
                crate::pattern::lower::$sound(s, self, turned)
            }

            fn cloned(&self) -> Box<dyn Voice> {
                Box::new(self.clone())
            }

            fn any(&self) -> &dyn Any {
                self
            }

            fn same(&self, o: &dyn Voice) -> bool {
                o.any().downcast_ref::<$kind>() == Some(self)
            }

            fn placed(&self) -> Vec<(Q, Q, f32)> {
                let notes = self.notes.iter();
                notes.map(|n| (n.at, n.len, n.v.vel.get())).collect()
            }
        }
    };
}

taped!(Pads, padded);
taped!(Wobble, wobbled);

/// A guitar's part as another writer's tape takes it: the guitar, its
/// takes spread apart, its notes (through its rig, as a guitar part is).
#[derive(Clone, Debug, PartialEq)]
pub struct Rigged {
    pub guitar: Guitar,
    pub takes: u8,
    /// How far apart its takes are spread (1: hard left and right).
    pub spread: f32,
    pub notes: Vec<Placed<Fretted>>,
}

impl Voice for Rigged {
    fn sound(&self, s: &mut SongBuilder) -> Result<Pair, Refused> {
        self.sound_turned(s, &[])
    }

    fn sound_turned(&self, s: &mut SongBuilder, turned: &[Turned]) -> Result<Pair, Refused> {
        let rig = (self.guitar, self.takes, self.spread);
        crate::pattern::lower::guitars(s, rig, &self.notes, turned)
    }

    fn cloned(&self) -> Box<dyn Voice> {
        Box::new(self.clone())
    }

    fn any(&self) -> &dyn Any {
        self
    }

    fn same(&self, o: &dyn Voice) -> bool {
        o.any().downcast_ref::<Rigged>() == Some(self)
    }

    fn placed(&self) -> Vec<(Q, Q, f32)> {
        (self.notes.iter())
            .map(|n| (n.at, n.len, n.v.vel.get()))
            .collect()
    }
}

impl Clone for Box<dyn Voice> {
    fn clone(&self) -> Box<dyn Voice> {
        self.cloned()
    }
}

impl PartialEq for dyn Voice {
    fn eq(&self, o: &dyn Voice) -> bool {
        self.same(o)
    }
}

/// What is struck on a slice of a take, weakest first: a slice is named by
/// the strongest thing struck on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mark {
    /// A note of a tonal take.
    Tone,
    Hat,
    Ghost,
    Tom,
    Snare,
    Kick,
}

/// How a take goes to tape: a send into a short room beside it, a
/// compressor squashing both, a drive, a cassette's wear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chain {
    /// The room's send (dB), decay (s) and size (0.1..2).
    pub room: f32,
    pub decay: f32,
    pub size: f32,
    /// The compressor's threshold (dB), ratio and make-up (dB).
    pub threshold: f32,
    pub ratio: f32,
    pub makeup: f32,
    /// The drive (0..1) and the cassette's wear (0..1).
    pub drive: f32,
    pub wear: f32,
    /// The tone's corner (Hz): a low-pass after the drive.
    pub tone: f32,
}

/// A take: players playing at the take's own tempo through a recording
/// chain, recorded for `length` bars and `tail` bars of what rings on; what
/// each stroke of it is (bars from its start), read from what was played.
#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    pub bpm: Bpm,
    pub players: Vec<Box<dyn Voice>>,
    /// What they turn while they are recorded: which of them, and what.
    pub turned: Vec<(usize, Turned)>,
    /// Who comes to it louder than they should be: which of them, and by how much (dB).
    pub louder: Vec<(usize, f32)>,
    pub chain: Chain,
    pub length: Q,
    pub tail: Q,
    pub marks: Vec<(Q, Mark)>,
}

impl Take {
    /// What its player `k` turns.
    pub fn turned(&self, k: usize) -> Vec<Turned> {
        let of = self.turned.iter().filter(|t| t.0 == k);
        of.map(|t| t.1.clone()).collect()
    }
}

/// What is done to a play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    /// Read backwards.
    Reverse,
    /// So many semitones off (as a record: faster or slower).
    Pitch(f32),
    /// Struck again `n` times over the play (each stroke shorter by `ratio`
    /// where given: a drill), each `fall` semitones under the one before.
    Strike {
        n: u16,
        ratio: Option<f32>,
        fall: f32,
    },
    /// The tape braked to a stop over the play (the curve's power).
    Brake(f32),
    /// Nothing: the deck silent.
    Rest,
    /// Heard in grains of this cloud ([`Cloud::SMEAR`]: long, many, sprayed).
    Smear(Cloud),
    /// The head moved by hand, its speed through these factors: a scratch.
    Bend(Bends),
    /// The pitch slid through these semitones: a dive, a swoop.
    Slide(Slide),
}

/// One play of a phrase: the play starting on step `step`, held for `steps`
/// steps (taking the place of the plays inside them), with its edits.
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    pub step: u32,
    pub steps: u32,
    pub edits: Vec<Edit>,
    /// The tape it reads, where that is not the slices it holds.
    pub reads: Option<Stretch>,
}

/// A stretch of a take, cut anywhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    /// Bars of the take.
    pub from: Q,
    pub to: Q,
    /// The part of a brake, a bend or a glide it is, where not the whole
    /// (0..1; backwards where the end comes first).
    pub part: Option<(f32, f32)>,
    /// How fast a head heard in grains crosses it (none: as recorded).
    pub cross: Option<f32>,
}

/// A phrase of a tape, written from bar `at`: a step a slice, `ground`
/// naming the slices of the take's grid in the order they play (a chop),
/// each step `step` bars long; the plays name what is done. A play reads
/// its own slices (a held one the ground's slices it holds), never on
/// past them.
#[derive(Clone, Debug, PartialEq)]
pub struct Cuts {
    pub at: Q,
    pub step: Q,
    pub ground: Vec<usize>,
    pub plays: Vec<Play>,
}

/// A tape: a take captured, cut on a grid of `grid` bars of the take, and
/// written as phrases fitted to the song's tempo by its speed, as a record
/// is (its pitch with it). Each play is kept inside its slices: shut before
/// its head would read on into the stroke that follows them on the reel (a
/// slice that starts late on its swung stroke, a play pitched up, a join the
/// tape does not go on through).
#[derive(Clone, Debug, PartialEq)]
pub struct Tape {
    pub take: Take,
    pub grid: Q,
    pub phrases: Vec<Cuts>,
}

/// A part of a score.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Guitars(Guitars),
    /// Any instrument of the engine, and where it goes.
    Voiced {
        voice: Box<dyn Voice>,
        out: Out,
    },
    /// A take on tape, cut, and where the deck goes. (Boxed: it holds its
    /// take.)
    Tape {
        tape: Box<Tape>,
        out: Out,
    },
    Wobble(Wobble),
    Pads(Pads),
}

/// A handle on a bus of a score: good for that score alone (equal where
/// it names the same place).
#[derive(Clone, Copy, Debug)]
pub struct BusId {
    index: usize,
    score: u64,
}

impl PartialEq for BusId {
    fn eq(&self, o: &BusId) -> bool {
        self.index == o.index
    }
}

impl Eq for BusId {}

/// What a section is for in its song, whatever its genre calls it: what
/// a judge, a view or the song's arc can read without knowing the genre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// How the song begins, before anything has arrived.
    Open,
    /// A section under the hard ones: a verse held back, a breakdown.
    Quiet,
    /// It rises into what follows: a build.
    Lift,
    /// A held breath: the gap before a drop, a false end.
    Gap,
    /// What the song is for at full weight: a drop, a riff, a hook.
    Hard,
    /// How it ends, after its last hard section.
    Close,
}

/// A named section, what it is for, and how hard it is played, 0..1.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub name: &'static str,
    pub role: Role,
    pub span: Span,
    pub energy: f32,
}

/// The room, the master and what is ridden on the whole mix.
#[derive(Clone, Debug, PartialEq)]
pub struct Desk {
    pub master: MasterSettings,
    pub space: Space,
    /// A room the band stands in, under the strips (none: the reverb
    /// alone): a strip with a place sends to its player there.
    pub stage: Option<Staged>,
    /// The room's tail kept out of the lows under this (Hz).
    pub room_low_cut: Option<f32>,
    /// Echo return fader (dB), independent of the dry mix.
    pub echo_return: Line,
    /// How long after each other its repeats come (s), and how much of each the next
    /// is, ridden (none: its space's own).
    pub echo_time: Line,
    pub echo_back: Line,
    /// Echoes that players have to themselves, beside the one all share.
    pub echoes: Vec<OwnEcho>,
    /// The room's return (dB) and its decay (s) ridden.
    pub room_return: Line,
    pub room_decay: Line,
    /// The whole mix's level into the master (dB) ridden: each section's
    /// own, so the master meets a quiet section quiet (none: 0 dB).
    pub level: Line,
}

/// An echo a player has to themselves: how long after each other its repeats come (s),
/// how much of each the next is, and its return (dB), ridden.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnEcho {
    pub time: Line,
    pub back: Line,
    pub heard: Line,
    /// Whether its first repeat comes on the right, and not on the left as in the echo
    /// all share. (Each after it is on the other side.)
    pub right: bool,
    /// How far the side it begins on is turned down (0..1), that the other is as loud.
    pub even: f32,
}

/// A tempo, exactly: thousandths of a beat a minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bpm(u32);

impl Bpm {
    /// `n` whole beats a minute; refused outside 20..=400.
    pub fn whole(n: u32) -> Result<Bpm, Refused> {
        if (20..=400).contains(&n) {
            Ok(Bpm(n * 1000))
        } else {
            refuse(format!("a tempo of {n}"))
        }
    }

    pub fn milli(self) -> u32 {
        self.0
    }

    pub fn get(self) -> f64 {
        f64::from(self.0) / 1000.0
    }
}

/// What every part plays against.
#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub bpm: Bpm,
    /// Its length (bars).
    pub end: Q,
    /// The key's note (MIDI).
    pub key: i32,
    pub sections: Vec<Section>,
    pub desk: Desk,
}

/// Where each score's handles come from: a score's own number.
static SCORES: AtomicU64 = AtomicU64::new(1);

/// A part as a score holds it: its name and what it is.
pub type Held = (&'static str, Part);

/// A written song: its chart, named parts and named buses.
#[derive(Clone, Debug)]
pub struct Score {
    pub chart: Chart,
    parts: Vec<Held>,
    buses: Vec<(&'static str, BusDecl)>,
    /// What its players turn while playing: whose part, and what.
    turned: Vec<(usize, Turned)>,
    /// Its own number, which its handles carry.
    id: u64,
}

/// Two scores are equal where what they hold is (their numbers aside).
impl PartialEq for Score {
    fn eq(&self, o: &Score) -> bool {
        self.chart == o.chart
            && self.parts == o.parts
            && self.buses == o.buses
            && self.turned == o.turned
    }
}

impl Score {
    /// The last part put into it is turned so by its player.
    pub fn turn(&mut self, turned: &[Turned]) {
        if let Some(last) = self.parts.len().checked_sub(1) {
            self.turned.extend(turned.iter().map(|t| (last, t.clone())));
        }
    }

    /// What the player of part `k` turns.
    pub fn turned(&self, k: usize) -> Vec<Turned> {
        let of = self.turned.iter().filter(|t| t.0 == k);
        of.map(|t| t.1.clone()).collect()
    }

    /// A score of `chart`.
    pub fn new(chart: Chart) -> Score {
        Score {
            chart,
            parts: Vec::new(),
            buses: Vec::new(),
            turned: Vec::new(),
            id: SCORES.fetch_add(1, Ordering::Relaxed),
        }
    }

    pub fn push(&mut self, name: &'static str, p: Part) -> Result<(), Refused> {
        if self.parts.iter().any(|(n, _)| *n == name) {
            return refuse(format!("two parts named {name}"));
        }
        self.parts.push((name, p));
        Ok(())
    }

    /// The bus a handle names, refused where it is another score's.
    pub fn bus_of(&self, id: BusId) -> Result<&BusDecl, Refused> {
        if id.score != self.id {
            return refuse("a bus of another score");
        }
        self.buses
            .get(id.index)
            .map(|b| &b.1)
            .ok_or_else(|| Refused("a handle past the buses".into()))
    }

    pub fn bus(&mut self, name: &'static str, b: BusDecl) -> Result<BusId, Refused> {
        if self.buses.iter().any(|(n, _)| *n == name) {
            return refuse(format!("two buses named {name}"));
        }
        self.buses.push((name, b));
        Ok(BusId {
            index: self.buses.len() - 1,
            score: self.id,
        })
    }

    /// Every part: its name and what it is.
    pub fn parts(&self) -> &[Held] {
        &self.parts
    }

    /// Every bus: its name and what it is.
    pub fn buses(&self) -> &[(&'static str, BusDecl)] {
        &self.buses
    }

    /// Whether a bus handle is this score's.
    pub(crate) fn bus_index(&self, id: BusId) -> Result<usize, Refused> {
        self.bus_of(id).map(|_| id.index)
    }
}
