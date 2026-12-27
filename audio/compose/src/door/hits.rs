//! The game's hits: a second, small engine run on the sound card's own
//! callback ([`Front`]), so a hit is heard in the next buffer and not
//! behind the music rendered ahead. Its song is nothing but the hits: one
//! instrument a chair, and every hit a note on an exact frame. A hit said,
//! moved or taken back writes that song again (on the game's thread) and
//! hands it over; the callback only plays.

use crate::door::write::Voice;
use crate::door::{CHAIRS, Hit};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use synth::fx::Utility;
use synth::instruments::node::{
    Band as Keys, Drum, Harpsichord, Keyed, Kit, ModelKit, Piece, Stroke, Tines, Tone, kit, levels,
};
use synth::instruments::storm::Group;
use synth::mixer::{Config, Host, LiveWord, Q, Render};
use synth::play::Out;
use synth::play::time::Clock;
use synth::song::{
    Beat, Curve, EngineFrame, Map, NodeRef, Note, NoteId, Song, SongBuilder, SongFrame, Source,
    Tempo, TempoMap,
};

/// Hits waiting or ringing at most; one more is let go.
pub const QUEUE: usize = 256;
/// The marks remembered as spent.
pub const MARKS: usize = 256;
/// The frames of the strike song's beat: its tempo is such that a frame is
/// an exact time of it.
const BEAT: u32 = 441;
/// The frames a hit's note is held, and those it is kept in the song for
/// (its ring).
const HELD: u64 = 11_025;
const KEPT: u64 = 4 * 44_100;
/// How long gone a frame asked for may be and its hit still sound (at
/// once): a quarter of a second.
const GONE: u64 = 11_025;
/// What a strike is turned down by under its instrument's own level, dB.
const TRIM: f32 = -6.0;

/// What the sound card's thread tells the game's.
#[derive(Default)]
struct Told {
    /// Strike frames played.
    frames: AtomicU64,
    /// The clock frame of strike frame 0 (wrapping).
    base: AtomicU64,
    /// The most frames one callback asked for.
    period: AtomicU64,
}

/// The sound card's end: the strike engine, played into every buffer.
struct Front {
    render: Render,
    clock: Clock,
    told: Arc<Told>,
    frames: u64,
}

impl synth::play::Source for Front {
    fn add(&mut self, out: &mut [f32]) {
        let frames = out.len() as u64 / 2;
        let base = self.clock.now().wrapping_sub(self.frames);
        self.told.base.store(base, Ordering::Release);
        self.told.period.fetch_max(frames, Ordering::Relaxed);
        let mut sound = [0.0f32; 512];
        for piece in out.chunks_mut(sound.len()) {
            let Some(sound) = sound.get_mut(..piece.len()) else {
                continue;
            };
            self.render.pull(sound, 2);
            for (o, s) in piece.iter_mut().zip(sound) {
                *o += *s;
            }
        }
        self.frames += frames;
        self.told.frames.store(self.frames, Ordering::Release);
    }
}

/// A chair's strike instrument in the strike song.
#[derive(Clone, Copy)]
enum Node {
    None,
    Drums(NodeRef<Kit>),
    Kettles(NodeRef<ModelKit>, u8),
    Keys(NodeRef<Keys>),
    Tines(NodeRef<Tines>),
    Harpsichord(NodeRef<Harpsichord>),
}

/// A hit waiting, sounding or ringing.
struct Cue {
    id: u32,
    /// The strike frame it starts on.
    frame: u64,
    chair: usize,
    hit: Hit,
    /// A pitched chair's pitch (MIDI).
    pitch: f32,
    mark: Option<u32>,
    /// The clock frame it was asked for.
    asked: u64,
    counted: bool,
}

/// The game's end of the hits.
pub(crate) struct Hits {
    host: Option<Host>,
    words: Arc<[LiveWord]>,
    base: Option<Song>,
    nodes: [Node; CHAIRS],
    voices: [Voice; CHAIRS],
    told: Arc<Told>,
    _front: Option<synth::play::Sound>,
    out: Out,
    cues: Vec<Cue>,
    dirty: bool,
    /// The base song is new: it is the next one sent whether a hit waits
    /// or not.
    fresh: bool,
    next_id: u32,
    next_mark: u32,
    spent: VecDeque<u32>,
    last: [Option<(u64, u64)>; CHAIRS],
    count: [u64; CHAIRS],
}

