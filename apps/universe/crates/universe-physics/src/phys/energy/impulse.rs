//! A ball struck by a bat, made of its formulas: the bat's push rises and falls over the few
//! thousandths of a second they touch, F = Fmax·sin²(π t/τ); added up over the touch it is the
//! impulse, J = ∫F dt, and the ball leaves with that much momentum, p = m·v.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::calculus::{area_of, by_antiderivative};
use crate::math::trigonometry::sine;
use crate::phys::dynamics::accel;
use crate::phys::energy::momentum_of;
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::letters::{A, F, M, V};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const PEAK: Slider<Newton> = Slider::new(0, Range::new("strongest push", 200., 4000., 2000.));
const TOUCH: Slider<Second> = Slider::new(1, Range::new("time touching", 0.001, 0.01, 0.004));

pub const IMPULSE_PARAMS: &[Param] = &[PEAK.param, TOUCH.param];

const FMAX: Letter<Newton> = Letter::new("Fmax");
const TAU: Letter<Second> = Letter::new("t_f");
const J: Letter<NewtonSecond> = Letter::new("J");
const P: Letter<KilogramMetrePerSecond> = Letter::new("p");

/// The ball's mass; the slow motion of the picture (time runs this many times slower).
const BALL: f64 = 0.145;
const SLOW: f64 = 200.;

/// F = Fmax·sin²(π t/τ) while t < τ (the sine's own law); J = ∫F dt; a = F/m (the second
/// law's); v = ∫a dt; p = m·v (momentum's).
pub fn impulse_form() -> Form {
    let b = Build::<Second>::new();
    let fmax = b.slider(PEAK, FMAX);
    let tau = b.slider(TOUCH, TAU);
    let m = b.constant_as(BALL, M);
    let pi = b.constant::<Pure>(std::f64::consts::PI, "π");
    b.hush(pi);
    let phase = b.scaled(b.t() / tau, &[pi]);
    let s = sine(&b, phase);
    let touching = b.less(b.t(), tau);
    let f = b.named(b.scaled(fmax, &[s, s, touching]), F);
    let j = b.integral_as(J);
    let a = b.named(accel(&b, f, m), A);
    let v = b.integral_as(V);
    let [p] = momentum_of(&b, m, Vector::new(&b, [v])).xs;
    let p = b.named(p, P);
    b.feed(j, f);
    b.feed(v, a);
    b.root(p);
    b.finish()
}

/// The impulse of the whole touch, worked apart: Fmax τ/2.
fn whole(run: &Run) -> Q<NewtonSecond> {
    let v = &run.params;
    (PEAK.read(v) * TOUCH.read(v) * 0.5).to()
}

