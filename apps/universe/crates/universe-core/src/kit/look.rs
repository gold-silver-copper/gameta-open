//! The kit's one style: dark glass with lit edges, liquids that deepen toward the bottom,
//! shaded spheres lit from the upper left, and glow kept for what carries energy or charge.

use crate::{Rgb, Stage, ink};

/// Stroke widths (half widths, in stage units) every depiction uses.
pub mod pen {
    pub const HAIR: f32 = 0.0012;
    pub const FINE: f32 = 0.002;
    pub const LINE: f32 = 0.003;
    pub const BOLD: f32 = 0.005;
}

/// A colour darkened toward black by `t` (0 none, 1 black).
pub fn shade(c: Rgb, t: f32) -> Rgb {
    ink::mix(c, [0., 0., 0.], t.clamp(0., 1.))
}

/// A colour lightened toward white by `t`.
pub fn light(c: Rgb, t: f32) -> Rgb {
    ink::mix(c, [1., 1., 1.], t.clamp(0., 1.))
}

/// The four edges of a box.
pub fn outline(stage: &mut Stage, min: [f32; 2], max: [f32; 2], half: f32, c: Rgb, alpha: f32) {
    let (a, b, cc, d) = (min, [max[0], min[1]], max, [min[0], max[1]]);
    for (p, q) in [(a, b), (b, cc), (cc, d), (d, a)] {
        stage.line(p, q, half, c, alpha, 0.);
    }
}

/// A gauge: a walled column at `x`, `half` wide, from `top` to `bottom`, filled from the bottom
/// to the share `v` (0 to 1) in `c`.
pub fn gauge(stage: &mut Stage, x: f32, half: f32, [top, bottom]: [f32; 2], v: f32, c: Rgb) {
    stage.rect(
        [x - half, top],
        [x + half, bottom],
        0.006,
        ink::WALL,
        0.6,
        0.,
    );
    let fill = bottom - (bottom - top) * v.clamp(0., 1.);
    stage.rect([x - half, fill], [x + half, bottom], 0.006, c, 1., 0.3);
}

/// A force or a velocity as the model has it: an arrow from `at` by `by` (stage units), with
/// the sign it is given; none too short to see.
pub fn push(stage: &mut Stage, at: [f32; 2], by: [f32; 2], c: Rgb) {
    if by[0].hypot(by[1]) > 1e-3 {
        stage.arrow(at, [at[0] + by[0], at[1] + by[1]], pen::LINE, c, 1., 0.3);
    }
}

/// The point `r` from `c` at angle `a` (rad, counter-clockwise from the right; the stage's y
/// points down).
pub fn at_angle(c: [f32; 2], r: f32, a: f64) -> [f32; 2] {
    [c[0] + r * a.cos() as f32, c[1] - r * a.sin() as f32]
}

/// `n` spokes of a wheel of radius `r` about `c`, turned by `turned` (rad).
pub fn spokes(stage: &mut Stage, c: [f32; 2], r: f32, turned: f64, n: u32, ink: Rgb) {
    for j in 0..n {
        let a = turned + std::f64::consts::TAU * f64::from(j) / f64::from(n.max(1));
        stage.line(c, at_angle(c, r, a), pen::FINE, ink, 0.7, 0.);
    }
}

/// A turning as the model has it: an arc of radius `r` about `c` from angle `from` through
/// `sweep` (rad, counter-clockwise when positive), an arrow at its end; none under 0.02 rad.
pub fn turning(stage: &mut Stage, c: [f32; 2], r: f32, from: f64, sweep: f64, ink: Rgb) {
    if sweep.abs() > 0.02 {
        let arc: Vec<[f32; 2]> = (0..=40)
            .map(|i| at_angle(c, r, from + sweep * f64::from(i) / 40.))
            .collect();
        glow_path(stage, &arc, 0.003, ink, 0.9);
        if let [.., a, b] = arc.as_slice() {
            stage.arrow(*a, *b, pen::LINE, ink, 1., 0.4);
        }
    }
}

