//! The form builder with units: every node a [`N`] of its dimension, so a formula whose
//! dimensions do not fit does not compile. `m * a` of a mass and an acceleration is a force;
//! a length added to a time is refused by the compiler. Each node also holds the unit the
//! types left (its [`Measure`]), which [`Form::check_units`] recomputes from the formulas
//! when the form is run.
//!
//! The units themselves (the metre, the newton) are physics's; here a pure number stands in:
//!
//! ```
//! use universe_core::algebra::Build;
//! use universe_core::units::{One, Pure};
//! let b = Build::<Pure>::new();
//! let x = b.param::<Pure>(0, "x");
//! let y: universe_core::algebra::N<One> = x * x + x;
//! b.name::<Pure>(y, "y");
//! assert_eq!(b.finish().check_units(), Ok(()));
//! ```

use super::{Form, Op, Pack, Stat};
use crate::units::{Dimension, Measure, One, Per, Root, Times, Unit};
use std::cell::RefCell;
use std::marker::PhantomData;

/// A letter of a form with the unit it is read in: the one name a lens builds a node under
/// ([`Build::param_as`], [`Build::named`] …) and reads it back by ([`super::Run::q`]), so the
/// quantity a row reads from a running form is in the unit the form was built with, checked
/// by the compiler:
///
/// ```
/// use universe_core::algebra::{Algebra, Build, Letter};
/// use universe_core::units::{Pure, Q};
/// const X: Letter<Pure> = Letter::new("x");
/// const Y: Letter<Pure> = Letter::new("y");
/// let b = Build::<Pure>::new();
/// let x = b.param_as(0, X);
/// b.named(x * x, Y);
/// let run = universe_core::algebra::Run::new(b.finish(), &[3.], universe_core::step!(1e-3));
/// let y: Q<Pure> = run.q(Y);
/// assert_eq!(y.value(), 9.);
/// ```
///
/// A letter of one dimension cannot name a node of another:
///
/// ```compile_fail
/// use universe_core::algebra::{Build, Letter};
/// use universe_core::units::{Exp, P1, Pure, Si, Z};
/// const L: Letter<Si<Exp<P1, Z, Z, Z, Z, Z, Z>>> = Letter::new("L");
/// let b = Build::<Pure>::new();
/// let n = b.number(2.);
/// b.named(n, L);
/// ```
#[derive(Debug)]
pub struct Letter<U> {
    pub name: &'static str,
    unit: PhantomData<U>,
}

impl<U> Clone for Letter<U> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<U> Copy for Letter<U> {}

impl<U: Unit> Letter<U> {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            unit: PhantomData,
        }
    }
    /// The place on the stage where the node it names is at work ([`super::places`]).
    pub const fn at(self, at: [f32; 2]) -> super::Spot {
        super::Spot {
            name: self.name,
            at,
        }
    }
}

/// A form being built, whose time is measured in `T`.
pub struct Build<T: Unit> {
    pub(super) form: RefCell<Form>,
    time: PhantomData<T>,
}

/// A node of the form being built, of dimension `D`.
pub struct N<'b, D> {
    pub(super) form: &'b RefCell<Form>,
    pub id: usize,
    dim: PhantomData<D>,
}

impl<D> Clone for N<'_, D> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<D> Copy for N<'_, D> {}

impl<'b, D> N<'b, D> {
    /// The handle of node `id` of `form`, typed `D` (the node is neither made nor checked).
    pub(super) fn at(form: &'b RefCell<Form>, id: usize) -> Self {
        Self {
            form,
            id,
            dim: PhantomData,
        }
    }
}

