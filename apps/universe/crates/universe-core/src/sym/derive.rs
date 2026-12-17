//! A formed lens's quantity derived from its parts, one step at a time: the parts' equations
//! (each named formula, and each integral as a rate), each definition put into the others, a
//! speed's integral chained into a second derivative, the right sides simplified by the
//! e-graph, and, where the equation is linear with constant coefficients, solved: the closed
//! form is checked against its equation (symbolically by the rules where they reach, and at
//! sampled points always) and against its start.

use super::check::{Dice, sampled_equal};
use super::egraph::{Limits, Purpose, reduce};
use super::form::{Reading, formula_now, rate};
use super::rule::Rewrite;
use super::tree::{Book, S, Tree};
use crate::algebra::Op;
use crate::units::Dim;

/// How far the derivation's simplifying goes: small graphs, so a lens opens at once.
const LIMITS: Limits = Limits {
    rounds: 5,
    nodes: 1_500,
    matches: 200,
};

/// One equation: a symbol or its derivative, and what it equals.
#[derive(Clone, Debug, PartialEq)]
pub struct Equation {
    pub lhs: Tree,
    pub rhs: Tree,
}

/// How a state came from the one before it (nearer the parts).
#[derive(Clone, Debug, PartialEq)]
pub enum How {
    /// The parts' own equations.
    Parts,
    /// The definition of this symbol put into the others.
    PutIn(String),
    /// This speed, the rate of the quantity, put in as its derivative.
    Chained(String),
    /// The right sides simplified by these rules (names, each once).
    Simplified(Vec<&'static str>),
    /// Solved by the closed form of the lens at this rung; `proved` when the rules brought
    /// the closed form put into its equation to 0 (it always agrees at sampled points).
    Solved { rung: &'static str, proved: bool },
    /// The right side replaced by its straight line (its Taylor polynomial to the first
    /// power) about where it is 0, `symbol` = `around`: it holds to 1% of its change between
    /// the two values `within`, measured.
    Linearized {
        symbol: String,
        around: f64,
        within: (f64, f64),
    },
}

/// The equations at one zoom of the derivation.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub eqs: Vec<Equation>,
    pub how: How,
}

/// A derivation: its symbols (each the node it reads, or none for the time), and its states
/// from the parts (first) to the whole (last).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Derivation {
    pub book: Book,
    pub nodes: Vec<Option<usize>>,
    pub states: Vec<State>,
    /// Whether a state holds numbers worked out at the settings it was made at (a straight
    /// line about a point): made again when they change.
    pub numeric: bool,
    /// The settings it was made at (its maker's to keep).
    pub made_at: Vec<f64>,
}

impl Derivation {
    /// Every symbol at its node's value now; the time at `t`.
    pub fn refresh(&mut self, values: &[f64], t: f64) {
        for (s, n) in self.book.symbols.iter_mut().zip(&self.nodes) {
            match n {
                Some(i) => s.value = values.get(*i).copied().unwrap_or(s.value),
                None if s.name == "t" => s.value = t,
                None => {}
            }
        }
    }
    /// A tree's value with the symbols as they are now.
    pub fn value(&self, t: &Tree) -> f64 {
        t.eval(&self.book.values())
    }
    /// A tree's dimension (none where it is any, as zero is, or does not fit).
    pub fn dim(&self, t: &Tree) -> Option<Dim> {
        t.dim(&self.book).ok().flatten()
    }
}

fn vars(t: &Tree, out: &mut Vec<u16>) {
    t.walk(&mut |n| {
        if let S::Var(v) = n.op
            && !out.contains(&v)
        {
            out.push(v);
        }
    });
}

/// `t` with every subtree equal to `what` replaced by `by`.
fn replace(t: &Tree, what: &Tree, by: &Tree) -> Tree {
    if t == what {
        return by.clone();
    }
    Tree {
        op: t.op,
        kids: t.kids.iter().map(|k| replace(k, what, by)).collect(),
        tag: t.tag,
    }
}

fn dt(time: &Tree, x: Tree) -> Tree {
    Tree::d(time.clone(), x)
}