/// The strike song of `voices` with no hit in it, and each chair's node.
fn base(voices: &[Voice; CHAIRS]) -> Option<(Song, [Node; CHAIRS])> {
    let tempo = Tempo::hold(60_000 * synth::play::SR as u32 / BEAT).ok()?;
    let origin = (Beat::ZERO, SongFrame(0));
    let map = TempoMap::anchored(synth::play::SR as u32, origin, &[(Beat::ZERO, tempo)]).ok()?;
    let mut s = SongBuilder::new(map);
    let mut nodes = [Node::None; CHAIRS];
    for (c, (voice, node)) in voices.iter().zip(&mut nodes).enumerate() {
        // (A kit's groups after its first, each on outputs of its own.)
        let mut others = Vec::new();
        let sound = match voice {
            Voice::Kit(name) if *name == kit::METAL.name => {
                let n = s.add(Kit::new(kit::METAL));
                *node = Node::Drums(n);
                let mut groups = Group::ALL
                    .map(Kit::output)
                    .map(|o| n.channels(o, o + 1))
                    .into_iter();
                let first = groups.next();
                others.extend(groups);
                first
            }
            Voice::Kit(name) => ModelKit::named(name).map(|kit| {
                let count = u8::try_from(kit.pieces().len()).unwrap_or(u8::MAX);
                let n = s.add(kit);
                *node = Node::Kettles(n, count);
                n.pair()
            }),
            Voice::Keys(name) => match (Keys::named(name), Tines::named(name)) {
                (Some(keys), _) => {
                    let n = s.add(keys);
                    *node = Node::Keys(n);
                    Some(n.pair())
                }
                (None, Some(tines)) => {
                    let n = s.add(tines);
                    *node = Node::Tines(n);
                    Some(n.pair())
                }
                (None, None) if *name == Harpsichord::NAME => {
                    let n = s.add(Harpsichord::new());
                    *node = Node::Harpsichord(n);
                    Some(n.pair())
                }
                (None, None) => None,
            },
        };
        let Some(sound) = sound else { continue };
        let strip = s.add(Utility::new());
        let level = levels::of(voice.name()).unwrap_or(0.0) + TRIM;
        s.bind(strip, Utility::GAIN, Curve::constant(level));
        let word = u16::try_from(c).ok()?;
        s.bind(
            strip,
            Utility::BALANCE,
            Source::live(word, Map::onto(-1.0, 1.0)),
        );
        let sound = s.chain(sound, strip);
        for group in others {
            s.wire(group, strip.pair());
        }
        s.output_pair(sound, [0, 1]);
    }
    Some((s.build().ok()?, nodes))
}

/// Whether every one of these can be struck: each is an instrument there is.
#[cfg(test)]
pub(crate) fn all_strike(voices: &[Voice; CHAIRS]) -> bool {
    base(voices).is_some_and(|(_, nodes)| nodes.iter().all(|n| !matches!(n, Node::None)))
}

impl Hits {
    pub fn new(out: &Out, voices: [Voice; CHAIRS]) -> Hits {
        let cfg = Config {
            rate: synth::play::SR as u32,
            channels: 2,
            plans: 64,
            garbage: 1024,
            live: CHAIRS,
            ..Config::default()
        };
        let told = Arc::new(Told::default());
        let (host, words, front) = match Host::new(&cfg) {
            Ok((host, engine)) => {
                let words = host.words();
                // (A word is a side: a half is the middle.)
                words.iter().for_each(|w| w.set(0.5));
                let front = Front {
                    render: Render::new(engine),
                    clock: out.clock(),
                    told: Arc::clone(&told),
                    frames: 0,
                };
                (Some(host), words, Some(out.add_music(front)))
            }
            Err(_) => (None, Arc::from(Vec::new()), None),
        };
        let mut hits = Hits {
            host,
            words,
            base: None,
            nodes: [Node::None; CHAIRS],
            voices,
            told,
            _front: front,
            out: out.clone(),
            cues: Vec::with_capacity(QUEUE),
            dirty: false,
            fresh: false,
            next_id: 1,
            next_mark: 1,
            spent: VecDeque::with_capacity(MARKS),
            last: [None; CHAIRS],
            count: [0; CHAIRS],
        };
        hits.seat(voices, true);
        hits
    }

