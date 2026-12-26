//! The node contract: the one trait every sounding thing implements, and
//! what the engine hands it for one slice.

use crate::song::time::EngineFrame;
use crate::song::typed::{ModOut, NodeId, Port};
use std::any::Any;
use std::cell::Cell;

/// Frames in one quantum: the engine renders this many per `step`, in slices of 1..=Q.
pub const Q: usize = 64;

/// The engine's name for one sounding strike. `Off` and per-note values address
/// occurrences, so a late command can never reach the note that took its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Occurrence(pub u64);

/// What a node reports after a slice. `Dormant` promises that the node output
/// silence and will keep doing so until it gets an event or a sounding input,
/// so skipping it is unobservable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Advance,
    Dormant,
}

/// Whether a port has one value for the node or one per sounding note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Node,
    Note,
}

/// When a port's value is read: a node-scope port always (as its rate says);
/// a note-scope port at its note's strike only, every frame while its note
/// is held (its value at the `Off` kept through the release), or every
/// frame its note sounds, through its release. A source bound to a port is
/// heard where the port is read and nowhere else: one that moves is refused
/// on a port read only at the strike (it could move nothing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Read {
    Always,
    Strike,
    Held,
    Release,
}

/// How often a node-scope port's value may change, which says what changing
/// it costs (that cost is the node's business).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    /// Every sample: the node reads a value per frame (a buffer, a curve read
    /// on its exact frames, or a constant).
    Audio,
    /// Once a quantum: the node reads one value, its source's value on the
    /// first frame of the quantum that the engine processes the node.
    Block,
}

/// What a port does, in the words every node shares, so a writer can find
/// "timbre" on any instrument whatever it calls it. A port has any number of
/// roles, none of them required; they are tags to search by, and say nothing
/// to the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// Pitch, as an offset from the note's own (a bend, a glide's target).
    Pitch,
    /// Level.
    Gain,
    /// Where a sound sits left to right.
    Pan,
    /// Its colour: brightness, a mouth's opening, a filter's cutoff.
    Timbre,
    /// How hard it is pushed into a nonlinearity (an amp, a drive, a fold).
    Drive,
    /// How a sound starts (attack, a pick's or a bow's force).
    Attack,
    /// How long it rings (decay, release, a string's ring).
    Decay,
    /// A slow periodic movement it makes of itself (vibrato, tremolo).
    Vibrato,
    /// The space around it (a room's size, a send).
    Space,
}

/// One parameter port: its name and unit (from the port key), scope, rate,
/// when it is read ([`Read`]), legal range, default, dry default and roles.
/// A note-scope port is audio rate. Its dry default is what a song made dry
/// ([`Song::dry`](crate::song::Song::dry)) holds it at where it moved: its default
/// unless the kind says otherwise (a port whose musical default is not its
/// neutral value).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PortSpec {
    pub name: &'static str,
    pub unit: &'static str,
    pub scope: Scope,
    pub rate: Rate,
    pub read: Read,
    pub lo: f32,
    pub hi: f32,
    pub default: f32,
    pub dry_default: f32,
    pub roles: &'static [Role],
    /// What a player calls it, where a page can turn it (else nothing).
    pub word: &'static str,
    /// What it does, in a line: nothing where the word means the same on every
    /// instrument ([`crate::instruments::words`]).
    pub says: &'static str,
    /// The least a page can say. Under it is the default of a port that has
    /// none a page could name, because its player goes by habit:
    pub least: f32,
    /// what that is, in a line (else nothing).
    pub habit: &'static str,
}

/// One modulation output: a per-sample signal the node writes, in a declared
/// range. An edge maps that range onto a port's range in the port's unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModSpec {
    pub name: &'static str,
    pub lo: f32,
    pub hi: f32,
}

/// What a node is to a song, kept in its compiled graph for a render with
/// the effects left out (`Song::dry()`, a later slice): a voice makes the
/// sound (it stays), an effect colours, moves or places what it is given (it
/// is left out), and a mix stage sets the balance: level, pan, width,
/// dynamics and equalisation (it stays).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Class {
    #[default]
    Voice,
    Effect,
    Mix,
}

