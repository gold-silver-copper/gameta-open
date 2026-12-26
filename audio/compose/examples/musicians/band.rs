//! A band whose players are grift programs. Each is a run that parks inside
//! `wait` and `hear`; this is the clock they wait on, in virtual time: whole
//! ticks, 192 to a bar. All of a song is played ahead, and what comes out is
//! a score.
//!
//! The words a player has, and why:
//!
//! - `(play what length force)`: the only thing that sounds. `what` is a
//!   pitch, two pitches (it slides) or a drum; a `length` of `open` rings
//!   until the same player plays again, for whoever cannot know how long.
//! - `(wait length)`: time passes for whoever says so, and for nobody else.
//! - `(hear whom patience)`: waits until they play, and gives the note; or
//!   until patience is out, and gives `()`. Both in one word, for silence is
//!   heard only by whoever waits for it.
//! - `(heard whom span)`: what they played in the last `span`, newest first.
//!   Hearing without it would mean never doing anything else.
//! - `(now)`: where the bar line is.
//! - `(begin whom job)`: a run of its own, for each player, and for a
//!   drummer's feet.
//!
//! Who plays is never said: the host knows whose run it is.

use grift::{Answer, Error, Grift, HostCall, Kept, Parked, Ran, Symbol, TextBuffer, Value};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// Ticks in a bar, and in a sixteenth.
pub const BAR: i64 = 192;
pub const STEP: i64 = 12;
/// A song that has not ended by here (ticks) never will.
const LONGEST: i64 = 80 * BAR;

const DRUMS: [&str; 11] = [
    "kick", "snare", "ghost", "hats", "open-hat", "ride", "crash", "china", "tom1", "tom2", "tom3",
];

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// A pitch, and the one it slides to.
    Pitch(i64, i64),
    Drum(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub who: String,
    pub what: What,
    pub at: i64,
    pub length: i64,
    /// 0 to 100.
    pub force: i64,
}

/// A part that somebody wrote anew.
#[derive(Clone, Debug, PartialEq)]
pub struct Rewriting {
    pub at: i64,
    pub who: String,
    pub part: String,
    pub text: String,
}

/// What a player says it is saying: a bar of the page as it was read (its
/// line), or one that somebody made.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub at: i64,
    pub line: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Played {
    pub notes: Vec<Note>,
    pub rewritings: Vec<Rewriting>,
    pub said: Vec<Said>,
    /// Ticks, to a whole bar.
    pub end: i64,
    /// How often a run was taken up, and the most the interpreter held.
    pub turns: usize,
    pub bytes: usize,
    /// How long the interpreter took to be there (ms), of all the time.
    pub start: f64,
}

/// One run: a player, or one of its limbs.
struct Seat {
    who: String,
    job: Option<Kept>,
    parked: Option<Parked>,
    /// Whom it is listening for.
    listens: Option<String>,
    /// The note it was woken by (its place among the notes).
    woken: Option<usize>,
    hears: bool,
    /// Its latest appointment: those before it are void.
    stamp: u64,
}

/// An appointment: when, which seat (who sits first is taken up first, so
/// whoever follows hears what is played in the same instant), and its stamp.
type Due = Reverse<(i64, usize, u64)>;

#[derive(Default)]
pub struct Stage {
    now: i64,
    current: usize,
    seats: Vec<Seat>,
    due: BinaryHeap<Due>,
    notes: Vec<Note>,
    /// Who has a note ringing until they play again.
    open: BTreeMap<String, usize>,
    stamps: u64,
}

impl Stage {
    fn appoint(&mut self, seat: usize, at: i64) {
        self.stamps += 1;
        if let Some(s) = self.seats.get_mut(seat) {
            s.stamp = self.stamps;
            self.due.push(Reverse((at, seat, self.stamps)));
        }
    }

    fn who(&self) -> String {
        let s = self.seats.get(self.current);
        s.map(|s| s.who.clone()).unwrap_or_default()
    }

