//! The spine of mathematics as data: every concept up to a strong undergraduate foundation,
//! in the order the whole level is built (number and arithmetic; algebra; functions;
//! trigonometry, geometry and complex numbers; limits, the derivative and the integral; series;
//! vectors and matrices; differential equations; probability and statistics; vector calculus;
//! Fourier and partial differential equations). Each concept is made of the concepts its lens
//! holds and runs (its `parts`, its lens's `built_from`), all beneath it: every link a part
//! whose code runs; it names the formula machinery ([`Node`]) and the rules of
//! [`super::rules`] it needs, and is shown by the lens of mathematics with its key once that
//! lens is written.
//!
//! What exists is never written here: a concept's lens, nodes and rules are looked up
//! ([`Concept::lens`], [`Node::built`], [`Concept::rules_missing`]), so the table says what is
//! left to do as the level grows. A concept's rung is one more than the highest of what it is
//! made of. The integrator keeps this table; a writer who holds a new part asks for its
//! line to change.

use super::rules::all as rules;
use crate::Lens;

/// A branch of the spine, in the order mathematics is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Branch {
    Number,
    Algebra,
    Functions,
    Trigonometry,
    Calculus,
    Series,
    Linear,
    Differential,
    Probability,
    Statistics,
    Networks,
    VectorCalculus,
    Fourier,
}

impl Branch {
    pub const ALL: [Branch; 13] = [
        Branch::Number,
        Branch::Algebra,
        Branch::Functions,
        Branch::Trigonometry,
        Branch::Calculus,
        Branch::Series,
        Branch::Linear,
        Branch::Differential,
        Branch::Probability,
        Branch::Statistics,
        Branch::Networks,
        Branch::VectorCalculus,
        Branch::Fourier,
    ];
    /// Its name, short, as the home's shelf shows it.
    pub fn shelf(self) -> &'static str {
        match self {
            Branch::Trigonometry => "trigonometry",
            Branch::Calculus => "calculus",
            Branch::Fourier => "Fourier and PDEs",
            Branch::Statistics => "statistics",
            Branch::Networks => "networks",
            b => b.name(),
        }
    }
    /// Its folder under `math/`, holding its lenses, their list and its rules.
    pub fn dir(self) -> &'static str {
        match self {
            Branch::Number => "number",
            Branch::Algebra => "algebra",
            Branch::Functions => "functions",
            Branch::Trigonometry => "trigonometry",
            Branch::Calculus => "calculus",
            Branch::Series => "series",
            Branch::Linear => "linear",
            Branch::Differential => "differential",
            Branch::Probability => "probability",
            Branch::Statistics => "statistics",
            Branch::Networks => "networks",
            Branch::VectorCalculus => "vector_calculus",
            Branch::Fourier => "fourier_pde",
        }
    }
    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Branch::Number => "number and arithmetic",
            Branch::Algebra => "algebra",
            Branch::Functions => "functions",
            Branch::Trigonometry => "trigonometry, geometry and complex numbers",
            Branch::Calculus => "limits, the derivative and the integral",
            Branch::Series => "series",
            Branch::Linear => "vectors and matrices",
            Branch::Differential => "differential equations",
            Branch::Probability => "probability and statistics",
            Branch::Statistics => "statistics and research methods",
            Branch::Networks => "graphs and networks",
            Branch::VectorCalculus => "vector calculus",
            Branch::Fourier => "Fourier and partial differential equations",
        }
    }
}

/// A piece of formula machinery a concept's lens is written with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    /// A fixed number.
    Const,
    /// A slider.
    Param,
    /// The time.
    Time,
    /// A coordinate of the point a field is evaluated at (the x of a graph).
    Axis,
    Sum,
    Product,
    Difference,
    Quotient,
    Neg,
    Square,
    Sqrt,
    Sin,
    Cos,
    Exp,
    Ln,
    /// aᵇ for any a > 0 and b, and any a for a whole b.
    Pow,
    /// |a|.
    Abs,
    /// The angle of a point (x, y) from the x axis.
    Atan2,
    /// An integral in the form's time (a state).
    Integral,
    /// The k of a series' term.
    Index,
    /// A term added n times.
    Series,
    /// A step taken n times.
    Iterate,
    /// The k-th of a list of given numbers.
    Item,
    /// n copies side by side, each with its neighbours (one dimension).
    Lattice,
    /// A chance draw.
    Draw,
    /// 1 when a is less than b.
    Less,
    /// A member's held value in an ensemble.
    Hold,
    /// A statistic gathered over an ensemble.
    Gather,
    /// A complex number a + bi, typed (`algebra::Complex`).
    Complex,
    /// A vector of a fixed size, typed (`algebra::Vector`).
    Vector,
    /// A matrix of fixed sizes, typed (`algebra::Matrix`).
    Matrix,
    /// A limit as an object: its approach and its bound (`algebra::Limit`).
    Limit,
    /// The eigenvalues of a 2 by 2 matrix (`Matrix::eigenvalues`).
    Eigen,
    /// The remainder of a whole division, and the whole part.
    Remainder,
    /// n choose k, and n!.
    Choose,
    /// The root of an equation found by steps (bisection, Newton's), as a node.
    Solve,
    /// A definite integral over a coordinate, between two bounds (not in time).
    Definite,
    /// ∂/∂x of a node, as a node.
    Partial,
    /// A lattice in two or three dimensions.
    Grid,
    /// The discrete Fourier transform of a list.
    Transform,
}

impl Node {
    pub const ALL: [Node; 40] = [
        Node::Const,
        Node::Param,
        Node::Time,
        Node::Axis,
        Node::Sum,
        Node::Product,
        Node::Difference,
        Node::Quotient,
        Node::Neg,
        Node::Square,
        Node::Sqrt,
        Node::Sin,
        Node::Cos,
        Node::Exp,
        Node::Ln,
        Node::Pow,
        Node::Abs,
        Node::Atan2,
        Node::Integral,
        Node::Index,
        Node::Series,
        Node::Iterate,
        Node::Item,
        Node::Lattice,
        Node::Draw,
        Node::Less,
        Node::Hold,
        Node::Gather,
        Node::Complex,
        Node::Vector,
        Node::Matrix,
        Node::Limit,
        Node::Eigen,
        Node::Remainder,
        Node::Choose,
        Node::Solve,
        Node::Definite,
        Node::Partial,
        Node::Grid,
        Node::Transform,
    ];
    /// Whether the algebra has it (a test builds every one that does).
    pub fn built(self) -> bool {
        true
    }
}

