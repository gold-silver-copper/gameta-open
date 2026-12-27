//! The engine: `step` renders one quantum. It allocates nothing, frees
//! nothing, locks nothing and waits for nothing. Plan landings, seeks and loop
//! turns all end in one rule: strike what should be sounding at this song
//! frame and is not, and release what a landing or a turn has cut.
//!
//! At one frame, in order: a loop turn first accounts for the pass that ends
//! (notes due at the turn are released, notes that cross it are held or
//! released by the loop's policy); then every plan due lands (each matched
//! against the one before: a note continues, or is cut, or leaves with its
//! node; an edge keeps its history, or fades out while its successor fades
//! in; a port whose driver changed blends the old driver into the new); then
//! the rule runs once against the last plan.
//!
//! Every fade has one envelope, a straight line from the gain it had to its
//! target over [`FADE`] frames: one interrupted starts its next from the
//! gain it reached. A port's value while drivers fade out of it is their
//! values weighted by their gains, plus its new driver's value weighted by
//! what they leave.
//!
//! A slice renders the graph group by group. Each node pulls its inputs
//! through the edges into it (each delayed to align its path, and faded when
//! a landing changed it); a feedback group renders in slices no longer than
//! its shortest delay, its delays read before it runs and written after.

use crate::mixer::host::{EngineIo, Inj, Injected, Readout, Strike};
use crate::mixer::plan::{Body, Dest, EdgeKey, EdgeState, Env, Plan, Slot};
use rtrb::PushError;
use crate::song::resolved::{AtTurn, Binding, Lane, NodeEntry, OnsetOut, Target, Written};
use crate::song::{
    Activity, Context, EngineFrame, Event, HORIZON, HitRef, NodeId, NoteId, Occurrence, Plain,
    PortSpec, Q, Rate, Run, Value, What,
};
use std::any::Any;
use std::sync::atomic::Ordering;

/// Frames over which a changed edge or a leaving node fades.
pub const FADE: u32 = 256;

/// Fault bits in [`Readout::faults`]. None of them stops the engine.
pub mod fault {
    pub const NONFINITE: u64 = 1;
    pub const GARBAGE_FULL: u64 = 1 << 1;
    pub const LEAKED: u64 = 1 << 2;
    /// A pre-sized table was full. The host sizes every table for the
    /// transition it lands, so this is never set by an accepted plan.
    pub const TABLE_FULL: u64 = 1 << 3;
    /// Time reached the horizon: nothing at or past it is rendered.
    pub const FRAME_OVERFLOW: u64 = 1 << 4;
    /// A box or an edge's state the host did not send (never, while host and engine agree).
    pub const MISSING: u64 = 1 << 5;
    /// A node asked for an input, output or port it does not have.
    pub const NODE_MISUSE: u64 = 1 << 7;
    /// An injected note was refused: `Config::injected` notes were already sounding.
    pub const INJECT_FULL: u64 = 1 << 8;
}

/// What goes back to the host to be freed there (held only to be dropped).
pub(crate) enum Garbage {
    Plan(Plan),
    Node(Slot),
    Hit(Strike),
    /// An edge's state a full table could not take (never, while the host
    /// sizes them). An emergency return: it has no slot reserved in the
    /// garbage credit, so if the ring is full it waits in the pending list,
    /// and past that it is leaked (counted) rather than freed here.
    Edge(EdgeState),
}

impl Garbage {
    pub(crate) fn free(self) {
        match self {
            Garbage::Plan(x) => drop(x),
            Garbage::Node(x) => drop(x),
            Garbage::Hit(x) => drop(x),
            Garbage::Edge(x) => drop(x),
        }
    }
}

/// One held occurrence (its `Off` not yet delivered).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sounding {
    node: NodeId,
    occ: Occurrence,
    /// Its note in the current plan's lane. `None` for an injected note, and for
    /// a note a landing cut (its per-note values were captured at the cut).
    note: Option<u32>,
    id: NoteId,
    injected: bool,
    /// The engine frame at which the note's elapsed time is zero (before the
    /// engine's start for a note struck late).
    origin: i64,
    /// Held past a loop turn: ends on this engine frame.
    until: Option<u64>,
    /// A landing ended it: its `Off` goes out when the rule runs.
    cut: bool,
    /// Its `Off` is in this slice's events; the row is dropped once the slice is rendered.
    gone: bool,
    /// The frame of the quantum its `Off` is on (where `gone`): its own
    /// values reach through that frame, and no further.
    off_at: u32,
}

/// A per-note value that is not read from a curve: injected, or captured when a landing cut its note.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Set {
    occ: Occurrence,
    port: u16,
    value: f32,
}

/// A node that left the graph: it runs with silent input while the edges out
/// of it fade, then goes back to the host.
pub(crate) struct Fading {
    pub slot: Slot,
    pub left: u32,
}

/// Where a fading edge reads: a slot of the plan in force, or a fading node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Src {
    Slot(u32),
    Fading(u64),
}

/// A driver fading out: an edge that left the graph (or whose source did),
/// still read through its own history, or a port's bound source of an
/// earlier plan. Each has one envelope, from the gain it had to zero.
pub(crate) enum Old {
    Edge {
        state: EdgeState,
        src: Src,
    },
    Bind {
        /// The node and port it drives.
        to: Dest,
        /// The plan whose binding it is, and the node's index in that plan.
        of: u64,
        node: u32,
        env: Env,
    },
}

pub(crate) struct Fade {
    pub old: Old,
    /// For a fade into a node: that node's index in the plan in force.
    pub dst: u32,
}

impl Fade {
    fn env(&self) -> &Env {
        match &self.old {
            Old::Edge { state, .. } => &state.env,
            Old::Bind { env, .. } => env,
        }
    }

    fn to(&self) -> Dest {
        match &self.old {
            Old::Edge { state, .. } => state.key.to,
            Old::Bind { to, .. } => *to,
        }
    }

    fn live(&self) -> bool {
        !self.env().silent()
    }

    /// Cut it: it is never heard again.
    fn cut(&mut self) {
        let silent = Env {
            from: 0.0,
            to: 0.0,
            left: 0,
        };
        match &mut self.old {
            Old::Edge { state, .. } => state.env = silent,
            Old::Bind { env, .. } => *env = silent,
        }
    }
}

/// The engine's tables, sized by the host for the transition that brought them.
#[derive(Default)]
pub(crate) struct Tables {
    pub slots: Vec<Slot>,
    pub sounding: Vec<Sounding>,
    pub sets: Vec<Set>,
    pub events: Vec<Event>,
    /// One node's events moved to the start of a shorter slice.
    pub shifted: Vec<Event>,
    pub fading: Vec<Fading>,
    pub fades: Vec<Fade>,
    /// The state of each edge into the output, in the graph's order.
    pub master: Vec<EdgeState>,
}

/// The audio side of one engine. Its `step` never frees; dropping it frees the
/// plan in force and its nodes, so drop it off the audio thread.
pub struct Engine {
    now: u64,
    plan: Option<Plan>,
    t: Tables,
    /// One quantum per output channel; its size is the engine's, not a plan's.
    out: Vec<[f32; Q]>,
    pending: Vec<Garbage>,
    inbox: Vec<Strike>,
    live: Vec<f32>,
    /// Injected notes that may sound at once.
    injected: usize,
    next_occ: u64,
    next_serial: u64,
    at_turn: bool,
    skip: bool,
    /// The longest slice a feedback group renders in (`Q`; lower only to test).
    stride: usize,
    readout: Readout,
    io: EngineIo,
}

/// Push into a pre-sized table, or count a fault (never reached when the host
/// sized the table for the transition; pushing past capacity would allocate).
fn push_capped<T>(v: &mut Vec<T>, x: T, faults: &mut u64) -> bool {
    if v.len() < v.capacity() {
        v.push(x);
        true
    } else {
        *faults |= fault::TABLE_FULL;
        false
    }
}

fn find(slots: &[Slot], id: NodeId) -> Option<usize> {
    slots.binary_search_by_key(&id, |s| s.id).ok()
}

/// The plan's lane for node `id`, with the node's index.
fn lane_of(plan: &Plan, id: NodeId) -> Option<(usize, &Lane)> {
    let k = plan.graph.nodes.binary_search_by_key(&id, |n| n.id).ok()?;
    Some((k, plan.lanes.get(k)?))
}

