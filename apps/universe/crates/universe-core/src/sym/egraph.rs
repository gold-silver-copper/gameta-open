//! An e-graph: every form an expression is equal to, held at once, with why each pair is equal.
//!
//! Each node is kept as it was added (its arguments the ids of the terms it was made of), so
//! every id names one term. Equal terms share a class (a union-find over ids). Beside it a proof
//! forest joins the ids, each edge with its reason: a rule (one way or the other), the same op
//! over equal arguments, or arithmetic. Two terms of a class are explained by the path between
//! them, an edge of equal arguments by explaining the arguments, so a derivation is a list of
//! whole expressions, one rewrite apart.

use super::rule::{Cond, HOLES, Pat, Rewrite};
use super::tree::{Book, Rat, S, Tree};
use std::collections::HashMap;

/// Why two terms are equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Nothing joins them yet (a root of the proof forest).
    Given,
    /// The rule at this place, read left to right (`true`) or right to left.
    Rule(usize, bool),
    /// The same op over equal arguments.
    Same,
    /// Arithmetic on numbers.
    Count,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Node {
    op: S,
    kids: Vec<usize>,
}

/// What is known of a class: its value when it is a number, the symbols every form of it
/// depends on (as bits; a symbol past the 64th is counted as always there), the symbol it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Data {
    num: Option<Rat>,
    free: u64,
    var: Option<u16>,
}

const ANY: Data = Data {
    num: None,
    free: u64::MAX,
    var: None,
};

/// How far saturation goes.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub rounds: usize,
    pub nodes: usize,
    /// The most matches of one rule applied in a round.
    pub matches: usize,
}

impl Limits {
    pub const SMALL: Limits = Limits {
        rounds: 8,
        nodes: 6_000,
        matches: 1_000,
    };
}

/// What a run of saturation did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ran {
    pub rounds: usize,
    pub nodes: usize,
    pub classes: usize,
    /// Nothing more could be found equal.
    pub saturated: bool,
}

/// What an extraction looks for, by the cost of a node given its arguments' costs and ops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// The fewest symbols to read, a derivative left undone dearest.
    Read,
    /// The cheapest to evaluate, a call or a power dearer than a sum or a product.
    Gpu,
    /// Products spread over sums: the terms laid out one by one.
    Spread,
}

impl Purpose {
    fn cost(self, op: S, kids: &[(f64, S)]) -> f64 {
        let sum: f64 = kids.iter().map(|k| k.0).sum();
        let own = match (self, op) {
            // Undone calculus is dearest, and dearer the more it is of: a derivative pushed
            // down onto smaller pieces is nearer done (so a pass stops on progress, not on
            // the start).
            (_, S::D | S::Int) => 100. + sum * sum,
            (Purpose::Read, S::Num(r)) if r.d != 1 => 1.5,
            (Purpose::Read, S::Num(r)) if r.n < 0 => 1.2,
            (Purpose::Gpu, S::Sin | S::Cos | S::Exp | S::Ln) => 8.,
            (Purpose::Gpu, S::Pow) => match kids.get(1).map(|k| k.1) {
                Some(S::Num(r)) if r.d == 1 && r.n.abs() <= 2 => 1.5,
                _ => 6.,
            },
            (Purpose::Spread, S::Mul) if kids.iter().any(|k| k.1 == S::Add) => 30.,
            (_, S::Sin | S::Cos | S::Exp | S::Ln | S::Abs) => 1.5,
            _ => 1.,
        };
        own + sum
    }
}

/// One step of a derivation: the whole expression after it, and the rule that made it (none
/// for arithmetic).
#[derive(Clone, Debug)]
pub struct Step {
    pub tree: Tree,
    pub why: Why,
}

/// The e-graph.
#[derive(Clone, Debug, Default)]
pub struct EGraph {
    nodes: Vec<Node>,
    parent: Vec<usize>,
    size: Vec<usize>,
    exact: HashMap<Node, usize>,
    proof: Vec<(usize, Why)>,
    data: Vec<Data>,
    /// The ids in each class, by its root (rebuilt with the graph).
    members: HashMap<usize, Vec<usize>>,
    /// Each class's cheapest form for the last purpose extracted.
    best: HashMap<usize, (f64, usize)>,
}

