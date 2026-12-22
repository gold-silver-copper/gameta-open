//! The thread boundary. Three things cross it: plans in with garbage out
//! (garbage slots reserved before a plan is sent), injected events and live
//! words in, and one readout page out that a reader never sees torn.
//!
//! The host makes every plan itself, from a song and the transport of the last
//! plan it sent, so a plan and its transport cannot be crossed: a caller asks
//! to continue at an engine frame, or to seek to a song frame, never both.

use crate::mixer::FADE;
use crate::mixer::engine::{Engine, Garbage};
use crate::mixer::plan::{Decision, Last, Making, Sizes, Transport, decide, make, room};
use rtrb::{Consumer, Producer, RingBuffer};
use crate::song::resolved::{Binding, Graph};
use crate::song::{
    Cannot, EngineFrame, HORIZON, Kind, NodeId, NodeRef, Occurrence, Port, Q, Scope, Song, SongFrame,
    TABLE_LIMIT, Unit,
};
use std::any::{Any, TypeId};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering, fence};

/// Ring and table sizes fixed when the engine is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    /// The engine's sample rate: a song at another rate is refused.
    pub rate: u32,
    /// Output channels of every block: a song with more is refused.
    pub channels: u16,
    pub plans: usize,
    pub garbage: usize,
    /// Injected commands one quantum takes in at most (the inject ring's size).
    pub inject: usize,
    /// Injected notes that may sound at once; one more is refused and counted.
    pub injected: usize,
    pub live: usize,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            rate: 48_000,
            channels: 2,
            plans: 8,
            garbage: 64,
            inject: 256,
            injected: 32,
            live: 8,
        }
    }
}

/// Why the host did not send something. Nothing was sent; the caller may retry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// A ring or the garbage credit is full: drain and retry.
    Backpressure,
    /// A continuation with no plan before it.
    NoPlan,
    /// A landing before the last plan's landing frame.
    Backwards,
    /// A frame at or beyond the horizon.
    Horizon,
    /// A song at another sample rate than the engine's.
    Rate,
    /// A song with more output channels than the engine's.
    Channels,
    /// An injected hit its node's recipe does not play, and why.
    Unplayable(Cannot),
    /// An injected velocity that is not finite in 0..=1.
    Velocity,
    /// An injected value for a port the kind lacks, of another scope or unit, or out of range.
    Port,
    /// A configuration with no channels or more than 256, an empty ring, a zero
    /// rate, or a size past `TABLE_LIMIT`.
    Config,
    /// A plan whose tables would exceed `TABLE_LIMIT`, or could not be reserved.
    Capacity,
    /// A song that reads a live word the engine does not have (`Config::live`).
    Live,
}

/// An event the host did not send, handed back with why.
pub struct Bounced<K: Kind> {
    pub why: Refusal,
    pub ev: Ev<K>,
}

impl<K: Kind> std::fmt::Debug for Bounced<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bounced")
            .field("why", &self.why)
            .field("ev", &self.ev)
            .finish()
    }
}

/// A typed event for one node, delivered on the next quantum's first frame.
#[derive(Debug)]
pub struct Ev<K: Kind>(What<K>);

#[derive(Debug)]
enum What<K: Kind> {
    On {
        hit: K::Hit,
        velocity: f32,
    },
    Off(Occurrence),
    Set {
        occ: Occurrence,
        port: u16,
        unit: &'static str,
        value: f32,
    },
}

impl<K: Kind> Ev<K> {
    pub fn on(hit: K::Hit, velocity: f32) -> Ev<K> {
        Ev(What::On { hit, velocity })
    }

    pub fn off(occ: Occurrence) -> Ev<K> {
        Ev(What::Off(occ))
    }

    /// A value for occurrence `occ` on a note-scope port.
    pub fn set<U: Unit>(occ: Occurrence, port: Port<K, U>, value: f32) -> Ev<K> {
        Ev(What::Set {
            occ,
            port: port.index(),
            unit: U::NAME,
            value,
        })
    }
}

/// An injected strike: its hit, and which onset edges of its node the hit
/// passes in each graph that may be in force when it lands (by graph id), as
/// the host found them when it took the event in. The engine only looks the
/// mask up: no filter runs on the audio thread. It goes back to the host
/// whole, in the garbage slot the strike reserved.
pub(crate) struct Strike {
    pub hit: Box<dyn Any + Send + Sync>,
    pub masks: Vec<(u64, u64)>,
}

