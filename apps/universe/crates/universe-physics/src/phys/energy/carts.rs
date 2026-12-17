use crate::Switch;
use crate::algebra::Algebra;
use crate::kit;
use crate::kit::Graph;
use crate::math::algebra::{real_roots_of, solve_pair};
use crate::math::{Arrows, arrows};
use crate::math::{Method, Stepper};
use crate::phys::draw_spring;
use crate::phys::energy::{kinetic_of, momentum_left_of};
use crate::phys::kinematics::measure::{arrow, seconds, state, taped};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

/// Two carts on a track with a spring bumper between them.
#[derive(Clone)]
struct Carts {
    /// Places and speeds: x₁, v₁, x₂, v₂.
    pub s: Stepper,
    pub momenta: Algebra,
    pub m1: Q<Kilogram>,
    pub m2: Q<Kilogram>,
    pub u1: Q<MetrePerSecond>,
    pub u2: Q<MetrePerSecond>,
    pub elastic: bool,
    /// The momenta added head to tail; without it the momentum of both is the first's alone.
    pub added: bool,
    pub touched: bool,
    pub after: bool,
    speeds: Vec<[f64; 3]>,
    /// How long they have run on after they parted.
    pub rest: Q<Second>,
}

const LEFT: Slider<Kilogram> =
    Slider::new(0, Range::new("left cart's mass", 0.5, 4., 2.).sym("m_1"));
const RIGHT: Slider<Kilogram> =
    Slider::new(1, Range::new("right cart's mass", 0.5, 4., 1.).sym("m_2"));
const LEFT_SPEED: Slider<MetrePerSecond> =
    Slider::new(2, Range::new("left cart's speed", 0.5, 3., 2.).sym("v_1,i"));
const RIGHT_SPEED: Slider<MetrePerSecond> = Slider::new(
    3,
    Range::new("right cart's speed", -2., 1., 0.).sym("v_2,i"),
);

pub const CART_PARAMS: &[Param] = &[LEFT.param, RIGHT.param, LEFT_SPEED.param, RIGHT_SPEED.param];
/// A cart's length, m, and the bumper's stiffness, N/m.
pub const CART: f64 = 0.4;
pub const BUMPER: f64 = 600.;
/// A cart's length and the bumper's stiffness, as quantities; how long they run on after.
const LENGTH: Q<Metre> = Q::new(CART);
const STIFFNESS: Q<NewtonPerMetre> = Q::new(BUMPER);
const RUN_ON: Q<Second> = Q::new(1.);
const TRACK: f64 = 6.;

