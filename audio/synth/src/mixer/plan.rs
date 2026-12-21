//! A plan: a song in frames, landed on the engine by the host. The host makes
//! it off the audio thread from the song and its own copy of the engine's
//! tables, so every decision a landing needs (which boxes are kept, which
//! edges keep their history, which notes continue, how big the tables are)
//! is made once, here, and every buffer the landing needs is made here too.

use crate::mixer::FADE;
use crate::mixer::engine::{Fade, Fading, Set, Sounding, Tables};
use crate::mixer::host::Refusal;
use crate::song::resolved::{Binding, Graph, Ident, Lane, Looped, NodeEntry, Target};
use crate::song::{Node, NodeId, PortSpec, Prepare, Q, Shape, Song};
use std::any::TypeId;
use std::sync::Arc;

/// Engine frames to song frames in closed form, so a seek, a loop turn and a
/// late plan all read one timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Transport {
    pub at: u64,
    pub from: u64,
    pub looped: Option<Looped>,
}

impl Transport {
    /// The song frame at engine frame `e >= at`. Both are under the horizon,
    /// so the sum is under 2^63; the engine renders nothing past the horizon.
    pub fn song_frame(&self, e: u64) -> u64 {
        let p = self.from.saturating_add(e.saturating_sub(self.at));
        match self.looped {
            Some(l) if self.from < l.end && p >= l.end => {
                l.start + (p - l.end) % (l.end - l.start).max(1)
            }
            _ => p,
        }
    }

    /// Frames from engine frame `e` to the next loop turn, if the loop is in play.
    pub fn turn_in(&self, e: u64) -> Option<u64> {
        let l = self.looped?;
        (self.from < l.end).then(|| l.end - self.song_frame(e))
    }
}

/// Where an edge goes: an input or port of a node, or an output channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dest {
    Node(NodeId, Target),
    Master(u16),
}

/// What makes two edges of two plans one edge: the same source output, the
/// same destination, the same alignment delay and the same mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EdgeKey {
    pub from: NodeId,
    pub buf: u16,
    pub to: Dest,
    pub delay: u32,
    pub map: [u32; 4],
}

/// A gain that moves in a straight line from `from` to `to` over the
/// [`FADE`] frames left: an edge fading in or out, or a port driver fading
/// out. A fade interrupted starts its next from the gain it reached.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Env {
    pub from: f32,
    pub to: f32,
    pub left: u32,
}

impl Env {
    /// Full gain, not moving.
    pub const FULL: Env = Env {
        from: 1.0,
        to: 1.0,
        left: 0,
    };

    /// From silence to full gain.
    pub const IN: Env = Env {
        from: 0.0,
        to: 1.0,
        left: FADE,
    };

    /// The gain of the next sample.
    pub fn gain(&self) -> f32 {
        self.to + (self.from - self.to) * (self.left as f32 / FADE as f32)
    }

    /// From the gain it has now to silence.
    pub fn out(&self) -> Env {
        Env {
            from: self.gain(),
            to: 0.0,
            left: FADE,
        }
    }

    /// One sample on.
    pub fn step(&mut self) {
        self.left = self.left.saturating_sub(1);
    }

    /// Whether it has reached silence and stays there.
    pub fn silent(&self) -> bool {
        self.left == 0 && self.to == 0.0
    }
}

/// An edge's running state on the audio side: its alignment history, and
/// the envelope that fades it in (an audio edge whose source was sounding).
pub(crate) struct EdgeState {
    pub key: EdgeKey,
    /// The source box this state has heard (set by the engine at a landing).
    pub serial: u64,
    /// The alignment delay's history (`key.delay` samples) and its position.
    /// An edge into a port starts it empty: an empty sample reads as the
    /// port's default (it is not a number, which a port takes as its default).
    pub ring: Vec<f32>,
    pub pos: usize,
    pub env: Env,
}

/// What an empty alignment sample holds: silence for audio, the port's
/// default for a port.
fn empty(key: &EdgeKey) -> f32 {
    match key.to {
        Dest::Node(_, Target::Port(_)) => f32::NAN,
        _ => 0.0,
    }
}

impl EdgeState {
    /// A fresh state, or a refusal if its history cannot be reserved.
    pub(crate) fn new(key: EdgeKey, env: Env) -> Result<EdgeState, Refusal> {
        let mut ring = room(key.delay as usize)?;
        ring.resize(key.delay as usize, empty(&key));
        Ok(EdgeState {
            key,
            serial: 0,
            ring,
            pos: 0,
            env,
        })
    }