/// A node's counted interface, declared once on its [`Kind`](crate::song::Kind).
/// Every number is a constant of the recipe.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Shape {
    pub audio_in: u16,
    pub audio_out: u16,
    pub ports: &'static [PortSpec],
    /// Modulation outputs: always [`Kind::MODS`](crate::song::Kind::MODS).
    pub mods: &'static [ModSpec],
    /// Whole frames of delay from input to output. The graph delays every
    /// other path into the same place by as much, so they arrive aligned.
    pub latency: u32,
    /// Frames a note keeps sounding after its `Off` (it sizes the voice pool).
    pub tail: u32,
    /// Voices the node is always made with, whatever its notes need (0: as
    /// many as they need at once): a node whose state outlives its voices
    /// (a tape's reel) fixes them here, so no plan ever makes it anew for
    /// its notes (more at once than this steal, by the node's rule).
    pub fixed_pool: u32,
    /// What the node is to the song.
    pub class: Class,
}

/// What a recipe is built for: the sample rate, and the most notes it will
/// ever hold at once (written peak over the release window, loops unrolled).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prepare {
    pub rate: u32,
    pub pool: usize,
}

/// Where an `On`'s hit lives; read it with [`Run::hit`]. Opaque: valid only
/// for the slice of its event (a node copies what it needs from the hit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitRef {
    Written(u32),
    Injected(u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum What {
    /// `elapsed` frames of the note have already passed (a late start after a seek,
    /// a swap or a loop turn); the node decides how to start late. `span` is the
    /// note's written length in frames (0: not known, an injected note): a hint
    /// for an articulation that shapes the whole note (a palm-muted chug, a
    /// mouth that opens over the note). Only the `Off` ends the note.
    On {
        hit: HitRef,
        velocity: f32,
        elapsed: u64,
        span: u64,
    },
    Off,
    /// A note of another node started on this frame (written or injected),
    /// through an onset edge (`occ` is that note's occurrence, `velocity` its
    /// velocity).
    Onset {
        velocity: f32,
    },
}

/// One event for one node, `at` frames into the slice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Event {
    /// The node the event is for (the engine sorts by it; a node sees only its own).
    pub node: NodeId,
    pub at: u32,
    pub occ: Occurrence,
    pub what: What,
}

/// A port's value over one slice, defined on absolute frames, so every way of
/// cutting time into slices reads the same number at the same frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value<'a> {
    /// One source's value over the whole slice.
    One(Plain<'a>),
    /// A note's own value through frame `from - 1` of the slice (its `Off`'s
    /// frame), what is bound to the port for every note from `from` on.
    Ends {
        own: Plain<'a>,
        from: usize,
        then: Plain<'a>,
    },
}

/// One source's value over one slice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plain<'a> {
    Static(f32),
    /// Inside one segment of a curve; the slice's first frame is curve frame `at`.
    Line {
        a: (u64, f32),
        b: (u64, f32),
        at: i64,
    },
    /// A slice that crosses breakpoints.
    Points {
        points: &'a [(u64, f32)],
        at: i64,
    },
    /// One value per frame of the slice, built by the engine from what drives
    /// the port (another node's output, an oscillator).
    Audio(&'a [f32]),
}

/// A curve breakpoint: (frame, value).
type Point = (u64, f32);

/// Positions are widened to `i128`, so no frame and no `at` given to a
/// `Value`, however large, can overflow (every `u64` and `i64` fits, and so do
/// their sums with a slice length).
fn pos(f: u64) -> i128 {
    i128::from(f)
}

/// The one interpolation: linear between breakpoints (in `f64`), held beyond them.
fn lerp(a: Point, b: Point, x: i128) -> f32 {
    let t = (x - pos(a.0)) as f64 / (b.0 - a.0).max(1) as f64;
    (f64::from(a.1) + (f64::from(b.1) - f64::from(a.1)) * t) as f32
}

fn around(points: &[Point], x: i128) -> (Option<Point>, Option<Point>) {
    let i = points.partition_point(|p| pos(p.0) <= x);
    let before = i.checked_sub(1).and_then(|j| points.get(j)).copied();
    (before, points.get(i).copied())
}

