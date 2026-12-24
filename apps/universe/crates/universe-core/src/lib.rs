//! One world, many lenses.
//!
//! There is one set of small models here, and every higher one is made of
//! lower ones: a [`Model`] holds the very models it is built from and runs
//! them, and says so through [`Model::parts`]. A [`Lens`] is a way of looking
//! at one of them: a scale, the parameters a student moves, the ingredients a
//! student can switch off, and what is measured against which law. The
//! mathematics lenses are the kernels themselves made visible (many
//! independent decays, many random walks, a turning vector, a small step);
//! physics, chemistry and biology are those kernels run together, seen
//! coarser, where a new law appears.
//!
//! Nothing here is prose: a lens carries a few words of labels and numbers
//! with units. Equations a student reads come from the pack.
//!
//! This crate is the framework only (the lens and the model, the link gate, the writer's kit,
//! the algebra's machinery, the solid pictures). The levels are crates above it, each
//! depending only on the one below; none of them is reachable from here:
//!
//! ```
//! let _ = universe_core::lenses(); // the framework itself (a positive control)
//! ```
//!
//! ```compile_fail
//! let _ = universe_core::math::LENSES;
//! ```
//!
//! ```compile_fail
//! let _ = universe_math::math::LENSES;
//! ```

pub mod algebra;
mod draw;
pub mod gate;
pub mod kit;
pub mod law;
pub mod solid;
mod step;
pub mod sym;
mod threads;
pub mod units;

pub use draw::*;
pub use step::*;

/// The sciences, purest first: each is the one before it, applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Mathematics,
    Physics,
    Chemistry,
    Biology,
    Psychology,
    Sociology,
}

impl Level {
    pub const ALL: [Level; 6] = [
        Level::Mathematics,
        Level::Physics,
        Level::Chemistry,
        Level::Biology,
        Level::Psychology,
        Level::Sociology,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Level::Mathematics => "mathematics",
            Level::Physics => "physics",
            Level::Chemistry => "chemistry",
            Level::Biology => "biology",
            Level::Psychology => "psychology",
            Level::Sociology => "sociology",
        }
    }
    pub fn color(self) -> Rgb {
        match self {
            Level::Mathematics => ink::VIOLET,
            Level::Physics => ink::COOL,
            Level::Chemistry => ink::GREEN,
            Level::Biology => ink::WARM,
            Level::Psychology => ink::PINK,
            Level::Sociology => ink::GOLD,
        }
    }
}

/// A named input with its unit and range. Made by [`Slider::new`] from a [`Range`] and the
/// slider's unit type (outside this crate it cannot be made otherwise but by the untyped,
/// deprecated [`Param::new`]):
///
/// ```compile_fail
/// let _ = universe_core::Param {
///     name: "x", unit: universe_core::units::Measure::PURE, min: 0., max: 1., start: 0.5,
///     log: false, whole: false, symbol: "", typed: true,
/// };
/// ```
///
/// In mathematics and physics (`#![deny(deprecated)]`) the untyped path does not compile
/// outside the files listed as not yet typed:
///
/// ```compile_fail
/// #![deny(deprecated)]
/// let _ = universe_core::Param::new("x", 0., 1., 0.5);
/// ```
///
/// ```compile_fail
/// #![deny(deprecated)]
/// let _ = universe_core::Observable::new("x", 1.);
/// ```
///
/// ```compile_fail
/// #![deny(deprecated)]
/// use universe_core::{Range, Row, Slider};
/// use universe_core::units::{Pure, Q};
/// // A typed row given another unit's name afterwards.
/// let _ = Row::new("x", Q::<Pure>::new(1.)).row().word("darts");
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Param {
    pub(crate) name: &'static str,
    /// The unit it is set in, from its unit's type ([`Param::of`]); a pure number, or a
    /// counting word ([`Param::word`]), when it has none.
    pub(crate) unit: units::Measure,
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) start: f64,
    /// The slider moves through the range by ratio, not by difference.
    pub(crate) log: bool,
    /// Only whole numbers.
    pub(crate) whole: bool,
    /// The letter the lens's equation writes it with (`k`, `L`), empty when it has none.
    pub(crate) symbol: &'static str,
    /// Read by the model as a quantity of its unit's type: made by [`Slider::new`].
    pub(crate) typed: bool,
}

/// A slider's range with no unit yet: its name, its least, most and starting values, and
/// how it moves. A [`Slider`] gives it its unit's type; nothing else makes it a [`Param`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range(Param);

impl Range {
    /// From `min` to `max`, starting at `start`.
    pub const fn new(name: &'static str, min: f64, max: f64, start: f64) -> Self {
        #[allow(deprecated)]
        Range(Param::new(name, min, max, start))
    }
    /// The letter the lens's equation writes it with.
    pub const fn sym(self, symbol: &'static str) -> Self {
        Range(self.0.sym(symbol))
    }
    /// Moves by ratio, not by difference.
    pub const fn log(self) -> Self {
        Range(self.0.log())
    }
    /// Only whole numbers.
    pub const fn whole(self) -> Self {
        Range(self.0.whole())
    }
}

/// What a parameter is, read: its fields are set only by how it is made, so a typed slider's
/// unit cannot be changed after it is built:
///
/// ```compile_fail,E0616
/// use universe_core::{Range, Slider};
/// use universe_core::units::{Degree, Radian, Unit};
/// const X: Slider<Degree> = Slider::new(0, Range::new("x", 0., 90., 45.));
/// let mut p = X.param;
/// p.unit = Radian::MEASURE; // a slider in degrees renamed radians
/// ```
///
/// ```
/// use universe_core::{Range, Slider};
/// use universe_core::units::Degree;
/// const X: Slider<Degree> = Slider::new(0, Range::new("x", 0., 90., 45.));
/// assert_eq!((X.param.measure().symbol, X.param.max()), ("°", 90.));
/// ```
impl Param {
    pub const fn name(&self) -> &'static str {
        self.name
    }
    /// The unit it is set in.
    pub const fn measure(&self) -> units::Measure {
        self.unit
    }
    pub const fn min(&self) -> f64 {
        self.min
    }
    pub const fn max(&self) -> f64 {
        self.max
    }
    pub const fn start(&self) -> f64 {
        self.start
    }
    /// Whether it moves by ratio, not by difference.
    pub const fn is_log(&self) -> bool {
        self.log
    }
    /// Whether it takes only whole numbers.
    pub const fn is_whole(&self) -> bool {
        self.whole
    }
    /// The letter the lens's equation writes it with, empty when it has none.
    pub const fn symbol(&self) -> &'static str {
        self.symbol
    }
    /// Whether the model reads it as a quantity of its unit's type.
    pub const fn typed(&self) -> bool {
        self.typed
    }
}

impl Param {
    /// A pure number from `min` to `max`, starting at `start`; give it a unit with
    /// [`Param::of`]. Untyped: a [`Slider`] made from a [`Range`] is the typed way.
    #[deprecated(
        note = "untyped: only for chemistry and above until they are rebuilt (forbidden in mathematics and physics); use a Slider<U> made from a Range, a Row<U> or a Count"
    )]
    pub const fn new(name: &'static str, min: f64, max: f64, start: f64) -> Self {
        Self {
            name,
            unit: units::Measure::PURE,
            min,
            max,
            start,
            log: false,
            whole: false,
            symbol: "",
            typed: false,
        }
    }
    /// Set in the unit `U`: its symbol is printed from the type. Untyped (the number it
    /// gives is read as a bare `f64`): a [`Slider<U>`] is the typed way.
    #[deprecated(
        note = "untyped: only for chemistry and above until they are rebuilt (forbidden in mathematics and physics); use a Slider<U> made from a Range, a Row<U> or a Count"
    )]
    pub const fn of<U: units::Named>(self) -> Self {
        let mut p = self.set_unit(U::MEASURE);
        p.typed = false;
        p
    }
    const fn set_unit(mut self, unit: units::Measure) -> Self {
        self.unit = unit;
        self
    }
    /// A pure number counted in `what` (trials, people): a word, not a unit. Untyped: a
    /// slider in a unit of counting ([`units::count`]) is the typed way.
    #[deprecated(
        note = "untyped: only for chemistry and above until they are rebuilt (forbidden in mathematics and physics); use a Slider<U> made from a Range, a Row<U> or a Count"
    )]
    pub const fn word(self, what: &'static str) -> Self {
        let mut p = self.set_unit(units::Measure::word(what));
        p.typed = false;
        p
    }
    /// The letter the lens's equation writes it with.
    pub const fn sym(mut self, symbol: &'static str) -> Self {
        self.symbol = symbol;
        self
    }
    pub const fn log(mut self) -> Self {
        self.log = true;
        self
    }
    pub const fn whole(mut self) -> Self {
        self.whole = true;
        self
    }
    /// The value a fraction of the way along the slider.
    pub fn at(&self, fraction: f64) -> f64 {
        let f = fraction.clamp(0., 1.);
        let v = if self.log && self.min > 0. {
            self.min * (self.max / self.min).powf(f)
        } else {
            self.min + (self.max - self.min) * f
        };
        self.clamp(v)
    }
    /// Where a value sits along the slider.
    pub fn fraction(&self, value: f64) -> f64 {
        let v = value.clamp(self.min, self.max);
        let f = if self.log && self.min > 0. {
            (v / self.min).ln() / (self.max / self.min).ln()
        } else {
            (v - self.min) / (self.max - self.min)
        };
        if f.is_finite() { f.clamp(0., 1.) } else { 0. }
    }
    pub fn clamp(&self, value: f64) -> f64 {
        let v = if self.whole { value.round() } else { value };
        v.clamp(self.min, self.max)
    }
}