    /// Delay `x` in place by the ring.
    pub(crate) fn align(&mut self, x: &mut [f32]) {
        let d = self.ring.len();
        if d == 0 {
            return;
        }
        let mut rest = x;
        while !rest.is_empty() {
            let n = rest.len().min(d - self.pos);
            let (head, tail) = rest.split_at_mut(n);
            if let Some(r) = self.ring.get_mut(self.pos..self.pos + n) {
                r.swap_with_slice(head);
            }
            self.pos += n;
            if self.pos == d {
                self.pos = 0;
            }
            rest = tail;
        }
    }

    /// Apply the envelope to `x` in place.
    pub(crate) fn shape(&mut self, x: &mut [f32]) {
        if self.env == Env::FULL {
            return;
        }
        for v in x.iter_mut() {
            *v *= self.env.gain();
            self.env.step();
        }
    }

    /// Back to an empty history at full gain (a seek).
    pub(crate) fn reset(&mut self) {
        let e = empty(&self.key);
        self.ring.fill(e);
        self.pos = 0;
        self.env = Env::FULL;
    }
}

/// What a slot runs: a node's box, or a delay's history.
pub(crate) enum Body {
    Node(Box<dyn Node>),
    Delay {
        ring: Vec<f32>,
        pos: usize,
    },
    /// A box the host did not send (never, while host and engine agree).
    Missing,
}

/// One node on the audio side.
pub(crate) struct Slot {
    pub id: NodeId,
    pub kind: TypeId,
    /// Which box this is: a new box gets a new serial at its landing.
    pub serial: u64,
    pub body: Body,
    /// Audio inputs, audio outputs, modulation outputs.
    pub bufs: Vec<[f32; Q]>,
    pub audio_in: usize,
    pub audio_out: usize,
    /// One buffer per port, for the ports driven per sample (by an edge, a
    /// source that moves within a quantum, or a crossfade).
    pub ports: Vec<[f32; Q]>,
    /// Per port, for this slice: the fading drivers' values weighted by their
    /// gains, summed, and their gains summed.
    pub olds: Vec<[f32; Q]>,
    pub weights: Vec<[f32; Q]>,
    /// Per port: whether a fading driver reaches it in this slice.
    pub fading: Vec<bool>,
    pub specs: &'static [PortSpec],
    /// Each block-rate port's value for the quantum starting at `block_q`.
    pub block: Vec<f32>,
    pub block_q: u64,
    /// The state of each edge into it, in the graph's order.
    pub ins: Vec<EdgeState>,
    pub dormant: bool,
    pub kept: bool,
}

/// What a plan brings for one node.
pub(crate) struct Fresh {
    pub keep: bool,
    /// For a kept node: per port, whether its driver changed (it crossfades).
    pub rebound: Vec<bool>,
    /// For a node that is not kept: its new slot, every edge into it fresh.
    pub slot: Option<Slot>,
    /// For a kept node: each edge into it, with a fresh state if it is new
    /// (`None`: the engine moves the edge's state from the old slot).
    pub ins: Vec<(EdgeKey, Option<EdgeState>)>,
    /// For a kept node: an empty table with room for its edges (the old one
    /// comes back here and leaves with the plan).
    pub spare: Vec<EdgeState>,
}

/// A compiled song, ready to land. Unchanged parts are shared with the song by `Arc`.
pub(crate) struct Plan {
    /// Plans sent before this one.
    pub number: u64,
    pub transport: Transport,
    pub seek: bool,
    pub graph: Arc<Graph>,
    pub lanes: Arc<[Lane]>,
    pub binds: Arc<[Vec<Binding>]>,
    /// The bindings of earlier plans a port may still be fading out from, by plan number.
    pub olds: Vec<(u64, Arc<[Vec<Binding>]>)>,
    /// Per node, in node order.
    pub fresh: Vec<Fresh>,
    /// Per output edge: its key, and a fresh state or `None` to move the old one.
    pub master: Vec<(EdgeKey, Option<EdgeState>)>,
    /// Per lane, per note: whether a sounding occurrence of it continues across this landing.
    pub continues: Vec<Vec<bool>>,
    /// The graph's groups in the order this plan renders them: the graph's
    /// order, changed only where an edge fading out at this landing must have
    /// its source run before its destination.
    pub order: Vec<u32>,
    /// Each node's place in that order (an edge whose source comes later than
    /// its destination cannot fade and is cut).
    pub pos: Vec<u32>,
    /// Empty and pre-sized: the engine moves its state into them without allocating.
    pub tables: Tables,
}

