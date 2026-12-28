//! What joins two scenes of a song. A line of a song between them that lasts
//! no time of its own, `(leading-in 2 (lead ...))`, sounds before the line it
//! stands on or after it: in the last beats of the scene that ends there, over
//! the first of the one that begins. Whoever it gives something to does that
//! for as long, and nothing else; everybody else plays on.
//!   (The words here only say where music goes. What it is, a page's seams
//! write themselves, from the two scenes they join: `songs/seams.vau`.)

use super::eval::{Blame, Eval, Here, R, Value, changed};
use super::ground::{Chord, Ground, nearest};
use super::hands::staying;
use super::music::{Event, Joint, Music, Pull, Swing, What};
use super::play::Instrument;
use super::prims::{bars, before_the_end, leading};
use super::read::Node;
use crate::pattern::time::{Q, Refused};
use crate::pattern::tower::genre::Sound;
use std::collections::BTreeMap;
use std::rc::Rc;
use synth::instruments::Kind;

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
    let said = format!("({} beats ...)", call.head().unwrap_or("this"));
    let ([n], rest) = leading(call, x, &said)?;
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
    let out = of(ev).blame(call)?;
    Ok(Value::Music(Rc::new(out)))
}

/// `(overhanging 4 music)`: its first four beats, over the scene that begins,
/// as loud as the one that ends.
pub(super) fn overhanging(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    late(ev, call, x, here, Joint::Late)
}

/// `(ringing-out 4 music)`: what is struck in it at the very first, over the scene
/// that begins: its notes are held for four beats, and have died away in them.
pub(super) fn ringing_out(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    late(ev, call, x, here, Joint::Rung)
}

fn late(ev: &mut Eval, call: &Node, x: &[Node], here: &Here, how: Joint) -> R<Value> {
    let (len, lines) = beats(ev, call, x, here)?;
    let len = after_the_line(ev, len).blame(call)?;
    let mut m = glanced(ev, call, lines, &changed(here, |w| w.bars = len))?;
    if how == Joint::Rung {
        m = first_stroke(&m, len).blame(call)?;
    }
    let of = || -> Result<Music, Refused> {
        let mut out = m.slice(Q::ZERO, len)?;
        out.events.retain(|e| sounds(e) || turns(e));
        for (who, (_, to)) in given(&out.events)? {
            // (Who only hits something leaves it to ring as it does.)
            let holds =
                |e: &Event| e.part.as_ref() == Some(&who) && matches!(e.what, What::Note { .. });
            let how = if out.events.iter().any(holds) {
                how
            } else {
                Joint::Late
            };
            out.events
                .push(mark(call, Some(who), Q::ZERO, to, What::Joins(how)));
        }
        out.len = Default::default();
        Ok(out)
    };
    Ok(Value::Music(Rc::new(of().blame(call)?)))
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
    let len = after_the_line(ev, len).blame(call)?;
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
    let back = before_the_end(ev, len).blame(call)?;
    let from = Q::ZERO.minus(back).blame(call)?;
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
    /// What is nearest in them; but a bass and a guitar strike the root, its
    /// fifth and the root over that, where they will be or have been. (Not a
    /// wobble, nor a bass that has the tune: those are voices, and keep their
    /// word.)
    Played,
}

