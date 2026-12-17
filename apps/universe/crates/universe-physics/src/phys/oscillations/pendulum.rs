//! A pendulum moved on in small steps of Newton's second law, θ'' = −(g/L) sin θ, beside the
//! oscillator of its small swings; its swing against the exact (elliptic) one.

use crate::algebra::{Build, Form, N};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::calculus::tangent_line;
use crate::math::number::square_root;
use crate::math::series::taylor_sum;
use crate::math::trigonometry::{cos, sin, sine};
use crate::math::{Method, Oscillator, Stepper};
use crate::phys::dynamics::weighs;
use crate::phys::kinematics::measure::state;
use crate::phys::oscillations::swing_rate;
use crate::phys::rotation::rim_speed;
use crate::units::*;
use crate::{
    Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Tape, Trace, ink,
};

/// The gravity the pendulums swing in.
const GRAVITY: Q<MetrePerSecondSquared> = crate::phys::constants::STANDARD_GRAVITY;
/// The bob's mass: a kilogram (it cancels from the swing).
const BOB: Q<Kilogram> = Q::new(1.);

/// The sliders, each in its unit.
const LENGTH: Slider<Metre> = Slider::new(0, Range::new("length", 0.2, 3., 1.).sym("L"));
const LET_GO: Slider<Degree> = Slider::new(1, Range::new("let go at", 2., 170., 20.));

/// The period of a pendulum's small swings, by the sourced law.
pub fn small_angle(length: Q<Metre>) -> Q<Second> {
    crate::phys::law::pendulum_period(length, GRAVITY)
}

/// How far the small swing's law holds: the angle, rad, up to which sin θ ≈ θ to 1% of θ:
/// sin's tangent line at 0 (the tangent line's own law, through (0, sin 0) with the slope
/// cos 0 = 1) against sin θ (the sine's own), the angle where they part by 1% of θ closed in on
/// by halving.
pub fn small_swing_reach() -> f64 {
    let parted = |th: f64| (tangent_line(0., 1., 0., th) - sin(th)).abs() - 0.01 * th;
    let (mut lo, mut hi) = (1e-3, 1.5);
    for _ in 0..48 {
        let mid = 0.5 * (lo + hi);
        if parted(mid) > 0. {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    0.5 * (lo + hi)
}

/// sin θ at `th` by its Taylor polynomial about 0 to the cubic (the Taylor polynomial's own
/// law, sin's derivatives there 0, 1, 0, −1).
fn sin_by_taylor(th: f64) -> f64 {
    taylor_sum(&[0., 1., 0., -1.], th)
}

/// The Jacobi elliptic sine sn(u | m) and the complete integral K(m), by the arithmetic-
/// geometric mean (descending Landen transformation), for 0 ≤ m < 1.
pub fn jacobi_sn(u: f64, m: f64) -> (f64, f64) {
    let m = m.clamp(0., 1. - 1e-12);
    let (mut a, mut b) = (1f64, (1. - m).sqrt());
    let mut cs = Vec::with_capacity(16);
    while cs.len() < 16 {
        let c = (a - b) / 2.;
        (a, b) = ((a + b) / 2., (a * b).sqrt());
        cs.push(c / a);
        if c.abs() < 1e-15 {
            break;
        }
    }
    let k = std::f64::consts::FRAC_PI_2 / a;
    let mut phi = 2f64.powi(cs.len() as i32) * a * u;
    for ratio in cs.iter().rev() {
        phi = (phi + (ratio * phi.sin()).clamp(-1., 1.).asin()) / 2.;
    }
    (phi.sin(), k)
}

/// The exact swing of a pendulum let go at rest from `angle`: θ(t) = 2 asin(k sn(K − ω t | k²)),
/// k = sin(angle / 2), ω = √(g / L).
pub fn exact_swing(angle: Q<Radian>, length: Q<Metre>, t: Q<Second>) -> Q<Radian> {
    let k = (angle / 2.).sin();
    let turned: Q<Radian> = ((GRAVITY / length).sqrt() * t).to();
    let (_, big_k) = jacobi_sn(0., k * k);
    let (sn, _) = jacobi_sn(big_k - turned.value(), k * k);
    // The kernel's number is in SI by construction.
    Q::from_si(2. * (k * sn).clamp(-1., 1.).asin())
}

/// How much longer a swing let go at rest from `angle` takes than a small one: 2 K(k²)/π,
/// k = sin(angle/2).
pub fn wide_swing(angle: Q<Radian>) -> f64 {
    let k = (angle / 2.).sin();
    let (_, big_k) = jacobi_sn(0., k * k);
    2. * big_k / std::f64::consts::PI
}

/// The exact period of a pendulum let go at rest from `angle`: 4 K(k²) √(L/g), k = sin(angle/2).
pub fn exact_period(angle: Q<Radian>, length: Q<Metre>) -> Q<Second> {
    small_angle(length) * wide_swing(angle)
}

/// The pendulum's own law, as a part of another lens's form: the angle's acceleration
/// α = −(g/L)·sin θ of a bob `l` from its pin at the angle `theta` where things fall at `g`,
/// marked there as this lens.
pub fn swing_pull<'b>(
    b: &'b Build<Second>,
    g: N<'b, Acceleration>,
    l: N<'b, Length>,
    theta: N<'b, One>,
) -> N<'b, PerTimeSquared> {
    b.part(
        "pendulum",
        "the pendulum's pull, −(g/L)·sin θ",
        0.,
        || -b.mul(g / l, sine(b, theta)),
    )
}

