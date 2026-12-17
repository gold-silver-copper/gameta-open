use crate::Switch;
use crate::algebra::Algebra;
use crate::kit::{self, Graph};
use crate::math::algebra::solve_pair;
use crate::math::{Method, Stepper};
use crate::phys::dynamics::held_across;
use crate::phys::kinematics::measure::{clock, state};
use crate::phys::rotation::inertia;
use crate::phys::rotation::torque::{push_at, torque_at, turning};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

/// The gravity the masses hang in.
const GRAVITY: Q<MetrePerSecondSquared> = crate::phys::constants::STANDARD_GRAVITY;

/// The sliders, each in its unit.
const LEFT_MASS: Slider<Kilogram> = Slider::new(0, Range::new("left mass", 1., 10., 4.).sym("m_1"));
const LEFT_ARM: Slider<Metre> = Slider::new(
    1,
    Range::new("left mass from the pivot", 0.2, 1.8, 1.5).sym("r_1"),
);
const RIGHT_MASS: Slider<Kilogram> =
    Slider::new(2, Range::new("right mass", 1., 10., 6.).sym("m_2"));
const RIGHT_ARM: Slider<Metre> = Slider::new(
    3,
    Range::new("right mass from the pivot", 0.2, 1.8, 1.2).sym("r_2"),
);

/// A beam on a pivot with a mass on each side.
#[derive(Clone)]
struct Seesaw {
    /// The tilt (right side down), rad, and how fast it turns.
    pub s: Stepper,
    pub m1: Q<Kilogram>,
    pub d1: Q<Metre>,
    pub m2: Q<Kilogram>,
    pub d2: Q<Metre>,
    pub left: bool,
    /// The turning each mass gives about the pivot, as torque makes it: left, right.
    pub torques: [Algebra; 2],
    /// Whether the turnings turn the beam.
    pub turning: bool,
    /// The turning's acceleration measured over the first moments from level.
    pub measured: Option<Q<RadianPerSecondSquared>>,
}

pub const SEESAW_PARAMS: &[Param] = &[
    LEFT_MASS.param,
    LEFT_ARM.param,
    RIGHT_MASS.param,
    RIGHT_ARM.param,
];
/// The beam's own resistance to turning, and how far it can tilt, rad.
pub const BEAM: Q<KilogramSquareMetre> = Q::new(5.);
pub const TILT: f64 = 0.3;
/// The ground on the stage, and the pivot over it: as high as the plank's end (2 m out, 0.33
/// of the stage a metre, 0.012 thick) comes down at the tilt's stop.
const FLOOR: f32 = 0.72;
fn pivot() -> [f32; 2] {
    [0.8, FLOOR - 0.012 - 2. * 0.33 * (TILT as f32).sin()]
}