/// The tables a strike or a release touches, and the slice it lands in.
struct Rows<'a> {
    sounding: &'a mut Vec<Sounding>,
    events: &'a mut Vec<Event>,
    faults: &'a mut u64,
    /// The engine frame of the slice's first frame.
    t: u64,
}

impl Rows<'_> {
    /// Commit an `On` event and its row together, or neither.
    fn strike(
        &mut self,
        row: Sounding,
        at: u64,
        hit: HitRef,
        velocity: f32,
        (elapsed, span): (u64, u64),
    ) -> bool {
        let room = self.sounding.len() < self.sounding.capacity()
            && self.events.len() < self.events.capacity();
        if !room {
            *self.faults |= fault::TABLE_FULL;
            return false;
        }
        let what = What::On {
            hit,
            velocity,
            elapsed,
            span,
        };
        self.events.push(Event {
            node: row.node,
            at: at as u32,
            occ: row.occ,
            what,
        });
        self.sounding.push(row);
        true
    }

    /// Strike written note `j` of `node` at `at` frames into the slice. A note
    /// struck on its start (not late) sends its onset down its onset edges.
    #[allow(clippy::too_many_arguments)]
    fn written(
        &mut self,
        next: &mut u64,
        node: NodeId,
        j: u32,
        w: &Written,
        at: u64,
        elapsed: u64,
        onsets: &[OnsetOut],
        nodes: &[NodeEntry],
    ) {
        let occ = Occurrence(*next);
        let row = Sounding {
            node,
            occ,
            note: Some(j),
            id: w.id,
            injected: false,
            origin: (self.t + at) as i64 - elapsed as i64,
            until: None,
            cut: false,
            gone: false,
            off_at: 0,
        };
        let span = w.end.saturating_sub(w.start);
        if !self.strike(row, at, HitRef::Written(j), w.velocity, (elapsed, span)) {
            return;
        }
        *next += 1;
        if elapsed == 0 {
            self.onsets(occ, at, w.velocity, w.onsets, onsets, nodes);
        }
    }

    /// Send an onset at `at` frames into the slice down each onset edge whose bit is in `mask`.
    fn onsets(
        &mut self,
        occ: Occurrence,
        at: u64,
        velocity: f32,
        mask: u64,
        onsets: &[OnsetOut],
        nodes: &[NodeEntry],
    ) {
        for (i, o) in onsets.iter().enumerate().take(64) {
            let Some(to) = nodes.get(o.to as usize).map(|n| n.id) else {
                continue;
            };
            if mask & (1 << i) != 0 {
                let e = Event {
                    node: to,
                    at: at as u32,
                    occ,
                    what: What::Onset { velocity },
                };
                push_capped(self.events, e, self.faults);
            }
        }
    }

    /// Release row `i` at `at` frames into the slice: its `Off` is stored first,
    /// and only then is the row marked released.
    fn off(&mut self, i: usize, at: u64) {
        let Some(s) = self.sounding.get(i).copied() else {
            return;
        };
        let e = Event {
            node: s.node,
            at: at as u32,
            occ: s.occ,
            what: What::Off,
        };
        if push_capped(self.events, e, self.faults)
            && let Some(s) = self.sounding.get_mut(i)
        {
            (s.gone, s.off_at) = (true, at as u32);
        }
    }
}

/// Node `k`'s onset edges in `plan`.
fn onsets_of(plan: &Plan, k: usize) -> &[OnsetOut] {
    plan.graph.onsets.get(k).map_or(&[], |o| o.as_slice())
}

impl Engine {
    pub(crate) fn new(io: EngineIo, cfg: &crate::mixer::host::Config) -> Engine {
        Engine {
            now: 0,
            plan: None,
            t: Tables::default(),
            out: vec![[0.0; Q]; usize::from(cfg.channels)],
            pending: Vec::with_capacity(cfg.garbage),
            inbox: Vec::with_capacity(cfg.inject),
            live: vec![0.0; io.live.len()],
            injected: cfg.injected,
            next_occ: 1,
            next_serial: 1,
            at_turn: false,
            skip: true,
            stride: Q,
            readout: Readout::default(),
            io,
        }
    }

    pub fn now(&self) -> EngineFrame {
        EngineFrame(self.now)
    }

    /// The last quantum, one array per output channel.
    pub fn block(&self) -> &[[f32; Q]] {
        &self.out
    }

    /// Render one quantum. Time ends at the horizon: a quantum that would
    /// reach it in engine frames is silence, faults and does not advance, and a
    /// slice that would take the song there is silence and faults (a seek
    /// brings the song back).
    pub fn step(&mut self) -> &[[f32; Q]] {
        let start = self.now;
        if start > HORIZON - Q as u64 {
            self.out.fill([0.0; Q]);
            self.readout.faults |= fault::FRAME_OVERFLOW;
            self.io.page.write(&self.readout);
            return &self.out;
        }
        let end = start + Q as u64;
        self.out.fill([0.0; Q]);
        self.flush_pending();
        for (v, w) in self.live.iter_mut().zip(self.io.live.iter()) {
            *v = w.get();
        }
        // What the rings hold now is all this quantum takes: a producer that
        // keeps refilling them cannot keep `step` here.
        let mut plans = self.io.plans.slots();
        let commands = self.io.inject.slots();
        let mut t = start;
        let mut first = true;
        while t < end {
            let turned = std::mem::take(&mut self.at_turn);
            if turned {
                self.turn_out(t);
            }
            let mut landed = false;
            while plans > 0 && self.io.plans.peek().is_ok_and(|p| p.transport.at <= t) {
                plans -= 1;
                if let Ok(p) = self.io.plans.pop() {
                    self.land(p, t);
                    landed = true;
                }
            }
            if first {
                self.drain_inject(t, commands);
                first = false;
            }
            let mut n = end - t;
            if plans > 0
                && let Ok(p) = self.io.plans.peek()
            {
                n = n.min(p.transport.at.saturating_sub(t).max(1));
            }
            let Some(tr) = self.plan.as_ref().map(|p| p.transport) else {
                t += n;
                continue;
            };
            let turn = tr.turn_in(t);
            if let Some(k) = turn {
                n = n.min(k);
            }
            let sf = tr.song_frame(t);
            if sf + n > HORIZON {
                self.readout.faults |= fault::FRAME_OVERFLOW;
                self.at_turn = false;
                t += n;
                continue;
            }
            let ruled = landed || turned;
            if ruled {
                self.rule(sf, t);
            }
            self.cursor(sf, t, n, ruled);
            self.render(t, sf, (t - start) as usize, n as usize, start);
            self.at_turn = turn == Some(n);
            t += n;
        }
        while let Some(h) = self.inbox.pop() {
            self.retire(Garbage::Hit(h));
        }
        if self.out.iter().flatten().any(|x| !x.is_finite()) {
            self.out.fill([0.0; Q]);
            self.readout.faults |= fault::NONFINITE;
        }
        self.now = end;
        let r = &mut self.readout;
        r.quanta += 1;
        r.frame = self.now;
        r.song_frame = self
            .plan
            .as_ref()
            .map_or(0, |p| p.transport.song_frame(self.now));
        r.sounding = self.t.sounding.len() as u64;
        r.fading = self.t.fading.len() as u64;
        r.fades = self.t.fades.iter().filter(|f| f.live()).count() as u64;
        r.retired = self.io.pushed.load(Ordering::Relaxed);
        self.io.page.write(&self.readout);
        &self.out
    }

    fn rows(&mut self, t: u64) -> (Option<&Plan>, Rows<'_>, &mut u64) {
        let Engine {
            plan,
            t: tables,
            readout,
            next_occ,
            ..
        } = self;
        let rows = Rows {
            sounding: &mut tables.sounding,
            events: &mut tables.events,
            faults: &mut readout.faults,
            t,
        };
        (plan.as_ref(), rows, next_occ)
    }

    /// A loop turns at engine frame `t`: account for the pass that ends. A note
    /// due at the turn is released; a note struck in the pass that crosses the
    /// loop's end is released (`Restrike`) or held to its written length in
    /// unrolled time (`Hold`); a note from before the loop that covers its end
    /// sounds on, as written.
    fn turn_out(&mut self, t: u64) {
        let (Some(plan), mut rows, _) = self.rows(t) else {
            return;
        };
        let Some(l) = plan.transport.looped else {
            return;
        };
        for i in 0..rows.sounding.len() {
            let Some(s) = rows.sounding.get(i).copied() else {
                continue;
            };
            let (Some(j), None, false, false) = (s.note, s.until, s.cut, s.gone) else {
                continue;
            };
            let Some(w) = lane_of(plan, s.node)
                .and_then(|(_, lane)| lane.note(j))
                .copied()
            else {
                continue;
            };
            match l.at_turn(w.start, w.end) {
                AtTurn::Ends | AtTurn::Restrikes => rows.off(i, 0),
                AtTurn::Holds => {
                    if let Some(m) = rows.sounding.get_mut(i) {
                        m.until = Some(t + (w.end - l.end));
                    }
                }
                AtTurn::SoundsOn => {}
            }
        }
    }

