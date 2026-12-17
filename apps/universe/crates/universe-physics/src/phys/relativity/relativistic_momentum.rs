//! An electron pushed from rest by a steady electric field: its momentum grows as the force
//! times the time, without end, but its speed only toward light's, since p = γmu. The work
//! the field does on it is its kinetic energy (γ − 1)mc², which at low speeds is ½mu².

use super::kernel::{elapsed, seconds, speed, with_numbers};
use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::number::{power_of, square_root, squared};
use crate::math::series::taylor_sum;
use crate::phys::constants::{ELECTRON_MASS, ELEMENTARY, LIGHT};
use crate::phys::energy::{kinetic, momentum_of};
use crate::phys::relativity::boosted_time;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The field along the tube.
const FIELD: Slider<VoltPerMetre> = Slider::new(0, Range::new("electric field", 1e5, 1e6, 5e5));

pub const RELATIVISTIC_MOMENTUM_PARAMS: &[Param] = &[FIELD.param];

/// How long a push lasts before it is let go again.
const PUSH: Q<Second> = Q::new(1.2e-8);

const C: Letter<MetrePerSecond> = Letter::new("c");
const M: Letter<Kilogram> = Letter::new("m");
const Q_E: Letter<Coulomb> = Letter::new("e");
const E: Letter<VoltPerMetre> = Letter::new("E");
const F: Letter<Newton> = Letter::new("F");
const P: Letter<KilogramMetrePerSecond> = Letter::new("p");
const GAMMA: Letter<Pure> = Letter::new("γ");
const U: Letter<MetrePerSecond> = Letter::new("u");
const X: Letter<Metre> = Letter::new("x");
const K: Letter<Joule> = Letter::new("K");
const P_NEWTON: Letter<KilogramMetrePerSecond> = Letter::new("m·u");
const K_NEWTON: Letter<Joule> = Letter::new("½mu²");
const EN: Letter<Joule> = Letter::new("γmc²");
const REST: Letter<Joule> = Letter::new("mc²");
const TAU0: Letter<Second> = Letter::new("τ₀");
const OWN: Letter<Joule> = Letter::new("E′");

/// Light's speed and its square, by the power's own law.
fn light<'b, T: Unit>(b: &'b Build<T>) -> (N<'b, Velocity>, N<'b, SpecificEnergy>) {
    (
        b.constant::<MetrePerSecond>(LIGHT.value(), "c"),
        b.constant::<JoulePerKilogram>(power_of(LIGHT.value(), 2), "c²"),
    )
}

/// A mass `m` with momentum `p`: γ = √(1 + (p/mc)²), its energy at rest mc², and its energy
/// E = γ·mc², light's speed `c` and its square given.
fn energy_of<'b, T: Unit>(
    b: &'b Build<T>,
    (c, c2): (N<'b, Velocity>, N<'b, SpecificEnergy>),
    p: N<'b, Momentum>,
    m: N<'b, Mass>,
) -> [N<'b, Energy>; 2] {
    let gamma = square_root(b, b.number(1.) + squared(b, p / b.mul(m, c)));
    let rest = b.mul(m, c2);
    [b.mul(gamma, rest), rest]
}

/// Relativistic momentum's own law, as a part of another lens's form: the energy
/// γ·mc² = √((pc)² + (mc²)²) of a mass `m` carrying the momentum `p`, marked there as this
/// lens.
pub fn moving_energy<'b, T: Unit>(
    b: &'b Build<T>,
    p: N<'b, Momentum>,
    m: N<'b, Mass>,
) -> N<'b, Energy> {
    b.entry("relativistic-momentum", || {
        let [e, _] = energy_of(b, light(b), p, m);
        b.mark(
            e,
            "the energy its momentum carries",
            0.,
            Some("relativistic-momentum"),
        );
        e
    })
}

/// [`moving_energy`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let m = b.constant::<Kilogram>(ELECTRON_MASS.value(), "m");
    moving_energy(&b, b.constant::<KilogramMetrePerSecond>(1e-22, "p"), m);
    b.finish()
}

