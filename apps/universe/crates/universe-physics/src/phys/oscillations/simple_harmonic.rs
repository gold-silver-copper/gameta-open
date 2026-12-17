//! A block on a spring sliding on a smooth floor, made of its formulas: the spring's pull
//! F = −k·x, a = F/m, and two integrals moving the speed and the place on; beside it a point
//! going round a circle at ω = √(k/m), whose shadow x₀·cos ωt and the shadow's rate
//! −x₀·ω·sin ωt keep with the block, a turn in T = 2π/ω whatever the swing's size.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::calculus::slope_of_cos_in;
use crate::math::differential::swing as oscillator_swing;
use crate::math::number::{square_root, square_root_of, squared};
use crate::math::trigonometry::cos;
use crate::phys::dynamics::{accel, pull};
use crate::phys::kinematics::measure::kept;
use crate::phys::letters::{A, F, K, M, OMEGA, V, X, X0_CM};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const MASS: Slider<Kilogram> = Slider::new(0, Range::new("mass", 0.1, 2., 0.5));
const STIFFNESS: Slider<NewtonPerMetre> = Slider::new(1, Range::new("stiffness", 2., 50., 20.));
const PULLED: Slider<Centimetre> = Slider::new(2, Range::new("pulled out", 1., 20., 12.));

pub const SIMPLE_HARMONIC_PARAMS: &[Param] = &[MASS.param, STIFFNESS.param, PULLED.param];

/// The letters of the form, each with the unit it is read in.
const PHI: Letter<Radian> = Letter::new("ωt");
const XC: Letter<Metre> = Letter::new("x₀ cos ωt");
const VC: Letter<MetrePerSecond> = Letter::new("−x₀ω sin ωt");
const TWO_PI: Letter<Pure> = Letter::new("2π");
const T: Letter<Second> = Letter::new("T");

/// The swing's rate from the pull back per place per inertia (k/m, or 1/(LC)): ω = √(k/m).
fn rate_of<'b>(b: &'b Build<Second>, per: N<'b, PerTimeSquared>) -> N<'b, Frequency> {
    square_root(b, per)
}

/// The swing let go at rest from `x0` at the rate `omega`: its angle ωt on the circle, and its
/// shadow x₀·cos ωt (the oscillator's own swing).
fn swing_of<'b, D>(
    b: &'b Build<Second>,
    x0: N<'b, D>,
    omega: N<'b, Frequency>,
) -> (N<'b, One>, N<'b, D>)
where
    D: Dimension + Times<One, Out = D>,
{
    let phi = b.mul(omega, b.t());
    (phi, oscillator_swing(b, x0, omega))
}

/// One turn of the swing at the rate `omega`: T = 2π/ω.
fn period_from<'b>(b: &'b Build<Second>, omega: N<'b, Frequency>) -> N<'b, Time> {
    let turn = b.constant_as(std::f64::consts::TAU, TWO_PI);
    b.hush(turn);
    turn / omega
}

/// Simple harmonic motion's own law, as a part of another lens's form: the swing's rate
/// ω = √(k/m) from the pull back per place per inertia `per` (k/m in 1/s²), marked there as
/// this lens.
pub fn rate<'b>(b: &'b Build<Second>, per: N<'b, PerTimeSquared>) -> N<'b, Frequency> {
    b.part("simple-harmonic", "the swing's rate, √(k/m)", 0., || {
        rate_of(b, per)
    })
}

/// Simple harmonic motion's own law, as a part of another lens's form: the swing let go at
/// rest from `x0` (any quantity) at the rate `omega`, x₀·cos ωt, marked there as this lens.
pub fn swing<'b, D>(b: &'b Build<Second>, x0: N<'b, D>, omega: N<'b, Frequency>) -> N<'b, D>
where
    D: Dimension + Times<One, Out = D>,
{
    b.entry("simple-harmonic", || {
        let (_, x) = swing_of(b, x0, omega);
        b.mark(x, "the swing, x₀ cos ωt", 0., Some("simple-harmonic"));
        x
    })
}

