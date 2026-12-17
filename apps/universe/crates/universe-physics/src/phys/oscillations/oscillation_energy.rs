//! The energy of a block swinging on a spring, made of its formulas: stepped by the spring's
//! pull (x = ∫v dt, v = ∫a dt, a = −k·x/m), its energy of motion K = ½·m·v² and the spring's
//! U = ½·k·x² trade back and forth while their sum stays ½·k·x₀²; beside them the closed
//! form's share, ½·k·x₀²·(cos²ωt + sin²ωt), whole because cos² + sin² = 1.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::number::squared;
use crate::math::trigonometry::pythagorean;
use crate::phys::energy::{kinetic, stored_in_spring};
use crate::phys::kinematics::measure::kept;
use crate::phys::letters::{A, HALF, K, M, OMEGA, V, X, X0_CM};
use crate::phys::oscillations::{pull_back, rate};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const MASS: Slider<Kilogram> = Slider::new(0, Range::new("mass", 0.1, 2., 0.5));
const STIFFNESS: Slider<NewtonPerMetre> = Slider::new(1, Range::new("stiffness", 2., 50., 20.));
const PULLED: Slider<Centimetre> = Slider::new(2, Range::new("pulled out", 1., 20., 12.));

pub const OSCILLATION_ENERGY_PARAMS: &[Param] = &[MASS.param, STIFFNESS.param, PULLED.param];

/// The letters of the form, each with the unit it is read in.
const KE: Letter<Joule> = Letter::new("K");
const PE: Letter<Joule> = Letter::new("U");
const E: Letter<Joule> = Letter::new("K + U");
const PHI: Letter<Radian> = Letter::new("ωt");
const ONE: Letter<Pure> = Letter::new("cos² + sin²");
const WHOLE: Letter<Joule> = Letter::new("½kx₀²(cos² + sin²)");

static LAW: Law = Law::new("oscillation-energy");

/// A swing's energy's own law, as a law called: the energy (J) a body of mass `m` (kg)
/// swinging at the rate `omega` (rad/s) as far as `a` (m) each way holds, ½·m·ω²·A², the
/// spring's ½·k·A² at its widest (k = m·ω²).
pub fn swing_energy(m: f64, omega: f64, a: f64) -> f64 {
    LAW.gives(0.5 * m * omega * omega * a * a)
}

/// x = ∫v dt from x₀, v = ∫a dt, a = −ω²·x with ω = √(k/m) (simple harmonic motion's own pull
/// back at its rate); K = ½·m·v² (kinetic energy's own), U = ½·k·x² (x² power's own), and their
/// sum; cos²ωt + sin²ωt (the cosine's, the sine's and power's own), and ½·k·x₀² times it. The
/// root is K + U.
pub fn oscillation_energy_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let k = b.slider(STIFFNESS, K);
    let x0cm = b.slider(PULLED, X0_CM);
    // x₀ in metres, for the formulas.
    let x0 = b.scaled(x0cm, &[b.convert(1e-2)]);
    let x = b.named(b.integral::<Metre>(Some(x0)), X);
    let v = b.integral_as(V);
    let omega = b.named(rate(&b, k / m), OMEGA);
    let a = b.named(pull_back(&b, omega, x), A);
    b.join(a, omega);
    b.feed(v, a);
    b.feed(x, v);
    let half = b.constant_as(0.5, HALF);
    b.hush(half);
    let ke = b.named(kinetic(&b, m, v), KE);
    let pe = b.named(stored_in_spring(&b, k, x), PE);
    let sum = b.named(ke + pe, E);
    let phi = b.named(b.mul(omega, b.t()), PHI);
    let one = b.named(pythagorean(&b, phi), ONE);
    let x02 = squared(&b, x0);
    b.hush(x02);
    b.named(b.mul4(half, k, x02, one), WHOLE);
    b.root(sum);
    b.finish()
}