/// After the touch and a while, struck again.
fn after(run: &mut Run) {
    if time::<Second>(run) > TOUCH.read(&run.params) * 4. {
        run.restart();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    // Before the touch is over, what it has given so far: ∫₀ᵗ F dt, worked apart.
    let v = &run.params;
    let (fm, tau) = (PEAK.read(v), TOUCH.read(v));
    let s = (time::<Second>(run).min(tau) / tau).to::<Pure>().value();
    let pi = std::f64::consts::PI;
    let so_far = (fm * tau).to::<NewtonSecond>() * (s / 2. - (2. * pi * s).sin() / (4. * pi));
    // The push over the touch, F(t), and the impulse so far by its antiderivative.
    let push = |t: f64| {
        let x = (pi * t / tau.value()).sin();
        if t < tau.value() {
            fm.value() * x * x
        } else {
            0.
        }
    };
    let given = |t: f64| {
        let u = t.min(tau.value());
        fm.value() * (u / 2. - tau.value() * (2. * pi * u / tau.value()).sin() / (4. * pi))
    };
    let now = time::<Second>(run).value();
    let unit: Q<NewtonSecond> = Q::new(1.);
    let theorem = match by_antiderivative(push, given, 0., now) {
        Some(found) => Row::new(
            "impulse, F(t) − F(0) by the fundamental theorem",
            unit * found,
        )
        .against(run.q(J))
        .checks("fundamental-theorem")
        .row(),
        None => Row::new("the fundamental theorem finds no impulse", unit * 0.).row(),
    };
    vec![
        Row::new("impulse", run.q(J)).against(so_far).row(),
        Row::new(
            "impulse, the area under the push",
            unit * area_of(push, 0., now, 64),
        )
        .against(run.q(J))
        .row(),
        theorem,
        Row::new("ball's momentum", run.q(P))
            .against(so_far.to())
            .row(),
        Row::new("speed leaving", run.q(V)).row(),
        Row::new("the whole touch's impulse", whole(run)).row(),
    ]
}

/// Stage seconds: the touch played slowly.
fn pace(_: &Run) -> f64 {
    1. / SLOW
}

const BAT: [f32; 2] = [0.4, 0.5];

fn draw(run: &Run, stage: &mut Stage) {
    // The bat, the ball squeezed onto it while the push is on, then away.
    let f = run.q(F).value() as f32;
    let squeeze = (f / PEAK.max().value() as f32) * 0.02;
    let gone = (run.q(V).value() * (run.t() - TOUCH.read(&run.params).value()).max(0.) * 3.) as f32;
    kit::block(
        stage,
        [BAT[0] - 0.06, BAT[1] - 0.2],
        [BAT[0], BAT[1] + 0.2],
        ink::WALL,
        0.,
    );
    let c = [BAT[0] + 0.05 - squeeze + gone, BAT[1]];
    kit::ball(stage, c, 0.05, ink::INK, 0.1);
    kit::push(stage, [c[0], c[1] - 0.08], [f * 0.00006, 0.], ink::VIOLET);
    kit::note(
        stage,
        format!(
            "played {SLOW} times slower; violet: the bat's push",
            SLOW = crate::short(SLOW)
        ),
    );
}

/// The push against the time: its area is the impulse.
fn plot(run: &Run) -> Plot {
    let v = &run.params;
    let (fm, tau) = (PEAK.read(v), TOUCH.read(v));
    let w = std::f64::consts::PI / tau.value();
    Graph::<Second, Newton>::new(
        Axis::new("time", 0., tau.value() * 1.2),
        Axis::new("bat's push", 0., PEAK.max().value()),
    )
    .law(|t| {
        if t.value() < tau.value() {
            fm * (w * t.value()).sin().powi(2)
        } else {
            Q::new(0.)
        }
    })
    .measured("the push", Trace::Line, kept(run, F), ink::VIOLET)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            FMAX.at([BAT[0] - 0.1, BAT[1] - 0.2]),
            TAU.at([BAT[0] - 0.1, BAT[1] + 0.2]),
            F.at([BAT[0] + 0.1, BAT[1] - 0.1]),
            J.at([BAT[0] + 0.2, BAT[1] - 0.15]),
            M.at([BAT[0] + 0.1, BAT[1]]),
            A.at([BAT[0] + 0.2, BAT[1] + 0.05]),
            V.at([BAT[0] + 0.3, BAT[1] + 0.1]),
            P.at([BAT[0] + 0.35, BAT[1] - 0.05]),
        ],
    )
}

pub static IMPULSE_SPEC: Spec = Spec {
    h: crate::step!(2e-6),
    pace,
    after: Some(after),
    ..Spec::new(impulse_form, rows, draw, plot, places)
};

pub const IMPULSE: crate::Lens = crate::Lens {
    scale: Some(-1),
    params: IMPULSE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Strike again"),
    formula: Some("impulse"),
    ..crate::phys::spine::lens_of("impulse", "4A", |_| {
        Box::new(Algebra::new(&IMPULSE_SPEC, IMPULSE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn struck(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&IMPULSE_SPEC, IMPULSE_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        // Three touches' length of model time, at the picture's pace.
        while m.run.t() < values[1] * 3. {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_ball_leaves_with_the_impulse_fmax_tau_over_two() {
        for (f, tau) in [(2000., 0.004), (200., 0.01), (4000., 0.001)] {
            let r = struck(&[f, tau], None);
            // Fmax τ/2, worked here.
            let j = f * tau / 2.;
            assert!((r.run.q(J).value() - j).abs() < 1e-3 * j, "{f} {tau}");
            assert!((r.run.q(P).value() - j).abs() < 1e-3 * j);
        }
    }

    #[test]
    fn without_the_sine_or_the_momentum_a_row_is_lost() {
        let r = struck(&[2000., 0.004], Some(0));
        assert!(r.run.q(J).value().abs() < 1e-12 && r.run.q(P).value().abs() < 1e-12);
        let k = crate::phys::kinematics::measure::switch_of(&impulse_form(), "momentum");
        let r = struck(&[2000., 0.004], k);
        assert!(k.is_some() && r.run.q(P).value().abs() < 1e-12);
    }
}