impl<'a> Value<'a> {
    /// The value of a curve (breakpoints in ascending frames) over `frames` frames from `at`.
    #[doc(hidden)]
    pub fn of(points: &'a [Point], at: i64, frames: usize) -> Value<'a> {
        let last = i128::from(at) + frames as i128 - 1;
        Value::One(match around(points, i128::from(at)) {
            (None, Some(b)) if last < pos(b.0) => Plain::Static(b.1),
            (Some(a), None) => Plain::Static(a.1),
            (Some(a), Some(b)) if last < pos(b.0) && a.1 == b.1 => Plain::Static(a.1),
            (Some(a), Some(b)) if last < pos(b.0) => Plain::Line { a, b, at },
            (None, None) => Plain::Static(0.0),
            _ => Plain::Points { points, at },
        })
    }

    /// It as one source's value; none for a note's own value ending in the
    /// slice ([`Value::Ends`]).
    pub fn plain(self) -> Option<Plain<'a>> {
        match self {
            Value::One(p) => Some(p),
            Value::Ends { .. } => None,
        }
    }

    /// The value `i` frames into the slice.
    pub fn at(&self, i: usize) -> f32 {
        match self {
            Value::One(p) => p.at(i),
            Value::Ends { own, from, .. } if i < *from => own.at(i),
            Value::Ends { then, .. } => then.at(i),
        }
    }
}

impl Plain<'_> {
    /// The value `i` frames into the slice.
    pub fn at(&self, i: usize) -> f32 {
        match *self {
            Plain::Static(v) => v,
            Plain::Line { a, b, at } => lerp(a, b, i128::from(at) + i as i128),
            Plain::Points { points, at } => {
                let x = i128::from(at) + i as i128;
                match around(points, x) {
                    (Some(a), Some(b)) => lerp(a, b, x),
                    (Some(p), None) | (None, Some(p)) => p.1,
                    (None, None) => 0.0,
                }
            }
            // Past the slice (a node's mistake): the last frame's value.
            Plain::Audio(b) => b.get(i).or(b.last()).map_or(0.0, |v| *v),
        }
    }
}

/// What the engine looks up for a node during one slice (implemented by the
/// mixer). `None` means the node asked for something it does not have.
#[doc(hidden)]
pub trait Context {
    fn value(&self, port: u16) -> Option<Value<'_>>;
    fn note_value(&self, occ: Occurrence, port: u16) -> Option<Value<'_>>;
    /// Whether note `occ` drives `port` itself (its own curve on it, or a
    /// value set on it live), so that what is bound to the port does not
    /// reach it.
    fn note_overrides(&self, occ: Occurrence, port: u16) -> bool;
    fn hit(&self, hit: HitRef) -> Option<&(dyn Any + Send + Sync)>;
}

/// One slice of 1..=Q frames for one node.
pub struct Run<'a> {
    now: EngineFrame,
    /// The slice's first frame in the node's buffers.
    offset: usize,
    frames: usize,
    events: &'a [Event],
    ins: &'a [[f32; Q]],
    /// Audio outputs, then modulation outputs.
    outs: &'a mut [[f32; Q]],
    audio_out: usize,
    cx: &'a dyn Context,
    steals: u32,
    misused: Cell<bool>,
}