/// The host's copy of one node of the engine's table: the box it holds.
#[derive(Clone)]
pub(crate) struct Held {
    pub id: NodeId,
    pub ident: Ident,
    pub shape: Shape,
    pub pool: usize,
    pub delay: Option<u32>,
}

/// What the host remembers of the last plan it sent.
pub(crate) struct Last {
    pub transport: Transport,
    pub table: Vec<Held>,
    pub graph: Arc<Graph>,
    pub lanes: Arc<[Lane]>,
    pub binds: Arc<[Vec<Binding>]>,
}

/// Whether a box held as `old` is kept for node `n`: the same node (one
/// origin, its kind and an equal recipe), the same shape, and a pool at
/// least as large.
fn fits(old: &Held, n: &NodeEntry, pool: usize) -> bool {
    old.ident.is(&n.ident) && old.shape == n.shape && old.delay == n.delay && old.pool >= pool
}

fn held_by(table: &[Held], id: NodeId) -> Option<&Held> {
    let i = table.binary_search_by_key(&id, |h| h.id).ok()?;
    table.get(i)
}

fn pool_of(song: &Song, k: usize) -> usize {
    match song.pools().get(k) {
        Some(&p) => p,
        None => 1,
    }
}

/// The keys of the edges of a graph, per destination node and to the output.
fn keys(graph: &Graph) -> (Vec<Vec<EdgeKey>>, Vec<EdgeKey>) {
    let id = |k: u32| graph.nodes.get(k as usize).map(|n| n.id);
    let ins = graph
        .nodes
        .iter()
        .zip(&graph.ins)
        .map(|(n, edges)| {
            edges
                .iter()
                .filter_map(|e| {
                    Some(EdgeKey {
                        from: id(e.from)?,
                        buf: e.buf,
                        to: Dest::Node(n.id, e.into),
                        delay: e.delay,
                        map: e.map.map_or([0; 4], |m| m.map(f32::to_bits)),
                    })
                })
                .collect()
        })
        .collect();
    let master = graph
        .master
        .iter()
        .filter_map(|e| {
            Some(EdgeKey {
                from: id(e.from)?,
                buf: e.buf,
                to: Dest::Master(e.channel),
                delay: e.delay,
                map: [0; 4],
            })
        })
        .collect();
    (ins, master)
}

/// The keep decision for every node and edge of a song against the host's
/// table: made once at admission, and used for the credit reserved, the boxes
/// and edge states built, the table after the landing and the room for fades.
pub(crate) struct Decision {
    pub keep: Vec<bool>,
    /// The garbage a landing will send back: the old plan and every unkept node.
    pub retire: usize,
    /// Old nodes that leave (each fades out).
    pub removed: usize,
    /// The new graph's edge keys, per destination node and to the output.
    pub in_keys: Vec<Vec<EdgeKey>>,
    pub master_keys: Vec<EdgeKey>,
    /// Per node, per edge into it: whether its state moves from the old slot.
    pub moved: Vec<Vec<bool>>,
    /// Per output edge: whether its state moves.
    pub master_moved: Vec<bool>,
    /// Per node, per port: whether a kept node's port changed its driver.
    pub rebound: Vec<Vec<bool>>,
    /// Fades the landing starts: old edges into kept nodes and the output
    /// that do not continue, and ports whose bound source changed.
    pub faded: usize,
    /// The fading edges between two kept nodes, as (source, destination).
    pub fading: Vec<(NodeId, NodeId)>,
    /// The audio destinations (a kept node's input, an output channel) an
    /// edge fades out of: what is new there fades in, a crossfade.
    pub losing: Vec<Dest>,
    /// The host's table once the plan has landed.
    pub table: Vec<Held>,
}

/// What drives port `p` of node `k` of a graph: its binding, and the key of
/// the edge into it if an edge does.
fn driver<'a>(
    binds: &'a [Vec<Binding>],
    keys: &'a [Vec<EdgeKey>],
    k: usize,
    p: usize,
) -> (Option<&'a Binding>, Option<&'a EdgeKey>) {
    let bind = binds.get(k).and_then(|b| b.get(p));
    let edge = keys
        .get(k)
        .into_iter()
        .flatten()
        .find(|key| matches!(key.to, Dest::Node(_, Target::Port(q)) if usize::from(q) == p));
    (bind, edge)
}

