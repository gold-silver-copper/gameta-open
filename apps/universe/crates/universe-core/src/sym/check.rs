//! A small random tester, our own: each rule's two sides agree at sampled points, with its
//! holes filled by random expressions, and keep their dimension whatever dimensions its holes
//! are given.

use super::rule::{Cond, Pat, Rewrite};
use super::tree::{Book, S, Tree};
use crate::units::Dim;

/// Dice: SplitMix64, the same numbers again for the same seed.
#[derive(Clone, Copy, Debug)]
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in lo..hi.
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * ((self.roll() >> 11) as f64 / (1u64 << 53) as f64)
    }
    /// One of 0..n.
    pub fn pick(&mut self, n: usize) -> usize {
        (self.roll() % n.max(1) as u64) as usize
    }
}

/// Whether two values agree to a part in `tol` (both non-finite counts as agreeing, as one
/// side undefined where the other is: `None`).
fn agree(a: f64, b: f64, tol: f64) -> Option<bool> {
    match (a.is_finite(), b.is_finite()) {
        (true, true) => Some((a - b).abs() <= tol * a.abs().max(b.abs()).max(1.)),
        (false, false) => Some(true),
        _ => None,
    }
}

/// `a` and `b` evaluated at `n` points, each symbol at its value in `book` times a number
/// from 0.3 to 2: an error naming the first point where they differ by more than `tol` (a
/// part of the larger, or of 1), or where one is defined and the other is not.
pub fn sampled_equal(
    a: &Tree,
    b: &Tree,
    book: &Book,
    n: usize,
    tol: f64,
    dice: &mut Dice,
) -> Result<(), String> {
    let defined = sampled(a, b, book, n, tol, false, dice)?;
    if defined * 2 < n {
        return Err(format!("{} is undefined at most points", a.show(book)));
    }
    Ok(())
}

/// As [`sampled_equal`], giving how many points were defined; with `one_way`, a point where
/// `a` is undefined is passed over (a rewrite of `a` into `b` need only hold where `a` means
/// something).
fn sampled(
    a: &Tree,
    b: &Tree,
    book: &Book,
    n: usize,
    tol: f64,
    one_way: bool,
    dice: &mut Dice,
) -> Result<usize, String> {
    let base = book.values();
    let mut defined = 0;
    for _ in 0..n {
        let vals: Vec<f64> = base.iter().map(|v| v * dice.range(0.3, 2.)).collect();
        let (x, y) = (a.eval(&vals), b.eval(&vals));
        if one_way && !x.is_finite() {
            continue;
        }
        match agree(x, y, tol) {
            Some(true) => defined += usize::from(x.is_finite()),
            _ => {
                return Err(format!(
                    "{} = {x} but {} = {y} at {vals:?}",
                    a.show(book),
                    b.show(book)
                ));
            }
        }
    }
    Ok(defined)
}

/// The pattern with its holes filled.
pub fn fill(p: &Pat, holes: &[Tree]) -> Tree {
    match p {
        Pat::Hole(h) => holes.get(*h).cloned().unwrap_or_else(|| Tree::int(0)),
        Pat::Node(op, ks) => Tree::node(*op, ks.iter().map(|k| fill(k, holes)).collect()),
    }
}

/// A random small expression in `vars` (symbols of the book, by place), positive if asked.
fn random(dice: &mut Dice, vars: &[u16], positive: bool) -> Tree {
    let v = |dice: &mut Dice| match vars.get(dice.pick(vars.len())) {
        Some(&v) => Tree::leaf(S::Var(v)),
        None => Tree::frac(3, 2),
    };
    let c = |dice: &mut Dice| {
        let cs = [(2, 1), (3, 1), (1, 2), (5, 3), (7, 4)];
        let (n, d) = cs.get(dice.pick(cs.len())).copied().unwrap_or((2, 1));
        Tree::frac(n, d)
    };
    let shapes = if positive { 6 } else { 9 };
    match dice.pick(shapes) {
        0 => v(dice),
        1 => Tree::plus(v(dice), c(dice)),
        2 => Tree::times(c(dice), v(dice)),
        3 => Tree::pow(v(dice), Tree::int(2)),
        4 => Tree::un(S::Exp, Tree::times(Tree::frac(1, 2), v(dice))),
        5 => Tree::times(v(dice), v(dice)),
        6 => Tree::un(S::Sin, v(dice)),
        7 => Tree::minus(v(dice), c(dice)),
        _ => Tree::un(S::Cos, Tree::plus(v(dice), c(dice))),
    }
}

