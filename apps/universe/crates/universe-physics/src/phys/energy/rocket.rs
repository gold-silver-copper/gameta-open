//! A rocket far out in space burning its fuel at a steady rate, made of its formulas: each
//! second it hands the exhaust the momentum u·μ backward and takes as much forward, its push;
//! its mass shrinks as it burns, m = m₀ − μ·t; so the same push speeds it up ever more, a = F/m.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::time_to_grow;
use crate::math::differential::separated;
use crate::phys::dynamics::accel;
use crate::phys::energy::momentum_left_of;
use crate::phys::kinematics::measure::{paired, time};
use crate::phys::letters::{A, M, U, V, X};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const EXHAUST: Slider<MetrePerSecond> =
    Slider::new(0, Range::new("exhaust speed", 50., 300., 150.));
const FUEL: Slider<Pure> = Slider::new(1, Range::new("fuel, a share of the mass", 0.2, 0.9, 0.7));
const BURN: Slider<Second> = Slider::new(2, Range::new("burn time", 2., 10., 5.));

pub const ROCKET_PARAMS: &[Param] = &[EXHAUST.param, FUEL.param, BURN.param];

const SHARE: Letter<Pure> = Letter::new("fuel share");
const TB: Letter<Second> = Letter::new("T");
const M0: Letter<Kilogram> = Letter::new("m_0");
const MF: Letter<Kilogram> = Letter::new("fuel");
const MU: Letter<KilogramPerSecond> = Letter::new("μ");
const ON: Letter<Pure> = Letter::new("burning");
const F: Letter<Newton> = Letter::new("u·μ");

/// The rocket's mass, fuel and all.
const START_MASS: f64 = 10.;
/// The rocket's mass at the start, as a quantity; the shortest burn.
const FULL: Q<Kilogram> = Q::new(START_MASS);
const SHORTEST: Q<Second> = Q::new(2.);
/// After burning out it coasts this long before it is fuelled again.
const COAST: f64 = 3.;

/// μ = fuel/T; m = m₀ − μ·t while burning; F = u·μ while burning; a = F/m; v = ∫a dt; x = ∫v dt.
pub fn rocket_form() -> Form {
    let b = Build::<Second>::new();
    let u = b.slider(EXHAUST, U);
    let share = b.slider(FUEL, SHARE);
    let burn = b.slider(BURN, TB);
    let m0 = b.constant_as(START_MASS, M0);
    let fuel = b.named(b.scaled(m0, &[share]), MF);
    let mu = b.named(fuel / burn, MU);
    let t = b.t();
    let burning = b.named(b.less(t, burn), ON);
    let one = b.number(1.);
    let spent = b.scaled(t, &[burning]) + b.scaled(burn, &[one - burning]);
    let m = b.named(m0 - b.mul(mu, spent), M);
    let push = b.named(b.scaled(b.mul(u, mu), &[burning]), F);
    b.term(push, "the momentum handed to the exhaust each second");
    let a = b.named(accel(&b, push, m), A);
    let v = b.integral_as(V);
    let x = b.integral_as(X);
    b.feed(v, a);
    b.feed(x, v);
    b.root(v);
    b.finish()
}

/// The mass left at time t, worked apart: m₀ − μ·t until the fuel is gone.
fn mass_at(run: &Run, t: Q<Second>) -> Q<Kilogram> {
    let v = &run.params;
    let m0 = Q::<Kilogram>::new(START_MASS);
    let fuel = m0 * FUEL.read(v).value();
    let burn = BURN.read(v);
    m0 - fuel * (t.value().min(burn.value()) / burn.value())
}

/// The rocket equation: from rest, v = u·ln(m₀/m).
fn rocket_speed(u: Q<MetrePerSecond>, m: Q<Kilogram>) -> Q<MetrePerSecond> {
    u * (START_MASS / m.value()).ln()
}

