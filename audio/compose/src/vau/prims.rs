//! The operators that cannot be written in the language itself. Each gets
//! its operands unplayed, as the language's own operators may.

use super::chance;
use super::eval::{
    Blame, Eval, Here, Names, Op, Param, R, SETTINGS, Section, Stretch, Value, changed, later,
};
use super::music::{Air, Event, Length, Music, Palm, Pull, Taken, Told, What};
use super::read::{At, Form, Node};
use super::table::Words;
use super::tape::{self, Read};
use super::ways;
use crate::pattern::time::Q;
use crate::pattern::tower::Scale;
use std::rc::Rc;
use std::sync::OnceLock;
use synth::instruments::node::{Drum, sounds::Line};

pub type Prim = fn(&mut Eval, &Node, &[Node], &Here) -> R<Value>;

const PRIMS: &[(&str, Prim)] = &[
    // The language.
    ("op", op),
    ("vau", nameless),
    ("phrase", phrase),
    ("let", bind),
    ("eval", eval),
    ("quote", quote),
    ("under", under),
    ("with", with),
    ("the", the),
    ("if", choose),
    ("for", each),
    ("use", book),
    ("step", step),
    ("become", becomes),
    ("each", drafted),
    // Chance, and the mathematics of wandering.
    ("between", between),
    ("pick", pick),
    ("hire", hire),
    ("whoever", super::chairs::whoever),
    ("drawn-by", drawn_by),
    ("hired", super::chairs::hired),
    ("octaves-to", super::chairs::octaves_to),
    ("golden", |ev, c, x, h| {
        Ok(number(chance::fine(chance::golden(
            one(ev, c, x, h)?.to_f64(),
        ))))
    }),
    ("drift", |ev, c, x, h| {
        let x = one(ev, c, x, h)?.to_f64();
        Ok(number(chance::fine(chance::drift(ev.song.seed, x))))
    }),
    ("orbit", |ev, c, x, h| match x {
        [r, k] => {
            let (r, k) = (ev.num(r, h)?.to_f64(), ev.whole(k, h)?);
            let k = u32::try_from(k.max(0)).unwrap_or(0);
            Ok(number(chance::fine(chance::orbit(ev.song.seed, r, k))))
        }
        _ => c.fault("(orbit r k)"),
    }),
    ("euclid", euclid),
    ("cells", cells),
    ("changes", |ev, c, x, h| match x {
        [from, rows] => {
            let (from, rows) = (ev.whole(from, h)?.max(0), ev.whole(rows, h)?.max(1));
            Ok(Value::Text(
                chance::changes(from as usize, rows as usize).into(),
            ))
        }
        _ => c.fault("(changes from rows)"),
    }),
    ("unfold", unfold),
    ("title", title),
    ("invent", invent),
    ("progress", progress),
    ("voices", super::voices::voices),
    ("kicks", |ev, c, x, h| match x {
        [n, f] => {
            let (n, f) = (ev.whole(n, h)?.clamp(1, 8), feel(ev, f, h)?);
            let text = super::beats::kicks(n as usize, f, &mut || ev.draw(c));
            Ok(Value::Text(text.into()))
        }
        _ => c.fault("(kicks how-many 'back)"),
    }),
    ("snares", |ev, c, x, h| {
        let [f] = operands(c, x, "(snares 'back)")?;
        let f = feel(ev, f, h)?;
        let text = super::beats::snares(f, &mut || ev.draw(c));
        Ok(Value::Text(text.into()))
    }),
    ("kicked", |ev, c, x, h| match x {
        [riff, bars] => {
            let Value::Text(t) = ev.eval(riff, h)? else {
                return riff.fault("a riff is a text");
            };
            let bars = ev.whole(bars, h)?.clamp(1, 16) as usize;
            let text = super::beats::feet(&t, bars, &mut || ev.draw(c));
            Ok(Value::Text(text.into()))
        }
        _ => c.fault("(kicked riff bars)"),
    }),
    ("ticks", |ev, c, _, _| {
        let text = super::beats::ticks(&mut || ev.draw(c));
        Ok(Value::Text(text.into()))
    }),
    // Expressions, taken apart unplayed.
    ("source", source),
    ("written-out", |ev, c, x, h| {
        Ok(match source(ev, c, x, h)? {
            Value::Code(n) => Value::Code(written_out(&n)),
            v => v,
        })
    }),
    ("played", played_once),
    ("handed", handed),
    ("is", |ev, c, x, h| {
        let [a, b] = operands(c, x, "(is this that)")?;
        let same = match (ev.eval(a, h)?, ev.eval(b, h)?) {
            // (As they are written, wherever that is.)
            (Value::Code(a), Value::Code(b)) => same(&a, &b),
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Text(a), Value::Text(b)) => a == b,
            // (A text taken from what is written is one.)
            (Value::Code(n), Value::Text(t)) | (Value::Text(t), Value::Code(n)) => {
                matches!(&n.form, Form::Text(o) if *o == t)
            }
            _ => false,
        };
        Ok(Value::Num(Q::bars(i64::from(same))))
    }),
    // (The same thing, or one somewhere in what is written.)
    ("says", |ev, c, x, h| {
        let [a, b] = x else {
            return c.fault("(says written this)");
        };
        fn anywhere(n: &Node, what: &Node) -> bool {
            same(n, what) || (n.list()).is_some_and(|l| l.iter().any(|x| anywhere(x, what)))
        }
        let said = match (ev.eval(a, h)?, ev.eval(b, h)?) {
            (Value::Code(a), Value::Code(b)) => anywhere(&a, &b),
            _ => false,
        };
        Ok(Value::Num(Q::bars(i64::from(said))))
    }),
    // One player listening to another.
    ("their", their),
    ("playing", playing),
    ("just-played", heard),
    ("just-struck", heard_strokes),
    ("where", where_),
    ("struck", |ev, c, x, h| {
        let ([which], x) = leading(c, x, "(struck kick music) or (struck (kick snare) music)")?;
        let mut drums = Vec::new();
        for w in which.list().unwrap_or(std::slice::from_ref(which)) {
            match w.word().and_then(drum_named) {
                Some(d) => drums.push(d),
                None => return w.fault(format!("no drum `{w}`")),
            }
        }
        let m = ev.in_turn(x, h)?;
        let text = tape::struck(&drums, &m).blame(c)?;
        Ok(Value::Text(text.into()))
    }),
    // `(pulse (rests (their lead)) riff)`: only where the tune breathes.
    ("rests", |ev, c, x, h| {
        let m = ev.in_turn(x, h)?;
        Ok(Value::Text(tape::rests(&m).blame(c)?.into()))
    }),
    ("edits", |ev, c, x, h| {
        let ([kind], x) = leading(c, x, "(edits brake music)")?;
        let known = kind.word().filter(|k| tape::KINDS.contains(k));
        let Some(k) = known else {
            return kind.fault(format!("an edit is one of {}", tape::KINDS.join(", ")));
        };
        let m = ev.uncopied(x, h)?;
        // (Everyone who listens to a tape asks the same of it.)
        let known = (ev.section.iter().flat_map(|s| &s.read_off))
            .find(|(of, kind, _)| Rc::ptr_eq(of, &m) && &**kind == k);
        if let Some((_, _, text)) = known {
            return Ok(Value::Text(text.clone()));
        }
        let text: Rc<str> = tape::edits(k, &m).blame(c)?.into();
        if let Some(s) = &mut ev.section
            && s.windows.iter().any(|w| Rc::ptr_eq(&w.3, &m))
        {
            s.read_off.push((m, k.into(), text.clone()));
        }
        Ok(Value::Text(text))
    }),
    ("tail", |ev, c, x, h| part_of(ev, c, x, h, |l| l.get(1..))),
    ("but-last", |ev, c, x, h| {
        part_of(ev, c, x, h, |l| l.get(..l.len().saturating_sub(1)))
    }),
    // (A call's own word: `(called '(roll 4 1))` is `roll`.)
    ("called", |ev, c, x, h| {
        let list = items(ev, c, x, h)?;
        match list.list().and_then(<[Node]>::first) {
            Some(word) => Ok(Value::Code(word.clone())),
            None => c.fault("nothing is called there"),
        }
    }),
    // What a sound has a word at, `(sound-at 'drive (source yoi))`: as it says, or
    // else as its instrument has it by itself, and of what goes from here to there what
    // is left. (A page says `(knob drive m)`.)
    ("sound-at", |ev, c, x, h| {
        let [w, s] = operands(c, x, "(knob word sound)")?;
        let (Value::Code(w), Value::Code(s)) = (ev.eval(w, h)?, ev.eval(s, h)?) else {
            return c.fault("(knob word sound)");
        };
        super::sounds::by_now(ev, c, w.word().unwrap_or_default(), &s, h)
    }),
    ("turned-into", super::sounds::turned_into),
    ("nth", nth),
    ("count", count),
    ("override", override_lines),
    ("reword", reword),
    ("item-by-item", item_by_item),
    ("past", past),
    ("letters", letters),
    ("furthest", furthest),
    ("window", window),
    ("restruck", restruck),
    ("rewrite", |_, c, _, _| {
        c.fault(
            "(rewrite phrase edit...) changes a phrase from here on, and is a line of a section or of the song",
        )
    }),
    ("as-written", |_, c, _, _| {
        c.fault("(rewrite phrase as-written) is the phrase as the page has it, and only that")
    }),
    ("until", |_, c, _, _| {
        c.fault(
            "(until 150 seconds line...) goes on until the song is so long, and is a line of it",
        )
    }),
    // Numbers.
    ("+", |ev, c, x, h| {
        fold(ev, c, x, h, |a, b| a.plus(b), Some(ways::Way::Sum))
    }),
    ("-", |ev, c, x, h| {
        fold(ev, c, x, h, |a, b| a.minus(b), None)
    }),
    ("*", |ev, c, x, h| {
        fold(ev, c, x, h, |a, b| a.scale(b), Some(ways::Way::Times))
    }),
    ("/", |ev, c, x, h| fold(ev, c, x, h, |a, b| a.over(b), None)),
    ("mod", |ev, c, x, h| {
        let rest = |a: Q, b: Q| a.minus(b.times(a.over(b)?.floor())?);
        fold(ev, c, x, h, rest, None)
    }),
    ("floor", |ev, c, x, h| {
        Ok(number(Q::bars(one(ev, c, x, h)?.floor())))
    }),
    ("join", join),
    ("=", |ev, c, x, h| test(ev, c, x, h, |a, b| a == b)),
    ("<", |ev, c, x, h| test(ev, c, x, h, |a, b| a < b)),
    // Music.
    ("tune", tune),
    ("chords", chords),
    ("grid", grid),
    ("rest", |ev, c, x, h| {
        let beats = one(ev, c, x, h)?;
        music(Music::rest(bars(c, beats)?))
    }),
    ("silence", silence),
    ("breath", breath),
    ("out", out),
    ("rise", |ev, c, x, h| sweep(ev, c, x, h, true)),
    ("fall", |ev, c, x, h| sweep(ev, c, x, h, false)),
    ("seq", |ev, _, x, h| music(ev.in_turn(x, h)?)),
    ("par", |ev, _, x, h| music(ev.together(x, h)?)),
    ("hold", hold),
    ("loop", looped),
    ("at", at),
    ("enters", enters),
    ("echoes", |_, c, _, _| {
        c.fault("(echoes 3/4 0.5) is a line of a song or of a section: beats apart, and how much comes back")
    }),
    ("louder", |_, c, _, _| {
        c.fault("(louder 3) is a line of a section: all of it, so many dB louder")
    }),
    ("over", |_, c, _, _| {
        c.fault("(over chords) says what a section stands on, and is a line of it")
    }),
    ("free", |ev, _, x, h| {
        let mut m = ev.in_turn(x, h)?;
        let asks = |e: &&mut Event| matches!(e.pull, Pull::Settles | Pull::Chord);
        for e in m.events.iter_mut().filter(asks) {
            e.pull = Pull::Free;
        }
        music(m)
    }),
    ("last", last),
    ("pace", pace),
    ("dynamics", dynamics),
    ("every", every),
    ("after", after),
    // The second music, as long as the first.
    ("as-long", |ev, c, x, h| {
        let [first, second] = operands(c, x, "(as-long first second)")?;
        let (first, second) = (ev.music(first, h)?, ev.music(second, h)?);
        music(second.slice(Q::ZERO, first.len.0).blame(c)?)
    }),
    ("take", take),
    ("skip", |ev, c, x, h| {
        cut_at(ev, c, x, h, |m, n| m.slice(n.min(m.len.0), m.len.0))
    }),
    // From a bar of it to its end, what is sounding there struck again.
    ("onward", |ev, c, x, h| {
        cut_at(ev, c, x, h, |m, n| {
            if n >= m.len.0 {
                return Ok(Music::default());
            }
            m.through(n.max(Q::ZERO), m.len.0)
        })
    }),
    // From one bar to another of it, what is sounding there struck again.
    ("through", |ev, c, x, h| {
        let ([from, to], x) = leading(c, x, "(through from to music)")?;
        let (from, to) = (ev.num(from, h)?, ev.num(to, h)?);
        let m = ev.uncopied(x, h)?;
        if from < Q::ZERO || to < from {
            return c.fault("from and to are bars of the music, in that order");
        }
        // (Past its end there is nothing.)
        let to = to.min(m.len.0);
        if to <= from {
            return music(Music::default());
        }
        music(m.through(from, to).blame(c)?)
    }),
    ("stretch", |ev, c, x, h| {
        cut_at(ev, c, x, h, |m, by| m.stretch(by))
    }),
    ("transpose", |ev, c, x, h| {
        cut_at(ev, c, x, h, |m, by| {
            let m = m.pitched(|p| p + by.to_f64() as f32);
            tape::each(&m, |r, len| r.transposed(len, by))
        })
    }),
    ("backwards", |ev, c, x, h| {
        let m = ev.in_turn(x, h)?;
        music(m.backwards().blame(c)?)
    }),
    ("mirror", |ev, _, x, h| {
        let m = ev.in_turn(x, h)?;
        let axis = m.first_pitch().unwrap_or(0.0);
        music(m.pitched(|p| 2.0 * axis - p))
    }),
    ("pulse", pulse),
    ("bend", bend),
    ("roots", roots),
    ("walked", walked),
    ("arp", arp),
    ("recoil", recoil),
    ("reel", reel),
    ("chop", chop),
    // How long stroke k of n is over the bars there are, each so much of the
    // one before it.
    ("shrinking", |ev, c, x, h| {
        let [k, n, ratio] = operands(c, x, "(shrinking stroke strokes ratio)")?;
        let (k, n) = (ev.whole(k, h)?, ev.whole(n, h)?);
        let of = ev.num(ratio, h)?;
        if !(1..=64).contains(&n) || !(1..=n).contains(&k) {
            return c.fault("a roll has 1 to 64 strokes");
        }
        if of <= Q::ZERO || of > Q::bars(4) {
            return ratio.fault("each stroke is some part of the one before it, or up to 4 of it");
        }
        let len = tape::stroke(h.world.bars, n, of, k - 1).blame(c)?;
        Ok(Value::Num(len))
    }),
    ("brake", |ev, c, x, h| {
        let m = ev.in_turn(x, h)?;
        music(tape::braked(&m, &c.at).blame(c)?)
    }),
    ("smear", |ev, c, x, h| {
        let m = ev.in_turn(x, h)?;
        music(tape::smeared(&m, synth::tape::Cloud::SMEAR).blame(c)?)
    }),
    ("crush", crush),
    ("grains", grains),
    ("by-hand", |ev, c, x, h| {
        let (speeds, m) = way(ev, c, x, h)?;
        music(tape::scratched(&m, &speeds, &c.at).blame(c)?)
    }),
    ("slide", |ev, c, x, h| {
        let (semis, m) = way(ev, c, x, h)?;
        music(tape::slid(&m, &semis, &c.at).blame(c)?)
    }),
    ("mask", |ev, c, x, h| {
        let ([cells], x) = leading(c, x, "(mask \"X-xX\" music)")?;
        let Value::Text(cells) = ev.eval(cells, h)? else {
            return cells.fault("a mask is a text: X open, x half open, - shut");
        };
        let m = ev.in_turn(x, h)?;
        music(tape::masked(&m, &cells).blame(c)?)
    }),
    ("edited", |ev, c, x, h| {
        let m = ev.in_turn(x, h)?;
        let text = tape::edited(&m).blame(c)?;
        Ok(Value::Text(text.into()))
    }),
    ("mangle", mangle),
    ("rates", |_, c, _, _| {
        c.fault("(rates 1 2 4) is how often a bass's mouth opens in each beat: (wobbled (rates 1 2 4) music)")
    }),
    ("wobbled", wobbled),
    // How a number moves, wherever a sound sets one.
    ("shape", super::ways::way),
    ("ramp", super::ways::way),
    ("ripple", super::ways::way),
    ("hit-by", super::ways::way),
    ("swell-to", super::ways::way),
    ("while", super::ways::way),
    ("each-note", super::ways::way),
    ("shaped", super::turned::shaped),
    // Between two sections (see `seam`).
    ("leading-in", |ev, c, x, h| {
        super::seam::leading_in(ev, c, x, h, false)
    }),
    ("growing-in", |ev, c, x, h| {
        super::seam::leading_in(ev, c, x, h, true)
    }),
    ("overhanging", super::seam::overhanging),
    ("ringing-out", super::seam::ringing_out),
    ("held-over", super::seam::held_over),
    ("only-left", |ev, c, x, h| {
        super::seam::only_left(ev, c, x, h, false)
    }),
    ("silent-are", |ev, c, x, h| {
        super::seam::only_left(ev, c, x, h, true)
    }),
    ("only-for", |ev, c, x, h| {
        super::seam::only_for(ev, c, x, h, super::seam::Taken::AsItIs)
    }),
    ("sung-over", |ev, c, x, h| {
        super::seam::only_for(ev, c, x, h, super::seam::Taken::Sung)
    }),
    ("taken-over", |ev, c, x, h| {
        super::seam::only_for(ev, c, x, h, super::seam::Taken::Played)
    }),
    ("just-said", super::seam::just_said),
    // The song.
    ("section", section),
    ("song", super::play::song),
];

pub fn named(w: &str) -> Option<Prim> {
    static NAMED: OnceLock<Words<&str, Prim>> = OnceLock::new();
    NAMED
        .get_or_init(|| PRIMS.iter().copied().collect())
        .get(w)
        .copied()
}

pub fn words() -> impl Iterator<Item = &'static str> {
    PRIMS.iter().map(|(n, _)| *n)
}

pub(super) fn music(m: Music) -> R<Value> {
    Ok(Value::Music(Rc::new(m)))
}

/// Beats as bars.
pub fn bars(node: &Node, beats: Q) -> R<Q> {
    beats.over(Q::bars(4)).blame(node)
}

fn one(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Q> {
    match x {
        [n] => ev.num(n, here),
        _ => call.fault("this takes one number"),
    }
}

// ---- The language ------------------------------------------------------

/// What a call was given, if it is as many as it takes; else how it is said.
pub(super) fn operands<'a, const N: usize>(
    call: &Node,
    x: &'a [Node],
    said: &str,
) -> R<&'a [Node; N]> {
    <&[Node; N]>::try_from(x).or_else(|_| call.fault(said))
}

/// The first of what a call was given, and all the rest.
pub(super) fn leading<'a, const N: usize>(
    call: &Node,
    x: &'a [Node],
    said: &str,
) -> R<(&'a [Node; N], &'a [Node])> {
    x.split_first_chunk().map_or_else(|| call.fault(said), Ok)
}

/// `(op name (played 'unplayed ...rest) here body...)`
fn op(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([name], rest) = leading(call, x, "(op name (operands) here body...)")?;
    let Some(name) = name.word() else {
        return call.fault("(op name (operands) here body...)");
    };
    ev.fresh(call, name)?;
    let Some(op) = operator(rest, here)? else {
        return call.fault("(op name (operands) here body...)");
    };
    ev.define(name, op, here);
    Ok(Value::Nothing)
}

/// `(vau ('unplayed) here body...)`: an operator with no name, to hand on.
fn nameless(_: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    match operator(x, here)? {
        Some(op) => Ok(op),
        None => call.fault("(vau (operands) here body...)"),
    }
}

/// `(operands) here body...`; none if it is not that.
fn operator(x: &[Node], here: &Here) -> R<Option<Value>> {
    let [params, place, body @ ..] = x else {
        return Ok(None);
    };
    let (Some(params), Some(place)) = (params.list(), place.word()) else {
        return Ok(None);
    };
    let mut rest = false;
    let mut all = Vec::new();
    for p in params {
        let (word, played) = match p.list() {
            Some([_, w]) if p.head() == Some("quote") => (w.word(), false),
            _ => (p.word(), true),
        };
        let Some(word) = word else {
            return p.fault(format!("{p} is not an operand's name"));
        };
        if rest {
            return p.fault("nothing can follow the operand that takes the rest");
        }
        // (`...'lines` and `'...lines` both read: the rest, unplayed.)
        let (word, played) = match word.strip_prefix("...") {
            Some(w) => {
                rest = true;
                (w, played)
            }
            None => (word, played),
        };
        all.push(Param {
            name: word.into(),
            played,
        });
    }
    Ok(Some(Value::Op(Rc::new(Op {
        params: all,
        rest,
        here: place.into(),
        body: body.to_vec(),
        names: here.names.clone(),
    }))))
}

