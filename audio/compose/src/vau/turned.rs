//! What a player turns while playing: `(bow-force 1.4)` of a player, of a note,
//! and as a gesture over music, `(shaped bow-force bowing music)`. The words,
//! their bounds and what they do stand on the instruments' own ports
//! ([`synth::instruments::words`]): here they are said, and put on a line.

use super::eval::{Blame, Eval, Here, R, Value};
use super::music::{Event, Mark, Music, Pull, What};
use super::play::{Instrument, Player};
use super::read::{Form, Node};
use crate::pattern::form::Line;
use crate::pattern::score::Turned;
use crate::pattern::time::{Q, Refused};
use crate::pattern::tower::genre::Sound;
use std::collections::BTreeSet;
use std::rc::Rc;
use synth::instruments::{node, words};
use synth::song::{Kind, PortSpec};

/// What a player can turn on an instrument, in the order its maker says it.
pub fn knobs(i: Instrument) -> Vec<&'static PortSpec> {
    fn of<K: Kind>() -> Vec<&'static PortSpec> {
        let all = K::PORTS.iter().chain(K::PLANNED);
        all.filter(|p| !p.word.is_empty()).collect()
    }
    fn kit_knobs(k: node::KitPreset) -> Vec<&'static PortSpec> {
        of::<node::Kit>()
            .into_iter()
            .filter(|p| k.is_acoustic() || p.word != "overhead")
            .collect()
    }
    match i {
        Instrument::Kit(k) => kit_knobs(k),
        Instrument::Gabber(_) => of::<node::Gabber>(),
        Instrument::Brass(_) => of::<node::Brass>(),
        Instrument::Noise => of::<node::Riser>(),
        Instrument::Deck => Vec::new(),
        Instrument::Sound(s) => match s {
            Sound::Kit(k) => kit_knobs(k),
            Sound::Reel(..) => of::<node::Kit>(),
            Sound::Wub(_) | Sound::Formant(..) => of::<node::Wobble>(),
            // (With no amp after it there is nothing to drive it into.)
            Sound::Guitar(g) => {
                let mut all = of::<node::Guitar>();
                all.retain(|k| k.word != "drive" || g.patch.voicing.is_some());
                all
            }
            Sound::Cloud(_) => of::<node::Pad>(),
            Sound::Violin | Sound::Viola | Sound::Cello | Sound::Upright | Sound::BowedLow => {
                of::<node::CellistPart>()
            }
            Sound::Lute(_) => of::<node::Lutes>(),
            Sound::Bars(p) => of::<node::Bars>()
                .into_iter()
                .filter(|k| p.turns(k.word))
                .collect(),
            Sound::Harpsichord => of::<node::Harpsichord>(),
            Sound::Clavinet => of::<node::Clavinet>(),
            Sound::Tines(_) => of::<node::Tines>(),
            Sound::Choir(_) => of::<node::Choirs>(),
            Sound::Tone(_) => of::<node::Band>(),
            Sound::Eight(_) => of::<node::Eights>(),
            Sound::Grand => of::<node::Grand>(),
            Sound::Pipes => of::<node::Pipes>(),
            Sound::PipePad => of::<node::PipePads>(),
            Sound::Wheels => of::<node::Tonewheels>(),
            Sound::Acid => of::<node::AcidSynth>(),
            Sound::SawPad | Sound::SawLead => of::<node::Supersaws>(),
            Sound::Koto | Sound::Hand(_) => of::<node::Hands>(),
            Sound::Wood(_) => of::<node::Woodwind>(),
            Sound::Sitar | Sound::Pluck => of::<node::FmSynth>(),
        },
    }
}

/// The list a writer asks for: each word, from where to where, where it is by
/// itself, and what it does.
pub fn listed(i: Instrument) -> Vec<String> {
    (knobs(i).iter())
        .map(|p| {
            let own = match p.habit {
                "" => p.default.to_string(),
                habit => format!("({habit})"),
            };
            format!(
                "{:<14} {:>6} to {:<6} own {own:<6} {}",
                p.word,
                p.least,
                p.hi,
                words::says(p)
            )
        })
        .collect()
}

/// The words there are, for who asked for another.
pub fn there_are(i: Instrument) -> String {
    let all: Vec<&str> = knobs(i).iter().map(|p| p.word).collect();
    match all.is_empty() {
        true => "nothing on it is turned".into(),
        false => format!("there are {}", all.join(", ")),
    }
}

/// `(phrase bowing (shape 0.6 1 (1.6 0.6)))` said and not turned on anything.
pub fn shape(_: &mut Eval, call: &Node, _: &[Node], _: &Here) -> R<Value> {
    call.fault(format!(
        "{call} is how something is turned, a beat at a time: (shaped bow-force {call} music)"
    ))
}

