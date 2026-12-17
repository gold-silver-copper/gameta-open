//! A round body rolling without slipping down a slope, made of its formulas: its moment of
//! inertia I = c·m·R² (c = ½ for a disc, ⅖ for a ball, 1 for a hoop), sped up along the slope
//! at a = g·sin θ/(1 + c), its speed and the way it has gone moved on by integrals, its spin
//! ω = v/R; its energy of going ½mv² and of turning ½Iω² added to the height's m·g·h kept.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::{plus_in, squared};
use crate::math::trigonometry::sine;
use crate::phys::energy::{energy_kept, kinetic};
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::letters::{A, G, HALF, I, M, S, TH, V, W};
use crate::phys::rotation::inertia_of;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const SHAPE: Slider<Pure> = Slider::new(0, Range::new("I over m·R²", 0.4, 1., 0.5));
const SLOPE: Slider<Degree> = Slider::new(1, Range::new("slope", 3., 40., 15.).sym("θ"));
const RADIUS: Slider<Centimetre> = Slider::new(2, Range::new("radius", 2., 15., 8.).sym("R"));

pub const ROLLING_PARAMS: &[Param] = &[SHAPE.param, SLOPE.param, RADIUS.param];

/// The letters of the form, each with the unit it is read in.
const C: Letter<Pure> = Letter::new("c");
const TH_DEG: Letter<Degree> = Letter::new("θ in °");
const R_CM: Letter<Centimetre> = Letter::new("R in cm");
const R: Letter<Metre> = Letter::new("R");
const KT: Letter<Joule> = Letter::new("½mv²");
const KR: Letter<Joule> = Letter::new("½Iω²");
const DROP: Letter<Joule> = Letter::new("mg·s·sin θ");
const SUM: Letter<Joule> = Letter::new("½mv² + ½Iω²");
const LEFT_TURNING: Letter<Joule> = Letter::new("mg·s·sin θ − ½mv²");

/// The body's mass, kg (it cancels from the roll); the slope's length, m.
const MASS: f64 = 1.;
const LENGTH: f64 = 2.;

/// θ = θ in ° · π/180, R = R in cm · 1/100; I = c·m·R²; a = g·sin θ/(1 + c); v = ∫a dt,
/// s = ∫v dt, ω = v/R; ½mv², ½Iω², their sum, and the height given up m·g·s·sin θ.
/// The root is v.
pub fn rolling_form() -> Form {
    let b = Build::<Second>::new();
    let c = b.slider(SHAPE, C);
    let deg = b.slider(SLOPE, TH_DEG);
    let th = b.named(b.scaled(deg, &[b.convert(std::f64::consts::PI / 180.)]), TH);
    let rcm = b.slider(RADIUS, R_CM);
    let r = b.named(b.scaled(rcm, &[b.convert(1e-2)]), R);
    let m = b.constant_as(MASS, M);
    let g = b.constant_as(crate::phys::constants::STANDARD_GRAVITY.value(), G);
    let inertia = b.named(inertia_of(&b, c, m, r), I);
    // The roll is slowed by the inertia: a = g·sin θ/(1 + I/(m·R²)).
    let one = b.number(1.);
    let share = inertia / b.mul(m, squared(&b, r));
    let sin = sine(&b, th);
    b.hush(sin);
    let a = b.named(b.mul(g, sin) / (one + share), A);
    let v = b.integral_as(V);
    b.feed(v, a);
    let s = b.integral_as(S);
    b.feed(s, v);
    let w = b.named(v / r, W);
    let half = b.constant_as(0.5, HALF);
    b.hush(half);
    let kt = b.named(kinetic(&b, m, v), KT);
    let kr = b.named(b.mul3(half, inertia, squared(&b, w)), KR);
    let drop = b.named(b.mul4(m, g, s, sin), DROP);
    b.named(plus_in(&b, kt, kr), SUM);
    // What the height's energy leaves the turning, by energy conserved's own law.
    let left = b.named(energy_kept(&b, &[drop], &[kt]), LEFT_TURNING);
    b.hush(left);
    b.root(v);
    b.finish()
}