impl<T: Unit> Default for Build<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Unit> Build<T> {
    #[track_caller]
    pub fn new() -> Self {
        let mut f = Form::new();
        f.time = T::MEASURE;
        Self {
            form: RefCell::new(f),
            time: PhantomData,
        }
    }
    /// The node named `name` of the form built so far, when it is read in `U` (checked as
    /// the program runs: a part built elsewhere into this form is wired to by its names).
    #[track_caller]
    pub fn find<U: Unit>(&self, name: &str) -> Option<N<'_, U::D>> {
        let f = self.form.borrow();
        let id = f.named(name)?;
        let unit = f.nodes.get(id)?.unit;
        (unit.same(U::MEASURE) && unit.kind.fits(U::KIND)).then_some(N::at(&self.form, id))
    }
    /// Lens `key`'s own law built into this form by `law` (the entry's body): marks inside it
    /// other than `key`'s own are dropped (its own parts are its, not the caller's switches),
    /// and its inner steps get no cards of their own (the result's card stands for them).
    ///
    /// ```
    /// use universe_core::algebra::Build;
    /// use universe_core::units::Pure;
    /// let b = Build::<Pure>::new();
    /// let x = b.number(3.);
    /// let sq = b.entry("fixture-square", || {
    ///     let inner = b.entry("fixture-twice", || {
    ///         let t = x + x;
    ///         b.mark(t, "twice", 0., Some("fixture-twice"));
    ///         t
    ///     });
    ///     let s = inner * x;
    ///     b.mark(s, "the square", 0., Some("fixture-square"));
    ///     s
    /// }).id;
    /// let f = b.finish();
    /// assert_eq!(f.quiet.len(), 1, "the inner step x + x is quiet");
    /// let marked: Vec<_> = f.nodes.iter().filter_map(|n| n.part.and_then(|p| p.lens)).collect();
    /// assert_eq!(marked, ["fixture-square"]);
    /// assert!(!f.quiet.contains(&sq) && f.entering.is_empty());
    /// ```
    pub fn entry<R: Given>(&self, key: &'static str, law: impl FnOnce() -> R) -> R {
        self.form.borrow_mut().enter(key);
        let out = law();
        let mut keep = Vec::new();
        out.nodes(&mut keep);
        self.form.borrow_mut().leave(&keep);
        out
    }
    /// A part that is one node: `law` entered as the lens `key` ([`Build::entry`]) and its
    /// node marked that part, `name`, with its neutral value ([`Build::mark`]), where `part`
    /// is called (marked after the entry closes: a closure would not pass the caller on).
    #[track_caller]
    pub fn part<'b, D>(
        &'b self,
        key: &'static str,
        name: &'static str,
        neutral: f64,
        law: impl FnOnce() -> N<'b, D>,
    ) -> N<'b, D> {
        let n = self.entry(key, law);
        self.mark(n, name, neutral, Some(key));
        n
    }
    /// The form, built.
    #[track_caller]
    pub fn finish(self) -> Form {
        self.form.into_inner()
    }
    /// The form as it is so far, for what has no units (lattices, ensembles, quiet cards).
    #[track_caller]
    pub fn with<R>(&self, f: impl FnOnce(&mut Form) -> R) -> R {
        f(&mut self.form.borrow_mut())
    }
    #[track_caller]
    fn node<D: Dimension>(&self, op: Op, args: &[usize], scale: f64) -> N<'_, D> {
        let mut f = self.form.borrow_mut();
        let id = f.op(op, args);
        if let Some(n) = f.nodes.get_mut(id) {
            n.unit = Measure::unnamed(D::DIM, scale);
        }
        N::at(&self.form, id)
    }
    #[track_caller]
    fn scale(&self, i: usize) -> f64 {
        self.form.borrow().nodes.get(i).map_or(1., |n| n.unit.scale)
    }
    /// A node in the unit `U`, named.
    #[track_caller]
    fn leaf<U: Unit>(&self, op: Op, name: &'static str) -> N<'_, U::D> {
        let n = self.node::<U::D>(op, &[], U::SCALE);
        self.name::<U>(n, name)
    }
    /// Give node `n` its name and the unit `U` it is read in (its dimension checked by the
    /// compiler). Where `n` is held in another size of that dimension (a quantity of sliders
    /// in kilo-ohms read in ohms), the named node is `n` times the number that converts it,
    /// a [`Build::convert`] no formula prints. A given or kept value (a slider, a number, an
    /// integral) is read in `U` as it is.
    #[track_caller]
    pub fn name<U: Unit>(&self, n: N<'_, U::D>, name: &'static str) -> N<'_, U::D> {
        let s = self.scale(n.id);
        let given = self.form.borrow().nodes.get(n.id).is_none_or(|x| {
            matches!(
                x.op,
                Op::Const(_)
                    | Op::Param(_)
                    | Op::Time
                    | Op::Axis(_)
                    | Op::Integral
                    | Op::Hold
                    | Op::Series
                    | Op::Iterate
                    | Op::Draw
                    | Op::Index
                    | Op::Site
                    | Op::Place(_)
                    | Op::Prev
                    | Op::Item(..)
                    | Op::Partner
            )
        });
        let id = if !given && s.is_finite() && s != 0. && ((s - U::SCALE) / U::SCALE).abs() > 1e-12
        {
            let by = self.convert(s / U::SCALE);
            self.form.borrow_mut().op(Op::Product, &[n.id, by.id])
        } else {
            n.id
        };
        let mut f = self.form.borrow_mut();
        if let Some(node) = f.nodes.get_mut(id) {
            node.name = name;
            node.unit = U::MEASURE;
        }
        N::at(&self.form, id)
    }
    /// Name node `n` by the letter `l`, in its unit.
    #[track_caller]
    pub fn named<U: Unit>(&self, n: N<'_, U::D>, l: Letter<U>) -> N<'_, U::D> {
        self.name::<U>(n, l.name)
    }
    /// The lens's parameter at `i`, named by the letter `l`.
    #[track_caller]
    pub fn param_as<U: Unit>(&self, i: usize, l: Letter<U>) -> N<'_, U::D> {
        self.param::<U>(i, l.name)
    }
    /// The lens's slider `s`, named by the letter `l` of the same unit (a slider in grams
    /// cannot be read as a letter in kilograms).
    #[track_caller]
    pub fn slider<U: crate::units::Named>(&self, s: crate::Slider<U>, l: Letter<U>) -> N<'_, U::D> {
        self.param::<U>(s.index, l.name)
    }
    /// A fixed number named by the letter `l`.
    #[track_caller]
    pub fn constant_as<U: Unit>(&self, v: f64, l: Letter<U>) -> N<'_, U::D> {
        self.constant::<U>(v, l.name)
    }
    /// An integral from 0 named by the letter `l`; feed it with [`Build::feed`].
    #[track_caller]
    pub fn integral_as<U: Unit>(&self, l: Letter<U>) -> N<'_, U::D> {
        let x = self.integral::<U>(None);
        self.named(x, l)
    }
    /// The lens's parameter at `i`, in `U`.
    #[track_caller]
    pub fn param<U: Unit>(&self, i: usize, name: &'static str) -> N<'_, U::D> {
        self.leaf::<U>(Op::Param(i), name)
    }
    /// A fixed number in `U`, named.
    #[track_caller]
    pub fn constant<U: Unit>(&self, v: f64, name: &'static str) -> N<'_, U::D> {
        self.leaf::<U>(Op::Const(v), name)
    }
    /// Zero, of dimension `D`.
    #[track_caller]
    pub fn zero<D: Dimension>(&self) -> N<'_, D> {
        self.node::<D>(Op::Const(0.), &[], 1.)
    }
    /// A pure number.
    #[track_caller]
    pub fn number(&self, v: f64) -> N<'_, One> {
        self.node::<One>(Op::Const(v), &[], 1.)
    }
    /// The time, named t, in the form's unit of time.
    #[track_caller]
    pub fn t(&self) -> N<'_, T::D> {
        self.leaf::<T>(Op::Time, "t")
    }
    /// A coordinate of the point a field is evaluated at, in `U`.
    #[track_caller]
    pub fn axis<U: Unit>(&self, a: usize) -> N<'_, U::D> {
        self.node::<U::D>(Op::Axis(a.min(2)), &[], U::SCALE)
    }
    /// An integral read in `U`, from `start` or 0; feed it with [`Build::feed`].
    #[track_caller]
    pub fn integral<U: Unit>(&self, start: Option<N<'_, U::D>>) -> N<'_, U::D> {
        let id = self.form.borrow_mut().integral(start.map(|s| s.id));
        if let Some(n) = self.form.borrow_mut().nodes.get_mut(id) {
            n.unit = U::MEASURE;
        }
        N::at(&self.form, id)
    }
    /// Feed the integral `x` with its rate: the rate times the time is what `x` is.
    #[track_caller]
    pub fn feed<D, R>(&self, x: N<'_, D>, rate: N<'_, R>)
    where
        R: Times<T::D, Out = D>,
    {
        self.form.borrow_mut().feed(x.id, rate.id);
    }
    /// A point on a scale with a zero of its own (θ in °C) read as how far it lies above
    /// that zero, a quantity of the dimension's own (a difference of kelvin's size): what a law
    /// adds to where the zero lies, T = θ + 273.15 K. The node is the same; only its type
    /// changes, so the law is written out where it is used.
    #[track_caller]
    pub fn above_zero<D: crate::units::Whole>(
        &self,
        x: N<'_, crate::units::Shifted<D>>,
    ) -> N<'_, D> {
        N::at(&self.form, x.id)
    }
    /// The number k of the term a series adds (from 1), named k.
    #[track_caller]
    pub fn index(&self) -> N<'_, One> {
        let n = self.node::<One>(Op::Index, &[], 1.);
        self.name::<crate::units::Pure>(n, "k")
    }
    /// The term xₙ a step of [`Build::iterate`] reads, in `U`, named by the letter `l`.
    #[track_caller]
    pub fn prev<U: Unit>(&self, l: Letter<U>) -> N<'_, U::D> {
        self.leaf::<U>(Op::Prev, l.name)
    }
    /// xₙ after `count` steps x_{n+1} = `next` (made of [`Build::prev`]) from `start`.
    #[track_caller]
    pub fn iterate<D: Dimension>(
        &self,
        count: N<'_, One>,
        next: N<'_, D>,
        start: N<'_, D>,
    ) -> N<'_, D> {
        let s = self.scale(start.id);
        self.node::<D>(Op::Iterate, &[count.id, next.id, start.id], s)
    }
    /// Σ_{k=1}^{count} `term`, `term` made of [`Build::index`]; in the term's unit.
    #[track_caller]
    pub fn series<D: Dimension>(&self, count: N<'_, One>, term: N<'_, D>) -> N<'_, D> {
        let s = self.scale(term.id);
        self.node::<D>(Op::Series, &[count.id, term.id], s)
    }
    /// The item numbered by the index of a series from the lens's parameters, from `first`
    /// every `stride`, in `U`, named by the letter `l`.
    #[track_caller]
    pub fn item<U: Unit>(&self, first: usize, stride: usize, l: Letter<U>) -> N<'_, U::D> {
        self.leaf::<U>(Op::Item(first, stride), l.name)
    }
    /// The discrete Fourier transform at the frequency `m` of the `n` values `term` gives
    /// as a series reads it: its real and imaginary parts, in the term's unit.
    #[track_caller]
    pub fn transform<'b, D: Dimension>(
        &'b self,
        term: N<'b, D>,
        n: N<'b, One>,
        m: N<'b, One>,
    ) -> [N<'b, D>; 2] {
        let [re, im, _] = self.form.borrow_mut().transform(term.id, n.id, m.id);
        [re, im].map(|id| N::at(&self.form, id))
    }
    /// An ensemble of `n` members of this form, met every `tick`.
    #[track_caller]
    pub fn many(&self, n: usize, tick: crate::Step) {
        self.form.borrow_mut().many(n, tick);
    }
    /// A lattice of `n` copies of this form, each with its two neighbours.
    #[track_caller]
    pub fn lattice(&self, n: usize) {
        self.form.borrow_mut().lattice(n);
    }
    /// A grid of `cols` by `rows` copies of this form, each with its four neighbours.
    #[track_caller]
    pub fn grid(&self, cols: usize, rows: usize) {
        self.form.borrow_mut().grid(cols, rows);
    }
    /// A sum of quantities of one dimension, as one node.
    #[track_caller]
    pub fn sum<D: Dimension>(&self, xs: &[N<'_, D>]) -> N<'_, D> {
        let ids: Vec<usize> = xs.iter().map(|x| x.id).collect();
        let scale = ids.first().map_or(1., |&i| self.scale(i));
        self.node::<D>(Op::Sum, &ids, scale)
    }
    /// A number that changes the size a quantity is written in, not the quantity: `v` of
    /// one unit makes one of another (1000 makes kilo-ohms ohms), so what it multiplies keeps
    /// its value in SI.
    #[track_caller]
    pub fn convert(&self, v: f64) -> N<'_, One> {
        let scale = if v != 0. && v.is_finite() { 1. / v } else { 1. };
        let n = self.node::<One>(Op::Const(v), &[], scale);
        if let Some(node) = self.form.borrow_mut().nodes.get_mut(n.id) {
            node.conversion = true;
        }
        n
    }
    /// A held value of an ensemble in `U`, from `start` or 0; give its next value with
    /// [`Build::next`].
    #[track_caller]
    pub fn hold<U: Unit>(&self, start: Option<N<'_, U::D>>, name: &'static str) -> N<'_, U::D> {
        let id = self.form.borrow_mut().hold(start.map(|s| s.id), name);
        if let Some(n) = self.form.borrow_mut().nodes.get_mut(id) {
            n.unit = U::MEASURE;
        }
        N::at(&self.form, id)
    }
    /// Give the held value `x` its next value, of its own dimension.
    #[track_caller]
    pub fn next<D>(&self, x: N<'_, D>, next: N<'_, D>) {
        self.form.borrow_mut().feed(x.id, next.id);
    }
    /// The number of the member this one meets this tick.
    #[track_caller]
    pub fn partner(&self) -> N<'_, One> {
        let id = self.form.borrow_mut().partner();
        N::at(&self.form, id)
    }
    /// The held `of` as it is in the member numbered `who`, named.
    #[track_caller]
    pub fn other<D>(&self, of: N<'_, D>, who: N<'_, One>, name: &'static str) -> N<'_, D> {
        let id = self.form.borrow_mut().other(of.id, who.id, name);
        N::at(&self.form, id)
    }
    /// A product of two, as one node.
    #[track_caller]
    pub fn mul<A, B>(&self, a: N<'_, A>, b: N<'_, B>) -> N<'_, <A as Times<B>>::Out>
    where
        A: Times<B>,
    {
        let s = self.scale(a.id) * self.scale(b.id);
        self.node(Op::Product, &[a.id, b.id], s)
    }
    /// A product of three, as one node.
    #[allow(clippy::type_complexity)]
    #[track_caller]
    pub fn mul3<A, B, C>(
        &self,
        a: N<'_, A>,
        b: N<'_, B>,
        c: N<'_, C>,
    ) -> N<'_, <<A as Times<B>>::Out as Times<C>>::Out>
    where
        A: Times<B>,
        <A as Times<B>>::Out: Times<C>,
    {
        let s = self.scale(a.id) * self.scale(b.id) * self.scale(c.id);
        self.node(Op::Product, &[a.id, b.id, c.id], s)
    }
    /// A product of four, as one node.
    #[allow(clippy::type_complexity)]
    #[track_caller]
    pub fn mul4<A, B, C, E>(
        &self,
        a: N<'_, A>,
        b: N<'_, B>,
        c: N<'_, C>,
        e: N<'_, E>,
    ) -> N<'_, <<<A as Times<B>>::Out as Times<C>>::Out as Times<E>>::Out>
    where
        A: Times<B>,
        <A as Times<B>>::Out: Times<C>,
        <<A as Times<B>>::Out as Times<C>>::Out: Times<E>,
    {
        let ids = [a.id, b.id, c.id, e.id];
        let s = ids.iter().map(|&i| self.scale(i)).product();
        self.node(Op::Product, &ids, s)
    }
    /// A product of a quantity and pure numbers, as one node.
    #[track_caller]
    pub fn scaled<D: Dimension>(&self, x: N<'_, D>, by: &[N<'_, One>]) -> N<'_, D> {
        let ids: Vec<usize> = std::iter::once(x.id)
            .chain(by.iter().map(|b| b.id))
            .collect();
        let s = ids.iter().map(|&i| self.scale(i)).product();
        self.node::<D>(Op::Product, &ids, s)
    }
    #[track_caller]
    pub fn sin(&self, a: N<'_, One>) -> N<'_, One> {
        self.node(Op::Sin, &[a.id], 1.)
    }
    #[track_caller]
    pub fn cos(&self, a: N<'_, One>) -> N<'_, One> {
        self.node(Op::Cos, &[a.id], 1.)
    }
    #[track_caller]
    pub fn exp(&self, a: N<'_, One>) -> N<'_, One> {
        self.node(Op::Exp, &[a.id], 1.)
    }
    #[track_caller]
    pub fn ln(&self, a: N<'_, One>) -> N<'_, One> {
        self.node(Op::Ln, &[a.id], 1.)
    }
    #[track_caller]
    pub fn sqrt<D: Root>(&self, a: N<'_, D>) -> N<'_, D::Out> {
        let s = self.scale(a.id).sqrt();
        self.node(Op::Sqrt, &[a.id], s)
    }
    #[track_caller]
    pub fn square<D>(&self, a: N<'_, D>) -> N<'_, <D as Times<D>>::Out>
    where
        D: Times<D>,
    {
        let s = self.scale(a.id).powi(2);
        self.node(Op::Square, &[a.id], s)
    }
    /// `a` to the power `b`, both pure numbers.
    #[track_caller]
    pub fn pow(&self, a: N<'_, One>, b: N<'_, One>) -> N<'_, One> {
        self.node(Op::Pow, &[a.id, b.id], 1.)
    }
    /// The size of `a`, in its unit.
    #[track_caller]
    pub fn abs<D: Dimension>(&self, a: N<'_, D>) -> N<'_, D> {
        let s = self.scale(a.id);
        self.node(Op::Abs, &[a.id], s)
    }
    /// The angle from the x axis to the point (`x`, `y`), in radians.
    #[track_caller]
    pub fn atan2<D: Dimension>(&self, y: N<'_, D>, x: N<'_, D>) -> N<'_, One> {
        self.node(Op::Atan2, &[y.id, x.id], 1.)
    }
    /// The whole part of `a`, ⌊a⌋.
    #[track_caller]
    pub fn floor(&self, a: N<'_, One>) -> N<'_, One> {
        self.node(Op::Floor, &[a.id], 1.)
    }
    /// What is left of `a` after taking away `b` a whole number of times, in `a`'s unit.
    #[track_caller]
    pub fn remainder<D: Dimension>(&self, a: N<'_, D>, b: N<'_, D>) -> N<'_, D> {
        let s = self.scale(a.id);
        self.node(Op::Remainder, &[a.id, b.id], s)
    }
    /// `r` choose `k` (`k` rounded, from 0), for any `r`.
    #[track_caller]
    pub fn choose(&self, r: N<'_, One>, k: N<'_, One>) -> N<'_, One> {
        self.node(Op::Choose, &[r.id, k.id], 1.)
    }
    /// `n`! (`n` rounded, from 0).
    #[track_caller]
    pub fn factorial(&self, n: N<'_, One>) -> N<'_, One> {
        self.node(Op::Factorial, &[n.id], 1.)
    }
    /// The nodes `ids`, all of dimension `D`, as one object of kind `pack`, in the unit of
    /// the first.
    pub(super) fn pack<D: Dimension>(&self, pack: Pack, ids: &[usize]) -> N<'_, D> {
        let s = ids.first().map_or(1., |&i| self.scale(i));
        self.node(Op::Pack(pack), ids, s)
    }
    /// The coordinate a node made by [`Build::axis`] is (the first for any other node).
    #[track_caller]
    fn axis_of(&self, x: usize) -> usize {
        match self.form.borrow().nodes.get(x).map(|n| n.op) {
            Some(Op::Axis(k)) => k,
            _ => 0,
        }
    }
    /// A root of `g` in `x` (a coordinate made by [`Build::axis`]) by Newton's steps from
    /// `x0`, `steps` of them (or [`super::SOLVE_STEPS`]); in `x`'s unit.
    #[track_caller]
    pub fn newton<'b, D: Dimension, X: Dimension>(
        &'b self,
        g: N<'b, D>,
        x: N<'b, X>,
        x0: N<'b, X>,
        steps: Option<N<'b, One>>,
    ) -> N<'b, X> {
        let s = self.scale(x0.id);
        let args: Vec<usize> = [g.id, x0.id]
            .into_iter()
            .chain(steps.map(|n| n.id))
            .collect();
        self.node(
            Op::Solve(self.axis_of(x.id), super::Method::Newton),
            &args,
            s,
        )
    }
    /// A root of `g` in `x` (a coordinate made by [`Build::axis`]) by halving the bracket
    /// `lo`..`hi`, `steps` times (or [`super::SOLVE_STEPS`]); in `x`'s unit.
    #[track_caller]
    pub fn bisect<'b, D: Dimension, X: Dimension>(
        &'b self,
        g: N<'b, D>,
        x: N<'b, X>,
        lo: N<'b, X>,
        hi: N<'b, X>,
        steps: Option<N<'b, One>>,
    ) -> N<'b, X> {
        let s = self.scale(lo.id);
        let args: Vec<usize> = [g.id, lo.id, hi.id]
            .into_iter()
            .chain(steps.map(|n| n.id))
            .collect();
        self.node(
            Op::Solve(self.axis_of(x.id), super::Method::Bisection),
            &args,
            s,
        )
    }
    /// The limit of `f` as `x` (a coordinate made by [`Build::axis`]) comes toward `a` from
    /// both sides, starting `reach` away; in `f`'s unit.
    #[track_caller]
    pub fn limit_at<'b, D: Dimension, X: Dimension>(
        &'b self,
        f: N<'b, D>,
        x: N<'b, X>,
        a: N<'b, X>,
        reach: N<'b, X>,
    ) -> N<'b, D> {
        let s = self.scale(f.id);
        self.node(
            Op::Limit(self.axis_of(x.id), false),
            &[f.id, a.id, reach.id],
            s,
        )
    }
    /// The limit of `f` as `x` (a coordinate made by [`Build::axis`]) grows without bound,
    /// from `from`; in `f`'s unit.
    #[track_caller]
    pub fn limit_far<'b, D: Dimension, X: Dimension>(
        &'b self,
        f: N<'b, D>,
        x: N<'b, X>,
        from: N<'b, X>,
    ) -> N<'b, D> {
        let s = self.scale(f.id);
        self.node(Op::Limit(self.axis_of(x.id), true), &[f.id, from.id], s)
    }
    /// ∂`f`/∂`x`, `x` a coordinate made by [`Build::axis`], built as nodes by the derivative's
    /// rules; in `f`'s unit per `x`'s.
    #[track_caller]
    pub fn partial<'b, D, X>(&'b self, f: N<'b, D>, x: N<'b, X>) -> N<'b, <D as Per<X>>::Out>
    where
        D: Per<X>,
    {
        let k = self.axis_of(x.id);
        let id = self.form.borrow_mut().partial(f.id, k);
        N::at(&self.form, id)
    }
    /// ∫ `f` d`x` from `lo` to `hi`, `x` a coordinate made by [`Build::axis`] that `f` is
    /// made of (any other node: the first coordinate). Its unit is `f`'s times `x`'s.
    #[track_caller]
    pub fn definite<'b, D, X>(
        &'b self,
        f: N<'b, D>,
        x: N<'b, X>,
        lo: N<'b, X>,
        hi: N<'b, X>,
    ) -> N<'b, <D as Times<X>>::Out>
    where
        D: Times<X>,
    {
        let k = self.axis_of(x.id);
        let s = self.scale(f.id) * self.scale(x.id);
        self.node(Op::Definite(k), &[f.id, lo.id, hi.id], s)
    }
    /// 1 when `a` is less than `b`, else 0.
    #[track_caller]
    pub fn less<D: Dimension>(&self, a: N<'_, D>, b: N<'_, D>) -> N<'_, One> {
        self.node(Op::Less, &[a.id, b.id], 1.)
    }
    /// The number j of the piece of a lattice being evaluated.
    #[track_caller]
    pub fn site(&self) -> N<'_, One> {
        let n = self.node::<One>(Op::Site, &[], 1.);
        self.name::<crate::units::Pure>(n, "j")
    }
    /// The column (`axis` 0) or row (1) of the piece of a grid being evaluated, from 1.
    #[track_caller]
    pub fn place(&self, axis: usize) -> N<'_, One> {
        let n = self.node::<One>(Op::Place(axis.min(1)), &[], 1.);
        self.name::<crate::units::Pure>(n, if axis == 0 { "i" } else { "j" })
    }
    /// The integral `of` as it is `dx` columns and `dy` rows along in a grid, named.
    #[track_caller]
    pub fn beside<D: Dimension>(
        &self,
        of: N<'_, D>,
        dx: i32,
        dy: i32,
        name: &'static str,
    ) -> N<'_, D> {
        let s = self.scale(of.id);
        let n = self.node::<D>(Op::Neighbour(dx, dy), &[of.id], s);
        self.form.borrow_mut().name(n.id, name);
        n
    }
    /// The integral `of` as it is `d` pieces along, named.
    #[track_caller]
    pub fn neighbour<D: Dimension>(&self, of: N<'_, D>, d: i32, name: &'static str) -> N<'_, D> {
        let s = self.scale(of.id);
        let n = self.node::<D>(Op::Neighbour(d, 0), &[of.id], s);
        self.form.borrow_mut().name(n.id, name);
        n
    }
    /// The statistic `stat` of `of` over every member of an ensemble, named.
    #[track_caller]
    pub fn gather<D: Dimension>(&self, stat: Stat, of: N<'_, D>, name: &'static str) -> N<'_, D> {
        let id = self.form.borrow_mut().gather(stat, of.id, name);
        N::at(&self.form, id)
    }
    /// A draw uniform in 0..1 from the dice of the member numbered `who` (the member evaluated
    /// when `None`), named.
    #[track_caller]
    pub fn draw(&self, who: Option<N<'_, One>>, name: &'static str) -> N<'_, One> {
        let id = self.form.borrow_mut().draw(who.map(|w| w.id), name);
        N::at(&self.form, id)
    }
    /// Mark `n` a term that can be taken away (it is then 0).
    #[track_caller]
    pub fn term<D>(&self, n: N<'_, D>, name: &'static str) {
        self.form.borrow_mut().term(n.id, name);
    }
    /// Mark `n` a factor that can be taken away (it is then 1).
    #[track_caller]
    pub fn factor<D>(&self, n: N<'_, D>, name: &'static str) {
        self.form.borrow_mut().factor(n.id, name);
    }
    /// Mark `n` a part with its neutral value and the lens it is.
    #[track_caller]
    pub fn mark<D>(
        &self,
        n: N<'_, D>,
        name: &'static str,
        neutral: f64,
        lens: Option<&'static str>,
    ) {
        self.form.borrow_mut().mark(n.id, name, neutral, lens);
    }
    /// Make `n` follow `of`'s switch: one part of several nodes, taken away together.
    #[track_caller]
    pub fn join<D, E>(&self, n: N<'_, D>, of: N<'_, E>) {
        self.form.borrow_mut().join(n.id, of.id);
    }
    /// Write `n` as `op` of `args` where its own steps are not shown: a part's law in its
    /// own terms (power's x multiplied again twice written x²).
    pub fn write_as<D>(&self, n: N<'_, D>, op: Op, args: &[usize]) {
        self.form.borrow_mut().write_as(n.id, op, args);
    }
    /// Give `n` no card of its own.
    #[track_caller]
    pub fn hush<D>(&self, n: N<'_, D>) {
        self.form.borrow_mut().hush(n.id);
    }
    /// The quantity the picture is of.
    #[track_caller]
    pub fn root<D>(&self, n: N<'_, D>) {
        self.form.borrow_mut().root = n.id;
    }
}

