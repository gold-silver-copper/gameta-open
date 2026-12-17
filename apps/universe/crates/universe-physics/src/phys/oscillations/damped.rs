//! A block on a spring with a damper beside it, pulled out and let go, made of its formulas:
//! the spring's pull −k·x and the damper's drag −b·v add to the force, a = F/m, and two
//! integrals move the speed and the place on. The swing dies inside the envelope x₀·e^(−γt),
//! γ = b/(2m), the real part of the characteristic roots; with drag enough (b ≥ 2√(km)) it
//! creeps back without swinging.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::grown_in;
use crate::math::differential::{damping, decay_rate};
use crate::phys::dynamics::accel;
use crate::phys::kinematics::measure::kept;
use crate::phys::letters::{A, F, K, M, V, X, X0_CM};
use crate::phys::oscillations::{pull_back, rate};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const MASS: Slider<Kilogram> = Slider::new(0, Range::new("mass", 0.1, 2., 0.5));
const STIFFNESS: Slider<NewtonPerMetre> = Slider::new(1, Range::new("stiffness", 2., 50., 20.));
const DRAG: Slider<KilogramPerSecond> = Slider::new(2, Range::new("damper's drag", 0., 12., 1.));
const PULLED: Slider<Centimetre> = Slider::new(3, Range::new("pulled out", 1., 20., 12.));

pub const DAMPED_PARAMS: &[Param] = &[MASS.param, STIFFNESS.param, DRAG.param, PULLED.param];

/// The letters of the form, each with the unit it is read in.
const B: Letter<KilogramPerSecond> = Letter::new("b");
const FS: Letter<Newton> = Letter::new("Fs");
const FD: Letter<Newton> = Letter::new("Fd");
const OMEGA0: Letter<RadianPerSecond> = Letter::new("ω₀");
const GAMMA: Letter<PerSecond> = Letter::new("γ");
const ENV: Letter<Metre> = Letter::new("x₀e^(−γt)");

/// x = ∫v dt from x₀, v = ∫a dt, a = F/m (Newton's second law's own), F = Fs + Fd; the
/// spring's pull Fs = m·(−ω₀²·x) with ω₀ = √(k/m) (simple harmonic motion's own pull back at its
/// rate), the damper's Fd = −b·v (damping's own); γ = b/(2m) (the characteristic roots' real
/// part, their own), the envelope x₀·e^(−γt) (growth's own). The root is x.
pub fn damped_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let k = b.slider(STIFFNESS, K);
    let drag = b.slider(DRAG, B);
    let x0cm = b.slider(PULLED, X0_CM);
    // x₀ in metres, for the formulas.
    let x0 = b.scaled(x0cm, &[b.convert(1e-2)]);
    let x = b.named(b.integral::<Metre>(Some(x0)), X);
    let v = b.integral_as(V);
    let w0 = b.named(rate(&b, k / m), OMEGA0);
    let back = pull_back(&b, w0, x);
    b.join(back, w0);
    let pull = b.named(b.mul(m, back), FS);
    let fd = b.named(damping(&b, drag, v), FD);
    let force = b.named(b.sum(&[pull, fd]), F);
    let a = b.named(accel(&b, force, m), A);
    b.feed(v, a);
    b.feed(x, v);
    let gamma = b.named(decay_rate(&b, drag, m), GAMMA);
    b.named(grown_in(&b, x0, -gamma, b.t()), ENV);
    b.root(x);
    b.finish()
}

/// The place the closed form gives after `t`, let go at rest from x₀: with γ = b/(2m) and
/// ω₀² = k/m, x₀e^(−γt)(cos ω_d t + (γ/ω_d) sin ω_d t) while γ < ω₀, x₀e^(−γt)(1 + γt) at
/// γ = ω₀, x₀e^(−γt)(cosh st + (γ/s) sinh st) with s = √(γ² − ω₀²) beyond.
fn place(
    m: Q<Kilogram>,
    k: Q<NewtonPerMetre>,
    b: Q<KilogramPerSecond>,
    x0: Q<Metre>,
    t: Q<Second>,
) -> Q<Metre> {
    let gamma = (b / m).to::<PerSecond>().value() / 2.;
    let w0 = (k / m).to::<PerSecondSquared>().value().sqrt();
    let t = t.value();
    let d = gamma * gamma - w0 * w0;
    let shape = if d.abs() < 1e-12 * w0 * w0 {
        1. + gamma * t
    } else if d < 0. {
        let wd = (-d).sqrt();
        (wd * t).cos() + gamma / wd * (wd * t).sin()
    } else {
        let s = d.sqrt();
        (s * t).cosh() + gamma / s * (s * t).sinh()
    };
    x0 * ((-gamma * t).exp() * shape)
}

