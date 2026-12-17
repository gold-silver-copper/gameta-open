use crate::Switch;
use crate::kit;
use crate::kit::Graph;
use crate::math::functions::rational_at;
use crate::math::linear::sum_of_arrows;
use crate::math::trigonometry::conic_r;
use crate::math::trigonometry::{long_side, short_side};
use crate::phys::optics::turned_back;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

/// A curved mirror: each ray leaves it at the angle it came, and the rays from one point
/// of a thing meet again at a point of its image.
#[derive(Clone)]
pub struct Mirror {
    /// The thing's distance from the mirror, and the mirror's radius of curve.
    pub object: Q<Centimetre>,
    pub radius: Q<Centimetre>,
    pub curved: bool,
    /// The second vector added: twice the ray's part along the normal, taken away. Without
    /// it the light goes on as it came.
    pub bounced: bool,
    /// Each ray: where it leaves the thing's tip, where it meets the mirror, its heading after.
    rays: Vec<[[f64; 2]; 3]>,
    /// Where the two rays nearest the axis meet (or seem to come from).
    image: Option<[f64; 2]>,
    pub clock: Q<Second>,
}

/// The sliders, each in its unit.
const OBJECT: Slider<Centimetre> = Slider::new(
    0,
    Range::new("the thing's distance", 5., 80., 60.).sym("d_o"),
);
const RADIUS: Slider<Centimetre> = Slider::new(
    1,
    Range::new("mirror's radius of curve", 20., 80., 40.).sym("R"),
);

/// A centimetre, and the thing's own size: the units a traced length and a size are read in.
const CM: Q<Centimetre> = Q::new(1.);
const THING: Q<Pure> = Q::new(1.);

pub const MIRROR_PARAMS: &[Param] = &[OBJECT.param, RADIUS.param];

/// The mirror equation, 1/d₀ + 1/dᵢ = 1/f with f = R/2, solved for the image's distance.
pub fn mirror_image(d: Q<Centimetre>, r: Q<Centimetre>) -> Q<Centimetre> {
    (r * d / (d * 2. - r)).to()
}
/// The thing's height, cm.
const TALL: f64 = 2.;

impl Mirror {
    pub(crate) fn new() -> Self {
        let mut m = Self {
            object: OBJECT.start(),
            radius: RADIUS.start(),
            curved: true,
            bounced: true,
            rays: Vec::new(),
            image: None,
            clock: Q::new(0.),
        };
        m.trace();
        m
    }
    /// The law: 1/d₀ + 1/dᵢ = 2/R; a flat mirror's image is as far behind as the thing is in front.
    pub fn law(&self) -> Q<Centimetre> {
        mirror_image(self.object, self.radius)
    }
    /// A ray from `from` to the mirror at height `y`: the mirror point, the unit vectors
    /// of the ray and of the mirror's normal there.
    pub fn meet_from(&self, from: [f64; 2], y: f64) -> ([f64; 2], [f64; 2], [f64; 2]) {
        let (at, normal) = if self.curved {
            let r = self.radius.value();
            // The mirror's depth at height y, by Pythagoras's own law.
            let x = -r + short_side(r, y.abs().min(r));
            let n = [(-r - x) / r, -y / r];
            ([x, y], n)
        } else {
            ([0., y], [-1., 0.])
        };
        let d = [at[0] - from[0], at[1] - from[1]];
        let len = long_side(d[0], d[1]).max(1e-12);
        (at, [d[0] / len, d[1] / len], normal)
    }
    pub fn meet(&self, y: f64) -> ([f64; 2], [f64; 2], [f64; 2]) {
        self.meet_from([-self.object.value(), TALL], y)
    }
    /// The ray from `from` that meets the mirror at height `y`, after the mirror: where it
    /// leaves from and its heading.
    pub fn turned(&self, from: [f64; 2], y: f64) -> ([f64; 2], [f64; 2]) {
        let (at, d, n) = self.meet_from(from, y);
        (at, sum_of_arrows(&self.headings(d, n)))
    }
    /// The vectors added for a ray of heading `d` meeting a mirror of normal `n`.
    fn headings(&self, d: [f64; 2], n: [f64; 2]) -> Vec<[f64; 2]> {
        if self.bounced {
            vec![d, turned_back(d, n)]
        } else {
            vec![d]
        }
    }
    /// Trace the rays; the one shown in the vector sum sweeps slowly across the mirror.
    pub fn trace(&mut self) {
        let span = (self.radius.value() * 0.22).min(8.);
        self.rays.clear();
        let tip = [-self.object.value(), TALL];
        for i in 0..7 {
            let y = span * (f64::from(i) / 3. - 1.);
            let (at, out) = self.turned(tip, y);
            self.rays.push([tip, at, out]);
        }
        // The image of the thing's foot: where two rays from it that meet the mirror close
        // beside its middle cross. The image of its tip: on the ray that meets the mirror
        // square on and comes straight back, at that distance.
        let foot = [-self.object.value(), 0.];
        let ((a, u), (b, v)) = (self.turned(foot, -0.2), self.turned(foot, 0.2));
        let det = u[0] * v[1] - u[1] * v[0];
        self.image = (det.abs() > 1e-12).then(|| {
            let t = ((b[0] - a[0]) * v[1] - (b[1] - a[1]) * v[0]) / det;
            let x = a[0] + t * u[0];
            // Square on: aimed at the middle of the mirror's curve (or level, if it is flat).
            let away = self.radius.value() - self.object.value();
            let slope = if self.curved && away.abs() > 1e-9 {
                TALL / away
            } else {
                0.
            };
            [x, TALL + slope * (x + self.object.value())]
        });
    }
    /// Where a ray from far off along the axis, a millimetre from it, crosses the axis after
    /// the mirror, cm in front of it.
    pub fn far_focus(&self) -> Option<f64> {
        let (at, out) = self.turned([-1e7, 0.1], 0.1);
        (out[1].abs() > 1e-15).then(|| {
            let t = -at[1] / out[1];
            -(at[0] + t * out[0])
        })
    }
    /// The image's distance in front of the mirror, cm (behind it: negative).
    pub fn image_distance(&self) -> Option<f64> {
        self.image.map(|p| -p[0])
    }
}

