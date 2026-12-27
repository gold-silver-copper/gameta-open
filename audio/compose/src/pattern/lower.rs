//! The one lowering: a written score made into a mixed `synth::song::Song`. It
//! wires and validates what the score declares (instruments, notes, strips,
//! buses, rides, the desk) and decides nothing musical; it cannot tell who
//! wrote the score.

use crate::pattern::form::{Line, Placed};
use crate::pattern::score::{
    Bpm, BusDecl, Chain, Chart, Dubbed, Edit, Fretted, Glide, Mark, Out, Part, Play, Score,
    Stretch, Strip, Take, Turned, Voice, Voiced,
};
use crate::pattern::time::{Q, Refused, refuse};
use std::any::Any;
use std::sync::Arc;
use synth::fx::desk::{Bus as Send, Desk, Strip as DeskStrip};
use synth::fx::{
    Both, Compressor, Crush, Gate, HighPass, LowPass, Room, StereoDrive, Utility, Width,
};
use synth::instruments::node::KitAir;
use synth::instruments::node::guitar::{Guitar, Pick};
use synth::instruments::node::kit::{Kit, Stroke};
use synth::instruments::node::pad::{self, Pad, Swell};
use synth::instruments::node::wobble::{Wobble, Wub};
use synth::song::{
    Beat, Curve, Edge, Kind, Lfo, Map, NodeRef, Note, NoteId, Pair, Ratio, Song, SongBuilder,
    SongFrame, Source, Tempo, TempoMap, Unit, Wave,
};
use synth::tape::take::{Bends, Dir, Motion, Speed};
use synth::tape::{
    Brake, Capture, Captured, Material, Need, Needs, Phrase, Reach, Recording, Reel, Strokes, Tap,
    TapeBeat, TapeError,
};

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

