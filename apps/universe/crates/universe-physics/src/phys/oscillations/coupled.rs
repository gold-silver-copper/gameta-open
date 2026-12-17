//! Two blocks between two walls on three springs, the left pulled out and let go, made of
//! their formulas: the middle spring's pull κ(x₂ − x₁) on each, each block's force and its
//! two integrals. Together they swing in two ways at once, the blocks in step at ω₁ = √(k/m)
//! and opposed at ω₂ = √((k + 2κ)/m); the swing passes from one block to the other and back
//! once a beat, 2π/(ω₂ − ω₁).

use crate::algebra::{self, Algebra, Build, Form, Letter, Matrix, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::differential::linear_flow;
use crate::math::linear::eigenvalues;
use crate::math::trigonometry::superposed;
use crate::phys::dynamics::pull;
use crate::phys::kinematics::measure::kept;
use crate::phys::letters::{A1, A2, F1, F2, HALF, K, M, V1, V2, X0_CM, X1, X2};
use crate::phys::oscillations::{rate, swing_rate};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const MASS: Slider<Kilogram> = Slider::new(0, Range::new("each block's mass", 0.2, 2., 0.5));
const OUTER: Slider<NewtonPerMetre> =
    Slider::new(1, Range::new("outer springs' stiffness", 5., 50., 20.));
const MIDDLE: Slider<NewtonPerMetre> =
    Slider::new(2, Range::new("middle spring's stiffness", 0.5, 20., 3.));
const PULLED: Slider<Centimetre> = Slider::new(3, Range::new("left pulled out", 1., 10., 6.));

pub const COUPLED_PARAMS: &[Param] = &[MASS.param, OUTER.param, MIDDLE.param, PULLED.param];

/// The letters of the form, each with the unit it is read in.
const KAPPA: Letter<NewtonPerMetre> = Letter::new("κ");
const FC: Letter<Newton> = Letter::new("κ(x₂ − x₁)");
const W1: Letter<RadianPerSecond> = Letter::new("ω₁");
const W2: Letter<RadianPerSecond> = Letter::new("ω₂");
const Q2: Letter<Metre> = Letter::new("q₂");
const TWO_PI: Letter<Pure> = Letter::new("2π");
const BEAT: Letter<Second> = Letter::new("T beat");

/// x₁ = ∫v₁ dt from x₀, x₂ = ∫v₂ dt; v = ∫a dt; a₁ = (−k·x₁ + κ(x₂ − x₁))/m,
/// a₂ = (−k·x₂ − κ(x₂ − x₁))/m. The springs over the mass as a 2 by 2, its eigenvalues (the
/// eigenvalues' own) k/m and (k + 2κ)/m, each mode a simple harmonic swing at its root
/// (simple harmonic motion's own rate): ω₁ = √(k/m), ω₂ = √((k + 2κ)/m); the opposed mode
/// q₂ = ½(x₁ − x₂), the beat 2π/(ω₂ − ω₁). The root is x₁.
pub fn coupled_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let k = b.slider(OUTER, K);
    let kappa = b.slider(MIDDLE, KAPPA);
    let x0cm = b.slider(PULLED, X0_CM);
    // x₀ in metres, for the formulas.
    let x0 = b.scaled(x0cm, &[b.convert(1e-2)]);
    let x1 = b.named(b.integral::<Metre>(Some(x0)), X1);
    let x2 = b.integral_as(X2);
    let v1 = b.integral_as(V1);
    let v2 = b.integral_as(V2);
    // Each spring's pull by Hooke's law's own, one part: the middle one stretched by x₁ − x₂.
    let middle = b.named(pull(&b, kappa, x1 - x2), FC);
    let (left, right) = (pull(&b, k, x1), pull(&b, k, x2));
    for n in [left, right] {
        b.join(n, middle);
        b.hush(n);
    }
    let f1 = b.named(middle + left, F1);
    let f2 = b.named(right - middle, F2);
    let a1 = b.named(f1 / m, A1);
    let a2 = b.named(f2 / m, A2);
    b.hush(a1);
    b.hush(a2);
    b.feed(v1, a1);
    b.feed(v2, a2);
    b.feed(x1, v1);
    b.feed(x2, v2);
    let (diag, off) = ((k + kappa) / m, -(kappa / m));
    let [opposed, in_step] = eigenvalues(&b, Matrix::new(&b, [[diag, off], [off, diag]]));
    let w1 = b.named(rate(&b, in_step), W1);
    let w2 = b.named(rate(&b, opposed), W2);
    b.join(w2, w1);
    let half = b.constant_as(0.5, HALF);
    b.hush(half);
    b.named(b.mul(half, x1 - x2), Q2);
    let turn = b.constant_as(std::f64::consts::TAU, TWO_PI);
    b.hush(turn);
    b.named(turn / (w2 - w1), BEAT);
    b.root(x1);
    b.finish()
}