/// The pendulum's own law, as a part of another lens's form: the period of the small swings
/// of a bob `l` from its pin, T = 2π·√(L/g), marked there as this lens.
pub fn small_swing_period<'b>(
    b: &'b Build<Second>,
    l: N<'b, Length>,
    g: N<'b, Acceleration>,
) -> N<'b, Time> {
    b.part(
        "pendulum",
        "the small swings' period, 2π√(L/g)",
        0.,
        || b.mul(b.number(std::f64::consts::TAU), square_root(b, l / g)),
    )
}

/// [`swing_pull`] and [`small_swing_period`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let g = b.constant::<MetrePerSecondSquared>(GRAVITY.value(), "g");
    let l = b.constant::<Metre>(1., "L");
    swing_pull(&b, g, l, b.number(0.3));
    small_swing_period(&b, l, g);
    b.finish()
}

static LAW: Law = Law::new("pendulum");

/// The pendulum's own law, as a law called: the angle's acceleration −(g/L)·sin θ (rad/s²) of a
/// bob at the angle `theta` (rad), `g_over_l` (1/s²) the fall's pull over the length.
pub fn pendulum_pull(g_over_l: f64, theta: f64) -> f64 {
    LAW.gives(-g_over_l * sin(theta))
}

/// A bob on a rod: θ'' = -(g/L) sin θ, stepped; beside it the oscillator of its small swings.
#[derive(Clone)]
struct Pendulum {
    pub s: Stepper,
    pub small: Oscillator,
    pub length: Q<Metre>,
    pub amplitude: Q<Degree>,
    /// Times the bob passed the bottom going right.
    pub crossings: Vec<Q<Second>>,
    /// Times the small swings passed the bottom going right.
    pub small_crossings: Vec<Q<Second>>,
    /// How fast the bob turned as it last passed the bottom.
    pub bottom_spin: Option<Q<RadianPerSecond>>,
    pub trail: Tape,
}

pub const PEND_PARAMS: &[Param] = &[LENGTH.param, LET_GO.param];

/// When an angle going from `before` at `t0` to `after` at `t1` passed the bottom going right,
/// if it did (where between the two it crossed).
fn crossing(before: f64, after: f64, t0: f64, t1: f64) -> Option<Q<Second>> {
    (before < 0. && after >= 0.).then(|| Q::from_si(t0 - before / (after - before) * (t1 - t0)))
}

