//! What `build` resolved: the song as the machine reads it. Every position
//! is a song frame below the horizon, every capacity is counted, and nothing
//! here can fail. Not an author API.
//!
//! A song is two parts. The [`Graph`] (nodes, edges with their alignment
//! delays, the schedule, onset edges) depends on nothing a note-only or
//! curve-only edit changes, so such an edit shares it by `Arc`. The rest
//! (lanes of notes, port bindings, pools, loop, capacities) is the song's own.

use crate::song::build::{Authored, Bound, Pending};
use crate::song::node::Value;
use crate::song::node::{Node, Prepare, Shape};
use crate::song::source::Osc;
use crate::song::time::{Beat, TempoMap};
use crate::song::typed::{NodeId, NoteId};
use std::any::{Any, TypeId};
use std::sync::Arc;

/// Builds a fresh node for a plan.
pub type Make = Arc<dyn Fn(Prepare) -> Box<dyn Node> + Send + Sync>;

/// Compares two erased values of one kind with that kind's `==` (false across kinds).
pub type Same = fn(&dyn Any, &dyn Any) -> bool;

/// An onset edge's filter on its source's hits, erased.
pub type Pred = Arc<dyn Fn(&dyn Any) -> bool + Send + Sync>;

/// The `==` of `T`, erased.
pub(crate) fn same<T: PartialEq + 'static>(a: &dyn Any, b: &dyn Any) -> bool {
    matches!((a.downcast_ref::<T>(), b.downcast_ref::<T>()), (Some(a), Some(b)) if a == b)
}

/// A node's identity: its kind and recipe. A box made for one is kept across a
/// plan swap for another only if both are equal (and the shape and pool fit).
#[derive(Clone)]
pub struct Ident {
    pub kind: TypeId,
    pub recipe: Arc<dyn Any + Send + Sync>,
    /// The recipe's `==`.
    pub same: Same,
    /// Where it came from: named by the writer, or born of a builder.
    pub origin: Origin,
}

impl Ident {
    /// The same node: of one origin, its kind and an equal recipe.
    pub fn is(&self, other: &Ident) -> bool {
        self.origin == other.origin
            && self.kind == other.kind
            && (self.same)(self.recipe.as_ref(), other.recipe.as_ref())
    }
}

#[derive(Clone)]
pub struct NodeEntry {
    pub id: NodeId,
    pub ident: Ident,
    pub shape: Shape,
    pub make: Make,
    /// The hit type's `==`.
    pub same_hit: Same,
    /// A [`Delay`](crate::song::Delay) of this many frames: the graph's one delay
    /// primitive, whose history the engine keeps (its box is never run).
    pub delay: Option<u32>,
}

impl NodeEntry {
    /// Buffers of a node: audio inputs, audio outputs, modulation outputs.
    pub fn buffers(&self) -> usize {
        usize::from(self.shape.audio_in) + usize::from(self.shape.audio_out) + self.shape.mods.len()
    }
}

/// Where an in-edge lands on its destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Target {
    /// Summed into this audio input.
    Input(u16),
    /// Drives this node-scope port (one edge per port).
    Port(u16),
}

/// An edge into a node: the source node's buffer `buf` (an audio or a
/// modulation output), delayed by `delay` frames so every path into the
/// destination arrives aligned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InEdge {
    /// The source's index in [`Graph::nodes`].
    pub from: u32,
    /// The source's buffer index (past its audio inputs).
    pub buf: u16,
    pub into: Target,
    pub delay: u32,
    /// For a port: the source range `(lo, hi)` and where it goes in the
    /// port's unit `(lo, hi)`.
    pub map: Option<[f32; 4]>,
}

/// An edge into an output channel, delayed to the song's latency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MasterEdge {
    pub from: u32,
    pub buf: u16,
    pub channel: u16,
    pub delay: u32,
}

/// Nodes rendered together in slices of at most `stride` frames. A cyclic
/// group (a feedback loop) is cut at its delays: their history is read before
/// the group runs and written after, so its stride is its shortest delay
/// (capped at `Q`) and slicing it so is the same as one frame at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// The group's nodes in an order where every edge not from one of its
    /// delays runs forward.
    pub order: Vec<u32>,
    /// The delays of a cyclic group (none for a group with no cycle).
    pub delays: Vec<u32>,
    pub stride: usize,
}

/// A chain of nodes up to the first shared one: what a later parallel
/// renderer may hand to one core, with a rough cost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Island {
    /// In schedule order.
    pub nodes: Vec<u32>,
    pub cost: u64,
}