impl Model for Mirror {
    fn set(&mut self, values: &[f64]) {
        self.object = OBJECT.read(values);
        self.radius = RADIUS.read(values);
        self.trace();
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.curved = on;
            self.trace();
        }
        if index == 1 {
            self.bounced = on;
            self.trace();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.clock = self.clock + Q::<Second>::from_si(dt.at_most(0.1).s());
        self.trace();
    }
    fn observables(&self) -> Vec<Observable> {
        let (d, r) = (self.object, self.radius);
        let law = mirror_image(d, r);
        let mut out = Vec::new();
        if let Some(p) = self.image {
            let (far, size) = (
                Row::new("image's distance", CM * -p[0]),
                Row::new("image's size over the thing's", THING * (p[1] / TALL)),
            );
            // At half the radius the law's image is at no distance at all.
            if (2. * self.object.value() - self.radius.value()).abs() > 0.5 {
                out.push(far.against(law).row());
                out.push(size.against((-law / d).to()).row());
                // The mirror equation, 1/d_o + 1/d_i = 2/R, as a rational function of d_o:
                // d_i = R·d_o/(2·d_o − R), against where the traced rays met.
                let (dv, rv) = (d.value(), r.value());
                out.push(
                    Row::new(
                        "image's distance, by the equation",
                        CM * rational_at(&[0., rv], &[-rv, 2.], dv),
                    )
                    .against(CM * -p[0])
                    .row(),
                );
            } else {
                out.push(far.row());
                out.push(size.row());
            }
        }
        out.push(Row::new("where far light gathers", r / 2.).row());
        // The parabola its sphere stands for near the axis, its focus R/2 from its vertex (a
        // conic's own law, e = 1, at its vertex), against where a far ray close to the axis
        // crosses it after the mirror, traced.
        if self.curved
            && let Some(f) = self.far_focus()
        {
            out.push(
                Row::new("focus, the parabola's", CM * conic_r(r.value(), 1., 0.))
                    .against(CM * f)
                    .row(),
            );
        }
        // A ray of length one in leaves as long as it came: its heading out's long side.
        if let Some([_, _, heading]) = self.rays.first() {
            out.push(
                Row::new(
                    "length out, of in",
                    THING * long_side(heading[0], heading[1]),
                )
                .against(THING)
                .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let k = 0.0125f32;
        let at = |p: [f64; 2]| [1.3 + p[0] as f32 * k, 0.5 - p[1] as f32 * k * 4.];
        stage.line([0.1, 0.5], [1.5, 0.5], 0.0015, ink::WALL, 1., 0.);
        // The mirror.
        let span = (self.radius.value() * 0.3).min(11.);
        let arc: Vec<[f32; 2]> = (0..=30)
            .map(|i| {
                let y = span * (f64::from(i) / 15. - 1.);
                let x = if self.curved {
                    -self.radius.value()
                        + (self.radius.value() * self.radius.value() - y * y)
                            .max(0.)
                            .sqrt()
                } else {
                    0.
                };
                at([x, y])
            })
            .collect();
        // Its silvered face, the hatched back behind it.
        let back: Vec<[f32; 2]> = arc.iter().map(|p| [p[0] + 0.012, p[1]]).collect();
        stage.path(&back, 0.008, kit::shade(ink::MUTED, 0.4), 1., 0.);
        for p in arc.iter().step_by(2) {
            stage.line(
                [p[0] + 0.012, p[1]],
                [p[0] + 0.03, p[1] + 0.015],
                kit::pen::HAIR,
                ink::DIM,
                0.9,
                0.,
            );
        }
        stage.path(&arc, 0.004, kit::light(ink::COOL, 0.5), 1., 0.6);
        for [from, on, out] in &self.rays {
            stage.line(at(*from), at(*on), 0.0015, ink::GOLD, 0.7, 0.2);
            // As far as a little past where the rays meet (or a way, if they never do).
            let reach = match self.image {
                Some(p) if p[0] < 0. => (p[0] - on[0]).abs() * 1.35,
                _ => 45.,
            };
            let far = [on[0] + out[0] * reach, on[1] + out[1] * reach];
            stage.line(at(*on), at(far), 0.0015, ink::GOLD, 0.7, 0.2);
            if self.image.is_some_and(|p| p[0] > 0.) {
                // Behind the mirror: where the rays seem to come from.
                let back = [on[0] - out[0] * 60., on[1] - out[1] * 60.];
                stage.line(at(*on), at(back), 0.001, ink::DIM, 0.6, 0.);
            }
        }
        stage.arrow(
            at([-self.object.value(), 0.]),
            at([-self.object.value(), TALL]),
            0.004,
            ink::GREEN,
            1.,
            0.5,
        );
        stage.tag(
            at([-self.object.value(), -2.5]),
            "the thing",
            ink::GREEN,
            Anchor::Middle,
        );
        if let Some(p) = self.image {
            stage.arrow(at([p[0], 0.]), at(p), 0.004, ink::HOT, 1., 0.5);
            stage.tag(
                at([p[0], if p[1] < 0. { 2.5 } else { -2.5 }]),
                "image",
                ink::HOT,
                Anchor::Middle,
            );
        }
        if self.curved {
            stage.disc(
                at([-self.radius.value() / 2., 0.]),
                0.006,
                ink::INK,
                0.9,
                0.3,
            );
        }
        stage.tag(
            [0.1, 0.08],
            "drag the thing; heights drawn four times as tall",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let r = self.radius.value();
        let law = |d: f64| mirror_image(CM * d, CM * r).value();
        let mut plot = Graph::<Centimetre, Centimetre>::new(
            Axis::new("the thing's distance", 0., 82.),
            Axis::new("image's distance", -100., 160.),
        )
        .measured(
            "where the rays meet",
            Trace::Dots,
            self.image_distance().map(|d| (self.object, CM * d)),
            ink::HOT,
        )
        .done();
        // The law on each side of where far light gathers, drawn apart.
        plot.series.extend([
            Series::law("the law", 5., r / 2. - 1., 30, law),
            Series::law("the law", r / 2. + 1., 80., 60, law),
        ]);
        plot
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        (at[0] < 1.25).then(|| (0, f64::from((1.3 - at[0]) / 0.0125)))
    }
}

pub const MIRROR: Lens = Lens {
    scale: Some(-1),
    params: MIRROR_PARAMS,
    switches: &[
        Switch::term(
            "the mirror's curve",
            &["image's distance", "image's size over the thing's"],
        ),
        Switch::term(
            "the normal's part taken away twice",
            &["image's distance", "image's size over the thing's"],
        ),
    ],
    ..crate::phys::spine::lens_of("mirror", "4D", |_| Box::new(Mirror::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_curved_mirror_puts_the_image_where_the_mirror_equation_says() {
        let mut m = Mirror::new();
        for (d, r) in [(60., 40.), (30., 40.), (10., 40.), (50., 80.)] {
            m.set(&[d, r]);
            let di = m.image_distance().unwrap_or(f64::NAN);
            assert!(
                (di / m.law().value() - 1.).abs() < 0.005,
                "{d} {r}: {di} {}",
                m.law().value()
            );
        }
        // Inside half the radius the image is behind the mirror, upright and larger.
        m.set(&[10., 40.]);
        let p = m.image.unwrap_or([f64::NAN; 2]);
        assert!(p[0] > 0. && p[1] > TALL);
        // Flat: as far behind as the thing is in front, the same size.
        m.switch(0, false);
        let p = m.image.unwrap_or([f64::NAN; 2]);
        assert!((p[0] - 10.).abs() < 1e-6 && (p[1] - TALL).abs() < 1e-6);
    }
}
