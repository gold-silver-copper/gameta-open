//! Text to trees and back. A tree remembers where it was written, so a
//! fault, and every note, can name its own expression.

use super::music::Music;
use crate::pattern::time::Q;
use std::fmt;
use std::rc::Rc;

/// Where something was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct At {
    pub file: Rc<str>,
    pub line: u32,
    pub col: u32,
}

impl fmt::Display for At {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.col)
    }
}

/// What went wrong, and which expression did it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub at: At,
    pub said: String,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.at, self.said)
    }
}

impl std::error::Error for Fault {}

#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    Word(Rc<str>),
    /// Its value, and how it was spelt.
    Num(Q, Rc<str>),
    Text(Rc<str>),
    List(Rc<[Node]>),
    /// Kept for the page; the evaluator never sees it.
    Remark(Rc<str>),
    /// Music played already, standing where it was written: its text.
    Played(Rc<Music>, Rc<str>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub at: At,
    pub form: Form,
}

impl Node {
    /// The parts of a list, its remarks left out.
    pub fn parts(&self) -> Option<Vec<&Node>> {
        let said = |n: &&Node| !matches!(n.form, Form::Remark(_));
        Some(self.list()?.iter().filter(said).collect())
    }

    /// Counts what is written here off `left`; false if that is not enough, or
    /// it goes more than `deep` down.
    pub fn counted(&self, left: &mut u64, deep: u32) -> bool {
        let (Some(rest), Some(deep)) = (left.checked_sub(1), deep.checked_sub(1)) else {
            return false;
        };
        *left = rest;
        (self.list().unwrap_or_default().iter()).all(|n| n.counted(left, deep))
    }

    /// As it is written, or how it begins if that is long.
    pub fn short(&self) -> String {
        let all = self.to_string();
        match all.char_indices().nth(100) {
            Some((end, _)) => format!("{}..", all.get(..end).unwrap_or_default()),
            None => all,
        }
    }

    pub fn word(&self) -> Option<&str> {
        match &self.form {
            Form::Word(w) => Some(w),
            _ => None,
        }
    }

    pub fn list(&self) -> Option<&[Node]> {
        match &self.form {
            Form::List(l) => Some(l),
            _ => None,
        }
    }

    /// The word a list starts with.
    pub fn head(&self) -> Option<&str> {
        self.list()?.first()?.word()
    }

    pub fn fault<T>(&self, said: impl Into<String>) -> Result<T, Fault> {
        Err(Fault {
            at: self.at.clone(),
            said: said.into(),
        })
    }
}

/// A number as written: `3`, `-2`, `3/4`, `0.25`. All of them exact.
fn number(s: &str) -> Option<Q> {
    let whole = |s: &str| s.parse::<i64>().ok().map(Q::bars);
    if let Some((n, d)) = s.split_once('/') {
        return whole(n)?.over(whole(d)?).ok();
    }
    if let Some((n, d)) = s.split_once('.') {
        let places = u32::try_from(d.len()).ok()?;
        if d.is_empty() || !d.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let digits = whole(&format!("{n}{d}"))?;
        return digits.over(Q::bars(10i64.checked_pow(places)?)).ok();
    }
    whole(s)
}

struct Reader<'a> {
    file: Rc<str>,
    left: std::iter::Peekable<std::str::Chars<'a>>,
    line: u32,
    col: u32,
    depth: u32,
}

/// The deepest a tree may go.
const DEEPEST: u32 = 100;

/// Every tree of `text`, in order; remarks among them.
pub fn read(file: &str, text: &str) -> Result<Vec<Node>, Fault> {
    let mut r = Reader {
        file: file.into(),
        left: text.chars().peekable(),
        line: 1,
        col: 1,
        depth: 0,
    };
    let mut out = Vec::new();
    while let Some(node) = r.node()? {
        out.push(node);
    }
    if r.left.peek().is_some() {
        let at = r.at();
        return Err(Fault {
            at,
            said: "a `)` that closes nothing".into(),
        });
    }
    Ok(out)
}

