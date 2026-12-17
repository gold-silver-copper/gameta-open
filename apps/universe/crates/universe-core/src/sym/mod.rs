//! Symbolic mathematics, our own: expressions as trees, an e-graph that holds every equivalent
//! form of one at once, rewrite rules as data, and a small random tester that checks each rule.
//!
//! The language is small on purpose: numbers, symbols, sums and products of two, powers, sine,
//! cosine, the exponential, the logarithm and the derivative. A difference is a sum with −1
//! times the second term, a quotient a product with a power −1, a square root a power ½; the
//! printer puts them back as a student reads them.
//!
//! - [`Tree`]: one expression, printed by [`Tree::show`], evaluated by [`Tree::eval`] (a
//!   derivative by a central difference), its dimension found by [`Tree::dim`].
//! - [`Rule`]: a fact of mathematics as data, `lhs = rhs` over holes `?a`, with the rung (the
//!   mathematics lens) it belongs to and the conditions under which it holds.
//! - [`EGraph`]: equality saturation over the rules; [`EGraph::extract`] picks the form that
//!   serves a [`Purpose`]; [`EGraph::explain`] gives the rewrite steps from one form to another.
//! - [`check`]: every rule's two sides agree at sampled points, and keep their units.

mod calculus;
mod check;
mod derive;
mod egraph;
mod form;
mod normal;
pub mod program;
mod rule;
mod tree;

pub use calculus::*;
pub use check::*;
pub use derive::*;
pub use egraph::*;
pub use form::*;
pub use normal::*;
pub use rule::*;
pub use tree::*;

#[cfg(test)]
mod tests;
