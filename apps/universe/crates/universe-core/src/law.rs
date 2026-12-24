//! A concept's law as code a higher lens calls, never rewrites.
//!
//! A concept whose lens computes something a higher lens needs (the limit inside the
//! derivative, a root inside the quadratic, vectors added inside a sum of forces) gives that
//! answer through one [`Law`] of its own: a `static` private to the concept's file, so no
//! other file can hand an answer in its name. Its function, the law's one entry point, ends
//! in [`Law::gives`]:
//!
//! ```
//! use universe_core::law::Law;
//! static ROOT: Law = Law::new("roots");
//! /// The n-th root of a by its sides made equal (a > 0).
//! pub fn root(a: f64, n: u32) -> f64 {
//!     let n = f64::from(n);
//!     let mut x = 1. + (a - 1.) / n;
//!     for _ in 0..60 {
//!         x = ((n - 1.) * x + a / x.powf(n - 1.)) / n;
//!     }
//!     ROOT.gives(x)
//! }
//! assert!((root(9., 2) - 3.).abs() < 1e-12);
//! // The gate hands the higher lens a wrong root: whatever it computes through the call moves.
//! let wrong = universe_core::law::wrong("roots", || root(9., 2));
//! assert!((wrong - 3.).abs() > 0.5);
//! ```
//!
//! The gate proves a link `lens <- key` made this way ([`crate::gate::judge`]): run as it is,
//! every row with a law agrees with it and `key`'s law answered (its [`tally`]); run again with
//! `key`'s law giving a wrong answer ([`wrong`]), some row leaves its law. A row's prediction is
//! the pinned statement, computed apart, never through the call, so it does not move with it.
//! A form's part is the same idea inside a form: the lower lens offers a builder that puts its
//! own law into the higher form, marked at its entry point ([`crate::Lens::offer`]); taking the
//! marked node away is the wrong answer there; the gate also asks the marked node wrong (the
//! form's evaluator gives it times [`WRONG_BY`] while [`wrong`] asks for its key), so a part a
//! form cannot do without (a sine inside a length divided by) is proven the same way.
//!
//! A theorem's code is the fourth shape: a theorem promises something exists on any run that
//! meets its conditions (the mean value theorem: a c between a and b where the slope is the
//! chord's), and its code finds it ([`Law::theorem`]; what it found leaves through
//! [`Law::gives`], `None` when it found nothing). A higher lens calls it on its own run, shows
//! what it finds, and checks it against what the theorem promises, apart, in one row marked as
//! that check ([`crate::Row::checks`]: the slope there, measured, against the chord's): a wrong
//! finding moves that row off its law, which is the gate's proof. A theorem's code that finds
//! nothing on a run says so (shown as found nothing, with no check).
//!
//! ```
//! use universe_core::law::Law;
//! static MVT: Law = Law::theorem("mean-value");
//! /// Where between a and b the slope of `f` is its chord's, by halving the gap (None if the
//! /// gap keeps its sign).
//! pub fn promised_c(f: impl Fn(f64) -> f64 + Copy, a: f64, b: f64) -> Option<f64> {
//!     let chord = (f(b) - f(a)) / (b - a);
//!     let gap = |x: f64| (f(x + 1e-6) - f(x - 1e-6)) / 2e-6 - chord;
//!     let (mut l, mut h) = (a, b);
//!     if gap(l).signum() == gap(h).signum() {
//!         return MVT.gives(None);
//!     }
//!     for _ in 0..60 {
//!         let m = (l + h) / 2.;
//!         if gap(m).signum() == gap(l).signum() { l = m } else { h = m }
//!     }
//!     MVT.gives(Some((l + h) / 2.))
//! }
//! let c = promised_c(|x| x * x, 0., 2.);
//! assert!(c.is_some_and(|c| (c - 1.).abs() < 1e-6));
//! let wrong = universe_core::law::wrong("mean-value", || promised_c(|x| x * x, 0., 2.));
//! assert!(wrong.is_some_and(|c| (c - 1.).abs() > 0.2));
//! ```

use crate::units::{Q, QC, QV, Unit};
use std::cell::{Cell, RefCell};

/// The answer a wrong law gives: the right one times this.
pub const WRONG_BY: f64 = 1.3;

/// One concept's law, as code: its lens's key. Keep it private to the concept's file.
#[derive(Debug)]
pub struct Law {
    pub key: &'static str,
    /// A theorem's code, run as a check ([`Law::theorem`]), not a law computing a value.
    pub theorem: bool,
}

