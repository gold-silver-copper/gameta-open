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
use std::cell::RefCell;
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

#[derive(Default)]
pub struct Names {
    own: RefCell<BTreeMap<Rc<str>, Value>>,
    /// Operators whose names mean something else besides by now.
    hidden: RefCell<BTreeMap<Rc<str>, Value>>,
    up: Option<Rc<Names>>,
}

impl Names {
    pub fn under(up: &Rc<Names>) -> Rc<Names> {
        Rc::new(Names {
            own: RefCell::default(),
            hidden: RefCell::default(),
            up: Some(up.clone()),
        })
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        let own = self.own.borrow().get(name).cloned();
        own.or_else(|| self.up.as_ref()?.get(name))
    }

    pub fn set(&self, name: Rc<str>, v: Value) {
        let op = matches!(v, Value::Op(_));
        let old = self.own.borrow_mut().insert(name.clone(), v);
        if let (Some(old @ Value::Op(_)), false) = (old, op) {
            self.hidden.borrow_mut().insert(name, old);
        }
    }

    /// The operator under a name that means something else, a page's phrase
    /// say: before operands only an operator can stand, so a book that calls
    /// it still has it. None if the name is an operator's as it is.
    pub fn under_it(&self, name: &str) -> Option<Value> {
        if let Some(op) = self.hidden.borrow().get(name) {
            let shown = self.own.borrow().get(name).cloned();
            return (!matches!(shown, Some(Value::Op(_)))).then(|| op.clone());
        }
        match self.own.borrow().get(name) {
            // (A phrase can be another name for an operator.)
            Some(Value::Op(_) | Value::Prim(_) | Value::Player(_) | Value::Phrase(_)) => None,
            Some(_) => self.up.as_ref()?.operator(name),
            None => self.up.as_ref()?.under_it(name),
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
        if let Some(old) = self.own.borrow_mut().get_mut(name) {
            *old = v;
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
        }
    }
}

pub struct Param {
    pub tree: Tree,
    pub played: bool,
}

/// What a value is held against: a name takes whatever is there, a list takes a
/// list of as many parts, each held against its own, `('word ...)`, a numeral
/// and a text take that one alone, and `...name` at the end all that is left.
pub enum Tree {
    Name(Rc<str>),
    Same(Node),
    List(Vec<Tree>, Option<Rc<str>>),
}

/// A part of what is written, taken out: a numeral is a number, a text a text.
pub fn taken(n: &Node) -> Value {
    match &n.form {
        Form::Num(q, _) => Value::Num(*q),
        Form::Text(t) => Value::Text(t.clone()),
        _ => Value::Code(n.clone()),
    }
}

/// The same of a part of a list that was given.
pub fn of_a_list(v: &Value) -> Value {
    match v {
        Value::Code(n) => taken(n),
        v => v.clone(),
    }
}

/// `names`, all that `n` gives, each of them once.
pub fn once(n: &Node, mut names: Vec<Rc<str>>) -> R<()> {
    names.sort();
    match names.windows(2).find(|w| w.first() == w.get(1)) {
        Some([twice, ..]) => n.fault(format!("`{twice}` stands twice in {}", n.short())),
        _ => Ok(()),
    }
}

impl Tree {
    /// The tree a page writes; no name in it stands twice.
    pub fn of(n: &Node) -> R<Tree> {
        let tree = Tree::read(n)?;
        let mut names = Vec::new();
        tree.names(&mut names);
        once(n, names)?;
        Ok(tree)
    }

