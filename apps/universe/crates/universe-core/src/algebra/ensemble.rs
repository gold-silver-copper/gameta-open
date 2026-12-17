//! What the lenses made of an ensemble share: members counted into bars, the bars drawn
//! against the law's, and the run sized to a slider's count of members.

use super::Run;
use crate::{Rgb, Stage, ink};

impl Run {
    /// `n` members from now on (from the start again when that is a change).
    pub fn resize(&mut self, n: usize) {
        let n = n.max(1);
        if self.form.pieces() != n {
            self.form.copies = n;
            // The member watched stays one of them (restart keeps no other's history).
            self.watch = self.watch.min(n - 1);
            self.restart();
        }
    }
}

/// How many of `xs` fall in each of `bins` equal bins from `lo` to `hi` (the last bin holds
/// `hi`; values outside are not counted).
pub fn count(xs: &[f64], lo: f64, hi: f64, bins: usize) -> Vec<f64> {
    let mut out = vec![0.; bins];
    let w = (hi - lo) / bins.max(1) as f64;
    for x in xs {
        if !(lo..=hi).contains(x) || w <= 0. {
            continue;
        }
        let k = (((x - lo) / w).floor() as usize).min(bins.saturating_sub(1));
        if let Some(s) = out.get_mut(k) {
            *s += 1.;
        }
    }
    out
}

/// `xs` as a density over `bins` equal bins from `lo` to `hi`: each bin's middle with the
/// share of all of `xs` in it over the bin's width (so the bars' area is the share counted;
/// [`count`]'s bins).
pub fn density_bars(xs: &[f64], lo: f64, hi: f64, bins: usize) -> Vec<[f64; 2]> {
    let (n, w) = (xs.len().max(1) as f64, (hi - lo) / bins.max(1) as f64);
    let at = |j: usize| lo + (j as f64 + 0.5) * w;
    let counts = count(xs, lo, hi, bins).into_iter().enumerate();
    counts.map(|(j, c)| [at(j), c / n / w]).collect()
}

/// Bars of `counts` across `a`..`b` (bottom at `b[1]`), each with the law's count for it
/// marked as a line on the same scale; the scale is the taller of the two.
pub fn bars(stage: &mut Stage, a: [f32; 2], b: [f32; 2], counts: &[f64], law: &[f64], c: Rgb) {
    let top = counts.iter().chain(law).copied().fold(1e-9, f64::max) as f32;
    let n = counts.len().max(law.len()).max(1);
    let w = (b[0] - a[0]) / n as f32;
    let h = b[1] - a[1];
    for (k, v) in counts.iter().enumerate() {
        let x = a[0] + w * k as f32;
        let y = b[1] - h * *v as f32 / top;
        stage.rect([x + w * 0.12, y], [x + w * 0.88, b[1]], 0.002, c, 0.7, 0.3);
    }
    for (k, v) in law.iter().enumerate() {
        let x = a[0] + w * k as f32;
        let y = b[1] - h * *v as f32 / top;
        stage.line(
            [x + w * 0.05, y],
            [x + w * 0.95, y],
            0.0022,
            ink::INK,
            0.9,
            0.2,
        );
    }
    stage.line([a[0], b[1]], [b[0], b[1]], 0.001, ink::DIM, 0.8, 0.);
}

/// A curve of the law's count `law(x)` over `lo`..`hi`, on the scale of bars of `counts`
/// drawn by [`bars`] in the same box (so a density times the members and the bin's width).
pub fn law_curve(
    stage: &mut Stage,
    a: [f32; 2],
    b: [f32; 2],
    (lo, hi): (f64, f64),
    top: f64,
    law: impl Fn(f64) -> f64,
) {
    let pts: Vec<[f32; 2]> = (0..=96)
        .map(|k| {
            let x = lo + (hi - lo) * k as f64 / 96.;
            [
                a[0] + (b[0] - a[0]) * k as f32 / 96.,
                b[1] - (b[1] - a[1]) * (law(x) / top.max(1e-9)) as f32,
            ]
        })
        .collect();
    stage.path(&pts, 0.0018, ink::INK, 0.9, 0.2);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn density_bars_count_every_value_in_range_once_and_their_area_is_the_share_counted() {
        // 1 sits on the top edge: it is in the last bar, not dropped.
        let xs = [0., 0.1, 0.5, 0.99, 1., 2.];
        let bars = density_bars(&xs, 0., 1., 4);
        let middles: Vec<f64> = bars.iter().map(|b| b[0]).collect();
        assert_eq!(middles, [0.125, 0.375, 0.625, 0.875]);
        let area: f64 = bars.iter().map(|b| b[1] * 0.25).sum();
        assert!((area - 5. / 6.).abs() < 1e-12, "{area}");
        assert!((bars.last().map_or(0., |b| b[1]) - 2. / 6. / 0.25).abs() < 1e-12);
    }
}