impl Strike {
    /// The onset edges the hit passes in graph `id` (none for a graph the host
    /// did not know when it took the event in).
    pub fn mask(&self, id: u64) -> u64 {
        self.masks.iter().find(|m| m.0 == id).map_or(0, |m| m.1)
    }
}

pub(crate) enum Inj {
    On {
        occ: Occurrence,
        strike: Strike,
        velocity: f32,
    },
    Off(Occurrence),
    Set {
        occ: Occurrence,
        port: u16,
        value: f32,
    },
}

pub(crate) struct Injected {
    pub node: NodeId,
    /// The kind the handle was typed with: the engine delivers only to a node of that kind.
    pub kind: TypeId,
    pub ev: Inj,
}

/// One control word: written through the host, read by the engine once a quantum.
#[derive(Debug, Default)]
pub struct LiveWord(AtomicU32);

impl LiveWord {
    pub fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed);
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// What the engine reports after each quantum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Readout {
    pub frame: u64,
    pub song_frame: u64,
    pub quanta: u64,
    pub plans: u64,
    /// Bits from [`fault`](crate::mixer::fault).
    pub faults: u64,
    /// Injected commands that reached no sounding note.
    pub stale: u64,
    /// Injected notes refused for want of room, or sent to a node of another kind.
    pub refused: u64,
    pub steals: u64,
    pub sounding: u64,
    /// Nodes fading out, and drivers fading out (edges and ports' bound sources).
    pub fading: u64,
    pub fades: u64,
    /// Garbage items sent back.
    pub retired: u64,
    /// A check over every other number, written with them.
    pub check: u64,
}

const WORDS: usize = 13;

/// Mixes the numbers of a page into its check word.
fn mix(w: &[u64]) -> u64 {
    w.iter().fold(0x9e37_79b9_7f4a_7c15, |h, &x| {
        (h ^ x).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(29)
    })
}

impl Readout {
    fn numbers(&self) -> [u64; WORDS - 1] {
        let r = self;
        [
            r.frame,
            r.song_frame,
            r.quanta,
            r.plans,
            r.faults,
            r.stale,
            r.refused,
            r.steals,
            r.sounding,
            r.fading,
            r.fades,
            r.retired,
        ]
    }

    fn words(&self) -> [u64; WORDS] {
        let n = self.numbers();
        let mut w = [0; WORDS];
        for (a, b) in w.iter_mut().zip(n.iter().chain([&mix(&n)])) {
            *a = *b;
        }
        w
    }

    fn from_words(w: [u64; WORDS]) -> Readout {
        let [
            frame,
            song_frame,
            quanta,
            plans,
            faults,
            stale,
            refused,
            steals,
            sounding,
            fading,
            fades,
            retired,
            check,
        ] = w;
        Readout {
            frame,
            song_frame,
            quanta,
            plans,
            faults,
            stale,
            refused,
            steals,
            sounding,
            fading,
            fades,
            retired,
            check,
        }
    }

    /// The page is whole: its check matches its numbers, and its frame its quanta.
    pub fn coherent(&self) -> bool {
        self.check == mix(&self.numbers()) && self.frame == self.quanta.wrapping_mul(Q as u64)
    }
}

/// A sequence-locked page of atomic words: the writer never waits, and a
/// reader gets `None` rather than a torn page.
#[derive(Debug, Default)]
pub(crate) struct Page {
    seq: AtomicU64,
    words: [AtomicU64; WORDS],
}

