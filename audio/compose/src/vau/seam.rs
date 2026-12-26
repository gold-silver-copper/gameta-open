//! What joins two scenes of a song. A line of a song between them that lasts
//! no time of its own, `(leading-in 2 (lead ...))`, sounds before the line it
//! stands on or after it: in the last beats of the scene that ends there, over
//! the first of the one that begins. Whoever it gives something to does that
//! for as long, and nothing else; everybody else plays on.
//!   (The words here only say where music goes. What it is, a page's seams
//! write themselves, from the two scenes they join: `songs/seams.vau`.)

use super::eval::{Eval, Here, R, Value, changed, refused, version_of};
use super::ground::Chord;
use super::music::{Event, Music, Pull, What};
use super::prims::{bars, before_the_end};
use super::read::Node;
use crate::pattern::time::{Q, Refused};
use std::collections::BTreeMap;
use std::rc::Rc;

/// How long after a stroke it still counts as struck with it (bars).
const HAIR: Q = Q::ratio::<1, 64>();

fn sounds(e: &Event) -> bool {
    matches!(
        e.what,
        What::Note { .. }
            | What::Hit { .. }
            | What::Read(_)
            | What::Sweep { .. }
            | What::Sway { .. }
    )
}

/// Something of the seam's own that is no sound, over these bars.
fn mark(call: &Node, part: Option<Rc<str>>, at: Q, len: Q, what: What) -> Event {
    Event {
        at,
        len,
        part,
        what,
        by: call.at.clone(),
        light: None,
        line: None,
        pull: Pull::Settles,
    }
}

/// Lines played as they will be, and nothing left of it: what a scene rewrites
/// on its way it has not rewritten yet.
fn glanced(ev: &mut Eval, call: &Node, lines: &[Node], here: &Here) -> R<Music> {
    let mut m = ev.imagined(here, |ev, here| ev.together(lines, here))?;
    ev.forget_what_is_not(call, &mut m);
    // (What a phrase has become is in force from the line on: what is heard of
    // it before is the seam's, and is lit there.)
    m.told.retain(|t| version_of(&t.site).is_none());
    for e in m.events.iter_mut().filter(|e| version_of(&e.by).is_some()) {
        (e.by, e.light) = (call.at.clone(), None);
    }
    Ok(m)
}

fn beats<'a>(ev: &mut Eval, call: &Node, x: &'a [Node], here: &Here) -> R<(Q, &'a [Node])> {
    let [n, rest @ ..] = x else {
        return call.fault(format!("({} beats ...)", call.head().unwrap_or("this")));
    };
    let q = ev.num(n, here)?;
    if q <= Q::ZERO || q > Q::bars(16) {
        return n.fault("a seam is from a moment to sixteen beats long");
    }
    Ok((bars(n, q)?, rest))
}

/// `(leading-in 2 music)`: so that it ends on the line, two beats before it
/// until there; of what is longer, a scene say, the last two beats.
/// `(growing-in 4 music)`: the same, out of nothing, louder and louder.
pub(super) fn leading_in(
    ev: &mut Eval,
    call: &Node,
    x: &[Node],
    here: &Here,
    grows: bool,
) -> R<Value> {
    let (len, lines) = beats(ev, call, x, here)?;
    let m = glanced(ev, call, lines, &changed(here, |w| w.bars = len))?;
    let of = |ev: &Eval| -> Result<Music, Refused> {
        let back = before_the_end(ev, len)?;
        let (mut piece, from) = if m.len.0 > len {
            let from = m.len.0.minus(back)?;
            (m.through(from, from.plus(len)?)?, Q::ZERO.minus(back)?)
        } else {
            let late = len.minus(m.len.0)?;
            (m.clone(), Q::ZERO.minus(back)?.plus(late)?)
        };
        piece.events.retain(sounds);
        let mut out = Music::default();
        out.over(&piece, from)?;
        out.len = Default::default();
        if grows {
            for (who, _) in given(&out.events)? {
                let part = Some(who);
                out.events
                    .push(mark(call, part, Q::ZERO.minus(back)?, back, What::Grows));
            }
        }
        Ok(out)
    };
    let out = of(ev).map_err(|e| refused(call, e))?;
    Ok(Value::Music(Rc::new(out)))
}