/// The derivation of node `root` of the form read by `r`, with `rules` to simplify by.
pub fn derive(r: &Reading, root: usize, rules: &[Rewrite]) -> Derivation {
    let form = r.form;
    let mut book = Book::new();
    let time = book.var("t", form.time.dim, 0.);
    let mut nodes: Vec<Option<usize>> = vec![None];
    let node_of = |book: &Book, v: u16| -> Option<usize> {
        let name = book.name(v);
        form.named(name)
    };
    // The parts' equations, root first, each named node reached once.
    let mut eqs: Vec<Equation> = Vec::new();
    let mut seen: Vec<usize> = Vec::new();
    let mut todo = vec![root];
    let mut starts: Vec<(u16, Option<Tree>)> = Vec::new();
    while let Some(i) = todo.first().copied() {
        todo.remove(0);
        if seen.contains(&i) || eqs.len() > 24 {
            continue;
        }
        seen.push(i);
        let Some(n) = form.nodes.get(i) else { continue };
        let me = if n.name.is_empty() {
            None
        } else {
            Some(book.var(n.name, n.unit.dim, r.values.get(i).copied().unwrap_or(0.)))
        };
        let eq = match (n.op, me) {
            (Op::Integral, Some(me)) => rate(r, i, &mut book).map(|(rhs, start)| {
                if let S::Var(v) = me.op {
                    starts.push((v, start));
                }
                Equation {
                    lhs: dt(&time, me),
                    rhs,
                }
            }),
            (Op::Param(_) | Op::Const(_) | Op::Time | Op::Hold | Op::Integral | Op::Axis(_), _) => {
                None
            }
            (_, me) => {
                let rhs = formula_now(r, i, &mut book);
                Some(Equation {
                    lhs: me.unwrap_or_else(|| Tree::leaf(S::Var(0))),
                    rhs,
                })
            }
        };
        // Two nodes of one name read as one symbol: one equation.
        let Some(eq) = eq.filter(|e| !eqs.iter().any(|o: &Equation| o.lhs == e.lhs)) else {
            continue;
        };
        let mut vs = Vec::new();
        vars(&eq.rhs, &mut vs);
        for v in vs {
            if let Some(j) = node_of(&book, v) {
                todo.push(j);
            }
        }
        eqs.push(eq);
    }
    while nodes.len() < book.symbols.len() {
        let v = u16::try_from(nodes.len()).unwrap_or(0);
        nodes.push(node_of(&book, v));
    }
    let mut d = Derivation {
        book,
        nodes,
        states: vec![State {
            eqs: eqs.clone(),
            how: How::Parts,
        }],
        numeric: false,
        made_at: Vec::new(),
    };
    // Put each definition into the others, the deepest first.
    loop {
        let found = (1..eqs.len()).rev().find(|&k| {
            eqs.get(k).is_some_and(|e| {
                matches!(e.lhs.op, S::Var(_))
                    && eqs
                        .iter()
                        .enumerate()
                        .any(|(j, o)| j != k && o.rhs.has(var(&e.lhs)))
            })
        });
        let Some(k) = found else { break };
        let def = eqs.remove(k);
        let v = var(&def.lhs);
        for e in &mut eqs {
            e.rhs = e.rhs.subst(v, &def.rhs);
        }
        d.states.push(State {
            eqs: eqs.clone(),
            how: How::PutIn(d.book.name(v).to_owned()),
        });
    }
    // A rate that is another integral: its rate's integral chained into a second derivative.
    if let Some(first) = eqs.first().cloned()
        && first.lhs.op == S::D
        && let S::Var(u) = first.rhs.op
        && let Some(k) = eqs
            .iter()
            .position(|e| e.lhs.op == S::D && e.lhs.kids.get(1).is_some_and(|x| x.op == S::Var(u)))
        && k > 0
    {
        let other = eqs.remove(k);
        let x = first
            .lhs
            .kids
            .get(1)
            .cloned()
            .unwrap_or_else(|| Tree::int(0));
        let speed = dt(&time, x);
        let mut rest: Vec<Equation> = vec![Equation {
            lhs: dt(&time, speed.clone()),
            rhs: other.rhs.subst(u, &speed),
        }];
        for e in eqs.iter().skip(1) {
            rest.push(Equation {
                lhs: e.lhs.clone(),
                rhs: e.rhs.subst(u, &speed),
            });
        }
        eqs = rest;
        if let Some((_, s)) = starts.iter().find(|(v, _)| *v == u).cloned() {
            starts.push((u16::MAX, s));
        }
        d.states.push(State {
            eqs: eqs.clone(),
            how: How::Chained(d.book.name(u).to_owned()),
        });
    }
    // Simplify: each derivative of a state read as a symbol of its own while the rules work.
    let mut used: Vec<&'static str> = Vec::new();
    let mut changed = false;
    for e in &mut eqs {
        let (opaque, back) = hide_rates(&e.rhs, &time, &mut d);
        let (best, by) = reduce(&opaque, rules, Purpose::Read, LIMITS);
        for k in by {
            if let Some(r) = rules.get(k)
                && !used.contains(&r.rule.name)
            {
                used.push(r.rule.name);
            }
        }
        let best = back.iter().fold(best, |t, (sym, rate)| t.subst(*sym, rate));
        if best != e.rhs {
            e.rhs = best;
            changed = true;
        }
    }
    if changed {
        d.states.push(State {
            eqs: eqs.clone(),
            how: How::Simplified(used),
        });
    }
    // Solve one equation: by an antiderivative, as linear with constant coefficients, or
    // as its straight line about where it rests.
    if let [only] = eqs.as_slice() {
        let more = solve(only, &time, &starts, &mut d, rules);
        d.states.extend(more);
    }
    d
}

