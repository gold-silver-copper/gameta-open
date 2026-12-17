use crate::algebra::{Build, Form, N};
use crate::kit::{self, Graph};
use crate::math::calculus::least_on;
use crate::math::trigonometry::{angle, long_side, sin};
use crate::math::{Method, Stepper};
use crate::phys::constants::{LIGHT, PERMEABILITY, PERMITTIVITY};
use crate::phys::magnetism::light_speed_of;
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// Light from a lamp to a target across a boundary, its crossing point stepped downhill in time.
#[derive(Clone)]
pub struct Fermat {
    /// The crossing point along the boundary, m from the middle.
    pub s: Stepper,
    pub n1: Q<Pure>,
    pub n2: Q<Pure>,
    /// The target's place across, below the boundary.
    pub target: Q<Metre>,
    /// Whether the crossing point is stepped downhill in time (off: the path it started from
    /// stays).
    pub searching: bool,
}

/// The sliders, each in its unit.
const ABOVE: Slider<Pure> = Slider::new(0, Range::new("index above", 1., 2., 1.).sym("n_1"));
const BELOW: Slider<Pure> = Slider::new(1, Range::new("index below", 1., 2., 1.5).sym("n_2"));
const TARGET: Slider<Metre> = Slider::new(2, Range::new("target across", -0.6, 0.6, 0.45));

pub const FERMAT_PARAMS: &[Param] = &[ABOVE.param, BELOW.param, TARGET.param];
pub const LAMP: [f64; 2] = [-0.5, 0.4];
const DEPTH: f64 = 0.4;
/// The search's time the slowest crossing of the sliders' range takes to rest, s.
const SEARCHED_BY: f64 = 5.;

impl Fermat {
    pub(crate) fn new() -> Self {
        let mut f = Self {
            s: Stepper::new(vec![-0.3], crate::step!(0.004), Method::Euler),
            n1: ABOVE.start(),
            n2: BELOW.start(),
            target: TARGET.start(),
            searching: true,
        };
        f.s.what = (
            "crossing point",
            crate::units::measure::<crate::units::Metre>(),
        );
        f
    }
    /// Travel time a unit of c: n times the length on each side (each the long side of its
    /// right triangle, by Pythagoras).
    pub fn time(&self, x: f64) -> f64 {
        let a = long_side(x - LAMP[0], LAMP[1]);
        let b = long_side(self.target.value() - x, DEPTH);
        self.n1.value() * a + self.n2.value() * b
    }
    /// [`Fermat::time`] worked out apart, for the law the rows are held to.
    fn time_apart(&self, x: f64) -> f64 {
        let a = (x - LAMP[0]).hypot(LAMP[1]);
        let b = (self.target.value() - x).hypot(DEPTH);
        self.n1.value() * a + self.n2.value() * b
    }
    /// The least travel time, by the law apart: the time at the crossing where Snell's law
    /// holds, n₁ sin θ₁ = n₂ sin θ₂, found by halving.
    pub fn least(&self) -> Q<Picosecond> {
        let gap = |x: f64| {
            let s1 = (x - LAMP[0]) / (x - LAMP[0]).hypot(LAMP[1]);
            let s2 = (self.target.value() - x) / (self.target.value() - x).hypot(DEPTH);
            self.n1.value() * s1 - self.n2.value() * s2
        };
        let (mut lo, mut hi) = (LAMP[0], self.target.value().max(LAMP[0]));
        for _ in 0..100 {
            let mid = (lo + hi) / 2.;
            if gap(mid) < 0. { lo = mid } else { hi = mid }
        }
        (Q::<Metre>::from_si(self.time_apart((lo + hi) / 2.)) / LIGHT).to()
    }
    /// The slope of the travel time at `x`, a unit of c: the downhill steps move the crossing
    /// against it.
    fn slope(&self, x: f64) -> f64 {
        let e = 1e-6;
        (self.time(x + e) - self.time(x - e)) / (2. * e)
    }
    /// Whether the search has come to rest: its slope under a thousandth (the crossing moving
    /// under a millimetre a second of the search), or it has searched for as long as the
    /// slowest of the sliders' range takes ([`SEARCHED_BY`]; with a part taken away it may
    /// never rest). Not searching, the light keeps its path from the start.
    pub fn rests(&self) -> bool {
        !self.searching || self.slope(self.s.first()).abs() < 1e-3 || self.s.t >= SEARCHED_BY
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        if !self.searching {
            return;
        }
        let me = self.clone();
        // Downhill in time: the step against the slope of the travel time.
        self.s.advance(dt, &|_, y, d| {
            if let (Some(x), Some(d)) = (y.first(), d.first_mut()) {
                *d = -me.slope(*x);
            }
        });
    }
    /// The time light takes along the path crossing at `x`: each length over the light's
    /// speed there, c/n, c the wave of fields' own 1/√(μ₀ε₀).
    pub fn travel(&self, x: Q<Metre>) -> Q<Picosecond> {
        let a = Q::<Metre>::from_si(long_side(x.value() - LAMP[0], LAMP[1]));
        let b = Q::<Metre>::from_si(long_side(self.target.value() - x.value(), DEPTH));
        (a / speed_in(self.n1.value()) + b / speed_in(self.n2.value())).to()
    }
    pub fn sines(&self) -> (f64, f64) {
        let x = self.s.first();
        let a = ((x - LAMP[0]).powi(2) + LAMP[1].powi(2)).sqrt();
        let target = self.target.value();
        let b = ((target - x).powi(2) + DEPTH.powi(2)).sqrt();
        ((x - LAMP[0]) / a, (target - x) / b)
    }
    pub fn to_stage(p: [f64; 2]) -> [f32; 2] {
        [(0.8 + p[0]) as f32, (0.5 - p[1]) as f32]
    }
}

