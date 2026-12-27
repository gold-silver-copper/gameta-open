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

    /// Where it is at `t` (none: it has no points).
    pub fn at(&self, t: Q) -> Option<f32> {
        let k = self.points.partition_point(|p| p.0 <= t);
        let before = k.checked_sub(1).and_then(|k| self.points.get(k));
        match (before, self.points.get(k)) {
            (Some(a), Some(b)) => {
                let along = (t.to_f64() - a.0.to_f64()) / (b.0.to_f64() - a.0.to_f64());
                Some(a.1 + (b.1 - a.1) * along as f32)
            }
            (a, b) => a.or(b).map(|p| p.1),
        }
    }

    /// This line and another as one, `how` they are together at every point
    /// of either.
    pub fn with(
        &self,
        other: &Line,
        how: impl Fn(Option<f32>, Option<f32>) -> f32,
    ) -> Result<Line, Refused> {
        let mut times: Vec<Q> = (self.points.iter().chain(&other.points))
            .map(|p| p.0)
            .collect();
        times.sort();
        times.dedup();
        let mut out = Line::new();
        for t in times {
            out.to(t, how(self.at(t), other.at(t)))?;
        }
        Ok(out)
    }

    pub fn points(&self) -> &[(Q, f32)] {
        &self.points
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}