    /// Land plan `p` at engine frame `t`. Each sounding note is matched against
    /// it: one that continues is re-pointed at the new lane (Rebind); one that
    /// does not is cut, its per-note values captured from the old lane; one
    /// whose node is not kept leaves with its node. Then the node tables are
    /// merge-joined (kept boxes move, leaving ones fade), and so are the edges
    /// into each kept node and the output (an edge that continues keeps its
    /// history; one that does not fades out while a new one fades in). All
    /// state moves into the plan's tables, which the host sized for this
    /// transition.
    fn land(&mut self, mut p: Plan, t: u64) {
        self.readout.plans += 1;
        let seek = p.seek;
        let mut next = std::mem::take(&mut p.tables);
        let sf = p.transport.song_frame(t);
        let keep = |id: NodeId| {
            let k = p.graph.nodes.binary_search_by_key(&id, |n| n.id).ok();
            k.and_then(|k| p.fresh.get(k)).is_some_and(|f| f.keep)
        };
        if seek {
            while let Some(f) = self.t.fading.pop() {
                self.retire(Garbage::Node(f.slot));
            }
            self.t.sounding.clear();
            self.t.sets.clear();
            self.t.events.clear();
        }
        let faults = &mut self.readout.faults;
        for i in 0..self.t.sounding.len() {
            let Some(s) = self.t.sounding.get(i).copied() else {
                continue;
            };
            if s.injected || s.cut || !keep(s.node) {
                continue;
            }
            let rebind = (!s.gone).then(|| continuation(&p, &s, sf)).flatten();
            let old = self.plan.as_ref();
            if rebind.is_none() {
                capture(old, &s, t, &self.t.sets, &mut next.sets, faults);
            }
            if let Some(m) = self.t.sounding.get_mut(i) {
                m.note = rebind;
                m.cut = rebind.is_none() && !m.gone;
            }
        }

        let mut olds = std::mem::take(&mut self.t.slots);
        {
            let mut olds = olds.drain(..).peekable();
            for (k, (entry, fresh)) in p.graph.nodes.iter().zip(p.fresh.iter_mut()).enumerate() {
                while let Some(o) = olds.next_if(|o| o.id < entry.id) {
                    self.leave(o, seek, &mut next.fading);
                }
                let old = olds.next_if(|o| o.id == entry.id);
                let slot = match old {
                    Some(mut o) if fresh.keep => {
                        let mut ins = std::mem::take(&mut fresh.spare);
                        let mut old_ins = std::mem::take(&mut o.ins);
                        for (key, state) in fresh.ins.iter_mut() {
                            let st = match state.take() {
                                Some(st) => st,
                                None => take_state(&mut old_ins, key, &mut self.readout.faults),
                            };
                            self.keep_edge(&mut ins, st);
                        }
                        if !seek {
                            // Every port whose driver changed fades it out from the
                            // weight it had; edges that do not continue fade out.
                            self.rebind(entry.id, k as u32, &fresh.rebound, &mut next.fades);
                            while let Some(st) = old_ins.pop() {
                                let fade = fade_out(st, &self.t.fades, k as u32);
                                self.keep_fade(&mut next.fades, fade);
                            }
                        }
                        // What did not move leaves with this plan, to be freed by the host.
                        fresh.spare = old_ins;
                        o.ins = ins;
                        if seek {
                            reset(&mut o);
                        }
                        o.specs = entry.shape.ports;
                        o.kept = true;
                        o
                    }
                    old => {
                        if let Some(o) = old {
                            self.leave(o, seek, &mut next.fading);
                        }
                        match fresh.slot.take() {
                            Some(mut s) => {
                                s.serial = self.next_serial;
                                self.next_serial += 1;
                                s
                            }
                            None => {
                                self.readout.faults |= fault::MISSING;
                                missing(entry.id, entry.ident.kind)
                            }
                        }
                    }
                };
                if let Err(slot) = push_or_back(&mut next.slots, slot) {
                    self.readout.faults |= fault::TABLE_FULL;
                    self.retire(Garbage::Node(slot));
                }
            }
            for o in olds {
                self.leave(o, seek, &mut next.fading);
            }
        }

        // The edges into the output, the same way.
        for (key, state) in p.master.iter_mut() {
            let st = match state.take() {
                Some(st) => st,
                None => take_state(&mut self.t.master, key, &mut self.readout.faults),
            };
            self.keep_edge(&mut next.master, st);
        }
        if seek {
            next.master.iter_mut().for_each(EdgeState::reset);
        } else {
            while let Some(st) = self.t.master.pop() {
                let fade = fade_out(st, &self.t.fades, 0);
                self.keep_fade(&mut next.fades, fade);
            }
            // Fades already running carry over while their destination stays
            // (and, for a bound source, while the plan holds its binding).
            let mut i = 0;
            while i < self.t.fades.len() {
                let carry = self.t.fades.get(i).is_some_and(|f| {
                    let held = match &f.old {
                        Old::Bind { of, .. } => p.olds.iter().any(|o| o.0 == *of),
                        Old::Edge { .. } => true,
                    };
                    f.live()
                        && held
                        && match f.to() {
                            Dest::Node(id, _) => find(&next.slots, id)
                                .is_some_and(|k| next.slots.get(k).is_some_and(|s| s.kept)),
                            Dest::Master(_) => true,
                        }
                });
                if carry {
                    let f = self.t.fades.swap_remove(i);
                    self.keep_fade(&mut next.fades, f);
                } else {
                    i += 1;
                }
            }
            // Nodes already fading carry over.
            while let Some(f) = self.t.fading.pop() {
                if let Err(f) = push_or_back(&mut next.fading, f) {
                    self.readout.faults |= fault::TABLE_FULL;
                    self.retire(Garbage::Node(f.slot));
                }
            }
        }
        // Every edge state now knows which box it hears; every fade, where it reads and writes.
        for k in 0..next.slots.len() {
            let Some(edges) = p.graph.ins.get(k) else {
                continue;
            };
            for (j, e) in edges.iter().enumerate() {
                let serial = next.slots.get(e.from as usize).map_or(0, |s| s.serial);
                if let Some(st) = next.slots.get_mut(k).and_then(|s| s.ins.get_mut(j)) {
                    st.serial = serial;
                }
            }
        }
        for (st, e) in next.master.iter_mut().zip(&p.graph.master) {
            st.serial = next.slots.get(e.from as usize).map_or(0, |s| s.serial);
        }
        for f in next.fades.iter_mut() {
            if let Old::Edge { state, src } = &mut f.old {
                let k = find(&next.slots, state.key.from);
                *src = match k.and_then(|k| next.slots.get(k).map(|s| (k, s))) {
                    Some((k, s)) if s.serial == state.serial => Src::Slot(k as u32),
                    _ => Src::Fading(state.serial),
                };
            }
            if let Dest::Node(id, _) = f.to()
                && let Some(k) = find(&next.slots, id)
            {
                f.dst = k as u32;
                // A source that renders after its destination in this plan
                // cannot be heard there: the edge is cut (it stays, dead, in
                // the table until the next landing takes it to the host).
                if let Old::Edge {
                    src: Src::Slot(s), ..
                } = f.old
                    && p.pos.get(s as usize) >= p.pos.get(k)
                {
                    f.cut();
                }
            }
        }

        let kept = |slots: &[Slot], id| {
            find(slots, id)
                .and_then(|i| slots.get(i))
                .is_some_and(|s| s.kept)
        };
        let faults = &mut self.readout.faults;
        for s in self.t.sounding.drain(..) {
            if kept(&next.slots, s.node) {
                push_capped(&mut next.sounding, s, faults);
            }
        }
        for x in self.t.sets.drain(..) {
            if next.sounding.iter().any(|s| s.occ == x.occ) {
                push_capped(&mut next.sets, x, faults);
            }
        }
        for e in self.t.events.drain(..) {
            if kept(&next.slots, e.node) {
                push_capped(&mut next.events, e, faults);
            }
        }
        let mut old = std::mem::replace(&mut self.t, next);
        old.slots = olds;
        if let Some(mut prev) = self.plan.replace(p) {
            prev.tables = old;
            self.retire(Garbage::Plan(prev));
        }
        self.at_turn = false;
    }

