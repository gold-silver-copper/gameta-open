//! The typed front end: material on a deck, cut into slices, worked into
//! phrases of plays, and written into a song.
//!
//! A reel's material has its own clock ([`TapeBeat`]: the beats it was
//! played in), never the song's: a break performed at 120 bpm and placed in
//! a 170 bpm song is cut on its own sixteenths and fitted to the song's by
//! speed (the pitch rises, as a record's) or by grains (it does not). Its
//! strokes are the notes that were written to perform it, so a slice starts
//! where its stroke is (swing and all) and is named by what was struck on
//! it: the greatest of its strokes' names (`L: Ord`, weakest first).
//!
//! Every operation is pure and refuses what it cannot do by name
//! ([`TapeError`]): a play is addressed by the step it starts on (which no
//! other operation moves), a slice by its place in the ground, and nothing
//! out of range is ever done silently. Nothing here is global: a
//! material's name is its deck's, a play's grain seed its deck's and its
//! place's, so the same song built twice is the same song.

use crate::tape::TapeError;
use crate::tape::deck::{Deck, MOST_TAKE};
use crate::tape::path::Path;
use crate::tape::reel::{Reel, Span, TapeFrame};
use crate::tape::take::{Bends, Brake, Choke, Cloud, Cut, Dir, Edges, Gate, Glide, Is, MOST_FALL};
use crate::tape::take::{MOST_PITCH, MOST_SPEED, Motion, Play, Reader, Speed, Strokes, Take};
use crate::song::{Beat, Curve, Db, Lineage, NodeId, NodeRef, Note, SongBuilder, TempoMap};
use std::num::NonZeroU32;
use std::sync::Arc;

/// A beat of a reel's material, on the clock it was performed to: not a
/// beat of the song it is played in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TapeBeat(Beat);

impl TapeBeat {
    pub const ZERO: TapeBeat = TapeBeat(Beat::ZERO);

    pub const fn new(b: Beat) -> TapeBeat {
        TapeBeat(b)
    }

    /// `n` sixteenths of the material.
    pub const fn sixteenths(n: i64) -> TapeBeat {
        TapeBeat(Beat::parts::<4>(n))
    }

    pub fn beat(self) -> Beat {
        self.0
    }
}

/// How many song beats a beat of the material is performed over (5/4: at
/// four fifths of the song's tempo): a ratio above nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scale(Beat);

impl Scale {
    /// The material in the song's own beats.
    pub const SAME: Scale = Scale(Beat::whole(1));

    /// A scale of `song` beats a material beat, or refused.
    pub fn new(song: Beat) -> Result<Scale, TapeError> {
        if song > Beat::ZERO {
            Ok(Scale(song))
        } else {
            Err(TapeError::BadClock)
        }
    }
}

/// Which material a slice or a phrase is of: an identity made with its
/// material, never a number two builders could share.
#[derive(Clone, Debug)]
struct Provenance(Arc<()>);

impl PartialEq for Provenance {
    fn eq(&self, other: &Provenance) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// How much continuous tape a play may read from its chosen slice's start.
/// Count slice lengths from there in ground order, stopping at the end of
/// the ground or reel. Reversing reads the resulting span backwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// One slice per written step, following holds.
    Span,
    /// To the reel's end when forward (a sampler); like `Span` in reverse.
    Onward,
    /// A fixed number of slices, independent of holds and direction.
    Slices(NonZeroU32),
}

/// One stroke of the material: its reel frame and what it is called.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stroke<L> {
    frame: TapeFrame,
    label: L,
}

/// A reel on a deck and its clock: how its frames fall in its own beats, its
/// strokes (each with what the writer calls it), and from which song frame
/// on its frames are there to be played.
pub struct Material<L> {
    deck: NodeRef<Deck>,
    /// The builder's lineage it writes into, and its own identity.
    lineage: Lineage,
    provenance: Provenance,
    frames: u64,
    /// Frames of the material's own beats (a capture's tail lies past it).
    length: u64,
    /// Reel frames a song frame as recorded (the reel's rate over the song's).
    base: f64,
    /// The clock it was performed on, where its beat 0 is, and how many of
    /// that clock's beats one of its beats is.
    clock: TempoMap,
    origin: Beat,
    scale: Beat,
    /// The song frame its first frame is written on (a recording; none:
    /// all there from the start).
    written: Option<u64>,
    strokes: Vec<Stroke<L>>,
    /// Every play written, in order: what its heard strokes are reckoned from.
    plays: Vec<Written<L>>,
    /// The song's map, once it is written into.
    map: Option<TempoMap>,
}

/// A play as it was written: where it starts and ends (song frames), its
/// path, and what the generator is told of it.
#[derive(Clone)]
struct Written<L> {
    at: Beat,
    a: u64,
    b: u64,
    steps: u32,
    label: Option<L>,
    moves: Vec<Move>,
    path: Path,
    velocity: f32,
}