/// F = e·E; p = ∫F dt; γ = √(1 + (p/mc)²), E = γ·mc²; u = p/(γm); x = ∫u dt;
/// K = E − mc². The electron's momentum and energy as a place and a time, (p/m, γ)·τ₀, carried
/// by Lorentz into its own frame, where its energy is E′ = mc²·t′/τ₀.
pub fn relativistic_momentum_form() -> Form {
    let b = Build::<Second>::new();
    let c = b.constant_as(LIGHT.value(), C);
    let m = b.constant_as(ELECTRON_MASS.value(), M);
    let e = b.constant_as(ELEMENTARY.value(), Q_E);
    let field = b.slider(FIELD, E);
    let f = b.named(b.mul(e, field), F);
    let p = b.integral_as(P);
    b.feed(p, f);
    let c2 = b.constant::<JoulePerKilogram>(power_of(LIGHT.value(), 2), "c²");
    let [en, rest] = energy_of(&b, (c, c2), p, m);
    let en = b.named(en, EN);
    let rest = b.named(rest, REST);
    let gamma = b.named(en / rest, GAMMA);
    // The speed its momentum gives, p/(γm); and Newton's momentum of that speed, m·u.
    let u = b.named(p / b.mul(gamma, m), U);
    let [newton] = momentum_of(&b, m, Vector::new(&b, [u])).xs;
    b.named(newton, P_NEWTON);
    let x = b.integral_as(X);
    b.feed(x, u);
    let tau0 = b.constant_as(1., TAU0);
    let t_own = boosted_time(&b, u, (b.mul(p / m, tau0), b.mul(gamma, tau0)));
    b.named(b.mul(rest, t_own / tau0), OWN);
    // The energy it has gained, and Newton's ½mu² of the same speed.
    b.named(en - rest, K);
    b.named(kinetic(&b, m, u), K_NEWTON);
    b.root(x);
    b.finish()
}

/// A tenth of the electron's speed now, as a share of light's.
fn tenth(run: &Run) -> f64 {
    (run.q(U) / LIGHT).to::<Pure>().value() / 10.
}

/// Newton's m·u over the momentum γm·u at the speed `u`, apart: 1/γ.
fn newton_momentum_share(u: Q<MetrePerSecond>) -> f64 {
    let b = (u / LIGHT).to::<Pure>().value();
    (1. - b * b).max(0.).sqrt()
}

/// Newton's ½mu² over the energy gained (γ − 1)mc² at the speed `u`, apart: (γ + 1)/2γ².
fn newton_share(u: Q<MetrePerSecond>) -> f64 {
    let b = (u / LIGHT).to::<Pure>().value();
    let g = 1. / (1. - b * b).max(1e-300).sqrt();
    (g + 1.) / (2. * g * g)
}

/// The speed after a steady push from rest, apart: u = Ft/√(m² + (Ft/c)²).
fn speed_law(f: Q<Newton>, t: Q<Second>) -> Q<MetrePerSecond> {
    let p = (f * t).to::<KilogramMetrePerSecond>();
    let mc = (ELECTRON_MASS * LIGHT).to::<KilogramMetrePerSecond>();
    (LIGHT * (p.value() / p.value().hypot(mc.value()))).to()
}