impl Page {
    pub fn write(&self, r: &Readout) {
        let s = self.seq.load(Ordering::Relaxed);
        self.seq.store(s.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        for (a, v) in self.words.iter().zip(r.words()) {
            a.store(v, Ordering::Relaxed);
        }
        self.seq.store(s.wrapping_add(2), Ordering::Release);
    }

    fn read(&self) -> Option<Readout> {
        let s = self.seq.load(Ordering::Acquire);
        // Odd: being written. Zero: no quantum has been rendered yet.
        if s % 2 == 1 || s == 0 {
            return None;
        }
        let mut w = [0u64; WORDS];
        for (v, a) in w.iter_mut().zip(&self.words) {
            *v = a.load(Ordering::Relaxed);
        }
        fence(Ordering::Acquire);
        (self.seq.load(Ordering::Relaxed) == s).then(|| Readout::from_words(w))
    }
}

/// A handle any thread may hold to read the engine's page.
#[derive(Debug, Clone)]
pub struct Reader(Arc<Page>);

impl Reader {
    pub fn read(&self) -> Option<Readout> {
        self.0.read()
    }
}

pub(crate) struct EngineIo {
    pub plans: Consumer<crate::mixer::plan::Plan>,
    pub garbage: Producer<Garbage>,
    pub inject: Consumer<Injected>,
    pub pushed: Arc<AtomicU64>,
    pub live: Arc<[LiveWord]>,
    pub page: Arc<Page>,
}

/// A count as a `usize`, failing closed: one too large for it is `usize::MAX`,
/// which no credit or table admits.
fn at_most(x: u64) -> usize {
    usize::try_from(x).unwrap_or(usize::MAX)
}

/// What one plan sent can leave in the engine's tables, and its graph.
#[derive(Clone)]
struct Sent {
    /// Its graph: an injected note's onset filters are run against the graph
    /// of every plan sent and not settled, one of which is in force when it lands.
    graph: Arc<Graph>,
    /// Notes it can carry into the next landing: its held peak and one quantum's starts and ends.
    carry: usize,
    /// Nodes and drivers that start fading when it lands.
    removed: usize,
    faded: usize,
}

/// The fades one plan's landing starts: the edges between kept nodes that its
/// own order lets sound (each wants its source rendered before its
/// destination by a later plan landing while it sounds), and the bindings
/// ports fade out from (the plan before it's).
///
/// The wanted orders depend on landing frames alone, never on when a page
/// was read: a later plan wants these edges while it lands before `at +
/// FADE`. The entry itself (for the bindings, which only ever keep a fade
/// whole) stays until a coherent page proves its fades over and no later plan
/// can land inside that window.
struct Started {
    /// The plan whose landing starts them, and the frame it lands on.
    number: u64,
    at: u64,
    edges: Vec<(NodeId, NodeId)>,
    binds: Arc<[Vec<Binding>]>,
    /// The frame of the first coherent page that showed it landed: it landed
    /// at or before, so its fades are over by `FADE` frames after.
    seen: Option<u64>,
}

impl Started {
    /// Whether its fades may still sound for a landing at `at`.
    fn in_window(&self, at: u64) -> bool {
        at < self.at.saturating_add(u64::from(FADE))
    }
}

/// The garbage ring as the host sees it: `free + reserved + in_ring == capacity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Credit {
    pub capacity: usize,
    pub free: usize,
    pub reserved: usize,
    pub in_ring: usize,
}

/// The non-audio side of one engine.
pub struct Host {
    cfg: Config,
    plans: Producer<crate::mixer::plan::Plan>,
    garbage: Consumer<Garbage>,
    inject: Producer<Injected>,
    pushed: Arc<AtomicU64>,
    reserved: u64,
    last: Option<Last>,
    /// What each plan sent and not yet settled can leave in the engine's
    /// tables: the plan in force (as the readout last said) and every one
    /// after it. `sent[0]` is plan number `base`.
    sent: VecDeque<Sent>,
    base: u64,
    /// The last coherent page: every size is reckoned from it, so a page
    /// missed (being written) never makes the host forget what is alive.
    seen: Option<Readout>,
    /// Fades that may still sound.
    started: VecDeque<Started>,
    /// Pretend every page is being written (to test a missed page).
    #[cfg(test)]
    miss: bool,
    /// Size every fade table at zero (to test a fade a full table cannot take).
    #[cfg(test)]
    squeeze: bool,
    /// The most note-scope ports of any node of any plan sent.
    ports: usize,
    live: Arc<[LiveWord]>,
    page: Arc<Page>,
    next_occ: u64,
}

