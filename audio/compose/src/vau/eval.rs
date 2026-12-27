//! The evaluator. An operator is handed its operands as they were written
//! and the place it was called from, and decides whether, when and in what
//! world to play them (Shutt's `vau`: an operand marked `'` arrives
//! unplayed, any other is played first, which is all a function is).
//!
//! A place ([`Here`]) is two things. Its names are lexical: a word means
//! what it meant where the operator was written. Its world is dynamic: the
//! key, the heat, the room and where in the song it is are the caller's, so
//! a phrase is performed anew wherever it is called.

use super::music::{Air, Light, Music, Taken, Told};
use super::prims;
use super::read::{At, Fault, Form, Node, read};
use crate::pattern::time::{Q, Refused};
use crate::pattern::tower::Scale;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

pub type R<T> = Result<T, Fault>;

/// What is around a phrase while it is played.
#[derive(Clone, Debug, PartialEq)]
pub struct World {
    /// The tonic's pitch class, the mode, and the octave degree 1 is in.
    pub key: i32,
    pub mode: Scale,
    pub octave: i64,
    /// The degrees turned about the tonic: mirrored if `flip`, then moved
    /// `shift` steps of the mode (x -> ±x + shift, x the degree less one).
    pub shift: i64,
    pub flip: bool,
    /// How hard it is meant, 0..1.
    pub heat: f64,
    /// dB on every note.
    pub loud: f64,
    pub room: f64,
    pub echo: f64,
    pub dark: f64,
    /// How far behind the beat things may fall, how unlike each other a
    /// drum's strokes are, and how much the air moves on its own (0..1).
    pub loose: f64,
    pub varied: f64,
    pub moving: f64,
    /// How a scene swings that does not as the song does.
    pub swing: Option<f64>,
    /// How many bars there are to fill, where in the song they start, and
    /// how many times round this is.
    pub bars: Q,
    pub now: Q,
    pub pass: i64,
    /// How far a song that goes on `until` it is long enough has got (0..1).
    pub along: f64,
    /// What kind of section this is, how many of the kind there have been
    /// (this one among them), and what kind comes after it, if one does.
    pub role: Rc<str>,
    pub round: i64,
    pub next: Rc<str>,
    /// The player being given this, if one is.
    pub who: Option<Rc<str>>,
    /// The chords this is heard over, if the section says.
    pub ground: Option<Rc<super::ground::Ground>>,
}

impl Default for World {
    fn default() -> Self {
        Self {
            key: 0,
            mode: Scale::Aeolian,
            octave: 4,
            shift: 0,
            flip: false,
            heat: 0.7,
            loud: 0.0,
            room: 0.0,
            echo: 0.0,
            dark: 0.0,
            loose: 0.0,
            varied: 0.0,
            moving: 0.0,
            swing: None,
            bars: Q::BAR,
            now: Q::ZERO,
            pass: 0,
            along: 0.0,
            role: "".into(),
            round: 0,
            next: "".into(),
            who: None,
            ground: None,
        }
    }
}

pub const SETTINGS: [&str; 16] = [
    "key", "mode", "octave", "shift", "flip", "heat", "loud", "room", "echo", "dark", "loose",
    "varied", "moving", "bars", "now", "pass",
];

impl World {
    pub fn air(&self) -> Air {
        // (Three slow noises, a golden ratio apart: they never line up.)
        let now = self.now.to_f64() / 3.0;
        let sway = |k: f64| self.moving * super::chance::drift(k as u64, now * k);
        Air {
            room: (self.room + 5.0 * sway(1.0)) as f32,
            echo: self.echo as f32,
            dark: (self.dark + 0.45 * sway(1.618).abs()).clamp(0.0, 1.0) as f32,
        }
    }

    /// How loud a note meant at `vel` is played here.
    pub fn vel(&self, vel: f64) -> f32 {
        let lean = 0.62 + 0.42 * self.heat.clamp(0.0, 1.0);
        (vel * lean * 10f64.powf(self.loud / 20.0)).clamp(0.02, 1.0) as f32
    }

    /// How hard a drum meant at `vel` is struck here: a drummer in a cool
    /// section holds back more than a singer does.
    pub fn strike(&self, vel: f64) -> f32 {
        let back = 8.0 * (0.85 - self.heat).clamp(0.0, 0.85);
        (f64::from(self.vel(vel)) * 10f64.powf(-back / 20.0)).clamp(0.02, 1.0) as f32
    }

    /// The pitch of a degree of the scale (1 the tonic, 8 an octave up), as
    /// a MIDI number; none if it is past what a number holds.
    pub fn degree(&self, d: i64) -> Option<i64> {
        let steps = self.mode.steps();
        let n = i64::try_from(steps.len()).ok().filter(|n| *n > 0)?;
        let x = if self.flip {
            1i64.checked_sub(d)?
        } else {
            d.checked_sub(1)?
        };
        let x = x.checked_add(self.shift)?;
        let step = steps.get(usize::try_from(x.rem_euclid(n)).ok()?).copied();
        let octave = self.octave.checked_add(1)?.checked_add(x.div_euclid(n))?;
        let at = i64::from(self.key).checked_add(octave.checked_mul(12)?)?;
        at.checked_add(i64::from(step.unwrap_or(0)))
    }
}