/// `(overhanging 4 music)`: its first four beats, over the scene that begins,
/// as loud as the one that ends.
pub(super) fn overhanging(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let (len, lines) = beats(ev, call, x, here)?;
    let m = glanced(ev, call, lines, &changed(here, |w| w.bars = len))?;
    let of = || -> Result<Music, Refused> {
        let mut out = m.slice(Q::ZERO, len)?;
        out.events.retain(sounds);
        for (who, (_, to)) in given(&out.events)? {
            out.events
                .push(mark(call, Some(who), Q::ZERO, to, What::Lingers));
        }
        out.len = Default::default();
        Ok(out)
    };
    Ok(Value::Music(Rc::new(of().map_err(|e| refused(call, e))?)))
}

fn players(ev: &Eval, names: &[Node]) -> R<Vec<Rc<str>>> {
    let mut out = Vec::new();
    for w in names {
        match w.word() {
            Some(name) if ev.song.players.iter().any(|p| &*p.name == name) => {
                out.push(name.into());
            }
            _ => return w.fault(format!("no such player {w}")),
        }
    }
    Ok(out)
}

/// `(held-over 4 held)`: what that player struck last goes on for four beats
/// of the scene that begins: the notes of it that are in the chord there; and
/// if none is, its highest, which will have to go somewhere.
pub(super) fn held_over(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let (len, who) = beats(ev, call, x, here)?;
    let who = players(ev, who)?;
    if who.is_empty() {
        return call.fault("(held-over beats player...)");
    }
    let mut out = Music::default();
    let over = What::Over(who.into());
    out.events.push(mark(call, None, Q::ZERO, len, over));
    Ok(Value::Music(Rc::new(out)))
}

/// `(only-left 1 hats lead)`: for the last beat nobody but those; and if it
/// names nobody, a stop, in which the hall is heard.
pub(super) fn only_left(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let (len, left) = beats(ev, call, x, here)?;
    let left = players(ev, left)?;
    let what = if left.is_empty() {
        What::Hush
    } else {
        let others = ev.song.players.iter().map(|p| p.name.clone());
        What::Out(others.filter(|p| !left.contains(p)).collect())
    };
    let back = before_the_end(ev, len).map_err(|e| refused(call, e))?;
    let from = Q::ZERO.minus(back).map_err(|e| refused(call, e))?;
    let mut out = Music::default();
    out.events.push(mark(call, None, from, back, what));
    Ok(Value::Music(Rc::new(out)))
}

/// `(just-said)`: the scene that has just been played, as it was said then:
/// its lines, whatever its name says by now.
pub(super) fn just_said(ev: &mut Eval, call: &Node, x: &[Node], _: &Here) -> R<Value> {
    match (&ev.scene, x) {
        (Some(n), []) => Ok(Value::Code(n.clone())),
        (None, []) => call.fault("no scene has been played yet"),
        _ => call.fault("(just-said)"),
    }
}

/// `(only-for drop drums hats)`: of a scene, what those play.
pub(super) fn only_for(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [m, who @ ..] = x else {
        return call.fault("(only-for music player...)");
    };
    let who = players(ev, who)?;
    let mut m = ev.music(m, here)?;
    let theirs = |e: &Event| e.part.as_ref().is_some_and(|p| who.contains(p));
    let own = Rc::make_mut(&mut m);
    own.events.retain(theirs);
    let others = |t: &super::music::Told| t.who.as_ref().is_some_and(|p| !who.contains(p));
    own.told.retain(|t| !others(t));
    Ok(Value::Music(m))
}

/// `(one-blow music)`: what is struck in it at the very first, and rings for as
/// long as the bars there are.
pub(super) fn one_blow(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let m = ev.together(x, here)?;
    let mut out = Music::rest(here.world.bars);
    for e in m.events.iter().filter(|e| sounds(e) && e.at <= HAIR) {
        let len = match e.what {
            What::Note { .. } => here.world.bars.minus(e.at).map_err(|x| refused(call, x))?,
            _ => e.len,
        };
        out.events.push(Event { len, ..e.clone() });
    }
    Ok(Value::Music(Rc::new(out)))
}

type Spans = BTreeMap<Rc<str>, (Q, Q)>;

/// Who is given something, from when to when.
fn given(events: &[Event]) -> Result<Spans, Refused> {
    let mut out = Spans::new();
    for e in events.iter().filter(|e| sounds(e)) {
        let Some(who) = &e.part else {
            return Err(Refused(format!("{}: nobody plays this", e.by)));
        };
        let end = e.at.plus(e.len)?;
        let own = out.entry(who.clone()).or_insert((e.at, end));
        *own = (own.0.min(e.at), own.1.max(end));
    }
    Ok(out)
}