impl Carts {
    pub fn new() -> Self {
        let mut c = Self {
            s: Stepper::new(vec![0.; 4], crate::step!(0.0005), Method::Symplectic),
            momenta: arrows(crate::units::measure::<crate::units::KilogramMetrePerSecond>()),
            m1: LEFT.start(),
            m2: RIGHT.start(),
            u1: LEFT_SPEED.start(),
            u2: RIGHT_SPEED.start(),
            elastic: true,
            added: true,
            touched: false,
            after: false,
            speeds: Vec::new(),
            rest: Q::new(0.),
        };
        c.again();
        c
    }
    pub fn again(&mut self) {
        self.s
            .restart(vec![1.2, self.u1.value(), 3.4, self.u2.value()]);
        self.s.what = (
            "left cart at",
            crate::units::measure::<crate::units::Metre>(),
        );
        (self.touched, self.after, self.rest) = (false, false, Q::new(0.));
        self.speeds.clear();
        self.show();
    }
    pub fn state(&self) -> [f64; 4] {
        match self.s.y.as_slice() {
            [a, b, c, d] => [*a, *b, *c, *d],
            _ => [0.; 4],
        }
    }
    /// How far the bumper is squeezed.
    pub fn squeeze(&self) -> f64 {
        let [x1, _, x2, _] = self.state();
        (CART - (x2 - x1)).max(0.)
    }
    /// The law: the speeds after. With the bumper's spring, the textbook's elastic
    /// collision; without it the carts go on together.
    pub fn law(&self) -> [Q<MetrePerSecond>; 2] {
        let (m1, m2, u1, u2) = (self.m1, self.m2, self.u1, self.u2);
        let both = m1 + m2;
        [
            (((m1 - m2) * u1 + m2 * u2 * 2.) / both).to(),
            (((m2 - m1) * u2 + m1 * u1 * 2.) / both).to(),
        ]
    }
    /// The carts' speeds now.
    pub fn speeds(&self) -> [Q<MetrePerSecond>; 2] {
        [state(&self.s, 1), state(&self.s, 3)]
    }
    /// The momentum of both: the held vector sum's head to tail, or with the adding taken
    /// away the first cart's alone.
    pub fn momentum(&self) -> Q<KilogramMetrePerSecond> {
        let first = self.momenta.vectors().first().copied().unwrap_or([0.; 2]);
        let sum = if self.added {
            self.momenta.sum()
        } else {
            first
        };
        arrow::<KilogramMetrePerSecond>(sum).get(0)
    }
    /// The momentum of both at the start.
    pub fn momentum_before(&self) -> Q<KilogramMetrePerSecond> {
        (self.m1 * self.u1 + self.m2 * self.u2).to()
    }
    /// The energy of the carts' motion (kinetic energy's own law) and of the squeezed bumper.
    pub fn energy(&self) -> Q<Joule> {
        let [v1, v2] = self.speeds();
        let (x1, x2) = (state::<Metre>(&self.s, 0), state::<Metre>(&self.s, 2));
        let squeeze = (LENGTH - (x2 - x1)).max(Q::new(0.));
        kinetic_of(self.m1, v1)
            + kinetic_of(self.m2, v2)
            + (STIFFNESS * squeeze * squeeze).to::<Joule>() * 0.5
    }
    /// The speeds after a springy meeting, found three ways: the right cart's momentum, what
    /// conservation leaves it of both's when the left has its own (momentum conserved's own
    /// law); the two speeds from momentum kept and the speed of meeting turned back (the
    /// linear system's); the right cart's, the energy's quadratic's root other than its first
    /// speed (the quadratic's).
    fn after_by_laws(&self) -> Vec<Observable> {
        let (m1, m2, u1, u2) = (
            self.m1.value(),
            self.m2.value(),
            self.u1.value(),
            self.u2.value(),
        );
        let [l1, l2] = self.law();
        let (mps, unit): (Q<MetrePerSecond>, Q<KilogramMetrePerSecond>) = (Q::new(1.), Q::new(1.));
        let p = m1 * u1 + m2 * u2;
        let mut out = Vec::new();
        let left_after = (self.m1 * l1).to::<KilogramMetrePerSecond>();
        let right = momentum_left_of(QV::new([p]), &[QV::of([left_after])]).values()[0];
        out.push(
            Row::new(
                "right cart's momentum after, what the left's leaves",
                unit * right,
            )
            .against((self.m2 * l2).to())
            .row(),
        );
        if let Some([v1, v2]) = solve_pair([[m1, m2], [-1., 1.]], [p, u1 - u2]) {
            out.push(
                Row::new("left cart after, both equations solved", mps * v1)
                    .against(l1)
                    .row(),
            );
            out.push(
                Row::new("right cart after, both equations solved", mps * v2)
                    .against(l2)
                    .row(),
            );
        }
        // m₁v₁ = p − m₂v₂ into the energy: (m₂² /m₁ + m₂)v₂² − 2pm₂/m₁·v₂ + p²/m₁ − 2E = 0.
        let e = m1 * u1 * u1 + m2 * u2 * u2;
        let (a, b, c) = (m2 * m2 / m1 + m2, -2. * p * m2 / m1, p * p / m1 - e);
        if let Some(roots) = real_roots_of(a, b, c) {
            let other = if (roots[0] - u2).abs() > (roots[1] - u2).abs() {
                roots[0]
            } else {
                roots[1]
            };
            out.push(
                Row::new("right cart after, the energy's other root", mps * other)
                    .against(l2)
                    .row(),
            );
        }
        out
    }
    /// The energy of the carts' motion at the start.
    pub fn energy_before(&self) -> Q<Joule> {
        (self.m1 * self.u1 * self.u1 + self.m2 * self.u2 * self.u2).to::<Joule>() * 0.5
    }
    pub fn show(&mut self) {
        let [v1, v2] = self.speeds();
        let p =
            |m: Q<Kilogram>, v: Q<MetrePerSecond>| (m * v).to::<KilogramMetrePerSecond>().value();
        let p0 = self.momentum_before().value();
        self.momenta.show(
            vec![[p(self.m1, v1), 0.], [p(self.m2, v2), 0.]],
            Some([p0, 0.]),
        );
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        let (m1, m2, sticky) = (self.m1.value(), self.m2.value(), !self.elastic);
        for h in crate::ticks(dt, crate::step!(0.004)) {
            self.s.advance(h, &|_, y, d| {
                if let ([x1, v1, x2, v2], [dx1, dv1, dx2, dv2]) = (y, d) {
                    let f = BUMPER * (CART - (x2 - x1)).max(0.);
                    *dx1 = *v1;
                    *dx2 = *v2;
                    *dv1 = -f / m1;
                    *dv2 = f / m2;
                }
            });
            if self.squeeze() > 0. && !self.touched {
                self.touched = true;
                if sticky {
                    // No spring to give the motion back: they go on as one.
                    let [x1, v1, _, v2] = self.state();
                    let v = (m1 * v1 + m2 * v2) / (m1 + m2);
                    self.s.y = vec![x1, v, x1 + CART, v];
                    self.after = true;
                }
            }
            if self.touched && self.squeeze() == 0. {
                self.after = true;
            }
        }
        let [_, v1, _, v2] = self.state();
        // A step of no time keeps nothing more.
        if self.speeds.last().is_none_or(|p| p[0] != self.s.t) {
            self.speeds.push([self.s.t, v1, v2]);
        }
        self.show();
    }
    /// Where the bumper's tip is, m along the track: free in front of the first glider, or
    /// pressed against the second (squeezed as far as the model squeezes it, never past
    /// the coil's last centimetre). Coupled, the stiff link reaches the second's body.
    pub fn bumper_tip(&self) -> f64 {
        let [x1, _, x2, _] = self.state();
        let b = (CART - CARTS_BUMPER) / 2.;
        (x1 + b + CARTS_BUMPER).min(x2 - b).max(x1 + b + 0.01)
    }
}