pub(crate) fn decide(song: &Song, last: Option<&Last>) -> Result<Decision, Refusal> {
    let graph = song.graph();
    let table = last.map_or(&[][..], |l| l.table.as_slice());
    let keep: Vec<bool> = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(k, n)| held_by(table, n.id).is_some_and(|h| fits(h, n, pool_of(song, k))))
        .collect();
    let kept_id = |id: NodeId| {
        let k = graph.nodes.binary_search_by_key(&id, |n| n.id).ok();
        k.is_some_and(|k| keep.get(k) == Some(&true))
    };
    let removed = table.iter().filter(|h| !kept_id(h.id)).count();
    let retire = last.map_or(0, |_| 1 + removed);
    let (new_ins, new_master) = keys(graph);
    let (old_ins, old_master) = match last {
        Some(l) => keys(&l.graph),
        None => (Vec::new(), Vec::new()),
    };
    let old_index =
        |id: NodeId| last.and_then(|l| l.graph.nodes.binary_search_by_key(&id, |n| n.id).ok());
    let old_into = |id: NodeId| -> &[EdgeKey] {
        match old_index(id) {
            Some(k) => old_ins.get(k).map_or(&[], |v| v.as_slice()),
            None => &[],
        }
    };
    // An edge keeps its state when both ends are kept and it was there before.
    let moved: Vec<Vec<bool>> = graph
        .nodes
        .iter()
        .zip(&new_ins)
        .zip(&keep)
        .map(|((n, ks), &k)| {
            ks.iter()
                .map(|key| k && kept_id(key.from) && old_into(n.id).contains(key))
                .collect()
        })
        .collect();
    let master_moved: Vec<bool> = new_master
        .iter()
        .map(|key| kept_id(key.from) && old_master.contains(key))
        .collect();
    // A kept node's port changes driver when its binding or the edge into it
    // does. (The plan owns these: reserved, never an abort.)
    let mut rebinds = 0;
    let mut rebound: Vec<Vec<bool>> = room(graph.nodes.len())?;
    for (k, n) in graph.nodes.iter().enumerate() {
        let mut ports = filled(n.shape.ports.len(), false)?;
        if let (Some(l), Some(o), true) = (last, old_index(n.id), keep.get(k) == Some(&true)) {
            for (p, changed) in ports.iter_mut().enumerate() {
                let now = driver(song.binds(), &new_ins, k, p);
                let was = driver(&l.binds, &old_ins, o, p);
                *changed = now != was;
                // An edge that leaves fades as an edge; a bound source fades by itself.
                if *changed && !matches!(was.0, Some(Binding::Edge)) {
                    rebinds += 1;
                }
            }
        }
        rebound.push(ports);
    }
    let continues_into = |key: &EdgeKey, list: &[EdgeKey]| kept_id(key.from) && list.contains(key);
    let mut faded = rebinds;
    let mut fading = Vec::new();
    let mut losing = Vec::new();
    for (n, ks) in last
        .map_or(&[][..], |l| l.graph.nodes.as_slice())
        .iter()
        .zip(&old_ins)
    {
        if !kept_id(n.id) {
            continue;
        }
        let k = graph.nodes.binary_search_by_key(&n.id, |m| m.id).ok();
        let now = k
            .and_then(|k| new_ins.get(k))
            .map_or(&[][..], |v| v.as_slice());
        for key in ks.iter().filter(|key| !continues_into(key, now)) {
            faded += 1;
            if kept_id(key.from) {
                fading.push((key.from, n.id));
            }
            if matches!(key.to, Dest::Node(_, Target::Input(_))) {
                losing.push(key.to);
            }
        }
    }
    for key in old_master
        .iter()
        .filter(|key| !continues_into(key, &new_master))
    {
        faded += 1;
        losing.push(key.to);
    }
    let next = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(k, n)| match held_by(table, n.id) {
            Some(h) if keep.get(k) == Some(&true) => h.clone(),
            _ => Held {
                id: n.id,
                ident: n.ident.clone(),
                shape: n.shape,
                pool: pool_of(song, k),
                delay: n.delay,
            },
        })
        .collect();
    Ok(Decision {
        keep,
        retire,
        removed,
        in_keys: new_ins,
        master_keys: new_master,
        moved,
        master_moved,
        rebound,
        faded,
        fading,
        losing,
        table: next,
    })
}