impl Model for Fermat {
    fn set(&mut self, values: &[f64]) {
        self.n1 = ABOVE.read(values);
        self.n2 = BELOW.read(values);
        self.target = TARGET.read(values);
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.searching {
            // Taken away, the light keeps the bad path it started from.
            self.searching = on;
            self.s.restart(vec![-0.3]);
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 0.6);
    }
    fn observables(&self) -> Vec<Observable> {
        let (s1, s2) = self.sines();
        let x = Q::<Metre>::from_si(self.s.first());
        // The angle from the normal on the lamp's side, back from its legs, and its sine.
        let th1 = angle(x.value() - LAMP[0], LAMP[1]);
        let searching = !self.rests();
        let mut out = vec![
            Row::new("n₁ sin θ₁", self.n1 * sin(th1))
                .against(self.n2 * s2)
                .row()
                .waiting_if(searching),
            Row::new("travel time", self.travel(x))
                .against(self.least())
                .row()
                .waiting_if(searching),
            Row::new("crossing point", x).row(),
        ];
        // Where the travel time is least, found by the extrema's own law, against where the
        // small steps downhill have come to.
        let least = least_on(
            |x| self.time(x),
            LAMP[0],
            self.target.value().max(LAMP[0]),
            64,
        );
        out.push(
            Row::new("crossing, where the time is least", METRE * least)
                .against(x)
                .row()
                .waiting_if(searching),
        );
        if let Some(bent) = snell_sine(self.n1.value(), self.n2.value(), s1) {
            out.push(Row::new("sin θ₂, Snell's", ONE * bent).row());
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // Two media, each tinted as dense as its index; the paths tried on the way faint and
        // the one now bright, from the lamp to the target; at the crossing the normal and the
        // angles each side makes with it, as the model's crossing point makes them.
        kit::wash(
            stage,
            [0.05, 0.03],
            [1.55, 0.5],
            ink::COOL,
            0.05 + 0.12 * (self.n1.value() - 1.) as f32,
        );
        kit::liquid(
            stage,
            [0.05, 0.5],
            [1.55, 0.97],
            ink::COOL,
            0.15 + 0.5 * (self.n2.value() - 1.) as f32,
        );
        let x = self.s.first();
        for p in self.s.trace().iter().rev().take(40).step_by(4) {
            let c = Self::to_stage([p[1], 0.]);
            stage.line(Self::to_stage(LAMP), c, 0.0012, ink::GOLD, 0.2, 0.);
            stage.line(
                c,
                Self::to_stage([self.target.value(), -DEPTH]),
                0.0012,
                ink::GOLD,
                0.2,
                0.,
            );
        }
        let c = Self::to_stage([x, 0.]);
        kit::glow_path(
            stage,
            &[
                Self::to_stage(LAMP),
                c,
                Self::to_stage([self.target.value(), -DEPTH]),
            ],
            0.003,
            ink::GOLD,
            1.,
        );
        stage.line([c[0], 0.1], [c[0], 0.9], 0.0012, ink::DIM, 0.8, 0.);
        let a1 = (x - LAMP[0]).abs().atan2(LAMP[1]);
        let a2 = (self.target.value() - x).abs().atan2(DEPTH);
        let arc = |stage: &mut Stage, from: f32, sweep: f32, r: f32, down: bool| {
            let pts: Vec<[f32; 2]> = (0..=16)
                .map(|i| {
                    let t = sweep * i as f32 / 16.;
                    let (dx, dy) = (t.sin(), t.cos());
                    if down {
                        [c[0] + from * r * dx, c[1] + r * dy]
                    } else {
                        [c[0] + from * r * dx, c[1] - r * dy]
                    }
                })
                .collect();
            stage.path(&pts, kit::pen::FINE, ink::INK, 0.8, 0.);
        };
        let s1 = if LAMP[0] < x { -1. } else { 1. };
        let s2 = if self.target.value() > x { 1. } else { -1. };
        arc(stage, s1, a1 as f32, 0.12, false);
        arc(stage, s2, a2 as f32, 0.12, true);
        stage.tag(
            [c[0] + s1 * 0.06, c[1] - 0.16],
            format!("{}°", crate::short(a1.to_degrees())),
            ink::INK,
            Anchor::Middle,
        );
        stage.tag(
            [c[0] + s2 * 0.06, c[1] + 0.18],
            format!("{}°", crate::short(a2.to_degrees())),
            ink::INK,
            Anchor::Middle,
        );
        stage.tag(
            [1.52, 0.46],
            format!("n = {}", crate::short(self.n1.value())),
            ink::MUTED,
            Anchor::End,
        );
        stage.tag(
            [1.52, 0.56],
            format!("n = {}", crate::short(self.n2.value())),
            ink::COOL,
            Anchor::End,
        );
        kit::ball(stage, Self::to_stage(LAMP), 0.018, ink::GOLD, 1.5);
        kit::ball(
            stage,
            Self::to_stage([self.target.value(), -DEPTH]),
            0.016,
            ink::GREEN,
            0.8,
        );
        stage.tag(
            [0.08, 0.94],
            "drag the green target",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let x = Q::<Metre>::from_si(self.s.first());
        let times = (0..=40).map(|i| {
            self.travel(Q::new(-0.7) + Q::new(1.4) * (f64::from(i) / 40.))
                .value()
        });
        Graph::<Metre, Picosecond>::new(
            Axis::new("crossing point", -0.7, 0.7),
            Axis::around("travel time", times),
        )
        .law_named("time of each path", |x| self.travel(x))
        .measured("now", Trace::Dots, [(x, self.travel(x))], ink::GOLD)
        .done()
    }
    fn poke(&mut self) {
        self.s.restart(vec![-0.5]);
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        (at[1] > 0.55).then(|| (2, f64::from(at[0]) - 0.8))
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s)]
    }
}