/// Where an expression is: what its words mean, and the world around it.
#[derive(Clone)]
pub struct Here {
    pub names: Rc<Names>,
    pub world: Rc<World>,
}

/// What names mean in one place.
type Frame = Rc<RefCell<BTreeMap<Rc<str>, Value>>>;

/// A name that was written: where, which, and what was there before, if anything
/// was.
type Written = (Frame, Rc<str>, Option<Value>);

/// What was written among the names while it was only imagined.
#[derive(Default)]
struct Journal {
    open: Cell<u32>,
    written: RefCell<Vec<Written>>,
}

#[derive(Default)]
pub struct Names {
    own: Frame,
    /// Operators whose names mean something else besides by now.
    hidden: Frame,
    up: Option<Rc<Names>>,
    /// One for all the names of an evaluator.
    journal: Rc<Journal>,
}

impl Names {
    pub fn under(up: &Rc<Names>) -> Rc<Names> {
        Rc::new(Names {
            own: Frame::default(),
            hidden: Frame::default(),
            up: Some(up.clone()),
            journal: up.journal.clone(),
        })
    }

    /// All that is ever written among names is written here.
    fn put(&self, frame: &Frame, name: Rc<str>, v: Value) -> Option<Value> {
        let old = frame.borrow_mut().insert(name.clone(), v);
        if self.journal.open.get() > 0 {
            let mut written = self.journal.written.borrow_mut();
            written.push((frame.clone(), name, old.clone()));
        }
        old
    }

    /// From here on what is written is kept in mind, until it is [`undone`].
    ///
    /// [`undone`]: Names::undone
    fn imagining(&self) -> usize {
        self.journal.open.set(self.journal.open.get() + 1);
        KEPT_ANSWERS.with(|k| {
            let mut k = k.borrow_mut();
            let now = k.changes;
            k.looks.push(now);
        });
        self.journal.written.borrow().len()
    }

    /// Every name as it was when `since` was said, the last written first.
    fn undone(&self, since: usize) {
        self.journal.open.set(self.journal.open.get() - 1);
        KEPT_ANSWERS.with(|k| {
            let mut k = k.borrow_mut();
            if k.looks.pop() != Some(k.changes) {
                k.forget();
            }
        });
        loop {
            let last = {
                let mut written = self.journal.written.borrow_mut();
                if written.len() <= since {
                    return;
                }
                written.pop()
            };
            let Some((frame, name, was)) = last else {
                return;
            };
            // (Let go of outside of the frame: what goes may hold it.)
            let gone = match was {
                Some(was) => frame.borrow_mut().insert(name, was),
                None => frame.borrow_mut().remove(&name),
            };
            drop(gone);
        }
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        let own = self.own.borrow().get(name).cloned();
        own.or_else(|| self.up.as_ref()?.get(name))
    }

    pub fn set(&self, name: Rc<str>, v: Value) {
        let op = matches!(v, Value::Op(_));
        let old = self.put(&self.own, name.clone(), v);
        if let (Some(old @ Value::Op(_)), false) = (old, op) {
            self.put(&self.hidden, name, old);
        }
    }

    /// The operator under a name that means something else, a page's phrase
    /// say: before operands only an operator can stand, so a book that calls
    /// it still has it. None if the name is an operator's as it is.
    pub fn under_it(&self, name: &str) -> Option<Value> {
        self.under_and_shown(name).0
    }

    /// That operator, and what the name means itself ([`Names::get`]): both are
    /// asked of every call, and found on one way up.
    fn under_and_shown(&self, name: &str) -> (Option<Value>, Option<Value>) {
        let own = self.own.borrow().get(name).cloned();
        let up = self.up.as_ref();
        if let Some(op) = self.hidden.borrow().get(name) {
            let under = (!matches!(own, Some(Value::Op(_)))).then(|| op.clone());
            return (under, own.or_else(|| up?.get(name)));
        }
        match own {
            // (A phrase can be another name for an operator.)
            Some(Value::Op(_) | Value::Prim(_) | Value::Player(_) | Value::Phrase(_)) => {
                (None, own)
            }
            Some(_) => (up.and_then(|up| up.operator(name)), own),
            None => up.map_or((None, None), |up| up.under_and_shown(name)),
        }
    }

    /// The operator a name is somewhere from here on up.
    fn operator(&self, name: &str) -> Option<Value> {
        if let Some(op @ Value::Op(_)) = self.own.borrow().get(name) {
            return Some(op.clone());
        }
        let hidden = self.hidden.borrow().get(name).cloned();
        hidden.or_else(|| self.up.as_ref()?.operator(name))
    }

