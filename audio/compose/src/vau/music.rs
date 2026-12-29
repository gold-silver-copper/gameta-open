//! Music as a value: how long it is, and what sounds in it. Everything an
//! operator returns is one of these, so operators nest.

use super::read::At;
use super::tape::Read as Tape;
use crate::pattern::time::{Q, Refused, refuse};
use std::rc::Rc;
use synth::instruments::node::Drum;

type R<T> = Result<T, Refused>;

/// The air a note is heard through, taken from the world it was played in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    /// dB on its player's room and echo sends.
    pub room: f32,
    pub echo: f32,
    /// How much of its top is gone, 0..1.
    pub dark: f32,
}

/// What a note says of how it is played itself, `(vibrato (0 2))`: from where to
/// where, over so long, and how far into that it is begun, where it was cut.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub word: Rc<str>,
    pub from: f32,
    pub to: f32,
    pub long: Q,
    pub into: Q,
    pub by: At,
}

impl Mark {
    /// Where it is so long after its note begins.
    pub fn at(&self, after: Q) -> f32 {
        let along = (self.into.to_f64() + after.to_f64()) / self.long.to_f64().max(1e-9);
        self.from + (self.to - self.from) * along.clamp(0.0, 1.0) as f32
    }
}

/// One beat of a bass's mouth: open and shut once in every so many bars, and so
/// deep; held open that far, if in none.
pub type Swing = (Q, f32);

/// What a hand does on a skin: it bounces off the rim, cracks, stays, or only its
/// fingers touch. In the order a row of the book has its own strokes for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Palm {
    Tone,
    Slap,
    Mute,
    Tap,
}