fn after(run: &mut Run) {
    if run.t() > BURN.read(&run.params).value() + COAST {
        run.restart();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let t = time::<Second>(run);
    let m = mass_at(run, t);
    let v = &run.params;
    let u = EXHAUST.read(v);
    let mps: Q<MetrePerSecond> = Q::new(1.);
    // u·ln(m₀/m): the time to grow from m to m₀ at the rate 1, by the logarithm's own law.
    let by_log = u * time_to_grow(1., m.value(), START_MASS);
    // dv/dt = u·μ/(m₀ − μ·t), separated: v = ∫u·μ/(m₀ − μ·s) ds, by separating's own law.
    let (burn, mu) = (
        BURN.read(v).value(),
        START_MASS * FUEL.read(v).value() / BURN.read(v).value(),
    );
    let slope = |s: f64| {
        if s < burn {
            u.value() * mu / (START_MASS - mu * s)
        } else {
            0.
        }
    };
    let by_separating = mps * separated(slope, |_| 1., 0., 0., t.value());
    // A second's exhaust takes u·μ·1 s back; what it leaves the rocket of none, momentum
    // conserved.
    let unit: Q<KilogramMetrePerSecond> = Q::new(1.);
    let taken = QV::new([-(run.q(F).value())]) * 1.;
    let gained = unit * momentum_left_of(QV::new([0.]), &[taken]).values()[0];
    vec![
        Row::new("speed", run.q(V))
            .against(rocket_speed(u, m))
            .row(),
        Row::new("u·ln(m₀/m), by the logarithm", by_log)
            .against(run.q(V))
            .row(),
        Row::new("speed, the equation separated", by_separating)
            .against(run.q(V))
            .row(),
        Row::new("momentum gained a second", gained)
            .against((run.q(F) * Q::<Second>::new(1.)).to())
            .row(),
        Row::new("mass left", run.q(M)).row(),
        Row::new("gone", run.q(X)).row(),
    ]
}

const MIDDLE: f32 = 0.55;
const NOSE: f32 = 0.25;

fn draw(run: &Run, stage: &mut Stage) {
    // Stars streaming past as fast as the rocket goes: a star every 10 m of the way.
    let x = run.q(X).value();
    for k in 0..60 {
        let along = (k * 37 % 60) as f64 * 10.;
        let y = 0.06 + ((along - x).rem_euclid(600.) / 600.) as f32 * 0.88;
        let sx = 0.08 + (k * 53 % 97) as f32 / 97. * 0.84;
        if (sx - MIDDLE).abs() > 0.08 {
            stage.disc([sx, y], 0.002, ink::DIM, 0.9, 0.);
        }
    }
    // The rocket, its tank filled as far as the fuel left, and its plume as long as its push.
    let m = run.q(M).value();
    let fuel = START_MASS * FUEL.read(&run.params).value();
    let left = ((m - (START_MASS - fuel)) / START_MASS) as f32;
    let (top, bottom) = (NOSE, NOSE + 0.4);
    kit::block(
        stage,
        [MIDDLE - 0.04, top],
        [MIDDLE + 0.04, bottom],
        ink::WALL,
        0.,
    );
    kit::glass(
        stage,
        [MIDDLE - 0.025, top + 0.06],
        [MIDDLE + 0.025, bottom - 0.04],
    );
    let tank = bottom - 0.04 - (top + 0.06);
    kit::liquid(
        stage,
        [MIDDLE - 0.02, bottom - 0.04 - tank * left.clamp(0., 1.)],
        [MIDDLE + 0.02, bottom - 0.04],
        ink::WARM,
        0.9,
    );
    stage.line(
        [MIDDLE - 0.04, top],
        [MIDDLE, top - 0.07],
        kit::pen::LINE,
        ink::MUTED,
        1.,
        0.,
    );
    stage.line(
        [MIDDLE + 0.04, top],
        [MIDDLE, top - 0.07],
        kit::pen::LINE,
        ink::MUTED,
        1.,
        0.,
    );
    let push = run.q(F).value() as f32;
    if push > 1e-6 {
        let most = (EXHAUST.max() * (FULL / SHORTEST * 0.9))
            .to::<Newton>()
            .value() as f32;
        kit::push(
            stage,
            [MIDDLE, bottom + 0.01],
            [0., 0.01 + 0.25 * push / most],
            ink::HOT,
        );
    }
    stage.tag(
        [MIDDLE + 0.07, top + 0.05],
        format!("{} m/s", crate::short(run.q(V).value())),
        ink::COOL,
        Anchor::Start,
    );
    stage.tag(
        [MIDDLE + 0.07, top + 0.1],
        format!("{} kg", crate::short(m)),
        ink::WARM,
        Anchor::Start,
    );
    kit::note(stage, "orange: the fuel left; red: the exhaust's push back");
}

/// The speed against the mass left: the rocket equation's logarithm.
fn plot(run: &Run) -> Plot {
    let u = EXHAUST.read(&run.params);
    let least = FULL * (1. - FUEL.max().value());
    let top = rocket_speed(EXHAUST.max(), least);
    let least = least.value();
    let pts = paired(run, M, V);
    Graph::<Kilogram, MetrePerSecond>::new(
        Axis::new("mass left", least, START_MASS),
        Axis::new("speed", 0., top.value()),
    )
    .law(|m| rocket_speed(u, m))
    .measured("the rocket", Trace::Line, pts, ink::COOL)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            U.at([MIDDLE, NOSE + 0.5]),
            F.at([MIDDLE, NOSE + 0.45]),
            MU.at([MIDDLE - 0.06, NOSE + 0.42]),
            M.at([MIDDLE, NOSE + 0.2]),
            M0.at([MIDDLE, NOSE + 0.1]),
            MF.at([MIDDLE, NOSE + 0.3]),
            SHARE.at([MIDDLE - 0.06, NOSE + 0.3]),
            TB.at([MIDDLE - 0.06, NOSE + 0.36]),
            ON.at([MIDDLE + 0.06, NOSE + 0.42]),
            A.at([MIDDLE, NOSE - 0.1]),
            V.at([MIDDLE + 0.1, NOSE + 0.05]),
            X.at([MIDDLE + 0.1, NOSE]),
        ],
    )
}