impl Reader<'_> {
    fn at(&self) -> At {
        At {
            file: self.file.clone(),
            line: self.line,
            col: self.col,
        }
    }

    fn next(&mut self) -> Option<char> {
        let c = self.left.next()?;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn run(&mut self, more: impl Fn(char) -> bool) -> String {
        let mut out = String::new();
        while let Some(c) = self.left.peek().copied().filter(|c| more(*c)) {
            out.push(c);
            self.next();
        }
        out
    }

    /// The next tree, or none before a `)` or the end.
    fn node(&mut self) -> Result<Option<Node>, Fault> {
        self.depth += 1;
        let node = if self.depth > DEEPEST {
            Err(Fault {
                at: self.at(),
                said: format!("more than {DEEPEST} deep"),
            })
        } else {
            self.tree()
        };
        self.depth -= 1;
        node
    }

    fn tree(&mut self) -> Result<Option<Node>, Fault> {
        self.run(char::is_whitespace);
        let at = self.at();
        let form = match self.left.peek() {
            None | Some(')') => return Ok(None),
            Some(';') => Form::Remark(self.run(|c| c != '\n').trim_end().into()),
            Some('"') => {
                self.next();
                let text = self.run(|c| c != '"');
                if self.next().is_none() {
                    return Err(Fault {
                        at,
                        said: "a text that never ends".into(),
                    });
                }
                Form::Text(text.into())
            }
            Some(mark @ ('\'' | ',')) => {
                let mut word = if *mark == ',' { "unquote" } else { "quote" };
                self.next();
                if word == "unquote" && self.left.peek() == Some(&'@') {
                    self.next();
                    word = "splice";
                }
                let Some(node) = self.node()? else {
                    return Err(Fault {
                        at,
                        said: "a mark with nothing after it".into(),
                    });
                };
                let head = Node {
                    at: at.clone(),
                    form: Form::Word(word.into()),
                };
                Form::List([head, node].into())
            }
            Some('(') => {
                self.next();
                let mut items = Vec::new();
                while let Some(node) = self.node()? {
                    items.push(node);
                }
                if self.next().is_none() {
                    return Err(Fault {
                        at,
                        said: "a ( that is never closed".into(),
                    });
                }
                Form::List(items.into())
            }
            Some(_) => {
                let word = self.run(|c| !c.is_whitespace() && !matches!(c, '(' | ')' | '"' | ';'));
                let word: Rc<str> = word.into();
                number(&word).map_or(Form::Word(word.clone()), |q| Form::Num(q, word))
            }
        };
        Ok(Some(Node { at, form }))
    }
}

impl fmt::Display for Node {
    /// On one line, remarks left out.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.form {
            Form::Word(w) => f.write_str(w),
            Form::Num(_, w) => f.write_str(w),
            Form::Text(t) => write!(f, "\"{t}\""),
            Form::Remark(_) => Ok(()),
            Form::Played(_, said) => f.write_str(said),
            Form::List(l) => {
                if let [q, x] = &l[..]
                    && let Some(m) = mark(q)
                {
                    return write!(f, "{m}{x}");
                }
                f.write_str("(")?;
                for (i, x) in l.iter().enumerate() {
                    if i > 0 {
                        f.write_str(" ")?;
                    }
                    write!(f, "{x}")?;
                }
                f.write_str(")")
            }
        }
    }
}

/// The mark a word is written as before one expression.
fn mark(n: &Node) -> Option<&'static str> {
    match n.word()? {
        "quote" => Some("'"),
        "unquote" => Some(","),
        "splice" => Some(",@"),
        _ => None,
    }
}

/// The widest line the page has.
const PAGE: usize = 78;

/// The one way a tree is laid out: on a line where it fits, else its head
/// (and what names it) first and the rest under it, two in.
///
/// A page that rewrites itself is read while it plays, all of it at once: it
/// is laid out close.
pub fn page(nodes: &[Node]) -> String {
    if nodes.iter().any(rewrites) {
        return close(nodes);
    }
    let mut out = String::new();
    let mut before: Option<&Node> = None;
    for n in nodes {
        // (A blank line between trees; a remark stays with what follows.)
        if before.is_some_and(|b| !matches!(b.form, Form::Remark(_))) {
            out.push('\n');
        }
        lay(n, 0, &mut out);
        out.push('\n');
        before = Some(n);
    }
    out
}

fn rewrites(n: &Node) -> bool {
    matches!(n.head(), Some("rewrite" | "until"))
        || n.list().is_some_and(|l| l.iter().any(rewrites))
}

/// The widest line of a page laid out close.
const CLOSE: usize = 88;

/// Trees laid out close: what is short shares a line, two bars of a tune at
/// the most, but every line of a section, and every drum of a beat that is
/// not all on one, has its own. Trees of a kind follow each other with no
/// blank line between, and the shortest of them share one.
pub fn close(nodes: &[Node]) -> String {
    let mut out = String::new();
    let mut before: Option<&Node> = None;
    let mut col = 0;
    let tiny = |n: &Node| !remarked(n) && n.to_string().chars().count() <= CLOSE * 2 / 5;
    for n in nodes {
        let of_a_kind = |b: &Node| b.head() == n.head() && n.head().is_some();
        let long = n.to_string().chars().count();
        if before.is_some_and(|b| of_a_kind(b) && tiny(b) && tiny(n)) && col + 1 + long <= CLOSE {
            out.pop();
            out.push(' ');
            col = lay_close(n, 0, col + 1, 0, &mut out);
            out.push('\n');
            before = Some(n);
            continue;
        }
        if before.is_some_and(|b| !matches!(b.form, Form::Remark(_)) && !of_a_kind(b)) {
            out.push('\n');
        }
        col = lay_close(n, 0, 0, 0, &mut out);
        out.push('\n');
        before = Some(n);
    }
    out
}