/// A stretch of a material as a slice: where it starts (its stroke, or its
/// line where nothing is struck near it), where it ends, the beat it
/// stands for, the strongest thing struck on it, and the material it is of.
#[derive(Debug, Clone, PartialEq)]
pub struct Slice<L> {
    of: Provenance,
    pub span: Span,
    pub beat: TapeBeat,
    pub label: Option<L>,
}

/// What a song made by a capture holds: the reel, its clock (the captured
/// song's own map, the reel's frame 0 at its beat `origin`), and its frames
/// of material (past them, its tail). (A copy is of the same reel.)
#[derive(Clone)]
pub struct Captured {
    pub(crate) reel: Arc<Reel>,
    pub(crate) clock: TempoMap,
    pub(crate) origin: Beat,
    pub(crate) length: u64,
}

impl Captured {
    pub fn reel(&self) -> &Arc<Reel> {
        &self.reel
    }
}

/// The reel frame `at` is on a clock whose beat `origin` is the reel's frame 0.
fn on_clock(
    clock: &TempoMap,
    origin: Beat,
    scale: Beat,
    at: TapeBeat,
) -> Result<TapeFrame, TapeError> {
    let b = origin.checked_add(at.0.checked_mul(scale)?)?;
    let (f, o) = (clock.frame(b)?.0, clock.frame(origin)?.0);
    Ok(TapeFrame(f.saturating_sub(o)))
}

/// Strokes laid on a clock, every one inside `frames`, in order; or refused.
fn laid<L: Copy>(
    clock: &TempoMap,
    origin: Beat,
    scale: Beat,
    frames: u64,
    strokes: impl IntoIterator<Item = (TapeBeat, L)>,
) -> Result<Vec<Stroke<L>>, TapeError> {
    let mut out = Vec::new();
    for (beat, label) in strokes {
        let frame = on_clock(clock, origin, scale, beat)?;
        if frame.0 >= frames {
            return Err(TapeError::Outside {
                from: frame,
                to: frame,
                frames,
            });
        }
        out.push(Stroke { frame, label });
    }
    out.sort_by_key(|s| s.frame);
    Ok(out)
}