impl Law {
    pub const fn new(key: &'static str) -> Self {
        Self {
            key,
            theorem: false,
        }
    }
    /// A theorem's code: what it finds on a run (an `Option` through [`Law::gives`]) is the
    /// witness the theorem promises, shown by the lens that calls it and checked there against
    /// the promise ([`crate::Row::checks`]).
    pub const fn theorem(key: &'static str) -> Self {
        Self { key, theorem: true }
    }
    /// The law's answer leaving its code: counted for the gate, and wrong while the gate asks
    /// for it wrong.
    pub fn gives<T: Answer>(&'static self, out: T) -> T {
        let at = std::ptr::from_ref(self) as usize;
        CALLS.with(|c| {
            if let Ok(mut c) = c.try_borrow_mut() {
                match c.iter_mut().find(|a| a.key == self.key && a.law == at) {
                    Some(a) => a.times += 1,
                    None => c.push(Answered {
                        key: self.key,
                        law: at,
                        times: 1,
                        theorem: self.theorem,
                    }),
                }
            }
        });
        if ASKED.with(Cell::get) == Some((self.key, None)) {
            out.wrong()
        } else {
            out
        }
    }
}

/// What is asked wrong (on this thread): the law of a key, and, when a node is named, only
/// that node of one running form (by the form's instance, the node's index and the place its
/// mark was made), and the nodes joined to it unless alone, and no call of the law.
pub type Asked = Option<(&'static str, Option<Node>)>;

thread_local! {
    static ASKED: Cell<Asked> = const { Cell::new(None) };
    static CALLS: RefCell<Vec<Answered>> = const { RefCell::new(Vec::new()) };
}

/// What gives wrong answers now (on this thread): what a run kept between calls was worked
/// under, so it is worked afresh when that changes.
pub fn asked() -> Asked {
    ASKED.with(Cell::get)
}

/// Whether the law of `key` gives wrong answers now (on this thread): a form's node marked as
/// that part is then evaluated wrong too.
pub fn is_wrong(key: &str) -> bool {
    asked().is_some_and(|(k, _)| k == key)
}

/// Where in the source a form's part was marked.
type Place = &'static std::panic::Location<'static>;

/// One node of one running form, asked wrong ([`wrong_node`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Node {
    /// The running form's instance ([`crate::algebra::Form::instance`]).
    pub instance: u64,
    /// The node's index in it.
    pub node: usize,
    /// Where its mark was made.
    pub at: Place,
    /// Whether the nodes joined to it ([`crate::algebra::Form::join`]) are wrong with it.
    pub joined: bool,
}

/// Whether node `i` of the form running as `instance`, marked as a part of lens `key` at `at`
/// (following node `with` when joined to it), is evaluated wrong now: its key's law is asked
/// wrong, and the wrong answer is asked of every node of that key or only of this one in that
/// instance ([`wrong_node`]).
pub fn is_wrong_node(key: &str, instance: u64, i: usize, with: Option<usize>, at: Place) -> bool {
    asked().is_some_and(|(k, node)| {
        k == key
            && node.is_none_or(|n| {
                n.instance == instance
                    && (i == n.node || (n.joined && with == Some(n.node)))
                    && std::ptr::eq(n.at, at)
            })
    })
}

/// `f` run with one node of one running form giving a wrong answer: `node`, a part of lens
/// `key`, and (when `node.joined`) the nodes joined to it; no other node, no other instance of
/// the same form, and no call of `key`'s law.
pub fn wrong_node<R>(key: &'static str, node: Node, f: impl FnOnce() -> R) -> R {
    ask(Some((key, Some(node))), f)
}

/// `f` run with the law of `key` giving wrong answers (on this thread).
pub fn wrong<R>(key: &'static str, f: impl FnOnce() -> R) -> R {
    ask(Some((key, None)), f)
}

/// `f` run with `asked` wrong in place of what was (the innermost ask holds), and what was put
/// back however `f` ends.
fn ask<R>(asked: Asked, f: impl FnOnce() -> R) -> R {
    struct Back(Asked);
    impl Drop for Back {
        fn drop(&mut self) {
            ASKED.with(|a| a.set(self.0));
        }
    }
    let _back = Back(ASKED.with(|a| a.replace(asked)));
    f()
}

/// `f` run as on a thread of its own: with nothing asked wrong, and no [`tally`] hearing it.
#[cfg(target_family = "wasm")]
pub(crate) fn apart<R>(f: impl FnOnce() -> R) -> R {
    tally(|| ask(None, f)).0
}

/// One law that answered: its key, which `static` it is (two for one key: one is a copy),
/// and how many times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answered {
    pub key: &'static str,
    pub law: usize,
    pub times: u64,
    /// A theorem's code, run as a check.
    pub theorem: bool,
}

