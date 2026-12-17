//! A glass lens: rays from the tip of an object traced to the lens's two curved faces and
//! bent at each by Snell's law (the law that "light takes the quickest way" finds by small
//! steps downhill in time, held here at this glass's index). Where the bent rays meet is
//! the image, measured; the thin-lens and lensmaker's equations predict it.

use crate::Switch;
use crate::algebra::{Build, N};
use crate::kit;
use crate::kit::Graph;
use crate::math::calculus::tangent_line;
use crate::math::functions::rational_at;
use crate::math::number::square_root_of;
use crate::math::trigonometry::long_side;
use crate::phys::optics::bend;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    curve, ink,
};

/// `v` made one long: its length by Pythagoras's own law.
pub fn norm(v: [f64; 2]) -> [f64; 2] {
    let l = long_side(v[0], v[1]).max(1e-12);
    [v[0] / l, v[1] / l]
}

/// Where a ray from `p` along `d` first meets a circle (centre `c`, radius `r`) ahead: the
/// nearer root t > 0 of |o + t·d|² = r², o = p − c, by the root's own law.
pub fn meet(p: [f64; 2], d: [f64; 2], c: [f64; 2], r: f64) -> Option<[f64; 2]> {
    let o = [p[0] - c[0], p[1] - c[1]];
    let a = (d[0] * d[0] + d[1] * d[1]).max(1e-24);
    let b = o[0] * d[0] + o[1] * d[1];
    let q = o[0] * o[0] + o[1] * o[1] - r * r;
    let disc = b * b - a * q;
    if disc < 0. {
        return None;
    }
    let s = square_root_of(disc);
    let t = [(-b - s) / a, (-b + s) / a]
        .into_iter()
        .find(|t| *t > 1e-9)?;
    Some([p[0] + t * d[0], p[1] + t * d[1]])
}

/// The part of the segment from `a` to `b` inside the stage (Liang-Barsky), if any.
pub fn clip(a: [f32; 2], b: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
    let (lo, hi) = ([0.01f32, 0.01], [1.59f32, 0.99]);
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut t0, mut t1) = (0f32, 1f32);
    for ((p, s), (l, h)) in d.iter().zip(a).zip(lo.iter().zip(hi)) {
        for (p, q) in [(-p, s - l), (*p, h - s)] {
            if p == 0. {
                if q < 0. {
                    return None;
                }
            } else if p < 0. {
                t0 = t0.max(q / p);
            } else {
                t1 = t1.min(q / p);
            }
        }
    }
    (t0 <= t1).then(|| {
        (
            [a[0] + t0 * d[0], a[1] + t0 * d[1]],
            [a[0] + t1 * d[0], a[1] + t1 * d[1]],
        )
    })
}

/// A ray's path, and where and which way it leaves the glass.
pub type Traced = (Vec<[f64; 2]>, Option<([f64; 2], [f64; 2])>);

#[derive(Clone)]
pub struct GlassLens {
    /// Object distance; the faces' radius; the glass's index.
    pub object: Q<Centimetre>,
    pub radius: Q<Centimetre>,
    pub index: Q<Pure>,
    /// Whether the glass bends light at all (off: an index of one).
    pub bends: bool,
    /// Where each ray was, from the object to beyond the lens.
    rays: Vec<Vec<[f64; 2]>>,
    /// The image, measured: its distance and its height, cm (distance below zero: virtual).
    image: Option<[f64; 2]>,
    tried: Vec<[f64; 2]>,
}

/// The sliders, each in its unit.
const OBJECT: Slider<Centimetre> =
    Slider::new(0, Range::new("object distance", 8., 60., 30.).sym("d_o"));
const RADIUS: Slider<Centimetre> = Slider::new(1, Range::new("faces' radius", 10., 40., 20.));
const INDEX: Slider<Pure> = Slider::new(2, Range::new("glass's index", 1.3, 1.8, 1.5));

pub const OPTICS_PARAMS: &[Param] = &[OBJECT.param, RADIUS.param, INDEX.param];

/// A centimetre, and the whole of the object's height: the units a traced length and a
/// magnification are read in.
const CM: Q<Centimetre> = Q::new(1.);
const WHOLE: Q<Pure> = Q::new(1.);

/// The thin-lens equation, 1/d₀ + 1/dᵢ = 1/f, solved for the image's distance.
pub fn lens_image(d: Q<Centimetre>, f: Q<Centimetre>) -> Q<Centimetre> {
    (d * f / (d - f)).to()
}
type Ld = <Metre as Unit>::D;
type Pd = <Dioptre as Unit>::D;

