//! What a model looks like: glowing sprites on a 1.6 by 1 stage, and a plot of what it measured against its law.

/// The stage every model draws on: 1.6 wide, 1 high, Y down.
pub const WIDTH: f32 = 1.6;
pub const HEIGHT: f32 = 1.0;

pub type Rgb = [f32; 3];

/// The scenes' inks (sRGB).
pub mod ink {
    use super::Rgb;
    pub const WARM: Rgb = [1.0, 0.62, 0.42];
    pub const COOL: Rgb = [0.44, 0.73, 1.0];
    pub const GOLD: Rgb = [1.0, 0.78, 0.35];
    pub const GREEN: Rgb = [0.45, 0.87, 0.56];
    pub const VIOLET: Rgb = [0.72, 0.64, 1.0];
    pub const HOT: Rgb = [1.0, 0.40, 0.36];
    pub const PINK: Rgb = [1.0, 0.45, 0.78];
    pub const INK: Rgb = [0.91, 0.90, 0.85];
    pub const MUTED: Rgb = [0.64, 0.68, 0.75];
    pub const DIM: Rgb = [0.30, 0.36, 0.48];
    pub const WALL: Rgb = [0.16, 0.21, 0.33];
    /// One ink per kind of thing, in the flat pictures and in three dimensions alike (the 3D
    /// scenes read them as `INK_<NAME>`, from [`crate::solid::palette`]).
    pub const POTASSIUM: Rgb = GREEN;
    pub const SODIUM: Rgb = WARM;
    pub const SUBSTRATE: Rgb = COOL;
    pub const INHIBITOR: Rgb = HOT;
    /// A protein standing in a membrane (channel, pump), as the kit's membrane draws it.
    pub const MEMBRANE_PROTEIN: Rgb = VIOLET;
    /// A lipid's head: pale, so the ions beside it keep their own colours.
    pub const LIPID: Rgb = [0.91, 0.86, 0.74];
    /// The charge held on a face: negative cool, positive hot.
    pub const NEGATIVE: Rgb = COOL;
    pub const POSITIVE: Rgb = HOT;
    /// From `a` to `b` as `t` goes 0 to 1.
    pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
        let ([ar, ag, ab], [br, bg, bb]) = (a, b);
        [ar + (br - ar) * t, ag + (bg - ag) * t, ab + (bb - ab) * t]
    }
    /// From cool through white to hot as `t` goes 0 to 1.
    pub fn heat(t: f32) -> Rgb {
        let t = t.clamp(0., 1.);
        if t < 0.5 {
            mix(COOL, [0.95, 0.95, 0.9], t * 2.)
        } else {
            mix([0.95, 0.95, 0.9], HOT, t * 2. - 1.)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A filled disc at `a`, radius `size`.
    Disc,
    /// A circle at `a`, radius `size`, as thick as `b[0]`.
    Ring,
    /// A stroke from `a` to `b`, half as wide as `size`.
    Line,
    /// A box from corner `a` to corner `b`, its corners rounded by `size`.
    Box,
}

/// One thing drawn: a shape, its colour, and how much light it throws around itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub shape: Shape,
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub size: f32,
    pub color: Rgb,
    pub alpha: f32,
    /// Light around the shape, 0 for none; about 1 for something that shines.
    pub glow: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

/// A label or a number on the stage.
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub at: [f32; 2],
    pub text: String,
    pub color: Rgb,
    pub anchor: Anchor,
}

/// What a scene looks like now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stage {
    pub sprites: Vec<Sprite>,
    pub tags: Vec<Tag>,
}