/// One onset edge from a node: where its notes' starts go.
#[derive(Clone)]
pub struct OnsetOut {
    pub to: u32,
    pub pred: Pred,
    /// The least velocity that goes down it.
    pub least: f32,
}

impl OnsetOut {
    /// Whether a note of `hit` at `velocity` goes down it.
    pub fn passes(&self, hit: &(dyn Any + Send + Sync), velocity: f32) -> bool {
        velocity >= self.least && (self.pred)(hit)
    }
}

/// The compiled graph.
pub struct Graph {
    /// Unique among the graphs this process compiled: an edit that keeps the
    /// graph keeps it (the graph is shared), so it names what an injected
    /// note's onset filters were evaluated against.
    pub id: u64,
    /// Sorted by id.
    pub nodes: Vec<NodeEntry>,
    /// Per node, in a fixed order: the edges into it.
    pub ins: Vec<Vec<InEdge>>,
    pub master: Vec<MasterEdge>,
    /// In schedule order; every edge between groups runs forward. The order
    /// of groups is also the fixed global mix order.
    pub groups: Vec<Group>,
    /// Per node: its onset edges (bit `i` of a note's mask is edge `i`).
    pub onsets: Vec<Vec<OnsetOut>>,
    pub islands: Vec<Island>,
    /// Frames from a note's start to its sound at the output.
    pub latency: u64,
    pub channels: u16,
}

/// What drives a node-scope port.
#[derive(Debug, Clone, PartialEq)]
pub enum Binding {
    /// Nothing: the port's default.
    Default,
    /// A lone curve on absolute song frames (song clock), read where it is needed.
    Curve(Vec<(u64, f32)>),
    /// Sources composed (song and engine clocks), evaluated per frame.
    Expr(Expr),
    /// An in-edge from another node (engine clock: the source's state).
    Edge,
}

/// Sources composed by sum and product, constants folded.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Const(f32),
    /// A curve on absolute song frames.
    Curve(Vec<(u64, f32)>),
    /// An oscillator's `-1..=1` placed on `lo..=hi`.
    Osc {
        osc: Osc,
        lo: f32,
        hi: f32,
    },
    /// A live word's `0..=1` placed on `lo..=hi`.
    Live {
        word: u16,
        lo: f32,
        hi: f32,
    },
    Sum(Box<Expr>, Box<Expr>),
    Product(Box<Expr>, Box<Expr>),
}

/// The least and greatest of `corners`, failing closed: a corner that is not
/// finite makes both bounds not finite, which no port's range admits.
fn closed(corners: &[f64]) -> (f64, f64) {
    if corners.iter().all(|c| c.is_finite()) {
        let lo = corners.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = corners.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        (lo, hi)
    } else {
        (f64::NEG_INFINITY, f64::INFINITY)
    }
}

impl Expr {
    /// The value at song frame `sf` with the quantum's live words, in `f64`.
    pub fn at(&self, sf: u64, live: &[f32]) -> f64 {
        match self {
            Expr::Const(v) => f64::from(*v),
            Expr::Curve(c) => f64::from(Value::of(c, sf as i64, 1).at(0)),
            Expr::Osc { osc, lo, hi } => {
                let (lo, hi) = (f64::from(*lo), f64::from(*hi));
                lo + (hi - lo) * (osc.at(sf) + 1.0) / 2.0
            }
            Expr::Live { word, lo, hi } => {
                let x = match live.get(usize::from(*word)) {
                    Some(&x) => f64::from(x),
                    // The host refuses a song that reads a word the engine lacks.
                    None => 0.0,
                };
                f64::from(*lo) + x * (f64::from(*hi) - f64::from(*lo))
            }
            Expr::Sum(a, b) => a.at(sf, live) + b.at(sf, live),
            Expr::Product(a, b) => a.at(sf, live) * b.at(sf, live),
        }
    }

    /// Whether it holds one value for a whole quantum (no curve, no oscillator).
    pub fn per_quantum(&self) -> bool {
        match self {
            Expr::Const(_) | Expr::Live { .. } => true,
            Expr::Curve(_) | Expr::Osc { .. } => false,
            Expr::Sum(a, b) | Expr::Product(a, b) => a.per_quantum() && b.per_quantum(),
        }
    }

