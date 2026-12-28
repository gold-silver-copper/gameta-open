//! Tape as music: a head reading a reel for as long as an event lasts.
//!
//! A [`Read`] is a window onto a gesture. The gesture is a head put down on
//! one slice of a reel and moved from there at a speed; the window is the
//! part of it that is heard, forwards or back. Cropped, turned round and
//! stretched, a read is a read again, and exactly so: a crop of a crop is
//! one crop, and turned round twice it is itself.
//!
//! Why the slice, and not only a place on the tape: a head put down on a
//! slice starts on the stroke there, late if the drummer swung it, and a
//! head that was running already goes past at its own pace. On a swung reel
//! `"ab"` and `"a_"` are the same tape and not the same sound. Two pieces
//! of one gesture that meet are joined again when they are played; two
//! heads put down one after the other are not.

use super::music::{Air, Event, Music, Pull, Taken, What};
use super::read::At;
use crate::pattern::form::Line;
use crate::pattern::lower::RATE;
use crate::pattern::score::{Cuts, Edit, Mark, Play, Stretch, Take};
use crate::pattern::time::{Q, Refused, refuse};
use std::rc::Rc;
use synth::instruments::node::Drum;
use synth::tape::{Bends, Cloud, Glide, Speed};

type R<T> = Result<T, Refused>;

/// How a gesture's head moves, and how it is heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    /// At one speed, the pitch going with it.
    Runs,
    /// Slower and slower to a stop at the gesture's end (the curve's power).
    Brakes(f32),
    /// By hand: at a speed that turns through a few points over the gesture
    /// (a scratch), or a pitch that slides through them (a dive).
    Moves(Speed),
    /// At one speed, heard in grains that keep the tape's pitch.
    Smears(Cloud),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub reel: Rc<Taken>,
    /// The sixteenth of the reel the head is put down on.
    pub cue: i64,
    /// How far past that slice's stroke the gesture starts (bars of the reel).
    pub from: Q,
    /// Bars of the reel a bar of the song, against the reel played at the
    /// song's own pace; below nothing, the tape runs backwards.
    pub speed: Q,
    /// More speed, in hundredths of a semitone.
    pub cents: i32,
    pub how: How,
    /// To so many bits, each sample held for so many.
    pub crush: Option<(f32, f32)>,
    /// How long the whole gesture is, and where in it the window begins.
    pub whole: Q,
    pub into: Q,
    /// The window heard from its end to its start.
    pub back: bool,
    pub air: Air,
}

/// As fine as a tape is cut where a speed is no fraction.
const GRAIN: i64 = 1 << 20;

fn grained(x: f64) -> R<Q> {
    Q::bars((x * GRAIN as f64).round() as i64).over(Q::bars(GRAIN))
}

fn size(q: Q) -> R<Q> {
    if q < Q::ZERO { Q::ZERO.minus(q) } else { Ok(q) }
}

impl Read {
    /// A head put down on slice `cue` and left to run for `len`.
    pub fn plain(reel: &Rc<Taken>, cue: i64, len: Q, air: Air) -> Read {
        Read {
            reel: reel.clone(),
            cue,
            from: Q::ZERO,
            speed: Q::BAR,
            cents: 0,
            how: How::Runs,
            crush: None,
            whole: len,
            into: Q::ZERO,
            back: false,
            air,
        }
    }

    /// How far past its slice's stroke the gesture's head is after `t`, if
    /// it has not braked (bars of the reel).
    fn reach(&self, t: Q) -> R<Q> {
        let t = match self.how {
            How::Moves(by) if self.whole > Q::ZERO => {
                grained(self.whole.to_f64() * by.integral(t.over(self.whole)?.to_f64()))?
            }
            _ => t,
        };
        let far = self.speed.scale(t)?;
        let far = if self.cents == 0 || matches!(self.how, How::Smears(_)) {
            far
        } else {
            grained(far.to_f64() * (f64::from(self.cents) / 1200.0).exp2())?
        };
        self.from.plus(far)
    }

    /// Where the head is as a window of `len` begins.
    pub fn start(&self, len: Q) -> R<Q> {
        self.reach(if self.back {
            self.into.plus(len)?
        } else {
            self.into
        })
    }

    /// Whether the tape is heard the way it was played.
    pub fn onward(&self) -> bool {
        (self.speed > Q::ZERO) != self.back
    }

    /// `from..to` of its `len`.
    pub fn window(&self, len: Q, from: Q, to: Q) -> R<Read> {
        let more = if self.back { len.minus(to)? } else { from };
        Ok(Read {
            into: self.into.plus(more)?,
            ..self.clone()
        })
    }

    pub fn turned(&self) -> Read {
        Read {
            back: !self.back,
            ..self.clone()
        }
    }

    /// Over `by` times the time, as a record is slowed: the pitch with it.
    pub fn stretched(&self, by: Q) -> R<Read> {
        Ok(Read {
            speed: self.speed.over(by)?,
            into: self.into.scale(by)?,
            whole: self.whole.scale(by)?,
            ..self.clone()
        })
    }

    /// The same sound as a gesture of its own, begun where this window
    /// begins. (A braking head has no such place to begin at speed.)
    fn anew(&self, len: Q) -> R<Read> {
        match self.how {
            How::Brakes(_) => return refuse("this tape is stopping already"),
            How::Moves(_) => return refuse("a hand is on this tape already"),
            _ => {}
        }
        Ok(Read {
            from: self.start(len)?,
            speed: if self.back {
                Q::ZERO.minus(self.speed)?
            } else {
                self.speed
            },
            into: Q::ZERO,
            whole: len,
            back: false,
            ..self.clone()
        })
    }

    /// Faster by so many semitones, from the same place on the tape.
    pub fn transposed(&self, len: Q, by: Q) -> R<Read> {
        let more = (by.to_f64() * 100.0).round() as i32;
        if more == 0 {
            return Ok(self.clone());
        }
        let whole = self.into == Q::ZERO && self.from == Q::ZERO && !self.back;
        let own = if whole || matches!(self.how, How::Brakes(_) | How::Moves(_)) {
            self.clone()
        } else {
            self.anew(len)?
        };
        Ok(Read {
            cents: own.cents.saturating_add(more),
            ..own
        })
    }