    /// Changes what a name means where it was defined: everyone who says it
    /// from now on says the new thing. Whether there is such a name.
    pub fn change(&self, name: &str, v: Value) -> bool {
        if self.own.borrow().contains_key(name) {
            self.put(&self.own, name.into(), v);
            KEPT_ANSWERS.with(|k| k.borrow_mut().forget());
            return true;
        }
        self.up.as_ref().is_some_and(|up| up.change(name, v))
    }

    fn all(&self, out: &mut Vec<Rc<str>>) {
        out.extend(self.own.borrow().keys().cloned());
        if let Some(up) = &self.up {
            up.all(out);
        }
    }
}

#[derive(Clone)]
pub enum Value {
    Nothing,
    Num(Q),
    Text(Rc<str>),
    /// An expression, unplayed.
    Code(Node),
    List(Rc<Vec<Value>>),
    Music(Rc<Music>),
    Op(Rc<Op>),
    Prim(prims::Prim),
    Here(Here),
    /// An expression played anew each time its name is said.
    Phrase(Rc<(Node, Rc<Names>)>),
    Player(Rc<str>),
    /// How a number moves.
    Way(Rc<super::ways::Way>),
}

impl Value {
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Nothing => "nothing",
            Value::Num(_) => "a number",
            Value::Text(_) => "a text",
            Value::Code(_) => "an unplayed expression",
            Value::List(_) => "a list",
            Value::Music(_) => "music",
            Value::Op(_) | Value::Prim(_) => "an operator",
            Value::Here(_) => "a place",
            Value::Phrase(_) => "a phrase",
            Value::Player(_) => "a player",
            Value::Way(_) => "how something is turned",
        }
    }
}

pub struct Param {
    pub name: Rc<str>,
    pub played: bool,
}

/// An operator written in the language.
pub struct Op {
    pub params: Vec<Param>,
    /// The last parameter takes all that is left (`...name`).
    pub rest: bool,
    pub here: Rc<str>,
    pub body: Vec<Node>,
    pub names: Rc<Names>,
}

/// The most expressions one song may evaluate, and how deep. (A long song cut
/// up in every bar takes some 400,000, in a tenth of a second: this is for
/// one that never ends.)
const MOST: u32 = 2_000_000;
const DEEPEST: u32 = 160;
/// The most one song may write out by going round: copies of events, bars
/// of tape, steps of a pattern or an arpeggio.
const MOST_MADE: u64 = 1_000_000;

/// A section's lines and the place they are played in.
#[derive(Clone)]
pub struct Section {
    pub lines: Vec<Node>,
    pub place: Here,
    /// What each player listened to plays in it.
    pub heard: BTreeMap<Rc<str>, Rc<Music>>,
    /// Who is being listened to just now.
    pub asked: Vec<Rc<str>>,
    /// What was heard of whom, from which bar, for how many: everyone who
    /// listens there hears the same.
    pub windows: Vec<(Rc<str>, Q, Q, Rc<Music>)>,
    /// What `edits` said of one of those, by kind.
    pub read_off: Vec<(Rc<Music>, Rc<str>, Rc<str>)>,
}

impl Section {
    pub fn of(lines: &[Node], place: &Here) -> Self {
        Self {
            lines: lines.to_vec(),
            place: place.clone(),
            heard: BTreeMap::new(),
            asked: Vec::new(),
            windows: Vec::new(),
            read_off: Vec::new(),
        }
    }
}

/// What a section's lines played over some of its bars, before anyone's hands
/// or breath were in it, for whoever asks what was just heard.
#[derive(Clone)]
pub struct Stretch {
    /// Bars of the song, as they are written: these, of a section begun there.
    pub from: Q,
    pub to: Q,
    pub begun: Q,
    pub lines: Vec<Rc<Music>>,
}

/// How many of those are kept.
const KEPT: usize = 32;

/// Finds the text a `(use "name")` names.
pub type Books = Box<dyn Fn(&str) -> Option<String>>;