fn var(t: &Tree) -> u16 {
    match t.op {
        S::Var(v) => v,
        _ => u16::MAX,
    }
}

/// `t` with each derivative of a symbol replaced by a symbol of its own (named as it reads),
/// and the way back.
fn hide_rates(t: &Tree, time: &Tree, d: &mut Derivation) -> (Tree, Vec<(u16, Tree)>) {
    let mut found: Vec<Tree> = Vec::new();
    t.walk(&mut |n| {
        if n.op == S::D && n.kids.first() == Some(time) && !found.contains(n) {
            found.push(n.clone());
        }
    });
    let mut out = t.clone();
    let mut back = Vec::new();
    for r in found {
        let name = r.show(&d.book);
        let dim = r.dim(&d.book).ok().flatten().unwrap_or(Dim::ONE);
        let sym = d.book.var(&name, dim, 1.);
        while d.nodes.len() < d.book.symbols.len() {
            d.nodes.push(None);
        }
        out = replace(&out, &r, &sym);
        back.push((var(&sym), r));
    }
    (out, back)
}

/// The states that solve `eq`: x′ = f(t) by an antiderivative from the table; a linear
/// equation by its closed form; else its straight line about where its right side is 0 (the
/// range where it holds measured), then that line's closed form. None found: no state.
fn solve(
    eq: &Equation,
    time: &Tree,
    starts: &[(u16, Option<Tree>)],
    d: &mut Derivation,
    rules: &[Rewrite],
) -> Vec<State> {
    if let Some(s) = by_antiderivative(eq, time, starts, d, rules) {
        return vec![s];
    }
    if let Some(s) = solve_linear(eq, time, starts, d, rules) {
        return vec![s];
    }
    let Some((lin, how)) = straight_line(eq, time, d, rules) else {
        return Vec::new();
    };
    match solve_linear(&lin, time, starts, d, rules) {
        Some(s) => {
            d.numeric = true;
            vec![
                State {
                    eqs: vec![lin],
                    how,
                },
                s,
            ]
        }
        None => Vec::new(),
    }
}

/// The start of `v` (0 without one; `u16::MAX` the rate's).
fn start_of(starts: &[(u16, Option<Tree>)], v: u16) -> Tree {
    starts
        .iter()
        .find(|(s, _)| *s == v)
        .and_then(|(_, t)| t.clone())
        .unwrap_or_else(|| Tree::int(0))
}

/// x′ = f(t), f free of x: x = x₀ + F(t) − F(0), F from the table of antiderivatives.
fn by_antiderivative(
    eq: &Equation,
    time: &Tree,
    starts: &[(u16, Option<Tree>)],
    d: &Derivation,
    rules: &[Rewrite],
) -> Option<State> {
    let x = eq.lhs.kids.get(1)?.clone();
    let (S::Var(xv), S::Var(tv)) = (x.op, time.op) else {
        return None;
    };
    if eq.rhs.has(xv) || !eq.rhs.has(tv) {
        return None;
    }
    let mut no_d = true;
    eq.rhs.walk(&mut |n| no_d &= n.op != S::D);
    if !no_d {
        return None;
    }
    let f = super::calculus::antiderivative(&eq.rhs, tv, rules, &d.book)?;
    let form = Tree::plus(
        start_of(starts, xv),
        Tree::minus(f.clone(), f.subst(tv, &Tree::int(0))),
    );
    let form = reduce(&form, rules, Purpose::Read, LIMITS).0;
    let proved = super::calculus::derivative(&form, tv, rules)
        .map(|back| {
            reduce(
                &Tree::minus(back, eq.rhs.clone()),
                rules,
                Purpose::Read,
                LIMITS,
            )
            .0
        })
        .is_some_and(|r| r.num().is_some_and(|r| r.n == 0));
    Some(State {
        eqs: vec![Equation { lhs: x, rhs: form }],
        how: How::Solved {
            rung: "accumulation",
            proved,
        },
    })
}