/// A parameter of a hand-modelled lens read as a quantity of its unit: its place in the lens's
/// parameters and the parameter itself, set in `U`. A model holds what it reads from it as a
/// [`units::Q`], so a slider in one unit cannot be read as another:
///
/// ```
/// use universe_core::{Param, Range, Slider};
/// use universe_core::units::{Pure, Q};
/// const GAIN: Slider<Pure> = Slider::new(0, Range::new("gain", 0., 2., 1.));
/// const PARAMS: &[Param] = &[GAIN.param];
/// let g: Q<Pure> = GAIN.read(&[5.]);
/// assert_eq!(g.value(), 2.);
/// assert!(GAIN.is_in(PARAMS));
/// ```
///
/// ```compile_fail
/// use universe_core::{Range, Slider};
/// use universe_core::units::{Pure, Q, Si, One};
/// // A slider in a unit with no symbol of its own.
/// const X: Slider<Si<One>> = Slider::new(0, Range::new("x", 0., 1., 0.5));
/// ```
#[derive(Debug)]
pub struct Slider<U> {
    pub index: usize,
    pub param: Param,
    unit: std::marker::PhantomData<U>,
}

impl<U> Clone for Slider<U> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<U> Copy for Slider<U> {}

impl<U: units::Named> Slider<U> {
    /// The parameter at `index`, its range `range`, set in `U`.
    pub const fn new(index: usize, range: Range) -> Self {
        let mut param = range.0.set_unit(U::MEASURE);
        param.typed = true;
        Self {
            index,
            param,
            unit: std::marker::PhantomData,
        }
    }
    /// Its value among the lens's `values` (its start when missing), clamped to its range.
    pub fn read(&self, values: &[f64]) -> units::Q<U> {
        let v = values.get(self.index).copied().unwrap_or(self.param.start);
        units::Q::new(self.param.clamp(v))
    }
    /// Its start.
    pub fn start(&self) -> units::Q<U> {
        units::Q::new(self.param.start)
    }
    /// The least it is set to.
    pub fn min(&self) -> units::Q<U> {
        units::Q::new(self.param.min)
    }
    /// The most it is set to.
    pub fn max(&self) -> units::Q<U> {
        units::Q::new(self.param.max)
    }
    /// Whether it stands at its place in `params`.
    pub fn is_in(&self, params: &[Param]) -> bool {
        params.get(self.index) == Some(&self.param)
    }
}

/// A number the model measures, beside what the law predicts. Made by a [`Row`] of a
/// quantity, a [`Count`], or a form or holder of this crate; the untyped
/// [`Observable::new`] is deprecated.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Observable {
    pub(crate) name: &'static str,
    /// The unit it is measured in, from its unit's type ([`Observable::of`]); a pure number,
    /// or a counting word ([`Observable::word`]), when it has none.
    pub(crate) unit: units::Measure,
    pub(crate) value: f64,
    pub(crate) predicted: Option<f64>,
    /// The spread chance alone gives the measured value (one standard deviation), for
    /// values counted from events: the agreement is then judged in these steps.
    pub(crate) spread: Option<f64>,
    /// Made from a quantity of its unit's type ([`Row`], [`Count`]), or handed its unit by a
    /// form or a holder ([`Observable::unit`]); not a bare number given a unit's name.
    pub(crate) typed: bool,
    /// The theorem whose finding this row checks against what the theorem promises, worked
    /// apart ([`Row::checks`]): the row the gate judges a theorem's code by.
    pub(crate) checks: Option<&'static str>,
    /// Read before its run has measured anything ([`Observable::waiting`]): its law is
    /// shown, not judged.
    pub(crate) waiting: bool,
    /// The size the row swings within, in its unit ([`Row::sized`]): a miss is judged as a
    /// share of it at least, so a row crossing 0 is not judged by its rounding there.
    pub(crate) size: f64,
    /// The factor a model earns against a measurement of nature ([`Row::within_factor`]):
    /// above 1, the miss is judged as the ratio of value to law, agreement within it.
    pub(crate) factor: f64,
    /// What its value is: a reading, or what a run that has not yet seen or found it can say
    /// ([`Observable::not_by`], [`Observable::found_none`]).
    pub(crate) seen: Seen,
}

/// What a row's value is: a reading, or what a run that has not seen it can say. A row the
/// run has not seen stays a row, its law kept and judged: an event its law says has come that
/// has not, or a theorem's promise its code finds nothing for, is the run leaving its law.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Seen {
    /// A reading.
    #[default]
    Read,
    /// The event has not come by the value (its value the time waited, or the most looked
    /// through): a bound below the reading.
    NotBy,
    /// The run's code found none.
    None,
}

/// What a row is, read: its fields are set only by how it is made, so a typed row's value or
/// unit cannot be changed after it is built:
///
/// ```compile_fail,E0616
/// use universe_core::Row;
/// use universe_core::units::{Degree, Q};
/// let mut o = Row::new("angle", Q::<Degree>::new(1.)).row();
/// o.value = 2.; // a measured value written over
/// ```
///
/// ```
/// use universe_core::Row;
/// use universe_core::units::{Degree, Q};
/// let o = Row::new("angle", Q::<Degree>::new(1.)).row();
/// assert_eq!((o.value(), o.measure().symbol), (1., "°"));
/// ```
///
/// Nor by a builder: a typed row's prediction or spread is a quantity of its own unit, given
/// to the [`Row`] before it is a row; a bare number does not compile where the untyped path
/// is forbidden:
///
/// ```compile_fail
/// #![deny(deprecated)]
/// use universe_core::Row;
/// use universe_core::units::{Degree, Q};
/// let _ = Row::new("angle", Q::<Degree>::new(1.)).row().against(2.);
/// ```
///
/// ```compile_fail
/// #![deny(deprecated)]
/// use universe_core::Row;
/// use universe_core::units::{Degree, Q};
/// let _ = Row::new("angle", Q::<Degree>::new(1.)).row().spread(0.1);
/// ```
///
/// and where it is allowed (chemistry and above, until they are rebuilt), a typed row or
/// slider given a bare prediction, a spread or another unit is no longer typed:
///
/// ```
/// #![allow(deprecated)]
/// use universe_core::{Range, Row, Slider};
/// use universe_core::units::{Degree, Q, Radian};
/// let row = || Row::new("angle", Q::<Degree>::new(1.)).row();
/// assert!(row().typed());
/// assert!(!row().of::<Radian>().typed());
/// assert!(!row().against(2.).typed());
/// assert!(!row().spread(0.1).typed());
/// const X: Slider<Degree> = Slider::new(0, Range::new("x", 0., 90., 45.));
/// assert!(X.param.typed() && !X.param.of::<Radian>().typed());
/// ```
impl Observable {
    pub const fn name(&self) -> &'static str {
        self.name
    }
    /// The unit it is measured in.
    pub const fn measure(&self) -> units::Measure {
        self.unit
    }
    pub const fn value(&self) -> f64 {
        self.value
    }
    /// What the law predicts, if it has one.
    pub const fn predicted(&self) -> Option<f64> {
        self.predicted
    }
    /// The spread chance alone gives it (one standard deviation), for a counted value.
    pub const fn sd(&self) -> Option<f64> {
        self.spread
    }
    /// Whether it was made from a quantity of its unit's type.
    pub const fn typed(&self) -> bool {
        self.typed
    }
    /// The theorem whose finding it checks, if it is such a row.
    pub const fn checked(&self) -> Option<&'static str> {
        self.checks
    }
    /// Whether `other` is this row in another run: by its name and what it checks, so a
    /// theorem's check is never another row of its name. Rows are kept and paired by this.
    pub fn same_row(&self, other: &Observable) -> bool {
        self.name == other.name && self.checks == other.checks
    }
}