/// `(only-for drop drums hats)`: of a scene, what those play. `(taken-over drop
/// bass keys)` and `(sung-over drop lead)`: the same, to be heard elsewhere, on
/// the chords there: the rhythm of their hands, or a tune.
pub(super) fn only_for(
    ev: &mut Eval,
    call: &Node,
    x: &[Node],
    here: &Here,
    how: Taken,
) -> R<Value> {
    let said = format!("({} music player...)", call.head().unwrap_or("only-for"));
    let ([m], who) = leading(call, x, &said)?;
    let who = players(ev, who)?;
    // (In a look at a scene nobody else is played: what they play is asked for by
    // whoever listens to them.)
    let wanted = ev.first_round.then(|| who.clone());
    let outer = std::mem::replace(&mut ev.wanted, wanted);
    let m = ev.music(m, here);
    ev.wanted = outer;
    let mut m = m?;
    let theirs = |e: &Event| e.part.as_ref().is_some_and(|p| who.contains(p));
    let low = |who: &Rc<str>| {
        let p = ev.song.players.iter().find(|p| p.name == *who);
        p.is_some_and(|p| match p.instrument {
            Instrument::Sound(Sound::Guitar(_)) => true,
            Instrument::Sound(Sound::Wub(_) | Sound::Formant(..)) => false,
            _ => p.chair == Kind::Bass,
        })
    };
    let own = Rc::make_mut(&mut m);
    own.events.retain(theirs);
    let mut strokes: BTreeMap<(Option<Rc<str>>, Q), Vec<f32>> = BTreeMap::new();
    for e in &own.events {
        if let What::Note { pitch, .. } = e.what {
            let stroke = strokes.entry((e.part.clone(), e.at)).or_default();
            stroke.push(pitch);
        }
    }
    for e in &mut own.events {
        let What::Note { pitch, .. } = e.what else {
            continue;
        };
        let stroke = strokes.get(&(e.part.clone(), e.at));
        let under_it = stroke.map_or(0, |s| s.iter().filter(|p| **p < pitch).count());
        e.pull = match how {
            Taken::AsItIs => e.pull,
            Taken::Played if e.part.as_ref().is_some_and(low) => Pull::Of(match under_it {
                0 => 1,
                1 => 5,
                _ => 8,
            }),
            Taken::Sung if !e.part.as_ref().is_some_and(low) => match e.pull {
                Pull::Free => Pull::Settles,
                pull => pull,
            },
            _ => Pull::In,
        };
    }
    let others = |t: &super::music::Told| t.who.as_ref().is_some_and(|p| !who.contains(p));
    own.told.retain(|t| !others(t));
    Ok(Value::Music(m))
}