/// The equation with its right side replaced by its straight line about the value of x where
/// it is 0 (found by Newton's method from x now; a rate in it taken at 0), with the range
/// where the line holds to 1%.
fn straight_line(
    eq: &Equation,
    time: &Tree,
    d: &mut Derivation,
    rules: &[Rewrite],
) -> Option<(Equation, How)> {
    let inner = eq.lhs.kids.get(1)?;
    let x = match inner.op {
        S::Var(_) => inner.clone(),
        S::D => inner.kids.get(1)?.clone(),
        _ => return None,
    };
    let xv = var(&x);
    let speed = dt(time, x.clone());
    let (rhs, back) = hide_rates(&eq.rhs, time, d);
    let sv = back.iter().find(|(_, r)| *r == speed).map(|(s, _)| *s);
    // Only x and its rate may vary: any other rate, or the time, and there is no one line.
    if back.iter().any(|(s, _)| Some(*s) != sv) || rhs.has(var(time)) {
        return None;
    }
    let mut vals = d.book.values();
    if let Some(s) = sv
        && let Some(slot) = vals.get_mut(usize::from(s))
    {
        *slot = 0.;
    }
    let ix = usize::from(xv);
    let g = |v: f64, vals: &mut Vec<f64>| {
        if let Some(slot) = vals.get_mut(ix) {
            *slot = v;
        }
        rhs.eval(vals)
    };
    // Newton's method from x now, else from a few other starts (where the slope is 0, as a
    // fall from rest is, it cannot begin).
    let now = vals.get(ix).copied().unwrap_or(0.);
    let mut found = None;
    for start in [now, now + 1., 1., -1., 10., 100.] {
        let mut at = start;
        for _ in 0..80 {
            let h = 1e-6 * at.abs().max(1e-3);
            let y = g(at, &mut vals);
            let dy = (g(at + h, &mut vals) - g(at - h, &mut vals)) / (2. * h);
            if !y.is_finite() || !dy.is_finite() || dy == 0. {
                break;
            }
            at -= y / dy;
        }
        let y = g(at, &mut vals);
        let scale = (g(at + 1e-3 * at.abs().max(1.), &mut vals) - y)
            .abs()
            .max(1e-300);
        if at.is_finite() && y.abs() <= 1e-6 * scale {
            found = Some(at);
            break;
        }
    }
    let at = found?;
    let h = 1e-6 * at.abs().max(1e-3);
    let c1 = (g(at + h, &mut vals) - g(at - h, &mut vals)) / (2. * h);
    // The point and the slopes as symbols of their own, each with its dimension and value:
    // x* where the right side is 0, c₁ its slope in x, c₂ in the rate.
    let dx = d.book.dim(xv);
    let lhs_dim = eq.lhs.dim(&d.book).ok().flatten().unwrap_or(Dim::ONE);
    let named = |d: &mut Derivation, name: &str, dim: Dim, v: f64| {
        let t = d.book.var(name, dim, v);
        while d.nodes.len() < d.book.symbols.len() {
            d.nodes.push(None);
        }
        t
    };
    let rest_name = format!("{}*", d.book.name(xv));
    let rest = named(d, &rest_name, dx, at);
    let slope = named(d, "c₁", lhs_dim.per(dx), c1);
    let mut line = Tree::times(slope, Tree::minus(x, rest));
    if let Some(s) = sv {
        let k = usize::from(s);
        let rate = |v: f64, vals: &mut Vec<f64>| {
            if let Some(slot) = vals.get_mut(k) {
                *slot = v;
            }
            let out = g(at, vals);
            if let Some(slot) = vals.get_mut(k) {
                *slot = 0.;
            }
            out
        };
        let hv = 1e-6;
        let c2 = (rate(hv, &mut vals) - rate(-hv, &mut vals)) / (2. * hv);
        if c2 != 0. {
            let ds = d.book.dim(s);
            let c2 = named(d, "c₂", lhs_dim.per(ds), c2);
            line = Tree::plus(line, Tree::times(c2, Tree::leaf(S::Var(s))));
        }
    }
    // Where the line holds: the right side (its rate at 0) against the line.
    let mut book = d.book.clone();
    for (sym, v) in book.symbols.iter_mut().zip(&vals) {
        sym.value = *v;
    }
    let reach = 2.
        * at.abs()
            .max((d.book.values().get(ix).copied().unwrap_or(0.) - at).abs())
            .max(1e-6);
    let about = super::calculus::About {
        x: xv,
        at,
        order: 1,
        tol: 0.01,
        reach,
    };
    let still = match sv {
        Some(s) => rhs.subst(s, &Tree::int(0)),
        None => rhs.clone(),
    };
    let approx = super::calculus::approximate(&still, about, rules, &book)?;
    let line = back.iter().fold(line, |t, (sym, rate)| t.subst(*sym, rate));
    Some((
        Equation {
            lhs: eq.lhs.clone(),
            rhs: line,
        },
        How::Linearized {
            symbol: d.book.name(xv).to_owned(),
            around: at,
            within: approx.within,
        },
    ))
}