/// The energy the spring is given when pulled out, apart: ½·k·x₀².
fn given(run: &Run) -> Q<Joule> {
    let x0 = run.q(X0_CM).to::<Metre>();
    (run.q(K) * x0 * x0).to::<Joule>() * 0.5
}

/// The closed form's angle after `t`, ωt = √(k/m)·t.
fn angle(run: &Run, t: Q<Second>) -> Q<Radian> {
    let w: Q<RadianPerSecond> = (run.q(K) / run.q(M)).sqrt().to();
    (w * t).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    // The kernel's number, in seconds (SI by construction).
    let t = Q::<Second>::from_si(run.t());
    let e = given(run);
    let a = angle(run, t);
    vec![
        Row::new("energy, K + U", run.q(E)).against(e).row(),
        Row::new("the closed form's whole", run.q(WHOLE))
            .against(e)
            .row(),
        Row::new("energy of motion", run.q(KE))
            .against(e * (a.sin() * a.sin()))
            .row(),
        Row::new("spring's energy", run.q(PE))
            .against(e * (a.cos() * a.cos()))
            .row(),
        Row::new("time", t).row(),
    ]
}

/// One period, 2π√(m/k), from the sliders.
fn period(run: &Run) -> f64 {
    crate::phys::law::spring_period(run.q(M), run.q(K)).value()
}

fn after(run: &mut Run) {
    if run.t() > 2.7 * period(run) {
        run.restart();
    }
}