/// Two lines on top of each other, no further than those ends (the first is `none`
/// where it has no points).
fn both((one, none): (&Line, f32), other: &Line, ends: (f32, f32)) -> Result<Line, Refused> {
    one.with(other, |a, b| {
        (a.unwrap_or(none) + b.unwrap_or(0.0)).clamp(ends.0, ends.1)
    })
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
        let said = slide
            .at(n.at.plus(Q::ratio::<1, 1024>())?)
            .is_some_and(|s| s >= 0.0);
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
fn steps<U: Unit>(p: &[(Q, f32)]) -> Result<Option<Curve<U>>, Refused> {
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

fn strip(s: &mut SongBuilder, desk: &Desk, sound: Pair, st: &Strip) -> Result<(), Refused> {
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
            let press = [-12.0 - 16.0 * press, 2.5 + 5.0 * press, 0.004, 2.5 * press];
            let room = [room_db, tail, 0.25 + 0.35 * tail.min(2.0)];
            let pressed = pressed(s, sound, press, room);
            let tone = s.add(LowPass::new());
            s.bind(tone, LowPass::CUTOFF, Curve::constant(top));
            s.chain(pressed, tone)
        }
        None => sound,
    };
    let mut made = desk.track(s, sound, st.track);
    if let Some(c) = curve(&st.fader)? {
        if !st.silent.is_empty() {
            return refuse("a strip silent in places and its fader ridden");
        }
        s.unbind(made.fader(), Utility::GAIN);
        s.bind(made.fader(), Utility::GAIN, c);
    }
    if let Some(c) = st.pan.as_deref().map(curve).transpose()?.flatten() {
        s.unbind(made.fader(), Utility::BALANCE);
        s.bind(made.fader(), Utility::BALANCE, c);
    }
    if let Some(c) = st.wide.as_deref().map(curve).transpose()?.flatten() {
        let Some(width) = made.mono() else {
            return refuse("a strip's width ridden that has none of its own");
        };
        s.unbind(width, Width::WIDTH);
        s.bind(width, Width::WIDTH, c);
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
    let parts = score.parts().iter().map(|(_, p)| match p {
        Part::Guitars(g) => of(&g.out),
        Part::Voiced { out, .. } | Part::Tape { out, .. } => of(out),
        Part::Wobble(w) => of(&w.out),
        Part::Pads(p) => of(&p.out),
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
) -> Result<(), Refused> {
    match o {
        Out::Strip(st) => strip(s, desk, sound, st),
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
/// [`BUSES`], the parts' from [`PARTS`] (each by its place among them).
const DESK: u32 = 1;
const BUSES: u32 = 16;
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
    lower_with(score, None, &mut Tapes::default())
}

/// Recent tape recordings, reused when another song uses the same take.
#[derive(Default)]
pub struct Tapes {
    kept: Vec<(Take, Arc<Captured>)>,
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

    /// The recordings needed by one score, in source-before-copy order.
    /// A take copied onto several reels is captured once, including its tail.
    pub fn prepare(&self, score: &Score) -> Recordings {
        let mut batch = Recordings::default();
        for (_, part) in score.parts() {
            match part {
                Part::Tape { tape, .. } => batch.need(self, &tape.take),
                Part::Voiced { voice, .. } => {
                    if let Some(dub) = voice.any().downcast_ref::<Dubbed>() {
                        batch.need(self, &dub.tape.take);
                    }
                }
                _ => {}
            }
        }
        batch
    }
}

/// Private to one score until [`Recordings::lower`]. Drop this to cancel,
/// even in the middle of a take. No change to the shared cache on cancellation.
#[derive(Default)]
pub struct Recordings {
    todo: Vec<Take>,
    recording: Option<Recording>,
    done: Tapes,
    /// For a song built ahead: its reels in the order they are recorded, and the work
    /// a frame of each is (its players); and by when how much of all that is needed.
    reels: Vec<(Arc<Reel>, f64)>,
    wants: Vec<(u64, f64)>,
}

impl Recordings {
    /// Whether nothing is left to be recorded.
    pub fn through(&self) -> bool {
        self.todo.is_empty()
    }

    /// The work done for a song built ahead (in players' frames).
    pub fn work(&self) -> f64 {
        let done = |(reel, each): &(Arc<Reel>, f64)| each * reel.recorded() as f64;
        self.reels.iter().map(done).sum()
    }

    /// Whether that song can go on from `played` seconds in, with `pace` as much work
    /// done in a second as it plays: it comes to nothing that is not there by then.
    pub fn enough(&self, pace: f64, played: f64) -> bool {
        let done = self.work();
        self.wants.iter().all(|(at, work)| {
            let left = *at as f64 / f64::from(RATE) - played;
            *work <= done || work - done <= pace * left
        })
    }

    fn need(&mut self, cached: &Tapes, take: &Take) {
        if self.done.find(take).is_some() || self.todo.contains(take) {
            return;
        }
        if let Some(hit) = cached.find(take) {
            self.done.kept.push((take.clone(), hit.clone()));
            return;
        }
        for player in &take.players {
            if let Some(dub) = player.any().downcast_ref::<Dubbed>() {
                self.need(cached, &dub.tape.take);
            }
        }
        self.todo.push(take.clone());
    }

    /// One slice of one take. True when all the reels are ready.
    pub fn advance(&mut self) -> Result<bool, Refused> {
        let Some(take) = self.todo.first() else {
            return Ok(true);
        };
        let mut recording = match self.recording.take() {
            Some(r) => r,
            None => begin(take, &self.done)?,
        };
        if recording.advance() {
            let reel = recording.finish().map_err(taped)?;
            let take = self.todo.remove(0);
            self.record(take, reel);
        } else {
            self.recording = Some(recording);
        }
        Ok(self.todo.is_empty())
    }

    /// `take` is recorded. (One the song is built on already is there, and is this one.)
    fn record(&mut self, take: Take, reel: Captured) {
        if self.done.find(&take).is_none() {
            self.done.kept.push((take, Arc::new(reel)));
        }
    }

    /// Record while the caller still wants the score. Independent takes
    /// can use one helper if the process has a spare core; a dub must wait
    /// for all its sources. A browser advances only in single slices.
    pub fn record_while(&mut self, active: impl Fn() -> bool + Sync) -> Result<bool, Refused> {
        while active() {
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
            .filter(|(_, t)| independent(t))
            .take(2)
            .collect();
        if pair.len() < 2 {
            return Ok(false);
        }
        let made = work::par_map(&pair, budget, |&(index, take)| {
            let mut recording = begin(take, done)?;
            while !recording.advance() {
                if !active() {
                    return Ok(None);
                }
            }
            recording.finish().map(|r| Some((index, r))).map_err(taped)
        });
        // Remove later indices first. Even if the writer was cancelled,
        // only whole recordings ever enter this score's table.
        for result in made.into_iter().rev() {
            if let Some((i, reel)) =
                result.map_err(|_| Refused("recording worker stopped".into()))??
            {
                let take = self.todo.remove(i);
                self.record(take, reel);
            }
        }
        Ok(true)
    }

    /// The song on reels nothing is on yet, to be recorded from now on in the order
    /// it needs them ([`Recordings::advance`]), a copy's source before the copy: the
    /// very song [`Recordings::lower`] makes, once they are. Whoever plays it sooner
    /// holds it back ([`Needs`]).
    pub fn lower_ahead(
        &mut self,
        score: &Score,
        tap: Option<PartTap<'_>>,
    ) -> Result<(Song, Needs), Refused> {
        for take in &self.todo {
            let taken = Captured::to_be(&map(take.bpm)?, &span(take, Tap::Master)?);
            let taken = Arc::new(taken.map_err(taped)?);
            self.done.kept.push((take.clone(), taken));
        }
        let song = lower_parts(score, tap, &mut self.done, false)?;
        let needs = Needs::of(&song);
        let first = |take: &Take| {
            let reel = self.done.find(take).map(|c| c.reel());
            let is = |n: &Need| reel.is_some_and(|r| Arc::ptr_eq(&n.reel, r));
            needs.each().iter().position(is).unwrap_or(usize::MAX)
        };
        let mut late = std::mem::take(&mut self.todo);
        late.sort_by_cached_key(first);
        for take in &late {
            queue(take, &late, &mut self.todo);
        }
        for take in &self.todo {
            if let Some(taken) = self.done.find(take) {
                let each = take.players.len().max(1) as f64;
                self.reels.push((taken.reel().clone(), each));
            }
        }
        for need in needs.each() {
            let mut work = 0.0;
            for (reel, each) in &self.reels {
                if Arc::ptr_eq(reel, &need.reel) {
                    work += each * need.to as f64;
                    break;
                }
                work += each * reel.frames() as f64;
            }
            self.wants.push((need.at, work));
        }
        Ok((song, needs))
    }

    /// What was recorded for the song built ahead, kept for others.
    pub fn keep(self, tapes: &mut Tapes) {
        if self.todo.is_empty() {
            for (take, reel) in self.done.kept {
                tapes.remember(take, reel);
            }
        }
    }

    /// Lower the score with its completed reels. Keep at most the last
    /// [`KEPT`] takes between songs, however many this score needed.
    pub fn lower(
        mut self,
        score: &Score,
        tap: Option<PartTap<'_>>,
        tapes: &mut Tapes,
    ) -> Result<Song, Refused> {
        if !self.todo.is_empty() {
            return refuse("unfinished recording");
        }
        let song = lower_parts(score, tap, &mut self.done, false)?;
        for (take, reel) in self.done.kept {
            tapes.remember(take, reel);
        }
        Ok(song)
    }
}

/// Live level words reserved for the game-music door's chair controls.
pub(crate) const LEVELS: usize = 16;

/// A score as a mixed song, each part through `tap`, what is on tape recorded
/// where `tapes` does not have it.
pub fn lower_with(
    score: &Score,
    tap: Option<PartTap<'_>>,
    tapes: &mut Tapes,
) -> Result<Song, Refused> {
    lower_parts(score, tap, tapes, false)
}

/// A score lowered whole with nothing recorded: every take is set up as it
/// would be, and an empty reel of its length stands in for it. The builder
/// sees each note and each knot of every line, to the last bar, for next to no
/// time; what comes out is not to be heard.
#[cfg(test)]
pub(crate) fn lower_unrecorded(score: &Score) -> Result<Song, Refused> {
    let mut batch = Tapes::default().prepare(score);
    for take in std::mem::take(&mut batch.todo) {
        staged(&take, &batch.done)?;
        let mut s = SongBuilder::new(map(take.bpm)?);
        let empty = s.add(Utility::new());
        let song = s.build().map_err(|e| Refused(format!("{e:?}")))?;
        let what = Capture {
            from: Beat::ZERO,
            to: beat(take.length)?,
            tail: beat(take.tail)?,
            tap: Tap::Node(empty.pair()),
        };
        let reel = Recording::new(&song, what).and_then(Recording::finish);
        let reel = Arc::new(reel.map_err(taped)?);
        batch.done.kept.push((take, reel));
    }
    batch.lower(score, None, &mut Tapes::default())
}

/// A game's song: each part's level on a live word of its own.
pub(crate) fn lower_for_door(score: &Score) -> Result<Song, Refused> {
    lower_parts(score, None, &mut Tapes::default(), true)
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
    live: bool,
) -> Result<Song, Refused> {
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
        strip(&mut s, &desk, sound, st)?;
        built.push(Built { driven, clean });
    }

    for (i, (_, p)) in score.parts().iter().enumerate() {
        s.scope(scope(PARTS, i)?);
        let turned = score.turned(i);
        match p {
            Part::Guitars(g) => {
                let sound = guitars(&mut s, (g.guitar, g.takes, 1.0), &g.notes, &turned)?;
                let sound = level(&mut s, sound, live, tap, i);
                out(&mut s, &desk, sound, &g.out, &built, score)?;
            }
            Part::Wobble(w) => {
                let sound = wobbled(&mut s, w, &turned)?;
                let sound = level(&mut s, sound, live, tap, i);
                out(&mut s, &desk, sound, &w.out, &built, score)?;
            }
            Part::Voiced { voice, out: o } => {
                let sound = play_voice(&mut s, voice.as_ref(), tapes, &turned)?;
                let sound = level(&mut s, sound, live, tap, i);
                out(&mut s, &desk, sound, o, &built, score)?;
            }
            Part::Tape { tape: tp, out: o } => {
                if tapes.find(&tp.take).is_none() {
                    let taken = record(&tp.take)?;
                    tapes.remember(tp.take.clone(), Arc::new(taken));
                }
                let Some(taken) = tapes.find(&tp.take) else {
                    return refuse("a take kept and gone");
                };
                let deck = spooled(&mut s, taken, tp, chart.bpm.get())?;
                let sound = level(&mut s, deck, live, tap, i);
                out(&mut s, &desk, sound, o, &built, score)?;
            }
            Part::Pads(p) => {
                let sound = padded(&mut s, p, &turned)?;
                let sound = level(&mut s, sound, live, tap, i);
                out(&mut s, &desk, sound, &p.out, &built, score)?;
            }
        }
    }
    s.build().map_err(|e| Refused(format!("{e:?}")))
}

/// A wobble bass's notes, and its mouth.
pub(super) fn wobbled(
    s: &mut SongBuilder,
    w: &crate::pattern::score::Wobble,
    turned: &[Turned],
) -> Result<Pair, Refused> {
    let node = s.add(Wobble::new(w.preset));
    // (What the page says of one is on top of what its vowels do.)
    let mut free = turned.to_vec();
    let mut with = |word: &str, own: &Line, ends: (f32, f32)| {
        let said = free.iter().position(|t| t.word == word);
        match said.filter(|_| !own.points().is_empty()) {
            Some(k) => both((own, 0.0), &free.remove(k).line, ends),
            None => Ok(own.clone()),
        }
    };
    let fold = with("fold", &w.fold, (-1.0, 1.0))?;
    let throat = with("throat", &w.throat, (-1.0, 1.0))?;
    let drive = with("drive", &w.drive, (-24.0, 24.0))?;
    turn(s, node, &free)?;
    for n in &w.notes {
        let len = beat(n.len)?;
        let mut note =
            Note::new(beat(n.at)?, len, Wub::at(n.v.pitch.get() as f32)).velocity(n.v.vel.get());
        if let Some(gl) = n.v.glide {
            note = note.curve(Wobble::PITCH, glide(gl, len)?);
        }
        if n.v.gain != 0.0 {
            note = note.curve(Wobble::GAIN, Curve::constant(n.v.gain));
        }
        note = struck(note, n.at, n.len, turned)?;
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
        let depth =
            curve::<Ratio>(&m.depth)?.map_or(Source::from(Curve::constant(1.0)), Source::from);
        // (Held open besides, it hangs from how far it opens at
        // most: from there down to shut the port has room, and
        // for the two of them on top of each other it has none.)
        let mouth = match curve::<Ratio>(&both((&m.depth, 1.0), &m.open, (0.0, 1.0))?)? {
            Some(top) if !m.open.points().is_empty() => {
                Source::lfo(lfo, Map::onto(-1.0, 0.0)) * depth + Source::from(top)
            }
            _ => Source::lfo(lfo, Map::onto(0.0, 1.0)) * depth,
        };
        s.bind(node, Wobble::MOUTH, mouth);
    }
    if let Some(c) = curve(&fold)? {
        s.bind(node, Wobble::FOLD, c);
    }
    if let Some(c) = curve(&throat)? {
        s.bind(node, Wobble::THROAT, c);
    }
    if let Some(c) = curve(&drive)? {
        s.bind(node, Wobble::DRIVE, c);
    }
    Ok(node.pair())
}

/// A pad's notes, its ensemble after them.
pub(super) fn padded(
    s: &mut SongBuilder,
    p: &crate::pattern::score::Pads,
    turned: &[Turned],
) -> Result<Pair, Refused> {
    let (node, chorus) = pad::ensembled(s, played_pad(p.setting));
    s.voices(node, VOICES);
    turn(s, node, turned)?;
    let keys: Vec<(Q, u32)> = (p.notes.iter())
        .map(|n| (n.at, n.v.pitch.get() as u32))
        .collect();
    let ids = names(s.scoped(), &keys);
    for (k, n) in p.notes.iter().enumerate() {
        let hit = Swell {
            pitch: n.v.pitch.get() as f32,
        };
        let mut note = Note::new(beat(n.at)?, beat(n.len)?, hit).velocity(n.v.vel.get());
        note = struck(note, n.at, n.len, turned)?;
        if let Some(id) = ids.as_ref().and_then(|ids| ids.get(k)) {
            note = note.id(*id);
        }
        s.note(node, note);
    }
    Ok(chorus)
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

/// A tape on a deck of its own, its phrases written into a song at `bpm`.
fn spooled(
    s: &mut SongBuilder,
    taken: &Captured,
    tp: &crate::pattern::score::Tape,
    bpm: f64,
) -> Result<Pair, Refused> {
    let marks = (tp.take.marks.iter())
        .map(|(q, m)| Ok((TapeBeat::new(beat(*q)?), *m)))
        .collect::<Result<Vec<_>, Refused>>()?;
    let mut m = Material::captured(s, taken, marks).map_err(taped)?;
    let grid = m.grid(TapeBeat::new(beat(tp.grid)?)).map_err(taped)?;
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
        // (Reel frames a step of the phrase crosses at the take's own speed,
        // and the share of a step the next play takes to take the gain: a
        // millisecond.)
        let crossed = m.frame(TapeBeat::new(beat(c.step)?)).map_err(taped)?.0;
        let step = beat(c.step)?;
        let handed = 0.001 * bpm / 60.0 / step.to_f64().max(1e-9);
        let how = (crossed as f64, step, handed);
        p = inside(p, (c, tp.phrases.get(k + 1)), &m, how)?;
        m.write(s, beat(c.at)?, beat(c.step)?, &p).map_err(taped)?;
    }
    Ok(m.deck().pair())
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
    let sound = spooled(s, taken, &d.tape, d.bpm.get())?;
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
    let outs = v.recipe.shape().audio_out;
    let node = s.add(v.recipe.clone());
    s.voices(node, VOICES);
    turn(s, node, turned)?;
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
        1 => Ok(node.channels(0, 0)),
        2 => Ok(node.pair()),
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
            Ok(sum.pair())
        }
    }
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
        let Ok(sound) = p.sound_turned(&mut s, &t.turned(i)) else {
            continue;
        };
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
    for (k, p) in t.players.iter().enumerate() {
        let mut sound = play_voice(&mut s, p.as_ref(), tapes, &t.turned(k))?;
        if let Some((_, db)) = t.louder.iter().find(|l| l.0 == k) {
            let down = s.add(Utility::new());
            s.bind(down, Utility::GAIN, Curve::constant(-*db));
            sound = s.chain(sound, down);
        }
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
    let what = span(t, Tap::Node(out))?;
    match tapes.find(t) {
        Some(taken) => Recording::onto(&song, what, taken),
        None => Recording::new(&song, what),
    }
    .map_err(taped)
}

fn span(t: &Take, tap: Tap) -> Result<Capture, Refused> {
    Ok(Capture {
        from: Beat::ZERO,
        to: beat(t.length)?,
        tail: beat(t.tail)?,
        tap,
    })
}

/// `take` queued after all that is copied onto it, each of `among` once.
fn queue(take: &Take, among: &[Take], to: &mut Vec<Take>) {
    if to.contains(take) || !among.contains(take) {
        return;
    }
    for player in &take.players {
        if let Some(dub) = player.any().downcast_ref::<Dubbed>() {
            queue(&dub.tape.take, among, to);
        }
    }
    to.push(take.clone());
}

/// A sound and a send of it into a short room (dB, seconds, size), both into a
/// compressor (its threshold, ratio, attack and make-up): how a kit is miked.
fn pressed(
    s: &mut SongBuilder,
    sound: Pair,
    [threshold, ratio, attack, makeup]: [f32; 4],
    [send_db, decay, size]: [f32; 3],
) -> Pair {
    let press = s.add(Compressor::new());
    s.bind(press, Compressor::THRESHOLD, Curve::constant(threshold));
    s.bind(press, Compressor::RATIO, Curve::constant(ratio));
    s.bind(press, Compressor::ATTACK, Curve::constant(attack));
    s.bind(press, Compressor::RELEASE, Curve::constant(0.08));
    s.bind(press, Compressor::MAKEUP, Curve::constant(makeup));
    let send = s.add(synth::fx::Send::new());
    s.bind(send, synth::fx::Send::GAIN, Curve::constant(send_db));
    let room = s.add(Room::new());
    s.bind(room, Room::DECAY, Curve::constant(decay));
    s.bind(room, Room::SIZE, Curve::constant(size));
    s.bind(room, Room::DAMP, Curve::constant(0.4));
    s.bind(room, Room::LOW_CUT, Curve::constant(250.0));
    s.wire(sound, press.pair());
    let sent = s.chain(sound, send);
    let wet = s.chain(sent, room);
    s.wire(wet, press.pair());
    press.pair()
}

/// The way to tape as a chain declares it: the take in its room, pressed; then
/// the drive, then the cassette on each side.
fn chain(s: &mut SongBuilder, take: Pair, c: &Chain) -> Pair {
    let press = [c.threshold, c.ratio, 0.003, c.makeup];
    let pressed = pressed(s, take, press, [c.room, c.decay, c.size]);
    let drive = s.add(StereoDrive::new());
    s.bind(drive, StereoDrive::DRIVE, Curve::constant(c.drive));
    let driven = s.chain(pressed, drive);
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
            Edit::Rest => p.rest(at)?,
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
    // (Whether the play on step `at` of `of` is the chop's own: nothing done
    // to it.)
    let plain = |of: &crate::pattern::score::Cuts, at: u32| {
        (of.plays.iter())
            .filter(|pl| pl.step == at)
            .all(|pl| pl.reads.is_none() && pl.edits.is_empty())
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

/// A guitar's part in a song: each take a guitar of its own (its seed the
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
    let nodes: Vec<NodeRef<Guitar>> = (0..takes)
        .map(|t| {
            let seed = guitar.seed.wrapping_add(18 * u32::from(t));
            s.add(guitar.seed(seed))
        })
        .collect();
    for node in &nodes {
        turn(s, *node, turned)?;
    }
    let slurred = slurs(notes, turned)?;
    for (n, slur) in notes.iter().zip(&slurred) {
        // (Held a hair into a note slurred from it, which takes its string.)
        let into = (notes.iter().zip(&slurred))
            .find(|(o, s)| s.is_some_and(|from| from == n.at) && o.at > n.at);
        let len = match into {
            Some((o, _)) => beat(o.at.minus(n.at)?.plus(Q::ratio::<1, 1024>())?)?,
            None => beat(n.len)?,
        };
        for node in &nodes {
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
    if let [one] = nodes[..] {
        return Ok(one.pair());
    }
    let sum = s.add(Utility::new());
    let of = nodes.len();
    for (k, take) in nodes.iter().enumerate() {
        let place = s.add(Utility::new());
        let side = spread * (-1.0 + 2.0 * k as f32 / (of - 1) as f32);
        s.bind(place, Utility::BALANCE, Curve::constant(side));
        s.bind(place, Utility::GAIN, Curve::constant(10.0 * 2f32.log10()));
        let placed = s.chain(take.pair(), place);
        s.wire(placed, sum.pair());
    }
    Ok(sum.pair())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::score::Cuts;
    use synth::tape::Reel;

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

    /// A play whose head would leave its slice while it sounds is shut there:
    /// where the tape does not go on, on a slice that ends early (a swung
    /// stroke), pitched up. However its edits are grouped.
    #[test]
    fn a_play_is_kept_inside_its_slice() {
        let clock = map(Bpm::whole(120).unwrap()).unwrap();
        let mut song = SongBuilder::new(clock.clone());
        let reel = Reel::stereo(RATE, &vec![0.0; RATE as usize]).unwrap();
        let m = Material::<Mark>::given(&mut song, Arc::new(reel), clock, []).unwrap();
        let step = TapeBeat::sixteenths(1);
        let how = (m.frame(step).unwrap().0 as f64, step.beat(), 0.008);
        let cuts = |at, ground: &[usize], plays: Vec<Play>| Cuts {
            at: Q::sixteenths(at),
            step: Q::sixteenths(1),
            ground: ground.to_vec(),
            plays,
        };
        // (Whether it is held in at all; `long`: how much of a sixteenth each
        // slice lasts.)
        let straight = |c: &Cuts, long: f64| {
            let slice = |k: &usize| {
                let end = Beat::ratio((400.0 * (*k as f64 + long)) as i64, 1600).unwrap();
                m.slice(TapeBeat::sixteenths(*k as i64), TapeBeat::new(end))
                    .unwrap()
            };
            let ground: Vec<_> = c.ground.iter().map(slice).collect();
            let p = m.straight(&ground, Reach::Span).unwrap();
            c.plays.iter().try_fold(p, cut).unwrap()
        };
        let held = |c: &Cuts, next: &Cuts, long: f64| {
            inside(straight(c, long), (c, Some(next)), &m, how).unwrap()
        };
        let shut = |c: &Cuts, next: &Cuts, long: f64| held(c, next, long) != straight(c, long);
        let on = cuts(0, &[0, 1], vec![]);
        assert!(!shut(&on, &cuts(2, &[2], vec![]), 1.0), "it runs on");
        assert!(shut(&on, &cuts(2, &[5], vec![]), 1.0), "a join");
        assert!(shut(&cuts(0, &[0, 3], vec![]), &cuts(2, &[4], vec![]), 1.0));
        assert!(shut(&on, &cuts(2, &[2], vec![]), 0.8), "swung");
        let play = |edits| Play {
            reads: None,
            step: 0,
            steps: 1,
            edits,
        };
        let (up, back) = (Edit::Pitch(12.0), Edit::Reverse);
        let next = cuts(1, &[1], vec![]);
        let one = cuts(0, &[0], vec![play(vec![back, up])]);
        assert!(shut(&one, &next, 1.0), "pitched up");
        let two = cuts(0, &[0], vec![play(vec![back]), play(vec![up])]);
        assert_eq!(held(&one, &next, 1.0), held(&two, &next, 1.0));
        // Reverse sets direction, rather than toggling it. A backward
        // stroke ending exactly on the line needs no forward join fade.
        let twice = cuts(0, &[0], vec![play(vec![back, back])]);
        assert!(!shut(&twice, &cuts(1, &[4], vec![]), 1.0));
    }

    /// A kit somebody sits at is heard through its air; a machine is not.
    #[test]
    fn a_kit_stands_in_its_air_and_a_machine_does_not() {
        use synth::instruments::node::kit;
        let airs = |preset| {
            let mut s = SongBuilder::new(map(Bpm::whole(120).unwrap()).unwrap());
            let notes = Vec::new();
            let v = Voiced {
                recipe: Kit::new(preset),
                notes,
                pitch: None,
            };
            voiced(&mut s, &v, &[]).unwrap();
            let air = std::any::TypeId::of::<KitAir>();
            let song = s.build().unwrap();
            let nodes = song.graph().nodes.iter();
            nodes.filter(|n| n.ident.kind == air).count()
        };
        for acoustic in [kit::TIGHT, kit::STAGE, kit::METAL, kit::GARAGE, kit::STUDIO] {
            assert_eq!(airs(acoustic), 1, "{}", acoustic.name);
        }
        assert_eq!([airs(kit::TR909), airs(kit::TR808)], [0, 0]);
    }
}

/// A look, not a law.
#[cfg(test)]
#[test]
fn look_at_tapes() {
    use std::time::Instant;
    let mut said = Vec::new();
    let songs = [1u64, 2, 3, 4, 5, 6, 8, 9, 10, 12, 86, 93_905];
    for (genre, n) in songs
        .into_iter()
        .map(|n| ("breakcore", n))
        .chain([("witch house", 1), ("trap", 1)])
    {
        let Ok(piece) = crate::vau::piece(genre, n) else {
            said.push(format!("TAPE|{genre} {n}: no piece"));
            continue;
        };
        let score = piece.score;
        let mut ahead = Tapes::default().prepare(&score);
        let (_, needs) = ahead.lower_ahead(&score, None).unwrap();
        let todo = ahead.todo.clone();
        let began = Instant::now();
        let mut each = Vec::new();
        for take in &todo {
            let t = Instant::now();
            while ahead.todo.first() == Some(take) {
                ahead.advance().unwrap();
            }
            each.push(t.elapsed().as_secs_f64());
        }
        said.push(format!(
            "TAPE|{genre} {n} {:?}: {} takes, {:.2} s in all",
            crate::vau::style(genre, n),
            todo.len(),
            began.elapsed().as_secs_f64()
        ));
        for (take, took) in todo.iter().zip(each) {
            let reel = ahead.done.find(take).unwrap().reel().clone();
            let secs = |f: u64| f as f64 / f64::from(RATE);
            let mut read = vec![false; reel.frames() as usize / 480 + 1];
            let (mut first, mut last, mut plays) = (f64::MAX, 0, 0);
            for need in needs.each().iter().filter(|x| Arc::ptr_eq(&x.reel, &reel)) {
                plays += 1;
                first = first.min(secs(need.at));
                last = last.max(need.to);
                for x in &mut read[need.from as usize / 480
                    ..=(need.to as usize / 480).min(reel.frames() as usize / 480)]
                {
                    *x = true;
                }
            }
            let used = read.iter().filter(|x| **x).count() as f64 / 100.0;
            said.push(format!(
                "TAPE|  take: {:.1} s (tail {:.1}), read {used:.1} s, up to {:.1}, by {plays} plays from {first:.1} s on; {} players; recorded in {took:.2} s",
                secs(reel.frames()), take.tail.to_f64() * 240.0 / take.bpm.get(), secs(last), take.players.len()
            ));
            for k in (0..=take.players.len()).filter(|_| [1, 5, 4, 93_905].contains(&n)) {
                let mut alone = take.clone();
                alone.players = take
                    .players
                    .get(k)
                    .map(|p| p.cloned())
                    .into_iter()
                    .collect();
                alone.turned = take
                    .turned
                    .iter()
                    .filter(|t| t.0 == k)
                    .map(|t| (0, t.1.clone()))
                    .collect();
                alone.louder.clear();
                let t = Instant::now();
                let done = begin(&alone, &ahead.done).and_then(|r| r.finish().map_err(taped));
                let of = take.players.get(k).map(|p| {
                    (
                        p.placed().len(),
                        format!("{p:?}").chars().take(110).collect::<String>(),
                    )
                });
                said.push(format!(
                    "TAPE|     {:.2} s{}: {of:?}",
                    t.elapsed().as_secs_f64(),
                    if done.is_err() { " REFUSED" } else { "" }
                ));
            }
        }
    }
    panic!("looked:\n{}", said.join("\n"));
}

/// A look, not a law: what differs between the takes of a song, and whether their sound does.
#[cfg(test)]
#[test]
fn look_at_twins() {
    let mut said = Vec::new();
    for n in [5u64, 10, 1, 4, 8, 9] {
        let score = crate::vau::piece("breakcore", n).unwrap().score;
        let mut ahead = Tapes::default().prepare(&score);
        ahead.lower_ahead(&score, None).unwrap();
        let todo = ahead.todo.clone();
        while !ahead.advance().unwrap() {}
        let reels: Vec<_> = todo
            .iter()
            .map(|t| ahead.done.find(t).unwrap().reel().channels())
            .collect();
        said.push(format!(
            "TWIN|breakcore {n} {:?}: {} takes",
            crate::vau::style("breakcore", n),
            todo.len()
        ));
        for (i, a) in todo.iter().enumerate() {
            for (j, b) in todo.iter().enumerate().skip(i + 1) {
                let mut differ = Vec::new();
                if a.bpm != b.bpm {
                    differ.push("bpm")
                }
                if a.players != b.players {
                    differ.push("players")
                }
                if a.turned != b.turned {
                    differ.push("turned")
                }
                if a.louder != b.louder {
                    differ.push("louder")
                }
                if a.chain != b.chain {
                    differ.push("chain")
                }
                if a.length != b.length || a.tail != b.tail {
                    differ.push("length")
                }
                if a.marks != b.marks {
                    differ.push("marks")
                }
                let (x, y) = (&reels[i][0], &reels[j][0]);
                let same = x
                    .iter()
                    .zip(y)
                    .take_while(|(x, y)| x.to_bits() == y.to_bits())
                    .count();
                let (pa, pb) = (format!("{:?}", a.players), format!("{:?}", b.players));
                let at = pa.bytes().zip(pb.bytes()).position(|(x, y)| x != y);
                let near = |s: &str| {
                    at.map(|at| {
                        s.chars()
                            .skip(at.saturating_sub(70))
                            .take(130)
                            .collect::<String>()
                    })
                };
                said.push(format!(
                    "TWIN|{n}: {i}/{j} differ in {differ:?}; same sound for {:.2} of {:.2} s",
                    same as f64 / 48_000.0,
                    x.len() as f64 / 48_000.0
                ));
                if j == i + 1 && n == 5 {
                    said.push(format!(
                        "TWIN|   {:?}\nTWIN|   {:?}\nTWIN|   chains {:?} {:?}",
                        near(&pa),
                        near(&pb),
                        a.chain,
                        b.chain
                    ));
                }
            }
        }
    }
    panic!("looked:\n{}", said.join("\n"));
}

/// A look, not a law: what each stage of the way to tape costs, after the same kit.
#[cfg(test)]
#[test]
fn look_at_stages() {
    use std::time::Instant;
    let mut said = Vec::new();
    for n in [5u64, 1, 4] {
        let score = crate::vau::piece("breakcore", n).unwrap().score;
        let mut ahead = Tapes::default().prepare(&score);
        ahead.lower_ahead(&score, None).unwrap();
        for t in ahead.todo.iter().take(2) {
            let mut was = 0.0;
            for upto in 0..7 {
                // (The best of five: the others were disturbed.)
                let mut best = f64::MAX;
                for _ in 0..5 {
                    let mut s = SongBuilder::new(map(t.bpm).unwrap());
                    let sum = s.add(Utility::new());
                    for (k, p) in t.players.iter().enumerate() {
                        let sound =
                            play_voice(&mut s, p.as_ref(), &ahead.done, &t.turned(k)).unwrap();
                        s.wire(sound, sum.pair());
                    }
                    let c = &t.chain;
                    let mut out = sum.pair();
                    if upto >= 1 {
                        let press = s.add(Compressor::new());
                        s.bind(press, Compressor::THRESHOLD, Curve::constant(c.threshold));
                        s.bind(press, Compressor::RATIO, Curve::constant(c.ratio));
                        if upto == 1 {
                            out = s.chain(out, press);
                        }
                    }
                    if upto >= 2 {
                        out = pressed(
                            &mut s,
                            out,
                            [c.threshold, c.ratio, 0.003, c.makeup],
                            [c.room, c.decay, c.size],
                        );
                    }
                    if upto >= 3 {
                        let drive = s.add(StereoDrive::new());
                        s.bind(drive, StereoDrive::DRIVE, Curve::constant(c.drive));
                        out = s.chain(out, drive);
                    }
                    if upto >= 4 {
                        let tone = s.add(LowPass::new());
                        s.bind(tone, LowPass::CUTOFF, Curve::constant(c.tone));
                        out = s.chain(out, tone);
                    }
                    if upto >= 5 {
                        let worn = s.add(Both::<synth::fx::Tape>::new());
                        s.bind(
                            worn,
                            Both::port(synth::fx::Tape::AMOUNT),
                            Curve::constant(c.wear),
                        );
                        out = s.chain(out, worn);
                    }
                    let (song, out) = if upto == 6 {
                        staged(t, &ahead.done).unwrap()
                    } else {
                        (s.build().unwrap(), out)
                    };
                    let recording =
                        Recording::new(&song, span(t, Tap::Node(out)).unwrap()).unwrap();
                    let at = Instant::now();
                    recording.finish().unwrap();
                    best = best.min(at.elapsed().as_secs_f64());
                }
                let what = [
                    "kit alone",
                    "+ compressor",
                    "+ room (and compressor)",
                    "+ drive",
                    "+ tone",
                    "+ wear",
                    "as it is recorded",
                ][upto];
                said.push(format!(
                    "STAGE|breakcore {n}: {what}: {:.0} ms ({:+.0})",
                    best * 1e3,
                    (best - was) * 1e3
                ));
                was = best;
            }
        }
    }
    panic!("looked:\n{}", said.join("\n"));
}