/// `n` from column `col` on, what is under it two in from `indent`, `after`
/// closings to follow it; the column it ends at.
fn lay_close(n: &Node, indent: usize, col: usize, after: usize, out: &mut String) -> usize {
    let line = n.to_string();
    let wide = line.chars().count();
    if let Form::Remark(r) = &n.form {
        out.push_str(r);
        return CLOSE;
    }
    let small = |x: &Node, from: usize, after: usize| {
        !remarked(x) && from + x.to_string().chars().count() + after <= CLOSE
    };
    let Some(items) = n.list().filter(|_| !small(n, col, after)) else {
        out.push_str(&line);
        return col + wide;
    };
    if let [q, x] = items
        && let Some(m) = mark(q)
    {
        out.push_str(m);
        return lay_close(x, indent, col + m.len(), after, out);
    }
    let head = n.head().unwrap_or_default();
    let mut atoms = (items.iter())
        .take_while(|x| x.list().is_none() && !matches!(x.form, Form::Remark(_)))
        .count();
    if head == "op" && items.len() > 4 {
        atoms = 4;
    }
    // (What a section stands on is said with what it is.)
    if head == "section" && items.get(atoms).is_some_and(|x| x.head() == Some("over")) {
        atoms += 1;
    }
    let (first, rest) = items.split_at(atoms);
    let first: Vec<String> = first.iter().map(Node::to_string).collect();
    let first = first.join(" ");
    out.push('(');
    out.push_str(&first);
    let mut col = col + 1 + first.chars().count();
    // (What a song is, and then what is played of it.)
    let plays =
        |x: &Node| x.word().is_some() || matches!(x.head(), Some("section" | "until" | "rewrite"));
    let mut alone = head == "song";
    let mut bars = 0;
    for (i, x) in rest.iter().enumerate() {
        let after = if i + 1 == rest.len() { after + 1 } else { 0 };
        let fits = small(x, indent + 2, after);
        // (A phrase and what it is, if that is long, begin together.)
        let carries = matches!(head, "phrase" | "at" | "every" | "last");
        if carries && after > 0 && !fits && x.list().is_some() && !alone {
            out.push(' ');
            col = lay_close(x, indent, col + 1, after, out);
            continue;
        }
        let turns = head == "song"
            && i.checked_sub(1)
                .and_then(|k| rest.get(k))
                .is_some_and(|b| plays(b) != plays(x));
        let own = matches!(head, "section" | "grid" | "op");
        let tune = x.head() == Some("tune");
        if i == 0 && atoms == 0 {
        } else if alone || own || turns || !fits || (tune && bars == 2) || !small(x, col + 1, after)
        {
            out.push('\n');
            out.push_str(&" ".repeat(indent + 2));
            (col, bars) = (indent + 2, 0);
        } else {
            out.push(' ');
            col += 1;
        }
        bars += usize::from(tune);
        col = lay_close(x, indent + 2, col, after, out);
        alone = !fits;
    }
    // (A remark runs to its line's end: the closing must not fall in it.)
    if (rest.last()).is_some_and(|x| matches!(x.form, Form::Remark(_))) {
        out.push('\n');
        out.push_str(&" ".repeat(indent));
        col = indent;
    }
    out.push(')');
    col + 1
}

fn remarked(n: &Node) -> bool {
    match &n.form {
        Form::Remark(_) => true,
        Form::List(l) => l.iter().any(remarked),
        _ => false,
    }
}

fn lay(n: &Node, indent: usize, out: &mut String) {
    let line = n.to_string();
    if let Form::Remark(r) = &n.form {
        out.push_str(r);
        return;
    }
    let Some(items) = n
        .list()
        .filter(|_| remarked(n) || indent + line.chars().count() > PAGE)
    else {
        out.push_str(&line);
        return;
    };
    if let [q, x] = items
        && let Some(m) = mark(q)
    {
        out.push_str(m);
        return lay(x, indent + m.len(), out);
    }
    out.push('(');
    // The atoms at its head stay on its first line.
    let atoms = (items.iter())
        .take_while(|x| x.list().is_none() && !matches!(x.form, Form::Remark(_)))
        .count();
    // (An operator's name, operands and place are one line.)
    let atoms = if n.head() == Some("op") && items.len() > 4 {
        4
    } else {
        atoms
    };
    let (first, rest) = items.split_at(atoms);
    let head: Vec<String> = first.iter().map(Node::to_string).collect();
    out.push_str(&head.join(" "));
    // (Short leaves, as a tune's notes are, fill their lines.)
    let leaves = !remarked(n)
        && rest.len() > 4
        && rest.iter().all(|x| {
            x.list()
                .is_none_or(|l| l.iter().all(|y| y.list().is_none()))
        })
        && rest.iter().all(|x| x.to_string().chars().count() < 14);
    let mut col = PAGE + 1;
    for (i, x) in rest.iter().enumerate() {
        let wide = x.to_string().chars().count();
        if leaves && col + 1 + wide <= PAGE {
            out.push(' ');
            col += 1 + wide;
        } else if !(i == 0 && atoms == 0) {
            out.push('\n');
            out.push_str(&" ".repeat(indent + 2));
            col = indent + 2 + wide;
        }
        lay(x, indent + 2, out);
    }
    // (A remark runs to its line's end: the closing must not fall in it.)
    if rest
        .last()
        .is_some_and(|x| matches!(x.form, Form::Remark(_)))
    {
        out.push('\n');
        out.push_str(&" ".repeat(indent));
    }
    out.push(')');
}