impl Observable {
    /// A pure number; give it a unit with [`Observable::of`]. Untyped: a [`Row`] is the
    /// typed way.
    #[deprecated(
        note = "untyped: only for chemistry and above until they are rebuilt (forbidden in mathematics and physics); use a Slider<U> made from a Range, a Row<U> or a Count"
    )]
    pub const fn new(name: &'static str, value: f64) -> Self {
        Self {
            name,
            unit: units::Measure::PURE,
            value,
            predicted: None,
            spread: None,
            typed: false,
            checks: None,
            waiting: false,
            size: 0.,
            factor: 0.,
            seen: Seen::Read,
        }
    }
    /// Measured in the unit `U`: its symbol is printed from the type. Untyped (the value
    /// was a bare number): [`Row::new`] is the typed way.
    #[deprecated(
        note = "untyped: only for chemistry and above until they are rebuilt (forbidden in mathematics and physics); use a Slider<U> made from a Range, a Row<U> or a Count"
    )]
    pub const fn of<U: units::Named>(mut self) -> Self {
        self.unit = U::MEASURE;
        self.typed = false;
        self
    }
    /// Measured in the unit a form or a holder of this crate hands it (made from a unit's
    /// type). Any other unit given this way is untyped.
    #[deprecated(
        note = "untyped: only for chemistry and above until they are rebuilt (forbidden in mathematics and physics); use a Slider<U> made from a Range, a Row<U> or a Count"
    )]
    pub const fn unit(mut self, unit: units::Measure) -> Self {
        self.unit = unit;
        self.typed = false;
        self
    }
    /// A value of a kernel measured in the unit its holder handed it ([`units::Given`]): typed
    /// when the unit was made from a unit's type.
    pub const fn given(name: &'static str, value: f64, unit: units::Given) -> Self {
        let mut o = Observable::bare(name, value).handed(unit.measure());
        o.typed = unit.typed();
        o
    }
    /// A value of a kernel and its law's value, both numbers of the kernel measured in the
    /// unit its holder handed it ([`units::Given`]): typed when the unit was made from a
    /// unit's type.
    pub const fn given_against(
        name: &'static str,
        value: f64,
        law: f64,
        unit: units::Given,
    ) -> Self {
        Observable::given(name, value, unit).scored(law)
    }
    /// Measured in the unit a form or a holder of this crate hands it.
    pub(crate) const fn handed(mut self, unit: units::Measure) -> Self {
        self.unit = unit;
        self.typed = true;
        self
    }
    /// A pure number counted in `what` (trials, people): a word, not a unit. Untyped: a
    /// [`Count`] or a row in a unit of counting ([`units::count`]) is the typed way.
    #[deprecated(
        note = "untyped: only for chemistry and above until they are rebuilt (forbidden in mathematics and physics); use a Slider<U> made from a Range, a Row<U> or a Count"
    )]
    pub const fn word(mut self, what: &'static str) -> Self {
        self.unit = units::Measure::word(what);
        self.typed = false;
        self
    }
    /// A share counted, in the word `what`: `count` of `trials`, each of the law's chance `p`
    /// (binomial), its spread chance's for that many, √(p (1 − p) / n); none of the kind yet,
    /// within chance, is no measurement ([`none_yet`]), nor a count or a number of trials that
    /// is not one (not finite, under none, under one trial, or more of the kind than trials):
    /// it waits.
    #[deprecated(
        note = "untyped: only for chemistry and above until they are rebuilt (forbidden in mathematics and physics); use a Slider<U> made from a Range, a Row<U> or a Count"
    )]
    #[allow(deprecated)]
    pub fn share(name: &'static str, what: &'static str, count: f64, trials: f64, p: f64) -> Self {
        let counted = count.is_finite()
            && count >= 0.
            && trials.is_finite()
            && trials >= 1.
            && count <= trials;
        if !counted {
            return Self::new(name, 0.).word(what).against(p).waiting_if(true);
        }
        let n = trials;
        Self::new(name, count / n)
            .word(what)
            .against(p)
            .spread((p * (1. - p) / n).sqrt())
            .waiting_if(none_yet(count, p, trials))
    }
    /// A pure number of no unit, made here from a typed value.
    pub(crate) const fn bare(name: &'static str, value: f64) -> Self {
        #[allow(deprecated)]
        Observable::new(name, value)
    }
    /// Set against a law's bare number. Untyped: a typed row given one is no longer typed;
    /// [`Row::against`] is the typed way.
    #[deprecated(
        note = "untyped: only for chemistry and above until they are rebuilt (forbidden in mathematics and physics); use Row::against with a quantity of the row's unit"
    )]
    pub const fn against(mut self, predicted: f64) -> Self {
        self.typed = false;
        self.scored(predicted)
    }
    /// Set against a law's number in the row's own unit, made here from a typed value.
    pub(crate) const fn scored(mut self, predicted: f64) -> Self {
        self.predicted = Some(predicted);
        self
    }
    /// The same row read before its run has measured anything (started, or started again by
    /// a setting, and not stepped since): its law is shown, not judged ([`Observable::off`]
    /// is none), as a state not yet built up is no disagreement.
    pub const fn waiting(mut self) -> Self {
        self.waiting = true;
        self
    }
    /// The same row for an event not come by its value (the time waited, or the most looked
    /// through), a bound below the reading: waiting while the bound is short of the law (no
    /// disagreement yet), judged as a miss of the bound from the law once the law's time has
    /// passed without it.
    ///
    /// ```
    /// use universe_core::Row;
    /// use universe_core::units::{Pure, Q};
    /// let not_by = |t: f64| Row::new("doubled after", Q::<Pure>::new(t))
    ///     .against(Q::new(0.69)).row().not_by();
    /// assert_eq!(not_by(0.5).off(), None);
    /// assert!(not_by(0.5).is_waiting());
    /// assert!(not_by(5.).off().is_some_and(|off| off > 0.2));
    /// ```
    pub const fn not_by(mut self) -> Self {
        self.seen = Seen::NotBy;
        self
    }
    /// The same row where the run's code found none (a theorem's code finding nothing on this
    /// run): its value is nothing, and it is judged as far from its law as can be (once its
    /// run has measured: a row [`Observable::waiting`] still waits).
    ///
    /// ```
    /// use universe_core::Row;
    /// use universe_core::units::{Pure, Q};
    /// let o = Row::new("the number the brackets close on", Q::<Pure>::new(0.))
    ///     .against(Q::new(3.14)).row().found_none();
    /// assert_eq!(o.off(), Some(1.));
    /// ```
    pub const fn found_none(mut self) -> Self {
        self.seen = Seen::None;
        self.value = 0.;
        self
    }
    /// The same row of an event not come, measured as something other than the time waited
    /// (a speed landing with no landing): waiting while `waited` is short of `by` (the law's
    /// time for it, with the margin its detection needs), then none found.
    pub const fn none_by(self, waited: f64, by: f64) -> Self {
        if waited < by {
            self.waiting()
        } else {
            self.found_none()
        }
    }
    /// What its value is: a reading, a bound below one, or none found.
    pub const fn seen(&self) -> Seen {
        self.seen
    }
    /// [`Observable::waiting`] when `unmeasured` (a share, mean or count of nothing yet).
    pub const fn waiting_if(self, unmeasured: bool) -> Self {
        if unmeasured { self.waiting() } else { self }
    }
    /// The size the row swings within, in its unit ([`Row::sized`]).
    pub const fn size(&self) -> f64 {
        self.size
    }
    /// The same row judged as a share of `size` at least ([`Row::sized`]), in its unit.
    pub const fn sized(mut self, size: f64) -> Self {
        self.size = size.abs();
        self
    }
    /// Whether it is a reading its run has measured: not waiting, not a bound below one,
    /// not none found (what a mean of readings may take).
    pub fn is_read(&self) -> bool {
        self.seen == Seen::Read && !self.waiting
    }
    /// Whether it is read before its run has measured anything ([`Observable::waiting`]).
    pub fn is_waiting(&self) -> bool {
        self.waiting || (self.seen == Seen::NotBy && self.predicted.is_some_and(|p| self.value < p))
    }
    /// The same row with no law to be judged by (a model in a state its law does not hold in).
    pub const fn unscored(mut self) -> Self {
        self.predicted = None;
        self.spread = None;
        self
    }
    /// The spread chance alone gives it, a bare number. Untyped: a typed row given one is no
    /// longer typed; [`Row::spread`] is the typed way.
    #[deprecated(
        note = "untyped: only for chemistry and above until they are rebuilt (forbidden in mathematics and physics); use Row::spread with a quantity of the row's unit"
    )]
    pub const fn spread(mut self, sd: f64) -> Self {
        self.typed = false;
        self.spread_of(sd)
    }
    /// The spread in the row's own unit, made here from a typed value.
    pub(crate) const fn spread_of(mut self, sd: f64) -> Self {
        self.spread = Some(sd);
        self
    }
    /// How far the measured value sits from the law: in standard deviations of chance when
    /// it has a spread, otherwise as a share; on one scale: 0.05 or less is agreement (two
    /// standard deviations), 0.2 or less is near (four).
    pub fn off(&self) -> Option<f64> {
        if self.waiting {
            return None;
        }
        let p = self.predicted?;
        match self.seen {
            Seen::Read => {}
            Seen::NotBy if self.value < p => return None,
            Seen::NotBy => return Some(self.miss(self.value, p)),
            Seen::None => return Some(1.),
        }
        Some(match self.spread.filter(|s| *s > 0. && self.factor <= 1.) {
            Some(sd) => {
                let z = (self.value - p).abs() / sd;
                if z <= 2. {
                    z * 0.025
                } else {
                    0.05 + (z - 2.) * 0.075
                }
            }
            None => self.miss(self.value, p),
        })
    }

    /// How far `value` sits from `law` judged as this row judges a value with no spread, on
    /// [`Observable::off`]'s scale: by the factor it earns ([`Row::within_factor`]), else as a
    /// share of the larger, its size ([`Row::sized`]) at least. A mean of the row over a run is
    /// judged by it.
    pub fn miss(&self, value: f64, law: f64) -> f64 {
        if self.factor > 1. {
            // Orders of the factor apart: within it is agreement (0.05 at its edge); of
            // opposite signs or a zero, as far off as can be.
            let apart = (value / law).ln().abs() / self.factor.ln();
            return if apart.is_finite() {
                apart * 0.05
            } else {
                f64::MAX
            };
        }
        (value - law).abs() / law.abs().max(value.abs()).max(self.size).max(1e-12)
    }
}

/// A row measured as a quantity in the unit `U` and set against a law's quantity in the same
/// unit: a law that gives another unit does not compile.
///
/// ```
/// use universe_core::Row;
/// use universe_core::units::{Pure, Q};
/// let o = Row::new("ratio", Q::<Pure>::new(1.)).against(Q::new(1.)).row();
/// assert_eq!(o.predicted(), Some(1.));
/// ```
pub struct Row<U>(Observable, std::marker::PhantomData<U>);

