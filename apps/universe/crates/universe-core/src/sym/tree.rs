//! One expression as a tree: the language, its numbers and symbols, printing, evaluation and
//! dimensions.

use crate::units::Dim;
use std::fmt::Write;

/// An exact fraction n/d, d > 0, in lowest terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rat {
    pub n: i64,
    pub d: i64,
}

fn gcd(a: i64, b: i64) -> i64 {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    i64::try_from(a).unwrap_or(1).max(1)
}

impl Rat {
    pub const ZERO: Rat = Rat { n: 0, d: 1 };
    pub const ONE: Rat = Rat { n: 1, d: 1 };
    pub const fn int(n: i64) -> Rat {
        Rat { n, d: 1 }
    }
    /// n/d in lowest terms (none when d is 0 or a part overflows).
    pub fn new(n: i64, d: i64) -> Option<Rat> {
        if d == 0 {
            return None;
        }
        let g = gcd(n, d);
        let s = if d < 0 { -1 } else { 1 };
        Some(Rat {
            n: n.checked_div(g)?.checked_mul(s)?,
            d: d.checked_div(g)?.checked_mul(s)?,
        })
    }
    pub fn plus(self, o: Rat) -> Option<Rat> {
        Rat::new(
            self.n
                .checked_mul(o.d)?
                .checked_add(o.n.checked_mul(self.d)?)?,
            self.d.checked_mul(o.d)?,
        )
    }
    pub fn times(self, o: Rat) -> Option<Rat> {
        Rat::new(self.n.checked_mul(o.n)?, self.d.checked_mul(o.d)?)
    }
    /// self to a whole power (none for 0 to a negative power or an overflow).
    pub fn powi(self, e: i64) -> Option<Rat> {
        if e.unsigned_abs() > 62 {
            return None;
        }
        let mut out = Rat::ONE;
        for _ in 0..e.unsigned_abs() {
            out = out.times(self)?;
        }
        if e < 0 {
            Rat::new(out.d, out.n)
        } else {
            Some(out)
        }
    }
    /// self to the power `e`, when the answer is a fraction: a whole power, or a whole root of
    /// a perfect power.
    pub fn pow(self, e: Rat) -> Option<Rat> {
        if e.d == 1 {
            return self.powi(e.n);
        }
        if self.n < 0 || e.d > 4 {
            return None;
        }
        let root = |x: i64| {
            let r = (x as f64).powf(1. / e.d as f64).round() as i64;
            (r.checked_pow(u32::try_from(e.d).ok()?)? == x).then_some(r)
        };
        Rat::new(root(self.n)?, root(self.d)?)?.powi(e.n)
    }
    pub fn f64(self) -> f64 {
        self.n as f64 / self.d as f64
    }
    pub fn is_int(self) -> bool {
        self.d == 1
    }
}

/// One operation of the language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum S {
    /// An exact number.
    Num(Rat),
    /// A measured number (its bits), kept as it is.
    Real(u64),
    /// The symbol at this place in the [`Book`].
    Var(u16),
    /// a + b.
    Add,
    /// a · b.
    Mul,
    /// a to the power b.
    Pow,
    Sin,
    Cos,
    Exp,
    Ln,
    /// The size of a number: |a|, with a's unit.
    Abs,
    /// d/dx of the second argument, x the first (a symbol).
    D,
    /// An antiderivative in x of the second argument, x the first: what a table of them
    /// turns into a formula, checked by its derivative.
    Int,
}

impl S {
    pub fn arity(self) -> usize {
        match self {
            S::Num(_) | S::Real(_) | S::Var(_) => 0,
            S::Sin | S::Cos | S::Exp | S::Ln | S::Abs => 1,
            S::Add | S::Mul | S::Pow | S::D | S::Int => 2,
        }
    }
    /// The word for the op in rules and in s-expressions.
    pub fn word(self) -> &'static str {
        match self {
            S::Num(_) | S::Real(_) | S::Var(_) => "",
            S::Add => "+",
            S::Mul => "*",
            S::Pow => "^",
            S::Sin => "sin",
            S::Cos => "cos",
            S::Exp => "exp",
            S::Ln => "ln",
            S::Abs => "abs",
            S::D => "d",
            S::Int => "int",
        }
    }
    fn from_word(w: &str) -> Option<S> {
        Some(match w {
            "+" => S::Add,
            "*" => S::Mul,
            "^" => S::Pow,
            "sin" => S::Sin,
            "cos" => S::Cos,
            "exp" => S::Exp,
            "ln" => S::Ln,
            "abs" => S::Abs,
            "d" => S::D,
            "int" => S::Int,
            _ => return None,
        })
    }
    /// A number written in a rule or an s-expression: `3`, `-1`, `1/2`, `0.25`.
    pub fn number(w: &str) -> Option<S> {
        if let Some((n, d)) = w.split_once('/') {
            return Some(S::Num(Rat::new(n.parse().ok()?, d.parse().ok()?)?));
        }
        if let Ok(n) = w.parse::<i64>() {
            return Some(S::Num(Rat::int(n)));
        }
        let v: f64 = w.parse().ok()?;
        v.is_finite().then(|| S::Real(v.to_bits()))
    }
}

