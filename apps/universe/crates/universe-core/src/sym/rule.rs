//! Rewrite rules as data: a fact of mathematics `lhs = rhs` over holes, the rung it lives at
//! and when it holds.

use super::tree::{Rat, S, Sexp, build, combine};
use crate::units::Dim;

/// When a rule holds, beyond its two sides' shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// The hole is a symbol (the x of a derivative d/dx).
    Symbol(&'static str),
    /// The first hole does not depend on the second, a symbol.
    FreeOf(&'static str, &'static str),
    /// The hole is not the number 0.
    NotZero(&'static str),
    /// The hole is a number.
    Number(&'static str),
    /// The hole is a whole number.
    Whole(&'static str),
    /// The hole is not this number.
    Not(&'static str, i64),
    /// The hole's value is positive (where the rule is checked; the e-graph cannot know it,
    /// so a rule with this condition is only ever used by hand, never in saturation).
    Positive(&'static str),
}

/// A fact of mathematics as data: `lhs` and `rhs` are s-expressions over holes `?a`, the
/// language's ops and numbers (`(* ?a (+ ?b ?c))`); `rung` is the mathematics lens it belongs
/// to. A rule used both ways has the same holes on each side; a rule used one way (left to
/// right) has no hole on the right that is not on the left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub name: &'static str,
    pub rung: &'static str,
    pub lhs: &'static str,
    pub rhs: &'static str,
    pub when: &'static [When],
    pub both_ways: bool,
}

impl Rule {
    /// A rule used both ways that always holds.
    pub const fn eq(
        name: &'static str,
        rung: &'static str,
        lhs: &'static str,
        rhs: &'static str,
    ) -> Rule {
        Rule {
            name,
            rung,
            lhs,
            rhs,
            when: &[],
            both_ways: true,
        }
    }
    /// A rule used left to right only.
    pub const fn to(
        name: &'static str,
        rung: &'static str,
        lhs: &'static str,
        rhs: &'static str,
    ) -> Rule {
        Rule {
            both_ways: false,
            ..Rule::eq(name, rung, lhs, rhs)
        }
    }
    pub const fn when(self, when: &'static [When]) -> Rule {
        Rule { when, ..self }
    }
    /// Its compiled form, or why it is not well made.
    pub fn compile(&'static self) -> Result<Rewrite, String> {
        let mut holes: Vec<String> = Vec::new();
        let read = |s: &str, add: bool, holes: &mut Vec<String>| -> Result<Pat, String> {
            build(
                &Sexp::parse(s)?,
                &mut |w| {
                    let Some(h) = w.strip_prefix('?') else {
                        return Err(format!("{}: a symbol {w} in a rule", self.name));
                    };
                    match holes.iter().position(|x| x == h) {
                        Some(i) => Ok(Pat::Hole(i)),
                        None if add => {
                            holes.push(h.to_owned());
                            Ok(Pat::Hole(holes.len() - 1))
                        }
                        None => Err(format!("{}: ?{h} only on the right", self.name)),
                    }
                },
                &Pat::Node,
            )
        };
        let lhs = read(self.lhs, true, &mut holes)?;
        let left = holes.len();
        let rhs = read(self.rhs, self.both_ways, &mut holes)?;
        if holes.len() != left {
            return Err(format!("{}: a hole only on the right", self.name));
        }
        if self.both_ways && (0..left).any(|h| !rhs.holds(h)) {
            return Err(format!(
                "{}: a hole only on the left of a two-way rule",
                self.name
            ));
        }
        if holes.len() > HOLES {
            return Err(format!("{}: more than {HOLES} holes", self.name));
        }
        if matches!(lhs, Pat::Hole(_)) {
            return Err(format!("{}: its left side is only a hole", self.name));
        }
        let hole = |n: &str| {
            holes
                .iter()
                .position(|h| h == n)
                .ok_or_else(|| format!("{}: no hole ?{n}", self.name))
        };
        let mut when = Vec::new();
        for w in self.when {
            when.push(match *w {
                When::Symbol(a) => Cond::Symbol(hole(a)?),
                When::FreeOf(a, x) => Cond::FreeOf(hole(a)?, hole(x)?),
                When::NotZero(a) => Cond::NotZero(hole(a)?),
                When::Number(a) => Cond::Number(hole(a)?),
                When::Whole(a) => Cond::Whole(hole(a)?),
                When::Not(a, v) => Cond::Not(hole(a)?, v),
                When::Positive(a) => Cond::Positive(hole(a)?),
            });
        }
        Ok(Rewrite {
            rule: self,
            lhs,
            rhs,
            holes,
            when,
        })
    }
}

/// The most holes a rule has.
pub const HOLES: usize = 6;

/// A side of a rule: a hole, or an op over sides.
#[derive(Clone, Debug, PartialEq)]
pub enum Pat {
    Hole(usize),
    Node(S, Vec<Pat>),
}

impl Pat {
    fn holds(&self, h: usize) -> bool {
        match self {
            Pat::Hole(i) => *i == h,
            Pat::Node(_, ks) => ks.iter().any(|k| k.holds(h)),
        }
    }
    /// Its dimension given each hole's (an error where they do not fit).
    pub fn dim(&self, holes: &[Option<Dim>]) -> Result<Option<Dim>, String> {
        match self {
            Pat::Hole(i) => Ok(holes.get(*i).copied().flatten()),
            Pat::Node(op, ks) => {
                let kids: Vec<Option<Dim>> =
                    ks.iter().map(|k| k.dim(holes)).collect::<Result<_, _>>()?;
                let nums: Vec<Option<Rat>> = ks
                    .iter()
                    .map(|k| match k {
                        Pat::Node(S::Num(r), _) => Some(*r),
                        _ => None,
                    })
                    .collect();
                combine(*op, &kids, &nums)
            }
        }
    }
}

/// A condition on holes, by number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cond {
    Symbol(usize),
    FreeOf(usize, usize),
    NotZero(usize),
    Number(usize),
    Whole(usize),
    Not(usize, i64),
    Positive(usize),
}

/// A rule compiled: its sides as patterns, its holes' names and its conditions.
#[derive(Clone, Debug)]
pub struct Rewrite {
    pub rule: &'static Rule,
    pub lhs: Pat,
    pub rhs: Pat,
    pub holes: Vec<String>,
    pub when: Vec<Cond>,
}

impl Rewrite {
    /// Whether saturation may use it (a rule that holds only for positive values may not).
    pub fn automatic(&self) -> bool {
        !self.when.iter().any(|c| matches!(c, Cond::Positive(_)))
    }
}

/// Every rule of `rules` compiled, or the first that is not well made.
pub fn compile(rules: &'static [Rule]) -> Result<Vec<Rewrite>, String> {
    rules.iter().map(Rule::compile).collect()
}