/// Where the block rests, the floor, stage units a metre, the block's size; the energy bars'
/// foot and height for the energy given.
const REST: f32 = 0.45;
const FLOOR: f32 = 0.72;
const SCALE: f32 = 1.6;
const BLOCK: f32 = 0.07;
const BARS: [f32; 2] = [0.86, 0.6];
const TALL: f32 = 0.4;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = REST + SCALE * run.q(X).value() as f32;
    let y = FLOOR - BLOCK / 2.;
    algebra::places(
        run,
        &[
            K.at([(0.12 + x) / 2., y - 0.05]),
            M.at([x, y]),
            A.at([x - BLOCK, y - 0.06]),
            V.at([x + BLOCK, y - 0.06]),
            X.at([x, FLOOR + 0.05]),
            X0_CM.at([
                REST + SCALE * run.q(X0_CM).to::<Metre>().value() as f32,
                FLOOR + 0.1,
            ]),
            KE.at([BARS[0] - 0.04, BARS[1] + 0.04]),
            PE.at([BARS[0], BARS[1] + 0.04]),
            E.at([BARS[0] + 0.04, BARS[1] + 0.04]),
            OMEGA.at([0.3, 0.2]),
            PHI.at([0.38, 0.2]),
            ONE.at([0.46, 0.2]),
            WHOLE.at([0.56, 0.2]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The block on its spring at the model's x; beside it three bars as tall as the model's
    // K, U and their sum against the energy given, with a line at that energy.
    let x = REST + SCALE * run.q(X).value() as f32;
    kit::SpringMass {
        wall_x: 0.12,
        at: [x, FLOOR - BLOCK / 2.],
        size: BLOCK,
        color: ink::COOL,
        glow: 0.3,
    }
    .draw(stage);
    let e = given(run).value().max(1e-12);
    let bar = |stage: &mut Stage, at: f32, v: f64, colour| {
        let h = TALL * (v / e).clamp(0., 1.2) as f32;
        kit::block(
            stage,
            [at - 0.015, BARS[1] - h],
            [at + 0.015, BARS[1]],
            colour,
            0.2,
        );
    };
    bar(stage, BARS[0] - 0.04, run.q(KE).value(), ink::HOT);
    bar(stage, BARS[0], run.q(PE).value(), ink::COOL);
    bar(stage, BARS[0] + 0.04, run.q(E).value(), ink::GOLD);
    stage.line(
        [BARS[0] - 0.07, BARS[1] - TALL],
        [BARS[0] + 0.07, BARS[1] - TALL],
        kit::pen::HAIR,
        ink::INK,
        0.8,
        0.,
    );
    stage.line(
        [BARS[0] - 0.07, BARS[1]],
        [BARS[0] + 0.07, BARS[1]],
        kit::pen::FINE,
        ink::MUTED,
        0.8,
        0.,
    );
    stage.tag(
        [BARS[0] + 0.08, BARS[1] - TALL],
        format!("{} J", crate::short(e)),
        ink::INK,
        Anchor::Start,
    );
    stage.tag(
        [BARS[0], BARS[1] + 0.09],
        "red: K; blue: U; gold: K + U",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let e = given(run);
    let (k, m) = (run.q(K), run.q(M));
    let w: Q<RadianPerSecond> = (k / m).sqrt().to();
    Graph::<Second, Joule>::new(
        Axis::new("time", 0., 2.7 * period(run)),
        Axis::new("energy", 0., e.value() * 1.15),
    )
    .law(move |t| {
        let a = (w * t).to::<Radian>();
        e * (a.sin() * a.sin())
    })
    .level("the energy given", e)
    .measured("K", Trace::Line, kept(run, KE), ink::HOT)
    .measured("U", Trace::Line, kept(run, PE), ink::COOL)
    .done()
}

pub static OSCILLATION_ENERGY_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(oscillation_energy_form, rows, draw, plot, places)
};

pub const OSCILLATION_ENERGY: crate::Lens = crate::Lens {
    scale: Some(0),
    params: OSCILLATION_ENERGY_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    ..crate::phys::spine::lens_of("oscillation-energy", "4A", |_| {
        Box::new(Algebra::new(
            &OSCILLATION_ENERGY_SPEC,
            OSCILLATION_ENERGY_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn swung(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&OSCILLATION_ENERGY_SPEC, OSCILLATION_ENERGY_PARAMS);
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
    fn the_energy_trades_between_motion_and_spring_and_its_sum_is_kept() {
        for (mass, k, cm) in [(0.5, 20., 12.), (2., 2., 20.), (0.1, 50., 1.)] {
            let w = f64::sqrt(k / mass);
            let frames = ((0.9 * std::f64::consts::TAU / w * 60.) as usize).max(1);
            let m = swung(&[mass, k, cm], None, frames);
            let t = m.run.t();
            // Apart: E = ½kx₀², K = E sin²ωt, U = E cos²ωt.
            let e = 0.5 * k * (cm / 100.) * (cm / 100.);
            assert!((m.run.q(E).value() / e - 1.).abs() < 1e-3, "{e}");
            assert!((m.run.q(KE).value() - e * (w * t).sin().powi(2)).abs() < 2e-3 * e);
            assert!((m.run.q(PE).value() - e * (w * t).cos().powi(2)).abs() < 2e-3 * e);
            assert!((m.run.q(WHOLE).value() / e - 1.).abs() < 1e-12);
        }
    }

    #[test]
    fn taking_away_the_motion_or_the_identity_breaks_a_row() {
        // The parts in the order marked: simple harmonic motion's pull back, the energy of
        // motion, the spring's energy, the squares (with cos² + sin² = 1).
        let m = swung(&[0.5, 20., 12.], Some(0), 20);
        assert!(
            row(&m, "energy of motion")
                .and_then(|o| o.off())
                .is_some_and(|x| x > 0.5)
        );
        let m = swung(&[0.5, 20., 12.], Some(1), 20);
        assert!(
            row(&m, "energy, K + U")
                .and_then(|o| o.off())
                .is_some_and(|x| x > 0.5)
        );
        let m = swung(&[0.5, 20., 12.], Some(2), 20);
        assert!(
            row(&m, "energy, K + U")
                .and_then(|o| o.off())
                .is_some_and(|x| x > 0.1)
        );
        // The cosine, then power's squares: each takes cos² + sin² off 1.
        for i in [3, 4] {
            let m = swung(&[0.5, 20., 12.], Some(i), 20);
            assert!(
                row(&m, "the closed form's whole")
                    .and_then(|o| o.off())
                    .is_some_and(|x| x > 0.3),
                "{i}"
            );
        }
    }
}
