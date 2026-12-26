//! What a song is, read off it without playing it: who plays which phrase
//! in each section, what was done to it, whether it was heard before, and
//! what leans on a chord it is not in. And claims about that, written in
//! the language itself (`songs/claims.vau`).

use super::eval::{Eval, Here, R, Value};
use super::ground::{Chord, Ground};
use super::music::{Event, Pull, What};
use super::prims::{Prim, truth};
use super::read::{At, Node, read};
use crate::pattern::time::Q;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::rc::Rc;

/// A note that leans on a chord it is not in.
#[derive(Clone, Debug, PartialEq)]
pub struct Off {
    /// The song's bar, from 0.
    pub at: f64,
    pub pitch: f32,
    pub over: Chord,
    /// The expression that wrote it.
    pub by: At,
}

/// What one player does in a section.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub who: String,
    /// As the page says it.
    pub said: String,
    /// The phrase it is made of, and what was done to that.
    pub phrase: Option<String>,
    pub how: Vec<String>,
    /// What the phrases it is made of, one in another, have become by the end
    /// of the section, where that is not what the page says they are.
    pub became: Vec<String>,
    /// Some of it stands on its own feet: that leans on nothing.
    pub free: bool,
    /// The earlier section this phrase was first heard in, and the one
    /// where this player last had this very line.
    pub heard: Option<usize>,
    pub same: Option<usize>,
    pub notes: usize,
    pub leans: usize,
    pub off: Vec<Off>,
}

impl Line {
    pub fn plain(&self) -> bool {
        self.phrase.is_some() && self.how.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// The song's bars, from 0, and as they are written.
    pub from: i64,
    pub to: i64,
    pub role: String,
    pub heat: f32,
    pub chords: Vec<Chord>,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    pub name: String,
    pub sections: Vec<Section>,
}

/// Operators that leave a phrase what it is: only where, and for how long.
const ASIDE: [&str; 6] = ["loop", "free", "low", "high", "with", "enters"];

fn find<'a>(trees: &'a [Node], at: &At) -> Option<&'a Node> {
    trees.iter().find_map(|t| {
        if t.at == *at && t.list().is_some() {
            return Some(t);
        }
        find(t.list()?, at)
    })
}

/// Every line given to a player in `n`, in the order they are written.
fn given<'a>(n: &'a Node, players: &BTreeSet<&str>, out: &mut Vec<&'a Node>) {
    if n.head().is_some_and(|h| players.contains(h)) {
        out.push(n);
    }
    for x in n.list().unwrap_or_default() {
        given(x, players, out);
    }
}

/// Whether it is heard at all.
fn sounds(e: &Event) -> bool {
    match &e.what {
        What::Note { .. } | What::Hit { .. } | What::Read(_) | What::Sweep { .. } => true,
        What::Hush
        | What::Out(_)
        | What::Over(..)
        | What::Joins(_)
        | What::Sway { .. }
        | What::Turn { .. }
        | What::Section { .. }
        | What::Stands(_) => false,
    }
}

/// The first phrase said in `n`, and the operators round it, outermost
/// first.
fn phrase(n: &Node, known: &BTreeSet<&str>) -> Option<(String, Vec<String>)> {
    if let Some(w) = n.word() {
        return known.contains(w).then(|| (w.to_owned(), Vec::new()));
    }
    let (p, mut how) = n.list()?.iter().find_map(|x| phrase(x, known))?;
    if let Some(h) = n.head().filter(|h| !ASIDE.contains(h)) {
        how.insert(0, h.to_owned());
    }
    Some((p, how))
}

/// What a phrase is, as it is written after its name.
fn body(phrase: &Node) -> String {
    match phrase.list() {
        Some([_, _, only]) => only.to_string(),
        Some([_, _, all @ ..]) => {
            let all: Vec<String> = all.iter().map(Node::to_string).collect();
            format!("(seq {})", all.join(" "))
        }
        _ => String::new(),
    }
}

/// What the phrases said in `n`, and those said in them, have become (`at`:
/// the last version of each by then), if it is not what they were `first`.
fn versions_in(
    n: &Node,
    first: &BTreeMap<&str, &Node>,
    at: &BTreeMap<&str, &Node>,
    seen: &mut BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    if let Some(w) = n.word() {
        let (was, last) = (first.get(w).copied(), at.get(w).copied());
        if let Some(now) = last.or(was)
            && seen.insert(w.to_owned())
        {
            let said = last.map(Node::to_string);
            if let Some(said) = said.filter(|s| was.is_none_or(|p| body(p) != *s)) {
                out.insert(format!("{w} {said}"));
            }
            versions_in(now, first, at, seen, out);
        }
    }
    for x in n.list().unwrap_or_default() {
        versions_in(x, first, at, seen, out);
    }
}