impl<'a> Run<'a> {
    /// For the engine: the slice is frames `offset..offset + frames` of the
    /// buffers; outputs arrive zeroed there; inputs hold the summed edges.
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        now: EngineFrame,
        offset: usize,
        frames: usize,
        events: &'a [Event],
        ins: &'a [[f32; Q]],
        outs: &'a mut [[f32; Q]],
        audio_out: usize,
        cx: &'a dyn Context,
    ) -> Run<'a> {
        let offset = offset.min(Q);
        Run {
            now,
            offset,
            frames: frames.min(Q - offset),
            events,
            ins,
            outs,
            audio_out,
            cx,
            steals: 0,
            misused: Cell::new(false),
        }
    }

    /// The engine frame of the slice's first frame.
    pub fn now(&self) -> EngineFrame {
        self.now
    }

    pub fn frames(&self) -> usize {
        self.frames
    }

    /// This node's events, in order of `at` (an `Off` before an `On` at the same frame).
    pub fn events(&self) -> &'a [Event] {
        self.events
    }

    /// Input `i`. An input the shape does not declare is a fault (and reads as nothing).
    pub fn input(&self, i: usize) -> &'a [f32] {
        let ins: &'a [[f32; Q]] = self.ins;
        let r = self.offset..self.offset + self.frames;
        match ins.get(i).and_then(|b| b.get(r)) {
            Some(b) => b,
            None => self.misuse(&[]),
        }
    }

    /// Output `o`. An output the shape does not declare is a fault (and writes nowhere).
    pub fn output(&mut self, o: usize) -> &mut [f32] {
        if o >= self.audio_out {
            self.misused.set(true);
            return &mut [];
        }
        self.buffer(o)
    }

    /// Modulation output `m`, a signal in the range its [`ModSpec`] declares.
    pub fn mod_out<K>(&mut self, m: ModOut<K>) -> &mut [f32] {
        let o = self.audio_out + usize::from(m.index());
        self.buffer(o)
    }

    fn buffer(&mut self, o: usize) -> &mut [f32] {
        let r = self.offset..self.offset + self.frames;
        match self.outs.get_mut(o).and_then(|b| b.get_mut(r)) {
            Some(b) => b,
            None => {
                self.misused.set(true);
                &mut []
            }
        }
    }

    /// A port's bound value over the slice: per frame for a [`Rate::Audio`]
    /// port, one [`Plain::Static`] for a [`Rate::Block`] port. For a
    /// note-scope port, what is bound to it for every note (its default where
    /// nothing is), whatever any note's own curve says.
    pub fn value<K, U>(&self, port: Port<K, U>) -> Value<'a> {
        let v = self.cx.value(port.index());
        v.unwrap_or_else(|| self.misuse(Value::One(Plain::Static(0.0))))
    }

    /// A per-note value: the note's own curve on the port, else what is bound
    /// to the port for every note ([`Run::value`]), else its default. A
    /// note's curve is defined through the frame of its `Off`; on every frame
    /// after it, its slice's included, an occurrence reads what is bound (a
    /// releasing voice that followed its own curve holds the value it read
    /// at its `Off`: [`Run::note_overrides`]).
    pub fn note_value<K, U>(&self, occ: Occurrence, port: Port<K, U>) -> Value<'a> {
        let v = self.cx.note_value(occ, port.index());
        v.unwrap_or_else(|| self.misuse(Value::One(Plain::Static(0.0))))
    }

    /// Whether note `occ` drives `port` itself (its own curve or a live set),
    /// so that what is bound to the port does not reach it: where its value
    /// came from, which is what a voice keeps following through its release
    /// ([`Read::Release`]).
    pub fn note_overrides<K, U>(&self, occ: Occurrence, port: Port<K, U>) -> bool {
        self.cx.note_overrides(occ, port.index())
    }

    /// The hit of an `On`, as the node's own hit type.
    pub fn hit<H: 'static>(&self, hit: HitRef) -> Option<&'a H> {
        self.cx.hit(hit)?.downcast_ref::<H>()
    }

    /// Record that a full pool took a sounding voice for a new note.
    pub fn steal(&mut self) {
        self.steals = self.steals.saturating_add(1);
    }

    /// Record a request for something the node does not have, and stand in for it.
    fn misuse<T>(&self, stand_in: T) -> T {
        self.misused.set(true);
        stand_in
    }

    #[doc(hidden)]
    pub fn steals(&self) -> u32 {
        self.steals
    }

    #[doc(hidden)]
    pub fn misused(&self) -> bool {
        self.misused.get()
    }
}

/// The only trait a node author implements by hand (its [`Kind`](crate::song::Kind)
/// is written by [`kind!`](crate::song::kind)). Object-safe; the engine never asks
/// what kind a node is.
pub trait Node: Send {
    /// Back to the state a fresh build would have, in place (never reallocate).
    fn reset(&mut self);
    fn run(&mut self, cx: &mut Run<'_>) -> Activity;
    /// Everything it holds, for whoever looks into it (a law that asks what is
    /// left of a sound). An instrument shows itself; an effect need not.
    fn held(&self) -> Option<&dyn std::fmt::Debug> {
        None
    }
}