const ONE: Q<Pure> = Q::new(1.);
const METRE: Q<Metre> = Q::new(1.);

/// Snell's law: the sine of the angle from the normal past a boundary, from index `n1` to
/// `n2`, of a ray at `sin1`: n₁·sin θ₁/n₂.
fn across<'b, T: Unit>(
    b: &'b Build<T>,
    n1: N<'b, One>,
    n2: N<'b, One>,
    sin1: N<'b, One>,
) -> N<'b, One> {
    b.mul(n1, sin1) / n2
}

/// Refraction's own law, as a part of another lens's form: the sine of the angle from the
/// normal past a boundary from index `n1` to `n2`, of a ray at the sine `sin1` (Snell's law,
/// the quickest way's), marked there as this lens.
pub fn bent_sine<'b, T: Unit>(
    b: &'b Build<T>,
    n1: N<'b, One>,
    n2: N<'b, One>,
    sin1: N<'b, One>,
) -> N<'b, One> {
    b.entry("refraction", || {
        let s = across(b, n1, n2, sin1);
        b.mark(s, "bent by Snell's law", 0., Some("refraction"));
        s
    })
}

/// [`bent_sine`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    bent_sine(&b, b.number(1.), b.number(1.5), b.number(0.5));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("refraction");

/// Refraction's own law (the refractive index), as a law called: light's speed in a medium of
/// index `n`, c/n, c the wave of fields' own 1/√(μ₀ε₀).
pub fn speed_in(n: f64) -> Q<MetrePerSecond> {
    LAW.gives(light_speed_of(PERMEABILITY, PERMITTIVITY) / n)
}

