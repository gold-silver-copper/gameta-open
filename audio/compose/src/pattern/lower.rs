//! The one lowering: a written score made into a mixed `synth::song::Song`. It
//! wires and validates what the score declares (instruments, notes, strips,
//! buses, pumps, rides, the desk) and decides nothing musical; it takes no
//! genre and cannot tell which wrote the score.

use crate::pattern::form::{Line, Placed, Points};
use crate::pattern::score::{
    Bpm, BusDecl, Chain, Chart, Dubbed, Edit, Fit, Fretted, Glide, Mark, Meet, Out, Part, Play,
    Score, Stretch, Strip, Take, Turned, Voice, Voiced,
};
use crate::pattern::time::{Q, Refused, refuse};
use dsp::lowend::Cure;
use std::any::Any;
use std::sync::Arc;
use synth::fx::desk::{Bus as Send, Desk, Pump as DeskPump, Strip as DeskStrip};
use synth::fx::{Both, Compressor, Crush, Gate, HighPass, LowPass, Room, StereoDrive, Utility};
use synth::instruments::node::guitar::{self, Guitar, Pick};
use synth::instruments::node::kit::{self, Drum, Kit, Stroke};
use synth::instruments::node::pad::{self, Pad, Swell};
use synth::instruments::node::wobble::{Wobble, Wub};
use synth::instruments::node::{Gabber, KitAir};
use synth::song::{
    Beat, Curve, Edge, Kind, Lfo, Map, NodeRef, Note, NoteId, Pair, Ratio, Song, SongBuilder,
    SongFrame, Source, Tempo, TempoMap, Unit, Wave,
};
use synth::tape::take::{Bends, Dir, Motion, Speed};
use synth::tape::{
    Brake, Capture, Captured, Cloud, Material, Phrase, Reach, Recording, Reel, Strokes, Tap,
    TapeBeat, TapeError,
};

synth::fx::effect!(
    /// Where a kick and a sub meet: the kick on its left, the sub on its
    /// right, a cure between them ([`dsp::lowend::LowEnd`]).
    pub LowEnd = dsp::lowend::LowEnd, Mix, dsp::lowend::LowEnd::new;
    CURE: Ratio, CROSSOVER: Hz, ATTACK: Seconds, RELEASE: Seconds, DEPTH: Db
);

/// The two low ends of a meeting: one for each side of the sub (a sub may
/// be wide), the kick into both.
type Lows = [NodeRef<synth::fx::Fx<LowEnd>>; 2];

/// A met part's sound through the meeting's low ends (made with the first
/// of the two parts), and on at the meeting's lift: the kick (mono) from
/// the first, the sub's sides from one each. Each enters by one wire a
/// side, so neither is doubled.
fn met(s: &mut SongBuilder, lows: &mut Option<Lows>, m: &Meet, sound: Pair, kick: bool) -> Pair {
    let [a, b] = *lows.get_or_insert_with(|| {
        [(); 2].map(|()| {
            let low = s.add(LowEnd::new());
            s.bind(low, LowEnd::CURE, Curve::constant(m.cure.value()));
            low
        })
    });
    let from = s.add(Utility::new());
    s.wire(sound, from.pair());
    let to = s.add(Utility::new());
    if m.lift != 0.0 {
        s.bind(to, Utility::GAIN, Curve::constant(m.lift));
    }
    if kick {
        s.audio(from, 0, a, 0);
        s.audio(from, 0, b, 0);
        s.audio(a, 0, to, 0);
        s.audio(a, 0, to, 1);
    } else {
        s.audio(from, 0, a, 1);
        s.audio(from, 1, b, 1);
        s.audio(a, 1, to, 0);
        s.audio(b, 1, to, 1);
    }
    to.pair()
}

/// The rate songs are made at.
pub const RATE: u32 = dsp::SR as u32;

/// A 512th of a beat: the least step a curve takes.
const TICK: Beat = Beat::parts::<512>(1);

/// Bars to beats (four a bar), exactly.
pub fn beat(t: Q) -> Result<Beat, Refused> {
    let b = t.times(4)?;
    let den = u32::try_from(b.den()).map_err(|_| Refused(format!("a time too fine: {b:?}")))?;
    Beat::ratio(b.num(), den).map_err(|e| Refused(format!("{e:?}")))
}

fn map(bpm: Bpm) -> Result<TempoMap, Refused> {
    let tempo = Tempo::hold(bpm.milli()).map_err(|e| Refused(format!("{e:?}")))?;
    TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, tempo)])
        .map_err(|e| Refused(format!("{e:?}")))
}

/// A line as a curve (none for no points). A line is built forward, so
/// its points are in order; one that is not is refused, never moved.
fn curve<U: Unit>(line: &Line) -> Result<Option<Curve<U>>, Refused> {
    let mut out: Vec<(Beat, f32)> = Vec::new();
    for (t, v) in line.points() {
        let b = beat(*t)?;
        if out.last().is_some_and(|(last, _)| b <= *last) {
            return refuse(format!("a line's point at {t:?} not after the one before"));
        }
        out.push((b, *v));
    }
    Ok((!out.is_empty()).then(|| Curve::new(out)))
}

/// Two lines on top of each other, at most 1 (a depth of no points is 1).
fn both(depth: &Line, open: &Line) -> Result<Line, Refused> {
    let at = |line: &Line, t: Q, none: f32| -> f32 {
        let pts = line.points();
        let k = pts.partition_point(|p| p.0 <= t);
        match (k.checked_sub(1).and_then(|k| pts.get(k)), pts.get(k)) {
            (Some(a), Some(b)) => {
                let along = (t.to_f64() - a.0.to_f64()) / (b.0.to_f64() - a.0.to_f64());
                a.1 + (b.1 - a.1) * along as f32
            }
            (Some(p), None) | (None, Some(p)) => p.1,
            (None, None) => none,
        }
    };
    let mut times: Vec<Q> = (depth.points().iter().chain(open.points()))
        .map(|p| p.0)
        .collect();
    times.sort();
    times.dedup();
    let mut out = Line::new();
    for t in times {
        out.to(t, (at(depth, t, 1.0) + at(open, t, 0.0)).min(1.0))?;
    }
    Ok(out)
}

/// What a player turns, on the node it is turned on: what moves is driven by
/// its line; what is read where a note is struck goes to each note ([`struck`]).
pub(crate) fn turn<K: Kind>(
    s: &mut SongBuilder,
    node: NodeRef<K>,
    turned: &[Turned],
) -> Result<(), Refused> {
    for t in turned {
        let mut line = Vec::new();
        for (at, v) in t.line.points() {
            line.push((beat(*at)?, *v));
        }
        if !s.turn(node, t.word, line) {
            return refuse(format!("`{}` cannot be turned on this", t.word));
        }
    }
    Ok(())
}

/// Of each note, when the one began that it is slurred from: one written so,
/// by itself, from one by itself that lasts to it, where a page says how long
/// the way is (`slide`). Else none: it is picked.
fn slurs(notes: &[Placed<Fretted>], turned: &[Turned]) -> Result<Vec<Option<Q>>, Refused> {
    let Some(slide) = turned.iter().find(|t| t.word == "slide") else {
        return Ok(vec![None; notes.len()]);
    };
    let alone = |at: Q| notes.iter().filter(|n| n.at == at).count() == 1;
    let mut out = Vec::new();
    for n in notes {
        let said = slide.at(n.at.plus(Q::ratio::<1, 1024>())?).is_some_and(|s| s >= 0.0);
        let mut from = None;
        if n.v.joined && said && alone(n.at) {
            for b in notes.iter().filter(|b| b.at < n.at && alone(b.at)) {
                let gap = n.at.to_f64() - b.at.plus(b.len)?.to_f64();
                if gap.abs() < 1.0 / 64.0 {
                    from = Some(b.at);
                }
            }
        }
        out.push(from);
    }
    Ok(out)
}

/// A note with what is turned as it is struck. (Read a hair into it: a hand
/// early on the beat has turned it already.)
fn struck<K: Kind>(
    mut note: Note<K>,
    at: Q,
    len: Q,
    turned: &[Turned],
) -> Result<Note<K>, Refused> {
    if turned.is_empty() {
        return Ok(note);
    }
    let into = at.plus(len.over(Q::bars(2))?.min(Q::ratio::<1, 48>()))?;
    for t in turned {
        if let Some(x) = t.at(into) {
            note = note.turn(t.word, x);
        }
    }
    Ok(note)
}

/// A gate's thresholds held from each time, a tick's edge between (a later
/// value at the same time replaces the earlier; a step to the value held is
/// none).
fn steps<U: Unit>(p: &Points) -> Result<Option<Curve<U>>, Refused> {
    let mut out: Vec<(Beat, f32)> = Vec::new();
    for (t, v) in p {
        let b = beat(*t)?;
        if out.last().is_some_and(|(at, _)| *at > b) {
            return refuse(format!("a step at {t:?} before the one before"));
        }
        if out.last().is_some_and(|(at, _)| *at == b) {
            out.pop();
        }
        if out
            .last()
            .is_some_and(|(_, last)| last.to_bits() == v.to_bits())
        {
            continue;
        }
        out.push((b, *v));
    }
    Ok((!out.is_empty()).then(|| Curve::steps(Edge::After(TICK), out)))
}