/// A concept of the spine.
#[derive(Clone, Copy, Debug)]
pub struct Concept {
    /// Its key; the key of the lens that shows it, once written.
    pub key: &'static str,
    pub title: &'static str,
    pub branch: Branch,
    /// The concepts its lens holds and runs: its lens's `built_from`, no more and no less.
    pub parts: &'static [&'static str],
    /// The formula machinery its lens needs.
    pub nodes: &'static [Node],
    /// The rules (by name) it needs, each true from its rung on.
    pub rules: &'static [&'static str],
}

const fn c(
    key: &'static str,
    title: &'static str,
    branch: Branch,
    parts: &'static [&'static str],
    nodes: &'static [Node],
    rules: &'static [&'static str],
) -> Concept {
    Concept {
        key,
        title,
        branch,
        parts,
        nodes,
        rules,
    }
}

/// Where a rule a concept needs stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleState {
    /// In the rules, at a lens at or below the concept.
    Here,
    /// In the rules, but at a higher lens: it moves down when the concept's lens is written.
    Higher(&'static str),
    /// Not written yet.
    Missing,
}

impl Concept {
    /// Its height: one more than the highest concept of this spine it is built from (1 for
    /// none), computed from the links.
    pub fn rung(&self) -> u16 {
        static RUNGS: std::sync::OnceLock<std::collections::HashMap<&str, u16>> =
            std::sync::OnceLock::new();
        RUNGS
            .get_or_init(|| {
                crate::heights(&SPINE.iter().map(|c| (c.key, c.parts)).collect::<Vec<_>>())
            })
            .get(self.key)
            .copied()
            .unwrap_or(0)
    }
    /// The lens that shows it, if written.
    pub fn lens(&self) -> Option<&'static Lens> {
        super::lenses().find(|l| l.key == self.key)
    }
    /// Its nodes the algebra does not have yet.
    pub fn nodes_missing(&self) -> Vec<Node> {
        self.nodes.iter().copied().filter(|n| !n.built()).collect()
    }
    /// Each rule it needs and where it stands.
    pub fn rule_states(&self) -> Vec<(&'static str, RuleState)> {
        self.rules
            .iter()
            .map(|name| {
                let state = match rules().iter().find(|r| r.name == *name) {
                    None => RuleState::Missing,
                    Some(r) => match concept(r.rung) {
                        Some(at) if at.rung() <= self.rung() => RuleState::Here,
                        _ => RuleState::Higher(r.rung),
                    },
                };
                (*name, state)
            })
            .collect()
    }
    /// Its rules not written yet.
    pub fn rules_missing(&self) -> Vec<&'static str> {
        self.rule_states()
            .into_iter()
            .filter(|(_, s)| *s == RuleState::Missing)
            .map(|(n, _)| n)
            .collect()
    }
    /// Every concept it rests on: what it is made of.
    pub fn beneath(&self) -> impl Iterator<Item = &'static str> {
        self.parts.iter().copied()
    }
}

/// The lens that shows concept `key`: its key, title and parts are the concept's, so the
/// spine is their one source. A key not in the spine does not compile (the lens is a `const`,
/// so the search runs, and fails, at compile time).
pub const fn lens_of(key: &'static str, make: fn(u64) -> Box<dyn crate::Model>) -> Lens {
    let mut found: Option<&Concept> = None;
    let mut rest = SPINE;
    while let [c, tail @ ..] = rest {
        if same(c.key.as_bytes(), key.as_bytes()) {
            found = Some(c);
            break;
        }
        rest = tail;
    }
    assert!(found.is_some(), "a lens of a key not in the spine");
    match found {
        Some(c) => Lens {
            built_from: c.parts,
            ..Lens::new(c.key, c.title, crate::Level::Mathematics, "M", make)
        },
        None => Lens::new(key, "", crate::Level::Mathematics, "M", make),
    }
}

/// Two byte strings alike, at compile time.
const fn same(mut a: &[u8], mut b: &[u8]) -> bool {
    while let ([x, xs @ ..], [y, ys @ ..]) = (a, b) {
        if *x != *y {
            return false;
        }
        (a, b) = (xs, ys);
    }
    a.is_empty() && b.is_empty()
}

/// The concept with key `key`.
pub fn concept(key: &str) -> Option<&'static Concept> {
    SPINE.iter().find(|c| c.key == key)
}

/// The spine, as a table a report can print: each concept with its rung, what it is built
/// from, and what of it exists.
pub fn table() -> String {
    use std::fmt::Write;
    let mut s = String::new();
    for b in Branch::ALL {
        let _ = writeln!(s, "\n{}", b.name());
        for c in SPINE.iter().filter(|c| c.branch == b) {
            let lens = if c.lens().is_some() { "lens" } else { "-" };
            let nodes = c.nodes_missing();
            let rules = c.rules_missing();
            let higher: Vec<_> = c
                .rule_states()
                .into_iter()
                .filter_map(|(n, s)| match s {
                    RuleState::Higher(at) => Some(format!("{n} (at {at})")),
                    _ => None,
                })
                .collect();
            let _ = write!(
                s,
                "  {:>2} {:<22} {:<4} made of [{}]",
                c.rung(),
                c.key,
                lens,
                c.parts.join(", "),
            );
            if !nodes.is_empty() {
                let _ = write!(s, "; nodes to build {nodes:?}");
            }
            if !rules.is_empty() {
                let _ = write!(s, "; rules to write {rules:?}");
            }
            if !higher.is_empty() {
                let _ = write!(s, "; rules to move down {higher:?}");
            }
            let _ = writeln!(s);
        }
    }
    s
}