/// A grain seed of a deck and a place: the same for the same play of the
/// same song, however many songs were built before it.
fn seed(deck: NodeId, at: Beat, step: u32, slice: usize) -> u64 {
    let mut x = u64::from(deck.0) << 32 ^ u64::from(step);
    for v in [at.num() as u64, u64::from(at.den()), slice as u64] {
        x = (x ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
    }
    x
}

impl<L: Copy + Ord> Material<L> {
    /// A deck recording its inputs inside the song from song beat `from`,
    /// `length` beats of material performed `scale` song beats to a beat,
    /// struck as `strokes` say (their beats of the material, and names).
    /// The recording is the deck's note over that span; wire what it
    /// records into the deck's two inputs ([`Material::deck`]). Refused,
    /// adding nothing, for a take longer than [`MOST_TAKE`] frames or a
    /// stroke past it.
    pub fn record(
        s: &mut SongBuilder,
        from: Beat,
        scale: Scale,
        length: TapeBeat,
        strokes: impl IntoIterator<Item = (TapeBeat, L)>,
    ) -> Result<Material<L>, TapeError> {
        if length.0 <= Beat::ZERO {
            return Err(TapeError::BadClock);
        }
        let map = s.map().clone();
        let len = length.0.checked_mul(scale.0)?;
        let to = from.checked_add(len)?;
        let (a, b) = (map.frame(from)?.0, map.frame(to)?.0);
        let frames = b - a;
        let take = u32::try_from(frames)
            .ok()
            .filter(|f| *f <= MOST_TAKE)
            .ok_or(TapeError::TooLong { frames })?;
        let strokes = laid(&map, from, scale.0, frames, strokes)?;
        let deck = s.add(Deck::recording(take));
        s.note(deck, Note::new(from, len, Take(Is::Record)));
        Ok(Material {
            deck,
            frames,
            length: frames,
            base: 1.0,
            clock: map,
            origin: from,
            scale: scale.0,
            written: Some(a),
            strokes,
            plays: Vec::new(),
            map: None,
            lineage: s.lineage().clone(),
            provenance: Provenance(Arc::new(())),
        })
    }

    /// A deck playing `reel`, its material on `clock` (a map at the reel's
    /// rate; the reel's frame 0 at its beat 0), struck as `strokes` say.
    pub fn given(
        s: &mut SongBuilder,
        reel: Arc<Reel>,
        clock: TempoMap,
        strokes: impl IntoIterator<Item = (TapeBeat, L)>,
    ) -> Result<Material<L>, TapeError> {
        let frames = reel.frames();
        Material::placed(s, reel, clock, Beat::ZERO, frames, strokes)
    }

    /// A deck playing what [`crate::tape::capture`] took of a song: on that song's
    /// own clock (a tempo change in it cut where it was), struck as
    /// `strokes` say (beats from the capture's start); its tail plays on
    /// past its last slice.
    pub fn captured(
        s: &mut SongBuilder,
        taken: &Captured,
        strokes: impl IntoIterator<Item = (TapeBeat, L)>,
    ) -> Result<Material<L>, TapeError> {
        let (reel, clock) = (taken.reel.clone(), taken.clock.clone());
        Material::placed(s, reel, clock, taken.origin, taken.length, strokes)
    }

    fn placed(
        s: &mut SongBuilder,
        reel: Arc<Reel>,
        clock: TempoMap,
        origin: Beat,
        length: u64,
        strokes: impl IntoIterator<Item = (TapeBeat, L)>,
    ) -> Result<Material<L>, TapeError> {
        if clock.rate() != reel.rate() {
            return Err(TapeError::BadClock);
        }
        let frames = reel.frames();
        let strokes = laid(&clock, origin, Beat::whole(1), frames, strokes)?;
        let base = f64::from(reel.rate()) / f64::from(s.map().rate());
        let deck = s.add(Deck::playing(reel));
        Ok(Material {
            deck,
            frames,
            length: length.min(frames),
            base,
            clock,
            origin,
            scale: Beat::whole(1),
            written: None,
            strokes,
            plays: Vec::new(),
            map: None,
            lineage: s.lineage().clone(),
            provenance: Provenance(Arc::new(())),
        })
    }

    /// The deck: wire into it what a recording records, and its outputs out.
    pub fn deck(&self) -> NodeRef<Deck> {
        self.deck
    }

    /// Its frames.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// The song beat a beat of the material is performed on (a recording's:
    /// where to write the notes it records).
    pub fn song_beat(&self, at: TapeBeat) -> Result<Beat, TapeError> {
        Ok(self.origin.checked_add(at.0.checked_mul(self.scale)?)?)
    }

    /// The reel frame of a beat of the material.
    pub fn frame(&self, at: TapeBeat) -> Result<TapeFrame, TapeError> {
        on_clock(&self.clock, self.origin, self.scale, at)
    }

    /// The material cut on a grid of `step` beats: slice `i` stands for beat
    /// `i * step` and starts on the first stroke within half a step after its
    /// line (a swung stroke is late, never early), else on its line; it
    /// ends where the next starts (the last at the reel's end, its tail
    /// and all). Refused for no step, or one so fine that two lines fall
    /// on one frame.
    pub fn grid(&self, step: TapeBeat) -> Result<Vec<Slice<L>>, TapeError> {
        if step.0 <= Beat::ZERO {
            return Err(TapeError::BadClock);
        }
        let mut lines: Vec<(TapeFrame, TapeBeat)> = Vec::new();
        let mut k = 0i64;
        loop {
            let at = TapeBeat(step.0.checked_mul(Beat::whole(k))?);
            let f = self.frame(at)?;
            if f.0 >= self.length {
                break;
            }
            let half = self.frame(TapeBeat(
                at.0.checked_add(step.0.checked_div(Beat::whole(2))?)?,
            ))?;
            let start = (self.strokes.iter())
                .map(|s| s.frame)
                .find(|s| *s >= f && *s < half)
                .unwrap_or(f);
            if lines.last().is_some_and(|(l, _)| *l >= start) {
                return Err(TapeError::GridTooFine);
            }
            lines.push((start, at));
            k += 1;
        }
        Ok(self.slices(&lines))
    }

    /// One slice from beat `from` to beat `to` of the material (material
    /// with no grid of its own: a phrase, a hit), or refused.
    pub fn slice(&self, from: TapeBeat, to: TapeBeat) -> Result<Slice<L>, TapeError> {
        let span = Span::within(self.frame(from)?, self.frame(to)?, self.frames)?;
        let label = self.label(span);
        Ok(Slice {
            of: self.provenance.clone(),
            span,
            beat: from,
            label,
        })
    }

    /// The strongest stroke inside `span`.
    fn label(&self, span: Span) -> Option<L> {
        (self.strokes.iter())
            .filter(|s| s.frame >= span.from() && s.frame < span.to())
            .map(|s| s.label)
            .max()
    }

    /// Slices from starts (ascending), each to the next.
    fn slices(&self, lines: &[(TapeFrame, TapeBeat)]) -> Vec<Slice<L>> {
        let mut out = Vec::new();
        for (i, (from, beat)) in lines.iter().enumerate() {
            let to = lines.get(i + 1).map_or(TapeFrame(self.frames), |(t, _)| *t);
            let Ok(span) = Span::within(*from, to, self.frames) else {
                continue;
            };
            out.push(Slice {
                of: self.provenance.clone(),
                span,
                beat: *beat,
                label: self.label(span),
            });
        }
        out
    }

    /// The phrase that plays `slices` in order, each one step, as the uncut
    /// tape would, each play reading as `reach` says: the ground every cut
    /// of it is measured against. Refused for a slice of another material,
    /// or none.
    pub fn straight(&self, slices: &[Slice<L>], reach: Reach) -> Result<Phrase<L>, TapeError> {
        if slices.is_empty() {
            return Err(TapeError::NoSlice { slice: 0 });
        }
        if slices.iter().any(|s| s.of != self.provenance) {
            return Err(TapeError::OtherReel);
        }
        let plays = (0..slices.len())
            .filter_map(|i| {
                let s = slices.get(i)?;
                Some(Item {
                    cut: Cut::of(s.span),
                    step: i as u32,
                    steps: 1,
                    slice: i,
                    reach,
                    velocity: 1.0,
                    moves: Vec::new(),
                    gain: None,
                })
            })
            .collect();
        Ok(Phrase {
            of: self.provenance.clone(),
            ground: slices.to_vec(),
            plays,
        })
    }

    /// The surviving plays as (step, duration in steps, cut), with their
    /// reads placed on this reel. Song-clock checks still happen at write.
    pub fn cuts<'a>(
        &'a self,
        phrase: &'a Phrase<L>,
    ) -> impl Iterator<Item = Result<(u32, u32, Cut), TapeError>> + 'a {
        let mut prefix = Vec::new();
        phrase.plays.iter().map(move |p| {
            if phrase.of != self.provenance {
                return Err(TapeError::OtherReel);
            }
            let (_, cut) = phrase.placed(p, self.frames, &mut prefix)?;
            Ok((p.step, p.steps, cut))
        })
    }

    /// Writes `phrase` into the song from song beat `at`, each of its steps
    /// `step` song beats. Refused, writing nothing, if it is of another
    /// material or the builder is of another song, if `step` is no length
    /// or a play would last no frame, if a play reads material not yet
    /// recorded when it starts, is pitched past [`MOST_PITCH`] on a stroke,
    /// reads faster than a head can ([`MOST_SPEED`]), has strokes that fall
    /// on one frame or on its end, or would be cut by a later play of its
    /// choke group that ends before it (a seek between their ends would
    /// bring it back). What the plays sound is [`Material::heard`].
    pub fn write(
        &mut self,
        s: &mut SongBuilder,
        at: Beat,
        step: Beat,
        phrase: &Phrase<L>,
    ) -> Result<(), TapeError> {
        if phrase.of != self.provenance {
            return Err(TapeError::OtherReel);
        }
        if s.lineage() != &self.lineage {
            return Err(TapeError::OtherSong);
        }
        if step <= Beat::ZERO {
            return Err(TapeError::BadClock);
        }
        let map = s.map().clone();
        let mut notes = Vec::new();
        let mut plays = self.plays.clone();
        let mut prefix = Vec::new();
        for p in &phrase.plays {
            let (slice, cut) = phrase.placed(p, self.frames, &mut prefix)?;
            let start = at.checked_add(step.checked_mul(Beat::whole(i64::from(p.step)))?)?;
            let len = step.checked_mul(Beat::whole(i64::from(p.steps)))?;
            let (a, b) = (map.frame(start)?.0, map.frame(start.checked_add(len)?)?.0);
            let gesture = b
                .checked_sub(a)
                .filter(|g| *g > 0)
                .ok_or(TapeError::BadClock)?;
            if !cut.strokes.distinct(gesture) {
                return Err(TapeError::StrokesCollide { at: start });
            }
            // The fit: a beat of the material to a beat of the song.
            let material = self.clock.frames_per_beat(self.song_beat(slice.beat)?)?;
            let song = map.frames_per_beat(start)?;
            // (Reel frames a song frame: the clock's frames are the reel's.)
            let fit = self.scale.to_f64() * (material / song) / self.base;
            let play = Play {
                cut,
                base: self.base,
                fit,
                seed: seed(self.deck.id(), start, p.step, p.slice),
            };
            if !cut.legal() {
                return Err(TapeError::BadPitch);
            }
            if play.fastest() > MOST_SPEED || !play.legal() {
                return Err(TapeError::TooFast { at: start });
            }
            let path = Path::new(play, gesture, 0.0);
            if let Some(first) = self.written {
                let reach = path_reach(&path);
                if a < first || ((a - first) as f64) < reach {
                    return Err(TapeError::NotYetRecorded { at: start });
                }
            }
            if let Choke::Group(g) = cut.choke {
                for o in &plays {
                    // (Of two plays of a group that meet, the later must
                    // not end first: it cuts the earlier for good.)
                    let (oa, ob) = (o.a, o.b);
                    let meet = o.path.cut().choke == Choke::Group(g) && oa < b && a < ob;
                    if meet && ((a >= oa && b < ob) || (oa > a && ob < b)) {
                        return Err(TapeError::ChokedLonger { at: start });
                    }
                }
            }
            let mut note = Note::new(start, len, Take(Is::Play(play))).velocity(p.velocity);
            if let Some(gain) = p.gain.clone() {
                note = note.curve(Deck::GAIN, gain);
            }
            notes.push(note);
            plays.push(Written {
                at: start,
                a,
                b,
                steps: p.steps,
                label: slice.label,
                moves: p.moves.clone(),
                path,
                velocity: p.velocity,
            });
        }
        for n in notes {
            s.note(self.deck, n);
        }
        self.plays = plays;
        self.map = Some(map);
        Ok(())
    }

    /// What every play written so far sounds, in the order written: the
    /// strokes of the material its head passes, each where the song's map
    /// puts it (a song beat, to a 192nd), how loud (its velocity, gate and
    /// brake), on which stroke of the play; none after a later play of its
    /// choke group has started (it is cut), none for a play cut to
    /// silence, gated shut or at no velocity. A play in grains reads its
    /// strokes where its head crosses them, but its grains spread them: its
    /// strokes are nominal ([`Sounded::nominal`]).
    pub fn heard(&self) -> Vec<Heard<L>> {
        let Some(map) = &self.map else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (i, w) in self.plays.iter().enumerate() {
            let cut = *w.path.cut();
            // (Cut where the next play of its group starts.)
            let until = match cut.choke {
                Choke::Group(g) => (self.plays.iter().enumerate())
                    .filter(|(j, o)| {
                        o.path.cut().choke == Choke::Group(g)
                            && (o.a > w.a || (o.a == w.a && *j > i))
                            && o.a < w.b
                    })
                    .map(|(_, o)| o.a)
                    .min()
                    .unwrap_or(w.b),
                Choke::Layer => w.b,
            };
            let sounds = if cut.mute || w.velocity == 0.0 || cut.gate.shut() {
                Vec::new()
            } else {
                self.sounded(&w.path, map, w.at, w.a, until, w.velocity)
            };
            out.push(Heard {
                at: w.at,
                steps: w.steps,
                label: w.label,
                moves: w.moves.clone(),
                sounds,
                cut,
            });
        }
        out
    }

    /// The strokes a play's head passes from its start (song frame `a`, beat
    /// `start`) to song frame `until`.
    fn sounded(
        &self,
        path: &Path,
        map: &TempoMap,
        start: Beat,
        a: u64,
        until: u64,
        v: f32,
    ) -> Vec<Sounded<L>> {
        let cut = *path.cut();
        let nominal = matches!(cut.motion, Motion::Grains(_));
        let (from, to) = (cut.span.from().0 as f64, cut.span.to().0 as f64);
        let end = path.gesture.min(until.saturating_sub(a));
        let mut out = Vec::new();
        let mut was: Option<(u16, f64)> = None;
        let mut g = 0u64;
        while g < end {
            let (k, _) = path.stroke(g);
            let now = path.head(g as f64);
            for s in &self.strokes {
                let f = s.frame.0 as f64;
                let crossed = match was {
                    // (Passed on the way here, either way.)
                    Some((wk, w)) if wk == k => (w < f && f <= now) || (now <= f && f < w),
                    // (A stroke begun on it.)
                    _ => (f - now).abs() < 0.5,
                };
                if !(crossed && f >= from && f < to) {
                    continue;
                }
                let x = path.x(g as f64);
                let mut level = f64::from(v) * cut.gate.at(g, path.gesture, 0.0);
                if let Speed::Brake(_) = cut.speed {
                    level *= (1.0 - x).clamp(0.0, 1.0);
                }
                if level > 0.0 {
                    out.push(Sounded {
                        at: beat_at(map, start, a + g),
                        stroke: k,
                        label: s.label,
                        level: level as f32,
                        nominal,
                    });
                }
            }
            was = Some((k, now));
            // (Every sixteenth frame, every stroke's start, and the last frame.)
            let next = path.next(k).unwrap_or(u64::MAX);
            let mut after = (g + 16).min(next);
            if after >= end && g + 1 < end {
                after = end - 1;
            }
            g = after;
        }
        out
    }
}