impl Palm {
    pub fn named(w: &str) -> Option<Palm> {
        Some(match w {
            "tone" => Palm::Tone,
            "slap" => Palm::Slap,
            "mute" => Palm::Mute,
            "tap" => Palm::Tap,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Note {
        pitch: f32,
        vel: f32,
        joined: bool,
        short: bool,
        accent: bool,
        /// Semitones it moves to over its second half.
        bend: f32,
        air: Air,
        /// What it says of itself besides (nothing, almost always).
        marks: Option<Rc<Vec<Mark>>>,
    },
    Hit {
        drum: Drum,
        vel: f32,
        /// Semitones off its own tuning.
        tune: f32,
        air: Air,
    },
    /// A hand on a skin.
    Palm {
        stroke: Palm,
        vel: f32,
        /// Semitones off its own tuning.
        tune: f32,
        air: Air,
    },
    /// A head on a tape.
    Read(Box<Tape>),
    /// Noise swept up or down.
    Sweep { up: bool, vel: f32 },
    /// How a bass's mouth moves while this lasts: open and shut once in every
    /// `period` bars, so deep (0..1); held open that far, if in none.
    Sway { period: Q, depth: f32 },
    /// What its player turns while this lasts: from where to where (none: as
    /// the player has it); as a gesture, or by a note of theirs.
    Turn {
        word: Rc<str>,
        to: Option<(f32, f32)>,
        note: bool,
    },
    /// Everyone stops.
    Hush,
    /// These of the players silent, the others going on.
    Out(Rc<[Rc<str>]>),
    /// Between two sections: what these struck last is held on, and how their
    /// mouths move meanwhile, beat by beat (none: as they stay).
    /// (And whether each follows the chords, or hangs on its own.)
    Over(Rc<[(Rc<str>, bool)]>, Rc<[Swing]>),
    /// While this lasts its player joins two sections.
    Joins(Joint),
    /// A section of the song, `heat` its energy.
    /// And so many dB louder than its heat and its players make it; and how it
    /// swings, if not as the song does.
    Section {
        role: Rc<str>,
        heat: f32,
        louder: f32,
        swing: Option<f64>,
        /// How many beats apart the echo's repeats are, and how much of each the next is.
        echoes: Option<(f64, f32)>,
    },
    /// The chord a section stands on from here (its own time is not used).
    Stands(super::ground::Chord),
}

/// How a player joins two sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    /// There before the line already.
    Early,
    /// The same, out of nothing, louder and louder.
    Grown,
    /// Still in the section before.
    Late,
    /// The same, struck once, and it rings out.
    Rung,
    /// Holding what they struck there, and it dies away.
    Held,
    /// They hold on over it, and are running down: half as hard from the line on.
    Spent,
}

impl What {
    /// This note is struck, whatever it was slurred to. A slide is the way into
    /// it from the one before, and what is struck has no way in: both go, and
    /// all else it says of itself stays.
    pub fn struck(&mut self) {
        let What::Note { joined, marks, .. } = self else {
            return;
        };
        *joined = false;
        let slid = |m: &Mark| &*m.word == "slide";
        if let Some(all) = marks.as_ref().filter(|all| all.iter().any(slid)) {
            let left: Vec<Mark> = all.iter().filter(|m| !slid(m)).cloned().collect();
            *marks = (!left.is_empty()).then(|| Rc::new(left));
        }
    }
}

/// What is on a reel: told from another by its own text.
#[derive(Clone, Debug)]
pub struct Taken {
    pub name: Rc<str>,
    /// What its players' small differences are drawn by: the words it was taken
    /// by, and the how manieth other music they were by then. (Neither what is
    /// on it, or one stroke changed would move all the others, nor how often
    /// the song was rewritten elsewhere.)
    pub hand: Rc<str>,
    pub music: Music,
    /// Its own speed (bpm) and wear, if it is not its player's.
    pub reel: Option<(u32, f32)>,
}

/// (A reel is itself, and no note on it need be looked at to say so: every
/// head on a tape says which reel it is on, and a tape is compared whole with
/// what it was before each edit, copies of copies and all. Two of one name may
/// be two all the same, if one was only imagined; and one is the same wherever
/// on the page it was written.)
impl PartialEq for Taken {
    fn eq(&self, other: &Self) -> bool {
        let alike = |a: &Event, b: &Event| {
            (a.at, a.len, a.pull) == (b.at, b.len, b.pull) && a.part == b.part && a.what == b.what
        };
        let (a, b) = (&self.music, &other.music);
        std::ptr::eq(self, other)
            || (self.name == other.name
                && self.reel == other.reel
                && a.len == b.len
                && a.events.len() == b.events.len()
                && a.events.iter().zip(&b.events).all(|(a, b)| alike(a, b)))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Bars from the music's start.
    pub at: Q,
    pub len: Q,
    /// Who plays it, once a player has been given it.
    pub part: Option<Rc<str>>,
    pub what: What,
    /// The expression that wrote it.
    pub by: At,
    /// A note written on the page is lit at `by` for as long as it sounds,
    /// wherever it is moved, and not once it is gone.
    pub light: Option<Light>,
    /// The call that gave it to its player.
    pub line: Option<At>,
    pub pull: Pull,
}

impl Event {
    /// What of it is in `from..to`, a tape cut there; none if nothing is.
    pub fn within(&self, from: Q, to: Q) -> R<Option<Event>> {
        let end = self.at.plus(self.len)?;
        let (a, b) = (self.at.max(from), end.min(to));
        if a >= b {
            return Ok(None);
        }
        let what = match &self.what {
            What::Read(r) => {
                let r = r.window(self.len, a.minus(self.at)?, b.minus(self.at)?)?;
                What::Read(Box::new(r))
            }
            // (Of a way from here to there the part that is left.)
            What::Turn {
                word,
                to: Some((x, y)),
                note,
            } if x != y => {
                let long = self.len.to_f64().max(1e-9);
                let on = |t: Q| x + (y - x) * ((t.to_f64() - self.at.to_f64()) / long) as f32;
                What::Turn {
                    word: word.clone(),
                    to: Some((on(a), on(b))),
                    note: *note,
                }
            }
            // (And a note's own goes on from there.)
            What::Note {
                marks: Some(marks), ..
            } if a > self.at => {
                let mut what = self.what.clone();
                let into = a.minus(self.at)?;
                let mut later = Vec::with_capacity(marks.len());
                for m in marks.iter() {
                    later.push(Mark {
                        into: m.into.plus(into)?,
                        ..m.clone()
                    });
                }
                if let What::Note { marks, .. } = &mut what {
                    *marks = Some(Rc::new(later));
                }
                what
            }
            what => what.clone(),
        };
        Ok(Some(Event {
            at: a,
            len: b.minus(a)?,
            what,
            ..self.clone()
        }))
    }
}

/// What a note asks of the chord it is heard over, once that is known.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pull {
    /// It goes to the chord if it leans on it.
    #[default]
    Settles,
    /// As that; and it is one of a chord the page names, whose player holds it
    /// where it lies well (see `hands`).
    Chord,
    /// Nothing: it stands on its own feet.
    Free,
    /// To be this note of it (1 its root, 3 its third).
    Of(i64),
    /// To be in it: the nearest there is.
    In,
}

/// That a note is lit on the page, and for whom it was written.
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub who: Option<Rc<str>>,
}

/// An expression of the page heard in a music, for whoever is watching. It
/// goes where the music goes: cropped, stretched and turned round with it.
/// (A note's own is its event's [`Light`]: see [`Music::lights`].)
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub site: At,
    /// Bars from the music's start.
    pub at: Q,
    pub len: Q,
    pub who: Option<Rc<str>>,
    /// What was said and what it was rewritten to, where it was.
    pub wrote: Option<(Rc<str>, Rc<str>)>,
    /// Which of the song's versions that was, if it was one.
    pub made: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Music {
    /// Bars.
    pub len: Length,
    pub events: Vec<Event>,
    /// Outer expressions before the ones in them.
    pub told: Vec<Told>,
}

/// A length in bars (none by default).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Length(pub Q);

impl Default for Length {
    fn default() -> Self {
        Self(Q::ZERO)
    }
}

/// Whether an event of these only joins two sections, and is no part of either:
/// one asked for each (see `seam`).
pub fn joining(events: &[Event]) -> impl Fn(&Event) -> bool {
    let all: Vec<(Option<Rc<str>>, Q, Q)> = (events.iter())
        .filter(|e| matches!(e.what, What::Joins(_)))
        .filter_map(|e| Some((e.part.clone(), e.at, e.at.plus(e.len).ok()?)))
        .collect();
    move |e| {
        let own = |j: &(Option<Rc<str>>, Q, Q)| j.0 == e.part && j.1 <= e.at && e.at < j.2;
        all.iter().any(own)
    }
}

impl Music {
    pub fn rest(len: Q) -> Self {
        Self {
            len: Length(len),
            events: Vec::new(),
            told: Vec::new(),
        }
    }