/// What is struck in a music at the very first, its notes `long`, or as long as they
/// are in the chords they ring over: whoever sang them sings no more.
fn first_stroke(m: &Music, long: Q) -> Result<Music, Refused> {
    let mut out = Music::rest(long);
    for e in m.events.iter().filter(|e| e.at <= HAIR) {
        let mut e = e.clone();
        if matches!(e.what, What::Note { .. }) {
            e.len = long.minus(e.at)?;
            if e.pull == Pull::Settles {
                e.pull = Pull::In;
            }
        }
        out.events.push(e);
    }
    Ok(out)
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
    reach: impl Fn(&str) -> Option<(f32, f32)>,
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
    // (Before the line on the chords that are there still, after it on the new.)
    let mut events = seam.events.clone();
    stand(&mut events, (song, &scene), line, key, |e| e.at < Q::ZERO)?;
    stand(&mut events, (&scene, song), Q::ZERO, key, |e| {
        e.at >= Q::ZERO
    })?;
    brought_down(&mut events, reach);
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

/// No root is sought under this: a bass guitar goes no lower.
const LOW: f32 = 25.0;

/// The nearest of these to where somebody `was`, and not under that.
fn seated(was: f32, tones: u16) -> f32 {
    let there = nearest(was, tones, None);
    if there < LOW && there < was {
        there + 12.0
    } else {
        there
    }
}

/// The lowest `who` strikes nearest the line in what is `across` it: first in the
/// scene to come (or, `last`, last in the one that was).
fn across_it(across: &Music, who: Option<&Rc<str>>, last: bool) -> Option<f32> {
    let theirs = across.events.iter().filter(|e| e.part.as_ref() == who);
    let mut near: Option<(Q, f32)> = None;
    for e in theirs {
        let What::Note { pitch, .. } = e.what else {
            continue;
        };
        near = match near {
            Some((at, low)) if at == e.at => Some((at, low.min(pitch))),
            Some((at, _)) if (e.at < at) == last => near,
            _ => Some((e.at, pitch)),
        };
    }
    near.map(|n| n.1)
}

/// Whoever plays in a seam, on that `side` of its line, stands on the chords there
/// are in `m` (the line at its bar `line`), but what is told to stand on its own
/// feet; and what the hands play lasts as long as it is in them. A bass and a
/// guitar strike the root nearest to what they play `across` the line.
fn stand(
    events: &mut [Event],
    (m, across): (&Music, &Music),
    line: Q,
    key: u16,
    side: impl Fn(&Event) -> bool,
) -> Result<(), Refused> {
    let ground = Ground {
        from: Q::ZERO,
        chords: chords(m),
        key,
    };
    if ground.chords.is_empty() {
        return Ok(());
    }
    let joins = |e: &&Event| matches!(e.what, What::Joins(_)) && side(e);
    let who: Vec<_> = (events.iter().filter(joins))
        .map(|e| e.part.clone())
        .collect();
    for who in who {
        let (mut at, mut theirs) = (Vec::new(), Music::default());
        for (i, e) in events.iter().enumerate() {
            if e.part == who && side(e) {
                at.push(i);
                let part = None;
                theirs.events.push(Event { part, ..e.clone() });
            }
        }
        ground.settle(&mut theirs, line)?;
        // (After the line it is asked where they were.)
        let place = across_it(across, who.as_ref(), line == Q::ZERO);
        for (i, n) in at.into_iter().zip(theirs.events) {
            let Some(e) = events.get_mut(i) else { continue };
            let was = std::mem::replace(&mut e.what, n.what);
            let (What::Note { pitch: was, .. }, What::Note { pitch, .. }) = (was, &mut e.what)
            else {
                continue;
            };
            let from = line.plus(e.at)?;
            if let (Pull::Of(k), Some(c)) = (e.pull, under(&ground.chords, from)) {
                let root = seated(place.unwrap_or(*pitch), 1 << c.root);
                // (A fifth that is not whole is no power chord.)
                let whole = c.has_class(c.root + 7);
                *pitch = root
                    + match k {
                        1 => 0.0,
                        5 if whole => 7.0,
                        _ => 12.0,
                    };
            } else if *pitch < LOW && *pitch < was {
                *pitch += 12.0;
            }
            if matches!(e.pull, Pull::Of(_) | Pull::In) {
                e.len = in_them(&ground.chords, *pitch, from, from.plus(e.len)?).minus(from)?;
            }
        }
    }
    Ok(())
}

/// Whoever is given chords in a seam that go higher than they reach has all of them
/// so many octaves lower, if they reach those. (In a scene a hand seats a chord where
/// it lies well; none seats these. A chord that leans on the next is free, and a chord
/// all the same: more than one note at a stroke. A tune that is free is left alone.)
fn brought_down(events: &mut [Event], reach: impl Fn(&str) -> Option<(f32, f32)>) {
    let mut strokes: BTreeMap<(Option<Rc<str>>, Q), usize> = BTreeMap::new();
    for e in events.iter().filter(|e| e.pull == Pull::Free) {
        if let What::Note { .. } = e.what {
            *strokes.entry((e.part.clone(), e.at)).or_default() += 1;
        }
    }
    let leant = |e: &Event| strokes.get(&(e.part.clone(), e.at)).is_some_and(|n| *n > 1);
    let of_chords = |e: &Event| e.pull == Pull::In || (e.pull == Pull::Free && leant(e));
    let mut all: BTreeMap<Rc<str>, (f32, f32)> = BTreeMap::new();
    for e in events.iter().filter(|e| of_chords(e)) {
        if let (What::Note { pitch, .. }, Some(who)) = (&e.what, &e.part) {
            let own = all.entry(who.clone()).or_insert((*pitch, *pitch));
            *own = (own.0.min(*pitch), own.1.max(*pitch));
        }
    }
    all.retain(|who, own| {
        let Some((lo, hi)) = reach(who) else {
            return false;
        };
        let down = ((own.1 - hi) / 12.0).ceil().max(0.0) * 12.0;
        let fits = own.0 - down >= lo;
        own.0 = down;
        if down > 0.0 && !strokes.is_empty() { println!("LEANT {who} down {down} fits {fits}"); }
        down > 0.0 && fits
    });
    for e in events.iter_mut().filter(|e| of_chords(e)) {
        if let What::Note { pitch, .. } = &mut e.what
            && let Some((down, _)) = e.part.as_ref().and_then(|who| all.get(who))
        {
            *pitch -= down;
        }
    }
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
        let touches = e.at.plus(e.len)? == line;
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
            *pitch = seated(*pitch, there);
            (*joined, *accent, *bend, *marks) = (touches, false, 0.0, None);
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