/// The groups of `graph` in an order where every edge runs forward and, as
/// far as that allows, every fading edge between kept nodes runs forward too.
/// The fades this landing starts (`now`) outrank those still in flight from
/// earlier landings (`old`): a group runs once its sources have, wanted ones
/// of both kinds too; failing that, once its required sources and this
/// landing's wanted ones have; failing that, its required ones alone. Ready
/// groups go in the graph's own order. Returns it with each node's place.
pub(crate) fn transition_order(
    graph: &Graph,
    now: &[(NodeId, NodeId)],
    old: &[(NodeId, NodeId)],
) -> Result<(Vec<u32>, Vec<u32>), Refusal> {
    let index = |id: NodeId| graph.nodes.binary_search_by_key(&id, |n| n.id).ok();
    let groups = graph.groups.len();
    let mut group_of = filled(graph.nodes.len(), 0usize)?;
    for (g, group) in graph.groups.iter().enumerate() {
        for &v in &group.order {
            if let Some(x) = group_of.get_mut(v as usize) {
                *x = g;
            }
        }
    }
    // Between groups, per destination group: edges of the graph (must), and
    // the fading edges of this landing and of earlier ones (wanted).
    let mut must: Vec<Vec<usize>> = filled(groups, Vec::new())?;
    let mut want_now: Vec<Vec<usize>> = filled(groups, Vec::new())?;
    let mut want_old: Vec<Vec<usize>> = filled(groups, Vec::new())?;
    for (t, edges) in graph.ins.iter().enumerate() {
        for e in edges {
            let (a, b) = (group_of.get(e.from as usize), group_of.get(t));
            if let (Some(&a), Some(&b)) = (a, b)
                && a != b
                && let Some(m) = must.get_mut(b)
            {
                m.push(a);
            }
        }
    }
    for (fading, want) in [(now, &mut want_now), (old, &mut want_old)] {
        for &(src, dst) in fading {
            let (Some(src), Some(dst)) = (index(src), index(dst)) else {
                continue;
            };
            let (a, b) = (group_of.get(src), group_of.get(dst));
            if let (Some(&a), Some(&b)) = (a, b)
                && a != b
                && let Some(w) = want.get_mut(b)
            {
                w.push(a);
            }
        }
    }
    let mut done = filled(groups, false)?;
    let mut order = room(groups)?;
    while order.len() < groups {
        let all_done = |list: &[Vec<usize>], g: usize| {
            list.get(g)
                .into_iter()
                .flatten()
                .all(|&a| done.get(a) == Some(&true))
        };
        // How many kinds of wanted order a group keeps: 2 both, 1 this landing's, 0 none.
        let ready = |g: usize, keeps: u8| {
            done.get(g) == Some(&false)
                && all_done(&must, g)
                && (keeps < 1 || all_done(&want_now, g))
                && (keeps < 2 || all_done(&want_old, g))
        };
        let next = (0..groups)
            .find(|&g| ready(g, 2))
            .or_else(|| (0..groups).find(|&g| ready(g, 1)))
            .or_else(|| (0..groups).find(|&g| ready(g, 0)));
        let Some(g) = next else {
            break;
        };
        if let Some(d) = done.get_mut(g) {
            *d = true;
        }
        order.push(g as u32);
    }
    let mut pos = filled(graph.nodes.len(), 0u32)?;
    let mut place = 0u32;
    for &g in &order {
        for &v in graph
            .groups
            .get(g as usize)
            .map_or(&[][..], |g| g.order.as_slice())
        {
            if let Some(p) = pos.get_mut(v as usize) {
                *p = place;
            }
            place += 1;
        }
    }
    Ok((order, pos))
}