type Subst = [usize; HOLES];
const UNBOUND: usize = usize::MAX;

impl EGraph {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn len(&self) -> usize {
        self.nodes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
    /// The class of `i`, by its root.
    pub fn find(&self, mut i: usize) -> usize {
        while let Some(&p) = self.parent.get(i) {
            if p == i {
                break;
            }
            i = p;
        }
        i
    }
    fn node(&self, i: usize) -> Option<&Node> {
        self.nodes.get(i)
    }
    fn data(&self, class: usize) -> Data {
        self.data.get(self.find(class)).copied().unwrap_or(ANY)
    }
    /// The number a class is, when it is one.
    pub fn number(&self, i: usize) -> Option<Rat> {
        self.data(i).num
    }
    /// Whether two ids are known equal.
    pub fn same(&self, a: usize, b: usize) -> bool {
        self.find(a) == self.find(b)
    }
    fn make(&self, n: &Node) -> Data {
        let kid = |i: usize| n.kids.get(i).map_or(ANY, |&k| self.data(k));
        let num = |i: usize| kid(i).num;
        let free = n.kids.iter().fold(0u64, |f, &k| f | self.data(k).free);
        let folded = match n.op {
            S::Num(r) => Some(r),
            S::Add => num(0).zip(num(1)).and_then(|(a, b)| a.plus(b)),
            S::Mul => match (num(0), num(1)) {
                (Some(a), Some(b)) => a.times(b),
                (Some(Rat::ZERO), _) | (_, Some(Rat::ZERO)) => Some(Rat::ZERO),
                _ => None,
            },
            S::Pow => num(0).zip(num(1)).and_then(|(a, b)| a.pow(b)),
            _ => None,
        };
        match n.op {
            S::Var(v) => Data {
                num: None,
                free: if v < 64 { 1 << v } else { u64::MAX },
                var: Some(v),
            },
            S::Num(_) | S::Real(_) => Data {
                num: folded,
                free: 0,
                var: None,
            },
            _ => Data {
                num: folded,
                free,
                var: None,
            },
        }
    }
    /// The term `op(kids)`, its id (the same id when that exact term is already here).
    pub fn add(&mut self, op: S, kids: Vec<usize>) -> usize {
        let n = Node { op, kids };
        if let Some(&i) = self.exact.get(&n) {
            return i;
        }
        let i = self.nodes.len();
        let d = self.make(&n);
        self.exact.insert(n.clone(), i);
        self.nodes.push(n);
        self.parent.push(i);
        self.size.push(1);
        self.proof.push((i, Why::Given));
        self.data.push(d);
        self.members.insert(i, vec![i]);
        i
    }
    /// A whole tree, its id; each subtree's tag is set to its id.
    pub fn add_tree(&mut self, t: &Tree) -> usize {
        let kids = t.kids.iter().map(|k| self.add_tree(k)).collect();
        self.add(t.op, kids)
    }
    /// The term an id names, each subtree tagged with its id.
    pub fn term(&self, i: usize) -> Tree {
        match self.node(i) {
            Some(n) => Tree {
                op: n.op,
                kids: n.kids.iter().map(|&k| self.term(k)).collect(),
                tag: i,
            },
            None => Tree::int(0),
        }
    }
    /// Join the classes of `a` and `b` for `why`; whether they were apart.
    pub fn union(&mut self, a: usize, b: usize, why: Why) -> bool {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra == rb {
            return false;
        }
        // The proof forest: `a` becomes the root of its tree, then hangs from `b`.
        let mut x = a;
        let mut carry = (a, Why::Given);
        while let Some(slot) = self.proof.get_mut(x) {
            let (p, w) = *slot;
            *slot = carry;
            if p == x {
                break;
            }
            carry = (x, w);
            x = p;
        }
        if let Some(slot) = self.proof.get_mut(a) {
            *slot = (b, why);
        }
        let (sa, sb) = (
            self.size.get(ra).copied().unwrap_or(1),
            self.size.get(rb).copied().unwrap_or(1),
        );
        let (big, small) = if sa >= sb { (ra, rb) } else { (rb, ra) };
        if let Some(p) = self.parent.get_mut(small) {
            *p = big;
        }
        if let Some(s) = self.size.get_mut(big) {
            *s = sa + sb;
        }
        let moved = self.members.remove(&small).unwrap_or_default();
        self.members.entry(big).or_default().extend(moved);
        true
    }
    /// Restore the graph's laws after unions: equal ops over equal arguments are one class,
    /// what is known of each class is up to date, and a class known to be a number holds it.
    pub fn rebuild(&mut self) {
        loop {
            let mut changed = false;
            // Congruence.
            let mut canon: HashMap<Node, usize> = HashMap::new();
            for i in 0..self.nodes.len() {
                let Some(n) = self.node(i) else { continue };
                let key = Node {
                    op: n.op,
                    kids: n.kids.iter().map(|&k| self.find(k)).collect(),
                };
                match canon.get(&key) {
                    Some(&j) if !self.same(i, j) => changed |= self.union(i, j, Why::Same),
                    Some(_) => {}
                    None => {
                        canon.insert(key, i);
                    }
                }
            }
            // What is known, to a fixed point.
            for _ in 0..64 {
                let mut next: HashMap<usize, Data> = HashMap::new();
                for i in 0..self.nodes.len() {
                    let Some(n) = self.node(i) else { continue };
                    let d = self.make(n);
                    let e = next.entry(self.find(i)).or_insert(ANY);
                    e.num = e.num.or(d.num);
                    e.free &= d.free;
                    e.var = e.var.or(d.var);
                }
                let mut moved = false;
                for (r, d) in next {
                    if let Some(slot) = self.data.get_mut(r)
                        && *slot != d
                    {
                        *slot = d;
                        moved = true;
                    }
                }
                if !moved {
                    break;
                }
            }
            // Numbers: a class known to be r gets the number r, joined by arithmetic on
            // numbers (its arguments read as their numbers, joined to them by Same).
            for i in 0..self.nodes.len() {
                let Some(n) = self.node(i).cloned() else {
                    continue;
                };
                let Some(r) = self.make(&n).num else { continue };
                if matches!(n.op, S::Num(_)) || self.has_number(i, r) {
                    continue;
                }
                let lit = self.add(S::Num(r), vec![]);
                let mut kids = Vec::new();
                for &k in &n.kids {
                    match self.data(k).num {
                        Some(kr) => kids.push(self.add(S::Num(kr), vec![])),
                        None => kids.push(k),
                    }
                }
                let plain = self.add(n.op, kids);
                changed |= self.union(plain, lit, Why::Count);
            }
            if !changed {
                break;
            }
        }
    }
    fn has_number(&self, i: usize, r: Rat) -> bool {
        self.members.get(&self.find(i)).is_some_and(|m| {
            m.iter()
                .any(|&j| self.node(j).is_some_and(|n| n.op == S::Num(r)))
        })
    }
    /// Every way `pat` matches the class `c`, extending `s`.
    fn matches(&self, pat: &Pat, c: usize, s: Subst, out: &mut Vec<Subst>, cap: usize) {
        if out.len() >= cap {
            return;
        }
        let c = self.find(c);
        match pat {
            Pat::Hole(h) => match s.get(*h) {
                Some(&b) if b == UNBOUND => {
                    let mut s = s;
                    if let Some(slot) = s.get_mut(*h) {
                        *slot = c;
                    }
                    out.push(s);
                }
                Some(&b) if self.find(b) == c => out.push(s),
                _ => {}
            },
            Pat::Node(op, ks) => {
                let Some(members) = self.members.get(&c) else {
                    return;
                };
                for &m in members {
                    let Some(n) = self.node(m) else { continue };
                    if n.op != *op || n.kids.len() != ks.len() {
                        continue;
                    }
                    let mut partial = vec![s];
                    for (kp, &kc) in ks.iter().zip(&n.kids) {
                        let mut next = Vec::new();
                        for p in partial {
                            self.matches(kp, kc, p, &mut next, cap);
                        }
                        partial = next;
                    }
                    out.extend(partial);
                    if out.len() >= cap {
                        return;
                    }
                }
            }
        }
    }
    fn holds(&self, when: &[Cond], s: &Subst) -> bool {
        let get = |h: usize| s.get(h).copied().unwrap_or(UNBOUND);
        when.iter().all(|c| match *c {
            Cond::Symbol(h) => self.data(get(h)).var.is_some(),
            Cond::FreeOf(a, x) => match self.data(get(x)).var {
                Some(v) if v < 64 => self.data(get(a)).free & (1 << v) == 0,
                _ => false,
            },
            Cond::NotZero(h) => self.data(get(h)).num != Some(Rat::ZERO),
            Cond::Number(h) => self.data(get(h)).num.is_some(),
            Cond::Whole(h) => self.data(get(h)).num.is_some_and(Rat::is_int),
            Cond::Not(h, v) => self.data(get(h)).num != Some(Rat::int(v)),
            Cond::Positive(_) => false,
        })
    }
    /// The pattern with its holes filled by `s`, added; its id.
    fn instantiate(&mut self, pat: &Pat, s: &Subst) -> usize {
        match pat {
            Pat::Hole(h) => s.get(*h).copied().unwrap_or(0),
            Pat::Node(op, ks) => {
                let kids = ks.iter().map(|k| self.instantiate(k, s)).collect();
                self.add(*op, kids)
            }
        }
    }
    /// Apply `rules` to every class until nothing new is found or a limit is met.
    pub fn run(&mut self, rules: &[Rewrite], limits: Limits) -> Ran {
        self.run_until(rules, limits, None)
    }
    /// As [`EGraph::run`], stopping too once the class of `watch` is known to be a number.
    pub fn run_until(&mut self, rules: &[Rewrite], limits: Limits, watch: Option<usize>) -> Ran {
        self.rebuild();
        let mut saturated = false;
        let mut rounds = 0;
        while rounds < limits.rounds && self.nodes.len() < limits.nodes {
            if watch.is_some_and(|w| self.number(w).is_some()) {
                break;
            }
            rounds += 1;
            let mut found: Vec<(usize, bool, Subst)> = Vec::new();
            let mut roots: Vec<usize> = self.members.keys().copied().collect();
            roots.sort_unstable();
            for (r, rule) in rules.iter().enumerate() {
                if !rule.automatic() {
                    continue;
                }
                let sides: &[(bool, &Pat)] = if rule.rule.both_ways {
                    &[(true, &rule.lhs), (false, &rule.rhs)]
                } else {
                    &[(true, &rule.lhs)]
                };
                for &(fwd, side) in sides {
                    if matches!(side, Pat::Hole(_)) {
                        continue;
                    }
                    let mut out = Vec::new();
                    for &c in &roots {
                        self.matches(side, c, [UNBOUND; HOLES], &mut out, limits.matches);
                    }
                    found.extend(
                        out.into_iter()
                            .filter(|s| self.holds(&rule.when, s))
                            .map(|s| (r, fwd, s)),
                    );
                }
            }
            let mut changed = false;
            for (r, fwd, s) in found {
                let Some(rule) = rules.get(r) else { continue };
                let (from, to) = if fwd {
                    (&rule.lhs, &rule.rhs)
                } else {
                    (&rule.rhs, &rule.lhs)
                };
                let a = self.instantiate(from, &s);
                let b = self.instantiate(to, &s);
                changed |= self.union(a, b, Why::Rule(r, fwd));
                if self.nodes.len() >= limits.nodes {
                    break;
                }
            }
            self.rebuild();
            if !changed {
                saturated = true;
                break;
            }
        }
        Ran {
            rounds,
            nodes: self.nodes.len(),
            classes: self.members.len(),
            saturated,
        }
    }
    /// The cheapest form of the class of `i` for `purpose`: its id in the graph (the form is
    /// added if it was not there as a whole term), so it can be explained.
    pub fn extract(&mut self, i: usize, purpose: Purpose) -> usize {
        self.best.clear();
        loop {
            let mut changed = false;
            for j in 0..self.nodes.len() {
                let Some(n) = self.node(j) else { continue };
                let mut kids = Vec::new();
                for &k in &n.kids {
                    match self.best.get(&self.find(k)) {
                        Some(&(c, b)) => kids.push((c, self.node(b).map_or(S::Add, |n| n.op))),
                        None => break,
                    }
                }
                if kids.len() != n.kids.len() {
                    continue;
                }
                let c = purpose.cost(n.op, &kids);
                let r = self.find(j);
                if self.best.get(&r).is_none_or(|&(old, _)| c < old - 1e-9) {
                    self.best.insert(r, (c, j));
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        let t = self.chosen(i, 0);
        let id = self.add_tree(&t);
        self.rebuild();
        id
    }
    fn chosen(&self, i: usize, depth: usize) -> Tree {
        let Some(n) = self
            .best
            .get(&self.find(i))
            .and_then(|&(_, b)| self.node(b))
        else {
            return self.term(i);
        };
        if depth > 200 {
            return self.term(i);
        }
        Tree::node(
            n.op,
            n.kids.iter().map(|&k| self.chosen(k, depth + 1)).collect(),
        )
    }
    /// The cheapest form of the class of `i` as a tree, for `purpose`.
    pub fn best(&mut self, i: usize, purpose: Purpose) -> Tree {
        let id = self.extract(i, purpose);
        self.term(id)
    }
    /// The derivation from the term `a` to the term `b` (equal ones): the first step is `a`
    /// itself, each next one rewrite on; loops are cut out. None when they are not equal or
    /// the derivation would be longer than `cap` steps.
    pub fn explain(&self, a: usize, b: usize, cap: usize) -> Option<Vec<Step>> {
        if !self.same(a, b) {
            return None;
        }
        let mut out = vec![Step {
            tree: self.term(a),
            why: Why::Given,
        }];
        self.path(a, b, 0, cap, &mut out)?;
        // Cut out loops: a form met again goes back to where it was first.
        let mut seen: HashMap<Tree, usize> = HashMap::new();
        let mut kept: Vec<Step> = Vec::new();
        for s in out {
            if let Some(&at) = seen.get(&s.tree) {
                for gone in kept.drain(at + 1..) {
                    seen.remove(&gone.tree);
                }
                continue;
            }
            seen.insert(s.tree.clone(), kept.len());
            kept.push(s);
        }
        Some(kept)
    }
    /// The rules on the derivation from `a` to `b`, each once in the order first met, without
    /// writing the derivation out.
    pub fn rules_used(&self, a: usize, b: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        self.walk_rules(a, b, &mut out, &mut seen, 0);
        out
    }
    fn walk_rules(
        &self,
        a: usize,
        b: usize,
        out: &mut Vec<usize>,
        seen: &mut std::collections::HashSet<(usize, usize)>,
        depth: usize,
    ) -> Option<()> {
        if a == b || depth > 400 || !seen.insert((a, b)) {
            return Some(());
        }
        let (ua, ub) = (self.up(a), self.up(b));
        let lca = *ua.iter().find(|x| ub.contains(x))?;
        let mut edges = Vec::new();
        for w in ua.iter().take_while(|&&x| x != lca) {
            edges.push((*w, self.proof.get(*w)?.0, self.proof.get(*w)?.1));
        }
        for w in ub.iter().take_while(|&&x| x != lca) {
            edges.push((self.proof.get(*w)?.0, *w, self.proof.get(*w)?.1));
        }
        for (x, y, why) in edges {
            match why {
                Why::Same => {
                    let (nx, ny) = (self.node(x)?, self.node(y)?);
                    for (&kx, &ky) in nx.kids.iter().zip(&ny.kids) {
                        self.walk_rules(kx, ky, out, seen, depth + 1)?;
                    }
                }
                Why::Rule(r, _) if !out.contains(&r) => out.push(r),
                _ => {}
            }
        }
        Some(())
    }
    /// The ids from `i` up to its proof root.
    fn up(&self, mut i: usize) -> Vec<usize> {
        let mut out = vec![i];
        while let Some(&(p, _)) = self.proof.get(i) {
            if p == i || out.len() > self.nodes.len() {
                break;
            }
            out.push(p);
            i = p;
        }
        out
    }
    /// Push the steps from `a` to `b` (each a whole tree of the term at hand) onto `out`.
    fn path(
        &self,
        a: usize,
        b: usize,
        depth: usize,
        cap: usize,
        out: &mut Vec<Step>,
    ) -> Option<()> {
        if a == b {
            return Some(());
        }
        if depth > 400 || out.len() > cap {
            return None;
        }
        let (ua, ub) = (self.up(a), self.up(b));
        let lca = *ua.iter().find(|x| ub.contains(x))?;
        // Edges as (from, to, why): up from a to the meeting point, then down to b.
        let (ia, ib) = (
            ua.iter().position(|&x| x == lca)?,
            ub.iter().position(|&x| x == lca)?,
        );
        let mut edges = Vec::new();
        for k in 0..ia {
            let (&x, &p) = (ua.get(k)?, ua.get(k + 1)?);
            edges.push((x, p, self.proof.get(x)?.1));
        }
        for k in (0..ib).rev() {
            let (&y, &p) = (ub.get(k)?, ub.get(k + 1)?);
            edges.push((p, y, flip(self.proof.get(y)?.1)));
        }
        for (x, y, why) in edges {
            match why {
                Why::Same => {
                    let (nx, ny) = (self.node(x)?, self.node(y)?);
                    let mut kids: Vec<Tree> = nx.kids.iter().map(|&k| self.term(k)).collect();
                    let start = out.len();
                    for (i, (&kx, &ky)) in nx.kids.iter().zip(&ny.kids).enumerate() {
                        let mut sub = Vec::new();
                        self.path(kx, ky, depth + 1, cap, &mut sub)?;
                        for s in sub {
                            if let Some(slot) = kids.get_mut(i) {
                                *slot = s.tree;
                            }
                            out.push(Step {
                                tree: Tree {
                                    op: nx.op,
                                    kids: kids.clone(),
                                    tag: x,
                                },
                                why: s.why,
                            });
                        }
                    }
                    if out.len() > start
                        && let Some(last) = out.last_mut()
                    {
                        last.tree = self.term(y);
                    }
                }
                why => out.push(Step {
                    tree: self.term(y),
                    why,
                }),
            }
            if out.len() > cap {
                return None;
            }
        }
        Some(())
    }
}

fn flip(w: Why) -> Why {
    match w {
        Why::Rule(r, fwd) => Why::Rule(r, !fwd),
        w => w,
    }
}

/// A tree simplified for `purpose` with the derivation to it: saturated with `rules` within
/// `limits`, its best form taken, and that form saturated afresh, until a pass finds nothing
/// better (at most eight passes). Starting again from the best form keeps each graph small
/// where sums and products in every order would fill one graph.
pub fn simplify(
    t: &Tree,
    rules: &[Rewrite],
    purpose: Purpose,
    limits: Limits,
) -> (Tree, Vec<Step>) {
    let mut now = t.clone();
    let mut steps = vec![Step {
        tree: t.clone(),
        why: Why::Given,
    }];
    for _ in 0..8 {
        let mut g = EGraph::new();
        let start = g.add_tree(&now);
        g.run(rules, limits);
        let end = g.extract(start, purpose);
        let next = g.term(end);
        if next == now {
            break;
        }
        match g.explain(start, end, 4_000) {
            Some(more) => steps.extend(more.into_iter().skip(1)),
            None => break,
        }
        now = next;
    }
    (now, steps)
}

/// As [`simplify`], without writing the derivation out: the best form and the rules on the
/// way to it (by place, each once). Stops early once the tree is known to be a number.
pub fn reduce(t: &Tree, rules: &[Rewrite], purpose: Purpose, limits: Limits) -> (Tree, Vec<usize>) {
    let mut now = t.clone();
    let mut used: Vec<usize> = Vec::new();
    for _ in 0..4 {
        let mut g = EGraph::new();
        let start = g.add_tree(&now);
        g.run_until(rules, limits, Some(start));
        let end = g.extract(start, purpose);
        let next = g.term(end);
        if next == now {
            break;
        }
        for r in g.rules_used(start, end) {
            if !used.contains(&r) {
                used.push(r);
            }
        }
        now = next;
    }
    (now, used)
}

/// The words for a step: its rule's name, or "arithmetic".
pub fn reason(rules: &[Rewrite], why: Why) -> String {
    match why {
        Why::Rule(r, fwd) => rules.get(r).map_or_else(String::new, |r| {
            if fwd || !r.rule.both_ways {
                r.rule.name.to_owned()
            } else {
                format!("{} (read back)", r.rule.name)
            }
        }),
        Why::Count => "arithmetic".to_owned(),
        Why::Same | Why::Given => String::new(),
    }
}

impl Book {
    /// `t` printed in this book's names (a shorthand for [`Tree::show`]).
    pub fn show(&self, t: &Tree) -> String {
        t.show(self)
    }
}