    fn read(n: &Node) -> R<Tree> {
        let parts = match &n.form {
            Form::Word(w) if w.starts_with("...") => {
                return n.fault(format!("{n} takes what is left: it stands last in a list"));
            }
            Form::Word(w) => return Ok(Tree::Name(w.clone())),
            Form::Num(..) | Form::Text(_) => return Ok(Tree::Same(n.clone())),
            Form::List(l) => l,
            Form::Remark(_) | Form::Played(..) => return n.fault("this is no pattern"),
        };
        let mut parts: Vec<&Node> = (parts.iter())
            .filter(|p| !matches!(p.form, Form::Remark(_)))
            .collect();
        if let [quote, word] = parts[..]
            && quote.word() == Some("quote")
        {
            return match word.word() {
                Some(_) => Ok(Tree::Same(word.clone())),
                None => word.fault("only a word is quoted in a pattern"),
            };
        }
        let left = parts.last().and_then(|p| p.word()?.strip_prefix("..."));
        let left: Option<Rc<str>> = left.map(Rc::from);
        if left.is_some() {
            parts.pop();
        }
        let all: R<Vec<Tree>> = parts.into_iter().map(Tree::read).collect();
        Ok(Tree::List(all?, left))
    }

    pub fn names(&self, out: &mut Vec<Rc<str>>) {
        match self {
            Tree::Name(w) => out.push(w.clone()),
            Tree::Same(_) => {}
            Tree::List(all, left) => {
                all.iter().for_each(|t| t.names(out));
                out.extend(left.clone());
            }
        }
    }

    /// Whether `v` is so, and then what each name takes of it.
    pub fn fits(&self, v: &Value, out: &mut Vec<(Rc<str>, Value)>) -> bool {
        match (self, v) {
            (Tree::Name(w), v) => {
                out.push((w.clone(), v.clone()));
                true
            }
            (Tree::Same(n), v) => match (&n.form, v) {
                (Form::Num(a, _), Value::Num(b)) => a == b,
                (Form::Num(a, _), Value::Code(c)) => matches!(&c.form, Form::Num(b, _) if a == b),
                (Form::Text(a), Value::Text(b)) => a == b,
                (Form::Text(a), Value::Code(c)) => matches!(&c.form, Form::Text(b) if a == b),
                (Form::Word(a), Value::Code(c)) => c.word() == Some(a),
                (Form::Word(a), Value::Player(b)) => a == b,
                _ => false,
            },
            (Tree::List(all, left), v) => {
                let parts: Vec<Value> = match v {
                    Value::List(l) => l.iter().map(of_a_list).collect(),
                    Value::Code(c) => match c.parts() {
                        Some(l) => l.into_iter().map(taken).collect(),
                        None => return false,
                    },
                    _ => return false,
                };
                if parts.len() < all.len() || (left.is_none() && parts.len() > all.len()) {
                    return false;
                }
                let (own, more) = parts.split_at(all.len());
                if !all.iter().zip(own).all(|(t, v)| t.fits(v, out)) {
                    return false;
                }
                if let Some(w) = left {
                    out.push((w.clone(), Value::List(Rc::new(more.to_vec()))));
                }
                true
            }
        }
    }
}

impl std::fmt::Display for Tree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Tree::Name(w) => write!(f, "{w}"),
            Tree::Same(n) if n.word().is_some() => write!(f, "'{n}"),
            Tree::Same(n) => write!(f, "{n}"),
            Tree::List(all, left) => {
                let mut said: Vec<String> = all.iter().map(ToString::to_string).collect();
                said.extend(left.iter().map(|w| format!("...{w}")));
                write!(f, "({})", said.join(" "))
            }
        }
    }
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
/// The most parts of one expression an operator may write, and of all that a
/// song's write together. (One within another twice, thirty times over, is a
/// thousand million, and no work at all to say.)
const MOST_WRITTEN: u64 = 100_000;
const ALL_WRITTEN: u64 = 100_000_000;

