//! Graph paper: a box on the stage that a window of the (x, y) plane is drawn in, with its
//! axes, their ticks, curves cut where they leave the box, and bars.

use crate::{Anchor, Rgb, Stage, ink};

/// A window of the plane drawn in a box of the stage (y up in the plane, down on the stage).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: (f64, f64),
    pub y: (f64, f64),
    pub min: [f32; 2],
    pub max: [f32; 2],
}

/// The usual box: most of the stage, room left for the cards either side.
const BOX: ([f32; 2], [f32; 2]) = ([0.3, 0.1], [1.3, 0.88]);

impl Frame {
    /// The window `x` by `y` drawn in the box `min`..`max` (the window not checked: give it
    /// a span).
    pub const fn in_box(min: [f32; 2], max: [f32; 2], x: (f64, f64), y: (f64, f64)) -> Self {
        Self { x, y, min, max }
    }

    /// The window `x` by `y` in the usual box.
    pub fn new(x: (f64, f64), y: (f64, f64)) -> Self {
        let span = |(a, b): (f64, f64)| {
            if b - a > 1e-12 && a.is_finite() && b.is_finite() {
                (a, b)
            } else {
                (a.min(0.) - 1., b.max(0.) + 1.)
            }
        };
        Self {
            x: span(x),
            y: span(y),
            min: BOX.0,
            max: BOX.1,
        }
    }

    /// The stage's place of the point `p`.
    pub fn at(&self, p: [f64; 2]) -> [f32; 2] {
        let fx = ((p[0] - self.x.0) / (self.x.1 - self.x.0)) as f32;
        let fy = ((p[1] - self.y.0) / (self.y.1 - self.y.0)) as f32;
        [
            self.min[0] + (self.max[0] - self.min[0]) * fx,
            self.max[1] - (self.max[1] - self.min[1]) * fy,
        ]
    }

    /// The x axis (at y = 0, or along the bottom when zero is out of sight) with its ticks
    /// numbered, and the y axis at x = 0 when it is in sight.
    pub fn axes(&self, stage: &mut Stage) {
        let y0 = if self.y.0 <= 0. && self.y.1 >= 0. {
            0.
        } else {
            self.y.0
        };
        stage.line(
            self.at([self.x.0, y0]),
            self.at([self.x.1, y0]),
            0.002,
            ink::MUTED,
            0.9,
            0.,
        );
        if self.x.0 < 0. && self.x.1 > 0. {
            stage.line(
                self.at([0., self.y.0]),
                self.at([0., self.y.1]),
                0.002,
                ink::DIM,
                0.9,
                0.,
            );
        }
        let step = tick_step(self.x.1 - self.x.0, 4.);
        let mut v = (self.x.0 / step).ceil() * step;
        while v <= self.x.1 + 1e-9 {
            let p = self.at([v, y0]);
            stage.line(
                [p[0], p[1] - 0.01],
                [p[0], p[1] + 0.01],
                0.002,
                ink::MUTED,
                0.9,
                0.,
            );
            stage.tag(
                [p[0], p[1] + 0.05],
                crate::short(v),
                ink::MUTED,
                Anchor::Middle,
            );
            v += step;
        }
    }

    /// The box's left and bottom edges as plain axes (no ticks).
    pub fn axes_plain(&self, stage: &mut Stage) {
        let corner = [self.min[0], self.max[1]];
        stage.line(corner, self.max, 0.002, ink::DIM, 1., 0.);
        stage.line(corner, self.min, 0.002, ink::DIM, 1., 0.);
    }

    /// The curve through `pts`, cut where it leaves the window's heights.
    pub fn curve(&self, stage: &mut Stage, pts: &[[f64; 2]], half: f32, color: Rgb, alpha: f32) {
        for piece in clipped(pts, self.y.0, self.y.1) {
            let line: Vec<[f32; 2]> = piece.iter().map(|p| self.at(*p)).collect();
            stage.path(&line, half, color, alpha, 0.3);
        }
    }