impl<U: units::Named> Row<U> {
    pub fn new(name: &'static str, q: units::Q<U>) -> Self {
        Row(
            Observable::bare(name, q.value()).handed(U::MEASURE),
            std::marker::PhantomData,
        )
    }
    /// What the law predicts, a quantity of the row's own unit.
    pub fn against(self, law: units::Q<U>) -> Self {
        Row(self.0.scored(law.value()), self.1)
    }
    /// The spread chance alone gives the measured value, in the row's unit.
    pub fn spread(self, sd: units::Q<U>) -> Self {
        Row(self.0.spread_of(sd.value()), self.1)
    }
    /// The size the row swings within (an amplitude, never more): a miss is judged as a share
    /// of it at least, so a row whose law crosses 0 is not judged by its rounding there.
    pub fn sized(self, size: units::Q<U>) -> Self {
        Row(self.0.sized(size.value()), self.1)
    }
    /// The row of a model set against a measurement of nature (a half-life measured, not a law
    /// worked apart), judged by the factor `f` (above 1) the model honestly earns: within it
    /// (value / measured between 1/f and f) is agreement, and a miss is counted in powers of f.
    ///
    /// ```
    /// use universe_core::Row;
    /// use universe_core::units::{Pure, Q};
    /// let row = |model: f64| Row::new("half-life over a second", Q::<Pure>::new(model))
    ///     .against(Q::new(1e10)).within_factor(100.).row();
    /// assert!(row(3e9).off().is_some_and(|o| o <= 0.05));
    /// assert!(row(2e11).off().is_some_and(|o| o <= 0.05));
    /// assert!(row(1e7).off().is_some_and(|o| o > 0.05));
    /// assert!(row(0.).off().is_some_and(|o| o > 0.05));
    /// ```
    pub fn within_factor(mut self, f: f64) -> Self {
        self.0.factor = f;
        self
    }
    /// The factor it is judged within ([`Row::within_factor`]); 0 when it is judged as a share.
    pub fn factor(&self) -> f64 {
        self.0.factor
    }
    /// The row that checks what the theorem `key`'s code found on this run against what the
    /// theorem promises, worked apart: the gate's proof of the theorem's link is this row
    /// leaving its prediction when the theorem's code finds wrong.
    pub fn checks(mut self, key: &'static str) -> Self {
        self.0.checks = Some(key);
        self
    }
    /// The row.
    pub fn row(self) -> Observable {
        self.0
    }
    /// The mean of `samples` (a run's measured speeds, energies, waits), with the spread
    /// chance alone gives a mean of that many: the samples' standard deviation over the root
    /// of their number. Zero, with no spread, when there are none.
    ///
    /// ```
    /// use universe_core::Row;
    /// use universe_core::units::{Pure, Q};
    /// let s = [1., 2., 3., 4.].map(Q::<Pure>::new);
    /// let o = Row::mean("mean", &s).against(Q::new(2.5)).row();
    /// assert_eq!(o.value(), 2.5);
    /// assert!((o.sd().unwrap_or(0.) - (5f64 / 12.).sqrt()).abs() < 1e-12);
    /// ```
    pub fn mean(name: &'static str, samples: &[units::Q<U>]) -> Self {
        let n = samples.len() as f64;
        let mean = samples.iter().map(|q| q.value()).sum::<f64>() / n.max(1.);
        let row = Row::new(name, units::Q::new(mean));
        if samples.len() < 2 {
            return row;
        }
        let var = samples
            .iter()
            .map(|q| (q.value() - mean).powi(2))
            .sum::<f64>()
            / (n - 1.);
        row.spread(units::Q::new((var / n).sqrt()))
    }
}

/// A row of a count of events or things (decays, molecules past a line, heads), in a counting
/// word, not a unit: a whole number, with the spread chance alone gives it.
///
/// ```
/// use universe_core::Count;
/// let o = Count::new("decays", 96, "decays").expected(100.).row();
/// assert_eq!((o.value(), o.predicted(), o.sd()), (96., Some(100.), Some(10.)));
/// assert_eq!(o.measure().symbol, "decays");
/// assert!(o.off().unwrap_or(1.) <= 0.05);
/// ```
pub struct Count(Observable);

impl Count {
    /// `n` counted, in the word `what`.
    pub const fn new(name: &'static str, n: u64, what: &'static str) -> Self {
        Count(Observable::bare(name, n as f64).handed(units::Measure::word(what)))
    }
    /// What the law expects on average, for independent rare events (a Poisson count): its
    /// spread is the root of the mean.
    pub fn expected(self, mean: f64) -> Self {
        Count(self.0.scored(mean).spread_of(mean.abs().sqrt()))
    }
    /// What the law expects of `trials` independent trials each counted with chance `p` (a
    /// binomial count): mean `trials p`, spread the root of `trials p (1 − p)`.
    pub fn of_trials(self, trials: u64, p: f64) -> Self {
        let n = trials as f64;
        let p = p.clamp(0., 1.);
        Count(self.0.scored(n * p).spread_of((n * p * (1. - p)).sqrt()))
    }
    /// The row.
    pub fn row(self) -> Observable {
        self.0
    }
}

/// A running piece of the world.
pub trait Model {
    /// The lens's parameters, in its order; each is clamped to its range.
    fn set(&mut self, values: &[f64]);
    /// An ingredient of the lens on or off, by its index in [`Lens::switches`].
    fn switch(&mut self, _index: usize, _on: bool) {}
    /// Advance by `dt` seconds of the viewer's time (each model has its own pace).
    fn step(&mut self, dt: Dt);
    fn observables(&self) -> Vec<Observable>;
    /// What the model holds that its law reads and no slider sets (an ion's charge), each as
    /// a row with no law: the conditions a statement about the law names beside the sliders.
    fn conditions(&self) -> Vec<Observable> {
        Vec::new()
    }
    fn draw(&self, stage: &mut Stage);
    fn plot(&self) -> Plot;
    /// The lens's one push: a stimulus, a fresh sample, a reset.
    fn poke(&mut self) {}
    /// A hand on the stage: the parameter a pointer held at `at` takes hold of, and its value.
    fn grab(&self, _at: [f32; 2]) -> Option<(usize, f64)> {
        None
    }
    /// The lower models this one is made of and runs, each with its lens's key: the very
    /// instances inside it, so zooming in shows what this one is doing now.
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        Vec::new()
    }
    /// The part at `at` of [`Model::parts`], the very instance running, for the gate to change
    /// itself (a switch of it taken away), never through this model's word that it did. None
    /// when this model gives no hand on it.
    fn part_mut(&mut self, _at: usize) -> Option<&mut dyn Model> {
        None
    }
    /// Where in this model's picture each part is at work, in the order of [`Model::parts`]:
    /// the place a student zooms through to reach it. None where a part has no one place.
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        Vec::new()
    }
    /// What this model lets a viewer do, from inside it as it runs, to its part at `at` of
    /// [`Model::parts`] (and, through it, to the parts inside that): none by default.
    fn hand(&self, _at: usize) -> Option<Hand> {
        None
    }
    /// Whether its sliders, set while it is held, change it ([`Model::set`]): a part that
    /// does not take them is given only its switches by [`inside!`].
    fn settable(&self) -> bool {
        true
    }
    /// An ingredient taken away or back while this model is held inside a running lens: its
    /// own switch, unless it says otherwise (one that must not start again while held).
    fn switch_held(&mut self, index: usize, on: bool) {
        self.switch(index, on);
    }
    /// After [`change_inside`] changed this model's part at `at` (at `rest` inside it): what
    /// the holder does about it (the same change in the part's copies, a new start). Nothing
    /// by default.
    fn changed_inside(&mut self, _at: usize, _rest: &[usize], _change: Change<'_>) {}
    /// The picture in three dimensions, for a model that has one: the scene and the state
    /// it reads, written from this model as it is now.
    fn solid(&self) -> Option<solid::Solid> {
        None
    }
    /// The model as its running form, for a model made of one.
    fn algebra(&self) -> Option<&algebra::Algebra> {
        None
    }
    /// The same, to be fed by a lens that holds it.
    fn algebra_mut(&mut self) -> Option<&mut algebra::Algebra> {
        None
    }
}

/// A part a model holds, as a model the gate can change ([`Model::part_mut`]): held as itself
/// or boxed.
pub trait Held {
    fn held(&mut self) -> &mut dyn Model;
    /// What a viewer may do to it inside its holder: set its sliders where it takes them.
    fn hand(&self) -> Hand;
}

impl<M: Model> Held for M {
    fn held(&mut self) -> &mut dyn Model {
        self
    }
    fn hand(&self) -> Hand {
        if self.settable() {
            Hand::Set
        } else {
            Hand::Switch
        }
    }
}

impl Held for Box<dyn Model> {
    fn held(&mut self) -> &mut dyn Model {
        self.as_mut()
    }
    fn hand(&self) -> Hand {
        if self.settable() {
            Hand::Set
        } else {
            Hand::Switch
        }
    }
}

/// What a holder lets a viewer do to a part inside it: take its ingredients away, or set its
/// sliders too (a part its holder does not feed each step).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hand {
    Switch,
    Set,
}

/// A change made inside a running lens, to a part at a path ([`change_inside`]).
#[derive(Clone, Copy, Debug)]
pub enum Change<'a> {
    /// An ingredient of the part (its switch `index`) taken away or back.
    Switch { index: usize, on: bool },
    /// The part's sliders set, in its own lens's order.
    Set(&'a [f64]),
}

impl Change<'_> {
    /// The hand a holder must give for this change.
    pub fn needs(self) -> Hand {
        match self {
            Change::Switch { .. } => Hand::Switch,
            Change::Set(_) => Hand::Set,
        }
    }
}