/// The rows that have a number (see [`with_numbers`]): at the start no energy is gained, and
/// Newton's share of it is none.
fn rows(run: &Run) -> Vec<Observable> {
    let t = elapsed(run);
    let f: Q<Newton> = (ELEMENTARY * run.q(E)).to();
    with_numbers(vec![
        Row::new("speed", run.q(U)).against(speed_law(f, t)).row(),
        // The work–energy theorem: the field's work F·x is what it has gained.
        Row::new(
            "kinetic energy, (γ − 1)mc²",
            run.q(K).to::<MegaelectronVolt>(),
        )
        .against((f * run.q(X)).to())
        .row(),
        // p = ∫F dt is the push's own: a row of its own, scored against nothing.
        Row::new("momentum", run.q(P)).row(),
        // Newton's m·u a share of it: all of it slow, 1/γ fast, apart.
        Row::new(
            "Newton's m·u, a share of p",
            (run.q(P_NEWTON) / run.q(P)).to::<Pure>(),
        )
        .against(Q::<Pure>::new(1.) * newton_momentum_share(speed_law(f, t)))
        .row(),
        // Newton's ½mu² a share of the energy gained: all of it slow, less and less fast,
        // (γ + 1)/2γ² apart.
        Row::new(
            "Newton's ½mu², a share of (γ − 1)mc²",
            (run.q(K_NEWTON) / run.q(K)).to::<Pure>(),
        )
        .against(Q::<Pure>::new(1.) * newton_share(speed_law(f, t)))
        .row(),
        Row::new("γ", run.q(GAMMA)).row(),
        // At a tenth of its speed now, γ by Taylor's polynomial about rest (γ's derivatives
        // there 1, 0, 1, 0, 9, 0, 225), against 1/√(1 − β²) apart.
        Row::new(
            "γ at a tenth of its speed, by Taylor",
            Q::<Pure>::new(1.) * taylor_sum(&[1., 0., 1., 0., 9., 0., 225.], tenth(run)),
        )
        .against(Q::<Pure>::new(1.) / (1. - tenth(run).powi(2)).sqrt())
        .row(),
        // Carried into its own frame, the electron has its energy at rest, whatever its speed.
        Row::new(
            "its energy in its own frame",
            run.q(OWN).to::<MegaelectronVolt>(),
        )
        .against((ELECTRON_MASS * LIGHT * LIGHT).to())
        .row(),
    ])
}

fn after(run: &mut Run) {
    if run.t() >= PUSH.value() {
        run.again();
    }
}

/// The tube: where a place along it is on the stage (the farthest an electron goes in a push
/// at light's speed fills it).
fn at(x: Q<Metre>) -> f32 {
    0.14 + 1.25 * (x.value() / (LIGHT * PUSH).to::<Metre>().value()) as f32
}