/// The speed apart after rolling `s` down: √(2·g·s·sin θ/(1 + c)).
fn speed(run: &Run, s: Q<Metre>) -> Q<MetrePerSecond> {
    let c = run.q(C).value();
    let drop: Q<Metre> = (s * run.q(TH).sin()).max(Q::new(0.));
    (crate::phys::constants::STANDARD_GRAVITY * drop * (2. / (1. + c)))
        .sqrt()
        .to()
}

fn rows(run: &Run) -> Vec<Observable> {
    vec![
        Row::new("speed", run.q(V))
            .against(speed(run, run.q(S)))
            .row(),
        Row::new("going and turning", run.q(SUM))
            .against(run.q(DROP))
            .row(),
        // ½Iω² is c·½mv² by I = c·m·R² and ω = v/R: shown, not scored.
        Row::new("turning's energy", run.q(KR)).row(),
        // Sped up along the slope at g·sin θ/(1 + c), worked apart.
        Row::new("speeding up", run.q(A))
            .against(
                (crate::phys::constants::STANDARD_GRAVITY * run.q(TH).sin())
                    / (1. + run.q(C).value()),
            )
            .row(),
        Row::new("what the height leaves the turning", run.q(LEFT_TURNING))
            .against(run.q(KR))
            .row(),
        Row::new("spin", run.q(W)).row(),
        Row::new("time", time::<Second>(run)).row(),
    ]
}

fn after(run: &mut Run) {
    if run.q(S).value() > LENGTH {
        run.restart();
    }
}

/// The slope's top on the stage, stage units a metre along it.
const TOP: [f32; 2] = [0.12, 0.25];
const ALONG: f32 = 0.36;