/// `(played x place)`: x played there now, as an expression to be cut up
/// and written: each piece of it is that one performance.
fn played_once(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [what, there] = operands(call, x, "(played expression place)")?;
    let there = place(ev, there, here)?;
    let (mut m, said) = match ev.eval(what, here)? {
        Value::Code(n) => (ev.music(&n, &there)?, n),
        Value::Music(m) => (m, what.clone()),
        other => return what.fault(format!("{what} is {}, not music", other.kind())),
    };
    // (Told by the call that cuts it, once, and not by every piece.)
    let told = std::mem::take(&mut Rc::make_mut(&mut m).told);
    if let Some(aside) = ev.aside.last_mut() {
        aside.extend(told);
    }
    Ok(standing(call, m, &said))
}

/// Music played already as an expression, reading as `said`.
fn standing(call: &Node, m: Rc<Music>, said: &Node) -> Value {
    Value::Code(call.saying(Form::Played(m, said.to_string().into())))
}

/// `(handed how what)`: `what` given as the last operand to `how`, a call
/// that waits for one: `(again 1/32)`, `backwards`, or a `vau`.
fn handed(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [how, what] = operands(call, x, "(handed how what)")?;
    let (Value::Code(f), Value::Code(m)) = (ev.eval(how, here)?, ev.eval(what, here)?) else {
        return call.fault("(handed 'how 'what)");
    };
    Ok(Value::Code(given_last(&f, m)))
}

/// `what` as the last operand of the call `how` is waiting to be.
pub(super) fn given_last(how: &Node, what: Node) -> Node {
    let mut all = match how.list() {
        Some(l) if how.head().is_some_and(|h| h != "vau") => l.to_vec(),
        _ => vec![how.clone()],
    };
    all.push(what);
    how.saying(Form::List(all.into()))
}

/// `(phrase name music...)`: played anew wherever its name is said.
fn phrase(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([name], body) = leading(call, x, "(phrase name music...)")?;
    let (Some(name), false) = (name.word(), body.is_empty()) else {
        return call.fault("(phrase name music...)");
    };
    ev.fresh(call, name)?;
    let node = match body {
        [only] => only.clone(),
        _ => {
            let mut all = vec![call.saying(Form::Word("seq".into()))];
            all.extend(body.iter().cloned());
            call.saying(Form::List(all.into()))
        }
    };
    let v = Value::Phrase(Rc::new((node, here.names.clone())));
    ev.define(name, v, here);
    Ok(Value::Nothing)
}

/// `(let name value)`, in the operator it stands in.
fn bind(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [name, v] = operands(call, x, "(let name value)")?;
    let Some(name) = name.word() else {
        return name.fault(format!("{name} is not a name"));
    };
    ev.fresh(call, name)?;
    let v = ev.eval(v, here)?;
    // (An operator holds the names it is kept among.)
    match v {
        Value::Op(_) => ev.define(name, v, here),
        v => here.names.set(name.into(), v),
    }
    Ok(Value::Nothing)
}

fn place(ev: &mut Eval, node: &Node, here: &Here) -> R<Here> {
    match ev.eval(node, here)? {
        Value::Here(h) => Ok(h),
        other => node.fault(format!("{node} should be a place and is {}", other.kind())),
    }
}

/// `(eval expression place)`: play it, there.
fn eval(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [what, there] = operands(call, x, "(eval expression place)")?;
    let there = place(ev, there, here)?;
    let v = ev.eval(what, here)?;
    played(ev, v, &there)
}

fn played(ev: &mut Eval, v: Value, there: &Here) -> R<Value> {
    match v {
        Value::Code(node) => ev.eval(&node, there),
        Value::List(l) => {
            let mut out = Vec::new();
            for v in l.iter() {
                out.push(played(ev, v.clone(), there)?);
            }
            Ok(Value::List(Rc::new(out)))
        }
        // (Already played: there is nothing left to decide.)
        done => Ok(done),
    }
}

/// `'(seq a ,b ,@more)`: the expression, `,x` in it filled in with what x
/// comes to, `,@x` with all of a list's.
fn quote(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    match x {
        [n] => Ok(Value::Code(filled(ev, n, here)?)),
        _ => call.fault("' takes one expression"),
    }
}

fn filled(ev: &mut Eval, n: &Node, here: &Here) -> R<Node> {
    let Some(items) = n.list() else {
        return Ok(n.clone());
    };
    if let ("unquote", [_, x]) = (n.head().unwrap_or(""), items) {
        let v = ev.eval(x, here)?;
        return written(x, v);
    }
    if n.head() == Some("players") {
        super::chairs::seat_named(ev, items);
    }
    let mut out = Vec::new();
    for i in items {
        if let ("splice", Some([_, x])) = (i.head().unwrap_or(""), i.list()) {
            match ev.eval(x, here)? {
                Value::List(l) => {
                    for v in l.iter() {
                        out.push(written(x, v.clone())?);
                    }
                }
                // (What a written list has after its own word: with none there,
                // its first item would be lost and nobody told.)
                Value::Code(c)
                    if (c.list().and_then(<[Node]>::first)).is_some_and(|n| n.list().is_some()) =>
                {
                    return x.fault("a spliced list begins with a word: (lines ..)");
                }
                Value::Code(c) if c.list().is_some() => {
                    out.extend(c.list().unwrap_or_default().iter().skip(1).cloned());
                }
                other => return x.fault(format!("{x} is {}, not a list", other.kind())),
            }
        } else {
            out.push(filled(ev, i, here)?);
        }
    }
    Ok(n.saying(Form::List(out.into())))
}

/// A value as it would be written.
fn written(at: &Node, v: Value) -> R<Node> {
    let form = match v {
        Value::Code(n) => return Ok(n),
        Value::Num(q) => Form::Num(q, chance::spelt(q).into()),
        Value::Text(t) => Form::Text(t),
        Value::Player(p) => Form::Word(p),
        Value::Way(w) => return Ok(w.written(at)),
        other => {
            return at.fault(format!("{} cannot be written down", other.kind()));
        }
    };
    Ok(at.saying(form))
}

/// `(step code place)`: what an operator has just written, played there,
/// and the page told.
fn step(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [code, there] = operands(call, x, "(step code place)")?;
    let there = place(ev, there, here)?;
    let Value::Code(code) = ev.eval(code, here)? else {
        return code.fault("a step is to an expression");
    };
    ev.said.push(code.clone());
    let v = ev.eval(&code, &there);
    ev.said.pop();
    match v? {
        Value::Music(mut m) => {
            let said = ev.said.last().map_or_else(String::new, Node::to_string);
            let told = ev.wrote(&said, &code.to_string(), Q::ZERO, m.len.0, &there);
            Rc::make_mut(&mut m).told.splice(0..0, told);
            Ok(Value::Music(m))
        }
        v => Ok(v),
    }
}

/// `(become code)`: next time round, that stands where this call stood.
fn becomes(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [code] = operands(call, x, "(become code)")?;
    match ev.eval(code, here)? {
        Value::Code(n) => {
            if let Some(said) = ev.calls.last() {
                ev.became.push((said.clone(), n));
            }
            Ok(Value::Nothing)
        }
        other => code.fault(format!("a loop cannot become {}", other.kind())),
    }
}

/// `(each k 4 '(far ,k))`: that written with k at 1, 2, 3, 4: a list.
fn drafted(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [name, n, what] = operands(call, x, "(each name count code)")?;
    let Some(name) = name.word() else {
        return name.fault(format!("{name} is not a name"));
    };
    let mut out = Vec::new();
    for k in 1..=times(ev, n, here)? {
        let names = Names::under(&here.names);
        names.set(name.into(), Value::Num(Q::bars(k)));
        let there = Here {
            names,
            world: here.world.clone(),
        };
        out.push(ev.eval(what, &there)?);
    }
    Ok(Value::List(Rc::new(out)))
}

/// `(join 'drowned 'signal)`: `drowned-signal`; of texts, `(join "x-" "xx")`,
/// one after another: `"x-xx"`.
fn join(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let (mut words, mut texts) = (Vec::new(), String::new());
    for n in x {
        match ev.eval(n, here)? {
            Value::Code(c) if texts.is_empty() => words.push(c.to_string()),
            Value::Text(t) if words.is_empty() => texts.push_str(&t),
            Value::Code(_) | Value::Text(_) => {
                return n.fault("words are joined to words, and texts to texts");
            }
            other => return n.fault(format!("{n} is {}, not a word", other.kind())),
        }
    }
    if words.is_empty() && !x.is_empty() {
        return Ok(Value::Text(texts.into()));
    }
    Ok(Value::Code(call.saying(Form::Word(words.join("-").into()))))
}

// ---- Chance ------------------------------------------------------------

fn number(q: Q) -> Value {
    Value::Num(q)
}

/// `(between 3 7)`: a whole number, either end among them.
fn between(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [a, b] = operands(call, x, "(between least most)")?;
    let (a, b) = (ev.whole(a, here)?, ev.whole(b, here)?);
    // (Wide enough for any two whole numbers.)
    let n = (i128::from(b) - i128::from(a) + 1).max(1);
    let k = ((ev.draw(call) * n as f64) as i128).clamp(0, n - 1);
    Ok(number(Q::bars(
        i64::try_from(i128::from(a) + k).unwrap_or(a),
    )))
}

/// `(pick a b c)`: one of them; only that one is looked at.
fn pick(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let k = (ev.draw(call) * x.len() as f64) as usize;
    match x.get(k) {
        Some(n) => ev.eval(n, here),
        None => call.fault("a pick of nothing"),
    }
}

/// `(drawn-by dialect (a-band))`: what is drawn in there is drawn by itself, and
/// otherwise for each key: styles that share a line do not share what it draws.
fn drawn_by(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [key, what] = operands(call, x, "(drawn-by key what)")?;
    let Value::Code(key) = ev.eval(key, here)? else {
        return call.fault("(drawn-by key what): a key is a word");
    };
    ev.apart(&key.to_string(), |ev| ev.eval(what, here))
}

/// `(hire 'cello 'horn)`: one of them who is not in the band yet (any, if
/// all are).
fn hire(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let mut free = Vec::new();
    for n in x {
        let who = ev.eval(n, here)?;
        let name = match &who {
            Value::Code(n) => n.to_string(),
            _ => return n.fault("only a player can be hired"),
        };
        free.push((name, who));
    }
    if free.iter().any(|f| !ev.hired.contains(&f.0)) {
        free.retain(|f| !ev.hired.contains(&f.0));
    }
    let k = (ev.draw(call) * free.len() as f64) as usize;
    if k >= free.len() {
        return call.fault("nobody to hire");
    }
    let (name, who) = free.swap_remove(k);
    ev.hired.push(name);
    Ok(who)
}

/// `(euclid 5 16 2)`: 5 strokes over 16 steps as evenly as they go, turned
/// by 2, as a pattern.
fn euclid(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let (k, n, turn) = match x {
        [k, n] => (ev.whole(k, here)?, ev.whole(n, here)?, 0),
        [k, n, t] => (ev.whole(k, here)?, ev.whole(n, here)?, ev.whole(t, here)?),
        _ => return call.fault("(euclid strokes steps turn)"),
    };
    Ok(Value::Text(chance::euclid(k, n, turn).into()))
}

/// `(cells 110 16 4 5)`: four bars of rule 110 on sixteen steps, begun from
/// the bits of 5.
fn cells(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let mut n = Vec::new();
    for x in x {
        n.push(ev.whole(x, here)?.max(0));
    }
    let [rule, steps, rows, start] = n[..] else {
        return call.fault("(cells rule steps rows start)");
    };
    let rule = u8::try_from(rule).unwrap_or(110);
    let text = chance::cells(rule, steps as usize, rows as usize, start as u64);
    Ok(Value::Text(text.into()))
}

/// `(title (cold night) (water signal))`: a name of one of each, and no name
/// again until every pair has been one.
fn title(ev: &mut Eval, call: &Node, x: &[Node], _: &Here) -> R<Value> {
    let [Some(first), Some(second)] = [x.first(), x.get(1)].map(|l| l.and_then(Node::list)) else {
        return call.fault("(title (words...) (words...))");
    };
    let all = (first.len() * second.len()) as u64;
    if all == 0 {
        return call.fault("a title of no words");
    }
    let coprime = |k: u64| {
        let (mut a, mut b) = (k, all);
        while b > 0 {
            (a, b) = (b, a % b);
        }
        a == 1
    };
    let golden = (all as f64 / std::f64::consts::GOLDEN_RATIO) as u64;
    let step = (golden.max(1)..=all).find(|k| coprime(*k)).unwrap_or(1);
    let from = seed::from_text(&call.to_string()) % all;
    let k = ((from + ev.number % all * step) % all) as usize;
    match (first.get(k % first.len()), second.get(k / first.len())) {
        (Some(a), Some(b)) => Ok(Value::Code(
            call.saying(Form::Word(format!("{a}-{b}").into())),
        )),
        _ => call.fault("a title of no words"),
    }
}

/// How many ways a line has of being said in one song.
const WAYS: usize = 3;

/// `(unfold 88 4 8 (0.2 lead way way...) ...)`: about so many bars of
/// sections, short and long ones of these lengths, over those lines, each
/// with the heat it comes in at and the ways it can be said, of which a song
/// takes three (the first always among them, in what a song is known by). A first line
/// `(walk (shift flip)...)` gives the song switch-ups: each section is the
/// one before moved by one of them, and the last is home again. A line `(over way)` says
/// what chords all of them stand on: without it nothing that is played settles on any.
fn unfold(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([bars, short, long], lines) = leading(call, x, "(unfold bars short long lines...)")?;
    let (over, lines): (Vec<&Node>, Vec<&Node>) =
        lines.iter().partition(|l| l.head() == Some("over"));
    let over = match over.as_slice() {
        [] => None,
        [l] if l.list().is_some_and(|l| l.len() == 2) => {
            (filled(ev, l, here)?.list()).and_then(|l| Some(l.get(1)?.to_string()))
        }
        [l, ..] => return l.fault("scenes stand on one thing: (over chords)"),
    };
    let lines = lines.as_slice();
    let mut gens = Vec::new();
    let lines = match lines.split_first() {
        Some((w, rest)) if w.head() == Some("walk") => {
            let w = filled(ev, w, here)?;
            for g in w.list().unwrap_or_default().iter().skip(1) {
                let Some([t, f]) = g.list() else {
                    return g.fault("a switch-up is (shift flip)");
                };
                let (t, f) = (ev.whole(t, here)?, ev.whole(f, here)?);
                gens.push(super::walk::Turn::new(t, f != 0));
            }
            rest
        }
        _ => lines,
    };
    // (`(bridge (way other-way) ...)`: what is said there in place of what.)
    let mut instead: Vec<(String, String)> = Vec::new();
    let lines = match lines.split_first() {
        Some((b, rest)) if b.head() == Some("bridge") => {
            for p in b.list().unwrap_or_default().iter().skip(1) {
                let Some([a, b]) = p.list() else {
                    return p.fault("(name other-name)");
                };
                instead.push((a.to_string(), b.to_string()));
            }
            rest
        }
        _ => lines,
    };
    let bars = ev.whole(bars, here)?.clamp(8, 1_000);
    let (short, long) = (ev.whole(short, here)?.max(1), ev.whole(long, here)?.max(1));
    if short.max(long) > super::play::LONGEST {
        return call.fault("a section has from 1 bar to the longest song's");
    }
    let mut voices = Vec::new();
    for l in lines {
        let Some([from, name, ways @ ..]) = l.list() else {
            return l.fault("a line is (heat player ways...)");
        };
        let from = ev.num(from, here)?.to_f64();
        let mut said = Vec::new();
        for w in ways {
            said.push(filled(ev, w, here)?.to_string());
        }
        // (A song has its own few of them, and others the next song has not.
        // What makes a line what it is comes first, in the drums, the low
        // end and the tune, and stays.)
        let keeps = usize::from(super::unfold::has_a_name_to_keep(&name.to_string()));
        while said.len() > WAYS {
            let draw = ev.draw_as(&name.to_string());
            let k = keeps + (draw * (said.len() - keeps) as f64) as usize;
            said.remove(k.min(said.len() - 1));
        }
        voices.push(super::unfold::Voice {
            from,
            name: name.to_string(),
            ways: said,
        });
    }
    // (The form is not drawn again because a line of it is rewritten.)
    let turn = ev.draw_as("unfold");
    let seed = ev.song.seed;
    let mut out = Vec::new();
    let over = over.as_deref();
    let form = super::unfold::unfold(
        bars,
        (short, long),
        &voices,
        turn,
        seed,
        &gens,
        (over, &instead),
    );
    for s in form.or_else(|e| call.fault(e))? {
        for n in super::read::read(&call.at.file, &s)? {
            out.push(Value::Code(n));
        }
    }
    Ok(Value::List(Rc::new(out)))
}

/// Where a beat's snare falls: `'back` on two and four, `'half` on three.
fn feel(ev: &mut Eval, n: &Node, here: &Here) -> R<super::beats::Feel> {
    match ev.eval(n, here)? {
        Value::Code(c) if c.word() == Some("back") => Ok(super::beats::Feel::Back),
        Value::Code(c) if c.word() == Some("half") => Ok(super::beats::Feel::Half),
        _ => n.fault("a beat is 'back or 'half"),
    }
}

/// `(progress)`: eight bars of chords of this song's own, written down;
/// `(progress slow open)` long ones from home, open fifths.
fn progress(ev: &mut Eval, call: &Node, x: &[Node], _: &Here) -> R<Value> {
    let (mut slow, mut kind, mut rich) = (false, "", false);
    for w in x {
        match w.word() {
            Some("slow") => slow = true,
            Some("open") => kind = " open",
            Some("rich") => rich = true,
            // (Another loop than the first: only its draws are its own.)
            Some("other") => {}
            _ => return w.fault("chords are slow, open, rich or other"),
        }
    }
    let loop_ = super::tunes::progress(slow, &mut || ev.draw(call));
    // (Some songs have a seventh on every chord, some on every other one.)
    let every = match ev.draw_as("sevenths") {
        d if !rich || d < 0.45 => 0,
        d if d < 0.72 => 1,
        _ => 2,
    };
    let chords: Vec<String> = (loop_.into_iter().enumerate())
        .map(|(i, (d, n))| {
            let seventh = every > 0 && (i + 1) % every == 0;
            format!("({d} {n}{kind}{})", if seventh { " seven" } else { "" })
        })
        .collect();
    let text = format!("(chords {})", chords.join(" "));
    match super::read::read(&call.at.file, &text)?.into_iter().next() {
        Some(n) => Ok(Value::Code(n)),
        None => call.fault("no chords"),
    }
}

/// `(invent '(chords ...))`: a tune over those chords, written down: a cell
/// of two bars, said, said again on the next chords, broken off, and
/// brought home.
fn invent(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let beat = match x.get(2) {
        Some(b) => match ev.eval(b, here)? {
            Value::Text(t) => Some(t),
            _ => return b.fault("a rhythm is a text of strokes"),
        },
        None => None,
    };
    let (c, hand) = match x {
        [c] => (c, super::tunes::Hand::Plain),
        [c, how] | [c, how, _] => (
            c,
            match ev.eval(how, here)? {
                Value::Code(w) if w.word() == Some("quick") => super::tunes::Hand::Quick,
                Value::Code(w) if w.word() == Some("broad") => super::tunes::Hand::Broad,
                Value::Code(w) if w.word() == Some("plain") => super::tunes::Hand::Plain,
                _ => return how.fault("a tune is 'plain, 'quick or 'broad"),
            },
        ),
        _ => {
            return call
                .fault("(invent chords), (invent chords 'quick) or (invent chords 'quick rhythm)");
        }
    };
    let Value::Code(c) = ev.eval(c, here)? else {
        return c.fault("a tune is invented over written chords");
    };
    let mut roots = Vec::new();
    for ch in c.list().unwrap_or_default().iter().skip(1) {
        let Some([d, n, ..]) = ch.list() else {
            return ch.fault("a chord is (degree bars)");
        };
        let bars = ev.num(n, here)?.floor().max(1);
        ev.making(ch, bars.unsigned_abs())?;
        for _ in 0..bars {
            roots.push(ev.whole(d, here)?);
        }
    }
    let text = super::tunes::invent(&roots, hand, beat.as_deref(), &mut || ev.draw(call));
    let node = super::read::read(&call.at.file, &text)?;
    match node.into_iter().next() {
        Some(n) => Ok(Value::Code(n)),
        None => call.fault("no tune"),
    }
}