const TUBE: f32 = 0.45;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = at(run.q(X));
    algebra::places(
        run,
        &[
            X.at([x, TUBE + 0.06]),
            U.at([x, TUBE - 0.06]),
            P.at([x + 0.05, TUBE - 0.06]),
            GAMMA.at([x + 0.1, TUBE - 0.06]),
            K.at([x + 0.05, TUBE + 0.06]),
            F.at([x - 0.05, TUBE - 0.06]),
            M.at([x - 0.05, TUBE + 0.06]),
            E.at([0.2, TUBE - 0.14]),
            Q_E.at([0.26, TUBE - 0.14]),
            C.at([0.14, 0.8]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The tube with the electron where the form has it; below it two bars to one scale: the
    // speed against light's, and the momentum against mc.
    stage.rect(
        [0.12, TUBE - 0.04],
        [1.42, TUBE + 0.04],
        kit::pen::HAIR,
        ink::WALL,
        0.8,
        0.,
    );
    kit::ball(stage, [at(run.q(X)), TUBE], 0.012, ink::COOL, 1.);
    let bar = |stage: &mut Stage, y: f32, share: f64, color: crate::Rgb, name: String| {
        stage.line([0.14, y], [1.39, y], kit::pen::HAIR, ink::DIM, 0.8, 0.);
        stage.line(
            [0.14, y],
            [0.14 + 1.25 * share.min(1.) as f32, y],
            kit::pen::BOLD,
            color,
            0.9,
            0.3,
        );
        stage.tag([0.14, y - 0.025], name, color, Anchor::Start);
    };
    let u = run.q(U).value() / LIGHT.value();
    bar(
        stage,
        0.7,
        u,
        ink::COOL,
        format!("speed {} of light's", crate::short(u)),
    );
    stage.line(
        [1.39, 0.68],
        [1.39, 0.72],
        kit::pen::LINE,
        ink::GOLD,
        1.,
        0.,
    );
    let mc = (ELECTRON_MASS * LIGHT)
        .to::<KilogramMetrePerSecond>()
        .value();
    let p = run.q(P).value() / mc;
    bar(
        stage,
        0.84,
        p / 3.,
        ink::GREEN,
        format!("momentum {} mc", crate::short(p)),
    );
    stage.tag([1.39, 0.66], "c", ink::GOLD, Anchor::Middle);
    kit::note(
        stage,
        format!("an electron, {} ns of push", crate::short(run.t() * 1e9)),
    );
}

fn plot(run: &Run) -> Plot {
    // Speed against the time pushed: the law bends under light's speed.
    let f: Q<Newton> = (ELEMENTARY * run.q(E)).to();
    let pts = run.history_of(U);
    Graph::<Second, MetrePerSecond>::new(
        Axis::new("time pushed", 0., PUSH.value()),
        Axis::new("speed", 0., LIGHT.value() * 1.1),
    )
    .law(|t| speed_law(f, t))
    .level("light's", LIGHT)
    .measured(
        "measured",
        Trace::Line,
        pts.iter().map(|p| (seconds(p[0]), speed(p[1]))),
        ink::COOL,
    )
    .done()
}

pub static RELATIVISTIC_MOMENTUM_SPEC: Spec = Spec {
    h: crate::step!(1e-11),
    // Seconds of the form's time a second of the viewer's: a push of 12 ns takes 6 s.
    pace: |_| 2e-9,
    after: Some(after),
    ..Spec::new(relativistic_momentum_form, rows, draw, plot, places)
};

pub const RELATIVISTIC_MOMENTUM: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("relativistic-momentum"),
    params: RELATIVISTIC_MOMENTUM_PARAMS,
    offer: Some(offered),
    switches: algebra::FROM_PARTS,
    poke: Some("Push again"),
    ..crate::phys::spine::lens_of("relativistic-momentum", "4E", |_| {
        Box::new(Algebra::new(
            &RELATIVISTIC_MOMENTUM_SPEC,
            RELATIVISTIC_MOMENTUM_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_speed_stays_under_light_and_the_work_is_the_energy_gained() {
        let (c, m, e) = (299_792_458f64, 9.109_383_701_5e-31f64, 1.602_176_634e-19f64);
        for field in [1e5, 5e5, 1e6] {
            let mut m_ = Algebra::new(&RELATIVISTIC_MOMENTUM_SPEC, RELATIVISTIC_MOMENTUM_PARAMS);
            m_.set(&[field]);
            for _ in 0..300 {
                m_.step(crate::dt!(1. / 60.));
            }
            let t = m_.run.t();
            // Closed forms apart: p = eEt, u = pc/√((mc)² + p²), K = (γ − 1)mc² = eE·x.
            let p = e * field * t;
            let u = p * c / ((m * c).powi(2) + p * p).sqrt();
            let got = m_.run.q(U).value();
            assert!((got / u - 1.).abs() < 1e-6 && got < c, "{field}: {got} {u}");
            let k = m_.run.q(K).value();
            let work = e * field * m_.run.q(X).value();
            assert!((k / work - 1.).abs() < 1e-4, "{field}: {k} {work}");
            let gamma = (1. + (p / (m * c)).powi(2)).sqrt();
            assert!((k - (gamma - 1.) * m * c * c).abs() < 1e-6 * k);
        }
    }

    #[test]
    fn without_each_part_a_row_breaks() {
        // A row breaks, or loses its number and is not shown.
        let whole = {
            let mut m = Algebra::new(&RELATIVISTIC_MOMENTUM_SPEC, RELATIVISTIC_MOMENTUM_PARAMS);
            for _ in 0..300 {
                m.step(crate::dt!(1. / 60.));
            }
            m.observables().len()
        };
        for part in 0..5 {
            let mut m = Algebra::new(&RELATIVISTIC_MOMENTUM_SPEC, RELATIVISTIC_MOMENTUM_PARAMS);
            m.switch(part, false);
            for _ in 0..300 {
                m.step(crate::dt!(1. / 60.));
            }
            let rows = m.observables();
            let broken =
                rows.len() < whole || rows.iter().any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
