//! A value that moves: wherever a sound sets a number, `(fold 0.2)`, it may say a
//! way instead, `(fold (ripple 1/8 0.1 0.6))`. What a way is, is worked out here into
//! straight pieces, over the bars it is in force: what is written is known before
//! anybody plays it, who strikes when and who sounds.

use super::chance::spelt;
use super::eval::{Blame, Eval, Here, R, Value};
use super::music::{Event, Music, What};
use super::play::{is_kick, struck};
use super::prims::{drum_named, operands};
use super::read::{Form, Node};
use crate::pattern::time::Q;
use std::rc::Rc;
use synth::instruments::node::Drum;

/// How something goes as time does.
#[derive(Clone)]
pub enum Way {
    Still(f64),
    /// `(ramp 8 200 3000)`: over so many bars from here to there, and it stays;
    /// `(ramp whole 200 3000)`: over as long as the sound is this one.
    Ramp(Option<Q>, f64, f64),
    /// `(shape 0.6 1 (1.6 0.6))`: where it is in each beat, round and round.
    Shape(Vec<(f64, f64)>),
    /// `(ripple 1/8 0.2 0.9)`: from the first to the second and back in so long, over
    /// and over, from the song's first bar.
    Ripple(Q, f64, f64),
    /// `(hit-by kick 2 6)`: at the second when they strike as hard as they can, less
    /// far when softer, and back at the first after half a beat, or after so many:
    /// `(hit-by kick 2 6 1)`. A tape's strokes are strokes.
    HitBy(Rc<str>, f64, f64, Q),
    /// `(swell-to kick 0 6)`: that turned about in time: up from the first to the second
    /// over the half beat before they strike, or over so many, `(swell-to kick 0 6 3/2)`,
    /// and back at the first as they do. (To one that comes sooner than that after the
    /// last it gets only so far as there is time for, at the same pace.)
    SwellTo(Rc<str>, f64, f64, Q),
    /// `(while lead 0.2 1)`: the first while they sound, the second while not. With no
    /// second, `(while lead 0.2)`, it is then as the player has it by themselves.
    While(Rc<str>, f64, Option<f64>),
    /// `(while (playing drums) 2 1.3)`: the first in every scene they play in, the
    /// second in the others, however many rests they have there. It goes over in the bar
    /// before, or in so many beats, `(while (playing drums) 2 1.3 2)`, and is there as
    /// the scene begins. (`(while drums 2 1.3)` goes by each of their strokes. And who
    /// has a line in a scene and is never heard in it does not play there, though
    /// `playing` by itself, which goes by the lines, says so.)
    Playing(Rc<str>, f64, Option<f64>, Q),
    /// `(each-note (pick 1 2))`: asked anew at every note.
    EachNote(Node, Here),
    Sum(Rc<Way>, Rc<Way>),
    Times(Rc<Way>, Rc<Way>),
}

impl std::fmt::Debug for Way {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.ends() {
            Some((a, b)) => write!(f, "{a}..{b}"),
            None => write!(f, "each note its own"),
        }
    }
}

/// A straight piece of a way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub at: Q,
    pub end: Q,
    pub from: f64,
    pub to: f64,
}

impl Piece {
    pub fn value(&self, t: Q) -> f64 {
        let long = self.end.to_f64() - self.at.to_f64();
        let along = ((t.to_f64() - self.at.to_f64()) / long.max(1e-9)).clamp(0.0, 1.0);
        // (Where one end is no number yet, the other is still what it is.)
        if self.to.is_nan() && along <= 0.0 {
            self.from
        } else if self.from.is_nan() && along >= 1.0 {
            self.to
        } else {
            self.from + (self.to - self.from) * along
        }
    }
}

/// Whose way it is, and what is played around them.
pub struct Song<'a> {
    pub who: &'a str,
    /// The word that is turned, and when it became this.
    pub word: &'static str,
    pub since: Q,
    /// Where it is with nobody turning it (no number: as is found out later).
    pub own: f64,
    /// Whether it is one of a few things, with nothing between two.
    pub choice: bool,
    pub music: &'a Music,
    pub bpm: u32,
}

/// Straight pieces a wave is drawn in, each way: no further off it than a
/// hundredth of its height.
const EACH_WAY: i64 = 6;
/// The fastest wave, times a second: what most of an instrument hears is asked for
/// some seven hundred times a second, and faster than this it goes in steps.
const FASTEST: f64 = 40.0;

