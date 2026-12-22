//! The builder: typed handles in, an immutable [`Song`] out, or a refusal.
//!
//! `build` does two things. It compiles the graph: edges checked and given
//! alignment delays, feedback loops found and cut at their delays, the
//! schedule and its islands. And it resolves the song: every note and curve
//! to frames, every capacity counted. A builder made by [`Song::edit`] that
//! changes no node or edge keeps the graph it started from, shared by `Arc`.

use crate::song::delay::Delay;
use crate::song::node::{Class, Node, PortSpec, Prepare, Q, Rate, Read, Role, Scope, Shape};
use crate::song::resolved::{
    AtTurn, Binding, Caps, Expr, Graph, Group, Ident, InEdge, Island, Lane, Looped, Make,
    MasterEdge, NodeEntry, NoteCurve, OnsetOut, Origin, Pred, Same, Song, Target, Turn, Written,
    same,
};
use crate::song::source::{Curve, Edge, Line, Map, Source, Src, compile_osc, within};
use crate::song::time::{Beat, TempoMap, TimeError};
use crate::song::typed::{
    Cannot, Kind, ModOut, NoNotes, NodeId, NodeRef, NoteId, Pair, Port, Takes, Tap, Unit,
};
use std::any::{Any, TypeId};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Graphs compiled so far in this process: each takes the next as its id.
static GRAPHS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Why a song was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildError {
    DuplicateNode(NodeId),
    DuplicateNote(NoteId),
    /// A handle naming no node here.
    UnknownNode(NodeId),
    /// A handle (or port key) made for a node of another kind than the one with its id.
    WrongKind(NodeId),
    /// A port table whose range is empty or not finite, whose default is
    /// outside it, or a note-scope port that is not audio rate; or a
    /// modulation output whose range is empty or not finite.
    BadShape(NodeId),
    /// A delay of zero frames.
    BadDelay(NodeId),
    /// A beat whose frame does not fit below the horizon, or arithmetic that was refused.
    Time(TimeError),
    /// A note whose frames are empty.
    EmptyNote(NoteId),
    /// A velocity that is not finite in 0..=1.
    BadVelocity(NoteId),
    /// A hit its node's recipe does not play, and why.
    Unplayable(NoteId, Cannot),
    /// A note's curve asked by its role ([`Note::by_role`]) of a node with no
    /// per-note port of that role and unit.
    NoRole { node: NodeId, role: Role },
    /// Empty, unsorted, non-finite or out-of-range points, a port of the wrong
    /// scope or unit, a port driven twice, two curves for one port of a note,
    /// or a note curve past its note.
    BadCurve {
        node: NodeId,
        port: u16,
        /// The port's name ("" for a port the node does not have), and the
        /// point refused, where one is: its beat and its value's bits
        /// (`f32::from_bits`).
        name: &'static str,
        at: Option<Beat>,
        value: Option<u32>,
    },
    /// A source whose range cannot map into the port's range: a source (or a
    /// sum or product of them) reaching outside it or not finite, or
    /// oscillator periods that are empty, not increasing or not positive, or
    /// an oscillator offset that is no number.
    BadSource {
        node: NodeId,
        port: u16,
        /// The port's name, and the value its source reaches outside the
        /// port's range, where one does (its bits: `f32::from_bits`).
        name: &'static str,
        value: Option<u32>,
    },
    /// Contradictory dry marks: a port marked both to keep what drives it
    /// in a dry song and to drop it ([`SongBuilder::keep_bound_dry`],
    /// [`SongBuilder::drop_bound_dry`]). (Marking one way twice is one mark.)
    DryTwice {
        node: NodeId,
        port: u16,
        name: &'static str,
    },
    /// Every node id, or every note id, the builder could hand out is taken.
    IdsSpent,
    /// A removal of something the song does not hold (a note, an edge, a
    /// source, an output, onsets): one rule for every `remove_*`, `unbind`
    /// and `unwire`.
    NothingToRemove,
    /// A source that moves, bound to a port its node reads only at a note's
    /// strike ([`Read::Strike`](crate::song::Read)): it could move nothing. (A
    /// constant is a setting, and is taken.)
    ReadAtStrike {
        node: NodeId,
        port: u16,
        name: &'static str,
    },
    /// An edge or output naming a channel the node does not have, or the same
    /// edge twice.
    BadEdge(NodeId),
    /// An onset edge from a node that takes no notes.
    NoNotes(NodeId),
    /// A cycle that passes through no delay.
    Cycle,
    /// A loop that is empty, or so short that its unrolled capacities have no bound.
    BadLoop,
    /// A table that would exceed [`TABLE_LIMIT`] entries, a delay or an
    /// alignment longer than [`DELAY_LIMIT`] frames, or more than 64 onset
    /// edges from one node.
    Capacity,
}

impl From<TimeError> for BuildError {
    fn from(e: TimeError) -> Self {
        BuildError::Time(e)
    }
}

/// Curve points in frames.
type Frames = Vec<(u64, f32)>;

/// The most entries any engine table may have.
pub const TABLE_LIMIT: usize = 1 << 20;
/// The longest delay, and the longest alignment the graph may insert, in frames.
pub const DELAY_LIMIT: u32 = 1 << 24;
/// The most loop passes one note's sound may span (see [`BuildError::BadLoop`]).
const PASSES: u128 = 4096;
/// The most onset edges from one node (a note's mask has one bit each).
const FANOUT: usize = 64;

/// A curve on a port: the port's index, the unit the key was typed with, the curve.
type OnPort = (u16, &'static str, Line);

/// A written note for a node of type `K`. Its id is the builder's next
/// unless it is named ([`Note::id`]).
pub struct Note<K: Takes> {
    id: Option<NoteId>,
    at: Beat,
    len: Beat,
    hit: K::Hit,
    velocity: f32,
    curves: Vec<OnPort>,
    /// Curves asked by role, put on the node's port of that role and unit
    /// when the note is written ([`SongBuilder::note`]).
    roles: Vec<(Role, &'static str, Line)>,
    continues: bool,
}

impl<K: Takes> Note<K> {
    pub fn new(at: Beat, len: Beat, hit: K::Hit) -> Note<K> {
        Note {
            id: None,
            at,
            len,
            hit,
            velocity: 1.0,
            curves: Vec::new(),
            roles: Vec::new(),
            continues: true,
        }
    }

    /// A per-note curve on the node's first per-note port of `role` in
    /// `U` ([`by_role`](crate::song::by_role)), whatever its
    /// kind: refused when it is written for a node with none
    /// ([`BuildError::NoRole`]).
    pub fn by_role<U: Unit>(mut self, role: Role, curve: Curve<U>) -> Note<K> {
        self.roles.push((role, U::NAME, curve.line));
        self
    }

    /// The same note for a node of kind `J`, which takes the same hit.
    pub(crate) fn retyped<J: Takes<Hit = K::Hit>>(self) -> Note<J> {
        let Note { id, at, len, hit, velocity, curves, roles, continues } = self;
        Note { id, at, len, hit, velocity, curves, roles, continues }
    }

    /// The note named `id`: the same note across songs, where a host keeps
    /// it sounding through a plan swap (its continuation identity). Only
    /// there is an id the writer's to state.
    pub fn id(mut self, id: NoteId) -> Note<K> {
        self.id = Some(id);
        self
    }

    pub fn velocity(mut self, v: f32) -> Note<K> {
        self.velocity = v;
        self
    }

    /// A per-note curve on one of the node's note-scope ports.
    pub fn curve<U: Unit>(mut self, port: Port<K, U>, curve: Curve<U>) -> Note<K> {
        self.curves.push((port.index(), U::NAME, curve.line));
        self
    }

    /// Leave the note out of the continuation set: a plan swap strikes it afresh.
    pub fn restrike(mut self) -> Note<K> {
        self.continues = false;
        self
    }
}

#[derive(Clone)]
pub(crate) struct Added {
    id: NodeId,
    ident: Ident,
    shape: Shape,
    make: Make,
    /// What it is in a dry song ([`Kind::bypass`]).
    bypass: Bypass,
    same_hit: Same,
    delay: Option<u32>,
    takes_notes: bool,
    /// What a dry song does with it: its own, so a mark goes with its node
    /// (one put in its place under its name starts unmarked).
    dry: DryMarks,
}

/// A node's marks for a dry song ([`Song::dry`]): kept whole
/// ([`SongBuilder::keep_dry`]), the ports whose drivers are kept
/// ([`SongBuilder::keep_bound_dry`]) and those whose drivers go
/// ([`SongBuilder::drop_bound_dry`]).
#[derive(Clone, Default)]
struct DryMarks {
    whole: bool,
    keep: Vec<u16>,
    drop: Vec<u16>,
}

/// Whether a recipe plays a hit with these values on its ports read at the
/// strike, erased (none: the recipe is not of the note's kind, as a dry
/// song's stand-in is not).
pub(crate) type Plays = fn(&(dyn Any + Send + Sync), &(dyn Any + Send + Sync), &[(u16, f32)])
    -> Option<Result<(), Cannot>>;

fn plays<K: Kind>(
    recipe: &(dyn Any + Send + Sync),
    hit: &(dyn Any + Send + Sync),
    struck: &[(u16, f32)],
) -> Option<Result<(), Cannot>> {
    let recipe = recipe.downcast_ref::<K>()?;
    let hit = hit.downcast_ref::<K::Hit>()?;
    let strikes = || struck.iter().try_for_each(|&(p, v)| recipe.strikes(hit, p, v));
    Some(recipe.plays(hit).and_then(|()| strikes()))
}

/// A recipe's dry self, erased.
pub(crate) type Bypass = Arc<dyn Fn(Prepare) -> Option<Box<dyn Node>> + Send + Sync>;

/// A handle as a typed method received it: the id, and the kind it was typed with.
type Handle = (NodeId, TypeId);

#[derive(Clone)]
pub(crate) struct Pending {
    node: Handle,
    id: NoteId,
    origin: Origin,
    at: Beat,
    len: Beat,
    hit: Arc<dyn Any + Send + Sync>,
    playable: bool,
    /// Whether its node's recipe plays it ([`Kind::plays`]).
    plays: Plays,
    velocity: f32,
    curves: Vec<OnPort>,
    continues: bool,
}

/// A source bound to a node-scope port.
#[derive(Clone)]
pub(crate) struct Bound {
    node: Handle,
    port: u16,
    unit: &'static str,
    src: Src,
}

#[derive(Clone)]
struct ModEdge {
    from: Handle,
    /// Which output of the source drives the port (its kind checked by `from`).
    tap: Tap<()>,
    to: Handle,
    port: u16,
    unit: &'static str,
    lo: f32,
    hi: f32,
}

#[derive(Clone)]
struct OnsetEdge {
    id: OnsetId,
    from: Handle,
    to: Handle,
    pred: Pred,
}

/// One onset edge, as [`SongBuilder::onsets`] made it: what
/// [`SongBuilder::remove_onset`] takes. It names its two nodes and its place
/// among the onset edges of the song it was made in (and of every edit of it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnsetId {
    from: NodeId,
    to: NodeId,
    n: u32,
}

/// The graph as the writer stated it.
#[derive(Clone, Default)]
pub(crate) struct Authored {
    nodes: Vec<Added>,
    audio: Vec<(Handle, u16, Handle, u16)>,
    mods: Vec<ModEdge>,
    outs: Vec<(Handle, u16, u16)>,
    onsets: Vec<OnsetEdge>,
    /// Onset edges made so far (each takes the next number).
    onsets_made: u32,
}

pub struct SongBuilder {
    map: TempoMap,
    authored: Authored,
    /// The graph of the song this builder was made from, while no node or
    /// edge has changed.
    graph: Option<Arc<Graph>>,
    notes: Vec<Pending>,
    bound: Vec<Bound>,
    looped: Option<(Beat, Beat, Turn)>,
    /// A removal named a handle no node here has: `build` refuses with this.
    refused: Option<BuildError>,
    /// The ids the next node and the next note take where none is named:
    /// one past the highest yet (a named id that one takes is refused at
    /// `build` as a duplicate); none where they are spent. (Each is born
    /// apart as well: [`Origin`].)
    next: (Option<u32>, Option<u32>),
    lineage: Lineage,
    /// While a writer names what it adds by scope ([`SongBuilder::scope`]):
    /// the scope, and the nodes and notes added in it so far.
    scope: Option<Named>,
}

/// A scope of named ids: its number, and the nodes and notes named in it.
#[derive(Clone, Copy, Debug)]
struct Named {
    n: u32,
    nodes: u32,
    notes: u32,
}

/// The scopes there are (`1..SCOPES`), and the nodes and the notes each
/// names: a scope's nodes are ids `n << 12` on, its notes `n << 20` on.
pub const SCOPES: u32 = 1 << 12;
pub const SCOPE_NODES: u32 = 1 << 12;
pub const SCOPE_NOTES: u32 = 1 << 20;

/// Which builder a song comes of: made new by [`SongBuilder::new`], kept by
/// the song it builds and by every [`Song::edit`] of it. Opaque: two
/// builders made apart are never of one lineage, whatever ids their nodes
/// share (it is an identity, not a number). What writes into a builder for a
/// song (a tape's material) checks it.
#[derive(Clone, Debug)]
pub struct Lineage(Arc<()>);

impl PartialEq for Lineage {
    fn eq(&self, other: &Lineage) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Lineage {}

/// What refused a curve's points: a time the map cannot hold, or a point
/// (where one is to blame: out of range, not a number, out of order).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Fault {
    Time(TimeError),
    Point(Option<(Beat, f32)>),
}

impl Fault {
    /// The time it is, if it is one (a composed source says no more).
    fn time(self) -> Option<TimeError> {
        match self {
            Fault::Time(t) => Some(t),
            Fault::Point(_) => None,
        }
    }

    /// The refusal of `port` of `node` (its shape `shape`) this is.
    fn of(self, node: NodeId, port: u16, shape: Option<Shape>) -> BuildError {
        match self {
            Fault::Time(t) => BuildError::Time(t),
            Fault::Point(p) => BuildError::BadCurve {
                node,
                port,
                name: port_name(shape, port),
                at: p.map(|p| p.0),
                value: p.map(|p| p.1.to_bits()),
            },
        }
    }
}

/// The value of `lo ..= hi` outside `spec`'s range (its bits), if one is a
/// number: the end that reaches out.
fn outside(spec: &PortSpec, lo: f64, hi: f64) -> Option<u32> {
    let out = if lo < f64::from(spec.lo) { lo } else { hi };
    out.is_finite().then(|| (out as f32).to_bits())
}

/// Port `port`'s name in `shape` ("" for none).
fn port_name(shape: Option<Shape>, port: u16) -> &'static str {
    match shape.and_then(|s| s.ports.get(usize::from(port))) {
        Some(p) => p.name,
        None => "",
    }
}