/// The two modes' rates apart: √(k/m) and √((k + 2κ)/m).
fn rates(run: &Run) -> (Q<RadianPerSecond>, Q<RadianPerSecond>) {
    let (m, k, kappa) = (run.q(M), run.q(K), run.q(KAPPA));
    ((k / m).sqrt().to(), ((k + kappa * 2.) / m).sqrt().to())
}

/// Each block's place, and the opposed mode, as the closed form gives them after `t`:
/// x₁ = ½x₀(cos ω₁t + cos ω₂t), x₂ = ½x₀(cos ω₁t − cos ω₂t), q₂ = ½x₀ cos ω₂t.
fn places_at(run: &Run, t: Q<Second>) -> [Q<Metre>; 3] {
    let (w1, w2) = rates(run);
    let half = run.q(X0_CM).to::<Metre>() * 0.5;
    let (c1, c2) = ((w1 * t).to::<Radian>().cos(), (w2 * t).to::<Radian>().cos());
    [half * (c1 + c2), half * (c1 - c2), half * c2]
}

/// The left block as its two modes' swings added, each half as wide as it was pulled, at the
/// form's rates (superposition's own law): ½x₀·cos ω₁t + ½x₀·cos ω₂t.
fn modes(run: &Run) -> Q<Metre> {
    let half = 0.5 * run.q(X0_CM).to::<Metre>().value();
    let up = std::f64::consts::FRAC_PI_2;
    let (w1, w2) = (run.q(W1).value(), run.q(W2).value());
    // The law's number, in metres (SI by construction).
    Q::from_si(superposed(&[(half, w1, up), (half, w2, up)], run.t()))
}

/// The blocks' middle, ½(x₁ + x₂): the in-step mode, its place and speed (q, q′) moved on by
/// q′′ = −ω₁²·q as the linear system [[0, 1], [−ω₁², 0]] from ½x₀ at rest (its own law).
fn in_step(run: &Run) -> Q<Metre> {
    let w1 = run.q(W1).value();
    let half = 0.5 * run.q(X0_CM).to::<Metre>().value();
    let [q, _] = linear_flow([[0., 1.], [-w1 * w1, 0.]], [half, 0.], run.t());
    // The law's number, in metres (SI by construction).
    Q::from_si(q)
}

fn rows(run: &Run) -> Vec<Observable> {
    // The kernel's number, in seconds (SI by construction).
    let t = Q::<Second>::from_si(run.t());
    let [x1, x2, q2] = places_at(run, t);
    let (w1, w2) = rates(run);
    let beat: Q<Second> = (Q::<Pure>::new(std::f64::consts::TAU) / (w2 - w1)).to();
    vec![
        Row::new("left block", run.q(X1).to::<Centimetre>())
            .against(x1.to())
            .row(),
        Row::new("right block", run.q(X2).to::<Centimetre>())
            .against(x2.to())
            .row(),
        Row::new("opposed mode", run.q(Q2).to::<Centimetre>())
            .against(q2.to())
            .row(),
        Row::new("beat", run.q(BEAT)).against(beat).row(),
        // The in-step mode, the blocks' middle, as the linear system x′ = A·x of its place and
        // speed lets it go (that system's own law), against the middle stepped.
        Row::new(
            "the blocks' middle, by the linear system",
            in_step(run).to::<Centimetre>(),
        )
        .against(((run.q(X1) + run.q(X2)) * 0.5).to())
        .row(),
        // The two modes' swings added (superposition's own law), against the left block.
        Row::new("the two modes added", modes(run).to::<Centimetre>())
            .against(run.q(X1).to())
            .row(),
        Row::new("time", t).row(),
    ]
}

