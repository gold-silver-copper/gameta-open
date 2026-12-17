use crate::Switch;
use crate::algebra::Algebra;
use crate::kit;
use crate::kit::Graph;
use crate::math::linear::components;
use crate::math::trigonometry::{cos, sin};
use crate::math::{Arrows, arrows};
use crate::math::{Method, Stepper};
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::dynamics::{held_across, rubbing_of};
use crate::phys::kinematics::measure::{arrow, clock, seconds, state, taped};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

/// Gravity.
const G: Q<MetrePerSecondSquared> = STANDARD_GRAVITY;

/// A block on a ramp: its weight, the ramp's push and the rubbing added head to tail.
#[derive(Clone)]
struct Ramp {
    /// How far down the ramp, m, and how fast.
    pub s: Stepper,
    pub forces: Algebra,
    pub angle: Q<Degree>,
    pub mu: Q<Pure>,
    pub mass: Q<Kilogram>,
    pub friction: bool,
    /// The forces added head to tail; without it the block feels its weight alone (the
    /// first force, not their sum), along the ramp.
    pub added: bool,
    /// How long it has stood at the foot, or held.
    pub rest: Q<Second>,
}

const SLOPE: Slider<Degree> = Slider::new(0, Range::new("slope", 5., 60., 30.));
const MU: Slider<Pure> = Slider::new(1, Range::new("rubbing (μ)", 0., 1., 0.3).sym("μ_k"));
const MASS: Slider<Kilogram> = Slider::new(2, Range::new("mass", 0.5, 5., 1.));

pub const RAMP_PARAMS: &[Param] = &[SLOPE.param, MU.param, MASS.param];
pub const RAMP_LENGTH: f64 = 3.;
/// How long it stands at the foot, or held, before it starts again.
const AT_REST: Q<Second> = Q::new(1.2);