pub struct Eval {
    steps: u32,
    depth: u32,
    made: u64,
    pub song: super::play::Song,
    pub takes: BTreeMap<Rc<str>, Rc<Taken>>,
    /// What the words of each take's expression stood for as it was played.
    pub meant: BTreeMap<Rc<str>, Vec<(Rc<str>, Value)>>,
    /// The page's own name: what is evaluated on it is told.
    pub page: Rc<str>,
    /// The innermost expression of the page being evaluated.
    pub site: Option<At>,
    /// The calls that are something else next time round, and what.
    pub became: Vec<(Node, Node)>,
    /// The calls being evaluated.
    pub calls: Vec<Node>,
    /// The word book's words: a song may not call something else by one.
    pub words: std::collections::BTreeSet<Rc<str>>,
    /// Where operators and phrases were defined: each holds its names and
    /// is held by them, so they are let go together.
    pub defined: Vec<Rc<Names>>,
    /// The calls being evaluated, and what an operator has written and plays: the
    /// innermost is what is told of a step. (Written out there, and nowhere else.)
    pub said: Vec<Node>,
    /// What each of them has played to cut up, told once however many
    /// pieces of it there are.
    pub aside: Vec<Vec<Told>>,
    /// The section being played: its lines, for whoever listens to another.
    pub section: Option<Section>,
    /// What each version was a version of, as the page has it.
    pub firsts: BTreeMap<usize, Node>,
    /// Each version itself, and the phrase being rewritten, if one is.
    pub made_of: BTreeMap<usize, Node>,
    pub rewriting: Option<Rc<str>>,
    /// What was played last, the latest at the end.
    pub stretches: Vec<Stretch>,
    /// The section of the song that was played last, as it was said.
    pub scene: Option<Node>,
    /// What joins the section before to the next, until that is there.
    pub seam: Option<Music>,
    /// Whether a section is played as it begins, to its end: without what it
    /// rewrites on its way.
    pub first_round: bool,
    /// Of the next section that is played, only what these play is wanted.
    pub wanted: Option<Vec<Rc<str>>>,
    /// Whether all this is only looked at, and will not have been.
    pub imagining: bool,
    /// What was rewritten since the last section: told with the next.
    pub between: Vec<Told>,
    /// Which of its book's songs is being written.
    pub number: u64,
    /// Which book is writing: no two draw alike.
    pub book: u64,
    /// Who is in the band already.
    pub hired: Vec<String>,
    /// How many things have been drawn by chance.
    pub drawn: BTreeMap<Rc<str>, u64>,
    /// The song claims are being made of, if any are.
    pub case: Option<super::facts::Case>,
    /// Nobody plays it: no hands, no breath, no slowing at the end.
    pub as_written: bool,
    pub books: Books,
}

impl Drop for Eval {
    fn drop(&mut self) {
        for names in &self.defined {
            names.own.borrow_mut().clear();
            names.hidden.borrow_mut().clear();
        }
    }
}

impl Eval {
    /// Defines an operator or a phrase where `here` is.
    pub fn define(&mut self, name: &str, v: Value, here: &Here) {
        KEPT_ANSWERS.with(|k| k.borrow_mut().forget());
        here.names.set(name.into(), v);
        if !self.defined.iter().any(|n| Rc::ptr_eq(n, &here.names)) {
            self.defined.push(here.names.clone());
        }
    }

    pub fn new(books: Books) -> Self {
        Self {
            steps: 0,
            depth: 0,
            made: 0,
            song: super::play::Song::default(),
            takes: BTreeMap::new(),
            meant: BTreeMap::new(),
            page: "".into(),
            site: None,
            became: Vec::new(),
            calls: Vec::new(),
            words: Default::default(),
            defined: Vec::new(),
            said: Vec::new(),
            aside: Vec::new(),
            section: None,
            stretches: Vec::new(),
            scene: None,
            seam: None,
            first_round: false,
            wanted: None,
            imagining: false,
            between: Vec::new(),
            firsts: BTreeMap::new(),
            made_of: BTreeMap::new(),
            rewriting: None,
            number: 0,
            book: 0,
            hired: Vec::new(),
            drawn: BTreeMap::new(),
            case: None,
            as_written: false,
            books,
        }
    }

    /// Every tree of a text, in turn.
    pub fn text(&mut self, file: &str, text: &str, here: &Here) -> R<()> {
        for node in read(file, text)? {
            self.eval(&node, here)?;
        }
        Ok(())
    }

    /// What `play` comes to if it were played, and nothing left of it, whether
    /// it comes to anything or is refused: every phrase, version, choice by
    /// chance, loop, take and hand hired is again what it was, as if nobody had
    /// asked. (But the counts of what a song may do: that it is asked for is work
    /// done.)
    pub fn imagined<T>(&mut self, here: &Here, play: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let versions = self.song.versions.len();
        let (said, calls, aside) = (self.said.len(), self.calls.len(), self.aside.len());
        let (defined, scene) = (self.defined.len(), self.scene.clone());
        let (site, rewriting) = (self.site.clone(), self.rewriting.clone());
        let (section, seam) = (self.section.clone(), self.seam.clone());
        let stretches = self.stretches.clone();
        let between = std::mem::take(&mut self.between);
        let (drawn, became) = (self.drawn.clone(), self.became.clone());
        let (takes, meant) = (self.takes.clone(), self.meant.clone());
        let (firsts, made_of) = (self.firsts.clone(), self.made_of.clone());
        let hired = self.hired.clone();
        let outer = std::mem::replace(&mut self.imagining, true);
        let since = here.names.imagining();
        self.aside.push(Vec::new());
        let made = play(self);
        here.names.undone(since);
        self.imagining = outer;
        self.song.versions.truncate(versions);
        self.said.truncate(said);
        self.calls.truncate(calls);
        self.aside.truncate(aside);
        self.defined.truncate(defined);
        (self.site, self.rewriting) = (site, rewriting);
        (self.section, self.seam, self.scene) = (section, seam, scene);
        self.stretches = stretches;
        self.between = between;
        (self.drawn, self.became) = (drawn, became);
        (self.takes, self.meant) = (takes, meant);
        (self.firsts, self.made_of) = (firsts, made_of);
        self.hired = hired;
        made
    }