    /// `other` after this.
    pub fn then(&mut self, other: &Music) -> R<()> {
        let from = self.len.0;
        self.over(other, from)?;
        self.len = Length(from.plus(other.len.0)?);
        Ok(())
    }

    /// `other` over this, from bar `at`; as long as the longer.
    pub fn over(&mut self, other: &Music, at: Q) -> R<()> {
        for e in &other.events {
            self.events.push(Event {
                at: e.at.plus(at)?,
                ..e.clone()
            });
        }
        for t in &other.told {
            self.told.push(Told {
                at: t.at.plus(at)?,
                ..t.clone()
            });
        }
        self.len = self.len.max(Length(at.plus(other.len.0)?));
        Ok(())
    }

    /// The time of every event `to` says, starts and ends both; what starts
    /// where there is no time left is gone. A tape runs as fast as its time
    /// goes: where that changes (`turns`, in order) it is two.
    pub(super) fn retimed(&self, turns: &[Q], to: impl Fn(Q) -> R<(Q, bool)>) -> R<Music> {
        let mut out = Music::rest(to(self.len.0)?.0);
        let mut events = Vec::with_capacity(self.events.len());
        for e in &self.events {
            let mut e = e.clone();
            if matches!(e.what, What::Read(_)) {
                let end = e.at.plus(e.len)?;
                let first = turns.partition_point(|t| *t <= e.at);
                for t in turns.iter().skip(first).take_while(|t| **t < end) {
                    events.extend(e.within(e.at, *t)?);
                    if let Some(rest) = e.within(*t, end)? {
                        e = rest;
                    }
                }
            }
            events.push(e);
        }
        for e in &events {
            let ((at, there), end) = (to(e.at)?, to(e.at.plus(e.len)?)?.0);
            // (A chord come where there is no time left is the next bar's.)
            let marks = matches!(
                e.what,
                What::Section { .. } | What::Stands(_) | What::Over(..)
            );
            if (there && end > at) || marks {
                let len = end.minus(at)?;
                let what = match &e.what {
                    What::Read(r) if len != e.len => {
                        What::Read(Box::new(r.stretched(len.over(e.len)?)?))
                    }
                    what => what.clone(),
                };
                out.events.push(Event {
                    at,
                    len,
                    what,
                    ..e.clone()
                });
            }
        }
        for t in &self.told {
            let (at, end) = (to(t.at)?.0, to(t.at.plus(t.len)?)?.0);
            if end > at {
                out.told.push(Told {
                    at,
                    len: end.minus(at)?,
                    ..t.clone()
                });
            }
        }
        Ok(out)
    }