    /// After landings or a turn at engine frame `t` (song frame `sf`): release
    /// what a landing cut, and strike what should be sounding and is not,
    /// telling the node how far in it is.
    fn rule(&mut self, sf: u64, t: u64) {
        let (Some(plan), mut rows, next) = self.rows(t) else {
            return;
        };
        for i in 0..rows.sounding.len() {
            if rows.sounding.get(i).is_some_and(|s| s.cut && !s.gone) {
                rows.off(i, 0);
            }
        }
        for (k, (entry, lane)) in plan.graph.nodes.iter().zip(plan.lanes.iter()).enumerate() {
            let onsets = onsets_of(plan, k);
            for (j, w) in lane.sounding(sf) {
                let struck = rows.sounding.iter().any(|s| {
                    s.node == entry.id && s.note == Some(j) && !s.gone && s.until.is_none()
                });
                if !struck {
                    let nodes = &plan.graph.nodes;
                    rows.written(next, entry.id, j, w, 0, sf - w.start, onsets, nodes);
                }
            }
        }
    }

    /// Releases and strikes inside song frames `[sf, sf + n)`, starting on engine frame `t`.
    fn cursor(&mut self, sf: u64, t: u64, n: u64, ruled: bool) {
        let (Some(plan), mut rows, next) = self.rows(t) else {
            return;
        };
        for i in 0..rows.sounding.len() {
            let Some(s) = rows.sounding.get(i).copied() else {
                continue;
            };
            if s.gone || s.cut {
                continue;
            }
            let at = match (s.until, s.note) {
                (Some(u), _) => (u < t + n).then(|| u.saturating_sub(t)),
                (None, Some(j)) => lane_of(plan, s.node)
                    .and_then(|(_, l)| l.note(j))
                    .map(|w| w.end)
                    .filter(|&e| e >= sf && e < sf + n)
                    .map(|e| e - sf),
                (None, None) => None,
            };
            if let Some(at) = at {
                rows.off(i, at);
            }
        }
        // A rule on this slice's first frame has struck the notes starting there.
        let lo = if ruled { sf + 1 } else { sf };
        for (k, (entry, lane)) in plan.graph.nodes.iter().zip(plan.lanes.iter()).enumerate() {
            let a = lane.notes.partition_point(|w| w.start < lo);
            if lane.notes.get(a).is_none_or(|w| w.start >= sf + n) {
                continue;
            }
            let onsets = onsets_of(plan, k);
            let nodes = &plan.graph.nodes;
            for (j, w) in lane.notes.iter().enumerate().skip(a) {
                if w.start >= sf + n {
                    break;
                }
                let j = j as u32;
                let before = rows.sounding.len();
                rows.written(next, entry.id, j, w, w.start - sf, 0, onsets, nodes);
                if w.end < sf + n && rows.sounding.len() > before {
                    rows.off(before, w.end - sf);
                }
            }
        }
    }

    /// A node leaves: on a seek straight back to the host; otherwise it fades
    /// with silent input (what it last heard is gone) while the edges out of
    /// it fade.
    fn leave(&mut self, mut o: Slot, seek: bool, fading: &mut Vec<Fading>) {
        for b in o.bufs.iter_mut().take(o.audio_in) {
            b.fill(0.0);
        }
        if seek {
            self.retire(Garbage::Node(o));
            return;
        }
        (o.dormant, o.kept) = (false, false);
        if let Err(f) = push_or_back(
            fading,
            Fading {
                slot: o,
                left: FADE,
            },
        ) {
            self.readout.faults |= fault::TABLE_FULL;
            self.retire(Garbage::Node(f.slot));
        }
    }

    /// Ports of kept node `id` (index `k` in the new plan) whose driver
    /// changed: a bound source of the old plan fades out from the weight it
    /// had. (An edge that drove one fades as an edge.)
    fn rebind(&mut self, id: NodeId, k: u32, rebound: &[bool], fades: &mut Vec<Fade>) {
        let Some((number, ok)) = self.plan.as_ref().and_then(|old| {
            let ok = old.graph.nodes.binary_search_by_key(&id, |n| n.id).ok()?;
            Some((old.number, ok))
        }) else {
            return;
        };
        for (p, _) in rebound.iter().enumerate().filter(|r| *r.1) {
            let Ok(q) = u16::try_from(p) else {
                continue;
            };
            let edge = self
                .plan
                .as_ref()
                .and_then(|old| old.binds.get(ok)?.get(p))
                .is_some_and(|b| matches!(b, Binding::Edge));
            if edge {
                continue;
            }
            let fade = Fade {
                old: Old::Bind {
                    to: Dest::Node(id, Target::Port(q)),
                    of: number,
                    node: ok as u32,
                    env: Env {
                        from: active_weight(&self.t.fades, id, q),
                        to: 0.0,
                        left: FADE,
                    },
                },
                dst: k,
            };
            self.keep_fade(fades, fade);
        }
    }

    /// Keep an edge's state in a table, or (never, while the host sizes it)
    /// send it back to the host.
    fn keep_edge(&mut self, v: &mut Vec<EdgeState>, st: EdgeState) {
        if let Err(st) = push_or_back(v, st) {
            self.readout.faults |= fault::TABLE_FULL;
            self.retire(Garbage::Edge(st));
        }
    }

    /// Keep a fade in a table, or (never, while the host sizes it) cut it,
    /// sending what it owns back to the host.
    fn keep_fade(&mut self, v: &mut Vec<Fade>, f: Fade) {
        if let Err(f) = push_or_back(v, f) {
            self.readout.faults |= fault::TABLE_FULL;
            if let Old::Edge { state, .. } = f.old {
                self.retire(Garbage::Edge(state));
            }
        }
    }

    fn retire(&mut self, g: Garbage) {
        match self.io.garbage.push(g) {
            Ok(()) => {
                self.io.pushed.fetch_add(1, Ordering::Release);
            }
            Err(PushError::Full(g)) => {
                self.readout.faults |= fault::GARBAGE_FULL;
                if self.pending.len() < self.pending.capacity() {
                    self.pending.push(g);
                } else {
                    // Unreachable while the credit law holds: leaking beats freeing here.
                    self.readout.faults |= fault::LEAKED;
                    std::mem::forget(g);
                }
            }
        }
    }

    fn flush_pending(&mut self) {
        while let Some(g) = self.pending.pop() {
            match self.io.garbage.push(g) {
                Ok(()) => {
                    self.io.pushed.fetch_add(1, Ordering::Release);
                }
                Err(PushError::Full(g)) => {
                    self.pending.push(g);
                    return;
                }
            }
        }
    }