    /// Whether `next`, of `after`, goes on where this window of `len` ends:
    /// the same gesture, never let go of.
    fn runs_into(&self, len: Q, next: &Read, after: Q) -> R<bool> {
        let joins = if self.back {
            next.into.plus(after)? == self.into
        } else {
            self.into.plus(len)? == next.into
        };
        if !joins {
            return Ok(false);
        }
        let same = Read {
            into: self.into,
            air: self.air,
            ..next.clone()
        };
        Ok(same == *self)
    }

    /// Whether the tape is only running here, `at` bars on: the slice that
    /// belongs there, as it was recorded.
    fn at_home(&self, at: Q, len: Q) -> R<bool> {
        let running = self.how == How::Runs
            && self.crush.is_none()
            && self.speed == Q::BAR
            && self.cents == 0
            && !self.back;
        let head = Q::sixteenths(self.cue).plus(self.start(len)?)?;
        Ok(running && head.minus(at)?.den() == 1)
    }

    /// As text, for whoever compares two songs.
    pub fn said(&self) -> String {
        let Read {
            reel,
            cue,
            from,
            speed,
            cents,
            how,
            crush,
            whole,
            into,
            back,
            air: _,
        } = self;
        format!(
            "{} {cue} {from:?} {speed:?} {cents} {how:?} {crush:?} {whole:?} {into:?} {back}",
            reel.name
        )
    }
}

/// One head on the tape as music.
pub fn one(read: Read, len: Q, by: &At) -> Music {
    let mut m = Music::rest(len);
    m.events.push(Event {
        at: Q::ZERO,
        len,
        part: None,
        what: What::Read(Box::new(read)),
        by: by.clone(),
        light: None,
        line: None,
        pull: Pull::Settles,
    });
    m
}

/// How suddenly a tape stops.
const BRAKE: f32 = 1.6;

/// The tape under the start of `m`, braked to a stop over all of it.
pub fn braked(m: &Music, by: &At) -> R<Music> {
    moved(m, How::Brakes(BRAKE), by)
}

/// The most points a hand's way over a tape has: what a deck takes.
pub const POINTS: usize = synth::tape::take::MOST_BENDS;

/// `values` evenly over a gesture, as a deck's breakpoints.
fn spread(values: &[f32]) -> Vec<(f32, f32)> {
    let last = values.len().saturating_sub(1).max(1) as f32;
    (values.iter().enumerate())
        .map(|(i, v)| (i as f32 / last, *v))
        .collect()
}

/// The tape under the start of `m` moved by hand: the head's speed through
/// these factors, evenly over all of it (below nothing it turns back, but
/// never past where it was put down).
pub fn scratched(m: &Music, speeds: &[f32], by: &At) -> R<Music> {
    let Ok(bends) = Bends::new(&spread(speeds)) else {
        return refuse(format!(
            "a hand goes through 2 to {POINTS} speeds, each -8 to 8"
        ));
    };
    let way = Speed::Bend(bends);
    if (0..=64).any(|k| way.integral(f64::from(k) / 64.0) < -1e-6) {
        return refuse("a hand cannot pull tape back past where it was put down");
    }
    moved(m, How::Moves(way), by)
}

/// The tape under the start of `m`, its pitch sliding through these
/// semitones, evenly over all of it.
pub fn slid(m: &Music, semis: &[f32], by: &At) -> R<Music> {
    match Glide::new(&spread(semis)) {
        Ok(g) => moved(m, How::Moves(Speed::Glide(g)), by),
        Err(_) => refuse(format!(
            "a slide goes through 2 to {POINTS} pitches, 48 either way"
        )),
    }
}

/// A hand on the tape under the start of `m`: where there is none, only a
/// silence, it moves nothing.
fn moved(m: &Music, how: How, by: &At) -> R<Music> {
    let tape = |e: &Event| matches!(e.what, What::Read(_));
    let none = !m.events.iter().any(|e| tape(e) && e.at == Q::ZERO);
    if none && m.events.iter().all(tape) {
        return Ok(Music::rest(m.len.0));
    }
    held(m, how, by)
}

/// The tape under the start of `m`, one gesture over all of it.
fn held(m: &Music, how: How, by: &At) -> R<Music> {
    let first = m.events.iter().find_map(|e| match &e.what {
        What::Read(r) if e.at == Q::ZERO => Some((r, e.len)),
        _ => None,
    });
    let Some((r, len)) = first else {
        return refuse("this wants tape running where it begins");
    };
    let read = Read {
        how,
        whole: m.len.0,
        ..r.anew(len)?
    };
    Ok(one(read, m.len.0, by))
}

/// `m` with every read of it changed.
pub fn each(m: &Music, how: impl Fn(&Read, Q) -> R<Read>) -> R<Music> {
    let mut out = m.clone();
    for e in &mut out.events {
        if let What::Read(r) = &mut e.what {
            **r = how(r, e.len)?;
        }
    }
    Ok(out)
}

/// Every read of `m` heard in grains of `cloud`.
pub fn smeared(m: &Music, cloud: Cloud) -> R<Music> {
    each(m, |r, len| {
        Ok(Read {
            how: How::Smears(cloud),
            ..r.anew(len)?
        })
    })
}

/// `m` heard through a shutter of as many equal cells as `mask` has letters:
/// `X` open, `x` open for its first half, anything else shut.
pub fn masked(m: &Music, mask: &str) -> R<Music> {
    let cells: Vec<char> = mask.chars().filter(|c| *c != '|').collect();
    if cells.is_empty() || cells.len() > 256 {
        return refuse("a mask has 1 to 256 cells");
    }
    let cell = m.len.0.over(Q::bars(cells.len() as i64))?;
    let mut out = Music::default();
    let mut i = 0;
    while let Some(c) = cells.get(i) {
        let from = cell.times(i as i64)?;
        // (Cells open side by side are one stretch of tape.)
        let n = match c {
            'X' => cells.iter().skip(i).take_while(|c| **c == 'X').count(),
            _ => 1,
        };
        let to = cell.times((i + n) as i64)?;
        match c {
            'X' => out.then(&m.slice(from, to)?)?,
            'x' => {
                let half = from.plus(cell.over(Q::bars(2))?)?;
                out.then(&m.slice(from, half)?)?;
                out.then(&Music::rest(to.minus(half)?))?;
            }
            _ => out.then(&Music::rest(to.minus(from)?))?,
        }
        i += n;
    }
    Ok(out)
}