/// The song beat (to a 192nd) whose frame is nearest song frame `frame`, at
/// or after `start`: through the map, a tempo change and all.
fn beat_at(map: &TempoMap, start: Beat, frame: u64) -> Beat {
    let at = |k: i64| {
        Beat::ratio(k, 192)
            .and_then(|o| start.checked_add(o))
            .and_then(|b| map.frame(b))
            .map(|f| f.0)
    };
    let (mut lo, mut hi) = (0i64, 1i64);
    while at(hi).is_ok_and(|f| f <= frame) && hi < 1 << 40 {
        hi *= 2;
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if at(mid).is_ok_and(|f| f <= frame) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let near = match (at(lo), at(hi)) {
        (Ok(l), Ok(h)) if h.abs_diff(frame) < l.abs_diff(frame) => hi,
        _ => lo,
    };
    Beat::ratio(near, 192)
        .and_then(|o| start.checked_add(o))
        .unwrap_or(start)
}

/// How far a play's head reads into its reel over its gesture (the end it
/// reaches furthest along its reading, a reader's wing past it).
fn path_reach(path: &Path) -> f64 {
    let mut most = path.start();
    let mut g = 0u64;
    while g <= path.gesture {
        most = most.max(path.head(g as f64));
        g += 64;
    }
    most.max(path.head(path.gesture as f64)) + 1.0
}

/// A stroke of the material a play sounds: where in the song, on which of
/// the play's strokes, what it is, how loud (0..1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sounded<L> {
    pub at: Beat,
    pub stroke: u16,
    pub label: L,
    pub level: f32,
    /// Where the head crosses it, in a play whose grains spread it: a cue,
    /// not a stroke heard on that frame.
    pub nominal: bool,
}