/// What the song of a text is.
pub fn facts(
    file: &str,
    text: &str,
    books: impl Fn(&str) -> Option<String> + 'static,
) -> Result<Facts, String> {
    let song = super::as_written(file, text, books).map_err(|f| f.to_string())?;
    let trees = read(file, text).map_err(|f| f.to_string())?;
    let names = |head: &str| -> BTreeSet<&str> {
        (trees.iter().filter(|t| t.head() == Some(head)))
            .filter_map(|t| t.list()?.get(1)?.word())
            .collect()
    };
    let phrases = names("phrase");
    let bodies: BTreeMap<&str, &Node> = (trees.iter())
        .filter(|t| t.head() == Some("phrase"))
        .filter_map(|t| Some((t.list()?.get(1)?.word()?, t)))
        .collect();
    // (A section can stand in what a phrase has become.)
    let mut texts = trees.clone();
    for (k, v) in song.versions.iter().enumerate() {
        let file = super::eval::version_file(file, k);
        texts.extend(read(&file, &v.text).map_err(|f| f.to_string())?);
    }
    let players: BTreeSet<&str> = song.players.iter().map(|p| &*p.name).collect();
    // (Where bars are cut short, a strong beat is where the cut bar has it.)
    let keep = song.meter;
    let written = |t: Q| -> Result<Q, String> {
        let bar = t.over(keep).map_err(|e| e.0)?.floor();
        let from = keep.times(bar).map_err(|e| e.0)?;
        Q::bars(bar)
            .plus(t.minus(from).map_err(|e| e.0)?)
            .map_err(|e| e.0)
    };
    let events = &song.music.events;
    let starts: Vec<&Event> = (events.iter())
        .filter(|e| matches!(e.what, What::Section { .. }))
        .collect();
    // What is heard of each line, and the chords, section by section.
    type Place = (String, u32, u32);
    let place = |at: &At| -> Place { (at.file.to_string(), at.line, at.col) };
    let mut heard: Vec<BTreeMap<Place, Vec<&Event>>> = vec![BTreeMap::new(); starts.len()];
    let mut stands: Vec<Vec<Chord>> = vec![Vec::new(); starts.len()];
    // (Nor does who only joins two sections play in either.)
    let joining = super::music::joining(events);
    for e in events.iter().filter(|e| !joining(e)) {
        let k = starts.partition_point(|s| s.at <= e.at).saturating_sub(1);
        if let What::Stands(chord) = e.what {
            if let Some(s) = stands.get_mut(k) {
                s.push(Chord { at: e.at, ..chord });
            }
        } else if let (Some(line), true, Some(h)) = (&e.line, sounds(e), heard.get_mut(k)) {
            h.entry(place(line)).or_default().push(e);
        }
    }
    let mut out: Vec<Section> = Vec::new();
    for ((e, mut heard), chords) in starts.into_iter().zip(heard).zip(stands) {
        let What::Section { role, heat } = &e.what else {
            continue;
        };
        let end = e.at.plus(e.len).map_err(|e| e.0)?;
        let now: BTreeMap<&str, &Node> = (song.versions.iter().enumerate())
            .filter(|(_, v)| v.from < end.to_f64())
            .filter_map(|(k, v)| Some((v.phrase.as_str(), texts.get(trees.len() + k)?)))
            .collect();
        let mut own = Vec::new();
        for l in (find(&texts, &e.by).and_then(Node::list).unwrap_or_default()).iter() {
            given(l, &players, &mut own);
        }
        // (Who only rests does not play; and what no line of the page gave
        // out, an operator did.)
        let mut all: Vec<(Option<&Node>, Vec<&Event>)> = Vec::new();
        for n in own {
            if let Some(h) = heard.remove(&place(&n.at)) {
                all.push((Some(n), h));
            }
        }
        all.extend(heard.into_values().map(|h| (None, h)));
        let mut lines = Vec::new();
        for (own, theirs) in all {
            let who = theirs.first().and_then(|e| e.part.as_deref());
            let who = who.unwrap_or_default().to_owned();
            let inner = own.and_then(Node::list).and_then(|l| l.get(1..));
            let made = (inner.unwrap_or_default().iter()).find_map(|x| phrase(x, &phrases));
            let (phrase, how) = made.map_or((None, Vec::new()), |(p, h)| (Some(p), h));
            let said = own.map_or_else(|| format!("({who})"), ToString::to_string);
            let before = |f: &dyn Fn(&Line) -> bool| out.iter().position(|s| s.lines.iter().any(f));
            let mut became = BTreeSet::new();
            if let Some(own) = own.filter(|_| !now.is_empty()) {
                versions_in(own, &bodies, &now, &mut BTreeSet::new(), &mut became);
            }
            let became: Vec<String> = became.into_iter().collect();
            let same = (out.iter())
                .rposition(|s| s.lines.iter().any(|l| l.said == said && l.became == became));
            let mut line = Line {
                heard: before(&|l| phrase.is_some() && l.phrase == phrase),
                same,
                free: theirs.iter().any(|e| e.pull == Pull::Free),
                who,
                said,
                phrase,
                how,
                became,
                notes: 0,
                leans: 0,
                off: Vec::new(),
            };
            for x in theirs {
                let What::Note { pitch, .. } = x.what else {
                    continue;
                };
                line.notes += 1;
                let past = chords.partition_point(|c| c.at <= x.at);
                let Some(over) = past.checked_sub(1).and_then(|c| chords.get(c)) else {
                    continue;
                };
                if x.pull != Pull::Free && Ground::leans(written(x.at)?, x) {
                    line.leans += 1;
                    if !over.has(pitch) {
                        line.off.push(Off {
                            at: written(x.at)?.to_f64(),
                            pitch,
                            over: *over,
                            by: x.by.clone(),
                        });
                    }
                }
            }
            lines.push(line);
        }
        out.push(Section {
            from: written(e.at)?.floor(),
            to: written(end)?.floor(),
            role: role.to_string(),
            heat: *heat,
            chords,
            lines,
        });
    }
    Ok(Facts {
        name: song.name.to_string(),
        sections: out,
    })
}