    /// The chairs' strike instruments are `voices` from now on.
    pub fn voices(&mut self, voices: [Voice; CHAIRS]) {
        if voices != self.voices {
            self.seat(voices, false);
        }
    }

    fn seat(&mut self, voices: [Voice; CHAIRS], first: bool) {
        self.voices = voices;
        let Some((song, nodes)) = base(&voices) else {
            return;
        };
        if first && let Some(host) = &mut self.host {
            let _ = host.seek_at(&song, EngineFrame(0), SongFrame(0));
        }
        (self.base, self.nodes) = (Some(song), nodes);
        (self.dirty, self.fresh) = (!first, !first);
        self.flush();
    }

    pub fn voice(&self, chair: usize) -> Option<Voice> {
        self.voices.get(chair).copied()
    }

    fn played(&self) -> u64 {
        self.told.frames.load(Ordering::Acquire)
    }

    /// The first strike frame a hit said now is sure to sound whole on:
    /// past what the callback may be playing this moment, and the quantum
    /// the engine takes the song in on.
    fn soonest(&self) -> u64 {
        let ahead = if self.out.is_manual() {
            0
        } else {
            self.told.period.load(Ordering::Relaxed)
        };
        self.played() + ahead + Q as u64
    }

    /// The clock frame a hit said now sounds on.
    pub fn now(&self) -> u64 {
        (self.soonest()).wrapping_add(self.told.base.load(Ordering::Acquire))
    }

    pub fn mark(&mut self) -> u32 {
        self.next_mark = self.next_mark.wrapping_add(1);
        self.next_mark
    }

    /// A hit on `chair` at clock frame `at` (none: at once), a pitched
    /// chair's at `pitch`; under `mark`, the hit of that mark is this one
    /// now, or (the mark's hit already sounding) nothing.
    pub fn strike(
        &mut self,
        chair: usize,
        hit: Hit,
        pitch: f32,
        at: Option<u64>,
        mark: Option<u32>,
    ) {
        // With no sound coming out a hit is let go; one for a frame is
        // kept, for sound may be back by then.
        let heard = self.out.is_manual() || self.out.audible();
        if self.host.is_none() || (!heard && at.is_none()) {
            return;
        }
        let soonest = self.soonest();
        let base = self.told.base.load(Ordering::Acquire);
        let frame = match at {
            None => soonest,
            Some(at) => {
                let frame = at.wrapping_sub(base);
                // (A frame before the strike engine's first is long gone.)
                let frame = if frame > u64::MAX / 2 { 0 } else { frame };
                if frame + GONE < self.played() {
                    return;
                }
                frame.max(soonest)
            }
        };
        let asked = at.unwrap_or_else(|| frame.wrapping_add(base));
        if let Some(m) = mark {
            if self.spent.contains(&m) {
                return;
            }
            if let Some(cue) = self.cues.iter_mut().find(|c| c.mark == Some(m)) {
                if cue.frame >= soonest {
                    (cue.frame, cue.chair, cue.hit) = (frame, chair, hit);
                    (cue.pitch, cue.asked) = (pitch, asked);
                    self.dirty = true;
                    self.flush();
                }
                return;
            }
        }
        if self.cues.len() >= QUEUE {
            return;
        }
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.cues.push(Cue {
            id: self.next_id,
            frame,
            chair,
            hit,
            pitch,
            mark,
            asked,
            counted: false,
        });
        self.dirty = true;
        self.flush();
    }

    /// The hit of `mark` will not sound, if it has not begun to.
    pub fn take_back(&mut self, mark: u32) {
        let soonest = self.soonest();
        let before = self.cues.len();
        self.cues
            .retain(|c| c.mark != Some(mark) || c.frame < soonest);
        if self.cues.len() != before {
            self.dirty = true;
            self.flush();
        }
    }