/// A lens's power, one over its focal length: how sharply it turns a ray, for each unit of
/// the ray's height.
fn power_from<'b, T: crate::units::Unit>(b: &'b Build<T>, f: N<'b, Ld>) -> N<'b, Pd> {
    b.number(1.) / f
}

/// The thin lens's own law, as a part of another lens's form: the power 1/f of a lens of focal
/// length `f`, marked there as this lens.
pub fn power_in<'b, T: crate::units::Unit>(b: &'b Build<T>, f: N<'b, Ld>) -> N<'b, Pd> {
    b.entry("thin-lens", || {
        let p = power_from(b, f);
        b.mark(p, "a thin lens's power", 0., Some("thin-lens"));
        p
    })
}

static LAW: crate::law::Law = crate::law::Law::new("thin-lens");

/// The thin lens's own law, as a law called: the power 1/f of a lens of focal length `f`.
pub fn lens_power(f: Q<Metre>) -> Q<Dioptre> {
    LAW.gives((Q::<Pure>::new(1.) / f).to())
}

/// [`power_in`], called once ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = Build::<crate::units::Second>::new();
    power_in(&b, b.constant::<Metre>(0.1, "f"));
    b.finish()
}

/// The object's height and the lens's half height and middle thickness, cm.
pub const TALL: f64 = 2.;
pub const APERTURE: f64 = 2.5;
pub const THICK: f64 = 0.6;

impl GlassLens {
    pub(crate) fn new() -> Self {
        let mut g = Self {
            object: OBJECT.start(),
            radius: RADIUS.start(),
            index: INDEX.start(),
            bends: true,
            rays: Vec::new(),
            image: None,
            tried: Vec::new(),
        };
        g.trace();
        g
    }
    pub fn n(&self) -> f64 {
        if self.bends { self.index.value() } else { 1. }
    }
    /// Lensmaker's, thin and with both faces alike: 1/f = (n − 1)(2/R), for the glass's
    /// index whether or not the rays bend at it.
    pub fn focal(&self) -> Q<Centimetre> {
        self.radius / ((self.index.value() - 1.) * 2.).max(1e-12)
    }
    /// The thin-lens equation's image distance: 1/d₀ + 1/dᵢ = 1/f.
    pub fn law(&self) -> Q<Centimetre> {
        lens_image(self.object, self.focal())
    }
    /// One ray from the object's tip toward height `y` on the lens: its path, and its last
    /// point and direction.
    pub fn ray(&self, y: f64) -> Traced {
        let start = [-self.object.value(), TALL];
        let mut d = norm([self.object.value(), y - TALL]);
        let mut path = vec![start];
        let n = self.n();
        let r = self.radius.value();
        // The front face is a circle centred behind the lens, the back face one in front.
        let front = [-THICK / 2. + r, 0.];
        let back = [THICK / 2. - r, 0.];
        let Some(p1) = meet(start, d, front, r) else {
            return (path, None);
        };
        path.push(p1);
        let n1 = norm([p1[0] - front[0], p1[1] - front[1]]);
        let n1 = [-n1[0], -n1[1]];
        let Some(d1) = bend(d, n1, 1., n) else {
            return (path, None);
        };
        d = norm(d1);
        let Some(p2) = meet(p1, d, back, r) else {
            return (path, None);
        };
        path.push(p2);
        let n2 = norm([p2[0] - back[0], p2[1] - back[1]]);
        let Some(d2) = bend(d, n2, n, 1.) else {
            return (path, None);
        };
        d = norm(d2);
        (path, Some((p2, d)))
    }
    /// All rays traced; the image where the nearest-axis pair of rays meet (or their lines
    /// back, for a virtual image).
    pub fn trace(&mut self) {
        let ys: Vec<f64> = (0..9)
            .map(|k| APERTURE * (k as f64 / 4. - 1.) * 0.9)
            .collect();
        self.rays.clear();
        let mut outs = Vec::new();
        for y in &ys {
            let (mut path, out) = self.ray(*y);
            if let Some((p, d)) = out {
                path.push([p[0] + d[0] * 200., p[1] + d[1] * 200.]);
                outs.push((*y, p, d));
            }
            self.rays.push(path);
        }
        // The image: where rays through the middle of the lens cross, a ray each side of the
        // middle (small apertures, as the thin-lens law assumes).
        let near: Vec<_> = {
            let mut v = outs.clone();
            v.sort_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
            v.into_iter().take(3).collect()
        };
        self.image = match near.as_slice() {
            [(_, p, d), _, (_, q, e)] | [(_, p, d), (_, q, e)] => {
                let den = d[0] * e[1] - d[1] * e[0];
                (den.abs() > 1e-12).then(|| {
                    let t = ((q[0] - p[0]) * e[1] - (q[1] - p[1]) * e[0]) / den;
                    [p[0] + t * d[0], p[1] + t * d[1]]
                })
            }
            _ => None,
        };
    }
}

