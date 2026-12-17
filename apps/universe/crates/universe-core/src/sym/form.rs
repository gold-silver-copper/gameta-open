//! The algebra's forms read as trees: a node's formula in the symbols of the nodes it reads,
//! each symbol with the dimension the types left on its node and its value now.

use super::tree::{Book, Rat, S, Tree};
use crate::algebra::{Form, Op};
use crate::units::Dim;

/// A number as an exact fraction when it is one with a denominator up to 12.
pub(crate) fn exact(v: f64) -> Option<Rat> {
    (1..=12).find_map(|d| {
        let n = v * d as f64;
        (n == n.round() && n.abs() < 1e12)
            .then(|| Rat::new(n as i64, d))
            .flatten()
    })
}

/// The symbol a node is read as when another node's formula reads it: its name, or its op's
/// sign and place.
fn symbol(form: &Form, i: usize, values: &[f64], book: &mut Book) -> Tree {
    let Some(n) = form.nodes.get(i) else {
        return Tree::int(0);
    };
    let name = if n.name.is_empty() {
        format!("{}{i}", n.op.sign())
    } else {
        n.name.to_owned()
    };
    book.var(
        &name,
        n.unit.dim,
        values.get(i).copied().unwrap_or(f64::NAN),
    )
}

/// A form as it stands: each node's value now and its weight (a part taken away weighs 0 and
/// reads as its neutral value).
#[derive(Clone, Copy, Debug)]
pub struct Reading<'a> {
    pub form: &'a Form,
    pub values: &'a [f64],
    pub weight: &'a [f64],
}

/// The formula of node `i` of `form`: each node it reads that has a name (or holds state, or is
/// beyond the language) becomes a symbol, valued from `values` (each node's value, by place),
/// and the nodes between are written out. An integral reads as its own symbol; its rate is
/// [`rate`].
pub fn formula(form: &Form, i: usize, values: &[f64], book: &mut Book) -> Tree {
    let r = Reading {
        form,
        values,
        weight: &[],
    };
    read(&r, i, book, true, 0)
}

/// As [`formula`], with the parts taken away (by `weight`) read as their neutral values.
pub fn formula_now(r: &Reading, i: usize, book: &mut Book) -> Tree {
    read(r, i, book, true, 0)
}

/// The rate an integral node moves by (dx/dt = this), in the symbols it reads; its start, if
/// it has one.
pub fn rate(r: &Reading, i: usize, book: &mut Book) -> Option<(Tree, Option<Tree>)> {
    let n = r.form.nodes.get(i)?;
    if n.op != Op::Integral {
        return None;
    }
    let rate = read(r, *n.args.first()?, book, false, 0);
    let start = n.args.get(1).map(|&s| read(r, s, book, false, 0));
    Some((rate, start))
}

fn read(r: &Reading, i: usize, book: &mut Book, top: bool, depth: usize) -> Tree {
    let (form, values) = (r.form, r.values);
    let Some(n) = form.nodes.get(i) else {
        return Tree::int(0);
    };
    if let Some(p) = n.part
        && r.weight.get(i).is_some_and(|&w| w <= 0.5)
    {
        return exact(p.neutral).map_or_else(|| Tree::real(p.neutral), |q| Tree::leaf(S::Num(q)));
    }
    let stop = !top && !n.name.is_empty();
    if stop || depth > 64 {
        return symbol(form, i, values, book);
    }
    let arg = |k: usize, book: &mut Book| -> Tree {
        n.args
            .get(k)
            .map_or_else(|| Tree::int(0), |&a| read(r, a, book, false, depth + 1))
    };
    let all = |book: &mut Book| -> Vec<Tree> { (0..n.args.len()).map(|k| arg(k, book)).collect() };
    match n.op {
        Op::Const(v) => match exact(v) {
            Some(r) => Tree::leaf(S::Num(r)),
            None if !n.name.is_empty() => symbol(form, i, values, book),
            None => Tree::real(v),
        },
        Op::Param(_) | Op::Integral | Op::Hold => symbol(form, i, values, book),
        Op::Time => book.var("t", form.time.dim, values.get(i).copied().unwrap_or(0.)),
        Op::Axis(a) => {
            let name = ["x", "y", "z"].get(a).copied().unwrap_or("z");
            book.var(name, n.unit.dim, 0.)
        }
        Op::Sum => fold(all(book), Tree::plus, 0),
        Op::Product => fold(all(book), Tree::times, 1),
        Op::Difference => Tree::minus(arg(0, book), arg(1, book)),
        Op::Quotient => Tree::over(arg(0, book), arg(1, book)),
        Op::Neg => Tree::negate(arg(0, book)),
        Op::Sin => Tree::un(S::Sin, arg(0, book)),
        Op::Cos => Tree::un(S::Cos, arg(0, book)),
        Op::Exp => Tree::un(S::Exp, arg(0, book)),
        Op::Ln => Tree::un(S::Ln, arg(0, book)),
        Op::Sqrt => Tree::sqrt(arg(0, book)),
        Op::Abs => Tree::un(S::Abs, arg(0, book)),
        Op::Square => Tree::pow(arg(0, book), Tree::int(2)),
        Op::Pow => Tree::pow(arg(0, book), arg(1, book)),
        _ => symbol(form, i, values, book),
    }
}

fn fold(xs: Vec<Tree>, f: fn(Tree, Tree) -> Tree, unit: i64) -> Tree {
    let mut it = xs.into_iter();
    match it.next() {
        Some(first) => it.fold(first, f),
        None => Tree::int(unit),
    }
}

/// Whether a tree's dimension, from its symbols, is `want` (any where it is zero).
pub fn fits(t: &Tree, book: &Book, want: Dim) -> bool {
    matches!(t.dim(book), Ok(None)) || matches!(t.dim(book), Ok(Some(d)) if d == want)
}