impl Ramp {
    pub fn new() -> Self {
        let mut r = Self {
            s: Stepper::new(vec![0., 0.], crate::step!(0.002), Method::Euler),
            forces: arrows(crate::units::measure::<crate::units::Newton>()),
            angle: SLOPE.start(),
            mu: MU.start(),
            mass: MASS.start(),
            friction: true,
            added: true,
            rest: Q::new(0.),
        };
        r.s.what = (
            "down the ramp",
            crate::units::measure::<crate::units::Metre>(),
        );
        r.show();
        r
    }
    pub fn mu(&self) -> Q<Pure> {
        if self.friction { self.mu } else { Q::new(0.) }
    }
    /// The block's weight.
    pub fn weight(&self) -> Q<Newton> {
        (self.mass * G).to()
    }
    /// The slope, in radians.
    fn slope(&self) -> f64 {
        self.angle.to::<Radian>().value()
    }
    /// Out of the ramp, square to it (the vector's own law).
    pub fn out(&self) -> [f64; 2] {
        components(1., std::f64::consts::FRAC_PI_2 - self.slope())
    }
    /// The ramp's push on the block: what holds the weight across it (the free-body
    /// diagram's own law).
    pub fn normal(&self) -> Q<Newton> {
        held_across(&[QV::of([Q::new(0.), -self.weight()])], self.out())
    }
    /// The rubbing force: μ N while it slides (friction's own law), only what holds it when it
    /// does not (the weight's pull along, by the sine's).
    pub fn rubbing(&self) -> Q<Newton> {
        let pull = self.weight() * sin(self.slope());
        rubbing_of(self.mu().value(), self.normal()).min(pull)
    }
    /// The law: the acceleration down the ramp, g (sin θ − μ cos θ) at the slider's μ,
    /// nothing if held. It does not read the switch: with the rubbing gone the block
    /// runs ahead of it.
    pub fn law(&self) -> Q<MetrePerSecondSquared> {
        Self::along(self.angle, self.mu)
    }
    /// The acceleration the block has, with the rubbing it has (the sine's and the cosine's
    /// own laws).
    pub fn accel(&self) -> Q<MetrePerSecondSquared> {
        let a = self.slope();
        (G * (sin(a) - self.mu().value() * cos(a))).max(Q::new(0.))
    }
    /// The acceleration down a ramp at `angle` rubbing at `mu`, worked apart.
    pub fn along(angle: Q<Degree>, mu: Q<Pure>) -> Q<MetrePerSecondSquared> {
        (G * (angle.sin() - mu.value() * angle.cos())).max(Q::new(0.))
    }
    pub fn speed(&self) -> Q<MetrePerSecond> {
        state(&self.s, 1)
    }
    /// Down the ramp: the way along it the block can go (the vector's own law).
    pub fn down(&self) -> [f64; 2] {
        components(1., -self.slope())
    }
    /// What the block's forces leave over along the ramp.
    pub fn net_along(&self) -> Q<Newton> {
        self.left_over().dot(QV::<Pure, 2>::new(self.down())).to()
    }
    /// What the block's forces leave over: their sum head to tail, or with the adding taken
    /// away its weight alone (the stop's push at the foot, added last, not among them).
    pub fn left_over(&self) -> QV<Newton, 2> {
        let forces: Vec<QV<Newton, 2>> = self.forces.vectors().into_iter().map(arrow).collect();
        let at = |i: usize| forces.get(i).copied().unwrap_or(QV::zero());
        if self.added {
            // The held sum, head to tail, less the stop's push when there is one.
            arrow::<Newton>(self.forces.sum()) - at(3)
        } else {
            at(0)
        }
    }
    pub fn show(&mut self) {
        // Down the ramp is to the right and down; the ramp's push is square to it.
        let (down, out) = (self.down(), self.out());
        let (n, f, w) = (
            self.normal().value(),
            self.rubbing().value(),
            self.weight().value(),
        );
        let net = (self.mass * self.accel()).to::<Newton>().value();
        let mut all = vec![
            [0., -w],
            [n * out[0], n * out[1]],
            [-f * down[0], -f * down[1]],
        ];
        if self.s.first() >= RAMP_LENGTH {
            // At the foot a stop pushes back with all that was left over (the held sum's own
            // sum of the three): nothing is.
            self.forces.show(all.clone(), None);
            let [x, y] = self.forces.sum();
            all.push([-x, -y]);
            self.forces.show(all, Some([0., 0.]));
        } else {
            self.forces.show(all, Some([net * down[0], net * down[1]]));
        }
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        // From the forces left over: their part along the ramp (the ramp holds the block to
        // it), over the mass.
        let acc = (self.net_along().max(Q::new(0.)) / self.mass)
            .to::<MetrePerSecondSquared>()
            .value();
        self.s.advance(dt, &|_, y, d| {
            if let ([_, v], [ds, dv]) = (y, d) {
                *ds = *v;
                *dv = acc;
            }
        });
        let law = 0.5 * self.accel().value() * self.s.t * self.s.t;
        self.s.exact(law);
        if self.s.first() >= RAMP_LENGTH {
            self.show();
        }
    }
    pub fn again(&mut self) {
        self.s.restart(vec![0., 0.]);
        self.rest = Q::new(0.);
        self.show();
    }
    pub fn place(&self) -> [f32; 2] {
        let a = self.angle.to::<Radian>().value();
        let k = 1.1 / RAMP_LENGTH;
        let d = self.s.first().min(RAMP_LENGTH) * k;
        let top = [0.25, 0.86 - 1.1 * a.sin()];
        [
            (top[0] + d * a.cos() + 0.05 * a.sin()) as f32,
            (top[1] + d * a.sin() - 0.05 * a.cos()) as f32,
        ]
    }
    /// Scene units a newton for the forces: the weight 1.1 long.
    pub fn force_scale(&self) -> f64 {
        1.1 / self.weight().value()
    }
}

