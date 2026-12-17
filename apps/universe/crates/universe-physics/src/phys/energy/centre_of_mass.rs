//! Two skaters on smooth ice pull a rope between them, made of their formulas: the rope pulls
//! each toward the other as hard, T and −T; each speeds up by its pull over its own mass; their
//! centre of mass, (m₁x₁ + m₂x₂)/(m₁ + m₂), stays where it was, and there they meet.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::algebra::sum_of;
use crate::math::linear::added;
use crate::math::vector_calculus::double_integral;
use crate::phys::dynamics::{accel, reaction};
use crate::phys::energy::momentum_left_of;
use crate::phys::kinematics::measure::{kept, logged, time};
use crate::phys::letters::{A1, A2, M1, M2, V1, V2, X1, X2};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const LEFT_MASS: Slider<Kilogram> =
    Slider::new(0, Range::new("left skater's mass", 40., 100., 60.));
const RIGHT_MASS: Slider<Kilogram> =
    Slider::new(1, Range::new("right skater's mass", 40., 100., 90.));
const PULL: Slider<Newton> = Slider::new(2, Range::new("rope's pull", 10., 100., 30.));

pub const CENTRE_OF_MASS_PARAMS: &[Param] = &[LEFT_MASS.param, RIGHT_MASS.param, PULL.param];

const T: Letter<Newton> = Letter::new("T");
const CM: Letter<Metre> = Letter::new("x_cm");

/// Where they start, either side of the middle; how close counts as met.
const APART: f64 = 4.;
/// How far apart they start, as a length; the longest run.
const SPAN: Q<Metre> = Q::new(APART);
const LONGEST: Q<Second> = Q::new(30.);
const MET: f64 = 0.02;

/// a₁ = T/m₁, a₂ = −T/m₂; v and x integrated, x₁ from −4 m, x₂ from 4 m;
/// x_cm = (m₁x₁ + m₂x₂)/(m₁ + m₂).
static LAW: Law = Law::new("centre-of-mass");

/// Two bodies moving about their centre of mass as one of mass m₁m₂/(m₁ + m₂), the reduced mass.
pub fn reduced_mass(m1: Q<Kilogram>, m2: Q<Kilogram>) -> Q<Kilogram> {
    LAW.gives((m1 * m2 / (m1 + m2)).to())
}

pub fn centre_of_mass_form() -> Form {
    let b = Build::<Second>::new();
    let m1 = b.slider(LEFT_MASS, M1);
    let m2 = b.slider(RIGHT_MASS, M2);
    let t = b.slider(PULL, T);
    let left = b.constant::<Metre>(-APART, "x₁₀");
    let right = b.constant::<Metre>(APART, "x₂₀");
    b.hush(left);
    b.hush(right);
    let x1 = b.named(b.integral::<Metre>(Some(left)), X1);
    let x2 = b.named(b.integral::<Metre>(Some(right)), X2);
    let v1 = b.integral_as(V1);
    let v2 = b.integral_as(V2);
    let a1 = b.named(accel(&b, t, m1), A1);
    let [back] = reaction(&b, Vector::new(&b, [t])).xs;
    let a2 = b.named(accel(&b, back, m2), A2);
    // The masses' places, weighed and added head to tail, over the masses.
    let [weighed] = added(
        &b,
        Vector::new(&b, [b.mul(m1, x1)]),
        &[Vector::new(&b, [b.mul(m2, x2)])],
    )
    .xs;
    let cm = b.named(weighed / b.sum(&[m1, m2]), CM);
    b.feed(v1, a1);
    b.feed(v2, a2);
    b.feed(x1, v1);
    b.feed(x2, v2);
    b.root(cm);
    b.finish()
}

/// The centre of mass at the start, worked from the sliders apart from the cards.
fn start(run: &Run) -> Q<Metre> {
    let v = &run.params;
    let (m1, m2) = (LEFT_MASS.read(v), RIGHT_MASS.read(v));
    ((m2 - m1) * SPAN / (m1 + m2)).to()
}

/// Met: where, kept by where their centre began; then from the start again.
fn after(run: &mut Run) {
    let (x1, x2) = (run.q(X1).value(), run.q(X2).value());
    if x2 - x1 < MET {
        let began = start(run).value();
        run.log.retain(|p| p[0] != began);
        run.log.push([began, (x1 + x2) / 2.]);
        run.restart();
    } else if time(run) > LONGEST {
        run.restart();
    }
}