impl Host {
    /// A host and its engine. A configuration with no channels, no room in a
    /// ring, more than 256 channels, or any size past `TABLE_LIMIT` is refused.
    pub fn new(cfg: &Config) -> Result<(Host, Engine), Refusal> {
        let sizes = [cfg.plans, cfg.garbage, cfg.inject, cfg.injected, cfg.live];
        let rings = [cfg.plans, cfg.garbage, cfg.inject];
        let legal = cfg.rate > 0
            && (1..=256).contains(&cfg.channels)
            && rings.iter().all(|&r| r > 0)
            && sizes.iter().all(|&s| s <= TABLE_LIMIT);
        if !legal {
            return Err(Refusal::Config);
        }
        let cfg = *cfg;
        let (ptx, prx) = RingBuffer::new(cfg.plans);
        let (gtx, grx) = RingBuffer::new(cfg.garbage);
        let (itx, irx) = RingBuffer::new(cfg.inject);
        let pushed = Arc::new(AtomicU64::new(0));
        let live: Arc<[LiveWord]> = (0..cfg.live).map(|_| LiveWord::default()).collect();
        let page = Arc::new(Page::default());
        let io = EngineIo {
            plans: prx,
            garbage: gtx,
            inject: irx,
            pushed: pushed.clone(),
            live: live.clone(),
            page: page.clone(),
        };
        let engine = Engine::new(io, &cfg);
        let host = Host {
            cfg,
            plans: ptx,
            garbage: grx,
            inject: itx,
            pushed,
            reserved: 0,
            last: None,
            sent: VecDeque::new(),
            base: 0,
            seen: None,
            started: VecDeque::new(),
            #[cfg(test)]
            miss: false,
            #[cfg(test)]
            squeeze: false,
            ports: 0,
            live,
            page,
            next_occ: 1 << 63,
        };
        Ok((host, engine))
    }

    /// Free returned garbage here, off the audio thread. Returns how many items.
    pub fn drain(&mut self) -> usize {
        let mut n = 0;
        while let Ok(g) = self.garbage.pop() {
            g.free();
            n += 1;
        }
        n
    }

    pub fn credit(&self) -> Credit {
        // The push count first: every push it counts is already in the ring.
        let pushed = self.pushed.load(Ordering::Acquire);
        let in_ring = self.garbage.slots();
        let reserved = at_most(self.reserved.saturating_sub(pushed));
        Credit {
            capacity: self.cfg.garbage,
            free: self
                .cfg
                .garbage
                .saturating_sub(in_ring.saturating_add(reserved)),
            reserved,
            in_ring,
        }
    }

    /// Land `song` at engine frame `at`, continuing from the last plan: the song
    /// frame there is the last plan's (its loop folded in), and what sounds and
    /// still belongs to the new song keeps sounding.
    pub fn continue_at(&mut self, song: &Song, at: EngineFrame) -> Result<(), Refusal> {
        let last = self.last.as_ref().ok_or(Refusal::NoPlan)?;
        if at.0 < last.transport.at {
            return Err(Refusal::Backwards);
        }
        if at.0 >= HORIZON {
            return Err(Refusal::Horizon);
        }
        let from = last.transport.song_frame(at.0);
        self.send(song, at.0, from, false)
    }

    /// Land `song` at engine frame `at` with the song at frame `to`: nothing
    /// continues, kept nodes are reset and fades are dropped. The first plan is a seek.
    pub fn seek_at(&mut self, song: &Song, at: EngineFrame, to: SongFrame) -> Result<(), Refusal> {
        if self.last.as_ref().is_some_and(|l| at.0 < l.transport.at) {
            return Err(Refusal::Backwards);
        }
        self.send(song, at.0, to.0, true)
    }