/// What an operation did to a play, with what it did: what the rest of the
/// band answers (a bass that stops where the tape stops, a kick under a
/// drill).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Move {
    /// It reads another slice of the ground than its step's (borrowed, or swapped).
    Take {
        slice: usize,
    },
    /// It lasts this many steps.
    Hold {
        steps: u32,
    },
    Reverse,
    Pitch {
        semis: f32,
    },
    /// Struck again: its strokes, `fall` semitones a stroke.
    Strike {
        strokes: Strokes,
        fall: f32,
    },
    /// Braked to a stop: silence at its end.
    Stop(Brake),
    /// Only so much of a brake.
    Part {
        from: f32,
        to: f32,
    },
    Bend(Bends),
    Glide(Glide),
    Grains(Cloud),
    Gate(Gate),
    /// Cut to silence.
    Rest,
    Layer,
    Choke {
        group: u8,
    },
    Velocity {
        v: f32,
    },
    /// Its level moved over it.
    Gain,
    Edges(Edges),
    Reader(Reader),
    Reach(Reach),
}

/// One play of a phrase as it was written: where it starts in the song, its
/// steps, what was struck on the slice it starts on, what was done to it,
/// the strokes it sounds, and the cut. What the rest of the band answers.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard<L> {
    pub at: Beat,
    pub steps: u32,
    pub label: Option<L>,
    pub moves: Vec<Move>,
    pub sounds: Vec<Sounded<L>>,
    pub cut: Cut,
}