    /// Injected events land on the quantum's first frame, at most `budget` of them.
    fn drain_inject(&mut self, t: u64, budget: usize) {
        for _ in 0..budget {
            let Ok(Injected { node, kind, ev }) = self.io.inject.pop() else {
                return;
            };
            let slot = find(&self.t.slots, node)
                .and_then(|k| self.t.slots.get(k))
                .filter(|s| s.kind == kind);
            let live = |s: &Sounding| s.node == node && !s.gone;
            match ev {
                Inj::On {
                    occ,
                    strike,
                    velocity,
                } => {
                    let held = self
                        .t
                        .sounding
                        .iter()
                        .filter(|s| s.injected && !s.gone)
                        .count();
                    let room = held < self.injected && self.inbox.len() < self.inbox.capacity();
                    if slot.is_none() || !room {
                        self.readout.refused += 1;
                        if slot.is_some() {
                            self.readout.faults |= fault::INJECT_FULL;
                        }
                        self.retire(Garbage::Hit(strike));
                        continue;
                    }
                    // The onset edges its hit passes in the graph in force, as
                    // the host found them (no filter runs here).
                    let mask = self.plan.as_ref().map_or(0, |p| strike.mask(p.graph.id));
                    let b = self.inbox.len() as u32;
                    self.inbox.push(strike);
                    let row = Sounding {
                        node,
                        occ,
                        note: None,
                        id: NoteId(u32::MAX),
                        injected: true,
                        origin: t as i64,
                        until: None,
                        cut: false,
                        gone: false,
                        off_at: 0,
                    };
                    let (plan, mut rows, _) = self.rows(t);
                    if rows.strike(row, 0, HitRef::Injected(b), velocity, (0, 0))
                        && let Some(plan) = plan
                        && let Ok(k) = plan.graph.nodes.binary_search_by_key(&node, |n| n.id)
                    {
                        let nodes = &plan.graph.nodes;
                        rows.onsets(occ, 0, velocity, mask, onsets_of(plan, k), nodes);
                    }
                }
                Inj::Off(occ) => {
                    let i = self.t.sounding.iter().position(|s| live(s) && s.occ == occ);
                    let Some(i) = i.filter(|_| slot.is_some()) else {
                        self.readout.stale += 1;
                        continue;
                    };
                    // An `On` queued in this same quantum: the tap never sounds.
                    let on = self
                        .t
                        .events
                        .iter()
                        .position(|e| e.occ == occ && matches!(e.what, What::On { .. }));
                    match on {
                        Some(_) => {
                            // The strike and everything derived from it (its onsets).
                            self.t.events.retain(|e| e.occ != occ);
                            self.t.sounding.swap_remove(i);
                            // Its values go with it: they must not hold a slot another note needs.
                            self.t.sets.retain(|x| x.occ != occ);
                        }
                        None => {
                            let (_, mut rows, _) = self.rows(t);
                            rows.off(i, 0);
                        }
                    }
                }
                Inj::Set { occ, port, value } => {
                    let held = self.t.sounding.iter().any(|s| live(s) && s.occ == occ);
                    if !held || slot.is_none() {
                        self.readout.stale += 1;
                        continue;
                    }
                    let sets = &mut self.t.sets;
                    match sets.iter_mut().find(|x| x.occ == occ && x.port == port) {
                        Some(x) => x.value = value,
                        None => {
                            push_capped(sets, Set { occ, port, value }, &mut self.readout.faults);
                        }
                    }
                }
            }
        }
    }

    /// Render `n` frames, `off` frames into the quantum that starts on engine frame `q`.
    fn render(&mut self, t: u64, sf: u64, off: usize, n: usize, q: u64) {
        let Engine {
            plan,
            t: tables,
            out,
            live,
            inbox,
            skip,
            stride,
            readout,
            ..
        } = self;
        let Some(plan) = plan.as_ref() else { return };
        let Tables {
            slots,
            sounding,
            sets,
            events,
            shifted,
            fading,
            fades,
            master,
        } = tables;
        events.sort_unstable_by_key(|e| {
            let order = match e.what {
                What::Off => 0,
                What::On { .. } => 1,
                What::Onset { .. } => 2,
            };
            (e.node, e.at, order, e.occ)
        });
        sounding.sort_unstable_by_key(|s| (s.node, s.occ));
        let cx = Shared {
            plan,
            sounding,
            sets,
            inbox,
            live,
            t,
            sf,
            n,
            q,
            skip: *skip,
        };
        for f in fading.iter_mut() {
            run_fading(&mut f.slot, &cx, readout);
            f.left = f.left.saturating_sub(n as u32);
        }
        let graph = &*plan.graph;
        for g in plan
            .order
            .iter()
            .filter_map(|&g| graph.groups.get(g as usize))
        {
            let cyclic = !g.delays.is_empty();
            let s = if cyclic {
                g.stride.min(*stride).max(1)
            } else {
                n
            };
            let mut a = 0;
            while a < n {
                let m = s.min(n - a);
                if cyclic {
                    for &d in &g.delays {
                        if let Some(slot) = slots.get_mut(d as usize) {
                            delay_read(slot, a, m);
                        }
                    }
                }
                for &k in &g.order {
                    let k = k as usize;
                    gather(slots, fading, fades, &cx, k, a, m);
                    let delay = graph.nodes.get(k).is_some_and(|e| e.delay.is_some());
                    match (delay, cyclic) {
                        (true, true) => {
                            if let Some(slot) = slots.get_mut(k) {
                                delay_write(slot, a, m);
                            }
                        }
                        (true, false) => {
                            if let Some(slot) = slots.get_mut(k) {
                                delay_through(slot, a, m);
                            }
                        }
                        (false, _) => process(slots, events, shifted, &cx, k, a, m, readout),
                    }
                }
                a += m;
            }
        }
        // The output: every edge into it, aligned and faded.
        for (e, st) in graph.master.iter().zip(master.iter_mut()) {
            let mut x = [0.0f32; Q];
            copy_from(slots, fading, Src::Slot(e.from), e.buf, 0, n, &mut x);
            if let Some(x) = x.get_mut(..n) {
                st.align(x);
                st.shape(x);
            }
            add_into(out.get_mut(usize::from(e.channel)), off, n, &x);
        }
        for f in fades.iter_mut() {
            let (Dest::Master(channel), true) = (f.to(), f.live()) else {
                continue;
            };
            let Old::Edge { state, src } = &mut f.old else {
                continue;
            };
            let mut x = [0.0f32; Q];
            copy_from(slots, fading, *src, state.key.buf, 0, n, &mut x);
            if let Some(x) = x.get_mut(..n) {
                state.align(x);
                state.shape(x);
            }
            add_into(out.get_mut(usize::from(channel)), off, n, &x);
        }
        events.clear();
        sounding.retain(|s| !s.gone);
        sets.retain(|x| sounding.iter().any(|s| s.occ == x.occ));
        while let Some(i) = self.t.fading.iter().position(|f| f.left == 0) {
            let f = self.t.fading.swap_remove(i);
            self.retire(Garbage::Node(f.slot));
        }
    }

    #[cfg(test)]
    pub(crate) fn skipping(&mut self, on: bool) {
        self.skip = on;
    }

    /// Render feedback groups in slices of at most `frames` (to test that
    /// delay-sized slices equal one frame at a time).
    #[cfg(test)]
    pub(crate) fn feedback_stride(&mut self, frames: usize) {
        self.stride = frames;
    }

    /// The written notes held now, as (written id, occurrence), sorted.
    #[cfg(test)]
    pub(crate) fn sounding(&self) -> Vec<(NoteId, Occurrence)> {
        let held = self.t.sounding.iter().filter(|s| !s.injected && !s.gone);
        let mut v: Vec<_> = held.map(|s| (s.id, s.occ)).collect();
        v.sort();
        v
    }

    #[cfg(test)]
    pub(crate) fn fading(&self) -> usize {
        self.t.fading.len()
    }

    #[cfg(test)]
    pub(crate) fn fades(&self) -> usize {
        self.t.fades.iter().filter(|f| f.live()).count()
    }
}

/// An edge that does not continue, turned into a fade into node `dst` (or
/// the output): from the gain it has now to silence. An edge into a port
/// fades from the weight its port's driver had among the fades `fading`.
fn fade_out(mut state: EdgeState, fading: &[Fade], dst: u32) -> Fade {
    state.env = match state.key.to {
        Dest::Node(id, Target::Port(q)) => Env {
            from: active_weight(fading, id, q),
            to: 0.0,
            left: FADE,
        },
        _ => state.env.out(),
    };
    Fade {
        old: Old::Edge {
            state,
            src: Src::Fading(0),
        },
        dst,
    }
}

/// The weight a port's active driver has now: what its fading drivers leave.
fn active_weight(fades: &[Fade], id: NodeId, port: u16) -> f32 {
    let to = Dest::Node(id, Target::Port(port));
    let w: f32 = fades
        .iter()
        .filter(|f| f.live() && f.to() == to)
        .map(|f| f.env().gain())
        .sum();
    (1.0 - w).clamp(0.0, 1.0)
}

/// A port's value from its active driver's `v` and its fading drivers'
/// weighted sum `old` and summed gain `w`: the active driver takes the weight
/// the fading ones leave (none once they hold all of it: each fading driver
/// starts from the weight its driver had, so they pass 1 only by rounding).
fn blend(old: f32, w: f32, v: f32) -> f32 {
    old + (1.0 - w).max(0.0) * v
}

/// A kept node's state back to a fresh build's (a seek).
fn reset(o: &mut Slot) {
    match &mut o.body {
        Body::Node(n) => n.reset(),
        Body::Delay { ring, pos } => {
            ring.fill(0.0);
            *pos = 0;
        }
        Body::Missing => {}
    }
    o.ins.iter_mut().for_each(EdgeState::reset);
    o.block_q = u64::MAX;
    o.dormant = false;
}

