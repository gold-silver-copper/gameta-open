//! Each elementary formula's own picture (its glyph), drawn from the values its node and its
//! arguments took, and the order of a form's cards from what they are made of to the root.

use super::{Form, Limit, Method, Op, Pack, Run};
use crate::{Rgb, Stage, ink};

/// The ink of an elementary formula, by kind.
pub fn ink_of(op: Op) -> Rgb {
    match op {
        Op::Const(_)
        | Op::Param(_)
        | Op::Time
        | Op::Axis(_)
        | Op::Index
        | Op::Prev
        | Op::Site
        | Op::Place(_)
        | Op::Item(..) => ink::MUTED,
        Op::Sum | Op::Difference | Op::Series => ink::GOLD,
        Op::Product | Op::Quotient | Op::Neg => ink::COOL,
        Op::Sin | Op::Cos => ink::VIOLET,
        Op::Integral | Op::Iterate | Op::Neighbour(..) | Op::Hold | Op::Other | Op::Partner => {
            ink::GREEN
        }
        Op::Draw | Op::Less => ink::HOT,
        Op::Gather(_) => ink::GOLD,
        Op::Exp | Op::Ln => ink::HOT,
        Op::Sqrt | Op::Square | Op::Pow | Op::Abs => ink::WARM,
        Op::Floor | Op::Remainder | Op::Choose | Op::Factorial => ink::COOL,
        Op::Definite(_) => ink::GREEN,
        Op::Pack(_) => ink::COOL,
        Op::Limit(..) => ink::VIOLET,
        Op::Solve(..) => ink::GOLD,
        Op::Partial(_) => ink::HOT,
        Op::Atan2 => ink::VIOLET,
    }
}

/// Whether node `i` earns a card of its own in the graph: a named quantity or a part (an
/// unnamed formula is read inside its user's); in a big form the given numbers are read in
/// their users' formulas too.
pub fn shown(form: &Form, i: usize) -> bool {
    shown_in(form, i, is_big(form))
}

/// A given number, a slider, the time or a place: read in its users' formulas in a big form.
fn leaf(op: Op) -> bool {
    matches!(
        op,
        Op::Const(_)
            | Op::Param(_)
            | Op::Time
            | Op::Axis(_)
            | Op::Index
            | Op::Site
            | Op::Place(_)
            | Op::Item(..)
    )
}

/// Whether the form is big: ten named formulas or more.
pub fn is_big(form: &Form) -> bool {
    form.nodes
        .iter()
        .filter(|n| !n.name.is_empty() && !leaf(n.op))
        .count()
        >= 10
}

/// [`shown`], with the form's [`is_big`] worked out once by the caller.
pub fn shown_in(form: &Form, i: usize, big: bool) -> bool {
    form.nodes.get(i).is_some_and(|n| {
        !form.quiet.contains(&i)
            && (n.part.is_some()
                || matches!(n.op, Op::Integral | Op::Hold)
                || (!n.name.is_empty() && !(big && leaf(n.op))))
    })
}

/// The cards' places, in columns from the root (rightmost) back to what it is made of, each
/// node at its nearest distance from the root; `None` for a node without a card. Places are
/// (column, row, columns, rows in its column).
pub fn layout(form: &Form) -> Vec<Option<[usize; 4]>> {
    let n = form.nodes.len();
    let big = is_big(form);
    let shown = |i: usize| shown_in(form, i, big);
    let mut col: Vec<Option<usize>> = vec![None; n];
    let mut queue = std::collections::VecDeque::new();
    // From the root and every node nothing reads; a hidden node passes its arguments on at
    // its own distance.
    let mut read = vec![false; n];
    for node in &form.nodes {
        for &a in &node.args {
            if let Some(r) = read.get_mut(a) {
                *r = true;
            }
        }
    }
    let sinks = std::iter::once(form.root)
        .chain((0..n).filter(|&i| !read.get(i).copied().unwrap_or(true) && i != form.root));
    for s in sinks {
        if let Some(c) = col.get_mut(s) {
            *c = Some(0);
            queue.push_back(s);
        }
    }
    while let Some(i) = queue.pop_front() {
        let d = col.get(i).copied().flatten().unwrap_or(0);
        let Some(node) = form.nodes.get(i) else {
            continue;
        };
        for &a in &node.args {
            if a >= n || col.get(a).copied().flatten().is_some() {
                continue;
            }
            let step = usize::from(shown(a));
            if let Some(c) = col.get_mut(a) {
                *c = Some(d + step);
            }
            if step == 0 {
                queue.push_front(a);
            } else {
                queue.push_back(a);
            }
        }
    }
    let cols = col
        .iter()
        .enumerate()
        .filter(|(i, _)| shown(*i))
        .filter_map(|(_, c)| *c)
        .max()
        .unwrap_or(0)
        + 1;
    let mut rows = vec![0usize; cols];
    let mut out = vec![None; n];
    for i in 0..n {
        if !shown(i) {
            continue;
        }
        if let Some(c) = col.get(i).copied().flatten()
            && let Some(r) = rows.get_mut(c)
        {
            if let Some(o) = out.get_mut(i) {
                *o = Some([c, *r, cols, 0]);
            }
            *r += 1;
        }
    }
    for p in out.iter_mut().flatten() {
        p[3] = rows.get(p[0]).copied().unwrap_or(1);
    }
    out
}