impl<L> Heard<L> {
    /// Whether it sounds a stroke at all (not cut to silence, gated shut,
    /// at no velocity, or reading past every stroke).
    pub fn sounds(&self) -> bool {
        !self.sounds.is_empty()
    }

    /// Whether the tape stops in it.
    pub fn stops(&self) -> bool {
        self.moves.iter().any(|m| matches!(m, Move::Stop(_)))
    }
}

/// One play of a phrase: a cut, the step it starts on and how many it
/// lasts, the slice of the ground it reads from, how hard, what was done.
#[derive(Debug, Clone, PartialEq)]
struct Item {
    cut: Cut,
    step: u32,
    steps: u32,
    slice: usize,
    reach: Reach,
    velocity: f32,
    moves: Vec<Move>,
    /// Its own level over it (dB, beats from its start): writing, kept dry.
    gain: Option<Curve<Db>>,
}

/// A run of plays, one after another over a ground (the slices the uncut
/// tape plays a step each), each addressed by the step it starts on.
/// [`Reach`] determines what each play reads, [`Phrase::hold`] how long it lasts.
/// Every operation returns a new phrase and notes the move it made
/// on the play ([`Heard::moves`]), or refuses by name.
#[derive(Debug, Clone, PartialEq)]
pub struct Phrase<L> {
    of: Provenance,
    ground: Vec<Slice<L>>,
    plays: Vec<Item>,
}

impl<L: Copy> Phrase<L> {
    /// Steps it lasts.
    pub fn steps(&self) -> u32 {
        self.plays.iter().map(|i| i.steps).sum()
    }

    /// Its plays: the step each starts on, its steps, and the name of the
    /// slice it reads from.
    pub fn plays(&self) -> Vec<(u32, u32, Option<L>)> {
        (self.plays.iter())
            .map(|i| {
                (
                    i.step,
                    i.steps,
                    self.ground.get(i.slice).and_then(|s| s.label),
                )
            })
            .collect()
    }