/// A dashed line from `a` to `b`, `dashes` dashes each half its share of the way.
pub fn dashed(
    stage: &mut Stage,
    a: [f32; 2],
    b: [f32; 2],
    dashes: usize,
    half: f32,
    ink: Rgb,
    alpha: f32,
) {
    let at = |f: f32| [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
    let share = 1. / dashes.max(1) as f32;
    for k in 0..dashes {
        let f = k as f32 * share;
        stage.line(at(f), at(f + share / 2.), half, ink, alpha, 0.);
    }
}

/// Two faint axes crossing at `c`, `reach` either way: a plane's origin.
pub fn crosshair(stage: &mut Stage, c: [f32; 2], reach: f32) {
    stage.line(
        [c[0] - reach, c[1]],
        [c[0] + reach, c[1]],
        pen::HAIR,
        ink::DIM,
        0.9,
        0.,
    );
    stage.line(
        [c[0], c[1] - reach],
        [c[0], c[1] + reach],
        pen::HAIR,
        ink::DIM,
        0.9,
        0.,
    );
}

/// A sheet of glass from `min` to `max`: a faint body, a lit rim, a soft reflection down its
/// upper left.
pub fn glass(stage: &mut Stage, min: [f32; 2], max: [f32; 2]) {
    let (w, h) = (max[0] - min[0], max[1] - min[1]);
    stage.rect(min, max, 0.008, ink::COOL, 0.045, 0.);
    outline(stage, min, max, pen::FINE, light(ink::COOL, 0.35), 0.55);
    // A reflection: a short soft stripe down the upper left.
    let hl = min[0] + w.min(h) * 0.05;
    for (i, alpha) in [0.05f32, 0.09, 0.05].iter().enumerate() {
        let x = hl + i as f32 * 0.004;
        stage.line(
            [x, min[1] + h * 0.08],
            [x, min[1] + h * 0.4],
            pen::FINE,
            ink::INK,
            *alpha,
            0.,
        );
    }
}

/// A liquid from `min` to `max` (its surface at `min[1]`): deeper toward the bottom, with a
/// lit surface. `strength` 0..1 is how strongly it is coloured (a concentration, say).
pub fn liquid(stage: &mut Stage, min: [f32; 2], max: [f32; 2], c: Rgb, strength: f32) {
    let h = max[1] - min[1];
    if h <= 0. {
        return;
    }
    let s = strength.clamp(0., 1.);
    const BANDS: usize = 12;
    for i in 0..BANDS {
        let f = i as f32 / BANDS as f32;
        let y0 = min[1] + h * f;
        let y1 = min[1] + h * (f + 1. / BANDS as f32);
        stage.rect(
            [min[0], y0],
            [max[0], y1 + 0.001],
            0.,
            shade(c, 0.15 + 0.45 * f),
            0.06 + 0.32 * s * (0.6 + 0.4 * f),
            0.,
        );
    }
    stage.line(
        [min[0], min[1]],
        [max[0], min[1]],
        pen::FINE,
        light(c, 0.4),
        0.55,
        0.5,
    );
}

/// A region washed with a colour, a little brighter toward the bottom: a compartment, a
/// medium, a bath.
pub fn wash(stage: &mut Stage, min: [f32; 2], max: [f32; 2], c: Rgb, alpha: f32) {
    let h = max[1] - min[1];
    const BANDS: usize = 8;
    for i in 0..BANDS {
        let f = i as f32 / BANDS as f32;
        stage.rect(
            [min[0], min[1] + h * f],
            [max[0], min[1] + h * (f + 1. / BANDS as f32) + 0.001],
            0.,
            shade(c, 0.5 - 0.3 * f),
            alpha,
            0.,
        );
    }
}

/// A sphere of `radius` at `at`, lit from the upper left; `glow` for one that shines.
pub fn ball(stage: &mut Stage, at: [f32; 2], radius: f32, c: Rgb, glow: f32) {
    let r = radius;
    stage.disc(at, r, shade(c, 0.55), 1., glow);
    stage.disc(
        [at[0] - r * 0.12, at[1] - r * 0.12],
        r * 0.8,
        shade(c, 0.15),
        1.,
        0.,
    );
    stage.disc([at[0] - r * 0.22, at[1] - r * 0.24], r * 0.52, c, 1., 0.);
    stage.disc(
        [at[0] - r * 0.36, at[1] - r * 0.4],
        r * 0.2,
        light(c, 0.75),
        0.85,
        0.,
    );
}

/// A solid block from `min` to `max`, lit along its top, shaded along its bottom.
pub fn block(stage: &mut Stage, min: [f32; 2], max: [f32; 2], c: Rgb, glow: f32) {
    let h = max[1] - min[1];
    stage.rect(min, max, 0.008, shade(c, 0.45), 1., glow);
    stage.rect(
        [min[0] + 0.004, min[1] + 0.004],
        [max[0] - 0.004, max[1] - h * 0.3],
        0.006,
        shade(c, 0.1),
        1.,
        0.,
    );
    stage.line(
        [min[0] + 0.01, min[1] + 0.008],
        [max[0] - 0.01, min[1] + 0.008],
        pen::FINE,
        light(c, 0.6),
        0.8,
        0.,
    );
}

/// A curve that shines: a wide faint halo, a body and a bright core.
pub fn glow_path(stage: &mut Stage, points: &[[f32; 2]], half: f32, c: Rgb, alpha: f32) {
    stage.path(points, half * 3., c, alpha * 0.12, 0.);
    stage.path(points, half, c, alpha * 0.85, 0.7);
    stage.path(points, half * 0.35, light(c, 0.7), alpha, 0.);
}

/// A fixed support drawn as a plate with hatching behind it, from `a` to `b` (the hatching on
/// the side `away` points to: +1 to the right or below, −1 to the left or above).
pub fn support(stage: &mut Stage, a: [f32; 2], b: [f32; 2], away: f32) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
    let (ux, uy) = (dx / len, dy / len);
    // The normal on the hatched side.
    let (nx, ny) = (-uy * away, ux * away);
    let n = (len / 0.022).floor() as usize;
    for i in 0..=n {
        let f = i as f32 / n.max(1) as f32;
        let p = [a[0] + dx * f, a[1] + dy * f];
        let q = [
            p[0] + (nx * 0.7 + ux * 0.7) * 0.022,
            p[1] + (ny * 0.7 + uy * 0.7) * 0.022,
        ];
        stage.line(p, q, pen::FINE, ink::DIM, 0.8, 0.);
    }
    stage.line(a, b, pen::BOLD, light(ink::WALL, 0.25), 1., 0.);
}