    /// A band of heights `lo`..`hi` across the whole window.
    pub fn level_band(&self, stage: &mut Stage, lo: f64, hi: f64, color: Rgb, alpha: f32) {
        let (lo, hi) = (lo.max(self.y.0), hi.min(self.y.1));
        if hi > lo {
            stage.rect(
                self.at([self.x.0, hi]),
                self.at([self.x.1, lo]),
                0.,
                color,
                alpha,
                0.,
            );
        }
    }

    /// A band of x from `lo` to `hi` the window's whole height.
    pub fn width_band(&self, stage: &mut Stage, lo: f64, hi: f64, color: Rgb, alpha: f32) {
        let (lo, hi) = (lo.max(self.x.0), hi.min(self.x.1));
        if hi > lo {
            stage.rect(
                self.at([lo, self.y.1]),
                self.at([hi, self.y.0]),
                0.,
                color,
                alpha,
                0.,
            );
        }
    }

    /// Bars standing on height 0, each `[middle, height]` of `bars` (as
    /// [`crate::algebra::ensemble::density_bars`] gives them) `width` wide in x.
    pub fn bars(&self, stage: &mut Stage, bars: &[[f64; 2]], width: f64, c: Rgb, alpha: f32) {
        for &[x, h] in bars.iter().filter(|b| b[1] > 0.) {
            let (a, b) = (self.at([x - width / 2., h]), self.at([x + width / 2., 0.]));
            stage.rect(a, b, 0.003, c, alpha, 0.2);
        }
    }
}

/// A round step between ticks (1, 2 or 5 times a power of ten) that gives about `ticks`
/// across `span`, never more.
pub fn tick_step(span: f64, ticks: f64) -> f64 {
    let raw = (span / ticks).max(1e-9);
    let ten = 10f64.powf(raw.log10().floor());
    [1., 2., 5., 10.]
        .into_iter()
        .map(|m| m * ten)
        .find(|s| *s >= raw)
        .unwrap_or(10. * ten)
}

/// The pieces of the curve through `pts` that lie between heights `lo` and `hi`, each cut where
/// it crosses out (a curve leaving its box is not drawn flat along its edge).
pub fn clipped(pts: &[[f64; 2]], lo: f64, hi: f64) -> Vec<Vec<[f64; 2]>> {
    let inside = |p: &[f64; 2]| p[1] >= lo && p[1] <= hi;
    // Where the segment p→q meets the nearer edge it crosses.
    let cut = |p: [f64; 2], q: [f64; 2]| {
        let edge = if p[1].max(q[1]) > hi { hi } else { lo };
        let f = if (q[1] - p[1]).abs() > 0. {
            ((edge - p[1]) / (q[1] - p[1])).clamp(0., 1.)
        } else {
            0.
        };
        [p[0] + (q[0] - p[0]) * f, edge]
    };
    let mut out: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut now: Vec<[f64; 2]> = Vec::new();
    let mut last: Option<[f64; 2]> = None;
    for &p in pts {
        if !p[1].is_finite() {
            last = None;
            if now.len() > 1 {
                out.push(std::mem::take(&mut now));
            }
            now.clear();
            continue;
        }
        match (last, inside(&p)) {
            (Some(l), true) if !inside(&l) => now.push(cut(l, p)),
            (Some(l), false) if inside(&l) => {
                now.push(cut(l, p));
                out.push(std::mem::take(&mut now));
            }
            _ => {}
        }
        if inside(&p) {
            now.push(p);
        }
        last = Some(p);
    }
    if now.len() > 1 {
        out.push(now);
    }
    out
}

/// The heights `ys` with a little room above and below (the finite ones).
pub fn room(ys: impl Iterator<Item = f64>) -> (f64, f64) {
    let (lo, hi) = ys
        .filter(|y| y.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), y| {
            (l.min(y), h.max(y))
        });
    if lo > hi {
        return (-1., 1.);
    }
    let pad = ((hi - lo) * 0.1).max(1e-6);
    (lo - pad, hi + pad)
}

/// `n` + 1 points of `f` from `a` to `b`.
pub fn sample(a: f64, b: f64, n: usize, f: impl Fn(f64) -> f64) -> Vec<[f64; 2]> {
    (0..=n)
        .map(|i| {
            let x = a + (b - a) * i as f64 / n.max(1) as f64;
            [x, f(x)]
        })
        .collect()
}