/// The ways there are, by the words that say them.
pub fn way(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ends = |ev: &mut Eval, a: &Node, b: &Node| -> R<(f64, f64)> {
        Ok((ev.num(a, here)?.to_f64(), ev.num(b, here)?.to_f64()))
    };
    let long = |ev: &mut Eval, n: &Node| match ev.num(n, here)? {
        q if q > Q::ZERO => Ok(q),
        _ => n.fault("it takes some time"),
    };
    let named = |n: &Node| match n.word() {
        Some(w) => Ok(Rc::from(w)),
        None => n.fault("a player, or a drum"),
    };
    let way = match call.head() {
        Some("ramp") => {
            let [bars, a, b] = operands(call, x, "(ramp bars from to) or (ramp whole from to)")?;
            let (a, b) = ends(ev, a, b)?;
            let bars = match bars.word() {
                Some("whole") => None,
                _ => Some(long(ev, bars)?),
            };
            Way::Ramp(bars, a, b)
        }
        Some("ripple") => {
            let [each, a, b] = operands(call, x, "(ripple how-long from to)")?;
            let ((a, b), each) = (ends(ev, a, b)?, long(ev, each)?);
            Way::Ripple(each, a, b)
        }
        Some("while") => {
            const SAID: &str =
                "(while player sounding resting) or (while (playing player) 2 1.3 beats)";
            let (who, a, b, beats) = match x {
                [who, a] => (who, a, None, None),
                [who, a, b] => (who, a, Some(b), None),
                [who, a, b, beats] => (who, a, Some(b), Some(beats)),
                _ => return call.fault(SAID),
            };
            let a = ev.num(a, here)?.to_f64();
            let b = b.map(|b| ev.num(b, here)).transpose()?.map(Q::to_f64);
            // (As it is written: what `playing` is by itself, of the scene that is being
            // written, is asked here of each.)
            match (who.head(), who.list(), beats) {
                (Some("playing"), Some([_, who]), beats) => {
                    let over = match beats {
                        Some(n) => long(ev, n)?.over(Q::bars(4)).blame(n)?,
                        None => Q::BAR,
                    };
                    Way::Playing(named(who)?, a, b, over)
                }
                (_, _, None) => Way::While(named(who)?, a, b),
                _ => return call.fault(SAID),
            }
        }
        Some(word @ ("hit-by" | "swell-to")) => {
            let (who, a, b, over) = match x {
                [who, a, b] => (who, a, b, Q::ratio::<1, 8>()),
                [who, a, b, beats] => {
                    let over = long(ev, beats)?.over(Q::bars(4)).blame(beats)?;
                    (who, a, b, over)
                }
                _ => return call.fault(format!("({word} player resting struck)")),
            };
            let ((a, b), who) = (ends(ev, a, b)?, named(who)?);
            match word {
                "hit-by" => Way::HitBy(who, a, b, over),
                _ => Way::SwellTo(who, a, b, over),
            }
        }
        Some("each-note") => {
            let [what] = operands(call, x, "(each-note number)")?;
            Way::EachNote(what.clone(), here.clone())
        }
        _ => {
            let mut all = Vec::new();
            for n in x.iter().filter(|n| !matches!(n.form, Form::Remark(_))) {
                all.push(match n.list() {
                    Some([a, b]) if matches!(a.form, Form::Num(..)) => ends(ev, a, b)?,
                    _ => ends(ev, n, n)?,
                });
            }
            if all.is_empty() {
                return call.fault("(shape 0.6 1 (1.6 0.6)): where it is in each beat");
            }
            Way::Shape(all)
        }
    };
    Ok(Value::Way(Rc::new(way)))
}

impl Way {
    /// What a value says, if it is a number or a way.
    pub fn of(v: &Value) -> Option<Way> {
        match v {
            Value::Num(q) => Some(Way::Still(q.to_f64())),
            Value::Way(w) => Some((**w).clone()),
            _ => None,
        }
    }

    pub fn still(&self) -> Option<f64> {
        match self {
            Way::Still(x) => Some(*x),
            _ => None,
        }
    }