/// Make `change` on the part of `m` at `path` (indices into [`Model::parts`], down from
/// `m`), the very instance running: each holder on the way must give the hand it needs
/// ([`Model::hand`]) and the part ([`Model::part_mut`]), and then hears of it
/// ([`Model::changed_inside`]). False when one does not. An empty path changes `m` itself,
/// as a held model ([`Model::switch_held`]).
pub fn change_inside(m: &mut dyn Model, path: &[usize], change: Change<'_>) -> bool {
    let Some((&at, rest)) = path.split_first() else {
        match change {
            Change::Switch { index, on } => m.switch_held(index, on),
            Change::Set(values) => m.set(values),
        }
        return true;
    };
    if m.hand(at).is_none_or(|h| h < change.needs()) {
        return false;
    }
    let done = m
        .part_mut(at)
        .is_some_and(|p| change_inside(p, rest, change));
    if done {
        m.changed_inside(at, rest, change);
    }
    done
}

/// Whether [`change_inside`] reaches the part of `m` at `path` with the hand `needs`.
pub fn reaches(m: &dyn Model, path: &[usize], needs: Hand) -> bool {
    match path.split_first() {
        None => true,
        Some((&at, rest)) => {
            m.hand(at).is_some_and(|h| h >= needs)
                && m.parts()
                    .get(at)
                    .is_some_and(|(_, p)| reaches(*p, rest, needs))
        }
    }
}

/// For a model whose parts are held in `self.$field`, … (in the order of [`Model::parts`]),
/// each fed by nothing but its own sliders: a viewer's hand on each, switches and sliders.
/// `inside!(switch: ..)` for parts their holder feeds: switches only, their sliders not handed on.
#[macro_export]
macro_rules! inside {
    ($($field:ident),+) => {
        fn part_mut(&mut self, at: usize) -> Option<&mut dyn $crate::Model> {
            [$($crate::Held::held(&mut self.$field)),+].into_iter().nth(at)
        }
        fn hand(&self, at: usize) -> Option<$crate::Hand> {
            [$($crate::Held::hand(&self.$field)),+].get(at).copied()
        }
    };
    (switch: $($field:ident),+) => {
        fn part_mut(&mut self, at: usize) -> Option<&mut dyn $crate::Model> {
            [$($crate::Held::held(&mut self.$field)),+].into_iter().nth(at)
        }
        fn hand(&self, at: usize) -> Option<$crate::Hand> {
            [$(stringify!($field)),+].get(at).map(|_| $crate::Hand::Switch)
        }
    };
}

/// What a switch takes away: one of the parts the lens is built from, or a term of the
/// lens's own model (a mathematics switch, or an ingredient inside the model itself).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removes {
    Part(&'static str),
    Term,
}

/// An ingredient a student can take away, the part it removes and the rows of
/// [`Model::observables`] that must stop agreeing with their law when it is gone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Switch {
    pub name: &'static str,
    pub removes: Removes,
    pub breaks: &'static [&'static str],
    /// Seconds of the model's running, at the lens's starting values, before the rows are judged.
    pub after: f64,
}

impl Switch {
    /// A switch that takes away the part `key` of `built_from`.
    pub const fn part(
        name: &'static str,
        key: &'static str,
        breaks: &'static [&'static str],
    ) -> Self {
        Self {
            name,
            removes: Removes::Part(key),
            breaks,
            after: 20.,
        }
    }
    /// A switch that takes away a term of the lens's own model.
    pub const fn term(name: &'static str, breaks: &'static [&'static str]) -> Self {
        Self {
            name,
            removes: Removes::Term,
            breaks,
            after: 20.,
        }
    }
    /// Judge the rows after `seconds` instead.
    pub const fn after(mut self, seconds: f64) -> Self {
        self.after = seconds;
        self
    }
}

/// A parameter a lens shares with one of its parts: the part's (`low`, in the part's lens's
/// parameters) and the lens's own (`high`). When the two are one quantity in one unit the
/// number is simply carried; otherwise `down` makes the part's value from the lens's values,
/// and `up` the lens's value from the part's (and the lens's others). A change made inside
/// the part comes up to the lens through it; the lens's own change goes down.
#[derive(Clone, Copy, Debug)]
pub struct Bind {
    pub part: &'static str,
    pub low: usize,
    pub high: usize,
    pub conversion: Conversion,
}

/// How a bound quantity goes between the part's unit and the lens's.
#[derive(Clone, Copy, Debug)]
pub enum Conversion {
    /// One quantity in one unit.
    Same,
    /// Down to the part from the lens's values, and back up from the part's value.
    Via {
        down: fn(&[f64]) -> f64,
        up: fn(f64, &[f64]) -> f64,
    },
}

impl Bind {
    /// One quantity in one unit, shared.
    pub const fn same(part: &'static str, low: usize, high: usize) -> Self {
        Self {
            part,
            low,
            high,
            conversion: Conversion::Same,
        }
    }
    /// A quantity shared through a conversion each way.
    pub const fn via(
        part: &'static str,
        low: usize,
        high: usize,
        down: fn(&[f64]) -> f64,
        up: fn(f64, &[f64]) -> f64,
    ) -> Self {
        Self {
            part,
            low,
            high,
            conversion: Conversion::Via { down, up },
        }
    }
    /// The part's value, from the lens's values.
    pub fn lower(&self, values: &[f64]) -> Option<f64> {
        match self.conversion {
            Conversion::Via { down, .. } => Some(down(values)),
            Conversion::Same => values.get(self.high).copied(),
        }
        .filter(|v| v.is_finite())
    }
    /// The lens's value, from the part's value and the lens's values.
    pub fn higher(&self, lower: f64, values: &[f64]) -> Option<f64> {
        Some(match self.conversion {
            Conversion::Via { up, .. } => up(lower, values),
            Conversion::Same => lower,
        })
        .filter(|v| v.is_finite())
    }
}

/// A part's own ingredient (its switch `switch`) taken away inside the running lens with
/// [`change_inside`], and the rows of the lens that must then stop agreeing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inside {
    pub part: &'static str,
    pub switch: usize,
    pub breaks: &'static [&'static str],
    pub after: f64,
}

impl Inside {
    pub const fn new(part: &'static str, switch: usize, breaks: &'static [&'static str]) -> Self {
        Self {
            part,
            switch,
            breaks,
            after: 20.,
        }
    }
    pub const fn after(mut self, seconds: f64) -> Self {
        self.after = seconds;
        self
    }
}

impl std::fmt::Display for Switch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name)
    }
}

/// A way of looking at a piece of the world: what a student sees, moves and measures.
#[derive(Clone, Copy)]
pub struct Lens {
    pub key: &'static str,
    pub title: &'static str,
    pub level: Level,
    /// The MCAT content category it serves (AAMC outline: "1A" … "10A"), or "M" for the
    /// mathematics beneath them; one of `universe::TOPICS`.
    pub topic: &'static str,
    /// The power of ten, in metres, of what it looks at; mathematics has no size.
    pub scale: Option<i32>,
    /// The lenses whose models this one's model holds and runs.
    pub built_from: &'static [&'static str],
    /// The key of the pack's formula it obeys, typeset beside it.
    pub formula: Option<&'static str>,
    pub params: &'static [Param],
    /// Ingredients a student can take away, each on at the start.
    pub switches: &'static [Switch],
    /// Proofs that the lens is built from a part whose ingredient only the part has: that
    /// ingredient taken away inside the running lens breaks these rows of the lens.
    pub inside: &'static [Inside],
    /// The parameters it shares with its parts, carried down and back up.
    pub binds: &'static [Bind],
    /// Where its own law is offered as a part of another lens's form: a form made by calling
    /// its law's one entry point (the function a holder calls, which marks the node as this
    /// lens). A mark of this lens anywhere else (arithmetic typed again, in this lens's own
    /// file or not) is refused by the gate ([`gate::refused_marks`]).
    pub offer: Option<fn() -> algebra::Form>,
    /// What [`Model::poke`] does, as a button's label.
    pub poke: Option<&'static str>,
    pub make: fn(u64) -> Box<dyn Model>,
}

impl Lens {
    /// A lens with what every lens must say, and nothing else: no size, parts, formula,
    /// parameters, switches, proofs inside, binds, offer or push. A lens adds what it has:
    /// `Lens { params: P, ..Lens::new(key, title, level, topic, make) }`.
    pub const fn new(
        key: &'static str,
        title: &'static str,
        level: Level,
        topic: &'static str,
        make: fn(u64) -> Box<dyn Model>,
    ) -> Self {
        Self {
            key,
            title,
            level,
            topic,
            scale: None,
            built_from: &[],
            formula: None,
            params: &[],
            switches: &[],
            inside: &[],
            binds: &[],
            offer: None,
            poke: None,
            make,
        }
    }
    pub fn defaults(&self) -> Vec<f64> {
        self.params.iter().map(|p| p.start).collect()
    }
    /// The values the part `part` runs at inside this lens when it runs at `values`: the part's
    /// own `current` values (or its defaults), with the shared parameters at this lens's.
    pub fn part_values(&self, part: &str, values: &[f64], current: Option<&[f64]>) -> Vec<f64> {
        let Some(lower) = lens(part) else {
            return Vec::new();
        };
        let mut out = current.map_or_else(|| lower.defaults(), <[f64]>::to_vec);
        for b in self.binds.iter().filter(|b| b.part == part) {
            if let (Some(slot), Some(v), Some(p)) =
                (out.get_mut(b.low), b.lower(values), lower.params.get(b.low))
            {
                *slot = p.clamp(v);
            }
        }
        out
    }
    /// This lens's values after its part `part` was set to `lower` inside it: the shared
    /// parameters come back up.
    pub fn lifted(&self, part: &str, values: &[f64], lower: &[f64]) -> Vec<f64> {
        let mut out = values.to_vec();
        for b in self.binds.iter().filter(|b| b.part == part) {
            let v = lower.get(b.low).and_then(|v| b.higher(*v, values));
            if let (Some(slot), Some(v), Some(p)) =
                (out.get_mut(b.high), v, self.params.get(b.high))
            {
                *slot = p.clamp(v);
            }
        }
        out
    }
    /// A running model at the parameters' starting values.
    pub fn start(&self, seed: u64) -> Box<dyn Model> {
        let mut m = (self.make)(seed);
        m.set(&self.defaults());
        m
    }
}