impl fmt::Display for Facts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", self.name)?;
        for s in &self.sections {
            let chords: Vec<String> = s.chords.iter().map(ToString::to_string).collect();
            let (from, to) = (s.from + 1, s.to);
            writeln!(
                f,
                "bars {from}-{to}  {} {:.2}  {}",
                s.role,
                s.heat,
                chords.join(" ")
            )?;
            for l in &s.lines {
                let what = l.phrase.as_deref().unwrap_or("its own");
                let how = if l.how.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", l.how.join(" "))
                };
                let bar = |k: usize| self.sections.get(k).map_or(0, |s| s.from + 1);
                let heard = match (l.same, l.heard) {
                    (Some(k), _) => format!("as in bar {}", bar(k)),
                    (_, Some(k)) => format!("phrase from bar {}", bar(k)),
                    _ => "new".to_owned(),
                };
                let free = if l.free { ", free" } else { "" };
                writeln!(f, "  {:<9} {what}{how}: {heard}{free}", l.who)?;
                for o in &l.off {
                    writeln!(
                        f,
                        "    ! bar {:.2}: {} over {}, written at {}",
                        o.at + 1.0,
                        super::ground::name(o.pitch as i32),
                        o.over,
                        o.by
                    )?;
                }
            }
        }
        Ok(())
    }
}

/// A claim about a song, and whether it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Claim {
    pub said: String,
    pub holds: bool,
}

/// What claims are made about.
pub struct Case {
    facts: Rc<Facts>,
    /// The section being asked about, if one is.
    section: Option<usize>,
    claims: Vec<Claim>,
}

/// Whether what `claims` says holds of the song `facts` are of.
pub fn judge(claims: &str, facts: Facts) -> Result<Vec<Claim>, String> {
    let mut ev = Eval::new(Box::new(|_| None));
    ev.case = Some(Case {
        facts: Rc::new(facts),
        section: None,
        claims: Vec::new(),
    });
    let here = Here {
        names: Rc::default(),
        world: Rc::default(),
    };
    (ev.text("claims", claims, &here)).map_err(|f| f.to_string())?;
    Ok(ev.case.take().map(|c| c.claims).unwrap_or_default())
}