    /// The least and the most it comes to, if that is known before it is asked.
    pub fn ends(&self) -> Option<(f64, f64)> {
        let of = |all: &[f64]| {
            let least = all.iter().copied().fold(f64::INFINITY, f64::min);
            (least, all.iter().copied().fold(f64::NEG_INFINITY, f64::max))
        };
        match self {
            Way::Still(x) => Some((*x, *x)),
            Way::Ramp(_, a, b)
            | Way::Ripple(_, a, b)
            | Way::HitBy(_, a, b, _)
            | Way::SwellTo(_, a, b, _) => Some(of(&[*a, *b])),
            // (Its own is within what it can be.)
            Way::While(_, a, b) | Way::Playing(_, a, b, _) => Some(of(&[*a, b.unwrap_or(*a)])),
            Way::Shape(all) => Some(of(&all
                .iter()
                .flat_map(|(a, b)| [*a, *b])
                .collect::<Vec<_>>())),
            Way::EachNote(..) => None,
            Way::Sum(a, b) => {
                let ((a, b), (c, d)) = (a.ends()?, b.ends()?);
                Some((a + c, b + d))
            }
            Way::Times(a, b) => {
                let ((a, b), (c, d)) = (a.ends()?, b.ends()?);
                Some(of(&[a * c, a * d, b * c, b * d]))
            }
        }
    }

    /// As a page would say it: `(+ 0.1 (while lead 0.9 0))`. (So an edit can write
    /// down what moves; what it adds and adds again is one number.)
    pub fn written(&self, at: &Node) -> Node {
        let exact = |q: Q| at.saying(Form::Num(q, spelt(q).into()));
        let num = |x: f64| {
            let parts = Q::bars((x * 1e6).round() as i64);
            exact(parts.over(Q::bars(1_000_000)).unwrap_or(Q::ZERO))
        };
        let word = |w: &str| at.saying(Form::Word(w.into()));
        let said = |head: &str, rest: Vec<Node>| {
            at.saying(Form::List([vec![word(head)], rest].concat().into()))
        };
        match self {
            Way::Still(x) => num(*x),
            Way::Ramp(bars, a, b) => {
                let bars = bars.map_or(word("whole"), exact);
                said("ramp", vec![bars, num(*a), num(*b)])
            }
            Way::Shape(all) => {
                let one = |(a, b): &(f64, f64)| match a == b {
                    true => num(*a),
                    false => at.saying(Form::List([num(*a), num(*b)].into())),
                };
                said("shape", all.iter().map(one).collect())
            }
            Way::Ripple(each, a, b) => said("ripple", vec![exact(*each), num(*a), num(*b)]),
            Way::HitBy(who, a, b, over) | Way::SwellTo(who, a, b, over) => {
                let head = match self {
                    Way::HitBy(..) => "hit-by",
                    _ => "swell-to",
                };
                let beats = num(4.0 * over.to_f64());
                said(head, vec![word(who), num(*a), num(*b), beats])
            }
            Way::While(who, a, b) => {
                let numbers = [Some(*a), *b].into_iter().flatten().map(num);
                said("while", [word(who)].into_iter().chain(numbers).collect())
            }
            Way::Playing(who, a, b, over) => {
                let who = said("playing", vec![word(who)]);
                // (With no second it is over a bar, always.)
                let beats = b.map(|_| 4.0 * over.to_f64());
                let numbers = [Some(*a), *b, beats].into_iter().flatten().map(num);
                said("while", [who].into_iter().chain(numbers).collect())
            }
            Way::EachNote(what, _) => said("each-note", vec![what.clone()]),
            Way::Sum(..) => {
                let (still, moving) = self.parts(0.0, |a, b| a + b);
                let all = moving.iter().map(|w| w.written(at));
                said("+", [num(still)].into_iter().chain(all).collect())
            }
            Way::Times(..) => {
                let (still, moving) = self.parts(1.0, |a, b| a * b);
                let all = moving.iter().map(|w| w.written(at));
                said("*", [num(still)].into_iter().chain(all).collect())
            }
        }
    }

    /// What is left of it after so many bars: of a ramp the rest, from where it is by
    /// then, or where it went. (`whole` went there.)
    pub fn after(&self, gone: Q) -> Way {
        if gone <= Q::ZERO {
            return self.clone();
        }
        match self {
            Way::Ramp(None, _, b) => Way::Still(*b),
            Way::Ramp(Some(bars), a, b) => match bars.minus(gone) {
                Ok(left) if left > Q::ZERO => {
                    let along = gone.to_f64() / bars.to_f64();
                    Way::Ramp(Some(left), a + (b - a) * along, *b)
                }
                _ => Way::Still(*b),
            },
            Way::Sum(a, b) => match (a.after(gone), b.after(gone)) {
                (Way::Still(a), Way::Still(b)) => Way::Still(a + b),
                (Way::Still(0.0), w) | (w, Way::Still(0.0)) => w,
                (a, b) => Way::Sum(Rc::new(a), Rc::new(b)),
            },
            Way::Times(a, b) => match (a.after(gone), b.after(gone)) {
                (Way::Still(a), Way::Still(b)) => Way::Still(a * b),
                (Way::Still(0.0), _) | (_, Way::Still(0.0)) => Way::Still(0.0),
                (Way::Still(1.0), w) | (w, Way::Still(1.0)) => w,
                (a, b) => Way::Times(Rc::new(a), Rc::new(b)),
            },
            _ => self.clone(),
        }
    }

