//! What a player turns while playing: `(bow-force 1.4)` of a player, of a note,
//! and as a gesture over music, `(shaped bow-force bowing music)`. The words,
//! their bounds and what they do stand on the instruments' own ports
//! ([`synth::instruments::words`]): here they are said, and put on a line.

use super::eval::{Blame, Eval, Here, R, Value};
use super::music::{Event, Mark, Music, Pull, What};
use super::play::{Instrument, Player};
use super::read::{Form, Node};
use super::ways::{Piece, Song, Way};
use crate::pattern::form::Line;
use crate::pattern::score::Turned;
use crate::pattern::time::{Q, Refused};
use crate::pattern::tower::genre::Sound;
use std::collections::BTreeSet;
use synth::instruments::node::Listed;
use synth::instruments::{node, words};
use synth::song::{Kind, PortSpec, Role};

/// What a player can turn on an instrument, in the order its maker says it.
pub fn knobs(i: Instrument) -> Vec<&'static PortSpec> {
    fn of<K: Kind>() -> Vec<&'static PortSpec> {
        let all = K::PORTS.iter().chain(K::PLANNED);
        all.filter(|p| !p.word.is_empty()).collect()
    }
    /// Those that turn something on this row of its kind.
    fn on<K: Listed>(row: &K) -> Vec<&'static PortSpec> {
        let all = of::<K>().into_iter();
        all.filter(|k| row.turns(k.word)).collect()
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
        Instrument::Noise(_) => of::<node::Riser>(),
        Instrument::Deck => Vec::new(),
        Instrument::Sound(s) => match s {
            Sound::Wub(_) | Sound::Formant(..) => of::<node::Wobble>(),
            Sound::Guitar(g) => of::<node::Guitar>()
                .into_iter()
                .filter(|k| g.turns(k.word))
                .collect(),
            Sound::Cloud(_) => of::<node::Pad>(),
            Sound::Violin | Sound::Viola | Sound::Cello | Sound::Upright | Sound::BowedLow => {
                of::<node::CellistPart>()
            }
            Sound::Lute(_) => of::<node::Lutes>(),
            Sound::Bars(p) => on(&node::Bars::new(*p)),
            Sound::Harpsichord => of::<node::Harpsichord>(),
            Sound::Clavinet => of::<node::Clavinet>(),
            Sound::Tines(_) => of::<node::Tines>(),
            Sound::Choir(_) => of::<node::Choirs>(),
            Sound::Tone(p) => on(&node::Band::new(p)),
            Sound::Eight(_) => of::<node::Eights>(),
            Sound::Grand => of::<node::Grand>(),
            Sound::Pipes => of::<node::Pipes>(),
            Sound::PipePad => of::<node::PipePads>(),
            Sound::Wheels => of::<node::Tonewheels>(),
            Sound::Acid => on(&node::AcidSynth::new(node::synth::ACID)),
            Sound::SawPad | Sound::SawLead => of::<node::Supersaws>(),
            Sound::Hand(p) => on(&node::Hands::new(p)),
            Sound::Wood(_) => of::<node::Woodwind>(),
            Sound::Sitar => on(&node::FmSynth::new(node::synth::SITAR)),
            Sound::Pluck => on(&node::FmSynth::new(node::synth::PLUCK)),
            Sound::Wave(p) => on(&p),
            Sound::Struck(m) => on(&node::Modelled::new(m)),
            Sound::Chip(p) => on(&node::Chip::new(*p)),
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

/// `(bow-force 1.4)`, `(fold (ripple 1/8 0.1 0.6))`: one setting of a player or of a
/// sound; none if there is no such thing on the instrument. What is written on the
/// page is refused where the instrument ends; what an edit made stops there, as a
/// hand would.
pub fn setting(
    ev: &mut Eval,
    (i, called): (Instrument, &str),
    s: &Node,
    here: &Here,
) -> R<Option<(&'static str, Way)>> {
    let knobs = knobs(i);
    let Some(k) = knobs.iter().find(|k| Some(k.word) == s.head()) else {
        return Ok(None);
    };
    let Some([_, x]) = s.list() else {
        return s.fault(format!("({} how-much)", k.word));
    };
    let v = ev.eval(x, here)?;
    within(&v, x, called, (k.word, k.least, k.hi)).map(|way| Some((k.word, way)))
}

/// A number or a way, no further than its word goes.
pub fn within(v: &Value, x: &Node, called: &str, (word, least, hi): (&str, f32, f32)) -> R<Way> {
    let Some(way) = Way::of(v) else {
        return x.fault(format!("{x} should be a number and is {}", v.kind()));
    };
    // (As exactly as the port has it: its 0.4 is not quite the page's.)
    let fits = |x: f64| (least..=hi).contains(&(x as f32));
    let made = super::eval::version_of(&x.at).is_some();
    match way.ends() {
        Some((a, b)) if !(fits(a) && fits(b)) && !made => {
            let out = if fits(a) { b } else { a };
            x.fault(format!(
                "{called}'s {word} goes from {least} to {hi}, not {out}"
            ))
        }
        _ => Ok(way),
    }
}

/// A sound whose numbers are where their words end, if an edit took them further.
pub fn to_its_ends(sound: &Node) -> Node {
    let (Some(all), Some((i, _))) = (sound.list(), sound.head().and_then(super::play::instrument))
    else {
        return sound.clone();
    };
    let knobs = knobs(i);
    let ends = |word: &str| {
        let knob = knobs.iter().find(|k| k.word == word);
        let strip = super::strip::WORDS.iter().find(|w| w.0 == word);
        (knob.map(|k| (k.least, k.hi))).or(strip.map(|w| (w.1, w.2)))
    };
    let held = |s: &Node| -> Option<Node> {
        let [word, to] = s.list()? else { return None };
        let ((least, hi), Form::Num(q, _)) = (ends(word.word()?)?, &to.form) else {
            return None;
        };
        let end = match q.to_f64() as f32 {
            x if x < least => least,
            x if x > hi => hi,
            _ => return None,
        };
        let q = super::chance::fine(f64::from(end));
        let number = to.saying(Form::Num(q, super::chance::spelt(q).into()));
        Some(s.saying(Form::List([word.clone(), number].into())))
    };
    let all: Vec<Node> = (all.iter())
        .map(|s| held(s).unwrap_or_else(|| s.clone()))
        .collect();
    sound.saying(Form::List(all.into()))
}

/// Words that are turned while a song goes on, each piece by piece.
pub type Moving = Vec<(&'static str, Vec<Piece>)>;

/// Words that are turned, and how.
pub type Settings = Vec<(&'static str, Way)>;

/// What a sound sets, `(smooth-growl (drive 3) (fold 0.2))`: a phrase, or what one
/// has become.
pub fn sound(ev: &mut Eval, i: Instrument, n: &Node, here: &Here) -> R<Settings> {
    let mut all = Vec::new();
    let settings = n.list().and_then(|l| l.get(1..)).unwrap_or_default();
    for s in settings
        .iter()
        .filter(|s| !matches!(s.form, Form::Remark(_)))
    {
        if let Some(turned) = setting(ev, (i, "a sound"), s, here)? {
            all.push(turned);
            continue;
        }
        if s.head() == Some("echoes") {
            let (beats, back) = super::prims::echoes(ev, s, here)?;
            all.push(("echoes", Way::Still(beats)));
            all.push(("echo-back", Way::Still(f64::from(back))));
            continue;
        }
        let strip = super::strip::WORDS.iter().find(|w| Some(w.0) == s.head());
        let (Some((word, least, hi, _)), Some([_, x])) = (strip, s.list()) else {
            return s.fault(format!(
                "a sound has no {s} here: there are level, pan, wide, room, echo, echoes, cut, top (and the mouth of a bass that wobbles); and on its instrument {}",
                there_are(i)
            ));
        };
        let v = ev.eval(x, here)?;
        all.push((*word, within(&v, x, "a sound", (*word, *least, *hi))?));
    }
    Ok(all)
}

/// Since when the sound of each of these is as it is in the one word: a way counts from
/// there, and not from where another of its words was rewritten.
pub fn since<'a>(each: &'a [(Q, Settings)], word: &'a str) -> impl Iterator<Item = Q> + 'a {
    let mut was: Option<(Q, Option<String>)> = None;
    each.iter().map(move |(at, sound)| {
        let way = sound.iter().rev().find(|w| w.0 == word);
        let said = way.map(|w| w.1.said());
        let from = match &was {
            Some((from, before)) if *before == said => *from,
            _ => *at,
        };
        was = Some((from, said));
        from
    })
}

/// What a player's sound comes to, word by word: `each` is what it was from the
/// beginning, and what it has become since. None of it, if nothing ever moves.
pub fn sounded(ev: &mut Eval, p: &Player, each: &[(Q, Settings)], music: &Music) -> R<Moving> {
    let still = |s: &Settings| s.iter().all(|w| w.1.still().is_some());
    if each.len() < 2 && each.iter().all(|e| still(&e.1)) {
        return Ok(Vec::new());
    }
    let by = Node {
        at: p.at.clone(),
        form: Form::Word(p.name.clone()),
    };
    // (Somebody may ring on after the last bar.)
    let end = music.len.0.plus(Q::bars(4)).blame(&by)?;
    let mut out = Vec::new();
    for k in knobs(p.instrument) {
        let says = |s: &Settings| s.iter().rev().find(|w| w.0 == k.word).map(|w| w.1.clone());
        if each.iter().all(|e| says(&e.1).is_none()) {
            continue;
        }
        let mut all = Vec::new();
        for (n, ((at, sound), since)) in each.iter().zip(since(each, k.word)).enumerate() {
            let until = each.get(n + 1).map_or(end, |e| e.0);
            let Some(way) = says(sound) else {
                let own = f64::from(k.default);
                all.push(Piece {
                    at: *at,
                    end: until,
                    from: own,
                    to: own,
                });
                continue;
            };
            let song = Song {
                who: &p.name,
                word: k.word,
                since,
                own: f64::from(k.default),
                music,
                bpm: ev.song.bpm,
            };
            let own = way.still() == Some(f64::from(k.default));
            let held = |x: f64| {
                if own {
                    x
                } else {
                    x.clamp(f64::from(k.least), f64::from(k.hi))
                }
            };
            for one in way.pieces(ev, &song, &by, (*at, until))? {
                let one = Piece {
                    from: held(one.from),
                    to: held(one.to),
                    ..one
                };
                if one.from == one.to || !k.roles.contains(&Role::Choice) {
                    all.push(one);
                    continue;
                }
                // (There is nothing on the way from one to another: halfway it is that.)
                let half = one.at.plus(one.end).and_then(|t| t.over(Q::bars(2)));
                let half = half.blame(&by)?;
                all.push(Piece {
                    end: half,
                    to: one.from,
                    ..one
                });
                all.push(Piece {
                    at: half,
                    from: one.to,
                    ..one
                });
            }
        }
        all.retain(|p| p.at < p.end);
        out.push((k.word, all));
    }
    Ok(out)
}

/// A while in which it is turned: from when to when, where it is at both, and
/// who says so.
#[derive(Clone, Copy)]
struct While {
    at: Q,
    end: Q,
    from: f32,
    to: f32,
    by: Says,
}

/// Whose word goes before whose: the sound's, a gesture's, the note's own.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Says {
    Sound,
    Gesture,
    Note,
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
pub fn lines(p: &Player, events: &[Event], own: &[Event]) -> Result<Vec<Turned>, Refused> {
    let knobs = knobs(p.instrument);
    let mut said: Vec<(&'static PortSpec, Vec<While>)> = Vec::new();
    for (word, pieces) in &p.sounds {
        let whiles = pieces.iter().map(|p| While {
            at: p.at,
            end: p.end,
            from: p.from as f32,
            to: p.to as f32,
            by: Says::Sound,
        });
        if let Some(knob) = knobs.iter().find(|k| k.word == *word) {
            said.push((*knob, whiles.collect()));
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
        // (As the player has it, where that moves by itself: it goes on moving.)
        if to.is_none() && p.sounds.iter().any(|s| s.0 == knob.word) {
            continue;
        }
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
        let new = While {
            at: e.at,
            end: e.at.plus(e.len)?,
            from,
            to,
            by: if *note { Says::Note } else { Says::Gesture },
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
    let mut now: BTreeSet<(Says, Q, usize)> = BTreeSet::new();
    let mut ends: BTreeSet<(Q, usize)> = BTreeSet::new();
    let mut on: Vec<Option<While>> = Vec::with_capacity(cuts.len());
    for t in &cuts {
        while let Some(i) = begin.next_if(|i| all.get(*i).is_some_and(|w| w.at <= *t)) {
            if let Some(w) = all.get(i).filter(|w| w.end > *t) {
                now.insert((w.by, w.at, i));
                ends.insert((w.end, i));
            }
        }
        while let Some((end, i)) = ends.first().copied().filter(|e| e.0 <= *t) {
            ends.remove(&(end, i));
            if let Some(w) = all.get(i) {
                now.remove(&(w.by, w.at, i));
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
