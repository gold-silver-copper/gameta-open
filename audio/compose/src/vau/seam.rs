//! What joins two scenes of a song. A line of a song between them that lasts
//! no time of its own, `(leading-in 2 (lead ...))`, sounds before the line it
//! stands on or after it: in the last beats of the scene that ends there, over
//! the first of the one that begins. Whoever it gives something to does that
//! for as long, and nothing else; everybody else plays on.
//!   (The words here only say where music goes. What it is, a page's seams
//! write themselves, from the two scenes they join: `songs/seams.vau`.)

use super::eval::{Eval, Here, R, Value, changed, refused};
use super::ground::{Chord, Ground, nearest};
use super::music::{Event, Joint, Music, Pull, Swing, What};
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
        What::Note { .. } | What::Hit { .. } | What::Read(_) | What::Sweep { .. }
    )
}

/// What a player's hands do besides, while something sounds.
fn turns(e: &Event) -> bool {
    matches!(e.what, What::Sway { .. } | What::Turn { .. })
}

/// `len` heard after a line, in bars written in four: of each bar the song's
/// metre keeps only so much.
fn after_the_line(ev: &Eval, len: Q) -> Result<Q, Refused> {
    let keep = ev.song.meter;
    if keep <= Q::ZERO || keep >= Q::BAR {
        return Ok(len);
    }
    let whole = Q::bars(len.over(keep)?.floor());
    whole.plus(len.minus(keep.scale(whole)?)?)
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

/// Lines played as they will be when they begin, and nothing left of it: what a
/// scene rewrites on its way it has not rewritten yet.
fn glanced(ev: &mut Eval, call: &Node, lines: &[Node], here: &Here) -> R<Music> {
    let outer = std::mem::replace(&mut ev.first_round, true);
    let m = ev.imagined(here, |ev| ev.together(lines, here));
    ev.first_round = outer;
    let mut m = m?;
    ev.forget_what_is_not(call, &mut m);
    // (It is the seam that is heard, and nobody says the phrase yet, or still:
    // so the seam is lit, and nothing in the scenes.)
    m.told.clear();
    for e in &mut m.events {
        e.light = None;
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
        let (mut piece, back) = if m.len.0 > len {
            // (A scene is in the song's bars already.)
            let back = before_the_end(ev, len)?;
            (m.through(m.len.0.minus(back)?, m.len.0)?, back)
        } else {
            // (And these are beats, each to be heard: they go into its bars.)
            let back = before_the_end(ev, m.len.0)?;
            let mut lines = Vec::new();
            let mut line = m.len.0;
            while ev.song.meter < Q::BAR && line > ev.song.meter {
                line = line.minus(ev.song.meter)?;
                lines.push(line);
            }
            lines.reverse();
            let to = |t: Q| Ok((back.minus(before_the_end(ev, m.len.0.minus(t)?)?)?, true));
            (m.retimed(&lines, to)?, back)
        };
        let from = Q::ZERO.minus(back)?;
        piece.events.retain(|e| sounds(e) || turns(e));
        let mut out = Music::default();
        out.over(&piece, from)?;
        out.len = Default::default();
        let how = if grows { Joint::Grown } else { Joint::Early };
        for (who, _) in given(&out.events)? {
            out.events
                .push(mark(call, Some(who), from, back, What::Joins(how)));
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
    let len = after_the_line(ev, len).map_err(|e| refused(call, e))?;
    let m = glanced(ev, call, lines, &changed(here, |w| w.bars = len))?;
    let of = || -> Result<Music, Refused> {
        let mut out = m.slice(Q::ZERO, len)?;
        out.events.retain(|e| sounds(e) || turns(e));
        for (who, (_, to)) in given(&out.events)? {
            out.events
                .push(mark(call, Some(who), Q::ZERO, to, What::Joins(Joint::Late)));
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

/// `(held-over 4 lead held)`: what the first of them who still sounds struck
/// last goes on for four beats of the scene that begins: the notes of it that
/// are in the chord there; and if none is, its highest, which will have to go
/// somewhere. `(held-over 4 (follows bass))`: one who stands on the chords holds
/// only what is in them, for as long as it is, and if nothing is steps to the
/// new one. `(held-over 4 wub (rates 4 2 1))`: and its mouth moves so meanwhile,
/// a beat an item, and as the last one says from there on.
pub(super) fn held_over(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let (len, who) = beats(ev, call, x, here)?;
    let (who, swings) = match who {
        [who @ .., sway] if sway.head() == Some("rates") => {
            let all = super::prims::swings(ev, sway, here)?;
            (who, all.into_iter().map(|s| s.1).collect())
        }
        who => (who, Vec::new()),
    };
    if who.is_empty() {
        return call.fault("(held-over beats player...)");
    }
    let mut all = Vec::new();
    for w in who {
        let (name, follows) = match w.list() {
            Some([_, name]) if w.head() == Some("follows") => (name, true),
            _ => (w, false),
        };
        let named = players(ev, std::slice::from_ref(name))?;
        all.extend(named.into_iter().map(|p| (p, follows)));
    }
    let len = after_the_line(ev, len).map_err(|e| refused(call, e))?;
    let mut out = Music::default();
    let over = What::Over(all.into(), swings.into());
    out.events.push(mark(call, None, Q::ZERO, len, over));
    Ok(Value::Music(Rc::new(out)))
}

/// `(only-left 1 hats lead)`: for the last beat nobody but those; and if it
/// names nobody, a stop, in which the hall is heard. `(silent-are 4 guitars)`:
/// for the last four beats those are silent, and everybody else plays on.
pub(super) fn only_left(
    ev: &mut Eval,
    call: &Node,
    x: &[Node],
    here: &Here,
    but: bool,
) -> R<Value> {
    let (len, left) = beats(ev, call, x, here)?;
    let left = players(ev, left)?;
    let what = if but {
        if left.is_empty() {
            return call.fault("(silent-are beats player...)");
        }
        What::Out(left.into())
    } else if left.is_empty() {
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

/// How what is taken out of a scene is on the chords where it is heard.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Taken {
    AsItIs,
    /// A tune: its long notes go to the nearest in them.
    Sung,
    /// All of it goes with their roots.
    Along,
}

/// `(only-for drop drums hats)`: of a scene, what those play. `(taken-over drop
/// bass keys)`: the same, to be heard elsewhere: over the chords there they play
/// what they play over their own. `(sung-over drop lead)`: a tune, heard
/// elsewhere: whatever it stood on, there it leans on the chords.
pub(super) fn only_for(
    ev: &mut Eval,
    call: &Node,
    x: &[Node],
    here: &Here,
    how: Taken,
) -> R<Value> {
    let [m, who @ ..] = x else {
        let word = call.head().unwrap_or("only-for");
        return call.fault(format!("({word} music player...)"));
    };
    let who = players(ev, who)?;
    let mut m = ev.music(m, here)?;
    let theirs = |e: &Event| e.part.as_ref().is_some_and(|p| who.contains(p));
    let chords = chords(&m);
    let own = Rc::make_mut(&mut m);
    if how == Taken::Along {
        for w in &who {
            go_along(&mut own.events, w, &chords);
        }
    }
    for e in own.events.iter_mut().filter(|_| how == Taken::Sung) {
        if e.pull == Pull::Free && matches!(e.what, What::Note { .. }) {
            e.pull = Pull::Settles;
        }
    }
    own.events.retain(theirs);
    let others = |t: &super::music::Told| t.who.as_ref().is_some_and(|p| !who.contains(p));
    own.told.retain(|t| !others(t));
    Ok(Value::Music(m))
}

/// `(first-stroke music)`: what is struck in it at the very first, and rings for as
/// long as the bars there are.
pub(super) fn first_stroke(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let m = ev.together(x, here)?;
    let mut out = Music::rest(here.world.bars);
    for e in m.events.iter().filter(|e| e.at <= HAIR) {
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

/// What `who` plays from `from` to `to` gone, and what their hands do; what they
/// hold as that is over they come in on.
fn cut(events: &mut Vec<Event>, who: &str, from: Q, to: Q) -> Result<(), Refused> {
    let mut kept = Vec::with_capacity(events.len());
    for mut e in events.drain(..) {
        let end = e.at.plus(e.len)?;
        let theirs = e.part.as_deref() == Some(who) && (sounds(&e) || turns(&e));
        if !theirs || end <= from || e.at >= to {
            kept.push(e);
        } else if turns(&e) || matches!(e.what, What::Read(_)) {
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
    key: u16,
) -> Result<Music, Refused> {
    let line = song.len.0;
    let mut scene = scene.clone();
    let mut last = song.events.iter().rev();
    let last = last.find(|e| matches!(e.what, What::Section { .. }));
    let before = Q::ZERO.minus(last.map_or(line, |e| e.len))?;
    for e in &seam.events {
        if e.at < before || e.at.plus(e.len)? > scene.len.0 {
            return Err(Refused(format!(
                "{}: a seam reaches no further than the two scenes it joins",
                e.by
            )));
        }
    }
    for (who, (from, to)) in given(&seam.events)? {
        if from < Q::ZERO {
            cut(&mut song.events, &who, line.plus(from)?, line)?;
        }
        if to > Q::ZERO {
            cut(&mut scene.events, &who, Q::ZERO, to)?;
        }
    }
    let mut events = seam.events.clone();
    settled(&mut events, song, key)?;
    let there = Ground {
        from: Q::ZERO,
        chords: chords(&scene),
        key,
    };
    let late = (events.iter()).filter(|e| e.what == What::Joins(Joint::Late));
    let late: Vec<Rc<str>> = late.filter_map(|e| e.part.clone()).collect();
    for who in &late {
        // (The hands go with the roots; whoever sings leans on what is there.)
        if !moved_over(&mut events, who, &there, Q::ZERO)? {
            leaning(&mut events, who, &there, Q::ZERO, |e| e.at >= Q::ZERO)?;
        }
    }
    for e in &events {
        let from = line.plus(e.at)?;
        if let What::Out(who) = &e.what {
            for w in who.iter() {
                cut(&mut song.events, w, from, from.plus(e.len)?)?;
            }
        } else {
            song.events.push(Event {
                at: from,
                ..e.clone()
            });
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
    // (And whose it is: whoever it gives something to is there, and nowhere in the
    // scenes, for as long.)
    let own = |t: &&super::music::Told| t.wrote.is_none() && t.who.is_none();
    if let Some(t) = seam.told.iter().find(own) {
        for (who, (from, to)) in given(&seam.events)? {
            song.told.push(super::music::Told {
                at: line.plus(from)?,
                len: to.minus(from)?,
                who: Some(who),
                ..t.clone()
            });
        }
    }
    Ok(scene)
}

/// What `who` plays in a scene marked to go elsewhere by the root it stands on:
/// its chord's; or, where the lowest they play over a chord is not in it (a riff
/// that has yet to come home stands on others), that note.
fn go_along(events: &mut [Event], who: &Rc<str>, chords: &[Chord]) {
    let theirs = |e: &Event| match e.what {
        What::Note { pitch, .. } if e.part.as_ref() == Some(who) => Some(pitch),
        _ => None,
    };
    let mut lowest: BTreeMap<Q, f32> = BTreeMap::new();
    for e in events.iter() {
        if let (Some(pitch), Some(c)) = (theirs(e), under(chords, e.at)) {
            let low = lowest.entry(c.at).or_insert(pitch);
            *low = low.min(pitch);
        }
    }
    for e in events.iter_mut() {
        if let (Some(_), Some(c)) = (theirs(e), under(chords, e.at)) {
            let off = lowest.get(&c.at).filter(|low| !c.has(**low));
            let root = off.map_or(c.root, |low| (low.round() as i32).rem_euclid(12));
            let free = e.pull == Pull::Free;
            e.pull = Pull::Over { root, free };
        }
    }
}

/// The chords a music stands on, in order.
fn chords(m: &Music) -> Vec<Chord> {
    let mut out: Vec<Chord> = (m.events.iter())
        .filter_map(|e| match e.what {
            What::Stands(c) => Some(Chord { at: e.at, ..c }),
            _ => None,
        })
        .collect();
    out.sort_by_key(|c| c.at);
    out
}

/// The one there is at bar `t`.
fn under(chords: &[Chord], t: Q) -> Option<Chord> {
    let past = chords.partition_point(|c| c.at <= t);
    chords.get(past.saturating_sub(1)).copied()
}

/// The lowest note there is no reason to go under: a bass guitar's.
const LOW: f32 = 28.0;

/// What is taken here from a scene, each note as far from the root of the chord
/// there is at its time as it was from its own, on the nearest step there is. The
/// nearer way, unless that is under all they play and lower than a bass goes. Each
/// lasts as long as it is in the chords. Whether anything was.
fn moved_over(events: &mut [Event], who: &Rc<str>, on: &Ground, line: Q) -> Result<bool, Refused> {
    let mut any = false;
    let own = |e: &Event| e.part.as_ref() == Some(who) && matches!(e.pull, Pull::Over { .. });
    let pitch_of = |e: &Event| match e.what {
        What::Note { pitch, .. } => Some(pitch),
        _ => None,
    };
    let lowest = (events.iter().filter(|e| own(e)))
        .filter_map(pitch_of)
        .fold(LOW, f32::min);
    for e in events.iter_mut().filter(|e| own(e)) {
        let Pull::Over { root, free } = e.pull else {
            continue;
        };
        e.pull = if free { Pull::Free } else { Pull::Settles };
        any = true;
        let at = line.plus(e.at)?;
        let chords = &on.chords;
        let on = under(chords, at).map(|c| (c, on.key | c.tones));
        if let (What::Note { pitch, .. }, Some((on, steps))) = (&mut e.what, on) {
            let up = (on.root - root).rem_euclid(12) as f32;
            let to = *pitch + if up > 6.0 { up - 12.0 } else { up };
            *pitch = nearest(if to < lowest { to + 12.0 } else { to }, steps, None);
            if on.has(*pitch) {
                e.len = in_them(chords, *pitch, at, at.plus(e.len)?).minus(at)?;
            }
        }
    }
    Ok(any)
}

/// Whoever is there before the line stands on the chords that are there still.
/// What is taken there has gone with their roots; and what they come with goes
/// to those chords, but what is told to stand on its own feet.
fn settled(events: &mut [Event], song: &Music, key: u16) -> Result<(), Refused> {
    let line = song.len.0;
    let ground = Ground {
        from: Q::ZERO,
        chords: chords(song),
        key,
    };
    let comes = |e: &&Event| matches!(e.what, What::Joins(Joint::Early | Joint::Grown));
    let early: Vec<Rc<str>> = (events.iter().filter(comes))
        .filter_map(|e| e.part.clone())
        .collect();
    for who in &early {
        moved_over(events, who, &ground, line)?;
        leaning(events, who, &ground, line, |e| e.at < Q::ZERO)?;
    }
    Ok(())
}

/// What of `who`'s leans, on the chords there are, `line` being where the seam is.
fn leaning(
    events: &mut [Event],
    who: &Rc<str>,
    ground: &Ground,
    line: Q,
    which: impl Fn(&Event) -> bool,
) -> Result<(), Refused> {
    if ground.chords.is_empty() {
        return Ok(());
    }
    let own = |e: &Event| e.part.as_ref() == Some(who) && which(e);
    let mut theirs = Music {
        events: (events.iter().filter(|e| own(e)))
            .map(|e| Event {
                part: None,
                ..e.clone()
            })
            .collect(),
        ..Music::default()
    };
    ground.settle(&mut theirs, line)?;
    let mut notes = theirs.events.into_iter();
    for e in events.iter_mut().filter(|e| own(e)) {
        if let Some(n) = notes.next() {
            e.what = n.what;
        }
    }
    Ok(())
}

/// What is held over a line, held: last of all, when every note is what will be
/// heard.
pub(super) fn held(music: &mut Music) -> Result<(), Refused> {
    let over: Vec<Event> = (music.events.iter())
        .filter(|e| matches!(e.what, What::Over(..)))
        .cloned()
        .collect();
    music.events.retain(|e| !matches!(e.what, What::Over(..)));
    let chords = chords(music);
    for o in &over {
        let What::Over(who, swings) = &o.what else {
            continue;
        };
        for (w, follows) in who.iter() {
            if hold(music, w, (o.at, o.len), &chords, *follows)? {
                music.events.push(Event {
                    part: Some(w.clone()),
                    what: What::Joins(if swings.is_empty() {
                        Joint::Held
                    } else {
                        Joint::Spent
                    }),
                    ..o.clone()
                });
                music.events.extend(run_on(o, w, swings)?);
                break;
            }
        }
    }
    Ok(())
}

/// How `who`'s mouth moves while they are held over a line, by `o`: a beat of it
/// for each of these, and the last of them to the end.
fn run_on(o: &Event, who: &Rc<str>, swings: &[Swing]) -> Result<Vec<Event>, Refused> {
    let (mut out, mut at) = (Vec::new(), o.at);
    let end = o.at.plus(o.len)?;
    for (k, (period, depth)) in swings.iter().enumerate() {
        if at >= end {
            break;
        }
        let last = k + 1 == swings.len();
        let to = if last {
            end
        } else {
            at.plus(Q::ratio::<1, 4>())?.min(end)
        };
        let what = What::Sway {
            period: *period,
            depth: *depth,
        };
        out.push(Event {
            at,
            len: to.minus(at)?,
            part: Some(who.clone()),
            what,
            pull: Pull::Free,
            ..o.clone()
        });
        at = to;
    }
    Ok(out)
}

/// What `who` struck last before bar `line` (a 64th apart is together), as places
/// in `music`, low to high: of those the ones in the chord `on`, or the highest
/// if none is.
pub(super) fn staying(music: &Music, who: &str, line: Q, on: Option<Chord>) -> Vec<usize> {
    let mut all: Vec<(Q, f32, usize)> = (music.events.iter().enumerate())
        .filter_map(|(i, e)| match e.what {
            What::Note { pitch, .. } if e.part.as_deref() == Some(who) && e.at < line => {
                Some((e.at, pitch, i))
            }
            _ => None,
        })
        .collect();
    let Some(last) = all.iter().map(|n| n.0).max() else {
        return Vec::new();
    };
    all.retain(|n| last.minus(n.0).is_ok_and(|d| d <= HAIR));
    all.sort_by(|a, b| a.1.total_cmp(&b.1));
    if let Some(on) = on {
        if all.iter().any(|n| on.has(n.1)) {
            all.retain(|n| on.has(n.1));
        } else {
            all = all.split_off(all.len().saturating_sub(1));
        }
    }
    all.into_iter().map(|n| n.2).collect()
}

/// Until when a note begun at `from` is in the chords there, if not to `end`.
fn in_them(chords: &[Chord], pitch: f32, from: Q, end: Q) -> Q {
    (chords.iter())
        .filter(|c| c.at > from && c.at < end && !c.has(pitch))
        .map(|c| c.at)
        .min()
        .unwrap_or(end)
}

/// What `who` struck last before the line, if it still sounds in the last bar,
/// held over it for `len`; and whatever they play there comes after that. Who
/// `follows` the chords holds what is in them, and if nothing is goes to the
/// nearest there is: one note to the root. Whether anything was.
fn hold(
    music: &mut Music,
    who: &str,
    (line, len): (Q, Q),
    chords: &[Chord],
    follows: bool,
) -> Result<bool, Refused> {
    let on = under(chords, line);
    let ago = |e: &Event| e.at.plus(e.len).and_then(|t| line.minus(t));
    let sounds_on = (staying(music, who, line, on).iter())
        .filter_map(|i| music.events.get(*i))
        .any(|e| ago(e).is_ok_and(|d| d < Q::BAR));
    if !sounds_on {
        return Ok(false);
    }
    let to = line.plus(len)?;
    cut(&mut music.events, who, line, to)?;
    let mut steps: Vec<Event> = Vec::new();
    let all = staying(music, who, line, None);
    let pitch_of = |e: &Event| match e.what {
        What::Note { pitch, .. } => pitch,
        _ => 0.0,
    };
    let fits = |c: Chord| {
        let mut sung = all.iter().filter_map(|i| music.events.get(*i));
        sung.any(|e| c.has(pitch_of(e)))
    };
    let goes = on.filter(|c| follows && !fits(*c));
    for i in match goes {
        Some(_) => all,
        None => staying(music, who, line, on),
    } {
        let many = steps.len();
        let Some(e) = music.events.get_mut(i) else {
            continue;
        };
        let Some(c) = goes else {
            let end = if follows {
                in_them(chords, pitch_of(e), line, to)
            } else {
                to
            };
            e.len = end.minus(e.at)?;
            continue;
        };
        // (It ends where the scene does, and is taken on from there.)
        e.len = line.minus(e.at)?;
        let mut next = e.clone();
        if let What::Note {
            pitch,
            joined,
            accent,
            bend,
            marks,
            ..
        } = &mut next.what
        {
            let there = if many == 0 { 1 << c.root } else { c.tones };
            *pitch = nearest(*pitch, there, None);
            (*joined, *accent, *bend, *marks) = (true, false, 0.0, None);
        }
        next.at = line;
        next.len = in_them(chords, pitch_of(&next), line, to).minus(line)?;
        if !steps.iter().any(|s| pitch_of(s) == pitch_of(&next)) {
            steps.push(next);
        }
    }
    music.events.extend(steps);
    Ok(true)
}
