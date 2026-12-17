use crate::Switch;
use crate::algebra::Algebra;
use crate::kit;
use crate::kit::Graph;
use crate::math::algebra::solve_pair;
use crate::math::number::square_root_of;
use crate::math::{Arrows, arrows};
use crate::math::{Method, Stepper};
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::dynamics::held_across;
use crate::phys::kinematics::measure::{arrow, clock, seconds, state, taped};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

/// Gravity.
const G: Q<MetrePerSecondSquared> = STANDARD_GRAVITY;

/// Two weights joined by a string over a pulley.
#[derive(Clone)]
struct Atwood {
    /// How far the first weight has come down and how fast, and how far the second has
    /// risen and how fast (m, m/s): the string between them stretches a little.
    pub s: Stepper,
    /// The forces on the first weight, head to tail: its weight and the string's pull.
    pub forces: Algebra,
    pub first: Q<Kilogram>,
    pub second: Q<Kilogram>,
    pub joined: bool,
    /// The forces added head to tail; without it the first weight feels its weight alone
    /// (the first force, not their sum).
    pub added: bool,
    /// How long it has stood at the end of its run.
    pub rest: Q<Second>,
}

const FIRST: Slider<Kilogram> = Slider::new(0, Range::new("first weight", 0.5, 5., 3.).sym("m_1"));
const SECOND: Slider<Kilogram> =
    Slider::new(1, Range::new("second weight", 0.5, 5., 2.).sym("m_2"));

pub const ATWOOD_PARAMS: &[Param] = &[FIRST.param, SECOND.param];
pub const DROP: f64 = 1.5;
/// The string's stiffness, and the step the weights are moved on by.
const STRING: Q<NewtonPerMetre> = Q::new(20_000.);
const STEP: f64 = 2e-4;
/// How long after the letting go the string has settled.
const SETTLED: Q<Second> = Q::new(0.1);
/// How long it stands at the end of its run before it starts again.
const AT_REST: Q<Second> = Q::new(1.2);