/// A slot with nothing in it, made without allocating.
fn missing(id: NodeId, kind: std::any::TypeId) -> Slot {
    Slot {
        id,
        kind,
        serial: 0,
        body: Body::Missing,
        bufs: Vec::new(),
        audio_in: 0,
        audio_out: 0,
        ports: Vec::new(),
        olds: Vec::new(),
        weights: Vec::new(),
        fading: Vec::new(),
        specs: &[],
        block: Vec::new(),
        block_q: u64::MAX,
        ins: Vec::new(),
        dormant: true,
        kept: false,
    }
}

/// Move the state of the edge `key` out of `old`, or make an empty one (and a
/// fault) if the host and engine disagree.
fn take_state(old: &mut Vec<EdgeState>, key: &EdgeKey, faults: &mut u64) -> EdgeState {
    match old.iter().position(|s| s.key == *key) {
        Some(i) => old.swap_remove(i),
        None => {
            *faults |= fault::MISSING;
            EdgeState {
                key: *key,
                serial: 0,
                ring: Vec::new(),
                pos: 0,
                env: Env::FULL,
            }
        }
    }
}

/// The note of plan `p` that the sounding row `s` continues as, at song frame
/// `sf`: the note with its id in its node's lane, in this landing's
/// continuation set, and sounding there (or held past a turn).
fn continuation(p: &Plan, s: &Sounding, sf: u64) -> Option<u32> {
    let (k, lane) = lane_of(p, s.node)?;
    let j = lane.find(s.id)?;
    let w = lane.note(j)?;
    let listed = p.continues.get(k).and_then(|c| c.get(j as usize)) == Some(&true);
    let sounds = w.start <= sf && sf < w.end;
    (listed && (sounds || s.until.is_some())).then_some(j)
}

/// Capture the per-note values row `s` reads from the old plan's lane at
/// engine frame `t`, so a cut note keeps its own values (never another note's).
fn capture(
    old: Option<&Plan>,
    s: &Sounding,
    t: u64,
    sets: &[Set],
    into: &mut Vec<Set>,
    faults: &mut u64,
) {
    let (Some(plan), Some(j)) = (old, s.note) else {
        return;
    };
    let Some((_, lane)) = lane_of(plan, s.node) else {
        return;
    };
    for c in lane.curves_of(j) {
        if sets.iter().any(|x| x.occ == s.occ && x.port == c.port) {
            continue;
        }
        let value = Value::of(&c.points, t as i64 - s.origin, 1).at(0);
        push_capped(
            into,
            Set {
                occ: s.occ,
                port: c.port,
                value,
            },
            faults,
        );
    }
}

fn push_or_back<T>(v: &mut Vec<T>, x: T) -> Result<(), T> {
    if v.len() < v.capacity() {
        v.push(x);
        Ok(())
    } else {
        Err(x)
    }
}

/// The run of a sorted table whose key is `id`.
fn span<T>(v: &[T], key: impl Fn(&T) -> NodeId, id: NodeId) -> &[T] {
    let a = v.partition_point(|x| key(x) < id);
    let b = v.partition_point(|x| key(x) <= id);
    v.get(a..b).unwrap_or(&[])
}

/// What every node of a slice may look up.
struct Shared<'a> {
    plan: &'a Plan,
    sounding: &'a [Sounding],
    sets: &'a [Set],
    inbox: &'a [Strike],
    live: &'a [f32],
    /// The slice's first engine frame and song frame, its length, and the
    /// engine frame its quantum starts on.
    t: u64,
    sf: u64,
    n: usize,
    q: u64,
    skip: bool,
}

/// Copy frames `a..a + m` of buffer `buf` of a source into `x[..m]`.
fn copy_from(
    slots: &[Slot],
    fading: &[Fading],
    src: Src,
    buf: u16,
    a: usize,
    m: usize,
    x: &mut [f32; Q],
) {
    let slot = match src {
        Src::Slot(k) => slots.get(k as usize),
        Src::Fading(serial) => fading
            .iter()
            .find(|f| f.slot.serial == serial)
            .map(|f| &f.slot),
    };
    let from = slot
        .and_then(|s| s.bufs.get(usize::from(buf)))
        .and_then(|b| b.get(a..a + m));
    if let (Some(from), Some(to)) = (from, x.get_mut(..m)) {
        to.copy_from_slice(from);
    }
}

fn add_into(dst: Option<&mut [f32; Q]>, a: usize, m: usize, x: &[f32; Q]) {
    if let Some(d) = dst.and_then(|d| d.get_mut(a..a + m)) {
        for (d, s) in d.iter_mut().zip(x) {
            *d += s;
        }
    }
}

/// A port's value from a mapped signal: `x` in `s0..s1` goes linearly onto
/// `lo..hi` (in `f64`, so no finite range overflows), then is made finite and
/// clamped to the port's range.
fn mapped(map: [f32; 4], x: f32, spec: &PortSpec) -> f32 {
    let [s0, s1, lo, hi] = map.map(f64::from);
    clean(lo + (f64::from(x) - s0) * ((hi - lo) / (s1 - s0)), spec)
}

/// A value made finite (a value that is not becomes the port's default) and
/// clamped to the port's range, then narrowed.
fn clean(v: f64, spec: &PortSpec) -> f32 {
    if v.is_finite() {
        v.clamp(f64::from(spec.lo), f64::from(spec.hi)) as f32
    } else {
        spec.default
    }
}

/// A bound source's value at song frame `sf`: what drives a port, apart from an edge.
fn bound_value(binding: Option<&Binding>, spec: &PortSpec, sf: u64, live: &[f32]) -> f32 {
    match binding {
        Some(Binding::Curve(c)) => Value::of(c, sf as i64, 1).at(0),
        Some(Binding::Expr(e)) => clean(e.at(sf, live), spec),
        Some(Binding::Edge | Binding::Default) | None => spec.default,
    }
}