/// The formula lens a node's zoom goes to: the lens its part is, else its op's kernel lens.
pub fn lens_of(form: &Form, i: usize) -> Option<&'static str> {
    let n = form.nodes.get(i)?;
    n.part.and_then(|p| p.lens).or(n.op.lens())
}

/// Node `i`'s glyph in `a`..`b`: the picture of what its formula does, from its values.
pub fn glyph(run: &Run, i: usize, stage: &mut Stage, a: [f32; 2], b: [f32; 2], c: Rgb) {
    let Some(n) = run.form.nodes.get(i) else {
        return;
    };
    let arg = |k: usize| n.args.get(k).copied();
    let h = recent(run, i);
    let (w, ht) = (b[0] - a[0], b[1] - a[1]);
    let mid = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
    match n.op {
        Op::Gather(stat) => {
            // Every member's value as a histogram, the gathered value marked on it: the
            // mean a line, the spread a band either side of the mean.
            let Some(of) = arg(0) else { return };
            let xs = run.columns(&[of]).into_iter().next().unwrap_or_default();
            histogram(stage, &xs, a, b, c, stat, run.value(i));
        }
        Op::Hold | Op::Other | Op::Partner => {
            trace(stage, &h, a, b, c);
        }
        Op::Integral => {
            // The rate's area gathered (above the axis green, below red) becomes the curve.
            let f = arg(0).map(|j| recent(run, j)).unwrap_or_default();
            let (fa, fb) = (a, [b[0], mid[1]]);
            bars(stage, &f, fa, fb);
            trace(stage, &h, [a[0], mid[1] + 0.004], b, c);
        }
        Op::Sin | Op::Cos => {
            // The turning arrow whose height is the sine, and the trace it leaves.
            let x = arg(0).map_or(0., |j| run.value(j));
            let r = (ht / 2.).min(w * 0.22);
            let o = [a[0] + r, mid[1]];
            stage.ring(o, r, 0.0012, ink::DIM, 0.8, 0.);
            let (s, co) = if n.op == Op::Sin {
                (x.sin(), x.cos())
            } else {
                (x.cos(), -x.sin())
            };
            let tip = [o[0] + r * co as f32, o[1] - r * s as f32];
            stage.arrow(o, tip, 0.0016, c, 1., 0.6);
            stage.line(tip, [a[0] + 2. * r + 0.01, tip[1]], 0.0008, c, 0.5, 0.);
            trace(stage, &h, [a[0] + 2. * r + 0.01, a[1]], b, c);
        }
        Op::Product if n.args.len() == 2 => {
            // The product as an area: one side each factor.
            let x = arg(0).map_or(0., |j| run.value(j));
            let y = arg(1).map_or(0., |j| run.value(j));
            let (bx, by) = (big(run, arg(0)), big(run, arg(1)));
            let sx = (x / bx).clamp(-1., 1.) as f32 * (w * 0.45);
            let sy = (y / by).clamp(-1., 1.) as f32 * (ht * 0.45);
            let fill = if x * y >= 0. { ink::GREEN } else { ink::HOT };
            let (p, q) = (
                [mid[0].min(mid[0] + sx), mid[1].min(mid[1] - sy)],
                [mid[0].max(mid[0] + sx), mid[1].max(mid[1] - sy)],
            );
            stage.rect(p, q, 0.002, fill, 0.35, 0.2);
            stage.line([a[0], mid[1]], [b[0], mid[1]], 0.0007, ink::DIM, 0.8, 0.);
            stage.line([mid[0], a[1]], [mid[0], b[1]], 0.0007, ink::DIM, 0.8, 0.);
        }
        Op::Sum | Op::Difference | Op::Quotient | Op::Product => {
            // The arguments as arrows head to tail along one line, and the result beneath.
            let vals: Vec<f64> = n
                .args
                .iter()
                .enumerate()
                .map(|(k, &j)| {
                    let v = run.value(j);
                    if n.op == Op::Difference && k == 1 {
                        -v
                    } else {
                        v
                    }
                })
                .collect();
            let res = run.value(i);
            let scale = vals
                .iter()
                .map(|v| v.abs())
                .chain([res.abs(), big(run, Some(i))])
                .fold(1e-30, f64::max);
            let unit = (w * 0.45) as f64 / scale;
            if matches!(n.op, Op::Sum | Op::Difference) {
                let mut x = mid[0];
                for (k, v) in vals.iter().enumerate() {
                    let y = a[1] + ht * 0.3 + (k % 2) as f32 * 0.008;
                    let e = x + (*v * unit) as f32;
                    stage.arrow(
                        [x, y],
                        [e, y],
                        0.0016,
                        ink::mix(c, ink::INK, 0.3 * k as f32),
                        0.95,
                        0.4,
                    );
                    x = e;
                }
            } else {
                for (k, v) in vals.iter().enumerate() {
                    let y = a[1] + ht * (0.2 + 0.22 * k as f32);
                    stage.arrow(
                        [mid[0], y],
                        [
                            mid[0]
                                + (*v / big(run, n.args.get(k).copied()) * (w * 0.45) as f64)
                                    as f32,
                            y,
                        ],
                        0.0016,
                        ink::MUTED,
                        0.9,
                        0.2,
                    );
                }
            }
            let y = b[1] - ht * 0.18;
            stage.arrow(
                [mid[0], y],
                [mid[0] + (res * unit) as f32, y],
                0.0024,
                c,
                1.,
                0.7,
            );
        }
        Op::Neg => {
            let x = arg(0).map_or(0., |j| run.value(j));
            let s = (x / big(run, arg(0))).clamp(-1., 1.) as f32 * w * 0.45;
            stage.arrow(
                [mid[0], mid[1] - 0.012],
                [mid[0] + s, mid[1] - 0.012],
                0.0014,
                ink::MUTED,
                0.9,
                0.,
            );
            stage.arrow(
                [mid[0], mid[1] + 0.012],
                [mid[0] - s, mid[1] + 0.012],
                0.002,
                c,
                1.,
                0.6,
            );
        }
        Op::Exp | Op::Ln | Op::Sqrt | Op::Square | Op::Abs => {
            // The function's own curve over the inputs it met, and where it is now.
            let xs: Vec<f64> = arg(0)
                .map(|j| run.history(j))
                .unwrap_or_default()
                .iter()
                .map(|p| p[1])
                .collect();
            let x = arg(0).map_or(0., |j| run.value(j));
            let (lo, hi) = xs.iter().fold((x, x), |(l, u), v| (l.min(*v), u.max(*v)));
            let (lo, hi) = if hi - lo < 1e-9 {
                (x - 1., x + 1.)
            } else {
                (lo, hi)
            };
            let f = |x: f64| match n.op {
                Op::Exp => x.exp(),
                Op::Ln => {
                    if x > 0. {
                        x.ln()
                    } else {
                        f64::NAN
                    }
                }
                Op::Sqrt => x.max(0.).sqrt(),
                Op::Abs => x.abs(),
                _ => x * x,
            };
            let pts: Vec<[f64; 2]> = (0..=40)
                .map(|k| lo + (hi - lo) * k as f64 / 40.)
                .map(|x| [x, f(x)])
                .filter(|p| p[1].is_finite())
                .collect();
            let (ylo, yhi) = pts
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, u), p| {
                    (l.min(p[1]), u.max(p[1]))
                });
            let to = |p: [f64; 2]| {
                [
                    a[0] + ((p[0] - lo) / (hi - lo)) as f32 * w,
                    b[1] - ((p[1] - ylo) / (yhi - ylo).max(1e-30)) as f32 * ht,
                ]
            };
            let line: Vec<[f32; 2]> = pts.iter().map(|p| to(*p)).collect();
            stage.path(&line, 0.0014, c, 0.9, 0.3);
            if f(x).is_finite() {
                stage.disc(to([x, f(x)]), 0.006, ink::INK, 1., 0.8);
            }
        }
        Op::Definite(k) => {
            // The integrand's curve over its range and a little beyond, the area between the
            // bounds filled (above the axis green, below red): the value is that area.
            let (Some(f), Some(lo), Some(hi)) = (arg(0), arg(1), arg(2)) else {
                return;
            };
            let (lo, hi) = (run.value(lo), run.value(hi));
            if !(lo.is_finite() && hi.is_finite()) {
                return;
            }
            let (l, u) = (lo.min(hi), lo.max(hi));
            let pad = ((u - l) * 0.15).max(1e-6);
            let (x0, x1) = (l - pad, u + pad);
            let at = |x: f64| run.across(f, k, &[x]).first().copied().unwrap_or(f64::NAN);
            let xs: Vec<f64> = (0..=48).map(|j| x0 + (x1 - x0) * j as f64 / 48.).collect();
            let pts: Vec<[f64; 2]> = xs
                .iter()
                .zip(run.across(f, k, &xs))
                .map(|(x, y)| [*x, y])
                .filter(|p| p[1].is_finite())
                .collect();
            let (ylo, yhi) = pts
                .iter()
                .fold((0f64, 0f64), |(l, u), p| (l.min(p[1]), u.max(p[1])));
            let span = (yhi - ylo).max(1e-30);
            let to = |p: [f64; 2]| {
                [
                    a[0] + ((p[0] - x0) / (x1 - x0)) as f32 * w,
                    b[1] - ((p[1] - ylo) / span) as f32 * ht,
                ]
            };
            let axis = to([x0, 0.])[1];
            for p in pts.iter().filter(|p| p[0] >= l && p[0] <= u) {
                let q = to(*p);
                let half = w / 96.;
                let fill = if p[1] >= 0. { ink::GREEN } else { ink::HOT };
                stage.rect(
                    [q[0] - half, q[1].min(axis)],
                    [q[0] + half, q[1].max(axis)],
                    0.,
                    fill,
                    0.3,
                    0.,
                );
            }
            stage.line([a[0], axis], [b[0], axis], 0.0007, ink::DIM, 0.8, 0.);
            for x in [lo, hi] {
                let top = to([x, at(x)]);
                stage.line([top[0], axis], top, 0.0009, ink::MUTED, 0.9, 0.);
            }
            let line: Vec<[f32; 2]> = pts.iter().map(|p| to(*p)).collect();
            stage.path(&line, 0.0014, c, 0.9, 0.3);
        }
        Op::Pack(p) => {
            let xs: Vec<f64> = n.args.iter().map(|&j| run.value(j)).collect();
            pack_glyph(stage, p, &xs, big(run, Some(i)), a, b, c);
        }
        Op::Limit(k, far) => {
            if let Some(l) = run.limit(i) {
                let f = |x: f64| {
                    arg(0)
                        .and_then(|j| run.across(j, k, &[x]).first().copied())
                        .unwrap_or(f64::NAN)
                };
                limit_glyph(stage, &l, far, &f, a, b, c);
            }
        }
        Op::Solve(k, method) => {
            // g's curve over the steps' reach, each step on it: Newton's tangent down to where
            // it meets the axis, bisection's middles; the root a ring on the axis.
            let (Some(g), steps) = (arg(0), run.solve_steps(i)) else {
                return;
            };
            let root = run.value(i);
            let (l, u) = steps
                .iter()
                .map(|s| s[0])
                .chain([root])
                .filter(|x| x.is_finite())
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, u), x| {
                    (l.min(x), u.max(x))
                });
            if !(l.is_finite() && u.is_finite()) {
                return;
            }
            let pad = ((u - l) * 0.15).max(1e-6 * l.abs().max(1.));
            let (x0, x1) = (l - pad, u + pad);
            let xs: Vec<f64> = (0..=48).map(|j| x0 + (x1 - x0) * j as f64 / 48.).collect();
            let pts: Vec<[f64; 2]> = xs
                .iter()
                .zip(run.across(g, k, &xs))
                .map(|(x, y)| [*x, y])
                .filter(|p| p[1].is_finite())
                .collect();
            let (ylo, yhi) = pts
                .iter()
                .fold((0f64, 0f64), |(l, u), p| (l.min(p[1]), u.max(p[1])));
            let span = (yhi - ylo).max(1e-30);
            let to = |p: [f64; 2]| {
                [
                    a[0] + ((p[0] - x0) / (x1 - x0)) as f32 * w,
                    b[1] - ((p[1] - ylo) / span).clamp(-0.1, 1.1) as f32 * ht,
                ]
            };
            stage.line(to([x0, 0.]), to([x1, 0.]), 0.0007, ink::DIM, 0.8, 0.);
            let line: Vec<[f32; 2]> = pts.iter().map(|p| to(*p)).collect();
            stage.path(&line, 0.0014, c, 0.9, 0.3);
            for (j, s) in steps.iter().enumerate() {
                let t = (j + 1) as f32 / steps.len().max(1) as f32;
                stage.line(
                    to([s[0], 0.]),
                    to([s[0], s[1]]),
                    0.0007,
                    ink::MUTED,
                    0.5,
                    0.,
                );
                if method == Method::Newton && s[2] != 0. {
                    stage.line(
                        to([s[0], s[1]]),
                        to([s[0] - s[1] / s[2], 0.]),
                        0.0009,
                        ink::GOLD,
                        0.4 + 0.5 * t,
                        0.,
                    );
                }
                stage.disc(to([s[0], s[1]]), 0.003, ink::INK, 0.4 + 0.6 * t, 0.3);
            }
            if root.is_finite() {
                stage.ring(to([root, 0.]), 0.006, 0.0012, ink::GREEN, 1., 0.6);
            }
        }
        Op::Time => {
            let r = (ht / 2.).min(w / 2.);
            stage.ring(mid, r, 0.0012, ink::DIM, 0.8, 0.);
            let ang = run.t() * std::f64::consts::TAU / 10.;
            stage.line(
                mid,
                [mid[0] + r * ang.sin() as f32, mid[1] - r * ang.cos() as f32],
                0.0016,
                c,
                1.,
                0.4,
            );
        }
        _ => {
            // A given number: a mark on a ruler from zero.
            let v = run.value(i);
            let s = (v / big(run, Some(i))).clamp(-1., 1.) as f32;
            stage.line([a[0], mid[1]], [b[0], mid[1]], 0.0008, ink::DIM, 0.8, 0.);
            stage.line(
                [mid[0], mid[1]],
                [mid[0] + s * w * 0.45, mid[1]],
                0.0026,
                c,
                0.9,
                0.4,
            );
            stage.disc([mid[0] + s * w * 0.45, mid[1]], 0.005, ink::INK, 1., 0.6);
        }
    }
}