/// A symbol: its name, its dimension and a value to evaluate at.
#[derive(Clone, Debug, PartialEq)]
pub struct Symbol {
    pub name: String,
    pub dim: Dim,
    pub value: f64,
}

/// The symbols an expression is written in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub symbols: Vec<Symbol>,
}

impl Book {
    pub fn new() -> Self {
        Self::default()
    }
    /// The symbol `name` (added with `dim` and `value` if new), as a tree.
    pub fn var(&mut self, name: &str, dim: Dim, value: f64) -> Tree {
        let i = match self.find(name) {
            Some(i) => i,
            None => {
                self.symbols.push(Symbol {
                    name: name.to_owned(),
                    dim,
                    value,
                });
                self.symbols.len() - 1
            }
        };
        Tree::leaf(S::Var(u16::try_from(i).unwrap_or(u16::MAX)))
    }
    pub fn find(&self, name: &str) -> Option<usize> {
        self.symbols.iter().position(|s| s.name == name)
    }
    pub fn name(&self, v: u16) -> &str {
        self.symbols.get(usize::from(v)).map_or("?", |s| &s.name)
    }
    pub fn dim(&self, v: u16) -> Dim {
        self.symbols.get(usize::from(v)).map_or(Dim::ONE, |s| s.dim)
    }
    pub fn values(&self) -> Vec<f64> {
        self.symbols.iter().map(|s| s.value).collect()
    }
}

/// An expression. `tag` names where it came from in an [`crate::sym::EGraph`] (0 when it came
/// from nowhere), so a picture can follow a term from one step of a derivation to the next;
/// two trees are equal when their ops and arguments are, whatever their tags.
#[derive(Clone, Debug, Eq)]
pub struct Tree {
    pub op: S,
    pub kids: Vec<Tree>,
    pub tag: usize,
}

impl std::hash::Hash for Tree {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.op.hash(h);
        self.kids.hash(h);
    }
}

impl PartialEq for Tree {
    fn eq(&self, o: &Self) -> bool {
        self.op == o.op && self.kids == o.kids
    }
}

/// An s-expression read from text.
#[derive(Clone, Debug, PartialEq)]
pub enum Sexp {
    Atom(String),
    List(Vec<Sexp>),
}

impl Sexp {
    /// The one s-expression in `s`.
    pub fn parse(s: &str) -> Result<Sexp, String> {
        let spaced = s.replace('(', " ( ").replace(')', " ) ");
        let words: Vec<&str> = spaced.split_whitespace().collect();
        let mut at = 0;
        let out = Self::read(&words, &mut at)?;
        match words.get(at) {
            None => Ok(out),
            Some(w) => Err(format!("more after the expression: {w}")),
        }
    }
    fn read(words: &[&str], at: &mut usize) -> Result<Sexp, String> {
        let w = words.get(*at).copied();
        *at += 1;
        match w {
            None => Err("an expression ended early".into()),
            Some(")") => Err("a ) with no (".into()),
            Some("(") => {
                let mut list = Vec::new();
                loop {
                    match words.get(*at).copied() {
                        None => return Err("a ( with no )".into()),
                        Some(")") => {
                            *at += 1;
                            return Ok(Sexp::List(list));
                        }
                        Some(_) => list.push(Self::read(words, at)?),
                    }
                }
            }
            Some(w) => Ok(Sexp::Atom(w.to_owned())),
        }
    }
}