    /// The least and greatest value it can take.
    pub fn bounds(&self) -> (f64, f64) {
        let pair = |a: f32, b: f32| closed(&[f64::from(a), f64::from(b)]);
        match self {
            Expr::Const(v) => closed(&[f64::from(*v)]),
            Expr::Curve(c) => {
                let (lo, hi) = c
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                        (lo.min(f64::from(p.1)), hi.max(f64::from(p.1)))
                    });
                if c.iter().all(|p| p.1.is_finite()) {
                    (lo, hi)
                } else {
                    (f64::NEG_INFINITY, f64::INFINITY)
                }
            }
            Expr::Osc { lo, hi, .. } | Expr::Live { lo, hi, .. } => pair(*lo, *hi),
            Expr::Sum(a, b) => {
                let ((a0, a1), (b0, b1)) = (a.bounds(), b.bounds());
                closed(&[a0 + b0, a1 + b1])
            }
            Expr::Product(a, b) => {
                let ((a0, a1), (b0, b1)) = (a.bounds(), b.bounds());
                closed(&[a0 * b0, a0 * b1, a1 * b0, a1 * b1])
            }
        }
    }

    /// One more than the highest live word it reads (0: none).
    pub fn live_words(&self) -> usize {
        match self {
            Expr::Live { word, .. } => usize::from(*word) + 1,
            Expr::Sum(a, b) | Expr::Product(a, b) => a.live_words().max(b.live_words()),
            _ => 0,
        }
    }
}

/// One written note, resolved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Written {
    pub id: NoteId,
    /// Where its id came from: what a note it continues must share.
    pub origin: Origin,
    pub start: u64,
    pub end: u64,
    pub velocity: f32,
    /// Where and how long the writer put it, in beats (part of its identity).
    pub at: Beat,
    pub len: Beat,
    /// The writer allows it to continue across a plan swap (see `Note::restrike`).
    pub continues: bool,
    /// Whether it is entered where a song lands after its start (see `Note::from_start`).
    pub late: bool,
    /// Which of its node's onset edges carry its start.
    pub onsets: u64,
}

/// Where a note or a node came from: named by the writer (the same across
/// songs wherever it is named the same: [`SongBuilder::add_as`],
/// [`Note::id`]), or numbered by a builder, born there: a birth no other
/// note or node of any song shares, kept by every song edited from it. Two
/// songs built apart, or two edits forked from one song, never continue
/// each other's notes or keep each other's nodes by the coincidence of
/// their order or their data.
///
/// [`SongBuilder::add_as`]: crate::song::SongBuilder::add_as
/// [`Note::id`]: crate::song::Note::id
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    Named,
    Built(u64),
}

/// A per-note curve: frames from the note's start, ascending.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteCurve {
    pub note: u32,
    pub port: u16,
    /// As the writer wrote it (offsets in beats, value bits): its identity.
    pub authored: Vec<(Beat, u32)>,
    /// Resolved to frames: what is read.
    pub points: Vec<(u64, f32)>,
}

/// One node's written notes, sorted by start then id, with their hits and curves.
#[derive(Default)]
pub struct Lane {
    pub notes: Vec<Written>,
    pub hits: Vec<Arc<dyn Any + Send + Sync>>,
    /// Sorted by note, then port; one curve per (note, port).
    pub curves: Vec<NoteCurve>,
    pub longest: u64,
    /// Sorted by id: the note's index in `notes`.
    pub by_id: Vec<(NoteId, u32)>,
}

impl Lane {
    /// The notes sounding at song frame `f`: `start <= f < end`.
    pub fn sounding(&self, f: u64) -> impl Iterator<Item = (u32, &Written)> {
        let lo = self
            .notes
            .partition_point(|n| n.start < f.saturating_sub(self.longest));
        let hi = self.notes.partition_point(|n| n.start <= f);
        (lo..hi).filter_map(move |i| {
            let n = self.notes.get(i).filter(|n| n.end > f)?;
            Some((u32::try_from(i).ok()?, n))
        })
    }

    pub fn find(&self, id: NoteId) -> Option<u32> {
        let i = self.by_id.binary_search_by_key(&id, |p| p.0).ok()?;
        self.by_id.get(i).map(|p| p.1)
    }

    pub fn note(&self, i: u32) -> Option<&Written> {
        self.notes.get(i as usize)
    }

    pub fn curve(&self, note: u32, port: u16) -> Option<&[(u64, f32)]> {
        let i = self
            .curves
            .binary_search_by_key(&(note, port), |c| (c.note, c.port))
            .ok()?;
        self.curves.get(i).map(|c| c.points.as_slice())
    }

    /// The curves of note `i`.
    pub fn curves_of(&self, i: u32) -> &[NoteCurve] {
        let a = self.curves.partition_point(|c| c.note < i);
        let b = self.curves.partition_point(|c| c.note <= i);
        self.curves.get(a..b).unwrap_or(&[])
    }
}

