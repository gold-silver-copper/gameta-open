//! The algebra: one expression type that formula lenses are made of.
//!
//! A [`Form`] is an arena of [`Node`]s, each an elementary formula ([`Op`]) of the nodes before
//! it. An [`Op::Integral`] is the one node that holds state: its value is a quantity moved on
//! by its first argument as the rate, so it may be fed by a node made after it, which is how
//! a feedback loop closes (the spring's x feeds Hooke's −k·x, which feeds back into x).
//!
//! The same form is evaluated on the CPU (with its gradient in space, forward mode), compiled
//! to WGSL for the three-dimensional picture, printed as the formula the code evaluates, and
//! drawn node by node, each op with its own glyph. A node marked as a part can be taken away:
//! its weight goes from 1 to 0 and it becomes its neutral value (0 for a term of a sum, 1 for
//! a factor of a product; an integral holds still). The lens made of the form gets one switch
//! per part, so taking a part away is a real change to the physics, judged by the link gate.

pub mod board;
pub mod derived;
pub mod ensemble;
pub mod glyph;
pub mod limit;
mod model;
pub mod offer;
mod run;
mod typed;
mod values;

pub use limit::{Limit, Toward, Verdict};
pub use model::*;
pub use run::*;
pub use typed::*;
pub use values::*;

use crate::units::Measure;

use std::fmt::Write;

/// How a [`Op::Solve`] steps toward a root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Newton,
    Bisection,
}

/// What a [`Op::Pack`] holds as one object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pack {
    /// A complex number: its arguments re and im.
    Complex,
    /// A vector: its arguments the components.
    Vector,
    /// A matrix of this many rows: its arguments the entries, row by row.
    Matrix(usize),
}

/// One elementary formula.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// A fixed number.
    Const(f64),
    /// The lens's parameter at this index.
    Param(usize),
    /// The time, s.
    Time,
    /// A coordinate of the point a field is evaluated at: 0 x, 1 y, 2 z.
    Axis(usize),
    /// The sum of the arguments.
    Sum,
    /// The product of the arguments.
    Product,
    /// The first argument less the second.
    Difference,
    /// The first argument over the second.
    Quotient,
    /// The negative of the argument.
    Neg,
    Sin,
    Cos,
    Exp,
    Ln,
    Sqrt,
    /// The argument squared.
    Square,
    /// The first argument to the power of the second.
    Pow,
    /// The size of the argument, never negative.
    Abs,
    /// The angle from the x axis to the point (x, y), its arguments y and x: atan2(y, x).
    Atan2,
    /// The whole part of the argument, ⌊a⌋: the greatest whole number not above it.
    Floor,
    /// What is left of the first argument after taking away the second a whole number of
    /// times, a − b·⌊a/b⌋ (the sign of b; a itself when b is 0).
    Remainder,
    /// The first argument r choose the second k (rounded, from 0): r(r−1)…(r−k+1)/k!, for any
    /// r (the binomial series' coefficients too).
    Choose,
    /// n! for n rounded, from 0: 1·2·…·n.
    Factorial,
    /// ∫ (first argument) d(axis k) from the second argument to the third: the first argument
    /// and what it is made of evaluated again with the coordinate k at each point of a fixed
    /// rule ([`DEFINITE_PANELS`] pieces, three Gauss points in each), the same on the GPU.
    Definite(usize),
    /// Its arguments as one object (a complex number, a vector, a matrix), shown on one card;
    /// its value their size together, √(Σ aᵢ²): |z|, |v|, a matrix's Frobenius norm.
    Pack(Pack),
    /// The limit of the first argument as the coordinate k comes toward the second argument
    /// from both sides (with `far`, as it grows without bound instead, from the second), from
    /// the third argument away (1 without one), measured by [`Limit::of`] in [`LIMIT_STEPS`]
    /// halvings (doublings); NaN when there is none. Not compiled to WGSL (0).
    Limit(usize, bool),
    /// A root of the first argument g in the coordinate k, by steps: Newton's (x ← x − g/g′,
    /// from the second argument) or bisection (the third argument the other end of a bracket:
    /// halved toward the side where g changes sign). The last argument, when there is one
    /// beyond these, is how many steps ([`SOLVE_STEPS`] without one); it stops early when g
    /// is 0 (or, for Newton's, has no slope). The same steps on the GPU.
    Solve(usize, Method),
    /// ∂(second argument)/∂(coordinate k): its value the first argument, the derivative built
    /// as nodes by [`Form::partial`] (so it has a gradient of its own: a second derivative).
    Partial(usize),
    /// ∫ (first argument) dt, from the second argument's value at the start (0 without one).
    Integral,
    /// The number k of the term a [`Op::Series`] is adding (1 outside one: its first term).
    Index,
    /// Σ_{k=1}^{n} (second argument), n the first argument rounded: a sum whose count is a
    /// number of the form. The second argument and what it is made of are evaluated once
    /// per term with [`Op::Index`] reading k. Not compiled to WGSL: a shader reads its first term.
    Series,
    /// The term xₙ a step reads, in an [`Op::Iterate`] (its start outside one).
    Prev,
    /// x_{n+1} = (second argument)(xₙ), from x₀ the third argument, n the first argument
    /// rounded: a discrete step, taken n times. Its value is xₙ; the nodes its step is made of
    /// read [`Op::Prev`] as x_{n−1}, so their values show the last step taken. Not compiled
    /// to WGSL: a shader reads its start.
    Iterate,
    /// The number j of the piece of a lattice being evaluated, from 1 (1 in a form of one
    /// piece). The pieces 0 and n + 1 beyond the ends hold still at 0.
    Site,
    /// The argument, an integral, as it is in the piece this many places along its row and
    /// this many rows on, in a grid (0 past the edges): how a piece of a lattice or a grid
    /// reads its neighbours. Not compiled to WGSL (0).
    Neighbour(i32, i32),
    /// The column (0) or row (1) of the piece of a grid being evaluated, from 1 (in a lattice
    /// the column is its number j, the row 1).
    Place(usize),
    /// The k-th of a list of given numbers: the parameter at first + stride·(k − 1), k the
    /// term a [`Op::Series`] is adding. Not compiled to WGSL (0).
    Item(usize, usize),
    /// A draw, uniform in 0..1: the dice of the member numbered by the argument (from 1; the
    /// member evaluated without one), read afresh at every tick, for every node and term, and
    /// the same again for the same seed. Every chance a form has is made of these.
    Draw,
    /// 1 when the first argument is less than the second, else 0.
    Less,
    /// A member's value moved on once a tick: it becomes the first argument (read as it was
    /// before the tick, in every member at once), from the second argument at the start. Like
    /// an [`Op::Integral`] it may read a node made after it.
    Hold,
    /// A statistic of the argument over every member of an ensemble.
    Gather(Stat),
    /// The number (from 1) of the member this one meets this tick: the members are paired
    /// afresh at every tick, by chance (one left over meets itself).
    Partner,
    /// The first argument, a held node, as it is in the member numbered by the second.
    Other,
}

/// What [`Op::Gather`] reads off the members.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stat {
    Sum,
    Mean,
    /// The standard deviation of the members' values about their mean.
    Spread,
}

impl Stat {
    /// The statistic of `xs`.
    pub fn of(self, xs: &[f64]) -> f64 {
        let n = xs.len().max(1) as f64;
        let sum: f64 = xs.iter().sum();
        match self {
            Stat::Sum => sum,
            Stat::Mean => sum / n,
            Stat::Spread => {
                let m = sum / n;
                (xs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt()
            }
        }
    }
    fn word(self) -> &'static str {
        match self {
            Stat::Sum => "sum",
            Stat::Mean => "mean",
            Stat::Spread => "spread",
        }
    }
}

/// What an ensemble's evaluation reads beyond one member: the seed and tick its draws are
/// keyed by, the gathered values, and who meets whom this tick.
#[derive(Clone, Copy, Debug)]
pub struct Chance<'a> {
    pub seed: u64,
    pub tick: u64,
    /// Each [`Op::Gather`] node's value, by node (missing reads 0).
    pub gathered: &'a [f64],
    /// Each member's partner this tick, from 0 (missing: itself).
    pub partner: &'a [usize],
}

impl Chance<'_> {
    /// No ensemble: seed 0, tick 0, nothing gathered, nobody met.
    pub const NONE: Chance<'static> = Chance {
        seed: 0,
        tick: 0,
        gathered: &[],
        partner: &[],
    };
}

/// SplitMix64's finaliser: a well-mixed 64-bit number from any other.
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The uniform draw in 0..1 of `seed`'s dice for member `who`, at `tick`, of node `node`,
/// term `k`: a pure function, so a run is the same for the same seed whatever order its
/// members are evaluated in.
pub fn uniform(seed: u64, who: u64, tick: u64, node: usize, k: u64) -> f64 {
    let h = [who, tick, node as u64, k]
        .iter()
        .fold(mix(seed), |h, &x| mix(h ^ mix(x)));
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// What a term of a series or a step of an iteration reads: k, and the term before.
#[derive(Clone, Copy, Debug)]
struct Bound {
    k: f64,
    prev: (f64, [f64; 3]),
}

impl Bound {
    const OUT: Self = Self {
        k: 1.,
        prev: (f64::NAN, [0.; 3]),
    };
}

impl Op {
    /// The op's sign, a few letters.
    pub fn sign(self) -> &'static str {
        match self {
            Op::Const(_) => "number",
            Op::Param(_) => "given",
            Op::Time => "t",
            Op::Axis(0) => "x",
            Op::Axis(1) => "y",
            Op::Axis(_) => "z",
            Op::Sum => "+",
            Op::Product => "·",
            Op::Difference => "−",
            Op::Quotient => "/",
            Op::Neg => "−( )",
            Op::Sin => "sin",
            Op::Cos => "cos",
            Op::Exp => "exp",
            Op::Ln => "ln",
            Op::Sqrt => "√",
            Op::Square => "( )²",
            Op::Pow => "aᵇ",
            Op::Abs => "|a|",
            Op::Atan2 => "angle",
            Op::Floor => "⌊a⌋",
            Op::Remainder => "mod",
            Op::Choose => "choose",
            Op::Factorial => "n!",
            Op::Definite(_) => "∫ₐᵇ",
            Op::Pack(Pack::Complex) => "a+bi",
            Op::Pack(Pack::Vector) => "( )",
            Op::Pack(Pack::Matrix(_)) => "[ ]",
            Op::Limit(..) => "lim",
            Op::Solve(..) => "root",
            Op::Partial(_) => "∂",
            Op::Integral => "∫ dt",
            Op::Index => "k",
            Op::Series => "Σ",
            Op::Prev => "x(n)",
            Op::Iterate => "x(n+1) = f(x(n))",
            Op::Site => "j",
            Op::Neighbour(..) => "u(j±1)",
            Op::Place(0) => "i",
            Op::Place(_) => "j",
            Op::Item(..) => "x(k)",
            Op::Draw => "U",
            Op::Less => "[a < b]",
            Op::Hold => "next x",
            Op::Gather(Stat::Sum) => "sum",
            Op::Gather(Stat::Mean) => "mean",
            Op::Gather(Stat::Spread) => "spread",
            Op::Partner => "partner",
            Op::Other => "x(i)",
        }
    }
    /// The formula lens of the mathematics ring this op is the kernel of, if one is.
    pub fn lens(self) -> Option<&'static str> {
        match self {
            Op::Sin | Op::Cos => Some("sine"),
            Op::Exp => Some("growth"),
            Op::Ln => Some("logarithm"),
            Op::Sum => Some("addition"),
            Op::Product => Some("multiplication"),
            Op::Quotient => Some("fractions"),
            Op::Neg | Op::Difference => Some("negatives"),
            Op::Square | Op::Pow => Some("power"),
            Op::Integral => Some("accumulation"),
            _ => None,
        }
    }
}

/// A node that can be taken away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub name: &'static str,
    /// What it is when taken away: 0 for a term, 1 for a factor.
    pub neutral: f64,
    /// The lens this part is, when it is the whole of another lens's formula.
    pub lens: Option<&'static str>,
    /// The part whose switch this node follows ([`Form::join`]): one part made of several
    /// nodes (H's curl turning both of E's components), taken away together.
    pub with: Option<usize>,
    /// Where in the source the mark was made (its file, line and column). A part that is a
    /// lens is that lens's own law running only when marked at the one place that lens offers
    /// itself ([`crate::Lens::offer`]): its law's entry point, never arithmetic typed again.
    pub at: &'static std::panic::Location<'static>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub op: Op,
    pub args: Vec<usize>,
    /// The quantity it gives, as a symbol (`x`, `F`, `E₁`); empty for plumbing.
    pub name: &'static str,
    /// The unit it is read in, as the types that built it left it (a pure number unless built
    /// with [`Build`]).
    pub unit: Measure,
    pub part: Option<Part>,
    /// A number that only changes the size a quantity is written in (kilo-ohms to ohms), not
    /// the quantity: never printed in a formula.
    pub conversion: bool,
    /// Where in the source the node was made: the call into the builder that made it.
    pub made: Made,
    /// How it is written where its own steps are not shown: a part's law in its own terms
    /// (power's x multiplied again n times written xⁿ, the root closed in on written √a),
    /// as an operation on nodes of the form ([`Form::write_as`]).
    pub written: Option<(Op, Vec<usize>)>,
}

/// Where a node was made in the source. Two forms of the same nodes are the same form
/// wherever they were made, so it never makes two nodes unequal.
#[derive(Clone, Copy, Debug)]
pub struct Made(pub &'static std::panic::Location<'static>);