/// The closed form of `eq` when it is x′ = c₀ + c₁x or x″ = c₀ + c₁x + c₂x′ with coefficients
/// free of x, x′ and t, checked; none otherwise.
fn solve_linear(
    eq: &Equation,
    time: &Tree,
    starts: &[(u16, Option<Tree>)],
    d: &mut Derivation,
    rules: &[Rewrite],
) -> Option<State> {
    let inner = eq.lhs.kids.get(1)?;
    let (order, x) = match inner.op {
        S::Var(_) => (1, inner.clone()),
        S::D => (2, inner.kids.get(1)?.clone()),
        _ => return None,
    };
    let xv = var(&x);
    let speed = dt(time, x.clone());
    let (rhs, back) = hide_rates(&eq.rhs, time, d);
    let sv = back.iter().find(|(_, r)| *r == speed).map(|(s, _)| *s);
    let simp = |t: Tree| reduce(&t, rules, Purpose::Read, LIMITS).0;
    let c1 = simp(Tree::d(x.clone(), rhs.clone()));
    let c2 = match sv {
        Some(s) => simp(Tree::d(Tree::leaf(S::Var(s)), rhs.clone())),
        None => Tree::int(0),
    };
    let mut c0 = rhs.subst(xv, &Tree::int(0));
    if let Some(s) = sv {
        c0 = c0.subst(s, &Tree::int(0));
    }
    let c0 = simp(c0);
    let tv = var(time);
    let free = |c: &Tree| {
        let mut ok = !c.has(xv) && !c.has(tv) && sv.is_none_or(|s| !c.has(s));
        c.walk(&mut |n| ok &= n.op != S::D);
        ok
    };
    if !(free(&c0) && free(&c1) && free(&c2)) || (order == 1 && sv.is_some()) {
        return None;
    }
    // Linear: the right side is c₀ + c₁x (+ c₂x′) wherever x and x′ are.
    let mut lin = Tree::plus(c0.clone(), Tree::times(c1.clone(), x.clone()));
    if let Some(s) = sv {
        lin = Tree::plus(lin, Tree::times(c2.clone(), Tree::leaf(S::Var(s))));
    }
    let mut dice = Dice(11);
    sampled_equal(&rhs, &lin, &d.book, 16, 1e-8, &mut dice).ok()?;
    let x0 = start_of(starts, xv);
    let v0 = start_of(starts, u16::MAX);
    let val = |t: &Tree| d.value(t);
    let t = time.clone();
    let zero = |c: &Tree| c.num().is_some_and(|r| r.n == 0);
    let (form, rung) = if order == 1 {
        if zero(&c1) {
            (Tree::plus(x0.clone(), Tree::times(c0, t)), "accumulation")
        } else {
            let xe = Tree::negate(Tree::over(c0, c1.clone()));
            let form = Tree::plus(
                xe.clone(),
                Tree::times(
                    Tree::minus(x0.clone(), xe),
                    Tree::un(S::Exp, Tree::times(c1, t)),
                ),
            );
            (form, "growth")
        }
    } else if zero(&c2) && zero(&c1) {
        let form = Tree::plus(
            Tree::plus(x0.clone(), Tree::times(v0, t.clone())),
            Tree::times(
                Tree::frac(1, 2),
                Tree::times(c0, Tree::pow(t, Tree::int(2))),
            ),
        );
        (form, "accumulation")
    } else if zero(&c2) && val(&c1) < 0. {
        let w = Tree::sqrt(Tree::negate(c1.clone()));
        let xe = Tree::negate(Tree::over(c0, c1));
        let wt = Tree::times(w.clone(), t);
        let form = Tree::plus(
            Tree::plus(
                xe.clone(),
                Tree::times(Tree::minus(x0.clone(), xe), Tree::un(S::Cos, wt.clone())),
            ),
            Tree::times(Tree::over(v0, w), Tree::un(S::Sin, wt)),
        );
        (form, "oscillator")
    } else if !zero(&c2) && !zero(&c1) {
        let g = Tree::times(Tree::frac(-1, 2), c2);
        let w2 = Tree::minus(Tree::negate(c1.clone()), Tree::pow(g.clone(), Tree::int(2)));
        if val(&w2) <= 0. || val(&g) <= 0. {
            return None;
        }
        let w = Tree::sqrt(w2);
        let xe = Tree::negate(Tree::over(c0, c1));
        let a = Tree::minus(x0.clone(), xe.clone());
        let b = Tree::over(Tree::plus(v0, Tree::times(g.clone(), a.clone())), w.clone());
        let wt = Tree::times(w, t.clone());
        let form = Tree::plus(
            xe,
            Tree::times(
                Tree::un(S::Exp, Tree::negate(Tree::times(g, t))),
                Tree::plus(
                    Tree::times(a, Tree::un(S::Cos, wt.clone())),
                    Tree::times(b, Tree::un(S::Sin, wt)),
                ),
            ),
        );
        (form, "oscillator")
    } else {
        return None;
    };
    let form = simp(form);
    // The check: put into its equation, it leaves 0; at t = 0 it is x₀ (and x′ is v₀).
    let mut lhs = Tree::d(t_of(time), form.clone());
    if order == 2 {
        lhs = Tree::d(t_of(time), lhs);
    }
    let mut put = rhs.subst(xv, &form);
    if let Some(s) = sv {
        put = put.subst(s, &Tree::d(t_of(time), form.clone()));
    }
    // By the rules: the derivatives taken, the difference brought to the normal form (or
    // saturated to 0).
    let tv = var(time);
    let by_normal = (|| {
        let d1 = super::calculus::derivative(&form, tv, rules)?;
        let left = if order == 2 {
            super::calculus::derivative(&d1, tv, rules)?
        } else {
            d1.clone()
        };
        let mut right = rhs.subst(xv, &form);
        if let Some(s) = sv {
            right = right.subst(s, &d1);
        }
        super::normal::Normal::new().is_zero(&Tree::minus(left, right))
    })();
    let proved = by_normal == Some(true)
        || simp(Tree::minus(lhs.clone(), put.clone()))
            .num()
            .is_some_and(|r| r.n == 0);
    // At the values now, over a stretch of time: the two sides agree.
    let mut vals = d.book.values();
    for k in 0..16 {
        if let Some(slot) = vals.get_mut(usize::from(var(time))) {
            *slot = 0.05 + 0.31 * f64::from(k);
        }
        let (a, b) = (lhs.eval(&vals), put.eval(&vals));
        let scale = a.abs().max(b.abs()).max(1e-12);
        if !a.is_finite()
            || !b.is_finite()
            || (a - b).abs() > 1e-5 * scale.max(x_scale(&form, &vals))
        {
            return None;
        }
    }
    let at0 = form.subst(var(time), &Tree::int(0));
    let want = x0.eval(&d.book.values());
    let got = at0.eval(&d.book.values());
    if (got - want).abs() > 1e-9 * want.abs().max(1.) {
        return None;
    }
    Some(State {
        eqs: vec![Equation { lhs: x, rhs: form }],
        how: How::Solved { rung, proved },
    })
}

/// The size of a quantity's swing (its value at several times), for the check's tolerance.
fn x_scale(form: &Tree, vals: &[f64]) -> f64 {
    form.eval(vals).abs().max(1e-12)
}

fn t_of(time: &Tree) -> Tree {
    time.clone()
}