/// Simple harmonic motion's own law, as a part of another lens's form: the pull back toward
/// the middle of a swing at the rate `omega`, a = −ω²·x for the place `x` (any quantity),
/// marked there as this lens.
pub fn pull_back<'b, D>(
    b: &'b Build<Second>,
    omega: N<'b, Frequency>,
    x: N<'b, D>,
) -> N<'b, <PerTimeSquared as Times<D>>::Out>
where
    PerTimeSquared: Times<D>,
{
    // ω² by power's own law.
    b.part("simple-harmonic", "the pull back, −ω²·x", 0., || {
        -b.mul(squared(b, omega), x)
    })
}

/// Simple harmonic motion's own law, as a part of another lens's form: one turn of the swing
/// at the rate `omega`, T = 2π/ω, marked there as this lens.
pub fn period<'b>(b: &'b Build<Second>, omega: N<'b, Frequency>) -> N<'b, Time> {
    b.part("simple-harmonic", "one turn, 2π/ω", 0., || {
        period_from(b, omega)
    })
}

/// [`rate`], [`swing`], [`pull_back`] and [`period`], called once each
/// ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let per = b.constant::<PerSecondSquared>(4., "k/m");
    let w = rate(&b, per);
    let x0 = b.constant::<Metre>(0.1, "x₀");
    swing(&b, x0, w);
    pull_back(&b, w, x0);
    period(&b, w);
    b.finish()
}

static LAW: Law = Law::new("simple-harmonic");

/// Simple harmonic motion's own law, as a law called: the swing's rate ω = √(k/m), rad/s, from
/// the pull back per place per inertia (k/m, 1/s²).
pub fn swing_rate(per: f64) -> f64 {
    LAW.gives(square_root_of(per))
}

/// Simple harmonic motion's own law, as a law called: one turn at the rate `omega` (rad/s),
/// T = 2π/ω, in seconds.
pub fn period_of(omega: f64) -> f64 {
    LAW.gives(std::f64::consts::TAU / omega)
}

/// Simple harmonic motion's own law, as a law called: the place `t` seconds after it is let go
/// at rest from `x0` at the rate `omega`, x₀·cos ωt.
pub fn swing_at(x0: f64, omega: f64, t: f64) -> f64 {
    LAW.gives(x0 * cos(omega * t))
}

/// x = ∫v dt from x₀, v = ∫a dt, a = F/m (Newton's second law's own), F = −k·x (Hooke's
/// law's own); ω = √(k/m)
/// (the root's own), the circle's point at ωt, its shadow x₀·cos ωt (the oscillator's own
/// swing) and the shadow's rate x₀·ω·(d cos/dθ at ωt) (the cosine's slope, the trig
/// derivatives' own); T = 2π/ω. The root is x.
pub fn simple_harmonic_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let k = b.slider(STIFFNESS, K);
    let x0cm = b.slider(PULLED, X0_CM);
    // x₀ in metres, for the formulas.
    let x0 = b.scaled(x0cm, &[b.convert(1e-2)]);
    let x = b.named(b.integral::<Metre>(Some(x0)), X);
    let v = b.integral_as(V);
    let spring = b.named(pull(&b, k, x), F);
    let a = b.named(accel(&b, spring, m), A);
    b.feed(v, a);
    b.feed(x, v);
    let omega = b.named(rate_of(&b, k / m), OMEGA);
    let (phi, shadow) = swing_of(&b, x0, omega);
    let phi = b.named(phi, PHI);
    b.named(shadow, XC);
    b.named(
        b.mul3(x0, omega, slope_of_cos_in(&b, b.number(1.), phi)),
        VC,
    );
    b.named(period_from(&b, omega), T);
    b.root(x);
    b.finish()
}

/// The place the closed form gives after `t`: x₀ cos(√(k/m)·t).
fn place(run: &Run, t: Q<Second>) -> Q<Metre> {
    let w: Q<RadianPerSecond> = (run.q(K) / run.q(M)).sqrt().to();
    run.q(X0_CM).to::<Metre>() * (w * t).to::<Radian>().cos()
}

