//! A law's form: its pinned equation read as a tree of the symbolic core, and the shape of
//! mathematics it is an instance of, with the letters that play each role and the rewrite
//! it needs (named) to be that shape.
//!
//! One shape is known: the exponential, y = y₀ · e^(−r·t), read in the variable t (or x for
//! mathematics). A law is of that shape when, written out in terms, it is one term holding
//! one exponential whose exponent the normal form shows is linear in t with nothing else, and
//! every other factor and term free of t. A constant term beside it is the rewrite u = c − y
//! (a charging capacitor's gap left decays; the charge itself does not); a power b^t is the
//! rewrite b^t = e^(t·ln b). Each match is checked by evaluating the law and its shape at
//! random points.

use crate::sym::{Book, Normal, S, Tree};
use atlas_format::{Math, Pack};

/// A token of a typeset equation, on the way to a tree.
#[derive(Clone, Debug)]
enum Tok {
    Num(f64),
    Name(String),
    Op(String),
    /// A function by its name: ln, log₁₀.
    Fn(String),
    /// A fraction, a root, as one atom.
    Atom(Tree),
    /// A power on what comes before.
    Sup(Box<Math>),
    /// A subscript on the bracket before (`[A]` then `t`).
    Sub(String),
    /// The end of one equation and the start of another ("or").
    Or,
}

/// The words a piece of math reads as, flat: a subscript's name, a bracket's words.
fn words(m: &Math) -> String {
    match m {
        Math::Row(v) => v.iter().map(words).collect(),
        Math::Ident(s) | Math::Number(s) | Math::Operator(s) | Math::Text(s) => s.clone(),
        Math::Sub { base, sub } => format!("{}_{}", words(base), words(sub)),
        Math::Sup { base, sup } => format!("{}^{}", words(base), words(sup)),
        _ => String::new(),
    }
}

fn tokens(m: &Math, book: &mut Book, out: &mut Vec<Tok>) -> Option<()> {
    match m {
        Math::Row(v) => {
            for x in v {
                tokens(x, book, out)?;
            }
        }
        Math::Ident(s) if s == "ln" || s == "log" || s == "exp" => out.push(Tok::Fn(s.clone())),
        Math::Ident(s) => out.push(Tok::Name(s.clone())),
        Math::Number(s) => out.push(Tok::Num(s.parse().ok()?)),
        Math::Operator(s) | Math::Text(s) => match s.trim() {
            "" | "\u{2061}" => {}
            "or" => out.push(Tok::Or),
            "ln" | "log" | "exp" => out.push(Tok::Fn(s.trim().to_owned())),
            "−" | "-" | "+" | "=" | "/" | "(" | ")" | "[" | "]" | "⋅" | "·" | "∙" | "×" | "*"
            | "," | "." => out.push(Tok::Op(s.trim().to_owned())),
            w if w.chars().all(|c| c.is_alphabetic() || c == ' ') => {
                out.push(Tok::Name(w.to_owned()))
            }
            _ => return None,
        },
        Math::Space(_) => {}
        Math::Fraction { over, under } => {
            let (a, b) = (tree(over, book)?, tree(under, book)?);
            out.push(Tok::Atom(Tree::over(a, b)));
        }
        Math::Root { index: None, body } => out.push(Tok::Atom(Tree::sqrt(tree(body, book)?))),
        Math::Sup { base, sup } => {
            tokens(base, book, out)?;
            out.push(Tok::Sup(sup.clone()));
        }
        Math::Sub { base, sub } => match base.as_ref() {
            Math::Operator(b) if b == "]" => {
                out.push(Tok::Op("]".into()));
                out.push(Tok::Sub(words(sub)));
            }
            Math::Ident(b) if b == "log" => out.push(Tok::Fn(format!("log{}", words(sub)))),
            _ => out.push(Tok::Name(words(m))),
        },
        _ => return None,
    }
    Some(())
}

/// A piece of math as a tree (none where it is not an expression the core reads).
fn tree(m: &Math, book: &mut Book) -> Option<Tree> {
    let mut toks = Vec::new();
    tokens(m, book, &mut toks)?;
    let mut p = Parser {
        toks: &toks,
        at: 0,
        book,
    };
    let t = p.expr()?;
    (p.at == toks.len()).then_some(t)
}