/// The registry, indexed once: every lens purest first, each by its key, and the lenses
/// built directly on each. The levels above this crate hand it their lenses with [`install`].
struct Registry {
    all: Vec<&'static Lens>,
    by_key: std::collections::HashMap<&'static str, &'static Lens>,
    above: std::collections::HashMap<&'static str, Vec<&'static Lens>>,
}

static REGISTRY: std::sync::OnceLock<Registry> = std::sync::OnceLock::new();

/// Give the framework every lens of the world, purest first, once: the levels live in crates
/// above this one, so whoever holds them all (the `universe` crate) installs them. A later
/// call changes nothing.
pub fn install(lists: &[&'static [Lens]]) {
    REGISTRY.get_or_init(|| {
        let all: Vec<&'static Lens> = lists
            .iter()
            .flat_map(|l| l.iter())
            .map(algebra::derived)
            .collect();
        let by_key = all.iter().map(|l| (l.key, *l)).collect();
        let mut above: std::collections::HashMap<&'static str, Vec<&'static Lens>> =
            std::collections::HashMap::new();
        for l in &all {
            for k in l.built_from {
                above.entry(*k).or_default().push(*l);
            }
        }
        Registry { all, by_key, above }
    });
}

fn registry() -> Option<&'static Registry> {
    REGISTRY.get()
}

/// Every lens, purest first.
pub fn lenses() -> Vec<&'static Lens> {
    registry().map_or_else(Vec::new, |r| r.all.clone())
}

pub fn lens(key: &str) -> Option<&'static Lens> {
    registry().and_then(|r| r.by_key.get(key).copied())
}

/// The lenses built directly from `key`.
pub fn built_on(key: &str) -> Vec<&'static Lens> {
    registry()
        .and_then(|r| r.above.get(key).cloned())
        .unwrap_or_default()
}

/// Everything `key` rests on, at any depth, each once, nearest first.
pub fn foundations(key: &str) -> Vec<&'static Lens> {
    let mut out: Vec<&'static Lens> = Vec::new();
    let mut queue: Vec<&'static str> = lens(key).map_or(Vec::new(), |l| l.built_from.to_vec());
    let mut i = 0;
    while let Some(k) = queue.get(i).copied() {
        i += 1;
        if out.iter().any(|l| l.key == k) {
            continue;
        }
        if let Some(l) = lens(k) {
            out.push(l);
            queue.extend(l.built_from);
        }
    }
    out
}

/// The height of each node of a graph given as each key with the keys it rests on: one more
/// than the highest it rests on, 1 for none. A key outside the graph (a lower level's) adds
/// no height. Nodes on a cycle stop rising after a round per node (a spine's test refuses one).
pub fn heights<'a>(graph: &[(&'a str, &'a [&'a str])]) -> std::collections::HashMap<&'a str, u16> {
    let mut h: std::collections::HashMap<&'a str, u16> =
        graph.iter().map(|(k, _)| (*k, 1)).collect();
    for _ in 0..graph.len() {
        let next: std::collections::HashMap<&'a str, u16> = graph
            .iter()
            .map(|(k, on)| {
                (
                    *k,
                    1 + on
                        .iter()
                        .filter_map(|p| h.get(p))
                        .max()
                        .copied()
                        .unwrap_or(0),
                )
            })
            .collect();
        if next == h {
            break;
        }
        h = next;
    }
    h
}

/// A parameter's value from the list a model was set with, as a bare number. Untyped:
/// [`Slider::read`] is the typed way.
#[deprecated(
    note = "untyped: only for chemistry and above until they are rebuilt (forbidden in mathematics and physics); use a Slider<U> made from a Range, a Row<U> or a Count"
)]
pub fn value(values: &[f64], params: &[Param], i: usize) -> f64 {
    match (values.get(i), params.get(i)) {
        (Some(v), Some(p)) if v.is_finite() => p.clamp(*v),
        (_, Some(p)) => p.start,
        _ => 0.,
    }
}

/// Seeded randomness in `f64`.
#[derive(Clone)]
pub struct Dice(seed::Rng);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed::Rng::new(seed))
    }
    /// Uniform in 0..1 (never 1).
    pub fn unit(&mut self) -> f64 {
        (self.0.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
    /// True with probability `p`.
    pub fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }
    /// Standard normal (Box-Muller).
    pub fn normal(&mut self) -> f64 {
        let u = (1. - self.unit()).max(1e-300);
        let v = self.unit();
        (-2. * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
    /// A wait of a memoryless process of `rate` per unit time (none at all at a rate of none).
    pub fn wait(&mut self, rate: Rate) -> f64 {
        if rate.0 > 0. {
            -(1. - self.unit()).max(1e-300).ln() / rate.0
        } else {
            f64::INFINITY
        }
    }
    /// A direction on the unit sphere.
    pub fn direction(&mut self) -> [f64; 3] {
        let z = self.range(-1., 1.);
        let a = self.range(0., std::f64::consts::TAU);
        let r = (1. - z * z).max(0.).sqrt();
        [r * a.cos(), r * a.sin(), z]
    }
    /// A count of a memoryless process whose mean is `mean`: Knuth's product of uniforms
    /// (at most 100 000).
    pub fn poisson(&mut self, mean: f64) -> usize {
        let limit = (-mean).exp();
        let (mut n, mut p) = (0, self.unit());
        while p > limit && n < 100_000 {
            n += 1;
            p *= self.unit();
        }
        n
    }
    /// A whole number below `n` (0 when `n` is 0).
    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f64) as usize).min(n.saturating_sub(1))
    }
}

/// Whether `count` of a kind, none in `trials`, is no measurement yet: chance alone shows none
/// of a kind with the law's `share` more often than one time in a thousand in that many
/// trials. No trials: none yet.
pub fn none_yet(count: f64, share: f64, trials: f64) -> bool {
    count == 0. && (1. - share).clamp(0., 1.).powf(trials.max(0.)) > 1e-3
}

/// A fixed-length history, oldest first: of points (time and value) unless said.
#[derive(Clone, Debug)]
pub struct Tape<T = [f64; 2]> {
    points: std::collections::VecDeque<T>,
    cap: usize,
}