    /// The note `who` left ringing ends here.
    fn let_go(&mut self, who: &str) {
        if let Some(n) = self.open.remove(who).and_then(|i| self.notes.get_mut(i)) {
            n.length = (self.now - n.at).max(1);
        }
    }
}

fn is(whom: &str, n: &Note) -> bool {
    whom == "anyone" || whom == n.who || matches!(n.what, What::Drum(d) if d == whom)
}

type Hosted<'a, 'b> = &'a mut HostCall<'b, Stage>;
type R<T> = Result<T, Error>;

fn whole(g: Hosted, v: Value) -> R<i64> {
    match v {
        Value::Integer(n) if n >= 0 => Ok(n),
        v => Err(g.type_error(v)),
    }
}

fn named(g: Hosted, v: Value) -> R<String> {
    match v {
        Value::Symbol(s) => Ok(g.symbol_name(&s)?.to_owned()),
        v => Err(g.type_error(v)),
    }
}

/// A note as a program has it: `(who what length force when)`.
fn as_list(g: Hosted, n: &Note) -> R<Value> {
    let who = Value::Symbol(g.symbol(&n.who)?);
    let what = match n.what {
        What::Pitch(a, b) if a == b => Value::Integer(a),
        What::Pitch(a, b) => g.list(&[Value::Integer(a), Value::Integer(b)])?,
        What::Drum(d) => Value::Symbol(g.symbol(d)?),
    };
    let [length, force, at] = [n.length, n.force, n.at].map(Value::Integer);
    g.list(&[who, what, length, force, at])
}

fn play(g: Hosted, stage: &mut Stage, args: &[Value]) -> R<Answer> {
    let [what, length, force] = g.exactly(args)?;
    let sound = match *what {
        Value::Integer(p) => What::Pitch(p, p),
        Value::Symbol(s) => {
            let name = g.symbol_name(&s)?;
            match DRUMS.iter().find(|d| **d == name) {
                Some(d) => What::Drum(d),
                None => return Err(g.type_error(*what)),
            }
        }
        v => match g.list_items(&v)?.as_slice() {
            [Value::Integer(a), Value::Integer(b)] => What::Pitch(*a, *b),
            _ => return Err(g.type_error(v)),
        },
    };
    let force = whole(g, *force)?;
    let ringing = match *length {
        Value::Symbol(s) => g.symbol_name(&s)? == "open",
        _ => false,
    };
    let length = if ringing { 0 } else { whole(g, *length)? };
    let who = stage.who();
    stage.let_go(&who);
    if ringing {
        stage.open.insert(who.clone(), stage.notes.len());
    }
    let note = Note {
        who,
        what: sound,
        at: stage.now,
        length,
        force,
    };
    let hearing: Vec<usize> = (stage.seats.iter().enumerate())
        .filter(|(i, s)| {
            *i != stage.current && s.listens.as_deref().is_some_and(|whom| is(whom, &note))
        })
        .map(|(i, _)| i)
        .collect();
    for i in hearing {
        if let Some(s) = stage.seats.get_mut(i) {
            (s.listens, s.woken) = (None, Some(stage.notes.len()));
        }
        stage.appoint(i, stage.now);
    }
    stage.notes.push(note);
    Ok(Answer::Now(Value::Inert))
}

fn wait(g: Hosted, stage: &mut Stage, args: &[Value]) -> R<Answer> {
    let [length] = g.exactly(args)?;
    let at = stage.now + whole(g, *length)?;
    stage.appoint(stage.current, at);
    Ok(Answer::Later(Value::Inert))
}

fn hear(g: Hosted, stage: &mut Stage, args: &[Value]) -> R<Answer> {
    let [whom, patience] = g.exactly(args)?;
    let whom = named(g, *whom)?;
    let ever = match *patience {
        Value::Symbol(s) => g.symbol_name(&s)? == "ever",
        _ => false,
    };
    let until = if ever {
        None
    } else {
        Some(stage.now + whole(g, *patience)?)
    };
    if let Some(s) = stage.seats.get_mut(stage.current) {
        (s.listens, s.hears) = (Some(whom), true);
    }
    if let Some(at) = until {
        stage.appoint(stage.current, at);
    }
    Ok(Answer::Later(Value::Inert))
}