    /// Takes out of a music that was [`Eval::imagined`] what it would tell of
    /// versions that never were, on its tapes too: what was written in one is
    /// `call`'s.
    pub fn forget_what_is_not(&self, call: &Node, m: &mut Music) {
        let last = self.song.versions.len();
        disowned(call, m, &|at| version_of(at).is_some_and(|v| v >= last));
        m.told.retain(|t| t.made.is_none_or(|v| v < last));
    }

    /// That `node` is about to write out `n` more things: refused, before
    /// any is made, past what a song may.
    pub fn making(&mut self, node: &Node, n: u64) -> R<()> {
        self.made = self.made.saturating_add(n);
        if self.made > MOST_MADE {
            return node.fault(format!(
                "this writes out more than a song may ({MOST_MADE} notes, bars and steps)"
            ));
        }
        Ok(())
    }

    /// How many steps it has taken: what a page costs, whoever's machine it is.
    #[cfg(test)]
    pub fn steps(&self) -> u32 {
        self.steps
    }

    /// One step more, and one deeper, if it may.
    fn may(&mut self, node: &Node) -> R<()> {
        self.steps += 1;
        if self.steps > MOST {
            return node.fault(format!(
                "still going after {MOST} steps: does this ever end?"
            ));
        }
        if self.depth >= DEEPEST {
            return node.fault(format!("{DEEPEST} deep: does this call itself forever?"));
        }
        Ok(())
    }

    pub fn eval(&mut self, node: &Node, here: &Here) -> R<Value> {
        self.may(node)?;
        self.depth += 1;
        let mine = self.on_page(&node.at);
        let outer = self.site.clone();
        if mine {
            self.site = Some(node.at.clone());
        }
        let v = self.step(node, here);
        self.site = outer;
        self.depth -= 1;
        match v? {
            Value::Music(mut m) if mine => {
                let told = Told {
                    site: node.at.clone(),
                    at: Q::ZERO,
                    len: m.len.0,
                    who: here.world.who.clone(),
                    wrote: None,
                    made: None,
                };
                Rc::make_mut(&mut m).told.insert(0, told);
                Ok(Value::Music(m))
            }
            v => Ok(v),
        }
    }

    fn step(&mut self, node: &Node, here: &Here) -> R<Value> {
        match &node.form {
            Form::Remark(_) => Ok(Value::Nothing),
            Form::Num(n, _) => Ok(Value::Num(*n)),
            Form::Text(t) => Ok(Value::Text(t.clone())),
            Form::Played(m, _) => Ok(Value::Music(m.clone())),
            Form::Word(w) => match self.lookup(w, here) {
                Some(Value::Phrase(p)) => self.eval(
                    &p.0,
                    &Here {
                        names: p.1.clone(),
                        world: here.world.clone(),
                    },
                ),
                // (A place is where it was said, but time has gone on.)
                Some(Value::Here(h)) => Ok(Value::Here(changed(&h, |w| {
                    w.now = here.world.now;
                }))),
                Some(v) => Ok(v),
                None => node.fault(unknown(w, here)),
            },
            Form::List(items) => {
                let items: Vec<Node> = (items.iter())
                    .filter(|x| !matches!(x.form, Form::Remark(_)))
                    .cloned()
                    .collect();
                let Some((head, operands)) = items.split_first() else {
                    return Ok(Value::Nothing);
                };
                let (under, shown) =
                    (head.word()).map_or((None, None), |w| here.names.under_and_shown(w));
                // (A player is who the page says: a book that has an operator of
                // the name calls that.)
                let player = matches!(shown, Some(Value::Player(_))) && self.on_page(&head.at);
                let built_in = || head.word().and_then(prims::named).map(Value::Prim);
                let head_is = match (under.filter(|_| !player), shown.or_else(built_in)) {
                    (Some(op), _) => op,
                    // (Nothing is left to be found out: a step, as if it were.)
                    (None, Some(it @ (Value::Op(_) | Value::Prim(_) | Value::Player(_)))) => {
                        self.may(head)?;
                        it
                    }
                    _ => self.eval(head, here)?,
                };
                match head_is {
                    Value::Op(op) => self.answered(&op, node, operands, here),
                    Value::Prim(p) => {
                        if !head.word().is_some_and(|w| PURE.contains(&w)) {
                            KEPT_ANSWERS.with(|k| k.borrow_mut().asked += 1);
                        }
                        p(self, node, operands, here)
                    }
                    Value::Player(name) => prims::given(self, node, &name, operands, here),
                    other => head.fault(format!("{head} is {}, not an operator", other.kind())),
                }
            }
        }
    }

