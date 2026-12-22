//! The operators that cannot be written in the language itself. Each gets
//! its operands unplayed, as the language's own operators may.

use super::chance;
use super::eval::{Eval, Here, Names, Op, Param, R, SETTINGS, Value, changed, later, refused};
use super::music::{Event, Length, Music, Taken, What};
use super::read::{Form, Node};
use crate::pattern::time::Q;
use crate::pattern::tower::Scale;
use std::rc::Rc;
use synth::instruments::node::Drum;

pub type Prim = fn(&mut Eval, &Node, &[Node], &Here) -> R<Value>;

const PRIMS: &[(&str, Prim)] = &[
    // The language.
    ("op", op),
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
    ("dice", |ev, c, x, _| {
        none(c, x)?;
        Ok(number(chance::fine(ev.draw(c))))
    }),
    ("between", between),
    ("pick", pick),
    ("hire", hire),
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
    ("infinity", infinity),
    ("unfold", unfold),
    ("title", title),
    ("invent", invent),
    // Expressions, taken apart unplayed.
    ("source", source),
    ("head", |ev, c, x, h| part_of(ev, c, x, h, |l| l.get(..1))),
    ("tail", |ev, c, x, h| part_of(ev, c, x, h, |l| l.get(1..))),
    ("but-last", |ev, c, x, h| {
        part_of(ev, c, x, h, |l| l.get(..l.len().saturating_sub(1)))
    }),
    ("nth", nth),
    ("count", count),
    ("override", override_lines),
    // Numbers.
    ("+", |ev, c, x, h| fold(ev, c, x, h, |a, b| a.plus(b))),
    ("-", |ev, c, x, h| fold(ev, c, x, h, |a, b| a.minus(b))),
    ("*", |ev, c, x, h| fold(ev, c, x, h, |a, b| a.scale(b))),
    ("/", |ev, c, x, h| fold(ev, c, x, h, |a, b| a.over(b))),
    ("mod", |ev, c, x, h| {
        fold(ev, c, x, h, |a, b| a.minus(b.times(a.over(b)?.floor())?))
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
    ("rise", |ev, c, x, h| sweep(ev, c, x, h, true)),
    ("fall", |ev, c, x, h| sweep(ev, c, x, h, false)),
    ("seq", |ev, _, x, h| music(ev.in_turn(x, h)?)),
    ("par", |ev, _, x, h| music(ev.together(x, h)?)),
    ("hold", hold),
    ("loop", looped),
    ("share", share),
    ("at", at),
    ("last", last),
    ("every", every),
    ("after", after),
    ("take", |ev, c, x, h| {
        cut_at(ev, c, x, h, |m, n| m.lasting(n)?.slice(Q::ZERO, n))
    }),
    ("skip", |ev, c, x, h| {
        cut_at(ev, c, x, h, |m, n| m.slice(n, m.len.0))
    }),
    ("stretch", |ev, c, x, h| {
        cut_at(ev, c, x, h, |m, by| m.stretch(by))
    }),
    ("transpose", |ev, c, x, h| {
        cut_at(ev, c, x, h, |m, by| {
            Ok(m.pitched(|p| p + by.to_f64() as f32))
        })
    }),
    ("backwards", |ev, c, x, h| {
        let m = ev.in_turn(x, h)?;
        music(m.backwards().map_err(|e| refused(c, e))?)
    }),
    ("mirror", |ev, _, x, h| {
        let m = ev.in_turn(x, h)?;
        let axis = m.first_pitch().unwrap_or(0.0);
        music(m.pitched(|p| 2.0 * axis - p))
    }),
    ("pulse", pulse),
    ("bend", bend),
    ("roots", roots),
    ("arp", arp),
    ("recoil", recoil),
    ("quake", quake),
    ("tonnetz", tonnetz),
    ("pedal", pedal),
    ("attune", attune),
    ("chop", chop),
    ("mangle", mangle),
    // The song.
    ("section", section),
    ("song", super::play::song),
];

pub fn named(w: &str) -> Option<Prim> {
    PRIMS.iter().find(|(n, _)| *n == w).map(|(_, p)| *p)
}

pub fn words() -> impl Iterator<Item = &'static str> {
    PRIMS.iter().map(|(n, _)| *n)
}

fn music(m: Music) -> R<Value> {
    Ok(Value::Music(Rc::new(m)))
}

/// Beats as bars.
pub fn bars(node: &Node, beats: Q) -> R<Q> {
    beats.over(Q::bars(4)).map_err(|e| refused(node, e))
}

fn one(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Q> {
    match x {
        [n] => ev.num(n, here),
        _ => call.fault("this takes one number"),
    }
}

// ---- The language ------------------------------------------------------

/// `(op name (played 'unplayed ...rest) here body...)`
fn op(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [name, params, place, body @ ..] = x else {
        return call.fault("(op name (operands) here body...)");
    };
    let (Some(name), Some(params), Some(place)) = (name.word(), params.list(), place.word()) else {
        return call.fault("(op name (operands) here body...)");
    };
    ev.fresh(call, name)?;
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
    let op = Op {
        params: all,
        rest,
        here: place.into(),
        body: body.to_vec(),
        names: here.names.clone(),
    };
    ev.define(name, Value::Op(Rc::new(op)), here);
    Ok(Value::Nothing)
}

/// `(phrase name music...)`: played anew wherever its name is said.
fn phrase(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [name, body @ ..] = x else {
        return call.fault("(phrase name music...)");
    };
    let (Some(name), false) = (name.word(), body.is_empty()) else {
        return call.fault("(phrase name music...)");
    };
    ev.fresh(call, name)?;
    let node = match body {
        [only] => only.clone(),
        _ => {
            let mut all = vec![Node {
                at: call.at.clone(),
                form: Form::Word("seq".into()),
            }];
            all.extend(body.iter().cloned());
            Node {
                at: call.at.clone(),
                form: Form::List(all.into()),
            }
        }
    };
    let v = Value::Phrase(Rc::new((node, here.names.clone())));
    ev.define(name, v, here);
    Ok(Value::Nothing)
}

/// `(let name value)`, in the operator it stands in.
fn bind(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [name, v] = x else {
        return call.fault("(let name value)");
    };
    let Some(name) = name.word() else {
        return name.fault(format!("{name} is not a name"));
    };
    ev.fresh(call, name)?;
    let v = ev.eval(v, here)?;
    here.names.set(name.into(), v);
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
    let [what, there] = x else {
        return call.fault("(eval expression place)");
    };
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
    let mut out = Vec::new();
    for i in items {
        if let ("splice", Some([_, x])) = (i.head().unwrap_or(""), i.list()) {
            match ev.eval(x, here)? {
                Value::List(l) => {
                    for v in l.iter() {
                        out.push(written(x, v.clone())?);
                    }
                }
                // (What a written list has after its own word.)
                Value::Code(c) if c.list().is_some() => {
                    out.extend(c.list().unwrap_or_default().iter().skip(1).cloned());
                }
                other => return x.fault(format!("{x} is {}, not a list", other.kind())),
            }
        } else {
            out.push(filled(ev, i, here)?);
        }
    }
    Ok(Node {
        at: n.at.clone(),
        form: Form::List(out.into()),
    })
}

/// A value as it would be written.
fn written(at: &Node, v: Value) -> R<Node> {
    let form = match v {
        Value::Code(n) => return Ok(n),
        Value::Num(q) => Form::Num(q, chance::spelt(q).into()),
        Value::Text(t) => Form::Text(t),
        Value::Player(p) => Form::Word(p),
        other => {
            return at.fault(format!("{} cannot be written down", other.kind()));
        }
    };
    Ok(Node {
        at: at.at.clone(),
        form,
    })
}

/// `(step code place)`: what an operator has just written, played there,
/// and the page told.
fn step(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [code, there] = x else {
        return call.fault("(step code place)");
    };
    let there = place(ev, there, here)?;
    let Value::Code(code) = ev.eval(code, here)? else {
        return code.fault("a step is to an expression");
    };
    let said = ev.said.last().cloned().unwrap_or_default();
    ev.said.push(code.to_string());
    let v = ev.eval(&code, &there);
    ev.said.pop();
    match v? {
        Value::Music(mut m) => {
            let told = ev.wrote(&said, &code.to_string(), Q::ZERO, m.len.0, &there);
            Rc::make_mut(&mut m).told.splice(0..0, told);
            Ok(Value::Music(m))
        }
        v => Ok(v),
    }
}

/// `(become code)`: next time round, that stands where this call stood.
fn becomes(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [code] = x else {
        return call.fault("(become code)");
    };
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
    let [name, n, what] = x else {
        return call.fault("(each name count code)");
    };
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

/// `(join 'drowned 'signal)`: `drowned-signal`.
fn join(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let mut all = Vec::new();
    for n in x {
        match ev.eval(n, here)? {
            Value::Code(c) => all.push(c.to_string()),
            other => return n.fault(format!("{n} is {}, not a word", other.kind())),
        }
    }
    Ok(Value::Code(Node {
        at: call.at.clone(),
        form: Form::Word(all.join("-").into()),
    }))
}

// ---- Chance ------------------------------------------------------------

fn number(q: Q) -> Value {
    Value::Num(q)
}

fn none(call: &Node, x: &[Node]) -> R<()> {
    if x.is_empty() {
        Ok(())
    } else {
        call.fault("this takes nothing")
    }
}

/// `(between 3 7)`: a whole number, either end among them.
fn between(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [a, b] = x else {
        return call.fault("(between least most)");
    };
    let (a, b) = (ev.whole(a, here)?, ev.whole(b, here)?);
    let n = (b - a + 1).max(1);
    Ok(number(Q::bars(a + (ev.draw(call) * n as f64) as i64)))
}

/// `(pick a b c)`: one of them; only that one is looked at.
fn pick(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let k = (ev.draw(call) * x.len() as f64) as usize;
    match x.get(k) {
        Some(n) => ev.eval(n, here),
        None => call.fault("a pick of nothing"),
    }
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

/// `(infinity 21 16 1/2)`: sixteen notes of the infinity series from its
/// 21st, half a beat each, as a tune: a degree a step.
fn infinity(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [from, notes, beats] = x else {
        return call.fault("(infinity from notes beats)");
    };
    let from = ev.whole(from, here)?.max(0) as u64;
    let notes = ev.whole(notes, here)?.clamp(1, 256) as u64;
    let beats = written(beats, Value::Num(ev.num(beats, here)?))?;
    let mut out = vec![Node {
        at: call.at.clone(),
        form: Form::Word("tune".into()),
    }];
    let list = |items: Vec<Node>| Node {
        at: call.at.clone(),
        form: Form::List(items.into()),
    };
    for n in from..from + notes {
        // (Folded into what can be sung, by reflection.)
        let d = (chance::infinity(n) + 3).rem_euclid(24);
        let d = if d > 12 { 24 - d } else { d } - 1;
        let d = written(call, Value::Num(Q::bars(d)))?;
        out.push(list(vec![d, beats.clone()]));
    }
    Ok(Value::Code(list(out)))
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
        (Some(a), Some(b)) => Ok(Value::Code(Node {
            at: call.at.clone(),
            form: Form::Word(format!("{a}-{b}").into()),
        })),
        _ => call.fault("a title of no words"),
    }
}

/// How many ways a line has of being said in one song.
const WAYS: usize = 3;

/// `(unfold 88 4 8 (0.2 lead way way...) ...)`: about so many bars of
/// sections, short and long ones of these lengths, over those lines, each
/// with the heat it comes in at and the ways it can be said, of which a song
/// takes three, the first always among them. A first line
/// `(walk (shift flip)...)` gives the song switch-ups: each section is the
/// one before moved by one of them, and the last is home again.
fn unfold(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [bars, short, long, lines @ ..] = x else {
        return call.fault("(unfold bars short long lines...)");
    };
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
    let bars = ev.whole(bars, here)?.clamp(8, 1_000);
    let (short, long) = (ev.whole(short, here)?.max(1), ev.whole(long, here)?.max(1));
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
        // (A song has its own few of them: the first, which makes the line
        // what it is, and others the next song has not.)
        while said.len() > WAYS {
            let k = 1 + (ev.draw_as(&name.to_string()) * (said.len() - 1) as f64) as usize;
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
    for s in super::unfold::unfold(bars, (short, long), &voices, turn, seed, &gens) {
        for n in super::read::read(&call.at.file, &s)? {
            out.push(Value::Code(n));
        }
    }
    Ok(Value::List(Rc::new(out)))
}

/// `(invent '(chords ...))`: a tune over those chords, written down: a cell
/// of two bars, said, said again on the next chords, broken off, and
/// brought home.
fn invent(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [c] = x else {
        return call.fault("(invent chords)");
    };
    let Value::Code(c) = ev.eval(c, here)? else {
        return c.fault("a tune is invented over written chords");
    };
    let mut roots = Vec::new();
    if c.head() == Some("tonnetz") {
        let params = tonnetz_params_from_node(ev, &c, here)?;
        let steps = here.world.mode.steps();
        for bar in super::harmony::bars(params, 8) {
            let pc = i32::from(bar.triad.root_pc());
            let deg = steps
                .iter()
                .enumerate()
                .min_by_key(|(_, s)| {
                    let d = (pc - **s).rem_euclid(12);
                    d.min(12 - d)
                })
                .map_or(1, |(i, _)| i as i64 + 1);
            roots.push(deg);
        }
    } else {
        for ch in c.list().unwrap_or_default().iter().skip(1) {
            let Some([d, n, ..]) = ch.list() else {
                return ch.fault("a chord is (degree bars)");
            };
            for _ in 0..ev.num(n, here)?.floor().max(1) {
                roots.push(ev.whole(d, here)?);
            }
        }
    }
    let text = super::tunes::invent(&roots, &mut || ev.draw(call));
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
    let [there, settings @ ..] = x else {
        return call.fault("(under place (setting value)...)");
    };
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
    let [name, there] = x else {
        return call.fault("(the setting place)");
    };
    let w = place(ev, there, here)?.world;
    let fine = |v: f64| {
        Q::bars((v * 10_000.0).round() as i64)
            .over(Q::bars(10_000))
            .map_err(|e| refused(call, e))
    };
    Ok(Value::Num(match name.word() {
        Some("key") => Q::bars(i64::from(w.key)),
        Some("octave") => Q::bars(w.octave),
        Some("pass") => Q::bars(w.pass),
        Some("shift") => Q::bars(w.shift),
        Some("flip") => Q::bars(i64::from(w.flip)),
        Some("bars") => w.bars,
        Some("now") => w.now,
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

fn truth(v: &Value) -> bool {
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
    let [name, n, body @ ..] = x else {
        return call.fault("(for name count body)");
    };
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
        all.then(&m).map_err(|e| refused(call, e))?;
    }
    music(all)
}

fn book(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [
        Node {
            form: Form::Text(name),
            ..
        },
    ] = x
    else {
        return call.fault("(use \"name\")");
    };
    let Some(text) = (ev.books)(name) else {
        return call.fault(format!("no book named {name}"));
    };
    ev.text(name, &text, here)?;
    Ok(Value::Nothing)
}

// ---- Expressions, unplayed ---------------------------------------------

/// `(source x place)`: what x stands for as it was written, its name
/// followed to the phrase it names.
fn source(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [what, there] = x else {
        return call.fault("(source expression place)");
    };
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

fn items(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Node> {
    let [n, ..] = x else {
        return call.fault("this takes an expression");
    };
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
    Ok(Value::Code(Node {
        at: c.at.clone(),
        form: Form::List(out.into()),
    }))
}

/// `(nth list k)`: its k-th operand (round and round).
fn nth(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [l, k] = x else {
        return call.fault("(nth list k)");
    };
    let k = ev.whole(k, here)? - 1;
    let all: Vec<Value> = match ev.eval(l, here)? {
        Value::List(l) => l.to_vec(),
        Value::Code(c) => (c.list().unwrap_or_default().iter().skip(1))
            .map(|n| Value::Code(n.clone()))
            .collect(),
        other => return l.fault(format!("{l} is {}, not a list", other.kind())),
    };
    if all.is_empty() {
        return l.fault("an empty list has no parts");
    }
    let i = k.rem_euclid(all.len() as i64) as usize;
    Ok(all.get(i).cloned().unwrap_or(Value::Nothing))
}

fn count(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [l] = x else {
        return call.fault("(count list)");
    };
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
    let [base, lines] = x else {
        return call.fault("(override written lines)");
    };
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
    Ok(Value::Code(Node {
        at: c.at.clone(),
        form: Form::List(out.into()),
    }))
}

// ---- Numbers -----------------------------------------------------------

type Sum = Result<Q, crate::pattern::time::Refused>;

fn fold(
    ev: &mut Eval,
    call: &Node,
    x: &[Node],
    here: &Here,
    how: impl Fn(Q, Q) -> Sum,
) -> R<Value> {
    let Some((first, rest)) = x.split_first() else {
        return call.fault("of what?");
    };
    let mut all = ev.num(first, here)?;
    for n in rest {
        let b = ev.num(n, here)?;
        all = how(all, b).map_err(|e| refused(call, e))?;
    }
    Ok(Value::Num(all))
}

fn test(
    ev: &mut Eval,
    call: &Node,
    x: &[Node],
    here: &Here,
    how: impl Fn(Q, Q) -> bool,
) -> R<Value> {
    let [a, b] = x else {
        return call.fault("this compares two numbers");
    };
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
/// the key (`3`, `-1`), several at once (`1+3+5`), or none (`-`).
fn pitches(node: &Node, here: &Here) -> R<Vec<f32>> {
    let one = |w: &str| -> Option<f32> {
        if let Ok(d) = w.parse::<i64>() {
            return Some(here.world.degree(d));
        }
        let cut = w.find(|c: char| c.is_ascii_digit() || c == '-')?;
        let (name, octave) = w.split_at_checked(cut)?;
        let octave: i32 = octave.parse().ok()?;
        Some((tonic(name)? + 12 * (octave + 1)) as f32)
    };
    match &node.form {
        Form::Num(q, _) if q.den() == 1 => Ok(vec![here.world.degree(q.num())]),
        Form::Word(w) if &**w == "-" => Ok(Vec::new()),
        Form::Word(w) => match w.split('+').map(one).collect() {
            Some(all) => Ok(all),
            None => node.fault(format!("`{w}` is not a note")),
        },
        _ => node.fault(format!("{node} is not a note")),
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
        for m in marks {
            match (m.word(), m.list()) {
                (Some("short"), _) => short = true,
                (Some("joined"), _) => joined = true,
                (Some("hard"), _) => (accent, vel) = (true, 1.0),
                (Some("soft"), _) => vel = 0.55,
                (_, Some([b, by])) if b.word() == Some("bend") => {
                    bend = ev.num(by, here)?.to_f64() as f32;
                }
                _ => return m.fault(format!("a note is not `{m}`")),
            }
        }
        let all = pitches(what, here)?;
        if !all.is_empty() {
            ev.sounds(&mut out, n, len, here);
        }
        for pitch in all {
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
                },
                by: n.at.clone(),
            });
        }
        out.len = Length(out.len.0.plus(len).map_err(|e| refused(n, e))?);
    }
    music(out)
}

/// `(chords (1 2) (6 1) (5 1 major))`: triads on degrees of the key, each
/// so many bars.
fn chords(ev: &mut Eval, _: &Node, x: &[Node], here: &Here) -> R<Value> {
    let mut out = Music::default();
    for n in x {
        let Some([degree, len, more @ ..]) = n.list() else {
            return n.fault("a chord is (degree bars)");
        };
        let (d, len) = (ev.whole(degree, here)?, ev.num(len, here)?);
        ev.sounds(&mut out, n, len, here);
        let root = here.world.degree(d);
        let third = here.world.degree(d + 2);
        let mut all = vec![root, third, here.world.degree(d + 4)];
        for m in more {
            match m.word() {
                Some("major") => all = vec![root, root + 4.0, root + 7.0],
                Some("minor") => all = vec![root, root + 3.0, root + 7.0],
                Some("open") => all = vec![root, root + 7.0, root + 12.0],
                Some("seven") => all.push(here.world.degree(d + 6)),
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
                },
                by: n.at.clone(),
            });
        }
        out.len = Length(out.len.0.plus(len).map_err(|e| refused(n, e))?);
    }
    music(out)
}

/// `(grid (kick "X--- x---") (hats "x-x-"))`: a sixteenth a letter, `X` hard,
/// `x`, `o` lighter, `,` a ghost, `3` a roll of three; `|` and spaces say nothing. As long as its
/// longest line, the others round and round. A cool drummer leaves the
/// ghosts out.
fn grid(ev: &mut Eval, _: &Node, x: &[Node], here: &Here) -> R<Value> {
    let mut lines = Vec::new();
    for l in x {
        let Some([drum, pattern]) = l.list() else {
            return l.fault("a line of a grid is (drum \"x---\")");
        };
        let Some(which) = drum.word().and_then(drum_named) else {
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
            let own = |k: u64| {
                let place = (w.now.to_f64() * 16.0) as u64 + i as u64;
                chance::dice(ev.song.seed ^ (drum as u64) << 40, place << 3 | k)
            };
            // (Never two strokes alike: how hard, and where on the head.)
            let hand = 1.0 - 0.4 * w.varied * own(1);
            let strokes = c.to_digit(10).map_or(1, i64::from);
            let one = Q::sixteenths(1)
                .over(Q::bars(strokes))
                .map_err(|e| refused(node, e))?;
            for k in 0..strokes {
                let into = one
                    .times(k)
                    .and_then(|t| at.plus(t)?.plus(behind(w.loose, own(2))));
                // (A roll swells into what it runs to.)
                let swell = (k + 1) as f64 / strokes as f64;
                out.events.push(Event {
                    at: into.map_err(|e| refused(node, e))?,
                    len: one,
                    part: None,
                    what: What::Hit {
                        drum,
                        vel: w.vel(vel * hand * (0.7 + 0.3 * swell)),
                        tune: (2.4 * w.varied * (own(3) - 0.5)) as f32,
                        air: w.air(),
                    },
                    by: node.at.clone(),
                });
            }
        }
    }
    music(out)
}

fn drum_named(w: &str) -> Option<Drum> {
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

fn sweep(ev: &mut Eval, call: &Node, x: &[Node], here: &Here, up: bool) -> R<Value> {
    let len = one(ev, call, x, here)?;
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
    });
    music(m)
}

// ---- Placing -----------------------------------------------------------

/// A player given music: what has no player yet is theirs.
pub fn given(ev: &mut Eval, _: &Node, name: &Rc<str>, x: &[Node], here: &Here) -> R<Value> {
    let theirs = changed(here, |w| w.who = Some(name.clone()));
    let mut m = ev.in_turn(x, &theirs)?;
    for e in &mut m.events {
        let anyones = matches!(e.what, What::Hush | What::Section { .. });
        if e.part.is_none() && !anyones {
            e.part = Some(name.clone());
        }
    }
    music(m)
}

/// `(hold 1)`: a note (or chord) for all the bars there are.
fn hold(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [what] = x else {
        return call.fault("(hold note)");
    };
    let beats = here.world.bars.times(4).map_err(|e| refused(call, e))?;
    let held = Node {
        at: what.at.clone(),
        form: Form::List(
            [
                what.clone(),
                Node {
                    at: what.at.clone(),
                    form: Form::Num(beats, format!("{}/{}", beats.num(), beats.den()).into()),
                },
            ]
            .into(),
        ),
    };
    tune(ev, call, &[held], here)
}

/// `(loop music)`: played again, each time anew, until the bars are full.
fn looped(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let full = here.world.bars;
    let mut all = Music::default();
    let mut pass = 0;
    let mut now: Vec<Node> = x.to_vec();
    let mut turned: Vec<(Node, Node)> = Vec::new();
    let outer = std::mem::take(&mut ev.became);
    while all.len.0 < full {
        let from = all.len.0;
        let left = full.minus(from).map_err(|e| refused(call, e))?;
        let there = changed(&later(call, here, from)?, |w| {
            w.pass = pass;
            w.bars = left;
        });
        let mut m = ev.in_turn(&now, &there)?;
        if m.len.0 <= Q::ZERO {
            return call.fault("a loop of nothing never fills the bars");
        }
        for (was, is) in turned.drain(..).rev() {
            let told = ev.wrote(&was.to_string(), &is.to_string(), Q::ZERO, m.len.0, here);
            m.told.splice(0..0, told);
        }
        all.then(&m).map_err(|e| refused(call, e))?;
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
    music(all.slice(Q::ZERO, full).map_err(|e| refused(call, e))?)
}

/// `n` with `next` where `was` stood.
fn put(n: &Node, was: &Node, next: &Node, found: &mut bool) -> Node {
    if n == was {
        *found = true;
        return next.clone();
    }
    match n.list() {
        Some(l) => Node {
            at: n.at.clone(),
            form: Form::List(l.iter().map(|x| put(x, was, next, found)).collect()),
        },
        None => n.clone(),
    }
}

/// `(share a b c d)`: the bars there are, shared out evenly.
fn share(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let n = Q::bars(x.len().max(1) as i64);
    let each = here.world.bars.over(n).map_err(|e| refused(call, e))?;
    let mut all = Music::default();
    for (k, node) in x.iter().enumerate() {
        let from = all.len.0;
        let there = changed(&later(call, here, from)?, |w| {
            (w.bars, w.pass) = (each, k as i64);
        });
        let m = ev.music(node, &there)?;
        let m = m.slice(Q::ZERO, each).map_err(|e| refused(call, e))?;
        all.then(&m).map_err(|e| refused(call, e))?;
    }
    music(all)
}

/// What `x` plays from `from` bars in, over whatever else is going on.
fn placed(ev: &mut Eval, call: &Node, x: &[Node], here: &Here, from: Q) -> R<Music> {
    if from < Q::ZERO {
        return call.fault("that is before these bars begin");
    }
    let left = here.world.bars.minus(from).map_err(|e| refused(call, e))?;
    if left <= Q::ZERO {
        return call.fault(format!(
            "that is past the end: there are {} bars here",
            here.world.bars.to_f64()
        ));
    }
    let there = changed(&later(call, here, from)?, |w| w.bars = left);
    let m = ev.together(x, &there)?;
    let mut out = Music::default();
    out.over(&m, from).map_err(|e| refused(call, e))?;
    Ok(out)
}

/// `(at 8 music)`: at bar 8, counting from 1 (`8.75`: its last beat).
fn at(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [bar, x @ ..] = x else {
        return call.fault("(at bar music)");
    };
    let bar = ev.num(bar, here)?;
    let from = bar.minus(Q::BAR).map_err(|e| refused(call, e))?;
    music(placed(ev, call, x, here, from)?)
}

/// `(last 2 music)`: over the last 2 bars.
fn last(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [n, x @ ..] = x else {
        return call.fault("(last bars music)");
    };
    let n = ev.num(n, here)?;
    let from = here.world.bars.minus(n).map_err(|e| refused(call, e))?;
    music(placed(ev, call, x, here, from)?)
}

/// `(every 4 music)`: in the last bar of every four.
fn every(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [n, x @ ..] = x else {
        return call.fault("(every bars music)");
    };
    let n = ev.whole(n, here)?;
    if n < 1 {
        return call.fault("every no bars");
    }
    let mut out = Music::default();
    let times = here.world.bars.floor() / n;
    for k in 1..=times {
        let there = changed(here, |w| {
            (w.pass, w.bars) = (k - 1, Q::bars(k * n));
        });
        let from = Q::bars(k * n - 1);
        let m = placed(ev, call, x, &there, from)?;
        let to = Q::bars(k * n);
        let m = m.slice(Q::ZERO, to).map_err(|e| refused(call, e))?;
        out.over(&m, Q::ZERO).map_err(|e| refused(call, e))?;
    }
    music(out)
}

/// `(after 2 music)`: 2 bars late.
fn after(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [n, x @ ..] = x else {
        return call.fault("(after bars music)");
    };
    let n = ev.num(n, here)?;
    let m = ev.in_turn(x, &later(call, here, n)?)?;
    let mut out = Music::rest(n);
    out.then(&m).map_err(|e| refused(call, e))?;
    music(out)
}

fn cut_at(
    ev: &mut Eval,
    call: &Node,
    x: &[Node],
    here: &Here,
    how: impl Fn(&Music, Q) -> Result<Music, crate::pattern::time::Refused>,
) -> R<Value> {
    let [n, x @ ..] = x else {
        return call.fault("a number, then music");
    };
    let n = ev.num(n, here)?;
    let m = ev.in_turn(x, here)?;
    music(how(&m, n).map_err(|e| refused(call, e))?)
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

/// `(pulse "x--x--x-" music)`: struck again on the pattern: `x` and `X`
/// strike, `o` softly, `-` lets ring, `.` is silent.
fn pulse(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [pattern, x @ ..] = x else {
        return call.fault("(pulse \"x---\" music)");
    };
    let Value::Text(t) = ev.eval(pattern, here)? else {
        return pattern.fault("a pattern is a text");
    };
    let steps: Vec<char> = t.chars().filter(|c| !matches!(c, '|' | ' ')).collect();
    if steps.is_empty() {
        return pattern.fault("an empty pattern");
    }
    let m = ev.in_turn(x, here)?;
    let n = m.len.0.times(16).map_err(|e| refused(call, e))?.floor();
    let step = |i: i64| steps.get((i as usize) % steps.len()).copied();
    let mut out = Music::rest(m.len.0);
    out.told.clone_from(&m.told);
    for i in 0..n {
        let force = match step(i) {
            Some('X') => 1.25,
            Some('x') => 1.0,
            Some('o') => 0.65,
            Some('-' | '.') => continue,
            Some(c) => return pattern.fault(format!("a pulse has no `{c}`")),
            None => continue,
        };
        let rings = (i + 1..n).take_while(|k| step(*k) == Some('-')).count();
        let at = Q::sixteenths(i);
        for e in sounding(&m, at) {
            let mut e = e.clone();
            let until = e.at.plus(e.len).map_err(|x| refused(call, x))?;
            let ring = Q::sixteenths(rings as i64 + 1);
            // (It rings no further than the chord it was struck on.)
            e.len = until.minus(at).map_err(|x| refused(call, x))?.min(ring);
            e.at = at;
            if let What::Note {
                accent, vel, short, ..
            } = &mut e.what
            {
                *accent = force > 1.0;
                *vel = (*vel * force).min(1.0);
                *short = rings == 0;
            }
            out.events.push(e);
        }
    }
    music(out)
}

/// `(bend -12 music)`: its last note (or chord) moves so far as it ends.
fn bend(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [by, x @ ..] = x else {
        return call.fault("(bend semitones music)");
    };
    let by = ev.num(by, here)?.to_f64() as f32;
    let mut m = ev.in_turn(x, here)?;
    let last = (m.events.iter())
        .filter(|e| matches!(e.what, What::Note { .. }))
        .map(|e| e.at)
        .max();
    for e in m.events.iter_mut().filter(|e| Some(e.at) == last) {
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

/// `(arp 1/2 music)`: its chords one note at a time, up and round, each so
/// many beats.
fn arp(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [step, x @ ..] = x else {
        return call.fault("(arp beats music)");
    };
    let beats = ev.num(step, here)?;
    let step = bars(step, beats)?;
    if step <= Q::ZERO {
        return call.fault("an arpeggio of no time");
    }
    let m = ev.in_turn(x, here)?;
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
        t = t.plus(step).map_err(|e| refused(call, e))?;
    }
    music(out)
}

/// `(quake 87 3 (loop call))`: the music shaken by the song's sandpile, its
/// 87th, a grain a bar dropped on its fourth place. Whoever shares a pile
/// breaks and rests together.
fn quake(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [seed, drive, x @ ..] = x else {
        return call.fault("(quake pile place music)");
    };
    let seed = ev.whole(seed, here)?.unsigned_abs();
    let drive = ev.whole(drive, here)?.rem_euclid(16) as usize;
    let m = ev.in_turn(x, here)?;
    let first = here.world.now.floor().max(0) as u64;
    music(super::sandpile::shake(&m, first, seed, drive).map_err(|e| refused(call, e))?)
}

/// `(recoil gain rest cue music...)`: perform `music` through the adaptive
/// excitable hand, listening to `cue`.
fn recoil(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [gain, rest, cue, x @ ..] = x else {
        return call.fault("(recoil gain rest cue music)");
    };
    let gain = ev.num(gain, here)?.to_f64();
    let rest = ev.num(rest, here)?.to_f64();
    let cue = ev.music(cue, here)?;
    let m = ev.in_turn(x, here)?;
    let params = super::recoil::Params {
        gain,
        rest,
        heat: here.world.heat,
    };
    music(super::recoil::perform(&m, &cue, params).map_err(|e| refused(call, e))?)
}

// ---- Tape --------------------------------------------------------------

/// The take an expression names: played once, cold, and kept.
fn taken(ev: &mut Eval, node: &Node, here: &Here) -> R<Rc<Taken>> {
    let name: Rc<str> = node.to_string().into();
    if let Some(t) = ev.takes.get(&name) {
        return Ok(t.clone());
    }
    let there = changed(here, |w| {
        (w.now, w.pass, w.heat, w.bars) = (Q::ZERO, 0, 0.85, Q::bars(4));
        (w.loud, w.room, w.echo, w.dark) = (0.0, 0.0, 0.0, 0.0);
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
            m.then(&next).map_err(|e| refused(node, e))
        });
    }
    ev.became = became;
    played?;
    // (A take is what was played, wherever on the page it was written.)
    m.told.clear();
    if m.len.0.den() != 1 || m.len.0 <= Q::ZERO {
        return node.fault("a take is a whole number of bars");
    }
    if !(m.events.iter()).all(|e| matches!(e.what, What::Hit { .. })) {
        return node.fault("a take is of drums");
    }
    let t = Rc::new(Taken {
        name: name.clone(),
        music: m,
    });
    ev.takes.insert(name, t.clone());
    Ok(t)
}

fn tape_bars(call: &Node, take: &Rc<Taken>, words: &[String], here: &Here) -> R<Value> {
    let mut out = Music::rest(Q::bars(words.len() as i64));
    let (from, length) = (here.world.now.floor(), take.music.len.0.floor().max(1));
    for (i, w) in words.iter().enumerate() {
        out.events.push(Event {
            at: Q::bars(i as i64),
            len: Q::BAR,
            part: None,
            what: What::Cut {
                take: take.clone(),
                bar: (from + i as i64).rem_euclid(length) as usize,
                word: w.as_str().into(),
                air: here.world.air(),
            },
            by: call.at.clone(),
        });
    }
    music(out)
}

/// `(chop amen "abcd efgh ijkl m!mp | ...")`: the take cut by hand, a bar
/// between bars `|`. `a`..`p` its sixteenths, a capital the same backwards,
/// `-` nothing, `_` holds on, `!` its snare twice, `#` a roll climbing over
/// four, `>` the tape stopping over four.
fn chop(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [what, pattern] = x else {
        return call.fault("(chop take \"abcd...\")");
    };
    let take = taken(ev, what, here)?;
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
    let [amount, what] = x else {
        return call.fault("(mangle amount take)");
    };
    let amount = ev.num(amount, here)?.to_f64().clamp(0.0, 1.0);
    let take = taken(ev, what, here)?;
    let heat = amount * (0.35 + 0.75 * here.world.heat);
    let n = here.world.bars.floor().max(1);
    let from = here.world.now.floor();
    let song = ev.song.seed;
    let dice = |bar: i64, beat: i64, what: u64| {
        let at = (bar as u64) << 20 | (beat as u64) << 8 | what;
        (seed::mix(seed::mix(song, seed::from_text(&take.name)), at) >> 40) as f64
            / f64::from(1u32 << 24)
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

/// `(section 16 full lines...)`: its lines all at once, over 16 bars.
fn section(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [n, role, lines @ ..] = x else {
        return call.fault("(section bars role lines...)");
    };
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
        w.section = w.now;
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
    let mut all = ev.together(lines, &there)?;
    all = all.slice(Q::ZERO, len).map_err(|e| refused(call, e))?;
    all.events.insert(
        0,
        Event {
            at: Q::ZERO,
            len,
            part: None,
            what: What::Section {
                role: name.into(),
                heat: heat as f32,
            },
            by: call.at.clone(),
        },
    );
    music(all)
}

// ---- Tonnetz Harmony ---------------------------------------------------

fn ceil_bars(q: Q) -> i64 {
    if q.den() == 1 { q.num() } else { q.floor() + 1 }
}

fn tonnetz_params_from_args(
    ev: &mut Eval,
    call: &Node,
    x: &[Node],
    here: &Here,
) -> R<super::harmony::Params> {
    let [changes, reach, which] = x else {
        return call.fault("(tonnetz changes reach which)");
    };
    let changes = ev.whole(changes, here)?.clamp(4, 8) as usize;
    let reach = ev.whole(reach, here)?.clamp(2, 4) as u8;
    let which = ev.whole(which, here)?.max(0) as usize;
    let major = here.world.mode.steps().contains(&4);
    Ok(super::harmony::Params {
        changes,
        reach,
        which,
        major,
    })
}

fn tonnetz_params_from_node(ev: &mut Eval, node: &Node, here: &Here) -> R<super::harmony::Params> {
    let mut curr = node.clone();
    let mut names = here.names.clone();
    let mut far = 0;
    while let Some(Value::Phrase(p)) = curr.word().and_then(|w| names.get(w)) {
        far += 1;
        if far > 64 {
            return node.fault(format!("`{curr}` is only ever another name for itself"));
        }
        (curr, names) = (p.0.clone(), p.1.clone());
    }
    let Some([head, rest @ ..]) = curr.list() else {
        return node.fault("expected a (tonnetz changes reach which) phrase");
    };
    if head.word() != Some("tonnetz") {
        return node.fault(format!("expected `tonnetz`, found `{head}`"));
    }
    let there = Here {
        names,
        world: here.world.clone(),
    };
    tonnetz_params_from_args(ev, &curr, rest, &there)
}

fn bar_window(call: &Node, here: &Here, len: Q) -> R<(usize, usize, Q)> {
    let now = (here.world.now.minus(here.world.section)).map_err(|e| refused(call, e))?;
    let start_i = now.floor().max(0);
    let end_q = now.plus(len).map_err(|e| refused(call, e))?;
    let end_i = ceil_bars(end_q).max(start_i + 1);
    if end_i > super::play::LONGEST + 16 {
        return call.fault("harmony past the longest song");
    }
    let offset = now
        .minus(Q::bars(start_i))
        .map_err(|e| refused(call, e))?
        .max(Q::ZERO);
    Ok((start_i as usize, end_i as usize, offset))
}

/// `(tonnetz changes reach which)`: parsimonious voice-led triads unfolding over
/// the whole song, with common tones tied across chord changes.
fn tonnetz(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let params = tonnetz_params_from_args(ev, call, x, here)?;
    let full = here.world.bars;
    if full <= Q::ZERO {
        return music(Music::default());
    }
    let (start_bar, end_bar, offset) = bar_window(call, here, full)?;
    let states = super::harmony::bars(params, end_bar);
    let tonic = here.world.degree(1);
    let span = Q::bars((end_bar - start_bar) as i64);
    let mut out = Music::default();
    ev.sounds(&mut out, call, span, here);
    out.len = Length(span);

    let mut active: Vec<(i32, usize)> = Vec::new();
    let emit = |out: &mut Music, pitch: i32, from: usize, to: usize| {
        if to <= from {
            return;
        }
        out.events.push(Event {
            at: Q::bars((from - start_bar) as i64),
            len: Q::bars((to - from) as i64),
            part: None,
            what: What::Note {
                pitch: tonic + pitch as f32,
                vel: here.world.vel(0.75),
                joined: false,
                short: false,
                accent: false,
                bend: 0.0,
                air: here.world.air(),
            },
            by: call.at.clone(),
        });
    };

    for bar in start_bar..end_bar {
        let Some(state) = states.get(bar) else {
            break;
        };
        let next_p = state.triad.pitches;
        let mut kept = Vec::with_capacity(3);
        for (old_p, started) in active {
            if next_p.contains(&old_p) {
                kept.push((old_p, started));
            } else {
                emit(&mut out, old_p, started, bar);
            }
        }
        for p in next_p {
            if !kept.iter().any(|(kp, _)| *kp == p) {
                kept.push((p, bar));
            }
        }
        active = kept;
    }
    for (p, started) in active {
        emit(&mut out, p, started, end_bar);
    }
    out.events.sort_by_key(|e| e.at);
    let end_slice = offset.plus(full).map_err(|e| refused(call, e))?;
    music(out.slice(offset, end_slice).map_err(|e| refused(call, e))?)
}

/// `(pedal way)` or `(pedal changes reach which)`: the inertial bass of a
/// Tonnetz walk, holding across chord changes while its pitch class remains
/// inside the moving triad.
fn pedal(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let params = match x {
        [way] => tonnetz_params_from_node(ev, way, here)?,
        [_, _, _] => tonnetz_params_from_args(ev, call, x, here)?,
        _ => return call.fault("(pedal way) or (pedal changes reach which)"),
    };
    let full = here.world.bars;
    if full <= Q::ZERO {
        return music(Music::default());
    }
    let (start_bar, end_bar, offset) = bar_window(call, here, full)?;
    let states = super::harmony::bars(params, end_bar);
    let tonic = here.world.degree(1);
    let span = Q::bars((end_bar - start_bar) as i64);
    let mut out = Music::default();
    ev.sounds(&mut out, call, span, here);
    out.len = Length(span);

    let emit = |out: &mut Music, pitch: i32, from: usize, to: usize| {
        if to <= from {
            return;
        }
        out.events.push(Event {
            at: Q::bars((from - start_bar) as i64),
            len: Q::bars((to - from) as i64),
            part: None,
            what: What::Note {
                pitch: tonic + pitch as f32,
                vel: here.world.vel(0.82),
                joined: true,
                short: false,
                accent: false,
                bend: 0.0,
                air: here.world.air(),
            },
            by: call.at.clone(),
        });
    };

    if let Some(first) = states.get(start_bar) {
        let mut cur_pitch = first.bass;
        let mut cur_start = start_bar;
        for bar in (start_bar + 1)..end_bar {
            let Some(state) = states.get(bar) else {
                break;
            };
            if state.bass_attack || state.bass != cur_pitch {
                emit(&mut out, cur_pitch, cur_start, bar);
                cur_pitch = state.bass;
                cur_start = bar;
            }
        }
        emit(&mut out, cur_pitch, cur_start, end_bar);
    }

    let end_slice = offset.plus(full).map_err(|e| refused(call, e))?;
    music(out.slice(offset, end_slice).map_err(|e| refused(call, e))?)
}

/// `(attune way music...)`: projects a melody's notes onto the live Tonnetz
/// triad (for strong/long notes) and local modal scale (for passing notes).
fn attune(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [way, body @ ..] = x else {
        return call.fault("(attune way music...)");
    };
    let params = tonnetz_params_from_node(ev, way, here)?;
    let mut m = ev.in_turn(body, here)?;
    if m.len.0 <= Q::ZERO {
        return music(m);
    }
    let (_, end_bar, _) = bar_window(call, here, m.len.0)?;
    let states = super::harmony::bars(params, end_bar);

    let mut order: Vec<usize> = (0..m.events.len()).collect();
    order.sort_by_key(|&i| m.events.get(i).map_or(Q::ZERO, |e| e.at));

    let mut prev: Option<(f32, f32)> = None;
    let mut last_at: Option<Q> = None;
    let mut next_prev: Option<(f32, f32)> = None;

    for idx in order {
        let Some(e) = m.events.get_mut(idx) else {
            continue;
        };
        let What::Note { pitch, accent, .. } = &mut e.what else {
            continue;
        };
        if last_at != Some(e.at) {
            if next_prev.is_some() {
                prev = next_prev;
            }
            last_at = Some(e.at);
        }
        let global_t = (here.world.now.minus(here.world.section))
            .and_then(|t| t.plus(e.at))
            .map_err(|err| refused(call, err))?;
        let bar = global_t.floor().max(0) as usize;
        let Some(state) = states.get(bar) else {
            continue;
        };
        let in_bar = global_t
            .minus(Q::bars(global_t.floor()))
            .map_err(|err| refused(call, err))?;
        let strong = in_bar == Q::ZERO
            || in_bar == Q::ratio::<1, 2>()
            || e.len >= Q::ratio::<1, 2>()
            || *accent;
        let raw = *pitch;
        let mapped = super::harmony::attune_pitch(
            raw,
            state.triad,
            here.world.key,
            here.world.mode,
            strong,
            prev,
        );
        *pitch = mapped;
        next_prev = Some((raw, mapped));
    }
    music(m)
}