/// The births of the notes and nodes builders number, one each, never
/// twice in a run ([`Origin`]).
static BIRTHS: AtomicU64 = AtomicU64::new(1);

/// A birth of its own.
fn born() -> Origin {
    Origin::Built(BIRTHS.fetch_add(1, Ordering::Relaxed))
}

/// The next id after `id` was taken, from `next` (none: spent).
fn past(next: Option<u32>, id: u32) -> Option<u32> {
    match next {
        Some(n) if id < n => Some(n),
        Some(_) => id.checked_add(1),
        None => None,
    }
}

fn handle<K: 'static>(node: NodeRef<K>) -> Handle {
    (node.id(), TypeId::of::<K>())
}

/// Whether a path of `edges` (from, to) leads from `from` to `to` in one or
/// more steps.
fn reaches(edges: &[(NodeId, NodeId)], from: NodeId, to: NodeId) -> bool {
    let mut seen: Vec<NodeId> = Vec::new();
    let mut todo = vec![from];
    while let Some(n) = todo.pop() {
        for &(f, t) in edges {
            if f == n {
                if t == to {
                    return true;
                }
                if !seen.contains(&t) {
                    seen.push(t);
                    todo.push(t);
                }
            }
        }
    }
    false
}

impl Song {
    /// The song made dry, by rule, for a contact sheet's other half:
    /// - a node of class [`Effect`](Class::Effect) is left out: what goes in
    ///   comes out, late by its latency ([`Kind::bypass`]: an effect's dry
    ///   twin where it has one), and drives nothing else: its modulation and
    ///   onset edges go (its notes, still in their lanes, press nothing); one
    ///   on a cycle is muted instead (nothing comes out of it, audio,
    ///   modulation or onsets: it breaks the cycle as a delay does, where
    ///   left out its feedback would go round untamed); the graph's own
    ///   delays stay;
    /// - every port of a voice or an effect that moves is held at its dry
    ///   default ([`PortSpec::dry_default`](crate::song::PortSpec)): a bound source
    ///   whose value moves and every modulation edge into it are dropped; a
    ///   source whose value never moves, however it is written (a constant,
    ///   a curve of one value, an oscillator mapped onto one value, a product
    ///   with nothing), is a setting, and stays; a port whose driver was an
    ///   effect taken out is held at its dry default too;
    /// - a voice and its notes, with their own per-note curves, stay; a mix
    ///   stage (class [`Mix`](Class::Mix), a dry twin among them) stays as it
    ///   is, what drives its ports too (a fader's ride is writing);
    /// - what the song marks to keep ([`SongBuilder::keep_dry`],
    ///   [`SongBuilder::keep_bound_dry`]) stays too; what it marks to drop
    ///   ([`SongBuilder::drop_bound_dry`]) goes, on any node, its port held at
    ///   its dry default (a take placed on a side is in the middle dry).
    pub fn dry(&self) -> Result<Song, BuildError> {
        let mut b = self.edit();
        b.dry();
        b.build()
    }

    /// A builder holding everything this song holds, to add to or take from.
    /// While only notes, port sources and the loop change, the song it builds
    /// shares this song's graph by `Arc`, and a host keeps every node.
    pub fn edit(&self) -> SongBuilder {
        SongBuilder {
            map: self.map.clone(),
            authored: (*self.authored).clone(),
            graph: Some(self.graph.clone()),
            notes: self.notes.to_vec(),
            bound: self.bound.to_vec(),
            looped: self.authored_loop,
            refused: None,
            next: self.next,
            lineage: self.lineage.clone(),
            scope: None,
        }
    }
}

impl SongBuilder {
    pub fn new(map: TempoMap) -> SongBuilder {
        SongBuilder {
            map,
            authored: Authored::default(),
            graph: None,
            notes: Vec::new(),
            bound: Vec::new(),
            looped: None,
            refused: None,
            next: (Some(1), Some(1)),
            lineage: Lineage(Arc::new(())),
            scope: None,
        }
    }

    /// Name what is added from now on by scope `n` (`1..SCOPES`): each node
    /// and note added without an id of its own takes the scope's next, as
    /// [`SongBuilder::add_as`] does. Two builders whose writers add the same
    /// things in the same order in a scope name them alike: a host keeps
    /// those nodes, their state and their sounding notes through a swap from
    /// one song to the other, whatever else was added before them. Naming
    /// scope `n` again starts it again (its ids are then taken twice, and
    /// `build` refuses the duplicate); a scope out of range, or one that
    /// names more than [`SCOPE_NODES`] nodes or [`SCOPE_NOTES`] notes, is
    /// refused at `build` as spent ids.
    pub fn scope(&mut self, n: u32) {
        if n == 0 || n >= SCOPES {
            self.refused.get_or_insert(BuildError::IdsSpent);
            return;
        }
        self.scope = Some(Named {
            n,
            nodes: 0,
            notes: 0,
        });
    }

    /// Add with ids of the builder's own again (born apart).
    pub fn unscope(&mut self) {
        self.scope = None;
    }

    /// Notes named in the scope from now on take ids from `from` on: a
    /// writer that names a phrase's notes by its place, whatever it wrote
    /// before. Nothing outside a scope.
    pub fn notes_from(&mut self, from: u32) {
        if let Some(sc) = &mut self.scope {
            sc.notes = from;
        }
    }

    /// Node `node` keeps at least `voices` voices in any song: a host keeps
    /// a node only into a song that needs no more of it than the last did,
    /// and a writer whose notes differ from song to song (answering edits)
    /// holds its pool still so. More voices than its notes need are kept
    /// where they need more.
    pub fn voices<K: Kind>(&mut self, node: NodeRef<K>, voices: u32) {
        let id = node.id();
        if let Some(a) = self.authored.nodes.iter_mut().rfind(|a| a.id == id) {
            a.shape.fixed_pool = a.shape.fixed_pool.max(voices);
        }
    }