/// An object as one picture: a complex number or a vector of two an arrow in its plane (on
/// the circle of the largest size it took), a vector of three an arrow in an oblique view of
/// its axes, a 2 by 2 matrix the unit square and what it makes of it (its columns the
/// arrows; green kept its turning, red turned it over), any other its entries as discs sized
/// by their values (green positive, red negative).
fn pack_glyph(stage: &mut Stage, p: Pack, xs: &[f64], big: f64, a: [f32; 2], b: [f32; 2], c: Rgb) {
    let (w, ht) = (b[0] - a[0], b[1] - a[1]);
    let mid = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
    let r = (w.min(ht) / 2.) * 0.9;
    let axes = |stage: &mut Stage| {
        stage.line(
            [mid[0] - r, mid[1]],
            [mid[0] + r, mid[1]],
            0.0007,
            ink::DIM,
            0.8,
            0.,
        );
        stage.line(
            [mid[0], mid[1] - r],
            [mid[0], mid[1] + r],
            0.0007,
            ink::DIM,
            0.8,
            0.,
        );
    };
    let to = |x: f64, y: f64, s: f64| [mid[0] + (x / s) as f32 * r, mid[1] - (y / s) as f32 * r];
    match (p, xs) {
        (Pack::Complex | Pack::Vector, [x, y]) => {
            axes(stage);
            stage.ring(mid, r, 0.0009, ink::DIM, 0.6, 0.);
            let tip = to(*x, *y, big);
            stage.line([tip[0], mid[1]], tip, 0.0007, ink::MUTED, 0.7, 0.);
            stage.line([mid[0], tip[1]], tip, 0.0007, ink::MUTED, 0.7, 0.);
            stage.arrow(mid, tip, 0.0018, c, 1., 0.6);
        }
        (Pack::Vector, [x, y, z]) => {
            // x to the right, y up, z toward the viewer down and to the left.
            let o = |x: f64, y: f64, z: f64| {
                let s = big.max(1e-30);
                [
                    mid[0] + ((x - 0.5 * z) / s) as f32 * r * 0.75,
                    mid[1] - ((y - 0.5 * z) / s) as f32 * r * 0.75,
                ]
            };
            for e in [o(big, 0., 0.), o(0., big, 0.), o(0., 0., big)] {
                stage.line(mid, e, 0.0007, ink::DIM, 0.8, 0.);
            }
            let foot = o(*x, 0., *z);
            stage.line(mid, foot, 0.0007, ink::MUTED, 0.6, 0.);
            stage.line(foot, o(*x, *y, *z), 0.0007, ink::MUTED, 0.6, 0.);
            stage.arrow(mid, o(*x, *y, *z), 0.0018, c, 1., 0.6);
        }
        (Pack::Matrix(2), [m00, m01, m10, m11]) => {
            let s = [m00 + m01, m10 + m11, *m00, *m10, *m01, *m11]
                .chunks(2)
                .map(|v| v.iter().map(|x| x.abs()).fold(0., f64::max))
                .fold(1., f64::max);
            axes(stage);
            let square = [
                to(0., 0., s),
                to(1., 0., s),
                to(1., 1., s),
                to(0., 1., s),
                to(0., 0., s),
            ];
            stage.path(&square, 0.0008, ink::DIM, 0.9, 0.);
            let det = m00 * m11 - m01 * m10;
            let fill = if det >= 0. { ink::GREEN } else { ink::HOT };
            let corners = [
                to(0., 0., s),
                to(*m00, *m10, s),
                to(m00 + m01, m10 + m11, s),
                to(*m01, *m11, s),
                to(0., 0., s),
            ];
            stage.path(&corners, 0.0012, fill, 0.8, 0.2);
            stage.arrow(mid, to(*m00, *m10, s), 0.0016, c, 1., 0.5);
            stage.arrow(
                mid,
                to(*m01, *m11, s),
                0.0016,
                ink::mix(c, ink::INK, 0.4),
                1.,
                0.5,
            );
        }
        (Pack::Matrix(rows), _) => {
            let rows = rows.max(1);
            let cols = (xs.len() / rows).max(1);
            let top = xs.iter().map(|x| x.abs()).fold(1e-30, f64::max);
            let cell = (w / cols as f32).min(ht / rows as f32);
            for (k, x) in xs.iter().enumerate() {
                let at = [
                    mid[0] + (((k % cols) as f32) - (cols as f32 - 1.) / 2.) * cell,
                    mid[1] + (((k / cols) as f32) - (rows as f32 - 1.) / 2.) * cell,
                ];
                let fill = if *x >= 0. { ink::GREEN } else { ink::HOT };
                stage.ring(at, cell * 0.45, 0.0006, ink::DIM, 0.6, 0.);
                stage.disc(
                    at,
                    cell * 0.45 * (x.abs() / top).sqrt() as f32,
                    fill,
                    0.8,
                    0.2,
                );
            }
        }
        _ => {
            // Components as bars from a middle line.
            let n = xs.len().max(1);
            let top = xs.iter().map(|x| x.abs()).fold(1e-30, f64::max);
            stage.line([a[0], mid[1]], [b[0], mid[1]], 0.0007, ink::DIM, 0.8, 0.);
            for (k, x) in xs.iter().enumerate() {
                let cx = a[0] + w * (k as f32 + 0.5) / n as f32;
                let y = mid[1] - (x / top) as f32 * ht * 0.45;
                stage.line([cx, mid[1]], [cx, y], (w / n as f32) * 0.3, c, 0.85, 0.2);
            }
        }
    }
}

