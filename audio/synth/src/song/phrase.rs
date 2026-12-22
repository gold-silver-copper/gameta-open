//! Finite phrases in score time, before choosing a node or a performance.
//! A phrase has a span even if nothing plays. Composition keeps writing order
//! (also the tie break at simultaneous attacks), not chronological order.
//!
//! ```
//! use song::{Beat, phrase::Phrase};
//! # fn main() -> Result<(), song::phrase::Error> {
//! let q = Beat::parts::<4>(1);
//! let call = Phrase::line("beacon", q, [(2, Some(71)), (1, None), (3, Some(72))])?;
//! let answer = call.retrograde()?.map(|p| p - 12).stretch(Beat::whole(2))?;
//! let duet = call.over(&answer);
//! assert_eq!(duet.span(), Beat::whole(3));
//! assert_eq!(duet.sounding(q).count(), 2);
//! # Ok(()) }
//! ```
use super::{Beat, TimeError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Time(TimeError),
    NonPositive(Beat),
    Outside { from: Beat, to: Beat },
}

impl From<TimeError> for Error {
    fn from(e: TimeError) -> Self {
        Self::Time(e)
    }
}

/// A source location, not a unique performance id. Reprises share it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Source {
    pub name: &'static str,
    /// Zero-based, including rests in the original line.
    pub step: usize,
}

/// The interval is half open. Times are relative to the enclosing phrase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event<T> {
    pub from: Beat,
    pub to: Beat,
    pub source: Source,
    pub value: T,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phrase<T> {
    span: Beat,
    events: Vec<Event<T>>,
}

impl<T> Phrase<T> {
    /// Consecutive `(units, hit)` pairs. `None` advances without sounding;
    /// an empty line is the identity for both `then` and `over`.
    pub fn line(
        name: &'static str,
        unit: Beat,
        steps: impl IntoIterator<Item = (u32, Option<T>)>,
    ) -> Result<Self, Error> {
        if unit <= Beat::ZERO {
            return Err(Error::NonPositive(unit));
        }
        let mut span = Beat::ZERO;
        let mut events = Vec::new();
        for (step, (n, hit)) in steps.into_iter().enumerate() {
            if n == 0 {
                return Err(Error::NonPositive(Beat::ZERO));
            }
            let from = span;
            span = span.checked_add(unit.checked_mul(Beat::whole(i64::from(n)))?)?;
            if let Some(value) = hit {
                events.push(Event {
                    from,
                    to: span,
                    source: Source { name, step },
                    value,
                });
            }
        }
        Ok(Self { span, events })
    }

    pub fn span(&self) -> Beat {
        self.span
    }

    pub fn events(&self) -> &[Event<T>] {
        &self.events
    }

    /// Written activity at a beat, not a claim about release tails or audibility.
    pub fn sounding(&self, at: Beat) -> impl Iterator<Item = &Event<T>> {
        self.events
            .iter()
            .filter(move |e| e.from <= at && at < e.to)
    }

    /// Change the material independently of timing. For example, map every
    /// pitch to a kick to double a rhythm, or to a hit carrying a gesture.
    pub fn map<U>(&self, f: impl Fn(&T) -> U) -> Phrase<U> {
        Phrase {
            span: self.span,
            events: self
                .events
                .iter()
                .map(|e| Event {
                    from: e.from,
                    to: e.to,
                    source: e.source,
                    value: f(&e.value),
                })
                .collect(),
        }
    }
}

impl<T: Clone> Phrase<T> {
    pub fn over(&self, other: &Self) -> Self {
        let mut out = self.clone();
        out.span = self.span.max(other.span);
        out.events.extend_from_slice(other.events());
        out
    }

    pub fn then(&self, other: &Self) -> Result<Self, Error> {
        let mut out = self.clone();
        out.span = self.span.checked_add(other.span)?;
        for e in other.events() {
            out.events.push(Event {
                from: self.span.checked_add(e.from)?,
                to: self.span.checked_add(e.to)?,
                ..e.clone()
            });
        }
        Ok(out)
    }

    /// Mirror intervals about the whole span, including leading and trailing
    /// rests. The performance of each hit still runs forward.
    pub fn retrograde(&self) -> Result<Self, Error> {
        let mut out = self.clone();
        for e in &mut out.events {
            (e.from, e.to) = (self.span.checked_sub(e.to)?, self.span.checked_sub(e.from)?);
        }
        Ok(out)
    }

    pub fn stretch(&self, by: Beat) -> Result<Self, Error> {
        if by <= Beat::ZERO {
            return Err(Error::NonPositive(by));
        }
        let mut out = self.clone();
        out.span = self.span.checked_mul(by)?;
        for e in &mut out.events {
            e.from = e.from.checked_mul(by)?;
            e.to = e.to.checked_mul(by)?;
        }
        Ok(out)
    }

    /// Cut and rebase. A hit crossing the left edge is reattacked at zero;
    /// this is not a seek into a running instrument.
    pub fn fragment(&self, from: Beat, to: Beat) -> Result<Self, Error> {
        if from < Beat::ZERO || to < from || to > self.span {
            return Err(Error::Outside { from, to });
        }
        let mut events = Vec::new();
        for e in self.events() {
            let (a, b) = (from.max(e.from), to.min(e.to));
            if a < b {
                events.push(Event {
                    from: a.checked_sub(from)?,
                    to: b.checked_sub(from)?,
                    ..e.clone()
                });
            }
        }
        Ok(Self {
            span: to.checked_sub(from)?,
            events,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const Q: Beat = Beat::parts::<3>(1);
    fn call() -> Phrase<i32> {
        Phrase::line("call", Q, [(1, None), (2, Some(62)), (2, None)]).unwrap()
    }

    #[test]
    fn silences_survive_composition() {
        let a = call();
        let b = Phrase::line("tail", Q, [(1, None)]).unwrap();
        let long = a.then(&b).unwrap();
        assert_eq!(long.events(), a.events());
        assert_ne!(
            long.then(&a).unwrap().events(),
            a.then(&a).unwrap().events()
        );
        assert_eq!(a.over(&long).span(), long.span());
        assert_eq!(
            a.then(&b).unwrap().then(&a).unwrap(),
            a.then(&b.then(&a).unwrap()).unwrap()
        );
    }

    #[test]
    fn exact_transformations_preserve_authorship() {
        let a = call();
        let b = a.stretch(Beat::parts::<2>(3)).unwrap().map(|v| v + 5);
        let both = b.over(&a);
        assert_eq!(both.retrograde().unwrap().retrograde().unwrap(), both);
        assert_eq!(both.sounding(Beat::whole(1)).count(), 1);
        let cut = both.fragment(Q, Beat::whole(1)).unwrap();
        assert_eq!(cut.sounding(Beat::ZERO).count(), 1);
        assert_eq!(cut.sounding(cut.span()).count(), 0);
        assert_eq!(
            cut.sounding(Q).map(|e| e.value).collect::<Vec<_>>(),
            [67, 62]
        );
        assert!(cut.events().iter().all(|e| e.source
            == Source {
                name: "call",
                step: 1
            }));
        assert!(a.fragment(Q, Q).unwrap().events().is_empty());
    }

    #[test]
    fn bad_clocks_do_not_mutate_the_source() {
        let a = call();
        assert!(a.stretch(Beat::ZERO).is_err());
        assert!(a.fragment(Q, Beat::ZERO).is_err());
        assert!(a.stretch(Beat::whole(i64::MAX)).is_err());
        assert_eq!(a, call());
    }
}