    fn send(&mut self, song: &Song, at: u64, from: u64, seek: bool) -> Result<(), Refusal> {
        if at >= HORIZON || from >= HORIZON {
            return Err(Refusal::Horizon);
        }
        if song.rate() != self.cfg.rate {
            return Err(Refusal::Rate);
        }
        if song.channels() > self.cfg.channels {
            return Err(Refusal::Channels);
        }
        if song.caps().live > self.cfg.live {
            return Err(Refusal::Live);
        }
        self.drain();
        // One keep decision: it sets the credit reserved, the boxes and edge
        // states built, the next table and the room for fades.
        let keep = decide(song, self.last.as_ref())?;
        let sizes = self.sizes(song, &keep)?;
        if self.credit().free < keep.retire {
            return Err(Refusal::Backpressure);
        }
        let transport = Transport {
            at,
            from,
            looped: song.looped(),
        };
        let number = self.base + self.sent.len() as u64;
        let (retire, removed, faded) = (keep.retire, keep.removed, keep.faded);
        let edges = keep.fading.clone();
        // The edges whose fades may still sound at `at` (a seek cuts every fade).
        let inflight = if seek { Vec::new() } else { self.wanted(at) };
        // The bindings a port may fade out from: the last plan's, and those
        // of fades still in flight (a seek cuts every fade).
        let mut olds = room(self.started.len().saturating_add(1))?;
        if let Some(l) = self.last.as_ref().filter(|_| !seek) {
            olds.push((number.saturating_sub(1), l.binds.clone()));
            for s in &self.started {
                olds.push((s.number.saturating_sub(1), s.binds.clone()));
            }
        }
        let Ok(chunk) = self.plans.write_chunk_uninit(1) else {
            return Err(Refusal::Backpressure);
        };
        let making = Making {
            number,
            transport,
            seek,
            last: self.last.as_ref(),
            sizes,
            inflight: &inflight,
            olds,
        };
        let made = make(song, making, keep)?;
        chunk.fill_from_iter(std::iter::once(made.plan));
        // An in-flight edge this plan's order cuts sounds no more: it wants nothing.
        let mut cut = made.inflight_cut.iter();
        for s in self.started.iter_mut().filter(|s| s.in_window(at)) {
            s.edges.retain(|_| cut.next() != Some(&true));
        }
        let caps = song.caps();
        let binds = match self.last.take() {
            Some(l) => l.binds,
            None => song.binds().clone(),
        };
        if seek {
            self.started.clear();
        }
        if !seek && (faded > 0 || removed > 0) {
            // Only the edges this plan's own order lets sound.
            let mut forward = made.forward.iter();
            let edges = edges
                .into_iter()
                .filter(|_| forward.next() == Some(&true))
                .collect();
            self.started.push_back(Started {
                number,
                at,
                edges,
                binds,
                seen: None,
            });
        }
        self.last = Some(Last {
            transport,
            table: made.table,
            graph: song.graph().clone(),
            lanes: song.lanes().clone(),
            binds: song.binds().clone(),
        });
        self.reserved += retire as u64;
        self.sent.push_back(Sent {
            graph: song.graph().clone(),
            carry: caps.held.saturating_add(caps.window),
            removed,
            faded,
        });
        self.ports = self.ports.max(caps.note_ports);
        Ok(())
    }

    /// Take in a coherent page if there is one, and forget only what it
    /// proves over: plans before the one in force, and fades that ended.
    /// Every size is reckoned from the last coherent page (none before the
    /// first quantum: then nothing has landed and nothing sounds).
    fn settle(&mut self) -> Option<Readout> {
        let page = self.page.read().filter(Readout::coherent);
        #[cfg(test)]
        let page = page.filter(|_| !self.miss);
        if let Some(r) = page {
            self.seen = Some(r);
            while self.base + 1 < r.plans && self.sent.pop_front().is_some() {
                self.base += 1;
            }
            for s in self.started.iter_mut() {
                if s.seen.is_none() && s.number < r.plans {
                    s.seen = Some(r.frame);
                }
            }
            // Kept while a page has not proved its fades over, or while a
            // later plan could still land inside its window.
            let last_at = self.last.as_ref().map_or(0, |l| l.transport.at);
            self.started.retain(|s| {
                let over = s
                    .seen
                    .is_some_and(|f| r.frame >= f.saturating_add(u64::from(FADE)));
                !over || last_at < s.at.saturating_add(u64::from(FADE))
            });
        }
        self.seen
    }

    /// The fading edges a plan landing at `at` would want rendered source first.
    /// The fading edges a plan landing at `at` wants rendered source first:
    /// those started by a landing less than `FADE` frames before it.
    pub(crate) fn wanted(&self, at: u64) -> Vec<(NodeId, NodeId)> {
        self.started
            .iter()
            .filter(|s| s.in_window(at))
            .flat_map(|s| s.edges.iter().copied())
            .collect()
    }

    /// Make every page look like one being written, or stop.
    #[cfg(test)]
    pub(crate) fn miss_reads(&mut self, on: bool) {
        self.miss = on;
    }

    /// Size the fade tables of the next plans at zero, or stop.
    #[cfg(test)]
    pub(crate) fn squeeze_fades(&mut self, on: bool) {
        self.squeeze = on;
    }