/// `there` with the settings `x` made (each `(name value)`, its value
/// worked out `here`).
pub fn settled(ev: &mut Eval, x: &[Node], here: &Here, there: &Here) -> R<Here> {
    let mut out = there.clone();
    for s in x {
        let Some([name, v]) = s.list() else {
            return s.fault("a setting is (name value)");
        };
        let name_ = name.word().unwrap_or("");
        out = match name_ {
            "key" => {
                let word = v.word().and_then(tonic);
                let key = match word {
                    Some(k) => k,
                    None => ev.whole(v, here)? as i32,
                };
                changed(&out, |w| w.key = key.rem_euclid(12))
            }
            "mode" => {
                let Some(mode) = v.word().and_then(mode) else {
                    return v.fault(format!("no mode `{v}`"));
                };
                changed(&out, |w| w.mode = mode)
            }
            "octave" => {
                let n = ev.whole(v, here)?;
                changed(&out, |w| w.octave = n)
            }
            "pass" => {
                let n = ev.whole(v, here)?;
                changed(&out, |w| w.pass = n)
            }
            "shift" => {
                let n = ev.whole(v, here)?;
                changed(&out, |w| w.shift = n)
            }
            "flip" => {
                let n = ev.whole(v, here)?;
                changed(&out, |w| w.flip = n != 0)
            }
            "bars" => {
                let n = ev.num(v, here)?;
                changed(&out, |w| w.bars = n)
            }
            "now" => {
                let n = ev.num(v, here)?;
                changed(&out, |w| w.now = n)
            }
            "heat" | "loud" | "room" | "echo" | "dark" | "loose" | "varied" | "moving" => {
                let n = ev.num(v, here)?.to_f64();
                changed(&out, |w| match name_ {
                    "heat" => w.heat = n.clamp(0.0, 1.0),
                    "loud" => w.loud = n,
                    "room" => w.room = n,
                    "echo" => w.echo = n,
                    "loose" => w.loose = n.clamp(0.0, 1.0),
                    "varied" => w.varied = n.clamp(0.0, 1.0),
                    "moving" => w.moving = n.clamp(0.0, 1.0),
                    _ => w.dark = n,
                })
            }
            _ => {
                return name.fault(format!(
                    "no setting `{name}`; there are {}",
                    SETTINGS.join(", ")
                ));
            }
        };
    }
    Ok(out)
}

/// `(under place (heat 1) (room 6))`: that place, its world changed.
fn under(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([there], settings) = leading(call, x, "(under place (setting value)...)")?;
    let there = place(ev, there, here)?;
    Ok(Value::Here(settled(ev, settings, here, &there)?))
}

/// `(with (heat 1) (key e) music)`: played here, the world changed.
fn with(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let Some((what, settings)) = x.split_last() else {
        return call.fault("(with (setting value)... music)");
    };
    let there = settled(ev, settings, here, here)?;
    ev.eval(what, &there)
}

/// `(the heat place)`: one of a place's settings, as a number.
fn the(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [name, there] = operands(call, x, "(the setting place)")?;
    let there_ = place(ev, there, here)?;
    let w = there_.world.clone();
    let fine = |v: f64| {
        Q::bars((v * 10_000.0).round() as i64)
            .over(Q::bars(10_000))
            .blame(call)
    };
    Ok(Value::Num(match name.word() {
        Some("key") => Q::bars(i64::from(w.key)),
        Some("octave") => Q::bars(w.octave),
        Some("pass") => Q::bars(w.pass),
        Some("along") => fine(w.along)?,
        Some("shift") => Q::bars(w.shift),
        Some("flip") => Q::bars(i64::from(w.flip)),
        Some("bars") => w.bars,
        Some("now") => w.now,
        // (Beats a minute: what tells a rhythm from a pitch.)
        Some("bpm") => Q::bars(i64::from(ev.song.bpm)),
        Some("swing") => Q::bars((100.0 * w.swing.unwrap_or(ev.song.swing)).round() as i64)
            .over(Q::bars(100))
            .blame(call)?,
        // (How much of a bar this song keeps of four beats.)
        Some("meter") => ev.song.meter,
        Some("round") => Q::bars(w.round),
        Some("role") => return Ok(word(call, &w.role)),
        // (Who is being given this; a page's own word where nobody is.)
        Some("who") => return Ok(word(call, w.who.as_deref().unwrap_or("nobody"))),
        Some("next") => return Ok(word(call, &w.next)),
        Some("chord") => Q::bars(root(&there_, w.now)),
        Some("heat") => fine(w.heat)?,
        Some("loud") => fine(w.loud)?,
        Some("room") => fine(w.room)?,
        Some("echo") => fine(w.echo)?,
        Some("dark") => fine(w.dark)?,
        Some("loose") => fine(w.loose)?,
        Some("varied") => fine(w.varied)?,
        Some("moving") => fine(w.moving)?,
        _ => return name.fault(format!("no setting `{name}` to read")),
    }))
}

/// A word nobody has played.
fn word(at: &Node, w: &str) -> Value {
    let w = if w.is_empty() { "nothing" } else { w };
    Value::Code(at.saying(Form::Word(w.into())))
}

/// `(their break)`: what another player plays here, in this section, whatever
/// is written there: nothing, if they are out.
fn their(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [who] = operands(call, x, "(their player)")?;
    let known = |w: &&str| ev.song.players.iter().any(|p| &*p.name == *w);
    let Some(name) = who.word().filter(known) else {
        return who.fault(format!("no such player {who}"));
    };
    let name: Rc<str> = name.into();
    let Some(section) = &mut ev.section else {
        return call.fault("nobody plays yet: this is said in a section");
    };
    let place = section.place.clone();
    if !section.heard.contains_key(&name) {
        if section.asked.contains(&name) {
            return call.fault(format!("{name} is waiting to hear what {name} does"));
        }
        section.asked.push(name.clone());
        let theirs = |l: &&Node| says(l, &name);
        let lines: Vec<Node> = section.lines.iter().filter(theirs).cloned().collect();
        let became = std::mem::take(&mut ev.became);
        let all = ev.together(&lines, &place);
        ev.became = became;
        let mut all = all?;
        all.events.retain(|e| e.part.as_ref() == Some(&name));
        for e in &mut all.events {
            (e.part, e.line, e.light) = (None, None, None);
        }
        all.told.clear();
        if let Some(section) = &mut ev.section {
            section.asked.pop();
            section.heard.insert(name.clone(), Rc::new(all));
        }
    }
    let Some(m) = ev.section.as_ref().and_then(|s| s.heard.get(&name)) else {
        return call.fault("nobody to listen to");
    };
    // (From where whoever listens is in the section.)
    let from = (here.world.now.minus(place.world.now)).blame(call)?;
    let long = here.world.bars;
    let known = (ev.section.iter().flat_map(|s| &s.windows))
        .find(|w| w.0 == name && w.1 == from && w.2 == long);
    if let Some(w) = known {
        return Ok(Value::Music(w.3.clone()));
    }
    let window = from.plus(long).and_then(|to| m.slice(from, to));
    let window = Rc::new(window.blame(call)?);
    if let Some(s) = &mut ev.section {
        s.windows.push((name, from, long, window.clone()));
    }
    Ok(Value::Music(window))
}

/// What a player last played: the `bars` that ended `ago` bars before here,
/// one after another, whichever sections they were in. A silence where they
/// were silent, or nobody had begun.
fn just_played(
    ev: &mut Eval,
    call: &Node,
    who: &Node,
    (bars, ago): (Q, Q),
    here: &Here,
) -> R<Music> {
    let known = |w: &&str| ev.song.players.iter().any(|p| &*p.name == *w);
    let Some(name) = who.word().filter(known) else {
        return who.fault(format!("no such player {who}"));
    };
    if bars < Q::BAR || bars > Q::bars(16) || bars.den() != 1 || ago < Q::ZERO {
        return call.fault("what was heard is one bar or more, sixteen at the most, and past");
    }
    let of = || -> Result<Music, crate::pattern::time::Refused> {
        let to = here.world.now.minus(ago)?;
        let from = to.minus(bars)?;
        let mut out = Music::rest(bars);
        let mut silent: Vec<(Q, Q)> = Vec::new();
        for s in ev.stretches.iter().filter(|s| s.from < to && s.to > from) {
            let (a, b) = (s.from.max(from), s.to.min(to));
            for line in &s.lines {
                // (Whoever is silent may have been so before these bars.)
                for e in &line.events {
                    let still = match &e.what {
                        What::Hush => true,
                        What::Out(who) => who.iter().any(|w| **w == *name),
                        _ => false,
                    };
                    let since = s.begun.plus(e.at)?;
                    let until = since.plus(e.len)?.min(b);
                    if still && since.max(a) < until {
                        silent.push((since.max(a).minus(from)?, until.minus(from)?));
                    }
                }
                let part = line.slice(a.minus(s.begun)?, b.minus(s.begun)?)?;
                let at = a.minus(from)?;
                for e in &part.events {
                    let there = at.plus(e.at)?;
                    if e.part.as_deref() == Some(name) {
                        out.events.push(Event {
                            at: there,
                            part: None,
                            line: None,
                            light: None,
                            ..e.clone()
                        });
                    }
                }
            }
        }
        out.events
            .retain(|e| !silent.iter().any(|(a, b)| *a <= e.at && e.at < *b));
        // (What ran into a silence was over there.)
        for e in &mut out.events {
            let end = e.at.plus(e.len)?;
            let first = silent
                .iter()
                .map(|s| s.0)
                .filter(|a| e.at < *a && *a < end)
                .min();
            if let Some(a) = first {
                e.len = a.minus(e.at)?;
            }
        }
        out.events.sort_by_key(|e| e.at);
        Ok(out)
    };
    let out = of().blame(call)?;
    ev.making(call, out.events.len() as u64)?;
    Ok(out)
}