/// What `who` plays from `from` to `to` gone; what they hold as that is over
/// they come in on.
fn cut(events: &mut Vec<Event>, who: &str, from: Q, to: Q) -> Result<(), Refused> {
    let mut kept = Vec::with_capacity(events.len());
    for mut e in events.drain(..) {
        let end = e.at.plus(e.len)?;
        if e.part.as_deref() != Some(who) || !sounds(&e) || end <= from || e.at >= to {
            kept.push(e);
        } else if matches!(e.what, What::Read(_)) {
            kept.extend(e.within(e.at, from)?);
            kept.extend(e.within(to, end)?);
        } else if e.at < from {
            e.len = from.minus(e.at)?;
            kept.push(e);
        } else if end > to && matches!(e.what, What::Note { .. }) {
            kept.extend(e.within(to, end)?);
        }
    }
    *events = kept;
    Ok(())
}

/// The seam laid over the end of the song so far, and `scene` as it begins
/// after that.
pub(super) fn joined(
    song: &mut Music,
    seam: &Music,
    scene: &Music,
    keep: Q,
) -> Result<Music, Refused> {
    let line = song.len.0;
    let mut scene = scene.clone();
    let first = scene.events.iter().find_map(|e| match e.what {
        What::Stands(c) if e.at == Q::ZERO => Some(c),
        _ => None,
    });
    for (who, (from, to)) in given(&seam.events)? {
        if from < Q::ZERO {
            cut(&mut song.events, &who, line.plus(from)?, line)?;
        }
        if to > Q::ZERO {
            cut(&mut scene.events, &who, Q::ZERO, to)?;
        }
    }
    for e in &seam.events {
        match &e.what {
            What::Out(who) => {
                let from = line.plus(e.at)?;
                for w in who.iter() {
                    cut(&mut song.events, w, from, from.plus(e.len)?)?;
                }
            }
            What::Over(who) => {
                for w in who.iter() {
                    if hold(&mut song.events, w, (line, e.len), first, keep)? {
                        cut(&mut scene.events, w, Q::ZERO, e.len)?;
                    }
                }
            }
            _ => song.events.push(Event {
                at: line.plus(e.at)?,
                ..e.clone()
            }),
        }
    }
    // (A seam lasts no time, and is told for as long as it is heard.)
    let mut span = (Q::ZERO, Q::ZERO);
    for e in &seam.events {
        span = (span.0.min(e.at), span.1.max(e.at.plus(e.len)?));
    }
    for t in &seam.told {
        let (at, len) = if t.len == Q::ZERO {
            (span.0, span.1.minus(span.0)?)
        } else {
            (t.at, t.len)
        };
        song.told.push(super::music::Told {
            at: line.plus(at)?,
            len,
            ..t.clone()
        });
    }
    Ok(scene)
}

/// What `who` struck last, if that was in the last bar, held over the line for
/// `len`. Whether there was anything. (Of each bar `keep` of it is heard.)
fn hold(
    events: &mut [Event],
    who: &str,
    (line, len): (Q, Q),
    on: Option<Chord>,
    keep: Q,
) -> Result<bool, Refused> {
    let heard = |t: Q| t.minus(Q::bars(t.floor())).is_ok_and(|t| t < keep);
    let note = |e: &Event| match e.what {
        What::Note { pitch, .. } if e.part.as_deref() == Some(who) && heard(e.at) => Some(pitch),
        _ => None,
    };
    let last = (events.iter())
        .filter(|e| note(e).is_some() && e.at < line)
        .map(|e| e.at)
        .max();
    let Some(last) = last.filter(|t| line.minus(*t).is_ok_and(|d| d <= Q::BAR)) else {
        return Ok(false);
    };
    let with = |e: &Event| e.at <= last && last.minus(e.at).is_ok_and(|d| d <= HAIR);
    let struck: Vec<f32> = (events.iter())
        .filter(|e| with(e))
        .filter_map(&note)
        .collect();
    let top = struck.iter().copied().fold(f32::MIN, f32::max);
    let fits = |p: f32| on.is_none_or(|c| c.has(p));
    let any = struck.iter().any(|p| fits(*p));
    for e in events.iter_mut().filter(|e| with(e)) {
        let stays = note(e).is_some_and(|p| if any { fits(p) } else { p == top });
        if stays {
            e.len = line.plus(len)?.minus(e.at)?;
        }
    }
    Ok(true)
}