/// Where the skaters last met from a start like this one's.
fn met(run: &Run) -> Option<Q<Metre>> {
    let began = start(run).value();
    logged::<Metre, Metre>(run)
        .into_iter()
        .rev()
        .find(|(b, _)| b.value() == began)
        .map(|(_, x)| x)
}

fn rows(run: &Run) -> Vec<Observable> {
    let (m1, m2) = (run.q(M1), run.q(M2));
    let (x1, x2) = (run.q(X1), run.q(X2));
    let metre: Q<Metre> = Q::new(1.);
    // Σ m·x, by the sum's own law, over the whole mass.
    let by_sums = metre * (sum_of([(m1 * x1).value(), (m2 * x2).value()]) / (m1 + m2).value());
    // The rope between them, even all along: its middle, ∬x dA / A, by the double integral's
    // own law.
    let (a, c) = (x1.value(), x2.value());
    let rope = metre * double_integral(|x, _| x, [a, c], [0., 1.], 16) / (c - a);
    // What the left skater's momentum leaves the right's of none, momentum conserved.
    let unit: Q<KilogramMetrePerSecond> = Q::new(1.);
    let left = QV::new([(m1 * run.q(V1)).to::<KilogramMetrePerSecond>().value()]);
    let right = unit * momentum_left_of(QV::new([0.]), &[left]).values()[0];
    let mut out = vec![
        Row::new("centre of mass", run.q(CM))
            .against(start(run))
            .row(),
        Row::new("Σm·x / Σm, by sums", by_sums)
            .against(start(run))
            .row(),
        Row::new("the rope's middle, ∬x dA / A", rope)
            .against((x1 + x2) * 0.5)
            .row(),
        Row::new("the right skater's momentum, what the left's leaves", right)
            .against((m2 * run.q(V2)).to())
            .row(),
        Row::new("left skater's place", run.q(X1)).row(),
        Row::new("right skater's place", run.q(X2)).row(),
    ];
    if let Some(m) = met(run) {
        out.insert(1, Row::new("where they met", m).against(start(run)).row());
    }
    out
}

const MIDDLE: f32 = 0.8;
const SCALE: f32 = 0.16;
const ICE: f32 = 0.62;

fn at(x: f64) -> f32 {
    MIDDLE + x as f32 * SCALE
}

fn draw(run: &Run, stage: &mut Stage) {
    kit::wash(stage, [0.03, ICE], [1.57, 0.95], ink::COOL, 0.12);
    stage.line([0.03, ICE], [1.57, ICE], kit::pen::FINE, ink::COOL, 0.5, 0.);
    for m in -4..=4 {
        stage.tag(
            [at(f64::from(m)), ICE + 0.06],
            format!("{m} m"),
            ink::DIM,
            Anchor::Middle,
        );
    }
    let (x1, x2) = (run.q(X1).value(), run.q(X2).value());
    let size = |m: f64| 0.04 + 0.0009 * m as f32;
    let (h1, h2) = (size(run.q(M1).value()), size(run.q(M2).value()));
    kit::block(
        stage,
        [at(x1) - h1, ICE - 3. * h1],
        [at(x1), ICE],
        ink::WARM,
        0.,
    );
    kit::block(
        stage,
        [at(x2), ICE - 3. * h2],
        [at(x2) + h2, ICE],
        ink::VIOLET,
        0.,
    );
    let hand = ICE - 1.8 * h1.min(h2);
    stage.line(
        [at(x1), hand],
        [at(x2), hand],
        kit::pen::FINE,
        ink::INK,
        0.9,
        0.,
    );
    // The rope's pull on each, its sign the model's, to one scale.
    let per = 0.0015;
    let (a1, a2) = (run.q(A1).value(), run.q(A2).value());
    let (m1, m2) = (run.q(M1).value(), run.q(M2).value());
    for (x, f) in [(at(x1) - h1 / 2., a1 * m1), (at(x2) + h2 / 2., a2 * m2)] {
        kit::push(stage, [x, ICE - 0.28], [f as f32 * per, 0.], ink::GOLD);
    }
    // The centre of mass, where the model has it.
    let cm = at(run.q(CM).value());
    stage.line(
        [cm, ICE + 0.01],
        [cm - 0.015, ICE + 0.035],
        kit::pen::FINE,
        ink::HOT,
        1.,
        0.,
    );
    stage.line(
        [cm, ICE + 0.01],
        [cm + 0.015, ICE + 0.035],
        kit::pen::FINE,
        ink::HOT,
        1.,
        0.,
    );
    stage.line(
        [cm - 0.015, ICE + 0.035],
        [cm + 0.015, ICE + 0.035],
        kit::pen::FINE,
        ink::HOT,
        1.,
        0.,
    );
    kit::note(
        stage,
        "gold: the rope's pull on each; red: their centre of mass",
    );
}

