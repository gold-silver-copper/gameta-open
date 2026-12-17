//! Calculus on trees by the rules: derivatives, Taylor polynomials, antiderivatives from the
//! table of them (each checked by its derivative), and a form approximated about a point with
//! the range where the approximation holds, measured.

use super::check::{Dice, sampled_equal};
use super::egraph::{Limits, Purpose, reduce};
use super::rule::Rewrite;
use super::tree::{Book, Rat, S, Tree};

const LIMITS: Limits = Limits {
    rounds: 6,
    nodes: 2_500,
    matches: 300,
};

fn has(t: &Tree, op: S) -> bool {
    let mut found = false;
    t.walk(&mut |n| found |= n.op == op);
    found
}

/// d/dx of `t` by the rules (none if a derivative is left undone).
pub fn derivative(t: &Tree, x: u16, rules: &[Rewrite]) -> Option<Tree> {
    let d = reduce(
        &Tree::d(Tree::leaf(S::Var(x)), t.clone()),
        rules,
        Purpose::Read,
        LIMITS,
    )
    .0;
    (!has(&d, S::D)).then_some(d)
}

/// The Taylor polynomial of `t` in x about `at`, to the power `n`: Σ f⁽ᵏ⁾(a)/k! (x − a)ᵏ.
pub fn taylor(t: &Tree, x: u16, at: &Tree, n: usize, rules: &[Rewrite]) -> Option<Tree> {
    let var = Tree::leaf(S::Var(x));
    let mut f = t.clone();
    let mut sum: Option<Tree> = None;
    let mut fact: i64 = 1;
    for k in 0..=n {
        if k > 0 {
            f = derivative(&f, x, rules)?;
            fact = fact.checked_mul(i64::try_from(k).ok()?)?;
        }
        let coef = reduce(&f.subst(x, at), rules, Purpose::Read, LIMITS).0;
        if coef.num() == Some(Rat::ZERO) {
            continue;
        }
        let power = Tree::pow(
            Tree::minus(var.clone(), at.clone()),
            Tree::int(i64::try_from(k).ok()?),
        );
        let term = Tree::times(Tree::over(coef, Tree::int(fact)), power);
        sum = Some(match sum {
            Some(s) => Tree::plus(s, term),
            None => term,
        });
    }
    let sum = sum.unwrap_or_else(|| Tree::int(0));
    Some(reduce(&sum, rules, Purpose::Read, LIMITS).0)
}

/// An antiderivative of `t` in x from the table among `rules`, checked: its derivative by the
/// rules is `t` again, and agrees with `t` at sampled points (none when the table has no way).
pub fn antiderivative(t: &Tree, x: u16, rules: &[Rewrite], book: &Book) -> Option<Tree> {
    let f = reduce(
        &Tree::integral(Tree::leaf(S::Var(x)), t.clone()),
        rules,
        Purpose::Read,
        LIMITS,
    )
    .0;
    if has(&f, S::Int) {
        return None;
    }
    let back = derivative(&f, x, rules)?;
    sampled_equal(t, &back, book, 16, 1e-7, &mut Dice(3)).ok()?;
    Some(f)
}

/// A form approximated about a point, and where the approximation holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Approx {
    /// The Taylor polynomial.
    pub form: Tree,
    /// The point, and its order.
    pub at: f64,
    pub order: usize,
    /// The values of x either side of the point between which the polynomial is within `tol`
    /// of the form (as a share of how far the polynomial has moved from the point's value).
    pub within: (f64, f64),
    pub tol: f64,
}

/// Where to approximate: the symbol x, the point, the order, the share it must hold to, and
/// how far either side to look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct About {
    pub x: u16,
    pub at: f64,
    pub order: usize,
    pub tol: f64,
    pub reach: f64,
}

/// `t` with x at `v`, the other symbols at `vals`.
fn at_x(t: &Tree, i: usize, v: f64, vals: &mut [f64]) -> f64 {
    if let Some(s) = vals.get_mut(i) {
        *s = v;
    }
    t.eval(vals)
}

/// `t` approximated about a point (see [`About`]), the range where it holds measured by
/// walking out from the point, the other symbols at their values in `book`.
pub fn approximate(t: &Tree, about: About, rules: &[Rewrite], book: &Book) -> Option<Approx> {
    let About {
        x,
        at,
        order,
        tol,
        reach,
    } = about;
    let point = match super::form::exact(at) {
        Some(r) => Tree::leaf(S::Num(r)),
        None => Tree::real(at),
    };
    let form = taylor(t, x, &point, order, rules)?;
    let mut vals = book.values();
    let i = usize::from(x);
    let base = at_x(t, i, at, &mut vals);
    let mut side = |sign: f64| {
        let steps = 400;
        let mut last = 0.;
        for k in 1..=steps {
            let d = sign * reach * k as f64 / steps as f64;
            let (e, p) = (
                at_x(t, i, at + d, &mut vals),
                at_x(&form, i, at + d, &mut vals),
            );
            if !(e.is_finite() && p.is_finite() && (e - p).abs() <= tol * (p - base).abs()) {
                break;
            }
            last = d;
        }
        at + last
    };
    let within = (side(-1.), side(1.));
    Some(Approx {
        form,
        at,
        order,
        within,
        tol,
    })
}