/// A note's glide as a curve over its length `len`, at the glide's exact
/// fractions of it.
fn glide(g: Glide, len: Beat) -> Result<Curve<synth::song::Semitones>, Refused> {
    let at = |x: Q| -> Result<Beat, Refused> {
        let den =
            u32::try_from(x.den()).map_err(|_| Refused(format!("a glide too fine: {x:?}")))?;
        let b = Beat::ratio(x.num(), den).map_err(|e| Refused(format!("{e:?}")))?;
        b.checked_mul(len).map_err(|e| Refused(format!("{e:?}")))
    };
    Ok(Curve::new([
        (at(g.start())?, g.from()),
        (at(g.end())?, g.to()),
    ]))
}

/// Built buses: where driven and clean inputs go in.
struct Built {
    driven: NodeRef<synth::fx::Fx<Utility>>,
    clean: NodeRef<synth::fx::Fx<Utility>>,
}

fn strip(
    s: &mut SongBuilder,
    desk: &Desk,
    sound: Pair,
    st: &Strip,
    score: &Score,
    kits: &[Option<NodeRef<Kit>>],
) -> Result<(), Refused> {
    let sound = match curve(&st.highpass)? {
        Some(c) => {
            let f = s.add(HighPass::new());
            s.bind(f, HighPass::CUTOFF, c);
            s.chain(sound, f)
        }
        None => sound,
    };
    let sound = match curve(&st.lowpass)? {
        Some(c) => {
            let f = s.add(LowPass::new());
            s.bind(f, LowPass::CUTOFF, c);
            s.chain(sound, f)
        }
        None => sound,
    };
    let sound = match st.gain.as_deref().map(curve).transpose()?.flatten() {
        Some(c) => {
            let g = s.add(Utility::new());
            s.bind(g, Utility::GAIN, c);
            s.chain(sound, g)
        }
        None => sound,
    };
    let sound = crushed(s, sound, st.crush.as_deref())?;
    let sound = match st.mics.as_deref() {
        Some(&[room_db, tail, top, press]) => {
            let press_node = s.add(Compressor::new());
            s.bind(
                press_node,
                Compressor::THRESHOLD,
                Curve::constant(-12.0 - 16.0 * press),
            );
            s.bind(
                press_node,
                Compressor::RATIO,
                Curve::constant(2.5 + 5.0 * press),
            );
            s.bind(press_node, Compressor::ATTACK, Curve::constant(0.004));
            s.bind(press_node, Compressor::RELEASE, Curve::constant(0.08));
            s.bind(press_node, Compressor::MAKEUP, Curve::constant(2.5 * press));
            let send = s.add(synth::fx::Send::new());
            s.bind(send, synth::fx::Send::GAIN, Curve::constant(room_db));
            let room = s.add(Room::new());
            s.bind(room, Room::DECAY, Curve::constant(tail));
            s.bind(
                room,
                Room::SIZE,
                Curve::constant(0.25 + 0.35 * tail.min(2.0)),
            );
            s.bind(room, Room::DAMP, Curve::constant(0.4));
            s.bind(room, Room::LOW_CUT, Curve::constant(250.0));
            s.wire(sound, press_node.pair());
            let sent = s.chain(sound, send);
            let wet = s.chain(sent, room);
            s.wire(wet, press_node.pair());
            let tone = s.add(LowPass::new());
            s.bind(tone, LowPass::CUTOFF, Curve::constant(top));
            s.chain(press_node.pair(), tone)
        }
        None => sound,
    };
    let mut made: DeskStrip = match st.pump {
        Some(p) => {
            let Some(Some(k)) = kits.get(score.kit_index(p.by)?).copied() else {
                return refuse("a pump by a part that is not a kit");
            };
            let pump = DeskPump {
                depth: p.depth,
                release: p.release,
                ..kit::kick_pump(k)
            };
            desk.pumped(s, sound, st.track, pump)
        }
        None => desk.track(s, sound, st.track),
    };
    if let Some(c) = curve(&st.fader)? {
        if !st.silent.is_empty() {
            return refuse("a strip silent in places and its fader ridden");
        }
        s.unbind(made.fader(), Utility::GAIN);
        s.bind(made.fader(), Utility::GAIN, c);
    }
    silence(s, &made, st)?;
    ride(s, desk, &mut made, &st.rides)
}

/// How long a strip's fader takes to close before a silent span, and to
/// open after it: a click-safe edge (a 512th of a bar).
const CLOSE: Q = Q::ratio::<1, 512>();

/// A strip's fader closed over its silent spans: at its level, ramped to
/// -96 dB ending on each span's start, open again ramping from its end.
fn silence(s: &mut SongBuilder, made: &DeskStrip, st: &Strip) -> Result<(), Refused> {
    if st.silent.is_empty() {
        return Ok(());
    }
    let level = st.track.level;
    let mut p = Line::new();
    for span in &st.silent {
        let from = span.from().minus(CLOSE)?.max(Q::ZERO);
        // (Spans that overlap, touch or come out of order are refused by
        // the line. One from the song's first instant starts closed.)
        if span.from() > Q::ZERO {
            p.to(from, level)?;
        }
        p.to(span.from(), -96.0)?;
        p.to(span.to(), -96.0)?;
        p.to(span.to().plus(CLOSE)?, level)?;
    }
    let Some(c) = curve(&p)? else {
        return Ok(());
    };
    s.unbind(made.fader(), Utility::GAIN);
    s.bind(made.fader(), Utility::GAIN, c);
    Ok(())
}

fn ride(
    s: &mut SongBuilder,
    desk: &Desk,
    made: &mut DeskStrip,
    rides: &[(Send, Line)],
) -> Result<(), Refused> {
    for (bus, p) in rides {
        if let Some(c) = curve(p)? {
            desk.ride_send(s, made, *bus, c)
                .map_err(|e| Refused(e.to_string()))?;
        }
    }
    Ok(())
}

/// Where the players of a score's strips stand, in the score's order (its
/// buses, then its parts), each place once: the stage's inputs.
fn places(score: &Score) -> Vec<[f32; 3]> {
    let of = |o: &Out| match o {
        Out::Strip(st) => st.track.place,
        Out::Bus { .. } => None,
    };
    let buses = score.buses().iter().map(|(_, b)| b.strip.track.place);
    let parts = score.parts().iter().flat_map(|(_, p)| match p {
        Part::Guitars(g) => vec![of(&g.out)],
        Part::Voiced { out, .. } | Part::Tape { out, .. } => vec![of(out)],
        Part::Wobble(w) => vec![of(&w.out)],
        Part::Pads(p) => vec![of(&p.out)],
        Part::Kit(k) => {
            let g = &k.groups;
            [&g.kick, &g.snare, &g.hats, &g.toms, &g.cymbals, &g.hands]
                .map(|st| st.track.place)
                .to_vec()
        }
    });
    let mut all: Vec<[f32; 3]> = Vec::new();
    for at in buses.chain(parts).flatten() {
        if !all.contains(&at) {
            all.push(at);
        }
    }
    all
}

/// Where a part's sound goes.
fn out(
    s: &mut SongBuilder,
    desk: &Desk,
    sound: Pair,
    o: &Out,
    built: &[Built],
    score: &Score,
    kits: &[Option<NodeRef<Kit>>],
) -> Result<(), Refused> {
    match o {
        Out::Strip(st) => strip(s, desk, sound, st, score, kits),
        Out::Bus { bus, gain, driven } => {
            let Some(b) = built.get(score.bus_index(*bus)?) else {
                return refuse("a part into a bus that is not there");
            };
            let level = s.add(Utility::new());
            s.bind(level, Utility::GAIN, Curve::constant(*gain));
            let into = s.chain(sound, level);
            let to = if *driven { b.driven } else { b.clean };
            s.wire(into, to.pair());
            Ok(())
        }
    }
}

/// The scopes a lowering names its nodes by: the desk's, the buses' from
/// [`BUSES`], the kits' own nodes from [`KITS`], the parts' from [`PARTS`]
/// (each by its place among them).
const DESK: u32 = 1;
const BUSES: u32 = 16;
const KITS: u32 = 256;
const PARTS: u32 = 512;

/// The scope of the `k`th of a kind from `base`, or refused past the
/// scopes a builder has.
fn scope(base: u32, k: usize) -> Result<u32, Refused> {
    u32::try_from(k)
        .ok()
        .and_then(|k| base.checked_add(k))
        .filter(|n| *n < synth::song::SCOPES && (base == PARTS || *n < base * 2))
        .ok_or_else(|| Refused(format!("more parts or buses than a song names ({k})")))
}

/// A stable voice pool lets the game music door preserve voices across
/// compatible plans, even when the number of overlapping notes changes.
const VOICES: u32 = 64;

/// A score as a mixed song.
pub fn lower(score: &Score) -> Result<Song, Refused> {
    lower_seen(score, None, &mut Tapes::default()).map(|(song, _)| song)
}

/// What a lowering shows of a tape part: its place among the score's parts,
/// its captured reel, and the slices of its grid (reel frames from, to, and
/// what was struck there).
pub struct Seen {
    pub part: usize,
    pub reel: Arc<Reel>,
    pub slices: Vec<(u64, u64, Option<Mark>)>,
}

/// Recent tape recordings, reused when another song uses the same take.
#[derive(Default)]
pub struct Tapes {
    kept: Vec<(Take, Arc<Captured>)>,
    /// Seconds a frame took the last score that was recorded here.
    pace: Option<f64>,
}

