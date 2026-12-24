//! Sections own time. A section is a span of the song; what is written in it
//! is placed either on its bars ([`Section::tile`]: a pattern repeating a
//! bar at a time from the section's start) or across its whole length
//! ([`Section::stretch`]: one cycle of the pattern is the section, so a
//! build's ramp, roll and sweep arrive whatever its length). Each placement
//! states what happens to an event still sounding where the section ends
//! ([`Handoff`]).

use crate::pattern::pat::{Pat, onsets};
use crate::pattern::time::{Q, Refused, Span, refuse};

/// What an event still sounding at its section's end does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handoff {
    /// It stops there.
    Cut,
    /// It sounds its whole length into what follows.
    Ring,
}

/// A note placed in a song: from, how long, what.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed<T> {
    pub at: Q,
    pub len: Q,
    pub v: T,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section<K> {
    pub kind: K,
    pub span: Span,
}

/// Sections one after another from bar 0, each so long; refused for a
/// length that is not positive.
pub fn sections<K: Copy>(plan: &[(K, Q)]) -> Result<Vec<Section<K>>, Refused> {
    let mut at = Q::ZERO;
    let mut out = Vec::new();
    for (kind, len) in plan {
        let to = at.plus(*len)?;
        out.push(Section {
            kind: *kind,
            span: Span::new(at, to)?,
        });
        at = to;
    }
    Ok(out)
}

impl<K: Copy> Section<K> {
    pub fn len(&self) -> Result<Q, Refused> {
        self.span.len()
    }

    /// Sixteenth `i` of the section, from its start.
    pub fn sixteenth(&self, i: i64) -> Result<Q, Refused> {
        self.span.from().plus(Q::sixteenths(i))
    }

    /// How many whole sixteenths it lasts.
    pub fn sixteenths(&self) -> Result<i64, Refused> {
        Ok(self.len()?.times(16)?.floor())
    }

    /// The point `x` (0 its start, 1 its end) of the section.
    pub fn at(&self, x: Q) -> Result<Q, Refused> {
        if x < Q::ZERO || x > Q::BAR {
            return refuse(format!("{x:?} is outside a section"));
        }
        self.span.from().plus(self.len()?.scale(x)?)
    }

    fn hand<T>(&self, at: Q, len: Q, v: T, h: Handoff) -> Result<Placed<T>, Refused> {
        let len = match h {
            Handoff::Ring => len,
            Handoff::Cut => len.min(self.span.to().minus(at)?),
        };
        Ok(Placed { at, len, v })
    }

    /// `p` a bar at a time from the section's start, its notes starting in
    /// the section; each one ends as `h` says.
    pub fn tile<T: Clone>(&self, p: &Pat<T>, h: Handoff) -> Result<Vec<Placed<T>>, Refused> {
        let start = self.span.from();
        let local = Span::new(Q::ZERO, self.len()?)?;
        onsets(p, local)?
            .into_iter()
            .map(|e| {
                let at = start.plus(e.whole.from())?;
                self.hand(at, e.whole.len()?, e.v, h)
            })
            .collect()
    }

    /// One cycle of `p` over the whole section; each note ends as `h` says.
    pub fn stretch<T: Clone>(&self, p: &Pat<T>, h: Handoff) -> Result<Vec<Placed<T>>, Refused> {
        let len = self.len()?;
        onsets(p, Span::new(Q::ZERO, Q::BAR)?)?
            .into_iter()
            .map(|e| {
                let at = self.span.from().plus(e.whole.from().scale(len)?)?;
                self.hand(at, e.whole.len()?.scale(len)?, e.v, h)
            })
            .collect()
    }
}

/// Steps over time: (from when, value) held until the next (a gate's
/// thresholds). Written in order; a later value at the same time replaces
/// the earlier, and one written before an earlier time is refused where it
/// is lowered.
pub type Points = Vec<(Q, f32)>;

/// A number over time, linear between its points and held outside them:
/// built only forward, each point after the last; a jump is a step over an
/// edge the writer states.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Line {
    points: Vec<(Q, f32)>,
}

impl Line {
    pub fn new() -> Line {
        Line::default()
    }

    /// `v` at `t`, linear from the last point; refused unless `t` is after
    /// the last point.
    pub fn to(&mut self, t: Q, v: f32) -> Result<(), Refused> {
        if !v.is_finite() {
            return refuse(format!("a line to {v}"));
        }
        if let Some((last, _)) = self.points.last()
            && t <= *last
        {
            return refuse(format!("a line's point at {t:?} not after {last:?}"));
        }
        self.points.push((t, v));
        Ok(())
    }

    /// `v` reached at `t`: where the line already stands at `t` with
    /// another value, it steps there over `edge` after `t`.
    pub fn reach(&mut self, t: Q, v: f32, edge: Q) -> Result<(), Refused> {
        match self.points.last().copied() {
            Some((last, was)) if last == t => {
                if was.to_bits() == v.to_bits() {
                    Ok(())
                } else {
                    self.to(t.plus(edge)?, v)
                }
            }
            _ => self.to(t, v),
        }
    }

    /// From `a` at the section's start to `b` at its end.
    pub fn ramp<K: Copy>(
        &mut self,
        s: &Section<K>,
        a: f32,
        b: f32,
        edge: Q,
    ) -> Result<(), Refused> {
        self.reach(s.span.from(), a, edge)?;
        self.to(s.span.to(), b)
    }

    /// `v` held over the section.
    pub fn hold<K: Copy>(&mut self, s: &Section<K>, v: f32, edge: Q) -> Result<(), Refused> {
        self.ramp(s, v, v, edge)
    }

    pub fn points(&self) -> &[(Q, f32)] {
        &self.points
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}
