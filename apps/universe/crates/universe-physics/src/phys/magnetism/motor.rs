//! A coil turning in a magnetic field, made of its formulas: the current I round its N turns
//! of area A makes the moment μ = N·I·A; the field turns it by τ = μ·B·sin θ (the cross product
//! of μ and B), and a commutator reverses the current each half turn, so the push is always
//! the same way round, |sin θ|; with friction holding it back, it spins as α = (τ − b·ω)/J.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{along_axis, cross_of};
use crate::math::number::size_of;
use crate::math::trigonometry::{sin, sine};
use crate::phys::magnetism::force_across;
use crate::phys::rotation::torque_in_plane;
use crate::units::count::Turns;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const CURRENT: Slider<Ampere> = Slider::new(0, Range::new("current", 0.5, 5., 2.));
const FIELD: Slider<Millitesla> = Slider::new(1, Range::new("field", 50., 500., 200.));
const TURNS: Slider<Turns> = Slider::new(2, Range::new("turns of the coil", 1., 50., 20.).whole());

static LAW: crate::law::Law = crate::law::Law::new("motor");

/// The motor's own law, as a law called: how hard a coil of moment `moment` (its turns times
/// its current times its area) is turned in the field `field` at `theta` from square on, the
/// commutator keeping its way: μ·B·|sin θ| (the sine's own law).
pub fn turning_of(
    moment: Q<AmpereSquareMetre>,
    field: Q<Tesla>,
    theta: Q<Radian>,
) -> Q<NewtonMetre> {
    LAW.gives((moment * field * sin(theta.value()).abs()).to())
}

pub const MOTOR_PARAMS: &[Param] = &[CURRENT.param, FIELD.param, TURNS.param];

/// The coil's side (it is 4 cm by 4 cm), its area, its moment of inertia, and the friction
/// on its axle.
const SIDE: Q<Metre> = Q::new(0.04);
const AREA: Q<SquareMetre> = Q::new(0.0016);
const INERTIA: Q<KilogramSquareMetre> = Q::new(1e-3);
const FRICTION: Q<KilogramSquareMetrePerSecond> = Q::new(1.3e-3);

/// The letters of the form, each with the unit it is read in.
const I: Letter<Ampere> = Letter::new("I");
const BM: Letter<Millitesla> = Letter::new("B");
const N: Letter<Turns> = Letter::new("N");
const A: Letter<SquareMetre> = Letter::new("A");
const MU: Letter<AmpereSquareMetre> = Letter::new("μ");
const L: Letter<Metre> = Letter::new("L");
const HALF_W: Letter<Metre> = Letter::new("w/2");
const NEWTON_METRE: Q<NewtonMetre> = Q::new(1.);
const TH: Letter<Radian> = Letter::new("θ");
const W: Letter<RadianPerSecond> = Letter::new("ω");
const TAU: Letter<NewtonMetre> = Letter::new("τ");
const B_F: Letter<NewtonMetre> = Letter::new("b·ω");
const J: Letter<KilogramSquareMetre> = Letter::new("J");
const ALPHA: Letter<RadianPerSecondSquared> = Letter::new("α");