    fn placed(
        &self,
        it: &Item,
        frames: u64,
        prefix: &mut Vec<u128>,
    ) -> Result<(&Slice<L>, Cut), TapeError> {
        let slice = self
            .ground
            .get(it.slice)
            .ok_or(TapeError::NoSlice { slice: it.slice })?;
        let from = slice.span.from();
        // Chopped slices contribute lengths, not endpoints: the next slice
        // may lie before this one or bars after it.
        let mut cut = it.cut;
        let to = match it.reach {
            Reach::Onward if cut.dir == Dir::Forward => frames,
            Reach::Span | Reach::Onward => self
                .ground
                .iter()
                .skip(it.slice)
                .take(it.steps as usize)
                .fold(from.0, |to, s| to.saturating_add(s.span.frames()))
                .min(frames),
            Reach::Slices(n) => {
                // Holds partition the steps; fixed reads can each cover the
                // whole ground. Index their lengths once, only if needed.
                if prefix.is_empty() {
                    prefix.reserve_exact(self.ground.len() + 1);
                    let mut total = 0;
                    prefix.push(total);
                    for s in &self.ground {
                        total += u128::from(s.span.frames());
                        prefix.push(total);
                    }
                }
                let end = it
                    .slice
                    .saturating_add(n.get() as usize)
                    .min(self.ground.len());
                let at = |slice: usize| prefix.get(slice).ok_or(TapeError::NoSlice { slice });
                let length = at(end)? - at(it.slice)?;
                (u128::from(from.0) + length).min(u128::from(frames)) as u64
            }
        };
        cut.span = Span::within(from, TapeFrame(to), frames)?;
        Ok((slice, cut))
    }

    /// The play starting on `step`, changed by `f` (refused if it refuses),
    /// noting `m`.
    fn at(
        mut self,
        step: u32,
        m: Move,
        f: impl FnOnce(&mut Item) -> Result<(), TapeError>,
    ) -> Result<Phrase<L>, TapeError> {
        let it = (self.plays.iter_mut())
            .find(|p| p.step == step)
            .ok_or(TapeError::NoPlayAt { step })?;
        f(it)?;
        it.moves.push(m);
        Ok(self)
    }

    /// The play on `step` reads from slice `slice` of the ground instead (a
    /// beat borrowed, a drum put on a weak sixteenth).
    pub fn take(self, step: u32, slice: usize) -> Result<Phrase<L>, TapeError> {
        if slice >= self.ground.len() {
            return Err(TapeError::NoSlice { slice });
        }
        self.at(step, Move::Take { slice }, |it| {
            it.slice = slice;
            Ok(())
        })
    }

    /// The plays on steps `a` and `b` swap what they read.
    pub fn swap(self, a: u32, b: u32) -> Result<Phrase<L>, TapeError> {
        let read = |s: u32| {
            (self.plays.iter())
                .find(|p| p.step == s)
                .map(|p| p.slice)
                .ok_or(TapeError::NoPlayAt { step: s })
        };
        let (sa, sb) = (read(a)?, read(b)?);
        self.take(a, sb)?.take(b, sa)
    }

    /// The play on `step` held for exactly `n` steps, taking the place of
    /// the plays starting inside them; refused where one of those would
    /// reach past them, or they pass the phrase's end.
    pub fn hold(mut self, step: u32, n: u32) -> Result<Phrase<L>, TapeError> {
        let i = (self.plays.iter())
            .position(|p| p.step == step)
            .ok_or(TapeError::NoPlayAt { step })?;
        let end = step
            .checked_add(n)
            .filter(|_| n > 0)
            .ok_or(TapeError::HoldSplits { step })?;
        if end > self.steps() {
            return Err(TapeError::HoldSplits { step });
        }
        let inside = (self.plays.iter().skip(i))
            .take_while(|p| p.step < end)
            .count();
        let last = self
            .plays
            .get(i + inside - 1)
            .ok_or(TapeError::HoldSplits { step })?;
        if last.step + last.steps != end {
            return Err(TapeError::HoldSplits { step });
        }
        let mut held = self
            .plays
            .get(i)
            .cloned()
            .ok_or(TapeError::NoPlayAt { step })?;
        held.steps = n;
        held.moves.push(Move::Hold { steps: held.steps });
        self.plays.splice(i..i + inside, [held]);
        Ok(self)
    }