/// How an s-expression's words other than ops and numbers are read: a symbol, or a hole.
pub(crate) fn build<T>(
    e: &Sexp,
    leaf: &mut impl FnMut(&str) -> Result<T, String>,
    node: &impl Fn(S, Vec<T>) -> T,
) -> Result<T, String> {
    match e {
        Sexp::Atom(w) => match S::number(w) {
            Some(n) => Ok(node(n, vec![])),
            None => leaf(w),
        },
        Sexp::List(items) => {
            let (Some(Sexp::Atom(head)), rest) = (items.first(), items.get(1..).unwrap_or(&[]))
            else {
                return Err("a list must start with an op".into());
            };
            let mut kids = Vec::new();
            for k in rest {
                kids.push(build(k, leaf, node)?);
            }
            let num = |v: i64| node(S::Num(Rat::int(v)), vec![]);
            let two = |kids: Vec<T>| -> Result<(T, T), String> {
                let mut it = kids.into_iter();
                match (it.next(), it.next(), it.next()) {
                    (Some(a), Some(b), None) => Ok((a, b)),
                    _ => Err(format!("{head} takes two")),
                }
            };
            // The sugar a reader writes, in the language's own terms.
            match head.as_str() {
                "-" if kids.len() == 1 => {
                    let a = kids.into_iter().next().ok_or("−")?;
                    return Ok(node(S::Mul, vec![num(-1), a]));
                }
                "-" => {
                    let (a, b) = two(kids)?;
                    return Ok(node(S::Add, vec![a, node(S::Mul, vec![num(-1), b])]));
                }
                "/" => {
                    let (a, b) = two(kids)?;
                    return Ok(node(S::Mul, vec![a, node(S::Pow, vec![b, num(-1)])]));
                }
                "sqrt" => {
                    let mut it = kids.into_iter();
                    let (Some(a), None) = (it.next(), it.next()) else {
                        return Err("sqrt takes one".into());
                    };
                    let half = node(S::Num(Rat { n: 1, d: 2 }), vec![]);
                    return Ok(node(S::Pow, vec![a, half]));
                }
                _ => {}
            }
            let op = S::from_word(head).ok_or_else(|| format!("no op {head}"))?;
            if op.arity() != kids.len() {
                return Err(format!("{head} takes {}", op.arity()));
            }
            Ok(node(op, kids))
        }
    }
}