impl Atwood {
    pub fn new() -> Self {
        let mut a = Self {
            s: Stepper::new(vec![0.; 4], crate::step!(STEP), Method::Euler),
            forces: arrows(crate::units::measure::<crate::units::Newton>()),
            first: FIRST.start(),
            second: SECOND.start(),
            joined: true,
            added: true,
            rest: Q::new(0.),
        };
        a.s.what = (
            "first weight has come down",
            crate::units::measure::<crate::units::Metre>(),
        );
        a.show();
        a
    }
    /// The law: the first weight's acceleration downward, g (m₁ − m₂)/(m₁ + m₂).
    pub fn law(&self) -> Q<MetrePerSecondSquared> {
        G * ((self.first - self.second) / (self.first + self.second))
            .to::<Pure>()
            .value()
    }
    /// The law's pull of the string: 2 m₁ m₂ g/(m₁ + m₂).
    pub fn law_pull(&self) -> Q<Newton> {
        (self.first * self.second * G / (self.first + self.second)).to::<Newton>() * 2.
    }
    /// The string's pull: a stiff string stretched as far as the weights have moved apart
    /// (from the stretch it had holding the second weight still), damped; none slack or cut.
    pub fn pull(&self) -> Q<Newton> {
        let s = &self.s;
        let stretch: Q<Metre> = state::<Metre>(s, 0) - state::<Metre>(s, 2) + self.held();
        let apart: Q<MetrePerSecond> = state::<MetrePerSecond>(s, 1) - state(s, 3);
        let pull: Q<Newton> = (STRING * stretch).to::<Newton>() + (self.damper() * apart).to();
        if self.joined {
            pull.max(Q::new(0.))
        } else {
            Q::new(0.)
        }
    }
    /// The stretch of the string holding the second weight still: what holds its weight up
    /// (the free-body diagram's own law), over k.
    fn held(&self) -> Q<Metre> {
        let weight: Q<Newton> = (self.second * G).to();
        (held_across(&[QV::of([Q::new(0.), -weight])], [0., 1.]) / STRING).to()
    }
    /// The string's damping: seven tenths of what stops its stretch swinging, √(k·m), the
    /// root by the roots' own law.
    fn damper(&self) -> Q<KilogramPerSecond> {
        let both: Q<Kilogram> = (self.first * self.second / (self.first + self.second)).to();
        let unit: Q<KilogramPerSecond> = Q::new(1.);
        unit * (square_root_of((STRING * both).value()) * 1.4)
    }
    /// The two weights' equations, m₁a = m₁g − T and m₂a = T − m₂g, solved together (the
    /// linear system's own law): the acceleration and the string's pull.
    fn solved(&self) -> Option<(Q<MetrePerSecondSquared>, Q<Newton>)> {
        let (m1, m2, g) = (self.first.value(), self.second.value(), G.value());
        let [a, t] = solve_pair([[m1, 1.], [m2, -1.]], [m1 * g, -m2 * g])?;
        let (accel, newton): (Q<MetrePerSecondSquared>, Q<Newton>) = (Q::new(1.), Q::new(1.));
        Some((accel * a, newton * t))
    }
    /// The first weight's weight.
    pub fn weight(&self) -> Q<Newton> {
        (self.first * G).to()
    }
    /// The first weight's speed, downward.
    pub fn speed(&self) -> Q<MetrePerSecond> {
        state(&self.s, 1)
    }
    /// What the first weight's own forces leave over, upward: their sum head to tail, or with
    /// the adding taken away its weight alone (a stop's push at the end, added last, is not
    /// one of them).
    pub fn left_over(&self) -> Q<Newton> {
        let forces: Vec<QV<Newton, 2>> = self.forces.vectors().into_iter().map(arrow).collect();
        let up = |i: usize| forces.get(i).map_or(Q::new(0.), |f| f.get(1));
        if self.added {
            // The held sum, head to tail, less the stop's push when there is one.
            arrow::<Newton>(self.forces.sum()).get(1) - up(2)
        } else {
            up(0)
        }
    }
    pub fn show(&mut self) {
        let net = (self.first * self.law()).to::<Newton>().value();
        let mut all = vec![[0., -self.weight().value()], [0., self.pull().value()]];
        if self.s.first().abs() >= DROP {
            // At the end of its run a stop takes up what was left over.
            let left = all.iter().fold(0., |s, v| s + v[1]);
            all.push([0., -left]);
            self.forces.show(all, Some([0., 0.]));
        } else {
            self.forces.show(all, Some([0., -net]));
        }
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        let mut left = crate::bounded(dt, crate::step!(STEP));
        while left.s() > 1e-12 && self.s.first().abs() < DROP {
            let h = left.at_most(STEP);
            left -= h;
            self.show();
            // The first weight from the forces left over on it, over its mass, downward; the
            // second from the string's pull less its weight, upward.
            let one = -(self.left_over() / self.first)
                .to::<MetrePerSecondSquared>()
                .value();
            let two = ((self.pull() - (self.second * G).to()) / self.second)
                .to::<MetrePerSecondSquared>()
                .value();
            self.s.advance(h, &|_, y, d| {
                if let ([_, v1, _, v2], [ds1, dv1, ds2, dv2]) = (y, d) {
                    *ds1 = *v1;
                    *dv1 = one;
                    *ds2 = *v2;
                    *dv2 = two;
                }
            });
        }
        let law = 0.5 * self.law().value() * self.s.t * self.s.t;
        self.s.exact(law);
        self.show();
    }
    pub fn again(&mut self) {
        self.s.restart(vec![0.; 4]);
        self.rest = Q::new(0.);
        self.show();
    }
    /// Scene units a newton for the forces on the first weight: its weight 0.9 long.
    pub fn force_scale(&self) -> f64 {
        0.9 / self.weight().value()
    }
}