/// The most takes [`Tapes`] keeps.
const KEPT: usize = 6;

impl Tapes {
    fn find(&self, take: &Take) -> Option<&Arc<Captured>> {
        self.kept.iter().find(|(t, _)| t == take).map(|(_, c)| c)
    }

    fn remember(&mut self, take: Take, captured: Arc<Captured>) {
        if self.find(&take).is_none() {
            if self.kept.len() >= KEPT {
                self.kept.remove(0);
            }
            self.kept.push((take, captured));
        }
    }

    /// The recordings needed by one score, in the order it plays them, a
    /// source before its copy. A take copied onto several reels is captured
    /// once, including its tail.
    pub fn prepare(&self, score: &Score) -> Result<Recordings, Refused> {
        let mut played: Vec<(Q, &Take)> = Vec::new();
        for (_, part) in score.parts() {
            let tape = match part {
                Part::Tape { tape, .. } => Some(&**tape),
                Part::Voiced { voice, .. } => {
                    voice.any().downcast_ref::<Dubbed>().map(|dub| &dub.tape)
                }
                _ => None,
            };
            if let Some(tape) = tape {
                let first = tape.phrases.iter().map(|c| c.at).min();
                played.push((first.unwrap_or(Q::ZERO), &tape.take));
            }
        }
        played.sort_by_key(|(at, _)| *at);
        let clock = map(score.chart.bpm)?;
        let mut batch = Recordings {
            known: self.pace,
            ..Recordings::default()
        };
        for (at, take) in played {
            let due = clock
                .frame(beat(at)?)
                .map_err(|e| Refused(format!("{e:?}")))?;
            batch.need(self, take, due.0)?;
        }
        Ok(batch)
    }
}

/// A take still to be recorded.
struct Todo {
    take: Take,
    /// What it will be: a song can be built with it now.
    awaited: Arc<Captured>,
    /// The song frame it is first played at.
    due: u64,
}

/// Private to one score until [`Recordings::keep`]. Drop this to cancel,
/// even in the middle of a take. No change to the shared cache on cancellation.
#[derive(Default)]
pub struct Recordings {
    todo: Vec<Todo>,
    recording: Option<Recording>,
    done: Tapes,
    /// When the first of them was begun, and the frames recorded since.
    begun: Option<web_time::Instant>,
    recorded: u64,
    /// The pace of the score before it (seconds a frame).
    known: Option<f64>,
}

/// Whether takes of `todo` (frames to record, the song frame each is due at;
/// recorded in this order) are all there in time if the song starts now, at
/// `pace` seconds a recorded frame: [`MARGIN`] times over, and [`SPARE`]
/// seconds to spare.
fn in_time(todo: impl Iterator<Item = (u64, u64)>, pace: f64) -> bool {
    let mut work = 0;
    for (frames, due) in todo {
        work += frames;
        if work as f64 * pace * MARGIN + SPARE > due as f64 / f64::from(RATE) {
            return false;
        }
    }
    true
}

const MARGIN: f64 = 2.0;
const SPARE: f64 = 1.0;
/// Frames to have recorded before the pace says anything.
const TELLING: u64 = RATE as u64;

impl Recordings {
    fn need(&mut self, cached: &Tapes, take: &Take, due: u64) -> Result<(), Refused> {
        if self.done.find(take).is_some() || self.todo.iter().any(|t| t.take == *take) {
            return Ok(());
        }
        if let Some(hit) = cached.find(take) {
            self.done.kept.push((take.clone(), hit.clone()));
            return Ok(());
        }
        for player in &take.players {
            if let Some(dub) = player.any().downcast_ref::<Dubbed>() {
                self.need(cached, &dub.tape.take, due)?;
            }
        }
        let awaited = synth::tape::awaited(&map(take.bpm)?, whole(take, Tap::Master)?);
        self.todo.push(Todo {
            take: take.clone(),
            awaited: Arc::new(awaited.map_err(taped)?),
            due,
        });
        Ok(())
    }

    /// The song frame the first take still missing is due at (none: all are
    /// there).
    pub fn due(&self) -> Option<u64> {
        self.todo.first().map(|t| t.due)
    }

    /// Seconds a frame takes to record, this machine doing all else it does:
    /// as these did, or, before enough of them is done, those before.
    fn pace(&self) -> Option<f64> {
        let begun = self.begun.filter(|_| self.recorded >= TELLING);
        let pace = begun.map(|b| b.elapsed().as_secs_f64() / self.recorded as f64);
        pace.or(self.known)
    }

    /// Whether a song may start now, the rest recorded while it plays.
    pub fn may_start(&self) -> bool {
        match self.pace() {
            Some(pace) => self.starts_at(pace),
            None => self.todo.is_empty(),
        }
    }

    /// The frames of each take still missing, and the song frame it is due at.
    #[cfg(test)]
    pub(crate) fn missing(&self) -> Vec<(u64, u64)> {
        let each = self.todo.iter();
        each.map(|t| (t.awaited.reel().frames(), t.due)).collect()
    }

    /// The seconds of recording at `pace` before the song may start.
    #[cfg(test)]
    pub(crate) fn wait(&self, pace: f64) -> f64 {
        let takes = self.missing();
        let mut rest = takes.as_slice();
        let mut waited = 0.0;
        while !in_time(rest.iter().copied(), pace) {
            let Some(((frames, _), after)) = rest.split_first() else {
                break;
            };
            waited += *frames as f64 * pace;
            rest = after;
        }
        waited
    }

    /// Whether a play has read a take before it was there.
    #[cfg(test)]
    pub(crate) fn missed(&self) -> bool {
        let (done, todo) = (self.done.kept.iter(), self.todo.iter());
        done.map(|(_, c)| c)
            .chain(todo.map(|t| &t.awaited))
            .any(|c| c.reel().missed())
    }

    pub(crate) fn starts_at(&self, pace: f64) -> bool {
        in_time(
            (self.todo.iter()).map(|t| (t.awaited.reel().frames(), t.due)),
            pace,
        )
    }

    /// One slice of one take. True when all the reels are ready.
    pub fn advance(&mut self) -> Result<bool, Refused> {
        let Some(next) = self.todo.first() else {
            return Ok(true);
        };
        self.begun.get_or_insert_with(web_time::Instant::now);
        let mut recording = match self.recording.take() {
            Some(r) => r,
            None => begin(&next.take, &self.done)?.onto((*next.awaited).clone()),
        };
        if recording.advance() {
            recording.finish().map_err(taped)?;
            let next = self.todo.remove(0);
            self.recorded += next.awaited.reel().frames();
            self.done.kept.push((next.take, next.awaited));
        } else {
            self.recording = Some(recording);
        }
        Ok(self.todo.is_empty())
    }

    /// Record while the caller still wants the score. Independent takes
    /// can use one helper if the process has a spare core; a dub must wait
    /// for all its sources. A browser advances only in single slices.
    pub fn record_while(&mut self, active: impl Fn() -> bool + Sync) -> Result<bool, Refused> {
        self.record(active, false)
    }

    /// As [`Recordings::record_while`], but true as soon as the song
    /// [may start](Recordings::may_start).
    pub fn start_while(&mut self, active: impl Fn() -> bool + Sync) -> Result<bool, Refused> {
        self.record(active, true)
    }