impl<T> Tape<T> {
    /// A tape keeping at most `cap` (none of its room taken till it is used).
    pub fn new(cap: usize) -> Self {
        Self {
            points: std::collections::VecDeque::new(),
            cap,
        }
    }
    pub fn push(&mut self, p: T) {
        if self.cap == 0 {
            return;
        }
        if self.points.len() >= self.cap {
            self.points.pop_front();
        }
        self.points.push_back(p);
    }
    pub fn clear(&mut self) {
        self.points.clear();
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &T> + ExactSizeIterator {
        self.points.iter()
    }
    pub fn len(&self) -> usize {
        self.points.len()
    }
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}

impl<T: Copy> Tape<T> {
    pub fn to_vec(&self) -> Vec<T> {
        self.points.iter().copied().collect()
    }
    pub fn last(&self) -> Option<T> {
        self.points.back().copied()
    }
    pub fn first(&self) -> Option<T> {
        self.points.front().copied()
    }
}

impl Tape {
    /// The point `p` (a time and a value) kept; at the time of the last kept, in its place: a
    /// frame of no time keeps nothing more, nor a point at no finite time.
    pub fn push_timed(&mut self, p: [f64; 2]) {
        if !p[0].is_finite() {
            return;
        }
        match self.points.back_mut() {
            Some(q) if q[0] == p[0] => *q = p,
            _ => self.push(p),
        }
    }
}

/// A step of time: a finite span, none or more (a paused frame is none), in the unit its taker
/// names (the viewer's seconds for [`Model::step`]). Made only by [`Dt::new`], which refuses any
/// other, where a time enters (the app's frame clock, the gate's run, a test's step: [`dt!`] for
/// a constant), so nothing that takes one guards it again. At most [`Dt::MOST`]: no lens, at its
/// sliders' ends, takes a step over 10⁶ of its unit, so a clock of such steps stays a number, and
/// one more unit added to it counts, for longer than any run lasts. Its arithmetic stays a
/// step: scaled by a pace or divided by a count past the most, it is the most; by no pace (one
/// below none or no finite number), none; what is left after more than it, none. A model is
/// not stepped by a bare number:
///
/// ```compile_fail
/// fn go(m: &mut dyn universe_core::Model) {
///     m.step(f64::NAN);
/// }
/// ```
///
/// nor is a constant step one of no time:
///
/// ```compile_fail
/// const BAD: universe_core::Dt = universe_core::dt!(-1.);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Dt(f64);

impl Dt {
    pub const ZERO: Dt = Dt(0.);
    pub const MOST: Dt = Dt(1e12);
    /// `s`, when it is a span of none or more, at most [`Dt::MOST`].
    pub const fn new(s: f64) -> Option<Dt> {
        if s >= 0. && s <= Dt::MOST.0 {
            Some(Dt(s))
        } else {
            None
        }
    }
    /// Its length.
    pub const fn s(self) -> f64 {
        self.0
    }
    /// At most `most` (none for a most below none).
    pub fn at_most(self, most: f64) -> Dt {
        Dt(self.0.min(most.max(0.)))
    }
}

/// A step `k` times as long, at most the most: none where `k` is no pace (below none or no
/// finite number).
impl std::ops::Mul<f64> for Dt {
    type Output = Dt;
    fn mul(self, k: f64) -> Dt {
        if k.is_finite() && k >= 0. {
            Dt((self.0 * k).min(Dt::MOST.0))
        } else {
            Dt::ZERO
        }
    }
}

/// A step a `k`th as long, at most the most: none where `k` is no count (none or less, or no
/// number).
impl std::ops::Div<f64> for Dt {
    type Output = Dt;
    fn div(self, k: f64) -> Dt {
        if k > 0. {
            Dt((self.0 / k).min(Dt::MOST.0))
        } else {
            Dt::ZERO
        }
    }
}

/// What is left of a step after `k` of it: none where `k` is all of it or more.
impl std::ops::Sub for Dt {
    type Output = Dt;
    fn sub(self, k: Dt) -> Dt {
        Dt::new(self.0 - k.0).unwrap_or_default()
    }
}

impl std::ops::SubAssign for Dt {
    fn sub_assign(&mut self, k: Dt) {
        *self = *self - k;
    }
}

/// A step size: a finite span longer than none (an integration's step, a tick, a window, a
/// running mean's time), in the unit its taker names. Made only by [`Step::new`], which refuses
/// any other, or [`step!`] for a constant, so nothing that divides by one or counts steps of
/// one guards it again. At most a time's most ([`Dt::MOST`]), so a clock of them is one of
/// times; at least [`Step::LEAST`] (the atoms step by 10⁻¹⁹ s), so the count of steps in a
/// time's most is a number, bounded before it is a count ([`ticks`]):
///
/// ```compile_fail
/// const BAD: universe_core::Step = universe_core::step!(0.);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Step(f64);

impl Step {
    pub const ONE: Step = Step(1.);
    pub const LEAST: Step = Step(1e-30);
    /// `s`, when it is a span of at least [`Step::LEAST`], at most [`Dt::MOST`].
    pub const fn new(s: f64) -> Option<Step> {
        if s >= Step::LEAST.0 && s <= Dt::MOST.0 {
            Some(Step(s))
        } else {
            None
        }
    }
    /// Its length.
    pub const fn s(self) -> f64 {
        self.0
    }
    /// The time it spans.
    pub const fn dt(self) -> Dt {
        Dt(self.0)
    }
}

/// A rate: how many a unit of time (events, trials, a chance of ending), none or more, at most
/// [`Rate::MOST`]: the fastest a lens asks, at its sliders' ends, is about 2·10¹⁰ a unit, and a
/// rate times a time's most is a number with room. Made only by [`Rate::new`], which refuses
/// any other, [`rate!`] for a constant, or [`Rate::saturating`] for a total or a measure, which
/// is the most where it is more:
///
/// ```compile_fail
/// const BAD: universe_core::Rate = universe_core::rate!(f64::INFINITY);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Rate(f64);

impl Rate {
    pub const NONE: Rate = Rate(0.);
    pub const MOST: Rate = Rate(1e15);
    /// `r`, when it is a rate of none or more, at most [`Rate::MOST`].
    pub const fn new(r: f64) -> Option<Rate> {
        if r >= 0. && r <= Rate::MOST.0 {
            Some(Rate(r))
        } else {
            None
        }
    }
    /// `r` as a rate: none where it is no rate.
    pub fn or_none(r: f64) -> Rate {
        Rate::new(r).unwrap_or_default()
    }
    /// `r`, a total or a measured rate, at most the most: none only where it is none or no
    /// rate (below none, or no number).
    pub fn saturating(r: f64) -> Rate {
        if r > 0. {
            Rate(r.min(Rate::MOST.0))
        } else {
            Rate::NONE
        }
    }
    /// How many a unit of time.
    pub const fn per(self) -> f64 {
        self.0
    }
}

/// What is owed of one trial between frames ([`kit::trials`]): a part of one, none or more and
/// less than one, so a clock of trials is never a bare number of no meaning.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Carry(f64);

impl Carry {
    /// The part of a trial owed.
    pub const fn part(self) -> f64 {
        self.0
    }
    /// `part`, when it is a part of one: none where it is not.
    pub(crate) fn of(part: f64) -> Carry {
        Carry(if (0. ..1.).contains(&part) { part } else { 0. })
    }
}

/// A constant of a checked kind ([`Dt`], [`Step`], [`Rate`]), checked when the program is built.
#[doc(hidden)]
#[macro_export]
macro_rules! checked {
    ($t:ident, $s:expr, $or:ident) => {
        const {
            let d = $crate::$t::new($s);
            assert!(d.is_some(), "not a checked quantity of its kind");
            match d {
                Some(d) => d,
                None => $crate::$t::$or,
            }
        }
    };
}

/// A constant step of time, checked when the program is built: `m.step(dt!(1. / 60.))`.
#[macro_export]
macro_rules! dt {
    ($s:expr) => {
        $crate::checked!(Dt, $s, ZERO)
    };
}

/// A constant step size, checked when the program is built: `Stepper::new(y, step!(0.01), ..)`.
#[macro_export]
macro_rules! step {
    ($s:expr) => {
        $crate::checked!(Step, $s, ONE)
    };
}

/// A constant rate, checked when the program is built: `kit::trials(&mut c, dt, rate!(4.))`.
#[macro_export]
macro_rules! rate {
    ($s:expr) => {
        $crate::checked!(Rate, $s, NONE)
    };
}

/// `dt` as a frame's steps of at most `tick` may run it: at most the 100,000 steps [`ticks`]
/// takes.
pub fn bounded(dt: Dt, tick: Step) -> Dt {
    dt.at_most(100_000. * tick.0)
}

/// Steps of at most `tick` that add up to `dt`: at least one for a `dt` longer than none, at
/// most 100,000, the rest let go.
pub fn ticks(dt: Dt, tick: Step) -> impl Iterator<Item = Dt> {
    let n = if dt.0 > 0. {
        (dt.0 / tick.0).ceil().max(1.)
    } else {
        0.
    };
    let h = if n > 0. {
        (dt / n).at_most(tick.0)
    } else {
        Dt::ZERO
    };
    (0..n.min(100_000.) as usize).map(move |_| {
        TAKEN.with(|t| t.set(t.get() + 1));
        h
    })
}

thread_local! {
    /// The steps [`ticks`] has given on this thread ([`ticks_taken`]).
    static TAKEN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The steps [`ticks`] has given on this thread so far: a run's work, counted, so a test of
/// it is of its steps, never of a clock.
pub fn ticks_taken() -> u64 {
    TAKEN.with(std::cell::Cell::get)
}

#[cfg(test)]
mod tests {
    /// The largest of a checked kind its constructor makes, of the largest number and the
    /// powers of ten below it.
    pub(crate) fn largest<T>(new: fn(f64) -> Option<T>) -> T {
        std::iter::once(f64::MAX)
            .chain(
                (0..=308)
                    .rev()
                    .filter_map(|e| format!("1e{e}").parse().ok()),
            )
            .find_map(new)
            .unwrap()
    }

    /// A node is one above the highest it rests on; a key outside the graph adds nothing.
    #[test]
    fn a_height_is_one_above_what_it_rests_on() {
        let graph = [
            ("top", &["mid", "low", "outside"][..]),
            ("mid", &["low"][..]),
            ("low", &["outside"][..]),
        ];
        let h = super::heights(&graph);
        assert_eq!((h["low"], h["mid"], h["top"]), (1, 2, 3));
        assert!(!h.contains_key("outside"));
    }

    /// A tape with no room keeps nothing, and a tape of any room starts holding nothing
    /// (none of its room taken before it is used).
    #[test]
    fn a_tape_of_no_room_keeps_nothing_and_any_room_starts_empty() {
        let mut none = super::Tape::new(0);
        none.push([1., 2.]);
        assert!(none.is_empty(), "{}", none.len());
        let mut most = super::Tape::<u8>::new(usize::MAX);
        most.push(1);
        assert_eq!(most.to_vec(), vec![1]);
    }

    /// T8: a share of a trial count that is not one (not finite, or under one trial) is no
    /// measurement: it waits, never read as a share of one trial; none of none waits too.
    #[test]
    #[allow(deprecated)]
    fn a_share_with_no_valid_trial_count_is_not_read() {
        let share = |count, trials| super::Observable::share("x", "trials", count, trials, 0.5);
        for t in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1., 0.5] {
            let o = share(1., t);
            assert!(o.off().is_none(), "{t}: {o:?}");
            assert!(o.value.is_finite(), "{t}: {o:?}");
        }
        assert!(share(f64::NAN, 10.).off().is_none());
        assert!(share(0., 0.).off().is_none());
        // More of the kind than there were trials is no count of them (U7).
        assert!(share(2., 1.).off().is_none());
        assert!(share(11., 10.).off().is_none());
        assert!(share(10., 10.).off().is_some());
        assert!(share(5., 10.).off().is_some());
    }

    /// A sweep's point at a setting that is not a finite number keeps nothing: the sweep read
    /// before it stays whole (no point near no number lets every point go).
    #[test]
    fn a_sweep_keeps_nothing_at_no_setting() {
        let mut sweep = vec![[1., 2.], [2., 3.]];
        for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            crate::kit::keep(&mut sweep, [x, 4.], 0.1);
        }
        assert_eq!(sweep, [[1., 2.], [2., 3.]]);
        crate::kit::keep(&mut sweep, [2.05, 5.], 0.1);
        assert_eq!(sweep, [[1., 2.], [2.05, 5.]]);
    }