/// μ = N·I·A; each side's push F = N·I·L × B (the force on a current), its arm across the
/// push (w/2)·sin θ, τ = |2·arm × F| = N·I·A·B·|sin θ|; α = (τ − b·ω)/J, ω = ∫α dt, θ = ∫ω dt.
pub fn motor_form() -> Form {
    let b = Build::<Second>::new();
    let i = b.slider(CURRENT, I);
    let milli = b.convert(1e-3);
    let field = b.scaled(b.slider(FIELD, BM), &[milli]);
    let n = b.slider(TURNS, N);
    let a = b.constant_as(AREA.value(), A);
    b.named(b.mul3(n, i, a), MU);
    let th = b.integral::<Radian>(Some(b.number(0.3)));
    b.named(th, TH);
    let w = b.integral_as(W);
    // Each of the coil's two sides, L long along the axle (z), carries N·I across the field
    // (x): the force on a current pushes it across (y), one side each way; in the plane of
    // the side and the field (z, x), square to it.
    let across_b = along_axis::<_, _, 2>(&b, field, 1);
    let side = along_axis::<_, _, 2>(&b, b.constant_as(SIDE.value(), L), 0);
    let ([lz, _], [_, bx]) = (side.xs, across_b.xs);
    b.join(lz, bx);
    let fy = force_across(&b, b.mul(n, i), side, across_b);
    // The push and its arm in the plane square to the axle (x, y).
    let push = Vector::new(&b, [b.zero(), fy]);
    // Half the coil's width from the axle, at θ from upright: its arm across the push is
    // (w/2)·sin θ.
    let half = b.constant_as(SIDE.value() / 2., HALF_W);
    let [rx] = along_axis::<_, _, 1>(&b, b.mul(half, sine(&b, th)), 0).xs;
    b.join(rx, bx);
    let arm = Vector::new(&b, [rx, b.zero()]);
    // Both sides turn it the same way: twice the torque of the push on its arm, r × F; the
    // commutator keeps its sign, the push's size.
    let tz = torque_in_plane(&b, arm, push);
    let tau = b.named(size_of(&b, b.mul(b.number(2.), tz)), TAU);
    let per = b.constant::<KilogramSquareMetrePerSecond>(FRICTION.value(), "b");
    b.hush(per);
    let drag = b.named(b.mul(per, w), B_F);
    let j = b.constant_as(INERTIA.value(), J);
    let alpha = b.named((tau - drag) / j, ALPHA);
    b.feed(w, alpha);
    b.feed(th, w);
    b.root(th);
    b.finish()
}

/// The law's turning at angle `th`: N·I·A·B·|sin θ|, from the sliders alone.
fn law_torque(values: &[f64], th: Q<Radian>) -> Q<NewtonMetre> {
    let mu = CURRENT.read(values) * AREA * TURNS.read(values).value();
    (mu * FIELD.read(values).to::<Tesla>() * th.sin().abs()).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let th = run.q(TH);
    let turned = crate::phys::electricity::once_round(th);
    // The coil's moment crossed with the field, μ × B: the turning by the cross product, its
    // size (the commutator's).
    let mu = (CURRENT.read(&run.params) * AREA * TURNS.read(&run.params).value()).value();
    let field = FIELD.read(&run.params).to::<Tesla>().value();
    let (c, s) = (th.value().cos(), th.value().sin());
    let [.., mb] = cross_of([mu * c, mu * s, 0.], [field, 0., 0.]);
    vec![
        Row::new("turning now", run.q(TAU))
            .against(law_torque(&run.params, th))
            .row(),
        Row::new("μ × B", NEWTON_METRE * mb.abs())
            .against(run.q(TAU))
            .row(),
        Row::new("magnetic moment", run.q(MU))
            .against((CURRENT.read(&run.params) * AREA * TURNS.read(&run.params).value()).to())
            .row(),
        Row::new("coil from upright", turned).row(),
        Row::new("spin", run.q(W)).row(),
    ]
}

/// The axle's place, and half the coil's width drawn.
const AXLE: [f32; 2] = [0.75, 0.5];
const HALF: f32 = 0.22;