impl Model for GlassLens {
    fn set(&mut self, values: &[f64]) {
        self.object = OBJECT.read(values);
        self.radius = RADIUS.read(values);
        self.index = INDEX.read(values);
        self.trace();
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.bends = on;
            self.tried.clear();
            self.trace();
        }
    }
    fn step(&mut self, _: crate::Dt) {
        if let Some(i) = self.image {
            let d = self.object.value();
            self.tried.retain(|q| (q[0] - d).abs() > 0.4);
            self.tried.push([d, i[0]]);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (d, f) = (self.object, self.focal());
        let law = lens_image(d, f);
        let mut out = vec![Row::new("focal length", f).row()];
        // The thin lens's equations take a ray's sine for its angle: the sine's tangent line at
        // nought (the linearization's own law), for the steepest ray from the tip to the lens,
        // against its sine.
        let steepest = (TALL + APERTURE).atan2(self.object.value());
        out.push(
            Row::new(
                "steepest ray's sine, near the axis",
                WHOLE * tangent_line(0., 1., 0., steepest),
            )
            .against(WHOLE * steepest.sin())
            .row(),
        );
        if let Some(i) = self.image {
            out.push(Row::new("image distance", CM * i[0]).against(law).row());
            // The thin lens's equation, 1/d_o + 1/d_i = 1/f, as a rational function of d_o:
            // d_i = f·d_o/(d_o − f), against where the traced rays met.
            let (dv, fv) = (d.value(), f.value());
            if (dv - fv).abs() > 0.5 {
                out.push(
                    Row::new(
                        "image distance, by the equation",
                        CM * rational_at(&[0., fv], &[-fv, 1.], dv),
                    )
                    .against(CM * i[0])
                    .row(),
                );
            }
            out.push(
                Row::new("magnification", WHOLE * (i[1] / TALL))
                    .against((-law / d).to())
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // Centimetres on the stage: the lens in the middle, 60 cm each way.
        // Heights drawn five times larger than lengths, so the rays can be told apart.
        let k = 0.0115f32;
        let at = |p: [f64; 2]| [0.8 + p[0] as f32 * k, 0.5 - p[1] as f32 * k * 5.];
        stage.line(at([-70., 0.]), at([70., 0.]), 0.0015, ink::DIM, 1., 0.);
        // The glass: its two faces, as arcs.
        let n = 24;
        for (c, s) in [
            ([-THICK / 2. + self.radius.value(), 0.], -1.),
            ([THICK / 2. - self.radius.value(), 0.], 1.),
        ] {
            let pts: Vec<[f32; 2]> = (0..=n)
                .map(|i| {
                    let y = APERTURE * (2. * i as f64 / n as f64 - 1.);
                    let x = c[0]
                        + s * (self.radius.value() * self.radius.value() - y * y)
                            .max(0.)
                            .sqrt();
                    at([x, y])
                })
                .collect();
            stage.path(&pts, 0.003, ink::COOL, 0.9, 0.4);
        }
        // The glass filled between its faces, row by row.
        let rows = 40;
        for i in 0..rows {
            let (y0, y1) = (
                APERTURE * (2. * i as f64 / rows as f64 - 1.),
                APERTURE * (2. * (i + 1) as f64 / rows as f64 - 1.),
            );
            let y = (y0 + y1) / 2.;
            let face = |c: f64, s: f64| {
                c + s
                    * (self.radius.value() * self.radius.value() - y * y)
                        .max(0.)
                        .sqrt()
            };
            let left = face(-THICK / 2. + self.radius.value(), -1.);
            let right = face(THICK / 2. - self.radius.value(), 1.);
            if right > left {
                let (a, b) = (at([left, y1]), at([right, y0]));
                stage.rect(
                    [a[0].min(b[0]), a[1].min(b[1])],
                    [a[0].max(b[0]), a[1].max(b[1]) + 0.001],
                    0.,
                    ink::COOL,
                    0.22,
                    0.,
                );
            }
        }
        // Focal points, each side.
        for s in [-1., 1.] {
            let f = at([s * self.focal().value(), 0.]);
            stage.disc(f, 0.006, ink::MUTED, 1., 0.3);
            stage.tag([f[0], f[1] + 0.035], "F", ink::MUTED, Anchor::Middle);
        }
        stage.tag(
            [0.8, at([0., -APERTURE])[1] + 0.04],
            format!("f = {} cm", crate::short(self.focal().value())),
            ink::COOL,
            Anchor::Middle,
        );
        // The object and its rays.
        stage.arrow(
            at([-self.object.value(), 0.]),
            at([-self.object.value(), TALL]),
            0.004,
            ink::GREEN,
            1.,
            0.5,
        );
        for path in &self.rays {
            for w in path.windows(2) {
                if let [a, b] = w
                    && let Some((a, b)) = clip(at(*a), at(*b))
                {
                    stage.line(a, b, 0.0018, ink::GOLD, 0.7, 0.4);
                }
            }
        }
        // The image, where the rays met: real, a solid arrow; virtual, the rays' lines back.
        if let Some(i) = self.image
            && i[0].abs() < 70.
        {
            let real = i[0] > 0.;
            if real {
                stage.arrow(at([i[0], 0.]), at(i), 0.004, ink::HOT, 1., 0.6);
            } else {
                for j in 0..8 {
                    let f = j as f64 / 8.;
                    stage.disc(at([i[0], i[1] * f]), 0.004, ink::HOT, 0.8, 0.4);
                }
                stage.disc(at(i), 0.007, ink::HOT, 1., 0.6);
            }
            stage.tag(
                [at(i)[0], at([0., 0.])[1] + 0.06],
                if real { "image" } else { "image (virtual)" },
                ink::HOT,
                Anchor::Middle,
            );
        }
        stage.tag(
            at([-self.object.value(), -1.5]),
            "object",
            ink::GREEN,
            Anchor::Middle,
        );
        kit::note(stage, "drag the object");
        stage.tag([1.54, 0.07], "heights drawn × 5", ink::MUTED, Anchor::End);
    }
    fn plot(&self) -> Plot {
        let f = self.focal();
        let law = move |d: f64| lens_image(CM * d, f).value();
        let mut plot = Graph::<Centimetre, Centimetre>::new(
            Axis::new("object distance", 0., 62.),
            Axis::new("image distance", -80., 120.),
        )
        .measured(
            "traced",
            Trace::Dots,
            self.tried.iter().map(|p| (CM * p[0], CM * p[1])),
            ink::HOT,
        )
        .done();
        // The law's two branches: a virtual image inside f, a real one beyond.
        plot.series.extend([
            Series::theory(
                "the law",
                Trace::Line,
                curve(8., f.value() * 0.98, 60, law)
                    .into_iter()
                    .filter(|p| p[1] > -400.)
                    .collect(),
            ),
            Series::theory(
                "the law",
                Trace::Line,
                curve(f.value() * 1.02, 62., 60, law)
                    .into_iter()
                    .filter(|p| p[1] < 400.)
                    .collect(),
            ),
        ]);
        plot
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        let x = (f64::from(at[0]) - 0.8) / 0.0115;
        (x < -2.).then_some((0, -x))
    }
    fn poke(&mut self) {
        self.tried.clear();
    }
}

pub const GLASS: Lens = Lens {
    scale: Some(-1),
    formula: Some("thin-lens"),
    params: OPTICS_PARAMS,
    switches: &[Switch::term(
        "bending at the glass",
        &["image distance", "magnification"],
    )],
    offer: Some(offered),
    poke: Some("Clear the points"),
    ..crate::phys::spine::lens_of("thin-lens", "4D", |_| Box::new(GlassLens::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The rays are traced by Pythagoras's and the root's own laws: either asked wrong, the
    /// image moves off the thin-lens equation.
    #[test]
    fn a_wrong_length_or_root_moves_the_image() {
        let off = |key: &'static str| {
            crate::law::wrong(key, || {
                GlassLens::new()
                    .observables()
                    .into_iter()
                    .find(|o| o.name() == "image distance")
                    .and_then(|o| o.off())
            })
        };
        let right = GlassLens::new()
            .observables()
            .into_iter()
            .find(|o| o.name() == "image distance")
            .and_then(|o| o.off());
        assert!(right.is_some_and(|x| x < 0.05), "{right:?}");
        for key in ["pythagoras", "roots"] {
            assert!(off(key).is_some_and(|x| x > 0.1), "{key}: {:?}", off(key));
        }
    }

    #[test]
    fn traced_rays_meet_where_the_thin_lens_equation_says() {
        let mut g = GlassLens::new();
        for (d, real) in [(30., true), (50., true), (12., false)] {
            g.set(&[d, 20., 1.5]);
            let i = g.image.unwrap_or([0., 0.]);
            let law = g.law().value();
            assert_eq!(i[0] > 0., real, "{d}: {i:?}");
            assert!((i[0] / law - 1.).abs() < 0.06, "{d}: {} {law}", i[0]);
            assert!((i[1] / TALL + law / d).abs() < 0.08, "{d}: {}", i[1]);
        }
        g.switch(0, false);
        assert!(g.image.is_none_or(|i| i[0].abs() > 1e3 || i[0] < 0.));
    }
}