    /// The scope names are made in now, if any (its number).
    pub fn scoped(&self) -> Option<u32> {
        self.scope.map(|sc| sc.n)
    }

    /// The tempo map the song is built on: where its beats fall in frames.
    pub fn map(&self) -> &TempoMap {
        &self.map
    }

    /// The lineage it builds for: its own, or the song's it edits.
    pub fn lineage(&self) -> &Lineage {
        &self.lineage
    }

    /// Check that a handle names a node of its kind here, or remember the refusal.
    fn check(&mut self, (id, kind): Handle) -> bool {
        match self.authored.nodes.iter().find(|n| n.id == id) {
            Some(n) if n.ident.kind == kind => true,
            Some(_) => {
                self.refused.get_or_insert(BuildError::WrongKind(id));
                false
            }
            None => {
                self.refused.get_or_insert(BuildError::UnknownNode(id));
                false
            }
        }
    }

    /// Check that `port` of the node `h` names is a node-scope port of unit
    /// `unit`, exactly as binding checks it, or remember the refusal.
    fn check_port(&mut self, h: Handle, port: u16, unit: &'static str) -> bool {
        if !self.check(h) {
            return false;
        }
        let shape = self
            .authored
            .nodes
            .iter()
            .find(|n| n.id == h.0)
            .map(|n| n.shape);
        if shape.is_some_and(|s| bindable(s, port, unit).is_some()) {
            true
        } else {
            let bad = Fault::Point(None).of(h.0, port, shape);
            self.refused.get_or_insert(bad);
            false
        }
    }

    /// Add a node of kind `K`, its id the next ([`SongBuilder::add_as`]
    /// names one).
    pub fn add<K: Kind>(&mut self, recipe: K) -> NodeRef<K> {
        if let Some(sc) = &mut self.scope {
            if sc.nodes >= SCOPE_NODES {
                self.refused.get_or_insert(BuildError::IdsSpent);
                return NodeRef::new(NodeId(u32::MAX));
            }
            let id = NodeId((sc.n << 12) | sc.nodes);
            sc.nodes += 1;
            return self.add_from(id, recipe, Origin::Named);
        }
        match self.next.0 {
            Some(n) => self.add_from(NodeId(n), recipe, born()),
            None => {
                // (Every id taken: refused at `build`, the handle names none.)
                self.refused.get_or_insert(BuildError::IdsSpent);
                NodeRef::new(NodeId(u32::MAX))
            }
        }
    }

    /// Add a node of kind `K` named `id`: the same node across songs, where a
    /// host keeps it and its state through a plan swap.
    pub fn add_as<K: Kind>(&mut self, id: NodeId, recipe: K) -> NodeRef<K> {
        self.add_from(id, recipe, Origin::Named)
    }

    /// Add a node of kind `K` at `id`, of `origin`.
    fn add_from<K: Kind>(&mut self, id: NodeId, recipe: K, origin: Origin) -> NodeRef<K> {
        self.next.0 = past(self.next.0, id.0);
        self.graph = None;
        // One port table and one modulation table: the kind's, whatever its shape names.
        let shape = Shape {
            ports: K::PORTS,
            mods: K::MODS,
            ..recipe.shape()
        };
        let delay = (&recipe as &dyn Any)
            .downcast_ref::<Delay>()
            .map(|d| d.frames);
        let recipe = Arc::new(recipe);
        let made = recipe.clone();
        let dry = recipe.clone();
        self.authored.nodes.push(Added {
            id,
            ident: Ident {
                kind: TypeId::of::<K>(),
                recipe,
                same: same::<K>,
                origin,
            },
            shape,
            make: Arc::new(move |prep| made.make(prep)),
            bypass: Arc::new(move |prep| dry.bypass(prep)),
            same_hit: same::<K::Hit>,
            delay,
            takes_notes: TypeId::of::<K::Hit>() != TypeId::of::<NoNotes>(),
            dry: DryMarks::default(),
        });
        NodeRef::new(id)
    }

    /// Write `note` for `node`; it takes the next note id unless it names one.
    pub fn note<K: Kind>(&mut self, node: NodeRef<K>, mut note: Note<K>) {
        for (role, unit, line) in std::mem::take(&mut note.roles) {
            let Some(port) = crate::song::by_role(K::PORTS, role, unit) else {
                let id = node.id();
                self.refused.get_or_insert(BuildError::NoRole { node: id, role });
                return;
            };
            note.curves.push((port, unit, line));
        }
        let scoped = match (&mut self.scope, note.id) {
            (Some(sc), None) if sc.notes < SCOPE_NOTES => {
                let id = NoteId((sc.n << 20) | sc.notes);
                sc.notes += 1;
                Some(id)
            }
            (Some(_), None) => {
                self.refused.get_or_insert(BuildError::IdsSpent);
                return;
            }
            _ => None,
        };
        let (id, origin) = match (note.id.or(scoped), self.next.1) {
            (Some(id), _) => (id, Origin::Named),
            (None, Some(n)) => (NoteId(n), born()),
            (None, None) => {
                self.refused.get_or_insert(BuildError::IdsSpent);
                return;
            }
        };
        self.next.1 = past(self.next.1, id.0);
        self.notes.push(Pending {
            node: handle(node),
            id,
            origin,
            at: note.at,
            len: note.len,
            playable: K::playable(&note.hit),
            plays: plays::<K>,
            hit: Arc::new(note.hit),
            velocity: note.velocity,
            curves: note.curves,
            continues: note.continues,
        });
    }

    /// Take out the written note `id` (one a song this was made from holds).
    pub fn remove_note(&mut self, id: NoteId) {
        let before = self.notes.len();
        self.notes.retain(|n| n.id != id);
        self.removed(before, self.notes.len());
    }

    /// A removal that took nothing out (`before` as many as `after`) is
    /// refused at `build`.
    fn removed(&mut self, before: usize, after: usize) {
        if before == after {
            self.refused.get_or_insert(BuildError::NothingToRemove);
        }
    }