/// How long a run lasts: two beats, at most a minute, each mode at simple harmonic motion's
/// own rate.
fn span(run: &Run) -> f64 {
    let (m, k, kappa) = (run.q(M).value(), run.q(K).value(), run.q(KAPPA).value());
    let (w1, w2) = (swing_rate(k / m), swing_rate((k + 2. * kappa) / m));
    (2. * std::f64::consts::TAU / (w2 - w1)).clamp(1., 60.)
}

fn after(run: &mut Run) {
    if run.t() > span(run) {
        run.restart();
    }
}

/// The walls, where the blocks rest, the floor, stage units a metre, a block's size.
const WALLS: [f32; 2] = [0.08, 0.92];
const RESTS: [f32; 2] = [0.36, 0.64];
const FLOOR: f32 = 0.62;
const SCALE: f32 = 1.6;
const BLOCK: f32 = 0.07;

fn at(run: &Run) -> [f32; 2] {
    [
        RESTS[0] + SCALE * run.q(X1).value() as f32,
        RESTS[1] + SCALE * run.q(X2).value() as f32,
    ]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let [p1, p2] = at(run);
    let y = FLOOR - BLOCK / 2.;
    algebra::places(
        run,
        &[
            K.at([(WALLS[0] + p1) / 2., y - 0.05]),
            KAPPA.at([(p1 + p2) / 2., y - 0.05]),
            FC.at([(p1 + p2) / 2., y + 0.05]),
            M.at([p1, y]),
            X0_CM.at([RESTS[0], FLOOR + 0.1]),
            X1.at([p1, FLOOR + 0.05]),
            X2.at([p2, FLOOR + 0.05]),
            F1.at([p1 - 0.04, y - BLOCK]),
            F2.at([p2 + 0.04, y - BLOCK]),
            A1.at([p1, y - BLOCK - 0.04]),
            A2.at([p2, y - BLOCK - 0.04]),
            V1.at([p1 + 0.04, y - BLOCK - 0.08]),
            V2.at([p2 + 0.04, y - BLOCK - 0.08]),
            W1.at([0.42, 0.22]),
            W2.at([0.58, 0.22]),
            Q2.at([0.5, 0.3]),
            BEAT.at([0.5, 0.16]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The floor between two walls; the three springs, the middle one drawn only while the
    // model holds it; the blocks at the model's places, each glowing with its share of the
    // swing's energy now (½kx² + ½mv² of each against the start's); a mark where each rests.
    let [p1, p2] = at(run);
    let y = FLOOR - BLOCK / 2.;
    let h = BLOCK / 2.;
    for (x, away) in [(WALLS[0], -1.), (WALLS[1], 1.)] {
        kit::support(stage, [x, y - 2.2 * h], [x, y + 2.2 * h], away);
    }
    stage.line(
        [WALLS[0], FLOOR + 0.004],
        [WALLS[1], FLOOR + 0.004],
        kit::pen::FINE,
        ink::DIM,
        0.8,
        0.,
    );
    for r in RESTS {
        stage.line(
            [r, FLOOR + 0.01],
            [r, FLOOR + 0.03],
            kit::pen::FINE,
            ink::INK,
            0.8,
            0.,
        );
    }
    let spring = |stage: &mut Stage, from: f32, to: f32| {
        kit::Spring {
            from: [from, y],
            to: [to, y],
            coils: 10,
            radius: h * 0.55,
        }
        .draw(stage);
    };
    spring(stage, WALLS[0], p1 - h);
    spring(stage, p2 + h, WALLS[1]);
    if run.form.named(FC.name).is_some_and(|i| run.present(i)) {
        spring(stage, p1 + h, p2 - h);
    }
    let (m, k) = (run.q(M).value(), run.q(K).value());
    let start = 0.5 * k * run.q(X0_CM).to::<Metre>().value().powi(2);
    for (p, x, v) in [
        (p1, run.q(X1).value(), run.q(V1).value()),
        (p2, run.q(X2).value(), run.q(V2).value()),
    ] {
        let share = ((0.5 * k * x * x + 0.5 * m * v * v) / start.max(1e-12)).min(1.) as f32;
        kit::block(
            stage,
            [p - h, y - h],
            [p + h, y + h],
            ink::COOL,
            0.1 + 0.6 * share,
        );
    }
    stage.tag(
        [0.5, FLOOR + 0.16],
        format!(
            "in step at {} rad/s, opposed at {} rad/s; a beat every {} s",
            crate::short(run.q(W1).value()),
            crate::short(run.q(W2).value()),
            crate::short(run.q(BEAT).value())
        ),
        ink::INK,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let x0 = run.q(X0_CM).to::<Metre>().to::<Centimetre>().value();
    let (w1, w2) = rates(run);
    let half = run.q(X0_CM).to::<Metre>() * 0.5;
    let trace = |l: Letter<Metre>| {
        let kept = kept::<Second, Metre>(run, l).into_iter();
        kept.map(|(t, x)| (t, x.to::<Centimetre>()))
            .collect::<Vec<_>>()
    };
    Graph::<Second, Centimetre>::new(
        Axis::new("time", 0., span(run)),
        Axis::new("place", -1.1 * x0, 1.1 * x0),
    )
    .law(move |t| {
        let (c1, c2) = ((w1 * t).to::<Radian>().cos(), (w2 * t).to::<Radian>().cos());
        (half * (c1 + c2)).to()
    })
    .measured("left", Trace::Line, trace(X1), ink::COOL)
    .measured("right", Trace::Line, trace(X2), ink::WARM)
    .done()
}

pub static COUPLED_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(coupled_form, rows, draw, plot, places)
};

pub const COUPLED: crate::Lens = crate::Lens {
    scale: Some(0),
    params: COUPLED_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Pull the left again"),
    ..crate::phys::spine::lens_of("coupled", "4A", |_| {
        Box::new(Algebra::new(&COUPLED_SPEC, COUPLED_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn swung(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&COUPLED_SPEC, COUPLED_PARAMS);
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
    fn the_blocks_swing_as_the_sum_of_two_normal_modes() {
        for (mass, k, kappa, cm) in [(0.5, 20., 3., 6.), (2., 5., 20., 1.), (0.2, 50., 0.5, 10.)] {
            let m = swung(&[mass, k, kappa, cm], None, 90);
            let t = m.run.t();
            // Apart: ω₁ = √(k/m), ω₂ = √((k + 2κ)/m); x₁, x₂ = ½x₀(cos ω₁t ± cos ω₂t).
            let (w1, w2) = ((k / mass).sqrt(), ((k + 2. * kappa) / mass).sqrt());
            let x0 = cm / 100.;
            let x1 = 0.5 * x0 * ((w1 * t).cos() + (w2 * t).cos());
            let x2 = 0.5 * x0 * ((w1 * t).cos() - (w2 * t).cos());
            assert!((m.run.q(X1).value() - x1).abs() < 2e-3 * x0, "{t}: {x1}");
            assert!((m.run.q(X2).value() - x2).abs() < 2e-3 * x0, "{t}: {x2}");
            let beat = std::f64::consts::TAU / (w2 - w1);
            assert!((m.run.q(BEAT).value() / beat - 1.).abs() < 1e-12);
        }
    }

    #[test]
    fn the_energy_of_the_two_blocks_is_kept() {
        let (mass, k, kappa, cm) = (0.5, 20., 3., 6.);
        let m = swung(&[mass, k, kappa, cm], None, 100);
        let (x1, x2) = (m.run.q(X1).value(), m.run.q(X2).value());
        let (v1, v2) = (m.run.q(V1).value(), m.run.q(V2).value());
        let e = 0.5 * k * (x1 * x1 + x2 * x2)
            + 0.5 * kappa * (x2 - x1).powi(2)
            + 0.5 * mass * (v1 * v1 + v2 * v2);
        let start = 0.5 * (k + kappa) * (cm / 100.).powi(2);
        assert!((e / start - 1.).abs() < 1e-3, "{e} {start}");
    }

    #[test]
    fn taking_away_each_part_breaks_its_row() {
        // The parts in the form's order: the middle spring, the eigenvalues, simple harmonic
        // motion's rates.
        for (i, name) in [(0, "right block"), (1, "beat"), (2, "beat")] {
            let m = swung(&[0.5, 20., 3., 6.], Some(i), 45);
            assert!(
                row(&m, name).and_then(|o| o.off()).is_some_and(|x| x > 0.5),
                "{name}"
            );
        }
    }
}