/// A section's lines and the place they are played in.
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
    written: u64,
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
    /// The calls being evaluated, as they were said.
    pub said: Vec<String>,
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
            written: 0,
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

    /// What an operator writes or gathers is told apart part by part, by whoever
    /// reads it: no more than a page could be, and no deeper.
    pub fn writing(&mut self, call: &Node, v: &Value) -> R<()> {
        fn counted(v: &Value, left: &mut u64, deep: u32) -> bool {
            match v {
                Value::Code(n) => n.counted(left, deep),
                Value::List(l) => {
                    let (Some(rest), Some(deep)) = (left.checked_sub(1), deep.checked_sub(1))
                    else {
                        return false;
                    };
                    *left = rest;
                    l.iter().all(|v| counted(v, left, deep))
                }
                _ => true,
            }
        }
        let mut left = MOST_WRITTEN;
        let fine = counted(v, &mut left, DEEPEST);
        self.written = self.written.saturating_add(MOST_WRITTEN - left);
        if !fine || self.written > ALL_WRITTEN {
            return call.fault("this writes something too long or too deep to be read");
        }
        Ok(())
    }

    /// How many steps it has taken: what a page costs, whoever's machine it is.
    #[cfg(test)]
    pub fn steps(&self) -> u32 {
        self.steps
    }

    pub fn eval(&mut self, node: &Node, here: &Here) -> R<Value> {
        self.steps += 1;
        if self.steps > MOST {
            return node.fault(format!(
                "still going after {MOST} steps: does this ever end?"
            ));
        }
        if self.depth >= DEEPEST {
            return node.fault(format!("{DEEPEST} deep: does this call itself forever?"));
        }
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
                // (A player is who the page says: a book that has an operator of
                // the name calls that.)
                let player = |w: &str| {
                    self.on_page(&head.at) && matches!(here.names.get(w), Some(Value::Player(_)))
                };
                let word = head.word().filter(|w| !player(w));
                let under = word.and_then(|w| here.names.under_it(w));
                let head_is = match under {
                    Some(op) => op,
                    None => self.eval(head, here)?,
                };
                match head_is {
                    Value::Op(op) => self.operate(&op, node, operands, here),
                    Value::Prim(p) => p(self, node, operands, here),
                    Value::Player(name) => prims::given(self, node, &name, operands, here),
                    other => head.fault(format!("{head} is {}, not an operator", other.kind())),
                }
            }
        }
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
        let mut all_given = Vec::with_capacity(op.params.len());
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
            all_given.push(v);
        }
        self.enter(op, call, all_given, here)
    }

    /// Evaluate the body of an operator with a value for each parameter.
    pub fn enter(&mut self, op: &Op, call: &Node, given: Vec<Value>, here: &Here) -> R<Value> {
        let names = Names::under(&op.names);
        for (p, v) in op.params.iter().zip(given) {
            let mut taken = Vec::new();
            if !p.tree.fits(&v, &mut taken) {
                let what = match &v {
                    Value::Code(n) => n.short(),
                    v => v.kind().to_owned(),
                };
                let who = call.head().unwrap_or("this");
                return call.fault(format!("{who} takes {}, and {what} is not so", p.tree));
            }
            for (name, v) in taken {
                names.set(name, v);
            }
        }
        names.set(op.here.clone(), Value::Here(here.clone()));
        let inside = Here {
            names,
            world: here.world.clone(),
        };
        self.said.push(call.to_string());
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
                let heard = whole
                    .slice(Q::ZERO, m.len.0)
                    .map_err(|e| refused(call, e))?;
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
                    all.then(&m).map_err(|e| refused(node, e))?;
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
            all.then(&m).map_err(|e| refused(n, e))?;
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
            all.over(&m, Q::ZERO).map_err(|e| refused(n, e))?;
        }
        Ok(all)
    }
}

/// Between a page's name and the number of a version of one of its phrases.
const VERSION: char = '~';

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
    Node {
        at: laid.at.clone(),
        form,
    }
}

/// The same place, `by` bars on.
pub fn later(node: &Node, here: &Here, by: Q) -> R<Here> {
    let now = here.world.now.plus(by).map_err(|e| refused(node, e))?;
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

pub fn refused(node: &Node, e: Refused) -> Fault {
    Fault {
        at: node.at.clone(),
        said: e.0,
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