/// Check one rule: filled 40 ways with random expressions (its conditions kept), its two
/// sides agree at 24 points each; and its two sides keep one dimension whatever dimensions
/// its holes are given (a side that does not fit when the other does is an error).
pub fn check_rule(rule: &Rewrite, seed: u64) -> Result<(), String> {
    let name = rule.rule.name;
    let mut book = Book::new();
    let (x, y) = (0u16, 1u16);
    book.var("x", Dim::ONE, 1.);
    book.var("y", Dim::ONE, 1.);
    let mut dice = Dice(seed);
    let n = rule.holes.len();
    let calculus = has_d(&rule.lhs) || has_d(&rule.rhs);
    let tol = if calculus { 1e-6 } else { 1e-9 };
    let mut defined = 0;
    for _ in 0..40 {
        let mut holes: Vec<Tree> = Vec::new();
        for h in 0..n {
            let has = |f: &dyn Fn(&Cond) -> bool| rule.when.iter().any(f);
            let t = if has(&|c| *c == Cond::Symbol(h)) {
                Tree::leaf(S::Var(x))
            } else if has(&|c| matches!(c, Cond::FreeOf(a, _) if *a == h)) {
                random(&mut dice, &[y], has(&|c| *c == Cond::Positive(h)))
            } else if has(&|c| *c == Cond::Whole(h)) {
                let not = |v: i64| !has(&|c| *c == Cond::Not(h, v));
                let ok: Vec<i64> = [2, 3, -1, -2, 1].into_iter().filter(|v| not(*v)).collect();
                Tree::int(ok.get(dice.pick(ok.len())).copied().unwrap_or(2))
            } else if has(&|c| *c == Cond::Number(h)) {
                let cs = [(2, 1), (3, 1), (-1, 1), (1, 2), (-2, 1), (3, 2)];
                let (a, b) = cs.get(dice.pick(cs.len())).copied().unwrap_or((2, 1));
                Tree::frac(a, b)
            } else {
                random(&mut dice, &[x, y], has(&|c| *c == Cond::Positive(h)))
            };
            holes.push(t);
        }
        let (mut l, mut r) = (fill(&rule.lhs, &holes), fill(&rule.rhs, &holes));
        // An antiderivative is checked by its derivative: d/dx of the right side is the
        // integrand.
        if let (S::Int, [x, f]) = (l.op, l.kids.as_slice()) {
            (l, r) = (f.clone(), Tree::d(x.clone(), r));
        }
        defined += sampled(&l, &r, &book, 24, tol, !rule.rule.both_ways, &mut dice)
            .map_err(|e| format!("{name}: {e}"))?;
    }
    if defined < 40 * 24 / 4 {
        return Err(format!(
            "{name}: its left side is undefined at most points tried"
        ));
    }
    // Units: every way of giving the holes one of four dimensions.
    let pool = [
        Dim::ONE,
        Dim::new([1, 0, 0, 0, 0, 0, 0]),
        Dim::new([0, 0, 1, 0, 0, 0, 0]),
        Dim::new([1, 0, -1, 0, 0, 0, 0]),
    ];
    let mut any_fits = false;
    let total = pool.len().pow(u32::try_from(n).unwrap_or(0));
    for mut code in 0..total {
        let dims: Vec<Option<Dim>> = (0..n)
            .map(|_| {
                let d = pool.get(code % pool.len()).copied();
                code /= pool.len();
                d
            })
            .collect();
        let (l, r) = (rule.lhs.dim(&dims), rule.rhs.dim(&dims));
        let fit = |a: Option<Dim>, b: Option<Dim>| a.is_none() || b.is_none() || a == b;
        match (l, r) {
            (Ok(a), Ok(b)) if fit(a, b) => any_fits = true,
            (Ok(a), Ok(b)) => {
                return Err(format!("{name}: {a:?} becomes {b:?} with holes {dims:?}"));
            }
            (Ok(_), Err(e)) => {
                return Err(format!(
                    "{name}: the right side does not fit ({e}) with holes {dims:?}"
                ));
            }
            (Err(e), Ok(_)) if rule.rule.both_ways => {
                return Err(format!(
                    "{name}: the left side does not fit ({e}) with holes {dims:?}"
                ));
            }
            _ => {}
        }
    }
    if !any_fits {
        return Err(format!("{name}: no dimensions of its holes fit"));
    }
    Ok(())
}

fn has_d(p: &Pat) -> bool {
    match p {
        Pat::Hole(_) => false,
        Pat::Node(op, ks) => matches!(op, S::D | S::Int) || ks.iter().any(has_d),
    }
}