/// A limit as one picture. Toward a point: the function's curve about it, the approach's
/// points coming in from each side, the limit's level, and the band of ε about it with the
/// δ that keeps the curve inside it (ε a twentieth of the curve's span). Toward infinity:
/// the values step by step as x doubles, toward the limit's level. No limit: the approach
/// alone.
fn limit_glyph(
    stage: &mut Stage,
    l: &Limit,
    far: bool,
    f: &dyn Fn(f64) -> f64,
    a: [f32; 2],
    b: [f32; 2],
    c: Rgb,
) {
    let (w, ht) = (b[0] - a[0], b[1] - a[1]);
    let pts: Vec<[f64; 2]> = if far {
        l.above
            .iter()
            .enumerate()
            .map(|(k, p)| [k as f64, p[1]])
            .collect()
    } else {
        let (Some(lo), Some(hi)) = (l.below.first(), l.above.first()) else {
            return;
        };
        // Never at the point itself, where the function may not be.
        (0..64)
            .map(|j| lo[0] + (hi[0] - lo[0]) * (j as f64 + 0.5) / 64.)
            .map(|x| [x, f(x)])
            .collect()
    };
    let pts: Vec<[f64; 2]> = pts.into_iter().filter(|p| p[1].is_finite()).collect();
    let near: Vec<[f64; 2]> = l
        .below
        .iter()
        .chain(&l.above)
        .copied()
        .filter(|p| p[1].is_finite())
        .collect();
    let ys = pts.iter().chain(if far { &[][..] } else { &near[..] });
    let (mut ylo, mut yhi) = ys.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
        (lo.min(p[1]), hi.max(p[1]))
    });
    if let Some(v) = l.value() {
        (ylo, yhi) = (ylo.min(v), yhi.max(v));
    }
    if !(ylo.is_finite() && yhi.is_finite()) {
        return;
    }
    let span = (yhi - ylo).max(1e-12 * ylo.abs().max(1.));
    let (ylo, yhi) = (ylo - 0.1 * span, yhi + 0.1 * span);
    let (x0, x1) = pts
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p[0]), hi.max(p[0]))
        });
    let xs = (x1 - x0).max(1e-30);
    let to = |p: [f64; 2]| {
        [
            a[0] + ((p[0] - x0) / xs) as f32 * w,
            b[1] - ((p[1] - ylo) / (yhi - ylo)) as f32 * ht,
        ]
    };
    if let Some(v) = l.value() {
        let eps = 0.05 * span;
        let band = (to([x0, v + eps]), to([x1, v - eps]));
        stage.rect(band.0, band.1, 0., ink::GREEN, 0.12, 0.);
        if let (false, super::Toward::At(at), Some(d)) = (far, l.toward, l.bound(f, eps, 16)) {
            let col = (to([at - d, yhi]), to([at + d, ylo]));
            stage.rect(col.0, col.1, 0., ink::GOLD, 0.12, 0.);
        }
        stage.line(to([x0, v]), to([x1, v]), 0.0008, ink::GREEN, 0.9, 0.);
    }
    let line: Vec<[f32; 2]> = pts.iter().map(|p| to(*p)).collect();
    stage.path(&line, 0.0012, c, 0.8, 0.2);
    if far {
        for p in &pts {
            stage.disc(to(*p), 0.0035, ink::INK, 0.9, 0.4);
        }
    } else {
        // The approach from each side, the nearest points brightest.
        for side in [&l.below, &l.above] {
            for (k, p) in side.iter().enumerate().take(12) {
                if p[1].is_finite() {
                    let t = k as f32 / 12.;
                    stage.disc(to(*p), 0.0028 + 0.002 * t, ink::INK, 0.4 + 0.6 * t, 0.4);
                }
            }
        }
    }
}