/// How a loop treats a note still sounding when it turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Turn {
    /// Release it at the turn; it sounds again at its written start.
    Restrike,
    /// Let it ring to its written length in unrolled time.
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Looped {
    pub start: u64,
    pub end: u64,
    pub turn: Turn,
}

/// What a loop turn does to a note held when it comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtTurn {
    /// Its written end is at or before the turn: it is released there.
    Ends,
    /// Struck in the pass and crossing the loop's end, under `Restrike`: released.
    Restrikes,
    /// Struck in the pass and crossing the loop's end, under `Hold`: held to its
    /// written length in unrolled time.
    Holds,
    /// From before the loop and covering its end: its end is never reached, so
    /// it sounds on through every pass.
    SoundsOn,
}

impl Looped {
    /// The one definition of what a turn does to the note `[start, end)`, used
    /// by the engine at each turn and by `build` to count what the unrolled
    /// loop holds.
    pub fn at_turn(&self, start: u64, end: u64) -> AtTurn {
        if end <= self.end {
            AtTurn::Ends
        } else if start < self.start {
            AtTurn::SoundsOn
        } else {
            match self.turn {
                Turn::Restrike => AtTurn::Restrikes,
                Turn::Hold => AtTurn::Holds,
            }
        }
    }

    /// The part of the note `[start, end)` that sounds again on every pass: a
    /// note struck inside the loop (cut at its end under `Restrike`), or a note
    /// from before the loop that ends inside it (struck late at each turn). A
    /// note that sounds on through every pass is not struck again.
    pub fn each_pass(&self, start: u64, end: u64) -> Option<(u64, u64)> {
        if start >= self.start && start < self.end {
            match self.at_turn(start, end) {
                AtTurn::Restrikes => Some((start, self.end)),
                _ => Some((start, end)),
            }
        } else if start < self.start && end > self.start && end <= self.end {
            Some((self.start, end))
        } else {
            None
        }
    }
}

/// What the song alone needs of the engine's tables, counted by `build`. The
/// host adds what a transition carries over and the injected-note budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    /// Notes held at once: the written peak, loops unrolled.
    pub held: usize,
    /// The most note starts and ends in any quantum.
    pub window: usize,
    /// The most note-scope ports of any node.
    pub note_ports: usize,
    /// The most onset edges from one node.
    pub fanout: usize,
    /// One more than the highest live word a binding reads (0: none).
    pub live: usize,
}

/// An immutable song: every frame resolved and every capacity counted.
pub struct Song {
    pub(crate) map: TempoMap,
    pub(crate) authored: Arc<Authored>,
    pub(crate) notes: Arc<[Pending]>,
    pub(crate) bound: Arc<[Bound]>,
    pub(crate) authored_loop: Option<(Beat, Beat, Turn)>,
    pub(crate) graph: Arc<Graph>,
    pub(crate) lanes: Arc<[Lane]>,
    pub(crate) binds: Arc<[Vec<Binding>]>,
    pub(crate) pools: Arc<[usize]>,
    pub(crate) looped: Option<Looped>,
    pub(crate) caps: Caps,
    /// The ids its builder hands out next (none: spent): an edit goes on
    /// from them, never reissuing one.
    pub(crate) next: (Option<u32>, Option<u32>),
    pub(crate) lineage: crate::song::build::Lineage,
}

impl Song {
    pub fn rate(&self) -> u32 {
        self.map.rate()
    }

    /// Its tempo map: where each beat of it falls, in its frames.
    pub fn map(&self) -> &TempoMap {
        &self.map
    }

    /// The output channels the song writes to.
    pub fn channels(&self) -> u16 {
        self.graph.channels
    }

    /// Frames from a note's start to its sound at the output: the longest
    /// path's latency (nodes' declared latencies and the alignment the graph
    /// adds), to which every other path is aligned. A [`Delay`](crate::song::Delay)'s
    /// frames are an audible effect, not latency: they are not counted.
    pub fn latency(&self) -> u64 {
        self.graph.latency
    }

    pub fn looped(&self) -> Option<Looped> {
        self.looped
    }

    #[doc(hidden)]
    pub fn graph(&self) -> &Arc<Graph> {
        &self.graph
    }

    #[doc(hidden)]
    pub fn lanes(&self) -> &Arc<[Lane]> {
        &self.lanes
    }

    #[doc(hidden)]
    pub fn binds(&self) -> &Arc<[Vec<Binding>]> {
        &self.binds
    }

    /// Per node: the most notes its box must hold at once.
    #[doc(hidden)]
    pub fn pools(&self) -> &Arc<[usize]> {
        &self.pools
    }

    #[doc(hidden)]
    pub fn caps(&self) -> Caps {
        self.caps
    }
}