    /// Drive a port with a curve, an oscillator, a live word, or a sum or
    /// product of them (song or engine clock, as each part is). A node-scope
    /// port is the node's; a note-scope port is every note's (the source
    /// sampled for each note, at the frames it is read), where a note's own
    /// curve on that port does not drive it: a note's curve is writing, a
    /// binding is modulation (a dry song keeps the one and holds the other
    /// at its dry default where it moves).
    pub fn bind<K: 'static, U: Unit>(
        &mut self,
        node: NodeRef<K>,
        port: Port<K, U>,
        source: impl std::convert::Into<Source<U>>,
    ) {
        self.bound.push(Bound {
            node: handle(node),
            port: port.index(),
            unit: U::NAME,
            src: source.into().src,
        });
    }

    /// Take out what `bind` put on a port (it returns to its default). A
    /// handle naming no node of its kind here is refused at `build`.
    pub fn unbind<K: 'static, U: Unit>(&mut self, node: NodeRef<K>, port: Port<K, U>) {
        let h = handle(node);
        if self.check_port(h, port.index(), U::NAME) {
            let before = self.bound.len();
            self.bound
                .retain(|b| !(b.node == h && b.port == port.index()));
            self.removed(before, self.bound.len());
        }
    }

    /// Take out a node with everything that names it: its notes, the sources
    /// on its ports, and every edge and onset edge into or out of it.
    pub fn remove_node<K: 'static>(&mut self, node: NodeRef<K>) {
        let h = handle(node);
        if !self.check(h) {
            return;
        }
        self.graph = None;
        let id = h.0;
        let a = &mut self.authored;
        a.nodes.retain(|n| n.id != id);
        a.audio.retain(|e| e.0.0 != id && e.2.0 != id);
        a.mods.retain(|e| e.from.0 != id && e.to.0 != id);
        a.outs.retain(|e| e.0.0 != id);
        a.onsets.retain(|e| e.from.0 != id && e.to.0 != id);
        self.notes.retain(|n| n.node.0 != id);
        self.bound.retain(|b| b.node.0 != id);
    }

    /// Take out the audio edge from output `out` of `from` into input `input` of `to`.
    pub fn remove_audio<A: 'static, B: 'static>(
        &mut self,
        from: NodeRef<A>,
        out: u16,
        to: NodeRef<B>,
        input: u16,
    ) {
        let (f, t) = (handle(from), handle(to));
        if self.check(f) && self.check(t) {
            self.graph = None;
            let before = self.authored.audio.len();
            self.authored.audio.retain(|e| *e != (f, out, t, input));
            self.removed(before, self.authored.audio.len());
        }
    }

    /// Take out the modulation edge driving `port` of `to` (it returns to its default).
    pub fn remove_modulation<B: 'static, U: Unit>(&mut self, to: NodeRef<B>, port: Port<B, U>) {
        let t = handle(to);
        if self.check_port(t, port.index(), U::NAME) {
            self.graph = None;
            let before = self.authored.mods.len();
            self.authored
                .mods
                .retain(|e| !(e.to == t && e.port == port.index()));
            self.removed(before, self.authored.mods.len());
        }
    }

    /// Take out the output edge from `out` of `from` to `channel`.
    pub fn remove_output<K: 'static>(&mut self, from: NodeRef<K>, out: u16, channel: u16) {
        let f = handle(from);
        if self.check(f) {
            self.graph = None;
            let before = self.authored.outs.len();
            self.authored.outs.retain(|e| *e != (f, out, channel));
            self.removed(before, self.authored.outs.len());
        }
    }

    /// Take out the onset edges from `from` to `to`.
    pub fn remove_onsets<A: 'static, B: 'static>(&mut self, from: NodeRef<A>, to: NodeRef<B>) {
        let (f, t) = (handle(from), handle(to));
        if self.check(f) && self.check(t) {
            self.graph = None;
            let before = self.authored.onsets.len();
            self.authored.onsets.retain(|e| !(e.from == f && e.to == t));
            self.removed(before, self.authored.onsets.len());
        }
    }

    /// Take out one onset edge. One this builder's song does not hold is
    /// refused at `build`.
    pub fn remove_onset(&mut self, id: OnsetId) {
        let before = self.authored.onsets.len();
        self.authored.onsets.retain(|e| e.id != id);
        self.graph = None;
        self.removed(before, self.authored.onsets.len());
    }

    /// Take out the loop.
    pub fn unloop(&mut self) {
        self.looped = None;
    }

    /// Sum audio output `out` of `from` into audio input `input` of `to`.
    pub fn audio<A: 'static, B: 'static>(
        &mut self,
        from: NodeRef<A>,
        out: u16,
        to: NodeRef<B>,
        input: u16,
    ) {
        self.graph = None;
        self.authored
            .audio
            .push((handle(from), out, handle(to), input));
    }

    /// `from`'s two outputs into `into`'s two inputs, left to left and right
    /// to right.
    pub fn wire(&mut self, from: Pair, into: Pair) {
        self.graph = None;
        for (out, input) in from.channels().into_iter().zip(into.channels()) {
            self.authored.audio.push((from.node, out, into.node, input));
        }
    }

    /// Takes out the edges [`SongBuilder::wire`] made from `from` into
    /// `into` (none there: refused at `build`, as every removal of nothing
    /// is).
    pub fn unwire(&mut self, from: Pair, into: Pair) {
        self.graph = None;
        let edges: Vec<_> = (from.channels().into_iter().zip(into.channels()))
            .map(|(out, input)| (from.node, out, into.node, input))
            .collect();
        let before = self.authored.audio.len();
        self.authored.audio.retain(|e| !edges.contains(e));
        self.removed(before, self.authored.audio.len());
    }

    /// `from` wired into `next`'s inputs 0 and 1: `next`'s two outputs, the
    /// chain's sound so far.
    pub fn chain<K: 'static>(&mut self, from: Pair, next: NodeRef<K>) -> Pair {
        self.wire(from, next.pair());
        next.pair()
    }

    /// `from`'s two outputs on the song's channels `left` and `right`.
    pub fn output_pair(&mut self, from: Pair, [left, right]: [u16; 2]) {
        self.graph = None;
        let [l, r] = from.channels();
        self.authored.outs.push((from.node, l, left));
        self.authored.outs.push((from.node, r, right));
    }

    /// Drive a node-scope port of `to` with an output of `from`, its range
    /// mapped by `map`. An audio-rate port follows it sample by sample (FM,
    /// AM, ring modulation); a block-rate port reads it once a quantum.
    pub fn modulate<A: 'static, B: 'static, U: Unit>(
        &mut self,
        from: NodeRef<A>,
        tap: impl std::convert::Into<Tap<A>>,
        to: NodeRef<B>,
        port: Port<B, U>,
        map: Map<U>,
    ) {
        self.graph = None;
        let tap = match tap.into() {
            Tap::Audio(o) => Tap::Audio(o),
            Tap::Mod(m) => Tap::Mod(ModOut::new(m.index())),
        };
        self.authored.mods.push(ModEdge {
            from: handle(from),
            tap,
            to: handle(to),
            port: port.index(),
            unit: U::NAME,
            lo: map.lo,
            hi: map.hi,
        });
    }

    /// Send audio output `out` of `from` to output channel `channel`.
    pub fn output<K: 'static>(&mut self, from: NodeRef<K>, out: u16, channel: u16) {
        self.graph = None;
        self.authored.outs.push((handle(from), out, channel));
    }

    /// Deliver to `to` an [`Onset`](crate::song::What::Onset) on the frame each
    /// note of `from` starts (written or injected, but not a late start), for
    /// the notes whose hit `filter` passes. The filter may capture state (a
    /// threshold) and should be a pure function of the hit. It never runs on
    /// the audio thread: it is applied to written notes here, at build, and to
    /// an injected one when the host takes it in (`Host::inject`), once for
    /// every graph that may be in force when it lands. An edit that keeps the
    /// graph keeps its filter. Returns the edge, for
    /// [`remove_onset`](SongBuilder::remove_onset).
    pub fn onsets<A: Kind, B: 'static>(
        &mut self,
        from: NodeRef<A>,
        to: NodeRef<B>,
        filter: impl Fn(&A::Hit) -> bool + Send + Sync + 'static,
    ) -> OnsetId {
        self.graph = None;
        let pred: Pred =
            Arc::new(move |h: &dyn Any| h.downcast_ref::<A::Hit>().is_some_and(&filter));
        let id = OnsetId {
            from: from.id(),
            to: to.id(),
            n: self.authored.onsets_made,
        };
        self.authored.onsets_made = self.authored.onsets_made.wrapping_add(1);
        self.authored.onsets.push(OnsetEdge {
            id,
            from: handle(from),
            to: handle(to),
            pred,
        });
        id
    }

    pub fn looped(&mut self, from: Beat, to: Beat, turn: Turn) {
        self.looped = Some((from, to, turn));
    }

    /// Keeps `node` as it is in a dry song ([`Song::dry`]): an effect not
    /// left out.
    /// A handle of another kind at that id, or of no node, is refused at
    /// `build`, as every typed call's is.
    pub fn keep_dry<K: 'static>(&mut self, node: NodeRef<K>) {
        if !self.check(handle(node)) {
            return;
        }
        if let Some(marks) = self.marks(node.id()) {
            marks.whole = true;
        }
    }

    /// The dry marks of node `id` (checked to be here).
    fn marks(&mut self, id: NodeId) -> Option<&mut DryMarks> {
        let n = self.authored.nodes.iter_mut().find(|n| n.id == id)?;
        Some(&mut n.dry)
    }

    /// Keeps what drives `port` of `node` (a bound source or a modulation
    /// edge) in a dry song ([`Song::dry`]): a gain curve that is part of the
    /// writing, not an effect's movement.
    /// A handle or port the song does not have is refused at `build`.
    pub fn keep_bound_dry<K: 'static, U: Unit>(&mut self, node: NodeRef<K>, port: Port<K, U>) {
        if !self.check_port(handle(node), port.index(), U::NAME) {
            return;
        }
        if let Some(marks) = self.marks(node.id())
            && !marks.keep.contains(&port.index())
        {
            marks.keep.push(port.index());
        }
    }

    /// Takes what drives `port` of `node` (a bound source, a setting too, or
    /// a modulation edge) out of a dry song ([`Song::dry`]), the port held at
    /// its dry default: a placement on a mix stage (a take put on a side, a
    /// band folded to the middle) that is the wet's, not the writing's. It
    /// is a binding's, not a node's: the node stays (in a loop too: a mix
    /// stage is never muted), and its other ports as they are. A port marked
    /// both to keep and to drop is refused at `build`, as is a handle or
    /// port the song does not have.
    pub fn drop_bound_dry<K: 'static, U: Unit>(&mut self, node: NodeRef<K>, port: Port<K, U>) {
        if !self.check_port(handle(node), port.index(), U::NAME) {
            return;
        }
        if let Some(marks) = self.marks(node.id())
            && !marks.drop.contains(&port.index())
        {
            marks.drop.push(port.index());
        }
    }

    /// Makes this builder's song its dry self (see [`Song::dry`]).
    fn dry(&mut self) {
        let a = &mut self.authored;
        let keep: Vec<NodeId> = a
            .nodes
            .iter()
            .filter(|n| n.dry.whole)
            .map(|n| n.id)
            .collect();
        // An effect on a cycle is muted: nothing comes out of it, so it
        // breaks the cycle as a delay would (left out, its feedback would go
        // round with no effect to tame it). Any other effect is left out. The
        // graph's own delays are kept: their dry self is themselves.
        let edges: Vec<(NodeId, NodeId)> = a.audio.iter().map(|(f, _, t, _)| (f.0, t.0)).collect();
        let on_cycle = |id: NodeId| reaches(&edges, id, id);
        // Every effect dry() takes out, left out or muted: it drives nothing
        // but what its dry self passes (audio, for one left out).
        let mut muted = Vec::new();
        let mut left = Vec::new();
        for n in a.nodes.iter_mut() {
            if n.delay.is_some() || n.shape.class != Class::Effect || keep.contains(&n.id) {
                continue;
            }
            if on_cycle(n.id) {
                muted.push(n.id);
                continue;
            }
            left.push(n.id);
            let (bypass, shape) = (n.bypass.clone(), n.shape);
            n.make = Arc::new(move |prep| crate::song::dry::dry_node(bypass.as_ref(), shape, prep));
            n.ident.recipe = Arc::new(crate::song::dry::DryRecipe {
                inner: n.ident.recipe.clone(),
                same: n.ident.same,
            });
            n.ident.same = crate::song::dry::same_dry;
        }
        let gone = |id: NodeId| muted.contains(&id) || left.contains(&id);
        // A muted effect sends nothing at all; any effect taken out sends no
        // control: no modulation (a left-out effect's zeroed control output
        // would still map onto its edge's range) and no onsets (its notes
        // still sound in the engine's lanes).
        a.audio.retain(|(f, _, _, _)| !muted.contains(&f.0));
        a.outs.retain(|(f, _, _)| !muted.contains(&f.0));
        a.onsets.retain(|o| !gone(o.from.0));
        // Every port that moves held at its dry default, but a mix stage's, a
        // kept node's and a kept port's. A source whose value never moves is
        // a setting, and stays, however it is written (folded as `build`
        // folds it). A port whose driver is an effect taken out is held there
        // too, whoever it is: its destination is noted before its edge goes.
        let whole: Vec<NodeId> = a
            .nodes
            .iter()
            .filter(|n| n.shape.class == Class::Mix || keep.contains(&n.id))
            .map(|n| n.id)
            .collect();
        let marked = |of: fn(&DryMarks) -> &Vec<u16>| -> Vec<(NodeId, u16)> {
            (a.nodes.iter())
                .flat_map(|n| of(&n.dry).iter().map(|p| (n.id, *p)))
                .collect()
        };
        let ports = marked(|m| &m.keep);
        let dropped = marked(|m| &m.drop);
        let kept = |node: NodeId, port: u16| {
            !dropped.contains(&(node, port))
                && (whole.contains(&node) || ports.contains(&(node, port)))
        };
        let mut held: Vec<(Handle, u16, &'static str)> = Vec::new();
        a.mods.retain(|m| {
            let stays = kept(m.to.0, m.port) && !gone(m.from.0);
            if !stays {
                held.push((m.to, m.port, m.unit));
            }
            stays
        });
        let map = &self.map;
        let setting = |src: &Src| matches!(expr(map, src), Ok(Expr::Const(_)));
        self.bound.retain(|b| {
            let drop = dropped.contains(&(b.node.0, b.port));
            let stays = !drop && (setting(&b.src) || kept(b.node.0, b.port));
            if !stays {
                held.push((b.node, b.port, b.unit));
            }
            stays
        });
        // A port whose dry value is not its default is held there. (A port
        // has one driver, a bound source or an edge: `build` refuses a
        // second, so each port is held at most once.)
        for (node, port, unit) in held {
            let spec = a
                .nodes
                .iter()
                .find(|n| n.id == node.0)
                .and_then(|n| n.shape.ports.get(usize::from(port)));
            if let Some(spec) = spec.filter(|s| s.dry_default.to_bits() != s.default.to_bits()) {
                self.bound.push(Bound {
                    node,
                    port,
                    unit,
                    src: Src::Line(Line::Constant(spec.dry_default)),
                });
            }
        }
        self.graph = None;
    }

    pub fn build(self) -> Result<Song, BuildError> {
        let SongBuilder {
            map,
            authored,
            graph,
            notes,
            bound,
            looped,
            refused,
            next,
            lineage,
            scope: _,
        } = self;
        if let Some(e) = refused {
            return Err(e);
        }
        let graph = match graph {
            Some(g) => g,
            None => Arc::new(compile_graph(&authored)?),
        };
        let looped_frames = match looped {
            None => None,
            Some((a, b, turn)) => {
                let (start, end) = (map.frame(a)?.0, map.frame(b)?.0);
                if end <= start {
                    return Err(BuildError::BadLoop);
                }
                Some(Looped { start, end, turn })
            }
        };
        let lanes = resolve_notes(&map, &graph, &notes)?;
        let (binds, live) = resolve_binds(&map, &graph, &bound)?;
        let (pools, mut caps) = capacities(&graph, &lanes, looped_frames)?;
        caps.live = live;
        Ok(Song {
            map,
            authored: Arc::new(authored),
            notes: notes.into(),
            bound: bound.into(),
            authored_loop: looped,
            graph,
            lanes: lanes.into(),
            binds: binds.into(),
            pools: pools.into(),
            looped: looped_frames,
            caps,
            next,
            lineage,
        })
    }
}