impl<'b, A, B> std::ops::Mul<N<'b, B>> for N<'b, A>
where
    A: Times<B>,
{
    type Output = N<'b, <A as Times<B>>::Out>;
    #[track_caller]
    fn mul(self, b: N<'b, B>) -> Self::Output {
        binary(self.form, Op::Product, self.id, b.id, |x, y| x * y)
    }
}

impl<'b, A, B> std::ops::Div<N<'b, B>> for N<'b, A>
where
    A: Per<B>,
{
    type Output = N<'b, <A as Per<B>>::Out>;
    #[track_caller]
    fn div(self, b: N<'b, B>) -> Self::Output {
        binary(self.form, Op::Quotient, self.id, b.id, |x, y| x / y)
    }
}

impl<'b, D: Dimension> std::ops::Add for N<'b, D> {
    type Output = N<'b, D>;
    #[track_caller]
    fn add(self, b: N<'b, D>) -> Self::Output {
        binary(self.form, Op::Sum, self.id, b.id, |x, _| x)
    }
}

impl<'b, D: Dimension> std::ops::Sub for N<'b, D> {
    type Output = N<'b, D>;
    #[track_caller]
    fn sub(self, b: N<'b, D>) -> Self::Output {
        binary(self.form, Op::Difference, self.id, b.id, |x, _| x)
    }
}