// ---- Letters -----------------------------------------------------------

/// A bar of sixteen letters as reads. `window(slice, len)` is the tape from
/// one of the bar's slices on: every letter is something done to that.
pub fn spelt(word: &str, snare: i64, window: &dyn Fn(i64, Q) -> R<Music>, by: &At) -> R<Music> {
    let letters: Vec<char> = word.chars().collect();
    let mut out = Music::default();
    let mut i = 0;
    while let Some(c) = letters.get(i).copied() {
        let held = 1
            + (letters.iter().skip(i + 1))
                .take_while(|c| **c == '_')
                .count();
        // (Nothing to hold on to: the tape is only running.)
        let held = if c == '_' { 1 } else { held };
        let len = Q::sixteenths(held as i64);
        let strokes = |n: i64, ratio: Q, climb: i64| -> R<Music> {
            let mut all = Music::default();
            for k in 0..n {
                let one = window(snare, stroke(len, n, ratio, k)?)?;
                let up = Q::bars(climb * k).over(Q::bars(100))?;
                all.then(&each(&one, |r, l| r.transposed(l, up))?)?;
            }
            Ok(all)
        };
        let piece = match c {
            '_' => window(i as i64, len)?,
            'a'..='p' => window(i64::from(c as u32 - 'a' as u32), len)?,
            'A'..='P' => window(i64::from(c as u32 - 'A' as u32), len)?.backwards()?,
            '!' => strokes(2, Q::BAR, 0)?,
            '#' => strokes(7, Q::ratio::<43, 50>(), 130)?,
            '>' => braked(&window(0, len)?, by)?,
            _ => Music::rest(len),
        };
        out.then(&piece)?;
        i += held;
    }
    Ok(out)
}

/// How long stroke `k` of `n` is, over `len` in all, each `ratio` as long
/// as the one before it. Where a stroke begins is found to a hair finer than
/// anyone hears ([`TICK`]): worked out exactly, two rolls of a song came to
/// times no whole numbers could hold.
pub fn stroke(len: Q, n: i64, ratio: Q, k: i64) -> R<Q> {
    if ratio == Q::BAR {
        return len.over(Q::bars(n));
    }
    let r = ratio.to_f64();
    let begins = |k: i64| -> R<Q> {
        if k >= n {
            return Ok(len);
        }
        let part = (1.0 - r.powi(k as i32)) / (1.0 - r.powi(n as i32));
        let ticks = (part * len.to_f64() * TICK as f64).round() as i64;
        Q::bars(ticks).over(Q::bars(TICK))
    };
    begins(k + 1)?.minus(begins(k)?)
}

/// The parts of a bar a stroke may begin on: at any tempo less than a sample.
const TICK: i64 = 11_520 * 16;

/// What each of these strokes is of the one before it, if they shrink evenly
/// to within what [`stroke`] rounds off; none if they do not.
fn shrinks(lens: &[Q]) -> Option<f64> {
    let (first, last) = (lens.first()?.to_f64(), lens.last()?.to_f64());
    let n = lens.len() as i32;
    if n < 3 || first <= 0.0 {
        return None;
    }
    let raw = (last / first).powf(1.0 / f64::from(n - 1));
    let whole: f64 = lens.iter().map(|l| l.to_f64()).sum();
    let fits = |r: &f64| {
        let mut at = 0.0;
        (0.3..1.0).contains(r)
            && lens.iter().zip(0..).all(|(l, k)| {
                let part = (1.0 - r.powi(k)) / (1.0 - r.powi(n));
                let near = (at - part * whole).abs() <= 6.0 / TICK as f64;
                at += l.to_f64();
                near
            })
    };
    // (To a thousandth, as anyone would write it, if that is what it is.)
    [(raw * 1000.0).round() / 1000.0, raw]
        .into_iter()
        .find(fits)
}

/// What the tape does over `m`, a letter a sixteenth: `=` it is running, `.`
/// it is being cut (or there is none), `X` it runs again after a cut. Round
/// and round: what ends cut starts with an `X`. Bars between `|`.
pub fn edited(m: &Music) -> R<String> {
    let steps = m.len.0.times(16)?.floor().max(0) as usize;
    let mut runs = vec![false; steps];
    let mut cut = vec![false; steps];
    for e in &m.events {
        let What::Read(r) = &e.what else { continue };
        let home = r.at_home(e.at, e.len)?;
        let to = e.at.plus(e.len)?.times(16)?;
        let mut i = e.at.times(16)?.floor().max(0);
        while Q::bars(i) < to {
            let which = if home { &mut runs } else { &mut cut };
            if let Some(x) = which.get_mut(i as usize) {
                *x = true;
            }
            i += 1;
        }
    }
    let open = |i: usize| {
        let of = |v: &[bool]| v.get(i).copied().unwrap_or(false);
        of(&runs) && !of(&cut)
    };
    let mut out = String::new();
    for i in 0..steps {
        if i > 0 && i % 16 == 0 {
            out.push('|');
        }
        out.push(match (open(i), open((i + steps - 1) % steps)) {
            (false, _) => '.',
            (true, false) => 'X',
            (true, true) => '=',
        });
    }
    Ok(out)
}

