//! Hearing what comes: `(into-next 4 (their guitars))`. In the hole a bar
//! ends with, the opening of the next, where that is not what came after it
//! before: a drummer who fills into a riff that has changed.
//!
//! Whoever says it plays last, when all the others are known to the end of
//! the section, so nobody can listen to them. That is all there is of
//! waiting, and why it ends: the others go once through their lines, the
//! listeners once through theirs.

use super::eval::{Eval, Here, Names, R, Value, refused};
use super::music::{Event, Light, Music, Pull, What};
use super::read::{Form, Node};
use crate::pattern::time::{Q, Refused};
use std::collections::BTreeSet;
use std::rc::Rc;
use synth::instruments::node::Drum;

pub const WORD: &str = "into-next";

/// What a fill goes down, a stroke each; it stays on the last.
const DOWN: [Drum; 4] = [Drum::HighTom, Drum::MidTom, Drum::FloorTom, Drum::Snare];

/// Whether a line hears what comes, in its own words or in those of the
/// phrases and operators it names.
pub fn listens(line: &Node, names: &Rc<Names>) -> bool {
    let mut seen = BTreeSet::new();
    let mut todo = vec![(line.clone(), names.clone())];
    while let Some((n, names)) = todo.pop() {
        if let Form::List(all) = &n.form {
            todo.extend(all.iter().map(|x| (x.clone(), names.clone())));
        }
        let Some(w) = n.word() else {
            continue;
        };
        if w == WORD {
            return true;
        }
        if !seen.insert(w.to_owned()) {
            continue;
        }
        match names.get(w) {
            Some(Value::Phrase(p)) => todo.push((p.0.clone(), p.1.clone())),
            Some(Value::Op(op)) => {
                todo.extend(op.body.iter().map(|x| (x.clone(), op.names.clone())));
            }
            Some(Value::Code(n)) => todo.push((n, names)),
            _ => {}
        }
    }
    false
}

/// `(into-next 4 music)`: where a bar of the music ends with a hole of four
/// sixteenths or more, and the bar after it is another than came after such
/// a bar the last time, the strokes that one begins with, on the toms.
/// Nothing anywhere else.
pub fn into_next(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [patience, music @ ..] = x else {
        return call.fault("(into-next sixteenths music)");
    };
    let least = ev.whole(patience, here)?;
    if !(1..=8).contains(&least) {
        return patience.fault("a hole is worth a fill from 1 to 8 sixteenths on");
    }
    if ev.section.as_ref().is_some_and(|s| !s.last) {
        return call.fault("only a player's line in a section hears what comes");
    }
    let m = ev.in_turn(music, here)?;
    // (Of a bar that is cut short, what is left.)
    let kept = ev.song.meter.times(16).map_err(|e| refused(call, e))?;
    let found = fills(&m, least, kept.floor()).map_err(|e| refused(call, e))?;
    let mut out = Music::rest(m.len.0);
    for (at, drum, by) in found {
        let light = ev.on_page(&by.by).then(|| Light {
            who: here.world.who.clone(),
        });
        out.events.push(Event {
            at,
            len: Q::sixteenths(1),
            part: None,
            what: What::Hit {
                drum,
                vel: here.world.strike(0.9),
                tune: 0.0,
                air: here.world.air(),
            },
            // (Lit where the note stands that it comes before.)
            by: by.by.clone(),
            light,
            line: None,
            pull: Pull::Settles,
        });
    }
    Ok(Value::Music(Rc::new(out)))
}

/// What is struck on each sixteenth of a bar: its pitches, or its drums.
type Bar = Vec<(i64, String)>;

/// The strokes of every fill: when, on what, and the note it is taken from.
fn fills(m: &Music, least: i64, long: i64) -> Result<Vec<(Q, Drum, &Event)>, Refused> {
    let bars = m.len.0.floor().max(0);
    let mut all: Vec<Bar> = vec![Bar::new(); bars as usize];
    let mut opens: Vec<std::collections::BTreeMap<i64, &Event>> =
        vec![Default::default(); bars as usize];
    let mut sounds = BTreeSet::new();
    for e in &m.events {
        let what = match &e.what {
            What::Note { pitch, .. } => format!("{pitch:.0}"),
            What::Hit { drum, .. } => format!("{drum:?}"),
            _ => continue,
        };
        // (What falls a hair behind its sixteenth is on it.)
        let from = (16.0 * e.at.to_f64() + 0.01).floor() as i64;
        let to = (16.0 * e.at.plus(e.len)?.to_f64() - 0.01).ceil() as i64;
        sounds.extend(from..to.max(from + 1).min(16 * bars));
        let (bar, step) = (from.div_euclid(16), from.rem_euclid(16));
        let Ok(bar) = usize::try_from(bar) else {
            continue;
        };
        if let (Some(all), Some(opens)) = (all.get_mut(bar), opens.get_mut(bar)) {
            all.push((step, what));
            opens.entry(step).or_insert(e);
        }
    }
    all.iter_mut().for_each(|b| b.sort());
    let mut out = Vec::new();
    for (k, two) in all.windows(2).enumerate() {
        let [this, next] = two else { continue };
        let before = all.get(..k).unwrap_or_default();
        // (What came after it the last time: this is where it is not so.)
        let Some(was) = before.iter().rposition(|b| b == this) else {
            continue;
        };
        if next.is_empty() || all.get(was + 1) == Some(next) {
            continue;
        }
        let from = 16 * k as i64;
        let hole = (0..long)
            .rev()
            .take_while(|s| !sounds.contains(&(from + s)))
            .count() as i64;
        if hole < least {
            continue;
        }
        // (A fill of half a bar is as long as one gets.)
        let hole = hole.min(8);
        let opening = opens.get(k + 1).into_iter().flatten();
        for ((step, e), nth) in opening.take_while(|o| *o.0 < hole).zip(0usize..) {
            let drum = DOWN.get(nth).or(DOWN.last()).copied();
            let at = Q::sixteenths(from + long - hole + step);
            out.extend(drum.map(|d| (at, d, *e)));
        }
    }
    Ok(out)
}