    /// The strike song with every hit kept in it, handed to the engine.
    fn flush(&mut self) {
        let (Some(host), Some(base)) = (&mut self.host, &self.base) else {
            return;
        };
        if !self.dirty {
            return;
        }
        let mut s = base.edit();
        for cue in &self.cues {
            let Ok(at) = Beat::ratio(i64::try_from(cue.frame).unwrap_or(i64::MAX), BEAT) else {
                continue;
            };
            let Ok(len) = Beat::ratio(HELD as i64, BEAT) else {
                continue;
            };
            let far = if cue.hit.far.is_finite() {
                cue.hit.far.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let loud = if cue.hit.loud.is_finite() {
                cue.hit.loud.clamp(0.0, 1.0)
            } else {
                1.0
            };
            let vel = (loud * (1.0 - 0.8 * far)).max(0.02);
            let high = if cue.hit.high.is_finite() {
                cue.hit.high.clamp(0.0, 1.0)
            } else {
                0.5
            };
            match self.nodes.get(cue.chair) {
                Some(Node::Drums(node)) => {
                    let Some(drum) = Drum::ALL.get(usize::from(cue.hit.drum)) else {
                        continue;
                    };
                    let stroke = Stroke::of(*drum).tuned((high - 0.5) * 4.0);
                    let note = Note::new(at, len, stroke).velocity(vel).id(NoteId(cue.id));
                    s.note(*node, note);
                }
                Some(Node::Kettles(node, count)) if cue.hit.drum < *count => {
                    let piece = Piece {
                        piece: cue.hit.drum,
                        tune: (high - 0.5) * 4.0,
                    };
                    let note = Note::new(at, len, piece).velocity(vel).id(NoteId(cue.id));
                    s.note(*node, note);
                }
                Some(Node::Keys(node)) => {
                    let note = Note::new(at, len, Tone::at(cue.pitch))
                        .velocity(vel)
                        .id(NoteId(cue.id));
                    s.note(*node, note);
                }
                Some(Node::Tines(node)) => {
                    let key = Keyed {
                        pitch: cue.pitch,
                        touch: dsp::Keystroke::Note,
                    };
                    let note = Note::new(at, len, key).velocity(vel).id(NoteId(cue.id));
                    s.note(*node, note);
                }
                Some(Node::Harpsichord(node)) => {
                    let key = Keyed {
                        pitch: cue.pitch,
                        touch: dsp::Keystroke::Note,
                    };
                    let note = Note::new(at, len, key).velocity(vel).id(NoteId(cue.id));
                    s.note(*node, note);
                }
                _ => {}
            }
        }
        let Ok(song) = s.build() else {
            self.dirty = false;
            return;
        };
        let at = EngineFrame(self.told.frames.load(Ordering::Acquire));
        // (Refused for want of room: it is sent at the next frame.)
        if host.continue_at(&song, at).is_ok() {
            (self.dirty, self.fresh) = (false, false);
            // Each chair's side is its newest hit's.
            for cue in &self.cues {
                let pan = cue.hit.pan;
                if let Some(word) = self.words.get(cue.chair)
                    && pan.is_finite()
                    && !cue.counted
                {
                    word.set(0.5 + 0.5 * pan.clamp(-1.0, 1.0));
                }
            }
        }
    }

    /// Once a frame: what has sounded is counted, what has rung out is
    /// let go, and what the engine handed back is freed.
    pub fn frame(&mut self) {
        if let Some(host) = &mut self.host {
            host.drain();
        }
        let played = self.played();
        let base = self.told.base.load(Ordering::Acquire);
        for cue in &mut self.cues {
            if !cue.counted && cue.frame < played {
                cue.counted = true;
                if let Some(last) = self.last.get_mut(cue.chair) {
                    *last = Some((cue.frame.wrapping_add(base), cue.asked));
                }
                if let Some(count) = self.count.get_mut(cue.chair) {
                    *count += 1;
                }
                if let Some(m) = cue.mark {
                    if self.spent.len() >= MARKS {
                        self.spent.pop_front();
                    }
                    self.spent.push_back(m);
                }
            }
        }
        self.cues.retain(|c| c.frame + KEPT > played);
        if self.dirty || self.fresh {
            self.dirty = true;
            self.flush();
        }
    }

    /// When a hit on `chair` last sounded and when it was asked for, as
    /// clock frames.
    pub fn sounded(&self, chair: usize) -> Option<(u64, u64)> {
        let played = self.played();
        let base = self.told.base.load(Ordering::Acquire);
        let newest = (self.cues.iter())
            .filter(|c| c.chair == chair && c.frame < played)
            .max_by_key(|c| c.frame)
            .map(|c| (c.frame.wrapping_add(base), c.asked));
        newest.or_else(|| self.last.get(chair).copied().flatten())
    }

    pub fn heard(&self, chair: usize) -> u64 {
        self.count.get(chair).copied().unwrap_or(0)
    }
}