struct Parser<'a> {
    toks: &'a [Tok],
    at: usize,
    book: &'a mut Book,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }
    fn op(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Op(o)) if o == s)
    }
    fn expr(&mut self) -> Option<Tree> {
        let mut t = self.term()?;
        loop {
            if self.op("+") {
                self.at += 1;
                t = Tree::plus(t, self.term()?);
            } else if self.op("−") || self.op("-") {
                self.at += 1;
                t = Tree::minus(t, self.term()?);
            } else {
                return Some(t);
            }
        }
    }
    fn term(&mut self) -> Option<Tree> {
        let mut t = self.unary()?;
        loop {
            match self.peek() {
                Some(Tok::Op(o)) if ["⋅", "·", "∙", "×", "*"].contains(&o.as_str()) => {
                    self.at += 1;
                    t = Tree::times(t, self.unary()?);
                }
                Some(Tok::Op(o)) if o == "/" => {
                    self.at += 1;
                    t = Tree::over(t, self.unary()?);
                }
                Some(Tok::Num(_) | Tok::Name(_) | Tok::Fn(_) | Tok::Atom(_)) => {
                    t = Tree::times(t, self.unary()?);
                }
                Some(Tok::Op(o)) if o == "(" || o == "[" => {
                    t = Tree::times(t, self.unary()?);
                }
                _ => return Some(t),
            }
        }
    }
    fn unary(&mut self) -> Option<Tree> {
        if self.op("−") || self.op("-") {
            self.at += 1;
            return Some(Tree::negate(self.unary()?));
        }
        let mut t = self.atom()?;
        while let Some(Tok::Sup(sup)) = self.peek() {
            let sup = sup.clone();
            self.at += 1;
            let e = tree(&sup, self.book)?;
            t = match t.op {
                S::Var(i) if self.book.name(i) == "e" => Tree::un(S::Exp, e),
                _ => Tree::pow(t, e),
            };
        }
        Some(t)
    }
    fn name(&mut self, n: &str) -> Tree {
        // A value to sample at: different for each symbol, never zero.
        let k = self.book.symbols.len() as f64;
        self.book.var(n, crate::units::Dim::ONE, 0.7 + 0.37 * k)
    }
    fn atom(&mut self) -> Option<Tree> {
        let t = self.peek()?.clone();
        self.at += 1;
        match t {
            Tok::Num(v) if v == v.round() && v.abs() < 1e12 => Some(Tree::int(v as i64)),
            Tok::Num(v) => Some(Tree::real(v)),
            Tok::Name(n) => Some(self.name(&n)),
            Tok::Atom(t) => Some(t),
            Tok::Fn(f) => {
                let a = self.unary()?;
                match f.as_str() {
                    "ln" => Some(Tree::un(S::Ln, a)),
                    "exp" => Some(Tree::un(S::Exp, a)),
                    "log10" => Some(Tree::over(
                        Tree::un(S::Ln, a),
                        Tree::un(S::Ln, Tree::int(10)),
                    )),
                    _ => None,
                }
            }
            Tok::Op(o) if o == "(" => {
                let e = self.expr()?;
                self.op(")").then(|| self.at += 1)?;
                Some(e)
            }
            Tok::Op(o) if o == "[" => {
                // A concentration: the words between the brackets, and any subscript after.
                let mut inner = String::new();
                while let Some(Tok::Name(n)) = self.peek() {
                    inner.push_str(n);
                    self.at += 1;
                }
                self.op("]").then(|| self.at += 1)?;
                let mut name = format!("[{inner}]");
                if let Some(Tok::Sub(s)) = self.peek() {
                    name = format!("{name}_{s}");
                    self.at += 1;
                }
                Some(self.name(&name))
            }
            _ => None,
        }
    }
}

/// A pinned equation read as trees: its relations (left side, right side), each the first
/// two sides of a chain `a = b = c` taken as one, up to an "or".
pub struct Read {
    pub book: Book,
    pub left: Tree,
    pub right: Tree,
    /// The name of the left side as printed, without a function's argument: `q` of `q(t)`.
    pub y: String,
    /// The argument of a function on the left: `t` of `q(t)`.
    pub arg: Option<String>,
}

/// The first relation of a pinned equation, read (none where the core cannot read it).
pub fn read(m: &Math) -> Option<Read> {
    let mut book = Book::new();
    let mut toks = Vec::new();
    tokens(m, &mut book, &mut toks)?;
    // The first equation only, end punctuation dropped.
    let end = toks
        .iter()
        .position(|t| matches!(t, Tok::Or))
        .unwrap_or(toks.len());
    let mut first: Vec<Tok> = toks.into_iter().take(end).collect();
    while matches!(first.last(), Some(Tok::Op(o)) if o == "," || o == ".") {
        first.pop();
    }
    let sides: Vec<&[Tok]> = first
        .split(|t| matches!(t, Tok::Op(o) if o == "="))
        .collect();
    let (Some(l), Some(r)) = (sides.first(), sides.get(1)) else {
        return None;
    };
    // A function of its variable on the left, `f(x)`: the name alone.
    let mut l = l.to_vec();
    let mut arg = None;
    if let [.., Tok::Name(_), Tok::Op(a), Tok::Name(x), Tok::Op(b)] = l.as_slice()
        && a == "("
        && b == ")"
    {
        arg = Some(x.clone());
        l.truncate(l.len() - 3);
    }
    let y = l
        .iter()
        .map(|t| match t {
            Tok::Name(n) => n.clone(),
            Tok::Op(o) => o.clone(),
            Tok::Sub(s) => format!("_{s}"),
            _ => String::new(),
        })
        .collect::<String>();
    let mut side = |ts: &[Tok]| {
        let mut p = Parser {
            toks: ts,
            at: 0,
            book: &mut book,
        };
        let t = p.expr()?;
        (p.at == ts.len()).then_some(t)
    };
    let left = side(&l)?;
    let right = side(r)?;
    Some(Read {
        book,
        left,
        right,
        y,
        arg,
    })
}