impl Stage {
    pub fn disc(&mut self, at: [f32; 2], radius: f32, color: Rgb, alpha: f32, glow: f32) {
        self.sprites.push(Sprite {
            shape: Shape::Disc,
            a: at,
            b: [0.; 2],
            size: radius,
            color,
            alpha,
            glow,
        });
    }
    pub fn ring(
        &mut self,
        at: [f32; 2],
        radius: f32,
        thick: f32,
        color: Rgb,
        alpha: f32,
        glow: f32,
    ) {
        self.sprites.push(Sprite {
            shape: Shape::Ring,
            a: at,
            b: [thick, 0.],
            size: radius,
            color,
            alpha,
            glow,
        });
    }
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], half: f32, color: Rgb, alpha: f32, glow: f32) {
        self.sprites.push(Sprite {
            shape: Shape::Line,
            a,
            b,
            size: half,
            color,
            alpha,
            glow,
        });
    }
    pub fn rect(
        &mut self,
        min: [f32; 2],
        max: [f32; 2],
        round: f32,
        color: Rgb,
        alpha: f32,
        glow: f32,
    ) {
        self.sprites.push(Sprite {
            shape: Shape::Box,
            a: min,
            b: max,
            size: round,
            color,
            alpha,
            glow,
        });
    }
    /// A curve through points, as strokes.
    pub fn path(&mut self, points: &[[f32; 2]], half: f32, color: Rgb, alpha: f32, glow: f32) {
        for pair in points.windows(2) {
            if let [a, b] = pair {
                self.line(*a, *b, half, color, alpha, glow);
            }
        }
    }
    pub fn tag(&mut self, at: [f32; 2], text: impl Into<String>, color: Rgb, anchor: Anchor) {
        self.tags.push(Tag {
            at,
            text: text.into(),
            color,
            anchor,
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trace {
    Line,
    Dots,
    /// Each point a bar from the axis up to it, `bar` wide.
    Bars,
    /// Each point a vertical rule at its x (y is not used).
    Rule,
    /// Each point a horizontal rule at its y (x is not used).
    Level,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub name: &'static str,
    pub trace: Trace,
    pub points: Vec<[f64; 2]>,
    pub color: Rgb,
    /// The law's prediction, not something the scene measured.
    pub theory: bool,
}

impl Series {
    pub fn measured(name: &'static str, trace: Trace, points: Vec<[f64; 2]>, color: Rgb) -> Self {
        Self {
            name,
            trace,
            points,
            color,
            theory: false,
        }
    }
    pub fn theory(name: &'static str, trace: Trace, points: Vec<[f64; 2]>) -> Self {
        Self {
            name,
            trace,
            points,
            color: ink::INK,
            theory: true,
        }
    }
    /// A law's line: `n + 1` points of `f` from `a` to `b` ([`curve`]).
    pub fn law(name: &'static str, a: f64, b: f64, n: usize, f: impl Fn(f64) -> f64) -> Self {
        Self::theory(name, Trace::Line, curve(a, b, n, f))
    }
    /// The same series in another ink, to tell two laws apart.
    pub fn tinted(self, color: Rgb) -> Self {
        Self { color, ..self }
    }
}

/// An axis of a plot: its name, the unit it is read in (from the unit's type, [`Axis::of`]; a
/// pure number, or a counting word, [`Axis::word`], when it has none), and its range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    pub name: &'static str,
    pub unit: crate::units::Measure,
    pub min: f64,
    pub max: f64,
}

/// What the scene measured against what its law predicts.
#[derive(Clone, Debug, PartialEq)]
pub struct Plot {
    pub x: Axis,
    pub y: Axis,
    pub series: Vec<Series>,
}

impl Axis {
    /// A pure number from `min` to `max`; give it a unit with [`Axis::of`].
    pub const fn new(name: &'static str, min: f64, max: f64) -> Self {
        Self {
            name,
            unit: crate::units::Measure::PURE,
            min,
            max,
        }
    }
    /// Read in the unit `U`: its symbol is printed from the type.
    pub const fn of<U: crate::units::Named>(mut self) -> Self {
        self.unit = U::MEASURE;
        self
    }
    /// Read in the unit a form or a holder hands it (made from a unit's type).
    pub const fn unit(mut self, unit: crate::units::Measure) -> Self {
        self.unit = unit;
        self
    }
    /// A pure number counted in `what` (trials, people): a word, not a unit.
    pub const fn word(mut self, what: &'static str) -> Self {
        self.unit = crate::units::Measure::word(what);
        self
    }
    /// An axis from 0 to a little above the largest of `values`, never empty.
    pub fn fit(name: &'static str, values: impl Iterator<Item = f64>) -> Self {
        let top = values.filter(|v| v.is_finite()).fold(0., f64::max);
        Self::new(name, 0., if top > 0. { top * 1.15 } else { 1. })
    }
    /// An axis around all of `values`, never empty.
    pub fn around(name: &'static str, values: impl Iterator<Item = f64>) -> Self {
        let (lo, hi) = values
            .filter(|v| v.is_finite())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                (a.min(v), b.max(v))
            });
        if lo.is_finite() && hi > lo {
            let pad = (hi - lo) * 0.08;
            Self::new(name, lo - pad, hi + pad)
        } else if lo.is_finite() {
            Self::new(name, lo - 1., lo + 1.)
        } else {
            Self::new(name, 0., 1.)
        }
    }
}