fn draw(run: &Run, stage: &mut Stage) {
    // The magnet's two poles, left (N) and right (S), the field from one to the other.
    for (x, name, c) in [(0.2, "N", ink::HOT), (1.3, "S", ink::COOL)] {
        kit::block(stage, [x - 0.06, 0.22], [x + 0.06, 0.78], c, 0.);
        kit::readout(stage, [x, 0.84], name, c);
    }
    for k in 0..6 {
        let y = 0.27 + 0.09 * k as f32;
        stage.arrow([0.28, y], [1.22, y], kit::pen::HAIR, ink::VIOLET, 0.4, 0.);
    }
    // The coil seen from above its axle: a bar through the axle as turned as θ, its two
    // sides' currents ⊙ and ⊗ (the commutator flips them each half turn).
    let th = run.q(TH).value() as f32;
    let (s, c) = (th.sin(), th.cos());
    let ends = [
        [AXLE[0] + HALF * s, AXLE[1] - HALF * c],
        [AXLE[0] - HALF * s, AXLE[1] + HALF * c],
    ];
    stage.line(ends[0], ends[1], 0.008, kit::shade(ink::GOLD, 0.3), 1., 0.);
    kit::ball(stage, AXLE, 0.015, ink::WALL, 0.);
    let flip = th.sin() >= 0.;
    for (k, at) in ends.iter().enumerate() {
        let out = (k == 0) == flip;
        stage.ring(*at, 0.022, kit::pen::LINE, ink::GOLD, 0.95, 0.3);
        if out {
            stage.disc(*at, 0.006, ink::GOLD, 1., 0.3);
        } else {
            let d = 0.012;
            stage.line(
                [at[0] - d, at[1] - d],
                [at[0] + d, at[1] + d],
                kit::pen::FINE,
                ink::GOLD,
                1.,
                0.,
            );
            stage.line(
                [at[0] - d, at[1] + d],
                [at[0] + d, at[1] - d],
                kit::pen::FINE,
                ink::GOLD,
                1.,
                0.,
            );
        }
    }
    kit::readout(
        stage,
        [AXLE[0], 0.12],
        format!(
            "τ = {}",
            crate::phys::electricity::quantity_text(run.q(TAU))
        ),
        ink::HOT,
    );
    kit::note(
        stage,
        "a coil on an axle between two poles, seen from above",
    );
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let most = law_torque(&values, Q::new(std::f64::consts::FRAC_PI_2)) * 1.2;
    let th = crate::phys::electricity::once_round(run.q(TH));
    Graph::<Degree, NewtonMetre>::new(
        Axis::new("coil from upright", 0., 360.),
        Axis::new("turning", 0., most.value()),
    )
    .law(move |a| law_torque(&values, a.to()))
    .measured("now", Trace::Dots, [(th, run.q(TAU))], ink::HOT)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let th = run.q(TH).value() as f32;
    let tip = [AXLE[0] + HALF * th.sin(), AXLE[1] - HALF * th.cos()];
    algebra::places(
        run,
        &[
            I.at(tip),
            N.at([AXLE[0] - 0.05, AXLE[1] - 0.05]),
            A.at([AXLE[0] + 0.05, AXLE[1] - 0.05]),
            MU.at([AXLE[0], AXLE[1] - 0.08]),
            BM.at([0.75, 0.27]),
            TH.at([AXLE[0] + 0.06, AXLE[1]]),
            TAU.at([AXLE[0], 0.15]),
            W.at([AXLE[0] - 0.06, AXLE[1]]),
            ALPHA.at([AXLE[0], AXLE[1] + 0.06]),
            J.at([AXLE[0], AXLE[1] + 0.1]),
            B_F.at([AXLE[0] - 0.1, AXLE[1] + 0.06]),
        ],
    )
}

pub static MOTOR_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    // The small step that turns the coil, at its axle.
    spots: |_| vec![Some(AXLE)],
    ..Spec::new(motor_form, rows, draw, plot, places)
};

pub const MOTOR: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("magnetic-torque"),
    params: MOTOR_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("motor", "4C", |_| {
        Box::new(Algebra::new(&MOTOR_SPEC, MOTOR_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_coil_is_turned_by_n_i_a_b_sin_theta_and_spins_at_its_mean_over_b() {
        let mut m = Algebra::new(&MOTOR_SPEC, MOTOR_PARAMS);
        m.set(&[2., 200., 20.]);
        for _ in 0..1200 {
            m.step(crate::dt!(1. / 60.));
            // Closed form: 20 × 2 A × 16 cm² × 0.2 T = 12.8 mN·m, times |sin θ|.
            let th = m.run.q(TH).value();
            let want = 0.0128 * th.sin().abs();
            assert!((m.run.q(TAU).value() - want).abs() < 1e-12);
        }
        // Spun up, its mean spin is the mean push over the friction, (2/π)·12.8 mN·m / b,
        // within the ripple of each turn.
        let mut turned = 0.;
        let start = m.run.q(TH).value();
        for _ in 0..600 {
            m.step(crate::dt!(1. / 60.));
        }
        turned += m.run.q(TH).value() - start;
        let mean = turned / 10.;
        let want = 2. / std::f64::consts::PI * 0.0128 / 1.3e-3;
        assert!((mean / want - 1.).abs() < 0.05, "{mean} {want}");
        // Without the forces on its sides it stays (the parts: the arrows, the force on a
        // current, the sine, the cross product, the size).
        let mut m = Algebra::new(&MOTOR_SPEC, MOTOR_PARAMS);
        m.switch(1, false);
        for _ in 0..120 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!((m.run.q(TH).value() - 0.3).abs() < 1e-12);
    }
}