impl PartialEq for Made {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// An expression: nodes in an arena; `root` is the quantity the picture is of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Form {
    pub nodes: Vec<Node>,
    pub root: usize,
    /// How many copies of the form a lattice runs side by side, each with its own integrals
    /// (0 or 1: one).
    pub copies: usize,
    /// How many pieces a row of a grid has (0: a lattice, one row).
    pub wide: usize,
    /// The time between an ensemble's ticks, s (none: it has none).
    pub every: Option<crate::Step>,
    /// Nodes without a card of their own, though named or held: a quantity the board leaves
    /// to the one card that stands for it and its like (vy and vz beside vx), and what the
    /// cards read from it is not wired.
    pub quiet: Vec<usize>,
    /// The unit the form's time is measured in (a pure number unless built with [`Build`]).
    pub time: Measure,
    /// The entries being built, outermost first: each a lower lens's key and the first node
    /// made inside it ([`Build::entry`]). Empty once the form is built.
    pub entering: Vec<(&'static str, usize)>,
    /// Which running form this is: each [`Run`] gives its form one of its own, so the gate
    /// asks a node wrong in the very form a lens runs, never in another instance of it.
    pub instance: Instance,
}

/// A running form's identity ([`Form::instance`]): 0 for a form not running; not part of what
/// a form is (two forms of the same nodes are equal whatever their instances).
#[derive(Clone, Copy, Debug, Default)]
pub struct Instance(pub u64);

impl PartialEq for Instance {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Instance {
    /// One never given before.
    pub fn fresh() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// Where, when and with what a form is evaluated.
#[derive(Clone, Copy, Debug)]
pub struct At<'a> {
    pub t: f64,
    pub here: [f64; 3],
    pub params: &'a [f64],
    /// Each integral's value, by piece and node: piece s's node i at s·(nodes) + i (others
    /// unread).
    pub state: &'a [f64],
    /// The piece of a lattice evaluated, from 0.
    pub site: usize,
    /// Each node's weight, 1 when present (missing reads 1).
    pub weight: &'a [f64],
    /// The draws' seed and tick, the gathered values and the pairs of an ensemble.
    pub chance: Chance<'a>,
}

/// `x`, or `x` times [`crate::law::WRONG_BY`] while the gate asks the law of the lens part `p`
/// (node `i` of the form running as `instance`) wrong; a right answer of 0, which no factor
/// moves, is wrong as `WRONG_BY − 1` (a remainder 0 then leaves something, a sine 0 at a whole
/// turn is not 0): exactly 0, or for a pure number (`pure`) 0 to rounding, under 1e-12.
fn wronged(p: Part, instance: Instance, i: usize, x: f64, pure: bool) -> f64 {
    match p.lens {
        Some(k) if crate::law::is_wrong_node(k, instance.0, i, p.with, p.at) => {
            if x == 0. || (pure && x.abs() < 1e-12) {
                crate::law::WRONG_BY - 1.
            } else {
                x * crate::law::WRONG_BY
            }
        }
        _ => x,
    }
}

/// a − b·⌊a/b⌋: what is left of `a` after taking away `b` a whole number of times; `a` when `b`
/// is 0.
fn remainder(a: f64, b: f64) -> f64 {
    if b == 0. { a } else { a - b * (a / b).floor() }
}

/// `r` choose `k` (`k` rounded, from 0) and its slope in `r`, factor by factor.
fn choose(r: f64, k: f64) -> (f64, f64) {
    let k = k.round().clamp(0., 1000.) as u32;
    (0..k).fold((1., 0.), |(c, d), j| {
        let (j, f) = (f64::from(j), f64::from(j + 1));
        (c * (r - j) / f, (d * (r - j) + c) / f)
    })
}

/// How many steps a root takes without a count of its own.
pub const SOLVE_STEPS: usize = 40;

/// How many times a limit's approach halves its distance (doubles x).
pub const LIMIT_STEPS: usize = 40;

/// How many pieces a definite integral's range is cut into, three Gauss points in each: exact
/// for a polynomial of degree 5 on each piece, and the same rule on the GPU.
pub const DEFINITE_PANELS: usize = 32;

/// The three Gauss–Legendre points of a piece, on −1..1, and their weights.
const GAUSS: [(f64, f64); 3] = [
    (-0.774_596_669_241_483_4, 5. / 9.),
    (0., 8. / 9.),
    (0.774_596_669_241_483_4, 5. / 9.),
];

/// ∫ `f` from `lo` to `hi` by the fixed rule (negative when `hi` < `lo`; NaN for a bound that
/// is not finite): Σ wᵢ·f(xᵢ), `f` told each point xᵢ and its weight wᵢ.
fn definite(lo: f64, hi: f64, mut f: impl FnMut(f64, f64) -> f64) -> f64 {
    if !(lo.is_finite() && hi.is_finite()) {
        return f64::NAN;
    }
    let h = (hi - lo) / DEFINITE_PANELS as f64;
    (0..DEFINITE_PANELS)
        .flat_map(|j| GAUSS.map(|(u, w)| (lo + h * (j as f64 + 0.5 + 0.5 * u), w * 0.5 * h)))
        .map(|(x, w)| w * f(x, w))
        .sum()
}

/// `n`! for `n` rounded, from 0 (past 170 it overflows to infinity, as f64 does).
fn factorial(n: f64) -> f64 {
    let n = n.round().clamp(0., 171.) as u32;
    (2..=n).map(f64::from).product()
}

fn get(v: &[f64], i: usize) -> f64 {
    v.get(i).copied().unwrap_or(0.)
}

/// The k-th given number of a list at `first`, every `stride`.
fn item(params: &[f64], first: usize, stride: usize, k: f64) -> f64 {
    let k = if k.is_finite() {
        k.round().max(1.) as usize
    } else {
        1
    };
    get(params, first + stride * (k - 1))
}

thread_local! {
    /// The nodes this thread has worked out ([`nodes_worked`]).
    static WORKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The nodes of any form this thread has worked out so far: what a frame costs, counted, so
/// a test of its cost is of its work, never of a clock.
pub fn nodes_worked() -> u64 {
    WORKED.with(std::cell::Cell::get)
}

impl Form {
    /// An empty form.
    pub fn new() -> Self {
        Self::default()
    }
    /// A node fed by `args`; its index.
    #[track_caller]
    pub fn op(&mut self, op: Op, args: &[usize]) -> usize {
        self.nodes.push(Node {
            op,
            args: args.to_vec(),
            name: "",
            unit: Measure::PURE,
            part: None,
            conversion: false,
            made: Made(std::panic::Location::caller()),
            written: None,
        });
        self.root = self.nodes.len() - 1;
        self.root
    }
    #[track_caller]
    pub fn c(&mut self, v: f64) -> usize {
        self.op(Op::Const(v), &[])
    }
    /// The lens's parameter at `i`, a pure number (a unit comes only with [`Build`]).
    /// Untyped: [`Build::slider`] is the typed way.
    #[deprecated(
        note = "untyped: only for chemistry and above until they are rebuilt (forbidden in mathematics and physics); use Build::slider"
    )]
    #[track_caller]
    pub fn param(&mut self, i: usize, name: &'static str) -> usize {
        let n = self.op(Op::Param(i), &[]);
        self.name(n, name)
    }
    #[track_caller]
    pub fn constant(&mut self, v: f64, name: &'static str) -> usize {
        let n = self.c(v);
        self.name(n, name)
    }
    #[track_caller]
    pub fn t(&mut self) -> usize {
        let n = self.op(Op::Time, &[]);
        if let Some(node) = self.nodes.get_mut(n) {
            node.unit = self.time;
        }
        self.name(n, "t")
    }
    #[track_caller]
    pub fn axis(&mut self, a: usize) -> usize {
        self.op(Op::Axis(a.min(2)), &[])
    }
    #[track_caller]
    pub fn sum(&mut self, args: &[usize]) -> usize {
        self.op(Op::Sum, args)
    }
    #[track_caller]
    pub fn product(&mut self, args: &[usize]) -> usize {
        self.op(Op::Product, args)
    }
    #[track_caller]
    pub fn difference(&mut self, a: usize, b: usize) -> usize {
        self.op(Op::Difference, &[a, b])
    }
    #[track_caller]
    pub fn quotient(&mut self, a: usize, b: usize) -> usize {
        self.op(Op::Quotient, &[a, b])
    }
    #[track_caller]
    pub fn neg(&mut self, a: usize) -> usize {
        self.op(Op::Neg, &[a])
    }
    #[track_caller]
    pub fn sin(&mut self, a: usize) -> usize {
        self.op(Op::Sin, &[a])
    }
    #[track_caller]
    pub fn cos(&mut self, a: usize) -> usize {
        self.op(Op::Cos, &[a])
    }
    #[track_caller]
    pub fn exp(&mut self, a: usize) -> usize {
        self.op(Op::Exp, &[a])
    }
    #[track_caller]
    pub fn ln(&mut self, a: usize) -> usize {
        self.op(Op::Ln, &[a])
    }
    #[track_caller]
    pub fn sqrt(&mut self, a: usize) -> usize {
        self.op(Op::Sqrt, &[a])
    }
    /// `a` to the power `b`.
    #[track_caller]
    pub fn pow(&mut self, a: usize, b: usize) -> usize {
        self.op(Op::Pow, &[a, b])
    }
    /// The size of `a`.
    #[track_caller]
    pub fn abs(&mut self, a: usize) -> usize {
        self.op(Op::Abs, &[a])
    }
    /// The angle from the x axis to the point (`x`, `y`).
    #[track_caller]
    pub fn atan2(&mut self, y: usize, x: usize) -> usize {
        self.op(Op::Atan2, &[y, x])
    }
    /// The whole part of `a`.
    #[track_caller]
    pub fn floor(&mut self, a: usize) -> usize {
        self.op(Op::Floor, &[a])
    }
    /// What is left of `a` after taking away `b` a whole number of times.
    #[track_caller]
    pub fn remainder(&mut self, a: usize, b: usize) -> usize {
        self.op(Op::Remainder, &[a, b])
    }
    /// `r` choose `k`.
    #[track_caller]
    pub fn choose(&mut self, r: usize, k: usize) -> usize {
        self.op(Op::Choose, &[r, k])
    }
    /// `n`!.
    #[track_caller]
    pub fn factorial(&mut self, n: usize) -> usize {
        self.op(Op::Factorial, &[n])
    }
    /// ∫ `f` d(axis `k`) from `lo` to `hi`.
    #[track_caller]
    pub fn definite(&mut self, f: usize, k: usize, lo: usize, hi: usize) -> usize {
        self.op(Op::Definite(k.min(2)), &[f, lo, hi])
    }
    /// The discrete Fourier transform at the frequency `m` of the `n` numbers `term` gives as a
    /// series reads it (k = 1..n): X(m) = Σ x(k)·e^(−2πi·m·(k − 1)/n), built of a series of
    /// cosines and one of sines. Its nodes: the real part, the imaginary part, and both as one
    /// complex number.
    #[track_caller]
    pub fn transform(&mut self, term: usize, n: usize, m: usize) -> [usize; 3] {
        let k = self.index();
        let one = self.c(1.);
        let k1 = self.difference(k, one);
        let turn = self.c(-std::f64::consts::TAU);
        let top = self.product(&[turn, m, k1]);
        let angle = self.quotient(top, n);
        let (c, s) = (self.cos(angle), self.sin(angle));
        let (rt, it) = (self.product(&[term, c]), self.product(&[term, s]));
        let (re, im) = (self.series(n, rt), self.series(n, it));
        for (x, of) in [(rt, term), (it, term), (re, term), (im, term)] {
            self.same_unit(x, of);
        }
        let z = self.object(Pack::Complex, &[re, im]);
        self.same_unit(z, term);
        [re, im, z]
    }
    /// `xs` as one object of kind `pack`.
    #[track_caller]
    pub fn object(&mut self, pack: Pack, xs: &[usize]) -> usize {
        self.op(Op::Pack(pack), xs)
    }
    /// The limit of `f` as axis `k` comes toward `a` from `reach` away (or, `far`, grows from
    /// `a`).
    #[track_caller]
    pub fn limit(
        &mut self,
        f: usize,
        k: usize,
        far: bool,
        a: usize,
        reach: Option<usize>,
    ) -> usize {
        let args: Vec<usize> = [f, a].into_iter().chain(reach).collect();
        self.op(Op::Limit(k.min(2), far), &args)
    }
    /// A root of `g` in axis `k` by Newton's steps from `x0`, `steps` of them (or
    /// [`SOLVE_STEPS`]).
    #[track_caller]
    pub fn newton(&mut self, g: usize, k: usize, x0: usize, steps: Option<usize>) -> usize {
        let args: Vec<usize> = [g, x0].into_iter().chain(steps).collect();
        self.op(Op::Solve(k.min(2), Method::Newton), &args)
    }
    /// A root of `g` in axis `k` by halving the bracket `lo`..`hi`, `steps` times (or
    /// [`SOLVE_STEPS`]).
    #[track_caller]
    pub fn bisect(
        &mut self,
        g: usize,
        k: usize,
        lo: usize,
        hi: usize,
        steps: Option<usize>,
    ) -> usize {
        let args: Vec<usize> = [g, lo, hi].into_iter().chain(steps).collect();
        self.op(Op::Solve(k.min(2), Method::Bisection), &args)
    }
    /// The steps the root node `i` (an [`Op::Solve`]) takes at `at`, `v` every node's value
    /// there: each x it reaches, from the start, with g(x) and g′(x) there (for bisection,
    /// the bracket's middle each time, and the bracket's ends first).
    pub fn solve_steps(&self, i: usize, v: &[f64], at: &At) -> Vec<[f64; 3]> {
        let Some(n) = self.nodes.get(i) else {
            return Vec::new();
        };
        v.get(..i).map_or_else(Vec::new, |v| self.solve(n, v, at).0)
    }
    /// The steps of the root node `n` from the values `v` before it, and the root with g's
    /// gradient there.
    fn solve(&self, n: &Node, v: &[f64], at: &At) -> (Vec<[f64; 3]>, f64, [f64; 3]) {
        let z = [0.; 3];
        let Op::Solve(k, method) = n.op else {
            return (Vec::new(), f64::NAN, z);
        };
        let Some(&g) = n.args.first() else {
            return (Vec::new(), f64::NAN, z);
        };
        let arg = |m: usize| n.args.get(m).map(|&j| get(v, j));
        let given = match method {
            Method::Newton => 2,
            Method::Bisection => 3,
        };
        let steps = arg(given).map_or(SOLVE_STEPS, Self::solve_steps_of);
        let below = self.below(g);
        let mut w: Vec<(f64, [f64; 3])> = v.iter().map(|&x| (x, z)).collect();
        let mut gx = |x: f64| {
            let mut here = at.here;
            if let Some(c) = here.get_mut(k) {
                *c = x;
            }
            let at = At { here, ..*at };
            for &j in &below {
                let y = self.value_grad(j, &w, &at, Bound::OUT);
                if let Some(slot) = w.get_mut(j) {
                    *slot = y;
                }
            }
            w.get(g).copied().unwrap_or((f64::NAN, z))
        };
        let slope = |gr: [f64; 3]| gr.get(k).copied().unwrap_or(0.);
        let mut out = Vec::new();
        let x = match method {
            Method::Newton => {
                let mut x = arg(1).unwrap_or(0.);
                for _ in 0..steps {
                    let (y, gr) = gx(x);
                    out.push([x, y, slope(gr)]);
                    if y == 0. || slope(gr) == 0. || !y.is_finite() {
                        break;
                    }
                    x -= y / slope(gr);
                }
                x
            }
            Method::Bisection => {
                let (mut lo, mut hi) = (arg(1).unwrap_or(0.), arg(2).unwrap_or(1.));
                let (mut ylo, gl) = gx(lo);
                let (yhi, gh) = gx(hi);
                out.push([lo, ylo, slope(gl)]);
                out.push([hi, yhi, slope(gh)]);
                // No sign change across the bracket (or a root at an end): the end nearer 0,
                // where an equation that only touches 0 does so (sin x + 1 at −π/2).
                if (ylo < 0.) == (yhi < 0.) || ylo == 0. || yhi == 0. {
                    let x = if ylo.abs() <= yhi.abs() { lo } else { hi };
                    let (_, gr) = gx(x);
                    return (out, x, gr);
                }
                for _ in 0..steps {
                    let m = 0.5 * (lo + hi);
                    let (ym, gm) = gx(m);
                    out.push([m, ym, slope(gm)]);
                    if ym == 0. {
                        (lo, hi) = (m, m);
                        break;
                    }
                    if (ym < 0.) == (ylo < 0.) {
                        (lo, ylo) = (m, ym);
                    } else {
                        hi = m;
                    }
                }
                0.5 * (lo + hi)
            }
        };
        let (_, gr) = gx(x);
        (out, x, gr)
    }
    /// How many steps a root takes when its count reads `n`.
    fn solve_steps_of(n: f64) -> usize {
        if n.is_finite() {
            n.round().clamp(0., 200.) as usize
        } else {
            0
        }
    }
    /// ∂`f`/∂(axis `k`), built as nodes of this form by the derivative's rules (of sums,
    /// products, quotients, powers, and the chain through each function), each in its unit;
    /// a node it cannot take apart (a draw, an iteration, a root, a limit) gives NaN. Its node
    /// reads the derivative and shows ∂f/∂x.
    #[track_caller]
    pub fn partial(&mut self, f: usize, k: usize) -> usize {
        let k = k.min(2);
        let axis = self
            .nodes
            .iter()
            .find(|n| n.op == Op::Axis(k))
            .map_or(Measure::PURE, |n| n.unit);
        let first = self.nodes.len();
        let mut memo: Vec<Option<usize>> = vec![None; first];
        let d = self.derive(f, k, axis, &mut memo, 0);
        for j in first..self.nodes.len() {
            if let Ok(Some(m)) = self.formula_unit(j)
                && let Some(n) = self.nodes.get_mut(j)
            {
                n.unit = m;
            }
        }
        let p = self.op(Op::Partial(k), &[d, f]);
        let unit = self.nodes.get(d).map_or(Measure::PURE, |n| n.unit);
        if let Some(n) = self.nodes.get_mut(p) {
            n.unit = unit;
        }
        p
    }
    /// A number in the unit `of` per the axis.
    #[track_caller]
    fn constant_per(&mut self, v: f64, of: usize, axis: Measure) -> usize {
        let unit = self
            .nodes
            .get(of)
            .map_or(Measure::PURE, |n| n.unit)
            .per(axis);
        let c = self.c(v);
        if let Some(n) = self.nodes.get_mut(c) {
            n.unit = unit;
        }
        c
    }
    /// ∂(node `i`)/∂(axis `k`) as nodes, each node's once (`memo`).
    #[track_caller]
    fn derive(
        &mut self,
        i: usize,
        k: usize,
        axis: Measure,
        memo: &mut Vec<Option<usize>>,
        depth: usize,
    ) -> usize {
        if let Some(Some(d)) = memo.get(i) {
            return *d;
        }
        let Some(n) = self.nodes.get(i).cloned() else {
            return self.c(f64::NAN);
        };
        if depth > 200 {
            return self.c(f64::NAN);
        }
        let a = |m: usize| n.args.get(m).copied().unwrap_or(i);
        let mut d = |s: &mut Self, m: usize| s.derive(a(m), k, axis, memo, depth + 1);
        let zero = |s: &Self, x: usize| s.nodes.get(x).is_some_and(|x| x.op == Op::Const(0.));
        // A formula of arguments none of which moves with the axis does not move either.
        let smooth = matches!(
            n.op,
            Op::Sum
                | Op::Difference
                | Op::Neg
                | Op::Product
                | Op::Quotient
                | Op::Sin
                | Op::Cos
                | Op::Exp
                | Op::Ln
                | Op::Sqrt
                | Op::Square
                | Op::Pow
                | Op::Abs
                | Op::Atan2
                | Op::Remainder
                | Op::Pack(_)
                | Op::Partial(_)
        );
        if smooth
            && (0..n.args.len()).all(|m| {
                let dm = d(self, m);
                zero(self, dm)
            })
        {
            return self.constant_per(0., i, axis);
        }
        let out = match n.op {
            Op::Axis(j) => self.constant_per(if j == k { 1. } else { 0. }, i, axis),
            Op::Const(_)
            | Op::Param(_)
            | Op::Time
            | Op::Index
            | Op::Site
            | Op::Place(_)
            | Op::Item(..)
            | Op::Integral
            | Op::Neighbour(..)
            | Op::Floor
            | Op::Factorial
            | Op::Less
            | Op::Prev => self.constant_per(0., i, axis),
            Op::Sum => {
                let ds: Vec<usize> = (0..n.args.len()).map(|m| d(self, m)).collect();
                self.sum(&ds)
            }
            Op::Difference => {
                let (x, y) = (d(self, 0), d(self, 1));
                self.difference(x, y)
            }
            Op::Neg => {
                let x = d(self, 0);
                self.neg(x)
            }
            Op::Product => {
                let terms: Vec<usize> = (0..n.args.len())
                    .filter_map(|m| {
                        let dm = d(self, m);
                        if zero(self, dm) {
                            return None;
                        }
                        let fs: Vec<usize> = n
                            .args
                            .iter()
                            .enumerate()
                            .map(|(j, &x)| if j == m { dm } else { x })
                            .collect();
                        Some(self.product(&fs))
                    })
                    .collect();
                self.sum(&terms)
            }
            Op::Quotient => {
                // (da·b − a·db)/b²
                let (da, db) = (d(self, 0), d(self, 1));
                let l = self.product(&[da, a(1)]);
                let r = self.product(&[a(0), db]);
                let top = self.difference(l, r);
                let b2 = self.square(a(1));
                self.quotient(top, b2)
            }
            Op::Sin => {
                let c = self.cos(a(0));
                let da = d(self, 0);
                self.product(&[c, da])
            }
            Op::Cos => {
                let s = self.sin(a(0));
                let da = d(self, 0);
                let p = self.product(&[s, da]);
                self.neg(p)
            }
            Op::Exp => {
                let da = d(self, 0);
                self.product(&[i, da])
            }
            Op::Ln => {
                let da = d(self, 0);
                self.quotient(da, a(0))
            }
            Op::Sqrt => {
                let da = d(self, 0);
                let two = self.c(2.);
                let twice = self.product(&[two, i]);
                self.quotient(da, twice)
            }
            Op::Square => {
                let da = d(self, 0);
                let two = self.c(2.);
                self.product(&[two, a(0), da])
            }
            Op::Pow => {
                // A power that does not move with the axis: b·aᵇ⁻¹·da; else aᵇ·(db·ln a + b·da/a).
                let (da, db) = (d(self, 0), d(self, 1));
                if zero(self, db) {
                    let one = self.c(1.);
                    let b1 = self.difference(a(1), one);
                    let p = self.pow(a(0), b1);
                    self.product(&[a(1), p, da])
                } else {
                    let ln = self.ln(a(0));
                    let l = self.product(&[db, ln]);
                    let bda = self.product(&[a(1), da]);
                    let r = self.quotient(bda, a(0));
                    let s = self.sum(&[l, r]);
                    self.product(&[i, s])
                }
            }
            Op::Abs => {
                let da = d(self, 0);
                let sign = self.quotient(a(0), i);
                self.product(&[sign, da])
            }
            Op::Atan2 => {
                // (x·dy − y·dx)/(x² + y²)
                let (dy, dx) = (d(self, 0), d(self, 1));
                let l = self.product(&[a(1), dy]);
                let r = self.product(&[a(0), dx]);
                let top = self.difference(l, r);
                let (y2, x2) = (self.square(a(0)), self.square(a(1)));
                let r2 = self.sum(&[y2, x2]);
                self.quotient(top, r2)
            }
            Op::Remainder => {
                // da − ⌊a/b⌋·db, between the jumps.
                let (da, db) = (d(self, 0), d(self, 1));
                let q = self.quotient(a(0), a(1));
                let w = self.floor(q);
                let p = self.product(&[w, db]);
                self.difference(da, p)
            }
            Op::Series => {
                let dt = d(self, 1);
                self.series(a(0), dt)
            }
            Op::Partial(_) => d(self, 0),
            Op::Pack(_) => {
                // d√(Σ aᵢ²) = Σ aᵢ·daᵢ / √(Σ aᵢ²)
                let terms: Vec<usize> = (0..n.args.len())
                    .map(|m| {
                        let dm = d(self, m);
                        self.product(&[a(m), dm])
                    })
                    .collect();
                let s = self.sum(&terms);
                self.quotient(s, i)
            }
            Op::Definite(j) if j != k => {
                // Bounds that do not move with the axis: the integral of the derivative.
                let (dl, dh) = (d(self, 1), d(self, 2));
                if zero(self, dl) && zero(self, dh) {
                    let df = d(self, 0);
                    self.definite(df, j, a(1), a(2))
                } else {
                    self.c(f64::NAN)
                }
            }
            Op::Choose
            | Op::Definite(_)
            | Op::Draw
            | Op::Hold
            | Op::Gather(_)
            | Op::Partner
            | Op::Other
            | Op::Iterate
            | Op::Limit(..)
            | Op::Solve(..) => self.c(f64::NAN),
        };
        if let Some(m) = memo.get_mut(i) {
            *m = Some(out);
        }
        out
    }
    /// The limit object node `i` (an [`Op::Limit`]) measures at `at`, `v` every node's value
    /// there: its approach and verdict.
    pub fn limit_of(&self, i: usize, v: &[f64], at: &At) -> Option<Limit> {
        let n = self
            .nodes
            .get(i)
            .filter(|n| matches!(n.op, Op::Limit(..)))?;
        Some(self.measure_limit(n, v.get(..i)?, at, Bound::OUT))
    }
    /// Node `i`'s value with the coordinate `k` at each of `xs`, `v` every node's value at
    /// `at`: only what node `i` is made of is evaluated again.
    pub fn across(&self, i: usize, k: usize, xs: &[f64], v: &[f64], at: &At) -> Vec<f64> {
        let below = self.below(i);
        let mut w = v.to_vec();
        xs.iter()
            .map(|&x| {
                let mut here = at.here;
                if let Some(c) = here.get_mut(k) {
                    *c = x;
                }
                self.redo(&mut w, &below, &At { here, ..*at }, Bound::OUT);
                get(&w, i)
            })
            .collect()
    }
    /// The limit node `n` measures, from the values `v` of the nodes before it.
    fn measure_limit(&self, n: &Node, v: &[f64], at: &At, b: Bound) -> Limit {
        let Op::Limit(k, far) = n.op else {
            return Limit::of(|_| f64::NAN, Toward::Infinity, 1., 0);
        };
        let arg = |m: usize| n.args.get(m).map(|&j| get(v, j));
        let body = n.args.first().copied().unwrap_or(0);
        let below = self.below(body);
        let w = std::cell::RefCell::new(v.to_vec());
        let f = |x: f64| {
            let mut here = at.here;
            if let Some(c) = here.get_mut(k) {
                *c = x;
            }
            let mut w = w.borrow_mut();
            self.redo(&mut w, &below, &At { here, ..*at }, b);
            get(&w, body)
        };
        let a = arg(1).unwrap_or(0.);
        let reach = arg(2).unwrap_or(1.);
        if far {
            Limit::of(f, Toward::Infinity, a, LIMIT_STEPS)
        } else {
            Limit::of(f, Toward::At(a), reach, LIMIT_STEPS)
        }
    }
    #[track_caller]
    pub fn square(&mut self, a: usize) -> usize {
        self.op(Op::Square, &[a])
    }
    /// A lattice of `n` copies of this form, side by side.
    #[track_caller]
    pub fn lattice(&mut self, n: usize) {
        self.copies = n;
        self.wide = 0;
    }
    /// A grid of `cols` by `rows` copies of this form, each with its four neighbours.
    #[track_caller]
    pub fn grid(&mut self, cols: usize, rows: usize) {
        self.copies = cols.max(1) * rows.max(1);
        self.wide = cols.max(1);
    }
    /// The column (`axis` 0) or row (1) of the piece being evaluated, from 1.
    #[track_caller]
    pub fn place(&mut self, axis: usize) -> usize {
        let n = self.op(Op::Place(axis.min(1)), &[]);
        self.name(n, if axis == 0 { "i" } else { "j" })
    }
    /// The integral `of` as it is `dx` columns and `dy` rows along, named `name`.
    #[track_caller]
    pub fn beside(&mut self, of: usize, dx: i32, dy: i32, name: &'static str) -> usize {
        let n = self.op(Op::Neighbour(dx, dy), &[of]);
        self.same_unit(n, of);
        self.name(n, name)
    }
    /// An ensemble of `n` members, each this form with its own held values and draws,
    /// moved on every `tick` seconds of the form's time.
    #[track_caller]
    pub fn many(&mut self, n: usize, tick: crate::Step) {
        self.copies = n;
        self.every = Some(tick);
    }
    /// A draw uniform in 0..1 from the dice of the member numbered `who` (the member
    /// evaluated when `None`), named `name`.
    #[track_caller]
    pub fn draw(&mut self, who: Option<usize>, name: &'static str) -> usize {
        let args: Vec<usize> = who.into_iter().collect();
        let n = self.op(Op::Draw, &args);
        self.name(n, name)
    }
    /// [a < b]: 1 when `a` is less than `b`, else 0.
    #[track_caller]
    pub fn less(&mut self, a: usize, b: usize) -> usize {
        self.op(Op::Less, &[a, b])
    }
    /// A held value not yet given its next value, from `start` (or 0); give it with
    /// [`Form::feed`] once made.
    #[track_caller]
    pub fn hold(&mut self, start: Option<usize>, name: &'static str) -> usize {
        let n = self.integral(start);
        if let Some(node) = self.nodes.get_mut(n) {
            node.op = Op::Hold;
        }
        self.name(n, name)
    }
    /// The statistic `stat` of `of` over every member, named `name`.
    #[track_caller]
    pub fn gather(&mut self, stat: Stat, of: usize, name: &'static str) -> usize {
        let n = self.op(Op::Gather(stat), &[of]);
        self.same_unit(n, of);
        self.name(n, name)
    }
    /// The number of the member this one meets this tick.
    #[track_caller]
    pub fn partner(&mut self) -> usize {
        let n = self.op(Op::Partner, &[]);
        self.name(n, "partner")
    }
    /// The held node `of` as it is in the member numbered `who`, named `name`.
    #[track_caller]
    pub fn other(&mut self, of: usize, who: usize, name: &'static str) -> usize {
        let n = self.op(Op::Other, &[of, who]);
        self.same_unit(n, of);
        self.name(n, name)
    }
    /// Whether the form is an ensemble moved on in ticks.
    pub fn ticks(&self) -> bool {
        self.every.is_some()
    }
    /// The held values, in order: their node indices.
    pub fn holds(&self) -> Vec<usize> {
        (0..self.nodes.len())
            .filter(|&i| self.nodes.get(i).is_some_and(|n| n.op == Op::Hold))
            .collect()
    }
    /// The gathered values, in order: their node indices.
    pub fn gathers(&self) -> Vec<usize> {
        (0..self.nodes.len())
            .filter(|&i| {
                self.nodes
                    .get(i)
                    .is_some_and(|n| matches!(n.op, Op::Gather(_)))
            })
            .collect()
    }
    /// How many pieces the form runs (1 unless a lattice).
    pub fn pieces(&self) -> usize {
        self.copies.max(1)
    }
    /// The number j of the piece being evaluated.
    #[track_caller]
    pub fn site(&mut self) -> usize {
        let n = self.op(Op::Site, &[]);
        self.name(n, "j")
    }
    /// The integral `of` as it is `d` pieces along, named `name`.
    #[track_caller]
    pub fn neighbour(&mut self, of: usize, d: i32, name: &'static str) -> usize {
        let n = self.op(Op::Neighbour(d, 0), &[of]);
        self.same_unit(n, of);
        self.name(n, name)
    }
    /// The k-th of the given numbers at `first`, `first` + `stride`, …, named `name`.
    #[track_caller]
    pub fn item(&mut self, first: usize, stride: usize, name: &'static str) -> usize {
        let n = self.op(Op::Item(first, stride), &[]);
        self.name(n, name)
    }
    /// The number k of the term being added.
    #[track_caller]
    pub fn index(&mut self) -> usize {
        let n = self.op(Op::Index, &[]);
        self.name(n, "k")
    }
    /// The term xₙ a step reads.
    #[track_caller]
    pub fn prev(&mut self, name: &'static str) -> usize {
        let n = self.op(Op::Prev, &[]);
        self.name(n, name)
    }
    /// xₙ after `count` steps x_{n+1} = `next`, `next` made of [`Form::prev`], from `start`.
    #[track_caller]
    pub fn iterate(&mut self, count: usize, next: usize, start: usize) -> usize {
        self.op(Op::Iterate, &[count, next, start])
    }
    /// Σ_{k=1}^{count} term, `term` made of [`Form::index`].
    #[track_caller]
    pub fn series(&mut self, count: usize, term: usize) -> usize {
        self.op(Op::Series, &[count, term])
    }
    /// An integral not yet fed, from `start` (a node of no state) or 0; feed it with
    /// [`Form::feed`] once its rate is made.
    #[track_caller]
    pub fn integral(&mut self, start: Option<usize>) -> usize {
        let args: Vec<usize> = start.into_iter().collect();
        let n = self.op(Op::Integral, &[]);
        if let Some(node) = self.nodes.get_mut(n) {
            // The rate's place is kept first; until fed it reads the node itself (no rate).
            node.args = std::iter::once(usize::MAX).chain(args).collect();
        }
        n
    }
    /// Feed the integral (or held value) `i` with the rate (or next value) `rate`; any other
    /// node is left as it is.
    #[track_caller]
    pub fn feed(&mut self, i: usize, rate: usize) {
        if let Some(n) = self.nodes.get_mut(i)
            && matches!(n.op, Op::Integral | Op::Hold)
            && let Some(slot) = n.args.first_mut()
        {
            *slot = rate;
        }
    }
    /// Name node `i` as a quantity; returns `i`. Its unit stays the one it was built with.
    #[track_caller]
    pub fn name(&mut self, i: usize, name: &'static str) -> usize {
        if let Some(n) = self.nodes.get_mut(i) {
            n.name = name;
        }
        i
    }
    /// Node `i` read in the unit of node `of`.
    #[track_caller]
    fn same_unit(&mut self, i: usize, of: usize) {
        let unit = self.nodes.get(of).map(|o| o.unit);
        if let (Some(n), Some(u)) = (self.nodes.get_mut(i), unit) {
            n.unit = u;
        }
    }
    /// Give node `i` no card of its own (see [`Form::quiet`]); returns `i`.
    #[track_caller]
    pub fn hush(&mut self, i: usize) -> usize {
        if !self.quiet.contains(&i) {
            self.quiet.push(i);
        }
        i
    }
    /// Mark node `i` a term that can be taken away (it is then 0); returns `i`.
    #[track_caller]
    pub fn term(&mut self, i: usize, name: &'static str) -> usize {
        self.mark(i, name, 0., None)
    }
    /// Mark node `i` a factor that can be taken away (it is then 1); returns `i`.
    #[track_caller]
    pub fn factor(&mut self, i: usize, name: &'static str) -> usize {
        self.mark(i, name, 1., None)
    }
    /// Mark node `i` a part with its neutral value, and the lens it is, if any; the mark
    /// keeps the place in the source it was made at.
    #[track_caller]
    pub fn mark(
        &mut self,
        i: usize,
        name: &'static str,
        neutral: f64,
        lens: Option<&'static str>,
    ) -> usize {
        let at = std::panic::Location::caller();
        if !self.marks_here(lens) {
            return i;
        }
        if let Some(n) = self.nodes.get_mut(i) {
            n.part = Some(Part {
                name,
                neutral,
                lens,
                with: None,
                at,
            });
        }
        i
    }
    /// Make node `i` follow part `of`'s switch: the same part, taken away with it (no switch
    /// of its own); returns `i`.
    #[track_caller]
    pub fn join(&mut self, i: usize, of: usize) -> usize {
        if self.entering.len() > 1 {
            return i;
        }
        let part = self.nodes.get(of).and_then(|n| n.part);
        if let (Some(p), Some(n)) = (part, self.nodes.get_mut(i)) {
            n.part = Some(Part {
                with: Some(of),
                ..p
            });
        }
        i
    }
    /// Whether a mark as `lens` made now is kept: outside every entry, any mark; inside an
    /// entry, only the entry's own lens's (a part's own parts inside its entry, kinetic
    /// energy's v², are the part's, not switches of the lens that calls it).
    fn marks_here(&self, lens: Option<&'static str>) -> bool {
        match self.entering.as_slice() {
            [] => true,
            [(key, _)] => lens == Some(*key),
            _ => false,
        }
    }
    /// Write node `i` as `op` of `args` wherever its own steps are not shown (a part's law in
    /// its own terms); returns `i`.
    pub fn write_as(&mut self, i: usize, op: Op, args: &[usize]) -> usize {
        if let Some(n) = self.nodes.get_mut(i) {
            n.written = Some((op, args.to_vec()));
        }
        i
    }
    /// Begin an entry of lens `key`'s law into this form ([`Form::leave`] ends it).
    pub fn enter(&mut self, key: &'static str) {
        self.entering.push((key, self.nodes.len()));
    }
    /// End the innermost entry, which gave `given`. When it is the outermost, every node made
    /// inside it that it does not give (the law's inner steps) is quiet: the entry reads as
    /// the cards of what it gives, its steps seen by zooming into them.
    pub fn leave(&mut self, given: &[usize]) {
        let Some((_, start)) = self.entering.pop() else {
            return;
        };
        if self.entering.is_empty() {
            for i in start..self.nodes.len() {
                if !given.contains(&i) {
                    self.hush(i);
                }
            }
        }
    }
    /// The node that gives the quantity `name`.
    pub fn named(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.name == name)
    }
    /// The parts, in order: their node indices.
    pub fn parts(&self) -> Vec<usize> {
        (0..self.nodes.len())
            .filter(|&i| {
                self.nodes
                    .get(i)
                    .is_some_and(|n| n.part.is_some_and(|p| p.with.is_none()))
            })
            .collect()
    }
    /// The integrals, in order: their node indices.
    pub fn integrals(&self) -> Vec<usize> {
        (0..self.nodes.len())
            .filter(|&i| self.nodes.get(i).is_some_and(|n| n.op == Op::Integral))
            .collect()
    }
    /// Why the form cannot be evaluated in order, if it cannot: every argument of a node is
    /// made before it, except an integral's rate, which may come after (and must exist).
    pub fn check(&self) -> Result<(), String> {
        for (i, n) in self.nodes.iter().enumerate() {
            if matches!(n.op, Op::Gather(_))
                && n.args.first().is_some_and(|&a| {
                    a < i
                        && self.below(a).iter().any(|&j| {
                            self.nodes
                                .get(j)
                                .is_some_and(|m| matches!(m.op, Op::Gather(_)))
                        })
                })
            {
                return Err(format!("node {i} ({}) gathers a gathered value", n.name));
            }
            if n.op == Op::Other
                && n.args
                    .first()
                    .and_then(|&a| self.nodes.get(a))
                    .is_some_and(|r| !matches!(r.op, Op::Hold | Op::Integral))
            {
                return Err(format!("node {i} ({}) reads another's non-held", n.name));
            }
            for (k, &a) in n.args.iter().enumerate() {
                let rate = matches!(n.op, Op::Integral | Op::Hold) && k == 0;
                if a >= self.nodes.len() {
                    return Err(format!(
                        "node {i} ({}) reads a node that is not there",
                        n.name
                    ));
                }
                if !rate && a >= i {
                    return Err(format!(
                        "node {i} ({}) reads node {a}, made after it",
                        n.name
                    ));
                }
                if rate && a == i && n.op == Op::Integral {
                    return Err(format!("integral {i} ({}) is its own rate", n.name));
                }
                if matches!(n.op, Op::Neighbour(..))
                    && self.nodes.get(a).is_some_and(|r| r.op != Op::Integral)
                {
                    return Err(format!(
                        "node {i} ({}) reads a neighbour's non-integral",
                        n.name
                    ));
                }
            }
        }
        Ok(())
    }