/// The node a handle names in `nodes` (sorted by id), if its kind matches.
fn find(nodes: &[NodeEntry], (id, kind): Handle) -> Result<(usize, &NodeEntry), BuildError> {
    let k = nodes
        .binary_search_by_key(&id, |n| n.id)
        .map_err(|_| BuildError::UnknownNode(id))?;
    match nodes.get(k) {
        Some(n) if n.ident.kind == kind => Ok((k, n)),
        _ => Err(BuildError::WrongKind(id)),
    }
}

/// Every port's range is finite and not empty, its default and its dry
/// default lie in it, and a note-scope port is audio rate; every modulation output's range is finite
/// and not empty; the counts of buffers and ports fit an index.
fn legal(shape: Shape) -> bool {
    let ports = shape.ports.iter().all(|p| {
        p.lo.is_finite()
            && p.hi.is_finite()
            && p.lo <= p.hi
            && p.default >= p.lo
            && p.default <= p.hi
            && p.dry_default >= p.lo
            && p.dry_default <= p.hi
            && (p.scope == Scope::Node || p.rate == Rate::Audio)
    });
    let mods = shape
        .mods
        .iter()
        .all(|m| m.lo.is_finite() && m.hi.is_finite() && m.lo < m.hi);
    // Every buffer and port has an index that fits a `u16`.
    let buffers = usize::from(shape.audio_in) + usize::from(shape.audio_out) + shape.mods.len();
    let fits = buffers <= usize::from(u16::MAX) && shape.ports.len() <= usize::from(u16::MAX);
    ports && mods && fits
}

/// The node's port `port`, if it has that scope and the unit the key was typed with.
fn port_spec(shape: Shape, port: u16, scope: Scope, unit: &str) -> Option<PortSpec> {
    shape
        .ports
        .get(usize::from(port))
        .filter(|s| s.scope == scope && s.unit == unit)
        .copied()
}

/// Port `port` of `shape` in unit `unit`, if a source may be bound to it: a
/// node-scope port, or a note-scope one (every note's).
fn bindable(shape: Shape, port: u16, unit: &str) -> Option<PortSpec> {
    port_spec(shape, port, Scope::Node, unit).or_else(|| port_spec(shape, port, Scope::Note, unit))
}

fn index32(i: usize) -> Result<u32, BuildError> {
    u32::try_from(i).map_err(|_| BuildError::Capacity)
}

fn frames32(f: u64) -> Result<u32, BuildError> {
    u32::try_from(f)
        .ok()
        .filter(|&f| f <= DELAY_LIMIT)
        .ok_or(BuildError::Capacity)
}

/// Compile the graph: nodes and edges checked, feedback loops found and cut
/// at their delays, every path aligned, the schedule and its islands.
fn compile_graph(a: &Authored) -> Result<Graph, BuildError> {
    for n in &a.nodes {
        if let Some(&port) = n.dry.keep.iter().find(|p| n.dry.drop.contains(p)) {
            return Err(BuildError::DryTwice {
                node: n.id,
                port,
                name: port_name(Some(n.shape), port),
            });
        }
    }
    let mut added = a.nodes.clone();
    added.sort_by_key(|n| n.id);
    if let Some(id) = added.windows(2).find_map(|w| match w {
        [x, y] if x.id == y.id => Some(x.id),
        _ => None,
    }) {
        return Err(BuildError::DuplicateNode(id));
    }
    if added.len() > TABLE_LIMIT {
        return Err(BuildError::Capacity);
    }
    for n in &added {
        if !legal(n.shape) {
            return Err(BuildError::BadShape(n.id));
        }
        match n.delay {
            Some(0) => return Err(BuildError::BadDelay(n.id)),
            Some(d) if d > DELAY_LIMIT => return Err(BuildError::Capacity),
            _ => {}
        }
    }
    let takes_notes: Vec<bool> = added.iter().map(|n| n.takes_notes).collect();
    let nodes: Vec<NodeEntry> = added
        .into_iter()
        .map(|n| NodeEntry {
            id: n.id,
            ident: n.ident,
            shape: n.shape,
            make: n.make,
            same_hit: n.same_hit,
            delay: n.delay,
        })
        .collect();
    let count = nodes.len();
    let mut ins: Vec<Vec<InEdge>> = vec![Vec::new(); count];

    for &(from, out, to, input) in &a.audio {
        let ((f, fe), (t, te)) = (find(&nodes, from)?, find(&nodes, to)?);
        if out >= fe.shape.audio_out {
            return Err(BuildError::BadEdge(from.0));
        }
        if input >= te.shape.audio_in {
            return Err(BuildError::BadEdge(to.0));
        }
        let edge = InEdge {
            from: index32(f)?,
            buf: fe.shape.audio_in + out,
            into: Target::Input(input),
            delay: 0,
            map: None,
        };
        ins.get_mut(t).ok_or(BuildError::BadEdge(to.0))?.push(edge);
    }
    for m in &a.mods {
        let ((f, fe), (t, te)) = (find(&nodes, m.from)?, find(&nodes, m.to)?);
        let (buf, lo, hi) = match m.tap {
            Tap::Audio(o) if o < fe.shape.audio_out => (fe.shape.audio_in + o, -1.0, 1.0),
            Tap::Mod(j) => {
                let j = j.index();
                let spec = fe
                    .shape
                    .mods
                    .get(usize::from(j))
                    .ok_or(BuildError::BadEdge(m.from.0))?;
                let buf = fe.shape.audio_in + fe.shape.audio_out + j;
                (buf, spec.lo, spec.hi)
            }
            Tap::Audio(_) => return Err(BuildError::BadEdge(m.from.0)),
        };
        let bad = Fault::Point(None).of(m.to.0, m.port, Some(te.shape));
        let spec = port_spec(te.shape, m.port, Scope::Node, m.unit).ok_or(bad)?;
        if !within(&spec, f64::from(m.lo), f64::from(m.hi)) {
            return Err(BuildError::BadSource {
                node: m.to.0,
                port: m.port,
                name: port_name(Some(te.shape), m.port),
                value: outside(&spec, f64::from(m.lo), f64::from(m.hi)),
            });
        }
        let into = ins.get_mut(t).ok_or(bad)?;
        if into.iter().any(|e| e.into == Target::Port(m.port)) {
            return Err(bad);
        }
        into.push(InEdge {
            from: index32(f)?,
            buf,
            into: Target::Port(m.port),
            delay: 0,
            map: Some([lo, hi, m.lo, m.hi]),
        });
    }
    for (t, edges) in ins.iter_mut().enumerate() {
        edges.sort_by_key(|e| (e.from, e.buf, e.into));
        if edges
            .windows(2)
            .any(|w| matches!(w, [x, y] if (x.from, x.buf, x.into) == (y.from, y.buf, y.into)))
        {
            return Err(BuildError::BadEdge(
                nodes.get(t).map_or(NodeId(0), |n| n.id),
            ));
        }
    }

    let mut master = Vec::with_capacity(a.outs.len());
    let mut channels = 1u16;
    for &(from, out, channel) in &a.outs {
        let (f, fe) = find(&nodes, from)?;
        if out >= fe.shape.audio_out || channel >= 256 {
            return Err(BuildError::BadEdge(from.0));
        }
        channels = channels.max(channel + 1);
        master.push(MasterEdge {
            from: index32(f)?,
            buf: fe.shape.audio_in + out,
            channel,
            delay: 0,
        });
    }
    master.sort_by_key(|e| (e.channel, e.from, e.buf));
    let twice = master.windows(2).find_map(|w| match w {
        [x, y] if (x.channel, x.from, x.buf) == (y.channel, y.from, y.buf) => Some(x.from),
        _ => None,
    });
    if let Some(f) = twice {
        return Err(BuildError::BadEdge(
            nodes.get(f as usize).map_or(NodeId(0), |n| n.id),
        ));
    }

    let mut onsets: Vec<Vec<OnsetOut>> = vec![Vec::new(); count];
    for o in &a.onsets {
        let ((f, fe), (t, te)) = (find(&nodes, o.from)?, find(&nodes, o.to)?);
        if takes_notes.get(f) != Some(&true) {
            return Err(BuildError::NoNotes(fe.id));
        }
        // A delay keeps only history: it never reads events.
        if te.delay.is_some() {
            return Err(BuildError::BadEdge(te.id));
        }
        let outs = onsets.get_mut(f).ok_or(BuildError::NoNotes(fe.id))?;
        if outs.len() == FANOUT {
            return Err(BuildError::Capacity);
        }
        outs.push(OnsetOut {
            to: index32(t)?,
            pred: o.pred.clone(),
        });
    }

    let groups = schedule(&nodes, &ins)?;
    let latency = align(&nodes, &mut ins, &mut master, &groups)?;
    let islands = islands(&nodes, &ins, &groups);
    Ok(Graph {
        id: GRAPHS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        nodes,
        ins,
        master,
        groups,
        onsets,
        islands,
        latency,
        channels,
    })
}