    fn record(&mut self, active: impl Fn() -> bool + Sync, early: bool) -> Result<bool, Refused> {
        while active() {
            if early && self.may_start() {
                return Ok(true);
            }
            #[cfg(not(target_family = "wasm"))]
            if self.recording.is_none() && self.todo.len() > 1 {
                let budget = work::Budget::process();
                if budget.turns() > 1 && self.pair(&budget, &active)? {
                    continue;
                }
            }
            if self.advance()? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    #[cfg(not(target_family = "wasm"))]
    fn pair(
        &mut self,
        budget: &work::Budget,
        active: &(impl Fn() -> bool + Sync),
    ) -> Result<bool, Refused> {
        let done = &self.done;
        let independent = |take: &Take| {
            take.players.iter().all(|voice| {
                voice
                    .any()
                    .downcast_ref::<Dubbed>()
                    .is_none_or(|dub| done.find(&dub.tape.take).is_some())
            })
        };
        let pair: Vec<_> = self
            .todo
            .iter()
            .enumerate()
            .filter(|(_, t)| independent(&t.take))
            .take(2)
            .collect();
        if pair.len() < 2 {
            return Ok(false);
        }
        self.begun.get_or_insert_with(web_time::Instant::now);
        let made = work::par_map(&pair, budget, |&(index, next)| {
            let mut recording = begin(&next.take, done)?.onto((*next.awaited).clone());
            while !recording.advance() {
                if !active() {
                    return Ok(None);
                }
            }
            recording.finish().map(|_| Some(index)).map_err(taped)
        });
        // Remove later indices first. Even if the writer was cancelled,
        // only whole recordings ever enter this score's table.
        for result in made.into_iter().rev() {
            if let Some(i) = result.map_err(|_| Refused("recording worker stopped".into()))?? {
                let next = self.todo.remove(i);
                self.recorded += next.awaited.reel().frames();
                self.done.kept.push((next.take, next.awaited));
            }
        }
        Ok(true)
    }

    /// Lower the score with its reels, those still to come included: it may be
    /// played once [`Recordings::may_start`], and while the rest is recorded.
    pub fn lower(
        &self,
        score: &Score,
        tap: Option<PartTap<'_>>,
    ) -> Result<(Song, Vec<Seen>), Refused> {
        let awaited = self
            .todo
            .iter()
            .map(|t| (t.take.clone(), t.awaited.clone()));
        let mut all = Tapes {
            kept: self.done.kept.iter().cloned().chain(awaited).collect(),
            pace: None,
        };
        lower_parts(score, tap, &mut all, None)
    }

    /// Keep its takes for the songs after it: at most the last [`KEPT`],
    /// however many this score needed. Refused while some are missing.
    pub fn keep(self, tapes: &mut Tapes) -> Result<(), Refused> {
        if !self.todo.is_empty() {
            return refuse("unfinished recording");
        }
        tapes.pace = self.pace().or(tapes.pace);
        for (take, reel) in self.done.kept {
            tapes.remember(take, reel);
        }
        Ok(())
    }
}

/// Live level words reserved for the game-music door's chair controls.
pub(crate) const LEVELS: usize = 16;

/// Lower a score, returning the captured tapes needed for visualization.
pub fn lower_seen(
    score: &Score,
    tap: Option<PartTap<'_>>,
    tapes: &mut Tapes,
) -> Result<(Song, Vec<Seen>), Refused> {
    lower_parts(score, tap, tapes, None)
}

/// A score lowered whole with nothing recorded: every take is set up as it
/// would be, and an empty reel of its length stands in for it. The builder
/// sees each note and each knot of every line, to the last bar, for next to no
/// time; what comes out is not to be heard.
#[cfg(test)]
pub(crate) fn lower_unrecorded(score: &Score) -> Result<Song, Refused> {
    let batch = Tapes::default().prepare(score)?;
    let mut all = Tapes::default();
    for next in &batch.todo {
        staged(&next.take, &all)?;
        all.kept.push((next.take.clone(), next.awaited.clone()));
    }
    batch.lower(score, None).map(|(song, _)| song)
}

/// Games use per-part live words for their chair controls. A part of a
/// chair absent from the current game arrangement can be skipped entirely.
pub(crate) fn lower_for_door(
    score: &Score,
    silent: &[usize],
    tapes: &mut Tapes,
) -> Result<Song, Refused> {
    lower_parts(score, None, tapes, Some(silent)).map(|(song, _)| song)
}

/// The score carries a patch, not a name. Restore the catalogue's
/// restrike for an exact match; a custom patch keeps independent voices.
fn played_pad(setting: pad::Setting) -> Pad {
    pad::PRESETS
        .iter()
        .find(|p| p.pad == setting)
        .map_or_else(|| Pad::with(setting), |p| Pad::of(*p))
}

fn lower_parts(
    score: &Score,
    tap: Option<PartTap<'_>>,
    tapes: &mut Tapes,
    door_silence: Option<&[usize]>,
) -> Result<(Song, Vec<Seen>), Refused> {
    let mut seen = Vec::new();
    let chart: &Chart = &score.chart;
    let mut s = SongBuilder::new(map(chart.bpm)?);
    // (Every node and note is named by what it is: the desk's, a bus's, a
    // part's, by its place in the score, not by the order of the build.)
    s.scope(DESK);
    let d = &chart.desk;
    let mut desk = match d.stage {
        Some(staged) => {
            let places = places(score);
            Desk::staged(&mut s, d.space, d.master, staged, &places, d.room_low_cut)
        }
        None => Desk::with_master(&mut s, d.space, d.master),
    };
    if let Some(hz) = d.room_low_cut {
        s.bind(desk.room(), Room::LOW_CUT, Curve::constant(hz));
    }
    if let Some(c) = curve(&d.echo_return)? {
        desk.ride_return(&mut s, Send::Echo, c)
            .map_err(|e| Refused(e.to_string()))?;
    }
    if let Some(c) = curve(&d.room_return)? {
        desk.ride_return(&mut s, Send::Room, c)
            .map_err(|e| Refused(e.to_string()))?;
    }
    if let Some(c) = curve(&d.room_decay)? {
        desk.ride_decay(&mut s, c)
            .map_err(|e| Refused(e.to_string()))?;
    }
    if let Some(c) = curve(&d.level)? {
        s.bind(desk.bus(), Utility::GAIN, c);
    }

    // The kits first: what a strip may be pumped by.
    let mut kits: Vec<Option<NodeRef<Kit>>> = Vec::new();
    for (i, (_, p)) in score.parts().iter().enumerate() {
        s.scope(scope(KITS, i)?);
        kits.push(match p {
            Part::Kit(k) => Some(s.add(Kit::new(k.preset))),
            _ => None,
        });
    }
    // The buses: a driven and a clean input, a drive on the driven, a gate.
    let mut built = Vec::new();
    for (k, (_, b)) in score.buses().iter().enumerate() {
        s.scope(scope(BUSES, k)?);
        let BusDecl {
            drive,
            gate,
            strip: st,
        } = b;
        let driven = s.add(Utility::new());
        let clean = s.add(Utility::new());
        let sum = s.add(Utility::new());
        let through = match drive {
            Some(dr) => desk.drive_bus(&mut s, driven.pair(), *dr),
            None => driven.pair(),
        };
        s.wire(through, sum.pair());
        s.wire(clean.pair(), sum.pair());
        let sound = match steps(gate)? {
            Some(c) => {
                let g = s.add(Gate::new());
                s.bind(g, Gate::THRESHOLD, c);
                s.bind(g, Gate::HOLD, Curve::constant(0.0));
                s.chain(sum.pair(), g)
            }
            None => sum.pair(),
        };
        strip(&mut s, &desk, sound, st, score, &kits)?;
        built.push(Built { driven, clean });
    }

    // (Where a kick and a sub meet under a cure: none, and nothing is added.)
    let meeting = score.met().filter(|m| m.cure != Cure::Off);
    let mut lows: Option<Lows> = None;
    for (i, (_, p)) in score.parts().iter().enumerate() {
        s.scope(scope(PARTS, i)?);
        if door_silence.is_some_and(|parts| parts.contains(&i)) {
            continue;
        }
        let turned = score.turned(i);
        match p {
            Part::Kit(k) => {
                let Some(Some(node)) = kits.get(i).copied() else {
                    return refuse("a kit with no node");
                };
                turn(&mut s, node, &turned)?;
                let g = &k.groups;
                let track = |x: synth::instruments::storm::Group| {
                    use synth::instruments::storm::Group as KG;
                    match x {
                        KG::Kick => g.kick.track,
                        KG::Snare => g.snare.track,
                        KG::Hats => g.hats.track,
                        KG::Toms => g.toms.track,
                        KG::Cymbals => g.cymbals.track,
                        KG::Hands => g.hands.track,
                    }
                };
                // (A kit's level on its live word: each group's, together.)
                if let Some(word) = word(door_silence.is_some(), i) {
                    for port in Kit::LEVELS {
                        s.bind(node, port, Source::live(word, Map::onto(-60.0, 0.0)));
                    }
                }
                let mut strips = match part_kit_air(&mut s, node, k) {
                    Some(air) => {
                        let mut one = |group: synth::instruments::storm::Group| {
                            let o = KitAir::pair(group);
                            desk.track(&mut s, air.channels(o, o + 1), track(group))
                        };
                        kit::Strips {
                            kick: one(synth::instruments::storm::Group::Kick),
                            snare: one(synth::instruments::storm::Group::Snare),
                            hats: one(synth::instruments::storm::Group::Hats),
                            toms: one(synth::instruments::storm::Group::Toms),
                            cymbals: one(synth::instruments::storm::Group::Cymbals),
                            hands: one(synth::instruments::storm::Group::Hands),
                        }
                    }
                    None => kit::mixed(&desk, &mut s, node, track),
                };
                for (made, st) in [
                    (&mut strips.kick, &g.kick),
                    (&mut strips.snare, &g.snare),
                    (&mut strips.hats, &g.hats),
                    (&mut strips.toms, &g.toms),
                    (&mut strips.cymbals, &g.cymbals),
                    (&mut strips.hands, &g.hands),
                ] {
                    ride(&mut s, &desk, made, &st.rides)?;
                }
                for n in &k.notes {
                    let mut stroke = Stroke::of(n.v.drum).tuned(n.v.tune);
                    if let Some(r) = n.v.roll {
                        stroke = stroke.roll(r);
                    }
                    let note = Note::new(beat(n.at)?, beat(n.len)?, stroke);
                    let note = struck(note, n.at, n.len, &turned)?;
                    s.note(node, note.velocity(n.v.vel.get()));
                }
            }
            Part::Guitars(g) => {
                let sound = guitars(&mut s, (g.guitar, g.takes, 1.0), &g.notes, &turned)?;
                let sound = level(&mut s, sound, door_silence.is_some(), tap, i);
                out(&mut s, &desk, sound, &g.out, &built, score, &kits)?;
            }
            Part::Wobble(w) => {
                let node = s.add(Wobble::new(w.preset));
                turn(&mut s, node, &turned)?;
                for n in &w.notes {
                    let len = beat(n.len)?;
                    let mut note = Note::new(beat(n.at)?, len, Wub::at(n.v.pitch.get() as f32))
                        .velocity(n.v.vel.get());
                    if let Some(gl) = n.v.glide {
                        note = note.curve(Wobble::PITCH, glide(gl, len)?);
                    }
                    if n.v.gain != 0.0 {
                        note = note.curve(Wobble::GAIN, Curve::constant(n.v.gain));
                    }
                    note = struck(note, n.at, n.len, &turned)?;
                    s.note(node, note);
                }
                if let Some(m) = &w.mouth {
                    let periods: Result<Vec<(Beat, Beat)>, Refused> = m
                        .periods
                        .iter()
                        .map(|(t, p)| Ok((beat(*t)?, beat(*p)?)))
                        .collect();
                    let mut lfo = Lfo::new(Wave::Sine, periods?).phase(0.75).restart();
                    for t in &m.struck {
                        lfo = lfo.retrigger(beat(*t)?);
                    }
                    let depth = curve::<Ratio>(&m.depth)?
                        .map_or(Source::from(Curve::constant(1.0)), Source::from);
                    // (Held open besides, it hangs from how far it opens at
                    // most: from there down to shut the port has room, and
                    // for the two of them on top of each other it has none.)
                    let mouth = match curve::<Ratio>(&both(&m.depth, &m.open)?)? {
                        Some(top) if !m.open.points().is_empty() => {
                            Source::lfo(lfo, Map::onto(-1.0, 0.0)) * depth + Source::from(top)
                        }
                        _ => Source::lfo(lfo, Map::onto(0.0, 1.0)) * depth,
                    };
                    s.bind(node, Wobble::MOUTH, mouth);
                }
                if let Some(c) = curve(&w.fold)? {
                    s.bind(node, Wobble::FOLD, c);
                }
                if let Some(c) = curve(&w.throat)? {
                    s.bind(node, Wobble::THROAT, c);
                }
                if let Some(c) = curve(&w.drive)? {
                    s.bind(node, Wobble::DRIVE, c);
                }
                let sound = level(&mut s, node.pair(), door_silence.is_some(), tap, i);
                out(&mut s, &desk, sound, &w.out, &built, score, &kits)?;
            }
            Part::Voiced { voice, out: o } => {
                let sound = play_voice(&mut s, voice.as_ref(), tapes, &turned)?;
                let sound = level(&mut s, sound, door_silence.is_some(), tap, i);
                let sound = match &meeting {
                    Some(m) if m.kick == i || m.sub == i => {
                        met(&mut s, &mut lows, m, sound, m.kick == i)
                    }
                    _ => sound,
                };
                out(&mut s, &desk, sound, o, &built, score, &kits)?;
            }
            Part::Tape { tape: tp, out: o } => {
                if tapes.find(&tp.take).is_none() {
                    let taken = record(&tp.take)?;
                    tapes.remember(tp.take.clone(), Arc::new(taken));
                }
                let Some(taken) = tapes.find(&tp.take) else {
                    return refuse("a take kept and gone");
                };
                let bpm = chart.bpm.get();
                let (deck, slices) = spooled(&mut s, taken, tp, bpm)?;
                seen.push(Seen {
                    part: i,
                    reel: taken.reel().clone(),
                    slices,
                });
                let sound = level(&mut s, deck, door_silence.is_some(), tap, i);
                out(&mut s, &desk, sound, o, &built, score, &kits)?;
            }
            Part::Pads(p) => {
                let (node, chorus) = pad::ensembled(&mut s, played_pad(p.setting));
                s.voices(node, VOICES);
                turn(&mut s, node, &turned)?;
                let keys: Vec<(Q, u32)> = (p.notes.iter())
                    .map(|n| (n.at, n.v.pitch.get() as u32))
                    .collect();
                let ids = names(s.scoped(), &keys);
                for (k, n) in p.notes.iter().enumerate() {
                    let hit = Swell {
                        pitch: n.v.pitch.get() as f32,
                    };
                    let mut note =
                        Note::new(beat(n.at)?, beat(n.len)?, hit).velocity(n.v.vel.get());
                    note = struck(note, n.at, n.len, &turned)?;
                    if let Some(id) = ids.as_ref().and_then(|ids| ids.get(k)) {
                        note = note.id(*id);
                    }
                    s.note(node, note);
                }
                let sound = level(&mut s, chorus, door_silence.is_some(), tap, i);
                out(&mut s, &desk, sound, &p.out, &built, score, &kits)?;
            }
        }
    }
    let song = s.build().map_err(|e| Refused(format!("{e:?}")))?;
    Ok((song, seen))
}

/// A sound through a bit-crusher, its bits and its rate ridden, if it has one.
fn crushed(s: &mut SongBuilder, sound: Pair, how: Option<&(Line, Line)>) -> Result<Pair, Refused> {
    let Some((bits, rate)) = how else {
        return Ok(sound);
    };
    let c = s.add(Both::<Crush>::new());
    if let Some(b) = curve(bits)? {
        s.bind(c, Both::port(Crush::BITS), b);
    }
    if let Some(r) = curve(rate)? {
        s.bind(c, Both::port(Crush::RATE), r);
    }
    Ok(s.chain(sound, c))
}

/// A tape's slices, as [`Seen`] shows them.
type Slices = Vec<(u64, u64, Option<Mark>)>;

/// A tape on a deck of its own, its phrases written into a song at `bpm`:
/// the deck's sound, and the slices of its grid.
fn spooled(
    s: &mut SongBuilder,
    taken: &Captured,
    tp: &crate::pattern::score::Tape,
    bpm: f64,
) -> Result<(Pair, Slices), Refused> {
    let marks = (tp.take.marks.iter())
        .map(|(q, m)| Ok((TapeBeat::new(beat(*q)?), *m)))
        .collect::<Result<Vec<_>, Refused>>()?;
    let mut m = Material::captured(s, taken, marks).map_err(taped)?;
    let grid = m.grid(TapeBeat::new(beat(tp.grid)?)).map_err(taped)?;
    let slices = (grid.iter())
        .map(|g| (g.span.from().0, g.span.to().0, g.label))
        .collect();
    // (Each phrase's notes named from its bar: a phrase two songs
    // write alike keeps its names whatever comes before it, 256
    // a bar from the second (the recording's are first); where
    // a phrase is off the bar, two share one, or the tape runs
    // past 4094 bars, all are numbered in order.)
    let bars: Option<Vec<u32>> = (tp.phrases.iter())
        .map(|c| {
            let b = c.at.floor();
            (Q::bars(b) == c.at && (0..4094).contains(&b)).then_some(b as u32)
        })
        .collect();
    // (Two phrases on one bar would share their names.)
    let bars = bars.filter(|b| {
        let mut each = b.clone();
        each.sort_unstable();
        each.dedup();
        each.len() == b.len()
    });
    for (k, c) in tp.phrases.iter().enumerate() {
        if let Some(b) = bars.as_ref().and_then(|b| b.get(k)) {
            s.notes_from((1 + b) << 8);
        }
        let ground = (c.ground.iter())
            .map(|i| {
                grid.get(*i)
                    .cloned()
                    .ok_or_else(|| Refused(format!("no slice {i} on the take's grid")))
            })
            .collect::<Result<Vec<_>, Refused>>()?;
        let mut p = m.straight(&ground, Reach::Span).map_err(taped)?;
        for play in &c.plays {
            p = cut(p, play).map_err(taped)?;
            if let Some(x) = &play.reads {
                p = read(p, play.step, x, &m)?;
            }
        }
        // (Fitted in grains: every play but a stop, whose pitch
        // falls with the tape, sounds the fit's semitones over
        // the take at the song's tempo.)
        if let Fit::Hybrid { semis } = tp.fit {
            // (Short aligned grains, 35 ms, four over each
            // other and sprayed by 4 ms: two of 30 ms buzzed at
            // their 67 Hz rate. Short, so a cut after a play in
            // grains is not filled by its last ones. Struck: a
            // grain comes in under its window, and the drum at
            // a slice's head, 26 ms of swell in its place, was
            // never heard; the first grain of a stroke is open.)
            let cloud = Cloud::new(0.035, 4.0 / 0.035, 0.004, semis, true)
                .map_err(taped)?
                .struck();
            let mut fit = Vec::new();
            for play in m.cuts(&p) {
                let (at, _, cut) = play.map_err(taped)?;
                if cut.motion() == Motion::Tape && cut.speed() == Speed::Steady {
                    fit.push(at);
                }
            }
            for at in fit {
                p = p.grains(at, cloud).map_err(taped)?;
            }
        }
        if tp.inside {
            // (Reel frames a step of the phrase crosses at the
            // take's own speed, and the share of a step the
            // next play takes to take the gain: a millisecond.)
            let crossed = m.frame(TapeBeat::new(beat(c.step)?)).map_err(taped)?.0;
            let step = beat(c.step)?;
            let handed = 0.001 * bpm / 60.0 / step.to_f64().max(1e-9);
            let how = (crossed as f64, step, handed);
            p = inside(p, (c, tp.phrases.get(k + 1)), &m, how)?;
        }
        m.write(s, beat(c.at)?, beat(c.step)?, &p).map_err(taped)?;
    }
    Ok((m.deck().pair(), slices))
}

/// A cut tape in the song it is copied from: its take recorded first.
pub(crate) fn dubbed(
    s: &mut SongBuilder,
    d: &crate::pattern::score::Dubbed,
) -> Result<Pair, Refused> {
    let taken = record(&d.tape.take)?;
    copy(s, d, &taken)
}

fn play_voice(
    s: &mut SongBuilder,
    voice: &dyn Voice,
    tapes: &Tapes,
    turned: &[Turned],
) -> Result<Pair, Refused> {
    if let Some(dub) = voice.any().downcast_ref::<Dubbed>()
        && let Some(taken) = tapes.find(&dub.tape.take)
    {
        return copy(s, dub, taken);
    }
    voice.sound_turned(s, turned)
}

fn copy(s: &mut SongBuilder, d: &Dubbed, taken: &Captured) -> Result<Pair, Refused> {
    let (sound, _) = spooled(s, taken, &d.tape, d.bpm.get())?;
    crushed(s, sound, d.crush.as_deref())
}

/// Part `k`'s live word, if `live` and it has one.
fn word(live: bool, k: usize) -> Option<u16> {
    u16::try_from(k)
        .ok()
        .filter(|w| live && usize::from(*w) < LEVELS)
}

/// What a caller may put on each part's sound, after its level (a meter,
/// a scope): given the builder, the sound and the part's place in the
/// score, the sound to go on with. Genre-blind: it sees no part's kind.
pub type PartTap<'a> = &'a dyn Fn(&mut SongBuilder, Pair, usize) -> Pair;

/// Part `k`'s sound at its live word's level, if `live` and it has one,
/// then through `tap` if one is given.
fn level(s: &mut SongBuilder, sound: Pair, live: bool, tap: Option<PartTap<'_>>, k: usize) -> Pair {
    let levelled = levelled(s, sound, live, k);
    match tap {
        Some(t) => t(s, levelled, k),
        None => levelled,
    }
}

fn levelled(s: &mut SongBuilder, sound: Pair, live: bool, k: usize) -> Pair {
    let Some(word) = word(live, k) else {
        return sound;
    };
    let gain = s.add(Utility::new());
    s.bind(
        gain,
        Utility::GAIN,
        Source::live(word, Map::onto(-90.0, 0.0)),
    );
    s.chain(sound, gain)
}

/// Each note's name, where the builder is in a scope (its continuation
/// identity across songs: a note two songs write alike keeps its name
/// whatever either writes before it): its place on a grid of 512ths of a
/// bar and its rank among the notes that start there (by `keys`, then as
/// written). None, and the part numbered in order as before, where a note
/// is off that grid, more than eight start together, or the part runs past
/// 256 bars.
fn names(scope: Option<u32>, keys: &[(Q, u32)]) -> Option<Vec<NoteId>> {
    let scope = scope?;
    let mut places = Vec::with_capacity(keys.len());
    for (at, _) in keys {
        let x = at.times(512).ok()?;
        let n = x.floor();
        if x != Q::bars(n) || !(0..1 << 17).contains(&n) {
            return None;
        }
        places.push(n as u32);
    }
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by_key(|k| (places.get(*k).copied(), keys.get(*k).map(|x| x.1), *k));
    let mut out = vec![NoteId(0); keys.len()];
    let mut rank = (u32::MAX, 0u32);
    for k in order {
        let place = places.get(k).copied()?;
        rank = if rank.0 == place {
            (place, rank.1 + 1)
        } else {
            (place, 0)
        };
        if rank.1 >= 8 {
            return None;
        }
        *out.get_mut(k)? = NoteId((scope << 20) | (place << 3) | rank.1);
    }
    Some(out)
}

/// A voiced part's node and notes in a song; its sound, every output pair
/// of the node summed (a mono node's one output on both sides).
pub(crate) fn voiced<K: Kind + Clone>(
    s: &mut SongBuilder,
    v: &Voiced<K>,
    turned: &[Turned],
) -> Result<Pair, Refused>
where
    K::Hit: Clone,
{
    voiced_node(s, v, turned).map(|(_, pair)| pair)
}

/// A gabber cut within a few milliseconds of each note's end (its `CUT` at
/// 1): a barrage a row of kicks, not a buzz (s5/instruments.md 0b2fdd1e0).
pub(crate) fn cut_kick(
    s: &mut SongBuilder,
    v: &Voiced<Gabber>,
    turned: &[Turned],
) -> Result<Pair, Refused> {
    let (node, pair) = voiced_node(s, v, turned)?;
    s.bind(node, Gabber::CUT, Curve::constant(1.0));
    Ok(pair)
}

/// A voiced part's node and its sound.
fn voiced_node<K: Kind + Clone>(
    s: &mut SongBuilder,
    v: &Voiced<K>,
    turned: &[Turned],
) -> Result<(NodeRef<K>, Pair), Refused>
where
    K::Hit: Clone,
{
    let outs = v.recipe.shape().audio_out;
    let node = s.add(v.recipe.clone());
    s.voices(node, VOICES);
    turn(s, node, turned)?;
    for (port, level) in &v.levels {
        s.bind(node, *port, Curve::constant(*level));
    }
    let keys: Vec<(Q, u32)> = v.notes.iter().map(|n| (n.at, 0)).collect();
    let ids = names(s.scoped(), &keys);
    for (k, n) in v.notes.iter().enumerate() {
        let len = beat(n.len)?;
        let mut note = Note::new(beat(n.at)?, len, n.v.hit.clone()).velocity(n.v.vel.get());
        if let Some(g) = n.v.glide {
            let Some(port) = v.pitch else {
                return refuse("a glide on a voice with no pitch port");
            };
            note = note.curve(port, glide(g, len)?);
        }
        note = struck(note, n.at, n.len, turned)?;
        if let Some(id) = ids.as_ref().and_then(|ids| ids.get(k)) {
            note = note.id(*id);
        }
        s.note(node, note);
    }
    match outs {
        0 => refuse("a voice with no sound"),
        1 => Ok((node, node.channels(0, 0))),
        2 => Ok((node, node.pair())),
        _ => {
            let sum = s.add(Utility::new());
            // (An acoustic kit is heard through its air: what its pieces
            // do to each other, before they are summed.)
            match kit_air(s, node, v) {
                Some(air) => {
                    for o in (0..outs - 1).step_by(2) {
                        s.wire(air.channels(o, o + 1), sum.pair());
                    }
                }
                None => {
                    for o in (0..outs - 1).step_by(2) {
                        s.wire(node.channels(o, o + 1), sum.pair());
                    }
                }
            }
            Ok((node, sum.pair()))
        }
    }
}

/// The air a kit part stands in ([`KitAir`]), added around it where the kit is
/// acoustic (`air.shares()`): each head tuned to the strokes written for it.
/// None for a drum machine, whose circuits share nothing.
fn part_kit_air(
    s: &mut SongBuilder,
    node: NodeRef<Kit>,
    k: &crate::pattern::score::Kit,
) -> Option<NodeRef<KitAir>> {
    let recipe = Kit::new(k.preset);
    let mut air = KitAir::of(&recipe);
    if !air.shares() {
        return None;
    }
    let ratio = |st: f32| {
        if st.is_finite() {
            2f32.powf(st.clamp(-24.0, 24.0) / 12.0)
        } else {
            1.0
        }
    };
    let tune_of = |pred: fn(Drum) -> bool| -> f32 {
        k.notes
            .iter()
            .find(|n| pred(n.v.drum))
            .map_or(0.0, |n| n.v.tune)
    };
    air.tuning.kick *= ratio(tune_of(|d| d == Drum::Kick));
    air.tuning.snare *= ratio(tune_of(|d| matches!(d, Drum::Snare | Drum::Ghost)));
    for (hz, drum) in air
        .tuning
        .toms
        .iter_mut()
        .zip([Drum::HighTom, Drum::MidTom, Drum::FloorTom])
    {
        let st = k
            .notes
            .iter()
            .find(|n| n.v.drum == drum)
            .map_or(0.0, |n| n.v.tune);
        *hz *= ratio(st);
    }
    Some(KitAir::around(s, node, air))
}

/// The air a voiced kit stands in ([`KitAir`]), added around it: its heads
/// tuned as its strokes are (a take tunes every stroke alike: the first
/// stroke's tuning). None for a voice that is no kit, and none for a drum
/// machine, whose pieces share nothing: nothing is added to the song, and
/// it is wired as it ever was.
fn kit_air<K: Kind + Clone>(
    s: &mut SongBuilder,
    node: NodeRef<K>,
    v: &Voiced<K>,
) -> Option<NodeRef<KitAir>>
where
    K::Hit: Clone,
{
    let kit = (&v.recipe as &dyn Any).downcast_ref::<Kit>()?;
    let node = (&node as &dyn Any)
        .downcast_ref::<NodeRef<Kit>>()
        .copied()?;
    let tune = (v.notes.first())
        .and_then(|n| (&n.v.hit as &dyn Any).downcast_ref::<Stroke>())
        .map_or(0.0, |stroke| stroke.tune);
    let air = KitAir::of(kit).tuned(tune);
    air.shares().then(|| KitAir::around(s, node, air))
}

fn taped(e: TapeError) -> Refused {
    Refused(format!("tape: {e:?}"))
}

/// Why a take's build was refused, and whose it is: the first of its
/// players that is refused alone (its notes numbered from 1), and what it
/// plays.
fn blame(t: &Take, e: &impl std::fmt::Debug) -> String {
    for (i, p) in t.players.iter().enumerate() {
        let Ok(tempo) = map(t.bpm) else { continue };
        let mut s = SongBuilder::new(tempo);
        let sum = s.add(Utility::new());
        let Ok(sound) = p.sound(&mut s) else { continue };
        s.wire(sound, sum.pair());
        if let Err(own) = s.build() {
            return format!("a take's player {i}: {own:?} (in the take {e:?}): {p:?}");
        }
    }
    format!("a take: {e:?}")
}

/// A take as the song it is recorded from, and its sound there: its
/// players at its own tempo through its chain. Refused where a player
/// cannot play a note of it.
fn staged(t: &Take, tapes: &Tapes) -> Result<(Song, Pair), Refused> {
    let mut s = SongBuilder::new(map(t.bpm)?);
    let sum = s.add(Utility::new());
    for p in &t.players {
        let sound = play_voice(&mut s, p.as_ref(), tapes, &[])?;
        s.wire(sound, sum.pair());
    }
    let out = chain(&mut s, sum.pair(), &t.chain);
    let song = s.build().map_err(|e| Refused(blame(t, &e)))?;
    Ok((song, out))
}

/// Whether every take of a score can be played: each tape's take set up
/// as it is recorded, and not recorded (what refuses a take is in its
/// notes, not in its sound), so a law can ask it of many songs.
pub fn takes_play(score: &Score) -> Result<(), Refused> {
    for (_, p) in score.parts() {
        if let Part::Tape { tape, .. } = p {
            staged(&tape.take, &Tapes::default())?;
        }
    }
    Ok(())
}

/// A take recorded: its players at its own tempo through its chain, the
/// whole captured off the audio thread with its tail.
fn record(t: &Take) -> Result<Captured, Refused> {
    begin(t, &Tapes::default())?.finish().map_err(taped)
}

fn begin(t: &Take, tapes: &Tapes) -> Result<Recording, Refused> {
    let (song, out) = staged(t, tapes)?;
    Recording::new(&song, whole(t, Tap::Node(out))?).map_err(taped)
}

/// A take from its start through its tail.
fn whole(t: &Take, tap: Tap) -> Result<Capture, Refused> {
    Ok(Capture {
        from: Beat::ZERO,
        to: beat(t.length)?,
        tail: beat(t.tail)?,
        tap,
    })
}

/// The way to tape as a chain declares it: the take and a send of it into
/// a short room, both into the compressor; then the drive, then the
/// cassette on each side.
fn chain(s: &mut SongBuilder, take: Pair, c: &Chain) -> Pair {
    let press = s.add(Compressor::new());
    for (port, v) in [
        (Compressor::THRESHOLD, c.threshold),
        (Compressor::MAKEUP, c.makeup),
    ] {
        s.bind(press, port, Curve::constant(v));
    }
    s.bind(press, Compressor::RATIO, Curve::constant(c.ratio));
    s.bind(press, Compressor::ATTACK, Curve::constant(0.003));
    s.bind(press, Compressor::RELEASE, Curve::constant(0.08));
    let send = s.add(synth::fx::Send::new());
    s.bind(send, synth::fx::Send::GAIN, Curve::constant(c.room));
    let room = s.add(Room::new());
    s.bind(room, Room::DECAY, Curve::constant(c.decay));
    s.bind(room, Room::SIZE, Curve::constant(c.size));
    s.bind(room, Room::DAMP, Curve::constant(0.4));
    s.bind(room, Room::LOW_CUT, Curve::constant(250.0));
    s.wire(take, press.pair());
    let sent = s.chain(take, send);
    let wet = s.chain(sent, room);
    s.wire(wet, press.pair());
    let drive = s.add(StereoDrive::new());
    s.bind(drive, StereoDrive::DRIVE, Curve::constant(c.drive));
    let driven = s.chain(press.pair(), drive);
    let tone = s.add(LowPass::new());
    s.bind(tone, LowPass::CUTOFF, Curve::constant(c.tone));
    let toned = s.chain(driven, tone);
    let worn = s.add(Both::<synth::fx::Tape>::new());
    s.bind(
        worn,
        Both::port(synth::fx::Tape::AMOUNT),
        Curve::constant(c.wear),
    );
    s.chain(toned, worn)
}

/// A play of a phrase as it is written: held, then each edit in turn.
fn cut(p: Phrase<Mark>, play: &Play) -> Result<Phrase<Mark>, TapeError> {
    let at = play.step;
    let mut p = if play.steps > 1 {
        p.hold(at, play.steps)?
    } else {
        p
    };
    for e in &play.edits {
        p = match *e {
            Edit::Reverse => p.reverse(at)?,
            Edit::Pitch(x) => p.pitch(at, x)?,
            Edit::Strike { n, ratio, fall } => {
                let strokes = match ratio {
                    Some(r) => Strokes::drill(n, r)?,
                    None => Strokes::even(n)?,
                };
                p.strike(at, strokes, fall)?
            }
            Edit::Brake(power) => p.brake(at, Brake::new(power)?)?,
            Edit::Gate { cells, mask } => p.gate(at, synth::tape::Gate::cells(cells, mask)?)?,
            Edit::Rest => p.rest(at)?,
            Edit::Velocity(v) => p.velocity(at, v)?,
            Edit::Smear(cloud) => p.grains(at, cloud)?,
            Edit::Bend(bends) => p.bend(at, bends)?,
            Edit::Slide(slide) => p.glide(at, slide)?,
        };
    }
    Ok(p)
}

/// The play on `step` reading a stretch of its own.
fn read(
    p: Phrase<Mark>,
    step: u32,
    x: &Stretch,
    material: &Material<Mark>,
) -> Result<Phrase<Mark>, Refused> {
    let (from, to) = (TapeBeat::new(beat(x.from)?), TapeBeat::new(beat(x.to)?));
    let slice = material.slice(from, to).map_err(taped)?;
    let mut p = p.read(step, slice).map_err(taped)?;
    if let Some((from, to)) = x.part {
        p = p.part(step, from, to).map_err(taped)?;
    }
    if let Some(speed) = x.cross {
        let bends = Bends::new(&[(0.0, speed)]).map_err(taped)?;
        p = p.bend(step, bends).map_err(taped)?;
    }
    Ok(p)
}

/// What a play falls to where it must not sound (dB): the least a deck's
/// gain goes.
const SHUT: f32 = -60.0;

/// Every play of `p` kept inside its stretch. A play's head crosses
/// `crossed` reel frames a step (faster by its pitch where it plays as a
/// tape; a play in grains crosses at the take's speed whatever its pitch),
/// and its stretch is the slices of the ground it holds: where the stretch
/// is shorter than what the head would cross (a swung slice starts late
/// and ends on the next line; a play pitched up crosses faster), the head
/// would leave it before the note ends and sound the stroke that follows
/// on the reel. So such a play's own level falls shut just before its head
/// leaves (over a 32nd of a step at most), on each stroke that would, and
/// opens again for the next stroke. A braked head is slower: where the
/// play is one stroke, it is worked out where it really leaves.
///
/// And the join: a head that reaches its stretch's end as its note ends
/// reads on for the `handed` of a step the next play takes to take the
/// gain, and sounds the head of the next stroke on the reel through it.
/// Where the next play (of this phrase, or the first of `next`, the
/// phrase written after it) is that stroke, plain as this one, the two
/// are one wave; where it is not, a forward play's level falls shut on
/// its note's end.
fn inside(
    mut p: Phrase<Mark>,
    (c, next): (
        &crate::pattern::score::Cuts,
        Option<&crate::pattern::score::Cuts>,
    ),
    material: &Material<Mark>,
    (crossed, step, handed): (f64, Beat, f64),
) -> Result<Phrase<Mark>, Refused> {
    // (Whether the play on step `at` of `of` is the chop's own: nothing
    // done to it but its loudness.)
    let plain = |of: &crate::pattern::score::Cuts, at: u32| {
        (of.plays.iter())
            .filter(|pl| pl.step == at)
            .all(|pl| pl.reads.is_none() && pl.edits.iter().all(|e| matches!(e, Edit::Velocity(_))))
    };
    // (The slice of the take's grid the play after step `to` reads, where
    // it is plain.)
    let after = |to: u32| -> Option<usize> {
        if let Some(slice) = c.ground.get(to as usize) {
            return plain(c, to).then_some(*slice);
        }
        let nx = next?;
        let len = c.step.times(c.ground.len() as i64).ok()?;
        (c.at.plus(len).ok()? == nx.at && nx.step == c.step && plain(nx, 0))
            .then_some(*nx.ground.first()?)
    };
    // (A play's length in parts of 4096, and the strokes' starts read on
    // a gesture this long.)
    const PARTS: u32 = 4096;
    const GESTURE: u64 = 1 << 20;
    let parts = f64::from(PARTS);
    let mut gains = Vec::new();
    for play in material.cuts(&p) {
        let (at, steps, cut) = play.map_err(taped)?;
        if cut.mute() || crossed <= 0.0 {
            continue;
        }
        let strokes = cut.strokes();
        let stop = match cut.speed() {
            Speed::Brake(b) if strokes.count() == 1 => Some(f64::from(b.power())),
            _ => None,
        };
        let whole = crossed * f64::from(steps);
        let start = |k: u16| strokes.start(k, GESTURE) as f64 / GESTURE as f64;
        // In order, a place once: where two fall on one, the later says.
        let mut line = None;
        let mut point = |x, v| {
            let line = line.get_or_insert_with(|| vec![(0, 0.0)]);
            match line.last_mut() {
                Some(last) if last.0 >= x => last.1 = v,
                _ => line.push((x, v)),
            }
        };
        for k in 0..strokes.count() {
            let (a, b) = (start(k), start(k + 1));
            let up = if cut.motion() != Motion::Tape {
                0.0
            } else {
                f64::from(cut.pitch() + cut.fall() * f32::from(k))
            };
            // The share of the play the head takes to cross its stretch.
            let room = cut.span().frames() as f64 / (whole * (up / 12.0).exp2());
            // (A head moved by hand is given all the tape it goes over.)
            let by_hand = matches!(cut.speed(), Speed::Bend(_) | Speed::Glide(_))
                && cut.motion() == Motion::Tape;
            let leaves = match stop {
                _ if by_hand => 2.0,
                // (A part of a brake is given all the tape the whole would
                // cross.)
                Some(_) if cut.part() != (0.0, 1.0) => 2.0,
                // (A braked head is `(1 - (1 - x)^(p + 1)) / (p + 1)` of
                // the way by `x` of its play.)
                Some(power) => {
                    let far = room * (power + 1.0);
                    if far < 1.0 {
                        1.0 - (1.0 - far).powf(1.0 / (power + 1.0))
                    } else {
                        2.0
                    }
                }
                _ => a + room,
            };
            // (Early by four frames of the reel or more: less is the
            // rounding of a line to a frame.)
            let first = (a * parts).ceil() as i64;
            let shut = if (b - leaves) * whole >= 4.0 {
                ((leaves * parts).floor() as i64 - 1).max(first)
            } else {
                // In a short stop a quiet pickup can brake onto the
                // next drum before the deck's final fade. Keep the first
                // half sounding, then follow head speed relative to the
                // midpoint, sampling each halving of the time left.
                if let Some(power) = stop.filter(|_| steps < 8) {
                    let mut line = vec![(0.0, 0.0)];
                    for half in 1..=4 {
                        let db = -20.0 * f64::from(half - 1) * power * std::f64::consts::LOG10_2;
                        let x = PARTS - (PARTS >> half);
                        line.push((f64::from(x) / parts, (db as f32).max(SHUT)));
                    }
                    line.push((1.0, SHUT));
                    for (x, v) in within(&line, cut.part()) {
                        point((x * parts).round() as i64, v);
                    }
                }
                // Only the last forward stroke can spill across a join.
                if k + 1 < strokes.count()
                    || cut.dir() == Dir::Reverse
                    || cut.speed() != Speed::Steady
                {
                    continue;
                }
                let on = c.ground.get(at as usize).map(|g| g + steps as usize);
                let carried = plain(c, at) && after(at + steps) == on && on.is_some();
                if carried || leaves >= b + handed / f64::from(steps) {
                    continue;
                }
                i64::from(PARTS)
            };
            let fade = (parts / (32.0 * f64::from(steps))).ceil() as i64;
            point((shut - fade).max(first), 0.0);
            point(shut, SHUT);
            if k + 1 < strokes.count() {
                let next = (b * parts).floor() as i64;
                point(next - 1, SHUT);
                point(next, 0.0);
            }
        }
        let Some(line) = line else { continue };
        let len = step
            .checked_mul(Beat::whole(i64::from(steps)))
            .map_err(|e| Refused(format!("{e:?}")))?;
        let curve = line
            .into_iter()
            .map(|(x, v)| Beat::parts::<PARTS>(x).checked_mul(len).map(|b| (b, v)))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| Refused(format!("{e:?}")))?;
        gains.push((at, Curve::new(curve)));
    }
    for (at, gain) in gains {
        p = p.gain(at, gain).map_err(taped)?;
    }
    Ok(p)
}

/// What a line over a whole gesture is over the part of it `from..to`, its
/// places in that part (from its end back, where `to` comes first).
fn within(line: &[(f64, f32)], (from, to): (f32, f32)) -> Vec<(f64, f32)> {
    let (from, to) = (f64::from(from), f64::from(to));
    let value = |x: f64| {
        let after = line.partition_point(|p| p.0 <= x);
        match (line.get(after.saturating_sub(1)), line.get(after)) {
            (Some(a), Some(b)) => a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0)) as f32,
            (Some(a), None) => a.1,
            (None, _) => 0.0,
        }
    };
    let inside = |x: &f64| *x > from.min(to) && *x < from.max(to);
    let mut at: Vec<f64> = line.iter().map(|p| p.0).filter(inside).collect();
    at.extend([from, to]);
    let mut out: Vec<(f64, f32)> = (at.into_iter())
        .map(|x| ((x - from) / (to - from), value(x)))
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// A guitar's part in a song: each take its own rigged guitar (its seed the
/// part's, stepped by 18 a take, wrapping past the last), every note on
/// each; takes spread hard apart, each up by the power its silent side
/// lost.
pub(crate) fn guitars(
    s: &mut SongBuilder,
    (guitar, takes, spread): (Guitar, u8, f32),
    notes: &[Placed<Fretted>],
    turned: &[Turned],
) -> Result<Pair, Refused> {
    if takes == 0 {
        return refuse("a guitar part with no take");
    }
    let rigs: Vec<(NodeRef<Guitar>, Pair)> = (0..takes)
        .map(|t| {
            let seed = guitar.seed.wrapping_add(18 * u32::from(t));
            guitar::rigged(s, guitar.seed(seed))
        })
        .collect();
    for (node, _) in &rigs {
        turn(s, *node, turned)?;
    }
    let slurred = slurs(notes, turned)?;
    for (n, slur) in notes.iter().zip(&slurred) {
        // (Held a hair into a note slurred from it, which takes its string.)
        let into = (notes.iter().zip(&slurred)).find(|(o, s)| s.is_some_and(|from| from == n.at) && o.at > n.at);
        let len = match into {
            Some((o, _)) => beat(o.at.minus(n.at)?.plus(Q::ratio::<1, 1024>())?)?,
            None => beat(n.len)?,
        };
        for (node, _) in &rigs {
            let pick = Pick::at(n.v.pitch.get() as f32);
            let pick = match slur {
                Some(_) => pick.legato(),
                None => pick.touch(n.v.touch),
            };
            let mut note = Note::new(beat(n.at)?, len, pick).velocity(n.v.vel.get());
            if let Some(gl) = n.v.glide {
                note = note.curve(Guitar::PITCH, glide(gl, len)?);
            }
            note = struck(note, n.at, n.len, turned)?;
            s.note(*node, note);
        }
    }
    if rigs.len() == 1 {
        return rigs
            .first()
            .map(|t| t.1)
            .ok_or_else(|| Refused("a guitar part with no take".into()));
    }
    let sum = s.add(Utility::new());
    let of = rigs.len();
    for (k, (_, take)) in rigs.iter().enumerate() {
        let place = s.add(Utility::new());
        let side = spread * (-1.0 + 2.0 * k as f32 / (of - 1) as f32);
        s.bind(place, Utility::BALANCE, Curve::constant(side));
        s.bind(place, Utility::GAIN, Curve::constant(10.0 * 2f32.log10()));
        let placed = s.chain(*take, place);
        s.wire(placed, sum.pair());
    }
    Ok(sum.pair())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::score::Cuts;

    #[test]
    fn cloud_pads_keep_the_swell_on_a_shared_tone() {
        for &preset in pad::PRESETS {
            assert_eq!(played_pad(preset.pad), Pad::of(preset), "{}", preset.name);
        }
        let custom = pad::Setting {
            bright: 0.73,
            ..pad::DARK_PADS.pad
        };
        assert_eq!(played_pad(custom), Pad::with(custom));
    }

    #[test]
    fn containing_a_play_does_not_depend_on_how_its_edits_are_grouped() {
        let clock = map(Bpm::whole(120).unwrap()).unwrap();
        let mut song = SongBuilder::new(clock.clone());
        let reel = Reel::stereo(RATE, &vec![0.0; RATE as usize]).unwrap();
        let m = Material::<Mark>::given(&mut song, Arc::new(reel), clock, []).unwrap();
        let step = TapeBeat::sixteenths(1);
        let ground = [m.slice(TapeBeat::sixteenths(0), step).unwrap()];
        let straight = m.straight(&ground, Reach::Span).unwrap();
        let how = (m.frame(step).unwrap().0 as f64, step.beat(), 0.008);
        let play = |edits| Play {
            reads: None,
            step: 0,
            steps: 1,
            edits,
        };
        let apply = |plays: &[Play]| plays.iter().try_fold(straight.clone(), cut).unwrap();
        let contain = |plays| {
            let c = Cuts {
                at: Q::ZERO,
                step: Q::sixteenths(1),
                ground: vec![0],
                plays,
            };
            inside(apply(&c.plays), (&c, None), &m, how).unwrap()
        };
        let v = Edit::Velocity(0.8);
        let up = Edit::Pitch(12.0);
        let joined = vec![play(vec![v, up])];
        assert_ne!(contain(joined.clone()), apply(&joined));
        assert_eq!(
            contain(joined),
            contain(vec![play(vec![v]), play(vec![up])])
        );
        // Reverse sets direction, rather than toggling it. A backward
        // stroke ending exactly on the line needs no forward join fade.
        let reverse = vec![play(vec![v]), play(vec![Edit::Reverse, Edit::Reverse])];
        assert_eq!(contain(reverse.clone()), apply(&reverse));
    }
}