impl Stage {
    /// Up to `n` dots in a grid filling `min`..`max`, each coloured by `color(i)` (none: not drawn).
    pub fn grid(
        &mut self,
        min: [f32; 2],
        max: [f32; 2],
        n: usize,
        mut color: impl FnMut(usize) -> Option<(Rgb, f32, f32)>,
    ) {
        let (w, h) = (max[0] - min[0], max[1] - min[1]);
        if n == 0 || w <= 0. || h <= 0. {
            return;
        }
        let cols = ((n as f32 * w / h).sqrt().ceil() as usize).max(1);
        let rows = n.div_ceil(cols).max(1);
        let cell = (w / cols as f32).min(h / rows as f32);
        let r = cell * 0.36;
        for i in 0..n {
            if let Some((c, alpha, glow)) = color(i) {
                let (col, row) = (i % cols, i / cols);
                let at = [
                    min[0] + (col as f32 + 0.5) * cell,
                    min[1] + (row as f32 + 0.5) * cell,
                ];
                self.disc(at, r, c, alpha, glow);
            }
        }
    }
    /// `n` dots of one size, `gap` apart, filling `min`..`max` row by row from the top.
    pub fn pile(&mut self, min: [f32; 2], max: [f32; 2], n: usize, gap: f32, color: Rgb) {
        let cols = ((max[0] - min[0]) / gap).floor().max(1.) as usize;
        let rows = ((max[1] - min[1]) / gap).floor().max(1.) as usize;
        for i in 0..n.min(cols * rows) {
            let (c, r) = (i % cols, i / cols);
            let at = [
                min[0] + (c as f32 + 0.5) * gap,
                min[1] + (r as f32 + 0.5) * gap,
            ];
            self.disc(at, gap * 0.32, color, 0.9, 0.4);
        }
    }
    /// An arrow from `a` to `b` with a head.
    pub fn arrow(
        &mut self,
        a: [f32; 2],
        b: [f32; 2],
        half: f32,
        color: Rgb,
        alpha: f32,
        glow: f32,
    ) {
        self.line(a, b, half, color, alpha, glow);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt();
        if len > 1e-4 {
            let head = (len * 0.3).min(0.03);
            let (ux, uy) = (dx / len, dy / len);
            for s in [-1f32, 1.] {
                let p = [
                    b[0] - head * (ux * 0.87 - s * uy * 0.5),
                    b[1] - head * (uy * 0.87 + s * ux * 0.5),
                ];
                self.line(b, p, half, color, alpha, glow);
            }
        }
    }
}

/// `n + 1` points of `f` from `a` to `b`.
pub fn curve(a: f64, b: f64, n: usize, f: impl Fn(f64) -> f64) -> Vec<[f64; 2]> {
    (0..=n)
        .map(|i| {
            let x = a + (b - a) * i as f64 / n.max(1) as f64;
            [x, f(x)]
        })
        .filter(|p| p[1].is_finite())
        .collect()
}

/// A number in three significant figures (a whole number below ten thousand whole), with a
/// power of ten when it is large or small: what every row, caption and note writes.
pub fn short(v: impl Into<f64>) -> String {
    let v: f64 = v.into();
    if !v.is_finite() {
        return "–".into();
    }
    let a = v.abs();
    if a == 0. {
        "0".into()
    } else if v.fract() == 0. && a < 1e4 {
        format!("{v:.0}").replace('-', "−")
    } else if !(1e-3..1e4).contains(&a) {
        let mut e = a.log10().floor() as i32;
        // A mantissa that rounds to ten is one of the next power: 9.999×10⁻⁵ is 1.00×10⁻⁴.
        if (a / 10f64.powi(e) * 100.).round() >= 1000. {
            e += 1;
        }
        let m = v / 10f64.powi(e);
        format!("{m:.2}×10^{e}").replace('-', "−")
    } else {
        let digits = (2 - a.log10().floor() as i32).max(0) as usize;
        format!("{v:.digits$}").replace('-', "−")
    }
}

/// [`short`] with its sign written when it is positive: a change, +1.20 or −0.300.
pub fn signed(v: impl Into<f64>) -> String {
    let v: f64 = v.into();
    if v > 0. {
        format!("+{}", short(v))
    } else {
        short(v)
    }
}

#[cfg(test)]
mod tests {
    use super::short;

    #[test]
    fn a_short_number_never_writes_a_mantissa_of_ten() {
        // Seen in a real window on le-chatelier: K = 1.00×10⁻⁴ written as 10.00×10⁻⁵.
        assert_eq!(short(9.9999e-5), "1.00×10^−4");
        assert_eq!(short(-9.996e7), "−1.00×10^8");
        assert_eq!(short(1.234e-5), "1.23×10^−5");
    }

    #[test]
    fn a_short_number_shows_at_most_four_figures() {
        // Seen in a real window on electric-field: 133543 V/m.
        assert_eq!(short(133_543.2), "1.34×10^5");
        assert_eq!(short(12_345.), "1.23×10^4");
        assert_eq!(short(9999.), "9999");
        assert_eq!(short(1728.658), "1729");
        assert_eq!(super::signed(0.25), "+0.250");
    }
}