/// The graph's strongly connected parts, each sorted (Kosaraju, iterative).
fn components(succ: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let count = succ.len();
    let mut seen = vec![false; count];
    let mut finished = Vec::with_capacity(count);
    for s in 0..count {
        if seen.get(s) == Some(&true) {
            continue;
        }
        if let Some(x) = seen.get_mut(s) {
            *x = true;
        }
        let mut stack = vec![(s, 0usize)];
        while let Some(&mut (v, ref mut i)) = stack.last_mut() {
            match succ.get(v).and_then(|s| s.get(*i)).copied() {
                Some(w) => {
                    *i += 1;
                    if seen.get(w) == Some(&false) {
                        if let Some(x) = seen.get_mut(w) {
                            *x = true;
                        }
                        stack.push((w, 0));
                    }
                }
                None => {
                    stack.pop();
                    finished.push(v);
                }
            }
        }
    }
    let mut pred: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (u, ws) in succ.iter().enumerate() {
        for &w in ws {
            if let Some(p) = pred.get_mut(w) {
                p.push(u);
            }
        }
    }
    let mut part = vec![usize::MAX; count];
    let mut parts = Vec::new();
    for &s in finished.iter().rev() {
        if part.get(s) != Some(&usize::MAX) {
            continue;
        }
        let id = parts.len();
        let mut members = Vec::new();
        let mut stack = vec![s];
        if let Some(x) = part.get_mut(s) {
            *x = id;
        }
        while let Some(v) = stack.pop() {
            members.push(v);
            for &u in pred.get(v).into_iter().flatten() {
                if part.get(u) == Some(&usize::MAX) {
                    if let Some(x) = part.get_mut(u) {
                        *x = id;
                    }
                    stack.push(u);
                }
            }
        }
        members.sort_unstable();
        parts.push(members);
    }
    parts
}

/// The schedule: each strongly connected part is a group, in an order where
/// every edge between groups runs forward. A part with a cycle must hold a
/// delay, and must order once the edges out of its delays are set aside;
/// otherwise some cycle passes through no delay.
fn schedule(nodes: &[NodeEntry], ins: &[Vec<InEdge>]) -> Result<Vec<Group>, BuildError> {
    let mut succ: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for (t, edges) in ins.iter().enumerate() {
        for e in edges {
            if let Some(s) = succ.get_mut(e.from as usize) {
                s.push(t);
            }
        }
    }
    let delay = |v: usize| nodes.get(v).and_then(|n| n.delay);
    // The parts in an order where every edge between them runs forward,
    // taking the ready part with the lowest node first, so the order is the
    // graph's own and does not depend on how the parts were found.
    let parts = components(&succ);
    let mut part_of = vec![0usize; nodes.len()];
    for (i, part) in parts.iter().enumerate() {
        for &v in part {
            if let Some(x) = part_of.get_mut(v) {
                *x = i;
            }
        }
    }
    let mut deg = vec![0usize; parts.len()];
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); parts.len()];
    for (u, ws) in succ.iter().enumerate() {
        for &w in ws {
            let (pu, pw) = (part_of.get(u).copied(), part_of.get(w).copied());
            if let (Some(pu), Some(pw)) = (pu, pw)
                && pu != pw
                && let (Some(n), Some(d)) = (next.get_mut(pu), deg.get_mut(pw))
            {
                n.push(pw);
                *d += 1;
            }
        }
    }
    let mut ready: std::collections::BTreeSet<(usize, usize)> = parts
        .iter()
        .enumerate()
        .filter(|(i, _)| deg.get(*i) == Some(&0))
        .filter_map(|(i, p)| Some((*p.first()?, i)))
        .collect();
    let mut ordered = Vec::with_capacity(parts.len());
    while let Some((_, i)) = ready.pop_first() {
        ordered.push(i);
        for &w in next.get(i).into_iter().flatten() {
            if let Some(d) = deg.get_mut(w) {
                *d -= 1;
                if *d == 0
                    && let Some(&first) = parts.get(w).and_then(|p| p.first())
                {
                    ready.insert((first, w));
                }
            }
        }
    }
    let mut groups = Vec::new();
    for part in ordered.into_iter().filter_map(|i| parts.get(i).cloned()) {
        let cyclic = part.len() > 1
            || part
                .first()
                .is_some_and(|&v| succ.get(v).is_some_and(|s| s.contains(&v)));
        if !cyclic {
            let order = part.iter().map(|&v| index32(v)).collect::<Result<_, _>>()?;
            groups.push(Group {
                order,
                delays: Vec::new(),
                stride: Q,
            });
            continue;
        }
        let delays: Vec<usize> = part
            .iter()
            .copied()
            .filter(|&v| delay(v).is_some())
            .collect();
        if delays.is_empty() {
            return Err(BuildError::Cycle);
        }
        let inside = |v: usize| part.binary_search(&v).is_ok();
        // Kahn inside the part, over the edges not out of one of its delays.
        let mut deg: Vec<usize> = part
            .iter()
            .map(|&v| {
                let edges = ins.get(v).into_iter().flatten();
                edges
                    .filter(|e| inside(e.from as usize) && delay(e.from as usize).is_none())
                    .count()
            })
            .collect();
        let mut done = vec![false; part.len()];
        let mut order = Vec::with_capacity(part.len());
        while order.len() < part.len() {
            let Some(i) =
                (0..part.len()).find(|&i| deg.get(i) == Some(&0) && done.get(i) == Some(&false))
            else {
                return Err(BuildError::Cycle);
            };
            let Some(&v) = part.get(i) else {
                return Err(BuildError::Cycle);
            };
            if let Some(d) = done.get_mut(i) {
                *d = true;
            }
            order.push(index32(v)?);
            if delay(v).is_some() {
                continue;
            }
            for &w in succ.get(v).into_iter().flatten() {
                if let Ok(j) = part.binary_search(&w)
                    && let Some(d) = deg.get_mut(j)
                {
                    *d = d.saturating_sub(1);
                }
            }
        }
        let shortest = delays
            .iter()
            .filter_map(|&v| delay(v))
            .min()
            .map_or(Q, |d| d as usize);
        groups.push(Group {
            order,
            delays: delays
                .iter()
                .map(|&v| index32(v))
                .collect::<Result<_, _>>()?,
            stride: shortest.min(Q),
        });
    }
    Ok(groups)
}

/// Align every path: a node's inputs (audio and modulation) arrive when its
/// latest source's output does, and every earlier one is delayed to match;
/// the output channels are aligned to the latest of all. An edge out of a
/// delay inside its own feedback loop is not aligned (that would change the
/// loop). Returns the song's latency.
fn align(
    nodes: &[NodeEntry],
    ins: &mut [Vec<InEdge>],
    master: &mut [MasterEdge],
    groups: &[Group],
) -> Result<u64, BuildError> {
    let mut group_of = vec![usize::MAX; nodes.len()];
    for (g, group) in groups.iter().enumerate() {
        for &v in &group.order {
            if let Some(x) = group_of.get_mut(v as usize) {
                *x = g;
            }
        }
    }
    // An edge out of a delay into its own feedback loop.
    let feedback = |e: &InEdge, t: usize| {
        let from = e.from as usize;
        let loop_of = |v: usize| match group_of.get(v) {
            Some(&g) => groups.get(g).filter(|g| !g.delays.is_empty()).map(|_| g),
            None => None,
        };
        nodes.get(from).is_some_and(|n| n.delay.is_some())
            && loop_of(t).is_some()
            && loop_of(from) == loop_of(t)
    };
    let lat = |out_lat: &[u64], v: usize| match out_lat.get(v) {
        Some(&l) => l,
        None => 0,
    };
    let mut out_lat = vec![0u64; nodes.len()];
    for group in groups {
        for &v in &group.order {
            let v = v as usize;
            let edges = ins.get(v).map_or(&[][..], |e| e.as_slice());
            let arrival = edges
                .iter()
                .filter(|e| !feedback(e, v))
                .map(|e| lat(&out_lat, e.from as usize))
                .fold(0, u64::max);
            let fb: Vec<bool> = edges.iter().map(|e| feedback(e, v)).collect();
            for (e, fb) in ins.get_mut(v).into_iter().flatten().zip(fb) {
                let src = lat(&out_lat, e.from as usize);
                e.delay = if fb { 0 } else { frames32(arrival - src)? };
            }
            let own = u64::from(nodes.get(v).map_or(0, |n| n.shape.latency));
            if let Some(x) = out_lat.get_mut(v) {
                *x = arrival + own;
            }
        }
    }
    let total = master
        .iter()
        .map(|e| lat(&out_lat, e.from as usize))
        .fold(0, u64::max);
    for e in master.iter_mut() {
        let src = lat(&out_lat, e.from as usize);
        e.delay = frames32(total - src)?;
    }
    Ok(total)
}