/// What one of [`KINDS`] does to a tape in `m`, or where any of them does: a
/// letter a sixteenth, `x` where it begins, `-` while it goes on, `.` else.
/// What was done to a copy before it was made is on it, and is told wherever
/// a head only runs over it.
pub fn edits(kind: &str, m: &Music) -> R<String> {
    let mut spans: Vec<(Q, Q)> = Vec::new();
    done(kind, &m.events, &mut spans)?;
    let steps = m.len.0.times(16)?.floor().max(0);
    // (Where any head is on any tape, and there is something on it.)
    let mut taped = vec![false; steps as usize];
    let mut there = Vec::new();
    if matches!(kind, "hole" | "any") {
        sounding(&m.events, &mut there)?;
    }
    for (from, to) in there {
        let to = to.times(16)?;
        let mut i = from.times(16)?.floor().max(0);
        while Q::bars(i) < to {
            if let Some(t) = taped.get_mut(i as usize) {
                *t = true;
            }
            i += 1;
        }
    }
    let mut out = String::new();
    let mut was = false;
    for i in 0..steps {
        let (a, b) = (Q::sixteenths(i), Q::sixteenths(i + 1));
        let any = |of: &[(Q, Q)]| of.iter().any(|s| s.0 < b && s.1 > a);
        let hole =
            matches!(kind, "hole" | "any") && !taped.get(i as usize).copied().unwrap_or(false);
        let now = any(&spans) || hole;
        // (One begun where another ended is another.)
        let new = !was || spans.iter().any(|s| s.0 >= a && s.0 < b && a > Q::ZERO);
        if i > 0 && i % 16 == 0 {
            out.push('|');
        }
        out.push(match (now, new && !hole || !was) {
            (false, _) => '.',
            (true, true) => 'x',
            (true, false) => '-',
        });
        was = now;
    }
    Ok(out)
}

/// When `kind` is done to the tapes of `events`. Where a head does nothing of
/// that kind and runs onward, what its reel was cut to is heard as it is.
fn done(kind: &str, events: &[Event], spans: &mut Vec<(Q, Q)>) -> R<()> {
    let mut reels: Vec<Rc<Taken>> = Vec::new();
    for e in events {
        if let What::Read(r) = &e.what
            && !reels.contains(&r.reel)
        {
            reels.push(r.reel.clone());
        }
    }
    for reel in reels {
        let on = |e: &&Event| matches!(&e.what, What::Read(r) if r.reel == reel);
        let own: Vec<Event> = events.iter().filter(on).cloned().collect();
        // (What the reel was cut to, under each head that runs over it: one
        // music, so that a gesture two heads share is one gesture.)
        let mut over: Vec<(Q, Q, Read)> = Vec::new();
        for p in pieces(&own, Q::BAR)? {
            let r = &p.read;
            let of = match (r.how, p.struck) {
                // (A hand turning the tape back; a pitch, where it ends.)
                (How::Moves(Speed::Bend(_)), _) => "scratch",
                (How::Moves(_), _) => "dive",
                (How::Brakes(_), _) if !r.back => "brake",
                (_, Some((_, Some(_), _))) => "roll",
                (_, Some(_)) => "stutter",
                (How::Smears(_), _) => "smear",
                _ if !r.onward() => "backwards",
                _ if p.semis() != 0.0 => "pitched",
                _ if r.crush.is_some() => "crush",
                _ if !r.at_home(p.at, p.len)? => "moved",
                _ => "nothing",
            };
            let crushed = kind == "crush" && p.read.crush.is_some();
            // (Smeared and slowed: it hangs where it was.)
            let hangs = kind == "dust" && of == "smear" && size(p.read.speed)? < Q::BAR;
            if of == kind || crushed || hangs || kind == "any" && of != "nothing" {
                spans.push((p.at, p.at.plus(p.len)?));
            } else if p.struck.is_none() && p.read.how == How::Runs && p.read.onward() {
                run_on(&mut over, &p.read, p.at, p.len)?;
            }
        }
        let mut under: Vec<Event> = Vec::new();
        for (at, len, read) in &over {
            under.extend(beneath(read, *at, *len)?);
        }
        if !under.is_empty() {
            done(kind, &under, spans)?;
        }
    }
    Ok(())
}

/// Whether a reel is a copy of tape that was cut already.
fn copied(reel: &Taken) -> bool {
    let tape = |e: &Event| matches!(e.what, What::Read(_));
    !reel.music.events.is_empty() && reel.music.events.iter().all(tape)
}

/// `read` on a copy added to those before it: where it goes on over the tape
/// where the last one ended, at the tape's own pace, they are one. (A reel
/// that only runs is a head a sixteenth.)
fn run_on(over: &mut Vec<(Q, Q, Read)>, read: &Read, at: Q, len: Q) -> R<()> {
    if !copied(&read.reel) {
        return Ok(());
    }
    let plain = |r: &Read| {
        r.how == How::Runs && r.speed == Q::BAR && r.cents == 0 && r.crush.is_none() && !r.back
    };
    let place = |r: &Read, t: Q| Q::sixteenths(r.cue).plus(r.reach(r.into.plus(t)?)?);
    if let Some((from, long, last)) = over.last_mut()
        && plain(last)
        && plain(read)
        && last.reel == read.reel
        && from.plus(*long)? == at
        && place(last, *long)? == place(read, Q::ZERO)?
    {
        *long = long.plus(len)?;
        return Ok(());
    }
    over.push((at, len, read.clone()));
    Ok(())
}