fn rows(run: &Run) -> Vec<Observable> {
    // The kernel's number, in seconds (SI by construction).
    let t = Q::<Second>::from_si(run.t());
    let (m, k, b, x0) = (run.q(M), run.q(K), run.q(B), run.q(X0_CM).to::<Metre>());
    let gamma: Q<PerSecond> = (b / m).to::<PerSecond>() * 0.5;
    vec![
        Row::new("place", run.q(X).to::<Centimetre>())
            .against(place(m, k, b, x0, t).to())
            .row(),
        Row::new("dying rate", run.q(GAMMA)).against(gamma).row(),
        Row::new("envelope", run.q(ENV).to::<Centimetre>())
            .against((x0 * (-(gamma * t).to::<Pure>().value()).exp()).to())
            .row(),
        Row::new("time", t).row(),
    ]
}

/// How long a run lasts: four and a half of the envelope's times 1/γ, from 3 s to 20 s.
fn span(run: &Run) -> f64 {
    let gamma = run.q(GAMMA).value();
    if gamma > 0. {
        (4.5 / gamma).clamp(3., 20.)
    } else {
        20.
    }
}

fn after(run: &mut Run) {
    if run.t() > span(run) {
        run.restart();
    }
}

/// Where the block rests, the floor, stage units a metre, the block's size, the wall.
const REST: f32 = 0.55;
const FLOOR: f32 = 0.7;
const SCALE: f32 = 1.6;
const BLOCK: f32 = 0.08;
const WALL: f32 = 0.12;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = REST + SCALE * run.q(X).value() as f32;
    let y = FLOOR - BLOCK / 2.;
    let env = SCALE * run.q(ENV).value() as f32;
    algebra::places(
        run,
        &[
            K.at([(WALL + x) / 2., y - 0.05]),
            FS.at([(WALL + x) / 2., y - 0.09]),
            B.at([(WALL + x) / 2., y + 0.03]),
            FD.at([x - BLOCK, y + 0.06]),
            M.at([x, y]),
            F.at([x + BLOCK, y - 0.05]),
            A.at([x + BLOCK + 0.04, y - 0.02]),
            V.at([x + BLOCK + 0.06, y + 0.02]),
            X.at([x, FLOOR + 0.05]),
            X0_CM.at([
                REST + SCALE * run.q(X0_CM).to::<Metre>().value() as f32,
                FLOOR + 0.12,
            ]),
            ENV.at([REST + env, FLOOR + 0.08]),
            GAMMA.at([REST - env, FLOOR + 0.08]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The block on its spring at the model's x; under the spring a damper, a cylinder on the
    // wall and a piston rod to the block; on the floor two gold marks at ± the model's
    // envelope from where it rests; the drag on the block, as long as the model's Fd.
    let x = REST + SCALE * run.q(X).value() as f32;
    let y = FLOOR - BLOCK / 2.;
    let h = BLOCK / 2.;
    kit::SpringMass {
        wall_x: WALL,
        at: [x, y - h * 0.4],
        size: BLOCK * 0.6,
        color: ink::COOL,
        glow: 0.,
    }
    .draw(stage);
    kit::block(stage, [x - h, y - h], [x + h, y + h], ink::COOL, 0.3);
    if run.form.named(FD.name).is_some_and(|i| run.present(i)) {
        let yd = y + h * 0.55;
        let cyl = WALL + 0.16;
        stage.line(
            [WALL, yd],
            [WALL + 0.02, yd],
            kit::pen::LINE,
            ink::WALL,
            1.,
            0.,
        );
        kit::block(
            stage,
            [WALL + 0.02, yd - 0.016],
            [cyl, yd + 0.016],
            ink::MUTED,
            0.,
        );
        let piston = (x - h - 0.12).clamp(WALL + 0.03, cyl - 0.01);
        stage.line(
            [piston, yd - 0.013],
            [piston, yd + 0.013],
            kit::pen::BOLD,
            ink::INK,
            1.,
            0.,
        );
        stage.line([piston, yd], [x - h, yd], kit::pen::LINE, ink::INK, 1., 0.);
    }
    stage.line(
        [REST, FLOOR + 0.005],
        [REST, FLOOR + 0.03],
        kit::pen::FINE,
        ink::INK,
        0.8,
        0.,
    );
    let env = SCALE * run.q(ENV).value() as f32;
    for side in [-1., 1.] {
        let p = REST + side * env;
        stage.line(
            [p, FLOOR + 0.005],
            [p, FLOOR + 0.045],
            kit::pen::LINE,
            ink::GOLD,
            0.9,
            0.3,
        );
    }
    let fd = run.q(FD).value() as f32;
    let scale = 0.12 / (run.q(K).value() * run.q(X0_CM).to::<Metre>().value()).max(1e-9) as f32;
    kit::push(stage, [x, y - h - 0.02], [fd * scale, 0.], ink::HOT);
    stage.tag(
        [REST, FLOOR + 0.22],
        "gold: the envelope; red: the damper's drag",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (m, k, b, x0) = (run.q(M), run.q(K), run.q(B), run.q(X0_CM).to::<Metre>());
    let gamma = (b / m).to::<PerSecond>() * 0.5;
    let top = x0.to::<Centimetre>().value() * 1.15;
    Graph::<Second, Centimetre>::new(
        Axis::new("time", 0., span(run)),
        Axis::new("place", -top, top),
    )
    .law(move |t| place(m, k, b, x0, t).to())
    .law_named("envelope", move |t| {
        (x0 * (-(gamma * t).to::<Pure>().value()).exp()).to()
    })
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

pub static DAMPED_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(damped_form, rows, draw, plot, places)
};

pub const DAMPED: crate::Lens = crate::Lens {
    scale: Some(0),
    params: DAMPED_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    ..crate::phys::spine::lens_of("damped", "4A", |_| {
        Box::new(Algebra::new(&DAMPED_SPEC, DAMPED_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn swung(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&DAMPED_SPEC, DAMPED_PARAMS);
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
    fn under_critical_and_over_damped_swings_keep_their_closed_forms() {
        // b against 2√(km) = 2√10 ≈ 6.32: under, very near critical, over, and none.
        for (mass, k, drag, cm) in [
            (0.5, 20., 1., 12.),
            (0.5, 20., 6.3, 12.),
            (0.5, 20., 12., 5.),
            (2., 2., 0., 20.),
        ] {
            let m = swung(&[mass, k, drag, cm], None, 150);
            let t = m.run.t();
            // Apart, by the roots of λ² + (b/m)λ + k/m = 0, let go at rest from x₀.
            let (g, w0) = (drag / (2. * mass), (k / mass).sqrt());
            let x0 = cm / 100.;
            let d = g * g - w0 * w0;
            let x = if d < 0. {
                let wd = (-d).sqrt();
                x0 * (-g * t).exp() * ((wd * t).cos() + g / wd * (wd * t).sin())
            } else {
                let s = d.sqrt();
                x0 * (-g * t).exp() * ((s * t).cosh() + g / s * (s * t).sinh())
            };
            assert!(
                (m.run.q(X).value() - x).abs() < 2e-3 * x0,
                "{drag} {t}: {x}"
            );
            assert!((m.run.q(GAMMA).value() - g).abs() < 1e-12);
        }
    }

    #[test]
    fn taking_away_each_part_breaks_its_row() {
        // The parts in the form's order: simple harmonic motion's pull back, damping's drag,
        // the second law, the roots' real part, the envelope.
        for (i, name) in [
            (0, "place"),
            (1, "place"),
            (2, "place"),
            (3, "dying rate"),
            (4, "envelope"),
        ] {
            let m = swung(&[0.5, 20., 4., 12.], Some(i), 100);
            assert!(
                row(&m, name).and_then(|o| o.off()).is_some_and(|x| x > 0.5),
                "{name}"
            );
        }
    }
}