/// Gather node `k`'s inputs for frames `a..a + m`: every edge into it, through
/// its alignment ring and envelope, summed into an audio input or mapped onto
/// a port; then the drivers fading out of it (edges summed into inputs; edges
/// and bound sources weighted into a port's fading sum).
fn gather(
    slots: &mut [Slot],
    fading: &[Fading],
    fades: &mut [Fade],
    cx: &Shared,
    k: usize,
    a: usize,
    m: usize,
) {
    let Some(edges) = cx.plan.graph.ins.get(k) else {
        return;
    };
    if let Some(slot) = slots.get_mut(k) {
        for b in slot.bufs.iter_mut().take(slot.audio_in) {
            if let Some(b) = b.get_mut(a..a + m) {
                b.fill(0.0);
            }
        }
        slot.fading.fill(false);
    }
    for (j, e) in edges.iter().enumerate() {
        let src_k = e.from as usize;
        if let Target::Input(i) = e.into
            && src_k != k
            && slots
                .get(k)
                .and_then(|s| s.ins.get(j))
                .is_some_and(|st| st.ring.is_empty() && st.env == Env::FULL)
        {
            let (src_slot, dst_slot) = if src_k < k {
                let Some((lo, hi)) = slots.split_at_mut_checked(k) else {
                    return;
                };
                (lo.get(src_k), hi.first_mut())
            } else {
                let Some((lo, hi)) = slots.split_at_mut_checked(src_k) else {
                    return;
                };
                (hi.first(), lo.get_mut(k))
            };
            if let (Some(src), Some(dst)) = (
                src_slot
                    .and_then(|s| s.bufs.get(usize::from(e.buf)))
                    .and_then(|b| b.get(a..a + m)),
                dst_slot
                    .and_then(|s| s.bufs.get_mut(usize::from(i)))
                    .and_then(|b| b.get_mut(a..a + m)),
            ) {
                for (d, &s) in dst.iter_mut().zip(src) {
                    *d += s;
                }
            }
            continue;
        }
        let mut x = [0.0f32; Q];
        copy_from(slots, fading, Src::Slot(e.from), e.buf, a, m, &mut x);
        let Some(slot) = slots.get_mut(k) else {
            return;
        };
        let Some(st) = slot.ins.get_mut(j) else {
            continue;
        };
        if let Some(x) = x.get_mut(..m) {
            st.align(x);
        }
        match e.into {
            Target::Input(i) => {
                if let Some(x) = x.get_mut(..m) {
                    st.shape(x);
                }
                add_into(slot.bufs.get_mut(usize::from(i)), a, m, &x);
            }
            Target::Port(p) => {
                let (Some(spec), Some(map)) = (slot.specs.get(usize::from(p)), e.map) else {
                    continue;
                };
                if let Some(dst) = slot
                    .ports
                    .get_mut(usize::from(p))
                    .and_then(|b| b.get_mut(a..a + m))
                {
                    for (d, &v) in dst.iter_mut().zip(&x) {
                        *d = mapped(map, v, spec);
                    }
                }
            }
        }
    }
    let olds = &cx.plan.olds;
    for f in fades.iter_mut() {
        if f.dst as usize != k || !f.live() {
            continue;
        }
        let Dest::Node(_, into) = f.to() else {
            continue;
        };
        let mut x = [0.0f32; Q];
        if let Old::Edge { state, src } = &mut f.old {
            copy_from(slots, fading, *src, state.key.buf, a, m, &mut x);
            if let Some(x) = x.get_mut(..m) {
                state.align(x);
            }
        }
        let Some(slot) = slots.get_mut(k) else {
            return;
        };
        match (into, &mut f.old) {
            (Target::Input(i), Old::Edge { state, .. }) => {
                if let Some(x) = x.get_mut(..m) {
                    state.shape(x);
                }
                add_into(slot.bufs.get_mut(usize::from(i)), a, m, &x);
            }
            (Target::Port(p), old) => {
                let p = usize::from(p);
                let Some(&spec) = slot.specs.get(p) else {
                    continue;
                };
                let fresh = slot.fading.get(p) == Some(&false);
                let (Some(sum), Some(w), Some(seen)) = (
                    slot.olds.get_mut(p).and_then(|b| b.get_mut(a..a + m)),
                    slot.weights.get_mut(p).and_then(|b| b.get_mut(a..a + m)),
                    slot.fading.get_mut(p),
                ) else {
                    continue;
                };
                if fresh {
                    sum.fill(0.0);
                    w.fill(0.0);
                }
                *seen = true;
                match old {
                    Old::Edge { state, .. } => {
                        let map = state.key.map.map(f32::from_bits);
                        for ((s, w), &v) in sum.iter_mut().zip(w.iter_mut()).zip(&x) {
                            let g = state.env.gain();
                            *s += g * mapped(map, v, &spec);
                            *w += g;
                            state.env.step();
                        }
                    }
                    Old::Bind { of, node, env, .. } => {
                        let binding = olds
                            .iter()
                            .find(|o| o.0 == *of)
                            .and_then(|o| o.1.get(*node as usize)?.get(p));
                        let sf = cx.sf + a as u64;
                        for (i, (s, w)) in sum.iter_mut().zip(w.iter_mut()).enumerate() {
                            let g = env.gain();
                            *s += g * bound_value(binding, &spec, sf + i as u64, cx.live);
                            *w += g;
                            env.step();
                        }
                    }
                }
            }
            (Target::Input(_), Old::Bind { .. }) => {}
        }
    }
}

/// A delay's output for frames `a..a + m` (`m` at most its length): its history.
fn delay_read(slot: &mut Slot, a: usize, m: usize) {
    let Slot { body, bufs, .. } = slot;
    let Body::Delay { ring, pos } = body else {
        return;
    };
    let d = ring.len();
    let Some(out) = bufs.get_mut(1).and_then(|b| b.get_mut(a..a + m)) else {
        return;
    };
    if d == 0 {
        out.fill(0.0);
        return;
    }
    let first = m.min(d - *pos);
    if let (Some(src), Some(dst)) = (ring.get(*pos..*pos + first), out.get_mut(..first)) {
        dst.copy_from_slice(src);
    }
    if first < m
        && let (Some(src), Some(dst)) = (ring.get(..m - first), out.get_mut(first..))
    {
        dst.copy_from_slice(src);
    }
}

/// A delay takes in frames `a..a + m` of its input (after they were read).
fn delay_write(slot: &mut Slot, a: usize, m: usize) {
    let Slot { body, bufs, .. } = slot;
    let Body::Delay { ring, pos } = body else {
        return;
    };
    let d = ring.len();
    if d == 0 {
        return;
    }
    if let Some(input) = bufs.first().and_then(|b| b.get(a..a + m)) {
        let first = m.min(d - *pos);
        if let (Some(src), Some(dst)) = (input.get(..first), ring.get_mut(*pos..*pos + first)) {
            dst.copy_from_slice(src);
        }
        if first < m
            && let (Some(src), Some(dst)) = (input.get(first..), ring.get_mut(..m - first))
        {
            dst.copy_from_slice(src);
        }
    }
    *pos = (*pos + m) % d;
}

/// A delay outside any loop: read and write in turns no longer than itself.
fn delay_through(slot: &mut Slot, a: usize, m: usize) {
    let d = match &slot.body {
        Body::Delay { ring, .. } => ring.len().max(1),
        _ => return,
    };
    let mut done = 0;
    while done < m {
        let c = d.min(m - done);
        delay_read(slot, a + done, c);
        delay_write(slot, a + done, c);
        done += c;
    }
}

/// A port's value on frame `a` of the slice: what a block-rate port takes
/// for its quantum (blended with what fades out of it there).
fn value_at(slot: &Slot, binding: Option<&Binding>, p: usize, cx: &Shared, a: usize) -> f32 {
    let Some(spec) = slot.specs.get(p) else {
        return 0.0;
    };
    let v = match binding {
        Some(Binding::Edge) => match slot.ports.get(p).and_then(|b| b.get(a)) {
            Some(&v) => v,
            None => spec.default,
        },
        other => bound_value(other, spec, cx.sf + a as u64, cx.live),
    };
    let at = |b: &Vec<[f32; Q]>| b.get(p).and_then(|b| b.get(a)).copied();
    match (slot.fading.get(p), at(&slot.olds), at(&slot.weights)) {
        (Some(true), Some(old), Some(w)) => blend(old, w, v),
        _ => v,
    }
}

/// Fill the per-sample buffer of every audio-rate port that needs one for
/// frames `a..a + m`: a source that moves within a quantum, and a port with
/// a driver fading out of it (its active driver blended with the fading ones).
fn drive_ports(slot: &mut Slot, binds: &[Binding], cx: &Shared, a: usize, m: usize) {
    let Slot {
        ports,
        olds,
        weights,
        fading,
        specs,
        ..
    } = slot;
    for (p, spec) in specs.iter().enumerate() {
        if spec.rate != Rate::Audio {
            continue;
        }
        let binding = binds.get(p);
        let fades = fading.get(p) == Some(&true);
        let moving = matches!(binding, Some(Binding::Expr(e)) if !e.per_quantum());
        let Some(dst) = ports.get_mut(p).and_then(|b| b.get_mut(a..a + m)) else {
            continue;
        };
        // An edge's mapped values are there already (from `gather`).
        if !matches!(binding, Some(Binding::Edge)) && (fades || moving) {
            let sf = cx.sf + a as u64;
            for (i, d) in dst.iter_mut().enumerate() {
                *d = bound_value(binding, spec, sf + i as u64, cx.live);
            }
        }
        if fades
            && let (Some(old), Some(w)) = (
                olds.get(p).and_then(|b| b.get(a..a + m)),
                weights.get(p).and_then(|b| b.get(a..a + m)),
            )
        {
            for ((d, &o), &w) in dst.iter_mut().zip(old).zip(w) {
                *d = blend(o, w, *d);
            }
        }
    }
}