/// Node `i`'s values in the last two seconds of its run.
pub fn recent(run: &Run, i: usize) -> Vec<[f64; 2]> {
    let h = run.history(i);
    let t = run.t();
    h.into_iter().filter(|p| p[0] >= t - 2.).collect()
}

/// The largest size node `i` took in its kept values (never 0).
fn big(run: &Run, i: Option<usize>) -> f64 {
    i.map(|i| run.history(i))
        .unwrap_or_default()
        .iter()
        .map(|p| p[1].abs())
        .chain(i.map(|i| run.value(i).abs()))
        .fold(1e-30, f64::max)
}

/// A history as a line across `a`..`b`, scaled to its own range.
pub fn trace(stage: &mut Stage, h: &[[f64; 2]], a: [f32; 2], b: [f32; 2], c: Rgb) {
    let (Some(f), Some(l)) = (h.first(), h.last()) else {
        return;
    };
    let (lo, hi) = h
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p[1]), hi.max(p[1]))
        });
    let span = (hi - lo).max(1e-30);
    let dt = (l[0] - f[0]).max(1e-9);
    let pts: Vec<[f32; 2]> = h
        .iter()
        .map(|p| {
            [
                a[0] + ((p[0] - f[0]) / dt) as f32 * (b[0] - a[0]),
                b[1] - ((p[1] - lo) / span) as f32 * (b[1] - a[1]),
            ]
        })
        .collect();
    stage.path(&pts, 0.0014, c, 0.9, 0.3);
}