    /// Scratch: what a call on the page comes to, once until anything is rewritten,
    /// if nothing but words that always say the same went into it.
    fn answered(&mut self, op: &Op, node: &Node, operands: &[Node], here: &Here) -> R<Value> {
        if !KEEPS.load(std::sync::atomic::Ordering::Relaxed) || !self.on_page(&node.at) {
            return self.operate(op, node, operands, here);
        }
        let key = (
            node.at.file.clone(),
            node.at.line,
            node.at.col,
            Rc::as_ptr(&here.names) as usize,
        );
        let known = KEPT_ANSWERS.with(|k| {
            let k = k.borrow();
            let all = k.known.get(&key)?;
            all.iter().find(|a| a.0 == *node).map(|a| a.2.clone())
        });
        if let Some(v) = known {
            return Ok(v);
        }
        let (asked, changes) = KEPT_ANSWERS.with(|k| (k.borrow().asked, k.borrow().changes));
        let v = self.operate(op, node, operands, here)?;
        if matches!(v, Value::Code(_) | Value::Text(_) | Value::Num(_)) {
            KEPT_ANSWERS.with(|k| {
                let mut k = k.borrow_mut();
                if (k.asked, k.changes) == (asked, changes) {
                    let one = (node.clone(), here.names.clone(), v.clone());
                    k.known.entry(key).or_default().push(one);
                }
            });
        }
        Ok(v)
    }

    pub fn lookup(&self, w: &str, here: &Here) -> Option<Value> {
        here.names
            .get(w)
            .or_else(|| prims::named(w).map(Value::Prim))
            .or_else(|| {
                self.case.as_ref()?;
                super::facts::named(w).map(Value::Prim)
            })
    }

    /// Bind the operands, played or not as each parameter asks, and
    /// evaluate the body: the operator's own names, the caller's world.
    fn operate(&mut self, op: &Op, call: &Node, operands: &[Node], here: &Here) -> R<Value> {
        let least = op.params.len() - usize::from(op.rest);
        if operands.len() < least || (!op.rest && operands.len() > least) {
            return call.fault(format!(
                "{} takes {}{least} operands and was given {}",
                call.head().unwrap_or("this"),
                if op.rest { "at least " } else { "" },
                operands.len()
            ));
        }
        let names = Names::under(&op.names);
        let mut given = operands.iter();
        for (i, p) in op.params.iter().enumerate() {
            let take = |ev: &mut Self, x: &Node| {
                if p.played {
                    ev.eval(x, here)
                } else {
                    Ok(Value::Code(x.clone()))
                }
            };
            let v = if op.rest && i == least {
                let mut all = Vec::new();
                for x in given.by_ref() {
                    all.push(take(self, x)?);
                }
                Value::List(Rc::new(all))
            } else {
                match given.next() {
                    Some(x) => take(self, x)?,
                    None => Value::Nothing,
                }
            };
            names.set(p.name.clone(), v);
        }
        names.set(op.here.clone(), Value::Here(here.clone()));
        let inside = Here {
            names,
            world: here.world.clone(),
        };
        self.said.push(call.clone());
        self.calls.push(call.clone());
        self.aside.push(Vec::new());
        let mut last = Ok(Value::Nothing);
        for b in &op.body {
            last = self.eval(b, &inside);
            if last.is_err() {
                break;
            }
        }
        self.said.pop();
        self.calls.pop();
        let aside = self.aside.pop().unwrap_or_default();
        match last? {
            Value::Music(mut m) if !aside.is_empty() => {
                let whole = Music {
                    len: m.len,
                    events: Vec::new(),
                    told: aside,
                };
                let heard = whole.slice(Q::ZERO, m.len.0).blame(call)?;
                Rc::make_mut(&mut m).told.extend(heard.told);
                Ok(Value::Music(m))
            }
            v => Ok(v),
        }
    }

    /// The word book, its words from now on taken.
    pub fn learn(&mut self, words: &str, here: &Here) -> R<()> {
        self.text("words.vau", words, here)?;
        self.words = here.names.own.borrow().keys().cloned().collect();
        self.words.extend(prims::words().map(Rc::from));
        Ok(())
    }

    /// Refuses a name that already means something.
    pub fn fresh(&self, node: &Node, name: &str) -> R<()> {
        if self.words.contains(name) {
            return node.fault(format!(
                "`{name}` is a word already: call it something else"
            ));
        }
        Ok(())
    }

    /// The next number by chance, 0..1 (see [`super::chance::share`]).
    pub fn draw(&mut self, call: &Node) -> f64 {
        // (Each choice draws from its own, known by how it is written: a
        // choice added to a book moves none of the others.)
        self.draw_as(&call.to_string())
    }

