//! Notes in time, and numbers over it.

use crate::pattern::time::{Q, Refused, refuse};

/// A note placed in a song: from, how long, what.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed<T> {
    pub at: Q,
    pub len: Q,
    pub v: T,
}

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

    pub fn points(&self) -> &[(Q, f32)] {
        &self.points
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}