/// The members' values `xs` as bars in `a`..`b`, a whole number to a bar when they are whole
/// numbers; the mean a line (and the spread a band about it), from the values themselves.
pub fn histogram(
    stage: &mut Stage,
    xs: &[f64],
    a: [f32; 2],
    b: [f32; 2],
    c: Rgb,
    stat: super::Stat,
    _value: f64,
) {
    let (lo, hi) = xs
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, u), x| {
            (l.min(*x), u.max(*x))
        });
    if !lo.is_finite() {
        return;
    }
    let whole = xs.iter().all(|x| (x - x.round()).abs() < 1e-9);
    let (lo, hi, bins) = if whole {
        let (l, u) = (lo.round() - 0.5, hi.round() + 0.5);
        (l, u, ((u - l) as usize).clamp(1, 60))
    } else if hi - lo < 1e-12 {
        (lo - 0.5, hi + 0.5, 1)
    } else {
        (lo, hi, 24)
    };
    let mut count = vec![0usize; bins];
    for x in xs {
        let k = (((x - lo) / (hi - lo)) * bins as f64).floor().max(0.) as usize;
        if let Some(s) = count.get_mut(k.min(bins - 1)) {
            *s += 1;
        }
    }
    let top = count.iter().copied().max().unwrap_or(1).max(1) as f32;
    let w = (b[0] - a[0]) / bins as f32;
    for (k, n) in count.iter().enumerate() {
        let x = a[0] + w * k as f32;
        let y = b[1] - (b[1] - a[1]) * *n as f32 / top;
        stage.rect([x + w * 0.1, y], [x + w * 0.9, b[1]], 0.001, c, 0.55, 0.2);
    }
    let n = xs.len().max(1) as f64;
    let mean = xs.iter().sum::<f64>() / n;
    let sd = (xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt();
    let at = |x: f64| a[0] + ((x - lo) / (hi - lo)) as f32 * (b[0] - a[0]);
    if stat == super::Stat::Spread {
        stage.rect(
            [at(mean - sd), a[1]],
            [at(mean + sd), b[1]],
            0.001,
            ink::INK,
            0.12,
            0.,
        );
    }
    stage.line(
        [at(mean), a[1]],
        [at(mean), b[1]],
        0.0016,
        ink::INK,
        0.9,
        0.3,
    );
}

/// A history as bars from its zero, the area it gathers.
fn bars(stage: &mut Stage, h: &[[f64; 2]], a: [f32; 2], b: [f32; 2]) {
    let (Some(f), Some(l)) = (h.first(), h.last()) else {
        return;
    };
    let top = h.iter().map(|p| p[1].abs()).fold(1e-30, f64::max);
    let dt = (l[0] - f[0]).max(1e-9);
    let zero = (a[1] + b[1]) / 2.;
    let half = (b[1] - a[1]) / 2.;
    for p in h.iter().step_by((h.len() / 60).max(1)) {
        let x = a[0] + ((p[0] - f[0]) / dt) as f32 * (b[0] - a[0]);
        let y = zero - (p[1] / top) as f32 * half;
        let col = if p[1] >= 0. { ink::GREEN } else { ink::HOT };
        stage.line([x, zero], [x, y], 0.0012, col, 0.45, 0.);
    }
}