/// A law of the exponential shape y = y₀ · e^(−r·t): the letters (as the law prints them)
/// that play each role, and the rewrite it needs, named.
#[derive(Clone, Debug, PartialEq)]
pub struct Exponential {
    /// The variable: t, or x.
    pub var: String,
    /// What decays: the law's left side, or the gap u = c − y.
    pub y: String,
    pub y0: String,
    /// The rate r (negative for growth).
    pub rate: String,
    /// The rewrites that make the law this shape, each named in the law's own letters.
    pub rewrites: Vec<String>,
    /// Random points the law and the shape were evaluated at, and the largest gap between
    /// them as a share.
    pub checked: (usize, f64),
}

/// Expanded into terms (each a product), as far as products of sums go.
fn terms(t: &Tree) -> Vec<Tree> {
    match t.op {
        S::Add => t.kids.iter().flat_map(terms).collect(),
        S::Mul => {
            let (Some(a), Some(b)) = (t.kids.first(), t.kids.get(1)) else {
                return vec![t.clone()];
            };
            let (ta, tb) = (terms(a), terms(b));
            ta.iter()
                .flat_map(|x| tb.iter().map(move |y| Tree::times(x.clone(), y.clone())))
                .collect()
        }
        _ => vec![t.clone()],
    }
}

fn factors(t: &Tree, out: &mut Vec<Tree>) {
    match t.op {
        S::Mul => t.kids.iter().for_each(|k| factors(k, out)),
        _ => out.push(t.clone()),
    }
}

/// Every power of a base free of `v` to an exponent in `v` written as an exponential:
/// b^t = e^(t·ln b). The rewrites made, in the law's letters.
fn powers_as_exponentials(t: &Tree, v: u16, book: &Book, made: &mut Vec<String>) -> Tree {
    let kids: Vec<Tree> = t
        .kids
        .iter()
        .map(|k| powers_as_exponentials(k, v, book, made))
        .collect();
    if let (S::Pow, Some(b), Some(e)) = (t.op, kids.first(), kids.get(1))
        && e.has(v)
        && !b.has(v)
    {
        let exp = Tree::un(S::Exp, Tree::times(e.clone(), Tree::un(S::Ln, b.clone())));
        made.push(format!(
            "{} = e^({}·ln {})",
            Tree::pow(b.clone(), e.clone()).show(book),
            e.show(book),
            b.show(book)
        ));
        return exp;
    }
    Tree {
        op: t.op,
        kids,
        tag: t.tag,
    }
}

/// −t, with a minus sign taken off rather than put on where there is one.
fn neg(t: &Tree) -> Tree {
    match (t.op, t.kids.first().and_then(Tree::num), t.kids.get(1)) {
        (S::Mul, Some(r), Some(rest)) if r.n == -r.d => rest.clone(),
        _ => match t.num() {
            Some(r) => Tree::frac(-r.n, r.d),
            None => Tree::negate(t.clone()),
        },
    }
}

fn product(fs: Vec<Tree>) -> Tree {
    let mut it = fs.into_iter();
    let first = it.next().unwrap_or_else(|| Tree::int(1));
    it.fold(first, Tree::times).tidy()
}