/// The period measured between the last two crossings.
fn last_period(crossings: &[Q<Second>]) -> Option<Q<Second>> {
    match crossings {
        [.., a, b] => Some(*b - *a),
        _ => None,
    }
}

impl Pendulum {
    pub fn new() -> Self {
        let mut p = Self {
            // Four slopes a step: the swing follows the exact one even through the bottom,
            // where the angle is small and the judge reads a share of it.
            s: Stepper::new(vec![0., 0.], crate::step!(0.002), Method::Rk4),
            small: Oscillator::new(1., 0.5, crate::step!(0.002)),
            length: LENGTH.start(),
            amplitude: LET_GO.start(),
            crossings: Vec::new(),
            small_crossings: Vec::new(),
            bottom_spin: None,
            trail: Tape::new(300),
        };
        p.again();
        p
    }
    pub fn again(&mut self) {
        let a = self.amplitude.to::<Radian>().value();
        self.s.restart(vec![a, 0.]);
        self.s.what = ("angle", measure::<Radian>());
        // The small swings at simple harmonic motion's own rate, ω = √(g/L).
        let w = swing_rate((GRAVITY / self.length).value());
        self.small = Oscillator::new(a, w / std::f64::consts::TAU, self.s.h);
        self.crossings.clear();
        self.small_crossings.clear();
        self.bottom_spin = None;
        self.trail.clear();
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        // The bob's weight (weight's own law) along its arc over its mass and the length: the
        // pull per radian, g/L.
        let k = (weighs(BOB, GRAVITY) / (BOB * self.length)).value();
        // The small swings at simple harmonic motion's own rate, ω = √(g/L).
        self.small.omega = swing_rate(k);
        let rates = |_: f64, y: &[f64], d: &mut [f64]| {
            if let ([th, w], [dth, dw]) = (y, d) {
                *dth = *w;
                *dw = pendulum_pull(k, *th);
            }
        };
        // The small swings keep the time (whole steps, the rest owed); the bob follows.
        let (before, t0) = (self.small.place(), self.small.s.t);
        self.small.advance(dt);
        let small = crossing(before, self.small.place(), t0, self.small.s.t);
        self.small_crossings.extend(small);
        let end = self.small.s.t;
        while self.s.t + self.s.h.s() <= end + 1e-9 {
            let (before, t0) = (self.s.first(), self.s.t);
            self.s.once(&rates);
            if let Some(t) = crossing(before, self.s.first(), t0, self.s.t) {
                self.crossings.push(t);
                self.bottom_spin = Some(state(&self.s, 1).abs());
            }
        }
    }
    /// The bob's angle now (the stepper's in radians).
    pub fn angle(&self) -> Q<Radian> {
        Q::from_si(self.s.first())
    }
    /// The small swings' angle now.
    pub fn small_angle(&self) -> Q<Radian> {
        Q::from_si(self.small.place())
    }
    /// The stepper's time.
    pub fn time(&self) -> Q<Second> {
        Q::from_si(self.s.t)
    }
}

/// The bob's place on the stage at `angle`: the string drawn [`SWING`] long whatever its
/// length.
fn bob(angle: f64) -> [f32; 2] {
    let l = f64::from(SWING);
    [
        (f64::from(PIVOT[0]) + l * sin(angle)) as f32,
        (f64::from(PIVOT[1]) + l * cos(angle)) as f32,
    ]
}

/// The pendulum scene: the string's drawn length and the pivot's height, scene units.
pub const PEND_STRING: f64 = 1.7;
pub const PEND_TOP: f64 = 2.1;

/// Where the pendulum hangs on the stage, and how long its string is drawn.
const PIVOT: [f32; 2] = [0.8, 0.46];
const SWING: f32 = 0.38;