impl Model for Ramp {
    fn set(&mut self, values: &[f64]) {
        let v = (SLOPE.read(values), MU.read(values), MASS.read(values));
        if v != (self.angle, self.mu, self.mass) {
            (self.angle, self.mu, self.mass) = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.friction {
            self.friction = on;
            self.again();
        }
        if index == 1 && on != self.added {
            self.added = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        if self.s.first() < RAMP_LENGTH {
            self.advance(dt.at_most(0.1));
        }
        if self.s.first() >= RAMP_LENGTH || (self.accel().value() == 0. && self.s.t > 3.) {
            self.rest = self.rest + seconds(dt.s());
            if self.rest > AT_REST {
                self.again();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        // The clock stops at the foot, so the speed is still a t. What the forces leave over
        // and the rubbing are the forces the model is given (the ramp's push W cos θ, the
        // rubbing μ N): shown, not scored, as they are the law's own terms.
        let t = clock(&self.s);
        vec![
            Row::new("speed", self.speed())
                .against((self.law() * t).to())
                .row(),
            Row::new("left over along the ramp", self.net_along()).row(),
            Row::new("rubbing", self.rubbing()).row(),
            Row::new("the ramp's push", self.normal())
                .against(self.weight() * self.angle.cos())
                .row(),
            // The weight's parts by the sine's and the cosine's own laws, against them worked
            // apart.
            Row::new(
                "the weight's pull down the ramp, W sin θ",
                self.weight() * sin(self.slope()),
            )
            .against(self.weight() * self.angle.sin())
            .row(),
            Row::new(
                "the weight into the ramp, W cos θ",
                self.weight() * cos(self.slope()),
            )
            .against(self.weight() * self.angle.cos())
            .row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let a = self.angle.to::<Radian>().value();
        let top = [0.25f32, (0.86 - 1.1 * a.sin()) as f32];
        let foot = [(0.25 + 1.1 * a.cos()) as f32, 0.86f32];
        // The wedge, filled, standing on the floor.
        let n = 120;
        for i in 0..n {
            let f0 = i as f32 / n as f32;
            let f1 = (i + 1) as f32 / n as f32;
            let x0 = top[0] + (foot[0] - top[0]) * f0;
            let x1 = top[0] + (foot[0] - top[0]) * f1;
            let y = top[1] + (foot[1] - top[1]) * f0;
            stage.rect(
                [x0, y],
                [x1 + 0.001, 0.86],
                0.,
                kit::shade(ink::WALL, 0.05),
                0.9,
                0.,
            );
        }
        stage.line(top, foot, 0.004, kit::light(ink::WALL, 0.4), 1., 0.);
        kit::support(stage, [0.1, 0.86], [1.5, 0.86], 1.);
        stage.tag(
            [foot[0] - 0.12, 0.83],
            format!("{}°", crate::short(self.angle.value())),
            ink::MUTED,
            Anchor::End,
        );
        let c = self.place();
        let (ca, sa) = (a.cos() as f32, a.sin() as f32);
        // The block: a square turned with the ramp.
        let corner = |u: f32, v: f32| [c[0] + u * ca + v * sa, c[1] + u * sa - v * ca];
        let q = [
            corner(-0.05, -0.045),
            corner(0.05, -0.045),
            corner(0.05, 0.045),
            corner(-0.05, 0.045),
            corner(-0.05, -0.045),
        ];
        // A solid block: strokes along the ramp filling its square, lit toward the top.
        for j in 0..23 {
            let v = -0.044 + 0.004 * j as f32;
            let c = kit::shade(ink::COOL, 0.35 - 0.3 * (j as f32 / 22.));
            stage.line(corner(-0.048, v), corner(0.048, v), 0.0025, c, 1., 0.);
        }
        stage.path(&q, 0.0015, kit::light(ink::COOL, 0.4), 0.9, 0.);
        // The three forces from its middle, to one scale.
        let k = 0.12 / self.weight().value() as f32;
        let inks = [ink::HOT, ink::COOL, ink::GOLD, ink::MUTED];
        for (v, col) in self.forces.vectors().iter().zip(inks) {
            let tip = [c[0] + v[0] as f32 * k, c[1] - v[1] as f32 * k];
            if (tip[0] - c[0]).hypot(tip[1] - c[1]) > 0.004 {
                stage.arrow(c, tip, 0.003, col, 0.95, 0.4);
                stage.tag(
                    [tip[0] + 0.01, tip[1]],
                    format!("{} N", crate::short(v[0].hypot(v[1]))),
                    col,
                    Anchor::Start,
                );
            }
        }
        stage.tag(
            [0.1, 0.08],
            "weight (red), the ramp's push (blue), rubbing (gold)",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let law = self.law();
        let a = law.value();
        let end = if a > 0. {
            (2. * RAMP_LENGTH / a).sqrt()
        } else {
            3.
        };
        let pts: Vec<[f64; 2]> = self
            .s
            .trace()
            .windows(2)
            .filter_map(|w| match w {
                [p, q] => Some([q[0], (q[1] - p[1]) / (q[0] - p[0]).max(1e-12)]),
                _ => None,
            })
            .collect();
        Graph::<Second, MetrePerSecond>::new(
            Axis::new("time", 0., end),
            Axis::new("speed", 0., (a * end).max(1.) * 1.15),
        )
        .measured(
            "steps",
            Trace::Line,
            taped::<MetrePerSecond>(&pts),
            ink::COOL,
        )
        .law(|t| (law * t).to())
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some(self.place()), None]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s), ("vector-sum", &self.forces)]
    }
    crate::inside!(s, forces);
    /// The block on its ramp in three dimensions, to one scale: the wedge at the slope set, the
    /// block where the model has it along the slope, and each force the model adds as an arrow
    /// from its middle, to one scale with its newtons.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let k = RAMP_SCALE;
        let mut s = Solid::new(
            "ramp",
            View {
                at: [-1.1, 0.75, 0.],
                distance: 5.6,
                yaw: 0.3,
                pitch: 0.22,
            },
        );
        let along = self.s.first().clamp(0., RAMP_LENGTH - RAMP_BLOCK);
        s.put(0, self.angle.to::<Radian>().value() as f32);
        s.put(1, (RAMP_LENGTH * k) as f32);
        s.put(2, (RAMP_BLOCK * k / 2.) as f32);
        s.put(3, (along * k) as f32);
        let f = self.force_scale();
        let n = self.forces.vectors().len().min(4);
        s.put(4, n as f32);
        // The block's middle in the scene, for the labels at the arrows' tips.
        let a = self.angle.to::<Radian>().value();
        let (d, nrm) = ([a.cos(), -a.sin()], [a.sin(), a.cos()]);
        let h = RAMP_BLOCK * k / 2.;
        let reach = along * k + h - RAMP_LENGTH * k;
        let mid = [d[0] * reach + nrm[0] * h, d[1] * reach + nrm[1] * h];
        let inks = [ink::HOT, ink::COOL, ink::GOLD, ink::MUTED];
        for (i, (v, col)) in self.forces.vectors().iter().zip(inks).take(n).enumerate() {
            s.put(8 + 2 * i, (v[0] * f) as f32);
            s.put(9 + 2 * i, (v[1] * f) as f32);
            if v[0].hypot(v[1]) * f > 0.05 {
                s.label(
                    [(mid[0] + v[0] * f) as f32, (mid[1] + v[1] * f) as f32, 0.4],
                    format!("{} N", crate::short(v[0].hypot(v[1]))),
                    col,
                );
            }
        }
        s.label(
            [-0.5, 0.08, 0.6],
            format!("{}°", crate::short(self.angle.value())),
            ink::MUTED,
        );
        kit::note(
            &mut s.flat,
            format!(
                "{} m down the slope, {} m/s; weight red, the ramp's push blue, rubbing gold",
                crate::short(self.s.first().min(RAMP_LENGTH)),
                crate::short(self.speed().value())
            ),
        );
        s.spots = vec![
            Some([mid[0] as f32, mid[1] as f32, 0.]),
            Some([mid[0] as f32, mid[1] as f32, 0.]),
        ];
        Some(s)
    }
}

/// The ramp scene's scale, scene units a metre; the block's side (the picture's), m.
pub const RAMP_SCALE: f64 = 1.3;
pub const RAMP_BLOCK: f64 = 0.3;

pub const RAMP: Lens = Lens {
    scale: Some(0),
    formula: Some("kinetic-friction"),
    params: RAMP_PARAMS,
    switches: &[
        Switch::term("rubbing", &["speed"]),
        Switch::part("the forces added head to tail", "vector-sum", &["speed"]),
    ],
    poke: Some("From the top"),
    ..crate::phys::spine::lens_of("ramp", "4A", |_| Box::new(Ramp::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The block moves by the held vector-sum's own sum: that sum taken away inside it (its
    /// one switch, again before every step), the block's speed leaves its law.
    #[test]
    fn the_block_moves_by_the_held_sums_own_sum() {
        let speed = |on: bool| {
            let mut r = Ramp::new();
            for _ in 0..90 {
                r.forces.switch(0, on);
                r.step(crate::dt!(1. / 60.));
            }
            r.speed().value()
        };
        let (with, without) = (speed(true), speed(false));
        assert!(
            with > 0.5 && (with - without).abs() > 0.2,
            "{with} {without}"
        );
    }
    #[test]
    fn the_ramp_scene_holds_the_block_and_the_forces_the_model_adds() {
        let mut r = Ramp::new();
        for _ in 0..40 {
            r.step(crate::dt!(1. / 60.));
        }
        let s = r.solid().unwrap();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        assert!((d(3) - r.s.first() * RAMP_SCALE).abs() < 1e-5);
        let f = r.force_scale();
        assert_eq!(d(4) as usize, r.forces.vectors().len());
        for (i, v) in r.forces.vectors().iter().enumerate() {
            assert!(
                (d(8 + 2 * i) - v[0] * f).abs() < 1e-5 && (d(9 + 2 * i) - v[1] * f).abs() < 1e-5
            );
        }
    }
    #[test]
    fn a_block_slides_at_g_sin_less_mu_cos_and_stays_on_a_gentle_ramp() {
        // The closed form, worked here: a = g (sin θ − μ cos θ).
        let g = 9.806_65;
        let speed = |r: &Ramp| r.speed().value();
        let mut r = Ramp::new();
        r.advance(crate::dt!(1.));
        let a = g * (0.5 - 0.3 * 30f64.to_radians().cos());
        assert!((speed(&r) / a - 1.).abs() < 0.01, "{}", speed(&r));
        let [x, y] = r.forces.sum();
        assert!(((x * x + y * y).sqrt() - a).abs() < 1e-9);
        assert!((r.net_along().value() - a).abs() < 1e-9);
        let mut free = Ramp::new();
        free.switch(0, false);
        free.advance(crate::dt!(1.));
        assert!((speed(&free) / (g * 0.5) - 1.).abs() < 0.01);
        // Without the forces added, the weight alone, its part along the 30° ramp: g sin 30°
        // = 4.903 m/s², so 2.452 m/s after half a second (it was g, 4.903 m/s: the size of
        // the weight laid along the ramp).
        let mut alone = Ramp::new();
        alone.switch(1, false);
        alone.advance(crate::dt!(0.5));
        assert!(
            (speed(&alone) / (g * 0.5 * 0.5) - 1.).abs() < 0.01,
            "{}",
            speed(&alone)
        );
        let mut held = Ramp::new();
        held.set(&[10., 0.3, 1.]);
        held.advance(crate::dt!(1.));
        assert!(speed(&held).abs() < 1e-9 && held.rubbing() < held.normal() * 0.3);
    }
}