    /// X1: a step of time is a finite span of none or more; nothing else can be made, and a step
    /// scaled or cut to what is no step is none.
    #[test]
    fn a_time_step_is_a_finite_span_of_none_or_more() {
        use crate::Dt;
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1e-300] {
            assert_eq!(Dt::new(bad), None, "{bad}");
        }
        assert_eq!(Dt::new(0.25).map(Dt::s), Some(0.25));
        let one = crate::dt!(1.);
        for k in [f64::NAN, f64::INFINITY, -2.] {
            assert_eq!(one * k, Dt::ZERO, "times {k}");
        }
        assert_eq!(largest(Dt::new) * 2., Dt::MOST);
        assert_eq!(one / 0., Dt::ZERO);
        assert_eq!(one - crate::dt!(2.), Dt::ZERO);
        assert_eq!(one.at_most(f64::NAN), Dt::ZERO);
        assert_eq!(one.at_most(-1.), Dt::ZERO);
        assert_eq!(crate::Step::new(f64::NAN), None);
    }

    /// A4: a tick of any step size is a step of time longer than none, and a step scaled past
    /// the most a time holds is the most (A9).
    #[test]
    fn every_tick_of_any_step_size_is_longer_than_none() {
        use crate::{Dt, Step, ticks};
        let tiniest = Step::new(f64::from_bits(1));
        assert!(tiniest.is_none_or(|t| ticks(dt!(1.), t).all(|h| h > Dt::ZERO)));
        assert_eq!(Dt::MOST * 1.5, Dt::MOST);
    }

    /// B8: a span longer than none is at least one tick, however long the step size; a span of
    /// none is none.
    #[test]
    fn a_span_longer_than_none_is_at_least_one_tick() {
        use crate::{Dt, Step, ticks};
        let (least, longest) = (Dt::new(f64::from_bits(1)), Step::new(1e12));
        let (Some(least), Some(longest)) = (least, longest) else {
            panic!("no such span");
        };
        assert_eq!(ticks(least, longest).collect::<Vec<_>>(), [least]);
        assert_eq!(ticks(Dt::ZERO, longest).count(), 0);
    }

    /// Y3: a step size is a finite span longer than none and a rate a finite number of none
    /// or more: a stepper of no step cannot be made, so an advance of no time calls its rates
    /// never, and ticks of no length are none.
    #[test]
    fn a_step_size_is_a_finite_span_longer_than_none() {
        use crate::{Dt, Method, Rate, Step, Stepper, ticks};
        for bad in [0., -1., f64::NAN, f64::INFINITY] {
            assert_eq!(Step::new(bad), None, "{bad}");
        }
        for bad in [-1., f64::NAN, f64::INFINITY] {
            assert_eq!(Rate::new(bad), None, "{bad}");
        }
        let calls = std::cell::Cell::new(0);
        let rates = |_: f64, _: &[f64], d: &mut [f64]| {
            calls.set(calls.get() + 1);
            d.fill(0.);
        };
        for h in [0., 0.1] {
            if let Some(h) = Step::new(h) {
                let mut s = Stepper::new(vec![1.], h, Method::Euler);
                s.advance(Dt::ZERO, &rates);
            }
        }
        assert_eq!(calls.get(), 0);
        assert_eq!(Step::new(0.).map_or(0, |t| ticks(dt!(1.), t).count()), 0);
    }

    /// Z1: a step size and a time hold the ranges real use needs, so a stepper of the largest
    /// step, advanced twice by the largest time or stepped once twice, keeps a clock and a debt
    /// that are numbers.
    #[test]
    fn a_clock_of_the_largest_steps_stays_finite() {
        use crate::{Dt, Method, Step, Stepper};
        let zero = |_: f64, _: &[f64], d: &mut [f64]| d.fill(0.);
        let mut s = Stepper::new(vec![1.], largest(Step::new), Method::Rk4);
        for _ in 0..2 {
            s.advance(largest(Dt::new), &zero);
            s.once(&zero);
        }
        assert!(s.t.is_finite() && s.owed.is_finite(), "{} {}", s.t, s.owed);
    }

    /// Z1: ticks never give a step longer than their tick, nor more than 100,000 of them, at
    /// the largest time or at a tick so short a whole count of them is past what a count holds.
    #[test]
    fn ticks_never_step_past_their_tick() {
        use crate::{Dt, Step, ticks};
        for (dt, tick) in [
            (largest(Dt::new), Step::ONE),
            (dt!(1.), Step::new(1e-20).unwrap()),
        ] {
            let steps: Vec<Dt> = ticks(dt, tick).collect();
            assert!(steps.len() <= 100_000, "{}", steps.len());
            assert!(
                steps.iter().all(|h| h.s() <= tick.s()),
                "{:?}",
                steps.first()
            );
        }
    }

    /// X2: a sweep kept with a nearness that is not a finite number, or below none, lets no
    /// point go and keeps none.
    #[test]
    fn a_sweep_keeps_nothing_at_no_nearness() {
        let mut sweep = vec![[1., 2.], [2., 3.]];
        for near in [f64::NAN, f64::INFINITY, -1.] {
            crate::kit::keep(&mut sweep, [2., 4.], near);
        }
        assert_eq!(sweep, [[1., 2.], [2., 3.]]);
    }

    /// T4: a point at a time that is not a finite time keeps nothing, in both recorders: the
    /// history read before it stays whole (nothing added, nothing pushed out).
    #[test]
    fn nonfinite_time_preserves_history() {
        let mut tape = super::Tape::new(3);
        let mut points = Vec::new();
        tape.push_timed([1., 2.]);
        crate::kit::timed(&mut points, [1., 2.]);
        for t in [
            f64::NAN,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
        ] {
            tape.push_timed([t, 5.]);
            crate::kit::timed(&mut points, [t, 5.]);
        }
        assert_eq!(tape.to_vec(), vec![[1., 2.]]);
        assert_eq!(points, vec![[1., 2.]]);
    }

    /// A counted share is judged in chance's own spread: a right law's share 1.5 spreads off
    /// after 300 trials (as chance often leaves it) is agreement, where a 5 % share of the
    /// larger would call it far.
    #[test]
    #[allow(deprecated)]
    fn a_counted_share_is_judged_in_chances_spread() {
        let (p, n) = (0.1_f64, 300.);
        let count = p * n + 1.5 * (n * p * (1. - p)).sqrt();
        let row = super::Observable::share("alarms", "share", count, n, p);
        assert!(row.off().is_some_and(|off| off <= 0.05), "{:?}", row.off());
    }

    /// A part with one slider and one ingredient, and a holder of two of them: the first a
    /// slot it gives no hand on, the second one a viewer may switch and set. It counts what it
    /// hears.
    #[derive(Default)]
    struct Leaf {
        x: f64,
        on: bool,
    }
    impl crate::Model for Leaf {
        fn set(&mut self, v: &[f64]) {
            self.x = v.first().copied().unwrap_or(self.x);
        }
        fn switch(&mut self, _: usize, on: bool) {
            self.on = on;
        }
        fn step(&mut self, _: crate::Dt) {}
        fn observables(&self) -> Vec<crate::Observable> {
            Vec::new()
        }
        fn draw(&self, _: &mut crate::Stage) {}
        fn plot(&self) -> crate::Plot {
            crate::kit::LawPlot::new(crate::Axis::new("", 0., 1.), crate::Axis::new("", 0., 1.))
                .done()
        }
    }
    #[derive(Default)]
    struct Holder {
        slot: Leaf,
        child: Leaf,
        heard: usize,
    }
    impl crate::Model for Holder {
        fn set(&mut self, _: &[f64]) {}
        fn step(&mut self, _: crate::Dt) {}
        fn observables(&self) -> Vec<crate::Observable> {
            Vec::new()
        }
        fn draw(&self, _: &mut crate::Stage) {}
        fn plot(&self) -> crate::Plot {
            self.child.plot()
        }
        fn parts(&self) -> Vec<(&'static str, &dyn crate::Model)> {
            vec![("slot", &self.slot), ("child", &self.child)]
        }
        fn part_mut(&mut self, at: usize) -> Option<&mut dyn crate::Model> {
            [&mut self.slot as &mut dyn crate::Model, &mut self.child]
                .into_iter()
                .nth(at)
        }
        fn hand(&self, at: usize) -> Option<crate::Hand> {
            (at == 1).then_some(crate::Hand::Set)
        }
        fn changed_inside(&mut self, _: usize, _: &[usize], _: crate::Change<'_>) {
            self.heard += 1;
        }
    }

    /// The walk reaches only a part its holder gives a hand on, changes that very instance,
    /// and the holder hears of it; a slot with no hand is never reached, even by its index.
    #[test]
    fn a_change_inside_reaches_only_a_part_given_a_hand() {
        use crate::{Change, Hand, change_inside, reaches};
        let mut h = Holder::default();
        assert!(!reaches(&h, &[0], Hand::Switch) && reaches(&h, &[1], Hand::Set));
        assert!(!reaches(&h, &[1, 0], Hand::Switch), "a leaf gives no hand");
        assert!(!change_inside(&mut h, &[0], Change::Set(&[5.])));
        assert!(change_inside(&mut h, &[1], Change::Set(&[5.])));
        assert!(change_inside(
            &mut h,
            &[1],
            Change::Switch { index: 0, on: true }
        ));
        assert_eq!(
            (h.slot.x, h.child.x, h.child.on, h.heard),
            (0., 5., true, 2)
        );
    }
}