impl Model for Atwood {
    fn set(&mut self, values: &[f64]) {
        let v = (FIRST.read(values), SECOND.read(values));
        if v != (self.first, self.second) {
            (self.first, self.second) = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.joined {
            self.joined = on;
            self.again();
        }
        if index == 1 && on != self.added {
            self.added = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if self.s.first().abs() < DROP && self.s.t < 12. {
            self.advance(dt);
        } else {
            self.rest = self.rest + seconds(dt.s());
            if self.rest > AT_REST {
                self.again();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        // The string's pull is its stretch's: let go, it settles at the law's within a tenth
        // of a second; scored from then on.
        let t = clock(&self.s);
        let (left, pull) = (
            Row::new("left over on the first weight", -self.left_over()),
            Row::new("the string pulls with", self.pull()),
        );
        let (left, pull) = if t > SETTLED {
            (
                left.against((self.first * self.law()).to()),
                pull.against(self.law_pull()),
            )
        } else {
            (left, pull)
        };
        let mut out = vec![
            Row::new("first weight's speed, downward", self.speed())
                .against((self.law() * t).to())
                .row(),
            left.row(),
            pull.row(),
            Row::new("time", t).row(),
            Row::new(
                "the string's stretch holding the second weight",
                self.held(),
            )
            .against((self.second * G / STRING).to())
            .row(),
            Row::new("the string's damping", self.damper())
                .against(
                    (STRING * (self.first * self.second / (self.first + self.second)))
                        .sqrt()
                        .to::<KilogramPerSecond>()
                        * 1.4,
                )
                .row(),
        ];
        if let Some((a, tension)) = self.solved() {
            out.push(
                Row::new("both equations solved: the acceleration", a)
                    .against(self.law())
                    .row(),
            );
            out.push(
                Row::new("both equations solved: the string's pull", tension)
                    .against(self.law_pull())
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A pulley hung from the ceiling, its wheel turned as far as the string has run over
        // it (spokes show the turn); the two weights on the string where the model has them,
        // each as big as its mass; on the first, its weight (red) and the string's pull
        // (gold) to one scale, with their values.
        let c = [0.8f32, 0.2f32];
        let r = 0.08f32;
        kit::support(stage, [0.62, 0.04], [0.98, 0.04], -1.);
        stage.line([0.8, 0.04], c, 0.004, ink::MUTED, 1., 0.);
        let down = self.s.first() as f32 * 0.2;
        let turn = if self.joined { down / r } else { 0. };
        stage.disc(c, r, kit::shade(ink::MUTED, 0.55), 1., 0.);
        stage.ring(c, r, 0.006, ink::MUTED, 1., 0.);
        for k in 0..6 {
            let a = turn + k as f32 * std::f32::consts::PI / 3.;
            stage.line(
                c,
                [c[0] + r * 0.9 * a.cos(), c[1] + r * 0.9 * a.sin()],
                0.002,
                ink::MUTED,
                0.9,
                0.,
            );
        }
        stage.disc(c, 0.012, ink::GOLD, 1., 0.);
        let (ya, yb) = (0.55 + down, 0.55 - if self.joined { down } else { 0. });
        let size = |m: f64| 0.04 + 0.012 * m as f32;
        if self.joined {
            stage.path(
                &(0..=16)
                    .map(|i| {
                        let a = std::f32::consts::PI * i as f32 / 16.;
                        [c[0] - r * a.cos(), c[1] - r * a.sin()]
                    })
                    .collect::<Vec<_>>(),
                0.002,
                kit::light(ink::MUTED, 0.3),
                1.,
                0.,
            );
        }
        for (x, y, m, col) in [
            (0.72f32, ya, self.first.value(), ink::COOL),
            (0.88, yb, self.second.value(), ink::WARM),
        ] {
            let h = size(m);
            if self.joined {
                stage.line(
                    [x, c[1]],
                    [x, y - h],
                    0.002,
                    kit::light(ink::MUTED, 0.3),
                    1.,
                    0.,
                );
            }
            kit::block(stage, [x - h, y - h], [x + h, y + h], col, 0.);
            stage.tag(
                [x + if x < 0.8 { -0.12 } else { 0.12 }, y + 0.012],
                format!("{m} kg", m = crate::short(m)),
                col,
                if x < 0.8 { Anchor::End } else { Anchor::Start },
            );
        }
        // The forces on the first weight.
        let w = self.weight().value();
        let k = 0.2 / w as f32;
        let from = [0.72f32, ya];
        kit::push(
            stage,
            [from[0] - 0.015, from[1]],
            [0., w as f32 * k],
            ink::HOT,
        );
        stage.tag(
            [from[0] - 0.03, from[1] + w as f32 * k],
            format!("{w} N", w = crate::short(w)),
            ink::HOT,
            Anchor::End,
        );
        let pull = self.pull().value();
        if pull > 0. {
            kit::push(
                stage,
                [from[0] + 0.015, from[1]],
                [0., -pull as f32 * k],
                ink::GOLD,
            );
            stage.tag(
                [from[0] + 0.03, from[1] - pull as f32 * k],
                format!("{pull} N", pull = crate::short(pull)),
                ink::GOLD,
                Anchor::Start,
            );
        }
        kit::note(
            stage,
            "on the first weight: its weight (red), the string (gold)",
        );
    }
    fn plot(&self) -> Plot {
        let a = self.law().value();
        let end = if a.abs() > 1e-6 {
            (2. * DROP / a.abs()).sqrt()
        } else {
            4.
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
        let law = self.law();
        Graph::<Second, MetrePerSecond>::new(
            Axis::new("time", 0., end),
            Axis::around(
                "first weight's speed, downward",
                [0., a * end, 0.5, -0.5].into_iter(),
            ),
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
        vec![
            Some([0.72, (0.55 + self.s.first() as f32 * 0.2).clamp(0.1, 0.95)]),
            Some([0.47, 0.5]),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s), ("vector-sum", &self.forces)]
    }
    crate::inside!(s, forces);
    /// The machine in three dimensions: the wheel turned as far as the string has run over
    /// it, each weight at the model's height as big as its mass (side as the cube root), and on
    /// the first every force the model adds, to one scale. With the string taken away the model
    /// follows the first weight alone: the string and the second weight are not drawn.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let k = PULLEY_SCALE;
        let mut s = Solid::new(
            "pulley",
            View {
                at: [0., -0.25, 0.],
                distance: 7.0,
                yaw: 0.3,
                pitch: 0.1,
            },
        );
        let down = self.s.first() * k;
        let side = |m: Q<Kilogram>| 0.12 * m.value().cbrt();
        let (h1, h2) = (PULLEY_START - down, PULLEY_START + down);
        s.put(0, PULLEY_WHEEL as f32);
        s.put(1, 1.6);
        s.put(2, (down / PULLEY_WHEEL) as f32);
        s.put(3, h1 as f32);
        s.put(4, side(self.first) as f32);
        s.put(5, h2 as f32);
        s.put(
            6,
            if self.joined {
                side(self.second) as f32
            } else {
                0.
            },
        );
        let f = self.force_scale();
        // The forces the model adds on the first weight, all upright: its weight, the
        // string's pull if added, and at the end of the run a stop's push.
        let ups: Vec<f64> = self.forces.vectors().iter().take(3).map(|v| v[1]).collect();
        s.put(7, ups.len() as f32);
        for (i, up) in ups.iter().enumerate() {
            s.put(8 + i, (up * f) as f32);
        }
        let x = -(PULLEY_WHEEL + 0.03);
        let s1 = side(self.first);
        s.label(
            [(x + s1) as f32, (h1 - s1) as f32, 0.],
            format!("{} kg", crate::short(self.first.value())),
            ink::INK,
        );
        if self.joined {
            let s2 = side(self.second);
            s.label(
                [(-x + s2 + 0.1) as f32, (h2 + s2) as f32, 0.],
                format!("{} kg", crate::short(self.second.value())),
                ink::INK,
            );
        }
        let inks = [ink::HOT, ink::COOL, ink::MUTED];
        let front = s1 + 0.08;
        for (i, (up, c)) in ups.iter().zip(inks).enumerate() {
            let at = x + 0.09 * i as f64 - 0.09;
            s.label(
                [at as f32, (h1 + up * f) as f32, front as f32],
                format!("{} N", crate::short(up.abs())),
                c,
            );
        }
        kit::note(
            &mut s.flat,
            format!(
                "the first weight down {} m at {} m/s; its weight red, the string's pull blue",
                crate::short(self.s.first()),
                crate::short(state::<MetrePerSecond>(&self.s, 1).value())
            ),
        );
        // The links meet the string above the first weight (how far it has come down) and
        // the foot of its weight (the forces added).
        let foot = h1 + ups.first().copied().unwrap_or(0.) * f;
        s.spots = vec![
            Some([x as f32, (h1 + s1 + 0.35) as f32, 0.]),
            Some([(x - 0.09) as f32, foot as f32, front as f32]),
        ];
        Some(s)
    }
}

/// The pulley scene: scene units a metre, the wheel's drawn radius, where both weights start.
pub const PULLEY_SCALE: f64 = 0.8;
pub const PULLEY_WHEEL: f64 = 0.3;
pub const PULLEY_START: f64 = -0.72;

pub const ATWOOD: Lens = Lens {
    scale: Some(0),
    params: ATWOOD_PARAMS,
    switches: &[
        Switch::term("the string", &["first weight's speed, downward"]),
        Switch::part(
            "the forces added head to tail",
            "vector-sum",
            &["first weight's speed, downward"],
        ),
    ],
    poke: Some("Let go again"),
    ..crate::phys::spine::lens_of("pulley", "4A", |_| Box::new(Atwood::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pulley_scene_holds_the_weights_and_forces_the_model_has() {
        let mut p = Atwood::new();
        for _ in 0..30 {
            p.step(crate::dt!(1. / 60.));
        }
        let s = p.solid().unwrap();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        let down = p.s.first() * PULLEY_SCALE;
        assert!((d(3) - (PULLEY_START - down)).abs() < 1e-5);
        assert!((d(5) - (PULLEY_START + down)).abs() < 1e-5);
        let f = p.force_scale();
        assert!((d(7) - 2.).abs() < 1e-6);
        let (w, pull) = (p.weight().value(), p.pull().value());
        assert!((d(8) + w * f).abs() < 1e-5 && (d(9) - pull * f).abs() < 1e-5);
        // Taken to the end of its run, a stop's push is the third force and all three sum to nought.
        while p.s.first() < DROP {
            p.advance(crate::dt!(0.01));
        }
        let s = p.solid().unwrap();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        assert!((d(7) - 3.).abs() < 1e-6 && (d(8) + d(9) + d(10)).abs() < 1e-4);
    }
    #[test]
    fn the_forces_and_dials_drawn_are_the_models() {
        let shows = |m: &dyn Model, text: String| {
            let mut stage = Stage::default();
            m.draw(&mut stage);
            stage.tags.iter().any(|t| t.text == text)
        };
        let mut p = Atwood::new();
        for _ in 0..12 {
            p.step(crate::dt!(0.1));
        }
        assert!(shows(&p, format!("{} N", crate::short(p.pull().value()))));
        assert!(shows(&p, format!("{} N", crate::short(p.weight().value()))));
    }
    #[test]
    fn two_weights_move_at_g_times_their_difference_over_their_sum() {
        let mut a = Atwood::new();
        a.advance(crate::dt!(1.));
        // The closed forms, worked here: a = g (m₁ − m₂)/(m₁ + m₂), T = 2 m₁ m₂ g/(m₁ + m₂).
        let g = 9.806_65;
        let (v, law) = (a.speed().value(), a.law().value());
        assert!(
            (law - g / 5.).abs() < 1e-12 && (v / law - 1.).abs() < 0.01,
            "{v}"
        );
        // The string's pull, from its stretch, has settled at the law's.
        assert!(
            (a.pull().value() - 2. * 3. * 2. * g / 5.).abs() < 1e-6,
            "{:?}",
            a.pull()
        );
        let mut cut = Atwood::new();
        cut.switch(0, false);
        cut.advance(crate::dt!(0.5));
        assert!((cut.speed().value() / (g * 0.5) - 1.).abs() < 0.01);
        // Without the forces added, the first weight feels its weight alone: it falls at g,
        // and the speed's row misses the law.
        let mut alone = Atwood::new();
        alone.switch(1, false);
        alone.advance(crate::dt!(0.5));
        assert!((alone.speed().value() / (g * 0.5) - 1.).abs() < 0.01);
    }
}