fn rows(run: &Run) -> Vec<Observable> {
    // The kernel's number, in seconds (SI by construction).
    let t = Q::<Second>::from_si(run.t());
    vec![
        Row::new("place", run.q(X).to::<Centimetre>())
            .against(place(run, t).to())
            .row(),
        Row::new("circle's shadow", run.q(XC).to::<Centimetre>())
            .against(run.q(X).to())
            .row(),
        Row::new("shadow's rate", run.q(VC)).against(run.q(V)).row(),
        // T = 2π√(m/k), the form's own working of the pinned law: shown, not scored.
        Row::new("period", run.q(T)).row(),
        Row::new("time", t).row(),
    ]
}

/// Where the block rests, the floor's height, stage units a metre; the circle's middle.
const REST: f32 = 0.55;
const FLOOR: f32 = 0.78;
const SCALE: f32 = 1.6;
const CIRCLE: [f32; 2] = [REST, 0.36];
const BLOCK: f32 = 0.07;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = REST + SCALE * run.q(X).value() as f32;
    let r = SCALE * run.q(X0_CM).to::<Metre>().value() as f32;
    let phi = run.q(PHI).value();
    let p = kit::at_angle(CIRCLE, r, phi);
    let y = FLOOR - BLOCK / 2.;
    algebra::places(
        run,
        &[
            K.at([(0.12 + x) / 2., y - 0.04]),
            F.at([x - BLOCK, y + 0.05]),
            M.at([x, y]),
            A.at([x + BLOCK, y - 0.05]),
            V.at([x + BLOCK + 0.04, y]),
            X.at([x, FLOOR + 0.05]),
            X0_CM.at([REST + r, FLOOR + 0.09]),
            OMEGA.at([CIRCLE[0] - 0.03, CIRCLE[1] - 0.03]),
            PHI.at([CIRCLE[0] + 0.04, CIRCLE[1] - 0.02]),
            XC.at([p[0], (p[1] + y) / 2.]),
            VC.at([p[0] + 0.05, p[1]]),
            T.at([CIRCLE[0], CIRCLE[1] - r - 0.04]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The block on its spring at the model's x, the floor, a mark where it rests; above, the
    // circle of radius x₀ with its point at the model's angle ωt and a line down from it to the
    // floor at its shadow; the block's velocity as long as the model's v.
    let x = REST + SCALE * run.q(X).value() as f32;
    let y = FLOOR - BLOCK / 2.;
    kit::SpringMass {
        wall_x: 0.12,
        at: [x, y],
        size: BLOCK,
        color: ink::COOL,
        glow: 0.3,
    }
    .draw(stage);
    stage.line(
        [REST, FLOOR + 0.005],
        [REST, FLOOR + 0.03],
        kit::pen::FINE,
        ink::INK,
        0.8,
        0.,
    );
    let r = SCALE * run.q(X0_CM).to::<Metre>().value() as f32;
    stage.ring(CIRCLE, r, kit::pen::FINE, ink::MUTED, 0.7, 0.);
    stage.disc(CIRCLE, 0.006, ink::INK, 1., 0.);
    let phi = run.q(PHI).value();
    let p = kit::at_angle(CIRCLE, r, phi);
    stage.line(CIRCLE, p, kit::pen::FINE, ink::MUTED, 0.8, 0.);
    let shadow = REST + SCALE * run.q(XC).value() as f32;
    if run.form.named(XC.name).is_some_and(|i| run.present(i)) {
        stage.line(
            [shadow, p[1]],
            [shadow, y - BLOCK / 2.],
            kit::pen::HAIR,
            ink::GOLD,
            0.8,
            0.2,
        );
    }
    kit::ball(stage, p, 0.014, ink::GOLD, 0.4);
    let v = run.q(V).value() as f32;
    kit::push(stage, [x, y - BLOCK], [0.25 * v, 0.], ink::HOT);
    stage.tag(
        [CIRCLE[0] + 0.3, CIRCLE[1] + 0.02],
        format!("T = {} s", crate::short(run.q(T).value())),
        ink::INK,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let (x0, w): (Q<Metre>, Q<RadianPerSecond>) = (run.q(X0_CM).to::<Metre>(), run.q(OMEGA));
    let span = 2.7 * run.q(T).value().clamp(0.1, 10.);
    let top = x0.to::<Centimetre>().value() * 1.15;
    Graph::<Second, Centimetre>::new(Axis::new("time", 0., span), Axis::new("place", -top, top))
        .law(move |t| (x0 * (w * t).to::<Radian>().cos()).to())
        .measured(
            "stepped",
            Trace::Line,
            kept::<Second, Metre>(run, X)
                .into_iter()
                .map(|(t, x)| (t, x.to())),
            ink::COOL,
        )
        .done()
}

fn after(run: &mut Run) {
    if run.t() > 2.7 * run.q(T).value().clamp(0.1, 10.) {
        run.restart();
    }
}

pub static SIMPLE_HARMONIC_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(simple_harmonic_form, rows, draw, plot, places)
};

pub const SIMPLE_HARMONIC: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("spring-period"),
    offer: Some(offered),
    params: SIMPLE_HARMONIC_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    ..crate::phys::spine::lens_of("simple-harmonic", "4A", |_| {
        Box::new(Algebra::new(&SIMPLE_HARMONIC_SPEC, SIMPLE_HARMONIC_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn swung(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&SIMPLE_HARMONIC_SPEC, SIMPLE_HARMONIC_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    fn row(m: &Algebra, name: &str) -> Option<Observable> {
        m.observables().into_iter().find(|o| o.name() == name)
    }

    #[test]
    fn the_block_swings_as_x0_cos_omega_t_with_period_two_pi_root_m_over_k() {
        for (mass, k, cm) in [(0.5, 20., 12.), (2., 2., 1.), (0.1, 50., 20.)] {
            // Apart: ω = √(k/m), x = x₀ cos ωt, v = −x₀ω sin ωt, T = 2π√(m/k).
            let w = f64::sqrt(k / mass);
            let period = std::f64::consts::TAU / w;
            // Less than a period of frames, so the run has not started again.
            let frames = ((0.9 * period * 60.) as usize).max(1);
            let m = swung(&[mass, k, cm], None, frames);
            let t = m.run.t();
            let x0 = cm / 100.;
            let x = x0 * (w * t).cos();
            let v = -x0 * w * (w * t).sin();
            assert!((m.run.q(X).value() - x).abs() < 1e-3 * x0, "{t}: {x}");
            assert!((m.run.q(V).value() - v).abs() < 1e-3 * x0 * w, "{t}: {v}");
            assert!((m.run.q(T).value() / period - 1.).abs() < 1e-12);
            // The period row is the form's own T = 2π√(m/k): shown, with no law to score.
            assert!(row(&m, "period").is_some_and(|o| o.predicted().is_none()));
        }
        // The period does not depend on how far it is pulled.
        let near = swung(&[0.5, 20., 1.], None, 1).run.q(T).value();
        let far = swung(&[0.5, 20., 20.], None, 1).run.q(T).value();
        assert!((near - far).abs() < 1e-12);
    }

    #[test]
    fn taking_away_each_part_or_asking_it_wrong_breaks_its_row() {
        // The parts in the order marked: Hooke's pull, the second law, the root, the
        // oscillator's swing, the cosine's slope. The root taken away stops the swing's turn (ω = 0, T unbounded): it
        // is asked wrong.
        for (i, name) in [
            (0, "place"),
            (1, "place"),
            (3, "circle's shadow"),
            (4, "shadow's rate"),
        ] {
            let m = swung(&[0.5, 20., 12.], Some(i), 20);
            assert!(
                row(&m, name).and_then(|o| o.off()).is_some_and(|x| x > 0.5),
                "{i} {name}"
            );
        }
        let m = crate::law::wrong("roots", || swung(&[0.5, 20., 12.], None, 20));
        let off = row(&m, "circle's shadow").and_then(|o| o.off());
        assert!(off.is_some_and(|x| x > 0.1), "{off:?}");
    }
}