/// Their places and their centre of mass against the time: the centre stays.
fn plot(run: &Run) -> Plot {
    let track = |l: Letter<Metre>| -> Vec<(Q<Second>, Q<Metre>)> { kept(run, l) };
    let longest =
        (2. * (2. * APART - MET) / (PULL.min().value() * (2. / LEFT_MASS.max().value()))).sqrt();
    Graph::<Second, Metre>::new(
        Axis::new("time", 0., longest),
        Axis::new("place", -APART, APART),
    )
    .level("centre of mass at the start", start(run))
    .measured("left", Trace::Line, track(X1), ink::WARM)
    .measured("right", Trace::Line, track(X2), ink::VIOLET)
    .measured("centre of mass", Trace::Line, track(CM), ink::HOT)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x1, x2) = (at(run.q(X1).value()), at(run.q(X2).value()));
    let cm = at(run.q(CM).value());
    algebra::places(
        run,
        &[
            M1.at([x1 - 0.04, ICE - 0.06]),
            M2.at([x2 + 0.04, ICE - 0.06]),
            T.at([(x1 + x2) / 2., ICE - 0.2]),
            A1.at([x1 - 0.04, ICE - 0.28]),
            A2.at([x2 + 0.04, ICE - 0.28]),
            V1.at([x1 - 0.04, ICE - 0.34]),
            V2.at([x2 + 0.04, ICE - 0.34]),
            X1.at([x1, ICE + 0.1]),
            X2.at([x2, ICE + 0.1]),
            CM.at([cm, ICE + 0.05]),
        ],
    )
}

pub static CENTRE_OF_MASS_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(centre_of_mass_form, rows, draw, plot, places)
};

pub const CENTRE_OF_MASS: crate::Lens = crate::Lens {
    scale: Some(0),
    params: CENTRE_OF_MASS_PARAMS,
    formula: Some("centre-of-mass"),
    switches: algebra::FROM_PARTS,
    poke: Some("Pull again"),
    ..crate::phys::spine::lens_of("centre-of-mass", "4A", |_| {
        Box::new(Algebra::new(&CENTRE_OF_MASS_SPEC, CENTRE_OF_MASS_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn pulled(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&CENTRE_OF_MASS_SPEC, CENTRE_OF_MASS_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_centre_of_mass_stays_and_they_meet_there() {
        for (m1, m2, t) in [(60., 90., 30.), (100., 40., 100.), (50., 50., 10.)] {
            // 4 (m₂ − m₁)/(m₁ + m₂), worked here.
            let cm = APART * (m2 - m1) / (m1 + m2);
            let r = pulled(&[m1, m2, t], None, 60);
            assert!((r.run.q(CM).value() - cm).abs() < 1e-9, "{m1} {m2}");
            // They close 7.98 m at T(1/m₁ + 1/m₂): met after √(2·7.98/a), at the centre.
            let meet = (2. * (2. * APART - MET) / (t * (1. / m1 + 1. / m2))).sqrt();
            let r = pulled(&[m1, m2, t], None, ((meet + 0.2) * 60.) as usize);
            let at = met(&r.run).map_or(99., Q::value);
            assert!((at - cm).abs() < 0.02, "{m1} {m2} {t}: {at} {cm}");
        }
    }

    #[test]
    fn without_the_pull_back_or_the_weighed_sum_the_centre_is_lost() {
        let cm = APART * 30. / 150.;
        let form = centre_of_mass_form();
        let k = crate::phys::kinematics::measure::switch_of(&form, "newton-third");
        let r = pulled(&[60., 90., 30.], k, 120);
        assert!(k.is_some() && (r.run.q(CM).value() - cm).abs() > 0.1);
        let k = crate::phys::kinematics::measure::switch_of(&form, "vector-sum");
        let r = pulled(&[60., 90., 30.], k, 120);
        assert!(k.is_some() && r.run.q(CM).value().abs() < 1e-12);
    }
}