/// Where an item has it: held, or from one place to another.
fn place(ev: &mut Eval, n: &Node, here: &Here) -> R<(f32, f32)> {
    let one = |ev: &mut Eval, n: &Node| Ok(ev.num(n, here)?.to_f64() as f32);
    match n.list() {
        Some([a, b]) if matches!(a.form, Form::Num(..)) => Ok((one(ev, a)?, one(ev, b)?)),
        _ => one(ev, n).map(|x| (x, x)),
    }
}

/// The music a gesture is made over: a player's hand makes it, so nobody is
/// inside it. (Round one it would be nobody's, and turn nothing.)
pub(super) fn in_hand(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Music> {
    let m = ev.in_turn(x, here)?;
    match m.events.iter().find_map(|e| e.part.as_deref()) {
        Some(who) => {
            let how = call.head().unwrap_or("shaped");
            call.fault(format!(
                "a gesture is made in a player's hands, not round them: ({who} ({how} ...))"
            ))
        }
        None => Ok(m),
    }
}

/// `(shaped bow-force bowing music)`: what a player turns, turned as `bowing`
/// says while the music lasts, a phrase or a list `(shape 0.6 1 - (1.6 0.6))`:
/// where it is in each beat, from the one place to the other, or `-`, as if
/// nothing were said; round and round. `(shaped (bow-force 4) bowing music)`:
/// each for four beats. Each is lit while it lasts.
pub fn shaped(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([what, how], x) =
        super::prims::leading(call, x, "(shaped bow-force (shape 0.6 1 1.6) music)")?;
    let (word, beats) = match what.list() {
        None => (what.word(), Q::bars(1)),
        Some([w, long]) => (w.word(), ev.num(long, here)?),
        Some(_) => (None, Q::bars(1)),
    };
    let Some(word) = word else {
        return what.fault("what is turned is a word, or (word beats)");
    };
    if beats < Q::ratio::<1, 8>() || beats > Q::bars(64) {
        return what.fault("each lasts from 1/8 of a beat to 64 beats");
    }
    let (list, names) = super::prims::said_as(how, here);
    let there = Here {
        names,
        world: here.world.clone(),
    };
    // (A mouth has a hand of its own, which swings it.)
    if word == "mouth" && list.head() == Some("rates") {
        if beats != Q::bars(1) {
            return what.fault("a mouth is swung a beat at a time");
        }
        return super::prims::wobbled(ev, call, &[std::slice::from_ref(how), x].concat(), here);
    }
    let items: Vec<Node> = match list.list() {
        Some([_, all @ ..]) if list.head() == Some("shape") && !all.is_empty() => (all.iter())
            .filter(|n| !matches!(n.form, Form::Remark(_)))
            .cloned()
            .collect(),
        Some(_) if list.head() == Some("rates") => {
            return how.fault(format!("only a mouth is swung, and `{word}` is none"));
        }
        Some(_) if list.head() == Some("following") => {
            return how.fault("nothing follows somebody else yet");
        }
        _ => return how.fault(format!("{how} is no shape: (shape 0.6 1 1.6)")),
    };
    let mut m = in_hand(ev, call, x, here)?;
    let mut each = Vec::new();
    for n in &items {
        let to = match n.word() {
            Some("-") => None,
            _ => Some(place(ev, n, &there)?),
        };
        if word == "mouth" && to.is_some_and(|(a, b)| a != b || !(0.0..=1.0).contains(&a)) {
            return n.fault("a mouth is held open from 0 to 1");
        }
        each.push((n, to));
    }
    let long = beats.over(Q::bars(4)).blame(call)?;
    let mut at = Q::ZERO;
    let mut turn = each.iter().cycle();
    while at < m.len.0 {
        let Some((n, to)) = turn.next() else {
            break;
        };
        ev.making(call, 1)?;
        let end = at.plus(long).blame(call)?;
        let what = match to {
            to if word == "mouth" => What::Sway {
                period: Q::ZERO,
                depth: to.map_or(0.0, |t| t.0),
            },
            to => What::Turn {
                word: word.into(),
                to: *to,
                note: false,
            },
        };
        // (The last goes as far as there is music for it.)
        let whole = Event {
            at,
            len: long,
            part: None,
            what,
            by: n.at.clone(),
            light: ev.light(n, here),
            line: None,
            pull: Pull::Free,
        };
        let heard = whole.within(at, m.len.0).blame(call)?;
        m.events.extend(heard);
        at = end;
    }
    super::prims::music(m)
}

/// `(5 1 (vibrato 2))`: a note's own, while it lasts; none if `mark` is no such
/// thing.
pub fn mark(ev: &mut Eval, mark: &Node, long: Q, here: &Here) -> R<Option<Mark>> {
    let Some([word, how]) = mark.list() else {
        return Ok(None);
    };
    let Some(word) = word.word() else {
        return Ok(None);
    };
    let (from, to) = place(ev, how, here)?;
    Ok(Some(Mark {
        word: word.into(),
        from,
        to,
        long,
        into: Q::ZERO,
        by: mark.at.clone(),
    }))
}

/// What a note says of itself, as turned for as long as it lasts.
pub fn own(e: &Event) -> Vec<Event> {
    let What::Note {
        marks: Some(marks), ..
    } = &e.what
    else {
        return Vec::new();
    };
    (marks.iter())
        .map(|m| Event {
            what: What::Turn {
                word: m.word.clone(),
                to: Some((m.at(Q::ZERO), m.at(e.len))),
                note: true,
            },
            by: m.by.clone(),
            light: None,
            ..e.clone()
        })
        .collect()
}

/// `(cello (bow-force 1.4))`: a player's, for the whole song; none if there is no
/// such thing on the instrument.
pub fn setting(i: Instrument, called: &str, s: &Node, v: &[f32]) -> R<Option<(&'static str, f32)>> {
    let (Some(word), [x]) = (s.head(), v) else {
        return Ok(None);
    };
    let Some(p) = knobs(i).into_iter().find(|p| p.word == word) else {
        return Ok(None);
    };
    let at = s.list().and_then(|l| l.get(1)).unwrap_or(s);
    if !(p.least..=p.hi).contains(x) {
        return at.fault(format!(
            "{called}'s {word} goes from {} to {}, not {x}",
            p.least, p.hi
        ));
    }
    Ok(Some((p.word, *x)))
}

/// What a player turns in every other scene of a role.
#[derive(Clone, Debug)]
pub struct Then {
    role: Rc<str>,
    turned: Vec<(&'static str, f32)>,
}

/// `(then full (drive -3) (fold 0.1))`: how a player has it in the second scene of
/// that role, the fourth, and so on.
pub fn then(ev: &mut Eval, (i, called): (Instrument, &str), s: &Node, here: &Here) -> R<Then> {
    let Some([_, role, each @ ..]) = s.list() else {
        return s.fault("(then full (setting value)...)");
    };
    let Some(role) = role.word() else {
        return role.fault("a scene's role is a word");
    };
    let mut all = Vec::new();
    for one in each {
        let to = match one.list() {
            Some([_, x]) => ev.num(x, here)?.to_f64() as f32,
            _ => return one.fault("a setting is (name value)"),
        };
        match setting(i, called, one, &[to])? {
            Some(turned) => all.push(turned),
            None => return one.fault(format!("{called} has no {one}: {}", there_are(i))),
        }
    }
    Ok(Then {
        role: role.into(),
        turned: all,
    })
}

/// A while in which it is turned: from when to when, where it is at both, and
/// whether a note says so.
#[derive(Clone, Copy)]
struct While {
    at: Q,
    end: Q,
    from: f32,
    to: f32,
    note: bool,
}

impl While {
    fn value(&self, t: Q) -> f32 {
        let long = (self.end.to_f64() - self.at.to_f64()).max(1e-9);
        let along = ((t.to_f64() - self.at.to_f64()) / long).clamp(0.0, 1.0) as f32;
        self.from + (self.to - self.from) * along
    }
}

/// All that a player turns in a song, each on its line: the note's own before
/// the gesture's, that before the player's setting, and else as it is by
/// itself. (Nothing said: nothing.) `own` is what the notes of this part say of
/// themselves: of the player's others it knows nothing.
pub fn lines(
    p: &Player,
    song: &Music,
    events: &[Event],
    own: &[Event],
) -> Result<Vec<Turned>, Refused> {
    let knobs = knobs(p.instrument);
    let mut said: Vec<(&'static PortSpec, Vec<While>)> = Vec::new();
    // (Its other sound first: a gesture that begins with the scene goes before it.)
    if let Some(Then { role, turned }) = &p.then {
        let is = |e: &&Event| matches!(&e.what, What::Section { role: r, .. } if r == role);
        let every_other = song.events.iter().filter(is).skip(1).step_by(2);
        let scenes: Result<Vec<(Q, Q)>, Refused> =
            every_other.map(|e| Ok((e.at, e.at.plus(e.len)?))).collect();
        let scenes = scenes?;
        for (word, to) in turned {
            let whiles = scenes.iter().map(|(at, end)| While {
                at: *at,
                end: *end,
                from: *to,
                to: *to,
                note: false,
            });
            if let Some(knob) = knobs.iter().find(|k| k.word == *word) {
                said.push((*knob, whiles.collect()));
            }
        }
    }
    for e in events.iter().chain(own) {
        let What::Turn { word, to, note } = &e.what else {
            continue;
        };
        let Some(knob) = knobs.iter().find(|k| k.word == &**word) else {
            return Err(Refused(format!(
                "{}: {} has no `{word}` to turn: {}",
                e.by,
                p.name,
                there_are(p.instrument)
            )));
        };
        let own = p.own(knob);
        let (from, to) = to.unwrap_or((own, own));
        // (What an edit made goes as far as the instrument does, as a hand would;
        // what is written on the page is refused.)
        let made = super::eval::version_of(&e.by).is_some();
        let reach = |x: f32| -> Result<f32, Refused> {
            if (knob.least..=knob.hi).contains(&x) || x == own {
                return Ok(x);
            }
            if made {
                return Ok(x.clamp(knob.least, knob.hi));
            }
            Err(Refused(format!(
                "{}: {}'s {word} goes from {} to {}, not {x}",
                e.by, p.name, knob.least, knob.hi
            )))
        };
        let (from, to) = (reach(from)?, reach(to)?);
        let (at, end, note) = (e.at, e.at.plus(e.len)?, *note);
        let new = While {
            at,
            end,
            from,
            to,
            note,
        };
        match said.iter_mut().find(|s| s.0.word == knob.word) {
            Some(s) => s.1.push(new),
            None => said.push((knob, vec![new])),
        }
    }
    let mut out = Vec::new();
    for knob in &knobs {
        let own = p.own(knob);
        let all = said.iter().find(|s| s.0.word == knob.word);
        if all.is_none() && own == knob.default {
            continue;
        }
        let line = drawn(all.map_or(&[], |s| &s.1), own, knob.least)?;
        out.push(Turned {
            word: knob.word,
            line,
        });
    }
    Ok(out)
}

/// The line through all of these, `own` between them. From one to the next it
/// goes in a sixty-fourth of a bar, and is there as the next begins; but from
/// habit (under `least`) and back at once: there is no way between.
fn drawn(all: &[While], own: f32, least: f32) -> Result<Line, Refused> {
    let mut cuts: BTreeSet<Q> = all.iter().flat_map(|w| [w.at, w.end]).collect();
    cuts.insert(Q::ZERO);
    let cuts: Vec<Q> = cuts.into_iter().filter(|q| *q >= Q::ZERO).collect();
    // Who is on from each cut: of several at once the note's; of those the one
    // begun last. (Once along the song, with those that are on: there can be
    // tens of thousands.)
    let mut begin: Vec<usize> = (0..all.len()).collect();
    begin.sort_by_key(|i| all.get(*i).map(|w| w.at));
    let mut begin = begin.into_iter().peekable();
    let mut now: BTreeSet<(bool, Q, usize)> = BTreeSet::new();
    let mut ends: BTreeSet<(Q, usize)> = BTreeSet::new();
    let mut on: Vec<Option<While>> = Vec::with_capacity(cuts.len());
    for t in &cuts {
        while let Some(i) = begin.next_if(|i| all.get(*i).is_some_and(|w| w.at <= *t)) {
            if let Some(w) = all.get(i).filter(|w| w.end > *t) {
                now.insert((w.note, w.at, i));
                ends.insert((w.end, i));
            }
        }
        while let Some((end, i)) = ends.first().copied().filter(|e| e.0 <= *t) {
            ends.remove(&(end, i));
            if let Some(w) = all.get(i) {
                now.remove(&(w.note, w.at, i));
            }
        }
        on.push(now.last().and_then(|n| all.get(n.2)).copied());
    }
    let mut line = Line::new();
    let mut go = |t: Q, v: f32| -> Result<(), Refused> {
        match line.points().last().copied() {
            Some((last, was)) if last == t && was == v => Ok(()),
            Some((last, _)) if last >= t => Ok(()),
            _ => line.to(t, v),
        }
    };
    let ends = |k: usize| -> (f32, f32, Q) {
        let from = cuts.get(k).copied().unwrap_or(Q::ZERO);
        let to = cuts.get(k + 1).copied().unwrap_or(from);
        match on.get(k).copied().flatten() {
            Some(w) => (w.value(from), w.value(to), to),
            None => (own, own, to),
        }
    };
    for (k, from) in cuts.iter().enumerate() {
        let (a, b, to) = ends(k);
        go(*from, a)?;
        if to <= *from {
            break;
        }
        let next = ends(k + 1).0;
        if next == b {
            if a != b {
                go(to, b)?;
            }
            continue;
        }
        let long = to.minus(*from)?;
        let way = match (next < least) == (b < least) {
            true => Q::ratio::<1, 64>(),
            false => Q::ratio::<1, 2048>(),
        };
        let slope = way.min(long.scale(Q::ratio::<1, 4>())?);
        let share = (slope.to_f64() / long.to_f64()) as f32;
        go(to.minus(slope)?, b + (a - b) * share)?;
    }
    Ok(line)
}