/// Whether note `j` of node `n` (lane `lane`) is the same note as the one with
/// its id in the last plan: the same place and length in beats, velocity, hit
/// and curves, and both allowed to continue.
fn same_note(n: &NodeEntry, lane: &Lane, j: usize, last: &Last) -> bool {
    let (Some(w), Some(hit)) = (lane.notes.get(j), lane.hits.get(j)) else {
        return false;
    };
    let Some(k) = last.graph.nodes.binary_search_by_key(&n.id, |o| o.id).ok() else {
        return false;
    };
    let Some(old_lane) = last.lanes.get(k) else {
        return false;
    };
    let Some(i) = old_lane.find(w.id) else {
        return false;
    };
    let (Some(o), Some(old_hit)) = (old_lane.note(i), old_lane.hits.get(i as usize)) else {
        return false;
    };
    let Ok(j) = u32::try_from(j) else {
        return false;
    };
    // The curves as written (beats and values), not as resolved to frames: a
    // tempo change moves frames, and two curves can round to the same frames.
    let curves = |l: &Lane, i: u32| {
        let c = l.curves_of(i);
        c.iter()
            .map(|c| (c.port, c.authored.clone()))
            .collect::<Vec<_>>()
    };
    // (The same origin: a note a builder numbered is one note only with
    // its own birth.)
    w.continues
        && o.continues
        && w.origin == o.origin
        && w.at == o.at
        && w.len == o.len
        && w.velocity.to_bits() == o.velocity.to_bits()
        && (n.same_hit)(hit.as_ref(), old_hit.as_ref())
        && curves(lane, j) == curves(old_lane, i)
}

/// Table sizes for one plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sizes {
    pub sounding: usize,
    pub events: usize,
    pub sets: usize,
    pub fading: usize,
    pub fades: usize,
}

/// A plan with the host's node table once it has landed.
pub(crate) struct Made {
    pub plan: Plan,
    pub table: Vec<Held>,
    /// Per fading edge of the decision: whether this plan's order lets it sound.
    pub forward: Vec<bool>,
    /// Per edge in flight it was given: whether its order cuts it.
    pub inflight_cut: Vec<bool>,
}

/// An empty table with room for `n` entries, or a refusal (never an abort).
pub(crate) fn room<T>(n: usize) -> Result<Vec<T>, Refusal> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| Refusal::Capacity)?;
    Ok(v)
}

/// `n` copies of `x`, or a refusal (never an abort).
fn filled<T: Clone>(n: usize, x: T) -> Result<Vec<T>, Refusal> {
    let mut v = room(n)?;
    v.resize(n, x);
    Ok(v)
}

/// A new slot for node `k` of `song`: its box, buffers and every edge into it.
fn new_slot(song: &Song, k: usize, n: &NodeEntry, keys: &[EdgeKey]) -> Result<Slot, Refusal> {
    let body = match n.delay {
        Some(d) => Body::Delay {
            ring: filled(d as usize, 0.0)?,
            pos: 0,
        },
        None => Body::Node((n.make)(Prepare {
            rate: song.rate(),
            pool: pool_of(song, k),
        })),
    };
    let ports = n.shape.ports.len();
    let mut ins = room(keys.len())?;
    for &key in keys {
        ins.push(EdgeState::new(key, Env::FULL)?);
    }
    let mut block = room(ports)?;
    block.extend(n.shape.ports.iter().map(|p| p.default));
    Ok(Slot {
        id: n.id,
        kind: n.ident.kind,
        serial: 0,
        body,
        bufs: filled(n.buffers(), [0.0; Q])?,
        audio_in: usize::from(n.shape.audio_in),
        audio_out: usize::from(n.shape.audio_out),
        ports: filled(ports, [0.0; Q])?,
        olds: filled(ports, [0.0; Q])?,
        weights: filled(ports, [0.0; Q])?,
        fading: filled(ports, false)?,
        specs: n.shape.ports,
        block,
        block_q: u64::MAX,
        ins,
        dormant: false,
        kept: false,
    })
}

/// What a plan is made from besides the song and the decision.
pub(crate) struct Making<'a> {
    pub number: u64,
    pub transport: Transport,
    pub seek: bool,
    pub last: Option<&'a Last>,
    pub sizes: Sizes,
    /// Fading edges that may still be in flight from earlier landings.
    pub inflight: &'a [(NodeId, NodeId)],
    /// The bindings of earlier plans that ports may still be fading out from.
    pub olds: Vec<(u64, Arc<[Vec<Binding>]>)>,
}