/// The heads that were on the tape `read` is a copy of, as they are heard
/// under it over the `len` from `at`; none where its reel is no copy.
fn beneath(read: &Read, at: Q, len: Q) -> R<Vec<Event>> {
    if !copied(&read.reel) || len <= Q::ZERO {
        return Ok(Vec::new());
    }
    let place = |t: Q| -> R<Q> {
        let to = Q::sixteenths(read.cue).plus(read.reach(t)?)?;
        // (A speed that is no fraction, to a hair no ear finds.)
        if TICK % to.den() == 0 {
            return Ok(to);
        }
        Q::bars((to.to_f64() * 768.0).round() as i64).over(Q::bars(768))
    };
    let (a, b) = (place(read.into)?, place(read.into.plus(len)?)?);
    let (from, to) = (a.min(b), a.max(b));
    let far = to.minus(from)?;
    if far <= Q::ZERO {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for e in &read.reel.music.events {
        let Some(e) = e.within(from, to)? else {
            continue;
        };
        let scaled = |t: Q| -> R<Q> { t.scale(len)?.over(far) };
        let (begins, lasts) = (scaled(e.at.minus(from)?)?, scaled(e.len)?);
        let begins = if read.onward() {
            begins
        } else {
            len.minus(begins)?.minus(lasts)?
        };
        let what = match &e.what {
            What::Read(r) => {
                let r = if far == len {
                    (**r).clone()
                } else {
                    r.stretched(len.over(far)?)?
                };
                What::Read(Box::new(if read.onward() { r } else { r.turned() }))
            }
            what => what.clone(),
        };
        out.push(Event {
            at: at.plus(begins)?,
            len: lasts,
            what,
            ..e
        });
    }
    out.sort_by_key(|e| e.at);
    Ok(out)
}

/// When a head is on tape with something on it: a copy is as silent as what
/// it was made of was where it was cut out.
fn sounding(events: &[Event], out: &mut Vec<(Q, Q)>) -> R<()> {
    let mut over: Vec<(Q, Q, Read)> = Vec::new();
    for e in events {
        let What::Read(r) = &e.what else { continue };
        let whole = (e.at, e.at.plus(e.len)?);
        if !copied(&r.reel) {
            out.push(whole);
        } else if matches!(r.how, How::Runs | How::Smears(_)) {
            run_on(&mut over, r, e.at, e.len)?;
        } else {
            // (Moved by hand, or stopping: out only if all it goes over is.)
            let mut over = (Q::sixteenths(r.cue).plus(r.start(e.len)?)?, Q::ZERO);
            over.1 = over.0;
            for k in 0..=16 {
                let t = r.into.plus(e.len.scale(Q::sixteenths(k))?)?;
                let at = Q::sixteenths(r.cue).plus(r.reach(t)?)?;
                over = (over.0.min(at), over.1.max(at));
            }
            let mut any = false;
            for x in &r.reel.music.events {
                any |= x.at < over.1 && x.at.plus(x.len)? > over.0;
            }
            if any {
                out.push(whole);
            }
        }
    }
    for (at, len, read) in &over {
        sounding(&beneath(read, *at, *len)?, out)?;
    }
    Ok(())
}

/// What can be done to a tape, as [`edits`] calls it. (`dust` is a smear that
/// hangs in the air, slower than the tape ran: it is told as a smear too.)
pub const KINDS: [&str; 13] = [
    "any",
    "brake",
    "roll",
    "stutter",
    "smear",
    "dust",
    "scratch",
    "dive",
    "backwards",
    "pitched",
    "crush",
    "moved",
    "hole",
];

/// A drum struck: when (bars), and how hard.
type Struck = (f64, Drum, f32);

/// Every drum struck in `m`, live or under a head on a tape (or on the tape
/// that one was copied from): when (bars), and how hard.
pub fn strokes(m: &Music) -> R<Vec<Struck>> {
    // (How finely a hand's way over a tape is followed, and a line met.)
    const FINE: f64 = 1.0 / 256.0;
    const HAIR: f64 = 1e-6;
    let mut out = Vec::new();
    // (Each reel's own, on their slices' lines: that is where a head finds
    // them.)
    let mut reels: Vec<(Rc<Taken>, Vec<Struck>)> = Vec::new();
    for e in &m.events {
        let r = match &e.what {
            What::Hit { drum, vel, .. } => {
                out.push((e.at.to_f64(), *drum, *vel));
                continue;
            }
            What::Read(r) if !matches!(r.how, How::Smears(_)) => r,
            _ => continue,
        };
        let (at, len) = (e.at.to_f64(), e.len.to_f64());
        let known = match reels.iter().position(|x| x.0 == r.reel) {
            Some(k) => k,
            None => {
                let line = |s: f64| (16.0 * s + 0.01).floor() / 16.0;
                let own = strokes(&r.reel.music)?.into_iter();
                let own = own.map(|(s, d, v)| (line(s), d, v)).collect();
                reels.push((r.reel.clone(), own));
                reels.len() - 1
            }
        };
        let own = reels.get(known).map_or(&[][..], |x| x.1.as_slice());
        let cue = r.cue as f64 / 16.0;
        if let How::Moves(_) = r.how {
            let place = |t: f64| -> R<f64> {
                let t = grained(if r.back { len - t } else { t })?;
                Ok(cue + r.reach(r.into.plus(t)?)?.to_f64())
            };
            let mut was = place(0.0)?;
            for (line, d, v) in own {
                if (line - was).abs() < HAIR {
                    out.push((at, *d, *v));
                }
            }
            let n = (len / FINE).ceil().max(1.0) as i64;
            for k in 1..=n {
                let t = (k as f64 * FINE).min(len);
                let now = place(t)?;
                for (line, d, v) in own {
                    let onward = was + HAIR < *line && *line <= now + HAIR;
                    let back = now - HAIR <= *line && *line < was - HAIR;
                    if (onward || back) && t < len - HAIR {
                        out.push((at + t, *d, *v));
                    }
                }
                was = now;
            }
            continue;
        }
        let speed = r.speed.to_f64().abs() * (f64::from(r.cents) / 1200.0).exp2();
        let start = Q::sixteenths(r.cue).plus(r.start(e.len)?)?.to_f64();
        for (line, d, v) in own {
            let way = if r.onward() {
                line - start
            } else {
                start - line
            };
            let when = way / speed.max(1e-6);
            if when > -HAIR && when < len - HAIR {
                out.push((at + when.max(0.0), *d, *v));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(out)
}

/// Where one of `drums` is struck in `m`, live or under a head on a tape: a
/// letter a sixteenth, `X` hard, `x`, `-` not.
pub fn struck(drums: &[Drum], m: &Music) -> R<String> {
    let steps = m.len.0.times(16)?.floor().max(0) as usize;
    let mut force = vec![0.0f32; steps];
    for (at, drum, vel) in strokes(m)? {
        // (A swung stroke is its own sixteenth's.)
        let i = (16.0 * at + 0.01).floor();
        if drums.contains(&drum)
            && i >= 0.0
            && let Some(f) = force.get_mut(i as usize)
        {
            *f = f.max(vel);
        }
    }
    let mut out = String::new();
    for (i, f) in force.iter().enumerate() {
        if i > 0 && i % 16 == 0 {
            out.push('|');
        }
        out.push(match f {
            f if *f >= 0.75 => 'X',
            f if *f > 0.0 => 'x',
            _ => '-',
        });
    }
    Ok(out)
}

/// Where nothing in `m` sounds, a letter a sixteenth: `x` where a rest begins, `=`
/// as long as it lasts, `.` where somebody sounds. As a pulse it lets through what
/// is played there, and nothing else.
pub fn rests(m: &Music) -> R<String> {
    let steps = m.len.0.times(16)?.floor().max(0);
    let mut full = vec![false; steps as usize];
    // (What only grazes a sixteenth is not in it: a swung or a pushed note.)
    let hair = Q::ratio::<1, 64>();
    for e in &m.events {
        if !matches!(
            e.what,
            What::Note { .. } | What::Hit { .. } | What::Palm { .. }
        ) {
            continue;
        }
        let from = e.at.plus(hair)?.times(16)?.floor().max(0) as usize;
        let to = e.at.plus(e.len)?.minus(hair)?.times(16)?.floor();
        let to = (to.max(0) as usize).max(from);
        for f in full.iter_mut().take(to + 1).skip(from) {
            *f = true;
        }
    }
    let mut out = String::new();
    let mut was = true;
    for (i, now) in full.iter().enumerate() {
        if i > 0 && i % 16 == 0 {
            out.push('|');
        }
        out.push(match (now, was) {
            (true, _) => '.',
            (false, true) => 'x',
            (false, false) => '=',
        });
        was = *now;
    }
    Ok(out)
}

// ---- To the deck -------------------------------------------------------

/// One thing the deck is asked to do.
struct Piece {
    at: Q,
    len: Q,
    read: Read,
    /// Struck so many times, each stroke so much of the one before, and so
    /// many semitones above it; `stroke` is how long the first is.
    struck: Option<(u16, Option<f32>, f32)>,
    stroke: Q,
}

/// Whether `t` is on a sixteenth of its bar.
fn on_line(t: Q, bar: Q) -> R<bool> {
    let from = bar.times(t.over(bar)?.floor())?;
    Ok(t.minus(from)?.times(16)?.den() == 1)
}

/// Whether two heads are put down on the same place to run the same way.
fn same_head(a: (&Read, Q), b: (&Read, Q)) -> R<bool> {
    Ok(a.0.how == How::Runs
        && b.0.how == How::Runs
        && a.0.cue == b.0.cue
        && a.0.crush == b.0.crush
        && size(a.0.speed)? == size(b.0.speed)?
        && a.0.onward() == b.0.onward()
        && a.0.start(a.1)? == b.0.start(b.1)?)
}

/// The heads of `events` in order, when and how long: one at a time, a later
/// one taking the tape from an earlier, and the pieces of one gesture joined.
pub(super) fn heads(events: &[Event]) -> R<Vec<(Q, Q, Read)>> {
    let mut reads: Vec<(Q, Q, Read)> = Vec::new();
    for e in events {
        let What::Read(r) = &e.what else { continue };
        while let Some((at, len, was)) = reads.last_mut() {
            if at.plus(*len)? <= e.at {
                break;
            }
            let left = e.at.minus(*at)?;
            if left <= Q::ZERO {
                reads.pop();
                continue;
            }
            *was = was.window(*len, Q::ZERO, left)?;
            *len = left;
        }
        if let Some((at, len, was)) = reads.last_mut()
            && at.plus(*len)? == e.at
            && was.runs_into(*len, r, e.len)?
        {
            if was.back {
                was.into = r.into;
            }
            *len = len.plus(e.len)?;
            continue;
        }
        reads.push((e.at, e.len, (**r).clone()));
    }
    Ok(reads)
}

/// What a deck does, in order: what is struck again and again inside a
/// sixteenth is one play of so many strokes.
fn pieces(events: &[Event], bar: Q) -> R<Vec<Piece>> {
    let reads = heads(events)?;
    let mut out = Vec::new();
    let mut i = 0;
    while let Some((at, len, read)) = reads.get(i) {
        let (mut end, mut n) = (at.plus(*len)?, 1usize);
        let (mut ratio, mut climb) = (Q::BAR, 0);
        // (A slice said again on the next sixteenth is another slice.)
        let whole = on_line(*at, bar)? && len.times(16)?.den() == 1;
        while !whole && n < 64 && !(n > 1 && on_line(end, bar)?) {
            let (Some(was), Some(next)) = (reads.get(i + n - 1), reads.get(i + n)) else {
                break;
            };
            if next.0 != end || !same_head((read, *len), (&next.2, next.1))? {
                break;
            }
            let (r, c) = (next.1.over(was.1)?, next.2.cents - was.2.cents);
            if n == 1 {
                (ratio, climb) = (r, c);
            }
            let near = r <= Q::BAR && r >= Q::ratio::<3, 10>() && c.abs() <= 1_200;
            if !near || (r, c) != (ratio, climb) {
                break;
            }
            // (A deck's strokes all start on one place of the reel.)
            if c != 0 && next.2.start(next.1)? != Q::ZERO {
                break;
            }
            end = end.plus(next.1)?;
            n += 1;
        }
        // (Strokes that shrink by a hair more or less are one roll still.)
        let mut uneven = None;
        if !whole {
            let (mut lens, mut to) = (vec![*len], at.plus(*len)?);
            let up = reads.get(i + 1).map_or(0, |x| x.2.cents - read.cents);
            while let (Some(was), Some(next)) =
                (reads.get(i + lens.len() - 1), reads.get(i + lens.len()))
                && lens.len() < 64
                && !(lens.len() > 1 && on_line(to, bar)?)
                && next.0 == to
                && next.2.cents - was.2.cents == up
                && up.abs() <= 1_200
                && same_head((read, *len), (&next.2, next.1))?
                && (up == 0 || next.2.start(next.1)? == Q::ZERO)
            {
                lens.push(next.1);
                to = to.plus(next.1)?;
            }
            if lens.len() > n
                && let Some(r) = shrinks(&lens)
            {
                (n, end, climb) = (lens.len(), to, up);
                uneven = Some(r as f32);
            }
        }
        let struck = (n > 1).then(|| {
            let r = (ratio != Q::BAR).then(|| ratio.to_f64() as f32);
            (n as u16, uneven.or(r), climb as f32 / 100.0)
        });
        out.push(Piece {
            at: *at,
            len: end.minus(*at)?,
            read: read.clone(),
            struck,
            stroke: *len,
        });
        i += n;
    }
    Ok(out)
}

/// Where the slices of a reel begin: each on the stroke struck there.
struct Slices {
    starts: Vec<Q>,
    end: Q,
}

impl Slices {
    fn of(take: &Take) -> R<Slices> {
        let n = take.length.times(16)?.floor().max(1);
        let mut starts = Vec::new();
        for k in 0..n {
            let line = Q::sixteenths(k);
            let until = line.plus(Q::ratio::<1, 32>())?;
            let near = |m: &&(Q, Mark)| m.0 >= line && m.0 < until;
            starts.push(
                (take.marks.iter().filter(near))
                    .map(|m| m.0)
                    .min()
                    .unwrap_or(line),
            );
        }
        Ok(Slices {
            starts,
            end: take.length.plus(take.tail)?,
        })
    }

    fn start(&self, k: i64) -> Q {
        let own = |k| self.starts.get(k).copied().unwrap_or(self.end);
        usize::try_from(k).map_or(Q::ZERO, own)
    }

    fn slice(&self, k: i64) -> usize {
        usize::try_from(k.max(0)).map_or(0, |k| k.min(self.starts.len().saturating_sub(1)))
    }

    /// The tape a head crosses from `a` to `b` past the stroke of slice
    /// `cue`, up to where the next stroke would be heard; none past the
    /// reel's end.
    fn stretch(&self, cue: i64, a: Q, b: Q) -> R<Option<(Q, Q)>> {
        // (To a hair: a speed that is no fraction lands beside its line.)
        const HAIR: f64 = 1e-4;
        let line = |x: Q| 16.0 * x.to_f64() + cue as f64;
        let up = |x: Q| (line(x) - HAIR).ceil() as i64;
        let down = |x: Q| (line(x) + HAIR).floor() as i64;
        let (lo, hi) = if a < b {
            (self.start(cue).plus(a)?, self.start(up(b)))
        } else {
            let exact = a.times(16)?.den() == 1;
            let next = self.start(up(a));
            let top = if exact {
                next
            } else {
                next.min(self.start(cue).plus(a)?)
            };
            (self.start(down(b)), top)
        };
        let (lo, hi) = (fine(lo.max(Q::ZERO))?, fine(hi.min(self.end))?);
        Ok((lo < hi).then_some((lo, hi)))
    }
}

/// `q` where a deck's clock can hold it (a sample is longer).
fn fine(q: Q) -> R<Q> {
    if TICK % q.den() == 0 {
        return Ok(q);
    }
    Q::bars((q.to_f64() * TICK as f64).round() as i64).over(Q::bars(TICK))
}

impl Piece {
    fn semis(&self) -> f32 {
        let cents = self.read.cents as f32 / 100.0;
        if matches!(self.read.how, How::Smears(_)) || self.read.speed == Q::BAR {
            return cents;
        }
        (12.0 * self.read.speed.to_f64().abs().log2()) as f32 + cents
    }

    /// The slices it plays over `steps` sixteenths, and what is done to
    /// them. None if there is no tape there.
    fn play(&self, slices: &Slices, step: u32, steps: u32, on_grid: bool) -> R<Option<Play>> {
        let r = &self.read;
        let start = r.start(self.stroke)?;
        let (mut part, mut cross) = (None, None);
        let (a, b, forward) = if let How::Brakes(_) = r.how {
            let of = |t: Q| -> R<f32> { Ok(t.over(r.whole)?.to_f64() as f32) };
            let (x, y) = (of(r.into)?, of(r.into.plus(self.len)?)?);
            if (x, y) != (0.0, 1.0) || r.back {
                part = Some(if r.back { (y, x) } else { (x, y) });
            }
            (r.reach(Q::ZERO)?, r.reach(r.whole)?, r.speed > Q::ZERO)
        } else if let How::Moves(_) = r.how {
            let of = |t: Q| -> R<f32> { Ok(t.over(r.whole)?.to_f64() as f32) };
            let (x, y) = (of(r.into)?, of(r.into.plus(self.len)?)?);
            if (x, y) != (0.0, 1.0) || r.back {
                part = Some(if r.back { (y, x) } else { (x, y) });
            }
            // (All the tape the hand goes over, the furthest it gets.)
            let start = r.reach(Q::ZERO)?;
            let mut far = start;
            for k in 1..=64 {
                let at = r.reach(r.whole.scale(Q::bars(k).over(Q::bars(64))?)?)?;
                far = if r.speed > Q::ZERO {
                    far.max(at)
                } else {
                    far.min(at)
                };
            }
            (start, far, r.speed > Q::ZERO)
        } else {
            let far = size(r.reach(self.stroke)?.minus(r.reach(Q::ZERO)?)?)?;
            let end = if r.onward() {
                start.plus(far)?
            } else {
                start.minus(far)?
            };
            (start, end, r.onward())
        };
        if matches!(r.how, How::Smears(_)) && size(r.speed)? != Q::BAR {
            cross = Some(size(r.speed)?.to_f64() as f32);
        }
        // (Slices as they were cut, played at their own speed: the deck
        // knows where those are.)
        let sliced = if forward {
            a == Q::ZERO
        } else {
            b == Q::ZERO && self.struck.is_none() && a.times(16)?.den() == 1
        };
        let own = on_grid
            && sliced
            && size(r.speed)? == Q::BAR
            && r.cents == 0
            && part.is_none()
            && !matches!(r.how, How::Moves(_));
        let reads = if own {
            None
        } else {
            let Some((from, to)) = slices.stretch(r.cue, a, b)? else {
                return Ok(None);
            };
            Some(Stretch {
                from,
                to,
                part,
                cross,
            })
        };
        let mut edits = Vec::new();
        if !forward {
            edits.push(Edit::Reverse);
        }
        let semis = self.semis();
        if semis != 0.0 {
            edits.push(Edit::Pitch(semis));
        }
        if let Some((n, ratio, fall)) = self.struck {
            edits.push(Edit::Strike { n, ratio, fall });
        }
        match r.how {
            How::Brakes(power) => edits.push(Edit::Brake(power)),
            How::Moves(Speed::Bend(b)) => edits.push(Edit::Bend(b)),
            How::Moves(Speed::Glide(g)) => edits.push(Edit::Slide(g)),
            How::Moves(_) => {}
            How::Smears(cloud) => edits.push(Edit::Smear(cloud)),
            How::Runs => {}
        }
        Ok(Some(Play {
            step,
            steps,
            edits,
            reads,
        }))
    }
}

/// A deck: its phrases, where its air changes, and how it is crushed.
pub struct Deck {
    pub phrases: Vec<Cuts>,
    pub airs: Vec<(Q, Air)>,
    pub crush: Option<Box<(Line, Line)>>,
}

/// What a bar's phrase is so far: its sixteenths from one of them on.
struct Run {
    from: u32,
    ground: Vec<usize>,
    plays: Vec<Play>,
    sounds: bool,
}

impl Run {
    fn at(from: u32) -> Run {
        Run {
            from,
            ground: Vec::new(),
            plays: Vec::new(),
            sounds: false,
        }
    }

    /// Nothing up to sixteenth `to` of the bar.
    fn rests(&mut self, to: u32, slices: &Slices, base: i64) {
        while self.from + (self.ground.len() as u32) < to {
            let i = self.ground.len() as u32;
            self.ground
                .push(slices.slice(base + i64::from(self.from + i)));
            self.plays.push(Play {
                step: i,
                steps: 1,
                edits: vec![Edit::Rest],
                reads: None,
            });
        }
    }

    fn close(self, bar: Q, out: &mut Vec<Cuts>) -> R<()> {
        if self.sounds {
            out.push(Cuts {
                at: bar.plus(Q::sixteenths(i64::from(self.from)))?,
                step: Q::sixteenths(1),
                ground: self.ground,
                plays: self.plays,
            });
        }
        Ok(())
    }
}

/// A take's reads as its deck plays them: a phrase a bar where they fall on
/// its sixteenths, and one of its own for each that does not.
pub fn deck(take: &Take, events: &[Event], bar: Q) -> R<Deck> {
    let slices = Slices::of(take)?;
    let steps = bar.times(16)?.floor().max(1) as u32;
    let all = pieces(events, bar)?;
    let mut out = Deck {
        phrases: Vec::new(),
        airs: Vec::new(),
        crush: crushed(&all)?,
    };
    let which = |p: &Piece| -> R<i64> { Ok(p.at.over(bar)?.floor()) };
    let mut left = all.as_slice();
    // (Until when what an earlier bar began goes on.)
    let mut busy = Q::ZERO;
    while let Some(first) = left.first() {
        let k = which(first)?;
        let here = bar.times(k)?;
        let mut n = 0;
        while let Some(p) = left.get(n)
            && which(p)? == k
        {
            n += 1;
        }
        let (own, rest) = left.split_at(n);
        left = rest;
        out.airs.push((here, first.read.air));
        let base = 16 * first.read.cue.div_euclid(16);
        let after = |t: Q| -> R<u32> {
            let t = t.minus(here)?.times(16)?;
            Ok((t.floor() + i64::from(t.den() != 1)).max(0) as u32)
        };
        let mut run = Run::at(after(busy)?);
        for p in own {
            let (from, held) = (p.at.minus(here)?.times(16)?, p.len.times(16)?);
            let end = from.plus(held)?;
            let on_grid = from.den() == 1 && held.den() == 1 && end <= Q::bars(i64::from(steps));
            if on_grid {
                let (from, held) = (from.num() as u32, held.num() as u32);
                run.rests(from, &slices, base);
                let step = run.ground.len() as u32;
                let Some(play) = p.play(&slices, step, held, true)? else {
                    continue;
                };
                (run.ground).extend((0..held).map(|k| slices.slice(p.read.cue + i64::from(k))));
                if held > 1 || !play.edits.is_empty() || play.reads.is_some() {
                    run.plays.push(play);
                }
                run.sounds = true;
                continue;
            }
            run.rests(from.floor().max(0) as u32, &slices, base);
            run.close(here, &mut out.phrases)?;
            busy = p.at.plus(p.len)?;
            run = Run::at(after(busy)?);
            let (at, to) = (fine(p.at)?, fine(p.at.plus(p.len)?)?);
            let (true, Some(play)) = (at < to, p.play(&slices, 0, 1, false)?) else {
                continue;
            };
            out.phrases.push(Cuts {
                at,
                step: to.minus(at)?,
                ground: vec![slices.slice(p.read.cue)],
                plays: vec![play],
            });
        }
        run.rests(steps, &slices, base);
        run.close(here, &mut out.phrases)?;
    }
    Ok(out)
}

/// The crusher ridden: open but where the tape is crushed.
fn crushed(all: &[Piece]) -> R<Option<Box<(Line, Line)>>> {
    const OPEN: (f32, f32) = (16.0, 1.0);
    const EDGE: Q = Q::ratio::<1, 1024>();
    if all.iter().all(|p| p.read.crush.is_none()) {
        return Ok(None);
    }
    let rate = |hold: f32| RATE as f32 / hold;
    let (mut bits, mut held) = (Line::new(), Line::new());
    let first = all.first().filter(|p| p.at == Q::ZERO);
    let first = first.and_then(|p| p.read.crush).unwrap_or(OPEN);
    bits.to(Q::ZERO, first.0)?;
    held.to(Q::ZERO, rate(first.1))?;
    let mut was = (Q::ZERO, first);
    let mut to = |at: Q, now: (f32, f32)| -> R<()> {
        if now == was.1 {
            return Ok(());
        }
        let edge = at.minus(EDGE)?;
        if edge > was.0 {
            bits.to(edge, was.1.0)?;
            held.to(edge, rate(was.1.1))?;
        }
        bits.to(at, now.0)?;
        held.to(at, rate(now.1))?;
        was = (at, now);
        Ok(())
    };
    let mut end = Q::ZERO;
    for p in all {
        if p.at > end {
            to(end, OPEN)?;
        }
        to(p.at, p.read.crush.unwrap_or(OPEN))?;
        end = p.at.plus(p.len)?;
    }
    to(end, OPEN)?;
    Ok(Some(Box::new((bits, held))))
}