impl Model for Pendulum {
    fn set(&mut self, values: &[f64]) {
        let l = LENGTH.read(values);
        let a = LET_GO.read(values);
        if l != self.length || a != self.amplitude {
            self.length = l;
            self.amplitude = a;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let t = self.s.t;
        self.advance(dt.at_most(0.1));
        // A step of no time keeps nothing more on the trail.
        if self.s.t > t {
            let b = bob(self.s.first());
            self.trail.push([f64::from(b[0]), f64::from(b[1])]);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let go = self.amplitude.to::<Radian>();
        // The small swings keep their reach, √(θ² + (θ'/ω)²): the angle let go at.
        let reach = Q::<Radian>::from_si(
            self.small
                .place()
                .hypot(self.small.speed() / self.small.omega.max(1e-12)),
        );
        let mut out = vec![
            Row::new("angle", self.angle().to::<Degree>())
                .against(exact_swing(go, self.length, self.time()).to())
                .row(),
            Row::new("small swing's angle", self.small_angle().to::<Degree>()).row(),
            Row::new("small swing's reach", reach.to::<Degree>())
                .against(self.amplitude)
                .row(),
            // Where the tangent line parts from sin θ by 1%, against where θ³/6, the Taylor
            // polynomial's next term, is 1% of θ: θ = √0.06.
            Row::new(
                "sin θ ≈ θ to 1% up to",
                // The kernel's number, in radians (SI by construction).
                Q::<Radian>::from_si(small_swing_reach()).to::<Degree>(),
            )
            .against(Q::<Radian>::from_si(0.06f64.sqrt()).to())
            .row(),
            // There, sin θ by its Taylor polynomial to the cube, against sin θ.
            Row::new(
                "sin θ to the cube there",
                // The law's number, a pure number (SI by construction).
                Q::<Pure>::from_si(sin_by_taylor(small_swing_reach())),
            )
            .against(Q::<Pure>::from_si(small_swing_reach().sin()))
            .row(),
        ];
        // The bob's speed along its arc (angular motion's own, L·ω), at the bottom against the
        // speed its drop from the angle let go at gives, √(2gL(1 − cos θ₀)), apart.
        let now: Q<RadianPerSecond> = state(&self.s, 1).abs();
        let speed = rim_speed(self.length, self.bottom_spin.unwrap_or(now));
        if self.bottom_spin.is_some() {
            let drop = self.length * (1. - go.value().cos());
            out.push(
                Row::new("bob's speed at the bottom", speed)
                    .against((GRAVITY * drop * 2.).sqrt().to())
                    .row(),
            );
        }
        if let Some(p) = last_period(&self.small_crossings) {
            // The small swings at simple harmonic motion's rate, against the law's period.
            out.push(
                Row::new("small swings' period", p)
                    .against(small_angle(self.length))
                    .row(),
            );
        }
        if let Some(p) = last_period(&self.crossings) {
            out.insert(
                0,
                Row::new("period", p)
                    .against(small_angle(self.length))
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A stand and its beam; the pendulum drawn the same size whatever its length (a
        // metre rule beside it to its scale): the string and the brass bob where the model
        // has it, the path it has swung, the angle it was let go at, and the small-swing
        // oscillator's bob as a violet ring.
        let pivot = PIVOT;
        kit::support(
            stage,
            [pivot[0] - 0.18, pivot[1]],
            [pivot[0] + 0.18, pivot[1]],
            -1.,
        );
        let pts: Vec<[f32; 2]> = self
            .trail
            .to_vec()
            .iter()
            .map(|p| [p[0] as f32, p[1] as f32])
            .collect();
        kit::glow_path(stage, &pts, 0.0012, ink::GOLD, 0.35);
        // Where it was let go: a dashed line and the angle.
        let go = bob(self.amplitude.to::<Radian>().value());
        kit::dashed(stage, pivot, go, 12, kit::pen::HAIR, ink::DIM, 1.);
        stage.line(
            pivot,
            [pivot[0], pivot[1] + SWING + 0.04],
            kit::pen::HAIR,
            ink::DIM,
            0.6,
            0.,
        );
        stage.tag(
            [
                pivot[0] + 0.14 * (self.amplitude.to::<Radian>() / 2.).sin() as f32,
                pivot[1] + 0.16,
            ],
            format!("{}°", crate::short(self.amplitude.value())),
            ink::MUTED,
            Anchor::Middle,
        );
        let ghost = bob(self.small.place());
        stage.ring(ghost, 0.034, 0.003, ink::VIOLET, 0.9, 0.3);
        let b = bob(self.s.first());
        stage.line(pivot, b, kit::pen::FINE, ink::INK, 0.9, 0.);
        stage.disc(pivot, 0.008, ink::MUTED, 1., 0.);
        kit::ball(stage, b, 0.03, ink::GOLD, 0.2);
        // The metre rule, to the picture's scale.
        let metre = SWING / self.length.value() as f32;
        let (x, y) = (0.12f32, 0.9f32);
        stage.line([x, y], [x + metre, y], kit::pen::LINE, ink::INK, 0.9, 0.);
        for e in [x, x + metre] {
            stage.line(
                [e, y - 0.012],
                [e, y + 0.012],
                kit::pen::FINE,
                ink::INK,
                0.9,
                0.,
            );
        }
        stage.tag([x + metre / 2., y - 0.03], "1 m", ink::INK, Anchor::Middle);
        stage.tag(
            [0.06, 0.07],
            format!(
                "{} m long; ring: its small swings, the oscillator",
                crate::short(self.length.value())
            ),
            ink::VIOLET,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        // The period against how wide the swing, the small-angle law flat.
        let law = small_angle(self.length);
        Graph::<Degree, Second>::new(
            Axis::new("let go at", 0., 180.),
            Axis::new("period", 0., law.value() * 3.),
        )
        .level("small angles", law)
        .measured(
            "measured",
            Trace::Dots,
            last_period(&self.crossings).map(|p| (self.amplitude, p)),
            ink::COOL,
        )
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        let (dx, dy) = (f64::from(at[0] - PIVOT[0]), f64::from(at[1] - PIVOT[1]));
        let a = dx.atan2(dy).to_degrees();
        ((dx * dx + dy * dy).sqrt() > 0.05).then_some((1, a.abs()))
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some(bob(self.s.first())), Some(bob(self.small.place()))]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s), ("oscillator", &self.small)]
    }
    /// The pendulum on its stand in three dimensions: the string drawn the same length
    /// whatever the model's (a rule on the post marks the model's metre), the bob at the
    /// model's angle, the release angle dashed with the arc it swings over, the small-swing
    /// oscillator's bob as a violet ring.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "pendulum",
            View {
                at: [0., 1.15, 0.],
                distance: 3.9,
                yaw: -0.35,
                pitch: 0.1,
            },
        );
        let a = self.s.first();
        s.put(0, PEND_STRING as f32);
        s.put(1, a as f32);
        s.put(2, self.amplitude.to::<Radian>().value() as f32);
        s.put(3, self.small.place() as f32);
        s.put(4, PEND_TOP as f32);
        s.put(5, (PEND_STRING / self.length.value()) as f32);
        let at = |a: f64| {
            [
                (PEND_STRING * a.sin()) as f32,
                (PEND_TOP - PEND_STRING * a.cos()) as f32,
                0.,
            ]
        };
        let go = self.amplitude.to::<Radian>().value();
        s.label(
            [
                at(go)[0] * 0.55,
                PEND_TOP as f32 - 0.55 * (PEND_STRING * go.cos()) as f32,
                0.,
            ],
            format!("{}°", crate::short(self.amplitude.value())),
            ink::MUTED,
        );
        s.label(
            [0.15, PEND_TOP as f32 + 0.12, -0.5],
            format!("string {} m", crate::short(self.length.value())),
            ink::INK,
        );
        kit::note(
            &mut s.flat,
            match last_period(&self.crossings) {
                Some(t) => format!(
                    "period {} s; small swings {} s",
                    crate::short(t.value()),
                    crate::short(small_angle(self.length).value())
                ),
                None => format!(
                    "small swings {} s",
                    crate::short(small_angle(self.length).value())
                ),
            },
        );
        s.spots = vec![Some(at(a)), Some(at(self.small.place()))];
        Some(s)
    }
    crate::inside!(s, small);
}

pub const PENDULUM: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("pendulum-period"),
    params: PEND_PARAMS,
    inside: &[crate::Inside::new(
        "oscillator",
        0,
        &["small swing's reach"],
    )],
    offer: Some(offered),
    poke: Some("Let go again"),
    ..crate::phys::spine::lens_of("pendulum", "4A", |_| Box::new(Pendulum::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A step of no time keeps nothing more on the bob's trail.
    #[test]
    fn a_step_of_no_time_keeps_no_point_of_the_trail() {
        let mut p = Pendulum::new();
        for _ in 0..10 {
            p.step(crate::dt!(1. / 60.));
        }
        let n = p.trail.len();
        p.step(crate::dt!(0.));
        assert_eq!(p.trail.len(), n);
    }

    /// Over the first swing and a half, frame by frame, every row judged agrees with its law:
    /// none is judged before its measurement exists.
    #[test]
    fn no_row_is_judged_before_its_swing_is_measured() {
        for (l, a) in [(1., 20.), (0.2, 170.), (3., 2.), (1., 90.)] {
            let mut p = Pendulum::new();
            p.set(&[l, a]);
            let swing = exact_period(Q::<Degree>::new(a).to(), Q::new(l)).value();
            for _ in 0..(1.5 * swing * 60.).ceil() as usize {
                p.step(crate::dt!(1. / 60.));
                for o in p.observables() {
                    let off = o.off().unwrap_or(0.);
                    assert!(off <= 0.05, "{l} {a} at {}: {o:?}", p.s.t);
                }
            }
        }
    }

    #[test]
    fn the_small_swing_holds_to_a_measured_angle_about_14_degrees() {
        // sin θ = θ − θ³/6 + …: θ²/6 = 1% at θ = √0.06 = 0.245 rad, 14.0°.
        let r = small_swing_reach();
        assert!((r - 0.06f64.sqrt()).abs() < 0.01, "{r}");
    }

    #[test]
    fn small_swings_keep_the_small_angle_period_and_wide_ones_take_longer() {
        let mut p = Pendulum::new();
        p.set(&[1., 5.]);
        p.advance(crate::dt!(8.));
        let small = small_angle(Q::new(1.)).value();
        let t = last_period(&p.crossings).map_or(0., Q::value);
        assert!((t / small - 1.).abs() < 0.002, "{t}");
        let mut wide = Pendulum::new();
        wide.set(&[1., 90.]);
        wide.advance(crate::dt!(8.));
        // The exact period at 90°: 1.18034 times the small-angle one.
        let t = last_period(&wide.crossings).map_or(0., Q::value);
        assert!((t / small - 1.18034).abs() < 0.003, "{t}");
        // The scene holds the bob's and the small swing's angles as the model has them.
        let sc = p.solid().unwrap();
        assert_eq!(sc.data.get(1).copied(), Some(p.s.first() as f32));
        assert_eq!(sc.data.get(3).copied(), Some(p.small.place() as f32));
        // The stepped swing follows the exact one, long after the small swings have drifted.
        let mut p = Pendulum::new();
        p.set(&[1., 60.]);
        p.advance(crate::dt!(20.));
        let exact = exact_swing(Q::<Degree>::new(60.).to(), Q::new(1.), Q::new(p.s.t)).value();
        assert!(
            (p.s.first() - exact).abs() < 1e-2,
            "{} {exact}",
            p.s.first()
        );
        // sn at small m is the sine; K(0) = π/2, K(1/2) = 1.854075.
        assert!((jacobi_sn(0.7, 0.).0 - 0.7f64.sin()).abs() < 1e-12);
        assert!((jacobi_sn(0., 0.5).1 - 1.854_075).abs() < 1e-6);
        // University Physics 1, example 15.4: a 1.00 s ... L = 0.248 m.
        assert!((small_angle(Q::new(0.248)).value() - 1.).abs() < 0.01);
    }
}