    /// The next draw of the choice known by `name`.
    pub fn draw_as(&mut self, name: &str) -> f64 {
        let by: Rc<str> = name.into();
        let place = seed::mix(self.book, seed::from_text(&by));
        let nth = self.drawn.entry(by).or_insert(0);
        *nth += 1;
        super::chance::share(seed::mix(place, *nth), self.number)
    }

    /// What is drawn in here is drawn by itself, known by `key`: it moves nothing
    /// drawn elsewhere, and nothing elsewhere moves it.
    pub fn apart<T>(&mut self, key: &str, asked: impl FnOnce(&mut Self) -> T) -> T {
        let drawn = std::mem::take(&mut self.drawn);
        let book = self.book;
        self.book = seed::mix(book, seed::from_text(key));
        let got = asked(self);
        (self.drawn, self.book) = (drawn, book);
        got
    }

    /// The light of a note `node` writes, if it is on the page.
    pub fn light(&self, node: &Node, here: &Here) -> Option<Light> {
        self.on_page(&node.at).then(|| Light {
            who: here.world.who.clone(),
        })
    }

    /// That `said` was rewritten, for as long as from `at` in a music.
    pub fn wrote(&self, said: &str, wrote: &str, at: Q, len: Q, here: &Here) -> Option<Told> {
        Some(Told {
            site: self.site.clone()?,
            at,
            len,
            who: here.world.who.clone(),
            wrote: Some((said.into(), wrote.into())),
            made: None,
        })
    }

    /// That this was played, for whoever asks later.
    pub fn keep(&mut self, played: Stretch) {
        if self.stretches.len() >= KEPT {
            self.stretches.remove(0);
        }
        self.stretches.push(played);
    }

    /// Whether that is written on the page, or in what the page became.
    pub fn on_page(&self, at: &At) -> bool {
        (at.file.strip_prefix(&*self.page)).is_some_and(|v| v.is_empty() || v.starts_with(VERSION))
    }

    /// `n` as the song's next version of something: laid out as a page is,
    /// each of its expressions where it stands in that text, and the text.
    pub fn version(&self, n: &Node) -> R<(Node, String)> {
        let file = version_file(&self.page, self.song.versions.len());
        let text = super::read::close(std::slice::from_ref(n));
        let text = text.trim_end();
        let laid = read(&file, text)?;
        // (Only its places are taken from there: music played already has no
        // text that says it.)
        Ok((
            laid.first().map_or_else(|| n.clone(), |l| stood(n, l)),
            text.to_owned(),
        ))
    }

    // ---- What an operand must come to ----------------------------------

    pub fn num(&mut self, node: &Node, here: &Here) -> R<Q> {
        match self.eval(node, here)? {
            Value::Num(q) => Ok(q),
            other => node.fault(format!("{node} should be a number and is {}", other.kind())),
        }
    }

    pub fn whole(&mut self, node: &Node, here: &Here) -> R<i64> {
        let q = self.num(node, here)?;
        if q.den() == 1 {
            Ok(q.num())
        } else {
            node.fault(format!("{node} should be a whole number"))
        }
    }

    pub fn music(&mut self, node: &Node, here: &Here) -> R<Rc<Music>> {
        let v = self.eval(node, here)?;
        self.as_music(node, v)
    }

    /// Music, or a list of it end to end.
    pub fn as_music(&mut self, node: &Node, v: Value) -> R<Rc<Music>> {
        match v {
            Value::Music(m) => Ok(m),
            Value::Nothing => Ok(Rc::new(Music::default())),
            Value::List(l) => {
                let mut all = Music::default();
                for v in l.iter() {
                    let m = self.as_music(node, v.clone())?;
                    all.then(&m).blame(node)?;
                }
                Ok(Rc::new(all))
            }
            other => node.fault(format!("{node} should be music and is {}", other.kind())),
        }
    }

    /// Operands end to end, each told where in the song it starts.
    pub fn in_turn(&mut self, nodes: &[Node], here: &Here) -> R<Music> {
        let mut all = Music::default();
        for n in nodes {
            let m = self.music(n, &later(n, here, all.len.0)?)?;
            all.then(&m).blame(n)?;
        }
        Ok(all)
    }

    /// The same to be read and not changed: one operand is not copied.
    pub fn uncopied(&mut self, nodes: &[Node], here: &Here) -> R<Rc<Music>> {
        match nodes {
            [one] => self.music(one, here),
            _ => Ok(Rc::new(self.in_turn(nodes, here)?)),
        }
    }

    /// Operands all at once.
    pub fn together(&mut self, nodes: &[Node], here: &Here) -> R<Music> {
        let mut all = Music::default();
        for n in nodes {
            let m = self.music(n, here)?;
            all.over(&m, Q::ZERO).blame(n)?;
        }
        Ok(all)
    }
}

/// Between a page's name and the number of a version of one of its phrases.
const VERSION: char = '~';