/// A point `s` metres down the slope and `up` metres off it (the stage's y grows down).
fn on(run: &Run, s: f64, up: f64) -> [f32; 2] {
    let th = run.q(TH).value();
    let (c, sn) = (th.cos(), th.sin());
    [
        TOP[0] + ALONG * (s * c + up * sn) as f32,
        TOP[1] + ALONG * (s * sn - up * c) as f32,
    ]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (s, r) = (run.q(S).value(), run.q(R).value());
    let centre = on(run, s, r);
    algebra::places(
        run,
        &[
            C.at(centre),
            R_CM.at([centre[0] + 0.03, centre[1] - 0.05]),
            R.at([centre[0] + 0.05, centre[1] - 0.02]),
            I.at([centre[0] - 0.05, centre[1] - 0.05]),
            M.at([centre[0] - 0.03, centre[1] + 0.02]),
            V.at([centre[0] + 0.07, centre[1] + 0.02]),
            A.at([centre[0] + 0.09, centre[1] + 0.06]),
            W.at([centre[0], centre[1] - 0.08]),
            S.at(on(run, s / 2., -0.06)),
            TH_DEG.at(on(run, LENGTH - 0.3, -0.08)),
            TH.at(on(run, LENGTH - 0.5, -0.08)),
            G.at([0.8, 0.2]),
            KT.at([0.72, 0.3]),
            KR.at([0.8, 0.3]),
            SUM.at([0.88, 0.3]),
            DROP.at([0.8, 0.36]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The slope at the model's angle; the body rolling on it at the model's s, as big as its
    // radius, its spokes turned by s/R (rolling, not slipping), a ring for a hoop and a disc
    // filled as its c says; its velocity along the slope.
    let (s, r) = (run.q(S).value(), run.q(R).value());
    let (base0, base1) = (on(run, 0., 0.), on(run, LENGTH, 0.));
    stage.line(base0, base1, kit::pen::BOLD, ink::WALL, 1., 0.);
    stage.line(
        [base0[0], base1[1]],
        base1,
        kit::pen::FINE,
        ink::DIM,
        0.8,
        0.,
    );
    let centre = on(run, s, r);
    let k = ALONG * r as f32;
    let c = run.q(C).value() as f32;
    stage.disc(
        centre,
        k,
        kit::shade(ink::GOLD, 0.2 + 0.6 * (1. - c)),
        0.9,
        0.,
    );
    stage.ring(centre, k, kit::pen::LINE, ink::GOLD, 1., 0.2);
    let turned = s / r + run.q(TH).value();
    kit::spokes(stage, centre, k, -turned, 4, ink::INK);
    let v = run.q(V).value();
    let th = run.q(TH).value();
    kit::push(
        stage,
        centre,
        [th.cos(), th.sin()].map(|u| (0.06 * v * u) as f32),
        ink::COOL,
    );
    stage.tag(
        [0.8, 0.42],
        format!(
            "going {} J, turning {} J",
            crate::short(run.q(KT).value()),
            crate::short(run.q(KR).value())
        ),
        ink::INK,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let g = crate::phys::constants::STANDARD_GRAVITY;
    let sin = run.q(TH).sin();
    let fast = speed(run, Q::new(LENGTH)).value();
    let c = run.q(C).value();
    Graph::<Second, MetrePerSecond>::new(
        Axis::new(
            "time",
            0.,
            (2. * LENGTH * (1. + c) / (g.value() * sin)).sqrt(),
        ),
        Axis::new("speed", 0., fast * 1.1),
    )
    .law(move |t| (g * t).to::<MetrePerSecond>() * (sin / (1. + c)))
    .law_named("sliding, no turning", move |t| {
        (g * t).to::<MetrePerSecond>() * sin
    })
    .measured("stepped", Trace::Line, kept(run, V), ink::COOL)
    .done()
}

pub static ROLLING_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(rolling_form, rows, draw, plot, places)
};

pub const ROLLING: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("rotational-kinetic-energy"),
    params: ROLLING_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Roll again"),
    ..crate::phys::spine::lens_of("rolling", "4A", |_| {
        Box::new(Algebra::new(&ROLLING_SPEC, ROLLING_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn rolled(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&ROLLING_SPEC, ROLLING_PARAMS);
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
    fn a_body_rolls_at_g_sin_theta_over_one_plus_c_and_keeps_its_energy() {
        for (c, deg, cm) in [(0.5, 15., 8.), (1., 40., 2.), (0.4, 3., 15.)] {
            let m = rolled(&[c, deg, cm], None, 30);
            let t = m.run.t();
            // Apart: a = g sin θ/(1 + c), v = at, s = ½at²; ½mv² + ½Iω² = m g s sin θ.
            let a = 9.806_65 * f64::to_radians(deg).sin() / (1. + c);
            assert!((m.run.q(V).value() - a * t).abs() < 1e-9 * (1. + a * t));
            assert!((m.run.q(S).value() - 0.5 * a * t * t).abs() < 1e-5);
            let drop = 9.806_65 * m.run.q(S).value() * f64::to_radians(deg).sin();
            assert!((m.run.q(SUM).value() / drop - 1.).abs() < 1e-3, "{drop}");
        }
        // A hoop rolls slower than a disc, a disc than a ball.
        let v = |c: f64| rolled(&[c, 15., 8.], None, 30).run.q(V).value();
        assert!(v(1.) < v(0.5) && v(0.5) < v(0.4));
    }

    /// The inertia sets the roll: with it taken away (I = 0) nothing turns, and a body at
    /// 15° speeds up at g sin 15° = 2.538 m/s², not at g sin 15°/1.5 = 1.692 m/s² as when `a`
    /// read c apart from I.
    #[test]
    fn without_its_inertia_it_slides_down_at_g_sin_theta() {
        let m = rolled(&[0.5, 15., 8.], Some(0), 30);
        let a = m.run.q(A).value();
        assert!(
            (a - 9.806_65 * 15f64.to_radians().sin()).abs() < 1e-9,
            "{a}"
        );
    }

    #[test]
    fn taking_away_the_inertia_or_the_sum_breaks_a_row() {
        // The parts in the order marked: the body's c·m·R², then the sum. Without the inertia
        // it slides at g sin θ: its energy is still kept, its speed beats the roll's by √1.5.
        let m = rolled(&[0.5, 15., 8.], Some(0), 30);
        assert!(
            row(&m, "speed")
                .and_then(|o| o.off())
                .is_some_and(|x| x > 0.15)
        );
        let form = rolling_form();
        let sum = form.parts().iter().position(|&i| {
            form.nodes
                .get(i)
                .and_then(|n| n.part)
                .is_some_and(|p| p.lens == Some("addition"))
        });
        let m = rolled(&[0.5, 15., 8.], sum, 30);
        assert!(
            row(&m, "going and turning")
                .and_then(|o| o.off())
                .is_some_and(|x| x > 0.5)
        );
    }
}