impl Tree {
    pub fn leaf(op: S) -> Tree {
        Tree {
            op,
            kids: vec![],
            tag: 0,
        }
    }
    pub fn node(op: S, kids: Vec<Tree>) -> Tree {
        Tree { op, kids, tag: 0 }
    }
    pub fn int(n: i64) -> Tree {
        Tree::leaf(S::Num(Rat::int(n)))
    }
    pub fn frac(n: i64, d: i64) -> Tree {
        Tree::leaf(S::Num(Rat::new(n, d).unwrap_or(Rat::ZERO)))
    }
    pub fn real(v: f64) -> Tree {
        Tree::leaf(S::Real(v.to_bits()))
    }
    pub fn plus(a: Tree, b: Tree) -> Tree {
        Tree::node(S::Add, vec![a, b])
    }
    pub fn times(a: Tree, b: Tree) -> Tree {
        Tree::node(S::Mul, vec![a, b])
    }
    pub fn pow(a: Tree, b: Tree) -> Tree {
        Tree::node(S::Pow, vec![a, b])
    }
    pub fn negate(a: Tree) -> Tree {
        Tree::times(Tree::int(-1), a)
    }
    pub fn minus(a: Tree, b: Tree) -> Tree {
        Tree::plus(a, Tree::negate(b))
    }
    pub fn over(a: Tree, b: Tree) -> Tree {
        Tree::times(a, Tree::pow(b, Tree::int(-1)))
    }
    pub fn sqrt(a: Tree) -> Tree {
        Tree::pow(a, Tree::frac(1, 2))
    }
    pub fn un(op: S, a: Tree) -> Tree {
        Tree::node(op, vec![a])
    }
    /// An antiderivative in x of `a`, x a symbol.
    pub fn integral(x: Tree, a: Tree) -> Tree {
        Tree::node(S::Int, vec![x, a])
    }
    /// d/dx of `a`, x a symbol.
    pub fn d(x: Tree, a: Tree) -> Tree {
        Tree::node(S::D, vec![x, a])
    }
    /// Read `s` (`(* k (+ x 1))`, with `-`, `/` and `sqrt` as sugar), its symbols from `book`
    /// (a new one is pure, valued 1).
    pub fn parse(book: &mut Book, s: &str) -> Result<Tree, String> {
        build(
            &Sexp::parse(s)?,
            &mut |w| {
                if w.starts_with('?') {
                    return Err(format!("a hole {w} in an expression"));
                }
                Ok(book.var(w, Dim::ONE, 1.))
            },
            &Tree::node,
        )
    }
    /// The same expression without its trivial pieces: a power 0 or 1, a factor 1, a term 0,
    /// a product or sum of two numbers worked out.
    pub fn tidy(&self) -> Tree {
        let kids: Vec<Tree> = self.kids.iter().map(Tree::tidy).collect();
        let num = |i: usize| kids.get(i).and_then(Tree::num);
        let kid = |i: usize| kids.get(i).cloned().unwrap_or_else(|| Tree::int(0));
        // Two numbers worked out when exact; a piece left as it is keeps its tag.
        let worked = |r: Option<Rat>| r.map(|r| Tree::leaf(S::Num(r)));
        let done = match (self.op, num(0), num(1)) {
            (S::Pow, _, Some(Rat { n: 0, .. })) => Some(Tree::int(1)),
            (S::Pow, _, Some(Rat { n: 1, d: 1 })) => Some(kid(0)),
            (S::Pow, Some(a), Some(e)) => worked(a.pow(e)),
            (S::Mul, Some(a), Some(b)) => worked(a.times(b)),
            (S::Mul, Some(Rat::ZERO), _) | (S::Mul, _, Some(Rat::ZERO)) => Some(Tree::int(0)),
            (S::Mul, Some(Rat::ONE), _) | (S::Add, Some(Rat::ZERO), _) => Some(kid(1)),
            (S::Mul, _, Some(Rat::ONE)) | (S::Add, _, Some(Rat::ZERO)) => Some(kid(0)),
            (S::Add, Some(a), Some(b)) => worked(a.plus(b)),
            _ => None,
        };
        done.unwrap_or(Tree {
            op: self.op,
            kids,
            tag: self.tag,
        })
    }
    pub fn num(&self) -> Option<Rat> {
        match self.op {
            S::Num(r) => Some(r),
            _ => None,
        }
    }
    /// How many nodes it has.
    pub fn size(&self) -> usize {
        1 + self.kids.iter().map(Tree::size).sum::<usize>()
    }
    /// Every subtree, this one first.
    pub fn walk(&self, f: &mut impl FnMut(&Tree)) {
        f(self);
        for k in &self.kids {
            k.walk(f);
        }
    }
    /// Whether the symbol `v` appears in it.
    pub fn has(&self, v: u16) -> bool {
        let mut found = false;
        self.walk(&mut |t| found |= t.op == S::Var(v));
        found
    }
    /// `self` with every symbol `v` replaced by `by`.
    pub fn subst(&self, v: u16, by: &Tree) -> Tree {
        if self.op == S::Var(v) {
            return by.clone();
        }
        Tree {
            op: self.op,
            kids: self.kids.iter().map(|k| k.subst(v, by)).collect(),
            tag: self.tag,
        }
    }
    /// Its value with each symbol at `vals` (by place; a missing one is NaN). A derivative is
    /// a central difference.
    pub fn eval(&self, vals: &[f64]) -> f64 {
        self.at(&mut vals.to_vec())
    }
    fn at(&self, vals: &mut Vec<f64>) -> f64 {
        let k = |i: usize, vals: &mut Vec<f64>| self.kids.get(i).map_or(f64::NAN, |t| t.at(vals));
        match self.op {
            S::Num(r) => r.f64(),
            S::Real(b) => f64::from_bits(b),
            S::Var(v) => vals.get(usize::from(v)).copied().unwrap_or(f64::NAN),
            S::Add => k(0, vals) + k(1, vals),
            S::Mul => k(0, vals) * k(1, vals),
            S::Pow => {
                let (a, b) = (k(0, vals), k(1, vals));
                if b == b.round() && b.abs() < 64. {
                    a.powi(b as i32)
                } else {
                    a.powf(b)
                }
            }
            S::Sin => k(0, vals).sin(),
            S::Cos => k(0, vals).cos(),
            S::Exp => k(0, vals).exp(),
            S::Ln => k(0, vals).ln(),
            S::Abs => k(0, vals).abs(),
            S::Int => {
                // The antiderivative that is 0 at 0: Simpson's rule on 200 pieces.
                let Some(S::Var(v)) = self.kids.first().map(|x| x.op) else {
                    return f64::NAN;
                };
                let i = usize::from(v);
                let Some(x) = vals.get(i).copied() else {
                    return f64::NAN;
                };
                let n = 200;
                let h = x / n as f64;
                let mut sum = 0.;
                for j in 0..=n {
                    if let Some(s) = vals.get_mut(i) {
                        *s = h * j as f64;
                    }
                    let w = if j == 0 || j == n {
                        1.
                    } else if j % 2 == 1 {
                        4.
                    } else {
                        2.
                    };
                    sum += w * k(1, vals);
                }
                if let Some(s) = vals.get_mut(i) {
                    *s = x;
                }
                sum * h / 3.
            }
            S::D => {
                let Some(S::Var(v)) = self.kids.first().map(|x| x.op) else {
                    return f64::NAN;
                };
                let i = usize::from(v);
                let Some(x) = vals.get(i).copied() else {
                    return f64::NAN;
                };
                let h = 1e-5 * x.abs().max(1.);
                let side = |x: f64, vals: &mut Vec<f64>| {
                    if let Some(s) = vals.get_mut(i) {
                        *s = x;
                    }
                    k(1, vals)
                };
                // Richardson's two-step central difference, good to h⁴.
                let d1 = (side(x + h, vals) - side(x - h, vals)) / (2. * h);
                let d2 = (side(x + 2. * h, vals) - side(x - 2. * h, vals)) / (4. * h);
                if let Some(s) = vals.get_mut(i) {
                    *s = x;
                }
                (4. * d1 - d2) / 3.
            }
        }
    }
    /// Its dimension given each symbol's (`Ok(None)`: any, as zero is), or an error where two
    /// dimensions do not fit.
    pub fn dim(&self, book: &Book) -> Result<Option<Dim>, String> {
        let kids: Vec<Option<Dim>> = self
            .kids
            .iter()
            .map(|k| k.dim(book))
            .collect::<Result<_, _>>()?;
        let nums: Vec<Option<Rat>> = self.kids.iter().map(Tree::num).collect();
        match self.op {
            S::Var(v) => Ok(Some(book.dim(v))),
            op => combine(op, &kids, &nums),
        }
    }
    /// The expression as a student reads it, its symbols named from `book`.
    pub fn show(&self, book: &Book) -> String {
        let mut s = String::new();
        self.write(book, &mut s, 0);
        s
    }
    fn write(&self, book: &Book, s: &mut String, outer: u8) {
        let prec = self.prec();
        let paren = prec < outer;
        if paren {
            s.push('(');
        }
        match self.op {
            S::Num(r) => {
                let n = if r.d == 1 {
                    r.n.to_string()
                } else {
                    format!("{}/{}", r.n, r.d)
                };
                s.push_str(&n.replace('-', "−"));
            }
            S::Real(b) => {
                let _ = write!(s, "{}", crate::algebra::short(f64::from_bits(b)));
            }
            S::Var(v) => s.push_str(book.name(v)),
            S::Add => {
                let mut terms = Vec::new();
                self.flat(S::Add, &mut terms);
                for (i, t) in terms.iter().enumerate() {
                    match t.negated() {
                        Some(pos) => {
                            s.push_str(if i == 0 { "−" } else { " − " });
                            pos.write(book, s, 2);
                        }
                        None => {
                            if i > 0 {
                                s.push_str(" + ");
                            }
                            t.write(book, s, 1);
                        }
                    }
                }
            }
            S::Mul => self.write_product(book, s),
            S::Pow => {
                let (Some(b), Some(e)) = (self.kids.first(), self.kids.get(1)) else {
                    return;
                };
                match e.num() {
                    Some(r) if r.n < 0 => {
                        s.push_str("1/");
                        let pos = Tree::leaf(S::Num(Rat { n: -r.n, d: r.d }));
                        if r.n == -1 && r.d == 1 {
                            b.write(book, s, 4);
                        } else {
                            Tree::pow(b.clone(), pos).write(book, s, 4);
                        }
                    }
                    Some(Rat { n: 1, d: 2 }) => {
                        s.push('√');
                        b.write(book, s, 4);
                    }
                    Some(r) if r.is_int() && r.n > 0 => {
                        b.write(book, s, 4);
                        s.push_str(&crate::algebra::superscript(
                            i32::try_from(r.n).unwrap_or(0),
                        ));
                    }
                    _ => {
                        b.write(book, s, 4);
                        s.push('^');
                        e.write(book, s, 4);
                    }
                }
            }
            S::Abs => {
                s.push('|');
                if let Some(a) = self.kids.first() {
                    a.write(book, s, 0);
                }
                s.push('|');
            }
            S::Sin | S::Cos | S::Exp | S::Ln => {
                s.push_str(self.op.word());
                s.push('(');
                if let Some(a) = self.kids.first() {
                    a.write(book, s, 0);
                }
                s.push(')');
            }
            S::D if self.leibniz(book).is_some() => {
                s.push_str(&self.leibniz(book).unwrap_or_default());
            }
            S::Int => {
                s.push('∫');
                if let Some(a) = self.kids.get(1) {
                    a.write(book, s, 4);
                }
                s.push_str(" d");
                if let Some(x) = self.kids.first() {
                    x.write(book, s, 5);
                }
            }
            S::D => {
                s.push_str("d/d");
                if let Some(x) = self.kids.first() {
                    x.write(book, s, 5);
                }
                s.push(' ');
                if let Some(a) = self.kids.get(1) {
                    a.write(book, s, 4);
                }
            }
        }
        if paren {
            s.push(')');
        }
    }
    /// A derivative of a symbol in Leibniz's notation: dx/dt, d²x/dt².
    fn leibniz(&self, book: &Book) -> Option<String> {
        let (S::Var(x), Some(u)) = (self.kids.first()?.op, self.kids.get(1)) else {
            return None;
        };
        let x = book.name(x);
        match u.op {
            S::Var(v) => Some(format!("d{}/d{x}", book.name(v))),
            S::D => match (u.kids.first()?.op, u.kids.get(1)?.op) {
                (S::Var(y), S::Var(v)) if book.name(y) == x => {
                    Some(format!("d²{}/d{x}²", book.name(v)))
                }
                _ => None,
            },
            _ => None,
        }
    }
    /// Binding strength: a sum 1, a product 2 (a quotient 3), a power or a call 4, a leaf 5.
    fn prec(&self) -> u8 {
        match self.op {
            S::Num(r) if r.n < 0 || r.d != 1 => 2,
            S::Num(_) | S::Real(_) | S::Var(_) => 5,
            S::Add => 1,
            S::Mul => 2,
            S::D if self
                .kids
                .get(1)
                .is_some_and(|u| matches!(u.op, S::Var(_) | S::D)) =>
            {
                5
            }
            S::D | S::Int => 3,
            S::Pow
                if self
                    .kids
                    .get(1)
                    .and_then(Tree::num)
                    .is_some_and(|r| r.n < 0) =>
            {
                3
            }
            _ => 4,
        }
    }
    fn flat<'a>(&'a self, op: S, out: &mut Vec<&'a Tree>) {
        if self.op == op {
            for k in &self.kids {
                k.flat(op, out);
            }
        } else {
            out.push(self);
        }
    }
    /// The term without its minus sign, when it has one (−3, −1·x, −2·x·y).
    fn negated(&self) -> Option<Tree> {
        match self.op {
            S::Num(r) if r.n < 0 => Some(Tree::leaf(S::Num(Rat { n: -r.n, d: r.d }))),
            S::Mul => {
                let mut fs = Vec::new();
                self.flat(S::Mul, &mut fs);
                let i = fs.iter().position(|f| f.num().is_some_and(|r| r.n < 0))?;
                let mut rest: Vec<Tree> = fs.iter().map(|f| (*f).clone()).collect();
                let r = rest.get(i)?.num()?;
                if r.n == -1 && r.d == 1 {
                    rest.remove(i);
                } else if let Some(f) = rest.get_mut(i) {
                    *f = Tree::leaf(S::Num(Rat { n: -r.n, d: r.d }));
                }
                let mut it = rest.into_iter();
                let first = it.next()?;
                Some(it.fold(first, Tree::times))
            }
            _ => None,
        }
    }
    fn write_product(&self, book: &Book, s: &mut String) {
        let mut fs = Vec::new();
        self.flat(S::Mul, &mut fs);
        let (mut up, mut down): (Vec<Tree>, Vec<Tree>) = (Vec::new(), Vec::new());
        let mut coef = Rat::ONE;
        for f in fs {
            match (f.op, f.kids.get(1).and_then(Tree::num)) {
                (S::Num(r), _) => coef = coef.times(r).unwrap_or(coef),
                (S::Pow, Some(e)) if e.n < 0 => {
                    let b = f.kids.first().cloned().unwrap_or_else(|| Tree::int(1));
                    if e.n == -1 && e.d == 1 {
                        down.push(b);
                    } else {
                        down.push(Tree::pow(b, Tree::leaf(S::Num(Rat { n: -e.n, d: e.d }))));
                    }
                }
                _ => up.push(f.clone()),
            }
        }
        if coef.n < 0 {
            s.push('−');
            coef.n = -coef.n;
        }
        if coef.d != 1 {
            down.insert(0, Tree::int(coef.d));
        }
        let lead = coef.n != 1 || up.is_empty();
        if lead {
            let _ = write!(s, "{}", coef.n);
        }
        for (i, f) in up.iter().enumerate() {
            if i > 0 || lead {
                s.push('·');
            }
            f.write(book, s, 3);
        }
        if !down.is_empty() {
            s.push('/');
            if down.len() > 1 {
                s.push('(');
            }
            for (i, f) in down.iter().enumerate() {
                if i > 0 {
                    s.push('·');
                }
                f.write(book, s, 3);
            }
            if down.len() > 1 {
                s.push(')');
            }
        }
    }
}