/// The law read in `var` as the exponential shape, if it is one.
fn exponential_in(r: &Read, var: &str) -> Option<Exponential> {
    let v = u16::try_from(r.book.find(var)?).ok()?;
    let book = &r.book;
    let mut rewrites = Vec::new();
    let rhs = powers_as_exponentials(&r.right, v, book, &mut rewrites);
    // The left side is the output: one letter, or a function of the variable read in.
    if !matches!(r.left.op, S::Var(_)) || r.left.has(v) || r.arg.as_ref().is_some_and(|a| a != var)
    {
        return None;
    }
    let norm = Normal::new();
    let mut constant = Vec::new();
    let mut moving: Option<(Tree, Tree)> = None;
    for term in terms(&rhs) {
        if !term.has(v) {
            constant.push(term);
            continue;
        }
        let mut fs = Vec::new();
        factors(&term, &mut fs);
        let (exps, rest): (Vec<Tree>, Vec<Tree>) = fs.into_iter().partition(|f| f.has(v));
        let [e] = exps.as_slice() else { return None };
        if e.op != S::Exp {
            return None;
        }
        let arg = e.kids.first()?;
        // Linear in the variable, nothing else: its normal form is the variable times what
        // the argument is at the variable 1.
        let slope = arg.subst(v, &Tree::int(1)).tidy();
        let diff = Tree::minus(
            arg.clone(),
            Tree::times(slope.clone(), Tree::leaf(S::Var(v))),
        );
        if slope.has(v) || norm.is_zero(&diff) != Some(true) {
            return None;
        }
        let coef = product(rest);
        // Two moving terms of the same exponential add; of different ones, it is no shape.
        match &moving {
            None => moving = Some((coef, slope)),
            Some(_) => return None,
        }
    }
    let (coef, slope) = moving?;
    let rate = neg(&slope).tidy();
    let c = constant
        .into_iter()
        .reduce(Tree::plus)
        .map(|c| c.tidy())
        .filter(|c| norm.is_zero(c) != Some(true));
    let (y, y0) = match &c {
        None => (r.y.clone(), coef.show(book)),
        // A constant beside it: the gap from it decays. Written c − y when the moving term
        // takes away from c (a capacitor filling), else y − c.
        Some(c) if norm.is_zero(&Tree::plus(coef.clone(), c.clone())) == Some(true) => {
            rewrites.push(format!("u = {} − {}", c.show(book), r.y));
            ("u".to_owned(), c.show(book))
        }
        Some(c) => {
            rewrites.push(format!("u = {} − {}", r.y, c.show(book)));
            ("u".to_owned(), coef.show(book))
        }
    };
    // Check: the law against c + y₀·e^(−r·t), at random points.
    let shape = {
        let e = Tree::un(
            S::Exp,
            Tree::negate(Tree::times(rate.clone(), Tree::leaf(S::Var(v)))),
        );
        let moving = Tree::times(coef, e);
        match &c {
            Some(c) => Tree::plus(c.clone(), moving),
            None => moving,
        }
    };
    let mut dice = crate::Dice::new(7);
    let points = 16;
    let mut gap = 0f64;
    for _ in 0..points {
        let vals: Vec<f64> = book.symbols.iter().map(|_| dice.range(0.2, 2.5)).collect();
        let (a, b) = (r.right.eval(&vals), shape.eval(&vals));
        if !a.is_finite() || !b.is_finite() {
            return None;
        }
        gap = gap.max((a - b).abs() / a.abs().max(b.abs()).max(1e-300));
    }
    (gap < 1e-9).then(|| Exponential {
        var: var.to_owned(),
        y,
        y0,
        rate: rate.show(book),
        rewrites,
        checked: (points, gap),
    })
}

/// The pinned equation `m` as the exponential shape in one of the variables `vars`, if it
/// is one.
pub fn exponential(m: &Math, vars: &[&str]) -> Option<Exponential> {
    let r = read(m)?;
    vars.iter().find_map(|v| exponential_in(&r, v))
}

/// The variables a law stated by `lenses` is read in: time; and x, a function's variable,
/// where mathematics states it (elsewhere an x is a place or a power).
pub fn variables(lenses: &[&crate::Lens]) -> &'static [&'static str] {
    if lenses.iter().any(|l| l.level == crate::Level::Mathematics) {
        &["t", "x"]
    } else {
        &["t"]
    }
}

/// A member of a form's family: a pinned law, the lenses that state it, its roles.
#[derive(Clone)]
pub struct Member {
    pub formula: String,
    pub lenses: Vec<&'static crate::Lens>,
    pub shape: Exponential,
}

/// The family of the form of the pinned law `formula`: every pinned law a lens states that
/// has the same shape, from mathematics up (none if the law has no known shape).
pub fn form_family(pack: &Pack, formula: &str) -> Option<Vec<Member>> {
    let all = crate::lenses();
    let stating = |key: &str| -> Vec<&'static crate::Lens> {
        all.iter()
            .filter(|l| l.formula == Some(key))
            .copied()
            .collect()
    };
    let f = pack.formula_by_key(formula)?;
    exponential(&f.equation.math, variables(&stating(formula)))?;
    let mut out: Vec<(usize, Member)> = pack
        .formulas
        .iter()
        .filter_map(|f| {
            let lenses = stating(&f.key);
            let first = all.iter().position(|l| l.formula == Some(f.key.as_str()))?;
            let shape = exponential(&f.equation.math, variables(&lenses))?;
            Some((
                first,
                Member {
                    formula: f.key.clone(),
                    lenses,
                    shape,
                },
            ))
        })
        .collect();
    out.sort_by_key(|(first, m)| (m.lenses.first().map(|l| l.level), *first));
    Some(out.into_iter().map(|(_, m)| m).collect())
}