fn heard(g: Hosted, stage: &mut Stage, args: &[Value]) -> R<Answer> {
    let [whom, span] = g.exactly(args)?;
    let (whom, span) = (named(g, *whom)?, whole(g, *span)?);
    let mut all = Vec::new();
    let since = |n: &&Note| n.at >= stage.now - span;
    for n in stage.notes.iter().rev().take_while(since) {
        if is(&whom, n) {
            all.push(as_list(g, n)?);
        }
    }
    g.list(&all).map(Answer::Now)
}

fn now(g: Hosted, stage: &mut Stage, args: &[Value]) -> R<Answer> {
    let [] = g.exactly(args)?;
    Ok(Answer::Now(Value::Integer(stage.now)))
}

fn begin(g: Hosted, stage: &mut Stage, args: &[Value]) -> R<Answer> {
    let [who, job] = g.exactly(args)?;
    let seat = Seat {
        who: named(g, *who)?,
        job: Some(g.keep(*job)?),
        parked: None,
        listens: None,
        woken: None,
        hears: false,
        stamp: 0,
    };
    stage.seats.push(seat);
    stage.appoint(stage.seats.len() - 1, stage.now);
    Ok(Answer::Now(Value::Inert))
}

/// An error, said for a person: its bar, and where in the song it happened.
fn said(g: &Grift<Stage>, at: i64, who: &str, e: &Error) -> String {
    let mut text = TextBuffer::new();
    let told = g.describe(e, &mut text, 4096);
    let more = if told.is_ok() { "" } else { " (cut)" };
    let bar = at as f64 / BAR as f64 + 1.0;
    format!("{who}, bar {bar:.2}: {}{more}", text.as_str())
}

/// A page's lists, by name: the parts somebody may write anew.
struct Watched {
    name: String,
    symbol: Symbol,
    was: Kept,
    text: String,
}

fn text_of(g: &Grift<Stage>, v: &Value) -> R<String> {
    let mut text = TextBuffer::new();
    g.write(v, &mut text)?;
    Ok(text.as_str().to_owned())
}

/// The song `text` writes, played to its end: until everyone listens and
/// nobody plays.
pub fn played(file: &str, text: &str) -> Result<Played, String> {
    let from = std::time::Instant::now();
    let mut g: Grift<Stage> = Grift::new().map_err(|_| "no grift")?;
    let start = from.elapsed().as_secs_f64() * 1e3;
    let mut stage = Stage::default();
    match run(&mut g, &mut stage, file, text) {
        Ok(done) => Ok(Played { start, ..done }),
        Err(e) => {
            let who = stage.who();
            Err(said(&g, stage.now, &who, &e))
        }
    }
}