impl<'b, D: Dimension> std::ops::Neg for N<'b, D> {
    type Output = N<'b, D>;
    #[track_caller]
    fn neg(self) -> Self::Output {
        let mut f = self.form.borrow_mut();
        let unit = f.nodes.get(self.id).map(|n| n.unit);
        let id = f.op(Op::Neg, &[self.id]);
        if let (Some(n), Some(u)) = (f.nodes.get_mut(id), unit) {
            n.unit = Measure::unnamed(u.dim, u.scale);
        }
        N::at(self.form, id)
    }
}

/// A zero of dimension `D` in `form`.
pub(super) fn zero_in<D: Dimension>(form: &RefCell<Form>) -> N<'_, D> {
    let id = form.borrow_mut().op(Op::Const(0.), &[]);
    if let Some(n) = form.borrow_mut().nodes.get_mut(id) {
        n.unit = Measure::unnamed(D::DIM, 1.);
    }
    N::at(form, id)
}

/// A node `op` of `a` and `b` whose dimension the types give, its size `scale` of theirs.
fn binary<'b, D: Dimension>(
    form: &'b RefCell<Form>,
    op: Op,
    a: usize,
    b: usize,
    scale: impl Fn(f64, f64) -> f64,
) -> N<'b, D> {
    let mut f = form.borrow_mut();
    let s = |i: usize| f.nodes.get(i).map_or(1., |n| n.unit.scale);
    let sc = scale(s(a), s(b));
    let id = f.op(op, &[a, b]);
    if let Some(n) = f.nodes.get_mut(id) {
        n.unit = Measure::unnamed(D::DIM, sc);
    }
    N::at(form, id)
}

/// What an entry gives its caller ([`Build::entry`]): nodes that keep their cards.
pub trait Given {
    /// Every node given, pushed onto `out`.
    fn nodes(&self, out: &mut Vec<usize>);
}

impl<D> Given for N<'_, D> {
    fn nodes(&self, out: &mut Vec<usize>) {
        out.push(self.id);
    }
}

impl<D, const K: usize> Given for super::Vector<'_, D, K> {
    fn nodes(&self, out: &mut Vec<usize>) {
        out.extend(self.xs.iter().map(|x| x.id));
    }
}

impl<T: Given, const K: usize> Given for [T; K] {
    fn nodes(&self, out: &mut Vec<usize>) {
        self.iter().for_each(|x| x.nodes(out));
    }
}

impl<A: Given, B: Given> Given for (A, B) {
    fn nodes(&self, out: &mut Vec<usize>) {
        self.0.nodes(out);
        self.1.nodes(out);
    }
}

impl Given for usize {
    fn nodes(&self, out: &mut Vec<usize>) {
        out.push(*self);
    }
}