    /// From how it is to a number, over so many bars: what moves by itself does so less
    /// and less.
    pub fn going_to(&self, to: f64, bars: Q) -> Way {
        let ramp = |a: f64, b: f64| Way::Ramp(Some(bars), a, b);
        match self {
            Way::Still(a) if *a == to => Way::Still(to),
            Way::Still(a) => ramp(*a, to),
            w => Way::Sum(
                Rc::new(Way::Times(Rc::new(w.clone()), Rc::new(ramp(1.0, 0.0)))),
                Rc::new(ramp(0.0, to)),
            ),
        }
    }

    /// What a sum, or a product, is made of: its numbers as one, and all that moves.
    fn parts(&self, none: f64, both: fn(f64, f64) -> f64) -> (f64, Vec<&Way>) {
        let (mut still, mut moving, mut left) = (none, Vec::new(), vec![self]);
        while let Some(w) = left.pop() {
            match (self, w) {
                (_, Way::Still(x)) => still = both(still, *x),
                (Way::Sum(..), Way::Sum(a, b)) | (Way::Times(..), Way::Times(a, b)) => {
                    left.extend([&**b, &**a]);
                }
                _ => moving.push(w),
            }
        }
        (still, moving)
    }

    /// Its pieces from one bar to another, one after another without a gap.
    pub fn pieces(
        &self,
        ev: &mut Eval,
        song: &Song,
        by: &Node,
        (at, end): (Q, Q),
    ) -> R<Vec<Piece>> {
        let whole = |from: f64, to: f64| Piece { at, end, from, to };
        let mut out: Vec<Piece> = Vec::new();
        match self {
            Way::Still(x) => out.push(whole(*x, *x)),
            Way::Ramp(bars, a, b) => {
                // (`whole` is as long as the sound stays this one, in all its words.)
                let (from, there) = match bars {
                    Some(bars) => (song.since, song.since.plus(*bars).blame(by)?),
                    None => (at, end.min(song.music.len.0)),
                };
                let ramp = Piece {
                    at: from,
                    end: there,
                    from: *a,
                    to: *b,
                };
                if song.choice {
                    let half = from.plus(there).and_then(|t| t.over(Q::bars(2)));
                    let half = half.blame(by)?;
                    out.extend(cut(whole(*a, *a), at, half));
                    out.extend(cut(whole(*b, *b), half, there));
                } else {
                    out.extend(cut(ramp, at, end));
                }
                out.extend(cut(whole(*b, *b), there, end));
            }
            Way::Shape(all) => {
                let beat = Q::ratio::<1, 4>();
                let mut t = song.since;
                for (from, to) in all.iter().cycle() {
                    if t >= end {
                        break;
                    }
                    ev.making(by, 1)?;
                    let next = t.plus(beat).blame(by)?;
                    out.extend(cut(
                        Piece {
                            at: t,
                            end: next,
                            from: *from,
                            to: *to,
                        },
                        at,
                        end,
                    ));
                    t = next;
                }
            }
            Way::Ripple(each, a, b) => {
                let times = f64::from(song.bpm) / 240.0 / each.to_f64();
                if times > FASTEST {
                    return by.fault(format!(
                        "a ripple of {times:.0} times a second is heard as steps: {FASTEST} is the most"
                    ));
                }
                let step = each.over(Q::bars(2 * EACH_WAY)).blame(by)?;
                let place = |k: i64| {
                    let turn = std::f64::consts::PI * k as f64 / EACH_WAY as f64;
                    a + (b - a) * 0.5 * (1.0 - turn.cos())
                };
                let mut k = at.over(step).blame(by)?.floor();
                while step.times(k).blame(by)? < end {
                    ev.making(by, 1)?;
                    let wave = Piece {
                        at: step.times(k).blame(by)?,
                        end: step.times(k + 1).blame(by)?,
                        from: place(k),
                        to: place(k + 1),
                    };
                    out.extend(cut(wave, at, end));
                    k += 1;
                }
            }
            Way::HitBy(who, rest, hit, fall) => {
                let struck = strokes(ev, song.music, who, by)?;
                let first = struck.first().map_or(end, |s| end.min(s.0));
                out.extend(cut(whole(*rest, *rest), at, first));
                let mut was: Option<Piece> = None;
                for (k, (s, vel)) in struck.iter().enumerate() {
                    ev.making(by, 1)?;
                    let next = struck.get(k + 1).map_or(end, |n| end.min(n.0));
                    let down = s.plus(*fall).blame(by)?;
                    // (A soft one after a hard one does not let go of what it holds.)
                    let far = (hit - rest) * f64::from(vel.clamp(0.0, 1.0));
                    let held = was.map_or(0.0, |w| w.value(*s) - rest);
                    let falls = Piece {
                        at: *s,
                        end: down,
                        from: rest + if held.abs() > far.abs() { held } else { far },
                        to: *rest,
                    };
                    was = Some(falls);
                    out.extend(cut(falls, at, next));
                    out.extend(cut(whole(*rest, *rest), down.max(*s), next));
                }
            }
            Way::SwellTo(who, rest, full, rise) => {
                let (mut t, mut last) = (at, Q::ZERO);
                for (s, vel) in strokes(ev, song.music, who, by)? {
                    ev.making(by, 1)?;
                    let from = s.minus(*rise).blame(by)?.max(last);
                    let part = (s.to_f64() - from.to_f64()) / rise.to_f64();
                    let far = (full - rest) * f64::from(vel.clamp(0.0, 1.0)) * part;
                    let swells = Piece {
                        at: from,
                        end: s,
                        from: *rest,
                        to: rest + far,
                    };
                    out.extend(cut(whole(*rest, *rest), t, from));
                    out.extend(cut(swells, at, end));
                    (t, last) = (t.max(s), s);
                }
                out.extend(cut(whole(*rest, *rest), t, end));
            }
            Way::While(who, sounding, resting) => {
                let resting = &resting.unwrap_or(song.own);
                let mut spans = Vec::new();
                for e in theirs(song.music, who, by)? {
                    spans.push((e.at, e.at.plus(e.len).blame(by)?));
                }
                spans.sort_unstable();
                let mut t = at;
                for (from, to) in spans {
                    out.extend(cut(whole(*resting, *resting), t, from));
                    out.extend(cut(whole(*sounding, *sounding), t.max(from), to));
                    t = t.max(to);
                }
                out.extend(cut(whole(*resting, *resting), t, end));
            }
            Way::Playing(who, there, elsewhere, over) => {
                let scenes = scenes_with(song.music, who, by)?;
                let elsewhere = elsewhere.unwrap_or(song.own);
                let is = |plays: bool| if plays { *there } else { elsewhere };
                let mut was = scenes.first().is_some_and(|s| s.1);
                let (mut t, mut last) = (at, Q::ZERO);
                for (begins, plays) in scenes {
                    if plays != was {
                        // (Not before the last one began, however short it is.)
                        let from = begins.minus(*over).blame(by)?.max(last);
                        let goes = Piece {
                            at: from,
                            end: begins,
                            from: is(was),
                            to: is(plays),
                        };
                        out.extend(cut(whole(is(was), is(was)), t, from));
                        out.extend(cut(goes, at, end));
                        (t, was) = (t.max(begins), plays);
                    }
                    last = begins;
                }
                out.extend(cut(whole(is(was), is(was)), t, end));
            }
            Way::EachNote(what, here) => {
                let own = |e: &&Event| e.part.as_deref() == Some(song.who);
                let notes = song.music.events.iter().filter(own);
                let mut struck: Vec<Q> = notes.filter(|e| sounds(e)).map(|e| e.at).collect();
                struck.sort_unstable();
                struck.dedup();
                // (The first is there from the beginning; and each is drawn by when
                // it is struck, so that one more moves none of the others.)
                let mut t = at;
                let last = struck.iter().rposition(|s| *s <= at).unwrap_or(0);
                for (k, s) in struck.iter().enumerate().skip(last) {
                    let next = struck.get(k + 1).copied().unwrap_or(end);
                    let drawn = format!("{} {} {s:?}", song.who, song.word);
                    let to = ev.apart(&drawn, |ev| ev.num(what, here))?.to_f64();
                    out.extend(cut(whole(to, to), t, next));
                    t = t.max(next);
                }
            }
            Way::Sum(a, b) | Way::Times(a, b) => {
                let sum = matches!(self, Way::Sum(..));
                let (a, b) = (
                    a.pieces(ev, song, by, (at, end))?,
                    b.pieces(ev, song, by, (at, end))?,
                );
                out = joined(&a, &b, |a, b| if sum { a + b } else { a * b });
            }
        }
        Ok(out)
    }
}