/// The dimension `d` to the power `e`: each exponent times e, when that is whole (or a half
/// from a half: ψ³ of a ψ in m⁻³ᐟ²).
fn pow_dim(d: Dim, e: Rat) -> Option<Dim> {
    let mut out = [0i8; 7];
    for (o, x) in out.iter_mut().zip(d.in_halves()) {
        let p = i64::from(x).checked_mul(e.n)?;
        if p % e.d != 0 || ((p / e.d) % 2 != 0 && x % 2 == 0) {
            return None;
        }
        *o = i8::try_from(p / e.d).ok()?;
    }
    Some(Dim::halves(out))
}

/// The dimension of an op over its arguments' (`None`: any, as zero is), each argument's
/// number when it is one: an error where they do not fit.
pub(crate) fn combine(
    op: S,
    kids: &[Option<Dim>],
    nums: &[Option<Rat>],
) -> Result<Option<Dim>, String> {
    let k = |i: usize| kids.get(i).copied().flatten();
    let pure = |i: usize| -> Result<(), String> {
        match k(i) {
            Some(d) if !d.is_one() => Err(format!("{} of a quantity in {d}", op.word())),
            _ => Ok(()),
        }
    };
    match op {
        S::Num(r) if r.n == 0 => Ok(None),
        S::Num(_) | S::Real(_) | S::Var(_) => Ok(Some(Dim::ONE)),
        S::Add => match (k(0), k(1)) {
            (Some(a), Some(b)) if a != b => Err(format!("{a} added to {b}")),
            (a, b) => Ok(a.or(b)),
        },
        S::Mul => Ok(
            match (
                kids.first().copied().flatten(),
                kids.get(1).copied().flatten(),
            ) {
                (Some(a), Some(b)) => Some(a.times(b)),
                _ => None,
            },
        ),
        S::Pow => {
            pure(1)?;
            match (k(0), nums.get(1).copied().flatten()) {
                (None, _) => Ok(None),
                (Some(b), _) if b.is_one() => Ok(Some(b)),
                (Some(b), Some(e)) => pow_dim(b, e)
                    .map(Some)
                    .ok_or_else(|| format!("{b} to a power that leaves no whole unit")),
                (Some(b), None) => Err(format!("{b} to a power that is not a number")),
            }
        }
        S::Sin | S::Cos | S::Exp | S::Ln => {
            pure(0)?;
            Ok(Some(Dim::ONE))
        }
        S::Abs => Ok(k(0)),
        S::Int => Ok(match (k(1), k(0)) {
            (Some(a), Some(x)) => Some(a.times(x)),
            (Some(a), None) => Some(a),
            (None, _) => None,
        }),
        S::D => Ok(match (k(1), k(0)) {
            (Some(a), Some(x)) => Some(a.per(x)),
            (Some(a), None) => Some(a),
            (None, _) => None,
        }),
    }
}