/// Refraction's own law, as a law called: the sine past the boundary from index `n1` to
/// `n2` of a ray at `sin1`, none when it cannot pass (reflected whole).
pub fn snell_sine(n1: f64, n2: f64, sin1: f64) -> Option<f64> {
    let s = n1 * sin1 / n2;
    LAW.gives((s.abs() <= 1.).then_some(s))
}

/// A direction `d` bent across a boundary with unit normal `n` (pointing into the second
/// medium), from index `n1` to `n2`: its part along the boundary keeps its way, its sine from
/// the normal by Snell's law ([`snell_sine`]); none when it is reflected whole.
pub fn bend(d: [f64; 2], n: [f64; 2], n1: f64, n2: f64) -> Option<[f64; 2]> {
    let cos_i = (d[0] * n[0] + d[1] * n[1]).clamp(-1., 1.);
    let along = [d[0] - cos_i * n[0], d[1] - cos_i * n[1]];
    let sin_i = along[0].hypot(along[1]);
    let sin_t = snell_sine(n1, n2, sin_i)?;
    let cos_t = (1. - sin_t * sin_t).max(0.).sqrt();
    let way = if sin_i > 1e-15 {
        [along[0] / sin_i, along[1] / sin_i]
    } else {
        [0., 0.]
    };
    Some([cos_t * n[0] + sin_t * way[0], cos_t * n[1] + sin_t * way[1]])
}

pub const FERMAT: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("snell"),
    params: FERMAT_PARAMS,
    switches: &[crate::Switch::term(
        "the search for the least time",
        &["n₁ sin θ₁", "travel time"],
    )],
    offer: Some(offered),
    poke: Some("Start from a bad path"),
    ..crate::phys::spine::lens_of("refraction", "4D", |_| Box::new(Fermat::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phys::bend;
    use crate::phys::norm;
    #[test]
    fn the_quickest_path_obeys_snell() {
        let mut f = Fermat::new();
        f.set(&[1., 1.5, 0.45]);
        f.advance(crate::dt!(20.));
        let (s1, s2) = f.sines();
        assert!((1. * s1 - 1.5 * s2).abs() < 1e-3, "{s1} {s2}");
        let mut same = Fermat::new();
        same.set(&[1.3, 1.3, 0.45]);
        same.advance(crate::dt!(20.));
        let (a, b) = same.sines();
        assert!((a - b).abs() < 1e-3);
    }

    #[test]
    fn bending_keeps_snell_and_agrees_with_the_quickest_way() {
        let d = norm([1., -0.6]);
        let out = bend(d, [0., -1.], 1., 1.5).unwrap_or([0., 0.]);
        // n₁ sin θ₁ = n₂ sin θ₂, the sines along the boundary.
        assert!((d[0] - 1.5 * out[0]).abs() < 1e-12);
        // The refraction lens, run to its quickest path at the same indices, finds the same.
        let mut f = Fermat::new();
        f.set(&[1., 1.5, 0.45]);
        f.advance(crate::dt!(40.));
        let (s1, s2) = f.sines();
        assert!((s1 - 1.5 * s2).abs() < 1e-3, "{s1} {s2}");
        assert!(bend(norm([1., -0.1]), [0., -1.], 1.5, 1.).is_none());
    }
}