use Branch as B;
use Node::*;
#[rustfmt::skip]
pub static SPINE: &[Concept] = &[
    // number and arithmetic
    c("counting", "Counting: one more", B::Number, &[], &[Const, Iterate], &[]),
    c("addition", "Addition: counting on", B::Number, &["counting"], &[Sum, Iterate], &["a + b = b + a", "(a + b) + c = a + (b + c)", "a + 0 = a"]),
    c("multiplication", "Multiplication: adding again", B::Number, &["addition"], &[Product, Series], &["a·b = b·a", "(a·b)·c = a·(b·c)", "1·a = a", "0·a = 0", "a·(b + c) = a·b + a·c", "a + a = 2·a", "a + n·a = (1 + n)·a"]),
    c("power", "Powers: multiplying again", B::Number, &["multiplication"], &[Pow, Iterate], &["a·a = a²", "a¹ = a", "a⁰ = 1", "aᵐ·aⁿ = aᵐ⁺ⁿ", "a·aⁿ = aⁿ⁺¹", "(a·b)ⁿ = aⁿ·bⁿ", "(aᵐ)ⁿ = aᵐⁿ"]),
    c("negatives", "Negative numbers: below zero", B::Number, &["addition"], &[Neg, Difference], &["a − a = 0", "a − b = a + (−b)", "−(−a) = a"]),
    c("fractions", "Fractions: equal parts", B::Number, &["multiplication"], &[Quotient, Series], &["a/b·c/d = ac/bd", "a/b + c/d = (ad + bc)/bd"]),
    c("division", "Division with remainder", B::Number, &["multiplication", "negatives"], &[Remainder], &[]),
    c("primes", "Primes and factors", B::Number, &["division", "power"], &[Remainder, Iterate], &[]),
    c("common-divisor", "Greatest common divisor", B::Number, &["division", "order"], &[Remainder, Iterate], &[]),
    c("decimals", "Decimals and place value", B::Number, &["fractions", "power"], &[Pow, Quotient], &[]),
    c("ratio", "Ratio and proportion", B::Number, &["fractions"], &[Quotient], &[]),
    c("order", "Order and absolute value", B::Number, &["negatives"], &[Abs, Less], &["|a·b| = |a|·|b|"]),
    c("real-numbers", "Real numbers: the line filled", B::Number, &["decimals", "order"], &[Iterate, Limit], &[]),
    c("roots", "Roots: undoing a power", B::Number, &["power", "real-numbers"], &[Sqrt, Pow], &["√(a²) = a, a > 0", "(√a)² = a", "√a·√a = a"]),
    // algebra
    c("expressions", "Letters for numbers", B::Algebra, &["multiplication", "negatives", "fractions"], &[Param, Sum, Product], &["a·(b + c) = a·b + a·c"]),
    c("linear-equation", "A linear equation: undo each step", B::Algebra, &["fractions", "negatives"], &[Param, Axis, Quotient], &[]),
    c("inequalities", "Inequalities", B::Algebra, &["linear-equation", "order"], &[Less], &[]),
    c("linear-system", "Two equations, two unknowns", B::Algebra, &["expressions", "linear-equation"], &[Quotient], &[]),
    c("polynomials", "Polynomials", B::Algebra, &["expressions", "power"], &[Pow, Series], &["(a + b)² = a² + 2ab + b²"]),
    c("factoring", "Factoring", B::Algebra, &["polynomials", "multiplication"], &[Product], &["a² − b² = (a + b)(a − b)"]),
    c("quadratic", "The quadratic: where a parabola meets zero", B::Algebra, &["linear-equation", "power", "roots"], &[Square, Sqrt], &[]),
    c("rational-expressions", "Rational expressions", B::Algebra, &["fractions", "polynomials"], &[Quotient], &[]),
    c("exponent-laws", "Fractional and negative powers", B::Algebra, &["fractions", "power", "roots"], &[Pow], &["a⁻ⁿ = 1/aⁿ", "(eᵃ)ⁿ = eⁿᵃ"]),
    c("choosing", "Choosing: arrangements and selections", B::Algebra, &["fractions", "multiplication"], &[Choose], &[]),
    c("binomial-theorem", "The binomial theorem", B::Algebra, &["choosing", "polynomials", "power"], &[Choose, Series], &[]),
    c("arithmetic-sequence", "Arithmetic sequences", B::Algebra, &["expressions", "addition"], &[Iterate, Series], &[]),
    c("geometric", "A sequence: times a ratio", B::Algebra, &["expressions", "power"], &[Iterate, Series], &[]),
    c("sums", "Sums and induction", B::Algebra, &["arithmetic-sequence", "power"], &[Series, Index], &[]),
    // functions
    c("function", "A function: input to output", B::Functions, &["expressions"], &[Axis], &[]),
    c("graph", "Graphs on axes", B::Functions, &["function", "negatives", "ratio"], &[Axis], &[]),
    c("line", "Lines: slope and intercept", B::Functions, &["graph", "linear-equation"], &[Axis, Product], &[]),
    c("inverse-function", "Composition and inverse", B::Functions, &["function", "linear-equation"], &[Axis], &[]),
    c("transformations", "Shifting and stretching graphs", B::Functions, &["graph", "negatives", "order", "power"], &[Axis], &[]),
    c("polynomial-function", "Polynomial functions", B::Functions, &["graph", "polynomials"], &[Pow], &[]),
    c("rational-function", "Rational functions", B::Functions, &["polynomial-function", "rational-expressions"], &[Quotient], &[]),
    c("exponential-function", "Exponential functions", B::Functions, &["exponent-laws", "geometric", "graph"], &[Pow, Exp], &["eᵃ·eᵇ = eᵃ⁺ᵇ", "e⁰ = 1"]),
    c("log-function", "Logarithms: undoing a power", B::Functions, &["exponential-function", "inverse-function"], &[Ln], &["ln eᵃ = a", "ln 1 = 0", "e^(ln a) = a, a > 0", "ln(a·b) = ln a + ln b, a, b > 0"]),
    c("log-scale", "Logarithmic scales", B::Functions, &["log-function", "graph", "decimals"], &[Ln], &[]),
    // trigonometry, geometry and complex numbers
    c("pythagoras", "Right triangles: Pythagoras", B::Trigonometry, &["power", "roots"], &[Sqrt, Square], &[]),
    c("circle", "The circle: π, arc and area", B::Trigonometry, &["pythagoras", "power", "real-numbers"], &[Iterate, Sqrt], &[]),
    c("radians", "Angles and radians", B::Trigonometry, &["ratio", "circle"], &[Quotient], &[]),
    c("spread", "Area grows as the square", B::Trigonometry, &["circle", "power", "roots", "order", "cosine-tangent", "sine", "division"], &[Quotient, Square], &[]),
    c("sine", "The sine: a turning vector", B::Trigonometry, &["radians", "function"], &[Sin, Time], &["sin 0 = 0", "sin(−a) = −sin a"]),
    c("cosine-tangent", "Cosine and tangent", B::Trigonometry, &["sine"], &[Sin, Quotient], &["cos 0 = 1", "cos(−a) = cos a"]),
    c("identities", "Trigonometric identities", B::Trigonometry, &["cosine-tangent", "pythagoras", "sine"], &[Sin, Cos], &["sin²a + cos²a = 1", "sin(a + b) = sin a cos b + cos a sin b", "cos(a + b) = cos a cos b − sin a sin b", "sin 2a = 2·sin a·cos a", "cos 2a = cos²a − sin²a"]),
    c("inverse-trig", "Inverse trigonometric functions", B::Trigonometry, &["inverse-function", "cosine-tangent", "pythagoras", "sine"], &[Atan2], &[]),
    c("triangles", "Solving triangles", B::Trigonometry, &["identities", "power", "cosine-tangent", "roots", "inverse-trig", "sine"], &[Cos, Sqrt], &[]),
    c("polar", "Polar coordinates", B::Trigonometry, &["graph", "cosine-tangent", "inverse-trig", "pythagoras", "sine"], &[Atan2, Sqrt], &[]),
    c("superposition", "Superposition: two turning vectors add", B::Trigonometry, &["sine", "identities", "cosine-tangent", "power", "roots"], &[Sum, Sin], &[]),
    c("conics", "Conic sections", B::Trigonometry, &["circle", "pythagoras", "power", "order", "roots", "polynomial-function"], &[Square, Sqrt], &[]),
    c("complex", "Complex numbers", B::Trigonometry, &["polar", "quadratic", "order", "roots"], &[Complex], &[]),
    c("complex-product", "Multiplying complex numbers: turn and stretch", B::Trigonometry, &["complex", "radians", "polar", "power", "roots", "inverse-trig"], &[Complex], &[]),
    c("complex-polar", "Polar form and powers", B::Trigonometry, &["complex-product", "identities", "polar", "power", "sine", "cosine-tangent", "pythagoras"], &[Complex, Atan2], &[]),
    c("roots-of-unity", "Roots of unity", B::Trigonometry, &["roots", "complex-polar", "cosine-tangent", "sine", "sums"], &[Complex, Series], &[]),
    // limits, the derivative and the integral
    c("limit", "A limit: approach and bound", B::Calculus, &["order", "power", "real-numbers", "function"], &[Limit], &[]),
    c("continuity", "Continuity", B::Calculus, &["limit", "order", "power"], &[Limit], &[]),
    c("small-step", "The derivative: a small step", B::Calculus, &["limit", "line", "power"], &[Limit, Time], &["dx/dx = 1", "dc/dx = 0", "d(u + v) = du + dv", "d(c·u) = c·du"]),
    c("derivative-rules", "Product and quotient rules", B::Calculus, &["power", "small-step", "polynomial-function"], &[Product], &["d(u·v) = du·v + u·dv", "d(uⁿ) = n·uⁿ⁻¹·du", "d(u/v) = (du·v − u·dv)/v²"]),
    c("chain-rule", "The chain rule", B::Calculus, &["derivative-rules", "power", "limit", "inverse-function"], &[Product], &[]),
    c("trig-derivatives", "Derivatives of sine and cosine", B::Calculus, &["small-step", "identities", "sine", "cosine-tangent", "limit"], &[Sin, Cos], &["d sin u = cos u·du", "d cos u = −sin u·du"]),
    c("number-e", "The number e", B::Calculus, &["limit", "power", "exponential-function", "geometric"], &[Limit, Exp], &[]),
    c("growth", "Growth: steps become a curve", B::Calculus, &["small-step", "number-e", "geometric"], &[Integral, Exp], &["d eᵘ = eᵘ·du"]),
    c("logarithm", "Time of growth: the logarithm", B::Calculus, &["small-step", "log-function", "growth"], &[Ln, Integral], &["d ln u = du/u"]),
    c("implicit", "Implicit differentiation", B::Calculus, &["chain-rule", "power", "derivative-rules", "limit", "small-step", "cosine-tangent"], &[Product], &[]),
    c("extrema", "Maxima, minima and the second derivative", B::Calculus, &["continuity", "derivative-rules", "power", "small-step"], &[Less], &[]),
    c("mean-value", "The mean value theorem", B::Calculus, &["extrema", "power"], &[Limit], &[]),
    c("linearization", "The tangent line approximates", B::Calculus, &["small-step", "line", "power"], &[Product], &[]),
    c("newton-method", "Newton's method", B::Calculus, &["linearization", "power", "derivative-rules"], &[Iterate, Solve], &[]),
    c("lhopital", "L'Hôpital's rule", B::Calculus, &["chain-rule", "mean-value", "power", "derivative-rules", "limit"], &[Limit], &[]),
    c("accumulation", "The integral: steps added up", B::Calculus, &["small-step", "sine", "limit"], &[Integral, Series], &["∫c dx = c·x", "∫x dx = x²/2"]),
    c("fundamental-theorem", "The fundamental theorem of calculus", B::Calculus, &["limit", "accumulation", "power", "mean-value"], &[Integral, Definite], &[]),
    c("antiderivatives", "Antiderivatives", B::Calculus, &["logarithm", "chain-rule", "fundamental-theorem", "power", "trig-derivatives", "sine", "exponential-function", "accumulation"], &[Definite], &["∫xⁿ dx = xⁿ⁺¹/(n + 1)", "∫sin x dx = −cos x", "∫cos x dx = sin x", "∫eˣ dx = eˣ", "∫e^(c·x) dx = e^(c·x)/c", "∫sin(c·x) dx = −cos(c·x)/c", "∫cos(c·x) dx = sin(c·x)/c", "∫(u + v) dx = ∫u dx + ∫v dx", "∫c·u dx = c·∫u dx"]),
    c("substitution", "Integration by substitution", B::Calculus, &["antiderivatives", "power", "cosine-tangent", "accumulation"], &[Definite], &[]),
    c("by-parts", "Integration by parts", B::Calculus, &["antiderivatives", "sine", "accumulation"], &[Definite], &[]),
    c("partial-fractions", "Partial fractions", B::Calculus, &["antiderivatives", "limit", "rational-function", "accumulation"], &[Definite], &[]),
    c("improper", "Improper integrals", B::Calculus, &["accumulation", "continuity", "fundamental-theorem", "power", "sums", "limit"], &[Definite, Limit], &[]),
    c("numerical-integration", "Trapezoids and Simpson's rule", B::Calculus, &["accumulation", "power", "sums"], &[Series], &[]),
    c("area-volume", "Areas and volumes", B::Calculus, &["accumulation", "circle", "fundamental-theorem", "power", "sums"], &[Definite], &[]),
    // series
    c("sequence-limit", "Limits of sequences", B::Series, &["limit", "order", "geometric"], &[Limit, Iterate], &[]),
    c("geometric-series", "Geometric series", B::Series, &["sequence-limit", "sums", "power"], &[Series, Limit], &[]),
    c("convergence", "Convergence tests", B::Series, &["geometric-series", "improper", "power", "sums"], &[Series, Limit], &[]),
    c("power-series", "Power series", B::Series, &["polynomial-function", "convergence", "power", "sums"], &[Series, Pow], &[]),
    c("taylor", "Taylor series", B::Series, &["derivative-rules", "power-series", "trig-derivatives", "power", "choosing", "sums", "growth"], &[Series], &[]),
    c("remainder", "How good an approximation is", B::Series, &["mean-value", "taylor", "sine", "order", "power", "choosing"], &[Series], &[]),
    c("binomial-series", "The binomial series", B::Series, &["taylor", "binomial-theorem", "power", "sums", "sequence-limit"], &[Series, Choose], &[]),
    c("euler-formula", "Euler's formula", B::Series, &["taylor", "complex-polar", "choosing", "sums"], &[Complex, Exp], &[]),
    // vectors and matrices
    c("vector", "Vectors: arrows with components", B::Linear, &["pythagoras", "cosine-tangent", "sine", "inverse-trig"], &[Vector], &[]),
    c("vector-sum", "Vectors added head to tail", B::Linear, &["vector", "cosine-tangent", "sums"], &[Vector, Series, Item], &[]),
    c("dot-product", "The dot product", B::Linear, &["vector-sum", "vector", "identities"], &[Vector], &[]),
    c("cross-product", "The cross product", B::Linear, &["dot-product", "cosine-tangent", "sine", "roots"], &[Vector], &[]),
    c("lines-planes", "Lines and planes in space", B::Linear, &["line", "dot-product", "cosine-tangent", "sine"], &[Vector], &[]),
    c("matrix", "Matrices: tables that act", B::Linear, &["vector", "vector-sum", "linear-system"], &[Matrix], &[]),
    c("matrix-product", "The matrix product: one map after another", B::Linear, &["matrix", "vector", "inverse-function"], &[Matrix], &[]),
    c("linear-map", "Linear maps: turn, stretch, shear", B::Linear, &["matrix-product", "cosine-tangent", "sine", "vector", "matrix"], &[Matrix], &[]),
    c("elimination", "Gaussian elimination", B::Linear, &["matrix", "linear-equation", "linear-system"], &[Matrix], &[]),
    c("determinant", "The determinant: how area scales", B::Linear, &["linear-map"], &[Matrix], &[]),
    c("inverse-matrix", "The inverse and solving Ax = b", B::Linear, &["determinant", "elimination", "vector", "matrix", "matrix-product"], &[Matrix], &[]),
    c("basis", "Span, independence and basis", B::Linear, &["linear-map", "elimination", "vector"], &[Vector, Matrix], &[]),
    c("eigen", "Eigenvalues and eigenvectors", B::Linear, &["basis", "determinant", "roots", "matrix", "vector", "quadratic"], &[Matrix, Eigen], &[]),
    c("complex-eigen", "Complex eigenvalues: rotation", B::Linear, &["eigen", "determinant", "roots", "pythagoras", "inverse-trig", "cosine-tangent", "sine", "complex-polar"], &[Matrix, Complex], &[]),
    c("diagonalize", "Diagonalizing a matrix", B::Linear, &["eigen", "inverse-matrix", "vector", "matrix", "matrix-product", "power"], &[Matrix, Eigen], &[]),
    c("projection", "Orthogonal bases and projection", B::Linear, &["basis", "dot-product", "vector", "matrix"], &[Vector, Matrix], &[]),
    c("least-squares", "Least squares", B::Linear, &["inverse-matrix", "projection", "sums", "power", "sine", "matrix"], &[Matrix], &[]),
    c("spectral", "Symmetric matrices: the spectral theorem", B::Linear, &["diagonalize", "projection", "pythagoras", "inverse-trig", "vector"], &[Matrix, Eigen], &[]),
    // differential equations
    c("slope-field", "dy/dt = f: slopes everywhere", B::Differential, &["small-step", "sine", "graph"], &[Integral], &[]),
    c("euler-method", "Euler's method", B::Differential, &["small-step", "slope-field", "linearization"], &[Integral], &[]),
    c("runge-kutta", "Better steps: Runge–Kutta", B::Differential, &["small-step", "slope-field", "euler-method", "taylor"], &[Integral], &[]),
    c("separable", "Separable equations", B::Differential, &["small-step", "slope-field", "cosine-tangent", "antiderivatives", "logarithm"], &[Integral], &[]),
    c("first-order-linear", "First-order linear equations", B::Differential, &["small-step", "separable", "cosine-tangent", "growth"], &[Integral, Exp], &[]),
    c("logistic", "The logistic: growth that fills its room", B::Differential, &["small-step", "separable", "growth"], &[Integral], &[]),
    c("oscillator", "The oscillator: a pull back to the middle", B::Differential, &["small-step", "power", "euler-method", "sine", "trig-derivatives"], &[Integral, Cos], &[]),
    c("characteristic", "The characteristic equation", B::Differential, &["small-step", "oscillator", "power", "roots", "order", "euler-formula", "quadratic"], &[Complex, Exp], &[]),
    c("damped-driven", "Damping and driving", B::Differential, &["small-step", "characteristic", "oscillator", "cosine-tangent", "complex-product"], &[Integral, Complex], &[]),
    c("linear-ode-systems", "Systems of linear differential equations", B::Differential, &["small-step", "eigen", "first-order-linear", "matrix"], &[Integral, Matrix], &[]),
    c("phase-plane", "The phase plane and stability", B::Differential, &["small-step", "complex-eigen", "linear-ode-systems", "eigen", "determinant", "cosine-tangent", "sine", "linearization"], &[Integral, Matrix, Eigen], &[]),
    // probability and statistics
    c("coin", "A coin, thrown again and again", B::Probability, &["counting", "fractions"], &[Draw, Less], &[]),
    c("random-walk", "A random walk", B::Probability, &["coin", "negatives", "power", "expectation"], &[Draw, Hold, Gather], &[]),
    c("large-numbers", "Many coins: the share settles", B::Probability, &["coin", "expectation", "limit", "sequence-limit"], &[Draw, Gather], &[]),
    c("expectation", "Expected value and variance", B::Probability, &["coin", "sums", "power"], &[Gather], &[]),
    c("conditional", "Conditional chance and Bayes", B::Probability, &["coin", "fractions"], &[Draw, Less], &[]),
    c("two-state", "Chance hops between two states", B::Probability, &["coin", "exponential", "conditional", "matrix-product", "expectation"], &[Draw, Hold], &[]),
    c("chance-area", "Area by chance: darts at a circle", B::Probability, &["coin", "circle", "power", "large-numbers", "expectation"], &[Draw, Gather], &[]),
    c("binomial", "The binomial: balls through pegs", B::Probability, &["coin", "random-walk", "power", "roots", "choosing", "binomial-theorem"], &[Draw, Gather, Choose], &[]),
    c("density", "Probability density: chance as area", B::Probability, &["coin", "power", "accumulation"], &[Definite], &[]),
    c("exponential", "The exponential: many units ending", B::Probability, &["coin", "growth", "log-function", "expectation", "improper"], &[Draw, Hold], &[]),
    c("poisson", "Poisson: counting steady chance", B::Probability, &["coin", "exponential", "expectation", "power", "taylor"], &[Draw, Hold, Gather], &[]),
    c("gaussian", "The Gaussian: where many walkers get to", B::Probability, &["coin", "random-walk", "power", "expectation", "density", "exponential-function", "roots", "log-function", "cosine-tangent"], &[Draw, Gather], &[]),
    c("covariance", "Covariance and correlation", B::Probability, &["coin", "expectation", "roots"], &[Gather], &[]),
    c("sample-means", "The means of samples gather", B::Probability, &["coin", "sums", "expectation", "large-numbers", "roots", "gaussian"], &[Draw, Gather], &[]),
    c("confidence", "An interval round a sample's mean", B::Probability, &["sample-means", "roots", "order"], &[Gather], &[]),
    c("regression", "The top scorers fall back", B::Probability, &["gaussian", "covariance", "expectation", "roots", "power"], &[Draw, Gather], &[]),
    c("hypothesis-test", "Testing a hypothesis", B::Probability, &["coin", "sums", "roots", "confidence"], &[Gather], &[]),
    c("entropy", "Entropy: how spread chance is", B::Probability, &["coin", "power", "sums", "log-function", "expectation"], &[Gather, Ln], &[]),
    c("mass-action", "Chance meetings and their rate equations", B::Probability, &["small-step", "euler-method", "first-order-linear", "coin"], &[Integral], &[]),
    // statistics and research methods (no lens yet: each concept's parts are what its lens will run)
    c("descriptive-statistics", "Describing data: centre and spread", B::Statistics, &["gaussian", "expectation", "power", "roots", "order"], &[Gather, Abs, Sqrt], &[]),
    c("standard-error", "The standard error of a mean", B::Statistics, &["sample-means", "descriptive-statistics", "roots", "power", "expectation"], &[Gather, Sqrt], &[]),
    c("p-value", "A p-value: how surprising the data are", B::Statistics, &["hypothesis-test", "density", "accumulation", "gaussian", "order", "roots", "expectation"], &[Definite, Gather], &[]),
    c("t-test", "Student's t-test", B::Statistics, &["standard-error", "p-value", "sample-means", "descriptive-statistics", "gaussian", "sums", "power", "order", "accumulation", "expectation"], &[Gather, Quotient], &[]),
    c("chi-square", "Chi-square: observed against expected counts", B::Statistics, &["binomial", "power", "sums", "p-value", "coin", "exponential-function", "expectation"], &[Series, Square], &[]),
    c("errors-power", "Type I and II errors, and power", B::Statistics, &["hypothesis-test", "p-value", "gaussian", "roots", "order", "expectation"], &[Definite, Draw], &[]),
    c("regression-line", "The regression line", B::Statistics, &["least-squares", "covariance", "line", "coin", "expectation"], &[Gather, Quotient], &[]),
    c("diagnostic-tests", "Sensitivity, specificity and predictive value", B::Statistics, &["coin", "conditional", "ratio"], &[Draw, Quotient], &[]),
    c("odds-risk", "Odds ratio and relative risk", B::Statistics, &["coin", "conditional", "ratio", "log-function"], &[Quotient, Ln], &[]),
    c("confounding", "Confounding: a third thing behind both", B::Statistics, &["conditional", "covariance", "regression-line", "coin"], &[Draw, Gather], &[]),
    c("selection-bias", "Bias: samples that lean", B::Statistics, &["sample-means", "coin", "sums", "expectation"], &[Draw, Gather], &[]),
    c("markov-chain", "Markov chains: chance moving between states", B::Statistics, &["two-state", "matrix-product", "large-numbers", "random-walk", "coin", "expectation"], &[Draw, Hold, Matrix], &[]),
    c("stationary", "Where a Markov chain settles", B::Statistics, &["markov-chain", "eigen", "two-state", "random-walk", "large-numbers", "coin", "expectation"], &[Matrix, Eigen], &[]),
    // graphs and networks (no lens yet)
    c("network", "Graphs and networks: vertices and edges", B::Networks, &["counting", "matrix"], &[Matrix], &[]),
    c("network-paths", "Walks on a network: powers of its matrix", B::Networks, &["network", "matrix-product"], &[Matrix], &[]),
    c("shortest-path", "Shortest paths", B::Networks, &["network", "order"], &[Less, Iterate], &[]),
    c("network-walk", "A random walk on a network", B::Networks, &["network", "markov-chain", "expectation", "coin"], &[Draw, Hold], &[]),
    // vector calculus
    c("partial-derivative", "Partial derivatives", B::VectorCalculus, &["vector", "chain-rule", "sine", "cosine-tangent"], &[Partial], &[]),
    c("gradient", "The gradient", B::VectorCalculus, &["partial-derivative", "dot-product", "vector", "power", "exponential-function", "pythagoras"], &[Partial, Vector], &[]),
    c("multiple-integral", "Double and triple integrals", B::VectorCalculus, &["fundamental-theorem", "accumulation", "area-volume", "sine"], &[Definite], &[]),
    c("change-coordinates", "Polar, cylindrical and spherical integrals", B::VectorCalculus, &["determinant", "multiple-integral", "polar", "partial-derivative", "accumulation", "power", "roots", "exponential-function"], &[Definite, Matrix], &[]),
    c("line-integral", "Line integrals", B::VectorCalculus, &["accumulation", "gradient", "vector", "partial-derivative", "dot-product"], &[Definite, Vector], &[]),
    c("divergence", "Divergence", B::VectorCalculus, &["partial-derivative", "accumulation", "vector", "sine"], &[Partial, Vector], &[]),
    c("curl", "Curl", B::VectorCalculus, &["small-step", "cross-product", "accumulation", "partial-derivative", "sine"], &[Partial, Vector], &[]),
    c("flux", "Surface integrals and flux", B::VectorCalculus, &["cross-product", "multiple-integral", "partial-derivative", "dot-product", "accumulation", "roots", "sine", "cosine-tangent"], &[Definite, Vector], &[]),
    c("divergence-theorem", "The divergence theorem", B::VectorCalculus, &["divergence", "flux", "accumulation", "sine"], &[Definite, Partial], &[]),
    c("stokes", "Stokes' theorem", B::VectorCalculus, &["curl", "flux", "line-integral", "accumulation", "sine"], &[Definite, Partial], &[]),
    c("laplacian", "The Laplacian", B::VectorCalculus, &["divergence", "gradient", "partial-derivative", "vector", "accumulation", "sine", "power"], &[Partial], &[]),
    c("potential", "Conservative fields and potentials", B::VectorCalculus, &["curl", "gradient", "line-integral", "partial-derivative", "accumulation", "sine", "cosine-tangent"], &[Partial, Definite], &[]),
    // Fourier and partial differential equations
    c("fourier", "Fourier: turning vectors make a square", B::Fourier, &["sums", "sine", "cosine-tangent", "superposition", "antiderivatives", "trig-derivatives"], &[Series, Sin], &[]),
    c("orthogonal-functions", "Functions as vectors", B::Fourier, &["accumulation", "fourier", "projection", "sine"], &[Definite, Series], &[]),
    c("fourier-transform", "The Fourier transform", B::Fourier, &["improper", "euler-formula", "orthogonal-functions"], &[Definite, Complex], &[]),
    c("discrete-fourier", "The discrete Fourier transform", B::Fourier, &["matrix", "fourier-transform", "roots-of-unity", "sine", "cosine-tangent", "sums"], &[Transform, Complex], &[]),
    c("wave-equation", "The wave equation: pieces pulled by neighbours", B::Fourier, &["small-step", "oscillator", "partial-derivative", "laplacian", "power", "exponential-function"], &[Lattice, Integral], &[]),
    c("heat-equation", "The heat equation", B::Fourier, &["small-step", "laplacian", "first-order-linear", "fourier", "sums", "sine", "cosine-tangent"], &[Lattice, Integral], &[]),
    c("diffusion-equation", "The diffusion equation: walkers spread as heat does", B::Fourier, &["coin", "gaussian", "heat-equation", "division", "expectation"], &[Lattice, Draw], &[]),
    c("separation", "Separation of variables", B::Fourier, &["characteristic", "fourier", "heat-equation", "wave-equation", "sums", "sine", "cosine-tangent", "exponential-function", "power"], &[Series, Lattice], &[]),
    c("laplace-equation", "Laplace's equation", B::Fourier, &["small-step", "laplacian", "separation", "sine"], &[Grid], &[]),
    c("legendre", "Legendre polynomials", B::Fourier, &["polynomial-function", "orthogonal-functions", "laplacian", "choosing"], &[Pow, Series], &[]),
    c("spherical-harmonics", "Spherical harmonics", B::Fourier, &["change-coordinates", "laplacian", "legendre", "polynomial-function", "choosing", "power", "sums", "cosine-tangent"], &[Pow, Sin, Cos], &[]),
    c("laguerre", "Laguerre polynomials", B::Fourier, &["orthogonal-functions", "growth", "power", "choosing", "sums"], &[Pow, Exp], &[]),
];

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::{HashMap, HashSet};

    #[test]
    fn every_concept_is_built_only_from_concepts_beneath_it() {
        let mut keys = HashSet::new();
        for c in SPINE {
            assert!(keys.insert(c.key), "{} twice", c.key);
        }
        for c in SPINE {
            for k in c.beneath() {
                let Some(f) = concept(k) else {
                    panic!("{} is built from {k}, which is not in the spine", c.key);
                };
                assert!(
                    f.branch <= c.branch,
                    "{} ({:?}) is built from {k} of a later branch ({:?})",
                    c.key,
                    c.branch,
                    f.branch
                );
            }
        }
    }

    #[test]
    fn the_spine_has_no_cycle() {
        // Depth first, by colour: a concept met again while still open closes a cycle.
        fn visit<'a>(k: &'a str, open: &mut HashMap<&'a str, bool>, path: &mut Vec<&'a str>) {
            match open.get(k) {
                Some(true) => panic!("a cycle: {} → {k}", path.join(" → ")),
                Some(false) => return,
                None => {}
            }
            open.insert(k, true);
            path.push(k);
            for f in concept(k).into_iter().flat_map(Concept::beneath) {
                visit(f, open, path);
            }
            path.pop();
            open.insert(k, false);
        }
        let mut open = HashMap::new();
        for c in SPINE {
            visit(c.key, &mut open, &mut Vec::new());
        }
        assert_eq!(open.len(), SPINE.len());
    }

    #[test]
    fn a_concept_is_made_of_what_its_lens_holds() {
        let mut wrong = Vec::new();
        for l in super::super::lenses() {
            let Some(c) = concept(l.key) else { continue };
            let (mut parts, mut held) = (c.parts.to_vec(), l.built_from.to_vec());
            parts.sort_unstable();
            held.sort_unstable();
            if parts != held {
                wrong.push(format!("{}: made of {parts:?}, holds {held:?}", c.key));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn every_lens_of_mathematics_is_made_by_its_concept() {
        for l in super::super::lenses() {
            let c = concept(l.key).unwrap_or_else(|| panic!("{} is not in the spine", l.key));
            assert_eq!(
                (l.title, l.built_from),
                (c.title, c.parts),
                "{}: not lens_of",
                l.key
            );
        }
    }

    #[test]
    fn each_branch_folder_holds_only_its_own_concepts() {
        assert_eq!(super::super::LENSES.len(), Branch::ALL.len());
        for (list, b) in super::super::LENSES.iter().zip(Branch::ALL) {
            for l in *list {
                let at = concept(l.key).map(|c| c.branch);
                assert_eq!(at, Some(b), "{} is listed in math/{}", l.key, b.dir());
            }
        }
    }

    #[test]
    fn every_rule_lives_at_a_placed_lens_and_some_concept_needs_it() {
        for r in rules() {
            let at = concept(r.rung)
                .unwrap_or_else(|| panic!("{}: its rung {} is not in the spine", r.name, r.rung));
            assert!(
                at.lens().is_some(),
                "{}: its rung {} has no lens",
                r.name,
                r.rung
            );
            assert!(
                SPINE.iter().any(|c| c.rules.contains(&r.name)),
                "{}: no concept of the spine needs it",
                r.name
            );
        }
    }

    #[test]
    fn every_node_marked_built_is_made_by_the_algebra() {
        use crate::algebra::{self as al, Build, Form, Stat, Toward};
        use crate::units::Pure;
        let all: HashSet<Node> = Node::ALL.into_iter().collect();
        assert_eq!(all.len(), Node::ALL.len());
        for n in Node::ALL.into_iter().filter(|n| n.built()) {
            let mut f = Form::new();
            let x = f.axis(0);
            let made = match n {
                Const => f.c(1.),
                Param => f.op(al::Op::Param(0), &[]),
                Time => f.t(),
                Axis => f.axis(1),
                Sum => f.sum(&[x, x]),
                Product => f.product(&[x, x]),
                Difference => f.difference(x, x),
                Quotient => f.quotient(x, x),
                Neg => f.neg(x),
                Square => f.square(x),
                Sqrt => f.sqrt(x),
                Sin => f.sin(x),
                Cos => f.cos(x),
                Exp => f.exp(x),
                Ln => f.ln(x),
                Pow => f.pow(x, x),
                Abs => f.abs(x),
                Atan2 => f.atan2(x, x),
                Integral => f.integral(None),
                Index => f.index(),
                Series => f.series(x, x),
                Iterate => {
                    let p = f.prev("x(n)");
                    f.iterate(x, p, x)
                }
                Item => f.item(0, 1, "x(k)"),
                Lattice => {
                    f.lattice(4);
                    f.site()
                }
                Draw => f.draw(None, "U"),
                Less => f.less(x, x),
                Hold => f.hold(None, "h"),
                Gather => f.gather(Stat::Mean, x, "mean"),
                Complex | Vector | Matrix | Eigen => {
                    let b = Build::<Pure>::new();
                    let one = b.number(1.);
                    let z = al::Complex::new(one, one);
                    let v = al::Vector::new(&b, [one, one]);
                    let m = al::Matrix::new(&b, [[one, one], [one, one]]);
                    let _ = (z * z, m.apply(v), m.eigenvalues(&b));
                    b.finish().nodes.len()
                }
                Limit => usize::from(
                    al::Limit::of(|x: f64| x, Toward::At(0.), 1., 40)
                        .value()
                        .is_some(),
                ),
                Remainder => {
                    let w = f.floor(x);
                    f.sum(&[w, x]);
                    f.remainder(x, x)
                }
                Choose => {
                    let n = f.factorial(x);
                    f.choose(n, x)
                }
                Definite => {
                    let one = f.c(1.);
                    f.definite(x, 0, x, one)
                }
                Solve => {
                    let one = f.c(1.);
                    let sq = f.square(x);
                    let g = f.difference(sq, one);
                    f.newton(g, 0, one, None);
                    f.bisect(g, 0, x, one, None)
                }
                Partial => {
                    let y = f.axis(1);
                    let xy = f.product(&[x, y]);
                    f.partial(xy, 0)
                }
                Grid => {
                    f.grid(3, 2);
                    let u = f.integral(None);
                    let n = f.beside(u, 1, -1, "u(i + 1, j − 1)");
                    f.feed(u, n);
                    f.place(1)
                }
                Transform => {
                    let n = f.c(8.);
                    let m = f.c(2.);
                    f.transform(x, n, m)[2]
                }
            };
            assert!(
                made > 0 || matches!(n, Const | Param | Time | Axis),
                "{n:?}"
            );
        }
    }

    #[test]
    fn the_table_prints_every_concept() {
        let t = table();
        for c in SPINE {
            assert!(t.contains(c.key), "{}", c.key);
        }
    }
}