/// A point `i` of a sequence that spreads evenly over the unit square (the R2 sequence): the
/// first `n` points are the same whatever `n` is, so a count that changes moves no dot.
pub fn spread(i: usize) -> [f32; 2] {
    const A: f64 = 0.754_877_666_246_692_8;
    const B: f64 = 0.569_840_290_998_053_3;
    let i = i as f64;
    [
        (0.5 + A * i).rem_euclid(1.) as f32,
        (0.5 + B * i).rem_euclid(1.) as f32,
    ]
}

/// `n` particles of `radius` spread evenly over `min`..`max`, glowing as `glow`.
pub fn scatter(
    stage: &mut Stage,
    min: [f32; 2],
    max: [f32; 2],
    n: usize,
    radius: f32,
    c: Rgb,
    glow: f32,
) {
    let (w, h) = (max[0] - min[0] - 2. * radius, max[1] - min[1] - 2. * radius);
    if w <= 0. || h <= 0. {
        return;
    }
    for i in 0..n.min(4000) {
        let [u, v] = spread(i);
        // A nudge of its own to each dot, so many dots show no lattice.
        let [ju, jv] = spread(i.wrapping_mul(7919).wrapping_add(104_729));
        let at = [
            (min[0] + radius + u * w + (ju - 0.5) * radius * 4.)
                .clamp(min[0] + radius, max[0] - radius),
            (min[1] + radius + v * h + (jv - 0.5) * radius * 4.)
                .clamp(min[1] + radius, max[1] - radius),
        ];
        stage.disc(at, radius, c, 0.95, glow);
        stage.disc(
            [at[0] - radius * 0.3, at[1] - radius * 0.3],
            radius * 0.38,
            light(c, 0.7),
            0.8,
            0.,
        );
    }
}