fn run(g: &mut Grift<Stage>, stage: &mut Stage, file: &str, text: &str) -> R<Played> {
    let words: [(&str, grift::HostFunction<Stage>); 6] = [
        ("play", play),
        ("wait", wait),
        ("hear", hear),
        ("heard", heard),
        ("now", now),
        ("begin", begin),
    ];
    for (name, f) in words {
        let f = g.host_function(name, f)?;
        g.define(name, f)?;
    }
    // (Words that mean themselves.)
    for name in DRUMS.iter().chain(&["anyone", "ever", "open", "-", "="]) {
        let s = Value::Symbol(g.symbol(name)?);
        g.define(name, s)?;
    }
    let top = g.top_level();
    g.evaluate_in(stage, &top, file, text)?;
    let mut watched = Vec::new();
    for symbol in g.names(&top)? {
        let Some(v) = g.lookup(&top, &symbol)? else {
            continue;
        };
        if g.as_pair(&v)?.is_some() {
            watched.push(Watched {
                name: g.symbol_name(&symbol)?.to_owned(),
                symbol,
                text: text_of(g, &v)?,
                was: g.keep(v)?,
            });
        }
    }
    let mut out = Played::default();
    while let Some(Reverse((at, seat, stamp))) = stage.due.pop() {
        let Some(s) = stage.seats.get_mut(seat).filter(|s| s.stamp == stamp) else {
            continue;
        };
        let (job, parked, woken) = (s.job.take(), s.parked.take(), s.woken.take());
        let hears = std::mem::take(&mut s.hears);
        s.listens = None;
        (stage.now, stage.current) = (at, seat);
        if at > LONGEST {
            return Err(g.error("never-ends", &[]));
        }
        let ran = match (job, parked) {
            (Some(job), _) => {
                let f = g.kept(&job)?;
                g.release(job).map_err(|e| e.0)?;
                g.start(stage, &f, &[])?
            }
            (None, Some(parked)) => {
                let note = woken.and_then(|i| stage.notes.get(i).cloned());
                let answer = match note {
                    Some(n) => as_list(&mut HostCall::from(&mut *g), &n)?,
                    None if hears => Value::EmptyList,
                    None => Value::Inert,
                };
                g.resume(stage, parked, Ok(answer))?
            }
            (None, None) => continue,
        };
        if let (Ran::Parked(p), Some(s)) = (ran, stage.seats.get_mut(seat)) {
            s.parked = Some(p);
        }
        out.turns += 1;
        out.bytes = out.bytes.max(g.memory_held());
        for w in &mut watched {
            let Some(v) = g.lookup(&top, &w.symbol)? else {
                continue;
            };
            if v == g.kept(&w.was)? {
                continue;
            }
            let text = text_of(g, &v)?;
            let was = std::mem::replace(&mut w.was, g.keep(v)?);
            g.release(was).map_err(|e| e.0)?;
            if text != w.text {
                w.text.clone_from(&text);
                let (who, part) = (stage.who(), w.name.clone());
                out.rewritings.push(Rewriting {
                    at,
                    who,
                    part,
                    text,
                });
            }
        }
        // (Where on the page the bar stands that the first seat says: grift knows
        // the line of a list, not its column, nor the place of a number.)
        if at % BAR == 0 && seat == 0 {
            let this = g.symbol("this-bar")?;
            if let Some(v) = g.lookup(&top, &this)?
                && g.as_pair(&v)?.is_some()
            {
                let line = g.position(&v)?.map(|p| p.1);
                out.said.push(Said { at, line });
            }
        }
    }
    // Everyone listens and nobody plays. Whoever still waits is given up, and
    // what they had to put away they put away.
    for i in 0..stage.seats.len() {
        stage.current = i;
        let parked = stage.seats.get_mut(i).and_then(|s| s.parked.take());
        if let Some(parked) = parked {
            let over = g.limit("song-over", &[]);
            match g.resume(stage, parked, Err(over)) {
                Err(e) if !e.error.limit => return Err(e.error),
                _ => {}
            }
        }
    }
    let ends = stage.notes.iter().map(|n| n.at + n.length.max(1));
    out.end = (ends.max().unwrap_or(0) + BAR - 1) / BAR * BAR;
    stage.now = out.end;
    for who in stage.open.keys().cloned().collect::<Vec<_>>() {
        stage.let_go(&who);
    }
    out.notes = std::mem::take(&mut stage.notes);
    Ok(out)
}

/// Every note and every rewriting, a line each: `who what at length force`.
pub fn lines(played: &Played) -> String {
    let mut out = Vec::new();
    for n in &played.notes {
        let what = match n.what {
            What::Pitch(a, b) if a == b => a.to_string(),
            What::Pitch(a, b) => format!("{a}>{b}"),
            What::Drum(d) => d.to_owned(),
        };
        out.push(format!(
            "{} {what} {} {} {}",
            n.who, n.at, n.length, n.force
        ));
    }
    for w in &played.rewritings {
        let bar = w.at as f64 / BAR as f64 + 1.0;
        out.push(format!(
            "; bar {bar:.2}: {} rewrites {}: {}",
            w.who, w.part, w.text
        ));
    }
    out.join("\n") + "\n"
}