/// The islands: chains of nodes up to the first shared one. A node joins its
/// source's island when it is that source's only destination and the source
/// is its only source, and neither is in a feedback loop; a feedback loop is
/// one island. Islands come in schedule order, so mixing them in that order
/// is a fixed global order.
fn islands(nodes: &[NodeEntry], ins: &[Vec<InEdge>], groups: &[Group]) -> Vec<Island> {
    let count = nodes.len();
    let mut sources: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut dests: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (t, edges) in ins.iter().enumerate() {
        for e in edges {
            let f = e.from as usize;
            if let Some(s) = sources.get_mut(t)
                && !s.contains(&f)
            {
                s.push(f);
            }
            if let Some(d) = dests.get_mut(f)
                && !d.contains(&t)
            {
                d.push(t);
            }
        }
    }
    let mut cyclic = vec![false; count];
    let mut island_of = vec![usize::MAX; count];
    let mut out: Vec<Island> = Vec::new();
    let cost = |v: usize| {
        nodes
            .get(v)
            .map_or(1, |n| 1 + n.buffers() as u64 + n.shape.ports.len() as u64)
    };
    for group in groups {
        if group.delays.is_empty() {
            continue;
        }
        for &v in &group.order {
            if let Some(c) = cyclic.get_mut(v as usize) {
                *c = true;
            }
        }
    }
    for group in groups {
        if !group.delays.is_empty() {
            let id = out.len();
            for &v in &group.order {
                if let Some(x) = island_of.get_mut(v as usize) {
                    *x = id;
                }
            }
            out.push(Island {
                nodes: group.order.clone(),
                cost: group.order.iter().map(|&v| cost(v as usize)).sum(),
            });
            continue;
        }
        for &v in &group.order {
            let v = v as usize;
            let joined = match sources.get(v).map(|s| s.as_slice()) {
                Some(&[u])
                    if cyclic.get(u) == Some(&false)
                        && cyclic.get(v) == Some(&false)
                        && dests.get(u).is_some_and(|d| d.as_slice() == [v]) =>
                {
                    island_of.get(u).copied().filter(|&i| i != usize::MAX)
                }
                _ => None,
            };
            let id = match joined {
                Some(i) => i,
                None => {
                    out.push(Island {
                        nodes: Vec::new(),
                        cost: 0,
                    });
                    out.len() - 1
                }
            };
            if let Some(x) = island_of.get_mut(v) {
                *x = id;
            }
            if let (Some(island), Ok(v32)) = (out.get_mut(id), u32::try_from(v)) {
                island.nodes.push(v32);
                island.cost += cost(v);
            }
        }
    }
    out
}

/// A curve as the writer wrote it: its beats and the bits of its values (a
/// constant is one point at beat zero, which means the same on a note).
fn authored(line: &Line) -> Vec<(Beat, u32)> {
    match line {
        Line::Constant(v) => vec![(Beat::ZERO, v.to_bits())],
        Line::Points(points) => points.iter().map(|&(b, v)| (b, v.to_bits())).collect(),
        // (Its steps, and its edge marked apart from any value: a step curve
        // is never the same writing as a curve of the same points.)
        Line::Steps { edge, steps } => {
            let (b, mark) = match edge {
                Edge::After(b) => (*b, u32::MAX),
                Edge::Before(b) => (*b, u32::MAX - 1),
            };
            let steps = steps.iter().map(|&(b, v)| (b, v.to_bits()));
            std::iter::once((b, mark)).chain(steps).collect()
        }
        // (Never built: refused.)
        Line::Overflowed(_) => Vec::new(),
    }
}

/// A curve's value at its first beat (none: it overflowed).
fn first(line: &Line) -> Option<f32> {
    match line {
        Line::Constant(v) => Some(*v),
        Line::Points(p) | Line::Steps { steps: p, .. } => p.first().map(|x| x.1),
        Line::Overflowed(_) => None,
    }
}

/// Every written note to frames, in lanes, with its curves and onset mask.
fn resolve_notes(
    map: &TempoMap,
    graph: &Graph,
    notes: &[Pending],
) -> Result<Vec<Lane>, BuildError> {
    let mut ids: Vec<NoteId> = notes.iter().map(|n| n.id).collect();
    ids.sort_unstable();
    if let Some(id) = ids.windows(2).find_map(|w| match w {
        [a, b] if a == b => Some(*a),
        _ => None,
    }) {
        return Err(BuildError::DuplicateNote(id));
    }
    let mut timed = Vec::with_capacity(notes.len());
    for n in notes {
        let (k, entry) = find(&graph.nodes, n.node)?;
        let start = map.frame(n.at)?.0;
        let end = map.frame(n.at.checked_add(n.len)?)?.0;
        if end <= start {
            return Err(BuildError::EmptyNote(n.id));
        }
        if !(0.0..=1.0).contains(&n.velocity) {
            return Err(BuildError::BadVelocity(n.id));
        }
        // (Its own values on ports read at the strike: what it is struck with.)
        let strike = |p: &u16| entry.shape.ports.get(usize::from(*p)).map(|s| s.read);
        let struck: Vec<(u16, f32)> = (n.curves.iter())
            .filter(|(p, ..)| strike(p) == Some(Read::Strike))
            .filter_map(|(p, _, line)| Some((*p, first(line)?)))
            .collect();
        let recipe = entry.ident.recipe.as_ref();
        let refused = if n.playable {
            (n.plays)(recipe, n.hit.as_ref(), &struck).and_then(Result::err)
        } else {
            Some(Cannot::Range)
        };
        if let Some(why) = refused {
            return Err(BuildError::Unplayable(n.id, why));
        }
        timed.push((k, entry.shape, start, end, n));
    }
    // Each lane in order of start, then id.
    timed.sort_by_key(|(k, _, start, _, n)| (*k, *start, n.id));
    let mut lanes: Vec<Lane> = graph.nodes.iter().map(|_| Lane::default()).collect();
    for (k, shape, start, end, n) in timed {
        let lane = lanes.get_mut(k).ok_or(BuildError::UnknownNode(n.node.0))?;
        let at = u32::try_from(lane.notes.len()).map_err(|_| BuildError::Capacity)?;
        for (i, (port, unit, line)) in n.curves.iter().enumerate() {
            let fault = |f: Fault| f.of(n.node.0, *port, Some(shape));
            let bad = fault(Fault::Point(None));
            let spec = port_spec(shape, *port, Scope::Note, unit).ok_or(bad)?;
            let twice = n.curves.iter().take(i).any(|(p, ..)| p == port);
            let past = match line {
                Line::Points(p) | Line::Steps { steps: p, .. } => p.iter().any(|p| p.0 > n.len),
                Line::Constant(_) | Line::Overflowed(_) => false,
            };
            if twice || past {
                return Err(bad);
            }
            let points = resolve(map, Some((n.at, start)), line, spec).map_err(fault)?;
            lane.curves.push(NoteCurve {
                note: at,
                port: *port,
                authored: authored(line),
                points,
            });
        }
        let mut onsets = 0u64;
        for (i, o) in graph.onsets.get(k).into_iter().flatten().enumerate() {
            if (o.pred)(n.hit.as_ref()) {
                onsets |= 1 << i;
            }
        }
        lane.notes.push(Written {
            id: n.id,
            origin: n.origin,
            start,
            end,
            velocity: n.velocity,
            at: n.at,
            len: n.len,
            continues: n.continues,
            onsets,
        });
        lane.hits.push(n.hit.clone());
        lane.longest = lane.longest.max(end - start);
        lane.by_id.push((n.id, at));
    }
    for lane in &mut lanes {
        lane.curves.sort_by_key(|c| (c.note, c.port));
        lane.by_id.sort_unstable();
    }
    Ok(lanes)
}

/// Every port's driver: an edge (from the graph, node-scope ports only), a
/// bound source (a node-scope port's, or a note-scope port's for every note;
/// one that moves refused on a port read only at the strike), or its
/// default. Returns them with one more than the highest live word read.
fn resolve_binds(
    map: &TempoMap,
    graph: &Graph,
    bound: &[Bound],
) -> Result<(Vec<Vec<Binding>>, usize), BuildError> {
    let mut binds: Vec<Vec<Binding>> = graph
        .nodes
        .iter()
        .map(|n| vec![Binding::Default; n.shape.ports.len()])
        .collect();
    for (k, edges) in graph.ins.iter().enumerate() {
        for e in edges {
            if let Target::Port(p) = e.into
                && let Some(slot) = binds.get_mut(k).and_then(|b| b.get_mut(usize::from(p)))
            {
                *slot = Binding::Edge;
            }
        }
    }
    let mut live = 0usize;
    for b in bound {
        let (k, entry) = find(&graph.nodes, b.node)?;
        let fault = |f: Fault| f.of(b.node.0, b.port, Some(entry.shape));
        let bad = fault(Fault::Point(None));
        let name = port_name(Some(entry.shape), b.port);
        let refused = |value: Option<u32>| BuildError::BadSource {
            node: b.node.0,
            port: b.port,
            name,
            value,
        };
        let spec = bindable(entry.shape, b.port, b.unit).ok_or(bad)?;
        if spec.read == Read::Strike && !matches!(expr(map, &b.src), Ok(Expr::Const(_))) {
            return Err(BuildError::ReadAtStrike {
                node: b.node.0,
                port: b.port,
                name,
            });
        }
        let binding = match &b.src {
            // A lone curve is checked point by point against the port.
            Src::Line(line) => Binding::Curve(resolve(map, None, line, spec).map_err(fault)?),
            src => {
                let expr = expr(map, src).map_err(|e| e.map_or(refused(None), BuildError::Time))?;
                let (lo, hi) = expr.bounds();
                if !within(&spec, lo, hi) {
                    return Err(refused(outside(&spec, lo, hi)));
                }
                live = live.max(expr.live_words());
                Binding::Expr(expr)
            }
        };
        match binds
            .get_mut(k)
            .and_then(|v| v.get_mut(usize::from(b.port)))
        {
            Some(slot @ Binding::Default) => *slot = binding,
            // A port driven twice, or one the node does not have.
            _ => return Err(bad),
        }
    }
    Ok((binds, live))
}

/// Any finite value: what a curve inside a composed source may hold (the
/// composition's range is checked against the port as a whole).
const FINITE: PortSpec = PortSpec {
    name: "",
    unit: "",
    scope: Scope::Node,
    read: Read::Always,
    rate: Rate::Audio,
    lo: f32::MIN,
    hi: f32::MAX,
    default: 0.0,
    dry_default: 0.0,
    roles: &[],
};