/// `f` run, and every law that answered while it ran (on this thread), in the order first heard.
pub fn tally<R>(f: impl FnOnce() -> R) -> (R, Vec<Answered>) {
    struct Back(Option<Vec<Answered>>);
    impl Drop for Back {
        fn drop(&mut self) {
            if let Some(before) = self.0.take() {
                CALLS.with(|c| c.replace(before));
            }
        }
    }
    let mut back = Back(Some(CALLS.with(|c| c.take())));
    let out = f();
    let before = back.0.take().unwrap_or_default();
    (out, CALLS.with(|c| c.replace(before)))
}

/// What a law gives, and the wrong answer the gate puts in its place.
pub trait Answer {
    #[must_use]
    fn wrong(self) -> Self;
}

impl Answer for f64 {
    fn wrong(self) -> Self {
        self * WRONG_BY
    }
}

impl<U: Unit> Answer for Q<U> {
    fn wrong(self) -> Self {
        Q::new(self.value() * WRONG_BY)
    }
}

impl<U: Unit, const N: usize> Answer for QV<U, N> {
    fn wrong(self) -> Self {
        QV::new(self.values().map(|v| v * WRONG_BY))
    }
}

impl<U: Unit> Answer for QC<U> {
    fn wrong(self) -> Self {
        QC::new(self.re().value() * WRONG_BY, self.im().value() * WRONG_BY)
    }
}

impl<T: Answer, const N: usize> Answer for [T; N] {
    fn wrong(self) -> Self {
        self.map(Answer::wrong)
    }
}

impl<T: Answer> Answer for Vec<T> {
    fn wrong(self) -> Self {
        self.into_iter().map(Answer::wrong).collect()
    }
}

impl<T: Answer> Answer for Option<T> {
    fn wrong(self) -> Self {
        self.map(Answer::wrong)
    }
}

impl<A: Answer, B: Answer> Answer for (A, B) {
    fn wrong(self) -> Self {
        (self.0.wrong(), self.1.wrong())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static TWICE: Law = Law::new("fixture-twice");
    static COPY: Law = Law::new("fixture-twice");

    fn twice(x: f64) -> f64 {
        TWICE.gives(2. * x)
    }

    #[test]
    fn a_law_is_wrong_only_while_asked_and_only_its_own_key() {
        assert_eq!(twice(2.), 4.);
        assert!((wrong("fixture-twice", || twice(2.)) - 4. * WRONG_BY).abs() < 1e-12);
        assert_eq!(wrong("another", || twice(2.)), 4.);
        assert_eq!(twice(2.), 4.);
    }

    /// One thing is asked wrong at a time, the innermost: a law asked wrong inside a node asked
    /// wrong gives its wrong answer; what was asked before comes back however the inner run
    /// ends; and what is asked says the whole of it (a node alone or with the nodes joined to it).
    #[test]
    fn the_innermost_ask_holds_and_the_outer_comes_back() {
        let node = |joined| Node {
            instance: 1,
            node: 0,
            at: std::panic::Location::caller(),
            joined,
        };
        let inner = wrong_node("fixture-twice", node(true), || {
            wrong("fixture-twice", || twice(2.))
        });
        assert!((inner - 4. * WRONG_BY).abs() < 1e-12, "{inner}");
        let gone =
            std::panic::catch_unwind(|| wrong("fixture-twice", || panic!("a run that fails")));
        assert!(gone.is_err());
        assert_eq!(twice(2.), 4.);
        let alone = wrong_node("fixture-twice", node(false), asked);
        let joined = wrong_node("fixture-twice", node(true), asked);
        assert_ne!(alone, joined);
    }

    /// A tally whose run fails inside another gives the outer back what it had heard, and
    /// nothing of what the failed run heard.
    #[test]
    fn a_tally_that_fails_inside_another_gives_the_outer_its_calls_back() {
        static OTHER: Law = Law::new("fixture-other");
        let (_, heard) = tally(|| {
            twice(1.);
            let failed = std::panic::catch_unwind(|| {
                tally(|| {
                    OTHER.gives(1.);
                    panic!("a run that fails")
                })
            });
            assert!(failed.is_err());
        });
        let keys: Vec<&str> = heard.iter().map(|a| a.key).collect();
        assert_eq!(keys, ["fixture-twice"]);
    }

    #[test]
    fn the_tally_tells_a_copy_from_the_law() {
        let (_, heard) = tally(|| {
            twice(1.);
            twice(1.);
            COPY.gives(2.)
        });
        assert_eq!(heard.len(), 2, "{heard:?}");
        assert_eq!(heard.first().map(|a| a.times), Some(2));
        assert!(heard.iter().all(|a| a.key == "fixture-twice"));
        assert_ne!(heard.first().map(|a| a.law), heard.get(1).map(|a| a.law));
    }
}