/// What was written where `gone` says is written by `call` instead, and lights
/// nothing.
fn disowned(call: &Node, m: &mut Music, gone: &dyn Fn(&At) -> bool) {
    m.told.retain(|t| !gone(&t.site));
    for e in &mut m.events {
        if gone(&e.by) {
            (e.by, e.light) = (call.at.clone(), None);
        }
        if e.line.as_ref().is_some_and(gone) {
            e.line = Some(call.at.clone());
        }
        if let super::music::What::Read(r) = &mut e.what
            && stands_in(&r.reel.music, gone)
        {
            disowned(call, &mut Rc::make_mut(&mut r.reel).music, gone);
        }
    }
}

/// Whether any of it, or of what is on its tapes, was written there.
fn stands_in(m: &Music, gone: &dyn Fn(&At) -> bool) -> bool {
    m.told.iter().any(|t| gone(&t.site))
        || m.events.iter().any(|e| {
            let taped = match &e.what {
                super::music::What::Read(r) => stands_in(&r.reel.music, gone),
                _ => false,
            };
            taped || gone(&e.by) || e.line.as_ref().is_some_and(gone)
        })
}

/// The file the k-th version of a page's phrases stands in.
pub fn version_file(page: &str, k: usize) -> String {
    format!("{page}{VERSION}{k}")
}

/// The version a place is in, if it is not on the page itself.
pub fn version_of(at: &At) -> Option<usize> {
    at.file.rsplit_once(VERSION)?.1.parse().ok()
}

/// `n`, each expression of it where it stands in `laid`, which is the same
/// written out.
fn stood(n: &Node, laid: &Node) -> Node {
    let form = match (n.list(), laid.list()) {
        (Some(a), Some(b)) if a.len() == b.len() => {
            Form::List(a.iter().zip(b).map(|(a, b)| stood(a, b)).collect())
        }
        (Some(a), _) => Form::List(a.iter().map(|x| stood(x, laid)).collect()),
        _ => n.form.clone(),
    };
    laid.saying(form)
}

/// The same place, `by` bars on.
pub fn later(node: &Node, here: &Here, by: Q) -> R<Here> {
    let now = here.world.now.plus(by).blame(node)?;
    Ok(changed(here, |w| w.now = now))
}

/// The same place with its world changed.
pub fn changed(here: &Here, how: impl FnOnce(&mut World)) -> Here {
    let mut world = (*here.world).clone();
    how(&mut world);
    Here {
        names: here.names.clone(),
        world: Rc::new(world),
    }
}

/// What a time or a tape refuses is a fault of the expression that asked it.
pub trait Blame<T> {
    fn blame(self, asked: &Node) -> R<T>;
}

impl<T> Blame<T> for Result<T, Refused> {
    fn blame(self, asked: &Node) -> R<T> {
        self.or_else(|e| asked.fault(e.0))
    }
}

pub fn fault_at(at: &At, said: impl Into<String>) -> Fault {
    Fault {
        at: at.clone(),
        said: said.into(),
    }
}

/// An unknown word, and the known one it is most like.
fn unknown(w: &str, here: &Here) -> String {
    let mut known = Vec::new();
    here.names.all(&mut known);
    known.extend(prims::words().map(Rc::from));
    let near = (known.iter())
        .map(|k| (distance(w, k), k))
        .min()
        .filter(|(d, _)| *d <= 1 + w.len() / 4);
    match near {
        Some((_, k)) => format!("no word `{w}` (did you mean `{k}`?)"),
        None => format!("no word `{w}`"),
    }
}

/// How many letters apart two words are.
pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut next = vec![i + 1];
        for (j, y) in b.iter().enumerate() {
            let get = |r: &[usize], k: usize| r.get(k).copied().unwrap_or(usize::MAX / 2);
            let swap = get(&row, j) + usize::from(x != *y);
            next.push(swap.min(get(&row, j + 1) + 1).min(get(&next, j) + 1));
        }
        row = next;
    }
    row.last().copied().unwrap_or(0)
}

/// Scratch.
pub static KEEPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
type Known = std::collections::HashMap<(Rc<str>, u32, u32, usize), Vec<(Node, Rc<Names>, Value)>>;
#[derive(Default)]
struct Answers {
    known: Known,
    /// How often something was asked that can be another the next time.
    asked: u64,
    changes: u64,
    looks: Vec<u64>,
}
impl Answers {
    fn forget(&mut self) {
        self.changes += 1;
        self.known.clear();
    }
}
thread_local! {
    static KEPT_ANSWERS: std::cell::RefCell<Answers> = std::cell::RefCell::default();
}
const PURE: &[&str] = &[
    "op",
    "vau",
    "let",
    "eval",
    "quote",
    "if",
    "each",
    "source",
    "written-out",
    "is",
    "says",
    "tail",
    "but-last",
    "called",
    "nth",
    "count",
    "override",
    "reword",
    "item-by-item",
    "past",
    "letters",
    "+",
    "-",
    "*",
    "/",
    "mod",
    "floor",
    "join",
    "=",
    "<",
];