/// A composed source resolved, constants folded. `Err(None)`: bad points,
/// periods or a mapping that is not finite.
fn expr(map: &TempoMap, src: &Src) -> Result<Expr, Option<TimeError>> {
    let finite = |lo: f32, hi: f32| lo.is_finite() && hi.is_finite();
    // A folded constant that is not finite is refused, not carried.
    let folded = |v: f64| {
        let v = v as f32;
        if v.is_finite() {
            Ok(Expr::Const(v))
        } else {
            Err(None)
        }
    };
    Ok(match src {
        // A curve is checked as a curve first (its points, its steps, its
        // times), then one whose points all hold one value is that value.
        Src::Line(line) => {
            let points = resolve(map, None, line, FINITE).map_err(Fault::time)?;
            match points.first() {
                Some(f) if points.iter().all(|q| q.1 == f.1) => Expr::Const(f.1),
                _ => Expr::Curve(points),
            }
        }
        Src::Deep => return Err(None),
        // (An oscillator or a live word mapped onto one value is that value.)
        Src::Lfo { lo, hi, .. } | Src::Live { lo, hi, .. } if finite(*lo, *hi) && lo == hi => {
            Expr::Const(*lo)
        }
        Src::Lfo { lfo, lo, hi } if finite(*lo, *hi) => Expr::Osc {
            osc: compile_osc(map, lfo)?,
            lo: *lo,
            hi: *hi,
        },
        Src::Live { word, lo, hi } if finite(*lo, *hi) => Expr::Live {
            word: *word,
            lo: *lo,
            hi: *hi,
        },
        Src::Lfo { .. } | Src::Live { .. } => return Err(None),
        Src::Sum(a, b) => match (expr(map, a)?, expr(map, b)?) {
            (Expr::Const(x), Expr::Const(y)) => folded(f64::from(x) + f64::from(y))?,
            (x, y) => Expr::Sum(Box::new(x), Box::new(y)),
        },
        Src::Product(a, b) => match (expr(map, a)?, expr(map, b)?) {
            (Expr::Const(x), Expr::Const(y)) => folded(f64::from(x) * f64::from(y))?,
            // (Anything finite times nothing is nothing: every value a
            // resolved source takes is finite.)
            (Expr::Const(z), _) | (_, Expr::Const(z)) if z == 0.0 => Expr::Const(0.0),
            (x, y) => Expr::Product(Box::new(x), Box::new(y)),
        },
    })
}

/// A curve's beats to frames. Bound to a port (`note` is `None`) its beats are
/// song positions and its frames absolute; on a note at beat `at`, starting on
/// frame `start`, its beats are offsets (at least zero) and its frames are from
/// that start. An error is a refused time; `None` in it means bad points.
fn resolve(
    map: &TempoMap,
    note: Option<(Beat, u64)>,
    line: &Line,
    spec: PortSpec,
) -> Result<Frames, Fault> {
    let legal = |v: f32| v.is_finite() && v >= spec.lo && v <= spec.hi;
    // (A beat's frame: from the song's start, or from the note's.)
    let frame = |b: Beat| -> Result<u64, Fault> {
        if note.is_some() && b < Beat::ZERO {
            return Err(Fault::Point(None));
        }
        match note {
            None => Ok(map.frame(b).map_err(Fault::Time)?.0),
            Some((at, start)) => {
                let f = map.frame(at.checked_add(b).map_err(Fault::Time)?);
                f.map_err(Fault::Time)?
                    .0
                    .checked_sub(start)
                    .ok_or(Fault::Point(None))
            }
        }
    };
    let points = match line {
        Line::Constant(v) if legal(*v) => return Ok(vec![(0, *v)]),
        Line::Constant(v) => return Err(Fault::Point(Some((Beat::ZERO, *v)))),
        Line::Points(points) if points.is_empty() => return Err(Fault::Point(None)),
        Line::Points(points) => points,
        Line::Steps { edge, steps } => return lay_steps(*edge, steps, &frame, &legal),
        Line::Overflowed(e) => return Err(Fault::Time(*e)),
    };
    let mut out: Frames = Vec::with_capacity(points.len());
    let mut prev: Option<Beat> = None;
    for &(b, v) in points {
        let before_note = note.is_some() && b < Beat::ZERO;
        if !legal(v) || before_note || prev.is_some_and(|p| b <= p) {
            return Err(Fault::Point(Some((b, v))));
        }
        prev = Some(b);
        let f = frame(b)?;
        match out.last_mut() {
            // Two beats on one frame: the later value wins.
            Some(last) if last.0 == f => last.1 = v,
            _ => out.push((f, v)),
        }
    }
    Ok(out)
}

/// Steps laid on frames: each value held from its beat, its change ramped
/// over its edge, at least a frame, never before its beat (an edge after
/// it) or past it (an edge before it). Refused: none, a value out of range,
/// beats not strictly increasing (two values at one beat), an edge of
/// nothing, a step whose ramp would start before the last one's ended; a
/// time past what the map holds, with its reason.
fn lay_steps(
    edge: Edge,
    steps: &[(Beat, f32)],
    frame: &dyn Fn(Beat) -> Result<u64, Fault>,
    legal: &dyn Fn(f32) -> bool,
) -> Result<Frames, Fault> {
    let length = match edge {
        Edge::After(e) | Edge::Before(e) => e,
    };
    if length <= Beat::ZERO {
        return Err(Fault::Point(None));
    }
    let mut out: Frames = Vec::with_capacity(2 * steps.len());
    let mut prev: Option<Beat> = None;
    for &(b, v) in steps {
        if !legal(v) || prev.is_some_and(|p| b <= p) {
            return Err(Fault::Point(Some((b, v))));
        }
        prev = Some(b);
        let Some(&(last, held)) = out.last() else {
            out.push((frame(b)?, v));
            continue;
        };
        if v.to_bits() == held.to_bits() {
            continue;
        }
        let (from, to) = match edge {
            Edge::After(e) => {
                let from = frame(b)?;
                (
                    from,
                    frame(b.checked_add(e).map_err(Fault::Time)?)?.max(from + 1),
                )
            }
            Edge::Before(e) => {
                let to = frame(b)?;
                let from = frame(b.checked_sub(e).map_err(Fault::Time)?)?.min(to.saturating_sub(1));
                (from, to)
            }
        };
        if from < last {
            return Err(Fault::Point(Some((b, v))));
        }
        if from > last {
            out.push((from, held));
        }
        out.push((to, v));
    }
    if out.is_empty() {
        return Err(Fault::Point(None));
    }
    Ok(out)
}

/// Peak of overlapping half-open intervals (fails closed: a peak that does
/// not fit `usize` is `usize::MAX`, which no table limit admits).
fn peak(spans: &[(u128, u128)]) -> usize {
    let mut pts: Vec<(u128, i64)> = spans.iter().flat_map(|&(a, b)| [(a, 1), (b, -1)]).collect();
    pts.sort_unstable();
    let (mut cur, mut best) = (0i64, 0i64);
    for (_, d) in pts {
        cur += d;
        best = best.max(cur);
    }
    usize::try_from(best).unwrap_or(usize::MAX)
}

/// Pool per node and the engine's table sizes. A loop is unrolled: what sounds
/// again on each pass is repeated once per pass its sound can reach into.
/// Frames are below the horizon (2^62), so this arithmetic is exact in `u128`.
fn capacities(
    graph: &Graph,
    lanes: &[Lane],
    looped: Option<Looped>,
) -> Result<(Vec<usize>, Caps), BuildError> {
    let tails: Vec<u64> = graph
        .nodes
        .iter()
        .map(|n| u64::from(n.shape.tail))
        .collect();
    let reach = |n: &Written, tail: u64| {
        let l = looped?;
        let (a, b) = l.each_pass(n.start, n.end)?;
        Some(u128::from(b - a) + u128::from(tail))
    };
    let longest = lanes
        .iter()
        .zip(&tails)
        .flat_map(|(lane, &tail)| lane.notes.iter().filter_map(move |n| reach(n, tail)))
        .max();
    let (len, passes) = match (looped, longest) {
        (Some(l), Some(r)) => {
            let len = u128::from(l.end - l.start);
            let passes = r.div_ceil(len) + 1;
            if passes > PASSES {
                return Err(BuildError::BadLoop);
            }
            (len, passes)
        }
        _ => (1, 0),
    };
    let spans = |lane: &Lane, tail: u64| -> Vec<(u128, u128)> {
        let tail = u128::from(tail);
        let mut out = Vec::new();
        for n in &lane.notes {
            // A note that sounds on through every pass is held for as long as
            // the loop plays: to the end of counting.
            let forever = looped.is_some_and(|l| l.at_turn(n.start, n.end) == AtTurn::SoundsOn);
            let end = if forever {
                u128::MAX
            } else {
                u128::from(n.end) + tail
            };
            out.push((u128::from(n.start), end));
            if let Some((a, b)) = looped.and_then(|l| l.each_pass(n.start, n.end)) {
                for m in 1..=passes {
                    let d = m * len;
                    out.push((u128::from(a) + d, u128::from(b) + tail + d));
                }
            }
        }
        out
    };
    let mut pools = Vec::with_capacity(lanes.len());
    let mut held = Vec::new();
    for ((lane, &tail), node) in lanes.iter().zip(&tails).zip(&graph.nodes) {
        let fixed = node.shape.fixed_pool as usize;
        let s = spans(lane, tail);
        let pool = if fixed > 0 {
            fixed.max(peak(&s))
        } else {
            peak(&s).max(1)
        };
        if pool > TABLE_LIMIT {
            return Err(BuildError::Capacity);
        }
        pools.push(pool);
        held.extend(spans(lane, 0));
    }
    let mut edges: Vec<u128> = held.iter().flat_map(|&(a, b)| [a, b]).collect();
    edges.sort_unstable();
    let (mut lo, mut window) = (0usize, 0usize);
    for (hi, &f) in edges.iter().enumerate() {
        while edges.get(lo).is_some_and(|&l| f - l >= Q as u128) {
            lo += 1;
        }
        window = window.max(hi + 1 - lo);
    }
    let note_ports = graph
        .nodes
        .iter()
        .map(|n| {
            n.shape
                .ports
                .iter()
                .filter(|p| p.scope == Scope::Note)
                .count()
        })
        .fold(0, usize::max);
    let caps = Caps {
        held: peak(&held),
        window,
        note_ports,
        fanout: graph.onsets.iter().map(Vec::len).fold(0, usize::max),
        live: 0,
    };
    if [caps.held, caps.window].iter().any(|&c| c > TABLE_LIMIT) {
        return Err(BuildError::Capacity);
    }
    Ok((pools, caps))
}