impl Seesaw {
    pub fn new() -> Self {
        let mut s = Self {
            s: Stepper::new(vec![0., 0.], crate::step!(0.001), Method::Symplectic),
            m1: LEFT_MASS.start(),
            d1: LEFT_ARM.start(),
            m2: RIGHT_MASS.start(),
            d2: RIGHT_ARM.start(),
            left: true,
            torques: [0, 1].map(|_| torque_at(Q::new(0.), Q::new(1.), Q::new(90.))),
            turning: true,
            measured: None,
        };
        s.push_now();
        s.s.what = ("tilt", crate::units::measure::<crate::units::Radian>());
        s
    }
    pub fn m1(&self) -> Q<Kilogram> {
        if self.left { self.m1 } else { Q::new(0.) }
    }
    /// Each mass's weight pushing on the beam at the tilt now: the left one at 90° past the
    /// arm, the right one at 90° short of it (the beam tilted right side down).
    pub fn push_now(&mut self) {
        let tilt: Q<Degree> = state::<Radian>(&self.s, 0).to();
        let quarter: Q<Degree> = Q::new(90.);
        let (w1, w2) = ((self.m1() * GRAVITY).to(), (self.m2 * GRAVITY).to());
        let [left, right] = &mut self.torques;
        push_at(left, w1, self.d1, quarter + tilt);
        push_at(right, w2, self.d2, quarter - tilt);
    }
    /// The turning of each side about the pivot, from the torques held: left, right.
    pub fn turnings(&self) -> [Q<NewtonMetre>; 2] {
        self.torques.each_ref().map(turning)
    }
    /// The resistance to turning: each mass's m·r² (the moment of inertia's own law) and the
    /// beam's.
    pub fn inertia(&self) -> Q<KilogramSquareMetre> {
        inertia(1., self.m1(), self.d1) + inertia(1., self.m2, self.d2) + BEAM
    }
    /// The pivot's push and where the right mass would balance the left, the two equations
    /// N = (m₁ + m₂)·g and m₂·g·d = m₁·g·r₁ solved together (the linear system's own law).
    fn balance(&self) -> Option<(Q<Newton>, Q<Metre>)> {
        let g = GRAVITY.value();
        let (m1, m2) = (self.m1().value(), self.m2.value());
        let [n, d] = solve_pair(
            [[1., 0.], [0., m2 * g]],
            [(m1 + m2) * g, m1 * g * self.d1.value()],
        )?;
        let (newton, metre): (Q<Newton>, Q<Metre>) = (Q::new(1.), Q::new(1.));
        Some((newton * n, metre * d))
    }
    /// The law: from level, the turning left over divided by the resistance to turning, for
    /// the masses set (it does not read the switch: with the left mass taken off, the beam
    /// turns faster than it says).
    pub fn law(&self) -> Q<RadianPerSecondSquared> {
        let net = self.m2 * GRAVITY * self.d2 - self.m1 * GRAVITY * self.d1;
        let i: Q<KilogramSquareMetre> =
            (self.m1 * self.d1 * self.d1 + self.m2 * self.d2 * self.d2).to();
        (net / (i + BEAM)).to()
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        for h in crate::ticks(dt, crate::step!(0.01)) {
            self.advance_by(h);
        }
    }
    /// A short step at the turnings held now.
    fn advance_by(&mut self, dt: crate::Dt) {
        self.push_now();
        let [l, r] = self.turnings();
        let net = if self.turning { (r - l).value() } else { 0. };
        let i = self.inertia().value();
        let before = self.s.t;
        self.s.advance(dt, &|_, y, d| {
            if let ([_, w], [da, dw]) = (y, d) {
                *da = *w;
                *dw = net / i - 0.6 * w;
            }
        });
        if let [a, w] = self.s.y.as_mut_slice()
            && a.abs() >= TILT
        {
            *a = a.clamp(-TILT, TILT);
            *w = 0.;
        }
        if self.measured.is_none() && before < 0.02 && self.s.t >= 0.02 {
            let w: Q<RadianPerSecond> = state(&self.s, 1);
            self.measured = Some((w / clock(&self.s)).to());
        }
    }
    pub fn again(&mut self) {
        self.s.restart(vec![0., 0.]);
        self.measured = None;
        self.push_now();
    }
}