/// Two ways over the same bars, `how` one and the other come to.
pub fn joined(a: &[Piece], b: &[Piece], how: impl Fn(f64, f64) -> f64) -> Vec<Piece> {
    let mut cuts: Vec<Q> = a.iter().chain(b).flat_map(|p| [p.at, p.end]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let on = |all: &[Piece], t: Q| {
        let k = all.partition_point(|p| p.end <= t);
        all.get(k).filter(|p| p.at <= t).copied()
    };
    let mut out = Vec::new();
    for w in cuts.windows(2) {
        let [at, end] = *w else { continue };
        let (Some(a), Some(b)) = (on(a, at), on(b, at)) else {
            continue;
        };
        out.push(Piece {
            at,
            end,
            from: how(a.value(at), b.value(at)),
            to: how(a.value(end), b.value(end)),
        });
    }
    out
}

/// What of a piece is between two bars.
fn cut(p: Piece, from: Q, to: Q) -> Option<Piece> {
    let (at, end) = (p.at.max(from), p.end.min(to));
    (at < end).then(|| Piece {
        at,
        end,
        from: p.value(at),
        to: p.value(end),
    })
}

fn sounds(e: &Event) -> bool {
    matches!(
        e.what,
        What::Note { .. } | What::Hit { .. } | What::Palm { .. }
    )
}

/// When each scene begins, and whether they play in it: by hand or from a tape of
/// their own, and not only to join it to the next.
fn scenes_with(music: &Music, who: &str, by: &Node) -> R<Vec<(Q, bool)>> {
    let mut scenes: Vec<(Q, bool)> = (music.events.iter())
        .filter(|e| matches!(e.what, What::Section { .. }))
        .map(|e| (e.at, false))
        .collect();
    let joins = super::music::joining(&music.events);
    let mut plays = false;
    for e in &music.events {
        let heard = sounds(e) || matches!(e.what, What::Read(_) | What::Sweep { .. });
        if e.part.as_deref() != Some(who) || !heard || joins(e) {
            continue;
        }
        plays = true;
        let past = scenes.partition_point(|s| s.0 <= e.at);
        if let Some(s) = past.checked_sub(1).and_then(|k| scenes.get_mut(k)) {
            s.1 = true;
        }
    }
    match plays {
        true => Ok(scenes),
        false => by.fault(format!("nobody called `{who}` plays")),
    }
}

/// When somebody strikes, or a drum is struck, whoever has it, and how hard: what is
/// on a tape too, when it runs.
fn strokes(ev: &Eval, music: &Music, who: &str, by: &Node) -> R<Vec<(Q, f32)>> {
    let drum = drum_named(who);
    let own = |e: &Event| e.part.as_deref() == Some(who);
    let plays = music.events.iter().any(|e| match &e.what {
        What::Read(r) => own(e) || r.reel.music.events.iter().any(own),
        _ => own(e),
    });
    if !plays && drum.is_none() {
        return by.fault(format!("nobody called `{who}` plays, and it is no drum"));
    }
    let is = |e: &Event| match e.what {
        _ if plays => own(e),
        _ if drum == Some(Drum::Kick) => is_kick(&ev.song.players, e),
        What::Hit { drum: d, .. } => Some(d) == drum,
        _ => false,
    };
    struck(music, &is).blame(by)
}

/// All that a player strikes and sings, or all strokes of a drum, whoever has it.
fn theirs<'a>(music: &'a Music, who: &'a str, by: &Node) -> R<impl Iterator<Item = &'a Event>> {
    let drum = drum_named(who);
    let plays = music.events.iter().any(|e| e.part.as_deref() == Some(who));
    if !plays && drum.is_none() {
        return by.fault(format!("nobody called `{who}` plays, and it is no drum"));
    }
    let is = move |e: &&Event| match (&e.what, plays) {
        (_, true) => e.part.as_deref() == Some(who),
        (What::Hit { drum: d, .. }, false) => Some(*d) == drum,
        _ => false,
    };
    Ok(music.events.iter().filter(move |e| sounds(e)).filter(is))
}