    /// The `carry` a transition sizes for now (to test that it shrinks).
    #[cfg(test)]
    pub(crate) fn carry(&mut self) -> usize {
        let held = self.settle().map_or(0, |r| at_most(r.sounding));
        let cohorts = self
            .sent
            .iter()
            .map(|s| s.carry)
            .fold(0, usize::saturating_add);
        held.saturating_add(cohorts)
    }

    /// Table sizes for the transition to a plan of `song`, so no landing drops
    /// a note's `Off`, its bookkeeping, or a fade. At the landing, the table
    /// holds the notes carried over: those the last coherent page showed
    /// held (whatever plan struck them: a note held past a loop's turn can
    /// outlive the loop), plus what the plan in force then and every plan
    /// sent after it can strike since, added (each its held peak plus one
    /// quantum's starts and ends: a cohort one plan holds past a turn can
    /// still be held when the next adds its own). Then the new plan's strikes (its held peak and
    /// one quantum's starts), and the injected notes: at most `injected` held,
    /// and as many again released in this quantum and kept until its slice has
    /// read their values. Events in one slice: an `Off` for every row, the
    /// strikes, the cursor's starts and ends, each start's onsets, one
    /// quantum's injected commands and their onsets. Values: one per row per
    /// note-scope port. Fading nodes and drivers: what the last coherent page
    /// showed fading, plus what every plan not landed by then and this one
    /// start fading. A size past `TABLE_LIMIT` is refused.
    fn sizes(&mut self, song: &Song, keep: &Decision) -> Result<Sizes, Refusal> {
        let caps = song.caps();
        let seen = self.settle();
        let (held, fading_now, fades_now, landed) = match seen {
            Some(r) => (
                at_most(r.sounding),
                at_most(r.fading),
                at_most(r.fades),
                r.plans,
            ),
            None => (0, 0, 0, 0),
        };
        let sum = |parts: &[usize]| {
            let s = parts.iter().try_fold(0usize, |a, &b| a.checked_add(b));
            s.filter(|&s| s <= TABLE_LIMIT).ok_or(Refusal::Capacity)
        };
        // Every plan since the page can add a cohort that is still held when
        // this one lands (a note held past a turn outlives its plan): they add.
        let cohorts = self
            .sent
            .iter()
            .try_fold(0usize, |a, s| a.checked_add(s.carry))
            .ok_or(Refusal::Capacity)?;
        // The plans not yet landed by the page: those numbered `landed` and after.
        let skip = at_most(landed.saturating_sub(self.base));
        let unlanded = || self.sent.iter().skip(skip);
        let removed = unlanded()
            .try_fold(0usize, |a, s| a.checked_add(s.removed))
            .ok_or(Refusal::Capacity)?;
        let faded = unlanded()
            .try_fold(0usize, |a, s| a.checked_add(s.faded))
            .ok_or(Refusal::Capacity)?;
        let injected = self.cfg.injected.checked_mul(2).ok_or(Refusal::Capacity)?;
        let sounding = sum(&[held, cohorts, caps.held, caps.window, injected])?;
        let window = caps.window.checked_mul(2).ok_or(Refusal::Capacity)?;
        let onsets = caps
            .window
            .checked_add(self.cfg.inject)
            .and_then(|n| n.checked_mul(caps.fanout))
            .ok_or(Refusal::Capacity)?;
        let events = sum(&[sounding, caps.held, window, onsets, self.cfg.inject])?;
        let ports = self.ports.max(caps.note_ports).max(1);
        let sets = sounding.checked_mul(ports).filter(|&s| s <= TABLE_LIMIT);
        let fades = sum(&[fades_now, faded, keep.faded])?;
        #[cfg(test)]
        let fades = if self.squeeze { 0 } else { fades };
        Ok(Sizes {
            sounding,
            events,
            sets: sets.ok_or(Refusal::Capacity)?,
            fading: sum(&[fading_now, removed, keep.removed])?,
            fades,
        })
    }