/// Make the plan the decision describes: fresh boxes only for nodes that are
/// not kept, fresh edge states only for edges that do not continue.
pub(crate) fn make(song: &Song, m: Making<'_>, decision: Decision) -> Result<Made, Refusal> {
    let Making {
        number,
        transport,
        seek,
        last,
        sizes,
        inflight,
        olds,
    } = m;
    let graph = song.graph();
    let Decision {
        keep,
        in_keys,
        master_keys,
        moved,
        master_moved,
        mut rebound,
        fading,
        losing,
        table,
        ..
    } = decision;
    let (order, pos) = transition_order(graph, &fading, inflight)?;
    // Which fading edges this order lets sound: a source placed before its
    // destination (the engine cuts the others).
    let sounds = |&(src, dst): &(NodeId, NodeId)| {
        let at = |id: NodeId| {
            let k = graph.nodes.binary_search_by_key(&id, |n| n.id).ok()?;
            pos.get(k).copied()
        };
        match (at(src), at(dst)) {
            (Some(a), Some(b)) => Some(a < b),
            _ => None,
        }
    };
    let mut forward = room(fading.len())?;
    forward.extend(fading.iter().map(|e| sounds(e) == Some(true)));
    let mut inflight_cut = room(inflight.len())?;
    inflight_cut.extend(inflight.iter().map(|e| sounds(e) == Some(false)));
    let tables = Tables {
        slots: room(graph.nodes.len())?,
        sounding: room::<Sounding>(sizes.sounding)?,
        sets: room::<Set>(sizes.sets)?,
        events: room(sizes.events)?,
        shifted: room(sizes.events)?,
        fading: room::<Fading>(sizes.fading)?,
        fades: room::<Fade>(sizes.fades)?,
        master: room(graph.master.len())?,
    };
    let kept_id = |id: NodeId| {
        let k = graph.nodes.binary_search_by_key(&id, |n| n.id).ok();
        k.is_some_and(|k| keep.get(k) == Some(&true))
    };
    // A new audio edge fades in when its source was already sounding (a kept
    // box), or when it replaces a contribution at its destination (an old
    // edge fades out of that input or channel: a crossfade, whatever the new
    // source is named). A brand-new node into a destination that loses
    // nothing starts from its own silence. A port takes no fade-in: its new
    // driver takes the weight its fading ones leave.
    let env = |key: &EdgeKey| {
        let audio = !matches!(key.to, Dest::Node(_, Target::Port(_)));
        if !seek && audio && (kept_id(key.from) || losing.contains(&key.to)) {
            Env::IN
        } else {
            Env::FULL
        }
    };
    let fresh_state = |key: &EdgeKey, moves: bool| -> Result<Option<EdgeState>, Refusal> {
        if moves {
            Ok(None)
        } else {
            EdgeState::new(*key, env(key)).map(Some)
        }
    };
    let mut fresh = room(graph.nodes.len())?;
    for (k, n) in graph.nodes.iter().enumerate() {
        let keys = in_keys.get(k).map_or(&[][..], |v| v.as_slice());
        if keep.get(k) == Some(&true) {
            let moved = moved.get(k).map_or(&[][..], |v| v.as_slice());
            let mut ins = room(keys.len())?;
            for (key, &m) in keys.iter().zip(moved) {
                ins.push((*key, fresh_state(key, m)?));
            }
            fresh.push(Fresh {
                keep: true,
                rebound: match rebound.get_mut(k) {
                    Some(r) => std::mem::take(r),
                    None => Vec::new(),
                },
                slot: None,
                ins,
                spare: room(keys.len())?,
            });
        } else {
            fresh.push(Fresh {
                keep: false,
                rebound: Vec::new(),
                slot: Some(new_slot(song, k, n, keys)?),
                ins: Vec::new(),
                spare: Vec::new(),
            });
        }
    }
    let mut master = room(master_keys.len())?;
    for (key, &m) in master_keys.iter().zip(&master_moved) {
        master.push((*key, fresh_state(key, m)?));
    }
    let mut continues = room(graph.nodes.len())?;
    for ((n, lane), &keep) in graph.nodes.iter().zip(song.lanes().iter()).zip(&keep) {
        let mut notes = filled(lane.notes.len(), false)?;
        for (j, c) in notes.iter_mut().enumerate() {
            *c = keep && last.is_some_and(|l| same_note(n, lane, j, l));
        }
        continues.push(notes);
    }
    let plan = Plan {
        number,
        transport,
        seek,
        graph: graph.clone(),
        lanes: song.lanes().clone(),
        binds: song.binds().clone(),
        olds,
        fresh,
        master,
        continues,
        order,
        pos,
        tables,
    };
    Ok(Made {
        plan,
        table,
        forward,
        inflight_cut,
    })
}