/// Run node `k` for frames `a..a + m`, unless it is dormant with nothing to wake it.
#[allow(clippy::too_many_arguments)]
fn process(
    slots: &mut [Slot],
    events: &[Event],
    shifted: &mut Vec<Event>,
    cx: &Shared,
    k: usize,
    a: usize,
    m: usize,
    r: &mut Readout,
) {
    let binds = cx.plan.binds.get(k).map_or(&[][..], |b| b.as_slice());
    let Some(slot) = slots.get_mut(k) else {
        return;
    };
    let id = slot.id;
    let all = span(events, |e| e.node, id);
    let evs: &[Event] = if a == 0 && m == cx.n {
        all
    } else {
        let lo = all.partition_point(|e| (e.at as usize) < a);
        let hi = all.partition_point(|e| (e.at as usize) < a + m);
        shifted.clear();
        for e in all.get(lo..hi).into_iter().flatten() {
            let moved = Event {
                at: e.at - a as u32,
                ..*e
            };
            push_capped(shifted, moved, &mut r.faults);
        }
        shifted
    };
    if slot.block_q != cx.q {
        for p in 0..slot.specs.len() {
            if slot.specs.get(p).is_some_and(|s| s.rate == Rate::Block) {
                let v = value_at(slot, binds.get(p), p, cx, a);
                if let Some(b) = slot.block.get_mut(p) {
                    *b = v;
                }
            }
        }
        slot.block_q = cx.q;
    }
    drive_ports(slot, binds, cx, a, m);
    let Slot {
        body,
        bufs,
        ports,
        fading,
        block,
        specs,
        audio_in,
        audio_out,
        dormant,
        ..
    } = slot;
    let outs_from = *audio_in;
    for b in bufs.iter_mut().skip(outs_from) {
        if let Some(b) = b.get_mut(a..a + m) {
            b.fill(0.0);
        }
    }
    if cx.skip
        && *dormant
        && evs.is_empty()
        && bufs
            .iter()
            .take(*audio_in)
            .flat_map(|b| b.get(a..a + m).into_iter().flatten())
            .all(|&x| x == 0.0)
    {
        return;
    }
    let Body::Node(node) = body else {
        r.faults |= fault::MISSING;
        return;
    };
    let Some((ins, outs)) = bufs.split_at_mut_checked(outs_from) else {
        return;
    };
    let lane = lane_of(cx.plan, id).map(|(_, l)| l);
    let look = Lookup {
        binds,
        specs,
        ports,
        fading,
        block,
        lane,
        rows: span(cx.sounding, |s| s.node, id),
        sets: cx.sets,
        inbox: cx.inbox,
        live: cx.live,
        t: cx.t + a as u64,
        sf: cx.sf + a as u64,
        a,
        m,
    };
    let mut run = Run::new(
        EngineFrame(cx.t + a as u64),
        a,
        m,
        evs,
        ins,
        outs,
        *audio_out,
        &look,
    );
    if dsp::trap::ON.load(std::sync::atomic::Ordering::Relaxed) {
        dsp::trap::NOW.store(cx.t, std::sync::atomic::Ordering::Relaxed);
        dsp::trap::look("between nodes");
    }
    *dormant = node.run(&mut run) == Activity::Dormant;
    if dsp::trap::ON.load(std::sync::atomic::Ordering::Relaxed) {
        dsp::trap::look(&format!("NODE {}", node.kind_of()));
    }
    r.steals += u64::from(run.steals());
    if run.misused() {
        r.faults |= fault::NODE_MISUSE;
    }
}

/// Run a fading node over the whole slice, with silent input and its ports at
/// their defaults.
fn run_fading(slot: &mut Slot, cx: &Shared, r: &mut Readout) {
    let n = cx.n;
    for b in slot.bufs.iter_mut().take(slot.audio_in) {
        if let Some(b) = b.get_mut(..n) {
            b.fill(0.0);
        }
    }
    if matches!(slot.body, Body::Delay { .. }) {
        delay_through(slot, 0, n);
        return;
    }
    let Slot {
        body,
        bufs,
        ports,
        block,
        specs,
        audio_in,
        audio_out,
        dormant,
        ..
    } = slot;
    for b in bufs.iter_mut().skip(*audio_in) {
        if let Some(b) = b.get_mut(..n) {
            b.fill(0.0);
        }
    }
    if cx.skip && *dormant {
        return;
    }
    let Body::Node(node) = body else {
        return;
    };
    let Some((ins, outs)) = bufs.split_at_mut_checked(*audio_in) else {
        return;
    };
    let look = Lookup {
        binds: &[],
        specs,
        ports,
        fading: &[],
        block,
        lane: None,
        rows: &[],
        sets: &[],
        inbox: &[],
        live: cx.live,
        t: cx.t,
        sf: cx.sf,
        a: 0,
        m: n,
    };
    let mut run = Run::new(EngineFrame(cx.t), 0, n, &[], ins, outs, *audio_out, &look);
    if dsp::trap::ON.load(std::sync::atomic::Ordering::Relaxed) {
        dsp::trap::NOW.store(cx.t, std::sync::atomic::Ordering::Relaxed);
        dsp::trap::look("between nodes");
    }
    *dormant = node.run(&mut run) == Activity::Dormant;
    if dsp::trap::ON.load(std::sync::atomic::Ordering::Relaxed) {
        dsp::trap::look(&format!("NODE {}", node.kind_of()));
    }
    r.steals += u64::from(run.steals());
}

/// What a node may look up during a slice.
struct Lookup<'a> {
    /// What drives each port (empty for a fading node: every port at its default).
    binds: &'a [Binding],
    specs: &'a [PortSpec],
    ports: &'a [[f32; Q]],
    /// Per port: whether its buffer holds a crossfade this slice.
    fading: &'a [bool],
    block: &'a [f32],
    lane: Option<&'a Lane>,
    /// The node's held notes, sorted by occurrence.
    rows: &'a [Sounding],
    sets: &'a [Set],
    inbox: &'a [Strike],
    live: &'a [f32],
    /// The slice's first engine and song frame, and where it lies in the buffers.
    t: u64,
    sf: u64,
    a: usize,
    m: usize,
}

impl Context for Lookup<'_> {
    fn value(&self, port: u16) -> Option<Value<'_>> {
        let p = usize::from(port);
        let spec = self.specs.get(p)?;
        if self.binds.is_empty() {
            return Some(Value::One(Plain::Static(spec.default)));
        }
        let buffer = || {
            Some(Value::One(Plain::Audio(
                self.ports.get(p)?.get(self.a..self.a + self.m)?,
            )))
        };
        if spec.rate == Rate::Audio && self.fading.get(p) == Some(&true) {
            return buffer();
        }
        match (spec.rate, self.binds.get(p)) {
            (Rate::Block, _) => Some(Value::One(Plain::Static(*self.block.get(p)?))),
            (Rate::Audio, Some(Binding::Curve(c))) => Some(Value::of(c, self.sf as i64, self.m)),
            (Rate::Audio, Some(Binding::Expr(e))) if e.per_quantum() => Some(Value::One(
                Plain::Static(clean(e.at(self.sf, self.live), spec)),
            )),
            (Rate::Audio, Some(Binding::Expr(_) | Binding::Edge)) => buffer(),
            (Rate::Audio, Some(Binding::Default) | None) => {
                Some(Value::One(Plain::Static(spec.default)))
            }
        }
    }

    fn note_value(&self, occ: Occurrence, port: u16) -> Option<Value<'_>> {
        // (A port the node has, or none.)
        self.specs.get(usize::from(port))?;
        if let Some(x) = self.sets.iter().find(|x| x.occ == occ && x.port == port) {
            return Some(Value::One(Plain::Static(x.value)));
        }
        let row = self
            .rows
            .binary_search_by_key(&occ, |s| s.occ)
            .ok()
            .and_then(|i| self.rows.get(i));
        let curve = row.and_then(|s| Some((s, self.lane?.curve(s.note?, port)?)));
        // (The note's own curve, else what is bound to the port for every
        // note, else its default; a note whose `Off` is in this quantum, its
        // own through its `Off`'s frame and what is bound after it.)
        let Some((s, c)) = curve else {
            return self.value(port);
        };
        let own = Value::of(c, self.t as i64 - s.origin, self.m);
        let from = (s.off_at as usize + 1).saturating_sub(self.a);
        if !s.gone || from >= self.m {
            return Some(own);
        }
        let then = self.value(port)?;
        match (own.plain(), then.plain()) {
            (Some(own), Some(then)) if from > 0 => Some(Value::Ends { own, from, then }),
            _ => Some(then),
        }
    }

    fn note_overrides(&self, occ: Occurrence, port: u16) -> bool {
        if self.sets.iter().any(|x| x.occ == occ && x.port == port) {
            return true;
        }
        self.rows
            .binary_search_by_key(&occ, |s| s.occ)
            .ok()
            .and_then(|i| self.rows.get(i))
            .and_then(|s| self.lane?.curve(s.note?, port))
            .is_some()
    }

    fn hit(&self, hit: HitRef) -> Option<&(dyn Any + Send + Sync)> {
        match hit {
            HitRef::Written(j) => self.lane?.hits.get(j as usize).map(|h| h.as_ref()),
            HitRef::Injected(i) => self.inbox.get(i as usize).map(|h| h.hit.as_ref()),
        }
    }
}
