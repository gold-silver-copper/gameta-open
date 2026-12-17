//! Broad phase: sweep and prune along the axis the boxes spread most on. Boxes are sorted by
//! their low edge on it (ties by index, so the order never depends on the sort's internals) and
//! each is checked against those that start before it ends. Choosing the widest axis keeps a
//! row of nodes spread along z (with overlapping x) from being checked all against all.

use glam::DVec3;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Aabb {
    pub min: DVec3,
    pub max: DVec3,
    pub index: u32,
}

/// Pairs (lower index first) of boxes that overlap and that `keep` accepts. Returns how many box
/// pairs the sweep compared, the work it did.
pub(crate) fn pairs(
    boxes: &mut [Aabb],
    mut keep: impl FnMut(u32, u32) -> bool,
    out: &mut Vec<(u32, u32)>,
) -> usize {
    out.clear();
    let mut compared = 0;
    // Sweep along the axis the box centres spread most on this step.
    let (lo, hi) = boxes
        .iter()
        .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(lo, hi), b| {
            let c = (b.min + b.max) * 0.5;
            (lo.min(c), hi.max(c))
        });
    let spread = hi - lo;
    let axis = if spread.x >= spread.y && spread.x >= spread.z {
        DVec3::X
    } else if spread.y >= spread.z {
        DVec3::Y
    } else {
        DVec3::Z
    };
    boxes.sort_unstable_by(|a, b| {
        a.min
            .dot(axis)
            .total_cmp(&b.min.dot(axis))
            .then(a.index.cmp(&b.index))
    });
    for (k, a) in boxes.iter().enumerate() {
        let end = a.max.dot(axis);
        for b in boxes.iter().skip(k + 1) {
            if b.min.dot(axis) > end {
                break;
            }
            compared += 1;
            let overlap = a.min.cmple(b.max).all() && b.min.cmple(a.max).all();
            let (i, j) = (a.index.min(b.index), a.index.max(b.index));
            if overlap && keep(i, j) {
                out.push((i, j));
            }
        }
    }
    // The sweep finds pairs in sweep order; sort so the solver's order follows body order alone.
    out.sort_unstable();
    compared
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seq::Seq;

    #[test]
    fn the_sweep_finds_exactly_the_overlapping_pairs_that_are_wanted() {
        let mut seq = Seq(6);
        let mut out = Vec::new();
        for case in 0..60 {
            // Rows along each axis in turn, crowds, and boxes that only share a face or a corner.
            let stretch = match case % 4 {
                0 => DVec3::new(20.0, 1.0, 1.0),
                1 => DVec3::new(1.0, 20.0, 1.0),
                2 => DVec3::new(1.0, 1.0, 20.0),
                _ => DVec3::splat(2.0),
            };
            let count = seq.below(40);
            let mut boxes: Vec<Aabb> = (0..count as u32)
                .map(|index| {
                    let centre = (seq.point(1.0) * stretch).round();
                    let half = DVec3::splat(if index % 3 == 0 {
                        0.5
                    } else {
                        seq.range(0.1, 1.5)
                    });
                    Aabb {
                        min: centre - half,
                        max: centre + half,
                        index,
                    }
                })
                .collect();
            let original = boxes.clone();
            let keep = |i: u32, j: u32| !(i + j).is_multiple_of(5);
            let mut expected = Vec::new();
            for a in &original {
                for b in original.iter().filter(|b| b.index > a.index) {
                    let overlap = a.min.cmple(b.max).all() && b.min.cmple(a.max).all();
                    if overlap && keep(a.index, b.index) {
                        expected.push((a.index, b.index));
                    }
                }
            }
            out.push((9, 9)); // what a caller left behind is cleared
            let compared = pairs(&mut boxes, keep, &mut out);
            assert_eq!(out, expected, "case {case}");
            assert!(
                compared <= count * count.saturating_sub(1) / 2,
                "case {case}"
            );
        }
    }

    #[test]
    fn a_row_of_boxes_along_any_axis_is_swept_in_one_pass() {
        // 100 boxes in a row, each overlapping only its neighbours: the sweep runs along the
        // row, whichever axis that is, and compares each box with the next alone.
        for axis in [DVec3::X, DVec3::Y, DVec3::Z] {
            let mut boxes: Vec<Aabb> = (0..100u32)
                .map(|index| {
                    // Not in order, so the sort is what lines them up.
                    let centre = axis * f64::from((index * 37) % 100);
                    Aabb {
                        min: centre - DVec3::splat(0.6),
                        max: centre + DVec3::splat(0.6),
                        index,
                    }
                })
                .collect();
            let mut out = Vec::new();
            let compared = pairs(&mut boxes, |_, _| true, &mut out);
            assert_eq!((compared, out.len()), (99, 99), "along {axis}");
        }
    }
}