impl Model for Carts {
    fn set(&mut self, values: &[f64]) {
        let v = (
            LEFT.read(values),
            RIGHT.read(values),
            LEFT_SPEED.read(values),
            RIGHT_SPEED.read(values),
        );
        if v != (self.m1, self.m2, self.u1, self.u2) {
            (self.m1, self.m2, self.u1, self.u2) = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.elastic {
            self.elastic = on;
            self.again();
        }
        if index == 1 && on != self.added {
            self.added = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
        let [x1, _, x2, _] = self.state();
        if x2 > TRACK + 0.5 || x1 < -0.5 || x2 < -0.5 || x1 > TRACK + 0.5 || self.s.t > 6. {
            self.rest = self.rest + seconds(dt.s());
            if self.rest > RUN_ON {
                self.again();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let [v1, v2] = self.speeds();
        let [l1, l2] = self.law();
        let (a, b) = if self.after {
            (
                Row::new("left cart, after", v1).against(l1).row(),
                Row::new("right cart, after", v2).against(l2).row(),
            )
        } else {
            (
                Row::new("left cart", v1).row(),
                Row::new("right cart", v2).row(),
            )
        };
        vec![
            a,
            b,
            Row::new("momentum of both", self.momentum())
                .against(self.momentum_before())
                .row(),
            Row::new("energy, motion and bumper", self.energy())
                .against(self.energy_before())
                .row(),
        ]
        .into_iter()
        .chain(self.after_by_laws())
        .collect()
    }
    fn draw(&self, stage: &mut Stage) {
        // An air track to its scale (a rule every metre); each cart as long as it is, carrying
        // a block for every half kilogram of its mass, where the model has it; over each, its
        // momentum as an arrow (m v, as the model has it) and its speed; the spring bumper
        // squeezed as the carts are near.
        let k = 1.4 / TRACK as f32;
        let y = 0.62f32;
        let at = |x: f64| 0.1 + x as f32 * k;
        kit::block(stage, [0.08, y], [1.52, y + 0.03], ink::WALL, 0.);
        for i in 0..70 {
            let x = 0.1 + 1.4 * (i as f32 + 0.5) / 70.;
            stage.disc([x, y + 0.008], 0.002, kit::shade(ink::DIM, 0.3), 1., 0.);
        }
        crate::phys::metre_ticks(stage, 0..=TRACK as usize, at, y + 0.03);
        let [x1, v1, x2, v2] = self.state();
        let half = CART as f32 * k / 2.;
        let (m1, m2) = (self.m1.value(), self.m2.value());
        for (x, v, m, c) in [(x1, v1, m1, ink::COOL), (x2, v2, m2, ink::WARM)] {
            let cx = at(x);
            kit::block(stage, [cx - half, y - 0.08], [cx + half, y - 0.004], c, 0.);
            let blocks = (m * 2.).round() as usize;
            for j in 0..blocks {
                let (col, row) = (j % 2, j / 2);
                let x0 = cx - half * 0.8 + col as f32 * half * 0.82;
                let y0 = y - 0.08 - (row as f32 + 1.) * 0.024;
                kit::block(
                    stage,
                    [x0, y0],
                    [x0 + half * 0.76, y0 + 0.022],
                    ink::MUTED,
                    0.,
                );
            }
            let top = y - 0.08 - (blocks.div_ceil(2) as f32) * 0.024 - 0.04;
            let p = m * v;
            kit::push(stage, [cx, top], [0.03 * p as f32, 0.], c);
            stage.tag(
                [cx, top - 0.035],
                format!("{v} m/s", v = crate::short(v)),
                c,
                Anchor::Middle,
            );
            stage.tag(
                [cx, y + 0.11],
                format!("{m} kg", m = crate::short(m)),
                c,
                Anchor::Middle,
            );
        }
        if x2 - x1 < CART * 1.6 {
            draw_spring(
                stage,
                [at(x1) + half, y - 0.027],
                [at(x2) - half, y - 0.027],
                4,
                0.012,
            );
        }
        kit::note(
            stage,
            if self.elastic {
                "a spring bumper between the carts; arrows: momentum"
            } else {
                "no bumper: they couple; arrows: momentum"
            },
        );
    }
    fn plot(&self) -> Plot {
        let [l1, l2] = self.law();
        let line = |i: usize| {
            let pairs: Vec<[f64; 2]> = self
                .speeds
                .iter()
                .map(|p| [p[0], if i == 1 { p[1] } else { p[2] }])
                .collect();
            taped::<MetrePerSecond>(&pairs)
        };
        let all = [self.u1, self.u2, l1, l2].map(Q::value);
        Graph::<Second, MetrePerSecond>::new(
            Axis::new("time", 0., 4.),
            Axis::around("speed", all.into_iter().chain([0.])),
        )
        .measured("left cart", Trace::Line, line(1), ink::COOL)
        .measured("right cart", Trace::Line, line(2), ink::WARM)
        .level("left cart after, by the law", l1)
        .level("right cart after, by the law", l2)
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s), ("vector-sum", &self.momenta)]
    }
    crate::inside!(s, momenta);
    /// The two carts in three dimensions: gliders on an air track at the model's places,
    /// each body plus the bumper as long as a cart, a brass block on each for every half
    /// kilogram; over each its momentum m v, and over the centre of mass the momentum of
    /// both, as the model has them.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let k = CARTS_SCALE;
        let sx = |x: f64| (x - TRACK / 2.) * k;
        let [x1, v1, x2, v2] = self.state();
        let mut s = Solid::new(
            "carts",
            View {
                at: [sx(3.3) as f32, 0.1, 0.],
                distance: 2.1,
                yaw: 0.22,
                pitch: 0.42,
            },
        );
        let (m1, m2) = (self.m1.value(), self.m2.value());
        let (p1, p2) = (m1 * v1, m2 * v2);
        let cm = (m1 * x1 + m2 * x2) / (m1 + m2);
        let a = CARTS_MOMENTUM;
        let half = (CART - CARTS_BUMPER) / 2. * k;
        s.put(0, (TRACK / 2. * k) as f32);
        s.put(1, k as f32);
        s.put(2, sx(x1) as f32);
        s.put(3, sx(x2) as f32);
        s.put(4, half as f32);
        s.put(5, sx(self.bumper_tip()) as f32);
        s.put(6, if self.elastic { 1. } else { 0. });
        s.put(7, (m1 * 2.).round() as f32);
        s.put(8, (m2 * 2.).round() as f32);
        s.put(9, (p1 * a) as f32);
        s.put(10, (p2 * a) as f32);
        s.put(11, sx(cm) as f32);
        s.put(12, ((p1 + p2) * a) as f32);
        for m in 0..=TRACK as usize {
            s.label(
                [sx(m as f64) as f32, -0.06, 0.06],
                format!("{m} m"),
                ink::DIM,
            );
        }
        for (x, v, m, c) in [(x1, v1, m1, ink::COOL), (x2, v2, m2, ink::WARM)] {
            s.label(
                [sx(x) as f32, 0.4, 0.],
                format!(
                    "{v} m/s, {} kg·m/s",
                    crate::short(m * v),
                    v = crate::short(v)
                ),
                c,
            );
            s.label(
                [sx(x) as f32, 0.05, 0.1],
                format!("{m} kg", m = crate::short(m)),
                c,
            );
        }
        s.label(
            [sx(cm) as f32, 0.57, 0.],
            format!("both: {} kg·m/s", crate::short(p1 + p2)),
            ink::GOLD,
        );
        kit::note(
            &mut s.flat,
            if self.elastic {
                "an air track, a spring bumper on the left glider; arrows: momentum"
            } else {
                "an air track, the gliders coupled; arrows: momentum"
            },
        );
        // Where each part is at work: the small step on the first glider, the vector sum at
        // the momenta added, over the centre of mass.
        s.spots = vec![
            Some([sx(x1) as f32, 0.2, 0.]),
            Some([sx(cm) as f32, 0.5, 0.]),
        ];
        Some(s)
    }
}

/// The air track's scene: scene units a metre along the track, scene units a kg·m/s of
/// momentum, and the bumper's free length, m (on the first glider's nose; each glider's
/// body is the rest of its length, so the bumper's tip meets the second just when the
/// model's carts touch).
pub const CARTS_SCALE: f64 = 0.6;
pub const CARTS_MOMENTUM: f64 = 0.06;
pub const CARTS_BUMPER: f64 = 0.14;

pub const CARTS: Lens = Lens {
    scale: Some(0),
    formula: Some("elastic-collision"),
    params: CART_PARAMS,
    switches: &[
        Switch::term(
            "the spring bumper",
            &[
                "left cart, after",
                "right cart, after",
                "energy, motion and bumper",
            ],
        ),
        Switch::part(
            "the momenta added head to tail",
            "vector-sum",
            &["momentum of both"],
        ),
    ],
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("carts", "4A", |_| Box::new(Carts::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_air_track_holds_the_models_places_and_momenta() {
        let mut c = Carts::new();
        let (m1, m2) = (c.m1.value(), c.m2.value());
        for i in 0..240 {
            c.step(crate::dt!(1. / 120.));
            let s = c.solid().unwrap();
            let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
            let [x1, v1, x2, v2] = c.state();
            let sx = |x: f64| (x - TRACK / 2.) * CARTS_SCALE;
            assert!((d(2) - sx(x1)).abs() < 1e-5 && (d(3) - sx(x2)).abs() < 1e-5);
            assert!((d(9) - m1 * v1 * CARTS_MOMENTUM).abs() < 1e-5);
            assert!((d(10) - m2 * v2 * CARTS_MOMENTUM).abs() < 1e-5);
            assert!((d(12) - c.momentum().value() * CARTS_MOMENTUM).abs() < 1e-5);
            let cm = (m1 * x1 + m2 * x2) / (m1 + m2);
            assert!((d(11) - sx(cm)).abs() < 1e-5, "step {i}");
            // The bumper is free until the carts touch, then as short as the model squeezes it.
            let base = x1 + (CART - CARTS_BUMPER) / 2.;
            let free = CARTS_BUMPER - c.squeeze();
            assert!((c.bumper_tip() - base - free).abs() < 1e-9);
        }
        assert!(c.after);
    }
    #[test]
    fn carts_leave_as_the_elastic_law_says_and_coupled_they_lose_energy_not_momentum() {
        // The closed forms, worked here for 2 kg at 2 m/s meeting 1 kg at rest:
        // v₁ = (m₁ − m₂)u₁/(m₁ + m₂) = 2/3 m/s, v₂ = 2m₁u₁/(m₁ + m₂) = 8/3 m/s.
        let mut c = Carts::new();
        let (p0, e0) = (c.momentum().value(), c.energy().value());
        assert!((p0 - 4.).abs() < 1e-12 && (e0 - 4.).abs() < 1e-12);
        c.advance(crate::dt!(3.));
        assert!(c.after);
        let [_, v1, _, v2] = c.state();
        assert!(
            (v1 - 2. / 3.).abs() < 0.01 && (v2 - 8. / 3.).abs() < 0.01,
            "{v1} {v2}"
        );
        assert!((c.momentum().value() - p0).abs() < 1e-6);
        assert!((c.energy().value() / e0 - 1.).abs() < 0.01);
        // Equal masses swap speeds.
        let mut same = Carts::new();
        same.set(&[1., 1., 2., 0.]);
        same.advance(crate::dt!(3.));
        let [_, v1, _, v2] = same.state();
        assert!(v1.abs() < 0.01 && (v2 - 2.).abs() < 0.01);
        // Without the bumper they couple: momentum kept, a third of the energy gone.
        let mut sticky = Carts::new();
        sticky.switch(0, false);
        sticky.advance(crate::dt!(3.));
        let [_, v1, _, v2] = sticky.state();
        assert!((v1 - 4. / 3.).abs() < 1e-9 && (v2 - v1).abs() < 1e-9);
        assert!((sticky.momentum().value() - p0).abs() < 1e-9);
        assert!((sticky.energy().value() / e0 - 2. / 3.).abs() < 0.01);
    }
}