impl Model for Seesaw {
    fn set(&mut self, values: &[f64]) {
        let v = (
            LEFT_MASS.read(values),
            LEFT_ARM.read(values),
            RIGHT_MASS.read(values),
            RIGHT_ARM.read(values),
        );
        if v != (self.m1, self.d1, self.m2, self.d2) {
            (self.m1, self.d1, self.m2, self.d2) = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.left {
            self.left = on;
            self.again();
        }
        if index == 1 && on != self.turning {
            self.turning = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let [l, r] = self.turnings();
        let tilt: Q<Radian> = state(&self.s, 0);
        let mut out = vec![
            Row::new("tilt, right side down", tilt.to::<Degree>()).row(),
            Row::new("left side's turning", l).row(),
            Row::new("right side's turning", r).row(),
            Row::new(
                "right mass balances at",
                (self.m1() * self.d1 / self.m2).to::<Metre>(),
            )
            .row(),
        ];
        // What the pivot holds up: the two weights pressed into it (the free-body diagram's own
        // law), against them worked apart.
        let (w1, w2): (Q<Newton>, Q<Newton>) =
            ((self.m1() * GRAVITY).to(), (self.m2 * GRAVITY).to());
        out.push(
            Row::new(
                "the pivot holds up",
                held_across(
                    &[QV::of([Q::new(0.), -w1]), QV::of([Q::new(0.), -w2])],
                    [0., 1.],
                ),
            )
            .against(w1 + w2)
            .row(),
        );
        if let Some((n, d)) = self.balance() {
            out.push(
                Row::new("both equations solved: the pivot's push", n)
                    .against(w1 + w2)
                    .row(),
            );
            out.push(
                Row::new("both equations solved: where the right mass balances", d)
                    .against((self.m1() * self.d1 / self.m2).to())
                    .row(),
            );
        }
        if let Some(a) = self.measured {
            out.insert(
                1,
                Row::new("turning speeds up by, from level", a)
                    .against(self.law())
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A plank on a pivot, tilted as the model has it, a mark every half metre along it;
        // each mass as a block standing on the plank where it sits (tilted with it), its
        // weight drawn straight down as long as it is heavy, and the turning it gives
        // (m g d) under it.
        let k = 0.33f32;
        let pivot = pivot();
        let a = self.s.first() as f32;
        let end = |d: f32| [pivot[0] + d * k * a.cos(), pivot[1] + d * k * a.sin()];
        // Up from the plank's face, on the stage (Y down).
        let up = [a.sin(), -a.cos()];
        let off = |p: [f32; 2], s: f32| [p[0] + up[0] * s, p[1] + up[1] * s];
        // The pivot stands as high as the plank's end comes down at its stop.
        let tall = FLOOR - pivot[1];
        for j in 0..40 {
            let f = j as f32 / 40.;
            let w = 0.06 * (1. - f);
            stage.line(
                [pivot[0] - w, FLOOR - tall * f],
                [pivot[0] + w, FLOOR - tall * f],
                0.005,
                kit::shade(ink::WALL, 0.1 - 0.1 * f),
                1.,
                0.,
            );
        }
        kit::support(stage, [0.1, FLOOR], [1.5, FLOOR], 1.);
        stage.line(
            end(-2.),
            end(2.),
            0.012,
            kit::shade(ink::GOLD, 0.55),
            1.,
            0.,
        );
        stage.line(
            end(-2.),
            end(2.),
            0.008,
            kit::shade(ink::GOLD, 0.35),
            1.,
            0.,
        );
        for j in -4..=4 {
            let p = end(j as f32 * 0.5);
            stage.line(
                [p[0], p[1] - 0.008],
                [p[0], p[1] + 0.008],
                kit::pen::HAIR,
                ink::INK,
                0.6,
                0.,
            );
        }
        stage.disc(pivot, 0.008, ink::MUTED, 1., 0.);
        let [left, right] = self.turnings();
        let weights = [
            (
                -(self.d1.value() as f32),
                self.m1().value(),
                ink::COOL,
                left,
            ),
            (self.d2.value() as f32, self.m2.value(), ink::WARM, right),
        ];
        for (d, m, c, turn) in weights {
            let turn = turn.value();
            if m <= 0. {
                continue;
            }
            let p = end(d);
            let h = 0.03 + 0.012 * m as f32;
            // The block as strokes along the plank, stacked up from its face: a square of
            // side 2h turned with the plank, lit on its top and shaded at its foot.
            let along = [a.cos() * h, a.sin() * h];
            let rows = 32;
            let half = 1.2 * h / rows as f32;
            let inset = [a.cos() * half, a.sin() * half];
            for j in 0..rows {
                let f = (j as f32 + 0.5) / rows as f32;
                let q = off(p, 0.012 + 2. * h * f);
                stage.line(
                    [q[0] - along[0] + inset[0], q[1] - along[1] + inset[1]],
                    [q[0] + along[0] - inset[0], q[1] + along[1] - inset[1]],
                    half,
                    kit::shade(c, 0.45 * (1. - f)),
                    1.,
                    0.,
                );
            }
            let top = off(p, 0.012 + 2. * h);
            stage.line(
                [top[0] - along[0], top[1] - along[1]],
                [top[0] + along[0], top[1] + along[1]],
                kit::pen::HAIR,
                kit::light(c, 0.35),
                0.9,
                0.,
            );
            let mid = off(p, 0.012 + h);
            kit::push(stage, mid, [0., 0.02 * m as f32], ink::HOT);
            stage.tag(
                [p[0], top[1] - h * a.sin().abs() - 0.04],
                format!("{m} kg at {} m", crate::short(d.abs()), m = crate::short(m)),
                c,
                Anchor::Middle,
            );
            stage.tag(
                [p[0], 0.84],
                format!("turns {turn} N m", turn = crate::short(turn)),
                c,
                Anchor::Middle,
            );
        }
        kit::note(stage, "drag the right mass along the beam");
    }
    fn plot(&self) -> Plot {
        let [l, r] = self.turnings();
        let (m2, left) = (self.m2, l);
        let left_over =
            move |d: Q<Metre>| -> Q<NewtonMetre> { (m2 * GRAVITY * d).to::<NewtonMetre>() - left };
        let now: Q<NewtonMetre> = match self.measured {
            Some(a) => (a * self.inertia()).to(),
            None => r - l,
        };
        let ends = [left_over(Q::new(0.)), left_over(Q::new(2.)), Q::new(0.)];
        Graph::<Metre, NewtonMetre>::new(
            Axis::new("right mass from the pivot", 0., 2.),
            Axis::around("turning left over", ends.iter().map(|q| q.value())),
        )
        .law_named("right side's less left side's", left_over)
        .level("balance", Q::new(0.))
        .measured("measured", Trace::Dots, [(self.d2, now)], ink::WARM)
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        (at[0] > 0.82 && (0.3..0.8).contains(&at[1])).then(|| (3, f64::from((at[0] - 0.8) / 0.33)))
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        let [left, right] = &self.torques;
        vec![("small-step", &self.s), ("torque", left), ("torque", right)]
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        match at {
            0 => Some(&mut self.s),
            i => self.torques.get_mut(i - 1).map(|t| t as &mut dyn Model),
        }
    }
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        // The step and the torques are pushed by the seesaw every step: switches only.
        (at <= self.torques.len()).then_some(crate::Hand::Switch)
    }
}

pub const SEESAW: Lens = Lens {
    scale: Some(0),
    params: SEESAW_PARAMS,
    switches: &[
        Switch::term("the left mass", &["turning speeds up by, from level"]),
        Switch::part(
            "the turnings",
            "torque",
            &["turning speeds up by, from level"],
        ),
    ],
    poke: Some("Level it"),
    ..crate::phys::spine::lens_of("seesaw", "4A", |_| Box::new(Seesaw::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_turnings_and_the_jet_drawn_are_the_models() {
        let shows = |m: &dyn Model, text: String| {
            let mut stage = Stage::default();
            m.draw(&mut stage);
            stage.tags.iter().any(|t| t.text == text)
        };
        let mut s = Seesaw::new();
        let mut d = crate::phys::Draining::new();
        for _ in 0..10 {
            s.step(crate::dt!(0.1));
            d.step(crate::dt!(0.1));
        }
        for t in s.turnings() {
            assert!(shows(&s, format!("turns {} N m", crate::short(t.value()))));
        }
        assert!(shows(
            &d,
            format!("jet {} m/s", crate::short(d.jet().value()))
        ));
    }
    #[test]
    fn each_block_stands_on_the_plank_at_the_models_tilt() {
        let mut s = Seesaw::new();
        s.set(&[4., 1.5, 6., 1.6]);
        s.advance(crate::dt!(3.));
        let a = s.s.first() as f32;
        assert!((a - TILT as f32).abs() < 1e-6);
        let mut stage = Stage::default();
        s.draw(&mut stage);
        let h = 0.03 + 0.012 * s.m2.value() as f32;
        let [px, py] = pivot();
        let foot = [
            px + 1.6 * 0.33 * a.cos() + a.sin() * 0.012,
            py + 1.6 * 0.33 * a.sin() - a.cos() * 0.012,
        ];
        // At the stop the plank's end rests on the ground.
        assert!((py + 2. * 0.33 * a.sin() + 0.012 - FLOOR).abs() < 1e-6);
        let strokes = stage
            .sprites
            .iter()
            .filter(|p| {
                let d = [p.b[0] - p.a[0], p.b[1] - p.a[1]];
                let mid = [
                    (p.a[0] + p.b[0]) / 2. - foot[0],
                    (p.a[1] + p.b[1]) / 2. - foot[1],
                ];
                let along = mid[0] * a.cos() + mid[1] * a.sin();
                ((d[0] * d[0] + d[1] * d[1]).sqrt() - 2. * h * (1. - 1.2 / 32.)).abs() < 1e-4
                    && (d[1].atan2(d[0]) - a).abs() < 1e-4
                    && along.abs() < 1e-4
            })
            .count();
        assert!(strokes >= 32, "{strokes}");
    }
    #[test]
    fn a_seesaw_is_level_when_mass_times_distance_match_and_turns_as_the_turning_left_over() {
        let mut s = Seesaw::new();
        s.set(&[4., 1.5, 6., 1.]);
        s.advance(crate::dt!(2.));
        assert!(s.s.first().abs() < 1e-9);
        let mut out = Seesaw::new();
        out.set(&[4., 1.5, 6., 1.6]);
        out.advance(crate::dt!(0.05));
        let a = out.measured.map_or(f64::NAN, Q::value);
        // The closed form: (m₂ g d₂ − m₁ g d₁) / (m₁d₁² + m₂d₂² + I_beam).
        let g = crate::phys::constants::STANDARD_GRAVITY.value();
        let law = (6. * g * 1.6 - 4. * g * 1.5) / (4. * 1.5 * 1.5 + 6. * 1.6 * 1.6 + 5.);
        assert!((a / law - 1.).abs() < 0.03, "{a} {law}");
        out.advance(crate::dt!(3.));
        assert!((out.s.first() - TILT).abs() < 1e-9);
        // Without the left mass the turning outruns the law.
        let mut off = Seesaw::new();
        off.switch(0, false);
        off.advance(crate::dt!(0.05));
        let row = off
            .observables()
            .into_iter()
            .find(|o| o.name() == "turning speeds up by, from level");
        assert!(row.and_then(|o| o.off()).is_some_and(|x| x > 0.5));
        // Set as it starts (6 kg at 1.2 m against 4 kg at 1.5 m) it tips right; without the
        // turnings the torques give, it stays level.
        let mut still = Seesaw::new();
        still.switch(1, false);
        still.advance(crate::dt!(0.05));
        assert!(still.s.first().abs() < 1e-12 && still.law().value() > 0.1);
    }
}