    /// The play on `step` backwards: from its end back to its stroke.
    pub fn reverse(self, step: u32) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Reverse, |it| {
            it.cut.dir = Dir::Reverse;
            Ok(())
        })
    }

    /// The play on `step` `semis` semitones off (as a tape: faster or
    /// slower), its own pitch staying inside [`MOST_PITCH`].
    pub fn pitch(self, step: u32, semis: f32) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Pitch { semis }, |it| {
            let p = it.cut.pitch + semis;
            let last = p + it.cut.fall * f32::from(it.cut.strokes.count() - 1);
            if !p.is_finite() || p.abs() > MOST_PITCH || last.abs() > MOST_PITCH {
                return Err(TapeError::BadPitch);
            }
            it.cut.pitch = p;
            Ok(())
        })
    }

    /// The play on `step` struck as `strokes` say over its steps, each
    /// stroke `fall` semitones under the one before (a stutter, a drill).
    pub fn strike(self, step: u32, strokes: Strokes, fall: f32) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Strike { strokes, fall }, |it| {
            let last = it.cut.pitch + fall * f32::from(strokes.count() - 1);
            if !fall.is_finite() || fall.abs() > MOST_FALL || last.abs() > MOST_PITCH {
                return Err(TapeError::BadPitch);
            }
            it.cut.strokes = strokes;
            it.cut.fall = fall;
            Ok(())
        })
    }

    /// The play on `step` braked to a stop over its steps, into silence.
    pub fn brake(self, step: u32, brake: Brake) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Stop(brake), |it| {
            it.cut.speed = Speed::Brake(brake);
            Ok(())
        })
    }

    /// The play on `step`, a moving head of one stroke, only this part of its
    /// gesture (from and to, 0..1): what a tape stop, a scratch or a dive
    /// sounds cut out of it, or heard backwards (a tape run up from its stop)
    /// where `to` comes before `from`.
    pub fn part(self, step: u32, from: f32, to: f32) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Part { from, to }, |it| {
            let inside = |x: f32| (0.0..=1.0).contains(&x);
            let moves = it.cut.speed != Speed::Steady && it.cut.strokes.count() == 1;
            if !moves || !inside(from) || !inside(to) || from == to {
                return Err(TapeError::BadSpeed);
            }
            it.cut.part = (from, to);
            Ok(())
        })
    }

    /// The play on `step` reads `slice` of its material, not the ground's,
    /// however many steps it lasts.
    pub fn read(mut self, step: u32, slice: Slice<L>) -> Result<Phrase<L>, TapeError> {
        if slice.of != self.of {
            return Err(TapeError::OtherReel);
        }
        let own = self.ground.len();
        self.ground.push(slice);
        self.at(step, Move::Take { slice: own }, |it| {
            it.slice = own;
            it.reach = Reach::Slices(NonZeroU32::MIN);
            Ok(())
        })
    }

    /// The play on `step`'s speed bent through `bends`.
    pub fn bend(self, step: u32, bends: Bends) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Bend(bends), |it| {
            it.cut.speed = Speed::Bend(bends);
            Ok(())
        })
    }

    /// The play on `step`'s pitch moved through `glide` (semitones).
    pub fn glide(self, step: u32, glide: Glide) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Glide(glide), |it| {
            it.cut.speed = Speed::Glide(glide);
            Ok(())
        })
    }

    /// The play on `step` in grains: its head crosses the tape at the play's
    /// speed, the grains read at the material's own pitch (plus the cloud's).
    pub fn grains(self, step: u32, cloud: Cloud) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Grains(cloud), |it| {
            it.cut.motion = Motion::Grains(cloud);
            Ok(())
        })
    }

    /// The play on `step` cut by `gate`.
    pub fn gate(self, step: u32, gate: Gate) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Gate(gate), |it| {
            it.cut.gate = gate;
            Ok(())
        })
    }

    /// The play on `step` cut to silence: it takes its group's gain, and
    /// nothing plays for its steps.
    pub fn rest(self, step: u32) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Rest, |it| {
            it.cut.mute = true;
            Ok(())
        })
    }

    /// The play on `step` this loud (0..=1).
    pub fn velocity(self, step: u32, v: f32) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Velocity { v }, |it| {
            if !(0.0..=1.0).contains(&v) {
                return Err(TapeError::BadLevel);
            }
            it.velocity = v;
            Ok(())
        })
    }

    /// The play on `step`'s own level over it (dB; beats from its start):
    /// its `GAIN`, for it alone.
    pub fn gain(self, step: u32, curve: Curve<Db>) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Gain, |it| {
            it.gain = Some(curve);
            Ok(())
        })
    }

    /// The play on `step`'s edges.
    pub fn edges(self, step: u32, edges: Edges) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Edges(edges), |it| {
            it.cut.edges = edges;
            Ok(())
        })
    }

    /// The play on `step` read by `reader`.
    pub fn reader(self, step: u32, reader: Reader) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Reader(reader), |it| {
            it.cut.reader = reader;
            Ok(())
        })
    }

    /// The play on `step` layered over what sounds (it hands over from none,
    /// and none from it).
    pub fn layer(self, step: u32) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Layer, |it| {
            it.cut.choke = Choke::Layer;
            Ok(())
        })
    }

    /// The play on `step` reading as `reach` says.
    pub fn reach(self, step: u32, reach: Reach) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Reach(reach), |it| {
            it.reach = reach;
            Ok(())
        })
    }

    /// The play on `step` in choke group `group` (every play starts in 0).
    pub fn choke(self, step: u32, group: u8) -> Result<Phrase<L>, TapeError> {
        self.at(step, Move::Choke { group }, |it| {
            it.cut.choke = Choke::Group(group);
            Ok(())
        })
    }
}
