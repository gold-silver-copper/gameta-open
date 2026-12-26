//! What a page is worth: how much of it one who has read others knows
//! already, and what in it could be left out with nobody the wiser.

use super::music::What;
use super::read::{Form, Node, page, read};
use std::collections::BTreeMap;

fn tokens(text: &str) -> Vec<String> {
    let spaced = text.replace('(', " ( ").replace(')', " ) ");
    spaced.split_whitespace().map(str::to_owned).collect()
}

/// The shortest run worth pointing at rather than saying again, and what
/// pointing costs, in words.
const RUN: usize = 4;
const POINT: f64 = 2.0;

/// How many words it takes to tell `text` to one who has read `before`:
/// what was read, there or in it so far, is pointed at.
fn told_in(text: &[String], before: &[String]) -> f64 {
    let all: Vec<&str> = before.iter().chain(text).map(String::as_str).collect();
    let mut seen: BTreeMap<&[&str], Vec<usize>> = BTreeMap::new();
    let mut cost = 0.0;
    let mut noted = 0;
    let mut at = before.len();
    while at < all.len() {
        // (Every run begun before here can be pointed at.)
        while noted < at {
            if let Some(run) = all.get(noted..noted + RUN) {
                seen.entry(run).or_default().push(noted);
            }
            noted += 1;
        }
        let froms = all.get(at..at + RUN).and_then(|run| seen.get(run));
        let long = |from: &usize| {
            let (a, b) = (all.iter().skip(*from), all.iter().skip(at));
            a.zip(b).take_while(|(a, b)| a == b).count()
        };
        match froms.and_then(|f| f.iter().map(long).max()) {
            Some(n) if n >= RUN => (at, cost) = (at + n, cost + POINT),
            _ => (at, cost) = (at + 1, cost + 1.0),
        }
    }
    cost
}

/// The share of a page known already to one who has read `before`: 0 where
/// nothing helps, near 1 where it is one of them.
pub fn known(text: &str, before: &[String]) -> f64 {
    let own = tokens(text);
    let read: Vec<String> = before.iter().flat_map(|p| tokens(p)).collect();
    1.0 - told_in(&own, &read) / told_in(&own, &[]).max(1.0)
}

/// An expression of a page, and what of the song changes where only the last
/// thing in it is left: the share of its events that are others (`notes`),
/// and that are others or played otherwise (`touch`).
#[derive(Clone, Debug, PartialEq)]
pub struct Worth {
    pub head: String,
    pub said: String,
    pub notes: f64,
    pub touch: f64,
}

/// Expressions that are not something done to the last thing in them.
const WHOLE: [&str; 22] = [
    "page", "phrase", "song", "section", "players", "world", "loop", "seq", "par", "tune",
    "chords", "grid", "rest", "enters", "last", "out", "over", "free", "breath", "rise", "fall",
    "drums",
];

fn wrapped(n: &Node, names: &[String], out: &mut Vec<Node>) {
    let Some([head, .., last]) = n.list() else {
        return;
    };
    let head = head.word().unwrap_or_default();
    let makes = last.list().is_some() || last.word().is_some();
    // (`(3 1 hard)` is a note.)
    let done = n.head().is_some();
    if done && makes && !WHOLE.contains(&head) && !names.iter().any(|w| w == head) {
        out.push(n.clone());
    }
    for x in n.list().unwrap_or_default() {
        wrapped(x, names, out);
    }
}

/// `n` with only the last thing of `was` where that stood.
fn without(n: &Node, was: &Node) -> Node {
    match n.list() {
        Some([.., last]) if n == was => last.clone(),
        Some(l) => Node {
            at: n.at.clone(),
            form: Form::List(l.iter().map(|x| without(x, was)).collect()),
        },
        None => n.clone(),
    }
}

type Heard = BTreeMap<String, i64>;

/// Everything there is to hear in a text: by what and when it is, and by how
/// it is played too.
fn heard(text: &str, books: fn(&str) -> Option<String>) -> Result<(Heard, Heard), String> {
    let song = super::as_written("page", text, books).map_err(|f| f.to_string())?;
    let (mut notes, mut touch) = (Heard::new(), Heard::new());
    for e in &song.music.events {
        let what = match &e.what {
            What::Note { pitch, .. } => format!("{pitch}"),
            What::Hit { drum, .. } => format!("{drum:?}"),
            What::Read(r) => r.said(),
            What::Sweep { up, .. } => format!("{up}"),
            What::Hush
            | What::Out(_)
            | What::Over(_)
            | What::Grows
            | What::Lingers
            | What::Sway { .. }
            | What::Turn { .. } => format!("{:?}", e.what),
            What::Section { .. } | What::Stands(_) => continue,
        };
        let place = format!("{:?} {:?} {:?}", e.at, e.len, e.part);
        *notes.entry(format!("{place} {what}")).or_default() += 1;
        // (A take is told by its name: it holds a whole kit's playing.)
        let how = match &e.what {
            What::Read(r) => format!("{what} {:?}", r.air),
            other => format!("{other:?}"),
        };
        *touch.entry(format!("{place} {how}")).or_default() += 1;
    }
    Ok((notes, touch))
}

/// The share of `a` that is not in `b`, or of `b` not in `a`: the more.
fn unlike(a: &Heard, b: &Heard) -> f64 {
    let lost = |a: &Heard, b: &Heard| -> i64 {
        (a.iter())
            .map(|(k, n)| (n - b.get(k).copied().unwrap_or(0)).max(0))
            .sum()
    };
    let most = a.values().sum::<i64>().max(b.values().sum()).max(1);
    lost(a, b).max(lost(b, a)) as f64 / most as f64
}

/// What each thing done on a page is worth, one taken out at a time.
pub fn worth(text: &str, books: fn(&str) -> Option<String>) -> Result<Vec<Worth>, String> {
    let trees = read("page", text).map_err(|f| f.to_string())?;
    let song = trees.iter().find(|t| t.head() == Some("song"));
    let lines = song.and_then(Node::list).unwrap_or_default();
    let whole = heard(text, books)?;
    // (Its players are heads of lines, and nothing done to them.)
    let names: Vec<String> = (lines.iter().filter(|l| l.head() == Some("players")))
        .flat_map(|l| l.list().unwrap_or_default())
        .filter_map(|p| p.head().map(str::to_owned))
        .collect();
    let mut all = Vec::new();
    for l in trees.iter().filter(|t| t.head() == Some("phrase")) {
        wrapped(l, &names, &mut all);
    }
    for l in lines.iter().filter(|l| l.head() == Some("section")) {
        // (What it stands on is another matter.)
        for x in l.list().unwrap_or_default() {
            if !matches!(x.head(), Some("over" | "rewrite")) {
                wrapped(x, &names, &mut all);
            }
        }
    }
    let mut out = Vec::new();
    for was in all {
        let less: Vec<Node> = trees.iter().map(|t| without(t, &was)).collect();
        // (What makes no song without it is worth something.)
        let Ok(rest) = heard(&page(&less), books) else {
            continue;
        };
        out.push(Worth {
            head: was.head().unwrap_or_default().to_owned(),
            said: was.to_string(),
            notes: unlike(&whole.0, &rest.0),
            touch: unlike(&whole.1, &rest.1),
        });
    }
    Ok(out)
}