/// The words claims are made in: only a judge has them.
const WORDS: &[(&str, Prim)] = &[
    ("claim", |ev, c, x, h| {
        let [said, test] = x else {
            return c.fault("(claim \"what\" test)");
        };
        let Value::Text(said) = ev.eval(said, h)? else {
            return said.fault("a claim is named by a text");
        };
        let holds = truth(&ev.eval(test, h)?);
        if let Some(case) = &mut ev.case {
            let said = said.to_string();
            case.claims.push(Claim { said, holds });
        }
        Ok(Value::Nothing)
    }),
    // The share of a kind's sections a test is true of (all, of none).
    ("often", |ev, c, x, h| {
        let [kind, test] = x else {
            return c.fault("(often kind test)");
        };
        let (facts, outer) = case(ev, c)?;
        let (mut yes, mut all) = (0, 0);
        for (k, s) in facts.sections.iter().enumerate() {
            if !is(kind, &s.role) {
                continue;
            }
            ask(ev, Some(k));
            let holds = ev.eval(test, h).map(|v| truth(&v));
            ask(ev, outer);
            all += 1;
            yes += usize::from(holds?);
        }
        Ok(share(yes, all, 1.0))
    }),
    ("how-many", |ev, c, x, _| {
        let [kind] = x else {
            return c.fault("(how-many kind)");
        };
        let facts = case(ev, c)?.0;
        Ok(whole(
            facts.sections.iter().filter(|s| is(kind, &s.role)).count(),
        ))
    }),
    ("plays", |ev, c, x, _| Ok(whole(lines(ev, c, x)?.len()))),
    ("plain", |ev, c, x, _| {
        let all = lines(ev, c, x)?;
        Ok(whole(all.iter().filter(|l| l.plain()).count()))
    }),
    // The share of leaning notes that are not in their chord.
    ("off", |ev, c, x, _| {
        let all = lines(ev, c, x)?;
        let off = all.iter().map(|l| l.off.len()).sum();
        Ok(share(off, all.iter().map(|l| l.leans).sum(), 0.0))
    }),
    // How many ways there are of saying how many phrases.
    ("sayings", |ev, c, x, _| {
        let all = lines(ev, c, x)?;
        let ways: BTreeSet<_> = all.iter().map(|l| (&l.phrase, &l.how, &l.became)).collect();
        Ok(whole(ways.len()))
    }),
    // The most sections in a row in which one of them has the same line.
    ("run", |ev, c, x, _| {
        let facts = case(ev, c)?.0;
        let mut most = 0;
        let mut now: BTreeMap<(&str, &[String]), usize> = BTreeMap::new();
        for s in &facts.sections {
            now = (s.lines.iter())
                .filter(|l| x.iter().any(|w| is(w, &l.who)))
                .map(|l| (&*l.said, &*l.became))
                .map(|l| (l, 1 + now.get(&l).copied().unwrap_or(0)))
                .collect();
            most = now.values().copied().fold(most, usize::max);
        }
        Ok(whole(most))
    }),
    // The share of a kind's sections that are each unlike the others.
    ("kinds", |ev, c, x, _| {
        let [kind] = x else {
            return c.fault("(kinds kind)");
        };
        let facts = case(ev, c)?.0;
        let all: Vec<Vec<(&str, &[String])>> = (facts.sections.iter())
            .filter(|s| is(kind, &s.role))
            .map(|s| s.lines.iter().map(|l| (&*l.said, &*l.became)).collect())
            .collect();
        let unlike: BTreeSet<_> = all.iter().collect();
        Ok(share(unlike.len(), all.len(), 1.0))
    }),
];

pub fn named(w: &str) -> Option<Prim> {
    WORDS.iter().find(|(n, _)| *n == w).map(|(_, p)| *p)
}

fn whole(n: usize) -> Value {
    Value::Num(Q::bars(i64::try_from(n).unwrap_or(i64::MAX)))
}

fn share(n: usize, of: usize, none: f64) -> Value {
    Value::Num(super::chance::fine(if of == 0 {
        none
    } else {
        n as f64 / of as f64
    }))
}

/// Whether `word` names this one, or any.
fn is(word: &Node, name: &str) -> bool {
    word.word().is_some_and(|w| w == name || w == "any")
}

fn case(ev: &Eval, call: &Node) -> R<(Rc<Facts>, Option<usize>)> {
    match &ev.case {
        Some(c) => Ok((c.facts.clone(), c.section)),
        None => call.fault("there is no song to ask this of"),
    }
}

fn ask(ev: &mut Eval, section: Option<usize>) {
    if let Some(c) = &mut ev.case {
        c.section = section;
    }
}

/// What these players do in the section asked about, or in the song.
fn lines(ev: &Eval, call: &Node, who: &[Node]) -> R<Vec<Line>> {
    let (facts, section) = case(ev, call)?;
    let here = |k: usize| section.is_none_or(|s| s == k);
    Ok((facts.sections.iter().enumerate())
        .filter(|(k, _)| here(*k))
        .flat_map(|(_, s)| &s.lines)
        .filter(|l| who.iter().any(|w| is(w, &l.who)))
        .cloned()
        .collect())
}