    /// Send a typed event; an `On` reserves a garbage slot for its hit and
    /// names its occurrence. An `On`'s onset filters run here, on this thread,
    /// once for each graph sent and not settled (the one in force when it
    /// lands is among them); the engine only looks the result up, so no
    /// filter runs in `step`. An event not sent comes back with why
    /// ([`Bounced`]).
    pub fn inject<K: Kind>(
        &mut self,
        node: NodeRef<K>,
        ev: Ev<K>,
    ) -> Result<Occurrence, Bounced<K>> {
        self.drain();
        let why = match &ev.0 {
            What::On { hit, velocity } => {
                if let Some(why) = self.refuses::<K>(node.id(), hit) {
                    Some(Refusal::Unplayable(why))
                } else if !(0.0..=1.0).contains(velocity) {
                    Some(Refusal::Velocity)
                } else if self.credit().free == 0 {
                    Some(Refusal::Backpressure)
                } else {
                    None
                }
            }
            What::Off(_) => None,
            What::Set {
                port, unit, value, ..
            } => {
                let spec = K::PORTS.get(usize::from(*port));
                let fits = spec.is_some_and(|s| {
                    s.scope == Scope::Note && s.unit == *unit && *value >= s.lo && *value <= s.hi
                });
                (!fits).then_some(Refusal::Port)
            }
        };
        if let Some(why) = why {
            return Err(Bounced { why, ev });
        }
        // A strike's onset filters run here, on this thread, never in `step`.
        let masks = match &ev.0 {
            What::On { hit, .. } => match self.masks(node.id(), hit) {
                Ok(m) => m,
                Err(why) => return Err(Bounced { why, ev }),
            },
            _ => Vec::new(),
        };
        let Ok(chunk) = self.inject.write_chunk_uninit(1) else {
            return Err(Bounced {
                why: Refusal::Backpressure,
                ev,
            });
        };
        let (occ, inj) = match ev.0 {
            What::On { hit, velocity } => {
                let occ = Occurrence(self.next_occ);
                self.reserved += 1;
                self.next_occ += 1;
                let strike = Strike {
                    hit: Box::new(hit),
                    masks,
                };
                (
                    occ,
                    Inj::On {
                        occ,
                        strike,
                        velocity,
                    },
                )
            }
            What::Off(occ) => (occ, Inj::Off(occ)),
            What::Set {
                occ, port, value, ..
            } => (occ, Inj::Set { occ, port, value }),
        };
        let sent = Injected {
            node: node.id(),
            kind: TypeId::of::<K>(),
            ev: inj,
        };
        chunk.fill_from_iter(std::iter::once(sent));
        Ok(occ)
    }

    /// Which onset edges of `node` the hit passes, in every graph sent and not
    /// settled (the one in force when the event lands is among them).
    /// Why `hit` is not played by `node`: not a hit of its kind, or one its
    /// recipe refuses in a graph sent and not settled (as `build` refuses it).
    fn refuses<K: Kind>(&self, node: NodeId, hit: &K::Hit) -> Option<Cannot> {
        if !K::playable(hit) {
            return Some(Cannot::Range);
        }
        self.sent.iter().find_map(|s| {
            let nodes = &s.graph.nodes;
            let k = nodes.binary_search_by_key(&node, |n| n.id).ok()?;
            let recipe = nodes.get(k)?.ident.recipe.as_ref().downcast_ref::<K>()?;
            recipe.plays(hit).err()
        })
    }

    fn masks(&self, node: NodeId, hit: &dyn Any) -> Result<Vec<(u64, u64)>, Refusal> {
        let mut masks = room(self.sent.len())?;
        for s in &self.sent {
            let g = &s.graph;
            if masks.iter().any(|m: &(u64, u64)| m.0 == g.id) {
                continue;
            }
            let mut mask = 0u64;
            if let Ok(k) = g.nodes.binary_search_by_key(&node, |n| n.id)
                && let Some(edges) = g.onsets.get(k)
            {
                for (i, o) in edges.iter().enumerate().take(64) {
                    if (o.pred)(hit) {
                        mask |= 1 << i;
                    }
                }
            }
            masks.push((g.id, mask));
        }
        Ok(masks)
    }

    pub fn live(&self, word: usize) -> Option<&LiveWord> {
        self.live.get(word)
    }

    /// Every live word, to be written from another thread (one that renders
    /// the engine, setting a word a quantum at a time).
    pub fn words(&self) -> Arc<[LiveWord]> {
        self.live.clone()
    }

    pub fn read(&self) -> Option<Readout> {
        self.page.read()
    }

    pub fn reader(&self) -> Reader {
        Reader(self.page.clone())
    }
}