    /// Whether every node's unit is what its formula makes of its arguments' units: a sum of
    /// one dimension and size, a product's dimensions added and sizes multiplied, a sine or an
    /// exponential of a pure number, an integral's rate times the form's time. The units a form
    /// was built with are what [`Build`]'s types left; this checks them again as it runs.
    pub fn check_units(&self) -> Result<(), String> {
        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(w) = self.formula_unit(i)?
                && !w.same(n.unit)
            {
                return Err(format!(
                    "node {i} ({}): is read in {} ({} × {}) but its formula gives {} × {}",
                    n.name, n.unit.symbol, n.unit.scale, n.unit.dim, w.scale, w.dim
                ));
            }
        }
        Ok(())
    }

    /// The unit node `i`'s formula makes of its arguments' units (None for a leaf, which
    /// has the unit it was given), or why its arguments' units do not fit.
    fn formula_unit(&self, i: usize) -> Result<Option<Measure>, String> {
        let unit = |i: usize| self.nodes.get(i).map(|n| n.unit);
        let pure = |m: Measure| m.dim.is_one() && (m.scale - 1.).abs() < 1e-12;
        let Some(n) = self.nodes.get(i) else {
            return Ok(None);
        };
        let arg = |k: usize| n.args.get(k).copied().and_then(unit);
        let bad = |why: String| Err(format!("node {i} ({}): {why}", n.name));
        let all_same = || {
            let first = arg(0);
            n.args
                .iter()
                .all(|&a| unit(a).zip(first).is_none_or(|(u, f)| u.same(f)))
        };
        let want: Option<Measure> = match n.op {
            Op::Const(_)
            | Op::Param(_)
            | Op::Axis(_)
            | Op::Draw
            | Op::Index
            | Op::Site
            | Op::Place(_)
            | Op::Prev
            | Op::Item(..)
            | Op::Partner => None,
            Op::Time => Some(self.time),
            Op::Sum | Op::Difference => {
                if !all_same() {
                    return bad("adds quantities of different units".into());
                }
                arg(0)
            }
            Op::Less => {
                if !all_same() {
                    return bad("compares quantities of different units".into());
                }
                Some(Measure::PURE)
            }
            Op::Product => Some(
                n.args
                    .iter()
                    .filter_map(|&a| unit(a))
                    .fold(Measure::PURE, Measure::times),
            ),
            Op::Quotient => arg(0).zip(arg(1)).map(|(a, b)| a.per(b)),
            Op::Neg | Op::Neighbour(..) | Op::Gather(_) | Op::Other => arg(0),
            Op::Sin | Op::Cos | Op::Exp | Op::Ln => {
                if !arg(0).is_some_and(pure) {
                    return bad(format!("{} of a quantity with a unit", n.op.sign()));
                }
                Some(Measure::PURE)
            }
            Op::Sqrt => match arg(0).and_then(|a| a.dim.root().map(|d| (a, d))) {
                Some((a, dim)) => Some(Measure::unnamed(dim, a.scale.sqrt())),
                None => return bad("square root of an odd dimension".into()),
            },
            Op::Square => arg(0).map(|a| a.times(a)),
            Op::Pow => {
                if !(arg(0).is_some_and(pure) && arg(1).is_some_and(pure)) {
                    return bad("a power of a quantity with a unit".into());
                }
                Some(Measure::PURE)
            }
            Op::Abs => arg(0),
            Op::Atan2 => {
                if !all_same() {
                    return bad("the angle of a point whose coordinates differ in unit".into());
                }
                Some(Measure::PURE)
            }
            Op::Floor | Op::Choose | Op::Factorial => {
                if !n.args.iter().all(|&a| unit(a).is_none_or(pure)) {
                    return bad(format!("{} of a quantity with a unit", n.op.sign()));
                }
                Some(Measure::PURE)
            }
            Op::Remainder => {
                if !all_same() {
                    return bad("the remainder of quantities of different units".into());
                }
                arg(0)
            }
            Op::Partial(_) => arg(0),
            Op::Pack(_) => {
                if !all_same() {
                    return bad("one object of quantities of different units".into());
                }
                arg(0)
            }
            Op::Solve(_, method) => {
                // The root is a value of the coordinate: its start's unit.
                if method == Method::Bisection && !arg(1).zip(arg(2)).is_none_or(|(a, b)| a.same(b))
                {
                    return bad("a bracket whose ends differ in unit".into());
                }
                arg(1)
            }
            Op::Limit(..) => {
                if !arg(1).zip(arg(2)).is_none_or(|(a, b)| a.same(b)) {
                    return bad("a limit whose point and reach differ in unit".into());
                }
                arg(0)
            }
            Op::Definite(_) => {
                if !arg(1).zip(arg(2)).is_none_or(|(a, b)| a.same(b)) {
                    return bad("an integral between bounds of different units".into());
                }
                arg(0).zip(arg(1)).map(|(f, x)| f.times(x))
            }
            Op::Integral => {
                let rate = n
                    .args
                    .first()
                    .filter(|&&r| r != usize::MAX)
                    .and_then(|&r| unit(r));
                if let Some(r) = rate
                    && !r.times(self.time).same(n.unit)
                {
                    return bad(format!(
                        "its rate in {} times the time in {} is not {}",
                        r.dim, self.time.dim, n.unit.dim
                    ));
                }
                arg(1)
            }
            Op::Hold => {
                let next = n
                    .args
                    .first()
                    .filter(|&&r| r != usize::MAX)
                    .and_then(|&r| unit(r));
                if next.is_some_and(|x| !x.same(n.unit)) {
                    return bad("its next value is in another unit".into());
                }
                arg(1)
            }
            Op::Series => arg(1),
            Op::Iterate => arg(2),
        };
        Ok(want)
    }

    /// Every node's value, in order.
    pub fn eval(&self, at: &At) -> Vec<f64> {
        let mut v: Vec<f64> = Vec::with_capacity(self.nodes.len());
        for i in 0..self.nodes.len() {
            let x = self.value(i, &v, at, Bound::OUT);
            v.push(self.weigh(i, x, at.weight));
            self.last_step(i, &mut v, at);
        }
        v
    }

    /// After an iteration at `i`, the nodes of its step as they were in the last step taken.
    fn last_step(&self, i: usize, v: &mut [f64], at: &At) {
        let Some(n) = self.nodes.get(i).filter(|n| n.op == Op::Iterate) else {
            return;
        };
        let (Some(&c), Some(&next)) = (n.args.first(), n.args.get(1)) else {
            return;
        };
        let steps = Self::terms(get(v, c));
        if steps == 0 {
            return;
        }
        let x = self.iterate_value(i, v, at, steps - 1);
        let b = Bound {
            k: 1.,
            prev: (x, [0.; 3]),
        };
        self.redo(v, &self.below(next), at, b);
    }

    /// The iteration at `i` after `steps` steps, from the values `v` before it.
    fn iterate_value(&self, i: usize, v: &[f64], at: &At, steps: usize) -> f64 {
        let Some(n) = self.nodes.get(i) else {
            return 0.;
        };
        let (Some(&next), Some(&start)) = (n.args.get(1), n.args.get(2)) else {
            return 0.;
        };
        let below = self.below(next);
        let mut w = v.to_vec();
        (0..steps).fold(get(v, start), |x, _| {
            let b = Bound {
                k: 1.,
                prev: (x, [0.; 3]),
            };
            self.redo(&mut w, &below, at, b);
            get(&w, next)
        })
    }

    /// Node `i`'s value at `at`, `v` every node's value elsewhere: only what node `i` is made
    /// of evaluated again (all of the form when it holds an iteration, whose step's nodes
    /// read their last step).
    pub fn value_here(&self, i: usize, v: &[f64], at: &At) -> f64 {
        let below = self.below(i);
        if v.len() != self.nodes.len()
            || below
                .iter()
                .any(|&j| self.nodes.get(j).is_some_and(|n| n.op == Op::Iterate))
        {
            return get(&self.eval(at), i);
        }
        let mut w = v.to_vec();
        self.redo(&mut w, &below, at, Bound::OUT);
        get(&w, i)
    }
    /// Every node's value as in the k-th term of a series: each node made of [`Op::Index`]
    /// as it is in that term (the sums themselves as in [`Form::eval`]).
    pub fn eval_term(&self, at: &At, k: usize) -> Vec<f64> {
        let v = self.eval(at);
        self.term_from(&v, at, k)
    }

    /// Node `i` as it is in each term `ks` of a series: the form evaluated once, then each
    /// term's nodes again (as [`Form::eval_term`] for each, without the sums each time).
    pub fn terms_of(&self, i: usize, at: &At, ks: impl IntoIterator<Item = usize>) -> Vec<f64> {
        let v = self.eval(at);
        ks.into_iter()
            .map(|k| get(&self.term_from(&v, at, k), i))
            .collect()
    }

    /// `v`, every node's value, with each node not a sum evaluated again in the k-th term.
    fn term_from(&self, v: &[f64], at: &At, k: usize) -> Vec<f64> {
        let mut v = v.to_vec();
        let b = Bound {
            k: k as f64,
            ..Bound::OUT
        };
        let nodes: Vec<usize> = (0..self.nodes.len())
            .filter(|&j| self.nodes.get(j).is_some_and(|n| n.op != Op::Series))
            .collect();
        self.redo(&mut v, &nodes, at, b);
        v
    }

    /// The nodes `nodes` evaluated again in `v` with the term number `k`.
    fn redo(&self, v: &mut [f64], nodes: &[usize], at: &At, b: Bound) {
        for &j in nodes {
            let x = self.value(j, v, at, b);
            let x = self.weigh(j, x, at.weight);
            if let Some(s) = v.get_mut(j) {
                *s = x;
            }
        }
    }

    /// The start of the iteration whose step reads the term node `prev`, outside it.
    fn start_node(&self, prev: usize) -> Option<usize> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.op == Op::Iterate)
            .find(|(_, n)| {
                n.args
                    .get(1)
                    .is_some_and(|&s| self.below(s).contains(&prev))
            })
            .and_then(|(_, n)| n.args.get(2).copied())
            .filter(|&s| s < prev)
    }

    /// The value outside its iteration of the term node `prev`: the start, when made before.
    fn start_of(&self, prev: usize, v: &[f64]) -> f64 {
        self.start_node(prev).map_or(0., |s| get(v, s))
    }

    /// How many terms a series adds when its count reads `n`.
    fn terms(n: f64) -> usize {
        if n.is_finite() {
            n.round().clamp(0., 10_000.) as usize
        } else {
            0
        }
    }

    /// Node `i`'s value before its weight, from the values `v` of the nodes before it, `k`
    /// the term number a series is adding.
    fn value(&self, i: usize, v: &[f64], at: &At, b: Bound) -> f64 {
        WORKED.with(|w| w.set(w.get() + 1));
        let Some(n) = self.nodes.get(i) else {
            return 0.;
        };
        let a = |m: usize| n.args.get(m).map_or(0., |&j| get(v, j));
        match n.op {
            Op::Const(c) => c,
            Op::Param(p) => get(at.params, p),
            Op::Time => at.t,
            Op::Axis(m) => at.here.get(m).copied().unwrap_or(0.),
            Op::Sum => n.args.iter().map(|&j| get(v, j)).sum(),
            Op::Product => n.args.iter().map(|&j| get(v, j)).product(),
            Op::Difference => a(0) - a(1),
            Op::Quotient => {
                let d = a(1);
                if d == 0. { 0. } else { a(0) / d }
            }
            Op::Neg => -a(0),
            Op::Sin => a(0).sin(),
            Op::Cos => a(0).cos(),
            Op::Exp => a(0).exp(),
            Op::Ln => {
                let x = a(0);
                if x > 0. { x.ln() } else { f64::NAN }
            }
            Op::Sqrt => a(0).max(0.).sqrt(),
            Op::Square => a(0) * a(0),
            Op::Pow => a(0).powf(a(1)),
            Op::Abs => a(0).abs(),
            Op::Atan2 => a(0).atan2(a(1)),
            Op::Floor => a(0).floor(),
            Op::Remainder => remainder(a(0), a(1)),
            Op::Choose => choose(a(0), a(1)).0,
            Op::Factorial => factorial(a(0)),
            Op::Pack(_) => n
                .args
                .iter()
                .map(|&j| get(v, j).powi(2))
                .sum::<f64>()
                .sqrt(),
            Op::Limit(..) => self.measure_limit(n, v, at, b).value().unwrap_or(f64::NAN),
            Op::Solve(..) => self.solve(n, v, at).1,
            Op::Partial(_) => a(0),
            Op::Definite(k) => {
                let Some(&body) = n.args.first() else {
                    return 0.;
                };
                let below = self.below(body);
                let mut w = v.to_vec();
                definite(a(1), a(2), |x, _| {
                    let mut here = at.here;
                    if let Some(c) = here.get_mut(k) {
                        *c = x;
                    }
                    self.redo(&mut w, &below, &At { here, ..*at }, b);
                    get(&w, body)
                })
            }
            Op::Integral => self.held(at, i, 0),
            Op::Neighbour(dx, dy) => n
                .args
                .first()
                .map_or(0., |&j| self.beside_held(at, j, dx, dy)),
            Op::Site => (at.site + 1) as f64,
            Op::Place(axis) => self.place_of(at.site, axis),
            Op::Item(first, stride) => item(at.params, first, stride, b.k),
            Op::Index => b.k,
            Op::Prev if b.prev.0.is_nan() => self.start_of(i, v),
            Op::Prev => b.prev.0,
            Op::Iterate => self.iterate_value(i, v, at, Self::terms(a(0))),
            Op::Draw => {
                let who = match n.args.first() {
                    Some(&j) => get(v, j).round().max(0.) as u64,
                    None => at.site as u64 + 1,
                };
                uniform(at.chance.seed, who, at.chance.tick, i, b.k as u64)
            }
            Op::Less => {
                if a(0) < a(1) {
                    1.
                } else {
                    0.
                }
            }
            Op::Hold => self.held(at, i, 0),
            Op::Gather(_) => get(at.chance.gathered, i),
            Op::Partner => at.chance.partner.get(at.site).map_or(at.site, |&p| p) as f64 + 1.,
            Op::Other => {
                let who = a(1).round() - 1.;
                match n.args.first() {
                    Some(&of) if who >= 0. && (who as usize) < self.pieces() => {
                        get(at.state, who as usize * self.nodes.len() + of)
                    }
                    _ => 0.,
                }
            }
            Op::Series => {
                let Some(&body) = n.args.get(1) else {
                    return 0.;
                };
                let below = self.below(body);
                let mut w = v.to_vec();
                (1..=Self::terms(a(0)))
                    .map(|k| {
                        let b = Bound { k: k as f64, ..b };
                        self.redo(&mut w, &below, at, b);
                        get(&w, body)
                    })
                    .sum()
            }
        }
    }

    /// The integral `i`'s value in the piece `d` places along from the one evaluated: 0 past
    /// the ends.
    /// The integral `i`'s value in the piece `dx` columns and `dy` rows along: 0 past the
    /// edges (in a lattice, past the ends; no rows).
    fn beside_held(&self, at: &At, i: usize, dx: i32, dy: i32) -> f64 {
        if self.wide == 0 {
            return if dy == 0 { self.held(at, i, dx) } else { 0. };
        }
        let w = self.wide as i64;
        let rows = (self.pieces() as i64 + w - 1) / w;
        let (c, r) = (
            at.site as i64 % w + i64::from(dx),
            at.site as i64 / w + i64::from(dy),
        );
        if c < 0 || c >= w || r < 0 || r >= rows {
            return 0.;
        }
        let s = r * w + c;
        if s >= self.pieces() as i64 {
            return 0.;
        }
        get(at.state, s as usize * self.nodes.len() + i)
    }
    /// The column (`axis` 0) or row of the piece `site`, from 1.
    fn place_of(&self, site: usize, axis: usize) -> f64 {
        let w = self.wide;
        let (c, r) = if w == 0 {
            (site, 0)
        } else {
            (site % w, site / w)
        };
        (if axis == 0 { c } else { r } + 1) as f64
    }
    fn held(&self, at: &At, i: usize, d: i32) -> f64 {
        let s = at.site as i64 + i64::from(d);
        if s < 0 || s >= self.pieces() as i64 {
            return 0.;
        }
        get(at.state, s as usize * self.nodes.len() + i)
    }

    /// A node's value after its weight: mixed toward its neutral value (integrals are not:
    /// their weight slows their rate).
    /// A node marked as a part whose law the gate asks wrong ([`crate::law::wrong`]) is its
    /// right value times [`crate::law::WRONG_BY`].
    fn weigh(&self, i: usize, x: f64, weight: &[f64]) -> f64 {
        match self
            .nodes
            .get(i)
            .and_then(|n| n.part.map(|p| (n.op, p, n.unit)))
        {
            Some((op, p, unit)) if !matches!(op, Op::Integral | Op::Hold) => {
                let x = wronged(p, self.instance, i, x, unit == crate::units::Measure::PURE);
                let w = weight.get(i).copied().unwrap_or(1.);
                if w == 1. {
                    x
                } else if w == 0. {
                    p.neutral
                } else {
                    p.neutral + (x - p.neutral) * w
                }
            }
            _ => x,
        }
    }

    /// Every node's value and its gradient in space (∂/∂x, ∂/∂y, ∂/∂z), in order: forward
    /// differentiation, exact to rounding.
    pub fn eval_grad(&self, at: &At) -> Vec<(f64, [f64; 3])> {
        let mut v: Vec<(f64, [f64; 3])> = Vec::with_capacity(self.nodes.len());
        for i in 0..self.nodes.len() {
            let x = self.value_grad(i, &v, at, Bound::OUT);
            v.push(x);
        }
        v
    }

    /// Node `i`'s value and gradient after its weight, from those of the nodes before it.
    fn value_grad(&self, i: usize, v: &[(f64, [f64; 3])], at: &At, b: Bound) -> (f64, [f64; 3]) {
        let z = [0.; 3];
        let sc = |g: [f64; 3], c: f64| [g[0] * c, g[1] * c, g[2] * c];
        let ad = |a: [f64; 3], b: [f64; 3]| [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
        let Some(n) = self.nodes.get(i) else {
            return (0., z);
        };
        {
            let a = |m: usize| {
                n.args
                    .get(m)
                    .and_then(|&j| v.get(j).copied())
                    .unwrap_or((0., z))
            };
            let (x, g) = match n.op {
                Op::Const(c) => (c, z),
                Op::Param(p) => (get(at.params, p), z),
                Op::Time => (at.t, z),
                Op::Axis(k) => {
                    let mut g = z;
                    if let Some(s) = g.get_mut(k) {
                        *s = 1.;
                    }
                    (at.here.get(k).copied().unwrap_or(0.), g)
                }
                Op::Sum => n.args.iter().fold((0., z), |(s, gs), &j| {
                    let (x, g) = v.get(j).copied().unwrap_or((0., z));
                    (s + x, ad(gs, g))
                }),
                Op::Product => n.args.iter().fold((1., z), |(p, gp), &j| {
                    let (x, g) = v.get(j).copied().unwrap_or((0., z));
                    (p * x, ad(sc(gp, x), sc(g, p)))
                }),
                Op::Difference => {
                    let ((x, gx), (y, gy)) = (a(0), a(1));
                    (x - y, ad(gx, sc(gy, -1.)))
                }
                Op::Quotient => {
                    let ((x, gx), (y, gy)) = (a(0), a(1));
                    if y == 0. {
                        (0., z)
                    } else {
                        (x / y, sc(ad(sc(gx, y), sc(gy, -x)), 1. / (y * y)))
                    }
                }
                Op::Neg => {
                    let (x, g) = a(0);
                    (-x, sc(g, -1.))
                }
                Op::Sin => {
                    let (x, g) = a(0);
                    (x.sin(), sc(g, x.cos()))
                }
                Op::Cos => {
                    let (x, g) = a(0);
                    (x.cos(), sc(g, -x.sin()))
                }
                Op::Exp => {
                    let (x, g) = a(0);
                    (x.exp(), sc(g, x.exp()))
                }
                Op::Ln => {
                    let (x, g) = a(0);
                    if x > 0. {
                        (x.ln(), sc(g, 1. / x))
                    } else {
                        (f64::NAN, z)
                    }
                }
                Op::Sqrt => {
                    let (x, g) = a(0);
                    let r = x.max(0.).sqrt();
                    (r, if r > 0. { sc(g, 0.5 / r) } else { z })
                }
                Op::Square => {
                    let (x, g) = a(0);
                    (x * x, sc(g, 2. * x))
                }
                Op::Pow => {
                    // d(xʸ) = y·xʸ⁻¹·dx + xʸ·ln x·dy (the second only where x > 0).
                    let ((x, gx), (y, gy)) = (a(0), a(1));
                    let p = x.powf(y);
                    let dy = if x > 0. { p * x.ln() } else { 0. };
                    let dx = if y == 0. { 0. } else { y * x.powf(y - 1.) };
                    (p, ad(sc(gx, dx), sc(gy, dy)))
                }
                Op::Abs => {
                    let (x, g) = a(0);
                    // Its slope is the sign, 0 at 0 (as the shader's `sign`).
                    let sign = if x > 0. {
                        1.
                    } else if x < 0. {
                        -1.
                    } else {
                        0.
                    };
                    (x.abs(), sc(g, sign))
                }
                Op::Atan2 => {
                    // d atan2(y, x) = (x·dy − y·dx)/(x² + y²).
                    let ((y, gy), (x, gx)) = (a(0), a(1));
                    let r2 = x * x + y * y;
                    let g = if r2 > 0. {
                        sc(ad(sc(gy, x), sc(gx, -y)), 1. / r2)
                    } else {
                        z
                    };
                    (y.atan2(x), g)
                }
                Op::Floor => (a(0).0.floor(), z),
                Op::Remainder => {
                    // d(a − b⌊a/b⌋) = da − ⌊a/b⌋·db, between the jumps.
                    let ((x, gx), (y, gy)) = (a(0), a(1));
                    let q = if y == 0. { 0. } else { (x / y).floor() };
                    (remainder(x, y), ad(gx, sc(gy, -q)))
                }
                Op::Choose => {
                    let ((r, gr), (k, _)) = (a(0), a(1));
                    let (c, dc) = choose(r, k);
                    (c, sc(gr, dc))
                }
                Op::Factorial => (factorial(a(0).0), z),
                Op::Definite(k) => {
                    // d∫ₐᵇ f dx = ∫ₐᵇ ∂f dx (not along x, the variable) + f(b)·db − f(a)·da.
                    let Some(&body) = n.args.first() else {
                        return (0., z);
                    };
                    let ((lo, glo), (hi, ghi)) = (a(1), a(2));
                    let below = self.below(body);
                    let mut w = v.to_vec();
                    let mut f = |x: f64| {
                        let mut here = at.here;
                        if let Some(c) = here.get_mut(k) {
                            *c = x;
                        }
                        let at = At { here, ..*at };
                        for &j in &below {
                            let y = self.value_grad(j, &w, &at, b);
                            if let Some(slot) = w.get_mut(j) {
                                *slot = y;
                            }
                        }
                        let (y, mut g) = w.get(body).copied().unwrap_or((0., z));
                        if let Some(c) = g.get_mut(k) {
                            *c = 0.;
                        }
                        (y, g)
                    };
                    let mut g = z;
                    let s = definite(lo, hi, |x, wt| {
                        let (y, gy) = f(x);
                        for (s, d) in g.iter_mut().zip(gy) {
                            *s += d * wt;
                        }
                        y
                    });
                    let (fa, fb) = (f(lo).0, f(hi).0);
                    (s, ad(g, ad(sc(ghi, fb), sc(glo, -fa))))
                }
                Op::Integral => (self.held(at, i, 0), z),
                Op::Partial(_) => a(0),
                Op::Solve(k, _) => {
                    // Where g(x, …) = 0 holds, the root moves with the other coordinates as
                    // −(∂g/∂them)/(∂g/∂x).
                    let plain: Vec<f64> = v.iter().map(|p| p.0).collect();
                    let (_, x, gr) = self.solve(n, &plain, at);
                    let s = gr.get(k).copied().unwrap_or(0.);
                    let mut g = if s != 0. { sc(gr, -1. / s) } else { z };
                    if let Some(c) = g.get_mut(k) {
                        *c = 0.;
                    }
                    (x, g)
                }
                Op::Pack(_) => {
                    let (s, g) = n.args.iter().fold((0., z), |(s, gs), &j| {
                        let (x, g) = v.get(j).copied().unwrap_or((0., z));
                        (s + x * x, ad(gs, sc(g, x)))
                    });
                    let r = s.sqrt();
                    (r, if r > 0. { sc(g, 1. / r) } else { z })
                }
                Op::Draw
                | Op::Less
                | Op::Hold
                | Op::Gather(_)
                | Op::Partner
                | Op::Other
                | Op::Limit(..) => {
                    let plain: Vec<f64> = v.iter().map(|p| p.0).collect();
                    (self.value(i, &plain, at, b), z)
                }
                Op::Neighbour(dx, dy) => (
                    n.args
                        .first()
                        .map_or(0., |&j| self.beside_held(at, j, dx, dy)),
                    z,
                ),
                Op::Site => ((at.site + 1) as f64, z),
                Op::Place(axis) => (self.place_of(at.site, axis), z),
                Op::Item(first, stride) => (item(at.params, first, stride, b.k), z),
                Op::Index => (b.k, z),
                Op::Prev if b.prev.0.is_nan() => {
                    let s = self.start_node(i);
                    s.and_then(|s| v.get(s).copied()).unwrap_or((0., z))
                }
                Op::Prev => b.prev,
                Op::Iterate => {
                    let (Some(&next), Some(&start)) = (n.args.get(1), n.args.get(2)) else {
                        return (0., z);
                    };
                    let below = self.below(next);
                    let mut w = v.to_vec();
                    let first = w.get(start).copied().unwrap_or((0., z));
                    (0..Self::terms(a(0).0)).fold(first, |x, _| {
                        let b = Bound { k: 1., prev: x };
                        for &j in &below {
                            let y = self.value_grad(j, &w, at, b);
                            if let Some(slot) = w.get_mut(j) {
                                *slot = y;
                            }
                        }
                        w.get(next).copied().unwrap_or((0., z))
                    })
                }
                Op::Series => {
                    let Some(&body) = n.args.get(1) else {
                        return (0., z);
                    };
                    let below = self.below(body);
                    let mut w = v.to_vec();
                    (1..=Self::terms(a(0).0)).fold((0., z), |(s, gs), k| {
                        let b = Bound { k: k as f64, ..b };
                        for &j in &below {
                            let x = self.value_grad(j, &w, at, b);
                            if let Some(slot) = w.get_mut(j) {
                                *slot = x;
                            }
                        }
                        let (x, g) = w.get(body).copied().unwrap_or((0., z));
                        (s + x, ad(gs, g))
                    })
                }
            };
            let w = n
                .part
                .filter(|_| !matches!(n.op, Op::Integral | Op::Hold))
                .map(|_| at.weight.get(i).copied().unwrap_or(1.));
            match (w, n.part) {
                // As [`Form::weigh`]: taken away it is its neutral value (and flat), never
                // a mix with a value that is no number.
                (Some(0.), Some(p)) => (p.neutral, z),
                (Some(w), Some(p)) => {
                    // The factor for the gradient, and the value as `Form::weigh` gives it.
                    let k = wronged(p, self.instance, i, 1., false);
                    let x = wronged(
                        p,
                        self.instance,
                        i,
                        x,
                        n.unit == crate::units::Measure::PURE,
                    );
                    let x = if w == 1. {
                        x
                    } else {
                        p.neutral + (x - p.neutral) * w
                    };
                    (x, sc(g, w * k))
                }
                _ => (x, g),
            }
        }
    }

    /// Whether node `i` is made of fixed numbers only: nothing beneath it is a slider, the
    /// time, a series' index or an iterate's last step, a coordinate, a value kept or drawn,
    /// or another member's or piece's.
    pub fn is_constant(&self, i: usize) -> bool {
        self.below(i).iter().all(|&j| {
            !self.nodes.get(j).is_some_and(|n| {
                matches!(
                    n.op,
                    Op::Param(_)
                        | Op::Time
                        | Op::Index
                        | Op::Prev
                        | Op::Axis(_)
                        | Op::Integral
                        | Op::Hold
                        | Op::Draw
                        | Op::Partner
                        | Op::Other
                        | Op::Gather(_)
                        | Op::Neighbour(..)
                        | Op::Site
                        | Op::Place(_)
                        | Op::Item(..)
                )
            })
        })
    }
    /// The nodes node `i` is made of, itself included, each once, in order.
    pub fn below(&self, i: usize) -> Vec<usize> {
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![i];
        while let Some(j) = stack.pop() {
            match seen.get_mut(j) {
                Some(s) if !*s => *s = true,
                _ => continue,
            }
            if let Some(n) = self.nodes.get(j) {
                stack.extend(n.args.iter().copied());
            }
        }
        (0..self.nodes.len())
            .filter(|&j| seen.get(j).copied().unwrap_or(false))
            .collect()
    }

    /// The formula under node `i` as the code evaluates it, in one line: a named quantity
    /// below the top stands for itself.
    pub fn show(&self, i: usize) -> String {
        self.show_in(i, 0, true)
    }

    fn show_in(&self, i: usize, depth: usize, top: bool) -> String {
        let Some(n) = self.nodes.get(i) else {
            return String::new();
        };
        let s = self.shown(i, depth, top).0;
        if top
            && !n.name.is_empty()
            && !matches!(
                n.op,
                Op::Param(_)
                    | Op::Time
                    | Op::Const(_)
                    | Op::Index
                    | Op::Prev
                    | Op::Site
                    | Op::Place(_)
                    | Op::Neighbour(..)
                    | Op::Item(..)
                    | Op::Partner
                    | Op::Other
            )
            && !(n.op == Op::Draw && n.args.is_empty())
        {
            if n.op == Op::Hold {
                return format!("next {} = {s}", n.name);
            }
            // A quantity named by its own formula is written once.
            let bare = |t: &str| t.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            if bare(n.name) == bare(&s) {
                return s;
            }
            format!("{} = {s}", n.name)
        } else {
            s
        }
    }

    /// Whether node `i` is a conversion of the size a quantity is written in.
    fn conversion(&self, i: Option<&usize>) -> bool {
        i.and_then(|&i| self.nodes.get(i))
            .is_some_and(|n| n.conversion)
    }

    /// The letter of coordinate `k`: the name given its axis node, else x, y or z.
    fn axis_name(&self, k: usize) -> &'static str {
        self.nodes
            .iter()
            .find(|n| n.op == Op::Axis(k) && !n.name.is_empty())
            .map_or(["x", "y", "z"].get(k).copied().unwrap_or("z"), |n| n.name)
    }

    /// Node `i` printed, and how tightly it binds: 0 a sum or difference, 1 a quotient,
    /// 2 a product or negative, 3 a name, number, power or call. A node is put in
    /// brackets only where its parent binds tighter, so brackets are never doubled.
    fn shown(&self, i: usize, depth: usize, top: bool) -> (String, u8) {
        let Some(n) = self.nodes.get(i) else {
            return (String::new(), 3);
        };
        if (!top && !n.name.is_empty()) || depth > 8 {
            let s = if n.name.is_empty() { "…" } else { n.name };
            // A name written as a formula (`xⁿ − aⁿ`) binds as that formula does.
            let plain = !written_as_formula(s);
            let p = if plain || depth > 8 {
                3
            } else {
                self.shown(i, depth + 1, true).1
            };
            return (s.to_owned(), p);
        }
        // A part's law written in its own terms.
        let alias;
        let n = match &n.written {
            Some((op, args)) => {
                alias = Node {
                    op: *op,
                    args: args.clone(),
                    written: None,
                    ..n.clone()
                };
                &alias
            }
            None => n,
        };
        let arg = |k: usize| {
            n.args
                .get(k)
                .map_or((String::new(), 3), |&j| self.shown(j, depth + 1, false))
        };
        // The argument `k`, bracketed when it binds looser than `tight`.
        let at = |k: usize, tight: u8| {
            let (s, p) = arg(k);
            if p < tight { format!("({s})") } else { s }
        };
        match n.op {
            Op::Const(_) if !n.name.is_empty() => (n.name.to_owned(), 3),
            Op::Const(c) => {
                let s = short(c);
                let p = if s.starts_with('−') { 1 } else { 3 };
                (s, p)
            }
            Op::Param(_) | Op::Time | Op::Prev | Op::Item(..) => (n.name.to_owned(), 3),
            Op::Draw => match n.args.first() {
                Some(_) => (format!("U({})", arg(0).0), 3),
                None => ("U".to_owned(), 3),
            },
            Op::Less => (format!("[{} < {}]", arg(0).0, arg(1).0), 3),
            Op::Hold => (at(0, 0), 0),
            Op::Gather(s) => (format!("{} of {}", s.word(), at(0, 3)), 3),
            Op::Partner => ("partner of j".to_owned(), 3),
            Op::Other => (format!("{}({})", arg(0).0, arg(1).0), 3),
            Op::Axis(k) => (["x", "y", "z"].get(k).copied().unwrap_or("z").to_owned(), 3),
            Op::Index => ("k".to_owned(), 3),
            Op::Site => ("j".to_owned(), 3),
            Op::Neighbour(dx, dy) => {
                let of = arg(0).0;
                let along = |v: &str, d: i32| match d {
                    0 => v.to_owned(),
                    d if d < 0 => format!("{v} − {}", d.unsigned_abs()),
                    d => format!("{v} + {d}"),
                };
                let s = if self.wide == 0 && dy == 0 {
                    format!("{of}({})", along("j", dx))
                } else {
                    format!("{of}({}, {})", along("i", dx), along("j", dy))
                };
                (s, 3)
            }
            Op::Place(0) => ("i".to_owned(), 3),
            Op::Place(_) => ("j".to_owned(), 3),
            Op::Sum => {
                let mut out = String::new();
                for k in 0..n.args.len() {
                    let t = arg(k).0;
                    match (k, t.strip_prefix('−')) {
                        (0, _) => out.push_str(&t),
                        (_, Some(rest)) => {
                            let _ = write!(out, " − {rest}");
                        }
                        (_, None) => {
                            let _ = write!(out, " + {t}");
                        }
                    }
                }
                (out, 0)
            }
            Op::Product => {
                let shown: Vec<usize> = (0..n.args.len())
                    .filter(|&k| !self.conversion(n.args.get(k)))
                    .collect();
                match shown.as_slice() {
                    [k] => arg(*k),
                    ks => {
                        let parts: Vec<String> = ks.iter().map(|&k| at(k, 2)).collect();
                        (parts.join("·"), 2)
                    }
                }
            }
            Op::Difference => {
                // A subtrahend that starts with a minus is bracketed: never "a − −b".
                let (b, p) = arg(1);
                let b = if p < 1 || b.starts_with('−') {
                    format!("({b})")
                } else {
                    b
                };
                (format!("{} − {b}", arg(0).0), 0)
            }
            Op::Quotient if self.conversion(n.args.get(1)) => arg(0),
            Op::Quotient => (format!("{}/{}", at(0, 2), at(1, 3)), 1),
            // Binds as a sum does where it stands as a factor: (−a)·b, never −a·−b.
            Op::Neg => (format!("−{}", at(0, 2)), 1),
            Op::Sin => (format!("sin({})", arg(0).0), 3),
            Op::Cos => (format!("cos({})", arg(0).0), 3),
            Op::Exp => (format!("exp({})", arg(0).0), 3),
            Op::Ln => (format!("ln({})", arg(0).0), 3),
            Op::Sqrt => (format!("√({})", arg(0).0), 3),
            Op::Square => (format!("{}²", at(0, 3)), 3),
            Op::Pow => {
                // A short power raised (xⁿ, x²), any other after a caret.
                let e = arg(1).0;
                let raised: Option<String> = e.chars().map(raised).collect();
                match raised {
                    Some(r) if !r.is_empty() => (format!("{}{r}", at(0, 3)), 3),
                    _ => (format!("{}^{}", at(0, 3), at(1, 3)), 3),
                }
            }
            Op::Abs => (format!("|{}|", arg(0).0), 3),
            Op::Atan2 => (format!("angle({}, {})", arg(1).0, arg(0).0), 3),
            Op::Floor => (format!("⌊{}⌋", arg(0).0), 3),
            Op::Remainder => (format!("{} mod {}", at(0, 2), at(1, 2)), 1),
            Op::Choose => (format!("C({}, {})", arg(0).0, arg(1).0), 3),
            Op::Factorial => (format!("{}!", at(0, 4)), 3),
            Op::Pack(Pack::Complex) => {
                let im = arg(1).0;
                let re = arg(0).0;
                match im.strip_prefix('−') {
                    Some(rest) => (format!("{re} − {rest}i"), 0),
                    None => (format!("{re} + {im}i"), 0),
                }
            }
            Op::Pack(Pack::Vector) => {
                let xs: Vec<String> = (0..n.args.len()).map(|k| arg(k).0).collect();
                (format!("({})", xs.join(", ")), 4)
            }
            Op::Pack(Pack::Matrix(r)) => {
                let c = n.args.len() / r.max(1);
                let rows: Vec<String> = (0..r)
                    .map(|i| {
                        (0..c)
                            .map(|j| arg(i * c + j).0)
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .collect();
                (format!("[{}]", rows.join("; ")), 4)
            }
            Op::Partial(k) => {
                let x = self.axis_name(k);
                (format!("∂{}/∂{x}", at(1, 3)), 1)
            }
            Op::Solve(k, method) => {
                let x = self.axis_name(k);
                let from = match method {
                    Method::Newton => format!("from {}", at(1, 3)),
                    Method::Bisection => format!("in {}..{}", at(1, 3), at(2, 3)),
                };
                (format!("{x}: {} = 0 {from}", at(0, 1)), 0)
            }
            Op::Limit(k, far) => {
                let x = self.axis_name(k);
                let to = if far { "∞".to_owned() } else { at(1, 3) };
                (format!("lim {x}→{to} {}", at(0, 1)), 0)
            }
            Op::Definite(k) => {
                let x = self.axis_name(k);
                (format!("∫{}..{} {} d{x}", at(1, 3), at(2, 3), at(0, 2)), 0)
            }
            Op::Integral => (format!("∫{} dt", at(0, 3)), 3),
            Op::Iterate => (format!("{} after {} steps", at(1, 3), at(0, 3)), 0),
            Op::Series => (format!("Σ k=1..{} {}", at(0, 3), at(1, 2)), 0),
        }
    }

    /// Where each node's inputs sit in the state a shader reads: the time, the parameters,
    /// the integrals' values and the parts' weights, from `base` on.
    pub fn slots(&self, base: usize, params: usize) -> Slots {
        let mut next = base + 1 + params;
        let mut state = vec![None; self.nodes.len()];
        let mut weight = vec![None; self.nodes.len()];
        for (i, n) in self.nodes.iter().enumerate() {
            if n.op == Op::Integral
                && let Some(s) = state.get_mut(i)
            {
                *s = Some(next);
                next += 1;
            }
        }
        for (i, n) in self.nodes.iter().enumerate() {
            if n.part.is_some()
                && !matches!(n.op, Op::Integral | Op::Hold)
                && let Some(s) = weight.get_mut(i)
            {
                *s = Some(next);
                next += 1;
            }
        }
        Slots {
            time: base,
            params: base + 1,
            state,
            weight,
            end: next,
        }
    }

    /// The state a shader built by [`Form::wgsl`] reads, written at its slots.
    pub fn pack(&self, slots: &Slots, at: &At, out: &mut Vec<f32>) {
        let mut put = |i: usize, v: f64| {
            if out.len() <= i {
                out.resize(i + 1, 0.);
            }
            if let Some(s) = out.get_mut(i) {
                *s = v as f32;
            }
        };
        put(slots.time, at.t);
        for (k, v) in at.params.iter().enumerate() {
            put(slots.params + k, *v);
        }
        for (i, s) in slots.state.iter().enumerate() {
            if let Some(s) = s {
                put(*s, get(at.state, i));
            }
        }
        for (i, s) in slots.weight.iter().enumerate() {
            if let Some(s) = s {
                put(*s, at.weight.get(i).copied().unwrap_or(1.));
            }
        }
    }

    /// A WGSL function `fn NAME(p: vec3<f32>) -> vec4<f32>` giving node `root`'s value and
    /// its gradient at `p`, reading the time, parameters, integrals and weights through
    /// `D(i)` at `slots`. One `let` per node; every node `root` is made of, nothing else.
    pub fn wgsl(&self, name: &str, root: usize, slots: &Slots) -> String {
        let mut body = String::new();
        // The functions a definite integral calls, each its integrand's, before this one.
        let mut helpers = String::new();
        let used = self.below(root);
        let v = |i: usize| format!("v{i}");
        let g = |i: usize| format!("g{i}");
        let zero = "vec3<f32>(0.0)";
        for &i in &used {
            let Some(n) = self.nodes.get(i) else { continue };
            let a = |k: usize| n.args.get(k).copied().unwrap_or(i);
            let (x, gr): (String, String) = match n.op {
                Op::Const(c) => (format!("{:?}", c as f32), zero.into()),
                Op::Param(p) => (format!("D({})", slots.params + p), zero.into()),
                Op::Time => (format!("D({})", slots.time), zero.into()),
                Op::Axis(k) => (
                    ["p.x", "p.y", "p.z"]
                        .get(k)
                        .copied()
                        .unwrap_or("p.z")
                        .into(),
                    [
                        "vec3<f32>(1.0, 0.0, 0.0)",
                        "vec3<f32>(0.0, 1.0, 0.0)",
                        "vec3<f32>(0.0, 0.0, 1.0)",
                    ]
                    .get(k)
                    .copied()
                    .unwrap_or(zero)
                    .into(),
                ),
                Op::Sum if n.args.is_empty() => ("0.0".into(), zero.into()),
                Op::Sum => (
                    n.args.iter().map(|&j| v(j)).collect::<Vec<_>>().join(" + "),
                    n.args.iter().map(|&j| g(j)).collect::<Vec<_>>().join(" + "),
                ),
                Op::Product if n.args.is_empty() => ("1.0".into(), zero.into()),
                Op::Product => {
                    let x = n.args.iter().map(|&j| v(j)).collect::<Vec<_>>().join(" * ");
                    // d(Π) = Σ_k (Π_{j≠k} v_j) g_k
                    let gr = (0..n.args.len())
                        .map(|k| {
                            let others: Vec<String> = n
                                .args
                                .iter()
                                .enumerate()
                                .filter(|(m, _)| *m != k)
                                .map(|(_, &j)| v(j))
                                .collect();
                            let gk = n.args.get(k).map_or(zero.to_owned(), |&j| g(j));
                            if others.is_empty() {
                                gk
                            } else {
                                format!("({}) * {gk}", others.join(" * "))
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" + ");
                    (x, gr)
                }
                Op::Difference => (
                    format!("{} - {}", v(a(0)), v(a(1))),
                    format!("{} - {}", g(a(0)), g(a(1))),
                ),
                Op::Quotient => (
                    format!("{} / {}", v(a(0)), v(a(1))),
                    format!(
                        "({} * {} - {} * {}) / ({} * {})",
                        g(a(0)),
                        v(a(1)),
                        g(a(1)),
                        v(a(0)),
                        v(a(1)),
                        v(a(1))
                    ),
                ),
                Op::Neg => (format!("-{}", v(a(0))), format!("-{}", g(a(0)))),
                Op::Sin => (
                    format!("sin({})", v(a(0))),
                    format!("cos({}) * {}", v(a(0)), g(a(0))),
                ),
                Op::Cos => (
                    format!("cos({})", v(a(0))),
                    format!("-sin({}) * {}", v(a(0)), g(a(0))),
                ),
                Op::Exp => (
                    format!("exp({})", v(a(0))),
                    format!("exp({}) * {}", v(a(0)), g(a(0))),
                ),
                Op::Ln => (
                    format!("log(max({}, 1e-30))", v(a(0))),
                    format!("{} / max({}, 1e-30)", g(a(0)), v(a(0))),
                ),
                Op::Sqrt => (
                    format!("sqrt(max({}, 0.0))", v(a(0))),
                    format!(
                        "{} * (0.5 / max(sqrt(max({}, 0.0)), 1e-20))",
                        g(a(0)),
                        v(a(0))
                    ),
                ),
                Op::Square => (
                    format!("{0} * {0}", v(a(0))),
                    format!("(2.0 * {}) * {}", v(a(0)), g(a(0))),
                ),
                // WGSL's pow is for x ≥ 0: a whole power of a negative takes its sign back.
                Op::Pow => {
                    let spow = |x: String, y: String| {
                        format!(
                            "select(select(select(pow(abs({x}), {y}), pow(abs({x}), {y}) * (1.0 - 4.0 * abs(fract({y} * 0.5))), {x} < 0.0), 0.0, {x} == 0.0 && {y} > 0.0), 1.0, {y} == 0.0)"
                        )
                    };
                    let (x, y) = (v(a(0)), v(a(1)));
                    (
                        spow(x.clone(), y.clone()),
                        format!(
                            "select(0.0, {y} * {}, {y} != 0.0) * {} + select(0.0, {} * log(max({x}, 1e-30)), {x} > 0.0) * {}",
                            spow(x.clone(), format!("({y} - 1.0)")),
                            g(a(0)),
                            spow(x.clone(), y.clone()),
                            g(a(1))
                        ),
                    )
                }
                Op::Abs => (
                    format!("abs({})", v(a(0))),
                    format!("sign({}) * {}", v(a(0)), g(a(0))),
                ),
                Op::Atan2 => (
                    format!("atan2({}, {})", v(a(0)), v(a(1))),
                    format!(
                        "({1} * {2} - {0} * {3}) / max({0} * {0} + {1} * {1}, 1e-30)",
                        v(a(0)),
                        v(a(1)),
                        g(a(0)),
                        g(a(1))
                    ),
                ),
                Op::Floor => (format!("floor({})", v(a(0))), zero.into()),
                Op::Remainder => {
                    let (x, y) = (v(a(0)), v(a(1)));
                    let q = format!("select(floor({x} / {y}), 0.0, {y} == 0.0)");
                    (
                        format!("{x} - {y} * {q}"),
                        format!("{} - {q} * {}", g(a(0)), g(a(1))),
                    )
                }
                // A product of k factors, its slope in r by the product rule, as the CPU's.
                Op::Choose => {
                    let _ = writeln!(
                        body,
                        "    var c{i} = 1.0;\n    var d{i} = 0.0;\n    for (var j = 0.0; j < min(max(round({1}), 0.0), 64.0); j += 1.0) {{\n        d{i} = (d{i} * ({0} - j) + c{i}) / (j + 1.0);\n        c{i} = c{i} * ({0} - j) / (j + 1.0);\n    }}",
                        v(a(0)),
                        v(a(1))
                    );
                    (format!("c{i}"), format!("d{i} * {}", g(a(0))))
                }
                Op::Factorial => {
                    let _ = writeln!(
                        body,
                        "    var c{i} = 1.0;\n    for (var j = 2.0; j <= min(round({}), 40.0); j += 1.0) {{\n        c{i} = c{i} * j;\n    }}",
                        v(a(0))
                    );
                    (format!("c{i}"), zero.into())
                }
                // The CPU's rule: DEFINITE_PANELS pieces, three Gauss points in each.
                Op::Definite(k) => {
                    let f = format!("{name}_d{i}");
                    helpers.push_str(&self.wgsl(&f, a(0), slots));
                    let c = ["x", "y", "z"].get(k).copied().unwrap_or("z");
                    let (lo, hi) = (v(a(1)), v(a(2)));
                    let _ = writeln!(
                        body,
                        "    var s{i} = 0.0;\n    var sg{i} = vec3<f32>(0.0);\n    let h{i} = ({hi} - {lo}) / {n}.0;\n    for (var j = 0.0; j < {n}.0; j += 1.0) {{\n        for (var m = 0; m < 3; m += 1) {{\n            let u = select(select(0.0, -0.7745966692414834, m == 0), 0.7745966692414834, m == 2);\n            let wt = select(0.8888888888888888, 0.5555555555555556, m != 1);\n            var q = p;\n            q.{c} = {lo} + h{i} * (j + 0.5 + 0.5 * u);\n            let r = {f}(q);\n            s{i} += wt * r.x;\n            sg{i} += wt * r.yzw;\n        }}\n    }}\n    s{i} *= 0.5 * h{i};\n    sg{i} *= 0.5 * h{i};\n    sg{i}.{c} = 0.0;\n    var qa{i} = p;\n    qa{i}.{c} = {lo};\n    var qb{i} = p;\n    qb{i}.{c} = {hi};",
                        n = DEFINITE_PANELS
                    );
                    (
                        format!("s{i}"),
                        format!(
                            "sg{i} + {f}(qb{i}).x * {} - {f}(qa{i}).x * {}",
                            g(a(2)),
                            g(a(1))
                        ),
                    )
                }
                // The CPU's steps, g and its slope from its own function.
                Op::Solve(k, method) => {
                    let f = format!("{name}_r{i}");
                    helpers.push_str(&self.wgsl(&f, a(0), slots));
                    let c = ["x", "y", "z"].get(k).copied().unwrap_or("z");
                    let given = match method {
                        Method::Newton => 2,
                        Method::Bisection => 3,
                    };
                    let steps = n.args.get(given).map_or(format!("{SOLVE_STEPS}.0"), |&j| {
                        format!("clamp(round({}), 0.0, 200.0)", v(j))
                    });
                    let step = match method {
                        Method::Newton => format!(
                            "    var x{i} = {x0};\n    for (var j = 0.0; j < {steps}; j += 1.0) {{\n        var q = p;\n        q.{c} = x{i};\n        let r = {f}(q);\n        if (r.x == 0.0 || r.{s} == 0.0) {{ break; }}\n        x{i} = x{i} - r.x / r.{s};\n    }}",
                            x0 = v(a(1)),
                            s = ["y", "z", "w"].get(k).copied().unwrap_or("w"),
                        ),
                        Method::Bisection => format!(
                            "    var lo{i} = {lo};\n    var hi{i} = {hi};\n    var ql{i} = p;\n    ql{i}.{c} = lo{i};\n    var ylo{i} = {f}(ql{i}).x;\n    for (var j = 0.0; j < {steps}; j += 1.0) {{\n        let m = 0.5 * (lo{i} + hi{i});\n        var q = p;\n        q.{c} = m;\n        let ym = {f}(q).x;\n        if (ym == 0.0) {{ lo{i} = m; hi{i} = m; break; }}\n        if ((ym < 0.0) == (ylo{i} < 0.0)) {{ lo{i} = m; ylo{i} = ym; }} else {{ hi{i} = m; }}\n    }}\n    var x{i} = 0.5 * (lo{i} + hi{i});",
                            lo = v(a(1)),
                            hi = v(a(2)),
                        ),
                    };
                    let _ = writeln!(
                        body,
                        "{step}\n    var qr{i} = p;\n    qr{i}.{c} = x{i};\n    var gr{i} = {f}(qr{i}).yzw;\n    var sr{i} = gr{i}.{c};\n    gr{i}.{c} = 0.0;\n    gr{i} = select(vec3<f32>(0.0), -gr{i} / sr{i}, sr{i} != 0.0);"
                    );
                    (format!("x{i}"), format!("gr{i}"))
                }
                Op::Partial(_) => (v(a(0)), g(a(0))),
                Op::Pack(_) if n.args.is_empty() => ("0.0".into(), zero.into()),
                Op::Pack(_) => {
                    let s = n
                        .args
                        .iter()
                        .map(|&j| format!("{0} * {0}", v(j)))
                        .collect::<Vec<_>>()
                        .join(" + ");
                    let gs = n
                        .args
                        .iter()
                        .map(|&j| format!("{} * {}", v(j), g(j)))
                        .collect::<Vec<_>>()
                        .join(" + ");
                    (
                        format!("sqrt({s})"),
                        format!("({gs}) / max(sqrt({s}), 1e-30)"),
                    )
                }
                Op::Index | Op::Site | Op::Place(_) => ("1.0".into(), zero.into()),
                Op::Limit(..)
                | Op::Neighbour(..)
                | Op::Item(..)
                | Op::Draw
                | Op::Less
                | Op::Hold
                | Op::Gather(_)
                | Op::Partner
                | Op::Other => ("0.0".into(), zero.into()),
                Op::Series => (v(a(1)), g(a(1))),
                Op::Prev => ("0.0".into(), zero.into()),
                Op::Iterate => (v(a(2)), g(a(2))),
                Op::Integral => (
                    slots
                        .state
                        .get(i)
                        .copied()
                        .flatten()
                        .map_or("0.0".into(), |s| format!("D({s})")),
                    zero.into(),
                ),
            };
            let _ = writeln!(body, "    var {} = {x};", v(i));
            let _ = writeln!(body, "    var {} = {gr};", g(i));
            if let (Some(p), Some(Some(s))) = (n.part, slots.weight.get(i)) {
                let _ = writeln!(
                    body,
                    "    {0} = mix({1:?}, {0}, D({s}));\n    {2} = {2} * D({s});",
                    v(i),
                    p.neutral as f32,
                    g(i)
                );
            }
        }
        format!(
            "{helpers}fn {name}(p: vec3<f32>) -> vec4<f32> {{\n{body}    return vec4<f32>({}, {});\n}}\n",
            v(root),
            g(root)
        )
    }
}

/// Where a form's inputs sit in a shader's state (see [`Form::slots`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Slots {
    pub time: usize,
    pub params: usize,
    pub state: Vec<Option<usize>>,
    pub weight: Vec<Option<usize>>,
    /// The first slot after these.
    pub end: usize,
}

/// An integer in superscript digits: −4 as ⁻⁴.
pub fn superscript(e: i32) -> String {
    e.to_string()
        .chars()
        .map(|c| match c {
            '-' => '⁻',
            '0' => '⁰',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            _ => '⁹',
        })
        .collect()
}

/// A whole number in subscript digits: 12 as ₁₂.
pub fn subscript(k: usize) -> String {
    const DIGITS: [char; 10] = ['₀', '₁', '₂', '₃', '₄', '₅', '₆', '₇', '₈', '₉'];
    let digit = |c: char| c.to_digit(10).and_then(|d| DIGITS.get(d as usize)).copied();
    k.to_string().chars().filter_map(digit).collect()
}

/// Whether a name is written as a formula: an operator outside its brackets (`xⁿ − aⁿ`, not
/// `x(n+1)` nor `mean share`).
fn written_as_formula(name: &str) -> bool {
    let mut depth = 0i32;
    name.chars().any(|c| {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ => {}
        }
        depth == 0 && matches!(c, '+' | '−' | '·' | '/')
    })
}

/// `c` raised, where the fonts have it: digits, n, i and the signs.
fn raised(c: char) -> Option<char> {
    Some(match c {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        'n' => 'ⁿ',
        'i' => 'ⁱ',
        '−' | '-' => '⁻',
        '+' => '⁺',
        _ => return None,
    })
}

/// A number in a few figures, as the formula prints it.
pub fn short(v: f64) -> String {
    if v.abs() >= 1e4 || (v != 0. && v.abs() < 1e-3) {
        let e = v.abs().log10().floor() as i32;
        let m = v / 10f64.powi(e);
        let power = format!("10{}", superscript(e));
        return if (m - 1.).abs() < 1e-9 {
            power
        } else {
            format!("{}×{power}", short(m))
        };
    }
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if let Some(rest) = s.strip_prefix('-') {
        format!("−{rest}")
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests;
