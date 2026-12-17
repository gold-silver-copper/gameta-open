//! A box of gas in three dimensions: every molecule of a model's `Molecules` where it is,
//! in the `chembox` scene, with the box's membrane or pinhole and, behind it, a panel of
//! bars the lens hands in. Laid out as `solid/chembox.wgsl` reads it.

use crate::phys::{Ball, Molecules};
use crate::solid::{Solid, View};

pub const BALLS: usize = 64;
pub const BARS: usize = 3000;
pub const MAX_BALLS: usize = 580;
pub const MAX_BARS: usize = 60;
/// The molecules are written cell by cell of a grid this many a side, each cell's first slot
/// and count at `CELLS`, so a ray tests only the molecules of the cells it passes.
pub const GRID: usize = 4;
pub const CELLS: usize = 3100;
/// Molecules flying free outside the box (out of a pinhole): their count at `D(10)`, each at
/// `JETS + 7 j`: place, ink, and velocity in the scene's lengths a picosecond.
pub const JETS: usize = 3300;
pub const MAX_JETS: usize = 64;

/// Which grid cell a place in the box (nm from its corner) falls in.
pub fn cell(m: &Molecules, p: [f64; 3]) -> usize {
    let mut k = 0;
    for a in (0..3).rev() {
        let (x, l) = (
            p.get(a).copied().unwrap_or(0.),
            m.size.get(a).copied().unwrap_or(1.),
        );
        let c = ((x / l.max(1e-9)) * GRID as f64)
            .floor()
            .clamp(0., (GRID - 1) as f64) as usize;
        k = k * GRID + c;
    }
    k
}

/// The order the molecules are written in: by cell, and within a cell as the model holds
/// them. Slot `s` of the buffer holds molecule `order(m)[s]`.
pub fn order(m: &Molecules) -> Vec<usize> {
    let n = m.balls.len().min(MAX_BALLS);
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by_key(|i| m.balls.get(*i).map_or(0, |b| cell(m, b.p)));
    idx
}
/// The box's largest side, in the scene's lengths.
pub const SIDE: f64 = 2.6;

/// The scene's lengths a nanometre of the box `m`.
pub fn scale(m: &Molecules) -> f64 {
    SIDE / m.size.iter().fold(1e-9, |a: f64, b| a.max(*b))
}

/// A place in the box, nm from its corner, in the scene (the box's middle at the origin).
pub fn place(m: &Molecules, p: [f64; 3]) -> [f32; 3] {
    let s = scale(m);
    let mut out = [0f32; 3];
    for ((o, x), l) in out.iter_mut().zip(p).zip(m.size) {
        *o = ((x - l / 2.) * s) as f32;
    }
    out
}

/// What the scene draws for one molecule: its ink (0..1 a heat; 2 blue, 3 orange, 4 gold)
/// and its flash (0..1).
pub type Look = (f32, f32);

/// The box's state for the shader: each molecule as `look` says, a panel of `bars` (each
/// 0..1) with its mark at `mark` (0..1 across) when there are any.
pub fn solid(
    m: &Molecules,
    look: impl Fn(&Ball) -> Look,
    bars: &[f32],
    mark: f32,
    view: View,
) -> Solid {
    let mut s = Solid::new("chembox", view);
    let k = scale(m);
    let n = m.balls.len().min(MAX_BALLS);
    s.put(0, n as f32);
    for (a, l) in m.size.iter().enumerate() {
        s.put(1 + a, (l * k / 2.) as f32);
    }
    if let Some(x) = m.membrane {
        s.put(4, place(m, [x, 0., 0.])[0]);
        s.put(5, 1.);
    }
    if let Some(r) = m.hole {
        s.put(6, (r * k) as f32);
    }
    s.put(8, (m.radius * k) as f32);
    let shown = bars.len().min(MAX_BARS);
    s.put(7, shown as f32);
    s.put(9, mark);
    for (i, b) in bars.iter().take(shown).enumerate() {
        s.put(BARS + i, *b);
    }
    s.put(13, GRID as f32);
    let mut counts = [0usize; GRID * GRID * GRID];
    for (slot, i) in order(m).into_iter().enumerate() {
        let Some(b) = m.balls.get(i) else { continue };
        if let Some(c) = counts.get_mut(cell(m, b.p)) {
            *c += 1;
        }
        let at = place(m, b.p);
        let (ink, flash) = look(b);
        for (j, v) in [at[0], at[1], at[2], ink, flash].into_iter().enumerate() {
            s.put(BALLS + 5 * slot + j, v);
        }
    }
    let mut first = 0;
    for (k, c) in counts.iter().enumerate() {
        s.put(CELLS + 2 * k, first as f32);
        s.put(CELLS + 2 * k + 1, *c as f32);
        first += c;
    }
    s
}

/// A ball's speed, nm/ps.
pub fn speed(b: &Ball) -> f64 {
    crate::phys::dot(b.v, b.v).sqrt()
}

/// The view of the box: from the front, a little to the side and above; turned to take in
/// the panel on its left when there is one.
pub fn view(panel: bool) -> View {
    if panel {
        View {
            at: [-1.2, -0.1, -0.3],
            distance: 7.6,
            yaw: 0.3,
            pitch: 0.34,
        }
    } else {
        View {
            at: [0., -0.1, -0.4],
            distance: 6.4,
            yaw: 0.45,
            pitch: 0.38,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_molecule_stands_where_the_model_has_it() {
        let g = crate::phys::GasSpeeds::new(4);
        let m = g.m();
        let s = solid(m, |b| (b.kind as f32, 0.), &[0.5, 1.], 0.3, view(true));
        let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
        assert_eq!(d(0) as usize, m.balls.len().min(MAX_BALLS));
        let order = order(m);
        assert_eq!(order.len(), m.balls.len().min(MAX_BALLS));
        for (slot, i) in order.iter().enumerate() {
            let b = &m.balls[*i];
            let at = place(m, b.p);
            assert_eq!(
                [
                    d(BALLS + 5 * slot),
                    d(BALLS + 5 * slot + 1),
                    d(BALLS + 5 * slot + 2)
                ],
                at
            );
            assert!(at.iter().all(|x| x.abs() <= SIDE as f32 / 2. + 1e-4));
        }
        // Each cell's slots hold exactly the molecules in that cell, the cells in turn.
        let mut next = 0;
        for k in 0..GRID * GRID * GRID {
            let (first, count) = (d(CELLS + 2 * k) as usize, d(CELLS + 2 * k + 1) as usize);
            assert_eq!(first, next);
            for i in &order[first..first + count] {
                assert_eq!(cell(m, m.balls[*i].p), k);
            }
            next += count;
        }
        assert_eq!(next, order.len());
        assert_eq!((d(7), d(BARS + 1), d(9)), (2., 1., 0.3));
    }
}