    /// Every bar without its end: `keep` of it is left (3/4 makes a waltz of
    /// it, 7/8 a limp).
    pub fn metered(&self, keep: Q) -> R<Music> {
        let mut turns = Vec::new();
        for bar in 0..self.len.0.floor().max(0) + 1 {
            turns.extend([Q::bars(bar), Q::bars(bar).plus(keep)?]);
        }
        self.retimed(&turns, |t| {
            let bar = t.floor();
            let within = t.minus(Q::bars(bar))?;
            let at = keep.scale(Q::bars(bar))?.plus(within.min(keep))?;
            Ok((at, within < keep))
        })
    }

    /// The last two bars take three, slower and slower.
    pub fn slowed(&self) -> R<Music> {
        let from = self.len.0.minus(Q::bars(2))?;
        self.retimed(&[from], |t| {
            if t <= from {
                return Ok((t, true));
            }
            let u = t.minus(from)?;
            // (u + u²/4: at the pace it had, and half of it at the end.)
            let more = u.scale(u)?.over(Q::bars(4))?;
            // (To a fine enough grain for whole numbers.)
            let more = Q::sixteenths((more.to_f64() * 960.0).round() as i64).over(Q::bars(60))?;
            Ok((t.plus(more)?, true))
        })
    }

    /// As fast from each bar on as `points` say (a bar, and 1 for as fast as
    /// it is written), the last of them to the end.
    pub fn paced(&self, points: &[(Q, Q)]) -> R<Music> {
        // (To a grain nobody hears, so that a long piece stays in whole
        // numbers.)
        let grain = |t: Q| -> R<Q> {
            let n = (t.to_f64() * 11_520.0).round() as i64;
            Q::bars(n).over(Q::bars(11_520))
        };
        let mut marks: Vec<(Q, Q, Q)> = vec![(Q::ZERO, Q::ZERO, Q::BAR)];
        for (at, speed) in points {
            let (from, there, now) = marks.last().copied().unwrap_or((Q::ZERO, Q::ZERO, Q::BAR));
            let here = grain(there.plus(at.minus(from)?.over(now)?)?)?;
            marks.push((*at, here, *speed));
        }
        let turns: Vec<Q> = points.iter().map(|p| p.0).collect();
        self.retimed(&turns, |t| {
            let past = marks.partition_point(|m| m.0 <= t).saturating_sub(1);
            let (from, there, now) = marks
                .get(past)
                .copied()
                .unwrap_or((Q::ZERO, Q::ZERO, Q::BAR));
            Ok((grain(there.plus(t.minus(from)?.over(now)?)?)?, true))
        })
    }

    /// How many times round [`Music::lasting`] plays it to last `len`.
    pub fn rounds(&self, len: Q) -> R<i64> {
        if self.len.0 <= Q::ZERO || len <= self.len.0 {
            return Ok(1);
        }
        let n = len.over(self.len.0)?;
        Ok(n.floor() + i64::from(n.den() != 1))
    }

    /// Itself round again until it is at least `len` long (nothing stays
    /// nothing).
    pub fn lasting(&self, len: Q) -> R<Music> {
        let mut out = self.clone();
        for _ in 1..self.rounds(len)? {
            out.then(self)?;
        }
        Ok(out)
    }

    /// The lights of the notes in it, each as long as its note sounds.
    pub fn lights(&self) -> Vec<Told> {
        let mut out: Vec<Told> = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for e in &self.events {
            let Some(l) = &e.light else {
                continue;
            };
            // (A chord is one light.)
            let at = (&e.by.file, e.by.line, e.by.col, e.at, e.len, &l.who);
            if !seen.insert(at) {
                continue;
            }
            out.push(Told {
                site: e.by.clone(),
                at: e.at,
                len: e.len,
                who: l.who.clone(),
                wrote: None,
                made: None,
            });
        }
        out
    }