/// A plus or a minus sign, `size` across, at `at`.
pub fn sign(stage: &mut Stage, at: [f32; 2], size: f32, positive: bool, c: Rgb) {
    let h = size * 0.5;
    stage.line(
        [at[0] - h, at[1]],
        [at[0] + h, at[1]],
        pen::FINE,
        c,
        1.,
        0.5,
    );
    if positive {
        stage.line(
            [at[0], at[1] - h],
            [at[0], at[1] + h],
            pen::FINE,
            c,
            1.,
            0.5,
        );
    }
}

/// A slider drawn in the picture along a level line: a setting from `range.0` to `range.1` laid
/// from `x[0]` to `x[1]` at height `y`, grabbed by the pointer anywhere below the height `from`.
/// One value draws its knob and reads the pointer back, so the knob is grabbed where it is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Rail {
    /// The lens's slider it sets.
    pub param: usize,
    pub x: [f32; 2],
    pub y: f32,
    /// The pointer grabs the rail anywhere below this height (its label above may grab too).
    pub from: f32,
    pub range: (f64, f64),
}

impl Rail {
    /// The rail of slider `param`, from `x[0]` to `x[1]` at height `y`, grabbed below `from`,
    /// over `range`.
    pub const fn new(param: usize, x: [f32; 2], y: f32, from: f32, range: (f64, f64)) -> Self {
        Self {
            param,
            x,
            y,
            from,
            range,
        }
    }
    /// Where the knob stands at the setting `v`.
    pub fn at(&self, v: f64) -> [f32; 2] {
        let (lo, hi) = self.range;
        let t = ((v - lo) / (hi - lo)) as f32;
        [self.x[0] + (self.x[1] - self.x[0]) * t, self.y]
    }
    /// The rail and its knob at the setting `v`, of radius `r` in `c`.
    pub fn draw(&self, stage: &mut Stage, v: f64, r: f32, c: Rgb) {
        let [a, b] = self.x;
        stage.line([a, self.y], [b, self.y], pen::LINE, ink::DIM, 1., 0.);
        stage.disc(self.at(v), r, c, 1., 0.3);
    }
    /// The slider and its setting under the pointer at `p`, below the height `from`; none
    /// on a rail of no length (no setting is under any point of it).
    pub fn grab(&self, p: [f32; 2]) -> Option<(usize, f64)> {
        let (lo, hi) = self.range;
        let t = f64::from((p[0] - self.x[0]) / (self.x[1] - self.x[0]));
        let v = lo + (hi - lo) * t;
        (p[1] > self.from && v.is_finite()).then_some((self.param, v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rail of no length gives no setting (it would give NaN to its slider); a rail of some
    /// length gives the setting under the pointer.
    #[test]
    fn a_rail_of_no_length_gives_no_setting() {
        let none = Rail::new(0, [0.5, 0.5], 0.9, 0.8, (1., 3.));
        assert_eq!(none.grab([0.5, 0.9]), None);
        let some = Rail::new(0, [0.2, 0.6], 0.9, 0.8, (1., 3.));
        let got = some
            .grab([0.4, 0.9])
            .map(|(i, v)| (i, (v - 2.).abs() < 1e-6));
        assert_eq!(got, Some((0, true)));
    }

    #[test]
    fn spread_points_stay_in_the_square_and_do_not_move_as_the_count_grows() {
        for i in 0..2000 {
            let [u, v] = spread(i);
            assert!((0. ..1.).contains(&u) && (0. ..1.).contains(&v));
        }
        let mut a = Stage::default();
        let mut b = Stage::default();
        scatter(&mut a, [0., 0.], [1., 1.], 10, 0.01, ink::COOL, 0.);
        scatter(&mut b, [0., 0.], [1., 1.], 20, 0.01, ink::COOL, 0.);
        assert!(a.sprites.iter().zip(&b.sprites).all(|(x, y)| x == y));
        assert_eq!(b.sprites.len(), 2 * a.sprites.len());
    }
}
