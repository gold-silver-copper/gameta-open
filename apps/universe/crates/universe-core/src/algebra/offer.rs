//! A part of a form that is a lens of its own, offered as that lens: the sub-formula as it
//! runs in the form that holds it, with the held value it moves on (if any): every member's
//! value and the watched member's in time. Nothing beside the form runs it; it is read from
//! the run after each step.

use super::{Op, Run, Stat, glyph};
use crate::units::Measure;
use crate::{Axis, Model, Observable, Plot, Series, Stage, Trace, ink};

/// How many of the watched member's values a part offered keeps.
const KEPT: usize = 400;

#[derive(Clone)]
pub struct Offer {
    /// The lens the part is.
    pub key: &'static str,
    /// The part's node in the form.
    pub node: usize,
    name: &'static str,
    unit: Measure,
    /// The first held value (or integral) the part moves on, with its name and unit.
    into: Option<(usize, &'static str, Measure)>,
    /// Every member's value of the part and of what it moves on, as of `read` (one member
    /// for a form of one piece).
    values: [Vec<f64>; 2],
    /// The watched member's values in time: (time, value), of the part and of what it moves.
    trace: [Vec<[f64; 2]>; 2],
    /// The run's tick and round the values were read at.
    read: Option<(u64, u64)>,
    /// The part's own picture (its card's glyph, large) as of `read`, for a form of one piece.
    picture: Stage,
}

impl Offer {
    /// The part at node `node` of `run`, the lens `key`.
    pub fn new(key: &'static str, node: usize, run: &Run) -> Self {
        let n = run.form.nodes.get(node);
        let name = n
            .map(|n| {
                if n.name.is_empty() {
                    n.part.map_or("", |p| p.name)
                } else {
                    n.name
                }
            })
            .unwrap_or("");
        let form = &run.form;
        let into = form
            .nodes
            .iter()
            .enumerate()
            .filter(|(h, n)| *h != node && matches!(n.op, Op::Hold | Op::Integral))
            .find(|(_, n)| {
                n.args
                    .first()
                    .is_some_and(|&rate| form.below(rate).contains(&node))
            })
            .map(|(h, n)| (h, n.name, n.unit));
        let mut o = Self {
            key,
            node,
            name,
            unit: n.map_or(Measure::PURE, |n| n.unit),
            into,
            values: [Vec::new(), Vec::new()],
            trace: [Vec::new(), Vec::new()],
            read: None,
            picture: Stage::default(),
        };
        o.read(run);
        o
    }

    /// Read the part's values from the run: every member's once a tick (each instant for a
    /// form without ticks), the watched member's each step.
    pub fn read(&mut self, run: &Run) {
        let now = (run.tick, run.round);
        let nodes: Vec<usize> = std::iter::once(self.node)
            .chain(self.into.map(|i| i.0))
            .collect();
        if run.form.pieces() <= 1 {
            for (v, &i) in self.values.iter_mut().zip(&nodes) {
                *v = vec![run.value(i)];
            }
            let (w, h) = (crate::WIDTH, crate::HEIGHT);
            self.picture = Stage::default();
            glyph::glyph(
                run,
                self.node,
                &mut self.picture,
                [w * 0.2, h * 0.08],
                [w * 0.8, h * 0.56],
                glyph::ink_of(run.form.nodes.get(self.node).map_or(Op::Sum, |n| n.op)),
            );
        } else if self.read != Some(now) || self.values.first().is_none_or(Vec::is_empty) {
            for (v, c) in self.values.iter_mut().zip(run.columns(&nodes)) {
                *v = c;
            }
        }
        let back = run.t()
            < self
                .trace
                .first()
                .and_then(|t| t.last())
                .map_or(0., |p| p[0]);
        let again = self.read.is_some_and(|(_, r)| r != now.1);
        self.read = Some(now);
        for (tr, &i) in self.trace.iter_mut().zip(&nodes) {
            if back || again {
                tr.clear();
            }
            // A read with no time gone by since the last keeps nothing more.
            crate::kit::timed(tr, [run.t(), run.value(i)]);
            if tr.len() > KEPT {
                tr.drain(..tr.len() - KEPT);
            }
        }
    }

    /// What the view is mostly of: the held value the part moves on, else the part.
    fn main(&self) -> usize {
        usize::from(self.into.is_some())
    }
}

/// The last value of a trace.
fn last(tr: &[[f64; 2]]) -> f64 {
    tr.last().map_or(0., |p| p[1])
}

impl Model for Offer {
    fn set(&mut self, _: &[f64]) {}
    fn step(&mut self, _: crate::Dt) {}
    fn observables(&self) -> Vec<Observable> {
        let [part, moved] = &self.trace;
        let mut out = vec![Observable::bare(self.name, last(part)).handed(self.unit)];
        if let Some((_, name, unit)) = self.into {
            out.push(Observable::bare(name, last(moved)).handed(unit));
        }
        let xs = self.values.get(self.main()).map_or(&[][..], |v| &v[..]);
        if xs.len() > 1 {
            let mean = xs.iter().sum::<f64>() / xs.len() as f64;
            let unit = self.into.map_or(self.unit, |i| i.2);
            out.push(Observable::bare("mean of every member", mean).handed(unit));
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let (w, h) = (crate::WIDTH, crate::HEIGHT);
        let (l, r) = (w * 0.08, w * 0.92);
        let many = self.values.first().is_some_and(|v| v.len() > 1);
        // Every member's value large, then the watched member's in time; the part's own
        // values in a thin strip at the foot when it moves a held value.
        let mut top = h * 0.08;
        if many {
            let xs = self.values.get(self.main()).map_or(&[][..], |v| &v[..]);
            glyph::histogram(
                stage,
                xs,
                [l, top],
                [r, h * 0.56],
                ink::GOLD,
                Stat::Mean,
                0.,
            );
            top = h * 0.62;
        } else if !self.picture.sprites.is_empty() {
            // The part's own picture above its values in time.
            stage.sprites.extend(self.picture.sprites.iter().cloned());
            stage.tags.extend(self.picture.tags.iter().cloned());
            top = h * 0.62;
        }
        let foot = if self.into.is_some() {
            h * 0.8
        } else {
            h * 0.92
        };
        let tr = self.trace.get(self.main()).map_or(&[][..], |t| &t[..]);
        glyph::trace(stage, tr, [l, top], [r, foot], ink::GOLD);
        if let Some(p) = tr.last() {
            let (lo, hi) = tr
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| {
                    (a.min(q[1]), b.max(q[1]))
                });
            let y = foot - ((p[1] - lo) / (hi - lo).max(1e-30)) as f32 * (foot - top);
            stage.disc([r, y], 0.008 * h, ink::GOLD, 0.95, 0.6);
        }
        if self.into.is_some() {
            let [part, _] = &self.trace;
            glyph::trace(stage, part, [l, h * 0.84], [r, h * 0.92], ink::DIM);
        }
    }
    fn plot(&self) -> Plot {
        let (name, unit) = self.into.map_or((self.name, self.unit), |i| (i.1, i.2));
        let tr = self.trace.get(self.main()).map_or(&[][..], |t| &t[..]);
        Plot {
            x: Axis::around("time", tr.iter().map(|p| p[0])).word("s"),
            y: Axis::around(name, tr.iter().map(|p| p[1])).unit(unit),
            series: vec![Series::measured(name, Trace::Line, tr.to_vec(), ink::GOLD)],
        }
    }
}