    /// What sounds in bars `from..to`, starting at 0; what is sounding over
    /// an edge is cut there, and what began before `from` is not heard.
    pub fn slice(&self, from: Q, to: Q) -> R<Music> {
        let mut out = Music::rest(to.minus(from)?);
        for e in &self.events {
            // (A tape is anywhere in it what it is, and so is a hand that turns.)
            if matches!(
                e.what,
                What::Read(_) | What::Turn { .. } | What::Sway { .. }
            ) {
                if let Some(e) = e.within(from, to)? {
                    out.events.push(Event {
                        at: e.at.minus(from)?,
                        ..e
                    });
                }
                continue;
            }
            if e.at < from || e.at >= to {
                continue;
            }
            let end = e.at.plus(e.len)?.min(to);
            out.events.push(Event {
                at: e.at.minus(from)?,
                len: end.minus(e.at)?,
                ..e.clone()
            });
        }
        for t in &self.told {
            let (a, b) = (t.at.max(from), t.at.plus(t.len)?.min(to));
            // (A step that was heard before this is not one here.)
            if a < b && (t.wrote.is_none() || t.at >= from) {
                out.told.push(Told {
                    at: a.minus(from)?,
                    len: b.minus(a)?,
                    ..t.clone()
                });
            }
        }
        Ok(out)
    }

    /// Bars `from..to`, a note that is sounding as they begin struck again
    /// there: what is left of it.
    pub fn through(&self, from: Q, to: Q) -> R<Music> {
        let mut out = self.slice(from, to)?;
        for e in self.events.iter().filter(|e| e.at < from) {
            if matches!(e.what, What::Note { .. })
                && let Some(e) = e.within(from, to)?
            {
                out.events.push(Event {
                    at: e.at.minus(from)?,
                    ..e
                });
            }
        }
        out.events.sort_by_key(|e| e.at);
        Ok(out)
    }

    /// Every time in it `by` times as long (a tape so much slower, and lower).
    pub fn stretch(&self, by: Q) -> R<Music> {
        if by <= Q::ZERO {
            return refuse("time stretched to nothing, or backwards");
        }
        let mut out = Music::rest(self.len.0.scale(by)?);
        for e in &self.events {
            out.events.push(Event {
                at: e.at.scale(by)?,
                len: e.len.scale(by)?,
                what: match &e.what {
                    What::Read(r) => What::Read(Box::new(r.stretched(by)?)),
                    What::Sway { period, depth } => What::Sway {
                        period: period.scale(by)?,
                        depth: *depth,
                    },
                    What::Note {
                        marks: Some(marks), ..
                    } => {
                        let mut what = e.what.clone();
                        let mut slower = Vec::with_capacity(marks.len());
                        for m in marks.iter() {
                            slower.push(Mark {
                                long: m.long.scale(by)?,
                                into: m.into.scale(by)?,
                                ..m.clone()
                            });
                        }
                        if let What::Note { marks, .. } = &mut what {
                            *marks = Some(Rc::new(slower));
                        }
                        what
                    }
                    what => what.clone(),
                },
                ..e.clone()
            });
        }
        for t in &self.told {
            out.told.push(Told {
                at: t.at.scale(by)?,
                len: t.len.scale(by)?,
                ..t.clone()
            });
        }
        Ok(out)
    }

    /// Last note first, and a tape heard from its end.
    pub fn backwards(&self) -> R<Music> {
        let mut out = Music::rest(self.len.0);
        for e in &self.events {
            let end = e.at.plus(e.len)?.min(self.len.0);
            out.events.push(Event {
                at: self.len.0.minus(end)?,
                what: match &e.what {
                    What::Read(r) => What::Read(Box::new(r.turned())),
                    // (A way from here to there is gone the other way.)
                    What::Turn {
                        word,
                        to: Some((x, y)),
                        note,
                    } => What::Turn {
                        word: word.clone(),
                        to: Some((*y, *x)),
                        note: *note,
                    },
                    what => what.clone(),
                },
                ..e.clone()
            });
        }
        out.events.sort_by_key(|e| e.at);
        for t in &self.told {
            let end = t.at.plus(t.len)?.min(self.len.0);
            out.told.push(Told {
                at: self.len.0.minus(end)?,
                ..t.clone()
            });
        }
        Ok(out)
    }

    /// The pitches moved, note by note.
    pub fn pitched(&self, to: impl Fn(f32) -> f32) -> Music {
        let mut out = self.clone();
        for e in &mut out.events {
            if let What::Note { pitch, .. } = &mut e.what {
                *pitch = to(*pitch);
            }
        }
        out
    }

    /// The first pitch in time (the lowest of a chord).
    pub fn first_pitch(&self) -> Option<f32> {
        let notes = self.events.iter().filter_map(|e| match e.what {
            What::Note { pitch, .. } => Some((e.at, pitch)),
            _ => None,
        });
        notes
            .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
            .map(|n| n.1)
    }
}