/// The numbers after who is asked about: how many bars, and how long ago they
/// ended (now).
fn how_long(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<(Q, Q)> {
    match x {
        [bars] => Ok((ev.num(bars, here)?, Q::ZERO)),
        [bars, ago] => Ok((ev.num(bars, here)?, ev.num(ago, here)?)),
        _ => call.fault("(just-played player bars) or (just-played player bars ago)"),
    }
}

/// `(just-played lead 1)`: the last bar that player played, written down: a tune of
/// the degrees it had here, to a quarter of a beat; a note that is none of the
/// key's by its name; of several at once the highest. Music made from source
/// goes by; this makes source of it again.
fn heard(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([who], long) = leading(call, x, "(just-played player bars)")?;
    let long = how_long(ev, call, long, here)?;
    let m = just_played(ev, call, who, long, here)?;
    let plain = changed(here, |w| (w.shift, w.flip) = (0, false));
    let made = |form| call.saying(form);
    let word = |w: &str| made(Form::Word(w.into()));
    let beats = |sixteenths: i64| -> R<Node> {
        let q = Q::bars(sixteenths).over(Q::bars(4));
        let q = q.blame(call)?;
        Ok(made(Form::Num(q, chance::spelt(q).into())))
    };
    // (By the sixteenth it is nearest: its highest note there, and how long.)
    let mut steps: std::collections::BTreeMap<i64, (f32, i64)> = Default::default();
    for e in &m.events {
        let What::Note { pitch, .. } = e.what else {
            continue;
        };
        let at = (e.at.to_f64() * 16.0).round() as i64;
        let long = ((e.len.to_f64() * 16.0).round() as i64).max(1);
        let one = steps.entry(at).or_insert((pitch, long));
        if pitch > one.0 {
            *one = (pitch, long);
        }
    }
    let said = |pitch: f32| -> Node {
        let p = pitch.round() as i64;
        match (-20..=30).find(|d| plain.world.degree(*d) == Some(p)) {
            Some(d) => made(Form::Num(Q::bars(d), d.to_string().into())),
            None => word(&super::ground::name(p as i32)),
        }
    };
    let mut bars = Vec::new();
    for bar in 0..long.0.floor() {
        let (from, to) = (16 * bar, 16 * (bar + 1));
        let own: Vec<(i64, (f32, i64))> = steps.range(from..to).map(|(a, n)| (*a, *n)).collect();
        let mut notes = vec![word("tune")];
        let mut at = from;
        for (k, (begins, (pitch, long))) in own.iter().enumerate() {
            if *begins > at {
                notes.push(made(Form::List([word("-"), beats(begins - at)?].into())));
            }
            let next = own.get(k + 1).map_or(to, |n| n.0);
            let ends = (begins + long).min(next);
            notes.push(made(Form::List(
                [said(*pitch), beats(ends - begins)?].into(),
            )));
            at = ends;
        }
        if at < to {
            notes.push(made(Form::List([word("-"), beats(to - at)?].into())));
        }
        bars.push(made(Form::List(notes.into())));
    }
    if let [one] = &bars[..] {
        return Ok(Value::Code(one.clone()));
    }
    let all = std::iter::once(word("seq")).chain(bars);
    Ok(Value::Code(made(Form::List(all.collect()))))
}

/// `(just-struck break snare 1)`: when that drum was struck in that player's
/// last bar, live or on a tape however it was cut, as steps.
fn heard_strokes(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([who, which], long) = leading(call, x, "(just-struck player drum bars)")?;
    let mut drums = Vec::new();
    for w in which.list().unwrap_or(std::slice::from_ref(which)) {
        match w.word().and_then(drum_named) {
            Some(d) => drums.push(d),
            None => return w.fault(format!("no drum `{w}`")),
        }
    }
    let long = how_long(ev, call, long, here)?;
    let m = just_played(ev, call, who, long, here)?;
    let text = tape::struck(&drums, &m).blame(call)?;
    Ok(Value::Text(text.into()))
}

/// `(playing kick)`: 1 if that player has a line in this section, else 0.
/// Nobody is listened to for it, so whoever they listen to can ask.
fn playing(ev: &mut Eval, call: &Node, x: &[Node], _: &Here) -> R<Value> {
    let [who] = operands(call, x, "(playing player)")?;
    let Some(name) = who.word() else {
        return who.fault("a player is a name");
    };
    let players = &ev.song.players;
    let lines = ev.section.as_ref().map_or(&[][..], |s| &s.lines);
    let has = lines.iter().any(|l| has_line(l, name, players));
    Ok(Value::Num(Q::bars(i64::from(has))))
}

/// Whether `l` is a line of `who`'s, or holds one; what is inside another
/// player's line is not a line.
fn has_line(l: &Node, who: &str, players: &[super::play::Player]) -> bool {
    match l.head() {
        Some(h) if h == who => true,
        Some(h) if players.iter().any(|p| &*p.name == h) => false,
        _ => (l.list()).is_some_and(|x| x.iter().any(|y| has_line(y, who, players))),
    }
}

/// Whether this line of a scene is needed to tell what `who` play there: not if it is
/// other players' and gives them nothing. (Whoever sits at a kit trades half bars
/// with everybody else who does.)
fn is_wanted(l: &Node, who: &[Rc<str>], players: &[super::play::Player]) -> bool {
    let kit = |p: &&super::play::Player| p.sits_at_a_kit();
    let drums = (players.iter().filter(kit)).any(|p| who.contains(&p.name));
    let theirs = |p: &super::play::Player| who.contains(&p.name) || drums && p.sits_at_a_kit();
    (players.iter()).any(|p| theirs(p) && says(l, &p.name))
        || !(players.iter()).any(|p| has_line(l, &p.name, players))
}

/// Whether a line gives anything to `who`.
fn says(n: &Node, who: &str) -> bool {
    n.head() == Some(who) || n.list().is_some_and(|l| l.iter().any(|x| says(x, who)))
}

/// `(where "....x---" edit music)`: the edit done to each stretch the pattern
/// marks (`x` begins one, `-` goes on, `.` is none), round and round.
fn where_(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [pattern, how, what] = operands(call, x, "(where pattern edit music)")?;
    let Value::Text(t) = ev.eval(pattern, here)? else {
        return pattern.fault("a pattern is a text");
    };
    let steps: Vec<char> = t.chars().filter(|c| !matches!(c, '|' | ' ')).collect();
    if let Some(c) = steps.iter().find(|c| !matches!(c, 'x' | 'X' | '-' | '.')) {
        return pattern.fault(format!("this pattern has no `{c}`"));
    }
    if steps.is_empty() {
        return pattern.fault("an empty pattern");
    }
    // (An edit can be a name for one.)
    let how = match how.word().and_then(|w| here.names.get(w)) {
        Some(Value::Code(n)) => n,
        _ => how.clone(),
    };
    let m = ev.music(what, here)?;
    let n = m.len.0.times(16).blame(call)?.floor().max(0);
    ev.making(call, n.unsigned_abs())?;
    let at = |i: i64| steps.get(i as usize % steps.len()).copied().unwrap_or('.');
    let mut out = Music::default();
    let mut i = 0;
    while i < n {
        let marked = matches!(at(i), 'x' | 'X');
        let more = |k: &i64| at(*k) == '-' || (!marked && at(*k) == '.');
        let j = (i + 1..n).find(|k| !more(k)).unwrap_or(n);
        let to = if j == n { m.len.0 } else { Q::sixteenths(j) };
        let from = Q::sixteenths(i);
        let mut piece = m.through(from, to).blame(call)?;
        if marked {
            let there = changed(&later(call, here, from)?, |w| w.bars = piece.len.0);
            let Value::Code(p) = standing(call, Rc::new(piece), what) else {
                return Ok(Value::Nothing);
            };
            let done = given_last(&how, p);
            let whole = to.minus(from).blame(call)?;
            piece = (ev.music(&done, &there)?.lasting(whole))
                .and_then(|m| m.slice(Q::ZERO, whole))
                .blame(call)?;
        }
        out.then(&piece).blame(call)?;
        i = j;
    }
    if !matches!(pattern.form, Form::Text(_)) {
        let wrote = format!("(where \"{t}\" {how} {what})");
        let told = ev.wrote(&call.to_string(), &wrote, Q::ZERO, out.len.0, here);
        out.told.splice(0..0, told);
    }
    music(out)
}

pub fn truth(v: &Value) -> bool {
    match v {
        Value::Nothing => false,
        Value::Num(q) => *q != Q::ZERO,
        Value::List(l) => !l.is_empty(),
        _ => true,
    }
}

fn choose(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let (c, yes, no) = match x {
        [c, yes] => (c, yes, None),
        [c, yes, no] => (c, yes, Some(no)),
        _ => return call.fault("(if test this that)"),
    };
    if truth(&ev.eval(c, here)?) {
        ev.eval(yes, here)
    } else {
        no.map_or(Ok(Value::Nothing), |n| ev.eval(n, here))
    }
}

/// How many times, within reason.
fn times(ev: &mut Eval, n: &Node, here: &Here) -> R<i64> {
    let k = ev.whole(n, here)?;
    if (0..=1_000).contains(&k) {
        Ok(k)
    } else {
        n.fault(format!("{k} times is out of all reason"))
    }
}

/// `(for k 4 body)`: the body with k at 1, 2, 3, 4, end to end.
fn each(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([name, n], body) = leading(call, x, "(for name count body)")?;
    let Some(name) = name.word() else {
        return name.fault(format!("{name} is not a name"));
    };
    let mut all = Music::default();
    for k in 1..=times(ev, n, here)? {
        let names = Names::under(&here.names);
        names.set(name.into(), Value::Num(Q::bars(k)));
        let there = Here {
            names,
            world: here.world.clone(),
        };
        let m = ev.in_turn(body, &later(call, &there, all.len.0)?)?;
        all.then(&m).blame(call)?;
    }
    music(all)
}

fn book(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [name] = operands(call, x, "(use \"name\")")?;
    // (A name can be drawn: `(use (pick "worlds/metal" "worlds/witch"))`.)
    let book: Rc<str> = match ev.eval(name, here)? {
        Value::Text(t) => t,
        Value::Code(n) if n.word().is_some() => n.word().unwrap_or_default().into(),
        _ => return name.fault("a book's name is a text or a word"),
    };
    let Some(text) = (ev.books)(&book) else {
        return call.fault(format!("no book named {book}"));
    };
    ev.text(&book, &text, here)?;
    Ok(Value::Nothing)
}

// ---- Expressions, unplayed ---------------------------------------------

/// `(source x place)`: what x stands for as it was written, its name
/// followed to the phrase it names.
fn source(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [what, there] = operands(call, x, "(source expression place)")?;
    let there = place(ev, there, here)?;
    let Value::Code(mut node) = ev.eval(what, here)? else {
        return what.fault(format!("{what} has been played: it has no source left"));
    };
    let mut names = there.names;
    let mut far = 0;
    while let Some(Value::Phrase(p)) = node.word().and_then(|w| names.get(w)) {
        far += 1;
        if far > 64 {
            return what.fault(format!("`{node}` is only ever another name for itself"));
        }
        (node, names) = (p.0.clone(), p.1.clone());
    }
    Ok(Value::Code(node))
}

/// The same, every note of its tunes in a list with its beats: a note alone,
/// `5`, lasts one, and is `(5 1)`, as `(5 hard)` is `(5 1 hard)`.
pub fn written_out(n: &Node) -> Node {
    let Some(items) = n.list() else {
        return n.clone();
    };
    let list = |l: Vec<Node>| n.saying(Form::List(l.into()));
    if n.head() != Some("tune") {
        return list(items.iter().map(written_out).collect());
    }
    let note = |x: &Node| {
        let (what, more) = match x.list() {
            None => (x, &[][..]),
            Some([what, more @ ..]) => (what, more),
            Some([]) => return x.clone(),
        };
        // (Its beats come next, if it has them: a mark is a word or a bend.)
        let long = (more.first()).is_some_and(|b| b.word().is_none() && b.head() != Some("bend"));
        // (What is no note, a remark or a list spliced in, is let be.)
        let is_one = matches!(what.form, Form::Word(_) | Form::Num(..));
        if long || !is_one || matches!(x.head(), Some("splice" | "unquote" | "quote")) {
            return x.clone();
        }
        let beat = what.saying(Form::Num(Q::BAR, "1".into()));
        x.saying(Form::List(
            [what.clone(), beat]
                .into_iter()
                .chain(more.iter().cloned())
                .collect(),
        ))
    };
    let (head, notes) = items.split_at(1);
    list(head.iter().cloned().chain(notes.iter().map(note)).collect())
}

fn items(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Node> {
    let ([n], _) = leading(call, x, "this takes an expression")?;
    match ev.eval(n, here)? {
        Value::Code(c) if c.list().is_some() => Ok(c),
        other => n.fault(format!("{n} is {}, not a written list", other.kind())),
    }
}

/// A list's own word kept and its operands thinned: `(but-last (seq a b))`
/// is `(seq a)`.
fn part_of(
    ev: &mut Eval,
    call: &Node,
    x: &[Node],
    here: &Here,
    which: impl Fn(&[Node]) -> Option<&[Node]>,
) -> R<Value> {
    let c = items(ev, call, x, here)?;
    let Some((word, operands)) = c.list().and_then(<[Node]>::split_first) else {
        return call.fault("an empty list has no parts");
    };
    let kept = which(operands).unwrap_or_default();
    if kept.is_empty() {
        return call.fault(format!("that would leave nothing of {c}"));
    }
    let mut out = vec![word.clone()];
    out.extend(kept.iter().cloned());
    Ok(Value::Code(c.saying(Form::List(out.into()))))
}

/// `(nth list k)`: its k-th operand (round and round).
fn nth(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [l, k] = operands(call, x, "(nth list k)")?;
    let k = ev.whole(k, here)? - 1;
    // (One part is copied, never the list: books go through long ones by it.)
    let at = |many: usize| match many {
        0 => l.fault("an empty list has no parts"),
        _ => Ok(k.rem_euclid(many as i64) as usize),
    };
    let part = match ev.eval(l, here)? {
        Value::List(all) => all.get(at(all.len())?).cloned(),
        Value::Code(c) => {
            let parts = c.list().and_then(|l| l.get(1..)).unwrap_or_default();
            parts.get(at(parts.len())?).cloned().map(Value::Code)
        }
        other => return l.fault(format!("{l} is {}, not a list", other.kind())),
    };
    Ok(part.unwrap_or(Value::Nothing))
}

fn count(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [l] = operands(call, x, "(count list)")?;
    let n = match ev.eval(l, here)? {
        Value::List(l) => l.len(),
        Value::Code(c) => c.list().map_or(0, |l| l.len().saturating_sub(1)),
        other => return l.fault(format!("{l} is {}, not a list", other.kind())),
    };
    Ok(Value::Num(Q::bars(n as i64)))
}

/// `(override written lines)`: the list with its lines replaced by those
/// of `lines` that start with the same word, the others added; `(no word)`
/// takes a line out. An `at`, `last` or `every` is always added.
fn override_lines(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [base, lines] = operands(call, x, "(override written lines)")?;
    let c = items(ev, call, std::slice::from_ref(base), here)?;
    let Value::List(lines) = ev.eval(lines, here)? else {
        return lines.fault("these are not lines");
    };
    let mut out: Vec<Node> = c.list().unwrap_or_default().to_vec();
    for v in lines.iter() {
        let Value::Code(line) = v else {
            return call.fault("a line that has been played already");
        };
        let head = line.head().unwrap_or("");
        let same = |n: &Node, w: &str| n.head() == Some(w);
        if let ("no", Some([_, gone])) = (head, line.list()) {
            let w = gone.word().unwrap_or("");
            if !out.iter().any(|n| same(n, w)) {
                return gone.fault(format!("there is no `{w}` line to take out"));
            }
            out.retain(|n| !same(n, w));
        } else if let (false, Some(old)) = (
            matches!(head, "at" | "last" | "every"),
            out.iter_mut().skip(1).find(|n| same(n, head)),
        ) {
            *old = line.clone();
        } else {
            out.push(line.clone());
        }
    }
    Ok(Value::Code(c.saying(Form::List(out.into()))))
}

/// `(reword code (way other-way) (hook other-hook))`: what is written, each of
/// those words another wherever it stands (all at once: two can change
/// places). Of a list, each of its expressions.
fn reword(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([code], pairs) = leading(call, x, "(reword code (word other)...)")?;
    let mut to = Vec::new();
    for p in pairs {
        let Some([a, b]) = p.list() else {
            return p.fault("(word other)");
        };
        let (Some(a), Some(_)) = (a.word(), b.word()) else {
            return p.fault("a word is changed for a word");
        };
        to.push((a.to_owned(), b.form.clone()));
    }
    match ev.eval(code, here)? {
        Value::Code(n) => Ok(Value::Code(reworded(&n, &to))),
        Value::List(l) => {
            let each = |v: &Value| match v {
                Value::Code(n) => Value::Code(reworded(n, &to)),
                v => v.clone(),
            };
            Ok(Value::List(Rc::new(l.iter().map(each).collect())))
        }
        other => code.fault(format!("{code} is {}, not written code", other.kind())),
    }
}

fn reworded(n: &Node, to: &[(String, Form)]) -> Node {
    let form = match &n.form {
        Form::Word(w) => match to.iter().find(|t| t.0 == **w) {
            Some((_, other)) => other.clone(),
            None => return n.clone(),
        },
        Form::List(l) => Form::List(l.iter().map(|x| reworded(x, to)).collect()),
        _ => return n.clone(),
    };
    n.saying(form)
}

// ---- Numbers -----------------------------------------------------------

type Sum = Result<Q, crate::pattern::time::Refused>;
/// What two ways are together.
type Joined = fn(Rc<ways::Way>, Rc<ways::Way>) -> ways::Way;

fn fold(
    ev: &mut Eval,
    call: &Node,
    x: &[Node],
    here: &Here,
    how: impl Fn(Q, Q) -> Sum,
    of_ways: Option<Joined>,
) -> R<Value> {
    let Some((first, rest)) = x.split_first() else {
        return call.fault("of what?");
    };
    let mut all = ev.eval(first, here)?;
    if !matches!(all, Value::Way(_)) {
        all = Value::Num(number_of(first, all)?);
    }
    for n in rest {
        let b = ev.eval(n, here)?;
        all = match (&all, &b, of_ways) {
            (Value::Num(a), Value::Num(b), _) => Value::Num(how(*a, *b).blame(call)?),
            (_, _, Some(join)) => match (ways::Way::of(&all), ways::Way::of(&b)) {
                (Some(a), Some(b)) => Value::Way(Rc::new(join(Rc::new(a), Rc::new(b)))),
                _ => Value::Num(number_of(n, b)?),
            },
            _ => {
                number_of(first, all)?;
                Value::Num(number_of(n, b)?)
            }
        };
    }
    Ok(all)
}

pub(super) fn number_of(n: &Node, v: Value) -> R<Q> {
    match v {
        Value::Num(q) => Ok(q),
        other => n.fault(format!("{n} should be a number and is {}", other.kind())),
    }
}

fn test(
    ev: &mut Eval,
    call: &Node,
    x: &[Node],
    here: &Here,
    how: impl Fn(Q, Q) -> bool,
) -> R<Value> {
    let [a, b] = operands(call, x, "this compares two numbers")?;
    let yes = how(ev.num(a, here)?, ev.num(b, here)?);
    Ok(Value::Num(Q::bars(i64::from(yes))))
}

// ---- Notes -------------------------------------------------------------

/// A pitch class by name: `d`, `eb`, `f#`.
pub fn tonic(w: &str) -> Option<i32> {
    let mut letters = w.chars();
    let base = match letters.next()? {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    match letters.as_str() {
        "" => Some(base),
        "#" => Some(base + 1),
        "b" => Some(base - 1),
        _ => None,
    }
}

pub fn mode(w: &str) -> Option<Scale> {
    Some(match w {
        "minor" | "aeolian" => Scale::Aeolian,
        "major" => Scale::Major,
        "dorian" => Scale::Dorian,
        "phrygian" => Scale::Phrygian,
        "lydian" => Scale::Lydian,
        "locrian" => Scale::Locrian,
        "harmonic" => Scale::HarmonicMinor,
        "hijaz" => Scale::PhrygianDominant,
        "pentatonic" => Scale::Pentatonic,
        _ => return None,
    })
}

/// The pitches of one word of a tune: a note by name (`eb5`), a degree of
/// the key (`3`, `-1`), of the chord sounding at bar `at` (`^1` its root,
/// `^3` its third), several at once (`1+3+5`), or none (`-`).
fn pitches(node: &Node, here: &Here, at: Q) -> R<Vec<(f32, Pull)>> {
    let one = |w: &str| -> R<(f32, Pull)> {
        if let Some(k) = w.strip_prefix('^') {
            let Ok(k) = k.parse::<i64>() else {
                return node.fault(format!("`{w}` is not a note of a chord"));
            };
            // (The chord sounding is turned already: not again.)
            let plain = changed(here, |w| (w.shift, w.flip) = (0, false));
            if !matches!(k, 1 | 3 | 5 | 7 | 8) {
                return node.fault("a chord has ^1, ^3, ^5, ^7 and ^8");
            }
            // (About there: which note it is, is settled when it sounds.)
            let near = degree(node, &plain, root(here, at), k - 1)?;
            return Ok((near, Pull::Of(k)));
        }
        if let Ok(d) = w.parse::<i64>() {
            return Ok((degree(node, here, d, 0)?, Pull::Settles));
        }
        let named = || -> Option<i64> {
            let cut = w.find(|c: char| c.is_ascii_digit() || c == '-')?;
            let (name, octave) = w.split_at_checked(cut)?;
            let octave: i64 = octave.parse().ok()?;
            let at = octave.checked_add(1)?.checked_mul(12)?;
            i64::from(tonic(name)?).checked_add(at)
        };
        match named() {
            Some(p) => Ok((playable(node, p)?, Pull::Settles)),
            None => node.fault(format!("`{w}` is not a note")),
        }
    };
    match &node.form {
        Form::Num(q, _) if q.den() == 1 => {
            Ok(vec![(degree(node, here, q.num(), 0)?, Pull::Settles)])
        }
        Form::Word(w) if &**w == "-" => Ok(Vec::new()),
        Form::Word(w) => w.split('+').map(one).collect(),
        _ => node.fault(format!("{node} is not a note")),
    }
}

/// The degree of the key the chord sounding at bar `at` is built on: home,
/// where nobody said.
fn root(here: &Here, at: Q) -> i64 {
    let w = &here.world;
    let Some(chord) = w.ground.as_ref().and_then(|g| g.at(at)) else {
        return 1;
    };
    let steps = w.mode.steps().iter().zip(1..);
    let near = steps.min_by_key(|(s, _)| {
        let d = (chord.root - w.key - **s).rem_euclid(12);
        d.min(12 - d)
    });
    near.map_or(1, |x| x.1)
}

/// The pitch `up` degrees above degree `d` here.
fn degree(node: &Node, here: &Here, d: i64, up: i64) -> R<f32> {
    match d.checked_add(up).and_then(|d| here.world.degree(d)) {
        Some(p) => playable(node, p),
        None => node.fault(format!("degree {d} is no pitch: it is out of all reason")),
    }
}

/// A MIDI pitch, if it is one.
fn playable(node: &Node, p: i64) -> R<f32> {
    if (0..=127).contains(&p) {
        Ok(p as f32)
    } else {
        node.fault(format!("{p} is no pitch: notes go from c-1 to g9"))
    }
}

/// `(tune (5 2) (eb5 1 short) 3 (- 1))`: notes in turn, each so many beats
/// (1 where it does not say).
fn tune(ev: &mut Eval, _: &Node, x: &[Node], here: &Here) -> R<Value> {
    let mut out = Music::default();
    for n in x {
        let (what, more) = match n.list() {
            Some([what, more @ ..]) => (what, more),
            _ => (n, &[][..]),
        };
        let (beats, marks) = match more.split_first() {
            Some((b, rest)) if b.word().is_none() && b.head() != Some("bend") => {
                (ev.num(b, here)?, rest)
            }
            _ => (Q::bars(1), more),
        };
        let len = bars(n, beats)?;
        if len <= Q::ZERO {
            return n.fault("a note that lasts no time");
        }
        let (mut short, mut joined, mut accent, mut vel, mut bend) =
            (false, false, false, 0.8, 0.0);
        let mut own = Vec::new();
        for m in marks {
            match (m.word(), m.list()) {
                (Some("short"), _) => short = true,
                (Some("joined"), _) => joined = true,
                (Some("hard"), _) => (accent, vel) = (true, 1.0),
                (Some("soft"), _) => vel = 0.55,
                (_, Some([b, by])) if b.word() == Some("bend") => {
                    let far = ev.num(by, here)?.to_f64();
                    super::play::within(by, far, (-24.0, 24.0), "a note is bent by", "half steps")?;
                    bend = far as f32;
                }
                _ => match super::turned::mark(ev, m, len, here)? {
                    Some(mark) => own.push(mark),
                    None => return m.fault(format!("a note is not `{m}`")),
                },
            }
        }
        let at = (here.world.now.plus(out.len.0)).blame(n)?;
        let own = (!own.is_empty()).then(|| Rc::new(own));
        for (pitch, pull) in pitches(what, here, at)? {
            out.events.push(Event {
                at: out.len.0,
                len,
                part: None,
                what: What::Note {
                    pitch,
                    vel: here.world.vel(vel),
                    joined,
                    short,
                    accent,
                    bend,
                    air: here.world.air(),
                    marks: own.clone(),
                },
                by: n.at.clone(),
                light: ev.light(n, here),
                line: None,
                pull,
            });
        }
        out.len = Length(out.len.0.plus(len).blame(n)?);
    }
    music(out)
}

/// `(chords (1 2) (6 1) (5 1 major))`: triads on degrees of the key, each
/// so many bars. `dark` is the key's own but where that is major, and not on
/// the fifth degree: there it is a bare fifth.
fn chords(ev: &mut Eval, _: &Node, x: &[Node], here: &Here) -> R<Value> {
    let mut out = Music::default();
    for n in x {
        let Some([degree, len, more @ ..]) = n.list() else {
            return n.fault("a chord is (degree bars)");
        };
        let (d, len) = (ev.whole(degree, here)?, ev.num(len, here)?);
        let up = |k: i64| self::degree(n, here, d, k);
        let root = up(0)?;
        let mut all = vec![root, up(2)?, up(4)?];
        let above = |k: i64| playable(n, root as i64 + k);
        for m in more {
            match m.word() {
                Some("major") => all = vec![root, above(4)?, above(7)?],
                Some("minor") => all = vec![root, above(3)?, above(7)?],
                Some("open") => all = vec![root, above(7)?, above(12)?],
                Some("dark") => {
                    let major = [root, above(4)?, above(7)?];
                    if all == major && d.rem_euclid(7) != 5 {
                        all = vec![root, above(7)?, above(12)?];
                    }
                }
                Some("seven") => all.push(up(6)?),
                _ => return m.fault(format!("a chord is not `{m}`")),
            }
        }
        for pitch in all {
            out.events.push(Event {
                at: out.len.0,
                len,
                part: None,
                what: What::Note {
                    pitch,
                    vel: here.world.vel(0.75),
                    joined: false,
                    short: false,
                    accent: false,
                    bend: 0.0,
                    air: here.world.air(),
                    marks: None,
                },
                by: n.at.clone(),
                light: ev.light(n, here),
                line: None,
                pull: Pull::Chord,
            });
        }
        out.len = Length(out.len.0.plus(len).blame(n)?);
    }
    music(out)
}

/// `(grid (kick "X--- x---") (hats "x-x-"))`: a sixteenth a letter, `X` hard,
/// `x`, `o` lighter, `,` a ghost, `3` a roll of three; `|` and spaces say nothing. As long as its
/// longest line, the others round and round. A cool drummer leaves the
/// ghosts out.
/// What a line of a grid strikes: a drum of a kit, or a skin under a hand.
#[derive(Clone, Copy)]
enum Struck {
    Kit(Drum),
    Hand(Palm),
}

impl Struck {
    /// Its place among all there are.
    fn place(self) -> u64 {
        match self {
            Struck::Kit(d) => d as u64,
            Struck::Hand(p) => 64 + p as u64,
        }
    }

    fn at(self, vel: f32, tune: f32, air: Air) -> What {
        match self {
            Struck::Kit(drum) => What::Hit {
                drum,
                vel,
                tune,
                air,
            },
            Struck::Hand(stroke) => What::Palm {
                stroke,
                vel,
                tune,
                air,
            },
        }
    }
}

fn grid(ev: &mut Eval, _: &Node, x: &[Node], here: &Here) -> R<Value> {
    let mut lines = Vec::new();
    for l in x {
        let Some([drum, pattern]) = l.list() else {
            return l.fault("a line of a grid is (drum \"x---\")");
        };
        let named = |w| {
            let hand = || Palm::named(w).map(Struck::Hand);
            drum_named(w).map(Struck::Kit).or_else(hand)
        };
        let Some(which) = drum.word().and_then(named) else {
            return drum.fault(format!("no drum `{drum}`"));
        };
        let Value::Text(t) = ev.eval(pattern, here)? else {
            return pattern.fault("a pattern is a text");
        };
        let steps: Vec<char> = t
            .chars()
            .filter(|c| !matches!(c, '|' | ' ' | '\n'))
            .collect();
        if steps.is_empty() {
            return pattern.fault("an empty pattern");
        }
        lines.push((l, which, steps));
    }
    let n = lines.iter().map(|l| l.2.len()).max().unwrap_or(0);
    let mut out = Music::rest(Q::sixteenths(n as i64));
    for (node, drum, steps) in lines {
        for (i, c) in (0..n).zip(steps.iter().cycle()) {
            let vel = match c {
                'X' => 1.0,
                'x' => 0.8,
                'o' => 0.55,
                ',' if here.world.heat > 0.35 => 0.3,
                ',' | '-' | '.' => continue,
                // (A digit: so many strokes in the time of one.)
                '2'..='8' => 0.6,
                _ => return node.fault(format!("a grid has no `{c}`")),
            };
            let at = Q::sixteenths(i as i64);
            let w = &here.world;
            let strokes = c.to_digit(10).map_or(1, i64::from);
            let one = Q::sixteenths(1).over(Q::bars(strokes)).blame(node)?;
            for k in 0..strokes {
                let own = |j: u64| {
                    let place = (w.now.to_f64() * 16.0) as u64 + i as u64;
                    let slot = if k == 0 {
                        place << 3 | j
                    } else {
                        ((place * 16 + k as u64) << 3) | j
                    };
                    chance::dice(ev.song.seed ^ drum.place() << 40, slot)
                };
                // (Never two strokes alike: how hard, and where on the head;
                // each sub-stroke of a roll gets its own draw.)
                let hand = 1.0 - 0.4 * w.varied * own(1);
                let into = one
                    .times(k)
                    .and_then(|t| at.plus(t)?.plus(behind(w.loose, own(2))));
                // (A roll swells into what it runs to.)
                let swell = (k + 1) as f64 / strokes as f64;
                out.events.push(Event {
                    at: into.blame(node)?,
                    len: one,
                    part: None,
                    what: drum.at(
                        w.strike(vel * hand * (0.7 + 0.3 * swell)),
                        (2.4 * w.varied * (own(3) - 0.5)) as f32,
                        w.air(),
                    ),
                    by: node.at.clone(),
                    light: None,
                    line: None,
                    pull: Pull::Settles,
                });
            }
        }
    }
    music(out)
}

pub(super) fn drum_named(w: &str) -> Option<Drum> {
    Some(match w {
        "kick" => Drum::Kick,
        "snare" => Drum::Snare,
        "ghost" => Drum::Ghost,
        "clap" => Drum::Clap,
        "hats" => Drum::Hat,
        "open" => Drum::OpenHat,
        "ride" => Drum::Ride,
        "crash" => Drum::Crash,
        "china" => Drum::China,
        "tom1" => Drum::HighTom,
        "tom2" => Drum::MidTom,
        "tom3" => Drum::FloorTom,
        "timpani" => Drum::Timpani,
        _ => return None,
    })
}

/// How far behind its place something falls (bars): a 48th at the most.
fn behind(loose: f64, x: f64) -> Q {
    let n = Q::bars((loose * x * 128.0).round() as i64);
    n.over(Q::bars(6144)).unwrap_or(Q::ZERO)
}

/// `(silence beats)`: everyone stops, tails and all.
fn silence(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let len = one(ev, call, x, here)?;
    single(call, bars(call, len)?, What::Hush)
}

/// How long before the end of bars written in four the last `len` (bars of
/// four beats) of them begin that are heard, in a metre that keeps less.
pub(super) fn before_the_end(ev: &Eval, len: Q) -> Result<Q, crate::pattern::time::Refused> {
    let keep = ev.song.meter;
    if keep <= Q::ZERO || keep >= Q::BAR {
        return Ok(len);
    }
    let whole = Q::bars(len.over(keep)?.floor());
    let rest = len.minus(keep.scale(whole)?)?;
    if rest <= Q::ZERO {
        return Ok(whole);
    }
    whole.plus(Q::BAR.minus(keep)?)?.plus(rest)
}

/// `(breath 2)`: the last two beats of these bars, everyone silent.
fn breath(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let beats = one(ev, call, x, here)?;
    let len = before_the_end(ev, bars(call, beats)?).blame(call)?;
    at_the_end(call, len, What::Hush, here)
}

/// `what` over the last `len` of these bars.
fn at_the_end(call: &Node, len: Q, what: What, here: &Here) -> R<Value> {
    let len = len.min(here.world.bars);
    let mut m = Music::rest(here.world.bars);
    m.events.push(Event {
        at: here.world.bars.minus(len).blame(call)?,
        len,
        part: None,
        what,
        by: call.at.clone(),
        light: None,
        line: None,
        pull: Pull::Settles,
    });
    music(m)
}

/// `(out 4 drums bass)`: the last four beats without them.
fn out(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([n], who) = leading(call, x, "(out beats players...)")?;
    let n = ev.num(n, here)?;
    let len = before_the_end(ev, bars(call, n)?).blame(call)?;
    let mut names: Vec<Rc<str>> = Vec::new();
    for w in who {
        match w.word() {
            Some(name) if ev.song.players.iter().any(|p| &*p.name == name) => {
                names.push(name.into());
            }
            _ => return w.fault(format!("no such player {w}")),
        }
    }
    at_the_end(call, len, What::Out(names.into()), here)
}

/// `((0 1) (8 1/2))`: bars, none before the last, and what holds there.
fn points(ev: &mut Eval, n: &Node, here: &Here) -> R<Vec<(Q, Q)>> {
    let mut out: Vec<(Q, Q)> = Vec::new();
    for p in n.list().unwrap_or_default() {
        let Some([at, what]) = p.list() else {
            return p.fault("a point is (bar what)");
        };
        let (at, what) = (ev.num(at, here)?, ev.num(what, here)?);
        if at < out.last().map_or(Q::ZERO, |l| l.0) {
            return p.fault("points go forwards");
        }
        out.push((at, what));
    }
    if out.is_empty() {
        return n.fault("points are ((bar what) ...)");
    }
    Ok(out)
}

/// `(pace ((0 1) (8 1/2)) music)`: from each bar on, how fast.
fn pace(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([at], x) = leading(call, x, "(pace ((bar speed) ...) music)")?;
    let points = points(ev, at, here)?;
    if points
        .iter()
        .any(|p| p.1 < Q::ratio::<1, 16>() || p.1 > Q::bars(16))
    {
        return at.fault("a speed is from 1/16 to 16");
    }
    let m = ev.in_turn(x, here)?;
    music(m.paced(&points).blame(call)?)
}

/// `(dynamics ((0 -10) (8 0) (8 -4)) music)`: how loud (dB) at each bar, and
/// evenly from one to the next; two at one bar are a sudden change.
fn dynamics(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([at], x) = leading(call, x, "(dynamics ((bar dB) ...) music)")?;
    let points: Vec<(f64, f64)> = (points(ev, at, here)?.iter())
        .map(|p| (p.0.to_f64(), p.1.to_f64().clamp(-60.0, 12.0)))
        .collect();
    let mut m = ev.in_turn(x, here)?;
    for e in &mut m.events {
        let t = e.at.to_f64() + 1e-9;
        let past = points.partition_point(|p| p.0 <= t);
        let (a, b) = (
            past.checked_sub(1).and_then(|k| points.get(k)),
            points.get(past),
        );
        let db = match (a, b) {
            (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0).max(1e-9),
            (Some(p), None) | (None, Some(p)) => p.1,
            (None, None) => 0.0,
        };
        if let What::Note { vel, .. } | What::Hit { vel, .. } | What::Palm { vel, .. } = &mut e.what
        {
            *vel = (f64::from(*vel) * 10f64.powf(db / 20.0)).clamp(0.02, 1.0) as f32;
        }
    }
    music(m)
}

/// A rise rises: everything in it is played harder and harder.
fn swell(all: &mut Music) {
    let len = all.len.0.to_f64().max(1e-6);
    for e in &mut all.events {
        let done = (e.at.to_f64() / len).clamp(0.0, 1.0);
        let by = 10f64.powf(-9.0 * (1.0 - done) / 20.0) as f32;
        if let What::Note { vel, .. } | What::Hit { vel, .. } | What::Palm { vel, .. } = &mut e.what
        {
            *vel *= by;
        }
    }
}

/// The players told to be out are, for as long as they were told.
fn leave(all: &mut Music) -> Result<(), crate::pattern::time::Refused> {
    let mut outs = Vec::new();
    for e in &all.events {
        if let What::Out(who) = &e.what {
            outs.push((who.clone(), e.at, e.at.plus(e.len)?));
        }
    }
    all.events.retain(|e| !matches!(e.what, What::Out(_)));
    for (who, from, to) in outs {
        let theirs = |e: &Event| e.part.as_ref().is_some_and(|p| who.contains(p));
        let mut kept = Vec::with_capacity(all.events.len());
        for mut e in all.events.drain(..) {
            let end = e.at.plus(e.len)?;
            if !theirs(&e) || end <= from || e.at >= to {
                kept.push(e);
            } else if matches!(
                e.what,
                What::Read(_) | What::Turn { .. } | What::Sway { .. }
            ) {
                kept.extend(e.within(e.at, from)?);
                kept.extend(e.within(to, end)?);
            } else if e.at < from {
                e.len = from.minus(e.at)?;
                kept.push(e);
            }
        }
        all.events = kept;
    }
    Ok(())
}

fn sweep(ev: &mut Eval, call: &Node, x: &[Node], here: &Here, up: bool) -> R<Value> {
    let len = one(ev, call, x, here)?;
    if len <= Q::ZERO {
        return call.fault(format!("{call} lasts no time"));
    }
    let vel = here.world.vel(0.8);
    single(call, len, What::Sweep { up, vel })
}

fn single(call: &Node, len: Q, what: What) -> R<Value> {
    let mut m = Music::rest(len);
    m.events.push(Event {
        at: Q::ZERO,
        len,
        part: None,
        what,
        by: call.at.clone(),
        light: None,
        line: None,
        pull: Pull::Settles,
    });
    music(m)
}

// ---- Placing -----------------------------------------------------------

/// A player given music: what has no player yet is theirs.
pub fn given(ev: &mut Eval, call: &Node, name: &Rc<str>, x: &[Node], here: &Here) -> R<Value> {
    let theirs = changed(here, |w| w.who = Some(name.clone()));
    let mut m = ev.in_turn(x, &theirs)?;
    // (Settled last: see `ground`. What was given to somebody already is.)
    if let Some(ground) = &here.world.ground {
        (ground.settle(&mut m, here.world.now)).blame(call)?;
    }
    for e in &mut m.events {
        let anyones = matches!(
            e.what,
            What::Hush | What::Out(_) | What::Over(..) | What::Section { .. } | What::Stands(_)
        );
        if e.part.is_none() && !anyones {
            e.part = Some(name.clone());
            e.line = Some(call.at.clone());
        }
    }
    music(m)
}

/// `(hold 1)`: a note (or chord) for all the bars there are.
fn hold(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [what] = operands(call, x, "(hold note)")?;
    let beats = here.world.bars.times(4).blame(call)?;
    let held = what.saying(Form::List(
        [
            what.clone(),
            what.saying(Form::Num(
                beats,
                format!("{}/{}", beats.num(), beats.den()).into(),
            )),
        ]
        .into(),
    ));
    tune(ev, call, &[held], here)
}

/// A phrase of so many bars or more is a tune: it has a way down to its end,
/// and what is left over at the end of a section is not its beginning.
const PHRASE: i64 = 8;

/// How many of its last bars a tune `long` bars long is ended with, where
/// only `left` bars are left for it: its second half, or half a tune of
/// eight. None if it is no such tune, or no such end.
fn tag(long: Q, left: Q) -> Option<Q> {
    let bars = |q: Q| (q.den() == 1).then(|| q.num());
    let (n, k) = (bars(long)?, bars(left)?);
    if n < PHRASE || n % PHRASE != 0 || k >= n || k <= 0 {
        return None;
    }
    if 2 * k == n {
        return Some(left);
    }
    (k % PHRASE == PHRASE / 2).then(|| Q::bars(PHRASE / 2))
}

/// `m` from `from` on. What is held over from before is heard there too (a
/// chord does not stop sounding because it began earlier).
fn ending(m: &Music, from: Q) -> Result<Music, crate::pattern::time::Refused> {
    let mut out = m.slice(from, m.len.0)?;
    let mut held = Vec::new();
    for e in &m.events {
        let note = matches!(e.what, What::Note { .. });
        if note
            && e.at < from
            && e.at.plus(e.len)? >= from.plus(Q::ratio::<1, 4>())?
            && let Some(e) = e.within(from, m.len.0)?
        {
            held.push(Event { at: Q::ZERO, ..e });
        }
    }
    out.events.splice(0..0, held);
    // (So with a step it was rewritten by.)
    let end = |t: &super::music::Told| t.at.plus(t.len);
    for t in m.told.iter().filter(|t| t.wrote.is_some() && t.at < from) {
        if end(t)? > from {
            out.told.push(super::music::Told {
                at: Q::ZERO,
                len: end(t)?.minus(from)?,
                ..t.clone()
            });
        }
    }
    Ok(out)
}

/// `(loop music)`: played again, each time anew, until the bars are full. A
/// tune (`PHRASE`) that has been said whole, and is not to be had whole any
/// more, says its end again, as a band does, and does not break off.
fn looped(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let full = here.world.bars;
    let mut all = Music::default();
    let mut pass = 0;
    let mut now: Vec<Node> = x.to_vec();
    let mut turned: Vec<(Node, Node)> = Vec::new();
    let outer = std::mem::take(&mut ev.became);
    let mut long = Q::ZERO;
    while all.len.0 < full {
        let from = all.len.0;
        let left = full.minus(from).blame(call)?;
        // (Not the first time: what is said once begins at its beginning, as
        // does whoever takes four bars of it.)
        let again = |long: Q| tag(long, left).filter(|_| pass > 0);
        // (Only its end is left to say: it is played as if it had begun as
        // much sooner, so that all in it is where it will be heard.)
        let sooner = match again(long) {
            Some(end) if end == left => long.minus(left).blame(call)?,
            _ => Q::ZERO,
        };
        let began = from.minus(sooner).blame(call)?;
        let bars = left.plus(sooner).blame(call)?;
        let there = changed(&later(call, here, began)?, |w| {
            w.pass = pass;
            w.bars = bars;
        });
        let mut m = ev.in_turn(&now, &there)?;
        if m.len.0 <= Q::ZERO {
            return call.fault("a loop of nothing never fills the bars");
        }
        long = m.len.0;
        if sooner > Q::ZERO {
            if long > sooner {
                m = ending(&m, sooner).blame(call)?;
            }
        } else if let Some(end) = again(long) {
            // (A longer tune: as far as it goes in whole eights, and its end.)
            let cut = left.minus(end).and_then(|head| {
                let mut cut = m.slice(Q::ZERO, head)?;
                cut.then(&ending(&m, long.minus(end)?)?)?;
                Ok(cut)
            });
            m = cut.blame(call)?;
        }
        for (was, is) in turned.drain(..).rev() {
            let told = ev.wrote(&was.to_string(), &is.to_string(), Q::ZERO, m.len.0, here);
            m.told.splice(0..0, told);
        }
        all.then(&m).blame(call)?;
        pass += 1;
        for (was, is) in std::mem::take(&mut ev.became) {
            let mut found = false;
            now = now.iter().map(|n| put(n, &was, &is, &mut found)).collect();
            if found {
                turned.push((was, is));
            }
        }
    }
    ev.became = outer;
    music(all.slice(Q::ZERO, full).blame(call)?)
}

/// `n` with `next` where `was` stood.
fn put(n: &Node, was: &Node, next: &Node, found: &mut bool) -> Node {
    if n == was {
        *found = true;
        return next.clone();
    }
    match n.list() {
        Some(l) => n.saying(Form::List(
            l.iter().map(|x| put(x, was, next, found)).collect(),
        )),
        None => n.clone(),
    }
}

/// What `x` plays from `from` bars in, over whatever else is going on.
fn placed(ev: &mut Eval, call: &Node, x: &[Node], here: &Here, from: Q) -> R<Music> {
    if from < Q::ZERO {
        return call.fault("that is before these bars begin");
    }
    let left = here.world.bars.minus(from).blame(call)?;
    if left <= Q::ZERO {
        return call.fault(format!(
            "that is past the end: there are {} bars here",
            here.world.bars.to_f64()
        ));
    }
    let there = changed(&later(call, here, from)?, |w| w.bars = left);
    let m = ev.together(x, &there)?;
    let mut out = Music::default();
    out.over(&m, from).blame(call)?;
    Ok(out)
}

/// `(at 8 music)`: at bar 8, counting from 1 (`8.75`: its last beat).
fn at(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([bar], x) = leading(call, x, "(at bar music)")?;
    let bar = ev.num(bar, here)?;
    let from = bar.minus(Q::BAR).blame(call)?;
    music(placed(ev, call, x, here, from)?)
}

/// `(enters 5 music)`: the music of these bars, heard from the fifth on:
/// who comes in late comes in where the others are.
fn enters(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([bar], x) = leading(call, x, "(enters bar music)")?;
    let bar = ev.num(bar, here)?;
    let from = bar.minus(Q::BAR).blame(call)?;
    let mut m = ev.together(x, here)?;
    let mut kept = Vec::with_capacity(m.events.len());
    for e in m.events.drain(..) {
        if e.at >= from {
            kept.push(e);
        } else if matches!(e.what, What::Read(_) | What::Note { .. }) {
            // (What is held as they come in, they come in on.)
            let end = e.at.plus(e.len).blame(call)?;
            kept.extend(e.within(from, end).blame(call)?);
        }
    }
    m.events = kept;
    m.told
        .retain(|t| t.at.plus(t.len).is_ok_and(|end| end > from));
    music(m)
}

/// `(last 2 music)`: over the last 2 bars.
fn last(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([n], x) = leading(call, x, "(last bars music)")?;
    let n = ev.num(n, here)?;
    let from = here.world.bars.minus(n).blame(call)?;
    music(placed(ev, call, x, here, from)?)
}

/// `(every 4 music)`: in the last bar of every four.
fn every(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([n], x) = leading(call, x, "(every bars music)")?;
    let n = ev.whole(n, here)?;
    if n < 1 {
        return call.fault("every no bars");
    }
    let mut out = Music::default();
    let times = here.world.bars.floor() / n;
    ev.making(call, times.max(0).unsigned_abs())?;
    for k in 1..=times {
        let there = changed(here, |w| {
            (w.pass, w.bars) = (k - 1, Q::bars(k * n));
        });
        let from = Q::bars(k * n - 1);
        let m = placed(ev, call, x, &there, from)?;
        let to = Q::bars(k * n);
        let m = m.slice(Q::ZERO, to).blame(call)?;
        out.over(&m, Q::ZERO).blame(call)?;
    }
    music(out)
}

/// `(after 2 music)`: 2 bars late.
fn after(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([n], x) = leading(call, x, "(after bars music)")?;
    let n = ev.num(n, here)?;
    if n < Q::ZERO {
        return call.fault("nothing is after what has not begun");
    }
    let m = ev.in_turn(x, &later(call, here, n)?)?;
    let mut out = Music::rest(n);
    out.then(&m).blame(call)?;
    music(out)
}

/// `(take 3 music)`: 3 bars of it, round again if it is shorter.
fn take(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([n], x) = leading(call, x, "a number, then music")?;
    let n = ev.num(n, here)?;
    let m = ev.uncopied(x, here)?;
    let rounds = m.rounds(n).blame(call)?;
    let each = (m.events.len() + m.told.len()).max(1) as u64;
    ev.making(call, rounds.unsigned_abs().saturating_mul(each))?;
    let m = if rounds > 1 {
        m.lasting(n).and_then(|m| m.slice(Q::ZERO, n))
    } else {
        m.slice(Q::ZERO, n)
    };
    music(m.blame(call)?)
}

/// How many `step`s fill `len`, at least none.
fn steps_in(call: &Node, len: Q, step: Q) -> R<u64> {
    let n = len.over(step).blame(call)?;
    Ok(n.floor().max(0).unsigned_abs().saturating_add(1))
}

fn cut_at(
    ev: &mut Eval,
    call: &Node,
    x: &[Node],
    here: &Here,
    how: impl Fn(&Music, Q) -> Result<Music, crate::pattern::time::Refused>,
) -> R<Value> {
    let ([n], x) = leading(call, x, "a number, then music")?;
    let n = ev.num(n, here)?;
    let m = ev.uncopied(x, here)?;
    music(how(&m, n).blame(call)?)
}

/// What sounds at `t`, lowest first.
fn sounding(m: &Music, t: Q) -> Vec<&Event> {
    let mut all: Vec<&Event> = (m.events.iter())
        .filter(|e| {
            e.at <= t
                && e.at.plus(e.len).is_ok_and(|end| end > t)
                && matches!(e.what, What::Note { .. })
        })
        .collect();
    let pitch = |e: &Event| match e.what {
        What::Note { pitch, .. } => pitch,
        _ => 0.0,
    };
    all.sort_by(|a, b| pitch(a).total_cmp(&pitch(b)));
    all
}

/// Whether a note of `e`'s player rings until `at`, where it is leaned on: what
/// rings longer ends there.
fn rung_into(out: &mut Music, e: &Event, at: Q) -> Result<bool, crate::pattern::time::Refused> {
    let mut rings = false;
    for was in &mut out.events {
        let note = matches!(was.what, What::Note { .. });
        if note && was.at < at && was.part == e.part && was.at.plus(was.len)? >= at {
            was.len = at.minus(was.at)?;
            rings = true;
        }
    }
    Ok(rings)
}

/// `(pulse "x--x--x-" music)`: struck again on the pattern: `x` and `X`
/// strike, `o` softly, `-` lets ring, `.` is silent, `=` is the music's own
/// notes as they come. `~` leans on what is ringing without letting go of it, as
/// a bow does that goes on: `x---~---~---` is one bow and three strokes.
fn pulse(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([pattern], x) = leading(call, x, "(pulse \"x---\" music)")?;
    let Value::Text(t) = ev.eval(pattern, here)? else {
        return pattern.fault("a pattern is a text");
    };
    let steps: Vec<char> = t.chars().filter(|c| !matches!(c, '|' | ' ')).collect();
    if steps.is_empty() {
        return pattern.fault("an empty pattern");
    }
    let m = ev.in_turn(x, here)?;
    let n = m.len.0.times(16).blame(call)?.floor();
    ev.making(call, n.max(0).unsigned_abs())?;
    let step = |i: i64| steps.get((i as usize) % steps.len()).copied();
    let mut out = Music::rest(m.len.0);
    out.told.clone_from(&m.told);
    for i in 0..n {
        if step(i) == Some('=') {
            let (from, to) = (Q::sixteenths(i), Q::sixteenths(i + 1));
            let shut = (i + 1..n).find(|k| step(*k) == Some('.')).unwrap_or(n);
            for e in (m.events.iter()).filter(|e| e.at >= from && e.at < to) {
                out.events
                    .extend(e.within(e.at, Q::sixteenths(shut)).blame(call)?);
            }
            continue;
        }
        let force = match step(i) {
            Some('X') => 1.25,
            Some('x') => 1.0,
            Some('o') => 0.65,
            Some('~') => 1.0,
            Some('-' | '.') => continue,
            Some(c) => return pattern.fault(format!("a pulse has no `{c}`")),
            None => continue,
        };
        let rings = (i + 1..n)
            .take_while(|k| matches!(step(*k), Some('-' | '=')))
            .count();
        let at = Q::sixteenths(i);
        let (leant, next_leans) = (step(i) == Some('~'), i + 1 < n && step(i + 1) == Some('~'));
        let ring = at.plus(Q::sixteenths(rings as i64 + 1));
        let ring = ring.blame(call)?;
        for e in sounding(&m, at) {
            if leant && !rung_into(&mut out, e, at).blame(call)? {
                return pattern
                    .fault("`~` leans on a note that rings, and here none does: begin with `x`");
            }
            // (It rings no further than the chord it was struck on; and what the
            // note says of itself goes on from where that has got to.)
            let Some(mut e) = e.within(at, ring).blame(call)? else {
                continue;
            };
            if let What::Note {
                accent,
                vel,
                short,
                joined,
                ..
            } = &mut e.what
            {
                *accent = force > 1.0;
                *vel = (*vel * force).min(1.0);
                *short = rings == 0 && !leant && !next_leans;
                *joined = true;
            }
            // (Struck, whatever it is slurred to where it is only sung.)
            if !leant {
                e.what.struck();
            }
            out.events.push(e);
        }
    }
    music(out)
}

/// `(bend -12 music)`: its last note (or chord) moves so far as it ends; of
/// a long one, the last of every four bars.
fn bend(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([by], x) = leading(call, x, "(bend semitones music)")?;
    let by = ev.num(by, here)?.to_f64() as f32;
    let mut m = ev.in_turn(x, here)?;
    let four = |t: Q| t.floor().div_euclid(4);
    let mut last: std::collections::BTreeMap<i64, Q> = Default::default();
    for e in &m.events {
        if matches!(e.what, What::Note { .. }) {
            let end = last.entry(four(e.at)).or_insert(e.at);
            *end = (*end).max(e.at);
        }
    }
    for e in (m.events.iter_mut()).filter(|e| last.get(&four(e.at)) == Some(&e.at)) {
        if let What::Note { bend, .. } = &mut e.what {
            *bend = by;
        }
    }
    music(m)
}

/// `(roots music)`: the lowest note of each chord.
fn roots(ev: &mut Eval, _: &Node, x: &[Node], here: &Here) -> R<Value> {
    let m = ev.in_turn(x, here)?;
    let mut out = Music::rest(m.len.0);
    out.told.clone_from(&m.told);
    let mut starts: Vec<Q> = m.events.iter().map(|e| e.at).collect();
    starts.sort();
    starts.dedup();
    for t in starts {
        out.events
            .extend(sounding(&m, t).first().map(|e| (*e).clone()));
    }
    music(out)
}

/// `(walked (roots way))`: a bass that knows where it is going: some of its
/// notes give up their end to a step into the next, or to the fifth, or to
/// the octave. The same note goes the same way each time round.
fn walked(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let m = ev.in_turn(x, here)?;
    let bar = Q::BAR;
    let mut notes: Vec<Event> = m.events.clone();
    notes.sort_by_key(|e| e.at);
    let mut out = Music::rest(m.len.0);
    out.told.clone_from(&m.told);
    let tones = here.world.mode.pitch_classes(0);
    let in_key = |p: f32| tones & (1 << (p as i32 - here.world.key).rem_euclid(12)) != 0;
    for (i, e) in notes.iter().enumerate() {
        let What::Note { pitch, bend, .. } = e.what else {
            out.events.push(e.clone());
            continue;
        };
        let next = (notes.get(i + 1).or_else(|| notes.first())).and_then(|n| match n.what {
            What::Note { pitch, .. } => Some(pitch),
            _ => None,
        });
        let place = (e.at.to_f64() * 16.0) as u64;
        let way = chance::dice(ev.song.seed ^ 0xBA55, place);
        let last = Q::ratio::<1, 4>();
        let to = match (way, next) {
            _ if e.len < bar || bend != 0.0 => None,
            (w, Some(n)) if w < 0.14 && n != pitch => {
                // (From the side it comes from, by a step of the key.)
                let side = if pitch < n { -1.0 } else { 1.0 };
                let step = [2.0, 1.0].into_iter().find(|s| in_key(n + side * s));
                step.map(|s| n + side * s)
            }
            (w, _) if (0.14..0.2).contains(&w) && in_key(pitch + 7.0) => Some(pitch + 7.0),
            (w, _) if (0.2..0.26).contains(&w) => Some(pitch + 12.0),
            _ => None,
        };
        let Some(to) = to else {
            out.events.push(e.clone());
            continue;
        };
        let (mut held, mut step) = (e.clone(), e.clone());
        // (Before the end that is heard: a shorter metre cuts its bars there.)
        let end = e.at.plus(e.len).blame(call)?;
        let keep = ev.song.meter;
        let whole = end == Q::bars(end.floor());
        let lost = if whole && keep > Q::ZERO && keep < Q::BAR {
            Q::BAR.minus(keep).blame(call)?
        } else {
            Q::ZERO
        };
        held.len = (e.len.minus(last).and_then(|l| l.minus(lost))).blame(call)?;
        step.at = e.at.plus(held.len).blame(call)?;
        step.len = last;
        // (On its way: it is not to lean on the chord it leaves.)
        step.pull = Pull::Free;
        if let What::Note {
            pitch, vel, accent, ..
        } = &mut step.what
        {
            (*pitch, *vel, *accent) = (to, *vel * 0.9, false);
        }
        out.events.push(held);
        out.events.push(step);
    }
    music(out)
}

/// `(arp 1/2 music)`: its chords one note at a time, up and round, each so
/// many beats.
fn arp(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([step], x) = leading(call, x, "(arp beats music)")?;
    let beats = ev.num(step, here)?;
    let step = bars(step, beats)?;
    if step <= Q::ZERO {
        return call.fault("an arpeggio of no time");
    }
    let m = ev.in_turn(x, here)?;
    ev.making(call, steps_in(call, m.len.0, step)?)?;
    let mut out = Music::rest(m.len.0);
    out.told.clone_from(&m.told);
    let (mut t, mut k, mut was) = (Q::ZERO, 0usize, Q::ZERO);
    while t < m.len.0 {
        let all = sounding(&m, t);
        if let Some(first) = all.first() {
            if first.at != was {
                (k, was) = (0, first.at);
            }
            // (Up through the chord, then its lowest an octave higher.)
            let i = k % (all.len() + 1);
            let mut e = (*all.get(i).unwrap_or(first)).clone();
            if let (What::Note { pitch, .. }, true) = (&mut e.what, i == all.len()) {
                *pitch += 12.0;
            }
            (e.at, e.len) = (t, step);
            out.events.push(e);
            k += 1;
        }
        t = t.plus(step).blame(call)?;
    }
    music(out)
}

/// `(recoil gain rest cue music...)`: perform `music` through the adaptive
/// excitable hand, listening to `cue`.
fn recoil(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([gain, rest, cue], x) = leading(call, x, "(recoil gain rest cue music)")?;
    let gain = ev.num(gain, here)?.to_f64();
    let rest = ev.num(rest, here)?.to_f64();
    let cue = ev.music(cue, here)?;
    let m = ev.in_turn(x, here)?;
    let params = super::recoil::Params {
        gain,
        rest,
        heat: here.world.heat,
    };
    music(super::recoil::perform(&m, &cue, params).blame(call)?)
}

// ---- Tape --------------------------------------------------------------

/// What a tape is cut from: a take of drums, or tape cut already.
enum Source {
    Take(Rc<Taken>),
    Cut(Music),
}

/// The take an expression names, played once, cold, and kept; or the tape
/// it cuts.
fn source_of(ev: &mut Eval, node: &Node, here: &Here) -> R<Source> {
    // (Played as hard as the section asks: gently, well, or flat out. Each
    // is its own take, for a drum struck softly is not a loud one turned
    // down.)
    let force = match here.world.heat {
        h if h < 0.4 => 0.25,
        h if h < 0.65 => 0.55,
        _ => 0.85,
    };
    // (A phrase rewritten since is another take by the same words.)
    let base = format!("{node} at {force}");
    let named = match ev.song.versions.len() {
        0 => base.clone(),
        n => format!("{base}, rewritten {n}"),
    };
    // (An operator's operand is another each time it is called: so the same
    // words can be of other music, and are another take then.)
    let mut stands = Vec::new();
    stood_for(node, here, &mut stands);
    let w = &here.world;
    let mut nth = 0;
    let (name, sung) = loop {
        let name: Rc<str> = match nth {
            0 => named.as_str().into(),
            n => format!("{named}, otherwise {n}").into(),
        };
        // (A tune is another in another key: drums are not.)
        let sung: Rc<str> = format!(
            "{name} in {} {:?} {} {} {}",
            w.key, w.mode, w.octave, w.shift, w.flip
        )
        .into();
        let known = [&name, &sung]
            .into_iter()
            .find_map(|n| Some((n, ev.takes.get(n)?)));
        let Some((key, t)) = known else {
            break (name, sung);
        };
        if (ev.meant.get(key)).is_none_or(|was| stand_alike(was, &stands)) {
            return Ok(Source::Take(t.clone()));
        }
        nth += 1;
    };
    let there = changed(here, |w| {
        (w.now, w.pass, w.heat, w.bars) = (Q::ZERO, 0, force, Q::bars(4));
        (w.loud, w.room, w.echo, w.dark) = (0.0, 0.0, 0.0, 0.0);
        // (Nor over anyone else's chords.)
        w.ground = None;
    });
    // (Four bars of it at least: a drummer does not play one bar.)
    let became = std::mem::take(&mut ev.became);
    let mut m = Music::default();
    let mut played = Ok(());
    while m.len.0 < Q::bars(4) && played.is_ok() {
        let at = later(node, &there, m.len.0)?;
        played = ev.music(node, &at).and_then(|next| {
            if next.len.0 <= Q::ZERO {
                return node.fault("a take of nothing");
            }
            m.then(&next).blame(node)
        });
    }
    ev.became = became;
    played?;
    // (A take is what was played, wherever on the page it was written.)
    m.told.clear();
    if m.len.0.den() != 1 || m.len.0 <= Q::ZERO {
        return node.fault("a take is a whole number of bars");
    }
    if !m.events.is_empty() && (m.events.iter()).all(|e| matches!(e.what, What::Read(_))) {
        return Ok(Source::Cut(m));
    }
    let notes = |e: &Event| matches!(e.what, What::Note { .. });
    let tunes = m.events.iter().any(notes);
    if tunes && m.events.iter().any(|e| notes(e) && e.part.is_none()) {
        return node.fault("a tune on tape needs its player: (reel 120 0.3 (lead hook))");
    }
    if !(m.events.iter()).all(|e| notes(e) || matches!(e.what, What::Hit { .. })) {
        return node.fault("a take is of drums and notes");
    }
    let name = if tunes { sung } else { name };
    ev.meant.insert(name.clone(), stands);
    // (The song was rewritten, but not this: it is the take there is. What
    // an edit left as it was stands somewhere else all the same.)
    let moved = !ev.song.versions.is_empty();
    let same = (ev.takes.values())
        .find(|t| t.reel.is_none() && t.name.starts_with(&base) && alike(&t.music, &m, moved))
        .cloned();
    if let Some(t) = same {
        ev.takes.insert(name, t.clone());
        return Ok(Source::Take(t));
    }
    // (An operand is called otherwise in every operator: by what it stands for.)
    let mut words = base;
    for (word, v) in ev.meant.get(&name).into_iter().flatten() {
        match v {
            Value::Code(n) => words.push_str(&format!(", {word} {n}")),
            Value::Num(q) => words.push_str(&format!(", {word} {q:?}")),
            Value::Text(t) => words.push_str(&format!(", {word} {t}")),
            _ => {}
        }
    }
    let mut hand: Rc<str> = words.as_str().into();
    let mut nth = 1;
    while ev.takes.values().any(|t| t.hand == hand) {
        nth += 1;
        hand = format!("{words}, played otherwise {nth}").into();
    }
    let t = Rc::new(Taken {
        name: name.clone(),
        hand,
        music: m,
        reel: None,
    });
    ev.takes.insert(name, t.clone());
    Ok(Source::Take(t))
}

/// What the words of `n` that are operands stand for here.
fn stood_for(n: &Node, here: &Here, out: &mut Vec<(Rc<str>, Value)>) {
    match &n.form {
        Form::Word(w) => {
            if let Some(v @ (Value::Code(_) | Value::Num(_) | Value::Text(_) | Value::Music(_))) =
                here.names.get(w)
            {
                out.push((w.clone(), v));
            }
        }
        Form::List(l) => l.iter().for_each(|x| stood_for(x, here, out)),
        _ => {}
    }
}

fn stand_alike(a: &[(Rc<str>, Value)], b: &[(Rc<str>, Value)]) -> bool {
    let of = |v: &[(Rc<str>, Value)]| v.iter().map(|w| w.1.clone()).collect::<Vec<Value>>();
    let same = |(a, b): (&Value, &Value)| match (a, b) {
        (Value::Code(a), Value::Code(b)) => a.to_string() == b.to_string(),
        (Value::Num(a), Value::Num(b)) => a == b,
        (Value::Text(a), Value::Text(b)) => a == b,
        (Value::Music(a), Value::Music(b)) => Rc::ptr_eq(a, b) || alike(a, b, true),
        _ => false,
    };
    let (a, b) = (of(a), of(b));
    a.len() == b.len() && a.iter().zip(&b).all(same)
}

/// Whether two musics are the same, `moved` wherever they were written.
fn alike(a: &Music, b: &Music, moved: bool) -> bool {
    let same = |(a, b): (&Event, &Event)| {
        (a.at, a.len, &a.part, a.pull) == (b.at, b.len, &b.part, b.pull) && a.what == b.what
    };
    a == b
        || (moved
            && a.len == b.len
            && a.events.len() == b.events.len()
            && a.events.iter().zip(&b.events).all(same))
}

/// `(reel 140 0.35 groove)`: drums played once onto a tape of their own, at
/// 140 bpm and so worn (0..1), and that tape running, a sixteenth at a time.
/// What is on tape already is copied, cuts and all: worn again, and one
/// tape to cut.
fn reel(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [bpm, worn, what] = operands(call, x, "(reel bpm worn take)")?;
    let (speed, wear) = (ev.whole(bpm, here)?, ev.num(worn, here)?.to_f64());
    let Some(speed) = u32::try_from(speed).ok().filter(|s| (20..=400).contains(s)) else {
        return bpm.fault("a reel is recorded at 20 to 400 bpm");
    };
    if !(0.0..=1.0).contains(&wear) {
        return worn.fault("a reel is worn from 0 to 1");
    }
    let take = match source_of(ev, what, here)? {
        Source::Take(t) => t,
        // (Told by what is on it: the same words cut a tape otherwise in
        // another section.)
        Source::Cut(m) => {
            let mut said = String::new();
            for e in &m.events {
                if let What::Read(r) = &e.what {
                    said.push_str(&format!("{:?} {:?} {};", e.at, e.len, r.said()));
                }
            }
            let name = format!("a copy, {:016x}", seed::from_text(&said));
            Rc::new(Taken {
                name: name.into(),
                hand: "a copy".into(),
                music: m,
                reel: None,
            })
        }
    };
    let name: Rc<str> = format!("{} on a reel at {speed} worn {wear}", take.name).into();
    let own = match ev.takes.get(&name) {
        Some(t) => t.clone(),
        None => Rc::new(Taken {
            name: name.clone(),
            hand: format!("{} on a reel at {speed} worn {wear}", take.hand).into(),
            reel: Some((speed, wear as f32)),
            ..(*take).clone()
        }),
    };
    ev.takes.insert(name, own.clone());
    let mut out = Music::default();
    let n = own.music.len.0.floor() * 16;
    ev.making(call, n.unsigned_abs())?;
    for cue in 0..n {
        let one = Q::sixteenths(1);
        let read = Read::plain(&own, cue, one, here.world.air());
        out.then(&tape::one(read, one, &call.at)).blame(call)?;
    }
    music(out)
}

/// A list as it is written, where it is said by a phrase's name, and the names
/// it was written among.
pub(super) fn said_as(n: &Node, here: &Here) -> (Node, Rc<super::eval::Names>) {
    let (mut list, mut names) = (n.clone(), here.names.clone());
    for _ in 0..64 {
        let Some(Value::Phrase(p)) = list.word().and_then(|w| names.get(w)) else {
            break;
        };
        (list, names) = (p.0.clone(), p.1.clone());
    }
    (list, names)
}

/// What a list of rates says, `(rates 1 (2 1/2) -)`, a beat an item: how long one
/// swing of the mouth is, and how deep.
pub(super) fn swings(
    ev: &mut Eval,
    sway: &Node,
    here: &Here,
) -> R<Vec<(Node, super::music::Swing)>> {
    let (list, names) = said_as(sway, here);
    let rates: Vec<Node> = match list.list() {
        Some([_, all @ ..]) if list.head() == Some("rates") && !all.is_empty() => (all.iter())
            .filter(|n| !matches!(n.form, Form::Remark(_)))
            .cloned()
            .collect(),
        _ => return sway.fault(format!("{sway} is no list of rates: (rates 1 2 4)")),
    };
    let there = Here {
        names,
        world: here.world.clone(),
    };
    let beat = Q::ratio::<1, 4>();
    let mut each = Vec::new();
    for r in &rates {
        let (rate, depth) = match r.list() {
            None => (r, 1.0),
            Some([rate, depth]) => (rate, ev.num(depth, &there)?.to_f64()),
            Some(_) => return r.fault("a rate is a number, or (number depth)"),
        };
        if !(0.0..=1.0).contains(&depth) {
            return r.fault("a mouth opens from 0 to 1");
        }
        if rate.word() == Some("-") {
            each.push((r.clone(), (Q::ZERO, 0.0)));
            continue;
        }
        let n = ev.num(rate, &there)?;
        if n < Q::ZERO || n > Q::bars(8) || (n > Q::ZERO && n < Q::ratio::<1, 2>()) {
            return r.fault("a mouth opens from once in two beats, 1/2, to eight times in one");
        }
        let period = match n > Q::ZERO {
            true => beat.over(n).blame(r)?,
            false => Q::ZERO,
        };
        each.push((r.clone(), (period, depth as f32)));
    }
    Ok(each)
}

/// `(wobbled sway music)`: a bass whose mouth opens and shuts as `sway` says, a
/// phrase or a list `(rates 1 2 4 1/2)`: so many times in each beat, counted
/// from where the music begins, round and round. Every item is a beat, so that
/// no edit of the list moves the bar. 3 is a triplet; `1/2 1/2` one swell over
/// two beats, and `1/2` alone the first half of it; 0 stays open, `-` stays
/// shut; `(4 1/2)` is four at half the depth. Each is lit while it moves.
pub(super) fn wobbled(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([sway], x) = leading(call, x, "(wobbled (rates 1 2 4) music)")?;
    let mut m = super::turned::in_hand(ev, call, x, here)?;
    let each = swings(ev, sway, here)?;
    let beat = Q::ratio::<1, 4>();
    let mut at = Q::ZERO;
    let mut turn = each.iter().cycle();
    while at < m.len.0 {
        let Some((node, (period, depth))) = turn.next() else {
            break;
        };
        ev.making(call, 1)?;
        let end = at.plus(beat).blame(call)?.min(m.len.0);
        m.events.push(Event {
            at,
            len: end.minus(at).blame(call)?,
            part: None,
            what: What::Sway {
                period: *period,
                depth: *depth,
            },
            by: node.at.clone(),
            light: ev.light(node, here),
            line: None,
            pull: Pull::Free,
        });
        at = end;
    }
    music(m)
}

/// `(crush 6 4 music)`: tape to six bits, each sample held for four.
fn crush(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([bits, hold], x) = leading(call, x, "(crush bits hold music)")?;
    let (b, h) = (ev.num(bits, here)?.to_f64(), ev.num(hold, here)?.to_f64());
    if !(1.0..=16.0).contains(&b) {
        return bits.fault("tape is crushed to 1 to 16 bits");
    }
    if !(1.0..=64.0).contains(&h) {
        return hold.fault("a sample is held for 1 to 64");
    }
    let m = ev.in_turn(x, here)?;
    let m = tape::each(&m, |r, _| {
        Ok(Read {
            crush: Some((b as f32, h as f32)),
            ..r.clone()
        })
    });
    music(m.blame(call)?)
}

/// The numbers a hand goes through, and the music under it, said last:
/// `(slide 0 -12 music)`.
fn way(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<(Vec<f32>, Music)> {
    let Some((m, points)) = x.split_last() else {
        return call.fault("this takes numbers, then music");
    };
    if !(2..=tape::POINTS).contains(&points.len()) {
        return call.fault(format!("a hand goes through 2 to {} places", tape::POINTS));
    }
    let mut out = Vec::new();
    for p in points {
        out.push(ev.num(p, here)?.to_f64() as f32);
    }
    Ok((out, (*ev.music(m, here)?).clone()))
}

/// `(grains 40 100 5 music)`: heard in grains of 40 ms, 100 a second, each
/// from up to 5 ms either side of the head.
fn grains(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let ([size, each, spray], x) = leading(call, x, "(grains ms a-second spray-ms music)")?;
    let ms = |q: Q| q.to_f64() as f32 / 1000.0;
    let (size, spray) = (ms(ev.num(size, here)?), ms(ev.num(spray, here)?));
    let each = ev.num(each, here)?.to_f64() as f32;
    let Ok(cloud) = synth::tape::Cloud::new(size, each, spray, 0.0, false) else {
        return call
            .fault("grains last 5 to 500 ms, 1 to 400 a second, 48 at once, spray to 250 ms");
    };
    let m = ev.in_turn(x, here)?;
    music(tape::smeared(&m, cloud).blame(call)?)
}

/// Where a take's bar has its first snare (its second beat if it has none).
fn snare(take: &Taken, bar: i64) -> Result<i64, crate::pattern::time::Refused> {
    for e in &take.music.events {
        let snare = matches!(
            e.what,
            What::Hit {
                drum: Drum::Snare | Drum::Clap,
                vel,
                ..
            } if vel > 0.5
        );
        let step = e.at.times(16)?.floor();
        if snare && step.div_euclid(16) == bar {
            return Ok(step.rem_euclid(16));
        }
    }
    Ok(4)
}

/// The same of a bar of tape cut already: where a snare is read.
fn snare_cut(m: &Music, bar: i64) -> Result<i64, crate::pattern::time::Refused> {
    for e in &m.events {
        let step = e.at.times(16)?;
        let What::Read(r) = &e.what else { continue };
        let here = step.floor().div_euclid(16) == bar && step.den() == 1;
        let own = 16 * r.cue.div_euclid(16) + snare(&r.reel, r.cue.div_euclid(16))?;
        if here && own == r.cue && r.onward() {
            return Ok(step.floor().rem_euclid(16));
        }
    }
    Ok(4)
}

fn tape_bars(call: &Node, source: &Source, words: &[String], here: &Here) -> R<Value> {
    let mut out = Music::default();
    let length = match source {
        Source::Take(t) => t.music.len.0,
        Source::Cut(m) => m.len.0,
    };
    let (from, length) = (here.world.now.floor(), length.floor().max(1));
    for (i, w) in words.iter().enumerate() {
        let bar = (from + i as i64).rem_euclid(length);
        let spelt = match source {
            Source::Take(t) => snare(t, bar).and_then(|snare| {
                let window = |slice: i64, len: Q| {
                    let read = Read::plain(t, 16 * bar + slice, len, here.world.air());
                    Ok(tape::one(read, len, &call.at))
                };
                tape::spelt(w, snare, &window, &call.at)
            }),
            Source::Cut(m) => snare_cut(m, bar).and_then(|snare| {
                let window = |slice: i64, len: Q| {
                    let a = Q::bars(bar).plus(Q::sixteenths(slice))?;
                    let b = a.plus(len)?;
                    // (Round again, past its end.)
                    let mut all = m.slice(a, b.min(m.len.0))?;
                    if b > m.len.0 {
                        all.then(&m.slice(Q::ZERO, b.minus(m.len.0)?)?)?;
                    }
                    Ok(all)
                };
                tape::spelt(w, snare, &window, &call.at)
            }),
        };
        spelt.and_then(|m| out.then(&m)).blame(call)?;
    }
    music(out)
}

/// `(chop amen "abcd efgh ijkl m!mp | ...")`: the take cut by hand, a bar
/// between bars `|`. `a`..`p` its sixteenths, a capital the same backwards,
/// `-` nothing, `_` holds on, `!` its snare twice, `#` a roll climbing over
/// four, `>` the tape stopping over four.
fn chop(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [what, pattern] = operands(call, x, "(chop take \"abcd...\")")?;
    let take = source_of(ev, what, here)?;
    let Value::Text(t) = ev.eval(pattern, here)? else {
        return pattern.fault("a chop is a text");
    };
    let mut words = Vec::new();
    for bar in t.split('|') {
        let w: String = bar.chars().filter(|c| !c.is_whitespace()).collect();
        if w.chars().count() != 16 {
            let n = w.chars().count();
            return pattern.fault(format!("bar {} has {n} letters, not 16", words.len() + 1));
        }
        if let Some(c) = w.chars().find(|c| !super::play::cuts(*c)) {
            return pattern.fault(format!("a chop has no `{c}`"));
        }
        words.push(w);
    }
    tape_bars(call, &take, &words, here)
}

/// `(mangle 1/2 amen)`: the take cut up for as many bars as there are, in
/// fours: a call, its answer, the call again, and an ending. The hotter it
/// is, the more is done to it.
fn mangle(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [amount, what] = operands(call, x, "(mangle amount take)")?;
    let amount = ev.num(amount, here)?.to_f64().clamp(0.0, 1.0);
    let take = source_of(ev, what, here)?;
    // (Each take is cut its own way.)
    let own = match &take {
        Source::Take(t) => t.name.clone(),
        Source::Cut(_) => what.to_string().into(),
    };
    let heat = amount * (0.35 + 0.75 * here.world.heat);
    let n = here.world.bars.floor().max(1);
    ev.making(call, n.unsigned_abs())?;
    let from = here.world.now.floor();
    let song = ev.song.seed;
    let dice = |bar: i64, beat: i64, what: u64| {
        let at = (bar as u64) << 20 | (beat as u64) << 8 | what;
        (seed::mix(seed::mix(song, seed::from_text(&own)), at) >> 40) as f64 / f64::from(1u32 << 24)
    };
    let straight = |beat: i64| -> String {
        ('a'..='p')
            .skip(4 * beat.rem_euclid(4) as usize)
            .take(4)
            .collect()
    };
    let turned = |bar: i64, beat: i64, much: f64| -> String {
        if dice(bar, beat, 1) >= much {
            return straight(beat);
        }
        let other = straight((dice(bar, beat, 2) * 4.0) as i64);
        let first = straight(beat).chars().next().unwrap_or('a');
        match (dice(bar, beat, 3) * 6.0) as i64 {
            0 | 1 => other,
            2 => other.to_uppercase(),
            3 => format!("{first}{first}{first}{first}"),
            4 => format!("{first}-{first}!"),
            _ => format!(
                "{}!{}",
                other.get(..2).unwrap_or("ab"),
                other.get(3..).unwrap_or("d")
            ),
        }
    };
    let words: Vec<String> = (from..from + n)
        .map(|bar| {
            let four = bar - bar.rem_euclid(4);
            // The call stays itself: heard twice, it can be answered.
            let call_: Vec<String> = (0..4)
                .map(|b| {
                    if b == 0 {
                        straight(0)
                    } else {
                        turned(four, b, 0.7 * heat)
                    }
                })
                .collect();
            let half = |k: usize| call_.get(k).cloned().unwrap_or_default();
            let end = |beat: i64| {
                let x = dice(bar, beat, 4);
                match x {
                    x if x < 0.45 * heat => "#___".to_owned(),
                    x if x < 0.75 * heat => ">___".to_owned(),
                    _ => turned(bar, beat, 1.2 * heat),
                }
            };
            match bar.rem_euclid(4) {
                0 | 2 => call_.concat(),
                1 => half(0) + &half(1) + &turned(bar, 2, heat) + &turned(bar, 3, heat),
                _ => half(0) + &turned(bar, 1, heat) + &turned(bar, 2, 1.2 * heat) + &end(3),
            }
        })
        .collect();
    let Value::Music(mut m) = tape_bars(call, &take, &words, here)? else {
        return Ok(Value::Nothing);
    };
    // (Written out as the chop it is, four bars at a time.)
    let mut done = 0;
    while done < words.len() {
        let to_next = 4 - (from + done as i64).rem_euclid(4) as usize;
        let four = words.iter().skip(done).take(to_next);
        let text: Vec<&str> = four.map(String::as_str).collect();
        let wrote = format!("(chop {what} \"{}\")", text.join("|"));
        let (at, len) = (Q::bars(done as i64), Q::bars(text.len() as i64));
        let told = ev.wrote(&call.to_string(), &wrote, at, len, here);
        Rc::make_mut(&mut m).told.extend(told);
        done += text.len();
    }
    Ok(Value::Music(m))
}

// ---- Form --------------------------------------------------------------

/// `(rewrite phrase edit...)`, a line of a section or of the song: the
/// phrase's own source is handed to each edit in turn, and what they give
/// back is the phrase from here to the end of the song (`become` is the other
/// way to change: a call in a loop, which the loop forgets as it ends). An edit is a call waiting for its last
/// operand, `(lifted 2)`; or a phrase that is one; or several, `(then ...)`:
/// so a song may rewrite the way it rewrites itself. `as-written` among them
/// is the phrase as the page has it.
pub fn rewritten(ev: &mut Eval, line: &Node, len: Q, here: &Here) -> R<Vec<Told>> {
    let Some([_, name, edits @ ..]) = line.list() else {
        return line.fault("(rewrite phrase edit...)");
    };
    let (Some(word), false) = (name.word(), edits.is_empty()) else {
        return line.fault("(rewrite phrase edit...)");
    };
    let Some(Value::Phrase(old)) = here.names.get(word) else {
        return name.fault(format!(
            "`{name}` is no phrase: there is nothing to rewrite"
        ));
    };
    let first = super::eval::version_of(&old.0.at)
        .filter(|v| (ev.song.versions.get(*v)).is_some_and(|v| v.phrase == word))
        .and_then(|v| ev.firsts.get(&v).cloned())
        .unwrap_or_else(|| old.0.clone());
    // (A phrase that is only another's name is what that one is.)
    let (mut said, mut far) = (old.0.clone(), 0);
    while let Some(Value::Phrase(p)) = said.word().and_then(|w| here.names.get(w)) {
        said = p.0.clone();
        far += 1;
        if far > 64 {
            return name.fault(format!("`{name}` is only ever another name for itself"));
        }
    }
    // (A sound can be told by name which of its instrument's kinds to be.)
    // (But a word the page defines itself is what the page says it is.)
    let mut kinds = super::sounds::kinds(said.head().or(said.word()).unwrap_or_default());
    kinds.retain(|k| match here.names.get(k.0) {
        Some(Value::Op(op)) => !op.body.first().is_some_and(|b| ev.on_page(&b.at)),
        _ => true,
    });
    let mut all = Vec::new();
    for e in edits {
        edits_in(e, here, (&kinds, 0), &mut all)?;
    }
    // (What it is comes from there, as if it were written here.)
    let mut now = said.clone();
    let a_text = matches!(said.form, Form::Text(_)) || said.head() == Some("join");
    let a_number = matches!(said.form, Form::Num(..));
    for edit in &all {
        // (Home, wherever it has been since.)
        if edit.word() == Some("as-written") {
            now = first.clone();
            continue;
        }
        // (Quoted: it is handed over as it is written, its notes written out.)
        let quoted = line.saying(Form::List(
            vec![line.saying(Form::Word("quote".into())), written_out(&now)].into(),
        ));
        let outer = ev.rewriting.replace(word.into());
        let made = ev.eval(&given_last(edit, quoted), here);
        ev.rewriting = outer;
        now = match made? {
            Value::Code(n) => n,
            // (A text becomes a text, and a number a number; a tune does not.)
            v @ Value::Text(_) if a_text => written(line, v)?,
            v @ Value::Num(_) if a_number => written(line, v)?,
            other => {
                return edit.fault(format!(
                    "an edit gives back an expression, and this gave {}",
                    other.kind()
                ));
            }
        };
        ev.making(line, size(&now))?;
    }
    // (What an edit made is played in the metre the page is.)
    let keep = ev.song.meter.to_f64();
    let now = match super::metre::refitted(&now, &first, keep) {
        Ok(now) => now,
        Err(note) => {
            return line.fault(format!(
                "in this metre there is no time for {note}: it begins after its bar has ended, in {now}"
            ));
        }
    };
    // (A sound goes no further than its instrument, and the page says where it is:
    // or it would stand past the end, and the way back would not be heard.)
    let now = super::turned::to_its_ends(&now);
    // (It stands in a text of its own from here on, all of it: the page has
    // only what it was at first.)
    let nth = ev.song.versions.len();
    // (The very same expression, where it stood: one like it is another.)
    let before = said.list().unwrap_or_default();
    let kept = now.list().unwrap_or_default().iter();
    let kept = kept.filter(|s| before.contains(s)).filter_map(Node::head);
    ev.kept.insert(nth, kept.map(str::to_owned).collect());
    ev.firsts.insert(nth, first);
    let (now, text) = ev.version(&now)?;
    ev.made_of.insert(nth, now.clone());
    let wrote = now.to_string();
    let place = |at: &At| (at.line, at.col);
    // (By where it stands and not by its name: an operator may have a phrase
    // of its own by the same one.)
    let first = match super::eval::version_of(&old.0.at) {
        Some(v) => (ev.song.versions.get(v))
            .filter(|v| v.phrase == word)
            .map(|v| (v.line, v.col)),
        None => (old.0.at.file == ev.page).then(|| place(&old.0.at)),
    };
    let (row, col) = first.unwrap_or_default();
    ev.song.versions.push(super::Version {
        phrase: word.to_owned(),
        from: here.world.now.to_f64() * ev.song.meter.to_f64(),
        line: row,
        col,
        text,
        said: line.to_string(),
        by: place(&line.at),
        within: super::eval::version_of(&line.at).map(|v| v as u32),
    });
    here.names
        .change(word, Value::Phrase(Rc::new((now, old.1.clone()))));
    let outer = ev.site.clone();
    if ev.on_page(&line.at) {
        ev.site = Some(line.at.clone());
    }
    let told = ev.wrote(&line.to_string(), &wrote, Q::ZERO, len, here);
    ev.site = outer;
    let made = |t: Told| Told {
        made: Some(nth),
        ..t
    };
    Ok(told.into_iter().map(made).collect())
}

/// Whether what a phrase says is an edit: a rule, another's name, or a call
/// that still waits for its last operand.
fn an_edit(n: &Node, here: &Here) -> bool {
    let Some([head, given @ ..]) = n.list() else {
        return n.word().is_some();
    };
    let Some(word) = head.word() else {
        return false;
    };
    let op = here.names.under_it(word).or_else(|| here.names.get(word));
    let waits = matches!(op, Some(Value::Op(op)) if !op.rest && given.len() + 1 == op.params.len());
    word == "then" || waits
}

/// The edits an expression names, in order.
fn edits_in(
    e: &Node,
    here: &Here,
    (kinds, deep): (&[(&str, Line)], u32),
    out: &mut Vec<Node>,
) -> R<()> {
    if deep > 16 || out.len() > 64 {
        return e.fault("a rule of rules without end");
    }
    let phrase = match e.word().and_then(|w| here.names.get(w)) {
        Some(Value::Phrase(p)) => Some(p),
        _ => None,
    };
    // (`torn` of a sound that has such a kind, before any word for music; but not
    // before an edit the page itself calls so.)
    if kinds.iter().any(|k| Some(k.0) == e.word())
        && !phrase.as_ref().is_some_and(|p| an_edit(&p.0, here))
    {
        let into = e.saying(Form::Word("turned-into".into()));
        out.push(e.saying(Form::List([into, e.clone()].into())));
        return Ok(());
    }
    // (And `(torn 8)`: that kind in eight bars.)
    if let Some([kind, over]) = e.list()
        && kinds.iter().any(|k| Some(k.0) == kind.word())
        && matches!(over.form, Form::Num(..))
    {
        let into = e.saying(Form::Word("turned-into".into()));
        out.push(e.saying(Form::List([into, kind.clone(), over.clone()].into())));
        return Ok(());
    }
    if let Some(p) = phrase {
        // (A tune called what an edit of a book is called is no edit: that is.)
        let hides = e.word().and_then(|w| here.names.under_it(w)).is_some();
        if !hides || an_edit(&p.0, here) {
            return edits_in(&p.0, here, (kinds, deep + 1), out);
        }
    }
    match e.list() {
        Some([_, parts @ ..]) if e.head() == Some("then") => {
            for p in parts {
                edits_in(p, here, (kinds, deep + 1), out)?;
            }
        }
        _ => out.push(e.clone()),
    }
    Ok(())
}

fn size(n: &Node) -> u64 {
    1 + n.list().map_or(0, |l| l.iter().map(size).sum())
}

/// Whether two expressions are one, wherever they stand. (The word `5` is not
/// the number: a note's own word tells it from a degree.)
fn same(a: &Node, b: &Node) -> bool {
    match (a.list(), b.list()) {
        (Some(a), Some(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        _ => a.form == b.form,
    }
}

/// `(past theme)`: all that a phrase of the page has been, the first thing
/// first and what it is now last, as a written list `(past was was is)`;
/// `(past)`, in an edit, of the phrase being rewritten. So a rule can read what
/// it has done.
fn past(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let name: Rc<str> = match (x, &ev.rewriting) {
        ([n], _) if n.word().is_some() => n.word().unwrap_or_default().into(),
        ([], Some(name)) => name.clone(),
        _ => return call.fault("(past phrase), or (past) where one is being rewritten"),
    };
    let Some(Value::Phrase(now)) = here.names.get(&name) else {
        return call.fault(format!("`{name}` is no phrase: it has no past"));
    };
    // (Told from another of its name by what it was first.)
    let last = super::eval::version_of(&now.0.at);
    let first = last.and_then(|v| ev.firsts.get(&v)).cloned();
    let mut all = vec![call.saying(Form::Word("past".into()))];
    match first {
        None => all.push(followed(&now.0, &now.1)),
        Some(first) => {
            let versions = ev.song.versions.iter().enumerate();
            let own = versions.filter(|(k, v)| {
                v.phrase == *name && ev.firsts.get(k).is_some_and(|f| f.at == first.at)
            });
            let own: Vec<Node> = own
                .filter_map(|(k, _)| ev.made_of.get(&k).cloned())
                .collect();
            all.push(followed(&first, &now.1));
            all.extend(own.iter().map(|n| followed(n, &now.1)));
        }
    }
    Ok(Value::Code(call.saying(Form::List(all.into()))))
}

/// `(furthest bar 1)`: the highest step of a written tune, and `(furthest bar -1)`
/// the lowest, upside down. A rest or a note by its name is no step; of none it is
/// -99.
fn furthest(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [m, side] = operands(call, x, "(furthest tune side)")?;
    let bar = items(ev, call, std::slice::from_ref(m), here)?;
    let side = ev.num(side, here)?;
    let mut most = Q::bars(-99);
    for n in bar.list().unwrap_or_default().iter().skip(1) {
        let what = n.list().and_then(<[Node]>::first).unwrap_or(n);
        if what.word().is_none() {
            most = most.max(ev.num(what, here)?.scale(side).blame(n)?);
        }
    }
    Ok(number(most))
}

/// `(window 1 3 bar)`: the notes of a written tune between two of its beats, one
/// that goes over an edge cut there.
fn window(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [from, to, m] = operands(call, x, "(window from to tune)")?;
    let (from, to) = (ev.num(from, here)?, ev.num(to, here)?);
    let bar = items(ev, call, std::slice::from_ref(m), here)?;
    let bar = written_out(&bar);
    let made = |form| call.saying(form);
    let mut all = vec![made(Form::Word("tune".into()))];
    let mut at = Q::ZERO;
    for n in bar.list().unwrap_or_default().iter().skip(1) {
        let Some([what, beats, ..]) = n.list() else {
            return n.fault("a written note has its beats");
        };
        let end = at.plus(ev.num(beats, here)?).blame(n)?;
        let (starts, ends) = (at.max(from), end.min(to));
        if starts < ends {
            let long = ends.minus(starts).blame(n)?;
            let long = made(Form::Num(long, chance::spelt(long).into()));
            all.push(made(Form::List([what.clone(), long].into())));
        }
        at = end;
    }
    Ok(Value::Code(made(Form::List(all.into()))))
}

/// What a phrase that is another's name stands for.
fn followed(n: &Node, names: &Rc<Names>) -> Node {
    let (mut node, mut names) = (n.clone(), names.clone());
    for _ in 0..64 {
        let Some(Value::Phrase(p)) = node.word().and_then(|w| names.get(w)) else {
            break;
        };
        (node, names) = (p.0.clone(), p.1.clone());
    }
    written_out(&node)
}

/// `(letters "X.x")`: a text taken apart, `(letters "X" "." "x")`; `join` puts
/// it together again.
fn letters(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [text] = operands(call, x, "(letters text)")?;
    let t = match ev.eval(text, here)? {
        Value::Text(t) => t,
        Value::Code(Node {
            form: Form::Text(t),
            ..
        }) => t,
        other => return text.fault(format!("{text} is {}, not a text", other.kind())),
    };
    ev.making(call, t.chars().count() as u64)?;
    let made = |form| call.saying(form);
    let mut all = vec![made(Form::Word("letters".into()))];
    all.extend(t.chars().map(|c| made(Form::Text(c.to_string().into()))));
    Ok(Value::Code(made(Form::List(all.into()))))
}

/// `(item-by-item how written)`: each part of a written list handed to `how`
/// with its place and how many there are, `(how part k n)`, and what it gives
/// back put there: one part, `(several ...)`, or `(none)`.
fn item_by_item(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [how, what] = operands(call, x, "(item-by-item how written)")?;
    let c = items(ev, call, std::slice::from_ref(what), here)?;
    let Some((word, parts)) = c.list().and_then(<[Node]>::split_first) else {
        return call.fault("an empty list has no parts");
    };
    let made = |form| call.saying(form);
    let count = |n: usize| made(Form::Num(Q::bars(n as i64), n.to_string().into()));
    let mut out = vec![word.clone()];
    for (k, part) in parts.iter().enumerate() {
        // (Nobody is asked about a remark, and it is no part of what is made.)
        if matches!(part.form, Form::Remark(_)) {
            continue;
        }
        let quoted = made(Form::List(
            vec![made(Form::Word("quote".into())), part.clone()].into(),
        ));
        let asked = made(Form::List(
            vec![how.clone(), quoted, count(k + 1), count(parts.len())].into(),
        ));
        let n = match ev.eval(&asked, here)? {
            Value::Code(n) => n,
            v @ (Value::Text(_) | Value::Num(_)) => written(how, v)?,
            _ => return how.fault("this should give back a written part"),
        };
        match (n.head(), n.list()) {
            (Some("several" | "none"), Some([_, more @ ..])) => out.extend(more.iter().cloned()),
            _ => out.push(n),
        }
    }
    if out.len() < 2 {
        return call.fault(format!("that would leave nothing of {c}"));
    }
    Ok(Value::Code(c.saying(Form::List(out.into()))))
}

/// `(restruck 'turn 3 "X--x--x-")`: a string of steps struck otherwise. `turn`
/// moves the strokes so many steps on, bar by bar, round one on the first; `add` strikes so many
/// empty steps of each bar, as far from the others as it can; `drop` leaves
/// out so many, the soft ones first and never the first of all; `back` plays
/// each bar from its end, one on the first staying there. A `~` that has nothing
/// left to lean on is a stroke.
fn restruck(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [how, n, text] = operands(call, x, "(restruck how n steps)")?;
    let Value::Code(verb) = ev.eval(how, here)? else {
        return how.fault("how is a word: 'turn, 'add, 'drop or 'back");
    };
    let n = ev.whole(n, here)?;
    let Value::Text(t) = ev.eval(text, here)? else {
        return text.fault("steps are a text");
    };
    let struck = |c: char| matches!(c, 'X' | 'x' | 'o' | '~');
    let mut bars: Vec<Vec<char>> = t.split('|').map(|b| b.chars().collect()).collect();
    for (k, bar) in bars.iter_mut().enumerate() {
        let len = bar.len();
        if len == 0 {
            continue;
        }
        match verb.word() {
            // (Whoever is on the one stays there, and the rest goes round it.)
            Some(way @ ("turn" | "back")) => {
                let from = usize::from(bar.first().copied().is_some_and(struck));
                let Some(rest) = bar.get_mut(from..).filter(|r| !r.is_empty()) else {
                    continue;
                };
                if way == "back" {
                    rest.reverse();
                } else {
                    rest.rotate_right(n.rem_euclid(rest.len() as i64) as usize);
                }
            }
            Some("add") => {
                for _ in 0..n.clamp(0, 16) {
                    let far = |i: usize| {
                        (1..=len)
                            .find(|d| {
                                let near = |j: usize| bar.get(j % len).copied().is_some_and(struck);
                                near(i + d) || near(i + len - d)
                            })
                            .unwrap_or(len)
                    };
                    let empty = (0..len).filter(|i| bar.get(*i).is_some_and(|c| !struck(*c)));
                    // (Of those as far, one off the beat.)
                    let Some(i) = empty.max_by_key(|i| (far(*i), i % 4 != 0, i % 2 == 0, *i))
                    else {
                        break;
                    };
                    if let Some(c) = bar.get_mut(i) {
                        *c = 'x';
                    }
                }
            }
            Some("drop") => {
                for _ in 0..n.clamp(0, 16) {
                    let first = |i: usize| k == 0 && i == 0;
                    let soft = |c: char| match c {
                        'o' => 0,
                        'x' | '~' => 1,
                        _ => 2,
                    };
                    let gone = (bar.iter().enumerate())
                        .filter(|(i, c)| struck(**c) && !first(*i))
                        .min_by_key(|(i, c)| (soft(**c), std::cmp::Reverse(*i)))
                        .map(|(i, _)| i);
                    if let Some(c) = gone.and_then(|i| bar.get_mut(i)) {
                        *c = '-';
                    }
                }
            }
            _ => return how.fault("steps are struck otherwise by turn, add, drop or back"),
        }
    }
    let mut rings = false;
    for c in bars.iter_mut().flatten() {
        match *c {
            '~' if !rings => (*c, rings) = ('x', true),
            'X' | 'x' | 'o' | '=' => rings = true,
            '.' => rings = false,
            _ => {}
        }
    }
    let text: Vec<String> = bars.into_iter().map(|b| b.into_iter().collect()).collect();
    Ok(Value::Text(text.join("|").into()))
}

/// How a section goes from one rewriting in it to the next.
struct Way {
    from: Q,
    to: Q,
    place: Here,
    /// Each of its lines, played as if all of the section were so.
    played: Vec<Rc<Music>>,
}

/// The k-th line of a section over what there is of it, each way it goes
/// heard for its own bars: who is not changed by a rewriting plays on.
fn changing(all: &mut Music, ways: &[Way], k: usize) -> Result<(), crate::pattern::time::Refused> {
    let line = |w: &Way| w.played.get(k).cloned();
    let mut rest = ways;
    while let Some((first, more)) = rest.split_first() {
        let Some(m) = line(first) else {
            break;
        };
        let same = |w: &&Way| line(w).is_some_and(|o| *o == *m);
        let on = more.iter().take_while(same).count();
        let (_, after) = more.split_at(on);
        match after.first() {
            None if first.from == Q::ZERO => all.over(&m, Q::ZERO)?,
            next => {
                let to = next.map_or(m.len.0, |w| w.from).min(m.len.0);
                if first.from < to {
                    all.over(&m.through(first.from, to)?, first.from)?;
                }
            }
        }
        rest = after;
    }
    Ok(())
}

/// The rewriting a section's line is, and at which of its bars it is done:
/// `(rewrite ...)` before anyone plays, `(at 5 (rewrite ...))` as the fifth
/// begins, `(every 2 (rewrite ...))` each time two have gone by, one or
/// several of them. None if the line is another.
fn rewriting_in(ev: &mut Eval, l: &Node, len: Q, here: &Here) -> R<Option<(Vec<Node>, Vec<Q>)>> {
    if l.head() == Some("rewrite") {
        return Ok(Some((vec![l.clone()], vec![Q::ZERO])));
    }
    let (Some("at" | "every"), Some([word, n, edits @ ..])) = (l.head(), l.list()) else {
        return Ok(None);
    };
    let rewrites = |e: &&Node| e.head() == Some("rewrite");
    if edits.is_empty() || edits.iter().filter(rewrites).count() < edits.len() {
        return Ok(None);
    }
    let by = ev.num(n, here)?;
    if word.word() == Some("at") {
        let from = by.minus(Q::BAR).blame(l)?;
        if from < Q::ZERO || from >= len {
            return n.fault("that is not a bar of this section");
        }
        return Ok(Some((edits.to_vec(), vec![from])));
    }
    if by < Q::BAR {
        return n.fault("a rewriting every bar is as many as there can be");
    }
    let mut times = Vec::new();
    let mut at = by;
    while at < len {
        times.push(at);
        at = at.plus(by).blame(l)?;
    }
    Ok(Some((edits.to_vec(), times)))
}

/// A section's place on the chords it stands on, if it says any: worked out
/// before anyone plays.
fn stood_on(ev: &mut Eval, over: Option<&Node>, there: &Here) -> R<Here> {
    let Some(over) = over else {
        return Ok(there.clone());
    };
    let [_, chords @ ..] = over.list().unwrap_or_default() else {
        return over.fault("(over chords)");
    };
    let Value::Music(m) = looped(ev, over, chords, there)? else {
        return over.fault("a section stands on chords");
    };
    let w = &there.world;
    let ground = super::ground::Ground::of(&m, w.now, w.key, w.mode).blame(over)?;
    Ok(changed(there, |w| w.ground = Some(Rc::new(ground))))
}

/// `(echoes 3/8)`, `(echoes 3/4 0.6)`: so many beats apart, and so much of each comes
/// back again. (Never so much that it does not die away.)
///   An echo belongs in the tune's gaps, not on its peaks: triplets under a quick tune
/// chatter, and what comes a beat and a half late lags behind. Three quarters of a beat
/// is what a song has if it says nothing, and good for most. `(echoes 1 0.75)` under long
/// notes was liked in a clip and not in the song: at 140 beats a minute it rings for ten
/// seconds, over every breath and into the next chord, and on when the song is over. (By a
/// listener, blind: so an echo is judged on the whole song.)
///   One of a player's own is for a tune with gaps too, where it sits beside the tune. Not
/// for a held line that changes its pitch: it thickens the note, and carries the old one
/// over the change. (Heard twice, the same way both times.)
pub fn echoes(ev: &mut Eval, l: &Node, there: &Here) -> R<(f64, f32)> {
    let (x, back) = match l.list() {
        Some([_, x]) => (x, None),
        Some([_, x, back]) => (x, Some(back)),
        _ => return l.fault("(echoes beats how-much-comes-back)"),
    };
    let beats = ev.num(x, there)?.to_f64();
    let most = f64::from(dsp::delay::LONGEST) * f64::from(ev.song.bpm) / 60.0;
    if !(0.125..=most).contains(&beats) {
        return x.fault(format!(
            "at {} beats a minute an echo comes after 1/8 of a beat to {:.1} beats, not {x}",
            ev.song.bpm,
            (10.0 * most).floor() / 10.0
        ));
    }
    let Some(back) = back else {
        return Ok((beats, 0.35));
    };
    let much = ev.num(back, there)?.to_f64();
    if !(0.0..=0.85).contains(&much) {
        return back.fault(format!(
            "of an echo 0 to 0.85 comes back, or it never ends; not {back}"
        ));
    }
    Ok((beats, much as f32))
}

/// The paces a scene can have over the song's own clock: strokes that fall on its
/// sixteenths, or on the triplets between them.
const PACES: [(i64, i64); 7] = [(1, 2), (2, 3), (3, 4), (1, 1), (4, 3), (3, 2), (2, 1)];

/// How fast a scene of so many bars goes, against the song: `(pace 1/2)`.
fn paced_by(ev: &mut Eval, says: &[Node], len: Q, there: &Here) -> R<Q> {
    let ratio = |(a, b): (i64, i64)| Q::bars(a).over(Q::bars(b));
    if let Some(l) = says.iter().find(|l| l.head() == Some("bpm")) {
        let Some([_, x]) = l.list() else {
            return l.fault("a tempo is the song's: a scene has a (pace 1/2) over it");
        };
        let asked = ev.num(x, there)?.to_f64() / f64::from(ev.song.bpm.max(1));
        let far = |p: &(i64, i64)| (asked.max(1e-3) * p.1 as f64 / p.0 as f64).ln().abs();
        let near = PACES.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
        let near = near.map_or(Ok(Q::BAR), |p| ratio(*p)).blame(l)?;
        return l.fault(format!(
            "a song has one tempo; a scene goes faster or slower over it: (pace {}) is the nearest",
            chance::spelt(near)
        ));
    }
    let mut paces = says.iter().filter(|l| l.head() == Some("pace"));
    let Some(l) = paces.next() else {
        return Ok(Q::BAR);
    };
    if let Some(two) = paces.next() {
        return two.fault("a scene says `pace` once");
    }
    let Some([_, x]) = l.list() else {
        return l.fault("(pace 1/2)");
    };
    let speed = ev.num(x, there)?;
    if !PACES.iter().any(|p| ratio(*p).is_ok_and(|r| r == speed)) {
        return x.fault(format!(
            "a scene's pace is 1/2, 2/3, 3/4, 4/3, 3/2 or 2, not {x}"
        ));
    }
    let own = len.scale(speed).blame(l)?;
    if own.den() != 1 {
        return l.fault(format!(
            "at this pace {} bars are {} of its own: give it a number of bars that {} goes into",
            chance::spelt(len),
            chance::spelt(own),
            speed.den()
        ));
    }
    Ok(speed)
}

/// `(section 16 full lines...)`: its lines all at once, over 16 bars.
fn section(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let wanted = ev.wanted.take();
    let ([n, role], lines) = leading(call, x, "(section bars role lines...)")?;
    let len = Q::bars(ev.whole(n, here)?);
    if len <= Q::ZERO || len > Q::bars(super::play::LONGEST) {
        return n.fault("a section has from 1 bar to the longest song's");
    }
    let Some((name, heat)) = role.word().and_then(super::play::role) else {
        return role.fault(format!(
            "no such kind of section `{role}`; there are open, quiet, rise, still, full, close"
        ));
    };
    let there = changed(here, |w| {
        (w.bars, w.pass) = (len, 0);
        w.heat = heat;
    });
    // (`(section 16 full 0.8 ...)`: as hot as it says.)
    let (there, lines, heat) = match lines {
        [
            Node {
                form: Form::Num(q, _),
                ..
            },
            rest @ ..,
        ] => {
            let heat = q.to_f64().clamp(0.0, 1.0);
            (changed(&there, |w| w.heat = heat), rest, heat)
        }
        _ => (there, lines, heat),
    };
    // (`(louder 3)`: all of it, on its way into the master; `(swing 62)`: all who swing.
    // `(pace 1/2)`: all of it half as fast, over the song's own clock.)
    let (says, lines): (Vec<Node>, Vec<Node>) =
        (lines.iter().cloned()).partition(|l| match (l.head(), l.list()) {
            (Some("louder" | "swing" | "bpm" | "echoes"), _) => true,
            // (With music in it, it is a line of its own.)
            (Some("pace"), Some([_, x])) => x.list().is_none(),
            _ => false,
        });
    let mut own = |word: &str, (least, most): (f64, f64)| -> R<Option<f64>> {
        let mut of = says.iter().filter(|l| l.head() == Some(word));
        let Some(one) = of.next() else {
            return Ok(None);
        };
        if let Some(two) = of.next() {
            return two.fault(format!("a scene says `{word}` once"));
        }
        let Some([_, x]) = one.list() else {
            return one.fault(format!("({word} how-much)"));
        };
        let by = ev.num(x, &there)?.to_f64();
        if !(least..=most).contains(&by) {
            return x.fault(format!(
                "a scene's {word} goes from {least} to {most}, not {by}"
            ));
        }
        Ok(Some(by))
    };
    let louder = own("louder", (-24.0, 6.0))?.unwrap_or(0.0) as f32;
    let swing = own("swing", (50.0, 75.0))?;
    let speed = paced_by(ev, &says, len, &there)?;
    let mut of = says.iter().filter(|l| l.head() == Some("echoes"));
    let echo = match (of.next(), of.next()) {
        (_, Some(two)) => return two.fault("a scene says `echoes` once"),
        (Some(l), None) => Some(echoes(ev, l, &there)?),
        (None, None) => None,
    };
    // (It is worked out in bars of its own, and stretched when all is played.)
    let whole = len;
    let len = len.scale(speed).blame(call)?;
    let there = changed(&there, |w| (w.swing, w.bars) = (swing, len));
    // (What it has rewritten is so before anyone plays, and stays so.)
    let mut changes: std::collections::BTreeMap<Q, Vec<Node>> = Default::default();
    changes.insert(Q::ZERO, Vec::new());
    let mut rewritings = 0;
    let first_round = ev.first_round;
    let mut kept = Vec::new();
    for l in &lines {
        match rewriting_in(ev, l, len, &there)? {
            Some((lines, times)) => {
                rewritings += lines.len() * times.len();
                if rewritings > 64 {
                    return l.fault("more than 64 rewritings in one section");
                }
                for at in times.into_iter().filter(|t| !first_round || *t == Q::ZERO) {
                    changes.entry(at).or_default().extend(lines.iter().cloned());
                }
            }
            None => kept.push(l.clone()),
        }
    }
    let (stands, lines): (Vec<Node>, Vec<Node>) =
        (kept.into_iter()).partition(|l| l.head() == Some("over"));
    if let [_, two, ..] = &*stands {
        return two.fault("a section stands on one thing");
    }
    // (Everybody is in it, and whoever listens hears them; these are played.)
    let all_lines = lines;
    let lines: Vec<Node> = match wanted {
        Some(who) => (all_lines.iter())
            .filter(|l| is_wanted(l, &who, &ev.song.players))
            .cloned()
            .collect(),
        None => all_lines.clone(),
    };
    let mut rewrote = std::mem::take(&mut ev.between);
    let mut ways: Vec<Way> = Vec::new();
    let mut times = changes.keys().copied().skip(1).collect::<Vec<Q>>();
    times.push(len);
    for (nth, ((from, edits), to)) in changes.iter().zip(times).enumerate() {
        let long = to.minus(*from).blame(call)?;
        let when = there.world.now.plus(from.over(speed).blame(call)?);
        let when = when.blame(call)?;
        let now = changed(&later(call, &there, *from)?, |w| {
            (w.pass, w.now) = (nth as i64, when);
        });
        for l in edits {
            // (An edit can listen to who plays here, as they are before it.)
            let place = ways.last().map_or(&there, |w| &w.place);
            let outer = ev.section.replace(Section::of(&all_lines, place));
            let told = rewritten(ev, l, long, &now);
            ev.section = outer;
            rewrote.extend((told?.into_iter()).map(|t| Told { at: *from, ..t }));
        }
        let place = stood_on(ev, stands.first(), &there)?;
        let outer = ev.section.replace(Section::of(&all_lines, &place));
        let mut played = Vec::with_capacity(lines.len());
        let mut wrong = None;
        for l in &lines {
            match ev.music(l, &place) {
                Ok(m) => played.push(m),
                Err(e) => {
                    wrong = Some(e);
                    break;
                }
            }
        }
        ev.section = outer;
        if let Some(e) = wrong {
            return Err(e);
        }
        let begun = there.world.now;
        let bar = |at: Q| begun.plus(at.over(speed).blame(call)?).blame(call);
        ev.keep(Stretch {
            from: bar(*from)?,
            to: bar(to)?,
            begun,
            lines: match speed == Q::BAR {
                true => played.clone(),
                false => (played.iter())
                    .map(|m| Ok(Rc::new(m.paced(&[(Q::ZERO, speed)]).blame(call)?)))
                    .collect::<R<_>>()?,
            },
        });
        ways.push(Way {
            from: *from,
            to,
            place,
            played,
        });
    }
    // (What was rewritten before it began is told for as long as the rest of
    // what it begins with.)
    let first = ways.first().map_or(len, |w| w.to);
    for t in rewrote.iter_mut().filter(|t| t.len <= Q::ZERO) {
        t.len = first;
    }
    let mut all = Music::default();
    for (k, l) in lines.iter().enumerate() {
        changing(&mut all, &ways, k).blame(l)?;
    }
    all = all.slice(Q::ZERO, len).blame(call)?;
    all.told.extend(rewrote);
    leave(&mut all).blame(call)?;
    if role.word() == Some("rise") {
        swell(&mut all);
    }
    trade(&mut all, &ev.song.players, there.world.now).blame(call)?;
    // (And it is written down, for whoever reads the song.)
    let mut chords: Vec<(super::ground::Chord, Q)> = Vec::new();
    for w in &ways {
        let Some(ground) = &w.place.world.ground else {
            continue;
        };
        let mut own = ground.chords.iter().peekable();
        while let Some(c) = own.next() {
            let end = own.peek().map_or(len, |n| n.at);
            if ways.len() == 1 {
                chords.push((*c, end));
                continue;
            }
            let (at, end) = (c.at.max(w.from), end.min(w.to));
            match chords.last_mut() {
                _ if at >= end => {}
                // (The same chord going on.)
                Some((was, to)) if *to == at && at > c.at && was.tones == c.tones => *to = end,
                _ => chords.push((super::ground::Chord { at, ..*c }, end)),
            }
        }
    }
    for (c, end) in chords {
        all.events.push(Event {
            at: c.at,
            len: end.minus(c.at).blame(call)?,
            part: None,
            what: What::Stands(c),
            by: call.at.clone(),
            light: None,
            line: None,
            pull: Pull::Settles,
        });
    }
    if speed != Q::BAR {
        all = all.paced(&[(Q::ZERO, speed)]).blame(call)?;
    }
    all.events.insert(
        0,
        Event {
            at: Q::ZERO,
            len: whole,
            part: None,
            what: What::Section {
                role: name.into(),
                heat: heat as f32,
                louder,
                swing,
                echoes: echo,
            },
            by: call.at.clone(),
            light: None,
            line: None,
            pull: Pull::Settles,
        },
    );
    music(all)
}

/// Two drummers do not play at once: they trade half bars, by the fairest
/// taking of turns there is (Thue and Morse's), which never goes three times
/// round the same way. One alone plays on.
fn trade(
    all: &mut Music,
    players: &[super::play::Player],
    now: Q,
) -> Result<(), crate::pattern::time::Refused> {
    // (Who has the whole kit to play, kick and all: a hand on the hats is
    // in nobody's way.)
    let whole = |name: &Rc<str>| {
        all.events.iter().any(|e| {
            let kick = matches!(
                e.what,
                What::Read(_)
                    | What::Hit {
                        drum: Drum::Kick,
                        ..
                    }
            );
            kick && e.part.as_ref() == Some(name)
        })
    };
    let kits: Vec<Rc<str>> = (players.iter())
        .filter(|p| p.sits_at_a_kit() && whole(&p.name))
        .map(|p| p.name.clone())
        .collect();
    let half = |at: Q| (at.to_f64() * 2.0 + 1e-6).floor() as i64;
    let begun = half(now);
    let plays = |e: &Event| {
        e.part
            .as_ref()
            .and_then(|p| kits.iter().position(|k| k == p))
    };
    let sounds = |e: &Event| match &e.what {
        What::Hit { .. } => vec![half(e.at)],
        What::Read(_) => {
            let end = e.at.to_f64() + e.len.to_f64();
            (half(e.at)..)
                .take_while(|h| (*h as f64) / 2.0 < end - 1e-6)
                .collect()
        }
        _ => Vec::new(),
    };
    let mut there: std::collections::BTreeMap<i64, std::collections::BTreeSet<usize>> =
        std::collections::BTreeMap::new();
    for e in &all.events {
        if let Some(k) = plays(e) {
            for h in sounds(e) {
                there.entry(h).or_default().insert(k);
            }
        }
    }
    // (Whose turn a half bar is, where more than one would play it.)
    let turn = |h: i64| {
        let who = there.get(&h)?;
        let nth = (h + begun).unsigned_abs().count_ones() as usize % who.len().max(1);
        (who.len() > 1)
            .then(|| who.iter().nth(nth).copied())
            .flatten()
    };
    let yields = |h: i64, k: usize| turn(h).is_some_and(|t| t != k);
    let mut kept = Vec::with_capacity(all.events.len());
    for e in &all.events {
        match (&e.what, plays(e)) {
            (What::Hit { .. }, Some(k)) if yields(half(e.at), k) => {}
            // (A tape goes on under the other's half bar, and is heard again
            // from where it has got to.)
            (What::Read(_), Some(k)) => {
                for h in sounds(e) {
                    let from = Q::bars(h).over(Q::bars(2))?;
                    let to = from.plus(Q::ratio::<1, 2>())?;
                    if !yields(h, k) {
                        kept.extend(e.within(from, to)?);
                    }
                }
            }
            _ => kept.push(e.clone()),
        }
    }
    all.events = kept;
    Ok(())
}