pub static ROCKET_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(rocket_form, rows, draw, plot, places)
};

pub const ROCKET: crate::Lens = crate::Lens {
    scale: Some(0),
    params: ROCKET_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Fuel it again"),
    formula: Some("rocket-equation"),
    ..crate::phys::spine::lens_of("rocket", "4A", |_| {
        Box::new(Algebra::new(&ROCKET_SPEC, ROCKET_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn flown(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&ROCKET_SPEC, ROCKET_PARAMS);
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
    fn it_reaches_u_ln_of_its_mass_ratio() {
        for (u, share, burn) in [(150., 0.7, 5.), (300., 0.9, 2.), (50., 0.2, 10.)] {
            // Burnt out and coasting: u ln(1/(1 − share)), worked here.
            let r = flown(&[u, share, burn], None, ((burn + 1.) * 60.) as usize);
            let want = u * (1. / (1. - share)).ln();
            let v = r.run.q(V).value();
            assert!(
                (v - want).abs() < 1e-3 * want,
                "{u} {share} {burn}: {v} {want}"
            );
            // Halfway through the burn: u ln(m₀/m).
            let r = flown(&[u, share, burn], None, (burn * 30.) as usize);
            let t = r.run.t();
            let m = 10. * (1. - share * t / burn);
            let want = u * (10. / m).ln();
            assert!((r.run.q(V).value() - want).abs() < 1e-3 * want.max(1.));
        }
    }

    #[test]
    fn without_the_exhausts_momentum_or_the_shrinking_mass_it_stays_put() {
        for k in [0, 1] {
            let r = flown(&[150., 0.7, 5.], Some(k), 120);
            assert!(r.run.q(V).value().abs() < 1e-12, "{k}");
        }
    }
}
